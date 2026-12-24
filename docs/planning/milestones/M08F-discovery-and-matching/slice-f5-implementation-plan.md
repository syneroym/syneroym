# M08F slice F5 — Friend exchanges and close-out: implementation plan

*Reader: the developer (or AI) who carries out slice F5, the tool that reviews
this plan, and the project owner, who answers the questions in section 2.1. You
do not have the planning conversation. This plan is meant to stand alone.*

**Status: plan written 2026-12-24 by Claude Opus 5.6 (Claude Code). The owner
answered all four questions (Q1 to Q4) on 2026-12-24, each as recommended. The
plan is not reviewed yet. The implementer is DeepSeek v4.1 Flash.**

**Base.** The code links were checked on `2349d83e` (`main`, with F4 merged as
[PR #455](https://github.com/syneroym/syneroym/pull/455)). The branch is
`feat/m08f-f5-friend-exchanges-close-out`. Code links are relative to this
folder. "EM doc:N" means line N of
[the exchange and membership change doc](../../changes/roym-exchange-membership/change.md),
"VX doc:N" line N of [the value exchange change doc](../../changes/roym-value-exchange/change.md)
and "IM doc:N" line N of [the intent matching change doc](../../changes/roym-intent-matching/change.md),
all on this base.

**Dependencies.** [task.md](task.md), "Slices": F5 needs "F4, M08A `call-all`".
[status.md](status.md) shows F0 to F4 "Merged". M08A is done.

**Change docs.** task.md names five for M08F, and the prompt names the same
five. No other change doc is needed. Who owns what:

- The **EM doc** owns the friend settings, the search path, the limits, the
  answer sizes, the wire methods and EM-19, EM-33 to EM-38 and EM-42.
- The **VX doc** owns the federation rules, VX-33 to VX-36.
- The **IM doc** owns the matching rules, IM-12 and IM-13.
- The **intents doc** and the **agreements doc** are `done`. F5 changes no
  signed record and nothing in a deal. It writes nothing in them.

**Size and PR.** About 85 files. Q4 proposes one PR with four stages.

**Extra points.** The prompt's field for extra points was "none".

## 0. Read first, and the rules

- `AGENTS.md`, all of it. The rules this slice touches most:
  - Function length (100 lines), match arms (about 10 lines), file size (800
    lines). Five files that F5 must touch are close to the limit (section 7.4).
  - Module layout: `<name>.rs` beside `<name>/`, never `mod.rs`.
  - Imports: types by `use`, functions through their parent module. Grep your
    added lines for `::` chains before each commit.
  - Comments explain why. They never name a plan, a slice, a question or a
    review finding. Run `python3 .github/scripts/check-planning-refs.py`.
  - Reuse the harnesses: `TestHost`, the parity harness, `SubstrateTestContext`
    and `common/{roym,roym_exchange,roym_want,roym_wait,roym_mailbox}.rs`.
  - The ratchet, demo, living-docs and deferred-backlog rules.
- [session-strategy.md](../../session-strategy.md) and [task.md](task.md).
- The EM doc parts that F5 builds: "One query" (EM doc:348-360), "One search
  path" (EM doc:362-395), "The home exchange" (EM doc:462-468), "Matching at the
  exchange" (EM doc:470-487), "Friend exchanges" (EM doc:525-535), the wire
  table (EM doc:537-553), "First values" (EM doc:555-592), "Security notes"
  (EM doc:607).
- The VX doc, "Federation" (VX doc:523-540).
- The reviews in this folder. Section 7.3 says how this plan uses them.

### Terms used in this plan

| Term | Meaning |
| --- | --- |
| Friend exchange | An exchange that this exchange's owner put on its friend list. The list has a direction: A can list B while B does not list A. |
| Forwarding exchange | The exchange that passes a search or a want to its friends. |
| Own page | The results that an exchange finds in its own index. |
| Friend part | What one friend answered, inside the forwarding exchange's answer. |
| Forwarded search | An `exchange.search` call from one exchange to another. |
| Forwarded want | A want that a friend keeps only to find matches for it. |
| `call-all` slot | One of the 4 permits a node has for guests that wait in a `proxy.call-all` batch ([sandbox.rs:117](../../../../crates/core/src/config/sandbox.rs#L117)). |
| Queued call | A call the host keeps and sends again until it is delivered or its time ends (`AppQueued::enqueue_tracked`). |
| Drive | `exchange.drive`, the exchange's periodic work. |
| Labeler | The code that decides the membership label of a result from the evidence its source sent ([trust.rs:86](../../../../crates/roym_federated_query/src/trust.rs#L86)). |

## 1. What F5 does, in one paragraph

An exchange gets a list of 0 to 4 friend exchanges. When a person searches, each
of their exchanges also asks its friends, once and no further. It answers with
its own results first and its friends' results after them. The person's node
checks every result itself, and shows where each one was found. A friend that is
slow, busy or off is named, and the person can search it directly. When a want
is published, the exchange also gives it to its friends. A friend keeps the want
until it closes, looks for matching offerings, and sends each match back. The
exchange then notifies the wanter. Limits keep one busy or hostile caller from
using up a node. At the end, M08F closes.

## How this is shown to an end user

- Alice uses one exchange, the one in her own town. She opens **Exchanges** and
  searches for a cotton kurta.
- Nobody in her town sells one. She still sees a kurta. The card says it was
  found at Bob's exchange, through her own exchange.
- If Bob's exchange is switched off, her search still works. A line says that
  Bob's exchange did not answer. A button lets her search it directly.
- She can untick **Also search friend exchanges** when she wants only her own.
- She writes a want for a kurta and publishes it to her exchange. The screen
  says that her exchange also passes wants to Bob's exchange.
- Later a tailor puts a matching kurta on Bob's exchange. Alice gets a match in
  her **Matches** tab. If she closes her want, no more matches come.

How a developer can see it work:

- `roymctl roym exchange serve --friend <address>=<label>` sets a friend.
  `roymctl roym exchange find --text kurta` prints each hit with its exchange,
  and one line for each friend.
- `mise run demo` runs the new story `95-roym-friend-exchange.spec.ts`.
- `cargo nextest run -p syneroym-substrate --test roym_friend_exchanges_e2e`
  runs a search and a match across two real nodes.

## 2. Points for the owner

### 2.1 Questions

**Q1. How much time does a friend get, and how often may an exchange ask its friends?**

The change doc has first values: a base time of 1 000 ms, 700 ms more for a hop,
and one forwarded search a second. It asked this plan to measure
(EM doc:387). Measured on 2026-12-24, on the release WASM build, on this Mac:

| What | Time |
| --- | --- |
| An exchange's own search: 200 offerings, 8 authorities, T18 | 0.21 s (F1b recorded 0.7 s) |
| The client's whole check of one full page, 8 sources | 0.10 s |
| Time kept for that check (`DISPATCH_HEADROOM_MS`) | 3.0 s |

With the first values, a friend gets 1 000 ms minus the forwarding exchange's own
search. That is 790 ms at best and 300 ms when the search takes 0.7 s. The
friend's own search needs 0.2 to 0.7 s, plus the network. So good friends would
often be named "did not answer in time". Also, a search without friends would get
1 000 ms, where it has 1 700 ms today.

- (a) Keep the first values.
- (b) Raise the base time to 1 700 ms and lower the time kept for checking from
  3 000 to 2 300 ms. The hop time stays 700 ms. The rule still holds:
  1 700 + 700 + 250 + 2 300 = 4 950 ms, under the 5 000 ms limit. A friend gets
  1 000 to 1 490 ms. A search without friends keeps today's 1 700 ms. The kept
  2 300 ms is still about 20 times the measured check time. A forwarded search
  can then hold a `call-all` slot for up to 1.75 s, so the exchange starts at
  most one forwarded search in each **2** seconds, not one in each second. At
  most 2 of the node's 4 slots are then used by forwarding. The drive and the
  person's own search each still have one.
- (c) As (b), but keep one start each second. Then 3 of 4 slots can be used for a
  short time, and the owner's own search may be refused as busy.

**Recommendation: (b).** The cost is that a second person who searches in the
same 2 seconds gets only the exchange's own results, and a line that says the
friends are busy.

Owner answer: (b), 2026-12-24 (D-EM-31).

**Q2. Which wants go to friend exchanges, and does the person know?**

IM-12 says "an exchange forwards a want". But a match only leads to a
notification, and only a want with an `inbox_address` can be notified (EM-42,
rule 1).

- (a) Forward only a want that has an `inbox_address`: a want whose
  **notify me** box is ticked, which is the default. The publish screen names the
  friends of each exchange, so the person knows before they publish.
- (b) Forward every want.

**Recommendation: (a).** Forwarding a want that nobody can be told about only
gives its text to more nodes.

Owner answer: (a), 2026-12-24 (IM doc, "Deviations").

**Q3. When an owner adds a friend, are the wants already on the exchange sent too?**

- (a) No. Only want versions published after that are sent. The Hub says so next
  to the friends list. A backlog row records it.
- (b) Yes. Saving the settings starts a job that sends every open want.

**Recommendation: (a).** (b) needs a new resumable job that can queue thousands
of sends, for something an owner does a few times a year.

Owner answer: (a), 2026-12-24 (IM doc, "Deviations").

**Q4. One pull request or two?**

- (a) One branch and one PR
  ([PR #456](https://github.com/syneroym/syneroym/pull/456)) with four stages.
  `mise run verify` passes at the end of each stage. F2, F3 and F4 were done like
  this.
- (b) Two PRs: forwarded search first, then forwarded wants and the close-out.

**Recommendation: (a).** The stages are separate commits, so a reviewer can still
read them one at a time. The friends list belongs to both halves.

Owner answer: (a), 2026-12-24 (D-EM-32).

### 2.2 Points found while reading

1. **The answer sizes in the change doc add up to exactly the limit.** An own
   page of 384 KiB plus 4 parts of 96 KiB is 768 KiB (EM doc:393). Nothing is left
   for the friend report, the friend list and the source names. D-F5-5 fixes this.
2. **A refused queued call to `exchange` would look delivered.** `exchange`
   answers a refusal as a normal answer with an `error` in it
   ([guest.rs:49](../../../../crates/roym_exchange/src/guest.rs#L49),
   [native.rs:44](../../../../crates/roym_exchange/src/native.rs#L44)), and the host then records
   "delivered" ([outbox_forwarding.rs:196](../../../../crates/router/src/proxy/outbox_forwarding.rs#L196)).
   So a friend that refuses a want would look like a friend that has it. `inbox`
   already uses `handle_wire_invoke` for this reason
   ([dual_build.rs:45](../../../../crates/roym_core/src/dual_build.rs#L45)). D-F5-9 uses it for the
   two new methods only.
3. **The withdrawal sender has that same fault today, outside F5.** It reads
   "delivered" as "taken" ([withdrawals.rs:154](../../../../crates/roym_exchange/src/app/drive/withdrawals.rs#L154)),
   but it calls `exchange.publish`, whose refusals are normal answers. F5 does not
   change `exchange.publish`, because the Hub and `roymctl` read its refusals.
   A backlog row records it (section 8).
4. **A search can add an exchange to the person's list by itself.**
   `mark_source_ok` creates the row when there is none
   ([client_runs.rs:167-182](../../../../crates/roym_exchange/src/app/client_runs.rs#L167)). So
   **First matches** for a want puts an exchange back after the person removed it.
   With friends, the same code would add strangers' exchanges. S5 fixes it: a
   search only updates a row that exists.
5. **The reason in one comment is old.** The comment on `FIND_SOURCE_TIMEOUT_MS`
   says the exchange's own 5 s limit runs while it waits
   ([exchange.rs:38-45](../../../../crates/roym_core/src/exchange.rs#L38)). The host now gives that
   time back ([epoch_budget.rs:46](../../../../crates/sandbox_wasm/src/engine/epoch_budget.rs#L46)).
   The 5 s limit still holds, for another reason: `web` waits for `exchange.find`
   with a plain call ([app.rs:317](../../../../crates/roym_web/src/app.rs#L317)), and that time is
   not given back. S1 replaces the constant and its comment.
6. **The hourly limit is taken before the input is read**
   ([app.rs:217-227](../../../../crates/roym_exchange/src/app.rs#L217)). 60 forwarded searches a
   minute is 3 600 an hour, more than the 600 for one caller. D-F5-6 counts them
   apart, as D-EM-22 asks.
7. **The minute counters would never be deleted.** `delete_old_counters` knows only
   hour and day buckets ([wire_slot.rs:292](../../../../crates/roym_core/src/wire_slot.rs#L292)). A
   minute bucket number is always larger than the current hour's number, so it
   would always look new.
8. **The data layer has no conditional write, only `create`.** The change doc asks
   for "a conditional write on one `node_state` row" (EM doc:531). `create` fails
   when the id exists ([wire_slot.rs:90](../../../../crates/roym_core/src/wire_slot.rs#L90)).
   D-F5-7 uses one row for each time step.
9. **A friend's match cannot pass the send check of F4.** `recheck_row` needs the
   matched offering in this exchange's own `publications`
   ([notify_queue.rs:639](../../../../crates/roym_exchange/src/app/drive/notify_queue.rs#L639)). A
   friend's offering is not there.
10. **The first exchange in `sources` is chosen by address, not by merge order**
    ([merge.rs:203-209](../../../../crates/roym_federated_query/src/merge.rs#L203)). `home_exchange`
    and `found_at` use that first one. With friends it must be the person's own
    exchange before the friend (EM doc:466).
11. **A re-run of `roymctl roym exchange serve` clears the friends.** It sends full
    settings without `friends` ([exchange.rs:396](../../../../apps/roymctl/src/commands/roym/exchange.rs#L396)).
12. **A note from the F4 review for F5.** The inbox does not compare
    `source_exchange` with the caller. For a friend's match they are different on
    purpose. D-F5-13 gives the rule.

### 2.3 Deviations the implementer writes

The owner's answers are already written: D-EM-31 and D-EM-32 in the EM doc, and
the two IM-12 rows in the IM doc. Do not write them again.

Into the **EM doc**, "Deviations", under "Written while building M08F F5":

- The own page of a forwarding exchange is at most 352 KiB, not 384 KiB (D-F5-5).
- A friend cuts its own answer to 96 KiB. The forwarding exchange does not cut it
  (D-F5-5).
- A result names its exchanges in one list, `sources`, not in `source` (D-F5-3).
- Each friend part carries its own `memberships`; the answer has no single list
  (D-F5-4).
- `friends` holds the address and the label, not only the routing id (D-F5-2).
- The outcome words gain `not-started` (D-F5-2).
- The exchange-wide limit is one row for each time step (D-F5-7).
- Forwarded wants are in `forwarded_wants`, and waiting friend calls are in
  `friend_sends`. There is no `standing_wants` collection (D-F5-8, D-F5-10).
- A forwarding exchange checks a friend's match before it uses it (D-F5-12).

Into the **IM doc**, "Deviations":

- IM-13: an exchange that hides or unpublishes a want cannot tell its friends,
  because it holds no signed withdrawal. It ignores their matches (D-F5-14).

Into the **VX doc**: nothing expected.

## 3. What F5 meets

### 3.1 Criteria, per change doc

**Exchange and membership doc** (EM doc:142, 159-166).

| Id | What F5 builds | Step | Tests (section 7.1) |
| --- | --- | --- | --- |
| EM-19 | the worst case again, now with full friend parts: still at most 70 envelope checks for one `find` | S5, S6 | T10, T11, T14 |
| EM-33 | 0 to 4 friends; a verified caller's first page goes to every friend not in `visited`, in one batch, with `hops` one lower; own results first, then friends in turn; at most 10 from each friend | S2 to S4 | T1, T4, T6, T7 |
| EM-34 | `hops: 0` or none: own index only; `max_hops`; `budget_ms` is lowered; a bad `visited` gives `-32602` | S2, S4 | T2, T3, T5 |
| EM-35 | a slow friend is left out and named; the exchange answers before its caller's time ends | S4 | T8, T32 |
| EM-36 | friends in `exchange.info` and in every search answer; an anonymous caller gets the list and no forwarding; the client can browse a friend | S2, S4, S7 | T5, T9, T28 |
| EM-37 | 60 a minute for one forwarding exchange, 30 a minute for one caller, one start in each time step for the whole exchange | S3, S4 | T12, T13, T15 |
| EM-38 | `exchange.forward-want` and `exchange.forwarded-match` only from a friend; a withdrawn version removes the want | S9 to S11 | T16 to T23 |
| EM-42 | the friend half of the default policy: the want goes once to each friend | S10 | T18, T24 |

**Value exchange doc** (VX doc:197-200).

| Id | What F5 builds | Step | Tests |
| --- | --- | --- | --- |
| VX-33 | one answer with own and friends' results; each names its exchange; signatures unchanged; the client verifies | S4, S5 | T6, T10, T32 |
| VX-34 | the hop count, lowered by each exchange, and the list of passed exchanges | S2, S4 | T2, T5 |
| VX-35 | a friend that does not answer in time is left out and named | S4 | T8, T32 |
| VX-36 | the client can search a friend directly | S7 | T9, T28 |

**Intent matching doc** (IM doc:81-82).

| Id | What F5 builds | Step | Tests |
| --- | --- | --- | --- |
| IM-12 | a want goes once to each friend, is kept until its close time, and is never sent on; matches come back and the wanter is notified | S9 to S12 | T16 to T22, T33 |
| IM-13 | the friend half: a withdrawn version or the close time ends matching at the friend | S9 to S11 | T19, T20, T33 |

F5 also closes the milestone (S14).

### 3.2 Schema versions

| Service | Now | F5 | Reason |
| --- | --- | --- | --- |
| `exchange` | 12 ([app.rs:55](../../../../crates/roym_exchange/src/app.rs#L55)) | 13 | the exported settings gain `max_hops` |
| `membership`, `inbox`, `catalog`, all others | — | no change | nothing stored changes |

The product is not released. There is no migration. A stored settings row without
`max_hops` reads as the default 1. A version 12 bundle is refused, as before.
`forwarded_wants` and `friend_sends` are node-local work and are not exported.

## 4. Behaviour-change audit

| # | Change | Who sees it |
| --- | --- | --- |
| B1 | `exchange.search` reads `hops`, `budget_ms` and `visited`. Today it ignores them ([exchange.rs:308](../../../../crates/roym_core/src/method/exchange.rs#L308)). A `visited` with more than 8 entries, or with one that is not a `did:key`, is refused: `-32602`, `data.code = "visited"` | other nodes |
| B2 | The search answer gains optional fields: `source`, `friends`, `parts`, and `sources` on a result. `shop.browse` uses the same type ([output.rs:13](../../../../crates/roym_core/src/browse/output.rs#L13)) and never fills them, so its JSON does not change | other nodes, the Hub |
| B3 | A first-page search from a verified or same-node caller with `hops` of 1 or more makes calls to other nodes. Until now the server half made none for a search | friends, the node |
| B4 | A forwarding exchange's own page is at most 352 KiB. Without forwarding it stays 768 KiB | the client |
| B5 | A forwarded search (D-F5-6) is answered within 96 KiB and is counted by the minute, not in the 600-an-hour slot | friend exchanges |
| B6 | `exchange.info` gains `friends` | everyone |
| B7 | New wire methods `exchange.forward-want` and `exchange.forwarded-match`, `VerifiedOnly`. Refusals of these two reach the sender as refusals. All other `exchange` answers keep their form | friend exchanges |
| B8 | `exchange.find` takes `hops` (0 or 1, default 1), also for `exchange.find-for-want`. The default changes what every client does: a search now also reaches friends of the person's exchanges | the person, friends |
| B9 | Each `find` outcome gains `parts`. Each `HitSource` may gain `via` | the Hub, `roymctl` |
| B10 | `sources[0]` of a hit is the first exchange in merge order. Until now it was the lowest address. This can change `home_exchange` and `found_at` for a hit found at two exchanges | deals |
| B11 | The wait for one source with `hops: 1` rises from 1.7 s to 2.4 s (Q1) | the person |
| B12 | A search updates only exchanges that are on the person's list (point 2.2-4) | the person |
| B13 | `exchange.set-settings` takes `max_hops`, and refuses a duplicate friend, its own address and a label over 64 bytes (`data.code`: `duplicate-friend`, `own-address`, `friend-label`) | the owner |
| B14 | A published want with an `inbox_address` is sent to each friend, and a withdrawn version too | friends, the wanter |
| B15 | `exchange.info.matching` gains `forwards_cut` and `forwards_refused` | everyone |
| B16 | `exchange.drive` gets one more step, and may use up to 2 s for one call to a friend that is off | the node |
| B17 | The match card and the hit card name both exchanges when they differ | the person |
| B18 | `roymctl roym exchange serve` keeps the stored friends when no `--friend` is given | the operator |

**Not changed:** every signed record; `shop.browse`; `exchange.browse-source`,
which sends no `hops` and so reads one exchange's own index
([browse_ops.rs:464](../../../../crates/roym_exchange/src/app/browse_ops.rs#L464));
`exchange.publish`; `inbox.notify` and its checks; the publishing policy;
`membership`; the 600-an-hour slot of every other call; anonymous searches, apart
from the friend list; the deal flow. No WIT file changes, and no manifest changes:
the wake events and `depends_on` in `roym.toml` stay as they are.

**Every caller of `exchange.search` today:** the federated library
([gather.rs:31](../../../../crates/roym_federated_query/src/gather.rs#L31)), `browse_source`,
`roymctl` through `exchange.find` and `exchange.browse-source`, and the tests.
**Every reader of `sources[0]`:** the Hub at
[exchanges.ts:517](../../../../crates/roym_web/ui/src/screens/exchanges.ts#L517), `:687`, `:714` and
[want_hit.ts:91](../../../../crates/roym_web/ui/src/exchanges/want_hit.ts#L91), `:108`.
**Every writer of the exchange settings:** the Hub at
[synorg_exchange.ts:213](../../../../crates/roym_web/ui/src/screens/synorg_exchange.ts#L213),
[synorg.ts:197](../../../../crates/roym_web/ui/src/screens/synorg.ts#L197) and
[synorg_authorities.ts:77](../../../../crates/roym_web/ui/src/screens/synorg_authorities.ts#L77),
`roymctl`, and the test helpers. Each one must keep `friends` and `max_hops`.

## 5. Decisions this plan makes

The numbers in this section follow the owner's answers: Q1 (b), Q2 (a), Q3 (a).

**D-F5-1. Constants** in [roym_core/src/exchange.rs](../../../../crates/roym_core/src/exchange.rs#L24):

| Constant | Value |
| --- | --- |
| `BASE_MS` | 1 700 |
| `HOP_MS` | 700 |
| `MAX_HOPS` | 1 |
| `MIN_FORWARD_MS` | 200 |
| `DISPATCH_HEADROOM_MS` | 2 300 (today 3 000) |
| `MAX_VISITED` | 8 |
| `MAX_PART_RESULTS` | 10 |
| `FORWARD_GAP_SECS` | 2 |
| `FORWARDED_PER_MINUTE` | 60, for one forwarding exchange |
| `FORWARD_PER_CALLER_MINUTE` | 30, for one caller |
| `OWN_PAGE_FORWARD_BYTES` | 352 KiB |
| `FRIEND_PART_BYTES` | 96 KiB |
| `MAX_FORWARDED_WANTS` | 1 000, for one forwarding exchange |

`FIND_SOURCE_TIMEOUT_MS` goes. A function `find_budget_ms(hops)` answers
`BASE_MS + hops × HOP_MS`.

**D-F5-2. Wire types.** All new fields have `#[serde(default)]`. The optional ones
in an answer also have `skip_serializing_if`.

- `SearchInput { query, hops: Option<u8>, budget_ms: Option<u32>, visited: Vec<String> }`.
- `BrowseOutput` gains `source: Option<String>`, `friends: Vec<FriendRef>` and
  `parts: Vec<SearchPart>`.
- `SearchPart { source, outcome, next_cursor, memberships, parts }`. `parts` stays
  empty while `MAX_HOPS` is 1.
- `PartOutcome`: `ok`, `timed-out`, `not-found`, `refused`, `rate-limited`,
  `unreadable`, `not-started`. The last word means that this node refused to start
  the batch. The client already has that word for its own calls
  ([browse.rs:103](../../../../crates/roym_core/src/browse.rs#L103)). A word that a client does not
  know reads as `refused` (`#[serde(other)]`).
- `ExchangeInfoOutput.friends: Vec<FriendRef>`. The type exists
  ([exchange.rs:212](../../../../crates/roym_core/src/method/exchange.rs#L212)). The label lets the
  Hub show a name instead of a DID.

**D-F5-3. `sources` on a result.** `BrowseResult` gains `sources: Vec<String>`, the
exchanges that hold this same version, in merge order. An empty list means "the
exchange that answered". When the own page and a friend have the same record id,
the own copy stays and the friend's address is added. When a friend has another
version of the same intent, both stay, and the client chooses the newest, as it
does today across sources. The names are the forwarding exchange's claim. The
client accepts a name only when it is the answering exchange or one of its `parts`.

**D-F5-4. Evidence stays with its exchange.** Each part carries its own
`memberships`. The labeler keeps evidence apart by source, so that one exchange
cannot decide the label of another exchange's result (F1a review, R2). One merged
list would undo that. The client adds a friend part under the key
`<exchange>><friend>`, so an exchange that is both the person's own and a friend
keeps two sets.

**D-F5-5. Answer sizes.**

- `fill_exchange_page` takes a `PageCap { bytes, keep_first }`. Today the cap is
  fixed ([page.rs:96](../../../../crates/roym_core/src/browse/page.rs#L96)). Existing callers pass
  768 KiB and `keep_first: true`.
- An exchange that will forward builds its own page with 352 KiB. The other 32 KiB
  of its share holds `friends`, `parts` and the `sources` names.
- **The friend cuts its own part.** It answers a forwarded search within 96 KiB, so
  its cursor names the last result it really sent. If the forwarding exchange cut
  the part, the cursor would skip results. The friend passes `keep_first: false`: a
  result that alone is over the cap is left out.
- The forwarding exchange asks for `page.size` of at most 10 and
  `thumbnails: false`. It refuses a part over 96 KiB plus the frame, or with more
  than 10 results, as `unreadable`.

**D-F5-6. What counts as a forwarded search, and the counters.** A call is a
forwarded search when `visited` is not empty and its last entry is the verified
caller's own DID. It is counted under `min:fwd:<slot>`, 60 a minute, in place of
the hour slot. Any other verified search keeps the 600-an-hour slot, whatever its
`visited` says. A stranger can add its own DID to get the higher limit. That gives
it nothing new: a search with no identity is not counted at all today, and a
forwarded search only reads the own index. The caller limit for forwarding uses
`min:out:<slot>`, or `min:out:internal` for a same-node caller.
`wire_slot::Window` gains `Minute`, and the counter prune learns the prefix
`count:min:`.

**D-F5-7. The exchange-wide gap.** Just before the batch, the exchange creates the
row `forward-start:<now / FORWARD_GAP_SECS>` in `node_state` with `create`. If the
row exists, another search took this time step, and every friend is named
`rate-limited`. The row's field is `forward_step`, not `at_secs`, so that the prune
does not delete the retention marker
([publication_ops.rs:534](../../../../crates/roym_exchange/src/app/publication_ops.rs#L534)). The
drive deletes old rows. The step is taken after the own search, not before, so the
gap is between the batches that hold a slot.

**D-F5-8. The friend's store, `forwarded_wants`.** The key is
`sha256(<forwarder>|<intent_id>)`. A row holds the forwarder, `intent_id`,
`record_id`, `issued_at_secs`, `issuer`, `status`, `closes_at_secs`, `categories`
in the `|a|b|` form of the search index, the want's query and `received_at_secs`.
It holds no envelope, because a friend never sends the want on. A withdrawn version
keeps a small row with `status: withdrawn` until the close time. Queued calls can
arrive in the wrong order, and that row stops an old version from coming back.
`marks::check_not_stale` ([marks.rs:46](../../../../crates/roym_exchange/src/app/publication_ops/marks.rs#L46))
gets a small input type, so both stores use one rule. The search reads only
`search_index`, so a forwarded want can never appear in a search.

**D-F5-9. The two new methods.** Both are `VerifiedOnly`, count in the 600-an-hour
slot and check that the caller is on this exchange's friend list. Refusal codes:
`no-exchange`, `not-a-friend`, `not-a-want`, `want-closed`, `too-many-wants`, and
for a match `want-unknown`, `not-a-match`, `too-many-matches`, `source-mismatch`.
Both builds of `exchange` change from `handle_invoke` to `handle_wire_invoke`, with
a table `QUEUED_WIRE` that holds only these two methods. They are not in the
`web` router.

**D-F5-10. One queue for calls to friends, `friend_sends`.** A row has a kind
(`want` or `match`), the friend, the intent ids, the record id, `state`, `tries`,
`not_before_secs` and `retry_until_secs`. A row for a withdrawn want also holds the
signed envelope, because the publication is deleted at that moment
([publication_ops.rs:442](../../../../crates/roym_exchange/src/app/publication_ops.rs#L442)). Other
rows read the envelope from `publications` when they are sent, after a listed check.

- It uses `queued::enqueue` ([queued.rs:14](../../../../crates/roym_exchange/src/app/drive/queued.rs#L14))
  with `deposit_first: false`. `exchange` has no mailbox.
- `retry_until_secs` is the want's close time, at most 30 days.
- A refused call is tried again after 24 hours, at most 5 times. The usual reason is
  that the other owner has not added this exchange yet.
- At most 5 000 rows. Over that a row is not written and `forwards_cut` rises.
- A finished row stays until the want closes, at most 30 days. It stops a second
  send of the same version and is the proof that this friend got this want.

**D-F5-11. The place in the drive.** The step runs after the withdrawals and before
the feed reads ([drive.rs:64](../../../../crates/roym_exchange/src/app/drive.rs#L64)). A first try to
a node that is off can take 2 s
([proxy.rs:99](../../../../crates/router/src/proxy.rs#L99)). So the step starts at most 2 sends,
and none later than 1 s after the drive began. The worst end is 3 s, inside the 5 s
of the wake. A row is tried once and then belongs to the host's queue, so the step
always gets shorter, and `again` cannot run for ever. An error becomes a warning and
a wait on that row, never a stop.

**D-F5-12. A friend's match is checked before it is used.** The forwarding exchange
verifies one envelope and requires: this friend was sent this want; the want is
still listed here; the matched record is an active offering of another person; and
`matching::pair` ([matching.rs:50](../../../../crates/roym_core/src/matching.rs#L50)) says it matches
the **current** want. So a friend cannot use the wanter's exchange to send unrelated
offerings, and an edited want gets no old match. At most 50 matches for one want
version from one friend. The queue row then holds the envelope
(`matched_envelope: Option<String>`), and the send check skips the two reads of the
offering when it is there.

**D-F5-13. Whose name is shown.** `inbox.notify` keeps its checks. `source_exchange`
is the friend, where the offering is published, and it becomes the deal's
`found_at`. The inbox already stores the verified sender as `caller`
([inbox.rs:82](../../../../crates/roym_core/src/method/inbox.rs#L82)). When the two differ, the Hub
shows both: "Found at B, sent by A". So an exchange cannot use another exchange's
name without its own name next to it. For `exchange.forwarded-match`, the
`source_exchange` must be the caller.

**D-F5-14. A want that leaves without a signed withdrawal.** A hide, an unpublish or
a suspension gives the exchange nothing signed to send. The friend keeps the want
until its close time. The forwarding exchange refuses the friend's matches
(`want-unknown`), and the drive drops queued rows for it.

**D-F5-15. The client.** `exchange.find` takes `hops` and refuses more than
`MAX_HOPS`. It calls each source with `budget_ms = find_budget_ms(hops)` and the same
call timeout. It sends an empty `visited`, so no exchange learns which other
exchanges the person uses. A copy from the exchange itself goes before a copy
through a friend. The merged page keeps the limit of 50 shown and 20 refused.

**D-F5-16. No probe when a friend is saved.** The friend may be off, and nothing
depends on its answer. The Hub has a **Check** button that calls
`exchange.probe-info`.

**D-F5-17. `max_hops: 0`** stops forwarded searches only. Wants still go to friends,
because `max_hops` counts hops of a search. The Hub text says so.

**What waits.** More than one hop; sending existing wants to a new friend; telling a
friend about a hide; other want-reach policies.

**Where the new code goes** (all under `crates/`):

| New file | Holds |
| --- | --- |
| `roym_core/src/method/exchange/friends.rs` | `SearchPart`, `PartOutcome`, the two inputs, the friend checks |
| `roym_core/src/browse/merge_parts.rs` | the pure merge of an own page and friend parts |
| `roym_federated_query/src/forward.rs` | the batch to friends and the size and parse checks |
| `roym_exchange/src/app/forward_search.rs` | budget, `visited`, permits, `wire_limits` |
| `roym_exchange/src/app/friends/{wants,matches}.rs` | the two wire methods |
| `roym_exchange/src/app/drive/friend_sends.rs` | the queue and its polling |
| `roym_exchange/src/app/matching_jobs/forwarded.rs` | the match job of a forwarded want |
| `roym_exchange/src/app/drive/notify_queue/{poll,recheck}.rs` | moved out of `notify_queue.rs` |
| `roym_web/ui/src/screens/synorg_friends.ts` | the friends editor |
| `roym_web/ui/src/exchanges/{hit_card,friend_parts}.ts` | the moved hit card, the friend lines |

`cargo xtask check-outbound-calls` allows calls to other nodes only in
`roym_exchange`, `roym_obligation` and `roym_federated_query`
([outbound_calls.rs:14](../../../../xtask/src/outbound_calls.rs#L14)). All new calls
are in the first and the third.

## 6. Step-by-step changes

Each step builds, and its tests pass, before the next one starts. Each stage ends
with a full `mise run verify`. Commit after each step.

### S0. Checks before code

1. Done on 2026-12-24: the owner's answers to Q1 to Q4 are in section 2.1, in the
   EM doc (D-EM-31, D-EM-32) and in the IM doc ("Deviations").
2. Run `mise run build:roym` and the Hub build. Fill the baseline column of the
   second table in section 7.4.
3. Run the two measurements of Q1 again and write the numbers in section 7.4:
   `find_ceiling_measure_fits_dispatch_headroom`
   ([exchange_find.rs:465](../../../../crates/roym_web/tests/dual_build_parity/exchange_find.rs#L465))
   and T18 ([exchange_status_remote_load.rs](../../../../crates/roym_web/tests/dual_build_parity/exchange_status_remote_load.rs)).
   **Stop and ask the owner** if the own search takes more than 1 s.
4. Check that the call target of a friend and the caller DID that the friend sees are
   the same `did:key`. F4's inbox allow-list depends on the same fact. D-F5-6, D-F5-9
   and the friend check depend on it. S9's first parity test proves it.

### Stage 1: forwarded search (S1 to S6)

**S1. Constants and the minute counter.** (`roym_core`, `roym_federated_query`)

- Add the constants of D-F5-1. Remove `FIND_SOURCE_TIMEOUT_MS`. Its users call
  `find_budget_ms(0)`, which is 1 700 as today:
  [gather.rs:43](../../../../crates/roym_federated_query/src/gather.rs#L43),
  [find.rs:54](../../../../crates/roym_federated_query/src/tests/find.rs#L54).
- The new comment gives the real reason for the limit (point 2.2-5).
- `find_time_fits_the_real_sandbox_defaults`
  ([exchange_publish.rs:247](../../../../crates/roym_web/tests/dual_build_parity/exchange_publish.rs#L247))
  checks `waves × (find_budget_ms(MAX_HOPS) + 250) + DISPATCH_HEADROOM_MS` against
  the real sandbox default.
- `wire_slot`: `Window::Minute`. One function answers the window for a counter key,
  and `delete_old_counters` uses it: `count:day:`, `count:min:`, else hour.
- Tests: T12.

**S2. Settings, info and wire types.** (`roym_core`, `roym_exchange`)

- New `method/exchange/friends.rs` with the types of D-F5-2 and the two inputs. The
  wire types must not use `deny_unknown_fields`.
- `ExchangeSettings.max_hops: u8`, with a serde default of 1. `validate()`
  ([exchange.rs:242](../../../../crates/roym_core/src/method/exchange.rs#L242)) checks 0 to
  `MAX_HOPS`, duplicate friends and the label length. `set_settings` checks the own
  address, because only it knows that address.
- `ExchangeSettingsInput` ([synorg.rs:36](../../../../crates/roym_exchange/src/app/synorg.rs#L36))
  gains `max_hops: Option<u8>`. When it is absent, the stored value stays.
- `info` fills `friends`. `SCHEMA_VERSION` becomes 13.
- `SearchInput::check_visited()` returns the refusal of B1.
- A plain `exchange.search` fills `source` and `friends` for every caller. It does
  not forward yet.
- Update the golden files in `crates/roym_web/tests/method_shapes/`:
  `exchange_browse`, `exchange_info_with_synorg`, `exchange_probe_info_with_synorg`,
  `exchange_settings_found`, `exchange_set_settings`, `exchange_export`.
  `shop_browse.json` must **not** change.
- Tests: T1, T2, and the shape half of T27.

**S3. The counters before a search.** (`roym_exchange`)

- New `forward_search.rs` with `wire_limits(host, request, caller)`. `invoke` calls it
  in place of the block at [app.rs:216-227](../../../../crates/roym_exchange/src/app.rs#L216). It
  reads `params.visited` only when the method is `exchange.search`. Bad JSON there is
  not an error here: the call counts as an ordinary one, and the method refuses it.
- `take_forward_permit(host, now)` creates the row of D-F5-7. An id that already
  exists answers "busy". Any other store error also answers "busy" and does not fail
  the search.
- The drive deletes `forward-start:` rows older than the current step, next to
  `prune_wire_slot_counters` ([drive.rs:36](../../../../crates/roym_exchange/src/app/drive.rs#L36)).
- Tests: T13, T15.

**S4. Forward the search.** (`roym_core`, `roym_federated_query`, `roym_exchange`)

- `fill_exchange_page` takes the `PageCap` of D-F5-5.
- `merge_parts` is a pure function: own page and parts in, one result list out. Own
  results first, then one from each friend in turn, in the order of the friend list.
- `roym_federated_query::forward`: one `call_all` with one request for each friend.
  It reuses `execute_and_parse` and `parse_single_response`
  ([gather.rs:51](../../../../crates/roym_federated_query/src/gather.rs#L51)). `idempotent: false`,
  because the router tries an idempotent call again
  ([router.rs:452](../../../../crates/router/src/proxy/router.rs#L452)) and the time is already
  short. Errors map to `PartOutcome`. A refusal with the message `rate-limited` is
  `rate-limited`. A batch that did not start is `not-started`.
- The order in `exchange.search`:
  1. Note the start time. Check the query and `visited`.
  2. Decide if this search may forward: the caller is not anonymous, there is no
     cursor, `min(hops, max_hops) ≥ 1`, and a friend is left that is not in
     `visited`, not this exchange and not the caller.
  3. Lower `budget_ms` to at most `find_budget_ms(max_hops)`. Absent means `BASE_MS`.
  4. Take the caller's minute counter (30). When it is used up, do not forward:
     every friend is `rate-limited`.
  5. Read the own page, with the 352 KiB cap if it may forward.
  6. `left = budget − time used − HOP_MS`. Under `MIN_FORWARD_MS`: every friend is
     `timed-out`, and no call is made.
  7. Take the exchange-wide permit. Busy: every friend is `rate-limited`.
  8. Make the batch, with `timeout_ms = left`. Each friend gets the same query with
     `page.size ≤ 10` and `thumbnails: false`, `hops − 1`, `budget_ms = left`, and
     `visited` plus this exchange.
  9. Merge and answer.
- A friend that is in `visited` is left out without a word. It is not a fault.
- A forwarded search with `hops: 0` runs steps 1 and 5 only, with the 96 KiB cap.
- `exchange.find` still sends no `hops`, so nothing changes yet for a user.
- Tests: T3 to T8.

**S5. The client reads friend parts.** (`roym_federated_query`, `roym_exchange`)

- `find` takes `hops`. The request path carries `hops` and `budget_ms`, and the call
  timeout is `find_budget_ms(hops)`.
- `Page` ([lib.rs:59](../../../../crates/roym_federated_query/src/lib.rs#L59)) and `SourceReport`
  ([lib.rs:49](../../../../crates/roym_federated_query/src/lib.rs#L49)) carry the parts: friend,
  outcome, count, `next_cursor`.
- One result makes one `HitSource` for each name in `sources`. `via` holds the
  exchange that answered, when it is not the same one. A name that is not the
  answering exchange or one of its parts makes the whole answer `unreadable`.
- `build_order` ([merge.rs:150](../../../../crates/roym_federated_query/src/merge.rs#L150)) keeps each
  exchange's own order. In a group, the first source is the first in merge order,
  and an own copy goes before a copy through a friend (point 2.2-10).
- The labeler gets each part's `memberships` under its own key (D-F5-4). Held
  evidence names the friend as its source.
- `run_find_with` ([client_find.rs:43](../../../../crates/roym_exchange/src/app/client_find.rs#L43))
  and `find-for-want` pass `hops`. The default is 1, so this step turns the feature
  on.
- `mark_source_ok` and `record_source_error` update an existing row only
  (point 2.2-4). `add_source` writes its own row first, so nothing else changes.
- Tests: T9 to T11, T31. Golden files: `exchange_find_with_hits`,
  `exchange_find_empty`, `exchange_find_for_want`.

**S6. Measure the worst case.** (parity suite)

- New file `crates/roym_web/tests/dual_build_parity/exchange_forward.rs`. Scenario
  **342**: `exchange` forwards to `exchange2`, WASM against native. `test_proxies.rs`
  gets routes from `exchange` to `exchange2` and back, with the caller
  `Verified(did_for_service(…))` of the other one.
- The ceiling test and its ignored measurement get 8 sources with 4 full parts each,
  with evidence. The answer of each source is at the 768 KiB cap.
- Write the numbers in section 7.4. **Stop and ask the owner** if the check takes more
  than 1 150 ms, half of `DISPATCH_HEADROOM_MS`, or if the own search page passes 1 s.
- Tests: T14, T26. Then `mise run verify`.

### Stage 2: the search in the Hub and in `roymctl` (S7)

**S7. Show friends and set them.** (`roym_web/ui`, `roymctl`)

- `synorg_friends.ts`: a list of 0 to 4 friends with address, label, **Check** and
  **Remove**, and the **Ask friends too** choice (`max_hops`). It says that a want
  already published is not sent to a new friend (Q3), and that wants go to friends
  even when searches do not (D-F5-17). The three writers of the settings (section 4)
  keep both fields.
- Move `renderHitCard`, `hitPriceLine`, `shopButtons` and `photoAction` from
  `exchanges.ts` (789 lines) to `exchanges/hit_card.ts`. Do this move alone in one
  commit, with no other change.
- The hit card says "Found at B, through A" when `via` is set. The names come from the
  source labels and from the `friends` list. An unknown exchange shows its DID.
- `friend_parts.ts`: under each exchange, one line for each friend that did not answer
  `ok`, and a **Search this friend** button. The button uses `createExchangeBrowse`
  ([exchange_browse.ts](../../../../crates/roym_web/ui/src/shop/exchange_browse.ts)) with the friend's
  address. It does not add the friend to the person's list.
- When all friends are fine but own results already fill the page, one line says that
  the friends' results are after the own ones, with the same buttons.
- The search form gets **Also search friend exchanges**, ticked by default.
- English and Hindi strings for all of it.
- `roymctl`: `serve --friend <address>[=<label>]` (repeatable), `--no-friends` and
  `--max-hops`. Without any of them, `serve` reads the stored settings first and sends
  the friends back (B18). `find --hops <0|1>`. The output prints `via` and one line
  for each friend. `source_error_words`
  ([find.rs:18](../../../../apps/roymctl/src/commands/roym/find.rs#L18)) learns `rate-limited`.
- Tests: T28, T30. Then `mise run verify`.

### Stage 3: forwarded wants and matches (S8 to S12)

**S8. Make room.** (`roym_exchange`)

- Split `notify_queue.rs` (777 lines): `poll_sent` and `poll_one` go to
  `notify_queue/poll.rs`, `recheck_row` and its helpers to `notify_queue/recheck.rs`.
  No behaviour change. One commit.
- `check_not_stale` takes the small input type of D-F5-8. No behaviour change.
- All existing tests pass unchanged.

**S9. Take a forwarded want.** (`roym_exchange`)

- Both builds use `handle_wire_invoke` with the table `QUEUED_WIRE`. The WASM side is
  [guest.rs:49](../../../../crates/roym_exchange/src/guest.rs#L49). The native side is
  [native.rs:44](../../../../crates/roym_exchange/src/native.rs#L44). It needs `wire_rpc_error`, which
  `inbox` ([native.rs:61](../../../../crates/roym_inbox/src/native.rs#L61)) and `obligation`
  ([native.rs:63](../../../../crates/roym_obligation/src/native.rs#L63)) each have as a copy. Do not make
  a third copy. Move it to `syneroym-rpc`, beside `wasm_guest_error_code`, which
  reads the same code ([proxy.rs:184](../../../../crates/rpc/src/proxy.rs#L184)). Use it from all three.
  It then reads the body as plain JSON, because `syneroym-rpc` does not know the
  `Response` type.
- `friends/wants.rs`, `exchange.forward-want { envelope }`, checks in this order:
  settings exist; the caller is a friend; the envelope verifies; it is a want; the
  version is not older than the stored one. Then:
  - a withdrawn version sets `status: withdrawn` on the row and removes its jobs and
    its waiting matches;
  - an active version must be open (`want-closed`). A new want needs room: at most
    1 000 rows for this forwarder (`too-many-wants`);
  - it writes the row, one match job, and an `exchange.job` event.
- A repeat of the same version answers `ok` and does nothing.
- `MatchJob` ([matching_jobs.rs:54](../../../../crates/roym_exchange/src/app/matching_jobs.rs#L54))
  gains `forwarder: Option<String>`. Its key includes the forwarder.
- The drive prunes rows past their close time, at most 100 for each run, with the time
  limits that `prune_wire_slot_counters` uses.
- The method registration goes in `api.rs`, `WIRE_REACHABLE`
  ([api.rs:40](../../../../crates/roym_exchange/src/api.rs#L40)) and the method contract tests.
- Tests: T16, T17, T19, T20.

**S10. Send a want to the friends.** (`roym_exchange`)

- `reach.rs`: `default_reach` answers `forward_to_friends: true` for a want job.
  Rename the test `default_reach_notifies_the_other_side_and_no_friends`, and change
  its name in the EM and IM Test cells and in the traceability matrix. Correct the
  doc comment.
- The want job ([want.rs:37](../../../../crates/roym_exchange/src/app/matching_jobs/want.rs#L37))
  writes one `friend_sends` row for each friend, before it reads offerings. The row's
  key is `want|<friend>|<record_id>`, so a job that runs again writes nothing new.
- `withdraw_publication`
  ([publication_ops.rs:423](../../../../crates/roym_exchange/src/app/publication_ops.rs#L423)) writes a
  row with the withdrawn envelope for each friend that was sent this want, also a
  friend that is no longer on the list. Waiting rows of older versions are deleted.
- `drive/friend_sends.rs` sends and polls (D-F5-10, D-F5-11), with the pattern of
  [withdrawals.rs](../../../../crates/roym_exchange/src/app/drive/withdrawals.rs). At most 100 rows are
  examined in one drive. The next drive goes on after the last one.
- `MatchingCounts` gains the two counters of B15.
- Tests: T18, T23, T24.

**S11. A friend finds matches.** (`roym_exchange`)

- `matching_jobs/forwarded.rs`: a job with a `forwarder` matches the want against all
  **listed** offerings of this exchange, not only the opted-in ones. It checks
  `open_to_admits` ([open_to.rs:12](../../../../crates/roym_exchange/src/app/open_to.rs#L12)), skips
  the same issuer, and writes at most 50 `friend_sends` rows of kind `match`. It
  notifies no offerer.
- The offering job ([offering.rs:36](../../../../crates/roym_exchange/src/app/matching_jobs/offering.rs#L36))
  also reads `forwarded_wants`, with the same first filter, at most 500 more. It
  writes `match` rows for them.
- Before a `match` row is sent: the forwarded want is still active and open, and the
  offering is still listed. If not, the row is deleted.
- Tests: T21.

**S12. Take a friend's match.** (`roym_exchange`)

- `friends/matches.rs`, `exchange.forwarded-match { want_id, matched, source_exchange }`,
  with the checks of D-F5-12 and D-F5-13 in this order: friend; `source_exchange` is
  the caller; the want was sent to this friend; the want is listed; the count for this
  friend; then the signature and `pair`.
- It writes one `notify_queue` row through `enqueue_with_state`
  ([notify_queue.rs:244](../../../../crates/roym_exchange/src/app/drive/notify_queue.rs#L244)). The
  receiver is the wanter. All F4 limits apply: 20 a day, stops, oversize and the cap.
  The queue id holds the want, the offering and its version. So an offering that is on
  both exchanges notifies the wanter once.
- `QueueRow` gains `matched_envelope`. `recheck_row` and `send_one` use it.
- An `exchange.job` event wakes the drive.
- Tests: T22, T25, scenarios **343** (want forwarded, matched, notified) and **344**
  (each refusal of both methods), WASM against native. Then `mise run verify`.

### Stage 4: show it, and close (S13, S14)

**S13. Hub, two nodes, demo.**

- `wants/publish.ts`: under each exchange with friends, "Also passes wants to: …". The
  names come from one `exchange.probe-info` call for each listed exchange, after the
  list is drawn. The line appears only when the want's **notify me** box is ticked. If
  the call fails, the line says that the friends could not be read.
- `matches/screen.ts:237`: the two names of D-F5-13.
- New `crates/substrate/tests/roym_friend_exchanges_e2e.rs`: T32 and T33.
- New `crates/substrate/tests/e2e/demo/95-roym-friend-exchange.spec.ts`. Roles: Alice
  is the wanter and owns the exchange she searches. Bob owns the friend exchange and
  the shop. `ALICE_EXCHANGE_DID` and `BOB_EXCHANGE_DID` come from
  [20-roym-setup.sh:36](../../../../crates/substrate/tests/e2e/demo/20-roym-setup.sh#L36). Scenes: Bob
  lists a kurta; both owners add each other; Alice finds it through her own exchange;
  Alice publishes a want; Bob lists a second item; Alice sees the match.
- Tests: T29, T32 to T34.

**S14. Close-out.** Section 8, section 9 and section 10. Then the slice and milestone
steps of [prompt-templates.md](../../prompt-templates.md).

## 7. Tests and checks

### 7.1 Tests

"Unit" means `TestHost`. "Parity" means the WASM build and the native build give the
same answer.

| # | Proves | Where |
| --- | --- | --- |
| T1 | 0 to 4 friends; duplicate, own address, long label, bad address and `max_hops: 2` are refused; absent `max_hops` keeps the stored value | unit, `method/tests/exchange.rs`, `synorg/tests.rs` |
| T2 | `visited` with 9 entries or a bad one gives `-32602`; unknown fields are ignored; old input still works | unit |
| T3 | a large `budget_ms` is lowered; absent is `BASE_MS`; under 200 ms left makes no call and names each friend `timed-out` | unit |
| T4 | one batch, all friends, `hops − 1`, this exchange in `visited`, size 10, no thumbnails, `idempotent: false`, the right timeout | unit, on the recorded proxy calls |
| T5 | no call for: anonymous, `hops` 0 or absent, a cursor, `max_hops` 0, a friend in `visited`; the friend list is there in each case | unit |
| T6 | own results first, friends in turn; the same version once with both names; two versions both stay | unit, `merge_parts` |
| T7 | full own page + 4 full parts + report ≤ 768 KiB; a friend's cursor names the last result it sent; a part that is too large is `unreadable` | unit |
| T8 | one slow, one refusing and one off friend are named; the others' results are there; the answer comes in time | unit and parity |
| T9 | `browse-source` with a friend's address works and adds no source row | unit |
| T10 | the client reads parts; a false name in `sources` is refused; `sources[0]` is the own exchange; evidence of one friend never labels another's result | unit, library |
| T11 | 8 sources with 4 full parts: at most 70 envelope checks | unit, library |
| T12 | the minute window counts and resets; the prune deletes old minute rows and keeps the current one | unit, `wire_slot` |
| T13 | the 61st forwarded search in a minute is refused; it does not use the hour slot; a false last `visited` entry uses the hour slot; own-node calls count for forwarding only | unit |
| T14 | the worst `find` fits the time (measured, not in CI) | parity, ignored test |
| T15 | two searches in one time step: the second has its own results and `rate-limited` friends; after 2 s it forwards; the retention marker row stays | unit |
| T16 | each refusal of `forward-want`; the 1 001st want | unit |
| T17 | on both builds a refusal of the two new methods reaches the sender's queue as `Rejected`; a refusal of `exchange.publish` is still a normal answer | parity |
| T18 | one row for each friend; none without `inbox_address`; a second run of the job adds none | unit |
| T19 | a withdrawn version removes jobs and waiting matches; an older version that comes later is refused; the withdrawal goes to a removed friend too | unit |
| T20 | after the close time: no match, row pruned | unit |
| T21 | a match now, and a match from a later offering; `open_to` is respected; the offerer is not told; the want is in no search and goes to no other friend | unit |
| T22 | each check of `forwarded-match`, one test each; an edited want gets no old match | unit |
| T23 | a refused call waits 24 h and stops after 5; a friend that is off does not stop the drive or the other friend; at most 100 rows examined and none starved; the 5 000 cap | unit |
| T24 | the default reach policy, now with friends | unit, `reach/tests.rs` |
| T25 | a friend's match is sent with its own envelope; it is dropped when the want is hidden; the same offering on both exchanges notifies once | unit |
| T26 | scenarios 342, 343 and 344 | parity |
| T27 | method contract and golden files for the new and changed methods; `shop_browse.json` is the same | `method_contract` |
| T28 | friends editor; every settings writer keeps both fields; friend lines; **Search this friend**; Hindi | Vitest |
| T29 | the match card and hit card name two exchanges; the publish screen names friends | Vitest |
| T30 | `serve` keeps, sets and clears friends; `find --hops`; output | `roymctl`, `tests/friends.rs` |
| T31 | a search adds no exchange to the person's list, also after a removal | unit |
| T32 | two nodes: a search finds a friend's offering; with the friend off, own results come and the friend is named; an anonymous search does not forward | substrate e2e |
| T33 | two nodes: a forwarded want, a match, a notification; after the want is closed, no new one | substrate e2e |
| T34 | the demo story 95 | `mise run demo` |

`TestHost` ignores `$regex` in a filter. So a test of the category filter over
`forwarded_wants` must be a parity test (scenario 343).

### 7.2 Checks

- `mise run verify` at the end of each stage, with no `--skip`.
- `mise run build:roym` before each parity run. The suite loads built WASM files, and
  old ones hide a fault.
- `cargo xtask check-outbound-calls`, `check-file-lengths`, `check-duplication` and
  `check-change-docs`.
- `cargo dupes report` for the changed files.

### 7.3 How this plan uses the earlier reviews

| Earlier finding | Here |
| --- | --- |
| Guest time limits (F1a P1, F1b P4) | S0 and S6 measure; stop values; D-F5-11 |
| Writes with no limit for any verified caller (F1a P3, F2 P5) | friend check first, 1 000 wants, 50 matches, 5 000 rows |
| Remote answers with no size limit (F1b P2) | parts checked for size, count and names |
| `call-all` slots (F0 P6, F1b P1) | D-F5-7 |
| A dead peer is called every second (F1b R3, F2 R13, F4 R1, R2, R19) | one try, then the host's queue; waits; warnings |
| A queued frame must be a JSON array (F2 R1) | `queued::enqueue` only |
| A test for "offline" before the box is ticked (F2 R2) | T32 stops a real node |
| Row limits and starvation (F2 P4, P20, P22) | T23 |
| Counters that are never deleted (F3 R1, R9, F4 P1) | T12 |
| `TestHost` ignores `$regex` (F3 P2) | scenario 343 |
| Golden files forgotten (F4 R16) | named in S2 and S5 |
| Size stops passed without asking (F4 R18) | section 7.4 |
| Tests that do not prove their claim (F4 R10) | the implementer reads 7.1 again before filling a Test cell |
| A change doc set to `done` too early (F4 R11) | section 9 |
| Repeat notifications (F4 P5, P20, P24) | T18, T25 |
| Lost comments that say why (F1a R18, F2 R8, F3 R3) | moves in S7 and S8 keep every comment |

### 7.4 Size

| File | Lines now | Plan |
| --- | --- | --- |
| `roym_exchange/src/app/drive/notify_queue.rs` | 777 | split in S8, before anything is added |
| `roym_exchange/src/app/publication_ops.rs` | 748 | one call added; the code is in `friend_sends.rs` |
| `roym_web/ui/src/screens/exchanges.ts` | 789 | the hit card moves out in S7 |
| `roym_core/src/method/tests.rs` | 777 | new tests go to `method/tests/exchange.rs` |
| `roymctl/src/commands/roym/tests.rs` | 794 | new tests go to `tests/friends.rs` |
| parity `helpers.rs`, `trust_harness.rs` | 977 (capped), 724 | nothing added; helpers go in `exchange_forward.rs` |
| `roym_exchange/src/app/browse_ops.rs` | 531 | about 15 lines; the rest is in `forward_search.rs` |

| Component | On `2349d83e` | Baseline (S0) | Stop |
| --- | --- | --- | --- |
| `exchange` WASM, bytes | 2 544 521 | | 2 799 616 |
| `inbox` WASM, bytes | 201 398 | | 921 600 |
| `catalog` WASM, bytes | 1 648 979 | | 1 814 528 |
| Hub main script, gzip bytes | 102 318 | | 112 640 |
| Hub Matches chunk, raw / gzip bytes | 8 555 / 3 023 | | 10 240 / 3 584 |

The stop of the Matches chunk is new. Under the F4 stop (9 216 / 3 072) only 49 gzip
bytes were left, and S13 adds the second name to this chunk. The owner accepted a
larger stop on 2026-12-24. The implementer asks again only when the chunk passes this
new stop. They do not raise a stop alone.

**Stop and ask the owner** when: a component passes its stop; a measured time passes
its stop (S0, S6); one offering job over 500 local and 500 forwarded wants takes more
than 1 s on the WASM build; a drive goes past its 3 s work time; or the duplicate
percentage rises.

## 8. Deferred backlog

All in [deferred-backlog.md](../../deferred-backlog.md).

**Move to "Recently resolved":**

- "An exchange or aggregator does not query other exchanges" (line 681).
- "Forwarded searches need their own per-forwarder limit" (line 726).

**Change:**

- "Forward searches more than one hop" (682): the new `BASE_MS`, `HOP_MS` and
  headroom. A second hop does not fit in 5 000 ms with these values.
- "The waiter limit is one for the whole node" (649): the target was M08F. F5 limits
  its own use to 2 of 4 slots and does not solve it. New target: `TBD`.
- "A guest cannot read the `call-all` limits" (650): the target was M08F, "when the
  library fans out to more than 16 nodes". F5 calls at most 8. New target: `TBD`.
- "A want cannot ask for two values of one attribute" (630): F5 does not do it. New
  target: `TBD`.
- "A find across exchanges has no facets, no sort across sources and no next page"
  (695): each friend part has a `next_cursor`, and the Hub opens the friend directly.
- "More want-reach policies than the default" (729): the friend half now exists.

**Add:**

- An existing want is not sent to a friend that is added later (Q3).
- A hide, an unpublish or a suspension of a want is not told to friends (D-F5-14).
- The withdrawal sender reads a refused `exchange.publish` as done (point 2.2-3).
- Wants still go to friends when `max_hops` is 0. There is no separate switch
  (D-F5-17).
- Friends' results come after all own results, so a full own page hides them on the
  merged page.

At the end, search the backlog for "M08F". No open row may still name it as its
target.

## 9. Living docs and the change docs at close-out

Living docs do not name slices or change docs.

| Doc | What becomes false or is missing |
| --- | --- |
| [system-architecture.md](../../../system-architecture.md) | :930, :940 and :1165 (three verified `exchange` methods, now five); :1382, :3094 and :3096 (no exchange forwards a search; the 1.7 s wait); add the friend path, the limits and the two collections |
| [system-requirements-spec.md](../../../system-requirements-spec.md) | :386 and :711 (wire lists); `[P2P-DSC]` at :1312; `[DIR-SYN]`, :1521 and :1539 |
| [roym-integrated-experience-spec.md](../../../roym-integrated-experience-spec.md) | the table at :246; Search |
| [developer-guide.md](../../../developer-guide.md) | :1985 to :1997 (`exchange.search` input, the upgrade note); :2132; :2914 to :2926; the `serve` and `find` options |
| [TERMINOLOGY.md](../../../TERMINOLOGY.md) | add "Friend exchange"; correct "Exchange" (:190, :197) |
| [demo.md](../../../demo/demo.md) | story 95 |
| [traceability-matrix.md](../../traceability-matrix.md) | the F5 rows of section 3.1, and the test name in EM-42 |
| `AGENTS.md` | the `exchange` paragraph: wire table, limits, find options, collections |

**Change docs:**

- **EM doc:** fill the Test cells of EM-33 to EM-38 and the F5 parts of EM-19 and
  EM-42; decisions; deviations; tick F0 and F5. Then `status: done`, with
  `living-docs-touched` and story 95 in `demo:`.
- **IM doc:** fill IM-12 and the friend half of IM-13; correct the notes at :188, :203
  and :211; tick the two open tasks. Then `status: done`.
- **VX doc:** fill VX-33 to VX-36; tick the M08F task. It stays `draft`, because M08G
  and M08H are open.
- **Intents and agreements docs:** no change.

**Milestone:** the F5 row in [status.md](status.md); [task.md](task.md);
[M08-overview.md](../M08-overview.md); [roadmap.md](../../roadmap.md) (M08F is still
"planning" there). Roadmap says "done" only after the PR is merged and the milestone
audit has passed.

## 10. Exit criteria

- [x] The owner's answers are in the EM doc and the IM doc.
- [ ] Every criterion of section 3.1 has a Test cell that names a test which proves it.
- [ ] A search on one node finds an offering on a friend's node, and the person sees
      both names (T32, T34).
- [ ] With the friend off, the own results come in time and the friend is named (T32).
- [ ] A forwarded want brings one notification, and none after it is closed (T33).
- [ ] The times of S6 are in section 7.4 and under their stops.
- [ ] Both builds give the same answers (T26).
- [ ] No component is over its stop, or the owner agreed to a new one.
- [ ] Backlog, living docs and change docs are as in sections 8 and 9.
- [ ] `mise run verify` passes with no `--skip`, and `mise run demo` passes.

## 11. What F5 does not do

- It does not search friends of friends. `MAX_HOPS` stays 1.
- It does not forward evidence, opinions or profiles. That is M08G.
- It does not put a friend's offerings or wants into this exchange's own index.
- It does not change who may publish. A friend is not an authority, and friendship
  gives no membership.
- It does not add a common score. Own results stay first.
- It does not add facets or a next page to the merged results.
- It does not tell an offerer on a friend exchange about a forwarded want.
- It does not add a mailbox to `exchange`. A friend that is off for more than 30 days,
  or until the want closes, does not get the want.
- It does not send old wants to a new friend (Q3).
- It does not change the host, a WIT file or the app manifest.
