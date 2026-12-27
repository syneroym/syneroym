//! The home exchange of a quote that answers a demand.

use std::collections::HashMap;

use serde_json::{Value, json};
use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::{
    card,
    deal::{CommitmentKind, ResourceKind, transition::CommitmentState},
    eep::requests::PriceCheck,
    method::obligation::IssuedIn,
    record::RECORD_QUOTE,
    transaction::{DealRole, QUOTE_VERSION},
};

use super::{
    super::{
        TestFixture,
        as_listed_fixture::{sign_offering, want_offering},
        fixture,
    },
    AGREEMENT, agreed_row,
    demand::{
        currency_terms_input, demand_quote_stubs, demand_view_json, mock_cards, sign_demand_quote,
    },
};
use crate::app::{
    AGREEMENTS, AgreementRow, QUOTES, RecordPointerRow, disclosures, ensure_collections, get_row,
    put_row,
    quote_ops::{self, QuoteDemandRef, QuoteSetInput},
    sync::{self, SyncInput},
    thread::{self, ThreadInput},
};

const ISSUING_EXCHANGE: &str = "did:key:zIssuingExchange";
const NOT_HELD: &str = "the deal that issued this EEP is not held here";

fn issued_in_first_commitment() -> IssuedIn {
    IssuedIn { agreement: AGREEMENT.to_string(), commitment_id: "c1".to_string() }
}

/// A formed deal in which this node's owner issued the EEP to the holder.
fn issuing_row(f: &TestFixture, home_exchange: Option<&str>) -> AgreementRow {
    let mut row = agreed_row(
        &f.master_did,
        "did:key:zHolder",
        DealRole::QuoteAuthor,
        CommitmentState::Fulfilled,
    );
    row.terms.home_exchange = home_exchange.map(str::to_string);
    row
}

/// Makes the obligation service name `issued_in` for the demanded EEP, and
/// holds `row` as this node's copy of the deal.
async fn hold_demand(f: &TestFixture, issued_in: Option<IssuedIn>, row: Option<AgreementRow>) {
    demand_quote_stubs(f);
    let issuer = f.master_did.clone();
    f.host.on_call("obligation", "demand.get", move |_params| {
        let mut view =
            demand_view_json("rec_dmd_1", "issuer", "received", &issuer, "did:key:zHolder");
        view["issued_in"] = json!(issued_in);
        Ok(json!({ "result": view }).to_string())
    });
    ensure_collections(&f.host).await.unwrap();
    if let Some(row) = row {
        put_row(&f.host, AGREEMENTS, AGREEMENT, &row).await.unwrap();
    }
}

fn demand_quote(home_exchange: Option<&str>) -> QuoteSetInput {
    let mut terms = currency_terms_input(5_000, None);
    terms.home_exchange = home_exchange.map(str::to_string);
    QuoteSetInput {
        enquiry_record_id: None,
        demand: Some(QuoteDemandRef { record_id: "rec_dmd_1".to_string() }),
        want: None,
        quote_id: None,
        expires_in_secs: 3_600,
        terms,
    }
}

/// The warnings of the sent quote and the home exchange it signed.
async fn send_quote(f: &TestFixture) -> (Vec<String>, Option<String>) {
    let now = f.host.now();
    let out = quote_ops::set_at(&f.host, demand_quote(None), now).await.expect("quote");
    let pointer: RecordPointerRow =
        get_row(&f.host, QUOTES, &out.quote_id).await.unwrap().expect("pointer row");
    let held = disclosures::load_quote(&f.host, &pointer.record_id, now).await.expect("held");
    (out.warnings, held.terms.home_exchange)
}

#[tokio::test]
async fn a_demand_quote_names_the_exchange_of_the_issuing_deal() {
    let f = fixture();
    let row = issuing_row(&f, Some(ISSUING_EXCHANGE));
    hold_demand(&f, Some(issued_in_first_commitment()), Some(row)).await;

    let (warnings, home) = send_quote(&f).await;

    assert_eq!(home.as_deref(), Some(ISSUING_EXCHANGE));
    assert_eq!(warnings, Vec::<String>::new());
}

#[tokio::test]
async fn a_demand_quote_names_no_exchange_when_the_issuing_deal_named_none() {
    let f = fixture();
    let row = issuing_row(&f, None);
    hold_demand(&f, Some(issued_in_first_commitment()), Some(row)).await;

    let (warnings, home) = send_quote(&f).await;

    assert_eq!(home, None);
    assert_eq!(warnings, Vec::<String>::new());
}

