//! The one way a record is written, and the repair of a write that a crash cut
//! short. All kinds are written in the same order: the text, then the row that
//! decides which record counts, then the list row.

mod opinion;

use std::{fmt, mem};

use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use syneroym_app_host::{AppDataLayer, AppHost};
use syneroym_roym_core::{
    admit, clock,
    envelope::Response,
    presentation::{self, PresentationView},
    reputation::{
        check::{self, OpenedEvidence, OpenedOpinion, OpenedResponse},
        records::{ExchangeReceiptPayload, Target},
    },
    wire_slot,
};

use super::{
    super::get_json,
    opinion_rows::OpinionRow,
    receipts,
    rows::{
        DealRecord, EvidenceRow, KEYS, KeyRow, Kind, ListedRow, REPLACED, ROWS, ReplacedRow, TEXTS,
        TextRow,
    },
};

/// What one record writes into the list row. Each kind owns its own fields, so
/// a write never removes what another one just wrote.
#[derive(Debug, Clone)]
pub(super) enum Fields {
    Evidence {
        subject_did: String,
        agreement: String,
        record_id: String,
        snapshot_seq: Option<u32>,
        not_received: Vec<String>,
    },
    Opinion {
        subject_did: String,
        agreement: String,
        record_id: String,
        rating: Option<u8>,
    },
    Response {
        record_id: String,
        for_record_id: String,
        snapshot_seq: Option<u32>,
    },
    Withdrawal {
        record_id: String,
        for_record_id: String,
    },
}

impl Fields {
    pub(super) fn evidence(opened: &OpenedEvidence, view: &PresentationView) -> Self {
        Self::Evidence {
            subject_did: opened.payload.subject_did.clone(),
            agreement: opened.payload.agreement.clone(),
            record_id: opened.record_id.clone(),
            snapshot_seq: view.snapshot.as_ref().map(|snapshot| snapshot.seq),
            not_received: opened.payload.not_received.clone(),
        }
    }

    pub(super) fn opinion(opened: &OpenedOpinion) -> Self {
        Self::Opinion {
            subject_did: opened.payload.subject_did.clone(),
            agreement: opened.payload.agreement.clone(),
            record_id: opened.record_id.clone(),
            rating: opened.payload.rating,
        }
    }

    pub(super) fn response(
        opened: &OpenedResponse,
        view: &PresentationView,
        for_record_id: &str,
    ) -> Self {
        Self::Response {
            record_id: opened.record_id.clone(),
            for_record_id: for_record_id.to_string(),
            snapshot_seq: view.snapshot.as_ref().map(|snapshot| snapshot.seq),
        }
    }

    fn kind(&self) -> Kind {
        match self {
            Self::Evidence { .. } | Self::Opinion { .. } => Kind::Record,
            Self::Response { .. } => Kind::Response,
            Self::Withdrawal { .. } => Kind::Withdrawal,
        }
    }

    fn record_id(&self) -> &str {
        match self {
            Self::Evidence { record_id, .. }
            | Self::Opinion { record_id, .. }
            | Self::Response { record_id, .. }
            | Self::Withdrawal { record_id, .. } => record_id,
        }
    }

    /// The list row of the first record of a deal and publisher. `None` for
    /// the other kinds, which only add to a row.
    fn first_row(
        &self,
        deal: &DealRecord,
        received_at: u64,
    ) -> Result<Option<Value>, serde_json::Error> {
        let row = match self {
            Self::Evidence { subject_did, agreement, record_id, snapshot_seq, not_received } => {
                serde_json::to_value(EvidenceRow {
                    subject_did: subject_did.clone(),
                    publisher_did: deal.publisher_did.clone(),
                    agreement: agreement.clone(),
                    key: deal.key(),
                    record_id: record_id.clone(),
                    received_at_secs: received_at,
                    first_received_at_secs: received_at,
                    snapshot_seq: *snapshot_seq,
                    with_not_received: u8::from(!not_received.is_empty()),
                    not_received: not_received.clone(),
                    ..EvidenceRow::default()
                })?
            }
            Self::Opinion { subject_did, agreement, record_id, rating } => {
                serde_json::to_value(OpinionRow {
                    subject_did: subject_did.clone(),
                    publisher_did: deal.publisher_did.clone(),
                    agreement: agreement.clone(),
                    key: deal.key(),
                    record_id: record_id.clone(),
                    received_at_secs: received_at,
                    first_received_at_secs: received_at,
                    rating: *rating,
                    ..OpinionRow::default()
                })?
            }
            Self::Response { .. } | Self::Withdrawal { .. } => return Ok(None),
        };
        Ok(Some(row))
    }

