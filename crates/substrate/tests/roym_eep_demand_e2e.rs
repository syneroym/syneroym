#![allow(
    clippy::cognitive_complexity,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    dead_code
)]
//! A demand across two independent substrate nodes: the issuer answers it
//! with a person's decline and with a quote that names the exchange of the
//! issuing deal, and receives it after being offline.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use syneroym_roym_core::transaction::DEFAULT_DATA_USE_NOTICE;
use tokio::time;

mod common;

use common::{
    roym::{RoymNode as Node, roym_artifacts_present, wait_delivered, wait_until},
    roym_exchange::establish_synorg,
    roym_flow::{
        MixedFixture, eep_fulfilment, eep_quote_terms, issue_eep_to_holder, offering_envelope,
        publish_offering, send_demand, send_quote_with, setup_mixed_fixture,
        setup_mixed_fixture_with_holder_budget, sync_direct_conversations,
    },
};

async fn outbox_entry(node: &Node, key: &str) -> Option<(u32, bool)> {
    let service = node.dids["obligation"].clone();
    node.node
        .as_ref()?
        .substrate_client
        .proxy_outbox(service)
        .await
        .ok()?
        .into_iter()
        .find(|row| row.idempotency_key == key)
        .map(|row| (row.attempts, row.deposited))
}

async fn sent_demand(node: &Node, record_id: &str) -> Value {
    let list = node.rpc_ok("demand.list", json!({})).await;
    list["sent"]
        .as_array()
        .and_then(|rows| rows.iter().find(|r| r["record_id"] == record_id).cloned())
        .unwrap_or(Value::Null)
}

/// The issuer answers a demand with a quote that takes the EEP back for work
/// priced above the offering. Returns the quote's record id.
async fn quote_demand(
    f: &MixedFixture,
    demand_id: &str,
    (eep_id, eep_record): (&str, &str),
    intent_id: &str,
) -> String {
    let terms = eep_quote_terms(
        eep_fulfilment("quote-author", 25000),
        json!({
            "giver": "counterparty",
            "resource_kind": "eep",
            "kind": "eep-return",
            "after": [],
            "description": { "lang": "en", "text": "EEP back" },
            "declared_value_minor": 20000,
            "eep": {
                "eep_id": eep_id,
                "version": 1,
                "eep_record": eep_record,
                "face_value_minor": 20000,
            },
        }),
        Some(intent_id),
    );
    send_quote_with(
        &f.node_y,
        json!({ "demand": { "record_id": demand_id }, "expires_in_secs": 3600, "terms": terms }),
    )
    .await
}

/// What the holder's node found when it checked the quote, as its thread shows
/// it.
async fn quote_checks(node: &Node, conversation: &str, quote_record_id: &str) -> Value {
    let thread = node.rpc_ok("transaction.thread", json!({ "conversation": conversation })).await;
    thread["cards"]
        .as_array()
        .and_then(|cards| cards.iter().find(|c| c["record_id"] == quote_record_id))
        .map_or(Value::Null, |card| card["data"]["checks"].clone())
}

/// The issuer becomes an exchange that lists one of its own offerings, and the
/// holder asks for that offering as found there. Returns the offering's id and
/// the enquiry's record id.
async fn enquiry_through_the_issuers_exchange(f: &MixedFixture) -> (String, String) {
    let issuer = &f.node_y;
    establish_synorg(
        issuer,
        "Garden Guild",
        "Be honest.",
        &["music"],
        "help@example.org",
        "Write first.",
        30 * 24 * 3600,
        json!({ "window_secs": 24 * 3600, "max_per_window": 50 }),
    )
    .await;
    let expires = SystemTime::now().duration_since(UNIX_EPOCH).expect("clock").as_secs() + 86_400;
    issuer
        .rpc_ok(
            "credential.issue",
            json!({
                "member_did": issuer.owner_did(),
                "categories": ["music"],
                "expires_at_secs": expires,
            }),
        )
        .await;
    let exchange = issuer.dids["exchange"].clone();
    // The offering is priced in the currency of the deals below, which the
    // issuer needs before it may issue an EEP in them.
    let intent_id = publish_offering(issuer).await;
    issuer.rpc_ok("exchange.add-source", json!({ "did": exchange, "label": "Guild" })).await;
    issuer
        .rpc_ok("exchange.publish-to-source", json!({ "source": exchange, "intent_id": intent_id }))
        .await;

    let sent = f
        .node_x
        .rpc_ok(
            "enquiry.set",
            json!({
                "conversation": f.conv_x,
                "description": { "lang": "en", "text": "A lesson, please" },
                "categories": ["music"],
                "intent_id": intent_id,
                "found_at": exchange,
                "data_use_notice": DEFAULT_DATA_USE_NOTICE,
            }),
        )
        .await;
    let message_id = sent["message_id"].as_str().expect("message id").to_string();
    assert!(wait_delivered(&f.node_x, &message_id).await, "the enquiry is delivered");
    issuer.rpc_ok("transaction.sync", json!({ "conversation": f.conv_y })).await;
    (intent_id, sent["record_id"].as_str().expect("record id").to_string())
}

