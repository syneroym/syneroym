//! The list row of one opinion.

use serde::{Deserialize, Serialize};

/// What the windows, the lists and the counts read. The flags are 0 or 1, so
/// the data layer can add and match them. The answer and the withdrawal use the
/// column names of an evidence row, so one write patches both.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::app) struct OpinionRow {
    pub subject_did: String,
    pub publisher_did: String,
    pub agreement: String,
    pub key: String,
    pub record_id: String,
    pub received_at_secs: u64,
    pub first_received_at_secs: u64,
    /// The rating of the current version, when it has one.
    #[serde(default)]
    pub rating: Option<u8>,
    /// The version that stood when both parties could first read it, when a
    /// later one replaced it.
    #[serde(default)]
    pub first_record_id: Option<String>,
    /// From when anyone can read it. Absent until it is computed, and for an
    /// opinion that was taken away while sealed.
    #[serde(default)]
    pub publish_at_secs: Option<u64>,
    #[serde(default)]
    pub response_record_id: Option<String>,
    #[serde(default)]
    pub response_received_at_secs: Option<u64>,
    #[serde(default)]
    pub response_for_record_id: Option<String>,
    /// 1 after the owner removed the subject, and so the text of its answer.
    #[serde(default)]
    pub response_removed: u8,
    #[serde(default)]
    pub withdrawal_record_id: Option<String>,
    #[serde(default)]
    pub withdrawal_received_at_secs: Option<u64>,
    #[serde(default)]
    pub withdrawal_for_record_id: Option<String>,
    pub withdrawn: u8,
    /// 1 after the owner removed the author's records.
    pub removed: u8,
    /// 1 when the author or the owner took it away while nobody could read it.
    #[serde(default)]
    pub taken_sealed: u8,
    /// When the row of an opinion taken away while sealed may be removed.
    #[serde(default)]
    pub remove_after_secs: Option<u64>,
}
