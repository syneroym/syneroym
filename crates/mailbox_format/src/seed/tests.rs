use hpke::rand_core::TryRng;
use syneroym_identity::Identity;

use super::*;
use crate::{
    DepositId, OpenPolicy, SealError, Sender, crypto,
    message::seal_seeded_with,
    open, seal_seeded,
    test_support::{CERT_LIFE_SECS, Member, TTL_SECS, common_now, content, seal_between},
};

/// The HKDF expansion and the draw from it are part of the deposit-proof
/// format. A failure here after a dependency upgrade means the new version
/// may not be taken. Never update these values to make the test pass.
#[test]
fn the_seeded_generator_has_a_fixed_known_answer() {
    const FIRST_64_HEX: &str = "e4cfa2a43045029b15946755c2cf610d55b158b2b66ad86f4d68adba62e3da344718057f6583e880f1d3dde47a066e0dadb6b785d98c159fc29463b29df43bc7";
    let mut rng = SeedRng::new(&SealSeed::from_bytes([0u8; 32]));
    let mut out = [0u8; 64];
    rng.fill(&mut out);
    assert_eq!(hex::encode(out), FIRST_64_HEX);

    let mut rng = SeedRng::new(&SealSeed::from_bytes([0u8; 32]));
    assert_eq!(rng.try_next_u64().unwrap(), 11_169_566_101_055_131_620);
}

#[test]
fn a_plaintext_round_trips_through_its_text_form() {
    let plaintext = Plaintext::from_bytes(b"{\"interface\":\"conversation\"}".to_vec()).unwrap();
    let text = String::from(plaintext.clone());
    assert!(!text.contains('='), "base64url has no padding");
    assert!(!text.contains('+') && !text.contains('/'), "base64url alphabet");
    assert_eq!(Plaintext::try_from(text).unwrap(), plaintext);
}

#[test]
fn the_largest_plaintext_parses_and_one_byte_more_is_refused() {
    let max = Plaintext::from_bytes(vec![7u8; MAX_PLAINTEXT_BYTES]).unwrap();
    let text = String::from(max);
    assert_eq!(Plaintext::try_from(text).unwrap().len(), MAX_PLAINTEXT_BYTES);

    assert!(matches!(
        Plaintext::from_bytes(vec![7u8; MAX_PLAINTEXT_BYTES + 1]),
        Err(PlaintextParseError::TooLarge { .. })
    ));
    let too_long = URL_SAFE_NO_PAD.encode(vec![7u8; MAX_PLAINTEXT_BYTES + 1]);
    assert!(matches!(Plaintext::try_from(too_long), Err(PlaintextParseError::TooLarge { .. })));
}

#[test]
fn a_text_over_the_length_limit_is_refused_before_decoding() {
    let max_text = MAX_PLAINTEXT_BYTES.div_ceil(3) * 4;
    let too_long = "A".repeat(max_text + 1);
    assert!(matches!(Plaintext::try_from(too_long), Err(PlaintextParseError::TooLarge { .. })));

    // The length check runs before decoding, so invalid base64url of the same
    // length gives `TooLarge`, not `NotBase64`.
    let mut invalid = "A".repeat(max_text);
    invalid.push('!');
    assert!(matches!(Plaintext::try_from(invalid), Err(PlaintextParseError::TooLarge { .. })));
}

#[test]
fn non_base64url_text_is_refused() {
    assert_eq!(
        Plaintext::try_from("not base64url!".to_string()),
        Err(PlaintextParseError::NotBase64)
    );
    assert_eq!(Plaintext::try_from("abcd=".to_string()), Err(PlaintextParseError::NotBase64));
}

#[test]
fn debug_shows_the_length_only() {
    let plaintext = Plaintext::from_bytes(b"a secret message".to_vec()).unwrap();
    assert_eq!(format!("{plaintext:?}"), "Plaintext(16 bytes)");
}

#[test]
fn a_sealed_messages_plaintext_parses() {
    let (sender, receiver) = (Member::new(CERT_LIFE_SECS), Member::new(CERT_LIFE_SECS));
    let (sealed, _) = seal_between(&sender, &receiver);
    let bytes =
        crypto::open_with(receiver.mailbox.seed(), sealed.deposit.sealed.as_slice()).unwrap();
    let plaintext = Plaintext::from_bytes(bytes).unwrap();
    assert!(!plaintext.is_empty());
    assert_eq!(String::from(plaintext.clone()).parse::<Plaintext>().unwrap(), plaintext);
}

