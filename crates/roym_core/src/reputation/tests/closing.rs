//! Withdrawals, receipts and the key of a deal.

use serde_json::json;
use syneroym_signed_record::RecordDraft;

use super::support::{check_all, resign, work_deal};
use crate::{
    deal::transition::CommitmentState,
    record::{RECORD_EXCHANGE_RECEIPT, RECORD_WITHDRAWAL},
    reputation::{
        check::{self, ExpectedReceipt, OpenedEvidence},
        records::{ExchangeReceiptPayload, WithdrawalLabel, deal_key},
    },
    testing::deal::{DealFixture, EvidenceOptions, Party},
    transaction::DealRole,
};

fn evidence(deal: &DealFixture) -> OpenedEvidence {
    let options = EvidenceOptions {
        records: vec![deal.snapshot(2, &deal.all(CommitmentState::Claimed))],
        ..EvidenceOptions::default()
    };
    let envelope = deal.evidence(DealRole::QuoteAuthor, options);
    check_all(&envelope, DealFixture::now()).expect("the evidence passes");
    check::open_evidence(&envelope, DealFixture::now()).unwrap()
}

fn check_text(withdrawal: &str, against: &OpenedEvidence) -> Result<(), &'static str> {
    check::open_withdrawal(withdrawal, DealFixture::now())
        .and_then(|opened| check::check_withdrawal(&opened, against))
        .map_err(|e| e.code())
}

#[test]
fn every_label_withdraws_the_publishers_record() {
    let deal = work_deal();
    let against = evidence(&deal);
    let labels = [
        WithdrawalLabel::SettledOtherwise,
        WithdrawalLabel::Forgiven,
        WithdrawalLabel::ComplaintWithdrawn,
    ];

    for label in labels {
        let withdrawal = deal.withdrawal(DealRole::QuoteAuthor, label);
        assert_eq!(check_text(&withdrawal, &against), Ok(()));
    }
}

#[test]
fn a_withdrawal_that_does_not_fit_is_refused() {
    let deal = work_deal();
    let against = evidence(&deal);
    let good = deal.withdrawal(DealRole::QuoteAuthor, WithdrawalLabel::Forgiven);
    let change = |edit: fn(&mut serde_json::Value)| resign(&deal.author, &good, edit);

    let unknown_label = change(|p| p["label"] = json!("changed-my-mind"));
    let opinion = change(|p| p["target"] = json!("opinion"));
    let other_agreement = change(|p| p["agreement"] = json!("rec_other"));
    let by_counterparty = resign(&deal.counterparty, &good, |_| {});
    let other_subject = {
        let envelope = syneroym_signed_record::Envelope::from_json(&good).unwrap();
        let mut payload = envelope.payload.clone();
        payload["subject_did"] = json!("did:key:zOther");
        deal.author.sign_draft(RecordDraft {
            version: 1,
            record_type: RECORD_WITHDRAWAL.to_string(),
            subject: "did:key:zOther".to_string(),
            payload,
            expires_at_secs: None,
            supersedes: None,
        })
    };

    assert_eq!(check_text(&unknown_label, &against), Err("record-refused"));
    assert_eq!(check_text(&opinion, &against), Err("record-not-allowed"));
    assert_eq!(check_text(&other_agreement, &against), Err("no-such-record"));
    assert_eq!(check_text(&by_counterparty, &against), Err("no-such-record"));
    assert_eq!(check_text(&other_subject, &against), Err("no-such-record"));
}

fn receipt_of(owner: &Party, record_type: &str, record_id: &str, exchange: &str) -> String {
    let payload = ExchangeReceiptPayload {
        record_id: record_id.to_string(),
        subject_did: "did:key:zSubject".to_string(),
        agreement: "rec_agreement".to_string(),
        received_at_secs: 10,
        exchange: exchange.to_string(),
    };
    owner.sign(record_type, 1, "did:key:zSubject", serde_json::to_value(&payload).unwrap())
}

#[test]
fn a_receipt_proves_only_what_it_names() {
    let owner = Party::new();
    let good = receipt_of(&owner, RECORD_EXCHANGE_RECEIPT, "rec_one", "did:key:zExchange");
    let expect = ExpectedReceipt {
        record_id: "rec_one",
        exchange: "did:key:zExchange",
        issuer_did: &owner.did,
    };
    let now = DealFixture::now();
    let code = |envelope: &str, expect: &ExpectedReceipt<'_>| {
        check::check_receipt(envelope, expect, now).err().map(|e| e.code())
    };

    assert_eq!(code(&good, &expect), None);
    let stranger = Party::new();
    let cases = [
        receipt_of(&owner, RECORD_EXCHANGE_RECEIPT, "rec_two", "did:key:zExchange"),
        receipt_of(&owner, RECORD_EXCHANGE_RECEIPT, "rec_one", "did:key:zOther"),
        receipt_of(&stranger, RECORD_EXCHANGE_RECEIPT, "rec_one", "did:key:zExchange"),
        receipt_of(&owner, "evidence", "rec_one", "did:key:zExchange"),
        good.replace("\"received_at_secs\":10", "\"received_at_secs\":11"),
    ];
    for envelope in cases {
        assert_eq!(code(&envelope, &expect), Some("receipt-not-valid"));
    }
}

#[test]
fn the_deal_key_does_not_depend_on_the_order_of_the_parties() {
    let (a, b) = ("did:key:zA", "did:key:zB");

    assert_eq!(deal_key("rec_one", a, b), deal_key("rec_one", b, a));
    assert_ne!(deal_key("rec_one", a, b), deal_key("rec_two", a, b));
    assert_ne!(deal_key("rec_one", a, b), deal_key("rec_one", a, "did:key:zC"));
}
