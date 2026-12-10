//! `eep.get` and `eep.list`: the wallet's reads.
//!
//! The list reads no anchor: each row carries the revocation status the
//! verification that admitted it gave, so opening the wallet costs one read
//! per EEP and never a network lookup.

use std::collections::BTreeMap;

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    eep::EepPayload,
    envelope::Response,
    method::{
        NoParams, Reply,
        obligation::{
            AcknowledgementView, EepGetInput, EepGetOutput, EepListItem, EepListOutput,
            EepVersionView, state_word,
        },
    },
    paging, record,
};

use super::store::{self, AckRow, HELD, HeldRow, MailboxOfRow, VersionRow, mailbox_of_key};

pub(crate) async fn get<H: AppHost>(host: &H, input: EepGetInput) -> Reply<EepGetOutput> {
    let now = clock::now_secs();
    store::ensure_eeps(host).await.map_err(Response::internal_error)?;
    store::ensure_held(host).await.map_err(Response::internal_error)?;

    let issued = versions_of(host, &input.eep_id).await?;
    let held = held_versions_of(host, &input.eep_id).await?;
    if issued.is_empty() && held.is_empty() {
        return Err(crate::app::refused("eep-unknown"));
    }
    let role = if issued.is_empty() { "holder" } else { "issuer" };
    let rows: Vec<&(String, VersionView)> =
        if role == "issuer" { issued.iter().collect() } else { held.iter().collect() };
    let latest = match input.version {
        Some(version) => rows.iter().find(|(_, row)| row.version == version),
        None => rows.iter().max_by_key(|(_, row)| row.version),
    }
    .ok_or_else(|| crate::app::refused("eep-unknown"))?;
    let item = item_of(host, &latest.1, role, now).await?;
    Ok(EepGetOutput {
        eep_id: input.eep_id,
        role: role.to_string(),
        state: item.state,
        latest: EepVersionView {
            version: latest.1.version,
            record_id: latest.0.clone(),
            status: latest.1.status.clone(),
            issued_at_secs: latest.1.issued_at_secs,
            expires_at_secs: latest.1.expires_at_secs,
            revocation: latest.1.revocation.clone(),
            envelope: latest.1.envelope.clone(),
        },
        versions: rows.iter().map(|(id, row)| version_view(id, row)).collect(),
        acknowledgement: item.acknowledgement,
        issuer_mailbox: item.issuer_mailbox,
    })
}

pub(crate) async fn list<H: AppHost>(host: &H, _: NoParams) -> Reply<EepListOutput> {
    let now = clock::now_secs();
    store::ensure_eeps(host).await.map_err(Response::internal_error)?;
    store::ensure_held(host).await.map_err(Response::internal_error)?;

    let mut issued: BTreeMap<String, Vec<(String, VersionView)>> = BTreeMap::new();
    for (id, row) in version_rows(host).await? {
        issued.entry(row.eep_id.clone()).or_default().push((id, row));
    }
    let mut held: BTreeMap<String, Vec<(String, VersionView)>> = BTreeMap::new();
    for (id, row) in held_rows(host).await? {
        held.entry(row.eep_id.clone()).or_default().push((id, row));
    }

    let mut out = EepListOutput::default();
    for (_, mut rows) in issued {
        rows.sort_by_key(|(_, row)| row.version);
        if let Some((id, row)) = rows.last() {
            out.issued.push(item_of(host, row, "issuer", now).await.map(|mut item| {
                item.record_id = id.clone();
                item.version = row.version;
                item
            })?);
        }
    }
    for (_, mut rows) in held {
        rows.sort_by_key(|(_, row)| row.version);
        if let Some((id, row)) = rows.last() {
            out.held.push(item_of(host, row, "holder", now).await.map(|mut item| {
                item.record_id = id.clone();
                item.version = row.version;
                item
            })?);
        }
    }
    out.issued.sort_by(|a, b| a.eep_id.cmp(&b.eep_id));
    out.held.sort_by(|a, b| a.eep_id.cmp(&b.eep_id));
    Ok(out)
}

/// The fields both a stored version and a stored held version carry.
#[derive(Debug, Clone)]
pub(crate) struct VersionView {
    pub(crate) envelope: String,
    pub(crate) version: u32,
    pub(crate) status: String,
    pub(crate) expires_at_secs: u64,
    pub(crate) issued_at_secs: u64,
    pub(crate) revocation: String,
    pub(crate) eep_id: String,
}

fn version_view(id: &str, row: &VersionView) -> EepVersionView {
    EepVersionView {
        version: row.version,
        record_id: id.to_string(),
        status: row.status.clone(),
        issued_at_secs: row.issued_at_secs,
        expires_at_secs: row.expires_at_secs,
        revocation: row.revocation.clone(),
        envelope: row.envelope.clone(),
    }
}

