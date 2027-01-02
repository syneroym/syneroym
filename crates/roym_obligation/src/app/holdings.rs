//! `holdings.request` on the holder's side and `obligation.holdings` on the
//! issuer's side.

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    admit, clock,
    eep::{
        EepError,
        requests::{
            DeclineCode, EepHoldingsRequestPayload, HoldingsVersionRef, MAX_HOLDINGS_VERSIONS,
            check_holdings_request,
        },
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
    demand::decline::DeclineTarget,
    limits, records,
    store::{
        self, EEPS, HELD, HolderHoldingsRow, HoldingSendRow, HoldingsReqRow, OUTBOX, OutRow,
        SendState, VersionRow, holder_holdings_key, holding_send_key, holdings_req_key, out_key,
        row_bytes,
    },
    wire, wire_request,
    wire_request::{live_latest_held_versions, send_coded_decline},
};
use crate::app::{ledger, refused};

const HOLDINGS_RETRY_SECS: u64 = 30 * 24 * 60 * 60;

/// The live versions this node believes it holds from `issuer_did`, newest
/// state first, capped at 64.
pub(crate) async fn live_held_refs<H: AppHost>(
    host: &H,
    issuer_did: &str,
    now: u64,
) -> Reply<Vec<HoldingsVersionRef>> {
    let me = signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    let rows = ledger::held_from(host, issuer_did).await?;
    let mut latest: std::collections::BTreeMap<String, store::HeldRow> = Default::default();
    for row in rows {
        latest
            .entry(row.eep_id.clone())
            .and_modify(|cur| {
                if row.version > cur.version {
                    *cur = row.clone();
                }
            })
            .or_insert(row);
    }
    let mut refs: Vec<HoldingsVersionRef> = latest
        .into_values()
        .filter(|row| row.is_mine(&me) && row.status == "live" && now < row.expires_at_secs)
        .map(|row| HoldingsVersionRef { eep_id: row.eep_id, version: row.version })
        .collect();
    refs.sort_by(|a, b| a.eep_id.cmp(&b.eep_id).then_with(|| a.version.cmp(&b.version)));
    refs.truncate(MAX_HOLDINGS_VERSIONS);
    Ok(refs)
}

/// `holdings.request`: signs an `eep-holdings-request` and queues
/// `obligation.holdings` to the named issuer's obligation address.
pub(crate) async fn request<H: AppHost>(
    host: &H,
    input: HoldingsRequestInput,
) -> Reply<HoldingsRequestOutput> {
    let now = clock::now_secs();
    let versions = live_held_refs(host, &input.issuer_did, now).await?;
    request_for_versions(host, input.issuer_did, input.issuer_address, versions, now).await
}

/// Sends a holdings request naming exactly `versions`.
pub(crate) async fn request_for_versions<H: AppHost>(
    host: &H,
    issuer_did: String,
    issuer_address: String,
    versions: Vec<HoldingsVersionRef>,
    now: u64,
) -> Reply<HoldingsRequestOutput> {
    let me = signing::owner_did(host).await.map_err(|e| Response::invalid_params(e.to_string()))?;
    if !person::is_did_key(&issuer_did)
        || issuer_did == me
        || issuer_address.trim().is_empty()
        || issuer_address.len() > MAX_ADDRESS_LEN
    {
        return Err(refused("eep-invalid"));
    }

    store::ensure_held(host).await.map_err(Response::internal_error)?;
    let reply_to = admit::service_id(host).await;
    let payload = EepHoldingsRequestPayload { issuer_did: issuer_did.clone(), reply_to, versions };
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
        issuer_did,
        issuer_address: issuer_address.clone(),
        send: SendState::new(record_id.clone()),
    };
    let out = OutRow {
        target: issuer_address,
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
/// hourly rate limit, and queues the requested versions (or the latest live
/// versions for an empty list) in batches of at most 16 records.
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

    if !knows_holder(host, &req_v.issuer).await? {
        return wire::junk(host, now, "eep-unknown").await;
    }

    if records::verify_with_revocations(host, &input.request, now, &[&req_v.issuer, &me])
        .await
        .is_err()
    {
        return wire::junk(host, now, "eep-invalid").await;
    }

    limits::take_holdings_hour(host, &req_v.issuer, now).await?;

    let (mut envelopes, first_unknown) =
        build_holdings_envelopes(host, &req_v.issuer, &payload, now).await?;
    if let Some(unknown) = first_unknown {
        let target = DeclineTarget {
            record_id: &req_id,
            holder_did: &req_v.issuer,
            eep_id: &unknown.eep_id,
            version: unknown.version,
            reply_to: &payload.reply_to,
            answer_by_secs: now,
        };
        if let Err(resp) = send_coded_decline(host, target, DeclineCode::VersionUnknown, now).await
            && resp.error.as_ref().is_none_or(|e| e.message != "decline-cap")
        {
            return Err(resp);
        }
    }

    if envelopes.is_empty() {
        return Ok(WireOk {});
    }
    envelopes.sort();
    envelopes.dedup();
    queue_holdings_batches(
        host,
        &req_v.record_id,
        &req_v.issuer,
        &payload.reply_to,
        &envelopes,
        now,
    )
    .await
}

