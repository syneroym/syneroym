//! The parts of friend exchanges: each is checked against its own source, and
//! the question that asks for them is made once.

use serde_json::{Value, json};
use syneroym_app_host::types::proxy::{CallOptions, ProxyError};
use syneroym_roym_core::{
    deal::CommitmentKind,
    envelope::Response,
    membership::{MembershipLabel, MembershipVerdict},
    method::exchange::{
        friends::PartOutcome,
        opinions::OpinionItem,
        reputation::{
            CheckState, EvidenceItem, EvidenceOutput, EvidencePart, EvidenceTotals,
            ReadEvidenceInput, ReadEvidenceItem, ReadEvidenceOutput,
        },
    },
    testing::deal::{DealFixture, EvidenceOptions, Party},
    transaction::DealRole,
};

use super::{HOME, Reader, credential, item, record};
use crate::app::reputation_client::read::read_evidence;

fn part(source: &str, records: Vec<EvidenceItem>) -> EvidencePart {
    let totals = EvidenceTotals { records: records.len() as u64, ..Default::default() };
    EvidencePart {
        source: source.to_string(),
        outcome: PartOutcome::Ok,
        records,
        totals: Some(totals),
        memberships: Vec::new(),
        memberships_left_out: Vec::new(),
        opinions: Vec::new(),
        opinion_totals: None,
        truncated: false,
    }
}

/// A record of a deal whose home exchange is `home`, between these two people.
fn record_at(home: &str, author: &Party, other: &Party) -> String {
    let owed = [(DealRole::QuoteAuthor, CommitmentKind::Fulfilment)];
    let deal = DealFixture::between(author.clone(), other.clone(), home, &owed, 1);
    record(&deal, 1)
}

fn asked(subject: &str, hops: Option<u8>) -> ReadEvidenceInput {
    ReadEvidenceInput {
        exchange: HOME.to_string(),
        subject_did: subject.to_string(),
        hops,
        ..ReadEvidenceInput::default()
    }
}

fn answers(reader: &Reader, page: &EvidenceOutput) {
    *reader.answer.lock().unwrap() = serde_json::to_value(page).unwrap();
}

async fn read(reader: &Reader, subject: &str) -> ReadEvidenceOutput {
    read_evidence(&reader.host, asked(subject, Some(1))).await.unwrap()
}

fn code(response: Response) -> String {
    response.error.unwrap().data.unwrap()["code"].as_str().unwrap().to_string()
}

fn states(records: &[ReadEvidenceItem]) -> Vec<CheckState> {
    records.iter().map(|record| record.state).collect()
}

#[tokio::test]
async fn a_part_is_checked_against_its_own_source() {
    let reader = Reader::new();
    let (bob, author, other) = (Party::new(), Party::new(), Party::new());
    let theirs = record_at(&bob.did, &author, &other);
    let elsewhere = record_at(HOME, &Party::new(), &other);
    let records = vec![item(&theirs, &author.did), item(&elsewhere, &author.did)];
    let page = EvidenceOutput { parts: vec![part(&bob.did, records)], ..Default::default() };
    answers(&reader, &page);

    let answer = read(&reader, &other.did).await;

    let part = &answer.parts[0];
    assert_eq!(part.source, bob.did);
    assert_eq!(states(&part.records), [CheckState::Checked, CheckState::Failed]);
    assert_eq!(part.totals.map(|totals| totals.records), Some(2));
    assert_eq!(answer.totals.records, 0, "a friend's total is never added");
}

#[tokio::test]
async fn a_label_comes_from_the_pairs_of_the_parts_source() {
    let reader = Reader::new();
    let (bob, author, other, authority) = (Party::new(), Party::new(), Party::new(), Party::new());
    reader.trusts(&authority);
    let own = record_at(HOME, &author, &other);
    let theirs = record_at(&bob.did, &author, &other);
    let mut with_pairs = part(&bob.did, vec![item(&theirs, &author.did)]);
    let page = EvidenceOutput {
        records: vec![item(&own, &author.did)],
        memberships: vec![credential(&authority, &author.did)],
        parts: vec![with_pairs.clone()],
        ..Default::default()
    };
    answers(&reader, &page);
    let without = read(&reader, &other.did).await;
    with_pairs.memberships = vec![credential(&authority, &author.did)];
    answers(&reader, &EvidenceOutput { parts: vec![with_pairs], ..page });
    let with = read(&reader, &other.did).await;

    let valid = |label: &Option<MembershipLabel>| {
        matches!(
            label,
            Some(MembershipLabel::Verdict { verdict: MembershipVerdict::Valid { .. }, .. })
        )
    };
    assert!(valid(&without.records[0].membership));
    assert!(!valid(&without.parts[0].records[0].membership), "the own page's pairs do not count");
    assert!(valid(&with.parts[0].records[0].membership));
}

#[tokio::test]
async fn a_person_whose_membership_a_part_left_out_gets_no_label() {
    let reader = Reader::new();
    let (bob, author, other) = (Party::new(), Party::new(), Party::new());
    let theirs = record_at(&bob.did, &author, &other);
    let whole = part(&bob.did, vec![item(&theirs, &author.did)]);
    let left_out = EvidencePart { memberships_left_out: vec![author.did.clone()], ..whole.clone() };
    let mut labels = Vec::new();
    for part in [whole, left_out] {
        answers(&reader, &EvidenceOutput { parts: vec![part], ..Default::default() });

        let answer = read(&reader, &other.did).await;

        let record = &answer.parts[0].records[0];
        assert_eq!(record.state, CheckState::Checked);
        labels.push(record.membership.is_some());
    }
    assert_eq!(labels, [true, false]);
}

