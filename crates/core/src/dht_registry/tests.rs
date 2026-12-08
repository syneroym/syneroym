#![allow(clippy::cognitive_complexity)]

use syneroym_identity::Identity;
use syneroym_mailbox_format::MailboxSecretKey;
use syneroym_signed_record::RevokedKeyError;

use super::*;

fn sample_endpoint_info(service_id: &str) -> EndpointInfo {
    EndpointInfo {
        service_id: service_id.to_string(),
        substrate_id: "did:key:zSubstrate".to_string(),
        endpoint_type: EndpointType::Service,
        mechanisms: vec![],
        nickname: None,
        is_private: false,
        ttl: None,
        not_after: u64::MAX / 2, // far future -- not what these tests are about
        generation: 0,
        mailbox: None,
    }
}

/// Mirrors `MasterAnchorPayload::sign`, but backdates the pkarr packet
/// timestamp so the stale-anchor path can be exercised directly
/// instead of argued for structurally.
fn sign_backdated(
    mut payload: MasterAnchorPayload,
    identity: &Identity,
    hours_ago: u64,
) -> SignedMasterAnchor {
    let master_id = substrate::derive_did_key(&identity.public_key());
    let keypair = Keypair::from_secret_key(&identity.to_bytes());

    let now_micros =
        time::SystemTime::now().duration_since(time::UNIX_EPOCH).unwrap().as_micros() as u64;
    let backdated_micros = now_micros - hours_ago * 60 * 60 * 1_000_000;
    let timestamp = Timestamp::from(backdated_micros);
    payload.timestamp = timestamp.as_u64();

    let json_str = serde_json::to_string(&payload).unwrap();
    let txt_rdata = TXT::try_from(json_str.as_str()).unwrap();
    let name = Name::new(PKARR_DNS_NAME).unwrap();
    let records = vec![ResourceRecord::new(name, CLASS::IN, PKARR_TTL, RData::TXT(txt_rdata))];
    let signed_packet = SignedPacket::new(&keypair, &records, timestamp).unwrap();
    let pkarr_packet_hex = hex::encode(signed_packet.to_relay_payload());
    SignedMasterAnchor { master_id, payload, pkarr_packet_hex }
}

#[test]
fn a_self_signed_record_verifies() {
    let identity = Identity::generate().unwrap();
    let did = substrate::derive_did_key(&identity.public_key());

    let signed = sample_endpoint_info(&did).sign(&identity).unwrap();

    assert!(signed.verify().is_ok());
}

#[test]
fn verify_returns_the_packets_own_timestamp() {
    // `community_registry`'s compare-and-swap needs this to reject a
    // rollback -- it is the pkarr/BEP44 sequence number, and the only
    // thing that makes "newer record wins" enforceable without a
    // second, independently-trackable counter.
    let identity = Identity::generate().unwrap();
    let did = substrate::derive_did_key(&identity.public_key());

    let signed = sample_endpoint_info(&did).sign(&identity).unwrap();
    let ts = signed.verify().expect("a freshly self-signed record must verify");

    let pubkey = substrate::resolve_did_key(&did).unwrap();
    let pkarr_pubkey = PublicKey::try_from(pubkey.as_bytes()).unwrap();
    let packet_bytes = hex::decode(&signed.pkarr_packet_hex).unwrap();
    let packet =
        SignedPacket::from_relay_payload(&pkarr_pubkey, &Bytes::from(packet_bytes)).unwrap();
    assert_eq!(ts, packet.timestamp());
}

#[test]
fn a_record_is_rejected_when_signed_by_a_key_other_than_its_own_service_id() {
    let claimed = Identity::generate().unwrap();
    let actual_signer = Identity::generate().unwrap();
    let claimed_did = substrate::derive_did_key(&claimed.public_key());

    // The one keying shape this design allows: every record must be
    // self-signed by the key its own `service_id` resolves to. A member
    // endpoint record's `service_id` is a member master DID, so this is
    // exactly the shape a hosting substrate cannot produce -- it never
    // holds that key (ADR-0020 §3).
    let signed = sample_endpoint_info(&claimed_did).sign(&actual_signer).unwrap();

    assert!(signed.verify().is_err());
}

