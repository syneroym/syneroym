//! The limits of a day and of the store, two writes at once, and the rule that
//! only members publish.

use serde_json::json;
use syneroym_identity::Identity;
use syneroym_roym_core::{
    clock,
    deal::transition::CommitmentState,
    exchange::STATUS_STALE_SECS,
    membership::{self, MembershipEvidence},
    reputation::records::{Target, deal_key},
    testing::deal::{DealFixture, record_id_of},
    transaction::DealRole,
    wire_slot::{CounterRow, DAY_SECS, counter_key},
};

use super::{
    super::{
        limits::{DAILY_ALL, DAILY_PER_SIGNER, MAX_EVIDENCE_RECORDS},
        rows::{DealRecord, EvidenceRow, ROWS, TEXTS},
        store::{self, Fields, Write},
    },
    support::{Exchange, by_writer, report},
};
use crate::app::{
    AUTHORITY_STATE, STATUS_CACHE, WIRE_SLOTS,
    status_cache::{
        AuthorityState, CacheRow, cache_key,
        tests::{member_did, signed_credential},
    },
};

pub(super) fn set_day_count(exchange: &Exchange, key: &str, n: u64) {
    let bucket = clock::now_secs() / DAY_SECS;
    exchange.host.set_storage_row(WIRE_SLOTS, &counter_key(key, bucket), &CounterRow { n });
}

#[tokio::test]
async fn the_writes_of_one_day_are_limited() {
    for (key_of_signer, limit) in [(true, DAILY_PER_SIGNER), (false, DAILY_ALL)] {
        let exchange = Exchange::new();
        let deal = exchange.deal().await;
        let key = if key_of_signer {
            format!("day:evidence:{}", deal.author.did)
        } else {
            "day:evidence-all".to_string()
        };
        set_day_count(&exchange, &key, limit - 1);
        let first = by_writer(&deal, 1);

        exchange.publish(&first).await.expect("the last write of the day");

        let mut options = report(&deal, 2, CommitmentState::Claimed);
        options.supersedes = Some(record_id_of(&first));
        let second = deal.evidence(DealRole::QuoteAuthor, options);
        assert_eq!(exchange.publish(&second).await.unwrap_err(), "rate-limited", "{key}");
        exchange.publish(&first).await.expect("sending again uses no budget");
    }
}

fn fill_store(exchange: &Exchange, held: u64) {
    for n in 0..held {
        let row = EvidenceRow::default();
        exchange.host.set_storage_row(ROWS, &format!("row-{n:06}"), &row);
    }
}

#[tokio::test]
async fn a_full_store_takes_a_replacement_and_no_new_record() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let first = by_writer(&deal, 1);
    exchange.publish(&first).await.unwrap();
    fill_store(&exchange, MAX_EVIDENCE_RECORDS - 1);

    let other = exchange.deal().await;
    assert_eq!(exchange.publish(&by_writer(&other, 1)).await.unwrap_err(), "store-full");

    let mut options = report(&deal, 2, CommitmentState::Claimed);
    options.supersedes = Some(record_id_of(&first));
    let second = deal.evidence(DealRole::QuoteAuthor, options);
    exchange.publish(&second).await.expect("a replacement takes no room");
}

/// A write that passed every check before another one won its place.
fn late_write<'a>(deal: &DealFixture, envelope: &'a str, replaces: Option<String>) -> Write<'a> {
    let subject_did = deal.counterparty.did.clone();
    let publisher_did = deal.author.did.clone();
    let deal_key = deal_key(&deal.agreement, &publisher_did, &subject_did);
    let record_id = record_id_of(envelope);
    Write {
        deal: DealRecord { deal_key, publisher_did, target: Target::Evidence },
        envelope,
        subject_did: subject_did.clone(),
        agreement: deal.agreement.clone(),
        replaces,
        row_id: None,
        fields: Fields::Evidence {
            subject_did,
            agreement: deal.agreement.clone(),
            record_id,
            snapshot_seq: Some(9),
            not_received: Vec::new(),
        },
    }
}

