//! What a node does as the party to a deal: it sends its signed records to the
//! deal's home exchange and keeps each one until the exchange signs for it.
//! The other exchange's answers are never trusted without a check.

use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use syneroym_app_host::{AppHost, types::proxy::ProxyError};
use syneroym_roym_core::{
    admit, envelope::Response, intent::MAX_SHOP_ADDRESS_LEN, person, services,
};

use super::{client_sources, remote_call};

pub mod opinion_state;
pub mod read;
pub mod sends;
pub mod watches;

/// The longest agreement id that a method here takes.
const MAX_AGREEMENT_ID_BYTES: usize = 128;

/// A deal's home exchange is often this node, which is then asked in process.
pub(in crate::app) async fn is_this_node<H: AppHost>(host: &H, exchange: &str) -> bool {
    admit::service_id(host).await == exchange
}

fn check_address(exchange: &str) -> Result<(), Response> {
    if !person::is_did_key(exchange) || exchange.len() > MAX_SHOP_ADDRESS_LEN {
        return Err(Response::invalid_params("exchange must be a did:key within the length limit"));
    }
    Ok(())
}

fn check_agreement(agreement: &str) -> Result<(), Response> {
    if agreement.is_empty() || agreement.len() > MAX_AGREEMENT_ID_BYTES {
        return Err(Response::invalid_params("agreement must be an id within the length limit"));
    }
    Ok(())
}

fn internal(error: serde_json::Error) -> Response {
    Response::internal_error(error.to_string())
}

fn too_large() -> Response {
    Response::invalid_params("the exchange answered more than this method may")
        .with_data(json!({ "code": "evidence-answer-too-large" }))
}

/// One question to another node's exchange, with a limit on its answer and on
/// the time it may take.
///
/// It is tried once. A question that timed out and is asked again would hold
/// the person's call past the time that the host gives a guest, and they would
/// see an error of this node and not that the exchange is unreachable.
async fn ask<H: AppHost, O: DeserializeOwned>(
    host: &H,
    exchange: &str,
    method: &str,
    params: Value,
    cap: usize,
    timeout_ms: u32,
) -> Result<O, Response> {
    let frame = json!({ "method": method, "params": params }).to_string();
    let service = services::EXCHANGE;
    let raw = remote_call::call_remote(host, exchange, service, &frame, false, timeout_ms)
        .await
        .map_err(|e| unreachable(&e))?;
    if raw.len() > cap {
        return Err(too_large());
    }
    client_sources::remote_reply(&raw)
}

fn unreachable(error: &ProxyError) -> Response {
    let reason = remote_call::unreachable_reason(error);
    Response::internal_error(format!("the exchange could not be reached: {reason}"))
        .with_data(json!({ "code": "source-unreachable", "reason": reason }))
}
