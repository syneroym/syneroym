//! Unit tests for the pure reissue decision.

use syneroym_roym_core::eep::transfer::RefusalReason;

use super::decide::{Decision, NextVersion, ReissueFacts, RoundState, UsedByChoice, decide};

fn facts<'a>() -> ReissueFacts<'a> {
    ReissueFacts {
        endorsement_id: "rec_end",
        version: 1,
        latest: Some(1),
        forked: false,
        next: None,
        round: RoundState::Free { next: 1 },
        transferable: true,
        valid_until_secs: 1_000,
        expires_at_secs: 2_000,
        arrived_at_secs: 500,
        now: 600,
    }
}

#[test]
fn the_reissue_table_has_one_rule_per_row() {
    // The next version names this endorsement: send it again.
    let mut f = facts();
    f.next = Some(NextVersion { endorsement: Some("rec_end".into()), record_id: "rec_v2".into() });
    assert_eq!(decide(&f), Decision::SendAgain);

    // The next version names another endorsement: double spend.
    let mut f = facts();
    f.next =
        Some(NextVersion { endorsement: Some("rec_other".into()), record_id: "rec_v2".into() });
    assert_eq!(
        decide(&f),
        Decision::RefuseVersion {
            reason: RefusalReason::DoubleSpend,
            used_by: UsedByChoice::DoubleSpend {
                endorsement_id: "rec_other".into(),
                next_record_id: "rec_v2".into(),
            },
        }
    );

    // The next version has another cause: already claimed.
    let mut f = facts();
    f.next = Some(NextVersion { endorsement: None, record_id: "rec_v2".into() });
    assert_eq!(
        decide(&f),
        Decision::RefuseVersion {
            reason: RefusalReason::EepClaimed,
            used_by: UsedByChoice::NextVersion { record_id: "rec_v2".into() },
        }
    );

    // Version unknown: latest is older.
    let mut f = facts();
    f.latest = Some(0);
    assert_eq!(
        decide(&f),
        Decision::RefuseEndorsement {
            reason: RefusalReason::VersionUnknown,
            used_by: UsedByChoice::None,
        }
    );

    // Not transferable.
    let mut f = facts();
    f.transferable = false;
    assert_eq!(
        decide(&f),
        Decision::RefuseVersion {
            reason: RefusalReason::EepNotTransferable,
            used_by: UsedByChoice::None,
        }
    );

    // The endorsement ended.
    let mut f = facts();
    f.now = 1_001;
    assert_eq!(
        decide(&f),
        Decision::RefuseEndorsement {
            reason: RefusalReason::EndorsementEnded,
            used_by: UsedByChoice::None,
        }
    );

    // A pending return claim blocks with its agreement.
    let mut f = facts();
    f.round = RoundState::Return { agreement: "rec_ret".into() };
    assert_eq!(
        decide(&f),
        Decision::RefuseEndorsement {
            reason: RefusalReason::EepClaimed,
            used_by: UsedByChoice::Agreement { agreement: "rec_ret".into() },
        }
    );

    // Another reissue or split in flight delays the answer.
    let mut f = facts();
    f.round = RoundState::Other;
    assert_eq!(decide(&f), Decision::RetryLater);

    // Arrived after expiry: wait to see whether an in-time request comes.
    let mut f = facts();
    f.arrived_at_secs = 2_000;
    assert_eq!(decide(&f), Decision::Late);

    // Otherwise reissue with the next free round.
    let mut f = facts();
    f.round = RoundState::Free { next: 3 };
    assert_eq!(decide(&f), Decision::Reissue { round: 3 });
}

#[test]
fn a_forked_version_is_version_unknown_before_anything_else() {
    let mut f = facts();
    f.forked = true;
    f.next =
        Some(NextVersion { endorsement: Some("rec_other".into()), record_id: "rec_v2".into() });
    assert_eq!(
        decide(&f),
        Decision::RefuseEndorsement {
            reason: RefusalReason::VersionUnknown,
            used_by: UsedByChoice::None,
        }
    );
}
