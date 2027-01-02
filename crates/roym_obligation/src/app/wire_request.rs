//! Shared admission, latest-version queries, and coded-decline flow for
//! holder wire requests.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    admit,
    eep::{
        self, EepPayload,
        requests::{
            DeclineCode, EepDemandPayload, EepSplitRequestPayload, check_demand,
            check_split_request,
        },
    },
    envelope::Response,
    method::Reply,
    paging,
    record::{
        self, Envelope, RECORD_EEP, RECORD_EEP_DEMAND, RECORD_EEP_SPLIT_REQUEST, VerifyOptions,
    },
    signing,
};

use super::{
    catch_up::{self, CatchUp},
    claim,
    demand::decline::DeclineTarget,
    fork, limits, records,
    store::{
        self, ClaimPurpose, ClaimRow, DeclineRow, EEPS, OUTBOX, PendingDeclineRow, PendingRowIndex,
        VersionRow, claim_key, decline_key, issuer_demand_key, pending_decline_key,
        pending_decline_row_key, req_key, version_key,
    },
    wire,
};
use crate::app::refused;

pub(crate) trait RequestSpec: Sized {
    const RECORD_TYPE: &'static str;
    fn parse_and_check(verified: &record::VerifiedRecord) -> Result<Self, &'static str>;
    fn repeat_key(record_id: &str) -> String;
    fn eep_id(&self) -> &str;
    fn version(&self) -> u32;
    fn eep_record(&self) -> &str;
    fn issuer_did(&self) -> &str;
}

impl RequestSpec for EepDemandPayload {
    const RECORD_TYPE: &'static str = RECORD_EEP_DEMAND;

    fn parse_and_check(verified: &record::VerifiedRecord) -> Result<Self, &'static str> {
        let payload: Self =
            serde_json::from_value(verified.payload.clone()).map_err(|_| "eep-invalid")?;
        check_demand(&payload, verified).map_err(|_| "eep-invalid")?;
        Ok(payload)
    }

    fn repeat_key(record_id: &str) -> String {
        issuer_demand_key(record_id)
    }

    fn eep_id(&self) -> &str {
        &self.eep_id
    }

    fn version(&self) -> u32 {
        self.version
    }

    fn eep_record(&self) -> &str {
        &self.eep_record
    }

    fn issuer_did(&self) -> &str {
        &self.issuer_did
    }
}

impl RequestSpec for EepSplitRequestPayload {
    const RECORD_TYPE: &'static str = RECORD_EEP_SPLIT_REQUEST;

    fn parse_and_check(verified: &record::VerifiedRecord) -> Result<Self, &'static str> {
        let payload: Self =
            serde_json::from_value(verified.payload.clone()).map_err(|_| "eep-invalid")?;
        check_split_request(&payload, verified).map_err(|_| "eep-invalid")?;
        Ok(payload)
    }

    fn repeat_key(record_id: &str) -> String {
        req_key(record_id)
    }

    fn eep_id(&self) -> &str {
        &self.eep_id
    }

    fn version(&self) -> u32 {
        self.version
    }

    fn eep_record(&self) -> &str {
        &self.eep_record
    }

    fn issuer_did(&self) -> &str {
        &self.issuer_did
    }
}

pub(crate) struct AdmittedRequest<P> {
    pub req_v: record::VerifiedRecord,
    pub payload: P,
    pub ver_payload: EepPayload,
    pub latest: VersionRow,
    pub reached_at: u64,
    pub via_mailbox: Option<String>,
    pub forked: bool,
}

pub(crate) enum AdmitResult<P> {
    Repeat,
    Admitted(Box<AdmittedRequest<P>>),
}

struct PureVerified<P> {
    req_v: record::VerifiedRecord,
    payload: P,
    ver_payload: EepPayload,
}

fn peek_request<S: RequestSpec>(req_text: &str, ver_text: &str) -> Option<String> {
    let req_env = Envelope::from_json(req_text).ok()?;
    let ver_env = Envelope::from_json(ver_text).ok()?;
    if req_env.record_type != S::RECORD_TYPE || ver_env.record_type != RECORD_EEP {
        return None;
    }
    let eep_id = req_env.payload.get("eep_id")?.as_str()?;
    let _version = u32::try_from(req_env.payload.get("version")?.as_u64()?).ok()?;
    let eep_record = req_env.payload.get("eep_record")?.as_str()?;
    if eep_id.is_empty() || !eep_record.starts_with("rec_") {
        return None;
    }
    req_env.record_id().ok()
}

