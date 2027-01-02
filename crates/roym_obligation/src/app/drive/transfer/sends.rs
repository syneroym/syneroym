//! A's and B's next reissue calls, and A's own request 7 days after the
//! endorsement.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{envelope::Response, method::Reply, paging, record::Envelope};

use super::{
    super::super::{
        store::{
            self, HELD, LockAnswerRow, LockUse, OwnRequestRow, TakeRow, ask_key, held_key,
            lockanswer_key, lockuse_key, out_key,
        },
        transfer::{
            ask::create_own_request,
            lock::locks_for_commitment,
            take::{build_out, own_end, take_end},
        },
    },
    MAX_STEP_ROWS, StepOutcome, parse_endorsement,
};

const MAX_CALLS: u32 = 5;
const RETRY_WAIT_SECS: u64 = 7 * 24 * 60 * 60;

fn can_make_next(send: &store::SendState, now: u64) -> bool {
    if !super::super::is_final(&send.state) {
        return false;
    }
    match send.state.as_str() {
        "given-up" | "status-lost" => true,
        _ => {
            let from = send.final_at_secs.unwrap_or(send.last_read_at_secs);
            now >= from.saturating_add(RETRY_WAIT_SECS)
        }
    }
}

pub(crate) async fn process_sends<H: AppHost>(host: &H, now: u64) -> Reply<StepOutcome> {
    let mut total = StepOutcome::default();
    total.add(next_take_sends(host, now).await?);
    total.add(a_own_requests(host, now).await?);
    total.add(next_own_sends(host, now).await?);
    Ok(total)
}

async fn next_take_sends<H: AppHost>(host: &H, now: u64) -> Reply<StepOutcome> {
    let rows: Vec<(String, TakeRow)> = paging::filter_map(host, HELD, None, |r| {
        if !r.id.starts_with("take:") {
            return None;
        }
        Some((r.id, serde_json::from_slice(&r.payload).ok()?))
    })
    .await
    .map_err(Response::internal_error)?;
    let mut errors = 0u32;
    let mut work = Vec::new();
    for (id, row) in rows {
        let deposit = row.first_deposit.is_none() && !row.send.proofs.is_empty();
        let endorsement = if row.answer.is_none()
            && row.send_count > 0
            && row.send_count < MAX_CALLS
            && can_make_next(&row.send, now)
        {
            match parse_endorsement(&row.endorsement_envelope) {
                Ok(endorsement) => Some(endorsement),
                Err(_) => {
                    errors += 1;
                    None
                }
            }
        } else {
            None
        };
        let send = endorsement.as_ref().is_some_and(|e| now < e.valid_until_secs);
        if deposit || send {
            work.push((id, row, endorsement));
        }
    }
    let more = work.len() > MAX_STEP_ROWS;
    for (id, row, parsed_endorsement) in work.into_iter().take(MAX_STEP_ROWS) {
        let mut first_deposit = row.first_deposit.clone();
        let mut deposit_dirty = false;
        if first_deposit.is_none()
            && let Some(proof) = row.send.proofs.first().cloned()
        {
            first_deposit = Some(proof);
            deposit_dirty = true;
        }
        let mut new_send: Option<(String, store::OutRow)> = None;
        if let Some(endorsement) = parsed_endorsement
            && row.answer.is_none()
            && row.send_count > 0
            && row.send_count < MAX_CALLS
            && can_make_next(&row.send, now)
            && now < endorsement.valid_until_secs
        {
            let next_count = row.send_count + 1;
            let new_key = format!("{}:{next_count}", row.request_record_id);
            let out = build_out(
                &row.request_envelope,
                &row.version_envelope,
                &row.endorsement_envelope,
                &row.refusals,
                first_deposit.as_deref(),
                &row.issuer_did,
                take_end(endorsement.valid_until_secs, now),
            );
            new_send = Some((new_key, out));
        }
        if !deposit_dirty && new_send.is_none() {
            continue;
        }
        let Some(mut fresh) = store::get_row::<H, TakeRow>(host, HELD, &id)
            .await
            .map_err(Response::internal_error)?
        else {
            continue;
        };
        if fresh.answer.is_none()
            && fresh.first_deposit.is_none()
            && let Some(proof) = first_deposit
        {
            fresh.first_deposit = Some(proof);
            deposit_dirty = true;
        }
        if let Some((new_key, out)) = new_send
            && fresh.answer.is_none()
            && fresh.send_count == row.send_count
        {
            fresh.send = store::SendState::new(new_key.clone());
            fresh.send_count = fresh.send_count.saturating_add(1);
            store::put_row(host, HELD, &out_key(&new_key), &out)
                .await
                .map_err(Response::internal_error)?;
            store::put_row(host, HELD, &id, &fresh).await.map_err(Response::internal_error)?;
        } else if deposit_dirty {
            store::put_row(host, HELD, &id, &fresh).await.map_err(Response::internal_error)?;
        }
    }
    Ok(StepOutcome { more, errors })
}

struct OwnRequestWork {
    eep_id: String,
    version: u32,
    lock: store::LockRow,
    envelope: String,
    record_id: String,
    valid_until_secs: u64,
    issuer_did: String,
    held_envelope: String,
}

