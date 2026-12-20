//! Service tests for a tap that names one variant.

use serde_json::json;
use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::{
    as_listed::AsListed,
    intent,
    record::{Envelope, RecordDraft},
    testing::TestHost,
    transaction::{self, DEFAULT_DATA_USE_NOTICE, ENQUIRY_VERSION, EnquiryPayload, RECORD_ENQUIRY},
};
use z32;

use super::{
    as_listed_accept::{hold_enquiry_with, hold_tap_with, store_quote, variant_tap},
    as_listed_fixture::{
        CONVERSATION, CONVERSATION_ADDRESS, consent, ready_offering, sign_offering,
        variant_offering,
    },
    fixture,
};
use crate::app::{
    AS_LISTED, ENQUIRY_HISTORY,
    as_listed_ops::{
        self, AsListedStatusInput, Trigger,
        accept::{AutoAccept, auto_accept},
        answer::Outcome,
        status::as_listed_status_at,
    },
    disclosures,
    enquiry_ops::{
        self, EnquirySetInput,
        as_listed::{AsListedInput, AsListedRow, AsListedState},
    },
    get_bytes, get_row,
};

fn stub_conversation(host: &TestHost, conversation: &str, peer: &str) {
    let conversation = conversation.to_string();
    let peer = peer.to_string();
    host.on_call("conversation", "conversation.list", move |_params| {
        Ok(json!({
            "conversations": [
                { "id": conversation, "peer_address": peer }
            ]
        })
        .to_string())
    });
}

fn stub_catalog(host: &TestHost, envelope: &str, record_id: &str, intent_id: &str, status: &str) {
    let value = json!({
        "envelope": envelope,
        "record_id": record_id,
        "intent_id": intent_id,
        "kind": "offer",
        "status": status,
        "updated_at_secs": 0,
    })
    .to_string();
    host.on_call("catalog", "intent.get", move |_params| Ok(value.clone()));
}

fn error_data(err: syneroym_roym_core::envelope::Response) -> serde_json::Value {
    err.error.expect("error").data.expect("data")
}

fn input(as_listed: Option<AsListedInput>) -> EnquirySetInput {
    EnquirySetInput {
        found_at: None,
        conversation: CONVERSATION.to_string(),
        enquiry_id: None,
        intent_id: None,
        categories: Vec::new(),
        description: None,
        as_listed,
        area: None,
        window: None,
        data_use_notice: DEFAULT_DATA_USE_NOTICE.to_string(),
    }
}

fn tap(envelope: &str, variant: Option<&str>) -> AsListedInput {
    AsListedInput {
        envelope: envelope.to_string(),
        slot: None,
        variant: variant.map(str::to_string),
        valid_for_secs: 3_600,
        viewed_lang: "en".to_string(),
        viewed_via_mt: false,
    }
}

