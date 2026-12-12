//! The resolve pass, the return filing arm and the `eep-resolved:` import.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use serde_json::json;
use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::{
    clock,
    commitment_failure::{COMMITMENT_FAILURE_VERSION, CommitmentFailurePayload, FailureReason},
    conversation::Direction,
    deal::{
        Commitment, CommitmentKind, DealTerms, LocalText, ResourceKind, transition::CommitmentState,
    },
    eep::{self, Cause, EepStatus},
    lang::LangTag,
    method::obligation::{ResolveReturnInput, ReturnOutcome},
    progress::{
        self, AGREEMENT_PROGRESS_VERSION, AgreementState, FormedAs, RECORD_AGREEMENT_PROGRESS,
    },
    record::{Envelope, RECORD_COMMITMENT_FAILURE, RECORD_EEP, RecordDraft},
    testing::{
        TestHost,
        sd::{PlainQuote, conceal_quote},
    },
    transaction::{Answers, DealRole, ReceiptHalf},
};
use z32;

use crate::app::{
    AGREEMENT_PROGRESS, AGREEMENTS, AgreementRow, LEDGER, backup,
    backup::failure::validate_failure_entry,
    card,
    decide::{SnapshotRow, snapshot_id},
    eep_return, ensure_collections, get_row,
    ledger::{FailureRow, LedgerKind, LedgerRow},
    put_row,
    tests::{TestFixture, fixture},
};

fn lang() -> LangTag {
    LangTag::parse_canonical("en").expect("parse lang")
}

fn return_commitment(giver: DealRole, eep_id: &str) -> Commitment {
    Commitment {
        commitment_id: "r1".to_string(),
        giver,
        resource_kind: ResourceKind::Eep,
        kind: CommitmentKind::EepReturn,
        extension: None,
        after: Vec::new(),
        description: LocalText::plain(lang(), "Return EEP"),
        declared_value_minor: 5_000,
        details: None,
        window: None,
        location: None,
        payee: None,
        payment_methods: None,
        tax_minor: None,
        fees_minor: None,
        eep: Some(json!({
            "eep_id": eep_id,
            "version": 1,
            "eep_record": "rec_v1",
            "face_value_minor": 5_000,
        })),
    }
}

fn service_commitment(giver: DealRole) -> Commitment {
    Commitment {
        commitment_id: "g1".to_string(),
        giver,
        resource_kind: ResourceKind::GoodsOrService,
        kind: CommitmentKind::Fulfilment,
        extension: None,
        after: Vec::new(),
        description: LocalText::plain(lang(), "Lesson"),
        declared_value_minor: 5_000,
        details: None,
        window: None,
        location: None,
        payee: None,
        payment_methods: None,
        tax_minor: None,
        fees_minor: None,
        eep: None,
    }
}

fn change_commitment(giver: DealRole) -> Commitment {
    Commitment {
        commitment_id: "change".to_string(),
        giver,
        resource_kind: ResourceKind::Eep,
        kind: CommitmentKind::EepIssue,
        extension: None,
        after: Vec::new(),
        description: LocalText::plain(lang(), "Change EEP"),
        declared_value_minor: 2_000,
        details: None,
        window: None,
        location: None,
        payee: None,
        payment_methods: None,
        tax_minor: None,
        fees_minor: None,
        eep: Some(json!({
            "face_value_minor": 2_000,
            "expires_in_secs": 7 * 24 * 60 * 60,
            "transferable": true,
        })),
    }
}

fn terms(commitments: Vec<Commitment>, agreed_at: u64) -> DealTerms {
    DealTerms {
        currency: "EUR".to_string(),
        quote_expires_at_secs: agreed_at + 3_600,
        home_exchange: None,
        commitments,
        intent_id: None,
        scope: LocalText::plain(lang(), "Lesson deal"),
        cancellation_terms: LocalText::plain(lang(), "24h notice"),
        refund_terms: LocalText::plain(lang(), "Full refund"),
        dispute_path: LocalText::plain(lang(), "Arbitration"),
    }
}

fn progress(
    commitment_id: &str,
    state: CommitmentState,
    claimed: Option<bool>,
) -> syneroym_roym_core::progress::CommitmentProgress {
    syneroym_roym_core::progress::CommitmentProgress {
        commitment_id: commitment_id.to_string(),
        state,
        reason: None,
        claimed,
        halves: Vec::new(),
    }
}

