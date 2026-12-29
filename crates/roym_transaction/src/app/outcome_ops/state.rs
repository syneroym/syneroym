//! The `outcomes` rows: what this node signed for a deal's home exchange, and
//! where each record stands there.
//!
//! A row holds the signed text only while the record can still have to be
//! sent.

use serde::{Deserialize, Serialize};
use serde_json::json;
use syneroym_app_host::{
    AppHost, AppSigning,
    types::signing::{Principal, RecordDraft},
};
use syneroym_roym_core::{
    clock,
    deal::LocalText,
    envelope::Response,
    method::{
        Reply, SiblingError, call_sibling,
        exchange::reputation::{
            MAX_SEND_IDS, ReputationSend, ReputationSendsInput, ReputationSendsOutput,
            SendReputationInput, SendState,
        },
    },
    paging,
    record::{Envelope, RECORD_EVIDENCE, RECORD_RESPONSE},
    reputation::records::{EVIDENCE_VERSION, EvidencePayload, RESPONSE_VERSION, ResponsePayload},
    services,
};

use super::{OutcomeOutput, collect::Deal};
use crate::app::{OUTCOMES, get_row, put_row, refusal::refusal};

/// The code that JSON-RPC gives a bad input.
const INVALID_PARAMS: i64 = -32602;

/// The code of a row whose signed text this node no longer has.
pub(super) const SEND_LOST: &str = "send-lost";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OutcomeKind {
    Evidence,
    Response,
    Withdrawal,
    Opinion,
    OpinionResponse,
    OpinionWithdrawal,
    FinalProof,
}

impl OutcomeKind {
    pub(super) const ALL: [Self; 7] = [
        Self::Evidence,
        Self::Response,
        Self::Withdrawal,
        Self::Opinion,
        Self::OpinionResponse,
        Self::OpinionWithdrawal,
        Self::FinalProof,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OutcomeState {
    /// The exchange service of this node does not have it yet.
    NotQueued,
    Waiting,
    Accepted,
    Stopped,
    /// A final proof that is not signed yet, because nothing asks for it.
    Watching,
    /// An opinion about a deal with no home exchange. Its author keeps it.
    Kept,
}

impl OutcomeState {
    pub(super) fn is_open(self) -> bool {
        matches!(self, Self::NotQueued | Self::Waiting)
    }
}

/// The author's own words of an opinion. The person reads them while the
/// opinion is sealed, and corrects from them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpinionWords {
    pub rating: Option<u8>,
    pub text: LocalText,
    /// The record id of the work step that the opinion is about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<String>,
}

/// The latest record of one kind for one deal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OutcomeRow {
    pub agreement: String,
    pub kind: OutcomeKind,
    pub record_id: String,
    /// Absent for a deal with no home exchange.
    pub home_exchange: Option<String>,
    pub state: OutcomeState,
    pub code: Option<String>,
    pub envelope: Option<String>,
    pub receipt: Option<String>,
    pub issuer_did: Option<String>,
    pub stored_record_id: Option<String>,
    pub already_withdrawn: bool,
    /// The record that the exchange holds, as far as this node knows. The next
    /// one replaces it.
    pub latest_record_id: Option<String>,
    pub updated_at_secs: u64,
    /// The words of `latest_record_id`. Set for an opinion only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<OpinionWords>,
    /// The words of `record_id`, while the exchange does not hold that record.
    /// Kept apart, so that a refused correction does not replace the words
    /// that the exchange holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_words: Option<OpinionWords>,
}

pub(crate) fn row_id(agreement: &str, kind: OutcomeKind) -> String {
    let kind = match kind {
        OutcomeKind::Evidence => "evidence",
        OutcomeKind::Response => "response",
        OutcomeKind::Withdrawal => "withdrawal",
        OutcomeKind::Opinion => "opinion",
        OutcomeKind::OpinionResponse => "opinion-response",
        OutcomeKind::OpinionWithdrawal => "opinion-withdrawal",
        OutcomeKind::FinalProof => "final-proof",
    };
    format!("{agreement}:{kind}")
}

impl OutcomeRow {
    /// The row of a final proof that nothing asks for yet.
    pub(super) fn watching(deal: &Deal, now: u64) -> Self {
        Self {
            agreement: deal.agreement.clone(),
            kind: OutcomeKind::FinalProof,
            record_id: String::new(),
            home_exchange: deal.home_exchange.clone(),
            state: OutcomeState::Watching,
            code: None,
            envelope: None,
            receipt: None,
            issuer_did: None,
            stored_record_id: None,
            already_withdrawn: false,
            latest_record_id: None,
            updated_at_secs: now,
            words: None,
            new_words: None,
        }
    }

