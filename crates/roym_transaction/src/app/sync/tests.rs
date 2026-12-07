use syneroym_roym_core::{
    conversation::Direction,
    progress::{AgreementProgressPayload, AgreementState, FormedAs},
};

use crate::app::{
    AGREEMENT_PROGRESS, CARDS, CardRow,
    cards::{claim_card_record, insert_card_once, store_verified_card},
    decide::{SnapshotRow, snapshot_id},
    ensure_collections, get_row, put_row,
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
async fn card_claim_and_card_write_semantics() {
    let f = fixture();
    let now = f.host.now();
    ensure_collections(&f.host).await.unwrap();

    let first_claim_repeat =
        claim_card_record(&f.host, "conv_1", "rec_1", "msg_1", false, false).await.unwrap();
    assert!(!first_claim_repeat);

    // Concurrent sync filing the exact same message_id after the domain record
    // was stored sees already_held = true, and still gets repeat = false.
    let same_msg_repeat =
        claim_card_record(&f.host, "conv_1", "rec_1", "msg_1", false, true).await.unwrap();
    assert!(!same_msg_repeat);

    // A different message_id for the same record_id gets repeat = true.
    let other_msg_repeat =
        claim_card_record(&f.host, "conv_1", "rec_1", "msg_2", false, true).await.unwrap();
    assert!(other_msg_repeat);

    // Own outgoing card with already_held = true still claims an unclaimed record
    // as primary (since the node created the domain record before sending).
    let own_msg_repeat =
        claim_card_record(&f.host, "conv_1", "rec_own", "msg_own", true, true).await.unwrap();
    assert!(!own_msg_repeat);

    // An incoming card with already_held = true and no claim row (such as a
    // record restored from backup) is treated as a repeat.
    let restored_msg_repeat =
        claim_card_record(&f.host, "conv_1", "rec_restored", "msg_restored", false, true)
            .await
            .unwrap();
    assert!(restored_msg_repeat);

    // store_verified_card never overwrites an existing verified CardRow.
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
    store_verified_card(&f.host, &first_card).await.unwrap();

    let mut overwrite_attempt = first_card.clone();
    overwrite_attempt.repeat = true;
    store_verified_card(&f.host, &overwrite_attempt).await.unwrap();

    let stored: CardRow = get_row(&f.host, CARDS, "msg_1").await.unwrap().unwrap();
    assert!(!stored.repeat, "store_verified_card must never overwrite a verified CardRow");

    // insert_card_once must never overwrite an existing verified CardRow with a
    // refusal.
    let mut late_refusal = first_card.clone();
    late_refusal.verified = false;
    late_refusal.reason = Some("late refusal".to_string());
    insert_card_once(&f.host, &late_refusal).await.unwrap();

    let still_verified: CardRow = get_row(&f.host, CARDS, "msg_1").await.unwrap().unwrap();
    assert!(still_verified.verified, "insert_card_once must not overwrite a verified row");
    assert!(still_verified.reason.is_none());

    // An earlier refused row can be replaced by a verified filing of the same
    // message_id.
    let mut refused_first = first_card.clone();
    refused_first.message_id = "msg_refused_then_ok".to_string();
    refused_first.verified = false;
    refused_first.reason = Some("raced check".to_string());
    insert_card_once(&f.host, &refused_first).await.unwrap();

    let mut verified_retry = first_card;
    verified_retry.message_id = "msg_refused_then_ok".to_string();
    verified_retry.verified = true;
    verified_retry.reason = None;
    store_verified_card(&f.host, &verified_retry).await.unwrap();

    let upgraded: CardRow = get_row(&f.host, CARDS, "msg_refused_then_ok").await.unwrap().unwrap();
    assert!(upgraded.verified, "store_verified_card must replace an unverified row");
    assert!(upgraded.reason.is_none());
}
