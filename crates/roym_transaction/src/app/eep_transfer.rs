//! The transfer pass: taking an endorsement, endorsing, sending the issuer's
//! answer, and keeping the deal's snapshots and candidate list in step.

use serde_json::{Value, json};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    deal::{
        Commitment, CommitmentKind, DealTerms,
        transition::{CommitmentState, EepOutcome, commitment_track_end, is_final, is_settled},
    },
    eep::{
        self, Cause,
        transfer::{
            EEP_ENDORSEMENT_VERSION, EEP_REISSUE_REFUSAL_VERSION, EepTransferTerms, TransferTimes,
            endorsement_counts, endorsement_end,
        },
    },
    method::{
        SiblingError, call_sibling,
        obligation::{
            EndorseInput, EndorseOutput, LockWord, ReleaseWhy, TakeInput, TakeOutput,
            TransferAnswer, TransferStateInput, TransferStateOutput, TransferUnlockInput, WireOk,
        },
    },
    paging,
    progress::AgreementEvent,
    record::{RECORD_EEP, RECORD_EEP_ENDORSEMENT, RECORD_EEP_REISSUE_REFUSAL},
    services,
    transaction::{DealRole, PairState},
};

use super::{
    AGREEMENT_PROGRESS, AGREEMENTS, AgreementRow, DRIVE_STATE, LEDGER, OutgoingCard,
    decide::{SnapshotRow, snapshot_id},
    drive::DriveState,
    eep_cards, get_row,
    hooks::HoldDeal,
    ledger::{LedgerKind, LedgerRow},
    progress_ops, put_row, send_card_and_file,
};

pub(crate) fn transfer_ledger_id(agreement: &str, commitment_id: &str) -> String {
    format!("eep-transfer:{agreement}:{commitment_id}")
}

fn transfer_card_id(agreement: &str, commitment_id: &str) -> String {
    format!("transfer-card:{agreement}:{commitment_id}")
}

fn transfer_late_id(agreement: &str, commitment_id: &str) -> String {
    format!("transfer-late:{agreement}:{commitment_id}")
}

struct TransferTarget {
    row: AgreementRow,
    commitment: Commitment,
    terms: EepTransferTerms,
    giver_did: String,
    receiver_did: String,
}

async fn targets<H: AppHost>(host: &H, conversation: &str, owner: &str) -> Vec<TransferTarget> {
    let filter = json!({ "conversation": conversation }).to_string();
    let Ok(rows) = paging::query_all::<_, AgreementRow>(host, AGREEMENTS, Some(filter)).await
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for row in rows {
        if syneroym_roym_core::transaction::pair_state(
            row.counterparty.as_ref(),
            row.quote_author.as_ref(),
        ) != PairState::Complete
        {
            continue;
        }
        if row.quote_author_did != owner && row.counterparty_did != owner {
            continue;
        }
        let deal = HoldDeal::of(&row);
        for commitment in
            row.terms.commitments.iter().filter(|c| c.kind == CommitmentKind::EepTransfer)
        {
            let Some(value) = commitment.eep.as_ref() else { continue };
            let Ok(eep::CommitmentEep::Transfer(terms)) =
                eep::parse_commitment_eep(commitment.kind, value)
            else {
                continue;
            };
            let giver_did = deal.party_did(commitment.giver).to_string();
            let receiver_did = deal.party_did(commitment.giver.other()).to_string();
            out.push(TransferTarget {
                row: row.clone(),
                commitment: commitment.clone(),
                terms,
                giver_did,
                receiver_did,
            });
        }
    }
    out
}

pub(crate) async fn run_before<H: AppHost>(host: &H, conversation: &str, owner: &str, now: u64) {
    for t in targets(host, conversation, owner).await {
        let _ = Box::pin(before_one(host, &t, owner, now)).await;
    }
}

pub(crate) async fn run_after<H: AppHost>(host: &H, conversation: &str, owner: &str, now: u64) {
    for t in targets(host, conversation, owner).await {
        let _ = Box::pin(after_one(host, &t, owner, now)).await;
    }
}

