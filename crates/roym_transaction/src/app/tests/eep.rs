//! Issue inside a deal: the signing refusal, the issue pass and the card.

use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use syneroym_app_host::types::proxy::ProxyError;
use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::{
    card,
    deal::{
        Commitment, CommitmentKind, DealTerms, LocalText, ResourceKind, transition::CommitmentState,
    },
    eep::{self, Cause, EepPayload, EepStatus, Origin},
    lang::LangTag,
    progress::{
        self, AGREEMENT_PROGRESS_VERSION, AgreementState, CommitmentProgress, FormedAs,
        RECORD_AGREEMENT_PROGRESS,
    },
    record::{Envelope, RECORD_EEP, RECORD_QUOTE, RecordDraft},
    testing::TestHost,
    transaction::DealRole,
};

use super::{fixture, refuse::helpers::build_and_sign_enquiry};
use crate::app::{
    AGREEMENT_PROGRESS, AGREEMENTS, AgreementRow, CARDS, CardRow, ENQUIRY_HISTORY, LEDGER,
    decide::{SnapshotRow, snapshot_id},
    eep_issue, ensure_collections, get_row,
    ledger::LedgerRow,
    put_bytes, put_row,
    quote_ops::{self, CommitmentInput, DealTermsInput, QuoteSetInput},
    sync,
};

const AGREEMENT: &str = "rec_agreement_1";
const ADDRESS: &str = "did:key:zObligationAddress1";

#[derive(Default)]
struct ObligationState {
    can_issue_refusal: Option<String>,
    issue_calls: u32,
    issue_fails: bool,
    receive_calls: u32,
    receive_refused: bool,
    receive_fault: bool,
    issued: Option<String>,
    found_card: Option<String>,
}

#[derive(Clone, Default)]
struct FakeObligation {
    state: Arc<Mutex<ObligationState>>,
    now: u64,
}

fn refusal_result(code: &str) -> Result<String, ProxyError> {
    Ok(json!({ "error": { "code": -32602, "message": code, "data": { "code": code } } })
        .to_string())
}

impl FakeObligation {
    fn install(host: &TestHost, issuer: Arc<Identity>, issuer_did: String, now: u64) -> Self {
        let fake = Self { now, ..Self::default() };
        let can = fake.clone();
        host.on_call("obligation", "obligation.can-issue", move |_params| {
            let state = can.state.lock().unwrap();
            match &state.can_issue_refusal {
                Some(code) => refusal_result(code),
                None => Ok(json!({ "ok": true }).to_string()),
            }
        });
        let issue = fake.clone();
        host.on_call("obligation", "obligation.issue", move |params| {
            Ok(issue.on_issue(&issuer, &issuer_did, &params))
        });
        let receive = fake.clone();
        host.on_call("obligation", "obligation.receive", move |_params| {
            let mut state = receive.state.lock().unwrap();
            state.receive_calls += 1;
            if state.receive_fault {
                return Err(ProxyError::Transport("injected receive fault".to_string()));
            }
            if state.receive_refused {
                return refusal_result("eep-invalid");
            }
            Ok(json!({ "verified": true, "revocation": "good" }).to_string())
        });
        fake
    }

