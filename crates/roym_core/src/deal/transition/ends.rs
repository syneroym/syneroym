//! Track ends of commitments, including chains that name an `eep-transfer`.

use std::collections::HashMap;

use crate::deal::{
    Commitment, CommitmentKind, DealTerms,
    transition::{RESOLUTION_WINDOW_SECS, TRACK_WINDOW_SECS, track_end},
};

/// The track end of one commitment of `terms`. An `eep-return` waits for
/// the issuer's other commitments to end and then to resolve. An
/// `eep-transfer` and every commitment whose `after` chain leads to one wait
/// long enough for the transfer and the seven-day resolution window.
#[must_use]
pub fn commitment_track_end(terms: &DealTerms, c: &Commitment, agreed_at_secs: u64) -> u64 {
    let mut memo = HashMap::with_capacity(terms.commitments.len());
    end_of(terms, c, agreed_at_secs, &mut memo)
}

fn end_of(
    terms: &DealTerms,
    c: &Commitment,
    agreed_at_secs: u64,
    memo: &mut HashMap<String, u64>,
) -> u64 {
    if let Some(&end) = memo.get(&c.commitment_id) {
        return end;
    }
    // Put a provisional end in the map so a malformed hand-made graph cannot
    // recurse without end. A validated graph has no cycle.
    memo.insert(c.commitment_id.clone(), agreed_at_secs);
    let mut end = match c.kind {
        CommitmentKind::EepTransfer => {
            transfer_base_end(terms, c, agreed_at_secs, memo).saturating_add(RESOLUTION_WINDOW_SECS)
        }
        CommitmentKind::EepReturn => return_end(terms, c, agreed_at_secs, memo),
        _ => track_end(c.window.as_ref(), agreed_at_secs),
    };
    if c.kind != CommitmentKind::EepTransfer
        && !c.after.is_empty()
        && leads_to_transfer(terms, c)
        && let Some(latest) = c
            .after
            .iter()
            .filter_map(|id| terms.commitments.iter().find(|other| &other.commitment_id == id))
            .map(|other| end_of(terms, other, agreed_at_secs, memo))
            .max()
    {
        end = end.max(latest.saturating_add(RESOLUTION_WINDOW_SECS));
    }
    memo.insert(c.commitment_id.clone(), end);
    end
}

fn transfer_base_end(
    terms: &DealTerms,
    c: &Commitment,
    agreed_at_secs: u64,
    memo: &mut HashMap<String, u64>,
) -> u64 {
    if c.after.is_empty() {
        return agreed_at_secs.saturating_add(TRACK_WINDOW_SECS);
    }
    let latest = c
        .after
        .iter()
        .filter_map(|id| terms.commitments.iter().find(|other| &other.commitment_id == id))
        .map(|other| end_of(terms, other, agreed_at_secs, memo))
        .max()
        .unwrap_or(agreed_at_secs);
    latest.saturating_add(TRACK_WINDOW_SECS)
}

fn return_end(
    terms: &DealTerms,
    c: &Commitment,
    agreed_at_secs: u64,
    memo: &mut HashMap<String, u64>,
) -> u64 {
    let issuer = c.giver.other();
    let base_end = terms
        .commitments
        .iter()
        .filter(|other| other.giver == issuer && other.kind != CommitmentKind::EepReturn)
        .map(|other| end_of(terms, other, agreed_at_secs, memo))
        .max()
        .unwrap_or_else(|| agreed_at_secs.saturating_add(TRACK_WINDOW_SECS));
    base_end.saturating_add(RESOLUTION_WINDOW_SECS)
}

/// Whether the `after` graph of `c` reaches an `eep-transfer` directly or
/// through other commitments.
#[must_use]
pub fn leads_to_transfer(terms: &DealTerms, c: &Commitment) -> bool {
    let mut seen = Vec::new();
    let mut stack: Vec<&str> = c.after.iter().map(String::as_str).collect();
    while let Some(id) = stack.pop() {
        if seen.contains(&id) {
            continue;
        }
        seen.push(id);
        let Some(other) = terms.commitments.iter().find(|other| other.commitment_id == id) else {
            continue;
        };
        if other.kind == CommitmentKind::EepTransfer {
            return true;
        }
        stack.extend(other.after.iter().map(String::as_str));
    }
    false
}
