use serde_json::{Value, json};
use syneroym_identity::{
    Identity,
    delegation::{DelegationCertificate, SCOPE_RECORD_SIGNING},
    substrate::derive_did_key,
};
use syneroym_signed_record::{Envelope, RecordDraft};

use super::*;
use crate::{
    deal::{CommitmentKind, LocalText},
    intent::{
        AcceptEntry, Acceptance, DEFAULT_INSTANT_CAP, IntentKind, IntentPayload, IntentStatus,
        PaymentModel, Price, Variant,
    },
    lang::LangTag,
    record::{
        self, RECORD_EEP_DECLINE, RECORD_EEP_DEMAND, RECORD_EEP_HOLDINGS_REQUEST,
        RECORD_EEP_SPLIT_REQUEST, VerifiedRecord, VerifyOptions,
    },
};

struct Signer {
    service: Identity,
    master_did: String,
    cert_json: String,
    cert_issued_at: u64,
}

fn signer() -> Signer {
    let master = Identity::generate().unwrap();
    let service = Identity::generate().unwrap();
    let cert = DelegationCertificate::issue(
        &master,
        service.public_key(),
        86_400 * 30,
        SCOPE_RECORD_SIGNING.to_string(),
    )
    .unwrap();
    Signer {
        service,
        master_did: derive_did_key(&master.public_key()),
        cert_json: cert.to_json().unwrap(),
        cert_issued_at: cert.issued_at_secs,
    }
}

impl Signer {
    fn sign_record(
        &self,
        record_type: &str,
        version: u32,
        subject: &str,
        payload: Value,
        issued_at: u64,
        expires_at: Option<u64>,
    ) -> VerifiedRecord {
        let draft = RecordDraft {
            version,
            record_type: record_type.to_string(),
            subject: subject.to_string(),
            payload,
            expires_at_secs: expires_at,
            supersedes: None,
        };
        let (mut env, bytes) = Envelope::unsigned(
            draft,
            self.master_did.clone(),
            Some(self.cert_json.clone()),
            issued_at,
        )
        .unwrap();
        let sig = z32::encode(&self.service.sign(&bytes).to_bytes());
        env.attach_signature(sig).unwrap();
        let json_str = env.to_json().unwrap();
        record::verify_json(&json_str, &VerifyOptions::new(issued_at).allowing_expired()).unwrap()
    }
}

fn en() -> LangTag {
    LangTag::parse("en").unwrap()
}

fn valid_intent_id(issuer: &str) -> String {
    intent::derive_intent_id(issuer, IntentKind::Offer, "lesson").unwrap()
}

fn valid_demand(issuer: &str, issued_at: u64) -> EepDemandPayload {
    EepDemandPayload {
        eep_id: "eep_abc".to_string(),
        version: 1,
        eep_record: "rec_eep_1".to_string(),
        issuer_did: issuer.to_string(),
        intent_id: valid_intent_id(issuer),
        intent_record: "rec_intent_1".to_string(),
        variant_id: Some("half-day".to_string()),
        note: Some(LocalText::plain(en(), "After Monday")),
        conversation_address: "did:key:zHolderConv".to_string(),
        reply_to: "did:key:zHolderObl".to_string(),
        answer_by_secs: issued_at + REDEMPTION_NOTICE_SECS,
    }
}

