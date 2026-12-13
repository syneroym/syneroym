use std::hint;

use syneroym_app_host::types::queued::QueueOptions;

use super::*;

#[expect(clippy::too_many_lines, reason = "dispatch table matching all test-component RPC routes")]
pub(super) async fn dispatch<H: AppHost>(
    host: &H,
    req: Request,
) -> Result<serde_json::Value, String> {
    match req {
        Request::StoreMessages { count } => {
            ensure_collection(host, MESSAGES).await?;
            for i in 0..count {
                host.put(
                    MESSAGES.into(),
                    RecordWriteValue {
                        id: format!("m{i}"),
                        payload: format!(r#"{{"seq":{i}}}"#).into_bytes(),
                    },
                )
                .await
                .map_err(fmt_err)?;
            }
            let page = host
                .query(
                    MESSAGES.into(),
                    QueryOptions { filter: None, limit: Some(count), cursor: None },
                )
                .await
                .map_err(fmt_err)?;
            Ok(json!({ "written": count, "read": page.records.len() }))
        }
        Request::ReadMessages { limit } => {
            ensure_collection(host, MESSAGES).await?;
            let page = host
                .query(
                    MESSAGES.into(),
                    QueryOptions { filter: None, limit: Some(limit), cursor: None },
                )
                .await
                .map_err(fmt_err)?;
            Ok(json!({ "read": page.records.len() }))
        }
        Request::AdminDdl { sql } => match host.execute_ddl(sql).await {
            Ok(()) => Ok(json!({ "admin-ddl": "allowed" })),
            Err(e) => Err(fmt_err(e)),
        },
        Request::GetMissing { id } => {
            ensure_collection(host, MESSAGES).await?;
            let found = AppDataLayer::get(host, MESSAGES.into(), id).await.map_err(fmt_err)?;
            Ok(json!({ "found": found.is_some() }))
        }
        Request::PutBlob { body } => {
            let hash = host.put_blob(body.clone().into_bytes()).await.map_err(fmt_err)?;
            Ok(json!({ "hash": hash, "bytes": body.len() }))
        }
        Request::GetBlob { hash } => {
            let bytes = host.get_blob(hash).await.map_err(fmt_err)?;
            Ok(json!({ "bytes": bytes.len(), "body": String::from_utf8_lossy(&bytes) }))
        }
        Request::StreamBlob { chunks, read_chunk } => {
            let mut w = host.open_upload().await.map_err(fmt_err)?;
            for c in &chunks {
                w.write(c.clone().into_bytes()).await.map_err(fmt_err)?;
            }
            let hash = w.finish().await.map_err(fmt_err)?; // consumes `w`
            let mut r = host.open_download(hash.clone(), 0).await.map_err(fmt_err)?;
            let mut out = Vec::new();
            loop {
                let part = r.read(read_chunk).await.map_err(fmt_err)?;
                if part.is_empty() {
                    break;
                }
                out.extend_from_slice(&part);
            }
            Ok(json!({ "hash": hash, "bytes": out.len(), "body": String::from_utf8_lossy(&out) }))
        }
        Request::SubscribeTopic { topic } => {
            host.subscribe(topic).await.map_err(fmt_err)?;
            Ok(json!({ "subscribed": true }))
        }
        Request::PublishTopic { topic, payload } => {
            host.publish(topic, payload.into_bytes()).await.map_err(fmt_err)?;
            Ok(json!({ "published": true }))
        }
        Request::ReadInbox => {
            ensure_collection(host, INBOX).await?;
            let page = host
                .query(INBOX.into(), QueryOptions { filter: None, limit: Some(100), cursor: None })
                .await
                .map_err(fmt_err)?;
            let entries: Vec<serde_json::Value> = page
                .records
                .into_iter()
                .filter_map(|r| serde_json::from_slice(&r.payload).ok())
                .collect();
            Ok(json!({ "entries": entries }))
        }
        Request::Unsubscribe { topic } => {
            host.subscribe(topic.clone()).await.map_err(fmt_err)?;
            host.unsubscribe(topic).await.map_err(fmt_err)?;
            Ok(json!({ "unsubscribed": true }))
        }
        Request::Patch { id } => {
            ensure_collection(host, SCRATCH).await?;
            host.put(
                SCRATCH.into(),
                RecordWriteValue { id: id.clone(), payload: b"{\"seq\":0}".to_vec() },
            )
            .await
            .map_err(fmt_err)?;
            host.patch(SCRATCH.into(), id.clone(), b"{\"patched\":true}".to_vec())
                .await
                .map_err(fmt_err)?;
            let after = AppDataLayer::get(host, SCRATCH.into(), id).await.map_err(fmt_err)?;
            Ok(json!({ "after": after.map(|r| String::from_utf8_lossy(&r.payload).into_owned()) }))
        }
        Request::BatchMutate { id_a, id_b } => {
            ensure_collection(host, SCRATCH).await?;
            host.batch_mutate(
                SCRATCH.into(),
                vec![
                    Mutation::Put(RecordWriteValue {
                        id: id_a.clone(),
                        payload: b"{\"n\":1}".to_vec(),
                    }),
                    Mutation::Put(RecordWriteValue {
                        id: id_b.clone(),
                        payload: b"{\"n\":2}".to_vec(),
                    }),
                ],
            )
            .await
            .map_err(fmt_err)?;
            let a_found =
                AppDataLayer::get(host, SCRATCH.into(), id_a).await.map_err(fmt_err)?.is_some();
            let b_found =
                AppDataLayer::get(host, SCRATCH.into(), id_b).await.map_err(fmt_err)?.is_some();
            Ok(json!({ "a_found": a_found, "b_found": b_found }))
        }
        Request::CreateFence { id } => {
            ensure_collection(host, SCRATCH).await?;
            let r1 = host
                .create(
                    SCRATCH.into(),
                    vec![RecordWriteValue { id: id.clone(), payload: b"{\"v\":1}".to_vec() }],
                )
                .await
                .map_err(fmt_err)?;
            let r2 = host
                .create(
                    SCRATCH.into(),
                    vec![RecordWriteValue { id: id.clone(), payload: b"{\"v\":2}".to_vec() }],
                )
                .await
                .map_err(fmt_err)?;
            Ok(json!([r1, r2]))
        }
        Request::DeleteMany { id } => {
            ensure_collection(host, SCRATCH).await?;
            host.put(SCRATCH.into(), RecordWriteValue { id: id.clone(), payload: b"{}".to_vec() })
                .await
                .map_err(fmt_err)?;
            let deleted = host.delete_many(SCRATCH.into(), String::new()).await.map_err(fmt_err)?;
            let still_present =
                AppDataLayer::get(host, SCRATCH.into(), id).await.map_err(fmt_err)?.is_some();
            Ok(json!({ "deleted": deleted, "still_present": still_present }))
        }
        Request::DropCollection => {
            ensure_collection(host, SCRATCH).await?;
            host.drop_collection(SCRATCH.into()).await.map_err(fmt_err)?;
            ensure_collection(host, SCRATCH).await?;
            Ok(json!({ "dropped": true }))
        }
        Request::TextSearch => handle_text_search(host).await,
        Request::DeleteBlob { body } => {
            let hash = host.put_blob(body.into_bytes()).await.map_err(fmt_err)?;
            host.delete_blob(hash.clone()).await.map_err(fmt_err)?;
            let still_gettable = host.get_blob(hash).await.is_ok();
            Ok(json!({ "deleted": true, "still_gettable": still_gettable }))
        }
        Request::AbortUpload { chunks } => {
            let mut w = host.open_upload().await.map_err(fmt_err)?;
            for c in &chunks {
                w.write(c.clone().into_bytes()).await.map_err(fmt_err)?;
            }
            w.abort().await; // consumes `w`
            Ok(json!({ "aborted": true }))
        }
        Request::OpenConversation { peer_address } => {
            let id = host.open_direct(peer_address).await.map_err(fmt_err)?;
            Ok(json!({ "conversation": id }))
        }
        Request::SendMessage { conversation, body } => {
            let id = AppConversation::send(
                host,
                conversation,
                "text/plain".to_string(),
                Vec::new(),
                body.into_bytes(),
            )
            .await
            .map_err(fmt_err)?;
            Ok(json!({ "message": id }))
        }
        Request::ReadHistory { conversation, limit } => {
            let page = host.history(conversation, limit, None).await.map_err(fmt_err)?;
            let messages: Vec<_> = page
                .items
                .iter()
                .filter_map(|it| match it {
                    HistoryItem::Message(m) => Some(message_json(m)),
                    _ => None,
                })
                .collect();
            Ok(json!({
                "messages": messages,
                "next-cursor": page.next_cursor,
            }))
        }
        Request::DeliveryStatus { message } => {
            let state = host.delivery_status(message).await.map_err(fmt_err)?;
            Ok(json!({ "state": delivery_state_str(state) }))
        }
        Request::ReadOutbox => {
            let messages = host.outbox().await.map_err(fmt_err)?;
            let list = messages.iter().map(message_json).collect::<Vec<_>>();
            Ok(json!({
                "outbox": list,
            }))
        }
        Request::RetryMessage { message } => {
            host.retry(message).await.map_err(fmt_err)?;
            Ok(json!({ "retried": true }))
        }
        Request::CreateGroup => {
            let id = host.create_group().await.map_err(fmt_err)?;
            Ok(json!({ "conversation": id }))
        }
        Request::AddMember { conversation, member_address } => {
            host.add_member(conversation, member_address).await.map_err(fmt_err)?;
            Ok(json!({ "added": true }))
        }
        Request::RemoveMember { conversation, member_address } => {
            host.remove_member(conversation, member_address).await.map_err(fmt_err)?;
            Ok(json!({ "removed": true }))
        }
        Request::Members { conversation } => {
            let members = host.members(conversation).await.map_err(fmt_err)?;
            Ok(json!({ "members": members }))
        }
        Request::MembershipHistory { conversation } => {
            let page = host.history(conversation, 100, None).await.map_err(fmt_err)?;
            let events: Vec<_> = page
                .items
                .iter()
                .filter_map(|it| match it {
                    HistoryItem::Membership(e) => Some(json!({
                        "entry": e.entry,
                        "action": e.action,
                        "subject": e.subject,
                        "epoch": e.epoch,
                        "sender-timestamp": e.sender_timestamp,
                    })),
                    _ => None,
                })
                .collect();
            Ok(json!({
                "history": events,
            }))
        }
        Request::SyncNow { conversation } => {
            host.sync_now(conversation).await.map_err(fmt_err)?;
            Ok(json!({ "synced": true }))
        }
        Request::GroupInfo { conversation } => {
            let info = host.group_info(conversation).await.map_err(fmt_err)?;
            Ok(json!({
                "owner": info.owner,
                "is_owner": info.is_owner,
                "is_member": info.is_member,
                "members": info.members,
                "epoch": info.epoch,
                "key_epoch": info.key_epoch,
            }))
        }
        Request::GetMessage { message } => {
            let msg = host.get_message(message).await.map_err(fmt_err)?;
            Ok(json!({
                "id": msg.id,
                "conversation": msg.conversation,
                "author": msg.author,
                "content_type": msg.content_type,
                "sender_timestamp": msg.sender_timestamp,
            }))
        }
        Request::ListConversations => {
            let list = host.conversations().await.map_err(fmt_err)?;
            let summaries: Vec<_> = list
                .iter()
                .map(|c| {
                    json!({
                        "id": c.id,
                        "participants": c.participants,
                        "kind": match c.kind {
                            ConversationKind::Direct => "direct",
                            ConversationKind::Group => "group",
                        },
                        "created-at": c.created_at,
                        "last-activity-at": c.last_activity_at,
                    })
                })
                .collect();
            Ok(json!({ "conversations": summaries }))
        }
        Request::ReadConversationInbox => {
            ensure_collection(host, CONV_INBOX).await?;
            let page = host
                .query(
                    CONV_INBOX.into(),
                    QueryOptions { filter: None, limit: Some(1000), cursor: None },
                )
                .await
                .map_err(fmt_err)?;
            let entries: Vec<serde_json::Value> = page
                .records
                .into_iter()
                .filter_map(|r| serde_json::from_slice(&r.payload).ok())
                .collect();
            Ok(json!({ "entries": entries }))
        }
        Request::ReadStateLog => {
            ensure_collection(host, CONV_STATE_LOG).await?;
            let page = host
                .query(
                    CONV_STATE_LOG.into(),
                    QueryOptions { filter: None, limit: Some(1000), cursor: None },
                )
                .await
                .map_err(fmt_err)?;
            let entries: Vec<serde_json::Value> = page
                .records
                .into_iter()
                .filter_map(|r| serde_json::from_slice(&r.payload).ok())
                .collect();
            Ok(json!({ "entries": entries }))
        }
        Request::ProxyCallSelf { service_id, interface, method, params } => {
            let target = CallTarget::Service(service_id);
            let res = host.call(target, interface, method, params, None).await.map_err(fmt_err)?;
            Ok(json!({ "result": res }))
        }
        Request::ProxyCallDependency { name, interface, method, params } => {
            let res = host
                .call(CallTarget::Dependency(name), interface, method, params, None)
                .await
                .map_err(fmt_err)?;
            Ok(json!({ "result": res }))
        }
        Request::ProxyCallUnboundDependency { name } => {
            let res = host
                .call(
                    CallTarget::Dependency(name),
                    "any".to_string(),
                    "any".to_string(),
                    "{}".to_string(),
                    None,
                )
                .await;
            match res {
                Ok(v) => Ok(json!({ "result": v })),
                Err(e) => Ok(json!({ "error": fmt_err(e) })),
            }
        }
        Request::ProxyCallCrossServiceNative { target, interface, method, params } => {
            let res = host.call(CallTarget::Service(target), interface, method, params, None).await;
            match res {
                Ok(v) => Ok(json!({ "result": v })),
                Err(e) => Ok(json!({ "error": fmt_err(e) })),
            }
        }
        Request::ProxyEnqueue { name, idempotency_key } => {
            host.enqueue(
                CallTarget::Dependency(name),
                "syneroym-test:dual-build-fixture/test-driver@0.1.0".to_string(),
                "run".to_string(),
                "{}".to_string(),
                Some(CallOptions {
                    protocol: None,
                    idempotent: false,
                    timeout_ms: None,
                    routing_key: None,
                    idempotency_key,
                }),
            )
            .await
            .map_err(fmt_err)?;
            Ok(json!({ "enqueued": true }))
        }
        Request::ProxyEnqueueNoKey { name } => {
            let res = host
                .enqueue(
                    CallTarget::Dependency(name),
                    "syneroym-test:dual-build-fixture/test-driver@0.1.0".to_string(),
                    "run".to_string(),
                    "{}".to_string(),
                    None,
                )
                .await;
            match res {
                Ok(()) => Ok(json!({ "enqueued": true })),
                Err(e) => Ok(json!({ "error": fmt_err(e) })),
            }
        }
        Request::ProxyEnqueueEmptyKey { name } => {
            let res = host
                .enqueue(
                    CallTarget::Dependency(name),
                    "syneroym-test:dual-build-fixture/test-driver@0.1.0".to_string(),
                    "run".to_string(),
                    "{}".to_string(),
                    Some(CallOptions {
                        protocol: None,
                        idempotent: false,
                        timeout_ms: None,
                        routing_key: None,
                        idempotency_key: Some(String::new()),
                    }),
                )
                .await;
            match res {
                Ok(()) => Ok(json!({ "enqueued": true })),
                Err(e) => Ok(json!({ "error": fmt_err(e) })),
            }
        }
        Request::ProxyCallAll { calls } => handle_proxy_call_all(host, calls).await,
        Request::ProxyCallAllThenSpin { calls } => {
            handle_proxy_call_all_then_spin(host, calls).await
        }
        Request::ProxyCallThenWork { call } => handle_proxy_call_then_work(host, call).await,
        Request::ProxyCallAllSeq { batches } => handle_proxy_call_all_seq(host, batches).await,
        Request::ReadConfig { key } => {
            let value = AppAppConfig::get(host, key).await.map_err(fmt_err)?;
            Ok(json!({ "value": value }))
        }
        Request::ReadConfigSection { prefix } => {
            let entries = host.get_section(prefix).await.map_err(fmt_err)?;
            Ok(json!({ "entries": entries }))
        }
        Request::RevealSecret { key } => {
            let res = host.reveal(key).await;
            match res {
                Ok(bytes) => Ok(json!({ "secret": String::from_utf8_lossy(&bytes) })),
                Err(e) => Ok(json!({ "error": fmt_err(e) })),
            }
        }
        Request::WsSend { conn, body } => {
            let res = AppWebSocket::send(host, conn, body.into_bytes(), FrameKind::Text).await;
            match res {
                Ok(()) => Ok(json!({ "sent": true })),
                Err(e) => Ok(json!({ "error": e })),
            }
        }
        Request::ReadWsLog => {
            ensure_collection(host, WS_LOG).await?;
            let page = host
                .query(WS_LOG.into(), QueryOptions { filter: None, limit: Some(100), cursor: None })
                .await
                .map_err(fmt_err)?;
            let events: Vec<serde_json::Value> = page
                .records
                .into_iter()
                .filter_map(|r| serde_json::from_slice(&r.payload).ok())
                .collect();
            Ok(json!({ "events": events }))
        }
        Request::ReadHttpStore => {
            ensure_collection(host, HTTP_STORE).await?;
            let page = host
                .query(
                    HTTP_STORE.into(),
                    QueryOptions { filter: None, limit: Some(100), cursor: None },
                )
                .await
                .map_err(fmt_err)?;
            let entries: Vec<serde_json::Value> = page
                .records
                .into_iter()
                .map(|r| {
                    json!({
                        "id": r.id,
                        "payload": String::from_utf8_lossy(&r.payload),
                    })
                })
                .collect();
            Ok(json!({ "entries": entries }))
        }
        Request::SignAsService { draft } => {
            let signed_json = host.sign_record(draft, Principal::Service).await.map_err(fmt_err)?;
            Ok(json!(signed_json))
        }
        Request::SignAsDelegated { draft, delegation_json } => {
            let signed_json = host
                .sign_record(draft, Principal::Delegated(delegation_json))
                .await
                .map_err(fmt_err)?;
            Ok(json!(signed_json))
        }
        Request::SigningIdentity => {
            let id = host.signing_identity().await.map_err(fmt_err)?;
            Ok(json!({
                "signing_did": id.signing_did,
                "pubkey_hex": id.pubkey_hex,
                "owner_did": id.owner_did,
            }))
        }
        Request::FreshSalts { count } => {
            let salts = host.fresh_salts(count).await.map_err(fmt_err)?;
            Ok(json!({ "salts": salts }))
        }
        Request::RevokedKeys { master } => match host.revoked_keys(master).await {
            Ok(anchor) => Ok(json!({ "anchor": anchor })),
            Err(e) => Ok(json!({ "err": e })),
        },
        Request::CheckDepositProof { proof, interface_name } => {
            use syneroym_app_host::types::deposit_proofs::{FinalOutcome, KeyStatus};
            let key_label = |status: KeyStatus| match status {
                KeyStatus::Good => "good",
                KeyStatus::Unknown => "unknown",
            };
            match host.check_deposit_proof(proof, interface_name).await {
                Ok(checked) => Ok(json!({
                    "checked": {
                        "destination": checked.destination,
                        "sender": checked.sender,
                        "mailbox": checked.mailbox,
                        "stored_at_secs": checked.stored_at_secs,
                        "sent_at_secs": checked.sent_at_secs,
                        "request": checked.request,
                        "sender_key_status": key_label(checked.sender_key_status),
                        "final_receipt": checked.final_receipt.map(|final_receipt| json!({
                            "outcome": match final_receipt.outcome {
                                FinalOutcome::Delivered => json!({ "delivered": true }),
                                FinalOutcome::Rejected(code) => json!({ "rejected": code }),
                            },
                            "at_secs": final_receipt.at_secs,
                            "key_status": key_label(final_receipt.key_status),
                        })),
                    }
                })),
                Err(code) => Ok(json!({ "err": code })),
            }
        }
        Request::VerifyRecord { signed_json, now_secs } => {
            let env: Envelope = serde_json::from_str(&signed_json).map_err(fmt_err)?;
            let check_now = now_secs.unwrap_or(env.issued_at_secs);
            let rec =
                signed_record::verify(&env, &VerifyOptions::new(check_now)).map_err(fmt_err)?;
            Ok(json!({
                "record_id": rec.record_id,
                "signer_did": rec.signer_did,
                "asserter_did": rec.issuer,
                "subject": rec.subject,
                "payload": rec.payload,
                "supersedes": rec.supersedes,
                "valid": true,
            }))
        }
        Request::CallerOrigin => {
            let arm = match AppInvocation::caller(host).await {
                CallerOrigin::Internal => json!({ "arm": "internal" }),
                CallerOrigin::Verified(did) => json!({ "arm": "verified", "did": did }),
                CallerOrigin::Anonymous => json!({ "arm": "anonymous" }),
            };
            Ok(arm)
        }
        Request::Delivery => {
            let answer = match AppInvocation::delivery(host).await {
                Some(delivery) => json!({
                    "mailbox": delivery.mailbox,
                    "stored_at_secs": delivery.stored_at_secs,
                }),
                None => json!({ "delivery": null }),
            };
            ensure_collection(host, DELIVERY_LOG).await?;
            host.put(
                DELIVERY_LOG.into(),
                RecordWriteValue {
                    id: "last".to_string(),
                    payload: answer.to_string().into_bytes(),
                },
            )
            .await
            .map_err(fmt_err)?;
            Ok(answer)
        }
        Request::ServiceId => {
            let service_id = AppInvocation::service_id(host).await;
            Ok(json!({ "service_id": service_id }))
        }
        Request::ReadDelivery => {
            ensure_collection(host, DELIVERY_LOG).await?;
            let found = AppDataLayer::get(host, DELIVERY_LOG.into(), "last".to_string())
                .await
                .map_err(fmt_err)?;
            Ok(match found {
                Some(record) => json!({
                    "delivery": serde_json::from_slice::<serde_json::Value>(&record.payload)
                        .unwrap_or_default(),
                }),
                None => json!({ "delivery": null }),
            })
        }
        Request::TrackedEnqueue {
            name,
            interface,
            method,
            params,
            idempotency_key,
            deposit_first,
            retry_until_secs,
        } => {
            let params = if params.trim().is_empty() { "{}".to_string() } else { params };
            host.enqueue_tracked(
                CallTarget::Service(name),
                interface,
                method,
                params,
                Some(CallOptions {
                    protocol: None,
                    idempotent: false,
                    timeout_ms: None,
                    routing_key: None,
                    idempotency_key: Some(idempotency_key),
                }),
                QueueOptions { deposit_first, retry_until_secs },
            )
            .await
            .map_err(fmt_err)?;
            Ok(json!({ "enqueued": true }))
        }
        Request::TrackedStatus { idempotency_key } => {
            let status = host.queued_status(idempotency_key).await.map_err(fmt_err)?;
            Ok(json!({ "status": status }))
        }
        Request::TrackedCall { name, idempotency_key, deposit_first, retry_until_secs } => {
            let queued = host
                .enqueue_tracked(
                    CallTarget::Service(name),
                    "syneroym-test:dual-build-fixture/test-driver@0.1.0".to_string(),
                    "run".to_string(),
                    "{}".to_string(),
                    Some(CallOptions {
                        protocol: None,
                        idempotent: false,
                        timeout_ms: None,
                        routing_key: None,
                        idempotency_key: Some(idempotency_key.clone()),
                    }),
                    QueueOptions { deposit_first, retry_until_secs },
                )
                .await
                .map_err(fmt_err);
            let status = host.queued_status(idempotency_key).await.map_err(fmt_err)?;
            Ok(json!({
                "enqueued": queued.is_ok(),
                "status": status,
            }))
        }
        Request::TranslationTargets => Ok(json!({ "targets": host.supported_targets().await })),
        Request::DetectLanguage { text } => match host.detect_language(text).await {
            Ok(found) => Ok(json!({ "detected": found })),
            Err(e) => Ok(json!({ "err": e })),
        },
        Request::Translate { text, source_lang, target_lang } => {
            match host.translate(text, source_lang, target_lang).await {
                Ok(done) => Ok(json!({ "translated": done })),
                Err(e) => Ok(json!({ "err": e })),
            }
        }
    }
}

fn outcomes_json<E: fmt::Debug>(outcomes: Vec<Result<String, E>>) -> Vec<serde_json::Value> {
    outcomes
        .into_iter()
        .map(|r| match r {
            Ok(text) => json!({ "ok": text }),
            Err(e) => json!({ "err": fmt_err(e) }),
        })
        .collect()
}

async fn handle_proxy_call_all<H: AppHost>(
    host: &H,
    calls: Vec<FixtureCall>,
) -> Result<serde_json::Value, String> {
    let requests = calls.into_iter().map(FixtureCall::into_call_request).collect();
    match host.call_all(requests).await {
        Ok(outcomes) => Ok(json!({ "outcomes": outcomes_json(outcomes) })),
        Err(e) => Ok(json!({ "refused": fmt_err(e) })),
    }
}

async fn handle_proxy_call_all_then_spin<H: AppHost>(
    host: &H,
    calls: Vec<FixtureCall>,
) -> Result<serde_json::Value, String> {
    let requests = calls.into_iter().map(FixtureCall::into_call_request).collect();
    let _ = host.call_all(requests).await;
    loop {
        hint::black_box(());
    }
}

async fn handle_proxy_call_then_work<H: AppHost>(
    host: &H,
    call: FixtureCall,
) -> Result<serde_json::Value, String> {
    let req = call.into_call_request();
    let res = host.call(req.target, req.interface, req.method, req.params, req.options).await;
    let mut acc: u64 = 0;
    for i in 0..10_000_000 {
        acc = acc.wrapping_add(i);
        hint::black_box(acc);
    }
    match res {
        Ok(v) => Ok(json!({ "result": v, "acc": acc })),
        Err(e) => Ok(json!({ "error": fmt_err(e), "acc": acc })),
    }
}

async fn handle_proxy_call_all_seq<H: AppHost>(
    host: &H,
    batches: Vec<Vec<FixtureCall>>,
) -> Result<serde_json::Value, String> {
    let mut all_batch_results = Vec::with_capacity(batches.len());
    for calls in batches {
        let requests = calls.into_iter().map(FixtureCall::into_call_request).collect();
        match host.call_all(requests).await {
            Ok(outcomes) => {
                all_batch_results.push(json!({ "outcomes": outcomes_json(outcomes) }));
            }
            Err(e) => {
                all_batch_results.push(json!({ "refused": fmt_err(e) }));
            }
        }
    }
    Ok(json!({ "batches": all_batch_results }))
}

async fn handle_text_search<H: AppHost>(host: &H) -> Result<serde_json::Value, String> {
    let _ = host.drop_collection("text_scratch".into()).await;
    host.create_collection(CollectionSchema {
        name: "text_scratch".to_string(),
        indexes: vec![],
        text_fields: vec!["title".to_string()],
    })
    .await
    .map_err(fmt_err)?;

    let rows =
        [("t1", "नल वाला"), ("t2", "Chennai plumber"), ("t3", "ek do teen"), ("t4", "சென்னை வாலா")];
    for (id, title) in rows {
        host.put(
            "text_scratch".into(),
            RecordWriteValue {
                id: id.to_string(),
                payload: format!(r#"{{"title":"{title}"}}"#).into_bytes(),
            },
        )
        .await
        .map_err(fmt_err)?;
    }

    let queries = [
        r#"{"title": {"$search": "वाला"}}"#,
        r#"{"title": {"$search": "PLUMB"}}"#,
        r#"{"title": {"$search": "ek teen"}}"#,
        r#"{"title": {"$search": "வாலா"}}"#,
        r#"{"title": {"$search": "nal"}}"#,
    ];
    let mut results = Vec::new();
    for q in queries {
        let page = host
            .query(
                "text_scratch".into(),
                QueryOptions { filter: Some(q.to_string()), limit: Some(10), cursor: None },
            )
            .await
            .map_err(fmt_err)?;
        let ids: Vec<String> = page.records.into_iter().map(|r| r.id).collect();
        results.push(ids);
    }
    Ok(json!(results))
}
