//! The owner's Hub view of one offering's as-listed state.

use serde::{Deserialize, Serialize};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    as_listed::AsListed, clock, envelope::Response, intent::Acceptance, method::Reply, paging,
    signing,
};

use super::{
    super::{ENQUIRIES, LEDGER, RecordPointerRow, ensure_collections, get_row},
    WAITING_ANSWER_IN_PROGRESS,
    answer::{
        AnswerRow, AnswerState, CurrentOffering, Trigger, Verdict, answer_id, evaluate,
        in_flight_instant, load_current_offering,
    },
    held_enquiry, open_instant,
};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AsListedStatusInput {
    #[serde(rename = "listing_id")]
    pub intent_id: String,
}

#[derive(Debug, Serialize)]
pub struct AsListedStatusOutput {
    pub acceptance: Acceptance,
    pub instant_cap: u16,
    pub open_instant: Vec<String>,
    pub in_flight_instant: u32,
    pub signing_ready: bool,
    pub waiting: Vec<WaitingEnquiry>,
}

/// One tap the owner's answer has not resolved.
#[derive(Debug, Serialize)]
pub struct WaitingEnquiry {
    pub enquiry_record_id: String,
    pub conversation: String,
    pub reason: String,
}

pub(crate) async fn as_listed_status<H: AppHost>(
    host: &H,
    input: AsListedStatusInput,
) -> Reply<AsListedStatusOutput> {
    as_listed_status_at(host, input, clock::now_secs()).await
}

pub(crate) async fn as_listed_status_at<H: AppHost>(
    host: &H,
    input: AsListedStatusInput,
    now: u64,
) -> Reply<AsListedStatusOutput> {
    ensure_collections(host).await.map_err(Response::internal_error)?;
    let intent_id = input.intent_id;
    let Some(current) = load_current_offering(host, &intent_id, now).await? else {
        return Err(Response::invalid_params("no such listing"));
    };
    let signing_ready = signing::person_principal(host, now).await.is_ok();
    let open: Vec<String> = open_instant(host, &intent_id, now)
        .await
        .map_err(Response::internal_error)?
        .into_iter()
        .map(|row| row.quote_record_id)
        .collect();
    let in_flight =
        in_flight_instant(host, &intent_id, now).await.map_err(Response::internal_error)?;

    let waiting = waiting_enquiries(host, &intent_id, &current, now).await?;

    Ok(AsListedStatusOutput {
        acceptance: current.payload.acceptance,
        instant_cap: current.payload.instant_cap,
        open_instant: open,
        in_flight_instant: in_flight,
        signing_ready,
        waiting,
    })
}

async fn waiting_enquiries<H: AppHost>(
    host: &H,
    intent_id: &str,
    current: &CurrentOffering,
    now: u64,
) -> Result<Vec<WaitingEnquiry>, Response> {
    let rows: Vec<RecordPointerRow> =
        paging::query_all(host, ENQUIRIES, None).await.map_err(Response::internal_error)?;
    let mut waiting = Vec::new();
    for row in rows {
        if row.mine {
            continue;
        }
        let Some((payload, issuer)) = held_enquiry(host, &row.record_id, now).await? else {
            continue;
        };
        let (Some(consent), Some(enquiry_offering)) = (&payload.as_listed, &payload.intent_id)
        else {
            continue;
        };
        if enquiry_offering != intent_id || now > consent.valid_until_secs {
            continue;
        }
        match answer_state(host, &row.record_id).await? {
            Some(AnswerState::Answered | AnswerState::Declined) => continue,
            Some(AnswerState::Answering) => {
                waiting.push(WaitingEnquiry {
                    enquiry_record_id: row.record_id,
                    conversation: row.conversation,
                    reason: WAITING_ANSWER_IN_PROGRESS.to_string(),
                });
                continue;
            }
            None => {}
        }
        let consent = AsListed {
            record_id: current.record_id.clone(),
            slot: consent.slot.clone(),
            variant: None,
            valid_until_secs: consent.valid_until_secs,
        };
        let verdict = evaluate(
            host,
            &current.payload,
            &consent,
            &current.owner,
            &issuer,
            Trigger::Driver,
            now,
        )
        .await?;
        match verdict {
            Verdict::Wait(reason) => waiting.push(WaitingEnquiry {
                enquiry_record_id: row.record_id,
                conversation: row.conversation,
                reason: reason.to_string(),
            }),
            Verdict::Answer { .. } | Verdict::Decline(_) => {}
        }
    }
    waiting.sort_by(|a, b| a.enquiry_record_id.cmp(&b.enquiry_record_id));
    Ok(waiting)
}

async fn answer_state<H: AppHost>(
    host: &H,
    enquiry_record_id: &str,
) -> Result<Option<AnswerState>, Response> {
    Ok(get_row::<AnswerRow, _>(host, LEDGER, &answer_id(enquiry_record_id))
        .await
        .map_err(Response::internal_error)?
        .map(|row| row.state))
}
