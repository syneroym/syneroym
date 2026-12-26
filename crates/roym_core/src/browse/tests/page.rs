use super::payload;
use crate::{
    browse::{
        AreaMatch, AttributeFacet, BrowseItem, BrowseOutput, BrowseQuery, BrowseResult, BrowseSort,
        FacetCount, Facets, MAX_ANSWER_BYTES, Matched, PageCap, PageRequest, PagedResult,
        ResultThumb, SkippedCurrency, ThumbSource, Truncated, Verdict, fill_exchange_page,
        fill_page, page,
    },
    membership::{
        MAX_EVIDENCE_CREDENTIALS, MAX_EVIDENCE_DECISIONS, MembershipEvidence, MembershipPair,
    },
};

fn matched(id: &str, issued_at_secs: u64, amount: Option<i64>) -> Matched {
    let mut payload = payload(&["clothing"]);
    payload.intent_id = id.to_string();
    Matched {
        item: BrowseItem::from_payload(&payload, issued_at_secs),
        areas: Vec::new(),
        verdict: Verdict::Match { variant_ids: Vec::new(), sort_amount: amount },
        relevance: None,
    }
}

fn query(sort: BrowseSort, size: u32, cursor: Option<String>) -> BrowseQuery {
    BrowseQuery { sort, page: PageRequest { size: Some(size), cursor }, ..BrowseQuery::default() }
}

fn browse_result(id: &str, envelope_bytes: usize) -> BrowseResult {
    BrowseResult {
        intent_id: id.to_string(),
        record_id: format!("rec_{id}"),
        envelope: "x".repeat(envelope_bytes),
        issued_at_secs: 1,
        variant_ids: Vec::new(),
        area_match: AreaMatch::NotQueried,
        thumb: None,
        sources: Vec::new(),
    }
}

fn empty_output() -> BrowseOutput {
    BrowseOutput {
        results: Vec::new(),
        facets: Facets::default(),
        memberships: Vec::new(),
        next_cursor: None,
        truncated: Truncated::default(),
        skipped_currency: SkippedCurrency::default(),
        answered_at_secs: 0,
        ..Default::default()
    }
}

fn ids(matched: &[Matched]) -> Vec<String> {
    matched.iter().map(|matched| matched.item.intent_id.clone()).collect()
}

#[test]
fn newest_then_id_is_a_total_order() {
    let matched =
        vec![matched("int_b", 10, None), matched("int_a", 10, None), matched("int_c", 9, None)];
    let selection = page(&query(BrowseSort::Newest, 50, None), &matched);
    assert_eq!(selection.ids, ["int_a", "int_b", "int_c"]);
    assert!(selection.next_cursor.is_none());
}

#[test]
fn price_sort_uses_the_lowest_matching_amount() {
    let matched = vec![
        matched("int_high", 1, Some(500)),
        matched("int_low", 1, Some(300)),
        matched("int_none", 1, None),
    ];
    let selection = page(&query(BrowseSort::PriceAsc, 50, None), &matched);
    assert_eq!(selection.ids, ["int_low", "int_high", "int_none"]);
    let selection = page(&query(BrowseSort::PriceDesc, 50, None), &matched);
    assert_eq!(selection.ids, ["int_high", "int_low", "int_none"]);
}

#[test]
fn a_page_of_more_than_the_size_sets_a_cursor() {
    let matched =
        vec![matched("int_a", 3, None), matched("int_b", 2, None), matched("int_c", 1, None)];
    let selection = page(&query(BrowseSort::Newest, 2, None), &matched);
    assert_eq!(selection.ids, ["int_a", "int_b"]);
    assert_eq!(selection.cursors.len(), 2);
    assert_eq!(selection.next_cursor, selection.cursors.last().cloned());
}

#[test]
fn a_page_at_the_end_has_no_cursor() {
    let matched = vec![matched("int_a", 1, None)];
    let selection = page(&query(BrowseSort::Newest, 2, None), &matched);
    assert_eq!(selection.ids, ["int_a"]);
    assert!(selection.next_cursor.is_none());
}

#[test]
fn walking_every_page_with_a_byte_cut_shows_each_id_once() {
    let matched: Vec<Matched> =
        (0..10).map(|i| matched(&format!("int_{i:02}"), 100 - i, None)).collect();
    let expected = ids(&matched);

    let mut cursor = None;
    let mut seen = Vec::new();
    loop {
        let selection = page(&query(BrowseSort::Newest, 20, cursor.clone()), &matched);
        let results: Vec<PagedResult> = selection
            .ids
            .iter()
            .zip(selection.cursors.iter())
            .map(|(id, cursor)| PagedResult {
                result: browse_result(id, 150_000),
                cursor: cursor.clone(),
            })
            .collect();
        let filled = fill_page(empty_output(), results, selection.next_cursor.clone());
        seen.extend(filled.results.iter().map(|result| result.intent_id.clone()));
        match filled.next_cursor {
            Some(next) => cursor = Some(next),
            None => break,
        }
    }
    assert_eq!(seen, expected);
}

