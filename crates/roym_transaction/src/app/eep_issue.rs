//! Issue inside a deal: the pass that turns a formed `eep-issue` agreement
//! into version 1, the `eep` card and the `issued` commitment state.
//!
//! The pass is idempotent and runs after every sync and every drive. The
//! ledger row `eep-sent:<agreement>:<commitment>` is written last, so a crash
//! anywhere before it is repaired by the next pass.

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    deal::{
        Commitment, CommitmentKind, DealTerms,
        transition::{CommitmentState, EepOutcome, is_final},
    },
    eep::{
        self, Cause, CommitmentEep, EepError, EepIssueTerms, EepPayload, IssueFacts, ReturnFacts,
    },
    envelope::Response,
    method::{
        SiblingError, call_sibling,
        obligation::{
            CanIssueInput, CanIssueOutput, ForDeal, HeldCheckInput, HeldCheckOutput, IssueInput,
            IssueOutput, ReceiveInput, ReceiveOutput, TransferCheckInput, TransferCheckOutput,
            TransferSide,
        },
    },
    paging,
    progress::{AgreementEvent, AgreementState},
    record::{self, Envelope, RECORD_EEP, VerifiedRecord, VerifyOptions},
    services,
    transaction::DealRole,
};

use super::{
    AGREEMENTS, AgreementRow, LEDGER, OutgoingCard, eep_cards, get_row,
    hooks::HoldDeal,
    ledger::{LedgerKind, LedgerRow},
    progress_ops, put_row, send_card_and_file,
};

/// The ledger row that ends the pass for one commitment. Its `state` is
/// `sent`, `ended` or `refused`, and it is never deleted.
pub(crate) fn eep_sent_id(agreement: &str, commitment_id: &str) -> String {
    format!("eep-sent:{agreement}:{commitment_id}")
}

/// One `eep-issue` commitment the pass must look at, with the parties the
/// version must name.
pub(crate) struct IssueTarget<'a> {
    pub(crate) agreement: &'a AgreementRow,
    pub(crate) commitment: &'a Commitment,
    pub(crate) role: DealRole,
    pub(crate) terms: EepIssueTerms,
}

impl IssueTarget<'_> {
    /// True when this node signed the EEP: it gives the `eep-issue`.
    pub(crate) fn gives(&self) -> bool {
        self.commitment.giver == self.role
    }

    pub(crate) fn issuer_did(&self) -> String {
        HoldDeal::of(self.agreement).party_did(self.commitment.giver).to_string()
    }

    pub(crate) fn holder_did(&self) -> String {
        HoldDeal::of(self.agreement).party_did(self.commitment.giver.other()).to_string()
    }

    pub(crate) fn facts(&self) -> IssueFacts {
        IssueFacts {
            agreement: self.agreement.quote_record_id.clone(),
            commitment_id: self.commitment.commitment_id.clone(),
            issuer_did: self.issuer_did(),
            holder_did: self.holder_did(),
            currency: self.agreement.terms.currency.clone(),
            face_value_minor: self.terms.face_value_minor,
            expires_in_secs: self.terms.expires_in_secs,
            transferable: self.terms.transferable,
            home_exchange: self.agreement.terms.home_exchange.clone(),
        }
    }
}

/// This node's role in `row`, if it is a party.
pub(crate) fn role_of(row: &AgreementRow, owner: &str) -> Option<DealRole> {
    if row.quote_author_did == owner {
        Some(DealRole::QuoteAuthor)
    } else if row.counterparty_did == owner {
        Some(DealRole::Counterparty)
    } else {
        None
    }
}

/// The `eep-issue` commitments of a formed agreement that this node must
/// settle: the ones it gives, and the one it receives as the quote author
/// (then it is the holder and the writer). A final commitment needs no
/// version.
pub(crate) fn targets<'a>(row: &'a AgreementRow, owner: &str) -> Vec<IssueTarget<'a>> {
    let Some(role) = role_of(row, owner) else {
        return Vec::new();
    };
    row.terms
        .commitments
        .iter()
        .filter(|c| c.kind == CommitmentKind::EepIssue)
        .filter_map(|c| {
            let gives = c.giver == role;
            let holder_writer = !gives && role == DealRole::QuoteAuthor;
            if !gives && !holder_writer {
                return None;
            }
            let value = c.eep.as_ref()?;
            let CommitmentEep::Issue(terms) = eep::parse_commitment_eep(c.kind, value).ok()? else {
                return None;
            };
            Some(IssueTarget { agreement: row, commitment: c, role, terms })
        })
        .collect()
}