#[test]
fn check_demand_valid_and_each_rule_broken_once() {
    let holder = signer();
    let issuer = signer();
    let issued_at = holder.cert_issued_at + 10;
    let base = valid_demand(&issuer.master_did, issued_at);
    let env = holder.sign_record(
        RECORD_EEP_DEMAND,
        EEP_DEMAND_VERSION,
        &base.eep_id,
        json!(base),
        issued_at,
        Some(base.answer_by_secs),
    );
    assert_eq!(check_demand(&base, &env), Ok(()));

    // Unknown field is refused at deserialization.
    let mut extra = json!(base);
    extra["extra"] = json!(1);
    assert!(serde_json::from_value::<EepDemandPayload>(extra).is_err());

    // Wrong record type / envelope version.
    let bad_type = holder.sign_record(
        RECORD_EEP_DECLINE,
        EEP_DEMAND_VERSION,
        &base.eep_id,
        json!(base),
        issued_at,
        Some(base.answer_by_secs),
    );
    assert!(matches!(check_demand(&base, &bad_type), Err(EepError::DemandShape(_))));

    // answer_by_secs off by one.
    let mut p = base.clone();
    p.answer_by_secs += 1;
    let env_off = holder.sign_record(
        RECORD_EEP_DEMAND,
        EEP_DEMAND_VERSION,
        &p.eep_id,
        json!(p),
        issued_at,
        Some(p.answer_by_secs),
    );
    assert!(matches!(check_demand(&p, &env_off), Err(EepError::DemandShape(_))));

    // Envelope expiry differs from answer_by_secs.
    let env_exp = holder.sign_record(
        RECORD_EEP_DEMAND,
        EEP_DEMAND_VERSION,
        &base.eep_id,
        json!(base),
        issued_at,
        Some(base.answer_by_secs + 1),
    );
    assert!(matches!(check_demand(&base, &env_exp), Err(EepError::DemandShape(_))));

    // Note of 513 bytes.
    let mut p = base.clone();
    p.note = Some(LocalText::plain(en(), "a".repeat(MAX_NOTE_BYTES + 1)));
    assert!(matches!(check_demand(&p, &env), Err(EepError::DemandShape(_))));

    // Version 0, empty eep_id, missing rec_, self-issuer, bad intent_id, bad
    // intent_record, bad variant, empty addresses.
    for mut bad in [
        {
            let mut x = base.clone();
            x.version = 0;
            x
        },
        {
            let mut x = base.clone();
            x.eep_id = String::new();
            x
        },
        {
            let mut x = base.clone();
            x.eep_record = "bad_1".to_string();
            x
        },
        {
            let mut x = base.clone();
            x.issuer_did = holder.master_did.clone();
            x
        },
        {
            let mut x = base.clone();
            x.intent_id = "rec_not_intent".to_string();
            x
        },
        {
            let mut x = base.clone();
            x.intent_record = "int_not_rec".to_string();
            x
        },
        {
            let mut x = base.clone();
            x.variant_id = Some("BAD_VARIANT".to_string());
            x
        },
        {
            let mut x = base.clone();
            x.conversation_address = "   ".to_string();
            x
        },
        {
            let mut x = base.clone();
            x.reply_to = String::new();
            x
        },
    ] {
        let _ = &mut bad;
        assert!(matches!(check_demand(&bad, &env), Err(EepError::DemandShape(_))));
    }
}

#[test]
fn check_decline_validator() {
    let issuer = signer();
    let holder = signer();
    let issued_at = issuer.cert_issued_at + 10;

    // Person decline: absent `code`, optional `reason`.
    let person_decl = EepDeclinePayload {
        answers: "rec_demand_1".to_string(),
        eep_id: "eep_1".to_string(),
        version: 1,
        holder_did: holder.master_did.clone(),
        code: None,
        reason: Some(LocalText::plain(en(), "Out of stock")),
    };
    let decl_json = serde_json::to_value(&person_decl).unwrap();
    assert!(decl_json.get("code").is_none());
    let decl_env = issuer.sign_record(
        RECORD_EEP_DECLINE,
        EEP_DECLINE_VERSION,
        "eep_1",
        decl_json,
        issued_at,
        None,
    );
    assert_eq!(check_decline(&person_decl, &decl_env), Ok(()));

    // Unknown field rejected.
    let mut extra_decl = json!(person_decl);
    extra_decl["extra"] = json!(true);
    assert!(serde_json::from_value::<EepDeclinePayload>(extra_decl).is_err());

    // Coded decline with reason refused; reason over 512 refused; envelope expiry
    // refused; bad answers refused.
    let coded_with_reason =
        EepDeclinePayload { code: Some(DeclineCode::EepExpired), ..person_decl.clone() };
    assert!(matches!(check_decline(&coded_with_reason, &decl_env), Err(EepError::DeclineShape(_))));

    let long_reason = EepDeclinePayload {
        reason: Some(LocalText::plain(en(), "x".repeat(MAX_REASON_BYTES + 1))),
        ..person_decl.clone()
    };
    assert!(matches!(check_decline(&long_reason, &decl_env), Err(EepError::DeclineShape(_))));

    let bad_answers = EepDeclinePayload { answers: "bad_1".to_string(), ..person_decl.clone() };
    assert!(matches!(check_decline(&bad_answers, &decl_env), Err(EepError::DeclineShape(_))));

    let exp_decl_env = issuer.sign_record(
        RECORD_EEP_DECLINE,
        EEP_DECLINE_VERSION,
        "eep_1",
        json!(person_decl),
        issued_at,
        Some(issued_at + 100),
    );
    assert!(matches!(check_decline(&person_decl, &exp_decl_env), Err(EepError::DeclineShape(_))));
}

