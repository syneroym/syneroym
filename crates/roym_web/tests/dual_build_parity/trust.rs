//! Cross-installation trust: the exchange's own signed credential,
//! revocation and moderation-decision verbs, and the search filter they
//! drive. This file covers the credential lifecycle, the publish gate, the
//! search filter, and the searcher's own held-copy re-evaluation on the
//! single exchange the harness gives every other scenario. Scenarios that
//! need a second SynOrg, or a canned source serving defective evidence, are
//! in `trust_sources.rs`; the member-standing decision cap has its own
//! scenarios in `trust_evidence_cap.rs`.

use serde_json::{Value, json};
use syneroym_roym_core::{browse::MAX_PAGE_SIZE, membership::MAX_EVIDENCE_CREDENTIALS, services};
use syneroym_rpc::framing::MAX_FRAME_SIZE;
use syneroym_signed_record::Envelope;

use super::{fixtures::*, helpers::*, trust_fixtures::*};

#[tokio::test]
async fn scenario_173_credential_issue_signs_under_the_owner_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;

    let (w, n) = issue_credential(&h, &peer_did()).await;
    assert_eq!(stripped(&w), stripped(&n));
    let env_w: Envelope = serde_json::from_str(w["result"]["envelope"].as_str().unwrap()).unwrap();
    assert_eq!(env_w.issuer, owner_did());
    assert_eq!(env_w.subject, peer_did());
    assert!(env_w.expires_at_secs.is_some());
}

#[tokio::test]
async fn scenario_174_credential_issue_refuses_bad_input_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    let now = fixture_credential_expires_at_secs();

    // Not a did:key.
    let (w, n) = both_rpc(
        &h,
        "credential.issue",
        json!({ "member_did": "not-a-did", "categories": FIXTURE_CATEGORIES, "expires_at_secs": now }),
    )
    .await;
    assert_eq!(stripped(&w), stripped(&n));
    assert!(is_err(&w, -32602), "{w}");

    // Expiry already past.
    let (w, _) = both_rpc(
        &h,
        "credential.issue",
        json!({ "member_did": peer_did(), "categories": FIXTURE_CATEGORIES, "expires_at_secs": 1 }),
    )
    .await;
    assert!(is_err(&w, -32602), "{w}");

    // Category not one of the SynOrg's own.
    let (w, _) = both_rpc(
        &h,
        "credential.issue",
        json!({ "member_did": peer_did(), "categories": ["plumbing"], "expires_at_secs": now }),
    )
    .await;
    assert!(is_err(&w, -32602), "{w}");

    // Not enrolled: a fresh SynOrg with no signing certificate.
    let h2 = harness().await;
    both_rpc(
        &h2,
        "exchange.set-settings",
        json!({
            "name": "Guild", "rules": "r", "area": [], "categories": FIXTURE_CATEGORIES,
            "support_contact": "s@example.org", "dispute_path": "d",
            "retention_secs": 2_592_000,
            "publication_limits": { "window_secs": 86400, "max_per_window": 20 }
        }),
    )
    .await;
    let (w, _) = both_rpc(
        &h2,
        "credential.issue",
        json!({ "member_did": peer_did(), "categories": FIXTURE_CATEGORIES, "expires_at_secs": now }),
    )
    .await;
    assert!(is_err(&w, -32602), "{w}");
}

