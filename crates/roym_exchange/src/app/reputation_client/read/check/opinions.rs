//! Checks the opinions that an exchange answered, within the budgets that the
//! evidence records of the same read share.

use syneroym_roym_core::{
    method::exchange::{
        opinions::{
            EarlierOpinion, OpinionItem, ReadEarlierOpinion, ReadOpinion, ReadOpinionAnswer,
            ReadOpinionItem,
        },
        reputation::{AttachedItem, CheckState, ReadAttached},
    },
    presentation::PresentationView,
    record::Envelope,
    reputation::{
        check::{self, OpenedOpinion},
        error::CheckError,
        records::WithdrawalLabel,
        windows::{self, WritingLabel},
    },
};

use super::{Reader, attached, listed, plain, same_record, state_of};

/// Signatures that a checked opinion costs besides the records in it: its own.
const OWN_SIGNATURE: usize = 1;

impl Reader<'_> {
    pub(in crate::app::reputation_client) fn opinion(
        &mut self,
        item: &OpinionItem,
    ) -> ReadOpinionItem {
        let envelope = match &item.envelope {
            Some(envelope) if self.asked_for(&item.record_id) => envelope,
            _ => return unchecked(item),
        };
        let cost = self.opinion_cost(item, envelope);
        if !self.spend(&item.author_did, cost) {
            return unchecked(item);
        }
        let read = self.check_opinion_item(item, envelope);
        if self.keep(&read) { read } else { unchecked(item) }
    }

    fn opinion_cost(&self, item: &OpinionItem, envelope: &str) -> usize {
        let version = |text: &str| {
            let records = listed(text, "/presentation/records");
            // With a step the deal is verified a second time, with the step in it.
            let again = if has_step(text) { records + 1 } else { 0 };
            OWN_SIGNATURE + records + again
        };
        let first =
            item.first.as_ref().and_then(|first| first.envelope.as_deref()).map_or(0, version);
        let attached = [&item.response, &item.withdrawal]
            .into_iter()
            .filter(|a| a.as_ref().is_some_and(|a| a.envelope.is_some()))
            .count();
        version(envelope) + first + attached + self.membership_records(&item.author_did)
    }

    fn check_opinion_item(&mut self, item: &OpinionItem, envelope: &str) -> ReadOpinionItem {
        let (opened, opinion) = match self.check_version(item, &item.record_id, envelope) {
            Ok(checked) => checked,
            Err(e) => return failed(item, e.code()),
        };
        let agreement = &opened.payload.agreement;
        let first = item.first.as_ref().map(|first| self.earlier(item, first, agreement));
        let lowered =
            first.as_ref().and_then(|first| first.content.as_ref()).is_some_and(|first| {
                check::check_revision(first.rating, opened.payload.rating).is_err()
            });
        if lowered {
            return failed(item, CheckError::RatingLowered.code());
        }
        // An exchange can list one opinion twice.
        let deal = (opened.payload.agreement.clone(), opened.author_did.clone());
        if !self.shown_opinions.insert(deal) {
            return failed(item, "repeated-record");
        }
        let mut read = unchecked(item);
        read.state = CheckState::Checked;
        read.membership = self.label(&item.author_did);
        read.label = self.writing_label(item);
        read.opinion = Some(opinion);
        read.first = first;
        read.response = item.response.as_ref().map(|r| self.opinion_answer(r, &opened));
        read.withdrawal = item.withdrawal.as_ref().map(|w| self.opinion_withdrawal(w, &opened));
        read
    }

    /// One version of an opinion, against who the exchange says wrote it and
    /// about whom.
    fn check_version(
        &self,
        item: &OpinionItem,
        record_id: &str,
        envelope: &str,
    ) -> Result<(OpenedOpinion, ReadOpinion), CheckError> {
        let opened = check::open_opinion(envelope, self.now)?;
        let about_another =
            self.wanted.subject_did.is_some_and(|subject| opened.payload.subject_did != subject);
        if opened.record_id != record_id || opened.author_did != item.author_did || about_another {
            return Err(CheckError::RecordRefused(
                "the record is not the one that the exchange describes".to_string(),
            ));
        }
        let view = check::check_opinion(&opened, Some(self.wanted.exchange), self.now)?;
        let view = check::check_opinion_contents(&opened, view, self.now)?;
        let read =
            ReadOpinion { rating: opened.payload.rating, text: opened.payload.text.clone(), view };
        Ok((opened, read))
    }

    /// The version that stood when both could first read, which must be about
    /// the same deal as the current one.
    fn earlier(
        &self,
        item: &OpinionItem,
        first: &EarlierOpinion,
        agreement: &str,
    ) -> ReadEarlierOpinion {
        let Some(envelope) = &first.envelope else {
            return ReadEarlierOpinion {
                record_id: first.record_id.clone(),
                received_at_secs: first.received_at_secs,
                state: CheckState::NotChecked,
                code: None,
                content: None,
            };
        };
        let checked =
            self.check_version(item, &first.record_id, envelope).and_then(|(opened, opinion)| {
                if opened.payload.agreement != agreement {
                    return Err(CheckError::RecordRefused(
                        "the first version is about another deal".to_string(),
                    ));
                }
                Ok((opened, opinion))
            });
        let (state, code, content) = match checked {
            Ok((_, opinion)) => (CheckState::Checked, None, Some(opinion)),
            Err(e) => (CheckState::Failed, Some(e.code().to_string()), None),
        };
        ReadEarlierOpinion {
            record_id: first.record_id.clone(),
            received_at_secs: first.received_at_secs,
            state,
            code,
            content,
        }
    }

    fn writing_label(&self, item: &OpinionItem) -> Option<WritingLabel> {
        // A time in the future is not a time of receipt.
        let received = item.first_received_at_secs.min(self.now);
        windows::writing_label(received, item.final_at_secs, item.final_signed_at_secs)
    }

    fn opinion_answer(
        &self,
        item: &AttachedItem,
        opinion: &OpenedOpinion,
    ) -> ReadAttached<ReadOpinionAnswer> {
        attached(item, |envelope| {
            let opened = check::open_response(envelope, self.now)?;
            same_record(&opened.record_id, item)?;
            check::check_opinion_answer(&opened, opinion)?;
            Ok(ReadOpinionAnswer { text: opened.payload.text })
        })
    }

    fn opinion_withdrawal(
        &self,
        item: &AttachedItem,
        opinion: &OpenedOpinion,
    ) -> ReadAttached<WithdrawalLabel> {
        attached(item, |envelope| {
            let opened = check::open_withdrawal(envelope, self.now)?;
            same_record(&opened.record_id, item)?;
            check::check_opinion_withdrawal(&opened, opinion)?;
            Ok(opened.payload.label)
        })
    }
}

