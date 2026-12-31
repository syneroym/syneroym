//! What a reader shows of the opinions in an exchange's answer.

use std::sync::{Arc, Mutex};

use serde_json::json;
use syneroym_roym_core::{
    clock,
    deal::{CommitmentKind, ExtensionRef},
    membership::MembershipPair,
    method::exchange::{
        opinions::{EarlierOpinion, OpinionItem, ReadOpinionItem},
        reputation::{CheckState, EvidenceOutput, ReadEvidenceInput},
    },
    reputation::{records::WithdrawalLabel, windows::WritingLabel},
    testing::deal::{DealFixture, OpinionOptions, Party, ResponseOptions, record_id_of},
    transaction::DealRole,
};

use super::{super::read_evidence, HOME, Reader, attach, credential, deal_of};

const DAY: u64 = 86_400;

/// A membership pair of one credential that `authority` gave to `member`.
pub(in crate::app::reputation_client) fn credential_of(
    authority: &Party,
    member: &str,
) -> MembershipPair {
    credential(authority, member)
}

fn opinion(deal: &DealFixture, rating: Option<u8>) -> String {
    deal.opinion(DealRole::QuoteAuthor, OpinionOptions { rating, ..OpinionOptions::default() })
}

/// An opinion as an exchange lists it, received now.
pub(in crate::app::reputation_client) fn listed(envelope: &str, author: &str) -> OpinionItem {
    OpinionItem {
        record_id: record_id_of(envelope),
        author_did: author.to_string(),
        envelope: Some(envelope.to_string()),
        received_at_secs: clock::now_secs(),
        first_received_at_secs: clock::now_secs(),
        first: None,
        final_at_secs: None,
        final_signed_at_secs: None,
        removed_at_secs: None,
        response: None,
        withdrawal: None,
    }
}

fn page(opinions: Vec<OpinionItem>) -> EvidenceOutput {
    EvidenceOutput { opinions, ..EvidenceOutput::default() }
}

impl Reader {
    fn answers_with(&self, page: &EvidenceOutput) {
        *self.answer.lock().unwrap() = serde_json::to_value(page).unwrap();
    }

    async fn opinions(&self, subject: &str, page: &EvidenceOutput) -> Vec<ReadOpinionItem> {
        self.answers_with(page);
        self.read(subject, None).await.opinions
    }
}

#[tokio::test]
async fn a_good_opinion_shows_what_it_says_and_who_wrote_it() {
    let reader = Reader::new();
    let deal = deal_of(2);
    let (envelope, subject) = (opinion(&deal, Some(2)), deal.counterparty.did.clone());
    let writer = &deal.author.did;
    let trusted = Party::new();
    reader.trusts(&trusted);
    let mut item = listed(&envelope, writer);
    let answer = deal.opinion_response(DealRole::Counterparty, ResponseOptions::default());
    item.response = Some(attach(&answer, &item.record_id));
    let taken = deal.opinion_withdrawal(DealRole::QuoteAuthor, WithdrawalLabel::Forgiven);
    item.withdrawal = Some(attach(&taken, &item.record_id));
    let mut page = page(vec![item]);
    // The author has a membership and no evidence record.
    page.memberships = vec![credential(&trusted, writer)];

    let read = reader.opinions(&subject, &page).await;

    let read = &read[0];
    assert_eq!((read.state, read.code.as_deref()), (CheckState::Checked, None));
    assert_eq!(read.opinion.as_ref().unwrap().rating, Some(2));
    assert!(read.membership.is_some());
    assert_eq!(read.label, Some(WritingLabel::BeforeWorkEnded));
    assert_eq!(read.response.as_ref().unwrap().state, CheckState::Checked);
    assert_eq!(read.withdrawal.as_ref().unwrap().content, Some(WithdrawalLabel::Forgiven));
}

#[tokio::test]
async fn the_time_of_writing_is_labelled_against_the_report_that_the_work_ended() {
    let deal = deal_of(2);
    let (envelope, subject) = (opinion(&deal, None), deal.counterparty.did.clone());
    let now = clock::now_secs();
    let cases = [
        (Some(now + 10), Some(now - 2 * DAY), Some(WritingLabel::AfterWorkEnded { days: 2 })),
        (Some(now - 10), Some(now - 2 * DAY), None),
    ];
    for (final_at_secs, final_signed_at_secs, label) in cases {
        let reader = Reader::new();
        let item = listed(&envelope, &deal.author.did);
        let item = OpinionItem { final_at_secs, final_signed_at_secs, ..item };

        let read = reader.opinions(&subject, &page(vec![item])).await;

        assert_eq!(read[0].label, label);
    }
}

