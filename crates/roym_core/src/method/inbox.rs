//! Wire and local types of the `inbox` service.
//!
//! `inbox.notify` is called by another node's exchange over the wire, so its
//! input ignores unknown fields for forward compatibility. Local methods are
//! called by the Hub, `roymctl` or a sibling and refuse unknown fields.

use serde::{Deserialize, Serialize};

use crate::image::sha256_hex;

/// Largest notification request, measured after JSON escaping. It stays
/// below the 64 KiB sealed mailbox message limit so a full frame fits in one
/// mailbox deposit.
pub const MAX_NOTIFY_FRAME_BYTES: usize = 48 * 1024;
/// Match notifications one exchange may send one receiver in a day.
pub const NOTIFY_DAY_LIMIT: u64 = 20;
/// Exchanges one inbox accepts notifications from.
pub const MAX_ALLOWED_EXCHANGES: usize = 256;
/// Notifications kept by one inbox.
pub const MAX_NOTIFICATIONS: usize = 500;
/// Notifications one inbox keeps for one receiver.
pub const NOTIFICATION_KEEP_SECS: u64 = 30 * 86_400;

/// The three parts of a notification key: the want, the offering and the
/// offering version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotifyKey {
    pub want_id: String,
    pub offering_id: String,
    pub offering_record_id: String,
}

/// Whose intent on the receiver's node matched.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NotifyRole {
    Wanter,
    Offerer,
}

impl NotifyRole {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Wanter => "wanter",
            Self::Offerer => "offerer",
        }
    }
}

/// One wire notification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotifyInput {
    pub key: NotifyKey,
    pub role: NotifyRole,
    pub own_intent_id: String,
    pub own_issuer: String,
    pub matched: String,
    pub source_exchange: String,
    pub valid_until_secs: u64,
}

/// Stable digest of a notification key and role. Shared by the sender's
/// queue key and the receiver's stored row id.
#[must_use]
pub fn notify_digest(key: &NotifyKey, role: NotifyRole) -> String {
    let text =
        format!("{}|{}|{}|{}", key.want_id, key.offering_id, key.offering_record_id, role.as_str());
    sha256_hex(text.as_bytes())
}

/// One stored notification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notification {
    pub id: String,
    pub key: NotifyKey,
    pub role: NotifyRole,
    pub own_intent_id: String,
    pub own_issuer: String,
    pub matched: String,
    pub source_exchange: String,
    pub caller: String,
    pub received_at_secs: u64,
    pub valid_until_secs: u64,
    pub seen: bool,
}

/// `inbox.list` input.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

/// `inbox.list` answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListOutput {
    pub items: Vec<Notification>,
    pub unseen: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_after: Option<String>,
}

/// `inbox.mark-seen` input.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarkSeenInput {
    pub ids: Vec<String>,
}

/// `inbox.mute` and `inbox.unmute` input.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MuteInput {
    pub intent_id: String,
}

/// `inbox.mutes` answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MutesOutput {
    pub mutes: Vec<String>,
}

/// `inbox.set-allowed` input.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetAllowedInput {
    pub exchanges: Vec<String>,
}

/// `inbox.address` answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddressOutput {
    pub address: String,
}

/// Empty success answer of the inbox's write methods.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct OkOutput {}
