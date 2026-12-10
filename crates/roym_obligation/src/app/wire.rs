//! The wire methods: `acknowledge`, `demand`, `split` and `holdings`, and
//! the request-size limit every wire method checks first.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    eep::EepAcknowledgementPayload,
    envelope::Response,
    method::{
        Reply,
        obligation::{AcknowledgeInput, DemandInput, HoldingsInput, SplitInput, WireOk},
    },
    record,
};

use super::{
    limits, records,
    store::{self, EEPS, ReceivedAckRow, VersionRow, received_ack_key, version_key},
};

/// The largest request string a wire call may carry, measured as sent. A
/// larger set of records goes as several calls, each with its own
/// idempotency key.
pub(crate) const MAX_REQUEST_BYTES: usize = 48 * 1024;
/// The most acknowledgements or versions one call may carry.
pub(crate) const MAX_RECORDS: usize = 16;

/// Refuses a request string over the limit. Called before any wire method
/// does work.
pub(crate) fn check_request_size(request: &str) -> Result<(), Response> {
    if request.len() > MAX_REQUEST_BYTES {
        return Err(crate::app::refused("request-too-large"));
    }
    Ok(())
}

pub(crate) async fn acknowledge<H: AppHost>(host: &H, input: AcknowledgeInput) -> Reply<WireOk> {
    if input.acknowledgements.len() > MAX_RECORDS || input.versions.len() > MAX_RECORDS {
        return Err(crate::app::refused("too-many-records"));
    }
    let now = clock::now_secs();
    store::ensure_eeps(host).await.map_err(Response::internal_error)?;
    for acknowledgement in &input.acknowledgements {
        accept_acknowledgement(host, acknowledgement, now).await?;
    }
    Ok(WireOk {})
}

/// One acknowledgement: find the version it names first, so an honest call
/// is never turned away by the junk counter, then verify and store it once.
async fn accept_acknowledgement<H: AppHost>(
    host: &H,
    text: &str,
    now: u64,
) -> Result<(), Response> {
    let Some((eep_id, version)) = peek_target(text) else {
        return junk(host, now, "not-holder").await;
    };
    let key = version_key(&eep_id, version);
    let Some(stored) = store::get_row::<H, VersionRow>(host, EEPS, &key)
        .await
        .map_err(Response::internal_error)?
    else {
        // Catch-up is the redemption slice's; until then an unknown EEP is
        // an error only, with no row.
        return junk(host, now, "eep-unknown").await;
    };

    let Some(payload) = peek_ack(text) else {
        return junk(host, now, "not-holder").await;
    };
    let ack = records::verify_with_revocations(
        host,
        text,
        now,
        &[&payload.holder_did, &payload.issuer_did],
    )
    .await;
    let Ok(ack) = ack else { return junk(host, now, "not-holder").await };
    let Ok(stored_env) = record::Envelope::from_json(&stored.envelope) else {
        return Err(Response::internal_error("the stored version does not parse"));
    };
    let stored_verified = {
        let opts = record::VerifyOptions::new(now).allowing_expired();
        record::verify(&stored_env, &opts)
    };
    let Ok(stored_verified) = stored_verified else {
        return Err(Response::internal_error("the stored version does not verify"));
    };
    if syneroym_roym_core::eep::check_ack(&ack, &stored_verified).is_err() {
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

/// The version an acknowledgement names, read without verifying it, only to
/// choose the row to look up. A forged hint costs at most one read.
fn peek_target(text: &str) -> Option<(String, u32)> {
    let env = record::Envelope::from_json(text).ok()?;
    if env.record_type != record::RECORD_EEP_ACKNOWLEDGEMENT {
        return None;
    }
    let eep_id = env.payload.get("eep_id")?.as_str()?.to_string();
    let version = u32::try_from(env.payload.get("version")?.as_u64()?).ok()?;
    Some((eep_id, version))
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
async fn junk<H: AppHost>(host: &H, now: u64, code: &str) -> Result<(), Response> {
    limits::take_junk(host, now).await?;
    Err(crate::app::refused(code))
}

/// Demands are built with the redemption slice. The method stays in the
/// table, so an older peer learns that this node cannot answer it.
pub(crate) async fn demand<H: AppHost>(_host: &H, _input: DemandInput) -> Reply<WireOk> {
    Err(crate::app::not_built())
}

/// Splits are built with the redemption slice.
pub(crate) async fn split<H: AppHost>(_host: &H, _input: SplitInput) -> Reply<WireOk> {
    Err(crate::app::not_built())
}

/// Holdings requests are built with the redemption slice.
pub(crate) async fn holdings<H: AppHost>(_host: &H, _input: HoldingsInput) -> Reply<WireOk> {
    Err(crate::app::not_built())
}

#[cfg(test)]
mod tests;
