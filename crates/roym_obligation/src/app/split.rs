//! `split.request` on the holder's side and `obligation.split` on the
//! issuer's side.

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    admit, clock,
    eep::{
        self, Cause, EepError, EepPayload, EepStatus, Origin, SplitPartRef,
        requests::{
            DeclineCode, EepSplitRequestPayload, SplitPartRequest, check_split_against,
            check_split_limits, check_split_request,
        },
    },
    envelope::Response,
    method::{
        Reply,
        obligation::{SplitInput, SplitRequestInput, SplitRequestOutput, WireOk},
    },
    record::{Envelope, VerifiedRecord, VerifyOptions, verify},
    signing,
};

use super::{
    claim,
    demand::decline::DeclineTarget,
    drive::OUTBOX_ORPHAN_TTL_SECS,
    issue, receive, records,
    store::{
        self, ClaimRow, ConfirmedRow, EEPS, FreeRow, FreeWhy, HELD, HolderSplitRow, OUTBOX, OutRow,
        PendingOutboxRow, PendingRowIndex, PendingSplitRow, ReqSendRow, SendState, SplitReqRow,
        VersionRow, claim_key, confirmed_key, free_key, holder_split_key, out_key,
        pending_outbox_key, pending_split_key, pending_split_row_key, req_key, req_send_key,
        row_bytes, version_key,
    },
    wire,
    wire_request::{
        AdmitResult, admit_request, coded_version_check, live_latest_held_versions,
        send_coded_decline,
    },
};

const SPLIT_RETRY_SECS: u64 = 30 * 24 * 60 * 60;

/// `split.request`: validates the held version and part amounts locally, signs
/// an `eep-split-request`, and queues `obligation.split` to the issuer.
pub(crate) async fn request<H: AppHost>(
    host: &H,
    input: SplitRequestInput,
) -> Reply<SplitRequestOutput> {
    let now = clock::now_secs();
    let latest = receive::latest_held_live(host, &input.eep_id, input.version, now).await?;
    let eep_env = Envelope::from_json(&latest.envelope)
        .map_err(|e| Response::internal_error(e.to_string()))?;
    let eep_record = eep_env.record_id().map_err(|e| Response::internal_error(e.to_string()))?;
    let ver_payload = eep::parse_payload(&eep_env.payload)
        .map_err(|e| Response::internal_error(e.to_string()))?;
    let reply_to = admit::service_id(host).await;
    let payload = EepSplitRequestPayload {
        eep_id: input.eep_id.clone(),
        version: input.version,
        eep_record,
        issuer_did: latest.issuer_did.clone(),
        parts: input
            .parts
            .iter()
            .map(|&face_value_minor| SplitPartRequest { face_value_minor, holder_did: None })
            .collect(),
        endorsement: None,
        reply_to,
    };
    check_split_against(&payload, &ver_payload).map_err(EepError::into_response)?;

    let envelope = records::sign_split_request(host, &payload).await?;
    let req_env =
        Envelope::from_json(&envelope).map_err(|e| Response::internal_error(e.to_string()))?;
    let verified = verify(&req_env, &VerifyOptions::new(req_env.issued_at_secs))
        .map_err(|e| Response::internal_error(e.to_string()))?;
    check_split_request(&payload, &verified).map_err(EepError::into_response)?;

    let record_id = verified.record_id;
    let holder_did =
        signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    let wire_req = json!({
        "method": "obligation.split",
        "params": {
            "request": envelope,
            "version": latest.envelope,
        },
    })
    .to_string();
    let row = HolderSplitRow {
        kind: "split".to_string(),
        request_record_id: record_id.clone(),
        envelope,
        eep_id: input.eep_id,
        version: input.version,
        holder_did,
        issuer_did: latest.issuer_did,
        parts: input.parts,
        send: SendState {
            idempotency_key: record_id.clone(),
            state: "sent".to_string(),
            receiver_mailbox: None,
            last_read_at_secs: 0,
            proofs: vec![],
            final_read: false,
        },
        answer: None,
    };
    let out = OutRow {
        target: latest.issuer_address,
        method: "obligation.split".to_string(),
        request: wire_req,
        retry_until_secs: now.saturating_add(SPLIT_RETRY_SECS),
        deposit_first: true,
    };
    let rows = vec![
        (holder_split_key(&record_id), store::row_bytes(&row).map_err(Response::internal_error)?),
        (out_key(&record_id), store::row_bytes(&out).map_err(Response::internal_error)?),
    ];
    let clash = store::create_rows(host, HELD, rows).await.map_err(Response::internal_error)?;
    if clash.is_some() {
        return Err(Response::internal_error("unexpected record id collision for split request"));
    }
    Ok(SplitRequestOutput { record_id })
}

