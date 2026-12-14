//! `holdings.request` on the holder's side and `obligation.holdings` on the
//! issuer's side.

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    admit, clock,
    eep::{
        EepError,
        requests::{EepHoldingsRequestPayload, check_holdings_request},
    },
    envelope::Response,
    method::{
        Reply,
        obligation::{HoldingsInput, HoldingsRequestInput, HoldingsRequestOutput, WireOk},
    },
    person::{self, MAX_ADDRESS_LEN},
    record::{self, Envelope, RECORD_EEP_HOLDINGS_REQUEST, VerifyOptions, verify},
    signing,
};

use super::{
    limits, records,
    store::{
        self, EEPS, HELD, HolderHoldingsRow, HoldingSendRow, HoldingsReqRow, OUTBOX, OutRow,
        PendingOutboxRow, SendState, VersionRow, holder_holdings_key, holding_send_key,
        holdings_req_key, out_key, pending_outbox_key,
    },
    wire,
    wire_request::live_latest_held_versions,
};
use crate::app::{refused, store::row_bytes};

const HOLDINGS_RETRY_SECS: u64 = 30 * 24 * 60 * 60;

/// `holdings.request`: signs an `eep-holdings-request` and queues
/// `obligation.holdings` to the named issuer's obligation address.
pub(crate) async fn request<H: AppHost>(
    host: &H,
    input: HoldingsRequestInput,
) -> Reply<HoldingsRequestOutput> {
    let now = clock::now_secs();
    let me = signing::owner_did(host).await.map_err(|e| Response::invalid_params(e.to_string()))?;
    if !person::is_did_key(&input.issuer_did)
        || input.issuer_did == me
        || input.issuer_address.trim().is_empty()
        || input.issuer_address.len() > MAX_ADDRESS_LEN
    {
        return Err(refused("eep-invalid"));
    }

    store::ensure_held(host).await.map_err(Response::internal_error)?;
    let reply_to = admit::service_id(host).await;
    let payload = EepHoldingsRequestPayload { issuer_did: input.issuer_did.clone(), reply_to };
    let envelope = records::sign_holdings_request(host, &payload).await?;
    let env =
        Envelope::from_json(&envelope).map_err(|e| Response::internal_error(e.to_string()))?;
    let verified = verify(&env, &VerifyOptions::new(env.issued_at_secs))
        .map_err(|e| Response::internal_error(e.to_string()))?;
    check_holdings_request(&payload, &verified).map_err(EepError::into_response)?;

    let record_id = verified.record_id;
    let wire_req = json!({
        "method": "obligation.holdings",
        "params": { "request": envelope },
    })
    .to_string();
    let row = HolderHoldingsRow {
        kind: "holdings".to_string(),
        request_record_id: record_id.clone(),
        envelope,
        holder_did: me,
        issuer_did: input.issuer_did,
        issuer_address: input.issuer_address.clone(),
        send: SendState {
            idempotency_key: record_id.clone(),
            state: "sent".to_string(),
            receiver_mailbox: None,
            last_read_at_secs: 0,
            proofs: vec![],
            final_read: false,
        },
    };
    let out = OutRow {
        target: input.issuer_address,
        method: "obligation.holdings".to_string(),
        request: wire_req,
        retry_until_secs: now.saturating_add(HOLDINGS_RETRY_SECS),
        deposit_first: true,
    };
    let rows = vec![
        (holder_holdings_key(&record_id), row_bytes(&row).map_err(Response::internal_error)?),
        (out_key(&record_id), row_bytes(&out).map_err(Response::internal_error)?),
    ];
    let clash = store::create_rows(host, HELD, rows).await.map_err(Response::internal_error)?;
    if clash.is_some() {
        return Err(Response::internal_error(
            "unexpected record id collision for holdings request",
        ));
    }
    Ok(HoldingsRequestOutput { record_id })
}

