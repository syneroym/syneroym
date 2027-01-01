//! Rows the issuer stores for a reissue: pending answer, refusal, late mark,
//! done fence and the queued answer sends.

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    eep::transfer::{EepReissueRequestPayload, UsedBy},
    envelope::Response,
    method::Reply,
    record::Envelope,
};

use super::{
    super::{
        limits, records,
        store::{
            self, AnswerOutcome, AnswerRow, ClaimPurpose, ClaimRow, EEPS, LateRow, OUTBOX,
            PendingOutboxRow, PendingReissueRow, PendingRowIndex, RefSigRow, RefusalRow, SendState,
            answer_key, claim_key, late_key, out_key, pending_outbox_key, pending_reissue_key,
            pending_reissue_row_key, refusal_key, row_bytes,
        },
        wire,
    },
    Admitted,
    decide::UsedByChoice,
};

const ANSWER_RETRY_SECS: u64 = 30 * 24 * 60 * 60;

pub(crate) async fn send_answer_again<H: AppHost>(
    host: &H,
    answer: &AnswerRow,
    _request: &EepReissueRequestPayload,
    input: &super::ReissueInput,
    now: u64,
) -> Reply<()> {
    let Some(outcome) = &answer.outcome else {
        return Ok(());
    };
    if outcome.envelopes.is_empty() {
        return Ok(());
    }
    let request_id = Envelope::from_json(&input.request)
        .ok()
        .and_then(|e| e.record_id().ok())
        .unwrap_or_default();
    let row_id = answer_key(&answer.endorsement_id);
    for (n, target) in
        addresses(&answer.reply_to_request, &answer.reply_to_endorsement).into_iter().enumerate()
    {
        let hash = address_hash(target);
        let key = format!("hour:answer:{}:{}", answer.endorsement_id, hash);
        if limits::bump(host, &key, now, 1, limits::Window::Hour).await.is_err() {
            continue;
        }
        queue_deliver(host, &request_id, &outcome.envelopes, target, now, n as u32, &row_id)
            .await?;
    }
    Ok(())
}

pub(crate) fn addresses<'a>(a: &'a str, b: &'a str) -> Vec<&'a str> {
    if a == b { vec![a] } else { vec![a, b] }
}

fn address_hash(addr: &str) -> String {
    syneroym_roym_core::record::content_digest("addr_", &json!({ "a": addr })).unwrap_or_default()
}

pub(crate) async fn queue_deliver<H: AppHost>(
    host: &H,
    request_id: &str,
    envelopes: &[String],
    target: &str,
    now: u64,
    address_number: u32,
    answer_row_id: &str,
) -> Reply<()> {
    let _ = target;
    let chunks: Vec<wire::DeliverChunk> = envelopes
        .chunks(wire::MAX_RECORDS)
        .enumerate()
        .map(|(idx, chunk)| {
            let number = idx + 1;
            let idempotency_key = format!("{request_id}:{now}:{address_number}:{number}");
            let request = json!({
                "method": "obligation.deliver",
                "params": { "answers": request_id, "records": chunk },
            })
            .to_string();
            wire::DeliverChunk {
                number,
                idempotency_key,
                out: store::OutRow {
                    target: target.to_string(),
                    method: "obligation.deliver".to_string(),
                    request,
                    retry_until_secs: now.saturating_add(ANSWER_RETRY_SECS),
                    deposit_first: true,
                },
            }
        })
        .collect();
    let mut rows = Vec::new();
    for chunk in &chunks {
        let send_key =
            store::delivery_send_key("anssend", answer_row_id, now, address_number, chunk.number);
        let pending = PendingOutboxRow {
            collection: EEPS.to_string(),
            answer_row_id: send_key.clone(),
            created_at_secs: now,
        };
        store::put_row(host, OUTBOX, &pending_outbox_key(&chunk.idempotency_key), &pending)
            .await
            .map_err(Response::internal_error)?;
        let send = SendState::new(chunk.idempotency_key.clone());
        rows.push((send_key, row_bytes(&send).map_err(Response::internal_error)?));
        rows.push((
            out_key(&chunk.idempotency_key),
            row_bytes(&chunk.out).map_err(Response::internal_error)?,
        ));
    }
    let _ = store::create_rows(host, EEPS, rows).await.map_err(Response::internal_error)?;
    Ok(())
}

