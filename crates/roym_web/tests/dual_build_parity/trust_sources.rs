//! The searcher's own verdict on membership evidence a source serves, when
//! the source is a *second* SynOrg (a real directory with its own owner) or
//! a canned trust source whose evidence has one chosen defect. Everything a
//! directory says about itself is a claim; each scenario here is a claim
//! that must not become a verdict on the searcher's node.

use serde_json::{Value, json};

use super::{
    fixtures::*,
    helpers::*,
    trust_fixtures::*,
    trust_harness::{claimed_issuer_did, offering_owner_did, trust_issuer_did},
};

const SEARCHER_SEARCH_HIT: &str = "the one offering the trust source serves";

/// Adds `target` as a source and as a trusted authority, searches it and
/// asks it for the offering owner's status, on both builds. Returns
/// `(search hit's membership label, check-status's reply)`, having asserted
/// the two builds agree.
async fn canned_verdicts(h: &Harness, target: &str) -> (Value, Value) {
    add_trust(h, target).await;
    let (_rw, _rn, mw, mn) = fan_out(h, &[target]).await;
    assert_eq!(stripped(&mw), stripped(&mn));
    let hits = mw["result"]["hits"].as_array().unwrap();
    assert_eq!(hits.len(), 1, "{SEARCHER_SEARCH_HIT}: {mw}");
    assert_eq!(hits[0]["verified"], true, "the offering itself is genuine: {mw}");
    let sources = hits[0]["sources"].as_array().unwrap();
    assert_eq!(sources.len(), 1, "{mw}");
    let search_verdict = sources[0]["membership"].clone();

    let (cw, cn) = both_rpc(
        h,
        "directory.check-status",
        json!({
            "issuer_did": claimed_issuer_did(target),
            "member_did": offering_owner_did(),
        }),
    )
    .await;
    assert_eq!(stripped(&cw), stripped(&cn));
    (search_verdict, cw["result"].clone())
}

#[tokio::test]
async fn scenario_182_a_searcher_sees_valid_membership_per_source_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    ensure_dir2_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    publish_offering_to_dir2(&h, "hedge-trimming-182", "Version one").await;
    publish_offering_to_primary(&h, "hedge-trimming-182", "Version two").await;

    add_trust(&h, "did:key:hForeignWire").await;
    add_trust(&h, "did:key:hForeignWire2").await;
    let (_rw, _rn, mw, mn) = fan_out(&h, &["did:key:hForeignWire", "did:key:hForeignWire2"]).await;
    assert_eq!(stripped(&mw), stripped(&mn));
    let hits = mw["result"]["hits"].as_array().unwrap();
    assert_eq!(hits.len(), 1, "one offering, two sources: {mw}");
    let issuer_of = |source: &str| {
        let sources = hits[0]["sources"].as_array().unwrap();
        let s = sources.iter().find(|s| s["source"] == source).expect("source present");
        assert_eq!(s["membership"]["kind"], "verdict", "{source}: {mw}");
        assert_eq!(s["membership"]["state"], "valid", "{source}: {mw}");
        s["membership"]["issuer"].as_str().unwrap().to_string()
    };
    assert_eq!(issuer_of("did:key:hForeignWire"), owner_did());
    assert_eq!(issuer_of("did:key:hForeignWire2"), dir2_owner_did());
    assert_ne!(owner_did(), dir2_owner_did(), "the two directories are two different SynOrgs");

    let (sw, sn) = both_rpc(&h, "directory.sources", json!({})).await;
    assert_eq!(stripped(&sw), stripped(&sn));
    for row in sw["result"]["sources"].as_array().unwrap() {
        assert!(row.get("issuer_did").is_none(), "a source has no pinned issuer: {row}");
    }

    let (tw, tn) = both_rpc(&h, "trust.list", json!({})).await;
    assert_eq!(stripped(&tw), stripped(&tn));
    let authorities = tw["result"]["authorities"].as_array().unwrap();
    assert_eq!(authorities.len(), 2, "{tw}");
}

#[tokio::test]
async fn scenario_183_a_forged_credential_is_refused_on_the_searchers_node_parity() {
    let h = harness().await;

    // Control: a source whose evidence is sound is `valid`, so the
    // failures below are the evidence's and not the fixture's.
    let control = "did:key:hTrustValid";
    let (search, standing) = canned_verdicts(&h, control).await;
    assert_eq!(search["kind"], "verdict", "{search}");
    assert_eq!(search["state"], "valid", "{search}");
    assert_eq!(search["issuer"], json!(trust_issuer_did(control)), "{search}");
    assert_eq!(standing["verdict"]["state"], "valid", "{standing}");

    // A validly signed offering, and a credential whose signature is the
    // *peer's*, not the trusted issuer's.
    let forged = "did:key:hTrustForged";
    let (search, standing) = canned_verdicts(&h, forged).await;
    assert_eq!(search["kind"], "verdict", "{search}");
    assert_eq!(search["state"], "refused", "{search}");
    assert_eq!(standing["verdict"]["state"], "refused", "{standing}");
    assert_ne!(peer_did(), claimed_issuer_did(forged));
}