/// `obligation.split`: admits a holder's split request, checks split rules and
/// limits, and atomically closes the parent version while issuing the parts.
pub(crate) async fn receive_split<H: AppHost>(host: &H, input: SplitInput) -> Reply<WireOk> {
    let now = clock::now_secs();
    let adm =
        match admit_request::<H, EepSplitRequestPayload>(host, &input.request, &input.version, now)
            .await?
        {
            AdmitResult::Repeat => return Ok(WireOk {}),
            AdmitResult::Admitted(adm) => adm,
        };

    let target = DeclineTarget {
        record_id: &adm.req_v.record_id,
        holder_did: &adm.req_v.issuer,
        eep_id: &adm.payload.eep_id,
        version: adm.payload.version,
        reply_to: &adm.payload.reply_to,
        answer_by_secs: adm.ver_payload.expires_at_secs,
    };

    if let Some(code) =
        coded_version_check(host, &adm.latest, adm.payload.version, adm.reached_at).await?
    {
        send_coded_decline(host, target, code, now).await?;
        return Ok(WireOk {});
    }

    if check_split_against(&adm.payload, &adm.ver_payload).is_err() {
        return wire::junk(host, now, "eep-invalid").await;
    }

    let live_eeps = live_latest_held_versions(host, &adm.ver_payload.holder_did, now).await?.len();
    if check_split_limits(&adm.payload, &adm.ver_payload, live_eeps).is_err() {
        send_coded_decline(host, target, DeclineCode::SplitLimit, now).await?;
        return Ok(WireOk {});
    }

    let (latest_round, _) =
        claim::newest_round(host, &adm.ver_payload.eep_id, adm.ver_payload.version).await?;
    let next_round = latest_round.saturating_add(1);
    queue_pending_split(
        host,
        &adm.req_v.record_id,
        &adm.payload,
        &adm.ver_payload,
        input,
        next_round,
        now,
    )
    .await
}

struct SplitContext {
    request_record_id: String,
    payload: EepSplitRequestPayload,
    ver_record_id: String,
    ver_v: VerifiedRecord,
    ver_payload: EepPayload,
}

struct SignedSplit {
    closing_row: VersionRow,
    part_rows: Vec<VersionRow>,
    envelopes: Vec<String>,
}

