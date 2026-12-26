//! Redemption claims through `ExtensionHooks` and the deal core.

use std::sync::Arc;

use serde_json::json;
use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::{
    commitment_failure::{self, FailureReason},
    deal::{Commitment, CommitmentKind, DealTerms, Details, ExtensionRef, LocalText, ResourceKind},
    eep::CLAIM_HOLD_AFTER_QUOTE_EXPIRY_SECS,
    envelope::Response,
    intent::derive_slot_id,
    lang::LangTag,
    method::obligation::ReleaseWhy,
    paging,
    progress::AgreementState,
    record::{Envelope, RECORD_COMMITMENT_FAILURE, RECORD_QUOTE, RecordDraft},
    testing::{
        TestHost,
        sd::{PlainQuote, conceal_quote},
    },
    transaction::{
        self, Answers, DealRole, QUOTE_VERSION, ReceiptHalf, TimeWindow, derive_quote_id,
    },
};
use z32;

use super::{FakeObligation, fixture};
use crate::app::{
    AGREEMENTS, AgreementRow, CARDS, CardRow, ENQUIRY_HISTORY, LEDGER,
    agreement_ops::{self, AgreementAcceptInput},
    decide::{self, DecisionRow, DecisionState, decision_id},
    disclosures::{self, HeldQuote},
    ensure_collections, get_row,
    hooks::{self, ExtensionHooks, HoldDeal, Reservations, ReserveOutcome},
    ledger::{FailureRow, LedgerRow, confirmed_id, failure_id},
    put_bytes, put_row,
    quote_ops::{self, CommitmentInput, DealTermsInput, QuoteSetInput},
    sync::confirm::confirm_own_reservations,
    tests::{TestFixture, accept, decide as test_decide, refuse::helpers::build_and_sign_enquiry},
};

fn lang() -> LangTag {
    LangTag::parse_canonical("en").expect("parse lang")
}

fn eep_return_commitment(id: &str, giver: DealRole, eep_id: &str, value: i64) -> Commitment {
    Commitment {
        commitment_id: id.to_string(),
        giver,
        resource_kind: ResourceKind::Eep,
        kind: CommitmentKind::EepReturn,
        extension: None,
        after: Vec::new(),
        description: LocalText::plain(lang(), "Return EEP"),
        declared_value_minor: value,
        details: None,
        window: None,
        location: None,
        payee: None,
        payment_methods: None,
        tax_minor: None,
        fees_minor: None,
        eep: Some(json!({
            "eep_id": eep_id,
            "version": 1,
            "eep_record": "rec_eep_1",
            "face_value_minor": value,
        })),
    }
}

fn service_commitment(id: &str, giver: DealRole, value: i64) -> Commitment {
    Commitment {
        commitment_id: id.to_string(),
        giver,
        resource_kind: ResourceKind::GoodsOrService,
        kind: CommitmentKind::Fulfilment,
        extension: None,
        after: Vec::new(),
        description: LocalText::plain(lang(), "Lesson"),
        declared_value_minor: value,
        details: None,
        window: None,
        location: None,
        payee: None,
        payment_methods: None,
        tax_minor: None,
        fees_minor: None,
        eep: None,
    }
}

fn return_terms(giver: DealRole, eep_id: &str, expires_at: u64) -> DealTerms {
    let mut commitments = vec![eep_return_commitment("c1", giver, eep_id, 5_000)];
    if giver == DealRole::Counterparty {
        commitments.push(service_commitment("c2", DealRole::QuoteAuthor, 5_000));
    } else {
        commitments.push(service_commitment("c2", DealRole::Counterparty, 5_000));
    }
    DealTerms {
        currency: "INR".to_string(),
        quote_expires_at_secs: expires_at,
        home_exchange: None,
        category: None,
        commitments,
        intent_id: None,
        scope: LocalText::plain(lang(), "Redemption deal"),
        cancellation_terms: LocalText::plain(lang(), "Cancel"),
        refund_terms: LocalText::plain(lang(), "Refund"),
        dispute_path: LocalText::plain(lang(), "Dispute"),
    }
}

