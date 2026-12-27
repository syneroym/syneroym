//! Bids: quote.set with a want, answer revision rules and want_intent_id.

use serde_json::json;
use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::{
    deal::{Commitment, CommitmentKind, DealTerms, LocalText, ResourceKind},
    lang::LangTag,
    record::{Envelope, RECORD_QUOTE, RecordDraft},
    testing::sd::{PlainQuote, conceal_quote},
    transaction::{
        self, Answers, DealRole, QUOTE_VERSION, QuotePayload, derive_quote_id, verify_quote,
    },
};

use super::{
    as_listed_fixture::{sign_offering, want_offering},
    fixture,
};
use crate::app::{
    QUOTES,
    quote_ops::{
        self, CommitmentInput, DealTermsInput, QuoteSetInput, QuoteWantRef, store_received_quote,
    },
};

fn lang() -> LangTag {
    LangTag::parse_canonical("en").expect("en")
}

fn terms_input(home_exchange: Option<&str>) -> DealTermsInput {
    DealTermsInput {
        currency: "EUR".to_string(),
        home_exchange: home_exchange.map(str::to_string),
        commitments: vec![CommitmentInput {
            giver: DealRole::QuoteAuthor,
            resource_kind: ResourceKind::GoodsOrService,
            kind: CommitmentKind::Fulfilment,
            extension: None,
            after: vec![],
            description: LocalText::plain(lang(), "Fix doors"),
            declared_value_minor: 5_000,
            details: None,
            window: None,
            location: None,
            payee: None,
            payment_methods: None,
            tax_minor: None,
            fees_minor: None,
            eep: None,
        }],
        intent_id: Some("int_bidder_offer".to_string()),
        scope: LocalText::plain(lang(), "Door repair"),
        cancellation_terms: LocalText::plain(lang(), "Standard"),
        refund_terms: LocalText::plain(lang(), "Full refund"),
        dispute_path: LocalText::plain(lang(), "Mediation"),
    }
}

fn signed_want(
    peer: &Identity,
    now: u64,
    closes: u64,
    status: syneroym_roym_core::intent::IntentStatus,
) -> (String, String) {
    let mut payload = want_offering(now);
    payload.conversation_address = "did:key:zPeerWantConversation".to_string();
    payload.status = status;
    payload.want.as_mut().unwrap().closes_at_secs = closes;
    payload.want.as_mut().unwrap().window.latest_secs = closes;
    let (env, payload) = sign_offering(peer, payload, now);
    (env, payload.intent_id)
}

fn set_input(envelope: Option<&str>, terms: DealTermsInput) -> QuoteSetInput {
    QuoteSetInput {
        enquiry_record_id: None,
        demand: None,
        want: envelope.map(|e| QuoteWantRef { envelope: e.to_string() }),
        quote_id: None,
        expires_in_secs: 3_600,
        terms,
    }
}

fn stub_open(host: &syneroym_roym_core::testing::TestHost) {
    host.on_call("conversation", "conversation.open", |_params| {
        Ok(json!({ "result": { "conversation_id": "conv_want_1" } }).to_string())
    });
}

#[tokio::test]
async fn a_bid_signs_want_answers_and_input_home_exchange() {
    let f = fixture();
    let now = f.host.now();
    let peer = Identity::generate().unwrap();
    let peer_did = substrate::derive_did_key(&peer.public_key());
    stub_open(&f.host);
    let (env, want_id) =
        signed_want(&peer, now, now + 3_600, syneroym_roym_core::intent::IntentStatus::Active);
    let home = "did:key:zHomeExchange";
    let out = quote_ops::set_at(&f.host, set_input(Some(&env), terms_input(Some(home))), now)
        .await
        .expect("a bid is issued");
    assert_eq!(out.warnings, Vec::<String>::new());
    let ptr =
        crate::app::get_row::<crate::app::RecordPointerRow, _>(&f.host, QUOTES, &out.quote_id)
            .await
            .unwrap()
            .expect("pointer row");
    assert_eq!(ptr.want_intent_id.as_deref(), Some(want_id.as_str()));
    assert_eq!(ptr.request_record_id, None);
    let want_env = Envelope::from_json(&env).unwrap();
    let want_rec = want_env.record_id().unwrap();
    let payload = match verify_quote(&ptr.envelope, now).payload {
        Some(p) => p,
        None => panic!("quote verifies"),
    };
    assert_eq!(payload.answers, Answers::Want { intent_id: want_id, record_id: want_rec });
    assert_eq!(payload.terms.home_exchange.as_deref(), Some(home));
    assert_eq!(payload.counterparty_did, peer_did);
    let list = quote_ops::list(
        &f.host,
        crate::app::ListInput { conversation: None, mine: None, limit: 200, offset: 0 },
    )
    .await
    .unwrap();
    assert_eq!(
        list.quotes[0].want_intent_id.as_deref(),
        Some(ptr.want_intent_id.as_deref().unwrap())
    );
}

