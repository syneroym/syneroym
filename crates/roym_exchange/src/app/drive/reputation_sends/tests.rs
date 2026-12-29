//! The sends of an author's node, against a home exchange that answers as the
//! test says and signs real receipts.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};

use serde_json::{Value, json};
use syneroym_app_host::types::proxy::ProxyError;
use syneroym_roym_core::{
    clock,
    deal::{CommitmentKind, transition::CommitmentState},
    method::{
        NoParams,
        exchange::reputation::{
            ReputationSend, ReputationSendsInput, SendReputationInput, SendState,
        },
    },
    record::RECORD_EXCHANGE_RECEIPT,
    reputation::records::{EXCHANGE_RECEIPT_VERSION, ExchangeReceiptPayload, WithdrawalLabel},
    testing::{
        TestHost,
        deal::{
            DealFixture, EvidenceOptions, OpinionOptions, Party, ResponseOptions, record_id_of,
        },
    },
    transaction::DealRole,
};

use super::{
    super::{drive_until, record_calls::Calls},
    run, run_owed,
};
use crate::app::{
    SETTINGS, SETTINGS_KEY, backup,
    evidence::{publishers, receipts},
    reputation_client::sends::{self, SendKind, SendRow},
};

const HOME: &str = "did:key:zHome";
const AUTHOR_NODE: &str = "did:key:zAuthorNode";
const DAY: u64 = 86_400;

/// What the home exchange answers to the next write.
enum Answer {
    Receipt,
    /// A receipt for this record, whatever the sender asked about.
    ReceiptFor(String),
    Error(i64, &'static str, Value),
    Fails,
    Raw(String),
    /// A good receipt with this many spaces after it.
    Padded(usize),
}

#[derive(Clone)]
struct Home {
    owner: Party,
    /// Queued answers. When none is left, the answer is a receipt.
    answers: Arc<Mutex<VecDeque<Answer>>>,
    /// The method of each call, in order.
    calls: Arc<Mutex<Vec<String>>>,
    /// Signs the receipts in place of the owner that `exchange.info` names.
    receipt_signer: Arc<Mutex<Option<Party>>>,
    subject_did: String,
    agreement: String,
}

impl Home {
    fn receipt(&self, record_id: &str) -> String {
        let payload = ExchangeReceiptPayload {
            record_id: record_id.to_string(),
            subject_did: self.subject_did.clone(),
            agreement: self.agreement.clone(),
            received_at_secs: clock::now_secs(),
            exchange: HOME.to_string(),
        };
        let signer = self.receipt_signer.lock().unwrap().clone();
        signer.as_ref().unwrap_or(&self.owner).sign(
            RECORD_EXCHANGE_RECEIPT,
            EXCHANGE_RECEIPT_VERSION,
            &self.subject_did,
            serde_json::to_value(payload).unwrap(),
        )
    }

    fn answer(&self, params: &str) -> Result<String, ProxyError> {
        let params: Value = serde_json::from_str(params).unwrap();
        let sent = record_id_of(params["envelope"].as_str().unwrap());
        let next = self.answers.lock().unwrap().pop_front().unwrap_or(Answer::Receipt);
        match next {
            Answer::Receipt => Ok(json!({ "receipt": self.receipt(&sent) }).to_string()),
            Answer::ReceiptFor(id) => Ok(json!({ "receipt": self.receipt(&id) }).to_string()),
            Answer::Error(code, message, data) => Ok(json!({ "error": {
                "code": code, "message": message, "data": data,
            } })
            .to_string()),
            Answer::Fails => Err(ProxyError::TimedOut),
            Answer::Raw(text) => Ok(text),
            Answer::Padded(spaces) => {
                let receipt = self.receipt(&sent) + &" ".repeat(spaces);
                Ok(json!({ "receipt": receipt }).to_string())
            }
        }
    }

