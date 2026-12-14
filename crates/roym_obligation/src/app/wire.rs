//! The wire methods: `acknowledge`, `demand`, `split` and `holdings`, and
//! the request-size limit every wire method checks first.

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    eep::{self, AcknowledgedType, EepAcknowledgementPayload},
    envelope::Response,
    method::{
        Reply,
        obligation::{AcknowledgeInput, DemandInput, HoldingsInput, SplitInput, WireOk},
    },
    record,
};

use super::{
    catch_up::{self, CatchUp},
    demand, fork, holdings, limits, records, split,
    store::{
        self, DeclRecRow, DeclineRow, EEPS, OUTBOX, OutRow, PendingOutboxRow, ReceivedAckRow,
        VersionRow, decline_key, decline_rec_key, pending_outbox_key, received_ack_key,
        version_key,
    },
};
use crate::app::refused;

/// The largest request string a wire call may carry, measured as sent. A
/// larger set of records goes as several calls, each with its own
/// idempotency key.
pub(crate) const MAX_REQUEST_BYTES: usize = 48 * 1024;
/// The most acknowledgements or versions one call may carry.
pub(crate) const MAX_RECORDS: usize = 16;

/// One `obligation.deliver` call that carries a chunk of an answer.
pub(crate) struct DeliverChunk {
    pub(crate) number: usize,
    pub(crate) idempotency_key: String,
    pub(crate) out: OutRow,
}

/// Splits `envelopes` into deliver calls of at most `MAX_RECORDS` records,
/// each with its idempotency key and `out:` row.
pub(crate) fn deliver_chunks(
    request_record_id: &str,
    envelopes: &[String],
    reply_to: &str,
    retry_secs: u64,
    now: u64,
) -> Vec<DeliverChunk> {
    envelopes
        .chunks(MAX_RECORDS)
        .enumerate()
        .map(|(idx, chunk)| {
            let number = idx + 1;
            let idempotency_key = format!("{request_record_id}:{number}");
            let request = json!({
                "method": "obligation.deliver",
                "params": {
                    "answers": request_record_id,
                    "records": chunk,
                },
            })
            .to_string();
            DeliverChunk {
                number,
                idempotency_key,
                out: OutRow {
                    target: reply_to.to_string(),
                    method: "obligation.deliver".to_string(),
                    request,
                    retry_until_secs: now.saturating_add(retry_secs),
                    deposit_first: true,
                },
            }
        })
        .collect()
}

/// Writes the `outbox` `pending:` index rows that point at a send row, before
/// the caller writes the rows they point at.
pub(crate) async fn index_deliver_chunks<H: AppHost>(
    host: &H,
    chunks: &[DeliverChunk],
    answer_row_id: impl Fn(usize) -> String,
    now: u64,
) -> Reply<Vec<String>> {
    let mut keys = Vec::with_capacity(chunks.len());
    for chunk in chunks {
        let key = pending_outbox_key(&chunk.idempotency_key);
        let pending = PendingOutboxRow {
            collection: EEPS.to_string(),
            answer_row_id: answer_row_id(chunk.number),
            created_at_secs: now,
        };
        store::put_row(host, OUTBOX, &key, &pending).await.map_err(Response::internal_error)?;
        keys.push(key);
    }
    Ok(keys)
}

/// Refuses a request string over the limit. Called before any wire method
/// does work.
pub(crate) fn check_request_size(request: &str) -> Result<(), Response> {
    if request.len() > MAX_REQUEST_BYTES {
        return Err(refused("request-too-large"));
    }
    Ok(())
}

pub(crate) async fn acknowledge<H: AppHost>(host: &H, input: AcknowledgeInput) -> Reply<WireOk> {
    if input.acknowledgements.len() > MAX_RECORDS || input.versions.len() > MAX_RECORDS {
        return Err(refused("too-many-records"));
    }
    let now = clock::now_secs();
    store::ensure_eeps(host).await.map_err(Response::internal_error)?;
    let mut version_refused = false;
    for version in &input.versions {
        match catch_up::try_catch_up(host, version, now).await? {
            CatchUp::Accepted | CatchUp::NotNewer => {}
            CatchUp::Refused => version_refused = true,
            CatchUp::RetryLater => return Err(refused("retry-later")),
        }
        let _ = fork::check_issuer_version_envelope(host, version, now).await?;
    }
    if input.acknowledgements.is_empty() && version_refused {
        return junk(host, now, "eep-unknown").await;
    }
    for acknowledgement in &input.acknowledgements {
        accept_acknowledgement(host, acknowledgement, now).await?;
    }
    Ok(WireOk {})
}

