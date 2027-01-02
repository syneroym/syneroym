//! Late marks, refusals and the waiting sends of a version refusal.

use std::collections::{HashMap, HashSet};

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
    let answers: HashSet<String> =
        paging::filter_map(host, EEPS, Some(json!({ "kind": "answer" }).to_string()), |r| {
            Some(r.id)
        })
        .await
        .map_err(Response::internal_error)?
        .into_iter()
        .collect();
    enum LateWork {
        Delete(String),
        Answer(String, String, Box<LateRow>),
    }
    let mut work = Vec::new();
    let mut left: HashMap<(String, u32), u64> = HashMap::new();
    for (id, late) in lates {
        let ans_key = answer_key(&late.endorsement_id);
        if answers.contains(&ans_key) {
            work.push(LateWork::Delete(id));
            continue;
        }
        if now < late.created_at_secs.saturating_add(LATE_REQUEST_WAIT_SECS) {
            continue;
        }
        let key = (late.eep_id.clone(), late.version);
        let available = match left.get(&key) {
            Some(value) => *value,
            None => {
                let value = limits::refusal_day_left(host, &late.eep_id, late.version, now).await?;
                left.insert(key.clone(), value);
                value
            }
        };
        if available == 0 {
            continue;
        }
        left.insert(key, available - 1);
        work.push(LateWork::Answer(id, ans_key, Box::new(late)));
    }
    let more = work.len() > MAX_STEP_ROWS;
    for item in work.into_iter().take(MAX_STEP_ROWS) {
        match item {
            LateWork::Delete(id) => {
                store::delete_row(host, EEPS, &id).await.map_err(Response::internal_error)?;
            }
            LateWork::Answer(id, ans_key, late) => {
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
        }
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
    let sigs: HashSet<String> =
        paging::filter_map(host, EEPS, Some(json!({ "kind": "refsig" }).to_string()), |r| {
            Some(r.id)
        })
        .await
        .map_err(Response::internal_error)?
        .into_iter()
        .collect();
    let work: Vec<_> = rows.into_iter().filter(|(id, _)| !sigs.contains(&refsig_key(id))).collect();
    if work.is_empty() {
        return Ok(StepOutcome::default());
    }
    let more = work.len() > MAX_STEP_ROWS;
    let mut errors = 0u32;
    let me = signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    for (id, row) in work.into_iter().take(MAX_STEP_ROWS) {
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
    let sigs: HashMap<String, RefSigRow> =
        paging::filter_map(host, EEPS, Some(json!({ "kind": "refsig" }).to_string()), |r| {
            Some((r.id, serde_json::from_slice::<RefSigRow>(&r.payload).ok()?))
        })
        .await
        .map_err(Response::internal_error)?
        .into_iter()
        .collect();
    let mut errors = 0u32;
    let mut work = Vec::new();
    for (id, row) in answers {
        if sigs.contains_key(&refsig_key(&id)) {
            work.push((id, row, true));
            continue;
        }
        if parse_endorsement(&row.endorsement_envelope).is_err() {
            errors += 1;
            continue;
        }
        work.push((id, row, false));
    }
    let more = work.len() > MAX_STEP_ROWS;
    let me = signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    for (id, row, signed) in work.into_iter().take(MAX_STEP_ROWS) {
        if signed {
            if let Some(sig) = sigs.get(&refsig_key(&id))
                && row.outcome.as_ref().is_some_and(|o| o.kind == "pending-refusal")
            {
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
        if sign_answer_refusal(host, &id, row, &me, now).await? {
            errors += 1;
        }
    }
    Ok(StepOutcome { more, errors })
}

async fn sign_answer_refusal<H: AppHost>(
    host: &H,
    id: &str,
    row: AnswerRow,
    me: &str,
    now: u64,
) -> Reply<bool> {
    let Ok(endorsement) = parse_endorsement(&row.endorsement_envelope) else {
        return Ok(true);
    };
    let outcome = row.outcome.as_ref();
    let reason = parse_reason(outcome.and_then(|o| o.reason.as_deref()).unwrap_or(""));
    let payload = EepReissueRefusalPayload {
        eep_id: row.eep_id.clone(),
        version: row.version,
        eep_record: row.eep_record.clone(),
        issuer_did: me.to_string(),
        holder_did: endorsement.from_did.clone(),
        endorsement: Some(row.endorsement_id.clone()),
        reason,
        used_by: row.pending_used_by.clone().and_then(|v| serde_json::from_value(v).ok()),
    };
    let Ok(envelope) = records::sign_reissue_refusal(host, &payload).await else {
        return Ok(true);
    };
    let Ok(verified) = verify_signed(&envelope) else {
        return Ok(true);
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
    rows_to_write.push((refsig_key(id), row_bytes(&sig).map_err(Response::internal_error)?));
    let clash =
        store::create_rows(host, EEPS, rows_to_write).await.map_err(Response::internal_error)?;
    if clash.is_some() {
        delete_pending_keys(host, &pending_keys).await;
        return Ok(false);
    }
    let mut answer = row;
    answer.outcome = Some(AnswerOutcome {
        kind: "refused".to_string(),
        record_id: verified.record_id.clone(),
        reason: Some(reason.as_str().to_string()),
        envelopes: vec![envelope],
    });
    store::put_row(host, EEPS, id, &answer).await.map_err(Response::internal_error)?;
    Ok(false)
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
    let sigs: HashMap<String, RefSigRow> =
        paging::filter_map(host, EEPS, Some(json!({ "kind": "refsig" }).to_string()), |r| {
            Some((r.id, serde_json::from_slice::<RefSigRow>(&r.payload).ok()?))
        })
        .await
        .map_err(Response::internal_error)?
        .into_iter()
        .collect();
    let mut work = Vec::new();
    for (id, wait) in waits {
        let r_key = refusal_key(&wait.eep_id, wait.version);
        if let Some(sig) = sigs.get(&refsig_key(&r_key)) {
            work.push((id, wait, sig.envelope.clone()));
        }
    }
    let more = work.len() > MAX_STEP_ROWS;
    for (id, wait, envelope) in work.into_iter().take(MAX_STEP_ROWS) {
        let request_id = wait.request_record_id.clone();
        for (number, address) in two_addresses(&wait.reply_to_request, &wait.reply_to_endorsement) {
            if !take_answer_hour(host, &wait.endorsement_id, address, now).await? {
                continue;
            }
            let target =
                Target { number, address: address.to_string(), envelopes: vec![envelope.clone()] };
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
