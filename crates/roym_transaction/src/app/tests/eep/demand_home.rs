//! The home exchange of a quote that answers a demand.

use serde_json::json;
use syneroym_roym_core::{
    deal::{CommitmentKind, ResourceKind},
    method::obligation::IssuedIn,
    transaction::DealRole,
};

use super::{
    super::{TestFixture, fixture},
    AGREEMENT, agreed_row,
    demand::{currency_terms_input, demand_quote_stubs, demand_view_json},
};
use crate::app::{
    AGREEMENTS, AgreementRow, QUOTES, RecordPointerRow, disclosures, ensure_collections, get_row,
    put_row,
    quote_ops::{self, QuoteDemandRef, QuoteSetInput},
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
        syneroym_roym_core::deal::transition::CommitmentState::Fulfilled,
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
