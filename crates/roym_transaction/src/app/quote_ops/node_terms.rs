//! The fields of a quote's terms that the node decides and the caller may not
//! send.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    category,
    deal::DealTerms,
    envelope::Response,
    intent::{IntentKind, IntentPayload},
    method::{
        call_sibling,
        catalog::{IntentGetOutput, IntentKeyInput},
    },
    record::Envelope,
    services,
    transaction::Answers,
};

use super::{
    demand::{CategoryFrom, QuoteTarget},
    home,
    input::DealTermsInput,
    issuing_home::{self, IssuingHome},
};

/// What this node knows about an offering or a want of its own catalog.
struct OwnIntent {
    kind: IntentKind,
    category: Option<String>,
}

/// Settles which intent the quote is about, and answers its category. Copies
/// the enquiry's intent id into the input when the caller named none and the
/// own catalog holds that offering.
pub(crate) async fn settle_intent<H: AppHost>(
    host: &H,
    category_from: &CategoryFrom,
    input: &mut DealTermsInput,
) -> Result<Option<String>, Response> {
    match category_from {
        CategoryFrom::Known(category) => Ok(category.clone()),
        CategoryFrom::Intent(intent_id) => category_of(host, intent_id).await,
        CategoryFrom::Enquiry { asked } => {
            settle_enquiry_intent(host, asked.as_deref(), input).await
        }
    }
}

async fn settle_enquiry_intent<H: AppHost>(
    host: &H,
    asked: Option<&str>,
    input: &mut DealTermsInput,
) -> Result<Option<String>, Response> {
    if let Some(named) = &input.intent_id {
        return category_of(host, named).await;
    }
    let Some(asked) = asked else { return Ok(None) };
    // The customer writes the enquiry and nobody checked the id, so it goes
    // into terms the author signs only when it names an offering held here.
    match own_intent(host, asked).await? {
        Some(intent) if intent.kind == IntentKind::Offer => {
            input.intent_id = Some(asked.to_string());
            Ok(intent.category)
        }
        _ => Ok(None),
    }
}

async fn category_of<H: AppHost>(host: &H, intent_id: &str) -> Result<Option<String>, Response> {
    Ok(own_intent(host, intent_id).await?.and_then(|intent| intent.category))
}

async fn own_intent<H: AppHost>(host: &H, intent_id: &str) -> Result<Option<OwnIntent>, Response> {
    let input = IntentKeyInput { intent_id: intent_id.to_string() };
    let found: Option<IntentGetOutput> =
        call_sibling(host, services::CATALOG, "intent.get", &input)
            .await
            .map_err(|_| category_read_failed())?;
    let Some(found) = found else { return Ok(None) };
    let payload = Envelope::from_json(&found.envelope)
        .ok()
        .and_then(|envelope| serde_json::from_value::<IntentPayload>(envelope.payload).ok())
        .ok_or_else(category_read_failed)?;
    Ok(Some(OwnIntent { kind: found.kind, category: category::deal_category(&payload.categories) }))
}

/// Terms cannot change once both sides sign, so a quote is not sent with the
/// category missing only because a read failed.
fn category_read_failed() -> Response {
    Response::invalid_params("could not read the category of the offering, try again")
        .with_data(serde_json::json!({ "code": "category-read-failed" }))
}

/// Sets the fields of the terms that the node decides and the caller may not
/// send.
pub(crate) async fn fill<H: AppHost>(
    host: &H,
    target: &QuoteTarget,
    terms: &mut DealTerms,
    category: Option<String>,
    warnings: &mut Vec<String>,
) -> Result<(), Response> {
    terms.category = category;
    match &target.answers {
        Answers::Enquiry { .. } => {
            terms.home_exchange = home::home_exchange_for(
                host,
                target.found_at.as_deref(),
                terms.intent_id.as_deref(),
                warnings,
            )
            .await;
        }
        Answers::Demand { .. } => {
            terms.home_exchange = demand_home(host, target, warnings).await?;
        }
        Answers::Want { .. } => {}
    }
    Ok(())
}

/// A quote for a demand names the exchange of the deal that issued the EEP.
async fn demand_home<H: AppHost>(
    host: &H,
    target: &QuoteTarget,
    warnings: &mut Vec<String>,
) -> Result<Option<String>, Response> {
    let issuer = target.eep_issuer_did.as_deref().unwrap_or_default();
    let found =
        issuing_home::read(host, target.issued_in.as_ref(), target.version_home.as_ref(), issuer)
            .await
            .map_err(Response::internal_error)?;
    match found {
        IssuingHome::Held(home) => Ok(home),
        IssuingHome::NotHeld => {
            warnings.push("the deal that issued this EEP is not held here".to_string());
            Ok(None)
        }
    }
}