#[tokio::test]
async fn scenario_175_standing_over_the_wire_is_open_and_bounded_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;

    // Anonymous, no source registered, no token -- works.
    let (w, n) = wire_invoke(
        &h,
        services::MEMBERSHIP,
        &env("membership.status", json!({ "member_did": owner_did() })),
    )
    .await;
    assert_eq!(stripped(&w), stripped(&n));
    assert_eq!(w["result"]["evidence"]["credentials"].as_array().unwrap().len(), 1, "{w}");

    // Unknown member (nobody `ensure_synorg` granted a credential) ->
    // empty evidence, not an error.
    let (w, _) = wire_invoke(
        &h,
        services::MEMBERSHIP,
        &env("membership.status", json!({ "member_did": stranger_did() })),
    )
    .await;
    assert_eq!(w["result"]["evidence"]["credentials"].as_array().unwrap().len(), 0, "{w}");

    // Bounded: issuing more credentials than the cap still answers exactly
    // MAX_EVIDENCE_CREDENTIALS (4), not fewer. Each iteration's expiry is
    // nudged by `i` seconds so the six new envelopes cannot collide on
    // content -- and so on stored record id -- with each other even when
    // the harness's pinned signing clock ties their `issued_at_secs`.
    for i in 0..6u64 {
        both_rpc(
            &h,
            "credential.issue",
            json!({
                "member_did": owner_did(),
                "categories": FIXTURE_CATEGORIES,
                "expires_at_secs": fixture_credential_expires_at_secs() + i,
            }),
        )
        .await;
    }
    let (w, _) = wire_invoke(
        &h,
        services::MEMBERSHIP,
        &env("membership.status", json!({ "member_did": owner_did() })),
    )
    .await;
    assert_eq!(w["result"]["evidence"]["credentials"].as_array().unwrap().len(), 4, "{w}");
}

#[tokio::test]
async fn scenario_176_publish_by_a_non_member_is_refused_then_admitted_after_issue_parity() {
    let h = harness().await;
    // Settings only -- no credential yet.
    set_membership_authority(&h).await;
    exchange_set_settings(
        &h,
        json!({
            "name": "Guild", "rules": "r", "area": [], "categories": FIXTURE_CATEGORIES,
            "support_contact": "s@example.org", "dispute_path": "d",
            "retention_secs": 2_592_000,
            "publication_limits": { "window_secs": 86400, "max_per_window": 20 }
        }),
    )
    .await;
    enrol_signing(&h, "catalog").await;

    let (_id, gw, _gn) =
        set_and_get(&h, full_offering_params("hedge-trimming-176", "Hedge trimming")).await;
    let e = gw["result"]["envelope"].as_str().unwrap().to_string();

    let (pw, pn) = publish_signed_offering(&h, &e).await;
    assert_eq!(stripped(&pw), stripped(&pn));
    assert!(is_err(&pw, -32602), "{pw}");
    assert_eq!(pw["error"]["data"]["admission"], "not-admitted", "{pw}");
    assert_eq!(pw["error"]["data"]["verdicts"][0]["verdict"]["state"], "none", "{pw}");

    issue_credential(&h, &owner_did()).await;
    let (pw2, pn2) = publish_signed_offering(&h, &e).await;
    assert_eq!(stripped(&pw2), stripped(&pn2));
    assert!(pw2["result"]["intent_id"].is_string(), "{pw2}");
}

#[tokio::test]
async fn scenario_177_publish_out_of_scope_is_refused_parity() {
    let h = harness().await;
    // A SynOrg that only lists "outdoor" -- the offering also needs
    // "gardening", so it is out of scope even with a credential.
    set_membership_authority_with(&h, "Guild", &["outdoor"]).await;
    exchange_set_settings(
        &h,
        json!({
            "name": "Guild", "rules": "r", "area": [], "categories": ["outdoor"],
            "support_contact": "s@example.org", "dispute_path": "d",
            "retention_secs": 2_592_000,
            "publication_limits": { "window_secs": 86400, "max_per_window": 20 }
        }),
    )
    .await;
    enrol_signing(&h, "catalog").await;
    let now = fixture_credential_expires_at_secs();
    both_rpc(
        &h,
        "credential.issue",
        json!({ "member_did": owner_did(), "categories": ["outdoor"], "expires_at_secs": now }),
    )
    .await;

    let (_id, gw, _gn) =
        set_and_get(&h, full_offering_params("hedge-trimming-177", "Hedge trimming")).await;
    let e = gw["result"]["envelope"].as_str().unwrap().to_string();
    let (pw, pn) = publish_signed_offering(&h, &e).await;
    assert_eq!(stripped(&pw), stripped(&pn));
    assert!(is_err(&pw, -32602), "{pw}");
    assert_eq!(pw["error"]["data"]["verdicts"][0]["verdict"]["state"], "out-of-scope", "{pw}");
}

