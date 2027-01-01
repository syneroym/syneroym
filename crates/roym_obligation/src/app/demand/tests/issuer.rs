use serde_json::json;
use syneroym_app_host::types::{
    invocation::{CallerOrigin, DeliveryInfo},
    revocations::{AnchorRevocations, RevocationReason, RevokedKey},
};
use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::{
    clock,
    deal::LocalText,
    eep::{
        self, Cause, EepPayload, Origin,
        requests::{DeclineCode, EepDeclinePayload, EepDemandPayload, REDEMPTION_NOTICE_SECS},
    },
    envelope::{Request, Response},
    intent::{IntentKind, IntentStatus},
    lang::LangTag,
    method::{
        NoParams,
        obligation::{
            DeliverInput, DemandDeclineInput, DemandGetInput, DemandSendInput, IssuedIn,
            ResolveReturnInput, ReturnOutcome,
        },
    },
    record::{Envelope, RECORD_EEP, RecordDraft},
    testing::TestHost,
};

use super::{setup_held_eep, sign_intent};
use crate::app::{
    self, claim, demand, drive, issue, receive, resolve,
    store::{
        AckRow, COUNTERS, DeclineRow, EEPS, HELD, HolderDemandRow, OUTBOX, OutRow, VersionRow,
        decline_key, demand_key, issuer_demand_key, out_key, pending_decline_key, poll_outbox_key,
        version_key,
    },
    tests::{
        AGREEMENT, COMMITMENT, Person, claim_input_for, error_code, issue_input, issue_to, person,
        stored_ids,
    },
};

fn stub_catalog_intent(host: &TestHost, kind: IntentKind, status: IntentStatus, envelope: &str) {
    let env = envelope.to_string();
    let rec_id = Envelope::from_json(envelope).unwrap().record_id().unwrap();
    let intent_id =
        Envelope::from_json(envelope).unwrap().payload["intent_id"].as_str().unwrap().to_string();
    host.on_call("catalog", "intent.get", move |_| {
        Ok(json!({
            "result": {
                "envelope": env,
                "record_id": rec_id,
                "intent_id": intent_id,
                "kind": kind,
                "status": status,
                "updated_at_secs": clock::now_secs(),
            }
        })
        .to_string())
    });
}

async fn invoke_wire(host: &TestHost, caller: &str, demand: &str, version: &str) -> Response {
    host.set_caller_origin(CallerOrigin::Verified(caller.to_string()));
    app::invoke(
        host,
        Request {
            method: "obligation.demand".to_string(),
            params: json!({ "demand": demand, "version": version }),
        },
    )
    .await
}