#[tokio::test]
async fn scenario_184_a_directory_asserting_an_expired_credential_does_not_win_parity() {
    let h = harness().await;
    let target = "did:key:hTrustExpired";
    let (search, standing) = canned_verdicts(&h, target).await;
    // Correctly signed by the trusted issuer, so this is `expired`, not `refused`.
    assert_eq!(search["kind"], "verdict", "{search}");
    assert_eq!(search["state"], "expired", "{search}");
    assert_eq!(standing["verdict"]["state"], "expired", "{standing}");
    assert!(search["expires_at_secs"].as_u64().unwrap() < 4_000_000_000, "{search}");
}

#[tokio::test]
async fn scenario_185_a_directory_asserting_an_out_of_scope_credential_does_not_win_parity() {
    let h = harness().await;
    let target = "did:key:hTrustOutOfScope";
    let (search, standing) = canned_verdicts(&h, target).await;
    assert_eq!(search["kind"], "verdict", "{search}");
    assert_eq!(search["state"], "out-of-scope", "{search}");
    assert_eq!(search["outside"], json!(["gardening"]), "names the category: {search}");
    // An offering-free membership check does not judge scope: the credential
    // is real and current, so it stays `valid` there. Scope is the
    // offering's question, asked only on a search hit.
    assert_eq!(standing["verdict"]["state"], "valid", "{standing}");
}

#[tokio::test]
async fn scenario_187_a_source_has_no_pinned_issuer_and_trust_is_keyed_by_issuer_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    ensure_dir2_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    publish_offering_to_dir2(&h, "pin-187", "Pinned").await;
    let second = "did:key:hForeignWire2";

    // Adding a source with a pinned issuer is refused: the source row has
    // no issuer field any more.
    let (aw, an) =
        both_rpc(&h, "directory.add-source", json!({ "did": second, "issuer_did": owner_did() }))
            .await;
    assert_eq!(stripped(&aw), stripped(&an));
    assert!(is_err(&aw, -32602), "{aw}");

    let (aw2, an2) = both_rpc(&h, "directory.add-source", json!({ "did": second })).await;
    assert_eq!(stripped(&aw2), stripped(&an2));
    assert!(aw2["result"]["source"].get("issuer_did").is_none(), "{aw2}");

    // Trust is bound to the DID the person confirmed: an answer naming
    // another issuer is refused, and the same issuer cannot move to a second
    // address without removing its old row first.
    let (mw, mn) =
        both_rpc(&h, "trust.add", json!({ "address": second, "issuer_did": owner_did() })).await;
    assert_eq!(stripped(&mw), stripped(&mn));
    assert!(is_err(&mw, -32602), "{mw}");
    assert_eq!(mw["error"]["data"]["code"], "issuer-mismatch", "{mw}");

    let (tw, tn) =
        both_rpc(&h, "trust.add", json!({ "address": second, "issuer_did": dir2_owner_did() }))
            .await;
    assert_eq!(stripped(&tw), stripped(&tn));
    assert_eq!(tw["result"]["authority"]["issuer_did"], json!(dir2_owner_did()), "{tw}");
    assert_eq!(tw["result"]["authority"]["address"], json!(second), "{tw}");

    let (aw, an) = both_rpc(
        &h,
        "trust.add",
        json!({ "address": "did:key:hForeignWire2Anon", "issuer_did": dir2_owner_did() }),
    )
    .await;
    assert_eq!(stripped(&aw), stripped(&an));
    assert!(is_err(&aw, -32602), "{aw}");
    assert_eq!(aw["error"]["data"]["code"], "issuer-already-trusted", "{aw}");

    let (tw2, tn2) =
        both_rpc(&h, "trust.add", json!({ "address": second, "issuer_did": dir2_owner_did() }))
            .await;
    assert_eq!(stripped(&tw2), stripped(&tn2));
    assert_eq!(tw2["result"]["authority"]["issuer_did"], json!(dir2_owner_did()), "{tw2}");

    let (lw, ln) = both_rpc(&h, "trust.list", json!({})).await;
    assert_eq!(stripped(&lw), stripped(&ln));
    assert_eq!(lw["result"]["authorities"].as_array().unwrap().len(), 1, "{lw}");
    assert_eq!(lw["result"]["authorities"][0]["issuer_did"], json!(dir2_owner_did()));
    assert_eq!(lw["result"]["authorities"][0]["address"], json!(second));

    let (rw, rn) = both_rpc(&h, "trust.remove", json!({ "issuer_did": dir2_owner_did() })).await;
    assert_eq!(stripped(&rw), stripped(&rn));
    assert_eq!(rw["result"]["removed"], true, "{rw}");

    // Search without trusting the authority says unknown-authority.
    let (_rw2, _rn2, mw, mn) = fan_out(&h, &[second]).await;
    assert_eq!(stripped(&mw), stripped(&mn));
    assert_eq!(
        mw["result"]["hits"][0]["sources"][0]["membership"]["kind"], "unknown-authority",
        "{mw}"
    );
}

#[tokio::test]
async fn scenario_193_a_credential_from_one_synorg_served_by_another_directory_is_refused_parity() {
    let h = harness().await;
    let target = "did:key:hTrustWrongSynOrg";
    // The source claims the second SynOrg's owner, but serves a
    // credential the first SynOrg's owner really signed.
    assert_eq!(claimed_issuer_did(target), dir2_owner_did());
    let (search, standing) = canned_verdicts(&h, target).await;
    assert_eq!(search["kind"], "verdict", "{search}");
    assert_eq!(search["state"], "refused", "{search}");
    assert_eq!(standing["verdict"]["state"], "refused", "{standing}");
    assert_eq!(standing["refreshed"], true, "the reply named the trusted issuer: {standing}");
}
