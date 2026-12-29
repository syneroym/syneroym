//! The times of one deal, as this exchange saw them. The windows of the
//! opinions are computed from them, so a party never names a time itself.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    envelope::Response,
    presentation::PresentationView,
    reputation::{
        proof,
        records::{Target, agreement_key},
        windows::{DealTimes, OPINION_CAP_SECS, OPINION_RESOLUTION_SECS, PartyTimes},
    },
};

use super::{
    opinion_rows::OpinionRow,
    rows::{DEAL_TIMES, DealRecord, KEYS, KeyRow, Kind, OPINIONS},
    store,
};

/// The row of one deal. Every field that is set once stays.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::app) struct TimesRow {
    pub agreement: String,
    pub quote_author_did: String,
    pub counterparty_did: String,
    /// What a state request of each party carries.
    pub quote_author_key: String,
    pub counterparty_key: String,
    /// When the exchange first received a proof that the deal formed.
    pub seen_at_secs: u64,
    /// The later of the signing times of the two receipt halves.
    pub formed_at_secs: u64,
    /// When the row may be removed, if the deal has no record left.
    pub remove_after_secs: u64,
    /// The first complete final snapshot. For the quote author it is the first
    /// from anyone, because the author signed it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quote_author_final_at_secs: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counterparty_final_at_secs: Option<u64>,
    /// The earliest signing time of the final snapshots seen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub final_signed_at_secs: Option<u64>,
    /// The first write of any kind by each party, not counting a final proof.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quote_author_wrote_at_secs: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counterparty_wrote_at_secs: Option<u64>,
}

/// What one accepted write tells about the times of its deal.
pub(super) struct Noted<'a> {
    pub deal_key: &'a str,
    pub signer_did: &'a str,
    /// The proof that the write carried. A write without one changes only a row
    /// that exists.
    pub proof: Option<&'a PresentationView>,
}

/// Records what the write shows. It only adds what is not yet known, so the
/// same write twice changes nothing.
pub(super) async fn note<H: AppHost>(
    host: &H,
    noted: &Noted<'_>,
    now: u64,
) -> Result<(), Response> {
    let row = match store::read::<H, TimesRow>(host, DEAL_TIMES, noted.deal_key).await? {
        Some(row) => row,
        None => match noted.proof {
            Some(view) => open(host, noted.deal_key, view, now).await?,
            None => return Ok(()),
        },
    };
    let changes = changes(&row, noted, now);
    if changes.is_empty() {
        return Ok(());
    }
    store::patch(host, DEAL_TIMES, noted.deal_key, &Value::Object(changes)).await
}

/// Creates the row of a deal that is new here. When another write created it
/// first, that row stays.
async fn open<H: AppHost>(
    host: &H,
    deal_key: &str,
    view: &PresentationView,
    now: u64,
) -> Result<TimesRow, Response> {
    let deal = &view.deal;
    let formed_at = proof::formed_at_secs(view)
        .ok_or_else(|| Response::internal_error("a proven deal has no formation time"))?;
    let cap = now.min(formed_at).saturating_add(OPINION_CAP_SECS);
    let row = TimesRow {
        agreement: deal.agreement.clone(),
        quote_author_did: deal.quote_author_did.clone(),
        counterparty_did: deal.counterparty_did.clone(),
        quote_author_key: agreement_key(&deal.agreement, &deal.quote_author_did),
        counterparty_key: agreement_key(&deal.agreement, &deal.counterparty_did),
        seen_at_secs: now,
        formed_at_secs: formed_at,
        remove_after_secs: cap.saturating_add(OPINION_RESOLUTION_SECS),
        ..TimesRow::default()
    };
    if store::create(host, DEAL_TIMES, deal_key, &row).await? {
        return Ok(row);
    }
    store::read(host, DEAL_TIMES, deal_key)
        .await?
        .ok_or_else(|| Response::internal_error("the times of the deal disappeared"))
}

