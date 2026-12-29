//! The records that this node sends to a home exchange. A row keeps the signed
//! text only while the send waits. `exchange.drive` makes the calls.

use serde::{Deserialize, Serialize};
use syneroym_app_host::{AppDataLayer, AppEvents, AppHost, types::data_layer::IndexType};
use syneroym_roym_core::{
    clock,
    envelope::Response,
    method::{
        Reply,
        exchange::reputation::{
            MAX_LISTED_SENDS, MAX_SEND_IDS, ReputationSend, ReputationSendsInput,
            ReputationSendsOutput, SendReputationInput, SendState,
        },
    },
    paging::Pages,
    record::{
        Envelope, RECORD_EVIDENCE, RECORD_FINAL_PROOF, RECORD_OPINION, RECORD_RESPONSE,
        RECORD_WITHDRAWAL,
    },
    reputation::check,
};

use super::super::{
    REPUTATION_SENDS, ensure_coll, evidence::check_refusal, get_json, idx, put_json,
};

/// Rows read per page. A row may hold a signed record of 64 KiB.
const PAGE: u32 = 20;

/// Which write the record is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(in crate::app) enum SendKind {
    Evidence,
    Response,
    Withdrawal,
    Opinion,
    FinalProof,
}

impl SendKind {
    pub(in crate::app) fn method(self) -> &'static str {
        match self {
            Self::Evidence => "exchange.publish-evidence",
            Self::Response => "exchange.respond",
            Self::Withdrawal => "exchange.withdraw",
            Self::Opinion => "exchange.write-opinion",
            Self::FinalProof => "exchange.report-final",
        }
    }
}

/// What the receipt of a record must name besides the record itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::app) struct ReceiptAbout {
    pub agreement: String,
    pub subject_did: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::app) struct SendRow {
    pub record_id: String,
    pub kind: SendKind,
    pub home_exchange: String,
    pub state: SendState,
    pub code: Option<String>,
    pub stored_record_id: Option<String>,
    /// Set by the first call of an attempt and cleared before the next one,
    /// so that it is never old.
    pub issuer_did: Option<String>,
    pub receipt: Option<String>,
    pub already_withdrawn: bool,
    pub about: ReceiptAbout,
    pub envelope: Option<String>,
    pub queued_at_secs: u64,
    pub tries: u32,
    pub next_try_secs: u64,
    pub ended_at_secs: Option<u64>,
}

impl SendRow {
    /// The send is over, so the signed text is not needed again.
    pub(in crate::app) fn end(&mut self, state: SendState, now: u64) {
        self.state = state;
        self.envelope = None;
        self.ended_at_secs = Some(now);
    }

    pub(in crate::app) fn view(self) -> ReputationSend {
        ReputationSend {
            record_id: self.record_id,
            home_exchange: self.home_exchange,
            state: self.state,
            code: self.code,
            stored_record_id: self.stored_record_id,
            issuer_did: self.issuer_did,
            receipt: self.receipt,
            already_withdrawn: self.already_withdrawn,
        }
    }
}

pub(in crate::app) async fn ensure<H: AppHost>(host: &H) -> Result<(), String> {
    let indexes = [
        idx("state", IndexType::String),
        idx("next_try_secs", IndexType::Numeric),
        idx("ended_at_secs", IndexType::Numeric),
    ];
    ensure_coll(host, REPUTATION_SENDS, &indexes).await
}

pub(in crate::app) async fn load<H: AppHost>(
    host: &H,
    record_id: &str,
) -> Result<Option<SendRow>, String> {
    get_json(host, REPUTATION_SENDS, record_id).await
}

pub(in crate::app) async fn store<H: AppHost>(host: &H, row: &SendRow) -> Result<(), String> {
    put_json(host, REPUTATION_SENDS, &row.record_id, row).await
}

pub(in crate::app) async fn remove<H: AppHost>(host: &H, record_id: &str) -> Result<(), String> {
    AppDataLayer::delete(host, REPUTATION_SENDS.to_string(), record_id.to_string())
        .await
        .map_err(|e| e.to_string())
}

/// What a signed record says about itself, after its signature was checked.
struct Opened {
    record_id: String,
    kind: SendKind,
    about: ReceiptAbout,
}

