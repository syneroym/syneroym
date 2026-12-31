//! Why a record about a deal is refused.

use crate::{presentation::PresentationError, reputation::proof::ProofError};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CheckError {
    #[error("the record is not accepted: {0}")]
    RecordRefused(String),
    #[error("a record about a deal may not show hidden fields")]
    DisclosureNotAllowed,
    #[error("the writer of the deal must include its progress report")]
    SnapshotMissing,
    #[error("the deal belongs to another exchange")]
    NotHomeExchange,
    #[error("the two people named are not the two parties of the deal")]
    NotAParty,
    #[error("too many records")]
    TooManyRecords,
    #[error("the number of this card does not fit the number of cards")]
    BadCount,
    #[error("this record may not be shown here")]
    RecordNotAllowed,
    #[error("an EEP record does not belong to this deal")]
    EepRecordUnrelated,
    #[error("a demand or a decline with a free text may not be shown")]
    EepRecordHasText,
    #[error("there is no record that this one is about")]
    NoSuchRecord,
    #[error("only the subject of the record may answer it")]
    NotTheSubject,
    #[error("the progress report is older than the one already shown")]
    OlderRecord,
    #[error("the exchange receipt is not valid")]
    ReceiptNotValid,
    #[error("a rating may only be raised, and no rating only becomes the best one")]
    RatingLowered,
    #[error("the request is too old")]
    RequestExpired,
    #[error(transparent)]
    Proof(#[from] ProofError),
    #[error(transparent)]
    Presentation(#[from] PresentationError),
}

impl CheckError {
    /// The wire code of this refusal.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::RecordRefused(_) => "record-refused",
            Self::DisclosureNotAllowed => "disclosure-not-allowed",
            Self::SnapshotMissing => "snapshot-missing",
            Self::NotHomeExchange => "not-home-exchange",
            Self::NotAParty => "not-a-party",
            Self::TooManyRecords => "too-many-records",
            Self::BadCount => "bad-count",
            Self::RecordNotAllowed => "record-not-allowed",
            Self::EepRecordUnrelated => "eep-record-unrelated",
            Self::EepRecordHasText => "eep-record-has-text",
            Self::NoSuchRecord => "no-such-record",
            Self::NotTheSubject => "not-the-subject",
            Self::OlderRecord => "older-record",
            Self::ReceiptNotValid => "receipt-not-valid",
            Self::RatingLowered => "rating-lowered",
            Self::RequestExpired => "request-expired",
            Self::Proof(e) => e.code(),
            Self::Presentation(e) => e.code(),
        }
    }
}
