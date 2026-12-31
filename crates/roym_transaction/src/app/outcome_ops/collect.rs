//! A formed deal as this node holds it: the two receipt halves and, for each
//! commitment, the records that say what happened to it.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    envelope::Response,
    presentation::{self, PRESENTATION_VERSION, Presentation, PresentationView},
    reputation::proof,
    transaction::{DealRole, ReceiptHalf},
};

use super::pieces::Record;
use crate::app::{
    AGREEMENT_PROGRESS, AGREEMENTS, AgreementRow, FULFILMENTS, FulfilmentsRow, LEDGER, PAYMENTS,
    PaymentsRow,
    decide::{SnapshotRow, snapshot_id},
    ensure_collections,
    fulfilment_ops::fulfilment_id,
    get_row,
    ledger::{FailureRow, failure_id},
    payment_ops::payment_id,
    refusal::refusal,
};

pub(in crate::app) struct Deal {
    pub row: AgreementRow,
    pub agreement: String,
    pub owner: String,
    pub other: String,
    /// Absent for a deal that names no exchange. Its parties can only keep
    /// what they write about it.
    pub home_exchange: Option<String>,
    pub halves: [String; 2],
    /// What the two halves say.
    pub view: PresentationView,
}

impl Deal {
    /// The exchange of the deal, for what only an exchange can keep.
    pub(super) fn require_home(&self) -> Result<&str, Response> {
        self.home_exchange.as_deref().ok_or_else(|| refusal("no-home-exchange"))
    }

    pub(super) fn owner_role(&self) -> DealRole {
        self.row.owner_role_and_counterparty(&self.owner).0
    }
}

pub(in crate::app) async fn load_deal<H: AppHost>(
    host: &H,
    agreement: &str,
    owner: &str,
    now: u64,
) -> Result<Deal, Response> {
    ensure_collections(host).await.map_err(Response::internal_error)?;
    let row: Option<AgreementRow> =
        get_row(host, AGREEMENTS, agreement).await.map_err(Response::internal_error)?;
    let row = row.ok_or_else(|| refusal("deal-not-formed"))?;
    let (Some(author), Some(counterparty)) = (&row.quote_author, &row.counterparty) else {
        return Err(refusal("deal-not-formed"));
    };
    let halves = [author.envelope.clone(), counterparty.envelope.clone()];
    let home_exchange = row.terms.home_exchange.clone();
    let presentation = Presentation {
        presentation_version: PRESENTATION_VERSION,
        records: halves.to_vec(),
        disclosures: Vec::new(),
    };
    let view =
        presentation::verify_presentation(&presentation, now).map_err(|e| refusal(e.code()))?;
    let other = row.owner_role_and_counterparty(owner).1.to_string();
    Ok(Deal {
        agreement: agreement.to_string(),
        owner: owner.to_string(),
        other,
        home_exchange,
        halves,
        view,
        row,
    })
}

/// The newest progress record of the deal that this node holds.
pub(in crate::app) async fn snapshot<H: AppHost>(
    host: &H,
    deal: &Deal,
) -> Result<Option<Record>, Response> {
    let Some(seq) = deal.row.seq else { return Ok(None) };
    let row: Option<SnapshotRow> =
        get_row(host, AGREEMENT_PROGRESS, &snapshot_id(&deal.agreement, seq))
            .await
            .map_err(Response::internal_error)?;
    Ok(row.map(|r| Record { id: r.record_id, envelope: r.envelope }))
}

/// The report that says the work of a deal ended, and what shows it.
pub(super) struct FinalReport {
    /// The two receipt halves and the progress record.
    pub presentation: Presentation,
    pub ended_at_secs: u64,
}

/// Nothing until this node holds a progress record of the deal's writer with
/// every commitment final.
pub(super) async fn final_report<H: AppHost>(
    host: &H,
    deal: &Deal,
    now: u64,
) -> Result<Option<FinalReport>, Response> {
    let Some(snapshot) = snapshot(host, deal).await? else { return Ok(None) };
    let mut records = deal.halves.to_vec();
    records.push(snapshot.envelope);
    let presentation = Presentation {
        presentation_version: PRESENTATION_VERSION,
        records,
        disclosures: Vec::new(),
    };
    let view = presentation::verify_presentation(&presentation, now).ok();
    let ended = view.as_ref().and_then(proof::final_snapshot_at_secs);
    Ok(ended.map(|ended_at_secs| FinalReport { presentation, ended_at_secs }))
}

/// The settlement records of one commitment and its failure.
pub(super) struct CommitmentRecords {
    pub commitment_id: String,
    /// The newest record of the party that receives the commitment.
    pub confirmation: Option<ReceiptHalf>,
    /// The newest record of the party that gives it.
    pub claim: Option<ReceiptHalf>,
    pub failure: Option<Record>,
    /// Every half this node holds for the commitment.
    pub all: Vec<ReceiptHalf>,
}

/// The records of every commitment, in the order of the deal.
pub(super) async fn commitments<H: AppHost>(
    host: &H,
    deal: &Deal,
) -> Result<Vec<CommitmentRecords>, Response> {
    let mut found = Vec::new();
    for commitment in &deal.view.commitments {
        let giver = commitment.giver;
        let halves = halves_of(host, &deal.agreement, &commitment.id).await?;
        let newest = |role: DealRole| {
            halves.iter().rev().find(|(r, _)| *r == role).map(|(_, half)| half.clone())
        };
        let receiver = match giver {
            DealRole::QuoteAuthor => DealRole::Counterparty,
            DealRole::Counterparty => DealRole::QuoteAuthor,
        };
        found.push(CommitmentRecords {
            commitment_id: commitment.id.clone(),
            confirmation: newest(receiver),
            claim: newest(giver),
            failure: failure_of(host, &deal.agreement, &commitment.id).await?,
            all: halves.into_iter().map(|(_, half)| half).collect(),
        });
    }
    Ok(found)
}

async fn halves_of<H: AppHost>(
    host: &H,
    agreement: &str,
    commitment_id: &str,
) -> Result<Vec<(DealRole, ReceiptHalf)>, Response> {
    let mut halves = Vec::new();
    let paid: Option<PaymentsRow> = get_row(host, PAYMENTS, &payment_id(agreement, commitment_id))
        .await
        .map_err(Response::internal_error)?;
    if let Some(row) = paid {
        halves.extend(row.counterparty.into_iter().map(|h| (DealRole::Counterparty, h)));
        halves.extend(row.quote_author.into_iter().map(|h| (DealRole::QuoteAuthor, h)));
    }
    let done: Option<FulfilmentsRow> =
        get_row(host, FULFILMENTS, &fulfilment_id(agreement, commitment_id))
            .await
            .map_err(Response::internal_error)?;
    if let Some(row) = done {
        halves.extend(row.counterparty.map(|h| (DealRole::Counterparty, h)));
        halves.extend(row.quote_author.map(|h| (DealRole::QuoteAuthor, h)));
    }
    Ok(halves)
}

async fn failure_of<H: AppHost>(
    host: &H,
    agreement: &str,
    commitment_id: &str,
) -> Result<Option<Record>, Response> {
    let row: Option<FailureRow> = get_row(host, LEDGER, &failure_id(agreement, commitment_id))
        .await
        .map_err(Response::internal_error)?;
    Ok(row.map(|r| Record { id: r.record_id, envelope: r.envelope }))
}

pub(super) fn record_of(half: &ReceiptHalf) -> Record {
    Record { id: half.record_id.clone(), envelope: half.envelope.clone() }
}
