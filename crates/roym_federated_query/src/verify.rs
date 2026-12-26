//! Verification of returned envelopes and building result rows.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use syneroym_roym_core::{
    area::{self, Area},
    as_listed::as_listed_ready,
    browse::{self, BrowseOutput, BrowseQuery, BrowseResult, ResultCheck},
    exchange::{
        MAX_FAILED_CHECKS_PER_FRIEND, MAX_FAILED_FRIEND_CHECKS, MAX_REFUSED_RESULTS,
        MAX_SEARCH_RESULTS,
    },
    intent::{self, IntentKind, IntentStatus, IntentVerdict},
    membership::{IntentRef, MembershipEvidence},
    method::exchange::friends::{self, SearchPart},
    taxonomy::Taxonomy,
};

use crate::{
    Gathered, LocalPart, Page, PartReport, SourceReport,
    gather::SourceOutcome,
    merge::{
        CandidateGroup, HitPrice, HitSource, MergedHit, MergedWantView, RefusedHit,
        SourceCandidate, build_order,
    },
    trust::{JudgedPair, Labeler, TrustedIssuer},
};

/// One find checks at most this many result envelopes: a full page plus
/// the refused cap.
const MAX_ENVELOPE_CHECKS: usize = MAX_SEARCH_RESULTS as usize + MAX_REFUSED_RESULTS as usize;

/// Membership evidence collected from a verified result for retention.
#[derive(Debug, Clone, PartialEq)]
pub struct HeldEvidence {
    pub source: String,
    pub member_did: String,
    pub issuer_did: String,
    pub evidence: MembershipEvidence,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct QueryCheck<'a> {
    pub query: &'a BrowseQuery,
    pub taxonomy: &'a Taxonomy,
}

pub(crate) fn verify_outcomes(
    local: Option<&LocalPart>,
    outcomes: Vec<SourceOutcome>,
    trusted: &[TrustedIssuer],
    query_check: QueryCheck<'_>,
    now_secs: u64,
) -> Gathered {
    let Collected { mut reports, report_index, mut pages } = collect_reports_and_pages(outcomes);
    pages.sort_by(|a, b| a.0.cmp(&b.0));
    let mut labeler = labeler_for(trusted, local, &pages);
    let groups = build_order(local, &pages);
    let mut state = PageState::default();
    let mut budget = CheckBudget::default();
    let total_groups = groups.len();

    for (index, group) in groups.into_iter().enumerate() {
        if budget.is_used_up() || state.hits.len() >= MAX_SEARCH_RESULTS as usize {
            state.hits_truncated = index < total_groups;
            break;
        }
        let GroupAttempt { winner, listed, failed } =
            try_group(&group, query_check, now_secs, &mut budget);
        state.add_refused(&group.intent_id, &failed, &mut reports, &report_index);
        if let Some(winner) = winner
            && let Some((hit, judged_pairs)) =
                build_verified_hit(&winner, &listed, query_check, &mut labeler, now_secs)
        {
            state
                .page_envelopes
                .push((hit.record_id.clone(), winner.occurrence.result.envelope.clone()));
            for judged in judged_pairs {
                state.add_evidence(&judged, &hit.issuer, &labeler);
            }
            let copy = winner.occurrence;
            if let Some(tally) = tally(&mut reports, &report_index, &copy.source, copy.origin()) {
                *tally.verified += 1;
            }
            state.hits.push(hit);
        }
        if state.hits.len() >= MAX_SEARCH_RESULTS as usize || budget.is_used_up() {
            if index + 1 < total_groups {
                state.hits_truncated = true;
            }
            break;
        }
    }
    mark_skipped_parts(&mut reports, &report_index, &budget);

    Gathered {
        page: Page {
            outcomes: reports,
            hits: state.hits,
            hits_truncated: state.hits_truncated,
            refused: state.refused,
            refused_truncated: state.refused_truncated,
        },
        page_envelopes: state.page_envelopes,
        evidence: state.evidence,
    }
}

