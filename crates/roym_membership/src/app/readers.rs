//! The authority's reader list: exchanges allowed to read `membership.changes`.

#[cfg(test)]
mod tests;

use syneroym_app_host::{AppDataLayer, AppHost};
use syneroym_roym_core::{
    admit::{self, Caller},
    clock,
    envelope::Response,
    method::{
        NoParams, Reply,
        membership::{
            MAX_READER_LABEL_LEN, MAX_READERS, ReaderAddInput, ReaderListOutput, ReaderRemoveInput,
            ReaderRemoveOutput, ReaderRow,
        },
    },
    paging, person,
};

use super::{READERS, ensure_coll, get_json, put_json, require_authority};

/// True when this address is already on an authority's reader list. An
/// error reading the list is never an admission.
pub(in crate::app) async fn is_reader<H: AppHost>(host: &H, address: &str) -> bool {
    match ensure_coll(host, READERS, &[]).await {
        Ok(()) => get_json::<H, ReaderRow>(host, READERS, address).await.ok().flatten().is_some(),
        Err(_) => false,
    }
}

/// `membership.changes` admits a same-node caller and any verified exchange
/// on the reader list. Any other caller gets the same refusal `admit`
/// builds, before its params are parsed.
pub(in crate::app) async fn require_reader<H: AppHost>(host: &H, method: &str) -> Option<Response> {
    if method != "membership.changes" {
        return None;
    }
    match admit::caller(host).await {
        Caller::Internal => None,
        Caller::Verified(did) => {
            if is_reader(host, &did).await {
                None
            } else {
                admit::require_internal(host).await
            }
        }
        Caller::Anonymous => admit::require_internal(host).await,
    }
}

pub(crate) async fn list<H: AppHost>(host: &H, _input: NoParams) -> Reply<ReaderListOutput> {
    require_authority(host).await?;
    if let Err(e) = ensure_coll(host, READERS, &[]).await {
        return Err(Response::internal_error(e));
    }
    let mut readers: Vec<ReaderRow> = match paging::query_all(host, READERS, None).await {
        Ok(v) => v,
        Err(e) => return Err(Response::internal_error(e)),
    };
    readers.sort_by(|a, b| a.address.cmp(&b.address));
    Ok(ReaderListOutput { readers })
}

pub(crate) async fn add_reader<H: AppHost>(host: &H, input: ReaderAddInput) -> Reply<ReaderRow> {
    require_authority(host).await?;
    if !person::is_did_key_address(&input.address) {
        return Err(Response::invalid_params("address must be a did:key within the length limit"));
    }
    if input.label.len() > MAX_READER_LABEL_LEN {
        return Err(Response::invalid_params(format!(
            "reader label is over {MAX_READER_LABEL_LEN} bytes"
        )));
    }
    if let Err(e) = ensure_coll(host, READERS, &[]).await {
        return Err(Response::internal_error(e));
    }
    let now = clock::now_secs();
    match get_json::<H, ReaderRow>(host, READERS, &input.address).await {
        Ok(Some(mut row)) => {
            row.label = input.label;
            if let Err(e) = put_json(host, READERS, &row.address, &row).await {
                return Err(Response::internal_error(e));
            }
            Ok(row)
        }
        Ok(None) => {
            let count = match paging::count(host, READERS, None).await {
                Ok(n) => n,
                Err(e) => return Err(Response::internal_error(e)),
            };
            if count >= MAX_READERS {
                return Err(Response::invalid_params(format!(
                    "at most {MAX_READERS} readers are allowed"
                )));
            }
            let row = ReaderRow { address: input.address, label: input.label, added_at_secs: now };
            if let Err(e) = put_json(host, READERS, &row.address, &row).await {
                return Err(Response::internal_error(e));
            }
            Ok(row)
        }
        Err(e) => Err(Response::internal_error(e)),
    }
}

pub(crate) async fn remove_reader<H: AppHost>(
    host: &H,
    input: ReaderRemoveInput,
) -> Reply<ReaderRemoveOutput> {
    require_authority(host).await?;
    if !person::is_did_key_address(&input.address) {
        return Err(Response::invalid_params("address must be a did:key within the length limit"));
    }
    if let Err(e) = ensure_coll(host, READERS, &[]).await {
        return Err(Response::internal_error(e));
    }
    let existed = match get_json::<H, ReaderRow>(host, READERS, &input.address).await {
        Ok(v) => v.is_some(),
        Err(e) => return Err(Response::internal_error(e)),
    };
    if existed
        && let Err(e) = AppDataLayer::delete(host, READERS.to_string(), input.address.clone()).await
    {
        return Err(Response::internal_error(e.to_string()));
    }
    Ok(ReaderRemoveOutput { removed: existed })
}