#[tokio::test]
async fn a_bid_refuses_each_want_shape_with_its_code() {
    let f = fixture();
    let now = f.host.now();
    let peer = Identity::generate().unwrap();
    stub_open(&f.host);

    let err =
        quote_ops::set_at(&f.host, set_input(Some("not an envelope"), terms_input(None)), now)
            .await
            .unwrap_err();
    assert_eq!(err.error.unwrap().data.unwrap()["code"], "want-not-verified");

    let offering = sign_offering(
        &peer,
        super::as_listed_fixture::offering(syneroym_roym_core::intent::Acceptance::default(), 1),
        now,
    )
    .0;
    let err = quote_ops::set_at(&f.host, set_input(Some(&offering), terms_input(None)), now)
        .await
        .unwrap_err();
    assert_eq!(err.error.unwrap().data.unwrap()["code"], "not-a-want");

    let (closed, _) =
        signed_want(&peer, now, now - 1, syneroym_roym_core::intent::IntentStatus::Withdrawn);
    let err = quote_ops::set_at(&f.host, set_input(Some(&closed), terms_input(None)), now)
        .await
        .unwrap_err();
    assert_eq!(err.error.unwrap().data.unwrap()["code"], "want-closed");

    let (own, _) =
        signed_want(&f.master, now, now + 3_600, syneroym_roym_core::intent::IntentStatus::Active);
    let err = quote_ops::set_at(&f.host, set_input(Some(&own), terms_input(None)), now)
        .await
        .unwrap_err();
    assert_eq!(err.error.unwrap().data.unwrap()["code"], "own-want");
}