/// The key the labeler keeps one exchange's evidence under. A friend's part
/// stays apart from the same exchange when the person asks it directly.
fn evidence_key(answering: &str, name: &str) -> String {
    if name == answering { name.to_string() } else { format!("{answering}>{name}") }
}

fn labeler_for<'a>(
    trusted: &'a [TrustedIssuer],
    local: Option<&LocalPart>,
    pages: &SourcePages,
) -> Labeler<'a> {
    let mut labeler = Labeler::new(trusted);
    if let Some(local) = local {
        labeler.add_source(&local.source, &local.output.memberships);
    }
    for (source, output) in pages {
        labeler.add_source(source, &output.memberships);
        for part in &output.parts {
            labeler.add_source(&evidence_key(source, &part.source), &part.memberships);
        }
    }
    labeler
}

/// The exchange that answered, and one friend of it.
type PartKey = (String, String);

/// The envelope checks one find may still make. The person did not choose the
/// node a friend copy comes from, so friend copies must not use up the checks
/// that good results need.
#[derive(Default)]
struct CheckBudget {
    used: usize,
    failed_friend_checks: usize,
    failed_by_part: BTreeMap<PartKey, usize>,
    skipped_parts: BTreeSet<PartKey>,
}

impl CheckBudget {
    fn is_used_up(&self) -> bool {
        self.used >= MAX_ENVELOPE_CHECKS
    }

    /// Whether this copy may be checked. A friend copy that a limit stops is
    /// noted, so its part says there is more.
    fn admits(&mut self, copy: &SourceCandidate) -> bool {
        if self.is_used_up() {
            return false;
        }
        if !copy.is_friend_copy() {
            return true;
        }
        let part = (copy.source.clone(), copy.origin().to_string());
        let failed_here = self.failed_by_part.get(&part).copied().unwrap_or(0);
        if self.failed_friend_checks >= MAX_FAILED_FRIEND_CHECKS
            || failed_here >= MAX_FAILED_CHECKS_PER_FRIEND
        {
            self.skipped_parts.insert(part);
            return false;
        }
        true
    }

    fn record_failure(&mut self, copy: &SourceCandidate) {
        if copy.is_friend_copy() {
            self.failed_friend_checks += 1;
            let part = (copy.source.clone(), copy.origin().to_string());
            *self.failed_by_part.entry(part).or_default() += 1;
        }
    }
}

/// The counters a copy adds to.
struct Tally<'a> {
    verified: &'a mut u32,
    refused: &'a mut u32,
}

/// The counters of the exchange that answered, or of its friend part when
/// the copy came from a friend.
fn tally<'a>(
    reports: &'a mut [SourceReport],
    report_index: &BTreeMap<String, usize>,
    answering: &str,
    origin: &str,
) -> Option<Tally<'a>> {
    let report = reports.get_mut(*report_index.get(answering)?)?;
    if origin == answering {
        return Some(Tally { verified: &mut report.verified, refused: &mut report.refused });
    }
    let part = report.parts.iter_mut().find(|part| part.source == origin)?;
    Some(Tally { verified: &mut part.verified, refused: &mut part.refused })
}

fn mark_skipped_parts(
    reports: &mut [SourceReport],
    report_index: &BTreeMap<String, usize>,
    budget: &CheckBudget,
) {
    for (answering, friend) in &budget.skipped_parts {
        let Some(report) = report_index.get(answering).and_then(|index| reports.get_mut(*index))
        else {
            continue;
        };
        for part in report.parts.iter_mut().filter(|part| &part.source == friend) {
            part.truncated = true;
        }
    }
}

#[derive(Default)]
struct PageState {
    hits: Vec<MergedHit>,
    hits_truncated: bool,
    refused: Vec<RefusedHit>,
    refused_truncated: bool,
    page_envelopes: Vec<(String, String)>,
    evidence: Vec<HeldEvidence>,
    seen_evidence: BTreeSet<(String, usize)>,
}

