use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use syneroym_app_host::AppDataLayer;
use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::{
    backup::ImportInput,
    card::{self, CARD_CONTENT_TYPE},
    clock,
    deal::{Commitment, CommitmentKind, DealTerms, LocalText, ResourceKind},
    eep::requests::PriceCheck,
    lang::LangTag,
    method::{NoParams, obligation::DemandAnsweredInput},
    record::{Envelope, RECORD_QUOTE, RecordDraft},
    testing::{
        TestHost,
        sd::{PlainQuote, conceal_quote},
    },
    transaction::{Answers, DealRole, QUOTE_VERSION, QuotePayload, derive_quote_id},
};

use super::fixture;
use crate::app::{
    AS_LISTED, ListInput, QUOTES, RecordPointerRow, backup,
    enquiry_ops::as_listed::{AsListedRow, AsListedState},
    ensure_collections, get_row, put_row,
    quote_ops::{
        self, CommitmentInput, DealTermsInput, QuoteDemandRef, QuoteKeyInput, QuoteSetInput,
    },
    sync::{self, SyncInput},
};

fn lang() -> LangTag {
    LangTag::parse_canonical("en").expect("parse lang")
}

pub(in crate::app::tests) fn currency_terms_input(
    amount_minor: i64,
    intent_id: Option<&str>,
) -> DealTermsInput {
    DealTermsInput {
        currency: "EUR".to_string(),
        home_exchange: None,
        commitments: vec![CommitmentInput {
            giver: DealRole::QuoteAuthor,
            resource_kind: ResourceKind::GoodsOrService,
            kind: CommitmentKind::Fulfilment,
            extension: None,
            after: vec![],
            description: LocalText::plain(lang(), "Tea order"),
            declared_value_minor: amount_minor,
            details: None,
            window: None,
            location: None,
            payee: None,
            payment_methods: None,
            tax_minor: None,
            fees_minor: None,
            eep: None,
        }],
        intent_id: intent_id.map(str::to_string),
        scope: LocalText::plain(lang(), "Tea sale"),
        cancellation_terms: LocalText::plain(lang(), "Standard"),
        refund_terms: LocalText::plain(lang(), "Full refund"),
        dispute_path: LocalText::plain(lang(), "Arbitration"),
    }
}

pub(in crate::app::tests) fn demand_view_json(
    demand_id: &str,
    role: &str,
    state: &str,
    issuer_did: &str,
    holder_did: &str,
) -> Value {
    json!({
        "record_id": demand_id,
        "role": role,
        "eep_id": "eep_1",
        "version": 1,
        "state": state,
        "answer_by_secs": 9_999_999,
        "issuer_did": issuer_did,
        "holder_did": holder_did,
        "intent_id": "int_tea",
        "offering_title": "Tea",
        "variant_id": null,
        "note": null,
        "conversation_address": "did:key:zConvAddr1",
        "currency": "EUR",
        "face_value_minor": 5_000,
        "demand_envelope": "{}",
        "version_envelope": "{}",
        "intent_envelope": null,
        "send_state": null,
        "proofs": [],
        "evidence": null,
        "level": null,
        "issuer_mailbox": null,
        "answer": null,
        "price_check": null,
    })
}

pub(in crate::app::tests) struct DemandQuoteStubs {
    state: Arc<Mutex<(String, String)>>,
    opened: Arc<Mutex<Vec<String>>>,
    answered: Arc<Mutex<Vec<DemandAnsweredInput>>>,
}

