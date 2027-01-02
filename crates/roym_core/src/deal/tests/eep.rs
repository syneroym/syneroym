//! The `eep` commitment field and its validator rules.

use serde_json::{Map, Value, json};

use crate::{
    deal::{
        Commitment, CommitmentKind, DealError, DealRole, DealTerms, ExtensionRef, LocalText,
        ResourceKind, sd::SignedCommitment,
    },
    eep::{MAX_EEP_LIFE_SECS, MIN_EEP_LIFE_SECS},
    lang::LangTag,
    presentation::validate,
    transaction::TimeWindow,
};

fn lang() -> LangTag {
    LangTag::parse("en").expect("a valid tag")
}

fn commitment(kind: CommitmentKind, resource_kind: ResourceKind, eep: Value) -> Commitment {
    Commitment {
        commitment_id: "c1".to_string(),
        giver: DealRole::QuoteAuthor,
        resource_kind,
        kind,
        extension: None,
        after: Vec::new(),
        description: LocalText::plain(lang(), "Lesson"),
        declared_value_minor: 20_000,
        details: None,
        window: None,
        location: None,
        payee: None,
        payment_methods: None,
        tax_minor: None,
        fees_minor: None,
        eep: Some(eep),
    }
}

fn terms(c: Commitment) -> DealTerms {
    DealTerms {
        currency: "INR".to_string(),
        quote_expires_at_secs: 5_000,
        home_exchange: None,
        category: None,
        commitments: vec![c],
        intent_id: None,
        scope: LocalText::plain(lang(), "Scope"),
        cancellation_terms: LocalText::plain(lang(), "Cancel"),
        refund_terms: LocalText::plain(lang(), "Refund"),
        dispute_path: LocalText::plain(lang(), "Dispute"),
    }
}

fn issue_terms(value: Value) -> Commitment {
    commitment(CommitmentKind::EepIssue, ResourceKind::Eep, value)
}

fn good_issue() -> Value {
    json!({
        "face_value_minor": 20_000,
        "expires_in_secs": 365 * 24 * 60 * 60,
        "transferable": true,
    })
}

fn code_of(err: DealError) -> &'static str {
    err.code()
}

#[test]
fn an_eep_issue_commitment_with_its_terms_is_valid() {
    terms(issue_terms(good_issue())).validate().expect("a valid eep-issue commitment");
}

#[test]
fn the_face_value_must_equal_the_declared_value() {
    let mut value = good_issue();
    value["face_value_minor"] = json!(19_999);
    assert_eq!(code_of(terms(issue_terms(value)).validate().unwrap_err()), "eep-field");
}

#[test]
fn the_face_value_is_one_to_ten_to_the_fifteen() {
    // A value outside the declared-value range is refused before the EEP
    // terms are read; zero is inside that range and the EEP rule refuses it.
    for bad in [-1_i64, 1_000_000_000_000_001] {
        let mut c = issue_terms(good_issue());
        c.declared_value_minor = bad;
        c.eep.as_mut().expect("terms")["face_value_minor"] = json!(bad);
        assert!(terms(c).validate().is_err(), "{bad}");
    }
    let mut zero = issue_terms(good_issue());
    zero.declared_value_minor = 0;
    zero.eep.as_mut().expect("terms")["face_value_minor"] = json!(0);
    assert_eq!(code_of(terms(zero).validate().unwrap_err()), "eep-field");
}

#[test]
fn the_life_is_seven_days_to_five_years() {
    for bad in [MIN_EEP_LIFE_SECS - 1, MAX_EEP_LIFE_SECS + 1] {
        let mut value = good_issue();
        value["expires_in_secs"] = json!(bad);
        assert_eq!(code_of(terms(issue_terms(value)).validate().unwrap_err()), "eep-field");
    }
    for good in [MIN_EEP_LIFE_SECS, MAX_EEP_LIFE_SECS] {
        let mut value = good_issue();
        value["expires_in_secs"] = json!(good);
        terms(issue_terms(value)).validate().expect("a life inside the window");
    }
}

#[test]
fn every_other_resource_field_stays_null() {
    let mut base = terms(issue_terms(good_issue()));
    base.commitments[0].window = Some(TimeWindow { earliest_secs: 1_000, latest_secs: 2_000 });
    assert_eq!(code_of(base.validate().unwrap_err()), "eep-field");

    let mut base = terms(issue_terms(good_issue()));
    base.commitments[0].payee = Some("did:key:zPayee".to_string());
    assert!(base.validate().is_err());

    let mut base = terms(issue_terms(good_issue()));
    base.commitments[0].tax_minor = Some(1);
    assert!(base.validate().is_err());

    let mut base = terms(issue_terms(good_issue()));
    base.commitments[0].extension = Some(ExtensionRef { id: "scheduling".to_string(), version: 1 });
    assert!(terms_match_eep_field(&base));
}

/// An extension without `details` is already refused by the extension shape
/// check, and with `details` it is refused by the EEP rule. Either way the
/// commitment never validates.
fn terms_match_eep_field(terms: &DealTerms) -> bool {
    matches!(terms.validate(), Err(DealError::DetailsMismatch | DealError::EepField))
}

#[test]
fn an_eep_issue_needs_its_terms() {
    let mut c = issue_terms(good_issue());
    c.eep = None;
    assert_eq!(code_of(terms(c).validate().unwrap_err()), "eep-field");
}

#[test]
fn an_eep_issue_refuses_an_unknown_term_field() {
    let mut value = good_issue();
    value["note"] = json!("free text");
    assert_eq!(code_of(terms(issue_terms(value)).validate().unwrap_err()), "eep-field");
}

