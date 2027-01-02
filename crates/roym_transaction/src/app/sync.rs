//! Transaction synchronization across conversation history.

pub(crate) mod cards;
pub(crate) mod confirm;
pub(crate) mod decline;
pub(crate) mod eep;
pub(crate) mod failure;
pub(crate) mod receipts;
pub(crate) mod settle_receipts;
pub(crate) mod steps;
#[cfg(test)]
mod tests;
pub(crate) mod transfer_cards;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use syneroym_app_host::{AppDataLayer, AppHost};
use syneroym_roym_core::{
    card::{self, CARD_CONTENT_TYPE},
    clock,
    conversation::{Direction, group::CARDS_NOT_IN_GROUPS_MESSAGE},
    envelope::Response,
    method::{
        Reply, SiblingError, call_sibling,
        conversation::{ChangesInput, ChangesOutput},
    },
    paging, services, signing,
    transaction::{
        self, AgreementReceiptPayload, MAX_CARDS_PER_CONVERSATION, ReceiptHalf, SYNC_WINDOW,
    },
};

use self::cards::{file_enquiry_card, file_quote_card};
use super::{
    AGREEMENTS, AgreementRow, CARDS, CardRow, LEDGER, SYNC_STATE, SyncStateRow, as_listed_ops,
    cards as app_cards, contact_ops, decide, disclosures, eep_issue, eep_return, eep_transfer,
    ensure_collections, eventlog_ops, get_row,
    hooks::ExtensionHooks,
    progress_ops, put_row,
    show_ops::{self, accept},
    want_bids,
};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SyncInput {
    pub conversation: String,
    #[serde(default)]
    pub full: bool,
}

#[derive(Debug, Serialize)]
pub struct SyncOutput {
    pub scanned: u32,
    pub filed: u32,
    pub refused: u32,
    pub unknown: u32,
    pub countersigned: u32,
    pub deferred: u32,
    /// Commitment failures this sync could not sign or send. The next sync
    /// tries them again.
    pub unsent_failures: u32,
    pub last_seq: u64,
    /// True only when the window was full (`scanned == SYNC_WINDOW`) and
    /// `last_seq` grew in this sync.
    pub more: bool,
}

#[derive(Debug, Default)]
pub(crate) struct FileCardResult {
    pub(crate) filed: bool,
    pub(crate) refused: bool,
    pub(crate) unknown: bool,
    pub(crate) countersigned: bool,
    pub(crate) deferred: bool,
}

#[derive(Debug)]
pub(crate) enum SyncError {
    NotDirect,
    Internal(String),
}

pub(crate) async fn sync<H: AppHost>(host: &H, input: SyncInput) -> Reply<SyncOutput> {
    sync_at(host, input, clock::now_secs()).await
}

pub(crate) async fn sync_at<H: AppHost>(host: &H, input: SyncInput, now: u64) -> Reply<SyncOutput> {
    let out = match sync_direct(host, &input.conversation, input.full, now).await {
        Ok(out) => out,
        Err(SyncError::NotDirect) => {
            return Err(Response::invalid_params(CARDS_NOT_IN_GROUPS_MESSAGE));
        }
        Err(SyncError::Internal(e)) => return Err(Response::internal_error(e)),
    };
    // The answer chain is deeper than the card loop; run it after the loop so
    // a tap's filing frames are gone before the answer starts.
    as_listed_ops::answer_waiting_in(host, &input.conversation, now).await;
    want_bids::decline_waiting(host, now).await;
    let _ = decide::recover_deciding_rows(host, now).await;
    Ok(out)
}

