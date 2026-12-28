//! Inputs and outputs of the exchange's methods for records about deals.
//! Inputs that come over the wire accept a field they do not know, so a newer
//! node can send more. Inputs that only the owner sends refuse it.

use serde::{Deserialize, Serialize};

use crate::{backup::Bundle, membership::MembershipPair};

/// The default and the largest number of records in one page of evidence.
pub const DEFAULT_EVIDENCE_PAGE: u32 = 20;
pub const MAX_EVIDENCE_PAGE: u32 = 50;
/// The most DIDs that one question about counterparties may name, and the most
/// counterparties listed for one of them.
pub const MAX_COUNTERPARTY_DIDS: usize = 20;
pub const MAX_COUNTERPARTIES: usize = 100;
/// The most signers that one call may remove.
pub const MAX_REMOVED_SIGNERS: usize = 100;

/// A signed record that a party writes at its deal's home exchange.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WriteRecordInput {
    pub envelope: String,
}

/// The exchange's signed receipt. For a second withdrawal it is the receipt of
/// the first one, so it names that record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReceiptOutput {
    pub receipt: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceInput {
    pub subject_did: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvidenceOutput {
    pub records: Vec<EvidenceItem>,
    pub totals: EvidenceTotals,
    #[serde(default)]
    pub memberships: Vec<MembershipPair>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

/// The exchange's count of the subject's records. A record removed by the
/// owner counts in none of them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceTotals {
    pub records: u64,
    pub withdrawn: u64,
    pub with_not_received: u64,
}

/// One evidence record as the exchange states it. The checked state of each
/// part is only known to a reader that checked it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceItem {
    pub record_id: String,
    pub publisher_did: String,
    /// Absent when the exchange's owner removed the signer's records.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub envelope: Option<String>,
    /// When this version was received.
    pub received_at_secs: u64,
    pub first_received_at_secs: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_received_changed_at_secs: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed_at_secs: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response: Option<AttachedItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withdrawal: Option<AttachedItem>,
}

/// A response or a withdrawal beside an evidence record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttachedItem {
    pub record_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub envelope: Option<String>,
    pub received_at_secs: u64,
    /// The version of the evidence record it was written for.
    pub for_record_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed_at_secs: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CounterpartySetsInput {
    pub dids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CounterpartySetsOutput {
    pub sets: Vec<CounterpartySet>,
}

/// Who the exchange's records name beside `did`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CounterpartySet {
    pub did: String,
    pub counterparties: Vec<String>,
    pub total: u64,
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RemoveSignerInput {
    pub signer_dids: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoveSignerOutput {
    /// Signers marked by this call.
    pub marked: u64,
    /// Records cleared by this call.
    pub cleared: u64,
    /// True while records are left for the drive to clear.
    pub more: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportEvidenceInput {
    #[serde(default)]
    pub cursor: Option<String>,
}

/// One part of the evidence records, signed as a backup bundle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExportEvidenceOutput {
    pub bundle: Bundle,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportEvidenceInput {
    pub bundle: Bundle,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportEvidenceOutput {
    pub imported: u64,
    /// Rows of keys that this node already holds in another state.
    pub skipped: u64,
}