async fn sign_split_records<H: AppHost>(host: &H, ctx: &SplitContext) -> Reply<SignedSplit> {
    let total = u32::try_from(ctx.payload.parts.len())
        .map_err(|_| Response::internal_error("split part count overflows u32"))?;
    let mut part_refs = Vec::with_capacity(ctx.payload.parts.len());
    let mut part_rows = Vec::with_capacity(ctx.payload.parts.len());
    let mut part_envelopes = Vec::with_capacity(ctx.payload.parts.len());

    for (idx, part_req) in ctx.payload.parts.iter().enumerate() {
        let part_num =
            u32::try_from(idx + 1).map_err(|_| Response::internal_error("part index overflow"))?;
        let part_id = eep::eep_id(
            &ctx.ver_payload.issuer_did,
            &Origin::SplitPart {
                parent: &ctx.ver_payload.eep_id,
                parent_version: ctx.ver_payload.version,
                part: part_num,
            },
        )
        .map_err(EepError::into_response)?;
        let part_payload = EepPayload {
            eep_id: part_id.clone(),
            version: 1,
            prior: None,
            status: EepStatus::Live,
            issuer_did: ctx.ver_payload.issuer_did.clone(),
            holder_did: ctx.ver_payload.holder_did.clone(),
            issuer_address: ctx.ver_payload.issuer_address.clone(),
            currency: ctx.ver_payload.currency.clone(),
            face_value_minor: part_req.face_value_minor,
            expires_at_secs: ctx.ver_payload.expires_at_secs,
            transferable: ctx.ver_payload.transferable,
            cause: Cause::SplitPart {
                parent: ctx.ver_payload.eep_id.clone(),
                parent_version: ctx.ver_payload.version,
                part: part_num,
                parts: total,
            },
        };
        let env_str = records::sign_eep_payload(host, &part_payload).await?;
        let verified = verify_signed(&env_str)?;
        eep::check_payload(&part_payload, &verified).map_err(EepError::into_response)?;
        let mut row = issue::build_row(&env_str, &verified)?;
        row.revocation = "good".to_string();
        part_rows.push(row);
        part_envelopes.push(env_str);
        part_refs.push(SplitPartRef {
            eep_id: part_id,
            face_value_minor: part_req.face_value_minor,
            holder_did: ctx.ver_payload.holder_did.clone(),
        });
    }

    let closing_cause = Cause::Split { request: ctx.request_record_id.clone(), parts: part_refs };
    let closing_env = records::sign_next_version(
        host,
        &ctx.ver_payload,
        &ctx.ver_record_id,
        EepStatus::Closed,
        closing_cause,
        ctx.ver_payload.expires_at_secs,
    )
    .await?;
    let closing_verified = verify_signed(&closing_env)?;
    eep::check_chain_step(&ctx.ver_v, &closing_verified).map_err(EepError::into_response)?;
    let mut closing_row = issue::build_row(&closing_env, &closing_verified)?;
    closing_row.revocation = "good".to_string();

    let mut envelopes = Vec::with_capacity(1 + part_envelopes.len());
    envelopes.push(closing_env);
    envelopes.extend(part_envelopes);
    Ok(SignedSplit { closing_row, part_rows, envelopes })
}

fn verify_signed(envelope: &str) -> Reply<VerifiedRecord> {
    let env = Envelope::from_json(envelope).map_err(|e| Response::internal_error(e.to_string()))?;
    verify(&env, &VerifyOptions::new(env.issued_at_secs))
        .map_err(|e| Response::internal_error(e.to_string()))
}

/// Locks the EEP version atomically (`claim:` + `req:`) and queues a
/// `PendingSplitRow` so `obligation.drive` signs the split under `System`.
async fn queue_pending_split<H: AppHost>(
    host: &H,
    req_id: &str,
    payload: &EepSplitRequestPayload,
    ver_payload: &EepPayload,
    input: SplitInput,
    next_round: u32,
    now: u64,
) -> Reply<WireOk> {
    let p_key = pending_split_key(req_id);
    let row_key = pending_split_row_key(req_id);
    let pending = PendingSplitRow {
        request_record_id: req_id.to_string(),
        round: next_round,
        request_envelope: input.request,
        version_envelope: input.version,
        created_at_secs: now,
    };
    // The pending row lives in `eeps`, so a bundle carries it. `outbox` keeps
    // only the index the drive reads; a dangling index is dropped there.
    store::put_row(host, OUTBOX, &p_key, &PendingRowIndex { row_id: row_key.clone() })
        .await
        .map_err(Response::internal_error)?;

    let claim_row = ClaimRow {
        agreement: req_id.to_string(),
        commitment_id: "split".to_string(),
        quote_expires_at_secs: now,
        created_at_secs: now,
    };
    let req_row = SplitReqRow {
        request_record_id: req_id.to_string(),
        eep_id: ver_payload.eep_id.clone(),
        version: ver_payload.version,
        parts_count: payload.parts.len(),
        created_at_secs: now,
    };
    let mut rows = vec![
        (
            claim_key(&ver_payload.eep_id, ver_payload.version, next_round),
            row_bytes(&claim_row).map_err(Response::internal_error)?,
        ),
        (req_key(req_id), row_bytes(&req_row).map_err(Response::internal_error)?),
    ];
    rows.push((row_key, row_bytes(&pending).map_err(Response::internal_error)?));
    let clash = store::create_rows(host, EEPS, rows).await.map_err(Response::internal_error)?;
    if clash.is_some() {
        return handle_split_clash(host, req_id, payload, ver_payload, now).await;
    }
    Ok(WireOk {})
}

