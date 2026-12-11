//! Transaction data backup: export and import.

pub(crate) mod as_listed;
pub(crate) mod defaults;
pub(crate) mod disclosures;
pub(crate) mod failure;
pub(crate) mod header;
pub(crate) mod reservations;
pub(crate) mod sections;
pub(crate) mod steps;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashMap};

use header::validate_bundle_header;
use serde::Serialize;
use serde_json::{Value, json};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    backup::{
        self, Bundle, ImportInput, SECTION_AGREEMENT_PROGRESS, SECTION_AGREEMENTS,
        SECTION_AS_LISTED, SECTION_CARDS, SECTION_DEAL_DEFAULTS, SECTION_DISCLOSURES,
        SECTION_EEP_HISTORY, SECTION_ENQUIRIES, SECTION_ENQUIRY_HISTORY, SECTION_FULFILMENTS,
        SECTION_LEDGER, SECTION_PAYMENTS, SECTION_QUOTE_HISTORY, SECTION_QUOTES, SECTION_STEPS,
    },
    clock, commitment_failure,
    deal::DealTerms,
    envelope::Response,
    fulfilment,
    method::{NoParams, Reply},
    paging, payment, progress, signing, step,
    transaction::{self, DealRole, QuotePayload, ReceiptHalf},
};

use super::{
    AGREEMENT_PROGRESS, AGREEMENTS, AS_LISTED, AgreementRow, CARDS, CardRow, DEAL_DEFAULTS,
    DISCLOSURES, EEP_HISTORY, ENQUIRIES, ENQUIRY_HISTORY, FULFILMENTS, LEDGER, PAYMENTS,
    QUOTE_HISTORY, QUOTES, RecordPointerRow, SCHEMA_VERSION, STEPS, ensure_collections,
    eventlog_ops, get_bytes, put_bytes, put_row,
};

#[derive(Debug, Serialize)]
pub struct TransactionImportOutput {
    pub imported: bool,
    /// Reservations of restored agreements that this node took again.
    pub reservations_restored: u32,
    /// Reservations it could not take again. The scheduling bundle must be
    /// imported first, and this one again.
    pub reservations_failed: Vec<reservations::ReservationFailure>,
    pub log_entries_made: u32,
}

/// Exports transaction data: requests, quotes, agreements, cards, and history.
pub(crate) async fn export<H: AppHost>(host: &H, _input: NoParams) -> Reply<Bundle> {
    let owner = match signing::owner_did(host).await {
        Ok(o) => o,
        Err(e) => return Err(Response::internal_error(e.to_string())),
    };
    let now = clock::now_secs();
    if let Err(e) = ensure_collections(host).await {
        return Err(Response::internal_error(e));
    }
    let mut sections = match backup::collect_sections(
        host,
        &[
            (SECTION_ENQUIRIES, ENQUIRIES),
            (SECTION_QUOTES, QUOTES),
            (SECTION_AGREEMENTS, AGREEMENTS),
            (SECTION_CARDS, CARDS),
            (SECTION_LEDGER, LEDGER),
            (SECTION_AGREEMENT_PROGRESS, AGREEMENT_PROGRESS),
            (SECTION_PAYMENTS, PAYMENTS),
            (SECTION_FULFILMENTS, FULFILMENTS),
            (SECTION_STEPS, STEPS),
            (SECTION_DISCLOSURES, DISCLOSURES),
            (SECTION_AS_LISTED, AS_LISTED),
            (SECTION_DEAL_DEFAULTS, DEAL_DEFAULTS),
        ],
    )
    .await
    {
        Ok(s) => s,
        Err(e) => return Err(Response::internal_error(e)),
    };
    for (section, collection) in [
        (SECTION_ENQUIRY_HISTORY, ENQUIRY_HISTORY),
        (SECTION_QUOTE_HISTORY, QUOTE_HISTORY),
        (SECTION_EEP_HISTORY, EEP_HISTORY),
    ] {
        match collect_history(host, collection).await {
            Ok(rows) => {
                sections.insert(section.to_string(), rows);
            }
            Err(e) => return Err(Response::internal_error(e)),
        }
    }
    backup::export_signed_bundle(host, owner, SCHEMA_VERSION, sections, now).await
}