fn verify_pure<S: RequestSpec>(
    req_text: &str,
    ver_text: &str,
    me: &str,
    now: u64,
) -> Result<PureVerified<S>, &'static str> {
    let opts = VerifyOptions::new(now).allowing_expired();
    let req_v = record::verify_json(req_text, &opts).map_err(|_| "eep-invalid")?;
    let ver_v = record::verify_json(ver_text, &opts).map_err(|_| "eep-invalid")?;
    let ver_payload = eep::parse_payload(&ver_v.payload).map_err(|_| "eep-invalid")?;
    eep::check_payload(&ver_payload, &ver_v).map_err(|_| "eep-invalid")?;
    if ver_payload.issuer_did != me {
        return Err("eep-invalid");
    }
    let payload = S::parse_and_check(&req_v)?;
    if payload.issuer_did() != me
        || payload.eep_record() != ver_v.record_id
        || payload.eep_id() != ver_payload.eep_id
        || payload.version() != ver_payload.version
    {
        return Err("eep-invalid");
    }
    if req_v.issuer != ver_payload.holder_did {
        return Err("not-holder");
    }
    Ok(PureVerified { req_v, payload, ver_payload })
}

pub(crate) async fn load_versions<H: AppHost>(host: &H, eep_id: &str) -> Reply<Vec<VersionRow>> {
    paging::filter_map(host, EEPS, Some(json!({ "eep_id": eep_id }).to_string()), |row| {
        if !row.id.starts_with("ver:") {
            return None;
        }
        serde_json::from_slice(&row.payload).ok()
    })
    .await
    .map_err(Response::internal_error)
}

async fn verify_revocations_and_stored(
    host: &impl AppHost,
    req_text: &str,
    ver_text: &str,
    pure: &PureVerified<impl RequestSpec>,
    versions: &[VersionRow],
    now: u64,
) -> Reply<Result<bool, &'static str>> {
    // Revocations run only after confirming this node issued the EEP.
    let Ok((verified, payload)) = records::verify_eep(host, ver_text, now).await else {
        return Ok(Err("eep-invalid"));
    };
    if records::verify_with_revocations(
        host,
        req_text,
        now,
        &[&pure.ver_payload.holder_did, &pure.ver_payload.issuer_did],
    )
    .await
    .is_err()
    {
        return Ok(Err("eep-invalid"));
    }
    if let Some(stored) = versions.iter().find(|v| v.version == pure.payload.version())
        && stored.envelope != ver_text
    {
        fork::check_issuer_fork_verified(host, &verified, &payload, ver_text, now).await?;
        return Ok(Ok(true));
    }
    Ok(Ok(false))
}

/// Admits a holder request (`obligation.demand` or `obligation.split`) in the
/// strict check order: cheap shape -> repeat -> pure crypto and signer rule ->
/// known EEP (and restore catch-up) -> revocations -> stored version match.
pub(crate) async fn admit_request<H: AppHost, S: RequestSpec>(
    host: &H,
    req_text: &str,
    ver_text: &str,
    now: u64,
) -> Reply<AdmitResult<S>> {
    let Some(req_record_id) = peek_request::<S>(req_text, ver_text) else {
        return wire::junk(host, now, "eep-invalid").await;
    };
    store::ensure_eeps(host).await.map_err(Response::internal_error)?;
    store::ensure_outbox(host).await.map_err(Response::internal_error)?;

    if store::get_row::<H, Value>(host, EEPS, &S::repeat_key(&req_record_id))
        .await
        .map_err(Response::internal_error)?
        .is_some()
        || store::get_row::<H, DeclineRow>(host, EEPS, &decline_key(&req_record_id))
            .await
            .map_err(Response::internal_error)?
            .is_some()
        || store::get_row::<H, PendingDeclineRow>(
            host,
            EEPS,
            &pending_decline_row_key(&req_record_id),
        )
        .await
        .map_err(Response::internal_error)?
        .is_some()
    {
        return Ok(AdmitResult::Repeat);
    }

    let me = signing::owner_did(host).await.map_err(|e| Response::invalid_params(e.to_string()))?;
    let pure = match verify_pure::<S>(req_text, ver_text, &me, now) {
        Ok(pure) => pure,
        Err(code) => return wire::junk(host, now, code).await,
    };

    let mut versions = load_versions(host, pure.payload.eep_id()).await?;
    versions.sort_by_key(|row| row.version);
    if versions.last().is_none_or(|latest| pure.payload.version() > latest.version) {
        match catch_up::try_catch_up(host, ver_text, now).await? {
            CatchUp::Accepted => {
                versions = load_versions(host, pure.payload.eep_id()).await?;
                versions.sort_by_key(|row| row.version);
            }
            CatchUp::RetryLater => return Err(refused("retry-later")),
            CatchUp::NotNewer | CatchUp::Refused => {}
        }
    }
    let Some(latest) = versions.pop() else {
        return wire::junk(host, now, "eep-unknown").await;
    };
    versions.push(latest.clone());

    let forked =
        match verify_revocations_and_stored(host, req_text, ver_text, &pure, &versions, now).await?
        {
            Ok(forked) => forked,
            Err(code) => return wire::junk(host, now, code).await,
        };

    let delivery = admit::delivery(host).await;
    let reached_at = delivery.as_ref().map_or(now, |d| d.stored_at_secs);
    let via_mailbox = delivery.map(|d| d.mailbox);

    Ok(AdmitResult::Admitted(Box::new(AdmittedRequest {
        req_v: pure.req_v,
        payload: pure.payload,
        ver_payload: pure.ver_payload,
        latest,
        reached_at,
        via_mailbox,
        forked,
    })))
}

