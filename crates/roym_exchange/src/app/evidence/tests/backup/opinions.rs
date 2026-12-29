//! Opinions and the times of their deals in a backup.

use std::collections::BTreeMap;

use serde_json::Value;
use syneroym_roym_core::{
    deal::transition::CommitmentState,
    method::exchange::reputation::{ExportEvidenceInput, ImportEvidenceInput},
    reputation::records::{WithdrawalLabel, deal_key},
    testing::deal::{DealFixture, OpinionOptions, record_id_of},
    transaction::DealRole,
};

use super::{clean_copy, export, import};
use crate::app::evidence::{
    backup,
    rows::{DEAL_TIMES, KEYS, OPINIONS, REPLACED, ROWS, TEXTS},
    tests::support::{Exchange, by_writer},
};

const AUTHOR: DealRole = DealRole::QuoteAuthor;
const OTHER: DealRole = DealRole::Counterparty;

const COLLECTIONS: [&str; 6] = [DEAL_TIMES, KEYS, ROWS, OPINIONS, TEXTS, REPLACED];

/// What differs, by collection and id.
fn differences(
    a: &BTreeMap<(&'static str, String), Value>,
    b: &BTreeMap<(&'static str, String), Value>,
) -> Vec<String> {
    let mut found = Vec::new();
    for (key, value) in a {
        match b.get(key) {
            None => found.push(format!("missing {} {}", key.0, key.1)),
            Some(other) if other != value => {
                let names: Vec<String> = value
                    .as_object()
                    .into_iter()
                    .flatten()
                    .map(|(name, _)| name.clone())
                    .chain(other.as_object().into_iter().flatten().map(|(n, _)| n.clone()))
                    .filter(|name| value.get(name) != other.get(name))
                    .collect();
                for n in names {
                    found.push(format!(
                        "changed {} {n}: {:?} / {:?}",
                        key.0,
                        value.get(&n),
                        other.get(&n)
                    ));
                }
            }
            Some(_) => {}
        }
    }
    found.extend(b.keys().filter(|key| !a.contains_key(key)).map(|key| format!("extra {key:?}")));
    found.into_iter().map(|line| line.chars().take(600).collect()).collect()
}

async fn everything(exchange: &Exchange) -> BTreeMap<(&'static str, String), Value> {
    let mut all = BTreeMap::new();
    for collection in COLLECTIONS {
        for (id, row) in exchange.stored::<Value>(collection).await {
            all.insert((collection, id), row);
        }
    }
    all
}

fn opinion(deal: &DealFixture, author: DealRole) -> String {
    let records = vec![deal.snapshot(2, &deal.all(CommitmentState::Fulfilled))];
    deal.opinion(author, OpinionOptions { records, ..OpinionOptions::default() })
}

fn end_of(deal: &DealFixture, sender: DealRole) -> String {
    deal.final_proof(sender, deal.snapshot(2, &deal.all(CommitmentState::Fulfilled)))
}

/// A sealed, a revealed and a taken-back opinion, and a report of the end.
async fn every_state(exchange: &Exchange) -> (DealFixture, DealFixture) {
    let sealed = exchange.deal().await;
    exchange.write_opinion(&opinion(&sealed, AUTHOR)).await.unwrap();

    let revealed = exchange.deal().await;
    exchange.publish(&by_writer(&revealed, 1)).await.unwrap();
    exchange.write_opinion(&opinion(&revealed, AUTHOR)).await.unwrap();
    exchange.write_opinion(&opinion(&revealed, OTHER)).await.unwrap();
    exchange.report_final(&end_of(&revealed, OTHER)).await.unwrap();

    let taken = exchange.deal().await;
    exchange.write_opinion(&opinion(&taken, AUTHOR)).await.unwrap();
    let back = taken.opinion_withdrawal(AUTHOR, WithdrawalLabel::ComplaintWithdrawn);
    exchange.withdraw(&back).await.unwrap();
    (sealed, revealed)
}

#[tokio::test]
async fn opinions_and_their_times_come_back_on_a_clean_node() {
    let exchange = Exchange::new();
    let (sealed, revealed) = every_state(&exchange).await;
    let report = end_of(&revealed, OTHER);
    let receipt = exchange.report_final(&report).await.unwrap();
    let copy = clean_copy(&exchange);
    for part in export(&exchange).await {
        import(&copy, &part).await;
    }

    assert_eq!(
        differences(&everything(&exchange).await, &everything(&copy).await),
        Vec::<String>::new()
    );
    assert_eq!(copy.opinions().await.len(), 3 + 1);
    copy.listed(revealed).await;
    assert_eq!(copy.report_final(&report).await.unwrap(), receipt);
    let written = opinion(&sealed, AUTHOR);
    assert_eq!(
        copy.write_opinion(&written).await.unwrap(),
        exchange.write_opinion(&written).await.unwrap()
    );
    assert!(copy.opinions().await.contains_key(&record_id_of(&written)));
}

#[tokio::test]
async fn an_export_of_more_than_one_part_gives_every_row_back() {
    let exchange = Exchange::new();
    for _ in 0..28 {
        let deal = exchange.deal().await;
        exchange.publish(&by_writer(&deal, 1)).await.unwrap();
        exchange.write_opinion(&opinion(&deal, AUTHOR)).await.unwrap();
    }
    let parts = export(&exchange).await;
    assert!(parts.len() > 1, "{} parts", parts.len());
    let copy = clean_copy(&exchange);
    for part in &parts {
        import(&copy, part).await;
    }

    assert_eq!(
        differences(&everything(&exchange).await, &everything(&copy).await),
        Vec::<String>::new()
    );
}

/// A deal whose rows come after `key` in an export.
async fn deal_after(exchange: &Exchange, key: &str) -> DealFixture {
    loop {
        let deal = exchange.deal().await;
        if deal_key(&deal.agreement, &deal.author.did, &deal.counterparty.did).as_str() > key {
            return deal;
        }
    }
}

#[tokio::test]
async fn an_opinion_written_between_two_parts_keeps_its_times() {
    let exchange = Exchange::new();
    for _ in 0..28 {
        let deal = exchange.deal().await;
        exchange.publish(&by_writer(&deal, 1)).await.unwrap();
        exchange.write_opinion(&opinion(&deal, AUTHOR)).await.unwrap();
    }
    let ask = |cursor| ExportEvidenceInput { cursor };
    let first = backup::export_evidence(&exchange.host, ask(None)).await.expect("a part");
    let cursor = first.next_cursor.clone().expect("more than one part");
    let after: Value = serde_json::from_str(&cursor).unwrap();
    let late = deal_after(&exchange, after["key"].as_str().expect("past the times")).await;
    let written = opinion(&late, AUTHOR);
    exchange.write_opinion(&written).await.unwrap();

    let mut parts = vec![first];
    let mut next = Some(cursor);
    while next.is_some() {
        let part = backup::export_evidence(&exchange.host, ask(next)).await.expect("a part");
        next = part.next_cursor.clone();
        parts.push(part);
    }
    let copy = clean_copy(&exchange);
    for part in &parts {
        import(&copy, part).await;
    }

    assert!(copy.opinions().await.contains_key(&record_id_of(&written)));
    assert_eq!(
        differences(&everything(&exchange).await, &everything(&copy).await),
        Vec::<String>::new()
    );
    let back = late.opinion_withdrawal(AUTHOR, WithdrawalLabel::ComplaintWithdrawn);
    copy.withdraw(&back).await.expect("the new node has all it needs");
}

#[tokio::test]
async fn an_import_that_stops_in_the_middle_can_be_run_again() {
    let exchange = Exchange::new();
    every_state(&exchange).await;
    let parts = export(&exchange).await;
    for (collection, skip) in [(TEXTS, 0), (OPINIONS, 2), (KEYS, 3), (DEAL_TIMES, 1)] {
        let copy = clean_copy(&exchange);
        copy.host.crash_on_write_skip(collection, "*", skip);
        for part in &parts {
            let input = ImportEvidenceInput { bundle: part.bundle.clone() };
            let _ = backup::import_evidence(&copy.host, input).await;
        }
        let hit = copy.host.was_crashed_write_hit();
        copy.host.restart();
        for part in &parts {
            import(&copy, part).await;
        }

        assert!(hit, "{collection} {skip}");
        assert_eq!(
            differences(&everything(&exchange).await, &everything(&copy).await),
            Vec::<String>::new(),
            "{collection} {skip}"
        );
    }
}