pub(crate) async fn sync_direct<H: AppHost>(
    host: &H,
    conversation: &str,
    full: bool,
    now: u64,
) -> Result<SyncOutput, SyncError> {
    ensure_collections(host).await.map_err(SyncError::Internal)?;

    let sync_state: SyncStateRow = match get_row(host, SYNC_STATE, conversation).await {
        Ok(Some(s)) => s,
        Ok(None) => SyncStateRow { last_seq: 0 },
        Err(e) => return Err(SyncError::Internal(e)),
    };

    let start = if full { 0 } else { sync_state.last_seq };
    let (messages, last_seq, kind) = match fetch_sync_messages(host, conversation, start).await {
        Ok(res) => res,
        Err(e) => {
            let msg = e.error.as_ref().map(|err| err.message.clone()).unwrap_or_default();
            return Err(SyncError::Internal(msg));
        }
    };
    if kind.as_deref() == Some("group") {
        return Err(SyncError::NotDirect);
    }

    let card_filter = json!({ "conversation": conversation }).to_string();
    let mut card_count = match paging::count(host, CARDS, Some(card_filter)).await {
        Ok(c) => c,
        Err(e) => return Err(SyncError::Internal(e)),
    };

    let mut stats = SyncStats::default();
    let mut first_declined: Option<u64> = None;
    let owner = signing::owner_did(host).await.unwrap_or_default();

    for m in messages {
        stats.scanned += 1;
        let vseq = m.get("visible_seq").and_then(Value::as_u64);
        match classify_sync_message(host, &m, conversation, now, &owner, card_count).await {
            Ok(SyncOutcome::Skip) => {}
            Ok(SyncOutcome::Declined) => {
                first_declined = first_declined.or(vseq.map(|s| s.saturating_sub(1)));
            }
            Ok(SyncOutcome::Deferred) => {
                first_declined = first_declined.or(vseq.map(|s| s.saturating_sub(1)));
                stats.deferred += 1;
            }
            Ok(SyncOutcome::Filed(file_res)) => {
                card_count += 1;
                stats.record_filed(&file_res);
            }
            Err(e) => return Err(SyncError::Internal(e)),
        }
    }

    // A concurrent sync with no decline can advance `last_seq` past a row that
    // a slower run deferred, though `card_claims` still prevents duplicate
    // state writes if messages are re-scanned.
    let new_last_seq = first_declined.unwrap_or_else(|| sync_state.last_seq.max(last_seq));
    if let Err(e) =
        put_row(host, SYNC_STATE, conversation, &SyncStateRow { last_seq: new_last_seq }).await
    {
        return Err(SyncError::Internal(e));
    }

    let unsent_failures =
        confirm::confirm_own_reservations(host, &ExtensionHooks, conversation, &owner, now).await;
    Box::pin(eep_issue::run(host, conversation, &owner, now)).await;
    Box::pin(eep_return::run(host, conversation, &owner, now)).await;
    Box::pin(eep_transfer::run_before(host, conversation, &owner, now)).await;
    let _ = progress_ops::tick_conversation_at(host, conversation, now).await;
    Box::pin(eep_transfer::run_after(host, conversation, &owner, now)).await;
    eep_transfer::recheck_quotes(host, conversation, &owner, now).await;
    let _ = eventlog_ops::derive_conversation(host, conversation, now).await;

    let more = stats.scanned == SYNC_WINDOW && new_last_seq > sync_state.last_seq;

    Ok(SyncOutput {
        scanned: stats.scanned,
        filed: stats.filed,
        refused: stats.refused,
        unknown: stats.unknown,
        countersigned: stats.countersigned,
        deferred: stats.deferred,
        unsent_failures,
        last_seq: new_last_seq,
        more,
    })
}

async fn fetch_sync_messages<H: AppHost>(
    host: &H,
    conversation: &str,
    start: u64,
) -> Result<(Vec<Value>, u64, Option<String>), Response> {
    let out = match call_sibling::<_, ChangesInput, ChangesOutput>(
        host,
        services::CONVERSATION,
        "conversation.changes",
        &ChangesInput {
            conversation: conversation.to_string(),
            after_seq: Some(start),
            limit: Some(SYNC_WINDOW),
        },
    )
    .await
    {
        Ok(o) => o,
        Err(SiblingError::Refused(e)) => return Err(Response::internal_error(e.message)),
        Err(SiblingError::Transport(e) | SiblingError::BadReply(e)) => {
            return Err(Response::internal_error(e));
        }
    };

    let kind = serde_json::to_value(out.kind).ok().and_then(|v| v.as_str().map(str::to_string));
    let messages = serde_json::to_value(out.messages)
        .ok()
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default();
    Ok((messages, out.last_seq, kind))
}

#[derive(Default)]
struct SyncStats {
    scanned: u32,
    filed: u32,
    refused: u32,
    unknown: u32,
    countersigned: u32,
    deferred: u32,
}

impl SyncStats {
    fn record_filed(&mut self, res: &FileCardResult) {
        if res.filed {
            self.filed += 1;
        }
        if res.refused {
            self.refused += 1;
        }
        if res.unknown {
            self.unknown += 1;
        }
        if res.countersigned {
            self.countersigned += 1;
        }
    }
}

