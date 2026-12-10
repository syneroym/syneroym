//! Filing the `eep` card: a version the issuer sent in the conversation of
//! the agreement that made it.
//!
//! The card is stored before anything moves, so a refused or mismatching
//! version stays in the conversation as evidence. The holder calls
//! `obligation.receive`; the writer applies `eep-version` only when the
//! version matches the commitment.

use serde_json::Value;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    conversation::Direction,
    deal::{Commitment, transition::EepOutcome},
    eep,
    method::{
        SiblingError, call_sibling,
        obligation::{ReceiveInput, ReceiveOutput},
    },
    progress::AgreementEvent,
    record::{self, VerifiedRecord, VerifyOptions},
    services,
};

use super::{FileCardResult, refuse_card};
use crate::app::{
    AGREEMENTS, AgreementRow, CardRow, cards as app_cards, eep_issue, get_row, progress_ops,
};

pub(super) async fn file_eep_card<H: AppHost>(
    host: &H,
    mut row: CardRow,
    envelope: &str,
    _conversation: &str,
    now: u64,
    owner: &str,
) -> Result<FileCardResult, String> {
    let outcome = record::verify_json(envelope, &VerifyOptions::new(now).allowing_expired());
    let verified = match outcome {
        Ok(v) => v,
        Err(e) => return refuse_card(host, row, e.to_string()).await,
    };
    if verified.record_type != record::RECORD_EEP || verified.version != eep::EEP_VERSION {
        return refuse_card(host, row, "not an eep card this build understands").await;
    }
    let payload = match eep::parse_payload(&verified.payload) {
        Ok(p) => p,
        Err(e) => return refuse_card(host, row, e.code().to_string()).await,
    };
    if let Err(e) = eep::check_payload(&payload, &verified) {
        return refuse_card(host, row, e.code().to_string()).await;
    }
    let Some((agreement, commitment_id)) = eep_issue::issued_cause(&payload) else {
        return refuse_card(host, row, "not a version 1 issued in a deal").await;
    };
    let Some(agr) = get_row::<AgreementRow, _>(host, AGREEMENTS, agreement).await? else {
        return Ok(deferred());
    };
    let Some(commitment) = agr.terms.commitments.iter().find(|c| c.commitment_id == commitment_id)
    else {
        return refuse_card(host, row, "the card names no commitment of this agreement").await;
    };
    if agr.state.is_none() {
        return Ok(deferred());
    }

    row.verified = true;
    row.data = Some(serde_json::to_value(&payload).unwrap_or(Value::Null));
    row.issuer = verified.issuer.clone().into();
    row.record_id = Some(verified.record_id.clone());
    app_cards::store_verified_card(host, &row).await?;
    if row.direction == Direction::Incoming && eep_issue::owner_is_holder(&agr, commitment, owner) {
        let _ = receive(host, envelope).await;
    }
    if eep_issue::owner_is_writer(&agr, owner) {
        apply_issued(host, &agr, commitment, &verified, now).await;
    }
    Ok(FileCardResult {
        filed: true,
        refused: false,
        unknown: false,
        countersigned: false,
        deferred: false,
    })
}

fn deferred() -> FileCardResult {
    FileCardResult {
        filed: false,
        refused: false,
        unknown: false,
        countersigned: false,
        deferred: true,
    }
}

/// The holder's `receive`. A refusal is not a fault: the pass records it.
async fn receive<H: AppHost>(host: &H, envelope: &str) -> Result<bool, SiblingError> {
    let input = ReceiveInput { envelope: envelope.to_string() };
    call_sibling::<_, ReceiveInput, ReceiveOutput>(
        host,
        services::OBLIGATION,
        "obligation.receive",
        &input,
    )
    .await
    .map(|out| out.verified)
}

/// The writer applies `eep-version` only when the version matches the
/// commitment it holds. The facts come from the stored agreement, not from
/// the card's own payload.
async fn apply_issued<H: AppHost>(
    host: &H,
    agr: &AgreementRow,
    commitment: &Commitment,
    verified: &VerifiedRecord,
    now: u64,
) {
    let Some(facts) = eep_issue::issue_facts_for(agr, commitment, &agr.quote_author_did) else {
        return;
    };
    if eep::check_issued_version(verified, &facts).is_err() {
        return;
    }
    let _ = progress_ops::transition_at(
        host,
        &agr.quote_record_id,
        AgreementEvent::EepVersion {
            commitment_id: commitment.commitment_id.clone(),
            outcome: EepOutcome::Issued,
            record_id: verified.record_id.clone(),
        },
        now,
    )
    .await;
}
