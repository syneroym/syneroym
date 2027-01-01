//! `obligation.receive` and `obligation.deliver` on the holder's node.

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    eep::{self, AcknowledgedType, Cause, EepAcknowledgementPayload, EepPayload},
    envelope::Response,
    method::{
        Reply,
        obligation::{
            DeliverInput, HeldCheckInput, HeldCheckOutput, ReceiveInput, ReceiveOutput, WireOk,
        },
    },
    paging, record, signing,
};

use super::{
    fork::{self, ForkDetails},
    limits, records,
    store::{
        self, AckRow, HELD, HeldRow, HolderHoldingsRow, HolderSplitRow, OutRow, PendingAckRow,
        SendState, ack_key, held_key, holder_holdings_key, holder_split_key, out_key,
        pending_ack_key,
    },
    wire,
};
use crate::app::refused;

/// `obligation.held-check`: checks that this node holds the named version
/// live from the commitment's issuer.
pub(crate) async fn held_check<H: AppHost>(
    host: &H,
    input: HeldCheckInput,
) -> Reply<HeldCheckOutput> {
    held_check_at(host, input, clock::now_secs()).await
}

/// Returns the stored held row if `eep_id:version` is this node's latest held
/// version and is still `live` and unexpired at `now`.
pub(crate) async fn latest_held_live<H: AppHost>(
    host: &H,
    eep_id: &str,
    version: u32,
    now: u64,
) -> Reply<HeldRow> {
    store::ensure_held(host).await.map_err(Response::internal_error)?;
    if version == 0 {
        return Err(refused("eep-not-held"));
    }
    let Some(latest) = store::get_row::<H, HeldRow>(host, HELD, &held_key(eep_id, version))
        .await
        .map_err(Response::internal_error)?
    else {
        return Err(refused("eep-not-held"));
    };
    let mut newest = version;
    while let Some(next_v) = newest.checked_add(1) {
        if store::get_row::<H, HeldRow>(host, HELD, &held_key(eep_id, next_v))
            .await
            .map_err(Response::internal_error)?
            .is_some()
        {
            newest = next_v;
        } else {
            break;
        }
    }
    if newest != version {
        return Err(refused("eep-not-held"));
    }
    let me = signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    if !latest.is_mine(&me) {
        return Err(refused("eep-not-held"));
    }
    if latest.status != "live" || now >= latest.expires_at_secs {
        return Err(refused("eep-not-held"));
    }
    Ok(latest)
}

pub(crate) async fn held_check_at<H: AppHost>(
    host: &H,
    input: HeldCheckInput,
    now: u64,
) -> Reply<HeldCheckOutput> {
    if super::transfer::lock::holds(host, &input.eep_id, input.version).await? {
        return Err(refused("eep-being-passed"));
    }
    let latest = latest_held_live(host, &input.eep_id, input.version, now).await?;
    let env = record::Envelope::from_json(&latest.envelope)
        .map_err(|e| Response::internal_error(e.to_string()))?;
    let record_id = env.record_id().map_err(|e| Response::internal_error(e.to_string()))?;
    if record_id != input.eep_record {
        return Err(refused("eep-not-held"));
    }
    if latest.issuer_did != input.issuer_did {
        return Err(refused("eep-terms-mismatch"));
    }
    if let Some(for_deal) = &input.for_deal {
        store::ensure_held(host).await.map_err(Response::internal_error)?;
        let row = store::ReturningRow {
            agreement: for_deal.agreement.clone(),
            commitment_id: for_deal.commitment_id.clone(),
            quote_expires_at_secs: for_deal.quote_expires_at_secs,
        };
        let key = store::returning_key(&input.eep_id, input.version, &for_deal.agreement);
        let bytes = store::row_bytes(&row).map_err(Response::internal_error)?;
        let _ = store::create_rows(host, HELD, vec![(key.clone(), bytes)])
            .await
            .map_err(Response::internal_error)?;
        if super::transfer::lock::holds(host, &input.eep_id, input.version).await? {
            let _ = store::delete_row(host, HELD, &key).await;
            return Err(refused("eep-being-passed"));
        }
    }
    Ok(HeldCheckOutput { held: true })
}