/// What a single history message meant for sync, once it has been classified.
enum SyncOutcome {
    /// Not a card, deleted, missing an id, or already filed -- nothing to do.
    Skip,
    /// A card this node would otherwise file, but the conversation is at its
    /// card-count cap.
    Declined,
    /// A card whose prerequisite is missing but still within the deferral
    /// window.
    Deferred,
    /// Filed (successfully or as a refusal); carries the counters to fold in.
    Filed(FileCardResult),
}

/// Decides what to do with one history message: skip it, decline it for
/// being over the per-conversation card cap, or file it as a card.
async fn classify_sync_message<H: AppHost>(
    host: &H,
    m: &Value,
    conversation: &str,
    now: u64,
    owner: &str,
    card_count: usize,
) -> Result<SyncOutcome, String> {
    let content_type = m.get("content_type").and_then(Value::as_str).unwrap_or("");
    if content_type != CARD_CONTENT_TYPE {
        return Ok(SyncOutcome::Skip);
    }
    if m.get("deleted_at_secs").and_then(Value::as_u64).is_some() {
        return Ok(SyncOutcome::Skip);
    }
    let msg_id = match m.get("id").and_then(Value::as_str) {
        Some(id) => id,
        None => return Ok(SyncOutcome::Skip),
    };
    let exists = match AppDataLayer::get(host, CARDS.to_string(), msg_id.to_string()).await {
        Ok(o) => o.is_some(),
        Err(e) => return Err(e.to_string()),
    };
    if exists {
        return Ok(SyncOutcome::Skip);
    }
    if card_count >= MAX_CARDS_PER_CONVERSATION {
        return Ok(SyncOutcome::Declined);
    }

    let file_res = file_incoming_card(host, m, conversation, now, owner).await?;
    if file_res.deferred { Ok(SyncOutcome::Deferred) } else { Ok(SyncOutcome::Filed(file_res)) }
}

fn init_card_row(m: &Value, conversation: &str, now: u64) -> CardRow {
    let msg_id = m.get("id").and_then(Value::as_str).unwrap_or("").to_string();
    let direction_str = m.get("direction").and_then(Value::as_str).unwrap_or("incoming");
    let direction =
        if direction_str == "outgoing" { Direction::Outgoing } else { Direction::Incoming };
    let sender_timestamp_ms =
        m.get("sender_timestamp_ms").and_then(Value::as_i64).unwrap_or(now as i64 * 1000);

    CardRow {
        message_id: msg_id,
        conversation: conversation.to_string(),
        direction,
        sender_timestamp_ms,
        card_type: String::new(),
        version: 0,
        known: false,
        verified: false,
        expired: false,
        repeat: false,
        reason: None,
        issuer: None,
        record_id: None,
        revocation_status: None,
        data: None,
        stored_at_secs: now,
        declined: None,
        deal_state: None,
        version_count: None,
        agreement_payee: None,
        agreement_payment_methods: Vec::new(),
    }
}

async fn dispatch_known_card<H: AppHost>(
    host: &H,
    row: CardRow,
    card: &card::Card,
    conversation: &str,
    now: u64,
    owner: &str,
) -> Result<FileCardResult, String> {
    match card.card_type.as_str() {
        "enquiry" => {
            file_enquiry_card(
                host,
                row,
                &card.envelope,
                &card.disclosures,
                conversation,
                now,
                owner,
            )
            .await
        }
        "quote" => {
            file_quote_card(host, row, &card.envelope, &card.disclosures, conversation, now, owner)
                .await
        }
        "agreement-receipt" => {
            file_agreement_receipt_card(
                host,
                row,
                &card.envelope,
                &card.disclosures,
                conversation,
                now,
                owner,
            )
            .await
        }
        "agreement-progress" => {
            receipts::file_progress_card(
                host,
                row,
                &card.envelope,
                &card.disclosures,
                conversation,
                now,
                owner,
            )
            .await
        }
        "payment-request" => {
            settle_receipts::file_payment_request_card(
                host,
                row,
                &card.envelope,
                &card.disclosures,
                conversation,
                now,
                owner,
            )
            .await
        }
        "payment-acknowledgement" => {
            settle_receipts::file_payment_ack_card(
                host,
                row,
                &card.envelope,
                &card.disclosures,
                conversation,
                now,
                owner,
            )
            .await
        }
        "fulfilment-receipt" => {
            settle_receipts::file_fulfilment_card(
                host,
                row,
                &card.envelope,
                &card.disclosures,
                conversation,
                now,
                owner,
            )
            .await
        }
        _ => dispatch_later_card(host, row, card, conversation, now, owner).await,
    }
}

