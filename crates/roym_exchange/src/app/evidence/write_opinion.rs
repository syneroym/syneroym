//! `exchange.write-opinion`: what one party of a deal thinks of the other.
//! Nobody can read it before both parties could write.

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
        check::{self, OpenedOpinion},
        proof,
        records::{Target, deal_key},
        windows::{DealTimes, OpinionState, PartyTimes, first_opinion_in_time},
    },
    transaction::DealRole,
};

use super::{
    check_place, check_refusal, limits,
    opinion_rows::OpinionRow,
    publishers, refused, require_signer,
    rows::{self, DEAL_TIMES, DealRecord, KeyRow, Kind, OPINIONS},
    settings,
    store::{self, Fields, Write},
    times::{self, Noted, TimesRow},
};

pub(crate) async fn write_opinion<H: AppHost>(
    host: &H,
    input: WriteRecordInput,
) -> Reply<ReceiptOutput> {
    write_at(host, input, clock::now_secs()).await
}

/// The write as it is taken at `now`. The first answer for a new record is that
/// its receipt is not signed yet.
pub(super) async fn write_at<H: AppHost>(
    host: &H,
    input: WriteRecordInput,
    now: u64,
) -> Reply<ReceiptOutput> {
    let settings = settings(host).await?;
    rows::ensure(host).await.map_err(Response::internal_error)?;
    let opened = check::open_opinion(&input.envelope, now).map_err(check_refusal)?;
    require_signer(host, &opened.author_did).await?;
    let deal = DealRecord {
        deal_key: deal_key(
            &opened.payload.agreement,
            &opened.author_did,
            &opened.payload.subject_did,
        ),
        publisher_did: opened.author_did.clone(),
        target: Target::Opinion,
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
    check_standing(host, &deal, &opened, &view, stored.as_ref(), now).await?;
    take_room(host, &settings, &deal.publisher_did, stored.is_none(), now).await?;
    let noted =
        Noted { deal_key: &deal.deal_key, signer_did: &deal.publisher_did, proof: Some(&view) };
    times::note(host, &noted, now).await?;
    let deal_key = deal.deal_key.clone();
    let write = Write {
        envelope: &input.envelope,
        subject_did: opened.payload.subject_did.clone(),
        agreement: opened.payload.agreement.clone(),
        replaces: stored.as_ref().map(|key| key.record_id.clone()),
        row_id: stored.map(|key| key.row_id),
        fields: Fields::opinion(&opened),
        deal,
    };
    let receipt = store::commit(host, write, now).await;
    times::settle(host, &deal_key).await?;
    Ok(ReceiptOutput { receipt: receipt? })
}

/// The checks of the record itself, and that one of the parties is here.
async fn checked<H: AppHost>(
    host: &H,
    opened: &OpenedOpinion,
    now: u64,
) -> Result<PresentationView, Response> {
    let exchange = admit::service_id(host).await;
    let view = check::check_opinion(opened, Some(&exchange), now).map_err(check_refusal)?;
    let parties = [opened.author_did.as_str(), opened.payload.subject_did.as_str()];
    if !publishers::any_listed(host, parties, now).await.map_err(Response::internal_error)? {
        return Err(refused("no-publication-here"));
    }
    check::check_opinion_contents(opened, view, now).map_err(check_refusal)
}

/// Whether what is stored for this deal lets the opinion in. A first opinion
/// must be inside the author's time to write. A later one only has to come
/// before publication, and may not lower the rating once it can be read.
async fn check_standing<H: AppHost>(
    host: &H,
    deal: &DealRecord,
    opened: &OpenedOpinion,
    view: &PresentationView,
    stored: Option<&KeyRow>,
    now: u64,
) -> Result<(), Response> {
    let row = match stored {
        Some(key) => store::read::<H, OpinionRow>(host, OPINIONS, &key.row_id).await?,
        None => None,
    };
    let removed = stored.is_some_and(|key| key.removed_at_secs.is_some())
        || row.as_ref().is_some_and(|row| row.removed != 0);
    if removed {
        return Err(refused("already-removed"));
    }
    if row.as_ref().is_some_and(|row| row.withdrawal_record_id.is_some()) {
        return Err(refused("withdrawn"));
    }
    let stored_id = stored.map(|key| key.record_id.as_str());
    check_place(host, &opened.record_id, opened.supersedes.as_deref(), stored_id).await?;
    let times = times::load(host, &deal.deal_key).await?;
    match row {
        Some(row) => check_revision(times.as_ref(), &row, opened, now),
        None => check_window(host, deal, view, times, now).await,
    }
}

fn check_revision(
    times: Option<&DealTimes>,
    row: &OpinionRow,
    opened: &OpenedOpinion,
    now: u64,
) -> Result<(), Response> {
    match times.map(|times| times.state_at(now)) {
        Some(OpinionState::Published) => Err(refused("opinion-published")),
        Some(OpinionState::Revealed) => {
            check::check_revision(row.rating, opened.payload.rating).map_err(check_refusal)
        }
        _ => Ok(()),
    }
}

/// The time to write the first opinion.
async fn check_window<H: AppHost>(
    host: &H,
    deal: &DealRecord,
    view: &PresentationView,
    times: Option<DealTimes>,
    now: u64,
) -> Result<(), Response> {
    let row = store::read::<H, TimesRow>(host, DEAL_TIMES, &deal.deal_key).await?;
    let role = if deal.publisher_did == view.deal.quote_author_did {
        DealRole::QuoteAuthor
    } else {
        DealRole::Counterparty
    };
    let other_wrote = row.is_some_and(|row| match role {
        DealRole::QuoteAuthor => row.counterparty_wrote_at_secs.is_some(),
        DealRole::Counterparty => row.quote_author_wrote_at_secs.is_some(),
    });
    let times = match times {
        Some(times) => times,
        None => first_times(view, now)?,
    };
    let signed_at = proof::final_snapshot_at_secs(view);
    if !times.may_write(role, now) || !first_opinion_in_time(other_wrote, signed_at, now) {
        return Err(refused("window-closed"));
    }
    Ok(())
}

/// The times of a deal that this write brings here.
fn first_times(view: &PresentationView, now: u64) -> Result<DealTimes, Response> {
    let formed_at = proof::formed_at_secs(view)
        .ok_or_else(|| Response::internal_error("a proven deal has no formation time"))?;
    Ok(DealTimes {
        seen_at: now,
        formed_at,
        quote_author: PartyTimes::default(),
        counterparty: PartyTimes::default(),
    })
}

/// The members rule, the full store and the writes of one day, in this order:
/// a refused record then uses no budget.
async fn take_room<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    author: &str,
    first: bool,
    now: u64,
) -> Result<(), Response> {
    if settings.evidence_members_only {
        limits::require_member(host, settings, author, now).await?;
    }
    if first {
        limits::require_room(host, OPINIONS).await?;
    }
    limits::take_daily(host, author, now).await
}
