//! Pure EEP event log derivation, outstanding positions, and statement event
//! filtering.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    eep::{Cause, EepPayload, EepStatus},
    eventlog::LogRow,
    statement::{EepEvent, EepPosition, EepRole},
};

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EepLogEvent {
    EepIssued,
    EepReceived,
    EepReturned,
    EepReinstated,
    EepSplit,
    EepSplitPart,
    EepPassed,
    EepTaken,
    EepReissued,
    ReissueRefused,
    EepExpired,
    EepCaughtUp,
    EepForked,
    EepConflict,
    DemandSent,
    DemandReceived,
    DemandDeclined,
    DemandQuoted,
    DemandUnanswered,
}

impl EepLogEvent {
    /// The kebab-case wire name of this event.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::EepIssued => "eep-issued",
            Self::EepReceived => "eep-received",
            Self::EepReturned => "eep-returned",
            Self::EepReinstated => "eep-reinstated",
            Self::EepSplit => "eep-split",
            Self::EepSplitPart => "eep-split-part",
            Self::EepPassed => "eep-passed",
            Self::EepTaken => "eep-taken",
            Self::EepReissued => "eep-reissued",
            Self::ReissueRefused => "reissue-refused",
            Self::EepExpired => "eep-expired",
            Self::EepCaughtUp => "eep-caught-up",
            Self::EepForked => "eep-forked",
            Self::EepConflict => "eep-conflict",
            Self::DemandSent => "demand-sent",
            Self::DemandReceived => "demand-received",
            Self::DemandDeclined => "demand-declined",
            Self::DemandQuoted => "demand-quoted",
            Self::DemandUnanswered => "demand-unanswered",
        }
    }

    /// Whether this event belongs in the statement's `events` list.
    /// Agreement-settled issues and returns are already commitment rows, and
    /// demands have no resource change.
    #[must_use]
    pub const fn in_statement(self) -> bool {
        matches!(
            self,
            Self::EepReinstated
                | Self::EepSplit
                | Self::EepSplitPart
                | Self::EepPassed
                | Self::EepTaken
                | Self::EepReissued
                | Self::ReissueRefused
                | Self::EepExpired
                | Self::EepCaughtUp
                | Self::EepForked
                | Self::EepConflict
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EepLogEntry {
    pub id: String,
    pub occurred_at_secs: u64,
    pub recorded_at_secs: u64,
    pub event: EepLogEvent,
    pub role: EepRole,
    pub eep_id: String,
    pub version: u32,
    pub counterparty_did: String,
    pub currency: String,
    pub face_value_minor: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agreement: Option<String>,
    pub records: Vec<String>,
}

impl LogRow for EepLogEntry {
    fn recorded_at_secs(&self) -> u64 {
        self.recorded_at_secs
    }

    fn row_id(&self) -> &str {
        &self.id
    }
}

#[derive(Debug, Clone)]
pub struct VersionFact<'a> {
    pub record_id: &'a str,
    pub issued_at_secs: u64,
    pub payload: &'a EepPayload,
    pub caught_up: bool,
}

#[derive(Debug, Clone)]
pub struct ForkFact<'a> {
    pub existing_record_id: &'a str,
    pub other: VersionFact<'a>,
}

#[derive(Debug, Clone)]
pub struct DemandFact<'a> {
    pub demand_record_id: &'a str,
    pub signed_at_secs: u64,
    pub eep_id: &'a str,
    pub version: u32,
    pub counterparty_did: &'a str,
    pub currency: &'a str,
    pub face_value_minor: i64,
    pub answer_by_secs: u64,
    pub answer: Option<DemandAnswerFact<'a>>,
}

#[derive(Debug, Clone)]
pub struct DemandAnswerFact<'a> {
    pub quoted: bool,
    pub record_id: &'a str,
    pub at_secs: u64,
}

#[derive(Debug, Clone)]
pub struct LogFacts<'a> {
    pub role: EepRole,
    pub versions: Vec<VersionFact<'a>>,
    pub forks: Vec<ForkFact<'a>>,
    pub open_rounds: &'a BTreeSet<(String, u32)>,
    pub demands: Vec<DemandFact<'a>>,
}

