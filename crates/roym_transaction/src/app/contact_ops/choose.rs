//! The questions that wait for the owner, what the owner may send for one,
//! and ending an answer.

use std::cmp::Reverse;

use serde::{Deserialize, Serialize};
use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    backup, clock,
    envelope::Response,
    method::{NoParams, Reply},
    paging,
    progress::AgreementState,
    reputation::contact::AnswerKind,
    signing,
};

use super::{
    receive::{formed_parties, match_party},
    settings::{self, AnswerContacts},
    store::{self, RECEIVED, ReceivedRow, ReceivedState},
};
use crate::app::{
    AGREEMENTS, AgreementRow, OUTCOMES, ensure_collections, get_row,
    outcome_ops::state::{self, OutcomeKind, OutcomeRow, OutcomeState},
    put_row,
    refusal::refusal,
};

/// The most questions that one call lists.
const MAX_LISTED: usize = 100;
/// The most deals with the person that the form offers.
const MAX_OFFERED_DEALS: usize = 20;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuestionKey {
    pub asker_did: String,
    pub question_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaitingQuestion {
    pub asker_did: String,
    pub question_id: String,
    pub conversation: String,
    pub subject_did: String,
    pub expires_at_secs: u64,
    pub state: ReceivedState,
    /// The number of cards the owner chose, once one was noted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<u32>,
    /// How many of them went.
    pub sent: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContactQuestionsOutput {
    pub questions: Vec<WaitingQuestion>,
}

/// Where an opinion of the owner about a deal can be read from.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "at", rename_all = "kebab-case")]
pub enum OfferedOpinion {
    /// Only this node has it, so it can be shown as it is.
    Kept,
    /// The home exchange has it. Whether others can read it is asked when the
    /// owner chooses it.
    AtExchange { home_exchange: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OfferedDeal {
    pub agreement: String,
    pub formed_at_secs: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<AgreementState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opinion: Option<OfferedOpinion>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotedView {
    pub kind: AnswerKind,
    pub agreement: String,
    pub part: u32,
    pub sent: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContactQuestionOutput {
    pub asker_did: String,
    pub question_id: String,
    pub conversation: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject_did: Option<String>,
    pub expires_at_secs: u64,
    pub state: ReceivedState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<u32>,
    pub deals: Vec<OfferedDeal>,
    pub items: Vec<NotedView>,
}

pub async fn contact_questions<H: AppHost>(
    host: &H,
    _input: NoParams,
) -> Reply<ContactQuestionsOutput> {
    contact_questions_at(host, clock::now_secs()).await
}

pub(crate) async fn contact_questions_at<H: AppHost>(
    host: &H,
    now: u64,
) -> Reply<ContactQuestionsOutput> {
    ensure_collections(host).await.map_err(Response::internal_error)?;
    let asked = settings::answer_contacts(host).await.map_err(Response::internal_error)?;
    if asked != AnswerContacts::Ask {
        return Ok(ContactQuestionsOutput { questions: Vec::new() });
    }
    let filter = json!({ "expires_at_secs": { "$gt": now } }).to_string();
    let mut rows: Vec<ReceivedRow> =
        paging::query_all(host, RECEIVED, Some(filter)).await.map_err(Response::internal_error)?;
    look_again(host, &mut rows).await.map_err(Response::internal_error)?;
    rows.sort_by_key(|row| Reverse(row.received_at_secs));
    let questions = rows.into_iter().filter_map(waiting_view).take(MAX_LISTED).collect();
    Ok(ContactQuestionsOutput { questions })
}

/// A deal can form after its question was filed, so a question with no match
/// is checked again. One read of the deals serves all of them.
async fn look_again<H: AppHost>(host: &H, rows: &mut [ReceivedRow]) -> Result<(), String> {
    let unmatched = |row: &&mut ReceivedRow| row.state == ReceivedState::NoMatch;
    if !rows.iter().any(|row| row.state == ReceivedState::NoMatch) {
        return Ok(());
    }
    let parties = formed_parties(host).await?;
    for row in rows.iter_mut().filter(unmatched).take(MAX_LISTED) {
        // A row that cannot be read must not hide the other questions.
        let Some(salt) = backup::bytes_from_hex(&row.salt) else { continue };
        let Some(did) = match_party(&parties, &salt, &row.subject_hash) else { continue };
        row.state = ReceivedState::Waiting;
        row.subject_did = Some(did);
        let id = store::received_id(&row.asker_did, &row.question_id);
        put_row(host, RECEIVED, &id, row).await?;
    }
    Ok(())
}

fn waiting_view(row: ReceivedRow) -> Option<WaitingQuestion> {
    if !matches!(row.state, ReceivedState::Waiting | ReceivedState::Begun) {
        return None;
    }
    let sent = row.items.iter().filter(|item| item.card.is_some()).count() as u32;
    Some(WaitingQuestion {
        asker_did: row.asker_did,
        question_id: row.question_id,
        conversation: row.conversation,
        subject_did: row.subject_did?,
        expires_at_secs: row.expires_at_secs,
        state: row.state,
        of: row.of,
        sent,
    })
}

pub(super) async fn load_question<H: AppHost>(
    host: &H,
    key: &QuestionKey,
) -> Result<ReceivedRow, Response> {
    ensure_collections(host).await.map_err(Response::internal_error)?;
    let id = store::received_id(&key.asker_did, &key.question_id);
    get_row(host, RECEIVED, &id)
        .await
        .map_err(Response::internal_error)?
        .ok_or_else(|| refusal("question-unknown"))
}

pub async fn contact_question<H: AppHost>(
    host: &H,
    input: QuestionKey,
) -> Reply<ContactQuestionOutput> {
    let row = load_question(host, &input).await?;
    let owner =
        signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    let deals = match &row.subject_did {
        Some(subject) => offered_deals(host, &owner, subject).await?,
        None => Vec::new(),
    };
    let items = row
        .items
        .iter()
        .map(|item| NotedView {
            kind: item.kind,
            agreement: item.agreement.clone(),
            part: item.part,
            sent: item.card.is_some(),
        })
        .collect();
    Ok(ContactQuestionOutput {
        asker_did: row.asker_did,
        question_id: row.question_id,
        conversation: row.conversation,
        subject_did: row.subject_did,
        expires_at_secs: row.expires_at_secs,
        state: row.state,
        of: row.of,
        deals,
        items,
    })
}

/// The newest formed deals with `subject`, each with the owner's opinion
/// where there is one to show.
async fn offered_deals<H: AppHost>(
    host: &H,
    owner: &str,
    subject: &str,
) -> Result<Vec<OfferedDeal>, Response> {
    let mut deals = formed_deals_with(host, owner, subject).await?;
    deals.sort_by_key(|deal| Reverse(formed_at(deal)));
    deals.truncate(MAX_OFFERED_DEALS);
    let mut offered = Vec::with_capacity(deals.len());
    for deal in deals {
        offered.push(OfferedDeal {
            opinion: opinion_of(host, &deal).await.map_err(Response::internal_error)?,
            formed_at_secs: formed_at(&deal),
            state: deal.state,
            agreement: deal.quote_record_id,
        });
    }
    Ok(offered)
}

/// The deals with `subject` that both sides signed.
pub(super) async fn formed_deals_with<H: AppHost>(
    host: &H,
    owner: &str,
    subject: &str,
) -> Result<Vec<AgreementRow>, Response> {
    let rows: Vec<AgreementRow> =
        paging::query_all(host, AGREEMENTS, None).await.map_err(Response::internal_error)?;
    Ok(rows
        .into_iter()
        .filter(|row| row.is_formed() && row.owner_role_and_counterparty(owner).1 == subject)
        .collect())
}

/// When the second half was signed.
fn formed_at(deal: &AgreementRow) -> u64 {
    [&deal.counterparty, &deal.quote_author]
        .into_iter()
        .filter_map(|half| half.as_ref().map(|h| h.issued_at_secs))
        .max()
        .unwrap_or_default()
}

/// The owner's opinion about `deal`, unless the exchange took its withdrawal.
pub(super) async fn opinion_of<H: AppHost>(
    host: &H,
    deal: &AgreementRow,
) -> Result<Option<OfferedOpinion>, String> {
    let agreement = &deal.quote_record_id;
    let own: Option<OutcomeRow> =
        get_row(host, OUTCOMES, &state::row_id(agreement, OutcomeKind::Opinion)).await?;
    let Some(own) = own else { return Ok(None) };
    let Some(home_exchange) = deal.terms.home_exchange.clone() else {
        return Ok(own.words.is_some().then_some(OfferedOpinion::Kept));
    };
    let withdrawal_id = state::row_id(agreement, OutcomeKind::OpinionWithdrawal);
    let withdrawal: Option<OutcomeRow> = get_row(host, OUTCOMES, &withdrawal_id).await?;
    if withdrawal.is_some_and(|row| row.state == OutcomeState::Accepted) {
        return Ok(None);
    }
    Ok(Some(OfferedOpinion::AtExchange { home_exchange }))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeclineContactOutput {}

/// Ends an answer, also one that has begun. The cards that went stay with the
/// person who asked.
pub async fn decline_contact<H: AppHost>(
    host: &H,
    input: QuestionKey,
) -> Reply<DeclineContactOutput> {
    let mut row = load_question(host, &input).await?;
    match row.state {
        ReceivedState::Waiting | ReceivedState::Begun => {
            row.state = ReceivedState::Declined;
            let id = store::received_id(&row.asker_did, &row.question_id);
            put_row(host, RECEIVED, &id, &row).await.map_err(Response::internal_error)?;
        }
        ReceivedState::Declined => {}
        _ => return Err(refusal("question-closed")),
    }
    Ok(DeclineContactOutput {})
}
