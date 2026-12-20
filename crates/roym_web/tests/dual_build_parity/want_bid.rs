//! Dual-build parity for want bids: intake, listing, revisions, closing and
//! the home-exchange notice.

use serde_json::{Value, json};

use super::{fixtures::*, fixtures_status::seed_service_rows, fixtures_want::*, helpers::*};

async fn prepare(h: &Harness) {
    enrol_signing(h, "catalog").await;
    enrol_signing(h, "conversation").await;
    enrol_signing(h, "transaction").await;
}

async fn bids(h: &Harness, intent_id: &str) -> (Value, Value) {
    let (w, n) = both_rpc(h, "transaction.bids", json!({ "intent_id": intent_id })).await;
    assert!(w.get("error").is_none(), "transaction.bids wasm: {w}");
    assert!(n.get("error").is_none(), "transaction.bids native: {n}");
    assert_eq!(stripped(&w), stripped(&n));
    (w, n)
}

fn first_terms() -> Value {
    want_bid_terms(None)
}

#[tokio::test]
async fn scenario_want_bid_accept_and_withdraw_declines_a_second_bid_parity() {
    let h = harness().await;
    prepare(&h).await;
    let now = wall_now();
    let (intent_id, _envelope, record_id) =
        create_want(&h, "want-accept-withdraw", "Rice", now).await;
    let conv = open_conv(&h, &peer_did()).await;

    let first = peer_want_quote(&PeerBid {
        conversation: &conv,
        sequence: 1,
        want_intent_id: &intent_id,
        want_record_id: &record_id,
        terms: first_terms(),
        issued_at: now,
        expires: now + 3_600,
        supersedes: None,
    });
    deliver_bid_card(&h, "m-want-bid-1", &conv, &first).await;
    sync_conversation(&h, &conv).await;

    let (bw, bn) = bids(&h, &intent_id).await;
    assert_eq!(bw["result"]["bids"].as_array().unwrap().len(), 1, "{bw}");
    assert_eq!(bw["result"]["bids"][0]["state"], "open");
    assert_eq!(bw["result"]["bids"][0]["quote_id"], first.quote_id);
    assert_eq!(bw["result"]["bids"][0]["bidder_did"], peer_did());
    assert_eq!(bw["result"]["latest_record_id"], record_id);
    assert_eq!(stripped(&bw), stripped(&bn));

    // The wanter takes the bid.
    let (aw, an) =
        both_rpc(&h, "agreement.accept", json!({ "quote_record_id": first.record_id })).await;
    assert!(aw["result"]["record_id"].is_string(), "accept wasm: {aw}");
    assert!(an["result"]["record_id"].is_string(), "accept native: {an}");
    let (bw, _) = bids(&h, &intent_id).await;
    assert_eq!(bw["result"]["bids"][0]["state"], "accepting", "{bw}");

    // Withdrawing the want declines a new bid with want-closed.
    let (dw, dn) = both_rpc(&h, "intent.withdraw", json!({ "intent_id": intent_id })).await;
    assert!(dw["result"]["record_id"].is_string(), "withdraw wasm: {dw}");
    assert!(dn["result"]["record_id"].is_string(), "withdraw native: {dn}");

    let second = peer_want_quote(&PeerBid {
        conversation: &conv,
        sequence: 2,
        want_intent_id: &intent_id,
        want_record_id: &record_id,
        terms: first_terms(),
        issued_at: now + 1,
        expires: now + 3_601,
        supersedes: None,
    });
    deliver_bid_card(&h, "m-want-bid-2", &conv, &second).await;
    sync_conversation(&h, &conv).await;

    let (bw, _) = bids(&h, &intent_id).await;
    let rows = bw["result"]["bids"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "{bw}");
    let first_row = rows.iter().find(|b| b["quote_id"] == first.quote_id).unwrap();
    let second_row = rows.iter().find(|b| b["quote_id"] == second.quote_id).unwrap();
    assert_eq!(first_row["state"], "accepting");
    assert!(first_row.get("decline_code").is_none());
    assert_eq!(second_row["state"], "declined");
    assert_eq!(second_row["decline_code"], "want-closed");

    let (mut hw, mut hn) =
        both_rpc(&h, "conversation.history", json!({ "conversation": conv })).await;
    strip_volatile(&mut hw);
    strip_volatile(&mut hn);
    normalize_message_ids(&mut hw);
    normalize_message_ids(&mut hn);
    assert_eq!(hw, hn);
    let types: Vec<String> = hw["result"]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|m| m.get("body").and_then(Value::as_str))
        .filter_map(|body| syneroym_roym_core::card::parse_card(body).ok())
        .map(|c| c.card_type)
        .collect();
    assert!(types.iter().any(|t| t == "deal-decline"), "{hw}");
}

