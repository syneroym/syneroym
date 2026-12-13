use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    eep::{
        AcknowledgedType, EepAcknowledgementPayload,
        requests::{EepDeclinePayload, check_decline},
    },
    envelope::Response,
    record, signing,
};

use super::{
    DeliveryDrop, records,
    store::{
        self, AckRow, DemandAnswer, HELD, HeldRow, HolderDemandRow, OutRow, SendState, ack_key,
        demand_key, held_key, out_key,
    },
};

/// Accepts an `eep-decline` carried by `obligation.deliver` when it answers
/// one demand this holder node sent.
pub(super) async fn accept<H: AppHost>(
    host: &H,
    answers: Option<&str>,
    text: &str,
    now: u64,
) -> Result<(), DeliveryDrop> {
    let Some(demand_id) = answers else {
        return Err(DeliveryDrop::Invalid);
    };
    let dmd_id = demand_key(demand_id);
    let Some(mut demand) = store::get_row::<H, HolderDemandRow>(host, HELD, &dmd_id)
        .await
        .map_err(DeliveryDrop::Internal)?
    else {
        return Err(DeliveryDrop::Invalid);
    };
    let person =
        signing::owner_did(host).await.map_err(|e| DeliveryDrop::Internal(e.to_string()))?;
    let verified =
        records::verify_with_revocations(host, text, now, &[&demand.issuer_did, &person])
            .await
            .map_err(|_| DeliveryDrop::Invalid)?;
    let payload: EepDeclinePayload =
        serde_json::from_value(verified.payload.clone()).map_err(|_| DeliveryDrop::Invalid)?;
    check_decline(&payload, &verified).map_err(|_| DeliveryDrop::Invalid)?;

    if payload.answers != demand_id
        || verified.issuer != demand.issuer_did
        || payload.holder_did != person
        || payload.eep_id != demand.eep_id
        || payload.version != demand.version
    {
        return Err(DeliveryDrop::Invalid);
    }

    let held = store::get_row::<H, HeldRow>(host, HELD, &held_key(&demand.eep_id, demand.version))
        .await
        .map_err(DeliveryDrop::Internal)?
        .ok_or(DeliveryDrop::Invalid)?;

    let a_key = ack_key(&verified.record_id);
    if store::get_row::<H, AckRow>(host, HELD, &a_key)
        .await
        .map_err(DeliveryDrop::Internal)?
        .is_none()
    {
        queue_decline_ack(
            host,
            &verified.record_id,
            &demand.issuer_did,
            &payload,
            &held.issuer_address,
            now,
        )
        .await?;
    }
    if demand.answer.is_none() {
        demand.answer = Some(DemandAnswer {
            kind: "decline".to_string(),
            record_id: verified.record_id,
            at_secs: now,
            envelope: Some(text.to_string()),
        });
        store::put_row(host, HELD, &dmd_id, &demand).await.map_err(DeliveryDrop::Internal)?;
    }
    Ok(())
}

async fn queue_decline_ack<H: AppHost>(
    host: &H,
    decline_record_id: &str,
    issuer_did: &str,
    payload: &EepDeclinePayload,
    issuer_address: &str,
    now: u64,
) -> Result<(), DeliveryDrop> {
    let ack_payload = EepAcknowledgementPayload {
        acknowledges: decline_record_id.to_string(),
        record_type: AcknowledgedType::EepDecline,
        eep_id: payload.eep_id.clone(),
        version: payload.version,
        issuer_did: issuer_did.to_string(),
        holder_did: payload.holder_did.clone(),
    };
    let ack_envelope = records::sign_acknowledgement(host, &ack_payload)
        .await
        .map_err(|resp| DeliveryDrop::Internal(resp_msg(resp)))?;
    let idempotency_key = record::content_digest("ack_", &json!({ "acks": [decline_record_id] }))
        .map_err(|e| DeliveryDrop::Internal(e.to_string()))?;
    let request = json!({
        "method": "obligation.acknowledge",
        "params": {
            "acknowledgements": [ack_envelope],
            "versions": [],
        },
    })
    .to_string();

    let ack = AckRow {
        ack_envelope,
        send: SendState {
            idempotency_key: idempotency_key.clone(),
            state: "pending".to_string(),
            receiver_mailbox: None,
            last_read_at_secs: 0,
            proofs: vec![],
            final_read: false,
        },
    };
    let out = OutRow {
        target: issuer_address.to_string(),
        method: "obligation.acknowledge".to_string(),
        request,
        retry_until_secs: now.saturating_add(30 * 24 * 60 * 60),
        deposit_first: true,
    };
    let rows = vec![
        (ack_key(decline_record_id), store::row_bytes(&ack).map_err(DeliveryDrop::Internal)?),
        (out_key(&idempotency_key), store::row_bytes(&out).map_err(DeliveryDrop::Internal)?),
    ];
    let _ = store::create_rows(host, HELD, rows).await.map_err(DeliveryDrop::Internal)?;
    Ok(())
}

fn resp_msg(resp: Response) -> String {
    resp.error.map(|e| e.message).unwrap_or_default()
}
