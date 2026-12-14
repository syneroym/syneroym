//! `eep.get` and `eep.list`: the wallet's reads.
//!
//! The list reads no anchor: each row carries the revocation status the
//! verification that admitted it gave, so opening the wallet costs one read
//! per EEP and never a network lookup.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    eep::{self, EepPayload},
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

use super::{
    records,
    store::{
        self, AckRow, EEPS, ForkRow, HELD, HeldRow, MailboxOfRow, ReceivedAckRow, VersionRow,
        mailbox_of_key,
    },
};
use crate::app::refused;

pub(crate) async fn get<H: AppHost>(host: &H, input: EepGetInput) -> Reply<EepGetOutput> {
    let now = clock::now_secs();
    store::ensure_eeps(host).await.map_err(Response::internal_error)?;
    store::ensure_held(host).await.map_err(Response::internal_error)?;

    let issued = versions_of(host, &input.eep_id).await?;
    let held = held_versions_of(host, &input.eep_id).await?;
    if issued.is_empty() && held.is_empty() {
        return Err(refused("eep-unknown"));
    }
    let role = if issued.is_empty() { "holder" } else { "issuer" };
    let rows: Vec<&(String, VersionView)> =
        if role == "issuer" { issued.iter().collect() } else { held.iter().collect() };
    let latest = match input.version {
        Some(version) => rows.iter().find(|(_, row)| row.version == version),
        None => rows.iter().max_by_key(|(_, row)| row.version),
    }
    .ok_or_else(|| refused("eep-unknown"))?;
    let received_acks = received_acks(host).await?;
    let collection = if role == "issuer" { EEPS } else { HELD };
    let fork = forked_eeps(host, collection, Some(&input.eep_id)).await?.contains(&input.eep_id);
    let item = item_of(host, &latest.1, role, now, &received_acks, fork).await?;
    let (revocation, revocation_reason) = current_revocation(host, &latest.1, now).await?;
    Ok(EepGetOutput {
        eep_id: input.eep_id,
        role: role.to_string(),
        state: item.state,
        latest: EepVersionView {
            version: latest.1.version,
            record_id: record_id_of(&latest.1.envelope),
            status: latest.1.status.clone(),
            issued_at_secs: latest.1.issued_at_secs,
            expires_at_secs: latest.1.expires_at_secs,
            revocation,
            revocation_reason,
            envelope: latest.1.envelope.clone(),
        },
        versions: rows.iter().map(|(_, row)| version_view(row)).collect(),
        acknowledgement: item.acknowledgement,
        issuer_mailbox: item.issuer_mailbox,
        fork,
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
    let received_acks = received_acks(host).await?;
    let issued_forks = forked_eeps(host, EEPS, None).await?;
    let held_forks = forked_eeps(host, HELD, None).await?;
    for (_, mut rows) in issued {
        rows.sort_by_key(|(_, row)| row.version);
        if let Some((_, row)) = rows.last() {
            let fork = issued_forks.contains(&row.eep_id);
            out.issued.push(item_of(host, row, "issuer", now, &received_acks, fork).await?);
        }
    }
    for (_, mut rows) in held {
        rows.sort_by_key(|(_, row)| row.version);
        if let Some((_, row)) = rows.last() {
            let fork = held_forks.contains(&row.eep_id);
            out.held.push(item_of(host, row, "holder", now, &received_acks, fork).await?);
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

fn version_view(row: &VersionView) -> EepVersionView {
    EepVersionView {
        version: row.version,
        record_id: record_id_of(&row.envelope),
        status: row.status.clone(),
        issued_at_secs: row.issued_at_secs,
        expires_at_secs: row.expires_at_secs,
        revocation: row.revocation.clone(),
        revocation_reason: None,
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

fn record_id_of(envelope: &str) -> String {
    record::Envelope::from_json(envelope)
        .ok()
        .and_then(|env| env.record_id().ok())
        .unwrap_or_default()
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
async fn forked_eeps<H: AppHost>(
    host: &H,
    collection: &str,
    eep_id: Option<&str>,
) -> Reply<BTreeSet<String>> {
    let filter = Some(json!({ "kind": "fork" }).to_string());
    let rows: Vec<ForkRow> = paging::filter_map(host, collection, filter, |row| {
        let row: ForkRow = serde_json::from_slice(&row.payload).ok()?;
        if eep_id.is_some_and(|id| row.eep_id != id) {
            return None;
        }
        Some(row)
    })
    .await
    .map_err(Response::internal_error)?;
    Ok(rows.into_iter().map(|row| row.eep_id).collect())
}

async fn item_of<H: AppHost>(
    host: &H,
    row: &VersionView,
    role: &str,
    now: u64,
    received_acks: &[ReceivedAckRow],
    fork: bool,
) -> Reply<EepListItem> {
    let payload = payload_of(&row.envelope);
    let issuer_mailbox =
        if role == "holder" { mailbox_of(host, &payload.issuer_did).await? } else { None };
    let acknowledgement = acknowledgement_of(host, row, role, received_acks).await?;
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
        cause: payload.cause.kind().to_string(),
        record_id: record_id_of(&row.envelope),
        revocation: row.revocation.clone(),
        issuer_address: payload.issuer_address,
        issuer_mailbox,
        acknowledgement,
        fork,
    })
}

/// The revocation status of one stored version now, read from the anchors.
/// `eep.get` is the one read that pays for a fresh check; `eep.list` keeps
/// the status the admission stored. A failed check answers the status
/// `revoked` and the reason, so the wallet can still show the EEP.
async fn current_revocation<H: AppHost>(
    host: &H,
    row: &VersionView,
    now: u64,
) -> Reply<(String, Option<String>)> {
    let payload = payload_of(&row.envelope);
    match records::verify_with_revocations(
        host,
        &row.envelope,
        now,
        &[&payload.issuer_did, &payload.holder_did],
    )
    .await
    {
        Ok(verified) => Ok((records::revocation_word(verified.revocation_status), None)),
        Err(resp) => Ok(("revoked".to_string(), Some(refusal_reason(&resp)))),
    }
}

/// The `title` field of an offering envelope, or the fallback id.
pub(crate) fn title_of(intent_envelope: &str, fallback_id: &str) -> String {
    record::Envelope::from_json(intent_envelope)
        .ok()
        .and_then(|env| env.payload.get("title").and_then(Value::as_str).map(str::to_string))
        .unwrap_or_else(|| fallback_id.to_string())
}

/// The code and detail of a refusal, as the wallet shows them.
pub(crate) fn refusal_reason(resp: &Response) -> String {
    let Some(error) = resp.error.as_ref() else { return String::new() };
    let detail = error.data.as_ref().and_then(|data| data.get("reason")).and_then(Value::as_str);
    detail.map_or_else(|| error.message.clone(), |reason| format!("{}: {reason}", error.message))
}

fn payload_of(envelope: &str) -> EepPayload {
    record::Envelope::from_json(envelope)
        .ok()
        .and_then(|env| serde_json::from_value(env.payload).ok())
        .unwrap_or_else(|| EepPayload {
            eep_id: String::new(),
            version: 0,
            prior: None,
            status: eep::EepStatus::Live,
            issuer_did: String::new(),
            holder_did: String::new(),
            issuer_address: String::new(),
            currency: String::new(),
            face_value_minor: 0,
            expires_at_secs: 0,
            transferable: false,
            cause: eep::Cause::Issued { agreement: String::new(), commitment_id: String::new() },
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

/// The holder's acknowledgement of this version: this node's `ack:` row when
/// it holds the version, or the `ackin:` row the issuer stored.
async fn acknowledgement_of<H: AppHost>(
    host: &H,
    row: &VersionView,
    role: &str,
    received_acks: &[ReceivedAckRow],
) -> Reply<Option<AcknowledgementView>> {
    if role == "issuer" {
        return Ok(stored_acknowledgement(row, received_acks));
    }
    let record_id = match record::Envelope::from_json(&row.envelope) {
        Ok(env) => env.record_id().unwrap_or_default(),
        Err(_) => return Ok(None),
    };
    let ack = store::get_row::<H, AckRow>(host, HELD, &store::ack_key(&record_id))
        .await
        .map_err(Response::internal_error)?;
    Ok(ack.map(|ack| AcknowledgementView {
        state: ack.send.state,
        receiver_mailbox: ack.send.receiver_mailbox,
        proofs: ack.send.proofs,
        received_at_secs: None,
    }))
}

/// Every acknowledgement the issuer stored, read once per wallet load.
async fn received_acks<H: AppHost>(host: &H) -> Reply<Vec<ReceivedAckRow>> {
    let rows: Vec<(String, ReceivedAckRow)> = paging::query_all_with_ids(host, store::EEPS, None)
        .await
        .map_err(Response::internal_error)?;
    Ok(rows.into_iter().filter(|(id, _)| id.starts_with("ackin:")).map(|(_, row)| row).collect())
}

/// The acknowledgement the issuer stored for one version.
fn stored_acknowledgement(
    row: &VersionView,
    received_acks: &[ReceivedAckRow],
) -> Option<AcknowledgementView> {
    received_acks.iter().find(|ack| ack.eep_id == row.eep_id && ack.version == row.version).map(
        |ack| AcknowledgementView {
            state: "received".to_string(),
            receiver_mailbox: None,
            proofs: vec![],
            received_at_secs: Some(ack.received_at_secs),
        },
    )
}

#[cfg(test)]
mod tests;
