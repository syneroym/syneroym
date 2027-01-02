//! Acceptance of transfer records on A's and B's nodes: a closing
//! or transferred version, split parts, and refusals.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    eep::{
        self, Cause, EepError, EepPayload,
        requests::EepDeclinePayload,
        transfer::{
            EepEndorsementPayload, EepReissueRefusalPayload, check_refusal, refusal_answers,
        },
    },
    envelope::Response,
    method::Reply,
    paging,
    record::{self, Envelope, VerifiedRecord},
    signing,
};

use super::{
    super::{
        fork,
        store::{
            self, HELD, HeldRow, LockAnswerRow, LockFreeRow, LockUse, StoredAnswer, TakeRow,
            held_key, lockanswer_key, lockfree_key, lockuse_key, take_key,
        },
    },
    DeliveryDrop, deliver_store, store_held_and_ack,
};

pub(crate) enum Accept {
    Taken { revocation: String, fork: bool },
}

/// Accepts an EEP version that passes an endorsement. Called before the
/// ordinary chain rules by both `receive` and `deliver`.
pub(crate) async fn accept_eep_local<H: AppHost>(
    host: &H,
    verified: &VerifiedRecord,
    payload: &EepPayload,
    text: &str,
    now: u64,
) -> Reply<Option<Accept>> {
    accept_eep(host, verified, payload, text, now, true).await
}

pub(crate) async fn accept_eep_deliver<H: AppHost>(
    host: &H,
    verified: &VerifiedRecord,
    payload: &EepPayload,
    text: &str,
    now: u64,
) -> Reply<Option<Accept>> {
    accept_eep(host, verified, payload, text, now, false).await
}

async fn accept_eep<H: AppHost>(
    host: &H,
    verified: &VerifiedRecord,
    payload: &EepPayload,
    text: &str,
    now: u64,
    local: bool,
) -> Reply<Option<Accept>> {
    if let Cause::SplitPart { parent, parent_version, .. } = &payload.cause {
        if payload.version != 1 {
            return Ok(None);
        }
        return accept_part(host, verified, payload, text, now, local, parent, *parent_version)
            .await;
    }
    let endorsement_id = match &payload.cause {
        Cause::Transferred { endorsement } => endorsement.clone(),
        Cause::Split { endorsement: Some(endorsement), .. } => endorsement.clone(),
        _ => return Ok(None),
    };
    if payload.version <= 1 {
        return Ok(None);
    }
    if let Some(accept) =
        accept_for_take(host, verified, payload, text, now, local, &endorsement_id).await?
    {
        return Ok(Some(accept));
    }
    if let Some(accept) =
        accept_for_lock(host, verified, payload, text, now, local, &endorsement_id).await?
    {
        return Ok(Some(accept));
    }
    Ok(None)
}