pub(crate) async fn find_answer_for_endorsement<H: AppHost>(
    host: &H,
    a: &Admitted,
) -> Reply<Option<AnswerRow>> {
    store::get_row::<H, AnswerRow>(host, EEPS, &answer_key(&a.endorsement_v.record_id))
        .await
        .map_err(Response::internal_error)
}

pub(crate) async fn store_late<H: AppHost>(host: &H, a: &Admitted, now: u64) -> Reply<()> {
    let row = LateRow {
        kind: "late".into(),
        request_record_id: a.request_v.record_id.clone(),
        request_envelope: a.request_text.clone(),
        version_envelope: a.version_text.clone(),
        endorsement_envelope: a.endorsement_text.clone(),
        endorsement_id: a.endorsement_v.record_id.clone(),
        eep_id: a.endorsement.eep_id.clone(),
        version: a.endorsement.version,
        eep_record: a.endorsement.eep_record.clone(),
        reply_to_request: a.request.reply_to.clone(),
        reply_to_endorsement: a.endorsement.reply_to.clone(),
        arrived_at_secs: a.arrived_at_secs,
        created_at_secs: now,
    };
    let key = late_key(&row.endorsement_id);
    let bytes = row_bytes(&row).map_err(Response::internal_error)?;
    let _ = store::create_rows(host, EEPS, vec![(key, bytes)])
        .await
        .map_err(Response::internal_error)?;
    Ok(())
}

pub(crate) async fn store_refusal_row<H: AppHost>(
    host: &H,
    a: &Admitted,
    reason: syneroym_roym_core::eep::transfer::RefusalReason,
    used_by: UsedByChoice,
    now: u64,
) -> Reply<()> {
    let used_by = build_used_by(host, &used_by).await?;
    let row = RefusalRow {
        kind: "refusal".into(),
        eep_id: a.endorsement.eep_id.clone(),
        version: a.endorsement.version,
        eep_record: a.endorsement.eep_record.clone(),
        holder_did: a.endorsement.from_did.clone(),
        reason: reason.as_str().to_string(),
        used_by,
        endorsement: None,
        reply_to_request: a.request.reply_to.clone(),
        reply_to_endorsement: a.endorsement.reply_to.clone(),
        arrived_at_secs: a.arrived_at_secs,
        created_at_secs: now,
    };
    let key = refusal_key(&a.endorsement.eep_id, a.endorsement.version);
    let bytes = row_bytes(&row).map_err(Response::internal_error)?;
    let _ = store::create_rows(host, EEPS, vec![(key, bytes)])
        .await
        .map_err(Response::internal_error)?;
    Ok(())
}

pub(crate) async fn store_answer_refusal<H: AppHost>(
    host: &H,
    a: &Admitted,
    reason: syneroym_roym_core::eep::transfer::RefusalReason,
    used_by: UsedByChoice,
    now: u64,
) -> Reply<()> {
    let used_by = build_used_by(host, &used_by).await?;
    let key = answer_key(&a.endorsement_v.record_id);
    if store::get_row::<H, AnswerRow>(host, EEPS, &key)
        .await
        .map_err(Response::internal_error)?
        .is_some()
    {
        return Ok(());
    }
    let row = AnswerRow {
        kind: "answer".into(),
        endorsement_id: a.endorsement_v.record_id.clone(),
        eep_id: a.endorsement.eep_id.clone(),
        version: a.endorsement.version,
        eep_record: a.endorsement.eep_record.clone(),
        reply_to_request: a.request.reply_to.clone(),
        reply_to_endorsement: a.endorsement.reply_to.clone(),
        arrived_at_secs: a.arrived_at_secs,
        created_at_secs: now,
        outcome: Some(AnswerOutcome {
            kind: "pending-refusal".to_string(),
            record_id: String::new(),
            reason: Some(reason.as_str().to_string()),
            envelopes: Vec::new(),
        }),
        pending_used_by: used_by,
        endorsement_envelope: a.endorsement_text.clone(),
    };
    let bytes = row_bytes(&row).map_err(Response::internal_error)?;
    let _ = store::create_rows(host, EEPS, vec![(key, bytes)])
        .await
        .map_err(Response::internal_error)?;
    Ok(())
}