    /// The merge patch for a row that exists. A `null` clears a field that the
    /// new record no longer has.
    fn patch(&self, previous: &ListedRow, received_at: u64) -> Value {
        match self {
            Self::Evidence { record_id, snapshot_seq, not_received, .. } => {
                let mut patch = json!({
                    "record_id": record_id,
                    "received_at_secs": received_at,
                    "snapshot_seq": snapshot_seq,
                    "not_received": not_received,
                    "with_not_received": u8::from(!not_received.is_empty()),
                });
                if !same_set(&previous.not_received, not_received) {
                    patch["not_received_changed_at_secs"] = json!(received_at);
                }
                patch
            }
            Self::Opinion { record_id, rating, .. } => json!({
                "record_id": record_id,
                "received_at_secs": received_at,
                "rating": rating,
            }),
            Self::Response { record_id, for_record_id, snapshot_seq } => json!({
                "response_record_id": record_id,
                "response_received_at_secs": received_at,
                "response_for_record_id": for_record_id,
                "response_snapshot_seq": snapshot_seq,
            }),
            Self::Withdrawal { record_id, for_record_id } => json!({
                "withdrawal_record_id": record_id,
                "withdrawal_received_at_secs": received_at,
                "withdrawal_for_record_id": for_record_id,
                "withdrawn": 1,
            }),
        }
    }
}

fn same_set(a: &[String], b: &[String]) -> bool {
    a.len() == b.len() && a.iter().all(|id| b.contains(id))
}

pub(super) fn retry_later(code: &str) -> Response {
    Response::invalid_params("retry-later").with_data(json!({ "code": code }))
}

pub(super) async fn read<H: AppHost, T: DeserializeOwned>(
    host: &H,
    collection: &str,
    id: &str,
) -> Result<Option<T>, Response> {
    get_json(host, collection, id).await.map_err(Response::internal_error)
}

pub(super) async fn patch<H: AppHost>(
    host: &H,
    collection: &str,
    id: &str,
    patch: &Value,
) -> Result<(), Response> {
    AppDataLayer::patch(
        host,
        collection.to_string(),
        id.to_string(),
        patch.to_string().into_bytes(),
    )
    .await
    .map_err(|e| Response::internal_error(e.to_string()))
}

/// Deleting a row that is not there is not an error.
pub(super) async fn delete<H: AppHost>(
    host: &H,
    collection: &str,
    id: &str,
) -> Result<(), Response> {
    AppDataLayer::delete(host, collection.to_string(), id.to_string())
        .await
        .map_err(|e| Response::internal_error(e.to_string()))
}

/// Creates the row, or answers `false` when the id is taken.
pub(super) async fn create<H: AppHost, T: Serialize>(
    host: &H,
    collection: &str,
    id: &str,
    row: &T,
) -> Result<bool, Response> {
    let bytes = wire_slot::row_bytes(row).map_err(Response::internal_error)?;
    let taken = wire_slot::create_rows(host, collection, vec![(id.to_string(), bytes)])
        .await
        .map_err(Response::internal_error)?;
    Ok(taken.is_none())
}

/// The stored receipt of a record, when its text is kept.
pub(super) async fn receipt_of<H: AppHost>(host: &H, record_id: &str) -> Result<String, Response> {
    let text = read::<H, TextRow>(host, TEXTS, record_id)
        .await?
        .ok_or_else(|| Response::internal_error("a current record has no stored text"))?;
    receipts::answer(&text)
}

pub(super) async fn text_of<H: AppHost>(host: &H, record_id: &str) -> Result<String, Response> {
    kept_text(host, record_id)
        .await?
        .ok_or_else(|| Response::internal_error("a current record has no stored text"))
}

/// The text of a record, or `None` when it was deleted or emptied.
pub(super) async fn kept_text<H: AppHost>(
    host: &H,
    record_id: &str,
) -> Result<Option<String>, Response> {
    let text = read::<H, TextRow>(host, TEXTS, record_id).await?;
    Ok(text.map(|row| row.envelope).filter(|envelope| !envelope.is_empty()))
}

pub(super) async fn row<H: AppHost>(
    host: &H,
    row_id: &str,
) -> Result<Option<EvidenceRow>, Response> {
    read(host, ROWS, row_id).await
}

pub(super) async fn is_replaced<H: AppHost>(host: &H, record_id: &str) -> Result<bool, Response> {
    Ok(read::<H, ReplacedRow>(host, REPLACED, record_id).await?.is_some())
}

