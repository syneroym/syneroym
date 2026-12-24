#![allow(clippy::cognitive_complexity)]

use clap::Parser;
use serde_json::json;

mod authorities;
mod friends;
mod wants;

use super::{exchange, *};
use crate::commands::roym::{
    exchange::ExchangeCommands,
    membership::{CredentialCommands, MemberCommands, MembershipCommands, RevocationCommands},
};

/// A minimal `Parser` wrapper so a bare `Subcommand` enum can be exercised
/// with `try_parse_from` the way clap tests any subcommand tree.
#[derive(Parser)]
struct Wrapper<T: clap::Subcommand> {
    #[command(subcommand)]
    command: T,
}

fn parse_exchange(args: &[&str]) -> Result<ExchangeCommands, clap::Error> {
    let mut full = vec!["roymctl"];
    full.extend_from_slice(args);
    Wrapper::<ExchangeCommands>::try_parse_from(full).map(|w| w.command)
}

fn parse_member(args: &[&str]) -> Result<MemberCommands, clap::Error> {
    let mut full = vec!["roymctl"];
    full.extend_from_slice(args);
    Wrapper::<MemberCommands>::try_parse_from(full).map(|w| w.command)
}

fn parse_membership(args: &[&str]) -> Result<MembershipCommands, clap::Error> {
    let mut full = vec!["roymctl"];
    full.extend_from_slice(args);
    Wrapper::<MembershipCommands>::try_parse_from(full).map(|w| w.command)
}

fn parse_revocation(args: &[&str]) -> Result<RevocationCommands, clap::Error> {
    let mut full = vec!["roymctl"];
    full.extend_from_slice(args);
    Wrapper::<RevocationCommands>::try_parse_from(full).map(|w| w.command)
}

fn parse_credential(args: &[&str]) -> Result<CredentialCommands, clap::Error> {
    let mut full = vec!["roymctl"];
    full.extend_from_slice(args);
    Wrapper::<CredentialCommands>::try_parse_from(full).map(|w| w.command)
}

fn parse_group(args: &[&str]) -> Result<GroupCommands, clap::Error> {
    let mut full = vec!["roymctl"];
    full.extend_from_slice(args);
    Wrapper::<GroupCommands>::try_parse_from(full).map(|w| w.command)
}

#[test]
fn parse_exchange_find() {
    let cmd = parse_exchange(&["find", "--category", "cycling", "--size", "10"]).unwrap();
    assert!(matches!(cmd, ExchangeCommands::Find { .. }));
    assert!(parse_exchange(&["find", "--category", "a", "--category", "b"]).is_err());
}

#[test]
fn parse_exchange_find_published_only_needs_for_want() {
    let cmd = parse_exchange(&["find", "--for-want", "int_w", "--published-only"]).unwrap();
    match cmd {
        ExchangeCommands::Find { for_want, published_only, .. } => {
            assert_eq!(for_want.as_deref(), Some("int_w"));
            assert!(published_only);
        }
        other => panic!("expected Find, got {other:?}"),
    }
    assert!(parse_exchange(&["find", "--published-only"]).is_err());
}

#[test]
fn parse_exchange_publications() {
    let cmd = parse_exchange(&["publications"]).unwrap();
    assert!(matches!(cmd, ExchangeCommands::Publications { .. }));
}

#[test]
fn parse_exchange_serve() {
    let cmd = parse_exchange(&[
        "serve",
        "--name",
        "Guild",
        "--rules-file",
        "rules.txt",
        "--category",
        "cycling",
        "--support",
        "a@b.c",
        "--dispute",
        "none",
    ])
    .unwrap();
    assert!(matches!(cmd, ExchangeCommands::Serve { open: false, .. }));
    let cmd = parse_exchange(&[
        "serve",
        "--name",
        "Guild",
        "--rules-file",
        "rules.txt",
        "--support",
        "a@b.c",
        "--dispute",
        "none",
        "--open",
    ])
    .unwrap();
    assert!(matches!(cmd, ExchangeCommands::Serve { open: true, .. }));
}