async fn accept_for_take<H: AppHost>(
    host: &H,
    verified: &VerifiedRecord,
    payload: &EepPayload,
    text: &str,
    now: u64,
    local: bool,
    endorsement_id: &str,
) -> Reply<Option<Accept>> {
    let Some((id, mut take)) = find_take(host, endorsement_id).await? else {
        return Ok(None);
    };
    if payload.version != take.version + 1
        || payload.prior.as_deref() != Some(take.eep_record.as_str())
    {
        return Ok(None);
    }
    let (prior, _) = verify_eep_any(host, &take.version_envelope, now).await?;
    eep::check_chain_step(&prior, verified).map_err(eep::EepError::into_response)?;
    let endorsement_env = Envelope::from_json(&take.endorsement_envelope)
        .map_err(|e| Response::internal_error(e.to_string()))?;
    let endorsement_payload: EepEndorsementPayload =
        serde_json::from_value(endorsement_env.payload).map_err(|_| {
            EepError::EndorsementShape("invalid endorsement".to_string()).into_response()
        })?;
    eep::transfer::version_matches_endorsement(payload, &endorsement_payload, endorsement_id)
        .map_err(EepError::into_response)?;
    if matches!(payload.cause, Cause::Split { .. }) {
        take.closing_version = Some(text.to_string());
        take.answer = Some(StoredAnswer {
            kind: "reissued".to_string(),
            record_id: verified.record_id.clone(),
            reason: None,
            envelopes: vec![text.to_string()],
        });
        store::put_row(host, HELD, &take_key(&id), &take)
            .await
            .map_err(Response::internal_error)?;
        return Ok(Some(Accept::Taken { revocation: records_word(verified), fork: false }));
    }
    let (revocation, is_fork) = if local {
        store_held_and_ack(host, verified, payload, text, now).await?
    } else {
        deliver_store(host, verified, payload, text, now).await.map_err(drop_to_response)?;
        (records_word(verified), false)
    };
    if let Some(mut take) = store::get_row::<H, TakeRow>(host, HELD, &take_key(&id))
        .await
        .map_err(Response::internal_error)?
    {
        take.answer = Some(StoredAnswer {
            kind: "reissued".to_string(),
            record_id: verified.record_id.clone(),
            reason: None,
            envelopes: vec![text.to_string()],
        });
        store::put_row(host, HELD, &take_key(&id), &take)
            .await
            .map_err(Response::internal_error)?;
    }
    Ok(Some(Accept::Taken { revocation, fork: is_fork }))
}

async fn accept_for_lock<H: AppHost>(
    host: &H,
    verified: &VerifiedRecord,
    payload: &EepPayload,
    text: &str,
    now: u64,
    local: bool,
    endorsement_id: &str,
) -> Reply<Option<Accept>> {
    let Some((round, eep_id, version, _)) = find_lockuse(host, endorsement_id).await? else {
        return Ok(None);
    };
    if payload.eep_id != eep_id || payload.version != version + 1 {
        return Ok(None);
    }
    let Some(held) = store::get_row::<H, HeldRow>(host, HELD, &held_key(&eep_id, version))
        .await
        .map_err(Response::internal_error)?
    else {
        return Ok(None);
    };
    let (prior, _) = verify_eep_any(host, &held.envelope, now).await?;
    if payload.prior.as_deref() != Some(prior.record_id.as_str()) {
        return Ok(None);
    }
    eep::check_chain_step(&prior, verified).map_err(eep::EepError::into_response)?;
    let use_row = store::get_row::<H, LockUse>(host, HELD, &lockuse_key(&eep_id, version, round))
        .await
        .map_err(Response::internal_error)?;
    let Some(LockUse::Endorsed { envelope: endorsement_env, .. }) = use_row else {
        return Ok(None);
    };
    let endorsement_env = Envelope::from_json(&endorsement_env)
        .map_err(|e| Response::internal_error(e.to_string()))?;
    let endorsement_payload: EepEndorsementPayload =
        serde_json::from_value(endorsement_env.payload).map_err(|_| {
            EepError::EndorsementShape("invalid endorsement".to_string()).into_response()
        })?;
    eep::transfer::version_matches_endorsement(payload, &endorsement_payload, endorsement_id)
        .map_err(EepError::into_response)?;
    let is_closing = matches!(payload.cause, Cause::Split { .. });
    let (revocation, is_fork) = if is_closing {
        store_quiet(host, verified, payload, text, now).await?;
        (records_word(verified), false)
    } else if local {
        store_held_and_ack(host, verified, payload, text, now).await?
    } else {
        deliver_store(host, verified, payload, text, now).await.map_err(drop_to_response)?;
        (records_word(verified), false)
    };
    let key = lockanswer_key(&eep_id, version, round);
    if store::get_row::<H, LockAnswerRow>(host, HELD, &key)
        .await
        .map_err(Response::internal_error)?
        .is_none()
    {
        let row = LockAnswerRow {
            kind: "version".to_string(),
            record_id: verified.record_id.clone(),
            envelope: text.to_string(),
            envelopes: vec![text.to_string()],
            reason: None,
        };
        let _ = store::create_rows(
            host,
            HELD,
            vec![(key, store::row_bytes(&row).map_err(Response::internal_error)?)],
        )
        .await
        .map_err(Response::internal_error)?;
    }
    Ok(Some(Accept::Taken { revocation, fork: is_fork }))
}

