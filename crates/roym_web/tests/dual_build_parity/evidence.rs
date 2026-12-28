//! Scenarios 347 to 350: evidence, a response and a withdrawal at the home
//! exchange, the reads of them, and a deal's own publication, on both builds.

use serde_json::{Value, json};
use syneroym_roym_core::{
    deal::{CommitmentKind, transition::CommitmentState},
    reputation::records::WithdrawalLabel,
    services,
    testing::deal::{DealFixture, EvidenceOptions, Party, ResponseOptions, record_id_of},
    transaction::DealRole,
};

use super::{
    evidence_fixtures::{listed_deal, write},
    fixtures::{both_rpc, drive_exchange, enrol_signing, env, publish_signed_offering},
    fixtures_status::seed_service_rows,
    helpers::{Harness, did_for_service, harness, owner_identity, stripped},
};

/// What two builds must agree on. A receipt and a receive time come from each
/// build's own clock.
fn comparable(answer: &Value) -> Value {
    fn strip(value: &mut Value) {
        match value {
            Value::Object(map) => {
                map.retain(|key, _| {
                    key != "receipt" && key != "next_cursor" && !key.ends_with("_at_secs")
                });
                map.values_mut().for_each(strip);
            }
            Value::Array(items) => items.iter_mut().for_each(strip),
            _ => {}
        }
    }
    let mut answer = stripped(answer);
    strip(&mut answer);
    answer
}

async fn taken(h: &Harness, method: &str, envelope: &str) {
    let (w, n) = write(h, method, envelope).await;
    assert!(w["result"]["receipt"].is_string(), "{method} wasm: {w}");
    assert!(n["result"]["receipt"].is_string(), "{method} native: {n}");
}

async fn refused(h: &Harness, envelope: &str, code: &str) {
    let (w, n) = write(h, "exchange.publish-evidence", envelope).await;
    assert_eq!(comparable(&w), comparable(&n), "refusal parity");
    assert_eq!(w["error"]["data"]["code"], code, "{w}");
}

/// The same call from another node on both builds.
async fn asked(h: &Harness, method: &str, params: Value) -> Value {
    let (w, n) = h.wire_invoke(services::EXCHANGE, &env(method, params)).await;
    assert_eq!(comparable(&w), comparable(&n), "{method} parity");
    w["result"].clone()
}

/// The writer of a quote shows its progress report with its record.
fn report(deal: &DealFixture) -> EvidenceOptions {
    let states = deal.all(CommitmentState::Claimed);
    EvidenceOptions { records: vec![deal.snapshot(1, &states)], ..EvidenceOptions::default() }
}

#[tokio::test]
async fn scenario_347_evidence_is_published_again_refused_and_replaced_parity() {
    let h = harness().await;
    let deal = listed_deal(&h).await;
    let first = deal.evidence(DealRole::Counterparty, EvidenceOptions::default());

    taken(&h, "exchange.publish-evidence", &first).await;
    taken(&h, "exchange.publish-evidence", &first).await;

    let owed: Vec<_> = deal.terms.commitments.iter().map(|c| (c.giver, c.kind)).collect();
    let unlisted = DealFixture::new(&deal.home_exchange, &owed);
    let elsewhere = DealFixture::new("did:key:zElsewhere", &owed);
    for (envelope, code) in [
        (unlisted.evidence(DealRole::Counterparty, EvidenceOptions::default()), {
            "no-publication-here"
        }),
        (deal.evidence(DealRole::QuoteAuthor, EvidenceOptions::default()), "snapshot-missing"),
        (elsewhere.evidence(DealRole::Counterparty, EvidenceOptions::default()), {
            "not-home-exchange"
        }),
        ("{}".to_string(), "record-refused"),
    ] {
        refused(&h, &envelope, code).await;
    }

    let not_received = deal.evidence(
        DealRole::Counterparty,
        EvidenceOptions {
            records: vec![deal.snapshot(1, &deal.all(CommitmentState::Claimed))],
            not_received: vec!["c1".to_string()],
            supersedes: Some(record_id_of(&first)),
            ..EvidenceOptions::default()
        },
    );
    taken(&h, "exchange.publish-evidence", &not_received).await;
    refused(&h, &first, "superseded").await;

    let found = asked(&h, "exchange.evidence", json!({ "subject_did": deal.author.did })).await;
    assert_eq!(found["totals"]["records"], 1, "{found}");
    assert_eq!(found["totals"]["with_not_received"], 1, "{found}");
    assert_eq!(found["records"][0]["record_id"], record_id_of(&not_received), "{found}");
}

