//! One browse query for a shop and a directory: the query shape, the stored
//! columns that narrow a read, the pure evaluator, facets, paging and the
//! check a client runs on an answer.
//!
//! Everything here is pure: no host call, so each rule has a unit test. The
//! services read rows through their own data-layer filters and hand the
//! projections to these functions.

use crate::area::{self, Area};

mod eval;

pub use eval::area_match;

/// The area bounds a query must keep before it reaches arithmetic or a
/// filter document. Shared by `directory.search` and the browse methods.
pub fn validate_area(query_area: &Area) -> Result<(), area::AreaError> {
    query_area.validate()
}

#[cfg(test)]
mod tests;
