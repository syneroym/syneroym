//! `obligation.claim`, `.claim-confirm` and `.claim-release`: claim rounds
//! on live EEP versions.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    eep::{self, EepStatus},
    envelope::Response,
    method::{
        Reply,
        obligation::{ClaimInput, ClaimOutput, ClaimReleaseInput, WireOk},
    },
    record,
};

use super::store::{
    self, ClaimRow, ConfirmedRow, EEPS, FreeRow, FreeWhy, KeyRow, OPEN_CLAIMS, OpenClaimRow,
    VersionRow, claim_key, claim_link_key, confirmed_key, free_key, version_key,
};
use crate::app::refused;

/// `obligation.claim`: locks a live EEP version for one agreement commitment.
/// A repeat for the same `(agreement, commitment)` answers success only while
/// its current round holds.
pub(crate) async fn claim<H: AppHost>(host: &H, input: ClaimInput) -> Reply<ClaimOutput> {
    claim_at(host, &input, clock::now_secs()).await
}

/// `obligation.claim-confirm`: marks the active claim round as part of a
/// formed agreement, or takes a new round if the unconfirmed claim was freed.
pub(crate) async fn claim_confirm<H: AppHost>(host: &H, input: ClaimInput) -> Reply<ClaimOutput> {
    let now = clock::now_secs();
    store::ensure_eeps(host).await.map_err(Response::internal_error)?;
    store::ensure_open_claims(host).await.map_err(Response::internal_error)?;
    let round = match newest_key(host, &input.agreement, &input.commitment_id).await? {
        Some((_, key))
            if key.eep_id == input.eep_id
                && key.version == input.version
                && round_holds(host, &key.eep_id, key.version, key.round).await? =>
        {
            key.round
        }
        _ => claim_at(host, &input, now).await?.round,
    };
    let conf_key = confirmed_key(&input.eep_id, input.version, round);
    if store::get_row::<H, ConfirmedRow>(host, EEPS, &conf_key)
        .await
        .map_err(Response::internal_error)?
        .is_none()
    {
        let bytes =
            store::row_bytes(&ConfirmedRow { at_secs: now }).map_err(Response::internal_error)?;
        let _ = store::create_rows(host, EEPS, vec![(conf_key, bytes)])
            .await
            .map_err(Response::internal_error)?;
    }
    store::delete_row(host, OPEN_CLAIMS, &claim_key(&input.eep_id, input.version, round))
        .await
        .map_err(Response::internal_error)?;
    Ok(ClaimOutput { round })
}

/// `obligation.claim-release`: frees the current claim round for one
/// commitment when it still holds and no newer version exists. Idempotent.
pub(crate) async fn claim_release<H: AppHost>(host: &H, input: ClaimReleaseInput) -> Reply<WireOk> {
    let now = clock::now_secs();
    store::ensure_eeps(host).await.map_err(Response::internal_error)?;
    store::ensure_open_claims(host).await.map_err(Response::internal_error)?;
    let Some((_, key)) = newest_key(host, &input.agreement, &input.commitment_id).await? else {
        return Ok(WireOk {});
    };
    let Some(claim_row) =
        store::get_row::<H, ClaimRow>(host, EEPS, &claim_key(&key.eep_id, key.version, key.round))
            .await
            .map_err(Response::internal_error)?
    else {
        return Ok(WireOk {});
    };
    if claim_row.agreement != input.agreement || claim_row.commitment_id != input.commitment_id {
        return Ok(WireOk {});
    }
    if store::get_row::<H, FreeRow>(host, EEPS, &free_key(&key.eep_id, key.version, key.round))
        .await
        .map_err(Response::internal_error)?
        .is_some()
    {
        return Ok(WireOk {});
    }
    if let Some(next_v) = key.version.checked_add(1)
        && store::get_row::<H, VersionRow>(host, EEPS, &version_key(&key.eep_id, next_v))
            .await
            .map_err(Response::internal_error)?
            .is_some()
    {
        return Ok(WireOk {});
    }
    let free = FreeRow { why: FreeWhy::from(input.why), at_secs: now };
    let bytes = store::row_bytes(&free).map_err(Response::internal_error)?;
    let _ = store::create_rows(
        host,
        EEPS,
        vec![(free_key(&key.eep_id, key.version, key.round), bytes)],
    )
    .await
    .map_err(Response::internal_error)?;
    store::delete_row(host, OPEN_CLAIMS, &claim_key(&key.eep_id, key.version, key.round))
        .await
        .map_err(Response::internal_error)?;
    Ok(WireOk {})
}

