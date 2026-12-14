//! `eep.get` and `eep.list`.

use syneroym_app_host::types::revocations::{
    AnchorRevocations as WitAnchor, RevocationReadError, RevocationReason, RevokedKey,
};
use syneroym_roym_core::{
    clock,
    method::{
        NoParams,
        obligation::{AcknowledgeInput, ClaimReleaseInput, EepGetInput, ReceiveInput, ReleaseWhy},
    },
};

use crate::app::{
    claim,
    receive::receive,
    store::{AckRow, EEPS, HELD, VersionRow, version_key},
    tests::{claim_input_for, holder_did, issue_to, person},
    views, wire,
};

#[tokio::test]
async fn the_wallet_lists_the_issued_eep_and_shows_it_live() {
    let alice = person();
    let holder = holder_did();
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
    assert_eq!(item.cause, "issued");
    assert!(item.record_id.starts_with("rec_"), "the wallet row carries the envelope id");

    let got = views::get(&alice.host, EepGetInput { eep_id: item.eep_id.clone(), version: None })
        .await
        .unwrap();
    assert_eq!(got.role, "issuer");
    assert_eq!(got.state, "live");
    assert_eq!(got.versions.len(), 1);
    assert_eq!(got.latest.version, 1);
    assert_eq!(got.latest.record_id, item.record_id);
    assert_eq!(got.versions[0].record_id, item.record_id);
}

