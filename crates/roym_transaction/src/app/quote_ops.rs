//! Quote record operations: set, get, list, history, decline, store.

pub mod demand;
pub mod home;
pub mod input;
pub(crate) mod issue;
#[cfg(test)]
mod tests;
pub mod want;

use std::cmp::Reverse;

pub use demand::QuoteDemandRef;
pub use input::{CommitmentInput, DealTermsInput, QuoteWantRef};
pub(crate) use issue::{IssueQuote, issue_quote};
use serde::{Deserialize, Serialize};
use syneroym_app_host::{
    AppHost, AppSigning,
    types::signing::{Principal, RecordDraft},
};
use syneroym_roym_core::{
    card::{MAILBOX_CARD_BODY_BYTES, card_body_upper_bound},
    clock,
    deal::{
        DealTerms,
        sd::{ConcealedTerms, reveal_terms_strict},
    },
    disclosure::{MAX_DETAILS_DISCLOSURE_BYTES, MAX_RECORD_DISCLOSURE_BYTES, Salt},
    eep::requests::PriceCheck,
    envelope::Response,
    method::{self, DisclosedVerdict, DisclosedVerifyInput, Reply},
    paging,
    progress::FormedAs,
    record::{Envelope, RECORD_QUOTE},
    transaction::{
        self, Answers, DealRole, EnquiryPayload, MAX_QUOTE_LIFETIME_SECS, MIN_QUOTE_LIFETIME_SECS,
        QUOTE_VERSION, QuotePayload, RecordVerdict,
    },
};

use self::demand::{
    DemandAnswerMeta, QuoteTarget, issuer_given_lines, load_verified_demand, notify_demand_answered,
};
use super::{
    ENQUIRY_HISTORY, ListInput, QUOTE_HISTORY, QUOTES, RecordPointerRow, SendState,
    conversation_mine_filter, count_mine, decline_ops, disclosures, eep_issue, ensure_collections,
    extension_rules, get_bytes, get_row, hooks, is_deal_ended, put_bytes, put_row,
    resolve_principal_and_owner,
};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuoteSetInput {
    #[serde(alias = "request_record_id", default)]
    pub enquiry_record_id: Option<String>,
    #[serde(default)]
    pub demand: Option<QuoteDemandRef>,
    #[serde(default)]
    pub want: Option<QuoteWantRef>,
    #[serde(default)]
    pub quote_id: Option<String>,
    pub expires_in_secs: u64,
    pub terms: DealTermsInput,
}

