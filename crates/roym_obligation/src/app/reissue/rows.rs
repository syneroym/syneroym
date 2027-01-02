//! Rows the issuer stores for a reissue: pending answer, refusal, late mark,
//! done fence and the queued answer sends.

use serde_json::{Value, json};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    eep::{
        self, Cause, EepPayload,
        transfer::{RefusalReason, UsedBy},
    },
    envelope::Response,
    method::Reply,
    record::{self, Envelope},
};

use super::{
    super::{
        limits,
        store::{
            self, AnswerOutcome, AnswerRow, ClaimPurpose, ClaimRow, EEPS, LateRow, OUTBOX,
            PendingOutboxRow, PendingReissueRow, PendingRowIndex, RefSigRow, RefusalRow,
            RefusalWaitRow, SendState, VersionRow, answer_key, claim_key, late_key, out_key,
            pending_outbox_key, pending_reissue_key, pending_reissue_row_key, refsig_key,
            refusal_key, refusalwait_key, row_bytes, version_key,
        },
        wire,
    },
    Admitted,
    decide::UsedByChoice,
};

pub(crate) const ANSWER_RETRY_SECS: u64 = 30 * 24 * 60 * 60;

/// One prepared delivery target: address number, target address, envelopes.
pub(crate) struct Target {
    pub(crate) number: u32,
    pub(crate) address: String,
    pub(crate) envelopes: Vec<String>,
}

/// Builds and indexes the deliver calls for one or more targets. The caller
/// must write the returned rows in the same `create` as its fence rows; on
/// failure it deletes the returned pending keys.
pub(crate) async fn prepare_deliveries<H: AppHost>(
    host: &H,
    request_id: &str,
    targets: &[Target],
    now: u64,
) -> Reply<(Vec<(String, Vec<u8>)>, Vec<String>)> {
    let mut rows = Vec::new();
    let mut pending_keys = Vec::new();
    for target in targets {
        let chunks = wire::deliver_chunks(
            request_id,
            &target.envelopes,
            &target.address,
            ANSWER_RETRY_SECS,
            now,
        );
        for chunk in chunks {
            let key = format!("{request_id}:{now}:{}:{}", target.number, chunk.number);
            let chunk = wire::DeliverChunk { idempotency_key: key, ..chunk };
            let send_id =
                store::delivery_send_key("anssend", request_id, now, target.number, chunk.number);
            let pending_key = pending_outbox_key(&chunk.idempotency_key);
            let pending = PendingOutboxRow {
                collection: EEPS.to_string(),
                answer_row_id: send_id.clone(),
                created_at_secs: now,
            };
            store::put_row(host, OUTBOX, &pending_key, &pending)
                .await
                .map_err(Response::internal_error)?;
            pending_keys.push(pending_key);
            let send = SendState::new(chunk.idempotency_key.clone());
            rows.push((
                send_id,
                store::send_row_bytes(&send, "anssend", now)
                    .map_err(|e| Response::internal_error(e.to_string()))?,
            ));
            rows.push((
                out_key(&chunk.idempotency_key),
                row_bytes(&chunk.out).map_err(Response::internal_error)?,
            ));
        }
    }
    Ok((rows, pending_keys))
}

pub(crate) async fn delete_pending_keys<H: AppHost>(host: &H, keys: &[String]) {
    for key in keys {
        let Some(idempotency_key) = key.strip_prefix("pending:") else {
            continue;
        };
        let out_exists = store::get_row::<H, store::OutRow>(host, EEPS, &out_key(idempotency_key))
            .await
            .ok()
            .flatten()
            .is_some();
        if !out_exists {
            let _ = store::delete_row(host, OUTBOX, key).await;
        }
    }
}

/// Queues the delivery rows right away (after their fence already exists).
pub(crate) async fn queue_deliver_with<H: AppHost>(
    host: &H,
    request_id: &str,
    targets: &[Target],
    now: u64,
) -> Reply<()> {
    let (rows, pending) = prepare_deliveries(host, request_id, targets, now).await?;
    let clash = store::create_rows(host, EEPS, rows).await.map_err(Response::internal_error)?;
    if clash.is_some() {
        delete_pending_keys(host, &pending).await;
    }
    Ok(())
}

