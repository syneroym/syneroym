use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::json;

use super::{
    fixtures::{full_offering_params, want_params},
    helpers::{Harness, harness},
    shapes::{assert_shape, enrol_native_signing, rpc},
};

async fn catalog_admin_shapes(h: &Harness) {
    let ping = rpc(h, "intent.ping", json!({})).await;
    assert_shape("intent_ping", &ping);

    let lim = rpc(h, "intent.limits", json!({})).await;
    assert_shape("intent_limits", &lim);

    let set_lim =
        rpc(h, "intent.set-limits", json!({ "window_secs": 3600, "max_per_window": 10 })).await;
    assert_shape("intent_set_limits", &set_lim);

    let (unconf, inst, conf) = enrol_native_signing(h, "catalog").await;
    assert_shape("catalog_signing_status_unconfigured", &unconf);
    assert_shape("catalog_install_signing_certificate", &inst);
    assert_shape("catalog_signing_status", &conf);
}

async fn offering_shapes(h: &Harness) {
    let list_empty = rpc(h, "intent.list", json!({})).await;
    assert_shape("intent_list_empty", &list_empty);

    let get_missing = rpc(h, "intent.get", json!({ "intent_id": "nonexistent" })).await;
    assert_shape("intent_get_missing", &get_missing);

    let p1 = full_offering_params("lawn-mowing", "Lawn Mowing");
    let set_v1 = rpc(h, "intent.set", p1).await;
    assert_shape("intent_set_new", &set_v1);
    let intent_id = set_v1["intent_id"].as_str().unwrap().to_string();

    let p2 = full_offering_params("lawn-mowing", "Lawn Mowing Professional");
    let set_v2 = rpc(h, "intent.set", p2).await;
    assert_shape("intent_set_second_version", &set_v2);

    let get_found = rpc(h, "intent.get", json!({ "intent_id": intent_id })).await;
    assert_shape("intent_get_found", &get_found);
    let env_str = get_found["envelope"].as_str().unwrap().to_string();

    let hist = rpc(h, "intent.history", json!({ "intent_id": intent_id })).await;
    assert_shape("intent_history", &hist);

    let ver_good = rpc(h, "intent.verify", json!({ "envelope": env_str })).await;
    assert_shape("intent_verify_good", &ver_good);

    let mut tampered = env_str.clone();
    if let Some(pos) = tampered.find("Lawn Mowing") {
        tampered.replace_range(pos..pos + 4, "Tree");
    }
    let ver_tampered = rpc(h, "intent.verify", json!({ "envelope": tampered })).await;
    assert_shape("intent_verify_tampered", &ver_tampered);

    let p_active = full_offering_params("snow-clearing", "Snow Clearing");
    rpc(h, "intent.set", p_active).await;

    let withdraw = rpc(h, "intent.withdraw", json!({ "intent_id": intent_id })).await;
    assert_shape("intent_withdraw", &withdraw);

    let list_rows = rpc(h, "intent.list", json!({})).await;
    assert_shape("intent_list_with_rows", &list_rows);
}

async fn want_shapes(h: &Harness) {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).expect("clock").as_secs();
    let set = rpc(h, "intent.set", want_params("want-shape", "Rice", now)).await;
    assert_shape("intent_set_want", &set);
    let intent_id = set["intent_id"].as_str().unwrap().to_string();

    let get = rpc(h, "intent.get", json!({ "intent_id": intent_id })).await;
    assert_shape("intent_get_want", &get);

    let list = rpc(h, "intent.list", json!({ "kind": "want" })).await;
    assert_shape("intent_list_wants", &list);
}

#[tokio::test]
async fn catalog_shapes() {
    let h = harness().await;
    catalog_admin_shapes(&h).await;
    offering_shapes(&h).await;
    want_shapes(&h).await;

    let exp = rpc(&h, "catalog.export", json!({})).await;
    assert_shape("catalog_export", &exp);

    let imp = rpc(&h, "catalog.import", json!({ "bundle": exp })).await;
    assert_shape("catalog_import", &imp);
}
