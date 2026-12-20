//! Parser tests for the want subcommands.

use clap::Parser;

use super::Wrapper;
use crate::commands::roym::TransactionCommands;

#[test]
fn parse_bids_reads_the_intent_id() {
    let wrapped = Wrapper::<TransactionCommands>::try_parse_from(["roymctl", "bids", "int_want"])
        .expect("bids parses");
    match wrapped.command {
        TransactionCommands::Bids(args) => assert_eq!(args.intent_id, "int_want"),
        other => panic!("unexpected command: {other:?}"),
    }
}

#[test]
fn parse_close_want_reads_the_intent_id() {
    let wrapped =
        Wrapper::<TransactionCommands>::try_parse_from(["roymctl", "close-want", "int_want"])
            .expect("close-want parses");
    match wrapped.command {
        TransactionCommands::CloseWant(args) => assert_eq!(args.intent_id, "int_want"),
        other => panic!("unexpected command: {other:?}"),
    }
}
