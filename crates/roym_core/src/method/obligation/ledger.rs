//! Input and output types for per-issuer limits, stated totals, the EEP
//! event log, and the statement part.

use serde::{Deserialize, Serialize};

use crate::{eep::log::EepLogEntry, eventlog::EventLogCursor};

fn deserialize_required_nullable_i64<'de, D>(deserializer: D) -> Result<Option<i64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Option::<i64>::deserialize(deserializer)
}

/// `limit.set`: store or remove a private per-issuer limit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LimitSetInput {
    pub issuer_did: String,
    pub currency: String,
    #[serde(deserialize_with = "deserialize_required_nullable_i64")]
    pub max_minor: Option<i64>,
}

/// One configured per-issuer limit and the amount currently held from that
/// issuer in that currency.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LimitItem {
    pub issuer_did: String,
    pub currency: String,
    pub max_minor: i64,
    pub held_minor: i64,
}

/// `limit.list`: every per-issuer limit configured on this node.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct LimitListOutput {
    pub limits: Vec<LimitItem>,
}

/// One held EEP returned in the same quote, subtracted from the holder's
/// exposure during `limit.check`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LimitReturnItem {
    pub eep_id: String,
    pub version: u32,
}

/// `limit.check`: check whether adding `add_minor` and returning `returning`
/// would take this node over its private limit for `(issuer_did, currency)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LimitCheckInput {
    pub issuer_did: String,
    pub currency: String,
    pub add_minor: i64,
    #[serde(default)]
    pub returning: Vec<LimitReturnItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LimitCheckOutput {
    pub held_minor: i64,
    pub projected_minor: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit_minor: Option<i64>,
    pub over: bool,
}

/// One currency's stated outstanding total on the issuer's node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutstandingTotal {
    pub currency: String,
    pub count: u32,
    pub total_minor: i64,
}

/// `obligation.outstanding`: live issued EEPs grouped by currency.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct OutstandingOutput {
    pub totals: Vec<OutstandingTotal>,
}

/// `obligation.statement-part`: start/end positions and statement events for
/// `[from_secs, to_secs)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatementPartInput {
    pub from_secs: u64,
    pub to_secs: u64,
}

/// `eeplog.list`: page through `eep_log` in `(recorded_at_secs, id)` order.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EepLogListInput {
    #[serde(default)]
    pub after: Option<EventLogCursor>,
    #[serde(default)]
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EepLogListOutput {
    pub entries: Vec<EepLogEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<EventLogCursor>,
}

/// `eeplog.rebuild`: derive missing `eep_log` entries and return the count
/// made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EepLogRebuildOutput {
    pub made: u32,
}
