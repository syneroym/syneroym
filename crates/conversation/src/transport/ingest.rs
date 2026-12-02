//! Inbound message persistence helpers: group-key validation/application and
//! system-message side effects inside the receive transaction.

use anyhow::{Result, anyhow};
use rusqlite::{Transaction, params};
use syneroym_rpc::ConversationError;

use crate::{
    dag::{
        DELETION_REQUEST_CONTENT_TYPE, GROUP_KEY_CONTENT_TYPE, GroupKeyPayload,
        REFUSAL_NOTICE_CONTENT_TYPE,
    },
    envelope::DeliveryPayload,
    store::ConversationStore,
};

pub(super) struct PersistedIngest {
    pub message_id: String,
    pub conversation_id: String,
    pub group_id_to_apply: Option<String>,
    pub is_group_key: bool,
    pub is_system: bool,
    pub inserted: bool,
    pub deleted_target: Option<String>,
    pub refused_target: Option<String>,
}

/// Parses and validates a `deliver` payload's group-key envelope, if its
/// content type marks it as one — `None` covers the (usual) plain-message
/// case.
pub(super) fn parse_and_validate_group_key(
    svc: &str,
    author: &str,
    payload: &DeliveryPayload,
) -> Result<Option<GroupKeyPayload>, ConversationError> {
    if payload.content_type != GROUP_KEY_CONTENT_TYPE {
        return Ok(None);
    }
    let key_payload: GroupKeyPayload = serde_json::from_slice(&payload.body).map_err(|e| {
        ConversationError::InvalidArgument(format!("invalid group key payload: {e}"))
    })?;
    if author != key_payload.owner {
        return Err(ConversationError::PermissionDenied);
    }
    if !key_payload.members.contains(&svc.to_string()) {
        return Err(ConversationError::PermissionDenied);
    }
    if key_payload.epoch == 0 {
        return Err(ConversationError::InvalidArgument("invalid epoch".to_string()));
    }
    Ok(Some(key_payload))
}

/// Applies one validated incoming group-key message inside the caller's
/// transaction: records the epoch key, seeds `group_members` rows so this
/// service can send/verify before the corresponding membership DAG entries
/// have synced, and bumps the conversation's epoch floor. Returns the
/// group id, for the caller to replay any DAG entries that were waiting on
/// this epoch.
pub(super) fn apply_incoming_group_key(
    tx: &Transaction<'_>,
    author: &str,
    svc: &str,
    peer_sig_key: &[u8; 32],
    my_vk: [u8; 32],
    key_payload: &GroupKeyPayload,
    now: i64,
) -> Result<String> {
    let shell = ConversationStore::get_or_create_group_shell(
        tx,
        &key_payload.group_id,
        &key_payload.owner,
        key_payload.epoch,
        now,
    )?;
    if shell.owner_address.as_deref() != Some(&key_payload.owner) {
        return Err(anyhow!("group owner mismatch"));
    }
    if key_payload.epoch > shell.current_epoch + 100 {
        return Err(anyhow!("epoch jump too large"));
    }
    tx.execute(
        "INSERT INTO group_epochs (conversation_id, epoch, key, created_at) VALUES (?1, ?2, ?3, \
         ?4) ON CONFLICT(conversation_id, epoch) DO NOTHING",
        params![key_payload.group_id, key_payload.epoch as i64, key_payload.key.as_slice(), now],
    )?;
    // Seed `group_members` so this service can send/verify before the
    // corresponding membership DAG entries have synced — with each row's
    // real `joined_epoch`, not a hardcoded 1 (except the founder owner, who
    // is always epoch 1).
    for m in &key_payload.members {
        if m != svc && m != author {
            tx.execute(
                "INSERT INTO group_members (conversation_id, member_address, sig_key, \
                 joined_epoch, removed_epoch) VALUES (?1, ?2, zeroblob(32), ?3, NULL) ON \
                 CONFLICT(conversation_id, member_address) DO NOTHING",
                params![key_payload.group_id, m, key_payload.epoch as i64],
            )?;
        }
    }
    tx.execute(
        "INSERT INTO group_members (conversation_id, member_address, sig_key, joined_epoch, \
         removed_epoch) VALUES (?1, ?2, ?3, 1, NULL) ON CONFLICT(conversation_id, member_address) \
         DO UPDATE SET sig_key = excluded.sig_key",
        params![key_payload.group_id, author, peer_sig_key.as_slice()],
    )?;
    tx.execute(
        "INSERT INTO group_members (conversation_id, member_address, sig_key, joined_epoch, \
         removed_epoch) VALUES (?1, ?2, ?3, ?4, NULL) ON CONFLICT(conversation_id, \
         member_address) DO UPDATE SET sig_key = excluded.sig_key",
        params![key_payload.group_id, svc, my_vk.as_slice(), key_payload.epoch as i64],
    )?;
    tx.execute(
        "UPDATE conversations SET current_epoch = MAX(current_epoch, ?1), last_activity = ?2 \
         WHERE id = ?3",
        params![key_payload.epoch as i64, now, key_payload.group_id],
    )?;
    Ok(key_payload.group_id.clone())
}

pub(super) fn ingest_system_content(
    tx: &Transaction<'_>,
    payload: &DeliveryPayload,
    author: &str,
    is_system: bool,
    now: i64,
) -> Result<(Option<String>, Option<String>)> {
    if is_system {
        tx.execute(
            "UPDATE messages SET system = 1, admission = 'accepted' WHERE id = ?1",
            params![payload.message_id],
        )?;
    }
    let deleted_target = if payload.content_type == DELETION_REQUEST_CONTENT_TYPE {
        ConversationStore::handle_inbound_deletion_request(
            tx,
            &payload.conversation_id,
            author,
            &payload.body,
            now,
        )?
    } else {
        None
    };
    let refused_target = if payload.content_type == REFUSAL_NOTICE_CONTENT_TYPE {
        ConversationStore::handle_inbound_refusal_notice(
            tx,
            &payload.conversation_id,
            author,
            &payload.body,
        )?
    } else {
        None
    };
    Ok((deleted_target, refused_target))
}
