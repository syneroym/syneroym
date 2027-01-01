//! Checks what an exchange answered. Nothing about a record is shown as
//! checked before its signatures and its tie to the deal hold here.
//!
//! One call checks a bounded number of signatures, and its answer has a bounded
//! size. What does not fit is listed as not checked.

use std::collections::HashSet;

use serde::Serialize;
use serde_json::Value;
use syneroym_roym_core::{
    membership::{MembershipLabel, MembershipPair},
    method::exchange::reputation::{
        AttachedItem, CheckState, EvidenceItem, EvidenceOutput, ReadAttached, ReadEvidenceInput,
        ReadEvidenceItem, ReadEvidenceOutput, ReadRecord, ReadResponse,
    },
    record::Envelope,
    reputation::{
        check::{self, OpenedEvidence},
        error::CheckError,
        records::WithdrawalLabel,
    },
};
use syneroym_roym_federated_query::{Labeler, MAX_TRUSTED_PAIRS_PER_MEMBER, TrustedIssuer};

/// The most signed records that one call checks, membership records included.
/// Each signature counts each time it is checked.
const MAX_CHECKED_SIGNATURES: usize = 560;
/// The answer of this method stays under this size.
const MAX_READ_ANSWER_BYTES: usize = 900 * 1024;

pub(super) fn checked(
    page: EvidenceOutput,
    input: &ReadEvidenceInput,
    trusted: &[TrustedIssuer],
    now: u64,
) -> ReadEvidenceOutput {
    let wanted = Wanted {
        exchange: &input.exchange,
        subject_did: Some(&input.subject_did),
        record_ids: input.record_ids.as_deref(),
    };
    let mut reader = Reader::new(wanted, trusted, &page.memberships, now);
    reader.left_out(&page.memberships_left_out);
    // Evidence first: what does not fit is checked by asking for its id.
    let records = page.records.iter().map(|item| reader.read(item)).collect();
    let opinions = page.opinions.iter().map(|item| reader.opinion(item)).collect();
    // The friends' parts come after the own page, in the budgets that it left.
    let parts = page.parts.iter().map(|part| reader.part(part, &input.subject_did)).collect();
    ReadEvidenceOutput {
        records,
        totals: page.totals,
        next_cursor: page.next_cursor,
        opinions,
        opinion_totals: page.opinion_totals,
        next_opinions_cursor: page.next_opinions_cursor,
        parts,
    }
}

/// What the records that are read must be about.
#[derive(Clone, Copy)]
pub(in crate::app::reputation_client) struct Wanted<'a> {
    pub exchange: &'a str,
    /// The person asked about, when the read is about one person.
    pub subject_did: Option<&'a str>,
    /// Only these records are checked.
    pub record_ids: Option<&'a [String]>,
}

/// The checks of one read, with the budgets that its records share.
pub(in crate::app::reputation_client) struct Reader<'a> {
    wanted: Wanted<'a>,
    trusted: &'a [TrustedIssuer],
    pairs: &'a [MembershipPair],
    now: u64,
    labeler: Labeler<'a>,
    /// People whose membership was too large for the answer.
    unlabelled: HashSet<String>,
    /// Publishers whose membership records are counted already.
    counted: HashSet<String>,
    /// The agreement and publisher of each record that passed. The subject is
    /// the one asked about, so the two name one record.
    shown: HashSet<(String, String)>,
    /// The same for opinions, which are counted apart.
    shown_opinions: HashSet<(String, String)>,
    signatures: usize,
    answer_bytes: usize,
    /// Nothing more is checked once one record did not fit.
    full: bool,
}

impl<'a> Reader<'a> {
    pub(in crate::app::reputation_client) fn new(
        wanted: Wanted<'a>,
        trusted: &'a [TrustedIssuer],
        pairs: &'a [MembershipPair],
        now: u64,
    ) -> Self {
        let mut labeler = Labeler::new(trusted);
        labeler.add_source(wanted.exchange, pairs);
        Self {
            wanted,
            trusted,
            pairs,
            now,
            labeler,
            unlabelled: HashSet::new(),
            counted: HashSet::new(),
            shown: HashSet::new(),
            shown_opinions: HashSet::new(),
            signatures: 0,
            answer_bytes: 0,
            full: false,
        }
    }

    /// People whose membership the exchange left out. They get no label, which
    /// is not the label of a person with no membership.
    pub(in crate::app::reputation_client) fn left_out(&mut self, dids: &[String]) {
        self.unlabelled.extend(dids.iter().cloned());
    }

