//! Issue inside a deal: the pass that turns a formed `eep-issue` agreement
//! into version 1, the `eep` card and the `issued` commitment state.
//!
//! The pass is idempotent and runs after every sync and every drive. The
//! ledger row `eep-sent:<agreement>:<commitment>` is written last, so a crash
//! anywhere before it is repaired by the next pass.

use std::collections::HashSet;

use serde_json::{Value, json};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    card,
    conversation::MessageView,
    deal::{
        Commitment, CommitmentKind, DealTerms,
        transition::{CommitmentState, EepOutcome, is_final},
    },
    eep::{self, CommitmentEep, EepIssueTerms, IssueFacts},
    envelope::Response,
    method::{
        SiblingError, call_sibling,
        conversation::{ChangesInput, ChangesOutput},
        obligation::{
            CanIssueInput, CanIssueOutput, IssueInput, IssueOutput, ReceiveInput, ReceiveOutput,
        },
    },
    paging,
    progress::{AgreementEvent, AgreementState},
    record::{self, Envelope, RECORD_EEP, VerifiedRecord, VerifyOptions},
    services, signing,
    transaction::DealRole,
};

use super::{
    AGREEMENTS, AgreementRow, CARDS, CardRow, LEDGER, OutgoingCard, get_row,
    ledger::{LedgerKind, LedgerRow},
    progress_ops, put_row, send_card_and_file,
};

/// Requests a page of conversation changes; the pass walks pages only when
/// it must look for a restored card.
const CHANGES_PAGE: u32 = 200;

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
        party_did(self.agreement, self.commitment.giver)
    }

    pub(crate) fn holder_did(&self) -> String {
        party_did(self.agreement, other_role(self.commitment.giver))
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
        }
    }
}

fn other_role(role: DealRole) -> DealRole {
    match role {
        DealRole::QuoteAuthor => DealRole::Counterparty,
        DealRole::Counterparty => DealRole::QuoteAuthor,
    }
}

