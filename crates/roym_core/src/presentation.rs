//! Presentation format and verification for selective disclosure to third
//! parties.

mod later;
pub(crate) mod settlement;
pub mod types;
pub(crate) mod validate;
pub mod verify;

#[cfg(test)]
mod tests;

pub use types::{
    CommitmentOutcome, DealHeader, FailureView, MAX_PRESENTATION_RECORDS, PRESENTATION_VERSION,
    Presentation, PresentationError, PresentationView, RecordCheck, SettlementView, SnapshotView,
    StepView, WriterCheck,
};
pub use verify::verify_presentation;