/// Runs the issue pass over every agreement of `conversation`.
pub(crate) async fn run<H: AppHost>(host: &H, conversation: &str, owner: &str, now: u64) {
    let filter = json!({ "conversation": conversation }).to_string();
    let Ok(rows) = paging::query_all::<_, AgreementRow>(host, AGREEMENTS, Some(filter)).await
    else {
        return;
    };
    for row in rows.iter().filter(|r| r.state == Some(AgreementState::Agreed)) {
        for target in targets(row, owner) {
            // Boxed: the issue step's future is large, and the sync that runs
            // the pass is already deep.
            let _ = Box::pin(issue_one(host, &target, now)).await;
        }
    }
}

/// One commitment. A storage or sibling fault leaves no ledger row, so the
/// next pass tries again.
async fn issue_one<H: AppHost>(host: &H, target: &IssueTarget<'_>, now: u64) -> Result<(), String> {
    let agreement = &target.agreement.quote_record_id;
    let commitment_id = &target.commitment.commitment_id;
    let id = eep_sent_id(agreement, commitment_id);
    if get_row::<LedgerRow, _>(host, LEDGER, &id).await?.is_some() {
        return Ok(());
    }

    let state = target
        .agreement
        .commitments
        .iter()
        .find(|p| &p.commitment_id == commitment_id)
        .map(|p| p.state);
    let Some(state) = state else { return Ok(()) };
    if let Some(value) = final_ledger_value(state) {
        return write_outcome(host, agreement, commitment_id, value, now).await;
    }
    if state != CommitmentState::Promised {
        return Ok(());
    }

    let Some(envelope) = obtain_version(host, target).await? else {
        return Ok(());
    };

    if target.gives() && !send_version_card(host, target.agreement, &envelope, now).await {
        // No card, no ledger row and no move: the next pass sends again.
        return Ok(());
    }
    if !target.gives() {
        match receive_version(host, &envelope).await {
            Ok(()) => {}
            Err(ReceiveFailure::Fault) => return Ok(()),
            Err(ReceiveFailure::Refused) => {
                return write_outcome(host, agreement, commitment_id, "refused", now).await;
            }
        }
    }

    let facts = target.facts();
    if verify_issue_version(&envelope, &facts, now).is_err() {
        return write_outcome(host, agreement, commitment_id, "refused", now).await;
    }

    if target.role == DealRole::QuoteAuthor
        && progress_ops::transition_at(
            host,
            agreement,
            AgreementEvent::EepVersion {
                commitment_id: commitment_id.clone(),
                outcome: EepOutcome::Issued,
                record_id: record_id_of(&envelope)?,
            },
            now,
        )
        .await
        .is_err()
    {
        return Ok(());
    }

    write_outcome(host, agreement, commitment_id, "sent", now).await
}

/// The ledger value a commitment in a final state takes. `issued` means the
/// version exists and was handled; every other final state ended before one.
fn final_ledger_value(state: CommitmentState) -> Option<&'static str> {
    if !is_final(state) {
        return None;
    }
    Some(if state == CommitmentState::Issued { "sent" } else { "ended" })
}

pub(crate) async fn write_outcome<H: AppHost>(
    host: &H,
    agreement: &str,
    commitment_id: &str,
    value: &str,
    now: u64,
) -> Result<(), String> {
    write_ledger(
        host,
        LedgerKind::EepIssue,
        &eep_sent_id(agreement, commitment_id),
        agreement,
        commitment_id,
        value,
        now,
    )
    .await
}

/// Writes the ledger row that ends a pass for one commitment.
pub(crate) async fn write_ledger<H: AppHost>(
    host: &H,
    kind: LedgerKind,
    id: &str,
    agreement: &str,
    commitment_id: &str,
    value: &str,
    now: u64,
) -> Result<(), String> {
    let row = LedgerRow {
        kind,
        agreement: agreement.to_string(),
        state: Some(value.to_string()),
        quote_id: None,
        commitment_id: Some(commitment_id.to_string()),
        reason: None,
        half: None,
        created_at_secs: now,
    };
    put_row(host, LEDGER, id, &row).await
}

enum ReceiveFailure {
    /// A refusal: the version is not accepted, and no later pass changes that.
    Refused,
    /// A fault: the next pass asks again.
    Fault,
}

