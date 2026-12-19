//! `transaction.close-want`: withdraw a want and decline its open bids.

use serde::{Deserialize, Serialize};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    envelope::Response,
    intent::IntentStatus,
    method::{Reply, call_sibling, catalog::IntentKeyInput},
    services,
    transaction::EVENT_WANT_CLOSED,
};

use super::{
    MAX_INLINE_CLOSE_DECLINES,
    bids::{bid_state, load_owned_want, pointer_rows},
    waiting,
};
use crate::app::{
    LEDGER, decline_ops, delete_row, ensure_collections, quote_ops::demand::map_sibling_error,
};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CloseWantInput {
    pub intent_id: String,
}

#[derive(Debug, Serialize)]
pub struct CloseWantOutput {
    pub withdrawn_record_id: String,
    pub declined: Vec<String>,
    pub pending_declines: u32,
    pub already_closed: bool,
}

#[derive(Deserialize)]
struct IntentWithdrawOutput {
    #[serde(default)]
    record_id: String,
}

pub(crate) async fn entry<H: AppHost>(host: &H, input: CloseWantInput) -> Reply<CloseWantOutput> {
    close_want_at(host, input, clock::now_secs()).await
}

pub(crate) async fn close_want_at<H: AppHost>(
    host: &H,
    input: CloseWantInput,
    now: u64,
) -> Reply<CloseWantOutput> {
    ensure_collections(host).await.map_err(Response::internal_error)?;
    let want = load_owned_want(host, &input.intent_id, now).await?;
    let already_closed = want.payload.status == IntentStatus::Withdrawn;
    let withdrawn_record_id = if already_closed {
        want.record_id
    } else {
        let key = IntentKeyInput { intent_id: input.intent_id.clone() };
        let out: IntentWithdrawOutput =
            call_sibling(host, services::CATALOG, "intent.withdraw", &key)
                .await
                .map_err(map_sibling_error)?;
        out.record_id
    };

    let pointers = pointer_rows(host, &input.intent_id).await.map_err(Response::internal_error)?;
    let mut open = Vec::new();
    for pointer in pointers {
        if bid_state(host, &pointer, now).await.map_err(Response::internal_error)? == "open" {
            open.push(pointer);
        }
    }
    open.sort_by(|a, b| b.updated_at_secs.cmp(&a.updated_at_secs).then_with(|| a.id.cmp(&b.id)));
    let mut newly_queued = Vec::new();
    for pointer in open {
        let created = waiting::queue_want_decline(
            host,
            &input.intent_id,
            &pointer.record_id,
            &pointer.issuer,
            "want-closed",
            now,
        )
        .await
        .map_err(Response::internal_error)?;
        if created {
            newly_queued.push(pointer);
        }
    }

    let mut declined = Vec::new();
    for pointer in newly_queued.iter().take(MAX_INLINE_CLOSE_DECLINES) {
        if decline_ops::decline_with_code(host, &pointer.record_id, "want-closed", now)
            .await
            .is_ok()
        {
            delete_row(host, LEDGER, &waiting::want_decline_id(&pointer.record_id))
                .await
                .map_err(Response::internal_error)?;
            declined.push(pointer.id.clone());
        }
    }
    let pending_declines = waiting::pending_declines_for(host, &input.intent_id)
        .await
        .map_err(Response::internal_error)? as u32;
    let _ = host.record_event(EVENT_WANT_CLOSED.to_string(), input.intent_id.clone(), None).await;

    Ok(CloseWantOutput { withdrawn_record_id, declined, pending_declines, already_closed })
}
