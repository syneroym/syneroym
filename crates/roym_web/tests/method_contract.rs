#![allow(
    clippy::cognitive_complexity,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    unused_imports
)]

#[allow(dead_code)]
#[path = "dual_build_parity/browse_canned.rs"]
pub(crate) mod browse_canned;
#[allow(dead_code)]
#[path = "dual_build_parity/canned_friend.rs"]
mod canned_friend;
#[allow(dead_code)]
#[path = "dual_build_parity/contact_fixtures.rs"]
pub(crate) mod contact_fixtures;
#[allow(dead_code)]
#[path = "dual_build_parity/deal_fixtures.rs"]
pub(crate) mod deal_fixtures;
#[allow(dead_code)]
#[path = "dual_build_parity/evidence_fixtures.rs"]
pub(crate) mod evidence_fixtures;
#[allow(dead_code)]
#[path = "dual_build_parity/fixtures.rs"]
pub(crate) mod fixtures;
#[allow(dead_code)]
#[path = "dual_build_parity/fixtures_status.rs"]
pub(crate) mod fixtures_status;
#[allow(dead_code)]
#[path = "dual_build_parity/helpers.rs"]
mod helpers;
#[path = "dual_build_parity/image_fixtures.rs"]
pub(crate) mod image_fixtures;
#[allow(dead_code)]
#[path = "dual_build_parity/slow_friend.rs"]
mod slow_friend;
#[allow(dead_code)]
#[path = "dual_build_parity/trust_ceiling.rs"]
pub(crate) mod trust_ceiling;
#[allow(dead_code)]
#[path = "dual_build_parity/trust_fixtures.rs"]
mod trust_fixtures;
#[path = "dual_build_parity/trust_harness.rs"]
mod trust_harness;
#[path = "dual_build_parity/trust_hostile.rs"]
pub(crate) mod trust_hostile;
#[allow(dead_code)]
#[path = "dual_build_parity/volatile.rs"]
mod volatile;

#[path = "method_contract/contract.rs"]
mod contract;
#[path = "method_contract/contract_browse.rs"]
mod contract_browse;
#[path = "method_contract/contract_browse_exchange.rs"]
mod contract_browse_exchange;
#[path = "method_contract/contract_browse_exchange_queries.rs"]
mod contract_browse_exchange_queries;
#[path = "method_contract/contract_exchange.rs"]
mod contract_exchange;
#[path = "method_contract/contract_image_limits.rs"]
mod contract_image_limits;
#[path = "method_contract/contract_images.rs"]
mod contract_images;
#[path = "method_contract/contract_intents.rs"]
mod contract_intents;
#[path = "method_contract/contract_links.rs"]
mod contract_links;
#[path = "method_contract/contract_membership.rs"]
mod contract_membership;
#[path = "method_contract/contract_refusals.rs"]
mod contract_refusals;
#[path = "method_contract/contract_shop_browse.rs"]
mod contract_shop_browse;
#[path = "method_contract/contract_storefront.rs"]
mod contract_storefront;
#[path = "method_contract/contract_variants.rs"]
mod contract_variants;
#[path = "method_contract/shapes.rs"]
mod shapes;
#[path = "method_contract/shapes_catalog.rs"]
mod shapes_catalog;
#[path = "method_contract/shapes_contacts.rs"]
mod shapes_contacts;
#[path = "method_contract/shapes_evidence.rs"]
mod shapes_evidence;
#[path = "method_contract/shapes_exchange.rs"]
mod shapes_exchange;
#[path = "method_contract/shapes_obligation.rs"]
mod shapes_obligation;
#[path = "method_contract/shapes_opinions.rs"]
mod shapes_opinions;
#[path = "method_contract/shapes_scheduling.rs"]
mod shapes_scheduling;
#[path = "method_contract/shapes_shown.rs"]
mod shapes_shown;
#[path = "method_contract/shapes_transaction.rs"]
mod shapes_transaction;

#[path = "method_contract/old_record_word.rs"]
mod old_record_word;
#[path = "method_contract/old_service_word.rs"]
mod old_service_word;