    /// The words to show: those of the version that the exchange holds, or,
    /// while it holds none, those of the version written last.
    pub(super) fn shown_words(&self) -> Option<&OpinionWords> {
        match self.latest_record_id {
            Some(_) => self.words.as_ref(),
            None => self.new_words.as_ref(),
        }
    }

    /// Notes that the exchange holds `record_id`. The words of a record that
    /// this row did not write are not known.
    fn hold(&mut self, record_id: String) {
        if self.latest_record_id.as_ref() == Some(&record_id) {
            return;
        }
        let new_words = self.new_words.take_if(|_| record_id == self.record_id);
        self.words = new_words;
        self.latest_record_id = Some(record_id);
    }

    fn id(&self) -> String {
        row_id(&self.agreement, self.kind)
    }

    /// Back to waiting for a reason to sign.
    pub(super) fn watch_again(&mut self) {
        self.state = OutcomeState::Watching;
        self.record_id.clear();
        self.code = None;
        self.envelope = None;
    }

    pub(super) fn stop(&mut self, code: &str) {
        self.state = OutcomeState::Stopped;
        self.code = Some(code.to_string());
        self.envelope = None;
    }

    fn apply(&mut self, send: ReputationSend) {
        self.state = match send.state {
            SendState::Waiting => OutcomeState::Waiting,
            SendState::Accepted => OutcomeState::Accepted,
            SendState::Stopped => OutcomeState::Stopped,
        };
        self.code = send.code;
        self.receipt = send.receipt;
        self.issuer_did = send.issuer_did;
        self.already_withdrawn = send.already_withdrawn;
        self.stored_record_id = send.stored_record_id;
        if self.state == OutcomeState::Accepted {
            self.hold(self.record_id.clone());
        } else if let Some(stored) = self.stored_record_id.clone() {
            self.hold(stored);
        }
        if !self.state.is_open() {
            self.envelope = None;
        }
    }
}

/// A record that is ready to sign.
pub(super) struct Draft {
    kind: OutcomeKind,
    record_type: &'static str,
    version: u32,
    subject: String,
    payload: String,
    supersedes: Option<String>,
    words: Option<OpinionWords>,
}