#[tokio::test]
async fn of_two_writes_at_once_the_loser_gets_no_receipt() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let winner = by_writer(&deal, 1);
    let loser = by_writer(&deal, 2);
    exchange.publish(&winner).await.unwrap();

    let refused =
        store::commit(&exchange.host, late_write(&deal, &loser, None), clock::now_secs()).await;

    assert_eq!(refused.unwrap_err().error.unwrap().message, "retry-later");
    assert_eq!(exchange.count(TEXTS).await, 1, "the loser leaves no text");
    assert_eq!(exchange.publish(&loser).await.unwrap_err(), "not-latest");
    assert!(exchange.rows().await.contains_key(&record_id_of(&winner)));
}

#[tokio::test]
async fn of_two_replacements_at_once_one_wins() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let first = by_writer(&deal, 1);
    exchange.publish(&first).await.unwrap();
    let replacement = |seq: u32| {
        let mut options = report(&deal, seq, CommitmentState::Claimed);
        options.supersedes = Some(record_id_of(&first));
        deal.evidence(DealRole::QuoteAuthor, options)
    };
    let (winner, loser) = (replacement(2), replacement(3));
    exchange.publish(&winner).await.unwrap();

    let write = late_write(&deal, &loser, Some(record_id_of(&first)));
    let refused = store::commit(&exchange.host, write, clock::now_secs()).await;

    assert_eq!(refused.unwrap_err().error.unwrap().message, "retry-later");
    assert_eq!(exchange.count(TEXTS).await, 1);
    assert_eq!(exchange.publish(&loser).await.unwrap_err(), "not-latest");
    assert!(exchange.rows().await.contains_key(&record_id_of(&winner)));
}

pub(super) fn members_only(issuer: &str) -> serde_json::Value {
    json!({
        "evidence_members_only": true,
        "policy": {
            "mode": "open",
            "authorities": [{ "address": "did:key:zAuthority", "issuer_did": issuer }],
        },
    })
}

pub(super) fn seed_member(exchange: &Exchange, authority: &Identity, member: &str) {
    let issuer = member_did(authority);
    let now = clock::now_secs();
    let evidence = MembershipEvidence {
        credentials: vec![signed_credential(authority, &issuer, member, now + 10_000, now - 10)],
        ..MembershipEvidence::default()
    };
    let summary = membership::listed_window_summary(&evidence, &issuer, member, now);
    let row = CacheRow {
        issuer_did: issuer.clone(),
        member_did: member.to_string(),
        evidence,
        authority_updated_at_secs: now,
        read_at_secs: now,
        listed_windows_synced: true,
        valid_from_secs: summary.valid_from_secs,
        valid_until_secs: summary.valid_until_secs,
        intent_suspensions: summary.intent_suspensions,
    };
    exchange.host.set_storage_row(STATUS_CACHE, &cache_key(&issuer, member), &row);
}

#[tokio::test]
async fn with_members_only_a_member_publishes_and_a_stranger_does_not() {
    let exchange = Exchange::new();
    let authority = Identity::generate().unwrap();
    exchange.set_settings(members_only(&member_did(&authority)));
    let deal = exchange.deal().await;
    let envelope = by_writer(&deal, 1);

    assert_eq!(exchange.publish(&envelope).await.unwrap_err(), "members-only");
    assert_eq!(exchange.count(WIRE_SLOTS).await, 0, "a refused record uses no budget");

    seed_member(&exchange, &authority, &deal.author.did);
    exchange.publish(&envelope).await.expect("a member");
}

#[tokio::test]
async fn a_member_of_an_authority_that_stopped_answering_does_not_publish() {
    let exchange = Exchange::new();
    let authority = Identity::generate().unwrap();
    let issuer = member_did(&authority);
    exchange.set_settings(members_only(&issuer));
    let deal = exchange.deal().await;
    seed_member(&exchange, &authority, &deal.author.did);
    let mut state = AuthorityState::new(&issuer, 0);
    state.first_seen_secs = None;
    state.last_ok_secs = Some(clock::now_secs() - STATUS_STALE_SECS - 1);
    exchange.host.set_storage_row(AUTHORITY_STATE, &issuer, &state);

    let envelope = by_writer(&deal, 1);
    assert_eq!(exchange.publish(&envelope).await.unwrap_err(), "members-only");
}
