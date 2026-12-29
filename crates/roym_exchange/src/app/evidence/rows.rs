//! The collections for records about deals. Lists and counts read only the
//! small rows: a signed record can be as large as a whole page.

use serde::{Deserialize, Serialize};
use syneroym_app_host::{AppHost, types::data_layer::IndexType};
use syneroym_roym_core::{
    image::sha256_hex,
    reputation::records::{ExchangeReceiptPayload, Target},
};

use super::super::{ensure_coll, idx};

/// The current record of each kind for one deal, publisher and target.
pub(in crate::app) const KEYS: &str = "evidence_keys";
/// One row for each evidence record, newest first.
pub(in crate::app) const ROWS: &str = "evidence";
/// One row for each opinion. It is apart from [`ROWS`], so that no query over
/// the public records can find a sealed opinion.
pub(in crate::app) const OPINIONS: &str = "opinions";
/// The times of each deal. The row id is the deal key.
pub(in crate::app) const DEAL_TIMES: &str = "deal_times";
/// The signed text of each current record, with its receipt.
pub(in crate::app) const TEXTS: &str = "evidence_records";
/// The ids that a newer record replaced.
pub(in crate::app) const REPLACED: &str = "evidence_replaced";
/// When each issuer last had a publication here.
pub(crate) const PUBLISHERS: &str = "publishers";
/// The signers whose records the owner removed.
pub(crate) const REMOVED_SIGNERS: &str = "removed_signers";

pub(in crate::app) async fn ensure<H: AppHost>(host: &H) -> Result<(), String> {
    let by_key = [idx("key", IndexType::String)];
    let texts = [idx("key", IndexType::String), idx("unsigned", IndexType::Numeric)];
    let listed = [
        idx("subject_did", IndexType::String),
        idx("publisher_did", IndexType::String),
        idx("first_received_at_secs", IndexType::Numeric),
    ];
    let opinions = [
        idx("subject_did", IndexType::String),
        idx("publisher_did", IndexType::String),
        idx("first_received_at_secs", IndexType::Numeric),
        idx("publish_at_secs", IndexType::Numeric),
        idx("remove_after_secs", IndexType::Numeric),
    ];
    let times = [
        idx("quote_author_key", IndexType::String),
        idx("counterparty_key", IndexType::String),
        idx("remove_after_secs", IndexType::Numeric),
        idx("quote_author_unsigned", IndexType::Numeric),
        idx("counterparty_unsigned", IndexType::Numeric),
    ];
    ensure_coll(host, OPINIONS, &opinions).await?;
    ensure_coll(host, DEAL_TIMES, &times).await?;
    ensure_coll(host, KEYS, &[]).await?;
    ensure_coll(host, ROWS, &listed).await?;
    ensure_coll(host, TEXTS, &texts).await?;
    ensure_coll(host, REPLACED, &by_key).await?;
    ensure_coll(host, REMOVED_SIGNERS, &[idx("pending", IndexType::Numeric)]).await
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// The evidence record or the opinion itself.
    Record,
    Response,
    Withdrawal,
}

/// One deal and the party who published an evidence record or an opinion about
/// it. The record, its response and its withdrawal share it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct DealRecord {
    pub deal_key: String,
    pub publisher_did: String,
    pub target: Target,
}

impl DealRecord {
    /// The mark of an opinion stands before the publisher, so that all keys of
    /// one deal and publisher sort next to each other.
    pub(super) fn key(&self) -> String {
        match self.target {
            Target::Evidence => format!("{}:{}", self.deal_key, self.publisher_did),
            Target::Opinion => format!("{}:opinion:{}", self.deal_key, self.publisher_did),
        }
    }

    /// The collection of the list row.
    pub(super) fn list(&self) -> &'static str {
        match self.target {
            Target::Evidence => ROWS,
            Target::Opinion => OPINIONS,
        }
    }

    pub(super) fn key_row_id(&self, kind: Kind) -> String {
        key_row_id(&self.key(), kind)
    }

    /// The id of the list row. The first receive time is inverted, so
    /// the order of the ids is newest first.
    pub(super) fn row_id(&self, first_received_at_secs: u64) -> String {
        let inverted = u64::MAX - first_received_at_secs;
        let deal = self.deal_key.get(..32).unwrap_or(&self.deal_key);
        let publisher = sha256_hex(self.publisher_did.as_bytes());
        format!("{inverted:020}:{deal}:{}", publisher.get(..16).unwrap_or(&publisher))
    }
}

