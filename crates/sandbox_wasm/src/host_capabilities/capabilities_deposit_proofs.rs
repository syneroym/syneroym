use std::{
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::Value;
use syneroym_core::dht_registry::{RevocationReader, SignedEndpointInfo};
use syneroym_mailbox_format::{
    CheckedDeposit, CheckedFinal, DepositProof, DepositProofError, ExpectedCall, Receipt,
    ReceiverMailbox, SignedOutcome,
};
use syneroym_signed_record::{RevocationSet, RevocationStatus};

use super::{
    HostState, WitCheckedDeposit, WitCheckedFinal, WitFinalOutcome, WitKeyStatus,
    wit_deposit_proofs,
};

impl wit_deposit_proofs::Host for HostState {
    async fn check(
        &mut self,
        proof: String,
        interface_name: String,
    ) -> Result<WitCheckedDeposit, String> {
        let reader =
            self.record_signer.as_ref().and_then(|signer| signer.revocation_reader().cloned());
        check_deposit_proof(reader, &proof, &interface_name).await
    }
}

async fn check_deposit_proof(
    reader: Option<Arc<RevocationReader>>,
    proof_json: &str,
    interface_name: &str,
) -> Result<WitCheckedDeposit, String> {
    let parsed: DepositProof =
        serde_json::from_str(proof_json).map_err(|_| "invalid-proof".to_string())?;
    let endpoint: SignedEndpointInfo = serde_json::from_str(&parsed.receiver_record)
        .map_err(|_| "invalid-receiver-record".to_string())?;
    let signed_at_secs =
        endpoint.verify_signature().map_err(|_| "bad-receiver-signature".to_string())?.as_u64()
            / 1_000_000;

    let Some(mailbox) = endpoint.info.mailbox.as_ref() else {
        return Err("no-mailbox-record".to_string());
    };
    if endpoint.info.service_id != parsed.destination {
        return Err("no-mailbox-record".to_string());
    }

    let now_secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let revocations =
        load_anchors(reader.as_deref(), &parsed.destination, &parsed.sender, now_secs).await;

    let receiver = ReceiverMailbox {
        destination: &endpoint.info.service_id,
        mailbox: &mailbox.service_id,
        key: &mailbox.key,
        signed_at_secs,
        not_after_secs: endpoint.info.not_after,
    };
    let call = ExpectedCall { interface: interface_name, method: "invoke" };
    let checked =
        parsed.check(receiver, call, &revocations, now_secs).map_err(map_deposit_proof_error)?;
    let request = extract_request_param(&checked.message.content.params)
        .ok_or_else(|| "missing-request-param".to_string())?;

    Ok(checked_deposit_out(&parsed, mailbox.service_id.clone(), request, checked))
}

async fn load_anchors(
    reader: Option<&RevocationReader>,
    destination: &str,
    sender: &str,
    now_secs: u64,
) -> RevocationSet {
    let mut set = RevocationSet::new(now_secs);
    let Some(reader) = reader else {
        return set;
    };
    if let Ok(anchor) = reader.read(destination).await {
        set.add_anchor(destination, anchor);
    }
    if sender != destination
        && let Ok(anchor) = reader.read(sender).await
    {
        set.add_anchor(sender, anchor);
    }
    set
}

fn checked_deposit_out(
    parsed: &DepositProof,
    mailbox: String,
    request: String,
    checked: CheckedDeposit,
) -> WitCheckedDeposit {
    WitCheckedDeposit {
        destination: parsed.destination.clone(),
        sender: parsed.sender.clone(),
        mailbox,
        stored_at_secs: checked.stored_at_secs,
        sent_at_secs: checked.message.sent_at_secs,
        request,
        sender_key_status: key_status_out(checked.sender_key_status),
        final_receipt: checked
            .final_outcome
            .and_then(|outcome| final_receipt_out(outcome, parsed.final_receipt.as_ref())),
    }
}

fn final_receipt_out(
    outcome: CheckedFinal,
    raw_receipt: Option<&Receipt>,
) -> Option<WitCheckedFinal> {
    let at_secs = match raw_receipt? {
        Receipt::Delivered { at_secs, .. } | Receipt::Rejected { at_secs, .. } => *at_secs,
        Receipt::Stored { .. } | Receipt::Expired { .. } | Receipt::Unknown => return None,
    };
    let outcome_out = match outcome.outcome {
        SignedOutcome::Delivered => WitFinalOutcome::Delivered,
        SignedOutcome::Rejected(code) => WitFinalOutcome::Rejected(code.as_str().to_string()),
    };
    Some(WitCheckedFinal {
        outcome: outcome_out,
        at_secs,
        key_status: key_status_out(outcome.key_status),
    })
}

fn key_status_out(status: RevocationStatus) -> WitKeyStatus {
    match status {
        RevocationStatus::Good => WitKeyStatus::Good,
        RevocationStatus::Unknown => WitKeyStatus::Unknown,
    }
}

fn extract_request_param(params: &Value) -> Option<String> {
    match params {
        Value::Array(items) => items.first()?.as_str().map(str::to_string),
        Value::Object(map) => map.get("request")?.as_str().map(str::to_string),
        _ => None,
    }
}

fn map_deposit_proof_error(err: DepositProofError) -> String {
    match err {
        DepositProofError::UnsupportedVersion(_) => "unsupported-version",
        DepositProofError::WrongDestination => "wrong-destination",
        DepositProofError::Seal(_) => "seal-mismatch",
        DepositProofError::NotStored(_) => "not-stored",
        DepositProofError::StoredInFuture => "stored-in-future",
        DepositProofError::OutsideRecord { .. } => "outside-record",
        DepositProofError::Message(_) => "invalid-message",
        DepositProofError::WrongSender => "wrong-sender",
        DepositProofError::WrongCall { .. } => "wrong-call",
        DepositProofError::SenderKeyRetired { .. } => "sender-key-retired",
        DepositProofError::SenderKeyCompromised { .. } => "sender-key-compromised",
    }
    .to_string()
}
