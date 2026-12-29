//! The published opinions about one subject: a page of them, and their counts.

use serde_json::{Value, json};
use syneroym_app_host::{
    AppDataLayer, AppHost,
    types::data_layer::{QueryOptions, RawQueryResult, SqlValue},
};
use syneroym_roym_core::{
    envelope::Response,
    method::exchange::opinions::{OpinionItem, OpinionTotals},
    reputation::windows::OpinionState,
};

use super::{
    opinion_item,
    opinion_rows::OpinionRow,
    rows::{self, OPINIONS},
    times,
};

/// What the public sees of the opinions about `subject_did` at `now`.
fn published(subject_did: &str, now: u64) -> Value {
    json!({ "subject_did": subject_did, "publish_at_secs": { "$lte": now } })
}

/// The rows of one page, newest first, and where the next one starts.
pub(super) async fn rows<H: AppHost>(
    host: &H,
    subject_did: &str,
    now: u64,
    limit: u32,
    cursor: Option<String>,
) -> Result<(Vec<(String, OpinionRow)>, Option<String>), Response> {
    let options = QueryOptions {
        filter: Some(published(subject_did, now).to_string()),
        limit: Some(limit),
        cursor,
    };
    let page = AppDataLayer::query(host, OPINIONS.to_string(), options)
        .await
        .map_err(|e| Response::internal_error(e.to_string()))?;
    let mut rows = Vec::with_capacity(page.records.len());
    for record in page.records {
        let row = serde_json::from_slice(&record.payload)
            .map_err(|e| Response::internal_error(e.to_string()))?;
        rows.push((record.id, row));
    }
    Ok((rows, page.next_cursor))
}

/// The item of a row. The state is computed again from the times, so that a
/// wrong stored date hides an opinion and never shows it.
pub(super) async fn item<H: AppHost>(
    host: &H,
    row: &OpinionRow,
    now: u64,
) -> Result<Option<OpinionItem>, Response> {
    let deal_key = rows::deal_of_key(&row.key);
    let Some(loaded) = times::load_all(host, deal_key).await? else { return Ok(None) };
    if loaded.times.state_at(now) != OpinionState::Published {
        return Ok(None);
    }
    opinion_item::item(host, row, &loaded.row, &loaded.times).await
}

/// Counts in the database. An opinion the owner removed counts in nothing.
pub(super) async fn totals<H: AppHost>(
    host: &H,
    subject_did: &str,
    now: u64,
) -> Result<OpinionTotals, Response> {
    let mut matching = published(subject_did, now);
    matching["removed"] = json!(0);
    let pipeline = json!({
        "$match": matching,
        "$group": {
            "_id": "rating",
            "opinions": { "$sum": 1 },
            "withdrawn": { "$sum": "withdrawn" },
        },
    });
    let answer = AppDataLayer::aggregate(host, OPINIONS.to_string(), pipeline.to_string())
        .await
        .map_err(|e| Response::internal_error(e.to_string()))?;
    Ok(sum(&answer))
}

/// Adds up the groups, one for each rating.
fn sum(answer: &RawQueryResult) -> OpinionTotals {
    let mut totals = OpinionTotals::default();
    let column = |name: &str| answer.columns.iter().position(|column| column == name);
    let (Some(rating), Some(opinions), Some(withdrawn)) =
        (column("_id"), column("opinions"), column("withdrawn"))
    else {
        return totals;
    };
    let number = |value: Option<&SqlValue>| match value {
        Some(SqlValue::Integer(n)) => u64::try_from(*n).unwrap_or(0),
        _ => 0,
    };
    for row in &answer.rows {
        let count = number(row.get(opinions));
        totals.opinions += count;
        totals.withdrawn += number(row.get(withdrawn));
        match row.get(rating) {
            Some(SqlValue::Integer(0)) => totals.rated_0 += count,
            Some(SqlValue::Integer(1)) => totals.rated_1 += count,
            Some(SqlValue::Integer(2)) => totals.rated_2 += count,
            _ => totals.unrated += count,
        }
    }
    totals
}
