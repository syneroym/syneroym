use std::time::{Duration, Instant};

use serde_json::{Value, json};
use syneroym_data_db::host_store::{Mutation, QueryOptions, RecordWriteValue};
use syneroym_identity::{Identity, substrate::derive_did_key};
use syneroym_roym_core::{
    clock,
    intent::{self, IntentKind},
    membership::{self, MembershipCredentialPayload, MembershipEvidence, MembershipScope},
    method::exchange::DEFAULT_STATUS_CACHE_SECS,
    record, services,
};
use syneroym_rpc::{JsonRpcRequest, NativeInvocation};
use syneroym_signed_record::{Envelope, RecordDraft};

use super::{fixtures::*, helpers::*, trust_fixtures::*};

fn own_policy_json(info: &serde_json::Value, mode: &str) -> serde_json::Value {
    json!({
        "mode": mode,
        "authorities": [{
            "address": info["address"],
            "issuer_did": info["issuer_did"],
            "label": info["name"],
        }],
    })
}

async fn setup_open_exchange_only(h: &Harness) {
    set_membership_authority(h).await;
    let (info, _) = both_rpc(h, "membership.info", json!({})).await;
    let policy = own_policy_json(&info["result"], "open");
    let (w, n) = both_rpc(
        h,
        "exchange.set-settings",
        json!({
            "name": "Guild", "rules": "r", "area": [], "categories": FIXTURE_CATEGORIES,
            "support_contact": "s@example.org", "dispute_path": "d",
            "retention_secs": 2_592_000,
            "publication_limits": { "window_secs": 86400, "max_per_window": 20 },
            "policy": policy,
            "status_cache_secs": DEFAULT_STATUS_CACHE_SECS,
        }),
    )
    .await;
    assert!(w["result"].is_object(), "open settings wasm: {w}");
    assert!(n["result"].is_object(), "open settings native: {n}");
}

#[tokio::test]
async fn mode_members_admits_a_valid_member_and_refuses_a_non_member_parity() {
    let h = harness().await;
    set_membership_authority(&h).await;
    let (info, _) = both_rpc(&h, "membership.info", json!({})).await;
    let policy = own_policy_json(&info["result"], "members");
    both_rpc(
        &h,
        "exchange.set-settings",
        json!({
            "name": "Guild", "rules": "r", "area": [], "categories": FIXTURE_CATEGORIES,
            "support_contact": "s@example.org", "dispute_path": "d",
            "retention_secs": 2_592_000,
            "publication_limits": { "window_secs": 86400, "max_per_window": 20 },
            "policy": policy,
            "status_cache_secs": DEFAULT_STATUS_CACHE_SECS,
        }),
    )
    .await;
    enrol_signing(&h, "catalog").await;

    let (_id, gw, _gn) =
        set_and_get(&h, full_offering_params("hedge-members", "Hedge trimming")).await;
    let envelope = gw["result"]["envelope"].as_str().unwrap().to_string();

    // No credential yet: refused with verdicts.
    let (pw, pn) = publish_signed_offering(&h, &envelope).await;
    assert_eq!(stripped(&pw), stripped(&pn));
    assert_eq!(pw["error"]["code"], -32602, "{pw}");
    assert_eq!(pw["error"]["data"]["admission"], "not-admitted", "{pw}");
    assert!(pw["error"]["data"]["verdicts"].as_array().is_some_and(|v| !v.is_empty()), "{pw}");

    // Credential, then publish with no drive in between: the publish-time
    // read admits it.
    issue_credential(&h, &owner_did()).await;
    let (pw2, pn2) = publish_signed_offering(&h, &envelope).await;
    assert_eq!(stripped(&pw2), stripped(&pn2));
    assert!(pw2["result"]["intent_id"].is_string(), "{pw2}");
}

