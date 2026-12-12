use serde_json::json;
use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::{
    clock,
    deal::{Commitment, CommitmentKind, DealTerms, Details, ExtensionRef, LocalText, ResourceKind},
    intent::derive_slot_id,
    lang::LangTag,
    progress::{
        self as core_progress, AgreementProgressPayload, AgreementState, CancelReason, FormedAs,
    },
    record::{Envelope, RECORD_AGREEMENT_RECEIPT, RECORD_QUOTE, RecordDraft},
    testing::sd::{PlainQuote, conceal_quote},
    transaction::{
        AGREEMENT_RECEIPT_VERSION, AgreementReceiptPayload, Answers, DealRole, ReceiptHalf,
        SignedTerms, TimeWindow, derive_quote_id,
    },
};
use z32;

use super::fixture;
use crate::app::{
    AGREEMENT_PROGRESS, AGREEMENTS, AgreementRow,
    decide::{SnapshotRow, snapshot_id},
    disclosures, ensure_collections,
    fulfilment_ops::{self, FulfilmentSignInput},
    get_row,
    hooks::{ExtensionHooks, HoldDeal, Reservations},
    progress,
    progress_ops::{self, AgreementCancelInput},
    put_row,
};

fn make_service_commitment(id: &str) -> Commitment {
    Commitment {
        commitment_id: id.to_string(),
        giver: DealRole::QuoteAuthor,
        resource_kind: ResourceKind::GoodsOrService,
        kind: CommitmentKind::Fulfilment,
        extension: None,
        after: vec![],
        description: LocalText::plain(
            LangTag::parse_canonical("en").expect("parse lang"),
            "Piano lesson",
        ),
        declared_value_minor: 5000,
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

fn make_slot_commitment(
    id: &str,
    intent_id: &str,
    start_secs: u64,
    end_secs: u64,
) -> (Commitment, String) {
    let slot_id = derive_slot_id(intent_id, start_secs, end_secs).expect("derive slot id");
    let commitment = Commitment {
        commitment_id: id.to_string(),
        giver: DealRole::QuoteAuthor,
        resource_kind: ResourceKind::ServiceInSlot,
        kind: CommitmentKind::Fulfilment,
        extension: Some(ExtensionRef { id: "scheduling".to_string(), version: 1 }),
        after: vec![],
        description: LocalText::plain(
            LangTag::parse_canonical("en").expect("parse lang"),
            "Piano lesson in slot",
        ),
        declared_value_minor: 5000,
        details: Some(Details {
            extension: "scheduling".to_string(),
            schema: "scheduling/slot@1".to_string(),
            data: json!({ "intent_id": intent_id, "slot_id": slot_id }),
            extra: vec![],
        }),
        window: Some(TimeWindow { earliest_secs: start_secs, latest_secs: end_secs }),
        location: None,
        payee: None,
        payment_methods: None,
        tax_minor: None,
        fees_minor: None,
        eep: None,
    };
    (commitment, slot_id)
}

fn make_receipt_half(
    signer: &Identity,
    role: DealRole,
    quote_record_id: &str,
    terms: &SignedTerms,
    counterparty_did: &str,
    quote_author_did: &str,
    now: u64,
) -> ReceiptHalf {
    let signer_did = substrate::derive_did_key(&signer.public_key());
    let payload = AgreementReceiptPayload {
        quote_record_id: quote_record_id.to_string(),
        counterparty_did: counterparty_did.to_string(),
        quote_author_did: quote_author_did.to_string(),
        role,
        terms: terms.clone(),
        viewed_lang: LangTag::parse_canonical("en").expect("parse lang"),
        viewed_via_mt: false,
    };
    let draft = RecordDraft {
        version: AGREEMENT_RECEIPT_VERSION,
        record_type: RECORD_AGREEMENT_RECEIPT.to_string(),
        subject: quote_record_id.to_string(),
        payload: serde_json::to_value(&payload).expect("payload to value"),
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) =
        Envelope::unsigned(draft, signer_did.clone(), None, now).expect("draft envelope");
    let sig = signer.sign(&bytes).to_bytes();
    env.attach_signature(z32::encode(&sig)).expect("attach signature");
    let envelope_json = env.to_json().expect("envelope to json");
    let record_id = env.record_id().expect("record id");
    ReceiptHalf { record_id, envelope: envelope_json, issuer: signer_did, issued_at_secs: now }
}

pub(super) async fn store_open_snapshot(
    fix: &super::TestFixture,
    quote_record_id: &str,
    terms: &DealTerms,
    counterparty_did: &str,
    agreed_at: u64,
) -> AgreementProgressPayload {
    let snap1_payload = core_progress::open(
        quote_record_id.to_string(),
        "conv_1".to_string(),
        counterparty_did.to_string(),
        fix.master_did.clone(),
        terms,
        FormedAs::Quote,
        None,
    );
    let (snap1_env, snap1_rec_id) =
        progress::sign(&fix.host, &snap1_payload).await.expect("sign snapshot 1");
    let snap_key = snapshot_id(quote_record_id, 1);
    let snap_row = SnapshotRow {
        seq: 1,
        agreement: quote_record_id.to_string(),
        conversation: "conv_1".to_string(),
        snapshot: snap1_payload.clone(),
        envelope: snap1_env,
        record_id: snap1_rec_id,
        message_id: None,
        stored_at_secs: agreed_at,
    };
    put_row(&fix.host, AGREEMENT_PROGRESS, &snap_key, &snap_row).await.expect("put snapshot row");
    snap1_payload
}

async fn setup_agreed_deal(
    fix: &super::TestFixture,
    counterparty: &Identity,
    commitments: Vec<Commitment>,
    agreed_at: u64,
) -> (String, DealTerms) {
    ensure_collections(&fix.host).await.expect("ensure collections");

    let counterparty_did = substrate::derive_did_key(&counterparty.public_key());
    let quote_record_id = "rec_quote_cancel_test_1".to_string();
    let quote_id = derive_quote_id("conv_1", &fix.master_did, 1).expect("derive quote id");

    let terms = DealTerms {
        currency: "EUR".to_string(),
        commitments,
        home_exchange: None,
        intent_id: None,
        scope: LocalText::plain(LangTag::parse_canonical("en").expect("parse lang"), "Lesson deal"),
        cancellation_terms: LocalText::plain(
            LangTag::parse_canonical("en").expect("parse lang"),
            "24h notice",
        ),
        refund_terms: LocalText::plain(
            LangTag::parse_canonical("en").expect("parse lang"),
            "Full refund",
        ),
        dispute_path: LocalText::plain(
            LangTag::parse_canonical("en").expect("parse lang"),
            "Arbitration",
        ),
        quote_expires_at_secs: agreed_at + 3600,
    };

    let plain = PlainQuote {
        quote_id: quote_id.clone(),
        conversation: "conv_1".to_string(),
        sequence: 1,
        answers: Answers::Enquiry { record_id: "rec_enq_1".to_string() },
        counterparty_did: counterparty_did.clone(),
        terms: terms.clone(),
    };
    let (payload, disclosures) = conceal_quote(plain, 1);
    disclosures::store(&fix.host, &quote_record_id, RECORD_QUOTE, &disclosures, agreed_at)
        .await
        .unwrap();

    let author_half = make_receipt_half(
        &fix.master,
        DealRole::QuoteAuthor,
        &quote_record_id,
        &payload.terms,
        &counterparty_did,
        &fix.master_did,
        agreed_at,
    );
    let counterparty_half = make_receipt_half(
        counterparty,
        DealRole::Counterparty,
        &quote_record_id,
        &payload.terms,
        &counterparty_did,
        &fix.master_did,
        agreed_at,
    );

    let snap1_payload =
        store_open_snapshot(fix, &quote_record_id, &terms, &counterparty_did, agreed_at).await;

    let agr_row = AgreementRow {
        quote_record_id: quote_record_id.clone(),
        formed_as: None,
        quote_id,
        conversation: "conv_1".to_string(),
        counterparty_did: counterparty_did.clone(),
        quote_author_did: fix.master_did.clone(),
        terms: terms.clone(),
        agreed_at_secs: Some(agreed_at),
        counterparty: Some(counterparty_half),
        quote_author: Some(author_half),
        state: Some(AgreementState::Agreed),
        state_reason: None,
        cancel_reason: None,
        seq: Some(1),
        commitments: snap1_payload.commitments,
        updated_at_secs: agreed_at,
    };
    put_row(&fix.host, AGREEMENTS, &quote_record_id, &agr_row).await.expect("put agreement row");

    (quote_record_id, terms)
}

#[tokio::test]
async fn cancel_is_refused_once_a_commitment_moved() {
    let fix = fixture();
    let counterparty = Identity::generate().expect("generate counterparty");
    let agreed_at = clock::now_secs();
    let (agreement, _terms) =
        setup_agreed_deal(&fix, &counterparty, vec![make_service_commitment("c1")], agreed_at)
            .await;

    // Giver signs fulfilment -> commitment moves to Claimed
    fulfilment_ops::sign_at(
        &fix.host,
        FulfilmentSignInput {
            agreement: agreement.clone(),
            commitment_id: "c1".to_string(),
            settlement_note: None,
        },
        agreed_at + 10,
    )
    .await
    .expect("sign fulfilment");

    // Attempting to cancel an agreement after commitment moved is refused
    let err = progress_ops::cancel_at(
        &fix.host,
        AgreementCancelInput {
            agreement: agreement.clone(),
            reason: CancelReason::ScheduleConflict,
        },
        agreed_at + 20,
    )
    .await
    .unwrap_err();

    assert!(err.error.unwrap().message.contains("commitment-moved"));
}

#[tokio::test]
async fn cancel_by_the_counterparty_is_refused() {
    let fix = fixture();
    let counterparty = Identity::generate().expect("generate counterparty");
    let cp_did = substrate::derive_did_key(&counterparty.public_key());
    let agreed_at = clock::now_secs();
    let (agreement, _terms) =
        setup_agreed_deal(&fix, &counterparty, vec![make_service_commitment("c1")], agreed_at)
            .await;

    // The counterparty's node holds the deal, but its own person did not write
    // the quote.
    let mut row: AgreementRow = get_row(&fix.host, AGREEMENTS, &agreement)
        .await
        .expect("read agreement")
        .expect("agreement row");
    row.quote_author_did = cp_did.clone();
    put_row(&fix.host, AGREEMENTS, &agreement, &row).await.expect("store agreement");

    let err = progress_ops::cancel_at(
        &fix.host,
        AgreementCancelInput { agreement: agreement.clone(), reason: CancelReason::CannotDeliver },
        agreed_at + 10,
    )
    .await
    .unwrap_err();
    assert!(err.error.unwrap().message.contains("quote-author-only"));

    let after: AgreementRow = get_row(&fix.host, AGREEMENTS, &agreement)
        .await
        .expect("read agreement")
        .expect("agreement row");
    assert_eq!(after.state, Some(AgreementState::Agreed));
    assert_eq!(after.seq, Some(1), "a refused cancel writes no snapshot");
}

#[tokio::test]
async fn cancel_releases_writer_seat_holds() {
    let fix = fixture();
    let counterparty = Identity::generate().expect("generate counterparty");
    let agreed_at = clock::now_secs();

    let (comm, slot_id) = make_slot_commitment("c1", "int_music", agreed_at + 100, agreed_at + 200);
    let (agreement, terms) = setup_agreed_deal(&fix, &counterparty, vec![comm], agreed_at).await;
    let commitment = &terms.commitments[0];

    // Reserve seat & confirm hold for the writer
    let row: AgreementRow = get_row(&fix.host, AGREEMENTS, &agreement).await.unwrap().unwrap();
    let deal_info = HoldDeal::of(&row);
    ExtensionHooks.reserve(&fix.host, &deal_info, commitment).await.expect("reserve seat");
    ExtensionHooks.confirm(&fix.host, &deal_info, commitment).await.expect("confirm seat");
    assert!(fix.scheduling.is_confirmed(&agreement, "c1"));
    assert_eq!(fix.scheduling.held_seats(&slot_id), 1);

    // Cancel agreement while commitments are still open
    let updated = progress_ops::cancel_at(
        &fix.host,
        AgreementCancelInput { agreement: agreement.clone(), reason: CancelReason::CannotDeliver },
        agreed_at + 10,
    )
    .await
    .expect("cancel agreement");

    assert_eq!(updated.state, Some(AgreementState::Cancelled));

    // Holds and seats must be released
    assert!(fix.scheduling.is_released(&agreement, "c1"), "hold must be released on cancel");
    assert_eq!(fix.scheduling.held_seats(&slot_id), 0, "seat must be freed on cancel");
}
