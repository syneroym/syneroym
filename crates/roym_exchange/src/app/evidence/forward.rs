//! The half of `exchange.evidence` that asks friend exchanges. Each friend
//! answers with a small part of its own, and this exchange passes it on.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    method::{
        Reply,
        exchange::{
            friends::PartOutcome,
            reputation::{EvidenceInput, EvidenceOutput, EvidencePart},
        },
    },
};
use syneroym_roym_federated_query as federated_query;
use syneroym_roym_federated_query::FriendAnswer;

use super::{
    super::forwarding::{self, Asking},
    read::{self, Shape},
};

/// This exchange's own page, and one part for each friend that the read asks.
pub(super) async fn with_friends<H: AppHost>(
    host: &H,
    asking: &Asking,
    input: EvidenceInput,
    now: u64,
    started_ms: i64,
) -> Reply<EvidenceOutput> {
    let counter = forwarding::EVIDENCE_CALLS;
    let within_limit =
        forwarding::take_caller_forward(host, &asking.caller, counter, clock::now_secs()).await;
    // A caller over its limit asks no friend, so its page keeps the whole room.
    let shape = if within_limit { Shape::BEFORE_FRIENDS } else { Shape::FULL };
    let mut own = read::page(host, &input, now, shape).await?;
    let answers = if within_limit {
        ask_friends(host, asking, input, started_ms).await
    } else {
        forwarding::unanswered(asking, PartOutcome::RateLimited)
    };
    own.parts = answers.into_iter().map(part_of).collect();
    Ok(own)
}

/// Asks the friends, when the time left and the step's one forwarded call
/// allow it. Otherwise every friend is named with the reason.
async fn ask_friends<H: AppHost>(
    host: &H,
    asking: &Asking,
    input: EvidenceInput,
    started_ms: i64,
) -> Vec<FriendAnswer<EvidenceOutput>> {
    let left_ms = match forwarding::take_turn(host, asking, started_ms).await {
        Ok(left_ms) => left_ms,
        Err(outcome) => return forwarding::unanswered(asking, outcome),
    };
    // One step fewer, and this exchange added to the ones it passed.
    let mut onward = input;
    onward.hops = Some(asking.hops.saturating_sub(1));
    onward.budget_ms = Some(left_ms);
    onward.visited.push(asking.own_address.clone());
    federated_query::forward(host, &asking.friends, "exchange.evidence", &onward, left_ms).await
}

fn part_of(FriendAnswer { address, answer }: FriendAnswer<EvidenceOutput>) -> EvidencePart {
    match answer {
        Ok(output) => EvidencePart {
            source: address,
            outcome: PartOutcome::Ok,
            records: output.records,
            totals: Some(output.totals),
            memberships: output.memberships,
            memberships_left_out: output.memberships_left_out,
            opinions: output.opinions,
            opinion_totals: Some(output.opinion_totals),
            truncated: output.truncated,
        },
        // No totals: a zero would say something about the subject that nobody
        // said.
        Err(outcome) => EvidencePart {
            source: address,
            outcome,
            records: Vec::new(),
            totals: None,
            memberships: Vec::new(),
            memberships_left_out: Vec::new(),
            opinions: Vec::new(),
            opinion_totals: None,
            truncated: false,
        },
    }
}