impl PageState {
    fn push_refused(&mut self, intent_id: &str, reason: String, sources: Vec<String>) -> bool {
        if self.refused.len() >= MAX_REFUSED_RESULTS as usize {
            self.refused_truncated = true;
            return false;
        }
        self.refused.push(RefusedHit { intent_id: intent_id.to_string(), reason, sources });
        true
    }

    /// Lists one refused offering, naming where its bad copies came from, and
    /// counts each copy against that exchange or friend.
    fn add_refused(
        &mut self,
        intent_id: &str,
        failed: &[FailedCopy],
        reports: &mut [SourceReport],
        report_index: &BTreeMap<String, usize>,
    ) {
        let Some(first) = failed.first() else { return };
        let mut sources: Vec<String> = failed.iter().map(|copy| copy.origin.clone()).collect();
        sources.sort();
        sources.dedup();
        if !self.push_refused(intent_id, first.reason.clone(), sources) {
            return;
        }
        for copy in failed {
            if let Some(tally) = tally(reports, report_index, &copy.source, &copy.origin) {
                *tally.refused += 1;
            }
        }
    }

    fn add_evidence(&mut self, judged: &JudgedCopy, member_did: &str, labeler: &Labeler<'_>) {
        let JudgedCopy { key, name, pair } = judged;
        if !self.seen_evidence.insert((key.clone(), pair.pair_index())) {
            return;
        }
        let Some(found) = labeler.judged_pair(key, *pair) else { return };
        self.evidence.push(HeldEvidence {
            source: name.clone(),
            member_did: member_did.to_string(),
            issuer_did: found.issuer_did.to_string(),
            evidence: found.evidence.clone(),
        });
    }
}

/// A trusted pair that judged one result: the key the labeler holds it under,
/// and the exchange it came from.
struct JudgedCopy {
    key: String,
    name: String,
    pair: JudgedPair,
}

type SourcePages = Vec<(String, BrowseOutput)>;

struct Collected {
    reports: Vec<SourceReport>,
    report_index: BTreeMap<String, usize>,
    pages: SourcePages,
}

fn collect_reports_and_pages(outcomes: Vec<SourceOutcome>) -> Collected {
    let mut reports = Vec::new();
    let mut report_index = BTreeMap::new();
    let mut pages = Vec::new();
    for outcome in outcomes {
        match outcome {
            SourceOutcome::Error { source, error } => {
                report_index.insert(source.address.clone(), reports.len());
                reports.push(SourceReport {
                    source: source.address,
                    verified: 0,
                    refused: 0,
                    truncated: false,
                    error: Some(error),
                    parts: Vec::new(),
                    friends: Vec::new(),
                });
            }
            SourceOutcome::Success { source, output } => {
                report_index.insert(source.address.clone(), reports.len());
                reports.push(SourceReport {
                    source: source.address.clone(),
                    verified: 0,
                    refused: 0,
                    truncated: output.truncated.results,
                    error: None,
                    parts: output.parts.iter().map(part_report).collect(),
                    friends: friends::clean_friends(output.friends.clone()),
                });
                pages.push((source.address, output));
            }
        }
    }
    Collected { reports, report_index, pages }
}

fn part_report(part: &SearchPart) -> PartReport {
    PartReport {
        source: part.source.clone(),
        outcome: part.outcome,
        verified: 0,
        refused: 0,
        truncated: false,
        next_cursor: part.next_cursor.clone(),
    }
}

struct FailedCopy {
    source: String,
    origin: String,
    reason: String,
}

impl FailedCopy {
    fn new(copy: &SourceCandidate, reason: String) -> Self {
        Self { source: copy.source.clone(), origin: copy.origin().to_string(), reason }
    }
}

struct GroupWinner<'a> {
    occurrence: &'a SourceCandidate,
    verdict: IntentVerdict,
    check: ResultCheck,
}

struct GroupAttempt<'a> {
    winner: Option<GroupWinner<'a>>,
    listed: Vec<&'a SourceCandidate>,
    failed: Vec<FailedCopy>,
}

