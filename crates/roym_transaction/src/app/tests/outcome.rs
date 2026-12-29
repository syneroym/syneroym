//! What this node signs about a formed deal: the records it chooses, what it
//! leaves out and what it refuses before signing.

mod choice;
mod eeps;
mod final_proof;
mod opinion;
mod sends;
mod status;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use syneroym_app_host::types::proxy::ProxyError;
use syneroym_identity::Identity;
use syneroym_roym_core::{
    commitment_failure::FailureReason,
    deal::{CommitmentKind, DealTerms, LocalText, transition::CommitmentState},
    envelope::Response,
    lang::LangTag,
    method::exchange::reputation::{
        ReputationSend, ReputationSendsInput, SendReputationInput, SendState,
    },
    progress::AgreementProgressPayload,
    record::Envelope,
    reputation::records::{
        EvidencePayload, ResponsePayload, Target, WithdrawalLabel, WithdrawalPayload,
    },
    testing::deal::{CONVERSATION, DealFixture, Party, record_id_of},
    transaction::{DealRole, ReceiptHalf},
};

use super::{TestFixture, fixture_with_master};
use crate::app::{
    AGREEMENT_PROGRESS, AGREEMENTS, AgreementRow, FULFILMENTS, FulfilmentsRow, LEDGER, PAYMENTS,
    PaymentsRow,
    decide::{SnapshotRow, snapshot_id},
    ensure_collections,
    fulfilment_ops::fulfilment_id,
    get_row,
    ledger::{FailureRow, LedgerKind, failure_id},
    outcome_ops::{
        self, OutcomeOutput, PublishOutcomeInput, RespondInput, WithdrawInput, state::OutcomeState,
    },
    payment_ops::payment_id,
    put_row,
};

pub(super) const PAID: CommitmentKind = CommitmentKind::Currency;
pub(super) const DONE: CommitmentKind = CommitmentKind::Fulfilment;
/// A commitment whose receiver holds something, so it can sign a failure.
pub(super) const RETURN: CommitmentKind = CommitmentKind::EepReturn;

/// A node whose owner is one party of a formed deal, with the calls it makes
/// to its exchange and obligation services answered here.
pub(super) struct Rig {
    pub fix: TestFixture,
    pub deal: DealFixture,
    pub owner: DealRole,
    pub sent: Arc<Mutex<Vec<SendReputationInput>>>,
    /// What the exchange service says about each record it took.
    pub sends: Arc<Mutex<HashMap<String, ReputationSend>>>,
    /// Makes `send-reputation` fail, as a service that is not there does.
    pub exchange_down: Arc<Mutex<bool>>,
}

impl Rig {
    pub(super) async fn new(owner: DealRole, owed: &[(DealRole, CommitmentKind)]) -> Self {
        Self::at(owner, owed, true).await
    }

    pub(super) async fn at(
        owner: DealRole,
        owed: &[(DealRole, CommitmentKind)],
        with_home_exchange: bool,
    ) -> Self {
        Self::with(owner, owed, with_home_exchange, |_| {}).await
    }

    /// The same, with terms that `change` edits before both parties sign.
    pub(super) async fn with(
        owner: DealRole,
        owed: &[(DealRole, CommitmentKind)],
        with_home_exchange: bool,
        change: impl FnOnce(&mut DealTerms),
    ) -> Self {
        let master = Arc::new(Identity::generate().unwrap());
        let fix = fixture_with_master(Arc::clone(&master));
        let (mine, other) = (Party::of(&master), Party::new());
        let (author, counterparty) = match owner {
            DealRole::QuoteAuthor => (mine, other),
            DealRole::Counterparty => (other, mine),
        };
        let exchange = if with_home_exchange { Party::new().did } else { String::new() };
        let mut terms = None;
        let deal = DealFixture::with_terms(author, counterparty, &exchange, owed, 1, |t| {
            change(t);
            terms = Some(t.clone());
        });
        let rig = Self {
            fix,
            deal,
            owner,
            sent: Arc::default(),
            sends: Arc::default(),
            exchange_down: Arc::default(),
        };
        ensure_collections(&rig.fix.host).await.unwrap();
        rig.hold_agreement(terms.unwrap()).await;
        rig.answer_exchange_calls();
        rig
    }

