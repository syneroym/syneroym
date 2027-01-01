//! The drive's transfer work: late marks, pending refusals, pending reissues
//! and the locks that must end.

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    eep::{
        self, Cause, EepStatus, Origin, SplitPartRef,
        transfer::{
            EepReissueRefusalPayload, LATE_REQUEST_WAIT_SECS, RefusalReason, reissued_expiry,
        },
    },
    envelope::Response,
    method::Reply,
    record::{self, Envelope},
    signing,
};

use super::super::{
    claim, issue, records,
    reissue::rows::queue_deliver,
    store::{
        self, AnswerOutcome, AnswerRow, ClaimRow, DoneRow, EEPS, FreeRow, FreeWhy, HELD, LateRow,
        LockAnswerRow, LockFreeRow, LockUse, OUTBOX, PendingReissueRow, RefSigRow, RefusalRow,
        VersionRow, answer_key, claim_key, confirmed_key, done_key, free_key, late_key,
        lockanswer_key, lockfree_key, lockuse_key, out_key, pending_outbox_key,
        pending_reissue_key, pending_reissue_row_key, refsig_key, refusal_key, row_bytes,
        version_key,
    },
};

pub(crate) async fn process<H: AppHost>(host: &H, now: u64) -> Reply<bool> {
    let mut more = false;
    more |= process_late(host, now).await?;
    more |= process_refusals(host, now).await?;
    more |= process_pending(host, now).await?;
    more |= process_locks(host, now).await?;
    Ok(more)
}

async fn process_late<H: AppHost>(host: &H, now: u64) -> Reply<bool> {
    let filter = Some(json!({ "kind": "late" }).to_string());
    let lates: Vec<(String, LateRow)> =
        syneroym_roym_core::paging::filter_map(host, EEPS, filter, |r| {
            if !r.id.starts_with("late:") {
                return None;
            }
            Some((r.id, serde_json::from_slice(&r.payload).ok()?))
        })
        .await
        .map_err(Response::internal_error)?;
    for (id, late) in lates {
        let answer_key = answer_key(&late.endorsement_id);
        if store::get_row::<H, AnswerRow>(host, EEPS, &answer_key)
            .await
            .map_err(Response::internal_error)?
            .is_some()
        {
            store::delete_row(host, EEPS, &id).await.map_err(Response::internal_error)?;
            continue;
        }
        if now < late.created_at_secs.saturating_add(LATE_REQUEST_WAIT_SECS) {
            continue;
        }
        let answer = AnswerRow {
            kind: "answer".into(),
            endorsement_id: late.endorsement_id.clone(),
            eep_id: late.eep_id.clone(),
            version: late.version,
            eep_record: late.eep_record.clone(),
            reply_to_request: late.reply_to_request.clone(),
            reply_to_endorsement: late.reply_to_endorsement.clone(),
            arrived_at_secs: late.arrived_at_secs,
            created_at_secs: now,
            outcome: Some(AnswerOutcome {
                kind: "pending-refusal".to_string(),
                record_id: String::new(),
                reason: Some(RefusalReason::EepExpired.as_str().to_string()),
                envelopes: Vec::new(),
            }),
            pending_used_by: None,
            endorsement_envelope: late.endorsement_envelope.clone(),
        };
        let bytes = row_bytes(&answer).map_err(Response::internal_error)?;
        let _ = store::create_rows(host, EEPS, vec![(answer_key, bytes)])
            .await
            .map_err(Response::internal_error)?;
        store::delete_row(host, EEPS, &id).await.map_err(Response::internal_error)?;
    }
    Ok(false)
}

