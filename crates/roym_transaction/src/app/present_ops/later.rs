//! The commitment failures and steps that a presentation may carry.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{deal::sd::SignedTerms, envelope::Response};

use crate::app::{
    LEDGER, SendState, get_row,
    ledger::{FailureRow, failure_id},
    step_ops,
};

/// The failure record of each commitment that has one.
pub(super) async fn collect_failures<H: AppHost>(
    host: &H,
    agreement: &str,
    signed_terms: &SignedTerms,
    records: &mut Vec<String>,
) -> Result<(), Response> {
    for c in &signed_terms.commitments {
        let key = failure_id(agreement, &c.commitment_id);
        let row: Option<FailureRow> =
            get_row(host, LEDGER, &key).await.map_err(Response::internal_error)?;
        records.extend(row.map(|r| r.envelope));
    }
    Ok(())
}

/// Every step of the agreement that the other party has, or may have. A step
/// whose card never left this node is not part of what the two share.
pub(super) async fn collect_steps<H: AppHost>(
    host: &H,
    agreement: &str,
    records: &mut Vec<String>,
) -> Result<(), Response> {
    let rows = step_ops::rows_in_order(host, agreement).await.map_err(Response::internal_error)?;
    records.extend(
        rows.into_iter().filter(|r| r.state != SendState::NotSent).map(|r| r.half.envelope),
    );
    Ok(())
}
