//! What a reader shows of an exchange's answer. The exchange here answers
//! whatever the test tells it to, with records that carry real signatures.

pub(in crate::app::reputation_client) mod opinions;
mod parts;

use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use syneroym_app_host::types::proxy::ProxyError;
use syneroym_roym_core::{
    clock,
    deal::{CommitmentKind, transition::CommitmentState},
    envelope::Response,
    membership::{
        MEMBERSHIP_CREDENTIAL_VERSION, MembershipCredentialPayload, MembershipEvidence,
        MembershipLabel, MembershipPair, MembershipScope, MembershipVerdict,
    },
    method::exchange::reputation::{
        AttachedItem, CheckState, CounterpartySet, CounterpartySetsOutput, EvidenceItem,
        EvidenceOutput, EvidenceTotals, ReadCounterpartySetsInput, ReadEvidenceInput,
        ReadEvidenceOutput,
    },
    record::{RECORD_MEMBERSHIP_CREDENTIAL, RecordDraft},
    reputation::records::WithdrawalLabel,
    testing::{
        TestHost,
        deal::{DealFixture, EvidenceOptions, Party, ResponseOptions, record_id_of},
    },
    transaction::DealRole,
};

use super::{read_counterparty_sets, read_evidence};
use crate::app::TRUSTED_AUTHORITIES;

const HOME: &str = "did:key:zHome";

struct Reader {
    host: TestHost,
    /// What the exchange answers next.
    answer: Arc<Mutex<Value>>,
}

impl Reader {
    fn new() -> Self {
        let host = TestHost::default();
        host.set_service_id("did:key:zReader");
        host.set_now(clock::now_secs());
        let answer = Arc::new(Mutex::new(Value::Null));
        for method in ["exchange.evidence", "exchange.counterparty-sets"] {
            let answer = answer.clone();
            host.on_call(HOME, method, move |_| Ok(answer.lock().unwrap().to_string()));
        }
        Self { host, answer }
    }

    fn holds(&self, records: Vec<EvidenceItem>, memberships: Vec<MembershipPair>) {
        let totals = EvidenceTotals { records: records.len() as u64, ..Default::default() };
        let page = EvidenceOutput { records, totals, memberships, ..EvidenceOutput::default() };
        *self.answer.lock().unwrap() = serde_json::to_value(page).unwrap();
    }

    fn trusts(&self, authority: &Party) {
        let row = json!({ "issuer_did": authority.did, "address": HOME, "name": "Guild" });
        self.host.set_storage_row(TRUSTED_AUTHORITIES, &authority.did, &row);
    }

    async fn read(&self, subject: &str, record_ids: Option<Vec<String>>) -> ReadEvidenceOutput {
        let input = ReadEvidenceInput {
            exchange: HOME.to_string(),
            subject_did: subject.to_string(),
            cursor: None,
            opinions_cursor: None,
            record_ids,
            hops: None,
        };
        read_evidence(&self.host, input).await.unwrap()
    }
}

fn deal_of(count: usize) -> DealFixture {
    let owed: Vec<_> = (0..count)
        .map(|i| {
            let role = if i % 2 == 0 { DealRole::QuoteAuthor } else { DealRole::Counterparty };
            (role, CommitmentKind::Fulfilment)
        })
        .collect();
    DealFixture::new(HOME, &owed)
}

/// The writer's record with a report at `seq`.
fn record(deal: &DealFixture, seq: u32) -> String {
    let states = deal.all(CommitmentState::Claimed);
    let options = EvidenceOptions {
        records: vec![deal.snapshot(seq, &states)],
        ..EvidenceOptions::default()
    };
    deal.evidence(DealRole::QuoteAuthor, options)
}

fn item(envelope: &str, publisher: &str) -> EvidenceItem {
    EvidenceItem {
        record_id: record_id_of(envelope),
        publisher_did: publisher.to_string(),
        envelope: Some(envelope.to_string()),
        received_at_secs: clock::now_secs(),
        first_received_at_secs: clock::now_secs(),
        not_received_changed_at_secs: None,
        removed_at_secs: None,
        response: None,
        withdrawal: None,
    }
}