#[tokio::test]
async fn policy_switch_open_to_members_hides_at_once_and_back_after_one_drive_parity() {
    let h = harness().await;
    setup_open_exchange_only(&h).await;
    enrol_signing(&h, "catalog").await;
    publish_offering_to_primary(&h, "hedge-open-policy", "Hedge trimming").await;

    let (info, _) = both_rpc(&h, "membership.info", json!({})).await;
    let members_policy = own_policy_json(&info["result"], "members");
    let (sw, sn) = both_rpc(
        &h,
        "exchange.set-settings",
        json!({
            "name": "Guild", "rules": "r", "area": [], "categories": FIXTURE_CATEGORIES,
            "support_contact": "s@example.org", "dispute_path": "d",
            "retention_secs": 2_592_000,
            "publication_limits": { "window_secs": 86400, "max_per_window": 20 },
            "policy": members_policy,
            "status_cache_secs": DEFAULT_STATUS_CACHE_SECS,
        }),
    )
    .await;
    assert!(sw["result"].is_object(), "switch to members: {sw}");
    assert!(sn["result"].is_object(), "switch to members native: {sn}");

    // The owner never got a credential, so the current policy hides the
    // offering at once.
    let (w, n) =
        wire_invoke(&h, services::EXCHANGE, &env("exchange.search", json!({ "query": json!({}) })))
            .await;
    assert_eq!(stripped(&w), stripped(&n));
    assert_eq!(w["result"]["results"].as_array().unwrap().len(), 0, "{w}");

    let open_policy = own_policy_json(&info["result"], "open");
    both_rpc(
        &h,
        "exchange.set-settings",
        json!({
            "name": "Guild", "rules": "r", "area": [], "categories": FIXTURE_CATEGORIES,
            "support_contact": "s@example.org", "dispute_path": "d",
            "retention_secs": 2_592_000,
            "publication_limits": { "window_secs": 86400, "max_per_window": 20 },
            "policy": open_policy,
            "status_cache_secs": DEFAULT_STATUS_CACHE_SECS,
        }),
    )
    .await;
    drive_exchange(&h).await;
    let (w2, n2) =
        wire_invoke(&h, services::EXCHANGE, &env("exchange.search", json!({ "query": json!({}) })))
            .await;
    assert_eq!(stripped(&w2), stripped(&n2));
    assert_eq!(w2["result"]["results"].as_array().unwrap().len(), 1, "{w2}");
}

#[tokio::test]
async fn revocation_and_regrant_show_after_drive_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    publish_offering_to_primary(&h, "hedge-revoke-drive", "Hedge trimming").await;

    let (cw, _) = both_rpc(&h, "credential.list", json!({ "member_did": owner_did() })).await;
    let credential_id = cw["result"]["records"][0]["record_id"].as_str().unwrap().to_string();
    both_rpc(
        &h,
        "revocation.issue",
        json!({ "credential_record_id": credential_id, "reason": "gone" }),
    )
    .await;
    drive_exchange(&h).await;
    let (w, n) =
        wire_invoke(&h, services::EXCHANGE, &env("exchange.search", json!({ "query": json!({}) })))
            .await;
    assert_eq!(stripped(&w), stripped(&n));
    assert_eq!(w["result"]["results"].as_array().unwrap().len(), 0, "{w}");

    issue_credential(&h, &owner_did()).await;
    drive_exchange(&h).await;
    let (w2, n2) =
        wire_invoke(&h, services::EXCHANGE, &env("exchange.search", json!({ "query": json!({}) })))
            .await;
    assert_eq!(stripped(&w2), stripped(&n2));
    assert_eq!(w2["result"]["results"].as_array().unwrap().len(), 1, "{w2}");
}

#[tokio::test]
async fn set_settings_refuses_an_authority_that_is_not_the_own_one_parity() {
    let h = harness().await;
    set_membership_authority(&h).await;
    let policy = json!({
        "mode": "members",
        "authorities": [{
            "address": "did:key:zOtherAuthority",
            "issuer_did": "did:key:zOtherIssuer",
            "label": "Other",
        }],
    });
    let (w, n) = both_rpc(
        &h,
        "exchange.set-settings",
        json!({
            "name": "Guild", "rules": "r", "area": [], "categories": FIXTURE_CATEGORIES,
            "support_contact": "s@example.org", "dispute_path": "d",
            "retention_secs": 2_592_000,
            "publication_limits": { "window_secs": 86400, "max_per_window": 20 },
            "policy": policy,
            "status_cache_secs": DEFAULT_STATUS_CACHE_SECS,
        }),
    )
    .await;
    assert_eq!(stripped(&w), stripped(&n));
    assert_eq!(w["error"]["code"], -32602, "{w}");
    assert_eq!(w["error"]["data"]["code"], "authority-not-supported", "{w}");
}