#[test]
fn parse_exchange_hide_and_unhide() {
    let cmd = parse_exchange(&["hide", "--intent-id", "int_1", "--rule", "r1", "--reason", "test"])
        .unwrap();
    assert!(matches!(cmd, ExchangeCommands::Hide { .. }));
    let cmd = parse_exchange(&["unhide", "--decision", "rec_1"]).unwrap();
    assert!(matches!(cmd, ExchangeCommands::Unhide { .. }));
}

#[test]
fn parse_membership_serve_and_status() {
    let cmd = parse_membership(&[
        "serve",
        "--name",
        "Guild",
        "--rules-file",
        "rules.txt",
        "--category",
        "cycling",
        "--support",
        "a@b.c",
        "--dispute",
        "none",
    ])
    .unwrap();
    assert!(matches!(cmd, MembershipCommands::Serve { .. }));
    let cmd = parse_membership(&["status", "--member", "did:key:zY"]).unwrap();
    assert!(matches!(cmd, MembershipCommands::Status { .. }));
    let cmd = parse_membership(&["credential", "list"]).unwrap();
    assert!(matches!(cmd, MembershipCommands::Credential { .. }));
    let cmd = parse_membership(&["revocation", "list"]).unwrap();
    assert!(matches!(cmd, MembershipCommands::Revocation { .. }));
    let cmd = parse_membership(&["member", "list"]).unwrap();
    assert!(matches!(cmd, MembershipCommands::Member { .. }));
}

#[test]
fn parse_exchange_add_refuses_issuer() {
    assert!(parse_exchange(&["add", "did:key:zDir", "--issuer", "did:key:zOwner"]).is_err());
    let cmd = parse_exchange(&["add", "did:key:zDir"]).unwrap();
    assert!(matches!(cmd, ExchangeCommands::Add { .. }));
}

#[test]
fn parse_exchange_status_takes_issuer() {
    let cmd =
        parse_exchange(&["status", "--issuer", "did:key:zDir", "--member", "did:key:zY"]).unwrap();
    assert!(matches!(cmd, ExchangeCommands::Status { .. }));
}

#[test]
fn parse_trust_commands() {
    let mut full = vec!["roymctl", "list"];
    let cmd = Wrapper::<TrustCommands>::try_parse_from(full.drain(..)).unwrap();
    assert!(matches!(cmd.command, TrustCommands::List { .. }));
    let cmd = Wrapper::<TrustCommands>::try_parse_from([
        "roymctl",
        "add",
        "did:key:zA",
        "--issuer",
        "did:key:zI",
    ])
    .unwrap();
    assert!(matches!(cmd.command, TrustCommands::Add { .. }));
    let cmd =
        Wrapper::<TrustCommands>::try_parse_from(["roymctl", "remove", "--issuer", "did:key:zI"])
            .unwrap();
    assert!(matches!(cmd.command, TrustCommands::Remove { .. }));
}

#[test]
fn parse_exchange_memberships() {
    let cmd = parse_exchange(&["memberships"]).unwrap();
    assert!(matches!(cmd, ExchangeCommands::Memberships { member: None, .. }));
    let cmd = parse_exchange(&["memberships", "--member", "did:key:zY"]).unwrap();
    assert!(matches!(cmd, ExchangeCommands::Memberships { member: Some(_), .. }));
}

#[test]
fn parse_member_add() {
    let cmd = parse_member(&["add", "did:key:zY", "--note", "hello"]).unwrap();
    match cmd {
        MemberCommands::Add { did, note, .. } => {
            assert_eq!(did, "did:key:zY");
            assert_eq!(note, "hello");
        }
        other => panic!("expected Add, got {other:?}"),
    }
}

#[test]
fn parse_member_suspend() {
    assert!(
        parse_member(&[
            "suspend",
            "--member",
            "did:key:zY",
            "--rule",
            "r",
            "--reason",
            "x",
            "--intent",
            "int_1"
        ])
        .is_err()
    );
    let cmd = parse_member(&[
        "suspend",
        "--member",
        "did:key:zY",
        "--rule",
        "no-shows",
        "--reason",
        "test",
        "--until-secs",
        "123",
    ])
    .unwrap();
    match cmd {
        MemberCommands::Suspend { member, rule, until_secs, .. } => {
            assert_eq!(member, "did:key:zY");
            assert_eq!(rule, "no-shows");
            assert_eq!(until_secs, Some(123));
        }
        other => panic!("expected Suspend, got {other:?}"),
    }
}