#[tokio::test]
async fn a_held_eep_lists_with_the_issuers_mailbox_fact_and_its_acknowledgement() {
    let alice = person();
    let bob = person();
    let card = issue_to(&alice, &bob.master_did).await.envelope;
    receive(&bob.host, ReceiveInput { envelope: card }).await.unwrap();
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
    let holder = holder_did();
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
    let holder = holder_did();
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
async fn eep_get_reads_the_anchor_again_while_the_list_keeps_the_stored_status() {
    let alice = person();
    let holder = holder_did();
    let now = clock::now_secs();
    for master in [&alice.master_did, &holder] {
        alice.host.set_anchor(master, Ok(WitAnchor { entries: vec![], signed_at_secs: now }));
    }
    issue_to(&alice, &holder).await;
    let list = views::list(&alice.host, NoParams {}).await.unwrap();
    let eep_id = list.issued[0].eep_id.clone();
    assert_eq!(list.issued[0].revocation, "good");

    // The anchor read now fails: opening the one EEP shows `unknown`, while
    // the wallet list still shows the status its admission stored.
    alice.host.set_anchor(&alice.master_did, Err(RevocationReadError::Unavailable));
    let got = views::get(&alice.host, EepGetInput { eep_id, version: None }).await.unwrap();
    assert_eq!(got.latest.revocation, "unknown");
    let list = views::list(&alice.host, NoParams {}).await.unwrap();
    assert_eq!(list.issued[0].revocation, "good");
}

#[tokio::test]
async fn eep_get_shows_a_revoked_version_instead_of_failing() {
    let alice = person();
    let holder = holder_did();
    let now = clock::now_secs();
    for master in [&alice.master_did, &holder] {
        alice.host.set_anchor(master, Ok(WitAnchor { entries: vec![], signed_at_secs: now }));
    }
    issue_to(&alice, &holder).await;
    let list = views::list(&alice.host, NoParams {}).await.unwrap();
    let eep_id = list.issued[0].eep_id.clone();

    // The issuing key is reported compromised from before the version was
    // signed, so the stored version no longer verifies.
    alice.host.set_anchor(
        &alice.master_did,
        Ok(WitAnchor {
            entries: vec![RevokedKey {
                key: alice.service_did.clone(),
                revoked_at_secs: now,
                effective_from_secs: now - 60,
                reason: RevocationReason::Compromised,
            }],
            signed_at_secs: now,
        }),
    );

    let got = views::get(&alice.host, EepGetInput { eep_id, version: None }).await.unwrap();
    assert_eq!(got.latest.revocation, "revoked");
    assert!(got.latest.revocation_reason.is_some());
    let list = views::list(&alice.host, NoParams {}).await.unwrap();
    assert_eq!(list.issued[0].revocation, "good", "the list keeps the stored status");
}

#[tokio::test]
async fn an_issued_eep_shows_the_acknowledgement_its_issuer_stored() {
    let alice = person();
    let bob = person();
    let card = issue_to(&alice, &bob.master_did).await.envelope;
    receive(&bob.host, ReceiveInput { envelope: card }).await.unwrap();
    let ack: AckRow = bob
        .host
        .stored_rows(HELD)
        .into_iter()
        .find(|(id, _)| id.starts_with("ack:"))
        .map(|(_, payload)| serde_json::from_slice(&payload).unwrap())
        .expect("the holder's ack row");
    wire::acknowledge(
        &alice.host,
        AcknowledgeInput { acknowledgements: vec![ack.ack_envelope], versions: vec![] },
    )
    .await
    .unwrap();

    let list = views::list(&alice.host, NoParams {}).await.unwrap();
    let received =
        list.issued[0].acknowledgement.as_ref().expect("the issuer stored the acknowledgement");
    assert_eq!(received.state, "received");
    assert!(received.received_at_secs.is_some());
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

#[tokio::test]
async fn an_issued_eep_with_an_open_round_is_claimed() {
    let alice = person();
    let bob = person();
    let now = clock::now_secs();
    let issued = issue_to(&alice, &bob.master_did).await;
    receive(&bob.host, ReceiveInput { envelope: issued.envelope.clone() }).await.unwrap();

    let claim_in = claim_input_for("rec_agr_claim", "c1", &issued.envelope, now + 10_000);
    let eep_id = claim_in.eep_id.clone();
    claim::claim(&alice.host, claim_in).await.unwrap();

    // Issuer sees "claimed"; holder never sees "claimed".
    let alice_list = views::list(&alice.host, NoParams {}).await.unwrap();
    assert_eq!(alice_list.issued[0].state, "claimed");
    let alice_got = views::get(&alice.host, EepGetInput { eep_id: eep_id.clone(), version: None })
        .await
        .unwrap();
    assert_eq!(alice_got.state, "claimed");
    let bob_list = views::list(&bob.host, NoParams {}).await.unwrap();
    assert_eq!(bob_list.held[0].state, "live");

    // Releasing before expiry returns to "live".
    claim::claim_release(
        &alice.host,
        ClaimReleaseInput {
            agreement: "rec_agr_claim".to_string(),
            commitment_id: "c1".to_string(),
            why: ReleaseWhy::DealEnded,
        },
    )
    .await
    .unwrap();
    assert_eq!(views::list(&alice.host, NoParams {}).await.unwrap().issued[0].state, "live");

    // Claim again, then expire the version: claimed beats expired until released.
    let claim_in_2 = claim_input_for("rec_agr_claim_2", "c1", &issued.envelope, now + 10_000);
    claim::claim(&alice.host, claim_in_2).await.unwrap();
    let mut row: VersionRow = serde_json::from_slice(
        &alice.host.stored_rows(EEPS).into_iter().find(|(id, _)| id.starts_with("ver:")).unwrap().1,
    )
    .unwrap();
    row.expires_at_secs = now - 1;
    alice.host.set_storage_row(EEPS, &version_key(&eep_id, 1), &row);
    assert_eq!(views::list(&alice.host, NoParams {}).await.unwrap().issued[0].state, "claimed");

    claim::claim_release(
        &alice.host,
        ClaimReleaseInput {
            agreement: "rec_agr_claim_2".to_string(),
            commitment_id: "c1".to_string(),
            why: ReleaseWhy::CommitmentCancelled,
        },
    )
    .await
    .unwrap();
    assert_eq!(views::list(&alice.host, NoParams {}).await.unwrap().issued[0].state, "expired");
}