/// `obligation.holdings`: verifies a holder's request, enforces the per-holder
/// hourly rate limit, and queues the holder's latest live versions in chunks of
/// at most 16 records per `obligation.deliver` call.
pub(crate) async fn receive_holdings<H: AppHost>(host: &H, input: HoldingsInput) -> Reply<WireOk> {
    let now = clock::now_secs();
    let Some(req_id) = peek_holdings(&input.request) else {
        return wire::junk(host, now, "eep-invalid").await;
    };
    store::ensure_eeps(host).await.map_err(Response::internal_error)?;
    store::ensure_outbox(host).await.map_err(Response::internal_error)?;

    if store::get_row::<H, HoldingsReqRow>(host, EEPS, &holdings_req_key(&req_id))
        .await
        .map_err(Response::internal_error)?
        .is_some()
    {
        return Ok(WireOk {});
    }

    let me = signing::owner_did(host).await.map_err(|e| Response::invalid_params(e.to_string()))?;
    let req_v = {
        let opts = VerifyOptions::new(now).allowing_expired();
        record::verify_json(&input.request, &opts)
    };
    let Ok(req_v) = req_v else {
        return wire::junk(host, now, "eep-invalid").await;
    };
    let Ok(payload) = serde_json::from_value::<EepHoldingsRequestPayload>(req_v.payload.clone())
    else {
        return wire::junk(host, now, "eep-invalid").await;
    };
    if check_holdings_request(&payload, &req_v).is_err() || payload.issuer_did != me {
        return wire::junk(host, now, "eep-invalid").await;
    }

    let mut live = live_latest_held_versions(host, &req_v.issuer, now).await?;
    if live.is_empty() {
        return wire::junk(host, now, "eep-unknown").await;
    }

    if records::verify_with_revocations(host, &input.request, now, &[&req_v.issuer, &me])
        .await
        .is_err()
    {
        return wire::junk(host, now, "eep-invalid").await;
    }

    limits::take_holdings_hour(host, &req_v.issuer, now).await?;

    live.sort_by(|a, b| a.eep_id.cmp(&b.eep_id).then_with(|| a.version.cmp(&b.version)));
    queue_holdings_batches(host, &req_v.record_id, &req_v.issuer, &payload.reply_to, &live, now)
        .await
}

fn peek_holdings(text: &str) -> Option<String> {
    let env = Envelope::from_json(text).ok()?;
    if env.record_type != RECORD_EEP_HOLDINGS_REQUEST {
        return None;
    }
    let issuer_did = env.payload.get("issuer_did")?.as_str()?;
    if !person::is_did_key(issuer_did) {
        return None;
    }
    env.record_id().ok()
}

async fn queue_holdings_batches<H: AppHost>(
    host: &H,
    req_id: &str,
    holder_did: &str,
    reply_to: &str,
    live: &[VersionRow],
    now: u64,
) -> Reply<WireOk> {
    let envelopes: Vec<String> = live.iter().map(|row| row.envelope.clone()).collect();
    let chunks: Vec<Vec<String>> =
        envelopes.chunks(wire::MAX_RECORDS).map(<[String]>::to_vec).collect();

    let mut pending_keys = Vec::with_capacity(chunks.len());
    for idx in 0..chunks.len() {
        let chunk_num = idx + 1;
        let idemp = format!("{req_id}:{chunk_num}");
        let p_key = pending_outbox_key(&idemp);
        let pending = PendingOutboxRow {
            collection: EEPS.to_string(),
            answer_row_id: holding_send_key(req_id, chunk_num),
            created_at_secs: now,
        };
        store::put_row(host, OUTBOX, &p_key, &pending).await.map_err(Response::internal_error)?;
        pending_keys.push(p_key);
    }

    let req_row = HoldingsReqRow {
        request_record_id: req_id.to_string(),
        holder_did: holder_did.to_string(),
        version_count: live.len(),
        created_at_secs: now,
    };
    let mut rows: Vec<(String, Vec<u8>)> = Vec::with_capacity(1 + chunks.len() * 2);
    rows.push((holdings_req_key(req_id), row_bytes(&req_row).map_err(Response::internal_error)?));
    for (idx, chunk_envelopes) in chunks.into_iter().enumerate() {
        let chunk_num = idx + 1;
        let idemp = format!("{req_id}:{chunk_num}");
        let send_row = HoldingSendRow {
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
            target: reply_to.to_string(),
            method: "obligation.deliver".to_string(),
            request: deliver_req,
            retry_until_secs: now.saturating_add(HOLDINGS_RETRY_SECS),
            deposit_first: true,
        };
        rows.push((
            holding_send_key(req_id, chunk_num),
            row_bytes(&send_row).map_err(Response::internal_error)?,
        ));
        rows.push((out_key(&idemp), row_bytes(&out_row).map_err(Response::internal_error)?));
    }

    let clash = store::create_rows(host, EEPS, rows).await.map_err(Response::internal_error)?;
    if clash.is_some() {
        for p_key in &pending_keys {
            let _ = store::delete_row(host, OUTBOX, p_key).await;
        }
    }
    Ok(WireOk {})
}

#[cfg(test)]
mod tests;
