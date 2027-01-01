//! `exchange.read-opinion-state`: this node asks a deal's home exchange where
//! the opinions of the deal stand, with a request that the owner signs, and
//! checks the opinions that the answer holds.

use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    admit, clock,
    envelope::Response,
    exchange::DEFAULT_SOURCE_TIMEOUT_MS,
    method::{
        Reply,
        exchange::{
            opinions::{
                MAX_STATE_ANSWER_BYTES, OpinionStanding, OpinionStateInput, OpinionStateOutput,
                ReadOpinionStateInput, ReadOpinionStateOutput,
            },
            reputation::CheckState,
        },
    },
    presentation::PresentationView,
    record::RECORD_OPINION_STATE_REQUEST,
    reputation::{
        records::{OPINION_STATE_REQUEST_VERSION, OpinionStateRequestPayload, agreement_key},
        windows::OpinionState,
    },
    signing,
};
use syneroym_roym_federated_query::TrustedIssuer;

use super::{
    super::{evidence::opinion_state as here, trust},
    ask, check_address, check_agreement, internal, is_this_node,
    read::check::{self, Reader, Wanted},
    watches,
};

#[cfg(test)]
mod tests;

/// The home exchange's answer, not yet checked, and the owner who asked.
pub(in crate::app) async fn ask_state<H: AppHost>(
    host: &H,
    agreement: &str,
    home_exchange: &str,
) -> Result<(OpinionStateOutput, String), Response> {
    let now = clock::now_secs();
    let (_, owner) = signing::resolve_principal_and_owner(host, now).await?;
    let payload = OpinionStateRequestPayload {
        agreement_key: agreement_key(agreement, &owner),
        exchange: home_exchange.to_string(),
        caller: admit::service_id(host).await,
        issued_at_secs: now,
    };
    let (request, _, _) = signing::sign_synorg_record(
        host,
        RECORD_OPINION_STATE_REQUEST,
        OPINION_STATE_REQUEST_VERSION,
        &owner,
        &payload,
        None,
        None,
    )
    .await?;
    let asked = OpinionStateInput { request };
    let answer = if is_this_node(host, home_exchange).await {
        here::opinion_state(host, asked).await?
    } else {
        let params = serde_json::to_value(&asked).map_err(internal)?;
        let method = "exchange.opinion-state";
        let cap = MAX_STATE_ANSWER_BYTES;
        ask(host, home_exchange, method, params, cap, DEFAULT_SOURCE_TIMEOUT_MS).await?
    };
    Ok((answer, owner))
}

pub(crate) async fn read_opinion_state<H: AppHost>(
    host: &H,
    input: ReadOpinionStateInput,
) -> Reply<ReadOpinionStateOutput> {
    check_address(&input.home_exchange)?;
    check_agreement(&input.agreement)?;
    let trusted = trust::load_trusted_issuers(host).await.map_err(Response::internal_error)?;
    let (answer, owner) = ask_state(host, &input.agreement, &input.home_exchange).await?;
    let mut output = checked(&answer, &input, &owner, &trusted);
    if input.with_signed_text {
        output.mine_signed_text = signed_text_of_mine(&answer, &output);
    }
    watches::answered(host, &input.agreement, &output.standing)
        .await
        .map_err(Response::internal_error)?;
    Ok(output)
}

/// What the answer shows once both opinions are checked against the deal that
/// was asked about.
fn checked(
    answer: &OpinionStateOutput,
    input: &ReadOpinionStateInput,
    owner: &str,
    trusted: &[TrustedIssuer],
) -> ReadOpinionStateOutput {
    let wanted = Wanted { exchange: &input.home_exchange, subject_did: None, record_ids: None };
    let mut reader = Reader::new(wanted, trusted, &answer.memberships, clock::now_secs());
    reader.left_out(&answer.memberships_left_out);
    let in_the_deal = |view: &PresentationView| {
        let deal = &view.deal;
        deal.agreement == input.agreement
            && [&deal.quote_author_did, &deal.counterparty_did].iter().any(|did| *did == owner)
    };
    let mine = answer.mine.as_ref().map(|item| {
        let read = reader.opinion(item);
        let by_owner = read.author_did == owner;
        check::only_if(read, |view| by_owner && in_the_deal(view))
    });
    let theirs = answer.theirs.as_ref().map(|item| {
        let read = reader.opinion(item);
        let by_another = read.author_did != owner;
        check::only_if(read, |view| by_another && in_the_deal(view))
    });
    let standing = OpinionStanding::from(answer);
    ReadOpinionStateOutput { standing, mine, theirs, mine_signed_text: None }
}

/// The text of the owner's opinion that others can read today: published,
/// checked, and neither taken back nor removed.
fn signed_text_of_mine(
    answer: &OpinionStateOutput,
    output: &ReadOpinionStateOutput,
) -> Option<String> {
    let mine = output.mine.as_ref()?;
    let stands = output.standing.state == OpinionState::Published
        && mine.state == CheckState::Checked
        && mine.withdrawal.is_none()
        && mine.removed_at_secs.is_none();
    stands.then(|| answer.mine.as_ref()?.envelope.clone()).flatten()
}
