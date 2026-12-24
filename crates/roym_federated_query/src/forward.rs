//! One search passed on to friend exchanges.

use serde_json::json;
use syneroym_app_host::AppProxy;
use syneroym_roym_core::{
    browse::{BrowseOutput, FRAME_BYTES, SourceError},
    exchange::{FRIEND_PART_BYTES, MAX_PART_RESULTS},
    method::exchange::{SearchInput, friends::PartOutcome},
};

use crate::gather::{self, Source, SourceOutcome};

/// What one friend answered, or why it has no part in the search.
#[derive(Debug)]
pub struct FriendAnswer {
    pub address: String,
    pub answer: Result<BrowseOutput, PartOutcome>,
}

/// Asks every friend in one batch, each with the same `input`. Its
/// `budget_ms` is also how long this node waits. A call is not tried again,
/// because the time left is short.
pub async fn forward<P: AppProxy>(
    proxy: &P,
    friends: &[String],
    input: &SearchInput,
) -> Vec<FriendAnswer> {
    let sources: Vec<Source> =
        friends.iter().map(|address| Source { address: address.clone() }).collect();
    let request = json!({ "method": "exchange.search", "params": input });
    let timeout_ms = input.budget_ms.unwrap_or_default();
    let requests = sources
        .iter()
        .map(|s| gather::search_request(&s.address, &request, false, timeout_ms))
        .collect();
    let cap = FRIEND_PART_BYTES + FRAME_BYTES;
    gather::execute_and_parse(proxy, &sources, requests, cap)
        .await
        .into_iter()
        .map(friend_answer)
        .collect()
}

fn friend_answer(outcome: SourceOutcome) -> FriendAnswer {
    match outcome {
        SourceOutcome::Success { source, output } => {
            let too_many = output.results.len() > MAX_PART_RESULTS as usize;
            let answer = if too_many { Err(PartOutcome::Unreadable) } else { Ok(output) };
            FriendAnswer { address: source.address, answer }
        }
        SourceOutcome::Error { source, error } => {
            FriendAnswer { address: source.address, answer: Err(part_outcome(&error)) }
        }
    }
}

fn part_outcome(error: &SourceError) -> PartOutcome {
    match error {
        SourceError::NotFound => PartOutcome::NotFound,
        SourceError::TimedOut => PartOutcome::TimedOut,
        SourceError::NotStarted => PartOutcome::NotStarted,
        SourceError::Refused { message, .. } if message == "rate-limited" => {
            PartOutcome::RateLimited
        }
        SourceError::Refused { .. } => PartOutcome::Refused,
        SourceError::Unreadable { .. } => PartOutcome::Unreadable,
    }
}
