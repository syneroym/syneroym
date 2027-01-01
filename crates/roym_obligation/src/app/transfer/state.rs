//! `obligation.transfer-state`: what the deal reads about one commitment.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    envelope::Response,
    method::{
        Reply,
        obligation::{
            EndorsementView, LockWord, TransferAnswer, TransferStateInput, TransferStateOutput,
        },
    },
};

use super::{
    super::store::{
        self, AnswerRow, HELD, LockAnswerRow, LockFreeRow, LockUse, answer_key, lockanswer_key,
        lockuse_key,
    },
    lock::locks_for_commitment,
};

pub(crate) async fn transfer_state<H: AppHost>(
    host: &H,
    input: TransferStateInput,
) -> Reply<TransferStateOutput> {
    let locks = locks_for_commitment(host, &input.agreement, &input.commitment_id).await?;
    let Some((eep_id, version, round, _)) = locks.into_iter().last() else {
        return Ok(TransferStateOutput {
            lock: LockWord::None,
            endorsement: None,
            answer: None,
            asked_at_secs: None,
            issuer_got_it_at_secs: None,
        });
    };
    let lockuse = store::get_row::<H, LockUse>(host, HELD, &lockuse_key(&eep_id, version, round))
        .await
        .map_err(Response::internal_error)?;
    let freed_after =
        store::get_row::<H, LockFreeRow>(host, HELD, &store::lockfree_key(&eep_id, version, round))
            .await
            .map_err(Response::internal_error)?
            .is_some();
    let (lock_word, endorsement) = match &lockuse {
        None => (LockWord::Held, None),
        Some(LockUse::Freed { .. }) => (LockWord::Freed, None),
        Some(LockUse::Endorsed {
            envelope,
            record_id,
            issued_at_secs,
            valid_until_secs,
            after_refusals,
            part_minor,
        }) => {
            let word = if freed_after { LockWord::Freed } else { LockWord::Endorsed };
            (
                word,
                Some(EndorsementView {
                    envelope: envelope.clone(),
                    record_id: record_id.clone(),
                    issued_at_secs: *issued_at_secs,
                    valid_until_secs: *valid_until_secs,
                    after_refusals: after_refusals.clone(),
                    part_minor: *part_minor,
                }),
            )
        }
    };
    let answer =
        store::get_row::<H, LockAnswerRow>(host, HELD, &lockanswer_key(&eep_id, version, round))
            .await
            .map_err(Response::internal_error)?
            .map(|row| {
                if row.kind == "refusal" {
                    TransferAnswer::Refused {
                        record_id: row.record_id,
                        reason: row.reason.unwrap_or_default(),
                        envelope: row.envelope,
                    }
                } else {
                    TransferAnswer::Reissued { record_id: row.record_id, envelopes: row.envelopes }
                }
            });
    let endorsement_id = endorsement.as_ref().map(|e| e.record_id.clone());
    let asked_at_secs = match &endorsement_id {
        Some(id) => store::get_row::<H, store::OwnRequestRow>(host, HELD, &store::ask_key(id))
            .await
            .map_err(Response::internal_error)?
            .map(|row| row.created_at_secs),
        None => None,
    };
    let issuer_got_it_at_secs = match &endorsement_id {
        Some(id) => store::get_row::<H, AnswerRow>(host, HELD, &answer_key(id))
            .await
            .map_err(Response::internal_error)?
            .map(|row| row.created_at_secs),
        None => None,
    };
    Ok(TransferStateOutput {
        lock: lock_word,
        endorsement,
        answer,
        asked_at_secs,
        issuer_got_it_at_secs,
    })
}