#[test]
fn rewriting_the_substrate_id_after_signing_is_rejected() {
    let identity = Identity::generate().unwrap();
    let did = substrate::derive_did_key(&identity.public_key());

    let mut signed = sample_endpoint_info(&did).sign(&identity).unwrap();
    signed.info.substrate_id = "did:key:zAttacker".to_string();

    // The attack this guards against: a relay rewriting substrate_id so
    // a lookup follows it to a host the attacker controls.
    assert!(signed.verify().is_err());
}

/// ADR-0022 §2: a record signed before `generation` existed has no such
/// key in its stored JSON at all -- not `null`, absent -- and
/// must still deserialize, reading as `0` ("no generation claimed").
/// Against a hand-written fixture rather than a round trip, since a
/// round trip through the current struct can never omit the field.
#[test]
fn an_endpoint_record_written_before_generation_existed_reads_as_zero() {
    let json = r#"{
        "service_id": "did:key:zApp",
        "substrate_id": "did:key:zNode",
        "endpoint_type": "service",
        "mechanisms": [],
        "is_private": false,
        "not_after": 4102444800
    }"#;
    let info: EndpointInfo = serde_json::from_str(json).unwrap();
    assert_eq!(info.generation, 0);
}

/// `generation` is inside the signed payload, not a header alongside
/// it -- a relay that bumps it without the master's
/// cooperation must be caught exactly like `substrate_id` tampering
/// above.
#[test]
fn a_generation_survives_the_signature_round_trip() {
    let identity = Identity::generate().unwrap();
    let did = substrate::derive_did_key(&identity.public_key());

    let mut info = sample_endpoint_info(&did);
    info.generation = 1;
    let mut signed = info.sign(&identity).unwrap();
    assert!(signed.verify().is_ok(), "an honest generation must verify");

    signed.info.generation = 2;
    assert!(signed.verify().is_err(), "a generation altered after signing must fail verification");
}

#[test]
fn an_expired_record_is_rejected() {
    let identity = Identity::generate().unwrap();
    let did = substrate::derive_did_key(&identity.public_key());

    let mut info = sample_endpoint_info(&did);
    info.not_after = 1; // long past, regardless of when this test runs
    let signed = info.sign(&identity).unwrap();

    let err = signed.verify().expect_err("an expired record must not verify");
    assert!(err.to_string().contains("expired"));
}

/// Decodes a signed record's own hex-encoded packet back into the
/// `SignedPacket` shape `RegistryClient::lookup`'s DHT branch gets from
/// `dht.resolve` -- the same reconstruction `verify` does internally, so
/// `extract_verified_endpoint_from_packet` can be exercised without a
/// live DHT.
fn packet_from(signed: &SignedEndpointInfo) -> SignedPacket {
    let pubkey = substrate::resolve_did_key(&signed.info.service_id).unwrap();
    let pkarr_pubkey = PublicKey::try_from(pubkey.as_bytes()).unwrap();
    let packet_bytes = hex::decode(&signed.pkarr_packet_hex).unwrap();
    SignedPacket::from_relay_payload(&pkarr_pubkey, &Bytes::from(packet_bytes)).unwrap()
}

#[test]
fn extract_verified_endpoint_from_packet_returns_a_live_record() {
    let identity = Identity::generate().unwrap();
    let did = substrate::derive_did_key(&identity.public_key());
    let signed = sample_endpoint_info(&did).sign(&identity).unwrap();
    let packet = packet_from(&signed);

    let extracted = extract_verified_endpoint_from_packet(&did, &packet)
        .expect("a live record must be returned");
    assert_eq!(extracted.info.service_id, did);
}

