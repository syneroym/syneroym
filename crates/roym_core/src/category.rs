//! Shared category-code rules and bounds for SynOrg settings and membership
//! scopes.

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

#[cfg(test)]
mod tests;
