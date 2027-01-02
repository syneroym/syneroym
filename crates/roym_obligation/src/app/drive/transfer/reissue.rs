//! Signing pending reissues and ended endorsements.

use std::collections::HashMap;

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    eep::{
        self, Cause, EepPayload, EepStatus, Origin, SplitPartRef,
        requests::DeclineCode,
        transfer::{RefusalReason, reissued_expiry},
    },
    envelope::Response,
    method::Reply,
    paging,
    record::{Envelope, VerifiedRecord},
};

use super::{EndorsementInfo, MAX_STEP_ROWS, StepOutcome, parse_endorsement};
use crate::app::{
    demand::decline::DeclineTarget,
    issue, limits, records,
    reissue::rows::{
        Target, delete_pending_keys, partial_targets, prepare_deliveries, two_addresses,
    },
    store::{
        self, AnswerOutcome, AnswerRow, DoneRow, EEPS, FreeRow, FreeWhy, OUTBOX, PendingReissueRow,
        VersionRow, answer_key, confirmed_key, done_key, free_key, pending_reissue_key,
        pending_reissue_row_key, row_bytes, version_key,
    },
    transfer::verify_signed,
    wire_request::send_coded_decline,
};

enum PendingWork {
    Done(String, PendingReissueRow, DoneRow),
    Ended(String, PendingReissueRow),
    Reissue(String, PendingReissueRow, EndorsementInfo),
}

pub(super) async fn process_pending<H: AppHost>(host: &H, now: u64) -> Reply<StepOutcome> {
    let filter = Some(json!({ "kind": "pendreissue" }).to_string());
    let rows: Vec<(String, PendingReissueRow)> = paging::filter_map(host, EEPS, filter, |r| {
        if !r.id.starts_with("pendreissue:") {
            return None;
        }
        Some((r.id, serde_json::from_slice(&r.payload).ok()?))
    })
    .await
    .map_err(Response::internal_error)?;
    let mut errors = 0u32;
    let mut work = Vec::new();
    let mut decline_left: HashMap<(String, u32), u64> = HashMap::new();
    for (row_id, row) in rows {
        let d_key = done_key(&row.endorsement_id);
        if let Some(done) = store::get_row::<H, DoneRow>(host, EEPS, &d_key)
            .await
            .map_err(Response::internal_error)?
        {
            if done.kind == "reissued"
                && let Ok(endorsement) = parse_endorsement(&row.endorsement_envelope)
            {
                let open = open_decline_demands(host, &row, &endorsement.from_did).await?;
                if !open.is_empty() {
                    let key = (row.eep_id.clone(), row.version);
                    let available = match decline_left.get(&key) {
                        Some(value) => *value,
                        None => {
                            let value =
                                limits::decline_day_left(host, &row.eep_id, row.version, now)
                                    .await?;
                            decline_left.insert(key.clone(), value);
                            value
                        }
                    };
                    if available == 0 {
                        continue;
                    }
                    decline_left.insert(key, available - 1);
                }
            }
            work.push(PendingWork::Done(row_id, row, done));
            continue;
        }
        let Ok(endorsement) = parse_endorsement(&row.endorsement_envelope) else {
            errors += 1;
            continue;
        };
        if now > endorsement.valid_until_secs {
            work.push(PendingWork::Ended(row_id, row));
        } else {
            work.push(PendingWork::Reissue(row_id, row, endorsement));
        }
    }
    let more = work.len() > MAX_STEP_ROWS;
    for item in work.into_iter().take(MAX_STEP_ROWS) {
        match item {
            PendingWork::Done(row_id, row, done) => {
                let ans_key = answer_key(&row.endorsement_id);
                let settled = recover_done(host, &row, &ans_key, &done, now).await?;
                if settled {
                    delete_pending(host, &row_id, &row.endorsement_id).await?;
                }
            }
            PendingWork::Ended(_row_id, row) => {
                let ans_key = answer_key(&row.endorsement_id);
                let d_key = done_key(&row.endorsement_id);
                finish_ended(host, &row, &ans_key, &d_key, now).await?;
            }
            PendingWork::Reissue(row_id, row, endorsement) => {
                if process_reissue(host, &row_id, &row, &endorsement, now).await? {
                    errors += 1;
                }
            }
        }
    }
    Ok(StepOutcome { more, errors })
}