#[tokio::test]
async fn scenario_want_bids_totals_and_kind_not_in_gives_parity() {
    let h = harness().await;
    prepare(&h).await;
    let now = wall_now();
    let (intent_id, _envelope, record_id) = create_want(&h, "want-bid-totals", "Rice", now).await;
    let conv = open_conv(&h, &peer_did()).await;

    let one = peer_want_quote(&PeerBid {
        conversation: &conv,
        sequence: 1,
        want_intent_id: &intent_id,
        want_record_id: &record_id,
        terms: first_terms(),
        issued_at: now,
        expires: now + 3_600,
        supersedes: None,
    });
    let two = peer_want_quote(&PeerBid {
        conversation: &conv,
        sequence: 2,
        want_intent_id: &intent_id,
        want_record_id: &record_id,
        terms: first_terms(),
        issued_at: now,
        expires: now + 3_600,
        supersedes: None,
    });
    let eep = peer_want_quote(&PeerBid {
        conversation: &conv,
        sequence: 3,
        want_intent_id: &intent_id,
        want_record_id: &record_id,
        terms: want_bid_terms_with_eep_give(),
        issued_at: now,
        expires: now + 3_600,
        supersedes: None,
    });
    deliver_bid_card(&h, "m-bid-totals-1", &conv, &one).await;
    deliver_bid_card(&h, "m-bid-totals-2", &conv, &two).await;
    deliver_bid_card(&h, "m-bid-totals-3", &conv, &eep).await;
    sync_conversation(&h, &conv).await;

    let (bw, bn) = bids(&h, &intent_id).await;
    assert_eq!(stripped(&bw), stripped(&bn));
    let rows = bw["result"]["bids"].as_array().unwrap();
    assert_eq!(rows.len(), 3, "two bids from one bidder plus one more: {bw}");
    for row in rows {
        assert_eq!(row["gives"].as_array().unwrap().len(), 1, "{row}");
        assert_eq!(row["receives"].as_array().unwrap().len(), 1, "{row}");
        assert_eq!(row["gives"][0]["giver"], "counterparty", "{row}");
        assert_eq!(row["receives"][0]["giver"], "quote-author", "{row}");
        assert_eq!(row["totals"]["gives_minor"], 50_000, "{row}");
        assert_eq!(row["totals"]["receives_minor"], 50_000, "{row}");
        assert_eq!(row["totals"]["currency"], "EUR", "{row}");
        assert_eq!(row["difference_minor"], 0, "{row}");
    }
    let eep_row = rows.iter().find(|b| b["quote_id"] == eep.quote_id).unwrap();
    assert!(
        eep_row["notices"].as_array().unwrap().iter().any(|n| n == "kind-not-in-gives"),
        "eep give is not in the want's gives: {eep_row}"
    );
    let plain_row = rows.iter().find(|b| b["quote_id"] == one.quote_id).unwrap();
    assert!(
        !plain_row["notices"].as_array().unwrap().iter().any(|n| n == "kind-not-in-gives"),
        "{plain_row}"
    );
}

#[tokio::test]
async fn scenario_revised_want_bid_replaces_the_old_row_parity() {
    let h = harness().await;
    prepare(&h).await;
    let now = wall_now();
    let (intent_id, _envelope, record_id) = create_want(&h, "want-bid-revision", "Rice", now).await;
    let conv = open_conv(&h, &peer_did()).await;
    let first = peer_want_quote(&PeerBid {
        conversation: &conv,
        sequence: 1,
        want_intent_id: &intent_id,
        want_record_id: &record_id,
        terms: first_terms(),
        issued_at: now,
        expires: now + 3_600,
        supersedes: None,
    });
    deliver_bid_card(&h, "m-bid-rev-1", &conv, &first).await;
    sync_conversation(&h, &conv).await;

    let mut revised_terms = first_terms();
    revised_terms["commitments"][1]["declared_value_minor"] = json!(51_000);
    let revised = peer_want_quote(&PeerBid {
        conversation: &conv,
        sequence: 1,
        want_intent_id: &intent_id,
        want_record_id: &record_id,
        terms: revised_terms,
        issued_at: now + 1,
        expires: now + 3_601,
        supersedes: Some(first.record_id.clone()),
    });
    assert_eq!(revised.quote_id, first.quote_id);
    assert_ne!(revised.record_id, first.record_id);
    deliver_bid_card(&h, "m-bid-rev-2", &conv, &revised).await;
    sync_conversation(&h, &conv).await;

    let (bw, bn) = bids(&h, &intent_id).await;
    assert_eq!(stripped(&bw), stripped(&bn));
    let rows = bw["result"]["bids"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "a revision replaces the old row: {bw}");
    assert_eq!(rows[0]["quote_id"], first.quote_id);
    assert_eq!(rows[0]["quote_record_id"], revised.record_id);
    assert_eq!(rows[0]["totals"]["gives_minor"], 51_000, "{bw}");
}

