//! The last step of a drive: sends what is kept for friend exchanges, with at
//! most one open call for each friend, and reads what became of the calls.
//!
//! A friend that is off must not fill the node's queue of calls, which all
//! services share, so nothing more goes to a friend until its call ends.

use std::collections::{HashMap, VecDeque};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use syneroym_app_host::{
    AppDataLayer, AppHost, AppQueued,
    types::{
        data_layer::QueryOptions,
        queued::{QueueOptions, QueuedState},
    },
};
use syneroym_roym_core::{
    admit, clock,
    method::exchange::{ExchangeSettings, MatchingCounts},
    paging, services,
};

use super::{
    super::{
        FORWARDED_WANTS, FRIEND_SENDS, NODE_STATE, PUBLICATIONS, counts, ensure_coll,
        friends::{
            forwarded_key,
            sends::{self, FriendSend, SendItem, SendState, SendWhat},
            wants::{ForwardedWant, WantStatus},
        },
        get_json,
        publication_ops::PublicationRow,
        put_json, search_ops, status_cache,
        status_cache::{AuthorityView, CacheRowMap, ListedGuard},
    },
    queued,
};

#[cfg(test)]
mod tests;

const MAX_SENDS_PER_DRIVE: usize = 2;
/// The most waiting rows one drive handles before it stops looking.
const MAX_ROWS_EXAMINED: u32 = 100;
const MAX_OLD_ROWS_PER_DRIVE: u32 = 100;
/// Rows read per page while listing one friend's waiting rows.
const DUE_PAGE: u32 = 200;
/// A send starts only with this much of the drive's time left.
const SEND_FLOOR_MS: u64 = 500;
const RETRY_UNTIL_SECS: u64 = 30 * 86_400;
/// The wait of a row whose want cannot be sent now.
const NOT_LISTED_WAIT_SECS: u64 = 3_600;
/// The wait of a row whose send raised an error.
const ERROR_WAIT_SECS: u64 = 3_600;
const CALL_ROW: &str = "friend-call";
const TURN_KEY: &str = "friend-turn";

/// What a waiting row does now.
enum Outgoing {
    /// The request to queue.
    Frame(String),
    /// Try again later.
    Wait,
    /// The row is of no use any more.
    Drop,
}

/// The call the host holds for one friend, kept in `node_state`.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct OpenCall {
    row_kind: String,
    friend: String,
    key: String,
    row_id: String,
}

/// Turns the list so that the friend after `served` comes first.
fn start_after(friends: &mut [String], served: &str) {
    if let Some(at) = friends.iter().position(|f| f == served) {
        let turn = (at + 1) % friends.len();
        friends.rotate_left(turn);
    }
}

fn forward_want_frame(envelope: &str) -> Outgoing {
    let params = json!({ "envelope": envelope });
    Outgoing::Frame(json!({ "method": "exchange.forward-want", "params": params }).to_string())
}

fn call_id(friend: &str) -> String {
    format!("{CALL_ROW}:{friend}")
}

#[derive(Deserialize)]
struct DueMeta {
    queued_at_secs: u64,
    kind: String,
    #[serde(default)]
    what: Option<String>,
}

#[derive(Debug, Clone)]
struct DueCandidate {
    class: u8,
    queued_at_secs: u64,
    id: String,
}

impl DueCandidate {
    fn order(&self) -> (u8, u64, &str) {
        (self.class, self.queued_at_secs, self.id.as_str())
    }
}

struct Run<'a, 'v, H: AppHost> {
    host: &'a H,
    settings: &'a ExchangeSettings,
    views: &'a [AuthorityView<'v>],
    now: u64,
    counts: &'a mut MatchingCounts,
    cache_rows: CacheRowMap,
    due: HashMap<String, VecDeque<DueCandidate>>,
    warnings: &'a mut Vec<String>,
}

/// Returns whether a due row still waits for a friend with no open call.
pub(in crate::app) async fn run<H: AppHost>(
    host: &H,
    settings: &ExchangeSettings,
    deadline_ms: u64,
    warnings: &mut Vec<String>,
) -> Result<bool, String> {
    sends::ensure_sends(host).await?;
    ensure_coll(host, NODE_STATE, &[]).await?;
    let now = clock::now_secs();
    delete_old_rows(host, now).await?;
    let views = status_cache::load_views(host, settings, now).await?;
    let mut counts = counts::load(host).await?;
    let result = Run {
        host,
        settings,
        views: &views,
        now,
        counts: &mut counts,
        cache_rows: CacheRowMap::new(),
        due: HashMap::new(),
        warnings,
    }
    .run(deadline_ms)
    .await;
    counts::save(host, &counts).await?;
    result
}

