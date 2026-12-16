//! Membership labels for verified results: a trusted authority's verdict,
//! else an unknown authority, else no credential. Each evidence pair is
//! verified at most once for one page, and at most two trusted pairs are
//! judged for one result.

use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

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

#[derive(Debug, Clone, PartialEq)]
pub struct JudgedPair {
    pub issuer_did: String,
    pub evidence: MembershipEvidence,
}

/// Removes duplicate pairs by `(member_did, issuer_did)`, first in page
/// order stays.
pub(crate) fn dedupe_pairs(pairs: &[MembershipPair]) -> Vec<MembershipPair> {
    let mut unique: Vec<MembershipPair> = Vec::new();
    for pair in pairs {
        let seen = unique
            .iter()
            .any(|p| p.member_did == pair.member_did && p.issuer_did == pair.issuer_did);
        if !seen {
            unique.push(pair.clone());
        }
    }
    unique
}

#[derive(Debug, Default)]
struct Shared {
    checks: BTreeMap<(String, String), VerifiedEvidence>,
    checks_used: usize,
    judge_calls: usize,
}

/// The membership label state of one source page, sharing the verified
/// pair table and caps across a whole find.
#[derive(Debug)]
pub struct Labeler<'a> {
    pairs: Vec<MembershipPair>,
    trusted: &'a [TrustedIssuer],
    shared: Rc<RefCell<Shared>>,
}

impl<'a> Labeler<'a> {
    pub fn new(pairs: &[MembershipPair], trusted: &'a [TrustedIssuer]) -> Self {
        Self {
            pairs: dedupe_pairs(pairs),
            trusted,
            shared: Rc::new(RefCell::new(Shared::default())),
        }
    }

    fn is_trusted(&self, issuer_did: &str) -> bool {
        self.trusted.iter().any(|t| t.issuer_did == issuer_did)
    }

    pub fn pair_checks(&self) -> usize {
        self.shared.borrow().checks_used
    }

    pub fn judge_calls(&self) -> usize {
        self.shared.borrow().judge_calls
    }

    pub fn label(
        &mut self,
        member_did: &str,
        intent: IntentRef<'_>,
        now_secs: u64,
    ) -> MembershipLabel {
        self.label_with_pair(member_did, intent, now_secs).label
    }

    /// Labels one result using this page's pairs.
    pub fn label_with_pair(
        &mut self,
        member_did: &str,
        intent: IntentRef<'_>,
        now_secs: u64,
    ) -> LabelOutcome {
        let pairs = self.pairs.clone();
        self.label_in_page(&pairs, member_did, intent, now_secs)
    }

    /// Labels one result using another page's already-deduplicated pairs,
    /// while sharing the verified pair table and the find-wide caps.
    pub fn label_in_page(
        &mut self,
        page_pairs: &[MembershipPair],
        member_did: &str,
        intent: IntentRef<'_>,
        now_secs: u64,
    ) -> LabelOutcome {
        let member_pairs: Vec<&MembershipPair> =
            page_pairs.iter().filter(|p| p.member_did == member_did).collect();
        let trusted_pairs: Vec<&MembershipPair> = member_pairs
            .iter()
            .copied()
            .filter(|p| self.is_trusted(&p.issuer_did))
            .take(MAX_TRUSTED_PAIRS_PER_MEMBER)
            .collect();
        if trusted_pairs.is_empty() {
            if let Some(pair) = member_pairs.iter().find(|p| !self.is_trusted(&p.issuer_did)) {
                return LabelOutcome {
                    label: MembershipLabel::UnknownAuthority {
                        issuer_did: pair.issuer_did.clone(),
                    },
                    judged: None,
                };
            }
            return LabelOutcome { label: MembershipLabel::NoCredential, judged: None };
        }

        let mut first_verdict: Option<MembershipVerdict> = None;
        let mut first_judged: Option<JudgedPair> = None;
        for pair in trusted_pairs {
            let key = (pair.member_did.clone(), pair.issuer_did.clone());
            let verified = {
                let mut shared = self.shared.borrow_mut();
                if let Some(cached) = shared.checks.get(&key) {
                    cached.clone()
                } else {
                    if shared.checks_used >= MAX_PAIR_CHECKS {
                        return LabelOutcome {
                            label: MembershipLabel::Verdict(MembershipVerdict::Unknown {
                                reason: "check-limit".to_string(),
                            }),
                            judged: None,
                        };
                    }
                    let verified = membership::verify_evidence(
                        &pair.evidence,
                        &pair.issuer_did,
                        &pair.member_did,
                        now_secs,
                    );
                    shared.checks_used += 1;
                    shared.checks.insert(key.clone(), verified.clone());
                    verified
                }
            };
            let verdict = membership::judge(
                &verified,
                &CheckInput {
                    pinned_issuer: Some(&pair.issuer_did),
                    member_did: &pair.member_did,
                    offering: Some(intent),
                    now_secs,
                    evidence_as_of_secs: now_secs,
                },
            );
            self.shared.borrow_mut().judge_calls += 1;
            let judged =
                JudgedPair { issuer_did: pair.issuer_did.clone(), evidence: pair.evidence.clone() };
            if matches!(verdict, MembershipVerdict::Valid { .. }) {
                return LabelOutcome {
                    label: MembershipLabel::Verdict(verdict),
                    judged: Some(judged),
                };
            }
            if first_verdict.is_none() {
                first_verdict = Some(verdict);
                first_judged = Some(judged);
            }
        }
        match first_verdict {
            Some(verdict) => {
                LabelOutcome { label: MembershipLabel::Verdict(verdict), judged: first_judged }
            }
            None => LabelOutcome { label: MembershipLabel::NoCredential, judged: None },
        }
    }
}
