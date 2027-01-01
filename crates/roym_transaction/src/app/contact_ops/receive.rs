//! Filing a question that arrived. Filing sends nothing and signs nothing.

use serde_json::{Value, json};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    backup,
    conversation::Direction,
    method::{
        call_sibling,
        profile::{ContactKeyInput, ContactRow},
    },
    paging,
    reputation::{check, check::OpenedQuestion, contact::subject_hash},
    services,
};

use super::{
    Arrived,
    settings::{self, AnswerContacts},
    store::{self, RECEIVED, ReceivedRow, ReceivedState},
};
use crate::app::{
    CardRow, cards as app_cards,
    counterparties::{self, CounterpartiesInput, MAX_LIMIT},
    get_row, put_row,
    sync::{FileCardResult, refuse_card},
};

/// The same number as the asking node allows itself.
const MAX_QUESTIONS_PER_ASKER_PER_DAY: usize = 10;
const DAY_SECS: u64 = 86_400;

/// What a received question comes to.
enum Verdict {
    /// The question is on file already. Only the card is new.
    OnFile,
    /// Another record used the same question id.
    OtherRecord,
    /// The card says why there is no question row.
    NoRow(&'static str),
    Row(Box<ReceivedRow>),
}

/// Files a question card, and decides whether the question gets a row.
pub(super) async fn file_question_card<H: AppHost>(
    host: &H,
    mut row: CardRow,
    card: Arrived<'_>,
) -> Result<FileCardResult, String> {
    let Arrived { envelope, author, conversation, now } = card;
    let opened = match check::open_question(envelope, conversation, now) {
        Ok(opened) => opened,
        Err(e) => return refuse_card(host, row, e.code()).await,
    };
    let mut summary = json!({
        "question_id": opened.payload.question_id,
        "expires_at_secs": opened.payload.expires_at_secs,
    });
    // The owner's own card gets only its summary. The owner asked the
    // question, and the row of the asker holds it.
    if row.direction == Direction::Incoming {
        match judge(host, &opened, author, now).await? {
            Verdict::OnFile => {}
            Verdict::OtherRecord => return refuse_card(host, row, "question-reused").await,
            Verdict::NoRow(standing) => summary["standing"] = Value::from(standing),
            Verdict::Row(question) => {
                let id = store::received_id(&question.asker_did, &question.question_id);
                put_row(host, RECEIVED, &id, question.as_ref()).await?;
            }
        }
    }
    row.issuer = Some(opened.signer_did);
    row.record_id = Some(opened.record_id);
    row.data = Some(summary);
    store_card(host, row).await
}

/// Stores a verified question or answer card. A card that the caller marked
/// as a repeat stays one.
pub(in crate::app) async fn store_card<H: AppHost>(
    host: &H,
    mut row: CardRow,
) -> Result<FileCardResult, String> {
    let record_id = row.record_id.clone().unwrap_or_default();
    row.repeat |= app_cards::claim_card_record(
        host,
        &row.conversation,
        &record_id,
        &row.message_id,
        row.direction == Direction::Outgoing,
        false,
    )
    .await?;
    row.verified = true;
    row.revocation_status = Some("not-revoked".to_string());
    app_cards::store_verified_card(host, &row).await?;
    Ok(FileCardResult { filed: true, ..FileCardResult::default() })
}

/// The rules of filing, in order. The first one that matches decides.
async fn judge<H: AppHost>(
    host: &H,
    opened: &OpenedQuestion,
    author: &str,
    now: u64,
) -> Result<Verdict, String> {
    let asker = opened.signer_did.as_str();
    let payload = &opened.payload;
    let id = store::received_id(asker, &payload.question_id);
    if let Some(held) = get_row::<ReceivedRow, _>(host, RECEIVED, &id).await? {
        let same = held.record_id == opened.record_id;
        return Ok(if same { Verdict::OnFile } else { Verdict::OtherRecord });
    }
    if settings::answer_contacts(host).await? != AnswerContacts::Ask {
        return Ok(Verdict::NoRow("off"));
    }
    if payload.expires_at_secs <= now {
        return Ok(Verdict::NoRow("expired"));
    }
    if !is_contact_at(host, asker, author).await? {
        return Ok(Verdict::NoRow("not-a-contact"));
    }
    if asked_today(host, asker, now).await? >= MAX_QUESTIONS_PER_ASKER_PER_DAY {
        return Ok(Verdict::NoRow("too-many"));
    }
    let salt = backup::bytes_from_hex(&payload.salt).ok_or("the salt is not hex")?;
    let (state, subject_did) = if subject_hash(&salt, asker) == payload.subject_hash {
        (ReceivedState::AboutTheAsker, None)
    } else {
        let parties = formed_parties(host).await?;
        match match_party(&parties, &salt, &payload.subject_hash) {
            Some(did) => (ReceivedState::Waiting, Some(did)),
            None => (ReceivedState::NoMatch, None),
        }
    };
    Ok(Verdict::Row(Box::new(ReceivedRow {
        asker_did: asker.to_string(),
        question_id: payload.question_id.clone(),
        record_id: opened.record_id.clone(),
        conversation: payload.conversation.clone(),
        salt: payload.salt.clone(),
        subject_hash: payload.subject_hash.clone(),
        subject_did,
        expires_at_secs: payload.expires_at_secs,
        received_at_secs: now,
        state,
        of: None,
        items: Vec::new(),
        cards_done: false,
    })))
}

/// Whether the signer is a contact who sends from the address that the owner
/// keeps for them. A question that another person passed on is not.
async fn is_contact_at<H: AppHost>(host: &H, did: &str, author: &str) -> Result<bool, String> {
    let contact = call_sibling::<_, ContactKeyInput, Option<ContactRow>>(
        host,
        services::PROFILE,
        "contacts.get",
        &ContactKeyInput { person_did: did.to_string() },
    )
    .await
    .map_err(|e| e.to_string())?;
    Ok(contact.is_some_and(|c| c.conversation_address == author))
}

async fn asked_today<H: AppHost>(host: &H, asker: &str, now: u64) -> Result<usize, String> {
    let since = now.saturating_sub(DAY_SECS);
    let filter = json!({ "asker_did": asker, "received_at_secs": { "$gt": since } }).to_string();
    paging::count(host, RECEIVED, Some(filter)).await
}

/// The other parties of the deals that both sides signed, newest first.
pub(crate) async fn formed_parties<H: AppHost>(host: &H) -> Result<Vec<String>, String> {
    let input = CounterpartiesInput { limit: Some(MAX_LIMIT), formed_only: true };
    match counterparties::counterparties(host, input).await {
        Ok(out) => Ok(out.dids),
        Err(response) => Err(response.error.map_or_else(String::new, |e| e.message)),
    }
}

pub(crate) fn match_party(parties: &[String], salt: &[u8], hash: &str) -> Option<String> {
    parties.iter().find(|did| subject_hash(salt, did) == hash).cloned()
}
