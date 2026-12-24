use std::{
    cmp::Reverse,
    collections::{BTreeSet, HashMap},
};

use serde_json::{Value, json};
use syneroym_app_host::{
    AppDataLayer, AppHost,
    types::data_layer::{DataLayerError, IndexType, RecordWriteValue},
};
use syneroym_roym_core::{
    clock,
    deal::{DealError, ExtensionRef},
    envelope::Response,
    extension,
    intent::{self, IntentError, IntentKind, IntentPayload, IntentStatus, IntentVerdict},
    method::{
        EnvelopeHistoryOutput, NoParams, Reply, VerifyInput,
        catalog::{IntentGetOutput, IntentKeyInput},
        obligation::OfferedCurrenciesOutput,
        verify_with,
    },
    paging,
    record::{Envelope, RECORD_INTENT},
    safety::{self, Admission},
    signing::{self, CertificateError},
};

use super::{
    INTENT_BROWSE, INTENT_HISTORY, INTENTS, PUBLICATIONS, browse_ops::BrowseRow, ensure_coll,
    ensure_intents, idx, image_ops, limits, profile_addresses, signed_write,
};

mod checks;
mod inbox_address;
mod input;
#[cfg(test)]
mod tests;

pub use input::{
    IntentListInput, IntentListItem, IntentListOutput, IntentWriteOutput, SetIntentInput,
};

/// The pointer row `intents/<intent_id>`.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct IntentRow {
    envelope: String,
    record_id: String,
    intent_id: String,
    kind: IntentKind,
    slug: String,
    status: IntentStatus,
    updated_at_secs: u64,
    version_count: u64,
    /// The first image's thumbnail, for `intent.list`. A row written before
    /// images existed carries none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    thumb_hash: Option<String>,
    /// Every image and thumbnail hash of the current version. The serving
    /// check reads this; a row written before images existed holds none.
    #[serde(default)]
    image_hashes: Vec<String>,
}

async fn load_intent_row<H: AppHost>(
    host: &H,
    intent_id: &str,
) -> Result<Option<IntentRow>, String> {
    ensure_intents(host).await?;
    let row = AppDataLayer::get(host, INTENTS.to_string(), intent_id.to_string())
        .await
        .map_err(|e| e.to_string())?;
    match row {
        Some(r) => serde_json::from_slice(&r.payload).map(Some).map_err(|e| e.to_string()),
        None => Ok(None),
    }
}

/// What an `intents` row says about one offering, when a reader needs to serve
/// it or decide whether a link may name it.
#[derive(Debug, serde::Deserialize)]
pub(crate) struct IntentState {
    pub(crate) intent_id: String,
    pub(crate) envelope: String,
    pub(crate) record_id: String,
    pub(crate) kind: IntentKind,
    pub(crate) status: IntentStatus,
}

/// The current state of one offering row. A plain `get` with no `ensure_*`
/// call: a missing collection and a missing row both answer `None`, and a
/// stranger's read never runs a schema write.
pub(crate) async fn intent_state<H: AppHost>(
    host: &H,
    intent_id: &str,
) -> Result<Option<IntentState>, Response> {
    match AppDataLayer::get(host, INTENTS.to_string(), intent_id.to_string()).await {
        Ok(Some(row)) => Ok(serde_json::from_slice(&row.payload).ok()),
        Ok(None) | Err(DataLayerError::CollectionNotFound) => Ok(None),
        Err(e) => Err(Response::internal_error(e.to_string())),
    }
}

/// Batch reads current offering rows for one page. Runs one query with no
/// schema write, so missing collections answer empty without writing.
pub(crate) async fn intent_states<H: AppHost>(
    host: &H,
    ids: &[String],
) -> Result<HashMap<String, IntentState>, Response> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let filter = json!({ "intent_id": { "$in": ids } }).to_string();
    match paging::query_all_typed::<H, IntentState>(host, INTENTS, Some(filter)).await {
        Ok(rows) => Ok(rows.into_iter().map(|state| (state.intent_id.clone(), state)).collect()),
        Err(DataLayerError::CollectionNotFound) => Ok(HashMap::new()),
        Err(e) => Err(Response::internal_error(e.to_string())),
    }
}

