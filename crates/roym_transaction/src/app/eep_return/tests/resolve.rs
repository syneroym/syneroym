//! The resolve pass closes, reinstates and takes the issuer's card.

use super::*;

#[tokio::test]
async fn resolve_closes_after_the_fulfilment_and_writes_the_ledger_last() {
    let f = fixture();
    let now = f.host.now();
    let cp = Identity::generate().unwrap();
    let cp_did = substrate::derive_did_key(&cp.public_key());
    let row = writer_issuer(&f, &cp, now);
    store_agreement(&f.host, &row, &f.master, now).await;
    let calls = install_resolve_return(
        &f.host,
        Arc::clone(&f.master),
        &f.master_did,
        &cp_did,
        "rec_agreement_1",
        "r1",
        now,
    );

    // A close after the returned version's own expiry still signs v+1.
    let later = now + 10 * 24 * 60 * 60;
    eep_return::run(&f.host, "conv_1", &f.master_did, later).await;

    assert_eq!(calls.lock().unwrap().len(), 1);
    assert_eq!(calls.lock().unwrap()[0].0, ReturnOutcome::Close);
    assert_eq!(r1_state(&f.host).await, CommitmentState::Closed);
    assert_eq!(ledger_value(&f.host).await.as_deref(), Some("closed"));
    assert_eq!(eep_cards(&f.host), 1);

    // A second pass reads the ledger row and does nothing.
    eep_return::run(&f.host, "conv_1", &f.master_did, later).await;
    assert_eq!(calls.lock().unwrap().len(), 1);
    assert_eq!(eep_cards(&f.host), 1);
}

#[tokio::test]
async fn resolve_reinstates_an_unconfirmed_unclaimed_commitment() {
    let f = fixture();
    let now = f.host.now();
    let cp = Identity::generate().unwrap();
    let cp_did = substrate::derive_did_key(&cp.public_key());
    let mut row = writer_issuer(&f, &cp, now);
    row.commitments[1] = progress("g1", CommitmentState::EndedUnconfirmed, Some(false));
    store_agreement(&f.host, &row, &f.master, now).await;
    let calls = install_resolve_return(
        &f.host,
        Arc::clone(&f.master),
        &f.master_did,
        &cp_did,
        "rec_agreement_1",
        "r1",
        now,
    );

    eep_return::run(&f.host, "conv_1", &f.master_did, now).await;

    assert_eq!(calls.lock().unwrap()[0].0, ReturnOutcome::Reinstate);
    assert_eq!(r1_state(&f.host).await, CommitmentState::Reinstated);
    assert_eq!(ledger_value(&f.host).await.as_deref(), Some("reinstated"));
}

#[tokio::test]
async fn resolve_waits_while_an_issuer_given_commitment_is_open() {
    let f = fixture();
    let now = f.host.now();
    let cp = Identity::generate().unwrap();
    let mut row = writer_issuer(&f, &cp, now);
    row.commitments[1] = progress("g1", CommitmentState::Promised, None);
    store_agreement(&f.host, &row, &f.master, now).await;
    let calls = install_resolve_return(
        &f.host,
        Arc::clone(&f.master),
        &f.master_did,
        &substrate::derive_did_key(&cp.public_key()),
        "rec_agreement_1",
        "r1",
        now,
    );

    eep_return::run(&f.host, "conv_1", &f.master_did, now).await;

    assert!(calls.lock().unwrap().is_empty(), "the pass waits for G");
    assert_eq!(ledger_value(&f.host).await, None);
}

#[tokio::test]
async fn an_ended_unconfirmed_writer_issuer_still_signs_and_writes_ended() {
    let f = fixture();
    let now = f.host.now();
    let cp = Identity::generate().unwrap();
    let cp_did = substrate::derive_did_key(&cp.public_key());
    let mut row = writer_issuer(&f, &cp, now);
    row.commitments[0] = progress("r1", CommitmentState::EndedUnconfirmed, None);
    store_agreement(&f.host, &row, &f.master, now).await;
    let calls = install_resolve_return(
        &f.host,
        Arc::clone(&f.master),
        &f.master_did,
        &cp_did,
        "rec_agreement_1",
        "r1",
        now,
    );

    let later = now + 10 * 24 * 60 * 60;
    eep_return::run(&f.host, "conv_1", &f.master_did, later).await;

    assert_eq!(calls.lock().unwrap().len(), 1, "the version is still signed");
    assert_eq!(eep_cards(&f.host), 1);
    assert_eq!(r1_state(&f.host).await, CommitmentState::EndedUnconfirmed);
    assert_eq!(ledger_value(&f.host).await.as_deref(), Some("ended"));
}

