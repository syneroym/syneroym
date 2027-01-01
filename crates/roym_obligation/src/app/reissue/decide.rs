//! I's answer is one pure function over the facts it read.

use syneroym_roym_core::eep::transfer::RefusalReason;

#[derive(Debug, Clone)]
pub(crate) struct NextVersion {
    pub(crate) endorsement: Option<String>,
    pub(crate) record_id: String,
}

#[derive(Debug, Clone)]
pub(crate) enum RoundState {
    Free { next: u32 },
    Return { agreement: String },
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum UsedByChoice {
    None,
    DoubleSpend { endorsement_id: String, next_record_id: String },
    NextVersion { record_id: String },
    Agreement { agreement: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Decision {
    SendAgain,
    RefuseVersion { reason: RefusalReason, used_by: UsedByChoice },
    RefuseEndorsement { reason: RefusalReason, used_by: UsedByChoice },
    RetryLater,
    Late,
    Reissue { round: u32 },
}

pub(crate) struct ReissueFacts<'a> {
    pub(crate) endorsement_id: &'a str,
    pub(crate) version: u32,
    pub(crate) latest: Option<u32>,
    pub(crate) forked: bool,
    pub(crate) next: Option<NextVersion>,
    pub(crate) round: RoundState,
    pub(crate) transferable: bool,
    pub(crate) valid_until_secs: u64,
    pub(crate) expires_at_secs: u64,
    pub(crate) arrived_at_secs: u64,
    pub(crate) now: u64,
}

pub(crate) fn decide(f: &ReissueFacts<'_>) -> Decision {
    if f.forked {
        return Decision::RefuseEndorsement {
            reason: RefusalReason::VersionUnknown,
            used_by: UsedByChoice::None,
        };
    }
    if let Some(next) = &f.next {
        if next.endorsement.as_deref() == Some(f.endorsement_id) {
            return Decision::SendAgain;
        }
        if let Some(other) = &next.endorsement {
            return Decision::RefuseVersion {
                reason: RefusalReason::DoubleSpend,
                used_by: UsedByChoice::DoubleSpend {
                    endorsement_id: other.clone(),
                    next_record_id: next.record_id.clone(),
                },
            };
        }
        return Decision::RefuseVersion {
            reason: RefusalReason::EepClaimed,
            used_by: UsedByChoice::NextVersion { record_id: next.record_id.clone() },
        };
    }
    if f.latest.is_some_and(|latest| latest < f.version) {
        return Decision::RefuseEndorsement {
            reason: RefusalReason::VersionUnknown,
            used_by: UsedByChoice::None,
        };
    }
    if !f.transferable {
        return Decision::RefuseVersion {
            reason: RefusalReason::EepNotTransferable,
            used_by: UsedByChoice::None,
        };
    }
    if f.now > f.valid_until_secs {
        return Decision::RefuseEndorsement {
            reason: RefusalReason::EndorsementEnded,
            used_by: UsedByChoice::None,
        };
    }
    match &f.round {
        RoundState::Return { agreement } => {
            return Decision::RefuseEndorsement {
                reason: RefusalReason::EepClaimed,
                used_by: UsedByChoice::Agreement { agreement: agreement.clone() },
            };
        }
        RoundState::Other => return Decision::RetryLater,
        RoundState::Free { .. } => {}
    }
    if f.arrived_at_secs >= f.expires_at_secs {
        return Decision::Late;
    }
    match f.round {
        RoundState::Free { next } => Decision::Reissue { round: next },
        _ => Decision::RetryLater,
    }
}