#[test]
fn check_split_and_holdings_validators() {
    let issuer = signer();
    let holder = signer();
    let issued_at = issuer.cert_issued_at + 10;

    // Split request.
    let split = EepSplitRequestPayload {
        eep_id: "eep_1".to_string(),
        version: 1,
        eep_record: "rec_eep_1".to_string(),
        issuer_did: issuer.master_did.clone(),
        parts: vec![
            SplitPartRequest { face_value_minor: 100, holder_did: None },
            SplitPartRequest { face_value_minor: 200, holder_did: None },
        ],
        endorsement: None,
        reply_to: "did:key:zHolderObl".to_string(),
    };
    let split_env = holder.sign_record(
        RECORD_EEP_SPLIT_REQUEST,
        EEP_SPLIT_REQUEST_VERSION,
        "eep_1",
        json!(split),
        issued_at,
        None,
    );
    assert_eq!(check_split_request(&split, &split_env), Ok(()));

    let too_few = EepSplitRequestPayload {
        parts: vec![SplitPartRequest { face_value_minor: 300, holder_did: None }],
        ..split.clone()
    };
    assert!(matches!(check_split_request(&too_few, &split_env), Err(EepError::SplitShape(_))));

    let too_many = EepSplitRequestPayload {
        parts: vec![SplitPartRequest { face_value_minor: 10, holder_did: None }; 17],
        ..split.clone()
    };
    assert!(matches!(check_split_request(&too_many, &split_env), Err(EepError::SplitShape(_))));

    let part_holder = EepSplitRequestPayload {
        parts: vec![
            SplitPartRequest { face_value_minor: 100, holder_did: Some("did:key:zOther".into()) },
            SplitPartRequest { face_value_minor: 200, holder_did: None },
        ],
        ..split.clone()
    };
    assert!(matches!(check_split_request(&part_holder, &split_env), Err(EepError::SplitShape(_))));

    let with_endorsement = EepSplitRequestPayload { endorsement: Some(json!({})), ..split.clone() };
    assert!(matches!(
        check_split_request(&with_endorsement, &split_env),
        Err(EepError::SplitShape(_))
    ));

    // Holdings request.
    let holdings = EepHoldingsRequestPayload {
        issuer_did: issuer.master_did.clone(),
        reply_to: "did:key:zHolderObl".to_string(),
    };
    let holdings_env = holder.sign_record(
        RECORD_EEP_HOLDINGS_REQUEST,
        EEP_HOLDINGS_REQUEST_VERSION,
        &issuer.master_did,
        json!(holdings),
        issued_at,
        None,
    );
    assert_eq!(check_holdings_request(&holdings, &holdings_env), Ok(()));

    let self_holdings =
        EepHoldingsRequestPayload { issuer_did: holder.master_did.clone(), ..holdings.clone() };
    assert!(matches!(
        check_holdings_request(&self_holdings, &holdings_env),
        Err(EepError::HoldingsShape(_))
    ));
    let empty_reply = EepHoldingsRequestPayload { reply_to: String::new(), ..holdings };
    assert!(matches!(
        check_holdings_request(&empty_reply, &holdings_env),
        Err(EepError::HoldingsShape(_))
    ));
}

