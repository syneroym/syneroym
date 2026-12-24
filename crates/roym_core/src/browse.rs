//! One browse query for a shop and an exchange: the query shape, the stored
//! columns that narrow a read, the pure evaluator, facets, paging and the
//! check a client runs on an answer.
//!
//! Everything here is pure: no host call, so each rule has a unit test. The
//! services read rows through their own data-layer filters and hand the
//! projections to these functions.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    area::{self, Area},
    deal::MAX_DECLARED_VALUE_MINOR,
    envelope::Response,
    intent::{
        self, GiveEntry, IntentKind, MAX_CATEGORIES, MAX_CATEGORY_LEN,
        attributes::{AttributeScalar, MAX_ATTRIBUTE_CODE_LEN},
        price::{MAX_ACCEPT_CATEGORIES, MAX_ACCEPT_ENTRIES},
    },
    money,
};

mod check;
mod columns;
mod eval;
mod facets;
mod in_return;
mod item;
mod merge_parts;
mod output;
mod page;
mod reads;
mod relevance;

pub use check::check_result;
pub use columns::BrowseColumns;
pub use eval::{Skip, Verdict, area_match, evaluate, item_area_match};
pub use facets::{AttributeFacet, FacetCount, FacetRow, Facets, facets};
pub use in_return::returns_fit;
pub use item::{BrowseItem, ItemPrice, ItemVariant, text_contains, text_fields, text_matches};
pub use merge_parts::{FriendResults, merge_parts};
pub use output::{
    BrowseOutput, BrowseResult, ResultCheck, ResultThumb, SkippedCurrency, ThumbSource, Truncated,
};
pub use page::{
    FRAME_BYTES, MAX_ANSWER_BYTES, Matched, PageCap, PageSelection, PagedResult,
    fill_exchange_page, fill_page, page, serialized_len,
};
pub use reads::{category_clause_filter, reads};
pub use relevance::{RelevanceInput, relevance_key};

pub use crate::intent::price::stated_returns;

/// The most attribute filters one query may carry.
pub const MAX_ATTRIBUTE_FILTERS: usize = 16;
/// The most values one `in` filter may carry.
pub const MAX_IN_VALUES: usize = 32;
/// A page holds at most this many results.
pub const MAX_PAGE_SIZE: u32 = 50;
/// A page holds this many results when the caller names no size.
pub const DEFAULT_PAGE_SIZE: u32 = 20;
/// The longest query text, as `exchange.search`.
pub const MAX_QUERY_TEXT_LEN: usize = 256;
/// The longest cursor. It holds a sort, a number and an intent id.
pub const MAX_CURSOR_LEN: usize = 160;
/// The most rows one shop browse read holds. The measurement test sets it:
/// the worst call (result, facet and currency reads) stays under one second
/// on the WASM build. It is a multiple of the shop's read page, so a read
/// stops at the limit rather than after one more page.
pub const SHOP_READ_LIMIT: usize = 50;
/// The most distinct offerings one exchange browse read holds.
pub const EXCHANGE_READ_LIMIT: usize = 200;
/// The most index rows one exchange browse read holds.
pub const EXCHANGE_ROW_LIMIT: usize = 800;
/// Rows per page in an exchange browse read.
pub const EXCHANGE_PAGE_SIZE: u32 = 100;
/// The raw JSON-RPC cap for `shop.browse` and `exchange.browse-source`.
pub const BROWSE_CALL_CAP_BYTES: usize = 800 * 1024;
/// The most distinct offerings the other-currency count reads.
pub const MAX_SKIPPED_CURRENCY: u32 = 50;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum AreaMatch {
    NotQueried,
    Geometric { area_index: u32 },
    Named { label: String },
    Remote,
    NoAreaStated,
}

/// Why one source contributed nothing. `NotStarted` is the node's own
/// refusal to begin the call -- e.g. a refusal from `call-all` batch
/// admission or node concurrency limits -- and is deliberately not folded
/// into `TimedOut`: one says this installation was busy, the other says that
/// exchange did not answer, and only the second is the exchange's fault.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum SourceError {
    NotFound,
    TimedOut,
    NotStarted,
    Refused { code: i64, message: String },
    Unreadable { reason: String },
}

