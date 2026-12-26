//! What two friend exchanges say to each other: the part of a search answer
//! that one friend gives, the inputs of the two friend methods, and the checks
//! on a friend list.
//!
//! The wire types here ignore unknown fields, as the rest of the exchange
//! contract does.

use serde::{Deserialize, Serialize};

use super::{FriendRef, MAX_FRIENDS};
use crate::{membership::MembershipPair, method::truncate_utf8, person};

/// The longest name an owner may give a friend exchange, in bytes.
pub const MAX_FRIEND_LABEL_LEN: usize = 64;

/// What one friend exchange gave to a forwarded search.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchPart {
    /// The friend's address, written by the exchange that asked it.
    pub source: String,
    pub outcome: PartOutcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
    /// The friend's own membership evidence. It is kept apart from that of
    /// every other exchange, so no exchange labels another's results.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub memberships: Vec<MembershipPair>,
    /// Friends of the friend. Empty while a search takes one step.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<SearchPart>,
}

/// How the call to one friend ended. A word this node does not know reads as
/// `refused`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PartOutcome {
    Ok,
    TimedOut,
    NotFound,
    RateLimited,
    Unreadable,
    /// This node refused to start the calls.
    NotStarted,
    #[serde(other)]
    Refused,
}

/// The input of `exchange.forward-want`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForwardWantInput {
    /// The signed want version.
    pub envelope: String,
}

/// The input of `exchange.forwarded-match`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForwardedMatchInput {
    /// The intent id of the want that was forwarded.
    pub want_id: String,
    /// The signed offering that matches it.
    pub matched: String,
    /// The exchange where the offering is published.
    pub source_exchange: String,
}

/// Why a friend list may not be saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FriendFault {
    TooMany,
    Address,
    Duplicate,
    Label,
}

impl FriendFault {
    /// The `data.code` of the refusal, when the fault has one.
    #[must_use]
    pub fn code(self) -> Option<&'static str> {
        match self {
            Self::TooMany | Self::Address => None,
            Self::Duplicate => Some("duplicate-friend"),
            Self::Label => Some("friend-label"),
        }
    }

    #[must_use]
    pub fn message(self) -> String {
        match self {
            Self::TooMany => format!("at most {MAX_FRIENDS} friends are allowed"),
            Self::Address => "friend address must be a did:key within the length limit".to_string(),
            Self::Duplicate => "a friend is listed twice".to_string(),
            Self::Label => format!("friend label is over {MAX_FRIEND_LABEL_LEN} bytes"),
        }
    }
}

/// The first fault of a friend list the owner wants to save.
#[must_use]
pub fn friend_list_fault(friends: &[FriendRef]) -> Option<FriendFault> {
    if friends.len() > MAX_FRIENDS {
        return Some(FriendFault::TooMany);
    }
    friends.iter().enumerate().find_map(|(index, friend)| {
        if !person::is_did_key_address(&friend.address) {
            Some(FriendFault::Address)
        } else if friends[..index].iter().any(|other| other.address == friend.address) {
            Some(FriendFault::Duplicate)
        } else if friend.label.len() > MAX_FRIEND_LABEL_LEN {
            Some(FriendFault::Label)
        } else {
            None
        }
    })
}

/// A friend list another node sent, cut to what this node will show: the first
/// entries with a valid address, each label cut at a full character.
#[must_use]
pub fn clean_friends(friends: Vec<FriendRef>) -> Vec<FriendRef> {
    friends
        .into_iter()
        .filter(|friend| person::is_did_key_address(&friend.address))
        .take(MAX_FRIENDS)
        .map(|friend| FriendRef {
            label: truncate_utf8(&friend.label, MAX_FRIEND_LABEL_LEN),
            address: friend.address,
        })
        .collect()
}
