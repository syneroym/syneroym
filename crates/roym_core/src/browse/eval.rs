//! The one pure function that says whether an offering matches a browse
//! query, and the area rule it shares with `exchange.search`.

use crate::{
    area::{self, Area},
    browse::{
        AreaMatch, AttributeFilter, BrowseItem, BrowseQuery, ItemVariant, PriceFilter, returns_fit,
    },
    intent::{AttributeValue, IntentKind, IntentStatus, attributes::AttributeScalar},
    taxonomy::Taxonomy,
};

/// The best area match between a query area and one offering's service
/// areas. `None` means no area matches, so the offering is not in the
/// answer.
///
/// A query with no area reports `NotQueried` for an offering that states an
/// area, and `NoAreaStated` for one that does not. The exchange passes the
/// single area of one index row; a shop passes every area of the offering.
pub fn area_match(query_area: Option<&Area>, areas: &[Area]) -> Option<AreaMatch> {
    let Some(query_area) = query_area else {
        return Some(if areas.is_empty() {
            AreaMatch::NoAreaStated
        } else {
            AreaMatch::NotQueried
        });
    };
    match query_area {
        Area::Named { label, .. } => areas
            .iter()
            .find(|area| area::labels_match(query_area, area))
            .map(|_| AreaMatch::Named { label: label.clone() }),
        _ => areas.iter().enumerate().find_map(|(index, area)| {
            (area::areas_intersect(query_area, area) == Some(true))
                .then_some(AreaMatch::Geometric { area_index: index as u32 })
        }),
    }
}

/// The area rule a query applies to one item: the stated-area match wins,
/// and a remote offering passes an area query when no stated area matches.
pub fn item_area_match(
    query: &BrowseQuery,
    item: &BrowseItem,
    areas: &[Area],
) -> Option<AreaMatch> {
    area_match(query.area.as_ref(), areas)
        .or_else(|| (query.include_remote && item.remote).then_some(AreaMatch::Remote))
}

/// One filter to leave out, so a facet ignores its own filter.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Skip<'a> {
    #[default]
    Nothing,
    Attribute(&'a str),
    Category,
}

/// What one offering does under a query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    NoMatch,
    /// The price is in another currency, so the answer counts it instead.
    OtherCurrency,
    Match {
        /// Every variant that passes every test at once; empty for an
        /// offering with no variants.
        variant_ids: Vec<String>,
        /// The lowest matching amount, for a price sort.
        sort_amount: Option<i64>,
    },
}

impl Verdict {
    pub fn is_match(&self) -> bool {
        matches!(self, Self::Match { .. })
    }
}

/// Whether one offering matches the query. `areas` are the offering's
/// service areas; `skip` leaves out one filter for a facet.
pub fn evaluate(
    query: &BrowseQuery,
    taxonomy: &Taxonomy,
    item: &BrowseItem,
    areas: &[Area],
    skip: Skip<'_>,
    now_secs: u64,
) -> Verdict {
    // A browse answer holds only current active intents of the asked kind,
    // whatever the source says about its row. The signed payload is the
    // authority.
    if item.kind != query.kind() || item.status != IntentStatus::Active {
        return Verdict::NoMatch;
    }
    if item.kind == IntentKind::Want && item.closes_at_secs.is_some_and(|closes| closes <= now_secs)
    {
        return Verdict::NoMatch;
    }
    if !query.intent_ids.is_empty() && !query.intent_ids.iter().any(|id| id == &item.intent_id) {
        return Verdict::NoMatch;
    }
    if item_area_match(query, item, areas).is_none() {
        return Verdict::NoMatch;
    }
    if !matches!(skip, Skip::Category) {
        if let Some(category) = &query.category
            && !category_matches(taxonomy, category, &item.categories)
        {
            return Verdict::NoMatch;
        }
        if let Some(categories) = &query.categories
            && !categories
                .iter()
                .any(|category| category_matches(taxonomy, category, &item.categories))
        {
            return Verdict::NoMatch;
        }
    }
    let unpriced = item.variants.is_empty()
        && item.price.as_ref().and_then(|price| price.amount_minor).is_none();
    if let Some(price) = &query.price {
        if unpriced {
            if !query.include_unpriced {
                return Verdict::NoMatch;
            }
        } else {
            let Some(item_price) = &item.price else {
                return Verdict::NoMatch;
            };
            if item_price.currency != price.currency {
                return Verdict::OtherCurrency;
            }
        }
    }
    if !query.in_return.is_empty()
        && !returns_fit(taxonomy, query.kind(), &query.in_return, &item.returns)
    {
        return Verdict::NoMatch;
    }

    if item.variants.is_empty() {
        return evaluate_offering(query, item, skip);
    }
    evaluate_variants(query, item, skip)
}

