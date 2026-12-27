//! Scenarios 347 and 348: evidence, a response and a withdrawal at the home
//! exchange, and the reads of them, on both builds.

use serde_json::{Value, json};
use syneroym_roym_core::{
    deal::transition::CommitmentState,
    reputation::records::WithdrawalLabel,
    services,
    testing::deal::{DealFixture, EvidenceOptions, ResponseOptions, record_id_of},
    transaction::DealRole,
};

use super::{
    evidence_fixtures::{listed_deal, write},
    fixtures::{both_rpc, env},
    helpers::{Harness, harness, stripped},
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
