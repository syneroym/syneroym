//! Which opinions an exchange takes, and the order of its refusals.

use syneroym_identity::Identity;
use syneroym_roym_core::{
    clock,
    deal::{CommitmentKind, ExtensionRef},
    method::exchange::reputation::RemoveSignerInput,
    testing::deal::{DealFixture, OpinionOptions, Party, record_id_of},
    transaction::DealRole,
};

use super::{DAY, opinion, replacing, with_end};
use crate::app::{
    evidence::{
        limits::{DAILY_PER_SIGNER, MAX_EVIDENCE_RECORDS},
        opinion_rows::OpinionRow,
        remove,
        rows::{OPINIONS, TEXTS},
        tests::{
            limits::{members_only, set_day_count},
            support::{EXCHANGE, Exchange, work_deal},
        },
    },
    status_cache::tests::member_did,
};

const AUTHOR: DealRole = DealRole::QuoteAuthor;
const OTHER: DealRole = DealRole::Counterparty;

#[tokio::test]
async fn an_opinion_is_stored_with_its_receipt_and_a_latest_publication_date() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let written = opinion(&deal, AUTHOR, Some(2));

    let receipt = exchange.write_opinion(&written).await.unwrap();

    assert_eq!(exchange.write_opinion(&written).await.unwrap(), receipt);
    let row = exchange.opinions().await.remove(&record_id_of(&written)).expect("a row");
    assert_eq!((row.rating, row.publisher_did.as_str()), (Some(2), deal.author.did.as_str()));
    assert!(row.publish_at_secs.is_some(), "the other window ends at some time");
    assert_eq!(exchange.count(TEXTS).await, 1);
}

#[tokio::test]
async fn an_opinion_of_the_writer_needs_no_report_and_may_name_a_step() {
    let exchange = Exchange::new();
    let owed = [(AUTHOR, CommitmentKind::Fulfilment), (OTHER, CommitmentKind::Fulfilment)];
    let deal = DealFixture::with_terms(Party::new(), Party::new(), EXCHANGE, &owed, 1, |terms| {
        terms.commitments[0].extension =
            Some(ExtensionRef { id: "future".to_string(), version: 1 });
    });
    let deal = exchange.listed(deal).await;
    let options = OpinionOptions { step: Some(deal.step(0)), ..OpinionOptions::default() };

    exchange.write_opinion(&deal.opinion(AUTHOR, options)).await.unwrap();
    exchange.write_opinion(&opinion(&deal, OTHER, Some(0))).await.unwrap();

    assert_eq!(exchange.count(OPINIONS).await, 2);
}

#[tokio::test]
async fn the_refusals_come_in_their_order() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let settled = |deal: &DealFixture| {
        let records = vec![deal.claim(0)];
        deal.opinion(AUTHOR, OpinionOptions { records, ..OpinionOptions::default() })
    };
    let elsewhere = DealFixture::new("did:key:zElsewhere", &[(AUTHOR, CommitmentKind::Fulfilment)]);
    let unlisted = work_deal();

    let too_high = deal.opinion(AUTHOR, OpinionOptions { rating: Some(3), ..Default::default() });
    assert_eq!(exchange.write_opinion(&too_high).await.unwrap_err(), "record-refused");
    let wrong = exchange.write_opinion(&settled(&elsewhere)).await.unwrap_err();
    assert_eq!(wrong, "not-home-exchange");
    let unknown = exchange.write_opinion(&settled(&unlisted)).await.unwrap_err();
    assert_eq!(unknown, "no-publication-here");
    assert_eq!(exchange.write_opinion(&settled(&deal)).await.unwrap_err(), "record-not-allowed");
    assert_eq!(exchange.count(OPINIONS).await, 0);
}

#[tokio::test]
async fn a_removed_signer_is_refused_before_the_deal_is_checked() {
    let exchange = Exchange::new();
    let deal = DealFixture::new("did:key:zElsewhere", &[(AUTHOR, CommitmentKind::Fulfilment)]);
    let input = RemoveSignerInput { signer_dids: vec![deal.author.did.clone()] };
    remove::remove_signer(&exchange.host, input).await.expect("removed");

    let refused = exchange.write_opinion(&opinion(&deal, AUTHOR, None)).await;

    assert_eq!(refused.unwrap_err(), "signer-removed");
}