async fn process_refusals<H: AppHost>(host: &H, now: u64) -> Reply<bool> {
    let filter = Some(json!({ "kind": "refusal" }).to_string());
    let rows: Vec<(String, RefusalRow)> =
        syneroym_roym_core::paging::filter_map(host, EEPS, filter, |r| {
            if !r.id.starts_with("refusal:") {
                return None;
            }
            Some((r.id, serde_json::from_slice(&r.payload).ok()?))
        })
        .await
        .map_err(Response::internal_error)?;
    for (id, row) in rows {
        if store::get_row::<H, RefSigRow>(host, EEPS, &refsig_key(&id))
            .await
            .map_err(Response::internal_error)?
            .is_some()
        {
            continue;
        }
        let reason = parse_reason(&row.reason);
        let payload = EepReissueRefusalPayload {
            eep_id: row.eep_id.clone(),
            version: row.version,
            eep_record: row.eep_record.clone(),
            issuer_did: signing::owner_did(host)
                .await
                .map_err(|e| Response::internal_error(e.to_string()))?,
            holder_did: row.holder_did.clone(),
            endorsement: row.endorsement.clone(),
            reason,
            used_by: row.used_by.clone().and_then(|v| serde_json::from_value(v).ok()),
        };
        let envelope = records::sign_reissue_refusal(host, &payload).await?;
        let verified = super::super::transfer::verify_signed(&envelope)?;
        let sig = RefSigRow {
            kind: "refsig".into(),
            envelope: envelope.clone(),
            record_id: verified.record_id.clone(),
            reason: row.reason.clone(),
            eep_id: row.eep_id.clone(),
            version: row.version,
            eep_record: row.eep_record.clone(),
            holder_did: row.holder_did.clone(),
            endorsement: row.endorsement.clone(),
        };
        let clash = store::create_rows(
            host,
            EEPS,
            vec![(refsig_key(&id), row_bytes(&sig).map_err(Response::internal_error)?)],
        )
        .await
        .map_err(Response::internal_error)?;
        if clash.is_some() {
            continue;
        }
        for (n, target) in
            super::super::reissue::rows::addresses(&row.reply_to_request, &row.reply_to_endorsement)
                .into_iter()
                .enumerate()
        {
            queue_deliver(host, &row.eep_record, &[envelope.clone()], target, now, n as u32, &id)
                .await?;
        }
    }
    Ok(false)
}

async fn process_pending<H: AppHost>(host: &H, now: u64) -> Reply<bool> {
    let filter = Some(json!({ "kind": "pendreissue" }).to_string());
    let rows: Vec<(String, PendingReissueRow)> =
        syneroym_roym_core::paging::filter_map(host, EEPS, filter, |r| {
            if !r.id.starts_with("pendreissue:") {
                return None;
            }
            Some((r.id, serde_json::from_slice(&r.payload).ok()?))
        })
        .await
        .map_err(Response::internal_error)?;
    for (row_id, row) in rows {
        let answer_id = answer_key(&row.endorsement_id);
        let done_key = done_key(&row.endorsement_id);
        if store::get_row::<H, DoneRow>(host, EEPS, &done_key)
            .await
            .map_err(Response::internal_error)?
            .is_some()
        {
            delete_pending(host, &row_id, &row.endorsement_id).await?;
            continue;
        }
        let endorsement_text = row.endorsement_envelope.clone();
        let endorsement = verify_endorsement(&endorsement_text)?;
        if now > endorsement.ends {
            finish_ended(host, &row, &answer_id, &done_key, now).await?;
            continue;
        }
        let version_v = super::super::transfer::verify_signed(&row.version_envelope)?;
        let version =
            eep::parse_payload(&version_v.payload).map_err(eep::EepError::into_response)?;
        let signed = sign_reissue(host, &row, &version, &version_v, &endorsement, now).await?;
        let envelopes = signed.envelopes.clone();
        let mut rows = signed.rows;
        rows.push((
            done_key.clone(),
            row_bytes(&DoneRow { kind: "reissued".to_string(), at_secs: now })
                .map_err(Response::internal_error)?,
        ));
        let clash = store::create_rows(host, EEPS, rows).await.map_err(Response::internal_error)?;
        if clash.is_some() {
            delete_pending(host, &row_id, &row.endorsement_id).await?;
            continue;
        }
        update_answer(host, &answer_id, "reissued", &signed.record_id, None, envelopes.clone())
            .await?;
        for (n, target) in
            super::super::reissue::rows::addresses(&row.reply_to_request, &row.reply_to_endorsement)
                .into_iter()
                .enumerate()
        {
            queue_deliver(
                host,
                &row.request_record_id,
                &envelopes,
                target,
                now,
                n as u32,
                &answer_id,
            )
            .await?;
        }
        delete_pending(host, &row_id, &row.endorsement_id).await?;
    }
    // Pending endorsement refusals in answer rows.
    let filter = Some(json!({ "kind": "answer" }).to_string());
    let answers: Vec<(String, AnswerRow)> =
        syneroym_roym_core::paging::filter_map(host, EEPS, filter, |r| {
            if !r.id.starts_with("answer:") {
                return None;
            }
            let row: AnswerRow = serde_json::from_slice(&r.payload).ok()?;
            row.outcome.as_ref().is_some_and(|o| o.kind == "pending-refusal").then_some((r.id, row))
        })
        .await
        .map_err(Response::internal_error)?;
    for (id, row) in answers {
        let reason = parse_reason(
            row.outcome.as_ref().and_then(|o| o.reason.clone()).as_deref().unwrap_or(""),
        );
        let payload = EepReissueRefusalPayload {
            eep_id: row.eep_id.clone(),
            version: row.version,
            eep_record: row.eep_record.clone(),
            issuer_did: signing::owner_did(host)
                .await
                .map_err(|e| Response::internal_error(e.to_string()))?,
            holder_did: String::new(),
            endorsement: Some(row.endorsement_id.clone()),
            reason,
            used_by: None,
        };
        let holder = holder_from_endorsement(&row.endorsement_envelope)?;
        let payload = EepReissueRefusalPayload { holder_did: holder, ..payload };
        let envelope = records::sign_reissue_refusal(host, &payload).await?;
        let verified = super::super::transfer::verify_signed(&envelope)?;
        let sig = RefSigRow {
            kind: "refsig".into(),
            envelope: envelope.clone(),
            record_id: verified.record_id.clone(),
            reason: reason.as_str().to_string(),
            eep_id: row.eep_id.clone(),
            version: row.version,
            eep_record: row.eep_record.clone(),
            holder_did: payload.holder_did.clone(),
            endorsement: Some(row.endorsement_id.clone()),
        };
        let clash = store::create_rows(
            host,
            EEPS,
            vec![(refsig_key(&id), row_bytes(&sig).map_err(Response::internal_error)?)],
        )
        .await
        .map_err(Response::internal_error)?;
        if clash.is_some() {
            continue;
        }
        update_answer_signed(host, &id, &verified.record_id, envelope.clone()).await?;
        for (n, target) in
            super::super::reissue::rows::addresses(&row.reply_to_request, &row.reply_to_endorsement)
                .into_iter()
                .enumerate()
        {
            queue_deliver(
                host,
                &verified.record_id,
                &[envelope.clone()],
                target,
                now,
                n as u32,
                &id,
            )
            .await?;
        }
    }
    Ok(false)
}

