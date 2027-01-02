//! Record-level checks for deposit proofs of EEP records.
//!
//! A host function verifies the receiver's signed service record and the HPKE
//! deposit proof; this pure module checks the binding record, the JSON method
//! and record placement inside the sealed call, the record's own signer, and
//! the 24-hour and `answer_by_secs` time bounds.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

use crate::{
    eep::{
        self, AcknowledgedType, EEP_VERSION, EepAcknowledgementPayload, EepPayload,
        requests::{
            self, EVIDENCE_MAX_AGE_SECS, EepDeclinePayload, EepDemandPayload,
            EepHoldingsRequestPayload, EepSplitRequestPayload,
        },
    },
    envelope::Request,
    record::{
        RECORD_EEP, RECORD_EEP_ACKNOWLEDGEMENT, RECORD_EEP_DEMAND, RECORD_EEP_SPLIT_REQUEST,
        VerifiedRecord,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EvidenceRow {
    Demand,
    SplitRequest,
    HoldingsRequest,
    Acknowledgement,
    Decline,
    ReissueRequest,
}

/// Checked deposit facts returned by the host's proof verifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedDepositFacts {
    pub destination: String,
    pub sender: String,
    pub mailbox: String,
    pub stored_at_secs: u64,
    pub request: String,
    pub sender_key_good: bool,
    pub final_delivered_at: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum EvidenceError {
    #[error("binding mismatch: {0}")]
    BindingMismatch(String),
    #[error("record mismatch: {0}")]
    RecordMismatch(String),
    #[error("the record was signed more than 24 hours before the mailbox stored it")]
    RecordTooOld,
    #[error("the demand was stored after its answer_by_secs")]
    AfterAnswerBy,
}

impl EvidenceError {
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::BindingMismatch(_) => "binding-mismatch",
            Self::RecordMismatch(_) => "record-mismatch",
            Self::RecordTooOld => "record-too-old",
            Self::AfterAnswerBy => "after-answer-by",
        }
    }
}

/// Checks the binding record, the JSON method and byte-identical record
/// placement in `facts.request`, the record's signer, and the time rules.
pub fn check_record(
    row: EvidenceRow,
    facts: &CheckedDepositFacts,
    record: &VerifiedRecord,
    record_envelope: &str,
    binding: &VerifiedRecord,
) -> Result<(), EvidenceError> {
    let req: Request = serde_json::from_str(&facts.request)
        .map_err(|e| EvidenceError::RecordMismatch(format!("request JSON: {e}")))?;
    let answer_by = match row {
        EvidenceRow::Decline => check_decline_row(facts, &req, record, record_envelope, binding)?,
        _ => check_holder_request_row(row, facts, &req, record, record_envelope, binding)?,
    };
    if let Some(deadline) = answer_by
        && facts.stored_at_secs > deadline
    {
        return Err(EvidenceError::AfterAnswerBy);
    }
    if record.issued_at_secs.saturating_add(EVIDENCE_MAX_AGE_SECS) < facts.stored_at_secs {
        return Err(EvidenceError::RecordTooOld);
    }
    Ok(())
}

fn check_eep_binding(
    facts: &CheckedDepositFacts,
    binding: &VerifiedRecord,
) -> Result<EepPayload, EvidenceError> {
    if binding.record_type != RECORD_EEP || binding.version != EEP_VERSION {
        return Err(EvidenceError::BindingMismatch("binding is not an eep record".to_string()));
    }
    let payload = eep::parse_payload(&binding.payload)
        .map_err(|e| EvidenceError::BindingMismatch(e.to_string()))?;
    eep::check_payload(&payload, binding)
        .map_err(|e| EvidenceError::BindingMismatch(e.to_string()))?;
    if payload.issuer_address != facts.destination {
        return Err(EvidenceError::BindingMismatch(
            "binding issuer_address does not match deposit destination".to_string(),
        ));
    }
    Ok(payload)
}