async fn before_one<H: AppHost>(
    host: &H,
    t: &TransferTarget,
    owner: &str,
    now: u64,
) -> Result<(), String> {
    let current = progress_state(&t.row, &t.commitment.commitment_id);
    let state =
        match transfer_state(host, &t.row.quote_record_id, &t.commitment.commitment_id).await {
            Ok(s) => s,
            Err(_) => return Ok(()),
        };
    let _ = compute_overdue(host, t, &state, current, now).await?;
    if owner == t.receiver_did {
        receiver_before(host, t, &state, owner, now).await?;
    }
    if owner == t.giver_did {
        giver_before(host, t, &state, owner, now).await?;
    }
    if owner == t.row.quote_author_did {
        writer_step(host, t, now).await?;
    }
    Ok(())
}

fn progress_state(row: &AgreementRow, commitment_id: &str) -> CommitmentState {
    row.commitments
        .iter()
        .find(|p| p.commitment_id == commitment_id)
        .map_or(CommitmentState::Promised, |p| p.state)
}

pub(crate) async fn transfer_state<H: AppHost>(
    host: &H,
    agreement: &str,
    commitment_id: &str,
) -> Result<TransferStateOutput, SiblingError> {
    call_sibling::<_, TransferStateInput, TransferStateOutput>(
        host,
        services::OBLIGATION,
        "obligation.transfer-state",
        &TransferStateInput {
            agreement: agreement.to_string(),
            commitment_id: commitment_id.to_string(),
        },
    )
    .await
}

async fn receiver_before<H: AppHost>(
    host: &H,
    t: &TransferTarget,
    state: &TransferStateOutput,
    owner: &str,
    now: u64,
) -> Result<(), String> {
    let mut state = state.clone();
    if state.endorsement.is_none() {
        let matches = |data: &Value| {
            data.get("agreement").and_then(Value::as_str) == Some(t.row.quote_record_id.as_str())
                && data.get("commitment_id").and_then(Value::as_str)
                    == Some(t.commitment.commitment_id.as_str())
                && data.get("to_did").and_then(Value::as_str) == Some(owner)
                && data.get("from_did").and_then(Value::as_str) == Some(t.giver_did.as_str())
        };
        if let Some(envelope) = eep_cards::find_card_envelope(
            host,
            &t.row.conversation,
            RECORD_EEP_ENDORSEMENT,
            matches,
        )
        .await?
        {
            let input = TakeInput {
                agreement: t.row.quote_record_id.clone(),
                commitment_id: t.commitment.commitment_id.clone(),
                endorsement: envelope,
                version: t.terms.version_envelope.clone(),
                refusals: t.terms.refusals.clone(),
            };
            let _ = call_sibling::<_, TakeInput, TakeOutput>(
                host,
                services::OBLIGATION,
                "obligation.take",
                &input,
            )
            .await;
            if let Ok(fresh) =
                transfer_state(host, &t.row.quote_record_id, &t.commitment.commitment_id).await
            {
                state = fresh;
            }
        }
    }
    if state.answer.is_none() {
        receive_answer_cards(host, t, now).await?;
    }
    Ok(())
}

fn is_transfer_answer(data: &Value, terms: &EepTransferTerms) -> bool {
    let kind = data.pointer("/cause/kind").and_then(Value::as_str).unwrap_or("");
    let same_id = data.get("eep_id").and_then(Value::as_str) == Some(terms.eep_id.as_str());
    match kind {
        "transferred" => {
            same_id
                && data.get("version").and_then(Value::as_u64)
                    == Some(u64::from(terms.version.saturating_add(1)))
                && data.get("prior").and_then(Value::as_str) == Some(terms.eep_record.as_str())
        }
        "split" => {
            data.pointer("/cause/endorsement").and_then(Value::as_str).is_some()
                && same_id
                && data.get("version").and_then(Value::as_u64)
                    == Some(u64::from(terms.version.saturating_add(1)))
                && data.get("prior").and_then(Value::as_str) == Some(terms.eep_record.as_str())
        }
        "split-part" => {
            data.pointer("/cause/parent").and_then(Value::as_str) == Some(terms.eep_id.as_str())
                && data.pointer("/cause/parent_version").and_then(Value::as_u64)
                    == Some(u64::from(terms.version))
        }
        _ => false,
    }
}

