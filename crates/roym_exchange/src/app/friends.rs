//! What a friend exchange asks of this one, and what is kept for it.

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    admit::{self, Caller},
    envelope::Response,
    image::sha256_hex,
    method::exchange::{ExchangeSettings, FriendRef},
};

use super::{matching_jobs, no_exchange, synorg};

pub(crate) mod matches;
pub(in crate::app) mod sends;
#[cfg(test)]
pub(in crate::app) mod tests;
pub(crate) mod wants;

/// The friend on the other end of this call, with this exchange's settings. A
/// call from a service of this node carries no identity, so it is never a
/// friend.
pub(in crate::app) async fn caller_friend<H: AppHost>(
    host: &H,
) -> Result<(String, ExchangeSettings), Response> {
    let Caller::Verified(caller) = admit::caller(host).await else {
        return Err(refusal("not-a-friend"));
    };
    let settings = match synorg::load_settings(host).await {
        Ok(Some(settings)) => settings,
        Ok(None) => return Err(no_exchange()),
        Err(e) => return Err(Response::internal_error(e)),
    };
    if !settings.friends.iter().any(|friend| friend.address == caller) {
        return Err(refusal("not-a-friend"));
    }
    Ok((caller, settings))
}

/// A refusal whose message is also its `data.code`.
pub(in crate::app) fn refusal(code: &str) -> Response {
    Response::invalid_params(code).with_data(json!({ "code": code }))
}

/// The id of the row that holds one friend's want.
pub(in crate::app) fn forwarded_key(forwarder: &str, intent_id: &str) -> String {
    sha256_hex(format!("{forwarder}|{intent_id}").as_bytes())
}

/// Deletes what is held for each friend that is on `old` and not on `new`. A
/// repeat does nothing, so saving the settings again repairs a part failure.
pub(in crate::app) async fn forget_removed<H: AppHost>(
    host: &H,
    old: &[FriendRef],
    new: &[FriendRef],
) -> Result<(), String> {
    for friend in old.iter().filter(|o| !new.iter().any(|n| n.address == o.address)) {
        wants::delete_for_friend(host, &friend.address).await?;
        matching_jobs::forget_friend(host, &friend.address).await?;
        sends::delete_matches(host, &friend.address, None).await?;
    }
    Ok(())
}
