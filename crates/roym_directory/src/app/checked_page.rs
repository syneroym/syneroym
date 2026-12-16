//! The page check both local browse methods share: the answer cap, the
//! result-count cap, and one check per result on this node.

use serde_json::json;
use syneroym_roym_core::{
    browse::{BROWSE_CALL_CAP_BYTES, BrowseOutput, BrowseQuery, BrowseResult, ResultCheck},
    envelope::Response,
    method::{Reply, directory::BrowseSourceOutput},
    taxonomy::Taxonomy,
};

use super::{client_sources::remote_reply, remote_call};

/// Caps the raw answer, refuses more results than the page asked for, and
/// builds one check per result. `code` and `cap_message` are the caller's own
/// refusal words: a source and a shop name themselves in different ways.
/// `per_result` is the caller's own rule: the directory source adds
/// membership, a shop browse adds none.
pub(crate) fn checked_page<F>(
    raw: &str,
    query: &BrowseQuery,
    taxonomy: &Taxonomy,
    code: &'static str,
    cap_message: &'static str,
    mut per_result: F,
) -> Reply<BrowseSourceOutput>
where
    F: FnMut(&BrowseQuery, &Taxonomy, &BrowseOutput, &BrowseResult) -> ResultCheck,
{
    remote_call::check_answer_cap(raw, BROWSE_CALL_CAP_BYTES, code, cap_message)?;
    let answer = remote_reply::<BrowseOutput>(raw)?;
    let limit = query.page_size() as usize;
    if answer.results.len() > limit {
        return Err(Response::invalid_params("the source answered more results than asked")
            .with_data(json!({
                "code": code,
                "reason": "results",
                "count": answer.results.len(),
                "limit": limit,
            })));
    }
    let checks =
        answer.results.iter().map(|result| per_result(query, taxonomy, &answer, result)).collect();
    Ok(BrowseSourceOutput { answer, checks })
}