#[tokio::test]
async fn a_demand_quote_names_the_exchange_of_the_issuing_deal() {
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let f = setup_mixed_fixture().await;
    let (intent_id, enquiry) = enquiry_through_the_issuers_exchange(&f).await;
    let (eep_id, eep_record) = issue_eep_to_holder(&f.node_y, &f.node_x, &enquiry, &f.conv_x).await;
    let offering = offering_envelope(&f.node_y, &intent_id).await;

    let demand = send_demand(&f.node_x, &eep_id, &offering).await;
    let demand_id = demand["record_id"].as_str().unwrap().to_string();
    assert!(
        wait_until(Duration::from_secs(120), || async {
            let list = f.node_y.rpc_ok("demand.list", json!({})).await;
            list["received"][0]["record_id"] == demand_id
        })
        .await,
        "the issuer lists the demand"
    );
    let quote =
        quote_demand(&f, &demand_id, (eep_id.as_str(), eep_record.as_str()), &intent_id).await;
    assert!(
        wait_until(Duration::from_secs(180), || async {
            sync_direct_conversations(&f.node_x).await;
            f.node_x.rpc_ok("demand.get", json!({ "record_id": demand_id })).await["state"]
                == "quoted"
        })
        .await,
        "the holder files the quote against its demand"
    );

    let checks = quote_checks(&f.node_x, &f.conv_x, &quote).await;
    assert_eq!(checks["home_exchange"]["kind"], "same", "{checks}");
    assert_eq!(checks["home_exchange"]["address"], f.node_y.dids["exchange"], "{checks}");
}

#[tokio::test]
async fn an_issuer_declines_and_then_quotes_a_demand() {
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let f = setup_mixed_fixture().await;
    let intent_id = publish_offering(&f.node_y).await;
    let (eep_id, eep_record) = issue_eep_to_holder(&f.node_y, &f.node_x, &f.req_x, &f.conv_x).await;
    let offering = offering_envelope(&f.node_y, &intent_id).await;

    // The holder sends a demand and the issuer lists it.
    let demand = send_demand(&f.node_x, &eep_id, &offering).await;
    let demand_id = demand["record_id"].as_str().unwrap().to_string();
    assert!(
        wait_until(Duration::from_secs(120), || async {
            let list = f.node_y.rpc_ok("demand.list", json!({})).await;
            list["received"][0]["record_id"] == demand_id
        })
        .await,
        "the issuer lists the demand"
    );

    // A person's decline carries a reason and the holder stores it.
    f.node_y
        .rpc_ok(
            "demand.decline",
            json!({
                "record_id": demand_id,
                "reason": { "lang": "en", "text": "Out of stock this week" },
            }),
        )
        .await;
    assert!(
        wait_until(Duration::from_secs(180), || async {
            sent_demand(&f.node_x, &demand_id).await["state"] == "declined"
        })
        .await,
        "the holder reads the decline"
    );
    let got = f.node_x.rpc_ok("demand.get", json!({ "record_id": demand_id })).await;
    assert_eq!(got["answer"]["kind"], "decline");
    assert_eq!(got["answer"]["reason"]["text"], "Out of stock this week");
    assert_eq!(got["answer"]["code"], Value::Null);

    // A new demand after the decline: the issuer answers it with a quote above
    // the listed price, and the holder's wallet shows the price warning.
    let second = send_demand(&f.node_x, &eep_id, &offering).await;
    let second_id = second["record_id"].as_str().unwrap().to_string();
    assert!(
        wait_until(Duration::from_secs(120), || async {
            let list = f.node_y.rpc_ok("demand.list", json!({})).await;
            list["received"]
                .as_array()
                .is_some_and(|rows| rows.iter().any(|r| r["record_id"] == second_id))
        })
        .await,
        "the issuer lists the second demand"
    );
    let quote =
        quote_demand(&f, &second_id, (eep_id.as_str(), eep_record.as_str()), &intent_id).await;
    assert!(
        wait_until(Duration::from_secs(180), || async {
            sync_direct_conversations(&f.node_x).await;
            f.node_x.rpc_ok("demand.get", json!({ "record_id": second_id })).await["state"]
                == "quoted"
        })
        .await,
        "the holder files the quote against its demand"
    );
    let quoted = f.node_x.rpc_ok("demand.get", json!({ "record_id": second_id })).await;
    assert_eq!(quoted["price_check"]["kind"], "above");
    assert_eq!(quoted["price_check"]["listed_minor"], 20000);
    assert_eq!(quoted["price_check"]["declared_minor"], 25000);
    // The deal that issued the EEP named no exchange, so the quote rightly
    // names none.
    assert_eq!(quote_checks(&f.node_x, &f.conv_x, &quote).await["home_exchange"]["kind"], "none");
}

