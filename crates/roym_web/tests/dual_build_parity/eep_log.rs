//! Parity for `eeplog.list` and `statement.export`'s `eeps` section after a
//! holder receives a peer's EEP card.

use serde_json::{Value, json};
use syneroym_roym_core::{eep, record::RECORD_EEP};

use super::{
    eep_issue::{a_peer_eep_quote, form_an_agreement_as_holder, peer_eep_version},
    fixtures::{both_rpc, deliver_peer_card, enrol_signing, open_conv, peer_did},
    helpers::{harness, owner_did, strip_volatile},
};

fn normalize_log(val: &mut Value) {
    strip_volatile(val);
    if let Some(entries) = val.pointer_mut("/result/entries").and_then(Value::as_array_mut) {
        for entry in entries {
            if let Some(map) = entry.as_object_mut() {
                map.remove("recorded_at_secs");
            }
        }
    }
}

#[tokio::test]
async fn holder_eep_log_and_statement_eeps_match_across_builds() {
    Box::pin(run()).await;
}

async fn run() {
    let h = harness().await;
    enrol_signing(&h, "transaction").await;
    enrol_signing(&h, "obligation").await;

    let conv = open_conv(&h, &peer_did()).await;
    let (quote_record_id, terms, at) = a_peer_eep_quote(&h, &conv).await;
    form_an_agreement_as_holder(&h, &conv, &quote_record_id, &terms, at).await;
    let version = peer_eep_version(&quote_record_id, at);
    deliver_peer_card(
        &h,
        "m-peer-eep-version",
        &conv,
        &peer_did(),
        RECORD_EEP,
        eep::EEP_VERSION,
        &version,
    )
    .await;

    let (sw, sn) = both_rpc(&h, "transaction.sync", json!({ "conversation": conv })).await;
    for build in [&sw, &sn] {
        assert_eq!(build["result"]["filed"], 1, "{build}");
    }

    let (mut lw, mut ln) = both_rpc(&h, "eeplog.list", json!({})).await;
    normalize_log(&mut lw);
    normalize_log(&mut ln);
    assert_eq!(lw, ln);
    let entries = lw["result"]["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 1, "{lw}");
    assert_eq!(entries[0]["event"], "eep-received");
    assert_eq!(entries[0]["role"], "holder");
    assert_eq!(entries[0]["face_value_minor"], 50000);

    let (mut stw, mut stn) = both_rpc(
        &h,
        "statement.export",
        json!({ "from_secs": at.saturating_sub(60), "to_secs": at + 3600 }),
    )
    .await;
    strip_volatile(&mut stw);
    strip_volatile(&mut stn);
    assert_eq!(stw["result"]["eeps"], stn["result"]["eeps"]);
    let eeps = &stw["result"]["eeps"];
    assert_eq!(eeps["status"], "available");
    assert_eq!(eeps["outstanding_at_start"], json!([]));
    assert_eq!(eeps["outstanding_at_end"].as_array().unwrap().len(), 1);
    assert_eq!(eeps["outstanding_at_end"][0]["role"], "holder");
    assert_eq!(eeps["outstanding_at_end"][0]["holder_did"], owner_did());
    assert_eq!(eeps["outstanding_at_end"][0]["issuer_did"], peer_did());
    assert_eq!(eeps["outstanding_at_end"][0]["face_value_minor"], 50000);
    assert_eq!(eeps["events"], json!([]));
}
