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
        check,
        records::{Target, deal_key},
    },
};

use super::{
    check_place, check_refusal, is_older, limits, refused, require_signer,
    rows::{self, DealRecord, Kind},
    settings,
    store::{self, Fields, Write},
    stored_evidence,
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
        target: Target::Evidence,
    };
    let evidence = stored_evidence(host, &deal, now).await?;
    let stored = store::repair(host, &deal, Kind::Response).await?;
    if stored.as_ref().is_some_and(|key| key.record_id == opened.record_id) {
        let receipt = store::receipt_of(host, &opened.record_id).await;
        times::settle(host, &deal.deal_key).await?;
        return Ok(ReceiptOutput { receipt: receipt? });
    }
    let view = check::check_response(&opened, &evidence.opened, now).map_err(check_refusal)?;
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
    let deal_key = deal.deal_key.clone();
    let write = Write {
        envelope: &input.envelope,
        subject_did: opened.signer_did.clone(),
        agreement: opened.payload.agreement.clone(),
        replaces: stored.map(|key| key.record_id),
        row_id: Some(evidence.key.row_id),
        fields: Fields::response(&opened, &view, &evidence.key.record_id),
        deal,
    };
    let receipt = store::commit(host, write, now).await;
    times::settle(host, &deal_key).await?;
    Ok(ReceiptOutput { receipt: receipt? })
}