async fn delete_old_rows<H: AppHost>(host: &H, now: u64) -> Result<(), String> {
    let filter = json!({ "keep_until_secs": { "$lt": now } });
    for (id, _) in first_rows(host, filter, MAX_OLD_ROWS_PER_DRIVE).await? {
        sends::remove(host, &id).await?;
    }
    Ok(())
}

async fn first_rows<H: AppHost>(
    host: &H,
    filter: Value,
    limit: u32,
) -> Result<Vec<(String, FriendSend)>, String> {
    let opts = QueryOptions { filter: Some(filter.to_string()), limit: Some(limit), cursor: None };
    let page = AppDataLayer::query(host, FRIEND_SENDS.to_string(), opts)
        .await
        .map_err(|e| e.to_string())?;
    page.records
        .into_iter()
        .map(|record| {
            let row = serde_json::from_slice(&record.payload).map_err(|e| e.to_string())?;
            Ok((record.id, row))
        })
        .collect()
}

impl<H: AppHost> Run<'_, '_, H> {
    async fn run(mut self, deadline_ms: u64) -> Result<bool, String> {
        let mut sent = 0;
        for call in self.open_calls().await? {
            match self.read_call(&call, deadline_ms, &mut sent).await {
                Ok(true) => self.pass_turn(&call.friend).await?,
                Ok(false) => {}
                Err(e) => self.warnings.push(format!("friend call {}: {e}", call.row_id)),
            }
        }
        let mut friends = self.friends_in_turn().await?;
        let mut examined = 0;
        while sent < MAX_SENDS_PER_DRIVE && examined < MAX_ROWS_EXAMINED {
            if !self.can_start_send(deadline_ms) {
                break;
            }
            let Some(mut row) = self.next_row(&friends).await? else {
                break;
            };
            let friend = row.friend.clone();
            examined += 1;
            match self.send(&mut row).await {
                Ok(true) => {
                    sent += 1;
                    self.pass_turn(&friend).await?;
                    start_after(&mut friends, &friend);
                }
                Ok(false) => {}
                Err(e) => {
                    self.warnings.push(format!("friend send to {friend}: {e}"));
                    row.not_before_secs = self.now.saturating_add(ERROR_WAIT_SECS);
                    if let Err(store_err) = sends::store(self.host, &row).await {
                        self.warnings.push(format!("friend send to {friend}: {store_err}"));
                    }
                }
            }
        }
        Ok(self.next_row(&friends).await?.is_some())
    }

    fn can_start_send(&self, deadline_ms: u64) -> bool {
        deadline_ms.saturating_sub(clock::now_ms().max(0) as u64) >= SEND_FLOOR_MS
    }

    async fn open_calls(&self) -> Result<Vec<OpenCall>, String> {
        let filter = json!({ "row_kind": CALL_ROW }).to_string();
        let mut calls: Vec<OpenCall> =
            paging::query_all(self.host, NODE_STATE, Some(filter)).await?;
        let last: Option<Value> = get_json(self.host, NODE_STATE, TURN_KEY).await?;
        if let Some(last) = last.as_ref().and_then(|v| v.get("friend")).and_then(Value::as_str)
            && let Some(at) = calls.iter().position(|call| call.friend == last)
        {
            let next = (at + 1) % calls.len();
            calls.rotate_left(next);
        }
        Ok(calls)
    }

    /// The listed friends, and those that have left the list but still have a
    /// row waiting. The one after the last served comes first.
    async fn friends_in_turn(&self) -> Result<Vec<String>, String> {
        let mut friends: Vec<String> =
            self.settings.friends.iter().map(|f| f.address.clone()).collect();
        let mut left = vec![json!({ "state": "waiting" })];
        left.extend(friends.iter().map(|f| json!({ "friend": { "$ne": f } })));
        for (_, row) in first_rows(self.host, json!({ "$and": left }), MAX_ROWS_EXAMINED).await? {
            if !friends.contains(&row.friend) {
                friends.push(row.friend);
            }
        }
        let last: Option<Value> = get_json(self.host, NODE_STATE, TURN_KEY).await?;
        let last = last.as_ref().and_then(|v| v.get("friend")).and_then(Value::as_str);
        if let Some(last) = last {
            start_after(&mut friends, last);
        }
        Ok(friends)
    }