/// The request's address is address 0 and the endorsement's address is
/// address 1 when it differs.
pub(crate) fn two_addresses<'a>(
    request_addr: &'a str,
    endorsement_addr: &'a str,
) -> Vec<(u32, &'a str)> {
    if request_addr == endorsement_addr {
        vec![(0, request_addr)]
    } else {
        vec![(0, request_addr), (1, endorsement_addr)]
    }
}

/// The envelopes for a partial transfer for one recipient: B gets the
/// closing version and its part; A gets the closing version and both parts.
pub(crate) fn partial_targets(
    request_addr: &str,
    endorsement_addr: &str,
    request_signer: &str,
    to_did: &str,
    closing: &str,
    part1: &str,
    part2: &str,
) -> Vec<Target> {
    let b_set = vec![closing.to_string(), part1.to_string()];
    let a_set = vec![closing.to_string(), part1.to_string(), part2.to_string()];
    if request_addr == endorsement_addr {
        let envelopes = if request_signer == to_did { b_set } else { a_set };
        return vec![Target { number: 0, address: request_addr.to_string(), envelopes }];
    }
    let req_set = if request_signer == to_did { b_set } else { a_set.clone() };
    vec![
        Target { number: 0, address: request_addr.to_string(), envelopes: req_set },
        Target { number: 1, address: endorsement_addr.to_string(), envelopes: a_set },
    ]
}

/// Sends a stored answer (or stored refusal) again, at most once an hour for
/// one endorsement and address.
pub(crate) async fn send_answer_again<H: AppHost>(
    host: &H,
    answer: &AnswerRow,
    shape: &super::Shape,
    now: u64,
) -> Reply<()> {
    let Some(outcome) = &answer.outcome else {
        return Err(super::super::refused("retry-later"));
    };
    if outcome.kind.starts_with("pending") || outcome.envelopes.is_empty() {
        return Err(super::super::refused("retry-later"));
    }
    let request_id = &shape.request_v.record_id;
    let targets = if shape.endorsement.part_minor.is_some() && outcome.envelopes.len() >= 3 {
        partial_targets(
            &shape.request.reply_to,
            &shape.endorsement.reply_to,
            &shape.request_v.issuer,
            &shape.endorsement.to_did,
            &outcome.envelopes[0],
            &outcome.envelopes[1],
            &outcome.envelopes[2],
        )
    } else {
        two_addresses(&shape.request.reply_to, &shape.endorsement.reply_to)
            .into_iter()
            .map(|(number, address)| Target {
                number,
                address: address.to_string(),
                envelopes: outcome.envelopes.clone(),
            })
            .collect()
    };
    for target in targets {
        if !take_answer_hour(host, &answer.endorsement_id, &target.address, now).await? {
            continue;
        }
        queue_deliver_with(host, request_id, &[target], now).await?;
    }
    Ok(())
}

pub(crate) async fn take_answer_hour<H: AppHost>(
    host: &H,
    endorsement_id: &str,
    address: &str,
    now: u64,
) -> Reply<bool> {
    let hash = record::content_digest("addr_", &json!({ "a": address }))
        .map(|s| s.chars().take(24).collect::<String>())
        .unwrap_or_default();
    let key = format!("hour:answer:{endorsement_id}:{hash}");
    match limits::bump(host, &key, now, 1, limits::Window::Hour).await {
        Ok(()) => Ok(true),
        Err(_) => Ok(false),
    }
}

