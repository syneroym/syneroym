//! `demand.send`, `demand.get`, and `demand.list` on the holder's side.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    admit, clock,
    deal::LocalText,
    eep::{
        EepError,
        requests::{
            self, DemandEvidence, EepDeclinePayload, EepDemandPayload, PriceCheck,
            REDEMPTION_NOTICE_SECS, check_demand, holder_demand_state, no_answer_level,
        },
    },
    envelope::Response,
    intent::{IntentKind, IntentPayload},
    method::{
        NoParams, Reply,
        obligation::{
            DemandAnswerView, DemandAnsweredInput, DemandEvidenceView, DemandGetInput,
            DemandGetOutput, DemandListOutput, DemandSendInput, DemandSendOutput, HolderDemandItem,
        },
    },
    paging,
    record::{self, Envelope, RECORD_INTENT, VerifyOptions},
    revocations,
};

use super::{
    origin::{self, Side},
    receive, records,
    store::{
        self, DemandAnswer, HELD, HeldRow, HolderDemandRow, MailboxOfRow, OutRow, SendState,
        demand_key, mailbox_of_key, out_key,
    },
    views,
};
use crate::app::refused;

pub(crate) mod decline;
pub(crate) mod issuer;

/// `demand.send`: signs and queues a demand against one live held EEP version
/// for an offering of the EEP's issuer.
pub(crate) async fn send<H: AppHost>(host: &H, input: DemandSendInput) -> Reply<DemandSendOutput> {
    let now = clock::now_secs();
    if super::transfer::lock::holds(host, &input.eep_id, input.version).await? {
        return Err(refused("eep-being-passed"));
    }
    let latest = receive::latest_held_live(host, &input.eep_id, input.version, now).await?;
    let (intent_record, intent) =
        verify_offering(host, &input.intent_envelope, &latest.issuer_did, now).await?;
    if let Some(variant_id) = input.variant_id.as_deref()
        && !intent.variants.iter().any(|v| v.variant_id == variant_id)
    {
        return Err(refused("variant-unknown"));
    }
    ensure_no_open_demand(host, &input.eep_id, input.version, now).await?;

    let eep_env = Envelope::from_json(&latest.envelope)
        .map_err(|e| Response::internal_error(e.to_string()))?;
    let eep_record = eep_env.record_id().map_err(|e| Response::internal_error(e.to_string()))?;
    let reply_to = admit::service_id(host).await;
    let draft_input = DemandDraftInput {
        eep_id: &input.eep_id,
        version: input.version,
        eep_record: &eep_record,
        issuer_did: &latest.issuer_did,
        intent_id: &intent.intent_id,
        intent_record: &intent_record,
        variant_id: input.variant_id.clone(),
        note: input.note.clone(),
        conversation_address: &input.conversation_address,
        reply_to: &reply_to,
    };
    let (demand_envelope, record_id, answer_by_secs) =
        sign_and_check_demand(host, &draft_input, now).await?;

    let request = json!({
        "method": "obligation.demand",
        "params": {
            "demand": demand_envelope,
            "version": latest.envelope,
        },
    })
    .to_string();
    let row = HolderDemandRow {
        kind: "demand".to_string(),
        envelope: demand_envelope,
        eep_id: input.eep_id,
        version: input.version,
        issuer_did: latest.issuer_did,
        intent_envelope: input.intent_envelope,
        variant_id: input.variant_id,
        answer_by_secs,
        send: SendState::new(record_id.clone()),
        answer: None,
        price_check: None,
    };
    let out = OutRow {
        target: latest.issuer_address,
        method: "obligation.demand".to_string(),
        request,
        retry_until_secs: answer_by_secs,
        deposit_first: true,
    };
    let rows = vec![
        (demand_key(&record_id), store::row_bytes(&row).map_err(Response::internal_error)?),
        (out_key(&record_id), store::row_bytes(&out).map_err(Response::internal_error)?),
    ];
    let clash = store::create_rows(host, HELD, rows).await.map_err(Response::internal_error)?;
    if clash.is_some() {
        return Err(Response::internal_error("unexpected record id collision for demand"));
    }
    Ok(DemandSendOutput { record_id, answer_by_secs })
}