/// The holder's node stores a version from an `eep` card, signs one
/// acknowledgement, and queues it to the issuer with "deposit first" and
/// "retry until".
pub(crate) async fn receive<H: AppHost>(host: &H, input: ReceiveInput) -> Reply<ReceiveOutput> {
    let now = clock::now_secs();
    let person =
        signing::owner_did(host).await.map_err(|e| Response::invalid_params(e.to_string()))?;
    let (verified, payload) = records::verify_eep(host, &input.envelope, now).await?;
    let _ =
        fork::check_issuer_fork_verified(host, &verified, &payload, &input.envelope, now).await?;
    if let Some(crate::app::receive::transfer::Accept::Taken { revocation, fork }) =
        transfer::accept_eep_local(host, &verified, &payload, &input.envelope, now).await?
    {
        return Ok(ReceiveOutput { verified: true, revocation, fork });
    }
    if payload.holder_did != person {
        return Err(refused("not-holder"));
    }
    if payload.version > 1 {
        check_held_chain(host, &verified, &payload, now).await?;
    }
    store::ensure_held(host).await.map_err(Response::internal_error)?;

    let (revocation, is_fork) =
        store_held_and_ack(host, &verified, &payload, &input.envelope, now).await?;
    Ok(ReceiveOutput { verified: true, revocation, fork: is_fork })
}

/// A version above 1 must extend the version this node already holds: the
/// held prior row must exist, link to this one, and pass the chain rule.
async fn check_held_chain<H: AppHost>(
    host: &H,
    verified: &record::VerifiedRecord,
    payload: &EepPayload,
    now: u64,
) -> Reply<()> {
    let Some(prior_version) = payload.version.checked_sub(1) else {
        return Err(refused("eep-terms-mismatch"));
    };
    let prior_row =
        store::get_row::<H, HeldRow>(host, HELD, &held_key(&payload.eep_id, prior_version))
            .await
            .map_err(Response::internal_error)?
            .ok_or_else(|| refused("eep-terms-mismatch"))?;
    let prior = record::Envelope::from_json(&prior_row.envelope)
        .map_err(|_| refused("eep-terms-mismatch"))?;
    if prior.record_id().ok().as_deref() != payload.prior.as_deref() {
        return Err(refused("eep-terms-mismatch"));
    }
    let opts = record::VerifyOptions::new(now).allowing_expired();
    let prior_verified =
        record::verify(&prior, &opts).map_err(|_| refused("eep-terms-mismatch"))?;
    eep::check_chain_step(&prior_verified, verified).map_err(|_| refused("eep-terms-mismatch"))?;
    Ok(())
}