    fn label(&mut self, did: &str) -> Option<MembershipLabel> {
        if self.unlabelled.contains(did) {
            return None;
        }
        Some(self.labeler.label_member(self.wanted.exchange, did, self.now))
    }

    fn asked_for(&self, record_id: &str) -> bool {
        self.wanted.record_ids.is_none_or(|ids| ids.iter().any(|id| id == record_id))
    }

    /// Takes the signatures of one record out of the budget, when they fit.
    fn spend(&mut self, author_did: &str, cost: usize) -> bool {
        if self.full || self.signatures + cost > MAX_CHECKED_SIGNATURES {
            self.full = true;
            return false;
        }
        self.signatures += cost;
        self.counted.insert(author_did.to_string());
        true
    }

    /// Whether a checked record still fits in the answer.
    fn keep<T: Serialize>(&mut self, read: &T) -> bool {
        let size = json_len(read);
        if self.answer_bytes + size > MAX_READ_ANSWER_BYTES {
            self.full = true;
            return false;
        }
        self.answer_bytes += size;
        true
    }

    fn read(&mut self, item: &EvidenceItem) -> ReadEvidenceItem {
        let envelope = match &item.envelope {
            Some(envelope) if self.asked_for(&item.record_id) => envelope,
            _ => return unchecked(item),
        };
        let cost = self.cost(item, envelope);
        if !self.spend(&item.publisher_did, cost) {
            return unchecked(item);
        }
        let read = self.check(item, envelope);
        if self.keep(&read) { read } else { unchecked(item) }
    }

    /// How many signatures a check of this item verifies, from the form of its
    /// records alone.
    fn cost(&self, item: &EvidenceItem, envelope: &str) -> usize {
        let record =
            1 + listed(envelope, "/presentation/records") + listed(envelope, "/eep_records");
        let response =
            item.response.as_ref().and_then(|r| r.envelope.as_deref()).map_or(0, |text| {
                // The two halves of the record are checked again with the response.
                3 + listed(text, "/records") + listed(text, "/eep_records")
            });
        let withdrawal =
            usize::from(item.withdrawal.as_ref().is_some_and(|w| w.envelope.is_some()));
        record + response + withdrawal + self.membership_records(&item.publisher_did)
    }

    fn membership_records(&self, publisher: &str) -> usize {
        if self.counted.contains(publisher) {
            return 0;
        }
        self.pairs
            .iter()
            .filter(|pair| {
                pair.member_did == publisher
                    && self.trusted.iter().any(|t| t.issuer_did == pair.issuer_did)
            })
            .take(MAX_TRUSTED_PAIRS_PER_MEMBER)
            .map(|p| {
                let evidence = &p.evidence;
                evidence.credentials.len() + evidence.revocations.len() + evidence.decisions.len()
            })
            .sum()
    }

    fn check(&mut self, item: &EvidenceItem, envelope: &str) -> ReadEvidenceItem {
        let (opened, record) = match self.check_record(item, envelope) {
            Ok(checked) => checked,
            Err(e) => return failed(item, e.code()),
        };
        // An exchange can list one record twice, or two versions of it, each
        // with a good signature.
        let deal = (opened.payload.agreement.clone(), opened.publisher_did.clone());
        if !self.shown.insert(deal) {
            return failed(item, "repeated-record");
        }
        let mut read = unchecked(item);
        read.state = CheckState::Checked;
        read.membership = self.label(&item.publisher_did);
        read.record = Some(record);
        read.response = item.response.as_ref().map(|r| self.response(r, &opened));
        read.withdrawal = item.withdrawal.as_ref().map(|w| self.withdrawal(w, &opened));
        read
    }

    fn check_record(
        &self,
        item: &EvidenceItem,
        envelope: &str,
    ) -> Result<(OpenedEvidence, ReadRecord), CheckError> {
        let opened = check::open_evidence(envelope, self.now)?;
        if opened.record_id != item.record_id
            || opened.publisher_did != item.publisher_did
            || Some(opened.payload.subject_did.as_str()) != self.wanted.subject_did
        {
            return Err(CheckError::RecordRefused(
                "the record is not the one that the exchange describes".to_string(),
            ));
        }
        let view = check::check_deal(&opened, self.wanted.exchange, self.now)?;
        // A time in the future is not a time of receipt.
        let received_at = item.received_at_secs.min(self.now);
        let eep = check::check_contents(&opened, &view, received_at, self.now)?;
        let not_received = opened.payload.not_received.clone();
        Ok((opened, ReadRecord { view, eep, not_received }))
    }

