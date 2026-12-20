//! Parsing for the hard-filter flags of `roymctl roym exchange find`.

use anyhow::{Context, Result, bail};
use serde_json::{Map, Value, json};
use syneroym_roym_core::money;

use super::transaction::parse_minor_units;

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct FindFilters<'a> {
    pub sort: Option<&'a str>,
    pub in_return: &'a [String],
    pub include_unpriced: bool,
    pub include_remote: bool,
    pub price: Option<&'a str>,
}

pub(crate) fn apply_filters(
    query: &mut Map<String, Value>,
    filters: &FindFilters<'_>,
) -> Result<()> {
    if let Some(sort) = filters.sort {
        match sort {
            "newest" | "relevance" | "price-asc" | "price-desc" => {
                if matches!(sort, "price-asc" | "price-desc") && filters.price.is_none() {
                    bail!("--sort {sort} needs --price CUR[:MIN][:MAX]");
                }
                query.insert("sort".to_string(), json!(sort));
            }
            other => {
                bail!("--sort expects newest, relevance, price-asc or price-desc, got {other}")
            }
        }
    }
    if !filters.in_return.is_empty() {
        let entries =
            filters.in_return.iter().map(|raw| parse_in_return(raw)).collect::<Result<Vec<_>>>()?;
        query.insert("in_return".to_string(), Value::Array(entries));
    }
    if filters.include_unpriced {
        query.insert("include_unpriced".to_string(), json!(true));
    }
    if filters.include_remote {
        query.insert("include_remote".to_string(), json!(true));
    }
    if let Some(price) = filters.price {
        query.insert("price".to_string(), parse_price(price)?);
    }
    Ok(())
}

pub(crate) fn parse_in_return(raw: &str) -> Result<Value> {
    let raw = raw.trim();
    if raw == "eep" {
        return Ok(json!({ "kind": "eep" }));
    }
    if raw == "currency" {
        return Ok(json!({ "kind": "currency" }));
    }
    if let Some(methods) = raw.strip_prefix("currency:") {
        let methods = methods
            .split(',')
            .map(str::trim)
            .filter(|method| !method.is_empty())
            .map(str::to_string)
            .collect::<Vec<_>>();
        if methods.is_empty() {
            bail!("--in-return currency: needs at least one payment method");
        }
        return Ok(json!({ "kind": "currency", "methods": methods }));
    }
    let categories =
        raw.strip_prefix("goods-or-service:").or_else(|| raw.strip_prefix("goods:")).context(
            "--in-return expects eep, currency[:methods], or goods-or-service:<categories>",
        )?;
    let categories = categories
        .split(',')
        .map(str::trim)
        .filter(|category| !category.is_empty())
        .map(str::to_string)
        .collect::<Vec<_>>();
    if categories.is_empty() {
        bail!("--in-return goods-or-service: needs at least one category");
    }
    Ok(json!({ "kind": "goods-or-service", "categories": categories }))
}

pub(crate) fn parse_price(raw: &str) -> Result<Value> {
    let parts: Vec<&str> = raw.split(':').collect();
    if parts.is_empty() || parts.len() > 3 {
        bail!("--price expects CUR[:MIN][:MAX], got '{raw}'");
    }
    let currency = parts[0].trim();
    let exponent = money::currency_minor_exponent(currency)
        .with_context(|| format!("'{currency}' is not a known currency"))?;
    let mut price = Map::new();
    price.insert("currency".to_string(), json!(currency));
    for (index, key) in [(1usize, "min_minor"), (2usize, "max_minor")] {
        if let Some(amount) = parts.get(index).map(|part| part.trim())
            && !amount.is_empty()
        {
            price.insert(key.to_string(), json!(parse_minor_units(amount, currency, exponent)?));
        }
    }
    Ok(Value::Object(price))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn sort_flags_parse_and_price_sort_needs_a_price() {
        let mut query = Map::new();
        apply_filters(
            &mut query,
            &FindFilters { sort: Some("relevance"), ..FindFilters::default() },
        )
        .unwrap();
        assert_eq!(query["sort"], "relevance");
        let mut query = Map::new();
        assert!(
            apply_filters(
                &mut query,
                &FindFilters { sort: Some("price-asc"), ..FindFilters::default() },
            )
            .is_err()
        );
        assert!(
            apply_filters(
                &mut query,
                &FindFilters { sort: Some("sideways"), ..FindFilters::default() },
            )
            .is_err()
        );
    }

    #[test]
    fn in_return_flag_parses_each_kind() {
        assert_eq!(parse_in_return("eep").unwrap(), json!({ "kind": "eep" }));
        assert_eq!(parse_in_return("currency").unwrap(), json!({ "kind": "currency" }));
        assert_eq!(
            parse_in_return("currency:cash,upi").unwrap(),
            json!({ "kind": "currency", "methods": ["cash", "upi"] })
        );
        assert_eq!(
            parse_in_return("goods-or-service:grain,wheat").unwrap(),
            json!({ "kind": "goods-or-service", "categories": ["grain", "wheat"] })
        );
        assert_eq!(
            parse_in_return("goods:grain").unwrap(),
            json!({ "kind": "goods-or-service", "categories": ["grain"] })
        );
        assert!(parse_in_return("barter").is_err());
        assert!(parse_in_return("goods:").is_err());
    }

    #[test]
    fn price_flag_parses_currency_bounds() {
        assert_eq!(parse_price("INR").unwrap(), json!({ "currency": "INR" }));
        assert_eq!(
            parse_price("INR:10").unwrap(),
            json!({ "currency": "INR", "min_minor": 1_000 })
        );
        assert_eq!(
            parse_price("INR:10:25.50").unwrap(),
            json!({ "currency": "INR", "min_minor": 1_000, "max_minor": 2_550 })
        );
        assert_eq!(
            parse_price("INR::25").unwrap(),
            json!({ "currency": "INR", "max_minor": 2_500 })
        );
        assert!(parse_price("ZZZ:1").is_err());
        assert!(parse_price("INR:1:2:3").is_err());
    }

    #[test]
    fn booleans_are_added_only_when_set() {
        let mut query = Map::new();
        apply_filters(
            &mut query,
            &FindFilters { include_unpriced: true, include_remote: true, ..FindFilters::default() },
        )
        .unwrap();
        assert_eq!(query["include_unpriced"], true);
        assert_eq!(query["include_remote"], true);
    }
}
