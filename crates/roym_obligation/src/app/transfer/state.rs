//! `obligation.transfer-state`: what the deal reads about one commitment.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    eep::transfer::EepEndorsementPayload,
    envelope::Response,
    method::{
        Reply,
        obligation::{
            EndorsementView, LockWord, TransferAnswer, TransferStateInput, TransferStateOutput,
        },
    },
    paging,
    record::Envelope,
};

use super::{
    super::store::{
        self, HELD, LockAnswerRow, LockFreeRow, LockUse, OwnRequestRow, StoredAnswer, TakeRow,
        ask_key, lockanswer_key, lockuse_key,
    },
    lock::locks_for_commitment,
};

pub(crate) async fn transfer_state<H: AppHost>(
    host: &H,
    input: TransferStateInput,
) -> Reply<TransferStateOutput> {
    if let Some(take) = find_take(host, &input.agreement, &input.commitment_id).await? {
        return Ok(take_state(&take));
    }
    let locks = locks_for_commitment(host, &input.agreement, &input.commitment_id).await?;
    let Some((eep_id, version, round, _)) = locks.into_iter().max_by_key(|(_, _, round, _)| *round)
    else {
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
    let (lock_word, endorsement, endorsement_id) = match &lockuse {
        None => (LockWord::Held, None, None),
        Some(LockUse::Freed { .. }) => (LockWord::Freed, None, None),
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
                Some(record_id.clone()),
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
    let (asked_at_secs, issuer_got_it_at_secs) = match &endorsement_id {
        Some(id) => {
            let ask = store::get_row::<H, OwnRequestRow>(host, HELD, &ask_key(id))
                .await
                .map_err(Response::internal_error)?;
            let asked = ask.as_ref().map(|row| {
                Envelope::from_json(&row.request_envelope)
                    .map_or(row.created_at_secs, |e| e.issued_at_secs)
            });
            let got = ask.as_ref().and_then(|row| {
                (row.send.state == "delivered").then_some(row.send.last_read_at_secs)
            });
            (asked, got)
        }
        None => (None, None),
    };
    Ok(TransferStateOutput {
        lock: lock_word,
        endorsement,
        answer,
        asked_at_secs,
        issuer_got_it_at_secs,
    })
}

fn take_state(take: &TakeRow) -> TransferStateOutput {
    let endorsement = Envelope::from_json(&take.endorsement_envelope).ok().and_then(|env| {
        let record_id = env.record_id().ok()?;
        let p: EepEndorsementPayload = serde_json::from_value(env.payload).ok()?;
        Some(EndorsementView {
            envelope: take.endorsement_envelope.clone(),
            record_id,
            issued_at_secs: env.issued_at_secs,
            valid_until_secs: p.valid_until_secs,
            after_refusals: p.after_refusals,
            part_minor: p.part_minor,
        })
    });
    let answer = take.answer.as_ref().map(answer_view);
    let asked_at_secs = Envelope::from_json(&take.request_envelope).ok().map(|e| e.issued_at_secs);
    let issuer_got_it_at_secs =
        (take.send.state == "delivered").then_some(take.send.last_read_at_secs);
    TransferStateOutput {
        lock: LockWord::None,
        endorsement,
        answer,
        asked_at_secs,
        issuer_got_it_at_secs,
    }
}

fn answer_view(a: &StoredAnswer) -> TransferAnswer {
    if a.kind == "refused" {
        TransferAnswer::Refused {
            record_id: a.record_id.clone(),
            reason: a.reason.clone().unwrap_or_default(),
            envelope: a.envelopes.first().cloned().unwrap_or_default(),
        }
    } else {
        TransferAnswer::Reissued { record_id: a.record_id.clone(), envelopes: a.envelopes.clone() }
    }
}

async fn find_take<H: AppHost>(
    host: &H,
    agreement: &str,
    commitment_id: &str,
) -> Reply<Option<TakeRow>> {
    let rows: Vec<TakeRow> = paging::filter_map(host, HELD, None, |r| {
        if !r.id.starts_with("take:") {
            return None;
        }
        let row: TakeRow = serde_json::from_slice(&r.payload).ok()?;
        (row.agreement == agreement && row.commitment_id == commitment_id).then_some(row)
    })
    .await
    .map_err(Response::internal_error)?;
    Ok(rows.into_iter().next())
}