/// Stores one held version and the acknowledgement it needs, all in one
/// fence, and answers `(revocation, fork)`. If `(eep_id, version)` already
/// exists with another `record_id`, records a `fork:` row without overwriting
/// `held:` and returns `(row.revocation, true)`.
pub(crate) async fn store_held_and_ack<H: AppHost>(
    host: &H,
    verified: &record::VerifiedRecord,
    payload: &EepPayload,
    envelope: &str,
    now: u64,
) -> Reply<(String, bool)> {
    let key = held_key(&payload.eep_id, payload.version);
    if let Some(row) =
        store::get_row::<H, HeldRow>(host, HELD, &key).await.map_err(Response::internal_error)?
    {
        return handle_existing_held(host, &row, verified, payload, envelope, now).await;
    }

    let verdict = records::revocation_word(verified.revocation_status);
    let me = signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    let mine = payload.holder_did == me;
    let ack_payload = EepAcknowledgementPayload {
        acknowledges: verified.record_id.clone(),
        record_type: AcknowledgedType::Eep,
        eep_id: payload.eep_id.clone(),
        version: payload.version,
        issuer_did: payload.issuer_did.clone(),
        holder_did: payload.holder_did.clone(),
    };
    let ack_envelope =
        if mine { records::sign_acknowledgement(host, &ack_payload).await? } else { String::new() };
    let idempotency_key = record::content_digest("ack_", &json!({ "acks": [&verified.record_id] }))
        .map_err(|e| Response::internal_error(e.to_string()))?;
    let request = json!({
        "method": "obligation.acknowledge",
        "params": {
            "acknowledgements": [ack_envelope],
            "versions": [envelope],
        },
    })
    .to_string();

    let held = HeldRow {
        envelope: envelope.to_string(),
        eep_id: payload.eep_id.clone(),
        version: payload.version,
        holder_did: payload.holder_did.clone(),
        issuer_did: payload.issuer_did.clone(),
        issuer_address: payload.issuer_address.clone(),
        status: payload.status.as_str().to_string(),
        expires_at_secs: payload.expires_at_secs,
        revocation: verdict.clone(),
    };
    let ack = AckRow {
        ack_envelope,
        send: SendState {
            idempotency_key: idempotency_key.clone(),
            state: "pending".to_string(),
            receiver_mailbox: None,
            last_read_at_secs: 0,
            proofs: vec![],
            final_read: false,
            final_at_secs: None,
        },
    };
    let out = OutRow {
        target: payload.issuer_address.clone(),
        method: "obligation.acknowledge".to_string(),
        request,
        retry_until_secs: now.saturating_add(30 * 24 * 60 * 60),
        deposit_first: true,
    };

    let mut rows = vec![(key.clone(), store::row_bytes(&held).map_err(Response::internal_error)?)];
    if mine {
        rows.push((
            ack_key(&verified.record_id),
            store::row_bytes(&ack).map_err(Response::internal_error)?,
        ));
        rows.push((
            out_key(&idempotency_key),
            store::row_bytes(&out).map_err(Response::internal_error)?,
        ));
    }
    let clash = store::create_rows(host, HELD, rows).await.map_err(Response::internal_error)?;
    if clash.is_some() {
        // The other call stored all three rows. Its acknowledgement is the
        // one in the outbox; this signature is dropped and never sent.
        let row = store::get_row::<H, HeldRow>(host, HELD, &key)
            .await
            .map_err(Response::internal_error)?
            .ok_or_else(|| Response::internal_error("the winning held row disappeared"))?;
        return handle_existing_held(host, &row, verified, payload, envelope, now).await;
    }
    Ok((verdict, false))
}

pub(crate) async fn handle_existing_held<H: AppHost>(
    host: &H,
    existing: &HeldRow,
    verified: &record::VerifiedRecord,
    payload: &EepPayload,
    envelope: &str,
    now: u64,
) -> Reply<(String, bool)> {
    let existing_id = fork::record_id_of(&existing.envelope);
    if existing_id == verified.record_id {
        return Ok((existing.revocation.clone(), false));
    }
    fork::record_fork(
        host,
        HELD,
        ForkDetails {
            eep_id: &payload.eep_id,
            version: payload.version,
            existing_record_id: &existing_id,
            existing_version: payload.version,
            other_record_id: &verified.record_id,
            other_envelope: envelope,
        },
        now,
    )
    .await?;
    Ok((existing.revocation.clone(), true))
}

/// `obligation.deliver`: a record only answers a request this node sent or
/// extends a chain it already holds. Everything else is dropped.
pub(crate) async fn deliver<H: AppHost>(host: &H, input: DeliverInput) -> Reply<WireOk> {
    if input.records.len() > wire::MAX_RECORDS {
        return Err(refused("too-many-records"));
    }
    let now = clock::now_secs();
    store::ensure_held(host).await.map_err(Response::internal_error)?;
    let mut junk = false;
    for text in &input.records {
        match accept_delivery(host, input.answers.as_deref(), text, now).await {
            Ok(()) => {}
            Err(DeliveryDrop::Invalid) => junk = true,
            Err(DeliveryDrop::Internal(message)) => {
                return Err(Response::internal_error(message));
            }
        }
    }
    if junk {
        // A dropped record is counted but never answered; only the node-wide
        // limit can turn this call away.
        limits::take_junk(host, now).await?;
    }
    Ok(WireOk {})
}

pub(crate) enum DeliveryDrop {
    /// The record does not extend a chain or answer a request this node sent,
    /// or it does not verify. It is dropped and counted.
    Invalid,
    Internal(String),
}