async fn receive_answer_cards<H: AppHost>(
    host: &H,
    t: &TransferTarget,
    now: u64,
) -> Result<(), String> {
    let terms = &t.terms;
    let refusals = eep_cards::matching_card_envelopes(
        host,
        &t.row.conversation,
        RECORD_EEP_REISSUE_REFUSAL,
        |data| {
            data.get("eep_id").and_then(Value::as_str) == Some(terms.eep_id.as_str())
                && data.get("version").and_then(Value::as_u64) == Some(u64::from(terms.version))
        },
    )
    .await?;
    for envelope in refusals {
        let _ = call_sibling::<_, _, serde_json::Value>(
            host,
            services::OBLIGATION,
            "obligation.receive",
            &json!({ "envelope": envelope }),
        )
        .await;
    }
    let versions =
        eep_cards::matching_card_envelopes(host, &t.row.conversation, RECORD_EEP, |data| {
            is_transfer_answer(data, terms)
        })
        .await?;
    for envelope in versions {
        let _ = call_sibling::<_, _, serde_json::Value>(
            host,
            services::OBLIGATION,
            "obligation.receive",
            &json!({ "envelope": envelope }),
        )
        .await;
    }
    let _ = now;
    Ok(())
}

fn after_settled(t: &TransferTarget) -> bool {
    if t.commitment.after.is_empty() {
        return true;
    }
    t.commitment.after.iter().all(|id| {
        let Some(term) = t.row.terms.commitments.iter().find(|other| &other.commitment_id == id)
        else {
            return false;
        };
        let state = t.row.commitments.iter().find(|p| &p.commitment_id == id).map(|p| p.state);
        state.is_some_and(|s| is_settled(term.kind, s))
    })
}

async fn giver_before<H: AppHost>(
    host: &H,
    t: &TransferTarget,
    state: &TransferStateOutput,
    owner: &str,
    now: u64,
) -> Result<(), String> {
    let current = progress_state(&t.row, &t.commitment.commitment_id);
    if is_final(current) || !after_settled(t) {
        return Ok(());
    }
    if state.endorsement.is_some() || state.lock != LockWord::Held {
        return Ok(());
    }
    let agreed_at = t.row.agreed_at_secs.unwrap_or(now);
    let track_end = commitment_track_end(&t.row.terms, &t.commitment, agreed_at);
    if endorsement_end(now, track_end).is_none() {
        return Ok(());
    }
    let matches = |data: &Value| {
        data.get("agreement").and_then(Value::as_str) == Some(t.row.quote_record_id.as_str())
            && data.get("commitment_id").and_then(Value::as_str)
                == Some(t.commitment.commitment_id.as_str())
            && data.get("from_did").and_then(Value::as_str) == Some(owner)
    };
    let existing =
        eep_cards::find_card_envelope(host, &t.row.conversation, RECORD_EEP_ENDORSEMENT, matches)
            .await?;
    let input = EndorseInput {
        agreement: t.row.quote_record_id.clone(),
        commitment_id: t.commitment.commitment_id.clone(),
        track_end_secs: track_end,
        existing,
    };
    let Ok(out) = call_sibling::<_, EndorseInput, EndorseOutput>(
        host,
        services::OBLIGATION,
        "obligation.endorse",
        &input,
    )
    .await
    else {
        return Ok(());
    };
    if !eep_cards::has_outgoing_card(
        host,
        &t.row.conversation,
        RECORD_EEP_ENDORSEMENT,
        &out.record_id,
    )
    .await?
    {
        let card = OutgoingCard {
            card_type: RECORD_EEP_ENDORSEMENT,
            version: EEP_ENDORSEMENT_VERSION,
            envelope: &out.envelope,
            send: &[],
            view: &[],
        };
        let _ = send_card_and_file(host, &t.row.conversation, &card, now, None).await;
    }
    Ok(())
}