#[tokio::test]
async fn scenario_178_a_withdrawal_is_accepted_from_a_suspended_member_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    let (id, gw, _gn) =
        set_and_get(&h, full_offering_params("hedge-trimming-178", "Hedge trimming")).await;
    let e = gw["result"]["envelope"].as_str().unwrap().to_string();
    publish_signed_offering(&h, &e).await;

    let (sw, _) = both_rpc(
        &h,
        "member.suspend",
        json!({ "member_did": owner_did(), "rule": "r1", "reason": "t" }),
    )
    .await;
    assert!(sw["result"]["record_id"].is_string(), "{sw}");

    both_rpc(&h, "intent.withdraw", json!({ "intent_id": id })).await;
    let (gw2, gn2) = both_rpc(&h, "intent.get", json!({ "intent_id": id })).await;
    assert_eq!(stripped(&gw2), stripped(&gn2));
    let withdrawn = gw2["result"]["envelope"].as_str().unwrap().to_string();
    let (pw, pn) = publish_signed_offering(&h, &withdrawn).await;
    assert_eq!(stripped(&pw), stripped(&pn));
    assert_eq!(pw["result"]["withdrawn"], true, "a withdrawal must pass while suspended: {pw}");
}

#[tokio::test]
async fn scenario_179_revocation_removes_the_member_from_search_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    publish_offering_to_primary(&h, "hedge-trimming-179", "Hedge trimming").await;

    let (sw, sn) =
        wire_invoke(&h, services::EXCHANGE, &env("exchange.search", json!({ "query": json!({}) })))
            .await;
    assert_eq!(stripped(&sw), stripped(&sn));
    assert_eq!(sw["result"]["results"].as_array().unwrap().len(), 1, "{sw}");

    let (cw, _) = both_rpc(&h, "credential.list", json!({ "member_did": owner_did() })).await;
    let record_id = cw["result"]["records"][0]["record_id"].as_str().unwrap().to_string();

    let (rw, rn) = both_rpc(
        &h,
        "revocation.issue",
        json!({ "credential_record_id": record_id, "reason": "gone" }),
    )
    .await;
    assert_eq!(stripped(&rw), stripped(&rn));
    assert!(rw["result"]["record_id"].is_string(), "{rw}");
    drive_exchange(&h).await;

    let (sw2, sn2) =
        wire_invoke(&h, services::EXCHANGE, &env("exchange.search", json!({ "query": json!({}) })))
            .await;
    assert_eq!(stripped(&sw2), stripped(&sn2));
    assert_eq!(sw2["result"]["results"].as_array().unwrap().len(), 0, "{sw2}");

    // Idempotent: revoking again returns the same record.
    let (rw2, _) = both_rpc(
        &h,
        "revocation.issue",
        json!({ "credential_record_id": record_id, "reason": "again" }),
    )
    .await;
    assert_eq!(rw2["result"]["record_id"], rw["result"]["record_id"], "{rw2}");
}