struct Endorsed {
    ends: u64,
    to_did: String,
    from_did: String,
    issuer_did: String,
    endorsement_id: String,
    part_minor: Option<i64>,
    after_refusals: Vec<String>,
}

fn verify_endorsement(text: &str) -> Reply<Endorsed> {
    let verified = super::super::transfer::verify_signed(text)?;
    let p: eep::transfer::EepEndorsementPayload = serde_json::from_value(verified.payload)
        .map_err(|_| Response::internal_error("bad endorsement"))?;
    Ok(Endorsed {
        ends: p.valid_until_secs,
        to_did: p.to_did,
        from_did: p.from_did,
        issuer_did: p.issuer_did,
        endorsement_id: verified.record_id,
        part_minor: p.part_minor,
        after_refusals: p.after_refusals,
    })
}

fn holder_from_endorsement(text: &str) -> Reply<String> {
    Ok(verify_endorsement(text)?.from_did)
}

struct SignedReissue {
    rows: Vec<(String, Vec<u8>)>,
    envelopes: Vec<String>,
    record_id: String,
}

async fn sign_reissue<H: AppHost>(
    host: &H,
    row: &PendingReissueRow,
    version: &eep::EepPayload,
    version_v: &record::VerifiedRecord,
    endorsement: &Endorsed,
    now: u64,
) -> Reply<SignedReissue> {
    let expires = reissued_expiry(version.expires_at_secs, row.arrived_at_secs, now);
    if let Some(part) = row.part_minor {
        sign_partial(host, row, version, version_v, endorsement, expires, part).await
    } else {
        let envelope = records::sign_next_version(
            host,
            version,
            &version_v.record_id,
            EepStatus::Live,
            Cause::Transferred { endorsement: endorsement.endorsement_id.clone() },
            expires,
        )
        .await?;
        let mut payload = version.clone();
        payload.version = version.version + 1;
        payload.prior = Some(version_v.record_id.clone());
        payload.holder_did = endorsement.to_did.clone();
        payload.expires_at_secs = expires;
        payload.cause = Cause::Transferred { endorsement: endorsement.endorsement_id.clone() };
        let verified = super::super::transfer::verify_signed(&envelope)?;
        eep::check_chain_step(version_v, &verified).map_err(eep::EepError::into_response)?;
        let mut vrow = issue::build_row(&envelope, &verified)?;
        vrow.revocation = "good".to_string();
        let mut rows = vec![
            (
                version_key(&vrow.eep_id, vrow.version),
                row_bytes(&vrow).map_err(Response::internal_error)?,
            ),
            (
                confirmed_key(&version.eep_id, version.version, row.round),
                row_bytes(&store::ConfirmedRow { at_secs: now })
                    .map_err(Response::internal_error)?,
            ),
        ];
        let _ = &mut rows;
        Ok(SignedReissue { rows, envelopes: vec![envelope], record_id: verified.record_id })
    }
}

