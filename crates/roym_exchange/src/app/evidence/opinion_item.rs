//! One opinion as the exchange states it, with what was added to it.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    envelope::Response,
    method::exchange::{
        opinions::{EarlierOpinion, OpinionItem},
        reputation::AttachedItem,
    },
    reputation::windows::{DealTimes, OpinionState},
};

use super::{
    opinion_rows::OpinionRow,
    removed_at,
    rows::{TEXTS, TextRow},
    store,
    times::TimesRow,
};

/// What a reader is shown of one opinion.
enum Shown {
    /// Taken away while nobody could read it, or about to be.
    Nothing,
    /// The owner removed it after it could be read.
    Marker(u64),
    Words,
}

/// An opinion of a signer whose records the owner removed follows what it was
/// when they did, also before the drive got to its row.
async fn shown<H: AppHost>(
    host: &H,
    row: &OpinionRow,
    times: &DealTimes,
) -> Result<Shown, Response> {
    if row.taken_sealed != 0 {
        return Ok(Shown::Nothing);
    }
    Ok(match removed_at(host, &row.publisher_did).await? {
        Some(at) if times.state_at(at) == OpinionState::Sealed => Shown::Nothing,
        Some(at) => Shown::Marker(at),
        None => Shown::Words,
    })
}

/// The item of a row, or `None` when nothing of it is to be shown.
pub(super) async fn item<H: AppHost>(
    host: &H,
    row: &OpinionRow,
    deal: &TimesRow,
    times: &DealTimes,
) -> Result<Option<OpinionItem>, Response> {
    let (envelope, removed_at_secs) = match shown(host, row, times).await? {
        Shown::Nothing => return Ok(None),
        Shown::Marker(at) => (None, Some(at)),
        // A row whose text is gone is being removed.
        Shown::Words => match store::kept_text(host, &row.record_id).await? {
            Some(text) => (Some(text), None),
            None => return Ok(None),
        },
    };
    let first = match &row.first_record_id {
        Some(record_id) if removed_at_secs.is_none() => earlier(host, record_id).await?,
        _ => None,
    };
    let response = match &row.response_record_id {
        Some(record_id) => {
            let written = (row.response_received_at_secs, row.response_for_record_id.as_ref());
            attached(host, record_id, written, removed_at(host, &row.subject_did).await?).await?
        }
        None => None,
    };
    let withdrawal = match &row.withdrawal_record_id {
        Some(record_id) => {
            let written = (row.withdrawal_received_at_secs, row.withdrawal_for_record_id.as_ref());
            attached(host, record_id, written, removed_at_secs).await?
        }
        None => None,
    };
    Ok(Some(OpinionItem {
        record_id: row.record_id.clone(),
        author_did: row.publisher_did.clone(),
        envelope,
        received_at_secs: row.received_at_secs,
        first_received_at_secs: row.first_received_at_secs,
        first,
        final_at_secs: deal.final_at(),
        final_signed_at_secs: deal.final_signed_at_secs,
        removed_at_secs,
        response,
        withdrawal,
    }))
}

async fn earlier<H: AppHost>(
    host: &H,
    record_id: &str,
) -> Result<Option<EarlierOpinion>, Response> {
    let text = store::read::<H, TextRow>(host, TEXTS, record_id).await?;
    Ok(text.filter(|text| !text.envelope.is_empty()).map(|text| EarlierOpinion {
        record_id: record_id.to_string(),
        received_at_secs: text.about.received_at_secs,
        envelope: Some(text.envelope),
    }))
}

async fn attached<H: AppHost>(
    host: &H,
    record_id: &str,
    (received_at_secs, for_record_id): (Option<u64>, Option<&String>),
    removed_at_secs: Option<u64>,
) -> Result<Option<AttachedItem>, Response> {
    let envelope = match removed_at_secs {
        Some(_) => None,
        None => store::kept_text(host, record_id).await?,
    };
    if envelope.is_none() && removed_at_secs.is_none() {
        return Ok(None);
    }
    Ok(Some(AttachedItem {
        record_id: record_id.to_string(),
        envelope,
        received_at_secs: received_at_secs.unwrap_or_default(),
        for_record_id: for_record_id.cloned().unwrap_or_default(),
        removed_at_secs,
    }))
}
