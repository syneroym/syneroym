//! `exchange.forwarded-match`: a friend found an offering for one of this
//! exchange's wants. It is checked here, against the want as it is now, before
//! the wanter is told.

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    envelope::Response,
    intent::{self, IntentKind, IntentPayload, IntentStatus},
    matching,
    method::{
        Reply,
        exchange::{ExchangeSettings, friends::ForwardedMatchInput},
        inbox::{NotifyKey, NotifyRole, OkOutput},
    },
    paging,
    record::Envelope,
    taxonomy,
};

use super::{
    caller_friend, refusal,
    sends::{self, FriendSend, SendItem},
};
use crate::app::{
    NOTIFY_QUEUE, PUBLICATIONS, counts,
    drive::notify_queue::{self, QueueCaps, QueueRequest, QueueRow},
    get_json, hide_ops,
    publication_ops::{self, PublicationRow},
    search_ops::{self, BrowseIndexRow},
    status_cache::{self, CacheRowMap, ListedGuard},
};

/// The most matches one friend may send for one version of a want.
pub(in crate::app) const MAX_MATCHES_PER_WANT: usize = 50;

struct CurrentWant {
    row: BrowseIndexRow,
    payload: IntentPayload,
}

struct Matched {
    intent_id: String,
    record_id: String,
}

pub(crate) async fn forwarded_match<H: AppHost>(
    host: &H,
    input: ForwardedMatchInput,
) -> Reply<OkOutput> {
    let (friend, settings) = caller_friend(host).await?;
    if input.source_exchange != friend {
        return Err(refusal("source-mismatch"));
    }
    let now = clock::now_secs();
    was_sent(host, &friend, &input.want_id).await?;
    let want = current_want(host, &settings, &input.want_id, now).await?;
    check_count(host, &friend, &want, &input.matched, now).await?;
    let matched = check_match(host, &want, &input.matched, now).await?;
    enqueue(host, &friend, &want, &matched, &input.matched, now)
        .await
        .map_err(Response::internal_error)?;
    Ok(OkOutput {})
}

async fn was_sent<H: AppHost>(host: &H, friend: &str, want_id: &str) -> Result<(), Response> {
    sends::ensure_sends(host).await.map_err(Response::internal_error)?;
    let row: Option<FriendSend> = sends::load(host, &sends::want_row_id(friend, want_id))
        .await
        .map_err(Response::internal_error)?;
    if !row.is_some_and(|row| matches!(row.item, SendItem::Want { sent_before: true, .. })) {
        return Err(refusal("want-unknown"));
    }
    Ok(())
}

/// The want, while it is open, listed here and asks to be told.
async fn current_want<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    want_id: &str,
    now: u64,
) -> Result<CurrentWant, Response> {
    let rows =
        search_ops::rows_for_intent(host, want_id).await.map_err(Response::internal_error)?;
    let Some(row) = rows.into_iter().find(|row| {
        row.status == "active"
            && row.columns.kind == IntentKind::Want
            && row.closes_at_secs > now
            && row.inbox_address.is_some()
    }) else {
        return Err(refusal("want-unknown"));
    };
    let views =
        status_cache::load_views(host, settings, now).await.map_err(Response::internal_error)?;
    let listed = status_cache::listed(
        host,
        settings,
        &views,
        &row.issuer,
        &row.intent_id,
        ListedGuard {
            listed_by: row.listed_by.as_deref(),
            from_secs: row.listed_from_secs,
            until_secs: row.listed_until_secs,
            now,
        },
        &mut CacheRowMap::new(),
    )
    .await
    .map_err(Response::internal_error)?;
    if !listed {
        return Err(refusal("want-unknown"));
    }
    let publication: Option<PublicationRow> =
        get_json(host, PUBLICATIONS, &row.record_id).await.map_err(Response::internal_error)?;
    let payload = publication
        .and_then(|p| Envelope::from_json(&p.envelope).ok())
        .and_then(|env| serde_json::from_value(env.payload).ok())
        .ok_or_else(|| refusal("want-unknown"))?;
    Ok(CurrentWant { row, payload })
}

