//! Request building, proxy call fan-out, and remote response parsing.

use std::collections::BTreeSet;

use serde_json::{Value, json};
use syneroym_app_host::{
    AppProxy,
    types::proxy::{CallOptions, CallRequest, CallTarget, ProxyError},
};
use syneroym_roym_core::{
    browse::{BrowseOutput, BrowseQuery, SourceError},
    envelope::Response,
    exchange,
    method::exchange::MAX_FRIENDS,
    person, services,
};

/// A remote exchange source with its routing id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub address: String,
}

#[derive(Debug)]
pub enum SourceOutcome {
    Success { source: Source, output: BrowseOutput },
    Error { source: Source, error: SourceError },
}

pub fn build_requests(sources: &[Source], query: &BrowseQuery, hops: u8) -> Vec<CallRequest> {
    let mut bound_query = query.clone();
    bound_query.thumbnails = false;
    let budget_ms = exchange::find_budget_ms(hops);
    let params = json!({
        "method": "exchange.search",
        "params": { "query": bound_query, "hops": hops, "budget_ms": budget_ms },
    });
    sources.iter().map(|s| search_request(&s.address, &params, true, budget_ms)).collect()
}

/// One `exchange.search` call to the exchange at `address`.
pub(crate) fn search_request(
    address: &str,
    request: &Value,
    idempotent: bool,
    timeout_ms: u32,
) -> CallRequest {
    CallRequest {
        target: CallTarget::Service(address.to_string()),
        interface: services::EXCHANGE.interface.to_string(),
        method: "invoke".to_string(),
        params: json!([request.to_string()]).to_string(),
        options: Some(CallOptions {
            protocol: None,
            idempotent,
            timeout_ms: Some(timeout_ms),
            routing_key: None,
            idempotency_key: None,
        }),
    }
}

pub async fn execute_and_parse<P: AppProxy>(
    proxy: &P,
    sources: &[Source],
    requests: Vec<CallRequest>,
    reply_cap_bytes: usize,
) -> Vec<SourceOutcome> {
    if requests.is_empty() {
        return Vec::new();
    }
    let call_results = match proxy.call_all(requests).await {
        Ok(results) => results,
        Err(_) => {
            return sources
                .iter()
                .cloned()
                .map(|source| SourceOutcome::Error { source, error: SourceError::NotStarted })
                .collect();
        }
    };

    let mut outcomes = Vec::with_capacity(sources.len());
    let mut results_iter = call_results.into_iter();
    for source in sources.iter().cloned() {
        let outcome = match results_iter.next() {
            Some(res) => parse_single_response(source, res, reply_cap_bytes),
            None => SourceOutcome::Error {
                source,
                error: SourceError::Unreadable { reason: "no result from host".to_string() },
            },
        };
        outcomes.push(outcome);
    }
    outcomes
}

fn parse_single_response(
    source: Source,
    res: Result<String, ProxyError>,
    reply_cap_bytes: usize,
) -> SourceOutcome {
    let text = match res {
        Ok(t) => t,
        Err(e) => return SourceOutcome::Error { source, error: map_proxy_error(&e) },
    };

    if text.len() > reply_cap_bytes {
        return SourceOutcome::Error {
            source,
            error: SourceError::Unreadable { reason: "reply too large".to_string() },
        };
    }

    let resp: Response = match serde_json::from_str(&text) {
        Ok(r) => r,
        Err(e) => {
            return SourceOutcome::Error {
                source,
                error: SourceError::Unreadable { reason: e.to_string() },
            };
        }
    };

    let Some(result_val) = resp.result else {
        let code = resp.error.as_ref().map_or(-32603, |e| e.code);
        let message = resp.error.map_or_default(|e| e.message);
        return SourceOutcome::Error { source, error: SourceError::Refused { code, message } };
    };

    let output: BrowseOutput = match serde_json::from_value(result_val) {
        Ok(out) => out,
        Err(e) => {
            return SourceOutcome::Error {
                source,
                error: SourceError::Unreadable { reason: e.to_string() },
            };
        }
    };

    if breaks_friend_limits(&output, &source.address) {
        let reason = "the answer breaks the limits on friend results".to_string();
        return SourceOutcome::Error { source, error: SourceError::Unreadable { reason } };
    }

    SourceOutcome::Success { source, output }
}

/// Whether the friend parts or the names on a result are ones no exchange
/// sends. Nothing else reads such an answer.
fn breaks_friend_limits(output: &BrowseOutput, answering: &str) -> bool {
    if output.parts.len() > MAX_FRIENDS {
        return true;
    }
    let mut parts = BTreeSet::new();
    let bad_part = output.parts.iter().any(|part| {
        !person::is_did_key_address(&part.source)
            || part.source == answering
            || !parts.insert(part.source.as_str())
    });
    bad_part
        || output.results.iter().any(|result| {
            let mut names = BTreeSet::new();
            result.sources.len() > MAX_FRIENDS + 1
                || result.sources.iter().any(|name| {
                    !names.insert(name.as_str())
                        || (name != answering && !parts.contains(name.as_str()))
                })
        })
}

pub fn map_proxy_error(e: &ProxyError) -> SourceError {
    match e {
        ProxyError::ServiceNotFound(_) | ProxyError::DependencyNotBound(_) => SourceError::NotFound,
        ProxyError::TimedOut => SourceError::TimedOut,
        ProxyError::Callee(c) => {
            SourceError::Refused { code: i64::from(c.code), message: c.message.clone() }
        }
        other => SourceError::Refused { code: -32603, message: format!("{other:?}") },
    }
}
