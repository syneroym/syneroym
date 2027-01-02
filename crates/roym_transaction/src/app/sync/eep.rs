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
    deal::{Commitment, CommitmentKind, transition::EepOutcome},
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
    AGREEMENTS, AgreementRow, CardRow, EEP_HISTORY, cards as app_cards,
    eep_issue::{self, DealCause},
    eep_return, get_row, progress_ops, put_bytes,
};

pub(super) async fn file_eep_card<H: AppHost>(
    host: &H,
    mut row: CardRow,
    envelope: &str,
    conversation: &str,
    now: u64,
    owner: &str,
) -> Result<FileCardResult, String> {
    let outcome = {
        let opts = VerifyOptions::new(now).allowing_expired();
        record::verify_json(envelope, &opts)
    };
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
    let Some((cause, agreement, commitment_id)) = eep_issue::deal_cause(&payload) else {
        if let Some(found) = find_transfer_agreement(host, conversation, &payload).await? {
            return file_transfer_eep_card(
                host, row, envelope, &verified, &payload, found, now, owner,
            )
            .await;
        }
        return refuse_card(host, row, "not a version issued, returned or reinstated in a deal")
            .await;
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
    if let Err(reason) = right_kind_and_signer(cause, &agr, commitment, &verified) {
        return refuse_card(host, row, reason).await;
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

    let holder = row.direction == Direction::Incoming
        && eep_issue::owner_is_holder_for(cause, &agr, commitment, owner);
    if holder {
        match receive(host, envelope).await {
            // Keep the card as evidence; the writer's pass calls `receive`
            // again and moves the commitment on success.
            Err(SiblingError::Transport(_) | SiblingError::BadReply(_)) => {
                app_cards::store_verified_card(host, &row).await?;
                return Ok(filed());
            }
            Err(SiblingError::Refused(_)) | Ok(false) => {
                app_cards::store_verified_card(host, &row).await?;
                if eep_issue::owner_is_writer(&agr, owner) {
                    write_refused(host, cause, agreement, commitment_id, now).await?;
                }
                return Ok(filed());
            }
            Ok(true) => {}
        }
    }
    app_cards::store_verified_card(host, &row).await?;
    if eep_issue::owner_is_writer(&agr, owner) {
        apply_version(host, cause, &agr, commitment, &verified, now).await;
    }
    Ok(filed())
}

/// The commitment kind and the signer both follow the cause: an `issued`
/// version comes from the commitment's giver, a return from its receiver.
fn right_kind_and_signer(
    cause: DealCause,
    agr: &AgreementRow,
    commitment: &Commitment,
    verified: &VerifiedRecord,
) -> Result<(), &'static str> {
    match cause {
        DealCause::Issued => {
            let Some(facts) = eep_issue::issue_facts_for(agr, commitment) else {
                return Err("the commitment is not an eep-issue");
            };
            if verified.issuer != facts.issuer_did {
                return Err("the card is not signed by the issuer");
            }
        }
        DealCause::Returned | DealCause::Reinstated => {
            let Some(facts) = eep_issue::return_facts_for(agr, commitment) else {
                return Err("the commitment is not an eep-return");
            };
            if verified.issuer != facts.issuer_did {
                return Err("the card is not signed by the receiver");
            }
        }
    }
    Ok(())
}

async fn write_refused<H: AppHost>(
    host: &H,
    cause: DealCause,
    agreement: &str,
    commitment_id: &str,
    now: u64,
) -> Result<(), String> {
    match cause {
        DealCause::Issued => {
            eep_issue::write_outcome(host, agreement, commitment_id, "refused", now).await
        }
        DealCause::Returned | DealCause::Reinstated => {
            eep_return::write_outcome(host, agreement, commitment_id, "refused", now).await
        }
    }
}

async fn apply_version<H: AppHost>(
    host: &H,
    cause: DealCause,
    agr: &AgreementRow,
    commitment: &Commitment,
    verified: &VerifiedRecord,
    now: u64,
) {
    match cause {
        DealCause::Issued => apply_issued(host, agr, commitment, verified, now).await,
        DealCause::Returned | DealCause::Reinstated => {
            apply_return(host, agr, commitment, verified, now).await;
        }
    }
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

/// A close or a reinstatement the writer files. The checked outcome moves the
/// commitment; a final commitment keeps its state and the version as
/// evidence.
async fn apply_return<H: AppHost>(
    host: &H,
    agr: &AgreementRow,
    commitment: &Commitment,
    verified: &VerifiedRecord,
    now: u64,
) {
    let Some(facts) = eep_issue::return_facts_for(agr, commitment) else {
        return;
    };
    let Ok(outcome) = eep::check_return_version(verified, &facts) else {
        return;
    };
    let _ = progress_ops::transition_at(
        host,
        &agr.quote_record_id,
        AgreementEvent::EepVersion {
            commitment_id: commitment.commitment_id.clone(),
            outcome,
            record_id: verified.record_id.clone(),
        },
        now,
    )
    .await;
}

struct TransferMatch {
    agr: AgreementRow,
    commitment: Commitment,
    waiting: Option<&'static str>,
}

async fn find_transfer_agreement<H: AppHost>(
    host: &H,
    conversation: &str,
    payload: &eep::EepPayload,
) -> Result<Option<TransferMatch>, String> {
    let filter = serde_json::json!({ "conversation": conversation }).to_string();
    let rows: Vec<AgreementRow> =
        syneroym_roym_core::paging::query_all(host, AGREEMENTS, Some(filter))
            .await
            .map_err(|e| e.to_string())?;
    for agr in rows {
        let formed = syneroym_roym_core::transaction::pair_state(
            agr.counterparty.as_ref(),
            agr.quote_author.as_ref(),
        ) == syneroym_roym_core::transaction::PairState::Complete;
        let mut found: Option<Commitment> = None;
        for commitment in
            agr.terms.commitments.iter().filter(|c| c.kind == CommitmentKind::EepTransfer)
        {
            let Some(value) = commitment.eep.as_ref() else { continue };
            let Ok(eep::CommitmentEep::Transfer(terms)) =
                eep::parse_commitment_eep(commitment.kind, value)
            else {
                continue;
            };
            let matches = match &payload.cause {
                eep::Cause::Transferred { .. } | eep::Cause::Split { endorsement: Some(_), .. } => {
                    payload.eep_id == terms.eep_id
                        && payload.prior.as_deref() == Some(terms.eep_record.as_str())
                        && payload.version == terms.version.saturating_add(1)
                }
                eep::Cause::SplitPart { parent, parent_version, .. } => {
                    payload.eep_id != terms.eep_id
                        && parent == &terms.eep_id
                        && *parent_version == terms.version
                }
                _ => false,
            };
            if matches {
                found = Some(commitment.clone());
                break;
            }
        }
        if let Some(commitment) = found {
            let waiting = (!formed).then_some("the agreement is not formed on this node");
            return Ok(Some(TransferMatch { agr, commitment, waiting }));
        }
    }
    Ok(None)
}

async fn file_transfer_eep_card<H: AppHost>(
    host: &H,
    mut row: CardRow,
    envelope: &str,
    verified: &VerifiedRecord,
    payload: &eep::EepPayload,
    found: TransferMatch,
    now: u64,
    owner: &str,
) -> Result<FileCardResult, String> {
    if let Some(reason) = found.waiting {
        return defer_or_refuse(host, row, envelope, now, reason).await;
    }
    row.verified = true;
    row.data = Some(serde_json::to_value(payload).unwrap_or(Value::Null));
    row.issuer = verified.issuer.clone().into();
    row.record_id = Some(verified.record_id.clone());
    put_bytes(host, EEP_HISTORY, &verified.record_id, envelope.as_bytes()).await?;
    if row.direction == Direction::Incoming {
        match receive(host, envelope).await {
            Err(SiblingError::Transport(_) | SiblingError::BadReply(_)) => {
                app_cards::store_verified_card(host, &row).await?;
                return Ok(filed());
            }
            Err(SiblingError::Refused(_)) | Ok(false) => {
                app_cards::store_verified_card(host, &row).await?;
                return Ok(filed());
            }
            Ok(true) => {}
        }
    }
    let _ = (owner, &found.agr, &found.commitment);
    app_cards::store_verified_card(host, &row).await?;
    Ok(filed())
}
