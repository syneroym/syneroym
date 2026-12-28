//! What goes into an evidence record.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    envelope::Response,
    presentation::{PRESENTATION_VERSION, Presentation},
    reputation::{
        check::{self, OpenedEvidence},
        records::EvidencePayload,
    },
};

use super::{
    collect::{self, Deal},
    eeps,
    pieces::{self, CLAIM, Piece},
};
use crate::app::refusal::refusal;

pub(super) struct Built<P> {
    pub payload: P,
    pub left_out: Vec<String>,
}

pub(super) async fn build<H: AppHost>(
    host: &H,
    deal: &Deal,
    not_received: &[String],
    now: u64,
) -> Result<Built<EvidencePayload>, Response> {
    let mut left_out = Vec::new();
    let mut chosen = deal_pieces(host, deal, not_received).await?;
    chosen.extend(eeps::evidence_groups(host, deal, now, &mut left_out).await?);
    pieces::fit(&mut chosen, &mut left_out, |p| {
        pieces::payload_bytes(&payload_of(deal, p, not_received))
    })?;
    let payload = payload_of(deal, &chosen, not_received);
    check_as_the_exchange_does(deal, &payload, now)?;
    Ok(Built { payload, left_out })
}

fn payload_of(deal: &Deal, chosen: &[Piece], not_received: &[String]) -> EvidencePayload {
    let mut records = deal.halves.to_vec();
    records.extend(pieces::envelopes(chosen, false));
    EvidencePayload {
        agreement: deal.agreement.clone(),
        subject_did: deal.other.clone(),
        home_exchange: deal.home_exchange.clone(),
        presentation: Presentation {
            presentation_version: PRESENTATION_VERSION,
            records,
            disclosures: Vec::new(),
        },
        eep_records: pieces::envelopes(chosen, true),
        not_received: not_received.to_vec(),
    }
}

/// The snapshot, then for each commitment the receiver's confirmation or else
/// the giver's claim, and the failure.
pub(super) async fn deal_pieces<H: AppHost>(
    host: &H,
    deal: &Deal,
    not_received: &[String],
) -> Result<Vec<Piece>, Response> {
    let mut chosen = Vec::new();
    chosen.extend(collect::snapshot(host, deal).await?.map(Piece::kept));
    for (at, records) in (0..).zip(collect::commitments(host, deal).await?) {
        match (&records.confirmation, &records.claim) {
            (Some(confirmation), _) => {
                chosen.push(Piece::kept(collect::record_of(confirmation)));
            }
            // It is what supports a "not received" that names the commitment.
            (None, Some(claim)) if not_received.contains(&records.commitment_id) => {
                chosen.push(Piece::kept(collect::record_of(claim)));
            }
            (None, Some(claim)) => {
                chosen.push(Piece::ranked(collect::record_of(claim), CLAIM + at));
            }
            (None, None) => {}
        }
        chosen.extend(records.failure.map(Piece::kept));
    }
    Ok(chosen)
}

/// Refuses before signing what the exchange would refuse after it.
fn check_as_the_exchange_does(
    deal: &Deal,
    payload: &EvidencePayload,
    now: u64,
) -> Result<(), Response> {
    let opened = OpenedEvidence {
        record_id: String::new(),
        publisher_did: deal.owner.clone(),
        supersedes: None,
        issued_at_secs: now,
        payload: payload.clone(),
    };
    let view =
        check::check_deal(&opened, &deal.home_exchange, now).map_err(|e| refusal(e.code()))?;
    check::check_contents(&opened, &view, now, now).map_err(|e| refusal(e.code()))?;
    Ok(())
}
