//! home_exchange on a quote answering an enquiry with found_at.

use serde_json::json;
use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::{
    deal::{CommitmentKind, LocalText, ResourceKind},
    record::{Envelope, RecordDraft},
    testing::TestHost,
    transaction::{self, DealRole, ENQUIRY_VERSION, RECORD_ENQUIRY, TimeWindow, verify_quote},
};

use super::{as_listed_fixture::lang, fixture};
use crate::app::{
    agreement_ops::{self, AgreementAcceptInput},
    quote_ops::{self, CommitmentInput, DealTermsInput, QuoteSetInput},
};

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
            description: LocalText::plain(lang("en"), "Fix doors"),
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
        intent_id: Some("int_offer".to_string()),
        scope: LocalText::plain(lang("en"), "Door repair"),
        cancellation_terms: LocalText::plain(lang("en"), "Standard"),
        refund_terms: LocalText::plain(lang("en"), "Full refund"),
        dispute_path: LocalText::plain(lang("en"), "Mediation"),
    }
}

pub(super) async fn hold_enquiry(
    f: &crate::app::tests::TestFixture,
    peer: &Identity,
    intent_id: Option<&str>,
    found_at: Option<&str>,
    now: u64,
) -> String {
    let peer_did = substrate::derive_did_key(&peer.public_key());
    let conversation = "conv_home_1".to_string();
    let enquiry_id = transaction::derive_enquiry_id(&conversation, &peer_did, 1).unwrap();
    let payload = transaction::EnquiryPayload {
        enquiry_id: enquiry_id.clone(),
        conversation: conversation.clone(),
        sequence: 1,
        intent_id: intent_id.map(str::to_string),
        categories: Vec::new(),
        description: Some(LocalText::plain(lang("en"), "Need a door fixed")),
        as_listed: None,
        found_at: found_at.map(str::to_string),
        area: None,
        window: Some(TimeWindow { earliest_secs: now, latest_secs: now + 3_600 }),
        data_use_notice: transaction::DEFAULT_DATA_USE_NOTICE.to_string(),
    };
    let draft = RecordDraft {
        version: ENQUIRY_VERSION,
        record_type: RECORD_ENQUIRY.to_string(),
        subject: enquiry_id,
        payload: serde_json::to_value(&payload).unwrap(),
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(draft, peer_did, None, now).unwrap();
    env.attach_signature(z32::encode(&peer.sign(&bytes).to_bytes())).unwrap();
    let env_json = env.to_json().unwrap();
    let v = transaction::verify_enquiry(&env_json, now);
    assert!(v.verified, "{:?}", v.reason);
    let rec = v.record_id.clone().unwrap();
    crate::app::enquiry_ops::store_received_enquiry(
        &f.host,
        &env_json,
        &v,
        &payload,
        now,
        &f.master_did,
    )
    .await
    .unwrap();
    rec
}

pub(super) fn input(enquiry_record_id: &str, home_exchange: Option<&str>) -> QuoteSetInput {
    QuoteSetInput {
        enquiry_record_id: Some(enquiry_record_id.to_string()),
        demand: None,
        want: None,
        quote_id: None,
        expires_in_secs: 3_600,
        terms: terms_input(home_exchange),
    }
}

pub(super) fn stub_published(host: &TestHost, result: Result<&str, &str>) {
    let body: Result<String, String> = result.map(str::to_string).map_err(str::to_string);
    host.on_call("exchange", "exchange.published-to", move |_params| match &body {
        Ok(b) => Ok(b.clone()),
        Err(e) => Err(syneroym_app_host::types::proxy::ProxyError::Transport(e.clone())),
    });
}

#[tokio::test]
async fn an_enquiry_found_at_in_published_to_sets_home_exchange() {
    let f = fixture();
    let now = f.host.now();
    let peer = Identity::generate().unwrap();
    let found = "did:key:zExchangeFound";
    let rec = hold_enquiry(&f, &peer, None, Some(found), now).await;
    stub_published(
        &f.host,
        Ok(&json!({"result": {"rows": [{"address": found, "record_id": "rec_x", "published_at_secs": now, "withdrawn": false}]}}).to_string()),
    );
    let out = quote_ops::set_at(&f.host, input(&rec, None), now).await.expect("quote");
    let ptr = crate::app::get_row::<crate::app::RecordPointerRow, _>(
        &f.host,
        crate::app::QUOTES,
        &out.quote_id,
    )
    .await
    .unwrap()
    .unwrap();
    let payload = verify_quote(&ptr.envelope, now).payload.unwrap();
    assert_eq!(payload.terms.home_exchange.as_deref(), Some(found));

    stub_published(
        &f.host,
        Ok(&json!({"result": {"rows": [{"address": "did:key:zOther", "withdrawn": false}]}})
            .to_string()),
    );
    let out = quote_ops::set_at(&f.host, input(&rec, None), now + 1).await.expect("quote other");
    let ptr = crate::app::get_row::<crate::app::RecordPointerRow, _>(
        &f.host,
        crate::app::QUOTES,
        &out.quote_id,
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(verify_quote(&ptr.envelope, now + 1).payload.unwrap().terms.home_exchange, None);

    // no found_at: no published-to call needed and no home exchange
    let peer2 = Identity::generate().unwrap();
    let rec2 = hold_enquiry(&f, &peer2, None, None, now).await;
    let out = quote_ops::set_at(&f.host, input(&rec2, None), now).await.expect("quote no found");
    let ptr = crate::app::get_row::<crate::app::RecordPointerRow, _>(
        &f.host,
        crate::app::QUOTES,
        &out.quote_id,
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(verify_quote(&ptr.envelope, now).payload.unwrap().terms.home_exchange, None);
}

#[tokio::test]
async fn an_input_home_exchange_for_an_enquiry_is_refused() {
    let f = fixture();
    let now = f.host.now();
    let peer = Identity::generate().unwrap();
    let rec = hold_enquiry(&f, &peer, None, Some("did:key:zFound"), now).await;
    let err =
        quote_ops::set_at(&f.host, input(&rec, Some("did:key:zInput")), now).await.unwrap_err();
    assert_eq!(err.error.unwrap().data.unwrap()["code"], "home-exchange-set-by-node");
}

#[tokio::test]
async fn a_published_to_error_gives_no_home_exchange_and_a_warning() {
    let f = fixture();
    let now = f.host.now();
    let peer = Identity::generate().unwrap();
    let rec = hold_enquiry(&f, &peer, None, Some("did:key:zFound"), now).await;
    stub_published(&f.host, Err("unreachable"));
    let out = quote_ops::set_at(&f.host, input(&rec, None), now).await.expect("quote");
    assert!(!out.warnings.is_empty(), "{out:?}");
    let ptr = crate::app::get_row::<crate::app::RecordPointerRow, _>(
        &f.host,
        crate::app::QUOTES,
        &out.quote_id,
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(verify_quote(&ptr.envelope, now).payload.unwrap().terms.home_exchange, None);
}

#[tokio::test]
async fn as_listed_auto_accept_needs_the_found_at_exchange_when_there_is_one() {
    use super::as_listed_accept::{hold_enquiry_meta, hold_tap, store_quote, tap};
    use crate::app::as_listed_ops::accept::{AutoAccept, auto_accept};

    for (found, home, expect_accepted) in [
        (Some("did:key:zFoundExchange"), Some("did:key:zFoundExchange"), true),
        (Some("did:key:zFoundExchange"), None, false),
        (None, None, true),
        (Some("did:key:zFoundExchange"), Some("did:key:zOtherExchange"), false),
        (None, Some("did:key:zFoundExchange"), false),
    ] {
        let f = fixture();
        let now = f.host.now();
        let owner = Identity::generate().unwrap();
        let peer = Identity::generate().unwrap();
        let mut tap = tap(&owner, now);
        let enquiry_record =
            hold_enquiry_meta(&f.host, &peer, &tap, (None, found), now + 3_600, now, &f.master_did)
                .await;
        hold_tap(&f.host, &tap, &enquiry_record, now + 3_600, now).await;
        tap.terms.home_exchange = home.map(str::to_string);
        let quote_record = store_quote(
            &f.host,
            &f.master_did,
            &owner,
            &enquiry_record,
            tap.terms.clone(),
            now + 3_600,
            now,
        )
        .await;
        let outcome =
            auto_accept(&f.host, &enquiry_record, &quote_record, now).await.expect("auto accept");
        if expect_accepted {
            assert_eq!(outcome, AutoAccept::Accepted, "found={found:?} home={home:?}");
        } else {
            assert_eq!(
                outcome,
                AutoAccept::Shown("terms-differ".to_string()),
                "found={found:?} home={home:?}"
            );
            let by_hand = AgreementAcceptInput {
                quote_record_id: quote_record.clone(),
                viewed_lang: None,
                viewed_via_mt: None,
            };
            agreement_ops::accept_at(&f.host, by_hand, now)
                .await
                .expect("a shown quote can still be accepted by hand");
        }
    }
}
