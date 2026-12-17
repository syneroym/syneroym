#![allow(
    clippy::cognitive_complexity,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    dead_code
)]
//! The Roym product's Directory service -- the search half -- end to end
//! across three genuinely independent `syneroym-substrate` instances, each
//! running the full Roym SynApp (the `wasm32-wasip2` build) under its own
//! owner identity, over real transports and one shared registry.
//!
//! Three nodes:
//!   * **Z** runs the SynOrg (the directory an offering owner publishes to and
//!     a searcher queries).
//!   * **Y** is the offering owner: it signs an offering and publishes it to Z.
//!   * **X** is the searcher: it adds Z as a source, calls `exchange.find` to
//!     fan out and merge in parallel, verifies every returned envelope, and
//!     engages the offering owner from the search result's own conversation
//!     address.
//!
//! It proves the non-visual half of the directory acceptance test: a
//! directory is a query target and never a required hub (the
//! find-and-engage path runs with no directory in
//! it, both before any publication exists and again at the end after one
//! has); results carry source and freshness, and the freshness a person
//! sees is computed on their own clock; missing evidence renders as
//! `unknown`, never as a positive default; the directory verifies nothing
//! on the searcher's behalf; a publication past the SynOrg's limit is
//! refused visibly to the offering owner; a stranger dialling in from a
//! self-minted identity reaches `exchange.search` and is refused
//! `member.list`, and -- because a generated key is still a verified
//! connection -- is admitted to `VerifiedOnly` `exchange.publish` (the
//! truly key-less anonymous arm lives in the parity suite); a stale or
//! absent certificate on
//! the offering owner's own node is indistinguishable, at the offering owner,
//! from "this directory does not want you"; two directories disagreeing about a
//! version surface the disagreement rather than resolve it silently; and
//! `exchange.unpublish` removes an offering from future search without
//! touching a copy a searcher already holds.
//!
//! Each node's substrate comes from `common::SubstrateNode` (with the Roym
//! config layered on through `.configure`); the domain `Node` here keeps the
//! deploy / login machinery on top. Only the first node hosts the community
//! registry -- three registry servers plus three iroh relays in one process
//! starve the first node's own registry out of its registration window on a
//! loaded machine, and the next heartbeat is an hour away -- so a node that
//! shares a registry drops its own `community_registry` role.
//!
//! No step here restarts a substrate, so there is no redeploy-after-restart
//! path to get wrong; the certificate-dependency sub-step uses a fresh
//! fourth node instead.
//!
//! Skips when the Roym wasm artifacts or the UI bundle are absent
//! (`mise run build:roym` / `mise run build:roym-ui`).

use rustls::crypto::aws_lc_rs;
use serde_json::{Value, json};
use syneroym_identity::{Identity, substrate};

mod common;

use common::{
    roym::{RoymNode as Node, roym_artifacts_present},
    roym_exchange::{establish_synorg, own_authority_policy, serve_exchange, serve_membership},
    roym_flow::{
        EXCHANGE_INTERFACE, deliver_one_message, hits, offering_envelope, run_client_loop,
        stranger_wire_invoke,
    },
};

fn offering_params(title: &str, summary: &str, shop_address: &str) -> Value {
    json!({
        "title": title,
        "summary": summary,
        "lang": "en",
        "categories": ["cycling"],
        "shop_address": shop_address,
        "price": { "currency": "EUR", "model": "per-hour", "amount_minor": 4000, "tax_included": true },
    "accepts": [{ "kind": "currency", "payee": "offering owner" }]
    })
}

