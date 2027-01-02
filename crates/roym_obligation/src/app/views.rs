//! `eep.get` and `eep.list`: the wallet's reads.
//!
//! The list reads no anchor: each row carries the revocation status the
//! verification that admitted it gave, so opening the wallet costs one read
//! per EEP and never a network lookup.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    eep::{self, EepPayload},
    envelope::Response,
    method::{
        NoParams, Reply,
        obligation::{
            AcknowledgementView, EepGetInput, EepGetOutput, EepListItem, EepListOutput,
            EepVersionView, issuer_state_word,
        },
    },
    record, signing,
};

use super::{
    ledger, records,
    store::{
        self, AckRow, HELD, HeldRow, MailboxOfRow, ReceivedAckRow, VersionRow, mailbox_of_key,
    },
};
use crate::app::refused;

pub(crate) async fn get<H: AppHost>(host: &H, input: EepGetInput) -> Reply<EepGetOutput> {
    let now = clock::now_secs();
    store::ensure_eeps(host).await.map_err(Response::internal_error)?;
    store::ensure_held(host).await.map_err(Response::internal_error)?;

    let issuer_rows = ledger::read_issuer_rows(host).await?;
    let mut issued: Vec<VersionView> = issuer_rows
        .versions
        .iter()
        .filter(|row| row.eep_id == input.eep_id)
        .map(version_view_from_row)
        .collect();
    issued.sort_by_key(|row| row.version);

    let owner =
        signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    let (role, rows, received_acks, fork) = if !issued.is_empty() {
        let fork = issuer_rows.forks.iter().any(|f| f.eep_id == input.eep_id);
        ("issuer", issued, issuer_rows.received_acks, fork)
    } else {
        let holder_rows = ledger::read_holder_rows(host).await?;
        let all_for_eep: Vec<&HeldRow> =
            holder_rows.versions.iter().filter(|row| row.eep_id == input.eep_id).collect();
        let latest_mine =
            all_for_eep.iter().max_by_key(|row| row.version).is_some_and(|row| row.is_mine(&owner));
        if !latest_mine {
            return Err(refused("eep-unknown"));
        }
        let mut held: Vec<VersionView> = all_for_eep
            .iter()
            .filter(|row| row.is_mine(&owner))
            .map(|row| held_view_from_row(row))
            .collect();
        held.sort_by_key(|row| row.version);
        if held.is_empty() {
            return Err(refused("eep-unknown"));
        }
        let fork = holder_rows.forks.iter().any(|f| f.eep_id == input.eep_id);
        ("holder", held, vec![], fork)
    };

    let latest = match input.version {
        Some(version) => rows.iter().find(|row| row.version == version),
        None => rows.last(),
    }
    .ok_or_else(|| refused("eep-unknown"))?;
    let latest_transferring = role == "issuer"
        && latest.status != "closed"
        && issuer_rows.transfer_rounds.contains(&(latest.eep_id.clone(), latest.version));
    let latest_claimed = role == "issuer"
        && latest.status != "closed"
        && !latest_transferring
        && issuer_rows.open_rounds.contains(&(latest.eep_id.clone(), latest.version));
    let flags = ItemFlags { fork, claimed: latest_claimed, transferring: latest_transferring };
    let item = item_of(host, latest, role, now, &received_acks, flags).await?;
    let (revocation, revocation_reason) = current_revocation(host, latest, now).await?;
    Ok(EepGetOutput {
        eep_id: input.eep_id,
        role: role.to_string(),
        state: item.state,
        latest: EepVersionView {
            version: latest.version,
            record_id: record_id_of(&latest.envelope),
            status: latest.status.clone(),
            issued_at_secs: latest.issued_at_secs,
            expires_at_secs: latest.expires_at_secs,
            revocation,
            revocation_reason,
            envelope: latest.envelope.clone(),
        },
        versions: rows.iter().map(version_view).collect(),
        acknowledgement: item.acknowledgement,
        issuer_mailbox: item.issuer_mailbox,
        fork,
    })
}

