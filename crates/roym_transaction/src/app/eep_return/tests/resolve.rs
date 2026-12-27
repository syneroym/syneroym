//! The resolve pass closes, reinstates and takes the issuer's card.

use syneroym_app_host::{
    AppSigning,
    types::signing::{Principal, RecordDraft as HostDraft},
};
use syneroym_roym_core::{
    deal::transition::commitment_track_end,
    record::RECORD_QUOTE,
    transaction::{QUOTE_VERSION, derive_quote_id},
};

use super::*;
use crate::app::{
    QUOTE_HISTORY, disclosures, hooks, ledger, progress_ops, put_bytes, sync, tests::TestFixture,
};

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

/// The holder never confirmed, but the issuer had claimed the delivery. That
/// is enough to close the returned EEP.
#[tokio::test]
async fn resolve_closes_after_a_claimed_unconfirmed_delivery() {
    let f = fixture();
    let now = f.host.now();
    let cp = Identity::generate().unwrap();
    let cp_did = substrate::derive_did_key(&cp.public_key());
    let mut row = writer_issuer(&f, &cp, now);
    row.commitments[1] = progress("g1", CommitmentState::EndedUnconfirmed, Some(true));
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

    assert_eq!(calls.lock().unwrap()[0].0, ReturnOutcome::Close);
    assert_eq!(r1_state(&f.host).await, CommitmentState::Closed);
    assert_eq!(ledger_value(&f.host).await.as_deref(), Some("closed"));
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
    let row = writer_issuer(&f, &cp, now);
    store_agreement(&f.host, &row, &f.master, now).await;

    let tick = commitment_track_end(&row.terms, &row.terms.commitments[0], now) + 1;
    progress_ops::tick_conversation_at(&f.host, "conv_1", tick).await.expect("tick");
    let ticked: AgreementRow =
        get_row(&f.host, AGREEMENTS, "rec_agreement_1").await.unwrap().unwrap();
    assert_eq!(ticked.state, Some(AgreementState::Closed));
    assert_eq!(r1_state(&f.host).await, CommitmentState::EndedUnconfirmed);

    let calls = install_resolve_return(
        &f.host,
        Arc::clone(&f.master),
        &f.master_did,
        &cp_did,
        "rec_agreement_1",
        "r1",
        tick,
    );

    eep_return::run(&f.host, "conv_1", &f.master_did, tick).await;

    assert_eq!(calls.lock().unwrap().len(), 1, "the version is still signed");
    assert_eq!(eep_cards(&f.host), 1);
    assert_eq!(r1_state(&f.host).await, CommitmentState::EndedUnconfirmed);
    assert_eq!(ledger_value(&f.host).await.as_deref(), Some("ended"));
}

async fn seed_quote_on_counterparty(
    writer: &TestFixture,
    cp_host: &TestHost,
    cp_did: &str,
    row: &mut AgreementRow,
    now: u64,
) {
    let quote_id = derive_quote_id(&row.conversation, &writer.master_did, 1).expect("quote id");
    let plain = PlainQuote {
        quote_id: quote_id.clone(),
        conversation: row.conversation.clone(),
        sequence: 1,
        answers: Answers::Enquiry { record_id: "rec_enq_1".to_string() },
        counterparty_did: cp_did.to_string(),
        terms: row.terms.clone(),
    };
    let (payload, disclosures) = conceal_quote(plain, 1);
    let draft = HostDraft {
        version: QUOTE_VERSION,
        record_type: RECORD_QUOTE.to_string(),
        subject: quote_id.clone(),
        payload: serde_json::to_string(&payload).unwrap(),
        expires_at_secs: Some(row.terms.quote_expires_at_secs),
        supersedes: None,
    };
    let envelope = AppSigning::sign_record(
        &writer.host,
        draft,
        Principal::Delegated(writer.cert_json.clone()),
    )
    .await
    .expect("sign quote");
    let rec_id = Envelope::from_json(&envelope).unwrap().record_id().unwrap();
    row.quote_record_id = rec_id.clone();
    row.quote_id = quote_id;
    ensure_collections(cp_host).await.unwrap();
    put_bytes(cp_host, QUOTE_HISTORY, &rec_id, envelope.as_bytes()).await.unwrap();
    disclosures::store(cp_host, &rec_id, RECORD_QUOTE, &disclosures, now).await.unwrap();
}

