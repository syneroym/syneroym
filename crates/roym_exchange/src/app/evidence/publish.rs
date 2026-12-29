//! `exchange.publish-evidence`: one party's record of a deal.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    admit, clock,
    envelope::Response,
    method::{
        Reply,
        exchange::{
            ExchangeSettings,
            reputation::{ReceiptOutput, WriteRecordInput},
        },
    },
    presentation::PresentationView,
    reputation::{
        check::{self, OpenedEvidence},
        records::{Target, deal_key},
    },
};

use super::{
    check_place, check_refusal, is_older, limits, publishers, refused, require_signer,
    rows::{self, DealRecord, KeyRow, Kind},
    settings,
    store::{self, Fields, Write},
    times::{self, Noted},
};

pub(crate) async fn publish<H: AppHost>(host: &H, input: WriteRecordInput) -> Reply<ReceiptOutput> {
    let settings = settings(host).await?;
    rows::ensure(host).await.map_err(Response::internal_error)?;
    let now = clock::now_secs();
    let opened = check::open_evidence(&input.envelope, now).map_err(check_refusal)?;
    require_signer(host, &opened.publisher_did).await?;
    let deal = DealRecord {
        deal_key: deal_key(
            &opened.payload.agreement,
            &opened.publisher_did,
            &opened.payload.subject_did,
        ),
        publisher_did: opened.publisher_did.clone(),
        target: Target::Evidence,
    };
    let stored = store::repair(host, &deal, Kind::Record).await?;
    if let Some(key) = &stored
        && key.record_id == opened.record_id
        && key.removed_at_secs.is_none()
    {
        let receipt = store::receipt_of(host, &opened.record_id).await;
        times::settle(host, &deal.deal_key).await?;
        return Ok(ReceiptOutput { receipt: receipt? });
    }
    let view = checked(host, &opened, now).await?;
    check_standing(host, &opened, &view, stored.as_ref()).await?;
    take_room(host, &settings, &deal.publisher_did, stored.is_none(), now).await?;
    let noted = Noted {
        deal_key: &deal.deal_key,
        signer_did: &deal.publisher_did,
        proof: Some(&view),
        wrote: true,
    };
    times::note(host, &noted, now).await?;
    let deal_key = deal.deal_key.clone();
    let write = Write {
        envelope: &input.envelope,
        subject_did: opened.payload.subject_did.clone(),
        agreement: opened.payload.agreement.clone(),
        replaces: stored.as_ref().map(|key| key.record_id.clone()),
        row_id: stored.map(|key| key.row_id),
        fields: Fields::evidence(&opened, &view),
        deal,
    };
    let receipt = store::commit(host, write, now).await;
    times::settle(host, &deal_key).await?;
    Ok(ReceiptOutput { receipt: receipt? })
}

/// The checks of the record itself, and that one of the parties is here.
async fn checked<H: AppHost>(
    host: &H,
    opened: &OpenedEvidence,
    now: u64,
) -> Result<PresentationView, Response> {
    let exchange = admit::service_id(host).await;
    let view = check::check_deal(opened, &exchange, now).map_err(check_refusal)?;
    let parties = [opened.publisher_did.as_str(), opened.payload.subject_did.as_str()];
    if !publishers::any_listed(host, parties, now).await.map_err(Response::internal_error)? {
        return Err(refused("no-publication-here"));
    }
    check::check_contents(opened, &view, now, now).map_err(check_refusal)?;
    Ok(view)
}

/// Whether what is stored for this deal and publisher lets the record in.
async fn check_standing<H: AppHost>(
    host: &H,
    opened: &OpenedEvidence,
    view: &PresentationView,
    stored: Option<&KeyRow>,
) -> Result<(), Response> {
    let row = match stored {
        Some(key) => store::row(host, &key.row_id).await?,
        None => None,
    };
    let removed = stored.is_some_and(|key| key.removed_at_secs.is_some())
        || row.as_ref().is_some_and(|row| row.removed != 0);
    if removed {
        return Err(refused("already-removed"));
    }
    let stored_id = stored.map(|key| key.record_id.as_str());
    check_place(host, &opened.record_id, opened.supersedes.as_deref(), stored_id).await?;
    let Some(row) = row else { return Ok(()) };
    if is_older(view.snapshot.as_ref().map(|snapshot| snapshot.seq), row.snapshot_seq) {
        return Err(refused("older-record"));
    }
    if row.withdrawal_record_id.is_some() {
        return Err(refused("withdrawn"));
    }
    Ok(())
}

/// The members rule, the full store and the writes of one day, in this order:
/// a refused record then uses no budget.
async fn take_room<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    publisher: &str,
    first: bool,
    now: u64,
) -> Result<(), Response> {
    if settings.evidence_members_only {
        limits::require_member(host, settings, publisher, now).await?;
    }
    if first {
        limits::require_room(host, rows::ROWS).await?;
    }
    limits::take_daily(host, publisher, now).await
}