async fn sign_partial<H: AppHost>(
    host: &H,
    _row: &PendingReissueRow,
    version: &eep::EepPayload,
    version_v: &record::VerifiedRecord,
    endorsement: &Endorsed,
    expires: u64,
    part_minor: i64,
) -> Reply<SignedReissue> {
    let remainder = version.face_value_minor.saturating_sub(part_minor);
    let p1 = eep::eep_id(
        &version.issuer_did,
        &Origin::SplitPart { parent: &version.eep_id, parent_version: version.version, part: 1 },
    )
    .map_err(eep::EepError::into_response)?;
    let p2 = eep::eep_id(
        &version.issuer_did,
        &Origin::SplitPart { parent: &version.eep_id, parent_version: version.version, part: 2 },
    )
    .map_err(eep::EepError::into_response)?;
    let refs = vec![
        SplitPartRef {
            eep_id: p1.clone(),
            face_value_minor: part_minor,
            holder_did: endorsement.to_did.clone(),
        },
        SplitPartRef {
            eep_id: p2.clone(),
            face_value_minor: remainder,
            holder_did: endorsement.from_did.clone(),
        },
    ];
    let closing_env = records::sign_next_version(
        host,
        version,
        &version_v.record_id,
        EepStatus::Closed,
        Cause::Split {
            request: endorsement.endorsement_id.clone(),
            parts: refs,
            endorsement: Some(endorsement.endorsement_id.clone()),
        },
        expires,
    )
    .await?;
    let closing_v = super::super::transfer::verify_signed(&closing_env)?;
    eep::check_chain_step(version_v, &closing_v).map_err(eep::EepError::into_response)?;
    let mut closing_row = issue::build_row(&closing_env, &closing_v)?;
    closing_row.revocation = "good".to_string();
    let mut envelopes = vec![closing_env.clone()];
    let mut rows = vec![(
        version_key(&closing_row.eep_id, closing_row.version),
        row_bytes(&closing_row).map_err(Response::internal_error)?,
    )];
    for (num, holder, value, id) in [
        (1u32, endorsement.to_did.clone(), part_minor, p1),
        (2, endorsement.from_did.clone(), remainder, p2),
    ] {
        let payload = eep::EepPayload {
            eep_id: id,
            version: 1,
            prior: None,
            status: EepStatus::Live,
            issuer_did: version.issuer_did.clone(),
            holder_did: holder,
            issuer_address: version.issuer_address.clone(),
            currency: version.currency.clone(),
            face_value_minor: value,
            expires_at_secs: expires,
            transferable: version.transferable,
            home_exchange: version.home_exchange.clone(),
            cause: Cause::SplitPart {
                parent: version.eep_id.clone(),
                parent_version: version.version,
                part: num,
                parts: 2,
            },
        };
        let env = records::sign_eep_payload(host, &payload).await?;
        let v = super::super::transfer::verify_signed(&env)?;
        eep::check_payload(&payload, &v).map_err(eep::EepError::into_response)?;
        let mut row = issue::build_row(&env, &v)?;
        row.revocation = "good".to_string();
        rows.push((
            version_key(&row.eep_id, 1),
            row_bytes(&row).map_err(Response::internal_error)?,
        ));
        envelopes.push(env);
    }
    Ok(SignedReissue { rows, envelopes, record_id: closing_v.record_id })
}

async fn finish_ended<H: AppHost>(
    host: &H,
    row: &PendingReissueRow,
    answer_id: &str,
    done_key: &str,
    now: u64,
) -> Reply<()> {
    let done = DoneRow { kind: "ended".to_string(), at_secs: now };
    let bytes = row_bytes(&done).map_err(Response::internal_error)?;
    let clash = store::create_rows(host, EEPS, vec![(done_key.to_string(), bytes)])
        .await
        .map_err(Response::internal_error)?;
    if clash.is_some() {
        delete_pending(host, &pending_reissue_row_key(&row.endorsement_id), &row.endorsement_id)
            .await?;
        return Ok(());
    }
    let free = FreeRow { why: FreeWhy::Lapsed, at_secs: now };
    let _ = store::create_rows(
        host,
        EEPS,
        vec![(
            free_key(&row.eep_id, row.version, row.round),
            row_bytes(&free).map_err(Response::internal_error)?,
        )],
    )
    .await
    .map_err(Response::internal_error)?;
    update_answer(
        host,
        answer_id,
        "refused",
        "",
        Some(RefusalReason::EndorsementEnded.as_str().to_string()),
        Vec::new(),
    )
    .await?;
    delete_pending(host, &pending_reissue_row_key(&row.endorsement_id), &row.endorsement_id).await
}

