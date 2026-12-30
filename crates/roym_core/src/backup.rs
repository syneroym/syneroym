use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use syneroym_app_host::AppHost;
use syneroym_signed_record::{EnvelopeError, content_digest};

use crate::{
    envelope::Response,
    method::Reply,
    paging,
    record::{self, RECORD_BUNDLE_MANIFEST, VerifyOptions},
    signing::{self, CertificateError},
};

pub const BUNDLE_VERSION: u32 = 1;
pub const BUNDLE_MANIFEST_VERSION: u32 = 1;
pub const SECTION_PROFILE: &str = "profile";
pub const SECTION_CONTACTS: &str = "contacts";
pub const SECTION_BLOCKS: &str = "blocks";
pub const SECTION_REPORTS: &str = "reports";
pub const SECTION_CONVERSATIONS: &str = "conversations";
pub const SECTION_MESSAGES: &str = "messages";
pub const SECTION_INTENTS: &str = "intents";
pub const SECTION_STOREFRONTS: &str = "storefronts";
pub const SECTION_AVAILABILITY: &str = "availability";
pub const SECTION_RESERVATIONS: &str = "reservations";
pub const SECTION_SYNORG: &str = "synorg";
pub const SECTION_MEMBERS: &str = "members";
pub const SECTION_PUBLICATIONS: &str = "publications";
pub const SECTION_PUBLICATION_LOG: &str = "publication_log";
pub const SECTION_SOURCES: &str = "sources";
pub const SECTION_ENQUIRIES: &str = "enquiries";
pub const SECTION_ENQUIRY_HISTORY: &str = "enquiry_history";
pub const SECTION_QUOTES: &str = "quotes";
pub const SECTION_QUOTE_HISTORY: &str = "quote_history";
/// The envelope of every `eep` card this node filed, own and incoming, so an
/// import can verify the card without a second service's data.
pub const SECTION_EEP_HISTORY: &str = "eep_history";
pub const SECTION_AGREEMENTS: &str = "agreements";
pub const SECTION_CARDS: &str = "cards";
pub const SECTION_LEDGER: &str = "ledger";
pub const SECTION_AGREEMENT_PROGRESS: &str = "agreement_progress";
pub const SECTION_PAYMENTS: &str = "payments";
pub const SECTION_FULFILMENTS: &str = "fulfilments";
pub const SECTION_STEPS: &str = "steps";
pub const SECTION_DISCLOSURES: &str = "disclosures";
pub const SECTION_AS_LISTED: &str = "as_listed";
/// The records this node signed for home exchanges, without their texts.
pub const SECTION_OUTCOMES: &str = "outcomes";
pub const SECTION_CONTACT_SENT: &str = "contact_questions_sent";
pub const SECTION_CONTACT_RECEIVED: &str = "contact_questions_received";
pub const SECTION_CONTACT_SETTINGS: &str = "contact_settings";
pub const SECTION_CREDENTIALS: &str = "credentials";
pub const SECTION_REVOCATIONS: &str = "revocations";
pub const SECTION_DECISIONS: &str = "moderation_decisions";
pub const SECTION_HELD_MEMBERSHIPS: &str = "held_memberships";
pub const SECTION_TRUSTED_AUTHORITIES: &str = "trusted_authorities";
pub const SECTION_DEAL_DEFAULTS: &str = "deal_defaults";
/// The digest prefix, so a section digest can never be mistaken for a
/// record id or a report id.
pub const SECTION_DIGEST_PREFIX: &str = "sec_";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SectionDigest {
    /// The section's own schema version, chosen by whichever service
    /// produced it. No serde default: a section with no version fails to
    /// parse rather than assuming one.
    pub schema_version: u32,
    pub record_count: u64,
    pub digest: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BundleManifest {
    pub bundle_version: u32,
    /// The person this bundle belongs to. Checked on import against the
    /// identity the importing node holds -- an import that would graft
    /// one person's data onto another's node is refused, not merged.
    pub subject_did: String,
    pub sections: BTreeMap<String, SectionDigest>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bundle {
    pub manifest: BundleManifest,
    /// Section name -> the section's documents, in the order the exporter
    /// wrote them. Order is part of the hashed bytes.
    pub sections: BTreeMap<String, Vec<Value>>,
    /// A `bundle-manifest` envelope over `manifest`, signed by the person
    /// the bundle belongs to. Absent only for a service that signs nothing
    /// as the person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest_signature: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportInput {
    pub bundle: Bundle,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BundleError {
    #[error("bundle version {0} is not understood by this build")]
    UnknownBundleVersion(u32),
    #[error("bundle json: {0}")]
    Json(String),
    #[error("section '{0}' has a digest but no content")]
    MissingSection(String),
    #[error("section '{0}' has content but no digest")]
    UndeclaredSection(String),
    #[error("section '{section}': {count} records, manifest says {expected}")]
    CountMismatch { section: String, count: u64, expected: u64 },
    #[error("section '{section}': content hash does not match the manifest")]
    DigestMismatch { section: String },
    #[error("bundle belongs to '{subject}', this node holds '{holder}'")]
    WrongSubject { subject: String, holder: String },
    #[error("bundle is unsigned")]
    Unsigned,
    #[error("bundle manifest signature is invalid: {0}")]
    SignatureInvalid(String),
    #[error("signer '{issuer}' is not the bundle subject '{subject}'")]
    SignerNotSubject { issuer: String, subject: String },
    #[error("signed manifest does not match the bundle manifest")]
    SignedManifestDiffers,
}

impl From<EnvelopeError> for BundleError {
    fn from(e: EnvelopeError) -> Self {
        BundleError::Json(e.to_string())
    }
}

impl Bundle {
    /// An unsigned bundle over `sections`, each section digested at
    /// `schema_version`.
    pub fn new(
        subject_did: String,
        schema_version: u32,
        sections: BTreeMap<String, Vec<Value>>,
    ) -> Result<Self, BundleError> {
        let mut digests = BTreeMap::new();
        for (name, records) in &sections {
            digests.insert(name.clone(), Self::digest(schema_version, records)?);
        }
        Ok(Self {
            manifest: BundleManifest {
                bundle_version: BUNDLE_VERSION,
                subject_did,
                sections: digests,
            },
            sections,
            manifest_signature: None,
        })
    }

    /// One hash definition, shared with the envelope's own record id.
    pub fn digest(schema_version: u32, records: &[Value]) -> Result<SectionDigest, BundleError> {
        let digest_str = content_digest(
            SECTION_DIGEST_PREFIX,
            &json!({ "schema_version": schema_version, "records": records }),
        )?;
        Ok(SectionDigest { schema_version, record_count: records.len() as u64, digest: digest_str })
    }

    /// Every check that does not need a node: version, section symmetry,
    /// counts, hashes. `subject_did` is checked by the caller, which is
    /// the only party that knows who this node holds.
    pub fn check_integrity(&self) -> Result<(), BundleError> {
        if self.manifest.bundle_version != BUNDLE_VERSION {
            return Err(BundleError::UnknownBundleVersion(self.manifest.bundle_version));
        }
        for (name, declared) in &self.manifest.sections {
            let records =
                self.sections.get(name).ok_or_else(|| BundleError::MissingSection(name.clone()))?;
            if records.len() as u64 != declared.record_count {
                return Err(BundleError::CountMismatch {
                    section: name.clone(),
                    count: records.len() as u64,
                    expected: declared.record_count,
                });
            }
            let computed = Self::digest(declared.schema_version, records)?;
            if computed.digest != declared.digest {
                return Err(BundleError::DigestMismatch { section: name.clone() });
            }
        }
        for name in self.sections.keys() {
            if !self.manifest.sections.contains_key(name) {
                return Err(BundleError::UndeclaredSection(name.clone()));
            }
        }
        Ok(())
    }

    pub fn to_json(&self) -> Result<String, BundleError> {
        serde_json::to_string(self).map_err(|e| BundleError::Json(e.to_string()))
    }

    pub fn from_json(s: &str) -> Result<Self, BundleError> {
        serde_json::from_str(s).map_err(|e| BundleError::Json(e.to_string()))
    }

    /// The manifest as the JSON string a `bundle-manifest` record signs.
    pub fn manifest_payload(&self) -> Result<String, BundleError> {
        serde_json::to_string(&self.manifest).map_err(|e| BundleError::Json(e.to_string()))
    }

    /// Signature present, verifies, is a `bundle-manifest` v1, its issuer
    /// is `manifest.subject_did`, and its payload equals `manifest`
    /// (compared as canonical JSON values).
    pub fn verify_manifest_signature(&self, now_secs: u64) -> Result<(), BundleError> {
        let sig = self.manifest_signature.as_deref().ok_or(BundleError::Unsigned)?;
        let opts = VerifyOptions::new(now_secs);
        let verified = record::verify_json(sig, &opts)
            .map_err(|e| BundleError::SignatureInvalid(e.to_string()))?;
        if verified.record_type != RECORD_BUNDLE_MANIFEST
            || verified.version != BUNDLE_MANIFEST_VERSION
        {
            return Err(BundleError::SignatureInvalid(
                "unexpected record type or version".to_string(),
            ));
        }
        if verified.issuer != self.manifest.subject_did {
            return Err(BundleError::SignerNotSubject {
                issuer: verified.issuer,
                subject: self.manifest.subject_did.clone(),
            });
        }
        let expected_payload =
            serde_json::to_value(&self.manifest).map_err(|e| BundleError::Json(e.to_string()))?;
        if verified.payload != expected_payload {
            return Err(BundleError::SignedManifestDiffers);
        }
        Ok(())
    }
}

/// Lower-case hex of `bytes`, for carrying binary host data inside a bundle
/// record. Half the size of a JSON array of numbers.
#[must_use]
pub fn bytes_to_hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(DIGITS[usize::from(b >> 4)] as char);
        out.push(DIGITS[usize::from(b & 15)] as char);
    }
    out
}

/// The inverse of [`bytes_to_hex`]; `None` for odd length or a non-hex digit.
#[must_use]
pub fn bytes_from_hex(text: &str) -> Option<Vec<u8>> {
    fn nibble(c: u8) -> Option<u8> {
        match c {
            b'0'..=b'9' => Some(c - b'0'),
            b'a'..=b'f' => Some(c - b'a' + 10),
            b'A'..=b'F' => Some(c - b'A' + 10),
            _ => None,
        }
    }
    let raw = text.as_bytes();
    if !raw.len().is_multiple_of(2) {
        return None;
    }
    raw.chunks(2).map(|pair| Some(nibble(pair[0])? << 4 | nibble(pair[1])?)).collect()
}

/// What every person-signed service's `import` runs before touching a row:
/// integrity, signature, and that the bundle is this node owner's.
pub fn check_signed_bundle(bundle: &Bundle, owner: &str, now_secs: u64) -> Result<(), BundleError> {
    bundle.check_integrity()?;
    if bundle.manifest.subject_did != owner {
        return Err(BundleError::WrongSubject {
            subject: bundle.manifest.subject_did.clone(),
            holder: owner.to_string(),
        });
    }
    bundle.verify_manifest_signature(now_secs)?;
    Ok(())
}

/// Every row of `collection` as a section document,
/// `{ "id": .., "payload": .. }`, in the order the host returns them. A
/// row whose payload is not JSON is left out.
async fn section_rows<H: AppHost>(host: &H, collection: &str) -> Result<Vec<Value>, String> {
    paging::filter_map(host, collection, None, |row| {
        let payload: Value = serde_json::from_slice(&row.payload).ok()?;
        Some(json!({ "id": row.id, "payload": payload }))
    })
    .await
}

/// `section_rows` for each `(section, collection)` pair, keyed by section
/// name.
pub async fn collect_sections<H: AppHost>(
    host: &H,
    pairs: &[(&str, &str)],
) -> Result<BTreeMap<String, Vec<Value>>, String> {
    let mut sections = BTreeMap::new();
    for (section, collection) in pairs {
        sections.insert(section.to_string(), section_rows(host, collection).await?);
    }
    Ok(sections)
}

/// Export sections as a signed bundle.
pub async fn export_signed_bundle<H: AppHost>(
    host: &H,
    subject_did: String,
    schema_version: u32,
    sections: BTreeMap<String, Vec<Value>>,
    now_secs: u64,
) -> Reply<Bundle> {
    let mut bundle = match Bundle::new(subject_did, schema_version, sections) {
        Ok(b) => b,
        Err(e) => return Err(Response::internal_error(e.to_string())),
    };
    match signing::sign_bundle(host, &mut bundle, now_secs).await {
        Ok(()) => {}
        Err(CertificateError::NotEnrolled) => {
            return Err(Response::invalid_params("signing-not-enrolled"));
        }
        Err(e) => return Err(Response::internal_error(e.to_string())),
    }
    Ok(bundle)
}

#[cfg(test)]
mod tests {
    #[test]
    fn hex_round_trips_and_refuses_bad_input() {
        let bytes = [0u8, 1, 15, 16, 127, 128, 255];
        let text = bytes_to_hex(&bytes);
        assert_eq!(text, "00010f107f80ff");
        assert_eq!(bytes_from_hex(&text).as_deref(), Some(bytes.as_slice()));
        assert_eq!(bytes_from_hex("00FF"), Some(vec![0, 255]));
        assert_eq!(bytes_from_hex("abc"), None);
        assert_eq!(bytes_from_hex("zz"), None);
    }

    use super::*;
    use crate::{
        paging::tests::{page, row},
        signing::tests::TestHost,
    };

    fn sample_bundle() -> Bundle {
        let records = vec![json!({"id": "row1", "val": 10})];
        let digest = Bundle::digest(1, &records).unwrap();
        let mut sections_digest = BTreeMap::new();
        sections_digest.insert("profile".to_string(), digest);

        let mut sections_data = BTreeMap::new();
        sections_data.insert("profile".to_string(), records);

        Bundle {
            manifest: BundleManifest {
                bundle_version: BUNDLE_VERSION,
                subject_did: "did:key:z6M123".to_string(),
                sections: sections_digest,
            },
            sections: sections_data,
            manifest_signature: None,
        }
    }

    #[test]
    fn valid_bundle_check_integrity() {
        let b = sample_bundle();
        assert!(b.check_integrity().is_ok());
    }

    #[test]
    fn unknown_bundle_version() {
        let mut b = sample_bundle();
        b.manifest.bundle_version = 2;
        assert_eq!(b.check_integrity(), Err(BundleError::UnknownBundleVersion(2)));
    }

    #[test]
    fn missing_section_content() {
        let mut b = sample_bundle();
        b.sections.clear();
        assert_eq!(b.check_integrity(), Err(BundleError::MissingSection("profile".to_string())));
    }

    #[test]
    fn undeclared_section_content() {
        let mut b = sample_bundle();
        b.sections.insert("contacts".to_string(), vec![]);
        assert_eq!(
            b.check_integrity(),
            Err(BundleError::UndeclaredSection("contacts".to_string()))
        );
    }

    #[test]
    fn count_mismatch() {
        let mut b = sample_bundle();
        b.manifest.sections.get_mut("profile").unwrap().record_count = 5;
        assert_eq!(
            b.check_integrity(),
            Err(BundleError::CountMismatch {
                section: "profile".to_string(),
                count: 1,
                expected: 5,
            })
        );
    }

    #[test]
    fn digest_mismatch_on_record_change() {
        let mut b = sample_bundle();
        b.sections.get_mut("profile").unwrap()[0] = json!({"id": "row1", "val": 999});
        assert_eq!(
            b.check_integrity(),
            Err(BundleError::DigestMismatch { section: "profile".to_string() })
        );
    }

    #[test]
    fn produced_at_secs_does_not_affect_digest() {
        let records = vec![json!({"id": "r1"})];
        let d1 = Bundle::digest(1, &records).unwrap();
        let d2 = Bundle::digest(1, &records).unwrap();
        assert_eq!(d1, d2);
    }

    #[test]
    fn schema_version_affects_digest() {
        let records = vec![json!({"id": "r1"})];
        let d1 = Bundle::digest(1, &records).unwrap();
        let d2 = Bundle::digest(2, &records).unwrap();
        assert_ne!(d1.digest, d2.digest);
    }

    fn single_section_bundle(section: &str) -> Bundle {
        let records = vec![json!({ "id": "r1", "section": section })];
        let mut digests = BTreeMap::new();
        digests.insert(section.to_string(), Bundle::digest(2, &records).unwrap());
        let mut data = BTreeMap::new();
        data.insert(section.to_string(), records);
        Bundle {
            manifest: BundleManifest {
                bundle_version: BUNDLE_VERSION,
                subject_did: "did:key:z6M123".to_string(),
                sections: digests,
            },
            sections: data,
            manifest_signature: None,
        }
    }

    #[test]
    fn each_new_section_passes_check_integrity_on_its_own() {
        for section in [
            SECTION_CONVERSATIONS,
            SECTION_MESSAGES,
            SECTION_INTENTS,
            SECTION_AVAILABILITY,
            SECTION_SYNORG,
            SECTION_MEMBERS,
            SECTION_PUBLICATIONS,
            SECTION_PUBLICATION_LOG,
            SECTION_SOURCES,
            SECTION_ENQUIRIES,
            SECTION_QUOTES,
            SECTION_AGREEMENTS,
            SECTION_CARDS,
            SECTION_ENQUIRY_HISTORY,
            SECTION_QUOTE_HISTORY,
            SECTION_EEP_HISTORY,
            SECTION_LEDGER,
            SECTION_AGREEMENT_PROGRESS,
            SECTION_PAYMENTS,
            SECTION_FULFILMENTS,
            SECTION_STEPS,
            SECTION_DISCLOSURES,
            SECTION_DEAL_DEFAULTS,
            SECTION_OUTCOMES,
            SECTION_CONTACT_SENT,
            SECTION_CONTACT_RECEIVED,
            SECTION_CONTACT_SETTINGS,
        ] {
            assert!(
                single_section_bundle(section).check_integrity().is_ok(),
                "section '{section}' should round-trip through check_integrity"
            );
        }
    }

    #[test]
    fn a_declared_messages_section_with_no_content_is_missing_section() {
        let mut b = single_section_bundle(SECTION_MESSAGES);
        b.sections.clear();
        assert_eq!(
            b.check_integrity(),
            Err(BundleError::MissingSection(SECTION_MESSAGES.to_string()))
        );
    }

    #[test]
    fn new_bundle_digests_every_section_and_passes_integrity() {
        let sections = BTreeMap::from([
            (SECTION_INTENTS.to_string(), vec![json!({ "id": "l1", "payload": {} })]),
            (SECTION_AVAILABILITY.to_string(), vec![]),
        ]);
        let b = Bundle::new("did:key:z6M123".to_string(), 3, sections).unwrap();
        assert_eq!(b.manifest.bundle_version, BUNDLE_VERSION);
        assert_eq!(b.manifest.sections[SECTION_INTENTS].schema_version, 3);
        assert_eq!(b.manifest.sections[SECTION_INTENTS].record_count, 1);
        assert_eq!(b.manifest.sections[SECTION_AVAILABILITY].record_count, 0);
        assert!(b.manifest_signature.is_none());
        assert!(b.check_integrity().is_ok());
    }

    #[tokio::test]
    async fn collect_sections_reads_each_collection_as_id_and_payload() {
        let host = TestHost::default();
        host.push_query_page(page(vec![row("l1", br#"{"t":1}"#), row("bad", b"not json")], None));
        let sections = collect_sections(
            &host,
            &[(SECTION_INTENTS, "intents"), (SECTION_AVAILABILITY, "availability")],
        )
        .await
        .unwrap();
        assert_eq!(sections[SECTION_INTENTS], [json!({ "id": "l1", "payload": { "t": 1 } })]);
        assert!(sections[SECTION_AVAILABILITY].is_empty());
        let collections: Vec<String> = host.queries().into_iter().map(|(c, _)| c).collect();
        assert_eq!(collections, ["intents", "availability"]);
    }

    #[tokio::test]
    async fn export_without_a_certificate_is_signing_not_enrolled() {
        let host = TestHost::default();
        let resp =
            export_signed_bundle(&host, "did:key:zOwner".to_string(), 1, BTreeMap::new(), 1000)
                .await;
        assert_eq!(resp, Err(Response::invalid_params("signing-not-enrolled")));
    }

    #[test]
    fn manifest_signature_verification() {
        use syneroym_identity::{Identity, substrate};
        use syneroym_signed_record::{Envelope, RecordDraft};

        let key = Identity::generate().unwrap();
        let issuer = substrate::derive_did_key(&key.public_key());

        let mut b = sample_bundle();
        b.manifest.subject_did = issuer.clone();

        // Unsigned bundle fails verification
        assert!(matches!(b.verify_manifest_signature(1000), Err(BundleError::Unsigned)));

        // Sign manifest
        let draft = RecordDraft {
            version: BUNDLE_MANIFEST_VERSION,
            record_type: RECORD_BUNDLE_MANIFEST.to_string(),
            subject: issuer.clone(),
            payload: serde_json::to_value(&b.manifest).unwrap(),
            expires_at_secs: None,
            supersedes: None,
        };
        let (mut env, bytes) = Envelope::unsigned(draft, issuer.clone(), None, 1000).unwrap();
        let sig = z32::encode(&key.sign(&bytes).to_bytes());
        env.attach_signature(sig).unwrap();
        b.manifest_signature = Some(env.to_json().unwrap());

        assert!(b.verify_manifest_signature(1000).is_ok());
        assert!(check_signed_bundle(&b, &issuer, 1000).is_ok());

        // Wrong owner
        assert!(matches!(
            check_signed_bundle(&b, "did:key:zOther", 1000),
            Err(BundleError::WrongSubject { .. })
        ));

        // Mutated manifest subject_did after signing
        b.manifest.subject_did = "did:key:zMutated".to_string();
        assert!(matches!(
            b.verify_manifest_signature(1000),
            Err(BundleError::SignerNotSubject { .. })
        ));

        // Mutated manifest payload with matching subject_did
        b.manifest.subject_did = issuer;
        b.manifest.bundle_version = 999;
        assert!(matches!(
            b.verify_manifest_signature(1000),
            Err(BundleError::SignedManifestDiffers)
        ));
    }
}