fn attach(envelope: &str, for_record_id: &str) -> AttachedItem {
    AttachedItem {
        record_id: record_id_of(envelope),
        envelope: Some(envelope.to_string()),
        received_at_secs: clock::now_secs(),
        for_record_id: for_record_id.to_string(),
        removed_at_secs: None,
    }
}

fn credential(authority: &Party, member: &str) -> MembershipPair {
    let payload = MembershipCredentialPayload {
        synorg_name: "Guild".to_string(),
        member_did: member.to_string(),
        scope: MembershipScope { categories: vec!["gardening".to_string()], area: vec![] },
    };
    let envelope = authority.sign_draft(RecordDraft {
        version: MEMBERSHIP_CREDENTIAL_VERSION,
        record_type: RECORD_MEMBERSHIP_CREDENTIAL.to_string(),
        subject: member.to_string(),
        payload: serde_json::to_value(&payload).unwrap(),
        expires_at_secs: Some(clock::now_secs() + 86_400),
        supersedes: None,
    });
    MembershipPair {
        member_did: member.to_string(),
        issuer_did: authority.did.clone(),
        evidence: MembershipEvidence { credentials: vec![envelope], ..Default::default() },
    }
}

#[tokio::test]
async fn a_good_record_shows_its_deal_and_the_readers_own_label() {
    let reader = Reader::new();
    let deal = deal_of(2);
    let (envelope, subject) = (record(&deal, 1), deal.counterparty.did.clone());
    let (trusted, stranger) = (Party::new(), Party::new());
    reader.trusts(&trusted);
    let writer = &deal.author.did;
    reader.holds(vec![item(&envelope, writer)], vec![credential(&trusted, writer)]);

    let read = reader.read(&subject, None).await;

    let shown = &read.records[0];
    assert_eq!(shown.state, CheckState::Checked, "{shown:?}");
    assert_eq!(shown.record.as_ref().unwrap().view.deal.agreement, deal.agreement);
    assert!(matches!(
        shown.membership,
        Some(MembershipLabel::Verdict { verdict: MembershipVerdict::Valid { .. }, .. })
    ));
    reader.holds(vec![item(&envelope, writer)], vec![credential(&stranger, writer)]);
    let read = reader.read(&subject, None).await;
    assert!(matches!(read.records[0].membership, Some(MembershipLabel::UnknownAuthority { .. })));
}

#[tokio::test]
async fn a_record_that_is_not_what_the_exchange_says_fails() {
    let reader = Reader::new();
    let deal = deal_of(2);
    let envelope = record(&deal, 1);
    let writer = deal.author.did.clone();
    let subject = deal.counterparty.did.clone();
    let mut changed = item(&envelope, &writer);
    changed.envelope = Some(envelope.replace("\"agreement\":\"", "\"agreement\":\"x"));
    let someone_else = Party::new().did;
    let cases = [
        ("a changed byte", changed, subject.clone()),
        ("another publisher", item(&envelope, &someone_else), subject.clone()),
        ("another subject", item(&envelope, &writer), someone_else.clone()),
    ];
    for (what, listed, asked) in cases {
        reader.holds(vec![listed], Vec::new());
        let read = reader.read(&asked, None).await;
        let shown = &read.records[0];
        assert_eq!(shown.state, CheckState::Failed, "{what}");
        assert_eq!(shown.code.as_deref(), Some("record-refused"), "{what}");
        assert!(shown.record.is_none() && shown.membership.is_none(), "{what}");
    }
}

