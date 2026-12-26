//! `roymctl roym exchange find`: fan out a search across every added
//! exchange via one `exchange.find` call, and print the merged, verified
//! result.

use std::io::{self, Write};

use anyhow::Result;
use serde_json::{Value, json};
use syneroym_roym_core::membership::{self, MembershipLabel, MembershipVerdict};

use super::{
    find_filters::{self, FindFilters},
    parse_near,
};
use crate::commands::session;

const BUSY: &str = "This exchange is busy. Try again later.";
const MORE_THAN_RETURNED: &str = "this exchange had more matches than it would return";

/// The same wording the Hub shows for each `SourceError` kind.
pub(crate) fn source_error_words(kind: &str) -> &'static str {
    match kind {
        "not-started" => "this installation was busy and did not start the call",
        "timed-out" => "the exchange did not answer in time",
        "not-found" => "no exchange answers at that address",
        "refused" => "the exchange refused the request",
        "rate-limited" => BUSY,
        _ => "the exchange's answer could not be read",
    }
}

pub(crate) fn source_note(outcome: &Value) -> Option<String> {
    let err = outcome.get("error");
    if let Some(err) = err
        && !err.is_null()
    {
        let kind = err.get("kind").and_then(Value::as_str).unwrap_or("unreadable");
        if kind == "refused" && err.get("message").and_then(Value::as_str) == Some("rate-limited") {
            return Some(BUSY.to_string());
        }
        return Some(source_error_words(kind).to_string());
    }
    if outcome.get("truncated").and_then(Value::as_bool).unwrap_or(false) {
        return Some(MORE_THAN_RETURNED.to_string());
    }
    None
}

/// One line for each friend exchange of the exchange `outcome` is about.
fn friend_lines(outcome: &Value) -> Vec<String> {
    let text =
        |value: &Value, key: &str| value.get(key).and_then(Value::as_str).map(str::to_string);
    let source = text(outcome, "source").unwrap_or_else(|| "?".to_string());
    let parts = outcome.get("parts").and_then(Value::as_array);
    let friends = outcome.get("friends").and_then(Value::as_array);
    friends
        .into_iter()
        .flatten()
        .map(|friend| {
            let address = text(friend, "address").unwrap_or_else(|| "?".to_string());
            let part =
                parts.into_iter().flatten().find(|p| text(p, "source") == Some(address.clone()));
            let name = match text(friend, "label").filter(|label| !label.is_empty()) {
                Some(label) => format!("{label} ({address})"),
                None => address,
            };
            format!("source {source}, friend {name}: {}", part_words(part))
        })
        .collect()
}

/// What one friend gave. `None` means the search was not passed on to it.
fn part_words(part: Option<&Value>) -> &'static str {
    let Some(part) = part else { return "not searched" };
    let outcome = part.get("outcome").and_then(Value::as_str).unwrap_or("unreadable");
    if outcome != "ok" {
        return source_error_words(outcome);
    }
    if part.get("truncated").and_then(Value::as_bool).unwrap_or(false) {
        return MORE_THAN_RETURNED;
    }
    "answered"
}

/// Words for one `sources[]` entry's `membership` value -- this node's
/// own verdict, computed from the signed evidence that source served,
/// never the source's own claim. `None` (a refused hit never reaches a
/// membership check) reads as "not checked".
pub(crate) fn membership_words(membership: Option<&Value>) -> String {
    let Some(v) = membership else { return "not checked".to_string() };
    let Ok(label) = serde_json::from_value::<MembershipLabel>(v.clone()) else {
        return "unreadable".to_string();
    };
    membership_label_words(&label)
}

pub(crate) fn membership_label_words(label: &MembershipLabel) -> String {
    match label {
        MembershipLabel::Verdict { verdict, .. } => membership_verdict_words(verdict),
        MembershipLabel::UnknownAuthority { .. } => "unknown-authority".to_string(),
        MembershipLabel::NoCredential => "no-credential".to_string(),
    }
}

pub(crate) fn membership_verdict_words(verdict: &MembershipVerdict) -> String {
    let word = membership::verdict_word(verdict);
    match verdict {
        MembershipVerdict::Suspended { rule, reason, .. } => {
            format!("{word} (rule: {rule}, reason: {reason})")
        }
        MembershipVerdict::Revoked { reason, .. } => format!("{word} ({reason})"),
        MembershipVerdict::OutOfScope { outside, .. } => {
            format!("{word} ({})", outside.join(", "))
        }
        MembershipVerdict::Unknown { reason } | MembershipVerdict::Refused { reason } => {
            format!("{word} ({reason})")
        }
        _ => word.to_string(),
    }
}