#[tokio::test]
async fn scenario_348_a_response_a_withdrawal_and_a_removed_signer_parity() {
    let h = harness().await;
    let deal = listed_deal(&h).await;
    let evidence = deal.evidence(DealRole::Counterparty, EvidenceOptions::default());
    taken(&h, "exchange.publish-evidence", &evidence).await;
    let response = deal.response(DealRole::QuoteAuthor, ResponseOptions::default());
    taken(&h, "exchange.respond", &response).await;
    let withdrawal = deal.withdrawal(DealRole::Counterparty, WithdrawalLabel::Forgiven);
    taken(&h, "exchange.withdraw", &withdrawal).await;
    let about = json!({ "subject_did": deal.author.did });

    let found = asked(&h, "exchange.evidence", about.clone()).await;
    let record = &found["records"][0];
    assert_eq!(record["envelope"], evidence, "{found}");
    assert_eq!(record["response"]["envelope"], response, "{found}");
    assert_eq!(record["withdrawal"]["envelope"], withdrawal, "{found}");
    assert_eq!(found["totals"]["withdrawn"], 1, "{found}");

    let dids = json!({ "dids": [deal.author.did] });
    let sets = asked(&h, "exchange.counterparty-sets", dids).await;
    assert_eq!(sets["sets"][0]["counterparties"], json!([deal.counterparty.did]), "{sets}");

    let signers = json!({ "signer_dids": [deal.counterparty.did] });
    let (w, n) = both_rpc(&h, "exchange.remove-signer", signers).await;
    assert_eq!(comparable(&w), comparable(&n), "remove-signer parity");
    assert_eq!(w["result"]["marked"], 1, "{w}");

    let found = asked(&h, "exchange.evidence", about).await;
    assert!(found["records"][0]["envelope"].is_null(), "{found}");
    assert_eq!(found["totals"]["records"], 0, "{found}");
}

#[tokio::test]
async fn scenario_349_a_checked_read_and_the_sends_parity() {
    let h = harness().await;
    let deal = listed_deal(&h).await;
    let evidence = deal.evidence(DealRole::QuoteAuthor, report(&deal));
    taken(&h, "exchange.publish-evidence", &evidence).await;
    let response = deal.response(DealRole::Counterparty, ResponseOptions::default());
    taken(&h, "exchange.respond", &response).await;
    let withdrawal = deal.withdrawal(DealRole::QuoteAuthor, WithdrawalLabel::Forgiven);
    taken(&h, "exchange.withdraw", &withdrawal).await;

    // The exchange is this node, so the records are read and checked here.
    let home = did_for_service(services::EXCHANGE.name);
    let params = json!({ "exchange": home, "subject_did": deal.counterparty.did });
    let (w, n) = both_rpc(&h, "exchange.read-evidence", params).await;
    assert_eq!(comparable(&w), comparable(&n), "read parity");
    let read = &w["result"]["records"][0];
    assert_eq!(read["record_id"], record_id_of(&evidence), "{w}");
    for part in [read, &read["response"], &read["withdrawal"]] {
        assert_eq!(part["state"], "checked", "{w}");
    }
    assert_eq!(read["withdrawal"]["content"], "forgiven");

    let params = json!({ "exchange": home, "dids": [deal.counterparty.did] });
    let (w, n) = both_rpc(&h, "exchange.read-counterparty-sets", params).await;
    assert_eq!(comparable(&w), comparable(&n), "sets parity");
    assert_eq!(w["result"]["sets"][0]["counterparties"], json!([deal.author.did]), "{w}");

    let (w, n) = both_rpc(&h, "exchange.reputation-sends", json!({})).await;
    assert_eq!(comparable(&w), comparable(&n), "sends parity");
    assert_eq!(w["result"]["sends"], json!([]), "{w}");
}

