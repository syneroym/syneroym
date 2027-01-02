//! `obligation.endorse`: A signs its endorsement of the locked version.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    admit, clock,
    eep::{
        self,
        transfer::{EepEndorsementPayload, endorsement_end},
    },
    envelope::Response,
    method::{
        Reply,
        obligation::{EndorseInput, EndorseOutput},
    },
    record::{self, Envelope, VerifiedRecord},
    signing,
};

use super::{
    super::{
        records, refused,
        store::{self, HELD, HeldRow, LockFreeRow, LockUse, held_key, lockuse_key},
    },
    lock::locks_for_commitment,
    record_id_of, verify_signed,
};

pub(crate) async fn endorse<H: AppHost>(host: &H, input: EndorseInput) -> Reply<EndorseOutput> {
    let now = clock::now_secs();
    store::ensure_held(host).await.map_err(Response::internal_error)?;
    let locks = locks_for_commitment(host, &input.agreement, &input.commitment_id).await?;
    let Some((eep_id, version, round, lock)) =
        locks.into_iter().max_by_key(|(_, _, round, _)| *round)
    else {
        return Err(refused("eep-not-held"));
    };
    let lockuse_id = lockuse_key(&eep_id, version, round);
    if let Some(use_row) = store::get_row::<H, LockUse>(host, HELD, &lockuse_id)
        .await
        .map_err(Response::internal_error)?
    {
        return match use_row {
            LockUse::Endorsed { envelope, record_id, valid_until_secs, .. } => {
                Ok(EndorseOutput { envelope, record_id, valid_until_secs })
            }
            LockUse::Freed { .. } => Err(refused("eep-being-passed")),
        };
    }
    if store::get_row::<H, LockFreeRow>(host, HELD, &store::lockfree_key(&eep_id, version, round))
        .await
        .map_err(Response::internal_error)?
        .is_some()
    {
        return Err(refused("eep-being-passed"));
    }
    let held = store::get_row::<H, HeldRow>(host, HELD, &held_key(&eep_id, version))
        .await
        .map_err(Response::internal_error)?
        .ok_or_else(|| refused("eep-not-held"))?;
    let (version_verified, version_payload) =
        records::verify_eep(host, &held.envelope, now).await?;
    let after_refusals = refusal_ids(&lock.refusals)?;

    let (envelope, record_id, valid_until_secs, issued_at_secs) = choose_endorsement(
        host,
        input.existing.clone(),
        &input,
        &version_verified,
        &version_payload,
        &lock,
        &eep_id,
        version,
        &after_refusals,
        now,
    )
    .await?;
    let use_row = LockUse::Endorsed {
        envelope: envelope.clone(),
        record_id: record_id.clone(),
        issued_at_secs,
        valid_until_secs,
        after_refusals,
        part_minor: lock.part_minor,
    };
    let bytes = store::row_bytes(&use_row).map_err(Response::internal_error)?;
    let clash = store::create_rows(host, HELD, vec![(lockuse_id.clone(), bytes)])
        .await
        .map_err(Response::internal_error)?;
    if clash.is_some() {
        let winner = store::get_row::<H, LockUse>(host, HELD, &lockuse_id)
            .await
            .map_err(Response::internal_error)?
            .ok_or_else(|| Response::internal_error("the winning lockuse row disappeared"))?;
        return match winner {
            LockUse::Endorsed { envelope, record_id, valid_until_secs, .. } => {
                Ok(EndorseOutput { envelope, record_id, valid_until_secs })
            }
            LockUse::Freed { .. } => Err(refused("eep-being-passed")),
        };
    }
    Ok(EndorseOutput { envelope, record_id, valid_until_secs })
}

#[expect(clippy::too_many_arguments, reason = "endorsement signs from its lock and version")]
async fn choose_endorsement<H: AppHost>(
    host: &H,
    existing: Option<String>,
    input: &EndorseInput,
    version_verified: &record::VerifiedRecord,
    version_payload: &eep::EepPayload,
    lock: &store::LockRow,
    eep_id: &str,
    version: u32,
    after_refusals: &[String],
    now: u64,
) -> Reply<(String, String, u64, u64)> {
    let me = signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    if let Some(existing) = existing {
        let verified = verify_own_endorsement(&existing)?;
        let payload: EepEndorsementPayload =
            serde_json::from_value(verified.payload.clone()).map_err(|_| refused("eep-invalid"))?;
        if payload.from_did != me
            || payload.agreement != input.agreement
            || payload.commitment_id != input.commitment_id
            || payload.to_did != lock.to_did
            || payload.part_minor != lock.part_minor
            || payload.after_refusals != after_refusals
        {
            return Err(refused("eep-invalid"));
        }
        super::verify_endorsement_fields(&payload, &verified, version_verified)?;
        return Ok((
            existing,
            verified.record_id,
            payload.valid_until_secs,
            verified.issued_at_secs,
        ));
    }
    let mut valid_until =
        endorsement_end(now, input.track_end_secs).ok_or_else(|| refused("endorsement-ended"))?;
    let signed = sign_once(
        host,
        version_verified,
        version_payload,
        lock,
        eep_id,
        version,
        after_refusals,
        valid_until,
    )
    .await?;
    let verified = verify_signed(&signed)?;
    let real_end = endorsement_end(verified.issued_at_secs, input.track_end_secs)
        .ok_or_else(|| refused("endorsement-ended"))?;
    let (signed, verified) = if real_end != valid_until {
        valid_until = real_end;
        let again = sign_once(
            host,
            version_verified,
            version_payload,
            lock,
            eep_id,
            version,
            after_refusals,
            valid_until,
        )
        .await?;
        let v = verify_signed(&again)?;
        (again, v)
    } else {
        (signed, verified)
    };
    let payload: EepEndorsementPayload =
        serde_json::from_value(verified.payload.clone()).map_err(|_| refused("eep-invalid"))?;
    super::verify_endorsement_fields(&payload, &verified, version_verified)?;
    Ok((signed, verified.record_id, payload.valid_until_secs, verified.issued_at_secs))
}

fn refusal_ids(envelopes: &[String]) -> Reply<Vec<String>> {
    envelopes.iter().map(|text| record_id_of(text)).collect()
}

fn verify_own_endorsement(text: &str) -> Reply<VerifiedRecord> {
    let env = Envelope::from_json(text).map_err(|e| Response::internal_error(e.to_string()))?;
    let opts = record::VerifyOptions::new(env.issued_at_secs).allowing_expired();
    record::verify(&env, &opts).map_err(|e| Response::internal_error(e.to_string()))
}

#[expect(clippy::too_many_arguments, reason = "one endorsed payload carries its lock and version")]
async fn sign_once<H: AppHost>(
    host: &H,
    version_verified: &record::VerifiedRecord,
    version_payload: &eep::EepPayload,
    lock: &store::LockRow,
    eep_id: &str,
    version: u32,
    after_refusals: &[String],
    valid_until_secs: u64,
) -> Reply<String> {
    let me = signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    let payload = EepEndorsementPayload {
        eep_id: eep_id.to_string(),
        version,
        eep_record: version_verified.record_id.clone(),
        issuer_did: version_payload.issuer_did.clone(),
        from_did: me,
        to_did: lock.to_did.clone(),
        part_minor: lock.part_minor,
        agreement: lock.agreement.clone(),
        commitment_id: lock.commitment_id.clone(),
        valid_until_secs,
        after_refusals: after_refusals.to_vec(),
        reply_to: admit::service_id(host).await,
    };
    records::sign_endorsement(host, &payload, version_payload.expires_at_secs).await
}
