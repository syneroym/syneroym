#![allow(
    clippy::cognitive_complexity,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    dead_code
)]
//! Cross-installation trust, end to end across three genuinely independent
//! `syneroym-substrate` instances, each running the full Roym SynApp (the
//! `wasm32-wasip2` build) under its own owner, over real transports and one
//! shared registry.
//!
//! Three people, three installations:
//!   * **Z** runs a SynOrg -- a directory whose owner issues signed membership
//!     credentials, and hosts the registry.
//!   * **Y** is an offering owner: a member of Z's SynOrg.
//!   * **X** is a searcher, who knows nothing but Z's directory address.
//!
//! The one test walks a searcher from a stranger's directory to a finished,
//! signed booking with an offering owner on a third installation, then watches
//! the SynOrg withdraw that offering owner: the verdict on the searcher's node
//! is the searcher's own, computed there from signed evidence, and a withdrawal
//! reaches a copy the searcher already holds only when they check again. It
//! ends by carrying the searcher's data, trust records included, onto a
//! clean installation.
//!
//! Skips when the Roym wasm artifacts or the UI bundle are absent
//! (`mise run build:roym` / `mise run build:roym-ui`).

use std::{
    path::Path,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use rustls::crypto::aws_lc_rs;
use serde_json::{Map, Value, json};
use syneroym_core::dht_registry::RegistryClient;
use syneroym_identity::{Identity, substrate};
use syneroym_sdk::SyneroymClient;

mod common;

use common::{
    roym::{RoymNode as Node, fast_conversation_role, roym_artifacts_present, wait_until},
    roym_exchange::{establish_synorg, own_authority_policy, serve_exchange, serve_membership},
    roym_flow::{
        accept_quote, complete_winner_lifecycle, hits, open_request_conv, quote_author_conv_for,
        quote_terms, request_record_on_quote_author, run_client_loop, send_quote,
        stranger_wire_invoke, wait_and_verify_winner_scheduled,
    },
};

const MEMBERSHIP_INTERFACE: &str = "syneroym-roym:membership/api@0.1.0";

const CREDENTIAL_DAYS: u64 = 30;
const PAYEE: &str = "Y Cycles";
/// A quoted slot far enough ahead that no test run reaches it.
const SLOT_START_SECS: u64 = 1_800_000_000;

/// The three installations and what the steps below pass between them.
struct Trio {
    z: Node,
    y: Node,
    x: Node,
    z_owner_did: String,
    y_owner_did: String,
    x_owner: Identity,
}

/// Z hosts the registry (three registry servers in one process starve each
/// other's registration window); Y and X resolve through it.
async fn boot_trio(dirs: &[&Path; 3]) -> Trio {
    let (owner_z, owner_y, owner_x) = (
        Identity::generate().unwrap(),
        Identity::generate().unwrap(),
        Identity::generate().unwrap(),
    );
    let z = Node::boot_ready(
        "node-z",
        dirs[0].to_path_buf(),
        None,
        Identity::from_bytes(&owner_z.to_bytes()),
        fast_conversation_role(3600),
    )
    .await;
    let registry = Some(z.registry_url.clone());
    let y = Node::boot_ready(
        "node-y",
        dirs[1].to_path_buf(),
        registry.clone(),
        Identity::from_bytes(&owner_y.to_bytes()),
        fast_conversation_role(3600),
    )
    .await;
    let x = Node::boot_ready(
        "node-x",
        dirs[2].to_path_buf(),
        registry,
        Identity::from_bytes(&owner_x.to_bytes()),
        fast_conversation_role(3600),
    )
    .await;
    Trio {
        z,
        y,
        x,
        z_owner_did: substrate::derive_did_key(&owner_z.public_key()),
        y_owner_did: substrate::derive_did_key(&owner_y.public_key()),
        x_owner: owner_x,
    }
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
}

/// Steps 1-2: Z declares its SynOrg; Y has a profile, a `cycling` offering
/// and one bookable slot. Returns `(intent_id, slot_id)`.
async fn set_up_synorg_and_offering_owner(t: &Trio) -> (String, String) {
    establish_synorg(
        &t.z,
        "Cycling Guild",
        "Be honest. Show up. Fix what you break.",
        &["cycling"],
        "help@example.org",
        "Email support; unresolved after 14 days goes to arbitration.",
        30 * 24 * 3600,
        json!({ "window_secs": 24 * 3600, "max_per_window": 20 }),
    )
    .await;

    t.y.rpc_ok(
        "profile.set",
        json!({
            "display_name": "Yara",
            "conversation_address": t.y.dids["conversation"],
            "lang": "en",
        }),
    )
    .await;
    let offering =
        t.y.rpc_ok(
            "intent.set",
            json!({
                "title": "Bike repair",
                "summary": "Same-day, at your door.",
                "lang": "en",
                "categories": ["cycling"],
                "shop_address": t.y.dids["catalog"],
                "price": { "currency": "EUR", "model": "fixed", "amount_minor": 6000, "tax_included": true },
"accepts": [{ "kind": "currency", "payee": PAYEE }]
            }),
        )
        .await;
    let intent_id = offering["intent_id"].as_str().unwrap().to_string();
    let slots = json!([{ "start_secs": SLOT_START_SECS, "end_secs": SLOT_START_SECS + 3600, "capacity": 1 }]);
    let avail =
        t.y.rpc_ok("availability.set", json!({ "intent_id": intent_id, "slots": slots })).await;
    (intent_id, avail["slot_ids"][0].as_str().unwrap().to_string())
}

/// Steps 3-5: a non-member's publish is refused with the reason; after Z
/// issues Y a credential, the same publish is accepted. Returns the
/// credential's record id and the expiry Z set.
async fn admit_the_offering_owner(t: &Trio, intent_id: &str) -> (String, u64) {
    let z_dir = &t.z.dids["exchange"];
    t.y.rpc_ok("exchange.add-source", json!({ "did": z_dir, "label": "Cycling Guild" })).await;
    let publish = json!({ "source": z_dir, "intent_id": intent_id });

    let refused = t.y.rpc_err("exchange.publish-to-source", publish.clone()).await;
    assert_eq!(refused["data"]["admission"], "not-admitted", "a non-member is refused: {refused}");
    let verdicts = refused["data"]["verdicts"].as_array().expect("verdicts in refusal");
    assert!(!verdicts.is_empty(), "the refusal names each authority: {refused}");
    assert_eq!(verdicts[0]["verdict"]["state"], "none", "and told why: {refused}");

    let expires_at_secs = now_secs() + CREDENTIAL_DAYS * 24 * 3600;
    let issued =
        t.z.rpc_ok(
            "credential.issue",
            json!({
                "member_did": t.y_owner_did,
                "categories": ["cycling"],
                "expires_at_secs": expires_at_secs,
            }),
        )
        .await;
    let published = t.y.rpc_ok("exchange.publish-to-source", publish).await;
    assert_eq!(published["intent_id"], intent_id, "a member's publish is accepted: {published}");
    (issued["record_id"].as_str().unwrap().to_string(), expires_at_secs)
}

/// Step 6: X adds Z knowing nothing but Z's directory address, and every
/// service X will later dial (Y's catalog and conversation, Z's directory)
/// has a registry record it can resolve. Returns Z's issuer as X pinned it.
async fn searcher_adds_the_directory(t: &Trio) -> String {
    let z_dir = &t.z.dids["exchange"];
    let added = t.x.rpc_ok("exchange.add-source", json!({ "did": z_dir })).await;
    assert!(added["source"]["last_error"].is_null(), "X's probe of Z succeeded: {added}");
    assert!(added["source"].get("issuer_did").is_none(), "a source has no pinned issuer: {added}");
    let (_run, untrusted) = run_client_loop(&t.x, json!({ "category": "cycling" })).await;
    assert_eq!(
        hits(&untrusted)[0]["sources"][0]["membership"]["kind"],
        "unknown-authority",
        "before the trust tick, the label is unknown-authority: {untrusted}"
    );
    let z_info = t.z.rpc_ok("membership.info", json!({})).await;
    let authority_address = z_info["address"].as_str().unwrap().to_string();
    let trusted = t
        .x
        .rpc_ok("trust.add", json!({ "address": authority_address, "issuer_did": t.z_owner_did }))
        .await;
    let issuer = trusted["authority"]["issuer_did"].as_str().unwrap().to_string();
    assert_eq!(issuer, t.z_owner_did, "X trusts the issuer Z's info named: {trusted}");

    let registry = RegistryClient::new(false, Some(t.z.registry_url.clone()));
    for (who, did) in [
        ("Y's catalog", &t.y.dids["catalog"]),
        ("Y's conversation", &t.y.dids["conversation"]),
        ("Z's directory", z_dir),
    ] {
        assert!(registry.lookup(did, true).await.is_ok(), "the registry resolves {who}");
    }
    issuer
}

/// Step 6b: a stranger with no token reads Y's evidence from Z, cannot call
/// a local-only verb, and cannot resolve a service that publishes no record.
async fn a_stranger_resolves_only_what_is_published(t: &Trio) {
    let registry = t.z.registry_url.clone();
    let membership_did = t.z.dids["membership"].clone();
    let standing = stranger_wire_invoke(
        &registry,
        &membership_did,
        MEMBERSHIP_INTERFACE,
        "membership.status",
        json!({ "member_did": t.y_owner_did }),
    )
    .await;
    assert_eq!(
        standing["result"]["evidence"]["credentials"].as_array().map(Vec::len),
        Some(1),
        "a stranger resolves Z's directory and reads Y's evidence: {standing}"
    );
    let offering = stranger_wire_invoke(
        &registry,
        &membership_did,
        MEMBERSHIP_INTERFACE,
        "credential.list",
        json!({}),
    )
    .await;
    assert_eq!(offering["error"]["code"], -32013, "credential.list is local-only: {offering}");

    let profile_did = &t.y.dids["profile"];
    let lookup = RegistryClient::new(false, Some(registry.clone())).lookup(profile_did, true).await;
    assert!(lookup.is_err(), "a private service publishes no registry record");
    let mut client = SyneroymClient::new_with_identity(
        profile_did.clone(),
        registry,
        Identity::generate().unwrap(),
    )
    .with_registry_dht(false);
    assert!(client.connect().await.is_err(), "and so cannot be dialled either");
}

/// Step 7: X searches; the one hit's membership verdict was computed on X's
/// node from Z's signed evidence.
async fn searcher_searches(t: &Trio, intent_id: &str, expires_at_secs: u64) -> Value {
    let (_run, merged) = run_client_loop(&t.x, json!({ "category": "cycling" })).await;
    let found = hits(&merged);
    assert_eq!(found.len(), 1, "one hit from Z: {merged}");
    let hit = found[0].clone();
    assert_eq!(hit["intent_id"], intent_id);
    let membership = &hit["sources"][0]["membership"];
    assert_eq!(membership["kind"], "verdict", "{hit}");
    assert_eq!(membership["state"], "valid", "{hit}");
    assert_eq!(membership["issuer"], t.z_owner_did, "{hit}");
    assert_eq!(membership["scope"]["categories"], json!(["cycling"]), "{hit}");
    assert_eq!(membership["expires_at_secs"], expires_at_secs, "{hit}");
    hit
}

/// Step 7b: removing Z from X's trusted authorities makes the same hit
/// unknown-authority; adding Z back restores the valid label.
async fn removing_the_authority_makes_the_label_unknown(t: &Trio, intent_id: &str) {
    let removed = t.x.rpc_ok("trust.remove", json!({ "issuer_did": t.z_owner_did })).await;
    assert_eq!(removed["removed"], true, "X removed Z's authority: {removed}");
    let (_run, merged) = run_client_loop(&t.x, json!({ "category": "cycling" })).await;
    let found = hits(&merged);
    assert_eq!(found.len(), 1, "Z still serves the hit: {merged}");
    assert_eq!(found[0]["intent_id"], intent_id);
    assert_eq!(
        found[0]["sources"][0]["membership"]["kind"], "unknown-authority",
        "untrusted evidence is labelled unknown-authority: {merged}"
    );

    let z_info = t.z.rpc_ok("membership.info", json!({})).await;
    let authority_address = z_info["address"].as_str().unwrap().to_string();
    let trusted = t
        .x
        .rpc_ok("trust.add", json!({ "address": authority_address, "issuer_did": t.z_owner_did }))
        .await;
    assert_eq!(trusted["authority"]["issuer_did"], t.z_owner_did, "{trusted}");
}

/// Step 8: X hires Y from the hit's own conversation address, through to
/// both sides' signed fulfilment. Nothing about Y but what the hit carried.
/// Returns the agreement's quote record id.
async fn hire_the_offering_owner(t: &Trio, hit: &Value, intent_id: &str, slot_id: &str) -> String {
    let address = hit["conversation_address"].as_str().unwrap();
    t.x.rpc_ok(
        "profile.set",
        json!({
            "display_name": "Xavi",
            "conversation_address": t.x.dids["conversation"],
            "lang": "en",
        }),
    )
    .await;
    let (x_conv, _request) = open_request_conv(&t.x, address, "Fix my bike", &["cycling"]).await;
    let y_conv = quote_author_conv_for(&t.y, &t.x.dids["conversation"]).await;
    let request = request_record_on_quote_author(&t.y, &y_conv).await;
    let quote = send_quote(&t.y, &request, intent_id, slot_id, quote_terms(PAYEE, 6000)).await;
    accept_quote(&t.x, &x_conv, &quote).await;

    t.y.rpc_ok("transaction.sync", json!({ "conversation": y_conv })).await;
    wait_and_verify_winner_scheduled(&t.y, &t.y_owner_did, &t.x, &quote, &x_conv, &y_conv).await;
    complete_winner_lifecycle(&t.x, &t.y, &quote, &x_conv, &y_conv, PAYEE).await;
    quote
}

/// The verdict X's node holds for Y from Z's directory, as `exchange.
/// memberships` reports it: `(verdict state, as_of_secs)`.
async fn held_verdict(t: &Trio) -> (String, u64) {
    let held = t.x.rpc_ok("exchange.memberships", json!({ "member_did": t.y_owner_did })).await;
    let row = &held["memberships"][0];
    (row["verdict"]["state"].as_str().unwrap().to_string(), row["as_of_secs"].as_u64().unwrap())
}

/// Steps 9-11: Z suspends Y. The result vanishes from X's next search; X's
/// held copy still says `valid` and keeps its old date -- the product does
/// not claim an instant removal -- until X checks again.
async fn suspension_reaches_the_searcher_only_on_check(t: &Trio) {
    let (state_before, as_of_before) = held_verdict(t).await;
    assert_eq!(state_before, "valid");

    t.z.rpc_ok(
        "member.suspend",
        json!({ "member_did": t.y_owner_did, "rule": "r1", "reason": "test" }),
    )
    .await;
    let removed = wait_until(Duration::from_secs(5), || async {
        let b =
            t.z.rpc_ok("exchange.search", json!({ "query": json!({ "category": "cycling" }) }))
                .await;
        b["results"].as_array().is_some_and(Vec::is_empty)
    })
    .await;
    assert!(removed, "the same-node drive removed the suspended member within 5s");

    let (_run, merged) = run_client_loop(&t.x, json!({ "category": "cycling" })).await;
    assert!(hits(&merged).is_empty(), "the suspended member's offering is gone: {merged}");

    let (state_stale, as_of_stale) = held_verdict(t).await;
    assert_eq!(state_stale, "valid", "the copy X already holds is not rewritten by a search");
    assert_eq!(as_of_stale, as_of_before, "and keeps its own date");

    let checked =
        t.x.rpc_ok(
            "exchange.check-status",
            json!({ "issuer_did": t.z_owner_did, "member_did": t.y_owner_did }),
        )
        .await;
    assert_eq!(checked["verdict"]["state"], "suspended", "{checked}");
    assert_eq!(checked["refreshed"], true, "{checked}");
}

/// Step 12: Z revokes the credential; X's next check says so.
async fn revocation_reaches_the_searcher_on_check(t: &Trio, credential_id: &str) {
    t.z.rpc_ok(
        "revocation.issue",
        json!({ "credential_record_id": credential_id, "reason": "left the guild" }),
    )
    .await;
    let checked =
        t.x.rpc_ok(
            "exchange.check-status",
            json!({ "issuer_did": t.z_owner_did, "member_did": t.y_owner_did }),
        )
        .await;
    assert_eq!(checked["verdict"]["state"], "revoked", "{checked}");
}

const DATA_SERVICES: &[&str] = &[
    "profile",
    "catalog",
    "conversation",
    "transaction",
    "scheduling",
    "membership",
    "exchange",
    "obligation",
];

/// Step 13: X's data goes onto a clean installation under X's own owner
/// identity. The held membership for Y still evaluates `revoked` there --
/// re-evaluated from the stored evidence, not a stored verdict -- and the
/// finished agreement is intact.
async fn searcher_leaves_with_their_data(t: &Trio, dir: &Path, quote_record_id: &str) {
    let mut bundles = Map::new();
    for svc in DATA_SERVICES {
        bundles.insert((*svc).to_string(), t.x.rpc_ok(&format!("{svc}.export"), json!({})).await);
    }
    let x2 = Node::boot_ready(
        "node-x2",
        dir.to_path_buf(),
        Some(t.z.registry_url.clone()),
        Identity::from_bytes(&t.x_owner.to_bytes()),
        fast_conversation_role(3600),
    )
    .await;
    for svc in DATA_SERVICES {
        let imported = x2.rpc(&format!("{svc}.import"), json!({ "bundle": bundles[*svc] })).await;
        assert!(imported.get("error").is_none(), "{svc} import onto the clean node: {imported}");
    }

    let held = x2.rpc_ok("exchange.memberships", json!({ "member_did": t.y_owner_did })).await;
    assert_eq!(held["memberships"][0]["verdict"]["state"], "revoked", "{held}");

    let agreement = x2.rpc_ok("agreement.get", json!({ "quote_record_id": quote_record_id })).await;
    assert_eq!(agreement["state"], "closed", "the finished agreement came across: {agreement}");

    let verified = x2
        .rpc_ok("agreement.verify", json!({ "envelope": agreement["counterparty"]["envelope"] }))
        .await;
    assert_eq!(verified["verified"], true, "X's own signed agreement still verifies: {verified}");
    x2.teardown().await;
}

#[tokio::test]
async fn a_searcher_hires_a_member_found_through_a_synorg_on_a_third_installation() {
    let _guard = common::serial_guard().await;
    let _ = aws_lc_rs::default_provider().install_default();
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let started = Instant::now();
    let dirs =
        [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()];
    let x2_dir = tempfile::tempdir().unwrap();

    let t = boot_trio(&[dirs[0].path(), dirs[1].path(), dirs[2].path()]).await;
    let (intent_id, slot_id) = set_up_synorg_and_offering_owner(&t).await;
    let (credential_id, expires_at_secs) = admit_the_offering_owner(&t, &intent_id).await;
    searcher_adds_the_directory(&t).await;
    a_stranger_resolves_only_what_is_published(&t).await;
    let hit = searcher_searches(&t, &intent_id, expires_at_secs).await;
    removing_the_authority_makes_the_label_unknown(&t, &intent_id).await;
    let quote = hire_the_offering_owner(&t, &hit, &intent_id, &slot_id).await;
    suspension_reaches_the_searcher_only_on_check(&t).await;
    revocation_reaches_the_searcher_on_check(&t, &credential_id).await;
    searcher_leaves_with_their_data(&t, x2_dir.path(), &quote).await;

    eprintln!("roym_trust_e2e wall time: {:?}", started.elapsed());
    t.x.teardown().await;
    t.y.teardown().await;
    t.z.teardown().await;
}

/// Boots a node whose own authority and exchange are set up, whose owner is a
/// member with one published offering that search lists. Returns the node
/// and the owner's credential id.
async fn node_with_a_published_member(
    label: &'static str,
    dir: &Path,
    registry: Option<String>,
) -> (Node, String) {
    let owner = Identity::generate().unwrap();
    let node = Node::boot_ready(
        label,
        dir.to_path_buf(),
        registry,
        Identity::from_bytes(&owner.to_bytes()),
        fast_conversation_role(3600),
    )
    .await;
    let owner_did = node.owner_did();
    node.rpc_ok(
        "profile.set",
        json!({
            "display_name": "Revocation Owner",
            "conversation_address": node.dids["conversation"],
            "lang": "en",
        }),
    )
    .await;
    establish_synorg(
        &node,
        "Revocation Guild",
        "Be honest.",
        &["cycling"],
        "help@example.org",
        "Write first.",
        30 * 24 * 3600,
        json!({ "window_secs": 24 * 3600, "max_per_window": 20 }),
    )
    .await;
    let expires_at_secs = now_secs() + CREDENTIAL_DAYS * 24 * 3600;
    let credential = node
        .rpc_ok(
            "credential.issue",
            json!({
                "member_did": owner_did,
                "categories": ["cycling"],
                "expires_at_secs": expires_at_secs,
            }),
        )
        .await;
    let offering = node
        .rpc_ok(
            "intent.set",
            json!({
                "title": "Revocation bike repair",
                "summary": "Same-day, at your door.",
                "lang": "en",
                "categories": ["cycling"],
                "shop_address": node.dids["catalog"],
                "price": { "currency": "EUR", "model": "fixed", "amount_minor": 6000, "tax_included": true },
                "accepts": [{ "kind": "currency", "payee": PAYEE }]
            }),
        )
        .await;
    let intent_id = offering["intent_id"].as_str().unwrap().to_string();
    let got = node.rpc_ok("intent.get", json!({ "intent_id": intent_id })).await;
    let envelope = got["envelope"].as_str().unwrap().to_string();
    node.rpc_ok("exchange.publish", json!({ "envelope": envelope })).await;
    let before =
        node.rpc_ok("exchange.search", json!({ "query": json!({ "category": "cycling" }) })).await;
    assert_eq!(before["results"].as_array().map(Vec::len), Some(1), "{before}");
    (node, credential["record_id"].as_str().unwrap().to_string())
}

/// Revokes the credential and expects search to stop listing the offering
/// within five seconds.
async fn revocation_empties_search_within_five_seconds(node: &Node, credential_id: &str) {
    node.rpc_ok(
        "revocation.issue",
        json!({ "credential_record_id": credential_id, "reason": "left the guild" }),
    )
    .await;
    let removed = wait_until(Duration::from_secs(5), || async {
        let b = node
            .rpc_ok("exchange.search", json!({ "query": json!({ "category": "cycling" }) }))
            .await;
        b["results"].as_array().is_some_and(Vec::is_empty)
    })
    .await;
    assert!(removed, "revocation must remove the offering from search within 5s");
    let after =
        node.rpc_ok("exchange.search", json!({ "query": json!({ "category": "cycling" }) })).await;
    assert_eq!(after["results"].as_array().map(Vec::len), Some(0), "{after}");
}

#[tokio::test]
async fn revocation_removes_the_offering_from_search_within_five_seconds() {
    let _guard = common::serial_guard().await;
    let _ = aws_lc_rs::default_provider().install_default();
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let (node, credential_id) = node_with_a_published_member("node-revoke", dir.path(), None).await;
    revocation_empties_search_within_five_seconds(&node, &credential_id).await;
    node.teardown().await;
}

/// A remote authority that went down does not slow the own authority: the
/// own authority is read alone, before the batch that holds the remote one.
#[tokio::test]
async fn revocation_at_the_own_authority_is_seen_within_five_seconds_with_a_remote_authority_down()
{
    let _guard = common::serial_guard().await;
    let _ = aws_lc_rs::default_provider().install_default();
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }
    let (dir, remote_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (node, credential_id) =
        node_with_a_published_member("node-own-authority", dir.path(), None).await;
    let mut remote = Node::boot_ready(
        "node-remote-authority",
        remote_dir.path().to_path_buf(),
        Some(node.registry_url.clone()),
        Identity::generate().unwrap(),
        fast_conversation_role(3600),
    )
    .await;
    serve_membership(
        &remote,
        "Remote Guild",
        "Be honest.",
        &["cycling"],
        "help@example.org",
        "Write first.",
    )
    .await;
    let own = own_authority_policy(&node).await;
    let remote_policy = own_authority_policy(&remote).await;
    serve_exchange(
        &node,
        "Revocation Guild",
        "Be honest.",
        &["cycling"],
        "help@example.org",
        "Write first.",
        30 * 24 * 3600,
        json!({ "window_secs": 24 * 3600, "max_per_window": 20 }),
        json!({
            "mode": "members",
            "authorities": [own["authorities"][0], remote_policy["authorities"][0]],
        }),
    )
    .await;
    remote.stop(None).await;

    revocation_empties_search_within_five_seconds(&node, &credential_id).await;
    node.teardown().await;
}
