//! `exchange.search`: the limits a search passes, and the order in which it
//! reads the own index and asks friend exchanges.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    browse,
    browse::{BrowseOutput, BrowseQuery, FriendResults},
    clock,
    exchange::MAX_PART_RESULTS,
    method::{
        Reply,
        exchange::{
            SearchInput,
            friends::{PartOutcome, SearchPart},
        },
    },
};
use syneroym_roym_federated_query as federated_query;
use syneroym_roym_federated_query::FriendAnswer;

// The tests of search take and delete the permit through this module.
#[cfg(test)]
pub(in crate::app) use super::forwarding::{delete_old_permits, take_forward_permit};
use super::{
    browse_ops::{self, PageShape},
    forwarding::{self, Asking},
    hide_ops,
};

#[cfg(test)]
mod tests;

/// Answers a search from this exchange's index, and from its friends when the
/// search may ask them.
pub(crate) async fn search<H: AppHost>(host: &H, input: SearchInput) -> Reply<BrowseOutput> {
    let started_ms = clock::now_ms();
    input.check_visited()?;
    if forwarding::is_passed_on(input.hops, &input.visited) {
        return browse_ops::browse(host, input.query, PageShape::FRIEND_PART).await;
    }
    // A page after the first one comes from the own index only.
    let hops = if input.query.page.cursor.is_some() { 0 } else { input.hops.unwrap_or(0) };
    let Some(asking) = forwarding::asking(host, hops, input.budget_ms, &input.visited).await?
    else {
        return browse_ops::browse(host, input.query, PageShape::FULL).await;
    };
    let now = clock::now_secs();
    let counter = forwarding::SEARCH_CALLS;
    if !forwarding::take_caller_forward(host, &asking.caller, counter, now).await {
        let own = browse_ops::browse(host, input.query, PageShape::FULL).await?;
        let answers = forwarding::unanswered(&asking, PartOutcome::RateLimited);
        return Ok(add_friends(host, own, &asking.own_address, answers).await);
    }
    let own = browse_ops::browse(host, input.query.clone(), PageShape::BEFORE_FRIENDS).await?;
    let answers = ask_friends(host, &asking, input, started_ms).await;
    Ok(add_friends(host, own, &asking.own_address, answers).await)
}

/// Asks the friends, when the two limits and the time left allow it.
/// Otherwise every friend is named with the reason.
async fn ask_friends<H: AppHost>(
    host: &H,
    asking: &Asking,
    input: SearchInput,
    started_ms: i64,
) -> Vec<FriendAnswer> {
    let left_ms = match forwarding::take_turn(host, asking, started_ms).await {
        Ok(left_ms) => left_ms,
        Err(outcome) => return forwarding::unanswered(asking, outcome),
    };
    let onward = onward_search(asking, input, left_ms);
    federated_query::forward(host, &asking.friends, "exchange.search", &onward, left_ms).await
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
