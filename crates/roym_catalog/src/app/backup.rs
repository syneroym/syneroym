use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use syneroym_app_host::{
    AppDataLayer, AppHost,
    types::data_layer::{Mutation, RecordWriteValue},
};
use syneroym_roym_core::{
    backup::{self, Bundle, ImportInput, SECTION_INTENTS},
    clock,
    envelope::Response,
    intent::{self, IntentPayload},
    method::{NoParams, Reply},
    record::{Envelope, RECORD_INTENT, VerifyOptions, verify_json},
    signing,
};

use super::{INTENTS, SCHEMA_VERSION, ensure_coll, ensure_intents, image_ops};

/// One intent row the import will write, with the row it replaces.
struct ImportedRecord {
    id: String,
    next: IntentPayload,
    prior: Option<IntentPayload>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogImportOutput {
    pub imported: BTreeMap<String, usize>,
}

pub(crate) async fn export<H: AppHost>(host: &H, _: NoParams) -> Reply<Bundle> {
    let owner = match signing::owner_did(host).await {
        Ok(o) => o,
        Err(e) => return Err(Response::internal_error(e.to_string())),
    };
    let now = clock::now_secs();
    if let Err(e) = ensure_intents(host).await {
        return Err(Response::internal_error(e));
    }
    let sections = match backup::collect_sections(host, &[(SECTION_INTENTS, INTENTS)]).await {
        Ok(s) => s,
        Err(e) => return Err(Response::internal_error(e)),
    };
    backup::export_signed_bundle(host, owner, SCHEMA_VERSION, sections, now).await
}

pub(crate) async fn import<H: AppHost>(host: &H, input: ImportInput) -> Reply<CatalogImportOutput> {
    let bundle = input.bundle;
    let now = clock::now_secs();
    let owner = match signing::owner_did(host).await {
        Ok(o) => o,
        Err(e) => return Err(Response::internal_error(e.to_string())),
    };
    if let Err(e) = backup::check_signed_bundle(&bundle, &owner, now) {
        return Err(Response::invalid_params(e.to_string()));
    }
    for (name, declared) in &bundle.manifest.sections {
        if declared.schema_version != SCHEMA_VERSION {
            return Err(Response::invalid_params(format!(
                "section '{name}' has schema version {}, this node requires {SCHEMA_VERSION}",
                declared.schema_version
            )));
        }
    }

    let mut prepared: Vec<(&'static str, Vec<Mutation>)> = Vec::new();
    let mut imported: Vec<ImportedRecord> = Vec::new();
    for (name, records) in &bundle.sections {
        let collection = match name.as_str() {
            SECTION_INTENTS => INTENTS,
            other => return Err(Response::invalid_params(format!("unknown section '{other}'"))),
        };
        let mut muts = Vec::new();
        for rec in records {
            let id = match rec.get("id").and_then(Value::as_str) {
                Some(i) => i.to_string(),
                None => return Err(Response::invalid_params("record missing id")),
            };
            let mut payload_val = match rec.get("payload") {
                Some(p) => p.clone(),
                None => return Err(Response::invalid_params("record missing payload")),
            };
            if name == SECTION_INTENTS {
                let next = verify_intent_record(&payload_val, &id, now, &owner)?;
                let prior = stored_payload(host, &id).await;
                stamp_image_fields(&mut payload_val, &next);
                imported.push(ImportedRecord { id: id.clone(), next, prior });
            }
            let payload_bytes = match serde_json::to_vec(&payload_val) {
                Ok(b) => b,
                Err(e) => return Err(Response::internal_error(e.to_string())),
            };
            muts.push(Mutation::Put(RecordWriteValue { id, payload: payload_bytes }));
        }
        prepared.push((collection, muts));
    }

    let mut counts = BTreeMap::new();
    for (collection, muts) in prepared {
        // Re-ensure the collection; indexes are added lazily on first
        // regular write, so an import needs none of its own.
        if let Err(e) = ensure_coll(host, collection, &[]).await {
            return Err(Response::internal_error(e));
        }
        counts.insert(collection.to_string(), muts.len());
        for chunk in muts.chunks(100) {
            if let Err(e) =
                AppDataLayer::batch_mutate(host, collection.to_string(), chunk.to_vec()).await
            {
                return Err(Response::internal_error(e.to_string()));
            }
        }
    }
    // The same owner update `intent.set` runs, so a restore that withdraws an
    // offering or drops an image stops `shop.image` from serving it. A hash
    // with no image row is skipped: the image is not on this node.
    for record in imported {
        if let Err(e) = image_ops::owners::update_after_import(
            host,
            &record.id,
            record.prior.as_ref(),
            &record.next,
        )
        .await
        {
            return Err(Response::internal_error(format!(
                "the bundle was imported and its image owners were not updated: {e}"
            )));
        }
    }
    Ok(CatalogImportOutput { imported: counts })
}

/// The signed payload of the row this import replaces, when one is stored.
async fn stored_payload<H: AppHost>(host: &H, id: &str) -> Option<IntentPayload> {
    let row = AppDataLayer::get(host, INTENTS.to_string(), id.to_string()).await.ok().flatten()?;
    let value: Value = serde_json::from_slice(&row.payload).ok()?;
    let envelope = value.get("envelope")?.as_str()?;
    let envelope = Envelope::from_json(envelope).ok()?;
    serde_json::from_value(envelope.payload).ok()
}

/// Rewrites the two derived fields from the verified record. The bundle's own
/// copies are never trusted, and an image the node does not hold is simply
/// not served.
fn stamp_image_fields(row: &mut Value, payload: &IntentPayload) {
    let Value::Object(map) = row else { return };
    map.insert("image_hashes".to_string(), Value::from(image_ops::owners::hashes(payload)));
    match payload.images.first() {
        Some(image) => {
            map.insert("thumb_hash".to_string(), Value::from(image.thumb_hash.clone()));
        }
        None => {
            map.remove("thumb_hash");
        }
    }
}

/// A bundle's intent row: the envelope verifies, it is an intent of this
/// build, it was signed by this node's owner, and its row's kind matches the
/// signed payload.
fn verify_intent_record(
    payload_val: &Value,
    id: &str,
    now: u64,
    owner: &str,
) -> Result<IntentPayload, Response> {
    let env_str = match payload_val.get("envelope").and_then(Value::as_str) {
        Some(s) => s,
        None => return Err(Response::invalid_params("intent record missing envelope")),
    };
    let verified = match verify_json(env_str, &VerifyOptions::new(now)) {
        Ok(v) => v,
        Err(e) => {
            return Err(Response::invalid_params(format!(
                "intent record '{id}' failed verification: {e}"
            )));
        }
    };
    if verified.record_type != RECORD_INTENT || verified.version != intent::INTENT_VERSION {
        return Err(Response::invalid_params("record is not an intent"));
    }
    let payload: intent::IntentPayload = match serde_json::from_value(verified.payload.clone()) {
        Ok(p) => p,
        Err(e) => {
            return Err(Response::invalid_params(format!(
                "intent record '{id}' has a payload this build cannot read: {e}"
            )));
        }
    };
    let expected_kind = serde_json::to_value(payload.kind).unwrap_or_default();
    if payload_val.get("kind") != Some(&expected_kind) {
        return Err(Response::invalid_params(format!(
            "intent record '{id}' holds a kind that differs from its payload"
        )));
    }
    // The serving check reads the row's status, so it must match the signed
    // record for the same reason the kind must.
    let expected_status = serde_json::to_value(payload.status).unwrap_or_default();
    if payload_val.get("status") != Some(&expected_status) {
        return Err(Response::invalid_params(format!(
            "intent record '{id}' holds a status that differs from its payload"
        )));
    }
    if verified.issuer != owner {
        return Err(Response::invalid_params(format!(
            "intent record '{id}' was signed by '{}', not this node's owner",
            verified.issuer
        )));
    }
    Ok(payload)
}
