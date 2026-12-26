//! `exchange.search`: the limits a search passes, and the order in which it
//! reads the own index and asks friend exchanges.

use serde_json::{Value, json};
use syneroym_app_host::{AppDataLayer, AppHost};
use syneroym_roym_core::{
    admit, browse,
    browse::{BrowseOutput, BrowseQuery, FriendResults},
    clock,
    envelope::Response,
    exchange::{
        self, BASE_MS, FORWARD_GAP_SECS, FORWARD_PER_CALLER_MINUTE, FORWARDED_PER_MINUTE, HOP_MS,
        MAX_PART_RESULTS, MAX_VISITED, MIN_FORWARD_MS,
    },
    method::{
        Reply,
        exchange::{
            SearchInput,
            friends::{PartOutcome, SearchPart},
        },
    },
    wire_slot::{self, Window},
};
use syneroym_roym_federated_query as federated_query;
use syneroym_roym_federated_query::FriendAnswer;

use super::{
    NODE_STATE, WIRE_SLOT_LIMIT, WIRE_SLOT_STORE,
    browse_ops::{self, PageShape},
    ensure_coll, hide_ops, synorg,
};

#[cfg(test)]
mod tests;

/// A search that asks friend exchanges.
struct Asking {
    caller: admit::Caller,
    own_address: String,
    /// The friends to ask, in the order of the friend list.
    friends: Vec<String>,
    /// The steps the search may take, at least one.
    hops: u8,
    /// The time for the whole answer, this exchange's own page included.
    budget_ms: u32,
}

/// Answers a search from this exchange's index, and from its friends when the
/// search may ask them.
pub(crate) async fn search<H: AppHost>(host: &H, input: SearchInput) -> Reply<BrowseOutput> {
    let started_ms = clock::now_ms();
    input.check_visited()?;
    if !input.visited.is_empty() && input.hops.unwrap_or(0) == 0 {
        return browse_ops::browse(host, input.query, PageShape::FRIEND_PART).await;
    }
    let Some(asking) = asking(host, &input).await? else {
        return browse_ops::browse(host, input.query, PageShape::FULL).await;
    };
    let now = clock::now_secs();
    if !take_caller_forward(host, &asking.caller, now).await {
        let own = browse_ops::browse(host, input.query, PageShape::FULL).await?;
        let answers = asking
            .friends
            .iter()
            .map(|address| FriendAnswer {
                address: address.clone(),
                answer: Err(PartOutcome::RateLimited),
            })
            .collect();
        return Ok(add_friends(host, own, &asking.own_address, answers).await);
    }
    let own = browse_ops::browse(host, input.query.clone(), PageShape::BEFORE_FRIENDS).await?;
    let answers = ask_friends(host, &asking, input, started_ms).await;
    Ok(add_friends(host, own, &asking.own_address, answers).await)
}

/// Whether this search asks friends, and which. A friend that the search
/// already passed, or that sent it, is left out without a word.
async fn asking<H: AppHost>(host: &H, input: &SearchInput) -> Result<Option<Asking>, Response> {
    let hops = input.hops.unwrap_or(0);
    if hops == 0 || input.query.page.cursor.is_some() || input.visited.len() >= MAX_VISITED {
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
            !input.visited.contains(address) && *address != own_address && !is_caller(address)
        })
        .collect();
    if hops == 0 || friends.is_empty() {
        return Ok(None);
    }
    let longest = exchange::find_budget_ms(settings.max_hops);
    let budget_ms = input.budget_ms.map_or(BASE_MS, |asked| asked.min(longest));
    Ok(Some(Asking { caller, own_address, friends, hops, budget_ms }))
}

/// Asks the friends, when the two limits and the time left allow it.
/// Otherwise every friend is named with the reason.
async fn ask_friends<H: AppHost>(
    host: &H,
    asking: &Asking,
    input: SearchInput,
    started_ms: i64,
) -> Vec<FriendAnswer> {
    let none = |outcome: PartOutcome| {
        asking
            .friends
            .iter()
            .map(|address| FriendAnswer { address: address.clone(), answer: Err(outcome) })
            .collect()
    };
    let used_ms = u32::try_from(clock::now_ms().saturating_sub(started_ms)).unwrap_or(0);
    let left_ms = asking.budget_ms.saturating_sub(used_ms).saturating_sub(HOP_MS);
    if left_ms < MIN_FORWARD_MS {
        return none(PartOutcome::TimedOut);
    }
    let now = clock::now_secs();
    if !take_forward_permit(host, now).await {
        return none(PartOutcome::RateLimited);
    }
    let onward = onward_search(asking, input, left_ms);
    federated_query::forward(host, &asking.friends, &onward).await
}

