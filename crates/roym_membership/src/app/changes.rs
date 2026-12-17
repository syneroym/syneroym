//! `membership.changes`: pages of members whose status changed.

use serde_json::json;
use syneroym_app_host::{
    AppDataLayer, AppHost,
    types::data_layer::{QueryOptions, RecordReadValue},
};
use syneroym_roym_core::{
    browse::serialized_len,
    clock,
    envelope::Response,
    method::{
        Reply,
        membership::{
            MemberStatusRow, MembershipChangesInput, MembershipChangesNext, MembershipChangesOutput,
        },
    },
    paging,
};

#[cfg(test)]
mod tests;

use super::{
    STATUS, ensure_coll, issuer_did,
    status::{StatusRow, status_indexes},
};

pub(in crate::app) const PAGE_LIMIT: u32 = 100;
pub(in crate::app) const PAGE_MAX_BYTES: usize = 512 * 1024;
pub(in crate::app) const RELOAD_AGE_SECS: u64 = 30 * 24 * 3600;

fn decode_rows(records: Vec<RecordReadValue>) -> Vec<StatusRow> {
    records
        .into_iter()
        .filter_map(|r| serde_json::from_slice::<StatusRow>(&r.payload).ok())
        .collect()
}

async fn prune_empty_rows<H: AppHost>(host: &H, now: u64) -> Result<(), String> {
    let floor = now.saturating_sub(RELOAD_AGE_SECS);
    let filter = json!({ "empty_since_secs": { "$lte": floor } }).to_string();
    let page = AppDataLayer::query(
        host,
        STATUS.to_string(),
        QueryOptions { filter: Some(filter), limit: Some(100), cursor: None },
    )
    .await
    .map_err(|e| e.to_string())?;
    for record in page.records {
        if let Ok(row) = serde_json::from_slice::<StatusRow>(&record.payload)
            && row.evidence.credentials.is_empty()
            && row.evidence.revocations.is_empty()
            && row.evidence.decisions.is_empty()
        {
            AppDataLayer::delete(host, STATUS.to_string(), record.id)
                .await
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub(crate) async fn changes<H: AppHost>(
    host: &H,
    input: MembershipChangesInput,
) -> Reply<MembershipChangesOutput> {
    super::require_authority(host).await?;
    let limit = input.limit.unwrap_or(PAGE_LIMIT);
    if !(1..=PAGE_LIMIT).contains(&limit) {
        return Err(Response::invalid_params(format!("limit must be 1..={PAGE_LIMIT}")));
    }
    let now = clock::now_secs();
    if let Err(e) = ensure_coll(host, STATUS, &status_indexes()).await {
        return Err(Response::internal_error(e));
    }

    let (rows, full_had_more) = if input.since_secs == 0 {
        read_full(host, input.after_member.as_deref()).await?
    } else {
        let filter = json!({ "updated_at_secs": { "$gte": input.since_secs } }).to_string();
        let mut rows: Vec<StatusRow> = match paging::query_all(host, STATUS, Some(filter)).await {
            Ok(v) => v,
            Err(e) => return Err(Response::internal_error(e)),
        };
        rows.sort_by(|a, b| {
            a.updated_at_secs.cmp(&b.updated_at_secs).then(a.member_did.cmp(&b.member_did))
        });
        match input.after_member.as_deref() {
            Some(after) => rows.retain(|row| {
                (row.updated_at_secs, row.member_did.as_str()) > (input.since_secs, after)
            }),
            None => rows.retain(|row| row.updated_at_secs >= input.since_secs),
        }
        (rows, false)
    };

    let issuer = issuer_did(host).await.unwrap_or_default();
    let mut output = MembershipChangesOutput {
        issuer_did: issuer,
        members: Vec::new(),
        next: None,
        reload: input.since_secs > 0 && input.since_secs < now.saturating_sub(RELOAD_AGE_SECS),
        answered_at_secs: now,
    };
    let mut remaining = rows.into_iter();
    let mut last_position: Option<(u64, String)> = None;
    let mut cut_byte = false;
    for row in remaining.by_ref() {
        let item = MemberStatusRow {
            member_did: row.member_did.clone(),
            evidence: row.evidence,
            updated_at_secs: row.updated_at_secs,
        };
        output.members.push(item);
        if output.members.len() > 1 && serialized_len(&output) > PAGE_MAX_BYTES {
            output.members.pop();
            cut_byte = true;
            break;
        }
        last_position = Some((row.updated_at_secs, row.member_did));
        if output.members.len() as u32 >= limit {
            break;
        }
    }
    let more = cut_byte || remaining.next().is_some() || full_had_more;
    if more && let Some((updated_at_secs, member_did)) = last_position {
        output.next = Some(if input.since_secs == 0 {
            MembershipChangesNext { since_secs: 0, after_member: Some(member_did) }
        } else {
            MembershipChangesNext { since_secs: updated_at_secs, after_member: Some(member_did) }
        });
    }
    // Pruning is best effort: a prune failure must not fail a page that is
    // already built. Guests have no logging interface, so the error is
    // dropped; the next read tries again.
    let _ = prune_empty_rows(host, now).await;
    Ok(output)
}

async fn read_full<H: AppHost>(
    host: &H,
    after: Option<&str>,
) -> Result<(Vec<StatusRow>, bool), Response> {
    let page = AppDataLayer::query(
        host,
        STATUS.to_string(),
        QueryOptions { filter: None, limit: Some(PAGE_LIMIT), cursor: after.map(str::to_string) },
    )
    .await
    .map_err(|e| Response::internal_error(e.to_string()))?;
    Ok((decode_rows(page.records), page.next_cursor.is_some()))
}
