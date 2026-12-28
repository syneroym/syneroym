//! The checks of a withdrawal and of the receipt that an exchange signs.

use super::{OpenedEvidence, open_record};
use crate::{
    record::{RECORD_EXCHANGE_RECEIPT, RECORD_WITHDRAWAL},
    reputation::{
        error::CheckError,
        records::{
            EXCHANGE_RECEIPT_VERSION, ExchangeReceiptPayload, Target, WITHDRAWAL_VERSION,
            WithdrawalPayload,
        },
    },
};

/// A withdrawal whose signature and form are checked.
#[derive(Debug, Clone)]
pub struct OpenedWithdrawal {
    pub record_id: String,
    pub signer_did: String,
    pub supersedes: Option<String>,
    pub payload: WithdrawalPayload,
}

pub fn open_withdrawal(envelope: &str, now: u64) -> Result<OpenedWithdrawal, CheckError> {
    let (verified, payload): (_, WithdrawalPayload) =
        open_record(envelope, RECORD_WITHDRAWAL, WITHDRAWAL_VERSION, now)?;
    if payload.target != Target::Evidence {
        return Err(CheckError::RecordNotAllowed);
    }
    if verified.subject != payload.subject_did {
        return Err(CheckError::RecordRefused(
            "the envelope subject is not the subject of the withdrawal".to_string(),
        ));
    }
    Ok(OpenedWithdrawal {
        record_id: verified.record_id,
        signer_did: verified.issuer,
        supersedes: verified.supersedes,
        payload,
    })
}

/// A withdrawal against the evidence record it takes back: the publisher takes
/// back its own record about the same subject.
pub fn check_withdrawal(
    opened: &OpenedWithdrawal,
    evidence: &OpenedEvidence,
) -> Result<(), CheckError> {
    let payload = &opened.payload;
    if opened.signer_did != evidence.publisher_did
        || payload.agreement != evidence.payload.agreement
        || payload.subject_did != evidence.payload.subject_did
    {
        return Err(CheckError::NoSuchRecord);
    }
    Ok(())
}

/// What a receipt must say to prove that `record_id` was accepted.
#[derive(Debug, Clone, Copy)]
pub struct ExpectedReceipt<'a> {
    pub record_id: &'a str,
    pub exchange: &'a str,
    pub issuer_did: &'a str,
}

pub fn check_receipt(
    envelope: &str,
    expect: &ExpectedReceipt<'_>,
    now: u64,
) -> Result<ExchangeReceiptPayload, CheckError> {
    let (verified, payload): (_, ExchangeReceiptPayload) =
        open_record(envelope, RECORD_EXCHANGE_RECEIPT, EXCHANGE_RECEIPT_VERSION, now)
            .map_err(|_| CheckError::ReceiptNotValid)?;
    if verified.issuer != expect.issuer_did
        || payload.record_id != expect.record_id
        || payload.exchange != expect.exchange
    {
        return Err(CheckError::ReceiptNotValid);
    }
    Ok(payload)
}