#[tokio::test]
async fn a_counterparty_issuer_resolves_at_its_own_tick() {
    let f = fixture();
    let now = f.host.now();
    let author = Identity::generate().unwrap();
    let author_did = substrate::derive_did_key(&author.public_key());
    let row = agreement_row(
        &author_did,
        &f.master_did,
        vec![
            return_commitment(DealRole::QuoteAuthor, "eep_1"),
            service_commitment(DealRole::Counterparty),
        ],
        vec![
            progress("r1", CommitmentState::Promised, None),
            // The writer stopped before making G final; the last resort reads
            // it as ended-unconfirmed and unclaimed.
            progress("g1", CommitmentState::Promised, None),
        ],
        now,
    );
    store_agreement(&f.host, &row, &author, now).await;
    put_row(
        &f.host,
        LEDGER,
        &crate::app::ledger::confirmed_id("rec_agreement_1", "r1"),
        &LedgerRow {
            kind: LedgerKind::Confirmed,
            agreement: "rec_agreement_1".to_string(),
            state: None,
            quote_id: None,
            commitment_id: Some("r1".to_string()),
            reason: None,
            half: None,
            created_at_secs: now,
        },
    )
    .await
    .expect("confirmed row");
    let calls = install_resolve_return(
        &f.host,
        Arc::clone(&f.master),
        &f.master_did,
        &author_did,
        "rec_agreement_1",
        "r1",
        now,
    );

    // Before the track end plus grace, the counterparty waits.
    eep_return::run(&f.host, "conv_1", &f.master_did, now).await;
    assert!(calls.lock().unwrap().is_empty());

    // The eep-return's own track end with no window is agreed + 30 days, plus
    // the resolution and issuer-grace windows.
    let tick = now + 30 * 24 * 60 * 60 + 14 * 24 * 60 * 60;
    eep_return::run(&f.host, "conv_1", &f.master_did, tick).await;
    assert_eq!(calls.lock().unwrap()[0].0, ReturnOutcome::Reinstate);
    assert_eq!(ledger_value(&f.host).await.as_deref(), Some("reinstated"));
}

#[tokio::test]
async fn the_pass_takes_the_issuers_own_card_after_a_restore() {
    let f = fixture();
    let now = f.host.now();
    let cp = Identity::generate().unwrap();
    let cp_did = substrate::derive_did_key(&cp.public_key());
    let row = writer_issuer(&f, &cp, now);
    store_agreement(&f.host, &row, &f.master, now).await;
    let card_envelope = return_envelope(
        &f.master,
        &f.master_did,
        &cp_did,
        "rec_agreement_1",
        "r1",
        ReturnOutcome::Close,
        now,
    );
    store_own_card(&f.host, &card_envelope, now).await;
    let calls = install_resolve_return(
        &f.host,
        Arc::clone(&f.master),
        &f.master_did,
        &cp_did,
        "rec_agreement_1",
        "r1",
        now,
    );

    eep_return::run(&f.host, "conv_1", &f.master_did, now).await;

    assert_eq!(calls.lock().unwrap()[0].1.as_deref(), Some(card_envelope.as_str()));
    assert_eq!(r1_state(&f.host).await, CommitmentState::Closed);
    assert_eq!(ledger_value(&f.host).await.as_deref(), Some("closed"));
}

#[tokio::test]
async fn partial_redemption_issues_the_change_and_closes_the_return() {
    let f = fixture();
    let now = f.host.now();
    let cp = Identity::generate().unwrap();
    let cp_did = substrate::derive_did_key(&cp.public_key());
    let row = agreement_row(
        &f.master_did,
        &cp_did,
        vec![
            return_commitment(DealRole::Counterparty, "eep_1"),
            service_commitment(DealRole::QuoteAuthor),
            change_commitment(DealRole::QuoteAuthor),
        ],
        vec![
            progress("r1", CommitmentState::Promised, None),
            progress("g1", CommitmentState::Fulfilled, None),
            progress("change", CommitmentState::Issued, None),
        ],
        now,
    );
    store_agreement(&f.host, &row, &f.master, now).await;
    install_resolve_return(
        &f.host,
        Arc::clone(&f.master),
        &f.master_did,
        &cp_did,
        "rec_agreement_1",
        "r1",
        now,
    );

    eep_return::run(&f.host, "conv_1", &f.master_did, now).await;

    assert_eq!(r1_state(&f.host).await, CommitmentState::Closed);
    assert_eq!(ledger_value(&f.host).await.as_deref(), Some("closed"));
}