#[expect(
    clippy::too_many_arguments,
    reason = "acceptance reads the part, closing row and store fields"
)]
async fn accept_part<H: AppHost>(
    host: &H,
    verified: &VerifiedRecord,
    payload: &EepPayload,
    text: &str,
    now: u64,
    local: bool,
    parent: &str,
    parent_version: u32,
) -> Reply<Option<Accept>> {
    let Cause::SplitPart { part, parts, .. } = &payload.cause else { return Ok(None) };
    let closing_version = parent_version.saturating_add(1);
    // A's node: the closing version is in held:.
    if let Some(closing) =
        store::get_row::<H, HeldRow>(host, HELD, &held_key(parent, closing_version))
            .await
            .map_err(Response::internal_error)?
    {
        let closing_env = Envelope::from_json(&closing.envelope)
            .map_err(|e| Response::internal_error(e.to_string()))?;
        let closing_payload =
            eep::parse_payload(&closing_env.payload).map_err(eep::EepError::into_response)?;
        if let Cause::Split { parts: ref list, endorsement: Some(endorsement), .. } =
            closing_payload.cause
            && closing_payload.version == closing_version
            && part_matches(list, *part, *parts, payload)
        {
            let (revocation, is_fork) =
                store_part(host, verified, payload, text, now, local).await?;
            if let Some((round, eep_id, version, _)) = find_lockuse(host, &endorsement).await?
                && eep_id == parent
                && version + 1 == closing_version
            {
                let key = lockanswer_key(&eep_id, version, round);
                if let Some(mut answer) = store::get_row::<H, LockAnswerRow>(host, HELD, &key)
                    .await
                    .map_err(Response::internal_error)?
                    && !answer.envelopes.contains(&text.to_string())
                {
                    answer.envelopes.push(text.to_string());
                    if answer.envelope.is_empty() {
                        answer.envelope = text.to_string();
                    }
                    store::put_row(host, HELD, &key, &answer)
                        .await
                        .map_err(Response::internal_error)?;
                }
            }
            return Ok(Some(Accept::Taken { revocation, fork: is_fork }));
        }
    }
    accept_part_on_take(host, verified, payload, text, now, local, parent).await
}

async fn accept_part_on_take<H: AppHost>(
    host: &H,
    verified: &VerifiedRecord,
    payload: &EepPayload,
    text: &str,
    now: u64,
    local: bool,
    parent: &str,
) -> Reply<Option<Accept>> {
    let Cause::SplitPart { part, parts, parent_version, .. } = &payload.cause else {
        return Ok(None);
    };
    let closing_version = parent_version.saturating_add(1);
    let Some((id, mut take)) = find_take_by_closing(host, parent, closing_version).await? else {
        return Ok(None);
    };
    let Some(closing_text) = take.closing_version.clone() else { return Ok(None) };
    let closing_env =
        Envelope::from_json(&closing_text).map_err(|e| Response::internal_error(e.to_string()))?;
    let closing_payload =
        eep::parse_payload(&closing_env.payload).map_err(eep::EepError::into_response)?;
    let me = signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    if payload.holder_did != me {
        return Ok(None);
    }
    if let Cause::Split { parts: ref list, endorsement: Some(_), .. } = closing_payload.cause
        && part_matches(list, *part, *parts, payload)
    {
        let (revocation, is_fork) = store_part(host, verified, payload, text, now, local).await?;
        if let Some(answer) = take.answer.as_mut()
            && !answer.envelopes.contains(&text.to_string())
        {
            answer.envelopes.push(text.to_string());
        }
        store::put_row(host, HELD, &take_key(&id), &take)
            .await
            .map_err(Response::internal_error)?;
        return Ok(Some(Accept::Taken { revocation, fork: is_fork }));
    }
    Ok(None)
}