    fn on_issue(&self, issuer: &Identity, issuer_did: &str, params: &str) -> String {
        let mut state = self.state.lock().unwrap();
        state.issue_calls += 1;
        if state.issue_fails {
            return json!({ "error": { "code": -32602, "message": "issue-clock-gap" } })
                .to_string();
        }
        let input: Value = serde_json::from_str(params).unwrap_or(Value::Null);
        if let Some(card) = input.get("found_card").and_then(Value::as_str) {
            // After a restore, the stored card is the version; nothing is
            // signed again.
            state.found_card = Some(card.to_string());
            return json!({ "envelope": card }).to_string();
        }
        let text =
            |key: &str| input.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
        let agreement = text("agreement");
        let commitment_id = text("commitment_id");
        let holder = text("holder_did");
        let currency = text("currency");
        let face = input.get("face_value_minor").and_then(Value::as_i64).unwrap_or(0);
        let life = input.get("expires_in_secs").and_then(Value::as_u64).unwrap_or(0);
        let transferable = input.get("transferable").and_then(Value::as_bool).unwrap_or(true);
        let now = self.now;
        let eep_id = eep::eep_id(
            issuer_did,
            &Origin::Issued { agreement: &agreement, commitment_id: &commitment_id },
        )
        .expect("derive eep id");
        let payload = EepPayload {
            eep_id: eep_id.clone(),
            version: 1,
            prior: None,
            status: EepStatus::Live,
            issuer_did: issuer_did.to_string(),
            holder_did: holder,
            issuer_address: ADDRESS.to_string(),
            currency,
            face_value_minor: face,
            expires_at_secs: now + life,
            transferable,
            cause: Cause::Issued { agreement, commitment_id },
        };
        let draft = RecordDraft {
            version: 1,
            record_type: RECORD_EEP.to_string(),
            subject: eep_id,
            payload: serde_json::to_value(&payload).expect("payload json"),
            expires_at_secs: Some(payload.expires_at_secs),
            supersedes: None,
        };
        let (mut env, bytes) =
            Envelope::unsigned(draft, issuer_did.to_string(), None, now).expect("draft");
        let sig = issuer.sign(&bytes).to_bytes();
        env.attach_signature(z32::encode(&sig)).expect("sign");
        let envelope = env.to_json().expect("envelope json");
        state.issued = Some(envelope.clone());
        json!({ "envelope": envelope }).to_string()
    }

    fn issue_calls(&self) -> u32 {
        self.state.lock().unwrap().issue_calls
    }

    fn receive_calls(&self) -> u32 {
        self.state.lock().unwrap().receive_calls
    }

    fn refuse_issue(&self) {
        self.state.lock().unwrap().issue_fails = true;
    }

    fn refuse_receive(&self) {
        self.state.lock().unwrap().receive_refused = true;
    }

    fn fault_receive(&self) {
        self.state.lock().unwrap().receive_fault = true;
    }

    fn allow_receive(&self) {
        self.state.lock().unwrap().receive_fault = false;
    }

    fn found_card(&self) -> Option<String> {
        self.state.lock().unwrap().found_card.clone()
    }
}

fn lang() -> LangTag {
    LangTag::parse_canonical("en").expect("parse lang")
}

fn eep_commitment(giver: DealRole, face: i64) -> Commitment {
    Commitment {
        commitment_id: "c1".to_string(),
        giver,
        resource_kind: ResourceKind::Eep,
        kind: CommitmentKind::EepIssue,
        extension: None,
        after: Vec::new(),
        description: LocalText::plain(lang(), "EEP"),
        declared_value_minor: face,
        details: None,
        window: None,
        location: None,
        payee: None,
        payment_methods: None,
        tax_minor: None,
        fees_minor: None,
        eep: Some(json!({
            "face_value_minor": face,
            "expires_in_secs": 7 * 24 * 60 * 60,
            "transferable": true,
        })),
    }
}

fn terms(giver: DealRole) -> DealTerms {
    DealTerms {
        currency: "EUR".to_string(),
        quote_expires_at_secs: 5_000,
        home_exchange: None,
        commitments: vec![eep_commitment(giver, 5_000)],
        intent_id: None,
        scope: LocalText::plain(lang(), "Lesson deal"),
        cancellation_terms: LocalText::plain(lang(), "24h notice"),
        refund_terms: LocalText::plain(lang(), "Full refund"),
        dispute_path: LocalText::plain(lang(), "Arbitration"),
    }
}

fn agreed_row(
    author_did: &str,
    counterparty_did: &str,
    giver: DealRole,
    commitment_state: CommitmentState,
) -> AgreementRow {
    AgreementRow {
        quote_record_id: AGREEMENT.to_string(),
        quote_id: "quo_1".to_string(),
        conversation: "conv_1".to_string(),
        counterparty_did: counterparty_did.to_string(),
        quote_author_did: author_did.to_string(),
        terms: terms(giver),
        state: Some(AgreementState::Agreed),
        state_reason: None,
        cancel_reason: None,
        seq: Some(1),
        commitments: vec![CommitmentProgress {
            commitment_id: "c1".to_string(),
            state: commitment_state,
            reason: None,
            claimed: None,
            halves: Vec::new(),
        }],
        agreed_at_secs: Some(1_000),
        counterparty: None,
        quote_author: None,
        formed_as: Some(FormedAs::Quote),
        updated_at_secs: 1_000,
    }
}