pub(crate) async fn accept_delivery<H: AppHost>(
    host: &H,
    answers: Option<&str>,
    text: &str,
    now: u64,
) -> Result<(), DeliveryDrop> {
    let env = record::Envelope::from_json(text).map_err(|_| DeliveryDrop::Invalid)?;
    if env.record_type == record::RECORD_EEP_DECLINE {
        return decline::accept(host, answers, text, now).await;
    }
    if env.record_type == record::RECORD_EEP_REISSUE_REFUSAL {
        return transfer::accept_refusal(host, text, now).await;
    }
    if env.record_type != record::RECORD_EEP {
        return Err(DeliveryDrop::Invalid);
    }
    let payload = eep::parse_payload(&env.payload).map_err(|_| DeliveryDrop::Invalid)?;
    if try_transfer_delivery(host, answers, text, &payload, now).await? {
        return Ok(());
    }
    if let Some(prior_version) = payload.version.checked_sub(1)
        && let Some(prior_record_id) = payload.prior.as_deref()
        && let Some(prior_row) =
            store::get_row::<H, HeldRow>(host, HELD, &held_key(&payload.eep_id, prior_version))
                .await
                .map_err(DeliveryDrop::Internal)?
    {
        let prior =
            record::Envelope::from_json(&prior_row.envelope).map_err(|_| DeliveryDrop::Invalid)?;
        if prior.record_id().ok().as_deref() != Some(prior_record_id) {
            return Err(DeliveryDrop::Invalid);
        }
        let (verified, payload) =
            records::verify_eep(host, text, now).await.map_err(|_| DeliveryDrop::Invalid)?;
        let prior_verified = {
            let opts = record::VerifyOptions::new(now).allowing_expired();
            record::verify(&prior, &opts)
        }
        .map_err(|_| DeliveryDrop::Invalid)?;
        eep::check_chain_step(&prior_verified, &verified).map_err(|_| DeliveryDrop::Invalid)?;
        let result = deliver_store(host, &verified, &payload, text, now).await;
        if result.is_ok()
            && let Some(req_id) = answers
        {
            mark_asked_for_request(host, req_id, now).await;
        }
        return result;
    }

    if payload.prior.is_none() && matches!(payload.cause, Cause::SplitPart { .. }) {
        if let Some(result) = try_holdings_part(host, answers, text, &payload, now).await? {
            return result;
        }
        return accept_v1_delivery(host, answers, text, &payload, now).await;
    }

    let result = accept_holdings_delivery(host, answers, text, &payload, now).await;
    if result.is_ok()
        && let Some(req_id) = answers
    {
        mark_asked_for_request(host, req_id, now).await;
    }
    result
}

async fn try_transfer_delivery<H: AppHost>(
    host: &H,
    answers: Option<&str>,
    text: &str,
    payload: &EepPayload,
    now: u64,
) -> Result<bool, DeliveryDrop> {
    let is_transfer = matches!(
        payload.cause,
        Cause::Transferred { .. }
            | Cause::Split { endorsement: Some(_), .. }
            | Cause::SplitPart { .. }
    );
    if !is_transfer {
        return Ok(false);
    }
    let (verified, verified_payload) =
        records::verify_eep(host, text, now).await.map_err(|_| DeliveryDrop::Invalid)?;
    let taken =
        transfer::accept_eep_deliver(host, &verified, &verified_payload, text, now).await.map_err(
            |resp| DeliveryDrop::Internal(resp.error.map(|e| e.message).unwrap_or_default()),
        )?;
    if taken.is_none() {
        return Ok(false);
    }
    if let Some(req_id) = answers {
        mark_asked_for_request(host, req_id, now).await;
    }
    Ok(true)
}

