//! The calls this exchange keeps for its friends, one row each: a want to pass
//! on, or a match to tell a friend about.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::json;
use syneroym_app_host::{AppDataLayer, AppHost, types::data_layer::IndexType};
use syneroym_roym_core::{
    image::sha256_hex,
    method::exchange::{FriendRef, MatchingCounts},
    paging,
};

use crate::app::{FRIEND_SENDS, ensure_coll, get_json, idx, put_json};

/// The most want rows one friend may have.
pub(in crate::app) const MAX_WANT_ROWS_PER_FRIEND: usize = 1_000;
/// The most match rows of one friend that may be waiting or sent.
pub(in crate::app) const MAX_OPEN_MATCHES_PER_FRIEND: usize = 1_000;
/// The most finished match rows of one friend that are remembered.
pub(in crate::app) const MAX_FINISHED_MATCHES_PER_FRIEND: usize = 5_000;
const RETRY_WAIT_SECS: u64 = 86_400;
const MAX_TRIES: u32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(in crate::app) enum SendState {
    Waiting,
    Sent,
    Done,
    /// The friend refused it too often, or it could not arrive in time.
    Stopped,
}

/// Which version of a want goes to the friend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(in crate::app) enum SendWhat {
    Active,
    Paused,
    Withdrawn,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub(in crate::app) enum SendItem {
    Want {
        what: SendWhat,
        /// Set before the first send. A friend that may hold the want is told
        /// when it ends.
        sent_before: bool,
        /// A withdrawn version: its publication is gone when it is sent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        envelope: Option<String>,
    },
    Match {
        offering_intent_id: String,
        offering_record_id: String,
    },
}

/// One row of `friend_sends`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::app) struct FriendSend {
    pub friend: String,
    /// The want's intent id and the version this row is about.
    pub intent_id: String,
    pub record_id: String,
    #[serde(flatten)]
    pub item: SendItem,
    pub state: SendState,
    #[serde(default)]
    pub tries: u32,
    #[serde(default)]
    pub not_before_secs: u64,
    pub queued_at_secs: u64,
    pub keep_until_secs: u64,
}

impl FriendSend {
    pub(in crate::app) fn id(&self) -> String {
        match &self.item {
            SendItem::Want { .. } => want_row_id(&self.friend, &self.intent_id),
            SendItem::Match { offering_record_id, .. } => {
                format!("match|{}|{}|{offering_record_id}", self.friend, self.record_id)
            }
        }
    }

    /// The idempotency key of the next call for this row. A friend remembers
    /// its answer by key only, so the key changes with what is sent.
    pub(in crate::app) fn call_key(&self) -> String {
        let what = match &self.item {
            SendItem::Want { what, .. } => format!("want|{what:?}"),
            SendItem::Match { offering_record_id, .. } => format!("match|{offering_record_id}"),
        };
        let digest = sha256_hex(
            format!("{}|{what}|{}|{}", self.friend, self.record_id, self.tries).as_bytes(),
        );
        format!("fs:{}:{digest}", self.tries)
    }

    /// The row has something new to send.
    fn restart(&mut self, now: u64) {
        self.state = SendState::Waiting;
        self.tries = 0;
        self.not_before_secs = 0;
        self.queued_at_secs = now;
    }

    /// Counts a failed try. A row that fails too often is not sent again.
    pub(in crate::app) fn fail(&mut self, now: u64, counts: &mut MatchingCounts) {
        self.tries = self.tries.saturating_add(1);
        if self.tries >= MAX_TRIES {
            self.state = SendState::Stopped;
            counts.forwards_refused = counts.forwards_refused.saturating_add(1);
        } else {
            self.state = SendState::Waiting;
            self.not_before_secs = now.saturating_add(RETRY_WAIT_SECS);
        }
    }
}

pub(in crate::app) fn want_row_id(friend: &str, intent_id: &str) -> String {
    format!("want|{friend}|{intent_id}")
}

/// An open want version of this exchange, to pass on to its friends.
#[derive(Debug, Clone, Copy)]
pub(in crate::app) struct OpenWant<'a> {
    pub intent_id: &'a str,
    pub record_id: &'a str,
    pub closes_at_secs: u64,
}