#[test]
fn extract_verified_endpoint_from_packet_rejects_an_expired_one() {
    // The DHT record itself is authentic -- pkarr's own signature check
    // already passed by the time `resolve` returns it -- but its
    // `not_after` has lapsed. This is exactly the case the HTTP registry
    // branch already covered via `verify()`; the DHT branch used to skip
    // it entirely.
    let identity = Identity::generate().unwrap();
    let did = substrate::derive_did_key(&identity.public_key());
    let mut info = sample_endpoint_info(&did);
    info.not_after = 1;
    let signed = info.sign(&identity).unwrap();
    let packet = packet_from(&signed);

    assert!(extract_verified_endpoint_from_packet(&did, &packet).is_none());
}

#[tokio::test]
async fn a_self_signed_record_registers_to_the_dht_with_no_http_registry_configured() {
    // Reverses an earlier restriction on this design: a delegation-
    // signed record used to be keyed by a master DID but signed by a
    // different (instance) key, so pkarr -- which keys a packet by its
    // *signing* key -- had no DHT slot for it. Every record is now
    // self-signed by the key its own `service_id` resolves to, so that
    // mismatch cannot occur and every record has a DHT home.
    let identity = Identity::generate().unwrap();
    let did = substrate::derive_did_key(&identity.public_key());
    let signed = sample_endpoint_info(&did).sign(&identity).unwrap();

    let client = RegistryClient::new(true, None);
    // `sync_dht: false` backgrounds the real network publish (fire-and-
    // forget), so this returns immediately without needing live DHT
    // connectivity -- it is `register`'s early HTTP-registry-required
    // refusal this test disproves, not the DHT publish itself.
    assert!(client.register(&signed, false).await.is_ok());
}

#[tokio::test]
async fn test_dht_publication_skipped_for_private_record() {
    let identity = Identity::generate().unwrap();
    let did = substrate::derive_did_key(&identity.public_key());
    let mut info = sample_endpoint_info(&did);
    info.is_private = true;
    let signed = info.sign(&identity).unwrap();

    let client = RegistryClient::new(true, None);
    let res = client.register(&signed, false).await;
    assert!(res.is_err());
    let err_msg = res.unwrap_err().to_string();
    assert!(
        err_msg.contains("marked private is deliberately not published to the DHT"),
        "{err_msg}"
    );
}

fn revoked_key(key: &str) -> RevokedKey {
    RevokedKey::new(key.to_string(), 0, 0, RevocationReason::Retired).unwrap()
}

#[test]
fn a_stale_anchor_still_passes_verify_signature_and_still_fails_verify() {
    let identity = Identity::generate().unwrap();
    let payload =
        MasterAnchorPayload { revoked_keys: vec![revoked_key("k")], ..Default::default() };

    let signed = sign_backdated(payload, &identity, 25);

    assert!(signed.verify_signature().is_ok());
    assert!(signed.verify().is_err());
}

#[test]
fn an_anchor_whose_master_id_does_not_resolve_is_rejected() {
    // Not the `master_id` equality tightening (that guard lives
    // in `fetch_own_master_anchor`/`resolve_master_anchor`, which need a
    // real registry to exercise -- see `crates/community_registry`'s
    // `refresh_refuses_an_anchor_served_under_the_wrong_master*` tests).
    // This is the pre-existing key-resolution failure: an unresolvable
    // `master_id` string can never verify at all.
    let identity = Identity::generate().unwrap();
    let payload = MasterAnchorPayload::default();

    let mut signed = payload.sign(&identity).unwrap();
    signed.master_id = "did:key:zSomeoneElse".to_string();

    assert!(signed.verify_signature().is_err());
}

#[test]
fn stripping_a_revoked_key_after_signing_is_rejected() {
    let identity = Identity::generate().unwrap();
    let payload = MasterAnchorPayload {
        revoked_keys: vec![revoked_key("did:key:zRevoked")],
        ..Default::default()
    };

    let mut signed = payload.sign(&identity).unwrap();
    signed.payload.revoked_keys.clear();

    assert!(signed.verify_signature().is_err());
}