#[tokio::test]
async fn a_demand_waits_for_an_offline_issuer_and_arrives_when_it_returns() {
    let mut f = setup_mixed_fixture_with_holder_budget(2).await;
    let intent_id = publish_offering(&f.node_y).await;
    let (eep_id, _) = issue_eep_to_holder(&f.node_y, &f.node_x, &f.req_x, &f.conv_x).await;
    let offering = offering_envelope(&f.node_y, &intent_id).await;

    // The issuer is offline while the holder sends.
    f.node_y.stop(None).await;
    let demand = send_demand(&f.node_x, &eep_id, &offering).await;
    let demand_id = demand["record_id"].as_str().unwrap().to_string();

    // The holder reaches the issuer twice, which is its whole attempt budget.
    // The second failure must defer the call past `answer_by_secs`, not end it.
    assert!(
        wait_until(Duration::from_secs(240), || async {
            outbox_entry(&f.node_x, &demand_id).await.is_some_and(|(attempts, _)| attempts >= 1)
        })
        .await,
        "the holder's outbox makes its first attempt"
    );
    // The proxy makes three call tries per outbox attempt, so wait out the
    // second outbox attempt, which spends the budget.
    time::sleep(Duration::from_secs(110)).await;
    let entry = outbox_entry(&f.node_x, &demand_id).await;
    assert!(entry.is_some(), "the demand stays queued after its attempt budget");
    assert_eq!(entry.unwrap().0, 1, "the budget stops new attempt rows");
    let got = f.node_x.rpc_ok("demand.get", json!({ "record_id": demand_id })).await;
    assert_ne!(got["state"], "given-up", "the budget must defer, not end, the demand: {got}");
    assert_eq!(got["evidence"]["never_through"], true);
    assert!(got["proofs"].as_array().unwrap_or(&vec![]).is_empty());

    // The issuer comes back and receives it before the answer date.
    f.node_y.resume(None).await;
    assert!(
        wait_until(Duration::from_secs(180), || async {
            let list = f.node_y.rpc_ok("demand.list", json!({})).await;
            list["received"]
                .as_array()
                .is_some_and(|rows| rows.iter().any(|r| r["record_id"] == demand_id))
        })
        .await,
        "the issuer receives the demand after coming back"
    );
}

#[tokio::test]
async fn a_refused_demand_ends_call_failed_on_the_holder() {
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let mut f = setup_mixed_fixture().await;
    let intent_id = publish_offering(&f.node_y).await;
    let (eep_id, _) = issue_eep_to_holder(&f.node_y, &f.node_x, &f.req_x, &f.conv_x).await;
    let offering = offering_envelope(&f.node_y, &intent_id).await;

    // The issuer loses its obligation data, so the edition the holder names is
    // unknown there and the wire call answers an error.
    f.node_y.stop(Some("obligation")).await;
    f.node_y.resume(None).await;

    let demand = send_demand(&f.node_x, &eep_id, &offering).await;
    let demand_id = demand["record_id"].as_str().unwrap().to_string();
    assert!(
        wait_until(Duration::from_secs(180), || async {
            f.node_x.rpc_ok("demand.get", json!({ "record_id": demand_id })).await["send_state"]
                == "call-failed"
        })
        .await,
        "the holder reads the issuer's refusal as a failed call"
    );
    let got = f.node_x.rpc_ok("demand.get", json!({ "record_id": demand_id })).await;
    assert_eq!(got["evidence"]["call_failed"], true);
}
