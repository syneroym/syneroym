//! Client half: the person's trusted membership authorities.

use serde_json::json;
use syneroym_app_host::{AppDataLayer, AppHost};
use syneroym_roym_core::{
    envelope::Response,
    exchange::{DEFAULT_SOURCE_TIMEOUT_MS, MAX_TRUSTED_AUTHORITIES},
    intent::MAX_SHOP_ADDRESS_LEN,
    method::{
        NoParams, Reply,
        membership::MembershipInfoOutput,
        trust::{
            TrustAddInput, TrustAddOutput, TrustListOutput, TrustProbeInput, TrustProbeOutput,
            TrustRemoveInput, TrustRemoveOutput, TrustedAuthority,
        },
    },
    paging, person, services,
};
use syneroym_roym_federated_query::TrustedIssuer;

use super::{
    TRUSTED_AUTHORITIES, client_sources::remote_reply, ensure_coll, get_json, put_json, remote_call,
};

pub(crate) async fn list<H: AppHost>(host: &H, _input: NoParams) -> Reply<TrustListOutput> {
    if let Err(e) = ensure_coll(host, TRUSTED_AUTHORITIES, &[]).await {
        return Err(Response::internal_error(e));
    }
    let mut authorities: Vec<TrustedAuthority> =
        match paging::query_all(host, TRUSTED_AUTHORITIES, None).await {
            Ok(v) => v,
            Err(e) => return Err(Response::internal_error(e)),
        };
    authorities.sort_by(|a, b| a.issuer_did.cmp(&b.issuer_did));
    Ok(TrustListOutput { authorities })
}

async fn probe_authority<H: AppHost>(
    host: &H,
    address: &str,
) -> Result<TrustedAuthority, Response> {
    let frame = json!({ "method": "membership.info", "params": {} }).to_string();
    let raw = remote_call::call_remote(
        host,
        address,
        services::MEMBERSHIP,
        &frame,
        true,
        DEFAULT_SOURCE_TIMEOUT_MS,
    )
    .await
    .map_err(|e| Response::invalid_params(format!("the authority could not be reached: {e:?}")))?;
    let info = remote_reply::<Option<MembershipInfoOutput>>(&raw)?;
    let Some(info) = info else {
        return Err(Response::invalid_params("this address runs no membership authority"));
    };
    let Some(issuer_did) = info.issuer_did else {
        return Err(Response::invalid_params("this authority reports no issuer DID"));
    };
    Ok(TrustedAuthority { issuer_did, address: address.to_string(), name: info.name })
}

fn validate_address(address: &str) -> Result<(), Response> {
    if !person::is_did_key_address(address) {
        return Err(Response::invalid_params("address must be a did:key within the length limit"));
    }
    Ok(())
}

pub(crate) async fn probe<H: AppHost>(host: &H, input: TrustProbeInput) -> Reply<TrustProbeOutput> {
    validate_address(&input.address)?;
    let authority = probe_authority(host, &input.address).await?;
    Ok(TrustProbeOutput { authority })
}

pub(crate) async fn add<H: AppHost>(host: &H, input: TrustAddInput) -> Reply<TrustAddOutput> {
    let address = input.address;
    let expected_issuer = input.issuer_did;
    validate_address(&address)?;
    if expected_issuer.is_empty()
        || expected_issuer.len() > MAX_SHOP_ADDRESS_LEN
        || !person::is_did_key(&expected_issuer)
    {
        return Err(Response::invalid_params(
            "issuer_did must be a did:key within the length limit",
        ));
    }
    if let Err(e) = ensure_coll(host, TRUSTED_AUTHORITIES, &[]).await {
        return Err(Response::internal_error(e));
    }
    let authority = probe_authority(host, &address).await?;
    if authority.issuer_did != expected_issuer {
        return Err(Response::invalid_params("the authority named another issuer did")
            .with_data(json!({ "code": "issuer-mismatch" })));
    }
    let existing =
        match get_json::<H, TrustedAuthority>(host, TRUSTED_AUTHORITIES, &authority.issuer_did)
            .await
        {
            Ok(v) => v,
            Err(e) => return Err(Response::internal_error(e)),
        };
    if let Some(existing) = &existing {
        if existing.address != address {
            return Err(Response::invalid_params(
                "this issuer is already trusted at another address",
            )
            .with_data(json!({ "code": "issuer-already-trusted" })));
        }
    } else {
        let count = match paging::count(host, TRUSTED_AUTHORITIES, None).await {
            Ok(n) => n,
            Err(e) => return Err(Response::internal_error(e)),
        };
        if count >= MAX_TRUSTED_AUTHORITIES {
            return Err(Response::invalid_params(format!(
                "at most {MAX_TRUSTED_AUTHORITIES} authorities may be trusted"
            )));
        }
    }
    if let Err(e) = put_json(host, TRUSTED_AUTHORITIES, &authority.issuer_did, &authority).await {
        return Err(Response::internal_error(e));
    }
    Ok(TrustAddOutput { authority })
}

pub(crate) async fn remove<H: AppHost>(
    host: &H,
    input: TrustRemoveInput,
) -> Reply<TrustRemoveOutput> {
    let issuer_did = input.issuer_did;
    if issuer_did.is_empty() {
        return Err(Response::invalid_params("issuer_did is required"));
    }
    if let Err(e) = ensure_coll(host, TRUSTED_AUTHORITIES, &[]).await {
        return Err(Response::internal_error(e));
    }
    let existed = AppDataLayer::get(host, TRUSTED_AUTHORITIES.to_string(), issuer_did.clone())
        .await
        .map(|o| o.is_some())
        .unwrap_or(false);
    if existed
        && let Err(e) =
            AppDataLayer::delete(host, TRUSTED_AUTHORITIES.to_string(), issuer_did).await
    {
        return Err(Response::internal_error(e.to_string()));
    }
    Ok(TrustRemoveOutput { removed: existed })
}

pub(crate) async fn load_trusted_issuers<H: AppHost>(
    host: &H,
) -> Result<Vec<TrustedIssuer>, String> {
    ensure_coll(host, TRUSTED_AUTHORITIES, &[]).await?;
    let authorities: Vec<TrustedAuthority> =
        paging::query_all(host, TRUSTED_AUTHORITIES, None).await?;
    let mut out: Vec<TrustedIssuer> = authorities
        .into_iter()
        .map(|a| TrustedIssuer { issuer_did: a.issuer_did, label: a.name })
        .collect();
    out.sort_by(|a, b| a.issuer_did.cmp(&b.issuer_did));
    Ok(out)
}
