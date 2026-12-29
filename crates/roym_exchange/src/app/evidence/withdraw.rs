//! `exchange.withdraw`: the publisher takes back what its record says.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    envelope::Response,
    method::{
        Reply,
        exchange::reputation::{ReceiptOutput, WriteRecordInput},
    },
    reputation::{
        check,
        records::{Target, deal_key},
    },
};

use super::{
    check_refusal, limits, require_signer,
    rows::{self, DealRecord, Kind},
    settings,
    store::{self, Fields, Write},
    stored_evidence,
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
        target: Target::Evidence,
    };
    let evidence = stored_evidence(host, &deal, now).await?;
    check::check_withdrawal(&opened, &evidence.opened).map_err(check_refusal)?;
    // A second withdrawal changes nothing and gets the first receipt.
    if let Some(stored) = store::repair(host, &deal, Kind::Withdrawal).await? {
        let receipt = store::receipt_of(host, &stored.record_id).await;
        times::settle(host, &deal.deal_key).await?;
        return Ok(ReceiptOutput { receipt: receipt? });
    }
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
        row_id: Some(evidence.key.row_id),
        fields: Fields::Withdrawal {
            record_id: opened.record_id.clone(),
            for_record_id: evidence.key.record_id,
        },
        deal,
    };
    let receipt = store::commit(host, write, now).await;
    times::settle(host, &deal_key).await?;
    Ok(ReceiptOutput { receipt: receipt? })
}
