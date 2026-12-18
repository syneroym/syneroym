//! Reads and edits of the stored per-authority feed state, on both builds.

use serde_json::{Value, json};
use syneroym_data_db::host_store::RecordWriteValue;

use super::helpers::*;

/// Moves an authority's state times back, on both builds, as if the
/// exchange had last read it that many seconds ago.
pub(crate) async fn age_authority_state(h: &Harness, issuer_did: &str, secs: u64) {
    edit_authority_state(h, issuer_did, |row| {
        for field in ["last_ok_secs", "last_full_secs", "first_seen_secs", "last_error_secs"] {
            if let Some(at) = row[field].as_u64() {
                row[field] = json!(at.saturating_sub(secs));
            }
        }
    })
    .await;
}

/// Edits the primary exchange's stored state for an authority, on both
/// builds.
async fn edit_authority_state(h: &Harness, issuer_did: &str, edit: impl Fn(&mut Value)) {
    for wasm in [true, false] {
        let (storage, ks) =
            if wasm { (&h.wasm_storage, &h.wasm_ks) } else { (&h.native_storage, &h.native_ks) };
        let db = storage.open_service_db(&did_for_service("exchange"), ks).await.unwrap();
        let read = db.get("authority_state", issuer_did, None).await.unwrap();
        let stored = read.value.unwrap_or_else(|| panic!("wasm={wasm}: no state for {issuer_did}"));
        let mut row: Value = serde_json::from_slice(&stored.payload).unwrap();
        edit(&mut row);
        let write = RecordWriteValue {
            id: issuer_did.to_string(),
            payload: serde_json::to_vec(&row).unwrap(),
        };
        db.put("authority_state", &write, "seed", None).await.unwrap();
    }
}

/// One authority's stored state on a build, or `Null`.
pub(crate) async fn authority_state_of(h: &Harness, wasm: bool, issuer_did: &str) -> Value {
    authority_state_at(h, wasm, "exchange", issuer_did).await
}

/// The same for any exchange instance, such as `exchange2`.
pub(crate) async fn authority_state_at(
    h: &Harness,
    wasm: bool,
    service: &str,
    issuer_did: &str,
) -> Value {
    let (storage, ks) =
        if wasm { (&h.wasm_storage, &h.wasm_ks) } else { (&h.native_storage, &h.native_ks) };
    let db = storage.open_service_db(&did_for_service(service), ks).await.unwrap();
    let read = db.get("authority_state", issuer_did, None).await.unwrap();
    read.value.map_or(Value::Null, |stored| serde_json::from_slice(&stored.payload).unwrap())
}

/// Sets one field of the primary exchange's stored state for an authority.
pub(crate) async fn set_authority_state_field(
    h: &Harness,
    issuer_did: &str,
    field: &str,
    value: Value,
) {
    edit_authority_state(h, issuer_did, |row| row[field] = value.clone()).await;
}
