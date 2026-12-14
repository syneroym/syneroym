//! The obligation service: the only writer and keeper of EEP records on a
//! node.
//!
//! The issuer's node signs every version and stores it under a unique
//! `(eep_id, version)` row. A holder's node only stores copies and signs
//! acknowledgements. Every wire call is admitted to a verified caller and
//! counted in a per-caller slot before it does any work.

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    admit, clock,
    envelope::{Request, Response},
    services,
};

use crate::api;

/// The first version. Nothing stored is read by an older build: the service
/// is new, so a bundle of another version is refused rather than guessed.
pub const SCHEMA_VERSION: u32 = 1;

pub const EEP_NAME: &str = services::OBLIGATION.name;

pub async fn status<H: AppHost>(_host: &H) -> Result<String, String> {
    Ok(json!({
        "service": EEP_NAME,
        "schema_version": SCHEMA_VERSION,
    })
    .to_string())
}

pub async fn invoke<H: AppHost>(host: &H, req: Request) -> Response {
    let caller = match admit::admit(host, api::WIRE_REACHABLE, &req.method).await {
        Ok(caller) => caller,
        Err(resp) => return resp,
    };
    let is_wire = api::WIRE_REACHABLE.iter().any(|(name, _)| *name == req.method);
    if !is_wire {
        return match api::dispatch(host, &req).await {
            Some(resp) => resp,
            None => Response::method_not_found(&req.method),
        };
    }

    // Every wire call is counted in its caller's slot before it does any
    // work, and a request over the size limit is refused before it is read.
    if let admit::Caller::Verified(did) = &caller
        && let Err(resp) = limits::take_slot(host, did, clock::now_secs()).await
    {
        return resp;
    }
    if let Ok(serialized) = serde_json::to_string(&req)
        && let Err(resp) = wire::check_request_size(&serialized)
    {
        return resp;
    }
    match api::dispatch(host, &req).await {
        Some(resp) => resp,
        None => Response::method_not_found(&req.method),
    }
}

/// Every refusal of this service is a domain code in a `-32602` response,
/// the form every Roym service uses: the code is the whole message.
pub(crate) fn refused(code: &str) -> Response {
    Response::invalid_params(code)
}

/// A method this build has not built yet. It stays in the table, so an older
/// peer learns that the method exists and this node cannot answer it.
pub(crate) fn not_built() -> Response {
    Response::invalid_params("not-built")
}

pub(crate) mod backup;
pub(crate) mod catch_up;
pub(crate) mod claim;
pub(crate) mod demand;
pub(crate) mod drive;
pub(crate) mod evidence;
pub(crate) mod issue;
pub(crate) mod limits;
pub(crate) mod receive;
pub(crate) mod records;
pub(crate) mod resolve;
pub(crate) mod split;
pub(crate) mod store;
pub(crate) mod verify;
pub(crate) mod views;
pub(crate) mod wire;
pub(crate) mod wire_request;

#[cfg(test)]
pub(crate) mod tests;