/// Every entry the facts imply, with `recorded_at_secs = 0`. The service
/// creates the ones whose id it does not have yet.
#[must_use]
pub fn derive(facts: &LogFacts<'_>, now_secs: u64) -> Vec<EepLogEntry> {
    let mut entries = Vec::new();
    derive_versions(facts, now_secs, &mut entries);
    derive_forks(facts, &mut entries);
    derive_demands(facts, now_secs, &mut entries);
    entries.sort_by(|a, b| a.id.cmp(&b.id));
    entries
}

fn derive_versions(facts: &LogFacts<'_>, now_secs: u64, entries: &mut Vec<EepLogEntry>) {
    let mut latest_by_eep: BTreeMap<&str, &VersionFact<'_>> = BTreeMap::new();
    for ver in &facts.versions {
        let entry = version_entry(facts.role, ver);
        entries.push(entry);
        latest_by_eep
            .entry(ver.payload.eep_id.as_str())
            .and_modify(|cur| {
                if ver.payload.version > cur.payload.version {
                    *cur = ver;
                }
            })
            .or_insert(ver);
    }

    for ver in latest_by_eep.into_values() {
        if ver.payload.status != EepStatus::Live || ver.payload.expires_at_secs > now_secs {
            continue;
        }
        if facts.role == EepRole::Issuer
            && facts.open_rounds.contains(&(ver.payload.eep_id.clone(), ver.payload.version))
        {
            continue;
        }
        entries.push(eep_entry(
            EepLogEvent::EepExpired,
            facts.role,
            ver.payload,
            ver.payload.expires_at_secs,
            None,
            vec![ver.record_id.to_string()],
            format!(
                "{}:{}:{}",
                ver.payload.eep_id,
                ver.payload.version,
                EepLogEvent::EepExpired.as_str()
            ),
        ));
    }
}

fn derive_forks(facts: &LogFacts<'_>, entries: &mut Vec<EepLogEntry>) {
    for fork in &facts.forks {
        let payload = fork.other.payload;
        let event = EepLogEvent::EepForked;
        entries.push(eep_entry(
            event,
            facts.role,
            payload,
            fork.other.issued_at_secs,
            None,
            vec![fork.existing_record_id.to_string(), fork.other.record_id.to_string()],
            format!(
                "{}:{}:{}:{}",
                payload.eep_id,
                payload.version,
                event.as_str(),
                fork.other.record_id
            ),
        ));
    }
}

fn derive_demands(facts: &LogFacts<'_>, now_secs: u64, entries: &mut Vec<EepLogEntry>) {
    for demand in &facts.demands {
        let start_event = match facts.role {
            EepRole::Issuer => EepLogEvent::DemandReceived,
            EepRole::Holder => EepLogEvent::DemandSent,
        };
        entries.push(demand_entry(
            demand,
            facts.role,
            start_event,
            demand.signed_at_secs,
            None,
            vec![demand.demand_record_id.to_string()],
        ));

        let unanswered = match &demand.answer {
            None => now_secs >= demand.answer_by_secs,
            Some(ans) => now_secs >= demand.answer_by_secs && ans.at_secs > demand.answer_by_secs,
        };
        if unanswered {
            entries.push(demand_entry(
                demand,
                facts.role,
                EepLogEvent::DemandUnanswered,
                demand.answer_by_secs,
                None,
                vec![demand.demand_record_id.to_string()],
            ));
        }

        if let Some(ans) = &demand.answer {
            let (event, agreement) = if ans.quoted {
                (EepLogEvent::DemandQuoted, Some(ans.record_id.to_string()))
            } else {
                (EepLogEvent::DemandDeclined, None)
            };
            entries.push(demand_entry(
                demand,
                facts.role,
                event,
                ans.at_secs,
                agreement,
                vec![demand.demand_record_id.to_string(), ans.record_id.to_string()],
            ));
        }
    }
}

