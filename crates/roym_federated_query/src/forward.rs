//! One read passed on to friend exchanges.

use serde::Serialize;
use serde_json::json;
use syneroym_app_host::AppProxy;
use syneroym_roym_core::{
    browse::{BrowseOutput, FRAME_BYTES, SourceError},
    exchange::FRIEND_PART_BYTES,
    method::exchange::friends::PartOutcome,
};

use crate::gather::{self, FriendReply, Source, SourceOutcome};

/// What one friend answered, or why it has no part in the read.
#[derive(Debug)]
pub struct FriendAnswer<A = BrowseOutput> {
    pub address: String,
    pub answer: Result<A, PartOutcome>,
}

/// Asks every friend in one batch for `method`, each with the same `input`.
/// `timeout_ms` is how long this node waits. A call is not tried again, because
/// the time left is short.
pub async fn forward<P: AppProxy, I: Serialize, A: FriendReply>(
    proxy: &P,
    friends: &[String],
    method: &str,
    input: &I,
    timeout_ms: u32,
) -> Vec<FriendAnswer<A>> {
    let sources: Vec<Source> =
        friends.iter().map(|address| Source { address: address.clone() }).collect();
    let request = json!({ "method": method, "params": input });
    let requests = sources
        .iter()
        .map(|s| gather::exchange_request(&s.address, &request, false, timeout_ms))
        .collect();
    let cap = FRIEND_PART_BYTES + FRAME_BYTES;
    gather::execute_and_parse(proxy, &sources, requests, cap)
        .await
        .into_iter()
        .map(friend_answer)
        .collect()
}

fn friend_answer<A: FriendReply>(outcome: SourceOutcome<A>) -> FriendAnswer<A> {
    match outcome {
        SourceOutcome::Success { source, output } => {
            let too_much = output.fills_more_than_a_part();
            let answer = if too_much { Err(PartOutcome::Unreadable) } else { Ok(output) };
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