fn part_matches(list: &[eep::SplitPartRef], part: u32, parts: u32, payload: &EepPayload) -> bool {
    let Some(idx) = part.checked_sub(1).and_then(|i| usize::try_from(i).ok()) else {
        return false;
    };
    let Some(entry) = list.get(idx) else { return false };
    u32::try_from(list.len()).ok() == Some(parts)
        && entry.eep_id == payload.eep_id
        && entry.face_value_minor == payload.face_value_minor
        && entry.holder_did == payload.holder_did
}

async fn store_part<H: AppHost>(
    host: &H,
    verified: &VerifiedRecord,
    payload: &EepPayload,
    text: &str,
    now: u64,
    local: bool,
) -> Reply<(String, bool)> {
    let me = signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    let mine = payload.holder_did == me;
    if mine {
        if local {
            store_held_and_ack(host, verified, payload, text, now).await
        } else {
            deliver_store(host, verified, payload, text, now).await.map_err(drop_to_response)?;
            Ok((records_word(verified), false))
        }
    } else {
        store_quiet(host, verified, payload, text, now).await?;
        Ok((records_word(verified), false))
    }
}

/// Stores a held row with no acknowledgement (a closing version or a part
/// that names another holder).
async fn store_quiet<H: AppHost>(
    host: &H,
    verified: &VerifiedRecord,
    payload: &EepPayload,
    text: &str,
    now: u64,
) -> Reply<()> {
    let key = held_key(&payload.eep_id, payload.version);
    if let Some(existing) =
        store::get_row::<H, HeldRow>(host, HELD, &key).await.map_err(Response::internal_error)?
    {
        if existing.envelope != text {
            let existing_id = fork::record_id_of(&existing.envelope);
            fork::record_fork(
                host,
                HELD,
                fork::ForkDetails {
                    eep_id: &payload.eep_id,
                    version: payload.version,
                    existing_record_id: &existing_id,
                    existing_version: payload.version,
                    other_record_id: &verified.record_id,
                    other_envelope: text,
                },
                now,
            )
            .await?;
        }
        return Ok(());
    }
    let held = HeldRow {
        envelope: text.to_string(),
        eep_id: payload.eep_id.clone(),
        version: payload.version,
        holder_did: payload.holder_did.clone(),
        issuer_did: payload.issuer_did.clone(),
        issuer_address: payload.issuer_address.clone(),
        status: payload.status.as_str().to_string(),
        expires_at_secs: payload.expires_at_secs,
        revocation: records_word(verified),
    };
    let _ = store::create_rows(
        host,
        HELD,
        vec![(key, store::row_bytes(&held).map_err(Response::internal_error)?)],
    )
    .await
    .map_err(Response::internal_error)?;
    Ok(())
}

async fn find_take<H: AppHost>(host: &H, endorsement_id: &str) -> Reply<Option<(String, TakeRow)>> {
    let key = take_key(endorsement_id);
    Ok(store::get_row::<H, TakeRow>(host, HELD, &key)
        .await
        .map_err(Response::internal_error)?
        .map(|row| (endorsement_id.to_string(), row)))
}

async fn find_take_by_closing<H: AppHost>(
    host: &H,
    eep_id: &str,
    parent_version: u32,
) -> Reply<Option<(String, TakeRow)>> {
    let rows: Vec<(String, TakeRow)> = paging::filter_map(host, HELD, None, |r| {
        let id = r.id.strip_prefix("take:")?;
        let row: TakeRow = serde_json::from_slice(&r.payload).ok()?;
        row.closing_version.as_ref()?;
        Some((id.to_string(), row))
    })
    .await
    .map_err(Response::internal_error)?;
    for (id, row) in rows {
        if let Some(text) = &row.closing_version
            && let Ok(env) = Envelope::from_json(text)
            && let Ok(p) = eep::parse_payload(&env.payload)
            && p.eep_id == eep_id
            && p.version == parent_version
        {
            return Ok(Some((id, row)));
        }
    }
    Ok(None)
}

