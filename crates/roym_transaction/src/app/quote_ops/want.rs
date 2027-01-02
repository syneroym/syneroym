//! Resolving a signed want that a bid answers.

use serde::Deserialize;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    category,
    envelope::Response,
    intent::{self, IntentKind, IntentStatus},
    method::call_sibling,
    services,
    transaction::Answers,
};

use super::{CategoryFrom, QuoteTarget, demand::map_sibling_error};

#[derive(Deserialize)]
struct OpenConvOut {
    conversation_id: String,
}

pub(crate) async fn load_verified_want<H: AppHost>(
    host: &H,
    envelope: &str,
    now: u64,
    owner: &str,
) -> Result<QuoteTarget, Response> {
    let verdict = intent::verify_envelope(envelope, now);
    if !verdict.verified {
        return Err(coded("want-not-verified", "the want does not verify"));
    }
    let Some(payload) = verdict.payload else {
        return Err(Response::internal_error("a verified want carried no payload"));
    };
    if payload.kind != IntentKind::Want {
        return Err(coded("not-a-want", "this record is not a want"));
    }
    let open = payload.status == IntentStatus::Active
        && payload.closes_at_secs().is_some_and(|closes| closes > now);
    if !open {
        return Err(coded("want-closed", "this want is closed"));
    }
    let Some(issuer) = verdict.issuer else {
        return Err(Response::internal_error("a verified want carried no issuer"));
    };
    if issuer == owner {
        return Err(coded("own-want", "a want cannot be quoted by the person who published it"));
    }
    let conv: OpenConvOut = call_sibling(
        host,
        services::CONVERSATION,
        "conversation.open",
        &serde_json::json!({ "address": payload.conversation_address }),
    )
    .await
    .map_err(map_sibling_error)?;
    let record_id = verdict
        .record_id
        .ok_or_else(|| Response::internal_error("a verified want carried no record id"))?;
    let category = category::deal_category(&payload.categories);
    Ok(QuoteTarget {
        conversation: conv.conversation_id,
        counterparty_did: issuer,
        answers: Answers::Want { intent_id: payload.intent_id, record_id },
        demand_record_id: None,
        found_at: None,
        issued_in: None,
        version_home: None,
        eep_issuer_did: None,
        category_from: CategoryFrom::Known(category),
    })
}

fn coded(code: &str, message: &str) -> Response {
    Response::invalid_params(message).with_data(serde_json::json!({ "code": code }))
}
