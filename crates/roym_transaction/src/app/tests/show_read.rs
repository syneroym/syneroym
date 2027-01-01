//! What the reader and the sender read back, and how long shown records stay.

use serde_json::json;
use syneroym_roym_core::{
    deal::{CommitmentKind, transition::CommitmentState},
    paging,
    presentation::{PRESENTATION_VERSION, Presentation},
    record::RECORD_SHOWN_DEAL,
    reputation::show::{SHOWN_DEAL_VERSION, ShownDealPayload},
    testing::deal::{CONVERSATION, DealFixture, Party},
    transaction::DealRole,
};

use super::{
    contact_fixture::{ContactFixture, contact_fixture, message},
    contact_send_fixture,
    show_fixture::Shower,
};
use crate::app::{
    contact_ops::upkeep,
    get_row, put_row,
    show_ops::{
        read::{ShownRecordsInput, shown_records},
        store::{SHOWN_DEALS, ShownDealRow, deal_row_id},
    },
};

const MOST: usize = 16;
const ONE_MIB: usize = 1024 * 1024;
const DAY_SECS: u64 = 86_400;

/// The row that the node keeps of a deal of the most commitments.
async fn large_row(reader: &ContactFixture, subject: &Party) -> ShownDealRow {
    let owed = vec![(DealRole::QuoteAuthor, CommitmentKind::Fulfilment); MOST];
    let exchange = Party::new().did;
    let deal = DealFixture::between(subject.clone(), Party::new(), &exchange, &owed, 1);
    let mut records = deal.halves().to_vec();
    records.push(deal.snapshot(1, &deal.all(CommitmentState::Promised)));
    let presentation = Presentation {
        presentation_version: PRESENTATION_VERSION,
        records,
        disclosures: Vec::new(),
    };
    let payload = ShownDealPayload { conversation: CONVERSATION.to_string(), presentation };
    let card = subject.sign(RECORD_SHOWN_DEAL, SHOWN_DEAL_VERSION, &subject.did, json!(payload));
    reader.deliver(&message("m1", "address", &card), DealFixture::now()).await;
    let id = deal_row_id(&subject.did, &deal.agreement);
    get_row(&reader.fix.host, SHOWN_DEALS, &id).await.unwrap().unwrap()
}

/// Copies of `like` for `signer`, each with its own deal.
async fn hold(reader: &ContactFixture, like: &ShownDealRow, signer: &str, count: u64, at: u64) {
    for number in 0..count {
        let row = ShownDealRow {
            signer_did: signer.to_string(),
            agreement: format!("rec_{signer}_{number}"),
            signed_at_secs: number,
            arrived_at_secs: at,
            ..like.clone()
        };
        let id = deal_row_id(&row.signer_did, &row.agreement);
        put_row(&reader.fix.host, SHOWN_DEALS, &id, &row).await.unwrap();
    }
}

#[tokio::test]
async fn a_reader_gets_only_what_that_person_showed() {
    let reader = contact_fixture();
    let subject = Party::new();
    let like = large_row(&reader, &subject).await;
    hold(&reader, &like, &subject.did, 49, 1).await;
    hold(&reader, &like, "did:key:zSomebodyElse", 3, 1).await;

    let input = ShownRecordsInput { subject_did: subject.did.clone() };
    let out = shown_records(&reader.fix.host, input).await.unwrap();

    assert_eq!(out.deals.len(), 50);
    assert!(out.deals.windows(2).all(|p| p[0].signed_at_secs >= p[1].signed_at_secs));
    assert!(out.standing_card.is_none());
    let size = serde_json::to_string(&out).unwrap().len();
    println!("50 large shown deals answer {size} bytes");
    assert!(size < ONE_MIB, "{size}");
}

#[tokio::test]
async fn an_old_shown_record_goes_after_ninety_days_a_few_at_a_run() {
    let reader = contact_fixture();
    let subject = Party::new();
    let like = large_row(&reader, &subject).await;
    let now = DealFixture::now() + 200 * DAY_SECS;
    hold(&reader, &like, "did:key:zOld", 25, now - 91 * DAY_SECS).await;
    hold(&reader, &like, "did:key:zNew", 1, now - 89 * DAY_SECS).await;
    let count = || paging::count(&reader.fix.host, SHOWN_DEALS, None);
    // The first delivered row is old too.
    let held = count().await.unwrap();

    let mut warnings = Vec::new();
    upkeep::run(&reader.fix.host, now, &mut warnings).await;
    assert_eq!(count().await.unwrap(), held - 20);
    upkeep::run(&reader.fix.host, now, &mut warnings).await;

    assert_eq!(count().await.unwrap(), 1);
    assert!(warnings.is_empty(), "{warnings:?}");
}

#[tokio::test]
async fn the_deals_that_can_be_shown_come_in_small_pages() {
    let shower = Shower::new();
    let owed = vec![(DealRole::QuoteAuthor, CommitmentKind::Fulfilment); MOST];
    let exchange = Party::new().did;
    let other = Party::new();
    let deal = DealFixture::between(shower.owner.clone(), other, &exchange, &owed, 1);
    contact_send_fixture::hold_deal(&shower.fix.host, &deal, "rec_0000").await;
    shower.copy_deal("rec_0000", 199).await;
    shower.drop_other_half_of("rec_0007").await;

    let out = shower.showable(None, None).await;

    assert_eq!(out.deals.len(), 50);
    assert!(out.more);
    assert!(out.deals.windows(2).all(|p| p[0].formed_at_secs >= p[1].formed_at_secs));
    assert!(out.deals.iter().all(|d| d.agreement != "rec_0007"));
    let size = serde_json::to_string(&out).unwrap().len();
    println!("a page of showable deals answers {size} bytes");
    assert!(size < ONE_MIB, "{size}");
    let last = shower.showable(None, Some(150)).await;
    assert_eq!((last.deals.len(), last.more), (49, false));
}