async fn a_own_requests<H: AppHost>(host: &H, now: u64) -> Reply<StepOutcome> {
    let locks: Vec<(String, u32, u32, store::LockRow)> =
        paging::filter_map(host, HELD, None, |r| {
            let rest = r.id.strip_prefix("lock:")?;
            let mut parts = rest.rsplitn(3, ':');
            let round = parts.next()?.parse::<u32>().ok()?;
            let version = parts.next()?.parse::<u32>().ok()?;
            let eep_id = parts.next()?.to_string();
            let row: store::LockRow = serde_json::from_slice(&r.payload).ok()?;
            Some((eep_id, version, round, row))
        })
        .await
        .map_err(Response::internal_error)?;
    let mut errors = 0u32;
    let mut work = Vec::new();
    for (eep_id, version, round, lock) in locks {
        let Some(LockUse::Endorsed {
            envelope, record_id, issued_at_secs, valid_until_secs, ..
        }) = store::get_row::<H, LockUse>(host, HELD, &lockuse_key(&eep_id, version, round))
            .await
            .map_err(Response::internal_error)?
        else {
            continue;
        };
        if store::get_row::<H, OwnRequestRow>(host, HELD, &ask_key(&record_id))
            .await
            .map_err(Response::internal_error)?
            .is_some()
        {
            continue;
        }
        if store::get_row::<H, LockAnswerRow>(host, HELD, &lockanswer_key(&eep_id, version, round))
            .await
            .map_err(Response::internal_error)?
            .is_some()
        {
            continue;
        }
        if now < issued_at_secs.saturating_add(7 * 24 * 60 * 60) {
            continue;
        }
        let Some(held) =
            store::get_row::<H, store::HeldRow>(host, HELD, &held_key(&eep_id, version))
                .await
                .map_err(Response::internal_error)?
        else {
            continue;
        };
        let Ok(endorsement) = parse_endorsement(&envelope) else {
            errors += 1;
            continue;
        };
        work.push(OwnRequestWork {
            eep_id,
            version,
            lock,
            envelope,
            record_id,
            valid_until_secs,
            issuer_did: endorsement.issuer_did,
            held_envelope: held.envelope,
        });
    }
    let more = work.len() > MAX_STEP_ROWS;
    for item in work.into_iter().take(MAX_STEP_ROWS) {
        if create_own_request_work(host, item, now).await? {
            errors += 1;
        }
    }
    Ok(StepOutcome { more, errors })
}

async fn create_own_request_work<H: AppHost>(
    host: &H,
    work: OwnRequestWork,
    now: u64,
) -> Reply<bool> {
    let held_env = Envelope::from_json(&work.held_envelope)
        .map_err(|e| Response::internal_error(e.to_string()))?;
    let eep_record = held_env.record_id().map_err(|e| Response::internal_error(e.to_string()))?;
    Ok(create_own_request(
        host,
        &work.lock.agreement,
        &work.lock.commitment_id,
        &work.eep_id,
        work.version,
        &eep_record,
        &work.record_id,
        &work.envelope,
        &work.held_envelope,
        &work.lock.refusals,
        &work.issuer_did,
        work.valid_until_secs,
        now,
    )
    .await
    .is_err())
}

async fn next_own_sends<H: AppHost>(host: &H, now: u64) -> Reply<StepOutcome> {
    let rows: Vec<(String, OwnRequestRow)> = paging::filter_map(host, HELD, None, |r| {
        if !r.id.starts_with("ask:") {
            return None;
        }
        Some((r.id, serde_json::from_slice(&r.payload).ok()?))
    })
    .await
    .map_err(Response::internal_error)?;
    let mut work = Vec::new();
    for (id, row) in rows {
        if lock_answered(host, &row).await? {
            continue;
        }
        let deposit = row.first_deposit.is_none() && !row.send.proofs.is_empty();
        let send =
            row.send_count > 0 && row.send_count < MAX_CALLS && can_make_next(&row.send, now);
        if deposit || send {
            work.push((id, row));
        }
    }
    let more = work.len() > MAX_STEP_ROWS;
    for (id, row) in work.into_iter().take(MAX_STEP_ROWS) {
        let Some(mut fresh) = store::get_row::<H, OwnRequestRow>(host, HELD, &id)
            .await
            .map_err(Response::internal_error)?
        else {
            continue;
        };
        let mut deposit_dirty = false;
        if fresh.first_deposit.is_none()
            && let Some(proof) = fresh.send.proofs.first().cloned()
        {
            fresh.first_deposit = Some(proof);
            deposit_dirty = true;
        }
        let can_send = fresh.request_record_id == row.request_record_id
            && fresh.send_count == row.send_count
            && fresh.send_count > 0
            && fresh.send_count < MAX_CALLS
            && can_make_next(&fresh.send, now)
            && !lock_answered(host, &fresh).await?;
        if can_send {
            let next_count = fresh.send_count + 1;
            let new_key = format!("{}:{next_count}", fresh.request_record_id);
            let out = build_out(
                &fresh.request_envelope,
                &fresh.version_envelope,
                &fresh.endorsement_envelope,
                &fresh.refusals,
                fresh.first_deposit.as_deref(),
                &fresh.issuer_did,
                own_end(fresh.valid_until_secs, now),
            );
            fresh.send = store::SendState::new(new_key.clone());
            fresh.send_count = next_count;
            store::put_row(host, HELD, &out_key(&new_key), &out)
                .await
                .map_err(Response::internal_error)?;
            store::put_row(host, HELD, &id, &fresh).await.map_err(Response::internal_error)?;
        } else if deposit_dirty {
            store::put_row(host, HELD, &id, &fresh).await.map_err(Response::internal_error)?;
        }
    }
    Ok(StepOutcome { more, errors: 0 })
}

async fn lock_answered<H: AppHost>(host: &H, row: &OwnRequestRow) -> Reply<bool> {
    for (eep_id, version, round, _) in
        locks_for_commitment(host, &row.agreement, &row.commitment_id).await?
    {
        if eep_id != row.eep_id || version != row.version {
            continue;
        }
        if store::get_row::<H, LockAnswerRow>(host, HELD, &lockanswer_key(&eep_id, version, round))
            .await
            .map_err(Response::internal_error)?
            .is_some()
        {
            return Ok(true);
        }
    }
    Ok(false)
}
