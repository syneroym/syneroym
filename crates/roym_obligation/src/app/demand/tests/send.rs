use serde_json::json;
use syneroym_roym_core::{
    area::Area,
    clock,
    deal::LocalText,
    eep::requests::{NoAnswerLevel, REDEMPTION_NOTICE_SECS},
    intent::{
        AddressDisclosure, AttributeValue, IntentKind, IntentPayload, IntentStatus, LocationTerms,
        OpenTo, PaymentModel, Price, RelationshipTerms, ServiceLocation, Variant, WantTerms,
    },
    lang::LangTag,
    method::{
        NoParams,
        obligation::{
            DemandGetInput, DemandSendInput, ReceiveInput, ResolveReturnInput, ReturnOutcome,
        },
    },
    record::{Envelope, RECORD_INTENT, RecordDraft},
    transaction::TimeWindow,
};

use crate::app::{
    claim, demand, drive, receive, resolve,
    store::{
        DemandAnswer, HELD, HolderDemandRow, MailboxOfRow, OutRow, demand_key, mailbox_of_key,
        out_key,
    },
    tests::{Person, claim_input_for, error_code, issue_to, person, stored_ids},
};

fn sign_intent(
    owner: &Person,
    kind: IntentKind,
    slug: &str,
    variant: Option<&str>,
    expires_at: Option<u64>,
) -> String {
    let now = owner.host.now();
    let payload = IntentPayload {
        intent_id: format!("int_{slug}"),
        kind,
        slug: slug.to_string(),
        title: format!("Title {slug}"),
        summary: "Offering summary".to_string(),
        lang: LangTag::parse("en").unwrap(),
        translations: vec![],
        categories: vec!["food".to_string()],
        conversation_address: format!("did:key:roym-conv-{}", owner.master_did),
        shop_address: None,
        status: IntentStatus::Active,
        extension: None,
        booking: None,
        price: Some(Price {
            model: PaymentModel::Fixed,
            amount_minor: Some(10_000),
            currency: "INR".to_string(),
            tax_included: false,
            fees_minor: None,
        }),
        accepts: vec![],
        product: None,
        service: None,
        location: Some(LocationTerms {
            where_: ServiceLocation::Remote,
            service_area: vec![],
            address_disclosure: AddressDisclosure::Public,
        }),
        relationship: Some(RelationshipTerms { open_to: OpenTo::Anyone, member_of: None }),
        service_record: None,
        acceptance: Default::default(),
        not_limited: false,
        instant_cap: 5,
        deal_terms: None,
        images: vec![],
        attributes: Vec::<AttributeValue>::new(),
        variants: variant
            .map(|id| {
                vec![Variant {
                    variant_id: id.to_string(),
                    label: LocalText::plain(LangTag::parse("en").unwrap(), "Standard"),
                    amount_minor: 10_000,
                    sku: None,
                    attributes: vec![],
                }]
            })
            .unwrap_or_default(),
        links: vec![],
        want: if kind == IntentKind::Want {
            Some(WantTerms {
                description: LocalText::plain(LangTag::parse("en").unwrap(), "Need tea"),
                required_attributes: vec![],
                area: Area::Named { label: "City".to_string(), code: None },
                window: TimeWindow { earliest_secs: now, latest_secs: now + 7_200 },
                closes_at_secs: now + 3_600,
                gives: vec![],
                budget: None,
            })
        } else {
            None
        },
    };
    let draft = RecordDraft {
        version: 1,
        record_type: RECORD_INTENT.to_string(),
        subject: payload.intent_id.clone(),
        payload: json!(payload),
        expires_at_secs: expires_at,
        supersedes: None,
    };
    let (mut env, bytes) =
        Envelope::unsigned(draft, owner.master_did.clone(), Some(owner.cert_json.clone()), now)
            .unwrap();
    env.attach_signature(z32::encode(&owner.service_key.sign(&bytes).to_bytes())).unwrap();
    env.to_json().unwrap()
}

async fn setup_held_eep() -> (Person, Person, String, String) {
    let alice = person();
    let bob = person();
    alice.use_service_id();
    bob.use_service_id();
    let card = issue_to(&alice, &bob.master_did).await.envelope;
    receive::receive(&bob.host, ReceiveInput { envelope: card.clone() }).await.unwrap();
    let eep_id =
        Envelope::from_json(&card).unwrap().payload["eep_id"].as_str().unwrap().to_string();
    (alice, bob, card, eep_id)
}

fn send_input(eep_id: &str, version: u32, intent_envelope: &str) -> DemandSendInput {
    DemandSendInput {
        eep_id: eep_id.to_string(),
        version,
        intent_envelope: intent_envelope.to_string(),
        variant_id: None,
        note: None,
        conversation_address: "did:key:roym-conv-bob".to_string(),
    }
}

