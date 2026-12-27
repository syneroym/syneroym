use std::slice;

use super::*;

#[test]
fn normalize_category_strips_wildcards() {
    assert_eq!(normalize_category("Plumbing"), "plumbing");
    assert_eq!(normalize_category("50%_off"), "50off");
}

fn categories(codes: &[&str]) -> Vec<String> {
    codes.iter().map(ToString::to_string).collect()
}

#[test]
fn a_child_code_gives_its_group_and_a_group_gives_itself() {
    assert_eq!(deal_category(&categories(&["plumbing"])).as_deref(), Some("home-repair"));
    assert_eq!(deal_category(&categories(&["home-repair"])).as_deref(), Some("home-repair"));
}

#[test]
fn only_the_first_category_counts() {
    assert_eq!(deal_category(&categories(&["space-mining", "plumbing"])), None);
    assert_eq!(
        deal_category(&categories(&["plumbing", "gardening"])).as_deref(),
        Some("home-repair")
    );
    assert_eq!(deal_category(&[]), None);
}

#[test]
fn every_code_of_the_base_taxonomy_gives_a_group() {
    let taxonomy = taxonomy::base().expect("base taxonomy");
    for def in &taxonomy.categories {
        let group = deal_category(slice::from_ref(&def.code)).expect("a group");
        assert!(taxonomy.is_group(&group), "{} gave {group}", def.code);
    }
}
