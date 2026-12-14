use serde_json::json;
use syneroym_app_host::types::{
    invocation::CallerOrigin,
    revocations::{AnchorRevocations, RevocationReadError, RevocationReason, RevokedKey},
};
use syneroym_roym_core::{
    backup::ImportInput,
    clock,
    deal::LocalText,
    eep::{
        self, AcknowledgedType, Cause, EepAcknowledgementPayload, EepPayload, EepStatus, Origin,
        requests::{EepDemandPayload, REDEMPTION_NOTICE_SECS},
    },
    envelope::{Request, Response},
    intent::{self, IntentKind, IntentStatus},
    lang::LangTag,
    method::NoParams,
    record::{Envelope, RECORD_EEP, RecordDraft},
    testing::TestHost,
};

use crate::app::{
    self, backup,
    catch_up::{CatchUp, try_catch_up},
    store::{
        self, EEPS, ForkRow, RESTORE_LATEST_ID, RestoreRow, SETTINGS, VersionRow, fork_key,
        version_key,
    },
    tests::{
        Person, error_code, holder_did, issue_to, person, person_cert_at, stored_ids,
        stored_versions,
    },
};

fn sign_version(issuer: &Person, payload: &EepPayload, issued_at_secs: u64) -> String {
    let draft = RecordDraft {
        version: 1,
        record_type: RECORD_EEP.to_string(),
        subject: payload.eep_id.clone(),
        payload: json!(payload),
        expires_at_secs: Some(payload.expires_at_secs),
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(
        draft,
        issuer.master_did.clone(),
        Some(issuer.cert_json.clone()),
        issued_at_secs,
    )
    .unwrap();
    env.attach_signature(z32::encode(&issuer.service_key.sign(&bytes).to_bytes())).unwrap();
    env.to_json().unwrap()
}

fn sign_ack(holder: &Person, version_env: &str, issued_at_secs: u64) -> String {
    let ver = Envelope::from_json(version_env).unwrap();
    let payload: EepPayload = serde_json::from_value(ver.payload.clone()).unwrap();
    let ack = EepAcknowledgementPayload {
        acknowledges: ver.record_id().unwrap(),
        record_type: AcknowledgedType::Eep,
        eep_id: payload.eep_id,
        version: payload.version,
        issuer_did: payload.issuer_did,
        holder_did: payload.holder_did,
    };
    let draft = RecordDraft {
        version: 1,
        record_type: "eep-acknowledgement".to_string(),
        subject: ack.acknowledges.clone(),
        payload: json!(ack),
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(
        draft,
        holder.master_did.clone(),
        Some(holder.cert_json.clone()),
        issued_at_secs,
    )
    .unwrap();
    env.attach_signature(z32::encode(&holder.service_key.sign(&bytes).to_bytes())).unwrap();
    env.to_json().unwrap()
}

fn sign_offering(issuer: &Person, issued_at_secs: u64) -> String {
    let intent_id = intent::derive_intent_id(&issuer.master_did, IntentKind::Offer, "tea").unwrap();
    let payload = json!({
        "intent_id": intent_id,
        "kind": "offer",
        "slug": "tea",
        "title": "Tea",
        "summary": "Hot tea",
        "lang": "en",
        "categories": ["food"],
        "conversation_address": "did:key:roym-conv-issuer",
        "status": "active",
    });
    let draft = RecordDraft {
        version: 1,
        record_type: "intent".to_string(),
        subject: intent_id,
        payload,
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(
        draft,
        issuer.master_did.clone(),
        Some(issuer.cert_json.clone()),
        issued_at_secs,
    )
    .unwrap();
    env.attach_signature(z32::encode(&issuer.service_key.sign(&bytes).to_bytes())).unwrap();
    env.to_json().unwrap()
}

fn sign_demand(holder: &Person, version_env: &str, offering_env: &str, issued_at: u64) -> String {
    let ver = Envelope::from_json(version_env).unwrap();
    let offer = Envelope::from_json(offering_env).unwrap();
    let payload = EepDemandPayload {
        eep_id: ver.payload["eep_id"].as_str().unwrap().to_string(),
        version: ver.payload["version"].as_u64().unwrap() as u32,
        eep_record: ver.record_id().unwrap(),
        issuer_did: ver.payload["issuer_did"].as_str().unwrap().to_string(),
        intent_id: offer.payload["intent_id"].as_str().unwrap().to_string(),
        intent_record: offer.record_id().unwrap(),
        variant_id: None,
        note: Some(LocalText::plain(LangTag::parse("en").unwrap(), "Please")),
        conversation_address: "did:key:roym-conv-holder".to_string(),
        reply_to: holder.address(),
        answer_by_secs: issued_at + REDEMPTION_NOTICE_SECS,
    };
    let draft = RecordDraft {
        version: 1,
        record_type: "eep-demand".to_string(),
        subject: payload.eep_id.clone(),
        payload: json!(payload),
        expires_at_secs: Some(payload.answer_by_secs),
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(
        draft,
        holder.master_did.clone(),
        Some(holder.cert_json.clone()),
        issued_at,
    )
    .unwrap();
    env.attach_signature(z32::encode(&holder.service_key.sign(&bytes).to_bytes())).unwrap();
    env.to_json().unwrap()
}

fn set_good_anchor(host: &TestHost, master: &str, now: u64) {
    host.set_anchor(master, Ok(AnchorRevocations { entries: vec![], signed_at_secs: now }));
}

fn make_eep_payload(
    issuer: &Person,
    holder: &str,
    version: u32,
    prior: Option<String>,
    now: u64,
) -> EepPayload {
    let eep_id = eep::eep_id(
        &issuer.master_did,
        &Origin::Issued { agreement: "rec_agr_1", commitment_id: "c1" },
    )
    .unwrap();
    let cause = if version == 1 {
        Cause::Issued { agreement: "rec_agr_1".to_string(), commitment_id: "c1".to_string() }
    } else {
        Cause::Reinstated { agreement: "rec_agr_1".to_string(), commitment_id: "c1".to_string() }
    };
    EepPayload {
        eep_id,
        version,
        prior,
        status: EepStatus::Live,
        issuer_did: issuer.master_did.clone(),
        holder_did: holder.to_string(),
        issuer_address: issuer.address(),
        currency: "INR".to_string(),
        face_value_minor: 20_000,
        expires_at_secs: now + 86_400 * 30,
        transferable: true,
        cause,
    }
}

#[tokio::test]
async fn no_restore_row_reads_only_settings_with_zero_eeps_scans_and_zero_anchors() {
    let alice = person();
    let bob = holder_did();
    let now = clock::now_secs();
    let p1 = make_eep_payload(&alice, &bob, 1, None, now);
    let w = sign_version(&alice, &p1, now - 50);

    let queries_before = alice.host.queries().len();
    let anchors_before = alice.host.anchor_reads();
    let out = try_catch_up(&alice.host, &w, now).await.unwrap();
    assert!(matches!(out, CatchUp::NotNewer));
    assert_eq!(alice.host.queries().len(), queries_before, "no eeps scan without restore:latest");
    assert_eq!(alice.host.anchor_reads(), anchors_before);
}

#[tokio::test]
async fn catch_up_rules_one_to_five_and_unknown_anchor_retry_later() {
    let now = clock::now_secs();
    let alice = person_cert_at(now - 500);
    let bob = person_cert_at(now - 500);
    let backup_at = now - 200;
    let restored_at = now - 10;
    alice.host.set_storage_row(
        SETTINGS,
        RESTORE_LATEST_ID,
        &RestoreRow { backup_at_secs: backup_at, restored_at_secs: restored_at },
    );

    // Rule 1: another issuer's record is NotNewer.
    let other_payload = make_eep_payload(&bob, &alice.master_did, 1, None, now);
    let other_w = sign_version(&bob, &other_payload, now - 100);
    assert!(matches!(try_catch_up(&alice.host, &other_w, now).await.unwrap(), CatchUp::NotNewer));

    // Rule 2: issued at or before backup_at -> Refused(VersionUnknown).
    let p1 = make_eep_payload(&alice, &bob.master_did, 1, None, now);
    let at_backup = sign_version(&alice, &p1, backup_at);
    assert!(matches!(try_catch_up(&alice.host, &at_backup, now).await.unwrap(), CatchUp::Refused));

    // Rule 3: issued at or after restored_at -> Refused.
    let at_restore = sign_version(&alice, &p1, restored_at);
    assert!(matches!(try_catch_up(&alice.host, &at_restore, now).await.unwrap(), CatchUp::Refused));

    // Rule 4a: unreadable anchor -> RetryLater, stores nothing.
    let valid_w = sign_version(&alice, &p1, now - 100);
    assert!(matches!(try_catch_up(&alice.host, &valid_w, now).await.unwrap(), CatchUp::RetryLater));
    assert!(stored_versions(&alice.host).is_empty());

    // Rule 4b: revoked effective at or before w.issued_at -> Refused.
    alice.host.set_anchor(
        &alice.master_did,
        Ok(AnchorRevocations {
            entries: vec![RevokedKey {
                key: alice.service_did.clone(),
                revoked_at_secs: now - 50,
                effective_from_secs: now - 100,
                reason: RevocationReason::Retired,
            }],
            signed_at_secs: now,
        }),
    );
    assert!(matches!(try_catch_up(&alice.host, &valid_w, now).await.unwrap(), CatchUp::Refused));
    assert!(stored_versions(&alice.host).is_empty());

    // Rule 4 passes with clean anchor: accepted and marked caught_up.
    set_good_anchor(&alice.host, &alice.master_did, now);
    assert!(matches!(try_catch_up(&alice.host, &valid_w, now).await.unwrap(), CatchUp::Accepted));
    let stored = stored_versions(&alice.host);
    assert_eq!(stored.len(), 1);
    assert!(stored[0].caught_up);

    // Rule 5: if a newer own version was signed after restore, catch-up refuses.
    let p2_post = make_eep_payload(&alice, &bob.master_did, 2, Some("rec_p1".into()), now);
    let post_restore_env = sign_version(&alice, &p2_post, restored_at + 1);
    alice.host.set_storage_row(
        EEPS,
        &version_key(&p2_post.eep_id, 2),
        &VersionRow {
            envelope: post_restore_env,
            eep_id: p2_post.eep_id.clone(),
            version: 2,
            holder_did: bob.master_did.clone(),
            status: "live".to_string(),
            expires_at_secs: p2_post.expires_at_secs,
            issued_at_secs: restored_at + 1,
            revocation: "good".to_string(),
            caught_up: false,
        },
    );
    let p3_stale = make_eep_payload(&alice, &bob.master_did, 3, Some("rec_p2".into()), now);
    let stale_w = sign_version(&alice, &p3_stale, now - 90);
    let stale_id = Envelope::from_json(&stale_w).unwrap().record_id().unwrap();
    assert!(matches!(try_catch_up(&alice.host, &stale_w, now).await.unwrap(), CatchUp::Refused));
    let fork_key = fork_key(&p3_stale.eep_id, 3, &stale_id);
    assert!(stored_ids(&alice.host, EEPS).contains(&fork_key));
    let fork: ForkRow = alice
        .host
        .stored_rows(EEPS)
        .into_iter()
        .find(|(id, _)| id == &fork_key)
        .map(|(_, payload)| serde_json::from_slice(&payload).unwrap())
        .expect("the rule 5 row");
    assert_eq!(fork.version, 3, "the stale holder version");
    assert_eq!(fork.existing_version, 2, "the issuer's newer chain");
}

#[tokio::test]
async fn acknowledge_catches_up_before_eep_unknown() {
    let now = clock::now_secs();
    let alice = person_cert_at(now - 500);
    let bob = person_cert_at(now - 500);
    alice.use_service_id();
    set_good_anchor(&alice.host, &alice.master_did, now);
    set_good_anchor(&alice.host, &bob.master_did, now);

    // Alice restores an older backup: restore:latest covers [now - 200, now - 10].
    alice.host.set_storage_row(
        SETTINGS,
        RESTORE_LATEST_ID,
        &RestoreRow { backup_at_secs: now - 200, restored_at_secs: now - 10 },
    );

    let p1 = make_eep_payload(&alice, &bob.master_did, 1, None, now);
    let v1_env = sign_version(&alice, &p1, now - 100);
    let ack1 = sign_ack(&bob, &v1_env, now - 90);
    alice.host.set_caller_origin(CallerOrigin::Verified("did:key:zCaller".to_string()));
    let resp = app::invoke(
        &alice.host,
        Request {
            method: "obligation.acknowledge".to_string(),
            params: json!({ "acknowledgements": [ack1], "versions": [v1_env] }),
        },
    )
    .await;
    assert!(resp.error.is_none(), "acknowledge catch-up failed: {resp:?}");
    assert_eq!(stored_versions(&alice.host).len(), 1);
    assert!(stored_versions(&alice.host)[0].caught_up);
}

fn install_offering(issuer: &Person, now: u64) -> String {
    let offering = sign_offering(issuer, now - 150);
    let env = Envelope::from_json(&offering).unwrap();
    let offer_id = env.payload["intent_id"].as_str().unwrap().to_string();
    let offer_rec = env.record_id().unwrap();
    let offering_copy = offering.clone();
    issuer.host.on_call("catalog", "intent.get", move |_| {
        Ok(json!({
            "result": {
                "envelope": offering_copy,
                "record_id": offer_rec,
                "intent_id": offer_id,
                "kind": IntentKind::Offer,
                "status": IntentStatus::Active,
                "updated_at_secs": now,
            }
        })
        .to_string())
    });
    offering
}

fn issued_v1(issuer: &Person, holder: &str, agreement: &str, now: u64) -> EepPayload {
    EepPayload {
        eep_id: eep::eep_id(&issuer.master_did, &Origin::Issued { agreement, commitment_id: "c1" })
            .unwrap(),
        version: 1,
        prior: None,
        status: EepStatus::Live,
        issuer_did: issuer.master_did.clone(),
        holder_did: holder.to_string(),
        issuer_address: issuer.address(),
        currency: "INR".to_string(),
        face_value_minor: 15_000,
        expires_at_secs: now + 86_400 * 30,
        transferable: true,
        cause: Cause::Issued { agreement: agreement.to_string(), commitment_id: "c1".to_string() },
    }
}

#[tokio::test]
async fn demand_catches_up_before_not_holder_and_retries_unknown_anchor() {
    let now = clock::now_secs();
    let alice = person_cert_at(now - 500);
    let bob = person_cert_at(now - 500);
    let carol = person_cert_at(now - 500);
    alice.use_service_id();
    set_good_anchor(&alice.host, &alice.master_did, now);
    set_good_anchor(&alice.host, &bob.master_did, now);
    alice.host.set_storage_row(
        SETTINGS,
        RESTORE_LATEST_ID,
        &RestoreRow { backup_at_secs: now - 200, restored_at_secs: now - 10 },
    );
    alice.host.set_caller_origin(CallerOrigin::Verified("did:key:zCaller".to_string()));

    let p_eep2 = issued_v1(&alice, &bob.master_did, "rec_agr_2", now);
    let eep2_env = sign_version(&alice, &p_eep2, now - 100);
    let offering = install_offering(&alice, now);

    // Non-holder demand is still refused with not-holder before catch-up stores
    // anything.
    let bad_demand = sign_demand(&carol, &eep2_env, &offering, now - 50);
    let resp = app::invoke(
        &alice.host,
        Request {
            method: "obligation.demand".to_string(),
            params: json!({ "demand": bad_demand, "version": eep2_env }),
        },
    )
    .await;
    assert_eq!(error_code(&resp), "not-holder");
    assert_eq!(stored_versions(&alice.host).len(), 0, "not-holder must not catch up");

    // Holder demand catches up eep2 and stores the demand.
    let good_demand = sign_demand(&bob, &eep2_env, &offering, now - 50);
    let resp = app::invoke(
        &alice.host,
        Request {
            method: "obligation.demand".to_string(),
            params: json!({ "demand": good_demand, "version": eep2_env }),
        },
    )
    .await;
    assert!(resp.error.is_none(), "demand catch-up failed: {resp:?}");
    assert_eq!(stored_versions(&alice.host).len(), 1);

    // 3. Unknown anchor on demand catch-up answers retry-later and stores nothing.
    let p_eep3 = issued_v1(&alice, &bob.master_did, "rec_agr_3", now);
    let eep3_env = sign_version(&alice, &p_eep3, now - 100);
    let demand3 = sign_demand(&bob, &eep3_env, &offering, now - 50);
    alice
        .host
        .set_anchor(&alice.master_did, Err(RevocationReadError::Unreadable("offline".to_string())));
    let resp: Response = app::invoke(
        &alice.host,
        Request {
            method: "obligation.demand".to_string(),
            params: json!({ "demand": demand3, "version": eep3_env }),
        },
    )
    .await;
    assert_eq!(error_code(&resp), "retry-later");
    assert_eq!(stored_versions(&alice.host).len(), 1);
}

#[tokio::test]
async fn backup_import_writes_restore_latest_in_settings() {
    let alice = person();
    let bob = holder_did();
    let issued = issue_to(&alice, &bob).await;
    let bundle = backup::export(&alice.host, NoParams {}).await.unwrap();
    let ver_id = version_key(
        Envelope::from_json(&issued.envelope).unwrap().payload["eep_id"].as_str().unwrap(),
        1,
    );
    alice.host.remove_storage_row(EEPS, &ver_id);
    backup::import(&alice.host, ImportInput { bundle }).await.unwrap();
    let latest =
        store::get_row::<_, RestoreRow>(&alice.host, SETTINGS, RESTORE_LATEST_ID).await.unwrap();
    assert!(latest.is_some());
}
