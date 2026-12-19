//! `roymctl roym browse`: one query against a shop or exchange, printed with
//! the verified payload rather than the source's claims.

use std::{
    io::{self, Write},
    path::Path,
};

use anyhow::{Context, Result, bail};
use clap::{Args, ValueEnum};
use serde_json::{Map, Value, json};
use syneroym_roym_core::{
    browse::{BrowseQuery, BrowseResult, ResultCheck, check_result},
    intent::{IntentPayload, attributes::AttributeScalar},
    money,
    taxonomy::{self, AttributeType},
};

use super::{find, parse_near, transaction::parse_minor_units};
use crate::{DEFAULT_GATEWAY_URL, commands::session};

#[derive(Args, Debug, Clone)]
pub struct BrowseArgs {
    /// The routing id of a shop's catalog service.
    #[arg(long, conflicts_with = "exchange")]
    pub shop: Option<String>,
    /// The routing id of an exchange service.
    #[arg(long, conflicts_with = "shop")]
    pub exchange: Option<String>,
    #[arg(long = "category")]
    pub category: Option<String>,
    #[arg(long = "attr", value_name = "CODE=VALUE")]
    pub attr: Vec<String>,
    #[arg(long = "attr-in", value_name = "CODE=V1,V2")]
    pub attr_in: Vec<String>,
    #[arg(long = "attr-range", value_name = "CODE=MIN..MAX")]
    pub attr_range: Vec<String>,
    #[arg(long)]
    pub currency: Option<String>,
    #[arg(long = "min")]
    pub min: Option<String>,
    #[arg(long = "max")]
    pub max: Option<String>,
    #[arg(long, value_name = "lat,lon,radius_m")]
    pub near: Option<String>,
    #[arg(long)]
    pub text: Option<String>,
    #[arg(long, value_enum, default_value = "newest")]
    pub sort: BrowseSortArg,
    #[arg(long)]
    pub size: Option<u32>,
    #[arg(long)]
    pub cursor: Option<String>,
    #[arg(long)]
    pub thumbnails: bool,
    #[arg(long)]
    pub json: bool,
    #[arg(long, default_value = DEFAULT_GATEWAY_URL)]
    pub gateway_url: String,
    #[arg(long)]
    pub host: Option<String>,
}

#[derive(ValueEnum, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BrowseSortArg {
    Relevance,
    #[default]
    Newest,
    PriceAsc,
    PriceDesc,
}

impl BrowseSortArg {
    fn as_str(self) -> &'static str {
        match self {
            Self::Relevance => "relevance",
            Self::Newest => "newest",
            Self::PriceAsc => "price-asc",
            Self::PriceDesc => "price-desc",
        }
    }
}

/// Builds the wire query. The attribute type comes from the base taxonomy,
/// so a number or yes-no value is sent as its JSON type, not as text.
pub(crate) fn build_query(args: &BrowseArgs) -> Result<Value> {
    let taxonomy = taxonomy::base();
    let mut query = Map::new();
    if let Some(category) = &args.category {
        query.insert("category".to_string(), json!(category));
    }
    let mut attributes = Vec::new();
    for raw in &args.attr {
        attributes.push(parse_attribute(raw, taxonomy)?);
    }
    for raw in &args.attr_in {
        attributes.push(parse_attribute_in(raw, taxonomy)?);
    }
    for raw in &args.attr_range {
        attributes.push(parse_attribute_range(raw)?);
    }
    if !attributes.is_empty() {
        query.insert("attributes".to_string(), Value::Array(attributes));
    }
    if let Some(currency) = &args.currency {
        let exponent = money::currency_minor_exponent(currency)
            .with_context(|| format!("'{currency}' is not a known currency"))?;
        let mut price = Map::new();
        price.insert("currency".to_string(), json!(currency));
        if let Some(min) = &args.min {
            price.insert(
                "min_minor".to_string(),
                json!(parse_minor_units(min, currency, exponent)?),
            );
        }
        if let Some(max) = &args.max {
            price.insert(
                "max_minor".to_string(),
                json!(parse_minor_units(max, currency, exponent)?),
            );
        }
        query.insert("price".to_string(), Value::Object(price));
    } else if args.min.is_some() || args.max.is_some() {
        bail!("--min and --max need --currency");
    }
    if let Some(near) = &args.near {
        query.insert("area".to_string(), parse_near(near)?);
    }
    if let Some(text) = &args.text {
        query.insert("text".to_string(), json!(text));
    }
    query.insert("sort".to_string(), json!(args.sort.as_str()));
    let mut page = Map::new();
    if let Some(size) = args.size {
        page.insert("size".to_string(), json!(size));
    }
    if let Some(cursor) = &args.cursor {
        page.insert("cursor".to_string(), json!(cursor));
    }
    if !page.is_empty() {
        query.insert("page".to_string(), Value::Object(page));
    }
    if args.thumbnails {
        query.insert("thumbnails".to_string(), json!(true));
    }
    Ok(Value::Object(query))
}

