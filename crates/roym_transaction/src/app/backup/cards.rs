//! An `eep` card and its history row, as a bundle carries them.

use syneroym_roym_core::{
    eep,
    record::{self, RECORD_EEP, VerifyOptions},
};

/// True when `envelope` is a signed `eep` record this build understands.
pub(crate) fn card_is_verified(envelope: &str, now: u64) -> bool {
    verify(envelope, now).is_ok()
}

/// The verdict for one `eep` history row: whether it may be imported, the
/// reason when it may not, and the record id it carries.
pub(crate) fn history_verdict(envelope: &str, now: u64) -> (bool, Option<String>, Option<String>) {
    match verify(envelope, now) {
        Ok(record) => (true, None, Some(record.record_id)),
        Err(e) => (false, Some(e.to_string()), None),
    }
}

fn verify(envelope: &str, now: u64) -> Result<record::VerifiedRecord, String> {
    let record = record::verify_json(envelope, &VerifyOptions::new(now).allowing_expired())
        .map_err(|e| e.to_string())?;
    if record.record_type != RECORD_EEP || record.version != eep::EEP_VERSION {
        return Err("not an eep record this build understands".to_string());
    }
    let payload = eep::parse_payload(&record.payload).map_err(|e| e.code().to_string())?;
    eep::check_payload(&payload, &record).map_err(|e| e.code().to_string())?;
    Ok(record)
}