/// Each case changes one thing that makes the named deal the issuing one.
fn not_the_issuing_deal(f: &TestFixture) -> Vec<(&'static str, Option<IssuedIn>, AgreementRow)> {
    let row = || issuing_row(f, Some(ISSUING_EXCHANGE));
    let named = || Some(issued_in_first_commitment());
    let mut one_half = row();
    one_half.counterparty = None;
    let mut not_an_issue = row();
    not_an_issue.terms.commitments[0].kind = CommitmentKind::Fulfilment;
    not_an_issue.terms.commitments[0].resource_kind = ResourceKind::GoodsOrService;
    not_an_issue.terms.commitments[0].eep = None;
    let mut another_issuer = row();
    another_issuer.terms.commitments[0].giver = DealRole::Counterparty;
    let unknown_commitment =
        IssuedIn { agreement: AGREEMENT.to_string(), commitment_id: "c9".to_string() };
    let other_agreement =
        IssuedIn { agreement: "rec_other".to_string(), commitment_id: "c1".to_string() };
    vec![
        ("no issued_in", None, row()),
        ("no row", Some(other_agreement), row()),
        ("one half only", named(), one_half),
        ("unknown commitment", Some(unknown_commitment), row()),
        ("not an eep-issue", named(), not_an_issue),
        ("another issuer", named(), another_issuer),
    ]
}

#[tokio::test]
async fn a_demand_quote_warns_when_the_issuing_deal_is_not_held() {
    for case in 0..6 {
        let f = fixture();
        let (name, issued_in, row) = not_the_issuing_deal(&f).swap_remove(case);
        hold_demand(&f, issued_in, Some(row)).await;

        let (warnings, home) = send_quote(&f).await;

        assert_eq!(home, None, "{name}");
        assert_eq!(warnings, vec![NOT_HELD.to_string()], "{name}");
    }
}

#[tokio::test]
async fn an_input_home_exchange_for_a_demand_is_refused() {
    let f = fixture();
    hold_demand(&f, None, None).await;

    let refused = quote_ops::set_at(&f.host, demand_quote(Some("did:key:zInput")), f.host.now())
        .await
        .unwrap_err();

    assert_eq!(refused.error.unwrap().data.unwrap()["code"], "home-exchange-set-by-node");
}

/// The holder's node: a demand it sent to `issuer_did`, and its copy of the
/// deal in which that person issued the EEP.
async fn hold_sent_demand(f: &TestFixture, issuer_did: &str) {
    let mut demanded = want_offering(f.host.now());
    demanded.categories = vec!["gardening".to_string()];
    let (intent, _) = sign_offering(&Identity::generate().unwrap(), demanded, f.host.now());
    let mut view = demand_view_json("rec_dmd_1", "holder", "sent", issuer_did, &f.master_did);
    view["issued_in"] = json!(issued_in_first_commitment());
    view["intent_envelope"] = json!(intent);
    f.host.on_call("obligation", "demand.get", move |_params| {
        Ok(json!({ "result": view }).to_string())
    });
    f.host.on_call("obligation", "demand.answered", |_params| {
        Ok(json!({ "result": PriceCheck::NotChecked }).to_string())
    });
    ensure_collections(&f.host).await.unwrap();
}

async fn hold_issuing_deal(f: &TestFixture, issuer_did: &str, home_exchange: Option<&str>) {
    let mut row =
        agreed_row(issuer_did, &f.master_did, DealRole::QuoteAuthor, CommitmentState::Fulfilled);
    row.terms.home_exchange = home_exchange.map(str::to_string);
    put_row(&f.host, AGREEMENTS, AGREEMENT, &row).await.unwrap();
}

/// The card body and record id of one version of the issuer's quote.
fn issuer_version(
    f: &TestFixture,
    issuer: &Identity,
    issuer_did: &str,
    issued_at: u64,
) -> (String, String) {
    let (_, envelope, disclosures, record_id) =
        sign_demand_quote(issuer, issuer_did, &f.master_did, "rec_dmd_1", 5_000, issued_at);
    let body = card::card_body(RECORD_QUOTE, QUOTE_VERSION, &envelope, &disclosures).unwrap();
    (body, record_id)
}