async fn build_holdings_envelopes<H: AppHost>(
    host: &H,
    holder_did: &str,
    payload: &EepHoldingsRequestPayload,
    now: u64,
) -> Reply<(Vec<String>, Option<HoldingsVersionRef>)> {
    let mut envelopes = Vec::new();
    let mut first_unknown: Option<HoldingsVersionRef> = None;
    if payload.versions.is_empty() {
        let mut live = live_latest_held_versions(host, holder_did, now).await?;
        live.sort_by(|a, b| a.eep_id.cmp(&b.eep_id).then_with(|| a.version.cmp(&b.version)));
        envelopes.extend(live.into_iter().map(|r| r.envelope));
        return Ok((envelopes, None));
    }
    for entry in &payload.versions {
        let rows = wire_request::load_versions(host, &entry.eep_id).await?;
        let latest_order = rows.iter().max_by_key(|r| r.version).map(|r| r.version);
        let stored = rows.iter().find(|r| r.version == entry.version);
        let Some(stored) = stored else {
            first_unknown.get_or_insert(entry.clone());
            continue;
        };
        if stored.holder_did != holder_did {
            first_unknown.get_or_insert(entry.clone());
            continue;
        }
        if latest_order == Some(entry.version) {
            envelopes.push(stored.envelope.clone());
            continue;
        }
        let Some(next) = rows.iter().find(|r| r.version == entry.version + 1) else {
            continue;
        };
        envelopes.push(next.envelope.clone());
        let next_env = Envelope::from_json(&next.envelope).ok();
        let next_payload =
            next_env.as_ref().and_then(|e| syneroym_roym_core::eep::parse_payload(&e.payload).ok());
        if let Some(next_payload) = next_payload
            && let syneroym_roym_core::eep::Cause::Split { parts, .. } = &next_payload.cause
        {
            for part in parts {
                if part.holder_did != holder_did {
                    continue;
                }
                if let Some(row) = store::get_row::<H, VersionRow>(
                    host,
                    EEPS,
                    &store::version_key(&part.eep_id, 1),
                )
                .await
                .map_err(Response::internal_error)?
                {
                    envelopes.push(row.envelope);
                }
            }
        }
    }
    Ok((envelopes, first_unknown))
}

async fn knows_holder<H: AppHost>(host: &H, holder_did: &str) -> Reply<bool> {
    let rows: Vec<VersionRow> = syneroym_roym_core::paging::filter_map(
        host,
        EEPS,
        Some(json!({ "holder_did": holder_did }).to_string()),
        |r| {
            if !r.id.starts_with("ver:") {
                return None;
            }
            serde_json::from_slice(&r.payload).ok()
        },
    )
    .await
    .map_err(Response::internal_error)?;
    Ok(rows.iter().any(|r| r.holder_did == holder_did))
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
    envelopes: &[String],
    now: u64,
) -> Reply<WireOk> {
    let chunks = wire::deliver_chunks(req_id, envelopes, reply_to, HOLDINGS_RETRY_SECS, now);
    let pending_keys = wire::index_deliver_chunks(
        host,
        &chunks,
        |chunk_num| holding_send_key(req_id, chunk_num),
        now,
    )
    .await?;

    let req_row = HoldingsReqRow {
        kind: "holdreq".to_string(),
        request_record_id: req_id.to_string(),
        holder_did: holder_did.to_string(),
        version_count: envelopes.len(),
        created_at_secs: now,
    };
    let mut rows: Vec<(String, Vec<u8>)> = Vec::with_capacity(1 + chunks.len() * 2);
    rows.push((holdings_req_key(req_id), row_bytes(&req_row).map_err(Response::internal_error)?));
    for chunk in &chunks {
        let send_row = HoldingSendRow {
            request_record_id: req_id.to_string(),
            chunk: chunk.number,
            send: SendState::new(chunk.idempotency_key.clone()),
        };
        rows.push((
            holding_send_key(req_id, chunk.number),
            row_bytes(&send_row).map_err(Response::internal_error)?,
        ));
        rows.push((
            out_key(&chunk.idempotency_key),
            row_bytes(&chunk.out).map_err(Response::internal_error)?,
        ));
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