/// Checks version freshness, status, expiry and active claim lock before any
/// request-specific rules run.
pub(crate) async fn coded_version_check<H: AppHost>(
    host: &H,
    latest: &VersionRow,
    req_version: u32,
    reached_at: u64,
) -> Reply<Option<DeclineCode>> {
    if req_version > latest.version {
        return Ok(Some(DeclineCode::VersionUnknown));
    }
    if req_version < latest.version {
        return Ok(Some(DeclineCode::VersionSuperseded));
    }
    if latest.status == "closed" {
        return Ok(Some(DeclineCode::EepClosed));
    }
    if reached_at >= latest.expires_at_secs {
        return Ok(Some(DeclineCode::EepExpired));
    }
    let (round, claimed) = claim::newest_round(host, &latest.eep_id, latest.version).await?;
    if claimed {
        let transfer = store::get_row::<H, ClaimRow>(
            host,
            EEPS,
            &claim_key(&latest.eep_id, latest.version, round),
        )
        .await
        .map_err(Response::internal_error)?
        .is_some_and(|row| row.purpose == ClaimPurpose::Transfer);
        if transfer {
            return Err(refused("retry-later"));
        }
        return Ok(Some(DeclineCode::EepClaimed));
    }
    Ok(None)
}

/// Enforces the per-day decline cap and queues a coded `eep-decline` for the
/// system drive pass to sign.
pub(crate) async fn send_coded_decline<H: AppHost>(
    host: &H,
    target: DeclineTarget<'_>,
    code: DeclineCode,
    now: u64,
) -> Reply<()> {
    store::ensure_eeps(host).await.map_err(Response::internal_error)?;
    store::ensure_outbox(host).await.map_err(Response::internal_error)?;
    let pend_key = pending_decline_key(target.record_id);
    if store::get_row::<H, DeclineRow>(host, EEPS, &decline_key(target.record_id))
        .await
        .map_err(Response::internal_error)?
        .is_some()
        || store::get_row::<H, PendingDeclineRow>(
            host,
            EEPS,
            &pending_decline_row_key(target.record_id),
        )
        .await
        .map_err(Response::internal_error)?
        .is_some()
    {
        return Ok(());
    }
    limits::take_decline_day(host, target.eep_id, target.version, now).await?;
    let pending = PendingDeclineRow {
        record_id: target.record_id.to_string(),
        holder_did: target.holder_did.to_string(),
        eep_id: target.eep_id.to_string(),
        version: target.version,
        reply_to: target.reply_to.to_string(),
        answer_by_secs: target.answer_by_secs,
        code,
        created_at_secs: now,
    };
    // The row itself lives in `eeps`, so a bundle carries it. `outbox` keeps
    // only the index the drive reads; a dangling index is dropped there.
    let row_key = pending_decline_row_key(target.record_id);
    store::put_row(host, OUTBOX, &pend_key, &PendingRowIndex { row_id: row_key.clone() })
        .await
        .map_err(Response::internal_error)?;
    let _ = store::create_rows(
        host,
        EEPS,
        vec![(row_key, store::row_bytes(&pending).map_err(Response::internal_error)?)],
    )
    .await
    .map_err(Response::internal_error)?;
    Ok(())
}

/// Returns the issuer's latest live version for every EEP currently held by
/// `holder_did`, scanning only `ver:` rows indexed under `holder_did`.
pub(crate) async fn live_latest_held_versions<H: AppHost>(
    host: &H,
    holder_did: &str,
    now: u64,
) -> Reply<Vec<VersionRow>> {
    let rows: Vec<VersionRow> = paging::filter_map(
        host,
        EEPS,
        Some(json!({ "holder_did": holder_did }).to_string()),
        |r| {
            if !r.id.starts_with("ver:") {
                return None;
            }
            serde_json::from_slice(&r.payload).ok()
        },
    )
    .await
    .map_err(Response::internal_error)?;

    let mut latest_by_eep: BTreeMap<String, VersionRow> = BTreeMap::new();
    for row in rows {
        match latest_by_eep.get(&row.eep_id) {
            Some(prev) if prev.version >= row.version => {}
            _ => {
                latest_by_eep.insert(row.eep_id.clone(), row);
            }
        }
    }

    let mut live = Vec::new();
    for (eep_id, row) in latest_by_eep {
        if row.status != "live" || now >= row.expires_at_secs {
            continue;
        }
        let next_exists =
            store::get_row::<H, VersionRow>(host, EEPS, &version_key(&eep_id, row.version + 1))
                .await
                .map_err(Response::internal_error)?
                .is_some();
        if !next_exists {
            live.push(row);
        }
    }
    Ok(live)
}