async fn delete_pending<H: AppHost>(host: &H, row_id: &str, endorsement_id: &str) -> Reply<()> {
    store::delete_row(host, EEPS, row_id).await.map_err(Response::internal_error)?;
    store::delete_row(host, OUTBOX, &pending_reissue_key(endorsement_id))
        .await
        .map_err(Response::internal_error)?;
    Ok(())
}

async fn update_answer<H: AppHost>(
    host: &H,
    answer_id: &str,
    kind: &str,
    record_id: &str,
    reason: Option<String>,
    envelopes: Vec<String>,
) -> Reply<()> {
    let Some(mut row) = store::get_row::<H, AnswerRow>(host, EEPS, answer_id)
        .await
        .map_err(Response::internal_error)?
    else {
        return Ok(());
    };
    row.outcome = Some(AnswerOutcome {
        kind: kind.to_string(),
        record_id: record_id.to_string(),
        reason,
        envelopes,
    });
    store::put_row(host, EEPS, answer_id, &row).await.map_err(Response::internal_error)
}

async fn update_answer_signed<H: AppHost>(
    host: &H,
    answer_id: &str,
    record_id: &str,
    envelope: String,
) -> Reply<()> {
    let Some(mut row) = store::get_row::<H, AnswerRow>(host, EEPS, answer_id)
        .await
        .map_err(Response::internal_error)?
    else {
        return Ok(());
    };
    let reason = row.outcome.as_ref().and_then(|o| o.reason.clone());
    row.outcome = Some(AnswerOutcome {
        kind: "refused".to_string(),
        record_id: record_id.to_string(),
        reason,
        envelopes: vec![envelope],
    });
    store::put_row(host, EEPS, answer_id, &row).await.map_err(Response::internal_error)
}

fn parse_reason(s: &str) -> RefusalReason {
    match s {
        "double-spend" => RefusalReason::DoubleSpend,
        "eep-claimed" => RefusalReason::EepClaimed,
        "eep-expired" => RefusalReason::EepExpired,
        "eep-not-transferable" => RefusalReason::EepNotTransferable,
        "endorsement-ended" => RefusalReason::EndorsementEnded,
        _ => RefusalReason::VersionUnknown,
    }
}

async fn process_locks<H: AppHost>(host: &H, now: u64) -> Reply<bool> {
    let uses: Vec<(String, LockUse)> =
        syneroym_roym_core::paging::filter_map(host, HELD, None, |r| {
            if !r.id.starts_with("lockuse:") {
                return None;
            }
            Some((r.id, serde_json::from_slice(&r.payload).ok()?))
        })
        .await
        .map_err(Response::internal_error)?;
    for (id, use_row) in uses {
        if let LockUse::Endorsed { valid_until_secs, record_id, .. } = use_row {
            let rest = id.strip_prefix("lockuse:").unwrap_or(&id);
            let mut parts = rest.rsplitn(3, ':');
            let round = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
            let version = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
            let eep_id = parts.next().unwrap_or_default().to_string();
            let free_key = lockfree_key(&eep_id, version, round);
            if store::get_row::<H, LockFreeRow>(host, HELD, &free_key)
                .await
                .map_err(Response::internal_error)?
                .is_some()
            {
                continue;
            }
            let refused = store::get_row::<H, LockAnswerRow>(
                host,
                HELD,
                &lockanswer_key(&eep_id, version, round),
            )
            .await
            .map_err(Response::internal_error)?
            .is_some_and(|a| a.kind == "refusal");
            let _ = record_id;
            if refused
                || now >= valid_until_secs.saturating_add(eep::transfer::ENDORSEMENT_GRACE_SECS)
            {
                let why = if refused { "refusal" } else { "endorsement-ended" };
                let _ = store::create_rows(
                    host,
                    HELD,
                    vec![(
                        free_key,
                        row_bytes(&LockFreeRow { why: why.to_string(), at_secs: now })
                            .map_err(Response::internal_error)?,
                    )],
                )
                .await
                .map_err(Response::internal_error)?;
            }
        }
    }
    Ok(false)
}