async fn store_row(host: &TestHost, row: &AgreementRow, author: &Identity, now: u64) {
    ensure_collections(host).await.expect("collections");
    put_row(host, AGREEMENTS, AGREEMENT, row).await.expect("store agreement");
    let snapshot = progress::open(
        AGREEMENT.to_string(),
        "conv_1".to_string(),
        row.counterparty_did.clone(),
        row.quote_author_did.clone(),
        &row.terms,
        FormedAs::Quote,
        None,
    );
    let draft = RecordDraft {
        version: AGREEMENT_PROGRESS_VERSION,
        record_type: RECORD_AGREEMENT_PROGRESS.to_string(),
        subject: AGREEMENT.to_string(),
        payload: serde_json::to_value(&snapshot).expect("snapshot json"),
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) =
        Envelope::unsigned(draft, row.quote_author_did.clone(), None, now).expect("draft");
    let sig = author.sign(&bytes).to_bytes();
    env.attach_signature(z32::encode(&sig)).expect("sign");
    let envelope = env.to_json().expect("snapshot envelope");
    let record_id = env.record_id().expect("record id");
    let snap = SnapshotRow {
        seq: 1,
        agreement: AGREEMENT.to_string(),
        conversation: "conv_1".to_string(),
        snapshot,
        envelope,
        record_id,
        message_id: None,
        stored_at_secs: now,
    };
    put_row(host, AGREEMENT_PROGRESS, &snapshot_id(AGREEMENT, 1), &snap)
        .await
        .expect("store snapshot");
}

fn eep_cards(host: &TestHost) -> usize {
    host.sent_cards()
        .iter()
        .filter(|body| card::parse_card(body).is_ok_and(|c| c.card_type == RECORD_EEP))
        .count()
}

async fn ledger_state(host: &TestHost) -> Option<String> {
    let row: Option<LedgerRow> =
        get_row(host, LEDGER, &eep_issue::eep_sent_id(AGREEMENT, "c1")).await.expect("ledger read");
    row.and_then(|r| r.state)
}

async fn commitment_state(host: &TestHost) -> CommitmentState {
    let row: AgreementRow = get_row(host, AGREEMENTS, AGREEMENT).await.expect("read").expect("row");
    row.commitments[0].state
}

fn other_did() -> String {
    let other = Identity::generate().expect("generate");
    substrate::derive_did_key(&other.public_key())
}

#[tokio::test]
async fn the_issuer_writer_issues_once_sends_one_card_and_marks_the_commitment() {
    let f = fixture();
    let now = f.host.now();
    let cp = other_did();
    store_row(
        &f.host,
        &agreed_row(&f.master_did, &cp, DealRole::QuoteAuthor, CommitmentState::Promised),
        &f.master,
        now,
    )
    .await;
    let obligation =
        FakeObligation::install(&f.host, Arc::clone(&f.master), f.master_did.clone(), now);

    eep_issue::run(&f.host, "conv_1", &f.master_did, now).await;

    assert_eq!(obligation.issue_calls(), 1);
    assert_eq!(commitment_state(&f.host).await, CommitmentState::Issued);
    assert_eq!(ledger_state(&f.host).await.as_deref(), Some("sent"));
    assert_eq!(eep_cards(&f.host), 1, "one eep card is sent");

    // A second pass sends and signs nothing.
    eep_issue::run(&f.host, "conv_1", &f.master_did, now).await;
    assert_eq!(obligation.issue_calls(), 1);
    assert_eq!(eep_cards(&f.host), 1);
}

#[tokio::test]
async fn a_final_commitment_gets_a_ledger_row_and_no_version() {
    let f = fixture();
    let now = f.host.now();
    let cp = other_did();
    store_row(
        &f.host,
        &agreed_row(&f.master_did, &cp, DealRole::QuoteAuthor, CommitmentState::Cancelled),
        &f.master,
        now,
    )
    .await;
    let obligation =
        FakeObligation::install(&f.host, Arc::clone(&f.master), f.master_did.clone(), now);

    eep_issue::run(&f.host, "conv_1", &f.master_did, now).await;

    assert_eq!(obligation.issue_calls(), 0);
    assert_eq!(ledger_state(&f.host).await.as_deref(), Some("ended"));
    assert_eq!(eep_cards(&f.host), 0);
}