    async fn hold_agreement(&self, terms: DealTerms) {
        let row = AgreementRow {
            quote_record_id: self.deal.agreement.clone(),
            quote_id: "quote_1".to_string(),
            conversation: CONVERSATION.to_string(),
            counterparty_did: self.deal.counterparty.did.clone(),
            quote_author_did: self.deal.author.did.clone(),
            terms,
            state: None,
            state_reason: None,
            cancel_reason: None,
            seq: None,
            commitments: Vec::new(),
            agreed_at_secs: None,
            counterparty: Some(half(&self.deal.half(DealRole::Counterparty))),
            quote_author: Some(half(&self.deal.half(DealRole::QuoteAuthor))),
            formed_as: None,
            updated_at_secs: self.fix.host.now(),
        };
        put_row(&self.fix.host, AGREEMENTS, &self.deal.agreement, &row).await.unwrap();
    }

    fn answer_exchange_calls(&self) {
        let (sent, sends) = (Arc::clone(&self.sent), Arc::clone(&self.sends));
        let down = Arc::clone(&self.exchange_down);
        self.fix.host.on_call("exchange", "exchange.send-reputation", move |params| {
            if *down.lock().unwrap() {
                return Err(ProxyError::ServiceNotFound("exchange".to_string()));
            }
            let input: SendReputationInput = serde_json::from_str(&params).unwrap();
            let record_id = record_id_of(&input.envelope);
            let send = sends
                .lock()
                .unwrap()
                .entry(record_id.clone())
                .or_insert_with(|| waiting(&record_id, &input.home_exchange))
                .clone();
            sent.lock().unwrap().push(input);
            Ok(json!({ "result": send }).to_string())
        });
        let sends = Arc::clone(&self.sends);
        self.fix.host.on_call("exchange", "exchange.reputation-sends", move |params| {
            let input: ReputationSendsInput = serde_json::from_str(&params).unwrap();
            let known = sends.lock().unwrap();
            let found: Vec<&ReputationSend> =
                input.record_ids.iter().flatten().filter_map(|id| known.get(id)).collect();
            Ok(json!({ "result": { "sends": found } }).to_string())
        });
    }

    /// Changes what the exchange service says about the record of `id`.
    pub(super) fn answer_about(&self, id: &str, change: impl FnOnce(&mut ReputationSend)) {
        change(self.sends.lock().unwrap().get_mut(id).expect("a queued record"));
    }

    pub(super) fn other(&self) -> DealRole {
        self.owner.other()
    }

    pub(super) fn other_did(&self) -> String {
        self.deal.party(self.other()).did.clone()
    }

    /// The receiver's confirmation of the commitment at `index`.
    pub(super) async fn confirm(&self, index: usize) -> String {
        let envelope = self.deal.confirm(index);
        self.hold_half(index, self.deal.giver(index).other(), &envelope).await;
        record_id_of(&envelope)
    }

    /// The giver's claim of the commitment at `index`.
    pub(super) async fn claim(&self, index: usize) -> String {
        let envelope = self.deal.claim(index);
        self.hold_half(index, self.deal.giver(index), &envelope).await;
        record_id_of(&envelope)
    }