/// One browse query. Every field is optional; an empty query lists the
/// newest active offerings. It is a wire input, so it ignores unknown fields.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowseQuery {
    /// Defaults to an offering. A want answers an empty page.
    #[serde(default)]
    pub kind: Option<IntentKind>,
    /// A taxonomy code. A group also finds its children.
    #[serde(default)]
    pub category: Option<String>,
    /// Every filter must hold.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attributes: Vec<AttributeFilter>,
    /// Read only these offerings, at most [`MAX_IN_VALUES`]. The filter matches
    /// the `intent_id` alone, not the pair `(issuer, intent_id)`, because both
    /// `shop.browse` and `exchange.search` share this query.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub intent_ids: Vec<String>,
    #[serde(default)]
    pub price: Option<PriceFilter>,
    #[serde(default)]
    pub area: Option<Area>,
    /// At a shop: a lowercase substring over titles and summaries. At a
    /// exchange: the folded text search over the index.
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub sort: BrowseSort,
    #[serde(default)]
    pub page: PageRequest,
    /// Ask for the picture bytes inline. Without it a result carries only a
    /// hash and a source.
    #[serde(default)]
    pub thumbnails: bool,
    /// An offering with no price passes a price filter.
    #[serde(default, skip_serializing_if = "is_false")]
    pub include_unpriced: bool,
    /// A remote offering passes an area filter.
    #[serde(default, skip_serializing_if = "is_false")]
    pub include_remote: bool,
    /// What the searcher gives (for an offering query) or accepts (for a want
    /// query), checked against each intent's stated returns.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub in_return: Vec<GiveEntry>,
    /// Any one of 1 to 8 category codes matches. Refused with `category`.
    #[serde(default, skip_serializing_if = "categories_empty")]
    pub categories: Option<Vec<String>>,
}

fn is_false(value: &bool) -> bool {
    !*value
}

fn categories_empty(categories: &Option<Vec<String>>) -> bool {
    categories.as_ref().is_none_or(Vec::is_empty)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "kebab-case")]
pub enum AttributeFilter {
    Eq {
        code: String,
        value: AttributeScalar,
    },
    In {
        code: String,
        values: Vec<AttributeScalar>,
    },
    Range {
        code: String,
        #[serde(default)]
        min: Option<i64>,
        #[serde(default)]
        max: Option<i64>,
    },
}