#[tokio::test]
async fn an_ended_unconfirmed_counterparty_issuer_still_signs_after_filing_closed_snapshot() {
    let writer = fixture();
    let now = writer.host.now();
    let cp = fixture();
    let mut c1 = return_commitment(DealRole::QuoteAuthor, "eep_1");
    c1.commitment_id = "c1".to_string();
    let mut c2 = service_commitment(DealRole::Counterparty);
    c2.commitment_id = "c2".to_string();
    let mut row = agreement_row(
        &writer.master_did,
        &cp.master_did,
        vec![c1, c2],
        vec![
            progress("c1", CommitmentState::Promised, None),
            progress("c2", CommitmentState::Fulfilled, None),
        ],
        now,
    );
    seed_quote_on_counterparty(&writer, &cp.host, &cp.master_did, &mut row, now).await;
    let agr_id = row.quote_record_id.clone();
    store_agreement(&writer.host, &row, &writer.master, now).await;
    store_agreement(&cp.host, &row, &writer.master, now).await;
    put_row(
        &cp.host,
        LEDGER,
        &ledger::confirmed_id(&agr_id, "c1"),
        &LedgerRow {
            kind: LedgerKind::Confirmed,
            agreement: agr_id.clone(),
            state: None,
            quote_id: None,
            commitment_id: Some("c1".to_string()),
            reason: None,
            half: None,
            created_at_secs: now,
        },
    )
    .await
    .expect("confirmed row");

    // The writer ticks the agreement past the eep-return's track end -> Closed.
    let tick = commitment_track_end(&row.terms, &row.terms.commitments[0], now) + 1;
    writer.host.set_now(tick);
    progress_ops::tick_conversation_at(&writer.host, "conv_1", tick).await.expect("tick");
    let snap: SnapshotRow = get_row(&writer.host, AGREEMENT_PROGRESS, &snapshot_id(&agr_id, 2))
        .await
        .unwrap()
        .expect("closed snapshot");
    assert_eq!(snap.snapshot.state, AgreementState::Closed);

    // The counterparty comes online and files the writer's closed snapshot.
    let body = card::card_body(RECORD_AGREEMENT_PROGRESS, 1, &snap.envelope, &[]).unwrap();
    let msg = json!({
        "id": "msg_snap_2",
        "body": body,
        "sender_timestamp_ms": (tick * 1000) as i64,
        "direction": "incoming",
    });
    let filed = sync::file_incoming_card(&cp.host, &msg, "conv_1", tick, &cp.master_did)
        .await
        .expect("file snapshot");
    assert!(filed.filed && !filed.refused, "{filed:?}");
    let cp_agr: AgreementRow = get_row(&cp.host, AGREEMENTS, &agr_id).await.unwrap().unwrap();
    assert_eq!(cp_agr.state, Some(AgreementState::Closed));
    let cp_c1 = cp_agr.commitments.iter().find(|p| p.commitment_id == "c1").unwrap().state;
    assert_eq!(cp_c1, CommitmentState::EndedUnconfirmed);

    let calls = install_resolve_return(
        &cp.host,
        Arc::clone(&cp.master),
        &cp.master_did,
        &writer.master_did,
        &agr_id,
        "c1",
        tick,
    );

    eep_return::run(&cp.host, "conv_1", &cp.master_did, tick).await;

    assert_eq!(calls.lock().unwrap().len(), 1);
    assert_eq!(calls.lock().unwrap()[0].0, ReturnOutcome::Close);
    assert_eq!(eep_cards(&cp.host), 1);
    let cp_agr_after: AgreementRow = get_row(&cp.host, AGREEMENTS, &agr_id).await.unwrap().unwrap();
    let cp_c1_after =
        cp_agr_after.commitments.iter().find(|p| p.commitment_id == "c1").unwrap().state;
    assert_eq!(cp_c1_after, CommitmentState::EndedUnconfirmed);
    let ledger: Option<LedgerRow> =
        get_row(&cp.host, LEDGER, &eep_return::eep_resolved_id(&agr_id, "c1")).await.unwrap();
    assert_eq!(ledger.and_then(|r| r.state).as_deref(), Some("ended"));
    // The version ends the claim; no release_ended marker is written.
    let released: Option<LedgerRow> =
        get_row(&cp.host, LEDGER, &hooks::released_commitment_id(&agr_id, "c1")).await.unwrap();
    assert!(released.is_none());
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
        &ledger::confirmed_id("rec_agreement_1", "r1"),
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
async fn the_pass_writes_the_found_cards_outcome_to_the_ledger() {
    let f = fixture();
    let now = f.host.now();
    let cp = Identity::generate().unwrap();
    let cp_did = substrate::derive_did_key(&cp.public_key());
    let row = writer_issuer(&f, &cp, now);
    store_agreement(&f.host, &row, &f.master, now).await;
    // The conversation already holds a reinstatement v+1 from the issuer, even
    // though the current snapshot would resolve to Close.
    let card_envelope = return_envelope(
        &f.master,
        &f.master_did,
        &cp_did,
        "rec_agreement_1",
        "r1",
        ReturnOutcome::Reinstate,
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

    assert_eq!(calls.lock().unwrap()[0].0, ReturnOutcome::Close);
    assert_eq!(calls.lock().unwrap()[0].1.as_deref(), Some(card_envelope.as_str()));
    assert_eq!(r1_state(&f.host).await, CommitmentState::Reinstated);
    assert_eq!(ledger_value(&f.host).await.as_deref(), Some("reinstated"));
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