    async fn pass_turn(&self, friend: &str) -> Result<(), String> {
        put_json(self.host, NODE_STATE, TURN_KEY, &json!({ "friend": friend })).await
    }

    /// The next due row of the first friend that has no open call.
    async fn next_row(&mut self, friends: &[String]) -> Result<Option<FriendSend>, String> {
        for friend in friends {
            let open: Option<OpenCall> = get_json(self.host, NODE_STATE, &call_id(friend)).await?;
            if open.is_some() {
                continue;
            }
            if let Some(row) = self.due_row(friend).await? {
                return Ok(Some(row));
            }
        }
        Ok(None)
    }

    /// Ends go before new wants, and wants before matches. Within each, the
    /// oldest goes first.
    async fn due_row(&mut self, friend: &str) -> Result<Option<FriendSend>, String> {
        if !self.due.contains_key(friend) {
            let candidates = self.load_due(friend).await?;
            self.due.insert(friend.to_string(), candidates);
        }
        loop {
            let Some(candidate) = self.due.get_mut(friend).and_then(|queue| queue.pop_front())
            else {
                return Ok(None);
            };
            let Some(row) = sends::load(self.host, &candidate.id).await? else {
                continue;
            };
            if row.state != SendState::Waiting || row.not_before_secs > self.now {
                continue;
            }
            return Ok(Some(row));
        }
    }

    async fn load_due(&mut self, friend: &str) -> Result<VecDeque<DueCandidate>, String> {
        let filter = json!({ "$and": [
            { "state": "waiting" },
            { "friend": friend },
            { "not_before_secs": { "$lte": self.now } },
        ] })
        .to_string();
        let mut candidates = Vec::new();
        let mut warnings = Vec::new();
        let mut pages =
            paging::Pages::new(self.host, FRIEND_SENDS, Some(filter)).with_page_size(DUE_PAGE);
        while let Some(records) = pages.next_page().await? {
            for record in records {
                match serde_json::from_slice::<DueMeta>(&record.payload) {
                    Ok(meta) => {
                        let class = match meta.kind.as_str() {
                            "want" => match meta.what.as_deref() {
                                Some("withdrawn" | "paused") => 0,
                                _ => 1,
                            },
                            _ => 2,
                        };
                        candidates.push(DueCandidate {
                            class,
                            queued_at_secs: meta.queued_at_secs,
                            id: record.id,
                        });
                    }
                    Err(e) => warnings
                        .push(format!("friend send {}: could not decode row: {e}", record.id)),
                }
            }
        }
        self.warnings.extend(warnings);
        candidates.sort_by(|a, b| a.order().cmp(&b.order()));
        Ok(candidates.into())
    }

    /// Makes the call for one waiting row. `false` when no call was made.
    async fn send(&mut self, row: &mut FriendSend) -> Result<bool, String> {
        let frame = match self.outgoing(row).await? {
            Outgoing::Frame(frame) => frame,
            Outgoing::Wait => {
                row.not_before_secs = self.now.saturating_add(NOT_LISTED_WAIT_SECS);
                sends::store(self.host, row).await?;
                return Ok(false);
            }
            Outgoing::Drop => {
                self.drop_row(row).await?;
                return Ok(false);
            }
        };
        let call = OpenCall {
            row_kind: CALL_ROW.to_string(),
            friend: row.friend.clone(),
            key: row.call_key(),
            row_id: row.id(),
        };
        // The open call is stored first. A row that is not `sent` was then
        // never sent with this key.
        put_json(self.host, NODE_STATE, &call_id(&call.friend), &call).await?;
        row.state = SendState::Sent;
        if let SendItem::Want { sent_before, .. } = &mut row.item {
            *sent_before = true;
        }
        sends::store(self.host, row).await?;
        match self.enqueue(row, &call.key, frame).await {
            Ok(()) => self.end_if_delivered(&call).await?,
            Err(e) => {
                self.warnings.push(format!("friend send to {}: {e}", row.friend));
                self.end_failed(&call, row.clone()).await?;
            }
        }
        Ok(true)
    }

