//! The ended deals whose opinions this node keeps asking about, and when it
//! asks next. A watch is in no backup: `transaction` names its open deals
//! again after a restore.

use serde::{Deserialize, Serialize};
use serde_json::json;
use syneroym_app_host::{AppDataLayer, AppHost, types::data_layer::IndexType};
use syneroym_roym_core::{
    clock,
    envelope::Response,
    method::{
        Reply,
        exchange::opinions::{
            DealToWatch, DealWatch, DealWatchesInput, DealWatchesOutput, MAX_WATCHED_DEALS,
            OpinionStanding, WatchDealsInput, WindowSetBy,
        },
    },
    reputation::{records::agreement_key, windows::OPINION_CAP_SECS},
    signing,
    store::{ensure_coll, get_json, idx, put_json},
};

use super::{check_address, check_agreement};

pub const DEAL_WATCHES: &str = "deal_watches";
const DAY_SECS: u64 = 86_400;
/// For this long a deal is asked about every day, and then every week.
const DAILY_FOR_SECS: u64 = 14 * DAY_SECS;
const FAILED_RETRY_SECS: u64 = 3_600;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::app) struct WatchRow {
    #[serde(flatten)]
    pub watch: DealWatch,
    pub formed_at_secs: u64,
    pub created_at_secs: u64,
}

impl WatchRow {
    /// When the own time to write ends, as far as this node knows.
    fn window_end(&self) -> u64 {
        let cap = self.formed_at_secs.saturating_add(OPINION_CAP_SECS);
        let told = self.watch.standing.as_ref().and_then(|s| s.window_ends_at_secs);
        told.map_or(cap, |end| end.min(cap))
    }

    fn interval(&self, now: u64) -> u64 {
        let by_proof = self.watch.standing.as_ref().and_then(|s| s.window_set_by)
            == Some(WindowSetBy::FinalProof);
        if by_proof || now < self.created_at_secs.saturating_add(DAILY_FOR_SECS) {
            DAY_SECS
        } else {
            7 * DAY_SECS
        }
    }

    pub(in crate::app) fn is_over(&self, now: u64) -> bool {
        now >= self.window_end()
    }

    pub(in crate::app) fn end(&mut self, now: u64) {
        self.watch.next_ask_at_secs = None;
        self.watch.ended_at_secs = Some(now);
        self.watch.final_proof_wanted = false;
    }

    /// Takes an answer of the home exchange and sets the next question.
    pub(in crate::app) fn answered(&mut self, standing: &OpinionStanding, now: u64) {
        self.watch.standing = Some(standing.clone());
        self.watch.asked_at_secs = Some(now);
        self.watch.final_proof_wanted =
            standing.other_wrote && standing.window_set_by == Some(WindowSetBy::Cap);
        if self.is_over(now) {
            self.end(now);
        } else {
            let next = now.saturating_add(self.interval(now));
            self.watch.next_ask_at_secs = Some(next.min(self.window_end()));
        }
    }

    /// A question that got no answer is asked again soon.
    pub(in crate::app) fn failed(&mut self, now: u64) {
        let pause = FAILED_RETRY_SECS.min(self.interval(now));
        let next = now.saturating_add(pause).min(self.window_end());
        self.watch.next_ask_at_secs = Some(next.max(now.saturating_add(1)));
    }
}

pub(in crate::app) async fn ensure<H: AppHost>(host: &H) -> Result<(), String> {
    let indexes =
        [idx("next_ask_at_secs", IndexType::Numeric), idx("ended_at_secs", IndexType::Numeric)];
    ensure_coll(host, DEAL_WATCHES, &indexes).await
}

pub(in crate::app) async fn load<H: AppHost>(
    host: &H,
    agreement: &str,
) -> Result<Option<WatchRow>, String> {
    get_json(host, DEAL_WATCHES, agreement).await
}

pub(in crate::app) async fn store<H: AppHost>(host: &H, row: &WatchRow) -> Result<(), String> {
    put_json(host, DEAL_WATCHES, &row.watch.agreement, row).await
}

pub(in crate::app) async fn remove<H: AppHost>(host: &H, agreement: &str) -> Result<(), String> {
    AppDataLayer::delete(host, DEAL_WATCHES.to_string(), agreement.to_string())
        .await
        .map_err(|e| e.to_string())
}

/// Updates the watch of a deal, when there is one that still runs, with what
/// the owner just read.
pub(in crate::app) async fn answered<H: AppHost>(
    host: &H,
    agreement: &str,
    standing: &OpinionStanding,
) -> Result<(), String> {
    ensure(host).await?;
    let Some(mut row) = load(host, agreement).await? else { return Ok(()) };
    if row.watch.ended_at_secs.is_some() {
        return Ok(());
    }
    row.answered(standing, clock::now_secs());
    store(host, &row).await
}

/// `exchange.watch-deals`: creates the watches that are missing and answers
/// all of the named ones.
pub(crate) async fn watch_deals<H: AppHost>(
    host: &H,
    input: WatchDealsInput,
) -> Reply<DealWatchesOutput> {
    check_count(input.deals.len())?;
    ensure(host).await.map_err(Response::internal_error)?;
    let owner = signing::owner_did(host).await.unwrap_or_default();
    let mut watches = Vec::with_capacity(input.deals.len());
    for deal in &input.deals {
        check_agreement(&deal.agreement)?;
        check_address(&deal.home_exchange)?;
        let kept = load(host, &deal.agreement).await.map_err(Response::internal_error)?;
        let row = match kept {
            Some(row) => row,
            None => {
                let row = first(deal, &owner, clock::now_secs());
                store(host, &row).await.map_err(Response::internal_error)?;
                row
            }
        };
        watches.push(row.watch);
    }
    Ok(DealWatchesOutput { watches })
}

/// A new watch. The first question comes within a day, at a time that differs
/// between the two parties of the deal.
fn first(deal: &DealToWatch, owner: &str, now: u64) -> WatchRow {
    let spread = agreement_key(&deal.agreement, owner);
    let delay = u64::from_str_radix(spread.get(..8).unwrap_or_default(), 16).unwrap_or(0);
    let watch = DealWatch {
        agreement: deal.agreement.clone(),
        home_exchange: deal.home_exchange.clone(),
        final_proof_wanted: false,
        standing: None,
        asked_at_secs: None,
        next_ask_at_secs: Some(now.saturating_add(delay % DAY_SECS)),
        ended_at_secs: None,
    };
    let mut row = WatchRow { watch, formed_at_secs: deal.formed_at_secs, created_at_secs: now };
    if row.is_over(now) {
        row.end(now);
    }
    row
}

/// `exchange.deal-watches`: what is kept, with no network call.
pub(crate) async fn deal_watches<H: AppHost>(
    host: &H,
    input: DealWatchesInput,
) -> Reply<DealWatchesOutput> {
    check_count(input.agreements.len())?;
    ensure(host).await.map_err(Response::internal_error)?;
    let mut watches = Vec::new();
    for agreement in &input.agreements {
        check_agreement(agreement)?;
        let kept = load(host, agreement).await.map_err(Response::internal_error)?;
        watches.extend(kept.map(|row| row.watch));
    }
    Ok(DealWatchesOutput { watches })
}

fn check_count(count: usize) -> Result<(), Response> {
    if count > MAX_WATCHED_DEALS {
        return Err(Response::invalid_params("too many deals in one call")
            .with_data(json!({ "code": "too-many-deals" })));
    }
    Ok(())
}
