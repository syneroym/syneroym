//! Roym's signed record vocabulary, and the envelope re-exports the
//! product reads it through.

pub use syneroym_signed_record::{
    ANCHOR_FRESH_SECS, AnchorRevocations, Countersign, DelegationCertificate, EmptyRevocations,
    Envelope, KeyCheck, MAX_PAYLOAD_BYTES, RecordDraft, RevocationCheck, RevocationReason,
    RevocationSet, RevocationSource, RevocationStatus, RevokedKey, SCOPE_RECORD_SIGNING,
    VerifiedRecord, VerifyError, VerifyOptions, content_digest, verify, verify_json,
};

/// Every record type this product produces, and the version each is
/// produced at today. Fixed, like the card table: a record of an unlisted
/// type, or a listed type at an unlisted version, is not understood
/// rather than guessed.
///
/// `profile` proves who published a person's card and the conversation
/// address they claim. It is how a stranger reached by direct link gets
/// an address they can attribute, with no exchange involved.
pub const RECORD_TYPES: &[(&str, u32)] = &[
    ("profile", 1),
    ("intent", 1),
    ("storefront", 1),
    ("membership-credential", 1),
    ("revocation", 1),
    ("enquiry", 1),
    ("quote", 1),
    ("agreement-receipt", 1),
    ("payment-acknowledgement", 1),
    ("fulfilment-receipt", 1),
    ("moderation-decision", 1),
    ("payment-request", 1),
    ("bundle-manifest", 1),
    ("deal-decline", 1),
    ("step", 1),
    ("commitment-failure", 1),
    ("message-origin", 1),
    ("eep", 1),
    ("eep-acknowledgement", 1),
    ("eep-demand", 1),
    ("eep-decline", 1),
    ("eep-split-request", 1),
    ("eep-holdings-request", 1),
    ("eep-endorsement", 1),
    ("eep-reissue-request", 1),
    ("eep-reissue-refusal", 1),
    ("evidence", 1),
    ("response", 1),
    ("withdrawal", 1),
    ("exchange-receipt", 1),
    ("opinion", 1),
    ("final-proof", 1),
    ("opinion-state-request", 1),
    ("reputation-question", 1),
    ("reputation-answer", 1),
    ("shown-deal", 1),
    ("standing-card", 1),
];

pub const RECORD_PROFILE: &str = "profile";
pub const RECORD_INTENT: &str = "intent";
pub const RECORD_STOREFRONT: &str = "storefront";
pub const RECORD_MEMBERSHIP_CREDENTIAL: &str = "membership-credential";
pub const RECORD_REVOCATION: &str = "revocation";
pub const RECORD_MODERATION_DECISION: &str = "moderation-decision";
pub const RECORD_ENQUIRY: &str = "enquiry";
pub const RECORD_QUOTE: &str = "quote";
pub const RECORD_AGREEMENT_RECEIPT: &str = "agreement-receipt";
pub const RECORD_PAYMENT_REQUEST: &str = "payment-request";
pub const RECORD_PAYMENT_ACKNOWLEDGEMENT: &str = "payment-acknowledgement";
pub const RECORD_FULFILMENT_RECEIPT: &str = "fulfilment-receipt";
pub const RECORD_DEAL_DECLINE: &str = "deal-decline";
pub const RECORD_STEP: &str = "step";
pub const RECORD_COMMITMENT_FAILURE: &str = "commitment-failure";
pub const RECORD_BUNDLE_MANIFEST: &str = "bundle-manifest";
pub const RECORD_MESSAGE_ORIGIN: &str = "message-origin";
pub const RECORD_EEP: &str = "eep";
pub const RECORD_EEP_ACKNOWLEDGEMENT: &str = "eep-acknowledgement";
pub const RECORD_EEP_DEMAND: &str = "eep-demand";
pub const RECORD_EEP_DECLINE: &str = "eep-decline";
pub const RECORD_EEP_SPLIT_REQUEST: &str = "eep-split-request";
pub const RECORD_EEP_HOLDINGS_REQUEST: &str = "eep-holdings-request";
pub const RECORD_EEP_ENDORSEMENT: &str = "eep-endorsement";
pub const RECORD_EEP_REISSUE_REQUEST: &str = "eep-reissue-request";
pub const RECORD_EEP_REISSUE_REFUSAL: &str = "eep-reissue-refusal";
pub const RECORD_EVIDENCE: &str = "evidence";
pub const RECORD_RESPONSE: &str = "response";
pub const RECORD_WITHDRAWAL: &str = "withdrawal";
pub const RECORD_OPINION: &str = "opinion";
pub const RECORD_FINAL_PROOF: &str = "final-proof";
pub const RECORD_OPINION_STATE_REQUEST: &str = "opinion-state-request";
pub const RECORD_REPUTATION_QUESTION: &str = "reputation-question";
pub const RECORD_REPUTATION_ANSWER: &str = "reputation-answer";
pub const RECORD_SHOWN_DEAL: &str = "shown-deal";
pub const RECORD_STANDING_CARD: &str = "standing-card";
/// Signed by the home exchange's owner when it accepts a write.
pub const RECORD_EXCHANGE_RECEIPT: &str = "exchange-receipt";
/// Signed by the quote author's transaction service, not by a person, and
/// deliberately absent from `RECORD_TYPES`: it is derived state that
/// names its writer, never evidence of anything.
pub const RECORD_AGREEMENT_PROGRESS: &str = "agreement-progress";

pub fn is_known_record(record_type: &str, version: u32) -> bool {
    RECORD_TYPES.iter().any(|&(t, v)| t == record_type && v == version)
}

#[cfg(test)]
mod tests;