#[tokio::test]
async fn authority_settings_only_info_answers_and_publish_answers_no_exchange_parity() {
    let h = harness().await;
    set_membership_authority(&h).await;
    let (iw, inat) = both_rpc(&h, "membership.info", json!({})).await;
    assert_eq!(stripped(&iw), stripped(&inat));
    assert_eq!(iw["result"]["name"], "Guild", "{iw}");

    enrol_signing(&h, "catalog").await;
    let (_id, gw, _gn) =
        set_and_get(&h, full_offering_params("hedge-no-exchange", "Hedge trimming")).await;
    let envelope = gw["result"]["envelope"].as_str().unwrap().to_string();
    let (pw, pn) = publish_signed_offering(&h, &envelope).await;
    assert_eq!(stripped(&pw), stripped(&pn));
    assert_eq!(pw["error"]["code"], -32602, "{pw}");
    assert_eq!(pw["error"]["data"]["code"], "no-exchange", "{pw}");
    let _ = MembershipEvidence::default();
}

#[tokio::test]
async fn hide_removes_republish_is_refused_withdraw_is_taken_and_unhide_restores_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    let (id, gw, _) = set_and_get(&h, full_offering_params("hedge-hidden", "Hedge trimming")).await;
    let envelope = gw["result"]["envelope"].as_str().unwrap().to_string();
    publish_signed_offering(&h, &envelope).await;

    let (hw, hn) = both_rpc(
        &h,
        "exchange.hide",
        json!({ "intent_id": id, "rule": "r1", "reason": "rule broken" }),
    )
    .await;
    assert_eq!(stripped(&hw), stripped(&hn));
    let decision_id = hw["result"]["record_id"].as_str().unwrap().to_string();

    let (w, n) =
        wire_invoke(&h, services::EXCHANGE, &env("exchange.search", json!({ "query": json!({}) })))
            .await;
    assert_eq!(stripped(&w), stripped(&n));
    assert_eq!(w["result"]["results"].as_array().unwrap().len(), 0, "{w}");

    let (rw, rn) = publish_signed_offering(&h, &envelope).await;
    assert_eq!(stripped(&rw), stripped(&rn));
    assert_eq!(rw["error"]["code"], -32602, "{rw}");
    assert_eq!(rw["error"]["data"]["code"], "hidden-by-exchange", "{rw}");
    assert!(rw["error"]["data"]["decision"].is_object(), "{rw}");

    let (uw, un) =
        both_rpc(&h, "exchange.unhide", json!({ "decision_record_id": decision_id })).await;
    assert_eq!(stripped(&uw), stripped(&un));
    let (w2, n2) =
        wire_invoke(&h, services::EXCHANGE, &env("exchange.search", json!({ "query": json!({}) })))
            .await;
    assert_eq!(stripped(&w2), stripped(&n2));
    assert_eq!(w2["result"]["results"].as_array().unwrap().len(), 1, "{w2}");

    // Hide again and withdraw: a withdrawn version is always taken.
    let (hw2, _) = both_rpc(
        &h,
        "exchange.hide",
        json!({ "intent_id": id, "rule": "r1", "reason": "rule broken" }),
    )
    .await;
    assert!(hw2["result"]["record_id"].is_string(), "{hw2}");
    both_rpc(&h, "intent.withdraw", json!({ "intent_id": id })).await;
    let (gw2, gn2) = both_rpc(&h, "intent.get", json!({ "intent_id": id })).await;
    assert_eq!(stripped(&gw2), stripped(&gn2));
    let withdrawn = gw2["result"]["envelope"].as_str().unwrap().to_string();
    let (pw, pn) = publish_signed_offering(&h, &withdrawn).await;
    assert_eq!(stripped(&pw), stripped(&pn));
    assert_eq!(pw["result"]["withdrawn"], true, "{pw}");
}

#[tokio::test]
async fn set_settings_without_policy_is_refused_parity() {
    let h = harness().await;
    let (w, n) = both_rpc(
        &h,
        "exchange.set-settings",
        json!({
            "name": "Guild", "rules": "r", "area": [], "categories": FIXTURE_CATEGORIES,
            "support_contact": "s@example.org", "dispute_path": "d",
            "retention_secs": 2_592_000,
            "publication_limits": { "window_secs": 86400, "max_per_window": 20 },
        }),
    )
    .await;
    assert_eq!(stripped(&w), stripped(&n));
    assert_eq!(w["error"]["code"], -32602, "{w}");
    assert_eq!(w["error"]["data"]["field"], "policy", "{w}");
}