async fn find_lockuse<H: AppHost>(
    host: &H,
    endorsement_id: &str,
) -> Reply<Option<(u32, String, u32, String)>> {
    let rows = paging::filter_map(host, HELD, None, |r| {
        let rest = r.id.strip_prefix("lockuse:")?;
        let mut parts = rest.rsplitn(3, ':');
        let round = parts.next()?.parse::<u32>().ok()?;
        let version = parts.next()?.parse::<u32>().ok()?;
        let eep_id = parts.next()?.to_string();
        let use_row: LockUse = serde_json::from_slice(&r.payload).ok()?;
        if let LockUse::Endorsed { record_id, envelope, .. } = &use_row
            && record_id == endorsement_id
        {
            return Some((round, eep_id, version, envelope.clone()));
        }
        None
    })
    .await
    .map_err(Response::internal_error)?;
    Ok(rows.into_iter().next())
}

/// Accepts an `eep-reissue-refusal` delivered to A or B.
pub(crate) async fn accept_refusal<H: AppHost>(
    host: &H,
    text: &str,
    now: u64,
) -> Result<(), DeliveryDrop> {
    let env = Envelope::from_json(text).map_err(|_| DeliveryDrop::Invalid)?;
    if env.record_type != record::RECORD_EEP_REISSUE_REFUSAL {
        return Err(DeliveryDrop::Invalid);
    }
    let payload: EepReissueRefusalPayload =
        serde_json::from_value(env.payload.clone()).map_err(|_| DeliveryDrop::Invalid)?;
    let verified = super::super::records::verify_with_revocations(
        host,
        text,
        now,
        &[&payload.issuer_did, &payload.holder_did],
    )
    .await
    .map_err(|_| DeliveryDrop::Invalid)?;
    check_refusal(&payload, &verified).map_err(|_| DeliveryDrop::Invalid)?;
    if verified.issuer != payload.issuer_did {
        return Err(DeliveryDrop::Invalid);
    }
    let takes_matched = answer_takes(host, &payload, &verified, text).await?;
    let answered_round = answer_lock_rounds(host, &payload, &verified, text, now).await?;
    if takes_matched || answered_round { Ok(()) } else { Err(DeliveryDrop::Invalid) }
}

async fn answer_takes<H: AppHost>(
    host: &H,
    payload: &EepReissueRefusalPayload,
    verified: &VerifiedRecord,
    text: &str,
) -> Result<bool, DeliveryDrop> {
    let takes: Vec<(String, TakeRow)> = paging::filter_map(host, HELD, None, |r| {
        let id = r.id.strip_prefix("take:")?;
        let row: TakeRow = serde_json::from_slice(&r.payload).ok()?;
        (row.eep_id == payload.eep_id
            && row.version == payload.version
            && refusal_answers(payload, &row.endorsement_id))
        .then(|| (id.to_string(), row))
    })
    .await
    .map_err(|e| DeliveryDrop::Internal(e.to_string()))?;
    let mut matched = false;
    for (id, mut take) in takes {
        if payload.issuer_did != take.issuer_did {
            continue;
        }
        matched = true;
        if take.answer.is_some() {
            continue;
        }
        take.answer = Some(StoredAnswer {
            kind: "refused".to_string(),
            record_id: verified.record_id.clone(),
            reason: Some(payload.reason.as_str().to_string()),
            envelopes: vec![text.to_string()],
        });
        store::put_row(host, HELD, &take_key(&id), &take)
            .await
            .map_err(|e| DeliveryDrop::Internal(e.to_string()))?;
    }
    Ok(matched)
}

