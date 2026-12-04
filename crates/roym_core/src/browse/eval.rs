//! The one pure function that says whether an offering matches a browse
//! query, and the area rule it shares with `directory.search`.

use crate::{
    area::{self, Area},
    directory::AreaMatch,
};

/// The best area match between a query area and one offering's service
/// areas. `None` means no area matches, so the offering is not in the
/// answer.
///
/// A query with no area reports `NotQueried` for an offering that states an
/// area, and `NoAreaStated` for one that does not. The directory passes the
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
