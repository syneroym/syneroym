use serde_json::{Value, json};
use syneroym_roym_core::disclosure::encode_base64url;

use super::{
    fixtures::{
        add_trust, both_rpc, ensure_dir2_synorg, ensure_synorg, exchange_set_settings,
        full_offering_params, jpeg, members_policy, peer_did, set_membership_authority,
        set_membership_authority_with, wall_now, want_params,
    },
    helpers::{Driver, Harness, HttpDriver, harness, owner_did, stripped},
    shapes::{assert_shape, enrol_native_signing, rpc, rpc_err, shape},
    trust_fixtures::{
        FIXTURE_CATEGORIES, dir2_owner_did, fixture_credential_expires_at_secs, stranger_did,
    },
};

#[tokio::test]
async fn server_shapes() {
    let h = harness().await;

    let ping = rpc(&h, "exchange.ping", json!({})).await;
    assert_shape("exchange_ping", &ping);

    let set_missing = rpc(&h, "exchange.settings", json!({})).await;
    assert_shape("exchange_settings_missing", &set_missing);

    let info_none = rpc(&h, "exchange.info", json!({})).await;
    assert_shape("exchange_info_no_synorg", &info_none);

    set_membership_authority(&h).await;
    let policy = members_policy(&h).await;
    let set_settings = rpc(
        &h,
        "exchange.set-settings",
        json!({
            "name": "Guild",
            "rules": "r",
            "area": [],
            "categories": FIXTURE_CATEGORIES,
            "support_contact": "s@example.org",
            "dispute_path": "d",
            "retention_secs": 2_592_000,
            "publication_limits": { "window_secs": 86400, "max_per_window": 20 },
            "policy": policy,
            "status_cache_secs": 900
        }),
    )
    .await;
    assert_shape("exchange_set_settings", &set_settings);

    let set_found = rpc(&h, "exchange.settings", json!({})).await;
    assert_shape("exchange_settings_found", &set_found);

    let (unconf, inst, conf) = enrol_native_signing(&h, "exchange").await;
    assert_shape("exchange_signing_status_unconfigured", &unconf);
    assert_shape("exchange_install_signing_certificate", &inst);
    assert_shape("exchange_signing_status", &conf);

    let info_found = rpc(&h, "exchange.info", json!({})).await;
    assert_shape("exchange_info_with_synorg", &info_found);

    let states = rpc(&h, "exchange.authority-states", json!({})).await;
    assert_shape("exchange_authority_states", &states);

    let mem_empty = rpc(&h, "member.list", json!({})).await;
    assert_shape("member_list_empty", &mem_empty);

    let rem_missing = rpc(&h, "member.remove", json!({ "did": stranger_did() })).await;
    assert_shape("member_remove_missing", &rem_missing);

    let mem_add = rpc(&h, "member.add", json!({ "did": stranger_did(), "note": "welcome" })).await;
    assert_shape("member_add", &mem_add);

    let mem_rows = rpc(&h, "member.list", json!({})).await;
    assert_shape("member_list_with_rows", &mem_rows);

    let rem_found = rpc(&h, "member.remove", json!({ "did": stranger_did() })).await;
    assert_shape("member_remove_found", &rem_found);

    let lim = rpc(&h, "exchange.limits", json!({})).await;
    assert_shape("exchange_limits", &lim);

    let set_lim =
        rpc(&h, "exchange.set-limits", json!({ "window_secs": 3600, "max_per_window": 10 })).await;
    assert_shape("exchange_set_limits", &set_lim);

    let pubs_empty = rpc(&h, "exchange.publications", json!({})).await;
    assert_shape("exchange_publications_empty", &pubs_empty);

    let _ = rpc(
        &h,
        "credential.issue",
        json!({
            "member_did": owner_did(),
            "categories": FIXTURE_CATEGORIES,
            "expires_at_secs": fixture_credential_expires_at_secs(),
        }),
    )
    .await;

    let _ = enrol_native_signing(&h, "catalog").await;
    let set_res =
        rpc(&h, "intent.set", full_offering_params("hedge-trimming-shape", "Hedge trimming")).await;
    let intent_id = set_res["intent_id"].as_str().unwrap().to_string();
    let get_res = rpc(&h, "intent.get", json!({ "intent_id": intent_id })).await;
    let envelope = get_res["envelope"].as_str().unwrap().to_string();

    let pub_pub = rpc(&h, "exchange.publish", json!({ "envelope": envelope })).await;
    assert_shape("exchange_publish_published", &pub_pub);

    let pubs_row = rpc(&h, "exchange.publications", json!({})).await;
    assert_shape("exchange_publications_with_row", &pubs_row);

    let reindex = rpc(&h, "exchange.reindex", json!({})).await;
    assert_shape("exchange_reindex", &reindex);

    let unpub = rpc(&h, "exchange.unpublish", json!({ "intent_id": intent_id })).await;
    assert_shape("exchange_unpublish", &unpub);

    rpc(&h, "intent.withdraw", json!({ "intent_id": intent_id })).await;
    let get_withdrawn = rpc(&h, "intent.get", json!({ "intent_id": intent_id })).await;
    let withdrawn_env = get_withdrawn["envelope"].as_str().unwrap().to_string();
    let pub_withdrawn = rpc(&h, "exchange.publish", json!({ "envelope": withdrawn_env })).await;
    assert_shape("exchange_publish_withdrawn", &pub_withdrawn);

    let export = rpc(&h, "exchange.export", json!({})).await;
    assert_shape("exchange_export", &export);

    let import = rpc(&h, "exchange.import", json!({ "bundle": export })).await;
    assert_shape("exchange_import", &import);

    publish_with_thumbnail_shape(&h).await;
}

