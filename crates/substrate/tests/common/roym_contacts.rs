//! What the tests between people who know each other share: saving a contact,
//! and a small deal to speak about.

use std::time::Duration;

use serde_json::json;

use super::{
    roym::{RoymNode as Node, wait_until},
    roym_flow::{
        accept_quote, open_request_conv, quote_author_conv_for, quote_terms,
        request_record_on_quote_author, send_quote_with,
    },
    roym_want::sync,
};

/// Saves `other` in the contacts of `node`.
pub async fn saves_contact(node: &Node, other: &Node, name: &str) {
    node.rpc_ok(
        "contacts.upsert",
        json!({
            "person_did": other.owner_did(),
            "conversation_address": other.dids["conversation"],
            "display_name": name,
        }),
    )
    .await;
}

/// A formed deal with no home exchange, in which `bob` does the work for
/// `chitra`. Gives its agreement id.
pub async fn formed_deal(bob: &Node, chitra: &Node) -> String {
    let (chitra_conv, _) =
        open_request_conv(chitra, &bob.dids["conversation"], "A small job", &["groceries"]).await;
    let bob_conv = quote_author_conv_for(bob, &chitra.dids["conversation"]).await;
    let request = request_record_on_quote_author(bob, &bob_conv).await;
    let quote = json!({
        "enquiry_record_id": request,
        "expires_in_secs": 3600,
        "terms": quote_terms("Bob", 40_000),
    });
    let agreement = send_quote_with(bob, quote).await;
    accept_quote(chitra, &chitra_conv, &agreement).await;
    let agreed = wait_until(Duration::from_secs(60), || async {
        sync(chitra, &chitra_conv).await;
        sync(bob, &bob_conv).await;
        let receipt = bob.rpc_ok("agreement.get", json!({ "quote_record_id": agreement })).await;
        receipt["state"] == "agreed"
    })
    .await;
    assert!(agreed, "the deal is formed");
    agreement
}
