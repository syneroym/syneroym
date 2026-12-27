//! The category a quote signs, read from the author's own catalog.

use std::collections::HashMap;

use serde_json::{Value, json};
use syneroym_identity::Identity;
use syneroym_roym_core::{
    deal::DealTerms, method::catalog::IntentKeyInput, testing::TestHost,
    transaction::derive_quote_id,
};

use super::{
    TestFixture,
    as_listed_fixture::{sign_offering, want_offering},
    eep::demand::{currency_terms_input, demand_quote_stubs},
    fixture,
    home_exchange::{hold_enquiry, input, stub_published},
    want_fixture::{
        intent_get_result, stub_catalog_missing, stub_catalog_transport_error,
        terms_input as bid_terms_input,
    },
};
use crate::app::{
    QUOTES, RecordPointerRow, disclosures, get_row,
    quote_ops::{self, QuoteDemandRef, QuoteSetInput, QuoteWantRef},
};

/// The own catalog holds these: intent id, kind and first category.
fn stub_intents(host: &TestHost, intents: &[(&str, &str, &str)]) {
    let now = host.now();
    let rows: HashMap<String, String> = intents
        .iter()
        .map(|(intent_id, kind, category)| {
            let mut payload = want_offering(now);
            payload.categories = vec![(*category).to_string()];
            let (envelope, _) = sign_offering(&Identity::generate().unwrap(), payload, now);
            let row = intent_get_result(&envelope, "rec", intent_id, kind, "active", now);
            ((*intent_id).to_string(), row)
        })
        .collect();
    host.on_call("catalog", "intent.get", move |params| {
        let asked: IntentKeyInput = serde_json::from_str(&params).unwrap();
        Ok(rows.get(&asked.intent_id).cloned().unwrap_or_else(|| "null".to_string()))
    });
}

/// An enquiry from a new customer about `intent_id`.
async fn enquiry_about(f: &TestFixture, intent_id: Option<&str>, found_at: Option<&str>) -> String {
    let peer = Identity::generate().unwrap();
    hold_enquiry(f, &peer, intent_id, found_at, f.host.now()).await
}

fn enquiry_quote(enquiry: &str, intent_id: Option<&str>) -> QuoteSetInput {
    let mut quote = input(enquiry, None);
    quote.terms.intent_id = intent_id.map(str::to_string);
    quote
}

fn demand_quote(intent_id: Option<&str>) -> QuoteSetInput {
    QuoteSetInput {
        enquiry_record_id: None,
        demand: Some(QuoteDemandRef { record_id: "rec_dmd_1".to_string() }),
        want: None,
        quote_id: None,
        expires_in_secs: 3_600,
        terms: currency_terms_input(5_000, intent_id),
    }
}

/// Sends the quote and answers its terms with the hidden fields revealed.
async fn signed_terms(f: &TestFixture, quote: QuoteSetInput) -> DealTerms {
    let now = f.host.now();
    let out = quote_ops::set_at(&f.host, quote, now).await.expect("quote");
    let pointer: RecordPointerRow =
        get_row(&f.host, QUOTES, &out.quote_id).await.unwrap().expect("pointer row");
    disclosures::load_quote(&f.host, &pointer.record_id, now).await.expect("held quote").terms
}

#[tokio::test]
async fn an_enquiry_quote_has_the_category_of_its_offering() {
    let f = fixture();
    stub_intents(&f.host, &[("int_offer", "offer", "plumbing")]);
    let enquiry = enquiry_about(&f, None, None).await;

    let terms = signed_terms(&f, enquiry_quote(&enquiry, Some("int_offer"))).await;

    assert_eq!(terms.category.as_deref(), Some("home-repair"));
}

#[tokio::test]
async fn a_bid_has_the_category_of_the_want_it_answers() {
    let f = fixture();
    let now = f.host.now();
    // The bidder's own offering is in another category and does not count.
    stub_intents(&f.host, &[("int_bidder_offer", "offer", "plumbing")]);
    f.host.on_call("conversation", "conversation.open", |_params| {
        Ok(json!({ "result": { "conversation_id": "conv_want_1" } }).to_string())
    });
    let peer = Identity::generate().unwrap();
    let mut want = want_offering(now);
    want.categories = vec!["gardening".to_string()];
    let (envelope, _) = sign_offering(&peer, want, now);
    let bid = QuoteSetInput {
        enquiry_record_id: None,
        demand: None,
        want: Some(QuoteWantRef { envelope }),
        quote_id: None,
        expires_in_secs: 3_600,
        terms: bid_terms_input(None),
    };

    let terms = signed_terms(&f, bid).await;

    assert_eq!(terms.category.as_deref(), Some("agriculture"));
}