fn sign_quote(
    bidder: &Identity,
    quote_id: &str,
    sequence: u32,
    answers: Answers,
    owner_did: &str,
    expires: u64,
    now: u64,
) -> (String, QuotePayload, transaction::RecordVerdict<QuotePayload>) {
    let issuer = substrate::derive_did_key(&bidder.public_key());
    let terms = DealTerms {
        currency: "EUR".to_string(),
        quote_expires_at_secs: expires,
        home_exchange: None,
        category: None,
        commitments: vec![Commitment {
            commitment_id: "c1".to_string(),
            giver: DealRole::QuoteAuthor,
            resource_kind: ResourceKind::GoodsOrService,
            kind: CommitmentKind::Fulfilment,
            extension: None,
            after: vec![],
            description: LocalText::plain(lang(), "Fix doors"),
            declared_value_minor: 5_000,
            details: None,
            window: None,
            location: None,
            payee: None,
            payment_methods: None,
            tax_minor: None,
            fees_minor: None,
            eep: None,
        }],
        intent_id: None,
        scope: LocalText::plain(lang(), "Door repair"),
        cancellation_terms: LocalText::plain(lang(), "Standard"),
        refund_terms: LocalText::plain(lang(), "Full refund"),
        dispute_path: LocalText::plain(lang(), "Mediation"),
    };
    let (payload_concealed, _disclosures) = conceal_quote(
        PlainQuote {
            quote_id: quote_id.to_string(),
            conversation: "conv_want_1".to_string(),
            sequence,
            answers,
            counterparty_did: owner_did.to_string(),
            terms,
        },
        now,
    );
    let draft = RecordDraft {
        version: QUOTE_VERSION,
        record_type: RECORD_QUOTE.to_string(),
        subject: quote_id.to_string(),
        payload: serde_json::to_value(&payload_concealed).unwrap(),
        expires_at_secs: Some(expires),
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(draft, issuer, None, now).unwrap();
    env.attach_signature(z32::encode(&bidder.sign(&bytes).to_bytes())).unwrap();
    let env_json = env.to_json().unwrap();
    let v = verify_quote(&env_json, now);
    assert!(v.verified, "{:?}", v.reason);
    (env_json, payload_concealed, v)
}

#[tokio::test]
async fn a_revision_keeps_one_request_on_sender_and_receiver() {
    let f = fixture();
    let now = f.host.now();
    let owner_did = f.master_did.clone();
    let bidder = Identity::generate().unwrap();
    let bidder_did = substrate::derive_did_key(&bidder.public_key());
    let quote_id = derive_quote_id("conv_want_1", &bidder_did, 1).unwrap();
    let a = ("int_want_a".to_string(), "rec_want_a_1".to_string());
    let b = ("int_want_b".to_string(), "rec_want_b_1".to_string());
    let (env_a, payload_a, v_a) = sign_quote(
        &bidder,
        &quote_id,
        1,
        Answers::Want { intent_id: a.0.clone(), record_id: a.1.clone() },
        &owner_did,
        now + 3_600,
        now,
    );
    let stored = store_received_quote(&f.host, &env_a, &v_a, &payload_a, now, &owner_did)
        .await
        .expect("first bid stores");
    assert_eq!(stored, 1);

    // A second version answering another want is refused by the receiver.
    let (env_b, payload_b, v_b) = sign_quote(
        &bidder,
        &quote_id,
        1,
        Answers::Want { intent_id: b.0.clone(), record_id: b.1.clone() },
        &owner_did,
        now + 3_700,
        now + 1,
    );
    let err = store_received_quote(&f.host, &env_b, &v_b, &payload_b, now + 1, &owner_did)
        .await
        .unwrap_err();
    assert!(err.contains("same request"), "{err}");

    // A newer record of the same want passes on the receiver.
    let (env_a2, payload_a2, v_a2) = sign_quote(
        &bidder,
        &quote_id,
        1,
        Answers::Want { intent_id: a.0.clone(), record_id: "rec_want_a_2".to_string() },
        &owner_did,
        now + 3_700,
        now + 1,
    );
    assert!(
        store_received_quote(&f.host, &env_a2, &v_a2, &payload_a2, now + 1, &owner_did)
            .await
            .is_ok()
    );
    let ptr = crate::app::get_row::<crate::app::RecordPointerRow, _>(&f.host, QUOTES, &quote_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(ptr.want_intent_id.as_deref(), Some(a.0.as_str()));
}

#[tokio::test]
async fn the_sender_refuses_a_revision_answering_another_want_or_kind() {
    let f = fixture();
    let now = f.host.now();
    let peer = Identity::generate().unwrap();
    stub_open(&f.host);
    let (first_want, first_id) =
        signed_want(&peer, now, now + 3_600, syneroym_roym_core::intent::IntentStatus::Active);
    let mut input = set_input(Some(&first_want), terms_input(None));
    let first = quote_ops::set_at(&f.host, input.clone(), now).await.expect("first bid");

    // Another want cannot revise this quote.
    let other_peer = Identity::generate().unwrap();
    let (other_want, _) = signed_want(
        &other_peer,
        now,
        now + 3_600,
        syneroym_roym_core::intent::IntentStatus::Active,
    );
    input.quote_id = Some(first.quote_id.clone());
    input.want = Some(QuoteWantRef { envelope: other_want });
    let err = quote_ops::set_at(&f.host, input.clone(), now + 1).await.unwrap_err();
    let message = err.error.unwrap().message;
    assert!(message.contains("same request"), "{message}");

    // A newer signed record of the same want passes.
    let (newer, _) =
        signed_want(&peer, now + 1, now + 3_600, syneroym_roym_core::intent::IntentStatus::Active);
    input.want = Some(QuoteWantRef { envelope: newer });
    let second = quote_ops::set_at(&f.host, input, now + 2).await.expect("revision same want");
    assert_eq!(second.version_count, 2);
    let ptr =
        crate::app::get_row::<crate::app::RecordPointerRow, _>(&f.host, QUOTES, &first.quote_id)
            .await
            .unwrap()
            .unwrap();
    assert_eq!(ptr.want_intent_id.as_deref(), Some(first_id.as_str()));
}