pub(crate) fn build_find_query(
    text: Option<&str>,
    category: Option<&str>,
    near: Option<&str>,
    kind: Option<&str>,
    size: u32,
    filters: &FindFilters<'_>,
) -> Result<Value> {
    let mut query = json!({ "page": { "size": size } });
    if let Some(kind) = kind {
        match kind {
            "offer" | "want" => query["kind"] = json!(kind),
            other => anyhow::bail!("--kind expects offer or want, got {other}"),
        }
    }
    if let Some(c) = category {
        query["category"] = json!(c);
    }
    if let Some(t) = text {
        query["text"] = json!(t);
    }
    if let Some(n) = near {
        query["area"] = parse_near(n)?;
    }
    let Some(map) = query.as_object_mut() else {
        anyhow::bail!("find query is not an object");
    };
    find_filters::apply_filters(map, filters)?;
    Ok(query)
}

pub(crate) fn print_find_reply<W: Write>(mut out: W, reply: &Value) -> Result<()> {
    let empty_vec = vec![];
    let outcomes = reply.get("outcomes").and_then(|v| v.as_array()).unwrap_or(&empty_vec);

    if outcomes.is_empty() {
        writeln!(out, "No exchanges added. Add one with `roymctl roym exchange add <did>`,")?;
        writeln!(out, "or reach an offering owner directly by link -- an exchange is optional.")?;
    }

    for outcome in outcomes {
        let source = outcome.get("source").and_then(|v| v.as_str()).unwrap_or("?");
        if let Some(note) = source_note(outcome) {
            writeln!(out, "source {source}: {note}")?;
        }
        for line in friend_lines(outcome) {
            writeln!(out, "{line}")?;
        }
    }

    let hits = reply.get("hits").and_then(|v| v.as_array()).unwrap_or(&empty_vec);
    writeln!(out, "{} result(s):", hits.len())?;
    for hit in hits {
        let intent_id = hit.get("intent_id").and_then(|v| v.as_str()).unwrap_or("?");
        let title = hit.get("title").and_then(|v| v.as_str()).unwrap_or("");
        let kind = hit.get("kind").and_then(|v| v.as_str()).unwrap_or("offer");
        let issuer = hit.get("issuer").and_then(|v| v.as_str()).unwrap_or("?");
        let age = hit.get("age_secs").and_then(|v| v.as_u64()).unwrap_or(0);
        let revocation = hit.get("revocation_status").and_then(|v| v.as_str()).unwrap_or("unknown");
        writeln!(
            out,
            "- {intent_id} [{kind}] \"{title}\" by {issuer}, age {age}s, revocation: {revocation}"
        )?;
        if let Some(area) = hit.get("area_match") {
            let area_kind = area.get("kind").and_then(Value::as_str).unwrap_or("not-queried");
            match hit.get("distance_m").and_then(Value::as_u64) {
                Some(distance) => writeln!(out, "  area: {area_kind}, distance: {distance} m")?,
                None => writeln!(out, "  area: {area_kind}")?,
            }
        }
        let empty_sources = vec![];
        for source in hit.get("sources").and_then(|v| v.as_array()).unwrap_or(&empty_sources) {
            let exchange = source.get("source").and_then(|v| v.as_str()).unwrap_or("?");
            let words = membership_words(source.get("membership"));
            match source.get("via").and_then(Value::as_str) {
                Some(via) => {
                    writeln!(out, "  source {exchange} through {via}: membership {words}")?;
                }
                None => writeln!(out, "  source {exchange}: membership {words}")?,
            }
        }
    }

    if reply.get("hits_truncated").and_then(Value::as_bool).unwrap_or(false) {
        writeln!(out, "more results exist; narrow the search")?;
    }
    let refused = reply.get("refused").and_then(|v| v.as_array()).unwrap_or(&empty_vec);
    if !refused.is_empty() {
        writeln!(
            out,
            "\n{} refused (never trusted, shown so you know an exchange served them):",
            refused.len()
        )?;
        for r in refused {
            writeln!(out, "- {}", serde_json::to_string(r)?)?;
        }
    }
    Ok(())
}

pub(super) struct FindArgs<'a> {
    pub(super) text: Option<&'a str>,
    pub(super) category: Option<&'a str>,
    pub(super) near: Option<&'a str>,
    pub(super) kind: Option<&'a str>,
    pub(super) size: Option<u32>,
    pub(super) filters: FindFilters<'a>,
    pub(super) for_want: Option<&'a str>,
    pub(super) published_only: bool,
    pub(super) hops: Option<u8>,
}