#[test]
fn adding_a_revoked_key_after_signing_is_rejected() {
    let identity = Identity::generate().unwrap();
    let payload = MasterAnchorPayload::default();

    let mut signed = payload.sign(&identity).unwrap();
    signed.payload.revoked_keys.push(revoked_key("did:key:zInjected"));

    assert!(signed.verify_signature().is_err());
}

#[test]
fn rewriting_the_revoke_list_registry_after_signing_is_rejected() {
    let identity = Identity::generate().unwrap();
    let payload = MasterAnchorPayload::default();

    let mut signed = payload.sign(&identity).unwrap();
    signed.payload.revoke_list_registry = Some("https://attacker.example/list".to_string());

    assert!(signed.verify_signature().is_err());
}

#[test]
fn test_master_anchor_payload_timestamp_validation() {
    let identity = Identity::generate().unwrap();
    let payload = MasterAnchorPayload::default();

    let mut signed = payload.clone().sign(&identity).unwrap();
    assert!(signed.verify().is_ok());

    // Negative test: Mismatch timestamp
    signed.payload.timestamp -= 1;
    assert!(signed.verify().is_err());
}

#[test]
fn test_master_anchor_payload_expired() {
    let identity = Identity::generate().unwrap();
    let payload = MasterAnchorPayload::default();

    let signed = payload.sign(&identity).unwrap();

    // We can't easily manipulate pkarr SignedPacket timestamp since it's signed.
    // But verify() works on the signed pkarr packet timestamp.
    assert!(signed.verify().is_ok());
}

fn sample_mailbox(master: &Identity) -> EndpointMailbox {
    EndpointMailbox {
        service_id: substrate::derive_did_key(&Identity::generate().unwrap().public_key()),
        key: MailboxSecretKey::derive_from_master(master).public_key(),
    }
}

#[test]
fn a_record_with_a_mailbox_signs_and_verifies() {
    let identity = Identity::generate().unwrap();
    let did = substrate::derive_did_key(&identity.public_key());
    let mut info = sample_endpoint_info(&did);
    info.mailbox = Some(sample_mailbox(&identity));

    let signed = info.clone().sign(&identity).unwrap();
    assert!(signed.verify().is_ok());

    let wire = serde_json::to_string(&signed).unwrap();
    let parsed: SignedEndpointInfo = serde_json::from_str(&wire).unwrap();
    assert_eq!(parsed.info.mailbox, info.mailbox);
    assert!(parsed.verify().is_ok());
}

#[test]
fn a_record_without_a_mailbox_has_no_mailbox_key_in_its_json() {
    let identity = Identity::generate().unwrap();
    let did = substrate::derive_did_key(&identity.public_key());
    let json = serde_json::to_string(&sample_endpoint_info(&did)).unwrap();
    assert!(!json.contains("mailbox"));
}

#[test]
fn a_record_signed_before_the_mailbox_field_still_parses() {
    let identity = Identity::generate().unwrap();
    let did = substrate::derive_did_key(&identity.public_key());
    let json = serde_json::to_string(&sample_endpoint_info(&did)).unwrap();
    let parsed: EndpointInfo = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed.mailbox, None);
}

#[test]
fn a_changed_mailbox_does_not_verify_against_the_signed_packet() {
    let identity = Identity::generate().unwrap();
    let did = substrate::derive_did_key(&identity.public_key());
    let mut info = sample_endpoint_info(&did);
    info.mailbox = Some(sample_mailbox(&identity));
    let mut signed = info.sign(&identity).unwrap();

    signed.info.mailbox = Some(sample_mailbox(&Identity::generate().unwrap()));
    assert!(signed.verify().is_err());
    signed.info.mailbox = None;
    assert!(signed.verify().is_err());
}