fn check_holder_request_row(
    row: EvidenceRow,
    facts: &CheckedDepositFacts,
    req: &Request,
    record: &VerifiedRecord,
    record_envelope: &str,
    binding: &VerifiedRecord,
) -> Result<Option<u64>, EvidenceError> {
    let ver = check_eep_binding(facts, binding)?;
    match row {
        EvidenceRow::Demand => check_demand_evidence(&ver, binding, req, record, record_envelope),
        EvidenceRow::SplitRequest => {
            check_split_evidence(&ver, binding, req, record, record_envelope)?;
            Ok(None)
        }
        EvidenceRow::HoldingsRequest => {
            check_holdings_evidence(&ver, req, record, record_envelope)?;
            Ok(None)
        }
        EvidenceRow::Acknowledgement => {
            check_ack_evidence(&ver, binding, req, record, record_envelope)?;
            Ok(None)
        }
        EvidenceRow::ReissueRequest => {
            check_reissue_evidence(&ver, binding, req, record, record_envelope)?;
            Ok(None)
        }
        EvidenceRow::Decline => unreachable!("handled in check_decline_row"),
    }
}

fn check_demand_evidence(
    ver: &EepPayload,
    binding: &VerifiedRecord,
    req: &Request,
    record: &VerifiedRecord,
    record_envelope: &str,
) -> Result<Option<u64>, EvidenceError> {
    let payload: EepDemandPayload = serde_json::from_value(record.payload.clone())
        .map_err(|e| EvidenceError::RecordMismatch(format!("demand payload: {e}")))?;
    requests::check_demand(&payload, record)
        .map_err(|e| EvidenceError::RecordMismatch(e.to_string()))?;
    if ver.eep_id != payload.eep_id || ver.issuer_did != payload.issuer_did {
        return Err(EvidenceError::BindingMismatch(
            "demand EEP does not match binding".to_string(),
        ));
    }
    if binding.record_id != payload.eep_record {
        return Err(EvidenceError::BindingMismatch(
            "demand names another version than the binding".to_string(),
        ));
    }
    if req.method != "obligation.demand" {
        return Err(EvidenceError::RecordMismatch("wrong method for demand".to_string()));
    }
    if req.params.get("demand").and_then(Value::as_str) != Some(record_envelope) {
        return Err(EvidenceError::RecordMismatch(
            "demand envelope missing or differs in request".to_string(),
        ));
    }
    if record.issuer != ver.holder_did {
        return Err(EvidenceError::RecordMismatch("demand signer is not the holder".to_string()));
    }
    Ok(Some(payload.answer_by_secs))
}

fn check_split_evidence(
    ver: &EepPayload,
    binding: &VerifiedRecord,
    req: &Request,
    record: &VerifiedRecord,
    record_envelope: &str,
) -> Result<(), EvidenceError> {
    let payload: EepSplitRequestPayload = serde_json::from_value(record.payload.clone())
        .map_err(|e| EvidenceError::RecordMismatch(format!("split payload: {e}")))?;
    requests::check_split_request(&payload, record)
        .map_err(|e| EvidenceError::RecordMismatch(e.to_string()))?;
    if ver.eep_id != payload.eep_id || ver.issuer_did != payload.issuer_did {
        return Err(EvidenceError::BindingMismatch("split EEP does not match binding".to_string()));
    }
    if binding.record_id != payload.eep_record {
        return Err(EvidenceError::BindingMismatch(
            "split request names another version than the binding".to_string(),
        ));
    }
    if req.method != "obligation.split" {
        return Err(EvidenceError::RecordMismatch("wrong method for split request".to_string()));
    }
    if req.params.get("request").and_then(Value::as_str) != Some(record_envelope) {
        return Err(EvidenceError::RecordMismatch(
            "split request missing or differs in request".to_string(),
        ));
    }
    if record.issuer != ver.holder_did {
        return Err(EvidenceError::RecordMismatch("split signer is not the holder".to_string()));
    }
    Ok(())
}

