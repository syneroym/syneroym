//! Asking one contact about one person.

use serde::{Deserialize, Serialize};
use syneroym_app_host::{
    AppHost, AppSigning,
    types::signing::{Principal, RecordDraft},
};
use syneroym_roym_core::{
    backup, clock,
    envelope::Response,
    method::{
        Reply, SiblingError, call_sibling,
        profile::{ContactKeyInput, ContactRow},
    },
    paging,
    record::{Envelope, RECORD_REPUTATION_QUESTION},
    reputation::contact::{
        QUESTION_LIFE_SECS, QUESTION_VERSION, ReputationQuestionPayload, subject_hash,
    },
    services,
};

use super::store::{self, OwnCard, SENT, SentRow, SentState};
use crate::app::{
    OutgoingCard, disclosures, ensure_collections, put_row, refusal::refusal,
    resolve_principal_and_owner, send_card_and_file,
};

/// The most contacts that may be asked about one person at one time.
const MAX_CONTACTS_PER_SUBJECT: usize = 20;
/// The same number as the receiving node keeps, so that no question is
/// dropped there without a word.
const MAX_QUESTIONS_PER_CONTACT_PER_DAY: usize = 10;
const DAY_SECS: u64 = 86_400;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AskContactInput {
    pub subject_did: String,
    pub contact_did: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AskContactOutput {
    pub question_id: String,
    pub state: SentState,
    pub expires_at_secs: u64,
}

pub async fn ask_contact<H: AppHost>(host: &H, input: AskContactInput) -> Reply<AskContactOutput> {
    ask_at(host, input, clock::now_secs()).await
}

pub(crate) async fn ask_at<H: AppHost>(
    host: &H,
    input: AskContactInput,
    now: u64,
) -> Reply<AskContactOutput> {
    let (principal, owner) = resolve_principal_and_owner(host, now).await?;
    ensure_collections(host).await.map_err(Response::internal_error)?;
    check_people(host, &input, &owner).await?;
    check_limits(host, &input, now).await?;

    let conversation = open_conversation(host, &input.contact_did).await?;
    let question = sign_question(host, principal, &input, &conversation, now).await?;
    let mut row = SentRow {
        question_id: question.question_id.clone(),
        record_id: question.record_id,
        conversation: conversation.clone(),
        subject_did: input.subject_did,
        contact_did: input.contact_did,
        asked_at_secs: now,
        expires_at_secs: question.expires_at_secs,
        state: SentState::NotSent,
        of: None,
        arrived: Vec::new(),
        own_cards: Vec::new(),
        cards_done: false,
    };
    // Stored before the send, so that a stop in between cannot leave a sent
    // question that nobody knows.
    put_row(host, SENT, &row.question_id, &row).await.map_err(Response::internal_error)?;

    let card = OutgoingCard {
        card_type: RECORD_REPUTATION_QUESTION,
        version: QUESTION_VERSION,
        envelope: &question.envelope,
        send: &[],
        view: &[],
    };
    let (message_id, _, _) = send_card_and_file(host, &conversation, &card, now, None).await;
    if !message_id.is_empty() {
        row.state = SentState::Sent;
        row.own_cards.push(OwnCard::new(message_id));
        put_row(host, SENT, &row.question_id, &row).await.map_err(Response::internal_error)?;
    }
    Ok(AskContactOutput {
        question_id: row.question_id,
        state: row.state,
        expires_at_secs: row.expires_at_secs,
    })
}

async fn check_people<H: AppHost>(
    host: &H,
    input: &AskContactInput,
    owner: &str,
) -> Result<(), Response> {
    if input.subject_did == owner {
        return Err(refusal("subject-is-owner"));
    }
    if input.contact_did == input.subject_did {
        return Err(refusal("contact-is-subject"));
    }
    let contact = call_sibling::<_, ContactKeyInput, Option<ContactRow>>(
        host,
        services::PROFILE,
        "contacts.get",
        &ContactKeyInput { person_did: input.contact_did.clone() },
    )
    .await
    .map_err(sibling_response)?;
    match contact {
        Some(row) if !row.conversation_address.is_empty() => Ok(()),
        _ => Err(refusal("not-a-contact")),
    }
}

/// A question that did not go does not count, so that the person can ask
/// again.
async fn check_limits<H: AppHost>(
    host: &H,
    input: &AskContactInput,
    now: u64,
) -> Result<(), Response> {
    let mut about = 0;
    for row in
        store::sent_about(host, &input.subject_did).await.map_err(Response::internal_error)?
    {
        if row.state != SentState::Sent || row.expires_at_secs <= now {
            continue;
        }
        if store::answer_is_lost(host, &row).await.map_err(Response::internal_error)? {
            continue;
        }
        if row.contact_did == input.contact_did {
            return Err(refusal("already-asked"));
        }
        about += 1;
    }
    if about >= MAX_CONTACTS_PER_SUBJECT {
        return Err(refusal("too-many-contacts"));
    }

    let since = now.saturating_sub(DAY_SECS);
    let filter = serde_json::json!({ "expires_at_secs": { "$gt": now } }).to_string();
    let recent: Vec<SentRow> =
        paging::query_all(host, SENT, Some(filter)).await.map_err(Response::internal_error)?;
    let today = recent
        .iter()
        .filter(|row| row.contact_did == input.contact_did)
        .filter(|row| row.state == SentState::Sent && row.asked_at_secs > since)
        .count();
    if today >= MAX_QUESTIONS_PER_CONTACT_PER_DAY {
        return Err(refusal("too-many-questions"));
    }
    Ok(())
}

async fn open_conversation<H: AppHost>(host: &H, contact_did: &str) -> Result<String, Response> {
    #[derive(Deserialize)]
    struct Opened {
        conversation_id: String,
    }
    let opened: Opened = call_sibling(
        host,
        services::CONVERSATION,
        "conversation.open",
        &serde_json::json!({ "person_did": contact_did }),
    )
    .await
    .map_err(sibling_response)?;
    Ok(opened.conversation_id)
}

fn sibling_response(error: SiblingError) -> Response {
    match error {
        SiblingError::Refused(r) => Response::err(r.code, r.message),
        other => Response::internal_error(other.to_string()),
    }
}

struct SignedQuestion {
    question_id: String,
    record_id: String,
    envelope: String,
    expires_at_secs: u64,
}

async fn sign_question<H: AppHost>(
    host: &H,
    principal: Principal,
    input: &AskContactInput,
    conversation: &str,
    now: u64,
) -> Result<SignedQuestion, Response> {
    let mut salts = disclosures::fresh_salts(host, 2).await?.into_iter();
    let (Some(salt), Some(id)) = (salts.next(), salts.next()) else {
        return Err(Response::internal_error("the host gave too few salts"));
    };
    let question_id = backup::bytes_to_hex(id.as_bytes());
    let expires_at_secs = now.saturating_add(QUESTION_LIFE_SECS);
    let payload = ReputationQuestionPayload {
        question_id: question_id.clone(),
        conversation: conversation.to_string(),
        salt: backup::bytes_to_hex(salt.as_bytes()),
        subject_hash: subject_hash(salt.as_bytes(), &input.subject_did),
        expires_at_secs,
    };
    let draft = RecordDraft {
        version: QUESTION_VERSION,
        record_type: RECORD_REPUTATION_QUESTION.to_string(),
        // Never the person of the question, which the card must not name.
        subject: input.contact_did.clone(),
        payload: serde_json::to_string(&payload)
            .map_err(|e| Response::internal_error(e.to_string()))?,
        expires_at_secs: None,
        supersedes: None,
    };
    let envelope = AppSigning::sign_record(host, draft, principal)
        .await
        .map_err(|e| Response::internal_error(e.to_string()))?;
    let record_id = Envelope::from_json(&envelope)
        .and_then(|e| e.record_id())
        .map_err(|e| Response::internal_error(e.to_string()))?;
    Ok(SignedQuestion { question_id, record_id, envelope, expires_at_secs })
}