async fn writer_step<H: AppHost>(host: &H, t: &TransferTarget, now: u64) -> Result<(), String> {
    let current = progress_state(&t.row, &t.commitment.commitment_id);
    if is_final(current) {
        return Ok(());
    }
    let Ok(state) = transfer_state(host, &t.row.quote_record_id, &t.commitment.commitment_id).await
    else {
        return Ok(());
    };
    let agreed_at = t.row.agreed_at_secs.unwrap_or(now);
    let track_end = commitment_track_end(&t.row.terms, &t.commitment, agreed_at);
    let overdue = current_overdue(host, t).await?;
    let times =
        TransferTimes { agreed_at_secs: agreed_at, track_end_secs: track_end, overdue, now };
    let counts =
        state.endorsement.as_ref().is_some_and(|view| endorsement_counts(view, &t.terms, &times));
    if counts
        && current == CommitmentState::Promised
        && let Some(view) = &state.endorsement
    {
        let _ = progress_ops::transition_at(
            host,
            &t.row.quote_record_id,
            AgreementEvent::Endorsement {
                commitment_id: t.commitment.commitment_id.clone(),
                record_id: view.record_id.clone(),
            },
            now,
        )
        .await;
    }
    match &state.answer {
        Some(TransferAnswer::Reissued { record_id, .. }) => {
            let _ = progress_ops::transition_at(
                host,
                &t.row.quote_record_id,
                AgreementEvent::EepVersion {
                    commitment_id: t.commitment.commitment_id.clone(),
                    outcome: EepOutcome::Reissued,
                    record_id: record_id.clone(),
                },
                now,
            )
            .await;
        }
        Some(TransferAnswer::Refused { record_id, reason, .. }) if counts => {
            if let Some(code) = allowed_refusal(code_for_refusal(reason)) {
                let _ = progress_ops::transition_at(
                    host,
                    &t.row.quote_record_id,
                    AgreementEvent::Refusal {
                        commitment_id: t.commitment.commitment_id.clone(),
                        reason: code,
                        record_id: record_id.clone(),
                    },
                    now,
                )
                .await;
            }
        }
        _ => {}
    }
    Ok(())
}

fn code_for_refusal(reason: &str) -> &str {
    match reason {
        "double-spend" => "double-spend",
        "eep-claimed" => "eep-claimed",
        "eep-expired" => "eep-expired",
        "eep-not-transferable" => "eep-not-transferable",
        _ => "",
    }
}

fn allowed_refusal(code: &str) -> Option<&'static str> {
    match code {
        "double-spend" => Some("double-spend"),
        "eep-claimed" => Some("eep-claimed"),
        "eep-expired" => Some("eep-expired"),
        "eep-not-transferable" => Some("eep-not-transferable"),
        _ => None,
    }
}

async fn due_at<H: AppHost>(host: &H, t: &TransferTarget, now: u64) -> Result<Option<u64>, String> {
    if t.commitment.after.is_empty() {
        return Ok(Some(t.row.agreed_at_secs.unwrap_or(now)));
    }
    let highest = t.row.seq.unwrap_or(0);
    for seq in 1..=highest {
        let key = snapshot_id(&t.row.quote_record_id, seq);
        let Some(sr) = get_row::<SnapshotRow, _>(host, AGREEMENT_PROGRESS, &key).await? else {
            continue;
        };
        let settled = t.commitment.after.iter().all(|id| {
            let Some(term) =
                t.row.terms.commitments.iter().find(|other| &other.commitment_id == id)
            else {
                return false;
            };
            sr.snapshot
                .commitments
                .iter()
                .find(|p| &p.commitment_id == id)
                .is_some_and(|p| is_settled(term.kind, p.state))
        });
        if settled {
            let issued = syneroym_roym_core::record::Envelope::from_json(&sr.envelope)
                .map_or(sr.stored_at_secs, |e| e.issued_at_secs);
            return Ok(Some(issued));
        }
    }
    Ok(None)
}

async fn running_secs<H: AppHost>(host: &H) -> Result<u64, String> {
    Ok(get_row::<DriveState, _>(host, DRIVE_STATE, "drive").await?.map_or(0, |s| s.ran_secs))
}

async fn current_overdue<H: AppHost>(host: &H, t: &TransferTarget) -> Result<bool, String> {
    let Some(mark) = get_row::<LedgerRow, _>(
        host,
        LEDGER,
        &transfer_late_id(&t.row.quote_record_id, &t.commitment.commitment_id),
    )
    .await?
    else {
        return Ok(false);
    };
    let mark_ran = mark.state.as_deref().and_then(|s| s.parse::<u64>().ok()).unwrap_or(u64::MAX);
    let ran = running_secs(host).await?;
    Ok(ran >= mark_ran.saturating_add(24 * 3600))
}