fn sample_offering(price: Option<Price>, variants: Vec<Variant>) -> IntentPayload {
    let owner = "did:key:zOwner";
    IntentPayload {
        intent_id: valid_intent_id(owner),
        kind: IntentKind::Offer,
        slug: "lesson".to_string(),
        title: "Lesson".to_string(),
        summary: "One hour lesson".to_string(),
        lang: en(),
        translations: vec![],
        categories: vec!["tutoring".to_string()],
        conversation_address: "did:key:zOwnerConv".to_string(),
        shop_address: Some("did:key:zOwnerShop".to_string()),
        status: IntentStatus::Active,
        extension: None,
        booking: None,
        price,
        accepts: vec![AcceptEntry::Eep],
        product: None,
        service: None,
        location: None,
        relationship: None,
        acceptance: Acceptance::default(),
        not_limited: false,
        instant_cap: DEFAULT_INSTANT_CAP,
        deal_terms: None,
        images: vec![],
        attributes: vec![],
        variants,
        links: vec![],
        service_record: None,
        want: None,
    }
}

#[test]
fn price_check_covers_models_variants_currency_and_commitments() {
    let fixed = Price {
        currency: "INR".to_string(),
        model: PaymentModel::Fixed,
        amount_minor: Some(20_000),
        tax_included: true,
        fees_minor: None,
    };
    let intent = sample_offering(Some(fixed.clone()), vec![]);
    let iid = intent.intent_id.clone();

    let one =
        vec![IssuerGivenLine { kind: CommitmentKind::Fulfilment, declared_value_minor: 20_000 }];
    assert_eq!(price_check(&intent, None, &iid, Some(&iid), "INR", &one), PriceCheck::Within);

    let high =
        vec![IssuerGivenLine { kind: CommitmentKind::Fulfilment, declared_value_minor: 25_000 }];
    assert_eq!(
        price_check(&intent, None, &iid, Some(&iid), "INR", &high),
        PriceCheck::Above { listed_minor: 20_000, declared_minor: 25_000 }
    );

    // Partial redemption: change EEP beside one fulfilment still checks.
    let partial = vec![
        IssuerGivenLine { kind: CommitmentKind::Fulfilment, declared_value_minor: 25_000 },
        IssuerGivenLine { kind: CommitmentKind::EepIssue, declared_value_minor: 5_000 },
    ];
    assert_eq!(
        price_check(&intent, None, &iid, Some(&iid), "INR", &partial),
        PriceCheck::Above { listed_minor: 20_000, declared_minor: 25_000 }
    );

    // Two fulfilments -> NotChecked.
    let two_ful = vec![
        IssuerGivenLine { kind: CommitmentKind::Fulfilment, declared_value_minor: 10_000 },
        IssuerGivenLine { kind: CommitmentKind::Fulfilment, declared_value_minor: 10_000 },
    ];
    assert_eq!(
        price_check(&intent, None, &iid, Some(&iid), "INR", &two_ful),
        PriceCheck::NotChecked
    );

    // Another currency or another intent_id -> NotChecked.
    assert_eq!(price_check(&intent, None, &iid, Some(&iid), "USD", &high), PriceCheck::NotChecked);
    assert_eq!(
        price_check(&intent, None, &iid, Some("int_other"), "INR", &high),
        PriceCheck::NotChecked
    );

    // Non-fixed models -> NotChecked.
    for model in [PaymentModel::PerHour, PaymentModel::PerUnit, PaymentModel::QuoteOnly] {
        let m_intent = sample_offering(
            Some(Price {
                currency: "INR".to_string(),
                model,
                amount_minor: (model != PaymentModel::QuoteOnly).then_some(20_000),
                tax_included: true,
                fees_minor: None,
            }),
            vec![],
        );
        assert_eq!(
            price_check(&m_intent, None, &iid, Some(&iid), "INR", &high),
            PriceCheck::NotChecked
        );
    }

    // Variant priced above the "from" price: within its own variant price, above
    // when higher.
    let var_intent = sample_offering(
        Some(fixed),
        vec![
            Variant {
                variant_id: "small".to_string(),
                label: LocalText::plain(en(), "Small"),
                attributes: vec![],
                amount_minor: 20_000,
                sku: None,
            },
            Variant {
                variant_id: "large".to_string(),
                label: LocalText::plain(en(), "Large"),
                attributes: vec![],
                amount_minor: 35_000,
                sku: None,
            },
        ],
    );
    let at_large =
        vec![IssuerGivenLine { kind: CommitmentKind::Fulfilment, declared_value_minor: 35_000 }];
    assert_eq!(
        price_check(&var_intent, Some("large"), &iid, Some(&iid), "INR", &at_large),
        PriceCheck::Within
    );
    let above_large =
        vec![IssuerGivenLine { kind: CommitmentKind::Fulfilment, declared_value_minor: 36_000 }];
    assert_eq!(
        price_check(&var_intent, Some("large"), &iid, Some(&iid), "INR", &above_large),
        PriceCheck::Above { listed_minor: 35_000, declared_minor: 36_000 }
    );
    // No variant on an intent with variants -> NotChecked.
    assert_eq!(
        price_check(&var_intent, None, &iid, Some(&iid), "INR", &at_large),
        PriceCheck::NotChecked
    );
}

