//! What `exchange.counterparty-sets` answers.

use syneroym_roym_core::method::exchange::reputation::{CounterpartySet, CounterpartySetsInput};

use super::{
    super::{
        rows::{EvidenceRow, ROWS},
        sets,
    },
    support::{Exchange, code},
};

fn seed(exchange: &Exchange, publisher: &str, subject: &str, removed: u8) {
    let row = EvidenceRow {
        subject_did: subject.to_string(),
        publisher_did: publisher.to_string(),
        removed,
        ..EvidenceRow::default()
    };
    exchange.host.set_storage_row(ROWS, &format!("{publisher}|{subject}|{removed}"), &row);
}

async fn ask(exchange: &Exchange, dids: &[&str]) -> Vec<CounterpartySet> {
    let dids = dids.iter().map(|did| (*did).to_string()).collect();
    sets::counterparty_sets(&exchange.host, CounterpartySetsInput { dids })
        .await
        .expect("sets")
        .sets
}

#[tokio::test]
async fn both_directions_count_and_a_pair_counts_once() {
    let exchange = Exchange::new();
    seed(&exchange, "did:a", "did:b", 0);
    seed(&exchange, "did:b", "did:a", 0);
    seed(&exchange, "did:a", "did:c", 0);
    seed(&exchange, "did:d", "did:a", 0);
    seed(&exchange, "did:e", "did:a", 1);

    let sets = ask(&exchange, &["did:a", "did:nobody"]).await;

    assert_eq!(sets[0].counterparties, ["did:b", "did:c", "did:d"]);
    assert_eq!((sets[0].total, sets[0].truncated), (3, false));
    assert!(sets[1].counterparties.is_empty());
    assert_eq!((sets[1].total, sets[1].truncated), (0, false));
}

#[tokio::test]
async fn a_long_list_is_cut_and_says_so() {
    let exchange = Exchange::new();
    for n in 0..101 {
        seed(&exchange, &format!("did:p{n:03}"), "did:a", 0);
    }

    let sets = ask(&exchange, &["did:a"]).await;

    assert_eq!(sets[0].counterparties.len(), 100);
    assert_eq!((sets[0].total, sets[0].truncated), (101, true));
}

#[tokio::test]
async fn more_than_twenty_dids_are_refused() {
    let exchange = Exchange::new();
    let dids = vec!["did:a".to_string(); 21];

    let refused = sets::counterparty_sets(&exchange.host, CounterpartySetsInput { dids }).await;

    assert_eq!(code(&refused.unwrap_err()), "too-many-dids");
}
