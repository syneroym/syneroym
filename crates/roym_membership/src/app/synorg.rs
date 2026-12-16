//! Authority settings and roster.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use syneroym_app_host::{AppDataLayer, AppHost, AppSigning};
use syneroym_roym_core::{
    admit, clock,
    envelope::Response,
    membership::MembershipVerdict,
    method::{NoParams, Reply, WireNoParams, membership::MembershipInfoOutput},
    paging,
};

use super::{MEMBERS, SETTINGS, SETTINGS_KEY, ensure_coll, get_json, issuer_did, put_json, status};
use crate::app;

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AuthoritySettingsInput {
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
}

impl AuthoritySettingsInput {
    pub(crate) fn into_settings(self) -> syneroym_roym_core::method::membership::AuthoritySettings {
        let Self { name, rules, area, categories, support_contact, dispute_path } = self;
        syneroym_roym_core::method::membership::AuthoritySettings {
            name,
            rules,
            area,
            categories,
            support_contact,
            dispute_path,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MemberAddInput {
    pub did: String,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct MemberListOutput {
    pub members: Vec<syneroym_roym_core::directory::Member>,
}

pub(in crate::app) async fn load_settings<H: AppHost>(
    host: &H,
) -> Result<Option<syneroym_roym_core::method::membership::AuthoritySettings>, String> {
    ensure_coll(host, SETTINGS, &[]).await?;
    get_json(host, SETTINGS, SETTINGS_KEY).await
}

pub(crate) async fn get_settings<H: AppHost>(
    host: &H,
    _input: NoParams,
) -> Reply<Option<syneroym_roym_core::method::membership::AuthoritySettings>> {
    load_settings(host).await.map_err(Response::internal_error)
}

pub(crate) async fn set_settings<H: AppHost>(
    host: &H,
    input: AuthoritySettingsInput,
) -> Reply<syneroym_roym_core::method::membership::AuthoritySettings> {
    let settings = input.into_settings();
    if let Err(e) = settings.validate() {
        return Err(Response::invalid_params(e.to_string()));
    }
    if let Err(e) = ensure_coll(host, SETTINGS, &[]).await {
        return Err(Response::internal_error(e));
    }
    if let Err(e) = put_json(host, SETTINGS, SETTINGS_KEY, &settings).await {
        return Err(Response::internal_error(e));
    }
    Ok(settings)
}

async fn member_count<H: AppHost>(host: &H) -> Result<u64, String> {
    ensure_coll(host, MEMBERS, &[]).await?;
    Ok(paging::count(host, MEMBERS, None).await? as u64)
}

pub(crate) async fn info<H: AppHost>(
    host: &H,
    _input: WireNoParams,
) -> Reply<Option<MembershipInfoOutput>> {
    let settings = match load_settings(host).await {
        Ok(s) => s,
        Err(e) => return Err(Response::internal_error(e)),
    };
    let Some(settings) = settings else {
        return Ok(None);
    };
    let count = match member_count(host).await {
        Ok(c) => c,
        Err(e) => return Err(Response::internal_error(e)),
    };
    let issuer = issuer_did(host).await;
    let signing_did = AppSigning::signing_identity(host).await.ok().map(|id| id.signing_did);
    let address = admit::service_id(host).await;
    Ok(Some(MembershipInfoOutput {
        name: settings.name,
        rules: settings.rules,
        area: settings.area,
        categories: settings.categories,
        support_contact: settings.support_contact,
        dispute_path: settings.dispute_path,
        member_count: count,
        issuer_did: issuer,
        signing_did,
        address,
    }))
}

pub(crate) async fn member_add<H: AppHost>(
    host: &H,
    input: MemberAddInput,
) -> Reply<syneroym_roym_core::directory::Member> {
    app::require_authority(host).await?;
    if input.did.is_empty() {
        return Err(Response::invalid_params("did is required"));
    }
    let did = input.did;
    let note = input.note.unwrap_or_default();
    if let Err(e) = ensure_coll(host, MEMBERS, &[]).await {
        return Err(Response::internal_error(e));
    }
    let member = syneroym_roym_core::directory::Member {
        did: did.clone(),
        note,
        added_at_secs: clock::now_secs(),
    };
    if let Err(e) = put_json(host, MEMBERS, &did, &member).await {
        return Err(Response::internal_error(e));
    }
    Ok(member)
}

pub(crate) async fn member_remove<H: AppHost>(
    host: &H,
    input: app::DidInput,
) -> Reply<app::RemovedOutput> {
    app::require_authority(host).await?;
    let did = input.did;
    if let Err(e) = ensure_coll(host, MEMBERS, &[]).await {
        return Err(Response::internal_error(e));
    }
    let now = clock::now_secs();
    let verdict = match status::own_verdict(host, &did, None, now).await {
        Ok(v) => v,
        Err(e) => return Err(Response::internal_error(e)),
    };
    if matches!(verdict, MembershipVerdict::Valid { .. } | MembershipVerdict::Suspended { .. }) {
        return Err(Response::invalid_params("revoke this member's credential first"));
    }
    let existed = AppDataLayer::get(host, MEMBERS.to_string(), did.clone())
        .await
        .map(|o| o.is_some())
        .unwrap_or(false);
    if existed && let Err(e) = AppDataLayer::delete(host, MEMBERS.to_string(), did).await {
        return Err(Response::internal_error(e.to_string()));
    }
    Ok(app::RemovedOutput { removed: existed })
}

pub(crate) async fn member_list<H: AppHost>(host: &H, _input: NoParams) -> Reply<MemberListOutput> {
    app::require_authority(host).await?;
    if let Err(e) = ensure_coll(host, MEMBERS, &[]).await {
        return Err(Response::internal_error(e));
    }
    let members: Vec<syneroym_roym_core::directory::Member> =
        match paging::query_all(host, MEMBERS, None).await {
            Ok(v) => v,
            Err(e) => return Err(Response::internal_error(e)),
        };
    Ok(MemberListOutput { members })
}
