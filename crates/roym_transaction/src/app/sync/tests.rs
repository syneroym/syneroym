use syneroym_roym_core::{
    conversation::Direction,
    progress::{AgreementProgressPayload, AgreementState, FormedAs},
};

use crate::app::{
    AGREEMENT_PROGRESS, CARDS, CardRow, claim_card_record,
    decide::{SnapshotRow, snapshot_id},
    ensure_collections, get_row, put_card, put_row,
    sync::receipts::check_progress_fork,
    tests::fixture,
};

#[tokio::test]
async fn test_progress_fork_detection() {
    let f = fixture();
    let now = f.host.now();
    let agr_id = "rec_quote_1";
    let snap_key = snapshot_id(agr_id, 1);

    let initial_payload = AgreementProgressPayload {
        agreement: agr_id.to_string(),
        conversation: "conv_1".to_string(),
        seq: 1,
        counterparty_did: "did:key:cp".to_string(),
        quote_author_did: f.master_did.clone(),
        state: AgreementState::Agreed,
        state_reason: None,
        formed_as: FormedAs::Quote,
        cancel_reason: None,
        commitments: vec![],
    };

    let outcome1 = check_progress_fork(
        &f.host,
        &initial_payload,
        &snap_key,
        "rec_snap_orig",
        "{\"envelope\":\"orig\"}",
        now,
    )
    .await
    .unwrap();
    assert_eq!(outcome1, None);

    let orig_row = SnapshotRow {
        seq: 1,
        agreement: agr_id.to_string(),
        conversation: "conv_1".to_string(),
        snapshot: initial_payload.clone(),
        envelope: "{\"envelope\":\"orig\"}".to_string(),
        record_id: "rec_snap_orig".to_string(),
        message_id: Some("msg_1".to_string()),
        stored_at_secs: now,
    };
    put_row(&f.host, AGREEMENT_PROGRESS, &snap_key, &orig_row).await.unwrap();

    let outcome2 = check_progress_fork(
        &f.host,
        &initial_payload,
        &snap_key,
        "rec_snap_orig",
        "{\"envelope\":\"orig\"}",
        now,
    )
    .await
    .unwrap();
    assert_eq!(outcome2, None);

    let conflicting_payload = initial_payload.clone();
    let outcome3 = check_progress_fork(
        &f.host,
        &conflicting_payload,
        &snap_key,
        "rec_snap_forked",
        "{\"envelope\":\"forked\"}",
        now,
    )
    .await
    .unwrap();
    assert_eq!(outcome3, Some("progress-fork".to_string()));

    let fork_key = format!("fork:{}:1:rec_snap_forked", agr_id);
    let fork_row: Option<SnapshotRow> =
        crate::app::get_row(&f.host, AGREEMENT_PROGRESS, &fork_key).await.unwrap();
    assert!(fork_row.is_some(), "fork row must be stored");
    let fr = fork_row.unwrap();
    assert_eq!(fr.record_id, "rec_snap_forked");

    let stored_orig: Option<SnapshotRow> =
        get_row(&f.host, AGREEMENT_PROGRESS, &snap_key).await.unwrap();
    assert_eq!(stored_orig.unwrap().record_id, "rec_snap_orig");
}

#[tokio::test]
async fn put_card_does_not_overwrite_existing_card_and_claim_is_idempotent() {
    let f = fixture();
    let now = f.host.now();
    ensure_collections(&f.host).await.unwrap();

    let first_claim_repeat =
        claim_card_record(&f.host, "conv_1", "rec_1", "msg_1", Direction::Incoming, false)
            .await
            .unwrap();
    assert!(!first_claim_repeat);

    // Concurrent sync filing the exact same message_id after the domain record
    // was stored sees already_held = true, and still gets repeat = false.
    let same_msg_repeat =
        claim_card_record(&f.host, "conv_1", "rec_1", "msg_1", Direction::Incoming, true)
            .await
            .unwrap();
    assert!(!same_msg_repeat);

    // A different message_id for the same record_id gets repeat = true.
    let other_msg_repeat =
        claim_card_record(&f.host, "conv_1", "rec_1", "msg_2", Direction::Incoming, true)
            .await
            .unwrap();
    assert!(other_msg_repeat);

    // put_card writes once and never overwrites an existing CardRow.
    let first_card = CardRow {
        message_id: "msg_1".to_string(),
        conversation: "conv_1".to_string(),
        direction: Direction::Incoming,
        sender_timestamp_ms: (now * 1000) as i64,
        card_type: "deal-decline".to_string(),
        version: 1,
        known: true,
        verified: true,
        expired: false,
        repeat: false,
        reason: None,
        issuer: None,
        record_id: Some("rec_1".to_string()),
        revocation_status: None,
        data: None,
        stored_at_secs: now,
        declined: None,
        deal_state: None,
        version_count: None,
        agreement_payee: None,
        agreement_payment_methods: Vec::new(),
    };
    put_card(&f.host, &first_card).await.unwrap();

    let mut overwrite_attempt = first_card.clone();
    overwrite_attempt.repeat = true;
    put_card(&f.host, &overwrite_attempt).await.unwrap();

    let stored: CardRow = get_row(&f.host, CARDS, "msg_1").await.unwrap().unwrap();
    assert!(!stored.repeat, "put_card must never overwrite an existing CardRow");
}