/// One acknowledgement: find the record it names first, so an honest call
/// is never turned away by the junk counter, then verify and store it once.
async fn accept_acknowledgement<H: AppHost>(
    host: &H,
    text: &str,
    now: u64,
) -> Result<(), Response> {
    let Some(payload) = peek_ack(text) else {
        return junk(host, now, "not-holder").await;
    };
    let stored_envelope = match payload.record_type {
        AcknowledgedType::Eep => {
            let key = version_key(&payload.eep_id, payload.version);
            let Some(stored) = store::get_row::<H, VersionRow>(host, EEPS, &key)
                .await
                .map_err(Response::internal_error)?
            else {
                return junk(host, now, "eep-unknown").await;
            };
            stored.envelope
        }
        AcknowledgedType::EepDecline => {
            let Some(link) = store::get_row::<H, DeclRecRow>(
                host,
                EEPS,
                &decline_rec_key(&payload.acknowledges),
            )
            .await
            .map_err(Response::internal_error)?
            else {
                return junk(host, now, "eep-unknown").await;
            };
            let Some(stored) =
                store::get_row::<H, DeclineRow>(host, EEPS, &decline_key(&link.demand_record_id))
                    .await
                    .map_err(Response::internal_error)?
            else {
                return junk(host, now, "eep-unknown").await;
            };
            stored.envelope
        }
    };

    let ack = records::verify_with_revocations(
        host,
        text,
        now,
        &[&payload.holder_did, &payload.issuer_did],
    )
    .await;
    let Ok(ack) = ack else { return junk(host, now, "not-holder").await };
    let Ok(stored_env) = record::Envelope::from_json(&stored_envelope) else {
        return Err(Response::internal_error("the stored target record does not parse"));
    };
    let stored_verified = {
        let opts = record::VerifyOptions::new(now).allowing_expired();
        record::verify(&stored_env, &opts)
    };
    let Ok(stored_verified) = stored_verified else {
        return Err(Response::internal_error("the stored target record does not verify"));
    };
    if eep::check_ack(&ack, &stored_verified).is_err() {
        return junk(host, now, "not-holder").await;
    }

    let row = ReceivedAckRow {
        ack_envelope: text.to_string(),
        eep_id: payload.eep_id,
        version: payload.version,
        received_at_secs: now,
    };
    let bytes = store::row_bytes(&row).map_err(Response::internal_error)?;
    let id = received_ack_key(&ack.record_id);
    // A repeat is a no-op: the fence answers whether it was stored once.
    store::create_rows(host, EEPS, vec![(id, bytes)]).await.map_err(Response::internal_error)?;
    Ok(())
}

/// Reads the acknowledgement's whole payload. A record whose shape is wrong
/// is junk, counted once.
fn peek_ack(text: &str) -> Option<EepAcknowledgementPayload> {
    let env = record::Envelope::from_json(text).ok()?;
    if env.record_type != record::RECORD_EEP_ACKNOWLEDGEMENT {
        return None;
    }
    serde_json::from_value(env.payload).ok()
}

/// Counts one junk call and answers `code`, or the rate limit once the
/// node-wide counter is full.
pub(crate) async fn junk<H: AppHost, T>(host: &H, now: u64, code: &str) -> Result<T, Response> {
    limits::take_junk(host, now).await?;
    Err(refused(code))
}

/// Receives a holder's redemption demand on the issuer's node.
pub(crate) async fn demand<H: AppHost>(host: &H, input: DemandInput) -> Reply<WireOk> {
    demand::issuer::receive_demand(host, input).await
}

/// Receives a holder's split request on the issuer's node.
pub(crate) async fn split<H: AppHost>(host: &H, input: SplitInput) -> Reply<WireOk> {
    split::receive_split(host, input).await
}

/// Answers a holder's request for all live EEP versions held from this issuer.
pub(crate) async fn holdings<H: AppHost>(host: &H, input: HoldingsInput) -> Reply<WireOk> {
    holdings::receive_holdings(host, input).await
}

#[cfg(test)]
mod tests;
