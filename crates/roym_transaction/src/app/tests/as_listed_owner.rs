//! Service tests for the owner's answer to an as-listed tap.

use serde_json::json;
use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::{
    as_listed::{self, AsListed},
    backup::{Bundle, ImportInput, SECTION_LEDGER},
    deal::{ExtensionRef, transition::CommitmentState},
    intent::{self, Acceptance, BookingTerms, DEFAULT_INSTANT_CAP, IntentPayload, IntentStatus},
    method::NoParams,
    paging,
    progress::{AgreementState, CommitmentProgress, FormedAs},
    record::{Envelope, RecordDraft},
    signing::{self, CERTIFICATE_ID, CERTIFICATES},
    testing::TestHost,
    transaction::{self, DEFAULT_DATA_USE_NOTICE, ENQUIRY_VERSION, RECORD_ENQUIRY, TimeWindow},
};
use z32;

use super::{
    as_listed_fixture::{CONVERSATION, consent, offering, sign_offering, want_offering},
    fixture,
};
use crate::app::{
    AGREEMENTS, AgreementRow, LEDGER, QUOTES, RecordPointerRow,
    as_listed_ops::{
        self, AnswerRow, AnswerState, FromOfferingInput, OPEN_INSTANT_SECS, Trigger,
        answer::{Outcome, answer_from_offering_at, answer_id},
    },
    backup,
    decide::{self, DecisionRow, DecisionState},
    delete_row, disclosures, enquiry_ops, get_row,
    ledger::LedgerKind,
    put_row,
};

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

fn stub_catalog_missing(host: &TestHost) {
    host.on_call("catalog", "intent.get", |_params| Ok("null".to_string()));
}

