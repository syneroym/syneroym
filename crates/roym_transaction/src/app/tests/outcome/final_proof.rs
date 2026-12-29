//! Which ended deals this node watches, and when it signs that the work of one
//! of them ended.

use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
};

use serde_json::json;
use syneroym_roym_core::{
    clock,
    deal::transition::CommitmentState,
    method::exchange::opinions::{DealWatch, DealWatchesOutput, WatchDealsInput},
    paging,
    progress::AgreementState,
    reputation::{records::FinalProofPayload, windows::OPINION_CAP_SECS},
    testing::deal::{DealFixture, Party},
    transaction::DealRole,
};

use super::{DONE, Rig};
use crate::app::{
    AGREEMENTS, AgreementRow, OUTCOMES, get_row,
    outcome_ops::{
        self, OutcomeStatusInput, final_proof,
        state::{OutcomeKind, OutcomeRow, OutcomeState, row_id},
    },
    put_row,
};

/// What the exchange service says about every deal it is handed.
#[derive(Debug, Clone, Copy, Default)]
struct Says {
    wanted: bool,
    over: bool,
}

struct Watching {
    rig: Rig,
    says: Arc<Mutex<Says>>,
    /// The agreements of each call.
    asked: Arc<Mutex<Vec<Vec<String>>>>,
    cursor: usize,
}

fn answer_watch_calls(rig: Rig) -> Watching {
    let says: Arc<Mutex<Says>> = Arc::default();
    let asked: Arc<Mutex<Vec<Vec<String>>>> = Arc::default();
    let (held, seen) = (Arc::clone(&says), Arc::clone(&asked));
    rig.fix.host.on_call("exchange", "exchange.watch-deals", move |params| {
        let input: WatchDealsInput = serde_json::from_str(&params).unwrap();
        seen.lock().unwrap().push(input.deals.iter().map(|d| d.agreement.clone()).collect());
        let says = *held.lock().unwrap();
        let watches = input
            .deals
            .into_iter()
            .map(|deal| DealWatch {
                agreement: deal.agreement,
                home_exchange: deal.home_exchange,
                final_proof_wanted: says.wanted,
                standing: None,
                asked_at_secs: None,
                next_ask_at_secs: (!says.over).then(clock::now_secs),
                ended_at_secs: says.over.then(clock::now_secs),
            })
            .collect();
        Ok(json!({ "result": DealWatchesOutput { watches } }).to_string())
    });
    Watching { rig, says, asked, cursor: 0 }
}

/// A node with one deal whose work ended.
async fn watching() -> Watching {
    let rig = Rig::new(DealRole::Counterparty, &[(DealRole::QuoteAuthor, DONE)]).await;
    end(&rig).await;
    answer_watch_calls(rig)
}

/// The report that the work ended, and the state that follows from it.
async fn end(rig: &Rig) {
    rig.snapshot().await;
    close(rig).await;
}

async fn close(rig: &Rig) {
    let mut row: AgreementRow = held_agreement(rig, &rig.deal.agreement).await;
    row.state = Some(AgreementState::Closed);
    put_row(&rig.fix.host, AGREEMENTS, &rig.deal.agreement, &row).await.unwrap();
}

async fn held_agreement(rig: &Rig, agreement: &str) -> AgreementRow {
    get_row(&rig.fix.host, AGREEMENTS, agreement).await.unwrap().expect("an agreement")
}

impl Watching {
    async fn run(&mut self) {
        let agreements: Vec<AgreementRow> =
            paging::query_all(&self.rig.fix.host, AGREEMENTS, None).await.unwrap();
        let mut warnings = Vec::new();
        let (host, now) = (&self.rig.fix.host, clock::now_secs());
        final_proof::watch(host, &agreements, &mut self.cursor, now, &mut warnings).await;
        assert_eq!(warnings, Vec::<String>::new());
    }

    async fn proof_of(&self, agreement: &str) -> Option<OutcomeRow> {
        let id = row_id(agreement, OutcomeKind::FinalProof);
        get_row(&self.rig.fix.host, OUTCOMES, &id).await.unwrap()
    }

    fn calls(&self) -> Vec<Vec<String>> {
        std::mem::take(&mut *self.asked.lock().unwrap())
    }
}

#[tokio::test]
async fn an_ended_deal_is_watched_and_signed_when_the_other_party_needs_it() {
    let mut node = watching().await;
    let agreement = node.rig.deal.agreement.clone();

    node.run().await;

    assert_eq!(node.calls(), [[agreement.clone()]]);
    let row = node.proof_of(&agreement).await.expect("a row");
    assert_eq!((row.state, row.envelope), (OutcomeState::Watching, None));
    assert!(node.rig.sent.lock().unwrap().is_empty(), "nothing asked for it yet");

    node.says.lock().unwrap().wanted = true;
    node.run().await;

    let row = node.proof_of(&agreement).await.expect("a row");
    assert_eq!(row.state, OutcomeState::Waiting);
    let payload: FinalProofPayload = node.rig.last_payload();
    assert_eq!(payload.agreement, agreement);
    assert_eq!(payload.home_exchange, node.rig.deal.home_exchange);
    assert_eq!(payload.presentation.records.len(), 3);
    node.calls();
    node.run().await;
    assert!(node.calls().is_empty(), "a signed proof is not watched any more");
}

#[tokio::test]
async fn a_final_proof_shows_in_the_outcome_only_once_it_is_signed() {
    let mut node = watching().await;
    let input = OutcomeStatusInput { agreement: node.rig.deal.agreement.clone() };
    node.run().await;
    let before = outcome_ops::outcome(&node.rig.fix.host, input.clone()).await.unwrap();
    node.says.lock().unwrap().wanted = true;

    node.run().await;

    let after = outcome_ops::outcome(&node.rig.fix.host, input).await.unwrap();
    assert!(before.records.is_empty());
    assert_eq!(after.records[0].kind, OutcomeKind::FinalProof);
}

