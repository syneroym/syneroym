//! What can go into one signed record, and what leaves first when it does not
//! all fit.

use serde::Serialize;
use syneroym_roym_core::{
    envelope::Response, record::MAX_PAYLOAD_BYTES, reputation::records::MAX_EEP_RECORDS,
};

use crate::app::refusal::refusal;

/// Ranks of what may leave a record. Each rank leaves after all of the higher
/// ones, and within a rank the later position leaves first.
pub(super) const CONFIRMATION: u32 = 1_000;
pub(super) const CLAIM: u32 = 2_000;
pub(super) const EEP: u32 = 3_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::app) struct Record {
    pub id: String,
    pub envelope: String,
}

/// Records that go into a record, or stay out, together.
#[derive(Debug, Clone)]
pub(super) struct Piece {
    pub records: Vec<Record>,
    pub is_eep: bool,
    /// `None` for a piece that never leaves, because the record would then say
    /// something else.
    pub rank: Option<u32>,
}

impl Piece {
    pub(super) fn kept(record: Record) -> Self {
        Self { records: vec![record], is_eep: false, rank: None }
    }

    pub(super) fn ranked(record: Record, rank: u32) -> Self {
        Self { records: vec![record], is_eep: false, rank: Some(rank) }
    }

    pub(super) fn ids(&self) -> impl Iterator<Item = String> {
        self.records.iter().map(|r| r.id.clone())
    }
}

/// The signed texts of the deal records, or of the EEP records.
pub(super) fn envelopes(pieces: &[Piece], eep: bool) -> Vec<String> {
    let records = pieces.iter().filter(|p| p.is_eep == eep).flat_map(|p| &p.records);
    records.map(|r| r.envelope.clone()).collect()
}

/// The bytes that the payload takes in the signed record.
pub(super) fn payload_bytes<P: Serialize>(payload: &P) -> Result<usize, Response> {
    serde_json::to_string(payload)
        .map(|text| text.len())
        .map_err(|e| Response::internal_error(e.to_string()))
}

/// Takes pieces out until the EEP records and the payload are within their
/// limits, and names what it took.
pub(super) fn fit(
    pieces: &mut Vec<Piece>,
    left_out: &mut Vec<String>,
    size: impl Fn(&[Piece]) -> Result<usize, Response>,
) -> Result<(), Response> {
    loop {
        let eeps: usize = pieces.iter().filter(|p| p.is_eep).map(|p| p.records.len()).sum();
        let too_many = eeps > MAX_EEP_RECORDS;
        if !too_many && size(pieces)? <= MAX_PAYLOAD_BYTES {
            return Ok(());
        }
        let leaving = pieces
            .iter()
            .enumerate()
            .filter(|(_, p)| p.rank.is_some() && (p.is_eep || !too_many))
            .max_by_key(|(at, p)| (p.rank, *at));
        let Some((at, _)) = leaving else {
            return Err(refusal(if too_many { "too-many-records" } else { "outcome-too-large" }));
        };
        left_out.extend(pieces.remove(at).ids());
    }
}

#[cfg(test)]
mod tests;
