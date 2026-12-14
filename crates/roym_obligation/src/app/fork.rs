//! Fork verification (`eep.fork-proof`) and fork detection on both issuer
//! and holder sides.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    eep::{self, EepPayload},
    envelope::Response,
    method::{
        Reply,
        obligation::{ForkProofInput, ForkProofOutput},
    },
    record::{self, Envelope, RECORD_EEP, VerifiedRecord},
    signing,
};

use super::{
    records,
    store::{self, EEPS, ForkRow, VersionRow, fork_key, version_key},
};
use crate::app::refused;

/// `eep.fork-proof`: verifies two EEP envelopes and proves they share an
/// `(eep_id, version, issuer_did)` while having different record ids.
pub(crate) async fn proof<H: AppHost>(host: &H, input: ForkProofInput) -> Reply<ForkProofOutput> {
    let now = clock::now_secs();
    let (v_a, p_a) = records::verify_eep(host, &input.a, now).await?;
    let (v_b, p_b) = records::verify_eep(host, &input.b, now).await?;
    if p_a.eep_id != p_b.eep_id
        || p_a.version != p_b.version
        || p_a.issuer_did != p_b.issuer_did
        || v_a.record_id == v_b.record_id
    {
        return Err(refused("eep-invalid"));
    }
    Ok(ForkProofOutput {
        eep_id: p_a.eep_id,
        version: p_a.version,
        issuer_did: p_a.issuer_did,
        a: v_a.record_id,
        b: v_b.record_id,
    })
}

/// Inputs describing one detected EEP version fork.
pub(crate) struct ForkDetails<'a> {
    pub eep_id: &'a str,
    pub version: u32,
    pub existing_record_id: &'a str,
    pub existing_version: u32,
    pub other_record_id: &'a str,
    pub other_envelope: &'a str,
}

/// Records `fork:<eep_id>:<version>:<other_record_id>` in `collection` once.
pub(crate) async fn record_fork<H: AppHost>(
    host: &H,
    collection: &str,
    details: ForkDetails<'_>,
    now: u64,
) -> Reply<()> {
    let row = ForkRow {
        kind: "fork".to_string(),
        eep_id: details.eep_id.to_string(),
        version: details.version,
        existing_record_id: details.existing_record_id.to_string(),
        existing_version: details.existing_version,
        other_record_id: details.other_record_id.to_string(),
        envelope: details.other_envelope.to_string(),
        detected_at_secs: now,
    };
    let key = fork_key(details.eep_id, details.version, details.other_record_id);
    let bytes = store::row_bytes(&row).map_err(Response::internal_error)?;
    let _ = store::create_rows(host, collection, vec![(key, bytes)])
        .await
        .map_err(Response::internal_error)?;
    Ok(())
}

/// If `text` is a valid version signed by this node and the stored `ver:` row
/// for `(eep_id, version)` has another record id, records a fork in `eeps`.
pub(crate) async fn check_issuer_version_envelope<H: AppHost>(
    host: &H,
    text: &str,
    now: u64,
) -> Reply<bool> {
    let Ok(env) = Envelope::from_json(text) else {
        return Ok(false);
    };
    if env.record_type != RECORD_EEP {
        return Ok(false);
    }
    let Ok(payload) = eep::parse_payload(&env.payload) else {
        return Ok(false);
    };
    let Ok(record_id) = env.record_id() else {
        return Ok(false);
    };
    // Cheap facts first: a version that is not this node's own, or that is
    // already stored, is not a fork and needs no anchor read.
    let me = signing::owner_did(host).await.map_err(|e| Response::invalid_params(e.to_string()))?;
    if payload.issuer_did != me {
        return Ok(false);
    }
    store::ensure_eeps(host).await.map_err(Response::internal_error)?;
    let Some(stored) =
        store::get_row::<H, VersionRow>(host, EEPS, &version_key(&payload.eep_id, payload.version))
            .await
            .map_err(Response::internal_error)?
    else {
        return Ok(false);
    };
    let Ok(stored_env) = Envelope::from_json(&stored.envelope) else {
        return Ok(false);
    };
    let Ok(existing_id) = stored_env.record_id() else {
        return Ok(false);
    };
    if existing_id == record_id {
        return Ok(false);
    }

    let Ok((verified, payload)) = records::verify_eep(host, text, now).await else {
        return Ok(false);
    };
    check_issuer_fork_verified(host, &verified, &payload, text, now).await
}

/// Same check when `verified` and `payload` have already been verified.
pub(crate) async fn check_issuer_fork_verified<H: AppHost>(
    host: &H,
    verified: &VerifiedRecord,
    payload: &EepPayload,
    text: &str,
    now: u64,
) -> Reply<bool> {
    let me = signing::owner_did(host).await.map_err(|e| Response::invalid_params(e.to_string()))?;
    if payload.issuer_did != me {
        return Ok(false);
    }
    store::ensure_eeps(host).await.map_err(Response::internal_error)?;
    let Some(stored) =
        store::get_row::<H, VersionRow>(host, EEPS, &version_key(&payload.eep_id, payload.version))
            .await
            .map_err(Response::internal_error)?
    else {
        return Ok(false);
    };
    let Ok(stored_env) = Envelope::from_json(&stored.envelope) else {
        return Ok(false);
    };
    let Ok(existing_id) = stored_env.record_id() else {
        return Ok(false);
    };
    if existing_id == verified.record_id {
        return Ok(false);
    }
    record_fork(
        host,
        EEPS,
        ForkDetails {
            eep_id: &payload.eep_id,
            version: payload.version,
            existing_record_id: &existing_id,
            existing_version: payload.version,
            other_record_id: &verified.record_id,
            other_envelope: text,
        },
        now,
    )
    .await?;
    Ok(true)
}

/// Extracts `record_id` from a stored record envelope, empty on parse error.
pub(crate) fn record_id_of(envelope: &str) -> String {
    record::Envelope::from_json(envelope)
        .ok()
        .and_then(|env| env.record_id().ok())
        .unwrap_or_default()
}

/// Ensures `eep` module import stays aligned if any helper inspects causes.
pub(crate) fn _is_eep_record(env: &Envelope) -> bool {
    env.record_type == RECORD_EEP && eep::parse_payload(&env.payload).is_ok()
}

#[cfg(test)]
mod tests;
