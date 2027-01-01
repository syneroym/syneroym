//! The issuer's side of a transfer: admission, decision, signing and
//! refusals. Only the drive signs; the wire handler stores the facts.

use std::collections::BTreeMap;

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    admit, clock,
    eep::{
        self, Cause, EepPayload, EepStatus, Origin, SplitPartRef,
        requests::DeclineCode,
        transfer::{
            EepEndorsementPayload, EepReissueRefusalPayload, EepReissueRequestPayload,
            LATE_REQUEST_WAIT_SECS, MAX_AFTER_REFUSALS, RefusalReason, UsedBy, check_endorsement,
            check_refusal, check_reissue_request, refusal_answers, reissued_expiry,
        },
    },
    envelope::Response,
    method::{
        Reply,
        obligation::{ReissueInput, WireOk},
    },
    record::{self, Envelope, VerifiedRecord, VerifyOptions},
    signing,
};

use super::{
    catch_up::{self, CatchUp},
    claim,
    demand::decline::DeclineTarget,
    fork, issue, limits, records, refused,
    store::{
        self, AnswerRow, ClaimPurpose, ClaimRow, EEPS, LateRow, LockAnswerRow, OUTBOX,
        PendingReissueRow, PendingRowIndex, RefSigRow, RefusalRow, VersionRow, answer_key,
        claim_key, done_key, late_key, pending_reissue_row_key, pendreissue_key,
    },
    wire, wire_request,
};

pub(crate) mod decide;
pub(crate) mod rows;

pub(crate) use rows::*;

/// `obligation.reissue`: admits a reissue request and stores the decision's
/// facts. A wire call never signs in the person's name.
pub(crate) async fn receive<H: AppHost>(host: &H, input: ReissueInput) -> Reply<WireOk> {
    let now = clock::now_secs();
    let Some((request_id, endorsement_id)) = peek(&input) else {
        return wire::junk(host, now, "eep-invalid").await;
    };
    store::ensure_eeps(host).await.map_err(Response::internal_error)?;
    store::ensure_outbox(host).await.map_err(Response::internal_error)?;
    let me = signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;

    // Repeat: send the stored answer again.
    if let Some(answer) = store::get_row::<H, AnswerRow>(host, EEPS, &answer_key(&endorsement_id))
        .await
        .map_err(Response::internal_error)?
    {
        let request: EepReissueRequestPayload =
            serde_json::from_value(verify_req(host, &input.request, now).await?.payload)
                .map_err(|_| refused("eep-invalid"))?;
        rows::send_answer_again(host, &answer, &request, &input, now).await?;
        return Ok(WireOk {});
    }

    let Some(admitted) = admit(host, &input, &me, now).await? else {
        return wire::junk(host, now, "eep-invalid").await;
    };
    if admitted.eep_unknown {
        return wire::junk(host, now, "eep-unknown").await;
    }

    // At most three reads of the facts; a clash rereads and decides again.
    for attempt in 0..3 {
        let decision = decide_from_rows(host, &admitted, now).await?;
        match decision {
            decide::Decision::SendAgain => {
                if let Some(answer) = rows::find_answer_for_endorsement(host, &admitted).await? {
                    rows::send_answer_again(host, &answer, &admitted.request, &input, now).await?;
                    return Ok(WireOk {});
                }
                return Err(refused("retry-later"));
            }
            decide::Decision::RetryLater => return Err(refused("retry-later")),
            decide::Decision::Late => {
                rows::store_late(host, &admitted, now).await?;
                return Ok(WireOk {});
            }
            decide::Decision::RefuseVersion { reason, used_by } => {
                rows::store_refusal_row(host, &admitted, reason, used_by, now).await?;
                return Ok(WireOk {});
            }
            decide::Decision::RefuseEndorsement { reason, used_by } => {
                rows::store_answer_refusal(host, &admitted, reason, used_by, now).await?;
                return Ok(WireOk {});
            }
            decide::Decision::Reissue { round } => {
                match rows::store_pending_reissue(host, &admitted, round, now).await? {
                    true => return Ok(WireOk {}),
                    false => {
                        if attempt == 2 {
                            return Err(refused("retry-later"));
                        }
                    }
                }
            }
        }
    }
    Err(refused("retry-later"))
}

pub(crate) struct Admitted {
    pub(crate) request: EepReissueRequestPayload,
    pub(crate) request_v: VerifiedRecord,
    pub(crate) request_text: String,
    pub(crate) endorsement: EepEndorsementPayload,
    pub(crate) endorsement_v: VerifiedRecord,
    pub(crate) endorsement_text: String,
    pub(crate) version: EepPayload,
    pub(crate) version_v: VerifiedRecord,
    pub(crate) version_text: String,
    pub(crate) refusals: Vec<String>,
    pub(crate) arrived_at_secs: u64,
    pub(crate) latest: Option<VersionRow>,
    pub(crate) eep_unknown: bool,
}

