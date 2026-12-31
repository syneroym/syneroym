//! What other people showed about themselves. The rows are a private copy of
//! this node: they hold what was checked and no signed text, and they are in
//! no backup.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use syneroym_app_host::{
    AppDataLayer, AppHost,
    types::data_layer::{IndexType, SqlValue},
};
use syneroym_roym_core::{
    paging::Pages, presentation::PresentationView, reputation::show::StandingTotal,
};

use crate::app::{delete_row, ensure_coll, idx};

/// One row for each deal that a person showed.
pub(crate) const SHOWN_DEALS: &str = "shown_deals";
/// One row for each person who showed a standing card.
pub(crate) const STANDING_CARDS: &str = "standing_cards";

/// The most deals of one person that are kept.
pub(crate) const MAX_DEALS_PER_SIGNER: usize = 50;
/// The most deals that are kept in all.
pub(crate) const MAX_SHOWN_DEALS: u64 = 2_000;
/// The most standing cards that are kept.
pub(crate) const MAX_STANDING_CARDS: u64 = 2_000;

pub(crate) async fn ensure_collections<H: AppHost>(host: &H) -> Result<(), String> {
    let signer = idx("signer_did", IndexType::String);
    let arrived = idx("arrived_at_secs", IndexType::Numeric);
    ensure_coll(host, SHOWN_DEALS, &[signer, arrived.clone()]).await?;
    ensure_coll(host, STANDING_CARDS, &[arrived]).await
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ShownDealRow {
    pub(crate) signer_did: String,
    pub(crate) agreement: String,
    pub(crate) record_id: String,
    pub(crate) signed_at_secs: u64,
    pub(crate) arrived_at_secs: u64,
    pub(crate) view: PresentationView,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StandingRow {
    pub(crate) signer_did: String,
    pub(crate) record_id: String,
    pub(crate) signed_at_secs: u64,
    pub(crate) arrived_at_secs: u64,
    pub(crate) first_agreement_at_secs: u64,
    pub(crate) agreements: u32,
    pub(crate) distinct_counterparties: u32,
    pub(crate) outstanding: Vec<StandingTotal>,
}

pub(crate) fn deal_row_id(signer: &str, agreement: &str) -> String {
    format!("{signer}|{agreement}")
}

/// How long a shown record stays after it arrived.
const KEEP_SECS: u64 = 90 * 86_400;
/// The most old records that one run removes.
const MAX_REMOVED_PER_RUN: usize = 20;

/// Removes the records that arrived more than 90 days before `now`, a few at a
/// run.
pub(crate) async fn remove_old<H: AppHost>(host: &H, now: u64) -> Result<(), String> {
    ensure_collections(host).await?;
    let floor = now.saturating_sub(KEEP_SECS);
    let filter = json!({ "arrived_at_secs": { "$lt": floor } }).to_string();
    let mut left = MAX_REMOVED_PER_RUN;
    for collection in [SHOWN_DEALS, STANDING_CARDS] {
        let ids = first_ids(host, collection, filter.clone(), left).await?;
        for id in &ids {
            delete_row(host, collection, id).await?;
        }
        left -= ids.len();
    }
    Ok(())
}

/// The ids of at most `limit` rows that match. Their payloads are not decoded.
async fn first_ids<H: AppHost>(
    host: &H,
    collection: &str,
    filter: String,
    limit: usize,
) -> Result<Vec<String>, String> {
    if limit == 0 {
        return Ok(Vec::new());
    }
    let size = u32::try_from(limit).unwrap_or(u32::MAX);
    let mut pages = Pages::new(host, collection, Some(filter)).with_page_size(size);
    let page = pages.next_page().await?;
    Ok(page.into_iter().flatten().take(limit).map(|row| row.id).collect())
}

/// The rows of one value of the grouped field.
struct Group {
    key: String,
    rows: u64,
    first_arrived: u64,
}

/// What to group and in which order.
struct Grouping<'a> {
    collection: &'a str,
    /// Only the rows of this person.
    signer: Option<&'a str>,
    by: &'a str,
    /// `"rows"` for the groups with the most rows first, `"at"` for the group
    /// with the oldest arrival first.
    order: &'a str,
    limit: usize,
}

async fn groups<H: AppHost>(host: &H, grouping: Grouping<'_>) -> Result<Vec<Group>, String> {
    let direction = if grouping.order == "rows" { -1 } else { 1 };
    let mut pipeline = Map::new();
    if let Some(signer) = grouping.signer {
        pipeline.insert("$match".to_string(), json!({ "signer_did": signer }));
    }
    pipeline.insert(
        "$group".to_string(),
        json!({
            "_id": grouping.by,
            "rows": { "$sum": 1 },
            "at": { "$min": "arrived_at_secs" },
        }),
    );
    pipeline.insert("$sort".to_string(), json!({ grouping.order: direction }));
    pipeline.insert("$limit".to_string(), json!(grouping.limit));
    let answer = AppDataLayer::aggregate(
        host,
        grouping.collection.to_string(),
        Value::Object(pipeline).to_string(),
    )
    .await
    .map_err(|e| e.to_string())?;
    let column = |name: &str| answer.columns.iter().position(|c| c == name);
    let (Some(id), Some(rows), Some(at)) = (column("_id"), column("rows"), column("at")) else {
        return Err("the groups have no columns".to_string());
    };
    Ok(answer
        .rows
        .iter()
        .filter_map(|row| match (row.get(id), row.get(rows), row.get(at)) {
            (
                Some(SqlValue::Text(key)),
                Some(SqlValue::Integer(n)),
                Some(SqlValue::Integer(at)),
            ) => Some(Group {
                key: key.clone(),
                rows: u64::try_from(*n).unwrap_or(0),
                first_arrived: u64::try_from(*at).unwrap_or(0),
            }),
            _ => None,
        })
        .collect())
}

async fn count_all<H: AppHost>(host: &H, collection: &str) -> Result<u64, String> {
    let pipeline = json!({ "$group": { "_id": null, "rows": { "$sum": 1 } } });
    let answer = AppDataLayer::aggregate(host, collection.to_string(), pipeline.to_string())
        .await
        .map_err(|e| e.to_string())?;
    Ok(match answer.rows.first().and_then(|row| row.first()) {
        Some(SqlValue::Integer(n)) => u64::try_from(*n).unwrap_or(0),
        _ => 0,
    })
}

/// Removes what is over a limit after a new deal of `signer` was written. A
/// card is never refused because a store is full.
pub(crate) async fn trim_deals<H: AppHost>(host: &H, signer: &str) -> Result<(), String> {
    let own = groups(
        host,
        Grouping {
            collection: SHOWN_DEALS,
            signer: Some(signer),
            by: "agreement",
            order: "at",
            limit: MAX_DEALS_PER_SIGNER + 1,
        },
    )
    .await?;
    if own.len() > MAX_DEALS_PER_SIGNER
        && let Some(oldest) = own.first()
    {
        delete_row(host, SHOWN_DEALS, &deal_row_id(signer, &oldest.key)).await?;
    }
    if count_all(host, SHOWN_DEALS).await? > MAX_SHOWN_DEALS {
        remove_of_the_biggest_holder(host).await?;
    }
    Ok(())
}

/// Removes the oldest deal of the person who holds the most, and of all the
/// people who hold that many, the oldest one. So many false identities cannot
/// stop a new person from showing a deal.
async fn remove_of_the_biggest_holder<H: AppHost>(host: &H) -> Result<(), String> {
    let Some(signer) = biggest_holder(host).await? else { return Ok(()) };
    let oldest = groups(
        host,
        Grouping {
            collection: SHOWN_DEALS,
            signer: Some(&signer),
            by: "agreement",
            order: "at",
            limit: 1,
        },
    )
    .await?;
    match oldest.first() {
        Some(deal) => delete_row(host, SHOWN_DEALS, &deal_row_id(&signer, &deal.key)).await,
        None => Ok(()),
    }
}

async fn biggest_holder<H: AppHost>(host: &H) -> Result<Option<String>, String> {
    // Holders of two or more deals are at most half of the store, so all of
    // those with the most fit in one answer.
    let by_count = groups(host, holders("rows", 1_000)).await?;
    let Some(most) = by_count.first().map(|g| g.rows) else { return Ok(None) };
    if most == 1 {
        return Ok(groups(host, holders("at", 1)).await?.into_iter().next().map(|g| g.key));
    }
    let oldest = by_count.into_iter().filter(|g| g.rows == most).min_by_key(|g| g.first_arrived);
    Ok(oldest.map(|g| g.key))
}

fn holders(order: &str, limit: usize) -> Grouping<'_> {
    Grouping { collection: SHOWN_DEALS, signer: None, by: "signer_did", order, limit }
}

/// Removes the oldest standing card when there are too many.
pub(crate) async fn trim_standing<H: AppHost>(host: &H) -> Result<(), String> {
    if count_all(host, STANDING_CARDS).await? <= MAX_STANDING_CARDS {
        return Ok(());
    }
    let oldest = Grouping {
        collection: STANDING_CARDS,
        signer: None,
        by: "signer_did",
        order: "at",
        limit: 1,
    };
    match groups(host, oldest).await?.first() {
        Some(card) => delete_row(host, STANDING_CARDS, &card.key).await,
        None => Ok(()),
    }
}
