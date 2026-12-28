//! Server half: export and import. The bundle is signed: an exchange's
//! own statements about its listings are as much this installation's
//! signed word as anything else it produces.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use syneroym_app_host::{
    AppDataLayer, AppHost,
    types::data_layer::{Mutation, RecordWriteValue},
};
use syneroym_roym_core::{
    backup::{self, Bundle, ImportInput},
    clock,
    envelope::Response,
    intent,
    method::{NoParams, Reply},
};

use super::{
    AUTHORITY_STATE, DECISIONS, HELD_MEMBERSHIPS, PUBLICATION_LOG, PUBLICATIONS, PUBLISHED_TO,
    SCHEMA_VERSION, SETTINGS, SOURCES, TRUSTED_AUTHORITIES, WITHDRAWALS, drive, ensure_coll,
    evidence::rows, owner_did_or_node, published_to, search_ops, status_cache, synorg,
    thumbnail_ops,
};

pub(crate) const SECTION_EXCHANGE_SETTINGS: &str = "exchange_settings";
pub(crate) const SECTION_PUBLICATIONS: &str = "publications";
pub(crate) const SECTION_PUBLICATION_LOG: &str = "publication_log";
pub(crate) const SECTION_SOURCES: &str = "sources";
pub(crate) const SECTION_HELD_MEMBERSHIPS: &str = "held_memberships";
pub(crate) const SECTION_TRUSTED_AUTHORITIES: &str = "trusted_authorities";
pub(crate) const SECTION_HIDE_DECISIONS: &str = "hide_decisions";
pub(crate) const SECTION_PUBLISHED_TO: &str = "published_to";
pub(crate) const SECTION_WITHDRAWALS: &str = "withdrawals";
pub(crate) const SECTION_PUBLISHERS: &str = "publishers";
pub(crate) const SECTION_REMOVED_SIGNERS: &str = "removed_signers";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct ExchangeImportOutput {
    pub imported: BTreeMap<String, usize>,
    pub reindexed: u64,
}

/// Each bundle section and the collection it is read from and restored
/// into. `search_index`, `status_cache`, `authority_state`, `node_state`,
/// `thumbnails`, `search_runs` and `runs` are derived or transient, so none
/// is here. The evidence records are exported apart, in parts.
const SECTIONS: [(&str, &str); 11] = [
    (SECTION_EXCHANGE_SETTINGS, SETTINGS),
    (SECTION_PUBLICATIONS, PUBLICATIONS),
    (SECTION_PUBLICATION_LOG, PUBLICATION_LOG),
    (SECTION_SOURCES, SOURCES),
    (SECTION_HELD_MEMBERSHIPS, HELD_MEMBERSHIPS),
    (SECTION_TRUSTED_AUTHORITIES, TRUSTED_AUTHORITIES),
    (SECTION_HIDE_DECISIONS, DECISIONS),
    (SECTION_PUBLISHED_TO, PUBLISHED_TO),
    (SECTION_WITHDRAWALS, WITHDRAWALS),
    (SECTION_PUBLISHERS, rows::PUBLISHERS),
    (SECTION_REMOVED_SIGNERS, rows::REMOVED_SIGNERS),
];

fn collection_for(section: &str) -> Option<&'static str> {
    SECTIONS.iter().find(|(name, _)| *name == section).map(|(_, collection)| *collection)
}

pub(crate) async fn export<H: AppHost>(host: &H, _input: NoParams) -> Reply<Bundle> {
    let subject = owner_did_or_node(host).await;
    let now = clock::now_secs();
    // First, so that the evidence collections get their indexes.
    if let Err(e) = rows::ensure(host).await {
        return Err(Response::internal_error(e));
    }
    for (_, collection) in SECTIONS {
        if let Err(e) = ensure_coll(host, collection, &[]).await {
            return Err(Response::internal_error(e));
        }
    }
    if let Err(e) = published_to::ensure_collection(host).await {
        return Err(Response::internal_error(e));
    }
    let sections = match backup::collect_sections(host, &SECTIONS).await {
        Ok(s) => s,
        Err(e) => return Err(Response::internal_error(e)),
    };
    backup::export_signed_bundle(host, subject, SCHEMA_VERSION, sections, now).await
}

pub(crate) async fn import<H: AppHost>(
    host: &H,
    input: ImportInput,
) -> Reply<ExchangeImportOutput> {
    let bundle = input.bundle;
    let now = clock::now_secs();
    let deadline = clock::now_ms() as u64 + status_cache::DRIVE_WORK_MS;
    let owner = owner_did_or_node(host).await;
    if let Err(e) = backup::check_signed_bundle(&bundle, &owner, now) {
        return Err(Response::invalid_params(e.to_string()));
    }
    for name in bundle.sections.keys() {
        if collection_for(name).is_none() {
            return Err(Response::invalid_params(format!("unknown section '{name}'")));
        }
    }
    for (name, declared) in &bundle.manifest.sections {
        if declared.schema_version != SCHEMA_VERSION {
            return Err(Response::invalid_params(format!(
                "section '{name}' has schema version {}, this node requires {SCHEMA_VERSION}",
                declared.schema_version
            )));
        }
    }

    let prepared = prepare_sections(&bundle, now)?;

    if let Err(e) = rows::ensure(host).await {
        return Err(Response::internal_error(e));
    }
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for (collection, muts) in prepared {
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
    if let Err(e) = thumbnail_ops::clear_all(host).await {
        return Err(Response::internal_error(e));
    }
    let settings = match synorg::load_settings(host).await {
        Ok(s) => s,
        Err(e) => return Err(Response::internal_error(e)),
    };
    let rebuilt = match search_ops::rebuild_search_index(host, settings.as_ref()).await {
        Ok(n) => n,
        Err(e) => return Err(Response::internal_error(e)),
    };
    if let Some(settings) = &settings {
        for authority in &settings.policy.authorities {
            if let Err(e) = AppDataLayer::delete(
                host,
                AUTHORITY_STATE.to_string(),
                authority.issuer_did.clone(),
            )
            .await
            {
                return Err(Response::internal_error(e.to_string()));
            }
        }
        if let Err(e) = drive::drive_until(host, deadline).await {
            return Err(Response { result: None, error: e.error });
        }
    }
    Ok(ExchangeImportOutput { imported: counts, reindexed: rebuilt })
}

fn prepare_sections(
    bundle: &Bundle,
    now: u64,
) -> Result<Vec<(&'static str, Vec<Mutation>)>, Response> {
    let mut prepared: Vec<(&'static str, Vec<Mutation>)> = Vec::new();
    for (name, records) in &bundle.sections {
        let Some(collection) = collection_for(name) else {
            return Err(Response::invalid_params(format!("unknown section '{name}'")));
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
            if name == SECTION_PUBLICATIONS
                && let Some(env_str) = payload_val.get("envelope").and_then(Value::as_str)
            {
                let verdict = intent::verify_envelope(env_str, now);
                if !verdict.verified {
                    return Err(Response::invalid_params(format!(
                        "publication record '{id}' failed verification: {}",
                        verdict.reason.unwrap_or_default()
                    )));
                }
            }
            let payload_bytes = match serde_json::to_vec(&payload_val) {
                Ok(b) => b,
                Err(e) => return Err(Response::internal_error(e.to_string())),
            };
            muts.push(Mutation::Put(RecordWriteValue { id, payload: payload_bytes }));
        }
        prepared.push((collection, muts));
    }
    Ok(prepared)
}