struct DemandDraftInput<'a> {
    eep_id: &'a str,
    version: u32,
    eep_record: &'a str,
    issuer_did: &'a str,
    intent_id: &'a str,
    intent_record: &'a str,
    variant_id: Option<String>,
    note: Option<LocalText>,
    conversation_address: &'a str,
    reply_to: &'a str,
}

impl DemandDraftInput<'_> {
    fn payload(&self, answer_by_secs: u64) -> EepDemandPayload {
        EepDemandPayload {
            eep_id: self.eep_id.to_string(),
            version: self.version,
            eep_record: self.eep_record.to_string(),
            issuer_did: self.issuer_did.to_string(),
            intent_id: self.intent_id.to_string(),
            intent_record: self.intent_record.to_string(),
            variant_id: self.variant_id.clone(),
            note: self.note.clone(),
            conversation_address: self.conversation_address.to_string(),
            reply_to: self.reply_to.to_string(),
            answer_by_secs,
        }
    }
}

async fn sign_and_check_demand<H: AppHost>(
    host: &H,
    input: &DemandDraftInput<'_>,
    now: u64,
) -> Reply<(String, String, u64)> {
    let first_answer_by = now.saturating_add(REDEMPTION_NOTICE_SECS);
    let first_payload = input.payload(first_answer_by);
    let first_env = records::sign_demand(host, &first_payload).await?;
    let first_verified = verify_own_demand(&first_env)?;
    if check_demand(&first_payload, &first_verified).is_ok() {
        return Ok((first_env, first_verified.record_id, first_answer_by));
    }

    // Re-sign once anchored to the host's actual signing second so a second
    // boundary tick never violates `answer_by_secs == issued_at + 7 days`.
    let answer_by_secs = first_verified.issued_at_secs.saturating_add(REDEMPTION_NOTICE_SECS);
    let payload = input.payload(answer_by_secs);
    let env = records::sign_demand(host, &payload).await?;
    let verified = verify_own_demand(&env)?;
    check_demand(&payload, &verified).map_err(EepError::into_response)?;
    Ok((env, verified.record_id, answer_by_secs))
}

fn verify_own_demand(text: &str) -> Reply<record::VerifiedRecord> {
    let env = Envelope::from_json(text).map_err(|e| Response::internal_error(e.to_string()))?;
    record::verify(&env, &VerifyOptions::new(env.issued_at_secs))
        .map_err(|e| Response::internal_error(e.to_string()))
}

async fn verify_offering<H: AppHost>(
    host: &H,
    envelope: &str,
    issuer_did: &str,
    now: u64,
) -> Reply<(String, IntentPayload)> {
    let set = revocations::load(host, &[issuer_did], now).await;
    let opts = VerifyOptions::new(now).with_revocations(&set);
    let verified = record::verify_json(envelope, &opts).map_err(|_| refused("offering-invalid"))?;
    if verified.record_type != RECORD_INTENT || verified.issuer != issuer_did {
        return Err(refused("offering-invalid"));
    }
    let intent: IntentPayload =
        serde_json::from_value(verified.payload).map_err(|_| refused("offering-invalid"))?;
    if intent.kind != IntentKind::Offer {
        return Err(refused("offering-invalid"));
    }
    Ok((verified.record_id, intent))
}

async fn ensure_no_open_demand<H: AppHost>(
    host: &H,
    eep_id: &str,
    version: u32,
    now: u64,
) -> Reply<()> {
    let filter = Some(json!({ "eep_id": eep_id }).to_string());
    let rows: Vec<HolderDemandRow> = paging::filter_map(host, HELD, filter, |row| {
        if !row.id.starts_with("demand:") {
            return None;
        }
        serde_json::from_slice(&row.payload).ok()
    })
    .await
    .map_err(Response::internal_error)?;

    if rows.into_iter().any(|row| row.version == version && is_holder_demand_open(&row, now)) {
        return Err(refused("demand-open"));
    }
    Ok(())
}

fn is_holder_demand_open(row: &HolderDemandRow, now: u64) -> bool {
    row.answer.is_none()
        && now < row.answer_by_secs
        && matches!(row.send.state.as_str(), "sent" | "pending" | "deposited" | "delivered")
}