/// The search as each friend gets it: a small page without pictures, one step
/// fewer, and this exchange added to the ones it passed.
fn onward_search(asking: &Asking, input: SearchInput, left_ms: u32) -> SearchInput {
    let mut query: BrowseQuery = input.query;
    query.page.size = Some(query.page_size().min(MAX_PART_RESULTS));
    query.thumbnails = false;
    let mut visited = input.visited;
    visited.push(asking.own_address.clone());
    SearchInput {
        query,
        hops: Some(asking.hops.saturating_sub(1)),
        budget_ms: Some(left_ms),
        visited,
    }
}

/// Puts the friends' results after the own ones, without those this exchange
/// hides, and names each friend that was asked in one part.
async fn add_friends<H: AppHost>(
    host: &H,
    mut own: BrowseOutput,
    own_address: &str,
    answers: Vec<FriendAnswer>,
) -> BrowseOutput {
    let ids: Vec<String> = answers
        .iter()
        .filter_map(|friend| friend.answer.as_ref().ok())
        .flat_map(|output| output.results.iter().map(|result| result.intent_id.clone()))
        .collect();
    let hidden = hide_ops::hidden_intents(host, &ids, clock::now_secs()).await;
    let mut friends = Vec::new();
    for FriendAnswer { address, answer } in answers {
        let mut part = SearchPart {
            source: address.clone(),
            outcome: PartOutcome::Ok,
            next_cursor: None,
            memberships: Vec::new(),
            parts: Vec::new(),
        };
        match answer {
            Ok(mut output) => match &hidden {
                Ok(hidden) => {
                    output.results.retain(|result| !hidden.contains(&result.intent_id));
                    part.next_cursor = output.next_cursor;
                    part.memberships = output.memberships;
                    friends.push(FriendResults { address, results: output.results });
                }
                Err(_) => part.outcome = PartOutcome::Unreadable,
            },
            Err(outcome) => part.outcome = outcome,
        }
        own.parts.push(part);
    }
    own.results = browse::merge_parts(own.results, own_address, friends);
    own
}

/// Counts one search that asks friends against its caller. `false` when the
/// caller used up this minute, or the store cannot tell.
async fn take_caller_forward<H: AppHost>(host: &H, caller: &admit::Caller, now: u64) -> bool {
    let key = match caller {
        admit::Caller::Internal => "min:out:internal".to_string(),
        admit::Caller::Anonymous => return false,
        admit::Caller::Verified(did) => {
            let Ok(salt) = wire_slot::salt(host, WIRE_SLOT_STORE).await else { return false };
            format!("min:out:{}", wire_slot::slot(&salt, did))
        }
    };
    let limit = FORWARD_PER_CALLER_MINUTE;
    wire_slot::bump(host, WIRE_SLOT_STORE, &key, now, limit, Window::Minute).await.is_ok()
}

/// Counts a verified call from another node before a wire method runs.
/// `search_params` is set for a search. A search that a friend exchange passed
/// on is counted by the minute, apart from the hourly limit of every other
/// call, so a busy friend is not cut off after a few hundred searches.
pub(in crate::app) async fn wire_limits<H: AppHost>(
    host: &H,
    search_params: Option<&Value>,
    caller: &admit::Caller,
) -> Result<(), Response> {
    let admit::Caller::Verified(did) = caller else {
        return Ok(());
    };
    if *did == admit::service_id(host).await {
        return Ok(());
    }
    let now = clock::now_secs();
    if !search_params.is_some_and(|params| is_forwarded_search(params, did)) {
        return wire_slot::take_slot(host, WIRE_SLOT_STORE, did, WIRE_SLOT_LIMIT, now).await;
    }
    let salt = wire_slot::salt(host, WIRE_SLOT_STORE).await?;
    let key = format!("min:fwd:{}", wire_slot::slot(&salt, did));
    wire_slot::bump(host, WIRE_SLOT_STORE, &key, now, FORWARDED_PER_MINUTE, Window::Minute).await
}

/// A search another exchange passed on: its last stop is the caller, and it
/// may take no further step. A field with a wrong shape makes the call an
/// ordinary one, and the method refuses it.
fn is_forwarded_search(params: &Value, caller_did: &str) -> bool {
    let last_stop = params["visited"].as_array().and_then(|visited| visited.last());
    let steps_left = match &params["hops"] {
        Value::Null => Some(0),
        hops => hops.as_u64(),
    };
    last_stop.and_then(Value::as_str) == Some(caller_did) && steps_left == Some(0)
}

/// Takes the one forwarded search of the current time step. `false` when
/// another search has it, or when the store cannot tell.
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