#[tokio::test]
async fn the_parts_share_the_checks_of_one_call() {
    let reader = Reader::new();
    let (author, other) = (Party::new(), Party::new());
    let sources: Vec<Party> = (0..4).map(|_| Party::new()).collect();
    // Each of the first three lists 200 records beside its halves, so two of
    // them leave no room for a third, nor for what comes after it.
    let parts = sources
        .iter()
        .enumerate()
        .map(|(n, source)| {
            let owed = [(DealRole::QuoteAuthor, CommitmentKind::Fulfilment)];
            let deal = DealFixture::between(author.clone(), other.clone(), &source.did, &owed, 1);
            let envelope = if n < 3 {
                let options = EvidenceOptions {
                    eep_records: vec![format!("{n}"); 200],
                    ..EvidenceOptions::default()
                };
                deal.evidence(DealRole::QuoteAuthor, options)
            } else {
                record(&deal, 1)
            };
            part(&source.did, vec![item(&envelope, &author.did)])
        })
        .collect();
    answers(&reader, &EvidenceOutput { parts, ..Default::default() });

    let answer = read(&reader, &other.did).await;

    let all: Vec<CheckState> = answer.parts.iter().flat_map(|part| states(&part.records)).collect();
    let (checked, not_checked) = (CheckState::Failed, CheckState::NotChecked);
    assert_eq!(all, [checked, checked, not_checked, not_checked]);
}

#[tokio::test]
async fn parts_that_no_exchange_sends_are_refused() {
    let reader = Reader::new();
    let bob = Party::new().did;
    let five: Vec<EvidencePart> = (0..5).map(|_| part(&Party::new().did, Vec::new())).collect();
    let listed = item(&record_at(&bob, &Party::new(), &Party::new()), &bob);
    let many_records = part(&bob, vec![listed; 51]);
    let opinion: OpinionItem = serde_json::from_value(json!({
        "record_id": "o", "author_did": bob, "received_at_secs": 1, "first_received_at_secs": 1,
    }))
    .unwrap();
    let many_opinions = EvidencePart { opinions: vec![opinion; 51], ..part(&bob, Vec::new()) };
    let cases = [
        (five, "evidence-answer-too-large"),
        (vec![many_records], "evidence-answer-too-large"),
        (vec![many_opinions], "evidence-answer-too-large"),
        (vec![part(&bob, Vec::new()), part(&bob, Vec::new())], "evidence-parts-refused"),
        (vec![part(HOME, Vec::new())], "evidence-parts-refused"),
        (vec![part("bob", Vec::new())], "evidence-parts-refused"),
    ];
    for (parts, expected) in cases {
        answers(&reader, &EvidenceOutput { parts, ..Default::default() });

        let refused =
            read_evidence(&reader.host, asked("did:key:zSubject", Some(1))).await.unwrap_err();

        assert_eq!(code(refused), expected);
    }
}

#[tokio::test]
async fn friends_are_asked_only_for_a_whole_first_page() {
    let reader = Reader::new();
    let cases = [
        ReadEvidenceInput { cursor: Some("a".to_string()), ..asked("did:key:zS", Some(1)) },
        ReadEvidenceInput {
            opinions_cursor: Some("a".to_string()),
            ..asked("did:key:zS", Some(1))
        },
        ReadEvidenceInput { record_ids: Some(Vec::new()), ..asked("did:key:zS", Some(1)) },
        asked("did:key:zS", Some(2)),
    ];
    for input in cases {
        let refused = read_evidence(&reader.host, input).await.unwrap_err();

        assert_eq!(code(refused), "hops-not-allowed");
    }
}

/// The options and params of each question that this node asked.
fn questions(reader: &Reader) -> Vec<(CallOptions, Value)> {
    let calls = reader.host.call_log().into_iter().flat_map(|logged| logged.calls);
    calls
        .map(|call| {
            let args: Vec<String> = serde_json::from_str(&call.params).unwrap();
            let request: Value = serde_json::from_str(&args[0]).unwrap();
            (call.options.unwrap(), request["params"].clone())
        })
        .collect()
}

#[tokio::test]
async fn a_question_is_asked_once_and_waits_longer_when_friends_are_asked() {
    for (hops, timeout_ms, budget) in
        [(Some(1), 2_400, json!(2_400)), (Some(0), 2_000, Value::Null), (None, 2_000, Value::Null)]
    {
        let reader = Reader::new();
        reader.host.on_call(HOME, "exchange.evidence", |_| Err(ProxyError::TimedOut));

        let refused = read_evidence(&reader.host, asked("did:key:zS", hops)).await.unwrap_err();

        assert_eq!(code(refused), "source-unreachable");
        let asked = questions(&reader);
        assert_eq!(asked.len(), 1);
        let (options, params) = &asked[0];
        assert!(!options.idempotent && options.idempotency_key.is_none());
        assert_eq!(options.timeout_ms, Some(timeout_ms), "{hops:?}");
        assert_eq!(params["budget_ms"], budget, "{hops:?}");
    }
}
