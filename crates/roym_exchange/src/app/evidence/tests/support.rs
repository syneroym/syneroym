//! An exchange that can sign, the deals whose home it is, and the calls the
//! tests make on it.

use std::collections::HashMap;

use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use syneroym_app_host::{
    AppDataLayer,
    types::{data_layer::QueryOptions, invocation::CallerOrigin},
};
use syneroym_identity::Identity;
use syneroym_roym_core::{
    clock,
    deal::{CommitmentKind, transition::CommitmentState},
    envelope::Response,
    membership::{self, MembershipEvidence},
    method::{
        Reply,
        exchange::{
            opinions::{OpinionStateInput, OpinionStateOutput},
            reputation::{ReceiptOutput, WriteRecordInput},
        },
    },
    reputation::{
        check::{self, ExpectedReceipt},
        records::ExchangeReceiptPayload,
    },
    testing::{
        TestHost,
        deal::{DealFixture, EvidenceOptions, Party, record_id_of},
    },
    transaction::DealRole,
};

use super::super::{
    opinion_rows::OpinionRow,
    opinion_state, publish, receipts, report_final, respond,
    rows::{EvidenceRow, OPINIONS, ROWS, TextRow},
    withdraw, write_opinion,
};
use crate::app::{
    SETTINGS, SETTINGS_KEY, STATUS_CACHE,
    evidence::publishers,
    status_cache::{
        CacheRow, cache_key,
        tests::{member_did, signed_credential},
    },
};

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

    /// Publishes as a sender does: it sends again after the drive signed.
    pub(super) async fn publish(&self, envelope: &str) -> Result<String, String> {
        let mut reply = publish::publish(&self.host, input(envelope)).await;
        if self.signed_what_waited(&reply).await {
            reply = publish::publish(&self.host, input(envelope)).await;
        }
        outcome(reply, self, envelope)
    }

    pub(super) async fn respond(&self, envelope: &str) -> Result<String, String> {
        let mut reply = respond::respond(&self.host, input(envelope)).await;
        if self.signed_what_waited(&reply).await {
            reply = respond::respond(&self.host, input(envelope)).await;
        }
        outcome(reply, self, envelope)
    }

    pub(super) async fn withdraw(&self, envelope: &str) -> Result<String, String> {
        let mut reply = withdraw::withdraw(&self.host, input(envelope)).await;
        if self.signed_what_waited(&reply).await {
            reply = withdraw::withdraw(&self.host, input(envelope)).await;
        }
        reply.map(|output| output.receipt).map_err(|e| code(&e))
    }

    pub(super) async fn write_opinion(&self, envelope: &str) -> Result<String, String> {
        self.write_opinion_at(envelope, clock::now_secs()).await
    }

    /// Writes as the handler does when the clock says `now`.
    pub(super) async fn write_opinion_at(
        &self,
        envelope: &str,
        now: u64,
    ) -> Result<String, String> {
        let mut reply = write_opinion::write_at(&self.host, input(envelope), now).await;
        if self.signed_what_waited(&reply).await {
            reply = write_opinion::write_at(&self.host, input(envelope), now).await;
        }
        outcome(reply, self, envelope)
    }

    pub(super) async fn report_final(&self, envelope: &str) -> Result<String, String> {
        let mut reply = report_final::report_final(&self.host, input(envelope)).await;
        if self.signed_what_waited(&reply).await {
            reply = report_final::report_final(&self.host, input(envelope)).await;
        }
        outcome(reply, self, envelope)
    }

    /// Asks where the opinions of a deal stand, as `caller` does at `now`.
    pub(super) async fn state(
        &self,
        request: String,
        caller: &str,
        now: u64,
    ) -> Result<OpinionStateOutput, String> {
        self.host.set_caller_origin(CallerOrigin::Verified(caller.to_string()));
        let asked = OpinionStateInput { request };
        opinion_state::state_at(&self.host, asked, now).await.map_err(|e| code(&e))
    }

    /// The opinion rows, by the record id they hold now.
    pub(super) async fn opinions(&self) -> HashMap<String, OpinionRow> {
        self.stored::<OpinionRow>(OPINIONS)
            .await
            .into_values()
            .map(|row| (row.record_id.clone(), row))
            .collect()
    }

    /// Signs as the drive does, when the reply waits for a receipt.
    async fn signed_what_waited(&self, reply: &Reply<ReceiptOutput>) -> bool {
        if !matches!(reply, Err(e) if code(e) == "receipt-pending") {
            return false;
        }
        let mut warnings = Vec::new();
        receipts::sign_pending(&self.host, u64::MAX, &mut warnings).await;
        assert_eq!(warnings, Vec::<String>::new());
        true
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

pub(super) fn input(envelope: &str) -> WriteRecordInput {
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

/// A stored text with a signed receipt, for rows that a test writes itself.
pub(super) fn text_row(envelope: String, key: String) -> TextRow {
    let about = ExchangeReceiptPayload {
        record_id: String::new(),
        subject_did: String::new(),
        agreement: String::new(),
        received_at_secs: 0,
        exchange: EXCHANGE.to_string(),
    };
    TextRow { envelope, key, about, receipt: "signed".to_string(), unsigned: 0 }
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

/// Puts a member of `authority` in the cache with `copies` credentials.
pub(super) fn seed_pairs(exchange: &Exchange, authority: &Identity, member: &str, copies: usize) {
    let issuer = member_did(authority);
    let now = clock::now_secs();
    // It must still be valid when the page is read after the publication.
    let credential = signed_credential(authority, &issuer, member, now + 30 * 86_400, now - 10);
    let evidence = MembershipEvidence {
        credentials: vec![credential; copies],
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