/// The deal key at the start of a key.
pub(super) fn deal_of_key(key: &str) -> &str {
    key.split_once(':').map_or(key, |(deal, _)| deal)
}

/// Whether a key is the key of an opinion. A publisher is a DID, which starts
/// with `did:`, so the mark cannot be part of one.
pub(super) fn is_opinion_key(key: &str) -> bool {
    key.split_once(':').is_some_and(|(_, rest)| rest.starts_with("opinion:"))
}

/// The id in [`KEYS`] of one kind of record about the deal and publisher of
/// `key`.
pub(super) fn key_row_id(key: &str, kind: Kind) -> String {
    let suffix = match kind {
        Kind::Record => "",
        Kind::Response => ":response",
        Kind::Withdrawal => ":withdrawal",
    };
    format!("{key}{suffix}")
}

/// Which record counts. A text that no key row names is not shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::app) struct KeyRow {
    pub record_id: String,
    pub key: String,
    /// The list row.
    pub row_id: String,
    /// Set when retention removed the record. It then refuses the key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed_at_secs: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::app) struct TextRow {
    pub envelope: String,
    pub key: String,
    /// What the receipt says.
    pub about: ExchangeReceiptPayload,
    /// Empty until the drive signed it.
    pub receipt: String,
    /// 1 while `receipt` is empty.
    pub unsigned: u8,
}

/// A signer whose records the owner removed. The row id is the DID.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::app) struct RemovedSigner {
    pub removed_at_secs: u64,
    /// 1 while records of the signer still hold their text.
    #[serde(default)]
    pub pending: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::app) struct ReplacedRow {
    pub key: String,
    /// The record that replaced the one of the row id.
    pub by: String,
}

/// What lists and counts read. The flags are 0 or 1, so the data layer can
/// add and match them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::app) struct EvidenceRow {
    pub subject_did: String,
    pub publisher_did: String,
    pub agreement: String,
    pub key: String,
    pub record_id: String,
    pub received_at_secs: u64,
    pub first_received_at_secs: u64,
    #[serde(default)]
    pub snapshot_seq: Option<u32>,
    #[serde(default)]
    pub not_received: Vec<String>,
    #[serde(default)]
    pub not_received_changed_at_secs: Option<u64>,
    #[serde(default)]
    pub response_record_id: Option<String>,
    #[serde(default)]
    pub response_received_at_secs: Option<u64>,
    #[serde(default)]
    pub response_for_record_id: Option<String>,
    #[serde(default)]
    pub response_snapshot_seq: Option<u32>,
    /// 1 after the owner removed the subject, and so the text of its response.
    #[serde(default)]
    pub response_removed: u8,
    #[serde(default)]
    pub withdrawal_record_id: Option<String>,
    #[serde(default)]
    pub withdrawal_received_at_secs: Option<u64>,
    #[serde(default)]
    pub withdrawal_for_record_id: Option<String>,
    pub withdrawn: u8,
    pub with_not_received: u8,
    /// 1 after the owner removed the publisher's records.
    pub removed: u8,
}

/// The columns that the writes read, which the list rows of both targets have.
#[derive(Debug, Clone, Default, Deserialize)]
pub(super) struct ListedRow {
    pub record_id: String,
    pub removed: u8,
    #[serde(default)]
    pub response_record_id: Option<String>,
    #[serde(default)]
    pub withdrawal_record_id: Option<String>,
    /// Only an evidence row has it.
    #[serde(default)]
    pub not_received: Vec<String>,
    /// Only an opinion row has it.
    #[serde(default)]
    pub first_record_id: Option<String>,
}

impl ListedRow {
    pub(super) fn current_id(&self, kind: Kind) -> Option<&str> {
        match kind {
            Kind::Record => Some(&self.record_id),
            Kind::Response => self.response_record_id.as_deref(),
            Kind::Withdrawal => self.withdrawal_record_id.as_deref(),
        }
    }
}