impl AttributeFilter {
    pub fn code(&self) -> &str {
        match self {
            Self::Eq { code, .. } | Self::In { code, .. } | Self::Range { code, .. } => code,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PriceFilter {
    pub currency: String,
    #[serde(default)]
    pub min_minor: Option<i64>,
    #[serde(default)]
    pub max_minor: Option<i64>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BrowseSort {
    Relevance,
    #[default]
    Newest,
    PriceAsc,
    PriceDesc,
}

impl BrowseSort {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Relevance => "relevance",
            Self::Newest => "newest",
            Self::PriceAsc => "price-asc",
            Self::PriceDesc => "price-desc",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

/// A cursor is the position of the last result in the page: its sort, its
/// sort key and its intent id. The next page starts strictly after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cursor {
    pub sort: BrowseSort,
    pub key: i64,
    pub intent_id: String,
}

impl Cursor {
    pub fn parse(text: &str) -> Option<Self> {
        if text.len() > MAX_CURSOR_LEN {
            return None;
        }
        let mut parts = text.splitn(3, '.');
        let sort = match parts.next()? {
            "relevance" => BrowseSort::Relevance,
            "newest" => BrowseSort::Newest,
            "price-asc" => BrowseSort::PriceAsc,
            "price-desc" => BrowseSort::PriceDesc,
            _ => return None,
        };
        let key = parts.next()?.parse().ok()?;
        let intent_id = parts.next()?;
        if intent_id.is_empty() {
            return None;
        }
        Some(Self { sort, key, intent_id: intent_id.to_string() })
    }

    pub fn to_text(&self) -> String {
        format!("{}.{}.{}", self.sort.as_str(), self.key, self.intent_id)
    }
}

/// Why a query was refused, and which field a client can fix.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct BrowseQueryError {
    pub field: &'static str,
    pub message: String,
}

impl BrowseQueryError {
    fn new(field: &'static str, message: impl Into<String>) -> Self {
        Self { field, message: message.into() }
    }

    pub fn response(&self) -> Response {
        Response::invalid_params(self.message.clone())
            .with_data(json!({ "code": "browse-query", "field": self.field }))
    }
}

impl BrowseQuery {
    /// The kind this query asks for. No kind means an offering.
    pub fn kind(&self) -> IntentKind {
        self.kind.unwrap_or(IntentKind::Offer)
    }

    /// The page size, after the default.
    pub fn page_size(&self) -> u32 {
        self.page.size.unwrap_or(DEFAULT_PAGE_SIZE)
    }

    /// Every bound, in the order a client meets them. No filter is built
    /// before this passes.
    pub fn check(&self) -> Result<(), BrowseQueryError> {
        self.check_intent_ids()?;
        self.check_category()?;
        self.check_categories()?;
        self.check_in_return()?;
        self.check_attributes()?;
        self.check_price()?;
        if let Some(area) = &self.area
            && let Err(e) = validate_area(area)
        {
            return Err(BrowseQueryError::new("area", e.to_string()));
        }
        if let Some(text) = &self.text
            && text.len() > MAX_QUERY_TEXT_LEN
        {
            return Err(BrowseQueryError::new(
                "text",
                format!("text is longer than {MAX_QUERY_TEXT_LEN} bytes"),
            ));
        }
        self.check_sort()?;
        self.check_page_size()?;
        self.check_cursor()
    }

    fn check_intent_ids(&self) -> Result<(), BrowseQueryError> {
        if self.intent_ids.len() > MAX_IN_VALUES {
            return Err(BrowseQueryError::new(
                "intent_ids",
                format!("more than {MAX_IN_VALUES} intent ids"),
            ));
        }
        let mut seen = HashSet::with_capacity(self.intent_ids.len());
        for id in &self.intent_ids {
            if !intent::is_intent_id(id) {
                return Err(BrowseQueryError::new(
                    "intent_ids",
                    format!("'{id}' is not an offering id"),
                ));
            }
            if !seen.insert(id) {
                return Err(BrowseQueryError::new(
                    "intent_ids",
                    format!("offering '{id}' appears twice"),
                ));
            }
        }
        Ok(())
    }

    fn check_category(&self) -> Result<(), BrowseQueryError> {
        if let Some(category) = &self.category
            && !intent::valid_token(category, MAX_CATEGORY_LEN)
        {
            return Err(BrowseQueryError::new(
                "category",
                "category is not a code of [a-z0-9-] that fits its field",
            ));
        }
        Ok(())
    }

    fn check_categories(&self) -> Result<(), BrowseQueryError> {
        let Some(categories) = &self.categories else { return Ok(()) };
        if self.category.is_some() {
            return Err(BrowseQueryError::new(
                "categories",
                "a query cannot ask for both category and categories",
            ));
        }
        if categories.is_empty() || categories.len() > MAX_CATEGORIES {
            return Err(BrowseQueryError::new(
                "categories",
                format!("categories needs 1 to {MAX_CATEGORIES} codes"),
            ));
        }
        for category in categories {
            if !intent::valid_token(category, MAX_CATEGORY_LEN) {
                return Err(BrowseQueryError::new(
                    "categories",
                    "a category is not a code of [a-z0-9-] that fits its field",
                ));
            }
        }
        Ok(())
    }

    fn check_in_return(&self) -> Result<(), BrowseQueryError> {
        if self.in_return.len() > MAX_ACCEPT_ENTRIES {
            return Err(BrowseQueryError::new(
                "in-return",
                format!("more than {MAX_ACCEPT_ENTRIES} in_return entries"),
            ));
        }
        let mut category_count = 0usize;
        for entry in &self.in_return {
            if let GiveEntry::GoodsOrService { categories } = entry {
                if categories.is_empty() {
                    return Err(BrowseQueryError::new(
                        "in-return",
                        "a goods-or-service entry needs at least one category",
                    ));
                }
                category_count = category_count.saturating_add(categories.len());
                if category_count > MAX_ACCEPT_CATEGORIES {
                    return Err(BrowseQueryError::new(
                        "in-return",
                        "in_return carries more than 8 category codes",
                    ));
                }
                for category in categories {
                    if !intent::valid_token(category, MAX_CATEGORY_LEN) {
                        return Err(BrowseQueryError::new(
                            "in-return",
                            "a category is not a code of [a-z0-9-] that fits its field",
                        ));
                    }
                }
            }
        }
        Ok(())
    }

    fn check_attributes(&self) -> Result<(), BrowseQueryError> {
        if self.attributes.len() > MAX_ATTRIBUTE_FILTERS {
            return Err(BrowseQueryError::new(
                "attributes",
                format!("more than {MAX_ATTRIBUTE_FILTERS} attribute filters"),
            ));
        }
        for filter in &self.attributes {
            if !intent::valid_token(filter.code(), MAX_ATTRIBUTE_CODE_LEN) {
                return Err(BrowseQueryError::new(
                    "attributes",
                    format!("attribute code '{}' is not a code", filter.code()),
                ));
            }
            match filter {
                AttributeFilter::In { values, .. } => {
                    if values.is_empty() || values.len() > MAX_IN_VALUES {
                        return Err(BrowseQueryError::new(
                            "attributes",
                            format!("an 'in' filter needs 1 to {MAX_IN_VALUES} values"),
                        ));
                    }
                }
                AttributeFilter::Range { min, max, .. } => {
                    if min.is_none() && max.is_none() {
                        return Err(BrowseQueryError::new(
                            "attributes",
                            "a range filter needs a minimum or a maximum",
                        ));
                    }
                    if let (Some(min), Some(max)) = (min, max)
                        && min > max
                    {
                        return Err(BrowseQueryError::new(
                            "attributes",
                            "a range filter's minimum is above its maximum",
                        ));
                    }
                }
                AttributeFilter::Eq { .. } => {}
            }
        }
        Ok(())
    }

    fn check_price(&self) -> Result<(), BrowseQueryError> {
        let Some(price) = &self.price else { return Ok(()) };
        if money::currency_minor_exponent(&price.currency).is_none() {
            return Err(BrowseQueryError::new("price", "currency is not a known ISO 4217 code"));
        }
        for bound in [price.min_minor, price.max_minor].into_iter().flatten() {
            if !(0..=MAX_DECLARED_VALUE_MINOR).contains(&bound) {
                return Err(BrowseQueryError::new(
                    "price",
                    format!("a price bound is outside 0 to {MAX_DECLARED_VALUE_MINOR}"),
                ));
            }
        }
        if let (Some(min), Some(max)) = (price.min_minor, price.max_minor)
            && min > max
        {
            return Err(BrowseQueryError::new("price", "the price minimum is above its maximum"));
        }
        Ok(())
    }

    fn check_sort(&self) -> Result<(), BrowseQueryError> {
        if matches!(self.sort, BrowseSort::PriceAsc | BrowseSort::PriceDesc) && self.price.is_none()
        {
            return Err(BrowseQueryError::new(
                "sort",
                "a price sort needs a price filter with a currency",
            ));
        }
        Ok(())
    }

    fn check_page_size(&self) -> Result<(), BrowseQueryError> {
        if let Some(size) = self.page.size
            && !(1..=MAX_PAGE_SIZE).contains(&size)
        {
            return Err(BrowseQueryError::new(
                "page.size",
                format!("page size must be 1 to {MAX_PAGE_SIZE}"),
            ));
        }
        Ok(())
    }

    fn check_cursor(&self) -> Result<(), BrowseQueryError> {
        let Some(text) = &self.page.cursor else { return Ok(()) };
        let Some(cursor) = Cursor::parse(text) else {
            return Err(BrowseQueryError::new(
                "page.cursor",
                "cursor does not parse or is longer than the limit",
            ));
        };
        if cursor.sort != self.sort {
            return Err(BrowseQueryError::new("page.cursor", "cursor belongs to another sort"));
        }
        Ok(())
    }
}

/// The area bounds a query must keep before it reaches arithmetic or a
/// filter document. Shared by `exchange.search` and the browse methods.
pub fn validate_area(query_area: &Area) -> Result<(), area::AreaError> {
    query_area.validate()
}

#[cfg(test)]
mod tests;
