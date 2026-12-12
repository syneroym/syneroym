//! Filing the `eep` card: a version the issuer sent in the conversation of
//! the agreement that made it.
//!
//! The card is stored as evidence, and the holder calls `obligation.receive`.
//! Only an accepted version moves the commitment. A fault stores the card as
//! evidence; the holder's issue pass calls `receive` again.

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
    transaction::{self, PairState},
};

use super::{FileCardResult, receipts::defer_or_refuse, refuse_card};
use crate::app::{
    AGREEMENTS, AgreementRow, CardRow, EEP_HISTORY, cards as app_cards, eep_issue, get_row,
    progress_ops, put_bytes,
};

pub(super) async fn file_eep_card<H: AppHost>(
    host: &H,
    mut row: CardRow,
    envelope: &str,
    conversation: &str,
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
        return defer_or_refuse(
            host,
            row,
            envelope,
            now,
            "names an agreement this node does not hold",
        )
        .await;
    };
    if agr.conversation != conversation {
        return refuse_card(host, row, "the card came in another conversation").await;
    }
    let Some(commitment) = agr.terms.commitments.iter().find(|c| c.commitment_id == commitment_id)
    else {
        return refuse_card(host, row, "the card names no commitment of this agreement").await;
    };
    let Some(facts) = eep_issue::issue_facts_for(&agr, commitment) else {
        return refuse_card(host, row, "the commitment is not an eep-issue").await;
    };
    // Only the issuer signs a version. A card the other party signed about
    // this agreement is evidence, but not the issuer's version.
    if verified.issuer != facts.issuer_did {
        return refuse_card(host, row, "the card is not signed by the issuer").await;
    }
    if transaction::pair_state(agr.counterparty.as_ref(), agr.quote_author.as_ref())
        != PairState::Complete
    {
        return defer_or_refuse(
            host,
            row,
            envelope,
            now,
            "the agreement is not formed on this node",
        )
        .await;
    }

    row.verified = true;
    row.data = Some(serde_json::to_value(&payload).unwrap_or(Value::Null));
    row.issuer = verified.issuer.clone().into();
    row.record_id = Some(verified.record_id.clone());
    put_bytes(host, EEP_HISTORY, &verified.record_id, envelope.as_bytes()).await?;

    let holder =
        row.direction == Direction::Incoming && eep_issue::owner_is_holder(&agr, commitment, owner);
    if holder {
        match receive(host, envelope).await {
            // Keep the card as evidence; the holder's issue pass calls
            // `receive` again and moves the commitment on success.
            Err(SiblingError::Transport(_) | SiblingError::BadReply(_)) => {
                app_cards::store_verified_card(host, &row).await?;
                return Ok(filed());
            }
            Err(SiblingError::Refused(_)) | Ok(false) => {
                app_cards::store_verified_card(host, &row).await?;
                if eep_issue::owner_is_writer(&agr, owner) {
                    eep_issue::write_outcome(host, agreement, commitment_id, "refused", now)
                        .await?;
                }
                return Ok(filed());
            }
            Ok(true) => {}
        }
    }
    app_cards::store_verified_card(host, &row).await?;
    if eep_issue::owner_is_writer(&agr, owner) {
        apply_issued(host, &agr, commitment, &verified, now).await;
    }
    Ok(filed())
}

fn filed() -> FileCardResult {
    FileCardResult {
        filed: true,
        refused: false,
        unknown: false,
        countersigned: false,
        deferred: false,
    }
}

/// The holder's `receive`. A refusal is not a fault: the caller records it.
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
    let Some(facts) = eep_issue::issue_facts_for(agr, commitment) else {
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