#[tokio::test]
async fn scenario_180_suspend_hides_and_lift_restores_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    publish_offering_to_primary(&h, "hedge-trimming-180", "Hedge trimming").await;

    let (sw, _) = both_rpc(
        &h,
        "member.suspend",
        json!({ "member_did": owner_did(), "rule": "r1", "reason": "t" }),
    )
    .await;
    let decision_id = sw["result"]["record_id"].as_str().unwrap().to_string();
    drive_exchange(&h).await;

    let (w, n) =
        wire_invoke(&h, services::EXCHANGE, &env("exchange.search", json!({ "query": json!({}) })))
            .await;
    assert_eq!(stripped(&w), stripped(&n));
    assert_eq!(
        w["result"]["results"].as_array().unwrap().len(),
        0,
        "suspended member must vanish: {w}"
    );

    let (lw, ln) =
        both_rpc(&h, "member.lift", json!({ "decision_record_id": decision_id, "reason": "ok" }))
            .await;
    assert_eq!(stripped(&lw), stripped(&ln));
    assert!(lw["result"]["record_id"].is_string(), "{lw}");
    drive_exchange(&h).await;

    let (w2, n2) =
        wire_invoke(&h, services::EXCHANGE, &env("exchange.search", json!({ "query": json!({}) })))
            .await;
    assert_eq!(stripped(&w2), stripped(&n2));
    assert_eq!(
        w2["result"]["results"].as_array().unwrap().len(),
        1,
        "a lift must restore the offering: {w2}"
    );
}

#[tokio::test]
async fn scenario_181_an_offering_scoped_suspension_hides_only_that_offering_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    let e1 = publish_offering_to_primary(&h, "hedge-trimming-181a", "First").await;
    publish_offering_to_primary(&h, "hedge-trimming-181b", "Second").await;
    let intent_id_1 = Envelope::from_json(&e1).unwrap().subject;

    let (sw, sn) = both_rpc(
        &h,
        "member.suspend",
        json!({
            "member_did": owner_did(), "rule": "r1", "reason": "t",
            "scope": { "kind": "intent", "intent_id": intent_id_1 },
        }),
    )
    .await;
    assert_eq!(stripped(&sw), stripped(&sn));
    assert_eq!(sw["error"]["code"], -32602, "{sw}");
    assert_eq!(sw["error"]["data"]["code"], "scope-not-supported", "{sw}");

    drive_exchange(&h).await;
    let (w, n) =
        wire_invoke(&h, services::EXCHANGE, &env("exchange.search", json!({ "query": json!({}) })))
            .await;
    assert_eq!(stripped(&w), stripped(&n));
    let hits = w["result"]["results"].as_array().unwrap();
    assert_eq!(hits.len(), 2, "an authority cannot hide one intent: {w}");
}

#[tokio::test]
async fn scenario_186_a_held_copy_shows_the_withdrawal_on_next_check_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    publish_offering_to_primary(&h, "hedge-trimming-186", "Hedge trimming").await;

    both_rpc(&h, "exchange.add-source", json!({ "did": "did:key:hForeignWire" })).await;
    add_trust(&h, "did:key:hForeignWire").await;
    let (run_w, mw) = fan_out_one(&h, true, &["did:key:hForeignWire"]).await;
    let (run_n, mn) = fan_out_one(&h, false, &["did:key:hForeignWire"]).await;
    assert_eq!(stripped(&mw), stripped(&mn));
    assert_eq!(mw["result"]["hits"][0]["sources"][0]["membership"]["kind"], "verdict", "{mw}");
    assert_eq!(mw["result"]["hits"][0]["sources"][0]["membership"]["state"], "valid", "{mw}");
    let _ = (run_w, run_n);

    both_rpc(
        &h,
        "member.suspend",
        json!({ "member_did": owner_did(), "rule": "r1", "reason": "t" }),
    )
    .await;

    // The held copy does not change by itself.
    let (mem_w, mem_n) =
        both_rpc(&h, "exchange.memberships", json!({ "member_did": owner_did() })).await;
    assert_eq!(stripped(&mem_w), stripped(&mem_n));
    assert_eq!(mem_w["result"]["memberships"][0]["verdict"]["state"], "valid", "{mem_w}");

    let (chk_w, chk_n) = both_rpc(
        &h,
        "exchange.check-status",
        json!({ "issuer_did": owner_did(), "member_did": owner_did() }),
    )
    .await;
    assert_eq!(stripped(&chk_w), stripped(&chk_n));
    assert_eq!(chk_w["result"]["verdict"]["state"], "suspended", "{chk_w}");
    assert_eq!(chk_w["result"]["refreshed"], true, "{chk_w}");
}

