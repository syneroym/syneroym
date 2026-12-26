#![cfg_attr(
    any(test, feature = "test-host"),
    allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]
//! `syneroym-roym-core`: shared service constants, envelopes, method router,
//! card definitions, data-layer paging, and dual-build helpers for the Roym
//! SynApp.

pub mod admit;
pub mod area;
pub mod as_listed;
pub mod backup;
pub mod browse;
pub mod card;
pub mod category;
pub mod chat;
pub mod clock;
pub mod commitment_failure;
pub mod conversation;
pub mod deal;
pub mod disclosure;
pub mod dual_build;
pub mod eep;
pub mod envelope;
pub mod eventlog;
pub mod exchange;
pub mod extension;
pub mod fulfilment;
pub mod image;
pub mod intent;
pub mod lang;
pub mod link;
pub mod matching;
pub mod membership;
pub mod method;
pub mod money;
pub mod paging;
pub mod payment;
pub mod person;
pub mod presentation;
pub mod progress;
pub mod record;
pub mod record_forward;
pub mod reputation;
pub mod revocations;
pub mod router;
pub mod safety;
pub mod services;
pub mod signing;
pub mod statement;
pub mod step;
pub mod store;
pub mod storefront;
pub mod taxonomy;
#[cfg(any(test, feature = "test-host"))]
pub mod testing;
pub mod transaction;
pub mod verdict;
pub mod widget;
pub mod wire_slot;