fn party_did(row: &AgreementRow, role: DealRole) -> String {
    match role {
        DealRole::QuoteAuthor => row.quote_author_did.clone(),
        DealRole::Counterparty => row.counterparty_did.clone(),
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

/// Runs the pass once for each conversation that holds a formed agreement.
/// A drive uses this after it syncs; the sync path already runs the pass.
pub(crate) async fn run_conversations<H: AppHost>(host: &H, now: u64) {
    let Ok(rows) = paging::query_all::<_, AgreementRow>(host, AGREEMENTS, None).await else {
        return;
    };
    let owner = signing::owner_did(host).await.unwrap_or_default();
    let mut seen = HashSet::new();
    // Only a formed agreement with an `eep-issue` this node settles needs
    // the pass; every other agreement costs one in-memory check.
    for row in rows.iter().filter(|r| r.state == Some(AgreementState::Agreed)) {
        if targets(row, &owner).is_empty() || !seen.insert(row.conversation.clone()) {
            continue;
        }
        run(host, &row.conversation, &owner, now).await;
    }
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
            let _ = issue_one(host, &target, now).await;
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
        return write_ledger(host, agreement, commitment_id, value, now).await;
    }
    if state != CommitmentState::Promised {
        return Ok(());
    }

    let Some(envelope) = obtain_version(host, target).await? else {
        return Ok(());
    };

    if target.gives() {
        send_version_card(host, target.agreement, &envelope, now).await;
    } else {
        match receive_version(host, &envelope).await {
            Ok(()) => {}
            Err(ReceiveFailure::Fault) => return Ok(()),
            Err(ReceiveFailure::Refused) => {
                return write_ledger(host, agreement, commitment_id, "refused", now).await;
            }
        }
    }

    let facts = target.facts();
    if verify_issue_version(&envelope, &facts, now).is_err() {
        return write_ledger(host, agreement, commitment_id, "refused", now).await;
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

    write_ledger(host, agreement, commitment_id, "sent", now).await
}

/// The ledger value a commitment in a final state takes. `issued` means the
/// version exists and was handled; every other final state ended before one.
fn final_ledger_value(state: CommitmentState) -> Option<&'static str> {
    if !is_final(state) {
        return None;
    }
    Some(if state == CommitmentState::Issued { "sent" } else { "ended" })
}

async fn write_ledger<H: AppHost>(
    host: &H,
    agreement: &str,
    commitment_id: &str,
    value: &str,
    now: u64,
) -> Result<(), String> {
    let row = LedgerRow {
        kind: LedgerKind::EepIssue,
        agreement: agreement.to_string(),
        state: Some(value.to_string()),
        quote_id: None,
        commitment_id: Some(commitment_id.to_string()),
        reason: None,
        half: None,
        created_at_secs: now,
    };
    put_row(host, LEDGER, &eep_sent_id(agreement, commitment_id), &row).await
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
    let found_card = find_card_envelope(
        host,
        &target.agreement.conversation,
        &target.agreement.quote_record_id,
        &target.commitment.commitment_id,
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
async fn send_version_card<H: AppHost>(host: &H, row: &AgreementRow, envelope: &str, now: u64) {
    let card = OutgoingCard {
        card_type: RECORD_EEP,
        version: eep::EEP_VERSION,
        envelope,
        send: &[],
        view: &[],
    };
    let _ = send_card_and_file(host, &row.conversation, &card, now, None).await;
}

/// Verifies a version and checks it against the commitment. The revocation
/// rule is `obligation`'s; this node checks the facts it already holds.
pub(crate) fn verify_issue_version(
    envelope: &str,
    facts: &IssueFacts,
    now: u64,
) -> Result<VerifiedRecord, eep::EepError> {
    let verified = record::verify_json(envelope, &VerifyOptions::new(now).allowing_expired())
        .map_err(|e| eep::EepError::Malformed(e.to_string()))?;
    eep::check_issued_version(&verified, facts)?;
    Ok(verified)
}

pub(crate) fn record_id_of(envelope: &str) -> Result<String, String> {
    Envelope::from_json(envelope).and_then(|e| e.record_id()).map_err(|e| e.to_string())
}

/// Looks for a filed `eep` card of this commitment in the conversation, and
/// answers its envelope. A card row keeps no envelope, so the envelope comes
/// from the conversation message the row names.
async fn find_card_envelope<H: AppHost>(
    host: &H,
    conversation: &str,
    agreement: &str,
    commitment_id: &str,
) -> Result<Option<String>, String> {
    let filter = json!({ "conversation": conversation }).to_string();
    let cards: Vec<CardRow> =
        paging::query_all(host, CARDS, Some(filter)).await.map_err(|e| format!("cards: {e}"))?;
    let Some(card) = cards.into_iter().find(|c| {
        c.card_type == RECORD_EEP && c.verified && card_is_for(&c.data, agreement, commitment_id)
    }) else {
        return Ok(None);
    };
    if card.message_id.is_empty() {
        return Ok(None);
    }
    find_message_envelope(host, conversation, &card.message_id).await
}

/// True when the card's payload is version 1 with an `issued` cause that
/// names this agreement and commitment.
fn card_is_for(data: &Option<Value>, agreement: &str, commitment_id: &str) -> bool {
    let Some(payload) = data else { return false };
    payload.get("version").and_then(Value::as_u64) == Some(1)
        && payload.pointer("/cause/agreement").and_then(Value::as_str) == Some(agreement)
        && payload.pointer("/cause/commitment_id").and_then(Value::as_str) == Some(commitment_id)
}

async fn find_message_envelope<H: AppHost>(
    host: &H,
    conversation: &str,
    message_id: &str,
) -> Result<Option<String>, String> {
    let mut after = 0u64;
    loop {
        let out = match call_sibling::<_, ChangesInput, ChangesOutput>(
            host,
            services::CONVERSATION,
            "conversation.changes",
            &ChangesInput {
                conversation: conversation.to_string(),
                after_seq: Some(after),
                limit: Some(CHANGES_PAGE),
            },
        )
        .await
        {
            Ok(out) => out,
            Err(e) => return Err(e.to_string()),
        };
        if let Some(found) = out.messages.iter().find(|m| m.id == message_id) {
            return Ok(envelope_of(found));
        }
        if out.messages.len() < CHANGES_PAGE as usize || out.last_seq <= after {
            return Ok(None);
        }
        after = out.last_seq;
    }
}

fn envelope_of(message: &MessageView) -> Option<String> {
    let body = message.body.as_deref()?;
    let card = card::parse_card(body).ok()?;
    Some(card.envelope)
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
        Err(SiblingError::Refused(e)) if e.code == -32602 => {
            let refusal = Response::invalid_params(e.message);
            Err(match e.data {
                Some(data) => refusal.with_data(data),
                None => refusal,
            })
        }
        Err(other) => Err(Response::internal_error(other.to_string())),
    }
}

/// Runs `can-issue` for every `eep-issue` this node gives in `terms`.
pub(crate) async fn require_can_issue<H: AppHost>(
    host: &H,
    terms: &DealTerms,
    role: DealRole,
) -> Result<(), Response> {
    let gives_eep =
        terms.commitments.iter().any(|c| c.giver == role && c.kind == CommitmentKind::EepIssue);
    if !gives_eep {
        return Ok(());
    }
    can_issue(host, &terms.currency).await
}

/// Reads a commitment's `eep-issue` terms from a stored agreement. Used by
/// the filing arm to check a card without trusting its payload.
pub(crate) fn issue_facts_for(
    row: &AgreementRow,
    commitment: &Commitment,
    owner: &str,
) -> Option<IssueFacts> {
    if commitment.kind != CommitmentKind::EepIssue {
        return None;
    }
    let role = role_of(row, owner)?;
    let terms = match eep::parse_commitment_eep(commitment.kind, commitment.eep.as_ref()?) {
        Ok(CommitmentEep::Issue(t)) => t,
        _ => return None,
    };
    let issuer_did = party_did(row, commitment.giver);
    let holder_did = party_did(row, other_role(commitment.giver));
    if row.terms.currency.is_empty() {
        return None;
    }
    let _ = role;
    Some(IssueFacts {
        agreement: row.quote_record_id.clone(),
        commitment_id: commitment.commitment_id.clone(),
        issuer_did,
        holder_did,
        currency: row.terms.currency.clone(),
        face_value_minor: terms.face_value_minor,
        expires_in_secs: terms.expires_in_secs,
        transferable: terms.transferable,
    })
}

/// True when the owner is the card's holder.
pub(crate) fn owner_is_holder(row: &AgreementRow, commitment: &Commitment, owner: &str) -> bool {
    party_did(row, other_role(commitment.giver)) == owner
}

/// True when the owner is the quote author (the only writer).
pub(crate) fn owner_is_writer(row: &AgreementRow, owner: &str) -> bool {
    row.quote_author_did == owner
}

/// The agreement of a card's `issued` cause.
pub(crate) fn issued_cause(payload: &eep::EepPayload) -> Option<(&str, &str)> {
    match &payload.cause {
        eep::Cause::Issued { agreement, commitment_id } => {
            Some((agreement.as_str(), commitment_id.as_str()))
        }
        _ => None,
    }
}