pub(in crate::app) async fn ensure_sends<H: AppHost>(host: &H) -> Result<(), String> {
    ensure_coll(
        host,
        FRIEND_SENDS,
        &[
            idx("friend", IndexType::String),
            idx("kind", IndexType::String),
            idx("state", IndexType::String),
            idx("intent_id", IndexType::String),
            idx("queued_at_secs", IndexType::Numeric),
            idx("not_before_secs", IndexType::Numeric),
            idx("keep_until_secs", IndexType::Numeric),
        ],
    )
    .await
}

pub(in crate::app) async fn load<H: AppHost>(
    host: &H,
    id: &str,
) -> Result<Option<FriendSend>, String> {
    get_json(host, FRIEND_SENDS, id).await
}

pub(in crate::app) async fn store<H: AppHost>(host: &H, row: &FriendSend) -> Result<(), String> {
    put_json(host, FRIEND_SENDS, &row.id(), row).await
}

pub(in crate::app) async fn remove<H: AppHost>(host: &H, id: &str) -> Result<(), String> {
    AppDataLayer::delete(host, FRIEND_SENDS.to_string(), id.to_string())
        .await
        .map_err(|e| e.to_string())
}

/// Writes or changes the want row of each friend for this version. A row that
/// already names it stays as it is.
pub(in crate::app) async fn queue_want<H: AppHost>(
    host: &H,
    friends: &[FriendRef],
    want: OpenWant<'_>,
    now: u64,
    counts: &mut MatchingCounts,
) -> Result<(), String> {
    ensure_sends(host).await?;
    for friend in friends {
        let held = load(host, &want_row_id(&friend.address, want.intent_id)).await?;
        let row = match held {
            Some(row) if row.record_id == want.record_id => continue,
            Some(mut row) => {
                let sent_before = matches!(row.item, SendItem::Want { sent_before: true, .. });
                row.record_id = want.record_id.to_string();
                row.item = SendItem::Want { what: SendWhat::Active, sent_before, envelope: None };
                row.keep_until_secs = want.closes_at_secs;
                row.restart(now);
                row
            }
            None => {
                let filter = json!({ "friend": friend.address, "kind": "want" }).to_string();
                if paging::count(host, FRIEND_SENDS, Some(filter)).await?
                    >= MAX_WANT_ROWS_PER_FRIEND
                {
                    counts.forwards_cut = counts.forwards_cut.saturating_add(1);
                    continue;
                }
                new_want_row(&friend.address, want, now)
            }
        };
        store(host, &row).await?;
    }
    Ok(())
}

fn new_want_row(friend: &str, want: OpenWant<'_>, now: u64) -> FriendSend {
    FriendSend {
        friend: friend.to_string(),
        intent_id: want.intent_id.to_string(),
        record_id: want.record_id.to_string(),
        item: SendItem::Want { what: SendWhat::Active, sent_before: false, envelope: None },
        state: SendState::Waiting,
        tries: 0,
        not_before_secs: 0,
        queued_at_secs: now,
        keep_until_secs: want.closes_at_secs,
    }
}

/// The version that ends a want at the friends.
#[derive(Debug, Clone, Copy)]
pub(in crate::app) struct Ending<'a> {
    pub intent_id: &'a str,
    pub record_id: &'a str,
    /// `Paused` or `Withdrawn`.
    pub what: SendWhat,
    pub envelope: Option<&'a str>,
    pub closes_at_secs: Option<u64>,
}

/// Tells each friend that was sent this want, also a friend that has left the
/// list, that it ended. A row that was never sent is deleted.
pub(in crate::app) async fn end_want<H: AppHost>(
    host: &H,
    ending: Ending<'_>,
    now: u64,
) -> Result<(), String> {
    ensure_sends(host).await?;
    let filter = json!({ "kind": "want", "intent_id": ending.intent_id }).to_string();
    let rows: Vec<FriendSend> = paging::query_all(host, FRIEND_SENDS, Some(filter)).await?;
    for mut row in rows {
        if !matches!(row.item, SendItem::Want { sent_before: true, .. }) {
            remove(host, &row.id()).await?;
        } else if row.record_id != ending.record_id {
            row.record_id = ending.record_id.to_string();
            row.item = SendItem::Want {
                what: ending.what,
                sent_before: true,
                envelope: ending.envelope.map(str::to_string),
            };
            row.keep_until_secs = ending.closes_at_secs.unwrap_or(row.keep_until_secs);
            row.restart(now);
            store(host, &row).await?;
        }
    }
    Ok(())
}