#[test]
fn parse_member_lift() {
    let cmd = parse_member(&["lift", "--decision", "rec_abc", "--reason", "resolved"]).unwrap();
    assert!(matches!(cmd, MemberCommands::Lift { .. }));
}

#[test]
fn parse_member_decisions() {
    let cmd = parse_member(&["decisions"]).unwrap();
    assert!(matches!(cmd, MemberCommands::Decisions { .. }));
}

#[test]
fn parse_credential_issue() {
    let cmd = parse_credential(&[
        "issue",
        "--member",
        "did:key:zY",
        "--category",
        "cycling",
        "--expires-days",
        "30",
    ])
    .unwrap();
    match cmd {
        CredentialCommands::Issue { member, category, expires_days, .. } => {
            assert_eq!(member, "did:key:zY");
            assert_eq!(category, vec!["cycling".to_string()]);
            assert_eq!(expires_days, 30);
        }
        other => panic!("expected Issue, got {other:?}"),
    }
}

#[test]
fn parse_credential_list() {
    let cmd = parse_credential(&["list"]).unwrap();
    assert!(matches!(cmd, CredentialCommands::List { member: None, .. }));
}

#[test]
fn parse_revocation_issue_and_list() {
    let cmd = parse_revocation(&["issue", "--credential", "rec_abc", "--reason", "gone"]).unwrap();
    assert!(matches!(cmd, RevocationCommands::Issue { .. }));
    let cmd = parse_revocation(&["list"]).unwrap();
    assert!(matches!(cmd, RevocationCommands::List { member: None, .. }));
}

fn svc(service_id: &str, interfaces: &[&str]) -> DeployedService {
    serde_json::from_value(json!({
        "service_id": service_id,
        "interfaces": interfaces,
        "endpoint_type": "wasm",
    }))
    .unwrap()
}

fn roym_svcs() -> Vec<DeployedService> {
    vec![
        svc("did:key:zWeb", &["syneroym-roym:web/api@0.1.0"]),
        svc("did:key:zProfile", &["syneroym-roym:profile/api@0.1.0"]),
        svc("did:key:zConv", &["syneroym-roym:conversation/api@0.1.0"]),
        svc("did:key:zOther", &["syneroym:http/incoming-handler@0.2.0"]),
    ]
}

#[test]
fn find_roym_service_matches_by_app_interface() {
    let svcs = roym_svcs();
    assert_eq!(find_roym_service(&svcs, "conversation").unwrap(), "did:key:zConv");
    assert_eq!(find_roym_service(&svcs, "web").unwrap(), "did:key:zWeb");
}

#[test]
fn find_roym_service_errors_when_absent() {
    let err = find_roym_service(&roym_svcs(), "exchange").unwrap_err().to_string();
    assert!(err.contains("no Roym 'exchange' service is deployed"), "{err}");
}

#[test]
fn find_roym_service_errors_when_ambiguous() {
    let svcs = vec![
        svc("did:key:zConvA", &["syneroym-roym:conversation/api@0.1.0"]),
        svc("did:key:zConvB", &["syneroym-roym:conversation/api@0.1.0"]),
    ];
    let err = find_roym_service(&svcs, "conversation").unwrap_err().to_string();
    assert!(err.contains("2 Roym 'conversation' services"), "{err}");
}

#[test]
fn parse_window_valid_and_invalid() {
    let v = parse_window("100,200").unwrap();
    assert_eq!(v["earliest_secs"], 100);
    assert_eq!(v["latest_secs"], 200);

    assert!(parse_window("200,100").is_err());
    assert!(parse_window("100").is_err());
    assert!(parse_window("100,200,300").is_err());
    assert!(parse_window("abc,200").is_err());
}