async fn try_holdings_part<H: AppHost>(
    host: &H,
    answers: Option<&str>,
    text: &str,
    payload: &EepPayload,
    now: u64,
) -> Result<Option<Result<(), DeliveryDrop>>, DeliveryDrop> {
    let Some(req_id) = answers else { return Ok(None) };
    let Some(req_row) =
        store::get_row::<H, HolderHoldingsRow>(host, HELD, &holder_holdings_key(req_id))
            .await
            .map_err(DeliveryDrop::Internal)?
    else {
        return Ok(None);
    };
    if req_row.issuer_did != payload.issuer_did || req_row.holder_did != payload.holder_did {
        return Ok(None);
    }
    let existing: Vec<HeldRow> = paging::filter_map(
        host,
        HELD,
        Some(json!({ "eep_id": payload.eep_id }).to_string()),
        |row| serde_json::from_slice(&row.payload).ok(),
    )
    .await
    .map_err(DeliveryDrop::Internal)?;
    if existing.iter().any(|row| row.version > payload.version) {
        return Ok(Some(Err(DeliveryDrop::Invalid)));
    }
    let (verified, payload) =
        records::verify_eep(host, text, now).await.map_err(|_| DeliveryDrop::Invalid)?;
    let result = deliver_store(host, &verified, &payload, text, now).await;
    if result.is_ok() {
        transfer::mark_asked_entries(host, &req_row.envelope, now).await.map_err(|resp| {
            DeliveryDrop::Internal(resp.error.map(|e| e.message).unwrap_or_default())
        })?;
    }
    Ok(Some(result))
}

async fn mark_asked_for_request<H: AppHost>(host: &H, req_id: &str, now: u64) {
    if let Ok(Some(req_row)) =
        store::get_row::<H, HolderHoldingsRow>(host, HELD, &holder_holdings_key(req_id)).await
        && transfer::mark_asked_entries(host, &req_row.envelope, now).await.is_err()
    {}
}

async fn accept_holdings_delivery<H: AppHost>(
    host: &H,
    answers: Option<&str>,
    text: &str,
    payload: &EepPayload,
    now: u64,
) -> Result<(), DeliveryDrop> {
    let Some(req_id) = answers else {
        return Err(DeliveryDrop::Invalid);
    };
    let Some(req_row) =
        store::get_row::<H, HolderHoldingsRow>(host, HELD, &holder_holdings_key(req_id))
            .await
            .map_err(DeliveryDrop::Internal)?
    else {
        return Err(DeliveryDrop::Invalid);
    };
    if req_row.issuer_did != payload.issuer_did || req_row.holder_did != payload.holder_did {
        return Err(DeliveryDrop::Invalid);
    }

    let existing: Vec<HeldRow> = paging::filter_map(
        host,
        HELD,
        Some(json!({ "eep_id": payload.eep_id }).to_string()),
        |row| {
            if !row.id.starts_with("held:") {
                return None;
            }
            serde_json::from_slice(&row.payload).ok()
        },
    )
    .await
    .map_err(DeliveryDrop::Internal)?;
    if existing.iter().any(|row| row.version > payload.version) {
        return Err(DeliveryDrop::Invalid);
    }

    let (verified, payload) =
        records::verify_eep(host, text, now).await.map_err(|_| DeliveryDrop::Invalid)?;
    deliver_store(host, &verified, &payload, text, now).await
}

