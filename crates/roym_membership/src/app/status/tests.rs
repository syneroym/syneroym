use syneroym_app_host::types::invocation::CallerOrigin;
use syneroym_roym_core::testing::TestHost;

use super::*;
use crate::app::tests::assert_no_outbound;

fn seeded(host: &TestHost) {
    host.set_caller_origin(CallerOrigin::Internal);
    host.set_now(clock::now_secs());
}

fn issued_row(record_id: &str, member_did: &str) -> IssuedRecordRow {
    IssuedRecordRow {
        record_id: record_id.to_string(),
        member_did: member_did.to_string(),
        about: String::new(),
        issued_at_secs: 100,
        until_secs: None,
        is_membership_scope: false,
        envelope: format!("env-{record_id}"),
    }
}

#[tokio::test]
async fn a_status_write_records_one_event_after_the_write() {
    let host = TestHost::default();
    seeded(&host);
    let member = "did:key:zMember";
    host.set_storage_row(CREDENTIALS, "rec_1", &issued_row("rec_1", member));
    status::rebuild_for(&host, member).await.unwrap();
    let events = host.events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, "membership.status");
    assert_eq!(events[0].subject, member);
    assert_no_outbound(&host);
}

#[tokio::test]
async fn an_unchanged_status_write_keeps_the_row_and_records_no_event() {
    let host = TestHost::default();
    seeded(&host);
    let member = "did:key:zMember";
    host.set_storage_row(CREDENTIALS, "rec_1", &issued_row("rec_1", member));
    status::rebuild_for(&host, member).await.unwrap();
    let first = host.stored_rows(STATUS);
    let before = host.events().len();
    status::rebuild_for(&host, member).await.unwrap();
    assert_eq!(host.stored_rows(STATUS), first);
    assert_eq!(host.events().len(), before);
    assert_no_outbound(&host);
}

#[tokio::test]
async fn empty_evidence_stays_as_a_row() {
    let host = TestHost::default();
    seeded(&host);
    let member = "did:key:zEmpty";
    status::rebuild_for(&host, member).await.unwrap();
    let rows = host.stored_rows(STATUS);
    assert_eq!(rows.len(), 1);
    let row: StatusRow = serde_json::from_slice(&rows[0].1).unwrap();
    assert_eq!(row.evidence, MembershipEvidence::default());
    assert!(row.empty_since_secs.is_some());
    assert_no_outbound(&host);
}

#[tokio::test]
async fn bulk_rebuild_records_one_event_with_no_subject() {
    let host = TestHost::default();
    seeded(&host);
    let member = "did:key:zMember";
    host.set_storage_row(CREDENTIALS, "rec_1", &issued_row("rec_1", member));
    assert_eq!(status::rebuild_all(&host).await.unwrap(), 1);
    let events = host.events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, "membership.status");
    assert_eq!(events[0].subject, "*");
    assert_no_outbound(&host);
}
