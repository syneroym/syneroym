//! A's own reissue request and "Ask again" for either side.

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    admit, clock,
    eep::transfer::{EepEndorsementPayload, EepReissueRequestPayload},
    envelope::Response,
    method::{
        Reply,
        obligation::{AskAgainInput, WireOk},
    },
    paging,
    record::{self, Envelope, VerifiedRecord},
    signing,
};

use super::{
    super::{
        limits, records, refused,
        store::{
            self, HELD, LockAnswerRow, LockUse, OwnRequestRow, SendState, TakeRow, ask_key,
            lockanswer_key, lockuse_key, out_key, take_key,
        },
    },
    lock::locks_for_commitment,
    verify_signed,
};

/// Signs and queues A's own request for an endorsement that has had no
/// answer for 7 days, once. A repeat returns the stored row.
#[expect(clippy::too_many_arguments, reason = "a request is built from its lock and version")]
pub(crate) async fn create_own_request<H: AppHost>(
    host: &H,
    agreement: &str,
    commitment_id: &str,
    eep_id: &str,
    version: u32,
    eep_record: &str,
    endorsement_id: &str,
    endorsement_envelope: &str,
    version_envelope: &str,
    refusals: &[String],
    issuer_did: &str,
    valid_until_secs: u64,
    now: u64,
) -> Reply<OwnRequestRow> {
    if let Some(existing) = store::get_row::<H, OwnRequestRow>(host, HELD, &ask_key(endorsement_id))
        .await
        .map_err(Response::internal_error)?
    {
        return Ok(existing);
    }
    let reply_to = admit::service_id(host).await;
    let payload = EepReissueRequestPayload {
        eep_id: eep_id.to_string(),
        version,
        eep_record: eep_record.to_string(),
        endorsement: endorsement_id.to_string(),
        reply_to,
    };
    let request_envelope = records::sign_reissue_request(host, &payload).await?;
    let verified = verify_signed(&request_envelope)?;
    let record_id = verified.record_id.clone();
    let retry_until = super::take::own_end(valid_until_secs, now);
    let out = super::take::build_out(
        &request_envelope,
        version_envelope,
        endorsement_envelope,
        refusals,
        None,
        issuer_did,
        retry_until,
    );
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
        version_envelope: version_envelope.to_string(),
        endorsement_envelope: endorsement_envelope.to_string(),
        issuer_did: issuer_did.to_string(),
        refusals: refusals.to_vec(),
        valid_until_secs,
        first_deposit: None,
    };
    let rows = vec![
        (ask_key(endorsement_id), store::row_bytes(&row).map_err(Response::internal_error)?),
        (out_key(&send.idempotency_key), store::row_bytes(&out).map_err(Response::internal_error)?),
    ];
    let clash = store::create_rows(host, HELD, rows).await.map_err(Response::internal_error)?;
    if clash.is_some()
        && let Some(winner) =
            store::get_row::<H, OwnRequestRow>(host, HELD, &ask_key(endorsement_id))
                .await
                .map_err(Response::internal_error)?
    {
        return Ok(winner);
    }
    Ok(row)
}

/// `transfer.ask-again`: a person asks for a new request for the same
/// endorsement, at most once an hour.
pub(crate) async fn ask_again<H: AppHost>(host: &H, input: AskAgainInput) -> Reply<WireOk> {
    let now = clock::now_secs();
    let me = signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    if let Some(done) = ask_again_take(host, &input, &me, now).await? {
        return Ok(done);
    }
    if ask_again_own(host, &input, &me, now).await? {
        return Ok(WireOk {});
    }
    Err(refused("eep-not-held"))
}

async fn ask_again_take<H: AppHost>(
    host: &H,
    input: &AskAgainInput,
    me: &str,
    now: u64,
) -> Reply<Option<WireOk>> {
    let Some((id, mut row)) = find_take(host, &input.agreement, &input.commitment_id).await? else {
        return Ok(None);
    };
    if row.answer.is_some() {
        return Err(refused("already-answered"));
    }
    hourly_ask_limit(host, &id, me, now).await?;
    let endorsement = verify_signed(&row.endorsement_envelope)?;
    let payload: EepReissueRequestPayload = serde_json::from_value(
        Envelope::from_json(&row.request_envelope)
            .map_err(|e| Response::internal_error(e.to_string()))?
            .payload,
    )
    .map_err(|_| refused("eep-invalid"))?;
    let new_payload =
        EepReissueRequestPayload { reply_to: admit::service_id(host).await, ..payload };
    let request_envelope = records::sign_reissue_request(host, &new_payload).await?;
    let verified = verify_signed(&request_envelope)?;
    let valid_until = endorsement_valid_until(&endorsement)?;
    row.request_envelope = request_envelope.clone();
    row.request_record_id = verified.record_id.clone();
    row.send_count = 1;
    row.send = SendState::new(format!("{}:1", row.request_record_id));
    let out = super::take::build_out(
        &request_envelope,
        &row.version_envelope,
        &row.endorsement_envelope,
        &row.refusals,
        row.first_deposit.as_deref(),
        &endorsement.issuer,
        super::take::take_end(valid_until, now),
    );
    store::put_row(host, HELD, &take_key(&id), &row).await.map_err(Response::internal_error)?;
    store::put_row(host, HELD, &out_key(&row.send.idempotency_key), &out)
        .await
        .map_err(Response::internal_error)?;
    Ok(Some(WireOk {}))
}

