# M08F slice F4 — Matching and notifications: implementation plan

*Reader: the developer (or AI) who carries out slice F4, the tool that reviews
this plan, and the project owner, who answers the questions in section 2.1. You
do not have the planning conversation. This plan is meant to stand alone.*

**Status: plan written 2026-12-21 by Claude Opus 5.5 (Claude Code). Not yet
reviewed. The owner questions in section 2.1 are open.**

**Base.** The code links were checked on `ce40fb4b` (`main`, with F3 merged
as [PR #454](https://github.com/syneroym/syneroym/pull/454)). The branch is
`feat/m08f-f4-matching-notifications`. Code links are relative to this
folder. "EM doc:N" means line N of
[the exchange and membership change doc](../../changes/roym-exchange-membership/change.md),
"IM doc:N" line N of [the intent matching change doc](../../changes/roym-intent-matching/change.md)
and "IN doc:N" line N of [the intents change doc](../../changes/roym-intents/change.md),
all on this base.

**Dependencies.** [task.md](task.md), "Slices": F4 needs "F3, M08A feed".
[status.md](status.md) shows F3 "Merged" (also F0, F1a, F1b and F2). M08A is
done (the event feed, `host.record_event` and the Hub's `onFeed`,
[events.ts:33](../../../../crates/roym_web/ui/src/events.ts#L33)).

**Change docs.** The prompt names four: roym-exchange-membership (EM doc),
roym-intent-matching (IM doc), roym-value-exchange (VX doc) and roym-intents
(IN doc). task.md names one more for M08F: roym-agreements (AG doc). The AG
doc owns `answers.kind = want`, `home_exchange` and `found_at`, which F2
built. It has nothing about matching, `inbox` or notifications, so F4 reads
it only to confirm that. How F4 uses the others:
- the EM doc owns the storage, the flow, the `inbox` service, the bounds and
  the criteria EM-29 to EM-32 and EM-42 (EM doc:154-158).
- the IM doc owns the matching rules and IM-9 to IM-18 (IM doc:77-87).
- the IN doc gets one deviation: the intent record gains `inbox_address`
  (its close-out already says M08F adds it).
- the VX doc has no F4 row. VX-48 ("suggestions are computed on the
  participant's node") is background only: F4's matching runs at the
  exchange over intents the owners published there, as the EM doc decided.

Section 3.1 says which doc owns each criterion.

**Size and PR.** About 75 files change (section 7.4). Q6 asks whether F4 is
one PR with four stages (as F2 and F3) or two PRs.

**Extra points.** The prompt's field for extra points of this slice was "none".

## 0. Read first, and the rules

- `AGENTS.md`, all of it. The rules this slice touches most:
  - Function length (100 lines) and match arms (about 10 lines). The drive
    ([drive.rs:56](../../../../crates/roym_exchange/src/app/drive.rs#L56))
    grows by two steps. Each step is its own function in its own file.
  - File size (800 lines). `publication_ops.rs` is at 727 lines; F4 adds
    at most 10 lines to it (section 7.4). New code goes in sibling files.
  - Module layout: `<name>.rs` beside `<name>/`, never `mod.rs`.
  - Imports: types by `use`, functions through their parent module. Grep
    your added lines for `::` chains before each commit (a finding in every
    earlier M08F review).
  - Comments explain why, never which plan, slice or review finding. Run
    `python3 .github/scripts/check-planning-refs.py` before each push.
  - Reuse the test harness: `TestHost`
    ([testing/data_layer.rs](../../../../crates/roym_core/src/testing/data_layer.rs)),
    the parity harness, `SubstrateTestContext`, `common/roym_mailbox.rs`,
    `common/roym_want.rs` and `common/roym_exchange.rs`.
  - Mandatory ratchet update (duplication percent, oversized list).
  - Mandatory demo close-out (section 9).
  - "Writing for readers" and the section "How this is shown to an end user".
- [session-strategy.md](../../session-strategy.md).
- [task.md](task.md): the F4 row.
- The EM doc. The parts F4 builds:
  - EM-29 to EM-32 and EM-42 (EM doc:154-158).
  - "Publishing", the bullet "Matching is queued" (EM doc:341).
  - "The drive's order and time" (EM doc:332).
  - "Matching at the exchange" and "The want-reach policy" (EM doc:469-486).
  - "The `inbox` service" (EM doc:488-522), with "The caller check".
  - Questions 9 to 12 and their decisions (EM doc:758-781).
  - The Tasks row for F4 (EM doc:851).
- The IM doc: IM-9 to IM-18 (IM doc:77-87), "Event-driven matching",
  "Notification delivery" (IM doc:120-140), Open questions, Deviations
  (IM doc:171-196).
- [slice-f3-implementation-plan.md](slice-f3-implementation-plan.md): this
  plan copies its layout.
- [slice-f1a-review.md](slice-f1a-review.md),
  [slice-f1b-review.md](slice-f1b-review.md),
  [slice-f2-review.md](slice-f2-review.md) and
  [slice-f3-review.md](slice-f3-review.md): section 7.3 lists what F4 takes
  from each.

### Terms used in this plan

- **Intent:** one signed record in `catalog`, of kind `offer` (an
  **offering**) or `want`
  ([intent.rs:182](../../../../crates/roym_core/src/intent.rs#L182)).
- **Exchange:** the `exchange` service. Its **server half** stores
  publications and answers searches; it runs only on a node that has
  exchange settings. Its **client half** runs on every person's node: the
  sources list, `exchange.find`, `published_to` and withdrawals.
- **Search index:** the exchange's `search_index` collection, one row per
  intent and stated area (`BrowseIndexRow`,
  [search_ops.rs:37](../../../../crates/roym_exchange/src/app/search_ops.rs#L37)).
  It is derived, not exported, and `exchange.reindex` rebuilds it.
- **Standing want:** a want that is published at this exchange, active,
  listed and before its close time. F4 uses the want rows of the search
  index as the standing wants (D-F4-2).
- **Match job:** one row in the new `match_jobs` collection: "match this
  intent version". `exchange.publish` writes it; the drive works it.
- **Notification:** one call to `inbox.notify` on the receiver's node. It
  says "your want (or offering) matched this intent" and carries the other
  side's signed envelope.
- **`inbox_address`:** a new optional field on the intent record: the
  routing id of the owner's `inbox` service, under the owner's signature.
  It is the owner's consent to be notified (EM-31).
- **Routing id:** the DID that names one service of one node. It is the
  service's member master DID, and it is also the caller DID that the
  receiver sees on a verified call (EM doc:518).
- **Allow-list:** the list of exchanges that this node's `inbox` accepts
  notifications from: the person's sources plus every exchange they
  published to (EM doc:423).
- **Queued call:** a call through the host's outbox,
  `AppQueued::enqueue_tracked`
  ([lib.rs:178](../../../../crates/app_host/src/lib.rs#L178)). The host
  delivers it directly or through the receiver's mailbox, and the guest can
  read its state with `AppQueued::queued_status`.
- **Mailbox:** a third-party store that holds sealed calls for a node that
  is offline (ADR-0026). A service that has one lists its mailbox-eligible
  methods in `mailbox_methods` in the manifest.
- **Drive:** `exchange.drive`, the exchange's background step. The wake
  worker calls it every 60 s and on listed events, with 3 s of work
  (`DRIVE_WORK_MS`) inside a 5 s guest limit.

## 1. What F4 does, in one paragraph

F4 makes an exchange tell people about new matches. When a person saves a
want, it carries `inbox_address`, the address of their `inbox` service,
unless they untick "Tell me about new offerings". An offering carries it
only when its owner ticks "Tell me about matching wants" (off by default).
When an exchange receives a publication, it writes a match job. Its drive
works the job a little later: an offering is checked against the standing
wants in its categories, and a want against the offerings in its
categories whose owners opted in, with the same rule (`matching::pair`'s
query and `browse::evaluate`) as F3's search. Each match that carries
`inbox_address` becomes a row in `notify_queue`, at most 50 for one
version and 20 a day for one receiver. The drive sends each row as a
queued call to `inbox.notify`, which the host delivers directly or through
the receiver's mailbox. The `inbox` service becomes real: it accepts a
notification only from an exchange on the node's allow-list (which
`exchange` pushes to it), checks the daily limit, size, mute and the
matched intent's signature, stores the notification and records an
`inbox.match` event. The Hub gets a Matches tab with mute and unmute, and
after a person publishes a want, the Hub shows the first matches from the
exchanges it was published to. `roymctl` gets `roym inbox`.

## How this is shown to an end user

- A person writes a want, for example "a size M cotton kurta". The box
  **Tell me about new offerings** is ticked. They publish it to their
  exchange. The Hub shows **First matches**: offerings that fit, from that
  exchange.
- Later, a seller publishes a matching kurta at the same exchange. A minute
  or so later, the buyer's Hub shows a number on the **Matches** tab. The
  tab shows "New match for your want: Cotton kurta, size M, ₹600", with the
  exchange's name.
- A seller who ticked **Tell me about matching wants** on an offering sees
  a match on their own **Matches** tab when a matching want is published.
- On a match, the person taps **Stop matches for this** to mute that want
  or offering, and **Turn matches back on** under the list of muted items.
- The same person gets at most 20 matches a day from one exchange.

How a developer can see it work:

- `roymctl roym inbox list` prints the stored notifications;
  `roymctl roym inbox mute <intent_id>` mutes one.
- `cargo nextest run -p syneroym-roym-inbox` and
  `cargo nextest run -p syneroym-roym-exchange matching` run the unit tests;
  `cargo nextest run -p syneroym-substrate --test roym_match_notify_e2e`
  runs the two-node test.
- `mise run demo` runs story 94 (section 9).

## 2. Points for the owner

### 2.1 Questions

**Q1. IM-9: how does a wanter get the first page of matches?**
IM-9 (IM doc:77) says the exchange "returns the first page to the wanter"
when a want is published. EM doc:341 puts it in the publish answer. F2 did
not build that: `exchange.publish` answers `{intent_id, record_id?,
withdrawn?}` ([method/exchange.rs:35](../../../../crates/roym_core/src/method/exchange.rs#L35)).
- (a) The Hub runs the search after the publish. `exchange.find-for-want`
  gains an optional `published_only: true`, which limits the sources to
  this want's live `published_to` exchanges. The Wants screen calls it right
  after a publish succeeds and shows **First matches**.
- (b) `exchange.publish` answers a `first_page` for a want, built at the
  exchange inside the publish call.

Recommendation: (a). The publish call already spends up to 4 s reading
authorities in `admit_publish`
([publication_ops.rs:219](../../../../crates/roym_exchange/src/app/publication_ops.rs#L219))
inside the 5 s guest limit, and a 200-row search after it does not fit
safely. (a) reuses F3's checked client path (`fails-query`, trust labels,
the merge) with no new wire field, and it also gives the person a way to
search only the exchanges a want went to (backlog row "Find offerings sends
to every exchange", deferred-backlog.md:725, narrows). It is an IM-9
deviation: the first page comes from a search the client runs right after
the publish, not from the publish answer.

**Q2. EM-32: the exchange cannot read the word `muted`.**
A refusal from `inbox.notify` reaches the sending node only as a queued call
state `Rejected` with the router's code `call_failed`, never the app's
message: a mailbox-delivered refusal is an unsigned `CallFailed` receipt
([mailbox_pull/message.rs:245](../../../../crates/router/src/mailbox_pull/message.rs#L245)),
and a direct one is a terminal callee error
([proxy_outbox.rs:141](../../../../crates/router/src/proxy_outbox.rs#L141)).
- (a) Any `Rejected` stops sending for that receiver and that receiver's
  intent version: `muted`, `not-my-exchange`, `not-verified` and
  `too-large` all stop it. A new version of the receiver's intent starts
  again. `GivenUp` (time ran out) drops only the one row.
- (b) Extend the host's queued-call state with the callee's error message
  (WIT `queued-status`, the router outbox, the mailbox receipt), so the
  exchange stops only on `muted`.

Recommendation: (a). Every final refusal means "this receiver does not
want this from us now", so stopping is right for all of them, and it needs
no host change. (b) changes the router, the mailbox receipt format and a
WIT record for one word. It is an EM-32 deviation ("the exchange stops on
any final refusal") with a backlog row for (b).

**Q3. The inbox's daily limit: retry later, or refuse for good?**
`inbox.notify` checks 20 a day for one exchange (EM doc:508). The EM doc
calls the refusal `rate-limited`. The shared wire wrapper turns
`rate-limited` into the retry-later code
([dual_build.rs:62](../../../../crates/roym_core/src/dual_build.rs#L62)),
so the sender's outbox, or the mailbox pull, tries again later
([proxy_outbox.rs:132](../../../../crates/router/src/proxy_outbox.rs#L132),
[message.rs:239](../../../../crates/router/src/mailbox_pull/message.rs#L239)).
- (a) Keep `rate-limited`. A notification over the limit is delivered on a
  later try after the day changes, while the call's time to live lasts.
- (b) Use a final word, `daily-limit`. The notification is dropped, and
  under Q2 (a) the exchange stops sending for that intent version.

Recommendation: (a). The day limit is a delay, not a "no". The exchange
counts the same 20 a day itself (D-F4-7), so the inbox's limit fires only
when the two days do not line up or an exchange misbehaves, and each
retried call costs the inbox one read and no write. (b) would turn a
passing limit into a lasting stop, which is wrong.

**Q4. Does a want carry `inbox_address` by default?**
Question 10 (EM doc:766) decided "off" for offerings. EM-31 says "a want
with it gets match notifications", and does not say the default.
- (a) On for a want: **Tell me about new offerings** is ticked; the person
  can untick it.
- (b) Off for both kinds.

Recommendation: (a). A want exists to find offerings, and the wanter's own
exchanges are the only senders (IM-16). A person who does not want them
unticks the box or mutes the want.

**Q5. Where does the Hub show matches?**
- (a) A new tab **Matches**, with a count of unseen notifications, the
  list, mute and unmute.
- (b) A section on each want in the Wants screen, and on each offering in
  Listings.

Recommendation: (a). One list is the place a person checks for "anything
new". It is a lazy chunk, like Wants, so the first paint does not grow.
`exchanges.ts` (789 lines) and `listings/editor.ts` (571) do not grow with
a list. (b) also needs a cross-screen count.

**Q6. One PR or two?**
- (a) One branch and one PR, in four stages (section 6). `mise run verify`
  runs at the end of each stage.
- (b) Two PRs: (1) `inbox` and `inbox_address`; (2) matching, sending and
  the Hub.

Recommendation: (a), as F2 and F3. Stage 1 (the `inbox` service) can be
reviewed on its own commit, and nothing in stage 1 is visible before
stage 3 sends notifications.

### 2.2 Points found while reading

These need no answer, but the reviewer should check them.

1. **roym-agreements.** task.md names it for M08F. It owns nothing F4
   touches (it was read to confirm).
2. **The drive's order differs from the EM doc.** EM doc:332 orders feed
   reads, withdrawals, match jobs, the notification queue, forwarded wants,
   then `inbox.set-allowed`. The code runs withdrawals first, before the
   settings load
   ([drive.rs:62](../../../../crates/roym_exchange/src/app/drive.rs#L62)),
   because withdrawals are client-half work and a person's node has no
   exchange settings ([drive.rs:71](../../../../crates/roym_exchange/src/app/drive.rs#L71)).
   The allow-list push is client-half work too, so F4 puts it next to the
   withdrawals, before the settings load. Match jobs and the notification
   queue run after the feed rounds and the policy rewrite (D-F4-10). An EM
   deviation records the order.
3. **A queued call to the own service is refused, and a same-node
   receiver is reachable as a sibling.** `enqueue_tracked` refuses the
   caller's own service (F2 review P3). A same-node `inbox` is a different
   service, but a sibling call (`call_sibling`, `CallTarget::Dependency`)
   arrives as `Caller::Internal` and needs no outbox. EM-30 admits
   `Internal` with the daily slot key `internal`. So the exchange delivers
   to its own node's `inbox` by a sibling call (D-F4-8). This needs `inbox`
   in exchange's `depends_on`
   ([roym.toml:119](../../../../crates/roym_core/app/roym.toml#L119)).
   `inbox` depends on nothing, so no cycle appears.
4. **The probe would make sending too slow.** With `deposit_first: false`
   the host makes a live probe of up to 2 s
   ([proxy.rs:99](../../../../crates/router/src/proxy.rs#L99)), so
   withdrawals send at most 2 calls a drive
   ([withdrawals.rs:30](../../../../crates/roym_exchange/src/app/drive/withdrawals.rs#L30)).
   For notifications that is 25 drives for one version's 50. With
   `deposit_first: true` and a remote receiver, the host skips the probe
   and only stores the call
   ([router.rs:554](../../../../crates/router/src/proxy/router.rs#L554)).
   The outbox worker then deposits it in the receiver's mailbox, or tries
   directly when the receiver has none
   ([mailbox.rs:323](../../../../crates/router/src/proxy/mailbox.rs#L323)).
   F4 sends notifications with `deposit_first: true` (D-F4-8). A receiver
   with a mailbox sees a notification at its next mailbox pull, not at
   once. That is fine for a notification.
5. **The time to live.** The mailbox keeps a deposit for
   `OPEN_MAX_TTL_SECS.min(max_wait_secs)`
   ([mailbox.rs:336](../../../../crates/router/src/proxy/mailbox.rs#L336)),
   where `max_wait_secs` comes from the call's `retry_until_secs`. F4 sets
   `retry_until_secs` to the earlier of the want's close time and now plus
   7 days, which meets IM-15 ("the shorter of the want's remaining time and
   the mailbox's maximum"). S0 confirms the path from `retry_until_secs` to
   `max_wait_secs` in the router.
6. **Only a publish starts matching.** The status cache can list an
   offering later, when the owner's membership becomes valid
   (`rewrite_listed_windows`,
   [status_cache.rs:298](../../../../crates/roym_exchange/src/app/status_cache.rs#L298)).
   That rewrite does not write a match job, so such an offering is matched
   only on its next version. The job does not skip an unlisted offering
   either: a job for an offering that is not listed now is dropped, and a
   backlog row records the gap (section 8).
7. **The index holds the want's terms only in parts.** A want row's
   `BrowseItem` has categories, budget and gives, but not the required
   attributes. To match an offering against a want, F4 stores the want's
   whole query (`query_for_want(want)`) in the want's index row (D-F4-2), so
   the job uses the same query as F3's **Find offerings** and cannot
   disagree with it. Old want rows have no stored query until
   `exchange.reindex` runs (pre-release, no migration).
8. **`TestHost` ignores `$regex`.** The reverse category sieve uses the
   `"|code|"` `$regex` that F3's category clauses use
   ([reads.rs](../../../../crates/roym_core/src/browse/reads.rs)). As in F3
   (F3 review P2), the SQL side of the job is tested on the real SQLite
   store in the parity harness, not only in `TestHost`.
9. **The intent record is public.** `inbox_address`, like
   `conversation_address`, is visible to anyone who reads the published
   intent. It names a service that accepts calls only from the owner's own
   exchanges, so it leaks no more than `conversation_address` does.
10. **Restore changes routing ids.** After a restore to a new node, the
    `inbox` routing id is new, so `inbox_address` in already published
    intents names the old node until the owner saves each intent again.
    The same holds for `conversation_address` today. A backlog row records
    it (section 8).
11. **`exchange.info` is Open.** The new matching counts (D-F4-11) are
    readable by anyone. They are counts only, with no ids.
12. **`publication_ops.rs` is at 727 lines.** F4 adds only the call that
    writes a job and the call that clears jobs on withdrawal (about 10
    lines). The job code lives in `matching_jobs.rs`.
13. **IM-13 has two halves.** "Closing a want ends all matching for it at
    every exchange that holds it." F4 does the half at the exchange the want
    was published to: a withdrawn version deletes the want's jobs and its
    queued notifications, and a closed want is no longer listed. The friend
    half (forwarded wants) is F5. F4 fills the IM-13 Test cell with its
    half and leaves the row open for F5.

### 2.3 Deviations the implementer writes

Into the **EM doc**, Deviations section (EM doc:900), under a new heading
"Written while building M08F F4":
- **Standing wants are the want rows of the search index** (D-F4-2). No
  `standing_wants` collection. Forwarded wants (F5) need their own store.
- **The drive's order** (point 2.2-2).
- **Same-node notifications are sibling calls** (point 2.2-3).
- **Notifications are sent with `deposit_first: true`** (point 2.2-4).
- **EM-32: the exchange stops on any final refusal**, not only on `muted`
  (Q2 (a)).
- **EM-30: the inbox daily limit keeps the word `rate-limited` and is
  retried later** (Q3 (a)). Only if the owner picks (b).
- **The allow-list is capped at 256 entries**, sources first (D-F4-9).
- **The first page of IM-9 comes from the client** (Q1 (a)).

Into the **IM doc**, Deviations section (IM doc:171):
- **IM-9: the first page is a client search right after the publish**
  (Q1 (a)).
- **IM-13: F4 builds the half at the publishing exchange; F5 the friend
  half** (point 2.2-13).
- **IM-17: "turn off offerer notifications for each offering" is a mute**,
  or a new version with the box unticked.

Into the **IN doc**, Deviations section (IN doc:554), under "Written while
building M08F F4":
- **The intent record gains `inbox_address`** (optional, both kinds, under
  the owner's signature; D-F4-1). No kind rule in `field_not_for_kind`
  ([kind.rs:20](../../../../crates/roym_core/src/intent/kind.rs#L20)),
  because both kinds allow it.

## 3. What F4 meets

### 3.1 Criteria, per change doc

**Exchange and membership doc** (EM doc:851).

| Id | What F4 builds | Step | Tests (section 7.1) |
| --- | --- | --- | --- |
| EM-29 | `match_jobs` written by publish, worked by the drive; at most 500 wants per offering version, 500 offerings per want version, 50 notifications per version; `exchange.info` counts each cut | S9 to S12 | T14 to T21, T25 |
| EM-30 | `inbox` deployed `public` with optional mailbox; `inbox.notify` only from the allow-list or `Internal` (slot key `internal`); daily limit, size cap, mute, idempotency, signature check; one `inbox.match` event; no keys | S1 to S5, S8 | T1 to T9, T29, T30 |
| EM-31 | `inbox_address` on the intent under the owner's signature; a want has it by default (Q4), an offering only when ticked; only an intent with it is notified | S6, S7, S9 | T10 to T13, T16, T17 |
| EM-32 | `inbox.mute`/`unmute`/`mutes`; a muted intent is refused; the exchange stops for that receiver and intent version on any final refusal (Q2 (a)) | S3, S11 | T5, T22 |
| EM-42 | one want-reach policy function with the default policy only: wanters always, only opted-in offerers, no friends yet | S9 | T18 |

**Intent matching doc** (IM doc:77-87).

| Id | What F4 builds | Step | Tests |
| --- | --- | --- | --- |
| IM-9 | the Hub's **First matches** after a publish, through `exchange.find-for-want { published_only }` (Q1 (a)) | S13, S15 | T23, T33 |
| IM-10 | an offering version is matched against standing wants and each matching wanter is notified once per offering version | S10, S11 | T14, T15, T19, T29 |
| IM-11 | a want version is matched against this exchange's opted-in offerings and their owners are notified | S10, S11 | T16, T17, T29 |
| IM-13 | the publishing exchange's half: a withdrawn want drops its jobs and queued notifications; a closed want is not matched. F5 does the friend half | S12 | T20 |
| IM-14 | `inbox.notify` with the key `(want_id, offering_id, offering_record_id)` and the matched envelope; a repeat has no new effect | S3, S11 | T3, T4, T21 |
| IM-15 | queued call with `deposit_first: true`; its time to live is the earlier of the want's close time and 7 days | S11 | T21, T30 |
| IM-16 | the node builds the allow-list (sources plus live `published_to`) and pushes it; others get `not-my-exchange` | S4, S8 | T2, T24, T29 |
| IM-17 | 20 a day per exchange per receiver at both ends; mute per intent | S3, S11 | T5, T6, T22 |
| IM-18 | `inbox.match` event with the own intent id as subject; the Hub refreshes on it | S3, S14 | T7, T32 |

IM-12 is F5. IM-13 stays open for F5.

**Intents doc:** no criterion. One deviation (section 2.3).

**Value exchange doc:** no row.

### 3.2 Schema versions

- `exchange` `SCHEMA_VERSION` stays 12
  ([app.rs:50](../../../../crates/roym_exchange/src/app.rs#L50)). The new
  collections `match_jobs`, `notify_queue` and `notify_stops` are node-local
  work queues and are not exported, like `withdrawals` today. The index rows
  gain fields (D-F4-2), but the index is not exported and import rebuilds
  it (`rebuild_search_index`,
  [search_ops.rs:403](../../../../crates/roym_exchange/src/app/search_ops.rs#L403)).
  A running node's old index rows read the new fields as their defaults (no
  `inbox_address`, no stored query) until `exchange.reindex` runs.
- `catalog` `SCHEMA_VERSION` stays 11. The intent payload gains an optional
  field; old envelopes and old bundles read with it absent.
- `inbox` keeps `schema_version` 1
  ([app.rs:14](../../../../crates/roym_inbox/src/app.rs#L14)), now as a
  `SCHEMA_VERSION` constant: the shell stored nothing, so this is the first
  schema. Its collections are not exported and not in any bundle: a
  notification can be sent again, and a restore changes the routing id
  anyway (point 2.2-10).

## 4. Behaviour-change audit

Every wire or behaviour change. Everything not listed stays the same.

| # | Change | Who sees it |
| --- | --- | --- |
| B1 | The intent record gains `inbox_address: string?` (both kinds, at most `MAX_SHOP_ADDRESS_LEN` bytes, a `did:key`). An old reader ignores it | every reader of an intent envelope |
| B2 | `intent.set` gains `notify: bool?`. Absent on a new intent: on for a want, off for an offering. Absent on an update: keep the current version's state. When on, `catalog` asks its sibling `inbox.address` and puts the answer in `inbox_address`; when that call fails, `intent.set` refuses with `inbox-unavailable` | Hub; `roymctl`; parity |
| B3 | Manifest: `catalog` `depends_on` adds `inbox`; `exchange` `depends_on` adds `inbox`; exchange wake `on_events` adds `exchange.job`; `inbox` gains `mailbox_methods = ["syneroym-roym:inbox/api@0.1.0#invoke"]` | deployment |
| B4 | `inbox` wire table: `inbox.notify` (`VerifiedOnly`). New local methods: `inbox.list`, `.mark-seen`, `.mute`, `.unmute`, `.mutes` (routed for the owner); `inbox.set-allowed` and `inbox.address` (sibling only, not routed). `inbox` answers wire refusals through `handle_wire_invoke`, so a refused notification is a refusal at the sender, not a delivery | other nodes; Hub; `exchange`; `catalog` |
| B5 | `inbox.notify` refusals: `not-my-exchange`, `rate-limited` (retried later, Q3 (a)), `too-large`, `muted`, `not-verified`, `bad-key` (the key does not fit `role`, `own_intent_id` or `matched`). A repeat key answers `{}` | exchanges |
| B6 | `inbox.match` event (subject: own intent id; item: notification id) for each new stored notification | Hub feed |
| B7 | `exchange.publish` of an active version, after the write, adds one `match_jobs` row and records one `exchange.job` event. Its answer does not change | node |
| B8 | A withdrawn version, at the exchange, deletes that intent's jobs and its `notify_queue` rows that are not yet sent | node |
| B9 | `exchange.drive`: the allow-list push (client half, every node); match jobs and the notification queue (server half). Bounded by time and rows (D-F4-10). `DriveOutput` gains no field; `again` is set when work is left | node |
| B10 | The exchange sends `inbox.notify` as queued calls with `deposit_first: true`, frame `["<json>"]`, idempotency key `nt:<sha256>`; a same-node receiver gets a sibling call instead | receivers |
| B11 | Index rows gain `inbox_address`, `notify` (bool) and, for a want, `want_query` (the stored `query_for_want`). Search answers do not change | node; operators (`exchange.reindex`) |
| B12 | `exchange.info` gains `matching: { wants_cut, offerings_cut, notifications_cut, daily_limited }`, each a count since the node started, with `#[serde(default)]` | anyone |
| B13 | `exchange.find-for-want` gains `published_only: bool?`; with `true`, the sources are this want's live `published_to` exchanges only; none gives the refusal `not-published` | Hub; `roymctl` |
| B14 | An offering with `open_to: members` and `member_of` naming one of this exchange's policy authorities is paired with a want only when the wanter has no cached row for that authority or a valid one (question 12) | wanters |
| B15 | Hub: **Matches** tab (count of unseen, list, mark seen, mute, unmute); **Tell me about new offerings** in the want editor (ticked); **Tell me about matching wants** in the offering editor (unticked); **First matches** after a want is published | people |
| B16 | `roymctl roym inbox list [--after] [--limit]`, `mute <intent_id>`, `unmute <intent_id>`, `mutes`, `mark-seen <id>...`; `roym wants find --published-only`; `roym intent set` gains `--notify`/`--no-notify` | operators, tests |

Not changed: the search answer, its order and its caps; `exchange.publish`'s
answer; the publishing policy, admission and the status cache; withdrawals
and their 2-send cap; the wire slot of `exchange` (600 an hour); the rule
that only `exchange` and `obligation` call other nodes (`inbox` calls no one,
D-F4-6); the event bus; mailbox formats and the router.

## 5. Decisions this plan makes

### D-F4-1. `inbox_address` on the intent

- `IntentPayload` gains, after `shop_address`
  ([intent.rs:208](../../../../crates/roym_core/src/intent.rs#L208)):
  `#[serde(default, skip_serializing_if = "Option::is_none")] pub
  inbox_address: Option<String>`, with a doc comment: the routing id of the
  owner's `inbox`, and its presence is the owner's consent to be notified.
- `validate_common`
  ([intent.rs:335](../../../../crates/roym_core/src/intent.rs#L335))
  checks it like `shop_address`
  ([intent.rs:357](../../../../crates/roym_core/src/intent.rs#L357)):
  at most `MAX_SHOP_ADDRESS_LEN`, refusal `InboxAddressTooLong`, and it must
  start with `did:key:` (`InboxAddressNotDid`).
- `inbox.address` (local, sibling only) answers `{ address }`, the inbox's
  own `admit::service_id`.
- `catalog`'s `SetIntentInput`
  ([input.rs:20](../../../../crates/roym_catalog/src/app/intent_ops/input.rs#L20))
  gains `notify: Option<bool>`. The payload builder in
  [intent_ops.rs](../../../../crates/roym_catalog/src/app/intent_ops.rs)
  sets `inbox_address` from the rule in B2. The sibling call is one small
  local call per save.
- Why a sibling call and not the profile: the profile holds the person's
  `conversation_address` and `shop_address` because the person pastes them
  from `roymctl roym address`; no guest can read another service's routing
  id except by asking that service.

### D-F4-2. The search index holds the standing wants

- `BrowseIndexRow` gains three fields, written by `build_index_rows`
  ([search_ops.rs:137](../../../../crates/roym_exchange/src/app/search_ops.rs#L137)):
  - `inbox_address: Option<String>` (skip if none);
  - `notify: bool` (`#[serde(default)]`), true when `inbox_address` is set,
    so SQL can filter on it;
  - `want_query: Option<BrowseQuery>` (skip if none), set for a want to
    `matching::query_for_want(payload)`.
- No `standing_wants` collection. A standing want is a want row that
  `listed_clauses(now, Want)`
  ([search_ops.rs:228](../../../../crates/roym_exchange/src/app/search_ops.rs#L228))
  admits. That is already "published here, active, listed and before its
  close time", with an index on the columns. A second copy would need its
  own writes on publish, withdrawal, rewrite and reindex.
- `exchange.search` never returns these fields: the answer is built from
  `browse` and the envelope, not from the row.

### D-F4-3. Match jobs

- Collection `match_jobs`, key `<intent_id>`, one row per intent (a new
  version replaces the job of the old one, so a fast series of saves makes
  one job): `{ intent_id, record_id, kind, queued_at_secs }`.
- `finish_publish`
  ([publication_ops.rs:250](../../../../crates/roym_exchange/src/app/publication_ops.rs#L250))
  calls `matching_jobs::queue(host, &row, now)` after the index write, for
  an active version only. It writes the row and records
  `exchange.job` (subject: intent id, item: record id). A failure to write
  the job is logged in the publish's warnings and does not fail the
  publish: the publication is already stored.
- `withdraw_publication`
  ([publication_ops.rs:405](../../../../crates/roym_exchange/src/app/publication_ops.rs#L405))
  calls `matching_jobs::forget(host, intent_id)`: it deletes the job and
  every `notify_queue` row whose `match_intent_id` is this intent and whose
  state is `queued` (B8).
- The wake's `on_events` gains `exchange.job`, so a publish starts a drive
  in seconds, not in up to 60 s.

### D-F4-4. An offering job (IM-10)

1. Read the offering's index rows (`intent_id` = job's id, `record_id` =
   job's record id). None, or not listed now: drop the job.
2. Build the reverse sieve:
   `listed_clauses(now, Want)` + `{ "notify": true }` + `$or` of
   `{ "categories": { "$regex": "|<code>|" } }` for each of the offering's
   categories and each one's group (`taxonomy::group_of`,
   [taxonomy.rs:115](../../../../crates/roym_core/src/taxonomy.rs#L115)),
   at most 16 codes. A want's category matches when it is the offering's
   code or the code's group (IM-4's rule turned around).
3. Read with `collect_search_candidates`
   ([search_ops.rs:286](../../../../crates/roym_exchange/src/app/search_ops.rs#L286)):
   ceiling 500 distinct wants (EM-29), `max_rows` 800, pages of 100. A cut
   adds one to `wants_cut`.
4. For each want row: `status_cache::listed`
   ([status_cache.rs:257](../../../../crates/roym_exchange/src/app/status_cache.rs#L257))
   with one shared `CacheRowMap`, then `browse::evaluate(want_query,
   taxonomy, offering_item, offering_areas, Skip::Nothing, now)`. This is
   exactly `matching::pair`'s check
   ([matching.rs:50](../../../../crates/roym_core/src/matching.rs#L50)),
   with the query read from the row instead of built again.
5. The want-reach policy (D-F4-5), then the `open_to` check (D-F4-12),
   then queue one notification per matching want (D-F4-7), role `wanter`.

The area is not in the SQL sieve: an offering can state many areas, and the
category plus `notify` sieve already keeps the read small. The evaluator
checks the area.

### D-F4-5. The want-reach policy (EM-42)

One pure function in `roym_exchange::app::reach`:
`fn default_reach(job_kind, matched) -> Reach { notify_wanter: bool,
notify_offerer: bool, forward_to_friends: false }`. The default policy:
an offering job notifies each matching wanter; a want job notifies each
matching offerer whose offering carries `inbox_address`; nothing goes to
friends (F5). The function takes the want, the count of matches so far and
the exchange settings, as EM doc:480 says, so a later policy changes only
this function. A unit test pins the default.

### D-F4-6. A want job (IM-11)

1. Read the want's index row and its `want_query`. None: build it from the
   envelope in `publications` with `query_for_want` (an old row).
2. The filter is `exchange_filter`'s
   ([browse_ops.rs:150](../../../../crates/roym_exchange/src/app/browse_ops.rs#L150))
   result plus `{ "notify": true }`: offerings that opted in.
3. Read with `read_listed`
   ([browse_ops.rs:159](../../../../crates/roym_exchange/src/app/browse_ops.rs#L159)),
   made `pub(in crate::app)`, with ceiling 500 and page 100. It already
   applies the listed check and the area refinement. A cut adds one to
   `offerings_cut`.
4. `browse::evaluate` each row, as `scan_matches` does
   ([browse_ops.rs:209](../../../../crates/roym_exchange/src/app/browse_ops.rs#L209)).
5. Policy, `open_to`, then queue, role `offerer`.

`inbox` itself calls no one; only `exchange` sends (EM-3 stays true).

### D-F4-7. The notification queue

- Collection `notify_queue`, key `nt:<sha256(want_id|offering_id|offering_record_id|role)>`,
  row: `{ key, role, own_intent_id, own_record_id, match_intent_id,
  matched_record_id, inbox_address, source_exchange, retry_until_secs,
  state: queued|sent|done, tries, queued_at_secs }`. `source_exchange` is
  this exchange's own routing id (`admit::service_id`).
- Bounds, in order:
  1. at most 50 rows for one job (EM-29); a cut adds to
     `notifications_cut`;
  2. no row when `notify_stops` holds `(inbox_address, own_intent_id,
     own_record_id)` (D-F4-9);
  3. a row whose key exists is not written again (IM-14 at the sender);
  4. at most 5 000 rows in all; past that, a cut adds to
     `notifications_cut`.
- The daily count at the exchange (question 11) is taken when a row is
  sent, not when it is queued: `wire_slot::bump(host, NOTIFY_STORE,
  "notify:<inbox_address>", now, 20, Window::Day)`
  ([wire_slot.rs:200](../../../../crates/roym_core/src/wire_slot.rs#L200)).
  A refusal leaves the row `queued`, adds to `daily_limited`, and the row
  is tried on a later day. `NOTIFY_STORE` is a second `SlotStore` over the
  existing `wire_slots` collection, with its own key prefix, so the
  existing prune
  ([drive.rs:37](../../../../crates/roym_exchange/src/app/drive.rs#L37))
  also deletes old day counters.
- `retry_until_secs` = the earlier of the want's close time and now plus
  7 days (IM-15). A row past it is deleted without a send.

### D-F4-8. Sending

- A remote receiver: `AppQueued::enqueue_tracked` with
  `CallTarget::Service(inbox_address)`, interface
  `syneroym-roym:inbox/api@0.1.0`, method `invoke`, params
  `json!([frame]).to_string()` (the frame inside a one-item array; F2
  review R1), `CallOptions { idempotent: true, idempotency_key: Some(key) }`,
  `QueueOptions { deposit_first: true, retry_until_secs: Some(..) }`.
  The code copies `enqueue_current`
  ([withdrawals.rs:359](../../../../crates/roym_exchange/src/app/drive/withdrawals.rs#L359)),
  through one shared helper `drive::queued::enqueue(host, target, interface,
  frame, key, opts)` that both use, so `cargo dupes` finds no copy.
- A same-node receiver (point 2.2-3): `inbox_address` equals this node's
  inbox address. The drive learns that address once per drive with the
  sibling `inbox.address` (cached for the drive). It then calls
  `call_sibling(INBOX, "inbox.notify", input)`, which arrives as
  `Internal`. The row goes straight to `done`, or is stopped on a refusal,
  as for a remote one.
- At most 20 sends per drive (each is a local write, no probe), inside
  `NOTIFY_WINDOW_MS`.
- Status: at most 50 `sent` rows examined per drive, oldest first, with
  `AppQueued::queued_status` (the `poll_status` pattern,
  [withdrawals.rs:276](../../../../crates/roym_exchange/src/app/drive/withdrawals.rs#L276)).
  `Delivered` → delete the row. `Rejected` → write the stop and delete.
  `GivenUp` → delete. `Pending`/`Deposited` → keep. A host error → keep,
  add a warning.

### D-F4-9. The allow-list and the stops

- Allow-list push (client half, every node, D-F4-10): sources (sorted by
  DID) then the distinct addresses of live (not withdrawn) `published_to`
  rows, at most 256 in all. The list's SHA-256 is kept in `node_state`;
  when it differs, or an hour has passed since the last push, call the
  sibling `inbox.set-allowed { exchanges }`. Also called right after
  `add_source`, `remove_source` and a successful `publish_to_source`
  ([client_sources.rs:137](../../../../crates/roym_exchange/src/app/client_sources.rs#L137),
  [:193](../../../../crates/roym_exchange/src/app/client_sources.rs#L193),
  [:232](../../../../crates/roym_exchange/src/app/client_sources.rs#L232)),
  so a new exchange is allowed before its first notification can arrive.
  A failed push is a warning, never a refusal of the person's action.
- `notify_stops`: key `sha256(inbox_address|own_intent_id)`, row
  `{ own_record_id, stopped_at_secs }`. A row applies only while the
  receiver's intent has that record id; a new version starts sending again
  (Q2 (a)). Rows older than 90 days are pruned in the counter prune step.

### D-F4-10. The drive's steps

```text
prune wire slot counters (and notify_stops)       existing, extended
withdrawals::run                                  existing
allow_list::push              client half, every node, ~1 sibling call
load settings; none -> return                     existing
feed rounds, refresh_staleness, policy rewrite    existing
matching_jobs::run            only if >= 1 200 ms left; at most 2 jobs
notify_queue::run             only if >= 500 ms left; 20 sends, 50 polls
```

Each new step returns `Ok(more)` and pushes its own warnings. An error in
one step is a warning: it does not stop the later steps and does not set
`again` (F2 review R4/R13). `again` is set when jobs or queued rows are left.
Each step checks the deadline before each job and each send.

### D-F4-11. `exchange.info` counts

`ExchangeInfoOutput`
([method/exchange.rs:46](../../../../crates/roym_core/src/method/exchange.rs#L46))
gains `#[serde(default)] matching: MatchingCounts { wants_cut,
offerings_cut, notifications_cut, daily_limited }`, read from one
`node_state` row the drive updates. Counts are since the node started
counting, not per day.

### D-F4-12. `open_to = members` (question 12)

`fn open_to_admits(host, settings, offering_item, wanter_did, cache_rows)`:
when the offering's `relationship.open_to` is `Members` and `member_of`
names one of this exchange's policy authorities, read the cached row
(`status_cache::cache_key(member_of, wanter)`,
[status_cache.rs:122](../../../../crates/roym_exchange/src/app/status_cache.rs#L122)).
No row: pass (the wanter's node checks before a bid or enquiry). A row:
pass only when it is valid now. Any other `open_to`: pass. The index row
gains `members_of: Option<String>` for an offering with `open_to: members`,
so the want job does not read envelopes. This narrows the backlog row
"The browse query cannot filter by `open_to`" (deferred-backlog.md:694).

### D-F4-13. The `inbox` service

- Collections: `notifications`, `allowed` (one row), `mutes`, and a
  `wire_slots` collection for the day counters (`wire_slot`'s `SlotStore`).
- `inbox.notify` input (`deny_unknown_fields`), as EM doc:496-504. Checks,
  in this order:
  1. Caller: `Internal`, or `Verified(did)` with `did` in `allowed`.
     Otherwise `not-my-exchange`. This check reads one row and writes
     nothing, so a stranger's call costs one read.
  2. Day slot: `bump(host, INBOX_STORE, caller_or_internal, now, 20,
     Window::Day)`. Over it: `rate-limited` (Q3).
  3. The request is at most 80 KiB (the signed payload is at most 64 KiB,
     [envelope.rs:7](../../../../crates/signed_record/src/envelope.rs#L7)).
     Otherwise `too-large`.
  4. `own_intent_id` is not in `mutes`. Otherwise `muted`.
  5. The row id `sha256(key|role)` is not stored. Otherwise answer `{}`.
  6. `matched` verifies (`intent::verify_envelope`,
     [intent.rs:593](../../../../crates/roym_core/src/intent.rs#L593)),
     and fits the key: for role `wanter`, `matched` is an offer with
     `intent_id == key.offering_id` and record id `key.offering_record_id`,
     and `own_intent_id == key.want_id`; for role `offerer`, `matched` is a
     want with `intent_id == key.want_id`, and `own_intent_id ==
     key.offering_id`. Otherwise `not-verified` or `bad-key`.
  7. Store `{ id, key, role, own_intent_id, matched, source_exchange,
     caller, received_at_secs, seen: false }`; prune rows older than 30
     days and above 500 (oldest first, at most 50 deleted per write);
     record `inbox.match`.
- The inbox does not check that `own_intent_id` is really this person's
  intent. It cannot without a call to `catalog`, and EM-30 says it calls no
  one. A wrong id only puts a useless row in the owner's own list, from one
  of the owner's own exchanges.
- Local methods: `inbox.list { after?, limit? }` (newest first, limit at
  most 100, default 50) → `{ items, unseen }`; `inbox.mark-seen { ids }`
  (at most 100); `inbox.mute { intent_id }`, `inbox.unmute { intent_id }`,
  `inbox.mutes`. `inbox.set-allowed { exchanges }` and `inbox.address` use
  `admit::require_internal_method` and are not in the route table.
- Native and guest builds switch from `handle_invoke` to
  `handle_wire_invoke`
  ([native.rs:42](../../../../crates/roym_inbox/src/native.rs#L42)), as
  `obligation` does
  ([native.rs:47](../../../../crates/roym_obligation/src/native.rs#L47)).

### D-F4-14. The Hub

- `navigation.ts` gains `matches`; `main.ts` adds a lazy renderer
  `import("./matches/screen")`
  ([main.ts:176](../../../../crates/roym_web/ui/src/main.ts#L176)).
- `matches/screen.ts`: the list from `inbox.list`, newest first. Each item
  shows the role ("for your want" / "for your offering"), the matched
  intent's title, price or budget, and the exchange label from
  `exchange.sources`. It decodes the envelope with the existing intent
  display helpers. Buttons: **Open** (the offering page, as an exchange hit
  opens it), **Mark seen**, **Stop matches for this** (`inbox.mute`). A
  section **Muted** lists `inbox.mutes` with **Turn matches back on**.
- `matches/badge.ts`: the unseen count on the tab, refreshed by
  `onFeed` for kind `inbox.match` and after **Mark seen**.
- `wants/editor.ts` and `listings/editor.ts`: one checkbox each, sending
  `notify`.
- `wants/publish.ts`: after a publish succeeds, call
  `exchange.find-for-want { intent_id, published_only: true }` and show
  **First matches** with the existing find renderer
  (`wants/find_offerings.ts`).
- Strings go into `en.ftl` and `hi.ftl`.

### D-F4-15. `roymctl`

A new `apps/roymctl/src/commands/roym/inbox.rs` (list, mute, unmute, mutes,
mark-seen) with `call_and_print`, like `wants.rs`. `wants find` gains
`--published-only`. `intent set` gains `--notify`/`--no-notify`. Tests go in
`inbox/tests.rs`, not in `roym/tests.rs` (781 lines).

### D-F4-16. What waits

- Forwarded wants, `exchange.forwarded-match` and the friend half of IM-13
  (F5).
- Matching when an offering becomes listed without a new version
  (point 2.2-6).
- The callee's refusal word in the queued-call state (Q2 (b)).
- More want-reach policies (EM question 9).
- Push to wake a sleeping phone (the mailbox backlog row,
  deferred-backlog.md:414).

### D-F4-17. Where the new code goes

| Code | File |
| --- | --- |
| jobs queue/forget/run | `roym_exchange/src/app/matching_jobs.rs` (+ `matching_jobs/tests.rs`) |
| offering and want job | `matching_jobs/offering.rs`, `matching_jobs/want.rs` |
| reach policy | `roym_exchange/src/app/reach.rs` |
| `open_to` check | `roym_exchange/src/app/open_to.rs` |
| queue send/poll | `roym_exchange/src/app/drive/notify_queue.rs` |
| shared enqueue | `roym_exchange/src/app/drive/queued.rs` |
| allow-list push | `roym_exchange/src/app/drive/allow_list.rs` |
| inbox methods | `roym_inbox/src/app/notify.rs`, `app/list.rs`, `app/mutes.rs`, `app/allowed.rs` |
| inbox wire types | `roym_core/src/method/inbox.rs` |
| Hub | `roym_web/ui/src/matches/{screen,badge}.ts` (+ tests) |
| roymctl | `apps/roymctl/src/commands/roym/inbox.rs` (+ `inbox/tests.rs`) |

## 6. Step-by-step changes

Each step builds, and its tests pass, before the next. Run the targeted
tests for each step; run `mise run verify` at the end of each stage.

**S0. Checks before code** (no commit).
- `cargo nextest list -p syneroym-roym-exchange` and
  `-p syneroym-roym-inbox`: note the counts.
- Read the router path from `QueueOptions.retry_until_secs` to
  `max_wait_secs` (point 2.2-5), and the state a direct terminal refusal
  sets (`Rejected`). Write what you find into section 2.3's deviations if it
  differs.
- Confirm that a sibling call from `exchange` to `inbox` in a wake context
  arrives as `Caller::Internal` on both builds (fact 12, EM doc:188).

### Stage 1: the `inbox` service

**S1. Wire types.** `roym_core::method::inbox`: `NotifyInput`, `NotifyKey`,
`NotifyRole`, `ListInput`, `ListOutput`, `Notification`, `MuteInput`,
`MutesOutput`, `SetAllowedInput`, `AddressOutput`.

**S2. Service skeleton.** `SCHEMA_VERSION`, collections, `handle_wire_invoke`
on both builds, `WIRE_REACHABLE = [("inbox.notify", VerifiedOnly)]`,
`inbox.address`. T1.

**S3. `inbox.notify`, list, mutes.** D-F4-13. T2 to T7.

**S4. `inbox.set-allowed`.** T8.

**S5. Manifest and routes.** `mailbox_methods` for `inbox`; the five routed
methods in `roym_core::router`
([router.rs:74](../../../../crates/roym_core/src/router.rs#L74)); the
`method_contract` rows; parity scenarios 338 and 339 (T9).

### Stage 2: `inbox_address` and the allow-list

**S6. The record field.** D-F4-1 in `roym_core::intent`. T10.

**S7. `catalog` `notify`.** `depends_on` adds `inbox`; `SetIntentInput`;
the payload builder; parity scenario 340. T11, T12.

**S8. The allow-list push.** `drive/allow_list.rs`, the three calls in
`client_sources.rs`, `exchange` `depends_on` adds `inbox`. T24.

### Stage 3: matching and sending

**S9. Index fields and policy.** D-F4-2, D-F4-5, D-F4-12. `exchange.reindex`
writes the new fields. T13, T18, T26.

**S10. Jobs.** D-F4-3, D-F4-4, D-F4-6; the wake event; `finish_publish` and
`withdraw_publication` calls. T14 to T17, T19, T20, parity scenario 341
(T25: the reverse sieve and the job on real SQLite).

**S11. The queue.** D-F4-7, D-F4-8, D-F4-9 (stops); `drive/queued.rs`
shared with withdrawals. T21, T22.

**S12. The drive and info.** D-F4-10, D-F4-11. T27, T28.

**S13. `find-for-want` `published_only`.** T23.

**S14. Substrate tests.** T29 (two nodes, allow-list and mailbox), T30 (one
node, `Internal`).

### Stage 4: the Hub, `roymctl`, story 94 and docs

**S15. Hub.** D-F4-14. T31 to T33.

**S16. `roymctl`.** D-F4-15. T34.

**S17. Story 94** (section 9) and the close-out (sections 8 and 9).

## 7. Tests and checks

### 7.1 Tests

| # | Test | Where | Proves |
| --- | --- | --- | --- |
| T1 | `inbox.ping`, `inbox.address` answers the service id; `inbox.address` and `inbox.set-allowed` refuse a person's call with `-32013`; no outbound call | `roym_inbox` `app/tests.rs` | B4 |
| T2 | `inbox.notify`: an allowed verified caller is stored; a caller not in `allowed` gets `not-my-exchange` and writes nothing; `Internal` is admitted | `app/notify/tests.rs` | IM-16, EM-30 |
| T3 | a repeat key answers `{}` and stores nothing new; no second event | same | IM-14 |
| T4 | `matched` that does not verify gives `not-verified`; one that does not fit the key or role gives `bad-key`; over 80 KiB gives `too-large` | same | EM-30 |
| T5 | a muted `own_intent_id` gives `muted`; after `unmute` it is stored | same | EM-32, IM-17 |
| T6 | the 21st call in a day from one exchange gives `rate-limited` with the retry code through `handle_wire_invoke`; `Internal` counts under `internal`; another exchange has its own count | same | IM-17, Q3 |
| T7 | one `inbox.match` event per stored row, subject `own_intent_id`; `inbox.list` newest first with `unseen`; `mark-seen`; the 30-day and 500-row prune | same and `app/list/tests.rs` | IM-18 |
| T8 | `set-allowed` replaces the list; over 256 entries is refused | `app/allowed/tests.rs` | D-F4-9 |
| T9 | parity: `inbox.notify` (`Internal`), list, mute and their refusals give the same answers on both builds; `method_contract` shapes | parity scenarios 338, 339; `method_contract` | both builds |
| T10 | `inbox_address` round-trips in a signed intent; too long and not `did:key` are refused; an old envelope without it verifies | `roym_core` `intent/tests` | B1 |
| T11 | `intent.set`: a new want gets `inbox_address`, a new offering does not; `notify: true/false` wins; an update without `notify` keeps the state; a failing sibling gives `inbox-unavailable` | `roym_catalog` `intent_ops/tests` | B2, Q4, question 10 |
| T12 | parity: `intent.set` with `notify` gives the same envelope fields on both builds | parity scenario 340 | both builds |
| T13 | `build_index_rows` writes `inbox_address`, `notify`, `want_query` (equal to `query_for_want`), `members_of`; `exchange.reindex` writes them | `search_ops/tests.rs` | D-F4-2 |
| T14 | offering job: wants in the offering's category and in its group are found; a want in another category, without `notify`, closed, unlisted or withdrawn is not; area and attributes are checked by the evaluator | `matching_jobs/tests.rs` | IM-10, IM-4 |
| T15 | for every want in the shared 30-intent fixture, the offering job's pairs equal `matching::pair` over the same intents | `matching_jobs/tests.rs` with `fixtures_filters` data | one rule (point 2.2-7) |
| T16 | want job: only offerings with `notify` are queued, as role `offerer` | `matching_jobs/tests.rs` | IM-11, question 10 |
| T17 | an intent without `inbox_address` is never queued | same | EM-31 |
| T18 | `default_reach` for both job kinds; no friends | `reach/tests.rs` | EM-42 |
| T19 | 600 matching wants: 500 read, `wants_cut` 1; 60 matches: 50 queued, `notifications_cut` 1 | `matching_jobs/tests.rs` | EM-29 |
| T20 | a withdrawn want deletes its job and its queued rows; a sent row is kept until its status is read | same | IM-13 (half), B8 |
| T21 | send: frame is `["<json>"]`, `deposit_first: true`, key `nt:<sha256>`, `retry_until` is the earlier of close time and 7 days; a same-node receiver gets a sibling call; 21st send to one receiver in a day waits and counts `daily_limited`; a past-`retry_until` row is deleted | `drive/notify_queue/tests.rs` (`TestHost::tracked_calls`) | IM-14, IM-15, IM-17 |
| T22 | status: `Delivered` deletes, `Rejected` writes a stop and blocks the next job for that receiver and intent version, a new version sends again, `GivenUp` deletes only the row | same (`TestHost::set_queued_status`) | EM-32, Q2 |
| T23 | `find-for-want { published_only }` uses only live `published_to` exchanges; none gives `not-published` | `client_find_for_want/tests.rs` | IM-9, Q1 |
| T24 | the allow-list push: sources first, then live `published_to`; 256 cap; pushed on change, after an hour, and after add/remove/publish; a failed push is a warning | `drive/allow_list/tests.rs` | IM-16 |
| T25 | parity on real SQLite: the reverse sieve (`$regex` codes, `notify`, listed) returns the same set as the evaluator; one offering job and one want job queue the same rows on both builds | parity scenario 341 (`exchange_matching.rs`) | point 2.2-8 |
| T26 | `open_to: members`: no cached row passes; a valid row passes; an invalid row fails; another authority passes | `open_to/tests.rs` | question 12 |
| T27 | the drive: allow-list push runs on a node with no settings; jobs skip with less than 1 200 ms; an error in jobs does not stop the queue and does not set `again`; `again` when work is left | `drive/tests.rs` | D-F4-10 |
| T28 | `exchange.info` shows the counts; an old answer without `matching` still reads | `roym_exchange` tests, `method/exchange` tests | B12 |
| T29 | two nodes: B runs an exchange; A (buyer) adds it as a source and publishes a want; C (seller, third node) publishes a matching offering; A's `inbox.list` shows one notification within a few drives; a node not on A's list is refused; A mutes the want, C publishes a new version, A gets nothing new | `crates/substrate/tests/roym_match_notify_e2e.rs` (new, `SubstrateTestContext`, `common/roym_want.rs`) | IM-10, IM-16, EM-32 across nodes |
| T30 | one node with a mailbox for A: A is offline when B sends; A pulls and stores it; plus a one-node case where the exchange and the wanter share the node (`Internal`) | same file, `common/roym_mailbox.rs` | IM-15, EM-30 (EM doc:522) |
| T31 | Matches screen: list, mark seen, mute, unmute, the count from `onFeed` | `matches/screen.test.ts`, `matches/badge.test.ts` | B15, IM-18 |
| T32 | the editors send `notify`; the want box is ticked by default, the offering box is not | `wants/wants.test.ts`, `listings` tests | Q4, question 10 |
| T33 | after publish, **First matches** calls `find-for-want` with `published_only` | `wants/publish.test.ts` | IM-9 |
| T34 | `roymctl roym inbox` parsing and output | `inbox/tests.rs` | B16 |
| T35 | story 94 | `demo/94-roym-match-notify.spec.ts` | demo |

### 7.2 Checks

- `mise run verify` with no `--skip` at the end of each stage.
- `cargo nextest list` shows every new test (S0 counts).
- `mise run build:roym` before parity, after every `roym_*` change.
- `python3 .github/scripts/check-planning-refs.py` before each push.
- `cargo dupes report` over the changed files: the shared enqueue helper
  leaves no copy of `enqueue_current`.
- `wc -l` on `publication_ops.rs` (at most 740) and on the Hub files in
  section 7.4 before each commit.
- Wire shapes on real nodes (T29, T30), not only in the parity harness.

### 7.3 How F4 avoids the kinds of findings in earlier reviews

- **F2 R1, the queued frame**: every queued call uses `["<json>"]`, and T21
  asserts the params.
- **F2 P3, the own service**: a same-node receiver is a sibling call (T21,
  T30).
- **F2 P2, the probe**: `deposit_first: true`, so no send waits 2 s.
- **F2 P22 and F3 R1/R9, bounded rows per drive**: jobs read at most 800
  rows; the queue examines at most 50 and sends at most 20; each loop
  checks the deadline.
- **F1b P1, meter stranger-reachable paths**: `inbox.notify`'s first check
  reads one row and writes nothing; the day counter is written only for an
  allowed caller.
- **F2 R4/R13, step errors**: each new drive step turns an error into a
  warning and does not set `again` (T27).
- **F3 P2, `TestHost` and `$regex`**: the reverse sieve is checked on real
  SQLite (T25).
- **F3 R11, backlog rows narrowed, not deleted**: section 8 changes the
  `open_to` and **Find offerings** rows.
- **F3 R14, resume rows out of export**: the new collections are not
  exported, and the export lists are checked in T13's neighbour test.
- **F1b R4, stop values**: section 7.4.
- **Every review: a test for every ticked criterion**: section 3.1 names
  them; the implementer fills the Test cells.
- **Imports and why-comments**: grep for `::` chains and planning ids before
  each push.

### 7.4 Size

| File | Lines | Plan |
| --- | --- | --- |
| `roym_exchange/src/app/publication_ops.rs` | 727 | about 10 lines; jobs in `matching_jobs.rs` |
| `roym_exchange/src/app/status_cache.rs` | 646 | no change; `open_to.rs` reads through its public functions |
| `roym_exchange/src/app/browse_ops.rs` | 521 | `read_listed` visibility only |
| `roym_exchange/src/app/search_ops.rs` | 452 | about 25 lines |
| `roym_core/src/intent.rs` | 641 | about 15 lines |
| `roym_catalog/src/app/intent_ops.rs` | 662 | about 20 lines; the sibling call in `intent_ops/inbox_address.rs` |
| `roym_web/ui/src/screens/exchanges.ts` | 789 | no change |
| `roym_web/ui/src/listings/editor.ts` | 571 | about 10 lines |
| `roym_web/ui/src/main.ts` | 372 | 1 line |
| `roymctl/src/commands/roym/tests.rs` | 781 | no new tests here |
| parity `helpers.rs` | 977 (capped) | no change; new scenarios in `inbox.rs` and `exchange_matching.rs` |

About 75 files change: about 18 in stage 1, 12 in stage 2, 25 in stage 3,
20 in stage 4.

**Stop values.** Stop and ask the owner when one trips:
- one offering job over 500 matching wants takes more than 1 s on the WASM
  build (T19 timed once by hand; not a CI assertion);
- a drive with a full job and 20 sends goes past its 3 s work time;
- a function needs `#[expect(clippy::too_many_lines)]` outside tests;
- the duplication percent rises.

## 8. Deferred backlog

Change:
- "The browse query cannot filter by `open_to` or by extension"
  (deferred-backlog.md:694): `open_to` is checked in matching at the
  exchange; the search filter and the extension filter stay.
- "Find offerings sends to every exchange the person uses" (:725): the
  **First matches** search after a publish uses only the published
  exchanges; the **Find offerings** button still sends to every exchange.

Add:
- The exchange cannot read the callee's refusal word, so it stops on any
  final refusal (Q2 (b); TBD).
- An offering listed later by the status cache, with no new version, is not
  matched (point 2.2-6; TBD).
- More want-reach policies than the default (EM question 9; TBD).
- `inbox_address` in already published intents names the old node after a
  restore, until each intent is saved again (point 2.2-10; TBD).
- Old index rows need `exchange.reindex` to carry `inbox_address` and the
  stored want query (pre-release; until release).
- A notification through a mailbox arrives at the receiver's next pull, not
  at once (point 2.2-4; TBD, with the mailbox "push to wake" row).
- The inbox does not check that `own_intent_id` is the person's own intent
  (D-F4-13; TBD).
- The allow-list holds at most 256 exchanges (D-F4-9; TBD).

Keep: "Forward searches more than one hop" (:682), "The host does not
enforce which services call other nodes" (:683): F4 adds no service that
calls other nodes.

## 9. Living docs and the change docs at close-out

- `docs/developer-guide.md`: "Build a Roym client": `inbox.*`, `notify` on
  `intent.set`, `published_only`, the `inbox.match` event, the
  `exchange.info` counts; the operator note about `exchange.reindex`; the
  manifest list of services with a mailbox.
- `docs/system-architecture.md`: the Roym section: matching at the
  exchange (jobs, queue, the drive's order) and the `inbox` service.
- `docs/system-requirements-spec.md` `[P2P-DSC]`, as the IM doc's
  close-out asks.
- The user guide, if it has a Wants or Exchanges section: the two
  checkboxes, **First matches**, the **Matches** tab, mute.
- `docs/TERMINOLOGY.md`: "match notification", "standing want",
  "allow-list" (inbox), if not there.
- AGENTS.md's architecture paragraph: `inbox` is no longer a shell (wire
  table, mailbox, methods, the event), `exchange` depends on `inbox`,
  `catalog` depends on `inbox`, the wake event `exchange.job`, the drive's
  new steps.
- The EM doc: the F4 Tasks row ticked; Deviations (2.3); the Test cells of
  EM-29 to EM-32 and EM-42; the close-out list.
- The IM doc: the Test cells of IM-9 to IM-11 and IM-14 to IM-18, and
  IM-13's half; the Tasks rows "Standing wants, both match directions"
  (stays open for forwarding, F5) and "The `inbox` service ..." ticked;
  Deviations (2.3).
- The IN doc: the deviation (2.3).
- [task.md](task.md): update the F4 row to say what was built.
- Demo: a new story `crates/substrate/tests/e2e/demo/94-roym-match-notify.spec.ts`:
  a buyer publishes a want for a size M kurta to the exchange and sees
  **First matches** (empty); a seller publishes a matching kurta; the
  buyer's **Matches** tab shows 1 and the match; the buyer taps **Stop
  matches for this**; the seller publishes a new version; nothing new
  arrives. List it in the EM doc's `demo:` list.
- [status.md](status.md): the F4 row at each step.

## 10. Exit criteria

- Every row of section 3.1 has a test that passes and a filled Test cell.
- T1 to T35 exist and pass; `cargo nextest list` shows them; the reverse
  sieve is checked on real SQLite (T25).
- `mise run verify` passes with no `--skip`.
- `mise run demo` runs story 94.
- The ratchets are recorded (duplication, oversized list).
- The change docs have their Deviations and Test cells; the backlog is
  updated (section 8).
- No comment cites a plan, slice or review id.

## 11. What F4 does not do

- No forwarded wants, no `exchange.forwarded-match`, no friend exchanges
  (F5). IM-12 and the friend half of IM-13 are F5.
- No want-reach policy other than the default.
- No `first_page` in the publish answer (Q1 (a)).
- No new host or router feature: no refusal word in the queued-call state
  (Q2 (a)).
- No matching on a timer and no matching when only the listed window
  changes.
- No `open_to` filter in the search.
- No push notification to a sleeping device.
- No change to search results, their order, the publish answer, admission,
  the status cache or withdrawals.
