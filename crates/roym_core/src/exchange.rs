//! Shared vocabulary for the SynOrg exchange service's two halves: the
//! server half (a SynOrg's own settings, roster, publications and search)
//! and the client half (this person's list of exchanges, the fan-out,
//! and the merge). Every number here is an integer, because `settings` is
//! unsigned today and might not stay that way.

use crate::{
    area::{Area, MAX_AREAS},
    card::MAX_CARD_BODY_BYTES,
    category::{MAX_CATEGORIES, MAX_CATEGORY_LEN},
    clock, intent,
    membership::{MAX_EVIDENCE_CREDENTIALS, MAX_EVIDENCE_DECISIONS, MembershipEvidence},
    method::membership::MembershipChangesOutput,
};

pub const MAX_SYNORG_NAME_LEN: usize = 128;
pub const MAX_RULES_LEN: usize = 8192;
pub const MAX_CONTACT_LEN: usize = 256;
pub const MAX_DISPUTE_PATH_LEN: usize = 2048;
pub const MIN_RETENTION_SECS: u64 = 3600;
pub const MAX_RETENTION_SECS: u64 = 5 * 365 * 24 * 3600;

/// The **merged** page cap.
pub const MAX_SEARCH_RESULTS: u32 = 50;
/// Refused hits are carried and capped separately, so a source serving
/// forgeries cannot fill the shown page. Both caps share one `find`
/// envelope budget of 70 checks, so a source with many forgeries can still
/// spend the refused slots.
pub const MAX_REFUSED_RESULTS: u32 = 20;
/// Exchanges one person may add, and therefore the maximum number of
/// calls one `exchange.find` fan-out makes.
pub const MAX_SOURCES: usize = 8;
/// Authorities one person may trust.
pub const MAX_TRUSTED_AUTHORITIES: usize = 16;
/// Per-source deadline for single exchange operations (probe, publish,
/// and check-status).
pub const DEFAULT_SOURCE_TIMEOUT_MS: u32 = 2_000;
/// Time one call to an exchange gets when no friend exchange is asked, and the
/// base of [`find_budget_ms`]. Derived from the guest dispatch limit, not
/// chosen: `web` waits for `exchange.find` with a plain call, so the limit (5 s
/// by default) runs for the whole wait. The relationship
/// `waves * (find_budget_ms(MAX_HOPS) + 250) + DISPATCH_HEADROOM_MS < limit`
/// is asserted host-side, against the real `AppSandboxRole` default rather than
/// a literal copied here.
pub const BASE_MS: u32 = 1_700;
/// Extra time for each step from one exchange to a friend exchange.
pub const HOP_MS: u32 = 700;
/// Steps a search may take after the first exchange.
pub const MAX_HOPS: u8 = 1;
/// With less time than this left, an exchange does not ask its friends.
pub const MIN_FORWARD_MS: u32 = 200;
/// Headroom the host-side assertion reserves for verifying a full page of
/// envelopes and writing the run rows.
pub const DISPATCH_HEADROOM_MS: u32 = 2_300;
/// Entries the `visited` list of a search may hold.
pub const MAX_VISITED: usize = 8;
/// Results a friend exchange may send in one answer.
pub const MAX_PART_RESULTS: u32 = 10;
/// Seconds between two forwarded searches that one exchange starts. A
/// forwarded search holds a `call-all` slot, so this leaves slots free.
pub const FORWARD_GAP_SECS: u64 = 2;
/// Forwarded searches one forwarding exchange may send here in a minute.
pub const FORWARDED_PER_MINUTE: u64 = 60;
/// Searches of one caller that an exchange forwards in a minute.
pub const FORWARD_PER_CALLER_MINUTE: u64 = 10;
/// Byte cap of an exchange's own page when it also asks its friends.
pub const OWN_PAGE_FORWARD_BYTES: usize = 352 * 1024;
/// Byte cap of the part one friend exchange sends.
pub const FRIEND_PART_BYTES: usize = 96 * 1024;
/// Forwarded wants one forwarding exchange may store here.
pub const MAX_FORWARDED_WANTS: usize = 1_000;
/// Matches waiting or sent for one friend exchange.
pub const MAX_WAITING_MATCHES: usize = 1_000;
/// Finished match rows kept for one friend exchange.
pub const MAX_FINISHED_MATCHES: usize = 5_000;
/// Failed checks of friend copies that one `find` may spend.
pub const MAX_FAILED_FRIEND_CHECKS: usize = 20;
/// Failed checks of the copies from one friend that one `find` may spend.
pub const MAX_FAILED_CHECKS_PER_FRIEND: usize = 5;