    async fn hold_half(&self, index: usize, signer: DealRole, envelope: &str) {
        let (agreement, commitment) = (&self.deal.agreement, self.deal.commitment_id(index));
        let held = half(envelope);
        if self.deal.terms.commitments[index].kind == CommitmentKind::Currency {
            let key = payment_id(agreement, &commitment);
            let mut row: PaymentsRow =
                get_row(&self.fix.host, PAYMENTS, &key).await.unwrap().unwrap_or_default();
            match signer {
                DealRole::Counterparty => row.counterparty.push(held),
                DealRole::QuoteAuthor => row.quote_author.push(held),
            }
            put_row(&self.fix.host, PAYMENTS, &key, &row).await.unwrap();
        } else {
            let key = fulfilment_id(agreement, &commitment);
            let mut row: FulfilmentsRow =
                get_row(&self.fix.host, FULFILMENTS, &key).await.unwrap().unwrap_or_default();
            match signer {
                DealRole::Counterparty => row.counterparty = Some(held),
                DealRole::QuoteAuthor => row.quote_author = Some(held),
            }
            put_row(&self.fix.host, FULFILMENTS, &key, &row).await.unwrap();
        }
    }

    /// The signed failure of an `eep-return` commitment, by its receiver.
    pub(super) async fn fail(&self, index: usize) -> String {
        let signer = self.deal.giver(index).other();
        let envelope = self.deal.failure(index, signer, FailureReason::EepClaimed);
        let commitment = self.deal.commitment_id(index);
        let row = FailureRow {
            kind: LedgerKind::Failure,
            agreement: self.deal.agreement.clone(),
            commitment_id: commitment.clone(),
            conversation: CONVERSATION.to_string(),
            record_id: record_id_of(&envelope),
            envelope: envelope.clone(),
            created_at_secs: self.fix.host.now(),
            message_id: None,
        };
        let key = failure_id(&self.deal.agreement, &commitment);
        put_row(&self.fix.host, LEDGER, &key, &row).await.unwrap();
        record_id_of(&envelope)
    }

    /// The writer's progress record, with every commitment fulfilled.
    pub(super) async fn snapshot(&self) -> String {
        self.snapshot_of(&self.deal.all(CommitmentState::Fulfilled)).await
    }

    /// The writer's progress record, with one state for each commitment.
    pub(super) async fn snapshot_of(&self, states: &[CommitmentState]) -> String {
        let envelope = self.deal.snapshot(1, states);
        let payload: AgreementProgressPayload = payload_of(&envelope);
        let row = SnapshotRow {
            seq: 1,
            agreement: self.deal.agreement.clone(),
            conversation: CONVERSATION.to_string(),
            snapshot: payload,
            envelope: envelope.clone(),
            record_id: record_id_of(&envelope),
            message_id: None,
            stored_at_secs: self.fix.host.now(),
        };
        put_row(&self.fix.host, AGREEMENT_PROGRESS, &snapshot_id(&self.deal.agreement, 1), &row)
            .await
            .unwrap();
        let mut agreement: AgreementRow =
            get_row(&self.fix.host, AGREEMENTS, &self.deal.agreement).await.unwrap().unwrap();
        agreement.seq = Some(1);
        put_row(&self.fix.host, AGREEMENTS, &self.deal.agreement, &agreement).await.unwrap();
        record_id_of(&envelope)
    }

    pub(super) async fn publish(&self, not_received: &[&str]) -> Result<OutcomeOutput, String> {
        let input = PublishOutcomeInput {
            agreement: self.deal.agreement.clone(),
            not_received: not_received.iter().map(ToString::to_string).collect(),
        };
        outcome_ops::publish_outcome(&self.fix.host, input).await.map_err(|r| code_of(&r))
    }

    pub(super) fn response_input(&self) -> RespondInput {
        RespondInput {
            agreement: self.deal.agreement.clone(),
            target: Target::Evidence,
            author_did: self.other_did(),
            text: LocalText::plain(LangTag::parse("en").unwrap(), "It was done."),
            records: None,
            declines: Vec::new(),
        }
    }

    pub(super) async fn respond(&self, input: RespondInput) -> Result<OutcomeOutput, String> {
        outcome_ops::respond(&self.fix.host, input).await.map_err(|r| code_of(&r))
    }

