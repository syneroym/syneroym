//! Multi-node Roym flows shared by the directory, booking and trust e2e
//! tests: the searcher's client loop, a stranger's wire call, and the
//! request -> quote -> accept -> booking -> payment -> fulfilment steps.
//! Each is a step a test reads as one line, parameterised only by what
//! differs between the tests that use it.

use std::time::Duration;

use serde_json::{Value, json};
use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::transaction::DEFAULT_DATA_USE_NOTICE;
use syneroym_sdk::SyneroymClient;

use super::roym::{RoymNode as Node, fast_conversation_role, wait_delivered, wait_until};

pub const DIRECTORY_INTERFACE: &str = "syneroym-roym:directory/api@0.1.0";
pub const CATALOG_INTERFACE: &str = "syneroym-roym:catalog/api@0.1.0";

/// One JSON-RPC `invoke` frame delivered to `target_did`'s `interface`
/// over a real QUIC stream, from a freshly generated identity
/// with no delegation. The connection key is still verified by the
/// handshake, so the router reads `CallerOrigin::Verified(<generated
/// did>)` -- a stranger, not an anonymous caller. A truly key-less
/// `Anonymous` wire caller cannot be expressed over iroh; the parity
/// suite covers that arm with `AuthLevel::System`.
/// Returns the inner `envelope::Response`-shaped value the guest produced.
pub async fn stranger_wire_invoke(
    registry_url: &str,
    target_did: &str,
    interface: &str,
    method: &str,
    params: Value,
) -> Value {
    let frame = json!({ "method": method, "params": params }).to_string();
    let mut client = SyneroymClient::new_with_identity(
        target_did.to_string(),
        registry_url.to_string(),
        Identity::generate().unwrap(),
    )
    .with_registry_dht(false);
    client.connect().await.expect("anonymous caller failed to connect");
    let resp = client
        .request(interface, "invoke", json!([frame]))
        .await
        .expect("anonymous invoke returned a wire error");
    let _ = client.shutdown().await;
    let payload = resp.result.as_str().expect("guest returns a JSON string").to_string();
    serde_json::from_str(&payload).expect("guest payload is JSON")
}

pub fn hits(result: &Value) -> Vec<Value> {
    result["hits"].as_array().cloned().unwrap_or_default()
}

/// Drive the searcher client loop the way `roymctl roym directory find` and
/// the Hub do: `directory.find`. Returns `(run_id, merge_result)`.
pub async fn run_client_loop(node: &Node, query: Value) -> (String, Value) {
    let find_res = node.rpc_ok("directory.find", json!({ "query": query })).await;
    let run_id = find_res["run_id"].as_str().unwrap().to_string();
    (run_id, find_res)
}

pub async fn offering_envelope(node: &Node, intent_id: &str) -> String {
    let row = node.rpc_ok("intent.get", json!({ "intent_id": intent_id })).await;
    row["envelope"].as_str().unwrap().to_string()
}

/// `conversation.open` on a raw address with no contact entry, one message
/// sent and driven to `delivered` with retries.
pub async fn deliver_one_message(from: &Node, to_label: &str, address: &str, body: &str) {
    let opened = from.rpc_ok("conversation.open", json!({ "address": address })).await;
    let conv = opened["conversation_id"].as_str().unwrap().to_string();
    let sent =
        from.rpc_ok("conversation.send", json!({ "conversation": conv, "body": body })).await;
    let message_id = sent["message_id"].as_str().unwrap().to_string();
    assert_eq!(sent["state"], "pending", "born pending, from the host");
    let delivered = wait_until(Duration::from_secs(150), || {
        let (from, message_id) = (from, message_id.clone());
        async move {
            let _ = from.rpc("conversation.retry", json!({ "message_id": message_id })).await;
            let s = from
                .rpc_ok("conversation.delivery-status", json!({ "message_id": message_id }))
                .await;
            s["state"] == "delivered"
        }
    })
    .await;
    assert!(delivered, "{} -> {to_label} message must deliver: {body}", from.label);
}

