use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use syneroym_identity::{
    Identity,
    delegation::{DelegationCertificate, SCOPE_RECORD_SIGNING},
    substrate::{derive_did_key, resolve_did_key},
};
use syneroym_roym_core::{
    backup::{BUNDLE_MANIFEST_VERSION, Bundle},
    disclosure::encode_base64url,
    image::IMAGE_PART_BYTES,
    record::RECORD_BUNDLE_MANIFEST,
    services, transaction,
};
use syneroym_rpc::{
    AuthLevel, CallerContext, ConversationDeliveryState, ConversationMessage, JsonRpcRequest,
    NativeInvocation, SessionContext,
};
use syneroym_signed_record::{Envelope, RecordDraft};

pub(crate) use super::deal_fixtures::*;
use super::{helpers::*, trust_fixtures};

pub(crate) struct Mutant<'a, D>(pub(crate) &'a D);

impl<D: Driver> Driver for Mutant<'_, D> {
    async fn invoke_web(&self, request: &str) -> Result<String, String> {
        self.0.invoke_web(request).await.map(|s| s.replace("\"result\"", "\"mutated_result\""))
    }
    async fn status(&self, service_name: &str) -> Result<String, String> {
        self.0.status(service_name).await.map(|s| s.replace("\"service\"", "\"mutated_service\""))
    }
}

/// POSTs one JSON-RPC method to both stacks' `/rpc` with the owner session
/// and returns each build's parsed response.
pub(crate) async fn both_rpc(h: &Harness, method: &str, params: Value) -> (Value, Value) {
    let ms = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().subsec_millis();
    if ms >= 850 {
        tokio::time::sleep(Duration::from_millis((1005 - ms) as u64)).await;
    }
    let req = json!({ "method": method, "params": params }).to_string().into_bytes();
    let (w, n) = tokio::join!(
        h.wasm_http.post("/rpc", req.clone(), Some(h.caller())),
        h.native_http.post("/rpc", req, Some(h.caller())),
    );
    (serde_json::from_slice(&w.body).unwrap(), serde_json::from_slice(&n.body).unwrap())
}

/// One JSON-RPC method to a single stack -- for the cases where the two
/// builds are driven with different arguments (a per-stack message id).
pub(crate) async fn one_rpc(h: &Harness, wasm: bool, method: &str, params: Value) -> Value {
    let req = json!({ "method": method, "params": params }).to_string().into_bytes();
    let r = if wasm {
        h.wasm_http.post("/rpc", req, Some(h.caller())).await
    } else {
        h.native_http.post("/rpc", req, Some(h.caller())).await
    };
    serde_json::from_slice(&r.body).unwrap()
}

/// Mints one delegation certificate against `service`'s own signing key and
/// installs it on both stacks, so `<service>` can sign records.
pub(crate) async fn enrol_signing(h: &Harness, service: &str) {
    let status_m = format!("{service}.signing-status");
    let install_m = format!("{service}.install-signing-certificate");
    let (w, _) = both_rpc(h, &status_m, json!({})).await;
    let signing_did = w["result"]["signing_did"]
        .as_str()
        .unwrap_or_else(|| panic!("no signing_did from {status_m}: {w}"));
    let signing_pubkey = resolve_did_key(signing_did).unwrap();
    // The signing host verifies the certificate against the pinned
    // `RecordClock` (ahead of wall-clock time), so the certificate must
    // still be valid then -- yet under the 5-year lifetime ceiling the
    // install path enforces. A default short-lived one signs nothing here.
    let cert = DelegationCertificate::issue(
        &h.owner,
        signing_pubkey,
        86_400 * 365 * 4,
        SCOPE_RECORD_SIGNING.to_string(),
    )
    .unwrap();
    let (iw, inat) =
        both_rpc(h, &install_m, json!({ "certificate": cert.to_json().unwrap() })).await;
    // Asserted, not ignored: a refused install leaves the service signing
    // nothing, and every later assertion in the scenario then fails on a
    // missing envelope instead of naming the real reason.
    assert!(iw["result"].is_object(), "{install_m} wasm: {iw}");
    assert!(inat["result"].is_object(), "{install_m} native: {inat}");
}