#[test]
fn a_seal_seed_round_trips_and_takes_exactly_32_bytes() {
    let seed = SealSeed::from_bytes([7u8; 32]);
    let text = String::from(seed.clone());
    assert!(!text.contains('='), "base64url has no padding");
    assert_eq!(text.parse::<SealSeed>().unwrap(), seed);

    for bytes in [31usize, 33] {
        let text = URL_SAFE_NO_PAD.encode(vec![7u8; bytes]);
        assert_eq!(text.parse::<SealSeed>(), Err(SealSeedParseError::WrongLength(bytes)));
    }
    assert_eq!("not base64url!".parse::<SealSeed>(), Err(SealSeedParseError::NotBase64));
}

#[test]
fn a_seal_seed_never_shows_its_bytes_in_debug() {
    let seed = SealSeed::from_bytes([0xab; 32]);
    assert_eq!(format!("{seed:?}"), "SealSeed(..)");
}

#[test]
fn a_seeded_seal_opens_and_reseals_to_the_same_bytes() {
    let (sender, receiver) = (Member::new(CERT_LIFE_SECS), Member::new(CERT_LIFE_SECS));
    let now = common_now(&[&sender, &receiver]);
    let destination = receiver.service_id();
    let content = content();
    let seeded =
        seal_seeded(&content, receiver.recipient(&destination), sender.sender(), TTL_SECS, now)
            .unwrap();

    let opened = open(
        &receiver.mailbox,
        &destination,
        &seeded.sealed.deposit.deposit_id,
        &seeded.sealed.deposit.sealed,
        OpenPolicy::default(),
        now,
    )
    .unwrap();
    assert_eq!(opened.content, content);

    let resealed = crypto::seal_to_seeded(
        receiver.mailbox_public.as_bytes(),
        seeded.plaintext.as_slice(),
        &seeded.seal_seed,
    )
    .unwrap();
    assert_eq!(resealed, seeded.sealed.deposit.sealed.as_slice());
}

#[test]
fn a_fixed_seed_seal_opens() {
    let (sender, receiver) = (Member::new(CERT_LIFE_SECS), Member::new(CERT_LIFE_SECS));
    let now = common_now(&[&sender, &receiver]);
    let destination = receiver.service_id();
    let seed = SealSeed::from_bytes([3u8; 32]);
    let seeded = seal_seeded_with(
        &content(),
        receiver.recipient(&destination),
        sender.sender(),
        DepositId::random().unwrap(),
        seed.clone(),
        TTL_SECS,
        now,
    )
    .unwrap();
    assert_eq!(seeded.seal_seed, seed);
    let opened = open(
        &receiver.mailbox,
        &destination,
        &seeded.sealed.deposit.deposit_id,
        &seeded.sealed.deposit.sealed,
        OpenPolicy::default(),
        now,
    )
    .unwrap();
    assert_eq!(opened.content, content());
}

#[test]
fn a_seeded_seal_runs_the_same_sender_side_checks() {
    let (sender, receiver) = (Member::new(CERT_LIFE_SECS), Member::new(CERT_LIFE_SECS));
    let now = common_now(&[&sender, &receiver]);
    let destination = receiver.service_id();
    let zero = seal_seeded(&content(), receiver.recipient(&destination), sender.sender(), 0, now);
    assert_eq!(zero.unwrap_err(), SealError::ZeroTtl);

    let other = Identity::generate().unwrap();
    let wrong = Sender { instance: &other, certificate: &sender.cert };
    let result = seal_seeded(&content(), receiver.recipient(&destination), wrong, TTL_SECS, now);
    assert_eq!(result.unwrap_err(), SealError::SignerMismatch);

    let expired = sender.cert.expires_at_secs;
    let result = seal_seeded(
        &content(),
        receiver.recipient(&destination),
        sender.sender(),
        TTL_SECS,
        expired,
    );
    assert!(matches!(result, Err(SealError::BadCertificate(_))));
}
