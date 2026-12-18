//! The publish-time status read: one plain call to one authority for one
//! member. It is not the feed, so it keeps no feed state.

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    exchange::check_evidence_bounds,
    membership::{self, MembershipEvidence},
    method::{exchange::AuthorityRef, membership::StatusOutput},
};

use super::{CacheRow, batch::check_issuer, cache_key, evidence_is_empty, target_for};
use crate::app::{STATUS_CACHE, put_json, status_cache::call_membership};

/// Reads one member's status at one authority. The answer must name the
/// pinned issuer, stay within the evidence caps and be about this member.
/// A row is stored only when the answer carries evidence. The read never
/// creates, updates or clears `authority_state`: a failure here is not the
/// drive's record of the authority.
///
/// The error is a code word.
pub(in crate::app) async fn read_member_status<H: AppHost>(
    host: &H,
    authority: &AuthorityRef,
    own_issuer: Option<&str>,
    member_did: &str,
    now: u64,
) -> Result<Option<MembershipEvidence>, String> {
    let target = target_for(authority, own_issuer);
    let out: StatusOutput =
        call_membership(host, &target, "membership.status", json!({ "member_did": member_did }))
            .await?;
    check_issuer(out.issuer_did.as_deref(), &authority.issuer_did)?;
    check_evidence_bounds(&out.evidence)?;
    if out.member_did != member_did {
        return Err("bad-answer".to_string());
    }
    if evidence_is_empty(&out.evidence) {
        return Ok(None);
    }
    let key = cache_key(&authority.issuer_did, member_did);
    let summary =
        membership::listed_window_summary(&out.evidence, &authority.issuer_did, member_did, now);
    let row = CacheRow {
        issuer_did: authority.issuer_did.clone(),
        member_did: member_did.to_string(),
        evidence: out.evidence.clone(),
        authority_updated_at_secs: out.answered_at_secs,
        read_at_secs: now,
        listed_windows_synced: false,
        valid_from_secs: summary.valid_from_secs,
        valid_until_secs: summary.valid_until_secs,
        intent_suspensions: summary.intent_suspensions,
    };
    put_json(host, STATUS_CACHE, &key, &row).await?;
    Ok(Some(out.evidence))
}
