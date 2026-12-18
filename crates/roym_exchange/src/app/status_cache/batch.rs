//! Batched calls to membership authorities, answer parsing and code words.

use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use syneroym_app_host::{
    AppHost,
    types::proxy::{CallOptions, CallRequest, CallTarget, ProxyError},
};
use syneroym_roym_core::{
    envelope::Response,
    exchange::{DEFAULT_SOURCE_TIMEOUT_MS, MAX_FEED_ANSWER_BYTES},
    services,
};

use crate::app::remote_call;

/// Why one slot of a batch call has no answer.
#[derive(Debug)]
pub(in crate::app) enum CallFailure {
    /// One call, or one answer in a batch, failed.
    Answer(ProxyError),
    /// Whole-batch `call_all` refused: busy, or the guest has no wait time
    /// left.
    BatchBusy,
    /// Whole-batch `call_all` refused: too many calls.
    BatchTooMany,
}

#[derive(Debug)]
pub(in crate::app) enum AnswerError {
    TooLarge,
    NotAReader,
    NoAuthority,
    BadAnswer,
}

/// The code word stored in `authority_state.last_error` for an answer fault.
pub(in crate::app) fn answer_error_code(error: &AnswerError) -> &'static str {
    match error {
        AnswerError::TooLarge => "answer-too-large",
        AnswerError::NotAReader => "not-a-reader",
        AnswerError::NoAuthority => "no-authority",
        AnswerError::BadAnswer => "bad-answer",
    }
}

fn whole_batch_failure(error: ProxyError) -> CallFailure {
    match &error {
        ProxyError::UnsupportedTarget(message) if message.starts_with("call-all takes at most") => {
            CallFailure::BatchTooMany
        }
        _ => CallFailure::BatchBusy,
    }
}

/// Runs the calls as one batch: none, one plain `call`, or one `call_all`.
/// A whole-batch failure fills every slot with `BatchBusy` or `BatchTooMany`,
/// so each caller handles one result per call.
pub(in crate::app) async fn call_many<H: AppHost>(
    host: &H,
    mut calls: Vec<CallRequest>,
) -> Vec<Result<String, CallFailure>> {
    let count = calls.len();
    if count == 0 {
        return Vec::new();
    }
    if count == 1 {
        let call = calls.swap_remove(0);
        let result = host
            .call(call.target, call.interface, call.method, call.params, call.options)
            .await
            .map_err(CallFailure::Answer);
        return vec![result];
    }
    match host.call_all(calls).await {
        Ok(results) => results.into_iter().map(|r| r.map_err(CallFailure::Answer)).collect(),
        Err(error) => {
            let failure = whole_batch_failure(error);
            (0..count).map(|_| Err(clone_failure(&failure))).collect()
        }
    }
}

fn clone_failure(failure: &CallFailure) -> CallFailure {
    match failure {
        CallFailure::Answer(error) => CallFailure::Answer(error.clone()),
        CallFailure::BatchBusy => CallFailure::BatchBusy,
        CallFailure::BatchTooMany => CallFailure::BatchTooMany,
    }
}

/// One `membership.<verb>` request in the shape every authority call uses.
///
/// It makes one try. The substrate retries an idempotent call, and three
/// tries at a node that is down take longer than a guest may run. The next
/// wake or the next publish is the retry.
pub(in crate::app) fn membership_call(
    target: CallTarget,
    method: &str,
    params: Value,
) -> CallRequest {
    let frame = json!({ "method": method, "params": params }).to_string();
    CallRequest {
        target,
        interface: services::MEMBERSHIP.interface.to_string(),
        method: "invoke".to_string(),
        params: json!([frame]).to_string(),
        options: Some(CallOptions {
            protocol: None,
            idempotent: false,
            timeout_ms: Some(DEFAULT_SOURCE_TIMEOUT_MS),
            routing_key: None,
            idempotency_key: None,
        }),
    }
}

/// Parses one raw membership answer, capped before the JSON is read.
pub(in crate::app) fn parse_membership_answer<O: DeserializeOwned>(
    raw: &str,
    cap: usize,
) -> Result<O, AnswerError> {
    if raw.len() > cap {
        return Err(AnswerError::TooLarge);
    }
    let resp: Response = serde_json::from_str(raw).map_err(|_| AnswerError::BadAnswer)?;
    if let Some(error) = resp.error {
        if error.code == -32013 {
            return Err(AnswerError::NotAReader);
        }
        let no_authority =
            error.data.as_ref().and_then(|data| data.get("code")).and_then(Value::as_str)
                == Some("no-authority");
        if error.code == -32602 && no_authority {
            return Err(AnswerError::NoAuthority);
        }
        return Err(AnswerError::BadAnswer);
    }
    let value = resp.result.unwrap_or(Value::Null);
    serde_json::from_value(value).map_err(|_| AnswerError::BadAnswer)
}

/// Checks that a membership answer names the pinned issuer. `None` (an
/// optional issuer field that was absent) counts as a mismatch.
pub(in crate::app) fn check_issuer(
    answer_issuer: Option<&str>,
    pinned_issuer: &str,
) -> Result<(), &'static str> {
    match answer_issuer {
        Some(issuer) if issuer == pinned_issuer => Ok(()),
        _ => Err("issuer-mismatch"),
    }
}

/// Maps one failed slot to the code word `authority_state.last_error` holds.
pub(in crate::app) fn call_failure_code(failure: &CallFailure) -> String {
    match failure {
        CallFailure::Answer(error) => remote_call::unreachable_reason(error),
        CallFailure::BatchBusy | CallFailure::BatchTooMany => "bad-answer".to_string(),
    }
}

/// One plain membership call, used where no batch is wanted.
pub(in crate::app) async fn call_membership<H: AppHost, O: DeserializeOwned>(
    host: &H,
    target: &CallTarget,
    method: &str,
    params: Value,
) -> Result<O, String> {
    let request = membership_call(target.clone(), method, params);
    let mut results = call_many(host, vec![request]).await;
    let Some(result) = results.pop() else {
        return Err("bad-answer".to_string());
    };
    match result {
        Ok(raw) => parse_membership_answer(&raw, MAX_FEED_ANSWER_BYTES)
            .map_err(|error| answer_error_code(&error).to_string()),
        Err(failure) => Err(call_failure_code(&failure)),
    }
}