#[tokio::test]
async fn a_response_or_withdrawal_of_another_deal_fails_and_changes_nothing() {
    let reader = Reader::new();
    let (deal, other) = (deal_of(2), deal_of(2));
    let envelope = record(&deal, 1);
    let mut listed = item(&envelope, &deal.author.did);
    let response = other.response(DealRole::Counterparty, ResponseOptions::default());
    let withdrawal = other.withdrawal(DealRole::QuoteAuthor, WithdrawalLabel::Forgiven);
    listed.response = Some(attach(&response, &listed.record_id));
    listed.withdrawal = Some(attach(&withdrawal, &listed.record_id));
    reader.holds(vec![listed], Vec::new());

    let read = reader.read(&deal.counterparty.did, None).await;

    let shown = &read.records[0];
    assert_eq!(shown.state, CheckState::Checked, "{shown:?}");
    let response = shown.response.as_ref().unwrap();
    assert_eq!(response.state, CheckState::Failed);
    assert!(response.content.is_none());
    let withdrawal = shown.withdrawal.as_ref().unwrap();
    assert_eq!(withdrawal.state, CheckState::Failed);
    assert_eq!(withdrawal.content, None);
}

#[tokio::test]
async fn an_answer_to_an_earlier_version_still_checks_out() {
    let reader = Reader::new();
    let deal = deal_of(2);
    let (first, second) = (record(&deal, 1), record(&deal, 2));
    let response = deal.response(DealRole::Counterparty, ResponseOptions::default());
    let withdrawal = deal.withdrawal(DealRole::QuoteAuthor, WithdrawalLabel::Forgiven);
    let mut listed = item(&second, &deal.author.did);
    listed.response = Some(attach(&response, &record_id_of(&first)));
    listed.withdrawal = Some(attach(&withdrawal, &record_id_of(&first)));
    reader.holds(vec![listed], Vec::new());

    let read = reader.read(&deal.counterparty.did, None).await;

    let shown = &read.records[0];
    let response = shown.response.as_ref().unwrap();
    assert_eq!(response.state, CheckState::Checked, "{response:?}");
    assert_eq!(response.for_record_id, record_id_of(&first));
    let withdrawal = shown.withdrawal.as_ref().unwrap();
    assert_eq!(withdrawal.content, Some(WithdrawalLabel::Forgiven));
}

#[tokio::test]
async fn a_record_that_fails_takes_what_is_beside_it() {
    let reader = Reader::new();
    let deal = deal_of(2);
    let envelope = record(&deal, 1);
    let response = deal.response(DealRole::Counterparty, ResponseOptions::default());
    let mut listed = item(&envelope, &Party::new().did);
    listed.response = Some(attach(&response, &listed.record_id));
    let mut removed = item(&envelope, &deal.author.did);
    removed.envelope = None;
    removed.removed_at_secs = Some(clock::now_secs());
    removed.response = Some(attach(&response, &removed.record_id));
    reader.holds(vec![listed, removed], Vec::new());

    let read = reader.read(&deal.counterparty.did, None).await;

    let beside_failed = read.records[0].response.as_ref().unwrap();
    assert_eq!(beside_failed.state, CheckState::Failed);
    let shown = &read.records[1];
    assert_eq!(shown.state, CheckState::NotChecked);
    assert_eq!(shown.response.as_ref().unwrap().state, CheckState::NotChecked);
}

#[tokio::test]
async fn one_record_of_a_deal_and_publisher_is_shown_as_checked() {
    let reader = Reader::new();
    let deal = deal_of(2);
    let owed = [(DealRole::QuoteAuthor, CommitmentKind::Fulfilment)];
    let (author, counterparty) = (deal.author.clone(), deal.counterparty.clone());
    let another = DealFixture::between(author, counterparty, HOME, &owed, 2);
    let writer = &deal.author.did;
    let (new, old) = (item(&record(&deal, 2), writer), item(&record(&deal, 1), writer));
    let other_deal = item(&record(&another, 1), writer);
    reader.holds(vec![new.clone(), old, new, other_deal], Vec::new());

    let read = reader.read(&deal.counterparty.did, None).await;

    let states: Vec<_> = read.records.iter().map(|r| (r.state, r.code.as_deref())).collect();
    let (shown, repeated) =
        ((CheckState::Checked, None), (CheckState::Failed, Some("repeated-record")));
    assert_eq!(states, [shown, repeated, repeated, shown]);
}

