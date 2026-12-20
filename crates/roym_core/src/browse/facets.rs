//! Facet counts for a browse answer. Each facet ignores its own filter, so a
//! person can see the other choices without removing one.

use serde::{Deserialize, Serialize};

use crate::{
    area::Area,
    browse::{BrowseItem, BrowseQuery, Skip, Verdict, evaluate},
    intent::attributes::AttributeScalar,
    taxonomy::{AttributeType, Taxonomy},
};

const MAX_FACET_ATTRIBUTES: usize = 16;
const MAX_FACET_VALUES: usize = 32;
const MAX_FACET_CATEGORIES: usize = 32;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Facets {
    pub categories: Vec<FacetCount>,
    pub attributes: Vec<AttributeFacet>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FacetCount {
    pub code: String,
    pub count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttributeFacet {
    pub code: String,
    pub values: Vec<FacetCount>,
}

/// One row of the facet read. It may not match the full query, which is why
/// every facet evaluates with its own filter skipped.
#[derive(Debug, Clone, Copy)]
pub struct FacetRow<'a> {
    pub item: &'a BrowseItem,
    pub areas: &'a [Area],
}

pub fn facets(
    query: &BrowseQuery,
    taxonomy: &Taxonomy,
    rows: &[FacetRow<'_>],
    now_secs: u64,
) -> Facets {
    let categories = category_facet(query, taxonomy, rows, now_secs);
    let attributes = attribute_facets(query, taxonomy, rows, now_secs);
    Facets { categories, attributes }
}

fn category_facet(
    query: &BrowseQuery,
    taxonomy: &Taxonomy,
    rows: &[FacetRow<'_>],
    now_secs: u64,
) -> Vec<FacetCount> {
    if query.categories.is_some() {
        return Vec::new();
    }
    let matches: Vec<bool> = rows
        .iter()
        .map(|row| {
            matches!(
                evaluate(query, taxonomy, row.item, row.areas, Skip::Category, now_secs),
                Verdict::Match { .. }
            )
        })
        .collect();
    let codes = category_values(query, taxonomy);
    codes
        .into_iter()
        .take(MAX_FACET_CATEGORIES)
        .map(|code| {
            let count = rows
                .iter()
                .zip(&matches)
                .filter(|(row, matched)| {
                    **matched && counts_toward(taxonomy, &code, &row.item.categories)
                })
                .count();
            FacetCount { code, count: count as u32 }
        })
        .collect()
}

fn category_values(query: &BrowseQuery, taxonomy: &Taxonomy) -> Vec<String> {
    match query.category.as_deref() {
        Some(code) if taxonomy.is_group(code) => {
            taxonomy.children(code).map(str::to_string).collect()
        }
        Some(code) => match taxonomy.group_of(code) {
            Some(group) => taxonomy.children(group).map(str::to_string).collect(),
            None => vec![code.to_string()],
        },
        None => taxonomy
            .categories
            .iter()
            .filter(|category| category.parent.is_none())
            .map(|category| category.code.clone())
            .collect(),
    }
}

/// A group's count includes an offering filed under one of its children.
fn counts_toward(taxonomy: &Taxonomy, value: &str, categories: &[String]) -> bool {
    if categories.iter().any(|code| code == value) {
        return true;
    }
    taxonomy.is_group(value)
        && categories.iter().any(|code| taxonomy.children(value).any(|child| child == code))
}

fn attribute_facets(
    query: &BrowseQuery,
    taxonomy: &Taxonomy,
    rows: &[FacetRow<'_>],
    now_secs: u64,
) -> Vec<AttributeFacet> {
    attribute_codes(query, taxonomy, rows)
        .into_iter()
        .take(MAX_FACET_ATTRIBUTES)
        .map(|code| AttributeFacet {
            code: code.clone(),
            values: attribute_values(query, taxonomy, rows, &code, now_secs),
        })
        .collect()
}

fn attribute_codes(query: &BrowseQuery, taxonomy: &Taxonomy, rows: &[FacetRow<'_>]) -> Vec<String> {
    let mut codes = Vec::new();
    if let Some(category) = &query.category {
        for attribute in taxonomy.attributes_for(category) {
            if is_facet_type(&attribute.value) {
                codes.push(attribute.code.clone());
            }
        }
    }
    for attribute in &taxonomy.attributes {
        if is_facet_type(&attribute.value)
            && !codes.contains(&attribute.code)
            && rows.iter().any(|row| carries(row.item, &attribute.code))
        {
            codes.push(attribute.code.clone());
        }
    }
    codes
}

fn is_facet_type(value: &AttributeType) -> bool {
    matches!(value, AttributeType::Choice { .. } | AttributeType::YesNo)
}

fn carries(item: &BrowseItem, code: &str) -> bool {
    item.attributes.iter().any(|value| value.code == code)
        || item
            .variants
            .iter()
            .any(|variant| variant.attributes.iter().any(|value| value.code == code))
}

fn attribute_values(
    query: &BrowseQuery,
    taxonomy: &Taxonomy,
    rows: &[FacetRow<'_>],
    code: &str,
    now_secs: u64,
) -> Vec<FacetCount> {
    let values = match taxonomy.attribute(code).map(|attribute| &attribute.value) {
        Some(AttributeType::Choice { choices }) => choices.clone(),
        Some(AttributeType::YesNo) => vec!["true".to_string(), "false".to_string()],
        Some(AttributeType::Number { .. } | AttributeType::Text) | None => Vec::new(),
    };
    // The verdict does not depend on the value being counted, so one
    // evaluation per row is enough for every value of this facet.
    let verdicts: Vec<Option<Vec<String>>> = rows
        .iter()
        .map(|row| {
            match evaluate(query, taxonomy, row.item, row.areas, Skip::Attribute(code), now_secs) {
                Verdict::Match { variant_ids, .. } => Some(variant_ids),
                _ => None,
            }
        })
        .collect();
    values
        .into_iter()
        .take(MAX_FACET_VALUES)
        .map(|value| {
            let count = rows
                .iter()
                .zip(&verdicts)
                .filter(|(row, verdict)| {
                    verdict.as_ref().is_some_and(|ids| has_value(row.item, ids, code, &value))
                })
                .count();
            FacetCount { code: value, count: count as u32 }
        })
        .collect()
}

/// Whether an offering carries the value on its own attributes, or on one of
/// the variants that passed the other tests.
fn has_value(item: &BrowseItem, variant_ids: &[String], code: &str, wanted: &str) -> bool {
    if let Some(value) = item.attributes.iter().find(|value| value.code == code) {
        return scalar_word(&value.value) == wanted;
    }
    item.variants
        .iter()
        .filter(|variant| variant_ids.iter().any(|id| id == &variant.variant_id))
        .filter_map(|variant| variant.attributes.iter().find(|value| value.code == code))
        .any(|value| scalar_word(&value.value) == wanted)
}

fn scalar_word(value: &AttributeScalar) -> String {
    match value {
        AttributeScalar::YesNo(yes) => if *yes { "true" } else { "false" }.to_string(),
        AttributeScalar::Number(number) => number.to_string(),
        AttributeScalar::Text(text) => text.clone(),
    }
}