/// The version of this commitment. The issuer signs it, or takes its own
/// restored card; the holder-writer takes the issuer's card from the
/// conversation.
async fn obtain_version<H: AppHost>(
    host: &H,
    target: &IssueTarget<'_>,
) -> Result<Option<String>, String> {
    let matcher = eep_cards::CardMatch {
        agreement: &target.agreement.quote_record_id,
        commitment_id: &target.commitment.commitment_id,
        version: 1,
        issuer_did: &target.issuer_did(),
        causes: &["issued"],
    };
    let found_card = eep_cards::find_card_envelope(
        host,
        &target.agreement.conversation,
        syneroym_roym_core::record::RECORD_EEP,
        |data| eep_cards::eep_card_matches(data, &matcher),
    )
    .await?;
    if target.gives() {
        return issue_version(host, target, found_card).await;
    }
    Ok(found_card)
}

async fn issue_version<H: AppHost>(
    host: &H,
    target: &IssueTarget<'_>,
    found_card: Option<String>,
) -> Result<Option<String>, String> {
    let facts = target.facts();
    let input = IssueInput {
        agreement: facts.agreement,
        commitment_id: facts.commitment_id,
        holder_did: facts.holder_did,
        currency: facts.currency,
        face_value_minor: facts.face_value_minor,
        expires_in_secs: facts.expires_in_secs,
        transferable: facts.transferable,
        home_exchange: facts.home_exchange.clone(),
        found_card,
    };
    let outcome = call_sibling::<_, IssueInput, IssueOutput>(
        host,
        services::OBLIGATION,
        "obligation.issue",
        &input,
    )
    .await;
    match outcome {
        Ok(out) => Ok(Some(out.envelope)),
        // No version yet: the next pass tries again.
        Err(SiblingError::Refused(_))
        | Err(SiblingError::Transport(_) | SiblingError::BadReply(_)) => Ok(None),
    }
}

async fn receive_version<H: AppHost>(host: &H, envelope: &str) -> Result<(), ReceiveFailure> {
    let input = ReceiveInput { envelope: envelope.to_string() };
    match call_sibling::<_, ReceiveInput, ReceiveOutput>(
        host,
        services::OBLIGATION,
        "obligation.receive",
        &input,
    )
    .await
    {
        Ok(_) => Ok(()),
        Err(SiblingError::Refused(_)) => Err(ReceiveFailure::Refused),
        Err(SiblingError::Transport(_) | SiblingError::BadReply(_)) => Err(ReceiveFailure::Fault),
    }
}

/// Sends the version as an `eep` card. A repeat of the same record is a
/// no-op in `conversation.send`, and a send that fails leaves the next pass
/// to try again.
pub(crate) async fn send_version_card<H: AppHost>(
    host: &H,
    row: &AgreementRow,
    envelope: &str,
    now: u64,
) -> bool {
    let card = OutgoingCard {
        card_type: RECORD_EEP,
        version: eep::EEP_VERSION,
        envelope,
        send: &[],
        view: &[],
    };
    let (message_id, _, error) =
        send_card_and_file(host, &row.conversation, &card, now, None).await;
    !message_id.is_empty() && error.is_none()
}

/// Verifies a version and checks it against the commitment. The revocation
/// rule is `obligation`'s; this node checks the facts it already holds.
pub(crate) fn verify_issue_version(
    envelope: &str,
    facts: &IssueFacts,
    now: u64,
) -> Result<VerifiedRecord, EepError> {
    let verified = record::verify_json(envelope, &VerifyOptions::new(now).allowing_expired())
        .map_err(|e| EepError::Malformed(e.to_string()))?;
    eep::check_issued_version(&verified, facts)?;
    Ok(verified)
}

/// Verifies a close or reinstatement and checks it against the commitment.
pub(crate) fn verify_return_version(
    envelope: &str,
    facts: &ReturnFacts,
    now: u64,
) -> Result<(VerifiedRecord, EepOutcome), EepError> {
    let verified = record::verify_json(envelope, &VerifyOptions::new(now).allowing_expired())
        .map_err(|e| EepError::Malformed(e.to_string()))?;
    let outcome = eep::check_return_version(&verified, facts)?;
    Ok((verified, outcome))
}

pub(crate) fn record_id_of(envelope: &str) -> Result<String, String> {
    Envelope::from_json(envelope).and_then(|e| e.record_id()).map_err(|e| e.to_string())
}