fn enquiry(
    peer: &Identity,
    intent_id: &str,
    consent: AsListed,
    sequence: u32,
    issued_at: u64,
) -> (String, EnquiryPayload) {
    let peer_did = substrate::derive_did_key(&peer.public_key());
    let enquiry_id =
        transaction::derive_enquiry_id(CONVERSATION, &peer_did, sequence).expect("enquiry id");
    let payload = EnquiryPayload {
        enquiry_id: enquiry_id.clone(),
        conversation: CONVERSATION.to_string(),
        sequence,
        intent_id: Some(intent_id.to_string()),
        categories: Vec::new(),
        description: None,
        as_listed: Some(consent),
        found_at: None,
        area: None,
        window: None,
        data_use_notice: DEFAULT_DATA_USE_NOTICE.to_string(),
    };
    let draft = RecordDraft {
        version: ENQUIRY_VERSION,
        record_type: RECORD_ENQUIRY.to_string(),
        subject: enquiry_id,
        payload: serde_json::to_value(&payload).expect("payload"),
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(draft, peer_did, None, issued_at).expect("envelope");
    let sig = z32::encode(&peer.sign(&bytes).to_bytes());
    env.attach_signature(sig).expect("signature");
    (env.to_json().expect("json"), payload)
}

async fn hold(
    f: &super::TestFixture,
    envelope: &str,
    payload: &EnquiryPayload,
    now: u64,
    owner: &str,
) -> String {
    let verdict = transaction::verify_enquiry(envelope, now);
    assert!(verdict.verified, "{:?}", verdict.reason);
    enquiry_ops::store_received_enquiry(&f.host, envelope, &verdict, payload, now, owner)
        .await
        .expect("store enquiry");
    verdict.record_id.expect("record id")
}

/// Serves a variant offering from the catalog stub and holds one tap naming
/// `variant`.
async fn variant_tap_from(
    f: &super::TestFixture,
    peer: &Identity,
    variant: Option<&str>,
    now: u64,
) -> (String, intent::IntentPayload) {
    let (envelope, payload) = sign_offering(&f.master, variant_offering(), now);
    let record_id = intent::verify_envelope(&envelope, now).record_id.expect("intent record");
    stub_catalog(&f.host, &envelope, &record_id, &payload.intent_id, "active");
    let mut chosen = consent(&record_id, now + 3_600);
    chosen.variant = variant.map(str::to_string);
    let (env, enquiry_payload) = enquiry(peer, &payload.intent_id, chosen, 1, now);
    let enquiry_record = hold(f, &env, &enquiry_payload, now, &f.master_did).await;
    (enquiry_record, payload)
}

#[tokio::test]
async fn enquiry_set_signs_the_variant_and_stores_it_in_the_row() {
    let f = fixture();
    let owner = Identity::generate().expect("owner");
    stub_conversation(&f.host, CONVERSATION, CONVERSATION_ADDRESS);
    let now = f.host.now();
    let (envelope, _) = sign_offering(&owner, variant_offering(), now);

    let out = enquiry_ops::set(&f.host, input(Some(tap(&envelope, Some("l")))))
        .await
        .expect("enquiry set");

    let row: AsListedRow =
        get_row(&f.host, AS_LISTED, &out.record_id).await.expect("read").expect("row");
    assert_eq!(row.variant.as_deref(), Some("l"));

    let bytes = get_bytes(&f.host, ENQUIRY_HISTORY, &out.record_id)
        .await
        .expect("read")
        .expect("enquiry bytes");
    let verdict = transaction::verify_enquiry(&String::from_utf8(bytes).expect("utf8"), now);
    let consent = verdict.payload.expect("payload").as_listed.expect("consent");
    assert_eq!(consent.variant.as_deref(), Some("l"));
}

#[tokio::test]
async fn enquiry_set_refuses_each_variant_reason() {
    // A tap with no variant on an offering that has them.
    let f = fixture();
    stub_conversation(&f.host, CONVERSATION, CONVERSATION_ADDRESS);
    let now = f.host.now();
    let owner = Identity::generate().expect("owner");
    let (envelope, _) = sign_offering(&owner, variant_offering(), now);
    let err =
        enquiry_ops::set(&f.host, input(Some(tap(&envelope, None)))).await.expect_err("refused");
    let data = error_data(err);
    assert_eq!(data["code"], "as-listed-not-complete");
    assert_eq!(data["reason"], "variant-required");

    // A variant the offering does not hold.
    let f = fixture();
    stub_conversation(&f.host, CONVERSATION, CONVERSATION_ADDRESS);
    let now = f.host.now();
    let owner = Identity::generate().expect("owner");
    let (envelope, _) = sign_offering(&owner, variant_offering(), now);
    let err = enquiry_ops::set(&f.host, input(Some(tap(&envelope, Some("xl")))))
        .await
        .expect_err("refused");
    assert_eq!(error_data(err)["reason"], "variant-unknown");

    // A malformed variant id is the same answer as an unknown one.
    let f = fixture();
    stub_conversation(&f.host, CONVERSATION, CONVERSATION_ADDRESS);
    let now = f.host.now();
    let owner = Identity::generate().expect("owner");
    let (envelope, _) = sign_offering(&owner, variant_offering(), now);
    let err = enquiry_ops::set(&f.host, input(Some(tap(&envelope, Some("Bad Id")))))
        .await
        .expect_err("refused");
    let data = error_data(err);
    assert_eq!(data["code"], "as-listed-not-complete");
    assert_eq!(data["reason"], "variant-unknown");

    // A variant on an offering that offers none.
    let f = fixture();
    stub_conversation(&f.host, CONVERSATION, CONVERSATION_ADDRESS);
    let now = f.host.now();
    let owner = Identity::generate().expect("owner");
    let (envelope, _) = sign_offering(&owner, ready_offering(intent::PaymentModel::Fixed), now);
    let err = enquiry_ops::set(&f.host, input(Some(tap(&envelope, Some("m")))))
        .await
        .expect_err("refused");
    assert_eq!(error_data(err)["reason"], "variant-not-offered");
}

#[tokio::test]
async fn the_owner_answers_with_the_variant_amount() {
    let f = fixture();
    let now = f.host.now();
    let peer = Identity::generate().expect("peer");
    let (enquiry_record, _) = variant_tap_from(&f, &peer, Some("l"), now).await;

    let outcome = as_listed_ops::answer_as_listed(&f.host, &enquiry_record, Trigger::Driver, now)
        .await
        .expect("answer");
    let Outcome::Quoted(quoted) = outcome else {
        panic!("the owner must answer a variant tap");
    };

    let quote = disclosures::load_quote(&f.host, &quoted.record_id, now)
        .await
        .expect("load the answer's quote");
    let amounts: Vec<i64> =
        quote.terms.commitments.iter().map(|c| c.declared_value_minor).collect();
    assert_eq!(amounts, vec![1_300, 1_300]);
    assert_eq!(quote.terms.scope.text, "Hedge trimming — Size L");
}

#[tokio::test]
async fn the_owner_waits_when_the_current_version_dropped_the_variant() {
    let f = fixture();
    let now = f.host.now();
    let peer = Identity::generate().expect("peer");
    let (enquiry_record, payload) = variant_tap_from(&f, &peer, Some("l"), now).await;

    let mut changed = variant_offering();
    changed.variants.retain(|v| v.variant_id != "l");
    let (envelope, _changed) = sign_offering(&f.master, changed, now + 10);
    let record_id = intent::verify_envelope(&envelope, now + 10).record_id.expect("intent record");
    stub_catalog(&f.host, &envelope, &record_id, &payload.intent_id, "active");

    let outcome =
        as_listed_ops::answer_as_listed(&f.host, &enquiry_record, Trigger::Driver, now + 10)
            .await
            .expect("answer");
    assert!(
        matches!(outcome, Outcome::Waiting("variant-unknown")),
        "a dropped variant waits instead of declining"
    );
}

#[tokio::test]
async fn the_automatic_acceptance_builds_with_the_stored_variant() {
    let f = fixture();
    let now = f.host.now();
    let owner = Identity::generate().expect("owner");
    let peer = Identity::generate().expect("peer");
    let tap = variant_tap(&owner, now);
    let enquiry_record =
        hold_enquiry_with(&f.host, &peer, &tap, Some("l"), now + 3_600, now, &f.master_did).await;
    hold_tap_with(&f.host, &tap, Some("l"), &enquiry_record, now + 3_600, now).await;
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
    assert_eq!(outcome, AutoAccept::Accepted);
    let row: AsListedRow =
        get_row(&f.host, AS_LISTED, &enquiry_record).await.expect("read").expect("tap row");
    assert_eq!(row.state, AsListedState::Accepted);
}

#[tokio::test]
async fn the_status_read_names_the_variant_reason() {
    let f = fixture();
    let now = f.host.now();
    let peer = Identity::generate().expect("peer");
    let (_enquiry_record, payload) = variant_tap_from(&f, &peer, Some("l"), now).await;

    let mut changed = variant_offering();
    changed.variants.retain(|v| v.variant_id != "l");
    let (envelope, _changed) = sign_offering(&f.master, changed, now + 10);
    let record_id = intent::verify_envelope(&envelope, now + 10).record_id.expect("intent record");
    stub_catalog(&f.host, &envelope, &record_id, &payload.intent_id, "active");

    let status = as_listed_status_at(
        &f.host,
        AsListedStatusInput { intent_id: payload.intent_id },
        now + 10,
    )
    .await
    .expect("status");
    assert_eq!(status.waiting.len(), 1);
    assert_eq!(status.waiting[0].reason, "variant-unknown");
}
