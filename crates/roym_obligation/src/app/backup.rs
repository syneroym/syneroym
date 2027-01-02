//! `obligation.export` and `.import`, and the restore record.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use syneroym_app_host::{
    AppDataLayer, AppHost,
    types::data_layer::{Mutation, RecordWriteValue},
};
use syneroym_roym_core::{
    backup::{self, Bundle, ImportInput},
    clock,
    envelope::Response,
    method::{NoParams, Reply, obligation::ObligationImportOutput},
    paging, signing,
};

use super::{
    SCHEMA_VERSION, eeplog,
    store::{
        self, ClaimRow, EEP_LOG, EEPS, HELD, OPEN_CLAIMS, OUTBOX, OpenClaimRow, PendingOutboxRow,
        PendingRowIndex, PollOutboxRow, RESTORE_LATEST_ID, RestoreRow, SALT_ID, SETTINGS,
        SendState, SentRow, ensure_eep_log, ensure_eeps, ensure_held, ensure_open_claims,
        ensure_outbox, ensure_settings, gc_key, pending_decline_key, pending_outbox_key,
        pending_reissue_key, pending_split_key, poll_outbox_key, restore_key, row_bytes,
    },
};

pub(crate) const SECTION_META: &str = "meta";
pub(crate) const SECTION_EEPS: &str = "eeps";
pub(crate) const SECTION_HELD: &str = "held";
pub(crate) const SECTION_EEP_LOG: &str = "eep_log";
pub(crate) const SECTION_SETTINGS: &str = "settings";

/// The one record of the `meta` section. The export start is signed by the
/// person, so an import can trust the time it bounds catch-up with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportMeta {
    pub export_started_at_secs: u64,
}

pub(crate) async fn export<H: AppHost>(host: &H, _: NoParams) -> Reply<Bundle> {
    // Read the start time before the first section, so a version signed
    // during the export is either in the bundle or after this time.
    let export_started_at_secs = clock::now_secs();
    let owner =
        signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    ensure_eeps(host).await.map_err(Response::internal_error)?;
    ensure_held(host).await.map_err(Response::internal_error)?;
    ensure_settings(host).await.map_err(Response::internal_error)?;
    ensure_eep_log(host).await.map_err(Response::internal_error)?;
    #[cfg(not(target_arch = "wasm32"))]
    Box::pin(eeplog::derive_all(host, export_started_at_secs)).await?;
    #[cfg(target_arch = "wasm32")]
    eeplog::derive_all(host, export_started_at_secs).await?;

    let mut sections = backup::collect_sections(
        host,
        &[(SECTION_EEPS, EEPS), (SECTION_HELD, HELD), (SECTION_EEP_LOG, EEP_LOG)],
    )
    .await
    .map_err(Response::internal_error)?;

    let settings = paging::filter_map(host, SETTINGS, None, |row| {
        if row.id == SALT_ID || row.id == RESTORE_LATEST_ID {
            return None;
        }
        let payload: Value = serde_json::from_slice(&row.payload).ok()?;
        Some(json!({ "id": row.id, "payload": payload }))
    })
    .await
    .map_err(Response::internal_error)?;

    sections.insert(SECTION_META.to_string(), vec![json!(ExportMeta { export_started_at_secs })]);
    sections.insert(SECTION_SETTINGS.to_string(), settings);
    backup::export_signed_bundle(host, owner, SCHEMA_VERSION, sections, export_started_at_secs)
        .await
}

pub(crate) async fn import<H: AppHost>(
    host: &H,
    input: ImportInput,
) -> Reply<ObligationImportOutput> {
    let bundle = input.bundle;
    let now = clock::now_secs();
    let owner =
        signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    backup::check_signed_bundle(&bundle, &owner, now)
        .map_err(|e| Response::invalid_params(e.to_string()))?;
    for (name, declared) in &bundle.manifest.sections {
        if declared.schema_version != SCHEMA_VERSION {
            return Err(Response::invalid_params(format!(
                "section '{name}' has schema version {}, this node requires {SCHEMA_VERSION}",
                declared.schema_version
            )));
        }
    }

    let meta: ExportMeta = bundle
        .sections
        .get(SECTION_META)
        .and_then(|records| records.first())
        .and_then(|value| serde_json::from_value(value.clone()).ok())
        .ok_or_else(|| Response::invalid_params("backup-meta-missing"))?;

    // A fresh node has no collections yet; a restore is often the first
    // write on it.
    ensure_eeps(host).await.map_err(Response::internal_error)?;
    ensure_held(host).await.map_err(Response::internal_error)?;
    ensure_open_claims(host).await.map_err(Response::internal_error)?;
    ensure_outbox(host).await.map_err(Response::internal_error)?;
    ensure_settings(host).await.map_err(Response::internal_error)?;
    ensure_eep_log(host).await.map_err(Response::internal_error)?;

    let mut imported = BTreeMap::new();
    for (section, collection) in [
        (SECTION_EEPS, EEPS),
        (SECTION_HELD, HELD),
        (SECTION_SETTINGS, SETTINGS),
        (SECTION_EEP_LOG, EEP_LOG),
    ] {
        let Some(records) = bundle.sections.get(section) else { continue };
        let rows = section_rows(records)?;
        let count = rows.len();
        for chunk in rows.chunks(100) {
            AppDataLayer::batch_mutate(host, collection.to_string(), chunk.to_vec())
                .await
                .map_err(|e| Response::internal_error(e.to_string()))?;
        }
        imported.insert(collection.to_string(), count);
    }

    if let Some(eeps_records) = bundle.sections.get(SECTION_EEPS) {
        rebuild_open_claims(host, eeps_records).await?;
        rebuild_outbox(host, eeps_records, now).await?;
    }

    record_restore(host, meta.export_started_at_secs, now).await?;
    Ok(ObligationImportOutput { imported })
}