#[tokio::test]
async fn a_second_opinion_names_the_stored_one() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let first = opinion(&deal, AUTHOR, Some(1));
    exchange.write_opinion(&first).await.unwrap();

    let unrelated = opinion(&deal, AUTHOR, Some(2));
    assert_eq!(exchange.write_opinion(&unrelated).await.unwrap_err(), "not-latest");

    let second = replacing(&deal, AUTHOR, Some(0), &first);
    exchange.write_opinion(&second).await.expect("sealed, so any rating");

    assert_eq!(exchange.write_opinion(&first).await.unwrap_err(), "superseded");
    assert_eq!(exchange.count(TEXTS).await, 1, "nobody read the first text");
    let row = exchange.opinions().await.remove(&record_id_of(&second)).expect("a row");
    assert_eq!(row.first_record_id, None);
}

#[tokio::test]
async fn after_the_reveal_a_rating_is_not_lowered() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let first = opinion(&deal, AUTHOR, Some(1));
    exchange.write_opinion(&first).await.unwrap();
    exchange.write_opinion(&opinion(&deal, OTHER, None)).await.unwrap();

    for lower in [Some(0), None] {
        let revision = replacing(&deal, AUTHOR, lower, &first);
        assert_eq!(exchange.write_opinion(&revision).await.unwrap_err(), "rating-lowered");
    }
    let raised = replacing(&deal, AUTHOR, Some(2), &first);
    exchange.write_opinion(&raised).await.expect("a raise");

    let row = exchange.opinions().await.remove(&record_id_of(&raised)).expect("a row");
    assert_eq!(row.first_record_id, Some(record_id_of(&first)), "both could read the first");
}

#[tokio::test]
async fn a_published_opinion_takes_no_revision() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let first = with_end(&deal, AUTHOR, Some(1));
    exchange.write_opinion(&first).await.unwrap();
    exchange.write_opinion(&with_end(&deal, OTHER, Some(2))).await.unwrap();

    let later = clock::now_secs() + 8 * DAY;
    let revision = replacing(&deal, AUTHOR, Some(2), &first);

    assert_eq!(exchange.write_opinion_at(&revision, later).await.unwrap_err(), "opinion-published");
}

#[tokio::test]
async fn sending_the_same_envelope_again_uses_no_daily_count() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let key = format!("day:evidence:{}", deal.author.did);
    set_day_count(&exchange, &key, DAILY_PER_SIGNER - 1);
    let first = opinion(&deal, AUTHOR, Some(1));

    exchange.write_opinion(&first).await.expect("the last write of the day");
    exchange.write_opinion(&first).await.expect("sending again uses no budget");

    let second = replacing(&deal, AUTHOR, Some(2), &first);
    assert_eq!(exchange.write_opinion(&second).await.unwrap_err(), "rate-limited");
}

#[tokio::test]
async fn the_members_rule_applies_to_opinions() {
    let exchange = Exchange::new();
    let authority = Identity::generate().unwrap();
    exchange.set_settings(members_only(&member_did(&authority)));
    let deal = exchange.deal().await;

    let refused = exchange.write_opinion(&opinion(&deal, AUTHOR, None)).await;

    assert_eq!(refused.unwrap_err(), "members-only");
}

#[tokio::test]
async fn a_full_store_of_opinions_takes_a_replacement_and_no_new_one() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let first = opinion(&deal, AUTHOR, Some(1));
    exchange.write_opinion(&first).await.unwrap();
    for n in 1..MAX_EVIDENCE_RECORDS {
        let row = OpinionRow::default();
        exchange.host.set_storage_row(OPINIONS, &format!("row-{n:06}"), &row);
    }

    let other = exchange.deal().await;
    let refused = exchange.write_opinion(&opinion(&other, AUTHOR, None)).await;

    assert_eq!(refused.unwrap_err(), "store-full");
    let second = replacing(&deal, AUTHOR, Some(2), &first);
    exchange.write_opinion(&second).await.expect("a replacement takes no room");
}