#[tokio::test]
async fn demand_send_validates_held_version_offering_variant_and_open_rule() {
    let (alice, bob, card_v1, eep_id) = setup_held_eep().await;
    let carol = person();
    let offering = sign_intent(&alice, IntentKind::Offer, "tea", Some("var_sm"), None);

    // Not held.
    let err = demand::send(&bob.host, send_input("eep_missing", 1, &offering)).await.unwrap_err();
    assert_eq!(error_code(&err), "eep-not-held");

    // Offering from another owner.
    let carol_offering = sign_intent(&carol, IntentKind::Offer, "tea", None, None);
    let err = demand::send(&bob.host, send_input(&eep_id, 1, &carol_offering)).await.unwrap_err();
    assert_eq!(error_code(&err), "offering-invalid");

    // A want instead of an offering.
    let want = sign_intent(&alice, IntentKind::Want, "want_tea", None, None);
    let err = demand::send(&bob.host, send_input(&eep_id, 1, &want)).await.unwrap_err();
    assert_eq!(error_code(&err), "offering-invalid");

    // Unknown variant.
    let mut bad_variant = send_input(&eep_id, 1, &offering);
    bad_variant.variant_id = Some("var_other".to_string());
    let err = demand::send(&bob.host, bad_variant).await.unwrap_err();
    assert_eq!(error_code(&err), "variant-unknown");

    // Older version after v2 (closed) arrives.
    let now = clock::now_secs();
    let claim_in = claim_input_for("rec_ret", "c1", &card_v1, now + 1_000);
    claim::claim(&alice.host, claim_in.clone()).await.unwrap();
    claim::claim_confirm(&alice.host, claim_in).await.unwrap();
    let card_v2 = resolve::resolve_return(
        &alice.host,
        ResolveReturnInput {
            agreement: "rec_ret".to_string(),
            commitment_id: "c1".to_string(),
            outcome: ReturnOutcome::Close,
            found_card: None,
        },
    )
    .await
    .unwrap()
    .envelope;
    receive::receive(&bob.host, ReceiveInput { envelope: card_v2 }).await.unwrap();

    let err = demand::send(&bob.host, send_input(&eep_id, 1, &offering)).await.unwrap_err();
    assert_eq!(error_code(&err), "eep-not-held");
    let err = demand::send(&bob.host, send_input(&eep_id, 2, &offering)).await.unwrap_err();
    assert_eq!(error_code(&err), "eep-not-held");
}

#[tokio::test]
async fn demand_send_refuses_expired_eep_and_enforces_open_demand_rule() {
    let (alice, bob, _card, eep_id) = setup_held_eep().await;
    let offering = sign_intent(&alice, IntentKind::Offer, "tea", None, None);

    // Mark held version expired and verify refusal.
    let mut held_row: crate::app::store::HeldRow = bob
        .host
        .stored_rows(HELD)
        .into_iter()
        .find(|(id, _)| id.starts_with("held:"))
        .map(|(_, p)| serde_json::from_slice(&p).unwrap())
        .unwrap();
    held_row.expires_at_secs = clock::now_secs() - 1;
    bob.host.set_storage_row(HELD, &crate::app::store::held_key(&eep_id, 1), &held_row);
    let err = demand::send(&bob.host, send_input(&eep_id, 1, &offering)).await.unwrap_err();
    assert_eq!(error_code(&err), "eep-not-held");

    // Restore live expiry and send a valid demand.
    held_row.expires_at_secs = clock::now_secs() + 10_000;
    bob.host.set_storage_row(HELD, &crate::app::store::held_key(&eep_id, 1), &held_row);
    let sent = demand::send(&bob.host, send_input(&eep_id, 1, &offering)).await.unwrap();
    assert!(sent.record_id.starts_with("rec_"));

    // Second demand while open is refused with `demand-open`.
    let err = demand::send(&bob.host, send_input(&eep_id, 1, &offering)).await.unwrap_err();
    assert_eq!(error_code(&err), "demand-open");

    // A `call-failed` demand is not open, so a new demand succeeds.
    let mut row: HolderDemandRow = bob
        .host
        .stored_rows(HELD)
        .into_iter()
        .find(|(id, _)| id == &demand_key(&sent.record_id))
        .map(|(_, p)| serde_json::from_slice(&p).unwrap())
        .unwrap();
    row.send.state = "call-failed".to_string();
    bob.host.set_storage_row(HELD, &demand_key(&sent.record_id), &row);
    bob.host.set_now(bob.host.now() + 1);
    let retried = demand::send(&bob.host, send_input(&eep_id, 1, &offering)).await.unwrap();
    assert_ne!(retried.record_id, sent.record_id);
}