fn peek(input: &ReissueInput) -> Option<(String, String)> {
    let req = Envelope::from_json(&input.request).ok()?;
    if req.record_type != record::RECORD_EEP_REISSUE_REQUEST {
        return None;
    }
    let request_id = req.record_id().ok()?;
    let endorsement = req.payload.get("endorsement")?.as_str()?.to_string();
    Some((request_id, endorsement))
}

async fn verify_req<H: AppHost>(host: &H, text: &str, now: u64) -> Reply<VerifiedRecord> {
    let masters = records::masters_of(text);
    let refs: Vec<&str> = masters.iter().map(String::as_str).collect();
    records::verify_with_revocations(host, text, now, &refs).await
}

async fn admit<H: AppHost>(
    host: &H,
    input: &ReissueInput,
    me: &str,
    now: u64,
) -> Reply<Option<Admitted>> {
    let Ok(request_v) = verify_req(host, &input.request, now).await else {
        return Ok(None);
    };
    let Ok(request) = serde_json::from_value::<EepReissueRequestPayload>(request_v.payload.clone())
    else {
        return Ok(None);
    };
    let Ok(endorsement_v) = verify_req(host, &input.endorsement, now).await else {
        return Ok(None);
    };
    let Ok(endorsement) =
        serde_json::from_value::<EepEndorsementPayload>(endorsement_v.payload.clone())
    else {
        return Ok(None);
    };
    let Ok((version_v, version)) = records::verify_eep(host, &input.version, now).await else {
        return Ok(None);
    };
    if version.issuer_did != me {
        return Ok(None);
    }
    if check_endorsement(&endorsement, &endorsement_v, &version_v).is_err() {
        return Ok(None);
    }
    if check_reissue_request(&request, &request_v, &endorsement_v).is_err() {
        return Ok(None);
    }
    if endorsement.after_refusals.len() > MAX_AFTER_REFUSALS {
        return Ok(None);
    }
    let Ok(refusal_ids) = check_refusals(host, &endorsement, &input.refusals, me, now).await else {
        return Ok(None);
    };
    let _ = refusal_ids;

    let mut versions = wire_request::load_versions(host, &endorsement.eep_id).await?;
    versions.sort_by_key(|v| v.version);
    let mut eep_unknown = false;
    if versions.last().is_none_or(|latest| endorsement.version > latest.version) {
        match catch_up::try_catch_up(host, &input.version, now).await? {
            CatchUp::Accepted => {
                versions = wire_request::load_versions(host, &endorsement.eep_id).await?;
            }
            CatchUp::RetryLater => return Err(refused("retry-later")),
            CatchUp::NotNewer => {
                if let Some(stored) = versions.iter().find(|v| v.version == endorsement.version)
                    && stored.envelope != input.version
                {
                    let _ = fork::check_issuer_fork_verified(
                        host,
                        &version_v,
                        &version,
                        &input.version,
                        now,
                    )
                    .await?;
                }
            }
            CatchUp::Refused => {}
        }
    }
    if versions.is_empty() {
        eep_unknown = true;
    } else if let Some(stored) = versions.iter().find(|v| v.version == endorsement.version)
        && stored.envelope != input.version
    {
        let _ = fork::check_issuer_fork_verified(host, &version_v, &version, &input.version, now)
            .await?;
    }
    let latest = versions.into_iter().max_by_key(|v| v.version);
    let arrived_at_secs = arrival(host, input, &request_v, now).await?;
    Ok(Some(Admitted {
        request,
        request_v,
        request_text: input.request.clone(),
        endorsement,
        endorsement_v,
        endorsement_text: input.endorsement.clone(),
        version,
        version_v,
        version_text: input.version.clone(),
        refusals: input.refusals.clone(),
        arrived_at_secs,
        latest,
        eep_unknown,
    }))
}