    fn response(
        &self,
        item: &AttachedItem,
        evidence: &OpenedEvidence,
    ) -> ReadAttached<ReadResponse> {
        attached(item, |envelope| {
            let opened = check::open_response(envelope, self.now)?;
            same_record(&opened.record_id, item)?;
            let (view, eep) = check::check_response_with_eeps(&opened, evidence, self.now)?;
            Ok(ReadResponse { text: opened.payload.text, view, eep })
        })
    }

    fn withdrawal(
        &self,
        item: &AttachedItem,
        evidence: &OpenedEvidence,
    ) -> ReadAttached<WithdrawalLabel> {
        attached(item, |envelope| {
            let opened = check::open_withdrawal(envelope, self.now)?;
            same_record(&opened.record_id, item)?;
            check::check_withdrawal(&opened, evidence)?;
            Ok(opened.payload.label)
        })
    }
}

mod opinions;
pub(in crate::app::reputation_client) use opinions::only_if;
mod parts;

/// How many entries the list at `pointer` of the payload holds. A record that
/// cannot be read has none, and fails at its own signature.
fn listed(envelope: &str, pointer: &str) -> usize {
    Envelope::from_json(envelope)
        .ok()
        .and_then(|e| e.payload.pointer(pointer).and_then(Value::as_array).map(Vec::len))
        .unwrap_or(0)
}

fn json_len<T: Serialize>(value: &T) -> usize {
    serde_json::to_vec(value).map_or(usize::MAX, |bytes| bytes.len())
}

fn same_record(record_id: &str, item: &AttachedItem) -> Result<(), CheckError> {
    if record_id == item.record_id {
        return Ok(());
    }
    Err(CheckError::RecordRefused(
        "the record is not the one that the exchange describes".to_string(),
    ))
}

/// What the exchange says about one record, with nothing checked.
fn unchecked(item: &EvidenceItem) -> ReadEvidenceItem {
    ReadEvidenceItem {
        record_id: item.record_id.clone(),
        publisher_did: item.publisher_did.clone(),
        received_at_secs: item.received_at_secs,
        first_received_at_secs: item.first_received_at_secs,
        not_received_changed_at_secs: item.not_received_changed_at_secs,
        removed_at_secs: item.removed_at_secs,
        state: CheckState::NotChecked,
        code: None,
        membership: None,
        record: None,
        response: item.response.as_ref().map(|r| plain(r, CheckState::NotChecked, None)),
        withdrawal: item.withdrawal.as_ref().map(|w| plain(w, CheckState::NotChecked, None)),
    }
}

/// A record that does not check out takes what is attached to it with it.
fn failed(item: &EvidenceItem, code: &str) -> ReadEvidenceItem {
    let code = Some(code.to_string());
    let mut read = unchecked(item);
    read.state = CheckState::Failed;
    read.code.clone_from(&code);
    read.response = item.response.as_ref().map(|r| plain(r, state_of(r), code.clone()));
    read.withdrawal = item.withdrawal.as_ref().map(|w| plain(w, state_of(w), code.clone()));
    read
}

fn state_of(item: &AttachedItem) -> CheckState {
    if item.envelope.is_some() { CheckState::Failed } else { CheckState::NotChecked }
}

fn plain<T>(item: &AttachedItem, state: CheckState, code: Option<String>) -> ReadAttached<T> {
    let code = code.filter(|_| state == CheckState::Failed);
    ReadAttached {
        record_id: item.record_id.clone(),
        received_at_secs: item.received_at_secs,
        for_record_id: item.for_record_id.clone(),
        removed_at_secs: item.removed_at_secs,
        state,
        code,
        content: None,
    }
}

/// A response or a withdrawal. One that fails changes nothing in the view of
/// the record it is beside.
fn attached<T>(
    item: &AttachedItem,
    check: impl FnOnce(&str) -> Result<T, CheckError>,
) -> ReadAttached<T> {
    let Some(envelope) = &item.envelope else {
        return plain(item, CheckState::NotChecked, None);
    };
    match check(envelope) {
        Ok(content) => {
            let mut read = plain(item, CheckState::Checked, None);
            read.content = Some(content);
            read
        }
        Err(e) => plain(item, CheckState::Failed, Some(e.code().to_string())),
    }
}