pub(crate) async fn deliver_store<H: AppHost>(
    host: &H,
    verified: &record::VerifiedRecord,
    payload: &EepPayload,
    text: &str,
    now: u64,
) -> Result<(), DeliveryDrop> {
    let key = held_key(&payload.eep_id, payload.version);
    if let Some(row) =
        store::get_row::<H, HeldRow>(host, HELD, &key).await.map_err(DeliveryDrop::Internal)?
    {
        return handle_existing_held(host, &row, verified, payload, text, now)
            .await
            .map(|_| ())
            .map_err(|resp| {
                DeliveryDrop::Internal(resp.error.map(|e| e.message).unwrap_or_default())
            });
    }
    let verdict = records::revocation_word(verified.revocation_status);
    let held = HeldRow {
        envelope: text.to_string(),
        eep_id: payload.eep_id.clone(),
        version: payload.version,
        holder_did: payload.holder_did.clone(),
        issuer_did: payload.issuer_did.clone(),
        issuer_address: payload.issuer_address.clone(),
        status: payload.status.as_str().to_string(),
        expires_at_secs: payload.expires_at_secs,
        revocation: verdict,
    };
    let me = signing::owner_did(host).await.map_err(|e| DeliveryDrop::Internal(e.to_string()))?;
    let pending = PendingAckRow {
        decline_record_id: verified.record_id.clone(),
        record_type: AcknowledgedType::Eep,
        eep_id: payload.eep_id.clone(),
        version: payload.version,
        issuer_did: payload.issuer_did.clone(),
        holder_did: payload.holder_did.clone(),
        issuer_address: payload.issuer_address.clone(),
        version_envelope: Some(text.to_string()),
    };
    let mut rows = vec![(key.clone(), store::row_bytes(&held).map_err(DeliveryDrop::Internal)?)];
    if payload.holder_did == me {
        rows.push((
            pending_ack_key(&verified.record_id),
            store::row_bytes(&pending).map_err(DeliveryDrop::Internal)?,
        ));
    }
    let clash = store::create_rows(host, HELD, rows).await.map_err(DeliveryDrop::Internal)?;
    if clash.is_some() {
        if let Some(row) =
            store::get_row::<H, HeldRow>(host, HELD, &key).await.map_err(DeliveryDrop::Internal)?
        {
            return handle_existing_held(host, &row, verified, payload, text, now)
                .await
                .map(|_| ())
                .map_err(|resp| {
                    DeliveryDrop::Internal(resp.error.map(|e| e.message).unwrap_or_default())
                });
        }
        // The held row is missing while another row of the batch exists (a
        // stale pending acknowledgement). Store the held row alone.
        let held_bytes = store::row_bytes(&held).map_err(DeliveryDrop::Internal)?;
        let _ = store::create_rows(host, HELD, vec![(key.clone(), held_bytes)])
            .await
            .map_err(DeliveryDrop::Internal)?;
        if let Some(row) =
            store::get_row::<H, HeldRow>(host, HELD, &key).await.map_err(DeliveryDrop::Internal)?
        {
            return handle_existing_held(host, &row, verified, payload, text, now)
                .await
                .map(|_| ())
                .map_err(|resp| {
                    DeliveryDrop::Internal(resp.error.map(|e| e.message).unwrap_or_default())
                });
        }
    }
    Ok(())
}

async fn accept_v1_delivery<H: AppHost>(
    host: &H,
    answers: Option<&str>,
    text: &str,
    payload: &EepPayload,
    now: u64,
) -> Result<(), DeliveryDrop> {
    let Cause::SplitPart { parent, parent_version, part, parts } = &payload.cause else {
        return Err(DeliveryDrop::Invalid);
    };
    let Some(req_id) = answers else {
        return Err(DeliveryDrop::Invalid);
    };
    let Some(req_row) = store::get_row::<H, HolderSplitRow>(host, HELD, &holder_split_key(req_id))
        .await
        .map_err(DeliveryDrop::Internal)?
    else {
        return Err(DeliveryDrop::Invalid);
    };
    if req_row.eep_id != *parent
        || req_row.version != *parent_version
        || req_row.issuer_did != payload.issuer_did
        || req_row.holder_did != payload.holder_did
        || usize::try_from(*parts).ok() != Some(req_row.parts.len())
    {
        return Err(DeliveryDrop::Invalid);
    }
    let idx =
        part.checked_sub(1).and_then(|i| usize::try_from(i).ok()).ok_or(DeliveryDrop::Invalid)?;
    if req_row.parts.get(idx).copied() != Some(payload.face_value_minor) {
        return Err(DeliveryDrop::Invalid);
    }
    store::get_row::<H, HeldRow>(host, HELD, &held_key(parent, *parent_version))
        .await
        .map_err(DeliveryDrop::Internal)?
        .ok_or(DeliveryDrop::Invalid)?;

    let (verified, payload) =
        records::verify_eep(host, text, now).await.map_err(|_| DeliveryDrop::Invalid)?;
    deliver_store(host, &verified, &payload, text, now).await
}

pub(crate) mod decline;
pub(crate) mod transfer;

#[cfg(test)]
mod tests;
