//! Late marks, refusals and the waiting sends of a version refusal.

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    eep::transfer::{EepReissueRefusalPayload, LATE_REQUEST_WAIT_SECS, RefusalReason},
    envelope::Response,
    method::Reply,
    paging, signing,
};

use super::{MAX_STEP_ROWS, StepOutcome, parse_endorsement};
use crate::app::{
    limits, records,
    reissue::rows::{
        Target, delete_pending_keys, prepare_deliveries, queue_deliver_with, take_answer_hour,
        two_addresses,
    },
    store::{
        self, AnswerOutcome, AnswerRow, EEPS, LateRow, RefSigRow, RefusalRow, RefusalWaitRow,
        answer_key, refsig_key, refusal_key, row_bytes,
    },
    transfer::verify_signed,
};

pub(super) async fn process_late<H: AppHost>(host: &H, now: u64) -> Reply<StepOutcome> {
    let filter = Some(json!({ "kind": "late" }).to_string());
    let lates: Vec<(String, LateRow)> = paging::filter_map(host, EEPS, filter, |r| {
        if !r.id.starts_with("late:") {
            return None;
        }
        Some((r.id, serde_json::from_slice(&r.payload).ok()?))
    })
    .await
    .map_err(Response::internal_error)?;
    let more = lates.len() > MAX_STEP_ROWS;
    for (id, late) in lates.into_iter().take(MAX_STEP_ROWS) {
        let ans_key = answer_key(&late.endorsement_id);
        if store::get_row::<H, AnswerRow>(host, EEPS, &ans_key)
            .await
            .map_err(Response::internal_error)?
            .is_some()
        {
            store::delete_row(host, EEPS, &id).await.map_err(Response::internal_error)?;
            continue;
        }
        if now < late.created_at_secs.saturating_add(LATE_REQUEST_WAIT_SECS) {
            continue;
        }
        if limits::take_refusal_day(host, &late.eep_id, late.version, now).await.is_err() {
            continue;
        }
        let answer = AnswerRow {
            kind: "answer".into(),
            request_record_id: late.request_record_id.clone(),
            endorsement_id: late.endorsement_id.clone(),
            eep_id: late.eep_id.clone(),
            version: late.version,
            eep_record: late.eep_record.clone(),
            reply_to_request: late.reply_to_request.clone(),
            reply_to_endorsement: late.reply_to_endorsement.clone(),
            arrived_at_secs: late.arrived_at_secs,
            created_at_secs: now,
            outcome: Some(AnswerOutcome {
                kind: "pending-refusal".to_string(),
                record_id: String::new(),
                reason: Some(RefusalReason::EepExpired.as_str().to_string()),
                envelopes: Vec::new(),
            }),
            pending_used_by: None,
            endorsement_envelope: late.endorsement_envelope.clone(),
        };
        let bytes = row_bytes(&answer).map_err(Response::internal_error)?;
        store::create_rows(host, EEPS, vec![(ans_key, bytes)])
            .await
            .map_err(Response::internal_error)?;
        store::delete_row(host, EEPS, &id).await.map_err(Response::internal_error)?;
    }
    Ok(StepOutcome { more, errors: 0 })
}

pub(super) async fn process_refusals<H: AppHost>(host: &H, now: u64) -> Reply<StepOutcome> {
    let mut total = StepOutcome::default();
    total.add(sign_version_refusals(host, now).await?);
    total.add(sign_answer_refusals(host, now).await?);
    Ok(total)
}