/// A match to tell one friend about.
#[derive(Debug, Clone, Copy)]
pub(in crate::app) struct NewMatch<'a> {
    pub friend: &'a str,
    pub intent_id: &'a str,
    pub record_id: &'a str,
    pub offering_intent_id: &'a str,
    pub offering_record_id: &'a str,
    pub keep_until_secs: u64,
}

/// How many match rows each friend has open, read once for each job.
#[derive(Debug, Default)]
pub(in crate::app) struct MatchQueue {
    open: BTreeMap<String, usize>,
}

impl MatchQueue {
    /// Writes a row for this match, unless there is one already or the
    /// friend's share is full. Returns whether it wrote one.
    pub(in crate::app) async fn add<H: AppHost>(
        &mut self,
        host: &H,
        found: NewMatch<'_>,
        now: u64,
        counts: &mut MatchingCounts,
    ) -> Result<bool, String> {
        ensure_sends(host).await?;
        let row = FriendSend {
            friend: found.friend.to_string(),
            intent_id: found.intent_id.to_string(),
            record_id: found.record_id.to_string(),
            item: SendItem::Match {
                offering_intent_id: found.offering_intent_id.to_string(),
                offering_record_id: found.offering_record_id.to_string(),
            },
            state: SendState::Waiting,
            tries: 0,
            not_before_secs: 0,
            queued_at_secs: now,
            keep_until_secs: found.keep_until_secs,
        };
        if load(host, &row.id()).await?.is_some() {
            return Ok(false);
        }
        let open = match self.open.get(found.friend) {
            Some(open) => *open,
            None => {
                forget_oldest_finished(host, found.friend).await?;
                let filter = matches_in(found.friend, &["waiting", "sent"]);
                paging::count(host, FRIEND_SENDS, Some(filter)).await?
            }
        };
        if open >= MAX_OPEN_MATCHES_PER_FRIEND {
            self.open.insert(found.friend.to_string(), open);
            counts.forwards_cut = counts.forwards_cut.saturating_add(1);
            return Ok(false);
        }
        store(host, &row).await?;
        self.open.insert(found.friend.to_string(), open + 1);
        Ok(true)
    }
}

fn matches_in(friend: &str, states: &[&str]) -> String {
    json!({ "$and": [
        { "friend": friend },
        { "kind": "match" },
        { "state": { "$in": states } },
    ] })
    .to_string()
}

/// A forgotten row may be sent again; the other side then drops the repeat.
async fn forget_oldest_finished<H: AppHost>(host: &H, friend: &str) -> Result<(), String> {
    let filter = matches_in(friend, &["done", "stopped"]);
    let held = paging::count(host, FRIEND_SENDS, Some(filter.clone())).await?;
    if held < MAX_FINISHED_MATCHES_PER_FRIEND {
        return Ok(());
    }
    let mut rows: Vec<(String, FriendSend)> =
        paging::query_all_with_ids(host, FRIEND_SENDS, Some(filter)).await?;
    rows.sort_by_key(|(id, row)| (row.queued_at_secs, id.clone()));
    for (id, _) in rows.into_iter().take(held + 1 - MAX_FINISHED_MATCHES_PER_FRIEND) {
        remove(host, &id).await?;
    }
    Ok(())
}

/// Deletes the match rows for `friend`: all of them, or only those still
/// waiting for one of its wants.
pub(in crate::app) async fn delete_matches<H: AppHost>(
    host: &H,
    friend: &str,
    waiting_for: Option<&str>,
) -> Result<(), String> {
    ensure_sends(host).await?;
    let mut clauses = vec![json!({ "friend": friend }), json!({ "kind": "match" })];
    if let Some(intent_id) = waiting_for {
        clauses.push(json!({ "intent_id": intent_id }));
        clauses.push(json!({ "state": "waiting" }));
    }
    let filter = json!({ "$and": clauses }).to_string();
    AppDataLayer::delete_many(host, FRIEND_SENDS.to_string(), filter)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}