#[tokio::test]
async fn no_version_yet_writes_no_ledger_row_and_tries_again() {
    let f = fixture();
    let now = f.host.now();
    let cp = other_did();
    store_row(
        &f.host,
        &agreed_row(&f.master_did, &cp, DealRole::QuoteAuthor, CommitmentState::Promised),
        &f.master,
        now,
    )
    .await;
    let obligation =
        FakeObligation::install(&f.host, Arc::clone(&f.master), f.master_did.clone(), now);
    obligation.refuse_issue();

    eep_issue::run(&f.host, "conv_1", &f.master_did, now).await;
    assert_eq!(ledger_state(&f.host).await, None);
    assert_eq!(commitment_state(&f.host).await, CommitmentState::Promised);
}

#[tokio::test]
async fn a_version_the_writer_already_holds_writes_sent_and_sends_nothing() {
    let f = fixture();
    let now = f.host.now();
    let cp = other_did();
    store_row(
        &f.host,
        &agreed_row(&f.master_did, &cp, DealRole::QuoteAuthor, CommitmentState::Issued),
        &f.master,
        now,
    )
    .await;
    let obligation =
        FakeObligation::install(&f.host, Arc::clone(&f.master), f.master_did.clone(), now);

    eep_issue::run(&f.host, "conv_1", &f.master_did, now).await;

    assert_eq!(ledger_state(&f.host).await.as_deref(), Some("sent"));
    assert_eq!(obligation.issue_calls(), 0);
    assert_eq!(eep_cards(&f.host), 0);
}

#[tokio::test]
async fn a_holder_writer_receives_the_card_and_moves_the_commitment() {
    let f = fixture();
    let now = f.host.now();
    let issuer = Arc::new(Identity::generate().expect("generate issuer"));
    let issuer_did = substrate::derive_did_key(&issuer.public_key());
    store_row(
        &f.host,
        &agreed_row(&f.master_did, &issuer_did, DealRole::Counterparty, CommitmentState::Promised),
        &f.master,
        now,
    )
    .await;
    let obligation = FakeObligation::install(&f.host, Arc::clone(&issuer), issuer_did.clone(), now);

    // The issuer's card is filed, and its conversation message is readable.
    let envelope = issue_envelope(&issuer, &issuer_did, &obligation, &f.master_did);
    store_card(&f.host, &envelope, now).await;

    eep_issue::run(&f.host, "conv_1", &f.master_did, now).await;

    assert_eq!(obligation.receive_calls(), 1);
    assert_eq!(commitment_state(&f.host).await, CommitmentState::Issued);
    assert_eq!(ledger_state(&f.host).await.as_deref(), Some("sent"));
    assert_eq!(eep_cards(&f.host), 0, "the holder sends no eep card");
}

#[tokio::test]
async fn a_refused_card_gets_a_refused_ledger_row_and_no_move() {
    let f = fixture();
    let now = f.host.now();
    let issuer = Arc::new(Identity::generate().expect("generate issuer"));
    let issuer_did = substrate::derive_did_key(&issuer.public_key());
    store_row(
        &f.host,
        &agreed_row(&f.master_did, &issuer_did, DealRole::Counterparty, CommitmentState::Promised),
        &f.master,
        now,
    )
    .await;
    let obligation = FakeObligation::install(&f.host, Arc::clone(&issuer), issuer_did.clone(), now);
    obligation.refuse_receive();
    let envelope = issue_envelope(&issuer, &issuer_did, &obligation, &f.master_did);
    store_card(&f.host, &envelope, now).await;

    eep_issue::run(&f.host, "conv_1", &f.master_did, now).await;

    assert_eq!(ledger_state(&f.host).await.as_deref(), Some("refused"));
    assert_eq!(commitment_state(&f.host).await, CommitmentState::Promised);
}

#[tokio::test]
async fn a_card_that_arrives_before_the_agreement_is_deferred() {
    let f = fixture();
    let now = f.host.now();
    let issuer = Arc::new(Identity::generate().expect("generate issuer"));
    let issuer_did = substrate::derive_did_key(&issuer.public_key());
    let obligation = FakeObligation::install(&f.host, Arc::clone(&issuer), issuer_did.clone(), now);
    let envelope = issue_envelope(&issuer, &issuer_did, &obligation, &f.master_did);
    let body = card::card_body(RECORD_EEP, 1, &envelope, &[]).expect("card body");
    let msg = json!({
        "id": "msg_eep_early",
        "body": body,
        "sender_timestamp_ms": (now * 1000) as i64,
        "direction": "incoming",
    });

    let res =
        sync::file_incoming_card(&f.host, &msg, "conv_1", now, &f.master_did).await.expect("file");
    assert!(res.deferred, "a card whose agreement is not formed is deferred");
}

