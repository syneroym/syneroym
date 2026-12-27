//! Service tests for the counterparty's automatic acceptance.

use serde_json::json;
use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::{
    as_listed::{self, AsListed},
    backup::{Bundle, ImportInput, SECTION_LEDGER},
    deal::DealTerms,
    intent::{self, PaymentModel},
    method::NoParams,
    record::{Envelope, RECORD_QUOTE, RecordDraft},
    signing,
    testing::{
        TestHost,
        sd::{PlainQuote, conceal_quote},
    },
    transaction::{
        self, Answers, DEFAULT_DATA_USE_NOTICE, ENQUIRY_VERSION, EnquiryPayload, QUOTE_VERSION,
        RECORD_ENQUIRY, derive_quote_id, verify_quote,
    },
};
use z32;

use super::{
    as_listed_fixture::{CONVERSATION, lang, offering_payload, sign_offering, variant_offering},
    fixture,
};
use crate::app::{
    AGREEMENTS, AS_LISTED, AgreementRow, DISCLOSURES, ENQUIRIES, ENQUIRY_HISTORY, LEDGER,
    RecordPointerRow,
    as_listed_ops::{
        AutoAcceptRow,
        accept::{AutoAccept, accept_waiting, auto_accept, auto_accept_id, same_terms},
    },
    backup, decline_ops, delete_row, disclosures,
    disclosures::DisclosureRow,
    enquiry_ops::{
        self,
        as_listed::{AsListedRow, AsListedState},
    },
    get_row, put_row,
    quote_ops::store_received_quote,
};

/// Signs and holds an as-listed enquiry from a peer, and returns its record id.
async fn hold_enquiry(
    host: &TestHost,
    peer: &Identity,
    tap: &Tap,
    valid_until_secs: u64,
    now: u64,
    owner_did: &str,
) -> String {
    hold_enquiry_with(host, peer, tap, None, valid_until_secs, now, owner_did).await
}

/// The same, naming a variant the person chose.
pub(super) async fn hold_enquiry_with(
    host: &TestHost,
    peer: &Identity,
    tap: &Tap,
    variant: Option<&str>,
    valid_until_secs: u64,
    now: u64,
    owner_did: &str,
) -> String {
    hold_enquiry_meta(host, peer, tap, (variant, None), valid_until_secs, now, owner_did).await
}