pub(in crate::app::tests) fn demand_quote_stubs(
    f: &crate::app::tests::TestFixture,
) -> DemandQuoteStubs {
    let holder = Identity::generate().unwrap();
    let holder_did = substrate::derive_did_key(&holder.public_key());
    let issuer_did = f.master_did.clone();
    let state = Arc::new(Mutex::new(("issuer".to_string(), "received".to_string())));
    let st = Arc::clone(&state);
    f.host.on_call("obligation", "demand.get", move |params| {
        let input: Value = serde_json::from_str(&params).unwrap();
        let (role, state) = st.lock().unwrap().clone();
        Ok(json!({
            "result": demand_view_json(
                input["record_id"].as_str().unwrap_or("rec_dmd_1"),
                &role,
                &state,
                &issuer_did,
                &holder_did,
            )
        })
        .to_string())
    });

    let opened = Arc::new(Mutex::new(Vec::new()));
    let oa = Arc::clone(&opened);
    f.host.on_call("conversation", "conversation.open", move |params| {
        let input: Value = serde_json::from_str(&params).unwrap();
        oa.lock().unwrap().push(input["address"].as_str().unwrap().to_string());
        Ok(json!({ "result": { "conversation_id": "conv_demand_1" } }).to_string())
    });

    let answered = Arc::new(Mutex::new(Vec::new()));
    let ac = Arc::clone(&answered);
    f.host.on_call("obligation", "demand.answered", move |params| {
        let input: DemandAnsweredInput = serde_json::from_str(&params).unwrap();
        ac.lock().unwrap().push(input);
        Ok(json!({ "result": PriceCheck::NotChecked }).to_string())
    });

    DemandQuoteStubs { state, opened, answered }
}

pub(in crate::app::tests) fn sign_demand_quote(
    issuer: &Identity,
    issuer_did: &str,
    holder_did: &str,
    demand_id: &str,
    amount_minor: i64,
    now: u64,
) -> (String, String, Vec<String>, String) {
    let conversation = "conv_demand_1";
    let quote_id = derive_quote_id(conversation, issuer_did, 1).unwrap();
    let terms = DealTerms {
        currency: "EUR".to_string(),
        quote_expires_at_secs: now + 3_600,
        home_exchange: None,
        category: None,
        commitments: vec![Commitment {
            commitment_id: "c1".to_string(),
            giver: DealRole::QuoteAuthor,
            resource_kind: ResourceKind::GoodsOrService,
            kind: CommitmentKind::Fulfilment,
            extension: None,
            after: vec![],
            description: LocalText::plain(lang(), "Tea order"),
            declared_value_minor: amount_minor,
            details: None,
            window: None,
            location: None,
            payee: None,
            payment_methods: None,
            tax_minor: None,
            fees_minor: None,
            eep: None,
        }],
        intent_id: Some("int_tea".to_string()),
        scope: LocalText::plain(lang(), "Tea sale"),
        cancellation_terms: LocalText::plain(lang(), "Standard"),
        refund_terms: LocalText::plain(lang(), "Full refund"),
        dispute_path: LocalText::plain(lang(), "Arbitration"),
    };
    let (quote_payload, disclosures) = conceal_quote(
        PlainQuote {
            quote_id: quote_id.clone(),
            conversation: conversation.to_string(),
            sequence: 1,
            answers: Answers::Demand { record_id: demand_id.to_string() },
            counterparty_did: holder_did.to_string(),
            terms,
        },
        now,
    );
    let draft = RecordDraft {
        version: QUOTE_VERSION,
        record_type: RECORD_QUOTE.to_string(),
        subject: quote_id.clone(),
        payload: serde_json::to_value(&quote_payload).unwrap(),
        expires_at_secs: Some(now + 3_600),
        supersedes: None,
    };
    let (mut env, bytes) =
        Envelope::unsigned(draft, issuer_did.to_string(), None, now).expect("unsigned");
    env.attach_signature(z32::encode(&issuer.sign(&bytes).to_bytes())).expect("sign");
    let env_json = env.to_json().unwrap();
    let rec_id = env.record_id().unwrap();
    (quote_id, env_json, disclosures, rec_id)
}

fn mock_card(
    host: &TestHost,
    conversation: &str,
    author: &str,
    direction: &str,
    card_body: String,
    now: u64,
) {
    mock_cards(host, conversation, author, direction, vec![card_body], now);
}