    /// A match row is deleted. A want row is kept as done: it still says which
    /// friend was sent the want.
    async fn drop_row(&self, row: &mut FriendSend) -> Result<(), String> {
        if matches!(row.item, SendItem::Match { .. }) {
            return sends::remove(self.host, &row.id()).await;
        }
        row.state = SendState::Done;
        sends::store(self.host, row).await
    }

    async fn enqueue(&self, row: &FriendSend, key: &str, frame: String) -> Result<(), String> {
        let until = row.keep_until_secs.min(self.now.saturating_add(RETRY_UNTIL_SECS));
        queued::enqueue(
            self.host,
            row.friend.clone(),
            services::EXCHANGE.interface.to_string(),
            frame,
            key.to_string(),
            QueueOptions { deposit_first: false, retry_until_secs: Some(until) },
        )
        .await
    }

    /// The request for one row, as things are now. Only a withdrawal goes to
    /// a friend that has left the list.
    async fn outgoing(&mut self, row: &FriendSend) -> Result<Outgoing, String> {
        let listed_friend = self.settings.friends.iter().any(|f| f.address == row.friend);
        if let SendItem::Want { what: SendWhat::Withdrawn, envelope, .. } = &row.item {
            return Ok(envelope.as_deref().map_or(Outgoing::Drop, forward_want_frame));
        }
        if !listed_friend {
            return Ok(Outgoing::Drop);
        }
        match &row.item {
            SendItem::Want { what, .. } => self.want_frame(row, *what).await,
            SendItem::Match { offering_intent_id, offering_record_id } => {
                self.match_frame(row, offering_intent_id, offering_record_id).await
            }
        }
    }

    async fn want_frame(&mut self, row: &FriendSend, what: SendWhat) -> Result<Outgoing, String> {
        if what == SendWhat::Active && !self.is_listed(&row.intent_id, &row.record_id).await? {
            return Ok(Outgoing::Wait);
        }
        let envelope = self.envelope_of(&row.intent_id, &row.record_id).await?;
        Ok(envelope.as_deref().map_or(Outgoing::Wait, forward_want_frame))
    }

    /// A match goes while the friend's want is open and the offering is listed.
    async fn match_frame(
        &mut self,
        row: &FriendSend,
        offering_intent_id: &str,
        offering_record_id: &str,
    ) -> Result<Outgoing, String> {
        let key = forwarded_key(&row.friend, &row.intent_id);
        let want: Option<ForwardedWant> = get_json(self.host, FORWARDED_WANTS, &key).await?;
        let open = want.is_some_and(|w| {
            w.record_id == row.record_id
                && w.status == WantStatus::Active
                && w.closes_at_secs > self.now
        });
        if !open || !self.is_listed(offering_intent_id, offering_record_id).await? {
            return Ok(Outgoing::Drop);
        }
        let Some(matched) = self.envelope_of(offering_intent_id, offering_record_id).await? else {
            return Ok(Outgoing::Drop);
        };
        let params = json!({
            "want_id": row.intent_id,
            "matched": matched,
            "source_exchange": admit::service_id(self.host).await,
        });
        let frame = json!({ "method": "exchange.forwarded-match", "params": params });
        Ok(Outgoing::Frame(frame.to_string()))
    }

    async fn envelope_of(
        &self,
        intent_id: &str,
        record_id: &str,
    ) -> Result<Option<String>, String> {
        let publication: Option<PublicationRow> =
            get_json(self.host, PUBLICATIONS, record_id).await?;
        Ok(publication.filter(|p| p.intent_id == intent_id).map(|p| p.envelope))
    }

    async fn is_listed(&mut self, intent_id: &str, record_id: &str) -> Result<bool, String> {
        let index = search_ops::rows_for_intent(self.host, intent_id).await?;
        let Some(found) = index.iter().find(|r| r.record_id == record_id) else {
            return Ok(false);
        };
        status_cache::listed(
            self.host,
            self.settings,
            self.views,
            &found.issuer,
            &found.intent_id,
            ListedGuard {
                listed_by: found.listed_by.as_deref(),
                from_secs: found.listed_from_secs,
                until_secs: found.listed_until_secs,
                now: self.now,
            },
            &mut self.cache_rows,
        )
        .await
    }