#[test]
fn parse_slot_window_valid_and_invalid() {
    let v = parse_slot_window("100..200").unwrap();
    assert_eq!(v["earliest_secs"], 100);
    assert_eq!(v["latest_secs"], 200);

    assert!(parse_slot_window("200..100").is_err());
    assert!(parse_slot_window("100").is_err());
    assert!(parse_slot_window("abc..200").is_err());
}

#[test]
fn parse_minor_units_handles_various_exponents() {
    assert_eq!(parse_minor_units("12.34", "USD", 2).unwrap(), 1234);
    assert_eq!(parse_minor_units("12.3", "USD", 2).unwrap(), 1230);
    assert_eq!(parse_minor_units("12", "USD", 2).unwrap(), 1200);
    assert_eq!(parse_minor_units("0.05", "USD", 2).unwrap(), 5);
    assert_eq!(parse_minor_units("0", "USD", 2).unwrap(), 0);
    assert!(parse_minor_units("12.345", "USD", 2).is_err());

    assert_eq!(parse_minor_units("1200", "JPY", 0).unwrap(), 1200);
    assert!(parse_minor_units("12.5", "JPY", 0).is_err());

    assert_eq!(parse_minor_units("12.5", "KWD", 3).unwrap(), 12500);
    assert_eq!(parse_minor_units("12.500", "KWD", 3).unwrap(), 12500);
    assert_eq!(parse_minor_units("12.123", "KWD", 3).unwrap(), 12123);
    assert!(parse_minor_units("12.1234", "KWD", 3).is_err());
}

#[test]
fn parse_group_create() {
    let cmd = parse_group(&["create"]).unwrap();
    assert!(matches!(cmd, GroupCommands::Create { name: None, .. }));

    let cmd = parse_group(&["create", "--name", "Community Garden"]).unwrap();
    match cmd {
        GroupCommands::Create { name: Some(n), .. } => assert_eq!(n, "Community Garden"),
        other => panic!("expected Create with name, got {other:?}"),
    }
}

#[test]
fn parse_group_rename() {
    let cmd = parse_group(&["rename", "--group", "conv:g1", "--name", "New Name"]).unwrap();
    match cmd {
        GroupCommands::Rename { group, name, .. } => {
            assert_eq!(group, "conv:g1");
            assert_eq!(name, "New Name");
        }
        other => panic!("expected Rename, got {other:?}"),
    }
}

#[test]
fn parse_group_add_and_mutual_exclusion() {
    let cmd = parse_group(&["add", "--group", "conv:g1", "--address", "did:key:zAddr"]).unwrap();
    assert!(matches!(cmd, GroupCommands::Add { address: Some(_), person_did: None, .. }));

    let cmd =
        parse_group(&["add", "--group", "conv:g1", "--person-did", "did:key:zPerson"]).unwrap();
    assert!(matches!(cmd, GroupCommands::Add { address: None, person_did: Some(_), .. }));

    let err = parse_group(&[
        "add",
        "--group",
        "conv:g1",
        "--address",
        "did:key:zAddr",
        "--person-did",
        "did:key:zPerson",
    ]);
    assert!(err.is_err(), "passing both address and person_did must fail parsing");
}

#[test]
fn parse_group_remove_and_mutual_exclusion() {
    let cmd = parse_group(&["remove", "--group", "conv:g1", "--address", "did:key:zAddr"]).unwrap();
    assert!(matches!(cmd, GroupCommands::Remove { address: Some(_), person_did: None, .. }));

    let cmd =
        parse_group(&["remove", "--group", "conv:g1", "--person-did", "did:key:zPerson"]).unwrap();
    assert!(matches!(cmd, GroupCommands::Remove { address: None, person_did: Some(_), .. }));

    let err = parse_group(&[
        "remove",
        "--group",
        "conv:g1",
        "--address",
        "did:key:zAddr",
        "--person-did",
        "did:key:zPerson",
    ]);
    assert!(err.is_err(), "passing both address and person_did must fail parsing");
}