#[tokio::test]
async fn only_the_named_records_are_checked() {
    let reader = Reader::new();
    let deal = deal_of(2);
    let (first, second) = (record(&deal, 1), record(&deal, 2));
    let writer = &deal.author.did;
    reader.holds(vec![item(&first, writer), item(&second, writer)], Vec::new());

    let read = reader.read(&deal.counterparty.did, Some(vec![record_id_of(&second)])).await;

    assert_eq!(read.records[0].state, CheckState::NotChecked);
    assert_eq!(read.records[1].state, CheckState::Checked);
}

#[tokio::test]
async fn checking_stops_at_the_first_record_that_does_not_fit() {
    let reader = Reader::new();
    let deal = deal_of(2);
    let writer = deal.author.did.clone();
    // Each of these lists 200 records beside its halves, so two of them leave
    // no room for a third. A record that lists too many fails once checked.
    let padded: Vec<EvidenceItem> = (0..3)
        .map(|i| {
            let options = EvidenceOptions {
                eep_records: vec![format!("{i}"); 200],
                ..EvidenceOptions::default()
            };
            item(&deal.evidence(DealRole::Counterparty, options), &deal.counterparty.did)
        })
        .collect();
    let small = item(&record(&deal, 1), &writer);
    reader.holds(padded.into_iter().chain([small]).collect(), Vec::new());

    let read = reader.read(&deal.author.did, None).await;

    let states: Vec<CheckState> = read.records.iter().map(|r| r.state).collect();
    assert_eq!(states[..2], [CheckState::Failed, CheckState::Failed], "{states:?}");
    assert_eq!(states[2..], [CheckState::NotChecked, CheckState::NotChecked], "{states:?}");
}

#[tokio::test]
async fn an_answer_that_is_too_large_or_missing_is_refused_with_a_code() {
    let reader = Reader::new();
    let code = |e: Response| e.error.unwrap().data.unwrap()["code"].as_str().unwrap().to_string();
    let input = |ids: Option<Vec<String>>| ReadEvidenceInput {
        exchange: HOME.to_string(),
        subject_did: "did:key:zSubject".to_string(),
        cursor: None,
        opinions_cursor: None,
        record_ids: ids,
        hops: None,
    };
    let many = vec!["a".to_string(); 21];
    let refused = read_evidence(&reader.host, input(Some(many))).await.unwrap_err();
    assert_eq!(code(refused), "too-many-records");

    *reader.answer.lock().unwrap() = json!({ "padding": "x".repeat(1024 * 1024) });
    let refused = read_evidence(&reader.host, input(None)).await.unwrap_err();
    assert_eq!(code(refused), "evidence-answer-too-large");

    reader.host.on_call(HOME, "exchange.evidence", |_| Err(ProxyError::TimedOut));
    let refused = read_evidence(&reader.host, input(None)).await.unwrap_err();
    assert_eq!(code(refused), "source-unreachable");
}

#[tokio::test]
async fn counterparty_sets_are_the_exchanges_word_about_the_dids_asked() {
    let reader = Reader::new();
    let many: Vec<String> = (0..101).map(|i| format!("did:key:z{i}")).collect();
    let set = |did: &str, counterparties: Vec<String>| CounterpartySet {
        did: did.to_string(),
        counterparties,
        total: 101,
        truncated: false,
    };
    let answer = CounterpartySetsOutput {
        sets: vec![set("did:key:zAsked", many), set("did:key:zOther", Vec::new())],
    };
    *reader.answer.lock().unwrap() = serde_json::to_value(answer).unwrap();
    let input = ReadCounterpartySetsInput {
        exchange: HOME.to_string(),
        dids: vec!["did:key:zAsked".to_string()],
    };

    let read = read_counterparty_sets(&reader.host, input).await.unwrap();

    assert_eq!(read.source, "exchange-statement");
    assert_eq!(read.sets.len(), 1);
    assert_eq!(read.sets[0].counterparties.len(), 100);
    assert!(read.sets[0].truncated);
}