async fn build_used_by<H: AppHost>(
    host: &H,
    choice: &UsedByChoice,
) -> Reply<Option<serde_json::Value>> {
    let _ = host;
    let used = match choice {
        UsedByChoice::None => None,
        UsedByChoice::DoubleSpend { endorsement_id } => Some(
            serde_json::to_value(UsedBy::Endorsement {
                envelope: String::new(),
                refusals: Vec::new(),
                reissue: endorsement_id.clone(),
            })
            .map_err(|e| Response::internal_error(e.to_string()))?,
        ),
        UsedByChoice::NextVersion { record_id } => Some(
            serde_json::to_value(UsedBy::NextVersion { version: record_id.clone() })
                .map_err(|e| Response::internal_error(e.to_string()))?,
        ),
        UsedByChoice::Agreement { agreement } => Some(
            serde_json::to_value(UsedBy::Agreement { agreement: agreement.clone() })
                .map_err(|e| Response::internal_error(e.to_string()))?,
        ),
    };
    Ok(used)
}

pub(crate) async fn store_pending_reissue<H: AppHost>(
    host: &H,
    a: &Admitted,
    round: u32,
    now: u64,
) -> Reply<bool> {
    let endorsement_id = a.endorsement_v.record_id.clone();
    let row_key = pending_reissue_row_key(&endorsement_id);
    let index_key = pending_reissue_key(&endorsement_id);
    store::put_row(host, OUTBOX, &index_key, &PendingRowIndex { row_id: row_key.clone() })
        .await
        .map_err(Response::internal_error)?;
    let pending = PendingReissueRow {
        kind: "pendreissue".into(),
        request_record_id: a.request_v.record_id.clone(),
        request_envelope: a.request_text.clone(),
        version_envelope: a.version_text.clone(),
        endorsement_envelope: a.endorsement_text.clone(),
        endorsement_id: endorsement_id.clone(),
        eep_id: a.endorsement.eep_id.clone(),
        version: a.endorsement.version,
        eep_record: a.endorsement.eep_record.clone(),
        round,
        part_minor: a.endorsement.part_minor,
        reply_to_request: a.request.reply_to.clone(),
        reply_to_endorsement: a.endorsement.reply_to.clone(),
        arrived_at_secs: a.arrived_at_secs,
        created_at_secs: now,
    };
    let answer = AnswerRow {
        kind: "answer".into(),
        endorsement_id: endorsement_id.clone(),
        eep_id: a.endorsement.eep_id.clone(),
        version: a.endorsement.version,
        eep_record: a.endorsement.eep_record.clone(),
        reply_to_request: a.request.reply_to.clone(),
        reply_to_endorsement: a.endorsement.reply_to.clone(),
        arrived_at_secs: a.arrived_at_secs,
        created_at_secs: now,
        outcome: Some(AnswerOutcome {
            kind: "pending-reissue".to_string(),
            record_id: String::new(),
            reason: None,
            envelopes: Vec::new(),
        }),
        pending_used_by: None,
        endorsement_envelope: a.endorsement_text.clone(),
    };
    let claim_row = ClaimRow {
        agreement: a.request_v.record_id.clone(),
        commitment_id: "reissue".to_string(),
        quote_expires_at_secs: a.endorsement.valid_until_secs,
        created_at_secs: now,
        purpose: ClaimPurpose::Transfer,
    };
    let rows = vec![
        (
            claim_key(&a.endorsement.eep_id, a.endorsement.version, round),
            row_bytes(&claim_row).map_err(Response::internal_error)?,
        ),
        (answer_key(&endorsement_id), row_bytes(&answer).map_err(Response::internal_error)?),
        (row_key, row_bytes(&pending).map_err(Response::internal_error)?),
    ];
    let clash = store::create_rows(host, EEPS, rows).await.map_err(Response::internal_error)?;
    if clash.is_some() {
        let _ = store::delete_row(host, OUTBOX, &index_key).await;
        return Ok(false);
    }
    Ok(true)
}
