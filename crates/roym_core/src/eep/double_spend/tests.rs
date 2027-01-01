//! Unit tests for the double-spend proof.

use super::*;

#[test]
fn the_double_spend_signature_is_stable() {
    let _ = double_spend
        as fn(
            &Signed<'_>,
            &Signed<'_>,
            &[Signed<'_>],
            Option<&Signed<'_>>,
        ) -> Result<(), DoubleSpendError>;
    assert_eq!(DoubleSpendError::NotEndorsements.code(), "not-endorsements");
    assert_eq!(DoubleSpendError::SameRecord.code(), "same-record");
    assert_eq!(DoubleSpendError::NotOneVersion.code(), "not-one-version");
    assert_eq!(DoubleSpendError::RefusalMissing.code(), "refusal-missing");
    assert_eq!(DoubleSpendError::AnsweredBefore.code(), "answered-before");
    assert_eq!(DoubleSpendError::NotAtOneTime.code(), "not-at-one-time");
}