async fn publish_with_thumbnail_shape(h: &Harness) {
    let thumb_part =
        rpc(h, "intent.image-part", json!({ "data": encode_base64url(&jpeg(2, 2)) })).await;
    let img_part =
        rpc(h, "intent.image-part", json!({ "data": encode_base64url(&jpeg(3, 2)) })).await;
    let img_put = rpc(
        h,
        "intent.image-put",
        json!({ "parts": [img_part["part_hash"]], "thumb_part": thumb_part["part_hash"] }),
    )
    .await;
    let mut with_img = full_offering_params("hedge-thumb-shape", "Hedge with photo");
    with_img["images"] = json!([{
        "hash": img_put["hash"],
        "media_type": img_put["media_type"],
        "width": img_put["width"],
        "height": img_put["height"],
        "bytes": img_put["bytes"],
        "thumb_hash": img_put["thumb_hash"],
        "alt": "Hedge",
        "lang": "en",
    }]);
    let set_img = rpc(h, "intent.set", with_img).await;
    let get_img = rpc(h, "intent.get", json!({ "intent_id": set_img["intent_id"] })).await;
    let thumb_get =
        rpc(h, "intent.image-get", json!({ "hash": img_put["thumb_hash"], "offset": 0 })).await;
    let pub_thumb = rpc(
        h,
        "exchange.publish",
        json!({ "envelope": get_img["envelope"], "thumbnail": thumb_get["data"] }),
    )
    .await;
    assert_shape("exchange_publish_with_thumbnail", &pub_thumb);
}

#[tokio::test]
async fn reader_shapes() {
    let h = harness().await;
    set_membership_authority(&h).await;
    let empty = rpc(&h, "membership.readers", json!({})).await;
    assert_shape("membership_readers_empty", &empty);
    let added = rpc(
        &h,
        "membership.add-reader",
        json!({ "address": "did:key:zReader", "label": "Reader" }),
    )
    .await;
    assert_shape("membership_add_reader", &added);
    let listed = rpc(&h, "membership.readers", json!({})).await;
    assert_shape("membership_readers_with_row", &listed);
    let removed =
        rpc(&h, "membership.remove-reader", json!({ "address": "did:key:zReader" })).await;
    assert_shape("membership_remove_reader", &removed);
}

