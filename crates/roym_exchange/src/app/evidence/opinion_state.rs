//! `exchange.opinion-state`: where the opinions of one deal stand, for one of
//! its parties. It says that the other party wrote, and not what, until both
//! can read.

use serde_json::json;
use syneroym_app_host::AppHost;
use syneroym_roym_core::{
    admit::{self, Caller},
    clock,
    envelope::Response,
    method::{
        Reply,
        exchange::{
            ExchangeSettings,
            opinions::{OpinionItem, OpinionStateInput, OpinionStateOutput, WindowSetBy},
        },
    },
    reputation::{
        check::{self, OpenedStateRequest},
        windows::{OPINION_WRITE_SECS, OpinionState},
    },
    transaction::DealRole,
};

use super::{
    super::status_cache,
    check_refusal, opinion_item,
    pairs::Memberships,
    remove, removed_at,
    rows::{self, DEAL_TIMES},
    settings,
    times::{self, Loaded, Side, TimesRow},
};

pub(crate) async fn opinion_state<H: AppHost>(
    host: &H,
    input: OpinionStateInput,
) -> Reply<OpinionStateOutput> {
    state_at(host, input, clock::now_secs()).await
}

/// The answer as it is given at `now`.
pub(super) async fn state_at<H: AppHost>(
    host: &H,
    input: OpinionStateInput,
    now: u64,
) -> Reply<OpinionStateOutput> {
    let settings = settings(host).await?;
    rows::ensure(host).await.map_err(Response::internal_error)?;
    let request = opened(host, &input.request, now).await?;
    let Some((deal_key, role)) = find(host, &request).await? else {
        return Ok(OpinionStateOutput::bare(OpinionState::Unknown));
    };
    let Some(loaded) = times::load_all(host, &deal_key).await? else {
        return Ok(OpinionStateOutput::bare(OpinionState::Unknown));
    };
    let mut output = answer(host, &loaded, role, now).await?;
    add_pairs(host, &settings, &mut output, now).await?;
    Ok(output)
}

/// The pairs of the authors of the opinions that the answer holds.
async fn add_pairs<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    output: &mut OpinionStateOutput,
    now: u64,
) -> Result<(), Response> {
    let authors: Vec<String> = [&output.mine, &output.theirs]
        .into_iter()
        .flatten()
        .map(|item| item.author_did.clone())
        .collect();
    if authors.is_empty() {
        return Ok(());
    }
    let views =
        status_cache::load_views(host, settings, now).await.map_err(Response::internal_error)?;
    let mut memberships = Memberships::new(host, settings, &views, now);
    for author in authors {
        let pairs = memberships.of(&author).await?;
        memberships.given(&author);
        output.memberships.extend(pairs.pairs);
        output.memberships_left_out.extend(pairs.left_out);
    }
    Ok(())
}

/// The request, from the caller that it names.
async fn opened<H: AppHost>(
    host: &H,
    request: &str,
    now: u64,
) -> Result<OpenedStateRequest, Response> {
    let here = admit::service_id(host).await;
    let caller = match admit::caller(host).await {
        Caller::Verified(did) => did,
        Caller::Internal => here.clone(),
        Caller::Anonymous => String::new(),
    };
    check::check_state_request(request, &here, &caller, now).map_err(check_refusal)
}

/// The deal that the key of the request names, when its signer is the party
/// that the key belongs to. Anyone else learns nothing about it.
async fn find<H: AppHost>(
    host: &H,
    request: &OpenedStateRequest,
) -> Result<Option<(String, DealRole)>, Response> {
    let key = &request.payload.agreement_key;
    for (field, role) in
        [("quote_author_key", DealRole::QuoteAuthor), ("counterparty_key", DealRole::Counterparty)]
    {
        let filter = json!({ field: key });
        let (found, _) = remove::query::<H, TimesRow>(host, DEAL_TIMES, &filter, 10).await?;
        if let Some((deal_key, _)) =
            found.into_iter().find(|(_, row)| row.did_of(role) == request.signer_did)
        {
            return Ok(Some((deal_key, role)));
        }
    }
    Ok(None)
}

async fn answer<H: AppHost>(
    host: &H,
    loaded: &Loaded,
    role: DealRole,
    now: u64,
) -> Reply<OpinionStateOutput> {
    let times = &loaded.times;
    let state = times.state_at(now);
    let mut output = OpinionStateOutput::bare(state);
    output.other_wrote = loaded.row.wrote_at(role.other()).is_some();
    let window_end = times.write_end(role);
    let own_final = match role {
        DealRole::QuoteAuthor => times.quote_author.final_at,
        DealRole::Counterparty => times.counterparty.final_at,
    };
    let by_proof = own_final.is_some_and(|at| at.saturating_add(OPINION_WRITE_SECS) < times.cap());
    output.window_ends_at_secs = Some(window_end);
    output.window_set_by = Some(if by_proof { WindowSetBy::FinalProof } else { WindowSetBy::Cap });
    if state == OpinionState::Sealed {
        return Ok(output);
    }
    output.reveal_at_secs = times.reveal_at();
    output.publish_at_secs = times.resolution_end();
    output.publish_may_move_earlier = loaded.row.final_at().is_none();
    let theirs = loaded.side(role.other());
    let (withdrew, removed) = taken_sealed(host, loaded, theirs).await?;
    output.other_withdrew_sealed = withdrew;
    output.other_removed_sealed = removed;
    output.mine = shown_item(host, loaded, loaded.side(role)).await?;
    output.theirs = shown_item(host, loaded, theirs).await?;
    Ok(output)
}

async fn shown_item<H: AppHost>(
    host: &H,
    loaded: &Loaded,
    side: &Side,
) -> Result<Option<OpinionItem>, Response> {
    match &side.listed {
        Some((_, row)) => opinion_item::item(host, row, &loaded.row, &loaded.times).await,
        None => Ok(None),
    }
}

/// Whether the opinion was taken back by its author, or removed by the owner,
/// while nobody could read it.
async fn taken_sealed<H: AppHost>(
    host: &H,
    loaded: &Loaded,
    side: &Side,
) -> Result<(bool, bool), Response> {
    let Some((_, row)) = &side.listed else { return Ok((false, false)) };
    let marked = removed_at(host, &row.publisher_did).await?;
    let sealed_at_removal =
        marked.is_some_and(|at| loaded.times.state_at(at) == OpinionState::Sealed);
    let withdrew = row.taken_sealed != 0 && row.withdrawal_record_id.is_some();
    let removed = (row.taken_sealed != 0 && row.removed != 0) || (!withdrew && sealed_at_removal);
    Ok((withdrew, removed))
}
