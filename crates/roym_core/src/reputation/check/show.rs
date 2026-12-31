//! The checks of a card by which a person shows their own record.

use super::{check_nothing_beyond_proof, open_record, proved_view};
use crate::{
    presentation::PresentationView,
    record::{RECORD_SHOWN_DEAL, RECORD_STANDING_CARD, VerifiedRecord},
    reputation::{
        error::CheckError,
        show::{SHOWN_DEAL_VERSION, STANDING_CARD_VERSION, ShownDealPayload, StandingCardPayload},
    },
};

/// A shown deal whose signature and form are checked. What it shows is not.
#[derive(Debug, Clone)]
pub struct OpenedShownDeal {
    pub record_id: String,
    pub signer_did: String,
    pub issued_at_secs: u64,
    pub payload: ShownDealPayload,
}

/// A standing card whose signature and form are checked. Its numbers are the
/// signer's word, and nothing can check them.
#[derive(Debug, Clone)]
pub struct OpenedStandingCard {
    pub record_id: String,
    pub signer_did: String,
    pub issued_at_secs: u64,
    pub payload: StandingCardPayload,
}

/// A shown deal that came in `conversation`.
pub fn open_shown_deal(
    envelope: &str,
    conversation: &str,
    now: u64,
) -> Result<OpenedShownDeal, CheckError> {
    let (verified, payload): (_, ShownDealPayload) =
        open_record(envelope, RECORD_SHOWN_DEAL, SHOWN_DEAL_VERSION, now)?;
    check_sent_here(&verified, &payload.conversation, conversation)?;
    Ok(OpenedShownDeal {
        record_id: verified.record_id,
        signer_did: verified.issuer,
        issued_at_secs: verified.issued_at_secs,
        payload,
    })
}

/// A standing card that came in `conversation`.
pub fn open_standing_card(
    envelope: &str,
    conversation: &str,
    now: u64,
) -> Result<OpenedStandingCard, CheckError> {
    let (verified, payload): (_, StandingCardPayload) =
        open_record(envelope, RECORD_STANDING_CARD, STANDING_CARD_VERSION, now)?;
    check_sent_here(&verified, &payload.conversation, conversation)?;
    if !payload.totals_are_well_formed() {
        return Err(CheckError::RecordRefused("the totals have the wrong form".to_string()));
    }
    Ok(OpenedStandingCard {
        record_id: verified.record_id,
        signer_did: verified.issuer,
        issued_at_secs: verified.issued_at_secs,
        payload,
    })
}

/// The deal that the card shows, when it is proved and the signer is one of its
/// two parties.
pub fn check_shown_deal(
    opened: &OpenedShownDeal,
    now: u64,
) -> Result<PresentationView, CheckError> {
    let view = proved_view(&opened.payload.presentation, now)?;
    let signer = &opened.signer_did;
    if *signer != view.deal.quote_author_did && *signer != view.deal.counterparty_did {
        return Err(CheckError::NotAParty);
    }
    check_nothing_beyond_proof(&view)?;
    Ok(view)
}

/// The card names its signer, and the chat it was sent in, so that a card from
/// another chat is refused. Whether the signer is the person who sent it in
/// this chat is for the receiving node to judge.
fn check_sent_here(
    verified: &VerifiedRecord,
    named: &str,
    conversation: &str,
) -> Result<(), CheckError> {
    let refused = |reason: &str| CheckError::RecordRefused(reason.to_string());
    if verified.subject != verified.issuer {
        return Err(refused("the envelope subject is not the signer"));
    }
    if named != conversation {
        return Err(refused("the card names another chat"));
    }
    Ok(())
}