    pub(super) async fn withdraw(&self, target: Target) -> Result<OutcomeOutput, String> {
        let input = WithdrawInput {
            agreement: self.deal.agreement.clone(),
            target,
            label: WithdrawalLabel::Forgiven,
        };
        outcome_ops::withdraw(&self.fix.host, input).await.map_err(|r| code_of(&r))
    }

    /// The signed text that the exchange service was handed last.
    pub(super) fn last_sent(&self) -> String {
        self.sent.lock().unwrap().last().expect("a queued record").envelope.clone()
    }

    pub(super) fn last_payload<P: DeserializeOwned>(&self) -> P {
        payload_of(&self.last_sent())
    }

    /// The record ids in the presentation of the last evidence record, without
    /// the two halves.
    pub(super) fn shown(&self) -> Vec<String> {
        let payload: EvidencePayload = self.last_payload();
        payload.presentation.records[2..].iter().map(|r| record_id_of(r)).collect()
    }
}

/// The code of a refusal, or its message when it has none.
pub(super) fn code_of(response: &Response) -> String {
    let error = response.error.as_ref().expect("a refusal");
    let code = error.data.as_ref().and_then(|d| d["code"].as_str());
    code.unwrap_or(&error.message).to_string()
}

pub(super) fn payload_of<P: DeserializeOwned>(envelope: &str) -> P {
    let payload: Value = Envelope::from_json(envelope).unwrap().payload;
    serde_json::from_value(payload).unwrap()
}

pub(super) fn half(envelope: &str) -> ReceiptHalf {
    let parsed = Envelope::from_json(envelope).unwrap();
    ReceiptHalf {
        envelope: envelope.to_string(),
        record_id: record_id_of(envelope),
        issuer: parsed.issuer,
        issued_at_secs: parsed.issued_at_secs,
    }
}

fn waiting(record_id: &str, home_exchange: &str) -> ReputationSend {
    ReputationSend {
        record_id: record_id.to_string(),
        home_exchange: home_exchange.to_string(),
        state: SendState::Waiting,
        code: None,
        stored_record_id: None,
        issuer_did: None,
        receipt: None,
        already_withdrawn: false,
    }
}

#[tokio::test]
async fn a_publication_shows_the_confirmation_else_the_claim() {
    let owed = [(DealRole::Counterparty, PAID), (DealRole::QuoteAuthor, RETURN)];
    let rig = Rig::new(DealRole::Counterparty, &owed).await;
    rig.claim(0).await;
    let confirmed = rig.confirm(0).await;
    let claimed = rig.claim(1).await;
    let failed = rig.fail(1).await;

    let out = rig.publish(&[]).await.unwrap();

    assert_eq!(out.state, OutcomeState::Waiting);
    assert_eq!(out.left_out, Vec::<String>::new());
    assert_eq!(out.record_id, record_id_of(&rig.last_sent()));
    assert_eq!(rig.shown(), [confirmed, claimed, failed]);
    let payload: EvidencePayload = rig.last_payload();
    assert_eq!(payload.subject_did, rig.other_did());
    assert_eq!(payload.home_exchange, rig.deal.home_exchange);
    assert_eq!(rig.sent.lock().unwrap()[0].home_exchange, rig.deal.home_exchange);
}

#[tokio::test]
async fn the_writer_adds_its_progress_record() {
    let owed = [(DealRole::Counterparty, DONE)];
    let rig = Rig::new(DealRole::QuoteAuthor, &owed).await;
    assert_eq!(rig.publish(&[]).await.unwrap_err(), "snapshot-missing");
    let snapshot = rig.snapshot().await;
    rig.publish(&[]).await.unwrap();
    assert_eq!(rig.shown(), [snapshot]);
    assert!(rig.sent.lock().unwrap().len() == 1);
}

