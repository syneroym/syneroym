//! The largest page of evidence, read and checked by a guest that has 70 % of
//! the default instruction budget.

use serde_json::{Value, json};
use syneroym_roym_core::{services, testing::deal::Party};

use super::{
    evidence_ceiling::{DEALS, INSTRUCTION_LIMIT, full_records, member, members_exchange},
    evidence_fixtures::write,
    fixtures::{both_rpc, drive_exchange},
    helpers::{did_for_service, harness_with_instruction_limit},
};

/// The states of the records of one answer, in the order of the page.
fn states(answer: &Value) -> Vec<String> {
    let records = answer["result"]["records"].as_array().unwrap_or_else(|| panic!("{answer}"));
    records.iter().map(|r| r["state"].as_str().unwrap().to_string()).collect()
}

#[tokio::test]
async fn the_largest_evidence_page_is_checked_within_the_instruction_limit() {
    let h = harness_with_instruction_limit(INSTRUCTION_LIMIT).await;
    let subject = Party::new();
    members_exchange(&h, &subject).await;
    for sequence in 1..=DEALS {
        let publisher = Party::new();
        member(&h, &publisher).await;
        for (method, envelope) in full_records(publisher, subject.clone(), sequence) {
            let (w, n) = write(&h, method, &envelope).await;
            assert!(w["result"]["receipt"].is_string(), "{method} wasm: {w}");
            assert!(n["result"]["receipt"].is_string(), "{method} native: {n}");
        }
    }
    drive_exchange(&h).await;
    // The reader trusts the authority, so each publisher's membership is
    // checked too.
    let (info, _) = both_rpc(&h, "membership.info", json!({})).await;
    let trust = json!({
        "address": info["result"]["address"],
        "issuer_did": info["result"]["issuer_did"],
    });
    let (w, n) = both_rpc(&h, "trust.add", trust).await;
    assert!(w["result"].is_object() && n["result"].is_object(), "{w} {n}");

    let home = did_for_service(services::EXCHANGE.name);
    let asked = json!({ "exchange": home, "subject_did": subject.did });
    let (w, n) = both_rpc(&h, "exchange.read-evidence", asked).await;

    assert_eq!(states(&w), states(&n), "read parity");
    let checked = states(&w).iter().filter(|state| *state == "checked").count();
    assert!(checked > 1, "{:?}", states(&w));
    for answer in [&w, &n] {
        let first = &answer["result"]["records"][0];
        for part in [first, &first["response"], &first["withdrawal"]] {
            assert_eq!(part["state"], "checked", "{}", first["code"]);
        }
        assert_eq!(first["membership"]["kind"], "verdict", "{}", first["membership"]);
        let size = serde_json::to_vec(answer).unwrap().len();
        assert!(size < 1 << 20, "{size}");
    }
}