/// A `intent.set` params object with every one of the seven optional
/// blocks filled and no non-integer number anywhere.
pub(crate) fn full_offering_params(slug: &str, title: &str) -> Value {
    json!({
        "slug": slug, "lang": "en",
        "title": title,
        "summary": "Neat hedges, fortnightly.",
        "categories": ["gardening", "outdoor"],
        "conversation_address": "did:key:zListingOwnerConv",
        "shop_address": did_for_service("catalog"),
        "extension": { "id": "scheduling", "version": 1 },
        "booking": {
            "lead_time_secs": 3600,
            "cancellation_window_secs": 86400,
            "max_per_booking": 2
        },
        "price": { "currency": "EUR", "model": "per-hour", "amount_minor": 3500, "tax_included": true },
    "accepts": [{ "kind": "currency", "methods": ["cash"], "payee": "A. Gardener" }],
        "product": { "unit": "hour", "pack_size": 1, "condition": "new", "sku": "HT-1" },
        "service": { "duration_secs": 3600, "includes": ["clippings removed"] },
        "location": {
            "where": "at-receiver",
            "service_area": [
                { "kind": "circle", "lat_e6": 52000000, "lon_e6": 13000000, "radius_m": 5000 }
            ],
            "address_disclosure": "on-agreement"
        },
        "relationship": { "open_to": "anyone" },
        "service_record": {
            "issues_fulfilment_receipt": true,
            "warranty_secs": 0,
            "retention_secs": 31536000
        }
    })
}

/// A valid want, for the service and parity tests that save one.
pub(crate) fn want_params(slug: &str, title: &str, now_secs: u64) -> Value {
    json!({
        "kind": "want",
        "slug": slug,
        "lang": "en",
        "title": title,
        "summary": "Need a bag of rice.",
        "categories": ["groceries"],
        "conversation_address": "did:key:zListingOwnerConv",
        "want": {
            "description": { "lang": "en", "text": "Need a bag of rice" },
            "area": { "kind": "named", "label": "Near the market" },
            "window": { "earliest_secs": now_secs + 60, "latest_secs": now_secs + 1_200 },
            "closes_at_secs": now_secs + 86_400,
            "gives": [{ "kind": "currency", "methods": ["cash"] }],
            "budget": { "currency": "INR", "max_minor": 50_000 }
        }
    })
}

/// The storage schema version each service reports in its status. Profile,
/// catalog, conversation, transaction, scheduling and directory carry real
/// state; the others report 1.
pub(crate) fn expected_schema_version(service: &str) -> u32 {
    match service {
        "transaction" => 11,
        "directory" => 8,
        "conversation" => 6,
        "catalog" => 8,
        "profile" => 4,
        "scheduling" => 3,
        _ => 1,
    }
}

pub(crate) fn is_err(v: &Value, code: i64) -> bool {
    v["error"]["code"].as_i64() == Some(code)
}

/// Re-sign a bundle's manifest after a test changed its sections, so a
/// hand-made bundle passes the import's signature check.
pub(crate) fn resign_bundle(bundle: &mut Bundle, owner: &Identity, now_secs: u64) {
    let payload = serde_json::to_value(&bundle.manifest).unwrap();
    let draft = RecordDraft {
        version: BUNDLE_MANIFEST_VERSION,
        record_type: RECORD_BUNDLE_MANIFEST.to_string(),
        subject: bundle.manifest.subject_did.clone(),
        payload,
        expires_at_secs: None,
        supersedes: None,
    };
    let owner_did = derive_did_key(&owner.public_key());
    let (mut env, bytes) = Envelope::unsigned(draft, owner_did, None, now_secs).unwrap();
    let sig = z32::encode(&owner.sign(&bytes).to_bytes());
    env.attach_signature(sig).unwrap();
    bundle.manifest_signature = Some(env.to_json().unwrap());
}