#[tokio::test]
async fn credential_shapes() {
    let h = harness().await;
    ensure_synorg(&h).await;

    let cred_issue = rpc(
        &h,
        "credential.issue",
        json!({
            "member_did": stranger_did(),
            "categories": FIXTURE_CATEGORIES,
            "expires_at_secs": fixture_credential_expires_at_secs(),
            "area": [],
            "note": "welcomed member"
        }),
    )
    .await;
    assert_shape("credential_issue", &cred_issue);
    let cred_rec_id = cred_issue["record_id"].as_str().unwrap().to_string();

    let cred_all = rpc(&h, "credential.list", json!({})).await;
    assert_shape("credential_list_all", &cred_all);

    let cred_filt = rpc(&h, "credential.list", json!({ "member_did": stranger_did() })).await;
    assert_shape("credential_list_filtered", &cred_filt);

    let rev_new = rpc(
        &h,
        "revocation.issue",
        json!({ "credential_record_id": cred_rec_id, "reason": "policy violation" }),
    )
    .await;
    assert_shape("revocation_issue_new", &rev_new);

    let rev_rep = rpc(
        &h,
        "revocation.issue",
        json!({ "credential_record_id": cred_rec_id, "reason": "policy violation" }),
    )
    .await;
    assert_shape("revocation_issue_repeated", &rev_rep);

    let rev_list = rpc(&h, "revocation.list", json!({})).await;
    assert_shape("revocation_list", &rev_list);

    let susp_until = rpc(
        &h,
        "member.suspend",
        json!({
            "member_did": owner_did(),
            "rule": "conduct",
            "reason": "investigation",
            "until_secs": 1_900_000_000u64
        }),
    )
    .await;
    assert_shape("member_suspend_with_until", &susp_until);

    let susp_indef = rpc(
        &h,
        "member.suspend",
        json!({
            "member_did": peer_did(),
            "rule": "conduct",
            "reason": "indefinite",
            "scope": { "kind": "membership" }
        }),
    )
    .await;
    assert_shape("member_suspend_without_until", &susp_indef);
    let susp_rec_id = susp_indef["record_id"].as_str().unwrap().to_string();

    let lift = rpc(
        &h,
        "member.lift",
        json!({ "decision_record_id": susp_rec_id, "reason": "reinstated" }),
    )
    .await;
    assert_shape("member_lift", &lift);

    let decs = rpc(&h, "member.decisions", json!({})).await;
    assert_shape("member_decisions", &decs);
}

/// The two shop reads through a buyer's node: one image and one record link.
async fn shop_call_shapes(h: &Harness, intent_id: &str) {
    // One image read through the shop call, as a buyer's node reads it.
    let part = rpc(h, "intent.image-part", json!({ "data": encode_base64url(&jpeg(3, 2)) })).await;
    let thumb = rpc(h, "intent.image-part", json!({ "data": encode_base64url(&jpeg(2, 2)) })).await;
    let put = rpc(
        h,
        "intent.image-put",
        json!({ "parts": [part["part_hash"]], "thumb_part": thumb["part_hash"] }),
    )
    .await;
    let mut image_params = full_offering_params("client-shape-image", "Client shape image");
    image_params["images"] = json!([{
        "hash": put["hash"],
        "media_type": put["media_type"],
        "width": put["width"],
        "height": put["height"],
        "bytes": put["bytes"],
        "thumb_hash": put["thumb_hash"],
        "alt": "A cotton kurta",
        "lang": "en",
    }]);
    rpc(h, "intent.set", image_params).await;
    let call = rpc(
        h,
        "exchange.shop-call",
        json!({
            "shop_address": "did:key:hForeignShop",
            "method": "shop.image",
            "input": { "hash": put["hash"], "offset": 0 },
        }),
    )
    .await;
    assert_shape("exchange_shop_call_image", &call);

    let resolve = rpc(
        h,
        "exchange.shop-call",
        json!({
            "shop_address": "did:key:hForeignShop",
            "method": "shop.resolve",
            "input": { "link": format!("roym:{}/intent/{intent_id}", owner_did()) },
        }),
    )
    .await;
    assert_shape("exchange_shop_call_resolve", &resolve);
}

