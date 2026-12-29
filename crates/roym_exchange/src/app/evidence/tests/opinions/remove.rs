//! What the owner's removal of a signer and the retention time take away.

use serde_json::{Value, json};
use syneroym_app_host::AppDataLayer;
use syneroym_roym_core::{
    clock,
    method::exchange::reputation::{CounterpartySetsInput, EvidenceInput, RemoveSignerInput},
    testing::deal::{DealFixture, record_id_of},
    transaction::DealRole,
};

use super::{DAY, read_at, with_end};
use crate::app::{
    evidence::{
        remove, retention,
        rows::{DEAL_TIMES, KEYS, KeyRow, OPINIONS, REMOVED_SIGNERS, ROWS, RemovedSigner},
        sets,
        tests::support::{Exchange, by_writer},
        times::TimesRow,
    },
    synorg,
};

const AUTHOR: DealRole = DealRole::QuoteAuthor;
const OTHER: DealRole = DealRole::Counterparty;
const CALLER: &str = "did:key:zCaller";

async fn drive(exchange: &Exchange) {
    let settings = synorg::load_settings(&exchange.host).await.unwrap().unwrap();
    let mut warnings = Vec::new();
    retention::run(&exchange.host, &settings, u64::MAX, &mut warnings).await;
    assert_eq!(warnings, Vec::<String>::new());
}

async fn remove_signer(exchange: &Exchange, did: &str) {
    let input = RemoveSignerInput { signer_dids: vec![did.to_string()] };
    remove::remove_signer(&exchange.host, input).await.expect("removed");
}

async fn set_every(exchange: &Exchange, collection: &str, patch: Value) {
    for (row_id, _) in exchange.stored::<Value>(collection).await {
        let patch = patch.to_string().into_bytes();
        AppDataLayer::patch(&exchange.host, collection.to_string(), row_id, patch).await.unwrap();
    }
}

fn about(did: &str) -> EvidenceInput {
    EvidenceInput { subject_did: did.to_string(), ..EvidenceInput::default() }
}

async fn both_wrote(exchange: &Exchange) -> (DealFixture, String) {
    let deal = exchange.deal().await;
    let mine = with_end(&deal, AUTHOR, Some(0));
    exchange.write_opinion(&mine).await.unwrap();
    exchange.write_opinion(&with_end(&deal, OTHER, Some(2))).await.unwrap();
    (deal, mine)
}

#[tokio::test]
async fn a_published_opinion_goes_after_the_retention_time_and_stays_refused() {
    let exchange = Exchange::new();
    let (deal, mine) = both_wrote(&exchange).await;
    let old = clock::now_secs() - 2_592_000 - 10;
    set_every(&exchange, OPINIONS, json!({ "publish_at_secs": old })).await;

    drive(&exchange).await;

    assert_eq!(exchange.count(OPINIONS).await, 0);
    let stored = exchange.stored::<KeyRow>(KEYS).await;
    let record_id = record_id_of(&mine);
    assert!(
        stored.values().any(|row| row.record_id == record_id && row.removed_at_secs.is_some()),
        "the key row stays"
    );
    assert_eq!(
        exchange.write_opinion(&with_end(&deal, AUTHOR, Some(1))).await.unwrap_err(),
        "already-removed"
    );
}

#[tokio::test]
async fn an_evidence_record_that_expires_leaves_a_sealed_opinion_and_its_times() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    exchange.publish(&by_writer(&deal, 1)).await.unwrap();
    exchange.write_opinion(&with_end(&deal, AUTHOR, Some(0))).await.unwrap();
    set_every(&exchange, ROWS, json!({ "first_received_at_secs": 1 })).await;

    drive(&exchange).await;

    assert_eq!(exchange.count(ROWS).await, 0);
    assert_eq!(exchange.count(OPINIONS).await, 1);
    assert_eq!(exchange.count(DEAL_TIMES).await, 1);
}

