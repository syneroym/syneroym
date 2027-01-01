//! Checks the parts that friend exchanges gave. Each part is checked against
//! its own source, as if this node had read that exchange, and never against
//! the exchange that passed it on.

use syneroym_roym_core::{
    membership::MembershipPair,
    method::exchange::reputation::{EvidencePart, ReadEvidencePart},
};

use super::{Reader, Wanted};

impl<'a> Reader<'a> {
    pub(super) fn part(&mut self, part: &'a EvidencePart, subject: &'a str) -> ReadEvidencePart {
        let wanted =
            Wanted { exchange: &part.source, subject_did: Some(subject), record_ids: None };
        self.turn_to(wanted, &part.memberships);
        self.left_out(&part.memberships_left_out);
        let records = part.records.iter().map(|item| self.read(item)).collect();
        let opinions = part.opinions.iter().map(|item| self.opinion(item)).collect();
        ReadEvidencePart {
            source: part.source.clone(),
            outcome: part.outcome,
            records,
            totals: part.totals,
            opinions,
            opinion_totals: part.opinion_totals,
            truncated: part.truncated,
        }
    }

    /// Goes on with the records of another exchange, within the same budgets.
    fn turn_to(&mut self, wanted: Wanted<'a>, pairs: &'a [MembershipPair]) {
        *self = Self {
            signatures: self.signatures,
            answer_bytes: self.answer_bytes,
            full: self.full,
            ..Self::new(wanted, self.trusted, pairs, self.now)
        };
    }
}