/// A checked opinion that is not about the deal, or not by the party, that was
/// asked about shows as failed.
pub(in crate::app::reputation_client) fn only_if(
    read: ReadOpinionItem,
    fits: impl FnOnce(&PresentationView) -> bool,
) -> ReadOpinionItem {
    if read.opinion.as_ref().is_none_or(|opinion| fits(&opinion.view)) {
        return read;
    }
    ReadOpinionItem {
        state: CheckState::Failed,
        code: Some("record-refused".to_string()),
        membership: None,
        label: None,
        opinion: None,
        first: None,
        response: None,
        withdrawal: None,
        ..read
    }
}

fn has_step(envelope: &str) -> bool {
    Envelope::from_json(envelope)
        .is_ok_and(|e| e.payload.get("step").is_some_and(|step| !step.is_null()))
}

/// What the exchange says about one opinion, with nothing checked.
fn unchecked(item: &OpinionItem) -> ReadOpinionItem {
    ReadOpinionItem {
        record_id: item.record_id.clone(),
        author_did: item.author_did.clone(),
        received_at_secs: item.received_at_secs,
        first_received_at_secs: item.first_received_at_secs,
        removed_at_secs: item.removed_at_secs,
        state: CheckState::NotChecked,
        code: None,
        membership: None,
        label: None,
        opinion: None,
        first: None,
        response: item.response.as_ref().map(|r| plain(r, CheckState::NotChecked, None)),
        withdrawal: item.withdrawal.as_ref().map(|w| plain(w, CheckState::NotChecked, None)),
    }
}

/// An opinion that does not check out takes what is attached to it with it.
fn failed(item: &OpinionItem, code: &str) -> ReadOpinionItem {
    let code = Some(code.to_string());
    let mut read = unchecked(item);
    read.state = CheckState::Failed;
    read.code.clone_from(&code);
    read.response = item.response.as_ref().map(|r| plain(r, state_of(r), code.clone()));
    read.withdrawal = item.withdrawal.as_ref().map(|w| plain(w, state_of(w), code.clone()));
    read
}