pub(super) async fn find(
    args: FindArgs<'_>,
    gateway_url: &str,
    host: Option<&str>,
    ctx: super::exchange::RpcCtx<'_>,
) -> Result<()> {
    if args.published_only && args.for_want.is_none() {
        anyhow::bail!("--published-only needs --for-want");
    }
    let (method, mut params) = if let Some(intent_id) = args.for_want {
        if args.text.is_some()
            || args.category.is_some()
            || args.near.is_some()
            || args.kind.is_some()
            || args.size.is_some()
            || args.filters.sort.is_some()
            || !args.filters.in_return.is_empty()
            || args.filters.include_unpriced
            || args.filters.include_remote
            || args.filters.price.is_some()
        {
            anyhow::bail!("--for-want cannot be combined with other query flags");
        }
        let mut params = json!({ "intent_id": intent_id });
        if args.published_only {
            params["published_only"] = json!(true);
        }
        ("exchange.find-for-want", params)
    } else {
        let query = build_find_query(
            args.text,
            args.category,
            args.near,
            args.kind,
            args.size.unwrap_or(50),
            &args.filters,
        )?;
        ("exchange.find", json!({ "query": query }))
    };
    if let Some(hops) = args.hops {
        params["hops"] = json!(hops);
    }
    let result =
        session::rpc_call(gateway_url, host, ctx.run_as, ctx.ucan_path, ctx.dir, method, params)
            .await;

    handle_find_reply(io::stdout(), result)
}

fn handle_find_reply<W: Write>(writer: W, result: Result<Value>) -> Result<()> {
    let reply = result?;
    print_find_reply(writer, &reply)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canned_reply_failed_source_note() {
        let reply = json!({
            "outcomes": [
                {
                    "source": "did:key:s1",
                    "verified": 0,
                    "refused": 0,
                    "error": { "kind": "timed-out" }
                }
            ],
            "hits": [],
            "refused": []
        });
        let mut out = Vec::new();
        print_find_reply(&mut out, &reply).unwrap();
        let s = String::from_utf8(out).unwrap();
        assert!(s.contains("source did:key:s1: the exchange did not answer in time"));
        assert!(s.contains("0 result(s):"));
    }

    #[test]
    fn canned_reply_truncated_note() {
        let reply = json!({
            "outcomes": [
                {
                    "source": "did:key:s2",
                    "verified": 1,
                    "refused": 0,
                    "truncated": true,
                    "error": null
                }
            ],
            "hits": [],
            "refused": []
        });
        let mut out = Vec::new();
        print_find_reply(&mut out, &reply).unwrap();
        let s = String::from_utf8(out).unwrap();
        assert!(
            s.contains("source did:key:s2: this exchange had more matches than it would return")
        );
    }

    #[test]
    fn canned_reply_membership_lines() {
        let reply = json!({
            "outcomes": [],
            "hits": [
                {
                    "intent_id": "int_1",
                    "title": "Honey",
                    "issuer": "did:key:zIss",
                    "age_secs": 5,
                    "revocation_status": "none",
                    "sources": [
                        {
                            "source": "did:key:s1",
                            "membership": {
                                "kind": "verdict",
                                "issuer_did": "did:key:zIss",
                                "state": "valid",
                                "credential_record_id": "rec_c",
                                "issuer": "did:key:zIss",
                                "synorg_name": "Guild",
                                "scope": { "categories": [], "area": [] },
                                "expires_at_secs": 100,
                                "revocations_checked_as_of_secs": 10
                            }
                        }
                    ]
                }
            ],
            "refused": []
        });
        let mut out = Vec::new();
        print_find_reply(&mut out, &reply).unwrap();
        let s = String::from_utf8(out).unwrap();
        assert!(s.contains("- int_1 [offer] \"Honey\" by did:key:zIss, age 5s, revocation: none"));
        assert!(s.contains("source did:key:s1: membership valid"));
    }

    #[test]
    fn canned_reply_refused_block() {
        let reply = json!({
            "outcomes": [],
            "hits": [],
            "refused": [
                {
                    "intent_id": "int_bad",
                    "reason": "signature did not verify",
                    "sources": ["did:key:s1"]
                }
            ]
        });
        let mut out = Vec::new();
        print_find_reply(&mut out, &reply).unwrap();
        let s = String::from_utf8(out).unwrap();
        assert!(
            s.contains("1 refused (never trusted, shown so you know an exchange served them):")
        );
        assert!(s.contains("int_bad"));
    }

    #[test]
    fn canned_reply_all_not_started() {
        let reply = json!({
            "outcomes": [
                { "source": "did:key:s1", "error": { "kind": "not-started" } },
                { "source": "did:key:s2", "error": { "kind": "not-started" } }
            ],
            "hits": [],
            "refused": []
        });
        let mut out = Vec::new();
        print_find_reply(&mut out, &reply).unwrap();
        let s = String::from_utf8(out).unwrap();
        assert!(
            s.contains("source did:key:s1: this installation was busy and did not start the call")
        );
        assert!(
            s.contains("source did:key:s2: this installation was busy and did not start the call")
        );
    }

    #[test]
    fn error_result_exits_non_zero() {
        let err: Result<Value> = Err(anyhow::anyhow!("connection refused"));
        let handled = handle_find_reply(&mut Vec::new(), err);
        assert!(handled.is_err());
        assert_eq!(handled.unwrap_err().to_string(), "connection refused");
    }
}