fn try_group<'a>(
    group: &'a CandidateGroup,
    query_check: QueryCheck<'_>,
    now_secs: u64,
    budget: &mut CheckBudget,
) -> GroupAttempt<'a> {
    let mut winner: Option<GroupWinner<'a>> = None;
    let mut listed: Vec<&'a SourceCandidate> = Vec::new();
    let mut failed = Vec::new();
    for occurrence in &group.occurrences {
        if let Some(current) = &winner {
            if occurrence.result.envelope == current.occurrence.result.envelope {
                if claims_match(&current.verdict, &occurrence.result) {
                    listed.push(occurrence);
                } else {
                    let reason = "envelope-claims-mismatch".to_string();
                    failed.push(FailedCopy::new(occurrence, reason));
                }
                continue;
            }
            // An older or reworded copy could pass, and would use a check
            // that another offering needs.
            if occurrence.is_friend_copy() {
                continue;
            }
        }
        if !budget.admits(occurrence) {
            continue;
        }
        budget.used += 1;
        let (verdict, check) = verify_candidate(
            &occurrence.result.envelope,
            &occurrence.result,
            query_check,
            now_secs,
        );
        match check_claims(verdict, &occurrence.result) {
            Ok(verdict) => {
                if winner.is_none()
                    && let Some(check) = check
                {
                    winner = Some(GroupWinner { occurrence, verdict, check });
                }
                listed.push(occurrence);
            }
            Err(reason) => {
                budget.record_failure(occurrence);
                failed.push(FailedCopy::new(occurrence, reason));
            }
        }
    }
    GroupAttempt { winner, listed, failed }
}

fn claims_match(verdict: &IntentVerdict, result: &BrowseResult) -> bool {
    verdict.intent_id.as_deref() == Some(result.intent_id.as_str())
        && verdict.record_id.as_deref() == Some(result.record_id.as_str())
        && verdict.issued_at_secs == Some(result.issued_at_secs)
}

fn check_claims(verdict: IntentVerdict, result: &BrowseResult) -> Result<IntentVerdict, String> {
    if !verdict.verified {
        return Err(verdict.reason.unwrap_or_else(|| "not verified".to_string()));
    }
    if !claims_match(&verdict, result) {
        return Err("envelope-claims-mismatch".to_string());
    }
    Ok(verdict)
}

fn verify_candidate(
    envelope: &str,
    result: &BrowseResult,
    query_check: QueryCheck<'_>,
    now_secs: u64,
) -> (IntentVerdict, Option<ResultCheck>) {
    let mut verdict = intent::verify_envelope(envelope, now_secs);
    // A hit must have the kind the query asked for. A hostile or broken
    // exchange can return an offering for `kind: want` or a want for
    // `kind: offer`, so refuse it here instead of drawing the wrong kind.
    if verdict.verified
        && let Some(payload) = verdict.payload.as_ref()
    {
        let reason = match (payload.kind, query_check.query.kind()) {
            (IntentKind::Want, IntentKind::Offer) => Some("not-an-offering"),
            (IntentKind::Offer, IntentKind::Want) => Some("not-a-want"),
            _ => None,
        };
        if let Some(reason) = reason {
            verdict.verified = false;
            verdict.reason = Some(reason.to_string());
            return (verdict, None);
        }
        let issued_at_secs = verdict.issued_at_secs.unwrap_or(result.issued_at_secs);
        let issuer = verdict.issuer.as_deref();
        let check = browse::check_result(
            query_check.query,
            query_check.taxonomy,
            payload,
            issued_at_secs,
            result,
            issuer,
            now_secs,
        );
        if !check.matches_query {
            verdict.verified = false;
            verdict.reason = Some("fails-query".to_string());
            return (verdict, None);
        }
        return (verdict, Some(check));
    }
    (verdict, None)
}

