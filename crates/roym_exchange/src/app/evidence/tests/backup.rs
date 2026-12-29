//! The export of the evidence records in parts, and their import.

mod opinions;

use serde_json::{Value, json};
use syneroym_app_host::AppDataLayer;
use syneroym_roym_core::{
    deal::transition::CommitmentState,
    method::exchange::reputation::{
        EvidenceInput, ExportEvidenceInput, ExportEvidenceOutput, ImportEvidenceInput,
        ImportEvidenceOutput, RemoveSignerInput,
    },
    record::{Envelope, RecordDraft},
    reputation::records::{Target, WithdrawalLabel},
    testing::deal::{DealFixture, ResponseOptions, record_id_of},
    transaction::DealRole,
};

use super::{
    super::{
        backup, read, remove, retention,
        rows::{DealRecord, EvidenceRow, KEYS, KeyRow, Kind, REPLACED, ROWS, ReplacedRow, TEXTS},
    },
    support::{Exchange, by_writer, code, report, text_row},
};
use crate::app::{SETTINGS, SETTINGS_KEY, synorg};

/// An exchange of the same owner with nothing in it.
fn clean_copy(exchange: &Exchange) -> Exchange {
    let copy = Exchange::new();
    exchange.owner.install_on(&copy.host);
    Exchange { host: copy.host, owner: exchange.owner.clone() }
}

async fn export(exchange: &Exchange) -> Vec<ExportEvidenceOutput> {
    let mut parts = Vec::new();
    let mut cursor = None;
    loop {
        let input = ExportEvidenceInput { cursor };
        let part = backup::export_evidence(&exchange.host, input).await.expect("a part");
        cursor = part.next_cursor.clone();
        parts.push(part);
        if cursor.is_none() {
            return parts;
        }
    }
}

async fn import(exchange: &Exchange, part: &ExportEvidenceOutput) -> ImportEvidenceOutput {
    let input = ImportEvidenceInput { bundle: part.bundle.clone() };
    backup::import_evidence(&exchange.host, input).await.expect("imported")
}

async fn remove_signer(exchange: &Exchange, did: &str) {
    let input = RemoveSignerInput { signer_dids: vec![did.to_string()] };
    remove::remove_signer(&exchange.host, input).await.expect("removed");
}

/// One pass of the drive over what is left to delete.
async fn drive(exchange: &Exchange) {
    let settings = synorg::load_settings(&exchange.host).await.unwrap().unwrap();
    let deadline_ms = u64::MAX;
    retention::run(&exchange.host, &settings, deadline_ms, &mut Vec::new()).await;
}

async fn read_of(exchange: &Exchange, subject_did: &str) -> Value {
    let input = EvidenceInput { subject_did: subject_did.to_string(), ..EvidenceInput::default() };
    let answer = read::evidence(&exchange.host, input).await.expect("a page");
    serde_json::to_value(answer).unwrap()
}

/// A record with a response and a withdrawal.
async fn full_deal(exchange: &Exchange) -> (DealFixture, String) {
    let deal = exchange.deal().await;
    let evidence = by_writer(&deal, 1);
    exchange.publish(&evidence).await.unwrap();
    let response = deal.response(DealRole::Counterparty, ResponseOptions::default());
    exchange.respond(&response).await.unwrap();
    let withdrawal = deal.withdrawal(DealRole::QuoteAuthor, WithdrawalLabel::Forgiven);
    exchange.withdraw(&withdrawal).await.unwrap();
    (deal, evidence)
}

/// A key with a large text, which holds no list row.
fn large_key(exchange: &Exchange, signer: &DealFixture, n: u32) -> DealRecord {
    let deal = DealRecord {
        deal_key: format!("{n:04}{:060}", 0),
        publisher_did: signer.author.did.clone(),
        target: Target::Evidence,
    };
    let envelope = signer.author.sign_draft(RecordDraft {
        version: 1,
        record_type: "evidence".to_string(),
        subject: signer.counterparty.did.clone(),
        payload: json!({ "n": n, "padding": "x".repeat(60 * 1024) }),
        expires_at_secs: None,
        supersedes: None,
    });
    let record_id = Envelope::from_json(&envelope).unwrap().record_id().unwrap();
    let key = KeyRow {
        record_id: record_id.clone(),
        key: deal.key(),
        row_id: format!("row{n:04}"),
        removed_at_secs: None,
    };
    exchange.host.set_storage_row(KEYS, &deal.key_row_id(Kind::Record), &key);
    let text = text_row(envelope, deal.key());
    exchange.host.set_storage_row(TEXTS, &record_id, &text);
    deal
}

#[tokio::test]
async fn the_parts_give_the_same_records_on_a_clean_node() {
    let source = Exchange::new();
    let (deal, evidence) = full_deal(&source).await;
    for n in 0..20 {
        large_key(&source, &deal, n);
    }

    let parts = export(&source).await;
    assert!(parts.len() >= 3, "{}", parts.len());
    let target = clean_copy(&source);
    for part in &parts {
        assert!(serde_json::to_vec(&part.bundle).unwrap().len() < 1024 * 1024);
        assert_eq!(import(&target, part).await.skipped, 0);
    }

    for collection in [KEYS, ROWS, TEXTS, REPLACED] {
        assert_eq!(target.count(collection).await, source.count(collection).await, "{collection}");
    }
    let subject = &deal.counterparty.did;
    assert_eq!(read_of(&target, subject).await, read_of(&source, subject).await);
    assert!(target.rows().await.contains_key(&record_id_of(&evidence)));
    for part in &parts {
        assert_eq!(import(&target, part).await.imported, 0, "the same part again");
    }
}