fn split_pair<'a>(raw: &'a str, what: &str) -> Result<(&'a str, &'a str)> {
    raw.split_once('=').with_context(|| format!("{what} expects CODE=VALUE: '{raw}'"))
}

fn parse_attribute(raw: &str, taxonomy: Option<&taxonomy::Taxonomy>) -> Result<Value> {
    let (code, value) = split_pair(raw, "--attr")?;
    Ok(json!({
        "op": "eq",
        "code": code.trim(),
        "value": typed_value(code.trim(), value.trim(), taxonomy)?,
    }))
}

fn parse_attribute_in(raw: &str, taxonomy: Option<&taxonomy::Taxonomy>) -> Result<Value> {
    let (code, values) = split_pair(raw, "--attr-in")?;
    let values = values
        .split(',')
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| typed_value(code.trim(), value, taxonomy))
        .collect::<Result<Vec<_>>>()?;
    Ok(json!({ "op": "in", "code": code.trim(), "values": values }))
}

fn parse_attribute_range(raw: &str) -> Result<Value> {
    let (code, range) = split_pair(raw, "--attr-range")?;
    let (min, max) = range
        .split_once("..")
        .with_context(|| format!("--attr-range expects CODE=MIN..MAX: '{raw}'"))?;
    let min = parse_optional_i64(min)?;
    let max = parse_optional_i64(max)?;
    Ok(json!({ "op": "range", "code": code.trim(), "min": min, "max": max }))
}

fn parse_optional_i64(text: &str) -> Result<Option<i64>> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    text.parse().with_context(|| format!("'{text}' is not a whole number")).map(Some)
}

fn typed_value(
    code: &str,
    value: &str,
    taxonomy: Option<&taxonomy::Taxonomy>,
) -> Result<AttributeScalar> {
    match taxonomy.and_then(|taxonomy| taxonomy.attribute(code)).map(|attribute| &attribute.value) {
        Some(AttributeType::Number { .. }) => value
            .parse()
            .with_context(|| format!("attribute '{code}' takes a whole number, not '{value}'"))
            .map(AttributeScalar::Number),
        Some(AttributeType::YesNo) => match value {
            "true" => Ok(AttributeScalar::YesNo(true)),
            "false" => Ok(AttributeScalar::YesNo(false)),
            _ => bail!("attribute '{code}' takes true or false, not '{value}'"),
        },
        Some(AttributeType::Choice { .. } | AttributeType::Text) | None => {
            Ok(AttributeScalar::Text(value.to_string()))
        }
    }
}

pub(super) async fn browse(
    args: BrowseArgs,
    dir: &Path,
    run_as: Option<&str>,
    ucan_path: Option<&Path>,
) -> Result<()> {
    let query = build_query(&args)?;
    let (method, params) = match (args.shop.as_deref(), args.exchange.as_deref()) {
        (Some(shop), None) => (
            "exchange.shop-call",
            json!({ "shop_address": shop, "method": "shop.browse", "input": query }),
        ),
        (None, Some(exchange)) => {
            ("exchange.browse-source", json!({ "source": exchange, "query": query }))
        }
        _ => bail!("name either --shop or --exchange"),
    };
    let result = session::rpc_call(
        &args.gateway_url,
        args.host.as_deref(),
        run_as,
        ucan_path,
        dir,
        method,
        params,
    )
    .await;
    if args.shop.is_some() {
        let rpc = Rpc { dir, run_as, ucan_path };
        handle_browse_reply(io::stdout(), result, &query, &args, rpc).await
    } else {
        handle_exchange_reply(io::stdout(), result, &args)
    }
}