#[tokio::test]
async fn check_status_answer_is_not_replaced_by_a_find_through_a_stale_source_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    both_rpc(&h, "exchange.add-source", json!({ "did": "did:key:hForeignWire" })).await;
    add_trust(&h, "did:key:hForeignWire").await;

    let (cw, _) = both_rpc(&h, "credential.list", json!({ "member_did": owner_did() })).await;
    let credential_id = cw["result"]["records"][0]["record_id"].as_str().unwrap().to_string();
    both_rpc(
        &h,
        "revocation.issue",
        json!({ "credential_record_id": credential_id, "reason": "left the guild" }),
    )
    .await;

    let (chk_w, chk_n) = both_rpc(
        &h,
        "exchange.check-status",
        json!({ "issuer_did": owner_did(), "member_did": owner_did() }),
    )
    .await;
    assert_eq!(stripped(&chk_w), stripped(&chk_n));
    assert_eq!(chk_w["result"]["verdict"]["state"], "revoked", "{chk_w}");

    both_rpc(&h, "exchange.add-source", json!({ "did": "did:key:hStaleAuthority" })).await;
    let (fw, fn_res) = both_rpc(&h, "exchange.find", json!({})).await;
    assert_eq!(stripped(&fw), stripped(&fn_res));
    let hits = fw["result"]["hits"].as_array().unwrap();
    assert_eq!(hits.len(), 1, "the stale source serves one hit: {fw}");
    let stale = hits
        .iter()
        .find(|hit| {
            hit["sources"]
                .as_array()
                .unwrap()
                .iter()
                .any(|s| s["source"] == "did:key:hStaleAuthority")
        })
        .expect("stale source hit");
    assert_eq!(stale["sources"][0]["membership"]["state"], "valid", "{stale}");

    let (mem_w, mem_n) =
        both_rpc(&h, "exchange.memberships", json!({ "member_did": owner_did() })).await;
    assert_eq!(stripped(&mem_w), stripped(&mem_n));
    assert_eq!(mem_w["result"]["memberships"].as_array().unwrap().len(), 1, "{mem_w}");
    assert_eq!(mem_w["result"]["memberships"][0]["verdict"]["state"], "revoked", "{mem_w}");
}

/// Compares the exports of the two builds. A manifest signature covers digests
/// of rows that hold the time of writing, so each one is verified against its
/// own bundle and then left out.
fn assert_same_export(wasm: &Value, native: &Value) {
    let (mut wasm, mut native) = (wasm.clone(), native.clone());
    verify_and_strip_manifest_signature(&mut wasm);
    verify_and_strip_manifest_signature(&mut native);
    assert_eq!(stripped(&wasm), stripped(&native));
}