/// Builds the issuer's version through the fake, without running the pass.
fn issue_envelope(
    issuer: &Identity,
    issuer_did: &str,
    obligation: &FakeObligation,
    holder_did: &str,
) -> String {
    let params = json!({
        "agreement": AGREEMENT,
        "commitment_id": "c1",
        "holder_did": holder_did,
        "currency": "EUR",
        "face_value_minor": 5_000,
        "expires_in_secs": 7 * 24 * 60 * 60,
        "transferable": true,
    });
    obligation.on_issue(issuer, issuer_did, &params.to_string());
    obligation.state.lock().unwrap().issued.clone().expect("an eep envelope")
}

/// Stores this node's own eep card, as `conversation.send` files it: no
/// dispatch happens, so the pass is the only thing that moves the
/// commitment, exactly as after a restore of `obligation` alone.
async fn store_own_card(host: &TestHost, envelope: &str, now: u64) {
    let outer = Envelope::from_json(envelope).expect("envelope");
    let payload = eep::parse_payload(&outer.payload).expect("eep payload");
    ensure_collections(host).await.expect("collections");
    let row = crate::app::CardRow {
        message_id: "msg_own_eep".to_string(),
        conversation: "conv_1".to_string(),
        direction: syneroym_roym_core::conversation::Direction::Outgoing,
        sender_timestamp_ms: (now * 1000) as i64,
        card_type: RECORD_EEP.to_string(),
        version: 1,
        known: true,
        verified: true,
        expired: false,
        repeat: false,
        reason: None,
        issuer: Some(payload.issuer_did.clone()),
        record_id: Some(outer.record_id().expect("record id")),
        revocation_status: None,
        data: Some(serde_json::to_value(&payload).expect("payload json")),
        stored_at_secs: now,
        declined: None,
        deal_state: None,
        version_count: None,
        agreement_payee: None,
        agreement_payment_methods: Vec::new(),
    };
    put_row(host, CARDS, "msg_own_eep", &row).await.expect("store own card");
    install_conversation_message(host, "msg_own_eep", envelope);
}

async fn store_card(host: &TestHost, envelope: &str, now: u64) {
    let body = card::card_body(RECORD_EEP, 1, envelope, &[]).expect("card body");
    let msg = json!({
        "id": "msg_eep_1",
        "body": body,
        "sender_timestamp_ms": 1_000_000_i64,
        "direction": "incoming",
    });
    let res =
        sync::file_incoming_card(host, &msg, "conv_1", now, "did:key:zNobody").await.expect("file");
    assert!(res.filed, "the card is stored before the pass");
    install_conversation_message(host, "msg_eep_1", envelope);
}

/// The pass reads the envelope from the conversation message the card row
/// names, so the node answers that read.
fn install_conversation_message(host: &TestHost, message_id: &str, envelope: &str) {
    let message_id = message_id.to_string();
    let read_body = card::card_body(RECORD_EEP, 1, envelope, &[]).expect("card body");
    host.on_call("conversation", "conversation.changes", move |_params| {
        Ok(json!({
            "messages": [{
                "id": message_id.clone(),
                "conversation": "conv_1",
                "author": "did:key:zIssuer",
                "direction": "incoming",
                "sender_timestamp_ms": 1_000_000_i64,
                "content_type": card::CARD_CONTENT_TYPE,
                "languages": [],
                "body_encoding": "utf8",
                "state": "delivered",
                "stored_at_secs": 1_000,
                "restored": false,
                "visible_seq": 1,
                "verified": true,
                "body": read_body,
            }],
            "last_seq": 1,
            "kind": "direct",
        })
        .to_string())
    });
}