fn map_refusal_error(err: SiblingError) -> Response {
    match err {
        SiblingError::Refused(e) if e.code == -32602 => {
            let refusal = Response::invalid_params(e.message);
            match e.data {
                Some(data) => refusal.with_data(data),
                None => refusal,
            }
        }
        other => Response::internal_error(other.to_string()),
    }
}

/// Asks `obligation` whether this node's person may issue in `currency`.
/// A domain refusal keeps its code, which is the error message.
pub(crate) async fn can_issue<H: AppHost>(host: &H, currency: &str) -> Result<(), Response> {
    let input = CanIssueInput { currency: currency.to_string() };
    match call_sibling::<_, CanIssueInput, CanIssueOutput>(
        host,
        services::OBLIGATION,
        "obligation.can-issue",
        &input,
    )
    .await
    {
        Ok(out) if out.ok => Ok(()),
        Ok(_) => Err(Response::internal_error("can-issue answered a false ok")),
        Err(err) => Err(map_refusal_error(err)),
    }
}

/// Asks `obligation` whether this node holds the returned version live from
/// the commitment's receiver. A domain refusal keeps its code in the error
/// message.
pub(crate) async fn held_check<H: AppHost>(
    host: &H,
    commitment: &Commitment,
    issuer_did: &str,
    for_deal: Option<ForDeal>,
) -> Result<(), Response> {
    let value = commitment.eep.as_ref().ok_or_else(|| Response::invalid_params("eep-field"))?;
    let CommitmentEep::Return(terms) = eep::parse_commitment_eep(commitment.kind, value)
        .map_err(|_| Response::invalid_params("eep-field"))?
    else {
        return Err(Response::invalid_params("eep-field"));
    };
    let input = HeldCheckInput {
        eep_id: terms.eep_id,
        version: terms.version,
        eep_record: terms.eep_record,
        issuer_did: issuer_did.to_string(),
        for_deal,
    };
    match call_sibling::<_, HeldCheckInput, HeldCheckOutput>(
        host,
        services::OBLIGATION,
        "obligation.held-check",
        &input,
    )
    .await
    {
        Ok(out) if out.held => Ok(()),
        Ok(_) => Err(Response::internal_error("held-check answered a false held")),
        Err(err) => Err(map_refusal_error(err)),
    }
}

/// Runs `can-issue` when `role` gives an `eep-issue`, and `held-check` for each
/// `eep-return` that `role` gives.
pub(crate) async fn require_eep_gates<H: AppHost>(
    host: &H,
    terms: &DealTerms,
    role: DealRole,
    quote_author_did: &str,
    counterparty_did: &str,
    deal: Option<(&str, u64)>,
) -> Result<(), Response> {
    let gives_eep =
        terms.commitments.iter().any(|c| c.giver == role && c.kind == CommitmentKind::EepIssue);
    if gives_eep {
        can_issue(host, &terms.currency).await?;
    }
    let receiver_did = match role.other() {
        DealRole::QuoteAuthor => quote_author_did,
        DealRole::Counterparty => counterparty_did,
    };
    for c in
        terms.commitments.iter().filter(|c| c.giver == role && c.kind == CommitmentKind::EepReturn)
    {
        let for_deal = deal.map(|(agreement, quote_expires_at_secs)| ForDeal {
            agreement: agreement.to_string(),
            commitment_id: c.commitment_id.clone(),
            quote_expires_at_secs,
        });
        held_check(host, c, receiver_did, for_deal).await?;
    }
    for c in terms.commitments.iter().filter(|c| c.kind == CommitmentKind::EepTransfer) {
        transfer_check(host, c, role, terms, quote_author_did, counterparty_did).await?;
    }
    Ok(())
}

