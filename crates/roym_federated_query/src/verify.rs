//! Verification of returned envelopes and building result rows.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use syneroym_roym_core::{
    as_listed::as_listed_ready,
    directory::{MAX_REFUSED_RESULTS, MAX_SEARCH_RESULTS},
    intent::{self, IntentKind, IntentStatus, IntentVerdict},
    membership::{IntentRef, MembershipEvidence, MembershipLabel, MembershipPair},
};

use crate::{
    Gathered, LocalPart, Page, SourceReport,
    gather::SourceOutcome,
    merge::{
        CandidateGroup, HitPrice, HitSource, MergedHit, RefusedHit, build_order,
        page_pairs_by_source,
    },
    trust::{Labeler, TrustedIssuer},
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

pub(crate) fn verify_outcomes(
    local: Option<&LocalPart>,
    outcomes: Vec<SourceOutcome>,
    trusted: &[TrustedIssuer],
    now_secs: u64,
) -> Gathered {
    let Collected { mut reports, report_index, mut pages } = collect_reports_and_pages(outcomes);
    pages.sort_by(|a, b| a.0.cmp(&b.0));
    let pairs_by_source = page_pairs_by_source(local, &pages);
    let groups = build_order(local, &pages);
    let mut labeler = Labeler::new(&[], trusted);

    let mut hits = Vec::new();
    let mut refused = Vec::new();
    let mut page_envelopes = Vec::new();
    let mut evidence = Vec::new();
    let mut envelope_checks = 0usize;
    let mut refused_truncated = false;
    let mut hits_truncated = false;
    let total_groups = groups.len();

    for (index, group) in groups.into_iter().enumerate() {
        if envelope_checks >= MAX_ENVELOPE_CHECKS || hits.len() >= MAX_SEARCH_RESULTS as usize {
            hits_truncated = index < total_groups;
            break;
        }
        let Some(winner) = group.occurrences.first() else { continue };
        envelope_checks += 1;
        let verdict = verify_candidate(&winner.result.envelope, now_secs);
        if verdict.verified {
            if let Some((hit, judged_pairs)) =
                build_verified_hit(&group, &pairs_by_source, verdict, &mut labeler, now_secs)
            {
                page_envelopes.push((hit.record_id.clone(), winner.result.envelope.clone()));
                for (source, judged) in judged_pairs {
                    evidence.push(HeldEvidence {
                        source,
                        member_did: hit.issuer.clone(),
                        issuer_did: judged.issuer_did,
                        evidence: judged.evidence,
                    });
                }
                if let Some(index) = report_index.get(&winner.source) {
                    reports[*index].verified += 1;
                }
                hits.push(hit);
            }
        } else {
            let reason = verdict.reason.unwrap_or_else(|| "not verified".to_string());
            if refused.len() < MAX_REFUSED_RESULTS as usize {
                let mut sources: Vec<String> =
                    group.occurrences.iter().map(|o| o.source.clone()).collect();
                sources.sort();
                sources.dedup();
                refused.push(RefusedHit { intent_id: group.intent_id.clone(), reason, sources });
                if let Some(index) = report_index.get(&winner.source) {
                    reports[*index].refused += 1;
                }
            } else {
                refused_truncated = true;
            }
        }
        if hits.len() >= MAX_SEARCH_RESULTS as usize || envelope_checks >= MAX_ENVELOPE_CHECKS {
            if index + 1 < total_groups {
                hits_truncated = true;
            }
            break;
        }
    }

    Gathered {
        page: Page { outcomes: reports, hits, hits_truncated, refused, refused_truncated },
        page_envelopes,
        evidence,
    }
}

type SourcePages = Vec<(String, syneroym_roym_core::browse::BrowseOutput)>;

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
                });
                pages.push((source.address, output));
            }
        }
    }
    Collected { reports, report_index, pages }
}

fn verify_candidate(envelope: &str, now_secs: u64) -> IntentVerdict {
    let mut verdict = intent::verify_envelope(envelope, now_secs);
    // A hit is an offering by contract. A hostile or broken directory can
    // still return a want, so refuse it here instead of drawing it as an
    // offering with no price.
    if verdict.verified && verdict.payload.as_ref().is_some_and(|p| p.kind == IntentKind::Want) {
        verdict.verified = false;
        verdict.reason = Some("not-an-offering".to_string());
    }
    verdict
}

fn build_verified_hit(
    group: &CandidateGroup,
    pairs_by_source: &BTreeMap<String, Vec<MembershipPair>>,
    verdict: IntentVerdict,
    labeler: &mut Labeler<'_>,
    now_secs: u64,
) -> Option<(MergedHit, Vec<(String, crate::trust::JudgedPair)>)> {
    let winner = &group.occurrences[0];
    let payload = verdict.payload.clone()?;
    let issuer = verdict.issuer.clone().unwrap_or_default();
    let record_id = verdict.record_id.clone().unwrap_or_else(|| winner.result.record_id.clone());
    let areas = payload.location.as_ref().map(|l| l.service_area.clone()).unwrap_or_default();
    let intent_ref = IntentRef {
        intent_id: &payload.intent_id,
        categories: Some(&payload.categories),
        areas: Some(&areas),
    };
    let mut judged_pairs = Vec::new();
    let mut sources: Vec<HitSource> = Vec::with_capacity(group.occurrences.len());
    for occ in &group.occurrences {
        let page_pairs = pairs_by_source.get(&occ.source).map(Vec::as_slice).unwrap_or(&[]);
        let outcome = labeler.label_in_page(page_pairs, &issuer, intent_ref, now_secs);
        let label: MembershipLabel = outcome.label;
        if let Some(judged) = outcome.judged {
            judged_pairs.push((occ.source.clone(), judged));
        }
        sources.push(HitSource {
            source: occ.source.clone(),
            record_id: occ.result.record_id.clone(),
            received_at_secs: occ.received_at_secs,
            membership: Some(label),
        });
    }
    let distinct_record_ids: BTreeSet<&str> =
        group.occurrences.iter().map(|o| o.result.record_id.as_str()).collect();
    let issued_at_secs = verdict.issued_at_secs.unwrap_or(winner.result.issued_at_secs);
    let hit = MergedHit {
        intent_id: verdict.intent_id.unwrap_or_else(|| winner.result.intent_id.clone()),
        record_id,
        issuer,
        title: payload.title.clone(),
        summary: payload.summary.clone(),
        categories: payload.categories.clone(),
        conversation_address: verdict.conversation_address.unwrap_or_default(),
        status: serde_str(&verdict.status.unwrap_or(IntentStatus::Active)),
        verified: true,
        revocation_status: verdict.revocation_status.unwrap_or_else(|| "unknown".to_string()),
        age_secs: now_secs.saturating_sub(issued_at_secs),
        sources,
        versions_differ: distinct_record_ids.len() > 1,
        lang: payload.lang.to_string(),
        translations: payload.translations.clone(),
        can_agree_as_listed: as_listed_ready(&payload).is_ok(),
        shop_address: payload.shop_address.clone(),
        thumb_hash: payload.images.first().map(|image| image.thumb_hash.clone()),
        price: payload.price.as_ref().map(|price| HitPrice {
            currency: price.currency.clone(),
            model: price.model,
            amount_minor: price.amount_minor,
        }),
        unit: payload.product.as_ref().map(|product| product.unit.clone()),
    };
    Some((hit, judged_pairs))
}

fn serde_str<T: Serialize>(v: &T) -> String {
    serde_json::to_value(v).ok().and_then(|j| j.as_str().map(str::to_string)).unwrap_or_default()
}