/// Serves one card message for each body, the oldest first.
pub(in crate::app::tests) fn mock_cards(
    host: &TestHost,
    conversation: &str,
    author: &str,
    direction: &str,
    card_bodies: Vec<String>,
    now: u64,
) {
    let conv = conversation.to_string();
    let auth = author.to_string();
    let dir = direction.to_string();
    host.on_call("conversation", "conversation.changes", move |params| {
        let input: Value = serde_json::from_str(&params).unwrap_or(Value::Null);
        let after = input["after_seq"].as_u64().unwrap_or(0);
        let messages: Vec<Value> = (1_u64..)
            .zip(&card_bodies)
            .filter(|(seq, _)| *seq > after)
            .map(|(seq, body)| {
                json!({
                    "id": format!("msg_quote_{seq}"),
                    "conversation": conv,
                    "author": auth,
                    "direction": dir,
                    "sender_timestamp_ms": (now * 1000) as i64,
                    "content_type": CARD_CONTENT_TYPE,
                    "languages": ["en"],
                    "body_encoding": "utf8",
                    "restored": false,
                    "state": "delivered",
                    "stored_at_secs": now as i64,
                    "visible_seq": seq,
                    "verified": true,
                    "body": body,
                })
            })
            .collect();
        let last_seq = after.max(card_bodies.len() as u64);
        Ok(json!({
            "result": { "messages": messages, "last_seq": last_seq, "kind": "direct" }
        })
        .to_string())
    });
}

#[tokio::test]
async fn quote_set_refuses_invalid_demand_targets() {
    let f = fixture();
    let now = f.host.now();
    let stubs = demand_quote_stubs(&f);

    // Neither enquiry_record_id nor demand -> answers-missing.
    let err = quote_ops::set_at(
        &f.host,
        QuoteSetInput {
            want: None,
            enquiry_record_id: None,
            demand: None,
            quote_id: None,
            expires_in_secs: 3600,
            terms: currency_terms_input(5_000, Some("int_tea")),
        },
        now,
    )
    .await
    .unwrap_err();
    assert_eq!(err.error.as_ref().unwrap().message, "answers-missing");

    // Both an enquiry and a demand -> answers-missing.
    let err = quote_ops::set_at(
        &f.host,
        QuoteSetInput {
            want: None,
            enquiry_record_id: Some("rec_enq_1".to_string()),
            demand: Some(QuoteDemandRef { record_id: "rec_dmd_1".to_string() }),
            quote_id: None,
            expires_in_secs: 3600,
            terms: currency_terms_input(5_000, Some("int_tea")),
        },
        now,
    )
    .await
    .unwrap_err();
    assert_eq!(err.error.as_ref().unwrap().message, "answers-missing");

    // Wrong role (holder instead of issuer) -> demand-not-issuer.
    *stubs.state.lock().unwrap() = ("holder".to_string(), "sent".to_string());
    let err = quote_ops::set_at(
        &f.host,
        QuoteSetInput {
            want: None,
            enquiry_record_id: None,
            demand: Some(QuoteDemandRef { record_id: "rec_dmd_1".to_string() }),
            quote_id: None,
            expires_in_secs: 3600,
            terms: currency_terms_input(5_000, Some("int_tea")),
        },
        now,
    )
    .await
    .unwrap_err();
    assert_eq!(err.error.as_ref().unwrap().message, "demand-not-issuer");

    // Closed demand (declined) -> demand-not-open.
    *stubs.state.lock().unwrap() = ("issuer".to_string(), "declined".to_string());
    let err = quote_ops::set_at(
        &f.host,
        QuoteSetInput {
            want: None,
            enquiry_record_id: None,
            demand: Some(QuoteDemandRef { record_id: "rec_dmd_1".to_string() }),
            quote_id: None,
            expires_in_secs: 3600,
            terms: currency_terms_input(5_000, Some("int_tea")),
        },
        now,
    )
    .await
    .unwrap_err();
    assert_eq!(err.error.as_ref().unwrap().message, "demand-not-open");
}