pub(crate) async fn import<H: AppHost>(
    host: &H,
    input: ImportInput,
) -> Reply<TransactionImportOutput> {
    let bundle = input.bundle;
    let now = clock::now_secs();
    let owner = match signing::owner_did(host).await {
        Ok(o) => o,
        Err(e) => return Err(Response::internal_error(e.to_string())),
    };
    validate_bundle_header(&bundle, &owner, now)?;

    if let Err(e) = ensure_collections(host).await {
        return Err(Response::internal_error(e));
    }

    let validated_disclosures = disclosures::validate_disclosures_section(&bundle.sections, now)?;

    let req_rows = bundle.sections.get(SECTION_ENQUIRIES).cloned().unwrap_or_default();
    let quote_rows = bundle.sections.get(SECTION_QUOTES).cloned().unwrap_or_default();
    let req_hist_rows = bundle.sections.get(SECTION_ENQUIRY_HISTORY).cloned().unwrap_or_default();
    let quote_hist_rows = bundle.sections.get(SECTION_QUOTE_HISTORY).cloned().unwrap_or_default();
    let agr_rows = bundle.sections.get(SECTION_AGREEMENTS).cloned().unwrap_or_default();
    let card_rows = bundle.sections.get(SECTION_CARDS).cloned().unwrap_or_default();
    let defaults_rows = bundle.sections.get(SECTION_DEAL_DEFAULTS).cloned().unwrap_or_default();
    let validated_defaults = defaults::validate_defaults_section(&defaults_rows)?;

    let verified_requests = match verify_imported_enquiries(req_rows, &owner, now) {
        Ok(v) => v,
        Err(e) => return Err(e),
    };
    let (verified_quotes, mut quotes_by_record_id) =
        match verify_imported_quotes(quote_rows, &owner, now) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
    index_quote_history_rows(&quote_hist_rows, &mut quotes_by_record_id, now);
    let verified_agreements = match verify_imported_agreements(
        host,
        agr_rows,
        &quotes_by_record_id,
        &validated_disclosures.revealed_quotes,
        now,
    )
    .await
    {
        Ok(v) => v,
        Err(e) => return Err(e),
    };

    let agreements_map: HashMap<String, AgreementRow> =
        verified_agreements.iter().cloned().collect();
    let mut enquiries_by_record_id: HashMap<String, String> =
        verified_requests.iter().map(|(id, ptr)| (ptr.record_id.clone(), id.clone())).collect();
    index_enquiry_history_rows(&req_hist_rows, &mut enquiries_by_record_id, now);
    let validated_vertical = match sections::validate_vertical_sections(
        &bundle.sections,
        &agreements_map,
        &quotes_by_record_id,
        &enquiries_by_record_id,
        &validated_disclosures.by_record_id,
        now,
    ) {
        Ok(v) => v,
        Err(e) => return Err(e),
    };

    let mut imported_history: HashMap<String, (String, String)> = HashMap::new();
    import_negotiation_sections(
        host,
        &bundle.sections,
        verified_requests,
        verified_quotes,
        &verified_agreements,
        &mut imported_history,
        now,
    )
    .await?;

    sections::write_vertical_sections(host, validated_vertical, &mut imported_history).await?;

    disclosures::write_imported_disclosures(host, &validated_disclosures.rows).await?;

    write_imported_cards(
        host,
        card_rows,
        &imported_history,
        &validated_disclosures.by_record_id,
        now,
    )
    .await?;

    defaults::write_defaults_section(host, validated_defaults.as_ref()).await?;

    let restored = reservations::reserve_again(host, &verified_agreements, &owner, now).await;
    let log_entries_made = eventlog_ops::rebuild_at(host, now).await.map_or(0, |r| r.made);
    Ok(TransactionImportOutput {
        imported: true,
        reservations_restored: restored.restored,
        reservations_failed: restored.failed,
        log_entries_made,
    })
}