fn open(envelope: &str, now: u64) -> Result<Opened, Response> {
    let record_type = Envelope::from_json(envelope)
        .map_err(|_| Response::invalid_params("the record is not readable"))?
        .record_type;
    let (record_id, kind, agreement, subject_did) = match record_type.as_str() {
        RECORD_EVIDENCE => {
            let opened = check::open_evidence(envelope, now).map_err(check_refusal)?;
            let payload = opened.payload;
            (opened.record_id, SendKind::Evidence, payload.agreement, payload.subject_did)
        }
        RECORD_RESPONSE => {
            let opened = check::open_response(envelope, now).map_err(check_refusal)?;
            // The signer of a response is the subject of the record it answers.
            let agreement = opened.payload.agreement;
            (opened.record_id, SendKind::Response, agreement, opened.signer_did)
        }
        RECORD_WITHDRAWAL => {
            let opened = check::open_withdrawal(envelope, now).map_err(check_refusal)?;
            let payload = opened.payload;
            (opened.record_id, SendKind::Withdrawal, payload.agreement, payload.subject_did)
        }
        RECORD_OPINION => {
            let opened = check::open_opinion(envelope, now).map_err(check_refusal)?;
            let payload = opened.payload;
            (opened.record_id, SendKind::Opinion, payload.agreement, payload.subject_did)
        }
        RECORD_FINAL_PROOF => {
            let opened = check::open_final_proof(envelope, now).map_err(check_refusal)?;
            // Its receipt names the person who signed it.
            let agreement = opened.payload.agreement;
            (opened.record_id, SendKind::FinalProof, agreement, opened.signer_did)
        }
        _ => return Err(Response::invalid_params("not a record that a home exchange takes")),
    };
    Ok(Opened { record_id, kind, about: ReceiptAbout { agreement, subject_did } })
}

pub(crate) async fn send_reputation<H: AppHost>(
    host: &H,
    input: SendReputationInput,
) -> Reply<ReputationSend> {
    if !input.home_exchange.starts_with("did:") {
        return Err(Response::invalid_params("home_exchange is not a DID"));
    }
    let now = clock::now_secs();
    let opened = open(&input.envelope, now)?;
    ensure(host).await.map_err(Response::internal_error)?;
    if let Some(row) = load(host, &opened.record_id).await.map_err(Response::internal_error)? {
        return Ok(row.view());
    }
    let row = SendRow {
        record_id: opened.record_id,
        kind: opened.kind,
        home_exchange: input.home_exchange,
        state: SendState::Waiting,
        code: None,
        stored_record_id: None,
        issuer_did: None,
        receipt: None,
        already_withdrawn: false,
        about: opened.about,
        envelope: Some(input.envelope),
        queued_at_secs: now,
        tries: 0,
        next_try_secs: now,
        ended_at_secs: None,
    };
    store(host, &row).await.map_err(Response::internal_error)?;
    // Wakes the drive. It also runs on a timer, so a lost event only delays
    // the send.
    let _ = AppEvents::record_event(host, "exchange.job".to_string(), row.record_id.clone(), None)
        .await;
    Ok(row.view())
}

pub(crate) async fn reputation_sends<H: AppHost>(
    host: &H,
    input: ReputationSendsInput,
) -> Reply<ReputationSendsOutput> {
    ensure(host).await.map_err(Response::internal_error)?;
    let rows = match input.record_ids {
        Some(ids) => named(host, &ids).await?,
        None => all(host).await.map_err(Response::internal_error)?,
    };
    let truncated = rows.len() > MAX_LISTED_SENDS;
    let sends = rows.into_iter().take(MAX_LISTED_SENDS).collect();
    Ok(ReputationSendsOutput { sends, truncated })
}

/// The kept sends with these ids. An id that is not kept is left out.
async fn named<H: AppHost>(host: &H, ids: &[String]) -> Result<Vec<ReputationSend>, Response> {
    if ids.len() > MAX_SEND_IDS {
        return Err(Response::invalid_params("too many record ids"));
    }
    let mut sends = Vec::new();
    for id in ids {
        if let Some(row) = load(host, id).await.map_err(Response::internal_error)? {
            sends.push(row.view());
        }
    }
    Ok(sends)
}

/// One row more than an answer holds, so that the answer can say it is short.
async fn all<H: AppHost>(host: &H) -> Result<Vec<ReputationSend>, String> {
    let mut sends = Vec::new();
    let mut pages = Pages::new(host, REPUTATION_SENDS, None).with_page_size(PAGE);
    while let Some(records) = pages.next_page().await? {
        for record in records {
            let row: SendRow =
                serde_json::from_slice(&record.payload).map_err(|e| e.to_string())?;
            sends.push(row.view());
        }
        if sends.len() > MAX_LISTED_SENDS {
            break;
        }
    }
    Ok(sends)
}