/// The cards that follow an agreement: steps, declines and commitment
/// failures.
async fn dispatch_later_card<H: AppHost>(
    host: &H,
    row: CardRow,
    card: &card::Card,
    conversation: &str,
    now: u64,
    owner: &str,
) -> Result<FileCardResult, String> {
    match card.card_type.as_str() {
        "step" => {
            steps::file_step_card(host, row, &card.envelope, &card.disclosures, conversation, now)
                .await
        }
        "deal-decline" => {
            decline::file_deal_decline_card(
                host,
                row,
                &card.envelope,
                &card.disclosures,
                conversation,
                now,
            )
            .await
        }
        "eep" => eep::file_eep_card(host, row, &card.envelope, conversation, now, owner).await,
        "eep-endorsement" => {
            transfer_cards::file_endorsement(host, row, &card.envelope, conversation, now, owner)
                .await
        }
        "eep-reissue-refusal" => {
            transfer_cards::file_refusal(host, row, &card.envelope, conversation, now).await
        }
        "commitment-failure" => {
            failure::file_commitment_failure_card(
                host,
                row,
                &card.envelope,
                &card.disclosures,
                conversation,
                now,
                owner,
            )
            .await
        }
        _ => refuse_card(host, row, "a known card type this build does not file").await,
    }
}

pub(crate) async fn file_incoming_card<H: AppHost>(
    host: &H,
    m: &Value,
    conversation: &str,
    now: u64,
    owner: &str,
) -> Result<FileCardResult, String> {
    let mut row = init_card_row(m, conversation, now);

    let body = match m.get("body").and_then(Value::as_str) {
        Some(b) => b,
        None => return refuse_card(host, row, "no body").await,
    };

    let card = match card::parse_card(body) {
        Ok(c) => c,
        Err(e) => return refuse_card(host, row, e.to_string()).await,
    };

    row.card_type = card.card_type.clone();
    row.version = card.version;
    row.known = card::is_known_card(&card.card_type, card.version);
    if !row.known {
        app_cards::insert_card_once(host, &row).await?;
        return Ok(FileCardResult {
            filed: true,
            refused: false,
            unknown: true,
            countersigned: false,
            deferred: false,
        });
    }

    let author = m.get("author").and_then(Value::as_str).unwrap_or_default();
    if show_ops::is_shown_card(&card.card_type) {
        let arrived = accept::Arrived { envelope: &card.envelope, author, conversation, now };
        return accept::file_card(host, row, arrived).await;
    }
    if contact_ops::is_contact_card(&card.card_type) {
        let arrived = contact_ops::Arrived { envelope: &card.envelope, author, conversation, now };
        return contact_ops::file_card(host, row, arrived).await;
    }
    dispatch_known_card(host, row, &card, conversation, now, owner).await
}

/// Stores a refused card only if no card row exists yet for `message_id`.
pub(crate) async fn refuse_card<H: AppHost>(
    host: &H,
    mut row: CardRow,
    reason: impl Into<String>,
) -> Result<FileCardResult, String> {
    row.reason = Some(reason.into());
    app_cards::insert_card_once(host, &row).await?;
    Ok(FileCardResult {
        filed: true,
        refused: true,
        unknown: false,
        countersigned: false,
        deferred: false,
    })
}

async fn validate_receipt_against_quote<H: AppHost>(
    host: &H,
    payload: &AgreementReceiptPayload,
    issued_at: u64,
    now: u64,
) -> Result<disclosures::HeldQuote, &'static str> {
    let held = match disclosures::load_quote(host, &payload.quote_record_id, now).await {
        Ok(h) => h,
        Err(disclosures::LoadQuoteError::Missing) => {
            return Err("attests a quote this node does not hold");
        }
        Err(disclosures::LoadQuoteError::Storage(_)) => return Err("storage error loading quote"),
        Err(disclosures::LoadQuoteError::Invalid(_)) => {
            return Err("the quote it attests does not verify");
        }
    };
    if held.signed.terms != payload.terms {
        return Err("terms differ from the quote");
    }
    if transaction::check_viewed(&payload.viewed_lang, payload.viewed_via_mt, &held.terms).is_err()
    {
        return Err("viewed language invalid");
    }
    if payload.counterparty_did != held.signed.counterparty_did
        || payload.quote_author_did != held.verdict.issuer.as_deref().unwrap_or("")
    {
        return Err("names the wrong parties");
    }
    if issued_at >= payload.terms.quote_expires_at_secs {
        return Err("accepted after the quote expired");
    }
    Ok(held)
}