#[tokio::test]
async fn quote_set_answers_a_demand_and_revises_it() {
    let f = fixture();
    let now = f.host.now();
    let stubs = demand_quote_stubs(&f);

    let out = quote_ops::set_at(
        &f.host,
        QuoteSetInput {
            want: None,
            enquiry_record_id: None,
            demand: Some(QuoteDemandRef { record_id: "rec_dmd_1".to_string() }),
            quote_id: None,
            expires_in_secs: 3600,
            terms: currency_terms_input(5_000, Some("int_tea")),
        },
        now,
    )
    .await
    .unwrap();

    assert_eq!(stubs.opened.lock().unwrap().as_slice(), ["did:key:zConvAddr1"]);
    let view = quote_ops::get(&f.host, QuoteKeyInput { quote_id: out.quote_id.clone() })
        .await
        .unwrap()
        .unwrap();
    assert_eq!(view.request_record_id.as_deref(), Some("rec_dmd_1"));
    let env = Envelope::from_json(&view.envelope).unwrap();
    let payload: QuotePayload = serde_json::from_value(env.payload).unwrap();
    assert_eq!(payload.answers, Answers::Demand { record_id: "rec_dmd_1".to_string() });

    {
        let calls = stubs.answered.lock().unwrap();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].demand, "rec_dmd_1");
        assert_eq!(calls[0].quote_record_id, out.record_id);
        assert_eq!(calls[0].issuer_did, f.master_did);
    }

    // A revision (sequence 2) answers the same demand and keeps one conversation.
    let revised = quote_ops::set_at(
        &f.host,
        QuoteSetInput {
            want: None,
            enquiry_record_id: None,
            demand: Some(QuoteDemandRef { record_id: "rec_dmd_1".to_string() }),
            quote_id: Some(out.quote_id.clone()),
            expires_in_secs: 3600,
            terms: currency_terms_input(4_000, Some("int_tea")),
        },
        now,
    )
    .await
    .unwrap();
    assert_eq!(revised.quote_id, out.quote_id);
    let revised_view =
        quote_ops::get(&f.host, QuoteKeyInput { quote_id: revised.quote_id.clone() })
            .await
            .unwrap()
            .unwrap();
    assert_eq!(revised_view.version_count, 2);
    assert_eq!(revised_view.request_record_id.as_deref(), Some("rec_dmd_1"));
    assert_eq!(revised_view.conversation, "conv_demand_1");
}

async fn assert_demand_quote_round_trips(
    f2: &crate::app::tests::TestFixture,
    live_now: u64,
    q2_id: String,
) {
    // Remove the synthetic waiting AsListed row (backup validates AsListed
    // against enquiries).
    f2.host.delete(AS_LISTED.to_string(), "rec_dmd_1".to_string()).await.unwrap();
    let bundle = backup::export(&f2.host, NoParams {}).await.unwrap();
    let f3 = crate::app::tests::fixture_with_master(Arc::clone(&f2.master));
    f3.host.set_now(live_now);
    backup::import(&f3.host, ImportInput { bundle }).await.unwrap();
    let restored =
        quote_ops::get(&f3.host, QuoteKeyInput { quote_id: q2_id }).await.unwrap().unwrap();
    assert_eq!(restored.request_record_id.as_deref(), Some("rec_dmd_1"));
    assert_eq!(
        restored.price_check,
        Some(PriceCheck::Above { listed_minor: 5_000, declared_minor: 7_500 })
    );
}

