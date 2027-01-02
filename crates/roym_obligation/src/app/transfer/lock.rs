//! A's transfer lock: rounds on A's node for one version.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    eep::{self, EepError, transfer::MAX_AFTER_REFUSALS},
    envelope::Response,
    method::{
        Reply,
        obligation::{TransferLockInput, TransferLockOutput, TransferUnlockInput, WireOk},
    },
    paging, person,
    record::Envelope,
    signing,
};

use super::{
    super::{
        refused,
        store::{self, HELD, LockAnswerRow, LockFreeRow, LockRow, LockUse, lock_key, lockuse_key},
    },
    TransferWant, check_transfer_terms, usable_for_transfer,
};

/// True while a lock on the version holds: a `lock:` row exists, its
/// `lockuse:` is not freed, and no `lockfree:` row exists.
pub(crate) async fn holds<H: AppHost>(host: &H, eep_id: &str, version: u32) -> Reply<bool> {
    let mut round = 1u32;
    loop {
        let row = store::get_row::<H, LockRow>(host, HELD, &lock_key(eep_id, version, round))
            .await
            .map_err(Response::internal_error)?;
        if row.is_none() {
            return Ok(false);
        }
        let use_row =
            store::get_row::<H, LockUse>(host, HELD, &lockuse_key(eep_id, version, round))
                .await
                .map_err(Response::internal_error)?;
        match use_row {
            None => return Ok(true),
            Some(LockUse::Freed { .. }) => {}
            Some(LockUse::Endorsed { .. }) => {
                let freed = store::get_row::<H, LockFreeRow>(
                    host,
                    HELD,
                    &store::lockfree_key(eep_id, version, round),
                )
                .await
                .map_err(Response::internal_error)?
                .is_some();
                if !freed {
                    return Ok(true);
                }
            }
        }
        let Some(next) = round.checked_add(1) else { return Ok(false) };
        round = next;
    }
}

/// Every lock round for one version, oldest first. Rounds are contiguous.
pub(crate) async fn all_locks<H: AppHost>(
    host: &H,
    eep_id: &str,
    version: u32,
) -> Reply<Vec<(u32, LockRow)>> {
    let mut rows = Vec::new();
    let mut round = 1u32;
    loop {
        let Some(row) = store::get_row::<H, LockRow>(host, HELD, &lock_key(eep_id, version, round))
            .await
            .map_err(Response::internal_error)?
        else {
            break;
        };
        rows.push((round, row));
        let Some(next) = round.checked_add(1) else { break };
        round = next;
    }
    Ok(rows)
}

/// Every lock row of one agreement and commitment across versions.
pub(crate) async fn locks_for_commitment<H: AppHost>(
    host: &H,
    agreement: &str,
    commitment_id: &str,
) -> Reply<Vec<(String, u32, u32, LockRow)>> {
    let rows: Vec<(String, u32, u32, LockRow)> = paging::filter_map(host, HELD, None, |r| {
        let rest = r.id.strip_prefix("lock:")?;
        let mut parts = rest.rsplitn(3, ':');
        let round = parts.next()?.parse::<u32>().ok()?;
        let version = parts.next()?.parse::<u32>().ok()?;
        let eep_id = parts.next()?.to_string();
        let row: LockRow = serde_json::from_slice(&r.payload).ok()?;
        if row.agreement == agreement && row.commitment_id == commitment_id {
            Some((eep_id, version, round, row))
        } else {
            None
        }
    })
    .await
    .map_err(Response::internal_error)?;
    Ok(rows)
}

/// The record ids of the refusals A holds for earlier endorsements of this
/// version, from the `lockanswer:` rows of those rounds.
pub(crate) async fn refusals_for_version<H: AppHost>(
    host: &H,
    eep_id: &str,
    version: u32,
) -> Reply<Vec<String>> {
    let prefix = format!("lockanswer:{eep_id}:{version}:");
    let rows: Vec<LockAnswerRow> = paging::filter_map(host, HELD, None, |r| {
        if !r.id.starts_with(&prefix) {
            return None;
        }
        serde_json::from_slice(&r.payload).ok()
    })
    .await
    .map_err(Response::internal_error)?;
    Ok(rows.into_iter().filter(|row| row.kind == "refusal").map(|row| row.record_id).collect())
}

async fn reusable_round<H: AppHost>(
    host: &H,
    input: &TransferLockInput,
    part_minor: Option<i64>,
) -> Reply<Option<u32>> {
    for (eep_id, version, round, row) in
        locks_for_commitment(host, &input.agreement, &input.commitment_id).await?
    {
        if eep_id != input.terms.eep_id
            || version != input.terms.version
            || row.to_did != input.to_did
            || row.part_minor != part_minor
            || row.refusals != input.terms.refusals
            || row.quote_expires_at_secs != input.quote_expires_at_secs
        {
            continue;
        }
        let freed_use = matches!(
            store::get_row::<H, LockUse>(host, HELD, &lockuse_key(&eep_id, version, round))
                .await
                .map_err(Response::internal_error)?,
            Some(LockUse::Freed { .. })
        );
        let free_exists = store::get_row::<H, LockFreeRow>(
            host,
            HELD,
            &store::lockfree_key(&eep_id, version, round),
        )
        .await
        .map_err(Response::internal_error)?
        .is_some();
        if !freed_use && !free_exists {
            return Ok(Some(round));
        }
    }
    Ok(None)
}