async fn setup_writer_decision_deal(
    host: &TestHost,
    author: &Identity,
    author_did: &str,
    cp: &Identity,
    terms: DealTerms,
    seq_seed: u32,
    now: u64,
) -> (AgreementRow, HeldQuote) {
    let cp_did = substrate::derive_did_key(&cp.public_key());
    let quote_id = derive_quote_id("conv_1", author_did, seq_seed).unwrap();
    let plain = PlainQuote {
        quote_id,
        conversation: "conv_1".to_string(),
        sequence: seq_seed,
        answers: Answers::Enquiry { record_id: format!("rec_enq_{seq_seed}") },
        counterparty_did: cp_did.clone(),
        terms: terms.clone(),
    };
    let (payload, disclosures) = conceal_quote(plain, 1);
    let draft = RecordDraft {
        version: QUOTE_VERSION,
        record_type: RECORD_QUOTE.to_string(),
        subject: "conv_1".to_string(),
        payload: serde_json::to_value(&payload).unwrap(),
        expires_at_secs: Some(terms.quote_expires_at_secs),
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(draft, author_did.to_string(), None, now).unwrap();
    env.attach_signature(z32::encode(&author.sign(&bytes).to_bytes())).unwrap();
    let quote_rec_id = env.record_id().unwrap();
    let quote_env = env.to_json().unwrap();
    let verdict = transaction::verify_quote(&quote_env, now);
    assert!(verdict.verified, "{:?}", verdict.reason);
    let held = HeldQuote { verdict, signed: payload.clone(), terms, disclosures };

    let (_cp_receipt, cp_rec_id, cp_envelope) =
        test_decide::make_counterparty_receipt(cp, author_did, &quote_rec_id, &payload.terms, now);
    let row = test_decide::unformed_agreement_row(
        &quote_rec_id,
        &held,
        author_did,
        &cp_did,
        &cp_rec_id,
        &cp_envelope,
        now,
    );
    put_row(host, AGREEMENTS, &quote_rec_id, &row).await.unwrap();
    (row, held)
}

#[tokio::test]
async fn writer_issuer_claims_confirms_and_races_second_deal() {
    let f = fixture();
    let now = f.host.now();
    ensure_collections(&f.host).await.unwrap();
    let obligation =
        FakeObligation::install(&f.host, Arc::clone(&f.master), f.master_did.clone(), now);
    let cp = Identity::generate().unwrap();

    // Message-only -32602 refusal (no data.code) maps to ReserveOutcome::Refused.
    let probe_terms = return_terms(DealRole::Counterparty, "eep_probe", now + 3_600);
    let probe_deal = HoldDeal {
        agreement: "rec_probe",
        terms: &probe_terms,
        quote_author_did: &f.master_did,
        counterparty_did: "did:key:zCp",
    };
    obligation.state.lock().unwrap().refuse_next =
        Some(("obligation.claim".to_string(), "eep-claimed".to_string()));
    let outcome = ExtensionHooks
        .reserve(&f.host, &probe_deal, &probe_terms.commitments[0])
        .await
        .expect("message-only -32602 must map to Refused, not a fault");
    assert_eq!(outcome, ReserveOutcome::Refused { reason: "eep-claimed".to_string() });

    // First agreement claims, confirms and countersigns.
    let terms1 = return_terms(DealRole::Counterparty, "eep_1", now + 3_600);
    let (mut row1, held1) =
        setup_writer_decision_deal(&f.host, &f.master, &f.master_did, &cp, terms1, 1, now).await;
    assert!(decide::run(&f.host, &mut row1, &held1, now).await.unwrap());
    assert_eq!(row1.state, Some(AgreementState::Agreed));
    assert_eq!(obligation.is_claimed("eep_1", 1), Some((row1.quote_record_id.clone(), 1, true)));

    // Second agreement for the same version ends not-formed with eep-claimed.
    let terms2 = return_terms(DealRole::Counterparty, "eep_1", now + 3_600);
    let (mut row2, held2) =
        setup_writer_decision_deal(&f.host, &f.master, &f.master_did, &cp, terms2, 2, now).await;
    decide::run(&f.host, &mut row2, &held2, now).await.unwrap();
    assert_eq!(row2.state, Some(AgreementState::NotFormed));
    assert_eq!(row2.state_reason.as_deref(), Some("eep-claimed"));
    let dec2: DecisionRow =
        get_row(&f.host, LEDGER, &decision_id(&row2.quote_id)).await.unwrap().unwrap();
    assert_eq!(dec2.state, DecisionState::NotFormed);
    assert_eq!(dec2.reason.as_deref(), Some("eep-claimed"));
}

fn slot_commitment(id: &str, giver: DealRole, start_secs: u64, end_secs: u64) -> Commitment {
    let slot_id = derive_slot_id("intent_123", start_secs, end_secs).unwrap();
    Commitment {
        commitment_id: id.to_string(),
        giver,
        resource_kind: ResourceKind::ServiceInSlot,
        kind: CommitmentKind::Fulfilment,
        extension: Some(ExtensionRef { id: "scheduling".to_string(), version: 1 }),
        after: Vec::new(),
        description: LocalText::plain(lang(), "Booked lesson"),
        declared_value_minor: 5_000,
        details: Some(Details {
            extension: "scheduling".to_string(),
            schema: "scheduling/slot@1".to_string(),
            data: json!({ "intent_id": "intent_123", "slot_id": slot_id }),
            extra: Vec::new(),
        }),
        window: Some(TimeWindow { earliest_secs: start_secs, latest_secs: end_secs }),
        location: None,
        payee: None,
        payment_methods: None,
        tax_minor: None,
        fees_minor: None,
        eep: None,
    }
}

#[tokio::test]
async fn refused_confirm_of_another_hold_releases_claim_with_deal_ended() {
    let f = fixture();
    let now = f.host.now();
    ensure_collections(&f.host).await.unwrap();
    let obligation =
        FakeObligation::install(&f.host, Arc::clone(&f.master), f.master_did.clone(), now);
    let cp = Identity::generate().unwrap();

    // Deal 1: writer owns claim (c1) and seat (c2). Confirm of c2 fails.
    f.scheduling.refuse_confirms("slot-taken");
    let terms1 = DealTerms {
        currency: "INR".to_string(),
        quote_expires_at_secs: now + 3_600,
        home_exchange: None,
        category: None,
        commitments: vec![
            eep_return_commitment("c1", DealRole::Counterparty, "eep_1", 5_000),
            slot_commitment("c2", DealRole::QuoteAuthor, 1_000_000, 1_003_600),
        ],
        intent_id: None,
        scope: LocalText::plain(lang(), "Redemption deal"),
        cancellation_terms: LocalText::plain(lang(), "Cancel"),
        refund_terms: LocalText::plain(lang(), "Refund"),
        dispute_path: LocalText::plain(lang(), "Dispute"),
    };
    let (mut row1, held1) =
        setup_writer_decision_deal(&f.host, &f.master, &f.master_did, &cp, terms1, 1, now).await;
    decide::run(&f.host, &mut row1, &held1, now).await.unwrap();
    assert_eq!(row1.state, Some(AgreementState::NotFormed));
    assert_eq!(row1.state_reason.as_deref(), Some("slot-taken"));
    assert_eq!(
        obligation.release_whys(),
        vec![(row1.quote_record_id.clone(), "c1".to_string(), ReleaseWhy::DealEnded)]
    );
    assert!(obligation.is_claimed("eep_1", 1).is_none());

    // Deal 2 can now claim round 2 and form.
    let terms2 = return_terms(DealRole::Counterparty, "eep_1", now + 3_600);
    let (mut row2, held2) =
        setup_writer_decision_deal(&f.host, &f.master, &f.master_did, &cp, terms2, 2, now).await;
    assert!(decide::run(&f.host, &mut row2, &held2, now).await.unwrap());
    assert_eq!(row2.state, Some(AgreementState::Agreed));
    assert_eq!(obligation.is_claimed("eep_1", 1), Some((row2.quote_record_id, 2, true)));
}

#[tokio::test]
async fn holder_refuses_to_sign_without_live_eep_and_reserves_nothing() {
    let f = fixture();
    let now = f.host.now();
    let author = Identity::generate().unwrap();
    let obligation =
        FakeObligation::install(&f.host, Arc::clone(&f.master), f.master_did.clone(), now);
    obligation.state.lock().unwrap().held_check_refusal = Some("eep-not-held".to_string());

    // 1. agreement.accept runs held-check before reserving counterparty seats.
    let (quote, quote_rec_id, quote_env) = accept::build_and_sign_quote(
        &author,
        &f.master_did,
        vec![
            eep_return_commitment("c1", DealRole::Counterparty, "eep_held", 5_000),
            slot_commitment("c2", DealRole::Counterparty, 1_000_000, 1_003_600),
        ],
        now + 3_600,
        now,
    );
    let verdict = transaction::verify_quote(&quote_env, now);
    assert!(verdict.verified, "{:?}", verdict.reason);
    quote_ops::store_received_quote(
        &f.host,
        &quote_env,
        &verdict,
        &quote.signed,
        now,
        &f.master_did,
    )
    .await
    .unwrap();
    disclosures::store(&f.host, &quote_rec_id, RECORD_QUOTE, &quote.disclosures, now)
        .await
        .unwrap();

    let err = agreement_ops::accept_at(
        &f.host,
        AgreementAcceptInput {
            quote_record_id: quote_rec_id,
            viewed_lang: None,
            viewed_via_mt: None,
        },
        now,
    )
    .await
    .unwrap_err();
    assert_eq!(err.error.unwrap().message, "eep-not-held");
    assert_eq!(f.scheduling.calls("reservation.reserve"), 0);
    assert!(f.host.sent_cards().is_empty());

    // 2. quote.set also runs held-check when the author gives an eep-return.
    let enquirer = Identity::generate().unwrap();
    let (enq_rec, enq_env) = build_and_sign_enquiry(&enquirer, now);
    put_bytes(&f.host, ENQUIRY_HISTORY, &enq_rec, enq_env.as_bytes()).await.unwrap();
    let return_terms_in = DealTermsInput {
        currency: "INR".to_string(),
        home_exchange: None,
        commitments: vec![CommitmentInput {
            giver: DealRole::QuoteAuthor,
            resource_kind: ResourceKind::Eep,
            kind: CommitmentKind::EepReturn,
            extension: None,
            after: vec![],
            description: LocalText::plain(lang(), "Return EEP"),
            declared_value_minor: 5_000,
            details: None,
            window: None,
            location: None,
            payee: None,
            payment_methods: None,
            tax_minor: None,
            fees_minor: None,
            eep: Some(json!({
                "eep_id": "eep_held",
                "version": 1,
                "eep_record": "rec_eep_1",
                "face_value_minor": 5_000,
            })),
        }],
        intent_id: None,
        scope: LocalText::plain(lang(), "Redemption deal"),
        cancellation_terms: LocalText::plain(lang(), "Cancel"),
        refund_terms: LocalText::plain(lang(), "Refund"),
        dispute_path: LocalText::plain(lang(), "Dispute"),
    };
    let set_err = quote_ops::set_at(
        &f.host,
        QuoteSetInput {
            want: None,
            enquiry_record_id: Some(enq_rec),
            demand: None,
            quote_id: None,
            expires_in_secs: 3_600,
            terms: return_terms_in,
        },
        now,
    )
    .await
    .unwrap_err();
    assert_eq!(set_err.error.unwrap().message, "eep-not-held");
    assert!(f.host.sent_cards().is_empty());
}

async fn store_and_accept(
    f: &TestFixture,
    author: &Identity,
    commitments: Vec<Commitment>,
    expires_at: u64,
    now: u64,
) -> Result<String, Response> {
    let (quote, quote_rec_id, quote_env) =
        accept::build_and_sign_quote(author, &f.master_did, commitments, expires_at, now);
    let verdict = transaction::verify_quote(&quote_env, now);
    assert!(verdict.verified, "{:?}", verdict.reason);
    quote_ops::store_received_quote(
        &f.host,
        &quote_env,
        &verdict,
        &quote.signed,
        now,
        &f.master_did,
    )
    .await
    .unwrap();
    disclosures::store(&f.host, &quote_rec_id, RECORD_QUOTE, &quote.disclosures, now)
        .await
        .unwrap();
    agreement_ops::accept_at(
        &f.host,
        AgreementAcceptInput {
            quote_record_id: quote_rec_id.clone(),
            viewed_lang: None,
            viewed_via_mt: None,
        },
        now,
    )
    .await
    .map(|_| quote_rec_id)
}

#[tokio::test]
async fn counterparty_accept_claims_and_second_quote_gets_reserve_failed() {
    let f = fixture();
    let now = f.host.now();
    let author = Identity::generate().unwrap();
    let obligation =
        FakeObligation::install(&f.host, Arc::clone(&f.master), f.master_did.clone(), now);

    let agr1 = store_and_accept(
        &f,
        &author,
        vec![eep_return_commitment("c1", DealRole::QuoteAuthor, "eep_1", 5_000)],
        now + 3_600,
        now,
    )
    .await
    .expect("first accept claims");
    assert_eq!(obligation.is_claimed("eep_1", 1), Some((agr1, 1, false)));

    let err = store_and_accept(
        &f,
        &author,
        vec![eep_return_commitment("c1", DealRole::QuoteAuthor, "eep_1", 5_000)],
        now + 7_200,
        now + 10,
    )
    .await
    .unwrap_err();
    let rpc = err.error.unwrap();
    assert_eq!(rpc.message, "reserve-failed");
    assert_eq!(rpc.data.as_ref().and_then(|d| d.get("reason")), Some(&json!("eep-claimed")));
}

#[tokio::test]
async fn counterparty_late_countersign_confirms_or_sends_eep_claimed_failure() {
    let f = fixture();
    let now = f.host.now();
    let author = Identity::generate().unwrap();
    let obligation =
        FakeObligation::install(&f.host, Arc::clone(&f.master), f.master_did.clone(), now);
    let exp = now + 3_600;
    let agr1 = store_and_accept(
        &f,
        &author,
        vec![eep_return_commitment("c1", DealRole::QuoteAuthor, "eep_1", 5_000)],
        exp,
        now,
    )
    .await
    .unwrap();

    // Case 1: late countersign arrives past quote expiry (still within +30d hold):
    // confirm_own_reservations confirms the existing round.
    let mut row1: AgreementRow = get_row(&f.host, AGREEMENTS, &agr1).await.unwrap().unwrap();
    row1.quote_author = Some(ReceiptHalf {
        envelope: "{}".to_string(),
        record_id: "rec_half_1".to_string(),
        issuer: row1.quote_author_did.clone(),
        issued_at_secs: exp + 60,
    });
    put_row(&f.host, AGREEMENTS, &agr1, &row1).await.unwrap();
    assert_eq!(
        confirm_own_reservations(&f.host, &ExtensionHooks, "conv_1", &f.master_did, exp + 60).await,
        0
    );
    assert_eq!(obligation.is_claimed("eep_1", 1), Some((agr1.clone(), 1, true)));
    assert!(
        get_row::<LedgerRow, _>(&f.host, LEDGER, &confirmed_id(&agr1, "c1"))
            .await
            .unwrap()
            .is_some()
    );

    // Case 2: claim was released after expiry+30d, another deal took round 2,
    // and then a late countersign arrives -> one eep-claimed failure is sent.
    let f2 = fixture();
    let obligation2 =
        FakeObligation::install(&f2.host, Arc::clone(&f2.master), f2.master_did.clone(), now);
    let agr2 = store_and_accept(
        &f2,
        &author,
        vec![eep_return_commitment("c1", DealRole::QuoteAuthor, "eep_2", 5_000)],
        exp,
        now,
    )
    .await
    .unwrap();
    let after_hold = exp + CLAIM_HOLD_AFTER_QUOTE_EXPIRY_SECS;
    let mut row2: AgreementRow = get_row(&f2.host, AGREEMENTS, &agr2).await.unwrap().unwrap();
    hooks::release_after_quote_expiry(&f2.host, &ExtensionHooks, &row2, after_hold).await;
    assert!(obligation2.is_claimed("eep_2", 1).is_none());

    store_and_accept(
        &f2,
        &author,
        vec![eep_return_commitment("c1", DealRole::QuoteAuthor, "eep_2", 5_000)],
        after_hold + 3_600,
        after_hold + 1,
    )
    .await
    .unwrap();

    row2.quote_author = Some(ReceiptHalf {
        envelope: "{}".to_string(),
        record_id: "rec_half_2".to_string(),
        issuer: row2.quote_author_did.clone(),
        issued_at_secs: after_hold + 2,
    });
    put_row(&f2.host, AGREEMENTS, &agr2, &row2).await.unwrap();
    assert_eq!(
        confirm_own_reservations(
            &f2.host,
            &ExtensionHooks,
            "conv_1",
            &f2.master_did,
            after_hold + 2
        )
        .await,
        0
    );
    let stored: FailureRow = get_row(&f2.host, LEDGER, &failure_id(&agr2, "c1"))
        .await
        .unwrap()
        .expect("failure row stored");
    let v = commitment_failure::verify_commitment_failure(&stored.envelope, after_hold + 2);
    assert!(v.verified);
    assert_eq!(v.payload.unwrap().reason, FailureReason::EepClaimed);
    let cards: Vec<CardRow> = paging::query_all(&f2.host, CARDS, None).await.unwrap();
    assert_eq!(cards.iter().filter(|c| c.card_type == RECORD_COMMITMENT_FAILURE).count(), 1);
}

#[tokio::test]
async fn release_after_quote_expiry_splits_seats_and_claims_and_late_confirm_clears_marker() {
    let f = fixture();
    let now = f.host.now();
    let author = Identity::generate().unwrap();
    let obligation =
        FakeObligation::install(&f.host, Arc::clone(&f.master), f.master_did.clone(), now);
    let exp = now + 3_600;
    let agr = store_and_accept(
        &f,
        &author,
        vec![
            slot_commitment("c1", DealRole::Counterparty, 1_000_000, 1_003_600),
            eep_return_commitment("c2", DealRole::QuoteAuthor, "eep_mix", 5_000),
        ],
        exp,
        now,
    )
    .await
    .unwrap();
    let mut row: AgreementRow = get_row(&f.host, AGREEMENTS, &agr).await.unwrap().unwrap();

    // At quote expiry: seat c1 is released with released:<agr>; claim c2 stays
    // held.
    hooks::release_after_quote_expiry(&f.host, &ExtensionHooks, &row, exp).await;
    assert!(f.scheduling.is_released(&agr, "c1"));
    assert!(
        get_row::<LedgerRow, _>(&f.host, LEDGER, &hooks::released_id(&agr))
            .await
            .unwrap()
            .is_some()
    );
    assert_eq!(obligation.is_claimed("eep_mix", 1), Some((agr.clone(), 1, false)));

    // One second before expiry + 30d: c2 is still held.
    let before_deadline = exp + CLAIM_HOLD_AFTER_QUOTE_EXPIRY_SECS - 1;
    hooks::release_after_quote_expiry(&f.host, &ExtensionHooks, &row, before_deadline).await;
    assert_eq!(obligation.is_claimed("eep_mix", 1), Some((agr.clone(), 1, false)));

    // At expiry + 30d: c2 is released with DealEnded and per-commitment marker
    // written.
    let at_deadline = exp + CLAIM_HOLD_AFTER_QUOTE_EXPIRY_SECS;
    hooks::release_after_quote_expiry(&f.host, &ExtensionHooks, &row, at_deadline).await;
    assert!(obligation.is_claimed("eep_mix", 1).is_none());
    assert!(
        get_row::<LedgerRow, _>(&f.host, LEDGER, &hooks::released_commitment_id(&agr, "c2"))
            .await
            .unwrap()
            .is_some()
    );

    // Late countersign confirms round 2 and clears released:<agr>:c2 so cancel
    // releases round 2.
    row.quote_author = Some(ReceiptHalf {
        envelope: "{}".to_string(),
        record_id: "rec_half_late".to_string(),
        issuer: row.quote_author_did.clone(),
        issued_at_secs: at_deadline + 10,
    });
    put_row(&f.host, AGREEMENTS, &agr, &row).await.unwrap();
    assert_eq!(
        confirm_own_reservations(
            &f.host,
            &ExtensionHooks,
            "conv_1",
            &f.master_did,
            at_deadline + 10
        )
        .await,
        0
    );
    assert_eq!(obligation.is_claimed("eep_mix", 1), Some((agr.clone(), 2, true)));
    assert!(
        get_row::<LedgerRow, _>(&f.host, LEDGER, &hooks::released_commitment_id(&agr, "c2"))
            .await
            .unwrap()
            .is_none()
    );

    row.state = Some(AgreementState::NotFormed);
    hooks::release_ended_of_row(&f.host, &ExtensionHooks, &row, &f.master_did, at_deadline + 20)
        .await;
    assert!(obligation.is_claimed("eep_mix", 1).is_none());

    // Not-formed snapshot before expiry+30d releases at once.
    let agr_nf = store_and_accept(
        &f,
        &author,
        vec![eep_return_commitment("c1", DealRole::QuoteAuthor, "eep_nf", 5_000)],
        exp,
        now + 5,
    )
    .await
    .unwrap();
    let mut row_nf: AgreementRow = get_row(&f.host, AGREEMENTS, &agr_nf).await.unwrap().unwrap();
    row_nf.state = Some(AgreementState::NotFormed);
    hooks::release_ended_of_row(&f.host, &ExtensionHooks, &row_nf, &f.master_did, now + 5).await;
    assert!(obligation.is_claimed("eep_nf", 1).is_none());
}