#[tokio::test]
async fn mode_open_admits_a_verified_non_member_and_shows_no_pair_parity() {
    let h = harness().await;
    setup_open_exchange_only(&h).await;
    enrol_signing(&h, "catalog").await;
    publish_offering_to_primary(&h, "hedge-open-nonmember", "Hedge trimming").await;
    let (w, n) =
        wire_invoke(&h, services::EXCHANGE, &env("exchange.search", json!({ "query": json!({}) })))
            .await;
    assert_eq!(stripped(&w), stripped(&n));
    assert_eq!(w["result"]["results"].as_array().unwrap().len(), 1, "{w}");
    assert!(
        w["result"].get("memberships").is_none(),
        "a non-member's result carries no membership pair: {w}"
    );
}

async fn drive_wasm_timed(h: &Harness) -> (serde_json::Value, Duration) {
    let env_str = env("exchange.drive", json!({})).to_string();
    let req = JsonRpcRequest {
        jsonrpc: "2.0".to_string(),
        method: "invoke".to_string(),
        params: json!([env_str]),
        id: None,
        idempotency_key: None,
    };
    let started = Instant::now();
    let raw = h
        .wasm
        .engine
        .execute_wasm_json(
            &did_for_service("exchange"),
            services::EXCHANGE.interface,
            &req,
            Some(caller()),
        )
        .await
        .expect("wasm directory.drive");
    (unwrap_payload(raw), started.elapsed())
}

async fn drive_native_local(h: &Harness) -> serde_json::Value {
    let env_str = env("exchange.drive", json!({})).to_string();
    let svc = h.native.services.get("exchange").expect("native directory");
    let raw = svc
        .dispatch(NativeInvocation {
            interface: services::EXCHANGE.interface.to_string(),
            method: "invoke".to_string(),
            params: json!([env_str]),
            caller: caller(),
        })
        .await
        .expect("native directory.drive");
    unwrap_payload(raw.payload)
}

fn drive_credential(
    key: &Identity,
    issuer_did: &str,
    member_did: &str,
    issued_at_secs: u64,
    expires_at_secs: u64,
) -> String {
    let payload = MembershipCredentialPayload {
        synorg_name: "Guild".to_string(),
        member_did: member_did.to_string(),
        scope: MembershipScope { categories: vec!["gardening".to_string()], area: Vec::new() },
    };
    let draft = RecordDraft {
        version: membership::MEMBERSHIP_CREDENTIAL_VERSION,
        record_type: record::RECORD_MEMBERSHIP_CREDENTIAL.to_string(),
        subject: member_did.to_string(),
        payload: serde_json::to_value(&payload).unwrap(),
        expires_at_secs: Some(expires_at_secs),
        supersedes: None,
    };
    let (mut env, bytes) =
        Envelope::unsigned(draft, issuer_did.to_string(), None, issued_at_secs).unwrap();
    env.attach_signature(z32::encode(&key.sign(&bytes).to_bytes())).unwrap();
    env.to_json().unwrap()
}

fn drive_index_row(member_did: &str, intent_id: &str, record_id: &str, now: u64) -> Value {
    let issued = now.saturating_sub(100);
    json!({
        "intent_id": intent_id,
        "record_id": record_id,
        "area_index": 0,
        "issuer": member_did,
        "status": "active",
        "issued_at_secs": issued,
        "received_at_secs": issued,
        "text": "drive seed",
        "listed_from_secs": 0,
        "listed_until_secs": 0,
        "browse": {
            "intent_id": intent_id,
            "issued_at_secs": issued,
            "kind": "offer",
            "status": "active",
            "categories": ["gardening"],
            "price": null,
            "attributes": [],
            "variants": [],
            "thumb_hash": null,
        }
    })
}

type SeedRows = Vec<(String, Vec<u8>)>;