async fn transfer_check<H: AppHost>(
    host: &H,
    commitment: &Commitment,
    role: DealRole,
    terms: &DealTerms,
    quote_author_did: &str,
    counterparty_did: &str,
) -> Result<(), Response> {
    let value = commitment.eep.as_ref().ok_or_else(|| Response::invalid_params("eep-field"))?;
    let CommitmentEep::Transfer(transfer) = eep::parse_commitment_eep(commitment.kind, value)
        .map_err(|_| Response::invalid_params("eep-field"))?
    else {
        return Err(Response::invalid_params("eep-field"));
    };
    let giver_did = match commitment.giver {
        DealRole::QuoteAuthor => quote_author_did,
        DealRole::Counterparty => counterparty_did,
    };
    let side = if commitment.giver == role { TransferSide::Giver } else { TransferSide::Receiver };
    let input = TransferCheckInput {
        side,
        terms: transfer,
        currency: terms.currency.clone(),
        giver_did: giver_did.to_string(),
    };
    match call_sibling::<_, TransferCheckInput, TransferCheckOutput>(
        host,
        services::OBLIGATION,
        "obligation.transfer-check",
        &input,
    )
    .await
    {
        Ok(_) => Ok(()),
        Err(err) => Err(map_refusal_error(err)),
    }
}

/// Reads a commitment's `eep-issue` terms from a stored agreement. Used by
/// the filing arm to check a card without trusting its payload.
pub(crate) fn issue_facts_for(row: &AgreementRow, commitment: &Commitment) -> Option<IssueFacts> {
    if commitment.kind != CommitmentKind::EepIssue {
        return None;
    }
    let terms = match eep::parse_commitment_eep(commitment.kind, commitment.eep.as_ref()?) {
        Ok(CommitmentEep::Issue(t)) => t,
        _ => return None,
    };
    let deal = HoldDeal::of(row);
    let issuer_did = deal.party_did(commitment.giver).to_string();
    let holder_did = deal.party_did(commitment.giver.other()).to_string();
    if row.terms.currency.is_empty() {
        return None;
    }
    Some(IssueFacts {
        agreement: row.quote_record_id.clone(),
        commitment_id: commitment.commitment_id.clone(),
        issuer_did,
        holder_did,
        currency: row.terms.currency.clone(),
        face_value_minor: terms.face_value_minor,
        expires_in_secs: terms.expires_in_secs,
        transferable: terms.transferable,
        home_exchange: row.terms.home_exchange.clone(),
    })
}

/// Reads a commitment's `eep-return` terms from a stored agreement. The
/// prior version is the record id the commitment names, and v+1 is the
/// version the issuer signs.
pub(crate) fn return_facts_for(row: &AgreementRow, commitment: &Commitment) -> Option<ReturnFacts> {
    if commitment.kind != CommitmentKind::EepReturn {
        return None;
    }
    let terms = match eep::parse_commitment_eep(commitment.kind, commitment.eep.as_ref()?) {
        Ok(CommitmentEep::Return(t)) => t,
        _ => return None,
    };
    let deal = HoldDeal::of(row);
    Some(ReturnFacts {
        agreement: row.quote_record_id.clone(),
        commitment_id: commitment.commitment_id.clone(),
        eep_id: terms.eep_id,
        prior: terms.eep_record,
        version: terms.version.checked_add(1)?,
        issuer_did: deal.party_did(commitment.giver.other()).to_string(),
        holder_did: deal.party_did(commitment.giver).to_string(),
    })
}

/// The three card causes that name a commitment of a formed agreement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DealCause {
    Issued,
    Returned,
    Reinstated,
}

/// The agreement and commitment a card's cause names.
pub(crate) fn deal_cause(payload: &EepPayload) -> Option<(DealCause, &str, &str)> {
    match &payload.cause {
        Cause::Issued { agreement, commitment_id } => {
            Some((DealCause::Issued, agreement, commitment_id))
        }
        Cause::Returned { agreement, commitment_id } => {
            Some((DealCause::Returned, agreement, commitment_id))
        }
        Cause::Reinstated { agreement, commitment_id } => {
            Some((DealCause::Reinstated, agreement, commitment_id))
        }
        Cause::SplitPart { .. } | Cause::Split { .. } | Cause::Transferred { .. } => None,
    }
}

/// True when the owner is the card's holder for this cause. An `eep-issue`
/// holder is the giver's other party; an `eep-return` holder is its giver.
pub(crate) fn owner_is_holder_for(
    cause: DealCause,
    row: &AgreementRow,
    commitment: &Commitment,
    owner: &str,
) -> bool {
    let holder = match cause {
        DealCause::Issued => commitment.giver.other(),
        DealCause::Returned | DealCause::Reinstated => commitment.giver,
    };
    HoldDeal::of(row).party_did(holder) == owner
}

/// True when the owner is the quote author (the only writer).
pub(crate) fn owner_is_writer(row: &AgreementRow, owner: &str) -> bool {
    row.quote_author_did == owner
}
