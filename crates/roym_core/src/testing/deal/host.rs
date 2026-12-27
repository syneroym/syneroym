//! A party as the recorded owner of a test host, so that the host can sign.

use syneroym_app_host::types::signing::{Principal, SigningIdentity};
use syneroym_identity::{delegation::DelegationCertificate, substrate::derive_did_key};
use syneroym_signed_record::RecordDraft;

use crate::{
    signing::{CERTIFICATE_ID, CERTIFICATES, StoredCertificate},
    testing::{TestHost, deal::Party},
};

impl Party {
    /// Makes this party the owner of `host`. The host then signs with the
    /// party's delegated key, stamped with the clock of the host.
    ///
    /// # Panics
    /// When the certificate cannot be read.
    pub fn install_on(&self, host: &TestHost) {
        let signing_did = derive_did_key(&self.service.public_key());
        let certificate = DelegationCertificate::from_json(&self.certificate).unwrap();
        host.set_signing_id(SigningIdentity {
            signing_did: signing_did.clone(),
            pubkey_hex: String::new(),
            owner_did: Some(self.did.clone()),
        });
        host.set_storage_row(
            CERTIFICATES,
            CERTIFICATE_ID,
            &StoredCertificate {
                signing_did,
                master_did: self.did.clone(),
                issued_at_secs: certificate.issued_at_secs,
                expires_at_secs: certificate.expires_at_secs,
                certificate: self.certificate.clone(),
            },
        );
        let signer = self.clone();
        host.set_record_signer(move |draft, principal, now| {
            let payload = serde_json::from_str(&draft.payload).unwrap();
            let core = RecordDraft {
                version: draft.version,
                record_type: draft.record_type,
                subject: draft.subject,
                payload,
                expires_at_secs: draft.expires_at_secs,
                supersedes: draft.supersedes,
            };
            assert!(matches!(principal, Principal::Delegated(_)), "a record of the owner");
            Ok(signer.sign_draft_at(core, now))
        });
    }
}
