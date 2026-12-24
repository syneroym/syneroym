//! Client half: find offerings for one of this node's own wants.

use serde::Deserialize;
use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    envelope::Response,
    exchange::MAX_SOURCES,
    intent::{IntentKind, IntentPayload, IntentStatus},
    matching::query_for_want,
    method::{
        Reply, SiblingError, call_sibling,
        catalog::{IntentGetOutput, IntentKeyInput},
    },
    record::Envelope,
    services,
};

use super::{client_find, client_find::FindOutput, published_to};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FindForWantInput {
    pub intent_id: String,
    #[serde(default)]
    pub published_only: bool,
    /// Steps each exchange may take to its friends, as in `exchange.find`.
    #[serde(default)]
    pub hops: Option<u8>,
}

fn refusal(code: &str) -> Response {
    Response::invalid_params(code).with_data(json!({ "code": code }))
}

pub(crate) async fn find_for_want<H: AppHost>(
    host: &H,
    input: FindForWantInput,
) -> Reply<FindOutput> {
    let hops = client_find::friend_steps(input.hops)?;
    let got = call_sibling::<_, IntentKeyInput, Option<IntentGetOutput>>(
        host,
        services::CATALOG,
        "intent.get",
        &IntentKeyInput { intent_id: input.intent_id.clone() },
    )
    .await;
    let get = match got {
        Ok(Some(output)) => output,
        Ok(None) | Err(SiblingError::Refused(_)) => return Err(refusal("want-unknown")),
        Err(SiblingError::Transport(e) | SiblingError::BadReply(e)) => {
            return Err(Response::internal_error(e));
        }
    };
    let payload: IntentPayload = Envelope::from_json(&get.envelope)
        .ok()
        .and_then(|envelope| serde_json::from_value(envelope.payload).ok())
        .ok_or_else(|| Response::internal_error("the stored want envelope could not be read"))?;
    if payload.kind != IntentKind::Want {
        return Err(refusal("not-a-want"));
    }
    let now = clock::now_secs();
    if payload.status != IntentStatus::Active
        || payload.closes_at_secs().is_none_or(|closes| closes <= now)
    {
        return Err(refusal("want-closed"));
    }
    let query = query_for_want(&payload);
    if input.published_only {
        let rows = published_to::rows_for_intent(host, &input.intent_id)
            .await
            .map_err(Response::internal_error)?;
        let mut live: Vec<published_to::PublishedToRow> =
            rows.into_iter().filter(|row| !row.withdrawn).collect();
        live.sort_by(|a, b| {
            b.published_at_secs.cmp(&a.published_at_secs).then_with(|| a.address.cmp(&b.address))
        });
        let mut addresses: Vec<String> =
            live.into_iter().take(MAX_SOURCES).map(|row| row.address).collect();
        addresses.sort();
        addresses.dedup();
        if addresses.is_empty() {
            return Err(refusal("not-published"));
        }
        return client_find::run_find_with(host, query, hops, Some(addresses), true).await;
    }
    client_find::run_find(host, query, hops).await
}

#[cfg(test)]
mod tests;