pub(crate) async fn claim_at<H: AppHost>(
    host: &H,
    input: &ClaimInput,
    now: u64,
) -> Reply<ClaimOutput> {
    store::ensure_eeps(host).await.map_err(Response::internal_error)?;
    store::ensure_open_claims(host).await.map_err(Response::internal_error)?;
    if store::get_row::<H, VersionRow>(host, EEPS, &version_key(&input.eep_id, 1))
        .await
        .map_err(Response::internal_error)?
        .is_none()
    {
        return Err(refused("eep-unknown"));
    }

    // A repeat for the same `(agreement, commitment)` succeeds while its
    // current round holds, even after the EEP's expiry.
    let latest_key = newest_key(host, &input.agreement, &input.commitment_id).await?;
    if let Some((_, key)) = &latest_key
        && key.eep_id == input.eep_id
        && key.version == input.version
        && round_holds(host, &key.eep_id, key.version, key.round).await?
    {
        if store::get_row::<H, ConfirmedRow>(
            host,
            EEPS,
            &confirmed_key(&key.eep_id, key.version, key.round),
        )
        .await
        .map_err(Response::internal_error)?
        .is_none()
        {
            store::put_row(
                host,
                OPEN_CLAIMS,
                &claim_key(&key.eep_id, key.version, key.round),
                &OpenClaimRow { quote_expires_at_secs: input.quote_expires_at_secs },
            )
            .await
            .map_err(Response::internal_error)?;
        }
        return Ok(ClaimOutput { round: key.round });
    }

    check_new_round_rules(host, input, now).await?;

    let (latest_round, latest_holds) = newest_round(host, &input.eep_id, input.version).await?;
    if latest_holds {
        return Err(refused("eep-claimed"));
    }
    let next_round = latest_round.saturating_add(1);
    let next_gen = latest_key.as_ref().map_or(1, |(g, _)| g.saturating_add(1));
    let claim_row = ClaimRow {
        agreement: input.agreement.clone(),
        commitment_id: input.commitment_id.clone(),
        quote_expires_at_secs: input.quote_expires_at_secs,
        created_at_secs: now,
        purpose: store::ClaimPurpose::Return,
    };
    let key_row =
        KeyRow { eep_id: input.eep_id.clone(), version: input.version, round: next_round };
    let open_id = claim_key(&input.eep_id, input.version, next_round);
    let rows = vec![
        (open_id.clone(), store::row_bytes(&claim_row).map_err(Response::internal_error)?),
        (
            claim_link_key(&input.agreement, &input.commitment_id, next_gen),
            store::row_bytes(&key_row).map_err(Response::internal_error)?,
        ),
    ];
    // Write the index row before the fence so a fault never leaves an open
    // claim that `obligation.drive` cannot see. If `create_rows` fails or
    // loses a race, `lapse_claims` uses the winner's `claim:` row expiry and
    // drops an orphan index entry once overdue.
    store::put_row(
        host,
        OPEN_CLAIMS,
        &open_id,
        &OpenClaimRow { quote_expires_at_secs: input.quote_expires_at_secs },
    )
    .await
    .map_err(Response::internal_error)?;
    let clash = store::create_rows(host, EEPS, rows).await.map_err(Response::internal_error)?;
    if clash.is_some() {
        if let Some((_, key)) = newest_key(host, &input.agreement, &input.commitment_id).await?
            && key.eep_id == input.eep_id
            && key.version == input.version
            && round_holds(host, &key.eep_id, key.version, key.round).await?
        {
            return Ok(ClaimOutput { round: key.round });
        }
        return Err(refused("eep-claimed"));
    }
    Ok(ClaimOutput { round: next_round })
}