fn drive_seed_rows(
    h: &Harness,
    issuer_did: &str,
    count: usize,
    updated_at_secs: u64,
    now: u64,
    expires_at_secs: u64,
) -> (SeedRows, SeedRows) {
    let mut status_rows = Vec::with_capacity(count);
    let mut index_rows = Vec::with_capacity(count);
    for i in 0..count {
        let member_did = format!("did:key:zMember{i:04}");
        let envelope = drive_credential(
            &h.owner,
            issuer_did,
            &member_did,
            updated_at_secs.saturating_sub(100),
            expires_at_secs,
        );
        let row = json!({
            "member_did": member_did,
            "evidence": { "credentials": [envelope], "revocations": [], "decisions": [] },
            "updated_at_secs": updated_at_secs,
        });
        status_rows.push((member_did.clone(), serde_json::to_vec(&row).unwrap()));
        let intent_id = format!("int_drive_{i:04}");
        let record_id = format!("rec_drive_{i:04}");
        let index = drive_index_row(&member_did, &intent_id, &record_id, now);
        index_rows.push((format!("{intent_id}#0"), serde_json::to_vec(&index).unwrap()));
    }
    (status_rows, index_rows)
}

async fn seed_drive_rows(
    h: &Harness,
    wasm: bool,
    status_rows: &[(String, Vec<u8>)],
    index_rows: &[(String, Vec<u8>)],
) {
    let (storage, ks) =
        if wasm { (&h.wasm_storage, &h.wasm_ks) } else { (&h.native_storage, &h.native_ks) };
    let status_db = storage.open_service_db(&did_for_service("membership"), ks).await.unwrap();
    status_db.delete_many("status", None, None).await.unwrap();
    let mutations: Vec<Mutation> = status_rows
        .iter()
        .map(|(id, payload)| {
            Mutation::Put(RecordWriteValue { id: id.clone(), payload: payload.clone() })
        })
        .collect();
    for chunk in mutations.chunks(200) {
        status_db.batch_mutate("status", chunk, "seed", None).await.unwrap();
    }
    let dir_db = storage.open_service_db(&did_for_service("exchange"), ks).await.unwrap();
    dir_db.delete_many("search_index", None, None).await.unwrap();
    let mutations: Vec<Mutation> = index_rows
        .iter()
        .map(|(id, payload)| {
            Mutation::Put(RecordWriteValue { id: id.clone(), payload: payload.clone() })
        })
        .collect();
    for chunk in mutations.chunks(200) {
        dir_db.batch_mutate("search_index", chunk, "seed", None).await.unwrap();
    }
}

async fn service_row_count(h: &Harness, wasm: bool, service: &str, collection: &str) -> usize {
    service_row_count_where(h, wasm, service, collection, None).await
}

async fn service_row_count_where(
    h: &Harness,
    wasm: bool,
    service: &str,
    collection: &str,
    filter: Option<String>,
) -> usize {
    let (storage, ks) =
        if wasm { (&h.wasm_storage, &h.wasm_ks) } else { (&h.native_storage, &h.native_ks) };
    let db = storage.open_service_db(&did_for_service(service), ks).await.unwrap();
    let mut total = 0usize;
    let mut cursor = None;
    loop {
        let page = db
            .query(
                collection,
                &QueryOptions { filter: filter.clone(), limit: Some(1000), cursor: cursor.clone() },
                None,
            )
            .await
            .unwrap();
        total += page.value.records.len();
        let next = page.value.next_cursor;
        if next.is_none() || next == cursor {
            break;
        }
        cursor = next;
    }
    total
}

fn drive_cursor(state: &serde_json::Value) -> serde_json::Value {
    json!({
        "since_secs": state["since_secs"],
        "after_member": state["after_member"],
        "full_after_member": state["full_after_member"],
        "full_read_started_secs": state["full_read_started_secs"],
        "last_full_secs": state["last_full_secs"],
    })
}

fn full_read_done(state: &serde_json::Value) -> bool {
    state["full_read_started_secs"].is_null() && !state["last_full_secs"].is_null()
}