async fn version_rows<H: AppHost>(host: &H) -> Reply<Vec<(String, VersionView)>> {
    let rows: Vec<(String, VersionRow)> = paging::query_all_with_ids(host, store::EEPS, None)
        .await
        .map_err(Response::internal_error)?;
    Ok(rows
        .into_iter()
        .filter(|(id, _)| id.starts_with("ver:"))
        .map(|(id, row)| {
            let view = VersionView {
                envelope: row.envelope,
                version: row.version,
                status: row.status,
                expires_at_secs: row.expires_at_secs,
                issued_at_secs: row.issued_at_secs,
                revocation: row.revocation,
                eep_id: row.eep_id,
            };
            (id, view)
        })
        .collect())
}

async fn held_rows<H: AppHost>(host: &H) -> Reply<Vec<(String, VersionView)>> {
    let rows: Vec<(String, HeldRow)> =
        paging::query_all_with_ids(host, HELD, None).await.map_err(Response::internal_error)?;
    Ok(rows
        .into_iter()
        .filter(|(id, _)| id.starts_with("held:"))
        .map(|(id, row)| {
            let issued_at_secs = issued_at_of(&row.envelope);
            let view = VersionView {
                envelope: row.envelope,
                version: row.version,
                status: row.status,
                expires_at_secs: row.expires_at_secs,
                issued_at_secs,
                revocation: row.revocation,
                eep_id: row.eep_id,
            };
            (id, view)
        })
        .collect())
}

fn issued_at_of(envelope: &str) -> u64 {
    record::Envelope::from_json(envelope).map(|env| env.issued_at_secs).unwrap_or(0)
}

async fn versions_of<H: AppHost>(host: &H, eep_id: &str) -> Reply<Vec<(String, VersionView)>> {
    let mut rows: Vec<(String, VersionView)> =
        version_rows(host).await?.into_iter().filter(|(_, row)| row.eep_id == eep_id).collect();
    rows.sort_by_key(|(_, row)| row.version);
    Ok(rows)
}

async fn held_versions_of<H: AppHost>(host: &H, eep_id: &str) -> Reply<Vec<(String, VersionView)>> {
    let mut rows: Vec<(String, VersionView)> =
        held_rows(host).await?.into_iter().filter(|(_, row)| row.eep_id == eep_id).collect();
    rows.sort_by_key(|(_, row)| row.version);
    Ok(rows)
}

/// The row for one EEP's latest version, with its acknowledgement and the
/// issuer's mailbox state where this node holds the version.
async fn item_of<H: AppHost>(
    host: &H,
    row: &VersionView,
    role: &str,
    now: u64,
) -> Reply<EepListItem> {
    let payload = payload_of(&row.envelope);
    let issuer_mailbox =
        if role == "holder" { mailbox_of(host, &payload.issuer_did).await? } else { None };
    let acknowledgement = acknowledgement_of(host, row).await?;
    Ok(EepListItem {
        eep_id: row.eep_id.clone(),
        role: role.to_string(),
        version: row.version,
        state: state_word(&row.status, row.expires_at_secs, now).to_string(),
        status: row.status.clone(),
        issuer_did: payload.issuer_did,
        holder_did: payload.holder_did,
        currency: payload.currency,
        face_value_minor: payload.face_value_minor,
        expires_at_secs: row.expires_at_secs,
        transferable: payload.transferable,
        record_id: String::new(),
        revocation: row.revocation.clone(),
        issuer_mailbox,
        acknowledgement,
    })
}

fn payload_of(envelope: &str) -> EepPayload {
    record::Envelope::from_json(envelope)
        .ok()
        .and_then(|env| serde_json::from_value(env.payload).ok())
        .unwrap_or_else(|| EepPayload {
            eep_id: String::new(),
            version: 0,
            prior: None,
            status: syneroym_roym_core::eep::EepStatus::Live,
            issuer_did: String::new(),
            holder_did: String::new(),
            issuer_address: String::new(),
            currency: String::new(),
            face_value_minor: 0,
            expires_at_secs: 0,
            transferable: false,
            cause: syneroym_roym_core::eep::Cause::Issued {
                agreement: String::new(),
                commitment_id: String::new(),
            },
        })
}

async fn mailbox_of<H: AppHost>(host: &H, issuer_did: &str) -> Reply<Option<String>> {
    if issuer_did.is_empty() {
        return Ok(None);
    }
    let row = store::get_row::<H, MailboxOfRow>(host, HELD, &mailbox_of_key(issuer_did))
        .await
        .map_err(Response::internal_error)?;
    Ok(row.map(|row| row.value))
}

/// The holder's acknowledgement of this version, when this node signed one.
async fn acknowledgement_of<H: AppHost>(
    host: &H,
    row: &VersionView,
) -> Reply<Option<AcknowledgementView>> {
    let record_id = match record::Envelope::from_json(&row.envelope) {
        Ok(env) => env.record_id().unwrap_or_default(),
        Err(_) => return Ok(None),
    };
    let ack = store::get_row::<H, AckRow>(host, HELD, &store::ack_key(&record_id))
        .await
        .map_err(Response::internal_error)?;
    Ok(ack.map(|ack| AcknowledgementView {
        state: ack.state,
        receiver_mailbox: ack.receiver_mailbox,
        proofs: ack.proofs,
    }))
}

#[cfg(test)]
mod tests;
