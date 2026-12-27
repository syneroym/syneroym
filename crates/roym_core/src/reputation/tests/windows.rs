use crate::{
    reputation::windows::{
        DealTimes, OPINION_CAP_SECS, OPINION_RESOLUTION_SECS, OPINION_WRITE_SECS, PartyTimes,
        first_opinion_in_time,
    },
    transaction::DealRole::{Counterparty, QuoteAuthor},
};

const SEEN: u64 = 1_000_000;
const DAY: u64 = 24 * 60 * 60;

fn party(first_opinion_at: Option<u64>, final_at: Option<u64>) -> PartyTimes {
    PartyTimes { first_opinion_at, final_at }
}

fn deal(quote_author: PartyTimes, counterparty: PartyTimes) -> DealTimes {
    DealTimes { seen_at: SEEN, formed_at: SEEN, quote_author, counterparty }
}

#[test]
fn with_no_final_proof_both_may_write_until_the_cap() {
    let times = deal(party(None, None), party(None, None));
    let cap = SEEN + OPINION_CAP_SECS;

    assert_eq!(times.cap(), cap);
    for role in [QuoteAuthor, Counterparty] {
        assert_eq!(times.write_end(role), cap);
        assert!(!times.may_write(role, SEEN - 1));
        assert!(times.may_write(role, SEEN));
        assert!(times.may_write(role, cap - 1));
        assert!(!times.may_write(role, cap));
    }
}

#[test]
fn a_final_proof_shortens_only_the_window_of_its_party() {
    let final_at = SEEN + DAY;
    let times = deal(party(None, Some(final_at)), party(None, None));
    let end = final_at + OPINION_WRITE_SECS;

    assert_eq!(times.write_end(QuoteAuthor), end);
    assert!(times.may_write(QuoteAuthor, end - 1));
    assert!(!times.may_write(QuoteAuthor, end));
    assert_eq!(times.write_end(Counterparty), SEEN + OPINION_CAP_SECS);

    let late = deal(party(None, Some(SEEN + OPINION_CAP_SECS - DAY)), party(None, None));
    assert_eq!(late.write_end(QuoteAuthor), SEEN + OPINION_CAP_SECS);
}

#[test]
fn opinions_are_shown_when_both_wrote_or_the_other_can_no_longer_write() {
    let finals = SEEN + DAY;
    let nobody = deal(party(None, Some(finals)), party(None, Some(finals)));
    assert_eq!(nobody.reveal_at(), None);
    assert_eq!(nobody.resolution_end(), None);

    let both = deal(party(Some(finals + 5), Some(finals)), party(Some(finals + 9), Some(finals)));
    assert_eq!(both.reveal_at(), Some(finals + 9));
    assert_eq!(both.resolution_end(), Some(finals + 9 + OPINION_RESOLUTION_SECS));

    let one = deal(party(Some(finals + 5), Some(finals)), party(None, Some(finals)));
    let other_end = finals + OPINION_WRITE_SECS;
    assert_eq!(one.reveal_at(), Some(other_end));
    assert_eq!(one.resolution_end(), Some(other_end + OPINION_RESOLUTION_SECS));
}

#[test]
fn with_no_final_proof_one_opinion_waits_for_the_cap() {
    let times = deal(party(Some(SEEN + 5), None), party(None, None));
    let cap = SEEN + OPINION_CAP_SECS;

    assert_eq!(times.reveal_at(), Some(cap));
    assert_eq!(times.resolution_end(), Some(cap + OPINION_RESOLUTION_SECS));
}

#[test]
fn a_deal_first_seen_years_later_has_no_open_window() {
    let times = DealTimes {
        seen_at: SEEN + 3 * OPINION_CAP_SECS,
        formed_at: SEEN,
        quote_author: PartyTimes::default(),
        counterparty: PartyTimes::default(),
    };

    assert!(!times.may_write(QuoteAuthor, times.seen_at));
    assert!(!times.may_write(Counterparty, times.seen_at));
}

#[test]
fn a_later_final_proof_never_moves_an_end_into_the_past() {
    let first_final = SEEN + DAY;
    let before = deal(party(Some(first_final), Some(first_final)), party(None, None));
    for days in [2, 20, 100, 364] {
        let arrives = SEEN + days * DAY;
        let after = deal(party(Some(first_final), Some(first_final)), party(None, Some(arrives)));
        // Either the end is still ahead when the proof arrives, or it did not
        // move from a time that had already passed.
        for (was, is) in [
            (before.reveal_at(), after.reveal_at()),
            (before.resolution_end(), after.resolution_end()),
        ] {
            let (was, is) = (was.unwrap(), is.unwrap());
            assert!(is >= arrives || is == was, "day {days}: {was} moved to {is}");
        }
    }
}

#[test]
fn a_first_opinion_on_an_old_final_snapshot_is_late_only_when_alone() {
    let signed = SEEN;
    let end = signed + OPINION_WRITE_SECS;

    assert!(first_opinion_in_time(false, Some(signed), end));
    assert!(!first_opinion_in_time(false, Some(signed), end + 1));
    assert!(first_opinion_in_time(true, Some(signed), end + 1));
    assert!(first_opinion_in_time(false, None, end + 1));
}
