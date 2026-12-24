//! Client half: federated find across registered exchange sources.

use federated_query::{FindError, Page, Source};
use serde::{Deserialize, Serialize};
use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{browse::BrowseQuery, envelope::Response, method::Reply, paging, signing};
use syneroym_roym_federated_query as federated_query;

use super::{
    SOURCES,
    client_runs::{begin_run, persist_find_results},
    client_sources::SourceRow,
    trust,
};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FindInput {
    #[serde(default)]
    pub query: BrowseQuery,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct FindOutput {
    pub run_id: String,
    #[serde(flatten)]
    pub page: Page,
}

pub(crate) async fn find<H: AppHost>(host: &H, input: FindInput) -> Reply<FindOutput> {
    run_find(host, input.query).await
}

/// Runs one federated find for an already-built query. Shared by
/// `exchange.find` and `exchange.find-for-want`.
pub(crate) async fn run_find<H: AppHost>(host: &H, query: BrowseQuery) -> Reply<FindOutput> {
    run_find_with(host, query, None, false).await
}

/// As [`run_find`], with an explicit source list and an optional skip of
/// this node's own issuer for the first matches of a want.
pub(crate) async fn run_find_with<H: AppHost>(
    host: &H,
    query: BrowseQuery,
    source_override: Option<Vec<String>>,
    exclude_owner_issuer: bool,
) -> Reply<FindOutput> {
    let (run_id, now) = begin_run(host).await?;

    let source_rows: Vec<String> = match source_override {
        Some(sources) => {
            let mut sources = sources;
            sources.sort();
            sources.dedup();
            sources
        }
        None => {
            if let Err(e) = super::ensure_coll(host, SOURCES, &[]).await {
                return Err(Response::internal_error(e));
            }
            let mut rows: Vec<SourceRow> = match paging::query_all(host, SOURCES, None).await {
                Ok(v) => v,
                Err(e) => return Err(Response::internal_error(e)),
            };
            rows.sort_by(|a, b| a.did.cmp(&b.did));
            rows.into_iter().map(|row| row.did).collect()
        }
    };

    let sources: Vec<Source> = source_rows.into_iter().map(|address| Source { address }).collect();
    let trusted = match trust::load_trusted_issuers(host).await {
        Ok(v) => v,
        Err(e) => return Err(Response::internal_error(e)),
    };
    if let Err(error) = query.check() {
        return Err(error.response());
    }

    let mut gathered =
        match federated_query::find(host, None, &sources, &query, &trusted, now).await {
            Ok(g) => g,
            Err(FindError::CursorNotSupported) => {
                return Err(Response::invalid_params(
                    "a find across sources does not support a cursor",
                )
                .with_data(json!({ "code": "cursor-not-supported" })));
            }
            Err(e) => return Err(Response::internal_error(e.to_string())),
        };
    if exclude_owner_issuer {
        let owner =
            signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
        gathered.page.hits.retain(|hit| hit.issuer != owner);
    }

    persist_find_results(
        host,
        &run_id,
        now,
        &gathered.page.outcomes,
        &gathered.evidence,
        &gathered.page_envelopes,
    )
    .await;

    Ok(FindOutput { run_id, page: gathered.page })
}
