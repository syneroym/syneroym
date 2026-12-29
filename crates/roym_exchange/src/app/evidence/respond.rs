//! `exchange.respond`: what the subject of an evidence record says about it.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    envelope::Response,
    method::{
        Reply,
        exchange::reputation::{ReceiptOutput, WriteRecordInput},
    },
    presentation,
    reputation::{
        check::{self, OpenedResponse},
        records::{Target, deal_key},
        windows::OpinionState,
    },
};

use super::{
    check_place, check_refusal, is_older, is_removed_signer, limits, refused, removed_at,
    require_signer,
    rows::{self, DealRecord, KeyRow, Kind},
    settings,
    store::{self, Fields, Write},
    stored_evidence, stored_opinion,
    times::{self, Noted},
};

pub(crate) async fn respond<H: AppHost>(host: &H, input: WriteRecordInput) -> Reply<ReceiptOutput> {
    settings(host).await?;
    rows::ensure(host).await.map_err(Response::internal_error)?;
    let now = clock::now_secs();
    let opened = check::open_response(&input.envelope, now).map_err(check_refusal)?;
    require_signer(host, &opened.signer_did).await?;
    let author = opened.payload.author_did.clone();
    if author == opened.signer_did {
        return Err(refused("not-the-subject"));
    }
    let deal = DealRecord {
        deal_key: deal_key(&opened.payload.agreement, &author, &opened.signer_did),
        publisher_did: author,
        target: opened.payload.target,
    };
    match opened.payload.target {
        Target::Evidence => respond_to_evidence(host, &input, &opened, deal, now).await,
        Target::Opinion => respond_to_opinion(host, &input, &opened, deal, now).await,
    }
}

/// The record that answers `evidence`, which may carry proof of the deal.
async fn respond_to_evidence<H: AppHost>(
    host: &H,
    input: &WriteRecordInput,
    opened: &OpenedResponse,
    deal: DealRecord,
    now: u64,
) -> Reply<ReceiptOutput> {
    let evidence = stored_evidence(host, &deal, now).await?;
    let stored = store::repair(host, &deal, Kind::Response).await?;
    if stored.as_ref().is_some_and(|key| key.record_id == opened.record_id) {
        return stored_answer(host, &deal, &opened.record_id).await;
    }
    let view = check::check_response(opened, &evidence.opened, now).map_err(check_refusal)?;
    let answered = presentation::verify_presentation(&evidence.opened.payload.presentation, now)
        .map_err(|e| Response::internal_error(format!("a stored record: {e}")))?;
    check::check_newer_snapshot(&view, &answered).map_err(check_refusal)?;
    let stored_id = stored.as_ref().map(|key| key.record_id.as_str());
    check_place(host, &opened.record_id, opened.supersedes.as_deref(), stored_id).await?;
    let seq = view.snapshot.as_ref().map(|snapshot| snapshot.seq);
    // A report that the evidence record already shows is one that no new
    // response has to repeat.
    let shown = evidence.row.snapshot_seq >= evidence.row.response_snapshot_seq;
    if stored.is_some() && !shown && is_older(seq, evidence.row.response_snapshot_seq) {
        return Err(refused("older-record"));
    }
    limits::take_daily(host, &opened.signer_did, now).await?;
    let noted = Noted {
        deal_key: &deal.deal_key,
        signer_did: &opened.signer_did,
        proof: Some(&view),
        wrote: true,
    };
    times::note(host, &noted, now).await?;
    let fields = Fields::response(opened, &view, &evidence.key.record_id);
    let row_id = evidence.key.row_id;
    write_answer(host, input, opened, Place { deal, row_id, stored }, fields, now).await
}

/// The words that answer an opinion. It can be written only once both parties
/// can read it: before that, the answer is that there is no such record, as
/// for no opinion at all.
async fn respond_to_opinion<H: AppHost>(
    host: &H,
    input: &WriteRecordInput,
    opened: &OpenedResponse,
    deal: DealRecord,
    now: u64,
) -> Reply<ReceiptOutput> {
    let opinion = stored_opinion(host, &deal).await?;
    let row = &opinion.row;
    if row.taken_sealed != 0 || opinion.times.state_at(now) == OpinionState::Sealed {
        return Err(refused("no-such-record"));
    }
    if let Some(at) = removed_at(host, &deal.publisher_did).await?
        && opinion.times.state_at(at) == OpinionState::Sealed
    {
        return Err(refused("no-such-record"));
    }
    if row.removed != 0 || is_removed_signer(host, &deal.publisher_did).await? {
        return Err(refused("already-removed"));
    }
    if row.agreement != opened.payload.agreement || row.subject_did != opened.signer_did {
        return Err(refused("no-such-record"));
    }
    let stored = store::repair(host, &deal, Kind::Response).await?;
    if stored.as_ref().is_some_and(|key| key.record_id == opened.record_id) {
        return stored_answer(host, &deal, &opened.record_id).await;
    }
    let stored_id = stored.as_ref().map(|key| key.record_id.as_str());
    check_place(host, &opened.record_id, opened.supersedes.as_deref(), stored_id).await?;
    limits::take_daily(host, &opened.signer_did, now).await?;
    let noted = Noted {
        deal_key: &deal.deal_key,
        signer_did: &opened.signer_did,
        proof: None,
        wrote: true,
    };
    times::note(host, &noted, now).await?;
    let fields = Fields::Response {
        record_id: opened.record_id.clone(),
        for_record_id: opinion.key.record_id.clone(),
        snapshot_seq: None,
    };
    let row_id = opinion.key.row_id;
    write_answer(host, input, opened, Place { deal, row_id, stored }, fields, now).await
}

/// The receipt of an answer that is stored already.
async fn stored_answer<H: AppHost>(
    host: &H,
    deal: &DealRecord,
    record_id: &str,
) -> Reply<ReceiptOutput> {
    let receipt = store::receipt_of(host, record_id).await;
    times::settle(host, &deal.deal_key).await?;
    Ok(ReceiptOutput { receipt: receipt? })
}

/// Where an answer goes.
struct Place {
    deal: DealRecord,
    row_id: String,
    stored: Option<KeyRow>,
}

async fn write_answer<H: AppHost>(
    host: &H,
    input: &WriteRecordInput,
    opened: &OpenedResponse,
    place: Place,
    fields: Fields,
    now: u64,
) -> Reply<ReceiptOutput> {
    let deal_key = place.deal.deal_key.clone();
    let write = Write {
        envelope: &input.envelope,
        subject_did: opened.signer_did.clone(),
        agreement: opened.payload.agreement.clone(),
        replaces: place.stored.map(|key| key.record_id),
        row_id: Some(place.row_id),
        fields,
        deal: place.deal,
    };
    let receipt = store::commit(host, write, now).await;
    times::settle(host, &deal_key).await?;
    Ok(ReceiptOutput { receipt: receipt? })
}
