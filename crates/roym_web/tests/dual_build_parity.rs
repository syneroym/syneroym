#![allow(clippy::cognitive_complexity, clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Integration suite driving the Roym SynApp through both builds -- the real
//! `wasm32-wasip2` components via `AppSandboxEngine`, and the same sources
//! linked in via `syneroym-app-host-native` -- and asserting the results
//! are identical across all scenarios.

#[path = "dual_build_parity/browse_canned.rs"]
pub(crate) mod browse_canned;
#[path = "dual_build_parity/contact_fixtures.rs"]
pub(crate) mod contact_fixtures;
#[path = "dual_build_parity/deal_fixtures.rs"]
pub(crate) mod deal_fixtures;
#[path = "dual_build_parity/fixtures.rs"]
pub(crate) mod fixtures;
#[path = "dual_build_parity/fixtures_authority_state.rs"]
pub(crate) mod fixtures_authority_state;
#[path = "dual_build_parity/fixtures_filters.rs"]
pub(crate) mod fixtures_filters;
#[path = "dual_build_parity/fixtures_status.rs"]
pub(crate) mod fixtures_status;
#[path = "dual_build_parity/fixtures_variants.rs"]
pub(crate) mod fixtures_variants;
#[path = "dual_build_parity/fixtures_want.rs"]
pub(crate) mod fixtures_want;
#[path = "dual_build_parity/helpers.rs"]
pub(crate) mod helpers;
#[path = "dual_build_parity/image_fixtures.rs"]
pub(crate) mod image_fixtures;
#[path = "dual_build_parity/trust_ceiling.rs"]
pub(crate) mod trust_ceiling;
#[path = "dual_build_parity/trust_fixtures.rs"]
pub(crate) mod trust_fixtures;
#[path = "dual_build_parity/trust_harness.rs"]
pub(crate) mod trust_harness;
#[allow(dead_code)]
#[path = "dual_build_parity/volatile.rs"]
mod volatile;

#[path = "dual_build_parity/admission.rs"]
mod admission;
#[path = "dual_build_parity/agreement_lang.rs"]
mod agreement_lang;
#[path = "dual_build_parity/as_listed.rs"]
mod as_listed;
#[path = "dual_build_parity/booking.rs"]
mod booking;
#[path = "dual_build_parity/browse.rs"]
mod browse;
#[path = "dual_build_parity/bundles.rs"]
mod bundles;
#[path = "dual_build_parity/canned_friend.rs"]
mod canned_friend;
#[path = "dual_build_parity/card_sync.rs"]
mod card_sync;
#[path = "dual_build_parity/catalog.rs"]
mod catalog;
#[path = "dual_build_parity/commitment_failure.rs"]
mod commitment_failure;
#[path = "dual_build_parity/contact_questions.rs"]
mod contact_questions;
#[path = "dual_build_parity/conversation.rs"]
mod conversation;
#[path = "dual_build_parity/deal.rs"]
mod deal;
#[path = "dual_build_parity/demand.rs"]
mod demand;
#[path = "dual_build_parity/disclosure.rs"]
mod disclosure;
#[path = "dual_build_parity/eep_issue.rs"]
mod eep_issue;
#[path = "dual_build_parity/eep_log.rs"]
mod eep_log;
#[path = "dual_build_parity/eep_return.rs"]
mod eep_return;
#[path = "dual_build_parity/events.rs"]
mod events;
#[path = "dual_build_parity/evidence.rs"]
mod evidence;
#[path = "dual_build_parity/evidence_ceiling.rs"]
mod evidence_ceiling;
#[path = "dual_build_parity/evidence_fixtures.rs"]
mod evidence_fixtures;
#[path = "dual_build_parity/evidence_opinions.rs"]
mod evidence_opinions;
#[path = "dual_build_parity/exchange.rs"]
mod exchange;
#[path = "dual_build_parity/exchange_compat.rs"]
mod exchange_compat;
#[path = "dual_build_parity/exchange_filters.rs"]
mod exchange_filters;
#[path = "dual_build_parity/exchange_find.rs"]
mod exchange_find;
#[path = "dual_build_parity/exchange_forward.rs"]
mod exchange_forward;
#[path = "dual_build_parity/exchange_forward_wants.rs"]
mod exchange_forward_wants;
#[path = "dual_build_parity/exchange_matching.rs"]
mod exchange_matching;
#[path = "dual_build_parity/exchange_publish.rs"]
mod exchange_publish;
#[path = "dual_build_parity/exchange_status.rs"]
mod exchange_status;
#[path = "dual_build_parity/exchange_status_publish.rs"]
mod exchange_status_publish;
#[path = "dual_build_parity/exchange_status_remote.rs"]
mod exchange_status_remote;
#[path = "dual_build_parity/exchange_status_remote_load.rs"]
mod exchange_status_remote_load;
#[path = "dual_build_parity/forward.rs"]
mod forward;
#[path = "dual_build_parity/forward_record.rs"]
mod forward_record;
#[path = "dual_build_parity/fulfilment.rs"]
mod fulfilment;
#[path = "dual_build_parity/group.rs"]
mod group;
#[path = "dual_build_parity/group_lifecycle.rs"]
mod group_lifecycle;
#[path = "dual_build_parity/inbox.rs"]
mod inbox;
#[path = "dual_build_parity/intent.rs"]
mod intent;
#[path = "dual_build_parity/membership.rs"]
mod membership;
#[path = "dual_build_parity/obligation.rs"]
mod obligation;
#[path = "dual_build_parity/payment.rs"]
mod payment;
#[path = "dual_build_parity/profile.rs"]
mod profile;
#[path = "dual_build_parity/read_evidence_ceiling.rs"]
mod read_evidence_ceiling;
#[path = "dual_build_parity/read_evidence_friends.rs"]
mod read_evidence_friends;
#[path = "dual_build_parity/reissue.rs"]
mod reissue;
#[path = "dual_build_parity/scheduling.rs"]
mod scheduling;
#[path = "dual_build_parity/search_scripts.rs"]
mod search_scripts;
#[path = "dual_build_parity/shop.rs"]
mod shop;
#[path = "dual_build_parity/shown_records.rs"]
mod shown_records;
#[path = "dual_build_parity/slow_friend.rs"]
mod slow_friend;
#[path = "dual_build_parity/split.rs"]
mod split;
#[path = "dual_build_parity/statement.rs"]
mod statement;
#[path = "dual_build_parity/step.rs"]
mod step;
#[path = "dual_build_parity/storefront.rs"]
mod storefront;
#[path = "dual_build_parity/transaction.rs"]
mod transaction;
#[path = "dual_build_parity/transaction_cards.rs"]
mod transaction_cards;
#[path = "dual_build_parity/transaction_validation.rs"]
mod transaction_validation;
#[path = "dual_build_parity/translation.rs"]
mod translation;
#[path = "dual_build_parity/trust.rs"]
mod trust;
#[path = "dual_build_parity/trust_evidence_cap.rs"]
mod trust_evidence_cap;
#[path = "dual_build_parity/trust_hostile.rs"]
pub(crate) mod trust_hostile;
#[path = "dual_build_parity/trust_sources.rs"]
mod trust_sources;
#[path = "dual_build_parity/variants.rs"]
mod variants;
#[path = "dual_build_parity/want_bid.rs"]
mod want_bid;
#[path = "dual_build_parity/widget.rs"]
mod widget;
#[path = "dual_build_parity/wire_origin.rs"]
mod wire_origin;
