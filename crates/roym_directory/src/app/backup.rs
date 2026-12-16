//! Server half: export and import. The bundle is signed: a directory's
//! own statements about its members are as much this installation's
//! signed word as anything else it produces.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use syneroym_app_host::{
    AppDataLayer, AppHost,
    types::data_layer::{Mutation, RecordWriteValue},
};
use syneroym_roym_core::{
    backup::{
        self, Bundle, ImportInput, SECTION_CREDENTIALS, SECTION_DECISIONS,
        SECTION_HELD_MEMBERSHIPS, SECTION_MEMBERS, SECTION_PUBLICATION_LOG, SECTION_PUBLICATIONS,
        SECTION_REVOCATIONS, SECTION_SOURCES, SECTION_SYNORG, SECTION_TRUSTED_AUTHORITIES,
    },
    clock,
    envelope::Response,
    intent,
    method::{NoParams, Reply},
};

use super::{
    CREDENTIALS, DECISIONS, HELD_MEMBERSHIPS, MEMBERS, PUBLICATION_LOG, PUBLICATIONS, REVOCATIONS,
    SCHEMA_VERSION, SETTINGS, SOURCES, TRUSTED_AUTHORITIES, ensure_coll, owner_did_or_node,
    publication_ops, search_ops, standing, thumbnail_ops,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct DirectoryImportOutput {
    pub imported: BTreeMap<String, usize>,
    pub reindexed: u64,
    pub standing: u64,
}

/// Each bundle section and the collection it is read from and restored
/// into. `standing` and `search_index` are derived, so neither is here:
/// `import` rebuilds both.
const SECTIONS: [(&str, &str); 10] = [
    (SECTION_SYNORG, SETTINGS),
    (SECTION_MEMBERS, MEMBERS),
    (SECTION_PUBLICATIONS, PUBLICATIONS),
    (SECTION_PUBLICATION_LOG, PUBLICATION_LOG),
    (SECTION_SOURCES, SOURCES),
    (SECTION_CREDENTIALS, CREDENTIALS),
    (SECTION_REVOCATIONS, REVOCATIONS),
    (SECTION_DECISIONS, DECISIONS),
    (SECTION_HELD_MEMBERSHIPS, HELD_MEMBERSHIPS),
    (SECTION_TRUSTED_AUTHORITIES, TRUSTED_AUTHORITIES),
];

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

fn collection_for(section: &str) -> Option<&'static str> {
    SECTIONS.iter().find(|(name, _)| *name == section).map(|(_, collection)| *collection)
}

pub(crate) async fn import<H: AppHost>(
    host: &H,
    input: ImportInput,
) -> Reply<DirectoryImportOutput> {
    let bundle = input.bundle;
    let now = clock::now_secs();
    let owner = owner_did_or_node(host).await;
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
                if let Some(payload) = &verdict.payload {
                    publication_ops::refuse_want(payload)?;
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
    // `standing`, `search_index`, and `thumbnails` are derived or not backed up.
    if let Err(e) = thumbnail_ops::clear_all(host).await {
        return Err(Response::internal_error(e));
    }
    let standing_rebuilt = match standing::rebuild_all(host).await {
        Ok(n) => n,
        Err(e) => return Err(Response::internal_error(e)),
    };
    let rebuilt = match search_ops::rebuild_search_index(host).await {
        Ok(n) => n,
        Err(e) => return Err(Response::internal_error(e)),
    };
    Ok(DirectoryImportOutput { imported: counts, reindexed: rebuilt, standing: standing_rebuilt })
}
