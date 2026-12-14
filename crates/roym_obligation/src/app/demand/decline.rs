use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    deal::LocalText,
    eep::{
        EepError,
        requests::{
            DeclineCode, EepDeclinePayload, EepDemandPayload, MAX_REASON_BYTES, check_decline,
        },
    },
    envelope::Response,
    method::{
        Reply,
        obligation::{DemandDeclineInput, WireOk},
    },
    record::{Envelope, VerifyOptions, verify},
};

use super::super::{
    records,
    store::{
        self, DeclRecRow, DeclineRow, EEPS, IssuerDemandRow, OUTBOX, OutRow, PendingOutboxRow,
        SendState, decline_key, decline_rec_key, issuer_demand_key, out_key, pending_outbox_key,
    },
};
use crate::app::refused;

const DECLINE_RETRY_SECS: u64 = 30 * 24 * 60 * 60;

/// Signs and queues one `eep-decline` for `demand_record_id` under its own
/// fence. A repeat finds `decline:<demand_record_id>` and returns `Ok(())`
/// without signing again.
pub(crate) async fn store_and_queue<H: AppHost>(
    host: &H,
    demand_record_id: &str,
    demand_holder_did: &str,
    demand_payload: &EepDemandPayload,
    code: Option<DeclineCode>,
    reason: Option<LocalText>,
    now: u64,
) -> Reply<()> {
    store::ensure_eeps(host).await.map_err(Response::internal_error)?;
    store::ensure_outbox(host).await.map_err(Response::internal_error)?;
    let decl_key = decline_key(demand_record_id);
    if store::get_row::<H, DeclineRow>(host, EEPS, &decl_key)
        .await
        .map_err(Response::internal_error)?
        .is_some()
    {
        return Ok(());
    }

    let payload = EepDeclinePayload {
        answers: demand_record_id.to_string(),
        eep_id: demand_payload.eep_id.clone(),
        version: demand_payload.version,
        holder_did: demand_holder_did.to_string(),
        code,
        reason,
    };
    let envelope = records::sign_decline(host, &payload).await?;
    let decl_env =
        Envelope::from_json(&envelope).map_err(|e| Response::internal_error(e.to_string()))?;
    let verified = verify(&decl_env, &VerifyOptions::new(decl_env.issued_at_secs))
        .map_err(|e| Response::internal_error(e.to_string()))?;
    check_decline(&payload, &verified).map_err(EepError::into_response)?;

    let idempotency_key = format!("{demand_record_id}:decline");
    let pending = PendingOutboxRow {
        collection: EEPS.to_string(),
        answer_row_id: decl_key.clone(),
        created_at_secs: now,
    };
    store::put_row(host, OUTBOX, &pending_outbox_key(&idempotency_key), &pending)
        .await
        .map_err(Response::internal_error)?;

    let request = json!({
        "method": "obligation.deliver",
        "params": {
            "answers": demand_record_id,
            "records": [envelope],
        },
    })
    .to_string();
    let decline_row = DeclineRow {
        envelope,
        coded: code.is_some(),
        answer_by_secs: demand_payload.answer_by_secs,
        send: SendState {
            idempotency_key: idempotency_key.clone(),
            state: "sent".to_string(),
            receiver_mailbox: None,
            last_read_at_secs: 0,
            proofs: vec![],
            final_read: false,
        },
    };
    let declrec = DeclRecRow { demand_record_id: demand_record_id.to_string() };
    let out = OutRow {
        target: demand_payload.reply_to.clone(),
        method: "obligation.deliver".to_string(),
        request,
        retry_until_secs: now.saturating_add(DECLINE_RETRY_SECS),
        deposit_first: true,
    };

    let rows = vec![
        (decl_key, store::row_bytes(&decline_row).map_err(Response::internal_error)?),
        (
            decline_rec_key(&verified.record_id),
            store::row_bytes(&declrec).map_err(Response::internal_error)?,
        ),
        (out_key(&idempotency_key), store::row_bytes(&out).map_err(Response::internal_error)?),
    ];
    let clash = store::create_rows(host, EEPS, rows).await.map_err(Response::internal_error)?;
    if clash.is_some() {
        let _ = store::delete_row(host, OUTBOX, &pending_outbox_key(&idempotency_key)).await;
    }
    Ok(())
}

/// `demand.decline`: refuses a received demand on the issuer's side with an
/// optional person-authored reason. Allowed after `answer_by_secs` too.
pub(crate) async fn decline<H: AppHost>(host: &H, input: DemandDeclineInput) -> Reply<WireOk> {
    if let Some(reason) = &input.reason
        && reason.validate("reason", MAX_REASON_BYTES).is_err()
    {
        return Err(refused("eep-invalid"));
    }
    let now = clock::now_secs();
    store::ensure_eeps(host).await.map_err(Response::internal_error)?;
    let dmd_key = issuer_demand_key(&input.record_id);
    let Some(mut dmd) = store::get_row::<H, IssuerDemandRow>(host, EEPS, &dmd_key)
        .await
        .map_err(Response::internal_error)?
    else {
        return Err(refused("demand-unknown"));
    };
    if dmd.state != "received" {
        return Err(refused("demand-answered"));
    }
    let env =
        Envelope::from_json(&dmd.envelope).map_err(|e| Response::internal_error(e.to_string()))?;
    let demand_payload: EepDemandPayload =
        serde_json::from_value(env.payload).map_err(|e| Response::internal_error(e.to_string()))?;
    store_and_queue(
        host,
        &input.record_id,
        &dmd.holder_did,
        &demand_payload,
        None,
        input.reason,
        now,
    )
    .await?;
    dmd.state = "declined".to_string();
    dmd.answered_at_secs = Some(now);
    store::put_row(host, EEPS, &dmd_key, &dmd).await.map_err(Response::internal_error)?;
    Ok(WireOk {})
}
