//! Exchange settings and public information.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use syneroym_app_host::{AppHost, AppSigning};
use syneroym_roym_core::{
    envelope::Response,
    method::{
        NoParams, Reply, SiblingError, WireNoParams, call_sibling,
        directory::{DirectoryInfoOutput, ExchangeSettings},
        membership::MembershipInfoOutput,
    },
    services,
};

use super::{
    SETTINGS, SETTINGS_KEY, ensure_coll, get_json, issuer_did, publication_ops, put_json,
    status_cache,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ExchangeSettingsInput {
    pub name: String,
    #[serde(default)]
    pub rules: String,
    #[serde(default)]
    pub area: Vec<syneroym_roym_core::area::Area>,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub support_contact: String,
    #[serde(default)]
    pub dispute_path: String,
    pub retention_secs: u64,
    #[serde(default)]
    pub publication_limits: syneroym_roym_core::safety::PublicationLimits,
    pub policy: syneroym_roym_core::method::directory::PublishingPolicy,
    #[serde(default = "default_status_cache_secs")]
    pub status_cache_secs: u64,
    #[serde(default)]
    pub friends: Vec<syneroym_roym_core::method::directory::FriendRef>,
}

fn default_status_cache_secs() -> u64 {
    syneroym_roym_core::method::directory::DEFAULT_STATUS_CACHE_SECS
}

impl ExchangeSettingsInput {
    pub(crate) fn into_settings(self) -> ExchangeSettings {
        ExchangeSettings {
            name: self.name,
            rules: self.rules,
            area: self.area,
            categories: self.categories,
            support_contact: self.support_contact,
            dispute_path: self.dispute_path,
            retention_secs: self.retention_secs,
            publication_limits: self.publication_limits,
            policy: self.policy,
            status_cache_secs: self.status_cache_secs,
            friends: self.friends,
        }
    }
}

pub(in crate::app) async fn load_settings<H: AppHost>(
    host: &H,
) -> Result<Option<ExchangeSettings>, String> {
    ensure_coll(host, SETTINGS, &[]).await?;
    get_json(host, SETTINGS, SETTINGS_KEY).await
}

pub(crate) async fn get_settings<H: AppHost>(
    host: &H,
    _input: NoParams,
) -> Reply<Option<ExchangeSettings>> {
    load_settings(host).await.map_err(Response::internal_error)
}

async fn own_membership_info<H: AppHost>(host: &H) -> Reply<Option<MembershipInfoOutput>> {
    match call_sibling::<_, WireNoParams, Option<MembershipInfoOutput>>(
        host,
        services::MEMBERSHIP,
        "membership.info",
        &WireNoParams {},
    )
    .await
    {
        Ok(info) => Ok(info),
        Err(SiblingError::Refused(e)) => Err(Response { result: None, error: Some(e) }),
        Err(SiblingError::Transport(e) | SiblingError::BadReply(e)) => {
            Err(Response::internal_error(e))
        }
    }
}

fn authority_not_supported() -> Response {
    Response::invalid_params("this authority is not the node's own membership authority")
        .with_data(serde_json::json!({ "code": "authority-not-supported" }))
}

pub(crate) async fn set_settings<H: AppHost>(
    host: &H,
    input: ExchangeSettingsInput,
) -> Reply<ExchangeSettings> {
    let settings = input.into_settings();
    if let Err(e) = settings.validate() {
        return Err(Response::invalid_params(e));
    }
    if !settings.policy.authorities.is_empty() {
        let own = match own_membership_info(host).await {
            Ok(own) => own,
            Err(resp) => return Err(resp),
        };
        for authority in &settings.policy.authorities {
            let matches = own.as_ref().is_some_and(|info| {
                info.issuer_did.as_deref() == Some(authority.issuer_did.as_str())
                    && !info.address.is_empty()
                    && info.address == authority.address
            });
            if !matches {
                return Err(authority_not_supported());
            }
        }
    }
    let existing = match load_settings(host).await {
        Ok(v) => v,
        Err(e) => return Err(Response::internal_error(e)),
    };
    if let Err(e) = put_json(host, SETTINGS, SETTINGS_KEY, &settings).await {
        return Err(Response::internal_error(e));
    }
    if existing.is_some_and(|old| old.policy != settings.policy)
        && let Err(e) = status_cache::mark_policy_rewrite(host).await
    {
        return Err(Response::internal_error(e));
    }
    Ok(settings)
}

pub(crate) async fn info<H: AppHost>(
    host: &H,
    _input: WireNoParams,
) -> Reply<Option<DirectoryInfoOutput>> {
    let settings = match load_settings(host).await {
        Ok(Some(s)) => s,
        Ok(None) => return Ok(None),
        Err(e) => return Err(Response::internal_error(e)),
    };
    let _ = publication_ops::prune_expired_publications(host, settings.retention_secs).await;
    let issuer = issuer_did(host).await;
    let signing_did = AppSigning::signing_identity(host).await.ok().map(|id| id.signing_did);
    Ok(Some(DirectoryInfoOutput {
        name: settings.name,
        rules: settings.rules,
        area: settings.area,
        categories: settings.categories,
        support_contact: settings.support_contact,
        dispute_path: settings.dispute_path,
        retention_secs: settings.retention_secs,
        policy: settings.policy,
        status_cache_secs: settings.status_cache_secs,
        issuer_did: issuer,
        signing_did,
    }))
}