/// The row of a formed deal in which this node's owner is the counterparty,
/// with this node's exchange as its home.
async fn hold_formed_deal(h: &Harness) -> String {
    // The service makes its collections on its first call.
    both_rpc(h, "transaction.drive", json!({})).await;
    let mut terms = Value::Null;
    let deal = DealFixture::with_terms(
        Party::new(),
        Party::of(&owner_identity()),
        &did_for_service(services::EXCHANGE.name),
        &[(DealRole::QuoteAuthor, CommitmentKind::Fulfilment)],
        1,
        |t| terms = serde_json::to_value(t).unwrap(),
    );
    let half = |role| {
        let envelope = deal.half(role);
        let issuer = deal.party(role).did.clone();
        json!({
            "envelope": envelope, "record_id": record_id_of(&envelope),
            "issuer": issuer, "issued_at_secs": DealFixture::now(),
        })
    };
    let row = json!({
        "quote_record_id": deal.agreement,
        "quote_id": "quote_1",
        "conversation": "conv_1",
        "counterparty_did": deal.counterparty.did,
        "quote_author_did": deal.author.did,
        "terms": terms,
        "counterparty": half(DealRole::Counterparty),
        "quote_author": half(DealRole::QuoteAuthor),
        "updated_at_secs": DealFixture::now(),
    });
    let rows = vec![(deal.agreement.clone(), serde_json::to_vec(&row).unwrap())];
    for wasm in [true, false] {
        seed_service_rows(h, wasm, "transaction", "agreements", &rows).await;
    }
    deal.agreement
}

#[tokio::test]
async fn scenario_350_a_deal_publishes_how_it_ended_parity() {
    let h = harness().await;
    listed_deal(&h).await;
    // The exchange takes records from someone who has published there.
    let offering = Party::of(&owner_identity()).offering("own-work");
    let (w, n) = publish_signed_offering(&h, &offering).await;
    assert!(w["result"].is_object() && n["result"].is_object(), "{w} {n}");
    enrol_signing(&h, "transaction").await;
    let agreement = hold_formed_deal(&h).await;
    let home = did_for_service(services::EXCHANGE.name);

    let params = json!({ "agreement": agreement });
    let (w, n) = both_rpc(&h, "transaction.publish-outcome", params.clone()).await;
    for answer in [&w, &n] {
        assert_eq!(answer["result"]["state"], "waiting", "{answer}");
        assert_eq!(answer["result"]["left_out"], json!([]), "{answer}");
    }
    let (w, n) = both_rpc(&h, "transaction.publish-outcome", params).await;
    assert_eq!(w["error"]["data"]["code"], "outcome-in-progress", "{w}");
    assert_eq!(n["error"]["data"]["code"], "outcome-in-progress", "{n}");

    drive_exchange(&h).await;
    let (w, n) = both_rpc(&h, "transaction.drive", json!({})).await;
    assert_eq!(w["result"]["warnings"], Value::Null, "{w}");
    assert_eq!(n["result"]["warnings"], Value::Null, "{n}");
    // The exchange signs its receipt later, so the send still waits.
    let (w, n) = both_rpc(&h, "exchange.reputation-sends", json!({})).await;
    for answer in [&w, &n] {
        assert_eq!(answer["result"]["sends"][0]["state"], "waiting", "{answer}");
        assert_eq!(answer["result"]["sends"][0]["home_exchange"], home, "{answer}");
    }

    let (w, n) = both_rpc(&h, "transaction.export", json!({})).await;
    for bundle in [&w, &n] {
        let rows = &bundle["result"]["sections"]["outcomes"];
        assert_eq!(rows.as_array().map(Vec::len), Some(1), "{bundle}");
        assert_eq!(rows[0]["payload"]["envelope"], Value::Null, "{bundle}");
    }
}
