use super::*;
use crate::deal::side_totals;

fn commitment(giver: DealRole, value: i64) -> Commitment {
    let mut c = sample_service_commitment("c1", giver, value);
    c.declared_value_minor = value;
    c
}

#[test]
fn side_totals_matches_the_hub_fixtures() {
    let money_both_ways =
        [commitment(DealRole::QuoteAuthor, 500), commitment(DealRole::Counterparty, 800)];
    let totals = side_totals(&money_both_ways, DealRole::Counterparty);
    assert_eq!(totals.gives_minor, Some(800));
    assert_eq!(totals.receives_minor, Some(500));
    assert_eq!(totals.difference_minor, Some(-300));

    let totals = side_totals(&money_both_ways, DealRole::QuoteAuthor);
    assert_eq!(totals.gives_minor, Some(500));
    assert_eq!(totals.receives_minor, Some(800));
    assert_eq!(totals.difference_minor, Some(300));

    let goods_for_money =
        [commitment(DealRole::QuoteAuthor, 1_200), commitment(DealRole::Counterparty, 900)];
    let totals = side_totals(&goods_for_money, DealRole::Counterparty);
    assert_eq!(totals.gives_minor, Some(900));
    assert_eq!(totals.receives_minor, Some(1_200));
    assert_eq!(totals.difference_minor, Some(300));

    let above_two_to_fifty_three = [
        commitment(DealRole::QuoteAuthor, 10_000_000_000_000_000),
        commitment(DealRole::Counterparty, 12_000_000_000_000_000),
    ];
    let totals = side_totals(&above_two_to_fifty_three, DealRole::QuoteAuthor);
    assert_eq!(totals.gives_minor, Some(10_000_000_000_000_000));
    assert_eq!(totals.receives_minor, Some(12_000_000_000_000_000));
    assert_eq!(totals.difference_minor, Some(2_000_000_000_000_000));
}

#[test]
fn side_totals_leaves_an_overflowed_field_absent() {
    let huge = [commitment(DealRole::QuoteAuthor, i64::MAX), commitment(DealRole::QuoteAuthor, 1)];
    let totals = side_totals(&huge, DealRole::QuoteAuthor);
    assert_eq!(totals.gives_minor, None);
    assert_eq!(totals.receives_minor, Some(0));
    assert_eq!(totals.difference_minor, None);

    let diff_overflow =
        [commitment(DealRole::QuoteAuthor, 1), commitment(DealRole::Counterparty, i64::MIN)];
    let totals = side_totals(&diff_overflow, DealRole::QuoteAuthor);
    assert_eq!(totals.gives_minor, Some(1));
    assert_eq!(totals.receives_minor, Some(i64::MIN));
    assert_eq!(totals.difference_minor, None);
}