async fn check_and_prune_publication_limits<H: AppHost>(
    host: &H,
    now: u64,
) -> Result<(), Response> {
    let limits = match limits::load_publication_limits(host).await {
        Ok(l) => l,
        Err(e) => return Err(Response::internal_error(e)),
    };
    let prior_secs = match limits::publication_secs_in_window(host, &limits, now).await {
        Ok(v) => v,
        Err(e) => return Err(Response::internal_error(e)),
    };
    match safety::admit_publication(&prior_secs, &limits, now) {
        Admission::Allow => {}
        Admission::RateLimited { retry_after_secs } => {
            return Err(Response::err(
                -32602,
                format!("publication rate limit reached; retry in {retry_after_secs}s"),
            )
            .with_data(json!({
                "admission": "rate-limited",
                "retry_after_secs": retry_after_secs,
            })));
        }
        // `admit_publication` never blocks -- naming the arm rather
        // than collapsing it into a catch-all.
        Admission::Blocked => {
            return Err(Response::internal_error("admit_publication returned Blocked"));
        }
    }
    // Pruned in the same pass that already reads this collection --
    // the ledger otherwise grows without bound (deferred-backlog's
    // "publications never pruned" row).
    let floor = now.saturating_sub(limits.window_secs);
    if let Err(e) = AppDataLayer::delete_many(
        host,
        PUBLICATIONS.to_string(),
        json!({ "at_secs": { "$lte": floor } }).to_string(),
    )
    .await
    {
        return Err(Response::internal_error(e.to_string()));
    }
    Ok(())
}

async fn persist_offering_records<H: AppHost>(
    host: &H,
    payload: &IntentPayload,
    signed: &signed_write::Signed,
    next_count: u64,
    count_publication: bool,
    now: u64,
) -> Result<(), Response> {
    let record_id = &signed.record_id;
    let envelope_json = &signed.envelope_json;
    if let Err(e) = ensure_intents(host).await {
        return Err(Response::internal_error(e));
    }
    if let Err(e) = ensure_coll(host, INTENT_HISTORY, &[]).await {
        return Err(Response::internal_error(e));
    }
    if let Err(e) = ensure_coll(host, INTENT_BROWSE, &[]).await {
        return Err(Response::internal_error(e));
    }

    let row = IntentRow {
        envelope: envelope_json.clone(),
        record_id: record_id.to_string(),
        intent_id: payload.intent_id.clone(),
        kind: payload.kind,
        slug: payload.slug.clone(),
        status: payload.status,
        updated_at_secs: now,
        version_count: next_count,
        thumb_hash: payload.images.first().map(|image| image.thumb_hash.clone()),
        image_hashes: image_ops::owners::hashes(payload),
    };
    let row_bytes = match serde_json::to_vec(&row) {
        Ok(b) => b,
        Err(e) => return Err(Response::internal_error(e.to_string())),
    };
    let browse_row = BrowseRow::from_payload(payload, record_id, signed.issued_at_secs);
    let browse_bytes = match browse_row.to_bytes() {
        Ok(b) => b,
        Err(e) => return Err(Response::internal_error(e)),
    };

    // The browse row goes first, so a browse never judges a version whose
    // browse row is missing. The two writes are not atomic: after a crash
    // between them either order hides the offering from browse until its next
    // successful save, because the scan's record id and the stored row's
    // differ.
    if let Err(e) = AppDataLayer::put(
        host,
        INTENT_BROWSE.to_string(),
        RecordWriteValue { id: payload.intent_id.clone(), payload: browse_bytes },
    )
    .await
    {
        return Err(Response::internal_error(e.to_string()));
    }

    // The pointer next: a crash between the two writes leaves the pointer on
    // the new version with no history row, so `intent.history` then lists every
    // version except the current one.
    if let Err(e) = AppDataLayer::put(
        host,
        INTENTS.to_string(),
        RecordWriteValue { id: payload.intent_id.clone(), payload: row_bytes },
    )
    .await
    {
        return Err(Response::internal_error(e.to_string()));
    }
    if let Err(e) = AppDataLayer::put(
        host,
        INTENT_HISTORY.to_string(),
        RecordWriteValue { id: record_id.to_string(), payload: envelope_json.clone().into_bytes() },
    )
    .await
    {
        return Err(Response::internal_error(e.to_string()));
    }

    if count_publication {
        if let Err(e) = ensure_coll(host, PUBLICATIONS, &[idx("at_secs", IndexType::Numeric)]).await
        {
            return Err(Response::internal_error(e));
        }
        // Keyed by `record_id` (unique per signed version), not by a
        // counter: two concurrent `intent.set` calls both read the same
        // `version_count`, so a `{intent_id}:{next_count}` key would let
        // the second write overwrite the first's publication row and one
        // unit of the flood budget would cover two published versions.
        let pub_id = format!("{}:{}", payload.intent_id, record_id);
        let pub_row = json!({ "intent_id": payload.intent_id, "at_secs": now });
        if let Err(e) = AppDataLayer::put(
            host,
            PUBLICATIONS.to_string(),
            RecordWriteValue {
                id: pub_id,
                payload: serde_json::to_vec(&pub_row).unwrap_or_default(),
            },
        )
        .await
        {
            return Err(Response::internal_error(e.to_string()));
        }
    }

    Ok(())
}

