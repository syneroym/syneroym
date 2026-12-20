//! Sends withdrawn want versions to the exchanges in `published_to`.

use std::collections::HashMap;

use syneroym_app_host::{
    AppHost, AppQueued,
    types::{
        proxy::{CallOptions, CallTarget},
        queued::{QueueOptions, QueuedState},
    },
};
use syneroym_roym_core::{
    admit, clock,
    image::sha256_hex,
    intent::IntentStatus,
    method::{
        SiblingError, call_sibling,
        catalog::{IntentGetOutput, IntentKeyInput},
        exchange::PublishInput,
    },
    services,
};

use super::super::{
    publication_ops,
    published_to::{self, PublishedToRow, PublishedToWithdrawal},
};

pub(in crate::app) const MAX_WITHDRAWALS_PER_DRIVE: usize = 20;
const MAX_SENDS_PER_DRIVE: usize = 2;
pub(in crate::app) const MAX_ROWS_EXAMINED_PER_DRIVE: usize = 100;
pub(in crate::app) const EXAMINE_BUDGET_MS: u64 = 1_000;
const MAX_TRIES: u32 = 5;
const SEND_WINDOW_MS: u64 = 2_500;
const RETRY_UNTIL_SECS: u64 = 30 * 86_400;

pub(in crate::app) async fn run<H: AppHost>(host: &H, deadline_ms: u64) -> Result<bool, String> {
    run_until(host, deadline_ms, &|| clock::now_ms().max(0) as u64).await
}

pub(in crate::app) async fn run_until<H: AppHost>(
    host: &H,
    deadline_ms: u64,
    now_ms: &(dyn Fn() -> u64 + Send + Sync),
) -> Result<bool, String> {
    let start_ms = now_ms();
    let now = start_ms / 1_000;
    let rows = published_to::live_want_rows(host).await?;
    let mut again = rows.len() > MAX_ROWS_EXAMINED_PER_DRIVE;
    let own_exchange = admit::service_id(host).await;
    let mut sends = 0usize;
    let mut work = 0usize;
    let mut examined = 0usize;
    let mut examine_ms = 0u64;
    let mut cache: HashMap<String, Option<IntentGetOutput>> = HashMap::new();
    for (_, row) in rows.iter().take(MAX_ROWS_EXAMINED_PER_DRIVE) {
        if examine_ms > EXAMINE_BUDGET_MS {
            again = true;
            break;
        }
        examined += 1;
        let mut row = row.clone();
        if skip_row(host, &mut row, now).await? {
            continue;
        }
        let (current, over_budget) =
            current_for(host, &row.intent_id, &mut cache, now_ms, &mut examine_ms).await?;
        if over_budget {
            again = true;
        }
        let Some(current) = current.filter(|c| c.status == IntentStatus::Withdrawn) else {
            row.checked_at_secs = now;
            published_to::store_row(host, &row).await?;
            continue;
        };
        if work == MAX_WITHDRAWALS_PER_DRIVE {
            again = true;
            break;
        }
        work += 1;
        let stop = if row.address == own_exchange {
            apply_own_withdrawal(host, &mut row, &current, now).await?;
            false
        } else {
            advance_remote(host, &mut row, &current, deadline_ms, start_ms, now_ms, now, &mut sends)
                .await?
        };
        if stop {
            again = true;
            break;
        }
    }
    again |= work == MAX_WITHDRAWALS_PER_DRIVE || examined == MAX_ROWS_EXAMINED_PER_DRIVE;
    Ok(again)
}

async fn skip_row<H: AppHost>(
    host: &H,
    row: &mut PublishedToRow,
    now: u64,
) -> Result<bool, String> {
    if row.closes_at_secs.is_some_and(|closes| closes <= now) {
        row.done = true;
        row.checked_at_secs = now;
        published_to::store_row(host, row).await?;
        return Ok(true);
    }
    if row.withdrawal.as_ref().is_some_and(|w| w.stopped) {
        row.checked_at_secs = now;
        published_to::store_row(host, row).await?;
        return Ok(true);
    }
    Ok(false)
}