fn handle_exchange_reply<W: Write>(
    mut out: W,
    result: Result<Value>,
    args: &BrowseArgs,
) -> Result<()> {
    let reply = result?;
    if args.json {
        writeln!(out, "{}", serde_json::to_string_pretty(&reply)?)?;
        return Ok(());
    }
    let answer = &reply["answer"];
    let checks: Vec<ResultCheck> = serde_json::from_value(reply["checks"].clone())
        .context("exchange.browse-source reply did not carry checks")?;
    print_browse_reply(out, answer, &checks, None)
}

/// The session the local verify call runs in.
#[derive(Clone, Copy)]
struct Rpc<'a> {
    dir: &'a Path,
    run_as: Option<&'a str>,
    ucan_path: Option<&'a Path>,
}

async fn handle_browse_reply<W: Write>(
    mut out: W,
    result: Result<Value>,
    query: &Value,
    args: &BrowseArgs,
    rpc: Rpc<'_>,
) -> Result<()> {
    let answer = result?;
    if args.json {
        writeln!(out, "{}", serde_json::to_string_pretty(&answer)?)?;
        return Ok(());
    }
    let verdicts = verify_envelopes(&answer, args, rpc).await;
    print_checked_reply(out, &answer, query, &verdicts, args)
}

/// Asks this node to verify each result's envelope. A failed call is kept as
/// an error, so a test can feed canned verdicts through the same path.
async fn verify_envelopes(answer: &Value, args: &BrowseArgs, rpc: Rpc<'_>) -> Vec<Result<Value>> {
    let empty = Vec::new();
    let results = answer.get("results").and_then(Value::as_array).unwrap_or(&empty);
    let mut verdicts = Vec::with_capacity(results.len());
    for result in results {
        let envelope = result["envelope"].as_str().unwrap_or_default();
        let verdict = session::rpc_call(
            &args.gateway_url,
            args.host.as_deref(),
            rpc.run_as,
            rpc.ucan_path,
            rpc.dir,
            "intent.verify",
            json!({ "envelope": envelope }),
        )
        .await;
        verdicts.push(verdict);
    }
    verdicts
}

/// Turns each canned or real verify verdict into the check the printer shows.
fn print_checked_reply<W: Write>(
    out: W,
    answer: &Value,
    query: &Value,
    verdicts: &[Result<Value>],
    args: &BrowseArgs,
) -> Result<()> {
    let Some(taxonomy) = taxonomy::base() else {
        bail!("the base taxonomy did not load");
    };
    let query: BrowseQuery =
        serde_json::from_value(query.clone()).context("the built query does not parse")?;
    let empty = Vec::new();
    let results = answer.get("results").and_then(Value::as_array).unwrap_or(&empty);
    let mut checks = Vec::with_capacity(results.len());
    for (index, result) in results.iter().enumerate() {
        let intent_id = result["intent_id"].as_str().unwrap_or("?").to_string();
        let verdict = verdicts.get(index).and_then(|verdict| verdict.as_ref().ok());
        let check = match verdict {
            Some(verdict)
                if verdict["verified"] == json!(true) && verdict["payload"].is_object() =>
            {
                match serde_json::from_value::<IntentPayload>(verdict["payload"].clone()) {
                    Ok(payload) => {
                        let issued = verdict["issued_at_secs"]
                            .as_u64()
                            .or_else(|| result["issued_at_secs"].as_u64())
                            .unwrap_or(0);
                        match serde_json::from_value::<BrowseResult>(result.clone()) {
                            Ok(browse_result) => check_result(
                                &query,
                                taxonomy,
                                &payload,
                                issued,
                                &browse_result,
                                verdict["issuer"].as_str(),
                                syneroym_roym_core::clock::now_secs(),
                            ),
                            Err(_) => ResultCheck::unverified(intent_id),
                        }
                    }
                    Err(_) => ResultCheck::unverified(intent_id),
                }
            }
            _ => ResultCheck::unverified(intent_id),
        };
        checks.push(check);
    }
    print_browse_reply(out, answer, &checks, args.shop.as_deref())
}

