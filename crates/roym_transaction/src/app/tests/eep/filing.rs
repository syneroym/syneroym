//! Card filing, the signing checks and the backup round trip.

use super::*;
use crate::app::tests::{accept, fixture_with_master};

#[tokio::test]
async fn quote_set_refuses_with_the_issue_code_and_signs_nothing() {
    let f = fixture();
    let now = f.host.now();
    let enquirer = Identity::generate().expect("generate enquirer");
    let (enq_rec, enq_env) = build_and_sign_enquiry(&enquirer, now);
    put_bytes(&f.host, ENQUIRY_HISTORY, &enq_rec, enq_env.as_bytes()).await.expect("store enquiry");
    let obligation =
        FakeObligation::install(&f.host, Arc::clone(&f.master), f.master_did.clone(), now);
    obligation.state.lock().unwrap().can_issue_refusal = Some("no-active-offering".to_string());

    let res = quote_ops::set_at(
        &f.host,
        QuoteSetInput {
            enquiry_record_id: enq_rec,
            quote_id: None,
            expires_in_secs: 3600,
            terms: eep_terms_input(),
        },
        now,
    )
    .await;

    let err = res.expect_err("an issuer with no offering cannot promise an EEP");
    assert_eq!(err.error.as_ref().unwrap().message, "no-active-offering");
    assert!(f.host.sent_cards().is_empty(), "nothing is signed or sent");
}

#[tokio::test]
async fn quote_set_passes_when_can_issue_accepts() {
    let f = fixture();
    let now = f.host.now();
    let enquirer = Identity::generate().expect("generate enquirer");
    let (enq_rec, enq_env) = build_and_sign_enquiry(&enquirer, now);
    put_bytes(&f.host, ENQUIRY_HISTORY, &enq_rec, enq_env.as_bytes()).await.expect("store enquiry");
    let _obligation =
        FakeObligation::install(&f.host, Arc::clone(&f.master), f.master_did.clone(), now);

    quote_ops::set_at(
        &f.host,
        QuoteSetInput {
            enquiry_record_id: enq_rec,
            quote_id: None,
            expires_in_secs: 3600,
            terms: eep_terms_input(),
        },
        now,
    )
    .await
    .expect("a quote with an eep-issue is signed");
    assert_eq!(f.host.sent_cards().len(), 1);
}

fn eep_terms_input() -> DealTermsInput {
    DealTermsInput {
        currency: "EUR".to_string(),
        home_exchange: None,
        commitments: vec![CommitmentInput {
            giver: DealRole::QuoteAuthor,
            resource_kind: ResourceKind::Eep,
            kind: CommitmentKind::EepIssue,
            extension: None,
            after: vec![],
            description: LocalText::plain(lang(), "EEP"),
            declared_value_minor: 5_000,
            details: None,
            window: None,
            location: None,
            payee: None,
            payment_methods: None,
            tax_minor: None,
            fees_minor: None,
            eep: Some(json!({
                "face_value_minor": 5_000,
                "expires_in_secs": 7 * 24 * 60 * 60,
                "transferable": true,
            })),
        }],
        intent_id: None,
        scope: LocalText::plain(lang(), "Lesson deal"),
        cancellation_terms: LocalText::plain(lang(), "24h notice"),
        refund_terms: LocalText::plain(lang(), "Full refund"),
        dispute_path: LocalText::plain(lang(), "Arbitration"),
    }
}

#[tokio::test]
async fn accept_refuses_when_can_issue_refuses() {
    let f = fixture();
    let now = f.host.now();
    let author = Identity::generate().expect("generate author");
    let (quote, record_id, envelope_json) = accept::build_and_sign_quote(
        &author,
        &f.master_did,
        vec![eep_commitment(DealRole::Counterparty, 5_000)],
        now + 3600,
        now,
    );
    let verdict = syneroym_roym_core::transaction::verify_quote(&envelope_json, now);
    assert!(verdict.verified, "verdict: {:?}", verdict.reason);
    quote_ops::store_received_quote(
        &f.host,
        &envelope_json,
        &verdict,
        &quote.signed,
        now,
        &f.master_did,
    )
    .await
    .expect("store quote");
    crate::app::disclosures::store(&f.host, &record_id, RECORD_QUOTE, &quote.disclosures, now)
        .await
        .expect("store disclosures");
    let obligation =
        FakeObligation::install(&f.host, Arc::clone(&f.master), f.master_did.clone(), now);
    obligation.state.lock().unwrap().can_issue_refusal = Some("currency-not-offered".to_string());

    let err = crate::app::agreement_ops::accept_at(
        &f.host,
        crate::app::agreement_ops::AgreementAcceptInput {
            quote_record_id: record_id,
            viewed_lang: None,
            viewed_via_mt: None,
        },
        now,
    )
    .await
    .expect_err("the issuer cannot give an EEP it cannot offer");
    assert_eq!(err.error.as_ref().unwrap().message, "currency-not-offered");
}