#[tokio::test]
async fn demand_send_queues_deposit_first_with_answer_by_and_record_id_key() {
    let (alice, bob, _card, eep_id) = setup_held_eep().await;
    let offering = sign_intent(&alice, IntentKind::Offer, "tea", Some("v1"), None);
    let mut input = send_input(&eep_id, 1, &offering);
    input.variant_id = Some("v1".to_string());
    input.note = Some(LocalText::plain(LangTag::parse("en").unwrap(), "Please deliver Friday"));

    let out = demand::send(&bob.host, input).await.unwrap();
    let out_row: OutRow = bob
        .host
        .stored_rows(HELD)
        .into_iter()
        .find(|(id, _)| id == &out_key(&out.record_id))
        .map(|(_, p)| serde_json::from_slice(&p).unwrap())
        .unwrap();
    assert_eq!(out_row.target, alice.address());
    assert_eq!(out_row.method, "obligation.demand");
    assert!(out_row.deposit_first);
    assert_eq!(out_row.retry_until_secs, out.answer_by_secs);

    // Drain held outbox (ack from receive + new demand) and confirm the queued
    // call shape matches OB rules.
    let drive_out = drive::drive(&bob.host, NoParams {}).await.unwrap();
    assert_eq!(drive_out.sent, 2);
    let tracked = bob.host.tracked_calls();
    let call = tracked
        .iter()
        .find(|c| {
            c.options.as_ref().and_then(|o| o.idempotency_key.as_deref()) == Some(&out.record_id)
        })
        .expect("queued demand call");
    assert!(call.queue.deposit_first);
    assert_eq!(call.queue.retry_until_secs, Some(out.answer_by_secs));
    assert!(stored_ids(&bob.host, HELD).contains(&demand_key(&out.record_id)));
}

#[tokio::test]
async fn holder_derived_states_and_no_answer_levels_match_time_and_proofs() {
    let (alice, bob, _card, eep_id) = setup_held_eep().await;
    let offering = sign_intent(&alice, IntentKind::Offer, "tea", None, None);
    let sent = demand::send(&bob.host, send_input(&eep_id, 1, &offering)).await.unwrap();

    bob.host.set_storage_row(
        HELD,
        &mailbox_of_key(&alice.master_did),
        &MailboxOfRow { value: "none".to_string(), read_at_secs: clock::now_secs() },
    );

    // Before `answer_by_secs`, state stays `sent` and `level` is absent.
    let list_before = demand::list(&bob.host, NoParams {}).await.unwrap();
    assert_eq!(list_before.sent.len(), 1);
    assert_eq!(list_before.sent[0].state, "sent");
    assert!(list_before.sent[0].level.is_none());
    assert_eq!(list_before.sent[0].issuer_mailbox.as_deref(), Some("none"));
    assert_eq!(list_before.sent[0].offering_title, "Title tea");

    // Once `answer_by_secs` has passed with no answer and an expired proof +
    // direct delivery, state is `unanswered` with level `ReceivedNoProof`.
    let key = demand_key(&sent.record_id);
    let mut row: HolderDemandRow = serde_json::from_slice(
        &bob.host.stored_rows(HELD).into_iter().find(|(id, _)| id == &key).unwrap().1,
    )
    .unwrap();
    row.answer_by_secs = clock::now_secs();
    row.send.state = "delivered".to_string();
    row.send.proofs = vec![json!({ "final_receipt": { "state": "expired" } }).to_string()];
    bob.host.set_storage_row(HELD, &key, &row);

    let got =
        demand::get(&bob.host, DemandGetInput { record_id: sent.record_id.clone() }).await.unwrap();
    assert_eq!(got.state, "unanswered");
    assert_eq!(got.level, Some(NoAnswerLevel::ReceivedNoProof));
    assert_eq!(got.issuer_mailbox.as_deref(), Some("none"));

    // An answer filed after `answer_by_secs` shows `answered-late`.
    row.answer = Some(DemandAnswer {
        kind: "quote".to_string(),
        record_id: "rec_late_quote".to_string(),
        at_secs: row.answer_by_secs + 1,
        envelope: None,
    });
    bob.host.set_storage_row(HELD, &key, &row);
    let got_late =
        demand::get(&bob.host, DemandGetInput { record_id: sent.record_id }).await.unwrap();
    assert_eq!(got_late.state, "answered-late");
    assert!(got_late.level.is_none());
    assert_eq!(REDEMPTION_NOTICE_SECS, 7 * 24 * 60 * 60);
}