#[tokio::test]
async fn scenario_188_trust_state_round_trips_through_a_signed_export_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    publish_offering_to_primary(&h, "hedge-trimming-188", "Hedge trimming").await;
    // Suspend the owner, who actually holds the published offering -- a
    // withdrawal about a member with no offering would leave search
    // unaffected either way, proving nothing about the round trip.
    let (sw, _) = both_rpc(
        &h,
        "member.suspend",
        json!({ "member_did": owner_did(), "rule": "r1", "reason": "t" }),
    )
    .await;
    assert!(sw["result"]["record_id"].is_string(), "{sw}");

    let (cw1, _) = both_rpc(&h, "credential.list", json!({})).await;
    let (rw1, _) = both_rpc(&h, "revocation.list", json!({})).await;
    let (dw1, _) = both_rpc(&h, "member.decisions", json!({})).await;
    add_trust(&h, "did:key:hForeignWire").await;
    let (tw1, _) = both_rpc(&h, "trust.list", json!({})).await;
    assert!(!tw1["result"]["authorities"].as_array().unwrap().is_empty(), "{tw1}");

    let (mxw, mxn) = both_rpc(&h, "membership.export", json!({})).await;
    assert_same_export(&mxw, &mxn);
    let (dxw, dxn) = both_rpc(&h, "exchange.export", json!({})).await;
    assert_same_export(&dxw, &dxn);

    // Import into a second, empty installation -- re-importing into the
    // same store it was exported from cannot tell an import that writes
    // nothing from one that does, because the data is already there.
    let h2 = harness().await;
    let (mw, mn) = both_rpc(&h2, "membership.import", json!({ "bundle": mxw["result"] })).await;
    assert_eq!(stripped(&mw), stripped(&mn));
    assert!(mw["result"].is_object(), "membership import: {mw}");
    let (iw, in_) = both_rpc(&h2, "exchange.import", json!({ "bundle": dxw["result"] })).await;
    assert_eq!(stripped(&iw), stripped(&in_));
    assert!(iw["result"]["reindexed"].as_u64().unwrap() >= 1, "{iw}");

    let (cw2, cn2) = both_rpc(&h2, "credential.list", json!({})).await;
    assert_eq!(stripped(&cw2), stripped(&cn2));
    assert_eq!(cw2["result"]["records"], cw1["result"]["records"], "{cw2}");
    let (rw2, rn2) = both_rpc(&h2, "revocation.list", json!({})).await;
    assert_eq!(stripped(&rw2), stripped(&rn2));
    assert_eq!(rw2["result"]["records"], rw1["result"]["records"], "{rw2}");
    let (dw2, dn2) = both_rpc(&h2, "member.decisions", json!({})).await;
    assert_eq!(stripped(&dw2), stripped(&dn2));
    assert_eq!(dw2["result"]["records"], dw1["result"]["records"], "{dw2}");
    let (tw2, tn2) = both_rpc(&h2, "trust.list", json!({})).await;
    assert_eq!(stripped(&tw2), stripped(&tn2));
    assert_eq!(
        tw2["result"]["authorities"], tw1["result"]["authorities"],
        "trusted authorities survive export and import: {tw2}"
    );

    // The fresh installation's own search hides the suspended member --
    // the imported membership status was rebuilt and read at the drive.
    let (sw2, sn2) = wire_invoke(
        &h2,
        services::EXCHANGE,
        &env("exchange.search", json!({ "query": json!({}) })),
    )
    .await;
    assert_eq!(stripped(&sw2), stripped(&sn2));
    assert_eq!(sw2["result"]["results"].as_array().unwrap().len(), 0, "{sw2}");
}

#[tokio::test]
async fn scenario_189_member_remove_is_refused_while_a_credential_is_valid_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;

    let (rw, rn) = both_rpc(&h, "member.remove", json!({ "did": peer_did() })).await;
    assert_eq!(stripped(&rw), stripped(&rn));
    assert!(is_err(&rw, -32602), "a member with a valid credential must not be removed: {rw}");

    let (cw, _) = both_rpc(&h, "credential.list", json!({ "member_did": peer_did() })).await;
    let record_id = cw["result"]["records"][0]["record_id"].as_str().unwrap().to_string();
    both_rpc(
        &h,
        "revocation.issue",
        json!({ "credential_record_id": record_id, "reason": "gone" }),
    )
    .await;

    let (rw2, rn2) = both_rpc(&h, "member.remove", json!({ "did": peer_did() })).await;
    assert_eq!(stripped(&rw2), stripped(&rn2));
    assert_eq!(rw2["result"]["removed"], true, "{rw2}");
}