    fn then(&self, answer: Answer) {
        self.answers.lock().unwrap().push_back(answer);
    }

    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

struct Author {
    host: TestHost,
    home: Home,
    deal: DealFixture,
}

/// An author's node, a deal it writes about, and the exchange it sends to.
fn author() -> Author {
    author_at(HOME)
}

/// The same, with a deal that names `home_of_deal` as its exchange.
fn author_at(home_of_deal: &str) -> Author {
    let host = TestHost::default();
    host.set_service_id(AUTHOR_NODE);
    host.set_now(clock::now_secs());
    let deal = DealFixture::new(
        home_of_deal,
        &[
            (DealRole::QuoteAuthor, CommitmentKind::Fulfilment),
            (DealRole::Counterparty, CommitmentKind::Fulfilment),
        ],
    );
    let home = Home {
        owner: Party::new(),
        answers: Arc::default(),
        calls: Arc::default(),
        receipt_signer: Arc::default(),
        subject_did: deal.counterparty.did.clone(),
        agreement: deal.agreement.clone(),
    };
    let (info, issuer) = (home.clone(), home.owner.did.clone());
    host.on_call(HOME, "exchange.info", move |_| {
        info.calls.lock().unwrap().push("exchange.info".to_string());
        Ok(json!({ "issuer_did": issuer }).to_string())
    });
    let writes = [
        "exchange.publish-evidence",
        "exchange.respond",
        "exchange.withdraw",
        "exchange.write-opinion",
        "exchange.report-final",
    ];
    for method in writes {
        let home = home.clone();
        host.on_call(HOME, method, move |params| {
            home.calls.lock().unwrap().push(method.to_string());
            home.answer(&params)
        });
    }
    Author { host, home, deal }
}

impl Author {
    fn evidence(&self, seq: u32) -> String {
        let states = self.deal.all(CommitmentState::Claimed);
        let options = EvidenceOptions {
            records: vec![self.deal.snapshot(seq, &states)],
            ..EvidenceOptions::default()
        };
        self.deal.evidence(DealRole::QuoteAuthor, options)
    }

    async fn queue(&self, envelope: &str) -> ReputationSend {
        let input =
            SendReputationInput { envelope: envelope.to_string(), home_exchange: HOME.to_string() };
        sends::send_reputation(&self.host, input).await.unwrap()
    }

    async fn drive(&self) -> bool {
        let mut warnings = Vec::new();
        let deadline = clock::now_ms() as u64 + 3_000;
        let more = run(&self.host, deadline, &mut Calls::default(), &mut warnings).await;
        assert_eq!(warnings, Vec::<String>::new());
        more
    }

    async fn row(&self, envelope: &str) -> SendRow {
        sends::load(&self.host, &record_id_of(envelope)).await.unwrap().unwrap()
    }