#[test]
fn an_old_kind_still_needs_a_null_eep_field() {
    let mut c = commitment(CommitmentKind::Fulfilment, ResourceKind::GoodsOrService, Value::Null);
    c.eep = Some(json!({ "anything": true }));
    assert_eq!(code_of(terms(c).validate().unwrap_err()), "eep-field");
}

fn return_terms() -> Value {
    json!({
        "eep_id": "eep_1",
        "version": 1,
        "eep_record": "rec_1",
        "face_value_minor": 20_000,
    })
}

fn transfer_terms() -> Value {
    json!({
        "eep_id": "eep_1",
        "version": 1,
        "eep_record": "rec_1",
        "issuer_did": "did:key:zIssuer",
        "face_value_minor": 20_000,
        "version_envelope": "{}",
        "refusals": [],
    })
}

#[test]
fn an_eep_return_and_an_eep_transfer_pass_validation() {
    let c = commitment(CommitmentKind::EepReturn, ResourceKind::Eep, return_terms());
    terms(c).validate().expect("a valid eep-return commitment");

    let mut bad_value = return_terms();
    bad_value["face_value_minor"] = json!(19_999);
    let c_bad = commitment(CommitmentKind::EepReturn, ResourceKind::Eep, bad_value);
    assert_eq!(code_of(terms(c_bad).validate().unwrap_err()), "eep-field");

    let c = commitment(CommitmentKind::EepTransfer, ResourceKind::Eep, transfer_terms());
    let terms_ok = terms(c);
    terms_ok.validate().expect("a valid eep-transfer commitment");
    terms_ok.check_parties("did:key:zAlice", "did:key:zBob").expect("neither party is the issuer");
    assert_eq!(
        code_of(terms_ok.check_parties("did:key:zIssuer", "did:key:zBob").unwrap_err()),
        "eep-transfer-party"
    );

    let mut bad = transfer_terms();
    bad["face_value_minor"] = json!(19_999);
    let c_bad = commitment(CommitmentKind::EepTransfer, ResourceKind::Eep, bad);
    assert_eq!(code_of(terms(c_bad).validate().unwrap_err()), "eep-field");
}

#[test]
fn an_eep_issue_or_return_may_not_name_a_transfer_in_after() {
    let mut c = commitment(CommitmentKind::EepIssue, ResourceKind::Eep, good_issue());
    c.after = vec!["c2".to_string()];
    let transfer = commitment(CommitmentKind::EepTransfer, ResourceKind::Eep, transfer_terms());
    let mut list = terms(c);
    let mut transfer = transfer;
    transfer.commitment_id = "c2".to_string();
    list.commitments.push(transfer);
    assert_eq!(code_of(list.validate().unwrap_err()), "after-not-supported");
}

#[test]
fn the_wrong_resource_kind_for_an_eep_commitment_is_refused() {
    let c = commitment(CommitmentKind::EepIssue, ResourceKind::GoodsOrService, good_issue());
    assert_eq!(code_of(terms(c).validate().unwrap_err()), "kind-mismatch");
}

fn signed(kind: CommitmentKind) -> SignedCommitment {
    SignedCommitment {
        commitment_id: "c1".to_string(),
        giver: DealRole::QuoteAuthor,
        resource_kind: ResourceKind::Eep,
        kind,
        extension: None,
        after: Vec::new(),
        sd: Vec::new(),
    }
}

fn shown(eep: Value, declared: Option<i64>) -> Map<String, Value> {
    let mut map = Map::new();
    map.insert("eep".to_string(), eep);
    if let Some(value) = declared {
        map.insert("declared_value_minor".to_string(), json!(value));
    }
    map
}

#[test]
fn a_presentation_checks_the_shown_eep_terms() {
    let c = signed(CommitmentKind::EepIssue);
    validate::validate_eep_field_partial(&shown(good_issue(), Some(20_000)), &c)
        .expect("valid terms");
    assert!(
        validate::validate_eep_field_partial(&shown(good_issue(), Some(19_999)), &c).is_err(),
        "a shown declared value must equal the face value"
    );
    assert!(
        validate::validate_eep_field_partial(
            &shown(
                json!({ "face_value_minor": 20_000, "expires_in_secs": 60, "transferable": true }),
                None
            ),
            &c
        )
        .is_err(),
        "the life rule holds with no declared value"
    );
    assert!(
        validate::validate_eep_field_partial(&shown(Value::Null, None), &c).is_err(),
        "an eep commitment needs its terms"
    );
}

#[test]
fn a_presentation_refuses_eep_terms_on_an_old_kind() {
    let mut c = signed(CommitmentKind::Fulfilment);
    c.resource_kind = ResourceKind::GoodsOrService;
    assert!(validate::validate_eep_field_partial(&shown(good_issue(), Some(20_000)), &c).is_err());
    validate::validate_eep_field_partial(&shown(Value::Null, Some(20_000)), &c)
        .expect("a null field is right for an old kind");
}

#[test]
fn either_party_can_give_each_eep_kind() {
    for giver in [DealRole::QuoteAuthor, DealRole::Counterparty] {
        for (kind, payload) in
            [(CommitmentKind::EepIssue, good_issue()), (CommitmentKind::EepReturn, return_terms())]
        {
            let mut c = commitment(kind, ResourceKind::Eep, payload);
            c.giver = giver;
            terms(c).validate().expect("either party can give each eep kind");
        }
    }
}