#[tokio::test]
async fn client_shapes() {
    let h = harness().await;
    ensure_synorg(&h).await;
    let _ = enrol_native_signing(&h, "catalog").await;
    let set_res =
        rpc(&h, "intent.set", full_offering_params("client-shape-offering", "Client shape")).await;
    let intent_id = set_res["intent_id"].as_str().unwrap().to_string();
    let get_res = rpc(&h, "intent.get", json!({ "intent_id": intent_id })).await;
    let envelope = get_res["envelope"].as_str().unwrap().to_string();
    let _ = rpc(&h, "exchange.publish", json!({ "envelope": envelope })).await;

    let find_empty = rpc(&h, "exchange.find", json!({})).await;
    assert_shape("exchange_find_empty", &find_empty);

    shop_call_shapes(&h, &intent_id).await;

    let add_clean = rpc(&h, "exchange.add-source", json!({ "did": "did:key:hForeign" })).await;
    assert_shape("exchange_add_source_without_note", &add_clean);

    ensure_dir2_synorg(&h).await;
    let add_note = rpc(
        &h,
        "exchange.add-source",
        json!({ "did": "did:key:hForeignWire2", "label": "Second Guild" }),
    )
    .await;
    assert_shape("exchange_add_source_with_note", &add_note);

    let probe = rpc(&h, "exchange.probe-info", json!({ "did": "did:key:hForeignWire2" })).await;
    assert_shape("exchange_probe_info_with_synorg", &probe);

    let rem_found =
        rpc(&h, "exchange.remove-source", json!({ "did": "did:key:hForeignWire2" })).await;
    assert_shape("exchange_remove_source_found", &rem_found);

    let rem_missing =
        rpc(&h, "exchange.remove-source", json!({ "did": "did:key:hForeignWire2" })).await;
    assert_shape("exchange_remove_source_missing", &rem_missing);

    rpc(&h, "exchange.add-source", json!({ "did": "did:key:zUnbound" })).await;
    rpc(&h, "exchange.add-source", json!({ "did": "did:key:hTrunc" })).await;
    rpc(&h, "exchange.add-source", json!({ "did": "did:key:hForge1" })).await;

    let sources = rpc(&h, "exchange.sources", json!({})).await;
    assert_shape("exchange_sources", &sources);

    let find_hits = rpc(&h, "exchange.find", json!({})).await;
    assert_shape("exchange_find_with_hits", &find_hits);
    let run_id = find_hits["run_id"].as_str().unwrap().to_string();
    let rec_id = find_hits["hits"][0]["record_id"].as_str().unwrap();

    let env_found =
        rpc(&h, "exchange.run-envelope", json!({ "run_id": run_id, "record_id": rec_id })).await;
    assert_shape("exchange_run_envelope_found", &env_found);

    let env_missing =
        rpc(&h, "exchange.run-envelope", json!({ "run_id": run_id, "record_id": "nonexistent" }))
            .await;
    assert_shape("exchange_run_envelope_missing", &env_missing);

    let _ = rpc(
        &h,
        "credential.issue",
        json!({
            "member_did": "did:key:zForeignSearcher",
            "categories": FIXTURE_CATEGORIES,
            "expires_at_secs": fixture_credential_expires_at_secs(),
        }),
    )
    .await;
    let pub_src = rpc(
        &h,
        "exchange.publish-to-source",
        json!({ "source": "did:key:hForeignWire", "intent_id": intent_id }),
    )
    .await;
    assert_shape("exchange_publish_to_source_accepted", &pub_src);
    let published_to = rpc(&h, "exchange.published-to", json!({ "intent_id": intent_id })).await;
    assert_shape("exchange_published_to", &published_to);
}

