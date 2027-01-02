use super::test_terms;
use crate::{
    deal::transition::CommitmentState,
    eventlog::{DeriveInput, FormedFact, HeldSnapshot, LogEvent, SettlingHalf, derive},
    progress::{AgreementState, CommitmentProgress},
    transaction::DealRole,
};

#[test]
fn a_reissued_transfer_settles_and_a_refused_one_fails_in_the_log() {
    let terms = test_terms();
    let halves = vec!["rec_rh".to_string()];
    let c = vec![
        CommitmentProgress {
            commitment_id: "c1".to_string(),
            state: CommitmentState::Reissued,
            halves: vec!["rec_v2".to_string()],
            claimed: None,
            reason: None,
        },
        CommitmentProgress {
            commitment_id: "c2".to_string(),
            state: CommitmentState::Refused,
            halves: vec!["rec_ref".to_string()],
            claimed: None,
            reason: Some("eep-claimed".to_string()),
        },
    ];
    let record = ["rec_v2".to_string()];
    let settling = vec![SettlingHalf {
        commitment_id: "c1",
        records: &record,
        settling_issued_at_secs: Some(300),
        settlement_note: None,
    }];
    let input = DeriveInput {
        owner_role: DealRole::QuoteAuthor,
        agreement: "rec_agr1",
        conversation: "conv_1",
        counterparty_did: "did:key:bob",
        terms: &terms,
        state: Some(AgreementState::Agreed),
        commitments: &c,
        agreed: Some(FormedFact {
            quote_author_issued_at_secs: Some(100),
            receipt_halves: &halves,
        }),
        snapshots: &[HeldSnapshot {
            seq: 2,
            issued_at_secs: 300,
            record_id: "rec_snap",
            state: AgreementState::Agreed,
            commitments: &c,
        }],
        settling: &settling,
    };
    let d = derive(&input);
    assert!(d.complete);
    assert!(d.entries.iter().any(
        |e| e.commitment_id.as_deref() == Some("c1") && e.event == LogEvent::CommitmentSettled
    ));
    assert!(
        d.entries
            .iter()
            .any(|e| e.commitment_id.as_deref() == Some("c2")
                && e.event == LogEvent::CommitmentFailed)
    );
    // An endorsed commitment has no log entry yet.
    let endorsed = vec![CommitmentProgress {
        commitment_id: "c1".to_string(),
        state: CommitmentState::Endorsed,
        halves: vec!["rec_end".to_string()],
        claimed: None,
        reason: None,
    }];
    let input = DeriveInput { commitments: &endorsed, ..input };
    let d = derive(&input);
    assert!(!d.entries.iter().any(|e| e.commitment_kind.is_some()));
}