#[tokio::test]
async fn a_publication_is_refused_before_it_is_signed() {
    let owed = [(DealRole::QuoteAuthor, DONE)];
    let rig = Rig::new(DealRole::Counterparty, &owed).await;
    // The publisher gives nothing here, so it cannot say it did not receive
    // what it did not expect.
    let unknown = rig.publish(&["c9"]).await.unwrap_err();
    assert_eq!(unknown, "not-received-invalid");
    let missing = PublishOutcomeInput { agreement: "none".to_string(), not_received: vec![] };
    let refused = outcome_ops::publish_outcome(&rig.fix.host, missing).await.unwrap_err();
    assert_eq!(code_of(&refused), "deal-not-formed");
    let without = Rig::at(DealRole::Counterparty, &owed, false).await;
    assert_eq!(without.publish(&[]).await.unwrap_err(), "no-home-exchange");
    assert!(rig.sent.lock().unwrap().is_empty());

    rig.publish(&[]).await.unwrap();
    assert_eq!(rig.publish(&[]).await.unwrap_err(), "outcome-in-progress");
    assert_eq!(rig.sent.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn a_response_shows_failures_then_what_the_publisher_confirmed_then_its_own() {
    // The owner gives the first two commitments and receives the third.
    let owed = [
        (DealRole::Counterparty, DONE),
        (DealRole::Counterparty, PAID),
        (DealRole::QuoteAuthor, RETURN),
    ];
    let rig = Rig::new(DealRole::Counterparty, &owed).await;
    rig.claim(0).await;
    let confirmed = rig.confirm(0).await;
    let claimed = rig.claim(1).await;
    rig.claim(2).await;
    let received = rig.confirm(2).await;
    let failed = rig.fail(2).await;

    let out = rig.respond(rig.response_input()).await.unwrap();

    assert_eq!(out.left_out, Vec::<String>::new());
    let payload: ResponsePayload = rig.last_payload();
    let shown: Vec<String> = payload.records.iter().map(|r| record_id_of(r)).collect();
    assert_eq!(shown, [failed, confirmed, claimed, received]);
    assert_eq!(payload.author_did, rig.other_did());
}

#[tokio::test]
async fn a_response_is_refused_before_it_is_signed() {
    let owed = [(DealRole::Counterparty, DONE)];
    let rig = Rig::new(DealRole::Counterparty, &owed).await;
    let claim = rig.claim(0).await;
    let base = rig.response_input();

    let named = |records: Vec<String>| RespondInput { records: Some(records), ..base.clone() };
    let many = (0..17).map(|n| format!("rec_{n}")).collect();
    assert_eq!(rig.respond(named(many)).await.unwrap_err(), "too-many-records");
    let unknown = named(vec!["rec_unknown".to_string()]);
    assert_eq!(rig.respond(unknown).await.unwrap_err(), "no-such-record");
    let mine = RespondInput { author_did: rig.fix.master_did.clone(), ..base.clone() };
    assert_eq!(rig.respond(mine).await.unwrap_err(), "not-a-party");
    assert!(rig.sent.lock().unwrap().is_empty());

    rig.respond(named(vec![claim.clone()])).await.unwrap();
    let payload: ResponsePayload = rig.last_payload();
    assert_eq!(payload.records.iter().map(|r| record_id_of(r)).collect::<Vec<_>>(), [claim]);
}

#[tokio::test]
async fn a_withdrawal_names_the_subject_and_waits_like_the_others() {
    let rig = Rig::new(DealRole::Counterparty, &[(DealRole::QuoteAuthor, DONE)]).await;
    let out = rig.withdraw(Target::Evidence).await.unwrap();

    assert_eq!(out.state, OutcomeState::Waiting);
    let payload: WithdrawalPayload = rig.last_payload();
    assert_eq!(payload.subject_did, rig.other_did());
    assert_eq!(payload.label, WithdrawalLabel::Forgiven);
    assert_eq!(rig.withdraw(Target::Evidence).await.unwrap_err(), "outcome-in-progress");
}