#[tokio::test]
async fn standing_shapes() {
    let h = harness().await;
    ensure_synorg(&h).await;

    rpc(&h, "exchange.add-source", json!({ "did": "did:key:hForeignWire" })).await;
    let (info, _) = super::fixtures::both_rpc(&h, "membership.info", json!({})).await;
    let address = info["result"]["address"].as_str().unwrap().to_string();
    let trust_probe = rpc(&h, "trust.probe", json!({ "address": address })).await;
    assert_shape("trust_probe", &trust_probe);

    let trust_add =
        rpc(&h, "trust.add", json!({ "address": address, "issuer_did": owner_did() })).await;
    assert_shape("trust_add", &trust_add);

    let standing = rpc(&h, "membership.status", json!({ "member_did": owner_did() })).await;
    assert_shape("exchange_standing", &standing);

    let cs_refreshed = rpc(
        &h,
        "exchange.check-status",
        json!({ "issuer_did": owner_did(), "member_did": owner_did() }),
    )
    .await;
    assert_shape("exchange_check_status_refreshed", &cs_refreshed);

    let memberships = rpc(&h, "exchange.memberships", json!({})).await;
    assert_shape("exchange_memberships", &memberships);

    let trust_list = rpc(&h, "trust.list", json!({})).await;
    assert_shape("trust_list", &trust_list);

    let trust_remove = rpc(&h, "trust.remove", json!({ "issuer_did": owner_did() })).await;
    assert_shape("trust_remove", &trust_remove);
}

async fn setup_browse_synorgs(h: &Harness) {
    ensure_synorg(h).await;
    ensure_dir2_synorg(h).await;
    let cats = json!(["clothing", "gardening"]);
    set_membership_authority_with(h, "Guild", &["clothing", "gardening"]).await;
    let policy = members_policy(h).await;
    let settings = json!({
        "name": "Guild",
        "rules": "r",
        "area": [],
        "categories": cats,
        "support_contact": "s@example.org",
        "dispute_path": "d",
        "retention_secs": 2_592_000,
        "publication_limits": { "window_secs": 86400, "max_per_window": 50 },
        "policy": policy,
        "status_cache_secs": 900
    });
    let cred = json!({
        "member_did": owner_did(),
        "categories": cats,
        "expires_at_secs": fixture_credential_expires_at_secs(),
    });
    let (sw, sn) = both_rpc(h, "exchange.set-settings", settings.clone()).await;
    assert_eq!(stripped(&sw), stripped(&sn), "exchange settings parity");
    let (cw, cn) = both_rpc(h, "credential.issue", cred).await;
    assert_eq!(stripped(&cw), stripped(&cn), "credential issue parity");
    assert!(cw["result"]["record_id"].is_string(), "credential.issue wasm: {cw}");
    let (dw, dn) = h.dir2_local("exchange.set-settings", settings).await;
    assert_eq!(stripped(&dw), stripped(&dn), "dir2 settings parity");
    let _ = enrol_native_signing(h, "catalog").await;
}

