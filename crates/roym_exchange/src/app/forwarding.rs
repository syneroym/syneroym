//! What a method needs to pass a read on to friend exchanges: which friends
//! to ask, how much time they get, and the limits that a forwarded call passes.

use serde_json::{Value, json};
use syneroym_app_host::{AppDataLayer, AppHost};
use syneroym_roym_core::{
    admit, clock,
    envelope::Response,
    exchange::{
        self, BASE_MS, FORWARD_GAP_SECS, FORWARD_PER_CALLER_MINUTE, FORWARDED_PER_MINUTE, HOP_MS,
        MAX_VISITED, MIN_FORWARD_MS,
    },
    method::exchange::friends::PartOutcome,
    wire_slot::{self, Window},
};
use syneroym_roym_federated_query::FriendAnswer;

use super::{NODE_STATE, WIRE_SLOT_LIMIT, WIRE_SLOT_STORE, ensure_coll, synorg};

/// The minute counter of one caller's searches that ask friends.
pub(in crate::app) const SEARCH_CALLS: &str = "min:out";
/// The same for evidence reads, which have a count of their own.
pub(in crate::app) const EVIDENCE_CALLS: &str = "min:out-ev";

/// A read that asks friend exchanges.
pub(in crate::app) struct Asking {
    pub(in crate::app) caller: admit::Caller,
    pub(in crate::app) own_address: String,
    /// The friends to ask, in the order of the friend list.
    pub(in crate::app) friends: Vec<String>,
    /// The steps the read may take, at least one.
    pub(in crate::app) hops: u8,
    /// The time for the whole answer, this exchange's own page included.
    budget_ms: u32,
}

/// Whether a friend exchange passed this read on as its last step, so that it
/// is answered in the small form of a part.
pub(in crate::app) fn is_passed_on(hops: Option<u8>, visited: &[String]) -> bool {
    !visited.is_empty() && hops.unwrap_or(0) == 0
}

/// Whether this read asks friends, and which. A friend that the read already
/// passed, or that sent it, is left out without a word.
pub(in crate::app) async fn asking<H: AppHost>(
    host: &H,
    hops: u8,
    budget_ms: Option<u32>,
    visited: &[String],
) -> Result<Option<Asking>, Response> {
    if hops == 0 || visited.len() >= MAX_VISITED {
        return Ok(None);
    }
    let caller = admit::caller(host).await;
    if caller == admit::Caller::Anonymous {
        return Ok(None);
    }
    let Some(settings) = synorg::load_settings(host).await.map_err(Response::internal_error)?
    else {
        return Ok(None);
    };
    let hops = hops.min(settings.max_hops);
    let own_address = admit::service_id(host).await;
    let is_caller =
        |address: &str| matches!(&caller, admit::Caller::Verified(did) if did == address);
    let friends: Vec<String> = settings
        .friends
        .iter()
        .map(|friend| friend.address.clone())
        .filter(|address| {
            !visited.contains(address) && *address != own_address && !is_caller(address)
        })
        .collect();
    if hops == 0 || friends.is_empty() {
        return Ok(None);
    }
    let longest = exchange::find_budget_ms(settings.max_hops);
    let budget_ms = budget_ms.map_or(BASE_MS, |asked| asked.min(longest));
    Ok(Some(Asking { caller, own_address, friends, hops, budget_ms }))
}

/// Takes the time left and the one forwarded call of this step for the
/// friends, and gives the time that they get. Otherwise it gives the reason
/// that names every friend.
pub(in crate::app) async fn take_turn<H: AppHost>(
    host: &H,
    asking: &Asking,
    started_ms: i64,
) -> Result<u32, PartOutcome> {
    let used_ms = u32::try_from(clock::now_ms().saturating_sub(started_ms)).unwrap_or(0);
    let left_ms = asking.budget_ms.saturating_sub(used_ms).saturating_sub(HOP_MS);
    if left_ms < MIN_FORWARD_MS {
        return Err(PartOutcome::TimedOut);
    }
    let now = clock::now_secs();
    if !take_forward_permit(host, now).await {
        return Err(PartOutcome::RateLimited);
    }
    Ok(left_ms)
}

/// Every friend with no part, for the same reason.
pub(in crate::app) fn unanswered<A>(asking: &Asking, outcome: PartOutcome) -> Vec<FriendAnswer<A>> {
    asking
        .friends
        .iter()
        .map(|address| FriendAnswer { address: address.clone(), answer: Err(outcome) })
        .collect()
}

/// Counts one read that asks friends against its caller, in the counter of its
/// method. `false` when the caller used up this minute, or the store cannot
/// tell.
pub(in crate::app) async fn take_caller_forward<H: AppHost>(
    host: &H,
    caller: &admit::Caller,
    counter: &str,
    now: u64,
) -> bool {
    let key = match caller {
        admit::Caller::Internal => format!("{counter}:internal"),
        admit::Caller::Anonymous => return false,
        admit::Caller::Verified(did) => {
            let Ok(salt) = wire_slot::salt(host, WIRE_SLOT_STORE).await else { return false };
            format!("{counter}:{}", wire_slot::slot(&salt, did))
        }
    };
    let limit = FORWARD_PER_CALLER_MINUTE;
    wire_slot::bump(host, WIRE_SLOT_STORE, &key, now, limit, Window::Minute).await.is_ok()
}

/// Counts a verified call from another node before a wire method runs.
/// `counted_apart` names a method whose passed-on calls have their own limit,
/// with the params of this call. A call that a friend exchange passed on is
/// counted by the minute, apart from the hourly limit of every other call, so a
/// busy friend is not cut off after a few hundred reads.
pub(in crate::app) async fn wire_limits<H: AppHost>(
    host: &H,
    counted_apart: Option<(&str, &Value)>,
    caller: &admit::Caller,
) -> Result<(), Response> {
    let admit::Caller::Verified(did) = caller else {
        return Ok(());
    };
    if *did == admit::service_id(host).await {
        return Ok(());
    }
    let now = clock::now_secs();
    let Some((method, _)) = counted_apart.filter(|(_, params)| is_passed_on_by(params, did)) else {
        return wire_slot::take_slot(host, WIRE_SLOT_STORE, did, WIRE_SLOT_LIMIT, now).await;
    };
    let salt = wire_slot::salt(host, WIRE_SLOT_STORE).await?;
    let counter = if method == "exchange.evidence" { "min:fwd-ev" } else { "min:fwd" };
    let key = format!("{counter}:{}", wire_slot::slot(&salt, did));
    wire_slot::bump(host, WIRE_SLOT_STORE, &key, now, FORWARDED_PER_MINUTE, Window::Minute).await
}

/// A read another exchange passed on: its last stop is the caller, and it may
/// take no further step. A field with a wrong shape makes the call an ordinary
/// one, and the method refuses it.
fn is_passed_on_by(params: &Value, caller_did: &str) -> bool {
    let last_stop = params["visited"].as_array().and_then(|visited| visited.last());
    let steps_left = match &params["hops"] {
        Value::Null => Some(0),
        hops => hops.as_u64(),
    };
    last_stop.and_then(Value::as_str) == Some(caller_did) && steps_left == Some(0)
}

/// Takes the one forwarded call of the current time step. `false` when
/// another one has it, or when the store cannot tell.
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
