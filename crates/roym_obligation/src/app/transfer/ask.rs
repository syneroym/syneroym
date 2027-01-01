//! A's own reissue request and "Ask again" for either side.

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    admit, clock,
    eep::transfer::EepReissueRequestPayload,
    envelope::Response,
    method::{
        Reply,
        obligation::{AskAgainInput, WireOk},
    },
    record::Envelope,
    signing,
};

use super::{
    super::{
        limits, records, refused,
        store::{
            self, HELD, HeldRow, LockUse, OwnRequestRow, SendState, TakeRow, ask_key, held_key,
            lockuse_key, out_key, take_key,
        },
    },
    lock::locks_for_commitment,
    take::build_out,
    verify_signed,
};

pub(crate) async fn create_own_request<H: AppHost>(
    host: &H,
    agreement: &str,
    commitment_id: &str,
    eep_id: &str,
    version: u32,
    endorsement_id: &str,
    endorsement_envelope: &str,
    version_envelope: &str,
    refusals: &[String],
    issuer_did: &str,
    valid_until_secs: u64,
    now: u64,
) -> Reply<OwnRequestRow> {
    let reply_to = admit::service_id(host).await;
    let payload = EepReissueRequestPayload {
        eep_id: eep_id.to_string(),
        version,
        eep_record: crate::app::transfer::record_id_of(version_envelope)?,
        endorsement: endorsement_id.to_string(),
        reply_to,
    };
    let request_envelope = records::sign_reissue_request(host, &payload).await?;
    let verified = verify_signed(&request_envelope)?;
    let record_id = verified.record_id.clone();
    let retry_until = crate::app::transfer::take::take_end(valid_until_secs, now);
    let out = build_out(
        &record_id,
        &request_envelope,
        version_envelope,
        endorsement_envelope,
        refusals,
        None,
        issuer_did,
        retry_until,
    )?;
    let send = SendState::new(format!("{record_id}:1"));
    let row = OwnRequestRow {
        agreement: agreement.to_string(),
        commitment_id: commitment_id.to_string(),
        endorsement_id: endorsement_id.to_string(),
        eep_id: eep_id.to_string(),
        version,
        request_envelope,
        request_record_id: record_id.clone(),
        send: send.clone(),
        send_count: 1,
        created_at_secs: now,
    };
    let rows = vec![
        (ask_key(endorsement_id), store::row_bytes(&row).map_err(Response::internal_error)?),
        (out_key(&send.idempotency_key), store::row_bytes(&out).map_err(Response::internal_error)?),
    ];
    let clash = store::create_rows(host, HELD, rows).await.map_err(Response::internal_error)?;
    if clash.is_some() {
        if let Some(winner) =
            store::get_row::<H, OwnRequestRow>(host, HELD, &ask_key(endorsement_id))
                .await
                .map_err(Response::internal_error)?
        {
            return Ok(winner);
        }
    }
    Ok(row)
}

/// `transfer.ask-again`: a person asks for a new request for the same
/// endorsement, at most once an hour.
pub(crate) async fn ask_again<H: AppHost>(host: &H, input: AskAgainInput) -> Reply<WireOk> {
    let now = clock::now_secs();
    let me = signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    // B's take row first.
    if let Some((id, mut row)) = find_take(host, &input.agreement, &input.commitment_id).await? {
        limits::bump(
            host,
            &format!("hour:ask-again:{id}:{}", hash(&me)),
            now,
            1,
            limits::Window::Hour,
        )
        .await?;
        let payload: EepReissueRequestPayload = serde_json::from_value(
            Envelope::from_json(&row.request_envelope)
                .map_err(|e| Response::internal_error(e.to_string()))?
                .payload,
        )
        .map_err(|_| refused("eep-invalid"))?;
        let new_request = records::sign_reissue_request(host, &payload).await?;
        let verified = verify_signed(&new_request)?;
        row.request_envelope = new_request;
        row.request_record_id = verified.record_id.clone();
        row.send_count = row.send_count.saturating_add(1);
        row.send = SendState::new(format!("{}:{}", row.request_record_id, row.send_count));
        let endorsement = verify_signed(&row.endorsement_envelope)?;
        let valid_until = serde_json::from_value::<
            syneroym_roym_core::eep::transfer::EepEndorsementPayload,
        >(endorsement.payload.clone())
        .map_err(|_| refused("eep-invalid"))?
        .valid_until_secs;
        let version_env = find_version_env(host, &row.eep_id, row.version).await?;
        let out = build_out(
            &row.request_record_id,
            &row.request_envelope,
            &version_env,
            &row.endorsement_envelope,
            &row.refusals,
            row.first_deposit.as_deref(),
            &endorsement.issuer,
            crate::app::transfer::take::take_end(valid_until, now),
        )?;
        let rows = vec![
            (take_key(&id), store::row_bytes(&row).map_err(Response::internal_error)?),
            (
                out_key(&row.send.idempotency_key),
                store::row_bytes(&out).map_err(Response::internal_error)?,
            ),
        ];
        store::create_rows(host, HELD, rows).await.map_err(Response::internal_error)?;
        return Ok(WireOk {});
    }
    // A's own request.
    for (eep_id, version, round, _) in
        locks_for_commitment(host, &input.agreement, &input.commitment_id).await?
    {
        if let Some(LockUse::Endorsed {
            record_id: endorsement_id,
            envelope: endorsement_env,
            valid_until_secs,
            after_refusals,
            ..
        }) = store::get_row::<H, LockUse>(host, HELD, &lockuse_key(&eep_id, version, round))
            .await
            .map_err(Response::internal_error)?
        {
            limits::bump(
                host,
                &format!("hour:ask-again:{endorsement_id}:{}", hash(&me)),
                now,
                1,
                limits::Window::Hour,
            )
            .await?;
            let version_env = find_version_env(host, &eep_id, version).await?;
            let endorsement = verify_signed(&endorsement_env)?;
            create_own_request(
                host,
                &input.agreement,
                &input.commitment_id,
                &eep_id,
                version,
                &endorsement_id,
                &endorsement_env,
                &version_env,
                &after_refusals,
                &endorsement.issuer,
                valid_until_secs,
                now,
            )
            .await?;
            return Ok(WireOk {});
        }
    }
    Err(refused("eep-not-held"))
}

async fn find_version_env<H: AppHost>(host: &H, eep_id: &str, version: u32) -> Reply<String> {
    store::get_row::<H, HeldRow>(host, HELD, &held_key(eep_id, version))
        .await
        .map_err(Response::internal_error)?
        .map(|r| r.envelope)
        .ok_or_else(|| refused("eep-not-held"))
}

async fn find_take<H: AppHost>(
    host: &H,
    agreement: &str,
    commitment_id: &str,
) -> Reply<Option<(String, TakeRow)>> {
    let rows: Vec<(String, TakeRow)> =
        syneroym_roym_core::paging::filter_map(host, HELD, None, |r| {
            let id = r.id.strip_prefix("take:")?;
            let row: TakeRow = serde_json::from_slice(&r.payload).ok()?;
            (row.agreement == agreement && row.commitment_id == commitment_id)
                .then(|| (id.to_string(), row))
        })
        .await
        .map_err(Response::internal_error)?;
    Ok(rows.into_iter().next())
}

fn hash(s: &str) -> String {
    syneroym_roym_core::record::content_digest("a_", &json!({ "p": s })).unwrap_or_default()
}