async fn compute_overdue<H: AppHost>(
    host: &H,
    t: &TransferTarget,
    state: &TransferStateOutput,
    current: CommitmentState,
    now: u64,
) -> Result<bool, String> {
    if is_final(current) {
        return Ok(false);
    }
    let key = transfer_late_id(&t.row.quote_record_id, &t.commitment.commitment_id);
    let ran = running_secs(host).await?;
    let mut mark_ran = get_row::<LedgerRow, _>(host, LEDGER, &key)
        .await?
        .and_then(|r| r.state.and_then(|s| s.parse::<u64>().ok()));
    if let Some(m) = mark_ran
        && ran < m
    {
        // After a restore the clock can be smaller; the mark moves down in
        // the old holder's favour.
        mark_ran = Some(ran);
        write_late_mark(host, t, ran, now).await?;
    }
    if state.endorsement.is_none()
        && mark_ran.is_none()
        && let Some(due) = due_at(host, t, now).await?
        && now >= due.saturating_add(7 * 24 * 3600)
    {
        mark_ran = Some(ran);
        write_late_mark(host, t, ran, now).await?;
    }
    Ok(mark_ran.is_some_and(|m| ran >= m.saturating_add(24 * 3600)))
}

async fn write_late_mark<H: AppHost>(
    host: &H,
    t: &TransferTarget,
    ran_secs: u64,
    now: u64,
) -> Result<(), String> {
    let row = LedgerRow {
        kind: LedgerKind::TransferLate,
        agreement: t.row.quote_record_id.clone(),
        state: Some(ran_secs.to_string()),
        quote_id: None,
        commitment_id: Some(t.commitment.commitment_id.clone()),
        reason: None,
        half: None,
        created_at_secs: now,
    };
    put_row(
        host,
        LEDGER,
        &transfer_late_id(&t.row.quote_record_id, &t.commitment.commitment_id),
        &row,
    )
    .await
}

async fn after_one<H: AppHost>(
    host: &H,
    t: &TransferTarget,
    owner: &str,
    now: u64,
) -> Result<(), String> {
    let current = progress_state(&t.row, &t.commitment.commitment_id);
    let final_now = is_final(current);
    let agreed_at = t.row.agreed_at_secs.unwrap_or(now);
    let track_end = commitment_track_end(&t.row.terms, &t.commitment, agreed_at);
    if now >= track_end.saturating_add(30 * 24 * 3600) {
        write_final_ledger(host, t, now).await?;
        return Ok(());
    }
    if !final_now {
        return Ok(());
    }
    let state =
        match transfer_state(host, &t.row.quote_record_id, &t.commitment.commitment_id).await {
            Ok(s) => s,
            Err(_) => return Ok(()),
        };
    if owner == t.giver_did {
        if state.lock == LockWord::Held {
            let input = TransferUnlockInput {
                agreement: t.row.quote_record_id.clone(),
                commitment_id: t.commitment.commitment_id.clone(),
                why: ReleaseWhy::CommitmentCancelled.as_str().to_string(),
            };
            let _ = call_sibling::<_, TransferUnlockInput, WireOk>(
                host,
                services::OBLIGATION,
                "obligation.transfer-unlock",
                &input,
            )
            .await;
        }
        if let Some(answer) = &state.answer {
            send_answer(host, t, answer, now).await?;
        }
        let no_lock =
            matches!(state.lock, LockWord::None | LockWord::Freed) || state.answer.is_some();
        let card_sent = match &state.answer {
            Some(_) => get_row::<LedgerRow, _>(
                host,
                LEDGER,
                &transfer_card_id(&t.row.quote_record_id, &t.commitment.commitment_id),
            )
            .await?
            .is_some(),
            None => true,
        };
        if no_lock && card_sent {
            write_final_ledger(host, t, now).await?;
        }
    } else if owner == t.receiver_did {
        let taken_or_no_card = state.endorsement.is_some() || {
            let matches = |data: &Value| {
                data.get("agreement").and_then(Value::as_str)
                    == Some(t.row.quote_record_id.as_str())
                    && data.get("commitment_id").and_then(Value::as_str)
                        == Some(t.commitment.commitment_id.as_str())
            };
            eep_cards::find_card_envelope(
                host,
                &t.row.conversation,
                RECORD_EEP_ENDORSEMENT,
                matches,
            )
            .await?
            .is_none()
        };
        if taken_or_no_card {
            write_final_ledger(host, t, now).await?;
        }
    } else if owner == t.row.quote_author_did {
        write_final_ledger(host, t, now).await?;
    }
    Ok(())
}