fn evaluate_offering(query: &BrowseQuery, item: &BrowseItem, skip: Skip<'_>) -> Verdict {
    for filter in &query.attributes {
        if !applies(filter, skip) {
            continue;
        }
        if !attribute_matches(filter, &item.attributes, None) {
            return Verdict::NoMatch;
        }
    }
    let amount = item.price.as_ref().and_then(|price| price.amount_minor);
    if let Some(price) = &query.price {
        match amount {
            Some(amount) if in_price_range(price, amount) => {}
            Some(_) => return Verdict::NoMatch,
            None if query.include_unpriced => {}
            None => return Verdict::NoMatch,
        }
    }
    Verdict::Match { variant_ids: Vec::new(), sort_amount: amount }
}

fn evaluate_variants(query: &BrowseQuery, item: &BrowseItem, skip: Skip<'_>) -> Verdict {
    let mut variant_ids = Vec::new();
    let mut lowest: Option<i64> = None;
    for variant in &item.variants {
        let mut passes = true;
        for filter in &query.attributes {
            if !applies(filter, skip) {
                continue;
            }
            if !attribute_matches(filter, &item.attributes, Some(variant)) {
                passes = false;
                break;
            }
        }
        if !passes {
            continue;
        }
        if let Some(price) = &query.price
            && !in_price_range(price, variant.amount_minor)
        {
            continue;
        }
        variant_ids.push(variant.variant_id.clone());
        lowest = Some(lowest.map_or(variant.amount_minor, |low| low.min(variant.amount_minor)));
    }
    if variant_ids.is_empty() {
        return Verdict::NoMatch;
    }
    Verdict::Match { variant_ids, sort_amount: lowest }
}

fn applies(filter: &AttributeFilter, skip: Skip<'_>) -> bool {
    !matches!(skip, Skip::Attribute(code) if filter.code() == code)
}

/// One attribute test. A variant's own value for a code wins over the
/// offering's value.
fn attribute_matches(
    filter: &AttributeFilter,
    offering: &[AttributeValue],
    variant: Option<&ItemVariant>,
) -> bool {
    let code = filter.code();
    let value = variant
        .and_then(|variant| variant.attributes.iter().find(|value| value.code == code))
        .or_else(|| offering.iter().find(|value| value.code == code))
        .map(|value| &value.value);
    let Some(value) = value else { return false };
    match filter {
        AttributeFilter::Eq { value: wanted, .. } => value == wanted,
        AttributeFilter::In { values, .. } => values.contains(value),
        AttributeFilter::Range { min, max, .. } => match value {
            AttributeScalar::Number(number) => {
                min.is_none_or(|min| *number >= min) && max.is_none_or(|max| *number <= max)
            }
            _ => false,
        },
    }
}

fn in_price_range(price: &PriceFilter, amount: i64) -> bool {
    price.min_minor.is_none_or(|min| amount >= min)
        && price.max_minor.is_none_or(|max| amount <= max)
}

pub(crate) fn category_matches(taxonomy: &Taxonomy, asked: &str, categories: &[String]) -> bool {
    if categories.iter().any(|code| code == asked) {
        return true;
    }
    taxonomy.is_group(asked)
        && categories.iter().any(|code| taxonomy.children(asked).any(|child| child == code))
}