/// Signs and stores one accepted split request during `obligation.drive`,
/// where the system session can sign with the person's delegation cert.
pub(crate) async fn process_pending_split<H: AppHost>(
    host: &H,
    pending_id: &str,
    row: &PendingSplitRow,
    now: u64,
) -> Reply<()> {
    if store::get_row::<H, SplitReqRow>(host, EEPS, &req_key(&row.request_record_id))
        .await
        .map_err(Response::internal_error)?
        .is_none()
    {
        if now >= row.created_at_secs.saturating_add(OUTBOX_ORPHAN_TTL_SECS) {
            delete_pending_split(host, pending_id, row).await?;
        }
        return Ok(());
    }

    let req_v = verify_signed(&row.request_envelope)?;
    let ver_v = verify_signed(&row.version_envelope)?;
    let payload: EepSplitRequestPayload = serde_json::from_value(req_v.payload.clone())
        .map_err(|e| Response::internal_error(e.to_string()))?;
    let ver_payload =
        eep::parse_payload(&ver_v.payload).map_err(|e| Response::internal_error(e.to_string()))?;

    if store::get_row::<H, ConfirmedRow>(
        host,
        EEPS,
        &confirmed_key(&ver_payload.eep_id, ver_payload.version, row.round),
    )
    .await
    .map_err(Response::internal_error)?
    .is_some()
    {
        delete_pending_split(host, pending_id, row).await?;
        return Ok(());
    }

    // The request was admitted by the time the issuer's mailbox stored it,
    // but this drive pass may run after the version expired. The signer
    // refuses an expiry in the past, so answer a coded decline and free the
    // claim round instead of failing every later drive pass on this row.
    if now >= ver_payload.expires_at_secs {
        let target = DeclineTarget {
            record_id: &row.request_record_id,
            holder_did: &ver_payload.holder_did,
            eep_id: &ver_payload.eep_id,
            version: ver_payload.version,
            reply_to: &payload.reply_to,
            answer_by_secs: ver_payload.expires_at_secs,
        };
        send_coded_decline(host, target, DeclineCode::EepExpired, now).await?;
        let free = FreeRow { why: FreeWhy::Lapsed, at_secs: now };
        let bytes = row_bytes(&free).map_err(Response::internal_error)?;
        let _ = store::create_rows(
            host,
            EEPS,
            vec![(free_key(&ver_payload.eep_id, ver_payload.version, row.round), bytes)],
        )
        .await
        .map_err(Response::internal_error)?;
        delete_pending_split(host, pending_id, row).await?;
        return Ok(());
    }

    let ctx = SplitContext {
        request_record_id: row.request_record_id.clone(),
        payload,
        ver_record_id: ver_v.record_id.clone(),
        ver_v,
        ver_payload,
    };
    let signed = sign_split_records(host, &ctx).await?;
    let chunks: Vec<Vec<String>> =
        signed.envelopes.chunks(wire::MAX_RECORDS).map(<[String]>::to_vec).collect();
    let mut pending_keys = Vec::with_capacity(chunks.len());
    for idx in 0..chunks.len() {
        let chunk_num = idx + 1;
        let idemp = format!("{}:{chunk_num}", row.request_record_id);
        let p_key = pending_outbox_key(&idemp);
        let pending = PendingOutboxRow {
            collection: EEPS.to_string(),
            answer_row_id: req_send_key(&row.request_record_id, chunk_num),
            created_at_secs: now,
        };
        store::put_row(host, OUTBOX, &p_key, &pending).await.map_err(Response::internal_error)?;
        pending_keys.push(p_key);
    }

    let rows = build_split_rows(&ctx, row.round, &signed, chunks, now)?;
    let clash = store::create_rows(host, EEPS, rows).await.map_err(Response::internal_error)?;
    if clash.is_some() {
        for p_key in &pending_keys {
            let _ = store::delete_row(host, OUTBOX, p_key).await;
        }
    }
    delete_pending_split(host, pending_id, row).await
}

