//! What a filed receipt half must prove about the quote: its terms are the
//! quote's own terms.

use serde_json::json;
use syneroym_roym_core::{
    card::{self, CARD_CONTENT_TYPE},
    clock,
    record::RECORD_AGREEMENT_RECEIPT,
    transaction::{AGREEMENT_RECEIPT_VERSION, DealRole},
};

use super::helpers::{build_and_sign_enquiry, make_receipt_half};
use crate::app::{
    AGREEMENT_PROGRESS, AGREEMENTS, AgreementRow, CARDS, CardRow, ENQUIRY_HISTORY, disclosures,
    get_row, put_bytes,
    quote_ops::{self, QuoteSetInput},
    sync,
    tests::fixture,
};

/// The counterparty's node keeps the quote, but a half whose terms differ is
/// stored as a refused card and changes no deal state.
#[tokio::test]
async fn a_half_whose_terms_differ_is_not_filed() {
    let author_fix = fixture();
    let cp_fix = fixture();
    let now = clock::now_secs();

    let (enq_rec, enq_env) = build_and_sign_enquiry(&cp_fix.master, now);
    put_bytes(&author_fix.host, ENQUIRY_HISTORY, &enq_rec, enq_env.as_bytes())
        .await
        .expect("store enquiry on the author");
    put_bytes(&cp_fix.host, ENQUIRY_HISTORY, &enq_rec, enq_env.as_bytes())
        .await
        .expect("store enquiry on the counterparty");

    let quote_res = quote_ops::set_at(
        &author_fix.host,
        QuoteSetInput {
            want: None,
            enquiry_record_id: Some(enq_rec),
            demand: None,
            quote_id: None,
            expires_in_secs: 3600,
            terms: super::helpers::sample_terms_input("Service terms"),
        },
        now,
    )
    .await
    .expect("set quote");

    let body = author_fix.host.sent_cards().last().expect("the quote card").clone();
    let msg = json!({
        "id": "msg_quote_terms",
        "body": body,
        "sender_timestamp_ms": (now * 1000) as i64,
    });
    let quote_filed =
        sync::file_incoming_card(&cp_fix.host, &msg, "conv_1", now, &cp_fix.master_did)
            .await
            .expect("file quote");
    assert!(quote_filed.filed && !quote_filed.refused);

    let held = disclosures::load_quote(&cp_fix.host, &quote_res.record_id, now)
        .await
        .expect("load the held quote");

    // One visible field changes, so the terms check is the first that fails.
    let mut changed = held.signed.terms.clone();
    changed.currency = "USD".to_string();
    let (some_record, half_env) = make_receipt_half(
        &author_fix.master,
        DealRole::QuoteAuthor,
        &cp_fix.master_did,
        &author_fix.master_did,
        &quote_res.record_id,
        &changed,
        now + 5,
    );
    assert_ne!(some_record, quote_res.record_id, "the half has its own record id");
    let half_body =
        card::card_body(RECORD_AGREEMENT_RECEIPT, AGREEMENT_RECEIPT_VERSION, &half_env, &[])
            .expect("receipt card body");
    let half_msg = json!({
        "id": "msg_half_terms",
        "body": half_body,
        "content_type": CARD_CONTENT_TYPE,
        "sender_timestamp_ms": ((now + 5) * 1000) as i64,
    });
    let filed =
        sync::file_incoming_card(&cp_fix.host, &half_msg, "conv_1", now + 5, &cp_fix.master_did)
            .await
            .expect("file half");
    assert!(filed.filed, "the card row is kept for the thread");
    assert!(filed.refused, "a half with other terms is refused");

    let row: CardRow =
        get_row(&cp_fix.host, CARDS, "msg_half_terms").await.expect("read card").expect("card row");
    assert_eq!(row.reason.as_deref(), Some("terms differ from the quote"));

    let agreement: Option<AgreementRow> =
        get_row(&cp_fix.host, AGREEMENTS, &quote_res.record_id).await.expect("read agreement");
    assert!(agreement.is_none(), "no agreement row is created");
    let snapshot: Option<serde_json::Value> =
        get_row(&cp_fix.host, AGREEMENT_PROGRESS, &format!("snapshot:{}:1", quote_res.record_id))
            .await
            .expect("read snapshot");
    assert!(snapshot.is_none(), "no progress snapshot is written");
}
