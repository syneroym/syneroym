//! Client half: federated find across registered directory sources.

use federated_query::{FindError, Page, Source};
use serde::{Deserialize, Serialize};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    browse::BrowseQuery, directory::MAX_SEARCH_RESULTS, envelope::Response, method::Reply, paging,
};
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
    let (run_id, now) = begin_run(host).await?;

    if let Err(e) = super::ensure_coll(host, SOURCES, &[]).await {
        return Err(Response::internal_error(e));
    }

    let mut source_rows: Vec<SourceRow> = match paging::query_all(host, SOURCES, None).await {
        Ok(v) => v,
        Err(e) => return Err(Response::internal_error(e)),
    };
    source_rows.sort_by(|a, b| a.did.cmp(&b.did));

    let sources: Vec<Source> = source_rows.into_iter().map(|r| Source { address: r.did }).collect();
    let trusted = match trust::load_trusted_issuers(host).await {
        Ok(v) => v,
        Err(e) => return Err(Response::internal_error(e)),
    };
    let mut query = input.query;
    if query.page.cursor.is_some() {
        return Err(Response::invalid_params("a find across sources does not support a cursor")
            .with_data(serde_json::json!({ "code": "cursor-not-supported" })));
    }
    if let Some(size) = query.page.size {
        query.page.size = Some(size.min(MAX_SEARCH_RESULTS));
    }
    if let Err(error) = query.check() {
        return Err(error.response());
    }

    let gathered = match federated_query::find(host, None, &sources, &query, &trusted, now).await {
        Ok(g) => g,
        Err(FindError::CursorNotSupported) => {
            return Err(Response::invalid_params(
                "a find across sources does not support a cursor",
            )
            .with_data(serde_json::json!({ "code": "cursor-not-supported" })));
        }
        Err(e) => return Err(Response::invalid_params(e.to_string())),
    };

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
