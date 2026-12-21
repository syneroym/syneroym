//! The in-return check shared by the evaluator and the SQL filter: tokens
//! stored next to each row, the query clause built from them, and the pair
//! rule over two stated-return lists.

use std::{collections::BTreeSet, slice};

use serde_json::{Value, json};

use crate::{
    browse::eval,
    intent::{GiveEntry, IntentKind},
    taxonomy::Taxonomy,
};

/// The delimited token string stored next to each intent's stated returns:
/// `|currency|eep|goods-or-service|g:grain|`.
#[must_use]
pub(crate) fn return_tokens(entries: &[GiveEntry]) -> String {
    let mut tokens = BTreeSet::new();
    for entry in entries {
        match entry {
            GiveEntry::Currency { .. } => {
                tokens.insert("currency".to_string());
            }
            GiveEntry::Eep => {
                tokens.insert("eep".to_string());
            }
            GiveEntry::GoodsOrService { categories } => {
                tokens.insert("goods-or-service".to_string());
                for category in categories {
                    tokens.insert(format!("g:{category}"));
                }
            }
        }
    }
    if tokens.is_empty() {
        String::new()
    } else {
        format!("|{}|", tokens.into_iter().collect::<Vec<_>>().join("|"))
    }
}

/// One `$or` of `return_tokens` regex terms for a query's `in_return`.
/// Goods codes expand by direction: for an offering query the searcher's
/// code matches an offering's accepted code or its group; for a want query
/// the searcher's accepted code matches the want's given code, or, for a
/// group, its children.
pub(crate) fn return_clause(
    taxonomy: &Taxonomy,
    kind: IntentKind,
    entries: &[GiveEntry],
) -> Option<Value> {
    if entries.is_empty() {
        return None;
    }
    let mut tokens: Vec<String> = Vec::new();
    let mut push = |token: String| {
        if !tokens.contains(&token) {
            tokens.push(token);
        }
    };
    for entry in entries {
        match entry {
            GiveEntry::Currency { .. } => push("currency".to_string()),
            GiveEntry::Eep => push("eep".to_string()),
            GiveEntry::GoodsOrService { categories } => {
                for category in categories {
                    match kind {
                        IntentKind::Offer => {
                            push(format!("g:{category}"));
                            if let Some(group) = taxonomy.group_of(category) {
                                push(format!("g:{group}"));
                            }
                        }
                        IntentKind::Want => {
                            push(format!("g:{category}"));
                            if taxonomy.is_group(category) {
                                for child in taxonomy.children(category) {
                                    push(format!("g:{child}"));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let terms: Vec<Value> = tokens
        .into_iter()
        .map(|token| json!({ "return_tokens": { "$regex": format!("|{token}|") } }))
        .collect();
    Some(json!({ "$or": terms }))
}

fn goods_fit(taxonomy: &Taxonomy, kind: IntentKind, asked: &[String], stated: &[String]) -> bool {
    match kind {
        IntentKind::Offer => asked.iter().any(|asked_code| {
            stated.iter().any(|stated_code| {
                eval::category_matches(taxonomy, stated_code, slice::from_ref(asked_code))
            })
        }),
        IntentKind::Want => asked.iter().any(|asked_code| {
            stated.iter().any(|stated_code| {
                eval::category_matches(taxonomy, asked_code, slice::from_ref(stated_code))
            })
        }),
    }
}

/// Whether one asked return entry fits one stated return entry.
pub fn returns_fit(
    taxonomy: &Taxonomy,
    kind: IntentKind,
    asked: &[GiveEntry],
    stated: &[GiveEntry],
) -> bool {
    if stated.is_empty() {
        return false;
    }
    asked.iter().any(|asked_entry| {
        stated.iter().any(|stated_entry| match (asked_entry, stated_entry) {
            (GiveEntry::Currency { .. }, GiveEntry::Currency { .. }) => true,
            (GiveEntry::Eep, GiveEntry::Eep) => true,
            (
                GiveEntry::GoodsOrService { categories: asked_categories },
                GiveEntry::GoodsOrService { categories: stated_categories },
            ) => goods_fit(taxonomy, kind, asked_categories, stated_categories),
            _ => false,
        })
    })
}
