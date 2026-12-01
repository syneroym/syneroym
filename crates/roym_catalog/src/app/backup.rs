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
    intent,
    method::{NoParams, Reply},
    record::{RECORD_INTENT, VerifyOptions, verify_json},
    signing,
};

use super::{INTENTS, SCHEMA_VERSION, ensure_coll, ensure_intents};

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
            let payload_val = match rec.get("payload") {
                Some(p) => p.clone(),
                None => return Err(Response::invalid_params("record missing payload")),
            };
            if name == SECTION_INTENTS {
                verify_intent_record(&payload_val, &id, now, &owner)?;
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
    Ok(CatalogImportOutput { imported: counts })
}

/// A bundle's intent row: the envelope verifies, it is an intent of this
/// build, it was signed by this node's owner, and its row's kind matches the
/// signed payload.
fn verify_intent_record(
    payload_val: &Value,
    id: &str,
    now: u64,
    owner: &str,
) -> Result<(), Response> {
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
    let expected_kind = match payload.kind {
        intent::IntentKind::Offer => "offer",
        intent::IntentKind::Want => "want",
    };
    if payload_val.get("kind").and_then(Value::as_str) != Some(expected_kind) {
        return Err(Response::invalid_params(format!(
            "intent record '{id}' holds a kind that differs from its payload"
        )));
    }
    if verified.issuer != owner {
        return Err(Response::invalid_params(format!(
            "intent record '{id}' was signed by '{}', not this node's owner",
            verified.issuer
        )));
    }
    Ok(())
}