fn agreement_row(
    quote_author_did: &str,
    counterparty_did: &str,
    commitments: Vec<Commitment>,
    progress: Vec<syneroym_roym_core::progress::CommitmentProgress>,
    agreed_at: u64,
) -> AgreementRow {
    AgreementRow {
        quote_record_id: "rec_agreement_1".to_string(),
        quote_id: "quo_1".to_string(),
        conversation: "conv_1".to_string(),
        counterparty_did: counterparty_did.to_string(),
        quote_author_did: quote_author_did.to_string(),
        terms: terms(commitments, agreed_at),
        state: Some(AgreementState::Agreed),
        state_reason: None,
        cancel_reason: None,
        seq: Some(1),
        commitments: progress,
        agreed_at_secs: Some(agreed_at),
        counterparty: Some(ReceiptHalf {
            envelope: "{}".to_string(),
            record_id: "rec_counterparty_half".to_string(),
            issuer: counterparty_did.to_string(),
            issued_at_secs: agreed_at,
        }),
        quote_author: Some(ReceiptHalf {
            envelope: "{}".to_string(),
            record_id: "rec_quote_author_half".to_string(),
            issuer: quote_author_did.to_string(),
            issued_at_secs: agreed_at,
        }),
        formed_as: None,
        updated_at_secs: agreed_at,
    }
}

async fn store_agreement(host: &TestHost, row: &AgreementRow, author: &Identity, now: u64) {
    ensure_collections(host).await.expect("collections");
    put_row(host, AGREEMENTS, &row.quote_record_id, row).await.expect("agreement row");
    let mut snapshot = progress::open(
        row.quote_record_id.clone(),
        row.conversation.clone(),
        row.counterparty_did.clone(),
        row.quote_author_did.clone(),
        &row.terms,
        FormedAs::Quote,
        None,
    );
    // The snapshot must show the same commitment states the row under test
    // holds; `roll_forward` reads the snapshot back into the row.
    snapshot.commitments = row.commitments.clone();
    let draft = RecordDraft {
        version: AGREEMENT_PROGRESS_VERSION,
        record_type: RECORD_AGREEMENT_PROGRESS.to_string(),
        subject: row.quote_record_id.clone(),
        payload: json!(snapshot),
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut env, bytes) =
        Envelope::unsigned(draft, row.quote_author_did.clone(), None, now).expect("draft");
    env.attach_signature(z32::encode(&author.sign(&bytes).to_bytes())).unwrap();
    let envelope = env.to_json().unwrap();
    let record_id = env.record_id().unwrap();
    let snap = SnapshotRow {
        seq: 1,
        agreement: row.quote_record_id.clone(),
        conversation: row.conversation.clone(),
        snapshot,
        envelope,
        record_id,
        message_id: None,
        stored_at_secs: now,
    };
    put_row(host, AGREEMENT_PROGRESS, &snapshot_id(&row.quote_record_id, 1), &snap)
        .await
        .expect("snapshot");
}

fn return_envelope(
    signer: &Identity,
    issuer_did: &str,
    holder_did: &str,
    agreement: &str,
    commitment_id: &str,
    outcome: ReturnOutcome,
    now: u64,
) -> String {
    let (status, cause) = match outcome {
        ReturnOutcome::Close => (
            EepStatus::Closed,
            Cause::Returned {
                agreement: agreement.to_string(),
                commitment_id: commitment_id.to_string(),
            },
        ),
        ReturnOutcome::Reinstate => (
            EepStatus::Live,
            Cause::Reinstated {
                agreement: agreement.to_string(),
                commitment_id: commitment_id.to_string(),
            },
        ),
    };
    let expires_at_secs = now + 30 * 24 * 60 * 60;
    let payload = eep::EepPayload {
        eep_id: "eep_1".to_string(),
        version: 2,
        prior: Some("rec_v1".to_string()),
        status,
        issuer_did: issuer_did.to_string(),
        holder_did: holder_did.to_string(),
        issuer_address: "did:key:zObligation".to_string(),
        currency: "EUR".to_string(),
        face_value_minor: 5_000,
        expires_at_secs,
        transferable: true,
        cause,
    };
    let draft = RecordDraft {
        version: 1,
        record_type: RECORD_EEP.to_string(),
        subject: "eep_1".to_string(),
        payload: json!(payload),
        expires_at_secs: Some(expires_at_secs),
        supersedes: None,
    };
    let (mut env, bytes) = Envelope::unsigned(draft, issuer_did.to_string(), None, now).unwrap();
    env.attach_signature(z32::encode(&signer.sign(&bytes).to_bytes())).unwrap();
    env.to_json().unwrap()
}

