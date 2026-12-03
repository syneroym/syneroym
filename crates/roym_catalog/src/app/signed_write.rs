//! The steps every signed write in `catalog` shares: the owner and the
//! signing principal, and the envelope a record type signs.

use syneroym_app_host::{
    AppHost, AppSigning,
    types::signing::{Principal, RecordDraft},
};
use syneroym_roym_core::{
    envelope::Response,
    record::Envelope,
    signing::{self, CertificateError},
};

/// The owner DID and the principal a write signs under.
pub(crate) async fn resolve_principal_and_owner<H: AppHost>(
    host: &H,
    now: u64,
) -> Result<(Principal, String), Response> {
    let owner = match signing::owner_did(host).await {
        Ok(o) => o,
        Err(CertificateError::NoOwner) => {
            return Err(Response::invalid_params("this installation has no recorded owner"));
        }
        Err(e) => return Err(Response::internal_error(e.to_string())),
    };
    let (principal, _master) = match signing::person_principal(host, now).await {
        Ok(res) => res,
        Err(CertificateError::NotEnrolled) => {
            return Err(Response::invalid_params("signing-not-enrolled"));
        }
        Err(CertificateError::Expired(t)) => {
            return Err(Response::invalid_params(format!("signing-certificate-expired at {t}")));
        }
        Err(CertificateError::Stale { installed_for, current }) => {
            return Err(Response::invalid_params(format!(
                "signing-certificate-stale: {installed_for} vs {current}"
            )));
        }
        Err(e) => return Err(Response::internal_error(e.to_string())),
    };
    Ok((principal, owner))
}

/// One signed envelope, ready to store.
pub(crate) struct Signed {
    pub(crate) envelope_json: String,
    pub(crate) record_id: String,
    pub(crate) issued_at_secs: u64,
}

/// The signed fields that differ between one record type and another.
pub(crate) struct NewRecord {
    pub(crate) record_type: &'static str,
    pub(crate) version: u32,
    pub(crate) subject: String,
    pub(crate) payload_json: String,
    pub(crate) supersedes: Option<String>,
}

/// Signs one record of any type. A storefront and an offering share these
/// steps, so both paths check the issuer the same way.
pub(crate) async fn sign_draft<H: AppHost>(
    host: &H,
    record: NewRecord,
    principal: Principal,
    owner: &str,
) -> Result<Signed, Response> {
    let NewRecord { record_type, version, subject, payload_json, supersedes } = record;
    let draft = RecordDraft {
        version,
        record_type: record_type.to_string(),
        subject,
        payload: payload_json,
        expires_at_secs: None,
        supersedes,
    };
    let envelope_json = AppSigning::sign_record(host, draft, principal)
        .await
        .map_err(|e| Response::internal_error(e.to_string()))?;
    let envelope = Envelope::from_json(&envelope_json).map_err(|e| {
        Response::internal_error(format!(
            "the host returned an envelope this build cannot parse: {e}"
        ))
    })?;
    if envelope.issuer != owner {
        return Err(Response::internal_error(
            "the host signed under an issuer this service did not ask for",
        ));
    }
    let record_id = envelope.record_id().map_err(|e| Response::internal_error(e.to_string()))?;
    Ok(Signed { envelope_json, record_id, issued_at_secs: envelope.issued_at_secs })
}