async fn import_negotiation_sections<H: AppHost>(
    host: &H,
    sections: &BTreeMap<String, Vec<Value>>,
    verified_requests: Vec<(String, RecordPointerRow)>,
    verified_quotes: Vec<(String, RecordPointerRow)>,
    verified_agreements: &[(String, AgreementRow)],
    imported_history: &mut HashMap<String, (String, String)>,
    now: u64,
) -> Result<(), Response> {
    let req_hist_rows = sections.get(SECTION_ENQUIRY_HISTORY).cloned().unwrap_or_default();
    let quote_hist_rows = sections.get(SECTION_QUOTE_HISTORY).cloned().unwrap_or_default();
    let eep_hist_rows = sections.get(SECTION_EEP_HISTORY).cloned().unwrap_or_default();

    import_history_section(host, ENQUIRY_HISTORY, "enquiry", req_hist_rows, imported_history, now)
        .await?;
    import_history_section(host, QUOTE_HISTORY, "quote", quote_hist_rows, imported_history, now)
        .await?;
    import_history_section(host, EEP_HISTORY, "eep", eep_hist_rows, imported_history, now).await?;
    write_imported_pointers(
        host,
        ENQUIRIES,
        ENQUIRY_HISTORY,
        "enquiry",
        verified_requests,
        imported_history,
    )
    .await?;
    write_imported_pointers(
        host,
        QUOTES,
        QUOTE_HISTORY,
        "quote",
        verified_quotes,
        imported_history,
    )
    .await?;
    write_imported_agreements(host, verified_agreements.to_vec(), imported_history).await?;
    Ok(())
}

/// A history collection's rows as section documents. History rows hold
/// the raw envelope text, not JSON, so they are wrapped as
/// `{ "envelope": .. }` rather than parsed.
async fn collect_history<H: AppHost>(host: &H, collection: &str) -> Result<Vec<Value>, String> {
    paging::filter_map(host, collection, None, |row| {
        let env_str = String::from_utf8_lossy(&row.payload).into_owned();
        Some(json!({ "id": row.id, "payload": { "envelope": env_str } }))
    })
    .await
}

pub(crate) async fn import_history_section<H: AppHost>(
    host: &H,
    collection: &str,
    kind: &str,
    rows: Vec<Value>,
    imported_history: &mut HashMap<String, (String, String)>,
    now: u64,
) -> Result<(), Response> {
    for r in rows {
        let row_id = r.get("id").and_then(Value::as_str).unwrap_or("");
        let payload = r.get("payload").cloned().unwrap_or(Value::Null);
        let env_str = match payload.get("envelope").and_then(Value::as_str) {
            Some(s) => s,
            None => {
                return Err(Response::invalid_params(format!(
                    "{kind}_history '{row_id}': missing envelope"
                )));
            }
        };

        let (verified, reason, rec_id) = match kind {
            "enquiry" => {
                let v = transaction::verify_enquiry(env_str, now);
                (v.verified, v.reason, v.record_id)
            }
            "quote" => {
                let v = transaction::verify_quote(env_str, now);
                (v.verified, v.reason, v.record_id)
            }
            "eep" => {
                let v = syneroym_roym_core::record::verify_json(
                    env_str,
                    &syneroym_roym_core::record::VerifyOptions::new(now).allowing_expired(),
                );
                match v {
                    Ok(record) => {
                        let ok = record.record_type == syneroym_roym_core::record::RECORD_EEP
                            && record.version == syneroym_roym_core::eep::EEP_VERSION
                            && syneroym_roym_core::eep::parse_payload(&record.payload)
                                .and_then(|p| syneroym_roym_core::eep::check_payload(&p, &record))
                                .is_ok();
                        (ok, None, Some(record.record_id))
                    }
                    Err(e) => (false, Some(e.to_string()), None),
                }
            }
            _ => (false, Some("unknown kind".to_string()), None),
        };

        if !verified {
            return Err(Response::invalid_params(format!(
                "{kind}_history '{row_id}' does not verify: {}",
                reason.as_deref().unwrap_or("unknown")
            )));
        }
        if rec_id.as_deref() != Some(row_id) {
            return Err(Response::invalid_params(format!(
                "{kind}_history id '{row_id}' does not match envelope record_id '{:?}'",
                rec_id
            )));
        }

        if let Err(e) = put_bytes(host, collection, row_id, env_str.as_bytes()).await {
            return Err(Response::internal_error(e));
        }
        imported_history.insert(row_id.to_string(), (kind.to_string(), env_str.to_string()));
    }
    Ok(())
}