fn check_reissue_evidence(
    ver: &EepPayload,
    binding: &VerifiedRecord,
    req: &Request,
    record: &VerifiedRecord,
    record_envelope: &str,
) -> Result<(), EvidenceError> {
    let payload: crate::eep::transfer::EepReissueRequestPayload =
        serde_json::from_value(record.payload.clone())
            .map_err(|e| EvidenceError::RecordMismatch(format!("reissue payload: {e}")))?;
    if payload.eep_id != ver.eep_id
        || payload.version != ver.version
        || payload.eep_record != binding.record_id
    {
        return Err(EvidenceError::BindingMismatch(
            "reissue request does not name the binding version".to_string(),
        ));
    }
    if req.method != "obligation.reissue" {
        return Err(EvidenceError::RecordMismatch("wrong method for reissue request".to_string()));
    }
    if req.params.get("request").and_then(Value::as_str) != Some(record_envelope) {
        return Err(EvidenceError::RecordMismatch(
            "reissue request missing or differs in request".to_string(),
        ));
    }
    let Some(endorsement_env) = req.params.get("endorsement").and_then(Value::as_str) else {
        return Err(EvidenceError::RecordMismatch("endorsement missing in request".to_string()));
    };
    let end_env = crate::record::Envelope::from_json(endorsement_env)
        .map_err(|e| EvidenceError::RecordMismatch(format!("endorsement: {e}")))?;
    if end_env.record_type != crate::record::RECORD_EEP_ENDORSEMENT {
        return Err(EvidenceError::RecordMismatch("not an endorsement".to_string()));
    }
    let end_id = end_env
        .record_id()
        .map_err(|e| EvidenceError::RecordMismatch(format!("endorsement id: {e}")))?;
    let end: crate::eep::transfer::EepEndorsementPayload = serde_json::from_value(end_env.payload)
        .map_err(|e| EvidenceError::RecordMismatch(format!("endorsement payload: {e}")))?;
    if payload.endorsement != end_id
        || end.eep_id != ver.eep_id
        || end.version != ver.version
        || end.eep_record != binding.record_id
    {
        return Err(EvidenceError::RecordMismatch(
            "request does not name this endorsement and version".to_string(),
        ));
    }
    if record.issuer != end.to_did && record.issuer != end.from_did {
        return Err(EvidenceError::RecordMismatch(
            "reissue request signer is not the endorsement's holder".to_string(),
        ));
    }
    Ok(())
}

fn check_holdings_evidence(
    ver: &EepPayload,
    req: &Request,
    record: &VerifiedRecord,
    record_envelope: &str,
) -> Result<(), EvidenceError> {
    let payload: EepHoldingsRequestPayload = serde_json::from_value(record.payload.clone())
        .map_err(|e| EvidenceError::RecordMismatch(format!("holdings payload: {e}")))?;
    requests::check_holdings_request(&payload, record)
        .map_err(|e| EvidenceError::RecordMismatch(e.to_string()))?;
    if ver.issuer_did != payload.issuer_did || ver.holder_did != record.issuer {
        return Err(EvidenceError::BindingMismatch(
            "binding does not name this issuer and holder".to_string(),
        ));
    }
    if req.method != "obligation.holdings" {
        return Err(EvidenceError::RecordMismatch("wrong method for holdings request".to_string()));
    }
    if req.params.get("request").and_then(Value::as_str) != Some(record_envelope) {
        return Err(EvidenceError::RecordMismatch(
            "holdings request missing or differs in request".to_string(),
        ));
    }
    Ok(())
}

