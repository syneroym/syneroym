use crate::{area::Area, browse::area_match, directory::AreaMatch};

fn circle(lat_e6: i64, lon_e6: i64, radius_m: u64) -> Area {
    Area::Circle { lat_e6, lon_e6, radius_m }
}

#[test]
fn no_query_area_reports_whether_the_offering_states_one() {
    assert_eq!(area_match(None, &[]), Some(AreaMatch::NoAreaStated));
    assert_eq!(area_match(None, &[circle(0, 0, 1_000)]), Some(AreaMatch::NotQueried));
}

#[test]
fn area_match_picks_the_best_of_several_areas() {
    let query = circle(13_000_000, 77_500_000, 10_000);
    let far = circle(20_000_000, 77_500_000, 5_000);
    let near = circle(13_001_000, 77_500_000, 5_000);
    assert_eq!(
        area_match(Some(&query), &[far.clone(), near]),
        Some(AreaMatch::Geometric { area_index: 1 })
    );
    assert_eq!(area_match(Some(&query), &[far]), None);
}

#[test]
fn a_named_query_matches_a_named_area() {
    let query = Area::Named { label: "Bengaluru".to_string(), code: None };
    let area = Area::Named { label: "  bengaluru ".to_string(), code: None };
    assert_eq!(
        area_match(Some(&query), &[area]),
        Some(AreaMatch::Named { label: "Bengaluru".to_string() })
    );
    assert_eq!(area_match(Some(&query), &[]), None);
}

#[test]
fn a_named_query_does_not_match_a_geometric_area() {
    let query = Area::Named { label: "Bengaluru".to_string(), code: None };
    assert_eq!(area_match(Some(&query), &[circle(0, 0, 1_000)]), None);
}
