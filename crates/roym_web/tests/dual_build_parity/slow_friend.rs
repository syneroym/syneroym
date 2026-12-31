//! A friend exchange that never answers in time, for tests of what a waiting
//! node does.

use std::{
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};

use serde_json::{Value, json};
use syneroym_identity::{Identity, substrate::derive_did_key};
use tokio::time;

/// The calls that are waiting now, the most that waited at once, and how
/// many there were.
static HELD_NOW: AtomicUsize = AtomicUsize::new(0);
static HELD_AT_ONCE: AtomicUsize = AtomicUsize::new(0);
static HELD_IN_ALL: AtomicUsize = AtomicUsize::new(0);
static HELD_EVIDENCE: AtomicUsize = AtomicUsize::new(0);

pub(crate) fn address() -> String {
    derive_did_key(&Identity::from_bytes(&[200; 32]).public_key())
}

pub(crate) fn held_at_once() -> usize {
    HELD_AT_ONCE.load(Ordering::SeqCst)
}

pub(crate) fn held_in_all() -> usize {
    HELD_IN_ALL.load(Ordering::SeqCst)
}

/// How many of the held calls were evidence reads.
pub(crate) fn held_evidence() -> usize {
    HELD_EVIDENCE.load(Ordering::SeqCst)
}

/// Counts one held call for as long as it lives, also when the caller gives
/// it up.
struct Held;

impl Held {
    fn start() -> Self {
        HELD_IN_ALL.fetch_add(1, Ordering::SeqCst);
        let now = HELD_NOW.fetch_add(1, Ordering::SeqCst) + 1;
        HELD_AT_ONCE.fetch_max(now, Ordering::SeqCst);
        Self
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        HELD_NOW.fetch_sub(1, Ordering::SeqCst);
    }
}

pub(crate) async fn hold_the_call(params: &Value) -> Value {
    let _held = Held::start();
    if params.to_string().contains("exchange.evidence") {
        HELD_EVIDENCE.fetch_add(1, Ordering::SeqCst);
    }
    time::sleep(Duration::from_secs(30)).await;
    Value::String(json!({ "result": {} }).to_string())
}