fn check_ack_evidence(
    ver: &EepPayload,
    binding: &VerifiedRecord,
    req: &Request,
    record: &VerifiedRecord,
    record_envelope: &str,
) -> Result<(), EvidenceError> {
    if record.record_type != RECORD_EEP_ACKNOWLEDGEMENT
        || record.version != eep::EEP_ACKNOWLEDGEMENT_VERSION
    {
        return Err(EvidenceError::RecordMismatch("not an eep-acknowledgement".to_string()));
    }
    let payload: EepAcknowledgementPayload = serde_json::from_value(record.payload.clone())
        .map_err(|e| EvidenceError::RecordMismatch(format!("ack payload: {e}")))?;
    if record.issuer != payload.holder_did || record.subject != payload.acknowledges {
        return Err(EvidenceError::RecordMismatch("acknowledgement signer mismatch".to_string()));
    }
    if ver.eep_id != payload.eep_id || ver.issuer_did != payload.issuer_did {
        return Err(EvidenceError::BindingMismatch("ack EEP does not match binding".to_string()));
    }
    if ver.version != payload.version || ver.holder_did != record.issuer {
        return Err(EvidenceError::BindingMismatch(
            "acknowledgement names another version or holder than the binding".to_string(),
        ));
    }
    if payload.record_type == AcknowledgedType::Eep && binding.record_id != payload.acknowledges {
        return Err(EvidenceError::BindingMismatch(
            "acknowledgement names another version than the binding".to_string(),
        ));
    }
    if req.method != "obligation.acknowledge" {
        return Err(EvidenceError::RecordMismatch("wrong method for acknowledgement".to_string()));
    }
    let present = req
        .params
        .get("acknowledgements")
        .and_then(Value::as_array)
        .is_some_and(|items| items.iter().any(|v| v.as_str() == Some(record_envelope)));
    if !present {
        return Err(EvidenceError::RecordMismatch(
            "acknowledgement missing or differs in request".to_string(),
        ));
    }
    Ok(())
}

fn check_decline_row(
    facts: &CheckedDepositFacts,
    req: &Request,
    record: &VerifiedRecord,
    record_envelope: &str,
    binding: &VerifiedRecord,
) -> Result<Option<u64>, EvidenceError> {
    let decline: EepDeclinePayload = serde_json::from_value(record.payload.clone())
        .map_err(|e| EvidenceError::RecordMismatch(format!("decline payload: {e}")))?;
    requests::check_decline(&decline, record)
        .map_err(|e| EvidenceError::RecordMismatch(e.to_string()))?;

    let (req_reply_to, req_eep_id, req_issuer) = parse_request_binding(binding)?;
    if req_reply_to != facts.destination || binding.record_id != decline.answers {
        return Err(EvidenceError::BindingMismatch(
            "binding request does not match decline destination or answers".to_string(),
        ));
    }
    if req_eep_id != decline.eep_id || binding.issuer != decline.holder_did {
        return Err(EvidenceError::BindingMismatch(
            "binding request EEP or holder differs from decline".to_string(),
        ));
    }
    if req.method != "obligation.deliver" {
        return Err(EvidenceError::RecordMismatch("wrong method for decline".to_string()));
    }
    let present = req
        .params
        .get("records")
        .and_then(Value::as_array)
        .is_some_and(|items| items.iter().any(|v| v.as_str() == Some(record_envelope)));
    if !present {
        return Err(EvidenceError::RecordMismatch(
            "decline missing or differs in request".to_string(),
        ));
    }
    if record.issuer != req_issuer {
        return Err(EvidenceError::RecordMismatch(
            "decline signer is not the request's issuer".to_string(),
        ));
    }
    Ok(None)
}

fn parse_request_binding(
    binding: &VerifiedRecord,
) -> Result<(String, String, String), EvidenceError> {
    if binding.record_type == RECORD_EEP_DEMAND {
        let p: EepDemandPayload = serde_json::from_value(binding.payload.clone())
            .map_err(|e| EvidenceError::BindingMismatch(format!("demand binding: {e}")))?;
        requests::check_demand(&p, binding)
            .map_err(|e| EvidenceError::BindingMismatch(e.to_string()))?;
        return Ok((p.reply_to, p.eep_id, p.issuer_did));
    }
    if binding.record_type == RECORD_EEP_SPLIT_REQUEST {
        let p: EepSplitRequestPayload = serde_json::from_value(binding.payload.clone())
            .map_err(|e| EvidenceError::BindingMismatch(format!("split binding: {e}")))?;
        requests::check_split_request(&p, binding)
            .map_err(|e| EvidenceError::BindingMismatch(e.to_string()))?;
        return Ok((p.reply_to, p.eep_id, p.issuer_did));
    }
    Err(EvidenceError::BindingMismatch("binding is not a demand or split request".to_string()))
}

#[cfg(test)]
mod tests;