#[tokio::test]
async fn scenario_190_lift_of_a_non_suspension_is_refused_and_lift_is_idempotent_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;

    let (cw, _) = both_rpc(&h, "credential.list", json!({ "member_did": owner_did() })).await;
    let credential_id = cw["result"]["records"][0]["record_id"].as_str().unwrap().to_string();
    let (w, _) =
        both_rpc(&h, "member.lift", json!({ "decision_record_id": credential_id, "reason": "x" }))
            .await;
    assert!(is_err(&w, -32602), "lifting a non-decision id must be refused: {w}");

    let (sw, _) = both_rpc(
        &h,
        "member.suspend",
        json!({ "member_did": owner_did(), "rule": "r1", "reason": "t" }),
    )
    .await;
    let decision_id = sw["result"]["record_id"].as_str().unwrap().to_string();
    let (lw, ln) =
        both_rpc(&h, "member.lift", json!({ "decision_record_id": decision_id, "reason": "ok" }))
            .await;
    assert_eq!(stripped(&lw), stripped(&ln));
    let (lw2, ln2) = both_rpc(
        &h,
        "member.lift",
        json!({ "decision_record_id": decision_id, "reason": "again" }),
    )
    .await;
    assert_eq!(stripped(&lw2), stripped(&ln2));
    assert_eq!(
        lw2["result"]["record_id"], lw["result"]["record_id"],
        "lift must be idempotent: {lw2}"
    );
}

#[tokio::test]
async fn scenario_191_search_reply_with_full_page_of_evidence_fits_the_proxy_limit_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    both_rpc(&h, "exchange.set-limits", json!({ "window_secs": 86400, "max_per_window": 200 }))
        .await;
    both_rpc(&h, "intent.set-limits", json!({ "window_secs": 86400, "max_per_window": 200 })).await;
    // Pad the owner up to the credential cap so each hit's own evidence is
    // the worst case, not the one-credential common case.
    for _ in 1..MAX_EVIDENCE_CREDENTIALS {
        issue_credential(&h, &owner_did()).await;
    }
    // Measured independently of the search reply itself, before any
    // per-hit duplication (see the deferred-backlog row on that) can
    // enter the number: one credential's own envelope, in isolation.
    let (cw, _) = both_rpc(&h, "credential.list", json!({ "member_did": owner_did() })).await;
    let one_credential_bytes = cw["result"]["records"][0]["envelope"].as_str().unwrap().len();

    let mut one_offering_bytes = 0;
    for i in 0..MAX_PAGE_SIZE {
        let e = publish_offering_to_primary(
            &h,
            &format!("hedge-trimming-191-{i}"),
            &format!("Offering {i}"),
        )
        .await;
        if i == 0 {
            one_offering_bytes = e.len();
        }
    }
    let (w, _) = wire_invoke(
        &h,
        services::EXCHANGE,
        &env("exchange.search", json!({ "query": json!({ "page": { "size": MAX_PAGE_SIZE } }) })),
    )
    .await;
    let hits = w["result"]["results"].as_array().unwrap();
    assert_eq!(hits.len(), MAX_PAGE_SIZE as usize, "{}", hits.len());
    let bytes = serde_json::to_vec(&w).unwrap().len();
    assert!(
        bytes < MAX_FRAME_SIZE as usize,
        "a full page with evidence must fit the proxy's reply frame limit: {bytes} bytes"
    );
    // A tighter budget than the frame limit alone, built only from
    // quantities the reply under test cannot inflate: one credential's
    // and one offering's own size (each measured before the search that
    // is being checked even runs), times the known per-hit credential cap
    // and per-page hit cap, plus a factor for the rest of one hit's own
    // JSON (sources, flags, age) and the reply's own wrapper. This is a
    // rough upper bound, not a tight one -- it is sized to still pass a
    // legitimate hit's own overhead, but a further, accidental full
    // duplicate of one hit's evidence (2x the true per-hit cost) is
    // enough to trip it.
    let one_hit_floor = one_credential_bytes * MAX_EVIDENCE_CREDENTIALS + one_offering_bytes;
    let budget = one_hit_floor * MAX_PAGE_SIZE as usize * 3 / 2;
    assert!(
        bytes < budget,
        "a full page is {bytes} bytes, over the {budget}-byte budget for {MAX_PAGE_SIZE} hits at \
         a floor of {one_hit_floor} bytes each ({MAX_EVIDENCE_CREDENTIALS} credentials at \
         {one_credential_bytes} bytes plus one offering at {one_offering_bytes} bytes)"
    );
}

