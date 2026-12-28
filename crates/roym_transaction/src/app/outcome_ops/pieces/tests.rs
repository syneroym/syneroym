use syneroym_roym_core::record::MAX_PAYLOAD_BYTES;

use super::{CLAIM, CONFIRMATION, EEP, Piece, Record, fit};

/// A record that takes `kib` of the payload.
fn record(id: &str, kib: usize) -> Record {
    Record { id: id.to_string(), envelope: "x".repeat(kib * 1024) }
}

fn eep(id: &str, kib: usize, rank: u32) -> Piece {
    Piece { records: vec![record(id, kib)], is_eep: true, rank: Some(rank) }
}

fn size(pieces: &[Piece]) -> usize {
    pieces.iter().flat_map(|p| &p.records).map(|r| r.envelope.len()).sum()
}

fn fitted(pieces: &mut Vec<Piece>) -> Result<Vec<String>, String> {
    let mut left_out = Vec::new();
    fit(pieces, &mut left_out, |p| Ok(size(p)))
        .map_err(|r| r.error.map_or_else(String::new, |e| e.message))?;
    assert!(size(pieces) <= MAX_PAYLOAD_BYTES);
    Ok(left_out)
}

#[test]
fn eep_records_leave_first_then_claims_then_confirmations_the_last_first() {
    let mut pieces = vec![
        Piece::kept(record("failure", 20)),
        Piece::ranked(record("confirmed", 20), CONFIRMATION),
        Piece::ranked(record("claim1", 20), CLAIM),
        Piece::ranked(record("claim2", 20), CLAIM + 1),
        eep("eep1", 10, EEP),
        eep("eep2", 10, EEP + 1),
    ];

    let left_out = fitted(&mut pieces).unwrap();

    assert_eq!(left_out, ["eep2", "eep1", "claim2"]);
    assert_eq!(pieces.len(), 3);
}

#[test]
fn what_never_leaves_refuses_a_record_that_is_still_too_large() {
    let mut pieces = vec![
        Piece::kept(record("a", 40)),
        Piece::kept(record("b", 40)),
        Piece::ranked(record("claim", 1), CLAIM),
    ];
    assert_eq!(fitted(&mut pieces).unwrap_err(), "outcome-too-large");
}

#[test]
fn a_ninth_eep_record_leaves_and_only_eep_records_count() {
    let mut pieces: Vec<Piece> = (0..9).map(|n| eep(&format!("eep{n}"), 1, EEP + n)).collect();
    pieces.push(Piece::ranked(record("claim", 1), CLAIM));

    assert_eq!(fitted(&mut pieces).unwrap(), ["eep8"]);

    // A chosen group never leaves, so nine of them refuse the record.
    let mut chosen: Vec<Piece> = (0..9).map(|n| eep(&format!("eep{n}"), 1, EEP)).collect();
    chosen.iter_mut().for_each(|p| p.rank = None);
    assert_eq!(fitted(&mut chosen).unwrap_err(), "too-many-records");
}
