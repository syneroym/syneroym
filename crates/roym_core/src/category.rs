//! Shared category-code rules and bounds for SynOrg settings, membership
//! scopes and deal terms.

use crate::taxonomy;

pub const MAX_CATEGORIES: usize = 32;
pub const MAX_CATEGORY_LEN: usize = 64;

/// Lowercased, `[a-z0-9-]` only, everything else dropped -- the same
/// alphabet `IntentPayload`'s own categories are constrained to, applied
/// to a query-supplied category so a wildcard character cannot reach the
/// `LIKE` pattern `category_tokens` builds from it.
#[must_use]
pub fn normalize_category(input: &str) -> String {
    input.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect()
}

/// The visible category of a deal about an intent: the top-level code of its
/// first category. `None` when there is no category or this build does not
/// know the code.
#[must_use]
pub fn deal_category(categories: &[String]) -> Option<String> {
    let taxonomy = taxonomy::base()?;
    let first = categories.first()?;
    if taxonomy.is_group(first) {
        return Some(first.clone());
    }
    taxonomy.group_of(first).map(str::to_string)
}

#[cfg(test)]
mod tests;