#[tokio::test]
async fn a_person_whose_membership_was_left_out_gets_no_label() {
    let reader = Reader::new();
    let deal = deal_of(2);
    let (envelope, subject) = (opinion(&deal, None), deal.counterparty.did.clone());
    let mut page = page(vec![listed(&envelope, &deal.author.did)]);
    page.memberships_left_out = vec![deal.author.did.clone()];

    let read = reader.opinions(&subject, &page).await;

    assert_eq!(read[0].state, CheckState::Checked);
    assert_eq!(read[0].membership, None);
}

#[tokio::test]
async fn an_opinion_that_is_not_what_the_exchange_says_fails() {
    let deal = deal_of(2);
    let (envelope, subject) = (opinion(&deal, Some(1)), deal.counterparty.did.clone());
    let writer = deal.author.did.clone();
    let wrong_id = OpinionItem { record_id: "c".repeat(64), ..listed(&envelope, &writer) };
    let cases = [
        (wrong_id, subject.clone()),
        (listed(&envelope, "did:key:zAnother"), subject.clone()),
        (listed(&envelope, &writer), "did:key:zAnother".to_string()),
    ];
    for (mut item, subject) in cases {
        let reader = Reader::new();
        let answer = deal.opinion_response(DealRole::Counterparty, ResponseOptions::default());
        item.response = Some(attach(&answer, &item.record_id));

        let read = reader.opinions(&subject, &page(vec![item])).await;

        assert_eq!(read[0].state, CheckState::Failed);
        assert_eq!(read[0].code.as_deref(), Some("record-refused"));
        assert_eq!(read[0].opinion, None);
        assert_eq!(read[0].response.as_ref().unwrap().state, CheckState::Failed);
    }
}

#[tokio::test]
async fn an_answer_to_evidence_does_not_count_as_an_answer_to_an_opinion() {
    let reader = Reader::new();
    let deal = deal_of(2);
    let (envelope, subject) = (opinion(&deal, Some(1)), deal.counterparty.did.clone());
    let mut item = listed(&envelope, &deal.author.did);
    let answer = deal.response(DealRole::Counterparty, ResponseOptions::default());
    item.response = Some(attach(&answer, &item.record_id));
    let taken = deal.withdrawal(DealRole::QuoteAuthor, WithdrawalLabel::Forgiven);
    item.withdrawal = Some(attach(&taken, &item.record_id));

    let read = reader.opinions(&subject, &page(vec![item])).await;

    assert_eq!(read[0].state, CheckState::Checked);
    let codes = [
        read[0].response.as_ref().unwrap().code.clone(),
        read[0].withdrawal.as_ref().unwrap().code.clone(),
    ];
    assert_eq!(codes, [Some("record-not-allowed".to_string()), Some("record-not-allowed".into())]);
}

#[tokio::test]
async fn a_revision_that_lowered_the_rating_fails() {
    let deal = deal_of(2);
    let subject = deal.counterparty.did.clone();
    let first = opinion(&deal, Some(1));
    for (rating, state) in [(Some(2), CheckState::Checked), (Some(0), CheckState::Failed)] {
        let reader = Reader::new();
        let revised = opinion(&deal, rating);
        let mut item = listed(&revised, &deal.author.did);
        item.first = Some(EarlierOpinion {
            record_id: record_id_of(&first),
            envelope: Some(first.clone()),
            received_at_secs: clock::now_secs(),
        });

        let read = reader.opinions(&subject, &page(vec![item])).await;

        assert_eq!(read[0].state, state, "{rating:?}");
        if state == CheckState::Checked {
            let first = read[0].first.as_ref().unwrap();
            assert_eq!(first.content.as_ref().unwrap().rating, Some(1));
        } else {
            assert_eq!(read[0].code.as_deref(), Some("rating-lowered"));
        }
    }
}

#[tokio::test]
async fn a_first_version_about_another_deal_fails_and_decides_nothing() {
    let deal = deal_of(2);
    let (writer, buyer) = (deal.author.clone(), deal.counterparty.clone());
    let owed = [(DealRole::QuoteAuthor, CommitmentKind::Fulfilment)];
    let earlier = DealFixture::between(writer.clone(), buyer.clone(), HOME, &owed, 2);
    let current = opinion(&deal, Some(1));
    // A rating below and above the current one: neither may count.
    for rating in [Some(0), Some(2)] {
        let reader = Reader::new();
        let other = opinion(&earlier, rating);
        let mut item = listed(&current, &writer.did);
        item.first = Some(EarlierOpinion {
            record_id: record_id_of(&other),
            envelope: Some(other),
            received_at_secs: clock::now_secs(),
        });

        let read = reader.opinions(&buyer.did, &page(vec![item])).await;

        assert_eq!(read[0].state, CheckState::Checked, "{rating:?} {:?}", read[0].code);
        let first = read[0].first.as_ref().unwrap();
        assert_eq!(first.state, CheckState::Failed, "{rating:?}");
        assert_eq!(first.code.as_deref(), Some("record-refused"));
        assert_eq!(first.content, None);
    }
}

