//! Whether a waiting notification still has something true to say.

use syneroym_app_host::AppHost;
use syneroym_roym_core::method::exchange::ExchangeSettings;

use super::{
    super::super::{
        PUBLICATIONS, get_json, hide_ops,
        publication_ops::PublicationRow,
        search_ops, status_cache,
        status_cache::{AuthorityView, CacheRowMap, ListedGuard},
    },
    QueueRow,
};

pub(super) async fn recheck_row<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    views: &[AuthorityView<'_>],
    row: &QueueRow,
    now: u64,
    cache_rows: &mut CacheRowMap,
) -> Result<Option<String>, String> {
    let publication = match row.matched_envelope {
        Some(_) => None,
        None => match matched_publication(host, row).await? {
            Some(publication) => Some(publication),
            None => return Ok(None),
        },
    };
    let own_rows = search_ops::rows_for_intent(host, &row.own_intent_id).await?;
    let Some(own_row) = own_rows.iter().find(|r| r.record_id == row.own_record_id) else {
        return Ok(None);
    };
    if own_row.inbox_address.as_deref() != Some(row.inbox_address.as_str()) || !own_row.notify {
        return Ok(None);
    }
    if !listed_row(host, settings, views, own_row, now, cache_rows).await? {
        return Ok(None);
    }
    let Some(publication) = publication else {
        // A friend's match: only a hide here can take it back.
        let hidden = hide_ops::active_hide_for_intent(host, &row.match_intent_id, now).await?;
        return Ok(hidden.is_none().then(|| row.matched_envelope.clone()).flatten());
    };
    let matched_rows = search_ops::rows_for_intent(host, &row.match_intent_id).await?;
    let Some(matched_row) = matched_rows.iter().find(|r| r.record_id == row.matched_record_id)
    else {
        return Ok(None);
    };
    if !listed_row(host, settings, views, matched_row, now, cache_rows).await? {
        return Ok(None);
    }
    Ok(Some(publication.envelope))
}

async fn matched_publication<H: AppHost>(
    host: &H,
    row: &QueueRow,
) -> Result<Option<PublicationRow>, String> {
    let publication =
        get_json::<H, PublicationRow>(host, PUBLICATIONS, &row.matched_record_id).await?;
    Ok(publication
        .filter(|p| p.record_id == row.matched_record_id && p.intent_id == row.match_intent_id))
}

async fn listed_row<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    views: &[AuthorityView<'_>],
    row: &search_ops::BrowseIndexRow,
    now: u64,
    cache_rows: &mut CacheRowMap,
) -> Result<bool, String> {
    status_cache::listed(
        host,
        settings,
        views,
        &row.issuer,
        &row.intent_id,
        ListedGuard {
            listed_by: row.listed_by.as_deref(),
            from_secs: row.listed_from_secs,
            until_secs: row.listed_until_secs,
            now,
        },
        cache_rows,
    )
    .await
}
