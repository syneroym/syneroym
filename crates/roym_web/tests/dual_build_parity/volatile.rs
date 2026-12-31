//! What a comparison of the two builds leaves out: values that each build
//! reads from its own clock.

use serde_json::Value;

/// `exchange.publish`'s ledger row id is `<published_by>:<now_secs>:
/// <record_id>` -- `now_secs` is the one clock the two builds cannot share
/// a reading of, unlike the signed envelope's own pinned `issued_at_secs`.
/// A same-named field would already be caught by the removals below, but
/// here the volatile value is folded into a composite string used as a
/// bundle row's `id`, so it needs picking out by shape instead: the first
/// run of digits sandwiched between two colons. Returns `None` when the id
/// has no such run (every other collection's id -- a DID or a
/// content-derived record id -- never does).
pub(crate) fn normalize_ledger_row_id(id: &str) -> Option<String> {
    let colons: Vec<usize> = id.match_indices(':').map(|(i, _)| i).collect();
    for pair in colons.windows(2) {
        let (start, end) = (pair[0] + 1, pair[1]);
        if start < end && id.as_bytes()[start..end].iter().all(u8::is_ascii_digit) {
            return Some(format!("{}:TS:{}", &id[..pair[0]], &id[pair[1] + 1..]));
        }
    }
    None
}

/// The rate limiter's `retry_after_secs` (see the removal below) is a
/// difference of two unpinned wall-clock reads, and `exchange.publish`
/// folds the same number into this human-readable error `message`, not
/// just the named field. Picks out `retry in <digits>s` and blanks the
/// digits; returns `None` for every other message, which is untouched.
pub(crate) fn normalize_retry_message(msg: &str) -> Option<String> {
    let marker = "retry in ";
    let start = msg.find(marker)? + marker.len();
    let digits_end = start + msg[start..].bytes().take_while(u8::is_ascii_digit).count();
    if digits_end == start || !msg[digits_end..].starts_with('s') {
        return None;
    }
    Some(format!("{}N{}", &msg[..start], &msg[digits_end..]))
}

/// The most that the two builds' clock reads may differ by when they make the
/// same quote one after the other.
const MAX_QUOTE_CLOCK_GAP_SECS: u64 = 10;

/// A quote's expiry comes from the clock of the build that makes it, and the
/// two builds make their quotes one after the other, so the two can fall in
/// different seconds. The record id and the signature follow from the expiry.
///
/// Takes the two answers of a call that makes or reads such a quote. Checks
/// that the two expiry times are close, then removes them and what follows
/// from them, so that the rest of the two answers compares exactly.
pub(crate) fn strip_quote_expiry(wasm: &mut Value, native: &mut Value) {
    let (wasm_expiry, native_expiry) = (take_quote_expiry(wasm), take_quote_expiry(native));
    assert!(
        wasm_expiry.abs_diff(native_expiry) <= MAX_QUOTE_CLOCK_GAP_SECS,
        "quote expiry: wasm {wasm_expiry}, native {native_expiry}"
    );
}

/// Removes the expiry and what follows from it, and returns the expiry.
fn take_quote_expiry(answer: &mut Value) -> u64 {
    let result = answer["result"].as_object_mut().expect("a quote answer");
    result.remove("record_id");
    let made = result.remove("expires_at_secs");
    let read = result.get_mut("terms").and_then(remove_terms_expiry);
    if let Some(envelope) = result.get_mut("envelope") {
        let mut parsed: Value =
            serde_json::from_str(envelope.as_str().expect("envelope text")).expect("envelope");
        let record = parsed.as_object_mut().expect("envelope object");
        record.remove("signature");
        record.remove("expires_at_secs");
        remove_terms_expiry(&mut parsed["payload"]["terms"]);
        *envelope = parsed;
    }
    made.or(read).and_then(|v| v.as_u64()).expect("a quote expiry")
}

fn remove_terms_expiry(terms: &mut Value) -> Option<Value> {
    terms.as_object_mut()?.remove("quote_expires_at_secs")
}