#[tokio::test]
#[expect(clippy::too_many_lines, reason = "linear roym directory search across three substrates")]
async fn roym_exchange_search_half_across_three_substrates() {
    let _guard = common::serial_guard().await;
    let _ = aws_lc_rs::default_provider().install_default();
    if !roym_artifacts_present() {
        eprintln!("skipping: Roym wasm/UI artifacts not built (`mise run build:roym`)");
        return;
    }

    let dir_x = tempfile::tempdir().unwrap();
    let dir_y = tempfile::tempdir().unwrap();
    let dir_z = tempfile::tempdir().unwrap();
    let owner_x = Identity::generate().unwrap();
    let owner_y = Identity::generate().unwrap();
    let owner_z = Identity::generate().unwrap();

    // --- Step 1: three nodes boot, deploy Roym, enrol signing. -----------
    let mut node_x = Node::boot_default(
        "node-x",
        dir_x.path().to_path_buf(),
        None,
        Identity::from_bytes(&owner_x.to_bytes()),
    )
    .await;
    let shared_registry = node_x.registry_url.clone();
    node_x.full_bring_up().await;

    let mut node_y = Node::boot_default(
        "node-y",
        dir_y.path().to_path_buf(),
        Some(shared_registry.clone()),
        Identity::from_bytes(&owner_y.to_bytes()),
    )
    .await;
    node_y.full_bring_up().await;

    let mut node_z = Node::boot_default(
        "node-z",
        dir_z.path().to_path_buf(),
        Some(shared_registry.clone()),
        Identity::from_bytes(&owner_z.to_bytes()),
    )
    .await;
    node_z.full_bring_up().await;

    let z_dir_did = node_z.dids["exchange"].clone();
    let y_conv_did = node_y.dids["conversation"].clone();
    let owner_y_did = substrate::derive_did_key(&owner_y.public_key());
    let owner_z_did = substrate::derive_did_key(&owner_z.public_key());

    // --- Step 2: Z creates the SynOrg; X reads it back over a real
    //     transport with directory.probe-info. ---------------------------
    establish_synorg(
        &node_z,
        "South Bengaluru Trades",
        "Be honest. Show up. Fix what you break.",
        &["cycling", "plumbing"],
        "help@example.org",
        "Email support; unresolved after 14 days goes to arbitration.",
        30 * 24 * 3600,
        json!({ "window_secs": 24 * 3600, "max_per_window": 20 }),
    )
    .await;

    let z_info = node_x.rpc_ok("exchange.probe-info", json!({ "did": z_dir_did })).await;
    assert_eq!(
        z_info["name"], "South Bengaluru Trades",
        "X reads Z's SynOrg over the wire: {z_info}"
    );
    assert_eq!(z_info["retention_secs"], 30 * 24 * 3600);
    assert!(z_info.get("members").is_none(), "exchange.info carries no roster: {z_info}");
    assert_eq!(z_info["policy"]["mode"], "members", "{z_info}");

    // --- Step 3: Y creates a profile and a signed offering, in no
    //     directory. -----------------------------------------------------
    node_y
        .rpc_ok(
            "profile.set",
            json!({ "display_name": "Yara", "conversation_address": y_conv_did, "lang": "en" }),
        )
        .await;
    let y_offering = node_y
        .rpc_ok(
            "intent.set",
            offering_params("Bike repair", "Same-day, at your door.", &node_y.dids["catalog"]),
        )
        .await;
    let y_intent_id = y_offering["intent_id"].as_str().unwrap().to_string();
    let y_envelope = offering_envelope(&node_y, &y_intent_id).await;

    // --- Step 4: X reaches Y by direct link, no directory in the path.
    //     Runs BEFORE any publication exists anywhere. ------------------
    let x_verify = node_x.rpc_ok("intent.verify", json!({ "envelope": y_envelope })).await;
    assert_eq!(x_verify["verified"], true, "X verifies Y's offering with no directory: {x_verify}");
    assert_eq!(x_verify["conversation_address"], y_conv_did);
    deliver_one_message(&node_x, "node-y", &y_conv_did, "hello via direct link").await;

    // --- Step 5: Z adds Y to the roster and issues a membership
    //     credential -- a publish now needs one. -----------------------
    let member = node_z
        .rpc_ok("member.add", json!({ "did": owner_y_did, "note": "verified offering owner" }))
        .await;
    assert_eq!(member["did"], owner_y_did);
    let z_info_after = node_z.rpc_ok("membership.info", json!({})).await;
    assert_eq!(z_info_after["member_count"], 1, "info reports the roster size, not the roster");
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let credential = node_z
        .rpc_ok(
            "credential.issue",
            json!({
                "member_did": owner_y_did,
                "categories": ["cycling", "plumbing"],
                "expires_at_secs": now + 30 * 24 * 3600,
            }),
        )
        .await;
    assert!(credential["record_id"].is_string(), "Z issues Y a credential: {credential}");

    // --- Step 6: Y publishes to Z through directory.publish-to-source,
    //     over the wire, verified. --------------------------------------
    node_y
        .rpc_ok(
            "exchange.add-source",
            json!({ "did": z_dir_did, "label": "South Bengaluru Trades" }),
        )
        .await;
    let published = node_y
        .rpc_ok(
            "exchange.publish-to-source",
            json!({ "source": z_dir_did, "intent_id": y_intent_id }),
        )
        .await;
    assert_eq!(published["intent_id"], y_intent_id, "Y publishes to Z: {published}");
    let z_pubs = node_z.rpc_ok("exchange.publications", json!({})).await;
    assert_eq!(
        z_pubs["publications"].as_array().map(Vec::len),
        Some(1),
        "Z holds exactly Y's one publication: {z_pubs}"
    );

    // --- Step 7: X adds Z as a source and runs the client loop. --------
    let x_add = node_x.rpc_ok("exchange.add-source", json!({ "did": z_dir_did })).await;
    assert!(x_add["source"]["last_error"].is_null(), "X's probe of Z succeeded: {x_add}");
    let z_authority = node_z.rpc_ok("membership.info", json!({})).await;
    let z_authority_did = z_authority["address"].as_str().unwrap().to_string();
    let z_authority_issuer = z_authority["issuer_did"].as_str().unwrap().to_string();
    assert_eq!(z_authority_issuer, owner_z_did);
    node_x
        .rpc_ok(
            "trust.add",
            json!({ "address": z_authority_did, "issuer_did": z_authority_issuer }),
        )
        .await;

    let (run_id, merged) = run_client_loop(&node_x, json!({ "category": "cycling" })).await;
    let merged_hits = hits(&merged);
    assert_eq!(merged_hits.len(), 1, "one hit from Z: {merged}");
    let hit = merged_hits[0].clone();
    assert_eq!(hit["intent_id"], y_intent_id);
    assert_eq!(hit["issuer"], owner_y_did);
    assert_eq!(hit["revocation_status"], "unknown", "revocation renders unknown, never positive");
    assert_eq!(hit["sources"][0]["membership"]["kind"], "verdict", "{hit}");
    assert_eq!(
        hit["sources"][0]["membership"]["state"], "valid",
        "X's own check of the credential Z issued Y in step 5: {hit}"
    );
    assert!(hit["verified"].as_bool().unwrap_or(false), "X's own verdict, not Z's: {hit}");
    assert!(
        hit["age_secs"].as_u64().unwrap() < 3600,
        "age is computed on X's own clock, not Z's received_at: {hit}"
    );
    let hit_sources = hit["sources"].as_array().cloned().unwrap_or_default();
    assert_eq!(hit_sources.len(), 1);
    assert_eq!(hit_sources[0]["source"], z_dir_did, "the source is Z: {hit}");
    assert!(merged["refused"].as_array().is_none_or(|r| r.is_empty()), "nothing refused: {merged}");

    let record_id = hit["record_id"].as_str().unwrap().to_string();
    let run_env = node_x
        .rpc_ok("exchange.run-envelope", json!({ "run_id": run_id, "record_id": record_id }))
        .await;
    assert_eq!(
        run_env["envelope"].as_str(),
        Some(y_envelope.as_str()),
        "run-envelope returns bytes byte-identical to what Y signed"
    );

    // --- Step 8: X starts a conversation from the search result's own
    //     conversation_address, with no prior contact entry. -----------
    let result_address = hit["conversation_address"].as_str().unwrap().to_string();
    assert_eq!(result_address, y_conv_did);
    deliver_one_message(&node_x, "node-y", &result_address, "found you through the directory")
        .await;

    // --- Step 9: a stranger dialling in over the wire from a self-minted
    //     identity reaches directory.search, is refused member.list, and
    //     -- because a generated key is still a *verified* connection --
    //     is admitted to the VerifiedOnly directory.publish. -------------
    let stranger_search = stranger_wire_invoke(
        &shared_registry,
        &z_dir_did,
        EXCHANGE_INTERFACE,
        "exchange.search",
        json!({ "query": { "category": "cycling" } }),
    )
    .await;
    assert!(
        stranger_search["result"]["results"].as_array().is_some(),
        "a stranger may read a directory: {stranger_search}"
    );
    let stranger_members = stranger_wire_invoke(
        &shared_registry,
        &z_dir_did,
        EXCHANGE_INTERFACE,
        "member.list",
        json!({}),
    )
    .await;
    assert_eq!(
        stranger_members["error"]["code"], -32013,
        "member.list is never reachable off the node: {stranger_members}"
    );
    // `member.list` being refused proves only that the method is
    // unlisted, not anything about the caller's identity. `search`
    // (Open) and `publish` (VerifiedOnly) together do: this stranger is
    // admitted to both, which is only possible for a `Verified` caller.
    // A key-less, truly `Anonymous` wire caller -- refused `publish`
    // with -32013 -- is not expressible over iroh (every connection is
    // keyed); that arm is covered by parity scenario 80.
    let stranger_publish = stranger_wire_invoke(
        &shared_registry,
        &z_dir_did,
        EXCHANGE_INTERFACE,
        "exchange.publish",
        json!({ "envelope": y_envelope }),
    )
    .await;
    assert_ne!(
        stranger_publish["error"]["code"].as_i64(),
        Some(-32013),
        "a self-minted identity is a verified connection, so VerifiedOnly admits it: \
         {stranger_publish}"
    );

    // --- Step 10: Y publishes past the limit and is refused with a
    //     retry_after_secs, visible to Y. -------------------------------
    node_z
        .rpc_ok("exchange.set-limits", json!({ "window_secs": 24 * 3600, "max_per_window": 1 }))
        .await;
    let y_offering_2 = node_y
        .rpc_ok(
            "intent.set",
            offering_params(
                "Wheel truing",
                "Bring the wheel, wait ten minutes.",
                &node_y.dids["catalog"],
            ),
        )
        .await;
    let y_offering_2_id = y_offering_2["intent_id"].as_str().unwrap().to_string();
    let refused = node_y
        .rpc_err(
            "exchange.publish-to-source",
            json!({ "source": z_dir_did, "intent_id": y_offering_2_id }),
        )
        .await;
    assert_eq!(refused["code"], -32602, "over the limit is refused visibly: {refused}");
    assert!(
        refused["data"]["retry_after_secs"].as_u64().unwrap_or(0) > 0,
        "the refusal carries a retry_after_secs Y can act on: {refused}"
    );
    node_z
        .rpc_ok("exchange.set-limits", json!({ "window_secs": 24 * 3600, "max_per_window": 20 }))
        .await;

    // --- Step 11: Z unpublishes Y's offering; X's next search no longer
    //     returns it, and X's already-held copy is untouched. ----------
    node_z.rpc_ok("exchange.unpublish", json!({ "intent_id": y_intent_id })).await;
    let (_, after_unpublish) = run_client_loop(&node_x, json!({ "category": "cycling" })).await;
    assert!(
        hits(&after_unpublish).is_empty(),
        "the unpublished offering is gone from Z's search: {after_unpublish}"
    );
    let held_still_valid = node_x.rpc_ok("intent.verify", json!({ "envelope": y_envelope })).await;
    assert_eq!(
        held_still_valid["verified"], true,
        "unpublish never touches a copy the searcher already holds"
    );

    // --- Step 12: the no-directory regression. X removes Z as a source
    //     and step 4's whole path is re-run and passes -- at the end,
    //     after a directory has existed. -----------------------------
    node_x.rpc_ok("exchange.remove-source", json!({ "did": z_dir_did })).await;
    let (_, empty_run) = run_client_loop(&node_x, json!({})).await;
    assert!(hits(&empty_run).is_empty(), "no sources -> zero hits, no error: {empty_run}");
    let reverify = node_x.rpc_ok("intent.verify", json!({ "envelope": y_envelope })).await;
    assert_eq!(reverify["verified"], true, "the direct-link path still works with no directory");
    deliver_one_message(&node_x, "node-y", &y_conv_did, "still reachable without a directory")
        .await;

    // --- Step 13: two directories disagree about a version. Y's own node
    //     becomes a second SynOrg holding the older version of Y's
    //     offering; a search over both merges to one hit with
    //     versions_differ. ---------------------------------------------
    serve_membership(
        &node_y,
        "Yara's picks",
        "personal recommendations",
        &["cycling"],
        "yara@example.org",
        "n/a",
    )
    .await;
    let y_policy = own_authority_policy(&node_y).await;
    serve_exchange(
        &node_y,
        "Yara's picks",
        "personal recommendations",
        &["cycling"],
        "yara@example.org",
        "n/a",
        30 * 24 * 3600,
        json!({ "window_secs": 24 * 3600, "max_per_window": 20 }),
        y_policy,
    )
    .await;
    // Y issues itself a credential from its own new SynOrg -- a publish
    // needs one even for the owner's own directory.
    let y_now =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    node_y
        .rpc_ok(
            "credential.issue",
            json!({
                "member_did": owner_y_did,
                "categories": ["cycling"],
                "expires_at_secs": y_now + 30 * 24 * 3600,
            }),
        )
        .await;
    // The older version to Y's own directory (local publish, Internal
    // caller); a fresh, current version to Z.
    node_y.rpc_ok("exchange.publish", json!({ "envelope": y_envelope })).await;
    node_y
        .rpc_ok(
            "intent.set",
            json!({
                "title": "Bike repair",
                "summary": "Same-day, at your door. Now with loan bikes.",
                "lang": "en",
                "categories": ["cycling"],
                "shop_address": node_y.dids["catalog"],
                "price": { "currency": "EUR", "model": "per-hour", "amount_minor": 4500, "tax_included": true },
"accepts": [{ "kind": "currency", "payee": "offering owner" }]
            }),
        )
        .await;
    node_y
        .rpc_ok(
            "exchange.publish-to-source",
            json!({ "source": z_dir_did, "intent_id": y_intent_id }),
        )
        .await;

    let y_dir_did = node_y.dids["exchange"].clone();
    node_x.rpc_ok("exchange.add-source", json!({ "did": z_dir_did })).await;
    node_x.rpc_ok("exchange.add-source", json!({ "did": y_dir_did })).await;
    let (_, two_dir) = run_client_loop(&node_x, json!({ "category": "cycling" })).await;
    let two_hits = hits(&two_dir);
    assert_eq!(two_hits.len(), 1, "the two directories merge to one hit: {two_dir}");
    assert_eq!(two_hits[0]["versions_differ"], true, "the disagreement is surfaced: {two_dir}");
    assert_eq!(
        two_hits[0]["sources"].as_array().map(Vec::len),
        Some(2),
        "both directories are named in sources[]: {two_dir}"
    );

    // --- Step 13b: the loop at MAX_SOURCES, most sources unreachable. --
    for i in 0..6 {
        let bogus = substrate::derive_did_key(&Identity::generate().unwrap().public_key());
        node_x
            .rpc_ok("exchange.add-source", json!({ "did": bogus, "label": format!("bogus-{i}") }))
            .await;
    }
    let (_, ceiling_run) = run_client_loop(&node_x, json!({ "category": "cycling" })).await;
    assert_eq!(
        hits(&ceiling_run).len(),
        1,
        "the two live directories still contribute: {ceiling_run}"
    );
    let x_sources = node_x.rpc_ok("exchange.sources", json!({})).await;
    let source_rows = x_sources["sources"].as_array().cloned().unwrap_or_default();
    assert_eq!(source_rows.len(), 8, "X holds MAX_SOURCES sources: {x_sources}");
    let errored = source_rows.iter().filter(|s| !s["last_error"].is_null()).count();
    assert!(errored >= 6, "the unreachable sources each carry an error: {x_sources}");
    for s in &source_rows {
        assert_ne!(
            s["last_error"]["kind"], "not-started",
            "no source is blamed for this node's own admission limit: {s}"
        );
    }

    // --- Step 14: export / import of Z's directory bundles, then
    //     reindex, then an identical search. ---------------------------
    let z_before = node_z
        .rpc_ok("exchange.search", json!({ "query": json!({ "category": "cycling" }) }))
        .await;
    let z_bundle = node_z.rpc_ok("exchange.export", json!({})).await;
    node_z.rpc_ok("exchange.import", json!({ "bundle": z_bundle })).await;
    node_z.rpc_ok("exchange.reindex", json!({})).await;
    let z_after = node_z
        .rpc_ok("exchange.search", json!({ "query": json!({ "category": "cycling" }) }))
        .await;
    assert_eq!(
        z_before["results"].as_array().map(Vec::len),
        z_after["results"].as_array().map(Vec::len),
        "browse returns the same after export/import/reindex: {z_after}"
    );

    // --- Step 7b: the certificate dependency, over a real transport.
    //     A fresh offering owner whose directory service holds no instance
    //     certificate at all: publish-to-source fails with -32013,
    //     indistinguishable from "not yours to call". X stays up so the
    //     shared registry keeps resolving Z's directory for the newcomer.
    let dir_w = tempfile::tempdir().unwrap();
    let owner_w = Identity::generate().unwrap();
    let mut node_w = Node::boot_default(
        "node-w",
        dir_w.path().to_path_buf(),
        Some(shared_registry.clone()),
        Identity::from_bytes(&owner_w.to_bytes()),
    )
    .await;
    node_w.cert_overrides.skip_instance_cert = vec!["exchange".to_string()];
    node_w.full_bring_up().await;
    node_w
        .rpc_ok(
            "profile.set",
            json!({
                "display_name": "Wes",
                "conversation_address": node_w.dids["conversation"],
                "lang": "en",
            }),
        )
        .await;
    let w_offering = node_w
        .rpc_ok(
            "intent.set",
            offering_params("Frame welding", "Steel and titanium.", &node_w.dids["catalog"]),
        )
        .await;
    let w_intent_id = w_offering["intent_id"].as_str().unwrap().to_string();
    node_w.rpc_ok("exchange.add-source", json!({ "did": z_dir_did })).await;
    let w_refused = node_w
        .rpc_err(
            "exchange.publish-to-source",
            json!({ "source": z_dir_did, "intent_id": w_intent_id }),
        )
        .await;
    let w_text = w_refused.to_string();
    assert!(
        w_text.contains("32013"),
        "a stale/absent instance cert reads as 'not yours to call': {w_refused}"
    );

    node_w.teardown().await;
    node_z.teardown().await;
    node_y.teardown().await;
    node_x.teardown().await;
}
