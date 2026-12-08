//! Revocation checks applied while verifying a signed record.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RevocationCheck {
    Good,
    Revoked,
    Unknown,
}

pub trait RevocationSource {
    fn check_did(&self, did: &str) -> RevocationCheck;
    fn check_record(&self, record_id: &str) -> RevocationCheck;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct EmptyRevocations;

impl RevocationSource for EmptyRevocations {
    fn check_did(&self, _did: &str) -> RevocationCheck {
        RevocationCheck::Unknown
    }
    fn check_record(&self, _record_id: &str) -> RevocationCheck {
        RevocationCheck::Unknown
    }
}

#[derive(Debug, Clone, Default)]
pub struct RevocationSet {
    pub revoked_dids: std::collections::BTreeSet<String>,
    pub revoked_records: std::collections::BTreeSet<String>,
}

impl RevocationSource for RevocationSet {
    fn check_did(&self, did: &str) -> RevocationCheck {
        if self.revoked_dids.contains(did) {
            RevocationCheck::Revoked
        } else {
            RevocationCheck::Unknown
        }
    }
    fn check_record(&self, record_id: &str) -> RevocationCheck {
        if self.revoked_records.contains(record_id) {
            RevocationCheck::Revoked
        } else {
            RevocationCheck::Unknown
        }
    }
}