/// Files the conversation and answers the data of each card by record id.
async fn filed_cards(f: &TestFixture) -> HashMap<String, Value> {
    let conversation = "conv_demand_1".to_string();
    let now = f.host.now();
    let input = SyncInput { conversation: conversation.clone(), full: false };
    sync::sync_at(&f.host, input, now).await.unwrap();
    let read = ThreadInput { conversation, limit: 10, cursor: 0 };
    let cards = thread::thread(&f.host, read).await.unwrap().cards;
    cards
        .into_iter()
        .map(|card| (card.record_id.expect("record id"), card.data.expect("card data")))
        .collect()
}

#[tokio::test]
async fn the_holder_sees_the_checks_on_the_newest_version_only() {
    let f = fixture();
    let now = f.host.now();
    let issuer = Identity::generate().unwrap();
    let issuer_did = substrate::derive_did_key(&issuer.public_key());
    hold_sent_demand(&f, &issuer_did).await;
    hold_issuing_deal(&f, &issuer_did, Some(ISSUING_EXCHANGE)).await;
    let (first_body, first_id) = issuer_version(&f, &issuer, &issuer_did, now);
    let (second_body, second_id) = issuer_version(&f, &issuer, &issuer_did, now + 1);

    mock_cards(&f.host, "conv_demand_1", &issuer_did, "incoming", vec![first_body.clone()], now);
    let cards = filed_cards(&f).await;
    assert_eq!(
        cards[&first_id]["checks"],
        json!({
            "home_exchange": { "kind": "differs", "issuing": ISSUING_EXCHANGE },
            "category": { "expected": "agriculture" },
        })
    );
    assert!(cards[&first_id].get("price_check").is_some());
    let accepted: Option<AgreementRow> = get_row(&f.host, AGREEMENTS, &first_id).await.unwrap();
    assert!(accepted.is_none(), "a quote that differs is not accepted by itself");

    hold_issuing_deal(&f, &issuer_did, None).await;
    let bodies = vec![first_body, second_body];
    mock_cards(&f.host, "conv_demand_1", &issuer_did, "incoming", bodies, now);
    let cards = filed_cards(&f).await;
    assert_eq!(cards[&second_id]["checks"]["home_exchange"], json!({ "kind": "none" }));
    assert!(cards[&second_id].get("price_check").is_some());
    assert!(cards[&first_id].get("checks").is_none());
    assert!(cards[&first_id].get("price_check").is_none());
}

#[tokio::test]
async fn a_new_version_does_not_keep_the_old_price_result() {
    let f = fixture();
    let now = f.host.now();
    let issuer = Identity::generate().unwrap();
    let issuer_did = substrate::derive_did_key(&issuer.public_key());
    hold_sent_demand(&f, &issuer_did).await;
    let (first_body, first_id) = issuer_version(&f, &issuer, &issuer_did, now);
    let (second_body, second_id) = issuer_version(&f, &issuer, &issuer_did, now + 1);
    mock_cards(&f.host, "conv_demand_1", &issuer_did, "incoming", vec![first_body.clone()], now);
    let cards = filed_cards(&f).await;
    assert!(cards[&first_id].get("price_check").is_some());

    f.host.on_call("obligation", "demand.answered", |_params| {
        Ok(json!({ "error": { "code": -32602, "message": "no answer" } }).to_string())
    });
    let bodies = vec![first_body, second_body];
    mock_cards(&f.host, "conv_demand_1", &issuer_did, "incoming", bodies, now);
    let cards = filed_cards(&f).await;

    assert!(cards[&second_id].get("price_check").is_none());
}

#[tokio::test]
async fn the_issuers_own_card_has_no_checks() {
    let f = fixture();
    let now = f.host.now();
    hold_demand(&f, Some(issued_in_first_commitment()), None).await;
    let (_, envelope, disclosures, record_id) =
        sign_demand_quote(&f.master, &f.master_did, "did:key:zHolder", "rec_dmd_1", 5_000, now);
    let body = card::card_body(RECORD_QUOTE, QUOTE_VERSION, &envelope, &disclosures).unwrap();
    mock_cards(&f.host, "conv_demand_1", &f.master_did, "outgoing", vec![body], now);

    let cards = filed_cards(&f).await;

    assert!(cards[&record_id].get("checks").is_none());
}
