//! When a node asks about its ended deals, and which of them it asks first.

use std::{
    mem,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use serde_json::json;
use syneroym_app_host::types::proxy::ProxyError;
use syneroym_roym_core::{
    clock,
    deal::{CommitmentKind, transition::CommitmentState},
    method::exchange::{
        opinions::{
            DealToWatch, DealWatch, OpinionStanding, OpinionStateOutput, WatchDealsInput,
            WindowSetBy,
        },
        reputation::SendReputationInput,
    },
    reputation::windows::{OPINION_CAP_SECS, OpinionState},
    testing::{
        TestHost,
        deal::{DealFixture, EvidenceOptions, Party},
    },
    transaction::DealRole,
};

use super::super::drive_until;
use crate::app::reputation_client::{
    sends,
    watches::{self, WatchRow},
};

const HOME: &str = "did:key:zHome";
const DAY: u64 = 86_400;

struct Node {
    host: TestHost,
    /// The method of each call, in order.
    calls: Arc<Mutex<Vec<String>>>,
    /// How long the exchange takes to answer a question.
    slow: Arc<Mutex<Duration>>,
    /// Whether the exchange can be reached.
    off: Arc<Mutex<bool>>,
}

fn node_of(owner: &Party) -> Node {
    let host = TestHost::default();
    host.set_service_id("did:key:zAsker");
    host.set_now(clock::now_secs());
    owner.install_on(&host);
    let node = Node { host, calls: Arc::default(), slow: Arc::default(), off: Arc::default() };
    let (calls, slow, off) = (node.calls.clone(), node.slow.clone(), node.off.clone());
    node.host.on_call(HOME, "exchange.opinion-state", move |_| {
        calls.lock().unwrap().push("question".to_string());
        thread::sleep(*slow.lock().unwrap());
        if *off.lock().unwrap() {
            return Err(ProxyError::TimedOut);
        }
        let answer = OpinionStateOutput::bare(OpinionState::Unknown);
        Ok(serde_json::to_string(&answer).unwrap())
    });
    let calls = node.calls.clone();
    node.host.on_call(HOME, "exchange.info", move |_| {
        calls.lock().unwrap().push("send".to_string());
        Ok(json!({ "issuer_did": "did:key:zOwner" }).to_string())
    });
    let calls = node.calls.clone();
    node.host.on_call(HOME, "exchange.publish-evidence", move |_| {
        calls.lock().unwrap().push("write".to_string());
        Err(ProxyError::TimedOut)
    });
    node
}

fn node() -> Node {
    node_of(&Party::new())
}

impl Node {
    async fn watch(&self, agreement: &str, formed_at_secs: u64) -> DealWatch {
        let deal = DealToWatch {
            agreement: agreement.to_string(),
            home_exchange: HOME.to_string(),
            formed_at_secs,
        };
        let input = WatchDealsInput { deals: vec![deal] };
        watches::watch_deals(&self.host, input).await.unwrap().watches.remove(0)
    }

    /// A watch whose question was due this long ago.
    async fn due_since(&self, agreement: &str, ago: u64) {
        self.watch(agreement, clock::now_secs()).await;
        let mut row = self.row(agreement).await;
        row.watch.next_ask_at_secs = Some(clock::now_secs() - ago);
        watches::store(&self.host, &row).await.unwrap();
    }

    async fn row(&self, agreement: &str) -> WatchRow {
        watches::load(&self.host, agreement).await.unwrap().unwrap()
    }

    async fn queue_send(&self) {
        let deal = DealFixture::new(HOME, &[(DealRole::QuoteAuthor, CommitmentKind::Fulfilment)]);
        let states = deal.all(CommitmentState::Claimed);
        let options =
            EvidenceOptions { records: vec![deal.snapshot(1, &states)], ..Default::default() };
        let envelope = deal.evidence(DealRole::QuoteAuthor, options);
        let input = SendReputationInput { envelope, home_exchange: HOME.to_string() };
        sends::send_reputation(&self.host, input).await.unwrap();
    }

    async fn drive_for(&self, millis: u64) {
        let out = drive_until(&self.host, clock::now_ms() as u64 + millis).await.unwrap();
        assert_eq!(out.warnings, Vec::<String>::new());
    }

    async fn drive(&self) {
        self.drive_for(3_000).await;
    }

    fn calls(&self) -> Vec<String> {
        mem::take(&mut *self.calls.lock().unwrap())
    }
}

fn answer(window_set_by: WindowSetBy, window_ends_at_secs: u64) -> OpinionStanding {
    let mut output = OpinionStateOutput::bare(OpinionState::Sealed);
    output.window_set_by = Some(window_set_by);
    output.window_ends_at_secs = Some(window_ends_at_secs);
    OpinionStanding::from(&output)
}

#[tokio::test]
async fn a_new_watch_is_first_asked_within_a_day_at_a_time_of_its_own() {
    let now = clock::now_secs();
    let first = node().watch("agreement", now).await.next_ask_at_secs.unwrap();
    let other = node().watch("agreement", now).await.next_ask_at_secs.unwrap();

    assert!((now..=clock::now_secs() + DAY).contains(&first));
    assert_ne!(first, other, "the two parties of a deal ask at different times");
}

#[tokio::test]
async fn a_deal_that_is_older_than_the_cap_is_never_asked_about() {
    let node = node();

    let watch = node.watch("agreement", clock::now_secs() - OPINION_CAP_SECS).await;

    assert_eq!(watch.next_ask_at_secs, None);
    assert!(watch.ended_at_secs.is_some());
}

#[tokio::test]
async fn questions_come_daily_then_weekly_and_daily_again_after_the_final_proof() {
    let node = node();
    let now = clock::now_secs();
    node.watch("agreement", now).await;
    let mut row = node.row("agreement").await;
    let cap = now + OPINION_CAP_SECS;
    let next = |row: &WatchRow| row.watch.next_ask_at_secs.unwrap() - now;

    row.answered(&answer(WindowSetBy::Cap, cap), now);
    assert_eq!(next(&row), DAY);
    row.created_at_secs = now - 14 * DAY;
    row.answered(&answer(WindowSetBy::Cap, cap), now);
    assert_eq!(next(&row), 7 * DAY);
    row.answered(&answer(WindowSetBy::FinalProof, now + 14 * DAY), now);
    assert_eq!(next(&row), DAY);
    // The last question is at the end of the window.
    row.answered(&answer(WindowSetBy::FinalProof, now + DAY / 2), now);
    assert_eq!(next(&row), DAY / 2);
    row.answered(&answer(WindowSetBy::FinalProof, now), now);
    assert_eq!((row.watch.next_ask_at_secs, row.watch.ended_at_secs), (None, Some(now)));
}

#[tokio::test]
async fn a_question_with_no_answer_is_asked_again_in_an_hour() {
    let node = node();
    *node.off.lock().unwrap() = true;
    node.due_since("agreement", 10).await;
    let now = clock::now_secs();

    node.drive().await;

    assert_eq!(node.calls(), ["question"]);
    let next = node.row("agreement").await.watch.next_ask_at_secs.unwrap();
    assert!((now + 3_600..=clock::now_secs() + 3_600).contains(&next));
}

#[tokio::test]
async fn a_watch_whose_time_is_over_ends_with_no_call() {
    let node = node();
    node.due_since("agreement", 10).await;
    let mut row = node.row("agreement").await;
    row.formed_at_secs = clock::now_secs() - OPINION_CAP_SECS;
    watches::store(&node.host, &row).await.unwrap();

    node.drive().await;

    assert_eq!(node.calls(), Vec::<String>::new());
    assert!(node.row("agreement").await.watch.ended_at_secs.is_some());
}

#[tokio::test]
async fn a_watch_that_ended_is_removed_after_thirty_days() {
    let node = node();
    node.watch("agreement", clock::now_secs()).await;
    let mut row = node.row("agreement").await;
    row.end(clock::now_secs() - 31 * DAY);
    watches::store(&node.host, &row).await.unwrap();

    node.drive().await;

    assert!(watches::load(&node.host, "agreement").await.unwrap().is_none());
}

#[tokio::test]
async fn two_watches_are_asked_in_one_run_and_the_oldest_go_first() {
    let node = node();
    for (agreement, ago) in [("newest", 10), ("oldest", 300), ("middle", 200)] {
        node.due_since(agreement, ago).await;
    }

    node.drive().await;

    assert_eq!(node.calls(), ["question", "question"]);
    for agreement in ["oldest", "middle"] {
        assert!(node.row(agreement).await.watch.asked_at_secs.is_some(), "{agreement}");
    }
    assert_eq!(node.row("newest").await.watch.asked_at_secs, None);

    node.drive().await;

    assert_eq!(node.calls(), ["question"], "each one gets its turn");
}

#[tokio::test]
async fn sends_that_are_always_due_do_not_stop_a_late_question() {
    let node = node();
    node.due_since("agreement", 2 * DAY).await;
    node.queue_send().await;
    node.queue_send().await;

    node.drive().await;

    let calls = node.calls();
    assert_eq!(calls.first().map(String::as_str), Some("question"), "{calls:?}");
    assert_eq!(calls.len(), 2, "{calls:?}");
}

#[tokio::test]
async fn a_late_question_and_an_owed_send_take_the_early_call_in_turn() {
    let node = node();
    node.due_since("first", 3 * DAY).await;
    node.due_since("second", 2 * DAY).await;
    node.queue_send().await;
    // Time for the early call only: the answer takes what is left.
    *node.slow.lock().unwrap() = Duration::from_millis(500);

    node.drive_for(2_500).await;
    assert_eq!(node.calls(), ["question"]);

    node.drive_for(2_500).await;
    let calls = node.calls();
    assert_eq!(calls.first().map(String::as_str), Some("send"), "{calls:?}");
}
