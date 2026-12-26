//! Joins an exchange's own search results with those its friend exchanges
//! sent.

use crate::browse::BrowseResult;

/// One friend's results, under the address this exchange called.
#[derive(Debug, Clone, PartialEq)]
pub struct FriendResults {
    pub address: String,
    pub results: Vec<BrowseResult>,
}

/// Own results first, then one from each friend in turn, in the order given.
///
/// Two copies become one only when they are the same signed record, with the
/// same claimed time and variants. The first stays and names every exchange
/// that holds it. The record id alone is not enough, because nobody has
/// checked the copy yet. A friend could send a bad envelope under the id of a
/// good offering.
#[must_use]
pub fn merge_parts(
    own: Vec<BrowseResult>,
    own_address: &str,
    friends: Vec<FriendResults>,
) -> Vec<BrowseResult> {
    let mut merged = own;
    let mut queues: Vec<_> =
        friends.into_iter().map(|part| (part.address, part.results.into_iter())).collect();
    loop {
        let mut took_one = false;
        for (address, queue) in &mut queues {
            if let Some(result) = queue.next() {
                took_one = true;
                add(&mut merged, result, address, own_address);
            }
        }
        if !took_one {
            return merged;
        }
    }
}

/// Adds one friend's result. The names come from this exchange, never from
/// the friend's answer.
fn add(merged: &mut Vec<BrowseResult>, mut result: BrowseResult, friend: &str, own_address: &str) {
    let Some(kept) = merged.iter_mut().find(|kept| same_copy(kept, &result)) else {
        result.sources = vec![friend.to_string()];
        merged.push(result);
        return;
    };
    // An empty list is one of the own results, which only now has a second
    // holder.
    if kept.sources.is_empty() {
        kept.sources.push(own_address.to_string());
    }
    if !kept.sources.iter().any(|name| name == friend) {
        kept.sources.push(friend.to_string());
    }
}

fn same_copy(left: &BrowseResult, right: &BrowseResult) -> bool {
    left.intent_id == right.intent_id
        && left.record_id == right.record_id
        && left.issued_at_secs == right.issued_at_secs
        && left.variant_ids == right.variant_ids
        && left.envelope == right.envelope
}
