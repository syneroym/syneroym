//! An exchange that can sign, the deals whose home it is, and the calls the
//! tests make on it.

use std::collections::HashMap;

use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use syneroym_app_host::{AppDataLayer, types::data_layer::QueryOptions};
use syneroym_roym_core::{
    clock,
    deal::{CommitmentKind, transition::CommitmentState},
    envelope::Response,
    method::{
        Reply,
        exchange::reputation::{ReceiptOutput, WriteRecordInput},
    },
    reputation::check::{self, ExpectedReceipt},
    testing::{
        TestHost,
        deal::{DealFixture, EvidenceOptions, Party, record_id_of},
    },
    transaction::DealRole,
};

use super::super::{
    publish, respond,
    rows::{EvidenceRow, ROWS},
    withdraw,
};
use crate::app::{SETTINGS, SETTINGS_KEY, evidence::publishers};

pub(super) const EXCHANGE: &str = "did:key:zExchange";

pub(super) struct Exchange {
    pub host: TestHost,
    pub owner: Party,
}

impl Exchange {
    /// An exchange with settings and a signing certificate.
    pub(super) fn new() -> Self {
        let host = TestHost::default();
        let owner = Party::new();
        host.set_service_id(EXCHANGE);
        host.set_now(clock::now_secs());
        owner.install_on(&host);
        let exchange = Self { host, owner };
        exchange.set_settings(json!({}));
        exchange
    }

    /// Stores settings with an open policy, with `change` over them.
    pub(super) fn set_settings(&self, change: Value) {
        let mut settings = json!({
            "name": "Guild",
            "retention_secs": 2_592_000,
            "policy": { "mode": "open" },
        });
        for (name, value) in change.as_object().into_iter().flatten() {
            settings[name] = value.clone();
        }
        self.host.set_storage_row(SETTINGS, SETTINGS_KEY, &settings);
    }

    /// A deal of this exchange whose writer has a publication here.
    pub(super) async fn listed(&self, deal: DealFixture) -> DealFixture {
        publishers::note(&self.host, &deal.author.did, clock::now_secs()).await;
        deal
    }

    /// One piece of work from each party, at this exchange.
    pub(super) async fn deal(&self) -> DealFixture {
        self.listed(work_deal()).await
    }

    pub(super) async fn publish(&self, envelope: &str) -> Result<String, String> {
        outcome(publish::publish(&self.host, input(envelope)).await, self, envelope)
    }

    pub(super) async fn respond(&self, envelope: &str) -> Result<String, String> {
        outcome(respond::respond(&self.host, input(envelope)).await, self, envelope)
    }

    pub(super) async fn withdraw(&self, envelope: &str) -> Result<String, String> {
        let reply = withdraw::withdraw(&self.host, input(envelope)).await;
        reply.map(|output| output.receipt).map_err(|e| code(&e))
    }

    /// The list rows, by the record id they hold now.
    pub(super) async fn rows(&self) -> HashMap<String, EvidenceRow> {
        self.stored::<EvidenceRow>(ROWS)
            .await
            .into_values()
            .map(|row| (row.record_id.clone(), row))
            .collect()
    }

    pub(super) async fn stored<T: DeserializeOwned>(&self, collection: &str) -> HashMap<String, T> {
        let everything = QueryOptions { filter: None, limit: None, cursor: None };
        AppDataLayer::query(&self.host, collection.to_string(), everything)
            .await
            .unwrap()
            .records
            .into_iter()
            .map(|row| (row.id, serde_json::from_slice(&row.payload).unwrap()))
            .collect()
    }

    pub(super) async fn count(&self, collection: &str) -> usize {
        self.stored::<Value>(collection).await.len()
    }
}

fn input(envelope: &str) -> WriteRecordInput {
    WriteRecordInput { envelope: envelope.to_string() }
}

/// The receipt, checked, or the code of the refusal.
fn outcome(
    reply: Reply<ReceiptOutput>,
    exchange: &Exchange,
    envelope: &str,
) -> Result<String, String> {
    let receipt = reply.map_err(|e| code(&e))?.receipt;
    let expect = ExpectedReceipt {
        record_id: &record_id_of(envelope),
        exchange: EXCHANGE,
        issuer_did: &exchange.owner.did,
    };
    check::check_receipt(&receipt, &expect, clock::now_secs() + 60).expect("a good receipt");
    Ok(receipt)
}

/// The `data.code` of a refusal.
pub(super) fn code(response: &Response) -> String {
    let error = response.error.as_ref().expect("an error");
    let data = error.data.as_ref().and_then(|data| data["code"].as_str());
    data.unwrap_or(&error.message).to_string()
}

pub(super) fn work_deal() -> DealFixture {
    DealFixture::new(
        EXCHANGE,
        &[
            (DealRole::QuoteAuthor, CommitmentKind::Fulfilment),
            (DealRole::Counterparty, CommitmentKind::Fulfilment),
        ],
    )
}

/// The writer's options with its report at `seq` and both commitments in
/// `state`.
pub(super) fn report(deal: &DealFixture, seq: u32, state: CommitmentState) -> EvidenceOptions {
    EvidenceOptions {
        records: vec![deal.snapshot(seq, &deal.all(state))],
        ..EvidenceOptions::default()
    }
}

/// The writer's evidence record with a report at `seq`.
pub(super) fn by_writer(deal: &DealFixture, seq: u32) -> String {
    deal.evidence(DealRole::QuoteAuthor, report(deal, seq, CommitmentState::Claimed))
}
