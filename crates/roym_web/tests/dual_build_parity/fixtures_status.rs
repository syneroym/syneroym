// Fixture helpers land in S5 tests; keep them compiled until then.
#![allow(dead_code)]

//! Status-cache seeding, drive timing and canned remote authorities for the
//! dual-build parity scenarios.

use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex},
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use syneroym_data_db::host_store::{Mutation, QueryOptions, RecordWriteValue};
use syneroym_identity::{Identity, substrate::derive_did_key};
use syneroym_roym_core::{
    clock,
    membership::{
        self, MembershipCredentialPayload, MembershipEvidence, MembershipScope, RevocationPayload,
    },
    method::membership::{
        MemberStatusRow, MembershipChangesNext, MembershipChangesOutput, MembershipInfoOutput,
        StatusOutput,
    },
    record, services,
};
use syneroym_rpc::{JsonRpcRequest, NativeInvocation};
use syneroym_signed_record::{Envelope, RecordDraft};

use super::{
    fixtures::*, helpers::*, trust_fixtures::FIXTURE_CATEGORIES, trust_harness::inner_frame,
};

pub(crate) type SeedRows = Vec<(String, Vec<u8>)>;

pub(crate) async fn drive_wasm_timed(h: &Harness, exchange_service: &str) -> (Value, Duration) {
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
            &did_for_service(exchange_service),
            services::EXCHANGE.interface,
            &req,
            Some(caller()),
        )
        .await
        .expect("wasm exchange.drive");
    (unwrap_payload(raw), started.elapsed())
}

pub(crate) async fn drive_native_local(h: &Harness, exchange_service: &str) -> Value {
    let env_str = env("exchange.drive", json!({})).to_string();
    let svc = h.native.services.get(exchange_service).expect("native exchange");
    let raw = svc
        .dispatch(NativeInvocation {
            interface: services::EXCHANGE.interface.to_string(),
            method: "invoke".to_string(),
            params: json!([env_str]),
            caller: caller(),
        })
        .await
        .expect("native exchange.drive");
    unwrap_payload(raw.payload)
}