pub(crate) fn strip_volatile(val: &mut Value) {
    match val {
        Value::Object(map) => {
            if let Some(normalized) =
                map.get("id").and_then(Value::as_str).and_then(normalize_ledger_row_id)
            {
                map.insert("id".to_string(), Value::String(normalized));
            }
            if let Some(normalized) =
                map.get("message").and_then(Value::as_str).and_then(normalize_retry_message)
            {
                map.insert("message".to_string(), Value::String(normalized));
            }
            map.remove("verified_at_secs");
            map.remove("added_at_secs");
            map.remove("at_secs");
            map.remove("since_secs");
            map.remove("produced_at_secs");
            // Rows Roym writes carry the host's own wall clock at write
            // time (stored/opened/updated/deleted seconds) and the host's
            // millisecond clock at send time (activity / sender timestamp),
            // neither of which is the pinned signing clock. The signed
            // offering envelope stays compared byte for byte -- its
            // timestamp is the pinned `RecordClock`.
            for k in [
                "stored_at_secs",
                "opened_at_secs",
                "updated_at_secs",
                "created_at_secs",
                "observed_at_secs",
                "deleted_at_secs",
                "declined_at_secs",
                "last_activity_ms",
                "track_window_ends_at_secs",
                "progress_record_id",
                "visible_seq",
            ] {
                map.remove(k);
            }
            if map.contains_key("seq") && map.contains_key("snapshot") {
                map.remove("message_id");
            }
            // A section digest folds in every row's bytes, including the
            // wall-clock fields removed above, so it is volatile too. The
            // raw bundle's own `check_integrity` runs before any strip.
            map.remove("digest");
            map.remove("sender_timestamp_ms");
            // The exchange's own clock (`received_at_secs`,
            // `answered_at_secs`) and anything computed from a difference
            // of two wall-clock reads across the two builds
            // (`retry_after_secs`, `age_secs`) -- neither build's clock is
            // pinned, only the signed offering envelope's `issued_at_secs`
            // is, so these can legitimately differ by the odd second.
            //
            // `age_secs` could in principle be value-asserted (it must be
            // `searcher_now - issued_at_secs`, never the exchange's own
            // `received_at_secs`), but not in this harness: the signing
            // clock is pinned 240 s in the *future* (for certificate
            // freshness), so `now - issued_at` saturates to 0 on both
            // builds and a refactor to `received_at` would also read ~0.
            // A past-clock signer fixture would be needed; tracked in the
            // deferred backlog.
            map.remove("received_at_secs");
            map.remove("answered_at_secs");
            map.remove("retry_after_secs");
            map.remove("age_secs");
            map.remove("last_ok_secs");
            // When a catalog entry was last published, read from the
            // wall clock of the build that published it.
            map.remove("last_published_at_secs");
            // A membership verdict's own "as of" clock read:
            // `membership.status`/`exchange.search`/`exchange.
            // memberships` all stamp it with `clock::now_secs()` at
            // request time, which the two builds read a beat apart.
            map.remove("as_of_secs");
            map.remove("revocations_checked_as_of_secs");
            for (k, v) in map.iter_mut() {
                if k != "envelope" && k != "delegation" {
                    strip_volatile(v);
                }
            }
        }
        Value::Array(arr) => {
            for v in arr {
                strip_volatile(v);
            }
        }
        Value::String(s) => {
            if let Ok(mut parsed) = serde_json::from_str::<Value>(s)
                && (parsed.is_object() || parsed.is_array())
            {
                strip_volatile(&mut parsed);
                *s = parsed.to_string();
            }
        }
        _ => {}
    }
}

/// `strip_volatile` as a value-returning helper over a borrow, for a
/// comparison written as `assert_eq!(stripped(&w), stripped(&n))` without
/// giving up the original value for later use in the same test --
/// exchange responses carry each build's own unsynchronized wall clock
/// (`received_at_secs`, `answered_at_secs`, `age_secs`) or a value derived
/// from two such reads (`retry_after_secs`), any of which can legitimately
/// differ by the odd second between the two builds' calls.
pub(crate) fn stripped(v: &Value) -> Value {
    let mut c = v.clone();
    strip_volatile(&mut c);
    c
}