pub(crate) fn print_browse_reply<W: Write>(
    mut out: W,
    answer: &Value,
    checks: &[ResultCheck],
    asked_shop: Option<&str>,
) -> Result<()> {
    let empty = Vec::new();
    let results = answer.get("results").and_then(Value::as_array).unwrap_or(&empty);
    writeln!(out, "{} result(s):", results.len())?;
    for (index, result) in results.iter().enumerate() {
        let check = checks.get(index);
        let id = check.map(|check| check.intent_id.as_str()).unwrap_or("?");
        let title = check.map(|check| check.title.as_str()).unwrap_or("");
        let price = check
            .and_then(|check| check.price.as_ref())
            .map(|price| match price.amount_minor {
                Some(amount) => money::plain_amount(amount, &price.currency)
                    .map(|text| format!("{text} {}", price.currency))
                    .unwrap_or_else(|| format!("{amount} {}", price.currency)),
                None => format!("{} (price on request)", price.currency),
            })
            .unwrap_or_else(|| "no price".to_string());
        writeln!(out, "- {title} ({id}) -- {price}")?;
        if let Some(check) = check {
            if !check.verified {
                writeln!(out, "  not verified")?;
            } else {
                if !check.matches_query {
                    writeln!(out, "  does not match the query")?;
                }
                if !check.thumb_ok {
                    writeln!(out, "  picture does not match")?;
                }
                if let Some(asked) = asked_shop {
                    match check.shop_address.as_deref() {
                        Some(signed) if signed != asked => {
                            writeln!(out, "  not from this shop")?;
                        }
                        None => writeln!(out, "  shop not stated in the offering")?,
                        Some(_) => {}
                    }
                }
                if !check.variant_ids.is_empty() {
                    writeln!(out, "  variants: {}", check.variant_ids.join(", "))?;
                }
                if let Some(membership) = &check.membership {
                    writeln!(out, "  membership: {}", find::membership_label_words(membership))?;
                }
            }
            if check.verified {
                let area = serde_json::to_string(&check.area_match).unwrap_or_default();
                writeln!(out, "  area: {area}")?;
            } else {
                writeln!(out, "  area (source says): {}", result["area_match"])?;
            }
        }
        let thumb = result["thumb"]["source"].as_str().unwrap_or("no picture");
        writeln!(out, "  picture: {thumb}")?;
    }

    let facets = &answer["facets"];
    writeln!(out, "\ncounts as the source says:")?;
    for facet in facets["categories"].as_array().into_iter().flatten() {
        writeln!(
            out,
            "- category {}: {}",
            facet["code"].as_str().unwrap_or("?"),
            facet["count"].as_u64().unwrap_or(0)
        )?;
    }
    for facet in facets["attributes"].as_array().into_iter().flatten() {
        let values: Vec<String> = facet["values"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|value| {
                format!(
                    "{} ({})",
                    value["code"].as_str().unwrap_or("?"),
                    value["count"].as_u64().unwrap_or(0)
                )
            })
            .collect();
        writeln!(out, "- {}: {}", facet["code"].as_str().unwrap_or("?"), values.join(", "))?;
    }

    let truncated = &answer["truncated"];
    if truncated["results"] == json!(true) {
        writeln!(out, "the results stopped at the read limit; narrow the filter")?;
    }
    if truncated["facets"] == json!(true) {
        writeln!(out, "the facets cover only the rows that were read")?;
    }
    let skipped = &answer["skipped_currency"];
    let count = skipped["count"].as_u64().unwrap_or(0);
    if count > 0 {
        let at_least = skipped["at_least"] == json!(true);
        let prefix = if at_least { "at least " } else { "" };
        writeln!(out, "{prefix}{count} more offering(s) in another currency")?;
    }
    if let Some(cursor) = answer["next_cursor"].as_str() {
        writeln!(out, "next page: {cursor}")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