type ResolveCalls = Arc<Mutex<Vec<(ReturnOutcome, Option<String>)>>>;

fn install_resolve_return(
    host: &TestHost,
    signer: Arc<Identity>,
    issuer_did: &str,
    holder_did: &str,
    agreement: &str,
    commitment_id: &str,
    now: u64,
) -> ResolveCalls {
    let calls: ResolveCalls = Arc::new(Mutex::new(Vec::new()));
    let record = calls.clone();
    let issuer_did = issuer_did.to_string();
    let holder_did = holder_did.to_string();
    let agreement = agreement.to_string();
    let commitment_id = commitment_id.to_string();
    host.on_call("obligation", "obligation.resolve-return", move |params| {
        let input: ResolveReturnInput = serde_json::from_str(&params).unwrap();
        record.lock().unwrap().push((input.outcome, input.found_card.clone()));
        let envelope = input.found_card.unwrap_or_else(|| {
            return_envelope(
                &signer,
                &issuer_did,
                &holder_did,
                &agreement,
                &commitment_id,
                input.outcome,
                now,
            )
        });
        Ok(json!({ "envelope": envelope }).to_string())
    });
    calls
}

fn install_receive(host: &TestHost) -> Arc<Mutex<u32>> {
    let calls = Arc::new(Mutex::new(0));
    let record = calls.clone();
    host.on_call("obligation", "obligation.receive", move |_params| {
        *record.lock().unwrap() += 1;
        Ok(json!({ "verified": true, "revocation": "good" }).to_string())
    });
    calls
}

async fn ledger_value(host: &TestHost) -> Option<String> {
    let row: Option<LedgerRow> =
        get_row(host, LEDGER, &eep_return::eep_resolved_id("rec_agreement_1", "r1"))
            .await
            .expect("ledger read");
    row.and_then(|r| r.state)
}

async fn r1_state(host: &TestHost) -> CommitmentState {
    let row: AgreementRow =
        get_row(host, AGREEMENTS, "rec_agreement_1").await.expect("read").expect("row");
    row.commitments.iter().find(|p| p.commitment_id == "r1").expect("r1").state
}

fn eep_cards(host: &TestHost) -> usize {
    host.sent_cards()
        .iter()
        .filter(|body| card::parse_card(body).is_ok_and(|c| c.card_type == RECORD_EEP))
        .count()
}

/// The writer is the issuer: it receives the return, and the counterparty is
/// the holder. G is the writer's lesson.
fn writer_issuer(f: &TestFixture, counterparty: &Identity, now: u64) -> AgreementRow {
    let cp_did = substrate::derive_did_key(&counterparty.public_key());
    agreement_row(
        &f.master_did,
        &cp_did,
        vec![
            return_commitment(DealRole::Counterparty, "eep_1"),
            service_commitment(DealRole::QuoteAuthor),
        ],
        vec![
            progress("r1", CommitmentState::Promised, None),
            progress("g1", CommitmentState::Fulfilled, None),
        ],
        now,
    )
}

mod filing;
mod imports;
mod resolve;

async fn store_own_card(host: &TestHost, envelope: &str, now: u64) {
    let outer = Envelope::from_json(envelope).expect("envelope");
    let payload = eep::parse_payload(&outer.payload).expect("eep payload");
    ensure_collections(host).await.expect("collections");
    let row = crate::app::CardRow {
        message_id: "msg_own_return".to_string(),
        conversation: "conv_1".to_string(),
        direction: Direction::Outgoing,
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
        data: Some(json!(payload)),
        stored_at_secs: now,
        declined: None,
        deal_state: None,
        version_count: None,
        agreement_payee: None,
        agreement_payment_methods: Vec::new(),
    };
    put_row(host, "cards", "msg_own_return", &row).await.expect("own card");
    let message_id = "msg_own_return".to_string();
    let body = card::card_body(RECORD_EEP, 1, envelope, &[]).expect("card body");
    host.on_call("conversation", "conversation.changes", move |_params| {
        Ok(json!({
            "messages": [{
                "id": message_id.clone(),
                "conversation": "conv_1",
                "author": "did:key:zIssuer",
                "direction": "outgoing",
                "sender_timestamp_ms": 1_000_000_i64,
                "content_type": card::CARD_CONTENT_TYPE,
                "languages": [],
                "body_encoding": "utf8",
                "state": "delivered",
                "stored_at_secs": 1_000,
                "restored": false,
                "visible_seq": 1,
                "verified": true,
                "body": body.clone(),
            }],
            "last_seq": 1,
            "kind": "direct",
        })
        .to_string())
    });
}
