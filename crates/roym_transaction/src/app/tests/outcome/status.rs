//! What the owner reads about its own records of one deal: the state of each,
//! the version the exchange holds, and what a record made now may list.

use std::collections::BTreeSet;

use serde_json::Value;
use syneroym_roym_core::{
    deal::{
        CommitmentKind, LocalText,
        transition::{CommitmentState, TRACK_WINDOW_SECS},
    },
    lang::LangTag,
    method::exchange::reputation::SendState,
    record::Envelope,
    reputation::{
        records::Target,
        windows::{OPINION_CAP_SECS, OPINION_WRITE_SECS},
    },
    signing::{CERTIFICATE_ID, CERTIFICATES, StoredCertificate},
    testing::deal::record_id_of,
    transaction::DealRole,
};

use super::{
    DONE, Rig, code_of,
    eeps::{ISSUE, answer_demand_calls, rig_with_issue},
};
use crate::app::{
    AGREEMENT_PROGRESS, OUTCOMES,
    decide::{SnapshotRow, snapshot_id},
    get_row,
    outcome_ops::{
        self, OpinionPart, OutcomeStatusInput, OutcomeStatusOutput, WriteOpinionInput,
        state::{self, OutcomeKind, OutcomeRow, OutcomeState, row_id},
    },
    put_row,
};

const OTHER_SIDE_GIVES: [(DealRole, CommitmentKind); 1] = [(DealRole::QuoteAuthor, DONE)];

async fn rig() -> Rig {
    Rig::new(DealRole::Counterparty, &OTHER_SIDE_GIVES).await
}

async fn read(rig: &Rig) -> Result<OutcomeStatusOutput, String> {
    let input = OutcomeStatusInput { agreement: rig.deal.agreement.clone() };
    outcome_ops::outcome(&rig.fix.host, input).await.map_err(|r| code_of(&r))
}

async fn drive(rig: &Rig) {
    let mut warnings = Vec::new();
    state::sync(&rig.fix.host, &mut warnings).await;
    assert_eq!(warnings, Vec::<String>::new());
}

async fn stored(rig: &Rig) -> Vec<Option<OutcomeRow>> {
    let mut rows = Vec::new();
    for kind in [OutcomeKind::Evidence, OutcomeKind::Response, OutcomeKind::Withdrawal] {
        let id = row_id(&rig.deal.agreement, kind);
        rows.push(get_row(&rig.fix.host, OUTCOMES, &id).await.unwrap());
    }
    rows
}

#[tokio::test]
async fn a_deal_with_no_record_has_no_rows_and_names_the_other_party() {
    let rig = rig().await;
    rig.claim(0).await;

    let out = read(&rig).await.unwrap();

    assert!(out.records.is_empty());
    assert_eq!(out.home_exchange, Some(rig.deal.home_exchange.clone()));
    assert_eq!(out.other_did, rig.other_did());
    assert_eq!(out.may_list, ["c1"]);
    assert_eq!(out.refused, None);
    assert!(rig.sent.lock().unwrap().is_empty(), "a read sends nothing");
}

#[tokio::test]
async fn each_state_of_a_record_is_shown_with_its_code() {
    let rig = rig().await;
    *rig.exchange_down.lock().unwrap() = true;
    let out = rig.publish(&[]).await.unwrap();
    let row = read(&rig).await.unwrap().records[0].clone();
    assert_eq!(row.kind, OutcomeKind::Evidence);
    assert_eq!(row.state, OutcomeState::NotQueued);
    assert_eq!(row.record_id, out.record_id);
    assert_eq!(row.published_record_id, None);

    *rig.exchange_down.lock().unwrap() = false;
    drive(&rig).await;
    assert_eq!(read(&rig).await.unwrap().records[0].state, OutcomeState::Waiting);

    rig.answer_about(&out.record_id, |send| {
        send.state = SendState::Stopped;
        send.code = Some("members-only".to_string());
    });
    drive(&rig).await;
    let row = read(&rig).await.unwrap().records[0].clone();
    assert_eq!(row.state, OutcomeState::Stopped);
    assert_eq!(row.code.as_deref(), Some("members-only"));
}

