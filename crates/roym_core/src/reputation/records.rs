//! The signed records that a home exchange stores and returns: what each one
//! says, and the limits its contents keep.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{deal::LocalText, image::sha256_hex, presentation::Presentation};

pub const EVIDENCE_VERSION: u32 = 1;
pub const RESPONSE_VERSION: u32 = 1;
pub const WITHDRAWAL_VERSION: u32 = 1;
pub const EXCHANGE_RECEIPT_VERSION: u32 = 1;
pub const OPINION_VERSION: u32 = 1;
pub const FINAL_PROOF_VERSION: u32 = 1;
pub const OPINION_STATE_REQUEST_VERSION: u32 = 1;

pub const MAX_EEP_RECORDS: usize = 8;
pub const MAX_NOT_RECEIVED: usize = 16;
pub const MAX_RESPONSE_RECORDS: usize = 16;
pub const MAX_REPUTATION_TEXT_BYTES: usize = 2_000;
/// The best rating. A higher rating is a better one.
pub const MAX_OPINION_RATING: u8 = 2;
/// How long a request for the state of a deal is good for after its signing.
pub const STATE_REQUEST_LIFE_SECS: u64 = 5 * 60;

/// How one party's deal with the other ended, signed by the party that shows
/// it. The other party is the subject.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvidencePayload {
    pub agreement: String,
    pub subject_did: String,
    pub home_exchange: String,
    pub presentation: Presentation,
    #[serde(default)]
    pub eep_records: Vec<String>,
    #[serde(default)]
    pub not_received: Vec<String>,
}

/// What one party says about the other after a deal, signed by the author.
/// The other party is the subject.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpinionPayload {
    pub agreement: String,
    pub subject_did: String,
    /// Absent for a deal with no home exchange: such an opinion is kept by its
    /// author.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub home_exchange: Option<String>,
    /// `0` to [`MAX_OPINION_RATING`], or no rating.
    pub rating: Option<u8>,
    pub text: LocalText,
    /// One work step of the deal that the opinion is about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<String>,
    /// The two receipt halves and, if the author has one, the latest progress
    /// report of the writer.
    pub presentation: Presentation,
}

/// A party's proof to the home exchange that its deal ended: the two receipt
/// halves and the final progress report of the writer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FinalProofPayload {
    pub agreement: String,
    pub home_exchange: String,
    pub presentation: Presentation,
}

/// Asks a home exchange where the opinions of one deal stand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpinionStateRequestPayload {
    /// [`agreement_key`] of the deal and the signer. The request names no
    /// agreement, so the two parties' requests cannot be tied to each other.
    pub agreement_key: String,
    pub exchange: String,
    /// The routing id of the service that sends the request.
    pub caller: String,
    pub issued_at_secs: u64,
}

/// What a response or a withdrawal is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Target {
    Evidence,
    Opinion,
}

/// The subject's answer to what the other party published.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResponsePayload {
    pub agreement: String,
    pub target: Target,
    pub author_did: String,
    pub text: LocalText,
    #[serde(default)]
    pub records: Vec<String>,
    #[serde(default)]
    pub eep_records: Vec<String>,
}

/// Why the publisher takes a record back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WithdrawalLabel {
    SettledOtherwise,
    Forgiven,
    ComplaintWithdrawn,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WithdrawalPayload {
    pub agreement: String,
    /// The subject of the record taken back. Any two keys can sign receipt
    /// halves over any agreement id, so the id alone does not name one record.
    pub subject_did: String,
    pub target: Target,
    pub label: WithdrawalLabel,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExchangeReceiptPayload {
    pub record_id: String,
    pub subject_did: String,
    pub agreement: String,
    pub received_at_secs: u64,
    pub exchange: String,
}

/// One key for one deal between two people, whichever of them writes: the
/// SHA-256 of the agreement id and both DIDs in order.
#[must_use]
pub fn deal_key(agreement: &str, a: &str, b: &str) -> String {
    let (first, second) = if a <= b { (a, b) } else { (b, a) };
    let parts = Value::from(vec![agreement, first, second]);
    sha256_hex(parts.to_string().as_bytes())
}

/// The key under which a home exchange finds a deal for one of its parties:
/// the SHA-256 of the agreement id followed by that party's DID.
#[must_use]
pub fn agreement_key(agreement: &str, did: &str) -> String {
    sha256_hex([agreement.as_bytes(), did.as_bytes()].concat().as_slice())
}
