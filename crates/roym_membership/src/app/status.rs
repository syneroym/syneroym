//! One member's membership status row, rebuilt from the authority's signed
//! records whenever one of them changes.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    envelope::Response,
    membership::{self, CheckInput, IntentRef, MembershipEvidence, MembershipVerdict},
    method::{
        Reply,
        directory::{StandingInput, StandingOutput},
    },
    paging,
};

use super::*;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct IssuedRecordRow {
    pub(crate) record_id: String,
    pub(crate) member_did: String,
    #[serde(default)]
    pub(crate) about: String,
    pub(crate) issued_at_secs: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) until_secs: Option<u64>,
    #[serde(default)]
    pub(crate) is_membership_scope: bool,
    pub(crate) envelope: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(in crate::app) struct StatusRow {
    pub(in crate::app) member_did: String,
    pub(in crate::app) evidence: MembershipEvidence,
    pub(in crate::app) updated_at_secs: u64,
}

pub(in crate::app) fn issued_record_indexes()
-> [syneroym_app_host::types::data_layer::IndexDefinition; 2] {
    use syneroym_app_host::types::data_layer::IndexType;

    [idx("member_did", IndexType::String), idx("issued_at_secs", IndexType::Numeric)]
}

pub(in crate::app) fn status_indexes() -> [syneroym_app_host::types::data_layer::IndexDefinition; 1]
{
    use syneroym_app_host::types::data_layer::IndexType;

    [idx("updated_at_secs", IndexType::Numeric)]
}

fn select_evidence_decisions(all: &[IssuedRecordRow], now: u64) -> Vec<IssuedRecordRow> {
    let lifts_by_target: BTreeMap<&str, &IssuedRecordRow> =
        all.iter().filter(|d| !d.about.is_empty()).map(|d| (d.about.as_str(), d)).collect();

    struct Group<'a> {
        suspend: &'a IssuedRecordRow,
        lift: Option<&'a IssuedRecordRow>,
        active: bool,
        recency: u64,
    }
    let mut groups: Vec<Group<'_>> = all
        .iter()
        .filter(|d| d.about.is_empty())
        .map(|s| {
            let lift = lifts_by_target.get(s.record_id.as_str()).copied();
            let active = lift.is_none() && s.until_secs.is_none_or(|u| now < u);
            let recency = lift.map_or(s.issued_at_secs, |l| l.issued_at_secs.max(s.issued_at_secs));
            Group { suspend: s, lift, active, recency }
        })
        .collect();
    groups.sort_by(|a, b| {
        b.recency.cmp(&a.recency).then(a.suspend.record_id.cmp(&b.suspend.record_id))
    });

    let mut selected: Vec<IssuedRecordRow> = Vec::new();
    if let Some(g) = groups
        .iter()
        .find(|g| g.active && g.suspend.is_membership_scope && g.suspend.until_secs.is_none())
    {
        selected.push(g.suspend.clone());
    } else {
        let mut active: Vec<&Group<'_>> = groups.iter().filter(|g| g.active).collect();
        active.sort_by(|a, b| {
            let key = |g: &&Group<'_>| {
                (g.suspend.is_membership_scope, g.suspend.until_secs.unwrap_or(u64::MAX))
            };
            key(b).cmp(&key(a)).then(a.suspend.record_id.cmp(&b.suspend.record_id))
        });
        for g in active {
            if selected.len() >= membership::MAX_EVIDENCE_DECISIONS {
                break;
            }
            selected.push(g.suspend.clone());
        }
    }
    let already: BTreeSet<String> = selected.iter().map(|r| r.record_id.clone()).collect();
    let mut remaining = membership::MAX_EVIDENCE_DECISIONS.saturating_sub(selected.len());
    for g in groups.iter().filter(|g| !already.contains(g.suspend.record_id.as_str())) {
        if remaining == 0 {
            break;
        }
        let cost = usize::from(g.lift.is_some()) + 1;
        if cost > remaining {
            continue;
        }
        selected.push(g.suspend.clone());
        if let Some(l) = g.lift {
            selected.push(l.clone());
        }
        remaining -= cost;
    }
    selected.sort_by(|a, b| {
        b.issued_at_secs.cmp(&a.issued_at_secs).then(a.record_id.cmp(&b.record_id))
    });
    selected
}

/// Rebuilds `status[member_did]` from the authority's signed records.
pub(in crate::app) async fn rebuild_for<H: AppHost>(
    host: &H,
    member_did: &str,
) -> Result<(), String> {
    rebuild_for_with_event(host, member_did, true).await
}

