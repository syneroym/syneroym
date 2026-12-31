//! Client half: exchange sources and publication to source.

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use syneroym_app_host::{AppDataLayer, AppHost, types::proxy::ProxyError};
use syneroym_roym_core::{
    browse::SourceError,
    clock,
    envelope::Response,
    exchange::{DEFAULT_SOURCE_TIMEOUT_MS, MAX_SOURCES},
    intent::IntentPayload,
    method::{
        self, NoParams, Reply, SiblingError, call_sibling,
        catalog::{IntentGetOutput, IntentKeyInput},
        exchange::{ExchangeInfoOutput, PublishOutput, friends},
        shop::{ImageReadInput, ImageReadOutput},
        storefront::StorefrontGetOutput,
    },
    paging,
    record::Envelope,
    services,
};

use super::{
    SOURCES,
    drive::allow_list,
    ensure_coll,
    published_to::{self, PublishedToEntry},
    put_json, remote_call, warning_log,
};
use crate::app;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct SourceRow {
    pub(crate) did: String,
    pub(crate) label: String,
    pub(crate) added_at_secs: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) last_ok_secs: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) last_error: Option<SourceError>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AddSourceInput {
    pub did: String,
    pub label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct AddSourceOutput {
    pub source: SourceRow,
    pub probe: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct SourcesOutput {
    pub sources: Vec<SourceRow>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PublishToSourceInput {
    pub source: String,
    pub intent_id: String,
}

/// One `invoke` reply from a remote exchange: its result read as `O`,
/// or its error returned unchanged.
pub(in crate::app) fn remote_reply<O: DeserializeOwned>(raw: &str) -> Reply<O> {
    match method::read_reply::<O>(raw) {
        Ok(v) => Ok(v),
        Err(SiblingError::Refused(e)) => Err(Response { result: None, error: Some(e) }),
        Err(SiblingError::BadReply(text)) => {
            Err(Response::internal_error(format!("unreadable answer from the exchange: {text}")))
        }
        Err(SiblingError::Transport(text)) => Err(Response::internal_error(text)),
    }
}

/// One `exchange.info` call at a chosen address, over the wire, with no
/// side effect. What `add_source`'s own probe does; also its own verb, for
/// a caller (`roymctl roym exchange info`) that wants to read a
/// exchange's public statement without adding it as a source.
async fn probe_info<H: AppHost>(host: &H, did: &str) -> Result<String, ProxyError> {
    let probe_params = json!({ "method": "exchange.info", "params": {} }).to_string();
    remote_call::call_remote(
        host,
        did,
        services::EXCHANGE,
        &probe_params,
        true,
        DEFAULT_SOURCE_TIMEOUT_MS,
    )
    .await
}

#[derive(Default)]
struct ProbeRead {
    last_ok_secs: Option<u64>,
    last_error: Option<SourceError>,
    note: Option<String>,
    name: Option<String>,
}

fn read_probe(raw: &str, now: u64) -> ProbeRead {
    let v: Value = match serde_json::from_str(raw) {
        Ok(v) => v,
        Err(e) => {
            return ProbeRead {
                last_error: Some(SourceError::Unreadable { reason: e.to_string() }),
                ..Default::default()
            };
        }
    };
    if let Err(e) = serde_json::from_value::<Response>(v.clone()) {
        return ProbeRead {
            last_error: Some(SourceError::Unreadable { reason: e.to_string() }),
            ..Default::default()
        };
    }
    let res = v.get("result");
    if res.is_some_and(Value::is_null) {
        ProbeRead {
            last_ok_secs: Some(now),
            note: Some("this address answered, but runs no exchange".to_string()),
            ..Default::default()
        }
    } else {
        let name = res.and_then(|r| r.get("name")).and_then(Value::as_str).map(str::to_string);
        ProbeRead { last_ok_secs: Some(now), last_error: None, note: None, name }
    }
}

/// The friend list comes from another node, so it is cut to what this node
/// will show.
fn clean_info(info: Option<ExchangeInfoOutput>) -> Option<ExchangeInfoOutput> {
    info.map(|mut info| {
        info.friends = friends::clean_friends(info.friends);
        info
    })
}

pub(crate) async fn probe_info_verb<H: AppHost>(
    host: &H,
    input: app::DidInput,
) -> Reply<Option<ExchangeInfoOutput>> {
    if input.did.is_empty() {
        return Err(Response::invalid_params("did is required"));
    }
    match probe_info(host, &input.did).await {
        Ok(raw) => remote_reply::<Option<ExchangeInfoOutput>>(&raw).map(clean_info),
        Err(e) => Err(Response::internal_error(format!("{e:?}"))),
    }
}

pub(crate) async fn add_source<H: AppHost>(
    host: &H,
    input: AddSourceInput,
) -> Reply<AddSourceOutput> {
    if input.did.is_empty() {
        return Err(Response::invalid_params("did is required"));
    }
    let did = input.did;
    if let Err(e) = ensure_coll(host, SOURCES, &[]).await {
        return Err(Response::internal_error(e));
    }
    let existing: Vec<(String, Value)> = match paging::query_all_with_ids(host, SOURCES, None).await
    {
        Ok(v) => v,
        Err(e) => return Err(Response::internal_error(e)),
    };
    let already_present = existing.iter().any(|(id, _)| id == &did);
    if !already_present && existing.len() >= MAX_SOURCES {
        return Err(Response::invalid_params(format!(
            "at most {MAX_SOURCES} sources may be added"
        )));
    }

    // Probe once: `exchange.info` over the wire. A transport failure is
    // stored as `last_error`; a successful probe that answers `null` is
    // reported to the caller rather than silently accepted, so a person
    // does not sit waiting for results from an address that will never
    // have any.
    let reply = probe_info(host, &did).await;
    let now = clock::now_secs();
    let probe = match reply {
        Ok(raw) => read_probe(&raw, now),
        Err(_) => ProbeRead { last_error: Some(SourceError::TimedOut), ..Default::default() },
    };

    let mut label = input.label.unwrap_or_default();
    if label.is_empty()
        && let Some(name) = probe.name
    {
        label = name;
    }
    let probe_note = probe.note;

    let row = SourceRow {
        did: did.clone(),
        label,
        added_at_secs: now,
        last_ok_secs: probe.last_ok_secs,
        last_error: probe.last_error,
    };
    if let Err(e) = put_json(host, SOURCES, &did, &row).await {
        return Err(Response::internal_error(e));
    }
    if let Err(e) = allow_list::push(host, None, now).await {
        warning_log::record(host, format!("allow-list: {e}")).await;
    }
    Ok(AddSourceOutput { source: row, probe: probe_note })
}

pub(crate) async fn remove_source<H: AppHost>(
    host: &H,
    input: app::DidInput,
) -> Reply<app::RemovedOutput> {
    let did = input.did;
    if let Err(e) = ensure_coll(host, SOURCES, &[]).await {
        return Err(Response::internal_error(e));
    }
    let existed = AppDataLayer::get(host, SOURCES.to_string(), did.clone())
        .await
        .map(|o| o.is_some())
        .unwrap_or(false);
    if existed && let Err(e) = AppDataLayer::delete(host, SOURCES.to_string(), did).await {
        return Err(Response::internal_error(e.to_string()));
    }
    if let Err(e) = allow_list::push(host, None, clock::now_secs()).await {
        warning_log::record(host, format!("allow-list: {e}")).await;
    }
    Ok(app::RemovedOutput { removed: existed })
}

pub(crate) async fn sources<H: AppHost>(host: &H, _input: NoParams) -> Reply<SourcesOutput> {
    if let Err(e) = ensure_coll(host, SOURCES, &[]).await {
        return Err(Response::internal_error(e));
    }
    let sources: Vec<SourceRow> = match paging::query_all(host, SOURCES, None).await {
        Ok(r) => r,
        Err(e) => return Err(Response::internal_error(e)),
    };
    Ok(SourcesOutput { sources })
}

/// Push one of this installation's own offerings to an exchange. The
/// `source` is not required to be a registered search source: publishing
/// to an exchange and searching one are two separate lists on purpose --
/// an offering owner may publish to a guild exchange they never search, and
/// search directories they never publish to. The target is dialled
/// directly; the far end's `exchange.publish` verifies the envelope and
/// enforces its own rate limit, so an unknown target costs this node
/// nothing beyond one outbound call. The caller is already this node's
/// own owner (the verb is local-only), and the envelope comes from the
/// local catalog, so there is no third party to protect here.
pub(crate) async fn publish_to_source<H: AppHost>(
    host: &H,
    input: PublishToSourceInput,
) -> Reply<PublishOutput> {
    let source = input.source;
    let intent_id = input.intent_id;

    let got = call_sibling::<_, IntentKeyInput, Option<IntentGetOutput>>(
        host,
        services::CATALOG,
        "intent.get",
        &IntentKeyInput { intent_id: intent_id.clone() },
    )
    .await;
    let offering = match got {
        Ok(Some(l)) => l,
        Ok(None) | Err(SiblingError::Refused(_)) => {
            return Err(Response::invalid_params("no such offering on this installation"));
        }
        Err(SiblingError::Transport(e) | SiblingError::BadReply(e)) => {
            return Err(Response::internal_error(e));
        }
    };
    let envelope = offering.envelope;
    published_to::check_cap(host, &intent_id, &source).await?;
    let parsed: Option<IntentPayload> = Envelope::from_json(&envelope)
        .ok()
        .and_then(|env| serde_json::from_value(env.payload).ok());
    let kind = parsed.as_ref().map_or(offering.kind, |payload| payload.kind);
    let closes_at_secs = parsed.as_ref().and_then(|payload| payload.closes_at_secs());

    // The shop name travels with each publish. A refusal (a catalog older
    // than this build) or no storefront sends none, so the publish still
    // succeeds and the exchange keeps the name it held.
    let storefront = match call_sibling::<_, NoParams, Option<StorefrontGetOutput>>(
        host,
        services::CATALOG,
        "storefront.get",
        &NoParams::default(),
    )
    .await
    {
        Ok(Some(storefront)) => Some(storefront.envelope),
        Ok(None) | Err(SiblingError::Refused(_)) => None,
        Err(SiblingError::Transport(e) | SiblingError::BadReply(e)) => {
            return Err(Response::internal_error(e));
        }
    };
    let mut params = json!({ "envelope": envelope });
    if let Some(storefront) = storefront {
        params["storefront"] = json!(storefront);
    }
    if let Some(thumbnail) = read_first_thumbnail(host, &envelope).await {
        params["thumbnail"] = json!(thumbnail);
    }
    if let Err(e) = allow_list::push(host, Some(&source), clock::now_secs()).await {
        warning_log::record(host, format!("allow-list: {e}")).await;
    }
    let publish_req = json!({ "method": "exchange.publish", "params": params }).to_string();
    let raw = match remote_call::call_remote(
        host,
        &source,
        services::EXCHANGE,
        &publish_req,
        false,
        DEFAULT_SOURCE_TIMEOUT_MS,
    )
    .await
    {
        Ok(r) => r,
        Err(e) => {
            return Err(Response::internal_error(format!("exchange.publish at '{source}': {e:?}")));
        }
    };
    let reply = remote_reply::<PublishOutput>(&raw)?;
    let now = clock::now_secs();
    published_to::record_publish(
        host,
        PublishedToEntry {
            intent_id: &intent_id,
            address: &source,
            kind,
            closes_at_secs,
            record_id: &offering.record_id,
            status: offering.status,
            now,
        },
    )
    .await
    .map_err(Response::internal_error)?;
    if let Err(e) = allow_list::push(host, None, clock::now_secs()).await {
        warning_log::record(host, format!("allow-list: {e}")).await;
    }
    Ok(reply)
}

/// Reads the first image's thumbnail from `catalog` if present. A refused or
/// failed read sends none, so the publish still runs.
async fn read_first_thumbnail<H: AppHost>(host: &H, envelope: &str) -> Option<String> {
    let env = Envelope::from_json(envelope).ok()?;
    let payload: IntentPayload = serde_json::from_value(env.payload).ok()?;
    let thumb_hash = payload.images.first()?.thumb_hash.clone();
    let part = call_sibling::<_, ImageReadInput, ImageReadOutput>(
        host,
        services::CATALOG,
        "intent.image-get",
        &ImageReadInput { hash: thumb_hash, offset: 0 },
    )
    .await
    .ok()?;
    part.done.then_some(part.data)
}