/// `demand.list`: lists held requests the holder sent and received requests the
/// issuer must answer.
pub(crate) async fn list<H: AppHost>(host: &H, _: NoParams) -> Reply<DemandListOutput> {
    let now = clock::now_secs();
    store::ensure_held(host).await.map_err(Response::internal_error)?;
    let filter = Some(json!({ "kind": "demand" }).to_string());
    let rows: Vec<(String, HolderDemandRow)> = paging::filter_map(host, HELD, filter, |row| {
        let record_id = row.id.strip_prefix("demand:")?.to_string();
        let parsed = serde_json::from_slice::<HolderDemandRow>(&row.payload).ok()?;
        Some((record_id, parsed))
    })
    .await
    .map_err(Response::internal_error)?;

    let mailboxes = load_mailboxes(host, &rows).await?;
    let mut sent = Vec::with_capacity(rows.len());
    for (record_id, row) in rows {
        let mailbox = mailboxes.get(&row.issuer_did).cloned();
        sent.push(holder_item(host, &record_id, &row, mailbox, now).await?);
    }
    sent.sort_by(|a, b| {
        b.answer_by_secs.cmp(&a.answer_by_secs).then_with(|| a.record_id.cmp(&b.record_id))
    });
    let received = issuer::issuer_list_items(host, now).await?;
    Ok(DemandListOutput { sent, received })
}

/// `demand.get`: returns full details of one demand on holder or issuer side.
pub(crate) async fn get<H: AppHost>(host: &H, input: DemandGetInput) -> Reply<DemandGetOutput> {
    let now = clock::now_secs();
    store::ensure_held(host).await.map_err(Response::internal_error)?;
    store::ensure_eeps(host).await.map_err(Response::internal_error)?;
    let Some(row) = store::get_row::<H, HolderDemandRow>(host, HELD, &demand_key(&input.record_id))
        .await
        .map_err(Response::internal_error)?
    else {
        return issuer::issuer_get(host, &input.record_id, now).await;
    };
    let held = store::get_row::<H, HeldRow>(host, HELD, &store::held_key(&row.eep_id, row.version))
        .await
        .map_err(Response::internal_error)?;
    let version_envelope = held.as_ref().map(|h| h.envelope.clone()).unwrap_or_default();
    let (currency, face_value_minor, holder_did) = held_terms(held.as_ref());
    let version_home = held.as_ref().map(|_| {
        let home = Envelope::from_json(&version_envelope)
            .ok()
            .and_then(|e| {
                serde_json::from_value::<syneroym_roym_core::eep::EepPayload>(e.payload).ok()
            })
            .and_then(|p| p.home_exchange);
        syneroym_roym_core::method::obligation::VersionHome { home_exchange: home }
    });
    let demand_payload = parse_demand_payload(&row.envelope)?;
    let evidence = demand_evidence(&row);
    let state = derive_holder_state(&row, now);
    let level = if state == "unanswered" { Some(no_answer_level(&evidence)) } else { None };
    let issuer_mailbox =
        store::get_row::<H, MailboxOfRow>(host, HELD, &mailbox_of_key(&row.issuer_did))
            .await
            .map_err(Response::internal_error)?
            .map(|m| m.value);
    let offering_title = views::title_of(&row.intent_envelope, &demand_payload.intent_id);
    let answer = match row.answer.as_ref() {
        Some(answer) => Some(answer_view(host, answer, now).await?),
        None => None,
    };
    let (revocation, revocation_reason) = record_status(host, &row.envelope, now).await;
    let issued_in = origin::issued_in(host, Side::Holder, &row.eep_id)
        .await
        .map_err(Response::internal_error)?;

    Ok(DemandGetOutput {
        record_id: input.record_id,
        role: "holder".to_string(),
        eep_id: row.eep_id,
        version: row.version,
        state,
        answer_by_secs: row.answer_by_secs,
        issuer_did: row.issuer_did,
        holder_did,
        intent_id: demand_payload.intent_id,
        offering_title,
        variant_id: row.variant_id,
        note: demand_payload.note,
        conversation_address: demand_payload.conversation_address,
        currency,
        face_value_minor,
        demand_envelope: row.envelope,
        version_envelope,
        revocation,
        revocation_reason,
        intent_envelope: Some(row.intent_envelope),
        send_state: Some(row.send.state),
        proofs: row.send.proofs,
        evidence: Some(evidence_view(evidence)),
        level,
        issuer_mailbox,
        answer,
        price_check: row.price_check,
        issued_in,
        version_home,
    })
}

