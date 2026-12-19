//! Where a quote that answers an enquiry really published, read from the
//! client half.

use serde::{Deserialize, Serialize};
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    method::{SiblingError, call_sibling},
    services,
};

#[derive(Serialize)]
struct PublishedToInput<'a> {
    intent_id: &'a str,
}

#[derive(Deserialize)]
struct PublishedToOutput {
    #[serde(default)]
    rows: Vec<PublishedToRow>,
}

#[derive(Deserialize)]
struct PublishedToRow {
    #[serde(default)]
    address: String,
    #[serde(default)]
    withdrawn: bool,
}

pub(crate) async fn home_exchange_for<H: AppHost>(
    host: &H,
    found_at: Option<&str>,
    intent_id: Option<&str>,
    warnings: &mut Vec<String>,
) -> Option<String> {
    let found_at = found_at?;
    let intent_id = intent_id?;
    let out = call_sibling::<_, PublishedToInput<'_>, PublishedToOutput>(
        host,
        services::EXCHANGE,
        "exchange.published-to",
        &PublishedToInput { intent_id },
    )
    .await;
    let out = match out {
        Ok(out) => out,
        Err(SiblingError::Refused(e)) => {
            warnings.push(format!("exchange.published-to refused: {}", e.message));
            return None;
        }
        Err(e) => {
            warnings.push(format!("exchange.published-to failed: {e:?}"));
            return None;
        }
    };
    out.rows
        .iter()
        .any(|row| !row.withdrawn && row.address == found_at)
        .then(|| found_at.to_string())
}
