//! The owner's cancel of the unconfirmed instant agreements of one offering.

use syneroym_identity::Identity;
use syneroym_roym_core::{
    clock,
    listing::Acceptance,
    progress::{AgreementState, CancelReason},
};

use super::{
    as_listed_owner::{agreement_row, tap},
    cancel::store_open_snapshot,
    fixture,
};
use crate::app::{
    AGREEMENTS,
    as_listed_ops::{self, AsListedStatusInput},
    progress_ops::{self, AgreementCancelInput},
    put_row,
};

/// The Hub cancels each id of `open_instant` through `agreement.cancel`; the
/// offering then has no open instant agreement and no cap line.
#[tokio::test]
async fn cancel_of_unconfirmed_instant_agreements_frees_their_places() {
    let f = fixture();
    let now = clock::now_secs();
    let peer = Identity::generate().expect("peer");
    let (_, listing, _) = tap(&f, &peer, Acceptance::Instant, 2, now).await;

    let mut seeded = Vec::new();
    for (name, counterparty) in [("a", "did:key:zCounterpartyA"), ("b", "did:key:zCounterpartyB")] {
        let quote_record = format!("rec_open_{name}");
        let quote_id = format!("quo_open_{name}");
        let row = agreement_row(&f, &listing, &quote_record, &quote_id, counterparty, now).await;
        store_open_snapshot(&f, &quote_record, &row.terms.clone(), counterparty, now).await;
        put_row(&f.host, AGREEMENTS, &quote_record, &row).await.expect("seed agreement");
        seeded.push(quote_record);
    }

    let before = as_listed_ops::status::as_listed_status_at(
        &f.host,
        AsListedStatusInput { listing_id: listing.listing_id.clone() },
        now,
    )
    .await
    .expect("status");
    assert_eq!(before.open_instant.len(), 2);
    assert!(
        before.waiting.iter().any(|w| w.reason == "cap-reached"),
        "the cap line shows while both places are taken"
    );

    for agreement in &seeded {
        let cancelled = progress_ops::cancel_at(
            &f.host,
            AgreementCancelInput { agreement: agreement.clone(), reason: CancelReason::Other },
            now + 1,
        )
        .await
        .expect("cancel one open instant agreement");
        assert_eq!(cancelled.state, Some(AgreementState::Cancelled));
    }

    let after = as_listed_ops::status::as_listed_status_at(
        &f.host,
        AsListedStatusInput { listing_id: listing.listing_id },
        now + 1,
    )
    .await
    .expect("status");
    assert!(after.open_instant.is_empty(), "every place is free again");
    assert!(after.waiting.iter().all(|w| w.reason != "cap-reached"), "the cap line is gone");
}
