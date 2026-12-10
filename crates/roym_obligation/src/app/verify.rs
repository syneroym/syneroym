//! `eep.verify`: a version from anyone, checked with the revocation rule.

use serde_json::Value;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    clock,
    envelope::Response,
    method::{
        Reply,
        obligation::{EepVerifyInput, EepVerifyOutput},
    },
    verdict::RecordVerdict,
};

use super::records;

pub(crate) async fn verify<H: AppHost>(host: &H, input: EepVerifyInput) -> Reply<EepVerifyOutput> {
    let now = clock::now_secs();
    match records::verify_eep(host, &input.envelope, now).await {
        Ok((verified, payload)) => Ok(RecordVerdict {
            verified: true,
            expired: verified.expires_at_secs.is_some_and(|at| now >= at),
            reason: None,
            revocation_status: Some(records::revocation_word(verified.revocation_status)),
            record_id: Some(verified.record_id),
            issuer: Some(verified.issuer),
            signer_did: Some(verified.signer_did),
            issued_at_secs: Some(verified.issued_at_secs),
            expires_at_secs: verified.expires_at_secs,
            supersedes: verified.supersedes,
            payload: Some(payload),
        }),
        Err(resp) => Ok(RecordVerdict::refused(reason_of(&resp))),
    }
}

fn reason_of(resp: &Response) -> String {
    let code = resp.error.as_ref().map(|e| e.message.clone()).unwrap_or_default();
    let detail = resp
        .error
        .as_ref()
        .and_then(|e| e.data.as_ref())
        .and_then(|data| data.get("reason"))
        .and_then(Value::as_str)
        .unwrap_or("");
    if detail.is_empty() { code } else { format!("{code}: {detail}") }
}
