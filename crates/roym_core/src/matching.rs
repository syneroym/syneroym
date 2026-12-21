//! Pure want-to-offering matching: the browse query a want asks for, and
//! the pair rule built on the shared evaluator so the search and matching
//! cannot disagree.

use crate::{
    browse::{AttributeFilter, BrowseItem, BrowseQuery, BrowseSort, PriceFilter, Skip, evaluate},
    intent::{IntentKind, IntentPayload, IntentStatus},
    taxonomy::Taxonomy,
};

/// The browse query that asks an exchange for offerings that fit `want`.
pub fn query_for_want(want: &IntentPayload) -> BrowseQuery {
    let terms = want.want.as_ref();
    let attributes = terms
        .map(|terms| {
            terms
                .required_attributes
                .iter()
                .map(|value| AttributeFilter::Eq {
                    code: value.code.clone(),
                    value: value.value.clone(),
                })
                .collect()
        })
        .unwrap_or_default();
    let area = terms.map(|terms| terms.area.clone());
    let price = terms.and_then(|terms| terms.budget.as_ref()).map(|budget| PriceFilter {
        currency: budget.currency.clone(),
        min_minor: None,
        max_minor: Some(budget.max_minor),
    });
    let in_return = terms.map(|terms| terms.gives.clone()).unwrap_or_default();
    BrowseQuery {
        kind: Some(IntentKind::Offer),
        categories: Some(want.categories.clone()),
        attributes,
        price,
        area,
        in_return,
        include_unpriced: true,
        include_remote: true,
        sort: BrowseSort::Relevance,
        ..BrowseQuery::default()
    }
}

/// Whether one active want and one offering form a match under the hard
/// filters. The want itself is checked first: a withdrawn want, a non-want
/// or a want past its close time never matches.
pub fn pair(
    taxonomy: &Taxonomy,
    want: &IntentPayload,
    offering: &IntentPayload,
    offering_issued_at: u64,
    now_secs: u64,
) -> bool {
    let want_is_open = want.kind == IntentKind::Want
        && want.status == IntentStatus::Active
        && want.want.as_ref().is_some_and(|terms| terms.closes_at_secs > now_secs);
    if !want_is_open {
        return false;
    }
    let query = query_for_want(want);
    let item = BrowseItem::from_payload(offering, offering_issued_at);
    evaluate(&query, taxonomy, &item, &offering.areas(), Skip::Nothing, now_secs).is_match()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests;
