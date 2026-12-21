//! `inbox.notify`: accept one match notification from an exchange on the
//! node's allow-list.

use syneroym_app_host::{AppDataLayer, AppHost, types::data_layer::DataLayerError};
use syneroym_roym_core::{
    admit::{self, Caller},
    clock,
    envelope::Response,
    intent::{self, IntentKind},
    method::{
        Reply,
        inbox::{
            MAX_NOTIFICATIONS, MAX_NOTIFY_FRAME_BYTES, NOTIFICATION_KEEP_SECS, NOTIFY_DAY_LIMIT,
            Notification, NotifyInput, NotifyRole, OkOutput, notify_digest,
        },
    },
    paging, signing, store,
    wire_slot::{self, Window},
};

use super::{
    EVENT_MATCH, INBOX_STORE, NOTIFICATIONS, allowed, ensure_notifications, mutes, refused,
};

const MAX_PRUNE_PER_WRITE: usize = 50;

pub(crate) async fn notify<H: AppHost>(host: &H, input: NotifyInput) -> Reply<OkOutput> {
    let now = clock::now_secs();
    let caller_key = check_caller(host).await?;
    check_owner_issuer(host, &input.own_issuer).await?;
    let serialized =
        serde_json::to_string(&input).map_err(|e| Response::internal_error(e.to_string()))?;
    if serialized.len() > MAX_NOTIFY_FRAME_BYTES {
        return Err(refused("too-large"));
    }
    let id = notify_digest(&input.key, input.role);
    if stored_row(host, &id).await?.is_some() {
        return Ok(OkOutput {});
    }
    if input.valid_until_secs <= now {
        return Err(refused("expired"));
    }
    if mutes::is_muted(host, &input.own_intent_id).await.map_err(Response::internal_error)? {
        return Err(refused("muted"));
    }
    check_matched(&input, now)?;
    bump_day_slot(host, &caller_key, now).await?;
    wire_slot::delete_old_counters(host, INBOX_STORE, now, 20).await?;

    ensure_notifications(host).await.map_err(Response::internal_error)?;
    let row = Notification {
        id: id.clone(),
        key: input.key.clone(),
        role: input.role,
        own_intent_id: input.own_intent_id.clone(),
        own_issuer: input.own_issuer.clone(),
        matched: input.matched,
        source_exchange: input.source_exchange,
        caller: caller_key,
        received_at_secs: now,
        valid_until_secs: input.valid_until_secs,
        seen: false,
    };
    store::put_json(host, NOTIFICATIONS, &id, &row).await.map_err(Response::internal_error)?;
    prune_notifications(host, now).await.map_err(Response::internal_error)?;
    let _ = host.record_event(EVENT_MATCH.to_string(), input.own_intent_id, Some(id)).await;
    Ok(OkOutput {})
}

async fn check_caller<H: AppHost>(host: &H) -> Result<String, Response> {
    match admit::caller(host).await {
        Caller::Internal => Ok("internal".to_string()),
        Caller::Verified(did) => {
            let allowed =
                allowed::is_allowed(host, &did).await.map_err(Response::internal_error)?;
            if allowed { Ok(did) } else { Err(refused("not-my-exchange")) }
        }
        Caller::Anonymous => Err(refused("not-my-exchange")),
    }
}

async fn check_owner_issuer<H: AppHost>(host: &H, own_issuer: &str) -> Result<(), Response> {
    let owner =
        signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    if owner == own_issuer { Ok(()) } else { Err(refused("not-yours")) }
}

async fn stored_row<H: AppHost>(host: &H, id: &str) -> Result<Option<Notification>, Response> {
    match AppDataLayer::get(host, NOTIFICATIONS.to_string(), id.to_string()).await {
        Ok(Some(row)) => serde_json::from_slice(&row.payload)
            .map(Some)
            .map_err(|e| Response::internal_error(e.to_string())),
        Ok(None) | Err(DataLayerError::CollectionNotFound) => Ok(None),
        Err(e) => Err(Response::internal_error(e.to_string())),
    }
}

async fn bump_day_slot<H: AppHost>(host: &H, caller_key: &str, now: u64) -> Result<(), Response> {
    let key = format!("day:caller:{caller_key}");
    match wire_slot::bump(host, INBOX_STORE, &key, now, NOTIFY_DAY_LIMIT, Window::Day).await {
        Ok(()) => Ok(()),
        Err(resp) if wire_slot::is_rate_limited(&resp) => Err(refused("rate-limited")),
        Err(resp) => Err(resp),
    }
}

fn check_matched(input: &NotifyInput, now: u64) -> Result<(), Response> {
    let verdict = intent::verify_envelope(&input.matched, now);
    if !verdict.verified {
        return Err(refused("not-verified"));
    }
    let Some(payload) = verdict.payload else {
        return Err(refused("not-verified"));
    };
    let record_id = verdict.record_id.unwrap_or_default();
    let fits = match input.role {
        NotifyRole::Wanter => {
            payload.kind == IntentKind::Offer
                && payload.intent_id == input.key.offering_id
                && record_id == input.key.offering_record_id
                && input.own_intent_id == input.key.want_id
        }
        NotifyRole::Offerer => {
            payload.kind == IntentKind::Want
                && payload.intent_id == input.key.want_id
                && input.own_intent_id == input.key.offering_id
        }
    };
    if fits { Ok(()) } else { Err(refused("bad-key")) }
}

async fn prune_notifications<H: AppHost>(host: &H, now: u64) -> Result<(), String> {
    let mut rows: Vec<(String, Notification)> =
        paging::query_all_with_ids(host, NOTIFICATIONS, None).await?;
    rows.sort_by(|a, b| {
        a.1.received_at_secs.cmp(&b.1.received_at_secs).then_with(|| a.0.cmp(&b.0))
    });
    let floor = now.saturating_sub(NOTIFICATION_KEEP_SECS);
    let mut remove: Vec<String> = Vec::new();
    let mut kept = 0usize;
    for (id, row) in &rows {
        let expired = row.valid_until_secs <= now || row.received_at_secs <= floor;
        if expired {
            if remove.len() < MAX_PRUNE_PER_WRITE {
                remove.push(id.clone());
            } else {
                kept += 1;
            }
        } else {
            kept += 1;
        }
    }
    let mut non_expired: Vec<String> = rows
        .iter()
        .filter(|(id, row)| {
            !(row.valid_until_secs <= now || row.received_at_secs <= floor) && !remove.contains(id)
        })
        .map(|(id, _)| id.clone())
        .collect();
    while kept > MAX_NOTIFICATIONS && remove.len() < MAX_PRUNE_PER_WRITE && !non_expired.is_empty()
    {
        let id = non_expired.remove(0);
        remove.push(id);
        kept -= 1;
    }
    for id in remove {
        AppDataLayer::delete(host, NOTIFICATIONS.to_string(), id)
            .await
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
