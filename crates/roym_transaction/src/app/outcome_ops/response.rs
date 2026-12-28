//! What goes into the answer to the other party's record.

use std::collections::HashSet;

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    envelope::Response,
    reputation::{
        check::{self, OpenedResponse},
        records::{MAX_REPUTATION_TEXT_BYTES, MAX_RESPONSE_RECORDS, ResponsePayload, Target},
    },
};

use super::{
    RespondInput,
    collect::{self, CommitmentRecords, Deal},
    eeps,
    evidence::Built,
    pieces::{self, CLAIM, CONFIRMATION, EEP, Piece},
};
use crate::app::refusal::refusal;

pub(super) async fn build<H: AppHost>(
    host: &H,
    deal: &Deal,
    input: &RespondInput,
    now: u64,
) -> Result<Built<ResponsePayload>, Response> {
    if input.target != Target::Evidence {
        return Err(refusal("record-not-allowed"));
    }
    if input.author_did != deal.other {
        return Err(refusal("not-a-party"));
    }
    input
        .text
        .validate("text", MAX_REPUTATION_TEXT_BYTES)
        .map_err(|e| Response::invalid_params(e.to_string()))?;
    let records = collect::commitments(host, deal).await?;
    let mut left_out = Vec::new();
    let mut chosen = match &input.records {
        Some(ids) => named_records(deal, &records, ids)?,
        None => own_choice(deal, &records, &mut left_out),
    };
    chosen.extend(eep_pieces(host, deal, &input.declines, now, &mut left_out).await?);
    pieces::fit(&mut chosen, &mut left_out, |p| {
        pieces::payload_bytes(&payload_of(deal, input, p))
    })?;
    let payload = payload_of(deal, input, &chosen);
    check_as_the_exchange_does(deal, &payload, now)?;
    Ok(Built { payload, left_out })
}

fn payload_of(deal: &Deal, input: &RespondInput, chosen: &[Piece]) -> ResponsePayload {
    ResponsePayload {
        agreement: deal.agreement.clone(),
        target: Target::Evidence,
        author_did: input.author_did.clone(),
        text: input.text.clone(),
        records: pieces::envelopes(chosen, false),
        eep_records: pieces::envelopes(chosen, true),
    }
}

/// The signed failures first, so that a publisher cannot leave its own out.
/// Then, for each commitment, the publisher's confirmation or else the
/// subject's own record.
fn own_choice(
    deal: &Deal,
    records: &[CommitmentRecords],
    left_out: &mut Vec<String>,
) -> Vec<Piece> {
    let failures = records.iter().filter_map(|r| r.failure.clone()).map(Piece::kept);
    let (mut confirmations, mut claims) = (Vec::new(), Vec::new());
    for (at, commitment) in (0..).zip(records) {
        let confirmed = commitment.confirmation.as_ref().filter(|h| h.issuer == deal.other);
        if let Some(half) = confirmed {
            confirmations.push(Piece::ranked(collect::record_of(half), CONFIRMATION + at));
        } else if let Some(half) = commitment.all.iter().rev().find(|h| h.issuer == deal.owner) {
            claims.push(Piece::ranked(collect::record_of(half), CLAIM + at));
        }
    }
    let mut chosen: Vec<Piece> = failures.chain(confirmations).chain(claims).collect();
    let over = chosen.split_off(chosen.len().min(MAX_RESPONSE_RECORDS));
    left_out.extend(over.iter().flat_map(Piece::ids));
    chosen
}

/// The records that the person named, out of those this node holds for the
/// deal.
fn named_records(
    deal: &Deal,
    records: &[CommitmentRecords],
    ids: &[String],
) -> Result<Vec<Piece>, Response> {
    if ids.len() > MAX_RESPONSE_RECORDS {
        return Err(refusal("too-many-records"));
    }
    let mut seen = HashSet::new();
    ids.iter()
        .filter(|id| seen.insert(id.as_str()))
        .map(|id| piece_of(deal, records, id).ok_or_else(|| refusal("no-such-record")))
        .collect()
}

fn piece_of(deal: &Deal, records: &[CommitmentRecords], id: &str) -> Option<Piece> {
    (0..).zip(records).find_map(|(at, commitment)| {
        if let Some(failure) = commitment.failure.as_ref().filter(|f| f.id == id) {
            return Some(Piece::kept(failure.clone()));
        }
        let half = commitment.all.iter().find(|h| h.record_id == id)?;
        let rank = if half.issuer == deal.owner { CLAIM } else { CONFIRMATION };
        Some(Piece::ranked(collect::record_of(half), rank + at))
    })
}

/// The declines that the person chose, then the versions of the subject's own
/// commitments.
async fn eep_pieces<H: AppHost>(
    host: &H,
    deal: &Deal,
    declines: &[String],
    now: u64,
    left_out: &mut Vec<String>,
) -> Result<Vec<Piece>, Response> {
    let mut versions = eeps::versions(host, deal, now, left_out).await?;
    versions.retain(|v| v.giver == deal.owner_role());
    let mut chosen = eeps::decline_groups(host, deal, declines, &mut versions, now).await?;
    chosen.extend((EEP..).zip(versions).map(|(rank, v)| Piece {
        records: vec![v.record],
        is_eep: true,
        rank: Some(rank),
    }));
    Ok(chosen)
}

/// Refuses before signing what the exchange would refuse after it.
fn check_as_the_exchange_does(
    deal: &Deal,
    payload: &ResponsePayload,
    now: u64,
) -> Result<(), Response> {
    let opened = OpenedResponse {
        record_id: String::new(),
        signer_did: deal.owner.clone(),
        supersedes: None,
        issued_at_secs: now,
        payload: payload.clone(),
    };
    check::check_response_records(&opened, &deal.halves, now).map_err(|e| refusal(e.code()))?;
    Ok(())
}