async fn process_reissue<H: AppHost>(
    host: &H,
    row_id: &str,
    row: &PendingReissueRow,
    endorsement: &EndorsementInfo,
    now: u64,
) -> Reply<bool> {
    let ans_key = answer_key(&row.endorsement_id);
    let d_key = done_key(&row.endorsement_id);
    let Ok(signed) = sign_reissue(host, row, endorsement, now).await else {
        return Ok(true);
    };
    let envelopes = signed.envelopes.clone();
    let (deliveries, pending_keys) =
        prepare_deliveries(host, &row.request_record_id, &signed.targets, now).await?;
    let mut rows_to_write = signed.rows;
    rows_to_write.extend(deliveries);
    rows_to_write.push((
        d_key.clone(),
        row_bytes(&DoneRow {
            kind: "reissued".to_string(),
            at_secs: now,
            record_id: signed.record_id.clone(),
            envelopes: envelopes.clone(),
        })
        .map_err(Response::internal_error)?,
    ));
    let clash =
        store::create_rows(host, EEPS, rows_to_write).await.map_err(Response::internal_error)?;
    if clash.is_some() {
        delete_pending_keys(host, &pending_keys).await;
        if let Some(done) = store::get_row::<H, DoneRow>(host, EEPS, &d_key)
            .await
            .map_err(Response::internal_error)?
        {
            let settled = recover_done(host, row, &ans_key, &done, now).await?;
            if settled {
                delete_pending(host, row_id, &row.endorsement_id).await?;
            }
        }
        return Ok(false);
    }
    update_answer(host, &ans_key, "reissued", &signed.record_id, None, envelopes.clone()).await?;
    let settled = decline_open_demands(host, row, &endorsement.from_did, now).await?;
    if settled {
        delete_pending(host, row_id, &row.endorsement_id).await?;
    }
    Ok(false)
}

async fn recover_done<H: AppHost>(
    host: &H,
    row: &PendingReissueRow,
    ans_key: &str,
    done: &DoneRow,
    now: u64,
) -> Reply<bool> {
    if let Some(mut answer) = store::get_row::<H, AnswerRow>(host, EEPS, ans_key)
        .await
        .map_err(Response::internal_error)?
    {
        let kind = answer.outcome.as_ref().map(|o| o.kind.as_str()).unwrap_or("");
        if done.kind == "reissued" && kind != "reissued" {
            answer.outcome = Some(AnswerOutcome {
                kind: "reissued".to_string(),
                record_id: done.record_id.clone(),
                reason: None,
                envelopes: done.envelopes.clone(),
            });
            store::put_row(host, EEPS, ans_key, &answer).await.map_err(Response::internal_error)?;
        } else if done.kind == "ended" && (kind.is_empty() || kind == "pending-reissue") {
            answer.outcome = Some(AnswerOutcome {
                kind: "pending-refusal".to_string(),
                record_id: String::new(),
                reason: Some(RefusalReason::EndorsementEnded.as_str().to_string()),
                envelopes: Vec::new(),
            });
            store::put_row(host, EEPS, ans_key, &answer).await.map_err(Response::internal_error)?;
        }
    }
    if done.kind != "reissued" {
        return Ok(true);
    }
    let Ok(endorsement) = parse_endorsement(&row.endorsement_envelope) else {
        return Ok(true);
    };
    decline_open_demands(host, row, &endorsement.from_did, now).await
}

async fn finish_ended<H: AppHost>(
    host: &H,
    row: &PendingReissueRow,
    ans_key: &str,
    d_key: &str,
    now: u64,
) -> Reply<()> {
    let done = DoneRow {
        kind: "ended".to_string(),
        at_secs: now,
        record_id: String::new(),
        envelopes: Vec::new(),
    };
    let free = FreeRow { why: FreeWhy::Lapsed, at_secs: now };
    let rows = vec![
        (d_key.to_string(), row_bytes(&done).map_err(Response::internal_error)?),
        (
            free_key(&row.eep_id, row.version, row.round),
            row_bytes(&free).map_err(Response::internal_error)?,
        ),
    ];
    let clash = store::create_rows(host, EEPS, rows).await.map_err(Response::internal_error)?;
    if clash.is_some() {
        return Ok(());
    }
    let Some(mut answer) = store::get_row::<H, AnswerRow>(host, EEPS, ans_key)
        .await
        .map_err(Response::internal_error)?
    else {
        return Ok(());
    };
    answer.outcome = Some(AnswerOutcome {
        kind: "pending-refusal".to_string(),
        record_id: String::new(),
        reason: Some(RefusalReason::EndorsementEnded.as_str().to_string()),
        envelopes: Vec::new(),
    });
    store::put_row(host, EEPS, ans_key, &answer).await.map_err(Response::internal_error)?;
    delete_pending(host, &pending_reissue_row_key(&row.endorsement_id), &row.endorsement_id).await
}