fn init_receipt_agreement_row(
    payload: &AgreementReceiptPayload,
    held: &disclosures::HeldQuote,
    conversation: &str,
    now: u64,
) -> AgreementRow {
    AgreementRow {
        quote_record_id: payload.quote_record_id.clone(),
        formed_as: None,
        quote_id: held.signed.quote_id.clone(),
        conversation: conversation.to_string(),
        counterparty_did: payload.counterparty_did.clone(),
        quote_author_did: payload.quote_author_did.clone(),
        terms: held.terms.clone(),
        state: None,
        state_reason: None,
        cancel_reason: None,
        seq: None,
        commitments: Vec::new(),
        agreed_at_secs: None,
        counterparty: None,
        quote_author: None,
        updated_at_secs: now,
    }
}

async fn file_agreement_receipt_card<H: AppHost>(
    host: &H,
    mut row: CardRow,
    envelope: &str,
    disclosures: &[String],
    conversation: &str,
    now: u64,
    owner: &str,
) -> Result<FileCardResult, String> {
    if !disclosures.is_empty() {
        return refuse_card(host, row, "disclosures not permitted on agreement receipt card").await;
    }
    let v = transaction::verify_agreement_receipt(envelope, now);
    if !v.verified {
        let reason = v.reason.unwrap_or_else(|| "agreement receipt does not verify".to_string());
        return refuse_card(host, row, reason).await;
    }
    let payload = match v.payload.as_ref() {
        Some(p) => p,
        None => return refuse_card(host, row, "missing payload").await,
    };
    let issued_at = v.issued_at_secs.unwrap_or(0);
    let held = match validate_receipt_against_quote(host, payload, issued_at, now).await {
        Ok(h) => h,
        Err(reason) => return refuse_card(host, row, reason).await,
    };
    let mut row_agr: AgreementRow =
        match get_row(host, AGREEMENTS, &payload.quote_record_id).await? {
            Some(r) => r,
            None => init_receipt_agreement_row(payload, &held, conversation, now),
        };
    let rid = v.record_id.as_deref().unwrap_or_default();
    let already_held = row_agr.half(payload.role).is_some_and(|half| half.record_id == rid);
    row.repeat = app_cards::claim_card_record(
        host,
        conversation,
        rid,
        &row.message_id,
        row.direction == Direction::Outgoing,
        already_held,
    )
    .await?;
    if row_agr.half(payload.role).is_none() {
        let half = ReceiptHalf {
            envelope: envelope.to_string(),
            record_id: v.record_id.clone().unwrap_or_default(),
            issuer: v.issuer.clone().unwrap_or_default(),
            issued_at_secs: issued_at,
        };
        row_agr.set_half(payload.role, half);
        if payload.role == transaction::DealRole::QuoteAuthor {
            row_agr.agreed_at_secs = Some(issued_at);
        }
        row_agr.updated_at_secs = now;
        put_row(host, AGREEMENTS, &payload.quote_record_id, &row_agr).await?;
    }
    row.verified = true;
    row.data = Some(disclosures::plain_view(
        &serde_json::to_value(payload).unwrap_or(Value::Null),
        &held.disclosures,
    ));
    row.issuer = v.issuer;
    row.record_id = v.record_id;
    row.revocation_status = v.revocation_status;
    let countersigned = if payload.role == transaction::DealRole::Counterparty
        && owner == row_agr.quote_author_did
    {
        match decide::run(host, &mut row_agr, &held, now).await {
            Ok(cs) => cs,
            Err(e) => {
                let dec_key = decide::decision_id(&held.signed.quote_id);
                if let Ok(Some(dec)) =
                    get_row::<decide::DecisionRow, _>(host, LEDGER, &dec_key).await
                    && dec.state == decide::DecisionState::Deciding
                {
                    false
                } else {
                    return Err(e);
                }
            }
        }
    } else {
        false
    };
    app_cards::store_verified_card(host, &row).await?;
    Ok(FileCardResult {
        filed: true,
        refused: false,
        unknown: false,
        countersigned,
        deferred: false,
    })
}
