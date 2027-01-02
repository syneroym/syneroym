//! The walk from any part of a split back to the deal that issued it.

use syneroym_identity::{Identity, substrate};
use syneroym_roym_core::{
    eep::{Cause, EepPayload, EepStatus},
    method::obligation::IssuedIn,
    record::{Envelope, RecordDraft},
    testing::TestHost,
};

use super::{Side, issued_in};
use crate::app::store::{self, EEPS, HELD, HeldRow, VersionRow, held_key, version_key};

fn first_version_envelope(eep_id: &str, cause: Cause) -> String {
    let signer = Identity::generate().unwrap();
    let issuer_did = substrate::derive_did_key(&signer.public_key());
    let payload = EepPayload {
        eep_id: eep_id.to_string(),
        version: 1,
        prior: None,
        status: EepStatus::Live,
        issuer_did: issuer_did.clone(),
        holder_did: "did:key:zHolder".to_string(),
        issuer_address: "did:key:zIssuerAddress".to_string(),
        currency: "EUR".to_string(),
        face_value_minor: 100,
        expires_at_secs: 9_999_999,
        transferable: true,
        home_exchange: None,
        cause,
    };
    let draft = RecordDraft {
        version: 1,
        record_type: "eep".to_string(),
        subject: eep_id.to_string(),
        payload: serde_json::to_value(&payload).unwrap(),
        expires_at_secs: None,
        supersedes: None,
    };
    let (mut envelope, bytes) = Envelope::unsigned(draft, issuer_did, None, 1).unwrap();
    envelope.attach_signature(z32::encode(&signer.sign(&bytes).to_bytes())).unwrap();
    envelope.to_json().unwrap()
}

/// Stores version 1 of `eep_id` where `side` keeps its versions.
async fn keep(host: &TestHost, side: Side, eep_id: &str, cause: Cause) {
    store::ensure_eeps(host).await.unwrap();
    store::ensure_held(host).await.unwrap();
    let envelope = first_version_envelope(eep_id, cause);
    match side {
        Side::Issuer => {
            let row = VersionRow {
                envelope,
                eep_id: eep_id.to_string(),
                version: 1,
                holder_did: "did:key:zHolder".to_string(),
                status: "live".to_string(),
                expires_at_secs: 9_999_999,
                issued_at_secs: 1,
                revocation: "good".to_string(),
                caught_up: false,
            };
            store::put_row(host, EEPS, &version_key(eep_id, 1), &row).await.unwrap();
        }
        Side::Holder => {
            let row = HeldRow {
                envelope,
                eep_id: eep_id.to_string(),
                version: 1,
                holder_did: "did:key:zHolder".to_string(),
                issuer_did: "did:key:zIssuer".to_string(),
                issuer_address: "did:key:zIssuerAddress".to_string(),
                status: "live".to_string(),
                expires_at_secs: 9_999_999,
                revocation: "good".to_string(),
            };
            store::put_row(host, HELD, &held_key(eep_id, 1), &row).await.unwrap();
        }
    }
}

fn issued() -> Cause {
    Cause::Issued { agreement: "rec_deal".to_string(), commitment_id: "c1".to_string() }
}

fn part_of(parent: &str) -> Cause {
    Cause::SplitPart { parent: parent.to_string(), parent_version: 1, part: 1, parts: 2 }
}

#[tokio::test]
async fn a_part_of_a_part_leads_to_the_deal_on_both_sides() {
    let expected = IssuedIn { agreement: "rec_deal".to_string(), commitment_id: "c1".to_string() };
    for side in [Side::Issuer, Side::Holder] {
        let host = TestHost::default();
        keep(&host, side, "eep_first", issued()).await;
        keep(&host, side, "eep_part", part_of("eep_first")).await;
        keep(&host, side, "eep_part_of_part", part_of("eep_part")).await;

        for eep_id in ["eep_first", "eep_part", "eep_part_of_part"] {
            let found = issued_in(&host, side, eep_id).await.unwrap();
            assert_eq!(found.as_ref(), Some(&expected), "{side:?} {eep_id}");
        }
    }
}

#[tokio::test]
async fn a_missing_first_version_or_parent_names_no_deal() {
    let host = TestHost::default();
    keep(&host, Side::Holder, "eep_orphan", part_of("eep_gone")).await;

    assert_eq!(issued_in(&host, Side::Holder, "eep_gone").await.unwrap(), None);
    assert_eq!(issued_in(&host, Side::Holder, "eep_orphan").await.unwrap(), None);
}

#[tokio::test]
async fn a_loop_of_causes_ends() {
    let host = TestHost::default();
    keep(&host, Side::Holder, "eep_a", part_of("eep_b")).await;
    keep(&host, Side::Holder, "eep_b", part_of("eep_a")).await;

    assert_eq!(issued_in(&host, Side::Holder, "eep_a").await.unwrap(), None);
}