#[tokio::test]
async fn a_deal_that_did_not_end_or_names_no_exchange_gets_no_row() {
    let owed = [(DealRole::QuoteAuthor, DONE)];
    // Closed with no report, and a report on a deal that is still open.
    for (reported, closed) in [(false, true), (true, false)] {
        let rig = Rig::new(DealRole::Counterparty, &owed).await;
        if reported {
            rig.snapshot().await;
        }
        if closed {
            close(&rig).await;
        }
        let mut node = answer_watch_calls(rig);

        node.run().await;

        assert!(node.calls().is_empty());
        assert!(node.proof_of(&node.rig.deal.agreement).await.is_none());
    }
    let rig = Rig::at(DealRole::Counterparty, &owed, false).await;
    end(&rig).await;
    let mut node = answer_watch_calls(rig);
    node.run().await;
    assert!(node.calls().is_empty());
}

type AgreementChange = fn(&mut AgreementRow);

#[tokio::test]
async fn a_deal_with_nothing_to_prove_costs_no_signature_check() {
    let past_the_cap = |held: &mut AgreementRow| {
        let halves = [&mut held.quote_author, &mut held.counterparty];
        for half in halves.into_iter().flatten() {
            half.issued_at_secs = clock::now_secs() - OPINION_CAP_SECS - 1;
        }
    };
    // Past the latest time with a complete report, and in time with one that
    // is not complete.
    let cases: [(CommitmentState, AgreementChange); 2] =
        [(CommitmentState::Fulfilled, past_the_cap), (CommitmentState::Claimed, |_| {})];
    for (state, change) in cases {
        let rig = Rig::new(DealRole::Counterparty, &[(DealRole::QuoteAuthor, DONE)]).await;
        rig.snapshot_of(&rig.deal.all(state)).await;
        close(&rig).await;
        let mut held = held_agreement(&rig, &rig.deal.agreement).await;
        // A check of these halves would fail, and give a warning.
        for half in [&mut held.quote_author, &mut held.counterparty].into_iter().flatten() {
            half.envelope = "not a signed record".to_string();
        }
        change(&mut held);
        put_row(&rig.fix.host, AGREEMENTS, &rig.deal.agreement, &held).await.unwrap();
        let mut node = answer_watch_calls(rig);

        node.run().await;

        assert!(node.calls().is_empty(), "{state:?}");
        assert!(node.proof_of(&node.rig.deal.agreement).await.is_none(), "{state:?}");
    }
}

#[tokio::test]
async fn a_watch_that_ended_with_nothing_wanted_is_closed() {
    let mut node = watching().await;
    node.says.lock().unwrap().over = true;
    node.run().await;
    node.calls();

    node.run().await;

    assert!(node.calls().is_empty());
    let row = node.proof_of(&node.rig.deal.agreement).await.expect("a row");
    assert_eq!(row.code.as_deref(), Some("watch-ended"));
}

#[tokio::test]
async fn one_run_signs_at_most_five() {
    let mut node = watching().await;
    let mine = node.rig.deal.party(DealRole::Counterparty).clone();
    for _ in 0..6 {
        let mut terms = None;
        let exchange = node.rig.deal.home_exchange.clone();
        let owed = [(DealRole::QuoteAuthor, DONE)];
        node.rig.deal =
            DealFixture::with_terms(Party::new(), mine.clone(), &exchange, &owed, 1, |t| {
                terms = Some(t.clone());
            });
        node.rig.hold_agreement(terms.unwrap()).await;
        end(&node.rig).await;
    }
    node.says.lock().unwrap().wanted = true;

    node.run().await;
    assert_eq!(node.rig.sent.lock().unwrap().len(), 5);

    node.run().await;
    assert_eq!(node.rig.sent.lock().unwrap().len(), 7);
}

#[tokio::test]
async fn more_ended_deals_than_one_run_takes_all_get_their_turn() {
    let rig = Rig::new(DealRole::Counterparty, &[(DealRole::QuoteAuthor, DONE)]).await;
    close(&rig).await;
    let held = held_agreement(&rig, &rig.deal.agreement).await;
    let mut node = answer_watch_calls(rig);
    // Each has its row already, so no report is read for it.
    for n in 0..150 {
        let mut next = held.clone();
        next.quote_record_id = format!("deal-{n:03}");
        put_row(&node.rig.fix.host, AGREEMENTS, &next.quote_record_id, &next).await.unwrap();
        let row = OutcomeRow {
            agreement: next.quote_record_id.clone(),
            kind: OutcomeKind::FinalProof,
            record_id: String::new(),
            home_exchange: Some(node.rig.deal.home_exchange.clone()),
            state: OutcomeState::Watching,
            code: None,
            envelope: None,
            receipt: None,
            issuer_did: None,
            stored_record_id: None,
            already_withdrawn: false,
            latest_record_id: None,
            updated_at_secs: 1,
            words: None,
            new_words: None,
        };
        let id = row_id(&row.agreement, row.kind);
        put_row(&node.rig.fix.host, OUTCOMES, &id, &row).await.unwrap();
    }

    node.run().await;
    node.run().await;

    // The deal of the fixture has no report, so it takes a place in one of
    // the two runs and is not handed on.
    let calls = node.calls();
    assert_eq!(calls.len(), 2);
    assert!(calls.iter().all(|deals| (99..=100).contains(&deals.len())), "{calls:?}");
    let seen: HashSet<&String> = calls.iter().flatten().collect();
    assert_eq!(seen.len(), 150);
}
