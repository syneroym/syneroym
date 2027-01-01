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
    record::{self, Envelope},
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
    let version_verified = verify_signed(&input.version)?;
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
    check_refusals(host, &endorsement_payload, &input.refusals, now).await?;

    let reply_to = admit::service_id(host).await;
    let request_payload = EepReissueRequestPayload {
        eep_id: endorsement_payload.eep_id.clone(),
        version: endorsement_payload.version,
        eep_record: endorsement_payload.eep_record.clone(),
        endorsement: endorsement_id.clone(),
        reply_to,
    };
    let request_envelope = records::sign_reissue_request(host, &request_payload).await?;
    let request_verified = verify_signed(&request_envelope)?;
    check_reissue_request(&request_payload, &request_verified, &endorsement_verified)
        .map_err(eep::EepError::into_response)?;
    let request_record_id = request_verified.record_id.clone();
    let retry_until = take_end(endorsement_payload.valid_until_secs, now);
    let out = build_out(
        &request_record_id,
        &request_envelope,
        &input.version,
        &input.endorsement,
        &input.refusals,
        None,
        &endorsement_verified.issuer,
        retry_until,
    )?;
    let send = SendState::new(format!("{request_record_id}:1"));
    let row = TakeRow {
        endorsement_envelope: input.endorsement.clone(),
        endorsement_id: endorsement_id.clone(),
        eep_id: endorsement_payload.eep_id.clone(),
        version: endorsement_payload.version,
        eep_record: endorsement_payload.eep_record.clone(),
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
    };
    let rows = vec![
        (take_key(&endorsement_id), store::row_bytes(&row).map_err(Response::internal_error)?),
        (out_key(&send.idempotency_key), store::row_bytes(&out).map_err(Response::internal_error)?),
    ];
    let clash = store::create_rows(host, HELD, rows).await.map_err(Response::internal_error)?;
    if clash.is_some() {
        if let Some(winner) = store::get_row::<H, TakeRow>(host, HELD, &take_key(&endorsement_id))
            .await
            .map_err(Response::internal_error)?
        {
            return Ok(TakeOutput { request_record_id: winner.request_record_id });
        }
        return Err(refused("eep-invalid"));
    }
    Ok(TakeOutput { request_record_id })
}

/// Checks that the supplied refusal envelopes are exactly the ids the
/// endorsement names, each signed by the issuer for this version.
async fn check_refusals<H: AppHost>(
    host: &H,
    endorsement: &EepEndorsementPayload,
    refusals: &[String],
    now: u64,
) -> Reply<()> {
    if refusals.len() != endorsement.after_refusals.len() {
        return Err(refused("eep-invalid"));
    }
    let mut ids = Vec::new();
    for text in refusals {
        let env = Envelope::from_json(text).map_err(|_| refused("eep-invalid"))?;
        let id = env.record_id().map_err(|_| refused("eep-invalid"))?;
        if !endorsement.after_refusals.iter().any(|r| r == &id) {
            return Err(refused("eep-invalid"));
        }
        ids.push(id);
    }
    ids.sort();
    let mut expected = endorsement.after_refusals.clone();
    expected.sort();
    if ids != expected {
        return Err(refused("eep-invalid"));
    }
    let mut unique = endorsement.after_refusals.clone();
    unique.sort();
    unique.dedup();
    if unique.len() != endorsement.after_refusals.len() {
        return Err(refused("eep-invalid"));
    }
    for text in refusals {
        let env = Envelope::from_json(text).map_err(|_| refused("eep-invalid"))?;
        if env.record_type != record::RECORD_EEP_REISSUE_REFUSAL
            || env.issuer != endorsement.issuer_did
        {
            return Err(refused("eep-invalid"));
        }
        let verified = records::verify_with_revocations(
            host,
            text,
            now,
            &[&endorsement.issuer_did, &endorsement.from_did],
        )
        .await?;
        let p: eep::transfer::EepReissueRefusalPayload =
            serde_json::from_value(verified.payload.clone()).map_err(|_| refused("eep-invalid"))?;
        eep::transfer::check_refusal(&p, &verified).map_err(eep::EepError::into_response)?;
        if p.eep_id != endorsement.eep_id
            || p.version != endorsement.version
            || p.eep_record != endorsement.eep_record
            || p.issuer_did != endorsement.issuer_did
        {
            return Err(refused("eep-invalid"));
        }
        let one_endorsement = match p.reason {
            eep::transfer::RefusalReason::EepExpired
            | eep::transfer::RefusalReason::EndorsementEnded
            | eep::transfer::RefusalReason::VersionUnknown => true,
            eep::transfer::RefusalReason::EepClaimed => {
                matches!(p.used_by, Some(eep::transfer::UsedBy::Agreement { .. }))
            }
            _ => false,
        };
        if !one_endorsement || p.endorsement.is_none() {
            return Err(refused("eep-invalid"));
        }
    }
    Ok(())
}

pub(crate) fn build_out(
    request_record_id: &str,
    request_envelope: &str,
    version_envelope: &str,
    endorsement_envelope: &str,
    refusals: &[String],
    first_deposit: Option<&str>,
    target: &str,
    retry_until_secs: u64,
) -> Reply<OutRow> {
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
    let _ = request_record_id;
    Ok(OutRow {
        target: target.to_string(),
        method: "obligation.reissue".to_string(),
        request,
        retry_until_secs,
        deposit_first: true,
    })
}