/// Verifies each build's exported bundle integrity and manifest signature
/// independently, then strips `manifest_signature` so that differences in
/// volatile row timestamps (which change section digests) do not cause false
/// parity comparison failures.
pub(crate) fn verify_and_strip_manifest_signature(val: &mut Value) {
    let bundle_val = if let Some(res) = val.get_mut("result")
        && res.is_object()
        && res.get("manifest").is_some()
    {
        res
    } else {
        val
    };

    let bundle: Bundle = match serde_json::from_value(bundle_val.clone()) {
        Ok(b) => b,
        Err(_) => return,
    };

    bundle.check_integrity().expect("exported bundle must pass integrity check");

    if let Some(sig) = &bundle.manifest_signature {
        let env: Envelope =
            serde_json::from_str(sig).expect("manifest_signature must be valid envelope JSON");
        bundle
            .verify_manifest_signature(env.issued_at_secs)
            .expect("manifest_signature must verify against bundle manifest");
    }

    if let Value::Object(map) = bundle_val {
        map.remove("manifest_signature");
    }
}

/// `intent.set` on both stacks (asserting it succeeded), then `intent.get`
/// -- returns the offering id and each build's get response, which is where
/// the signed envelope lives (`intent.set` returns only ids and a count).
pub(crate) async fn set_and_get(h: &Harness, params: Value) -> (String, Value, Value) {
    let (sw, sn) = both_rpc(h, "intent.set", params).await;
    assert!(sw["result"]["intent_id"].is_string(), "intent.set wasm: {sw}");
    assert!(sn["result"]["intent_id"].is_string(), "intent.set native: {sn}");
    let id = sw["result"]["intent_id"].as_str().unwrap().to_string();
    let (gw, gn) = both_rpc(h, "intent.get", json!({ "intent_id": id })).await;
    (id, gw, gn)
}

/// Opens a direct conversation to `peer` on both stacks and returns the
/// (identical) host conversation id.
pub(crate) async fn open_conv(h: &Harness, peer: &str) -> String {
    let (w, n) = both_rpc(h, "conversation.open", json!({ "address": peer })).await;
    let cw = w["result"]["conversation_id"].as_str().unwrap().to_string();
    assert_eq!(cw, n["result"]["conversation_id"].as_str().unwrap());
    cw
}

pub(crate) fn inbound(
    id: &str,
    conversation: &str,
    author: &str,
    ts: i64,
    body: &str,
) -> ConversationMessage {
    ConversationMessage {
        id: id.to_string(),
        conversation: conversation.to_string(),
        author: author.to_string(),
        sender_timestamp: ts,
        received_at: ts,
        content_type: "text/plain".to_string(),
        languages: vec![],
        body: body.as_bytes().to_vec(),
        state: ConversationDeliveryState::Delivered,
        verified: true,
        last_error: None,
        outgoing: false,
        deleted_at: None,
        restored: false,
        visible_seq: 1,
        refused: None,
    }
}

/// A second person, whose records this installation receives but never
/// signs. Fixed bytes so both builds mint the same DID.
pub(crate) fn peer_identity() -> Identity {
    Identity::from_bytes(&[7; 32])
}

pub(crate) fn peer_did() -> String {
    derive_did_key(&peer_identity().public_key())
}

