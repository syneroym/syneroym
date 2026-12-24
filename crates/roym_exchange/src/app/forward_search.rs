//! What a search passes before it runs and before it asks friend exchanges:
//! the per-caller limits and the gap between two forwarded searches.

use serde_json::{Value, json};
use syneroym_app_host::{AppDataLayer, AppHost};
use syneroym_roym_core::{
    admit, clock,
    envelope::{Request, Response},
    exchange::{FORWARD_GAP_SECS, FORWARDED_PER_MINUTE},
    wire_slot::{self, Window},
};

use super::{NODE_STATE, WIRE_SLOT_LIMIT, WIRE_SLOT_STORE, ensure_coll};
use crate::api;

#[cfg(test)]
mod tests;

/// Counts a verified call from another node before the method runs. A search
/// that a friend exchange passed on is counted by the minute, apart from the
/// hourly limit of every other call, so a busy friend is not cut off after a
/// few hundred searches.
pub(in crate::app) async fn wire_limits<H: AppHost>(
    host: &H,
    req: &Request,
    caller: &admit::Caller,
) -> Result<(), Response> {
    let is_wire = api::WIRE_REACHABLE.iter().any(|(name, _)| *name == req.method);
    let admit::Caller::Verified(did) = caller else {
        return Ok(());
    };
    if !is_wire || *did == admit::service_id(host).await {
        return Ok(());
    }
    let now = clock::now_secs();
    if !is_forwarded_search(req, did) {
        return wire_slot::take_slot(host, WIRE_SLOT_STORE, did, WIRE_SLOT_LIMIT, now).await;
    }
    let salt = wire_slot::salt(host, WIRE_SLOT_STORE).await?;
    let key = format!("min:fwd:{}", wire_slot::slot(&salt, did));
    wire_slot::bump(host, WIRE_SLOT_STORE, &key, now, FORWARDED_PER_MINUTE, Window::Minute).await
}

/// A search another exchange passed on: its last stop is the caller, and it
/// may take no further step. A field with a wrong shape makes the call an
/// ordinary one, and the method refuses it.
fn is_forwarded_search(req: &Request, caller_did: &str) -> bool {
    if req.method != "exchange.search" {
        return false;
    }
    let last_stop = req.params["visited"].as_array().and_then(|visited| visited.last());
    let steps_left = match &req.params["hops"] {
        Value::Null => Some(0),
        hops => hops.as_u64(),
    };
    last_stop.and_then(Value::as_str) == Some(caller_did) && steps_left == Some(0)
}

/// Takes the one forwarded search of the current time step. `false` when
/// another search has it, or when the store cannot tell.
#[cfg_attr(not(test), expect(dead_code, reason = "no search asks its friends yet"))]
pub(in crate::app) async fn take_forward_permit<H: AppHost>(host: &H, now: u64) -> bool {
    if ensure_coll(host, NODE_STATE, &[]).await.is_err() {
        return false;
    }
    let step = now / FORWARD_GAP_SECS;
    let Ok(row) = wire_slot::row_bytes(&json!({ "forward_step": step })) else {
        return false;
    };
    let id = format!("forward-start:{step}");
    matches!(wire_slot::create_rows(host, NODE_STATE, vec![(id, row)]).await, Ok(None))
}

/// Deletes the permits of time steps that are over. Only these rows have a
/// `forward_step` field.
pub(in crate::app) async fn delete_old_permits<H: AppHost>(
    host: &H,
    now: u64,
) -> Result<(), String> {
    ensure_coll(host, NODE_STATE, &[]).await?;
    let filter = json!({ "forward_step": { "$lt": now / FORWARD_GAP_SECS } }).to_string();
    AppDataLayer::delete_many(host, NODE_STATE.to_string(), filter)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}
