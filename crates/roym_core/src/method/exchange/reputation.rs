//! Inputs and outputs of the exchange's methods for records about deals.
//! Inputs that come over the wire accept a field they do not know, so a newer
//! node can send more. Inputs that only the owner sends refuse it.

use serde::{Deserialize, Serialize};

use crate::{
    backup::Bundle,
    deal::LocalText,
    membership::{MembershipLabel, MembershipPair},
    method::exchange::{
        friends::PartOutcome,
        opinions::{OpinionItem, OpinionTotals, ReadOpinionItem},
    },
    presentation::PresentationView,
    reputation::{eep_records::CheckedEeps, records::WithdrawalLabel},
};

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
    /// Where the next page of opinions starts. With neither cursor the first
    /// pages of both lists are answered, and with one cursor only its list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opinions_cursor: Option<String>,
    /// Steps the read may still take to friend exchanges.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hops: Option<u8>,
    /// Time this exchange has for the whole answer, in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget_ms: Option<u32>,
    /// The exchanges this read already went through.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub visited: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EvidenceOutput {
    pub records: Vec<EvidenceItem>,
    pub totals: EvidenceTotals,
    #[serde(default)]
    pub memberships: Vec<MembershipPair>,
    /// People whose membership pairs are too large to send.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub memberships_left_out: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
    /// Published opinions about the subject.
    #[serde(default)]
    pub opinions: Vec<OpinionItem>,
    #[serde(default)]
    pub opinion_totals: OpinionTotals,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_opinions_cursor: Option<String>,
    /// What each friend exchange that was asked holds.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<EvidencePart>,
    /// Said in the part of a friend: there is a next page, or something was
    /// left out.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub truncated: bool,
}

/// What one friend exchange answered, passed on as it came. It has no cursor:
/// a direct read starts at the first page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvidencePart {
    pub source: String,
    pub outcome: PartOutcome,
    #[serde(default)]
    pub records: Vec<EvidenceItem>,
    /// Absent unless the outcome is `ok`: a zero would say something about the
    /// subject that nobody said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub totals: Option<EvidenceTotals>,
    #[serde(default)]
    pub memberships: Vec<MembershipPair>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub memberships_left_out: Vec<String>,
    #[serde(default)]
    pub opinions: Vec<OpinionItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opinion_totals: Option<OpinionTotals>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub truncated: bool,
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

/// The most records that one question about kept sends may name, and the most
/// sends listed in one answer.
pub const MAX_SEND_IDS: usize = 100;
pub const MAX_LISTED_SENDS: usize = 200;

/// A signed record of this node, to be sent to its deal's home exchange.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SendReputationInput {
    pub envelope: String,
    pub home_exchange: String,
}

/// Where a kept send stands. `accepted` needs a receipt that was checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SendState {
    Waiting,
    Accepted,
    Stopped,
}

/// One kept send, without the signed record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReputationSend {
    pub record_id: String,
    pub home_exchange: String,
    pub state: SendState,
    /// Why the send stopped, or why it waits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// The id of the record that the exchange holds, when it refused this one
    /// as not the latest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stored_record_id: Option<String>,
    /// The signer that the exchange names for its receipts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issuer_did: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receipt: Option<String>,
    /// The record was withdrawn before, and the receipt is for that
    /// withdrawal.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub already_withdrawn: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReputationSendsInput {
    /// Only these sends. All kept sends when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record_ids: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReputationSendsOutput {
    pub sends: Vec<ReputationSend>,
    /// True when more sends are kept than the answer holds.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub truncated: bool,
}

/// The most records that one read may ask to have checked by their ids.
pub const MAX_READ_RECORD_IDS: usize = 20;

/// Asks this node to read an exchange's records about a subject and check them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadEvidenceInput {
    pub exchange: String,
    pub subject_did: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opinions_cursor: Option<String>,
    /// Only these records of the page are checked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record_ids: Option<Vec<String>>,
    /// With 1, the exchange also asks its friend exchanges, one step far. It
    /// goes with a first page only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hops: Option<u8>,
}

/// What this node found when it checked one part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CheckState {
    Checked,
    Failed,
    NotChecked,
}

/// One page of records, each with what this node found. The totals are the
/// exchange's own count.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadEvidenceOutput {
    pub records: Vec<ReadEvidenceItem>,
    pub totals: EvidenceTotals,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
    #[serde(default)]
    pub opinions: Vec<ReadOpinionItem>,
    #[serde(default)]
    pub opinion_totals: OpinionTotals,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_opinions_cursor: Option<String>,
    /// What the friends of the exchange hold, one part each.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<ReadEvidencePart>,
}

/// What one friend exchange answered, checked against that exchange. The totals
/// are the friend's own count, and are absent when it did not answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadEvidencePart {
    pub source: String,
    pub outcome: PartOutcome,
    #[serde(default)]
    pub records: Vec<ReadEvidenceItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub totals: Option<EvidenceTotals>,
    #[serde(default)]
    pub opinions: Vec<ReadOpinionItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opinion_totals: Option<OpinionTotals>,
    /// The friend left something out to keep its part small.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub truncated: bool,
}

/// One record. The ids and times are what the exchange says about it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadEvidenceItem {
    pub record_id: String,
    pub publisher_did: String,
    pub received_at_secs: u64,
    pub first_received_at_secs: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_received_changed_at_secs: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed_at_secs: Option<u64>,
    pub state: CheckState,
    /// Why the record failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// The publisher's membership, as the reader's trusted authorities see it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub membership: Option<MembershipLabel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record: Option<ReadRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response: Option<ReadAttached<ReadResponse>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withdrawal: Option<ReadAttached<WithdrawalLabel>>,
}

/// What a checked record shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadRecord {
    pub view: PresentationView,
    pub eep: CheckedEeps,
    /// The commitments that the publisher says it did not receive.
    #[serde(default)]
    pub not_received: Vec<String>,
}

/// What a checked response shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadResponse {
    pub text: LocalText,
    pub view: PresentationView,
    pub eep: CheckedEeps,
}

/// A response or a withdrawal. Only a checked one has content, and one that
/// failed changes nothing in the record beside it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadAttached<T> {
    pub record_id: String,
    pub received_at_secs: u64,
    /// The version of the record it was written for.
    pub for_record_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed_at_secs: Option<u64>,
    pub state: CheckState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(default = "Option::default", skip_serializing_if = "Option::is_none")]
    pub content: Option<T>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadCounterpartySetsInput {
    pub exchange: String,
    pub dids: Vec<String>,
}

/// The sets as the exchange states them. Nothing here is signed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadCounterpartySetsOutput {
    pub source: String,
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
