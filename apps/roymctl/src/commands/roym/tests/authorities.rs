use serde_json::json;

use super::{parse_exchange, parse_membership};
use crate::commands::roym::{
    exchange::{self, ExchangeCommands, RemoteAuthority},
    membership::{MembershipCommands, ReaderCommands},
};

const SERVE: [&str; 11] = [
    "serve",
    "--name",
    "Guild",
    "--rules-file",
    "rules.txt",
    "--support",
    "help@example.org",
    "--dispute",
    "talk first",
    "--category",
    "cooking",
];

fn serve_args<'a>(extra: &[&'a str]) -> Vec<&'a str> {
    let mut args = SERVE.to_vec();
    args.extend_from_slice(extra);
    args
}

fn remote(address: &str, issuer: &str) -> RemoteAuthority {
    RemoteAuthority { address: address.to_owned(), issuer_did: issuer.to_owned() }
}

fn own_info() -> serde_json::Value {
    json!({ "name": "Own Guild", "address": "did:key:zOwnAddr", "issuer_did": "did:key:zOwn" })
}

#[test]
fn serve_collects_each_authority_pair() {
    let cmd = parse_exchange(&serve_args(&[
        "--authority",
        "did:key:zA=did:key:zIssuerA",
        "--authority",
        "did:key:zB=did:key:zIssuerB",
    ]))
    .unwrap();
    let ExchangeCommands::Serve { authorities, open, .. } = cmd else {
        panic!("expected serve");
    };
    assert!(!open);
    assert_eq!(
        authorities,
        vec![remote("did:key:zA", "did:key:zIssuerA"), remote("did:key:zB", "did:key:zIssuerB")]
    );
}

#[test]
fn a_malformed_authority_pair_is_refused() {
    for bad in ["did:key:zA", "=did:key:zIssuer", "did:key:zA=", " = "] {
        assert!(
            parse_exchange(&serve_args(&["--authority", bad])).is_err(),
            "`{bad}` should be refused"
        );
    }
}

#[test]
fn the_own_authority_comes_first_when_the_node_has_settings() {
    let remotes =
        [remote("did:key:zA", "did:key:zIssuerA"), remote("did:key:zB", "did:key:zIssuerB")];
    let policy = exchange::exchange_policy_for_info(&own_info(), "Guild", &remotes).unwrap();
    assert_eq!(
        policy,
        json!({
            "mode": "members",
            "authorities": [
                { "address": "did:key:zOwnAddr", "issuer_did": "did:key:zOwn", "label": "Own Guild" },
                { "address": "did:key:zA", "issuer_did": "did:key:zIssuerA", "label": "did:key:zA" },
                { "address": "did:key:zB", "issuer_did": "did:key:zIssuerB", "label": "did:key:zB" },
            ],
        })
    );
}

#[test]
fn listed_authorities_alone_make_a_members_policy_when_there_are_no_own_settings() {
    let remotes = [remote("did:key:zA", "did:key:zIssuerA")];
    let policy = exchange::exchange_policy_for_info(&json!(null), "Guild", &remotes).unwrap();
    assert_eq!(policy["mode"], "members");
    assert_eq!(
        policy["authorities"],
        json!([{ "address": "did:key:zA", "issuer_did": "did:key:zIssuerA", "label": "did:key:zA" }])
    );
}

#[test]
fn serve_with_no_own_settings_and_no_authority_is_refused() {
    let err = exchange::exchange_policy_for_info(&json!(null), "Guild", &[]).unwrap_err();
    assert!(err.to_string().contains("--authority"), "{err}");
}

#[test]
fn authorities_and_reader_commands_parse() {
    assert!(matches!(
        parse_exchange(&["authorities"]).unwrap(),
        ExchangeCommands::Authorities { .. }
    ));
    let MembershipCommands::Reader { command } = parse_membership(&["reader", "list"]).unwrap()
    else {
        panic!("expected reader");
    };
    assert!(matches!(command, ReaderCommands::List { .. }));

    let MembershipCommands::Reader { command } =
        parse_membership(&["reader", "add", "--address", "did:key:zEx", "--label", "River"])
            .unwrap()
    else {
        panic!("expected reader");
    };
    let ReaderCommands::Add { address, label, .. } = command else {
        panic!("expected add");
    };
    assert_eq!((address.as_str(), label.as_str()), ("did:key:zEx", "River"));

    let MembershipCommands::Reader { command } =
        parse_membership(&["reader", "remove", "--address", "did:key:zEx"]).unwrap()
    else {
        panic!("expected reader");
    };
    assert!(matches!(command, ReaderCommands::Remove { .. }));
    assert!(parse_membership(&["reader", "add"]).is_err());
}