#[tokio::test]
async fn a_sealed_opinion_of_a_removed_signer_counts_as_written_and_is_not_shown() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    exchange.write_opinion(&with_end(&deal, AUTHOR, Some(0))).await.unwrap();
    remove_signer(&exchange, &deal.author.did).await;
    let theirs = with_end(&deal, OTHER, Some(2));
    exchange.write_opinion(&theirs).await.unwrap();

    let now = clock::now_secs();
    let state = exchange.state(deal.state_request(OTHER, CALLER, now), CALLER, now).await.unwrap();
    assert!(state.other_removed_sealed && !state.other_withdrew_sealed);
    assert!(state.theirs.is_none());

    let later = now + 8 * DAY;
    let public = read_at(&exchange, about(&deal.counterparty.did), later).await;
    assert!(public.opinions.is_empty(), "no marker either");
    assert_eq!(public.opinion_totals.opinions, 0);
    let other = read_at(&exchange, about(&deal.author.did), later).await;
    assert_eq!(other.opinions.len(), 1);
}

#[tokio::test]
async fn a_removal_hides_a_sealed_opinion_before_the_drive_reaches_it() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    exchange.write_opinion(&with_end(&deal, AUTHOR, Some(0))).await.unwrap();
    let marker = RemovedSigner { removed_at_secs: clock::now_secs(), pending: 1 };
    exchange.host.set_storage_row(REMOVED_SIGNERS, &deal.author.did, &marker);
    // The other party writes afterwards, so the marker came while it was sealed.
    let afterwards = marker.removed_at_secs + 10;
    exchange.write_opinion_at(&with_end(&deal, OTHER, Some(2)), afterwards).await.unwrap();

    let later = clock::now_secs() + 8 * DAY;
    let public = read_at(&exchange, about(&deal.counterparty.did), later).await;

    assert!(public.opinions.is_empty());
}

#[tokio::test]
async fn a_published_opinion_of_a_removed_signer_keeps_its_place_with_a_marker() {
    let exchange = Exchange::new();
    let (deal, _) = both_wrote(&exchange).await;
    remove_signer(&exchange, &deal.author.did).await;

    let later = clock::now_secs() + 8 * DAY;
    let public = read_at(&exchange, about(&deal.counterparty.did), later).await;

    let item = &public.opinions[0];
    assert!(item.removed_at_secs.is_some() && item.envelope.is_none());
    assert_eq!(public.opinion_totals.opinions, 0);
    set_every(&exchange, OPINIONS, json!({ "publish_at_secs": 1 })).await;
    let dids = vec![deal.author.did.clone()];
    let answer =
        sets::counterparty_sets(&exchange.host, CounterpartySetsInput { dids }).await.unwrap();
    assert_eq!(answer.sets[0].total, 1, "only the other party's opinion is left");
}

/// Times of deals that must stay, because each has an evidence key.
fn keep_times(exchange: &Exchange, count: usize) {
    for n in 0..count {
        let deal_key = format!("a{n:03}");
        let row = TimesRow {
            quote_author_did: "did:key:zA".to_string(),
            counterparty_did: "did:key:zB".to_string(),
            ..TimesRow::default()
        };
        exchange.host.set_storage_row(DEAL_TIMES, &deal_key, &row);
        let key = format!("{deal_key}:did:key:zA");
        let stored = KeyRow {
            record_id: "rec".to_string(),
            key: key.clone(),
            row_id: "row".to_string(),
            removed_at_secs: None,
        };
        exchange.host.set_storage_row(KEYS, &key, &stored);
    }
}

#[tokio::test]
async fn times_that_must_stay_do_not_hide_the_ones_that_can_go() {
    let exchange = Exchange::new();
    exchange.deal().await;
    keep_times(&exchange, 100);
    let gone = TimesRow {
        quote_author_did: "did:key:zC".to_string(),
        counterparty_did: "did:key:zD".to_string(),
        ..TimesRow::default()
    };
    exchange.host.set_storage_row(DEAL_TIMES, "z", &gone);

    drive(&exchange).await;
    drive(&exchange).await;

    let left = exchange.stored::<TimesRow>(DEAL_TIMES).await;
    assert_eq!(left.len(), 100);
    assert!(!left.contains_key("z"));
}
