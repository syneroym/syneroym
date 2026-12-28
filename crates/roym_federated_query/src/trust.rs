//! Membership labels for verified results: a trusted authority's verdict,
//! else an unknown authority, else no credential. Each evidence pair is
//! verified at most once for one source page, and at most two trusted pairs
//! are judged for one result.

use std::collections::{BTreeMap, BTreeSet};

use syneroym_roym_core::membership::{
    self, CheckInput, IntentRef, MembershipEvidence, MembershipLabel, MembershipPair,
    MembershipVerdict, VerifiedEvidence,
};

/// The most trusted pairs verified for one member in a result.
pub const MAX_TRUSTED_PAIRS_PER_MEMBER: usize = 2;
/// The most evidence pairs verified for one find.
pub const MAX_PAIR_CHECKS: usize = 70;

/// One authority the person trusts, as the library needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustedIssuer {
    pub issuer_did: String,
    pub label: String,
}

/// The labelled verdict and, when a trusted pair judged the result, the
/// pair that produced the label.
#[derive(Debug, Clone, PartialEq)]
pub struct LabelOutcome {
    pub label: MembershipLabel,
    pub judged: Option<JudgedPair>,
}

/// A judged pair as its index in its source's deduplicated pair list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JudgedPair(usize);

impl JudgedPair {
    pub fn pair_index(self) -> usize {
        self.0
    }
}

/// The issuer and evidence of one judged pair, borrowed from the labeler.
#[derive(Debug, Clone, Copy)]
pub struct JudgedPairRef<'a> {
    pub issuer_did: &'a str,
    pub evidence: &'a MembershipEvidence,
}

/// Removes duplicate pairs by `(member_did, issuer_did)`, first in page
/// order stays.
pub(crate) fn dedupe_pairs(pairs: &[MembershipPair]) -> Vec<MembershipPair> {
    let mut seen = BTreeSet::new();
    let mut unique = Vec::new();
    for pair in pairs {
        if seen.insert((pair.member_did.as_str(), pair.issuer_did.as_str())) {
            unique.push(pair.clone());
        }
    }
    unique
}

/// One source's pairs, indexed by member once, plus the verified evidence
/// of each pair checked so far. The cache key is the pair's own index, so
/// two sources never share evidence for the same member and issuer.
#[derive(Debug, Default)]
struct SourcePairs {
    pairs: Vec<MembershipPair>,
    by_member: BTreeMap<String, Vec<usize>>,
    checks: BTreeMap<usize, VerifiedEvidence>,
}

impl SourcePairs {
    fn new(pairs: Vec<MembershipPair>) -> Self {
        let mut by_member: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (index, pair) in pairs.iter().enumerate() {
            by_member.entry(pair.member_did.clone()).or_default().push(index);
        }
        Self { pairs, by_member, checks: BTreeMap::new() }
    }
}

/// The membership label state of one find, with one verified-pair table per
/// source and one pair-check cap across the find.
#[derive(Debug)]
pub struct Labeler<'a> {
    trusted: &'a [TrustedIssuer],
    sources: BTreeMap<String, SourcePairs>,
    checks_used: usize,
    judge_calls: usize,
}

impl<'a> Labeler<'a> {
    pub fn new(trusted: &'a [TrustedIssuer]) -> Self {
        Self { trusted, sources: BTreeMap::new(), checks_used: 0, judge_calls: 0 }
    }

    /// Adds one source page's pairs, deduplicated in page order.
    pub fn add_source(&mut self, source: &str, pairs: &[MembershipPair]) {
        self.sources.insert(source.to_string(), SourcePairs::new(dedupe_pairs(pairs)));
    }

    fn is_trusted(&self, issuer_did: &str) -> bool {
        self.trusted.iter().any(|t| t.issuer_did == issuer_did)
    }

    pub fn pair_checks(&self) -> usize {
        self.checks_used
    }

    pub fn judge_calls(&self) -> usize {
        self.judge_calls
    }

    pub fn label(
        &mut self,
        source: &str,
        member_did: &str,
        intent: IntentRef<'_>,
        now_secs: u64,
    ) -> LabelOutcome {
        self.judged_label(source, member_did, Some(intent), now_secs)
    }

    /// The label of a member when no offering is in question, so no scope is
    /// checked.
    pub fn label_member(
        &mut self,
        source: &str,
        member_did: &str,
        now_secs: u64,
    ) -> MembershipLabel {
        self.judged_label(source, member_did, None, now_secs).label
    }