/// `obligation.transfer-lock`: checks the shared rule and writes the next
/// lock round.
pub(crate) async fn transfer_lock<H: AppHost>(
    host: &H,
    input: TransferLockInput,
) -> Reply<TransferLockOutput> {
    let now = clock::now_secs();
    store::ensure_held(host).await.map_err(Response::internal_error)?;
    let me = signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    if !person::is_did_key(&input.to_did)
        || input.to_did == me
        || input.to_did == input.terms.issuer_did
    {
        return Err(refused("eep-transfer-party"));
    }
    if input.terms.refusals.len() > MAX_AFTER_REFUSALS {
        return Err(refused("eep-invalid"));
    }
    let terms_env = Envelope::from_json(&input.terms.version_envelope)
        .map_err(|e| Response::internal_error(e.to_string()))?;
    let terms_payload = eep::parse_payload(&terms_env.payload).map_err(EepError::into_response)?;
    let part_minor = (input.terms.face_value_minor != terms_payload.face_value_minor)
        .then_some(input.terms.face_value_minor);
    if let Some(round) = reusable_round(host, &input, part_minor).await? {
        return Ok(TransferLockOutput { round });
    }
    let want = TransferWant {
        eep_id: &input.terms.eep_id,
        version: input.terms.version,
        eep_record: &input.terms.eep_record,
        issuer_did: &input.terms.issuer_did,
        to_did: Some(&input.to_did),
        refusals: &input.terms.refusals,
        currency: None,
        face_value_minor: input.terms.face_value_minor,
    };
    let usable = usable_for_transfer(host, &want, now).await?;
    check_transfer_terms(&usable.payload, None, input.terms.face_value_minor)?;
    let existing = all_locks(host, &input.terms.eep_id, input.terms.version).await?;
    let next_round = existing.last().map_or(1, |(round, _)| round.saturating_add(1));
    let row = LockRow {
        agreement: input.agreement.clone(),
        commitment_id: input.commitment_id.clone(),
        to_did: input.to_did.clone(),
        part_minor,
        refusals: input.terms.refusals.clone(),
        created_at_secs: now,
        quote_expires_at_secs: input.quote_expires_at_secs,
    };
    let bytes = store::row_bytes(&row).map_err(Response::internal_error)?;
    let key = lock_key(&input.terms.eep_id, input.terms.version, next_round);
    let clash = store::create_rows(host, HELD, vec![(key, bytes)])
        .await
        .map_err(Response::internal_error)?;
    if clash.is_some() {
        return Err(refused("eep-being-passed"));
    }
    // Each side writes its own row first and then reads the other's row.
    if super::returning_rows_for(host, &input.terms.eep_id, input.terms.version)
        .await?
        .iter()
        .any(|(_, r)| now < r.quote_expires_at_secs.saturating_add(30 * 86_400))
    {
        let freed = LockUse::Freed { why: "return-started".to_string() };
        store::create_rows(
            host,
            HELD,
            vec![(
                lockuse_key(&input.terms.eep_id, input.terms.version, next_round),
                store::row_bytes(&freed).map_err(Response::internal_error)?,
            )],
        )
        .await
        .map_err(Response::internal_error)?;
        return Err(refused("eep-in-use"));
    }
    Ok(TransferLockOutput { round: next_round })
}

/// `obligation.transfer-unlock`: frees A's lock for a commitment when the
/// deal ended before an endorsement, and ends its unfinished returns.
pub(crate) async fn transfer_unlock<H: AppHost>(
    host: &H,
    input: TransferUnlockInput,
) -> Reply<WireOk> {
    store::ensure_held(host).await.map_err(Response::internal_error)?;
    for (eep_id, version, round, _) in
        locks_for_commitment(host, &input.agreement, &input.commitment_id).await?
    {
        let key = lockuse_key(&eep_id, version, round);
        if store::get_row::<H, LockUse>(host, HELD, &key)
            .await
            .map_err(Response::internal_error)?
            .is_none()
        {
            let bytes = store::row_bytes(&LockUse::Freed { why: input.why.clone() })
                .map_err(Response::internal_error)?;
            store::create_rows(host, HELD, vec![(key, bytes)])
                .await
                .map_err(Response::internal_error)?;
        }
    }
    let returning: Vec<String> = paging::filter_map(host, HELD, None, |r| {
        if !r.id.starts_with("returning:") {
            return None;
        }
        let row: store::ReturningRow = serde_json::from_slice(&r.payload).ok()?;
        (row.agreement == input.agreement).then_some(r.id.clone())
    })
    .await
    .map_err(Response::internal_error)?;
    for id in returning {
        let _ = store::delete_row(host, HELD, &id).await;
    }
    Ok(WireOk {})
}