/// Verifies each bundled enquiry row's signed envelope and refreshes its
/// pointer fields from the verified payload.
fn verify_imported_enquiries(
    req_rows: Vec<Value>,
    owner: &str,
    now: u64,
) -> Result<Vec<(String, RecordPointerRow)>, Response> {
    let mut verified_requests = Vec::new();
    for r in req_rows {
        let id = r.get("id").and_then(Value::as_str).unwrap_or("");
        let payload = r.get("payload").cloned().unwrap_or(Value::Null);
        let mut row: RecordPointerRow = match serde_json::from_value(payload) {
            Ok(row) => row,
            Err(e) => {
                return Err(Response::invalid_params(format!("enquiry '{id}': invalid row: {e}")));
            }
        };
        let v = transaction::verify_enquiry(&row.envelope, now);
        if !v.verified {
            return Err(Response::invalid_params(format!(
                "enquiry '{id}' envelope does not verify: {}",
                v.reason.as_deref().unwrap_or("unknown")
            )));
        }
        let p = match v.payload.as_ref() {
            Some(p) => p,
            None => {
                return Err(Response::invalid_params(format!(
                    "enquiry '{id}' has missing payload"
                )));
            }
        };
        if id != p.enquiry_id {
            return Err(Response::invalid_params(format!(
                "enquiry '{id}' declared id does not match payload enquiry_id '{}'",
                p.enquiry_id
            )));
        }
        let verified_record_id = match v.record_id.as_deref() {
            Some(rid) => rid,
            None => {
                return Err(Response::invalid_params(format!("enquiry '{id}' has no record_id")));
            }
        };
        row.record_id = verified_record_id.to_string();
        row.id = p.enquiry_id.clone();
        row.conversation = p.conversation.clone();
        row.sequence = p.sequence;
        row.issuer = v.issuer.clone().unwrap_or_default();
        row.mine = v.issuer.as_deref() == Some(owner);
        row.issued_at_secs = v.issued_at_secs.unwrap_or(row.issued_at_secs);
        verified_requests.push((p.enquiry_id.clone(), row));
    }
    Ok(verified_requests)
}

/// A verified quote's issuer DID, payload, and signer DID, indexed by its
/// record id.
#[derive(Debug, Clone)]
pub(crate) struct ImportedQuote {
    pub(crate) quote_author_did: String,
    pub(crate) payload: QuotePayload,
}

pub(crate) type QuotesByRecordId = HashMap<String, ImportedQuote>;

/// Verifies each bundled quote row's signed envelope, refreshes its pointer
/// fields, and indexes it by record id for agreement-row cross-checks.
fn verify_imported_quotes(
    quote_rows: Vec<Value>,
    owner: &str,
    now: u64,
) -> Result<(Vec<(String, RecordPointerRow)>, QuotesByRecordId), Response> {
    let mut verified_quotes = Vec::new();
    let mut quotes_by_record_id: QuotesByRecordId = HashMap::new();
    for r in quote_rows {
        let id = r.get("id").and_then(Value::as_str).unwrap_or("");
        let payload = r.get("payload").cloned().unwrap_or(Value::Null);
        let mut row: RecordPointerRow = match serde_json::from_value(payload) {
            Ok(row) => row,
            Err(e) => {
                return Err(Response::invalid_params(format!("quote '{id}': invalid row: {e}")));
            }
        };
        let v = transaction::verify_quote(&row.envelope, now);
        if !v.verified {
            return Err(Response::invalid_params(format!(
                "quote '{id}' envelope does not verify: {}",
                v.reason.as_deref().unwrap_or("unknown")
            )));
        }
        let p = match v.payload.as_ref() {
            Some(p) => p,
            None => {
                return Err(Response::invalid_params(format!("quote '{id}' has missing payload")));
            }
        };
        if id != p.quote_id {
            return Err(Response::invalid_params(format!(
                "quote '{id}' declared id does not match payload quote_id '{}'",
                p.quote_id
            )));
        }
        let verified_record_id = match v.record_id.as_deref() {
            Some(rid) => rid,
            None => return Err(Response::invalid_params(format!("quote '{id}' has no record_id"))),
        };
        row.record_id = verified_record_id.to_string();
        row.id = p.quote_id.clone();
        row.conversation = p.conversation.clone();
        row.sequence = p.sequence;
        row.issuer = v.issuer.clone().unwrap_or_default();
        row.mine = v.issuer.as_deref() == Some(owner);
        row.issued_at_secs = v.issued_at_secs.unwrap_or(row.issued_at_secs);
        let request_record_id = match &p.answers {
            transaction::Answers::Enquiry { record_id } => Some(record_id.clone()),
            transaction::Answers::Want { .. } => None,
        };
        row.request_record_id = request_record_id;
        row.counterparty_did = Some(p.counterparty_did.clone());

        quotes_by_record_id.insert(
            verified_record_id.to_string(),
            ImportedQuote { quote_author_did: row.issuer.clone(), payload: p.clone() },
        );
        verified_quotes.push((p.quote_id.clone(), row));
    }
    Ok((verified_quotes, quotes_by_record_id))
}

