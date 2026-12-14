use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    eep::{
        AcknowledgedType,
        requests::{EepDeclinePayload, check_decline},
    },
    signing,
};

use super::{
    DeliveryDrop, records,
    store::{
        self, AckRow, DemandAnswer, HELD, HeldRow, HolderDemandRow, HolderSplitRow, PendingAckRow,
        ack_key, demand_key, held_key, holder_split_key, pending_ack_key,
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
    let Some(req_id) = answers else {
        return Err(DeliveryDrop::Invalid);
    };
    let dmd_id = demand_key(req_id);
    let split_id = holder_split_key(req_id);
    let mut target = if let Some(d) = store::get_row::<H, HolderDemandRow>(host, HELD, &dmd_id)
        .await
        .map_err(DeliveryDrop::Internal)?
    {
        DeclineTargetRow::Demand(dmd_id, d)
    } else if let Some(s) = store::get_row::<H, HolderSplitRow>(host, HELD, &split_id)
        .await
        .map_err(DeliveryDrop::Internal)?
    {
        DeclineTargetRow::Split(split_id, s)
    } else {
        return Err(DeliveryDrop::Invalid);
    };

    let (issuer_did, eep_id, version) = match &target {
        DeclineTargetRow::Demand(_, d) => (d.issuer_did.clone(), d.eep_id.clone(), d.version),
        DeclineTargetRow::Split(_, s) => (s.issuer_did.clone(), s.eep_id.clone(), s.version),
    };
    let person =
        signing::owner_did(host).await.map_err(|e| DeliveryDrop::Internal(e.to_string()))?;
    let verified = records::verify_with_revocations(host, text, now, &[&issuer_did, &person])
        .await
        .map_err(|_| DeliveryDrop::Invalid)?;
    let payload: EepDeclinePayload =
        serde_json::from_value(verified.payload.clone()).map_err(|_| DeliveryDrop::Invalid)?;
    check_decline(&payload, &verified).map_err(|_| DeliveryDrop::Invalid)?;

    if payload.answers != req_id
        || verified.issuer != issuer_did
        || payload.holder_did != person
        || payload.eep_id != eep_id
        || payload.version != version
    {
        return Err(DeliveryDrop::Invalid);
    }

    let held = store::get_row::<H, HeldRow>(host, HELD, &held_key(&eep_id, version))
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
            record_type: AcknowledgedType::EepDecline,
            eep_id: payload.eep_id.clone(),
            version: payload.version,
            issuer_did,
            holder_did: payload.holder_did.clone(),
            issuer_address: held.issuer_address.clone(),
            version_envelope: None,
        };
        let key = pending_ack_key(&verified.record_id);
        let bytes = store::row_bytes(&pending).map_err(DeliveryDrop::Internal)?;
        // A repeat is a no-op: the drive signs exactly one acknowledgement.
        store::create_rows(host, HELD, vec![(key, bytes)]).await.map_err(DeliveryDrop::Internal)?;
    }
    let answer = DemandAnswer {
        kind: "decline".to_string(),
        record_id: verified.record_id,
        at_secs: now,
        envelope: Some(text.to_string()),
    };
    match &mut target {
        DeclineTargetRow::Demand(id, row) if row.answer.is_none() => {
            row.answer = Some(answer);
            store::put_row(host, HELD, id, row).await.map_err(DeliveryDrop::Internal)?;
        }
        DeclineTargetRow::Split(id, row) if row.answer.is_none() => {
            row.answer = Some(answer);
            store::put_row(host, HELD, id, row).await.map_err(DeliveryDrop::Internal)?;
        }
        _ => {}
    }
    Ok(())
}

enum DeclineTargetRow {
    Demand(String, HolderDemandRow),
    Split(String, HolderSplitRow),
}
