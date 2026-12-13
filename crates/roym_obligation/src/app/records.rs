//! Signing and verifying EEP records: the one place the revocation source
//! and the "allow expired" rule are applied.

use serde_json::{Value, json};
use syneroym_app_host::{
    AppHost, AppSigning,
    types::signing::{Principal, RecordDraft},
};
use syneroym_roym_core::{
    clock,
    eep::{
        self, Cause, EepError, EepPayload, EepStatus, IssueFacts, parse_payload,
        requests::{EEP_DECLINE_VERSION, EEP_DEMAND_VERSION, EepDeclinePayload, EepDemandPayload},
    },
    envelope::Response,
    record::{
        self, RECORD_EEP, RECORD_EEP_ACKNOWLEDGEMENT, RECORD_EEP_DECLINE, RECORD_EEP_DEMAND,
        VerifiedRecord, VerifyOptions,
    },
    revocations, signing,
};

use crate::app::refused;

/// Verifies one envelope with the issuer's and the holder's revocations and
/// the EEP expiry rule: an expired version is still a valid record, so the
/// expiry stops being fatal and the caller applies the EEP's own rule.
pub(crate) async fn verify_with_revocations<H: AppHost>(
    host: &H,
    text: &str,
    now: u64,
    masters: &[&str],
) -> Result<VerifiedRecord, Response> {
    let set = revocations::load(host, masters, now).await;
    let opts = VerifyOptions::new(now).allowing_expired().with_revocations(&set);
    record::verify_json(text, &opts).map_err(|e| {
        Response::invalid_params("eep-invalid").with_data(json!({ "reason": e.to_string() }))
    })
}

/// The issuer and holder a not-yet-verified version names. Reading them
/// before verification only chooses which anchors to read; a forged hint
/// costs at most one extra anchor read and changes nothing else.
fn peek_parties(text: &str) -> Option<(String, String)> {
    let env = record::Envelope::from_json(text).ok()?;
    let issuer = env.payload.get("issuer_did").and_then(Value::as_str)?.to_string();
    let holder = env.payload.get("holder_did").and_then(Value::as_str)?.to_string();
    Some((issuer, holder))
}

/// Verifies an EEP version and every field rule one version shows alone.
pub(crate) async fn verify_eep<H: AppHost>(
    host: &H,
    text: &str,
    now: u64,
) -> Result<(VerifiedRecord, EepPayload), Response> {
    let Some((issuer, holder)) = peek_parties(text) else {
        return Err(refused("eep-invalid"));
    };
    let verified = verify_with_revocations(host, text, now, &[&issuer, &holder]).await?;
    let payload = parse_payload(&verified.payload).map_err(EepError::into_response)?;
    eep::check_payload(&payload, &verified).map_err(EepError::into_response)?;
    Ok((verified, payload))
}

/// Signs version 1 as the person. `expires_at_secs` is written into the
/// payload and into the envelope, so the two always agree.
pub(crate) async fn sign_eep_version<H: AppHost>(
    host: &H,
    facts: &IssueFacts,
    issuer_address: &str,
    expires_at_secs: u64,
) -> Result<String, Response> {
    let now = clock::now_secs();
    let (principal, _) = signing::person_principal(host, now)
        .await
        .map_err(|e| Response::invalid_params(e.to_string()))?;
    let payload = EepPayload {
        eep_id: eep::eep_id(
            &facts.issuer_did,
            &eep::Origin::Issued {
                agreement: &facts.agreement,
                commitment_id: &facts.commitment_id,
            },
        )
        .map_err(EepError::into_response)?,
        version: 1,
        prior: None,
        status: EepStatus::Live,
        issuer_did: facts.issuer_did.clone(),
        holder_did: facts.holder_did.clone(),
        issuer_address: issuer_address.to_string(),
        currency: facts.currency.clone(),
        face_value_minor: facts.face_value_minor,
        expires_at_secs,
        transferable: facts.transferable,
        cause: Cause::Issued {
            agreement: facts.agreement.clone(),
            commitment_id: facts.commitment_id.clone(),
        },
    };
    sign_draft(host, principal, RECORD_EEP, &payload.eep_id, json!(payload), Some(expires_at_secs))
        .await
}