/// Signs one envelope directly with `peer_identity`, at the same pinned
/// clock the two stacks use, so a scenario can deliver a card the local
/// node did not produce.
pub(crate) fn sign_as_peer(
    record_type: &str,
    version: u32,
    subject: &str,
    payload: Value,
    expires_at_secs: Option<u64>,
    issued_at_secs: u64,
) -> String {
    let peer = peer_identity();
    let issuer = peer_did();
    let draft = RecordDraft {
        version,
        record_type: record_type.to_string(),
        subject: subject.to_string(),
        payload,
        expires_at_secs,
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(draft, issuer, None, issued_at_secs).unwrap();
    let sig = z32::encode(&peer.sign(&bytes).to_bytes());
    env.attach_signature(sig).unwrap();
    env.to_json().unwrap()
}

pub(crate) fn inbound_card(
    id: &str,
    conversation: &str,
    author: &str,
    ts: i64,
    card_type: &str,
    version: u32,
    envelope: &str,
) -> ConversationMessage {
    inbound_card_with_disclosures(id, conversation, author, ts, card_type, version, envelope, &[])
}

pub(crate) fn sample_quote_terms() -> Value {
    json!({
        "currency": "EUR",
        "commitments": [
            {
                "giver": "quote-author", "resource_kind": "goods-or-service", "kind": "fulfilment",
                "after": [], "description": { "lang": "en", "text": "Garden repair" },
                "declared_value_minor": 50000,
                "location": { "where": "at-receiver", "address": "123 Flower St" }
            },
            {
                "giver": "counterparty", "resource_kind": "currency", "kind": "currency",
                "after": ["c1"], "description": { "lang": "en", "text": "EUR 500.00" },
                "declared_value_minor": 50000, "payee": "Garden Services Ltd",
                "payment_methods": ["card", "cash"], "tax_minor": 5000, "fees_minor": 2000
            }
        ],
        "scope": { "lang": "en", "text": "Garden repair" },
        "cancellation_terms": { "lang": "en", "text": "Cancel 24h prior for full refund" },
        "refund_terms": { "lang": "en", "text": "Full refund if unsatisfactory" },
        "dispute_path": { "lang": "en", "text": "Contact disputes@example.com" }
    })
}

pub(crate) fn peer_signed_request(conv: &str, seq: u32, issued_at: u64) -> (String, String) {
    let req_id = transaction::derive_enquiry_id(conv, &peer_did(), seq).unwrap();
    let payload = json!({
        "enquiry_id": req_id,
        "conversation": conv,
        "sequence": seq,
        "categories": ["gardening"],
        "description": { "lang": "en", "text": "Prune apple tree" },
        "data_use_notice": transaction::DEFAULT_DATA_USE_NOTICE,
    });
    let env_json = sign_as_peer(
        transaction::RECORD_ENQUIRY,
        transaction::ENQUIRY_VERSION,
        &req_id,
        payload,
        None,
        issued_at,
    );
    let env = Envelope::from_json(&env_json).unwrap();
    let record_id = env.record_id().unwrap();
    (record_id, env_json)
}

pub(crate) fn wall_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
}

pub(crate) fn peer_counterparty_receipt(
    conv: &str,
    quote_record_id: &str,
    counterparty_did: &str,
    quote_author_did: &str,
    terms: Value,
    issued_at: u64,
) -> (String, String) {
    let _ = conv;
    let payload = json!({
        "quote_record_id": quote_record_id,
        "counterparty_did": counterparty_did,
        "quote_author_did": quote_author_did,
        "role": "counterparty",
        "terms": terms, "viewed_lang": "en", "viewed_via_mt": false,
    });
    let env_json = sign_as_peer(
        transaction::RECORD_AGREEMENT_RECEIPT,
        transaction::AGREEMENT_RECEIPT_VERSION,
        quote_record_id,
        payload,
        None,
        issued_at,
    );
    let env = Envelope::from_json(&env_json).unwrap();
    let record_id = env.record_id().unwrap();
    (record_id, env_json)
}

pub(crate) fn peer_signed_request_with(
    conv: &str,
    seq: u32,
    issued_at: u64,
    expires_at_secs: Option<u64>,
    supersedes: Option<String>,
) -> (String, String) {
    let req_id = transaction::derive_enquiry_id(conv, &peer_did(), seq).unwrap();
    let payload = json!({
        "enquiry_id": req_id,
        "conversation": conv,
        "sequence": seq,
        "categories": ["gardening"],
        "description": { "lang": "en", "text": "Prune apple tree" },
        "data_use_notice": transaction::DEFAULT_DATA_USE_NOTICE,
    });
    let peer = peer_identity();
    let issuer = peer_did();
    let draft = RecordDraft {
        version: transaction::ENQUIRY_VERSION,
        record_type: transaction::RECORD_ENQUIRY.to_string(),
        subject: req_id,
        payload,
        expires_at_secs,
        supersedes,
    };
    let (mut env, bytes) = Envelope::unsigned(draft, issuer, None, issued_at).unwrap();
    let sig = z32::encode(&peer.sign(&bytes).to_bytes());
    env.attach_signature(sig).unwrap();
    let env_json = env.to_json().unwrap();
    let record_id = env.record_id().unwrap();
    (record_id, env_json)
}