fn index_quote_history_rows(
    quote_hist_rows: &[Value],
    quotes_by_record_id: &mut QuotesByRecordId,
    now: u64,
) {
    for r in quote_hist_rows {
        let row_id = r.get("id").and_then(Value::as_str).unwrap_or("");
        if row_id.is_empty() || quotes_by_record_id.contains_key(row_id) {
            continue;
        }
        let payload = r.get("payload");
        let env_str = match payload.and_then(|p| p.get("envelope")).and_then(Value::as_str) {
            Some(s) => s,
            None => continue,
        };
        let v = transaction::verify_quote(env_str, now);
        if v.verified
            && let Some(p) = v.payload
            && let Some(issuer) = v.issuer
        {
            quotes_by_record_id
                .insert(row_id.to_string(), ImportedQuote { quote_author_did: issuer, payload: p });
        }
    }
}

fn index_enquiry_history_rows(
    enq_hist_rows: &[Value],
    enquiries_by_record_id: &mut HashMap<String, String>,
    now: u64,
) {
    for r in enq_hist_rows {
        let row_id = r.get("id").and_then(Value::as_str).unwrap_or("");
        if row_id.is_empty() || enquiries_by_record_id.contains_key(row_id) {
            continue;
        }
        let payload = r.get("payload");
        let env_str = match payload.and_then(|p| p.get("envelope")).and_then(Value::as_str) {
            Some(s) => s,
            None => continue,
        };
        let v = transaction::verify_enquiry(env_str, now);
        if v.verified
            && let Some(p) = v.payload
        {
            enquiries_by_record_id.insert(row_id.to_string(), p.enquiry_id);
        }
    }
}

/// Resolves the quote an agreement row's `quote_record_id` answers, first
/// from the bundle's own quotes section and otherwise from this node's
/// quote history.
async fn resolve_quote_for_agreement<H: AppHost>(
    host: &H,
    id: &str,
    quote_record_id: &str,
    quotes_by_record_id: &QuotesByRecordId,
    now: u64,
) -> Result<(String, QuotePayload), Response> {
    if let Some(entry) = quotes_by_record_id.get(quote_record_id) {
        return Ok((entry.quote_author_did.clone(), entry.payload.clone()));
    }
    let bytes = match get_bytes(host, QUOTE_HISTORY, quote_record_id).await {
        Ok(Some(b)) => b,
        _ => {
            return Err(Response::invalid_params(format!(
                "agreement '{id}' references quote '{quote_record_id}' not present in bundle or \
                 node"
            )));
        }
    };
    let q_str = match String::from_utf8(bytes) {
        Ok(s) => s,
        Err(_) => {
            return Err(Response::invalid_params(format!(
                "agreement '{id}': quote in history is invalid utf8"
            )));
        }
    };
    let qv = transaction::verify_quote(&q_str, now);
    if !qv.verified {
        return Err(Response::invalid_params(format!(
            "agreement '{id}': quote in history does not verify"
        )));
    }
    match (qv.issuer, qv.payload) {
        (Some(iss), Some(qp)) => Ok((iss, qp)),
        _ => Err(Response::invalid_params(format!(
            "agreement '{id}': quote in history has missing issuer or payload"
        ))),
    }
}

/// The quote an imported agreement row's receipt halves must agree with.
struct QuoteContext<'a> {
    row_quote_record_id: &'a str,
    payload: &'a QuotePayload,
    quote_author_did: &'a str,
}