/// The shared body of `intent.set` and `intent.withdraw`. `withdraw`
/// forces `status = withdrawn` and skips the publication limiter
/// entirely: the limiter counts versions that put an offer *out*, and a
/// offering owner is never rate-limited out of taking an offer down.
async fn write_version<H: AppHost>(
    host: &H,
    payload: IntentPayload,
    count_publication: bool,
    now: u64,
) -> Reply<IntentWriteOutput> {
    let (principal, owner) = match signed_write::resolve_principal_and_owner(host, now).await {
        Ok(v) => v,
        Err(resp) => return Err(resp),
    };

    checks::before_signing(&payload, now)?;

    let prior = match load_intent_row(host, &payload.intent_id).await {
        Ok(r) => r,
        Err(e) => return Err(Response::internal_error(e)),
    };
    let supersedes = prior.as_ref().map(|r| r.record_id.clone());
    let next_count = prior.as_ref().map(|r| r.version_count).unwrap_or(0) + 1;

    if count_publication {
        check_and_prune_publication_limits(host, now).await?;
    }

    // Entries are added before the version is stored and removed after it,
    // so a failure in the middle can hide an image or keep a blob, never
    // publish one or delete one that a record still names.
    let prior_hashes = prior
        .as_ref()
        .and_then(payload_of_row)
        .map(|p| image_ops::owners::hashes(&p))
        .unwrap_or_default();
    let next_hashes = image_ops::owners::hashes(&payload);
    let shown = payload.kind == IntentKind::Offer && payload.status == IntentStatus::Active;
    if let Err(e) =
        image_ops::owners::add_owners(host, &payload.intent_id, &next_hashes, shown).await
    {
        return Err(Response::internal_error(e));
    }

    let payload_json =
        serde_json::to_string(&payload).map_err(|e| Response::internal_error(e.to_string()))?;
    let signed = signed_write::sign_draft(
        host,
        signed_write::NewRecord {
            record_type: RECORD_INTENT,
            version: intent::INTENT_VERSION,
            subject: payload.intent_id.clone(),
            payload_json,
            supersedes,
        },
        principal,
        &owner,
    )
    .await?;
    checks::after_signing(&payload, signed.issued_at_secs)?;

    persist_offering_records(host, &payload, &signed, next_count, count_publication, now).await?;

    let removed: Vec<String> =
        prior_hashes.into_iter().filter(|hash| !next_hashes.contains(hash)).collect();
    if let Err(e) = image_ops::owners::remove_owners(host, &payload.intent_id, &removed).await {
        return Err(Response::internal_error(format!(
            "the offering was saved and its old images were not removed: {e}"
        )));
    }

    Ok(IntentWriteOutput {
        intent_id: payload.intent_id,
        record_id: signed.record_id,
        version_count: next_count,
    })
}

