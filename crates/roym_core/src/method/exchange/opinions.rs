//! Inputs and outputs for the opinions of a deal. Types that cross the wire
//! accept a field they do not know, so a newer node can send more.

use serde::{Deserialize, Serialize};

use crate::{
    deal::LocalText,
    membership::{MembershipLabel, MembershipPair},
    method::exchange::reputation::{AttachedItem, CheckState, ReadAttached},
    presentation::PresentationView,
    reputation::{
        records::WithdrawalLabel,
        windows::{OpinionState, WritingLabel},
    },
};

/// The largest answer about the state of one deal. It holds up to four signed
/// versions of an opinion, their answers and the membership pairs of two
/// authors.
pub const MAX_STATE_ANSWER_BYTES: usize = 768 * 1024;
/// The most bytes of membership pairs sent for one person. A person with more
/// is named as left out, so that a reader does not take them for a person with
/// no membership.
pub const MAX_AUTHOR_PAIRS_BYTES: usize = 96 * 1024;

/// One opinion as the exchange states it. The checked state of each part is
/// only known to a reader that checked it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpinionItem {
    pub record_id: String,
    pub author_did: String,
    /// The current version. Absent when the exchange's owner removed it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub envelope: Option<String>,
    /// When the current version was received.
    pub received_at_secs: u64,
    /// When the author's first version was received.
    pub first_received_at_secs: u64,
    /// The version that stood when both parties could first read it, when the
    /// current one replaced it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first: Option<EarlierOpinion>,
    /// When the exchange first received a complete final report.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub final_at_secs: Option<u64>,
    /// The earliest signing time of such a report.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub final_signed_at_secs: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed_at_secs: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response: Option<AttachedItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withdrawal: Option<AttachedItem>,
}

/// A version of an opinion that the current one replaced.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EarlierOpinion {
    pub record_id: String,
    /// Absent in a friend part that had no room for it. The entry stays, so the
    /// opinion keeps its label "revised during resolution".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub envelope: Option<String>,
    pub received_at_secs: u64,
}

/// The exchange's count of the published opinions about a subject. An opinion
/// that the owner removed counts in none of them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpinionTotals {
    pub opinions: u64,
    pub withdrawn: u64,
    pub rated_0: u64,
    pub rated_1: u64,
    pub rated_2: u64,
    pub unrated: u64,
}

/// Asks where the opinions of one deal stand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpinionStateInput {
    /// A signed `opinion-state-request`.
    pub request: String,
}

/// What ended or will end the time of the caller to write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WindowSetBy {
    FinalProof,
    Cap,
}

/// Where the opinions of one deal stand for the party that asked. For the state
/// `unknown` no other field is given.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OpinionStateOutput {
    pub state: OpinionState,
    /// True when the exchange holds any write of the other party.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub other_wrote: bool,
    /// From the reveal on: the other party took its opinion back while it was
    /// sealed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub other_withdrew_sealed: bool,
    /// From the reveal on: the exchange's owner removed the other party's
    /// opinion while it was sealed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub other_removed_sealed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_ends_at_secs: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_set_by: Option<WindowSetBy>,
    /// Set once it is in the past or can no longer change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reveal_at_secs: Option<u64>,
    /// From the reveal on: the latest possible date of publication.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub publish_at_secs: Option<u64>,
    /// True while the exchange holds no final report, so the date can still be
    /// earlier.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub publish_may_move_earlier: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub memberships: Vec<MembershipPair>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub memberships_left_out: Vec<String>,
    /// From the reveal on: the caller's own opinion.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mine: Option<OpinionItem>,
    /// From the reveal on: the other party's opinion.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theirs: Option<OpinionItem>,
}

