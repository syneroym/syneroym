//! The `inbox_address` side of `intent.set`: the effective `notify` default
//! and the sibling call to this node's `inbox`.

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    envelope::Response,
    intent::{IntentKind, IntentPayload},
    method::{NoParams, call_sibling, inbox::AddressOutput},
    services,
};

/// Whether this version carries `inbox_address`. An explicit `notify` wins;
/// otherwise an update keeps the prior version's state and a new intent
/// follows the kind default (a want opts in, an offering does not).
pub(crate) fn effective_notify(
    kind: IntentKind,
    notify: Option<bool>,
    prior: Option<&IntentPayload>,
) -> bool {
    if let Some(value) = notify {
        return value;
    }
    if let Some(prior) = prior {
        return prior.inbox_address.is_some();
    }
    kind == IntentKind::Want
}

/// Asks this node's `inbox` for its routing id. Any failure is
/// `inbox-unavailable`, because an intent whose owner asked to be notified
/// must not be saved without an address.
pub(crate) async fn fetch<H: AppHost>(host: &H) -> Result<String, Response> {
    match call_sibling::<_, NoParams, AddressOutput>(
        host,
        services::INBOX,
        "inbox.address",
        &NoParams {},
    )
    .await
    {
        Ok(output) => Ok(output.address),
        Err(_) => Err(inbox_unavailable()),
    }
}

fn inbox_unavailable() -> Response {
    Response::invalid_params("inbox-unavailable").with_data(json!({ "code": "inbox-unavailable" }))
}