    async fn status_of(&self, key: &str) -> Result<Option<QueuedState>, String> {
        AppQueued::queued_status(self.host, key.to_string())
            .await
            .map(|status| status.map(|s| s.state))
            .map_err(|e| e.to_string())
    }

    /// The row the call is for, when the call still is about what it holds.
    async fn row_of(&self, call: &OpenCall) -> Result<Option<FriendSend>, String> {
        let row = sends::load(self.host, &call.row_id).await?;
        Ok(row.filter(|r| r.state == SendState::Sent && r.call_key() == call.key))
    }

    async fn close_call(&self, call: &OpenCall) -> Result<(), String> {
        AppDataLayer::delete(self.host, NODE_STATE.to_string(), call_id(&call.friend))
            .await
            .map_err(|e| e.to_string())
    }

    async fn end_failed(&mut self, call: &OpenCall, mut row: FriendSend) -> Result<(), String> {
        row.fail(self.now, self.counts);
        sends::store(self.host, &row).await?;
        self.close_call(call).await
    }

    async fn end_done(&mut self, call: &OpenCall, mut row: FriendSend) -> Result<(), String> {
        row.state = SendState::Done;
        sends::store(self.host, &row).await?;
        self.close_call(call).await
    }

    /// A friend that answers at once has its call ended in the same drive.
    async fn end_if_delivered(&mut self, call: &OpenCall) -> Result<(), String> {
        if matches!(self.status_of(&call.key).await?, Some(QueuedState::Delivered))
            && let Some(row) = self.row_of(call).await?
        {
            self.end_done(call, row).await?;
        }
        Ok(())
    }

    async fn read_call(
        &mut self,
        call: &OpenCall,
        deadline_ms: u64,
        sent: &mut usize,
    ) -> Result<bool, String> {
        let status = self.status_of(&call.key).await?;
        if matches!(status, Some(QueuedState::Pending | QueuedState::Deposited)) {
            return Ok(false);
        }
        let Some(row) = self.row_of(call).await? else {
            self.close_call(call).await?;
            return Ok(false);
        };
        match status {
            Some(QueuedState::Delivered) => {
                self.end_done(call, row).await?;
                Ok(false)
            }
            Some(QueuedState::Rejected { .. }) => {
                self.end_failed(call, row).await?;
                Ok(false)
            }
            Some(QueuedState::GivenUp) => {
                self.given_up(call, row).await?;
                Ok(false)
            }
            None => {
                if *sent >= MAX_SENDS_PER_DRIVE || !self.can_start_send(deadline_ms) {
                    return Ok(false);
                }
                let again = self.send_again(call, row).await?;
                if again {
                    *sent += 1;
                }
                Ok(again)
            }
            Some(QueuedState::Pending | QueuedState::Deposited) => Ok(false),
        }
    }

    async fn given_up(&mut self, call: &OpenCall, mut row: FriendSend) -> Result<(), String> {
        if row.keep_until_secs > self.now {
            return self.end_failed(call, row).await;
        }
        row.state = SendState::Stopped;
        sends::store(self.host, &row).await?;
        self.close_call(call).await
    }

    /// The host has no status for a row marked `sent`: the drive stopped before
    /// the call, or the status was deleted. A friend that took the call already
    /// does nothing with a repeat.
    async fn send_again(&mut self, call: &OpenCall, mut row: FriendSend) -> Result<bool, String> {
        let frame = match self.outgoing(&row).await? {
            Outgoing::Frame(frame) => frame,
            Outgoing::Wait => {
                row.state = SendState::Waiting;
                row.not_before_secs = self.now.saturating_add(NOT_LISTED_WAIT_SECS);
                sends::store(self.host, &row).await?;
                self.close_call(call).await?;
                return Ok(false);
            }
            Outgoing::Drop => {
                self.drop_row(&mut row).await?;
                self.close_call(call).await?;
                return Ok(false);
            }
        };
        match self.enqueue(&row, &call.key, frame).await {
            Ok(()) => {
                self.end_if_delivered(call).await?;
                Ok(true)
            }
            Err(e) => {
                self.warnings.push(format!("friend send to {}: {e}", row.friend));
                self.end_failed(call, row).await?;
                Ok(true)
            }
        }
    }
}
