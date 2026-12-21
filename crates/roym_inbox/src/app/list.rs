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

pub(crate) async fn list<H: AppHost>(host: &H, input: ListInput) -> Reply<ListOutput> {
    ensure_notifications(host).await.map_err(Response::internal_error)?;
    let now = clock::now_secs();
    let limit = usize::try_from(input.limit.unwrap_or(DEFAULT_LIST_LIMIT as u32))
        .unwrap_or(MAX_LIST_ROWS)
        .min(MAX_LIST_ROWS);
    let mut rows: Vec<Notification> =
        paging::query_all(host, NOTIFICATIONS, None).await.map_err(Response::internal_error)?;
    rows.retain(|row| row.valid_until_secs > now);
    rows.sort_by(|a, b| b.received_at_secs.cmp(&a.received_at_secs).then_with(|| a.id.cmp(&b.id)));
    let unseen = rows.iter().filter(|row| !row.seen).count() as u64;
    let start = match input.after.as_deref() {
        Some(cursor) => rows.iter().position(|row| row.id == cursor).map_or(0, |i| i + 1),
        None => 0,
    };
    let mut items: Vec<Notification> = Vec::new();
    let mut next_after = None;
    for (index, row) in rows.iter().enumerate().skip(start) {
        if items.len() >= limit {
            next_after = items.last().map(|item| item.id.clone());
            break;
        }
        items.push(row.clone());
        let answer = ListOutput { items: items.clone(), unseen, next_after: None };
        let size = serde_json::to_string(&answer).map(|s| s.len()).unwrap_or(usize::MAX);
        if size > MAX_LIST_BYTES && items.len() > 1 {
            items.pop();
            next_after = items.last().map(|item| item.id.clone());
            break;
        }
        if index + 1 >= rows.len() {
            next_after = None;
        }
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