impl OpinionStateOutput {
    /// An answer that says nothing but the state.
    #[must_use]
    pub fn bare(state: OpinionState) -> Self {
        Self {
            state,
            other_wrote: false,
            other_withdrew_sealed: false,
            other_removed_sealed: false,
            window_ends_at_secs: None,
            window_set_by: None,
            reveal_at_secs: None,
            publish_at_secs: None,
            publish_may_move_earlier: false,
            memberships: Vec::new(),
            memberships_left_out: Vec::new(),
            mine: None,
            theirs: None,
        }
    }
}

/// Where the opinions of one deal stand, without any of their text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpinionStanding {
    pub state: OpinionState,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub other_wrote: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub other_withdrew_sealed: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub other_removed_sealed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_ends_at_secs: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_set_by: Option<WindowSetBy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reveal_at_secs: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub publish_at_secs: Option<u64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub publish_may_move_earlier: bool,
}

impl From<&OpinionStateOutput> for OpinionStanding {
    fn from(answer: &OpinionStateOutput) -> Self {
        Self {
            state: answer.state,
            other_wrote: answer.other_wrote,
            other_withdrew_sealed: answer.other_withdrew_sealed,
            other_removed_sealed: answer.other_removed_sealed,
            window_ends_at_secs: answer.window_ends_at_secs,
            window_set_by: answer.window_set_by,
            reveal_at_secs: answer.reveal_at_secs,
            publish_at_secs: answer.publish_at_secs,
            publish_may_move_earlier: answer.publish_may_move_earlier,
        }
    }
}

/// Asks this node to ask a deal's home exchange now, and to check what it says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadOpinionStateInput {
    pub agreement: String,
    pub home_exchange: String,
    /// Also gives the signed text of the caller's own published opinion.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub with_signed_text: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadOpinionStateOutput {
    #[serde(flatten)]
    pub standing: OpinionStanding,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mine: Option<ReadOpinionItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theirs: Option<ReadOpinionItem>,
    /// Asked for with `with_signed_text`, so the owner can show the opinion to
    /// another person. Only for a published, checked, standing opinion.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mine_signed_text: Option<String>,
}

/// The most deals that one call names.
pub const MAX_WATCHED_DEALS: usize = 100;

/// An ended deal whose opinions this node should keep asking about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DealToWatch {
    pub agreement: String,
    pub home_exchange: String,
    pub formed_at_secs: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WatchDealsInput {
    pub deals: Vec<DealToWatch>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DealWatchesInput {
    pub agreements: Vec<String>,
}

/// What this node knows about one deal that it asks about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DealWatch {
    pub agreement: String,
    pub home_exchange: String,
    /// The other party wrote, and the own time to write still runs to the
    /// cap, so a final proof would tell the exchange that the deal ended.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub final_proof_wanted: bool,
    /// The last answer of the home exchange.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub standing: Option<OpinionStanding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_at_secs: Option<u64>,
    /// Absent once the watch ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_ask_at_secs: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at_secs: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DealWatchesOutput {
    pub watches: Vec<DealWatch>,
}

/// What a checked version of an opinion says.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadOpinion {
    pub rating: Option<u8>,
    pub text: LocalText,
    pub view: PresentationView,
}

/// What a checked answer to an opinion says.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadOpinionAnswer {
    pub text: LocalText,
}

/// The version that stood at the reveal, as this node checked it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadEarlierOpinion {
    pub record_id: String,
    pub received_at_secs: u64,
    pub state: CheckState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<ReadOpinion>,
}

/// One opinion with what this node found when it checked it. The ids and times
/// are what the exchange says about it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadOpinionItem {
    pub record_id: String,
    pub author_did: String,
    pub received_at_secs: u64,
    pub first_received_at_secs: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed_at_secs: Option<u64>,
    pub state: CheckState,
    /// Why the opinion failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// The author's membership, as the reader's trusted authorities see it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub membership: Option<MembershipLabel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<WritingLabel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opinion: Option<ReadOpinion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first: Option<ReadEarlierOpinion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response: Option<ReadAttached<ReadOpinionAnswer>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withdrawal: Option<ReadAttached<WithdrawalLabel>>,
}