async fn check_refusals<H: AppHost>(
    host: &H,
    endorsement: &EepEndorsementPayload,
    refusals: &[String],
    me: &str,
    now: u64,
) -> Reply<Vec<String>> {
    if refusals.len() != endorsement.after_refusals.len() {
        return Err(refused("eep-invalid"));
    }
    let mut ids = Vec::new();
    for text in refusals {
        let Ok(verified) = verify_req(host, text, now).await else {
            return Err(refused("eep-invalid"));
        };
        if verified.record_type != record::RECORD_EEP_REISSUE_REFUSAL || verified.issuer != me {
            return Err(refused("eep-invalid"));
        }
        let Ok(p) = serde_json::from_value::<EepReissueRefusalPayload>(verified.payload.clone())
        else {
            return Err(refused("eep-invalid"));
        };
        if check_refusal(&p, &verified).is_err()
            || p.eep_id != endorsement.eep_id
            || p.version != endorsement.version
            || p.eep_record != endorsement.eep_record
            || p.issuer_did != endorsement.issuer_did
            || p.holder_did != endorsement.from_did
            || p.endorsement.is_none()
        {
            return Err(refused("eep-invalid"));
        }
        let allowed = matches!(
            p.reason,
            RefusalReason::EepExpired
                | RefusalReason::EndorsementEnded
                | RefusalReason::VersionUnknown
        ) || (p.reason == RefusalReason::EepClaimed
            && matches!(p.used_by, Some(UsedBy::Agreement { .. })));
        if !allowed || !endorsement.after_refusals.contains(&verified.record_id) {
            return Err(refused("eep-invalid"));
        }
        ids.push(verified.record_id);
    }
    ids.sort();
    let mut expected = endorsement.after_refusals.clone();
    expected.sort();
    if ids != expected {
        return Err(refused("eep-invalid"));
    }
    Ok(ids)
}

/// The arrival is the earliest of the mailbox's stored time, the direct call
/// time and a good first deposit proof.
async fn arrival<H: AppHost>(
    host: &H,
    input: &ReissueInput,
    request_v: &VerifiedRecord,
    now: u64,
) -> Reply<u64> {
    let mut arrived = admit::delivery(host).await.map_or(now, |d| d.stored_at_secs);
    if let Some(proof) = &input.first_deposit {
        let interface = syneroym_roym_core::services::OBLIGATION.interface.to_string();
        if let Ok(checked) = host.check_deposit_proof(proof.clone(), interface).await {
            if checked.sender == request_v.issuer {
                arrived = arrived.min(checked.stored_at_secs);
            }
        }
    }
    Ok(arrived)
}

pub(crate) async fn decide_from_rows<H: AppHost>(
    host: &H,
    a: &Admitted,
    now: u64,
) -> Reply<decide::Decision> {
    let versions = wire_request::load_versions(host, &a.endorsement.eep_id).await?;
    let latest = versions.iter().map(|v| v.version).max();
    let next_row = versions.iter().find(|v| v.version == a.endorsement.version + 1);
    let next = match next_row {
        Some(row) => {
            let env = Envelope::from_json(&row.envelope).ok();
            let payload = env.as_ref().and_then(|e| eep::parse_payload(&e.payload).ok());
            let row_id = env.as_ref().and_then(|e| e.record_id().ok()).unwrap_or_default();
            payload.map(|p| {
                let endorsement = match &p.cause {
                    Cause::Transferred { endorsement } => Some(endorsement.clone()),
                    Cause::Split { endorsement, .. } => endorsement.clone(),
                    _ => None,
                };
                (endorsement, row_id, p.cause.kind().to_string())
            })
        }
        None => None,
    };
    let (round_no, holds) =
        claim::newest_round(host, &a.endorsement.eep_id, a.endorsement.version).await?;
    let round = if holds {
        match store::get_row::<H, ClaimRow>(
            host,
            EEPS,
            &claim_key(&a.endorsement.eep_id, a.endorsement.version, round_no),
        )
        .await
        .map_err(Response::internal_error)?
        {
            Some(row) if row.purpose == ClaimPurpose::Return => {
                decide::RoundState::Return { agreement: row.agreement }
            }
            Some(_) => decide::RoundState::Other,
            None => decide::RoundState::Free { next: round_no.saturating_add(1) },
        }
    } else {
        decide::RoundState::Free { next: round_no.saturating_add(1) }
    };
    let next_refs = decide::NextVersion {
        endorsement: next.as_ref().and_then(|(e, _, _)| e.clone()),
        record_id: next.as_ref().map(|(_, id, _)| id.clone()).unwrap_or_default(),
        cause_kind: next.as_ref().map(|(_, _, k)| k.clone()).unwrap_or_default(),
    };
    let facts = decide::ReissueFacts {
        endorsement_id: &a.endorsement_v.record_id,
        version: a.endorsement.version,
        latest,
        next: next.as_ref().map(|_| next_refs),
        round,
        transferable: a.version.transferable,
        valid_until_secs: a.endorsement.valid_until_secs,
        expires_at_secs: a.version.expires_at_secs,
        arrived_at_secs: a.arrived_at_secs,
        now,
    };
    Ok(decide::decide(&facts))
}

#[cfg(test)]
mod tests;