/// Signs version `prior.version + 1` of an EEP: a close or a reinstatement
/// of the version the commitment returned.
pub(crate) async fn sign_next_version<H: AppHost>(
    host: &H,
    prior: &EepPayload,
    prior_record_id: &str,
    status: EepStatus,
    cause: Cause,
    expires_at_secs: u64,
) -> Result<String, Response> {
    let now = clock::now_secs();
    let (principal, _) = signing::person_principal(host, now)
        .await
        .map_err(|e| Response::invalid_params(e.to_string()))?;
    let payload = EepPayload {
        eep_id: prior.eep_id.clone(),
        version: prior.version.saturating_add(1),
        prior: Some(prior_record_id.to_string()),
        status,
        issuer_did: prior.issuer_did.clone(),
        holder_did: prior.holder_did.clone(),
        issuer_address: prior.issuer_address.clone(),
        currency: prior.currency.clone(),
        face_value_minor: prior.face_value_minor,
        expires_at_secs,
        transferable: prior.transferable,
        cause,
    };
    sign_draft(host, principal, RECORD_EEP, &payload.eep_id, json!(payload), Some(expires_at_secs))
        .await
}

/// Signs an acknowledgement of one record as the person.
pub(crate) async fn sign_acknowledgement<H: AppHost>(
    host: &H,
    payload: &eep::EepAcknowledgementPayload,
) -> Result<String, Response> {
    let now = clock::now_secs();
    let (principal, _) = signing::person_principal(host, now)
        .await
        .map_err(|e| Response::invalid_params(e.to_string()))?;
    sign_draft(
        host,
        principal,
        RECORD_EEP_ACKNOWLEDGEMENT,
        &payload.acknowledges,
        json!(payload),
        None,
    )
    .await
}

/// Signs an `eep-demand` record as the holder.
pub(crate) async fn sign_demand<H: AppHost>(
    host: &H,
    payload: &EepDemandPayload,
) -> Result<String, Response> {
    let now = clock::now_secs();
    let (principal, _) = signing::person_principal(host, now)
        .await
        .map_err(|e| Response::invalid_params(e.to_string()))?;
    sign_draft(
        host,
        principal,
        RECORD_EEP_DEMAND,
        &payload.eep_id,
        json!(payload),
        Some(payload.answer_by_secs),
    )
    .await
}

/// Signs an `eep-decline` record as the issuer. No envelope expiry.
pub(crate) async fn sign_decline<H: AppHost>(
    host: &H,
    payload: &EepDeclinePayload,
) -> Result<String, Response> {
    let now = clock::now_secs();
    let (principal, _) = signing::person_principal(host, now)
        .await
        .map_err(|e| Response::invalid_params(e.to_string()))?;
    sign_draft(host, principal, RECORD_EEP_DECLINE, &payload.answers, json!(payload), None).await
}

pub(crate) async fn sign_draft<H: AppHost>(
    host: &H,
    principal: Principal,
    record_type: &str,
    subject: &str,
    payload: serde_json::Value,
    expires_at_secs: Option<u64>,
) -> Result<String, Response> {
    let version = match record_type {
        RECORD_EEP_ACKNOWLEDGEMENT => eep::EEP_ACKNOWLEDGEMENT_VERSION,
        RECORD_EEP_DEMAND => EEP_DEMAND_VERSION,
        RECORD_EEP_DECLINE => EEP_DECLINE_VERSION,
        _ => eep::EEP_VERSION,
    };
    let draft = RecordDraft {
        version,
        record_type: record_type.to_string(),
        subject: subject.to_string(),
        payload: payload.to_string(),
        expires_at_secs,
        supersedes: None,
    };
    AppSigning::sign_record(host, draft, principal)
        .await
        .map_err(|e| Response::internal_error(e.to_string()))
}

/// The wire word of a revocation status.
#[must_use]
pub(crate) fn revocation_word(status: record::RevocationStatus) -> String {
    match status {
        record::RevocationStatus::Good => "good",
        record::RevocationStatus::Unknown => "unknown",
    }
    .to_string()
}
