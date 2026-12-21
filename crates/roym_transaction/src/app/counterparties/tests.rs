use syneroym_roym_core::{
    deal::{DealTerms, LocalText},
    lang::LangTag,
    testing::TestHost,
};

use super::{CounterpartiesInput, counterparties};
use crate::app::{AGREEMENTS, AgreementRow, put_row};

fn row(id: &str, counterparty: &str, updated_at_secs: u64) -> AgreementRow {
    let text = |value: &str| LocalText::plain(LangTag::parse_canonical("en").unwrap(), value);
    AgreementRow {
        quote_record_id: id.to_string(),
        quote_id: format!("q_{id}"),
        conversation: "conv".to_string(),
        counterparty_did: counterparty.to_string(),
        quote_author_did: "did:key:zOwner".to_string(),
        terms: DealTerms {
            currency: "EUR".to_string(),
            quote_expires_at_secs: 9_999_999,
            home_exchange: None,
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
    let host = TestHost::default();
    put_row(&host, AGREEMENTS, "rec_a", &row("rec_a", "did:key:zA", 100)).await.unwrap();
    put_row(&host, AGREEMENTS, "rec_b", &row("rec_b", "did:key:zB", 300)).await.unwrap();
    put_row(&host, AGREEMENTS, "rec_c", &row("rec_c", "did:key:zA", 200)).await.unwrap();

    let out = counterparties(&host, CounterpartiesInput { limit: None }).await.unwrap();
    assert_eq!(out.dids, vec!["did:key:zB", "did:key:zA"]);
    let limited = counterparties(&host, CounterpartiesInput { limit: Some(1) }).await.unwrap();
    assert_eq!(limited.dids, vec!["did:key:zB"]);
    let capped = counterparties(&host, CounterpartiesInput { limit: Some(9_999) }).await.unwrap();
    assert_eq!(capped.dids.len(), 2);
}