/// Deletes both the `outbox` index and the `eeps` row it points at.
async fn delete_pending_split<H: AppHost>(
    host: &H,
    pending_id: &str,
    row: &PendingSplitRow,
) -> Reply<()> {
    store::delete_row(host, OUTBOX, pending_id).await.map_err(Response::internal_error)?;
    store::delete_row(host, EEPS, &pending_split_row_key(&row.request_record_id))
        .await
        .map_err(Response::internal_error)
}

fn build_split_rows(
    ctx: &SplitContext,
    round: u32,
    signed: &SignedSplit,
    chunks: Vec<Vec<String>>,
    now: u64,
) -> Reply<Vec<(String, Vec<u8>)>> {
    let req_id = &ctx.request_record_id;
    let mut rows: Vec<(String, Vec<u8>)> =
        Vec::with_capacity(2 + signed.part_rows.len() + chunks.len() * 2);
    rows.push((
        confirmed_key(&ctx.ver_payload.eep_id, ctx.ver_payload.version, round),
        row_bytes(&ConfirmedRow { at_secs: now }).map_err(Response::internal_error)?,
    ));
    rows.push((
        version_key(&signed.closing_row.eep_id, signed.closing_row.version),
        row_bytes(&signed.closing_row).map_err(Response::internal_error)?,
    ));
    for part_row in &signed.part_rows {
        rows.push((
            version_key(&part_row.eep_id, part_row.version),
            row_bytes(part_row).map_err(Response::internal_error)?,
        ));
    }
    for (idx, chunk_envelopes) in chunks.into_iter().enumerate() {
        let chunk_num = idx + 1;
        let idemp = format!("{req_id}:{chunk_num}");
        let send_row = ReqSendRow {
            request_record_id: req_id.to_string(),
            chunk: chunk_num,
            send: SendState {
                idempotency_key: idemp.clone(),
                state: "sent".to_string(),
                receiver_mailbox: None,
                last_read_at_secs: 0,
                proofs: vec![],
                final_read: false,
            },
        };
        let deliver_req = json!({
            "method": "obligation.deliver",
            "params": {
                "answers": req_id,
                "records": chunk_envelopes,
            },
        })
        .to_string();
        let out_row = OutRow {
            target: ctx.payload.reply_to.clone(),
            method: "obligation.deliver".to_string(),
            request: deliver_req,
            retry_until_secs: now.saturating_add(SPLIT_RETRY_SECS),
            deposit_first: true,
        };
        rows.push((
            req_send_key(req_id, chunk_num),
            row_bytes(&send_row).map_err(Response::internal_error)?,
        ));
        rows.push((out_key(&idemp), row_bytes(&out_row).map_err(Response::internal_error)?));
    }
    Ok(rows)
}

async fn handle_split_clash<H: AppHost>(
    host: &H,
    req_id: &str,
    payload: &EepSplitRequestPayload,
    ver_payload: &EepPayload,
    now: u64,
) -> Reply<WireOk> {
    if store::get_row::<H, SplitReqRow>(host, EEPS, &req_key(req_id))
        .await
        .map_err(Response::internal_error)?
        .is_some()
    {
        return Ok(WireOk {});
    }
    let next_ver_exists = store::get_row::<H, VersionRow>(
        host,
        EEPS,
        &version_key(&ver_payload.eep_id, ver_payload.version + 1),
    )
    .await
    .map_err(Response::internal_error)?
    .is_some();
    let code =
        if next_ver_exists { DeclineCode::VersionSuperseded } else { DeclineCode::EepClaimed };
    let target = DeclineTarget {
        record_id: req_id,
        holder_did: &ver_payload.holder_did,
        eep_id: &payload.eep_id,
        version: payload.version,
        reply_to: &payload.reply_to,
        answer_by_secs: ver_payload.expires_at_secs,
    };
    send_coded_decline(host, target, code, now).await?;
    Ok(WireOk {})
}

#[cfg(test)]
mod tests;
