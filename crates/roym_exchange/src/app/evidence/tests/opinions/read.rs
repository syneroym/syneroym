//! The public page of published opinions.

use std::{collections::BTreeSet, slice};

use syneroym_identity::Identity;
use syneroym_roym_core::{
    clock,
    deal::CommitmentKind,
    method::exchange::reputation::{EvidenceInput, EvidenceOutput},
    reputation::records::WithdrawalLabel,
    testing::deal::{DealFixture, Party, record_id_of},
    transaction::DealRole,
};

use super::{DAY, read_at, replacing, with_end};
use crate::app::{
    evidence::tests::{
        limits::members_only,
        support::{EXCHANGE, Exchange, by_writer, seed_pairs},
    },
    status_cache::tests::member_did,
};

const AUTHOR: DealRole = DealRole::QuoteAuthor;
const OTHER: DealRole = DealRole::Counterparty;

/// A deal of `subject`, who is the counterparty, with a new quote author.
async fn deal_about(exchange: &Exchange, subject: &Party) -> DealFixture {
    let owed = [(DealRole::QuoteAuthor, CommitmentKind::Fulfilment)];
    let deal = DealFixture::between(Party::new(), subject.clone(), EXCHANGE, &owed, 1);
    exchange.listed(deal).await
}

/// An opinion of each party, both with a report that the work ended.
async fn written(exchange: &Exchange, deal: &DealFixture, rating: u8) -> String {
    let mine = with_end(deal, AUTHOR, Some(rating));
    exchange.write_opinion(&mine).await.expect("written");
    exchange.write_opinion(&with_end(deal, OTHER, Some(2))).await.expect("answered");
    mine
}

async fn page(exchange: &Exchange, subject: &str, cursor: Option<String>) -> EvidenceOutput {
    let input = EvidenceInput {
        subject_did: subject.to_string(),
        opinions_cursor: cursor,
        limit: Some(1),
        ..EvidenceInput::default()
    };
    read_at(exchange, input, clock::now_secs() + 8 * DAY).await
}

async fn all_about(exchange: &Exchange, subject: &str) -> EvidenceOutput {
    let input = EvidenceInput { subject_did: subject.to_string(), ..EvidenceInput::default() };
    read_at(exchange, input, clock::now_secs() + 8 * DAY).await
}

#[tokio::test]
async fn each_list_goes_on_with_its_own_cursor() {
    let exchange = Exchange::new();
    let subject = Party::new();
    for rating in [0, 2] {
        let deal = deal_about(&exchange, &subject).await;
        written(&exchange, &deal, rating).await;
    }

    let first = page(&exchange, &subject.did, None).await;
    assert_eq!(first.opinions.len(), 1);
    assert_eq!(first.opinion_totals.opinions, 2);
    assert_eq!((first.opinion_totals.rated_0, first.opinion_totals.rated_2), (1, 1));
    let next = first.next_opinions_cursor.expect("one more");

    let second = page(&exchange, &subject.did, Some(next)).await;
    assert_eq!(second.opinions.len(), 1);
    assert!(second.records.is_empty(), "only the list of the cursor goes on");
    assert_ne!(first.opinions[0].record_id, second.opinions[0].record_id);
    if let Some(next) = second.next_opinions_cursor {
        assert!(page(&exchange, &subject.did, Some(next)).await.opinions.is_empty());
    }
}

#[tokio::test]
async fn a_revised_and_a_withdrawn_opinion_show_what_they_were() {
    let exchange = Exchange::new();
    let subject = Party::new();
    let deal = deal_about(&exchange, &subject).await;
    let first = written(&exchange, &deal, 1).await;
    exchange.write_opinion(&replacing(&deal, AUTHOR, Some(2), &first)).await.expect("revised");
    let taken = deal.opinion_withdrawal(AUTHOR, WithdrawalLabel::Forgiven);
    exchange.withdraw(&taken).await.expect("withdrawn");

    let answer = all_about(&exchange, &subject.did).await;

    assert_eq!(answer.opinion_totals.withdrawn, 1);
    let item = &answer.opinions[0];
    assert_eq!(item.first.as_ref().expect("the first").record_id, record_id_of(&first));
    assert!(item.withdrawal.is_some() && item.envelope.is_some());
}