async fn answer_lock_rounds<H: AppHost>(
    host: &H,
    payload: &EepReissueRefusalPayload,
    verified: &VerifiedRecord,
    text: &str,
    now: u64,
) -> Result<bool, DeliveryDrop> {
    let mut answered = false;
    for round in 1..=u32::MAX {
        let key = lockuse_key(&payload.eep_id, payload.version, round);
        match store::get_row::<H, LockUse>(host, HELD, &key)
            .await
            .map_err(DeliveryDrop::Internal)?
        {
            None => break,
            Some(LockUse::Endorsed { record_id, .. }) if refusal_answers(payload, &record_id) => {
                let answer_key = lockanswer_key(&payload.eep_id, payload.version, round);
                let existing = store::get_row::<H, LockAnswerRow>(host, HELD, &answer_key)
                    .await
                    .map_err(DeliveryDrop::Internal)?;
                if existing.is_some() {
                    answered = true;
                    continue;
                }
                let answer = LockAnswerRow {
                    kind: "refusal".to_string(),
                    record_id: verified.record_id.clone(),
                    envelope: text.to_string(),
                    envelopes: vec![text.to_string()],
                    reason: Some(payload.reason.as_str().to_string()),
                };
                let answer_bytes = store::row_bytes(&answer).map_err(DeliveryDrop::Internal)?;
                let clash = store::create_rows(host, HELD, vec![(answer_key, answer_bytes)])
                    .await
                    .map_err(DeliveryDrop::Internal)?;
                if clash.is_none() {
                    answered = true;
                }
                let free_key = lockfree_key(&payload.eep_id, payload.version, round);
                if store::get_row::<H, LockFreeRow>(host, HELD, &free_key)
                    .await
                    .map_err(DeliveryDrop::Internal)?
                    .is_none()
                {
                    let free = LockFreeRow { why: "refusal".to_string(), at_secs: now };
                    store::create_rows(
                        host,
                        HELD,
                        vec![(free_key, store::row_bytes(&free).map_err(DeliveryDrop::Internal)?)],
                    )
                    .await
                    .map_err(DeliveryDrop::Internal)?;
                }
            }
            Some(LockUse::Endorsed { .. }) | Some(LockUse::Freed { .. }) => continue,
        }
    }
    Ok(answered)
}

fn records_word(verified: &VerifiedRecord) -> String {
    super::super::records::revocation_word(verified.revocation_status)
}

fn drop_to_response(err: DeliveryDrop) -> Response {
    match err {
        DeliveryDrop::Invalid => Response::invalid_params("eep-invalid"),
        DeliveryDrop::Internal(message) => Response::internal_error(message),
    }
}

async fn verify_eep_any<H: AppHost>(
    host: &H,
    text: &str,
    now: u64,
) -> Reply<(VerifiedRecord, EepPayload)> {
    super::super::records::verify_eep(host, text, now).await
}

pub(crate) async fn mark_asked_for_version<H: AppHost>(
    host: &H,
    request_envelope: &str,
    payload: &EepPayload,
    now: u64,
) -> Reply<()> {
    if matches!(payload.cause, Cause::SplitPart { .. }) {
        return Ok(());
    }
    let mut answered = vec![(payload.eep_id.as_str(), payload.version)];
    if payload.version > 1 {
        answered.push((payload.eep_id.as_str(), payload.version - 1));
    }
    mark_asked_entries(host, request_envelope, &answered, now).await
}

pub(crate) async fn mark_asked_for_decline<H: AppHost>(
    host: &H,
    request_envelope: &str,
    payload: &EepDeclinePayload,
    now: u64,
) -> Reply<()> {
    mark_asked_entries(host, request_envelope, &[(&payload.eep_id, payload.version)], now).await
}

async fn mark_asked_entries<H: AppHost>(
    host: &H,
    request_envelope: &str,
    answered: &[(&str, u32)],
    now: u64,
) -> Reply<()> {
    let Ok(env) = Envelope::from_json(request_envelope) else { return Ok(()) };
    let Ok(payload) =
        serde_json::from_value::<eep::requests::EepHoldingsRequestPayload>(env.payload)
    else {
        return Ok(());
    };
    for (eep_id, version) in answered {
        if !payload.versions.iter().any(|v| v.eep_id == *eep_id && v.version == *version) {
            continue;
        }
        let row = store::AskedRow { at_secs: now };
        store::put_row(host, HELD, &store::asked_key(eep_id, *version), &row)
            .await
            .map_err(Response::internal_error)?;
    }
    Ok(())
}
