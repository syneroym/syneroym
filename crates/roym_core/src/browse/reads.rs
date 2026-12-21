//! The data-layer filters that narrow a browse read. Both services build the
//! same clauses for the query, then add their own base clauses and their own
//! area and text rules.

use serde_json::{Value, json};

use crate::{
    browse::{AttributeFilter, BrowseQuery, PriceFilter, columns::scalar_token, in_return},
    taxonomy::Taxonomy,
};

/// One browse call makes up to three reads.
#[derive(Debug, Clone)]
pub struct Reads {
    /// Every filter that has a column.
    pub results: Value,
    /// Without attribute filters, and with a child category widened to its
    /// group. `None` when the result read already holds the facet rows.
    pub facets: Option<Value>,
    /// The result filter with another currency and no range. `None` unless
    /// the query has a price filter.
    pub other_currency: Option<Value>,
}

pub fn reads(query: &BrowseQuery, taxonomy: &Taxonomy) -> Reads {
    let results = and(query_clauses(query, taxonomy));
    let facets = needs_facet_read(query, taxonomy).then(|| {
        let mut clauses = Vec::new();
        clauses.extend(intent_ids_clause(query));
        if let Some(category) = &query.category {
            let widen = taxonomy.group_of(category).is_some();
            clauses.push(category_clause(taxonomy, category, widen));
        }
        clauses.extend(categories_clause(query, taxonomy));
        clauses.extend(in_return_clause(query, taxonomy));
        clauses.extend(price_clauses_for(query));
        and(clauses)
    });
    let other_currency = query.price.as_ref().map(|price| {
        let mut clauses = Vec::new();
        clauses.extend(intent_ids_clause(query));
        if let Some(category) = &query.category {
            clauses.push(category_clause(taxonomy, category, false));
        }
        clauses.extend(categories_clause(query, taxonomy));
        clauses.extend(attribute_clauses(&query.attributes));
        clauses.extend(in_return_clause(query, taxonomy));
        clauses.extend(other_currency_clauses(price));
        and(clauses)
    });
    Reads { results, facets, other_currency }
}

fn query_clauses(query: &BrowseQuery, taxonomy: &Taxonomy) -> Vec<Value> {
    let mut clauses = Vec::new();
    clauses.extend(intent_ids_clause(query));
    if let Some(category) = &query.category {
        clauses.push(category_clause(taxonomy, category, false));
    }
    clauses.extend(categories_clause(query, taxonomy));
    clauses.extend(attribute_clauses(&query.attributes));
    clauses.extend(in_return_clause(query, taxonomy));
    clauses.extend(price_clauses_for(query));
    clauses
}

fn categories_clause(query: &BrowseQuery, taxonomy: &Taxonomy) -> Option<Value> {
    let categories = query.categories.as_ref().filter(|codes| !codes.is_empty())?;
    let terms: Vec<Value> =
        categories.iter().map(|category| category_clause(taxonomy, category, false)).collect();
    Some(json!({ "$or": terms }))
}

fn in_return_clause(query: &BrowseQuery, taxonomy: &Taxonomy) -> Option<Value> {
    in_return::return_clause(taxonomy, query.kind(), &query.in_return)
}

fn price_clauses_for(query: &BrowseQuery) -> Vec<Value> {
    let Some(price) = &query.price else { return Vec::new() };
    let range = price_clauses(price);
    if !query.include_unpriced {
        return range;
    }
    vec![json!({ "$or": [ { "$and": range }, { "price_min_minor": null } ] })]
}

/// The `intent_ids` filter: one `$in` clause over the id column. It matches
/// the id alone, not the pair of issuer and id.
fn intent_ids_clause(query: &BrowseQuery) -> Option<Value> {
    (!query.intent_ids.is_empty()).then(|| json!({ "intent_id": { "$in": query.intent_ids } }))
}

/// A facet read is needed when the result read would drop rows a facet must
/// count: an attribute filter, or a child category whose group must be
/// visible to the category facet.
fn needs_facet_read(query: &BrowseQuery, taxonomy: &Taxonomy) -> bool {
    !query.attributes.is_empty()
        || query.category.as_deref().is_some_and(|code| taxonomy.group_of(code).is_some())
}

/// One category filter clause. A group expands to an `$or` over itself and
/// its children.
pub fn category_clause_filter(taxonomy: &Taxonomy, category: &str) -> Value {
    category_clause(taxonomy, category, false)
}

fn category_clause(taxonomy: &Taxonomy, category: &str, widen: bool) -> Value {
    let code = if widen { taxonomy.group_of(category).unwrap_or(category) } else { category };
    if taxonomy.is_group(code) {
        let mut terms = vec![json!({ "categories": { "$regex": format!("|{code}|") } })];
        for child in taxonomy.children(code) {
            terms.push(json!({ "categories": { "$regex": format!("|{child}|") } }));
        }
        json!({ "$or": terms })
    } else {
        json!({ "categories": { "$regex": format!("|{code}|") } })
    }
}

fn attribute_clauses(filters: &[AttributeFilter]) -> Vec<Value> {
    filters.iter().filter_map(attribute_clause).collect()
}

fn attribute_clause(filter: &AttributeFilter) -> Option<Value> {
    match filter {
        AttributeFilter::Eq { code, value } => {
            scalar_token(value).map(|token| token_clause(code, &token))
        }
        AttributeFilter::In { code, values } => {
            let tokens: Option<Vec<String>> = values.iter().map(scalar_token).collect();
            let terms: Vec<Value> = tokens?.iter().map(|token| token_clause(code, token)).collect();
            Some(json!({ "$or": terms }))
        }
        AttributeFilter::Range { .. } => None,
    }
}

fn token_clause(code: &str, token: &str) -> Value {
    json!({ "attr_tokens": { "$regex": format!("|{code}={token}|") } })
}

fn price_clauses(price: &PriceFilter) -> Vec<Value> {
    let mut clauses = vec![json!({ "price_currency": price.currency })];
    if let Some(min) = price.min_minor {
        clauses.push(json!({ "price_max_minor": { "$gte": min } }));
    }
    if let Some(max) = price.max_minor {
        clauses.push(json!({ "price_min_minor": { "$lte": max } }));
    }
    clauses
}

fn other_currency_clauses(price: &PriceFilter) -> Vec<Value> {
    vec![
        json!({ "price_currency": { "$ne": price.currency } }),
        // A row with no amount has no lowest amount, so it is not counted.
        json!({ "price_min_minor": { "$gte": 0 } }),
    ]
}

fn and(clauses: Vec<Value>) -> Value {
    if clauses.is_empty() { json!({}) } else { json!({ "$and": clauses }) }
}