    /// Lets the waiting row be tried again now.
    async fn make_due(&self, envelope: &str) {
        let mut row = self.row(envelope).await;
        row.next_try_secs = 0;
        sends::store(&self.host, &row).await.unwrap();
    }
}

#[tokio::test]
async fn a_send_is_accepted_when_its_receipt_checks_out() {
    let author = author();
    let envelope = author.evidence(1);
    let queued = author.queue(&envelope).await;
    assert_eq!(queued.state, SendState::Waiting);
    assert_eq!(author.queue(&envelope).await, queued, "the same record again is the kept one");

    assert!(!author.drive().await);

    assert_eq!(author.home.calls(), ["exchange.info", "exchange.publish-evidence"]);
    let row = author.row(&envelope).await;
    assert_eq!(row.state, SendState::Accepted);
    assert_eq!(row.issuer_did.as_deref(), Some(author.home.owner.did.as_str()));
    assert!(row.receipt.is_some());
    assert_eq!(row.envelope, None, "an ended send keeps no signed text");
    assert!(!row.already_withdrawn);
    assert!(author.host.events().iter().any(|e| e.kind == "exchange.job"));
}

#[tokio::test]
async fn a_busy_or_faulty_exchange_is_tried_again_with_a_longer_pause() {
    let cases = [
        (Answer::Error(-32602, "rate-limited", Value::Null), "rate-limited"),
        (Answer::Error(-32602, "rate-limited", json!({ "scope": "x" })), "rate-limited"),
        (
            Answer::Error(-32602, "retry-later", json!({ "code": "receipt-pending" })),
            "receipt-pending",
        ),
        (Answer::Error(-32603, "database is busy", Value::Null), "exchange-unreachable"),
        (Answer::Fails, "exchange-unreachable"),
        (Answer::Raw("not an answer".to_string()), "exchange-unreachable"),
    ];
    for (answer, code) in cases {
        let author = author();
        let envelope = author.evidence(1);
        author.queue(&envelope).await;
        author.home.then(answer);
        assert!(!author.drive().await, "the pause has started");

        let row = author.row(&envelope).await;
        assert_eq!(row.state, SendState::Waiting, "{code}");
        assert_eq!(row.code.as_deref(), Some(code));
        assert_eq!(row.issuer_did, None, "the next try asks who signs again");
        assert!(row.envelope.is_some());
        let pause = row.next_try_secs - clock::now_secs();
        assert!((55..=60).contains(&pause), "{pause}");

        author.make_due(&envelope).await;
        author.drive().await;
        assert_eq!(author.row(&envelope).await.state, SendState::Accepted, "{code}");
    }
}

#[tokio::test]
async fn pauses_double_up_to_six_hours() {
    let author = author();
    let envelope = author.evidence(1);
    author.queue(&envelope).await;
    let mut pauses = Vec::new();
    for _ in 0..11 {
        author.home.then(Answer::Fails);
        author.make_due(&envelope).await;
        author.drive().await;
        let row = author.row(&envelope).await;
        pauses.push(row.next_try_secs - clock::now_secs());
    }
    for (pause, expected) in
        pauses.iter().zip([60, 120, 240, 480, 960, 1_920, 3_840, 7_680, 15_360, 21_600, 21_600])
    {
        assert!(expected - pause <= 5, "{pauses:?}");
    }
}

#[tokio::test]
async fn a_send_stops_after_thirty_days() {
    let author = author();
    let envelope = author.evidence(1);
    author.queue(&envelope).await;
    let mut row = author.row(&envelope).await;
    row.queued_at_secs = clock::now_secs() - 30 * DAY;
    sends::store(&author.host, &row).await.unwrap();
    author.home.then(Answer::Error(-32602, "retry-later", json!({ "code": "receipt-pending" })));

    author.drive().await;

    let row = author.row(&envelope).await;
    assert_eq!(row.state, SendState::Stopped);
    assert_eq!(row.code.as_deref(), Some("receipt-pending"));
    assert_eq!(row.envelope, None);
}

#[tokio::test]
async fn any_other_refusal_stops_the_send() {
    let author = author();
    let envelope = author.evidence(1);
    author.queue(&envelope).await;
    let held = "a".repeat(64);
    let data = json!({ "code": "not-latest", "record_id": held });
    author.home.then(Answer::Error(-32602, "not-latest", data));

    author.drive().await;

    let ids = ReputationSendsInput { record_ids: Some(vec![record_id_of(&envelope)]) };
    let listed = sends::reputation_sends(&author.host, ids).await.unwrap().sends;
    assert_eq!(listed[0].state, SendState::Stopped);
    assert_eq!(listed[0].code.as_deref(), Some("not-latest"));
    assert_eq!(listed[0].stored_record_id, Some(held));
    assert_eq!(listed[0].receipt, None);
    assert_eq!(author.row(&envelope).await.envelope, None);
}

#[tokio::test]
async fn a_receipt_of_another_signer_stops_the_send() {
    let author = author();
    let envelope = author.evidence(1);
    author.queue(&envelope).await;
    *author.home.receipt_signer.lock().unwrap() = Some(Party::new());

    author.drive().await;

    let row = author.row(&envelope).await;
    assert_eq!(row.state, SendState::Stopped);
    assert_eq!(row.code.as_deref(), Some("receipt-not-valid"));
    assert_eq!(row.receipt, None);
}

#[tokio::test]
async fn a_receipt_for_another_record_stops_the_send() {
    let author = author();
    let envelope = author.evidence(1);
    author.queue(&envelope).await;
    author.home.then(Answer::ReceiptFor("b".repeat(64)));

    author.drive().await;

    assert_eq!(author.row(&envelope).await.code.as_deref(), Some("receipt-not-valid"));
}

#[tokio::test]
async fn a_receipt_that_names_another_deal_or_person_stops_the_send() {
    let kinds = [
        SendKind::Evidence,
        SendKind::Response,
        SendKind::Withdrawal,
        SendKind::Opinion,
        SendKind::FinalProof,
    ];
    for kind in kinds {
        for other_person in [false, true] {
            let mut author = author();
            let envelope = match kind {
                SendKind::Evidence => author.evidence(1),
                SendKind::Response => {
                    author.deal.response(DealRole::Counterparty, ResponseOptions::default())
                }
                SendKind::Withdrawal => {
                    author.deal.withdrawal(DealRole::QuoteAuthor, WithdrawalLabel::Forgiven)
                }
                SendKind::Opinion => {
                    author.deal.opinion(DealRole::QuoteAuthor, OpinionOptions::default())
                }
                SendKind::FinalProof => final_proof(&author.deal),
            };
            author.queue(&envelope).await;
            if other_person {
                author.home.subject_did = "did:key:zAnotherPerson".to_string();
            } else {
                author.home.agreement = "another-agreement".to_string();
            }
            let home = author.home.clone();
            author.host.on_call(HOME, kind.method(), move |params| home.answer(&params));

            author.drive().await;

            let row = author.row(&envelope).await;
            let case = format!("{kind:?}, another person: {other_person}");
            assert_eq!(row.code.as_deref(), Some("receipt-not-valid"), "{case}");
            assert_eq!(row.receipt, None, "{case}");
        }
    }
}

#[tokio::test]
async fn a_receipt_over_the_size_limit_stops_the_send() {
    for (spaces, state) in [(0, SendState::Accepted), (4_096, SendState::Stopped)] {
        let author = author();
        let envelope = author.evidence(1);
        author.queue(&envelope).await;
        author.home.then(Answer::Padded(spaces));

        author.drive().await;

        assert_eq!(author.row(&envelope).await.state, state, "{spaces} spaces");
    }
}

#[tokio::test]
async fn a_second_withdrawal_is_accepted_with_the_first_receipt() {
    for (other_deal, state) in [(false, SendState::Accepted), (true, SendState::Stopped)] {
        let mut author = author();
        let envelope = author.deal.withdrawal(DealRole::QuoteAuthor, WithdrawalLabel::Forgiven);
        author.queue(&envelope).await;
        if other_deal {
            author.home.agreement = "another-agreement".to_string();
            let home = author.home.clone();
            author.host.on_call(HOME, "exchange.withdraw", move |params| home.answer(&params));
        }
        author.home.then(Answer::ReceiptFor("c".repeat(64)));

        author.drive().await;

        let row = author.row(&envelope).await;
        assert_eq!(row.state, state, "another deal: {other_deal}");
        assert_eq!(row.already_withdrawn, !other_deal);
    }
}

fn final_proof(deal: &DealFixture) -> String {
    let end = deal.snapshot(2, &deal.all(CommitmentState::Fulfilled));
    deal.final_proof(DealRole::Counterparty, end)
}

#[tokio::test]
async fn an_opinion_and_a_final_proof_are_sent() {
    for proof in [false, true] {
        let author = author();
        // The receipt of a final proof names the person who signed it, who is
        // also the subject of the other records here.
        let envelope = if proof {
            final_proof(&author.deal)
        } else {
            author.deal.opinion(DealRole::QuoteAuthor, OpinionOptions::default())
        };
        let home = author.home.clone();
        let method = if proof { SendKind::FinalProof } else { SendKind::Opinion }.method();
        author.host.on_call(HOME, method, move |params| {
            home.calls.lock().unwrap().push(method.to_string());
            home.answer(&params)
        });
        author.queue(&envelope).await;

        author.drive().await;

        assert_eq!(author.row(&envelope).await.state, SendState::Accepted, "{method}");
        assert_eq!(author.home.calls(), ["exchange.info", method]);
    }
}

#[tokio::test]
async fn a_second_final_proof_is_accepted_with_the_first_receipt() {
    let author = author();
    let envelope = final_proof(&author.deal);
    let home = author.home.clone();
    author.host.on_call(HOME, "exchange.report-final", move |params| home.answer(&params));
    author.queue(&envelope).await;
    author.home.then(Answer::ReceiptFor("c".repeat(64)));

    author.drive().await;

    let row = author.row(&envelope).await;
    assert_eq!(row.state, SendState::Accepted);
    assert!(!row.already_withdrawn);
}

#[tokio::test]
async fn an_ended_send_is_kept_for_thirty_days() {
    let author = author();
    let envelope = author.evidence(1);
    author.queue(&envelope).await;
    author.drive().await;
    let mut row = author.row(&envelope).await;
    row.ended_at_secs = Some(clock::now_secs() - 29 * DAY);
    sends::store(&author.host, &row).await.unwrap();
    author.drive().await;
    assert!(sends::load(&author.host, &row.record_id).await.unwrap().is_some());

    row.ended_at_secs = Some(clock::now_secs() - 31 * DAY);
    sends::store(&author.host, &row).await.unwrap();
    author.drive().await;
    assert_eq!(sends::load(&author.host, &row.record_id).await.unwrap(), None);
}

#[tokio::test]
async fn a_node_with_no_exchange_settings_sends_from_its_drive() {
    let author = author();
    let envelope = author.evidence(1);
    author.queue(&envelope).await;

    drive_until(&author.host, clock::now_ms() as u64 + 3_000).await.unwrap();

    assert_eq!(author.row(&envelope).await.state, SendState::Accepted);
}

#[tokio::test]
async fn a_send_that_got_no_time_goes_first_in_the_next_drive() {
    let author = author();
    let envelope = author.evidence(1);
    author.queue(&envelope).await;
    let mut warnings = Vec::new();
    let short = clock::now_ms() as u64 + 1_000;
    let more = run(&author.host, short, &mut Calls::default(), &mut warnings).await;
    assert!(more);
    assert_eq!(author.home.calls(), Vec::<String>::new());

    let now = clock::now_ms() as u64;
    assert_eq!(run_owed(&author.host, now + 3_000, &mut warnings).await, 1);
    assert_eq!(author.home.calls(), ["exchange.info"]);
    // Nothing is owed any more, so a drive with no call to spare asks for none.
    assert_eq!(run_owed(&author.host, now + 3_000, &mut warnings).await, 0);
    assert_eq!(warnings, Vec::<String>::new());

    assert!(!author.drive().await);
    assert_eq!(author.row(&envelope).await.state, SendState::Accepted);
}

#[tokio::test]
async fn one_drive_makes_two_calls_at_most() {
    let author = author();
    let envelopes = [author.evidence(1), author.evidence(2)];
    for envelope in &envelopes {
        author.queue(envelope).await;
    }

    assert!(author.drive().await, "one send still waits");
    assert_eq!(author.home.calls().len(), 2);
    assert!(!author.drive().await);
    assert_eq!(author.home.calls().len(), 4);
}

#[tokio::test]
async fn an_exchange_on_this_node_is_asked_in_process() {
    let author = author_at(AUTHOR_NODE);
    let owner = Party::new();
    owner.install_on(&author.host);
    let settings = json!({
        "name": "Guild",
        "retention_secs": 2_592_000,
        "policy": { "mode": "open" },
    });
    author.host.set_storage_row(SETTINGS, SETTINGS_KEY, &settings);
    publishers::note(&author.host, &author.deal.author.did, clock::now_secs()).await;
    let envelope = author.evidence(1);
    let input =
        SendReputationInput { envelope: envelope.clone(), home_exchange: AUTHOR_NODE.to_string() };
    sends::send_reputation(&author.host, input).await.unwrap();

    author.drive().await;
    let row = author.row(&envelope).await;
    assert_eq!(row.code.as_deref(), Some("receipt-pending"), "{row:?}");

    let mut warnings = Vec::new();
    receipts::sign_pending(&author.host, u64::MAX, &mut warnings).await;
    author.make_due(&envelope).await;
    author.drive().await;

    let row = author.row(&envelope).await;
    assert_eq!(row.state, SendState::Accepted, "{row:?}");
    assert_eq!(author.home.calls(), Vec::<String>::new());
}

#[tokio::test]
async fn an_export_of_the_exchange_holds_no_send() {
    let author = author();
    let envelope = author.evidence(1);
    author.queue(&envelope).await;
    // The export is signed in the owner's name.
    Party::new().install_on(&author.host);

    let bundle = backup::export(&author.host, NoParams {}).await.unwrap();

    let text = serde_json::to_string(&bundle.sections).unwrap();
    assert!(!text.contains(&record_id_of(&envelope)), "{text}");
}