async fn write_final_ledger<H: AppHost>(
    host: &H,
    t: &TransferTarget,
    now: u64,
) -> Result<(), String> {
    let id = transfer_ledger_id(&t.row.quote_record_id, &t.commitment.commitment_id);
    if get_row::<LedgerRow, _>(host, LEDGER, &id).await?.is_some() {
        return Ok(());
    }
    let row = LedgerRow {
        kind: LedgerKind::EepTransfer,
        agreement: t.row.quote_record_id.clone(),
        state: Some("done".to_string()),
        quote_id: None,
        commitment_id: Some(t.commitment.commitment_id.clone()),
        reason: None,
        half: None,
        created_at_secs: now,
    };
    put_row(host, LEDGER, &id, &row).await
}

async fn send_answer<H: AppHost>(
    host: &H,
    t: &TransferTarget,
    answer: &TransferAnswer,
    now: u64,
) -> Result<(), String> {
    let marker = transfer_card_id(&t.row.quote_record_id, &t.commitment.commitment_id);
    if get_row::<LedgerRow, _>(host, LEDGER, &marker).await?.is_some() {
        return Ok(());
    }
    match answer {
        TransferAnswer::Reissued { record_id, envelopes } => {
            let _ = record_id;
            let mut chosen: Vec<&String> = Vec::new();
            for text in envelopes {
                if let Ok(env) = syneroym_roym_core::record::Envelope::from_json(text)
                    && let Ok(payload) = eep::parse_payload(&env.payload)
                {
                    let for_b = match &payload.cause {
                        Cause::Transferred { .. } => payload.holder_did == t.receiver_did,
                        Cause::Split { endorsement: Some(_), .. } => true,
                        Cause::SplitPart { .. } => payload.holder_did == t.receiver_did,
                        _ => false,
                    };
                    if for_b {
                        chosen.push(text);
                    }
                }
            }
            if chosen.is_empty() {
                chosen = envelopes.iter().collect();
            }
            for text in chosen {
                let card = OutgoingCard {
                    card_type: RECORD_EEP,
                    version: eep::EEP_VERSION,
                    envelope: text,
                    send: &[],
                    view: &[],
                };
                let (message_id, _, error) =
                    send_card_and_file(host, &t.row.conversation, &card, now, None).await;
                if message_id.is_empty() || error.is_some() {
                    return Ok(());
                }
            }
        }
        TransferAnswer::Refused { record_id, envelope, .. } => {
            let card = OutgoingCard {
                card_type: RECORD_EEP_REISSUE_REFUSAL,
                version: EEP_REISSUE_REFUSAL_VERSION,
                envelope,
                send: &[],
                view: &[],
            };
            let (message_id, _, error) =
                send_card_and_file(host, &t.row.conversation, &card, now, None).await;
            if message_id.is_empty() || error.is_some() {
                return Ok(());
            }
            let _ = record_id;
        }
    }
    let row = LedgerRow {
        kind: LedgerKind::EepTransferCard,
        agreement: t.row.quote_record_id.clone(),
        state: Some("sent".to_string()),
        quote_id: None,
        commitment_id: Some(t.commitment.commitment_id.clone()),
        reason: None,
        half: None,
        created_at_secs: now,
    };
    put_row(host, LEDGER, &marker, &row).await
}

/// Whether a deal has an open `eep-transfer` commitment, so `agreement.get`
/// and `agreement.progress` do not tick it before the transfer pass reads I's
/// answer.
pub(crate) fn has_open_transfer(row: &AgreementRow) -> bool {
    row.terms.commitments.iter().filter(|c| c.kind == CommitmentKind::EepTransfer).any(|c| {
        row.commitments
            .iter()
            .find(|p| p.commitment_id == c.commitment_id)
            .is_none_or(|p| !is_final(p.state))
    })
}

use super::quote_ops::checks::TransferCheck;