async fn current_for<H: AppHost>(
    host: &H,
    intent_id: &str,
    cache: &mut HashMap<String, Option<IntentGetOutput>>,
    now_ms: &(dyn Fn() -> u64 + Send + Sync),
    examine_ms: &mut u64,
) -> Result<(Option<IntentGetOutput>, bool), String> {
    if let Some(cached) = cache.get(intent_id) {
        return Ok((cached.clone(), false));
    }
    let started = now_ms();
    let loaded = load_withdrawn_want(host, intent_id).await?;
    *examine_ms = examine_ms.saturating_add(now_ms().saturating_sub(started));
    cache.insert(intent_id.to_string(), loaded.clone());
    Ok((loaded, *examine_ms > EXAMINE_BUDGET_MS))
}

#[allow(clippy::too_many_arguments)]
async fn advance_remote<H: AppHost>(
    host: &H,
    row: &mut PublishedToRow,
    current: &IntentGetOutput,
    deadline_ms: u64,
    start_ms: u64,
    now_ms: &(dyn Fn() -> u64 + Send + Sync),
    now: u64,
    sends: &mut usize,
) -> Result<bool, String> {
    let matching = row.withdrawal.as_ref().filter(|w| w.record_id == current.record_id).cloned();
    match matching {
        Some(w) => match poll_status(host, &w.key).await? {
            Some(QueuedState::Delivered) => {
                row.record_id = w.record_id.clone();
                row.withdrawn = true;
                row.withdrawal = None;
                row.checked_at_secs = now;
                row.published_at_secs = now;
                published_to::store_row(host, row).await?;
                Ok(false)
            }
            Some(QueuedState::Pending | QueuedState::Deposited) => {
                row.checked_at_secs = now;
                published_to::store_row(host, row).await?;
                Ok(false)
            }
            Some(QueuedState::Rejected { .. } | QueuedState::GivenUp) => {
                let tries = w.tries.saturating_add(1);
                if !can_start_send(start_ms, now_ms(), deadline_ms, *sends) {
                    return Ok(true);
                }
                if tries >= MAX_TRIES {
                    set_stopped(row, &current.record_id, &w.key, tries, now);
                    published_to::store_row(host, row).await?;
                    return Ok(false);
                }
                let key = withdrawal_key(&row.address, &current.record_id, tries);
                start_send(host, row, current, &key, tries, now).await?;
                *sends += 1;
                Ok(false)
            }
            None => {
                let tries = w.tries.saturating_add(1);
                if !can_start_send(start_ms, now_ms(), deadline_ms, *sends) {
                    return Ok(true);
                }
                if tries >= MAX_TRIES {
                    set_stopped(row, &current.record_id, &w.key, tries, now);
                    published_to::store_row(host, row).await?;
                    return Ok(false);
                }
                reenqueue_same_key(host, row, current, &w, tries, now).await?;
                *sends += 1;
                Ok(false)
            }
        },
        None => {
            if !can_start_send(start_ms, now_ms(), deadline_ms, *sends) {
                return Ok(true);
            }
            let key = withdrawal_key(&row.address, &current.record_id, 0);
            start_send(host, row, current, &key, 0, now).await?;
            *sends += 1;
            Ok(false)
        }
    }
}

async fn reenqueue_same_key<H: AppHost>(
    host: &H,
    row: &mut PublishedToRow,
    current: &IntentGetOutput,
    w: &PublishedToWithdrawal,
    tries: u32,
    now: u64,
) -> Result<(), String> {
    row.withdrawal = Some(PublishedToWithdrawal {
        record_id: w.record_id.clone(),
        key: w.key.clone(),
        queued_at_secs: now,
        tries,
        stopped: false,
    });
    row.checked_at_secs = now;
    published_to::store_row(host, row).await?;
    if enqueue_current(host, row, current, &w.key, now).await.is_err() {
        let failed = tries.saturating_add(1);
        row.withdrawal = Some(PublishedToWithdrawal {
            record_id: w.record_id.clone(),
            key: w.key.clone(),
            queued_at_secs: now,
            tries: failed,
            stopped: failed >= MAX_TRIES,
        });
        row.checked_at_secs = now;
        published_to::store_row(host, row).await?;
    }
    Ok(())
}

fn can_start_send(start_ms: u64, now_ms: u64, deadline_ms: u64, sends: usize) -> bool {
    sends < MAX_SENDS_PER_DRIVE
        && now_ms.saturating_sub(start_ms) <= SEND_WINDOW_MS
        && now_ms < deadline_ms
}

fn withdrawal_key(address: &str, record_id: &str, tries: u32) -> String {
    let digest = sha256_hex(format!("{address}|{record_id}|{tries}").as_bytes());
    format!("wd:{tries}:{digest}")
}