fn sign_demand_from(
    holder: &Person,
    version_env: &str,
    intent_env: &str,
    issued_at: u64,
) -> String {
    let ver = Envelope::from_json(version_env).unwrap();
    let ver_id = ver.record_id().unwrap();
    let intent = Envelope::from_json(intent_env).unwrap();
    let intent_id = intent.payload["intent_id"].as_str().unwrap().to_string();
    let payload = EepDemandPayload {
        eep_id: ver.payload["eep_id"].as_str().unwrap().to_string(),
        version: ver.payload["version"].as_u64().unwrap() as u32,
        eep_record: ver_id,
        issuer_did: ver.payload["issuer_did"].as_str().unwrap().to_string(),
        intent_id,
        intent_record: intent.record_id().unwrap(),
        variant_id: None,
        note: None,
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

fn sign_eep_from(issuer: &Person, payload: &EepPayload, issued_at: u64) -> String {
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
        issued_at,
    )
    .unwrap();
    env.attach_signature(z32::encode(&issuer.service_key.sign(&bytes).to_bytes())).unwrap();
    env.to_json().unwrap()
}

#[tokio::test]
async fn issuer_demand_checks_shape_pure_crypto_and_unknown_eep_before_anchor_reads() {
    let (alice, bob, card, eep_id) = setup_held_eep().await;
    let carol = person();
    let offering = sign_intent(&alice, IntentKind::Offer, "tea", None, None);
    stub_catalog_intent(&alice.host, IntentKind::Offer, IntentStatus::Active, &offering);

    // 1. Junk shape: zero anchor reads.
    let before = alice.host.anchor_reads();
    let resp = invoke_wire(&alice.host, "did:key:zCaller", "{}", "{}").await;
    assert_eq!(error_code(&resp), "eep-invalid");
    assert_eq!(alice.host.anchor_reads(), before);

    // 3a. Bad signature with unknown DID: zero anchor reads.
    let valid_d = sign_demand_from(&bob, &card, &offering, clock::now_secs());
    let mut bad_sig: serde_json::Value = serde_json::from_str(&valid_d).unwrap();
    bad_sig["signature"] = json!("invalid_sig");
    let before = alice.host.anchor_reads();
    let resp = invoke_wire(&alice.host, "did:key:zCaller", &bad_sig.to_string(), &card).await;
    assert_eq!(error_code(&resp), "eep-invalid");
    assert_eq!(alice.host.anchor_reads(), before);

    // 3a. Signed by non-holder (`carol` instead of `bob`): `not-holder`, error
    // only, zero anchors.
    let carol_d = sign_demand_from(&carol, &card, &offering, clock::now_secs());
    let before = alice.host.anchor_reads();
    let resp = invoke_wire(&alice.host, "did:key:zCaller", &carol_d, &card).await;
    assert_eq!(error_code(&resp), "not-holder");
    assert_eq!(alice.host.anchor_reads(), before);
    assert!(!stored_ids(&alice.host, EEPS).iter().any(|id| id.starts_with("dmd:")));

    // 4. Unknown EEP (version signed by alice for another holder, removed from
    //    EEPS):
    // `eep-unknown`, error only, zero anchors.
    let mut missing_payload: EepPayload =
        serde_json::from_value(Envelope::from_json(&card).unwrap().payload).unwrap();
    let other_cause =
        Cause::Issued { agreement: "rec_other_agr".to_string(), commitment_id: "c99".to_string() };
    missing_payload.eep_id = eep::eep_id(
        &alice.master_did,
        &Origin::Issued { agreement: "rec_other_agr", commitment_id: "c99" },
    )
    .unwrap();
    missing_payload.cause = other_cause;
    let missing_ver = sign_eep_from(&alice, &missing_payload, clock::now_secs());
    let missing_d = sign_demand_from(&bob, &missing_ver, &offering, clock::now_secs());
    let before = alice.host.anchor_reads();
    let resp = invoke_wire(&alice.host, "did:key:zCaller", &missing_d, &missing_ver).await;
    assert_eq!(error_code(&resp), "eep-unknown");
    assert_eq!(alice.host.anchor_reads(), before);

    // 3b. Known EEP triggers revocation reads; compromised holder fails with
    // `eep-invalid`.
    let now = clock::now_secs();
    alice.host.set_anchor(
        &bob.master_did,
        Ok(AnchorRevocations {
            entries: vec![RevokedKey {
                key: bob.service_did.clone(),
                revoked_at_secs: now - 10,
                effective_from_secs: now - 10,
                reason: RevocationReason::Compromised,
            }],
            signed_at_secs: now,
        }),
    );
    let resp = invoke_wire(&alice.host, "did:key:zCaller", &valid_d, &card).await;
    assert_eq!(error_code(&resp), "eep-invalid");
    assert!(alice.host.anchor_reads() > before);

    // 5. Carried version bytes differ from stored version -> a fork is
    // recorded and the holder gets the signed decline `version-unknown`.
    alice.host.set_anchor(
        &bob.master_did,
        Ok(AnchorRevocations { entries: vec![], signed_at_secs: now }),
    );
    let alt_card = sign_eep_from(
        &alice,
        &serde_json::from_value(Envelope::from_json(&card).unwrap().payload).unwrap(),
        now + 1,
    );
    let alt_d = sign_demand_from(&bob, &alt_card, &offering, now + 1);
    let resp = invoke_wire(&alice.host, "did:key:zCaller", &alt_d, &alt_card).await;
    assert!(resp.error.is_none());
    assert!(!stored_ids(&alice.host, EEPS).iter().any(|id| id.starts_with("dmd:")));
    let _ = eep_id;
}

async fn assert_coded_decline(
    alice: &Person,
    reply_to: &str,
    demand_env: &str,
    ver_env: &str,
    expected: DeclineCode,
) {
    let d_id = Envelope::from_json(demand_env).unwrap().record_id().unwrap();
    let resp = invoke_wire(&alice.host, "did:key:zRelayNotBob", demand_env, ver_env).await;
    assert!(resp.error.is_none(), "{resp:?}");
    assert!(stored_ids(&alice.host, OUTBOX).contains(&pending_decline_key(&d_id)));
    drive::drive(&alice.host, NoParams {}).await.unwrap();
    let decl: DeclineRow = serde_json::from_slice(
        &alice
            .host
            .stored_rows(EEPS)
            .into_iter()
            .find(|(id, _)| id == &decline_key(&d_id))
            .unwrap()
            .1,
    )
    .unwrap();
    assert!(decl.coded);
    let decl_payload: EepDeclinePayload =
        serde_json::from_value(Envelope::from_json(&decl.envelope).unwrap().payload).unwrap();
    assert_eq!(decl_payload.code, Some(expected));
    assert_eq!(decl_payload.answers, d_id);
    let idemp = format!("{d_id}:decline");
    let out: OutRow = serde_json::from_slice(
        &alice.host.stored_rows(EEPS).into_iter().find(|(id, _)| id == &out_key(&idemp)).unwrap().1,
    )
    .unwrap();
    assert_eq!(out.target, reply_to, "must queue to demand.reply_to, not caller");
    assert!(stored_ids(&alice.host, OUTBOX).contains(&poll_outbox_key(&idemp)));
}

#[tokio::test]
async fn coded_declines_queue_to_reply_to_and_respect_daily_cap() {
    let alice = person();
    let bob = person();
    alice.use_service_id();
    bob.use_service_id();
    let mut long_life = issue_input(&bob.master_did);
    long_life.expires_in_secs = 14 * 24 * 60 * 60;
    let card_v1 = issue::issue(&alice.host, long_life).await.unwrap().envelope;
    let eep_id =
        Envelope::from_json(&card_v1).unwrap().payload["eep_id"].as_str().unwrap().to_string();
    let offering = sign_intent(&alice, IntentKind::Offer, "tea", None, None);
    stub_catalog_intent(&alice.host, IntentKind::Offer, IntentStatus::Active, &offering);
    let now = clock::now_secs();
    let reply_to = bob.address();

    // 1. Offering withdrawn.
    stub_catalog_intent(&alice.host, IntentKind::Offer, IntentStatus::Withdrawn, &offering);
    let d1 = sign_demand_from(&bob, &card_v1, &offering, now + 1);
    assert_coded_decline(&alice, &reply_to, &d1, &card_v1, DeclineCode::OfferingWithdrawn).await;
    stub_catalog_intent(&alice.host, IntentKind::Offer, IntentStatus::Active, &offering);

    // 2. Demand late (`reached_at > answer_by_secs`).
    let d_early = sign_demand_from(&bob, &card_v1, &offering, now + 2);
    let answer_by =
        Envelope::from_json(&d_early).unwrap().payload["answer_by_secs"].as_u64().unwrap();
    alice.host.set_delivery(Some(DeliveryInfo {
        mailbox: "did:key:zMbox".to_string(),
        stored_at_secs: answer_by + 1,
    }));
    assert_coded_decline(&alice, &reply_to, &d_early, &card_v1, DeclineCode::DemandLate).await;
    alice.host.set_delivery(None);

    // 3. EEP claimed.
    let c_in = claim_input_for("rec_claim_1", "c1", &card_v1, now + 1_000);
    claim::claim(&alice.host, c_in.clone()).await.unwrap();
    let d3 = sign_demand_from(&bob, &card_v1, &offering, now + 3);
    assert_coded_decline(&alice, &reply_to, &d3, &card_v1, DeclineCode::EepClaimed).await;

    // 4. EEP closed (and v1 superseded).
    claim::claim_confirm(&alice.host, c_in).await.unwrap();
    let card_v2 = resolve::resolve_return(
        &alice.host,
        ResolveReturnInput {
            agreement: "rec_claim_1".to_string(),
            commitment_id: "c1".to_string(),
            outcome: ReturnOutcome::Close,
            found_card: None,
        },
    )
    .await
    .unwrap()
    .envelope;
    let d4 = sign_demand_from(&bob, &card_v1, &offering, now + 4);
    assert_coded_decline(&alice, &reply_to, &d4, &card_v1, DeclineCode::VersionSuperseded).await;

    let d5 = sign_demand_from(&bob, &card_v2, &offering, now + 5);
    assert_coded_decline(&alice, &reply_to, &d5, &card_v2, DeclineCode::EepClosed).await;

    // Reset v2 -> live and test `eep-expired` + 5/day cap on (eep_id, v1).
    let mut ver1: VersionRow = serde_json::from_slice(
        &alice
            .host
            .stored_rows(EEPS)
            .into_iter()
            .find(|(id, _)| id == &version_key(&eep_id, 1))
            .unwrap()
            .1,
    )
    .unwrap();
    alice.host.remove_storage_row(EEPS, &version_key(&eep_id, 2));
    ver1.expires_at_secs = now - 1;
    alice.host.set_storage_row(EEPS, &version_key(&eep_id, 1), &ver1);
    let d6 = sign_demand_from(&bob, &card_v1, &offering, now + 6);
    assert_coded_decline(&alice, &reply_to, &d6, &card_v1, DeclineCode::EepExpired).await;

    // That was the 5th coded decline on (eep_id, 1); the 6th returns `decline-cap`
    // without touching the junk counter.
    let d7 = sign_demand_from(&bob, &card_v1, &offering, now + 7);
    let resp = invoke_wire(&alice.host, "did:key:zRelayNotBob", &d7, &card_v1).await;
    assert_eq!(error_code(&resp), "decline-cap");
    assert!(
        !alice.host.stored_rows(COUNTERS).into_iter().any(|(id, _)| id.starts_with("count:junk:"))
    );

    // After the UTC day bucket rolls over, a new coded decline on v1 succeeds.
    for (id, _) in alice.host.stored_rows(COUNTERS) {
        if id.starts_with("count:day:decline:") {
            alice.host.remove_storage_row(COUNTERS, &id);
        }
    }
    let d8 = sign_demand_from(&bob, &card_v1, &offering, now + 8);
    assert_coded_decline(&alice, &reply_to, &d8, &card_v1, DeclineCode::EepExpired).await;
}

#[tokio::test]
async fn stored_mailbox_time_accepts_demand_collected_after_expiry_or_answer_by() {
    let alice = person();
    let bob_master = Identity::generate().unwrap();
    let bob_did = substrate::derive_did_key(&bob_master.public_key());
    let card = issue_to(&alice, &bob_did).await.envelope;
    let ver_env = Envelope::from_json(&card).unwrap();
    let eep_id = ver_env.payload["eep_id"].as_str().unwrap().to_string();
    let offering = sign_intent(&alice, IntentKind::Offer, "tea", None, None);
    stub_catalog_intent(&alice.host, IntentKind::Offer, IntentStatus::Active, &offering);
    let now = clock::now_secs();

    // Mark version expired at wall clock `now - 1`, and demand's `answer_by`
    // at `now - 5`, while mailbox stored it at `now - 10`.
    let mut ver1: VersionRow = serde_json::from_slice(
        &alice
            .host
            .stored_rows(EEPS)
            .into_iter()
            .find(|(id, _)| id == &version_key(&eep_id, 1))
            .unwrap()
            .1,
    )
    .unwrap();
    ver1.expires_at_secs = now - 1;
    alice.host.set_storage_row(EEPS, &version_key(&eep_id, 1), &ver1);

    let intent_env = Envelope::from_json(&offering).unwrap();
    let d_issued_at = now - REDEMPTION_NOTICE_SECS - 5;
    let d_payload = EepDemandPayload {
        eep_id,
        version: 1,
        eep_record: ver_env.record_id().unwrap(),
        issuer_did: alice.master_did.clone(),
        intent_id: intent_env.payload["intent_id"].as_str().unwrap().to_string(),
        intent_record: intent_env.record_id().unwrap(),
        variant_id: None,
        note: None,
        conversation_address: "did:key:roym-conv-holder".to_string(),
        reply_to: format!("did:key:roym-obligation-{}", bob_did),
        answer_by_secs: d_issued_at + REDEMPTION_NOTICE_SECS,
    };
    let draft = RecordDraft {
        version: 1,
        record_type: "eep-demand".to_string(),
        subject: d_payload.eep_id.clone(),
        payload: json!(d_payload),
        expires_at_secs: Some(d_payload.answer_by_secs),
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(draft, bob_did.clone(), None, d_issued_at).unwrap();
    env.attach_signature(z32::encode(&bob_master.sign(&bytes).to_bytes())).unwrap();
    let d_env = env.to_json().unwrap();
    let d_id = Envelope::from_json(&d_env).unwrap().record_id().unwrap();

    alice.host.set_delivery(Some(DeliveryInfo {
        mailbox: "did:key:zMbox".to_string(),
        stored_at_secs: now - 10,
    }));

    let resp = invoke_wire(&alice.host, &bob_did, &d_env, &card).await;
    assert!(resp.error.is_none(), "{resp:?}");
    assert!(stored_ids(&alice.host, EEPS).contains(&issuer_demand_key(&d_id)));
    assert!(!stored_ids(&alice.host, EEPS).contains(&decline_key(&d_id)));
}

#[tokio::test]
async fn junk_limit_and_open_demand_repeat_are_enforced() {
    let (alice, bob, card, eep_id) = setup_held_eep().await;
    let offering = sign_intent(&alice, IntentKind::Offer, "tea", None, None);
    stub_catalog_intent(&alice.host, IntentKind::Offer, IntentStatus::Active, &offering);

    // 101 junk calls from 101 distinct callers: the 101st hits `rate-limited`.
    for _ in 0..100 {
        let key = Identity::generate().unwrap();
        let caller = substrate::derive_did_key(&key.public_key());
        assert_eq!(error_code(&invoke_wire(&alice.host, &caller, "{}", "{}").await), "eep-invalid");
    }
    let key = Identity::generate().unwrap();
    let caller = substrate::derive_did_key(&key.public_key());
    assert_eq!(error_code(&invoke_wire(&alice.host, &caller, "{}", "{}").await), "rate-limited");

    let sent1 = demand::send(
        &bob.host,
        DemandSendInput {
            eep_id,
            version: 1,
            intent_envelope: offering.clone(),
            variant_id: None,
            note: None,
            conversation_address: "did:key:roym-conv-bob".to_string(),
        },
    )
    .await
    .unwrap();
    let d1_row: HolderDemandRow = serde_json::from_slice(
        &bob.host
            .stored_rows(HELD)
            .into_iter()
            .find(|(id, _)| id == &demand_key(&sent1.record_id))
            .unwrap()
            .1,
    )
    .unwrap();
    assert!(
        invoke_wire(&alice.host, &bob.address(), &d1_row.envelope, &card).await.error.is_none()
    );
    // Repeat and second open demand store nothing new.
    assert!(
        invoke_wire(&alice.host, &bob.address(), &d1_row.envelope, &card).await.error.is_none()
    );
    let d2_env = sign_demand_from(&bob, &card, &offering, clock::now_secs() + 2);
    assert!(invoke_wire(&alice.host, &bob.address(), &d2_env, &card).await.error.is_none());
    let dmd_count =
        stored_ids(&alice.host, EEPS).into_iter().filter(|id| id.starts_with("dmd:")).count();
    assert_eq!(dmd_count, 1);
}

async fn send_and_deliver_demand(
    alice: &Person,
    bob: &Person,
    card: &str,
    eep_id: &str,
    offering: &str,
) -> String {
    let sent = demand::send(
        &bob.host,
        DemandSendInput {
            eep_id: eep_id.to_string(),
            version: 1,
            intent_envelope: offering.to_string(),
            variant_id: None,
            note: None,
            conversation_address: "did:key:roym-conv-bob".to_string(),
        },
    )
    .await
    .unwrap();
    let row: HolderDemandRow = serde_json::from_slice(
        &bob.host
            .stored_rows(HELD)
            .into_iter()
            .find(|(id, _)| id == &demand_key(&sent.record_id))
            .unwrap()
            .1,
    )
    .unwrap();
    assert!(invoke_wire(&alice.host, &bob.address(), &row.envelope, card).await.error.is_none());
    sent.record_id
}

#[tokio::test]
async fn person_decline_and_holder_deliver_round_trip_work() {
    let (alice, bob, card, eep_id) = setup_held_eep().await;
    let offering = sign_intent(&alice, IntentKind::Offer, "tea", None, None);
    stub_catalog_intent(&alice.host, IntentKind::Offer, IntentStatus::Active, &offering);

    let sent_id = send_and_deliver_demand(&alice, &bob, &card, &eep_id, &offering).await;

    // Person declines with reason; repeat is refused with `demand-answered`.
    demand::decline::decline(
        &alice.host,
        DemandDeclineInput {
            record_id: sent_id.clone(),
            reason: Some(LocalText::plain(LangTag::parse("en").unwrap(), "Out of stock")),
        },
    )
    .await
    .unwrap();
    let list = demand::list(&alice.host, NoParams {}).await.unwrap();
    assert_eq!(list.received.len(), 1);
    assert_eq!(list.received[0].state, "declined");
    assert_eq!(list.received[0].decline_send_state.as_deref(), Some("sent"));
    let got_issuer =
        demand::get(&alice.host, DemandGetInput { record_id: sent_id.clone() }).await.unwrap();
    assert_eq!(got_issuer.role, "issuer");
    let issued =
        IssuedIn { agreement: AGREEMENT.to_string(), commitment_id: COMMITMENT.to_string() };
    assert_eq!(got_issuer.issued_in.as_ref(), Some(&issued));
    assert_eq!(got_issuer.answer.as_ref().unwrap().kind, "decline");

    let err = demand::decline::decline(
        &alice.host,
        DemandDeclineInput { record_id: sent_id.clone(), reason: None },
    )
    .await
    .unwrap_err();
    assert_eq!(error_code(&err), "demand-answered");

    // Holder's deliver accepts decline only for its own demand and queues ack once.
    let decl_row: DeclineRow = serde_json::from_slice(
        &alice
            .host
            .stored_rows(EEPS)
            .into_iter()
            .find(|(id, _)| id == &decline_key(&sent_id))
            .unwrap()
            .1,
    )
    .unwrap();
    receive::deliver(
        &bob.host,
        DeliverInput {
            answers: Some("rec_wrong".to_string()),
            records: vec![decl_row.envelope.clone()],
        },
    )
    .await
    .unwrap();
    let holder_dem: HolderDemandRow = serde_json::from_slice(
        &bob.host
            .stored_rows(HELD)
            .into_iter()
            .find(|(id, _)| id == &demand_key(&sent_id))
            .unwrap()
            .1,
    )
    .unwrap();
    assert!(holder_dem.answer.is_none());

    receive::deliver(
        &bob.host,
        DeliverInput { answers: Some(sent_id.clone()), records: vec![decl_row.envelope.clone()] },
    )
    .await
    .unwrap();
    let bob_got = demand::get(&bob.host, DemandGetInput { record_id: sent_id }).await.unwrap();
    assert_eq!(bob_got.state, "declined");
    assert_eq!(bob_got.issued_in, Some(issued));
    assert_eq!(bob_got.answer.as_ref().unwrap().kind, "decline");
    assert_eq!(bob_got.answer.as_ref().unwrap().reason.as_ref().unwrap().text, "Out of stock");

    drive::drive(&bob.host, NoParams {}).await.unwrap();
    let ack_count = bob
        .host
        .stored_rows(HELD)
        .into_iter()
        .filter(|(id, _)| id.starts_with("ack:") && serde_json::from_slice::<AckRow>(&[]).is_err())
        .count();
    assert_eq!(ack_count, 2, "one for version, one for decline");
}

#[tokio::test]
async fn a_decline_signed_by_a_later_compromised_key_counts_with_the_holders_ack() {
    let (alice, bob, card, eep_id) = setup_held_eep().await;
    let offering = sign_intent(&alice, IntentKind::Offer, "tea", None, None);
    stub_catalog_intent(&alice.host, IntentKind::Offer, IntentStatus::Active, &offering);
    let sent_id = send_and_deliver_demand(&alice, &bob, &card, &eep_id, &offering).await;

    demand::decline::decline(
        &alice.host,
        DemandDeclineInput {
            record_id: sent_id.clone(),
            reason: LocalText::plain(LangTag::parse("en").unwrap(), "Out of stock").into(),
        },
    )
    .await
    .unwrap();
    let decl_row: DeclineRow = serde_json::from_slice(
        &alice
            .host
            .stored_rows(EEPS)
            .into_iter()
            .find(|(id, _)| id == &decline_key(&sent_id))
            .unwrap()
            .1,
    )
    .unwrap();
    receive::deliver(
        &bob.host,
        DeliverInput { answers: Some(sent_id.clone()), records: vec![decl_row.envelope] },
    )
    .await
    .unwrap();
    drive::drive(&bob.host, NoParams {}).await.unwrap();

    let now = bob.host.now();
    bob.host.set_anchor(
        &bob.master_did,
        Ok(AnchorRevocations { entries: vec![], signed_at_secs: now }),
    );
    let compromised = |effective_from_secs: u64| AnchorRevocations {
        entries: vec![RevokedKey {
            key: alice.service_did.clone(),
            revoked_at_secs: effective_from_secs,
            effective_from_secs,
            reason: RevocationReason::Compromised,
        }],
        signed_at_secs: now,
    };
    bob.host.set_anchor(&alice.master_did, Ok(compromised(now + 60)));
    let saved =
        demand::get(&bob.host, DemandGetInput { record_id: sent_id.clone() }).await.unwrap();
    assert_eq!(saved.answer.as_ref().unwrap().revocation.as_deref(), Some("good"));

    bob.host.set_anchor(&alice.master_did, Ok(compromised(now - 60)));
    let refused = demand::get(&bob.host, DemandGetInput { record_id: sent_id }).await.unwrap();
    let answer = refused.answer.unwrap();
    assert_eq!(answer.revocation.as_deref(), Some("revoked"));
    assert!(answer.revocation_reason.unwrap().contains("compromised"));
}