#[tokio::test]
async fn after_a_restore_the_pass_takes_the_stored_card_and_signs_nothing() {
    let f = fixture();
    let now = f.host.now();
    let cp = other_did();
    store_row(
        &f.host,
        &agreed_row(&f.master_did, &cp, DealRole::QuoteAuthor, CommitmentState::Promised),
        &f.master,
        now,
    )
    .await;
    let obligation =
        FakeObligation::install(&f.host, Arc::clone(&f.master), f.master_did.clone(), now);
    let envelope = issue_envelope(&f.master, &f.master_did, &obligation, &cp);
    store_own_card(&f.host, &envelope, now).await;

    eep_issue::run(&f.host, "conv_1", &f.master_did, now).await;

    assert_eq!(obligation.found_card().as_deref(), Some(envelope.as_str()));
    assert_eq!(commitment_state(&f.host).await, CommitmentState::Issued);
    assert_eq!(ledger_state(&f.host).await.as_deref(), Some("sent"));
}

#[tokio::test]
async fn quote_set_refuses_with_the_issue_code_and_signs_nothing() {
    let f = fixture();
    let now = f.host.now();
    let enquirer = Identity::generate().expect("generate enquirer");
    let (enq_rec, enq_env) = build_and_sign_enquiry(&enquirer, now);
    put_bytes(&f.host, ENQUIRY_HISTORY, &enq_rec, enq_env.as_bytes()).await.expect("store enquiry");
    let obligation =
        FakeObligation::install(&f.host, Arc::clone(&f.master), f.master_did.clone(), now);
    obligation.state.lock().unwrap().can_issue_refusal = Some("no-active-offering".to_string());

    let res = quote_ops::set_at(
        &f.host,
        QuoteSetInput {
            enquiry_record_id: enq_rec,
            quote_id: None,
            expires_in_secs: 3600,
            terms: eep_terms_input(),
        },
        now,
    )
    .await;

    let err = res.expect_err("an issuer with no offering cannot promise an EEP");
    assert_eq!(err.error.as_ref().unwrap().message, "no-active-offering");
    assert!(f.host.sent_cards().is_empty(), "nothing is signed or sent");
}

#[tokio::test]
async fn quote_set_passes_when_can_issue_accepts() {
    let f = fixture();
    let now = f.host.now();
    let enquirer = Identity::generate().expect("generate enquirer");
    let (enq_rec, enq_env) = build_and_sign_enquiry(&enquirer, now);
    put_bytes(&f.host, ENQUIRY_HISTORY, &enq_rec, enq_env.as_bytes()).await.expect("store enquiry");
    let _obligation =
        FakeObligation::install(&f.host, Arc::clone(&f.master), f.master_did.clone(), now);

    quote_ops::set_at(
        &f.host,
        QuoteSetInput {
            enquiry_record_id: enq_rec,
            quote_id: None,
            expires_in_secs: 3600,
            terms: eep_terms_input(),
        },
        now,
    )
    .await
    .expect("a quote with an eep-issue is signed");
    assert_eq!(f.host.sent_cards().len(), 1);
}

fn eep_terms_input() -> DealTermsInput {
    DealTermsInput {
        currency: "EUR".to_string(),
        home_exchange: None,
        commitments: vec![CommitmentInput {
            giver: DealRole::QuoteAuthor,
            resource_kind: ResourceKind::Eep,
            kind: CommitmentKind::EepIssue,
            extension: None,
            after: vec![],
            description: LocalText::plain(lang(), "EEP"),
            declared_value_minor: 5_000,
            details: None,
            window: None,
            location: None,
            payee: None,
            payment_methods: None,
            tax_minor: None,
            fees_minor: None,
            eep: Some(json!({
                "face_value_minor": 5_000,
                "expires_in_secs": 7 * 24 * 60 * 60,
                "transferable": true,
            })),
        }],
        intent_id: None,
        scope: LocalText::plain(lang(), "Lesson deal"),
        cancellation_terms: LocalText::plain(lang(), "24h notice"),
        refund_terms: LocalText::plain(lang(), "Full refund"),
        dispute_path: LocalText::plain(lang(), "Arbitration"),
    }
}

