//! What `exchange.publish-evidence` takes and refuses.

use serde_json::json;
use syneroym_app_host::AppDataLayer;
use syneroym_roym_core::{
    clock,
    deal::{CommitmentKind, transition::CommitmentState},
    method::exchange::reputation::WriteRecordInput,
    signing::{CERTIFICATE_ID, CERTIFICATES, StoredCertificate},
    testing::deal::{DealFixture, EvidenceOptions, record_id_of},
    transaction::DealRole,
};

use super::{
    super::rows::{KEYS, ROWS, TEXTS},
    support::{Exchange, by_writer, report, work_deal},
};
use crate::app::{
    WIRE_SLOTS,
    evidence::{publish, publishers},
};

#[tokio::test]
async fn each_party_publishes_one_record() {
    let exchange = Exchange::new();
    let deal = exchange.deal().await;
    let writers = by_writer(&deal, 1);
    let others = deal.evidence(DealRole::Counterparty, EvidenceOptions::default());

    exchange.publish(&writers).await.expect("the writer's record");
    exchange.publish(&others).await.expect("a record with no report");

    let rows = exchange.rows().await;
    assert_eq!(rows.len(), 2);
    let own = &rows[&record_id_of(&writers)];
    assert_eq!(own.subject_did, deal.counterparty.did);
    assert_eq!(own.publisher_did, deal.author.did);
    assert_eq!((own.withdrawn, own.removed), (0, 0));
    assert_eq!(own.snapshot_seq, Some(1));
    assert_eq!(rows[&record_id_of(&others)].snapshot_seq, None);
}

#[tokio::test]
async fn a_refused_record_stores_nothing_and_uses_no_budget() {
    let exchange = Exchange::new();
    let unlisted = work_deal();
    let deal = exchange.deal().await;
    let mut not_received = report(&deal, 1, CommitmentState::Claimed);
    not_received.not_received = vec!["c1".to_string()];
    let elsewhere = work_deal_elsewhere();

    let cases = [
        (by_writer(&unlisted, 1), "no-publication-here"),
        (deal.evidence(DealRole::QuoteAuthor, EvidenceOptions::default()), "snapshot-missing"),
        (deal.evidence(DealRole::QuoteAuthor, not_received), "not-received-invalid"),
        (by_writer(&elsewhere, 1), "not-home-exchange"),
        ("{}".to_string(), "record-refused"),
    ];
    for (envelope, expected) in cases {
        assert_eq!(exchange.publish(&envelope).await.unwrap_err(), expected);
    }

    for collection in [ROWS, KEYS, TEXTS, WIRE_SLOTS] {
        assert_eq!(exchange.count(collection).await, 0, "{collection}");
    }
}

#[tokio::test]
async fn either_party_listed_here_is_enough() {
    let exchange = Exchange::new();
    let deal = work_deal();
    publishers::note(&exchange.host, &deal.counterparty.did, clock::now_secs()).await;

    exchange.publish(&by_writer(&deal, 1)).await.expect("the subject is listed here");
}

fn work_deal_elsewhere() -> DealFixture {
    DealFixture::new("did:key:zElsewhere", &[(DealRole::QuoteAuthor, CommitmentKind::Fulfilment)])
}

#[tokio::test]
async fn each_state_of_a_commitment_that_was_not_received() {
    let states = [
        CommitmentState::Claimed,
        CommitmentState::Fulfilled,
        CommitmentState::Cancelled,
        CommitmentState::Promised,
    ];
    for state in states {
        let exchange = Exchange::new();
        let deal = exchange.deal().await;
        // The counterparty did not receive what the writer gives.
        let mut options = report(&deal, 1, state);
        options.not_received = vec!["c1".to_string()];
        if state == CommitmentState::Promised {
            // With no sign of progress, the giver's own claim is needed.
            options.records.push(deal.claim(0));
        }
        let envelope = deal.evidence(DealRole::Counterparty, options);

        exchange.publish(&envelope).await.unwrap_or_else(|code| panic!("{state:?}: {code}"));

        assert_eq!(exchange.rows().await[&record_id_of(&envelope)].with_not_received, 1);
    }
}

#[tokio::test]
async fn with_no_way_to_sign_nothing_is_stored() {
    for expired in [false, true] {
        let exchange = Exchange::new();
        let deal = exchange.deal().await;
        if expired {
            let mut certificate =
                exchange.stored::<StoredCertificate>(CERTIFICATES).await[CERTIFICATE_ID].clone();
            certificate.expires_at_secs = 1;
            exchange.host.set_storage_row(CERTIFICATES, CERTIFICATE_ID, &certificate);
        } else {
            AppDataLayer::delete(
                &exchange.host,
                CERTIFICATES.to_string(),
                CERTIFICATE_ID.to_string(),
            )
            .await
            .unwrap();
        }
        let envelope = by_writer(&deal, 1);

        let reply =
            publish::publish(&exchange.host, WriteRecordInput { envelope }).await.unwrap_err();

        let error = reply.error.unwrap();
        assert_eq!(error.message, "retry-later");
        let expected = if expired { "signing-certificate-expired" } else { "signing-not-enrolled" };
        assert_eq!(exchange.count(WIRE_SLOTS).await, 0, "no day's write is used up");
        assert_eq!(error.data.unwrap(), json!({ "code": expected }));
        for collection in [ROWS, KEYS, TEXTS] {
            assert_eq!(exchange.count(collection).await, 0, "{collection}");
        }
    }
}
