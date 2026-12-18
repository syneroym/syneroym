//! Checks on the authorities in a publishing policy before settings are saved.

#[cfg(test)]
mod tests;

use serde_json::json;
use syneroym_app_host::{
    AppHost,
    types::proxy::{CallRequest, CallTarget},
};
use syneroym_roym_core::{
    envelope::Response,
    exchange::MAX_FEED_ANSWER_BYTES,
    method::{
        exchange::{AuthorityRef, PublishingPolicy},
        membership::MembershipInfoOutput,
    },
};

use super::own_membership_info;
use crate::app::status_cache::batch::{
    AnswerError, CallFailure, call_many, membership_call, parse_membership_answer,
};

fn unreachable(address: &str, reason: &str) -> Response {
    Response::invalid_params(format!("authority {address} could not be reached: {reason}"))
        .with_data(json!({
            "code": "authority-unreachable",
            "address": address,
            "reason": reason,
        }))
}

fn issuer_mismatch(address: &str) -> Response {
    Response::invalid_params(format!("authority {address} named another issuer did"))
        .with_data(json!({ "code": "issuer-mismatch", "address": address }))
}

fn not_own_authority() -> Response {
    Response::invalid_params("an authority of your own identity must run on this node")
        .with_data(json!({ "code": "not-own-authority" }))
}

pub(super) fn duplicate_issuer(policy: &PublishingPolicy) -> Option<&str> {
    for (index, authority) in policy.authorities.iter().enumerate() {
        if policy.authorities[..index].iter().any(|b| b.issuer_did == authority.issuer_did) {
            return Some(authority.issuer_did.as_str());
        }
    }
    None
}

async fn check_own_authorities<H: AppHost>(
    host: &H,
    own_authorities: &[&AuthorityRef],
) -> Result<(), Response> {
    if own_authorities.is_empty() {
        return Ok(());
    }
    let own = own_membership_info(host).await?;
    let Some(info) = own else {
        return Err(not_own_authority());
    };
    for authority in own_authorities {
        let matches = info.issuer_did.as_deref() == Some(authority.issuer_did.as_str())
            && !info.address.is_empty()
            && info.address == authority.address;
        if !matches {
            return Err(not_own_authority());
        }
    }
    Ok(())
}

fn changed_remote(
    policy: &PublishingPolicy,
    own_issuer: Option<&str>,
    existing: Option<&PublishingPolicy>,
) -> Vec<AuthorityRef> {
    policy
        .authorities
        .iter()
        .filter(|authority| own_issuer != Some(authority.issuer_did.as_str()))
        .filter(|authority| {
            !existing.is_some_and(|old| {
                old.authorities
                    .iter()
                    .any(|b| b.address == authority.address && b.issuer_did == authority.issuer_did)
            })
        })
        .cloned()
        .collect()
}

fn parsed_info(raw: &str, address: &str) -> Result<Option<MembershipInfoOutput>, Response> {
    match parse_membership_answer::<Option<MembershipInfoOutput>>(raw, MAX_FEED_ANSWER_BYTES) {
        Ok(info) => Ok(info),
        Err(AnswerError::TooLarge | AnswerError::BadAnswer | AnswerError::NotAReader)
        | Err(AnswerError::NoAuthority) => Err(unreachable(address, "unreachable")),
    }
}

pub(super) async fn check_policy_authorities<H: AppHost>(
    host: &H,
    own_issuer: Option<&str>,
    existing: Option<&PublishingPolicy>,
    policy: &PublishingPolicy,
) -> Result<(), Response> {
    let own_authorities: Vec<&AuthorityRef> = policy
        .authorities
        .iter()
        .filter(|authority| own_issuer == Some(authority.issuer_did.as_str()))
        .collect();
    check_own_authorities(host, &own_authorities).await?;

    let remote = changed_remote(policy, own_issuer, existing);
    if remote.is_empty() {
        return Ok(());
    }
    let calls: Vec<CallRequest> = remote
        .iter()
        .map(|authority| {
            membership_call(
                CallTarget::Service(authority.address.clone()),
                "membership.info",
                json!({}),
            )
        })
        .collect();
    let results = call_many(host, calls).await;
    for (authority, result) in remote.iter().zip(results) {
        match result {
            Err(CallFailure::Answer(_)) => {
                return Err(unreachable(&authority.address, "unreachable"));
            }
            Err(CallFailure::BatchBusy) => {
                return Err(unreachable(&authority.address, "busy"));
            }
            Err(CallFailure::BatchTooMany) => {
                return Err(unreachable(&authority.address, "too-many"));
            }
            Ok(raw) => {
                let info = parsed_info(&raw, &authority.address)?;
                let Some(info) = info else {
                    return Err(unreachable(&authority.address, "unreachable"));
                };
                if info.issuer_did.as_deref() != Some(authority.issuer_did.as_str()) {
                    return Err(issuer_mismatch(&authority.address));
                }
            }
        }
    }
    Ok(())
}
