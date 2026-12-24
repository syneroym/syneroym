use syneroym_roym_core::browse::{AreaMatch, BrowseOutput, BrowseQuery, BrowseResult};

use crate::{LocalPart, merge::build_order};

fn result(intent_id: &str, record_id: &str, issued_at_secs: u64) -> BrowseResult {
    BrowseResult {
        intent_id: intent_id.to_string(),
        record_id: record_id.to_string(),
        envelope: format!("env-{record_id}"),
        issued_at_secs,
        variant_ids: Vec::new(),
        area_match: AreaMatch::NotQueried,
        thumb: None,
        sources: Vec::new(),
    }
}

fn page(results: Vec<BrowseResult>) -> BrowseOutput {
    BrowseOutput { results, ..Default::default() }
}

#[test]
fn round_robin_across_eight_sources_with_the_local_part_first() {
    let remote_pages: Vec<(String, BrowseOutput)> = (0..8)
        .map(|s| {
            (
                format!("did:key:s{s}"),
                page(vec![
                    result(&format!("int_{s}_b"), &format!("rec_{s}_b"), 100),
                    result(&format!("int_{s}_a"), &format!("rec_{s}_a"), 100),
                ]),
            )
        })
        .collect();
    let local = LocalPart {
        source: "did:key:zzz_local".to_string(),
        output: page(vec![result("int_local", "rec_local", 50)]),
    };
    let groups = build_order(Some(&local), &remote_pages);
    let ids: Vec<&str> = groups.iter().map(|g| g.intent_id.as_str()).collect();
    assert_eq!(ids[0], "int_local");
    assert_eq!(ids.len(), 17);
    // After the local part, remote sources take turns in address order; within
    // one source each page keeps its own order.
    assert_eq!(ids[1], "int_0_b");
    assert_eq!(ids[2], "int_1_b");
    assert_eq!(ids[8], "int_7_b");
    assert_eq!(ids[9], "int_0_a");
}

#[test]
fn a_remote_page_keeps_its_own_sort_order() {
    let remote_pages = vec![(
        "did:key:sA".to_string(),
        page(vec![
            result("int_cheap", "rec_c", 100),
            result("int_dear", "rec_a", 300),
            result("int_mid", "rec_b", 200),
        ]),
    )];
    let groups = build_order(None, &remote_pages);
    let ids: Vec<&str> = groups.iter().map(|g| g.intent_id.as_str()).collect();
    assert_eq!(ids, vec!["int_cheap", "int_dear", "int_mid"]);
}

#[test]
fn duplicates_across_sources_are_one_group_before_verification_with_the_newest_version() {
    let remote_pages = vec![
        ("did:key:sA".to_string(), page(vec![result("int_shared", "rec_old", 100)])),
        ("did:key:sB".to_string(), page(vec![result("int_shared", "rec_new", 200)])),
    ];
    let groups = build_order(None, &remote_pages);
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].intent_id, "int_shared");
    assert_eq!(groups[0].occurrences.len(), 2);
    assert_eq!(groups[0].occurrences[0].result.record_id, "rec_new");
    assert_eq!(groups[0].occurrences[1].result.record_id, "rec_old");
}

#[test]
fn a_source_keeps_only_its_newest_version_of_one_offering() {
    let remote_pages = vec![(
        "did:key:sA".to_string(),
        page(vec![result("int_one", "rec_v1", 100), result("int_one", "rec_v2", 200)]),
    )];
    let groups = build_order(None, &remote_pages);
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].occurrences.len(), 1);
    assert_eq!(groups[0].occurrences[0].result.record_id, "rec_v2");
}

#[test]
fn the_local_part_keeps_its_own_order() {
    let local = LocalPart {
        source: "did:key:local".to_string(),
        output: page(vec![result("int_b", "rec_b", 10), result("int_a", "rec_a", 20)]),
    };
    let groups = build_order(Some(&local), &[]);
    let ids: Vec<&str> = groups.iter().map(|g| g.intent_id.as_str()).collect();
    assert_eq!(ids, vec!["int_b", "int_a"]);
}

#[test]
fn an_empty_input_gives_no_groups() {
    assert!(build_order(None, &[]).is_empty());
}

#[test]
fn query_default_is_usable() {
    assert_eq!(BrowseQuery::default(), BrowseQuery::default());
}

#[test]
fn two_relevance_pages_merge_round_robin_and_keep_each_order() {
    let remote_pages = vec![
        (
            "did:key:sA".to_string(),
            page(vec![result("int_a1", "rec_a1", 100), result("int_a2", "rec_a2", 100)]),
        ),
        (
            "did:key:sB".to_string(),
            page(vec![result("int_b1", "rec_b1", 100), result("int_b2", "rec_b2", 100)]),
        ),
    ];
    let groups = build_order(None, &remote_pages);
    let ids: Vec<&str> = groups.iter().map(|g| g.intent_id.as_str()).collect();
    assert_eq!(ids, vec!["int_a1", "int_b1", "int_a2", "int_b2"]);
}
