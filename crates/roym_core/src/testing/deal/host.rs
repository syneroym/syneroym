//! A party as a user of an installation: the owner of a test host, which can
//! then sign, and the issuer of a publication at an exchange.

use serde_json::json;
use syneroym_app_host::types::signing::{Principal, SigningIdentity};
use syneroym_identity::{delegation::DelegationCertificate, substrate::derive_did_key};
use syneroym_signed_record::RecordDraft;

use crate::{
    clock,
    intent::{self, IntentKind},
    record,
    signing::{CERTIFICATE_ID, CERTIFICATES, StoredCertificate},
    testing::{TestHost, deal::Party},
};

impl Party {
    /// A signed offering of this party. An exchange takes evidence of a deal
    /// only when one of its parties has a publication there.
    ///
    /// # Panics
    /// When the intent id cannot be derived from the slug.
    #[must_use]
    pub fn offering(&self, slug: &str) -> String {
        let intent_id = intent::derive_intent_id(&self.did, IntentKind::Offer, slug).unwrap();
        self.sign_draft_at(
            RecordDraft {
                version: intent::INTENT_VERSION,
                record_type: record::RECORD_INTENT.to_string(),
                subject: intent_id.clone(),
                payload: json!({
                    "intent_id": intent_id,
                    "kind": "offer",
                    "slug": slug,
                    "title": "Work",
                    "summary": "Fixes doors",
                    "lang": "en",
                    "categories": ["gardening"],
                    "conversation_address": "did:key:zConv",
                    "status": "active",
                    "accepts": [{ "kind": "eep" }],
                    "location": { "where": "remote", "address_disclosure": "on-agreement" },
                }),
                expires_at_secs: None,
                supersedes: None,
            },
            clock::now_secs(),
        )
    }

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
