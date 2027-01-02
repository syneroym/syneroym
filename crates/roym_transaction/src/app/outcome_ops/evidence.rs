//! What goes into an evidence record.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    envelope::Response,
    presentation::{PRESENTATION_VERSION, Presentation},
    reputation::{
        check::{self, OpenedEvidence},
        eep_records,
        error::CheckError,
        not_received::{self, NotReceivedInput},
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
    let home = deal.require_home()?;
    let mut left_out = Vec::new();
    let mut chosen = deal_pieces(host, deal, not_received).await?;
    chosen.extend(eeps::evidence_groups(host, deal, now, &mut left_out).await?);
    pieces::fit(&mut chosen, &mut left_out, |p| {
        pieces::payload_bytes(&payload_of(deal, home, p, not_received))
    })?;
    let payload = payload_of(deal, home, &chosen, not_received);
    check_as_the_exchange_does(deal, &payload, now)?;
    Ok(Built { payload, left_out })
}

fn payload_of(
    deal: &Deal,
    home: &str,
    chosen: &[Piece],
    not_received: &[String],
) -> EvidencePayload {
    let mut records = deal.halves.to_vec();
    records.extend(pieces::envelopes(chosen, false));
    EvidencePayload {
        agreement: deal.agreement.clone(),
        subject_did: deal.other.clone(),
        home_exchange: home.to_string(),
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

/// What a record made now may list as not received, or why the exchange would
/// refuse the record.
pub(super) enum MayList {
    Ids(Vec<String>),
    Refused(&'static str),
}

pub(super) async fn may_list<H: AppHost>(
    host: &H,
    deal: &Deal,
    now: u64,
) -> Result<MayList, Response> {
    let own_role = deal.owner_role();
    let theirs: Vec<String> = deal
        .view
        .commitments
        .iter()
        .filter(|commitment| commitment.giver != own_role)
        .map(|commitment| commitment.id.clone())
        .collect();
    // With all of them listed, every claim that could support one is in.
    let mut chosen = deal_pieces(host, deal, &theirs).await?;
    chosen.extend(eeps::evidence_groups(host, deal, now, &mut Vec::new()).await?);
    let payload = payload_of(deal, deal.require_home()?, &chosen, &theirs);
    Ok(match ids_that_pass(deal, &payload, now) {
        Ok(mut ids) => {
            let mut kept = Vec::new();
            for id in ids.drain(..) {
                if !own_receipt_shows(host, deal, &id, now).await {
                    kept.push(id);
                }
            }
            MayList::Ids(kept)
        }
        Err(e) => MayList::Refused(e.code()),
    })
}

/// The exchange's own rule, asked about each listed commitment by itself.
fn ids_that_pass(
    deal: &Deal,
    payload: &EvidencePayload,
    now: u64,
) -> Result<Vec<String>, CheckError> {
    let view = check::check_deal(&opened(deal, payload, now), &payload.home_exchange, now)?;
    let eeps = eep_records::check_eep_records(&payload.eep_records, &view, now)?;
    let input = NotReceivedInput {
        view: &view,
        eep_versions: &eeps.versions,
        publisher_did: &deal.owner,
        received_at_secs: now,
    };
    Ok(payload
        .not_received
        .iter()
        .filter(|id| not_received::check_not_received(&input, id).is_ok())
        .cloned()
        .collect())
}

/// True when this node's own rows show that it already got a transfer's new
/// EEP version, so its node does not offer "not received" for it.
async fn own_receipt_shows<H: AppHost>(
    host: &H,
    deal: &Deal,
    commitment_id: &str,
    now: u64,
) -> bool {
    let Some(commitment) =
        deal.row.terms.commitments.iter().find(|c| c.commitment_id == commitment_id)
    else {
        return false;
    };
    if commitment.kind != syneroym_roym_core::deal::CommitmentKind::EepTransfer {
        return false;
    }
    let Ok(state) =
        crate::app::eep_transfer::transfer_state(host, &deal.agreement, commitment_id).await
    else {
        return false;
    };
    let _ = now;
    matches!(
        state.answer,
        Some(syneroym_roym_core::method::obligation::TransferAnswer::Reissued { .. })
    )
}

/// The record as the exchange would open it, before it is signed.
fn opened(deal: &Deal, payload: &EvidencePayload, now: u64) -> OpenedEvidence {
    OpenedEvidence {
        record_id: String::new(),
        publisher_did: deal.owner.clone(),
        supersedes: None,
        issued_at_secs: now,
        payload: payload.clone(),
    }
}

/// Refuses before signing what the exchange would refuse after it.
fn check_as_the_exchange_does(
    deal: &Deal,
    payload: &EvidencePayload,
    now: u64,
) -> Result<(), Response> {
    let opened = opened(deal, payload, now);
    let view =
        check::check_deal(&opened, &payload.home_exchange, now).map_err(|e| refusal(e.code()))?;
    check::check_contents(&opened, &view, now, now).map_err(|e| refusal(e.code()))?;
    Ok(())
}