/// `demand.answered`: records a quote answer on a holder's or issuer's demand
/// row and evaluates the list-price check when held on the holder side.
pub(crate) async fn answered<H: AppHost>(
    host: &H,
    input: DemandAnsweredInput,
) -> Reply<PriceCheck> {
    let now = clock::now_secs();
    store::ensure_held(host).await.map_err(Response::internal_error)?;
    store::ensure_eeps(host).await.map_err(Response::internal_error)?;
    let Some(mut row) =
        store::get_row::<H, HolderDemandRow>(host, HELD, &demand_key(&input.demand))
            .await
            .map_err(Response::internal_error)?
    else {
        return issuer::mark_quoted(host, &input, now).await;
    };
    if row.issuer_did != input.issuer_did {
        return Err(refused("not-issuer"));
    }
    let check = holder_price_check(&row, &input)?;
    if row.answer.is_none() {
        row.answer = Some(DemandAnswer {
            kind: "quote".to_string(),
            record_id: input.quote_record_id,
            at_secs: now,
            envelope: None,
        });
        row.price_check = Some(check.clone());
        store::put_row(host, HELD, &demand_key(&input.demand), &row)
            .await
            .map_err(Response::internal_error)?;
    }
    Ok(check)
}

fn holder_price_check(row: &HolderDemandRow, input: &DemandAnsweredInput) -> Reply<PriceCheck> {
    let demand_payload = parse_demand_payload(&row.envelope)?;
    let intent_env = Envelope::from_json(&row.intent_envelope)
        .map_err(|e| Response::internal_error(e.to_string()))?;
    let intent: IntentPayload = serde_json::from_value(intent_env.payload)
        .map_err(|e| Response::internal_error(e.to_string()))?;
    Ok(requests::price_check(
        &intent,
        row.variant_id.as_deref(),
        &demand_payload.intent_id,
        input.intent_id.as_deref(),
        &input.currency,
        &input.issuer_given,
    ))
}

async fn holder_item<H: AppHost>(
    host: &H,
    record_id: &str,
    row: &HolderDemandRow,
    issuer_mailbox: Option<String>,
    now: u64,
) -> Reply<HolderDemandItem> {
    let held = store::get_row::<H, HeldRow>(host, HELD, &store::held_key(&row.eep_id, row.version))
        .await
        .map_err(Response::internal_error)?;
    let (currency, face_value_minor, _) = held_terms(held.as_ref());
    let intent_id = parse_demand_payload(&row.envelope).map(|p| p.intent_id).unwrap_or_default();
    let offering_title = views::title_of(&row.intent_envelope, &intent_id);
    let evidence = demand_evidence(row);
    let state = derive_holder_state(row, now);
    let level = if state == "unanswered" { Some(no_answer_level(&evidence)) } else { None };
    let answer = match row.answer.as_ref() {
        Some(answer) => Some(answer_view(host, answer, now).await?),
        None => None,
    };
    Ok(HolderDemandItem {
        record_id: record_id.to_string(),
        eep_id: row.eep_id.clone(),
        version: row.version,
        issuer_did: row.issuer_did.clone(),
        currency,
        face_value_minor,
        offering_title,
        state,
        answer_by_secs: row.answer_by_secs,
        evidence: evidence_view(evidence),
        level,
        issuer_mailbox,
        answer,
        price_check: row.price_check.clone(),
    })
}

async fn load_mailboxes<H: AppHost>(
    host: &H,
    rows: &[(String, HolderDemandRow)],
) -> Reply<BTreeMap<String, String>> {
    let mut map = BTreeMap::new();
    for (_, row) in rows {
        if map.contains_key(&row.issuer_did) {
            continue;
        }
        if let Some(found) =
            store::get_row::<H, MailboxOfRow>(host, HELD, &mailbox_of_key(&row.issuer_did))
                .await
                .map_err(Response::internal_error)?
        {
            map.insert(row.issuer_did.clone(), found.value);
        }
    }
    Ok(map)
}