fn enquiry(
    peer: &Identity,
    intent_id: &str,
    consent: AsListed,
    sequence: u32,
    issued_at: u64,
) -> (String, transaction::EnquiryPayload) {
    let peer_did = substrate::derive_did_key(&peer.public_key());
    let enquiry_id =
        transaction::derive_enquiry_id(CONVERSATION, &peer_did, sequence).expect("enquiry id");
    let payload = transaction::EnquiryPayload {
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
    payload: &transaction::EnquiryPayload,
    now: u64,
    owner: &str,
) -> String {
    let v = transaction::verify_enquiry(envelope, now);
    assert!(v.verified, "{:?}", v.reason);
    enquiry_ops::store_received_enquiry(&f.host, envelope, &v, payload, now, owner)
        .await
        .expect("store enquiry");
    v.record_id.expect("record id")
}

/// Signs an offering owned by this fixture's owner, serves it from the catalog
/// stub, and holds one tap from `peer`.
pub(super) async fn tap(
    f: &super::TestFixture,
    peer: &Identity,
    acceptance: Acceptance,
    cap: u16,
    now: u64,
) -> (String, IntentPayload, String) {
    let (envelope, payload) = sign_offering(&f.master, offering(acceptance, cap), now);
    let v = intent::verify_envelope(&envelope, now);
    let record_id = v.record_id.expect("intent record id");
    stub_catalog(&f.host, &envelope, &record_id, &payload.intent_id, "active");
    let (env, enquiry_payload) =
        enquiry(peer, &payload.intent_id, consent(&record_id, now + 3_600), 1, now);
    let enquiry_record = hold(f, &env, &enquiry_payload, now, &f.master_did).await;
    (enquiry_record, payload, record_id)
}

#[tokio::test]
async fn an_instant_offering_is_answered_by_the_driver_with_no_owner_action() {
    let f = fixture();
    let now = f.host.now();
    let peer = Identity::generate().expect("peer");
    let (enquiry_record, _, _) =
        tap(&f, &peer, Acceptance::Instant, DEFAULT_INSTANT_CAP, now).await;

    let outcome = as_listed_ops::answer_as_listed(&f.host, &enquiry_record, Trigger::Driver, now)
        .await
        .expect("answer");
    assert!(matches!(outcome, Outcome::Quoted(_)), "the driver must answer an instant offering");

    let answer: AnswerRow = get_row(&f.host, LEDGER, &answer_id(&enquiry_record))
        .await
        .expect("read")
        .expect("answer row");
    assert_eq!(answer.state, AnswerState::Answered);
    let ptr: RecordPointerRow =
        get_row(&f.host, QUOTES, &answer.quote_id).await.expect("read").expect("quote");
    assert_eq!(ptr.formed_as, Some(FormedAs::AsListedInstant));
}

#[tokio::test]
async fn a_confirm_first_offering_waits_and_from_offering_answers_it() {
    let f = fixture();
    let now = f.host.now();
    let peer = Identity::generate().expect("peer");
    let (enquiry_record, _, _) =
        tap(&f, &peer, Acceptance::ConfirmFirst, DEFAULT_INSTANT_CAP, now).await;

    let outcome = as_listed_ops::answer_as_listed(&f.host, &enquiry_record, Trigger::Driver, now)
        .await
        .expect("answer");
    assert!(matches!(outcome, Outcome::Waiting("confirm-first")));
    assert!(
        get_row::<AnswerRow, _>(&f.host, LEDGER, &answer_id(&enquiry_record))
            .await
            .expect("read")
            .is_none(),
        "a waiting outcome writes nothing"
    );

    answer_from_offering_at(
        &f.host,
        FromOfferingInput { enquiry_record_id: enquiry_record.clone() },
        now,
    )
    .await
    .expect("owner answer");
    let answer: AnswerRow = get_row(&f.host, LEDGER, &answer_id(&enquiry_record))
        .await
        .expect("read")
        .expect("answer row");
    assert_eq!(answer.formed_as, FormedAs::AsListedConfirmed);
    assert_eq!(answer.state, AnswerState::Answered);
}

#[tokio::test]
async fn a_withdrawn_offering_is_declined_with_offering_withdrawn() {
    let f = fixture();
    let now = f.host.now();
    let peer = Identity::generate().expect("peer");
    let (enquiry_record, payload, _) =
        tap(&f, &peer, Acceptance::Instant, DEFAULT_INSTANT_CAP, now).await;

    let mut withdrawn = payload.clone();
    withdrawn.status = IntentStatus::Withdrawn;
    let (envelope, withdrawn) = sign_offering(&f.master, withdrawn, now);
    let record_id = intent::verify_envelope(&envelope, now).record_id.expect("record");
    stub_catalog(&f.host, &envelope, &record_id, &withdrawn.intent_id, "withdrawn");

    let outcome = as_listed_ops::answer_as_listed(&f.host, &enquiry_record, Trigger::Driver, now)
        .await
        .expect("answer");
    assert!(matches!(outcome, Outcome::Declined));
    let answer: AnswerRow = get_row(&f.host, LEDGER, &answer_id(&enquiry_record))
        .await
        .expect("read")
        .expect("answer row");
    assert_eq!(answer.code.as_deref(), Some("offering-withdrawn"));
}

#[tokio::test]
async fn a_missing_offering_is_declined_with_offering_withdrawn() {
    let f = fixture();
    let now = f.host.now();
    let peer = Identity::generate().expect("peer");
    let (enquiry_record, _, _) =
        tap(&f, &peer, Acceptance::Instant, DEFAULT_INSTANT_CAP, now).await;
    stub_catalog_missing(&f.host);

    let outcome = as_listed_ops::answer_as_listed(&f.host, &enquiry_record, Trigger::Driver, now)
        .await
        .expect("answer");
    assert!(matches!(outcome, Outcome::Declined));
}

#[tokio::test]
async fn an_expired_consent_is_declined_with_consent_expired() {
    let f = fixture();
    let now = f.host.now();
    let peer = Identity::generate().expect("peer");
    let (envelope, payload) = sign_offering(&f.master, offering(Acceptance::Instant, 20), now);
    let record_id = intent::verify_envelope(&envelope, now).record_id.expect("record");
    stub_catalog(&f.host, &envelope, &record_id, &payload.intent_id, "active");
    let (env, enquiry_payload) =
        enquiry(&peer, &payload.intent_id, consent(&record_id, now + 60), 1, now);
    let enquiry_record = hold(&f, &env, &enquiry_payload, now, &f.master_did).await;

    let outcome =
        as_listed_ops::answer_as_listed(&f.host, &enquiry_record, Trigger::Driver, now + 61)
            .await
            .expect("answer");
    assert!(matches!(outcome, Outcome::Declined));
    let answer: AnswerRow = get_row(&f.host, LEDGER, &answer_id(&enquiry_record))
        .await
        .expect("read")
        .expect("answer row");
    assert_eq!(answer.code.as_deref(), Some("consent-expired"));
}

#[tokio::test]
async fn the_cap_makes_an_instant_offering_wait() {
    let f = fixture();
    let now = f.host.now();
    let peer = Identity::generate().expect("peer");
    let (enquiry_record, payload, record_id) = tap(&f, &peer, Acceptance::Instant, 1, now).await;

    let terms = as_listed::terms_from_offering(
        &payload,
        &f.master_did,
        &consent(&record_id, now + 3_600),
        now,
    )
    .expect("terms");
    put_row(
        &f.host,
        AGREEMENTS,
        "rec_open_instant",
        &AgreementRow {
            quote_record_id: "rec_open_instant".to_string(),
            quote_id: "quo_open".to_string(),
            conversation: "conv_other".to_string(),
            counterparty_did: "did:key:zSomeoneElse".to_string(),
            quote_author_did: f.master_did.clone(),
            terms,
            state: Some(AgreementState::Agreed),
            state_reason: None,
            cancel_reason: None,
            seq: Some(1),
            commitments: Vec::new(),
            agreed_at_secs: Some(now),
            counterparty: None,
            quote_author: None,
            formed_as: Some(FormedAs::AsListedInstant),
            updated_at_secs: now,
        },
    )
    .await
    .expect("seed agreement");

    let outcome = as_listed_ops::answer_as_listed(&f.host, &enquiry_record, Trigger::Driver, now)
        .await
        .expect("answer");
    assert!(matches!(outcome, Outcome::Waiting("cap-reached")));
}

#[tokio::test]
async fn a_second_tap_from_one_counterparty_waits() {
    let f = fixture();
    let now = f.host.now();
    let peer = Identity::generate().expect("peer");
    let (enquiry_record, payload, record_id) = tap(&f, &peer, Acceptance::Instant, 20, now).await;
    let first = as_listed_ops::answer_as_listed(&f.host, &enquiry_record, Trigger::Driver, now)
        .await
        .expect("first answer");
    assert!(matches!(first, Outcome::Quoted(_)));

    let (env, enquiry_payload) =
        enquiry(&peer, &payload.intent_id, consent(&record_id, now + 3_600), 2, now);
    let second = hold(&f, &env, &enquiry_payload, now, &f.master_did).await;
    let outcome = as_listed_ops::answer_as_listed(&f.host, &second, Trigger::Driver, now)
        .await
        .expect("second answer");
    assert!(matches!(outcome, Outcome::Waiting("counterparty-holds-one")));
}

#[tokio::test]
async fn a_failing_certificate_makes_the_offering_wait() {
    let f = fixture();
    let now = f.host.now();
    let peer = Identity::generate().expect("peer");
    let (enquiry_record, _, _) = tap(&f, &peer, Acceptance::Instant, 20, now).await;
    delete_row(&f.host, CERTIFICATES, CERTIFICATE_ID).await.expect("remove certificate");

    let outcome = as_listed_ops::answer_as_listed(&f.host, &enquiry_record, Trigger::Driver, now)
        .await
        .expect("answer");
    assert!(matches!(outcome, Outcome::Waiting("signing-not-ready")));
}

#[tokio::test]
async fn two_answers_of_one_tap_make_one_quote() {
    let f = fixture();
    let now = f.host.now();
    let peer = Identity::generate().expect("peer");
    let (enquiry_record, _, _) = tap(&f, &peer, Acceptance::Instant, 20, now).await;

    let first = as_listed_ops::answer_as_listed(&f.host, &enquiry_record, Trigger::Driver, now)
        .await
        .expect("first answer");
    let second = as_listed_ops::answer_as_listed(&f.host, &enquiry_record, Trigger::Driver, now)
        .await
        .expect("second answer");
    let (Outcome::Quoted(first), Outcome::Quoted(second)) = (first, second) else {
        panic!("both answers must quote");
    };
    assert_eq!(first.quote_id, second.quote_id);
    assert_eq!(first.record_id, second.record_id);

    let quotes = paging::count(&f.host, QUOTES, None).await.expect("count");
    assert_eq!(quotes, 1, "one tap makes at most one quote");
}

pub(super) async fn agreement_row(
    f: &super::TestFixture,
    offering: &IntentPayload,
    record_id: &str,
    quote_id: &str,
    counterparty: &str,
    now: u64,
) -> AgreementRow {
    let terms = as_listed::terms_from_offering(
        offering,
        &f.master_did,
        &consent(record_id, now + 3_600),
        now,
    )
    .expect("terms");
    AgreementRow {
        quote_record_id: record_id.to_string(),
        quote_id: quote_id.to_string(),
        conversation: "conv_other".to_string(),
        counterparty_did: counterparty.to_string(),
        quote_author_did: f.master_did.clone(),
        terms,
        state: Some(AgreementState::Agreed),
        state_reason: None,
        cancel_reason: None,
        seq: Some(1),
        commitments: Vec::new(),
        agreed_at_secs: Some(now),
        counterparty: None,
        quote_author: None,
        formed_as: Some(FormedAs::AsListedInstant),
        updated_at_secs: now,
    }
}

#[tokio::test]
async fn many_taps_before_any_acceptance_make_only_cap_quotes() {
    let f = fixture();
    let now = f.host.now();
    let mut taps = Vec::new();
    for _ in 0..3 {
        let peer = Identity::generate().expect("peer");
        let (enquiry, _, _) = tap(&f, &peer, Acceptance::Instant, 2, now).await;
        taps.push(enquiry);
    }

    let first = as_listed_ops::answer_as_listed(&f.host, &taps[0], Trigger::Driver, now)
        .await
        .expect("first");
    let second = as_listed_ops::answer_as_listed(&f.host, &taps[1], Trigger::Driver, now)
        .await
        .expect("second");
    let third = as_listed_ops::answer_as_listed(&f.host, &taps[2], Trigger::Driver, now)
        .await
        .expect("third");
    assert!(matches!(first, Outcome::Quoted(_)));
    assert!(matches!(second, Outcome::Quoted(_)));
    assert!(matches!(third, Outcome::Waiting("cap-reached")));
}

#[tokio::test]
async fn an_agreement_with_a_filed_half_no_longer_counts() {
    let f = fixture();
    let now = f.host.now();
    let peer = Identity::generate().expect("peer");
    let (enquiry, payload, record_id) = tap(&f, &peer, Acceptance::Instant, 1, now).await;
    as_listed_ops::answer_as_listed(&f.host, &enquiry, Trigger::Driver, now).await.expect("answer");
    let answer: AnswerRow =
        get_row(&f.host, LEDGER, &answer_id(&enquiry)).await.expect("read").expect("answer");

    put_row(
        &f.host,
        LEDGER,
        &decide::decision_id(&answer.quote_id),
        &DecisionRow {
            kind: "decision".to_string(),
            state: DecisionState::Agreed,
            agreement: "rec_filed".to_string(),
            quote_id: answer.quote_id.clone(),
            reason: None,
            created_at_secs: now,
        },
    )
    .await
    .expect("decision");
    let mut row =
        agreement_row(&f, &payload, &record_id, &answer.quote_id, &f.master_did, now).await;
    row.commitments = vec![CommitmentProgress {
        commitment_id: "c1".to_string(),
        state: CommitmentState::Fulfilled,
        reason: None,
        claimed: Some(true),
        halves: vec!["rec_half".to_string()],
    }];
    put_row(&f.host, AGREEMENTS, "rec_filed", &row).await.expect("agreement");

    let (next, _, _) =
        tap(&f, &Identity::generate().expect("peer"), Acceptance::Instant, 1, now).await;
    let outcome = as_listed_ops::answer_as_listed(&f.host, &next, Trigger::Driver, now)
        .await
        .expect("second answer");
    assert!(matches!(outcome, Outcome::Quoted(_)));
}

#[tokio::test]
async fn an_agreement_older_than_seven_days_no_longer_counts() {
    let f = fixture();
    let now = f.host.now();
    let (_, payload, record_id) =
        tap(&f, &Identity::generate().expect("peer"), Acceptance::Instant, 1, now).await;
    let mut row = agreement_row(
        &f,
        &payload,
        &record_id,
        "quo_old",
        "did:key:zSomeoneElse",
        now - OPEN_INSTANT_SECS - 1,
    )
    .await;
    row.agreed_at_secs = Some(now - OPEN_INSTANT_SECS - 1);
    put_row(&f.host, AGREEMENTS, "rec_old", &row).await.expect("agreement");

    let (enquiry, _, _) =
        tap(&f, &Identity::generate().expect("peer"), Acceptance::Instant, 1, now).await;
    let outcome = as_listed_ops::answer_as_listed(&f.host, &enquiry, Trigger::Driver, now)
        .await
        .expect("answer");
    assert!(matches!(outcome, Outcome::Quoted(_)));
}

#[tokio::test]
async fn a_declined_instant_quote_frees_its_place() {
    let f = fixture();
    let now = f.host.now();
    let peer = Identity::generate().expect("peer");
    let (enquiry, _, _) = tap(&f, &peer, Acceptance::Instant, 1, now).await;
    as_listed_ops::answer_as_listed(&f.host, &enquiry, Trigger::Driver, now).await.expect("answer");
    let answer: AnswerRow =
        get_row(&f.host, LEDGER, &answer_id(&enquiry)).await.expect("read").expect("answer");
    let mut ptr: RecordPointerRow =
        get_row(&f.host, QUOTES, &answer.quote_id).await.expect("read").expect("quote");
    ptr.declined_at_secs = Some(now);
    put_row(&f.host, QUOTES, &answer.quote_id, &ptr).await.expect("decline the quote");

    let (next, _, _) =
        tap(&f, &Identity::generate().expect("peer"), Acceptance::Instant, 1, now).await;
    let outcome = as_listed_ops::answer_as_listed(&f.host, &next, Trigger::Driver, now)
        .await
        .expect("second answer");
    assert!(matches!(outcome, Outcome::Quoted(_)));
}

#[tokio::test]
async fn one_counterparty_tapping_twice_gets_one_instant_quote() {
    let f = fixture();
    let now = f.host.now();
    let peer = Identity::generate().expect("peer");
    let (first, payload, record_id) = tap(&f, &peer, Acceptance::Instant, 20, now).await;
    as_listed_ops::answer_as_listed(&f.host, &first, Trigger::Driver, now)
        .await
        .expect("first answer");

    let (env, enquiry_payload) =
        enquiry(&peer, &payload.intent_id, consent(&record_id, now + 3_600), 2, now);
    let second = hold(&f, &env, &enquiry_payload, now, &f.master_did).await;
    let outcome = as_listed_ops::answer_as_listed(&f.host, &second, Trigger::Driver, now)
        .await
        .expect("second answer");
    assert!(matches!(outcome, Outcome::Waiting("counterparty-holds-one")));
    let quotes = paging::count(&f.host, QUOTES, None).await.expect("count");
    assert_eq!(quotes, 1, "one tap makes at most one quote");
}

#[tokio::test]
async fn an_answer_that_reached_its_fence_is_resumed_with_the_same_quote_id() {
    let f = fixture();
    let now = f.host.now();
    let peer = Identity::generate().expect("peer");
    let (enquiry, payload, _) = tap(&f, &peer, Acceptance::Instant, 20, now).await;
    let quote_id = transaction::derive_quote_id(CONVERSATION, &f.master_did, 1).expect("quote id");
    put_row(
        &f.host,
        LEDGER,
        &answer_id(&enquiry),
        &AnswerRow {
            kind: LedgerKind::Answer,
            enquiry_record_id: enquiry.clone(),
            conversation: CONVERSATION.to_string(),
            intent_id: payload.intent_id.clone(),
            quote_id: quote_id.clone(),
            sequence: 1,
            quote_record_id: None,
            formed_as: FormedAs::AsListedInstant,
            state: AnswerState::Answering,
            code: None,
            created_at_secs: now,
        },
    )
    .await
    .expect("fence");

    let mut warnings = Vec::new();
    as_listed_ops::answer_waiting(&f.host, now, &mut warnings).await;
    assert!(warnings.is_empty(), "{warnings:?}");
    let answer: AnswerRow =
        get_row(&f.host, LEDGER, &answer_id(&enquiry)).await.expect("read").expect("answer");
    assert_eq!(answer.state, AnswerState::Answered);
    assert_eq!(answer.quote_id, quote_id);
    assert!(
        get_row::<RecordPointerRow, _>(&f.host, QUOTES, &quote_id).await.expect("read").is_some(),
        "the resume signs the same quote"
    );
}

#[tokio::test]
async fn a_resumed_answer_whose_consent_passed_ends_without_a_card() {
    let f = fixture();
    let now = f.host.now();
    let peer = Identity::generate().expect("peer");
    let (enquiry, payload, _) = tap(&f, &peer, Acceptance::Instant, 20, now).await;
    let quote_id = transaction::derive_quote_id(CONVERSATION, &f.master_did, 1).expect("quote id");
    put_row(
        &f.host,
        LEDGER,
        &answer_id(&enquiry),
        &AnswerRow {
            kind: LedgerKind::Answer,
            enquiry_record_id: enquiry.clone(),
            conversation: CONVERSATION.to_string(),
            intent_id: payload.intent_id.clone(),
            quote_id: quote_id.clone(),
            sequence: 1,
            quote_record_id: None,
            formed_as: FormedAs::AsListedInstant,
            state: AnswerState::Answering,
            code: None,
            created_at_secs: now,
        },
    )
    .await
    .expect("fence");

    let later = now + 3_601;
    let mut warnings = Vec::new();
    as_listed_ops::answer_waiting(&f.host, later, &mut warnings).await;
    assert!(warnings.is_empty(), "{warnings:?}");
    let answer: AnswerRow =
        get_row(&f.host, LEDGER, &answer_id(&enquiry)).await.expect("read").expect("answer");
    assert_eq!(answer.state, AnswerState::Declined);
    assert_eq!(answer.code.as_deref(), Some("consent-expired"));
    assert!(
        get_row::<RecordPointerRow, _>(&f.host, QUOTES, &quote_id).await.expect("read").is_none(),
        "a passed consent signs no quote"
    );
    assert!(
        f.host
            .sent_cards()
            .iter()
            .filter_map(|body| serde_json::from_str::<serde_json::Value>(body).ok())
            .all(|card| card["type"] != "deal-decline"),
        "the owner sends no decline card for a tap that ended"
    );

    let mut again = Vec::new();
    as_listed_ops::answer_waiting(&f.host, later, &mut again).await;
    assert!(again.is_empty(), "{again:?}");
}

#[tokio::test]
async fn the_import_checks_answer_rows() {
    let f = fixture();
    let now = f.host.now();
    let peer = Identity::generate().expect("peer");
    let (enquiry_record, _, _) = tap(&f, &peer, Acceptance::Instant, 20, now).await;
    as_listed_ops::answer_as_listed(&f.host, &enquiry_record, Trigger::Driver, now)
        .await
        .expect("answer");

    let bundle = backup::export(&f.host, NoParams {}).await.expect("export");
    let mut sections = bundle.sections.clone();
    let rows = sections.get_mut(SECTION_LEDGER).expect("ledger");
    let row = rows
        .iter_mut()
        .find(|row| row["id"].as_str().is_some_and(|id| id.starts_with("answer:")))
        .expect("answer row");
    row["payload"]["quote_record_id"] = json!("rec_unknown");
    let mut tampered =
        Bundle::new(f.master_did.clone(), crate::app::SCHEMA_VERSION, sections).expect("bundle");
    signing::sign_bundle(&f.host, &mut tampered, now).await.expect("sign");
    let err = backup::import(&f.host, ImportInput { bundle: tampered }).await.expect_err("refused");
    let message = err.error.expect("error").message;
    assert!(message.contains("answer:"), "{message}");
}

/// A changed offering is answered from its current version, so the quote
/// differs from the tapped one and the counterparty sees a normal quote.
#[tokio::test]
async fn a_changed_offering_answers_from_the_current_version() {
    let f = fixture();
    let now = f.host.now();
    let peer = Identity::generate().expect("peer");
    let (enquiry_record, tapped, tapped_record_id) =
        tap(&f, &peer, Acceptance::Instant, DEFAULT_INSTANT_CAP, now).await;
    let tapped_terms = as_listed::terms_from_offering(
        &tapped,
        &f.master_did,
        &consent(&tapped_record_id, now + 3_600),
        now,
    )
    .expect("tapped terms");

    let mut changed = tapped.clone();
    let price = changed.price.as_mut().expect("price terms");
    price.amount_minor = Some(9_900);
    let (envelope, changed) = sign_offering(&f.master, changed, now + 10);
    let record_id = intent::verify_envelope(&envelope, now + 10).record_id.expect("intent record");
    stub_catalog(&f.host, &envelope, &record_id, &changed.intent_id, "active");

    let outcome =
        as_listed_ops::answer_as_listed(&f.host, &enquiry_record, Trigger::Driver, now + 10)
            .await
            .expect("answer");
    let Outcome::Quoted(quoted) = outcome else {
        panic!("the owner's node must answer the changed offering");
    };

    let quoted = disclosures::load_quote(&f.host, &quoted.record_id, now + 10)
        .await
        .expect("load the answer's quote");
    let quoted_amounts: Vec<i64> =
        quoted.terms.commitments.iter().map(|c| c.declared_value_minor).collect();
    let tapped_amounts: Vec<i64> =
        tapped_terms.commitments.iter().map(|c| c.declared_value_minor).collect();
    assert_ne!(quoted_amounts, tapped_amounts, "the answer follows the current version");
    assert!(
        quoted_amounts.contains(&9_900),
        "the quote carries the current price: {quoted_amounts:?}"
    );
}

/// The owner's answer quotes the slot without reserving it. The writer's
/// reserve decides later.
#[tokio::test]
async fn the_answer_quotes_a_slot_without_reserving_it() {
    let f = fixture();
    let now = f.host.now();
    let peer = Identity::generate().expect("peer");

    let mut payload = offering(Acceptance::Instant, DEFAULT_INSTANT_CAP);
    payload.extension = Some(ExtensionRef { id: "scheduling".to_string(), version: 1 });
    payload.booking = Some(BookingTerms {
        lead_time_secs: 0,
        cancellation_window_secs: 3_600,
        max_per_booking: 1,
    });
    payload.not_limited = false;
    let (envelope, payload) = sign_offering(&f.master, payload, now);
    let record_id = intent::verify_envelope(&envelope, now).record_id.expect("intent record");
    stub_catalog(&f.host, &envelope, &record_id, &payload.intent_id, "active");

    let window = TimeWindow { earliest_secs: now + 1_000, latest_secs: now + 4_600 };
    let slot_id =
        intent::derive_slot_id(&payload.intent_id, window.earliest_secs, window.latest_secs)
            .expect("slot id");
    let mut tapped = consent(&record_id, now + 3_600);
    tapped.slot = Some(as_listed::SlotChoice { slot_id: slot_id.clone(), window });
    let (env, enquiry_payload) = enquiry(&peer, &payload.intent_id, tapped, 1, now);
    let enquiry_record = hold(&f, &env, &enquiry_payload, now, &f.master_did).await;

    let prepared = serde_json::to_string(
        &json!({ "window": { "earliest_secs": window.earliest_secs, "latest_secs": window.latest_secs } }),
    )
    .expect("prepare answer");
    f.host.on_call("scheduling", "reservation.prepare", move |_params| Ok(prepared.clone()));

    let outcome = as_listed_ops::answer_as_listed(&f.host, &enquiry_record, Trigger::Driver, now)
        .await
        .expect("answer");
    assert!(matches!(outcome, Outcome::Quoted(_)), "the answer quotes the slot");

    let status = as_listed_ops::status::as_listed_status_at(
        &f.host,
        as_listed_ops::AsListedStatusInput { intent_id: payload.intent_id },
        now,
    )
    .await
    .expect("status");
    assert!(status.waiting.is_empty(), "the tap is not left waiting");
    assert_eq!(status.acceptance, Acceptance::Instant);
    assert_eq!(
        f.scheduling.calls("reservation.reserve"),
        0,
        "the answer reserves nothing; the writer decides later"
    );
}

#[tokio::test]
async fn quote_from_offering_refuses_a_want() {
    let f = fixture();
    let now = f.host.now();
    let peer = Identity::generate().expect("peer");
    let (envelope, payload) = sign_offering(&f.master, want_offering(now), now);
    let verdict = intent::verify_envelope(&envelope, now);
    assert!(verdict.verified, "{:?}", verdict.reason);
    let record_id = verdict.record_id.expect("want record id");
    stub_catalog(&f.host, &envelope, &record_id, &payload.intent_id, "active");
    let (env, enquiry_payload) =
        enquiry(&peer, &payload.intent_id, consent(&record_id, now + 3_600), 1, now);
    let enquiry_record = hold(&f, &env, &enquiry_payload, now, &f.master_did).await;

    let err = answer_from_offering_at(
        &f.host,
        FromOfferingInput { enquiry_record_id: enquiry_record },
        now,
    )
    .await
    .expect_err("a want is not an offering");
    let data = err.error.expect("error").data.expect("data");
    assert_eq!(data["code"], "as-listed-waiting");
    assert_eq!(data["reason"], "not-an-offering");
}
