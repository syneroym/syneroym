use crate::browse::{AreaMatch, BrowseResult, FriendResults, merge_parts};

const OWN: &str = "did:key:zOwn";
const BOB: &str = "did:key:zBob";
const CARA: &str = "did:key:zCara";

fn result(intent_id: &str) -> BrowseResult {
    BrowseResult {
        intent_id: intent_id.to_string(),
        record_id: format!("rec_{intent_id}"),
        envelope: format!("env_{intent_id}"),
        issued_at_secs: 10,
        variant_ids: vec!["v1".to_string()],
        area_match: AreaMatch::NotQueried,
        thumb: None,
        sources: Vec::new(),
    }
}

fn friend(address: &str, results: Vec<BrowseResult>) -> FriendResults {
    FriendResults { address: address.to_string(), results }
}

fn listed(results: &[BrowseResult]) -> Vec<(&str, Vec<&str>)> {
    results
        .iter()
        .map(|r| (r.intent_id.as_str(), r.sources.iter().map(String::as_str).collect()))
        .collect()
}

#[test]
fn own_results_come_first_and_then_the_friends_in_turn() {
    let merged = merge_parts(
        vec![result("own_1"), result("own_2")],
        OWN,
        vec![
            friend(BOB, vec![result("bob_1"), result("bob_2"), result("bob_3")]),
            friend(CARA, vec![result("cara_1")]),
        ],
    );
    assert_eq!(
        listed(&merged),
        vec![
            ("own_1", vec![]),
            ("own_2", vec![]),
            ("bob_1", vec![BOB]),
            ("cara_1", vec![CARA]),
            ("bob_2", vec![BOB]),
            ("bob_3", vec![BOB]),
        ]
    );
}

#[test]
fn one_record_held_twice_is_listed_once_with_both_names() {
    let merged = merge_parts(
        vec![result("a")],
        OWN,
        vec![
            friend(BOB, vec![result("a"), result("b")]),
            friend(CARA, vec![result("b"), result("b")]),
        ],
    );
    // Cara's copy of "b" comes first: it is in the first round, Bob's in the
    // second.
    assert_eq!(listed(&merged), vec![("a", vec![OWN, BOB]), ("b", vec![CARA, BOB])]);
}

#[test]
fn a_copy_that_differs_in_anything_signed_stays_on_its_own() {
    let other_envelope = BrowseResult { envelope: "other".to_string(), ..result("a") };
    let other_time = BrowseResult { issued_at_secs: 11, ..result("a") };
    let other_variants = BrowseResult { variant_ids: Vec::new(), ..result("a") };
    let other_version = BrowseResult { record_id: "rec_a_2".to_string(), ..result("a") };
    let merged = merge_parts(
        vec![result("a")],
        OWN,
        vec![friend(BOB, vec![other_envelope, other_time, other_variants, other_version])],
    );
    assert_eq!(merged.len(), 5);
    assert!(merged[0].sources.is_empty());
}