pub(crate) async fn list<H: AppHost>(host: &H, _: NoParams) -> Reply<EepListOutput> {
    let now = clock::now_secs();
    store::ensure_eeps(host).await.map_err(Response::internal_error)?;
    store::ensure_held(host).await.map_err(Response::internal_error)?;

    let issuer_rows = ledger::read_issuer_rows(host).await?;
    let holder_rows = ledger::read_holder_rows(host).await?;

    let mut issued: BTreeMap<String, Vec<VersionView>> = BTreeMap::new();
    for row in &issuer_rows.versions {
        issued.entry(row.eep_id.clone()).or_default().push(version_view_from_row(row));
    }
    let owner =
        signing::owner_did(host).await.map_err(|e| Response::internal_error(e.to_string()))?;
    let mut held: BTreeMap<String, Vec<VersionView>> = BTreeMap::new();
    let mut held_latest: BTreeMap<String, (u32, bool)> = BTreeMap::new();
    for row in &holder_rows.versions {
        held_latest
            .entry(row.eep_id.clone())
            .and_modify(|cur| {
                if row.version >= cur.0 {
                    *cur = (row.version, row.is_mine(&owner));
                }
            })
            .or_insert((row.version, row.is_mine(&owner)));
        held.entry(row.eep_id.clone()).or_default().push(held_view_from_row(row));
    }

    let issued_forks: BTreeSet<String> = issuer_rows.forks.into_iter().map(|f| f.eep_id).collect();
    let held_forks: BTreeSet<String> = holder_rows.forks.into_iter().map(|f| f.eep_id).collect();

    let mut out = EepListOutput::default();
    for (_, mut rows) in issued {
        rows.sort_by_key(|row| row.version);
        if let Some(row) = rows.last() {
            let fork = issued_forks.contains(&row.eep_id);
            let transferring = row.status != "closed"
                && issuer_rows.transfer_rounds.contains(&(row.eep_id.clone(), row.version));
            let claimed = row.status != "closed"
                && !transferring
                && issuer_rows.open_rounds.contains(&(row.eep_id.clone(), row.version));
            let flags = ItemFlags { fork, claimed, transferring };
            out.issued
                .push(item_of(host, row, "issuer", now, &issuer_rows.received_acks, flags).await?);
        }
    }
    for (eep_id, mut rows) in held {
        if !held_latest.get(&eep_id).is_some_and(|(_, mine)| *mine) {
            continue;
        }
        rows.sort_by_key(|row| row.version);
        if let Some(row) = rows.last() {
            let fork = held_forks.contains(&row.eep_id);
            let flags = ItemFlags { fork, claimed: false, transferring: false };
            out.held.push(item_of(host, row, "holder", now, &[], flags).await?);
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

fn version_view_from_row(row: &VersionRow) -> VersionView {
    VersionView {
        envelope: row.envelope.clone(),
        version: row.version,
        status: row.status.clone(),
        expires_at_secs: row.expires_at_secs,
        issued_at_secs: row.issued_at_secs,
        revocation: row.revocation.clone(),
        eep_id: row.eep_id.clone(),
    }
}

fn held_view_from_row(row: &HeldRow) -> VersionView {
    VersionView {
        envelope: row.envelope.clone(),
        version: row.version,
        status: row.status.clone(),
        expires_at_secs: row.expires_at_secs,
        issued_at_secs: issued_at_of(&row.envelope),
        revocation: row.revocation.clone(),
        eep_id: row.eep_id.clone(),
    }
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

fn issued_at_of(envelope: &str) -> u64 {
    record::Envelope::from_json(envelope).map(|env| env.issued_at_secs).unwrap_or(0)
}

fn record_id_of(envelope: &str) -> String {
    record::Envelope::from_json(envelope)
        .ok()
        .and_then(|env| env.record_id().ok())
        .unwrap_or_default()
}

struct ItemFlags {
    fork: bool,
    claimed: bool,
    transferring: bool,
}

async fn item_of<H: AppHost>(
    host: &H,
    row: &VersionView,
    role: &str,
    now: u64,
    received_acks: &[ReceivedAckRow],
    flags: ItemFlags,
) -> Reply<EepListItem> {
    let payload = payload_of(&row.envelope);
    let issuer_mailbox =
        if role == "holder" { mailbox_of(host, &payload.issuer_did).await? } else { None };
    let acknowledgement = acknowledgement_of(host, row, role, received_acks).await?;
    let state = if row.status != "closed" && flags.transferring {
        "passing"
    } else {
        issuer_state_word(&row.status, flags.claimed, row.expires_at_secs, now)
    };
    Ok(EepListItem {
        eep_id: row.eep_id.clone(),
        role: role.to_string(),
        version: row.version,
        state: state.to_string(),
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
        fork: flags.fork,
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
            home_exchange: None,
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
    match ack {
        Some(ack) => Ok(Some(AcknowledgementView {
            state: ack.send.state,
            receiver_mailbox: ack.send.receiver_mailbox,
            proofs: ack.send.proofs,
            received_at_secs: None,
        })),
        None => Ok(None),
    }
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
