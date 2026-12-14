//! Catch-up after a known restore on the issuer's node.

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    eep,
    envelope::Response,
    paging,
    record::{self, KeyCheck, RevocationSource, VerifyOptions},
    revocations, signing,
};

use super::{
    fork::{self, ForkDetails},
    issue,
    store::{self, EEPS, RESTORE_LATEST_ID, RestoreRow, SETTINGS, VersionRow, version_key},
};

pub(crate) enum CatchUp {
    Accepted,
    NotNewer,
    Refused,
    RetryLater,
}

/// Checks whether an issuer-signed version `w_text` can be stored as the new
/// latest version after a known restore. Reads `restore:latest` in `settings`
/// first so a node with no restore never scans `eeps` or reads anchors.
pub(crate) async fn try_catch_up<H: AppHost>(
    host: &H,
    w_text: &str,
    now: u64,
) -> Result<CatchUp, Response> {
    store::ensure_settings(host).await.map_err(Response::internal_error)?;
    let Some(restore) = store::get_row::<H, RestoreRow>(host, SETTINGS, RESTORE_LATEST_ID)
        .await
        .map_err(Response::internal_error)?
    else {
        return Ok(CatchUp::NotNewer);
    };

    let me = signing::owner_did(host).await.map_err(|e| Response::invalid_params(e.to_string()))?;
    let Ok(w_verified) = record::verify_json(w_text, &VerifyOptions::new(now).allowing_expired())
    else {
        return Ok(CatchUp::NotNewer);
    };
    let Ok(w_payload) = eep::parse_payload(&w_verified.payload) else {
        return Ok(CatchUp::NotNewer);
    };
    if eep::check_payload(&w_payload, &w_verified).is_err() || w_payload.issuer_did != me {
        return Ok(CatchUp::NotNewer);
    }

    store::ensure_eeps(host).await.map_err(Response::internal_error)?;
    let versions: Vec<VersionRow> = paging::filter_map(
        host,
        EEPS,
        Some(json!({ "eep_id": w_payload.eep_id }).to_string()),
        |row| {
            if !row.id.starts_with("ver:") {
                return None;
            }
            serde_json::from_slice(&row.payload).ok()
        },
    )
    .await
    .map_err(Response::internal_error)?;

    let max_version = versions.iter().map(|v| v.version).max().unwrap_or(0);
    if w_payload.version <= max_version {
        if let Some(existing) = versions.iter().find(|v| v.version == w_payload.version) {
            let existing_id = fork::record_id_of(&existing.envelope);
            if !existing_id.is_empty() && existing_id != w_verified.record_id {
                fork::record_fork(
                    host,
                    EEPS,
                    ForkDetails {
                        eep_id: &w_payload.eep_id,
                        version: w_payload.version,
                        existing_record_id: &existing_id,
                        existing_version: w_payload.version,
                        other_record_id: &w_verified.record_id,
                        other_envelope: w_text,
                    },
                    now,
                )
                .await?;
            }
        }
        return Ok(CatchUp::NotNewer);
    }

    if w_verified.issued_at_secs <= restore.backup_at_secs
        || w_verified.issued_at_secs >= restore.restored_at_secs
    {
        return Ok(CatchUp::Refused);
    }

    let set = revocations::load(host, &[&me], now).await;
    match set.check_key(&me, &w_verified.signer_did) {
        KeyCheck::Unknown => return Ok(CatchUp::RetryLater),
        KeyCheck::Listed(entry) if entry.effective_from() <= w_verified.issued_at_secs => {
            return Ok(CatchUp::Refused);
        }
        KeyCheck::NotListed | KeyCheck::Listed(_) => {}
    }

    if let Some(post) =
        versions.iter().find(|v| !v.caught_up && v.issued_at_secs > restore.restored_at_secs)
    {
        let existing_id = fork::record_id_of(&post.envelope);
        fork::record_fork(
            host,
            EEPS,
            ForkDetails {
                eep_id: &w_payload.eep_id,
                version: w_payload.version,
                existing_record_id: &existing_id,
                existing_version: post.version,
                other_record_id: &w_verified.record_id,
                other_envelope: w_text,
            },
            now,
        )
        .await?;
        return Ok(CatchUp::Refused);
    }

    let mut row = issue::build_row(w_text, &w_verified)?;
    row.revocation = "good".to_string();
    row.caught_up = true;
    let key = version_key(&row.eep_id, row.version);
    let bytes = store::row_bytes(&row).map_err(Response::internal_error)?;
    let _ = store::create_rows(host, EEPS, vec![(key, bytes)])
        .await
        .map_err(Response::internal_error)?;
    Ok(CatchUp::Accepted)
}

#[cfg(test)]
mod tests;
