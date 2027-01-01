//! Bounded cleanup pass for finished outbox pairs, answered demands, coded
//! declines, and finished holdings responses.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{paging, record::Envelope};

use super::{HeldRows, outbox::OutboxRows};
use crate::app::{
    eeplog,
    store::{
        self, DeclineRow, EEPS, HELD, HoldingSendRow, HoldingsReqRow, IssuerDemandRow, OUTBOX,
        decline_rec_key, holding_send_key, out_key, sent_key,
    },
    wire,
};

/// Maximum deleted rows across all rules in one drive pass.
pub(crate) const MAX_CLEANED: usize = 200;
/// Age after send before `out:` and `sent:` cleanup runs.
pub(crate) const SENT_KEEP_SECS: u64 = 86_400;
/// Age after end/creation before demand, coded-decline, and holdings cleanup
/// runs.
pub(crate) const ANSWERED_KEEP_SECS: u64 = 30 * 86_400;

/// Outbox index entry marking an issuer send ready for `out:`/`sent:` cleanup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct GcRow {
    pub(crate) collection: String,
    pub(crate) sent_at_secs: u64,
}

/// Runs all cleanup rules up to `MAX_CLEANED` deleted rows. A failing rule
/// stops only itself so later rules still run, increments `cleanup_errors`,
/// and leaves `again = false`.
pub(super) async fn run<H: AppHost>(
    host: &H,
    now: u64,
    held: &HeldRows,
    outbox: &OutboxRows,
) -> (u32, bool, u32) {
    let mut cleaned = 0u32;
    let mut more = false;
    let mut errors = 0u32;

    record_step(clean_held_pairs(host, now, held, &mut cleaned).await, &mut more, &mut errors);
    if !more {
        record_step(
            clean_issuer_gc(host, now, &outbox.gc, &mut cleaned).await,
            &mut more,
            &mut errors,
        );
    }
    if !more {
        record_step(clean_issuer_demands(host, now, &mut cleaned).await, &mut more, &mut errors);
    }
    if !more {
        record_step(clean_coded_declines(host, now, &mut cleaned).await, &mut more, &mut errors);
    }
    if !more {
        record_step(clean_holdings_requests(host, now, &mut cleaned).await, &mut more, &mut errors);
    }

    (cleaned, more && errors == 0, errors)
}

fn record_step(res: Result<bool, String>, more: &mut bool, errors: &mut u32) {
    match res {
        Ok(step_more) => *more |= step_more,
        Err(_) => *errors += 1,
    }
}

fn budget_allows(cleaned: u32, cost: usize) -> bool {
    let used = cleaned as usize;
    used < MAX_CLEANED && (used.saturating_add(cost) <= MAX_CLEANED || used == 0)
}

async fn clean_held_pairs<H: AppHost>(
    host: &H,
    now: u64,
    held: &HeldRows,
    cleaned: &mut u32,
) -> Result<bool, String> {
    let active_keys: HashSet<&str> = held
        .acks
        .iter()
        .map(|(_, r)| &r.send)
        .chain(held.demands.iter().map(|(_, r)| &r.send))
        .chain(held.splits.iter().map(|(_, r)| &r.send))
        .chain(held.holdings.iter().map(|(_, r)| &r.send))
        .chain(held.takes.iter().map(|(_, r)| &r.send))
        .chain(held.asks.iter().map(|(_, r)| &r.send))
        .filter(|send| !(super::is_final(&send.state) && send.final_read))
        .map(|send| send.idempotency_key.as_str())
        .collect();
    let out_ids: HashSet<&str> = held.out.iter().map(|(id, _)| id.as_str()).collect();

    for (sent_id, sent) in &held.sent {
        let Some(key) = sent_id.strip_prefix("sent:") else { continue };
        if sent.sent_at_secs.saturating_add(SENT_KEEP_SECS) > now || active_keys.contains(key) {
            continue;
        }
        let out_id = out_key(key);
        let has_out = out_ids.contains(out_id.as_str());
        let cost = if has_out { 2 } else { 1 };
        if !budget_allows(*cleaned, cost) {
            return Ok(true);
        }
        // Delete `out:` before `sent:` so an incomplete pair is never re-sent.
        if has_out {
            store::delete_row(host, HELD, &out_id).await?;
            *cleaned += 1;
        }
        store::delete_row(host, HELD, sent_id).await?;
        *cleaned += 1;
    }
    Ok(false)
}

async fn clean_issuer_gc<H: AppHost>(
    host: &H,
    now: u64,
    gc_rows: &[(String, GcRow)],
    cleaned: &mut u32,
) -> Result<bool, String> {
    for (gc_id, gc) in gc_rows {
        let Some(key) = gc_id.strip_prefix("gc:") else { continue };
        if gc.sent_at_secs.saturating_add(SENT_KEEP_SECS) > now {
            continue;
        }
        let out_id = out_key(key);
        let sent_id = sent_key(key);
        let has_out = store::get_row::<H, Value>(host, &gc.collection, &out_id).await?.is_some();
        let has_sent = store::get_row::<H, Value>(host, &gc.collection, &sent_id).await?.is_some();
        let cost = 1 + usize::from(has_out) + usize::from(has_sent);
        if !budget_allows(*cleaned, cost) {
            return Ok(true);
        }
        if has_out {
            store::delete_row(host, &gc.collection, &out_id).await?;
            *cleaned += 1;
        }
        if has_sent {
            store::delete_row(host, &gc.collection, &sent_id).await?;
            *cleaned += 1;
        }
        store::delete_row(host, OUTBOX, gc_id).await?;
        *cleaned += 1;
    }
    Ok(false)
}