async fn sign_version_refusals<H: AppHost>(host: &H, _now: u64) -> Reply<StepOutcome> {
    let filter = Some(json!({ "kind": "refusal" }).to_string());
    let rows: Vec<(String, RefusalRow)> = paging::filter_map(host, EEPS, filter, |r| {
        if !r.id.starts_with("refusal:") {
            return None;
        }
        Some((r.id, serde_json::from_slice(&r.payload).ok()?))
    })
    .await
    .map_err(Response::internal_error)?;
    if rows.is_empty() {
        return Ok(StepOutcome::default());
    }
    let more = rows.len() > MAX_STEP_ROWS;
    let mut errors = 0u32;
    let me = signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    for (id, row) in rows.into_iter().take(MAX_STEP_ROWS) {
        if store::get_row::<H, RefSigRow>(host, EEPS, &refsig_key(&id))
            .await
            .map_err(Response::internal_error)?
            .is_some()
        {
            continue;
        }
        let reason = parse_reason(&row.reason);
        let payload = EepReissueRefusalPayload {
            eep_id: row.eep_id.clone(),
            version: row.version,
            eep_record: row.eep_record.clone(),
            issuer_did: me.clone(),
            holder_did: row.holder_did.clone(),
            endorsement: row.endorsement.clone(),
            reason,
            used_by: row.used_by.clone().and_then(|v| serde_json::from_value(v).ok()),
        };
        let Ok(envelope) = records::sign_reissue_refusal(host, &payload).await else {
            errors += 1;
            continue;
        };
        let Ok(verified) = verify_signed(&envelope) else {
            errors += 1;
            continue;
        };
        let sig = RefSigRow {
            kind: "refsig".into(),
            envelope: envelope.clone(),
            record_id: verified.record_id.clone(),
            reason: row.reason.clone(),
            eep_id: row.eep_id.clone(),
            version: row.version,
            eep_record: row.eep_record.clone(),
            holder_did: row.holder_did.clone(),
            endorsement: row.endorsement.clone(),
        };
        store::create_rows(
            host,
            EEPS,
            vec![(refsig_key(&id), row_bytes(&sig).map_err(Response::internal_error)?)],
        )
        .await
        .map_err(Response::internal_error)?;
    }
    Ok(StepOutcome { more, errors })
}

async fn sign_answer_refusals<H: AppHost>(host: &H, now: u64) -> Reply<StepOutcome> {
    let filter = Some(json!({ "kind": "answer" }).to_string());
    let answers: Vec<(String, AnswerRow)> = paging::filter_map(host, EEPS, filter, |r| {
        if !r.id.starts_with("answer:") {
            return None;
        }
        let row: AnswerRow = serde_json::from_slice(&r.payload).ok()?;
        row.outcome.as_ref().is_some_and(|o| o.kind == "pending-refusal").then_some((r.id, row))
    })
    .await
    .map_err(Response::internal_error)?;
    if answers.is_empty() {
        return Ok(StepOutcome::default());
    }
    let more = answers.len() > MAX_STEP_ROWS;
    let mut errors = 0u32;
    let me = signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    for (id, row) in answers.into_iter().take(MAX_STEP_ROWS) {
        if let Some(sig) = store::get_row::<H, RefSigRow>(host, EEPS, &refsig_key(&id))
            .await
            .map_err(Response::internal_error)?
        {
            if row.outcome.as_ref().is_some_and(|o| o.kind == "pending-refusal") {
                let mut answer = row;
                answer.outcome = Some(AnswerOutcome {
                    kind: "refused".to_string(),
                    record_id: sig.record_id.clone(),
                    reason: Some(sig.reason.clone()),
                    envelopes: vec![sig.envelope.clone()],
                });
                store::put_row(host, EEPS, &id, &answer).await.map_err(Response::internal_error)?;
            }
            continue;
        }
        let Ok(endorsement) = parse_endorsement(&row.endorsement_envelope) else {
            errors += 1;
            continue;
        };
        let outcome = row.outcome.as_ref();
        let reason = parse_reason(outcome.and_then(|o| o.reason.as_deref()).unwrap_or(""));
        let payload = EepReissueRefusalPayload {
            eep_id: row.eep_id.clone(),
            version: row.version,
            eep_record: row.eep_record.clone(),
            issuer_did: me.clone(),
            holder_did: endorsement.from_did.clone(),
            endorsement: Some(row.endorsement_id.clone()),
            reason,
            used_by: row.pending_used_by.clone().and_then(|v| serde_json::from_value(v).ok()),
        };
        let Ok(envelope) = records::sign_reissue_refusal(host, &payload).await else {
            errors += 1;
            continue;
        };
        let Ok(verified) = verify_signed(&envelope) else {
            errors += 1;
            continue;
        };
        let sig = RefSigRow {
            kind: "refsig".into(),
            envelope: envelope.clone(),
            record_id: verified.record_id.clone(),
            reason: reason.as_str().to_string(),
            eep_id: row.eep_id.clone(),
            version: row.version,
            eep_record: row.eep_record.clone(),
            holder_did: endorsement.from_did.clone(),
            endorsement: Some(row.endorsement_id.clone()),
        };
        let targets: Vec<Target> = two_addresses(&row.reply_to_request, &row.reply_to_endorsement)
            .into_iter()
            .map(|(number, address)| Target {
                number,
                address: address.to_string(),
                envelopes: vec![envelope.clone()],
            })
            .collect();
        let (deliveries, pending_keys) =
            prepare_deliveries(host, &row.request_id(), &targets, now).await?;
        let mut rows_to_write = deliveries;
        rows_to_write.push((refsig_key(&id), row_bytes(&sig).map_err(Response::internal_error)?));
        let clash = store::create_rows(host, EEPS, rows_to_write)
            .await
            .map_err(Response::internal_error)?;
        if clash.is_some() {
            delete_pending_keys(host, &pending_keys).await;
            continue;
        }
        let mut answer = row;
        answer.outcome = Some(AnswerOutcome {
            kind: "refused".to_string(),
            record_id: verified.record_id.clone(),
            reason: Some(reason.as_str().to_string()),
            envelopes: vec![envelope],
        });
        store::put_row(host, EEPS, &id, &answer).await.map_err(Response::internal_error)?;
    }
    Ok(StepOutcome { more, errors })
}