fn build_verified_hit(
    winner: &GroupWinner<'_>,
    listed: &[&SourceCandidate],
    query_check: QueryCheck<'_>,
    labeler: &mut Labeler<'_>,
    now_secs: u64,
) -> Option<(MergedHit, Vec<JudgedCopy>)> {
    let GroupWinner { occurrence: winner, verdict, check } = winner;
    let payload = verdict.payload.as_ref()?;
    let issuer = verdict.issuer.clone().unwrap_or_default();
    let record_id = verdict.record_id.clone().unwrap_or_else(|| winner.result.record_id.clone());
    let areas = payload.areas();
    let intent_ref = IntentRef {
        intent_id: &payload.intent_id,
        categories: Some(&payload.categories),
        areas: Some(&areas),
    };
    let mut judged_pairs = Vec::new();
    let mut sources: Vec<HitSource> = Vec::with_capacity(listed.len());
    for occurrence in listed {
        for name in &occurrence.names {
            let key = evidence_key(&occurrence.source, name);
            let outcome = labeler.label(&key, &issuer, intent_ref, now_secs);
            if let Some(pair) = outcome.judged {
                judged_pairs.push(JudgedCopy { key, name: name.clone(), pair });
            }
            sources.push(HitSource {
                source: name.clone(),
                via: (*name != occurrence.source).then(|| occurrence.source.clone()),
                record_id: occurrence.result.record_id.clone(),
                received_at_secs: occurrence.received_at_secs,
                membership: Some(outcome.label),
            });
        }
    }
    // What the person's own exchanges hold comes before what only a friend
    // holds, also when the friend's version is the one shown.
    sources.sort_by_key(|source| source.via.is_some());
    let distinct_record_ids: BTreeSet<&str> =
        listed.iter().map(|o| o.result.record_id.as_str()).collect();
    let issued_at_secs = verdict.issued_at_secs.unwrap_or(winner.result.issued_at_secs);
    let distance_m = query_check.query.area.as_ref().and_then(|query_area| {
        if !matches!(query_area, Area::Circle { .. } | Area::Bbox { .. }) {
            return None;
        }
        areas.iter().filter_map(|area| area::center_distance_m(query_area, area)).min()
    });
    let hit = MergedHit {
        intent_id: verdict.intent_id.clone().unwrap_or_else(|| winner.result.intent_id.clone()),
        record_id,
        issuer,
        title: payload.title.clone(),
        summary: payload.summary.clone(),
        kind: payload.kind,
        want: want_view(payload),
        categories: payload.categories.clone(),
        conversation_address: verdict.conversation_address.clone().unwrap_or_default(),
        status: serde_str(&verdict.status.unwrap_or(IntentStatus::Active)),
        verified: true,
        revocation_status: verdict
            .revocation_status
            .clone()
            .unwrap_or_else(|| "unknown".to_string()),
        age_secs: now_secs.saturating_sub(issued_at_secs),
        sources,
        versions_differ: distinct_record_ids.len() > 1,
        lang: payload.lang.to_string(),
        translations: payload.translations.clone(),
        can_agree_as_listed: as_listed_ready(payload).is_ok(),
        shop_address: payload.shop_address.clone(),
        thumb_hash: payload.images.first().map(|image| image.thumb_hash.clone()),
        price: payload.price.as_ref().map(|price| HitPrice {
            currency: price.currency.clone(),
            model: price.model,
            amount_minor: price.amount_minor,
        }),
        unit: payload.product.as_ref().map(|product| product.unit.clone()),
        area_match: check.area_match.clone(),
        distance_m,
    };
    Some((hit, judged_pairs))
}

fn want_view(payload: &intent::IntentPayload) -> Option<MergedWantView> {
    if payload.kind != IntentKind::Want {
        return None;
    }
    let want = payload.want.as_ref()?;
    Some(MergedWantView {
        description: want.description.clone(),
        area: want.area.clone(),
        window: want.window,
        closes_at_secs: want.closes_at_secs,
        gives: want.gives.clone(),
        budget: want.budget.clone(),
    })
}

fn serde_str<T: Serialize>(v: &T) -> String {
    serde_json::to_value(v).ok().and_then(|j| j.as_str().map(str::to_string)).unwrap_or_default()
}