#[tokio::test]
async fn an_accepted_record_and_a_waiting_withdrawal_stand_side_by_side() {
    let rig = rig().await;
    let evidence = rig.publish(&[]).await.unwrap();
    rig.answer_about(&evidence.record_id, |send| send.state = SendState::Accepted);
    drive(&rig).await;
    let withdrawal = rig.withdraw(Target::Evidence).await.unwrap();

    let out = read(&rig).await.unwrap();

    let held: Vec<_> = out.records.iter().map(|r| (r.kind, r.state)).collect();
    assert_eq!(
        held,
        [
            (OutcomeKind::Evidence, OutcomeState::Accepted),
            (OutcomeKind::Withdrawal, OutcomeState::Waiting),
        ]
    );
    assert_eq!(out.records[0].published_record_id, Some(evidence.record_id));
    assert_eq!(out.records[1].record_id, withdrawal.record_id);
}

#[tokio::test]
async fn the_answer_holds_no_signed_text() {
    let rig = rig().await;
    rig.publish(&[]).await.unwrap();

    let answer = serde_json::to_value(read(&rig).await.unwrap()).unwrap();

    let keys: BTreeSet<&str> =
        answer["records"][0].as_object().unwrap().keys().map(String::as_str).collect();
    let expected = [
        "kind",
        "state",
        "record_id",
        "code",
        "published_record_id",
        "already_withdrawn",
        "updated_at_secs",
    ];
    assert_eq!(keys, expected.into_iter().collect());
    let text: Value = serde_json::from_str(&rig.last_sent()).unwrap();
    let signature = text["signature"].as_str().expect("an envelope is signed");
    assert!(!answer.to_string().contains(signature));
}

#[tokio::test]
async fn a_deal_that_is_not_formed_is_refused() {
    let rig = rig().await;
    let input = OutcomeStatusInput { agreement: "none".to_string() };
    let refused = outcome_ops::outcome(&rig.fix.host, input).await.unwrap_err();
    assert_eq!(code_of(&refused), "deal-not-formed");
}

#[tokio::test]
async fn a_deal_with_no_exchange_has_an_opinion_part_and_nothing_to_publish() {
    let rig = Rig::at(DealRole::Counterparty, &OTHER_SIDE_GIVES, false).await;
    write_opinion(&rig).await;

    let out = read(&rig).await.unwrap();

    assert_eq!(out.home_exchange, None);
    assert!(out.may_list.is_empty());
    assert_eq!(out.refused.as_deref(), Some("no-home-exchange"));
    assert_eq!(out.records[0].state, OutcomeState::Kept);
    assert_eq!(out.opinion.words.expect("the kept words").rating, Some(2));
    assert_eq!(out.opinion.refused, None);
}

#[tokio::test]
async fn the_time_to_write_is_counted_from_the_report_that_the_work_ended() {
    let rig = rig().await;
    rig.claim(0).await;
    assert_eq!(read(&rig).await.unwrap().opinion.first_write_until_secs, None);
    rig.snapshot().await;
    let key = snapshot_id(&rig.deal.agreement, 1);
    let held: SnapshotRow =
        get_row(&rig.fix.host, AGREEMENT_PROGRESS, &key).await.unwrap().expect("a report");
    let ended = Envelope::from_json(&held.envelope).unwrap().issued_at_secs;

    let until = read(&rig).await.unwrap().opinion.first_write_until_secs;

    assert_eq!(until, Some(ended + OPINION_WRITE_SECS));
}

/// The later of the signing times of the two receipt halves.
fn formed_at(rig: &Rig) -> u64 {
    let halves = [DealRole::QuoteAuthor, DealRole::Counterparty];
    let signed_at = |role| Envelope::from_json(&rig.deal.half(role)).unwrap().issued_at_secs;
    halves.into_iter().map(signed_at).max().unwrap()
}

async fn opinion_at(rig: &Rig, now: u64) -> OpinionPart {
    let input = OutcomeStatusInput { agreement: rig.deal.agreement.clone() };
    outcome_ops::outcome_at(&rig.fix.host, input, now).await.expect("a read").opinion
}

#[tokio::test]
async fn no_first_opinion_is_taken_from_the_latest_time_on() {
    let rig = rig().await;
    let cap = formed_at(&rig) + OPINION_CAP_SECS;

    assert_eq!(opinion_at(&rig, cap - 1).await.refused, None);
    assert_eq!(opinion_at(&rig, cap).await.refused.as_deref(), Some("window-closed"));
}

#[tokio::test]
async fn a_deal_with_no_exchange_has_no_time_to_write() {
    let rig = Rig::at(DealRole::Counterparty, &OTHER_SIDE_GIVES, false).await;
    rig.snapshot().await;
    let late = formed_at(&rig) + OPINION_CAP_SECS + 3_600;

    let opinion = opinion_at(&rig, late).await;

    assert_eq!((opinion.first_write_until_secs, opinion.refused), (None, None));
}