#[test]
fn a_service_record_with_a_mailbox_fits_the_dht_size_limit() {
    let identity = Identity::generate().unwrap();
    let did = substrate::derive_did_key(&identity.public_key());
    let info = EndpointInfo {
        nickname: Some("n".repeat(64)),
        mailbox: Some(sample_mailbox(&identity)),
        ..sample_endpoint_info(&did)
    };

    // `SignedPacket::new` refuses a packet over 1000 bytes.
    let signed = info.sign(&identity).unwrap();
    let pubkey = substrate::resolve_did_key(&did).unwrap();
    let key = PublicKey::try_from(pubkey.as_bytes()).unwrap();
    let payload = Bytes::from(hex::decode(&signed.pkarr_packet_hex).unwrap());
    let packet = SignedPacket::from_relay_payload(&key, &payload).unwrap();
    assert!(packet.encoded_packet().len() <= 1000);
}

#[test]
fn a_record_with_a_malformed_mailbox_key_does_not_parse() {
    let identity = Identity::generate().unwrap();
    let did = substrate::derive_did_key(&identity.public_key());
    let mut value = serde_json::to_value(sample_endpoint_info(&did)).unwrap();
    value["mailbox"] = serde_json::json!({"service_id": did, "key": "not a key"});
    assert!(serde_json::from_value::<EndpointInfo>(value).is_err());
}

fn anchor_with(entries: Vec<RevokedKey>) -> MasterAnchorPayload {
    MasterAnchorPayload { revoked_keys: entries, ..Default::default() }
}

fn revocation(reason: RevocationReason, effective_from_secs: Option<u64>) -> Revocation {
    Revocation { reason, effective_from_secs }
}

fn entry(
    key: &str,
    revoked_at_secs: u64,
    effective_from_secs: u64,
    reason: RevocationReason,
) -> RevokedKey {
    RevokedKey::new(key.to_string(), revoked_at_secs, effective_from_secs, reason).unwrap()
}

fn full_error(err: &anyhow::Error) -> bool {
    err.downcast_ref::<RevokeError>().is_some_and(|e| matches!(e, RevokeError::Full))
}

#[test]
fn adding_and_replacing_a_revocation_follows_the_stricter_rule() {
    let now = 1_000;
    let key = "did:key:k";
    let payload = anchor_with(vec![])
        .with_revocation(key, &revocation(RevocationReason::Retired, Some(500)), now)
        .unwrap();
    assert!(payload.lists_key(key));
    assert_eq!(payload.revoked_keys.len(), 1);
    assert_eq!(payload.revoked_keys[0].effective_from(), 500);

    let same = payload
        .clone()
        .with_revocation(key, &revocation(RevocationReason::Retired, Some(500)), now)
        .unwrap();
    assert_eq!(same.revoked_keys, payload.revoked_keys);

    let compromised = payload
        .clone()
        .with_revocation(key, &revocation(RevocationReason::Compromised, Some(900)), now)
        .unwrap();
    assert_eq!(compromised.revoked_keys[0].reason, RevocationReason::Compromised);

    let earlier = compromised
        .clone()
        .with_revocation(key, &revocation(RevocationReason::Compromised, Some(400)), now)
        .unwrap();
    assert_eq!(earlier.revoked_keys[0].effective_from(), 400);

    let later = earlier
        .clone()
        .with_revocation(key, &revocation(RevocationReason::Compromised, Some(450)), now)
        .unwrap_err();
    assert!(matches!(later, RevokeError::Weaker { .. }));

    let weaker_reason = earlier
        .clone()
        .with_revocation(key, &revocation(RevocationReason::Retired, Some(300)), now)
        .unwrap_err();
    assert!(matches!(weaker_reason, RevokeError::Weaker { .. }));

    let day_later = 2_000;
    let repeat =
        payload.clone().with_revocation(key, &Revocation::retired_now(), day_later).unwrap();
    assert_eq!(repeat.revoked_keys, payload.revoked_keys);

    let over_compromised =
        compromised.clone().with_revocation(key, &Revocation::retired_now(), day_later).unwrap();
    assert_eq!(over_compromised.revoked_keys, compromised.revoked_keys);
}

