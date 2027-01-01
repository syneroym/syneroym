//! Rows and keys for EEP transfer: A's lock, B's take row, A's own request,
//! and the issuer's answer, refusal, late and done rows.

use serde::{Deserialize, Serialize};

use crate::app::store::SendState;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockRow {
    pub agreement: String,
    pub commitment_id: String,
    pub to_did: String,
    pub part_minor: Option<i64>,
    pub refusals: Vec<String>,
    pub created_at_secs: u64,
    pub quote_expires_at_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum LockUse {
    Endorsed {
        envelope: String,
        record_id: String,
        issued_at_secs: u64,
        valid_until_secs: u64,
        after_refusals: Vec<String>,
        part_minor: Option<i64>,
    },
    Freed {
        why: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockFreeRow {
    pub why: String,
    pub at_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockAnswerRow {
    pub kind: String,
    pub record_id: String,
    pub envelope: String,
    pub envelopes: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReturningRow {
    pub agreement: String,
    pub commitment_id: String,
    pub quote_expires_at_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredAnswer {
    pub kind: String,
    pub record_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub envelopes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TakeRow {
    pub endorsement_envelope: String,
    pub endorsement_id: String,
    pub eep_id: String,
    pub version: u32,
    pub eep_record: String,
    pub refusals: Vec<String>,
    pub agreement: String,
    pub commitment_id: String,
    pub request_envelope: String,
    pub request_record_id: String,
    pub send: SendState,
    #[serde(default)]
    pub send_count: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_deposit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<StoredAnswer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closing_version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnRequestRow {
    pub agreement: String,
    pub commitment_id: String,
    pub endorsement_id: String,
    pub eep_id: String,
    pub version: u32,
    pub request_envelope: String,
    pub request_record_id: String,
    pub send: SendState,
    #[serde(default)]
    pub send_count: u32,
    #[serde(default)]
    pub created_at_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingReissueRow {
    #[serde(default)]
    pub kind: String,
    pub request_record_id: String,
    pub request_envelope: String,
    pub version_envelope: String,
    pub endorsement_envelope: String,
    pub endorsement_id: String,
    pub eep_id: String,
    pub version: u32,
    pub eep_record: String,
    pub round: u32,
    pub part_minor: Option<i64>,
    pub reply_to_request: String,
    pub reply_to_endorsement: String,
    pub arrived_at_secs: u64,
    pub created_at_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnswerOutcome {
    pub kind: String,
    pub record_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default)]
    pub envelopes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnswerRow {
    #[serde(default)]
    pub kind: String,
    pub endorsement_id: String,
    pub eep_id: String,
    pub version: u32,
    pub eep_record: String,
    pub reply_to_request: String,
    pub reply_to_endorsement: String,
    pub arrived_at_secs: u64,
    pub created_at_secs: u64,
    pub outcome: Option<AnswerOutcome>,
    #[serde(default)]
    pub pending_used_by: Option<serde_json::Value>,
    #[serde(default)]
    pub endorsement_envelope: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefusalRow {
    #[serde(default)]
    pub kind: String,
    pub eep_id: String,
    pub version: u32,
    pub eep_record: String,
    pub holder_did: String,
    pub reason: String,
    pub used_by: Option<serde_json::Value>,
    pub endorsement: Option<String>,
    pub reply_to_request: String,
    pub reply_to_endorsement: String,
    pub arrived_at_secs: u64,
    pub created_at_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefSigRow {
    #[serde(default)]
    pub kind: String,
    pub envelope: String,
    pub record_id: String,
    pub reason: String,
    pub eep_id: String,
    pub version: u32,
    pub eep_record: String,
    pub holder_did: String,
    pub endorsement: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LateRow {
    #[serde(default)]
    pub kind: String,
    pub request_record_id: String,
    pub request_envelope: String,
    pub version_envelope: String,
    pub endorsement_envelope: String,
    pub endorsement_id: String,
    pub eep_id: String,
    pub version: u32,
    pub eep_record: String,
    pub reply_to_request: String,
    pub reply_to_endorsement: String,
    pub arrived_at_secs: u64,
    pub created_at_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoneRow {
    pub kind: String,
    pub at_secs: u64,
}

#[must_use]
pub fn lock_key(eep_id: &str, version: u32, round: u32) -> String {
    format!("lock:{eep_id}:{version}:{round}")
}
#[must_use]
pub fn lockuse_key(eep_id: &str, version: u32, round: u32) -> String {
    format!("lockuse:{eep_id}:{version}:{round}")
}
#[must_use]
pub fn lockfree_key(eep_id: &str, version: u32, round: u32) -> String {
    format!("lockfree:{eep_id}:{version}:{round}")
}
#[must_use]
pub fn lockanswer_key(eep_id: &str, version: u32, round: u32) -> String {
    format!("lockanswer:{eep_id}:{version}:{round}")
}
#[must_use]
pub fn returning_key(eep_id: &str, version: u32, agreement: &str) -> String {
    format!("returning:{eep_id}:{version}:{agreement}")
}
#[must_use]
pub fn take_key(endorsement_id: &str) -> String {
    format!("take:{endorsement_id}")
}
#[must_use]
pub fn ask_key(endorsement_id: &str) -> String {
    format!("ask:{endorsement_id}")
}
#[must_use]
pub fn answer_key(endorsement_id: &str) -> String {
    format!("answer:{endorsement_id}")
}
#[must_use]
pub fn pendreissue_key(endorsement_id: &str) -> String {
    format!("pendreissue:{endorsement_id}")
}
#[must_use]
pub fn pending_reissue_key(endorsement_id: &str) -> String {
    format!("pendingreissue:{endorsement_id}")
}
#[must_use]
pub fn pending_reissue_row_key(endorsement_id: &str) -> String {
    format!("pendreissue:{endorsement_id}")
}
#[must_use]
pub fn refusal_key(eep_id: &str, version: u32) -> String {
    format!("refusal:{eep_id}:{version}")
}
#[must_use]
pub fn refsig_key(row_id: &str) -> String {
    format!("refsig:{row_id}")
}
#[must_use]
pub fn late_key(endorsement_id: &str) -> String {
    format!("late:{endorsement_id}")
}
#[must_use]
pub fn done_key(endorsement_id: &str) -> String {
    format!("done:{endorsement_id}")
}
#[must_use]
pub fn delivery_send_key(
    prefix: &str,
    request_id: &str,
    send_time: u64,
    addr_no: u32,
    chunk: usize,
) -> String {
    format!("{prefix}:{request_id}:{send_time}:{addr_no}:{chunk}")
}