/// The fields that this write sets for the first time, and an earlier signing
/// time of the final snapshot.
fn changes(row: &TimesRow, noted: &Noted<'_>, now: u64) -> Map<String, Value> {
    let by_author = noted.signer_did == row.quote_author_did;
    let mut changes = Map::new();
    let wrote = if by_author {
        ("quote_author_wrote_at_secs", row.quote_author_wrote_at_secs)
    } else {
        ("counterparty_wrote_at_secs", row.counterparty_wrote_at_secs)
    };
    if wrote.1.is_none() {
        changes.insert(wrote.0.to_string(), json!(now));
    }
    let Some(signed_at) = noted.proof.and_then(proof::final_snapshot_at_secs) else {
        return changes;
    };
    if row.final_signed_at_secs.is_none_or(|earliest| signed_at < earliest) {
        changes.insert("final_signed_at_secs".to_string(), json!(signed_at));
    }
    if row.quote_author_final_at_secs.is_none() {
        changes.insert("quote_author_final_at_secs".to_string(), json!(now));
    }
    if !by_author && row.counterparty_final_at_secs.is_none() {
        changes.insert("counterparty_final_at_secs".to_string(), json!(now));
    }
    changes
}

/// The opinion of one party, as far as it is stored.
#[derive(Debug, Default)]
struct Side {
    /// The id and content of the list row.
    listed: Option<(String, OpinionRow)>,
    /// Retention removed the opinion, so its times are not known any more.
    gone: bool,
}

async fn side<H: AppHost>(host: &H, deal_key: &str, author_did: &str) -> Result<Side, Response> {
    let deal = DealRecord {
        deal_key: deal_key.to_string(),
        publisher_did: author_did.to_string(),
        target: Target::Opinion,
    };
    let key_row_id = deal.key_row_id(Kind::Record);
    let Some(key) = store::read::<H, KeyRow>(host, KEYS, &key_row_id).await? else {
        return Ok(Side::default());
    };
    let row = store::read::<H, OpinionRow>(host, OPINIONS, &key.row_id).await?;
    let gone = row.is_none() && key.removed_at_secs.is_some();
    Ok(Side { listed: row.map(|row| (key.row_id, row)), gone })
}

/// The times of a deal as the window rules read them, with the two opinion rows
/// that they come from.
struct Loaded {
    times: DealTimes,
    sides: [Side; 2],
}

async fn load_sides<H: AppHost>(host: &H, deal_key: &str) -> Result<Option<Loaded>, Response> {
    let Some(row) = store::read::<H, TimesRow>(host, DEAL_TIMES, deal_key).await? else {
        return Ok(None);
    };
    let sides = [
        side(host, deal_key, &row.quote_author_did).await?,
        side(host, deal_key, &row.counterparty_did).await?,
    ];
    let party = |side: &Side, final_at| PartyTimes {
        first_opinion_at: side.listed.as_ref().map(|(_, row)| row.first_received_at_secs),
        final_at,
    };
    let times = DealTimes {
        seen_at: row.seen_at_secs,
        formed_at: row.formed_at_secs,
        quote_author: party(&sides[0], row.quote_author_final_at_secs),
        counterparty: party(&sides[1], row.counterparty_final_at_secs),
    };
    Ok(Some(Loaded { times, sides }))
}

/// The times of a deal, when the exchange saw it.
pub(super) async fn load<H: AppHost>(
    host: &H,
    deal_key: &str,
) -> Result<Option<DealTimes>, Response> {
    Ok(load_sides(host, deal_key).await?.map(|loaded| loaded.times))
}

/// Stores from when each opinion of the deal is public. Every write that can
/// change a time calls it, also when it changed nothing, so the next send heals
/// a write that stopped before this.
pub(super) async fn settle<H: AppHost>(host: &H, deal_key: &str) -> Result<(), Response> {
    let Some(loaded) = load_sides(host, deal_key).await? else { return Ok(()) };
    // Without one side's times the result could be later than the stored one,
    // and a published opinion would close again.
    if loaded.sides.iter().any(|side| side.gone) {
        return Ok(());
    }
    let publish_at = loaded.times.resolution_end();
    for (row_id, row) in loaded.sides.iter().filter_map(|side| side.listed.as_ref()) {
        if row.taken_sealed == 0 && row.publish_at_secs != publish_at {
            let patch = json!({ "publish_at_secs": publish_at });
            store::patch(host, OPINIONS, row_id, &patch).await?;
        }
    }
    Ok(())
}