/// Verifies one half (counterparty or quote author) of an imported agreement
/// receipt against the quote it attests, and refreshes its issuer/timestamp.
fn verify_receipt_half(
    half: &mut ReceiptHalf,
    id: &str,
    label: &str,
    expected_role: DealRole,
    quote: &QuoteContext<'_>,
    now: u64,
) -> Result<(), Response> {
    let v = transaction::verify_agreement_receipt(&half.envelope, now);
    if !v.verified {
        return Err(Response::invalid_params(format!(
            "agreement '{id}' {label} receipt does not verify: {}",
            v.reason.as_deref().unwrap_or("unknown")
        )));
    }
    let receipt_payload = match v.payload.as_ref() {
        Some(p) => p,
        None => {
            return Err(Response::invalid_params(format!(
                "agreement '{id}' {label} receipt missing payload"
            )));
        }
    };
    if receipt_payload.role != expected_role {
        return Err(Response::invalid_params(format!(
            "agreement '{id}' {label} receipt has role {}",
            receipt_payload.role.as_str()
        )));
    }
    if receipt_payload.quote_record_id != quote.row_quote_record_id {
        return Err(Response::invalid_params(format!(
            "agreement '{id}' {label} receipt names different quote_record_id '{}'",
            receipt_payload.quote_record_id
        )));
    }
    if receipt_payload.counterparty_did != quote.payload.counterparty_did
        || receipt_payload.quote_author_did != quote.quote_author_did
    {
        return Err(Response::invalid_params(format!(
            "agreement '{id}' {label} receipt names wrong parties"
        )));
    }
    if receipt_payload.terms != quote.payload.terms {
        return Err(Response::invalid_params(format!(
            "agreement '{id}' {label} receipt terms differ from quote"
        )));
    }
    let issued_at = v.issued_at_secs.unwrap_or(0);
    if issued_at >= quote.payload.terms.quote_expires_at_secs {
        return Err(Response::invalid_params(format!(
            "agreement '{id}' {label} receipt accepted after quote expired"
        )));
    }
    let expected_issuer = match expected_role {
        DealRole::Counterparty => &receipt_payload.counterparty_did,
        DealRole::QuoteAuthor => &receipt_payload.quote_author_did,
    };
    if v.issuer.as_deref() != Some(expected_issuer.as_str()) {
        return Err(Response::invalid_params(format!(
            "agreement '{id}' {label} receipt issuer does not match {label}_did"
        )));
    }
    let rec_id = v.record_id.as_deref().unwrap_or_default();
    if half.record_id != rec_id {
        return Err(Response::invalid_params(format!(
            "agreement '{id}' {label} receipt record_id mismatch"
        )));
    }
    half.issuer = expected_issuer.clone();
    half.issued_at_secs = issued_at;
    Ok(())
}

/// Verifies each bundled agreement row: its own shape, the quote it
/// answers, and whichever of the counterparty/quote author receipt halves it
/// holds.
async fn verify_imported_agreements<H: AppHost>(
    host: &H,
    agr_rows: Vec<Value>,
    quotes_by_record_id: &QuotesByRecordId,
    revealed_quotes: &HashMap<String, DealTerms>,
    now: u64,
) -> Result<Vec<(String, AgreementRow)>, Response> {
    let mut verified_agreements = Vec::new();
    for r in agr_rows {
        let id = r.get("id").and_then(Value::as_str).unwrap_or("");
        let payload = r.get("payload").cloned().unwrap_or(Value::Null);
        let mut row: AgreementRow = match serde_json::from_value(payload) {
            Ok(row) => row,
            Err(e) => {
                return Err(Response::invalid_params(format!(
                    "agreement '{id}': invalid row: {e}"
                )));
            }
        };
        if id != row.quote_record_id {
            return Err(Response::invalid_params(format!(
                "agreement '{id}' declared id does not match quote_record_id '{}'",
                row.quote_record_id
            )));
        }
        if row.counterparty.is_none() && row.quote_author.is_none() {
            return Err(Response::invalid_params(format!(
                "agreement '{id}' has neither counterparty nor quote author receipt"
            )));
        }

        let (quote_author_did, quote_payload) =
            resolve_quote_for_agreement(host, id, &row.quote_record_id, quotes_by_record_id, now)
                .await?;
        let quote_ctx = QuoteContext {
            row_quote_record_id: &row.quote_record_id,
            payload: &quote_payload,
            quote_author_did: &quote_author_did,
        };

        if let Some(ref mut c) = row.counterparty {
            verify_receipt_half(c, id, "counterparty", DealRole::Counterparty, &quote_ctx, now)?;
        }
        if let Some(ref mut p) = row.quote_author {
            verify_receipt_half(p, id, "quote_author", DealRole::QuoteAuthor, &quote_ctx, now)?;
        }

        let revealed = match revealed_quotes.get(&row.quote_record_id) {
            Some(t) => t,
            None => {
                return Err(Response::invalid_params(format!(
                    "agreement '{id}': quote disclosures missing"
                )));
            }
        };

        if &row.terms != revealed {
            return Err(Response::invalid_params(format!(
                "agreement '{id}': agreement terms differ from quote"
            )));
        }

        row.counterparty_did = quote_payload.counterparty_did.clone();
        row.quote_author_did = quote_author_did;
        row.terms = revealed.clone();

        verified_agreements.push((row.quote_record_id.clone(), row));
    }
    Ok(verified_agreements)
}