impl AnswerRow {
    fn request_id(&self) -> String {
        self.request_record_id.clone()
    }
}

pub(super) async fn process_waits<H: AppHost>(host: &H, now: u64) -> Reply<StepOutcome> {
    let filter = Some(json!({ "kind": "refusalwait" }).to_string());
    let waits: Vec<(String, RefusalWaitRow)> = paging::filter_map(host, EEPS, filter, |r| {
        if !r.id.starts_with("refusalwait:") {
            return None;
        }
        Some((r.id, serde_json::from_slice(&r.payload).ok()?))
    })
    .await
    .map_err(Response::internal_error)?;
    let more = waits.len() > MAX_STEP_ROWS;
    for (id, wait) in waits.into_iter().take(MAX_STEP_ROWS) {
        let r_key = refusal_key(&wait.eep_id, wait.version);
        let Some(sig) = store::get_row::<H, RefSigRow>(host, EEPS, &refsig_key(&r_key))
            .await
            .map_err(Response::internal_error)?
        else {
            continue;
        };
        let request_id = wait.request_record_id.clone();
        for (number, address) in two_addresses(&wait.reply_to_request, &wait.reply_to_endorsement) {
            if !take_answer_hour(host, &wait.endorsement_id, address, now).await? {
                continue;
            }
            let target = Target {
                number,
                address: address.to_string(),
                envelopes: vec![sig.envelope.clone()],
            };
            queue_deliver_with(host, &request_id, &[target], now).await?;
        }
        store::delete_row(host, EEPS, &id).await.map_err(Response::internal_error)?;
    }
    Ok(StepOutcome { more, errors: 0 })
}

fn parse_reason(s: &str) -> RefusalReason {
    match s {
        "double-spend" => RefusalReason::DoubleSpend,
        "eep-claimed" => RefusalReason::EepClaimed,
        "eep-expired" => RefusalReason::EepExpired,
        "eep-not-transferable" => RefusalReason::EepNotTransferable,
        "endorsement-ended" => RefusalReason::EndorsementEnded,
        _ => RefusalReason::VersionUnknown,
    }
}