#[tokio::test]
async fn a_refused_version_files_as_evidence_and_writes_refused_on_the_writer() {
    let f = fixture();
    let now = f.host.now();
    let issuer = Arc::new(Identity::generate().expect("generate issuer"));
    let issuer_did = substrate::derive_did_key(&issuer.public_key());
    store_row(
        &f.host,
        &agreed_row(&f.master_did, &issuer_did, DealRole::Counterparty, CommitmentState::Promised),
        &f.master,
        now,
    )
    .await;
    let obligation = FakeObligation::install(&f.host, Arc::clone(&issuer), issuer_did.clone(), now);
    obligation.refuse_receive();
    let envelope = issue_envelope(&issuer, &issuer_did, &obligation, &f.master_did);
    let body = card::card_body(RECORD_EEP, 1, &envelope, &[]).expect("card body");
    let msg = json!({
        "id": "msg_eep_owner",
        "body": body,
        "sender_timestamp_ms": (now * 1000) as i64,
        "direction": "incoming",
    });

    let res = sync::file_incoming_card(&f.host, &msg, "conv_1", now, &f.master_did)
        .await
        .expect("the card is stored as evidence");
    assert!(res.filed);
    assert_eq!(commitment_state(&f.host).await, CommitmentState::Promised);
    assert_eq!(ledger_state(&f.host).await.as_deref(), Some("refused"));
}

#[tokio::test]
async fn a_receive_fault_leaves_no_card_and_the_next_sync_files_it() {
    let f = fixture();
    let now = f.host.now();
    let issuer = Arc::new(Identity::generate().expect("generate issuer"));
    let issuer_did = substrate::derive_did_key(&issuer.public_key());
    // The local node is the counterparty: it holds the EEP but writes nothing.
    store_row(
        &f.host,
        &agreed_row(&issuer_did, &f.master_did, DealRole::QuoteAuthor, CommitmentState::Promised),
        &issuer,
        now,
    )
    .await;
    let obligation = FakeObligation::install(&f.host, Arc::clone(&issuer), issuer_did.clone(), now);
    obligation.fault_receive();
    let envelope = issue_envelope(&issuer, &issuer_did, &obligation, &f.master_did);
    let body = card::card_body(RECORD_EEP, 1, &envelope, &[]).expect("card body");
    let msg = json!({
        "id": "msg_eep_fault",
        "body": body.clone(),
        "sender_timestamp_ms": (now * 1000) as i64,
        "direction": "incoming",
    });

    let first = sync::file_incoming_card(&f.host, &msg, "conv_1", now, &f.master_did).await;
    assert!(first.is_err(), "a receive fault is not a filed card");

    obligation.allow_receive();
    let second = sync::file_incoming_card(&f.host, &msg, "conv_1", now, &f.master_did)
        .await
        .expect("the next sync files the card");
    assert!(second.filed);
    assert_eq!(obligation.receive_calls(), 2);
    assert_eq!(commitment_state(&f.host).await, CommitmentState::Promised);
}

