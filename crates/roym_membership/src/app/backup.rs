//! `membership.export` and `.import`.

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
    method::{NoParams, Reply},
};

use super::{
    CREDENTIALS, DECISIONS, MEMBERS, READERS, REVOCATIONS, SCHEMA_VERSION, SETTINGS, ensure_coll,
    owner_did_or_node, status,
};

pub(crate) const SECTION_AUTHORITY_SETTINGS: &str = "authority_settings";
pub(crate) const SECTION_MEMBERS: &str = "members";
pub(crate) const SECTION_CREDENTIALS: &str = "credentials";
pub(crate) const SECTION_REVOCATIONS: &str = "revocations";
pub(crate) const SECTION_AUTHORITY_DECISIONS: &str = "authority_decisions";
pub(crate) const SECTION_READERS: &str = "readers";

const SECTIONS: [(&str, &str); 6] = [
    (SECTION_AUTHORITY_SETTINGS, SETTINGS),
    (SECTION_MEMBERS, MEMBERS),
    (SECTION_CREDENTIALS, CREDENTIALS),
    (SECTION_REVOCATIONS, REVOCATIONS),
    (SECTION_AUTHORITY_DECISIONS, DECISIONS),
    (SECTION_READERS, READERS),
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct MembershipImportOutput {
    pub imported: BTreeMap<String, usize>,
    pub rebuilt: u64,
}

fn collection_for(section: &str) -> Option<&'static str> {
    SECTIONS.iter().find(|(name, _)| *name == section).map(|(_, collection)| *collection)
}

pub(crate) async fn export<H: AppHost>(host: &H, _input: NoParams) -> Reply<Bundle> {
    let subject = owner_did_or_node(host).await;
    let now = clock::now_secs();
    for (_, collection) in SECTIONS {
        if let Err(e) = ensure_coll(host, collection, &[]).await {
            return Err(Response::internal_error(e));
        }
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
) -> Reply<MembershipImportOutput> {
    let bundle = input.bundle;
    let now = clock::now_secs();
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
            let payload_bytes = match serde_json::to_vec(&payload_val) {
                Ok(b) => b,
                Err(e) => return Err(Response::internal_error(e.to_string())),
            };
            muts.push(Mutation::Put(RecordWriteValue { id, payload: payload_bytes }));
        }
        prepared.push((collection, muts));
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
    let rebuilt = match status::rebuild_all(host).await {
        Ok(n) => n,
        Err(e) => return Err(Response::internal_error(e)),
    };
    Ok(MembershipImportOutput { imported: counts, rebuilt })
}