/// Builds one transfer log entry from the service's facts.
#[expect(clippy::too_many_arguments, reason = "a log entry carries its record and role fields")]
#[must_use]
pub fn transfer_entry(
    event: EepLogEvent,
    role: EepRole,
    eep_id: &str,
    version: u32,
    counterparty_did: &str,
    currency: &str,
    face_value_minor: i64,
    agreement: Option<String>,
    records: Vec<String>,
    occurred_at_secs: u64,
    id: String,
) -> EepLogEntry {
    EepLogEntry {
        id,
        occurred_at_secs,
        recorded_at_secs: 0,
        event,
        role,
        eep_id: eep_id.to_string(),
        version,
        counterparty_did: counterparty_did.to_string(),
        currency: currency.to_string(),
        face_value_minor,
        agreement,
        records,
    }
}

fn version_entry(role: EepRole, ver: &VersionFact<'_>) -> EepLogEntry {
    let (event, agreement) = if ver.caught_up {
        (EepLogEvent::EepCaughtUp, cause_agreement(&ver.payload.cause))
    } else {
        match &ver.payload.cause {
            Cause::Issued { agreement, .. } => {
                let ev = match role {
                    EepRole::Issuer => EepLogEvent::EepIssued,
                    EepRole::Holder => EepLogEvent::EepReceived,
                };
                (ev, Some(agreement.clone()))
            }
            Cause::Returned { agreement, .. } => {
                (EepLogEvent::EepReturned, Some(agreement.clone()))
            }
            Cause::Reinstated { agreement, .. } => {
                (EepLogEvent::EepReinstated, Some(agreement.clone()))
            }
            Cause::Split { endorsement, .. } => match (role, endorsement) {
                (EepRole::Issuer, Some(_)) => (EepLogEvent::EepReissued, None),
                _ => (EepLogEvent::EepSplit, None),
            },
            Cause::SplitPart { .. } => (EepLogEvent::EepSplitPart, None),
            Cause::Transferred { .. } => match role {
                EepRole::Issuer => (EepLogEvent::EepReissued, None),
                EepRole::Holder => (EepLogEvent::EepReceived, None),
            },
        }
    };
    eep_entry(
        event,
        role,
        ver.payload,
        ver.issued_at_secs,
        agreement,
        vec![ver.record_id.to_string()],
        format!("{}:{}:{}", ver.payload.eep_id, ver.payload.version, event.as_str()),
    )
}

fn cause_agreement(cause: &Cause) -> Option<String> {
    match cause {
        Cause::Issued { agreement, .. }
        | Cause::Returned { agreement, .. }
        | Cause::Reinstated { agreement, .. } => Some(agreement.clone()),
        Cause::Split { .. } | Cause::SplitPart { .. } | Cause::Transferred { .. } => None,
    }
}

fn counterparty_did(role: EepRole, payload: &EepPayload) -> String {
    match role {
        EepRole::Issuer => payload.holder_did.clone(),
        EepRole::Holder => payload.issuer_did.clone(),
    }
}

fn eep_entry(
    event: EepLogEvent,
    role: EepRole,
    payload: &EepPayload,
    occurred_at_secs: u64,
    agreement: Option<String>,
    records: Vec<String>,
    id: String,
) -> EepLogEntry {
    EepLogEntry {
        id,
        occurred_at_secs,
        recorded_at_secs: 0,
        event,
        role,
        eep_id: payload.eep_id.clone(),
        version: payload.version,
        counterparty_did: counterparty_did(role, payload),
        currency: payload.currency.clone(),
        face_value_minor: payload.face_value_minor,
        agreement,
        records,
    }
}

fn demand_entry(
    demand: &DemandFact<'_>,
    role: EepRole,
    event: EepLogEvent,
    occurred_at_secs: u64,
    agreement: Option<String>,
    records: Vec<String>,
) -> EepLogEntry {
    EepLogEntry {
        id: format!("{}:{}", demand.demand_record_id, event.as_str()),
        occurred_at_secs,
        recorded_at_secs: 0,
        event,
        role,
        eep_id: demand.eep_id.to_string(),
        version: demand.version,
        counterparty_did: demand.counterparty_did.to_string(),
        currency: demand.currency.to_string(),
        face_value_minor: demand.face_value_minor,
        agreement,
        records,
    }
}

#[derive(Debug, Clone)]
pub struct PositionSource<'a> {
    pub record_id: &'a str,
    pub issued_at_secs: u64,
    pub payload: &'a EepPayload,
}