fn held_terms(held: Option<&HeldRow>) -> (String, i64, String) {
    held.and_then(|held| store::eep_terms(&held.envelope))
        .map(|terms| (terms.currency, terms.face_value_minor, terms.holder_did))
        .unwrap_or_else(|| (String::new(), 0, String::new()))
}

fn parse_demand_payload(envelope: &str) -> Reply<EepDemandPayload> {
    let env = Envelope::from_json(envelope).map_err(|e| Response::internal_error(e.to_string()))?;
    serde_json::from_value(env.payload).map_err(|e| Response::internal_error(e.to_string()))
}

fn derive_holder_state(row: &HolderDemandRow, now: u64) -> String {
    holder_demand_state(
        &row.send.state,
        row.answer.as_ref().map(|a| a.kind.as_str()),
        row.answer.as_ref().map(|a| a.at_secs),
        row.answer_by_secs,
        now,
    )
    .to_string()
}

pub(crate) fn demand_evidence(row: &HolderDemandRow) -> DemandEvidence {
    let delivered_receipt = row
        .send
        .proofs
        .iter()
        .any(|proof| proof_final_state(proof).as_deref() == Some("delivered"));
    let stored_proof = !row.send.proofs.is_empty();
    let call_failed = row.send.state == "call-failed";
    let direct_delivered = row.send.state == "delivered" && !delivered_receipt;
    let never_through =
        matches!(row.send.state.as_str(), "sent" | "pending" | "given-up") && !stored_proof;
    DemandEvidence { delivered_receipt, call_failed, stored_proof, direct_delivered, never_through }
}

fn proof_final_state(proof_json: &str) -> Option<String> {
    let value: Value = serde_json::from_str(proof_json).ok()?;
    value.get("final_receipt")?.get("state")?.as_str().map(str::to_string)
}

fn evidence_view(e: DemandEvidence) -> DemandEvidenceView {
    DemandEvidenceView {
        delivered_receipt: e.delivered_receipt,
        call_failed: e.call_failed,
        stored_proof: e.stored_proof,
        direct_delivered: e.direct_delivered,
        never_through: e.never_through,
    }
}

/// The current revocation word and reason of one stored record. A record
/// saved by a countersign reads `good`; a still-refused one reads `revoked`
/// and carries the verifier's reason.
async fn record_status<H: AppHost>(
    host: &H,
    text: &str,
    now: u64,
) -> (Option<String>, Option<String>) {
    if text.is_empty() {
        return (None, None);
    }
    let masters = records::masters_of(text);
    let refs: Vec<&str> = masters.iter().map(String::as_str).collect();
    match records::verify_with_revocations(host, text, now, &refs).await {
        Ok(verified) => (Some(records::revocation_word(verified.revocation_status)), None),
        Err(resp) => (Some("revoked".to_string()), Some(views::refusal_reason(&resp))),
    }
}

async fn answer_view<H: AppHost>(
    host: &H,
    answer: &DemandAnswer,
    now: u64,
) -> Reply<DemandAnswerView> {
    let mut view = answer_view_basic(answer);
    if let Some(text) = answer.envelope.as_deref() {
        let (revocation, reason) = record_status(host, text, now).await;
        view.revocation = revocation;
        view.revocation_reason = reason;
    }
    Ok(view)
}

fn answer_view_basic(answer: &DemandAnswer) -> DemandAnswerView {
    let decline_payload = answer.envelope.as_deref().and_then(|text| {
        let env = Envelope::from_json(text).ok()?;
        serde_json::from_value::<EepDeclinePayload>(env.payload).ok()
    });
    DemandAnswerView {
        kind: answer.kind.clone(),
        record_id: answer.record_id.clone(),
        at_secs: answer.at_secs,
        code: decline_payload.as_ref().and_then(|p| p.code.map(|c| c.as_str().to_string())),
        reason: decline_payload.and_then(|p| p.reason),
        envelope: answer.envelope.clone(),
        revocation: None,
        revocation_reason: None,
    }
}

#[cfg(test)]
pub(crate) mod tests;