/// Writes a verified pointer row's envelope into `history_collection` and
/// its pointer into `collection`, and indexes it under `kind` for the
/// card-verification pass.
async fn write_imported_pointers<H: AppHost>(
    host: &H,
    collection: &str,
    history_collection: &str,
    kind: &str,
    verified_rows: Vec<(String, RecordPointerRow)>,
    imported_history: &mut HashMap<String, (String, String)>,
) -> Result<(), Response> {
    for (id, row) in verified_rows {
        imported_history.insert(row.record_id.clone(), (kind.to_string(), row.envelope.clone()));
        if let Err(e) =
            put_bytes(host, history_collection, &row.record_id, row.envelope.as_bytes()).await
        {
            return Err(Response::internal_error(e));
        }
        if let Err(e) = put_row(host, collection, &id, &row).await {
            return Err(Response::internal_error(e));
        }
    }
    Ok(())
}

async fn write_imported_agreements<H: AppHost>(
    host: &H,
    verified_agreements: Vec<(String, AgreementRow)>,
    imported_history: &mut HashMap<String, (String, String)>,
) -> Result<(), Response> {
    for (id, row) in verified_agreements {
        if let Some(ref c) = row.counterparty {
            imported_history
                .insert(c.record_id.clone(), ("agreement-receipt".to_string(), c.envelope.clone()));
        }
        if let Some(ref p) = row.quote_author {
            imported_history
                .insert(p.record_id.clone(), ("agreement-receipt".to_string(), p.envelope.clone()));
        }
        if let Err(e) = put_row(host, AGREEMENTS, &id, &row).await {
            return Err(Response::internal_error(e));
        }
    }
    Ok(())
}

pub(crate) async fn write_imported_cards<H: AppHost>(
    host: &H,
    card_rows: Vec<Value>,
    imported_history: &HashMap<String, (String, String)>,
    disclosures_map: &HashMap<String, Vec<String>>,
    now: u64,
) -> Result<(), Response> {
    for r in card_rows {
        let id = r.get("id").and_then(Value::as_str).unwrap_or("");
        let payload = r.get("payload").cloned().unwrap_or(Value::Null);
        let mut row: CardRow = match serde_json::from_value(payload) {
            Ok(row) => row,
            Err(e) => {
                return Err(Response::invalid_params(format!("card '{id}': invalid row: {e}")));
            }
        };
        if let Some(ref rec_id) = row.record_id {
            if let Some((kind, env)) = imported_history.get(rec_id) {
                let is_verified = match kind.as_str() {
                    "enquiry" => transaction::verify_enquiry(env, now).verified,
                    "quote" => transaction::verify_quote(env, now).verified,
                    "agreement-receipt" => transaction::verify_agreement_receipt(env, now).verified,
                    "agreement-progress" => progress::verify_agreement_progress(env, now).verified,
                    "payment-request" => payment::verify_payment_request(env, now).verified,
                    "payment-acknowledgement" => {
                        payment::verify_payment_acknowledgement(env, now).verified
                    }
                    "fulfilment-receipt" => {
                        fulfilment::verify_fulfilment_receipt(env, now).verified
                    }
                    "step" => step::verify_step(env, now).verified,
                    "deal-decline" => transaction::verify_deal_decline(env, now).verified,
                    "commitment-failure" => {
                        commitment_failure::verify_commitment_failure(env, now).verified
                    }
                    "eep" => syneroym_roym_core::record::verify_json(
                        env,
                        &syneroym_roym_core::record::VerifyOptions::new(now).allowing_expired(),
                    )
                    .is_ok(),
                    _ => false,
                };
                row.verified = is_verified;
                disclosures::rebuild_card_data(&mut row, kind, env, disclosures_map, now);
            } else {
                row.verified = false;
                if row.reason.is_none() {
                    row.reason =
                        Some("referenced record history not present in import".to_string());
                }
            }
        } else {
            row.verified = false;
        }
        if let Err(e) = put_row(host, CARDS, id, &row).await {
            return Err(Response::internal_error(e));
        }
    }
    Ok(())
}