/// Runs the receiver-side (or this party's side) transfer check for each
/// `eep-transfer` line of a quote.
pub(crate) async fn quote_transfer_checks<H: AppHost>(
    host: &H,
    terms: &DealTerms,
    quote_author_did: &str,
    counterparty_did: &str,
    owner: &str,
    now: u64,
) -> Vec<TransferCheck> {
    use syneroym_roym_core::method::obligation::{
        TransferCheckInput, TransferCheckOutput, TransferSide,
    };
    let mut out = Vec::new();
    for commitment in terms.commitments.iter().filter(|c| c.kind == CommitmentKind::EepTransfer) {
        let Some(value) = commitment.eep.as_ref() else { continue };
        let Ok(eep::CommitmentEep::Transfer(transfer)) =
            eep::parse_commitment_eep(commitment.kind, value)
        else {
            continue;
        };
        let giver_did = match commitment.giver {
            DealRole::QuoteAuthor => quote_author_did,
            DealRole::Counterparty => counterparty_did,
        };
        let side = if giver_did == owner { TransferSide::Giver } else { TransferSide::Receiver };
        let input = TransferCheckInput {
            side,
            terms: transfer,
            currency: terms.currency.clone(),
            giver_did: giver_did.to_string(),
        };
        let check = match call_sibling::<_, TransferCheckInput, TransferCheckOutput>(
            host,
            services::OBLIGATION,
            "obligation.transfer-check",
            &input,
        )
        .await
        {
            Ok(out) => {
                let mut warnings = Vec::new();
                if out.issuer_mailbox.as_deref() == Some("none") {
                    warnings.push("issuer-mailbox-none".to_string());
                }
                if out.home_exchange.is_none() {
                    warnings.push("no-home-exchange".to_string());
                }
                if out.expires_at_secs < now.saturating_add(30 * 24 * 3600) {
                    warnings.push("expires-soon".to_string());
                }
                if out.revocation != "good" {
                    warnings.push("revocation-not-good".to_string());
                }
                TransferCheck {
                    commitment_id: commitment.commitment_id.clone(),
                    result: "good".to_string(),
                    warnings,
                }
            }
            Err(SiblingError::Refused(e)) => {
                let code = e
                    .data
                    .as_ref()
                    .and_then(|d| d.get("code"))
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .or_else(|| {
                        (e.code == -32602 && !e.message.is_empty()).then(|| e.message.clone())
                    })
                    .unwrap_or_else(|| "not-checked".to_string());
                TransferCheck {
                    commitment_id: commitment.commitment_id.clone(),
                    result: code,
                    warnings: Vec::new(),
                }
            }
            Err(_) => TransferCheck {
                commitment_id: commitment.commitment_id.clone(),
                result: "not-checked".to_string(),
                warnings: Vec::new(),
            },
        };
        out.push(check);
    }
    out
}

pub(crate) async fn merge_transfer_checks<H: AppHost>(
    host: &H,
    quote_id: &str,
    checks: Vec<TransferCheck>,
) -> Result<(), String> {
    if checks.is_empty() {
        return Ok(());
    }
    let Some(mut pointer) =
        get_row::<super::RecordPointerRow, _>(host, super::QUOTES, quote_id).await?
    else {
        return Ok(());
    };
    let mut all = pointer.checks.take().unwrap_or_default();
    all.transfers = checks;
    pointer.checks = Some(all);
    put_row(host, super::QUOTES, quote_id, &pointer).await
}

/// Re-runs received-quote transfer checks that are not `good`, so the Hub's
/// "Check again" action can call `transaction.sync`.
pub(crate) async fn recheck_quotes<H: AppHost>(
    host: &H,
    conversation: &str,
    owner: &str,
    now: u64,
) {
    let filter = json!({ "conversation": conversation }).to_string();
    let Ok(pointers) =
        paging::query_all::<_, super::RecordPointerRow>(host, super::QUOTES, Some(filter)).await
    else {
        return;
    };
    for mut pointer in pointers {
        if pointer.mine {
            continue;
        }
        let needs =
            pointer.checks.as_ref().is_none_or(|c| c.transfers.iter().any(|t| t.result != "good"));
        if !needs {
            continue;
        }
        let Ok(held) = super::disclosures::load_quote(host, &pointer.record_id, now).await else {
            continue;
        };
        let Some(cp) = pointer.counterparty_did.as_deref() else { continue };
        let checks =
            quote_transfer_checks(host, &held.terms, &pointer.issuer, cp, owner, now).await;
        if checks.is_empty() {
            continue;
        }
        let mut all = pointer.checks.take().unwrap_or_default();
        if all.transfers != checks {
            all.transfers = checks;
            pointer.checks = Some(all);
            let _ = put_row(host, super::QUOTES, &pointer.id, &pointer).await;
        }
    }
}