#[tokio::test]
async fn a_demand_quote_has_the_category_of_the_demanded_offering() {
    let f = fixture();
    demand_quote_stubs(&f);
    stub_intents(&f.host, &[("int_tea", "offer", "plumbing"), ("int_other", "offer", "gardening")]);

    let terms = signed_terms(&f, demand_quote(Some("int_other"))).await;

    assert_eq!(terms.category.as_deref(), Some("home-repair"));
}

#[tokio::test]
async fn a_quote_has_no_category_without_an_offering_in_the_own_catalog() {
    let f = fixture();
    demand_quote_stubs(&f);
    stub_catalog_missing(&f.host);
    let enquiry = enquiry_about(&f, None, None).await;

    let unnamed = signed_terms(&f, enquiry_quote(&enquiry, None)).await;
    assert_eq!(unnamed.category, None);
    let second = enquiry_about(&f, None, None).await;
    let unknown = signed_terms(&f, enquiry_quote(&second, Some("int_gone"))).await;
    assert_eq!(unknown.category, None);
    let demanded = signed_terms(&f, demand_quote(None)).await;
    assert_eq!(demanded.category, None);
}

#[tokio::test]
async fn a_failed_catalog_read_refuses_the_quote_and_signs_nothing() {
    let f = fixture();
    let now = f.host.now();
    stub_catalog_transport_error(&f.host);
    let enquiry = enquiry_about(&f, None, None).await;

    let refused = quote_ops::set_at(&f.host, enquiry_quote(&enquiry, Some("int_offer")), now)
        .await
        .unwrap_err();

    assert_eq!(refused.error.unwrap().data.unwrap()["code"], "category-read-failed");
    let quote_id = derive_quote_id("conv_home_1", &f.master_did, 1).unwrap();
    let row: Option<RecordPointerRow> = get_row(&f.host, QUOTES, &quote_id).await.unwrap();
    assert!(row.is_none());
}

#[test]
fn a_caller_cannot_send_the_category() {
    let mut terms = serde_json::to_value(input("rec_enq", None).terms).unwrap();
    terms["category"] = json!("agriculture");
    let sent: Value =
        json!({ "enquiry_record_id": "rec_enq", "expires_in_secs": 3_600, "terms": terms });

    let refused = serde_json::from_value::<QuoteSetInput>(sent).unwrap_err();

    assert!(refused.to_string().contains("unknown field `category`"), "{refused}");
}

#[tokio::test]
async fn an_enquiry_quote_takes_the_offering_the_customer_asked_about() {
    let f = fixture();
    let found = "did:key:zExchangeFound";
    stub_intents(&f.host, &[("int_asked", "offer", "plumbing")]);
    stub_published(
        &f.host,
        Ok(&json!({"result": {"rows": [{
            "address": found,
            "record_id": "rec_x",
            "published_at_secs": f.host.now(),
            "withdrawn": false,
        }]}})
        .to_string()),
    );
    let enquiry = enquiry_about(&f, Some("int_asked"), Some(found)).await;

    let terms = signed_terms(&f, enquiry_quote(&enquiry, None)).await;

    assert_eq!(terms.intent_id.as_deref(), Some("int_asked"));
    assert_eq!(terms.category.as_deref(), Some("home-repair"));
    assert_eq!(terms.home_exchange.as_deref(), Some(found));
}

#[tokio::test]
async fn the_offering_the_author_names_wins_over_the_enquiry() {
    let f = fixture();
    stub_intents(
        &f.host,
        &[("int_asked", "offer", "plumbing"), ("int_named", "offer", "gardening")],
    );
    let enquiry = enquiry_about(&f, Some("int_asked"), None).await;

    let terms = signed_terms(&f, enquiry_quote(&enquiry, Some("int_named"))).await;

    assert_eq!(terms.intent_id.as_deref(), Some("int_named"));
    assert_eq!(terms.category.as_deref(), Some("agriculture"));
}

#[tokio::test]
async fn an_enquiry_id_that_is_not_an_own_offering_is_not_copied() {
    let f = fixture();
    stub_intents(&f.host, &[("int_want", "want", "plumbing")]);

    for asked in ["int_unknown", "int_want"] {
        let enquiry = enquiry_about(&f, Some(asked), None).await;
        let terms = signed_terms(&f, enquiry_quote(&enquiry, None)).await;
        assert_eq!(terms.intent_id, None, "{asked}");
        assert_eq!(terms.category, None, "{asked}");
    }
}
