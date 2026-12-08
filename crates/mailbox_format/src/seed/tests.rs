use super::*;
use crate::{
    crypto,
    test_support::{CERT_LIFE_SECS, Member, seal_between},
};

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
