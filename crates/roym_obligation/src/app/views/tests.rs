//! `eep.get` and `eep.list`.

use syneroym_app_host::types::revocations::AnchorRevocations as WitAnchor;
use syneroym_roym_core::{
    clock,
    method::{NoParams, obligation::EepGetInput},
};

use crate::app::{
    tests::{issue_to, person},
    views,
};

#[tokio::test]
async fn the_wallet_lists_the_issued_eep_and_shows_it_live() {
    let alice = person();
    let holder = crate::app::tests::holder_did();
    issue_to(&alice, &holder).await;

    let list = views::list(&alice.host, NoParams {}).await.unwrap();
    assert!(list.held.is_empty());
    assert_eq!(list.issued.len(), 1);
    let item = &list.issued[0];
    assert_eq!(item.role, "issuer");
    assert_eq!(item.state, "live");
    assert_eq!(item.status, "live");
    assert_eq!(item.revocation, "unknown");
    assert_eq!(item.face_value_minor, crate::app::tests::FACE);
    assert_eq!(item.currency, "INR");
    assert!(item.transferable);
    assert_eq!(item.holder_did, holder);

    let got = views::get(&alice.host, EepGetInput { eep_id: item.eep_id.clone(), version: None })
        .await
        .unwrap();
    assert_eq!(got.role, "issuer");
    assert_eq!(got.state, "live");
    assert_eq!(got.versions.len(), 1);
    assert_eq!(got.latest.version, 1);
}

#[tokio::test]
async fn a_held_eep_lists_with_the_issuers_mailbox_fact_and_its_acknowledgement() {
    let alice = person();
    let bob = person();
    let card = issue_to(&alice, &bob.master_did).await.envelope;
    crate::app::receive::receive(
        &bob.host,
        syneroym_roym_core::method::obligation::ReceiveInput { envelope: card },
    )
    .await
    .unwrap();
    bob.host.set_storage_row(
        crate::app::store::HELD,
        &crate::app::store::mailbox_of_key(&alice.master_did),
        &crate::app::store::MailboxOfRow {
            value: "none".to_string(),
            read_at_secs: clock::now_secs(),
        },
    );

    let list = views::list(&bob.host, NoParams {}).await.unwrap();
    assert_eq!(list.held.len(), 1);
    let item = &list.held[0];
    assert_eq!(item.role, "holder");
    assert_eq!(item.issuer_did, alice.master_did);
    assert_eq!(item.issuer_mailbox.as_deref(), Some("none"));
    let ack = item.acknowledgement.as_ref().expect("an acknowledgement");
    assert_eq!(ack.state, "pending");
}

#[tokio::test]
async fn an_expired_eep_shows_expired() {
    let alice = person();
    let holder = crate::app::tests::holder_did();
    issue_to(&alice, &holder).await;

    // The stored version is now past its expiry; the record itself still
    // verifies, and the view shows the state.
    let row_id = alice
        .host
        .stored_rows(crate::app::store::EEPS)
        .into_iter()
        .find(|(id, _)| id.starts_with("ver:"))
        .unwrap()
        .0;
    let mut row: crate::app::store::VersionRow =
        serde_json::from_slice(&alice.host.stored_rows(crate::app::store::EEPS)[0].1).unwrap();
    row.expires_at_secs = clock::now_secs() - 1;
    alice.host.set_storage_row(crate::app::store::EEPS, &row_id, &row);

    let list = views::list(&alice.host, NoParams {}).await.unwrap();
    assert_eq!(list.issued[0].state, "expired");
    assert_eq!(list.issued[0].status, "live");
}

#[tokio::test]
async fn the_revocation_status_is_the_one_the_admission_stored() {
    let alice = person();
    let holder = crate::app::tests::holder_did();
    let now = clock::now_secs();
    // A fresh anchor that lists nothing gives `good`.
    for master in [&alice.master_did, &holder] {
        alice.host.set_anchor(master, Ok(WitAnchor { entries: vec![], signed_at_secs: now }));
    }
    issue_to(&alice, &holder).await;

    let list = views::list(&alice.host, NoParams {}).await.unwrap();
    assert_eq!(list.issued[0].revocation, "good");

    // An unreadable anchor is `unknown`, never a false "not revoked".
    let carol = person();
    issue_to(&carol, &holder).await;
    let list = views::list(&carol.host, NoParams {}).await.unwrap();
    assert_eq!(list.issued[0].revocation, "unknown");
}

#[tokio::test]
async fn an_unknown_eep_is_eep_unknown() {
    let alice = person();
    let err =
        views::get(&alice.host, EepGetInput { eep_id: "eep_missing".to_string(), version: None })
            .await
            .unwrap_err();
    assert_eq!(crate::app::tests::error_code(&err), "eep-unknown");
}