#[tokio::test]
async fn a_final_proof_that_is_only_watched_for_is_not_listed() {
    let rig = rig().await;
    let agreement = rig.deal.agreement.clone();
    let row = OutcomeRow {
        agreement: agreement.clone(),
        kind: OutcomeKind::FinalProof,
        record_id: String::new(),
        home_exchange: Some(rig.deal.home_exchange.clone()),
        state: OutcomeState::Watching,
        code: None,
        envelope: None,
        stored_record_id: None,
        receipt: None,
        issuer_did: None,
        already_withdrawn: false,
        latest_record_id: None,
        updated_at_secs: 1,
        words: None,
        new_words: None,
    };
    let key = row_id(&agreement, OutcomeKind::FinalProof);
    put_row(&rig.fix.host, OUTCOMES, &key, &row).await.unwrap();

    assert!(read(&rig).await.unwrap().records.is_empty());
}

async fn write_opinion(rig: &Rig) {
    let input = WriteOpinionInput {
        agreement: rig.deal.agreement.clone(),
        rating: Some(2),
        text: LocalText::plain(LangTag::parse("en").unwrap(), "Fine."),
        step: None,
    };
    outcome_ops::write_opinion(&rig.fix.host, input).await.unwrap();
}

#[tokio::test]
async fn a_read_changes_no_row() {
    let rig = rig().await;
    rig.publish(&[]).await.unwrap();
    let before = stored(&rig).await;
    rig.fix.host.set_now(rig.fix.host.now() + 100);

    read(&rig).await.unwrap();

    assert_eq!(stored(&rig).await, before);
    assert_eq!(rig.sent.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn a_replacement_still_names_the_version_that_the_exchange_holds() {
    let rig = rig().await;
    let first = rig.publish(&[]).await.unwrap();
    rig.answer_about(&first.record_id, |send| send.state = SendState::Accepted);
    drive(&rig).await;
    // A new signature time makes a new record.
    rig.fix.host.set_now(rig.fix.host.now() + 1);
    let second = rig.publish(&[]).await.unwrap();

    let waiting = read(&rig).await.unwrap().records[0].clone();
    assert_eq!(waiting.record_id, second.record_id);
    assert_eq!(waiting.published_record_id.as_deref(), Some(first.record_id.as_str()));

    rig.answer_about(&second.record_id, |send| {
        send.state = SendState::Stopped;
        send.code = Some("members-only".to_string());
    });
    drive(&rig).await;
    let stopped = read(&rig).await.unwrap().records[0].clone();
    assert_eq!(stopped.published_record_id, Some(first.record_id));
}

#[tokio::test]
async fn after_not_latest_the_named_version_is_the_published_one() {
    let rig = rig().await;
    let first = rig.publish(&[]).await.unwrap();
    let held_there = record_id_of(&rig.deal.quote);
    let named = held_there.clone();
    rig.answer_about(&first.record_id, |send| {
        send.state = SendState::Stopped;
        send.code = Some("not-latest".to_string());
        send.stored_record_id = Some(named);
    });
    drive(&rig).await;

    let row = read(&rig).await.unwrap().records[0].clone();

    assert_eq!(row.published_record_id, Some(held_there));
}

#[tokio::test]
async fn the_read_works_when_this_node_can_no_longer_sign() {
    let rig = rig().await;
    rig.claim(0).await;
    let mut certificate: StoredCertificate =
        get_row(&rig.fix.host, CERTIFICATES, CERTIFICATE_ID).await.unwrap().unwrap();
    certificate.expires_at_secs = 1;
    put_row(&rig.fix.host, CERTIFICATES, CERTIFICATE_ID, &certificate).await.unwrap();
    assert_eq!(rig.publish(&[]).await.unwrap_err(), "signing-certificate-expired");

    assert_eq!(read(&rig).await.unwrap().may_list, ["c1"]);
}

/// What happened to the commitment that the other party gives, and whether the
/// party that did not write the quote, or the one that did, may say it did not
/// receive it.
#[derive(Debug, Clone, Copy)]
struct Case {
    state: Option<CommitmentState>,
    claimed: bool,
    confirmed: bool,
    counterparty_may: bool,
    writer_may: bool,
}

const fn case(
    state: Option<CommitmentState>,
    claimed: bool,
    confirmed: bool,
    (counterparty_may, writer_may): (bool, bool),
) -> Case {
    Case { state, claimed, confirmed, counterparty_may, writer_may }
}

/// A writer with no progress report may list nothing, because no record of
/// theirs is accepted at all.
fn cases() -> Vec<Case> {
    use CommitmentState as S;
    vec![
        case(None, false, false, (false, false)),
        case(None, true, false, (true, false)),
        case(Some(S::Promised), false, false, (false, false)),
        case(Some(S::Promised), true, false, (true, true)),
        case(Some(S::PaymentRequested), false, false, (false, false)),
        case(Some(S::Claimed), true, false, (true, true)),
        case(Some(S::EndedUnconfirmed), false, false, (true, true)),
        case(Some(S::Fulfilled), true, false, (true, false)),
        case(Some(S::Fulfilled), true, true, (false, false)),
        case(Some(S::Acknowledged), false, false, (true, false)),
        case(Some(S::Issued), false, false, (true, false)),
        case(Some(S::Cancelled), false, false, (true, false)),
        case(Some(S::Failed), false, false, (true, false)),
        case(Some(S::Closed), false, false, (false, false)),
        case(Some(S::Reinstated), false, false, (false, false)),
    ]
}

/// A deal where `owner` gives the second commitment, so only the first is one
/// that it can say it did not receive.
async fn set_up(owner: DealRole, case: Case) -> Rig {
    let owed = [(owner.other(), DONE), (owner, DONE)];
    let rig = Rig::new(owner, &owed).await;
    if case.claimed {
        rig.claim(0).await;
    }
    if case.confirmed {
        rig.confirm(0).await;
    }
    if let Some(state) = case.state {
        rig.snapshot_of(&[state, CommitmentState::Promised]).await;
    }
    rig
}

#[tokio::test]
async fn the_listed_ids_are_those_that_publishing_takes_one_by_one() {
    for owner in [DealRole::Counterparty, DealRole::QuoteAuthor] {
        for case in cases() {
            let listed = read(&set_up(owner, case).await).await.unwrap().may_list;
            let may = match owner {
                DealRole::Counterparty => case.counterparty_may,
                DealRole::QuoteAuthor => case.writer_may,
            };
            let expected: &[&str] = if may { &["c1"] } else { &[] };
            assert_eq!(listed, expected, "{owner:?} {case:?}");
            for id in ["c1", "c2"] {
                let taken = set_up(owner, case).await.publish(&[id]).await.is_ok();
                assert_eq!(
                    taken,
                    listed.contains(&id.to_string()),
                    "{id} of {owner:?} with {case:?}: listed {listed:?}"
                );
            }
        }
    }
}

/// A signed version of a promise says that its giver issued it, so the other
/// party cannot also say that it did not receive it.
#[tokio::test]
async fn a_promise_may_be_listed_only_without_the_givers_signed_version() {
    let (signed, _) = rig_with_issue(DealRole::QuoteAuthor).await;
    let unsigned = Rig::new(DealRole::Counterparty, &[(DealRole::QuoteAuthor, ISSUE)]).await;
    for rig in [&signed, &unsigned] {
        answer_demand_calls(rig, &[]);
        rig.snapshot_of(&[CommitmentState::Issued]).await;
    }

    assert!(read(&signed).await.unwrap().may_list.is_empty());
    assert_eq!(signed.publish(&["c1"]).await.unwrap_err(), "not-received-invalid");

    assert_eq!(read(&unsigned).await.unwrap().may_list, ["c1"]);
    unsigned.publish(&["c1"]).await.unwrap();
}

#[tokio::test]
async fn a_writer_with_no_progress_report_is_told_why_no_record_can_be_made() {
    let rig = Rig::new(DealRole::QuoteAuthor, &[(DealRole::Counterparty, DONE)]).await;

    let out = read(&rig).await.unwrap();

    assert!(out.may_list.is_empty());
    assert_eq!(out.refused.as_deref(), Some("snapshot-missing"));
}

#[tokio::test]
async fn an_unclaimed_commitment_may_be_listed_one_second_after_thirty_days() {
    let rig = rig().await;
    let halves = rig.deal.halves().map(|half| Envelope::from_json(&half).unwrap().issued_at_secs);
    let formed = halves.into_iter().max().unwrap();
    let (host, agreement, owner) = (&rig.fix.host, &rig.deal.agreement, &rig.fix.master_did);

    for (at, expected) in [(formed + TRACK_WINDOW_SECS, 0), (formed + TRACK_WINDOW_SECS + 1, 1)] {
        let listed = outcome_ops::may_list_at(host, agreement, owner, at).await.unwrap();
        assert_eq!(listed.map(|ids| ids.len()), Ok(expected), "at {at}");
    }
}