    fn judged_label(
        &mut self,
        source: &str,
        member_did: &str,
        intent: Option<IntentRef<'_>>,
        now_secs: u64,
    ) -> LabelOutcome {
        let Some(source_pairs) = self.sources.get(source) else {
            return LabelOutcome { label: MembershipLabel::NoCredential, judged: None };
        };
        let indices: Vec<usize> =
            source_pairs.by_member.get(member_did).cloned().unwrap_or_default();
        let mut trusted_indices = Vec::with_capacity(MAX_TRUSTED_PAIRS_PER_MEMBER);
        let mut untrusted_issuer: Option<String> = None;
        for &index in &indices {
            let pair = &source_pairs.pairs[index];
            if self.is_trusted(&pair.issuer_did) {
                if trusted_indices.len() < MAX_TRUSTED_PAIRS_PER_MEMBER {
                    trusted_indices.push(index);
                }
            } else if untrusted_issuer.is_none() {
                untrusted_issuer = Some(pair.issuer_did.clone());
            }
        }
        if trusted_indices.is_empty() {
            if let Some(issuer_did) = untrusted_issuer {
                return LabelOutcome {
                    label: MembershipLabel::UnknownAuthority { issuer_did },
                    judged: None,
                };
            }
            return LabelOutcome { label: MembershipLabel::NoCredential, judged: None };
        }

        let mut first: Option<(String, MembershipVerdict, JudgedPair)> = None;
        for index in trusted_indices {
            if !self.ensure_verified(source, index, now_secs) {
                let issuer_did = self
                    .sources
                    .get(source)
                    .map(|pairs| pairs.pairs[index].issuer_did.clone())
                    .unwrap_or_default();
                return LabelOutcome {
                    label: MembershipLabel::Verdict {
                        issuer_did,
                        verdict: MembershipVerdict::Unknown { reason: "check-limit".to_string() },
                    },
                    judged: None,
                };
            }
            let (issuer_did, verdict) =
                self.judge_pair(source, index, member_did, intent, now_secs);
            let judged = JudgedPair(index);
            if matches!(verdict, MembershipVerdict::Valid { .. }) {
                return LabelOutcome {
                    label: MembershipLabel::Verdict { issuer_did, verdict },
                    judged: Some(judged),
                };
            }
            if first.is_none() {
                first = Some((issuer_did, verdict, judged));
            }
        }
        match first {
            Some((issuer_did, verdict, judged)) => LabelOutcome {
                label: MembershipLabel::Verdict { issuer_did, verdict },
                judged: Some(judged),
            },
            None => LabelOutcome { label: MembershipLabel::NoCredential, judged: None },
        }
    }

    /// Makes sure the pair at `index` has verified evidence, within the
    /// find-wide pair cap. Returns false when the cap refuses a new check.
    fn ensure_verified(&mut self, source: &str, index: usize, now_secs: u64) -> bool {
        let already =
            self.sources.get(source).is_some_and(|pairs| pairs.checks.contains_key(&index));
        if already {
            return true;
        }
        if self.checks_used >= MAX_PAIR_CHECKS {
            return false;
        }
        let verified = match self.sources.get(source).and_then(|pairs| pairs.pairs.get(index)) {
            Some(pair) => membership::verify_evidence(
                &pair.evidence,
                &pair.issuer_did,
                &pair.member_did,
                now_secs,
            ),
            None => return false,
        };
        if let Some(pairs) = self.sources.get_mut(source) {
            pairs.checks.insert(index, verified);
            self.checks_used += 1;
        }
        true
    }

    fn judge_pair(
        &mut self,
        source: &str,
        index: usize,
        member_did: &str,
        intent: Option<IntentRef<'_>>,
        now_secs: u64,
    ) -> (String, MembershipVerdict) {
        let (issuer_did, verdict) = {
            let Some(pairs) = self.sources.get(source) else {
                return (
                    String::new(),
                    MembershipVerdict::Unknown { reason: "no-evidence".to_string() },
                );
            };
            let Some(pair) = pairs.pairs.get(index) else {
                return (
                    String::new(),
                    MembershipVerdict::Unknown { reason: "no-evidence".to_string() },
                );
            };
            let Some(verified) = pairs.checks.get(&index) else {
                return (
                    pair.issuer_did.clone(),
                    MembershipVerdict::Unknown { reason: "no-evidence".to_string() },
                );
            };
            let verdict = membership::judge(
                verified,
                &CheckInput {
                    pinned_issuer: Some(&pair.issuer_did),
                    member_did,
                    offering: intent,
                    now_secs,
                    evidence_as_of_secs: now_secs,
                },
            );
            (pair.issuer_did.clone(), verdict)
        };
        self.judge_calls += 1;
        (issuer_did, verdict)
    }

    /// Returns the issuer and evidence of a judged pair in one source.
    pub fn judged_pair(&self, source: &str, judged: JudgedPair) -> Option<JudgedPairRef<'_>> {
        let pairs = self.sources.get(source)?;
        if !pairs.checks.contains_key(&judged.0) {
            return None;
        }
        let pair = pairs.pairs.get(judged.0)?;
        Some(JudgedPairRef { issuer_did: &pair.issuer_did, evidence: &pair.evidence })
    }
}