/// Opens a conversation to the offering owner at `peer_address` and files one
/// request in it, delivered. Returns `(conversation id, request record id)`.
pub async fn open_request_conv(
    node: &Node,
    peer_address: &str,
    description: &str,
    categories: &[&str],
) -> (String, String) {
    let opened = node.rpc_ok("conversation.open", json!({ "address": peer_address })).await;
    let conv_id = opened["conversation_id"].as_str().unwrap().to_string();
    let req = node
        .rpc_ok(
            "enquiry.set",
            json!({
                "conversation": conv_id,
                "description": { "lang": "en", "text": description },
                "categories": categories,
                "data_use_notice": DEFAULT_DATA_USE_NOTICE,
            }),
        )
        .await;
    let msg_id = req["message_id"].as_str().unwrap().to_string();
    assert!(wait_delivered(node, &msg_id).await, "request delivered to quote author");
    (conv_id, req["record_id"].as_str().unwrap().to_string())
}

/// The quote author's own conversation id for the counterparty at
/// `peer_address`, once the counterparty's first message has arrived.
pub async fn quote_author_conv_for(y: &Node, peer_address: &str) -> String {
    let found = wait_until(Duration::from_secs(20), || async {
        let list = y.rpc_ok("conversation.list", json!({})).await;
        list["conversations"]
            .as_array()
            .map(|cs| cs.iter().any(|c| c["peer_address"] == peer_address))
            .unwrap_or(false)
    })
    .await;
    assert!(found, "quote author sees a conversation with {peer_address}");
    let list = y.rpc_ok("conversation.list", json!({})).await;
    list["conversations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["peer_address"] == peer_address)
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string()
}

/// Files the request that arrived in `quote_author_conv` and returns its record
/// id -- what `quote.set` names.
pub async fn request_record_on_quote_author(
    quote_author: &Node,
    quote_author_conv: &str,
) -> String {
    let _sync =
        quote_author.rpc_ok("transaction.sync", json!({ "conversation": quote_author_conv })).await;
    let thread = quote_author
        .rpc_ok("transaction.thread", json!({ "conversation": quote_author_conv }))
        .await;
    thread["cards"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["card_type"] == "enquiry")
        .expect("request card in the quote author's thread")["record_id"]
        .as_str()
        .unwrap()
        .to_string()
}

pub fn quote_terms(payee: &str, amount_minor: u64) -> Value {
    json!({
        "currency": "EUR",
        "commitments": [
            {
                "giver": "quote-author",
                "resource_kind": "goods-or-service",
                "kind": "fulfilment",
                "after": [],
                "description": { "lang": "en", "text": "Clear garden waste and green bin collection" },
                "declared_value_minor": amount_minor as i64,
                "location": { "where": "at-receiver", "address": "1 Garden Lane" },
            },
            {
                "giver": "counterparty",
                "resource_kind": "currency",
                "kind": "currency",
                "after": ["c1"],
                "description": { "lang": "en", "text": format!("EUR {:.2}", amount_minor as f64 / 100.0) },
                "declared_value_minor": amount_minor as i64,
                "payee": payee,
                "payment_methods": ["cash"],
                "tax_minor": 0,
                "fees_minor": 0,
            }
        ],
        "scope": { "lang": "en", "text": "Clear garden waste and green bin collection" },
        "cancellation_terms": { "lang": "en", "text": "24 hours notice required" },
        "refund_terms": { "lang": "en", "text": "Full refund if work not completed" },
        "dispute_path": { "lang": "en", "text": "Informal mediation" },
    })
}

/// The quote author quotes `request_record_id` against `slot_id`, delivered.
/// Returns the quote's record id.
pub async fn send_quote(
    quote_author: &Node,
    request_record_id: &str,
    intent_id: &str,
    slot_id: &str,
    terms: Value,
) -> String {
    let mut terms = terms;
    if !slot_id.is_empty() && !intent_id.is_empty() {
        terms["intent_id"] = json!(intent_id);
        if let Some(c) =
            terms.get_mut("commitments").and_then(|v| v.as_array_mut()).and_then(|a| a.get_mut(0))
        {
            c["resource_kind"] = json!("service-in-slot");
            c["extension"] = json!({ "id": "scheduling", "version": 1 });
            c["details"] = json!({
                "extension": "scheduling",
                "schema": "scheduling/slot@1",
                "data": {
                    "intent_id": intent_id,
                    "slot_id": slot_id,
                },
                "extra": []
            });
        }
    }
    send_quote_with(
        quote_author,
        json!({
            "enquiry_record_id": request_record_id,
            "expires_in_secs": 3600,
            "terms": terms,
        }),
    )
    .await
}

/// `quote.set` with the given params, delivered. Returns the quote's record id.
pub async fn send_quote_with(quote_author: &Node, params: Value) -> String {
    let quote = quote_author.rpc_ok("quote.set", params).await;
    let msg = quote["message_id"].as_str().unwrap().to_string();
    assert!(wait_delivered(quote_author, &msg).await, "the quote is delivered");
    quote["record_id"].as_str().unwrap().to_string()
}

/// The counterparty syncs the quote in and accepts it; the accept is delivered
/// and the pair is one half.
pub async fn accept_quote(counterparty: &Node, conversation: &str, quote_record_id: &str) {
    accept_quote_with(counterparty, conversation, json!({ "quote_record_id": quote_record_id }))
        .await;
}

/// Like [`accept_quote`], with the exact `agreement.accept` params: they may
/// say which version of the quote the counterparty read.
pub async fn accept_quote_with(counterparty: &Node, conversation: &str, params: Value) {
    counterparty.rpc_ok("transaction.sync", json!({ "conversation": conversation })).await;
    let accept = counterparty.rpc_ok("agreement.accept", params).await;
    assert_eq!(accept["pair"]["state"], "half");
    let msg = accept["message_id"].as_str().unwrap().to_string();
    assert!(wait_delivered(counterparty, &msg).await, "the accept is delivered");
}

pub async fn assert_no_directory(nodes: &[&Node]) {
    for node in nodes {
        let sources = node.rpc_ok("directory.sources", json!({})).await;
        let empty = sources["sources"].as_array().map(Vec::is_empty).unwrap_or(true);
        assert!(empty, "{} has no directory sources", node.label);
    }
}

/// The quote author's countersigned receipt reaches the winner, whose booking
/// then reads `scheduled`.
pub async fn wait_and_verify_winner_scheduled(
    node_y: &Node,
    owner_y_did: &str,
    winner_node: &Node,
    winner_quote_record_id: &str,
    winner_conv_id: &str,
    winner_conv_on_y: &str,
) {
    let y_thread_winner =
        node_y.rpc_ok("transaction.thread", json!({ "conversation": winner_conv_on_y })).await;
    let y_cards_winner = y_thread_winner["cards"].as_array().unwrap();
    let y_prov_card = y_cards_winner
        .iter()
        .find(|c| c["card_type"] == "agreement-receipt" && c["issuer"] == owner_y_did)
        .expect("quote author card in Y thread for winner");
    let prov_msg_id = y_prov_card["message_id"].as_str().unwrap();
    assert!(wait_delivered(node_y, prov_msg_id).await, "countersigned receipt delivered to winner");

    let synced = wait_until(Duration::from_secs(30), || async {
        winner_node.rpc_ok("transaction.sync", json!({ "conversation": winner_conv_id })).await;
        let winner_booking = winner_node
            .rpc_ok("agreement.get", json!({ "quote_record_id": winner_quote_record_id }))
            .await;
        winner_booking["state"] == "agreed"
    })
    .await;
    assert!(synced, "winner agreement reaches agreed");
}

/// Payment request, both acknowledgements, both fulfilment signatures, and
/// both sides' agreements `closed`. `payee` is the quote's own payee.
pub async fn complete_winner_lifecycle(
    winner_node: &Node,
    node_y: &Node,
    winner_quote_record_id: &str,
    winner_conv_id: &str,
    winner_conv_on_y: &str,
    payee: &str,
) {
    let pay_req = node_y
        .rpc_ok(
            "payment.request",
            json!({ "agreement": winner_quote_record_id, "commitment_id": "c2" }),
        )
        .await;
    let pay_req_msg = pay_req["message_id"].as_str().unwrap().to_string();
    assert!(wait_delivered(node_y, &pay_req_msg).await, "payment request delivered");

    winner_node.rpc_ok("transaction.sync", json!({ "conversation": winner_conv_id })).await;
    let winner_thread =
        winner_node.rpc_ok("transaction.thread", json!({ "conversation": winner_conv_id })).await;
    let pay_req_card = winner_thread["cards"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["card_type"] == "payment-request")
        .expect("payment-request card in winner's thread");
    assert_eq!(pay_req_card["agreement_payee"], payee);

    let x_ack = winner_node
        .rpc_ok(
            "payment.acknowledge",
            json!({ "agreement": winner_quote_record_id, "commitment_id": "c2" }),
        )
        .await;
    let x_ack_msg = x_ack["message_id"].as_str().unwrap().to_string();
    assert!(wait_delivered(winner_node, &x_ack_msg).await, "counterparty's payment ack delivered");

    node_y.rpc_ok("transaction.sync", json!({ "conversation": winner_conv_on_y })).await;
    let y_payment_after_counterparty = node_y
        .rpc_ok(
            "payment.get",
            json!({ "agreement": winner_quote_record_id, "commitment_id": "c2" }),
        )
        .await;
    assert_eq!(y_payment_after_counterparty["track"], "claimed");

    let y_ack = node_y
        .rpc_ok(
            "payment.acknowledge",
            json!({ "agreement": winner_quote_record_id, "commitment_id": "c2" }),
        )
        .await;
    assert_ne!(y_ack["state"], "already-recorded");
    let y_payment_after_quote_author = node_y
        .rpc_ok(
            "payment.get",
            json!({ "agreement": winner_quote_record_id, "commitment_id": "c2" }),
        )
        .await;
    assert_eq!(y_payment_after_quote_author["track"], "acknowledged");

    let y_fulfil = node_y
        .rpc_ok(
            "fulfilment.sign",
            json!({ "agreement": winner_quote_record_id, "commitment_id": "c1" }),
        )
        .await;
    let y_fulfil_msg = y_fulfil["message_id"].as_str().unwrap().to_string();
    assert!(
        wait_delivered(node_y, &y_fulfil_msg).await,
        "quote author's fulfilment sign delivered"
    );

    winner_node.rpc_ok("transaction.sync", json!({ "conversation": winner_conv_id })).await;
    let x_fulfil = winner_node
        .rpc_ok(
            "fulfilment.sign",
            json!({ "agreement": winner_quote_record_id, "commitment_id": "c1" }),
        )
        .await;
    let x_fulfil_msg = x_fulfil["message_id"].as_str().unwrap().to_string();
    assert!(
        wait_delivered(winner_node, &x_fulfil_msg).await,
        "counterparty's fulfilment sign delivered"
    );

    assert_booking_completed(
        node_y,
        winner_node,
        winner_quote_record_id,
        winner_conv_on_y,
        winner_conv_id,
    )
    .await;
}

/// Both sides sync until their agreement reads `closed`.
async fn assert_booking_completed(
    node_y: &Node,
    winner_node: &Node,
    quote_record_id: &str,
    conv_on_y: &str,
    conv_on_winner: &str,
) {
    let synced = wait_until(Duration::from_secs(30), || async {
        node_y.rpc_ok("transaction.sync", json!({ "conversation": conv_on_y })).await;
        let b = node_y.rpc_ok("agreement.get", json!({ "quote_record_id": quote_record_id })).await;
        b["state"] == "closed"
    })
    .await;
    assert!(synced, "quote author's agreement reaches closed");

    let synced_counterparty = wait_until(Duration::from_secs(30), || async {
        winner_node.rpc_ok("transaction.sync", json!({ "conversation": conv_on_winner })).await;
        let b = winner_node
            .rpc_ok("agreement.get", json!({ "quote_record_id": quote_record_id }))
            .await;
        b["state"] == "closed"
    })
    .await;
    assert!(synced_counterparty, "winner's own agreement reaches closed");
}

/// Whether the node holds a live reservation for `agreement`: a reservation
/// row in the scheduling bundle that no `free:` row ends.
pub async fn seat_is_taken(node: &Node, agreement: &str) -> bool {
    let bundle = node.rpc_ok("scheduling.export", json!({})).await;
    let rows = bundle["sections"]["reservations"].as_array().expect("reservations section");
    rows.iter().any(|row| {
        let id = row["id"].as_str().unwrap_or_default();
        let Some(reservation) = id.strip_prefix("rsv:") else { return false };
        row["payload"]["agreement"] == agreement
            && !rows.iter().any(|other| other["id"] == format!("free:{reservation}"))
    })
}

pub struct MixedFixture {
    pub _dir_x: tempfile::TempDir,
    pub _dir_y: tempfile::TempDir,
    pub node_x: Node,
    pub node_y: Node,
    pub conv_x: String,
    pub conv_y: String,
    pub req_x: String,
    pub owner_y_did: String,
}

pub async fn setup_mixed_fixture() -> MixedFixture {
    let dir_x = tempfile::tempdir().unwrap();
    let dir_y = tempfile::tempdir().unwrap();
    let owner_x = Identity::generate().unwrap();
    let owner_y = Identity::generate().unwrap();
    let owner_y_did = substrate::derive_did_key(&owner_y.public_key());

    let mut node_x = Node::boot(
        "node-x",
        dir_x.path().to_path_buf(),
        None,
        Identity::from_bytes(&owner_x.to_bytes()),
        fast_conversation_role(3600),
    )
    .await;
    let shared_registry = node_x.registry_url.clone();
    node_x.full_bring_up().await;

    let mut node_y = Node::boot(
        "node-y",
        dir_y.path().to_path_buf(),
        Some(shared_registry.clone()),
        Identity::from_bytes(&owner_y.to_bytes()),
        fast_conversation_role(3600),
    )
    .await;
    node_y.full_bring_up().await;

    let x_conv_did = node_x.dids["conversation"].clone();
    let y_conv_did = node_y.dids["conversation"].clone();

    node_x
        .rpc_ok(
            "profile.set",
            json!({ "display_name": "X", "conversation_address": x_conv_did, "lang": "en" }),
        )
        .await;
    node_y
        .rpc_ok(
            "profile.set",
            json!({ "display_name": "Y", "conversation_address": y_conv_did, "lang": "en" }),
        )
        .await;

    let (conv_x, _) =
        open_request_conv(&node_x, &y_conv_did, "Exchange skills and materials", &["gardening"])
            .await;
    let conv_y = quote_author_conv_for(&node_y, &x_conv_did).await;
    let req_x = request_record_on_quote_author(&node_y, &conv_y).await;

    MixedFixture {
        _dir_x: dir_x,
        _dir_y: dir_y,
        node_x,
        node_y,
        conv_x,
        conv_y,
        req_x,
        owner_y_did,
    }
}

pub async fn exchange_mixed_fulfilments(
    node_x: &Node,
    node_y: &Node,
    conv_x: &str,
    conv_y: &str,
    quote_rec_id: &str,
) {
    let y_f1 = node_y
        .rpc_ok("fulfilment.sign", json!({ "agreement": quote_rec_id, "commitment_id": "c1" }))
        .await;
    let y_f1_msg = y_f1["message_id"].as_str().unwrap();
    assert!(wait_delivered(node_y, y_f1_msg).await, "Y c1 fulfilment delivered");

    node_x.rpc_ok("transaction.sync", json!({ "conversation": conv_x })).await;
    let x_f1_rc = node_x
        .rpc_ok("fulfilment.sign", json!({ "agreement": quote_rec_id, "commitment_id": "c1" }))
        .await;
    let x_f1_msg = x_f1_rc["message_id"].as_str().unwrap();
    assert!(wait_delivered(node_x, x_f1_msg).await, "X c1 receiver half delivered");

    node_y.rpc_ok("transaction.sync", json!({ "conversation": conv_y })).await;

    let x_f2 = node_x
        .rpc_ok("fulfilment.sign", json!({ "agreement": quote_rec_id, "commitment_id": "c2" }))
        .await;
    let x_f2_msg = x_f2["message_id"].as_str().unwrap();
    assert!(wait_delivered(node_x, x_f2_msg).await, "X c2 fulfilment delivered");

    node_y.rpc_ok("transaction.sync", json!({ "conversation": conv_y })).await;
    let y_f2_rc = node_y
        .rpc_ok("fulfilment.sign", json!({ "agreement": quote_rec_id, "commitment_id": "c2" }))
        .await;
    let y_f2_msg = y_f2_rc["message_id"].as_str().unwrap();
    assert!(wait_delivered(node_y, y_f2_msg).await, "Y c2 receiver half delivered");
}
