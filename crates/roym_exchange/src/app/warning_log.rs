//! Durable warning notes from user actions, reported by the next drive.

use syneroym_app_host::{AppDataLayer, AppHost};

use super::{NODE_STATE, ensure_coll, put_json};

const WARNINGS_KEY: &str = "warnings";
const MAX_WARNINGS: usize = 20;

pub(in crate::app) async fn record<H: AppHost>(host: &H, message: String) {
    if ensure_coll(host, NODE_STATE, &[]).await.is_err() {
        return;
    }
    let mut list: Vec<String> =
        match AppDataLayer::get(host, NODE_STATE.to_string(), WARNINGS_KEY.to_string()).await {
            Ok(Some(row)) => serde_json::from_slice(&row.payload).unwrap_or_default(),
            _ => Vec::new(),
        };
    if list.len() >= MAX_WARNINGS {
        list.remove(0);
    }
    list.push(message);
    let _ = put_json(host, NODE_STATE, WARNINGS_KEY, &list).await;
}

pub(in crate::app) async fn take<H: AppHost>(host: &H) -> Vec<String> {
    let row = match AppDataLayer::get(host, NODE_STATE.to_string(), WARNINGS_KEY.to_string()).await
    {
        Ok(Some(row)) => row,
        _ => return Vec::new(),
    };
    let list: Vec<String> = serde_json::from_slice(&row.payload).unwrap_or_default();
    let _ = AppDataLayer::delete(host, NODE_STATE.to_string(), WARNINGS_KEY.to_string()).await;
    list
}
