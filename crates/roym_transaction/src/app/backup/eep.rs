//! The `transaction` backup ledger rows of the two EEP passes.

use std::collections::HashMap;

use serde_json::Value;
use syneroym_roym_core::{deal::CommitmentKind, envelope::Response};

use super::sections::ValidatedLedgerRow;
use crate::app::{
    AgreementRow,
    ledger::{LedgerKind, LedgerRow},
};

/// The ledger row that ends the issue pass for one `eep-issue` commitment.
/// The bundle must hold the agreement, the commitment and a known outcome.
pub(crate) fn validate_eep_issue_entry(
    id: &str,
    rest: &str,
    payload: Value,
    agreements_map: &HashMap<String, AgreementRow>,
) -> Result<ValidatedLedgerRow, Response> {
    let Some((agreement, commitment_id)) = rest.rsplit_once(':') else {
        return Err(Response::invalid_params(format!(
            "ledger '{id}': expected eep-sent:<agreement>:<commitment>"
        )));
    };
    let row = ledger_row(id, payload)?;
    if row.kind != LedgerKind::EepIssue
        || row.agreement != agreement
        || row.commitment_id.as_deref() != Some(commitment_id)
    {
        return Err(Response::invalid_params(format!(
            "ledger '{id}': the row does not name this agreement and commitment"
        )));
    }
    if !matches!(row.state.as_deref(), Some("sent" | "ended" | "refused")) {
        return Err(Response::invalid_params(format!(
            "ledger '{id}': unknown outcome '{}'",
            row.state.unwrap_or_default()
        )));
    }
    let Some(agr) = agreements_map.get(agreement) else {
        return Err(Response::invalid_params(format!(
            "ledger '{id}': names unheld agreement '{agreement}'"
        )));
    };
    if !agr
        .terms
        .commitments
        .iter()
        .any(|c| c.commitment_id == commitment_id && c.kind == CommitmentKind::EepIssue)
    {
        return Err(Response::invalid_params(format!(
            "ledger '{id}': names no eep-issue commitment of the agreement"
        )));
    }
    Ok(ValidatedLedgerRow::EepIssue(row))
}

/// The ledger row that ends the resolve pass for one `eep-return`
/// commitment. The bundle must hold the agreement, the commitment and a
/// known outcome.
pub(crate) fn validate_eep_return_entry(
    id: &str,
    rest: &str,
    payload: Value,
    agreements_map: &HashMap<String, AgreementRow>,
) -> Result<ValidatedLedgerRow, Response> {
    let Some((agreement, commitment_id)) = rest.rsplit_once(':') else {
        return Err(Response::invalid_params(format!(
            "ledger '{id}': expected eep-resolved:<agreement>:<commitment>"
        )));
    };
    let row = ledger_row(id, payload)?;
    if row.kind != LedgerKind::EepReturn
        || row.agreement != agreement
        || row.commitment_id.as_deref() != Some(commitment_id)
    {
        return Err(Response::invalid_params(format!(
            "ledger '{id}': the row does not name this agreement and commitment"
        )));
    }
    if !matches!(row.state.as_deref(), Some("closed" | "reinstated" | "ended" | "refused")) {
        return Err(Response::invalid_params(format!(
            "ledger '{id}': unknown outcome '{}'",
            row.state.unwrap_or_default()
        )));
    }
    let Some(agr) = agreements_map.get(agreement) else {
        return Err(Response::invalid_params(format!(
            "ledger '{id}': names unheld agreement '{agreement}'"
        )));
    };
    if !agr
        .terms
        .commitments
        .iter()
        .any(|c| c.commitment_id == commitment_id && c.kind == CommitmentKind::EepReturn)
    {
        return Err(Response::invalid_params(format!(
            "ledger '{id}': names no eep-return commitment of the agreement"
        )));
    }
    Ok(ValidatedLedgerRow::EepReturn(row))
}

fn ledger_row(id: &str, payload: Value) -> Result<LedgerRow, Response> {
    serde_json::from_value(payload)
        .map_err(|e| Response::invalid_params(format!("ledger '{id}': invalid row: {e}")))
}