#[tokio::test]
async fn a_send_failure_writes_no_ledger_row_and_the_next_pass_sends() {
    let f = fixture();
    let now = f.host.now();
    let cp = other_did();
    store_row(
        &f.host,
        &agreed_row(&f.master_did, &cp, DealRole::QuoteAuthor, CommitmentState::Promised),
        &f.master,
        now,
    )
    .await;
    let _obligation =
        FakeObligation::install(&f.host, Arc::clone(&f.master), f.master_did.clone(), now);
    // A conversation that refuses the send makes the card fail once.
    let fail = Arc::new(Mutex::new(true));
    let flag = Arc::clone(&fail);
    f.host.on_call("conversation", "conversation.send", move |_params| {
        if *flag.lock().unwrap() {
            return Ok(
                json!({ "error": { "code": -32603, "message": "send refused" } }).to_string()
            );
        }
        Ok(json!({ "message_id": "msg_after_retry", "state": "pending", "sender_timestamp_ms": 1 })
            .to_string())
    });

    eep_issue::run(&f.host, "conv_1", &f.master_did, now).await;
    assert_eq!(ledger_state(&f.host).await, None, "no ledger row without a card");
    assert_eq!(commitment_state(&f.host).await, CommitmentState::Promised);

    *fail.lock().unwrap() = false;
    eep_issue::run(&f.host, "conv_1", &f.master_did, now).await;
    assert_eq!(ledger_state(&f.host).await.as_deref(), Some("sent"));
    assert_eq!(commitment_state(&f.host).await, CommitmentState::Issued);
}

#[tokio::test]
async fn an_import_accepts_an_eep_sent_row_and_verifies_the_card() {
    let f = fixture();
    let now = f.host.now();
    let cp = other_did();
    store_row(
        &f.host,
        &agreed_row(&f.master_did, &cp, DealRole::QuoteAuthor, CommitmentState::Promised),
        &f.master,
        now,
    )
    .await;
    let _obligation =
        FakeObligation::install(&f.host, Arc::clone(&f.master), f.master_did.clone(), now);
    eep_issue::run(&f.host, "conv_1", &f.master_did, now).await;
    assert_eq!(ledger_state(&f.host).await.as_deref(), Some("sent"));

    // (a) The `eep-sent:` ledger row passes the import check.
    let ledger: LedgerRow =
        get_row(&f.host, LEDGER, &eep_issue::eep_sent_id(AGREEMENT, "c1")).await.unwrap().unwrap();
    let mut agreements = std::collections::HashMap::new();
    let row: AgreementRow = get_row(&f.host, AGREEMENTS, AGREEMENT).await.unwrap().unwrap();
    agreements.insert(AGREEMENT.to_string(), row);
    let validated = crate::app::backup::sections::validate_eep_issue_entry(
        &eep_issue::eep_sent_id(AGREEMENT, "c1"),
        &format!("{AGREEMENT}:c1"),
        serde_json::to_value(&ledger).unwrap(),
        &agreements,
    );
    assert!(validated.is_ok(), "an eep-sent row validates: {validated:?}");

    // (b) The card's envelope is in the eep history, so the import verifies
    // the card and rebuilds its data.
    let card: CardRow = {
        let filter = json!({ "conversation": "conv_1" }).to_string();
        syneroym_roym_core::paging::query_all::<_, CardRow>(&f.host, "cards", Some(filter))
            .await
            .unwrap()
            .into_iter()
            .next()
            .expect("one eep card")
    };
    let record_id = card.record_id.clone().unwrap();
    let env = {
        let raw = crate::app::get_bytes(&f.host, crate::app::EEP_HISTORY, &record_id)
            .await
            .unwrap()
            .expect("the eep history row");
        json!([{ "id": record_id, "payload": { "envelope": String::from_utf8(raw).unwrap() } }])
            as serde_json::Value
    };
    let target = fixture_with_master(Arc::clone(&f.master));
    let mut imported = std::collections::HashMap::new();
    crate::app::backup::import_history_section(
        &target.host,
        crate::app::EEP_HISTORY,
        "eep",
        env.as_array().unwrap().clone(),
        &mut imported,
        now,
    )
    .await
    .expect("the eep history imports");
    assert!(imported.contains_key(&record_id));
    crate::app::backup::write_imported_cards(
        &target.host,
        vec![json!({ "id": card.message_id, "payload": serde_json::to_value(&card).unwrap() })],
        &imported,
        &std::collections::HashMap::new(),
        now,
    )
    .await
    .expect("the card imports");
    let restored: CardRow =
        get_row(&target.host, "cards", &card.message_id).await.unwrap().unwrap();
    assert!(restored.verified, "the imported eep card is verified");
    assert!(restored.data.is_some(), "the imported eep card keeps its payload");
}