#[tokio::test]
async fn an_author_with_a_credential_and_no_evidence_record_has_a_label() {
    let exchange = Exchange::new();
    let authority = Identity::generate().unwrap();
    exchange.set_settings(members_only(&member_did(&authority)));
    let subject = Party::new();
    let deal = deal_about(&exchange, &subject).await;
    seed_pairs(&exchange, &authority, &deal.author.did, 1);
    seed_pairs(&exchange, &authority, &subject.did, 1);
    written(&exchange, &deal, 2).await;

    let answer = all_about(&exchange, &subject.did).await;

    let labelled: Vec<&str> =
        answer.memberships.iter().map(|pair| pair.member_did.as_str()).collect();
    assert_eq!(labelled, [deal.author.did.as_str()]);
    assert!(answer.memberships_left_out.is_empty());
}

#[tokio::test]
async fn pairs_that_are_too_large_are_left_out_and_the_person_is_named() {
    let exchange = Exchange::new();
    let authority = Identity::generate().unwrap();
    exchange.set_settings(members_only(&member_did(&authority)));
    let subject = Party::new();
    let deal = deal_about(&exchange, &subject).await;
    seed_pairs(&exchange, &authority, &deal.author.did, 400);
    seed_pairs(&exchange, &authority, &subject.did, 1);
    written(&exchange, &deal, 2).await;

    let answer = all_about(&exchange, &subject.did).await;

    assert_eq!(answer.opinions.len(), 1);
    assert!(answer.memberships.is_empty());
    assert_eq!(answer.memberships_left_out, slice::from_ref(&deal.author.did));
}

#[tokio::test]
async fn every_author_on_a_cut_page_is_labelled_or_named_as_left_out() {
    let exchange = Exchange::new();
    let authority = Identity::generate().unwrap();
    let subject = Party::new();
    let mut deals = Vec::new();
    for _ in 0..6 {
        let deal = deal_about(&exchange, &subject).await;
        written(&exchange, &deal, 2).await;
        exchange.publish(&by_writer(&deal, 1)).await.expect("published");
        deals.push(deal);
    }
    exchange.set_settings(members_only(&member_did(&authority)));
    for deal in &deals {
        seed_pairs(&exchange, &authority, &deal.author.did, 150);
    }

    let answer = all_about(&exchange, &subject.did).await;

    // The opinions are cut, so some author is left for the evidence list.
    assert!(answer.opinions.len() < 6 && answer.records.len() == 6);
    let labelled: BTreeSet<&str> =
        answer.memberships.iter().map(|pair| pair.member_did.as_str()).collect();
    let authors = answer
        .opinions
        .iter()
        .map(|item| &item.author_did)
        .chain(answer.records.iter().map(|item| &item.publisher_did));
    for author in authors {
        let left_out = answer.memberships_left_out.contains(author);
        assert!(labelled.contains(author.as_str()) || left_out, "{author} has neither");
    }
}

#[tokio::test]
async fn opinions_fill_no_more_than_their_half_of_an_answer() {
    let exchange = Exchange::new();
    let authority = Identity::generate().unwrap();
    let subject = Party::new();
    let mut deals = Vec::new();
    for _ in 0..6 {
        deals.push(deal_about(&exchange, &subject).await);
    }
    for deal in &deals {
        written(&exchange, deal, 2).await;
    }
    exchange.set_settings(members_only(&member_did(&authority)));
    for deal in &deals {
        seed_pairs(&exchange, &authority, &deal.author.did, 150);
    }

    let mut cursor = None;
    let mut seen = BTreeSet::new();
    let mut pages = 0;
    loop {
        let input = EvidenceInput {
            subject_did: subject.did.clone(),
            opinions_cursor: cursor,
            ..EvidenceInput::default()
        };
        let answer = read_at(&exchange, input, clock::now_secs() + 8 * DAY).await;
        assert!(serde_json::to_vec(&answer).unwrap().len() < 512 * 1024);
        seen.extend(answer.opinions.iter().map(|item| item.record_id.clone()));
        pages += 1;
        match answer.next_opinions_cursor {
            Some(next) => cursor = Some(next),
            None => break,
        }
    }

    assert_eq!(seen.len(), 6);
    assert!(pages > 1, "the budget cuts the page");
}