/// Sends the next version again when it answers this endorsement but the
/// answer row was lost in a restore.
pub(crate) async fn send_again_from_version<H: AppHost>(
    host: &H,
    admitted: &Admitted,
    now: u64,
) -> Reply<()> {
    let shape = &admitted.shape;
    let eep_id = &shape.endorsement.eep_id;
    let Some(next_row) = store::get_row::<H, VersionRow>(
        host,
        EEPS,
        &version_key(eep_id, shape.endorsement.version + 1),
    )
    .await
    .map_err(Response::internal_error)?
    else {
        return Err(Response::invalid_params("retry-later"));
    };
    let next_env = Envelope::from_json(&next_row.envelope)
        .map_err(|e| Response::internal_error(e.to_string()))?;
    let next_payload =
        eep::parse_payload(&next_env.payload).map_err(eep::EepError::into_response)?;
    let next_id = next_env.record_id().map_err(|e| Response::internal_error(e.to_string()))?;
    let targets = again_targets(host, shape, &next_row, &next_payload).await?;
    let answer_key = answer_key(&shape.endorsement_v.record_id);
    let existing = store::get_row::<H, AnswerRow>(host, EEPS, &answer_key)
        .await
        .map_err(Response::internal_error)?;
    if existing.is_none() {
        let answer = AnswerRow {
            kind: "answer".into(),
            request_record_id: shape.request_v.record_id.clone(),
            endorsement_id: shape.endorsement_v.record_id.clone(),
            eep_id: eep_id.clone(),
            version: shape.endorsement.version,
            eep_record: shape.endorsement.eep_record.clone(),
            reply_to_request: shape.request.reply_to.clone(),
            reply_to_endorsement: shape.endorsement.reply_to.clone(),
            arrived_at_secs: admitted.arrived_at_secs,
            created_at_secs: now,
            outcome: Some(AnswerOutcome {
                kind: "reissued".to_string(),
                record_id: next_id.clone(),
                reason: None,
                envelopes: dedup(
                    &targets.iter().flat_map(|t| t.envelopes.clone()).collect::<Vec<_>>(),
                ),
            }),
            pending_used_by: None,
            endorsement_envelope: shape.endorsement_text.clone(),
        };
        let bytes = row_bytes(&answer).map_err(Response::internal_error)?;
        let _ = store::create_rows(host, EEPS, vec![(answer_key.clone(), bytes)])
            .await
            .map_err(Response::internal_error)?;
    }
    for target in targets {
        if !take_answer_hour(host, &shape.endorsement_v.record_id, &target.address, now).await? {
            continue;
        }
        let single = Target { envelopes: dedup(&target.envelopes), ..target };
        queue_deliver_with(host, &shape.request_v.record_id, &[single], now).await?;
    }
    Ok(())
}

fn dedup(items: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for item in items {
        if !out.contains(item) {
            out.push(item.clone());
        }
    }
    out
}

fn build_targets(
    request_addr: &str,
    endorsement_addr: &str,
    request_signer: &str,
    to_did: &str,
    request_set: &[String],
    all_set: &[String],
) -> Vec<Target> {
    if request_addr == endorsement_addr {
        let envelopes =
            if request_signer == to_did { request_set.to_vec() } else { all_set.to_vec() };
        return vec![Target { number: 0, address: request_addr.to_string(), envelopes }];
    }
    vec![
        Target {
            number: 0,
            address: request_addr.to_string(),
            envelopes: if request_signer == to_did {
                request_set.to_vec()
            } else {
                all_set.to_vec()
            },
        },
        Target { number: 1, address: endorsement_addr.to_string(), envelopes: all_set.to_vec() },
    ]
}