fn is_demand_due(dmd: &IssuerDemandRow, now: u64) -> bool {
    match dmd.state.as_str() {
        "quoted" | "declined" => {
            dmd.answered_at_secs.is_some_and(|at| at.saturating_add(ANSWERED_KEEP_SECS) <= now)
        }
        "received" => dmd.answer_by_secs.saturating_add(ANSWERED_KEEP_SECS) <= now,
        _ => false,
    }
}

async fn clean_issuer_demands<H: AppHost>(
    host: &H,
    now: u64,
    cleaned: &mut u32,
) -> Result<bool, String> {
    let rows: Vec<(String, IssuerDemandRow)> =
        paging::filter_map(host, EEPS, Some(json!({ "kind": "demand" }).to_string()), |row| {
            let dmd = serde_json::from_slice::<IssuerDemandRow>(&row.payload).ok()?;
            Some((row.id, dmd))
        })
        .await?;
    let due: Vec<(String, IssuerDemandRow)> =
        rows.into_iter().filter(|(_, dmd)| is_demand_due(dmd, now)).collect();
    if due.is_empty() {
        return Ok(false);
    }
    let rem = MAX_CLEANED.saturating_sub(*cleaned as usize);
    if rem == 0 {
        return Ok(true);
    }
    let take = due.len().min(rem);
    let hit_cap = due.len() > take;
    eeplog::derive_demand_entries(host, &due[..take], now).await?;
    for (id, _) in &due[..take] {
        store::delete_row(host, EEPS, id).await?;
        *cleaned += 1;
    }
    Ok(hit_cap)
}

async fn clean_coded_declines<H: AppHost>(
    host: &H,
    now: u64,
    cleaned: &mut u32,
) -> Result<bool, String> {
    let rows: Vec<(String, DeclineRow)> =
        paging::filter_map(host, EEPS, Some(json!({ "kind": "decline" }).to_string()), |row| {
            let decl = serde_json::from_slice::<DeclineRow>(&row.payload).ok()?;
            Some((row.id, decl))
        })
        .await?;
    for (decl_id, decl) in rows {
        if !decl.coded {
            continue;
        }
        let env = Envelope::from_json(&decl.envelope).ok();
        let issued_at = env.as_ref().map_or(decl.answer_by_secs, |e| e.issued_at_secs);
        if decl.answer_by_secs.max(issued_at).saturating_add(ANSWERED_KEEP_SECS) > now {
            continue;
        }
        let rec_key =
            env.as_ref().and_then(|e| e.record_id().ok()).map(|rec_id| decline_rec_key(&rec_id));
        let has_rec = match &rec_key {
            Some(k) => store::get_row::<H, Value>(host, EEPS, k).await?.is_some(),
            None => false,
        };
        let cost = 1 + usize::from(has_rec);
        if !budget_allows(*cleaned, cost) {
            return Ok(true);
        }
        if has_rec && let Some(k) = &rec_key {
            store::delete_row(host, EEPS, k).await?;
            *cleaned += 1;
        }
        store::delete_row(host, EEPS, &decl_id).await?;
        *cleaned += 1;
    }
    Ok(false)
}

async fn clean_holdings_requests<H: AppHost>(
    host: &H,
    now: u64,
    cleaned: &mut u32,
) -> Result<bool, String> {
    let rows: Vec<(String, HoldingsReqRow)> =
        paging::filter_map(host, EEPS, Some(json!({ "kind": "holdreq" }).to_string()), |row| {
            let req = serde_json::from_slice::<HoldingsReqRow>(&row.payload).ok()?;
            Some((row.id, req))
        })
        .await?;
    for (req_id, req) in rows {
        if req.created_at_secs.saturating_add(ANSWERED_KEEP_SECS) > now {
            continue;
        }
        let chunks = req.version_count.div_ceil(wire::MAX_RECORDS);
        let mut chunk_ids = Vec::new();
        let mut all_done = true;
        for chunk in 1..=chunks {
            let send_id = holding_send_key(&req.request_record_id, chunk);
            if let Some(row) = store::get_row::<H, HoldingSendRow>(host, EEPS, &send_id).await? {
                if !(super::is_final(&row.send.state) && row.send.final_read) {
                    all_done = false;
                    break;
                }
                chunk_ids.push(send_id);
            }
        }
        if !all_done {
            continue;
        }
        for chunk_id in chunk_ids {
            if !budget_allows(*cleaned, 1) {
                return Ok(true);
            }
            store::delete_row(host, EEPS, &chunk_id).await?;
            *cleaned += 1;
        }
        if !budget_allows(*cleaned, 1) {
            return Ok(true);
        }
        store::delete_row(host, EEPS, &req_id).await?;
        *cleaned += 1;
    }
    Ok(false)
}
