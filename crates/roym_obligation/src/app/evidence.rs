//! `evidence.verify`: a third party checks one kept deposit proof against the
//! record and the request it belongs to.

use std::slice;

use syneroym_app_host::{
    AppHost,
    types::deposit_proofs::{FinalOutcome, KeyStatus},
};
use syneroym_roym_core::{
    clock,
    eep::evidence::{self, CheckedDepositFacts},
    envelope::Response,
    image,
    method::{
        Reply,
        obligation::{EvidenceVerifyInput, EvidenceVerifyOutput},
    },
    record::{self, VerifyOptions},
    revocations, services,
};

use crate::app::{records, refused};

pub(crate) async fn verify<H: AppHost>(
    host: &H,
    input: EvidenceVerifyInput,
) -> Reply<EvidenceVerifyOutput> {
    let now = clock::now_secs();
    let checked = host
        .check_deposit_proof(input.proof.clone(), services::OBLIGATION.interface.to_string())
        .await
        .map_err(|code| refused(&code))?;
    let facts = CheckedDepositFacts {
        destination: checked.destination,
        sender: checked.sender,
        mailbox: checked.mailbox,
        stored_at_secs: checked.stored_at_secs,
        request: checked.request,
        sender_key_good: matches!(checked.sender_key_status, KeyStatus::Good),
        final_delivered_at: checked.final_receipt.and_then(|final_receipt| {
            matches!(final_receipt.outcome, FinalOutcome::Delivered)
                .then_some(final_receipt.at_secs)
        }),
    };
    let binding = verify_binding(host, &input.binding, now).await?;
    let verified = verify_record(host, &input.record, &input.proof, &facts, now).await?;
    evidence::check_record(input.row, &facts, &verified, &input.record, &binding)
        .map_err(|e| refused(e.code()))?;
    let record_revocation = if verified.countersigned_by.is_some() {
        "saved-by-countersign".to_string()
    } else {
        records::revocation_word(verified.revocation_status)
    };
    Ok(EvidenceVerifyOutput {
        stored_at_secs: facts.stored_at_secs,
        mailbox: facts.mailbox,
        sender_key: if facts.sender_key_good { "good" } else { "unknown" }.to_string(),
        record_revocation,
        final_delivered_at_secs: facts.final_delivered_at,
    })
}

/// Verifies the demand or EEP a proof's record must bind to.
async fn verify_binding<H: AppHost>(
    host: &H,
    text: &str,
    now: u64,
) -> Reply<record::VerifiedRecord> {
    let masters = records::masters_of(text);
    let refs: Vec<&str> = masters.iter().map(String::as_str).collect();
    records::verify_with_revocations(host, text, now, &refs)
        .await
        .map_err(|resp| with_code(resp, "binding-mismatch"))
}

/// Verifies the record the proof carried, always offering the mailbox's
/// `stored` time as a countersign: it is a third party's time, signed by a
/// key the host check read.
async fn verify_record<H: AppHost>(
    host: &H,
    text: &str,
    proof: &str,
    facts: &CheckedDepositFacts,
    now: u64,
) -> Reply<record::VerifiedRecord> {
    let masters = records::masters_of(text);
    let refs: Vec<&str> = masters.iter().map(String::as_str).collect();
    let set = revocations::load(host, &refs, now).await;
    let Ok(env) = record::Envelope::from_json(text) else {
        return Err(refused("record-mismatch"));
    };
    let Ok(record_id) = env.record_id() else {
        return Err(refused("record-mismatch"));
    };
    let proof_id = format!("sha256:{}", image::sha256_hex(proof.as_bytes()));
    let countersign = record::Countersign::from_deposit(
        &record_id,
        &facts.mailbox,
        facts.stored_at_secs,
        &proof_id,
        true,
    );
    let mut opts = VerifyOptions::new(now).allowing_expired().with_revocations(&set);
    if let Some(counter) = countersign.as_ref() {
        opts = opts.with_countersigns(slice::from_ref(counter));
    }
    record::verify_json(text, &opts).map_err(|e| {
        if matches!(e, record::VerifyError::KeyCompromised { .. }) {
            refused("signed-with-compromised-key")
        } else {
            refused("record-mismatch")
        }
    })
}

fn with_code(mut resp: Response, code: &str) -> Response {
    if let Some(error) = resp.error.as_mut() {
        error.message = code.to_string();
    }
    resp
}

#[cfg(test)]
mod tests;