async fn again_targets<H: AppHost>(
    host: &H,
    shape: &super::Shape,
    next_row: &VersionRow,
    next_payload: &EepPayload,
) -> Reply<Vec<Target>> {
    let Cause::Split { parts, endorsement: Some(_), .. } = &next_payload.cause else {
        return Ok(two_addresses(&shape.request.reply_to, &shape.endorsement.reply_to)
            .into_iter()
            .map(|(number, address)| Target {
                number,
                address: address.to_string(),
                envelopes: vec![next_row.envelope.clone()],
            })
            .collect());
    };
    let mut request_set = vec![next_row.envelope.clone()];
    let mut all = vec![next_row.envelope.clone()];
    for part in parts {
        if let Some(row) =
            store::get_row::<H, VersionRow>(host, EEPS, &version_key(&part.eep_id, 1))
                .await
                .map_err(Response::internal_error)?
        {
            if part.holder_did == shape.request_v.issuer {
                request_set.push(row.envelope.clone());
            }
            all.push(row.envelope);
        }
    }
    Ok(build_targets(
        &shape.request.reply_to,
        &shape.endorsement.reply_to,
        &shape.request_v.issuer,
        &shape.endorsement.to_did,
        &request_set,
        &all,
    ))
}

pub(crate) async fn store_late<H: AppHost>(host: &H, a: &Admitted, now: u64) -> Reply<()> {
    let s = &a.shape;
    let row = LateRow {
        kind: "late".into(),
        request_record_id: s.request_v.record_id.clone(),
        request_envelope: s.request_text.clone(),
        version_envelope: s.version_text.clone(),
        endorsement_envelope: s.endorsement_text.clone(),
        endorsement_id: s.endorsement_v.record_id.clone(),
        eep_id: s.endorsement.eep_id.clone(),
        version: s.endorsement.version,
        eep_record: s.endorsement.eep_record.clone(),
        reply_to_request: s.request.reply_to.clone(),
        reply_to_endorsement: s.endorsement.reply_to.clone(),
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
    reason: RefusalReason,
    used_by: UsedByChoice,
    now: u64,
) -> Reply<bool> {
    let s = &a.shape;
    let key = refusal_key(&s.endorsement.eep_id, s.endorsement.version);
    let existing = store::get_row::<H, RefusalRow>(host, EEPS, &key)
        .await
        .map_err(Response::internal_error)?;
    if existing.is_none() {
        let (reason, used_by) = match used_by {
            UsedByChoice::DoubleSpend { endorsement_id, next_record_id } => {
                match build_used_by(
                    host,
                    s,
                    &UsedByChoice::DoubleSpend {
                        endorsement_id: endorsement_id.clone(),
                        next_record_id: next_record_id.clone(),
                    },
                )
                .await?
                {
                    Some(value) => (reason, Some(value)),
                    None => {
                        let fallback = UsedByChoice::NextVersion { record_id: next_record_id };
                        (RefusalReason::EepClaimed, build_used_by(host, s, &fallback).await?)
                    }
                }
            }
            other => (reason, build_used_by(host, s, &other).await?),
        };
        let row = RefusalRow {
            kind: "refusal".into(),
            eep_id: s.endorsement.eep_id.clone(),
            version: s.endorsement.version,
            eep_record: s.endorsement.eep_record.clone(),
            holder_did: s.endorsement.from_did.clone(),
            reason: reason.as_str().to_string(),
            used_by,
            endorsement: None,
            reply_to_request: s.request.reply_to.clone(),
            reply_to_endorsement: s.endorsement.reply_to.clone(),
            arrived_at_secs: a.arrived_at_secs,
            created_at_secs: now,
        };
        let bytes = row_bytes(&row).map_err(Response::internal_error)?;
        let clash = store::create_rows(host, EEPS, vec![(key.clone(), bytes)])
            .await
            .map_err(Response::internal_error)?;
        if clash.is_some() {
            return Ok(false);
        }
    }
    let sig = store::get_row::<H, RefSigRow>(host, EEPS, &refsig_key(&key))
        .await
        .map_err(Response::internal_error)?;
    if let Some(sig) = sig {
        send_refusal_to_request(host, a, &sig.envelope, now).await?;
    } else {
        let wait_key =
            refusalwait_key(&s.endorsement.eep_id, s.endorsement.version, &s.request_v.record_id);
        let wait = RefusalWaitRow {
            kind: "refusalwait".into(),
            request_record_id: s.request_v.record_id.clone(),
            eep_id: s.endorsement.eep_id.clone(),
            version: s.endorsement.version,
            endorsement_id: s.endorsement_v.record_id.clone(),
            reply_to_request: s.request.reply_to.clone(),
            reply_to_endorsement: s.endorsement.reply_to.clone(),
        };
        let bytes = row_bytes(&wait).map_err(Response::internal_error)?;
        store::create_rows(host, EEPS, vec![(wait_key, bytes)])
            .await
            .map_err(Response::internal_error)?;
    }
    Ok(true)
}

/// Sends a signed version refusal to the addresses of one request, at most
/// once an hour for one endorsement and address.
pub(crate) async fn send_refusal_to_request<H: AppHost>(
    host: &H,
    a: &Admitted,
    envelope: &str,
    now: u64,
) -> Reply<()> {
    let s = &a.shape;
    let endorsement_id = &s.endorsement_v.record_id;
    for (number, address) in two_addresses(&s.request.reply_to, &s.endorsement.reply_to) {
        if !take_answer_hour(host, endorsement_id, address, now).await? {
            continue;
        }
        let target =
            Target { number, address: address.to_string(), envelopes: vec![envelope.to_string()] };
        queue_deliver_with(host, &s.request_v.record_id, &[target], now).await?;
    }
    Ok(())
}

pub(crate) async fn store_answer_refusal<H: AppHost>(
    host: &H,
    a: &Admitted,
    reason: RefusalReason,
    used_by: UsedByChoice,
    now: u64,
) -> Reply<bool> {
    let s = &a.shape;
    let key = answer_key(&s.endorsement_v.record_id);
    if store::get_row::<H, AnswerRow>(host, EEPS, &key)
        .await
        .map_err(Response::internal_error)?
        .is_some()
    {
        return Ok(false);
    }
    let used_by = build_used_by(host, s, &used_by).await?;
    let row = AnswerRow {
        kind: "answer".into(),
        request_record_id: s.request_v.record_id.clone(),
        endorsement_id: s.endorsement_v.record_id.clone(),
        eep_id: s.endorsement.eep_id.clone(),
        version: s.endorsement.version,
        eep_record: s.endorsement.eep_record.clone(),
        reply_to_request: s.request.reply_to.clone(),
        reply_to_endorsement: s.endorsement.reply_to.clone(),
        arrived_at_secs: a.arrived_at_secs,
        created_at_secs: now,
        outcome: Some(AnswerOutcome {
            kind: "pending-refusal".to_string(),
            record_id: String::new(),
            reason: Some(reason.as_str().to_string()),
            envelopes: Vec::new(),
        }),
        pending_used_by: used_by,
        endorsement_envelope: s.endorsement_text.clone(),
    };
    let bytes = row_bytes(&row).map_err(Response::internal_error)?;
    let clash = store::create_rows(host, EEPS, vec![(key, bytes)])
        .await
        .map_err(Response::internal_error)?;
    if clash.is_some() {
        return Ok(false);
    }
    let _ = store::delete_row(host, EEPS, &late_key(&s.endorsement_v.record_id)).await;
    Ok(true)
}

async fn build_used_by<H: AppHost>(
    host: &H,
    s: &super::Shape,
    choice: &UsedByChoice,
) -> Reply<Option<Value>> {
    let used = match choice {
        UsedByChoice::None => None,
        UsedByChoice::DoubleSpend { endorsement_id, next_record_id: _ } => {
            let Some(winner) =
                store::get_row::<H, AnswerRow>(host, EEPS, &answer_key(endorsement_id))
                    .await
                    .map_err(Response::internal_error)?
            else {
                return Ok(None);
            };
            let endorsement_env = winner.endorsement_envelope.clone();
            let Ok(env) = Envelope::from_json(&endorsement_env) else {
                return Ok(None);
            };
            let Ok(p) = serde_json::from_value::<eep::transfer::EepEndorsementPayload>(env.payload)
            else {
                return Ok(None);
            };
            let mut refusals = Vec::new();
            for id in &p.after_refusals {
                let Some(sig) =
                    find_refsig(host, &s.endorsement.eep_id, s.endorsement.version, id).await?
                else {
                    return Ok(None);
                };
                refusals.push(sig.envelope);
            }
            let Some(reissue) = store::get_row::<H, VersionRow>(
                host,
                EEPS,
                &version_key(&s.endorsement.eep_id, s.endorsement.version + 1),
            )
            .await
            .map_err(Response::internal_error)?
            .map(|row| row.envelope) else {
                return Ok(None);
            };
            Some(
                serde_json::to_value(UsedBy::Endorsement {
                    envelope: endorsement_env,
                    refusals,
                    reissue,
                })
                .map_err(|e| Response::internal_error(e.to_string()))?,
            )
        }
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

async fn find_refsig<H: AppHost>(
    host: &H,
    eep_id: &str,
    version: u32,
    record_id: &str,
) -> Reply<Option<RefSigRow>> {
    for row_id in [answer_key(record_id), refusal_key(eep_id, version)] {
        if let Some(sig) = store::get_row::<H, RefSigRow>(host, EEPS, &refsig_key(&row_id))
            .await
            .map_err(Response::internal_error)?
            && sig.record_id == record_id
        {
            return Ok(Some(sig));
        }
    }
    Ok(None)
}

pub(crate) async fn store_pending_reissue<H: AppHost>(
    host: &H,
    a: &Admitted,
    round: u32,
    now: u64,
) -> Reply<bool> {
    let s = &a.shape;
    let endorsement_id = s.endorsement_v.record_id.clone();
    let row_key = pending_reissue_row_key(&endorsement_id);
    let index_key = pending_reissue_key(&endorsement_id);
    store::put_row(host, OUTBOX, &index_key, &PendingRowIndex { row_id: row_key.clone() })
        .await
        .map_err(Response::internal_error)?;
    let pending = PendingReissueRow {
        kind: "pendreissue".into(),
        request_record_id: s.request_v.record_id.clone(),
        request_envelope: s.request_text.clone(),
        version_envelope: s.version_text.clone(),
        endorsement_envelope: s.endorsement_text.clone(),
        endorsement_id: endorsement_id.clone(),
        eep_id: s.endorsement.eep_id.clone(),
        version: s.endorsement.version,
        eep_record: s.endorsement.eep_record.clone(),
        round,
        part_minor: s.endorsement.part_minor,
        reply_to_request: s.request.reply_to.clone(),
        reply_to_endorsement: s.endorsement.reply_to.clone(),
        arrived_at_secs: a.arrived_at_secs,
        created_at_secs: now,
    };
    let answer = AnswerRow {
        kind: "answer".into(),
        request_record_id: s.request_v.record_id.clone(),
        endorsement_id: endorsement_id.clone(),
        eep_id: s.endorsement.eep_id.clone(),
        version: s.endorsement.version,
        eep_record: s.endorsement.eep_record.clone(),
        reply_to_request: s.request.reply_to.clone(),
        reply_to_endorsement: s.endorsement.reply_to.clone(),
        arrived_at_secs: a.arrived_at_secs,
        created_at_secs: now,
        outcome: Some(AnswerOutcome {
            kind: "pending-reissue".to_string(),
            record_id: String::new(),
            reason: None,
            envelopes: Vec::new(),
        }),
        pending_used_by: None,
        endorsement_envelope: s.endorsement_text.clone(),
    };
    let claim_row = ClaimRow {
        agreement: s.request_v.record_id.clone(),
        commitment_id: "reissue".to_string(),
        quote_expires_at_secs: s.endorsement.valid_until_secs,
        created_at_secs: now,
        purpose: ClaimPurpose::Transfer,
    };
    let rows = vec![
        (
            claim_key(&s.endorsement.eep_id, s.endorsement.version, round),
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
    let _ = store::delete_row(host, EEPS, &late_key(&endorsement_id)).await;
    Ok(true)
}
