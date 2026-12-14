//! `obligation.resolve-return`: sign version v+1 of a claimed return.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    eep::{
        self, Cause, EepPayload, EepStatus, ReturnFacts,
        log::{EepLogEntry, EepLogEvent},
    },
    envelope::Response,
    method::{
        Reply,
        obligation::{ResolveReturnInput, ResolveReturnOutput, ReturnOutcome},
    },
    record::{self, Envelope},
    signing,
    statement::EepRole,
};

use super::{
    claim,
    store::{self, ConfirmedRow, EEPS, VersionRow, confirmed_key, version_key},
};
use crate::app::{eeplog, issue, records, refused};

/// `obligation.resolve-return`: signs the close or the reinstatement of a
/// claimed return, unless the version already exists or the issuer's own card
/// from the conversation verifies.
pub(crate) async fn resolve_return<H: AppHost>(
    host: &H,
    input: ResolveReturnInput,
) -> Reply<ResolveReturnOutput> {
    resolve_return_at(host, input, clock::now_secs()).await
}

pub(crate) async fn resolve_return_at<H: AppHost>(
    host: &H,
    input: ResolveReturnInput,
    now: u64,
) -> Reply<ResolveReturnOutput> {
    let issuer =
        signing::owner_did(host).await.map_err(|e| Response::invalid_params(e.to_string()))?;
    store::ensure_eeps(host).await.map_err(Response::internal_error)?;

    let Some((_, key)) = claim::newest_key(host, &input.agreement, &input.commitment_id).await?
    else {
        return Err(refused("claim-not-held"));
    };
    if !claim::round_holds(host, &key.eep_id, key.version, key.round).await? {
        return Err(refused("claim-not-held"));
    }
    if store::get_row::<H, ConfirmedRow>(
        host,
        EEPS,
        &confirmed_key(&key.eep_id, key.version, key.round),
    )
    .await
    .map_err(Response::internal_error)?
    .is_none()
    {
        return Err(refused("claim-not-held"));
    }

    let prior_row =
        store::get_row::<H, VersionRow>(host, EEPS, &version_key(&key.eep_id, key.version))
            .await
            .map_err(Response::internal_error)?
            .ok_or_else(|| refused("eep-unknown"))?;
    let prior = record::Envelope::from_json(&prior_row.envelope)
        .map_err(|e| Response::internal_error(e.to_string()))?;
    let prior_payload = eep::parse_payload(&prior.payload).map_err(eep::EepError::into_response)?;
    let prior_record_id = prior.record_id().map_err(|e| Response::internal_error(e.to_string()))?;

    let next_version = key.version.checked_add(1).ok_or_else(|| refused("version-superseded"))?;
    let (status, cause) = outcome_parts(&input);
    let facts = ReturnFacts {
        agreement: input.agreement.clone(),
        commitment_id: input.commitment_id.clone(),
        eep_id: key.eep_id.clone(),
        prior: prior_record_id.clone(),
        version: next_version,
        issuer_did: issuer,
        holder_did: prior_payload.holder_did.clone(),
    };

    // A version may already exist. Answer it when it is this agreement's
    // close or reinstatement, and refuse any other cause.
    if let Some(row) =
        store::get_row::<H, VersionRow>(host, EEPS, &version_key(&key.eep_id, next_version))
            .await
            .map_err(Response::internal_error)?
    {
        if stored_matches(&row.envelope, &input) {
            return Ok(ResolveReturnOutput { envelope: row.envelope });
        }
        let rec_id = Envelope::from_json(&row.envelope)
            .ok()
            .and_then(|e| e.record_id().ok())
            .unwrap_or_default();
        let entry = EepLogEntry {
            id: format!("{}:{}:{}", key.eep_id, next_version, EepLogEvent::EepConflict.as_str()),
            occurred_at_secs: row.issued_at_secs,
            recorded_at_secs: now,
            event: EepLogEvent::EepConflict,
            role: EepRole::Issuer,
            eep_id: key.eep_id.clone(),
            version: next_version,
            counterparty_did: prior_payload.holder_did.clone(),
            currency: prior_payload.currency.clone(),
            face_value_minor: prior_payload.face_value_minor,
            agreement: Some(input.agreement.clone()),
            records: vec![rec_id],
        };
        let _ = eeplog::record_conflict(host, entry).await;
        return Err(refused("version-superseded"));
    }

    // A found card from the conversation is the issuer's own signed v+1 for
    // this commitment. Store and answer it whatever its outcome, so no
    // conflicting v+1 can ever be signed.
    if let Some(card) = input.found_card.as_deref()
        && let Ok((verified, _)) = records::verify_eep(host, card, now).await
        && eep::check_return_version(&verified, &facts).is_ok()
    {
        let row = issue::build_row(card, &verified)?;
        let stored = issue::store_under_fence(host, &row).await?;
        return Ok(ResolveReturnOutput { envelope: stored });
    }

    let expires_at_secs =
        prior_payload.expires_at_secs.max(now.saturating_add(eep::RESOLVED_VERSION_MIN_LIFE_SECS));
    let envelope = records::sign_next_version(
        host,
        &prior_payload,
        &prior_record_id,
        status,
        cause,
        expires_at_secs,
    )
    .await?;
    let (verified, _) = records::verify_eep(host, &envelope, now).await?;
    let (prior_verified, _) = records::verify_eep(host, &prior_row.envelope, now).await?;
    eep::check_chain_step(&prior_verified, &verified).map_err(eep::EepError::into_response)?;
    let row = issue::build_row(&envelope, &verified)?;
    let stored = issue::store_under_fence(host, &row).await?;
    Ok(ResolveReturnOutput { envelope: stored })
}

fn outcome_parts(input: &ResolveReturnInput) -> (EepStatus, Cause) {
    match input.outcome {
        ReturnOutcome::Close => (
            EepStatus::Closed,
            Cause::Returned {
                agreement: input.agreement.clone(),
                commitment_id: input.commitment_id.clone(),
            },
        ),
        ReturnOutcome::Reinstate => (
            EepStatus::Live,
            Cause::Reinstated {
                agreement: input.agreement.clone(),
                commitment_id: input.commitment_id.clone(),
            },
        ),
    }
}

fn stored_matches(envelope: &str, input: &ResolveReturnInput) -> bool {
    let Ok(env) = record::Envelope::from_json(envelope) else { return false };
    let Ok(payload) = eep::parse_payload(&env.payload) else { return false };
    cause_matches(&payload, input)
}

fn cause_matches(payload: &EepPayload, input: &ResolveReturnInput) -> bool {
    match (&payload.cause, input.outcome) {
        (Cause::Returned { agreement, commitment_id }, ReturnOutcome::Close)
        | (Cause::Reinstated { agreement, commitment_id }, ReturnOutcome::Reinstate) => {
            agreement == &input.agreement && commitment_id == &input.commitment_id
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests;