#[tokio::test]
async fn a_damaged_part_and_a_part_of_another_owner_are_refused() {
    let source = Exchange::new();
    full_deal(&source).await;
    let parts = export(&source).await;

    let mut damaged = parts[0].bundle.clone();
    damaged.sections.get_mut(TEXTS).unwrap()[0]["payload"]["receipt"] = json!("changed");
    let cases = [
        (damaged, clean_copy(&source), "content hash does not match"),
        (parts[0].bundle.clone(), Exchange::new(), "bundle belongs to"),
    ];
    for (bundle, target, why) in cases {
        let refused = backup::import_evidence(&target.host, ImportEvidenceInput { bundle }).await;
        let refused = refused.unwrap_err();
        assert_eq!(code(&refused), "bundle-refused");
        let message = refused.error.expect("an error").message;
        assert!(message.contains(why), "{message}");
        assert_eq!(target.count(TEXTS).await, 0);
    }
}

#[tokio::test]
async fn a_cursor_from_somewhere_else_is_refused() {
    let exchange = Exchange::new();
    let input = ExportEvidenceInput { cursor: Some("x".to_string()) };

    let refused = backup::export_evidence(&exchange.host, input).await.unwrap_err();

    assert_eq!(code(&refused), "bad-cursor");
}

#[tokio::test]
async fn a_key_with_many_replaced_ids_goes_over_several_parts() {
    let source = Exchange::new();
    let (deal, _) = work_deal_with_record(&source).await;
    let key = large_key(&source, &deal, 1).key();
    for n in 0..6_000 {
        let row = ReplacedRow { key: key.clone(), by: format!("rec_{n:064}") };
        source.host.set_storage_row(REPLACED, &format!("rec_{n:064}"), &row);
    }

    let parts = export(&source).await;

    assert!(parts.len() >= 2, "{}", parts.len());
    let target = clean_copy(&source);
    for part in &parts {
        assert!(serde_json::to_vec(&part.bundle).unwrap().len() < 1024 * 1024);
        import(&target, part).await;
    }
    assert_eq!(target.count(REPLACED).await, 6_000);
    assert_eq!(target.count(KEYS).await, source.count(KEYS).await);
}

/// A deal with one published record, and the envelope that was published. A
/// second signing gives another envelope when a second has passed.
async fn work_deal_with_record(exchange: &Exchange) -> (DealFixture, String) {
    let deal = exchange.deal().await;
    let envelope = by_writer(&deal, 1);
    exchange.publish(&envelope).await.unwrap();
    (deal, envelope)
}

#[tokio::test]
async fn an_import_brings_back_nothing_that_was_removed_or_replaced() {
    let source = Exchange::new();
    let (deal, first) = work_deal_with_record(&source).await;
    let mut options = report(&deal, 2, CommitmentState::Claimed);
    options.supersedes = Some(record_id_of(&first));
    source.publish(&deal.evidence(DealRole::QuoteAuthor, options)).await.unwrap();
    let parts = export(&source).await;

    let target = clean_copy(&source);
    let deal = target.listed(deal).await;
    for part in &parts {
        import(&target, part).await;
    }
    assert_eq!(target.publish(&first).await.unwrap_err(), "superseded");

    // A node that removed the record keeps it removed.
    let removed = clean_copy(&source);
    let deal = removed.listed(deal).await;
    let (id, mut key) =
        source.stored::<KeyRow>(KEYS).await.into_iter().next().expect("the key row");
    key.removed_at_secs = Some(1);
    removed.host.set_storage_row(KEYS, &id, &key);
    for part in &parts {
        assert!(import(&removed, part).await.skipped > 0);
    }
    assert_eq!(removed.count(TEXTS).await, 0);
    assert_eq!(removed.publish(&by_writer(&deal, 1)).await.unwrap_err(), "already-removed");
}

#[tokio::test]
async fn a_node_that_is_no_exchange_exports_one_empty_part() {
    let exchange = Exchange::new();
    AppDataLayer::delete(&exchange.host, SETTINGS.to_string(), SETTINGS_KEY.to_string())
        .await
        .unwrap();

    let parts = export(&exchange).await;

    assert_eq!(parts.len(), 1);
    assert!(parts[0].bundle.sections.values().all(Vec::is_empty));
}

#[tokio::test]
async fn an_import_stores_no_text_of_a_removed_signer() {
    let source = Exchange::new();
    let (deal, _) = full_deal(&source).await;
    let parts = export(&source).await;

    // A new node has the marker before the parts, as in a restore. The record
    // and the withdrawal are the publisher's, the response is the subject's.
    let cases = [(&deal.author.did, 1, (1, 0)), (&deal.counterparty.did, 2, (0, 1))];
    for (did, kept, flags) in cases {
        let target = clean_copy(&source);
        remove_signer(&target, did).await;
        for part in &parts {
            assert!(import(&target, part).await.skipped > 0);
        }
        assert_eq!(target.count(TEXTS).await, kept);
        drive(&target).await;
        let rows = target.stored::<EvidenceRow>(ROWS).await;
        assert!(rows.values().all(|row| (row.removed, row.response_removed) == flags));
    }

    // The node that removed the signer takes parts that it made before.
    remove_signer(&source, &deal.author.did).await;
    for part in &parts {
        import(&source, part).await;
    }
    drive(&source).await;
    assert_eq!(source.count(TEXTS).await, 1);
}