/// The same, with the chosen variant and the place the person found the
/// offering recorded.
pub(super) async fn hold_enquiry_meta(
    host: &TestHost,
    peer: &Identity,
    tap: &Tap,
    (variant, found_at): (Option<&str>, Option<&str>),
    valid_until_secs: u64,
    now: u64,
    owner_did: &str,
) -> String {
    let peer_did = substrate::derive_did_key(&peer.public_key());
    let enquiry_id =
        transaction::derive_enquiry_id(CONVERSATION, &peer_did, 1).expect("enquiry id");
    let payload = EnquiryPayload {
        enquiry_id: enquiry_id.clone(),
        conversation: CONVERSATION.to_string(),
        sequence: 1,
        intent_id: Some("int_tap".to_string()),
        categories: Vec::new(),
        description: None,
        as_listed: Some(AsListed {
            record_id: tap.record_id.clone(),
            slot: None,
            variant: variant.map(str::to_string),
            valid_until_secs,
        }),
        found_at: found_at.map(str::to_string),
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
    let (mut env, bytes) = Envelope::unsigned(draft, peer_did, None, now).expect("envelope");
    let sig = z32::encode(&peer.sign(&bytes).to_bytes());
    env.attach_signature(sig).expect("signature");
    let envelope = env.to_json().expect("json");
    let verdict = transaction::verify_enquiry(&envelope, now);
    enquiry_ops::store_received_enquiry(host, &envelope, &verdict, &payload, now, owner_did)
        .await
        .expect("store enquiry");
    verdict.record_id.expect("enquiry record id")
}

/// Stores a quote from the owner that answers the tap, and returns its record
/// id.
pub(super) async fn store_quote(
    host: &TestHost,
    counterparty_did: &str,
    owner: &Identity,
    enquiry_record: &str,
    terms: DealTerms,
    expires_at_secs: u64,
    now: u64,
) -> String {
    let issuer = substrate::derive_did_key(&owner.public_key());
    let quote_id = derive_quote_id(CONVERSATION, &issuer, 1).expect("quote id");
    let plain = PlainQuote {
        quote_id,
        conversation: CONVERSATION.to_string(),
        sequence: 1,
        answers: Answers::Enquiry { record_id: enquiry_record.to_string() },
        counterparty_did: counterparty_did.to_string(),
        terms,
    };
    let (payload, disclosures) = conceal_quote(plain, 7);
    let draft = RecordDraft {
        version: QUOTE_VERSION,
        record_type: RECORD_QUOTE.to_string(),
        subject: CONVERSATION.to_string(),
        payload: serde_json::to_value(&payload).expect("payload"),
        expires_at_secs: Some(expires_at_secs),
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(draft, issuer, None, now).expect("envelope");
    let sig = z32::encode(&owner.sign(&bytes).to_bytes());
    env.attach_signature(sig).expect("signature");
    let envelope = env.to_json().expect("json");
    let verdict = verify_quote(&envelope, now);
    let record_id = verdict.record_id.clone().expect("record id");
    store_received_quote(host, &envelope, &verdict, &payload, now, counterparty_did)
        .await
        .expect("store quote");
    disclosures::store(host, &record_id, RECORD_QUOTE, &disclosures, now)
        .await
        .expect("store disclosures");
    record_id
}

pub(super) struct Tap {
    pub(super) envelope: String,
    pub(super) record_id: String,
    pub(super) terms: DealTerms,
}

/// The offering a person tapped, with the terms it builds.
pub(super) fn tap(owner: &Identity, now: u64) -> Tap {
    let (envelope, payload) = sign_offering(owner, offering_payload(PaymentModel::Fixed), now);
    let verdict = intent::verify_envelope(&envelope, now);
    let record_id = verdict.record_id.expect("intent record");
    let consent = AsListed {
        record_id: record_id.clone(),
        slot: None,
        variant: None,
        valid_until_secs: now + 3_600,
    };
    let issuer = substrate::derive_did_key(&owner.public_key());
    let terms = as_listed::terms_from_offering(&payload, &issuer, &consent, now).expect("terms");
    Tap { envelope, record_id, terms }
}

/// The same, for the size L variant of a variant offering.
pub(super) fn variant_tap(owner: &Identity, now: u64) -> Tap {
    let (envelope, payload) = sign_offering(owner, variant_offering(), now);
    let verdict = intent::verify_envelope(&envelope, now);
    let record_id = verdict.record_id.expect("intent record");
    let consent = AsListed {
        record_id: record_id.clone(),
        slot: None,
        variant: Some("l".to_string()),
        valid_until_secs: now + 3_600,
    };
    let issuer = substrate::derive_did_key(&owner.public_key());
    let terms = as_listed::terms_from_offering(&payload, &issuer, &consent, now).expect("terms");
    Tap { envelope, record_id, terms }
}

pub(super) async fn hold_tap(
    host: &TestHost,
    tap: &Tap,
    enquiry_record: &str,
    valid_until_secs: u64,
    now: u64,
) {
    hold_tap_with(host, tap, None, enquiry_record, valid_until_secs, now).await
}

/// The same, storing the variant the tap named.
pub(super) async fn hold_tap_with(
    host: &TestHost,
    tap: &Tap,
    variant: Option<&str>,
    enquiry_record: &str,
    valid_until_secs: u64,
    now: u64,
) {
    let row = AsListedRow {
        enquiry_record_id: enquiry_record.to_string(),
        intent_id: "int_tap".to_string(),
        conversation: CONVERSATION.to_string(),
        envelope: tap.envelope.clone(),
        record_id: tap.record_id.clone(),
        slot: None,
        variant: variant.map(str::to_string),
        valid_until_secs,
        viewed_lang: "en".to_string(),
        viewed_via_mt: false,
        state: AsListedState::Waiting,
        reason: None,
        quote_record_id: None,
        created_at_secs: now,
    };
    put_row(host, AS_LISTED, enquiry_record, &row).await.expect("store tap");
}

async fn held_tap(host: &TestHost, enquiry_record: &str) -> AsListedRow {
    get_row(host, AS_LISTED, enquiry_record).await.expect("read").expect("tap row")
}

#[tokio::test]
async fn a_quote_with_the_listed_terms_is_accepted_with_no_person() {
    let f = fixture();
    let now = f.host.now();
    let owner = Identity::generate().expect("owner");
    let peer = Identity::generate().expect("peer");
    let tap = tap(&owner, now);
    let enquiry_record = hold_enquiry(&f.host, &peer, &tap, now + 3_600, now, &f.master_did).await;
    hold_tap(&f.host, &tap, &enquiry_record, now + 3_600, now).await;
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
    assert_eq!(held_tap(&f.host, &enquiry_record).await.state, AsListedState::Accepted);

    let agreement: AgreementRow =
        get_row(&f.host, AGREEMENTS, &quote_record).await.expect("read").expect("agreement");
    assert!(agreement.counterparty.is_some(), "the counterparty half is signed");
}

#[tokio::test]
async fn a_quote_that_differs_in_any_field_is_shown() {
    let f = fixture();
    let now = f.host.now();
    let owner = Identity::generate().expect("owner");
    let peer = Identity::generate().expect("peer");
    let tap = tap(&owner, now);
    let enquiry_record = hold_enquiry(&f.host, &peer, &tap, now + 3_600, now, &f.master_did).await;
    hold_tap(&f.host, &tap, &enquiry_record, now + 3_600, now).await;

    let mut different = tap.terms.clone();
    different.commitments[1].payee = Some("Someone Else".to_string());
    assert!(!same_terms(&tap.terms, &different, now, now, None));

    let quote_record =
        store_quote(&f.host, &f.master_did, &owner, &enquiry_record, different, now + 3_600, now)
            .await;
    let outcome =
        auto_accept(&f.host, &enquiry_record, &quote_record, now).await.expect("auto accept");
    assert_eq!(outcome, AutoAccept::Shown("terms-differ".to_string()));
    let row = held_tap(&f.host, &enquiry_record).await;
    assert_eq!(row.state, AsListedState::Shown);
    assert_eq!(row.reason.as_deref(), Some("terms-differ"));
}

#[tokio::test]
async fn a_quote_in_another_category_than_listed_is_shown() {
    let f = fixture();
    let now = f.host.now();
    let owner = Identity::generate().expect("owner");
    let peer = Identity::generate().expect("peer");
    let tap = tap(&owner, now);
    let enquiry_record = hold_enquiry(&f.host, &peer, &tap, now + 3_600, now, &f.master_did).await;
    hold_tap(&f.host, &tap, &enquiry_record, now + 3_600, now).await;

    let mut different = tap.terms.clone();
    assert_eq!(different.category.as_deref(), Some("agriculture"));
    different.category = Some("home-repair".to_string());

    let quote_record =
        store_quote(&f.host, &f.master_did, &owner, &enquiry_record, different, now + 3_600, now)
            .await;
    let outcome =
        auto_accept(&f.host, &enquiry_record, &quote_record, now).await.expect("auto accept");
    assert_eq!(outcome, AutoAccept::Shown("terms-differ".to_string()));
    assert_eq!(held_tap(&f.host, &enquiry_record).await.state, AsListedState::Shown);
}

#[tokio::test]
async fn a_quote_signed_by_another_identity_is_shown() {
    let f = fixture();
    let now = f.host.now();
    let owner = Identity::generate().expect("owner");
    let other = Identity::generate().expect("other signer");
    let peer = Identity::generate().expect("peer");
    let tap = tap(&owner, now);
    let enquiry_record = hold_enquiry(&f.host, &peer, &tap, now + 3_600, now, &f.master_did).await;
    hold_tap(&f.host, &tap, &enquiry_record, now + 3_600, now).await;

    // Another key signs the listed terms. The owner of the offering is not
    // the quote's issuer, so the counterparty must show the quote, not let it
    // bind this person with no screen.
    let quote_record = store_quote(
        &f.host,
        &f.master_did,
        &other,
        &enquiry_record,
        tap.terms.clone(),
        now + 3_600,
        now,
    )
    .await;
    let outcome =
        auto_accept(&f.host, &enquiry_record, &quote_record, now).await.expect("auto accept");
    assert_eq!(outcome, AutoAccept::Shown("not-complete".to_string()));
    assert_eq!(held_tap(&f.host, &enquiry_record).await.state, AsListedState::Shown);
}

#[tokio::test]
async fn a_quote_issued_after_the_consent_time_is_shown() {
    let f = fixture();
    let now = f.host.now();
    let owner = Identity::generate().expect("owner");
    let peer = Identity::generate().expect("peer");
    let tap = tap(&owner, now);
    let enquiry_record = hold_enquiry(&f.host, &peer, &tap, now + 60, now, &f.master_did).await;
    hold_tap(&f.host, &tap, &enquiry_record, now + 60, now).await;
    let quote_record = store_quote(
        &f.host,
        &f.master_did,
        &owner,
        &enquiry_record,
        tap.terms.clone(),
        now + 3_600,
        now + 61,
    )
    .await;

    let outcome =
        auto_accept(&f.host, &enquiry_record, &quote_record, now + 61).await.expect("auto accept");
    assert_eq!(outcome, AutoAccept::Shown("consent-expired".to_string()));
}

#[tokio::test]
async fn the_acceptance_carries_the_stored_viewed_fields() {
    let f = fixture();
    let now = f.host.now();
    let owner = Identity::generate().expect("owner");
    let peer = Identity::generate().expect("peer");
    let tap = tap(&owner, now);
    let enquiry_record = hold_enquiry(&f.host, &peer, &tap, now + 3_600, now, &f.master_did).await;
    hold_tap(&f.host, &tap, &enquiry_record, now + 3_600, now).await;
    let mut row = held_tap(&f.host, &enquiry_record).await;
    row.viewed_lang = "hi".to_string();
    row.viewed_via_mt = true;
    put_row(&f.host, AS_LISTED, &enquiry_record, &row).await.expect("update tap");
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

    auto_accept(&f.host, &enquiry_record, &quote_record, now).await.expect("auto accept");
    let agreement: AgreementRow =
        get_row(&f.host, AGREEMENTS, &quote_record).await.expect("read").expect("agreement");
    let half = agreement.counterparty.expect("half");
    let verdict = transaction::verify_agreement_receipt(&half.envelope, now);
    let payload = verdict.payload.expect("payload");
    assert_eq!(payload.viewed_lang, lang("hi"));
    assert!(payload.viewed_via_mt);
}

#[tokio::test]
async fn a_signing_error_keeps_the_row_waiting_and_the_next_drive_accepts() {
    let f = fixture();
    let now = f.host.now();
    let owner = Identity::generate().expect("owner");
    let peer = Identity::generate().expect("peer");
    let tap = tap(&owner, now);
    let enquiry_record = hold_enquiry(&f.host, &peer, &tap, now + 3_600, now, &f.master_did).await;
    hold_tap(&f.host, &tap, &enquiry_record, now + 3_600, now).await;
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

    let certificate: signing::StoredCertificate =
        get_row(&f.host, signing::CERTIFICATES, signing::CERTIFICATE_ID)
            .await
            .expect("read")
            .expect("certificate");
    delete_row(&f.host, signing::CERTIFICATES, signing::CERTIFICATE_ID)
        .await
        .expect("remove certificate");
    let first =
        auto_accept(&f.host, &enquiry_record, &quote_record, now).await.expect("auto accept");
    assert_eq!(first, AutoAccept::Waiting);
    let row = held_tap(&f.host, &enquiry_record).await;
    assert_eq!(row.state, AsListedState::Waiting);
    assert_eq!(row.reason.as_deref(), Some("signing-not-ready"));

    put_row(&f.host, signing::CERTIFICATES, signing::CERTIFICATE_ID, &certificate)
        .await
        .expect("restore certificate");
    let mut warnings = Vec::new();
    accept_waiting(&f.host, now, &mut warnings).await;
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(held_tap(&f.host, &enquiry_record).await.state, AsListedState::Accepted);
    let agreement: AgreementRow =
        get_row(&f.host, AGREEMENTS, &quote_record).await.expect("read").expect("agreement");
    assert!(agreement.counterparty.is_some(), "the retry signs the acceptance half");
}

#[tokio::test]
async fn one_tap_accepts_at_most_one_quote() {
    let f = fixture();
    let now = f.host.now();
    let owner = Identity::generate().expect("owner");
    let peer = Identity::generate().expect("peer");
    let tap = tap(&owner, now);
    let enquiry_record = hold_enquiry(&f.host, &peer, &tap, now + 3_600, now, &f.master_did).await;
    hold_tap(&f.host, &tap, &enquiry_record, now + 3_600, now).await;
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

    put_row(
        &f.host,
        LEDGER,
        &auto_accept_id(&enquiry_record),
        &AutoAcceptRow {
            kind: crate::app::ledger::LedgerKind::AutoAccept,
            enquiry_record_id: enquiry_record.clone(),
            quote_record_id: "rec_other_quote".to_string(),
            created_at_secs: now,
        },
    )
    .await
    .expect("fence");

    let outcome =
        auto_accept(&f.host, &enquiry_record, &quote_record, now).await.expect("auto accept");
    assert_eq!(outcome, AutoAccept::Shown("already-accepted".to_string()));
}

#[tokio::test]
async fn the_import_checks_autoaccept_rows() {
    let f = fixture();
    let now = f.host.now();
    let owner = Identity::generate().expect("owner");
    let peer = Identity::generate().expect("peer");
    let tap = tap(&owner, now);
    let enquiry_record = hold_enquiry(&f.host, &peer, &tap, now + 3_600, now, &f.master_did).await;
    hold_tap(&f.host, &tap, &enquiry_record, now + 3_600, now).await;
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
    auto_accept(&f.host, &enquiry_record, &quote_record, now).await.expect("accept");

    let bundle = backup::export(&f.host, NoParams {}).await.expect("export");
    let mut sections = bundle.sections.clone();
    let rows = sections.get_mut(SECTION_LEDGER).expect("ledger");
    let row = rows
        .iter_mut()
        .find(|row| row["id"].as_str().is_some_and(|id| id.starts_with("autoaccept:")))
        .expect("autoaccept row");
    row["payload"]["quote_record_id"] = json!("rec_unknown");
    let mut tampered =
        Bundle::new(f.master_did.clone(), crate::app::SCHEMA_VERSION, sections).expect("bundle");
    signing::sign_bundle(&f.host, &mut tampered, now).await.expect("sign");

    let err = backup::import(&f.host, ImportInput { bundle: tampered }).await.expect_err("refused");
    let message = err.error.expect("error").message;
    assert!(message.contains("autoaccept:"), "{message}");
    assert!(message.contains("unheld quote"), "{message}");
}

/// A held decline and a withdrawal are the same answer: the quote is shown,
/// never signed with no person.
#[tokio::test]
async fn a_declined_or_withdrawn_enquiry_is_never_accepted_with_no_person() {
    // Case one: the enquiry pointer records the withdrawal.
    let f = fixture();
    let now = f.host.now();
    let owner = Identity::generate().expect("owner");
    let peer = Identity::generate().expect("peer");
    let offering = tap(&owner, now);
    let enquiry_record =
        hold_enquiry(&f.host, &peer, &offering, now + 3_600, now, &f.master_did).await;
    hold_tap(&f.host, &offering, &enquiry_record, now + 3_600, now).await;
    let quote_record = store_quote(
        &f.host,
        &f.master_did,
        &owner,
        &enquiry_record,
        offering.terms.clone(),
        now + 3_600,
        now,
    )
    .await;
    let peer_did = substrate::derive_did_key(&peer.public_key());
    let enquiry_id =
        transaction::derive_enquiry_id(CONVERSATION, &peer_did, 1).expect("enquiry id");
    let mut ptr: RecordPointerRow =
        get_row(&f.host, ENQUIRIES, &enquiry_id).await.expect("read").expect("enquiry");
    ptr.declined_at_secs = Some(now);
    put_row(&f.host, ENQUIRIES, &enquiry_id, &ptr).await.expect("store withdrawal");
    let outcome =
        auto_accept(&f.host, &enquiry_record, &quote_record, now).await.expect("auto accept");
    assert_eq!(outcome, AutoAccept::Shown("withdrawn".to_string()));
    let agreement: Option<AgreementRow> =
        get_row(&f.host, AGREEMENTS, &quote_record).await.expect("read");
    assert!(agreement.is_none(), "a withdrawn enquiry signs nothing");

    // Case two: the same decline arrives as a ledger row.
    let f2 = fixture();
    let owner2 = Identity::generate().expect("owner");
    let peer2 = Identity::generate().expect("peer");
    let offering2 = tap(&owner2, now);
    let enquiry2 =
        hold_enquiry(&f2.host, &peer2, &offering2, now + 3_600, now, &f2.master_did).await;
    hold_tap(&f2.host, &offering2, &enquiry2, now + 3_600, now).await;
    let quote2 = store_quote(
        &f2.host,
        &f2.master_did,
        &owner2,
        &enquiry2,
        offering2.terms.clone(),
        now + 3_600,
        now,
    )
    .await;
    let peer2_did = substrate::derive_did_key(&peer2.public_key());
    let enquiry2_id =
        transaction::derive_enquiry_id(CONVERSATION, &peer2_did, 1).expect("enquiry id");
    put_row(
        &f2.host,
        LEDGER,
        &decline_ops::decline_id(&enquiry2_id),
        &decline_ops::DeclineRow {
            kind: "decline".to_string(),
            deal: enquiry2_id.clone(),
            declines: enquiry2.clone(),
            record_id: "rec_decline".to_string(),
            envelope: "{}".to_string(),
            created_at_secs: now,
            message_id: None,
        },
    )
    .await
    .expect("store decline row");
    let outcome2 = auto_accept(&f2.host, &enquiry2, &quote2, now).await.expect("auto accept");
    assert_eq!(outcome2, AutoAccept::Shown("withdrawn".to_string()));
    let agreement2: Option<AgreementRow> =
        get_row(&f2.host, AGREEMENTS, &quote2).await.expect("read");
    assert!(agreement2.is_none(), "a declined enquiry signs nothing");
}

/// A restored node can hold a decline but lose the enquiry envelope. Its own
/// id cannot be read, and no decline store is keyed by the record id, so the
/// quote is shown, never signed.
#[tokio::test]
async fn a_tap_with_no_enquiry_envelope_is_shown() {
    let f = fixture();
    let now = f.host.now();
    let owner = Identity::generate().expect("owner");
    let peer = Identity::generate().expect("peer");
    let offering = tap(&owner, now);
    let enquiry = hold_enquiry(&f.host, &peer, &offering, now + 3_600, now, &f.master_did).await;
    hold_tap(&f.host, &offering, &enquiry, now + 3_600, now).await;
    let quote = store_quote(
        &f.host,
        &f.master_did,
        &owner,
        &enquiry,
        offering.terms.clone(),
        now + 3_600,
        now,
    )
    .await;
    let peer_did = substrate::derive_did_key(&peer.public_key());
    let enquiry_id =
        transaction::derive_enquiry_id(CONVERSATION, &peer_did, 1).expect("enquiry id");
    put_row(
        &f.host,
        LEDGER,
        &decline_ops::decline_id(&enquiry_id),
        &decline_ops::DeclineRow {
            kind: "decline".to_string(),
            deal: enquiry_id.clone(),
            declines: enquiry.clone(),
            record_id: "rec_decline".to_string(),
            envelope: "{}".to_string(),
            created_at_secs: now,
            message_id: None,
        },
    )
    .await
    .expect("store decline row");
    delete_row(&f.host, ENQUIRY_HISTORY, &enquiry).await.expect("drop the enquiry envelope");
    let outcome = auto_accept(&f.host, &enquiry, &quote, now).await.expect("auto accept");
    assert_eq!(outcome, AutoAccept::Shown("not-complete".to_string()));
    let agreement: Option<AgreementRow> = get_row(&f.host, AGREEMENTS, &quote).await.expect("read");
    assert!(agreement.is_none(), "a tap with no held envelope signs nothing");
}

/// A quote whose card leaves out one disclosure cannot be checked as listed,
/// so it is shown as a normal quote.
#[tokio::test]
async fn a_quote_with_a_missing_disclosure_is_shown() {
    let f = fixture();
    let now = f.host.now();
    let owner = Identity::generate().expect("owner");
    let peer = Identity::generate().expect("peer");
    let offering = tap(&owner, now);
    let enquiry_record =
        hold_enquiry(&f.host, &peer, &offering, now + 3_600, now, &f.master_did).await;
    hold_tap(&f.host, &offering, &enquiry_record, now + 3_600, now).await;
    let quote_record = store_quote(
        &f.host,
        &f.master_did,
        &owner,
        &enquiry_record,
        offering.terms.clone(),
        now + 3_600,
        now,
    )
    .await;

    let mut row: DisclosureRow =
        get_row(&f.host, DISCLOSURES, &quote_record).await.expect("read").expect("disclosures");
    assert!(row.disclosures.len() > 1, "the quote has several hidden fields");
    row.disclosures.pop();
    put_row(&f.host, DISCLOSURES, &quote_record, &row).await.expect("drop one disclosure");

    let outcome =
        auto_accept(&f.host, &enquiry_record, &quote_record, now).await.expect("auto accept");
    assert_eq!(outcome, AutoAccept::Shown("not-disclosed".to_string()));
    let row = held_tap(&f.host, &enquiry_record).await;
    assert_eq!(row.state, AsListedState::Shown);
    assert_eq!(row.reason.as_deref(), Some("not-disclosed"));
    let agreement: Option<AgreementRow> =
        get_row(&f.host, AGREEMENTS, &quote_record).await.expect("read");
    assert!(agreement.is_none(), "nobody signed with no person at the screen");
}
