//! `obligation.take`: B checks the endorsement, signs the reissue request and
//! sends it to the issuer.

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    admit, clock,
    eep::{
        self,
        transfer::{
            EepEndorsementPayload, EepReissueRequestPayload, check_endorsement,
            check_reissue_request,
        },
    },
    envelope::Response,
    method::{
        Reply,
        obligation::{TakeInput, TakeOutput},
    },
    signing,
};

use super::{
    super::{
        records, refused,
        store::{self, HELD, OutRow, SendState, TakeRow, out_key, take_key},
    },
    verify_signed,
};

pub(crate) fn take_end(valid_until_secs: u64, now: u64) -> u64 {
    valid_until_secs.min(now.saturating_add(7 * 24 * 60 * 60))
}

/// Retry end for A's own request: after the endorsement's end date the call
/// still runs for 30 days so the issuer's late answer can return.
pub(crate) fn own_end(valid_until_secs: u64, now: u64) -> u64 {
    if now < valid_until_secs {
        take_end(valid_until_secs, now)
    } else {
        now.saturating_add(30 * 24 * 60 * 60)
    }
}

pub(crate) async fn take<H: AppHost>(host: &H, input: TakeInput) -> Reply<TakeOutput> {
    let now = clock::now_secs();
    store::ensure_held(host).await.map_err(Response::internal_error)?;
    let me = signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    let endorsement_verified = verify_signed(&input.endorsement)?;
    let endorsement_payload: EepEndorsementPayload =
        serde_json::from_value(endorsement_verified.payload.clone())
            .map_err(|_| refused("eep-invalid"))?;
    let endorsement_id = endorsement_verified.record_id.clone();
    if let Some(row) = store::get_row::<H, TakeRow>(host, HELD, &take_key(&endorsement_id))
        .await
        .map_err(Response::internal_error)?
    {
        return Ok(TakeOutput { request_record_id: row.request_record_id });
    }
    let (version_verified, version_payload) =
        records::verify_eep(host, &input.version, now).await?;
    check_endorsement(&endorsement_payload, &endorsement_verified, &version_verified)
        .map_err(eep::EepError::into_response)?;
    if endorsement_payload.to_did != me {
        return Err(refused("not-holder"));
    }
    if endorsement_payload.agreement != input.agreement
        || endorsement_payload.commitment_id != input.commitment_id
    {
        return Err(refused("eep-invalid"));
    }
    let supplied_ids = super::check_refusal_envelopes(
        host,
        &input.refusals,
        &endorsement_payload.eep_id,
        endorsement_payload.version,
        &endorsement_payload.eep_record,
        &endorsement_payload.issuer_did,
        now,
    )
    .await?;
    let mut supplied_sorted = supplied_ids.clone();
    supplied_sorted.sort();
    let mut named_sorted = endorsement_payload.after_refusals.clone();
    named_sorted.sort();
    if supplied_sorted != named_sorted {
        return Err(refused("eep-invalid"));
    }

    let request_record_id = store_take(
        host,
        &input,
        &endorsement_payload,
        &version_payload.issuer_address,
        &endorsement_id,
        now,
    )
    .await?;
    Ok(TakeOutput { request_record_id })
}

async fn store_take<H: AppHost>(
    host: &H,
    input: &TakeInput,
    endorsement_payload: &EepEndorsementPayload,
    issuer_address: &str,
    endorsement_id: &str,
    now: u64,
) -> Reply<String> {
    let reply_to = admit::service_id(host).await;
    let request_payload = EepReissueRequestPayload {
        eep_id: endorsement_payload.eep_id.clone(),
        version: endorsement_payload.version,
        eep_record: endorsement_payload.eep_record.clone(),
        endorsement: endorsement_id.to_string(),
        reply_to,
    };
    let request_envelope = records::sign_reissue_request(host, &request_payload).await?;
    let request_verified = verify_signed(&request_envelope)?;
    check_reissue_request(&request_payload, &request_verified, &verify_signed(&input.endorsement)?)
        .map_err(eep::EepError::into_response)?;
    let request_record_id = request_verified.record_id.clone();
    let retry_until = take_end(endorsement_payload.valid_until_secs, now);
    let out = build_out(
        &request_envelope,
        &input.version,
        &input.endorsement,
        &input.refusals,
        None,
        issuer_address,
        retry_until,
    );
    let send = SendState::new(format!("{request_record_id}:1"));
    let row = TakeRow {
        endorsement_envelope: input.endorsement.clone(),
        endorsement_id: endorsement_id.to_string(),
        version_envelope: input.version.clone(),
        eep_id: endorsement_payload.eep_id.clone(),
        version: endorsement_payload.version,
        eep_record: endorsement_payload.eep_record.clone(),
        issuer_did: endorsement_payload.issuer_did.clone(),
        refusals: input.refusals.clone(),
        agreement: input.agreement.clone(),
        commitment_id: input.commitment_id.clone(),
        request_envelope,
        request_record_id: request_record_id.clone(),
        send: send.clone(),
        send_count: 1,
        first_deposit: None,
        answer: None,
        closing_version: None,
        created_at_secs: now,
    };
    let rows = vec![
        (take_key(endorsement_id), store::row_bytes(&row).map_err(Response::internal_error)?),
        (out_key(&send.idempotency_key), store::row_bytes(&out).map_err(Response::internal_error)?),
    ];
    let clash = store::create_rows(host, HELD, rows).await.map_err(Response::internal_error)?;
    if clash.is_some() {
        if let Some(winner) = store::get_row::<H, TakeRow>(host, HELD, &take_key(endorsement_id))
            .await
            .map_err(Response::internal_error)?
        {
            return Ok(winner.request_record_id);
        }
        return Err(refused("eep-invalid"));
    }
    Ok(request_record_id)
}

/// Builds the queued `obligation.reissue` call for one request.
pub(crate) fn build_out(
    request_envelope: &str,
    version_envelope: &str,
    endorsement_envelope: &str,
    refusals: &[String],
    first_deposit: Option<&str>,
    target: &str,
    retry_until_secs: u64,
) -> OutRow {
    let request = json!({
        "method": "obligation.reissue",
        "params": {
            "request": request_envelope,
            "version": version_envelope,
            "endorsement": endorsement_envelope,
            "refusals": refusals,
            "first_deposit": first_deposit,
        },
    })
    .to_string();
    OutRow {
        target: target.to_string(),
        method: "obligation.reissue".to_string(),
        request,
        retry_until_secs,
        deposit_first: true,
    }
}
