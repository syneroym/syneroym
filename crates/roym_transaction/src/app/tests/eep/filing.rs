//! Card filing, the signing checks and the backup round trip.

use std::collections::HashMap;

use syneroym_roym_core::{paging, progress::MAX_DEFER_SECS, transaction};

use super::*;
use crate::app::{
    EEP_HISTORY,
    agreement_ops::{self, AgreementAcceptInput},
    backup::{self, eep::validate_eep_issue_entry},
    disclosures as app_disclosures, get_bytes,
    tests::{accept, fixture_with_master},
};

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
            want: None,
            enquiry_record_id: Some(enq_rec),
            demand: None,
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
            want: None,
            enquiry_record_id: Some(enq_rec),
            demand: None,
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
    let verdict = transaction::verify_quote(&envelope_json, now);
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
    app_disclosures::store(&f.host, &record_id, RECORD_QUOTE, &quote.disclosures, now)
        .await
        .expect("store disclosures");
    let obligation =
        FakeObligation::install(&f.host, Arc::clone(&f.master), f.master_did.clone(), now);
    obligation.state.lock().unwrap().can_issue_refusal = Some("currency-not-offered".to_string());

    let err = agreement_ops::accept_at(
        &f.host,
        AgreementAcceptInput { quote_record_id: record_id, viewed_lang: None, viewed_via_mt: None },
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

/// One card message in the fake conversation history.
fn card_message(id: &str, visible_seq: u64, body: &str) -> Value {
    json!({
        "id": id,
        "conversation": "conv_1",
        "author": "did:key:zIssuer",
        "direction": "incoming",
        "sender_timestamp_ms": 1_000_000_i64,
        "content_type": card::CARD_CONTENT_TYPE,
        "languages": [],
        "body_encoding": "utf8",
        "state": "delivered",
        "stored_at_secs": 1_000,
        "restored": false,
        "visible_seq": visible_seq,
        "verified": true,
        "body": body,
    })
}

fn install_sync_messages(host: &TestHost, messages: Vec<Value>) {
    let last_seq = messages.len() as u64;
    host.on_call("conversation", "conversation.changes", move |_params| {
        Ok(json!({ "messages": messages, "last_seq": last_seq, "kind": "direct" }).to_string())
    });
}

#[tokio::test]
async fn a_receive_fault_stores_its_card_and_still_files_the_later_one() {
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
    let eep_body = card::card_body(RECORD_EEP, 1, &envelope, &[]).expect("card body");
    let later_body = card::card_body("later-card", 1, "{}", &[]).expect("later card body");
    install_sync_messages(
        &f.host,
        vec![
            card_message("msg_eep_fault", 1, &eep_body),
            card_message("msg_later", 2, &later_body),
        ],
    );

    let first = sync::sync_direct(&f.host, "conv_1", false, now).await.expect("the first sync");
    assert_eq!(first.deferred, 0, "a receive fault stores the card as evidence");
    assert_eq!(first.filed, 2, "the eep card and the later card are both filed");
    assert_eq!(obligation.receive_calls(), 1);
    assert_eq!(commitment_state(&f.host).await, CommitmentState::Promised);
}

#[tokio::test]
async fn a_card_the_holder_signed_about_the_agreement_is_refused() {
    let f = fixture();
    let now = f.host.now();
    let cp = other_did();
    // The peer gives the EEP, so the owner is the holder.
    store_row(
        &f.host,
        &agreed_row(&f.master_did, &cp, DealRole::Counterparty, CommitmentState::Promised),
        &f.master,
        now,
    )
    .await;
    let obligation =
        FakeObligation::install(&f.host, Arc::clone(&f.master), f.master_did.clone(), now);
    // The holder signs a version that swaps the two parties, so its own
    // payload is valid but the agreement's issuer did not sign it.
    let envelope = issue_envelope(&f.master, &f.master_did, &obligation, &cp);
    let body = card::card_body(RECORD_EEP, 1, &envelope, &[]).expect("card body");
    let msg = json!({
        "id": "msg_holder_signed",
        "body": body,
        "sender_timestamp_ms": (now * 1000) as i64,
        "direction": "incoming",
    });

    let res = sync::file_incoming_card(&f.host, &msg, "conv_1", now, &f.master_did)
        .await
        .expect("a refusal is stored");
    assert!(res.refused, "a card the issuer did not sign is refused");
    let row: CardRow = get_row(&f.host, CARDS, "msg_holder_signed").await.unwrap().unwrap();
    assert_eq!(row.reason.as_deref(), Some("the card is not signed by the issuer"));
    assert_eq!(commitment_state(&f.host).await, CommitmentState::Promised);
    assert_eq!(ledger_state(&f.host).await, None);
}

#[tokio::test]
async fn the_pass_ignores_a_stored_card_whose_issuer_is_not_the_giver() {
    let f = fixture();
    let now = f.host.now();
    let cp = other_did();
    // The owner gives the EEP, so the owner is the issuer.
    store_row(
        &f.host,
        &agreed_row(&f.master_did, &cp, DealRole::QuoteAuthor, CommitmentState::Promised),
        &f.master,
        now,
    )
    .await;
    let obligation =
        FakeObligation::install(&f.host, Arc::clone(&f.master), f.master_did.clone(), now);
    // The stored card names another identity as the issuer.
    let other = Identity::generate().expect("generate");
    let other_did = substrate::derive_did_key(&other.public_key());
    let envelope = issue_envelope(&other, &other_did, &obligation, &f.master_did);
    store_own_card(&f.host, &envelope, now).await;
    let calls_before = obligation.issue_calls();

    eep_issue::run(&f.host, "conv_1", &f.master_did, now).await;

    assert_eq!(obligation.issue_calls(), calls_before + 1, "the pass signs its own version");
    assert_eq!(ledger_state(&f.host).await.as_deref(), Some("sent"));
    assert_eq!(commitment_state(&f.host).await, CommitmentState::Issued);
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
    let mut agreements = HashMap::new();
    let row: AgreementRow = get_row(&f.host, AGREEMENTS, AGREEMENT).await.unwrap().unwrap();
    agreements.insert(AGREEMENT.to_string(), row);
    let validated = validate_eep_issue_entry(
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
        paging::query_all::<_, CardRow>(&f.host, "cards", Some(filter))
            .await
            .unwrap()
            .into_iter()
            .next()
            .expect("one eep card")
    };
    let record_id = card.record_id.clone().unwrap();
    let env = {
        let raw = get_bytes(&f.host, EEP_HISTORY, &record_id)
            .await
            .unwrap()
            .expect("the eep history row");
        json!([{ "id": record_id, "payload": { "envelope": String::from_utf8(raw).unwrap() } }])
            as Value
    };
    let target = fixture_with_master(Arc::clone(&f.master));
    let mut imported = HashMap::new();
    backup::import_history_section(
        &target.host,
        EEP_HISTORY,
        "eep",
        env.as_array().unwrap().clone(),
        &mut imported,
        now,
    )
    .await
    .expect("the eep history imports");
    assert!(imported.contains_key(&record_id));
    backup::write_imported_cards(
        &target.host,
        vec![json!({ "id": card.message_id, "payload": serde_json::to_value(&card).unwrap() })],
        &imported,
        &HashMap::new(),
        now,
    )
    .await
    .expect("the card imports");
    let restored: CardRow =
        get_row(&target.host, "cards", &card.message_id).await.unwrap().unwrap();
    assert!(restored.verified, "the imported eep card is verified");
    assert!(restored.data.is_some(), "the imported eep card keeps its payload");
}

#[tokio::test]
async fn an_eep_card_for_an_unknown_agreement_is_refused_after_the_deferral_window() {
    let f = fixture();
    let now = f.host.now();
    let issuer = Arc::new(Identity::generate().expect("generate issuer"));
    let issuer_did = substrate::derive_did_key(&issuer.public_key());
    let obligation = FakeObligation::install(&f.host, Arc::clone(&issuer), issuer_did.clone(), now);
    let envelope = issue_envelope(&issuer, &issuer_did, &obligation, &f.master_did);
    let body = card::card_body(RECORD_EEP, 1, &envelope, &[]).expect("card body");
    let msg = json!({
        "id": "msg_eep_unknown_agreement",
        "body": body,
        "sender_timestamp_ms": (now * 1000) as i64,
        "direction": "incoming",
    });

    let first = sync::file_incoming_card(&f.host, &msg, "conv_1", now, &f.master_did)
        .await
        .expect("the card is deferred");
    assert!(first.deferred, "a card for an unknown agreement is deferred at first");

    let later = now + MAX_DEFER_SECS + 1;
    let second = sync::file_incoming_card(&f.host, &msg, "conv_1", later, &f.master_did)
        .await
        .expect("the card is refused");
    assert!(second.refused, "the card is refused after the deferral window");
    let row: CardRow = get_row(&f.host, CARDS, "msg_eep_unknown_agreement").await.unwrap().unwrap();
    assert_eq!(row.reason.as_deref(), Some("names an agreement this node does not hold"));
}

#[tokio::test]
async fn a_receive_fault_stores_the_card_and_the_next_pass_moves_the_commitment() {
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
    obligation.fault_receive();
    let envelope = issue_envelope(&issuer, &issuer_did, &obligation, &f.master_did);
    let body = card::card_body(RECORD_EEP, 1, &envelope, &[]).expect("card body");
    let msg = json!({
        "id": "msg_eep_fault_retry",
        "body": body,
        "sender_timestamp_ms": (now * 1000) as i64,
        "direction": "incoming",
    });

    let filed = sync::file_incoming_card(&f.host, &msg, "conv_1", now, &f.master_did)
        .await
        .expect("the card is stored as evidence");
    assert!(filed.filed, "a receive fault stores the card");
    assert_eq!(commitment_state(&f.host).await, CommitmentState::Promised);
    let row: CardRow = get_row(&f.host, CARDS, "msg_eep_fault_retry").await.unwrap().unwrap();
    assert!(row.verified);
    install_conversation_message(&f.host, "msg_eep_fault_retry", &envelope);

    obligation.allow_receive();
    eep_issue::run(&f.host, "conv_1", &f.master_did, now).await;

    assert_eq!(obligation.receive_calls(), 2, "the pass asks receive again");
    assert_eq!(commitment_state(&f.host).await, CommitmentState::Issued);
    assert_eq!(ledger_state(&f.host).await.as_deref(), Some("sent"));
}
