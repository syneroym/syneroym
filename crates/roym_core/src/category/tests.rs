use super::*;

#[test]
fn normalize_category_strips_wildcards() {
    assert_eq!(normalize_category("Plumbing"), "plumbing");
    assert_eq!(normalize_category("50%_off"), "50off");
}