#[tokio::test]
async fn a_drive_over_three_thousand_members_stays_within_the_time_bound_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    let (info, _) = both_rpc(&h, "membership.info", json!({})).await;
    let issuer_did = info["result"]["issuer_did"].as_str().unwrap().to_string();
    let browse = both_rpc(&h, "exchange.search", json!({ "query": json!({}) })).await;
    assert!(browse.0["result"].is_object(), "browse wasm: {}", browse.0);
    let now = clock::now_secs();
    let expires_at_secs = fixture_credential_expires_at_secs();
    let (status_rows, index_rows) =
        drive_seed_rows(&h, &issuer_did, 3_000, now - 10_000, now, expires_at_secs);
    for wasm in [true, false] {
        seed_drive_rows(&h, wasm, &status_rows, &index_rows).await;
    }
    let mut wasm_done = false;
    let mut native_done = false;
    let mut previous_wasm = serde_json::Value::Null;
    let mut previous_native = serde_json::Value::Null;
    for call in 0..80 {
        let before_wasm_state = service_rows(&h, true, "exchange", "authority_state").await;
        let before_native_state = service_rows(&h, false, "exchange", "authority_state").await;
        let before_wasm_cursor =
            before_wasm_state.first().map(drive_cursor).unwrap_or(serde_json::Value::Null);
        let before_native_cursor =
            before_native_state.first().map(drive_cursor).unwrap_or(serde_json::Value::Null);
        let (w, elapsed) = drive_wasm_timed(&h).await;
        let n = drive_native_local(&h).await;
        assert!(w["result"].is_object(), "wasm drive #{call}: {w}");
        assert!(n["result"].is_object(), "native drive #{call}: {n}");
        assert!(elapsed < Duration::from_secs(5), "wasm drive #{call} took {elapsed:?}");
        let after_wasm_state = service_rows(&h, true, "exchange", "authority_state").await;
        let after_native_state = service_rows(&h, false, "exchange", "authority_state").await;
        let after_wasm = after_wasm_state.first().cloned().unwrap_or(serde_json::Value::Null);
        let after_native = after_native_state.first().cloned().unwrap_or(serde_json::Value::Null);
        if !wasm_done {
            if !before_wasm_cursor.is_null() {
                assert_ne!(
                    drive_cursor(&after_wasm),
                    before_wasm_cursor,
                    "wasm cursor must move on call #{call}: before {before_wasm_cursor} after \
                     {after_wasm}"
                );
            }
            wasm_done = full_read_done(&after_wasm);
            previous_wasm = after_wasm;
        }
        if !native_done {
            if !before_native_cursor.is_null() {
                assert_ne!(
                    drive_cursor(&after_native),
                    before_native_cursor,
                    "native cursor must move on call #{call}: before {before_native_cursor} after \
                     {after_native}"
                );
            }
            native_done = full_read_done(&after_native);
            previous_native = after_native;
        }
        if wasm_done && native_done {
            break;
        }
    }
    assert!(wasm_done, "wasm full read must finish: {previous_wasm}");
    assert!(native_done, "native full read must finish: {previous_native}");
    for wasm in [true, false] {
        assert_eq!(
            service_row_count(&h, wasm, "exchange", "status_cache").await,
            3_000,
            "wasm={wasm} every member must be cached"
        );
        let listed = service_row_count_where(
            &h,
            wasm,
            "exchange",
            "search_index",
            Some(json!({ "listed_until_secs": { "$gt": now } }).to_string()),
        )
        .await;
        assert_eq!(
            listed, 3_000,
            "wasm={wasm} every member's offering index window must be rewritten"
        );
    }
}