#[test]
fn a_page_ends_before_the_result_that_passes_the_cap() {
    let paged = vec![
        PagedResult {
            result: browse_result("int_a", 500_000),
            cursor: "newest.2.int_a".to_string(),
        },
        PagedResult {
            result: browse_result("int_b", 500_000),
            cursor: "newest.1.int_b".to_string(),
        },
    ];
    let filled = fill_page(empty_output(), paged, Some("newest.1.int_b".to_string()));
    assert_eq!(filled.results.len(), 1);
    assert_eq!(filled.results[0].intent_id, "int_a");
    assert_eq!(filled.next_cursor.as_deref(), Some("newest.2.int_a"));
}

#[test]
fn the_largest_result_always_fits_one_page() {
    let mut output = empty_output();
    output.facets = Facets {
        categories: (0..32)
            .map(|i| FacetCount { code: format!("category-{i}"), count: 1 })
            .collect(),
        attributes: (0..16)
            .map(|i| AttributeFacet {
                code: format!("attribute-{i}"),
                values: (0..32)
                    .map(|j| FacetCount { code: format!("value-{j}"), count: 1 })
                    .collect(),
            })
            .collect(),
    };
    output.memberships.push(MembershipPair {
        member_did: "did:key:zMember".to_string(),
        issuer_did: "did:key:zIssuer".to_string(),
        evidence: MembershipEvidence {
            credentials: (0..MAX_EVIDENCE_CREDENTIALS).map(|i| "c".repeat(8_000 + i)).collect(),
            revocations: (0..MAX_EVIDENCE_CREDENTIALS).map(|i| "r".repeat(4_000 + i)).collect(),
            decisions: (0..MAX_EVIDENCE_DECISIONS).map(|i| "d".repeat(2_000 + i)).collect(),
        },
    });
    let mut result = browse_result("int_large", 64 * 1024);
    result.thumb = Some(ResultThumb {
        hash: "a".repeat(64),
        source: ThumbSource::Shop,
        data: Some("A".repeat(44_000)),
    });
    let paged = vec![PagedResult { result, cursor: "newest.1.int_large".to_string() }];
    let filled = fill_page(output, paged, None);
    assert_eq!(filled.results.len(), 1);
    assert!(filled.next_cursor.is_none());
    let bytes = serde_json::to_vec(&filled).unwrap().len();
    assert!(bytes <= MAX_ANSWER_BYTES, "the largest page is {bytes} bytes");
}

fn pair(member: &str, issuer: &str, credential_bytes: usize) -> MembershipPair {
    MembershipPair {
        member_did: member.to_string(),
        issuer_did: issuer.to_string(),
        evidence: MembershipEvidence {
            credentials: vec!["c".repeat(credential_bytes)],
            ..Default::default()
        },
    }
}

fn paged_result(id: &str) -> PagedResult {
    PagedResult { result: browse_result(id, 100), cursor: format!("newest.1.{id}") }
}

#[test]
fn fill_exchange_page_adds_each_members_pair_once() {
    let member = "did:key:zMember";
    let issuer = "did:key:zIssuer";
    let items = vec![
        (paged_result("int_a"), vec![pair(member, issuer, 100)]),
        (paged_result("int_b"), vec![pair(member, issuer, 100)]),
        (paged_result("int_c"), vec![pair("did:key:zOther", issuer, 100)]),
    ];
    let filled = fill_exchange_page(empty_output(), items, None, PageCap::ANSWER);
    assert_eq!(filled.results.len(), 3);
    assert_eq!(filled.memberships.len(), 2);
    assert_eq!(filled.memberships[0].member_did, member);
    assert_eq!(filled.memberships[1].member_did, "did:key:zOther");
}

#[test]
fn fill_exchange_page_counts_a_new_pair_against_the_cap_and_drops_it_with_its_result() {
    let big = 900_000;
    let items = vec![
        (paged_result("int_a"), vec![pair("did:key:zA", "did:key:zI", 100)]),
        (paged_result("int_b"), vec![pair("did:key:zB", "did:key:zI", 100)]),
        (paged_result("int_c"), vec![pair("did:key:zC", "did:key:zI", big)]),
        (paged_result("int_d"), vec![pair("did:key:zD", "did:key:zI", 100)]),
    ];
    let filled = fill_exchange_page(empty_output(), items, None, PageCap::ANSWER);
    let ids: Vec<&str> = filled.results.iter().map(|r| r.intent_id.as_str()).collect();
    assert!(!ids.contains(&"int_c"));
    assert_eq!(filled.memberships.len(), 2);
    assert_eq!(filled.next_cursor.as_deref(), Some("newest.1.int_b"));
}

#[test]
fn fill_exchange_page_keeps_every_authoritys_pair_for_one_member() {
    let member = "did:key:zMember";
    let items = vec![
        (
            paged_result("int_a"),
            vec![pair(member, "did:key:zFirst", 100), pair(member, "did:key:zSecond", 100)],
        ),
        (paged_result("int_b"), vec![pair(member, "did:key:zSecond", 100)]),
    ];
    let filled = fill_exchange_page(empty_output(), items, None, PageCap::ANSWER);
    let issuers: Vec<&str> = filled.memberships.iter().map(|p| p.issuer_did.as_str()).collect();
    assert_eq!(issuers, ["did:key:zFirst", "did:key:zSecond"]);
}
