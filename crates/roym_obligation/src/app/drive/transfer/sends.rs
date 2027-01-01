//! A's and B's next reissue calls, and A's own request 7 days after the
//! endorsement.

use std::collections::BTreeMap;

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    eep::transfer::EepReissueRequestPayload, envelope::Response, method::Reply, record::Envelope,
};

use super::{
    super::super::{
        store::{
            self, HELD, LockAnswerRow, LockUse, OwnRequestRow, TakeRow, ask_key, held_key,
            lockanswer_key, lockuse_key, out_key,
        },
        transfer::{
            ask::create_own_request,
            take::{build_out, take_end},
        },
    },
    parse_endorsement,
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

pub(crate) async fn process_sends<H: AppHost>(host: &H, now: u64) -> Reply<bool> {
    let mut changed = false;
    changed |= next_take_sends(host, now).await?;
    changed |= a_own_requests(host, now).await?;
    changed |= next_own_sends(host, now).await?;
    Ok(changed)
}

async fn next_take_sends<H: AppHost>(host: &H, now: u64) -> Reply<bool> {
    let rows: Vec<(String, TakeRow)> =
        syneroym_roym_core::paging::filter_map(host, HELD, None, |r| {
            if !r.id.starts_with("take:") {
                return None;
            }
            Some((r.id, serde_json::from_slice(&r.payload).ok()?))
        })
        .await
        .map_err(Response::internal_error)?;
    let mut changed = false;
    for (id, mut row) in rows {
        let mut dirty = false;
        if row.first_deposit.is_none()
            && let Some(proof) = row.send.proofs.first().cloned()
        {
            row.first_deposit = Some(proof);
            dirty = true;
        }
        if row.answer.is_none()
            && row.send_count > 0
            && row.send_count < MAX_CALLS
            && can_make_next(&row.send, now)
        {
            let endorsement = parse_endorsement(&row.endorsement_envelope)?;
            if now < endorsement.valid_until_secs {
                let next_count = row.send_count + 1;
                let new_key = format!("{}:{next_count}", row.request_record_id);
                let out = build_out(
                    &row.request_envelope,
                    &row.version_envelope,
                    &row.endorsement_envelope,
                    &row.refusals,
                    row.first_deposit.as_deref(),
                    &row.issuer_did,
                    take_end(endorsement.valid_until_secs, now),
                );
                row.send = store::SendState::new(new_key.clone());
                row.send_count = next_count;
                store::put_row(host, HELD, &id, &row).await.map_err(Response::internal_error)?;
                store::put_row(host, HELD, &out_key(&new_key), &out)
                    .await
                    .map_err(Response::internal_error)?;
                dirty = false;
                changed = true;
            }
        }
        if dirty {
            store::put_row(host, HELD, &id, &row).await.map_err(Response::internal_error)?;
            changed = true;
        }
    }
    Ok(changed)
}

async fn a_own_requests<H: AppHost>(host: &H, now: u64) -> Reply<bool> {
    let locks: Vec<(String, u32, u32, store::LockRow)> =
        syneroym_roym_core::paging::filter_map(host, HELD, None, |r| {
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
    let mut changed = false;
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
        if now < issued_at_secs.saturating_add(7 * 24 * 60 * 60) || now >= valid_until_secs {
            continue;
        }
        let Some(held) =
            store::get_row::<H, store::HeldRow>(host, HELD, &held_key(&eep_id, version))
                .await
                .map_err(Response::internal_error)?
        else {
            continue;
        };
        let endorsement = parse_endorsement(&envelope)?;
        let held_env = Envelope::from_json(&held.envelope)
            .map_err(|e| Response::internal_error(e.to_string()))?;
        let eep_record =
            held_env.record_id().map_err(|e| Response::internal_error(e.to_string()))?;
        create_own_request(
            host,
            &lock.agreement,
            &lock.commitment_id,
            &eep_id,
            version,
            &eep_record,
            &record_id,
            &envelope,
            &held.envelope,
            &lock.refusals,
            &endorsement.issuer_did,
            valid_until_secs,
            now,
        )
        .await?;
        changed = true;
    }
    Ok(changed)
}

async fn next_own_sends<H: AppHost>(host: &H, now: u64) -> Reply<bool> {
    let rows: Vec<(String, OwnRequestRow)> =
        syneroym_roym_core::paging::filter_map(host, HELD, None, |r| {
            if !r.id.starts_with("ask:") {
                return None;
            }
            Some((r.id, serde_json::from_slice(&r.payload).ok()?))
        })
        .await
        .map_err(Response::internal_error)?;
    let mut changed = false;
    for (id, mut row) in rows {
        let mut dirty = false;
        if row.first_deposit.is_none()
            && let Some(proof) = row.send.proofs.first().cloned()
        {
            row.first_deposit = Some(proof);
            dirty = true;
        }
        if row.send_count > 0
            && row.send_count < MAX_CALLS
            && can_make_next(&row.send, now)
            && row.valid_until_secs > now
        {
            let next_count = row.send_count + 1;
            let new_key = format!("{}:{next_count}", row.request_record_id);
            let out = build_out(
                &row.request_envelope,
                &row.version_envelope,
                &row.endorsement_envelope,
                &row.refusals,
                row.first_deposit.as_deref(),
                &row.issuer_did,
                take_end(row.valid_until_secs, now),
            );
            row.send = store::SendState::new(new_key.clone());
            row.send_count = next_count;
            store::put_row(host, HELD, &id, &row).await.map_err(Response::internal_error)?;
            store::put_row(host, HELD, &out_key(&new_key), &out)
                .await
                .map_err(Response::internal_error)?;
            dirty = false;
            changed = true;
        }
        if dirty {
            store::put_row(host, HELD, &id, &row).await.map_err(Response::internal_error)?;
            changed = true;
        }
    }
    let _ = BTreeMap::<String, u32>::new();
    let _ = EepReissueRequestPayload {
        eep_id: String::new(),
        version: 0,
        eep_record: String::new(),
        endorsement: String::new(),
        reply_to: String::new(),
    };
    Ok(changed)
}