/// The signed payload a stored row points at.
fn payload_of_row(row: &IntentRow) -> Option<IntentPayload> {
    serde_json::from_str::<Envelope>(&row.envelope)
        .ok()
        .and_then(|envelope| serde_json::from_value(envelope.payload).ok())
}

struct BuiltPayload {
    payload: IntentPayload,
    notify: bool,
}

async fn build_payload<H: AppHost>(
    host: &H,
    p: SetIntentInput,
    owner: &str,
    forced_status: Option<IntentStatus>,
) -> Result<BuiltPayload, Response> {
    let slug = match p.slug {
        Some(s) => s,
        None => match intent::slug_from_title(&p.title) {
            Some(s) => s,
            None => {
                return Err(Response::invalid_params(
                    "slug is required: the title has no usable characters",
                ));
            }
        },
    };
    let intent_id = match intent::derive_intent_id(owner, p.kind, &slug) {
        Ok(id) => id,
        Err(e) => return Err(Response::internal_error(e.to_string())),
    };
    // The profile is one sibling call, so it runs only when the input lacks a
    // value that the profile can supply. A `set` that names both addresses
    // then needs no working `profile`.
    let needs_profile = p.conversation_address.is_none()
        || (p.kind == IntentKind::Offer
            && p.shop_address.as_deref().is_none_or(|value| value.trim().is_empty()));
    let profile = if needs_profile {
        match profile_addresses::addresses_from_profile(host).await {
            Ok(p) => p,
            Err(e) => return Err(Response::internal_error(e)),
        }
    } else {
        None
    };
    let (profile_conversation, profile_shop) = match profile {
        Some(addresses) => (Some(addresses.conversation), addresses.shop),
        None => (None, None),
    };
    let address = match p.conversation_address.or(profile_conversation) {
        Some(a) => a,
        None => {
            return Err(Response::invalid_params(
                "conversation_address is required and no profile record carries one",
            ));
        }
    };
    let shop_address = shop_address_for(p.kind, p.shop_address, profile_shop)?;
    // A `set` that names no status keeps the prior version's status rather
    // than defaulting to `Active` -- editing the title of a withdrawn
    // offering must not silently republish it. `Active` is the default only
    // for a brand-new offering.
    let prior_row = match load_intent_row(host, &intent_id).await {
        Ok(row) => row,
        Err(e) => return Err(Response::internal_error(e)),
    };
    let prior_payload = prior_row.as_ref().and_then(payload_of_row);
    let prior_status = prior_row.as_ref().map(|r| r.status);
    let notify = inbox_address::effective_notify(p.kind, p.notify, prior_payload.as_ref());
    let payload = IntentPayload {
        intent_id,
        kind: p.kind,
        slug,
        title: p.title,
        summary: p.summary,
        lang: p.lang,
        translations: p.translations,
        categories: p.categories,
        conversation_address: address,
        inbox_address: None,
        shop_address,
        status: forced_status.or(p.status).or(prior_status).unwrap_or(IntentStatus::Active),
        extension: p.extension,
        booking: p.booking,
        price: p.price,
        accepts: p.accepts,
        product: p.product,
        service: p.service,
        location: p.location,
        relationship: p.relationship,
        service_record: p.service_record,
        acceptance: p.acceptance.unwrap_or_default(),
        not_limited: p.not_limited.unwrap_or(false),
        instant_cap: p.instant_cap.unwrap_or(intent::DEFAULT_INSTANT_CAP),
        deal_terms: p.deal_terms,
        images: p.images,
        attributes: p.attributes,
        variants: p.variants,
        links: p.links,
        want: p.want,
    };
    Ok(BuiltPayload { payload, notify })
}

/// An offering copies the shop address from its input or its owner's
/// profile. A want never holds one.
fn shop_address_for(
    kind: IntentKind,
    input: Option<String>,
    profile: Option<String>,
) -> Result<Option<String>, Response> {
    if kind == IntentKind::Want {
        // A want holds none. A value the caller sent is kept so the kind
        // table refuses it by name, as it does for every other field.
        return Ok(input);
    }
    match input.filter(|value| !value.trim().is_empty()).or(profile) {
        Some(address) => Ok(Some(address)),
        None => Err(Response::invalid_params(
            "add your shop address to your profile (roymctl roym address prints it)",
        )
        .with_data(json!({ "code": "shop-address-required" }))),
    }
}

