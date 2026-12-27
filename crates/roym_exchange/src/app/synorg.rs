//! Exchange settings and public information.

mod authorities;
mod authority_views;
#[cfg(test)]
mod tests;

pub(crate) use authority_views::authority_states;
use serde::{Deserialize, Serialize};
use serde_json::json;
use syneroym_app_host::{AppHost, AppSigning};
use syneroym_roym_core::{
    admit,
    area::Area,
    clock,
    envelope::Response,
    exchange::MAX_HOPS,
    method::{
        NoParams, Reply, SiblingError, WireNoParams, call_sibling,
        exchange::{
            DEFAULT_STATUS_CACHE_SECS, ExchangeInfoOutput, ExchangeSettings, FriendRef,
            PublishingPolicy, friends,
        },
        membership::MembershipInfoOutput,
    },
    safety::PublicationLimits,
    services,
};

use super::{
    SETTINGS, SETTINGS_KEY, counts, ensure_coll, friends as friend_rows, get_json, issuer_did,
    publication_ops, put_json, status_cache,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ExchangeSettingsInput {
    pub name: String,
    #[serde(default)]
    pub rules: String,
    #[serde(default)]
    pub area: Vec<Area>,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub support_contact: String,
    #[serde(default)]
    pub dispute_path: String,
    pub retention_secs: u64,
    #[serde(default)]
    pub publication_limits: PublicationLimits,
    pub policy: PublishingPolicy,
    #[serde(default = "default_status_cache_secs")]
    pub status_cache_secs: u64,
    #[serde(default)]
    pub friends: Vec<FriendRef>,
    /// Absent keeps the stored value.
    #[serde(default)]
    pub max_hops: Option<u8>,
    /// Absent keeps the stored value.
    #[serde(default)]
    pub evidence_members_only: Option<bool>,
}

fn default_status_cache_secs() -> u64 {
    DEFAULT_STATUS_CACHE_SECS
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
            max_hops: self.max_hops.unwrap_or(MAX_HOPS),
            evidence_members_only: self.evidence_members_only.unwrap_or(false),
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

pub(crate) async fn set_settings<H: AppHost>(
    host: &H,
    input: ExchangeSettingsInput,
) -> Reply<ExchangeSettings> {
    let keeps_max_hops = input.max_hops.is_none();
    let keeps_members_only = input.evidence_members_only.is_none();
    let mut settings = input.into_settings();
    if let Some(issuer_did) = authorities::duplicate_issuer(&settings.policy) {
        return Err(Response::invalid_params(format!(
            "authority issuer '{issuer_did}' is listed twice"
        ))
        .with_data(json!({ "code": "duplicate-authority" })));
    }
    if let Some(fault) = friends::friend_list_fault(&settings.friends)
        && let Some(code) = fault.code()
    {
        return Err(Response::invalid_params(fault.message()).with_data(json!({ "code": code })));
    }
    if let Err(e) = settings.validate() {
        return Err(Response::invalid_params(e));
    }
    let own_address = admit::service_id(host).await;
    if settings.friends.iter().any(|friend| friend.address == own_address) {
        return Err(Response::invalid_params("an exchange may not be its own friend")
            .with_data(json!({ "code": "own-address" })));
    }
    let existing = match load_settings(host).await {
        Ok(v) => v,
        Err(e) => return Err(Response::internal_error(e)),
    };
    if let Some(old) = &existing {
        if keeps_max_hops {
            settings.max_hops = old.max_hops;
        }
        if keeps_members_only {
            settings.evidence_members_only = old.evidence_members_only;
        }
    }
    let own_issuer = issuer_did(host).await;
    authorities::check_policy_authorities(
        host,
        own_issuer.as_deref(),
        existing.as_ref().map(|old| &old.policy),
        &settings.policy,
    )
    .await?;
    if let Some(old) = &existing
        && let Err(e) = friend_rows::forget_removed(host, &old.friends, &settings.friends).await
    {
        return Err(Response::internal_error(e));
    }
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
) -> Reply<Option<ExchangeInfoOutput>> {
    let settings = match load_settings(host).await {
        Ok(Some(s)) => s,
        Ok(None) => {
            // Refusing would be indistinguishable from a network fault, which
            // is worse for the case this is actually about: someone adding an
            // address a friend gave them.
            return Ok(None);
        }
        Err(e) => return Err(Response::internal_error(e)),
    };
    // Best-effort: a retention prune that fails must not fail the probe a
    // stranger makes while deciding whether to trust this group.
    let _ = publication_ops::prune_expired_publications(host, settings.retention_secs).await;
    let issuer = issuer_did(host).await;
    let signing_did = AppSigning::signing_identity(host).await.ok().map(|id| id.signing_did);
    let address = admit::service_id(host).await;
    let states = match authority_views::load(host, &settings, clock::now_secs()).await {
        Ok(states) => states,
        Err(e) => return Err(Response::internal_error(e)),
    };
    let matching = counts::load(host).await.map_err(Response::internal_error)?;
    Ok(Some(ExchangeInfoOutput {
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
        address,
        authorities: authority_views::status_views(&states),
        matching,
        friends: settings.friends,
        evidence_members_only: settings.evidence_members_only,
    }))
}