#[tokio::test]
async fn sync_demand_quote_card_refuses_a_foreign_issuer() {
    let f = fixture();
    let now = f.host.now();
    ensure_collections(&f.host).await.unwrap();

    let alice = Identity::generate().unwrap();
    let alice_did = substrate::derive_did_key(&alice.public_key());
    let carol = Identity::generate().unwrap();
    let carol_did = substrate::derive_did_key(&carol.public_key());

    let demand_issuer = Arc::new(Mutex::new(alice_did.clone()));
    let di = Arc::clone(&demand_issuer);
    let holder_did = f.master_did.clone();
    f.host.on_call("obligation", "demand.get", move |params| {
        let input: Value = serde_json::from_str(&params).unwrap();
        Ok(json!({
            "result": demand_view_json(
                input["record_id"].as_str().unwrap_or("rec_dmd_1"),
                "holder",
                "sent",
                &di.lock().unwrap(),
                &holder_did,
            )
        })
        .to_string())
    });
    f.host.on_call("obligation", "demand.answered", move |_| {
        Ok(json!({ "result": PriceCheck::Above { listed_minor: 5_000, declared_minor: 7_500 } })
            .to_string())
    });

    // Wrong issuer (carol owns demand, alice signed quote) -> refused.
    *demand_issuer.lock().unwrap() = carol_did;
    let (quote_id, q_env, discs, _q_rec) =
        sign_demand_quote(&alice, &alice_did, &f.master_did, "rec_dmd_1", 7_500, now);
    let card_body = card::card_body(RECORD_QUOTE, QUOTE_VERSION, &q_env, &discs).unwrap();
    mock_card(&f.host, "conv_demand_1", &alice_did, "incoming", card_body.clone(), now);
    let res = sync::sync_at(
        &f.host,
        SyncInput { conversation: "conv_demand_1".to_string(), full: false },
        now,
    )
    .await
    .unwrap();
    assert_eq!(res.refused, 1);
    assert!(
        quote_ops::get(&f.host, QuoteKeyInput { quote_id: quote_id.clone() })
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn sync_demand_quote_card_files_the_price_check_and_round_trips() {
    let alice = Identity::generate().unwrap();
    let alice_did = substrate::derive_did_key(&alice.public_key());

    // Matching issuer + fresh host -> filed with PriceCheck::Above preserved across
    // backup.
    let f2 = fixture();
    let live_now = clock::now_secs();
    f2.host.set_now(live_now);
    ensure_collections(&f2.host).await.unwrap();
    let holder2 = f2.master_did.clone();
    let alice_for_f2 = alice_did.clone();
    f2.host.on_call("obligation", "demand.get", move |params| {
        let input: Value = serde_json::from_str(&params).unwrap();
        Ok(json!({
            "result": demand_view_json(
                input["record_id"].as_str().unwrap_or("rec_dmd_1"),
                "holder",
                "sent",
                &alice_for_f2,
                &holder2,
            )
        })
        .to_string())
    });
    f2.host.on_call("obligation", "demand.answered", move |_| {
        Ok(json!({ "result": PriceCheck::Above { listed_minor: 5_000, declared_minor: 7_500 } })
            .to_string())
    });
    let (q2_id, q2_env, q2_discs, _) =
        sign_demand_quote(&alice, &alice_did, &f2.master_did, "rec_dmd_1", 7_500, live_now);
    let card2 = card::card_body(RECORD_QUOTE, QUOTE_VERSION, &q2_env, &q2_discs).unwrap();

    // Pre-plant a waiting AsListed row under the same id to prove a demand
    // quote never auto-accepts it.
    let as_listed = AsListedRow {
        enquiry_record_id: "rec_dmd_1".to_string(),
        conversation: "conv_demand_1".to_string(),
        intent_id: "int_tea".to_string(),
        variant: None,
        envelope: "{}".to_string(),
        record_id: "rec_off_1".to_string(),
        slot: None,
        valid_until_secs: live_now + 3_600,
        viewed_lang: "en".to_string(),
        viewed_via_mt: false,
        state: AsListedState::Waiting,
        reason: None,
        quote_record_id: None,
        created_at_secs: live_now,
    };
    put_row(&f2.host, AS_LISTED, "rec_dmd_1", &as_listed).await.unwrap();

    mock_card(&f2.host, "conv_demand_1", &alice_did, "incoming", card2, live_now);
    let res2 = sync::sync_at(
        &f2.host,
        SyncInput { conversation: "conv_demand_1".to_string(), full: false },
        live_now,
    )
    .await
    .unwrap();
    assert_eq!(res2.filed, 1);

    let got =
        quote_ops::get(&f2.host, QuoteKeyInput { quote_id: q2_id.clone() }).await.unwrap().unwrap();
    assert_eq!(got.request_record_id.as_deref(), Some("rec_dmd_1"));
    assert_eq!(
        got.price_check,
        Some(PriceCheck::Above { listed_minor: 5_000, declared_minor: 7_500 })
    );
    let listed = quote_ops::list(
        &f2.host,
        ListInput { conversation: None, mine: None, offset: 0, limit: 10 },
    )
    .await
    .unwrap();
    assert_eq!(listed.quotes.len(), 1);
    assert_eq!(
        listed.quotes[0].price_check,
        Some(PriceCheck::Above { listed_minor: 5_000, declared_minor: 7_500 })
    );

    // A demand quote does not touch the waiting AsListed row.
    let still_waiting: AsListedRow =
        get_row(&f2.host, AS_LISTED, "rec_dmd_1").await.unwrap().unwrap();
    assert_eq!(still_waiting.state, AsListedState::Waiting);

    assert_demand_quote_round_trips(&f2, live_now, q2_id).await;
}

#[tokio::test]
async fn demand_quote_card_refuses_a_foreign_holder_and_files_the_issuers_own() {
    let holder = Identity::generate().unwrap();
    let holder_did = substrate::derive_did_key(&holder.public_key());
    let stranger = Identity::generate().unwrap();
    let stranger_did = substrate::derive_did_key(&stranger.public_key());

    // Incoming on the holder's node: a quote for another holder is refused.
    let f = fixture();
    let now = f.host.now();
    ensure_collections(&f.host).await.unwrap();
    let local_holder = f.master_did.clone();
    let quote_issuer = stranger_did.clone();
    f.host.on_call("obligation", "demand.get", move |params| {
        let input: Value = serde_json::from_str(&params).unwrap();
        Ok(json!({
            "result": demand_view_json(
                input["record_id"].as_str().unwrap_or("rec_dmd_1"),
                "holder",
                "sent",
                &quote_issuer,
                &local_holder,
            )
        })
        .to_string())
    });
    let (_, q_env, discs, _) =
        sign_demand_quote(&stranger, &stranger_did, &holder_did, "rec_dmd_1", 5_000, now);
    let body = card::card_body(RECORD_QUOTE, QUOTE_VERSION, &q_env, &discs).unwrap();
    mock_card(&f.host, "conv_demand_1", &stranger_did, "incoming", body, now);
    let res = sync::sync_at(
        &f.host,
        SyncInput { conversation: "conv_demand_1".to_string(), full: false },
        now,
    )
    .await
    .unwrap();
    assert_eq!(res.refused, 1);

    // Outgoing on the issuer's node: filing its own quote reports the demand
    // answered.
    let f2 = fixture();
    let now2 = f2.host.now();
    ensure_collections(&f2.host).await.unwrap();
    let issuer_did = f2.master_did.clone();
    let demand_holder = holder_did.clone();
    let issuer_for_get = issuer_did.clone();
    f2.host.on_call("obligation", "demand.get", move |params| {
        let input: Value = serde_json::from_str(&params).unwrap();
        Ok(json!({
            "result": demand_view_json(
                input["record_id"].as_str().unwrap_or("rec_dmd_1"),
                "issuer",
                "received",
                &issuer_for_get,
                &demand_holder,
            )
        })
        .to_string())
    });
    let answered: Arc<Mutex<Vec<DemandAnsweredInput>>> = Arc::new(Mutex::new(Vec::new()));
    let ac = Arc::clone(&answered);
    f2.host.on_call("obligation", "demand.answered", move |params| {
        let input: DemandAnsweredInput = serde_json::from_str(&params).unwrap();
        ac.lock().unwrap().push(input);
        Ok(json!({ "result": PriceCheck::NotChecked }).to_string())
    });
    let (quote_id, env, discs, record_id) =
        sign_demand_quote(&f2.master, &issuer_did, &holder_did, "rec_dmd_1", 5_000, now2);
    let body = card::card_body(RECORD_QUOTE, QUOTE_VERSION, &env, &discs).unwrap();
    mock_card(&f2.host, "conv_demand_1", &issuer_did, "outgoing", body, now2);
    let res2 = sync::sync_at(
        &f2.host,
        SyncInput { conversation: "conv_demand_1".to_string(), full: false },
        now2,
    )
    .await
    .unwrap();
    assert_eq!(res2.filed, 1);
    {
        let calls = answered.lock().unwrap();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].demand, "rec_dmd_1");
        assert_eq!(calls[0].quote_record_id, record_id);
        assert_eq!(calls[0].issuer_did, issuer_did);
    }
    let filed = quote_ops::get(&f2.host, QuoteKeyInput { quote_id }).await.unwrap().unwrap();
    assert_eq!(filed.request_record_id.as_deref(), Some("rec_dmd_1"));
    assert_eq!(filed.price_check, Some(PriceCheck::NotChecked));
}

