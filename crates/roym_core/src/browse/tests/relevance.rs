use super::payload;
use crate::browse::{
    AreaMatch, BrowseItem, BrowseQuery, BrowseSort, Matched, PageRequest, RelevanceInput, Verdict,
    page, relevance_key,
};

fn key(parts: RelevanceInput) -> i64 {
    relevance_key(&parts)
}

#[test]
fn each_relevance_part_and_its_bounds() {
    let no_fresh = RelevanceInput { age_secs: 90 * 86_400, ..Default::default() };
    let text_only = RelevanceInput { text_score: Some(5.0), best_text_score: 10.0, ..no_fresh };
    assert_eq!(key(text_only), 500);
    let distance_only = RelevanceInput { distance_m: Some(0), radius_m: 1_000, ..no_fresh };
    assert_eq!(key(distance_only), 300);
    let fresh_only = RelevanceInput { age_secs: 0, ..Default::default() };
    assert_eq!(key(fresh_only), 200);
    let stale = RelevanceInput { age_secs: 90 * 86_400, ..Default::default() };
    assert_eq!(key(stale), 0);
    let better_text = RelevanceInput {
        text_score: Some(8.0),
        best_text_score: 10.0,
        distance_m: Some(100),
        radius_m: 1_000,
        age_secs: 86_400,
        semantic: None,
    };
    let worse_text = RelevanceInput { text_score: Some(4.0), ..better_text };
    assert!(key(better_text) > key(worse_text));
    let all_high = RelevanceInput {
        text_score: Some(10.0),
        best_text_score: 10.0,
        distance_m: Some(0),
        radius_m: 1_000,
        age_secs: 0,
        semantic: Some(10_000),
    };
    assert_eq!(key(all_high), 1000 + 300 + 200 + 1000);
}

#[test]
fn text_edge_cases_zero_radius_and_day_granular_freshness() {
    let stale = RelevanceInput { age_secs: 90 * 86_400, ..Default::default() };
    for input in [
        RelevanceInput { text_score: Some(5.0), best_text_score: 0.0, ..stale },
        RelevanceInput { text_score: Some(5.0), best_text_score: -1.0, ..stale },
        RelevanceInput { text_score: Some(-2.0), best_text_score: 10.0, ..stale },
        RelevanceInput { text_score: None, best_text_score: 10.0, ..stale },
    ] {
        assert_eq!(key(input), 0, "{input:?}");
    }
    assert_eq!(key(RelevanceInput { distance_m: Some(0), radius_m: 0, ..stale }), 0);
    assert_eq!(key(RelevanceInput { age_secs: 0, ..Default::default() }), 200);
    assert_eq!(key(RelevanceInput { age_secs: 86_399, ..Default::default() }), 200);
    assert!(key(RelevanceInput { age_secs: 86_400, ..Default::default() }) < 200);
    assert_eq!(
        key(RelevanceInput { age_secs: 86_400, ..Default::default() }),
        key(RelevanceInput { age_secs: 2 * 86_400 - 1, ..Default::default() })
    );
}

#[test]
fn semantic_none_and_zero_are_the_same() {
    let base = RelevanceInput {
        text_score: Some(3.0),
        best_text_score: 10.0,
        distance_m: Some(200),
        radius_m: 1_000,
        age_secs: 86_400,
        semantic: None,
    };
    assert_eq!(key(base), key(RelevanceInput { semantic: Some(0), ..base }));
    assert_eq!(key(base), key(RelevanceInput { semantic: Some(-5), ..base }));
    assert_eq!(key(base) + 1000, key(RelevanceInput { semantic: Some(5_000), ..base }));
}

fn matched(id: &str, relevance: Option<i64>) -> Matched {
    let mut payload = payload(&["clothing"]);
    payload.intent_id = id.to_string();
    Matched {
        item: BrowseItem::from_payload(&payload, 1_000),
        areas: Vec::new(),
        verdict: Verdict::Match { variant_ids: Vec::new(), sort_amount: None },
        relevance,
    }
}

#[test]
fn relevance_pages_continue_without_repeating() {
    let matched =
        vec![matched("int_a", Some(900)), matched("int_b", Some(700)), matched("int_c", Some(500))];
    let query = |cursor| BrowseQuery {
        sort: BrowseSort::Relevance,
        page: PageRequest { size: Some(1), cursor },
        ..BrowseQuery::default()
    };
    let first = page(&query(None), &matched);
    assert_eq!(first.ids, ["int_a"]);
    let second = page(&query(first.next_cursor.clone()), &matched);
    assert_eq!(second.ids, ["int_b"]);
    let third = page(&query(second.next_cursor.clone()), &matched);
    assert_eq!(third.ids, ["int_c"]);
    assert!(third.next_cursor.is_none());
    let _ = AreaMatch::Remote;
}
