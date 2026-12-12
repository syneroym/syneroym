//! A claimed return resolves to the same closing version in both builds.

use serde_json::json;
use syneroym_roym_core::{record::Envelope, services};

use super::{
    eep_issue::issued_eep_deal,
    fixtures::{env, peer_did, wall_now},
    helpers::{harness, owner_did},
};

#[tokio::test]
async fn both_builds_claim_and_resolve_a_returned_version() {
    let h = harness().await;
    let (_conv, agreement, eep_id, record_id) = issued_eep_deal(&h).await;

    let claim = json!({
        "agreement": agreement,
        "commitment_id": "c1",
        "eep_id": eep_id,
        "version": 1,
        "eep_record": record_id,
        "face_value_minor": 50000,
        "currency": "EUR",
        "holder_did": peer_did(),
        "quote_expires_at_secs": wall_now() + 3_600,
    });
    let (cw, cn) =
        h.local_invoke(services::OBLIGATION, &env("obligation.claim", claim.clone())).await;
    assert_eq!(cw, cn, "both builds claim the same round: wasm={cw} native={cn}");
    assert_eq!(cw["result"]["round"], 1, "wasm={cw} native={cn}");
    let (fw, fnat) =
        h.local_invoke(services::OBLIGATION, &env("obligation.claim-confirm", claim)).await;
    assert_eq!(fw, fnat, "both builds confirm the same round");

    let params = json!({
        "agreement": agreement,
        "commitment_id": "c1",
        "outcome": "close",
    });
    let (rw, rn) = h
        .local_invoke(services::OBLIGATION, &env("obligation.resolve-return", params.clone()))
        .await;
    let wp = Envelope::from_json(rw["result"]["envelope"].as_str().unwrap()).unwrap().payload;
    let np = Envelope::from_json(rn["result"]["envelope"].as_str().unwrap()).unwrap().payload;
    assert_eq!(wp, np, "the two builds sign the same closing payload");
    assert_eq!(wp["version"], 2);
    assert_eq!(wp["status"], "closed");
    assert_eq!(wp["prior"], record_id);
    assert_eq!(wp["issuer_did"], owner_did());
    assert_eq!(wp["holder_did"], peer_did());
    assert_eq!(wp["cause"]["kind"], "returned");
    assert_eq!(wp["cause"]["commitment_id"], "c1");

    // A repeat answers the stored version and signs nothing.
    let (rw2, rn2) =
        h.local_invoke(services::OBLIGATION, &env("obligation.resolve-return", params)).await;
    assert_eq!(rw2["result"]["envelope"], rw["result"]["envelope"]);
    assert_eq!(rn2["result"]["envelope"], rn["result"]["envelope"]);
}