#[tokio::test]
async fn browse_shapes() {
    let h = harness().await;
    setup_browse_synorgs(&h).await;

    let full = rpc(&h, "intent.image-part", json!({ "data": encode_base64url(&jpeg(3, 2)) })).await;
    let thumb =
        rpc(&h, "intent.image-part", json!({ "data": encode_base64url(&jpeg(2, 2)) })).await;
    let put = rpc(
        &h,
        "intent.image-put",
        json!({ "parts": [full["part_hash"]], "thumb_part": thumb["part_hash"] }),
    )
    .await;
    let mut params = full_offering_params("browse-shape", "Browse shape");
    params["categories"] = json!(["clothing"]);
    params["attributes"] = json!([{ "code": "fabric", "value": "cotton" }]);
    params["price"] =
        json!({ "currency": "EUR", "model": "fixed", "amount_minor": 3_000, "tax_included": true });
    params["variants"] = json!([{
        "variant_id": "m",
        "label": { "lang": "en", "text": "Size M" },
        "attributes": [{ "code": "size", "value": "m" }],
        "amount_minor": 3_000
    }]);
    params["images"] = json!([{
        "hash": put["hash"],
        "media_type": put["media_type"],
        "width": put["width"],
        "height": put["height"],
        "bytes": put["bytes"],
        "thumb_hash": put["thumb_hash"],
        "alt": "A cotton kurta",
        "lang": "en",
    }]);
    let set_res = rpc(&h, "intent.set", params).await;
    let intent_id = set_res["intent_id"].as_str().unwrap().to_string();
    let get_res = rpc(&h, "intent.get", json!({ "intent_id": intent_id })).await;
    let envelope = get_res["envelope"].as_str().unwrap().to_string();
    let thumb_b64 = encode_base64url(&jpeg(2, 2));

    let _ =
        rpc(&h, "exchange.publish", json!({ "envelope": envelope, "thumbnail": thumb_b64 })).await;
    let browse = rpc(
        &h,
        "exchange.search",
        json!({ "query": json!({ "category": "clothing", "thumbnails": true }) }),
    )
    .await;
    assert_shape("exchange_browse", &browse);

    let (pw, pn) = h
        .dir2_local("exchange.publish", json!({ "envelope": envelope, "thumbnail": thumb_b64 }))
        .await;
    assert!(
        pw["result"]["record_id"].is_string() && pn["result"]["record_id"].is_string(),
        "dir2 publish wasm: {pw}; native: {pn}"
    );
    let _ = rpc(&h, "exchange.add-source", json!({ "did": "did:key:hForeignWire2" })).await;
    add_trust(&h, "did:key:hForeignWire2").await;
    let browse_src = rpc(
        &h,
        "exchange.browse-source",
        json!({
            "source": "did:key:hForeignWire2",
            "query": { "category": "clothing", "thumbnails": true },
        }),
    )
    .await;
    assert_shape("exchange_browse_source", &browse_src);

    let shop_browse = rpc(
        &h,
        "exchange.shop-browse",
        json!({
            "shop_address": "did:key:hForeignShop",
            "query": { "thumbnails": true },
        }),
    )
    .await;
    assert_shape("exchange_shop_browse", &shop_browse);
}

#[tokio::test]
async fn whoami_shapes() {
    let h = harness().await;

    let whoami_del = rpc(&h, "session.whoami", json!({})).await;
    assert_shape("session_whoami_delegated", &whoami_del);

    let req = json!({ "method": "session.whoami", "params": {} }).to_string().into_bytes();
    let r = h.native_http.post("/rpc", req, None).await;
    let resp: Value = serde_json::from_slice(&r.body).unwrap();
    let whoami_anon = resp.get("result").cloned().unwrap_or(Value::Null);
    assert_shape("session_whoami_anonymous_rpc", &whoami_anon);

    let invoke_req = json!({ "method": "session.whoami", "params": {} }).to_string();
    let raw = h.native.invoke_web(&invoke_req).await.unwrap();
    let resp: Value = serde_json::from_str(&raw).unwrap();
    let whoami_invoke = resp.get("result").cloned().unwrap_or(Value::Null);
    assert_shape("session_whoami_invoke", &whoami_invoke);
}

#[tokio::test]
async fn translation_targets_shape() {
    let h = harness().await;
    let targets = rpc(&h, "translation.targets", json!({})).await;
    assert_shape("translation_targets", &targets);
}

#[tokio::test]
async fn no_synorg_shapes() {
    let h = harness().await;

    let probe = rpc(&h, "exchange.probe-info", json!({ "did": "did:key:hForeignWire2" })).await;
    assert_shape("exchange_probe_info_no_synorg", &probe);

    let add_source =
        rpc(&h, "exchange.add-source", json!({ "did": "did:key:hForeignWire2" })).await;
    assert_shape("exchange_add_source_no_synorg", &add_source);
}

#[tokio::test]
async fn find_for_want_shapes() {
    let h = harness().await;
    let _ = enrol_native_signing(&h, "catalog").await;
    let set = rpc(&h, "intent.set", want_params("find-for-want-shape", "Rice", wall_now())).await;
    let intent_id = set["intent_id"].as_str().unwrap().to_string();
    let res = rpc(&h, "exchange.find-for-want", json!({ "intent_id": intent_id })).await;
    assert_shape("exchange_find_for_want", &res);
    let refused =
        rpc_err(&h, "exchange.find-for-want", json!({ "intent_id": "int_missing" })).await;
    assert_shape("exchange_find_for_want_missing", &refused);
}
