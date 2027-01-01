//! A's transfer lock: rounds on A's node for one version.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    envelope::Response,
    method::{
        Reply,
        obligation::{TransferLockInput, TransferLockOutput, TransferUnlockInput, WireOk},
    },
};

use super::{
    super::{
        refused,
        store::{self, HELD, LockFreeRow, LockRow, LockUse, lock_key, lockuse_key},
    },
    TransferWant, usable_for_transfer,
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

/// Every lock round for one version, oldest first.
pub(crate) async fn all_locks<H: AppHost>(
    host: &H,
    eep_id: &str,
    version: u32,
) -> Reply<Vec<(u32, LockRow)>> {
    let prefix = format!("lock:{eep_id}:{version}:");
    let mut rows: Vec<(u32, LockRow)> =
        syneroym_roym_core::paging::filter_map(host, HELD, None, |r| {
            let rest = r.id.strip_prefix(&prefix)?;
            let round = rest.parse::<u32>().ok()?;
            let row: LockRow = serde_json::from_slice(&r.payload).ok()?;
            Some((round, row))
        })
        .await
        .map_err(Response::internal_error)?;
    rows.sort_by_key(|(round, _)| *round);
    Ok(rows)
}

/// Every lock row of one agreement and commitment across versions.
pub(crate) async fn locks_for_commitment<H: AppHost>(
    host: &H,
    agreement: &str,
    commitment_id: &str,
) -> Reply<Vec<(String, u32, u32, LockRow)>> {
    let rows: Vec<(String, u32, u32, LockRow)> =
        syneroym_roym_core::paging::filter_map(host, HELD, None, |r| {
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

/// The refusals A holds for earlier endorsements of this version, from the
/// `lockanswer:` rows of those rounds.
pub(crate) async fn refusals_for_version<H: AppHost>(
    host: &H,
    eep_id: &str,
    version: u32,
) -> Reply<Vec<String>> {
    let prefix = format!("lockanswer:{eep_id}:{version}:");
    let rows: Vec<store::LockAnswerRow> =
        syneroym_roym_core::paging::filter_map(host, HELD, None, |r| {
            if !r.id.starts_with(&prefix) {
                return None;
            }
            serde_json::from_slice(&r.payload).ok()
        })
        .await
        .map_err(Response::internal_error)?;
    Ok(rows.into_iter().filter(|row| row.kind == "refusal").map(|row| row.record_id).collect())
}

/// `obligation.transfer-lock`: checks the shared rule and writes the next
/// lock round.
pub(crate) async fn transfer_lock<H: AppHost>(
    host: &H,
    input: TransferLockInput,
) -> Reply<TransferLockOutput> {
    let now = clock::now_secs();
    store::ensure_held(host).await.map_err(Response::internal_error)?;
    let want = TransferWant {
        eep_id: &input.terms.eep_id,
        version: input.terms.version,
        eep_record: &input.terms.eep_record,
        issuer_did: &input.terms.issuer_did,
        to_did: Some(&input.to_did),
        refusals: &input.terms.refusals,
    };
    let usable = usable_for_transfer(host, &want, now).await?;
    let part_minor = (input.terms.face_value_minor != usable.payload.face_value_minor)
        .then_some(input.terms.face_value_minor);
    if let Some(part) = part_minor {
        if part <= 0 || part >= usable.payload.face_value_minor {
            return Err(refused("eep-terms-mismatch"));
        }
    }
    let mut refusal_ids = Vec::with_capacity(input.terms.refusals.len());
    for text in &input.terms.refusals {
        refusal_ids.push(super::record_id_of(text)?);
    }
    let existing = all_locks(host, &input.terms.eep_id, input.terms.version).await?;
    let next_round = existing.last().map_or(1, |(round, _)| round.saturating_add(1));
    let row = LockRow {
        agreement: input.agreement.clone(),
        commitment_id: input.commitment_id.clone(),
        to_did: input.to_did.clone(),
        part_minor,
        refusals: refusal_ids,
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
    Ok(TransferLockOutput { round: next_round })
}

/// `obligation.transfer-unlock`: frees A's lock for a commitment when the
/// deal ended before an endorsement.
pub(crate) async fn transfer_unlock<H: AppHost>(
    host: &H,
    input: TransferUnlockInput,
) -> Reply<WireOk> {
    let now = clock::now_secs();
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
            let _ = store::create_rows(host, HELD, vec![(key, bytes)])
                .await
                .map_err(Response::internal_error)?;
        }
        // A return marked for this deal ends with it.
        let _ = store::delete_row(
            host,
            HELD,
            &store::returning_key(&eep_id, version, &input.agreement),
        )
        .await;
    }
    let _ = now;
    Ok(WireOk {})
}
