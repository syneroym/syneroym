use serde_json::{json, to_string};

use super::*;

fn row(record_id: &str, issued_at_secs: u64, supersedes: Option<&str>) -> IssuedRecordRow {
    let envelope = Envelope {
        envelope_version: 1,
        version: 1,
        record_type: record::RECORD_MEMBERSHIP_CREDENTIAL.to_string(),
        issuer: "did:key:zIssuer".to_string(),
        subject: "did:key:zMember".to_string(),
        issued_at_secs,
        expires_at_secs: None,
        supersedes: supersedes.map(str::to_string),
        payload: json!({}),
        delegation: None,
        signature: String::new(),
    };
    IssuedRecordRow {
        record_id: record_id.to_string(),
        member_did: "did:key:zMember".to_string(),
        about: String::new(),
        issued_at_secs,
        until_secs: None,
        is_membership_scope: false,
        envelope: to_string(&envelope).unwrap(),
    }
}

#[test]
fn same_second_supersedes_chain_picks_the_latest_credential() {
    let rows = vec![
        row("rec_a", 10, None),
        row("rec_z", 10, Some("rec_a")),
        row("rec_m", 10, Some("rec_z")),
    ];
    assert_eq!(current_credential_id_from_rows(&rows).as_deref(), Some("rec_m"));
}
