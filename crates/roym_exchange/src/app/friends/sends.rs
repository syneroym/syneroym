//! The calls this exchange keeps for its friends, one row each.

use serde_json::json;
use syneroym_app_host::{AppDataLayer, AppHost, types::data_layer::IndexType};

use crate::app::{FRIEND_SENDS, ensure_coll, idx};

pub(in crate::app) async fn ensure_sends<H: AppHost>(host: &H) -> Result<(), String> {
    ensure_coll(
        host,
        FRIEND_SENDS,
        &[
            idx("friend", IndexType::String),
            idx("kind", IndexType::String),
            idx("state", IndexType::String),
            idx("intent_id", IndexType::String),
            idx("not_before_secs", IndexType::Numeric),
            idx("keep_until_secs", IndexType::Numeric),
        ],
    )
    .await
}

/// Deletes the match rows for `friend`: all of them, or only those still
/// waiting for one of its wants.
pub(in crate::app) async fn delete_matches<H: AppHost>(
    host: &H,
    friend: &str,
    waiting_for: Option<&str>,
) -> Result<(), String> {
    ensure_sends(host).await?;
    let mut clauses = vec![json!({ "friend": friend }), json!({ "kind": "match" })];
    if let Some(intent_id) = waiting_for {
        clauses.push(json!({ "intent_id": intent_id }));
        clauses.push(json!({ "state": "waiting" }));
    }
    let filter = json!({ "$and": clauses }).to_string();
    AppDataLayer::delete_many(host, FRIEND_SENDS.to_string(), filter)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}