/// Keeps the text. The row of the first write stays, with its receive time.
async fn keep_text<H: AppHost>(
    host: &H,
    record_id: &str,
    text: TextRow,
) -> Result<TextRow, Response> {
    if create(host, TEXTS, record_id, &text).await? {
        return Ok(text);
    }
    read(host, TEXTS, record_id)
        .await?
        .ok_or_else(|| Response::internal_error("the stored text disappeared"))
}

/// One record to store, after every check passed.
pub(super) struct Write<'a> {
    pub deal: DealRecord,
    pub envelope: &'a str,
    pub subject_did: String,
    pub agreement: String,
    /// The stored record id that this one replaces.
    pub replaces: Option<String>,
    /// The list row of the deal, when an evidence record is stored already.
    pub row_id: Option<String>,
    pub fields: Fields,
}

/// Passes only one of two writes of the same place. The loser drops its own
/// text and gets no receipt; its next try sees the winner.
async fn claim<H: AppHost>(host: &H, write: &Write<'_>, row_id: &str) -> Result<(), Response> {
    let record_id = write.fields.record_id();
    let key = write.deal.key();
    let winner = match &write.replaces {
        Some(old) => {
            let replaced = ReplacedRow { key, by: record_id.to_string() };
            if create(host, REPLACED, old, &replaced).await? {
                return Ok(());
            }
            read::<H, ReplacedRow>(host, REPLACED, old).await?.map(|row| row.by)
        }
        None => {
            let key_row_id = write.deal.key_row_id(write.fields.kind());
            let key_row = KeyRow {
                record_id: record_id.to_string(),
                key,
                row_id: row_id.to_string(),
                removed_at_secs: None,
            };
            if create(host, KEYS, &key_row_id, &key_row).await? {
                return Ok(());
            }
            read::<H, KeyRow>(host, KEYS, &key_row_id).await?.map(|row| row.record_id)
        }
    };
    if winner.as_deref() == Some(record_id) {
        return Ok(());
    }
    delete(host, TEXTS, record_id).await?;
    Err(retry_later("retry-later"))
}

/// Writes the list row. `kept` is an earlier version of an opinion that stays
/// readable beside the new one.
async fn write_row<H: AppHost>(
    host: &H,
    deal: &DealRecord,
    row_id: &str,
    fields: &Fields,
    received_at: u64,
    kept: Option<&str>,
) -> Result<(), Response> {
    let list = deal.list();
    let first =
        fields.first_row(deal, received_at).map_err(|e| Response::internal_error(e.to_string()))?;
    match (read::<H, ListedRow>(host, list, row_id).await?, first) {
        (Some(previous), _) => {
            let mut changes = fields.patch(&previous, received_at);
            if let Some(kept) = kept {
                changes["first_record_id"] = json!(kept);
            }
            patch(host, list, row_id, &changes).await
        }
        (None, Some(first)) => create(host, list, row_id, &first).await.map(|_| ()),
        (None, None) => Err(Response::internal_error("the list row is missing")),
    }
}

/// Stores the record. The first answer for a new record is that its receipt is
/// not signed yet.
pub(super) async fn commit<H: AppHost>(
    host: &H,
    write: Write<'_>,
    now: u64,
) -> Result<String, Response> {
    let record_id = write.fields.record_id().to_string();
    let about = ExchangeReceiptPayload {
        record_id: record_id.clone(),
        subject_did: write.subject_did.clone(),
        agreement: write.agreement.clone(),
        received_at_secs: now,
        exchange: admit::service_id(host).await,
    };
    let text = TextRow {
        envelope: write.envelope.to_string(),
        key: write.deal.key(),
        about,
        receipt: String::new(),
        unsigned: 1,
    };
    let text = keep_text(host, &record_id, text).await?;
    let received_at = text.about.received_at_secs;
    let row_id = write.row_id.clone().unwrap_or_else(|| write.deal.row_id(received_at));
    claim(host, &write, &row_id).await?;
    let kept = match &write.replaces {
        Some(old) => {
            opinion::kept_first(host, &write.deal, write.fields.kind(), old, received_at).await?
        }
        None => None,
    };
    write_row(host, &write.deal, &row_id, &write.fields, received_at, kept.as_deref()).await?;
    if let Some(old) = &write.replaces {
        let key_row_id = write.deal.key_row_id(write.fields.kind());
        patch(host, KEYS, &key_row_id, &json!({ "record_id": record_id })).await?;
        if kept.as_ref() != Some(old) {
            delete(host, TEXTS, old).await?;
        }
    }
    receipts::ask_for_signing(host, &record_id).await;
    receipts::answer(&text)
}

