//! `inbox.set-allowed` and the allow-list read used by `inbox.notify`.

use serde::{Deserialize, Serialize};
use syneroym_app_host::{AppDataLayer, AppHost, types::data_layer::DataLayerError};
use syneroym_roym_core::{
    envelope::Response,
    intent::MAX_SHOP_ADDRESS_LEN,
    method::{
        NoParams, Reply,
        inbox::{AddressOutput, MAX_ALLOWED_EXCHANGES, OkOutput, SetAllowedInput},
    },
    person, store,
};

use super::{ALLOWED, ensure_allowed, refused};

const ALLOWED_KEY: &str = "list";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct AllowedRow {
    exchanges: Vec<String>,
}

/// Reads the allowed exchanges. A missing collection is an empty list, so a
/// stranger's notification check never runs a schema write.
pub(crate) async fn load<H: AppHost>(host: &H) -> Result<Vec<String>, String> {
    match AppDataLayer::get(host, ALLOWED.to_string(), ALLOWED_KEY.to_string()).await {
        Ok(Some(row)) => serde_json::from_slice::<AllowedRow>(&row.payload)
            .map(|row| row.exchanges)
            .map_err(|e| e.to_string()),
        Ok(None) | Err(DataLayerError::CollectionNotFound) => Ok(Vec::new()),
        Err(e) => Err(e.to_string()),
    }
}

pub(crate) async fn is_allowed<H: AppHost>(host: &H, caller: &str) -> Result<bool, String> {
    Ok(load(host).await?.iter().any(|entry| entry == caller))
}

pub(crate) async fn address<H: AppHost>(host: &H, _: NoParams) -> Reply<AddressOutput> {
    Ok(AddressOutput { address: syneroym_roym_core::admit::service_id(host).await })
}

pub(crate) async fn set_allowed<H: AppHost>(host: &H, input: SetAllowedInput) -> Reply<OkOutput> {
    if input.exchanges.len() > MAX_ALLOWED_EXCHANGES {
        return Err(refused("too-many-exchanges"));
    }
    let mut exchanges: Vec<String> = Vec::with_capacity(input.exchanges.len());
    for address in input.exchanges {
        if !person::is_did_key(&address) || address.len() > MAX_SHOP_ADDRESS_LEN {
            return Err(Response::invalid_params(
                "an allowed exchange must be a did:key within the length limit",
            ));
        }
        if !exchanges.contains(&address) {
            exchanges.push(address);
        }
    }
    exchanges.sort();
    ensure_allowed(host).await.map_err(Response::internal_error)?;
    store::put_json(host, ALLOWED, ALLOWED_KEY, &AllowedRow { exchanges })
        .await
        .map_err(Response::internal_error)?;
    Ok(OkOutput {})
}

#[cfg(test)]
mod tests;