async fn rebuild_for_with_event<H: AppHost>(
    host: &H,
    member_did: &str,
    emit_event: bool,
) -> Result<(), String> {
    for c in [CREDENTIALS, REVOCATIONS, DECISIONS] {
        ensure_coll(host, c, &issued_record_indexes()).await?;
    }
    ensure_coll(host, STATUS, &status_indexes()).await?;
    let now = clock::now_secs();

    let member_filter = json!({ "member_did": member_did }).to_string();
    let mut creds: Vec<IssuedRecordRow> =
        paging::query_all(host, CREDENTIALS, Some(member_filter.clone())).await?;
    creds.sort_by(|a, b| {
        b.issued_at_secs.cmp(&a.issued_at_secs).then(a.record_id.cmp(&b.record_id))
    });
    creds.truncate(membership::MAX_EVIDENCE_CREDENTIALS);
    let cred_ids: BTreeSet<String> = creds.iter().map(|c| c.record_id.clone()).collect();

    let mut revs_by_credential: BTreeMap<String, IssuedRecordRow> = BTreeMap::new();
    let all_revs: Vec<IssuedRecordRow> =
        paging::query_all(host, REVOCATIONS, Some(member_filter.clone())).await?;
    for r in all_revs {
        if !cred_ids.contains(&r.about) {
            continue;
        }
        revs_by_credential
            .entry(r.about.clone())
            .and_modify(|existing| {
                if r.issued_at_secs > existing.issued_at_secs {
                    *existing = r.clone();
                }
            })
            .or_insert(r);
    }
    let revs: Vec<IssuedRecordRow> = revs_by_credential.into_values().collect();

    let all_decs: Vec<IssuedRecordRow> =
        paging::query_all(host, DECISIONS, Some(member_filter)).await?;
    let decs = select_evidence_decisions(&all_decs, now);

    let evidence = MembershipEvidence {
        credentials: creds.into_iter().map(|c| c.envelope).collect(),
        revocations: revs.into_iter().map(|r| r.envelope).collect(),
        decisions: decs.into_iter().map(|d| d.envelope).collect(),
    };
    let existing: Option<StatusRow> = get_json(host, STATUS, member_did).await?;
    if existing.as_ref().is_some_and(|row| row.evidence == evidence) {
        return Ok(());
    }
    let row = StatusRow { member_did: member_did.to_string(), evidence, updated_at_secs: now };
    put_json(host, STATUS, member_did, &row).await?;
    if emit_event {
        let _ =
            host.record_event("membership.status".to_string(), member_did.to_string(), None).await;
    }
    Ok(())
}

/// Rebuilds every member's status row. Records one event with no subject.
pub(in crate::app) async fn rebuild_all<H: AppHost>(host: &H) -> Result<u64, String> {
    for c in [CREDENTIALS, REVOCATIONS, DECISIONS] {
        ensure_coll(host, c, &issued_record_indexes()).await?;
    }
    ensure_coll(host, STATUS, &status_indexes()).await?;
    syneroym_app_host::AppDataLayer::delete_many(host, STATUS.to_string(), json!({}).to_string())
        .await
        .map_err(|e| e.to_string())?;

    let mut members: BTreeSet<String> = BTreeSet::new();
    for c in [CREDENTIALS, REVOCATIONS, DECISIONS] {
        for v in paging::query_all::<_, serde_json::Value>(host, c, None).await? {
            if let Some(m) = v.get("member_did").and_then(serde_json::Value::as_str) {
                members.insert(m.to_string());
            }
        }
    }
    let count = members.len() as u64;
    for m in members {
        rebuild_for_with_event(host, &m, false).await?;
    }
    let _ = host.record_event("membership.status".to_string(), "*".to_string(), None).await;
    Ok(count)
}

pub(in crate::app) async fn load<H: AppHost>(
    host: &H,
    member_did: &str,
) -> Result<MembershipEvidence, String> {
    ensure_coll(host, STATUS, &status_indexes()).await?;
    Ok(get_json::<H, StatusRow>(host, STATUS, member_did)
        .await?
        .map(|r| r.evidence)
        .unwrap_or_default())
}

pub(crate) async fn standing_verb<H: AppHost>(
    host: &H,
    input: StandingInput,
) -> Reply<StandingOutput> {
    if !syneroym_roym_core::person::is_did_key(&input.member_did) {
        return Err(Response::invalid_params("member_did must be a did:key"));
    }
    let member_did = input.member_did;
    let issuer = issuer_did(host).await;
    let evidence = match load(host, &member_did).await {
        Ok(e) => e,
        Err(e) => return Err(Response::internal_error(e)),
    };
    Ok(StandingOutput {
        issuer_did: issuer,
        member_did,
        evidence,
        answered_at_secs: clock::now_secs(),
    })
}

pub(in crate::app) async fn own_verdict<H: AppHost>(
    host: &H,
    member_did: &str,
    offering: Option<IntentRef<'_>>,
    now: u64,
) -> Result<MembershipVerdict, String> {
    let Some(issuer) = issuer_did(host).await else {
        return Ok(MembershipVerdict::Unknown { reason: "issuer-not-pinned".to_string() });
    };
    let evidence = load(host, member_did).await?;
    Ok(membership::evaluate(
        &evidence,
        &CheckInput {
            pinned_issuer: Some(&issuer),
            member_did,
            offering,
            now_secs: now,
            evidence_as_of_secs: now,
        },
    ))
}
