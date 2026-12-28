//! The signed history of enquiries, quotes and EEPs in a backup: what the
//! export takes, and what the import verifies before it stores it.

use std::collections::HashMap;

use serde_json::{Value, json};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{envelope::Response, paging, transaction};

use super::{ImportedQuote, QuotesByRecordId, cards};
use crate::app::put_bytes;

/// A history collection's rows as section documents. History rows hold
/// the raw envelope text, not JSON, so they are wrapped as
/// `{ "envelope": .. }` rather than parsed.
pub(super) async fn collect_history<H: AppHost>(
    host: &H,
    collection: &str,
) -> Result<Vec<Value>, String> {
    paging::filter_map(host, collection, None, |row| {
        let env_str = String::from_utf8_lossy(&row.payload).into_owned();
        Some(json!({ "id": row.id, "payload": { "envelope": env_str } }))
    })
    .await
}

pub(crate) async fn import_history_section<H: AppHost>(
    host: &H,
    collection: &str,
    kind: &str,
    rows: Vec<Value>,
    imported_history: &mut HashMap<String, (String, String)>,
    now: u64,
) -> Result<(), Response> {
    for r in rows {
        let row_id = r.get("id").and_then(Value::as_str).unwrap_or("");
        let payload = r.get("payload").cloned().unwrap_or(Value::Null);
        let env_str = match payload.get("envelope").and_then(Value::as_str) {
            Some(s) => s,
            None => {
                return Err(Response::invalid_params(format!(
                    "{kind}_history '{row_id}': missing envelope"
                )));
            }
        };

        let (verified, reason, rec_id) = match kind {
            "enquiry" => {
                let v = transaction::verify_enquiry(env_str, now);
                (v.verified, v.reason, v.record_id)
            }
            "quote" => {
                let v = transaction::verify_quote(env_str, now);
                (v.verified, v.reason, v.record_id)
            }
            "eep" => cards::history_verdict(env_str, now),
            _ => (false, Some("unknown kind".to_string()), None),
        };

        if !verified {
            return Err(Response::invalid_params(format!(
                "{kind}_history '{row_id}' does not verify: {}",
                reason.as_deref().unwrap_or("unknown")
            )));
        }
        if rec_id.as_deref() != Some(row_id) {
            return Err(Response::invalid_params(format!(
                "{kind}_history id '{row_id}' does not match envelope record_id '{:?}'",
                rec_id
            )));
        }

        if let Err(e) = put_bytes(host, collection, row_id, env_str.as_bytes()).await {
            return Err(Response::internal_error(e));
        }
        imported_history.insert(row_id.to_string(), (kind.to_string(), env_str.to_string()));
    }
    Ok(())
}

pub(super) fn index_quote_history_rows(
    quote_hist_rows: &[Value],
    quotes_by_record_id: &mut QuotesByRecordId,
    now: u64,
) {
    for r in quote_hist_rows {
        let row_id = r.get("id").and_then(Value::as_str).unwrap_or("");
        if row_id.is_empty() || quotes_by_record_id.contains_key(row_id) {
            continue;
        }
        let payload = r.get("payload");
        let env_str = match payload.and_then(|p| p.get("envelope")).and_then(Value::as_str) {
            Some(s) => s,
            None => continue,
        };
        let v = transaction::verify_quote(env_str, now);
        if v.verified
            && let Some(p) = v.payload
            && let Some(issuer) = v.issuer
        {
            quotes_by_record_id
                .insert(row_id.to_string(), ImportedQuote { quote_author_did: issuer, payload: p });
        }
    }
}

pub(super) fn index_enquiry_history_rows(
    enq_hist_rows: &[Value],
    enquiries_by_record_id: &mut HashMap<String, String>,
    now: u64,
) {
    for r in enq_hist_rows {
        let row_id = r.get("id").and_then(Value::as_str).unwrap_or("");
        if row_id.is_empty() || enquiries_by_record_id.contains_key(row_id) {
            continue;
        }
        let payload = r.get("payload");
        let env_str = match payload.and_then(|p| p.get("envelope")).and_then(Value::as_str) {
            Some(s) => s,
            None => continue,
        };
        let v = transaction::verify_enquiry(env_str, now);
        if v.verified
            && let Some(p) = v.payload
        {
            enquiries_by_record_id.insert(row_id.to_string(), p.enquiry_id);
        }
    }
}
