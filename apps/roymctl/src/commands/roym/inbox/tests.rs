//! Parser and request tests for the inbox subcommands.

use clap::{Parser, Subcommand};
use serde_json::json;

use super::{InboxCommands, inbox_call};

#[derive(Parser)]
struct Wrapper<T: Subcommand> {
    #[command(subcommand)]
    command: T,
}

fn parse(args: &[&str]) -> Result<InboxCommands, clap::Error> {
    let mut full = vec!["roymctl"];
    full.extend_from_slice(args);
    Wrapper::<InboxCommands>::try_parse_from(full).map(|w| w.command)
}

#[test]
fn parse_list_reads_after_and_limit() {
    let command = parse(&["list", "--after", "row_1", "--limit", "25"]).unwrap();
    match &command {
        InboxCommands::List { after, limit, .. } => {
            assert_eq!(after.as_deref(), Some("row_1"));
            assert_eq!(*limit, Some(25));
        }
        other => panic!("expected list, got {other:?}"),
    }
    assert_eq!(inbox_call(&command), ("inbox.list", json!({ "after": "row_1", "limit": 25 })));
}

#[test]
fn parse_mute_unmute_and_mutes() {
    let mute = parse(&["mute", "int_w"]).unwrap();
    assert_eq!(inbox_call(&mute), ("inbox.mute", json!({ "intent_id": "int_w" })));
    let unmute = parse(&["unmute", "int_w"]).unwrap();
    assert_eq!(inbox_call(&unmute), ("inbox.unmute", json!({ "intent_id": "int_w" })));
    let mutes = parse(&["mutes"]).unwrap();
    assert_eq!(inbox_call(&mutes), ("inbox.mutes", json!({})));
}

#[test]
fn parse_mark_seen_takes_one_or_more_ids() {
    let command = parse(&["mark-seen", "n1", "n2"]).unwrap();
    assert_eq!(inbox_call(&command), ("inbox.mark-seen", json!({ "ids": ["n1", "n2"] })));
    assert!(parse(&["mark-seen"]).is_err());
}

#[test]
fn list_without_paging_sends_an_empty_params_object() {
    let command = parse(&["list"]).unwrap();
    assert_eq!(inbox_call(&command), ("inbox.list", json!({})));
}
