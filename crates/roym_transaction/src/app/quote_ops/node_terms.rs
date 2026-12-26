//! The fields of a quote's terms that the node decides and the caller may not
//! send.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{deal::DealTerms, envelope::Response, transaction::Answers};

use super::{demand::QuoteTarget, home};

/// Sets the fields of the terms that the node decides and the caller may not
/// send.
pub(crate) async fn fill<H: AppHost>(
    host: &H,
    target: &QuoteTarget,
    terms: &mut DealTerms,
    warnings: &mut Vec<String>,
) -> Result<(), Response> {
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
            terms.home_exchange = None;
        }
        Answers::Want { .. } => {}
    }
    Ok(())
}