#[derive(Debug, Serialize)]
pub struct QuoteSetOutput {
    pub quote_id: String,
    pub record_id: String,
    pub version_count: u64,
    pub expires_at_secs: u64,
    pub message_id: String,
    pub state: SendState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub send_error: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuoteMeasureInput {
    pub terms: DealTermsInput,
}

#[derive(Debug, Serialize)]
pub struct DetailMeasure {
    pub commitment_id: String,
    pub bytes: u64,
    pub limit: u64,
}

#[derive(Debug, Serialize)]
pub struct QuoteMeasureOutput {
    pub bytes: u64,
    pub limit: u64,
    pub details: Vec<DetailMeasure>,
    pub fits: bool,
    pub card_bytes: u64,
    pub mailbox_fits: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuoteKeyInput {
    pub quote_id: String,
}

#[derive(Debug, Serialize)]
pub struct QuoteView {
    pub envelope: String,
    pub record_id: String,
    pub quote_id: String,
    pub conversation: String,
    pub mine: bool,
    pub updated_at_secs: u64,
    pub version_count: u64,
    pub request_record_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub want_intent_id: Option<String>,
    pub counterparty_did: Option<String>,
    pub declined_at_secs: Option<u64>,
    pub decline_note: Option<String>,
    pub terms: DealTerms,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price_check: Option<PriceCheck>,
}

#[derive(Debug, Serialize)]
pub struct QuoteListItem {
    pub envelope: String,
    pub record_id: String,
    pub quote_id: String,
    pub conversation: String,
    pub mine: bool,
    pub updated_at_secs: u64,
    pub version_count: u64,
    pub request_record_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub want_intent_id: Option<String>,
    pub counterparty_did: Option<String>,
    pub terms: DealTerms,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price_check: Option<PriceCheck>,
}

#[derive(Debug, Serialize)]
pub struct QuoteListOutput {
    pub quotes: Vec<QuoteListItem>,
}

#[derive(Debug, Serialize)]
pub struct QuoteVersionItem {
    pub record_id: String,
    pub terms: DealTerms,
}

#[derive(Debug, Serialize)]
pub struct QuoteHistoryOutput {
    pub history: Vec<String>,
    pub versions: Vec<QuoteVersionItem>,
}

pub(crate) async fn prepare_terms<H: AppHost>(
    host: &H,
    input: &DealTermsInput,
    expires_at_secs: u64,
) -> Result<DealTerms, Response> {
    let mut terms_input = input.clone();
    let intent_id = terms_input.intent_id.clone();
    for c in &mut terms_input.commitments {
        if c.giver == DealRole::QuoteAuthor && hooks::has_prepare_hook(c.extension.as_ref()) {
            c.window = Some(hooks::prepare(host, c, intent_id.as_deref()).await?);
        }
    }
    Ok(terms_input.into_deal_terms(expires_at_secs))
}

pub(crate) async fn set_at<H: AppHost>(
    host: &H,
    mut input: QuoteSetInput,
    now: u64,
) -> Reply<QuoteSetOutput> {
    let (principal, owner) = resolve_principal_and_owner(host, now).await?;

    if !(MIN_QUOTE_LIFETIME_SECS..=MAX_QUOTE_LIFETIME_SECS).contains(&input.expires_in_secs) {
        return Err(Response::invalid_params(format!(
            "expires_in_secs must be between {MIN_QUOTE_LIFETIME_SECS} and \
             {MAX_QUOTE_LIFETIME_SECS}"
        )));
    }

    ensure_collections(host).await.map_err(Response::internal_error)?;

    let target = resolve_quote_target(host, &input, now, &owner).await?;
    let conversation = target.conversation;
    let counterparty_did = target.counterparty_did;

    if matches!(target.answers, Answers::Enquiry { .. }) && input.terms.home_exchange.is_some() {
        return Err(Response::invalid_params(
            "this node sets home_exchange for a quote that answers an enquiry",
        )
        .with_data(serde_json::json!({ "code": "home-exchange-set-by-node" })));
    }

    let (sequence, supersedes, next_count) =
        resolve_quote_sequence(host, &input, &target.answers, &conversation, &owner, now).await?;

    let expires_at_secs = now + input.expires_in_secs;
    let quote_id = match input.quote_id.take() {
        Some(id) => id,
        None => match transaction::derive_quote_id(&conversation, &owner, sequence) {
            Ok(id) => id,
            Err(e) => return Err(Response::internal_error(e.to_string())),
        },
    };

    let mut terms = prepare_terms(host, &input.terms, expires_at_secs).await?;
    let mut warnings = Vec::new();
    match &target.answers {
        Answers::Enquiry { .. } => {
            terms.home_exchange = super::quote_ops::home::home_exchange_for(
                host,
                target.found_at.as_deref(),
                terms.intent_id.as_deref(),
                &mut warnings,
            )
            .await;
        }
        Answers::Demand { .. } => {
            terms.home_exchange = None;
        }
        Answers::Want { .. } => {}
    }
    Box::pin(eep_issue::require_eep_gates(
        host,
        &terms,
        DealRole::QuoteAuthor,
        &owner,
        &counterparty_did,
    ))
    .await?;
    let demand_meta = target.demand_record_id.as_ref().map(|_| DemandAnswerMeta {
        intent_id: terms.intent_id.clone(),
        currency: terms.currency.clone(),
        issuer_given: issuer_given_lines(&terms),
    });
    let out = issue_quote(
        host,
        IssueQuote {
            principal,
            owner: &owner,
            answers: target.answers,
            quote_id: &quote_id,
            conversation: &conversation,
            counterparty_did: &counterparty_did,
            terms,
            sequence,
            supersedes,
            next_count,
            formed_as: None,
            expires_at_secs,
            now,
        },
    )
    .await?;
    if let (Some(demand_id), Some(meta)) = (target.demand_record_id, demand_meta) {
        notify_demand_answered(host, &demand_id, &out.record_id, &owner, meta).await;
    }
    let mut out = out;
    out.warnings = warnings;
    Ok(out)
}

async fn resolve_quote_target<H: AppHost>(
    host: &H,
    input: &QuoteSetInput,
    now: u64,
    owner: &str,
) -> Result<QuoteTarget, Response> {
    match (&input.enquiry_record_id, &input.demand, &input.want) {
        (Some(eid), None, None) => {
            let (req_payload, counterparty_did) =
                load_verified_enquiry(host, eid, now, owner).await?;
            Ok(QuoteTarget {
                conversation: req_payload.conversation,
                counterparty_did,
                answers: Answers::Enquiry { record_id: eid.clone() },
                demand_record_id: None,
                found_at: req_payload.found_at,
            })
        }
        (None, Some(demand), None) => {
            load_verified_demand(host, &demand.record_id, input.quote_id.is_some(), owner).await
        }
        (None, None, Some(want)) => {
            want::load_verified_want(host, &want.envelope, now, owner).await
        }
        _ => Err(Response::invalid_params("answers-missing")
            .with_data(serde_json::json!({ "code": "answers-missing" }))),
    }
}

pub(crate) async fn measure_at<H: AppHost>(
    host: &H,
    input: QuoteMeasureInput,
    now: u64,
) -> Reply<QuoteMeasureOutput> {
    let (principal, _owner) = resolve_principal_and_owner(host, now).await?;
    let terms = prepare_terms(host, &input.terms, now + MAX_QUOTE_LIFETIME_SECS).await?;

    let size = terms.disclosure_size().map_err(|e| {
        Response::invalid_params(e.to_string()).with_data(serde_json::json!({ "code": e.code() }))
    })?;

    let details: Vec<DetailMeasure> = size
        .details
        .into_iter()
        .map(|(id, bytes)| DetailMeasure {
            commitment_id: id,
            bytes: bytes as u64,
            limit: MAX_DETAILS_DISCLOSURE_BYTES as u64,
        })
        .collect();

    let fits = size.total_bytes <= MAX_RECORD_DISCLOSURE_BYTES
        && details.iter().all(|d| d.bytes <= d.limit);

    let mut zero_salts = (0..).map(|_| Salt::from_bytes([0u8; 16]));
    let concealed = terms.conceal_unbounded(&mut zero_salts).map_err(|e| {
        Response::invalid_params(e.to_string()).with_data(serde_json::json!({ "code": e.code() }))
    })?;

    let payload = QuotePayload {
        quote_id: "quo_0000000000000000000000000000000000000000000000000000".to_string(),
        conversation: "conv:0000000000000000000000000000000000000000000000000000000000000000"
            .to_string(),
        sequence: 1,
        answers: Answers::Enquiry {
            record_id: "rec_0000000000000000000000000000000000000000000000000000".to_string(),
        },
        counterparty_did: "did:key:z0000000000000000000000000000000000000000000000000000000"
            .to_string(),
        terms: concealed.signed,
    };

    let payload_val = match serde_json::to_value(&payload) {
        Ok(v) => v,
        Err(e) => return Err(Response::internal_error(e.to_string())),
    };

    let cert_str = match &principal {
        Principal::Delegated(cert) => cert.as_str(),
        Principal::Service => "",
    };

    let card_bytes =
        card_body_upper_bound(RECORD_QUOTE, &payload_val, &concealed.disclosures, cert_str) as u64;
    let mailbox_fits = card_bytes <= MAILBOX_CARD_BODY_BYTES as u64;

    Ok(QuoteMeasureOutput {
        bytes: size.total_bytes as u64,
        limit: MAX_RECORD_DISCLOSURE_BYTES as u64,
        details,
        fits,
        card_bytes,
        mailbox_fits,
    })
}

pub(crate) async fn measure<H: AppHost>(
    host: &H,
    input: QuoteMeasureInput,
) -> Reply<QuoteMeasureOutput> {
    measure_at(host, input, clock::now_secs()).await
}

pub(crate) async fn set<H: AppHost>(host: &H, input: QuoteSetInput) -> Reply<QuoteSetOutput> {
    set_at(host, input, clock::now_secs()).await
}

/// Fetches and verifies the enquiry this quote answers, and checks the
/// caller is not the same party that made the enquiry.
async fn load_verified_enquiry<H: AppHost>(
    host: &H,
    enquiry_record_id: &str,
    now: u64,
    owner: &str,
) -> Result<(EnquiryPayload, String), Response> {
    let req_envelope_bytes = match get_bytes(host, ENQUIRY_HISTORY, enquiry_record_id).await {
        Ok(Some(b)) => b,
        Ok(None) => return Err(Response::invalid_params("no such enquiry")),
        Err(e) => return Err(Response::internal_error(e)),
    };

    let req_envelope_str = match String::from_utf8(req_envelope_bytes) {
        Ok(s) => s,
        Err(e) => return Err(Response::internal_error(e.to_string())),
    };

    let req_verdict = transaction::verify_enquiry(&req_envelope_str, now);
    if !req_verdict.verified {
        return Err(Response::invalid_params(format!(
            "the enquiry this quote answers does not verify: {}",
            req_verdict.reason.as_deref().unwrap_or("unknown")
        )));
    }
    let req_payload = match req_verdict.payload {
        Some(p) => p,
        None => return Err(Response::internal_error("missing enquiry payload")),
    };
    let counterparty_did = match req_verdict.issuer {
        Some(i) => i,
        None => return Err(Response::internal_error("missing enquiry issuer")),
    };
    if counterparty_did == owner {
        return Err(Response::invalid_params(
            "an enquiry cannot be quoted by the person who made it",
        ));
    }
    Ok((req_payload, counterparty_did))
}

/// Works out this quote's sequence number and, when it revises an earlier
/// quote, which record it supersedes.
async fn resolve_quote_sequence<H: AppHost>(
    host: &H,
    params: &QuoteSetInput,
    new_answers: &Answers,
    conversation: &str,
    owner: &str,
    now: u64,
) -> Result<(u32, Option<String>, u64), Response> {
    if let Some(ref id) = params.quote_id {
        let prior: RecordPointerRow = match get_row(host, QUOTES, id).await {
            Ok(Some(p)) => p,
            Ok(None) => return Err(Response::invalid_params("no such quote")),
            Err(e) => return Err(Response::internal_error(e)),
        };
        if !prior.mine {
            return Err(Response::invalid_params("this quote is not yours to revise"));
        }
        if prior.conversation != conversation {
            return Err(Response::invalid_params("quote belongs to another conversation"));
        }
        let prior_answers = pointer_answers(&prior).ok_or_else(|| {
            Response::invalid_params("the prior quote version does not read back")
        })?;
        if !prior_answers.same_request(new_answers) {
            return Err(Response::invalid_params(
                "a new version of a quote answers the same request",
            ));
        }

        if decline_ops::has_unrefused_counterparty_half(host, id)
            .await
            .map_err(Response::internal_error)?
        {
            return Err(Response::invalid_params("quote-already-accepted")
                .with_data(serde_json::json!("quote-already-accepted")));
        }

        if is_deal_ended(host, id, None, now).await.map_err(Response::internal_error)? {
            return Err(
                Response::invalid_params("quote-ended").with_data(serde_json::json!("quote-ended"))
            );
        }

        Ok((prior.sequence, Some(prior.record_id), prior.version_count + 1))
    } else {
        let count = match count_mine(host, QUOTES, conversation, owner).await {
            Ok(c) => c,
            Err(e) => return Err(Response::internal_error(e)),
        };
        Ok((count + 1, None, 1))
    }
}

/// A freshly signed quote envelope, plus the identifiers callers need to
/// reference it: kept as a struct rather than a `(String, String)` tuple so
/// the two values can't be swapped at a call site.
struct SignedQuote {
    record_id: String,
    envelope_json: String,
}

async fn validate_and_conceal_terms<H: AppHost>(
    host: &H,
    terms: &DealTerms,
) -> Result<ConcealedTerms, Response> {
    if let Err(e) = terms.validate() {
        return Err(Response::invalid_params(e.to_string())
            .with_data(serde_json::json!({ "code": e.code() })));
    }
    extension_rules::require_known_extensions(terms)?;
    let salts = disclosures::fresh_salts(host, terms.hidden_field_count() as u32).await?;
    let mut salts_iter = salts.into_iter();
    terms.conceal(&mut salts_iter).map_err(|e| {
        Response::invalid_params(e.to_string()).with_data(serde_json::json!({ "code": e.code() }))
    })
}

struct QuoteSigningInput<'a> {
    principal: Principal,
    owner: &'a str,
    expires_at_secs: u64,
    supersedes: Option<String>,
    disclosures: &'a [String],
    now: u64,
}

/// Serializes and signs `payload`, checks the host signed it under the
/// issuer this service asked for, and stores the envelope by its record id.
async fn sign_and_store_quote<H: AppHost>(
    host: &H,
    payload: &QuotePayload,
    input: QuoteSigningInput<'_>,
) -> Result<SignedQuote, Response> {
    let payload_str = match serde_json::to_string(payload) {
        Ok(s) => s,
        Err(e) => return Err(Response::internal_error(e.to_string())),
    };

    let draft = RecordDraft {
        version: QUOTE_VERSION,
        record_type: RECORD_QUOTE.to_string(),
        subject: payload.quote_id.clone(),
        payload: payload_str,
        expires_at_secs: Some(input.expires_at_secs),
        supersedes: input.supersedes,
    };

    let envelope_json = match AppSigning::sign_record(host, draft, input.principal).await {
        Ok(json) => json,
        Err(e) => return Err(Response::internal_error(e.to_string())),
    };

    let envelope = match Envelope::from_json(&envelope_json) {
        Ok(env) => env,
        Err(e) => return Err(Response::internal_error(e.to_string())),
    };

    if envelope.issuer != input.owner {
        return Err(Response::internal_error(
            "the host signed under an issuer this service did not ask for",
        ));
    }

    let record_id = match envelope.record_id() {
        Ok(id) => id,
        Err(e) => return Err(Response::internal_error(e.to_string())),
    };

    if let Err(e) =
        disclosures::store(host, &record_id, RECORD_QUOTE, input.disclosures, input.now).await
    {
        return Err(Response::internal_error(e));
    }

    if let Err(e) = put_bytes(host, QUOTE_HISTORY, &record_id, envelope_json.as_bytes()).await {
        return Err(Response::internal_error(e));
    }

    Ok(SignedQuote { record_id, envelope_json })
}

fn pointer_request_ids(answers: &Answers) -> (Option<String>, Option<String>) {
    match answers {
        Answers::Enquiry { record_id } | Answers::Demand { record_id } => {
            (Some(record_id.clone()), None)
        }
        Answers::Want { intent_id, .. } => (None, Some(intent_id.clone())),
    }
}

fn pointer_answers(pointer: &RecordPointerRow) -> Option<Answers> {
    let env = Envelope::from_json(&pointer.envelope).ok()?;
    let payload: QuotePayload = serde_json::from_value(env.payload).ok()?;
    Some(payload.answers)
}

/// Builds the pointer row this node keeps to find the quote again, deriving
/// the identity fields from `payload` so they can't drift from the record
/// that was actually signed.
fn build_quote_pointer(
    payload: &QuotePayload,
    signed: &SignedQuote,
    owner: &str,
    next_count: u64,
    now: u64,
    formed_as: Option<FormedAs>,
) -> RecordPointerRow {
    let (request_record_id, want_intent_id) = pointer_request_ids(&payload.answers);
    RecordPointerRow {
        formed_as,
        envelope: signed.envelope_json.clone(),
        record_id: signed.record_id.clone(),
        id: payload.quote_id.clone(),
        conversation: payload.conversation.clone(),
        sequence: payload.sequence,
        issuer: owner.to_string(),
        mine: true,
        updated_at_secs: now,
        version_count: next_count,
        issued_at_secs: now,
        request_record_id,
        want_intent_id,
        counterparty_did: Some(payload.counterparty_did.clone()),
        declined_at_secs: None,
        decline_note: None,
        price_check: None,
    }
}

async fn reveal_pointer_terms<H: AppHost>(
    host: &H,
    record_id: &str,
    envelope_str: &str,
) -> Result<DealTerms, String> {
    let env = Envelope::from_json(envelope_str).map_err(|e| e.to_string())?;
    let payload: QuotePayload = serde_json::from_value(env.payload).map_err(|e| e.to_string())?;
    let disc = disclosures::load(host, record_id)
        .await?
        .ok_or_else(|| "disclosures missing".to_string())?;
    reveal_terms_strict(&payload.terms, &disc).map_err(|e| e.to_string())
}

pub(crate) async fn get<H: AppHost>(host: &H, input: QuoteKeyInput) -> Reply<Option<QuoteView>> {
    ensure_collections(host).await.map_err(Response::internal_error)?;
    let pointer: Option<RecordPointerRow> = match get_row(host, QUOTES, &input.quote_id).await {
        Ok(p) => p,
        Err(e) => return Err(Response::internal_error(e)),
    };
    let pointer = match pointer {
        Some(p) => p,
        None => return Ok(None),
    };
    let terms = reveal_pointer_terms(host, &pointer.record_id, &pointer.envelope)
        .await
        .map_err(Response::internal_error)?;

    Ok(Some(QuoteView {
        envelope: pointer.envelope,
        record_id: pointer.record_id,
        quote_id: pointer.id,
        conversation: pointer.conversation,
        mine: pointer.mine,
        updated_at_secs: pointer.updated_at_secs,
        version_count: pointer.version_count,
        request_record_id: pointer.request_record_id,
        want_intent_id: pointer.want_intent_id,
        counterparty_did: pointer.counterparty_did,
        declined_at_secs: pointer.declined_at_secs,
        decline_note: pointer.decline_note,
        terms,
        price_check: pointer.price_check,
    }))
}

pub(crate) async fn list<H: AppHost>(host: &H, input: ListInput) -> Reply<QuoteListOutput> {
    ensure_collections(host).await.map_err(Response::internal_error)?;

    let filter = conversation_mine_filter(input.conversation.as_deref(), input.mine);
    let mut rows: Vec<RecordPointerRow> = match paging::query_all(host, QUOTES, filter).await {
        Ok(rows) => rows,
        Err(e) => return Err(Response::internal_error(e)),
    };
    rows.sort_by_key(|p| Reverse(p.updated_at_secs));
    let offset = usize::try_from(input.offset).unwrap_or(usize::MAX);
    let limit = usize::try_from(input.limit).unwrap_or(usize::MAX);
    let mut page: Vec<QuoteListItem> = Vec::with_capacity(limit.min(rows.len()));
    for p in rows.into_iter().skip(offset).take(limit) {
        let terms = reveal_pointer_terms(host, &p.record_id, &p.envelope)
            .await
            .map_err(Response::internal_error)?;
        page.push(QuoteListItem {
            envelope: p.envelope,
            record_id: p.record_id,
            quote_id: p.id,
            conversation: p.conversation,
            mine: p.mine,
            updated_at_secs: p.updated_at_secs,
            version_count: p.version_count,
            request_record_id: p.request_record_id,
            want_intent_id: p.want_intent_id,
            counterparty_did: p.counterparty_did,
            terms,
            price_check: p.price_check,
        });
    }
    Ok(QuoteListOutput { quotes: page })
}

pub(crate) async fn history<H: AppHost>(
    host: &H,
    input: QuoteKeyInput,
) -> Reply<QuoteHistoryOutput> {
    ensure_collections(host).await.map_err(Response::internal_error)?;
    let out = match paging::envelope_history(host, QUOTE_HISTORY, "quote_id", &input.quote_id).await
    {
        Ok(out) => out,
        Err(e) => return Err(Response::internal_error(e)),
    };
    let mut versions = Vec::with_capacity(out.len());
    for env_str in &out {
        if let Ok(env) = Envelope::from_json(env_str)
            && let Ok(rid) = env.record_id()
            && let Ok(terms) = reveal_pointer_terms(host, &rid, env_str).await
        {
            versions.push(QuoteVersionItem { record_id: rid, terms });
        }
    }
    Ok(QuoteHistoryOutput { history: out, versions })
}

pub(crate) async fn verify<H: AppHost>(
    _host: &H,
    input: DisclosedVerifyInput,
) -> Reply<DisclosedVerdict<QuotePayload>> {
    let now = clock::now_secs();
    let verdict = transaction::verify_quote(&input.envelope, now);
    Ok(method::verify_disclosed(verdict, &input.disclosures, |p, d| {
        method::reveal_disclosed_terms(&p.terms, d)
    }))
}

pub(crate) async fn store_received_quote<H: AppHost>(
    host: &H,
    envelope: &str,
    v: &RecordVerdict<QuotePayload>,
    payload: &QuotePayload,
    now: u64,
    owner: &str,
) -> Result<u64, String> {
    let record_id = v.record_id.as_deref().unwrap_or_default();
    let prior: Option<RecordPointerRow> = get_row(host, QUOTES, &payload.quote_id).await?;
    if let Some(existing) = &prior {
        let prior_answers = pointer_answers(existing)
            .ok_or_else(|| "the prior quote version does not read back".to_string())?;
        if !prior_answers.same_request(&payload.answers) {
            return Err("a new version of a quote answers the same request".to_string());
        }
    }
    let incoming_issued = v.issued_at_secs.unwrap_or(now);
    if let Some(existing) = &prior
        && existing.record_id != record_id
        && incoming_issued <= existing.issued_at_secs
        && v.supersedes.as_deref() != Some(existing.record_id.as_str())
    {
        return Err("a newer or equal version of this quote is already held here".to_string());
    }
    put_bytes(host, QUOTE_HISTORY, record_id, envelope.as_bytes()).await?;
    let (version_count, declined_at_secs, decline_note) = if let Some(existing) = &prior {
        let count = if existing.record_id == record_id {
            existing.version_count
        } else {
            existing.version_count + 1
        };
        (count, existing.declined_at_secs, existing.decline_note.clone())
    } else {
        (1, None, None)
    };
    let mine = !owner.is_empty() && v.issuer.as_deref() == Some(owner);
    let (request_record_id, want_intent_id) = pointer_request_ids(&payload.answers);
    let price_check = prior.as_ref().and_then(|e| e.price_check.clone());
    let pointer = RecordPointerRow {
        envelope: envelope.to_string(),
        formed_as: None,
        record_id: record_id.to_string(),
        id: payload.quote_id.clone(),
        conversation: payload.conversation.clone(),
        sequence: payload.sequence,
        issuer: v.issuer.clone().unwrap_or_default(),
        mine,
        updated_at_secs: now,
        version_count,
        issued_at_secs: incoming_issued,
        request_record_id,
        want_intent_id,
        counterparty_did: Some(payload.counterparty_did.clone()),
        declined_at_secs,
        decline_note,
        price_check,
    };
    put_row(host, QUOTES, &payload.quote_id, &pointer).await?;
    Ok(version_count)
}