async fn rebuild_open_claims<H: AppHost>(host: &H, records: &[Value]) -> Reply<()> {
    let mut done_suffixes = HashSet::new();
    let mut claims = Vec::new();
    for record in records {
        let Some(id) = record.get("id").and_then(Value::as_str) else { continue };
        if let Some(suffix) = id.strip_prefix("free:").or_else(|| id.strip_prefix("confirmed:")) {
            done_suffixes.insert(suffix.to_string());
        } else if let Some(suffix) = id.strip_prefix("claim:")
            && let Some(payload) = record.get("payload")
            && let Ok(row) = serde_json::from_value::<ClaimRow>(payload.clone())
            && row.purpose == store::ClaimPurpose::Return
        {
            claims.push((id.to_string(), suffix.to_string(), row));
        }
    }
    let mut writes = Vec::new();
    for (id, suffix, row) in claims {
        if done_suffixes.contains(&suffix) {
            continue;
        }
        let open = OpenClaimRow { quote_expires_at_secs: row.quote_expires_at_secs };
        let payload = row_bytes(&open).map_err(Response::internal_error)?;
        writes.push(Mutation::Put(RecordWriteValue { id, payload }));
    }
    for chunk in writes.chunks(100) {
        AppDataLayer::batch_mutate(host, OPEN_CLAIMS.to_string(), chunk.to_vec())
            .await
            .map_err(|e| Response::internal_error(e.to_string()))?;
    }
    Ok(())
}

async fn rebuild_outbox<H: AppHost>(host: &H, records: &[Value], now: u64) -> Reply<()> {
    let mut sent_rows = BTreeMap::new();
    let mut out_keys = Vec::new();
    let mut send_rows = Vec::new();
    let mut key_to_answer_id = BTreeMap::new();
    let mut pending_indexes = Vec::new();

    for record in records {
        let Some(id) = record.get("id").and_then(Value::as_str) else { continue };
        if let Some(key) = id.strip_prefix("sent:")
            && let Some(payload) = record.get("payload")
            && let Ok(sent) = serde_json::from_value::<SentRow>(payload.clone())
        {
            sent_rows.insert(key.to_string(), sent.sent_at_secs);
        } else if let Some(key) = id.strip_prefix("out:") {
            out_keys.push(key.to_string());
        } else if let Some(key) = id.strip_prefix("pendsplit:") {
            pending_indexes.push((pending_split_key(key), id.to_string()));
        } else if let Some(key) = id.strip_prefix("penddecl:") {
            pending_indexes.push((pending_decline_key(key), id.to_string()));
        } else if let Some(key) = id.strip_prefix("pendreissue:") {
            pending_indexes.push((pending_reissue_key(key), id.to_string()));
        } else if (id.starts_with("decline:")
            || id.starts_with("reqsend:")
            || id.starts_with("holdingsend:")
            || id.starts_with("anssend:"))
            && let Some(payload) = record.get("payload")
            && let Ok(send) = serde_json::from_value::<SendState>(payload.clone())
        {
            key_to_answer_id.insert(send.idempotency_key.clone(), id.to_string());
            send_rows.push((id.to_string(), send));
        }
    }

    let mut writes = Vec::new();
    for (outbox_id, row_id) in pending_indexes {
        let payload = row_bytes(&PendingRowIndex { row_id }).map_err(Response::internal_error)?;
        writes.push(Mutation::Put(RecordWriteValue { id: outbox_id, payload }));
    }
    for key in out_keys {
        if sent_rows.contains_key(&key) {
            continue;
        }
        let Some(answer_row_id) = key_to_answer_id.get(&key).cloned() else { continue };
        let pending =
            PendingOutboxRow { collection: EEPS.to_string(), answer_row_id, created_at_secs: now };
        let payload = row_bytes(&pending).map_err(Response::internal_error)?;
        writes.push(Mutation::Put(RecordWriteValue { id: pending_outbox_key(&key), payload }));
    }
    let mut open_sent_keys = HashSet::new();
    for (answer_row_id, send) in send_rows {
        if !send.final_read && sent_rows.contains_key(&send.idempotency_key) {
            open_sent_keys.insert(send.idempotency_key.clone());
            let poll = PollOutboxRow { answer_row_id };
            let payload = row_bytes(&poll).map_err(Response::internal_error)?;
            writes.push(Mutation::Put(RecordWriteValue {
                id: poll_outbox_key(&send.idempotency_key),
                payload,
            }));
        }
    }
    for (key, sent_at_secs) in sent_rows {
        if open_sent_keys.contains(&key) {
            continue;
        }
        let payload =
            serde_json::to_vec(&json!({ "collection": EEPS, "sent_at_secs": sent_at_secs }))
                .map_err(|e| Response::internal_error(e.to_string()))?;
        writes.push(Mutation::Put(RecordWriteValue { id: gc_key(&key), payload }));
    }

    for chunk in writes.chunks(100) {
        AppDataLayer::batch_mutate(host, OUTBOX.to_string(), chunk.to_vec())
            .await
            .map_err(|e| Response::internal_error(e.to_string()))?;
    }
    Ok(())
}