/// Time a search that may take `hops` more steps gets.
#[must_use]
pub fn find_budget_ms(hops: u8) -> u32 {
    BASE_MS + u32::from(hops) * HOP_MS
}
/// A search run's rows are pruned once older than this. Runs are working
/// state, not a cache.
pub const RUN_RETENTION_SECS: u64 = 3_600;

/// An authority whose feed has not answered for longer than this is stale:
/// its members stop being listed by it. A larger `status_cache_secs` raises
/// the limit to twice that value.
pub const STATUS_STALE_SECS: u64 = 86_400;
/// Slack on the change-feed due check, so the drive one period later still
/// reads an authority whose previous read finished just after the drive
/// started.
pub const STATUS_CACHE_DUE_SLACK_SECS: u64 = 5;
/// Calls in one remote feed batch. Must stay at or below the host's default
/// `call_all_max_concurrency` so one round is one wave.
pub const MAX_FEED_CALLS_PER_ROUND: usize = 8;
/// Members one change or full pass may process before it ends and starts
/// over at its next due time.
pub const MAX_FEED_MEMBERS_PER_PASS: u32 = MAX_CACHE_ROWS_PER_AUTHORITY as u32;
/// Seconds a failed authority is left alone before a drive tries it again,
/// matching the wake interval.
pub const FAILED_AUTHORITY_RETRY_SECS: u64 = 60;
/// Raw answer cap for one feed or status call.
pub const MAX_FEED_ANSWER_BYTES: usize = 768 * 1024;
/// Cached member rows one authority may hold.
pub const MAX_CACHE_ROWS_PER_AUTHORITY: usize = 50_000;
/// One envelope string inside a member's evidence.
pub const MAX_FEED_ENVELOPE_BYTES: usize = MAX_CARD_BODY_BYTES;
/// How far ahead of this node's clock a feed answer may claim to be.
pub const MAX_FEED_CLOCK_AHEAD_SECS: u64 = 86_400;
/// Work budget of the publish-time status reads.
pub const PUBLISH_READ_WORK_MS: u64 = 4_000;
/// Smallest feed page limit after repeated timeouts.
pub const MIN_FEED_PAGE_LIMIT: u32 = 10;
/// Starting feed page limit, and the limit a successful call climbs back to.
pub const FEED_PAGE_LIMIT: u32 = 100;

/// Checks one page's evidence against the evaluator caps and the envelope
/// size limit.
pub fn check_evidence_bounds(evidence: &MembershipEvidence) -> Result<(), &'static str> {
    if evidence.credentials.len() > MAX_EVIDENCE_CREDENTIALS
        || evidence.revocations.len() > MAX_EVIDENCE_CREDENTIALS
        || evidence.decisions.len() > MAX_EVIDENCE_DECISIONS
    {
        return Err("bad-answer");
    }
    let over = |envelope: &String| envelope.len() > MAX_FEED_ENVELOPE_BYTES;
    if evidence.credentials.iter().any(over)
        || evidence.revocations.iter().any(over)
        || evidence.decisions.iter().any(over)
    {
        return Err("bad-answer");
    }
    Ok(())
}