#[tokio::test]
async fn scenario_192_a_suspended_members_index_rows_are_not_listed_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    publish_offering_to_primary(&h, "hedge-trimming-192", "Hedge trimming").await;

    for wasm in [true, false] {
        let rows = service_rows(&h, wasm, "exchange", "search_index").await;
        assert!(!rows.is_empty(), "wasm={wasm}");
        for row in &rows {
            assert!(row["listed_until_secs"].as_u64().unwrap() > 0, "{row}");
        }
    }

    let (sw, _) = both_rpc(
        &h,
        "member.suspend",
        json!({ "member_did": owner_did(), "rule": "r1", "reason": "t" }),
    )
    .await;
    let decision_id = sw["result"]["record_id"].as_str().unwrap().to_string();
    drive_exchange(&h).await;

    for wasm in [true, false] {
        let rows = service_rows(&h, wasm, "exchange", "search_index").await;
        for row in &rows {
            assert_eq!(row["listed_until_secs"], json!(0), "wasm={wasm} {row}");
        }
    }

    both_rpc(&h, "member.lift", json!({ "decision_record_id": decision_id, "reason": "ok" })).await;
    drive_exchange(&h).await;
    for wasm in [true, false] {
        let rows = service_rows(&h, wasm, "exchange", "search_index").await;
        for row in &rows {
            assert!(row["listed_until_secs"].as_u64().unwrap() > 0, "wasm={wasm} {row}");
        }
    }

    let (cw, _) = both_rpc(&h, "credential.list", json!({ "member_did": owner_did() })).await;
    let record_id = cw["result"]["records"][0]["record_id"].as_str().unwrap().to_string();
    both_rpc(
        &h,
        "revocation.issue",
        json!({ "credential_record_id": record_id, "reason": "gone" }),
    )
    .await;
    drive_exchange(&h).await;
    for wasm in [true, false] {
        let rows = service_rows(&h, wasm, "exchange", "search_index").await;
        for row in &rows {
            assert_eq!(row["listed_until_secs"], json!(0), "wasm={wasm} {row}");
        }
    }

    // A plain search afterwards is a smoke check only.
    let (w, n) =
        wire_invoke(&h, services::EXCHANGE, &env("exchange.search", json!({ "query": json!({}) })))
            .await;
    assert_eq!(stripped(&w), stripped(&n));
    assert_eq!(w["result"]["results"].as_array().unwrap().len(), 0, "{w}");
}

#[tokio::test]
async fn check_status_refuses_an_issuer_not_on_the_trust_list_parity() {
    let h = harness().await;
    let (w, n) = both_rpc(
        &h,
        "exchange.check-status",
        json!({ "issuer_did": "did:key:zUnknownAuthority", "member_did": owner_did() }),
    )
    .await;
    assert_eq!(stripped(&w), stripped(&n));
    assert_eq!(w["error"]["code"], -32602, "{w}");
}

#[tokio::test]
async fn check_status_shows_a_revocation_after_it_happens_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    publish_offering_to_primary(&h, "hedge-trimming-check-status", "Hedge trimming").await;
    both_rpc(&h, "exchange.add-source", json!({ "did": "did:key:hForeignWire" })).await;
    add_trust(&h, "did:key:hForeignWire").await;
    let (cw, _) = both_rpc(&h, "credential.list", json!({ "member_did": owner_did() })).await;
    let record_id = cw["result"]["records"][0]["record_id"].as_str().unwrap().to_string();
    both_rpc(
        &h,
        "revocation.issue",
        json!({ "credential_record_id": record_id, "reason": "left the guild" }),
    )
    .await;
    let (w, n) = both_rpc(
        &h,
        "exchange.check-status",
        json!({ "issuer_did": owner_did(), "member_did": owner_did() }),
    )
    .await;
    assert_eq!(stripped(&w), stripped(&n));
    assert_eq!(w["result"]["verdict"]["state"], "revoked", "{w}");
    assert_eq!(w["result"]["refreshed"], true, "{w}");
}
