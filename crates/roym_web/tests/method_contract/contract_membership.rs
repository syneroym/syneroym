//! Contract checks for the membership service's method table.

use std::path::Path;

use syneroym_roym_core::{
    admit::WireRule, method::check::assert_service_table_with_unrouted, services,
};
use syneroym_roym_membership::api as membership_api;

#[test]
fn every_membership_method_has_typed_input_and_output() {
    let table = membership_api::method_table();
    assert_eq!(table.len(), 23);
    let wire: Vec<&str> = membership_api::WIRE_REACHABLE.iter().map(|(n, _)| *n).collect();
    let mut sorted_wire = wire.clone();
    sorted_wire.sort();
    assert_eq!(sorted_wire, ["membership.changes", "membership.info", "membership.status"]);
    let changes_rule = membership_api::WIRE_REACHABLE
        .iter()
        .find(|(name, _)| *name == "membership.changes")
        .map(|(_, rule)| *rule);
    assert_eq!(changes_rule, Some(WireRule::VerifiedOnly));
    assert_service_table_with_unrouted(
        services::MEMBERSHIP,
        &table,
        &wire,
        &["membership.changes"],
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../roym_membership/src"),
    );
}