#[tokio::test]
async fn one_opinion_of_a_deal_and_author_is_shown_as_checked() {
    let reader = Reader::new();
    let deal = deal_of(2);
    let subject = deal.counterparty.did.clone();
    let items =
        [Some(1), Some(2)].map(|rating| listed(&opinion(&deal, rating), &deal.author.did)).to_vec();

    let read = reader.opinions(&subject, &page(items)).await;

    assert_eq!(read[0].state, CheckState::Checked);
    assert_eq!(read[1].code.as_deref(), Some("repeated-record"));
}

#[tokio::test]
async fn membership_records_count_in_the_signatures_of_one_read() {
    let deal = deal_of(2);
    let (envelope, subject) = (opinion(&deal, None), deal.counterparty.did.clone());
    let writer = &deal.author.did;
    // The opinion and its two receipt halves are three signatures.
    for (credentials, state) in [(557, CheckState::Checked), (558, CheckState::NotChecked)] {
        let reader = Reader::new();
        let trusted = Party::new();
        reader.trusts(&trusted);
        let mut pair = credential(&trusted, writer);
        pair.evidence.credentials = vec![pair.evidence.credentials[0].clone(); credentials];
        let mut page = page(vec![listed(&envelope, writer)]);
        page.memberships = vec![pair];

        let read = reader.opinions(&subject, &page).await;

        assert_eq!(read[0].state, state, "{credentials} credentials");
    }
}

#[tokio::test]
async fn a_step_has_the_deal_verified_twice_and_each_signature_counts() {
    let owed = [(DealRole::QuoteAuthor, CommitmentKind::Fulfilment)];
    let deal = DealFixture::with_terms(Party::new(), Party::new(), HOME, &owed, 1, |terms| {
        terms.commitments[0].extension =
            Some(ExtensionRef { id: "future".to_string(), version: 1 });
    });
    let step = OpinionOptions { step: Some(deal.step(0)), ..OpinionOptions::default() };
    let envelope = deal.opinion(DealRole::QuoteAuthor, step);
    let writer = &deal.author.did;
    // Its own signature, the two receipt halves, and then those two and the step.
    for (credentials, state) in [(554, CheckState::Checked), (555, CheckState::NotChecked)] {
        let reader = Reader::new();
        let trusted = Party::new();
        reader.trusts(&trusted);
        let mut pair = credential(&trusted, writer);
        pair.evidence.credentials = vec![pair.evidence.credentials[0].clone(); credentials];
        let mut page = page(vec![listed(&envelope, writer)]);
        page.memberships = vec![pair];

        let read = reader.opinions(&deal.counterparty.did, &page).await;

        assert_eq!(read[0].state, state, "{credentials} credentials {:?}", read[0].code);
    }
}

#[tokio::test]
async fn the_opinions_cursor_is_passed_on_and_a_named_opinion_is_read() {
    let reader = Reader::new();
    let deal = deal_of(2);
    let other = deal_of(4);
    let (first, second) = (opinion(&deal, None), opinion(&other, None));
    let mut held = page(vec![listed(&first, &deal.author.did), listed(&second, &other.author.did)]);
    held.next_opinions_cursor = Some("further".to_string());
    reader.answers_with(&held);
    let asked: Arc<Mutex<String>> = Arc::default();
    let (seen, answer) = (asked.clone(), reader.answer.clone());
    reader.host.on_call(HOME, "exchange.evidence", move |params| {
        *seen.lock().unwrap() = params;
        Ok(answer.lock().unwrap().to_string())
    });
    let input = ReadEvidenceInput {
        exchange: HOME.to_string(),
        subject_did: deal.counterparty.did.clone(),
        cursor: None,
        opinions_cursor: Some("earlier".to_string()),
        record_ids: Some(vec![record_id_of(&first)]),
        hops: None,
    };

    let read = read_evidence(&reader.host, input).await.unwrap();

    assert!(asked.lock().unwrap().contains("\"opinions_cursor\":\"earlier\""));
    assert_eq!(read.next_opinions_cursor.as_deref(), Some("further"));
    let states: Vec<_> = read.opinions.iter().map(|o| o.state).collect();
    assert_eq!(states, [CheckState::Checked, CheckState::NotChecked]);
}

#[tokio::test]
async fn more_opinions_than_a_page_holds_are_refused() {
    let reader = Reader::new();
    let deal = deal_of(2);
    let envelope = opinion(&deal, None);
    reader.answers_with(&page(vec![listed(&envelope, &deal.author.did); 51]));
    let input = ReadEvidenceInput {
        exchange: HOME.to_string(),
        subject_did: deal.counterparty.did.clone(),
        cursor: None,
        opinions_cursor: None,
        record_ids: None,
        hops: None,
    };

    let refused = read_evidence(&reader.host, input).await.unwrap_err();

    let data = refused.error.unwrap().data.unwrap();
    assert_eq!(data, json!({ "code": "evidence-answer-too-large" }));
}