#[tokio::test]
async fn a_refused_demand_quote_card_does_not_answer_the_demand() {
    let f = fixture();
    let now = f.host.now();
    ensure_collections(&f.host).await.unwrap();
    let issuer_did = f.master_did.clone();
    let holder = Identity::generate().unwrap();
    let holder_did = substrate::derive_did_key(&holder.public_key());
    let issuer_for_get = issuer_did.clone();
    let holder_for_get = holder_did.clone();
    f.host.on_call("obligation", "demand.get", move |params| {
        let input: Value = serde_json::from_str(&params).unwrap();
        Ok(json!({
            "result": demand_view_json(
                input["record_id"].as_str().unwrap_or("rec_dmd_1"),
                "issuer",
                "received",
                &issuer_for_get,
                &holder_for_get,
            )
        })
        .to_string())
    });
    let answered: Arc<Mutex<Vec<DemandAnsweredInput>>> = Arc::new(Mutex::new(Vec::new()));
    let ac = Arc::clone(&answered);
    f.host.on_call("obligation", "demand.answered", move |params| {
        let input: DemandAnsweredInput = serde_json::from_str(&params).unwrap();
        ac.lock().unwrap().push(input);
        Ok(json!({ "result": PriceCheck::NotChecked }).to_string())
    });

    // A newer version of the same quote is already held, so the older card
    // below is refused after its record verifies.
    let (_quote_id, newer_env, _discs, newer_id) =
        sign_demand_quote(&f.master, &issuer_did, &holder_did, "rec_dmd_1", 5_000, now);
    let prior = RecordPointerRow {
        envelope: newer_env,
        record_id: newer_id,
        id: derive_quote_id("conv_demand_1", &issuer_did, 1).unwrap(),
        conversation: "conv_demand_1".to_string(),
        sequence: 1,
        issuer: issuer_did.clone(),
        mine: true,
        updated_at_secs: now,
        version_count: 1,
        issued_at_secs: now,
        request_record_id: Some("rec_dmd_1".to_string()),
        want_intent_id: None,
        counterparty_did: Some(holder_did.clone()),
        declined_at_secs: None,
        decline_note: None,
        formed_as: None,
        price_check: None,
        checks: None,
    };
    put_row(&f.host, QUOTES, &prior.id, &prior).await.unwrap();

    let (_, older_env, discs, _) =
        sign_demand_quote(&f.master, &issuer_did, &holder_did, "rec_dmd_1", 5_000, now - 100);
    let body = card::card_body(RECORD_QUOTE, QUOTE_VERSION, &older_env, &discs).unwrap();
    mock_card(&f.host, "conv_demand_1", &issuer_did, "incoming", body, now);
    let res = sync::sync_at(
        &f.host,
        SyncInput { conversation: "conv_demand_1".to_string(), full: false },
        now,
    )
    .await
    .unwrap();
    assert_eq!(res.refused, 1);
    assert!(answered.lock().unwrap().is_empty(), "a refused card must not answer the demand");
}
