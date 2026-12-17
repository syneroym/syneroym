//! Request building, proxy call fan-out, and remote response parsing.

use serde_json::json;
use syneroym_app_host::{
    AppProxy,
    types::proxy::{CallOptions, CallRequest, CallTarget, ProxyError},
};
use syneroym_roym_core::{
    browse::{BROWSE_CALL_CAP_BYTES, BrowseOutput, BrowseQuery},
    envelope::Response,
    exchange::{FIND_SOURCE_TIMEOUT_MS, SourceError},
    services,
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

pub fn build_requests(sources: &[Source], query: &BrowseQuery) -> Vec<CallRequest> {
    let mut bound_query = query.clone();
    bound_query.thumbnails = false;
    let params_str =
        json!({ "method": "exchange.search", "params": { "query": bound_query } }).to_string();
    let body = json!([params_str]).to_string();
    sources
        .iter()
        .map(|s| CallRequest {
            target: CallTarget::Service(s.address.clone()),
            interface: services::EXCHANGE.interface.to_string(),
            method: "invoke".to_string(),
            params: body.clone(),
            options: Some(CallOptions {
                protocol: None,
                idempotent: true,
                timeout_ms: Some(FIND_SOURCE_TIMEOUT_MS),
                routing_key: None,
                idempotency_key: None,
            }),
        })
        .collect()
}

pub async fn execute_and_parse<P: AppProxy>(
    proxy: &P,
    sources: &[Source],
    requests: Vec<CallRequest>,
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
            Some(res) => parse_single_response(source, res),
            None => SourceOutcome::Error {
                source,
                error: SourceError::Unreadable { reason: "no result from host".to_string() },
            },
        };
        outcomes.push(outcome);
    }
    outcomes
}

fn parse_single_response(source: Source, res: Result<String, ProxyError>) -> SourceOutcome {
    let text = match res {
        Ok(t) => t,
        Err(e) => return SourceOutcome::Error { source, error: map_proxy_error(&e) },
    };

    if text.len() > BROWSE_CALL_CAP_BYTES {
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

    SourceOutcome::Success { source, output }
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
