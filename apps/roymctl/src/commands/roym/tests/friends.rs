//! `serve --friend`, `find --hops` and what `find` prints about friend
//! exchanges.

use serde_json::json;

use super::parse_exchange;
use crate::commands::roym::{
    exchange::{ExchangeCommands, Friend, friend_settings},
    find,
};

const SERVE: [&str; 9] =
    ["serve", "--name", "Guild", "--rules-file", "rules.txt", "--support", "s", "--dispute", "d"];

fn parse_serve(extra: &[&str]) -> Result<(Vec<Friend>, bool, Option<u8>), clap::Error> {
    let args: Vec<&str> = SERVE.iter().chain(extra).copied().collect();
    match parse_exchange(&args)? {
        ExchangeCommands::Serve { friends, no_friends, max_hops, .. } => {
            Ok((friends, no_friends, max_hops))
        }
        other => panic!("unexpected command: {other:?}"),
    }
}

fn friend(address: &str, label: &str) -> Friend {
    Friend { address: address.to_string(), label: label.to_string() }
}

#[test]
fn serve_reads_friends_with_and_without_a_label() {
    let (friends, no_friends, max_hops) =
        parse_serve(&["--friend", "did:key:zB=Bob", "--friend", "did:key:zC", "--max-hops", "0"])
            .unwrap();
    assert_eq!(friends, [friend("did:key:zB", "Bob"), friend("did:key:zC", "")]);
    assert!(!no_friends);
    assert_eq!(max_hops, Some(0));
}

#[test]
fn serve_refuses_friends_with_no_friends_and_more_than_one_step() {
    assert!(parse_serve(&["--friend", "did:key:zB", "--no-friends"]).is_err());
    assert!(parse_serve(&["--max-hops", "2"]).is_err());
    assert!(parse_serve(&["--friend", "=Bob"]).is_err());
}

#[test]
fn serve_keeps_what_the_command_line_does_not_name() {
    let stored = json!({ "friends": [{ "address": "did:key:zB", "label": "Bob" }], "max_hops": 0 });
    let (friends, max_hops) = friend_settings(&stored, &[], false, None);
    assert_eq!(friends, stored["friends"]);
    assert_eq!(max_hops, json!(0));

    let (friends, max_hops) = friend_settings(&stored, &[friend("did:key:zC", "")], false, Some(1));
    assert_eq!(friends, json!([{ "address": "did:key:zC", "label": "" }]));
    assert_eq!(max_hops, json!(1));

    let (friends, max_hops) = friend_settings(&stored, &[], true, None);
    assert_eq!(friends, json!([]));
    assert_eq!(max_hops, json!(0));
}

#[test]
fn serve_with_nothing_stored_asks_friends_but_has_none() {
    let (friends, max_hops) = friend_settings(&json!(null), &[], false, None);
    assert_eq!(friends, json!([]));
    assert_eq!(max_hops, json!(1));
}

#[test]
fn find_reads_the_number_of_steps() {
    match parse_exchange(&["find", "--hops", "0"]).unwrap() {
        ExchangeCommands::Find { hops, .. } => assert_eq!(hops, Some(0)),
        other => panic!("unexpected command: {other:?}"),
    }
    assert!(parse_exchange(&["find", "--hops", "2"]).is_err());
}

#[test]
fn find_prints_each_friend_and_the_exchange_a_result_came_through() {
    let reply = json!({
        "outcomes": [{
            "source": "did:key:zAsked",
            "error": null,
            "friends": [
                { "address": "did:key:zB", "label": "Bob" },
                { "address": "did:key:zC", "label": "" },
                { "address": "did:key:zD", "label": "" },
                { "address": "did:key:zE", "label": "" },
            ],
            "parts": [
                { "source": "did:key:zB", "outcome": "ok", "truncated": true },
                { "source": "did:key:zC", "outcome": "rate-limited", "truncated": false },
                { "source": "did:key:zD", "outcome": "ok", "truncated": false },
            ],
        }],
        "hits": [{
            "intent_id": "int_1",
            "title": "Honey",
            "sources": [{ "source": "did:key:zB", "via": "did:key:zAsked" }],
        }],
        "refused": [],
    });
    let mut out = Vec::new();
    find::print_find_reply(&mut out, &reply).unwrap();
    let printed = String::from_utf8(out).unwrap();
    for line in [
        "source did:key:zAsked, friend Bob (did:key:zB): this exchange had more matches than it \
         would return",
        "source did:key:zAsked, friend did:key:zC: This exchange is busy. Try again later.",
        "source did:key:zAsked, friend did:key:zD: answered",
        "source did:key:zAsked, friend did:key:zE: not searched",
        "  source did:key:zB through did:key:zAsked: membership not checked",
    ] {
        assert!(printed.contains(line), "{line} is missing from:\n{printed}");
    }
}
