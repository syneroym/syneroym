use sha2::{Digest, Sha256};

use super::*;
use crate::MailboxSecretKey;

const SEED: [u8; 32] = [0x42; 32];

#[test]
fn sealed_bytes_open_with_the_matching_key() {
    let public = public_key_from_seed(&SEED);
    let sealed = seal_to(&public, b"hello").unwrap();
    assert_eq!(sealed.len(), b"hello".len() + SEAL_OVERHEAD);
    assert_eq!(open_with(&SEED, &sealed).unwrap(), b"hello");
}

#[test]
fn sealed_bytes_do_not_open_with_another_key() {
    let sealed = seal_to(&public_key_from_seed(&SEED), b"hello").unwrap();
    assert_eq!(open_with(&[0x43; 32], &sealed), Err(CryptoError::Undecryptable));
}

#[test]
fn a_changed_byte_in_the_key_part_the_body_or_the_tag_fails() {
    let sealed = seal_to(&public_key_from_seed(&SEED), b"some longer plaintext").unwrap();
    for index in [0, 40, sealed.len() - 1] {
        let mut changed = sealed.clone();
        changed[index] ^= 0x01;
        assert_eq!(open_with(&SEED, &changed), Err(CryptoError::Undecryptable), "index {index}");
    }
}

#[test]
fn two_seals_of_the_same_plaintext_differ() {
    let public = public_key_from_seed(&SEED);
    assert_ne!(seal_to(&public, b"same").unwrap(), seal_to(&public, b"same").unwrap());
}

#[test]
fn input_shorter_than_the_overhead_is_refused() {
    for len in [0, 1, SEAL_OVERHEAD - 1] {
        assert_eq!(open_with(&SEED, &vec![0u8; len]), Err(CryptoError::TooShort));
    }
}

#[test]
fn a_stored_sealed_vector_still_opens() {
    // Made once with the final code. It fails if the suite, the `info` tag
    // or the key derivation changes: then no stored message would open.
    const SEALED_HEX: &str = "11bc081f023a2cc99ca2dfd0dd364c3fa07d522dc8a9960bd5c90c4ef6e34a5101ec118f5b260388fd825d1b74ecfe4b93b359be334c93684170bb48fb95ded39198ace23b87ed";
    let sealed = hex::decode(SEALED_HEX).unwrap();
    assert_eq!(open_with(&SEED, &sealed).unwrap(), b"syneroym mailbox vector");
}

#[test]
fn a_fixed_seed_gives_a_fixed_public_key() {
    // A change here would make every published mailbox key wrong.
    assert_eq!(
        hex::encode(public_key_from_seed(&SEED)),
        "ae3bf1cd87c2d2ed25af4a1a239eed04a990f00e7403e4c8065927de010fd17a"
    );
}

/// The seeded seal and the way `hpke` draws from the generator are part of
/// the deposit-proof format. A failure here after an `hpke` upgrade means the
/// new version may not be taken, or the old draw must be kept. Never update
/// these values to make the test pass.
#[test]
fn a_seeded_seal_has_a_fixed_known_answer() {
    const SEALED_HEX: &str = "cb59be0af3f23d45eb30222125e66262032ea4b10e062c16a30f39d080f6733f289c429c3551d57065ed4570bde79f4d47960517a977ca5754abbe383adcd99a425abfa87d74576e050ee8fc00ba17f1ba";
    const HASH_HEX: &str = "2249a81facf95ee3f591baf0f66afb8e31e36fd783c141c252adfb20fe5061ce";
    const ENC_HEX: &str = "cb59be0af3f23d45eb30222125e66262032ea4b10e062c16a30f39d080f6733f";

    let key = MailboxSecretKey::from_seed([9u8; 32]);
    let seed = SealSeed::from_bytes([7u8; 32]);
    let sealed =
        seal_to_seeded(key.public_key().as_bytes(), b"syneroym seeded seal known answer", &seed)
            .unwrap();
    assert_eq!(hex::encode(&sealed), SEALED_HEX);
    assert_eq!(hex::encode(Sha256::digest(&sealed)), HASH_HEX);
    assert_eq!(hex::encode(&sealed[..32]), ENC_HEX);
}

#[test]
fn the_same_seed_key_and_plaintext_seal_to_the_same_bytes() {
    let key = MailboxSecretKey::from_seed([9u8; 32]);
    let seed = SealSeed::from_bytes([7u8; 32]);
    let first = seal_to_seeded(key.public_key().as_bytes(), b"same plaintext", &seed).unwrap();
    let second = seal_to_seeded(key.public_key().as_bytes(), b"same plaintext", &seed).unwrap();
    assert_eq!(first, second);
}

#[test]
fn another_seed_gives_other_bytes_that_open_to_the_same_plaintext() {
    let key = MailboxSecretKey::from_seed([9u8; 32]);
    let first = seal_to_seeded(
        key.public_key().as_bytes(),
        b"same plaintext",
        &SealSeed::from_bytes([7u8; 32]),
    )
    .unwrap();
    let second = seal_to_seeded(
        key.public_key().as_bytes(),
        b"same plaintext",
        &SealSeed::from_bytes([8u8; 32]),
    )
    .unwrap();
    assert_ne!(first, second);
    assert_eq!(open_with(&key.to_seed(), &second).unwrap(), b"same plaintext");
}
