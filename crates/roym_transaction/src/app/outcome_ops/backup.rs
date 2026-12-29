//! The `outcomes` section of a backup.
//!
//! An export is one answer of bounded size, and a signed record is large. So no
//! row carries its signed text. A record that was still on its way is stopped
//! by the import, and the owner signs a new one. A final proof on its way is
//! watched again instead.

use serde_json::{Value, json};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{envelope::Response, paging};

use super::state::{OutcomeKind, OutcomeRow, SEND_LOST, row_id};
use crate::app::{OUTCOMES, put_row, refusal::refusal};

pub(crate) async fn export_rows<H: AppHost>(host: &H) -> Result<Vec<Value>, String> {
    paging::filter_map(host, OUTCOMES, None, |record| {
        let mut row: OutcomeRow = serde_json::from_slice(&record.payload).ok()?;
        row.envelope = None;
        Some(json!({ "id": record.id, "payload": row }))
    })
    .await
}

pub(crate) fn validate_section(rows: &[Value]) -> Result<Vec<OutcomeRow>, Response> {
    rows.iter()
        .map(|r| {
            let mut row: OutcomeRow =
                serde_json::from_value(r["payload"].clone()).map_err(|_| refusal("bad-outcome"))?;
            if r["id"].as_str() != Some(&row_id(&row.agreement, row.kind)) {
                return Err(refusal("bad-outcome"));
            }
            if row.state.is_open() {
                match row.kind {
                    // No person would sign a new one, so the drive does.
                    OutcomeKind::FinalProof => row.watch_again(),
                    _ => row.stop(SEND_LOST),
                }
            }
            row.envelope = None;
            Ok(row)
        })
        .collect()
}

pub(crate) async fn write_rows<H: AppHost>(host: &H, rows: &[OutcomeRow]) -> Result<(), Response> {
    for row in rows {
        put_row(host, OUTCOMES, &row_id(&row.agreement, row.kind), row)
            .await
            .map_err(Response::internal_error)?;
    }
    Ok(())
}