pub(crate) fn peer_counterparty_receipt_with_expiry(
    conv: &str,
    quote_record_id: &str,
    counterparty_did: &str,
    quote_author_did: &str,
    terms: Value,
    issued_at: u64,
    expires_at_secs: Option<u64>,
) -> (String, String) {
    let _ = conv;
    let payload = json!({
        "quote_record_id": quote_record_id,
        "counterparty_did": counterparty_did,
        "quote_author_did": quote_author_did,
        "role": "counterparty",
        "terms": terms, "viewed_lang": "en", "viewed_via_mt": false,
    });
    let peer = peer_identity();
    let issuer = peer_did();
    let draft = RecordDraft {
        version: transaction::AGREEMENT_RECEIPT_VERSION,
        record_type: transaction::RECORD_AGREEMENT_RECEIPT.to_string(),
        subject: quote_record_id.to_string(),
        payload,
        expires_at_secs,
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(draft, issuer, None, issued_at).unwrap();
    let sig = z32::encode(&peer.sign(&bytes).to_bytes());
    env.attach_signature(sig).unwrap();
    let env_json = env.to_json().unwrap();
    let record_id = env.record_id().unwrap();
    (record_id, env_json)
}

pub(crate) fn env(method: &str, params: Value) -> Value {
    json!({ "method": method, "params": params })
}

/// One representative verb each of the seven services owns. `require_internal`
/// is the first statement of every `invoke`, so the verb only has to be a
/// string the service would otherwise route -- the refusal happens before
/// dispatch. Deleting `require_internal` from any one service's `invoke`
/// fails here rather than staying green (scenario 71 only proves
/// `api.status` is *not* refused).
pub(crate) const WIRE_REFUSED_VERBS: [(services::Service, &str); 7] = [
    (services::WEB, "session.whoami"),
    (services::CONVERSATION, "conversation.history"),
    (services::PROFILE, "profile.get"),
    (services::CATALOG, "intent.get"),
    (services::TRANSACTION, "enquiry.ping"),
    (services::SCHEDULING, "scheduling.ping"),
    (services::DIRECTORY, "directory.ping"),
];

/// `wire_invoke` with a caller other than the module's verified owner --
/// for proving `directory.publish`'s `VerifiedOnly` rule refuses an
/// anonymous wire caller. `AuthLevel::System` maps to `CallerOrigin::
/// Anonymous` (only `Delegated`/`Ucan` map to `Verified`).
pub(crate) async fn wire_invoke_as(
    h: &Harness,
    svc: services::Service,
    envelope: &Value,
    auth: AuthLevel,
) -> (Value, Value) {
    let anon_caller = CallerContext {
        caller_did: String::new(),
        app_instance: None,
        session: SessionContext::default(),
        auth,
        proof: None,
        on_behalf_did: None,
    };
    wire_invoke_with(h, svc, envelope, anon_caller).await
}

pub(crate) async fn wire_invoke_with(
    h: &Harness,
    svc: services::Service,
    envelope: &Value,
    caller: CallerContext,
) -> (Value, Value) {
    let env_str = envelope.to_string();
    let req = JsonRpcRequest {
        jsonrpc: "2.0".to_string(),
        method: "invoke".to_string(),
        params: json!([env_str]),
        id: None,
        idempotency_key: None,
    };
    let wasm = h
        .wasm
        .engine
        .execute_wasm_json_from_wire(
            &did_for_service(svc.name),
            svc.interface,
            &req,
            Some(caller.clone()),
        )
        .await
        .expect("wasm wire invoke");
    let native = h
        .wire_native
        .iter()
        .find(|(n, _)| *n == svc.name)
        .expect("wire instance")
        .1
        .dispatch(NativeInvocation {
            interface: svc.interface.to_string(),
            method: "invoke".to_string(),
            params: json!([env_str]),
            caller,
        })
        .await
        .expect("native wire invoke");
    (unwrap_payload(wasm), unwrap_payload(native.payload))
}

pub(crate) async fn publish_signed_offering(h: &Harness, envelope: &str) -> (Value, Value) {
    wire_invoke(h, services::DIRECTORY, &env("directory.publish", json!({ "envelope": envelope })))
        .await
}

/// `directory.publish` refuses on a node that has never declared itself a
/// SynOrg (no `settings` row) -- call this before publishing in any
/// scenario that expects the publish to succeed. A publish also needs a
/// membership credential: this enrols the directory's own signing
/// certificate and issues one to `owner_did()` and `peer_did()`, covering
/// `trust_fixtures::FIXTURE_CATEGORIES`.
pub(crate) async fn ensure_synorg(h: &Harness) {
    both_rpc(
        h,
        "directory.set-settings",
        json!({
            "name": "Guild", "rules": "r", "area": [], "categories": trust_fixtures::FIXTURE_CATEGORIES,
            "support_contact": "s@example.org", "dispute_path": "d",
            "retention_secs": 2_592_000,
            "publication_limits": { "window_secs": 86400, "max_per_window": 20 }
        }),
    )
    .await;
    enrol_signing(h, "directory").await;
    for member in [owner_did(), peer_did()] {
        trust_fixtures::issue_credential(h, &member).await;
    }
}

/// `wire_invoke` is a `Harness` method; this free function exists only so
/// the helper above can call it with the same signature as `h.wire_invoke`
/// without borrowing conflicts inside this module's scenario functions.
pub(crate) async fn wire_invoke(
    h: &Harness,
    svc: services::Service,
    envelope: &Value,
) -> (Value, Value) {
    h.wire_invoke(svc, envelope).await
}

/// `directory.set-settings` on the second directory, so its `directory.info`
/// probe answers and `directory.publish` is not refused as "no SynOrg".
/// Also enrols its signing certificate and issues membership credentials
/// the same way `ensure_synorg` does for the primary directory. The
/// second directory has its own owner (`trust_fixtures::dir2_owner_did`),
/// so it issues as a different SynOrg, and this is a local dispatch
/// through `dir2_local` rather than `both_rpc`.
pub(crate) async fn ensure_dir2_synorg(h: &Harness) {
    let (w, n) = h
        .dir2_local(
            "directory.set-settings",
            json!({
                "name": "Second Guild", "rules": "r", "area": [], "categories": trust_fixtures::FIXTURE_CATEGORIES,
                "support_contact": "s@example.org", "dispute_path": "d",
                "retention_secs": 2_592_000,
                "publication_limits": { "window_secs": 86400, "max_per_window": 50 }
            }),
        )
        .await;
    assert!(w["result"].is_object(), "dir2 set-settings wasm: {w}");
    assert!(n["result"].is_object(), "dir2 set-settings native: {n}");
    trust_fixtures::dir2_enrol_signing(h).await;
    for member in [owner_did(), peer_did()] {
        trust_fixtures::issue_dir2_credential(h, &member).await;
    }
}

/// Signs one offering on this node and publishes it into the **second**
/// directory (a local dispatch on that instance -- this is setup, not the
/// path under test, and `directory.publish` over the wire needs a verified
/// caller). Returns the signed envelope string.
pub(crate) async fn publish_offering_to_dir2(h: &Harness, slug: &str, title: &str) -> String {
    let (_id, gw, _gn) = set_and_get(h, full_offering_params(slug, title)).await;
    let e = gw["result"]["envelope"].as_str().unwrap().to_string();
    let (pw, pn) = h.dir2_local("directory.publish", json!({ "envelope": e })).await;
    assert!(pw["result"]["intent_id"].is_string(), "dir2 publish wasm: {pw}");
    assert!(pn["result"]["intent_id"].is_string(), "dir2 publish native: {pn}");
    e
}

/// The same, into this node's own (primary) directory over the wire.
pub(crate) async fn publish_offering_to_primary(h: &Harness, slug: &str, title: &str) -> String {
    let (_id, gw, _gn) = set_and_get(h, full_offering_params(slug, title)).await;
    let e = gw["result"]["envelope"].as_str().unwrap().to_string();
    let (pw, pn) = publish_signed_offering(h, &e).await;
    assert!(pw["result"]["intent_id"].is_string(), "primary publish wasm: {pw}");
    assert!(pn["result"]["intent_id"].is_string(), "primary publish native: {pn}");
    e
}

/// One build's full fan-out: drive one `directory.find` call and return
/// `(run_id, find_reply)`. Each build mints and uses its own run id.
pub(crate) async fn fan_out_one(h: &Harness, wasm: bool, sources: &[&str]) -> (String, Value) {
    let sources_reply = one_rpc(h, wasm, "directory.sources", json!({})).await;
    let actual_sources: Vec<&str> = sources_reply["result"]["sources"]
        .as_array()
        .map(|arr| arr.iter().filter_map(|s| s["did"].as_str()).collect())
        .unwrap_or_default();
    for did in sources {
        assert!(actual_sources.contains(did), "source {did} must be registered");
    }
    assert_eq!(
        actual_sources.len(),
        sources.len(),
        "directory sources must match requested sources"
    );

    let mut find_res = one_rpc(h, wasm, "directory.find", json!({})).await;
    let run_id = find_res["result"]["run_id"].as_str().unwrap().to_string();
    if let Some(res_obj) = find_res.get_mut("result").and_then(Value::as_object_mut) {
        res_obj.remove("run_id");
    }
    (run_id, find_res)
}

/// Adds the sources, then runs `fan_out_one` on each build. Returns each
/// build's run id and merged response.
pub(crate) async fn fan_out(h: &Harness, sources: &[&str]) -> (String, String, Value, Value) {
    let (sw, _) = both_rpc(h, "directory.sources", json!({})).await;
    if let Some(list) = sw["result"]["sources"].as_array() {
        for s in list.iter().filter_map(|s| s["did"].as_str()) {
            if !sources.contains(&s) {
                both_rpc(h, "directory.remove-source", json!({ "did": s })).await;
            }
        }
    }
    for did in sources {
        both_rpc(h, "directory.add-source", json!({ "did": did })).await;
    }
    let (rw, mw) = fan_out_one(h, true, sources).await;
    let (rn, mn) = fan_out_one(h, false, sources).await;
    (rw, rn, mw, mn)
}

pub(crate) fn valid_quote_params(conv: &str, req_rec_id: &str) -> Value {
    let _ = conv;
    json!({ "enquiry_record_id": req_rec_id, "expires_in_secs": 3600, "terms": sample_quote_terms() })
}

pub(crate) async fn deliver_peer_card(
    h: &Harness,
    msg_id: &str,
    conv: &str,
    sender_did: &str,
    record_type: &str,
    version: u32,
    env_json: &str,
) {
    deliver_peer_card_with_disclosures(
        h,
        msg_id,
        conv,
        sender_did,
        record_type,
        version,
        env_json,
        &[],
    )
    .await;
}

pub(crate) fn peer_signed_request_with_identity(
    peer: &Identity,
    conv: &str,
    seq: u32,
    issued_at: u64,
) -> (String, String, String) {
    let peer_did = derive_did_key(&peer.public_key());
    let req_id = transaction::derive_enquiry_id(conv, &peer_did, seq).unwrap();
    let payload = json!({
        "enquiry_id": req_id,
        "conversation": conv,
        "sequence": seq,
        "categories": ["gardening"],
        "description": { "lang": "en", "text": "Prune apple tree" },
        "data_use_notice": transaction::DEFAULT_DATA_USE_NOTICE,
    });
    let draft = RecordDraft {
        version: transaction::ENQUIRY_VERSION,
        record_type: transaction::RECORD_ENQUIRY.to_string(),
        subject: req_id,
        payload,
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(draft, peer_did.clone(), None, issued_at).unwrap();
    let sig = z32::encode(&peer.sign(&bytes).to_bytes());
    env.attach_signature(sig).unwrap();
    let env_json = env.to_json().unwrap();
    let record_id = env.record_id().unwrap();
    (peer_did, record_id, env_json)
}

// ------------------------------------------------------------- pictures

pub(crate) fn segment(marker: u8, data: &[u8]) -> Vec<u8> {
    let len = u16::try_from(data.len() + 2).expect("a test segment fits");
    let mut out = vec![0xFF, marker];
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(data);
    out
}

/// A JPEG the walk accepts, padded to an exact size with scan data.
pub(crate) fn jpeg_of_size(width: u16, height: u16, size: usize) -> Vec<u8> {
    const FIXED: usize = 2 + 18 + 10 + 10 + 2;
    assert!(size >= FIXED, "a test JPEG needs at least {FIXED} bytes");
    let mut out = vec![0xFF, 0xD8];
    out.extend(segment(0xE0, b"JFIF\0\x01\x01\x00\x00\x01\x00\x01\x00\x00"));
    let mut sof = vec![8];
    sof.extend_from_slice(&height.to_be_bytes());
    sof.extend_from_slice(&width.to_be_bytes());
    sof.push(3);
    out.extend(segment(0xC0, &sof));
    out.extend(segment(0xDA, &[1, 1, 0, 0, 63, 0]));
    out.extend(std::iter::repeat_n(0x55, size - FIXED));
    out.extend([0xFF, 0xD9]);
    assert_eq!(out.len(), size);
    out
}

pub(crate) fn jpeg(width: u16, height: u16) -> Vec<u8> {
    jpeg_of_size(width, height, 2 + 18 + 10 + 10 + 8 + 2)
}

// --------------------------------------------------------------- uploads

/// Stores one upload part and answers its hash.
pub(crate) async fn part(h: &Harness, bytes: &[u8]) -> Value {
    let (w, n) = both_rpc(h, "intent.image-part", json!({ "data": encode_base64url(bytes) })).await;
    assert!(w["result"]["part_hash"].is_string(), "intent.image-part: {w}");
    assert_eq!(w, n, "intent.image-part parity");
    w["result"]["part_hash"].clone()
}

pub(crate) async fn put(h: &Harness, parts: Vec<Value>, thumb_part: Value) -> (Value, Value) {
    both_rpc(h, "intent.image-put", json!({ "parts": parts, "thumb_part": thumb_part })).await
}

pub(crate) async fn upload(h: &Harness, image: &[u8], thumb: &[u8]) -> (Value, Value) {
    let mut parts = Vec::new();
    for chunk in image.chunks(IMAGE_PART_BYTES) {
        parts.push(part(h, chunk).await);
    }
    let thumb_part = part(h, thumb).await;
    put(h, parts, thumb_part).await
}

/// An uploaded picture, ready to name in an offering.
pub(crate) async fn uploaded(h: &Harness, image: &[u8]) -> Value {
    let (w, n) = upload(h, image, &jpeg(2, 2)).await;
    assert!(w["result"]["hash"].is_string(), "intent.image-put: {w}");
    assert_eq!(w, n, "intent.image-put parity");
    w["result"].clone()
}

/// An image reference with the alt text and language an offering signs.
pub(crate) fn named(reference: &Value) -> Value {
    let mut image = reference.clone();
    image["alt"] = json!("A cotton kurta");
    image["lang"] = json!("en");
    image
}

/// Offering params that name `images`.
pub(crate) fn offering_with_images(slug: &str, images: Vec<Value>) -> Value {
    let mut params = full_offering_params(slug, "Cotton kurta");
    params["images"] = Value::Array(images);
    params
}