#[derive(Debug, Clone)]
pub struct ForkPositionSource<'a> {
    pub source: PositionSource<'a>,
    pub existing_version: u32,
}

/// The positions of one role at a time: the latest version signed before
/// `existed_before` is live and its expiry is after `alive_at`; the node is
/// the issuer (role issuer) or the version's holder (role holder). Each
/// fork's other version that has `version == existing_version` and meets
/// the same rules adds a position, once per record id (rule-5 stale rows are
/// excluded).
#[must_use]
pub fn positions(
    role: EepRole,
    owner_did: &str,
    versions: &[PositionSource<'_>],
    forks: &[ForkPositionSource<'_>],
    existed_before: u64,
    alive_at: u64,
) -> Vec<EepPosition> {
    let mut latest_by_eep: BTreeMap<&str, &PositionSource<'_>> = BTreeMap::new();
    for ver in versions {
        if ver.issued_at_secs >= existed_before {
            continue;
        }
        latest_by_eep
            .entry(ver.payload.eep_id.as_str())
            .and_modify(|cur| {
                if ver.payload.version > cur.payload.version {
                    *cur = ver;
                }
            })
            .or_insert(ver);
    }

    let mut out = Vec::new();
    let mut seen_records = BTreeSet::new();
    for ver in latest_by_eep.into_values() {
        if let Some(pos) = position_if_outstanding(role, owner_did, ver, alive_at)
            && seen_records.insert(ver.record_id)
        {
            out.push(pos);
        }
    }

    for fork in forks {
        if fork.source.payload.version != fork.existing_version {
            continue;
        }
        if fork.source.issued_at_secs >= existed_before {
            continue;
        }
        if let Some(pos) = position_if_outstanding(role, owner_did, &fork.source, alive_at)
            && seen_records.insert(fork.source.record_id)
        {
            out.push(pos);
        }
    }

    out.sort_by(|a, b| {
        a.eep_id
            .cmp(&b.eep_id)
            .then_with(|| a.version.cmp(&b.version))
            .then_with(|| a.record_id.cmp(&b.record_id))
    });
    out
}

fn position_if_outstanding(
    role: EepRole,
    owner_did: &str,
    source: &PositionSource<'_>,
    alive_at: u64,
) -> Option<EepPosition> {
    let payload = source.payload;
    if payload.status != EepStatus::Live || payload.expires_at_secs <= alive_at {
        return None;
    }
    let matches_owner = match role {
        EepRole::Issuer => payload.issuer_did == owner_did,
        EepRole::Holder => payload.holder_did == owner_did,
    };
    if !matches_owner {
        return None;
    }
    Some(EepPosition {
        eep_id: payload.eep_id.clone(),
        version: payload.version,
        role,
        issuer_did: payload.issuer_did.clone(),
        holder_did: payload.holder_did.clone(),
        currency: payload.currency.clone(),
        face_value_minor: payload.face_value_minor,
        expires_at_secs: payload.expires_at_secs,
        record_id: source.record_id.to_string(),
    })
}

/// The statement's events: entries with `occurred_at_secs` in
/// `[from_secs, to_secs)` whose event is not already shown as an agreement
/// commitment row or excluded as a demand event, sorted by time then id.
#[must_use]
pub fn statement_events(entries: &[EepLogEntry], from_secs: u64, to_secs: u64) -> Vec<EepEvent> {
    let mut filtered: Vec<&EepLogEntry> = entries
        .iter()
        .filter(|e| {
            e.event.in_statement()
                && e.occurred_at_secs >= from_secs
                && e.occurred_at_secs < to_secs
        })
        .collect();
    filtered
        .sort_by(|a, b| a.occurred_at_secs.cmp(&b.occurred_at_secs).then_with(|| a.id.cmp(&b.id)));
    filtered
        .into_iter()
        .map(|e| EepEvent {
            occurred_at_secs: e.occurred_at_secs,
            event: e.event,
            role: e.role,
            eep_id: e.eep_id.clone(),
            version: e.version,
            counterparty_did: e.counterparty_did.clone(),
            currency: e.currency.clone(),
            face_value_minor: e.face_value_minor,
            agreement: e.agreement.clone(),
            records: e.records.clone(),
        })
        .collect()
}
