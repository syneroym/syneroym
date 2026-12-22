//! `inbox.list` and `inbox.mark-seen`.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    envelope::Response,
    method::{
        Reply,
        inbox::{ListInput, ListOutput, MarkSeenInput, Notification, OkOutput},
    },
    paging, store,
};

use super::{NOTIFICATIONS, ensure_notifications};

pub(crate) const MAX_LIST_ROWS: usize = 100;
pub(crate) const DEFAULT_LIST_LIMIT: usize = 50;
pub(crate) const MAX_LIST_BYTES: usize = 768 * 1024;
pub(crate) const MAX_MARK_SEEN: usize = 100;

fn cursor_of(row: &Notification) -> String {
    format!("{}:{}", row.received_at_secs, row.id)
}

fn parse_cursor(cursor: &str) -> Option<(u64, &str)> {
    let (secs, id) = cursor.split_once(':')?;
    Some((secs.parse().ok()?, id))
}

pub(crate) async fn list<H: AppHost>(host: &H, input: ListInput) -> Reply<ListOutput> {
    if input.limit == Some(0) {
        return Err(Response::invalid_params("limit must be at least 1"));
    }
    ensure_notifications(host).await.map_err(Response::internal_error)?;
    let now = clock::now_secs();
    let limit = usize::try_from(input.limit.unwrap_or(DEFAULT_LIST_LIMIT as u32))
        .unwrap_or(MAX_LIST_ROWS)
        .min(MAX_LIST_ROWS);
    let mut rows: Vec<Notification> =
        paging::query_all(host, NOTIFICATIONS, None).await.map_err(Response::internal_error)?;
    rows.retain(|row| row.valid_until_secs > now);
    rows.sort_by(|a, b| b.received_at_secs.cmp(&a.received_at_secs).then_with(|| b.id.cmp(&a.id)));
    let unseen = rows.iter().filter(|row| !row.seen).count() as u64;
    let start = match input.after.as_deref() {
        Some(cursor) => {
            let (secs, id) = parse_cursor(cursor).ok_or_else(|| {
                Response::invalid_params("invalid cursor: use next_after from the previous answer")
            })?;
            rows.iter()
                .position(|row| {
                    row.received_at_secs < secs
                        || (row.received_at_secs == secs && row.id.as_str() < id)
                })
                .unwrap_or(rows.len())
        }
        None => 0,
    };
    let mut items: Vec<Notification> = Vec::new();
    let mut next_after = None;
    let mut used = 0usize;
    for row in rows.iter().skip(start) {
        if items.len() >= limit {
            next_after = items.last().map(cursor_of);
            break;
        }
        let row_len = serde_json::to_string(row).map(|s| s.len()).unwrap_or(usize::MAX);
        let sep = usize::from(!items.is_empty());
        if !items.is_empty() && used.saturating_add(sep).saturating_add(row_len) > MAX_LIST_BYTES {
            next_after = items.last().map(cursor_of);
            break;
        }
        items.push(row.clone());
        used = used.saturating_add(sep).saturating_add(row_len);
    }
    Ok(ListOutput { items, unseen, next_after })
}

pub(crate) async fn mark_seen<H: AppHost>(host: &H, input: MarkSeenInput) -> Reply<OkOutput> {
    if input.ids.len() > MAX_MARK_SEEN {
        return Err(Response::invalid_params(format!(
            "at most {MAX_MARK_SEEN} notification ids may be marked seen at once"
        )));
    }
    ensure_notifications(host).await.map_err(Response::internal_error)?;
    for id in input.ids {
        if let Some(mut row) = store::get_json::<H, Notification>(host, NOTIFICATIONS, &id)
            .await
            .map_err(Response::internal_error)?
            && !row.seen
        {
            row.seen = true;
            store::put_json(host, NOTIFICATIONS, &id, &row)
                .await
                .map_err(Response::internal_error)?;
        }
    }
    Ok(OkOutput {})
}

#[cfg(test)]
mod tests;