pub(crate) fn signed_membership_credential(
    key: &Identity,
    issuer_did: &str,
    member_did: &str,
    categories: &[&str],
    issued_at_secs: u64,
    expires_at_secs: u64,
) -> String {
    let payload = MembershipCredentialPayload {
        synorg_name: "Guild".to_string(),
        member_did: member_did.to_string(),
        scope: MembershipScope {
            categories: categories.iter().map(|c| c.to_string()).collect(),
            area: Vec::new(),
        },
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

pub(crate) fn signed_revocation(
    key: &Identity,
    issuer_did: &str,
    credential_record_id: &str,
    member_did: &str,
    reason: &str,
    issued_at_secs: u64,
) -> String {
    let payload = RevocationPayload {
        credential_record_id: credential_record_id.to_string(),
        member_did: member_did.to_string(),
        reason: reason.to_string(),
    };
    let draft = RecordDraft {
        version: membership::REVOCATION_VERSION,
        record_type: record::RECORD_REVOCATION.to_string(),
        subject: credential_record_id.to_string(),
        payload: serde_json::to_value(&payload).unwrap(),
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) =
        Envelope::unsigned(draft, issuer_did.to_string(), None, issued_at_secs).unwrap();
    env.attach_signature(z32::encode(&key.sign(&bytes).to_bytes())).unwrap();
    env.to_json().unwrap()
}

pub(crate) fn drive_credential(
    key: &Identity,
    issuer_did: &str,
    member_did: &str,
    issued_at_secs: u64,
    expires_at_secs: u64,
) -> String {
    signed_membership_credential(
        key,
        issuer_did,
        member_did,
        &["gardening"],
        issued_at_secs,
        expires_at_secs,
    )
}

pub(crate) fn drive_index_row(
    member_did: &str,
    intent_id: &str,
    record_id: &str,
    now: u64,
) -> Value {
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

pub(crate) fn drive_seed_rows(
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

pub(crate) async fn seed_service_rows(
    h: &Harness,
    wasm: bool,
    service: &str,
    collection: &str,
    rows: &[(String, Vec<u8>)],
) {
    let (storage, ks) =
        if wasm { (&h.wasm_storage, &h.wasm_ks) } else { (&h.native_storage, &h.native_ks) };
    let db = storage.open_service_db(&did_for_service(service), ks).await.unwrap();
    db.delete_many(collection, None, None).await.unwrap();
    let mutations: Vec<Mutation> = rows
        .iter()
        .map(|(id, payload)| {
            Mutation::Put(RecordWriteValue { id: id.clone(), payload: payload.clone() })
        })
        .collect();
    for chunk in mutations.chunks(200) {
        db.batch_mutate(collection, chunk, "seed", None).await.unwrap();
    }
}

pub(crate) async fn seed_drive_rows(
    h: &Harness,
    wasm: bool,
    exchange_service: &str,
    status_rows: &[(String, Vec<u8>)],
    index_rows: &[(String, Vec<u8>)],
) {
    seed_service_rows(h, wasm, "membership", "status", status_rows).await;
    seed_service_rows(h, wasm, exchange_service, "search_index", index_rows).await;
}

pub(crate) async fn service_row_count(
    h: &Harness,
    wasm: bool,
    service: &str,
    collection: &str,
) -> usize {
    service_row_count_where(h, wasm, service, collection, None).await
}

pub(crate) async fn service_row_count_where(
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

pub(crate) fn drive_cursor(state: &Value) -> Value {
    json!({
        "since_secs": state["since_secs"],
        "after_member": state["after_member"],
        "full_after_member": state["full_after_member"],
        "full_read_started_secs": state["full_read_started_secs"],
        "last_full_secs": state["last_full_secs"],
    })
}

pub(crate) fn full_read_done(state: &Value) -> bool {
    state["full_read_started_secs"].is_null() && !state["last_full_secs"].is_null()
}

pub(crate) fn status_cache_row_json(
    issuer_did: &str,
    member_did: &str,
    evidence: &MembershipEvidence,
    authority_updated_at_secs: u64,
    read_at_secs: u64,
) -> (String, Vec<u8>) {
    let key = format!("{issuer_did}|{member_did}");
    let row = json!({
        "issuer_did": issuer_did,
        "member_did": member_did,
        "evidence": evidence,
        "authority_updated_at_secs": authority_updated_at_secs,
        "read_at_secs": read_at_secs,
        "listed_windows_synced": true,
    });
    (key, serde_json::to_vec(&row).unwrap())
}

pub(crate) fn authority_state_row_json(
    issuer_did: &str,
    address: &str,
    since_secs: u64,
    last_ok_secs: Option<u64>,
    last_full_secs: Option<u64>,
    last_error: Option<&str>,
) -> (String, Vec<u8>) {
    let row = json!({
        "address": address,
        "since_secs": since_secs,
        "after_member": null,
        "full_after_member": null,
        "last_ok_secs": last_ok_secs,
        "last_error": last_error,
        "last_full_secs": last_full_secs,
        "pass_started_at": null,
        "full_read_started_secs": null,
    });
    (issuer_did.to_string(), serde_json::to_vec(&row).unwrap())
}

// --- canned remote authorities ---

struct CannedAuthorityFeed {
    members: Vec<MemberStatusRow>,
    error: Option<(i64, String, Option<Value>)>,
    info_issuer: Option<Option<String>>,
}

struct CannedAuthority {
    name: String,
    address: String,
    issuer_did: String,
    key_bytes: [u8; 32],
    feed: Mutex<CannedAuthorityFeed>,
}

static CANNED_AUTHORITIES: LazyLock<Mutex<HashMap<String, Arc<CannedAuthority>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// One canned authority registered in the test proxies by its address.
pub(crate) struct FixtureAuthority {
    inner: Arc<CannedAuthority>,
}

fn authority_key_bytes(slug: &str) -> [u8; 32] {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in slug.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    let mut out = [0u8; 32];
    for (i, chunk) in out.chunks_mut(8).enumerate() {
        let value = hash.rotate_left((i as u32) * 17) ^ (i as u64);
        chunk.copy_from_slice(&value.to_le_bytes());
    }
    out
}

impl FixtureAuthority {
    pub(crate) fn new(slug: &str) -> Self {
        let key_bytes = authority_key_bytes(slug);
        let identity = Identity::from_bytes(&key_bytes);
        let issuer_did = derive_did_key(&identity.public_key());
        let address = format!("did:key:zFixtureAuthority{slug}");
        let inner = Arc::new(CannedAuthority {
            name: format!("Fixture Guild {slug}"),
            address: address.clone(),
            issuer_did,
            key_bytes,
            feed: Mutex::new(CannedAuthorityFeed {
                members: Vec::new(),
                error: None,
                info_issuer: None,
            }),
        });
        CANNED_AUTHORITIES.lock().unwrap().insert(address, inner.clone());
        Self { inner }
    }

    pub(crate) fn address(&self) -> &str {
        &self.inner.address
    }

    pub(crate) fn issuer_did(&self) -> &str {
        &self.inner.issuer_did
    }

    pub(crate) fn identity(&self) -> Identity {
        Identity::from_bytes(&self.inner.key_bytes)
    }

    pub(crate) fn set_members(&self, members: Vec<MemberStatusRow>) {
        self.inner.feed.lock().unwrap().members = members;
    }

    pub(crate) fn set_feed_error(&self, code: i64, message: &str, data: Option<Value>) {
        self.inner.feed.lock().unwrap().error = Some((code, message.to_string(), data));
    }

    pub(crate) fn clear_feed_error(&self) {
        self.inner.feed.lock().unwrap().error = None;
    }

    pub(crate) fn set_info_issuer(&self, issuer: Option<&str>) {
        self.inner.feed.lock().unwrap().info_issuer = Some(issuer.map(str::to_string));
    }
}

pub(crate) fn canned_authority_response(target: &str, params: &Value) -> Option<Value> {
    let inner = CANNED_AUTHORITIES.lock().unwrap().get(target).cloned()?;
    let frame = inner_frame(params)?;
    let method = frame.get("method")?.as_str()?;
    let params = frame.get("params").cloned().unwrap_or(json!({}));
    let feed = inner.feed.lock().unwrap();
    if let Some((code, message, data)) = &feed.error {
        return Some(Value::String(
            json!({ "error": { "code": code, "message": message, "data": data } }).to_string(),
        ));
    }
    let result = match method {
        "membership.info" => {
            let info = MembershipInfoOutput {
                name: inner.name.clone(),
                rules: String::new(),
                area: Vec::new(),
                categories: FIXTURE_CATEGORIES.iter().map(|c| c.to_string()).collect(),
                support_contact: String::new(),
                dispute_path: String::new(),
                member_count: feed.members.len() as u64,
                issuer_did: match &feed.info_issuer {
                    Some(issuer) => issuer.clone(),
                    None => Some(inner.issuer_did.clone()),
                },
                signing_did: None,
                address: inner.address.clone(),
            };
            serde_json::to_value(&info).unwrap()
        }
        "membership.status" => {
            let member_did = params["member_did"].as_str().unwrap_or("").to_string();
            let evidence = feed
                .members
                .iter()
                .find(|row| row.member_did == member_did)
                .map(|row| row.evidence.clone())
                .unwrap_or_default();
            let out = StatusOutput {
                issuer_did: Some(inner.issuer_did.clone()),
                member_did,
                evidence,
                answered_at_secs: clock::now_secs(),
            };
            serde_json::to_value(&out).unwrap()
        }
        "membership.changes" => {
            let since_secs = params["since_secs"].as_u64().unwrap_or(0);
            let after_member = params["after_member"].as_str();
            let limit = params["limit"].as_u64().unwrap_or(100) as usize;
            let out = canned_changes_page(&inner, &feed.members, since_secs, after_member, limit);
            serde_json::to_value(&out).unwrap()
        }
        other => {
            return Some(Value::String(
                json!({ "error": { "code": -32601, "message": format!("no such method: {other}") } })
                    .to_string(),
            ));
        }
    };
    Some(Value::String(json!({ "result": result }).to_string()))
}

fn canned_changes_page(
    authority: &CannedAuthority,
    members: &[MemberStatusRow],
    since_secs: u64,
    after_member: Option<&str>,
    limit: usize,
) -> MembershipChangesOutput {
    let mut rows = members.to_vec();
    let (paged, next) = if since_secs == 0 {
        rows.sort_by(|a, b| a.member_did.cmp(&b.member_did));
        let start = match after_member {
            Some(after) => {
                rows.iter().position(|r| r.member_did.as_str() > after).unwrap_or(rows.len())
            }
            None => 0,
        };
        let end = (start + limit).min(rows.len());
        let page = rows[start..end].to_vec();
        let next = if end < rows.len() {
            page.last().map(|last| MembershipChangesNext {
                since_secs: 0,
                after_member: Some(last.member_did.clone()),
            })
        } else {
            None
        };
        (page, next)
    } else {
        rows.retain(|row| row.updated_at_secs >= since_secs);
        rows.sort_by(|a, b| {
            a.updated_at_secs.cmp(&b.updated_at_secs).then(a.member_did.cmp(&b.member_did))
        });
        let start = match after_member {
            Some(after) => rows
                .iter()
                .position(|r| (r.updated_at_secs, r.member_did.as_str()) > (since_secs, after))
                .unwrap_or(rows.len()),
            None => 0,
        };
        let end = (start + limit).min(rows.len());
        let page = rows[start..end].to_vec();
        let next = if end < rows.len() {
            page.last().map(|last| MembershipChangesNext {
                since_secs: last.updated_at_secs,
                after_member: Some(last.member_did.clone()),
            })
        } else {
            None
        };
        (page, next)
    };
    MembershipChangesOutput {
        issuer_did: authority.issuer_did.clone(),
        members: paged,
        next,
        reload: false,
        answered_at_secs: clock::now_secs(),
    }
}
