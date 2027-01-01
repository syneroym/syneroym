//! Request building, proxy call fan-out, and remote response parsing.

use std::collections::BTreeSet;

use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use syneroym_app_host::{
    AppProxy,
    types::proxy::{CallOptions, CallRequest, CallTarget, ProxyError},
};
use syneroym_roym_core::{
    browse::{BrowseOutput, BrowseQuery, SourceError},
    envelope::Response,
    exchange,
    method::exchange::{
        MAX_FRIENDS,
        reputation::{EvidenceOutput, MAX_EVIDENCE_PAGE},
    },
    person, services,
};

/// A remote exchange source with its routing id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub address: String,
}

#[derive(Debug)]
pub enum SourceOutcome<A = BrowseOutput> {
    Success { source: Source, output: A },
    Error { source: Source, error: SourceError },
}

/// What a read that another exchange is asked for may answer.
pub trait FriendReply: DeserializeOwned {
    /// Whether the answer holds what no exchange sends, so that nothing else
    /// reads it.
    fn breaks_limits(&self, answering: &str) -> bool;

    /// Whether it holds more than the part of a friend may.
    fn fills_more_than_a_part(&self) -> bool;
}

impl FriendReply for BrowseOutput {
    fn breaks_limits(&self, answering: &str) -> bool {
        breaks_friend_limits(self, answering)
    }

    fn fills_more_than_a_part(&self) -> bool {
        self.results.len() > exchange::MAX_PART_RESULTS as usize
    }
}

impl FriendReply for EvidenceOutput {
    fn breaks_limits(&self, _answering: &str) -> bool {
        !self.parts.is_empty()
    }

    fn fills_more_than_a_part(&self) -> bool {
        let most = MAX_EVIDENCE_PAGE as usize;
        self.records.len() > most || self.opinions.len() > most
    }
}

pub fn build_requests(sources: &[Source], query: &BrowseQuery, hops: u8) -> Vec<CallRequest> {
    let mut bound_query = query.clone();
    bound_query.thumbnails = false;
    let budget_ms = exchange::find_budget_ms(hops);
    let params = json!({
        "method": "exchange.search",
        "params": { "query": bound_query, "hops": hops, "budget_ms": budget_ms },
    });
    sources.iter().map(|s| exchange_request(&s.address, &params, true, budget_ms)).collect()
}

/// One call to the exchange at `address`.
pub(crate) fn exchange_request(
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

/// Sends the requests in one batch and reads each answer. Only the last step,
/// reading the result by its type, is made for each type.
pub async fn execute_and_parse<P: AppProxy, A: FriendReply>(
    proxy: &P,
    sources: &[Source],
    requests: Vec<CallRequest>,
    reply_cap_bytes: usize,
) -> Vec<SourceOutcome<A>> {
    if requests.is_empty() {
        return Vec::new();
    }
    execute(proxy, sources, requests, reply_cap_bytes)
        .await
        .into_iter()
        .map(|(source, result)| read(source, result))
        .collect()
}

/// The result of each call, still as plain JSON.
async fn execute<P: AppProxy>(
    proxy: &P,
    sources: &[Source],
    requests: Vec<CallRequest>,
    reply_cap_bytes: usize,
) -> Vec<(Source, Result<Value, SourceError>)> {
    let call_results = match proxy.call_all(requests).await {
        Ok(results) => results,
        Err(_) => {
            return sources
                .iter()
                .cloned()
                .map(|source| (source, Err(SourceError::NotStarted)))
                .collect();
        }
    };

    let mut outcomes = Vec::with_capacity(sources.len());
    let mut results_iter = call_results.into_iter();
    for source in sources.iter().cloned() {
        let result = match results_iter.next() {
            Some(res) => parse_frame(res, reply_cap_bytes),
            None => Err(SourceError::Unreadable { reason: "no result from host".to_string() }),
        };
        outcomes.push((source, result));
    }
    outcomes
}

fn parse_frame(
    res: Result<String, ProxyError>,
    reply_cap_bytes: usize,
) -> Result<Value, SourceError> {
    let text = res.map_err(|e| map_proxy_error(&e))?;
    if text.len() > reply_cap_bytes {
        return Err(SourceError::Unreadable { reason: "reply too large".to_string() });
    }
    let resp: Response = serde_json::from_str(&text)
        .map_err(|e| SourceError::Unreadable { reason: e.to_string() })?;
    let Some(result) = resp.result else {
        let code = resp.error.as_ref().map_or(-32603, |e| e.code);
        let message = resp.error.map_or_default(|e| e.message);
        return Err(SourceError::Refused { code, message });
    };
    Ok(result)
}

fn read<A: FriendReply>(source: Source, result: Result<Value, SourceError>) -> SourceOutcome<A> {
    let output = result.and_then(|value| {
        serde_json::from_value::<A>(value)
            .map_err(|e| SourceError::Unreadable { reason: e.to_string() })
    });
    match output {
        Ok(output) if output.breaks_limits(&source.address) => {
            let reason = "the answer breaks the limits on friend results".to_string();
            SourceOutcome::Error { source, error: SourceError::Unreadable { reason } }
        }
        Ok(output) => SourceOutcome::Success { source, output },
        Err(error) => SourceOutcome::Error { source, error },
    }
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