pub(crate) async fn set<H: AppHost>(host: &H, input: SetIntentInput) -> Reply<IntentWriteOutput> {
    refuse_as_listed_on_a_want(&input)?;
    let now = clock::now_secs();
    let owner = match signing::owner_did(host).await {
        Ok(o) => o,
        Err(CertificateError::NoOwner) => {
            return Err(Response::invalid_params("this installation has no recorded owner"));
        }
        Err(e) => return Err(Response::internal_error(e.to_string())),
    };
    let built = build_payload(host, input, &owner, None).await?;
    let mut payload = built.payload;
    require_known_extension(payload.extension.as_ref())?;
    // The record's own refusals run first, so a want that names an image is
    // refused by name and a bad count or price keeps its code. The sibling
    // inbox call runs only after every refusal has passed.
    checks::before_signing(&payload, now)?;
    checks::check_attribute_types(&payload)?;
    checks::check_links(host, &payload, &owner).await?;
    image_ops::check_stored(host, &payload.images).await?;
    if built.notify {
        payload.inbox_address = Some(inbox_address::fetch(host).await?);
    } else {
        payload.inbox_address = None;
    }
    let count_publication = payload.kind == IntentKind::Offer;
    write_version(host, payload, count_publication, now).await
}

/// A want never holds the as-listed inputs, and a `Some` must be refused before
/// the defaults are filled, because then a default and an absent value look the
/// same.
fn refuse_as_listed_on_a_want(input: &SetIntentInput) -> Result<(), Response> {
    if input.kind != IntentKind::Want {
        return Ok(());
    }
    let fields = [
        ("acceptance", input.acceptance.is_some()),
        ("not_limited", input.not_limited.is_some()),
        ("instant_cap", input.instant_cap.is_some()),
    ];
    match fields.into_iter().find(|(_, present)| *present) {
        Some((field, _)) => Err(checks::refusal(IntentError::FieldNotForKind(field))),
        None => Ok(()),
    }
}

/// An offering may name only an extension this node's registry knows, so the
/// owner never publishes an offering that its own node cannot book.
fn require_known_extension(ext: Option<&ExtensionRef>) -> Result<(), Response> {
    match ext {
        Some(ext) if !extension::is_known_workflow(ext) => {
            let error = DealError::ExtensionUnknown(ext.id.clone());
            Err(Response::invalid_params(error.to_string())
                .with_data(serde_json::json!({ "code": error.code() })))
        }
        _ => Ok(()),
    }
}

pub(crate) async fn withdraw<H: AppHost>(
    host: &H,
    input: IntentKeyInput,
) -> Reply<IntentWriteOutput> {
    let now = clock::now_secs();
    let prior = match load_intent_row(host, &input.intent_id).await {
        Ok(Some(r)) => r,
        Ok(None) => return Err(Response::invalid_params("no such offering")),
        Err(e) => return Err(Response::internal_error(e)),
    };
    let mut payload: IntentPayload = match serde_json::from_str::<Envelope>(&prior.envelope)
        .ok()
        .and_then(|e| serde_json::from_value(e.payload).ok())
    {
        Some(p) => p,
        None => return Err(Response::internal_error("stored intent envelope is unreadable")),
    };
    payload.status = IntentStatus::Withdrawn;
    write_version(host, payload, false, now).await
}

pub(crate) async fn get<H: AppHost>(
    host: &H,
    input: IntentKeyInput,
) -> Reply<Option<IntentGetOutput>> {
    match load_intent_row(host, &input.intent_id).await {
        Ok(Some(r)) => Ok(Some(IntentGetOutput {
            envelope: r.envelope,
            record_id: r.record_id,
            intent_id: r.intent_id,
            kind: r.kind,
            status: r.status,
            updated_at_secs: r.updated_at_secs,
        })),
        Ok(None) => Ok(None),
        Err(e) => Err(Response::internal_error(e)),
    }
}