async fn ask_again_own<H: AppHost>(
    host: &H,
    input: &AskAgainInput,
    me: &str,
    now: u64,
) -> Reply<bool> {
    for (eep_id, version, round, lock) in
        locks_for_commitment(host, &input.agreement, &input.commitment_id).await?
    {
        let Some(LockUse::Endorsed {
            envelope: endorsement_env,
            record_id: endorsement_id,
            valid_until_secs,
            ..
        }) = store::get_row::<H, LockUse>(host, HELD, &lockuse_key(&eep_id, version, round))
            .await
            .map_err(Response::internal_error)?
        else {
            continue;
        };
        if store::get_row::<H, LockAnswerRow>(host, HELD, &lockanswer_key(&eep_id, version, round))
            .await
            .map_err(Response::internal_error)?
            .is_some()
        {
            return Err(refused("already-answered"));
        }
        hourly_ask_limit(host, &endorsement_id, me, now).await?;
        let held =
            store::get_row::<H, store::HeldRow>(host, HELD, &store::held_key(&eep_id, version))
                .await
                .map_err(Response::internal_error)?
                .ok_or_else(|| refused("eep-not-held"))?;
        let held_env = Envelope::from_json(&held.envelope)
            .map_err(|e| Response::internal_error(e.to_string()))?;
        let eep_record =
            held_env.record_id().map_err(|e| Response::internal_error(e.to_string()))?;
        let endorsement = verify_signed(&endorsement_env)?;
        let reply_to = admit::service_id(host).await;
        let payload = EepReissueRequestPayload {
            eep_id: eep_id.clone(),
            version,
            eep_record,
            endorsement: endorsement_id.clone(),
            reply_to,
        };
        let request_envelope = records::sign_reissue_request(host, &payload).await?;
        let verified = verify_signed(&request_envelope)?;
        let send = SendState::new(format!("{}:1", verified.record_id));
        let out = super::take::build_out(
            &request_envelope,
            &held.envelope,
            &endorsement_env,
            &lock.refusals,
            None,
            &endorsement.issuer,
            super::take::own_end(valid_until_secs, now),
        );
        let existing = store::get_row::<H, OwnRequestRow>(host, HELD, &ask_key(&endorsement_id))
            .await
            .map_err(Response::internal_error)?;
        let row = OwnRequestRow {
            agreement: input.agreement.clone(),
            commitment_id: input.commitment_id.clone(),
            endorsement_id: endorsement_id.clone(),
            eep_id,
            version,
            request_envelope,
            request_record_id: verified.record_id.clone(),
            send: send.clone(),
            send_count: 1,
            created_at_secs: existing.as_ref().map_or(now, |r| r.created_at_secs),
            version_envelope: held.envelope.clone(),
            endorsement_envelope: endorsement_env.clone(),
            issuer_did: endorsement.issuer.clone(),
            refusals: lock.refusals.clone(),
            valid_until_secs,
            first_deposit: existing.as_ref().and_then(|r| r.first_deposit.clone()),
        };
        store::put_row(host, HELD, &out_key(&send.idempotency_key), &out)
            .await
            .map_err(Response::internal_error)?;
        store::put_row(host, HELD, &ask_key(&endorsement_id), &row)
            .await
            .map_err(Response::internal_error)?;
        return Ok(true);
    }
    Ok(false)
}

async fn hourly_ask_limit<H: AppHost>(
    host: &H,
    endorsement_id: &str,
    me: &str,
    now: u64,
) -> Reply<()> {
    let hash = record::content_digest("ask_", &json!({ "did": me }))
        .map(|s| s.chars().take(16).collect::<String>())
        .unwrap_or_default();
    limits::bump(
        host,
        &format!("hour:ask-again:{endorsement_id}:{hash}"),
        now,
        1,
        limits::Window::Hour,
    )
    .await
}

fn endorsement_valid_until(verified: &VerifiedRecord) -> Reply<u64> {
    let p: EepEndorsementPayload =
        serde_json::from_value(verified.payload.clone()).map_err(|_| refused("eep-invalid"))?;
    Ok(p.valid_until_secs)
}

async fn find_take<H: AppHost>(
    host: &H,
    agreement: &str,
    commitment_id: &str,
) -> Reply<Option<(String, TakeRow)>> {
    let rows: Vec<(String, TakeRow)> = paging::filter_map(host, HELD, None, |r| {
        let id = r.id.strip_prefix("take:")?;
        let row: TakeRow = serde_json::from_slice(&r.payload).ok()?;
        (row.agreement == agreement && row.commitment_id == commitment_id)
            .then(|| (id.to_string(), row))
    })
    .await
    .map_err(Response::internal_error)?;
    Ok(rows.into_iter().next())
}
