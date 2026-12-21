//! Inbox parity scenarios: a notification from an allowed exchange is
//! stored, listed, muted and refused the same on both builds.

use serde_json::{Value, json};
use syneroym_roym_core::services;

use super::{
    fixtures::{
        both_rpc, enrol_signing, env, full_offering_params, set_and_get, wall_now, want_params,
        wire_invoke_with,
    },
    helpers::{custom_caller, did_for_service, harness, owner_did, stripped},
};

const EXCHANGE: &str = "did:key:hInboxExchange";

fn parse_wire_refusal(resp: &Value) -> Value {
    let msg = resp["error"]["message"].as_str().expect("error message");
    let inner = if let Some(rest) = msg.strip_prefix("component returned error: ") {
        serde_json::from_str::<String>(rest).expect("quoted guest error JSON")
    } else if let Some(rest) = msg.strip_prefix("Internal error: ") {
        rest.to_string()
    } else if msg.starts_with('{') {
        msg.to_string()
    } else {
        panic!("unexpected wire refusal wrapper: {msg}");
    };
    serde_json::from_str(&inner).expect("inner JSON-RPC response")
}

async fn inbox_allow(h: &super::helpers::Harness, exchanges: &[&str]) {
    let (w, n) = h
        .local_invoke(services::INBOX, &env("inbox.set-allowed", json!({ "exchanges": exchanges })))
        .await;
    assert_eq!(stripped(&w), stripped(&n));
    assert!(w.get("result").is_some(), "set-allowed wasm: {w}");
    assert!(n.get("result").is_some(), "set-allowed native: {n}");
}

async fn signed_offer(h: &super::helpers::Harness, slug: &str) -> (String, String, String) {
    let (_id, gw, gn) = set_and_get(h, full_offering_params(slug, "Cotton kurta")).await;
    assert_eq!(stripped(&gw), stripped(&gn));
    let intent_id = gw["result"]["intent_id"].as_str().unwrap().to_string();
    let record_id = gw["result"]["record_id"].as_str().unwrap().to_string();
    let envelope = gw["result"]["envelope"].as_str().unwrap().to_string();
    (intent_id, record_id, envelope)
}

fn notify_params(
    offering_id: &str,
    offering_record_id: &str,
    envelope: &str,
    own_issuer: &str,
    valid_until_secs: u64,
) -> Value {
    json!({
        "key": {
            "want_id": "int_want_338",
            "offering_id": offering_id,
            "offering_record_id": offering_record_id,
        },
        "role": "wanter",
        "own_intent_id": "int_want_338",
        "own_issuer": own_issuer,
        "matched": envelope,
        "source_exchange": EXCHANGE,
        "valid_until_secs": valid_until_secs,
    })
}

#[tokio::test]
async fn scenario_338_inbox_notify_list_and_mute_parity() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let (offering_id, record_id, envelope) = signed_offer(&h, "inbox-offer-338").await;
    inbox_allow(&h, &[EXCHANGE]).await;

    let address_w = h.local_invoke(services::INBOX, &env("inbox.address", json!({}))).await;
    assert_eq!(stripped(&address_w.0), stripped(&address_w.1));
    assert_eq!(address_w.0["result"]["address"], did_for_service("inbox"));

    let own_issuer = owner_did();
    let valid_until = wall_now() + 86_400;
    let notify = env(
        "inbox.notify",
        notify_params(&offering_id, &record_id, &envelope, &own_issuer, valid_until),
    );
    let (w, n) = wire_invoke_with(&h, services::INBOX, &notify, custom_caller(EXCHANGE)).await;
    assert_eq!(stripped(&w), stripped(&n));
    assert_eq!(w["result"], json!({}), "notify wasm: {w}");

    let (rw, rn) = wire_invoke_with(&h, services::INBOX, &notify, custom_caller(EXCHANGE)).await;
    assert_eq!(stripped(&rw), stripped(&rn));
    assert_eq!(rw["result"], json!({}), "repeat notify wasm: {rw}");

    let (lw, ln) = both_rpc(&h, "inbox.list", json!({})).await;
    assert_eq!(stripped(&lw), stripped(&ln));
    assert_eq!(lw["result"]["items"].as_array().unwrap().len(), 1);
    assert_eq!(lw["result"]["unseen"], 1);
    assert_eq!(lw["result"]["items"][0]["own_intent_id"], "int_want_338");

    let (mw, mn) = both_rpc(&h, "inbox.mute", json!({ "intent_id": "int_want_338" })).await;
    assert_eq!(stripped(&mw), stripped(&mn));
    let (sw, sn) = both_rpc(&h, "inbox.mutes", json!({})).await;
    assert_eq!(stripped(&sw), stripped(&sn));
    assert_eq!(sw["result"]["mutes"], json!(["int_want_338"]));

    // A muted intent is refused before signature verification.
    let mut muted = notify_params(&offering_id, &record_id, &envelope, &own_issuer, valid_until);
    muted["role"] = json!("offerer");
    let (uw, un) =
        wire_invoke_with(&h, services::INBOX, &env("inbox.notify", muted), custom_caller(EXCHANGE))
            .await;
    assert_eq!(parse_wire_refusal(&uw), parse_wire_refusal(&un), "muted refusal parity");
    assert_eq!(parse_wire_refusal(&uw)["error"]["message"], "muted");
}

