//! `exchange.withdraw`: the publisher takes back what its record says.

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    envelope::Response,
    method::{
        Reply,
        exchange::reputation::{ReceiptOutput, WriteRecordInput},
    },
    reputation::{
        check::{self, OpenedWithdrawal},
        records::{Target, deal_key},
        windows::{OPINION_RESOLUTION_SECS, OpinionState},
    },
};

use super::{
    check_refusal, limits,
    opinion_rows::OpinionRow,
    refused, require_signer,
    rows::{self, DealRecord, KeyRow, Kind, OPINIONS, TEXTS},
    settings,
    store::{self, Fields, Write},
    stored_evidence, stored_opinion,
    times::{self, Noted},
};

pub(crate) async fn withdraw<H: AppHost>(
    host: &H,
    input: WriteRecordInput,
) -> Reply<ReceiptOutput> {
    settings(host).await?;
    rows::ensure(host).await.map_err(Response::internal_error)?;
    let now = clock::now_secs();
    let opened = check::open_withdrawal(&input.envelope, now).map_err(check_refusal)?;
    require_signer(host, &opened.signer_did).await?;
    let deal = DealRecord {
        deal_key: deal_key(
            &opened.payload.agreement,
            &opened.signer_did,
            &opened.payload.subject_did,
        ),
        publisher_did: opened.signer_did.clone(),
        target: opened.payload.target,
    };
    match opened.payload.target {
        Target::Evidence => withdraw_evidence(host, &input, &opened, deal, now).await,
        Target::Opinion => withdraw_opinion(host, &input, &opened, deal, now).await,
    }
}

async fn withdraw_evidence<H: AppHost>(
    host: &H,
    input: &WriteRecordInput,
    opened: &OpenedWithdrawal,
    deal: DealRecord,
    now: u64,
) -> Reply<ReceiptOutput> {
    let evidence = stored_evidence(host, &deal, now).await?;
    check::check_withdrawal(opened, &evidence.opened).map_err(check_refusal)?;
    // A second withdrawal changes nothing and gets the first receipt.
    if let Some(stored) = store::repair(host, &deal, Kind::Withdrawal).await? {
        let receipt = store::receipt_of(host, &stored.record_id).await;
        times::settle(host, &deal.deal_key).await?;
        return Ok(ReceiptOutput { receipt: receipt? });
    }
    let row_id = evidence.key.row_id;
    write(host, input, opened, deal, (row_id, evidence.key.record_id), now).await
}

/// An opinion that is taken back while nobody can read it loses its text, and
/// counts as written: the other party's opinion then opens when it is there.
async fn withdraw_opinion<H: AppHost>(
    host: &H,
    input: &WriteRecordInput,
    opened: &OpenedWithdrawal,
    deal: DealRecord,
    now: u64,
) -> Reply<ReceiptOutput> {
    let opinion = stored_opinion(host, &deal).await?;
    if opinion.row.removed != 0 {
        return Err(refused("already-removed"));
    }
    let payload = &opened.payload;
    if opinion.row.agreement != payload.agreement || opinion.row.subject_did != payload.subject_did
    {
        return Err(refused("no-such-record"));
    }
    if let Some(stored) = store::repair(host, &deal, Kind::Withdrawal).await? {
        take_back_sealed(host, &deal, &opinion.key).await?;
        let receipt = store::receipt_of(host, &stored.record_id).await;
        times::settle(host, &deal.deal_key).await?;
        return Ok(ReceiptOutput { receipt: receipt? });
    }
    let key = opinion.key.clone();
    let place = (opinion.key.row_id, opinion.key.record_id);
    let reply = write(host, input, opened, deal.clone(), place, now).await;
    // Also when the reply says that the receipt waits: the withdrawal is stored.
    take_back_sealed(host, &deal, &key).await?;
    times::settle(host, &deal.deal_key).await?;
    reply
}

async fn write<H: AppHost>(
    host: &H,
    input: &WriteRecordInput,
    opened: &OpenedWithdrawal,
    deal: DealRecord,
    (row_id, for_record_id): (String, String),
    now: u64,
) -> Reply<ReceiptOutput> {
    limits::take_daily(host, &opened.signer_did, now).await?;
    let noted = Noted {
        deal_key: &deal.deal_key,
        signer_did: &opened.signer_did,
        proof: None,
        wrote: true,
    };
    times::note(host, &noted, now).await?;
    let deal_key = deal.deal_key.clone();
    let write = Write {
        envelope: &input.envelope,
        subject_did: opened.payload.subject_did.clone(),
        agreement: opened.payload.agreement.clone(),
        replaces: None,
        row_id: Some(row_id),
        fields: Fields::Withdrawal { record_id: opened.record_id.clone(), for_record_id },
        deal,
    };
    let receipt = store::commit(host, write, now).await;
    times::settle(host, &deal_key).await?;
    Ok(ReceiptOutput { receipt: receipt? })
}

/// Empties the text of an opinion that was withdrawn while nobody could read
/// it, and marks its row. The receipt stays, because the same envelope sent
/// again still gets it. It does nothing for any other withdrawal, so it can run
/// again after a crash.
async fn take_back_sealed<H: AppHost>(
    host: &H,
    deal: &DealRecord,
    key: &KeyRow,
) -> Result<(), Response> {
    let Some(row) = store::read::<H, OpinionRow>(host, OPINIONS, &key.row_id).await? else {
        return Ok(());
    };
    let Some(withdrawn_at) = row.withdrawal_received_at_secs else { return Ok(()) };
    let Some(times) = times::load(host, &deal.deal_key).await? else { return Ok(()) };
    let sealed = row.taken_sealed != 0 || times.state_at(withdrawn_at) == OpinionState::Sealed;
    if !sealed {
        return Ok(());
    }
    let changes = json!({
        "taken_sealed": 1,
        "publish_at_secs": null,
        "remove_after_secs": times.cap().saturating_add(OPINION_RESOLUTION_SECS),
    });
    store::patch(host, OPINIONS, &key.row_id, &changes).await?;
    store::patch(host, TEXTS, &row.record_id, &json!({ "envelope": "" })).await
}
