//! Client half: the membership checks this person has made against their
//! trusted authorities, cached and re-evaluated on read.

use serde::{Deserialize, Serialize};
use serde_json::json;
use syneroym_app_host::{
    AppHost,
    types::proxy::{CallOptions, CallTarget, ProxyError},
};
use syneroym_roym_core::{
    clock,
    directory::DEFAULT_SOURCE_TIMEOUT_MS,
    envelope::Response,
    membership::{self, CheckInput, MembershipEvidence, MembershipVerdict},
    method::{Reply, trust::TrustedAuthority},
    paging, services,
};

use super::{HELD_MEMBERSHIPS, TRUSTED_AUTHORITIES, ensure_coll, get_json, put_json};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(in crate::app) struct HeldMembershipRow {
    pub(in crate::app) source: String,
    pub(in crate::app) member_did: String,
    pub(in crate::app) issuer_did: String,
    pub(in crate::app) evidence: MembershipEvidence,
    /// This node's own clock when `evidence` was fetched.
    pub(in crate::app) as_of_secs: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(in crate::app) last_error: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CheckStatusInput {
    pub issuer_did: String,
    pub member_did: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct CheckStatusOutput {
    pub verdict: MembershipVerdict,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub as_of_secs: Option<u64>,
    pub refreshed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct HeldMembershipView {
    pub source: String,
    pub member_did: String,
    pub issuer_did: String,
    pub as_of_secs: u64,
    pub last_error: Option<String>,
    pub verdict: MembershipVerdict,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct MembershipsOutput {
    pub memberships: Vec<HeldMembershipView>,
}

fn held_key(issuer_did: &str, member_did: &str) -> String {
    format!("{issuer_did}|{member_did}")
}

/// Upserts the held copy for `(issuer_did, member_did)` from a find.
/// Best-effort: a caller that cannot afford to lose the search hit it came
/// from ignores this call's own error. Skipped when `evidence` is empty and
/// no row exists yet -- a non-member produces no cached copy. A search
/// never replaces a row written by `check-status` at the trusted
/// authority's own address, nor a newer row.
pub(in crate::app) async fn remember<H: AppHost>(
    host: &H,
    source: &str,
    member_did: &str,
    issuer_did: &str,
    evidence: &MembershipEvidence,
    now: u64,
) -> Result<(), String> {
    ensure_coll(host, HELD_MEMBERSHIPS, &[]).await?;
    let key = held_key(issuer_did, member_did);
    let existing = get_json::<H, HeldMembershipRow>(host, HELD_MEMBERSHIPS, &key).await?;
    let is_empty = evidence.credentials.is_empty()
        && evidence.revocations.is_empty()
        && evidence.decisions.is_empty();
    if is_empty && existing.is_none() {
        return Ok(());
    }
    if let Some(row) = &existing {
        let authority = get_json::<H, TrustedAuthority>(host, TRUSTED_AUTHORITIES, issuer_did)
            .await
            .ok()
            .flatten();
        if authority.is_some_and(|trusted| trusted.address == row.source) {
            return Ok(());
        }
        if row.as_of_secs > now {
            return Ok(());
        }
    }
    write_row(host, &key, source, member_did, issuer_did, evidence, now).await
}

/// Upserts the held copy from `check-status`, the trusted authority's own
/// answer. That copy always wins over a search copy.
pub(in crate::app) async fn remember_authority<H: AppHost>(
    host: &H,
    source: &str,
    member_did: &str,
    issuer_did: &str,
    evidence: &MembershipEvidence,
    now: u64,
) -> Result<(), String> {
    ensure_coll(host, HELD_MEMBERSHIPS, &[]).await?;
    let key = held_key(issuer_did, member_did);
    let existing = get_json::<H, HeldMembershipRow>(host, HELD_MEMBERSHIPS, &key).await?;
    let is_empty = evidence.credentials.is_empty()
        && evidence.revocations.is_empty()
        && evidence.decisions.is_empty();
    if is_empty && existing.is_none() {
        return Ok(());
    }
    write_row(host, &key, source, member_did, issuer_did, evidence, now).await
}

async fn write_row<H: AppHost>(
    host: &H,
    key: &str,
    source: &str,
    member_did: &str,
    issuer_did: &str,
    evidence: &MembershipEvidence,
    now: u64,
) -> Result<(), String> {
    let row = HeldMembershipRow {
        source: source.to_string(),
        member_did: member_did.to_string(),
        issuer_did: issuer_did.to_string(),
        evidence: evidence.clone(),
        as_of_secs: now,
        last_error: None,
    };
    put_json(host, HELD_MEMBERSHIPS, key, &row).await
}

pub(crate) async fn check_status<H: AppHost>(
    host: &H,
    input: CheckStatusInput,
) -> Reply<CheckStatusOutput> {
    if input.issuer_did.is_empty() {
        return Err(Response::invalid_params("issuer_did is required"));
    }
    if input.member_did.is_empty() {
        return Err(Response::invalid_params("member_did is required"));
    }
    if let Err(e) = ensure_coll(host, TRUSTED_AUTHORITIES, &[]).await {
        return Err(Response::internal_error(e));
    }
    let trusted: Option<TrustedAuthority> =
        match get_json(host, TRUSTED_AUTHORITIES, &input.issuer_did).await {
            Ok(v) => v,
            Err(e) => return Err(Response::internal_error(e)),
        };
    let Some(trusted) = trusted else {
        return Err(Response::invalid_params("issuer is not in this person's trusted authorities"));
    };
    let params =
        json!({ "method": "directory.standing", "params": { "member_did": input.member_did } })
            .to_string();
    let call_result = host
        .call(
            CallTarget::Service(trusted.address.clone()),
            services::DIRECTORY.interface.to_string(),
            "invoke".to_string(),
            json!([params]).to_string(),
            Some(CallOptions {
                protocol: None,
                idempotent: true,
                timeout_ms: Some(DEFAULT_SOURCE_TIMEOUT_MS),
                routing_key: None,
                idempotency_key: None,
            }),
        )
        .await;

    handle_status_reply(host, &trusted, &input.member_did, call_result).await
}

async fn handle_status_reply<H: AppHost>(
    host: &H,
    trusted: &TrustedAuthority,
    member_did: &str,
    call_result: Result<String, ProxyError>,
) -> Reply<CheckStatusOutput> {
    let raw = match call_result {
        Ok(r) => r,
        Err(e) => {
            return stale_or_unknown(host, trusted, member_did, format!("{e:?}")).await;
        }
    };
    let resp: Response = match serde_json::from_str(&raw) {
        Ok(r) => r,
        Err(e) => {
            return stale_or_unknown(host, trusted, member_did, e.to_string()).await;
        }
    };
    let Some(result) = resp.result else {
        let msg = resp.error.map(|e| e.message).unwrap_or_default();
        return stale_or_unknown(host, trusted, member_did, msg).await;
    };
    let evidence: MembershipEvidence =
        match serde_json::from_value(result.get("evidence").cloned().unwrap_or(json!({}))) {
            Ok(e) => e,
            Err(e) => {
                return stale_or_unknown(host, trusted, member_did, e.to_string()).await;
            }
        };
    let now = clock::now_secs();
    let _ =
        remember_authority(host, &trusted.address, member_did, &trusted.issuer_did, &evidence, now)
            .await;
    let verdict = membership::evaluate(
        &evidence,
        &CheckInput {
            pinned_issuer: Some(&trusted.issuer_did),
            member_did,
            offering: None,
            now_secs: now,
            evidence_as_of_secs: now,
        },
    );
    Ok(CheckStatusOutput { verdict, as_of_secs: Some(now), refreshed: true, error: None })
}

/// The far end could not be reached or answered something this node
/// cannot use. Falls back to the stored evidence (if any) so the caller
/// still gets an honest, dated verdict instead of a bare error.
async fn stale_or_unknown<H: AppHost>(
    host: &H,
    trusted: &TrustedAuthority,
    member_did: &str,
    error: String,
) -> Reply<CheckStatusOutput> {
    let key = held_key(&trusted.issuer_did, member_did);
    let _ = ensure_coll(host, HELD_MEMBERSHIPS, &[]).await;
    let stored: Option<HeldMembershipRow> =
        get_json(host, HELD_MEMBERSHIPS, &key).await.ok().flatten();
    let mut row = stored.unwrap_or(HeldMembershipRow {
        source: trusted.address.clone(),
        member_did: member_did.to_string(),
        issuer_did: trusted.issuer_did.clone(),
        evidence: MembershipEvidence::default(),
        as_of_secs: 0,
        last_error: None,
    });
    row.last_error = Some(error.clone());
    let _ = put_json(host, HELD_MEMBERSHIPS, &key, &row).await;
    let verdict = if row.as_of_secs == 0 {
        MembershipVerdict::Unknown { reason: "could not reach this authority".to_string() }
    } else {
        // Judged at this node's real clock, not at the stale fetch time --
        // otherwise an authority that stops answering keeps an expired
        // credential or an ended suspension looking exactly as it did when
        // last fetched, for as long as it stays unreachable.
        membership::evaluate(
            &row.evidence,
            &CheckInput {
                pinned_issuer: Some(&trusted.issuer_did),
                member_did,
                offering: None,
                now_secs: clock::now_secs(),
                evidence_as_of_secs: row.as_of_secs,
            },
        )
    };
    Ok(CheckStatusOutput {
        verdict,
        as_of_secs: Some(row.as_of_secs),
        refreshed: false,
        error: Some(error),
    })
}

/// `directory.memberships`, params `{ member_did? }`: the held copies,
/// each re-evaluated now from its stored evidence -- never a stored
/// verdict, so a restore reproduces the same answer by construction.
pub(crate) async fn memberships<H: AppHost>(
    host: &H,
    input: super::MemberFilterInput,
) -> Reply<MembershipsOutput> {
    if let Err(e) = ensure_coll(host, HELD_MEMBERSHIPS, &[]).await {
        return Err(Response::internal_error(e));
    }
    let filter = input.member_did.map(|m| json!({ "member_did": m }).to_string());
    let rows: Vec<HeldMembershipRow> = match paging::query_all(host, HELD_MEMBERSHIPS, filter).await
    {
        Ok(v) => v,
        Err(e) => return Err(Response::internal_error(e)),
    };
    let now = clock::now_secs();
    let memberships: Vec<HeldMembershipView> = rows
        .into_iter()
        .map(|row| {
            let verdict = membership::evaluate(
                &row.evidence,
                &CheckInput {
                    pinned_issuer: Some(&row.issuer_did),
                    member_did: &row.member_did,
                    offering: None,
                    now_secs: now,
                    evidence_as_of_secs: row.as_of_secs,
                },
            );
            HeldMembershipView {
                source: row.source,
                member_did: row.member_did,
                issuer_did: row.issuer_did,
                as_of_secs: row.as_of_secs,
                last_error: row.last_error,
                verdict,
            }
        })
        .collect();
    Ok(MembershipsOutput { memberships })
}