#[tokio::test]
async fn scenario_339_inbox_notify_refusals_parity() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let (offering_id, record_id, envelope) = signed_offer(&h, "inbox-offer-339").await;
    inbox_allow(&h, &[EXCHANGE]).await;
    let own_issuer = owner_did();
    let valid_until = wall_now() + 86_400;

    let unlisted = custom_caller("did:key:hNotAllowed");
    let base = env(
        "inbox.notify",
        notify_params(&offering_id, &record_id, &envelope, &own_issuer, valid_until),
    );
    let (aw, an) = wire_invoke_with(&h, services::INBOX, &base, unlisted).await;
    assert_eq!(parse_wire_refusal(&aw), parse_wire_refusal(&an));
    assert_eq!(parse_wire_refusal(&aw)["error"]["message"], "not-my-exchange");

    let mut wrong_owner = base.clone();
    wrong_owner["params"]["own_issuer"] = json!("did:key:hStranger");
    let (ow, on) =
        wire_invoke_with(&h, services::INBOX, &wrong_owner, custom_caller(EXCHANGE)).await;
    assert_eq!(parse_wire_refusal(&ow), parse_wire_refusal(&on));
    assert_eq!(parse_wire_refusal(&ow)["error"]["message"], "not-yours");

    let mut expired = base.clone();
    expired["params"]["valid_until_secs"] = json!(1);
    let (ew, en) = wire_invoke_with(&h, services::INBOX, &expired, custom_caller(EXCHANGE)).await;
    assert_eq!(parse_wire_refusal(&ew), parse_wire_refusal(&en));
    assert_eq!(parse_wire_refusal(&ew)["error"]["message"], "expired");

    let mut bad_sig = base.clone();
    bad_sig["params"]["matched"] = json!("{}");
    let (bw, bn) = wire_invoke_with(&h, services::INBOX, &bad_sig, custom_caller(EXCHANGE)).await;
    assert_eq!(parse_wire_refusal(&bw), parse_wire_refusal(&bn));
    assert_eq!(parse_wire_refusal(&bw)["error"]["message"], "not-verified");

    let mut too_large = base;
    too_large["params"]["matched"] = json!("x".repeat(48 * 1024 + 1));
    let (tw, tn) = wire_invoke_with(&h, services::INBOX, &too_large, custom_caller(EXCHANGE)).await;
    assert_eq!(parse_wire_refusal(&tw), parse_wire_refusal(&tn));
    assert_eq!(parse_wire_refusal(&tw)["error"]["message"], "too-large");
}

async fn stored_payload(h: &super::helpers::Harness, intent_id: &str) -> serde_json::Value {
    let (gw, gn) = both_rpc(h, "intent.get", json!({ "intent_id": intent_id })).await;
    assert_eq!(stripped(&gw), stripped(&gn));
    let envelope = gw["result"]["envelope"].as_str().unwrap();
    let env: serde_json::Value = serde_json::from_str(envelope).unwrap();
    env["payload"].clone()
}

#[tokio::test]
async fn scenario_340_intent_set_notify_inbox_address_parity() {
    let h = harness().await;
    enrol_signing(&h, "catalog").await;
    let now = wall_now();
    let inbox = did_for_service("inbox");

    let (want_w, want_n) =
        both_rpc(&h, "intent.set", want_params("inbox-want-on", "Rice", now)).await;
    assert_eq!(stripped(&want_w), stripped(&want_n));
    let want_id = want_w["result"]["intent_id"].as_str().unwrap().to_string();
    let payload = stored_payload(&h, &want_id).await;
    assert_eq!(payload["inbox_address"], json!(inbox), "a new want opts in by default");

    let mut want_off = want_params("inbox-want-off", "Rice", now);
    want_off["notify"] = json!(false);
    let (off_w, off_n) = both_rpc(&h, "intent.set", want_off).await;
    assert_eq!(stripped(&off_w), stripped(&off_n));
    let off_id = off_w["result"]["intent_id"].as_str().unwrap().to_string();
    assert!(stored_payload(&h, &off_id).await.get("inbox_address").is_none());

    let mut offer_on = full_offering_params("inbox-offer-on", "Cotton kurta");
    offer_on["notify"] = json!(true);
    let (on_w, on_n) = both_rpc(&h, "intent.set", offer_on).await;
    assert_eq!(stripped(&on_w), stripped(&on_n));
    let on_id = on_w["result"]["intent_id"].as_str().unwrap().to_string();
    assert_eq!(stored_payload(&h, &on_id).await["inbox_address"], json!(inbox));

    let mut offer_off = full_offering_params("inbox-offer-off", "Cotton kurta two");
    let (oo_w, oo_n) = both_rpc(&h, "intent.set", offer_off.clone()).await;
    assert_eq!(stripped(&oo_w), stripped(&oo_n));
    let oo_id = oo_w["result"]["intent_id"].as_str().unwrap().to_string();
    assert!(stored_payload(&h, &oo_id).await.get("inbox_address").is_none());
    offer_off.as_object_mut().unwrap().remove("notify");
    let (up_w, up_n) = both_rpc(&h, "intent.set", offer_off).await;
    assert_eq!(stripped(&up_w), stripped(&up_n));
    assert!(stored_payload(&h, &oo_id).await.get("inbox_address").is_none());
}