/// The list row fields of a stored record, read back from its text.
async fn stored_fields<H: AppHost>(
    host: &H,
    target: Target,
    kind: Kind,
    envelope: &str,
    listed: Option<&ListedRow>,
) -> Result<Fields, Response> {
    let now = clock::now_secs();
    let broken = |e: &dyn fmt::Display| Response::internal_error(format!("a stored record: {e}"));
    let current = || listed.map(|row| row.record_id.as_str()).unwrap_or_default();
    match (target, kind) {
        (Target::Evidence, Kind::Record) => {
            let opened = check::open_evidence(envelope, now).map_err(|e| broken(&e))?;
            let view = presentation::verify_presentation(&opened.payload.presentation, now)
                .map_err(|e| broken(&e))?;
            Ok(Fields::evidence(&opened, &view))
        }
        (Target::Opinion, Kind::Record) => {
            let opened = check::open_opinion(envelope, now).map_err(|e| broken(&e))?;
            presentation::verify_presentation(&opened.payload.presentation, now)
                .map_err(|e| broken(&e))?;
            Ok(Fields::opinion(&opened))
        }
        (Target::Evidence, Kind::Response) => {
            let opened = check::open_response(envelope, now).map_err(|e| broken(&e))?;
            let evidence = check::open_evidence(&text_of(host, current()).await?, now)
                .map_err(|e| broken(&e))?;
            let view = check::check_response(&opened, &evidence, now).map_err(|e| broken(&e))?;
            Ok(Fields::response(&opened, &view, current()))
        }
        // An answer to an opinion carries no proof of the deal.
        (Target::Opinion, Kind::Response) => {
            let opened = check::open_response(envelope, now).map_err(|e| broken(&e))?;
            Ok(Fields::Response {
                record_id: opened.record_id,
                for_record_id: current().to_string(),
                snapshot_seq: None,
            })
        }
        (_, Kind::Withdrawal) => {
            let opened = check::open_withdrawal(envelope, now).map_err(|e| broken(&e))?;
            Ok(Fields::Withdrawal {
                record_id: opened.record_id,
                for_record_id: current().to_string(),
            })
        }
    }
}

/// Follows the replacements from `record_id`: the last id, and the older ones.
async fn follow<H: AppHost>(host: &H, record_id: &str) -> Result<(String, Vec<String>), Response> {
    let mut last = record_id.to_string();
    let mut older = Vec::new();
    while let Some(replaced) = read::<H, ReplacedRow>(host, REPLACED, &last).await? {
        older.push(mem::replace(&mut last, replaced.by));
    }
    Ok((last, older))
}

/// Finishes a write of this place that a crash cut short, and returns its key
/// row. Every write calls it first.
pub(super) async fn repair<H: AppHost>(
    host: &H,
    deal: &DealRecord,
    kind: Kind,
) -> Result<Option<KeyRow>, Response> {
    let key_row_id = deal.key_row_id(kind);
    let Some(mut key_row) = read::<H, KeyRow>(host, KEYS, &key_row_id).await? else {
        return Ok(None);
    };
    let listed = read::<H, ListedRow>(host, deal.list(), &key_row.row_id).await?;
    let cleared = listed.as_ref().is_some_and(|row| row.removed != 0);
    if key_row.removed_at_secs.is_some() || cleared {
        return Ok(Some(key_row));
    }
    let (last, older) = follow(host, &key_row.record_id).await?;
    let listed_id = listed.as_ref().and_then(|row| row.current_id(kind));
    if listed_id != Some(last.as_str())
        && let Some(text) = read::<H, TextRow>(host, TEXTS, &last).await?
    {
        let fields =
            stored_fields(host, deal.target, kind, &text.envelope, listed.as_ref()).await?;
        let received_at = text.about.received_at_secs;
        let kept = match older.last() {
            Some(old) => opinion::kept_first(host, deal, kind, old, received_at).await?,
            None => None,
        };
        write_row(host, deal, &key_row.row_id, &fields, received_at, kept.as_deref()).await?;
    }
    if last != key_row.record_id {
        patch(host, KEYS, &key_row_id, &json!({ "record_id": last })).await?;
        opinion::drop_replaced(host, deal, &key_row.row_id, older).await?;
        key_row.record_id = last;
    }
    Ok(Some(key_row))
}
