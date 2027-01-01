//! `obligation.endorse`: A signs its endorsement of the locked version.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    eep::{
        self,
        transfer::{EepEndorsementPayload, endorsement_end},
    },
    envelope::Response,
    method::{
        Reply,
        obligation::{EndorseInput, EndorseOutput},
    },
    record::{self, Envelope},
    signing,
};

use super::{
    super::{
        records, refused,
        store::{self, HELD, HeldRow, LockFreeRow, LockUse, held_key, lockuse_key},
    },
    lock::locks_for_commitment,
    verify_signed,
};

pub(crate) async fn endorse<H: AppHost>(host: &H, input: EndorseInput) -> Reply<EndorseOutput> {
    let now = clock::now_secs();
    store::ensure_held(host).await.map_err(Response::internal_error)?;
    let me = signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    let locks = locks_for_commitment(host, &input.agreement, &input.commitment_id).await?;
    let Some((eep_id, version, round, lock)) = locks.into_iter().last() else {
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
    let version_env =
        Envelope::from_json(&held.envelope).map_err(|e| Response::internal_error(e.to_string()))?;
    let version_verified =
        record::verify(&version_env, &record::VerifyOptions::new(now).allowing_expired())
            .map_err(|e| Response::internal_error(e.to_string()))?;

    let (envelope, record_id, valid_until_secs) = if let Some(existing) = input.existing {
        let verified = verify_signed(&existing)?;
        let payload: EepEndorsementPayload =
            serde_json::from_value(verified.payload.clone()).map_err(|_| refused("eep-invalid"))?;
        if payload.from_did != me
            || payload.agreement != input.agreement
            || payload.commitment_id != input.commitment_id
            || payload.to_did != lock.to_did
            || payload.part_minor != lock.part_minor
            || payload.after_refusals != lock.refusals
        {
            return Err(refused("eep-invalid"));
        }
        super::verify_endorsement_fields(&payload, &verified, &version_verified)?;
        (existing, verified.record_id, payload.valid_until_secs)
    } else {
        let mut valid_until = endorsement_end(now, input.track_end_secs)
            .ok_or_else(|| refused("endorsement-ended"))?;
        let signed =
            sign_once(host, &held, &version_verified, &lock, &eep_id, version, valid_until).await?;
        let verified = verify_signed(&signed)?;
        let real_end = endorsement_end(verified.issued_at_secs, input.track_end_secs)
            .ok_or_else(|| refused("endorsement-ended"))?;
        let (signed, verified) = if real_end != valid_until {
            valid_until = real_end;
            let again =
                sign_once(host, &held, &version_verified, &lock, &eep_id, version, valid_until)
                    .await?;
            let v = verify_signed(&again)?;
            (again, v)
        } else {
            (signed, verified)
        };
        let payload: EepEndorsementPayload =
            serde_json::from_value(verified.payload.clone()).map_err(|_| refused("eep-invalid"))?;
        super::verify_endorsement_fields(&payload, &verified, &version_verified)?;
        (signed, verified.record_id, payload.valid_until_secs)
    };

    let use_row = LockUse::Endorsed {
        envelope: envelope.clone(),
        record_id: record_id.clone(),
        issued_at_secs: verify_signed(&envelope)?.issued_at_secs,
        valid_until_secs,
        after_refusals: lock.refusals.clone(),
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

async fn sign_once<H: AppHost>(
    host: &H,
    held: &HeldRow,
    version_verified: &syneroym_roym_core::record::VerifiedRecord,
    lock: &store::LockRow,
    eep_id: &str,
    version: u32,
    valid_until_secs: u64,
) -> Reply<String> {
    let me = signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    let version_payload =
        eep::parse_payload(&version_verified.payload).map_err(eep::EepError::into_response)?;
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
        after_refusals: lock.refusals.clone(),
        reply_to: syneroym_roym_core::admit::service_id(host).await,
    };
    let _ = held;
    records::sign_endorsement(host, &payload, version_payload.expires_at_secs).await
}
