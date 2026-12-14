use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    eep::requests::{EepDeclinePayload, check_decline},
    signing,
};

use super::{
    DeliveryDrop, records,
    store::{
        self, AckRow, DemandAnswer, HELD, HeldRow, HolderDemandRow, PendingAckRow, ack_key,
        demand_key, held_key, pending_ack_key,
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
    let ack_exists = store::get_row::<H, AckRow>(host, HELD, &a_key)
        .await
        .map_err(DeliveryDrop::Internal)?
        .is_some();
    if !ack_exists {
        let pending = PendingAckRow {
            decline_record_id: verified.record_id.clone(),
            eep_id: payload.eep_id.clone(),
            version: payload.version,
            issuer_did: demand.issuer_did.clone(),
            holder_did: payload.holder_did.clone(),
            issuer_address: held.issuer_address.clone(),
        };
        let key = pending_ack_key(&verified.record_id);
        let bytes = store::row_bytes(&pending).map_err(DeliveryDrop::Internal)?;
        // A repeat is a no-op: the drive signs exactly one acknowledgement.
        store::create_rows(host, HELD, vec![(key, bytes)]).await.map_err(DeliveryDrop::Internal)?;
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
