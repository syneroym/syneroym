//! Server half: publication ingestion, safety limits, retention, and deletion.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use syneroym_app_host::{AppDataLayer, AppHost, types::data_layer::IndexType};
use syneroym_roym_core::{
    admit::{self, Caller},
    clock,
    envelope::Response,
    intent::{self, IntentStatus, IntentVerdict},
    method::{
        NoParams, PublicationLimitsInput, Reply,
        catalog::IntentKeyInput,
        exchange::{ExchangeSettings, PublishInput, PublishOutput},
    },
    paging,
    safety::{self, Admission, PublicationLimits},
    storefront,
};

pub(in crate::app) mod marks;
use marks::StoredVersion;

#[cfg(test)]
mod tests;

use super::{
    NODE_STATE, PUBLICATION_LOG, PUBLICATIONS, SEARCH_INDEX, SETTINGS, SETTINGS_KEY, WITHDRAWALS,
    admission, ensure_coll, ensure_search_index,
    evidence::publishers,
    friends::sends::{self, Ending, SendWhat},
    get_json, idx, matching_jobs, no_exchange, owner_did_or_node, put_json, search_ops,
    status_cache, synorg, thumbnail_ops, warning_log,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PublicationRow {
    pub(crate) envelope: String,
    pub(crate) record_id: String,
    pub(crate) intent_id: String,
    pub(crate) issuer: String,
    pub(crate) published_by: String,
    /// The envelope's own signed clock -- never the exchange's
    /// `received_at_secs` -- so a later publish can tell whether an
    /// incoming envelope is actually newer.
    pub(crate) issued_at_secs: u64,
    pub(crate) received_at_secs: u64,
    /// The verified shop name the offering's owner last sent. The exchange
    /// stores only the name, never the storefront.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) shop_name: Option<String>,
    /// The storefront's own signed clock, so an older storefront never
    /// replaces a newer name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) storefront_issued_at_secs: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct UnpublishOutput {
    pub intent_id: String,
    pub unpublished: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PublicationsOutput {
    pub publications: Vec<PublicationRow>,
}

const PRUNE_MARKER_KEY: &str = "prune_marker";
/// The retention prune runs at most this often. A read verb that finds
/// the stored marker fresher than this skips the prune entirely, so an
/// anonymous caller looping `exchange.info` or `exchange.search`
/// cannot turn every call into a pair of unindexed delete scans.
const PRUNE_MIN_INTERVAL_SECS: u64 = 300;

pub(in crate::app) async fn load_publication_limits<H: AppHost>(
    host: &H,
) -> Result<PublicationLimits, String> {
    match synorg::load_settings(host).await? {
        Some(s) => Ok(s.publication_limits),
        None => Ok(PublicationLimits::default()),
    }
}

/// Every `publication_log` row for `published_by` -- the identity the
/// router verified for the connection, never the envelope's own `issuer`
/// -- strictly newer than `now - window_secs`. Filtered at the host, not
/// scanned and dropped in the guest.
async fn publication_secs_in_window<H: AppHost>(
    host: &H,
    published_by: &str,
    window_secs: u64,
    now: u64,
) -> Result<Vec<u64>, String> {
    ensure_coll(
        host,
        PUBLICATION_LOG,
        &[idx("published_by", IndexType::String), idx("at_secs", IndexType::Numeric)],
    )
    .await?;
    let floor = now.saturating_sub(window_secs);
    let filter =
        json!({ "$and": [ { "published_by": published_by }, { "at_secs": { "$gt": floor } } ] });
    paging::filter_map(host, PUBLICATION_LOG, Some(filter.to_string()), |row| {
        let v: Value = serde_json::from_slice(&row.payload).ok()?;
        v.get("at_secs").and_then(Value::as_u64)
    })
    .await
}

/// Deletes every `search_index` row for `intent_id`, whatever `area_index`
/// values it holds -- the fix for the stale-row bug a republish with fewer
/// areas would otherwise leave behind.
async fn delete_search_index_for<H: AppHost>(host: &H, intent_id: &str) -> Result<(), String> {
    ensure_search_index(host).await?;
    AppDataLayer::delete_many(
        host,
        SEARCH_INDEX.to_string(),
        json!({ "intent_id": intent_id }).to_string(),
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

pub(crate) async fn publish<H: AppHost>(host: &H, input: PublishInput) -> Reply<PublishOutput> {
    let caller = admit::caller(host).await;
    let published_by = match resolve_published_by(caller, host).await {
        Ok(did) => did,
        Err(resp) => return Err(resp),
    };
    let envelope = input.envelope;
    let now = clock::now_secs();
    let verdict: IntentVerdict = intent::verify_envelope(&envelope, now);
    if !verdict.verified {
        return Err(verify_refusal(&verdict));
    }
    let (Some(payload), Some(record_id), Some(issuer), Some(issued_at_secs)) =
        (verdict.payload, verdict.record_id, verdict.issuer, verdict.issued_at_secs)
    else {
        return Err(Response::internal_error(
            "a verified verdict carried no payload, record id or issuer",
        ));
    };
    let supersedes = verdict.supersedes;

    validate_publishable(&payload, now)?;

    // An exchange that has never declared itself (no `settings` row) is
    // not a SynOrg -- `exchange.info` already answers `null` for it, and
    // `exchange.publish` must refuse rather than silently accept a
    // stranger's bytes onto a disk with no stated retention policy to
    // bound them.
    let settings = match synorg::load_settings(host).await {
        Ok(Some(s)) => s,
        Ok(None) => return Err(no_exchange()),
        Err(e) => return Err(Response::internal_error(e)),
    };

    if let Err(e) = ensure_coll(host, PUBLICATIONS, &[idx("intent_id", IndexType::String)]).await {
        return Err(Response::internal_error(e));
    }
    if let Err(e) = ensure_search_index(host).await {
        return Err(Response::internal_error(e));
    }

    let version = VersionStamp { record_id: &record_id, issued_at_secs, supersedes: &supersedes };
    let existing_row =
        current_publication(host, &payload.intent_id, version, now, &settings).await?;

    if matches!(payload.status, IntentStatus::Withdrawn) {
        if existing_row.is_some() {
            publishers::note(host, &issuer, now).await;
        }
        return withdraw_publication(
            host,
            &payload.intent_id,
            RecordStamp { record_id, issued_at_secs, now },
            payload.closes_at_secs(),
            existing_row.is_some(),
            &envelope,
        )
        .await;
    }
    super::hide_ops::refuse_if_hidden(host, &payload.intent_id, now).await?;

    let shop = resolve_shop_name(input.storefront.as_deref(), &issuer, now, existing_row.as_ref())?;
    let validated_thumb = thumbnail_ops::validate_thumbnail(input.thumbnail.as_deref(), &payload)?;

    // A republish of the same signed version spends no publication budget only
    // when it brings a newer storefront. Any verified caller can replay the
    // current envelope, so a free rewrite for every replay would also keep the
    // offering alive past retention with no limit.
    let same_version = existing_row.as_ref().is_some_and(|row| row.record_id == record_id);
    let free_refresh = same_version && brings_a_newer_shop_name(&shop, existing_row.as_ref());
    if !free_refresh {
        let limits = settings.publication_limits;
        check_rate_limit(host, &published_by, &limits, now).await?;

        if let Err(e) = record_publication_and_prune(
            host,
            &published_by,
            &record_id,
            &limits,
            settings.retention_secs,
            now,
        )
        .await
        {
            return Err(Response::internal_error(e));
        }
    }
    admission::admit_publish(host, &settings, &issuer, &payload, now).await?;

    finish_publish(
        host,
        envelope,
        issuer,
        &payload,
        validated_thumb,
        PublishContext {
            stamp: RecordStamp { record_id, issued_at_secs, now },
            shop: &shop,
            published_by: &published_by,
            settings: &settings,
            same_version,
        },
    )
    .await
}

/// What a new version says about its place among the versions of its intent.
struct VersionStamp<'a> {
    record_id: &'a str,
    issued_at_secs: u64,
    supersedes: &'a Option<String>,
}

/// The publication held for this intent, after the new version has passed the
/// check that it is not older than what was published or withdrawn.
async fn current_publication<H: AppHost>(
    host: &H,
    intent_id: &str,
    version: VersionStamp<'_>,
    now: u64,
    settings: &ExchangeSettings,
) -> Result<Option<PublicationRow>, Response> {
    let existing_row =
        load_publication_for_offering(host, intent_id).await.map_err(Response::internal_error)?;
    let mark = marks::load(host, intent_id).await.map_err(Response::internal_error)?;
    let held = existing_row
        .as_ref()
        .map(|row| StoredVersion { record_id: &row.record_id, issued_at_secs: row.issued_at_secs });
    marks::check_not_stale(
        held,
        mark.as_ref(),
        version.record_id,
        version.issued_at_secs,
        version.supersedes.as_deref(),
        now,
        settings.retention_secs,
    )?;
    Ok(existing_row)
}

struct RecordStamp {
    record_id: String,
    issued_at_secs: u64,
    now: u64,
}

struct PublishContext<'a> {
    stamp: RecordStamp,
    shop: &'a ShopName,
    published_by: &'a str,
    settings: &'a ExchangeSettings,
    same_version: bool,
}

async fn finish_publish<H: AppHost>(
    host: &H,
    envelope: String,
    issuer: String,
    payload: &intent::IntentPayload,
    validated_thumb: Option<(String, String)>,
    context: PublishContext<'_>,
) -> Reply<PublishOutput> {
    let RecordStamp { record_id, issued_at_secs, now } = context.stamp;
    if let Err(e) = store_publication_and_index(
        host,
        PublishedRecord {
            envelope,
            record_id: record_id.clone(),
            issuer: issuer.clone(),
            issued_at_secs,
        },
        payload,
        context.shop,
        context.published_by,
        now,
        context.settings,
    )
    .await
    {
        return Err(Response::internal_error(e));
    }
    if let Err(e) = thumbnail_ops::store_or_keep(
        host,
        &payload.intent_id,
        &record_id,
        validated_thumb,
        payload,
        now,
    )
    .await
    {
        return Err(Response::internal_error(e));
    }
    publishers::note(host, &issuer, now).await;
    let version = matching_jobs::PublishedVersion {
        intent_id: payload.intent_id.clone(),
        record_id: record_id.clone(),
        kind: payload.kind,
        inbox_address: payload.inbox_address.clone(),
    };
    // The publication is already stored, so a job write that fails must not
    // turn the publish into an error; it is recorded for the next drive.
    if let Err(e) = matching_jobs::after_publish(host, &version, context.same_version, now).await {
        warning_log::record(host, format!("after-publish: {e}")).await;
    }
    Ok(PublishOutput {
        intent_id: payload.intent_id.clone(),
        record_id: Some(record_id),
        withdrawn: None,
    })
}

/// The name an exchange indexes next to an offering. A publish with no
/// storefront keeps the stored name: a storefront cannot be removed, so "no
/// storefront" only means this publisher did not send one. A storefront older
/// than the stored one is ignored, so a replay cannot bring an old name back.
struct ShopName {
    name: Option<String>,
    issued_at_secs: Option<u64>,
}

fn resolve_shop_name(
    storefront_text: Option<&str>,
    issuer: &str,
    now: u64,
    existing: Option<&PublicationRow>,
) -> Result<ShopName, Response> {
    let stored = ShopName {
        name: existing.and_then(|row| row.shop_name.clone()),
        issued_at_secs: existing.and_then(|row| row.storefront_issued_at_secs),
    };
    let Some(text) = storefront_text else { return Ok(stored) };
    let verdict = storefront::verify_envelope(text, now);
    // The storefront is an optional extra for the search text, so one this
    // build cannot read never decides whether the offering is published.
    if !verdict.verified {
        return Ok(stored);
    }
    if verdict.issuer.as_deref() != Some(issuer) {
        return Err(storefront_mismatch());
    }
    let Some(payload) = verdict.payload else {
        return Ok(stored);
    };
    if let Some(stored_at) = stored.issued_at_secs
        && verdict.issued_at_secs.unwrap_or(0) < stored_at
    {
        return Ok(stored);
    }
    Ok(ShopName { name: Some(payload.name), issued_at_secs: verdict.issued_at_secs })
}

/// Whether this publish carries a storefront newer than the stored name. A
/// stored `None` is older than any storefront.
fn brings_a_newer_shop_name(shop: &ShopName, existing: Option<&PublicationRow>) -> bool {
    let stored = existing.and_then(|row| row.storefront_issued_at_secs);
    match (shop.issued_at_secs, stored) {
        (Some(sent), Some(stored)) => sent > stored,
        (Some(_), None) => true,
        (None, _) => false,
    }
}

fn storefront_mismatch() -> Response {
    Response::invalid_params("the storefront belongs to another person")
        .with_data(json!({ "code": "storefront-mismatch" }))
}

/// A local dispatch (this node's own owner, through the Hub or
/// `roymctl`, or a same-node `exchange.publish-to-source` loopback)
/// arrives `Caller::Internal` -- `admit()` short-circuits to it
/// regardless of the wire table, by design (a local dispatch is
/// trusted for where it came from). It is a real, supported path, not
/// a state that "never happens": it publishes under this
/// installation's own recorded owner, never from a caller-supplied
/// value. `Caller::Anonymous` cannot reach a `VerifiedOnly` method
/// from the wire (`admit()` refuses it before this handler runs); the
/// arm exists only so the match stays exhaustive against a future
/// change to that contract.
async fn resolve_published_by<H: AppHost>(caller: Caller, host: &H) -> Result<String, Response> {
    match caller {
        Caller::Verified(did) => Ok(did),
        Caller::Internal => Ok(owner_did_or_node(host).await),
        Caller::Anonymous => Err(Response::internal_error(
            "exchange.publish reached with an anonymous caller, which admit() must never allow",
        )),
    }
}

pub(in crate::app) fn verify_refusal(verdict: &IntentVerdict) -> Response {
    let response = Response::invalid_params(
        verdict.reason.clone().unwrap_or_else(|| "not verified".to_string()),
    );
    match &verdict.code {
        Some(code) => response.with_data(json!({ "code": code })),
        None => response,
    }
}

pub(in crate::app) fn validate_publishable(
    payload: &intent::IntentPayload,
    now: u64,
) -> Result<(), Response> {
    match payload.status {
        IntentStatus::Draft => {
            return Err(Response::invalid_params("a draft offering may not be published"));
        }
        IntentStatus::Active => {
            if let Some(closes_at_secs) = payload.closes_at_secs()
                && closes_at_secs <= now
            {
                return Err(Response::invalid_params("this want is closed")
                    .with_data(json!({ "code": "want-closed" })));
            }
        }
        IntentStatus::Withdrawn => {}
    }
    if payload.conversation_address.trim().is_empty() {
        return Err(Response::internal_error(
            "a verified offering had an empty conversation_address",
        ));
    }
    Ok(())
}

/// Removes the stored publication and its index rows, consuming no rate
/// budget. Called only when `payload.status` is `Withdrawn`. A withdrawal mark
/// is written only when this exchange already held a publication for the
/// intent, so a withdrawn version of an unknown intent writes nothing.
async fn withdraw_publication<H: AppHost>(
    host: &H,
    intent_id: &str,
    stamp: RecordStamp,
    closes_at_secs: Option<u64>,
    held_publication: bool,
    envelope: &str,
) -> Reply<PublishOutput> {
    // Friends that were sent this want get this signed version, so it is kept
    // before the publication goes.
    let ending = Ending {
        intent_id,
        record_id: &stamp.record_id,
        what: SendWhat::Withdrawn,
        envelope: Some(envelope),
        closes_at_secs,
    };
    if let Err(e) = sends::end_want(host, ending, stamp.now).await {
        return Err(Response::internal_error(e));
    }
    if held_publication {
        let mark = marks::WithdrawalMark {
            intent_id: intent_id.to_string(),
            record_id: stamp.record_id,
            issued_at_secs: stamp.issued_at_secs,
            received_at_secs: stamp.now,
            closes_at_secs,
        };
        if let Err(e) = marks::write(host, &mark).await {
            return Err(Response::internal_error(e));
        }
    }
    if let Err(e) = AppDataLayer::delete_many(
        host,
        PUBLICATIONS.to_string(),
        json!({ "intent_id": intent_id }).to_string(),
    )
    .await
    {
        return Err(Response::internal_error(e.to_string()));
    }
    if let Err(e) = delete_search_index_for(host, intent_id).await {
        return Err(Response::internal_error(e));
    }
    if let Err(e) = thumbnail_ops::delete_for(host, intent_id).await {
        return Err(Response::internal_error(e));
    }
    if let Err(e) = matching_jobs::forget(host, intent_id).await {
        return Err(Response::internal_error(e));
    }
    Ok(PublishOutput { intent_id: intent_id.to_string(), record_id: None, withdrawn: Some(true) })
}

/// Keyed on `published_by` -- the identity the router verified for this
/// connection -- never on the envelope's own `issuer`. An issuer key is
/// self-minted and rotatable by whoever holds it, and the envelope's
/// bytes are served back verbatim by `exchange.search`, so keying on
/// `issuer` would let any caller either mint a fresh budget by rotating
/// keys, or exhaust a stranger's budget by replaying a signed envelope
/// that names them. `published_by` is stable per connection (a person's
/// own owner DID locally, an instance DID over the wire) and is exactly
/// the party a rate limit is supposed to bind.
async fn check_rate_limit<H: AppHost>(
    host: &H,
    published_by: &str,
    limits: &PublicationLimits,
    now: u64,
) -> Result<(), Response> {
    let prior_secs =
        match publication_secs_in_window(host, published_by, limits.window_secs, now).await {
            Ok(v) => v,
            Err(e) => return Err(Response::internal_error(e)),
        };
    match safety::admit_publication(&prior_secs, limits, now) {
        Admission::Allow => Ok(()),
        Admission::RateLimited { retry_after_secs } => Err(Response::err(
            -32602,
            format!("publication rate limit reached; retry in {retry_after_secs}s"),
        )
        .with_data(json!({ "admission": "rate-limited", "retry_after_secs": retry_after_secs }))),
        Admission::Blocked => Err(Response::internal_error("admit_publication returned Blocked")),
    }
}

/// The ledger row is written immediately on admission, not after the
/// several other awaited writes that follow it: the caller's rate-limit
/// read and this write are still two separate host calls, not one atomic
/// operation -- the data layer offers no compare-and-swap this call
/// could use instead -- but writing right away narrows the window a
/// second, concurrent `publish` could race through to the smallest span
/// available. Then prunes the limiter ledger and, per the SynOrg's own
/// retention policy, publications and their index rows past their
/// retention window -- in the one pass that already touches this data.
/// Unconditional here (owner-gated, already writing), unlike the
/// rate-gated read paths. Finally records this prune so a read verb in
/// the next few minutes skips its own -- the marker means "last time any
/// path pruned", not "last read".
async fn record_publication_and_prune<H: AppHost>(
    host: &H,
    published_by: &str,
    record_id: &str,
    limits: &PublicationLimits,
    retention_secs: u64,
    now: u64,
) -> Result<(), String> {
    let log_key = format!("{published_by}:{now}:{record_id}");
    put_json(
        host,
        PUBLICATION_LOG,
        &log_key,
        &json!({ "published_by": published_by, "at_secs": now }),
    )
    .await?;

    let log_floor = now.saturating_sub(limits.window_secs);
    AppDataLayer::delete_many(
        host,
        PUBLICATION_LOG.to_string(),
        json!({ "at_secs": { "$lte": log_floor } }).to_string(),
    )
    .await
    .map_err(|e| e.to_string())?;
    prune_expired_publications_now(host, retention_secs, now).await?;
    let _ = ensure_coll(host, NODE_STATE, &[]).await;
    let _ = put_json(host, NODE_STATE, PRUNE_MARKER_KEY, &json!({ "at_secs": now })).await;
    Ok(())
}

/// The verified envelope's own identity fields, kept together so
/// `store_publication_and_index` takes one struct instead of four
/// same-shaped `String` parameters a caller could transpose.
struct PublishedRecord {
    envelope: String,
    record_id: String,
    issuer: String,
    issued_at_secs: u64,
}

/// Replaces the prior stored version, new row written before the old is
/// deleted: a crash between the two steps then leaves both the old and
/// the new publication briefly present (a later publish or `reindex`
/// reconciles), never neither -- losing the row outright would also have
/// spent one of the offering owner's daily publications on nothing. Then
/// rebuilds this offering's search-index rows -- deleted before the
/// rebuild so a republish with fewer areas never leaves an orphaned row
/// behind.
async fn store_publication_and_index<H: AppHost>(
    host: &H,
    record: PublishedRecord,
    payload: &intent::IntentPayload,
    shop: &ShopName,
    published_by: &str,
    now: u64,
    settings: &ExchangeSettings,
) -> Result<(), String> {
    let PublishedRecord { envelope, record_id, issuer, issued_at_secs } = record;
    let pub_row = PublicationRow {
        envelope,
        record_id: record_id.clone(),
        intent_id: payload.intent_id.clone(),
        issuer: issuer.clone(),
        published_by: published_by.to_string(),
        issued_at_secs,
        received_at_secs: now,
        shop_name: shop.name.clone(),
        storefront_issued_at_secs: shop.issued_at_secs,
    };
    put_json(host, PUBLICATIONS, &record_id, &pub_row).await?;
    AppDataLayer::delete_many(
        host,
        PUBLICATIONS.to_string(),
        json!({ "$and": [
            { "intent_id": payload.intent_id },
            { "record_id": { "$ne": record_id } },
        ] })
        .to_string(),
    )
    .await
    .map_err(|e| e.to_string())?;

    delete_search_index_for(host, &payload.intent_id).await?;
    let views = status_cache::load_views(host, settings, now).await?;
    let ((from, until), listed_by) =
        status_cache::listed_window_for(host, settings, &views, &issuer, &payload.intent_id, now)
            .await?;
    for row in search_ops::build_index_rows(
        payload,
        &record_id,
        &issuer,
        issued_at_secs,
        now,
        shop.name.as_deref(),
        (from, until, listed_by),
    ) {
        let key = search_ops::search_index_key(&row.intent_id, row.area_index);
        put_json(host, SEARCH_INDEX, &key, &row).await?;
    }
    Ok(())
}

/// Deletes publications and their index rows past the SynOrg's stated
/// retention window -- but at most once per `PRUNE_MIN_INTERVAL_SECS`,
/// gated by a `node_state` marker, so it is cheap to call on every read
/// path (`info`, `publications`, `search`) including the
/// anonymous-reachable ones and a quiet exchange still ages its rows
/// out. `publish` prunes unconditionally instead: that path is
/// owner-gated and already writing.
pub(in crate::app) async fn prune_expired_publications<H: AppHost>(
    host: &H,
    retention_secs: u64,
) -> Result<(), String> {
    let now = clock::now_secs();
    ensure_coll(host, NODE_STATE, &[]).await?;
    let last_at = get_json::<H, Value>(host, NODE_STATE, PRUNE_MARKER_KEY)
        .await?
        .as_ref()
        .and_then(|v| v.get("at_secs"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    if now.saturating_sub(last_at) < PRUNE_MIN_INTERVAL_SECS {
        return Ok(());
    }
    prune_expired_publications_now(host, retention_secs, now).await?;
    put_json(host, NODE_STATE, PRUNE_MARKER_KEY, &json!({ "at_secs": now })).await
}

/// The prune itself, with no rate gate -- the publish path calls this
/// directly in the pass that already touches these collections.
async fn prune_expired_publications_now<H: AppHost>(
    host: &H,
    retention_secs: u64,
    now: u64,
) -> Result<(), String> {
    let floor = now.saturating_sub(retention_secs);
    ensure_coll(host, PUBLICATIONS, &[]).await?;
    ensure_search_index(host).await?;
    AppDataLayer::delete_many(
        host,
        PUBLICATIONS.to_string(),
        json!({ "received_at_secs": { "$lte": floor } }).to_string(),
    )
    .await
    .map_err(|e| e.to_string())?;
    AppDataLayer::delete_many(
        host,
        SEARCH_INDEX.to_string(),
        json!({ "received_at_secs": { "$lte": floor } }).to_string(),
    )
    .await
    .map_err(|e| e.to_string())?;
    ensure_coll(host, WITHDRAWALS, &[]).await?;
    AppDataLayer::delete_many(
        host,
        WITHDRAWALS.to_string(),
        json!({ "received_at_secs": { "$lte": floor } }).to_string(),
    )
    .await
    .map_err(|e| e.to_string())?;
    thumbnail_ops::prune_expired(host, floor).await?;
    super::published_to::prune_withdrawn_wants(host, now).await?;
    Ok(())
}

async fn load_publication_for_offering<H: AppHost>(
    host: &H,
    intent_id: &str,
) -> Result<Option<PublicationRow>, String> {
    let rows: Vec<PublicationRow> = paging::query_all(host, PUBLICATIONS, None).await?;
    Ok(rows.into_iter().find(|row| row.intent_id == intent_id))
}

pub(crate) async fn unpublish<H: AppHost>(
    host: &H,
    input: IntentKeyInput,
) -> Reply<UnpublishOutput> {
    let intent_id = input.intent_id;
    if let Err(e) = ensure_coll(host, PUBLICATIONS, &[]).await {
        return Err(Response::internal_error(e));
    }
    if let Err(e) = AppDataLayer::delete_many(
        host,
        PUBLICATIONS.to_string(),
        json!({ "intent_id": intent_id }).to_string(),
    )
    .await
    {
        return Err(Response::internal_error(e.to_string()));
    }
    if let Err(e) = delete_search_index_for(host, &intent_id).await {
        return Err(Response::internal_error(e));
    }
    if let Err(e) = thumbnail_ops::delete_for(host, &intent_id).await {
        return Err(Response::internal_error(e));
    }
    Ok(UnpublishOutput { intent_id, unpublished: true })
}

pub(crate) async fn publications<H: AppHost>(
    host: &H,
    _input: NoParams,
) -> Reply<PublicationsOutput> {
    if let Err(e) = ensure_coll(host, PUBLICATIONS, &[]).await {
        return Err(Response::internal_error(e));
    }
    if let Ok(Some(settings)) = synorg::load_settings(host).await {
        let _ = prune_expired_publications(host, settings.retention_secs).await;
    }
    let publications: Vec<PublicationRow> = match paging::query_all(host, PUBLICATIONS, None).await
    {
        Ok(r) => r,
        Err(e) => return Err(Response::internal_error(e)),
    };
    Ok(PublicationsOutput { publications })
}

pub(crate) async fn limits<H: AppHost>(host: &H, _input: NoParams) -> Reply<PublicationLimits> {
    load_publication_limits(host).await.map_err(Response::internal_error)
}

pub(crate) async fn set_limits<H: AppHost>(
    host: &H,
    input: PublicationLimitsInput,
) -> Reply<PublicationLimits> {
    let limits =
        PublicationLimits { window_secs: input.window_secs, max_per_window: input.max_per_window };
    if let Err(e) = limits.validate() {
        return Err(Response::invalid_params(e.to_string()));
    }
    let mut settings = match synorg::load_settings(host).await {
        Ok(Some(s)) => s,
        Ok(None) => return Err(no_exchange()),
        Err(e) => return Err(Response::internal_error(e)),
    };
    settings.publication_limits = limits;
    if let Err(e) = put_json(host, SETTINGS, SETTINGS_KEY, &settings).await {
        return Err(Response::internal_error(e));
    }
    Ok(limits)
}