fn section_rows(records: &[Value]) -> Result<Vec<Mutation>, Response> {
    let mut rows = Vec::with_capacity(records.len());
    for record in records {
        #[derive(Deserialize)]
        struct Row {
            id: String,
            payload: Value,
        }
        let row: Row = serde_json::from_value(record.clone())
            .map_err(|e| Response::invalid_params(e.to_string()))?;
        let payload = serde_json::to_vec(&row.payload)
            .map_err(|e| Response::internal_error(e.to_string()))?;
        rows.push(Mutation::Put(RecordWriteValue { id: row.id, payload }));
    }
    Ok(rows)
}

/// Writes the restore row that makes this restore known to catch-up. A
/// repeated import of the same backup writes no second row, so a re-import
/// days later cannot widen the catch-up window. Also keeps `restore:latest`
/// in `settings` so wire catch-up never scans `eeps`.
async fn record_restore<H: AppHost>(
    host: &H,
    backup_at_secs: u64,
    restored_at_secs: u64,
) -> Reply<()> {
    let latest = latest_restore(host).await?;
    if let Some((_, existing)) = latest.as_ref()
        && existing.backup_at_secs == backup_at_secs
    {
        if store::get_row::<H, RestoreRow>(host, SETTINGS, RESTORE_LATEST_ID)
            .await
            .map_err(Response::internal_error)?
            .is_none()
        {
            store::put_row(host, SETTINGS, RESTORE_LATEST_ID, existing)
                .await
                .map_err(Response::internal_error)?;
        }
        return Ok(());
    }
    let mut n = latest.map_or(1, |(n, _)| n.saturating_add(1));
    loop {
        let row = RestoreRow { backup_at_secs, restored_at_secs };
        let payload =
            serde_json::to_vec(&row).map_err(|e| Response::internal_error(e.to_string()))?;
        let values = vec![RecordWriteValue { id: restore_key(n), payload }];
        match AppDataLayer::create(host, EEPS.to_string(), values).await {
            Ok(None) => {
                store::put_row(host, SETTINGS, RESTORE_LATEST_ID, &row)
                    .await
                    .map_err(Response::internal_error)?;
                return Ok(());
            }
            Ok(Some(_)) => n = n.saturating_add(1),
            Err(e) => return Err(Response::internal_error(e.to_string())),
        }
    }
}

async fn latest_restore<H: AppHost>(host: &H) -> Reply<Option<(u32, RestoreRow)>> {
    let rows = paging::query_all_with_ids::<H, RestoreRow>(host, EEPS, None)
        .await
        .map_err(Response::internal_error)?;
    let mut latest: Option<(u32, RestoreRow)> = None;
    for (id, row) in rows {
        let Some(n) = id.strip_prefix("restore:").and_then(|n| n.parse::<u32>().ok()) else {
            continue;
        };
        if latest.as_ref().is_none_or(|(current, _)| n > *current) {
            latest = Some((n, row));
        }
    }
    Ok(latest)
}

#[cfg(test)]
mod tests;