#[tokio::test]
async fn accept_refuses_when_can_issue_refuses() {
    let f = fixture();
    let now = f.host.now();
    let author = Identity::generate().expect("generate author");
    let (quote, record_id, envelope_json) = super::accept::build_and_sign_quote(
        &author,
        &f.master_did,
        vec![eep_commitment(DealRole::Counterparty, 5_000)],
        now + 3600,
        now,
    );
    let verdict = syneroym_roym_core::transaction::verify_quote(&envelope_json, now);
    assert!(verdict.verified, "verdict: {:?}", verdict.reason);
    quote_ops::store_received_quote(
        &f.host,
        &envelope_json,
        &verdict,
        &quote.signed,
        now,
        &f.master_did,
    )
    .await
    .expect("store quote");
    crate::app::disclosures::store(&f.host, &record_id, RECORD_QUOTE, &quote.disclosures, now)
        .await
        .expect("store disclosures");
    let obligation =
        FakeObligation::install(&f.host, Arc::clone(&f.master), f.master_did.clone(), now);
    obligation.state.lock().unwrap().can_issue_refusal = Some("currency-not-offered".to_string());

    let err = crate::app::agreement_ops::accept_at(
        &f.host,
        crate::app::agreement_ops::AgreementAcceptInput {
            quote_record_id: record_id,
            viewed_lang: None,
            viewed_via_mt: None,
        },
        now,
    )
    .await
    .expect_err("the issuer cannot give an EEP it cannot offer");
    assert_eq!(err.error.as_ref().unwrap().message, "currency-not-offered");
}

#[tokio::test]
async fn a_refused_version_files_as_evidence_and_writes_refused_on_the_writer() {
    let f = fixture();
    let now = f.host.now();
    let issuer = Arc::new(Identity::generate().expect("generate issuer"));
    let issuer_did = substrate::derive_did_key(&issuer.public_key());
    store_row(
        &f.host,
        &agreed_row(&f.master_did, &issuer_did, DealRole::Counterparty, CommitmentState::Promised),
        &f.master,
        now,
    )
    .await;
    let obligation = FakeObligation::install(&f.host, Arc::clone(&issuer), issuer_did.clone(), now);
    obligation.refuse_receive();
    let envelope = issue_envelope(&issuer, &issuer_did, &obligation, &f.master_did);
    let body = card::card_body(RECORD_EEP, 1, &envelope, &[]).expect("card body");
    let msg = json!({
        "id": "msg_eep_owner",
        "body": body,
        "sender_timestamp_ms": (now * 1000) as i64,
        "direction": "incoming",
    });

    let res = sync::file_incoming_card(&f.host, &msg, "conv_1", now, &f.master_did)
        .await
        .expect("the card is stored as evidence");
    assert!(res.filed);
    assert_eq!(commitment_state(&f.host).await, CommitmentState::Promised);
    assert_eq!(ledger_state(&f.host).await.as_deref(), Some("refused"));
}

#[tokio::test]
async fn a_receive_fault_leaves_no_card_and_the_next_sync_files_it() {
    let f = fixture();
    let now = f.host.now();
    let issuer = Arc::new(Identity::generate().expect("generate issuer"));
    let issuer_did = substrate::derive_did_key(&issuer.public_key());
    // The local node is the counterparty: it holds the EEP but writes nothing.
    store_row(
        &f.host,
        &agreed_row(&issuer_did, &f.master_did, DealRole::QuoteAuthor, CommitmentState::Promised),
        &issuer,
        now,
    )
    .await;
    let obligation = FakeObligation::install(&f.host, Arc::clone(&issuer), issuer_did.clone(), now);
    obligation.fault_receive();
    let envelope = issue_envelope(&issuer, &issuer_did, &obligation, &f.master_did);
    let body = card::card_body(RECORD_EEP, 1, &envelope, &[]).expect("card body");
    let msg = json!({
        "id": "msg_eep_fault",
        "body": body.clone(),
        "sender_timestamp_ms": (now * 1000) as i64,
        "direction": "incoming",
    });

    let first = sync::file_incoming_card(&f.host, &msg, "conv_1", now, &f.master_did).await;
    assert!(first.is_err(), "a receive fault is not a filed card");

    obligation.allow_receive();
    let second = sync::file_incoming_card(&f.host, &msg, "conv_1", now, &f.master_did)
        .await
        .expect("the next sync files the card");
    assert!(second.filed);
    assert_eq!(obligation.receive_calls(), 2);
    assert_eq!(commitment_state(&f.host).await, CommitmentState::Promised);
}