pub(crate) async fn list<H: AppHost>(host: &H, input: IntentListInput) -> Reply<IntentListOutput> {
    if let Err(e) = ensure_intents(host).await {
        return Err(Response::internal_error(e));
    }
    let offset = usize::try_from(input.offset.unwrap_or(0)).unwrap_or(usize::MAX);
    let limit = usize::try_from(input.limit.unwrap_or(100)).unwrap_or(usize::MAX);
    // The host sieves by kind and by status when the caller asked for one,
    // rather than every row crossing the boundary to be dropped here. A caller
    // that names no kind sees offerings only.
    let kind = input.kind.unwrap_or(IntentKind::Offer);
    let mut filter = serde_json::Map::new();
    filter.insert("kind".to_string(), json!(kind));
    if let Some(status) = input.status {
        filter.insert("status".to_string(), json!(status));
    }
    let filter = Some(Value::Object(filter).to_string());

    let mut rows: Vec<IntentRow> = match paging::query_all(host, INTENTS, filter).await {
        Ok(r) => r,
        Err(e) => return Err(Response::internal_error(e)),
    };
    rows.sort_by_key(|r| Reverse(r.updated_at_secs));
    let intents: Vec<IntentListItem> = rows
        .into_iter()
        .skip(offset)
        .take(limit)
        .map(|r| {
            // The title lives inside the signed envelope; an offering row that
            // could not be parsed still lists, with an empty title.
            let title = serde_json::from_str::<Envelope>(&r.envelope)
                .ok()
                .and_then(|e| e.payload.get("title").and_then(Value::as_str).map(str::to_string))
                .unwrap_or_default();
            IntentListItem {
                intent_id: r.intent_id,
                kind: r.kind,
                slug: r.slug,
                title,
                status: r.status,
                record_id: r.record_id,
                updated_at_secs: r.updated_at_secs,
                version_count: r.version_count,
                thumb_hash: r.thumb_hash,
            }
        })
        .collect();
    Ok(IntentListOutput { intents })
}

/// The currencies of this node's active offerings, and how many such
/// offerings exist. One call lets `obligation.can-issue` decide both refusal
/// codes without a second round trip.
pub(crate) async fn offered_currencies<H: AppHost>(
    host: &H,
    _: NoParams,
) -> Reply<OfferedCurrenciesOutput> {
    if let Err(e) = ensure_intents(host).await {
        return Err(Response::internal_error(e));
    }
    let filter = Some(json!({ "kind": "offer", "status": "active" }).to_string());
    let rows: Vec<IntentRow> = match paging::query_all(host, INTENTS, filter).await {
        Ok(rows) => rows,
        Err(e) => return Err(Response::internal_error(e)),
    };
    let mut currencies = BTreeSet::new();
    for row in &rows {
        let Ok(envelope) = serde_json::from_str::<Envelope>(&row.envelope) else { continue };
        // An offering with no price, or one priced only by quote, offers no
        // currency.
        let Some(currency) =
            envelope.payload.get("price").and_then(|p| p.get("currency")).and_then(Value::as_str)
        else {
            continue;
        };
        currencies.insert(currency.to_string());
    }
    Ok(OfferedCurrenciesOutput {
        currencies: currencies.into_iter().collect(),
        active_offers: u32::try_from(rows.len()).unwrap_or(u32::MAX),
    })
}

pub(crate) async fn history<H: AppHost>(
    host: &H,
    input: IntentKeyInput,
) -> Reply<EnvelopeHistoryOutput> {
    if let Err(e) = ensure_coll(host, INTENT_HISTORY, &[]).await {
        return Err(Response::internal_error(e));
    }
    // The history rows are keyed by record_id, so this gathers every
    // envelope whose payload names this intent_id, oldest first. The
    // `supersedes` chain in each payload is the exact order if a searcher
    // needs to separate two versions minted in the same second.
    let history =
        match paging::envelope_history(host, INTENT_HISTORY, "intent_id", &input.intent_id).await {
            Ok(h) => h,
            Err(e) => return Err(Response::internal_error(e)),
        };
    Ok(EnvelopeHistoryOutput { history })
}

pub(crate) async fn verify<H: AppHost>(_host: &H, input: VerifyInput) -> Reply<IntentVerdict> {
    verify_with(input, intent::verify_envelope)
}