fn fresh_offering_envelope(template: &serde_json::Value, index: usize) -> String {
    let key = Identity::generate().unwrap();
    let issuer = derive_did_key(&key.public_key());
    let slug = format!("fresh-refused-{index}");
    let intent_id = intent::derive_intent_id(&issuer, IntentKind::Offer, &slug).unwrap();
    let mut payload = template.clone();
    payload["intent_id"] = json!(intent_id);
    payload["slug"] = json!(slug);
    payload["title"] = json!(format!("Fresh refused {index}"));
    let draft = RecordDraft {
        version: intent::INTENT_VERSION,
        record_type: record::RECORD_INTENT.to_string(),
        subject: intent_id,
        payload,
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(draft, issuer, None, wall_now()).unwrap();
    let sig = z32::encode(&key.sign(&bytes).to_bytes());
    env.attach_signature(sig).unwrap();
    env.to_json().unwrap()
}

#[tokio::test]
async fn one_hundred_refused_publishes_write_no_cache_row_and_count_against_the_limit_parity() {
    let h = harness().await;
    ensure_synorg(&h).await;
    enrol_signing(&h, "catalog").await;
    let (sw, _) =
        both_rpc(&h, "exchange.set-limits", json!({ "window_secs": 86400, "max_per_window": 100 }))
            .await;
    assert!(sw["result"].is_object(), "set limits: {sw}");
    let (set, _) =
        both_rpc(&h, "intent.set", full_offering_params("fresh-template", "Template")).await;
    let template_id = set["result"]["intent_id"].as_str().unwrap().to_string();
    let (got, _) = both_rpc(&h, "intent.get", json!({ "intent_id": template_id })).await;
    let template_env: Envelope =
        serde_json::from_str(got["result"]["envelope"].as_str().unwrap()).unwrap();
    let template = template_env.payload.clone();

    for i in 0..100 {
        let envelope = fresh_offering_envelope(&template, i);
        let (w, n) = wire_invoke_with(
            &h,
            services::EXCHANGE,
            &env("exchange.publish", json!({ "envelope": envelope })),
            caller(),
        )
        .await;
        assert_eq!(stripped(&w), stripped(&n), "publish #{i}");
        assert_eq!(w["error"]["code"], -32602, "publish #{i}: {w}");
        assert_eq!(w["error"]["data"]["admission"], "not-admitted", "publish #{i}: {w}");
    }
    let over = fresh_offering_envelope(&template, 100);
    let (ow, on) = wire_invoke_with(
        &h,
        services::EXCHANGE,
        &env("exchange.publish", json!({ "envelope": over })),
        caller(),
    )
    .await;
    assert_eq!(stripped(&ow), stripped(&on));
    assert_eq!(ow["error"]["code"], -32602, "101st publish: {ow}");
    assert_eq!(ow["error"]["data"]["admission"], "rate-limited", "101st publish: {ow}");
    for wasm in [true, false] {
        assert_eq!(
            service_row_count(&h, wasm, "exchange", "status_cache").await,
            0,
            "wasm={wasm} refused publishes must not cache a status row"
        );
        assert_eq!(
            service_row_count(&h, wasm, "exchange", "publication_log").await,
            100,
            "wasm={wasm} every refused publish spends one publication limit unit"
        );
    }
}

#[tokio::test]
async fn an_open_publish_makes_no_membership_status_call_parity() {
    let h = harness().await;
    setup_open_exchange_only(&h).await;
    issue_credential(&h, &owner_did()).await;
    enrol_signing(&h, "catalog").await;
    let (_id, gw, _gn) =
        set_and_get(&h, full_offering_params("hedge-open-no-read", "Hedge trimming")).await;
    let envelope = gw["result"]["envelope"].as_str().unwrap().to_string();
    let (pw, pn) = publish_signed_offering(&h, &envelope).await;
    assert_eq!(stripped(&pw), stripped(&pn));
    assert!(pw["result"]["intent_id"].is_string(), "{pw}");
    for wasm in [true, false] {
        assert!(
            service_rows(&h, wasm, "exchange", "status_cache").await.is_empty(),
            "wasm={wasm}: open publish must not read membership.status or cache evidence"
        );
        assert!(
            service_rows(&h, wasm, "exchange", "authority_state").await.is_empty(),
            "wasm={wasm}: open publish must not create authority state"
        );
    }
}

#[tokio::test]
async fn exchange_settings_only_info_answers_null_and_credential_issue_answers_no_authority_parity()
{
    let h = harness().await;
    let (sw, sn) = both_rpc(
        &h,
        "exchange.set-settings",
        json!({
            "name": "Guild", "rules": "r", "area": [], "categories": FIXTURE_CATEGORIES,
            "support_contact": "s@example.org", "dispute_path": "d",
            "retention_secs": 2_592_000,
            "publication_limits": { "window_secs": 86400, "max_per_window": 20 },
            "policy": { "mode": "open", "authorities": [] },
            "status_cache_secs": DEFAULT_STATUS_CACHE_SECS,
        }),
    )
    .await;
    assert_eq!(stripped(&sw), stripped(&sn));
    assert!(sw["result"].is_object(), "exchange-only settings: {sw}");

    let (iw, in_) = both_rpc(&h, "membership.info", json!({})).await;
    assert_eq!(stripped(&iw), stripped(&in_));
    assert_eq!(iw["result"], Value::Null, "membership.info on an exchange-only node: {iw}");

    let (cw, cn) = both_rpc(
        &h,
        "credential.issue",
        json!({
            "member_did": owner_did(),
            "categories": FIXTURE_CATEGORIES,
            "expires_at_secs": clock::now_secs() + 86_400,
        }),
    )
    .await;
    assert_eq!(stripped(&cw), stripped(&cn));
    assert_eq!(cw["error"]["code"], -32602, "{cw}");
    assert_eq!(cw["error"]["data"]["code"], "no-authority", "{cw}");
}