#[test]
fn parse_group_list() {
    let cmd = parse_group(&["list"]).unwrap();
    assert!(matches!(cmd, GroupCommands::List { include_hidden: false, .. }));

    let cmd = parse_group(&["list", "--include-hidden"]).unwrap();
    assert!(matches!(cmd, GroupCommands::List { include_hidden: true, .. }));
}

#[test]
fn parse_group_info() {
    let cmd = parse_group(&["info", "--group", "conv:g1"]).unwrap();
    match cmd {
        GroupCommands::Info { group, .. } => assert_eq!(group, "conv:g1"),
        other => panic!("expected Info, got {other:?}"),
    }
}

#[test]
fn parse_group_send() {
    let cmd = parse_group(&["send", "--group", "conv:g1", "--body", "hello members"]).unwrap();
    match cmd {
        GroupCommands::Send { group, body, langs, .. } => {
            assert_eq!(group, "conv:g1");
            assert_eq!(body, "hello members");
            assert!(langs.is_empty());
        }
        other => panic!("expected Send, got {other:?}"),
    }
}

#[test]
fn parse_group_send_with_languages() {
    let cmd = parse_group(&[
        "send",
        "--group",
        "conv:g1",
        "--body",
        "hello members",
        "--lang",
        "hi",
        "--lang",
        "en",
    ])
    .unwrap();
    match cmd {
        GroupCommands::Send { group, body, langs, .. } => {
            assert_eq!(group, "conv:g1");
            assert_eq!(body, "hello members");
            assert_eq!(langs, vec!["hi", "en"]);
        }
        other => panic!("expected Send, got {other:?}"),
    }
}

#[test]
fn build_send_params_builds_correct_json_and_normalizes_tags() {
    let params_empty = group::build_send_params("conv:1", "text", &[]).unwrap();
    assert_eq!(params_empty, json!({ "conversation": "conv:1", "body": "text" }));

    let params_with_lang =
        group::build_send_params("conv:1", "text", &["HI-latn".to_string(), "en".to_string()])
            .unwrap();
    assert_eq!(
        params_with_lang,
        json!({
            "conversation": "conv:1",
            "body": "text",
            "languages": ["hi-Latn", "en"]
        })
    );

    let err = group::build_send_params("conv:1", "text", &["hi_IN".to_string()]).unwrap_err();
    assert!(err.to_string().contains("not a well-formed BCP 47 tag"));
}

#[test]
fn parse_group_history() {
    let cmd = parse_group(&["history", "--group", "conv:g1"]).unwrap();
    assert!(matches!(cmd, GroupCommands::History { limit: None, .. }));

    let cmd = parse_group(&["history", "--group", "conv:g1", "--limit", "50"]).unwrap();
    match cmd {
        GroupCommands::History { limit: Some(50), .. } => {}
        other => panic!("expected History with limit 50, got {other:?}"),
    }
}

#[test]
fn parse_group_sync_check_hide_unhide() {
    let cmd = parse_group(&["sync", "--group", "conv:g1"]).unwrap();
    assert!(matches!(cmd, GroupCommands::Sync { .. }));

    let cmd = parse_group(&["check", "--group", "conv:g1"]).unwrap();
    assert!(matches!(cmd, GroupCommands::Check { .. }));

    let cmd = parse_group(&["hide", "--group", "conv:g1"]).unwrap();
    assert!(matches!(cmd, GroupCommands::Hide { .. }));

    let cmd = parse_group(&["unhide", "--group", "conv:g1"]).unwrap();
    assert!(matches!(cmd, GroupCommands::Unhide { .. }));
}

fn parse_step(args: &[&str]) -> Result<StepCommands, clap::Error> {
    let mut full = vec!["roymctl"];
    full.extend_from_slice(args);
    Wrapper::<StepCommands>::try_parse_from(full).map(|w| w.command)
}

#[test]
fn step_add_reads_its_flags() {
    let cmd = parse_step(&[
        "add",
        "--agreement",
        "rec_1",
        "--commitment",
        "c1",
        "--type",
        "scheduling/started",
    ])
    .unwrap();
    let StepCommands::Add { agreement, commitment, step_type, data, .. } = cmd else {
        panic!("expected step add");
    };
    assert_eq!(agreement, "rec_1");
    assert_eq!(commitment, "c1");
    assert_eq!(step_type, "scheduling/started");
    assert_eq!(data, None);
}

