#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
//! The signed record envelope: one stable byte encoding, one verifier, and
//! the rules the host applies before it signs anything.
//!
//! Compiles for the host and for `wasm32-wasip2`. Deliberately exposes no
//! function taking a `syneroym_identity::Identity`: producing a signature
//! needs a private key, and the only private key involved lives on the far
//! side of the `syneroym:signing` WIT boundary. A component linking this
//! crate can build a draft and verify an envelope; it cannot sign one.

pub mod disclosure;
pub mod envelope;
pub mod revocation;
pub mod verify;

pub use disclosure::{
    DIGEST_CHARS, DecodedDisclosure, DisclosureError, SALT_BYTES, SALT_CHARS, Salt,
    decode_base64url, decode_disclosure, disclosure_digest, encode_base64url, encode_disclosure,
    seeded_salt,
};
pub use envelope::{
    DraftError, ENVELOPE_VERSION, Envelope, EnvelopeError, MAX_PAYLOAD_BYTES, MAX_PAYLOAD_DEPTH,
    MAX_RECORD_TYPE_LEN, MAX_SUBJECT_LEN, RECORD_ID_PREFIX, RecordDraft, content_digest,
};
pub use revocation::{
    ANCHOR_FRESH_SECS, AnchorRevocations, Countersign, EmptyRevocations, KeyCheck, RevocationCheck,
    RevocationReason, RevocationSet, RevocationSource, RevokedKey, RevokedKeyError,
};
/// The delegation certificate and the canonicalizer, re-exported so a
/// component checks a certificate, and hashes a document, with the same
/// code the host runs. Nothing here can produce a signature: `issue`
/// takes an `Identity`, and this crate exposes no way to build one.
pub use syneroym_identity::{
    delegation::{DelegationCertificate, SCOPE_RECORD_SIGNING},
    substrate::canonicalize_json_value,
};
pub use verify::{
    DEFAULT_ACCEPTED_SCOPES, RevocationStatus, VerifiedRecord, VerifyError, VerifyOptions, verify,
    verify_json,
};
