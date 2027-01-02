//! Quoting a demand: reading the issuer's demand row and answering it.

use serde::Deserialize;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    deal::DealTerms,
    eep::requests::{IssuerGivenLine, PriceCheck},
    envelope::Response,
    method::{
        SiblingError, call_sibling,
        obligation::{DemandAnsweredInput, DemandGetInput, DemandGetOutput, IssuedIn, VersionHome},
    },
    services,
    transaction::{Answers, DealRole},
};

/// A quote that answers an EEP demand instead of an enquiry.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuoteDemandRef {
    pub record_id: String,
}

pub(crate) struct QuoteTarget {
    pub(crate) conversation: String,
    pub(crate) counterparty_did: String,
    pub(crate) answers: Answers,
    pub(crate) demand_record_id: Option<String>,
    pub(crate) found_at: Option<String>,
    pub(crate) category_from: CategoryFrom,
    /// The deal that issued the demanded EEP, when the obligation service
    /// holds its first version.
    pub(crate) issued_in: Option<IssuedIn>,
    /// The home exchange of the demanded version, when the node holds it.
    pub(crate) version_home: Option<VersionHome>,
    /// Who issued the demanded EEP. Set for a demand only.
    pub(crate) eep_issuer_did: Option<String>,
}

/// Which intent gives a quote its category.
pub(crate) enum CategoryFrom {
    /// The intent the input terms name, else the one the enquiry asked about.
    Enquiry { asked: Option<String> },
    /// This intent of the own catalog.
    Intent(String),
    /// Already computed from an intent this node verified.
    Known(Option<String>),
}

pub(crate) struct DemandAnswerMeta {
    pub(crate) intent_id: Option<String>,
    pub(crate) currency: String,
    pub(crate) issuer_given: Vec<IssuerGivenLine>,
}

/// The issuer-given lines of a quote, as the list-price check reads them.
pub(crate) fn issuer_given_lines(terms: &DealTerms) -> Vec<IssuerGivenLine> {
    terms
        .commitments
        .iter()
        .filter(|c| c.giver == DealRole::QuoteAuthor)
        .map(|c| IssuerGivenLine { kind: c.kind, declared_value_minor: c.declared_value_minor })
        .collect()
}

/// Reads the issuer's demand row and opens the conversation the demand names,
/// so the quote goes to the address the holder signed.
pub(crate) async fn load_verified_demand<H: AppHost>(
    host: &H,
    demand_record_id: &str,
    is_revision: bool,
    owner: &str,
) -> Result<QuoteTarget, Response> {
    #[derive(Deserialize)]
    struct OpenConvOut {
        conversation_id: String,
    }
    let out = call_sibling::<_, DemandGetInput, DemandGetOutput>(
        host,
        services::OBLIGATION,
        "demand.get",
        &DemandGetInput { record_id: demand_record_id.to_string() },
    )
    .await
    .map_err(map_sibling_error)?;
    if out.role != "issuer" {
        return Err(Response::invalid_params("demand-not-issuer")
            .with_data(serde_json::json!({ "code": "demand-not-issuer" })));
    }
    let is_open = matches!(out.state.as_str(), "received" | "unanswered")
        || (is_revision && out.state == "quoted");
    if !is_open {
        return Err(Response::invalid_params("demand-not-open")
            .with_data(serde_json::json!({ "code": "demand-not-open" })));
    }
    if out.holder_did == owner {
        return Err(Response::invalid_params(
            "a demand cannot be quoted by the person who made it",
        ));
    }
    let conv: OpenConvOut = call_sibling(
        host,
        services::CONVERSATION,
        "conversation.open",
        &serde_json::json!({ "address": out.conversation_address }),
    )
    .await
    .map_err(map_sibling_error)?;
    Ok(QuoteTarget {
        conversation: conv.conversation_id,
        counterparty_did: out.holder_did,
        answers: Answers::Demand { record_id: demand_record_id.to_string() },
        demand_record_id: Some(demand_record_id.to_string()),
        found_at: None,
        category_from: CategoryFrom::Intent(out.intent_id),
        issued_in: out.issued_in,
        version_home: out.version_home,
        eep_issuer_did: Some(out.issuer_did),
    })
}

/// Tells `obligation` that this quote answers the demand. A fault is not
/// fatal: the issuer's demand row stays `received` and the next quote repeat
/// or outgoing card sync reports it again.
pub(crate) async fn notify_demand_answered<H: AppHost>(
    host: &H,
    demand_id: &str,
    quote_record_id: &str,
    issuer_did: &str,
    meta: DemandAnswerMeta,
) {
    let input = DemandAnsweredInput {
        demand: demand_id.to_string(),
        quote_record_id: quote_record_id.to_string(),
        issuer_did: issuer_did.to_string(),
        intent_id: meta.intent_id,
        currency: meta.currency,
        issuer_given: meta.issuer_given,
    };
    let _ = call_sibling::<_, DemandAnsweredInput, PriceCheck>(
        host,
        services::OBLIGATION,
        "demand.answered",
        &input,
    )
    .await;
}

pub(crate) fn map_sibling_error(err: SiblingError) -> Response {
    match err {
        SiblingError::Refused(e) => {
            let r = Response::invalid_params(e.message);
            match e.data {
                Some(data) => r.with_data(data),
                None => r,
            }
        }
        other => Response::internal_error(other.to_string()),
    }
}