async fn open_decline_demands<H: AppHost>(
    host: &H,
    row: &PendingReissueRow,
    holder_did: &str,
) -> Reply<Vec<(String, store::IssuerDemandRow)>> {
    let filter = Some(json!({ "eep_id": row.eep_id }).to_string());
    let rows: Vec<(String, store::IssuerDemandRow)> = paging::filter_map(host, EEPS, filter, |r| {
        if !r.id.starts_with("dmd:") {
            return None;
        }
        Some((r.id, serde_json::from_slice(&r.payload).ok()?))
    })
    .await
    .map_err(Response::internal_error)?;
    Ok(rows
        .into_iter()
        .filter(|(_, dmd)| {
            dmd.version == row.version && dmd.holder_did == holder_did && dmd.state == "received"
        })
        .collect())
}

async fn decline_open_demands<H: AppHost>(
    host: &H,
    row: &PendingReissueRow,
    holder_did: &str,
    now: u64,
) -> Reply<bool> {
    let rows = open_decline_demands(host, row, holder_did).await?;
    let mut settled = true;
    for (id, mut dmd) in rows {
        let record_id = id.strip_prefix("dmd:").unwrap_or(&id).to_string();
        let target = DeclineTarget {
            record_id: &record_id,
            holder_did: &dmd.holder_did,
            eep_id: &dmd.eep_id,
            version: dmd.version,
            reply_to: &dmd.reply_to,
            answer_by_secs: dmd.answer_by_secs,
        };
        match send_coded_decline(host, target, DeclineCode::VersionSuperseded, now).await {
            Ok(()) => {}
            Err(resp) if resp.error.as_ref().is_some_and(|e| e.message == "decline-cap") => {
                settled = false;
                continue;
            }
            Err(resp) => return Err(resp),
        }
        dmd.state = "declined".to_string();
        dmd.answered_at_secs = Some(now);
        store::put_row(host, EEPS, &id, &dmd).await.map_err(Response::internal_error)?;
    }
    Ok(settled)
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

struct SignedReissue {
    rows: Vec<(String, Vec<u8>)>,
    envelopes: Vec<String>,
    record_id: String,
    targets: Vec<Target>,
}

async fn sign_reissue<H: AppHost>(
    host: &H,
    row: &PendingReissueRow,
    endorsement: &EndorsementInfo,
    now: u64,
) -> Reply<SignedReissue> {
    let version_v = verify_signed(&row.version_envelope)?;
    let version: EepPayload =
        eep::parse_payload(&version_v.payload).map_err(eep::EepError::into_response)?;
    let expires = reissued_expiry(version.expires_at_secs, row.arrived_at_secs, now);
    let request_signer = Envelope::from_json(&row.request_envelope)
        .map_err(|e| Response::internal_error(e.to_string()))?
        .issuer;
    if let Some(part) = row.part_minor {
        sign_partial(
            host,
            row,
            &version,
            &version_v,
            endorsement,
            expires,
            part,
            &request_signer,
            now,
        )
        .await
    } else {
        let payload = EepPayload {
            eep_id: version.eep_id.clone(),
            version: version.version.saturating_add(1),
            prior: Some(version_v.record_id.clone()),
            status: EepStatus::Live,
            issuer_did: version.issuer_did.clone(),
            holder_did: endorsement.to_did.clone(),
            issuer_address: version.issuer_address.clone(),
            currency: version.currency.clone(),
            face_value_minor: version.face_value_minor,
            expires_at_secs: expires,
            transferable: version.transferable,
            home_exchange: version.home_exchange.clone(),
            cause: Cause::Transferred { endorsement: row.endorsement_id.clone() },
        };
        let envelope = records::sign_eep_payload(host, &payload).await?;
        let verified = verify_signed(&envelope)?;
        eep::check_chain_step(&version_v, &verified).map_err(eep::EepError::into_response)?;
        let mut vrow = issue::build_row(&envelope, &verified)?;
        vrow.revocation = "good".to_string();
        let rows = vec![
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
        let targets: Vec<Target> = two_addresses(&row.reply_to_request, &row.reply_to_endorsement)
            .into_iter()
            .map(|(number, address)| Target {
                number,
                address: address.to_string(),
                envelopes: vec![envelope.clone()],
            })
            .collect();
        Ok(SignedReissue {
            rows,
            envelopes: vec![envelope],
            record_id: verified.record_id,
            targets,
        })
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "a partial reissue signs from its request, version and endorsement"
)]
async fn sign_partial<H: AppHost>(
    host: &H,
    row: &PendingReissueRow,
    version: &EepPayload,
    version_v: &VerifiedRecord,
    endorsement: &EndorsementInfo,
    expires: u64,
    part_minor: i64,
    request_signer: &str,
    now: u64,
) -> Reply<SignedReissue> {
    let remainder = version.face_value_minor.saturating_sub(part_minor);
    let p1 = part_eep_id(version, 1)?;
    let p2 = part_eep_id(version, 2)?;
    limits::copy_reissue_day(host, &version.eep_id, &p1, now).await;
    limits::copy_reissue_day(host, &version.eep_id, &p2, now).await;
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
            request: row.request_record_id.clone(),
            parts: refs,
            endorsement: Some(row.endorsement_id.clone()),
        },
        expires,
    )
    .await?;
    let closing_v = verify_signed(&closing_env)?;
    eep::check_chain_step(version_v, &closing_v).map_err(eep::EepError::into_response)?;
    let mut closing_row = issue::build_row(&closing_env, &closing_v)?;
    closing_row.revocation = "good".to_string();
    let mut rows: Vec<(String, Vec<u8>)> = vec![
        (
            version_key(&closing_row.eep_id, closing_row.version),
            row_bytes(&closing_row).map_err(Response::internal_error)?,
        ),
        (
            confirmed_key(&version.eep_id, version.version, row.round),
            row_bytes(&store::ConfirmedRow { at_secs: now }).map_err(Response::internal_error)?,
        ),
    ];
    let mut part_envs = Vec::new();
    for (num, holder, value, id) in [
        (1u32, endorsement.to_did.clone(), part_minor, p1),
        (2, endorsement.from_did.clone(), remainder, p2),
    ] {
        let (row, env) = sign_part_row(host, version, &holder, value, id, num, expires).await?;
        rows.push((
            version_key(&row.eep_id, 1),
            row_bytes(&row).map_err(Response::internal_error)?,
        ));
        part_envs.push(env);
    }
    let part1 = part_envs[0].clone();
    let part2 = part_envs[1].clone();
    let mut envelopes = vec![closing_env.clone()];
    envelopes.extend(part_envs);
    let targets = partial_targets(
        &row.reply_to_request,
        &row.reply_to_endorsement,
        request_signer,
        &endorsement.to_did,
        &closing_env,
        &part1,
        &part2,
    );
    Ok(SignedReissue { rows, envelopes, record_id: closing_v.record_id, targets })
}

fn part_eep_id(version: &EepPayload, part: u32) -> Reply<String> {
    eep::eep_id(
        &version.issuer_did,
        &Origin::SplitPart { parent: &version.eep_id, parent_version: version.version, part },
    )
    .map_err(eep::EepError::into_response)
}

async fn sign_part_row<H: AppHost>(
    host: &H,
    version: &EepPayload,
    holder: &str,
    value: i64,
    id: String,
    num: u32,
    expires: u64,
) -> Reply<(VersionRow, String)> {
    let payload = EepPayload {
        eep_id: id,
        version: 1,
        prior: None,
        status: EepStatus::Live,
        issuer_did: version.issuer_did.clone(),
        holder_did: holder.to_string(),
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
    let v = verify_signed(&env)?;
    eep::check_payload(&payload, &v).map_err(eep::EepError::into_response)?;
    let mut row = issue::build_row(&env, &v)?;
    row.revocation = "good".to_string();
    Ok((row, env))
}