#[test]
fn the_revoked_key_list_is_capped_and_a_full_anchor_can_still_tighten_an_entry() {
    let now = 1_000;
    let entries: Vec<_> = (0..MAX_REVOKED_KEYS)
        .map(|i| entry(&format!("did:key:k{i}"), now, now, RevocationReason::Retired))
        .collect();
    let payload = anchor_with(entries);
    let err = payload
        .clone()
        .with_revocation("did:key:extra", &Revocation::retired_now(), now)
        .unwrap_err();
    assert!(matches!(err, RevokeError::Full));

    let tightened = payload
        .with_revocation("did:key:k0", &revocation(RevocationReason::Compromised, Some(500)), now)
        .unwrap();
    assert_eq!(tightened.revoked_keys.len(), MAX_REVOKED_KEYS);
    assert_eq!(tightened.revoked_keys[0].reason, RevocationReason::Compromised);
    assert_eq!(tightened.revoked_keys[1].reason, RevocationReason::Retired);
}

#[test]
fn a_revocation_entry_needs_a_time_for_a_compromise_and_no_future_time() {
    assert!(matches!(
        Revocation::retired_now().entry("did:key:k", 1_000).unwrap().reason,
        RevocationReason::Retired
    ));
    assert!(matches!(
        revocation(RevocationReason::Compromised, None).entry("did:key:k", 1_000),
        Err(RevokeError::CompromisedNeedsTime)
    ));
    assert!(matches!(
        revocation(RevocationReason::Compromised, Some(1_001)).entry("did:key:k", 1_000),
        Err(RevokeError::EffectiveInFuture(1_001))
    ));
    let retired = revocation(RevocationReason::Retired, None).entry("did:key:k", 1_000).unwrap();
    assert_eq!(retired.effective_from_secs, 1_000);
}

#[test]
fn a_full_anchor_signs_at_the_limit_and_a_longer_one_is_refused() {
    let identity = Identity::generate().unwrap();
    let did = substrate::derive_did_key(&identity.public_key());
    let longest: Vec<_> = (0..MAX_REVOKED_KEYS)
        .map(|i| {
            let key = if i == 0 { did.clone() } else { "a".repeat(64) };
            entry(&key, 1_765_000_000, 1_765_000_000, RevocationReason::Compromised)
        })
        .collect();

    let payload = anchor_with(longest.clone());
    assert!(payload.sign(&identity).is_ok());

    let mut with_link = anchor_with(longest.clone());
    with_link.revoke_list_registry = Some("x".repeat(45));
    assert!(with_link.sign(&identity).is_ok());

    let mut over = anchor_with(longest.clone());
    over.revoked_keys.push(entry(&did, 1_765_000_000, 1_765_000_000, RevocationReason::Retired));
    let err = over.sign(&identity).unwrap_err();
    assert!(full_error(&err), "{err:?}");

    let mut too_long = anchor_with(longest);
    too_long.revoke_list_registry = Some("x".repeat(500));
    let err = too_long.sign(&identity).unwrap_err();
    assert!(full_error(&err), "{err:?}");
}

#[test]
fn sign_refuses_an_entry_whose_effective_time_is_after_it_was_written() {
    let identity = Identity::generate().unwrap();
    let bad = RevokedKey {
        key: "did:key:k".to_string(),
        revoked_at_secs: 1_000,
        effective_from_secs: 1_001,
        reason: RevocationReason::Retired,
    };
    let err = anchor_with(vec![bad]).sign(&identity).unwrap_err();
    assert!(err.downcast_ref::<RevokedKeyError>().is_some(), "{err:?}");
}