async fn check_new_round_rules<H: AppHost>(host: &H, input: &ClaimInput, now: u64) -> Reply<()> {
    if input.version == 0 {
        return Err(refused("eep-terms-mismatch"));
    }
    if let Some(next_v) = input.version.checked_add(1)
        && store::get_row::<H, VersionRow>(host, EEPS, &version_key(&input.eep_id, next_v))
            .await
            .map_err(Response::internal_error)?
            .is_some()
    {
        return Err(refused("version-superseded"));
    }
    let Some(ver_row) =
        store::get_row::<H, VersionRow>(host, EEPS, &version_key(&input.eep_id, input.version))
            .await
            .map_err(Response::internal_error)?
    else {
        return Err(refused("eep-unknown"));
    };
    let env = record::Envelope::from_json(&ver_row.envelope)
        .map_err(|e| Response::internal_error(e.to_string()))?;
    let payload =
        eep::parse_payload(&env.payload).map_err(|e| Response::internal_error(e.to_string()))?;
    let rec_id = env.record_id().map_err(|e| Response::internal_error(e.to_string()))?;

    if payload.status == EepStatus::Closed {
        return Err(refused("eep-closed"));
    }
    if payload.holder_did != input.holder_did {
        return Err(refused("not-holder"));
    }
    if rec_id != input.eep_record
        || payload.face_value_minor != input.face_value_minor
        || payload.currency != input.currency
    {
        return Err(refused("eep-terms-mismatch"));
    }
    if now >= ver_row.expires_at_secs {
        return Err(refused("eep-expired"));
    }
    Ok(())
}

/// Probes `key:<agreement>:<commitment>:<generation>` from generation 1 upward
/// until a generation is missing.
pub(crate) async fn newest_key<H: AppHost>(
    host: &H,
    agreement: &str,
    commitment_id: &str,
) -> Reply<Option<(u32, KeyRow)>> {
    let mut generation = 1u32;
    let mut latest = None;
    while let Some(row) = store::get_row::<H, KeyRow>(
        host,
        EEPS,
        &claim_link_key(agreement, commitment_id, generation),
    )
    .await
    .map_err(Response::internal_error)?
    {
        latest = Some((generation, row));
        let Some(next) = generation.checked_add(1) else { break };
        generation = next;
    }
    Ok(latest)
}

/// Probes `claim:<eep_id>:<version>:<round>` from round 1 upward, returning
/// the newest round number and whether it still holds (no `free:` row).
pub(crate) async fn newest_round<H: AppHost>(
    host: &H,
    eep_id: &str,
    version: u32,
) -> Reply<(u32, bool)> {
    let mut round = 1u32;
    let mut latest = 0u32;
    while store::get_row::<H, ClaimRow>(host, EEPS, &claim_key(eep_id, version, round))
        .await
        .map_err(Response::internal_error)?
        .is_some()
    {
        latest = round;
        let Some(next) = round.checked_add(1) else { break };
        round = next;
    }
    if latest == 0 {
        return Ok((0, false));
    }
    let freed = store::get_row::<H, FreeRow>(host, EEPS, &free_key(eep_id, version, latest))
        .await
        .map_err(Response::internal_error)?
        .is_some();
    Ok((latest, !freed))
}

pub(crate) async fn round_holds<H: AppHost>(
    host: &H,
    eep_id: &str,
    version: u32,
    round: u32,
) -> Reply<bool> {
    let claimed = store::get_row::<H, ClaimRow>(host, EEPS, &claim_key(eep_id, version, round))
        .await
        .map_err(Response::internal_error)?
        .is_some();
    if !claimed {
        return Ok(false);
    }
    let freed = store::get_row::<H, FreeRow>(host, EEPS, &free_key(eep_id, version, round))
        .await
        .map_err(Response::internal_error)?
        .is_some();
    Ok(!freed)
}

#[cfg(test)]
mod tests;
