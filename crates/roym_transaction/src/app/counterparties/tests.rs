use syneroym_roym_core::{
    deal::{DealTerms, LocalText},
    lang::LangTag,
    transaction::ReceiptHalf,
};

use super::{CounterpartiesInput, counterparties};
use crate::app::{AGREEMENTS, AgreementRow, put_row, tests::fixture};

fn row(id: &str, quote_author: &str, counterparty: &str, updated_at_secs: u64) -> AgreementRow {
    let text = |value: &str| LocalText::plain(LangTag::parse_canonical("en").unwrap(), value);
    AgreementRow {
        quote_record_id: id.to_string(),
        quote_id: format!("q_{id}"),
        conversation: "conv".to_string(),
        counterparty_did: counterparty.to_string(),
        quote_author_did: quote_author.to_string(),
        terms: DealTerms {
            currency: "EUR".to_string(),
            quote_expires_at_secs: 9_999_999,
            home_exchange: None,
            category: None,
            commitments: Vec::new(),
            intent_id: None,
            scope: text("Scope"),
            cancellation_terms: text("Cancel"),
            refund_terms: text("Refund"),
            dispute_path: text("Dispute"),
        },
        state: None,
        state_reason: None,
        cancel_reason: None,
        seq: None,
        commitments: Vec::new(),
        agreed_at_secs: None,
        counterparty: None,
        quote_author: None,
        formed_as: None,
        updated_at_secs,
    }
}

#[tokio::test]
async fn counterparties_are_distinct_newest_first_and_limited() {
    let f = fixture();
    let (host, owner) = (&f.host, f.master_did.as_str());
    put_row(host, AGREEMENTS, "rec_a", &row("rec_a", owner, "did:key:zA", 100)).await.unwrap();
    put_row(host, AGREEMENTS, "rec_b", &row("rec_b", owner, "did:key:zB", 300)).await.unwrap();
    put_row(host, AGREEMENTS, "rec_c", &row("rec_c", owner, "did:key:zA", 200)).await.unwrap();

    let out = counterparties(host, CounterpartiesInput { limit: None, formed_only: false })
        .await
        .unwrap();
    assert_eq!(out.dids, vec!["did:key:zB", "did:key:zA"]);
    let limited = counterparties(host, CounterpartiesInput { limit: Some(1), formed_only: false })
        .await
        .unwrap();
    assert_eq!(limited.dids, vec!["did:key:zB"]);
    let capped =
        counterparties(host, CounterpartiesInput { limit: Some(9_999), formed_only: false })
            .await
            .unwrap();
    assert_eq!(capped.dids.len(), 2);
}

#[tokio::test]
async fn counterparties_name_the_other_party_on_both_sides_of_a_deal() {
    let f = fixture();
    let (host, owner) = (&f.host, f.master_did.as_str());
    // The owner sells to zA, then buys from zProvider, then buys from zA.
    put_row(host, AGREEMENTS, "rec_a", &row("rec_a", owner, "did:key:zA", 100)).await.unwrap();
    let bought = row("rec_b", "did:key:zProvider", owner, 200);
    put_row(host, AGREEMENTS, "rec_b", &bought).await.unwrap();
    put_row(host, AGREEMENTS, "rec_c", &row("rec_c", "did:key:zA", owner, 300)).await.unwrap();

    let out = counterparties(host, CounterpartiesInput { limit: None, formed_only: false })
        .await
        .unwrap();
    assert_eq!(out.dids, vec!["did:key:zA", "did:key:zProvider"]);
}

#[tokio::test]
async fn formed_only_leaves_out_a_deal_that_one_side_has_not_signed() {
    let f = fixture();
    let (host, owner) = (&f.host, f.master_did.as_str());
    let half = |issuer: &str| ReceiptHalf {
        envelope: String::new(),
        record_id: format!("half_{issuer}"),
        issuer: issuer.to_string(),
        issued_at_secs: 1,
    };
    let mut formed = row("rec_a", owner, "did:key:zFormed", 100);
    formed.counterparty = Some(half("did:key:zFormed"));
    formed.quote_author = Some(half(owner));
    let mut quoted = row("rec_b", owner, "did:key:zQuoted", 200);
    quoted.quote_author = Some(half(owner));
    let mut accepted = row("rec_c", "did:key:zAccepted", owner, 300);
    accepted.counterparty = Some(half(owner));
    for row in [&formed, &quoted, &accepted] {
        put_row(host, AGREEMENTS, &row.quote_record_id, row).await.unwrap();
    }

    let input = CounterpartiesInput { limit: None, formed_only: true };
    let out = counterparties(host, input).await.unwrap();

    assert_eq!(out.dids, vec!["did:key:zFormed"]);
}