/// Checks one feed page before any of it is stored. Returns a code word.
pub fn check_feed_page(
    resp: &MembershipChangesOutput,
    requested_limit: u32,
    pinned_issuer: &str,
    asked_position: (u64, Option<&str>),
) -> Result<(), &'static str> {
    if resp.issuer_did != pinned_issuer {
        return Err("issuer-mismatch");
    }
    if resp.members.len() > requested_limit as usize {
        return Err("bad-answer");
    }
    let now = clock::now_secs();
    let ahead_limit = now.saturating_add(MAX_FEED_CLOCK_AHEAD_SECS);
    for row in &resp.members {
        if row.updated_at_secs > ahead_limit {
            return Err("bad-answer");
        }
        check_evidence_bounds(&row.evidence)?;
    }
    let Some(next) = &resp.next else {
        return Ok(());
    };
    if next.since_secs > ahead_limit {
        return Err("bad-answer");
    }
    if asked_position.0 == 0 {
        let Some(next_after) = next.after_member.as_deref() else {
            return Err("bad-answer");
        };
        let advances = match asked_position.1 {
            None => true,
            Some(asked) => next_after > asked,
        };
        if !advances {
            return Err("bad-answer");
        }
        if let Some(last) = resp.members.last()
            && next_after != last.member_did
        {
            return Err("bad-answer");
        }
        return Ok(());
    }
    let next_pos = (next.since_secs, next.after_member.as_deref());
    let asked_pos = (asked_position.0, asked_position.1);
    if next_pos <= asked_pos {
        return Err("bad-answer");
    }
    if let Some(last) = resp.members.last() {
        let last_pos = (last.updated_at_secs, Some(last.member_did.as_str()));
        if next_pos != last_pos {
            return Err("bad-answer");
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SynOrgSettingsError {
    #[error("name is empty or over {MAX_SYNORG_NAME_LEN} bytes")]
    NameShape,
    #[error("rules text is over {MAX_RULES_LEN} bytes")]
    RulesTooLong,
    #[error("support_contact is over {MAX_CONTACT_LEN} bytes")]
    ContactTooLong,
    #[error("dispute_path is over {MAX_DISPUTE_PATH_LEN} bytes")]
    DisputePathTooLong,
    #[error("more than {MAX_CATEGORIES} categories")]
    TooManyCategories,
    #[error("category '{0}' is not 1..={MAX_CATEGORY_LEN} chars of [a-z0-9-]")]
    CategoryShape(String),
    #[error("more than {MAX_AREAS} areas")]
    TooManyAreas,
    #[error("area: {0}")]
    Area(#[from] crate::area::AreaError),
    #[error("retention_secs must be between {MIN_RETENTION_SECS} and {MAX_RETENTION_SECS}")]
    RetentionOutOfBounds,
    #[error("publication_limits: {0}")]
    PublicationLimits(#[from] crate::safety::LimitsError),
}

/// Validation shared by the authority settings and the exchange settings,
/// which carry the same SynOrg identity fields.
pub fn validate_authority_fields(
    name: &str,
    rules: &str,
    area: &[Area],
    categories: &[String],
    support_contact: &str,
    dispute_path: &str,
) -> Result<(), SynOrgSettingsError> {
    if name.trim().is_empty() || name.len() > MAX_SYNORG_NAME_LEN {
        return Err(SynOrgSettingsError::NameShape);
    }
    if rules.len() > MAX_RULES_LEN {
        return Err(SynOrgSettingsError::RulesTooLong);
    }
    if support_contact.len() > MAX_CONTACT_LEN {
        return Err(SynOrgSettingsError::ContactTooLong);
    }
    if dispute_path.len() > MAX_DISPUTE_PATH_LEN {
        return Err(SynOrgSettingsError::DisputePathTooLong);
    }
    if categories.len() > MAX_CATEGORIES {
        return Err(SynOrgSettingsError::TooManyCategories);
    }
    for c in categories {
        if !intent::valid_token(c, MAX_CATEGORY_LEN) {
            return Err(SynOrgSettingsError::CategoryShape(c.clone()));
        }
    }
    if area.len() > MAX_AREAS {
        return Err(SynOrgSettingsError::TooManyAreas);
    }
    for a in area {
        a.validate()?;
    }
    Ok(())
}

/// The delimited token string `$regex: "|token|"` matches exactly.
/// Categories are already constrained to `[a-z0-9-]` by `IntentPayload`,
/// so nothing here needs escaping.
#[must_use]
pub fn category_tokens(categories: &[String]) -> String {
    if categories.is_empty() {
        return String::new();
    }
    format!("|{}|", categories.join("|"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn category_tokens_shape() {
        assert_eq!(category_tokens(&[]), "");
        assert_eq!(
            category_tokens(&["plumbing".to_string(), "emergency".to_string()]),
            "|plumbing|emergency|"
        );
    }

    // `waves * (find_budget_ms(MAX_HOPS) + 250) + DISPATCH_HEADROOM_MS <
    // dispatch epoch` is asserted in
    // `roym_web/tests/dual_build_parity/exchange.rs`, which links the real
    // `AppSandboxRole` defaults. A copy of those literals here would pass
    // even after the node default moved.
}
