//! Input and output types for the EEP transfer methods.

use serde::{Deserialize, Serialize};

use crate::eep::transfer::EepTransferTerms;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReissueInput {
    pub request: String,
    pub version: String,
    pub endorsement: String,
    #[serde(default)]
    pub refusals: Vec<String>,
    #[serde(default)]
    pub first_deposit: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TransferSide {
    Giver,
    Receiver,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransferCheckInput {
    pub side: TransferSide,
    pub terms: EepTransferTerms,
    pub currency: String,
    pub giver_did: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransferCheckOutput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issuer_mailbox: Option<String>,
    pub expires_at_secs: u64,
    pub home_exchange: Option<String>,
    pub revocation: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransferLockInput {
    pub agreement: String,
    pub commitment_id: String,
    pub terms: EepTransferTerms,
    pub to_did: String,
    pub quote_expires_at_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransferLockOutput {
    pub round: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransferUnlockInput {
    pub agreement: String,
    pub commitment_id: String,
    pub why: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EndorseInput {
    pub agreement: String,
    pub commitment_id: String,
    pub track_end_secs: u64,
    #[serde(default)]
    pub existing: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EndorseOutput {
    pub envelope: String,
    pub record_id: String,
    pub valid_until_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TakeInput {
    pub agreement: String,
    pub commitment_id: String,
    pub endorsement: String,
    pub version: String,
    #[serde(default)]
    pub refusals: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TakeOutput {
    pub request_record_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransferStateInput {
    pub agreement: String,
    pub commitment_id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LockWord {
    None,
    Held,
    Endorsed,
    Freed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EndorsementView {
    pub envelope: String,
    pub record_id: String,
    pub issued_at_secs: u64,
    pub valid_until_secs: u64,
    pub after_refusals: Vec<String>,
    pub part_minor: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum TransferAnswer {
    Reissued { record_id: String, envelopes: Vec<String> },
    Refused { record_id: String, reason: String, envelope: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransferStateOutput {
    pub lock: LockWord,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endorsement: Option<EndorsementView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<TransferAnswer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_at_secs: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issuer_got_it_at_secs: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DoubleSpendProofInput {
    pub a: String,
    pub b: String,
    #[serde(default)]
    pub refusals: Vec<String>,
    #[serde(default)]
    pub used: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoubleSpendProofOutput {
    pub proof: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AskAgainInput {
    pub agreement: String,
    pub commitment_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForDeal {
    pub agreement: String,
    pub commitment_id: String,
    pub quote_expires_at_secs: u64,
}