#[tokio::test]
async fn scenario_close_want_leaves_an_accepted_bid_and_is_idempotent_parity() {
    let h = harness().await;
    prepare(&h).await;
    let now = wall_now();
    let (intent_id, _envelope, record_id) = create_want(&h, "want-close", "Rice", now).await;
    let conv = open_conv(&h, &peer_did()).await;
    let accepted = peer_want_quote(&PeerBid {
        conversation: &conv,
        sequence: 1,
        want_intent_id: &intent_id,
        want_record_id: &record_id,
        terms: first_terms(),
        issued_at: now,
        expires: now + 3_600,
        supersedes: None,
    });
    let open = peer_want_quote(&PeerBid {
        conversation: &conv,
        sequence: 2,
        want_intent_id: &intent_id,
        want_record_id: &record_id,
        terms: first_terms(),
        issued_at: now,
        expires: now + 3_600,
        supersedes: None,
    });
    deliver_bid_card(&h, "m-close-bid-1", &conv, &accepted).await;
    deliver_bid_card(&h, "m-close-bid-2", &conv, &open).await;
    sync_conversation(&h, &conv).await;
    let (aw, _) =
        both_rpc(&h, "agreement.accept", json!({ "quote_record_id": accepted.record_id })).await;
    assert!(aw["result"]["record_id"].is_string(), "{aw}");

    let (cw, cn) = both_rpc(&h, "transaction.close-want", json!({ "intent_id": intent_id })).await;
    assert_eq!(stripped(&cw), stripped(&cn));
    assert!(cw["result"]["withdrawn_record_id"].is_string(), "{cw}");
    assert_eq!(cw["result"]["already_closed"], false, "{cw}");
    assert_eq!(cw["result"]["pending_declines"], 0, "{cw}");
    let declined: Vec<&str> =
        cw["result"]["declined"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    assert_eq!(declined, vec![open.quote_id.as_str()], "{cw}");

    let (gw, _) = both_rpc(&h, "intent.get", json!({ "intent_id": intent_id })).await;
    assert_eq!(gw["result"]["status"], "withdrawn", "{gw}");
    let (bw, _) = bids(&h, &intent_id).await;
    let rows = bw["result"]["bids"].as_array().unwrap();
    let accepted_row = rows.iter().find(|b| b["quote_id"] == accepted.quote_id).unwrap();
    let open_row = rows.iter().find(|b| b["quote_id"] == open.quote_id).unwrap();
    assert_eq!(accepted_row["state"], "accepting");
    assert_eq!(open_row["state"], "declined");
    assert_eq!(open_row["decline_code"], "want-closed");

    let (hw, _) = both_rpc(&h, "conversation.history", json!({ "conversation": conv })).await;
    let before = hw["result"]["messages"].as_array().unwrap().len();
    let (again_w, again_n) =
        both_rpc(&h, "transaction.close-want", json!({ "intent_id": intent_id })).await;
    assert_eq!(stripped(&again_w), stripped(&again_n));
    assert_eq!(again_w["result"]["already_closed"], true, "{again_w}");
    assert_eq!(again_w["result"]["declined"], json!([]), "{again_w}");
    assert_eq!(again_w["result"]["pending_declines"], 0, "{again_w}");
    let (hw2, _) = both_rpc(&h, "conversation.history", json!({ "conversation": conv })).await;
    assert_eq!(
        hw2["result"]["messages"].as_array().unwrap().len(),
        before,
        "a second close-want sends nothing new"
    );
}

#[tokio::test]
async fn scenario_close_want_refuses_an_offering_and_unknown_intent_parity() {
    let h = harness().await;
    prepare(&h).await;
    let (offering_id, _, _) =
        set_and_get(&h, full_offering_params("close-want-offer", "Fence")).await;
    let (ow, on) =
        both_rpc(&h, "transaction.close-want", json!({ "intent_id": offering_id })).await;
    assert_eq!(stripped(&ow), stripped(&on));
    assert_eq!(ow["error"]["code"], -32602, "{ow}");
    assert_eq!(ow["error"]["data"]["code"], "want-unknown", "{ow}");

    let (uw, un) =
        both_rpc(&h, "transaction.close-want", json!({ "intent_id": "int_missing_want" })).await;
    assert_eq!(stripped(&uw), stripped(&un));
    assert_eq!(uw["error"]["code"], -32602, "{uw}");
    assert_eq!(uw["error"]["data"]["code"], "want-unknown", "{uw}");
}

async fn assert_closed_want_keeps_bid_notices(
    h: &Harness,
    intent_id: &str,
    address: &str,
    record_id: &str,
    now: u64,
    published_quote_id: &str,
) {
    let (cw, cn) = both_rpc(h, "transaction.close-want", json!({ "intent_id": intent_id })).await;
    assert_eq!(stripped(&cw), stripped(&cn));
    assert!(cw["result"]["withdrawn_record_id"].is_string(), "{cw}");
    let withdrawn_row = json!({
        "intent_id": intent_id,
        "address": address,
        "kind": "want",
        "closes_at_secs": now + 86_400,
        "record_id": record_id,
        "published_at_secs": now,
        "checked_at_secs": now,
        "withdrawn": true,
        "done": false
    });
    let rows =
        vec![(format!("{intent_id}|{address}"), serde_json::to_vec(&withdrawn_row).unwrap())];
    for wasm in [true, false] {
        seed_service_rows(h, wasm, "exchange", "published_to", &rows).await;
    }
    let (bw, bn) = bids(h, intent_id).await;
    assert_eq!(stripped(&bw), stripped(&bn));
    let rows = bw["result"]["bids"].as_array().unwrap();
    let published_row = rows.iter().find(|b| b["quote_id"] == published_quote_id).unwrap();
    let published_notices: Vec<&str> =
        published_row["notices"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    assert!(!published_notices.contains(&"home-exchange-not-published"));
    assert!(!published_notices.contains(&"answers-earlier-version"));
}

#[tokio::test]
async fn scenario_bid_home_exchange_notice_uses_the_published_address_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    prepare(&h).await;
    let now = wall_now();
    let (intent_id, _envelope, record_id) =
        create_want(&h, "want-home-exchange", "Rice", now).await;
    let (info_w, info_n) = both_rpc(&h, "exchange.info", json!({})).await;
    assert_eq!(stripped(&info_w), stripped(&info_n));
    let address = info_w["result"]["address"].as_str().unwrap().to_string();

    // Create the published_to collection on each build, then seed the one row.
    both_rpc(&h, "exchange.published-to", json!({ "intent_id": intent_id })).await;
    let row = json!({
        "intent_id": intent_id,
        "address": address,
        "kind": "want",
        "closes_at_secs": now + 86_400,
        "record_id": record_id,
        "published_at_secs": now,
        "checked_at_secs": now,
        "withdrawn": false,
        "done": false
    });
    let rows = vec![(format!("{intent_id}|{address}"), serde_json::to_vec(&row).unwrap())];
    for wasm in [true, false] {
        seed_service_rows(&h, wasm, "exchange", "published_to", &rows).await;
    }

    let conv = open_conv(&h, &peer_did()).await;
    let missing = peer_want_quote(&PeerBid {
        conversation: &conv,
        sequence: 1,
        want_intent_id: &intent_id,
        want_record_id: &record_id,
        terms: want_bid_terms(None),
        issued_at: now,
        expires: now + 3_600,
        supersedes: None,
    });
    let unknown = peer_want_quote(&PeerBid {
        conversation: &conv,
        sequence: 2,
        want_intent_id: &intent_id,
        want_record_id: &record_id,
        terms: want_bid_terms(Some("did:key:zNotPublished")),
        issued_at: now,
        expires: now + 3_600,
        supersedes: None,
    });
    let published = peer_want_quote(&PeerBid {
        conversation: &conv,
        sequence: 3,
        want_intent_id: &intent_id,
        want_record_id: &record_id,
        terms: want_bid_terms(Some(&address)),
        issued_at: now,
        expires: now + 3_600,
        supersedes: None,
    });
    deliver_bid_card(&h, "m-home-1", &conv, &missing).await;
    deliver_bid_card(&h, "m-home-2", &conv, &unknown).await;
    deliver_bid_card(&h, "m-home-3", &conv, &published).await;
    sync_conversation(&h, &conv).await;

    let (bw, bn) = bids(&h, &intent_id).await;
    assert_eq!(stripped(&bw), stripped(&bn));
    let rows = bw["result"]["bids"].as_array().unwrap();
    let notice = |qid: &str| -> Vec<String> {
        rows.iter().find(|b| b["quote_id"] == qid).unwrap()["notices"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect()
    };
    assert!(notice(&missing.quote_id).contains(&"home-exchange-not-published".to_string()));
    assert!(notice(&unknown.quote_id).contains(&"home-exchange-not-published".to_string()));
    assert!(!notice(&published.quote_id).contains(&"home-exchange-not-published".to_string()));

    assert_closed_want_keeps_bid_notices(
        &h,
        &intent_id,
        &address,
        &record_id,
        now,
        &published.quote_id,
    )
    .await;
}