#[tokio::test]
async fn a_send_failure_writes_no_ledger_row_and_the_next_pass_sends() {
    let f = fixture();
    let now = f.host.now();
    let cp = other_did();
    store_row(
        &f.host,
        &agreed_row(&f.master_did, &cp, DealRole::QuoteAuthor, CommitmentState::Promised),
        &f.master,
        now,
    )
    .await;
    let _obligation =
        FakeObligation::install(&f.host, Arc::clone(&f.master), f.master_did.clone(), now);
    // A conversation that refuses the send makes the card fail once.
    let fail = Arc::new(Mutex::new(true));
    let flag = Arc::clone(&fail);
    f.host.on_call("conversation", "conversation.send", move |_params| {
        if *flag.lock().unwrap() {
            return Ok(
                json!({ "error": { "code": -32603, "message": "send refused" } }).to_string()
            );
        }
        Ok(json!({ "message_id": "msg_after_retry", "state": "pending", "sender_timestamp_ms": 1 })
            .to_string())
    });

    eep_issue::run(&f.host, "conv_1", &f.master_did, now).await;
    assert_eq!(ledger_state(&f.host).await, None, "no ledger row without a card");
    assert_eq!(commitment_state(&f.host).await, CommitmentState::Promised);

    *fail.lock().unwrap() = false;
    eep_issue::run(&f.host, "conv_1", &f.master_did, now).await;
    assert_eq!(ledger_state(&f.host).await.as_deref(), Some("sent"));
    assert_eq!(commitment_state(&f.host).await, CommitmentState::Issued);
}

#[tokio::test]
async fn an_import_accepts_an_eep_sent_row_and_verifies_the_card() {
    let f = fixture();
    let now = f.host.now();
    let cp = other_did();
    store_row(
        &f.host,
        &agreed_row(&f.master_did, &cp, DealRole::QuoteAuthor, CommitmentState::Promised),
        &f.master,
        now,
    )
    .await;
    let _obligation =
        FakeObligation::install(&f.host, Arc::clone(&f.master), f.master_did.clone(), now);
    eep_issue::run(&f.host, "conv_1", &f.master_did, now).await;
    assert_eq!(ledger_state(&f.host).await.as_deref(), Some("sent"));

    // (a) The `eep-sent:` ledger row passes the import check.
    let ledger: LedgerRow =
        get_row(&f.host, LEDGER, &eep_issue::eep_sent_id(AGREEMENT, "c1")).await.unwrap().unwrap();
    let mut agreements = std::collections::HashMap::new();
    let row: AgreementRow = get_row(&f.host, AGREEMENTS, AGREEMENT).await.unwrap().unwrap();
    agreements.insert(AGREEMENT.to_string(), row);
    let validated = crate::app::backup::sections::validate_eep_issue_entry(
        &eep_issue::eep_sent_id(AGREEMENT, "c1"),
        &format!("{AGREEMENT}:c1"),
        serde_json::to_value(&ledger).unwrap(),
        &agreements,
    );
    assert!(validated.is_ok(), "an eep-sent row validates: {validated:?}");

    // (b) The card's envelope is in the eep history, so the import verifies
    // the card and rebuilds its data.
    let card: CardRow = {
        let filter = json!({ "conversation": "conv_1" }).to_string();
        syneroym_roym_core::paging::query_all::<_, CardRow>(&f.host, "cards", Some(filter))
            .await
            .unwrap()
            .into_iter()
            .next()
            .expect("one eep card")
    };
    let record_id = card.record_id.clone().unwrap();
    let env = {
        let raw = crate::app::get_bytes(&f.host, crate::app::EEP_HISTORY, &record_id)
            .await
            .unwrap()
            .expect("the eep history row");
        json!([{ "id": record_id, "payload": { "envelope": String::from_utf8(raw).unwrap() } }])
            as serde_json::Value
    };
    let target = super::fixture_with_master(Arc::clone(&f.master));
    let mut imported = std::collections::HashMap::new();
    crate::app::backup::import_history_section(
        &target.host,
        crate::app::EEP_HISTORY,
        "eep",
        env.as_array().unwrap().clone(),
        &mut imported,
        now,
    )
    .await
    .expect("the eep history imports");
    assert!(imported.contains_key(&record_id));
    crate::app::backup::write_imported_cards(
        &target.host,
        vec![json!({ "id": card.message_id, "payload": serde_json::to_value(&card).unwrap() })],
        &imported,
        &std::collections::HashMap::new(),
        now,
    )
    .await
    .expect("the card imports");
    let restored: CardRow =
        get_row(&target.host, "cards", &card.message_id).await.unwrap().unwrap();
    assert!(restored.verified, "the imported eep card is verified");
    assert!(restored.data.is_some(), "the imported eep card keeps its payload");
}