impl Draft {
    pub(super) fn new<P: Serialize>(
        kind: OutcomeKind,
        (record_type, version): (&'static str, u32),
        subject: String,
        payload: &P,
        supersedes: Option<String>,
    ) -> Result<Self, Response> {
        let payload =
            serde_json::to_string(payload).map_err(|e| Response::internal_error(e.to_string()))?;
        Ok(Self { kind, record_type, version, subject, payload, supersedes, words: None })
    }

    /// Keeps the author's words with the row.
    pub(super) fn with_words(mut self, words: OpinionWords) -> Self {
        self.words = Some(words);
        self
    }

    pub(super) fn evidence(
        deal: &Deal,
        payload: &EvidencePayload,
        prior: Option<&OutcomeRow>,
    ) -> Result<Self, Response> {
        Self::new(
            OutcomeKind::Evidence,
            (RECORD_EVIDENCE, EVIDENCE_VERSION),
            deal.other.clone(),
            payload,
            prior.and_then(|row| row.latest_record_id.clone()),
        )
    }

    pub(super) fn response(
        deal: &Deal,
        payload: &ResponsePayload,
        prior: Option<&OutcomeRow>,
    ) -> Result<Self, Response> {
        Self::new(
            OutcomeKind::Response,
            (RECORD_RESPONSE, RESPONSE_VERSION),
            deal.owner.clone(),
            payload,
            prior.and_then(|row| row.latest_record_id.clone()),
        )
    }
}

/// The rows of one deal, at most one for each kind of record.
pub(super) async fn rows<H: AppHost>(
    host: &H,
    agreement: &str,
) -> Result<Vec<OutcomeRow>, Response> {
    let mut rows = Vec::new();
    for kind in OutcomeKind::ALL {
        let row: Option<OutcomeRow> = get_row(host, OUTCOMES, &row_id(agreement, kind))
            .await
            .map_err(Response::internal_error)?;
        rows.extend(row);
    }
    Ok(rows)
}

/// The row that a new record takes over. While one is on its way, there is no
/// second one, so a replacement always names a record that the exchange holds.
pub(super) async fn ready<H: AppHost>(
    host: &H,
    agreement: &str,
    kind: OutcomeKind,
) -> Result<Option<OutcomeRow>, Response> {
    let row: Option<OutcomeRow> = get_row(host, OUTCOMES, &row_id(agreement, kind))
        .await
        .map_err(Response::internal_error)?;
    if row.as_ref().is_some_and(|row| row.state.is_open()) {
        return Err(refusal("outcome-in-progress"));
    }
    Ok(row)
}

pub(super) async fn sign_and_queue<H: AppHost>(
    host: &H,
    deal: &Deal,
    draft: Draft,
    prior: Option<OutcomeRow>,
    principal: Principal,
    left_out: Vec<String>,
) -> Reply<OutcomeOutput> {
    let (envelope, record_id) = sign(host, &draft, principal).await?;
    let kept = deal.home_exchange.is_none();
    let mut row = OutcomeRow {
        agreement: deal.agreement.clone(),
        kind: draft.kind,
        record_id: record_id.clone(),
        home_exchange: deal.home_exchange.clone(),
        state: if kept { OutcomeState::Kept } else { OutcomeState::NotQueued },
        code: None,
        envelope: Some(envelope),
        receipt: None,
        issuer_did: None,
        stored_record_id: None,
        already_withdrawn: false,
        latest_record_id: prior.as_ref().and_then(|row| row.latest_record_id.clone()),
        updated_at_secs: clock::now_secs(),
        words: prior.and_then(|row| row.words),
        new_words: draft.words.clone(),
    };
    if kept {
        // The next version of a kept record replaces this one.
        row.hold(record_id.clone());
        save(host, &row).await.map_err(Response::internal_error)?;
        return Ok(OutcomeOutput { record_id, left_out, state: row.state });
    }
    // Written before the call, so that the drive can send it after a crash.
    save(host, &row).await.map_err(Response::internal_error)?;
    queue(host, &mut row).await;
    save(host, &row).await.map_err(Response::internal_error)?;
    Ok(OutcomeOutput { record_id, left_out, state: row.state })
}

async fn sign<H: AppHost>(
    host: &H,
    draft: &Draft,
    principal: Principal,
) -> Result<(String, String), Response> {
    let record = RecordDraft {
        version: draft.version,
        record_type: draft.record_type.to_string(),
        subject: draft.subject.clone(),
        payload: draft.payload.clone(),
        expires_at_secs: None,
        supersedes: draft.supersedes.clone(),
    };
    let envelope = AppSigning::sign_record(host, record, principal)
        .await
        .map_err(|e| Response::invalid_params(e.to_string()))?;
    let record_id = Envelope::from_json(&envelope)
        .and_then(|e| e.record_id())
        .map_err(|e| Response::internal_error(e.to_string()))?;
    Ok((envelope, record_id))
}

pub(super) async fn save<H: AppHost>(host: &H, row: &OutcomeRow) -> Result<(), String> {
    put_row(host, OUTCOMES, &row.id(), row).await
}

/// Hands the signed text to the exchange service of this node, which sends it.
/// A call that fails leaves the row for the drive.
async fn queue<H: AppHost>(host: &H, row: &mut OutcomeRow) {
    let (Some(envelope), Some(home_exchange)) = (row.envelope.clone(), row.home_exchange.clone())
    else {
        row.stop(SEND_LOST);
        return;
    };
    let input = SendReputationInput { envelope, home_exchange };
    let sent: Result<ReputationSend, SiblingError> =
        call_sibling(host, services::EXCHANGE, "exchange.send-reputation", &input).await;
    match sent {
        Ok(send) => row.apply(send),
        // The same text gets the same refusal every time.
        Err(SiblingError::Refused(error)) if error.code == INVALID_PARAMS => {
            let code = error.data.as_ref().and_then(|d| d["code"].as_str());
            row.stop(code.unwrap_or(&error.message));
        }
        Err(_) => {}
    }
}

/// Takes the receipts and the states of the records that are on their way.
pub(crate) async fn sync<H: AppHost>(host: &H, warnings: &mut Vec<String>) {
    if let Err(error) = sync_open(host).await {
        warnings.push(format!("outcomes: {error}"));
    }
}

async fn sync_open<H: AppHost>(host: &H) -> Result<(), String> {
    let mut open = Vec::new();
    for state in [OutcomeState::NotQueued, OutcomeState::Waiting] {
        let filter = Some(json!({ "state": state }).to_string());
        let rows: Vec<OutcomeRow> = paging::filter_map(host, OUTCOMES, filter, |row| {
            serde_json::from_slice(&row.payload).ok()
        })
        .await?;
        open.extend(rows);
    }
    for rows in open.chunks_mut(MAX_SEND_IDS) {
        let record_ids = Some(rows.iter().map(|r| r.record_id.clone()).collect());
        let answer: ReputationSendsOutput = call_sibling(
            host,
            services::EXCHANGE,
            "exchange.reputation-sends",
            &ReputationSendsInput { record_ids },
        )
        .await
        .map_err(|e| e.to_string())?;
        for row in rows {
            let before = row.clone();
            match answer.sends.iter().find(|send| send.record_id == row.record_id) {
                Some(send) => row.apply(send.clone()),
                // The same record again changes nothing at the home exchange.
                None => queue(host, row).await,
            }
            if *row != before {
                row.updated_at_secs = clock::now_secs();
                save(host, row).await?;
            }
        }
    }
    Ok(())
}