#[test]
fn step_add_needs_agreement_commitment_and_type() {
    assert!(parse_step(&["add", "--commitment", "c1", "--type", "x/y"]).is_err());
    assert!(parse_step(&["add", "--agreement", "rec_1", "--type", "x/y"]).is_err());
    assert!(parse_step(&["add", "--agreement", "rec_1", "--commitment", "c1"]).is_err());
}

#[test]
fn step_list_needs_an_agreement() {
    assert!(parse_step(&["list"]).is_err());
    assert!(parse_step(&["list", "--agreement", "rec_1"]).is_ok());
}

#[test]
fn step_data_is_a_json_object_with_an_empty_default() {
    assert_eq!(parse_step_data(None).unwrap(), json!({}));
    assert_eq!(parse_step_data(Some(r#"{"note":"x"}"#)).unwrap(), json!({ "note": "x" }));
    assert!(parse_step_data(Some("[1]")).is_err());
    assert!(parse_step_data(Some("not json")).is_err());
}

fn parse_widget(args: &[&str]) -> Result<WidgetCommands, clap::Error> {
    let mut full = vec!["roymctl"];
    full.extend_from_slice(args);
    Wrapper::<WidgetCommands>::try_parse_from(full).map(|w| w.command)
}

#[test]
fn widget_poll_reads_its_flags() {
    let cmd = parse_widget(&[
        "poll",
        "--conversation",
        "conv_1",
        "--question",
        "Which day?",
        "--option",
        "Saturday",
        "--option",
        "Sunday",
        "--lang",
        "en",
    ])
    .unwrap();
    let WidgetCommands::Poll { conversation, question, options, langs, .. } = cmd else {
        panic!("expected widget poll");
    };
    assert_eq!(conversation, "conv_1");
    assert_eq!(question, "Which day?");
    assert_eq!(options, vec!["Saturday", "Sunday"]);
    assert_eq!(langs, vec!["en"]);
}

#[test]
fn widget_answer_reads_its_flags() {
    let cmd = parse_widget(&[
        "answer",
        "--conversation",
        "conv_1",
        "--widget",
        "w_1",
        "--data",
        r#"{"option":"o1"}"#,
        "--lang",
        "en",
    ])
    .unwrap();
    let WidgetCommands::Answer { conversation, widget_id, data, langs, .. } = cmd else {
        panic!("expected widget answer");
    };
    assert_eq!(conversation, "conv_1");
    assert_eq!(widget_id, "w_1");
    assert_eq!(data, r#"{"option":"o1"}"#);
    assert_eq!(langs, vec!["en"]);
}

#[test]
fn widget_list_reads_its_flags() {
    let cmd = parse_widget(&["list", "--conversation", "conv_1"]).unwrap();
    let WidgetCommands::List { conversation, .. } = cmd else {
        panic!("expected widget list");
    };
    assert_eq!(conversation, "conv_1");
}

#[test]
fn widget_data_validation() {
    assert_eq!(widget::parse_widget_data(r#"{"option":"o1"}"#).unwrap(), json!({ "option": "o1" }));
    assert!(widget::parse_widget_data("[1]").is_err());
    assert!(widget::parse_widget_data("not-json").is_err());
}

fn parse_agreement(args: &[&str]) -> Result<AgreementCommands, clap::Error> {
    let mut full = vec!["roymctl"];
    full.extend_from_slice(args);
    Wrapper::<AgreementCommands>::try_parse_from(full).map(|w| w.command)
}

fn parse_eventlog(args: &[&str]) -> Result<EventlogCommands, clap::Error> {
    let mut full = vec!["roymctl"];
    full.extend_from_slice(args);
    Wrapper::<EventlogCommands>::try_parse_from(full).map(|w| w.command)
}

fn parse_defaults(args: &[&str]) -> Result<DefaultsCommands, clap::Error> {
    let mut full = vec!["roymctl"];
    full.extend_from_slice(args);
    Wrapper::<DefaultsCommands>::try_parse_from(full).map(|w| w.command)
}

#[derive(Parser)]
struct StatementWrapper {
    #[command(flatten)]
    args: StatementArgs,
}

fn parse_statement(args: &[&str]) -> Result<StatementArgs, clap::Error> {
    let mut full = vec!["roymctl"];
    full.extend_from_slice(args);
    StatementWrapper::try_parse_from(full).map(|w| w.args)
}

#[test]
fn agreement_close_reads_its_flags() {
    let cmd = parse_agreement(&[
        "close",
        "--agreement",
        "rec_agr1",
        "--close-as",
        "giver",
        "--commitment",
        "c1",
        "--commitment",
        "c2",
    ])
    .unwrap();
    let AgreementCommands::Close { agreement, close_as, commitments, .. } = cmd else {
        panic!("expected agreement close");
    };
    assert_eq!(agreement, "rec_agr1");
    assert_eq!(close_as, "giver");
    assert_eq!(commitments, vec!["c1", "c2"]);
}

#[test]
fn eventlog_list_reads_its_flags() {
    let cmd = parse_eventlog(&["list", "--limit", "10", "--after-secs", "100", "--after-id", "e1"])
        .unwrap();
    let EventlogCommands::List { limit, after_secs, after_id, .. } = cmd else {
        panic!("expected eventlog list");
    };
    assert_eq!(limit, Some(10));
    assert_eq!(after_secs, Some(100));
    assert_eq!(after_id.as_deref(), Some("e1"));
}

#[test]
fn eventlog_rebuild_reads_its_flags() {
    let cmd = parse_eventlog(&["rebuild"]).unwrap();
    assert!(matches!(cmd, EventlogCommands::Rebuild { .. }));
}

#[test]
fn statement_reads_its_flags() {
    let args = parse_statement(&["--from", "2026-01-01", "--to", "2026-01-31"]).unwrap();
    assert_eq!(args.from, "2026-01-01");
    assert_eq!(args.to, "2026-01-31");
}

#[test]
fn defaults_get_reads_its_flags() {
    let cmd = parse_defaults(&["get"]).unwrap();
    assert!(matches!(cmd, DefaultsCommands::Get { .. }));
}

#[test]
fn defaults_set_reads_its_flags() {
    let cmd = parse_defaults(&[
        "set",
        "--cancellation",
        "canc terms",
        "--refund",
        "ref terms",
        "--dispute",
        "disp terms",
        "--lang",
        "en",
        "--quote-valid-hours",
        "24",
    ])
    .unwrap();
    let DefaultsCommands::Set { cancellation, refund, dispute, lang, quote_valid_hours, .. } = cmd
    else {
        panic!("expected defaults set");
    };
    assert_eq!(cancellation, "canc terms");
    assert_eq!(refund, "ref terms");
    assert_eq!(dispute, "disp terms");
    assert_eq!(lang, "en");
    assert_eq!(quote_valid_hours, 24);
}

#[test]
fn address_lines_name_both_ids_by_their_fixed_prefix() {
    let out = super::address::address_lines("did:key:zConv", "did:key:zShop", "hub.example.org");
    let conversation = out
        .lines()
        .find_map(|l| l.strip_prefix("conversation service id: "))
        .expect("the conversation id has its own prefix");
    assert_eq!(conversation, "did:key:zConv");
    let catalog = out
        .lines()
        .find_map(|l| l.strip_prefix("catalog service id (shop address): "))
        .expect("the catalog id has its own prefix");
    assert_eq!(catalog, "did:key:zShop");
    assert!(out.lines().any(|l| l.starts_with("Hub gateway host:")));
    assert!(out.contains("profile.set as `shop_address`"));
}

#[test]
fn exchange_serve_without_open_needs_authority_settings() {
    let err = exchange::exchange_policy_for_info(&json!(null), "Guild", &[]).unwrap_err();
    assert!(err.to_string().contains("no membership authority settings"), "{err}");
}