#[test]
fn no_answer_level_and_state_tables() {
    // Exhaustive over all 32 boolean combinations of DemandEvidence.
    for bits in 0u8..32 {
        let e = DemandEvidence {
            delivered_receipt: (bits & 1) != 0,
            call_failed: (bits & 2) != 0,
            stored_proof: (bits & 4) != 0,
            direct_delivered: (bits & 8) != 0,
            never_through: (bits & 16) != 0,
        };
        let got = no_answer_level(&e);
        let expected = if e.delivered_receipt {
            NoAnswerLevel::ReceivedNotAnswered
        } else if e.stored_proof && e.call_failed {
            NoAnswerLevel::StoredServiceError
        } else if e.direct_delivered {
            NoAnswerLevel::ReceivedNoProof
        } else if e.stored_proof {
            NoAnswerLevel::StoredNeverCollected
        } else if e.never_through {
            NoAnswerLevel::CouldNotReach
        } else {
            NoAnswerLevel::NoProof
        };
        assert_eq!(got, expected, "mismatch for {e:?}");
    }

    // Stored proof with expired receipt, then direct delivery -> ReceivedNoProof.
    assert_eq!(
        no_answer_level(&DemandEvidence {
            delivered_receipt: false,
            call_failed: false,
            stored_proof: true,
            direct_delivered: true,
            never_through: false,
        }),
        NoAnswerLevel::ReceivedNoProof
    );

    // Derived demand states.
    assert_eq!(holder_demand_state("sent", None, None, 100, 99), "sent");
    assert_eq!(holder_demand_state("deposited", None, None, 100, 100), "unanswered");
    assert_eq!(holder_demand_state("undeliverable", None, None, 100, 150), "undeliverable");
    assert_eq!(holder_demand_state("delivered", Some("quote"), Some(100), 100, 120), "quoted");
    assert_eq!(holder_demand_state("delivered", Some("decline"), Some(90), 100, 120), "declined");
    assert_eq!(
        holder_demand_state("delivered", Some("quote"), Some(101), 100, 120),
        "answered-late"
    );

    assert_eq!(issuer_demand_state("received", None, 100, 99), "received");
    assert_eq!(issuer_demand_state("received", None, 100, 100), "unanswered");
    assert_eq!(issuer_demand_state("quoted", Some(100), 100, 150), "quoted");
    assert_eq!(issuer_demand_state("declined", Some(101), 100, 150), "answered-late");
}
