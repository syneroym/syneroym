use syneroym_app_host::types::invocation::CallerOrigin;
use syneroym_roym_core::{
    membership::MembershipEvidence, method::membership::AuthoritySettings, testing::TestHost,
};

use crate::app::{SETTINGS, SETTINGS_KEY, tests::assert_no_outbound};

fn host() -> TestHost {
    let host = TestHost::default();
    host.set_caller_origin(CallerOrigin::Internal);
    let settings = AuthoritySettings {
        name: "Guild".to_string(),
        rules: String::new(),
        area: Vec::new(),
        categories: vec!["plumbing".to_string()],
        support_contact: String::new(),
        dispute_path: String::new(),
    };
    host.set_storage_row(SETTINGS, SETTINGS_KEY, &settings);
    host
}

use super::*;

fn row(member: &str, updated_at_secs: u64, evidence: MembershipEvidence) -> StatusRow {
    let empty = evidence.credentials.is_empty()
        && evidence.revocations.is_empty()
        && evidence.decisions.is_empty();
    StatusRow {
        member_did: member.to_string(),
        evidence,
        updated_at_secs,
        empty_since_secs: empty.then_some(updated_at_secs),
    }
}

#[tokio::test]
async fn change_read_orders_by_time_then_member_and_continues_inside_one_second() {
    let host = host();
    let base = clock::now_secs() - 10;
    host.set_storage_row(
        STATUS,
        "did:key:zB",
        &row("did:key:zB", base + 1, MembershipEvidence::default()),
    );
    host.set_storage_row(
        STATUS,
        "did:key:zA",
        &row("did:key:zA", base + 1, MembershipEvidence::default()),
    );
    host.set_storage_row(
        STATUS,
        "did:key:zC",
        &row("did:key:zC", base + 2, MembershipEvidence::default()),
    );

    let first = changes(
        &host,
        MembershipChangesInput { since_secs: base, after_member: None, limit: Some(2) },
    )
    .await
    .unwrap();
    let names: Vec<&str> = first.members.iter().map(|m| m.member_did.as_str()).collect();
    assert_eq!(names, ["did:key:zA", "did:key:zB"]);
    let next = first.next.expect("more rows");
    assert_eq!(next.since_secs, base + 1);
    assert_eq!(next.after_member.as_deref(), Some("did:key:zB"));

    let second = changes(
        &host,
        MembershipChangesInput {
            since_secs: next.since_secs,
            after_member: next.after_member,
            limit: Some(2),
        },
    )
    .await
    .unwrap();
    let names: Vec<&str> = second.members.iter().map(|m| m.member_did.as_str()).collect();
    assert_eq!(names, ["did:key:zC"]);
    assert!(second.next.is_none());
    assert_no_outbound(&host);
}

#[tokio::test]
async fn full_read_walks_member_order_and_returns_empty_rows() {
    let host = host();
    let base = clock::now_secs() - 10;
    host.set_storage_row(
        STATUS,
        "did:key:zB",
        &row("did:key:zB", base, MembershipEvidence::default()),
    );
    host.set_storage_row(
        STATUS,
        "did:key:zA",
        &row("did:key:zA", base, MembershipEvidence::default()),
    );

    let out =
        changes(&host, MembershipChangesInput { since_secs: 0, after_member: None, limit: None })
            .await
            .unwrap();
    let names: Vec<&str> = out.members.iter().map(|m| m.member_did.as_str()).collect();
    assert_eq!(names, ["did:key:zA", "did:key:zB"]);
    assert!(out.members.iter().all(|m| m.evidence == MembershipEvidence::default()));
    assert_no_outbound(&host);
}

#[tokio::test]
async fn reload_is_true_for_an_old_cursor_and_empty_old_rows_are_pruned() {
    let host = host();
    let old = clock::now_secs() - RELOAD_AGE_SECS - 10;
    host.set_storage_row(
        STATUS,
        "did:key:zOld",
        &row("did:key:zOld", old, MembershipEvidence::default()),
    );
    let out =
        changes(&host, MembershipChangesInput { since_secs: old, after_member: None, limit: None })
            .await
            .unwrap();
    assert!(out.reload);
    assert!(host.stored_rows(STATUS).is_empty(), "old empty rows are pruned");
    assert_no_outbound(&host);
}

#[tokio::test]
async fn a_large_page_is_cut_before_512_kib() {
    let host = host();
    let base = clock::now_secs() - 10;
    let evidence =
        MembershipEvidence { credentials: vec!["x".repeat(60_000)], ..Default::default() };
    for i in 0..20 {
        let did = format!("did:key:z{i:02}");
        host.set_storage_row(STATUS, &did, &row(&did, base + i as u64, evidence.clone()));
    }
    let out =
        changes(&host, MembershipChangesInput { since_secs: 0, after_member: None, limit: None })
            .await
            .unwrap();
    assert!(out.members.len() < 20);
    assert!(out.next.is_some());
    assert!(serialized_len(&out) <= PAGE_MAX_BYTES);
    assert_no_outbound(&host);
}

#[tokio::test]
async fn case_one_hundred_members_is_one_page() {
    let host = host();
    let base = clock::now_secs() - 10;
    for i in 0..105 {
        let did = format!("did:key:z{i:03}");
        let status = row(&did, base, MembershipEvidence::default());
        host.set_storage_row(STATUS, &did, &status);
    }
    let out =
        changes(&host, MembershipChangesInput { since_secs: 0, after_member: None, limit: None })
            .await
            .unwrap();
    assert_eq!(out.members.len(), 100);
    assert!(out.next.is_some());
    assert_no_outbound(&host);
}

#[tokio::test]
async fn old_non_empty_rows_are_not_read_or_pruned() {
    let host = host();
    let old = clock::now_secs() - RELOAD_AGE_SECS - 10;
    let evidence = MembershipEvidence { credentials: vec!["{}".to_string()], ..Default::default() };
    for i in 0..150 {
        let did = format!("did:key:zNonEmpty{i:03}");
        host.set_storage_row(STATUS, &did, &row(&did, old, evidence.clone()));
    }
    for i in 0..101 {
        let did = format!("did:key:zEmpty{i:03}");
        host.set_storage_row(STATUS, &did, &row(&did, old, MembershipEvidence::default()));
    }
    let out = changes(
        &host,
        MembershipChangesInput { since_secs: old, after_member: None, limit: Some(1) },
    )
    .await
    .unwrap();
    assert_eq!(out.members.len(), 1);
    let remaining = host.stored_rows(STATUS);
    assert_eq!(remaining.len(), 150 + 1, "at most 100 old empty rows are deleted");
    assert!(
        host.queries().iter().any(|(collection, opts)| {
            collection == STATUS
                && opts.limit == Some(100)
                && opts.filter.as_deref().is_some_and(|f| {
                    f.contains("empty_since_secs") && !f.contains("updated_at_secs")
                })
        }),
        "the prune must query only empty rows with a bounded page"
    );
    assert_no_outbound(&host);
}
