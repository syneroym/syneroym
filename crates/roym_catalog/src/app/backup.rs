use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use syneroym_app_host::{
    AppDataLayer, AppHost,
    types::data_layer::{Mutation, RecordWriteValue},
};
use syneroym_roym_core::{
    backup::{self, Bundle, ImportInput, SECTION_INTENTS, SECTION_STOREFRONTS},
    browse::BrowseColumns,
    clock,
    envelope::Response,
    intent::{self, IntentPayload},
    link::STOREFRONT_ID,
    method::{NoParams, Reply},
    record::{Envelope, RECORD_INTENT, VerifyOptions, verify_json},
    signing,
    storefront::{self, StorefrontPayload},
};

use super::{
    INTENT_BROWSE, INTENTS, SCHEMA_VERSION, STOREFRONTS, browse_ops::BrowseRow, ensure_coll,
    ensure_intents, ensure_storefronts, image_ops,
};

/// One intent row the import will write, with the row it replaces.
struct ImportedRecord {
    id: String,
    next: IntentPayload,
    prior: Option<IntentPayload>,
}

/// The storefront's own restore step: the record it carries and the one it
/// replaces.
struct ImportedStorefront {
    next: StorefrontPayload,
    prior: Option<StorefrontPayload>,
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
    if let Err(e) = ensure_storefronts(host).await {
        return Err(Response::internal_error(e));
    }
    let sections = match backup::collect_sections(
        host,
        &[(SECTION_INTENTS, INTENTS), (SECTION_STOREFRONTS, STOREFRONTS)],
    )
    .await
    {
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

    let PreparedBundle { prepared, imported, imported_storefronts } =
        prepare_sections(host, &bundle, now, &owner).await?;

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
    for storefront in imported_storefronts {
        if let Err(e) = image_ops::owners::update_after_storefront_import(
            host,
            storefront.prior.as_ref(),
            &storefront.next,
        )
        .await
        {
            return Err(Response::internal_error(format!(
                "the bundle was imported and its storefront image owners were not updated: {e}"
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

/// Rewrites the browse columns from the verified record, so a hand-edited
/// bundle can never point a filter at the wrong offering.
fn stamp_browse_fields(row: &mut Value, payload: &IntentPayload) {
    let Value::Object(map) = row else { return };
    let columns = serde_json::to_value(BrowseColumns::from_payload(payload)).unwrap_or(Value::Null);
    if let Value::Object(columns) = columns {
        for (key, value) in columns {
            map.insert(key, value);
        }
    }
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
) -> Result<(IntentPayload, String, u64), Response> {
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
    Ok((payload, verified.record_id, verified.issued_at_secs))
}

/// The signed payload of the storefront this import replaces, when one is
/// stored.
async fn stored_storefront_payload<H: AppHost>(host: &H) -> Option<StorefrontPayload> {
    let row = AppDataLayer::get(host, STOREFRONTS.to_string(), STOREFRONT_ID.to_string())
        .await
        .ok()
        .flatten()?;
    let value: Value = serde_json::from_slice(&row.payload).ok()?;
    let envelope = Envelope::from_json(value.get("envelope")?.as_str()?).ok()?;
    serde_json::from_value(envelope.payload).ok()
}

/// Rewrites the one derived field from the verified record. A storefront has
/// no kind or status, so the bundle's copy of `image_hashes` is never trusted.
fn stamp_storefront_fields(row: &mut Value, payload: &StorefrontPayload) {
    let Value::Object(map) = row else { return };
    map.insert(
        "image_hashes".to_string(),
        Value::from(image_ops::owners::storefront_hashes(payload)),
    );
}

/// A bundle's storefront row: the envelope verifies, it is a storefront of
/// this build, and it was signed by this node's owner.
fn verify_storefront_record(
    payload_val: &Value,
    now: u64,
    owner: &str,
) -> Result<StorefrontPayload, Response> {
    let env_str = match payload_val.get("envelope").and_then(Value::as_str) {
        Some(s) => s,
        None => return Err(Response::invalid_params("storefront record missing envelope")),
    };
    let verdict = storefront::verify_envelope(env_str, now);
    if !verdict.verified {
        return Err(Response::invalid_params(format!(
            "the storefront record failed verification: {}",
            verdict.reason.unwrap_or_default()
        )));
    }
    if verdict.issuer.as_deref() != Some(owner) {
        return Err(Response::invalid_params(
            "the storefront record was not signed by this node's owner",
        ));
    }
    match verdict.payload {
        Some(payload) => Ok(payload),
        None => Err(Response::invalid_params("the storefront record carried no payload")),
    }
}

/// One bundle's sections, checked and ready to write.
struct PreparedBundle {
    prepared: Vec<(&'static str, Vec<Mutation>)>,
    imported: Vec<ImportedRecord>,
    imported_storefronts: Vec<ImportedStorefront>,
}

/// Checks every section of a bundle and builds the mutations that write it.
/// Nothing is written until the whole bundle has passed.
async fn prepare_sections<H: AppHost>(
    host: &H,
    bundle: &Bundle,
    now: u64,
    owner: &str,
) -> Result<PreparedBundle, Response> {
    let mut prepared: Vec<(&'static str, Vec<Mutation>)> = Vec::new();
    let mut imported: Vec<ImportedRecord> = Vec::new();
    let mut imported_storefronts: Vec<ImportedStorefront> = Vec::new();
    let mut browse_muts = Vec::new();
    for (name, records) in &bundle.sections {
        let collection = match name.as_str() {
            SECTION_INTENTS => INTENTS,
            SECTION_STOREFRONTS => STOREFRONTS,
            other => return Err(Response::invalid_params(format!("unknown section '{other}'"))),
        };
        if name == SECTION_STOREFRONTS && records.len() > 1 {
            return Err(Response::invalid_params("a bundle carries at most one storefront"));
        }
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
                let (next, record_id, issued_at) =
                    verify_intent_record(&payload_val, &id, now, owner)?;
                let prior = stored_payload(host, &id).await;
                stamp_image_fields(&mut payload_val, &next);
                stamp_browse_fields(&mut payload_val, &next);
                // The browse row is derived, so a bundle never carries one:
                // it is rebuilt from the verified payload here, the same way
                // `intent.set` writes it.
                let browse_row = BrowseRow::from_payload(&next, &record_id, issued_at);
                let browse_bytes = match serde_json::to_vec(&browse_row) {
                    Ok(b) => b,
                    Err(e) => return Err(Response::internal_error(e.to_string())),
                };
                browse_muts.push(Mutation::Put(RecordWriteValue {
                    id: id.clone(),
                    payload: browse_bytes,
                }));
                imported.push(ImportedRecord { id: id.clone(), next, prior });
            } else {
                if id != STOREFRONT_ID {
                    return Err(Response::invalid_params("a storefront's record id is 'main'"));
                }
                let next = verify_storefront_record(&payload_val, now, owner)?;
                let prior = stored_storefront_payload(host).await;
                stamp_storefront_fields(&mut payload_val, &next);
                imported_storefronts.push(ImportedStorefront { next, prior });
            }
            let payload_bytes = match serde_json::to_vec(&payload_val) {
                Ok(b) => b,
                Err(e) => return Err(Response::internal_error(e.to_string())),
            };
            muts.push(Mutation::Put(RecordWriteValue { id, payload: payload_bytes }));
        }
        prepared.push((collection, muts));
    }
    if !browse_muts.is_empty() {
        prepared.push((INTENT_BROWSE, browse_muts));
    }

    Ok(PreparedBundle { prepared, imported, imported_storefronts })
}
