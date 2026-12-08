//! `identity revoke-key`'s reason and effective time: the flags it offers,
//! the error it gives for a compromised key with no time, and the two time
//! forms the helper accepts.

use std::error::Error;

use assert_cmd::Command;
use predicates::str::contains;
use roymctl::commands::identity::{ReasonArg, revocation_from_args};
use syneroym_core::dht_registry::RevocationReason;

#[test]
fn the_help_lists_the_reason_and_effective_time() -> Result<(), Box<dyn Error>> {
    let mut cmd = Command::cargo_bin("roymctl")?;
    cmd.arg("identity")
        .arg("revoke-key")
        .arg("--help")
        .assert()
        .success()
        .stdout(contains("--reason"))
        .stdout(contains("--effective-from"));
    Ok(())
}

#[test]
fn a_compromised_key_without_a_time_stops_before_reading_the_key() -> Result<(), Box<dyn Error>> {
    let mut cmd = Command::cargo_bin("roymctl")?;
    cmd.arg("identity")
        .arg("revoke-key")
        .arg("--master")
        .arg("no-such-identity")
        .arg("--key")
        .arg("not-a-did-key")
        .arg("--reason")
        .arg("compromised")
        .arg("--registry-url")
        .arg("http://registry.invalid")
        .assert()
        .failure()
        .stderr(contains("needs --effective-from"));
    Ok(())
}

#[test]
fn both_time_forms_parse() -> Result<(), Box<dyn Error>> {
    let unix = revocation_from_args(ReasonArg::Retired, Some("1765000000"))?;
    assert_eq!(unix.reason, RevocationReason::Retired);
    assert_eq!(unix.effective_from_secs, Some(1_765_000_000));

    let rfc3339 = revocation_from_args(ReasonArg::Compromised, Some("2026-12-01T09:00:00Z"))?;
    assert_eq!(rfc3339.reason, RevocationReason::Compromised);
    assert_eq!(rfc3339.effective_from_secs, Some(1_796_115_600));

    assert!(revocation_from_args(ReasonArg::Retired, Some("tomorrow")).is_err());
    assert!(revocation_from_args(ReasonArg::Compromised, None).is_err());
    Ok(())
}