fn set_stopped(row: &mut PublishedToRow, record_id: &str, key: &str, tries: u32, now: u64) {
    row.withdrawal = Some(PublishedToWithdrawal {
        record_id: record_id.to_string(),
        key: key.to_string(),
        queued_at_secs: now,
        tries,
        stopped: true,
    });
    row.checked_at_secs = now;
}

async fn load_withdrawn_want<H: AppHost>(
    host: &H,
    intent_id: &str,
) -> Result<Option<IntentGetOutput>, String> {
    let got = call_sibling::<_, IntentKeyInput, Option<IntentGetOutput>>(
        host,
        services::CATALOG,
        "intent.get",
        &IntentKeyInput { intent_id: intent_id.to_string() },
    )
    .await;
    match got {
        Ok(v) => Ok(v),
        Err(SiblingError::Refused(_)) => Ok(None),
        Err(SiblingError::Transport(e) | SiblingError::BadReply(e)) => Err(e),
    }
}

async fn poll_status<H: AppHost>(host: &H, key: &str) -> Result<Option<QueuedState>, String> {
    match AppQueued::queued_status(host, key.to_string()).await {
        Ok(Some(status)) => Ok(Some(status.state)),
        Ok(None) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

async fn apply_own_withdrawal<H: AppHost>(
    host: &H,
    row: &mut PublishedToRow,
    current: &IntentGetOutput,
    now: u64,
) -> Result<(), String> {
    if row.withdrawal.as_ref().is_none_or(|w| w.record_id != current.record_id) {
        row.withdrawal = Some(PublishedToWithdrawal {
            record_id: current.record_id.clone(),
            key: String::new(),
            queued_at_secs: now,
            tries: 0,
            stopped: false,
        });
    }
    let reply = publication_ops::publish(
        host,
        PublishInput { envelope: current.envelope.clone(), storefront: None, thumbnail: None },
    )
    .await;
    match reply {
        Ok(_) => {
            row.record_id = current.record_id.clone();
            row.withdrawn = true;
            row.withdrawal = None;
            row.checked_at_secs = now;
            row.published_at_secs = now;
        }
        Err(_) => {
            let tries = row.withdrawal.as_ref().map_or(0, |w| w.tries).saturating_add(1);
            row.withdrawal = Some(PublishedToWithdrawal {
                record_id: current.record_id.clone(),
                key: String::new(),
                queued_at_secs: now,
                tries,
                stopped: tries >= MAX_TRIES,
            });
            row.checked_at_secs = now;
        }
    }
    published_to::store_row(host, row).await
}

async fn start_send<H: AppHost>(
    host: &H,
    row: &mut PublishedToRow,
    current: &IntentGetOutput,
    key: &str,
    tries: u32,
    now: u64,
) -> Result<(), String> {
    row.withdrawal = Some(PublishedToWithdrawal {
        record_id: current.record_id.clone(),
        key: key.to_string(),
        queued_at_secs: now,
        tries,
        stopped: false,
    });
    row.checked_at_secs = now;
    published_to::store_row(host, row).await?;
    if enqueue_current(host, row, current, key, now).await.is_err() {
        let failed_tries = tries.saturating_add(1);
        row.withdrawal = Some(PublishedToWithdrawal {
            record_id: current.record_id.clone(),
            key: key.to_string(),
            queued_at_secs: now,
            tries: failed_tries,
            stopped: failed_tries >= MAX_TRIES,
        });
        row.checked_at_secs = now;
        published_to::store_row(host, row).await?;
    }
    Ok(())
}

async fn enqueue_current<H: AppHost>(
    host: &H,
    row: &PublishedToRow,
    current: &IntentGetOutput,
    key: &str,
    now: u64,
) -> Result<(), String> {
    let frame = serde_json::json!({
        "method": "exchange.publish",
        "params": { "envelope": current.envelope },
    })
    .to_string();
    let params = serde_json::json!([frame]).to_string();
    AppQueued::enqueue_tracked(
        host,
        CallTarget::Service(row.address.clone()),
        services::EXCHANGE.interface.to_string(),
        "invoke".to_string(),
        params,
        Some(CallOptions {
            protocol: None,
            idempotent: true,
            timeout_ms: None,
            routing_key: None,
            idempotency_key: Some(key.to_string()),
        }),
        QueueOptions { deposit_first: false, retry_until_secs: Some(now + RETRY_UNTIL_SECS) },
    )
    .await
    .map_err(|e| e.to_string())
}