/// A friend may send only so many matches for one version of a want. A repeat
/// of a match that is already queued does not count.
async fn check_count<H: AppHost>(
    host: &H,
    friend: &str,
    want: &CurrentWant,
    envelope: &str,
    now: u64,
) -> Result<(), Response> {
    notify_queue::ensure_queue(host).await.map_err(Response::internal_error)?;
    let filter = json!({ "$and": [
        { "own_intent_id": want.row.intent_id },
        { "own_record_id": want.row.record_id },
        { "source_exchange": friend },
    ] })
    .to_string();
    let held =
        paging::count(host, NOTIFY_QUEUE, Some(filter)).await.map_err(Response::internal_error)?;
    if held < MAX_MATCHES_PER_WANT {
        return Ok(());
    }
    let verdict = intent::verify_envelope(envelope, now);
    if let (Some(payload), Some(record_id)) = (verdict.payload, verdict.record_id) {
        let key = NotifyKey {
            want_id: want.row.intent_id.clone(),
            offering_id: payload.intent_id,
            offering_record_id: record_id,
        };
        let id = notify_queue::queue_id(NotifyRole::Wanter, &key);
        let queued: Option<QueueRow> =
            get_json(host, NOTIFY_QUEUE, &id).await.map_err(Response::internal_error)?;
        if queued.is_some() {
            return Ok(());
        }
    }
    Err(refusal("too-many-matches"))
}

async fn check_match<H: AppHost>(
    host: &H,
    want: &CurrentWant,
    envelope: &str,
    now: u64,
) -> Result<Matched, Response> {
    let verdict = intent::verify_envelope(envelope, now);
    if !verdict.verified {
        return Err(publication_ops::verify_refusal(&verdict));
    }
    let (Some(payload), Some(record_id), Some(issuer), Some(issued_at_secs)) =
        (verdict.payload, verdict.record_id, verdict.issuer, verdict.issued_at_secs)
    else {
        return Err(Response::internal_error(
            "a verified verdict carried no payload, record id or issuer",
        ));
    };
    let hidden = hide_ops::active_hide_for_intent(host, &payload.intent_id, now)
        .await
        .map_err(Response::internal_error)?;
    let Some(taxonomy) = taxonomy::base() else {
        return Err(Response::internal_error("the base taxonomy did not load"));
    };
    let matches = hidden.is_none()
        && payload.kind == IntentKind::Offer
        && payload.status == IntentStatus::Active
        && issuer != want.row.issuer
        && matching::pair(taxonomy, &want.payload, &payload, issued_at_secs, now);
    if !matches {
        return Err(refusal("not-a-match"));
    }
    Ok(Matched { intent_id: payload.intent_id, record_id })
}

/// Queues the notification to the wanter, under the same limits and the same
/// queue id as a match found here, so one offering notifies once.
async fn enqueue<H: AppHost>(
    host: &H,
    friend: &str,
    want: &CurrentWant,
    matched: &Matched,
    envelope: &str,
    now: u64,
) -> Result<(), String> {
    let Some(inbox_address) = want.row.inbox_address.as_deref() else {
        return Ok(());
    };
    let mut counts = counts::load(host).await?;
    let mut caps =
        QueueCaps::load(host, notify_queue::PENDING_CAP, notify_queue::FINISHED_CAP).await?;
    let request = QueueRequest {
        role: NotifyRole::Wanter,
        own_intent_id: &want.row.intent_id,
        own_record_id: &want.row.record_id,
        own_issuer: &want.row.issuer,
        inbox_address,
        match_intent_id: &matched.intent_id,
        matched_record_id: &matched.record_id,
        matched_envelope: envelope,
        keep_envelope: true,
        want_closes_at_secs: want.row.closes_at_secs,
        source_exchange: friend,
    };
    let outcome =
        notify_queue::enqueue_with_state(host, &request, &mut counts, now, &mut caps).await;
    counts::save(host, &counts).await?;
    outcome?;
    let _ = host
        .record_event(
            "exchange.job".to_string(),
            want.row.intent_id.clone(),
            Some(want.row.record_id.clone()),
        )
        .await;
    Ok(())
}
