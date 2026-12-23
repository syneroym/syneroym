# M08F slice F4 — Matching and notifications: implementation plan

*Reader: the developer (or AI) who carries out slice F4, the tool that reviews
this plan, and the project owner, who answers the questions in section 2.1. You
do not have the planning conversation. This plan is meant to stand alone.*

**Status: plan written 2026-12-21 by Claude Opus 5.5 (Claude Code). Plan
review rounds 1 and 2 folded in and all six owner answers (Q1 to Q6)
recorded by DeepSeek v4.1 Flash (OpenCode), 2026-12-21.**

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

**Size and PR.** About 80 files change (section 7.4). Q6 is answered (a):
one branch and one PR with four stages (as F2 and F3). The P1 to P8 fixes
are folded into the plan steps; their queue, send and matching parts are in
stage 3.

**Extra points.** The prompt's field for extra points of this slice was "none".

## 0. Read first, and the rules

- `AGENTS.md`, all of it. The rules this slice touches most:
  - Function length (100 lines) and match arms (about 10 lines). The drive
    ([drive.rs:56](../../../../crates/roym_exchange/src/app/drive.rs#L56))
    grows by two steps. Each step is its own function in its own file.
  - File size (800 lines). `publication_ops.rs` is at 727 lines; F4 adds
    only two calls and the `same_version` hand-off to it (section 7.4). New
    code goes in sibling files.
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

Owner answer: (a), 2026-12-21. Fix P5 first: a same-version replay of
`exchange.publish` must not queue a job again, and a finished notification
row is kept as `done` until its memory time ends (30 days after queueing or
the want's close time, whichever is earlier), the intent is withdrawn, or its
`inbox_address` changes; a new want version does not send an old match again
(P20, P24). The first page is the client's `find-for-want { published_only: true }`
search after the publish; recorded as D-EM-25 and in the IM-9 deviation.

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

Owner answer: (a), 2026-12-21, with two changes (P8). Each stop ends 24
hours after it is written, not after 90 days, so a late allow-list or a
lifted mute recovers. The exchange checks the frame size before sending,
with the same shared limit as the inbox, and drops an oversized row without
sending it. The inbox's `too-large` limit is that same constant. A stop
behind a mailbox can come late or never, and the backlog row says so.
Recorded as D-EM-26.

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

Owner answer: (a), 2026-12-21. The router already retries `rate-limited`.
Fix P1 and P6: both day-counter keys start with `day:` and the inbox prunes
its old counters; a refused row stores `not_before_secs` for the next day
and counts `daily_limited` once per row per day, so it never blocks rows
for another receiver. Recorded as D-EM-27.

**Q4. Does a want carry `inbox_address` by default?**
Question 10 (EM doc:766) decided "off" for offerings. EM-31 says "a want
with it gets match notifications", and does not say the default.
- (a) On for a want: **Tell me about new offerings** is ticked; the person
  can untick it.
- (b) Off for both kinds.

Recommendation: (a). A want exists to find offerings, and the wanter's own
exchanges are the only senders (IM-16). A person who does not want them
unticks the box or mutes the want.

Owner answer: (a), 2026-12-21, only with the P2 consent check. The
notification carries `own_issuer` from the exchange's verified index row,
never from the request. The inbox refuses `not-yours` before any slot when
it differs from this node's owner DID (`signing::owner_did`). The exchange
keys its day counter by `(inbox_address, own_issuer)`. A re-save without
`notify` keeps the current version's state; existing tests that save a want
get the shared `inbox.address` handler helper (P12). Recorded as D-EM-28.

**Q5. Where does the Hub show matches?**
- (a) A new tab **Matches**, with a count of unseen notifications, the
  list, mute and unmute.
- (b) A section on each want in the Wants screen, and on each offering in
  Listings.

Recommendation: (a). One list is the place a person checks for "anything
new". It is a lazy chunk, like Wants, so the first paint does not grow.
`exchanges.ts` (789 lines) and `listings/editor.ts` (571) do not grow with
a list. (b) also needs a cross-screen count.

Owner answer: (a), 2026-12-21. Put the badge's size cost in section 7.4
(P14). The screen hides matches of a want that is closed or withdrawn, and
resolves the own intent title with `intent.get` (P12). A notification has
no membership label; showing one is out of scope. Recorded as D-EM-29.

**Q6. One PR or two?**
- (a) One branch and one PR, in four stages (section 6). `mise run verify`
  runs at the end of each stage.
- (b) Two PRs: (1) `inbox` and `inbox_address`; (2) matching, sending and
  the Hub.

Recommendation: (a), as F2 and F3. Stage 1 (the `inbox` service) can be
reviewed on its own commit, and nothing in stage 1 is visible before
stage 3 sends notifications.

Owner answer: (a), 2026-12-21. One branch and one PR with the four stages.
Fix P1 to P8 inside stage 3, not later: the queue, send and matching fixes
are folded into the steps of section 6. Stage 1's inbox still carries the
wire fields and checks they need (P1 to P3, P8, P9), so every stage's tests
pass when built. Recorded as D-EM-30.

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
   The allow-list push is client-half work too. D-F4-10's `work_queues`
   helper runs it on every node: with no settings, only the allow-list push
   runs; with settings, the order is feed rounds, policy rewrite, allow-list
   push, match jobs, notification queue. The feed stops early when work is
   queued, so the new steps always get time (P7). An EM deviation records
   the order.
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
5. **The time to live.** The mailbox deposit lives for
   `OPEN_MAX_TTL_SECS.min(max_wait_secs)` (7 days at most,
   [mailbox.rs:336](../../../../crates/router/src/proxy/mailbox.rs#L336)),
   but `max_wait_secs` is `proxy_outbox::max_wait_secs(created_at_ms, now_ms)`
   ([proxy_outbox.rs:61](../../../../crates/router/src/proxy_outbox.rs#L61)):
   what is left of the row's 30-day age limit. `retry_until_secs` only stops
   new attempts; it does not set the deposit time-to-live. So F4 sends
   `valid_until_secs` (the earlier of the want's close time and now plus
   7 days) in `inbox.notify`, and the inbox refuses after it (`expired`,
   final) and filters it out of `inbox.list`. `retry_until_secs` stays too,
   to stop pointless sends. S0 confirms this router path and records the
   gap in the IM-15 deviation.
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
12. **`publication_ops.rs` is at 727 lines.** F4 adds only two calls,
    `matching_jobs::after_publish(host, &row, same_version, now)` and
    `matching_jobs::forget(host, intent_id)`, and passes `same_version`
    into `finish_publish` (about 6 lines; cap 800). The job code lives in
    `matching_jobs.rs`.
13. **IM-13 has two halves.** "Closing a want ends all matching for it at
    every exchange that holds it." F4 does the half at the exchange the want
    was published to: a withdrawn version deletes the want's jobs and its
    queued notifications, and a closed want is no longer listed. The friend
    half (forwarded wants) is F5. F4 fills the IM-13 Test cell with its
    half and leaves the row open for F5.
14. **The inbox owner check.** `signed_write` signs every intent with the
    installation's owner DID (`signing::owner_did`) and refuses an envelope
    whose issuer differs. So the issuer on an exchange's verified index row
    is the DID `inbox` reads as its own owner. F4 carries it as `own_issuer`
    from the index row, never from the request, and the inbox refuses
    `not-yours` before any slot. S0 confirms this on both builds.
15. **The send-time check.** A queued notification is rechecked when it is
    sent: both index rows still have the stored record ids, both pass
    `status_cache::listed`, and the receiver's own row still has the same
    `inbox_address` and `notify`. Anything else drops the row and counts
    `dropped_stale`. This closes the gap where a hide, a suspension, a
    revocation or a new version could carry a stale record out of the
    exchange.

### 2.3 Deviations the implementer writes

Into the **EM doc**, Deviations section (EM doc:900), under a new heading
"Written while building M08F F4":
- **Standing wants are the want rows of the search index** (D-F4-2). No
  `standing_wants` collection. Forwarded wants (F5) need their own store.
- **The drive's order and time** (point 2.2-2; D-F4-10): `work_queues` runs
  the allow-list push on every node, reserves time before the feed rounds
  when jobs or queued rows exist, and turns feed-step errors into warnings
  so the new steps still run.
- **Same-node notifications are sibling calls** (point 2.2-3).
- **Notifications are sent with `deposit_first: true`** (point 2.2-4).
- **EM-32: the exchange stops on any final refusal**, not only on `muted`
  (Q2 (a)); each stop ends 24 hours after it is written; the exchange checks
  the frame size before sending and leaves a `too-large` row unsent; a stop
  behind a mailbox can come late or never (P8).
- **EM-30: the inbox daily limit keeps the word `rate-limited` and is
  retried later** (Q3 (a)); both day keys start with `day:` and the inbox
  prunes old counters (P1); a refused row stores `not_before_secs` and
  counts `daily_limited` once per row per day (P6); `inbox.notify` check
  order is caller, owner issuer, size, repeat, expiry, mute, verify, then
  day slot just before the write (P9).
- **Own issuer consent check.** `inbox.notify` carries `own_issuer` from
  the exchange's verified index row; the inbox compares it with
  `signing::owner_did` and refuses `not-yours` before a slot; the exchange's
  day key is `(inbox_address, own_issuer)` (P2).
- **The allow-list is capped at 256 entries**, sources first (D-F4-9), and
  `publish-to-source` pushes the list with a new target before its remote
  call (P19).
- **The first page of IM-9 comes from the client** (Q1 (a)).
- **Notification queue states and bounds** (D-F4-7, D-F4-8): `done` and
  stopped `sent` rows stay until their memory time (`keep_until_secs`: the
  want's close time or 30 days after queueing, whichever is earlier),
  withdrawal or an `inbox_address` change; `retry_until_secs` is for sending
  only; a new want version does not re-send an old match; `Ok(None)` and
  `GivenUp` never re-enqueue; a queued row is rechecked at send with
  `dropped_stale`; the size cap is a shared constant below 64 KiB counted
  after JSON escaping, and size drops count in `notifications_oversize`;
  sent rows are polled oldest-polled first by `last_polled_secs` and never
  reserve feed time or set `again`; the 5 000-row cap counts only pending
  work (`queued` and unstopped `sent`), while finished rows have their own
  50 000-row cap and oldest-evicted count `notifications_evicted`;
  `inbox.list` answers at most 768 KiB with a cursor.

Into the **IM doc**, Deviations section (IM doc:171):
- **IM-9: the first page is a client search right after the publish**
  (Q1 (a)).
- **IM-10: pairs with the same issuer are skipped**, and every new offering
  version notifies again up to the daily limit; dedupe per
  `(want_id, offering_id)` for a week is a backlog row (P10).
- **IM-13: F4 builds the half at the publishing exchange; F5 the friend
  half** (point 2.2-13).
- **IM-15: the time to live is enforced by `valid_until_secs` checked in
  the inbox**, not by the mailbox deposit (P3).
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
| EM-29 | `match_jobs` written by publish only for a new record id, worked by the drive; at most 500 wants per offering version, 500 offerings per want version, 50 notifications per version; 5 000 jobs max; `exchange.info` counts each cut, drop, oversize drop and daily limit | S9 to S12 | T14 to T21, T25, T36 |
| EM-30 | `inbox` deployed `public` with optional mailbox; `inbox.notify` only from the allow-list or `Internal` (slot key `internal`); owner issuer (`not-yours`), shared size cap, idempotency, expiry, mute, signature, then daily limit with `day:` key; one `inbox.match` event; no keys | S1 to S5, S8 | T1 to T9, T29, T30 |
| EM-31 | `inbox_address` on the intent under the owner's signature; a want has it by default (Q4), an offering only when ticked; a re-save without `notify` keeps the state; only an intent with it is notified, and the receiver's issuer must match the inbox owner (P2) | S6, S7, S9 | T10 to T13, T16, T17 |
| EM-32 | `inbox.mute`/`unmute`/`mutes`; a muted intent is refused; the exchange stops for that receiver and intent version on any final refusal (Q2 (a)); a stop lasts 24 hours and an oversized match is never sent (P8) | S3, S11 | T5, T22 |
| EM-42 | one want-reach policy function with the default policy only: wanters always, only opted-in offerers, no friends yet | S9 | T18 |

**Intent matching doc** (IM doc:77-87).

| Id | What F4 builds | Step | Tests |
| --- | --- | --- | --- |
| IM-9 | the Hub's **First matches** after a publish, through `exchange.find-for-want { published_only }`; a same-version replay does not queue a job (P5) | S10, S13, S15 | T23, T33, T36 |
| IM-10 | an offering version is matched against standing wants and each matching wanter is notified once per offering version; pairs with the same issuer are skipped (P10) | S10, S11 | T14, T15, T19, T29 |
| IM-11 | a want version is matched against this exchange's opted-in offerings and their owners are notified; pairs with the same issuer are skipped (P10) | S10, S11 | T16, T17, T29 |
| IM-13 | the publishing exchange's half: a withdrawn want drops its jobs and queued notifications on either side; a closed want is not matched. F5 does the friend half | S10, S12 | T20 |
| IM-14 | `inbox.notify` with the key `(want_id, offering_id, offering_record_id)` and the matched envelope; a repeat is checked before the day slot and has no new effect | S3, S11 | T3, T4, T21, T36 |
| IM-15 | queued call with `deposit_first: true`; its `retry_until_secs` stops sends and `valid_until_secs` makes the inbox refuse after the earlier of the want's close time and 7 days (P3) | S11 | T21, T30 |
| IM-16 | the node builds the allow-list (sources plus live `published_to`) and pushes it before a new publish call and on change, hour, add/remove; others get `not-my-exchange` | S4, S8 | T2, T24, T29 |
| IM-17 | 20 a day per exchange per receiver at both ends, with `day:` keys and `not_before_secs`; mute per intent | S3, S11 | T5, T6, T22 |
| IM-18 | `inbox.match` event with the own intent id as subject; the Hub refreshes on it | S3, S14 | T7, T32 |

IM-12 is F5. IM-13 stays open for F5.

**Intents doc:** no criterion. One deviation (section 2.3).

**Value exchange doc:** no row.

### 3.2 Schema versions

- `exchange` `SCHEMA_VERSION` stays 12
  ([app.rs:50](../../../../crates/roym_exchange/src/app.rs#L50)). The new
  collections `match_jobs`, `notify_queue` and `notify_stops` are node-local
  work queues and are not exported, like `withdrawals` today. The index rows
  gain fields and indexes (D-F4-2, P16), but the index is not exported and
  import rebuilds it (`rebuild_search_index`,
  [search_ops.rs:403](../../../../crates/roym_exchange/src/app/search_ops.rs#L403)).
  A running node's old index rows read the new fields as their defaults (no
  `inbox_address`, no stored query, no `members_of`) until `exchange.reindex`
  runs; the new `kind` and `notify` indexes also need `exchange.reindex`.
- `catalog` `SCHEMA_VERSION` stays 11. The intent payload gains an optional
  field; old envelopes and old bundles read with it absent.
- `inbox` keeps `schema_version` 1
  ([app.rs:14](../../../../crates/roym_inbox/src/app.rs#L14)), now as a
  `SCHEMA_VERSION` constant: the shell stored nothing, so this is the first
  schema. Its collections (`notifications`, `allowed`, `mutes` and
  `wire_slots`) are not exported and not in any bundle: a notification can
  be sent again, and a restore changes the routing id anyway (point
  2.2-10).

## 4. Behaviour-change audit

Every wire or behaviour change. Everything not listed stays the same.

| # | Change | Who sees it |
| --- | --- | --- |
| B1 | The intent record gains `inbox_address: string?` (both kinds, at most `MAX_SHOP_ADDRESS_LEN` bytes, a `did:key`). An old reader ignores it | every reader of an intent envelope |
| B2 | `intent.set` gains `notify: bool?`. Absent on a new intent: on for a want, off for an offering. Absent on an update: keep the current version's state (true when the prior version had `inbox_address`). When the effective value is on, `catalog` asks its sibling `inbox.address` and puts the answer in `inbox_address`; when that call fails, `intent.set` refuses with `inbox-unavailable`. The payload builder reads the prior version before choosing the default | Hub; `roymctl`; parity |
| B3 | Manifest: `catalog` `depends_on` adds `inbox`; `exchange` `depends_on` adds `inbox`; exchange wake `on_events` adds `exchange.job`; `inbox` gains `mailbox_methods = ["syneroym-roym:inbox/api@0.1.0#invoke"]` | deployment |
| B4 | `inbox` wire table: `inbox.notify` (`VerifiedOnly`). New local methods: `inbox.list` (answer capped at 768 KiB with `next_after`), `.mark-seen`, `.mute`, `.unmute`, `.mutes` (routed for the owner); `inbox.set-allowed` and `inbox.address` (sibling only, not routed). `inbox` answers wire refusals through `handle_wire_invoke`, so a refused notification is a refusal at the sender, not a delivery | other nodes; Hub; `exchange`; `catalog` |
| B5 | `inbox.notify` input gains `own_issuer` and `valid_until_secs`. Refusals in order: `not-my-exchange`, `not-yours`, `too-large`, `expired`, `muted`, `not-verified`, `bad-key` (the key does not fit `role`, `own_intent_id` or `matched`), `rate-limited` (retried later, Q3 (a)). A stored repeat key answers `{}` before the day slot. `too-large` uses the shared `MAX_NOTIFY_FRAME_BYTES` | exchanges |
| B6 | `inbox.match` event (subject: own intent id; item: notification id) for each new stored notification | Hub feed |
| B7 | `exchange.publish` of an active version, after the write, adds one `match_jobs` row and records one `exchange.job` event only when the record id changed; a same-version replay adds nothing. Its answer does not change | node |
| B8 | A withdrawn version, at the exchange, deletes that intent's jobs, its `notify_queue` rows by either side (queued, sent and done); a new version deletes queued rows and clears done/sent only when `inbox_address` changed | node |
| B9 | `exchange.drive`: the allow-list push (client half, every node); match jobs and the notification queue (server half). Feed rounds reserve `MATCH_RESERVE_MS` when work is pending; feed-step errors become warnings; bounded by time and rows (D-F4-10). `DriveOutput` gains no field; `again` is set when work is left | node |
| B10 | The exchange checks the frame size before queueing or sending, sends `inbox.notify` as queued calls with `deposit_first: true`, frame `["<json>"]`, idempotency key `nt:<sha256>`; a same-node receiver gets a sibling call instead | receivers |
| B11 | Index rows gain `inbox_address`, `notify` (bool), `want_query` (the stored `query_for_want`) and `members_of` (an offering with `open_to: members`). Search answers do not change | node; operators (`exchange.reindex`) |
| B12 | `exchange.info` gains `matching: { wants_cut, offerings_cut, notifications_cut, notifications_oversize, notifications_evicted, dropped_stale, daily_limited, jobs_dropped }`, each a count since the node started, with `#[serde(default)]` | anyone |
| B13 | `exchange.find-for-want` gains `published_only: bool?`; with `true`, the sources are this want's live `published_to` exchanges only; none gives the refusal `not-published` | Hub; `roymctl` |
| B14 | An offering with `open_to: members` and `member_of` naming one of this exchange's policy authorities is paired with a want only when the wanter has no cached row for that authority or a valid one (question 12) | wanters |
| B15 | Hub: **Matches** tab (count of unseen, list, mark seen, mute, unmute, hides closed or withdrawn own wants); **Tell me about new offerings** in the want editor (ticked); **Tell me about matching wants** in the offering editor (unticked); **First matches** after a want is published | people |
| B16 | `roymctl roym inbox list [--after] [--limit]`, `mute <intent_id>`, `unmute <intent_id>`, `mutes`, `mark-seen <id>...`; `roym wants find --published-only`; `roym intent set` gains `--notify`/`--no-notify` | operators, tests |
| B17 | Existing tests and callers that save a want now call the sibling `inbox.address`; a `TestHost` test without a handler fails. A shared helper registers the handler, and the parity harness uses the real `inbox` service. Re-saving an intent updates a stale `inbox_address` after a restore | tests; people after a restore |
| B18 | A notification carries no membership label, so the Hub shows no "in good standing" on a match; that is out of scope for F4 | people |
| B19 | The Matches tab resolves each item's own intent with `intent.get` for its title and hides a match whose own want is withdrawn or past its close time | people |

Not changed: the search answer, its order and its caps; `exchange.publish`'s
answer; the publishing policy, admission and the status cache; withdrawals
and their 2-send cap; the wire slot of `exchange` (600 an hour); the rule
that only `exchange` and `obligation` call other nodes (`inbox` calls no one,
D-F4-6); the event bus; mailbox formats and the router. Deferred: weekly
dedupe per `(want_id, offering_id)` (P10) and a membership label on a match
(B18).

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
  sets `inbox_address` from the rule in B2: read the prior version, take
  `notify` when given, else the prior `inbox_address.is_some()`, else the
  kind default (want on, offer off). When on, call sibling
  `inbox.address` and store the answer; failure is `inbox-unavailable`.
  When off, clear `inbox_address` to `None`. The call lives in a sibling
  helper `intent_ops/inbox_address.rs`. A restore from a bundle can leave
  the old node's address until the owner saves the intent again (B17).
- The shared test helper for `TestHost` tests, e.g.
  `testing::register_inbox_address(host, address)` in `roym_core`, registers
  the `("inbox", "inbox.address")` handler. The parity harness runs the
  real `inbox` service, so it needs no handler; the files that call
  `intent.set` for a want and must be checked or given the helper are
  `dual_build_parity/{fixtures_want.rs, fixtures_filters.rs, intent.rs,
  exchange_filters.rs, forward_record.rs, bundles.rs, exchange_publish.rs}`,
  `method_contract/{contract_intents.rs, contract_browse.rs,
  contract_browse_exchange_queries.rs, contract_images.rs,
  contract_storefront.rs, contract_variants.rs, shapes_catalog.rs,
  shapes_exchange.rs, shapes_transaction.rs}`, `roym_catalog` unit tests
  that call `intent_ops::set`, and the Hub tests in
  `wants/wants.test.ts` and `screens/listings.test.ts` whose mock server
  checks `intent.set` params. `intent.set` in `contract_intents` refusal
  cases still checks the prior refusal code before the sibling call.
- Why a sibling call and not the profile: the profile holds the person's
  `conversation_address` and `shop_address` because the person pastes them
  from `roymctl roym address`; no guest can read another service's routing
  id except by asking that service.

### D-F4-2. The search index holds the standing wants

- `BrowseIndexRow` gains four fields, written by `build_index_rows`
  ([search_ops.rs:137](../../../../crates/roym_exchange/src/app/search_ops.rs#L137)):
  - `inbox_address: Option<String>` (skip if none);
  - `notify: bool` (`#[serde(default)]`), true when `inbox_address` is set,
    so SQL can filter on it;
  - `want_query: Option<BrowseQuery>` (skip if none), set for a want to
    `matching::query_for_want(payload)`;
  - `members_of: Option<String>` (skip if none), set for an offering whose
    `relationship.open_to` is `Members` to its `member_of` DID (D-F4-12).
- `search_index_indexes`
  ([app.rs:167](../../../../crates/roym_exchange/src/app.rs#L167)) adds
  `kind` and `notify` to its four indexes (`intent_id`, `status`, `issuer`,
  `listed_until_secs`), so the reverse sieve does not scan every active
  row. `exchange.reindex` is needed on an old node for the new fields and
  indexes (pre-release, no migration).
- No `standing_wants` collection. A standing want is a want row that
  `listed_clauses(now, Want)`
  ([search_ops.rs:228](../../../../crates/roym_exchange/src/app/search_ops.rs#L228))
  admits. That is already "published here, active, listed and before its
  close time". A second copy would need its own writes on publish,
  withdrawal, rewrite and reindex.
- `exchange.search` never returns these fields: the answer is built from
  `browse` and the envelope, not from the row.

### D-F4-3. Match jobs

- Collection `match_jobs`, key `<intent_id>`, one row per intent (a new
  version replaces the job of the old one, so a fast series of saves makes
  one job): `{ intent_id, record_id, kind, queued_at_secs }`, with index
  `queued_at_secs`. Cap 5 000 rows: past that, the oldest rows are dropped
  and counted in `jobs_dropped`; a job older than 7 days is dropped without
  work (P16).
- `finish_publish`
  ([publication_ops.rs:250](../../../../crates/roym_exchange/src/app/publication_ops.rs#L250))
  receives `same_version` (already computed in `publish` at line 195 as
  `existing_row.record_id == record_id`) and, after the index and thumbnail
  write, calls `matching_jobs::after_publish(host, &row, same_version, now)`.
  Here `row` is a small `PublishedVersion { intent_id, record_id, kind,
  issuer, inbox_address }` built from the verified payload. `after_publish`
  does nothing when `same_version` is true (a replay queues no job and
  records no event, P5). For a changed record id it deletes stale queued
  `notify_queue` rows for this intent on either side (the rows with
  `own_intent_id` or `match_intent_id` equal to this intent, and rows whose
  `own_record_id` or `inbox_address` differ from the new version; D-F4-7).
  It does not delete `done` or `sent` rows for a new version, so an edited
  want does not re-send its old matches; it clears those rows only when the
  new version's `inbox_address` differs from the stored one (P20). It
  writes the job for an active version, and records `exchange.job`
  (subject: intent id, item: record id). A failure to write the job is logged in the
  publish's warnings and does not fail the publish: the publication is
  already stored.
- `withdraw_publication`
  ([publication_ops.rs:405](../../../../crates/roym_exchange/src/app/publication_ops.rs#L405))
  calls `matching_jobs::forget(host, intent_id)`: it deletes the job and
  every `notify_queue` row whose `own_intent_id` or `match_intent_id` is
  this intent, in every state (`queued`, `sent` and `done`) (B8, P20).
- These two calls and the `same_version` hand-off add about 6 lines to
  `publication_ops.rs` (P15).
- The wake's `on_events` gains `exchange.job`, so a publish starts a drive
  in seconds, not in up to 60 s.

### D-F4-4. An offering job (IM-10)

- `matching_jobs::run(host, settings, views, now, deadline_ms) ->
  Result<bool, String>` works at most 2 jobs per drive, oldest
  `queued_at_secs` first, checks the deadline before each job, and returns
  whether jobs remain (P17). `matching_jobs::has_work(host) ->
  Result<bool, String>` checks one page for a queued job row, for the feed
  reserve in D-F4-10.
1. Read the offering's index rows (`intent_id` = job's id, `record_id` =
   job's record id). None, or not listed now: drop the job. A job older
   than 7 days is dropped.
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
   with the query read from the row instead of built again. Skip a pair
   whose want issuer equals the offering's issuer (P10).
5. The want-reach policy (D-F4-5), then the `open_to` check (D-F4-12),
   then queue one notification per matching want (D-F4-7), role `wanter`.

The area is not in the SQL sieve: an offering can state many areas, and the
category plus `notify` sieve already keeps the read small. The evaluator
checks the area.

### D-F4-5. The want-reach policy (EM-42)

One pure function in `roym_exchange::app::reach`:
`fn default_reach(want: &IntentPayload, matches_so_far: usize,
settings: &ExchangeSettings, job_kind: JobKind) -> Reach { notify_wanter:
bool, notify_offerer: bool, forward_to_friends: false }`. The default
policy: an offering job notifies each matching wanter; a want job notifies
each matching offerer whose offering carries `inbox_address`; nothing goes
to friends (F5). It takes the want, the count of matches so far and the
exchange settings, as EM doc:480 says, so a later policy changes only this
function. A unit test pins the default.

### D-F4-6. A want job (IM-11)

1. Read the want's index row and its `want_query`. None: build it from the
   envelope in `publications` with `query_for_want` (an old row), and check
   `listed` as usual.
2. The filter is `exchange_filter`'s result plus `{ "notify": true }`:
   offerings that opted in. `exchange_filter(query_part, query, now,
   extra_clauses: &[Value])` in
   [browse_ops.rs:150](../../../../crates/roym_exchange/src/app/browse_ops.rs#L150)
   appends each extra clause after the listed clauses; the want job passes
   `&[json!({ "notify": true })]`, and every existing caller passes `&[]`
   (P17).
3. Read with `read_listed`
   ([browse_ops.rs:159](../../../../crates/roym_exchange/src/app/browse_ops.rs#L159)),
   made `pub(in crate::app)`, with the new signature `read_listed(host,
   query_part, ctx, ceiling, page_size, extra_clauses, cache_rows)`. The
   want job passes ceiling 500, page size 100 and the `notify` clause; it
   already applies the listed check and the area refinement. A cut adds one
   to `offerings_cut`. Existing callers (`compute_facets`, `scan_matches`,
   `ranked::scan_ranked_matches`) pass `&[]` and keep their current
   ceilings and page sizes.
4. `browse::evaluate` each row, as `scan_matches` does
   ([browse_ops.rs:209](../../../../crates/roym_exchange/src/app/browse_ops.rs#L209)).
   Skip a pair with the same issuer (P10).
5. Policy, `open_to`, then queue, role `offerer`.

`inbox` itself calls no one; only `exchange` sends (EM-3 stays true).

### D-F4-7. The notification queue

- Collection `notify_queue`, key `nt:<sha256(want_id|offering_id|offering_record_id|role)>`,
  row: `{ key, role, own_intent_id, own_record_id, own_issuer,
  match_intent_id, matched_record_id, inbox_address, source_exchange,
  retry_until_secs, keep_until_secs, state: queued|sent|done, stopped: bool,
  tries, queued_at_secs, not_before_secs, daily_limited_day,
  last_polled_secs }`.
  `source_exchange` is this exchange's own routing id
  (`admit::service_id`). Declare indexes on `state`, `not_before_secs`,
  `own_intent_id`, `match_intent_id`, `queued_at_secs` and
  `last_polled_secs` when the collection is created (P16, P21).
- `own_issuer` and `inbox_address` come from the verified index row of the
  receiver's own intent, never from the request (P2). The exchange skips a
  pair whose own issuer equals the matched issuer (the P10 rule); it does
  not try to judge inbox ownership. The `not-yours` refusal is tested at
  the inbox only (T2). A pair whose own row lacks `inbox_address` is
  skipped (T17).
- Bounds, in order:
  1. at most 50 rows for one job (EM-29); a cut adds to
     `notifications_cut`;
  2. no row when `notify_stops` has an active stop for
     `(inbox_address, own_intent_id, own_record_id)` (D-F4-9);
  3. a row whose key exists (including `done` and `sent`) is not written
     again (IM-14 at the sender, P5);
  4. build the exact `params` string `json!([frame]).to_string()`; if its
     byte length exceeds `MAX_NOTIFY_FRAME_BYTES` (shared constant below
     64 KiB, measured after JSON escaping), skip the row and add to
     `notifications_oversize`. It is never sent (P8, P23);
  5. at most `PENDING_CAP = 5_000` **pending** rows in all (`state =
     queued`, or `state = sent` with `stopped = false`); past that, a cut
     adds to `notifications_cut`. Finished rows (`done` and stopped `sent`)
     do not count toward this cap; they have their own cap
     `FINISHED_CAP = 50_000`, and when it is full the oldest finished rows
     (by `keep_until_secs`, then `queued_at_secs`) are evicted first and
     counted in `notifications_evicted`. Evicting forgets a repeat, never a
     pending send (P25). The cap check is one helper taking
     `pending_cap` and `finished_cap` parameters; production callers pass
     the two constants, and unit tests pass small values (for example 5
     and 8) so the eviction case does not write 50 000 rows (P26).
- `MAX_NOTIFY_FRAME_BYTES` lives in `roym_core::method::inbox` (first value
  48 KiB, measured in S0 as a seal of a full frame must fit below the 64 KiB
  `MAX_SEALED_BYTES`,
  [mailbox_format/src/lib.rs:50](../../../../crates/mailbox_format/src/lib.rs#L50)).
  Both the exchange's params check and the inbox's request check use it;
  its own count `notifications_oversize` keeps oversize drops apart from
  the 50-row cut in `notifications_cut` (P23).
- `retry_until_secs` = the earlier of the want's close time and now plus
  7 days (IM-15). The same value is sent as `valid_until_secs` to the inbox
  (P3). A queued row past `retry_until_secs` is deleted without a send.
- `keep_until_secs` = the earlier of the want's close time and `queued_at_secs
  + 30 days`, the same age as the inbox's notification memory (P24). It
  controls how long a `done` or stopped `sent` row stays to block a repeat;
  it does not control sending.
- The daily count at the exchange (question 11) is taken when a row is
  sent, not when it is queued: `wire_slot::bump(host, NOTIFY_STORE,
  "day:notify:<inbox_address>|<own_issuer>", now, 20, Window::Day)` (P1,
  P2). The `day:` prefix makes `delete_old_counters` treat it as a day
  bucket. When the slot refuses, the row stays `queued`, gets
  `not_before_secs = (bucket + 1) * DAY_SECS`, and adds one to
  `daily_limited` only when `daily_limited_day != Some(bucket)`, then
  stores the bucket (P6). `NOTIFY_STORE` is a second `SlotStore` over the
  existing `wire_slots` collection, with its own key prefix, so the
  existing prune
  ([drive.rs:37](../../../../crates/roym_exchange/src/app/drive.rs#L37))
  also deletes old day counters.
- A new version of either side deletes queued rows that involve that intent
  (by either side, and rows whose `own_record_id` or `inbox_address` differ
  from the new version; P4). It does not delete `done` or `sent` rows for a
  new version: a new want version does not send an old match again, and
  bound 3 skips the pairs already sent (P20). Those rows are deleted only
  when the intent is withdrawn (`forget`), when `inbox_address` changed, or
  when their `keep_until_secs` passes (P24). A `sent` row older than
  `retry_until_secs + 1 day` is deleted (P11), except a stopped `sent` row,
  which stays until `keep_until_secs` (P24). The queue run also deletes
  past-`retry_until` queued rows, finished rows past `keep_until_secs`, and
  enforces `PENDING_CAP` and `FINISHED_CAP` through the same helper (evicting
  the oldest finished rows and adding to `notifications_evicted`; P11, P24,
  P25, P26). A finished-row eviction is also a drive warning.

### D-F4-8. Sending

- The input frame `inbox.notify` carries `{ key, role, own_intent_id,
  own_issuer, matched, source_exchange, valid_until_secs }` (D-F4-13).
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
- Before a row is sent, recheck it (P4): load the matched publication (its
  `record_id` must equal `matched_record_id`), both index rows (their
  `record_id`s must equal `own_record_id` and `matched_record_id`), require
  `status_cache::listed` to pass for both with the drive's shared views and
  cache, and require the receiver's own index row to still have the same
  `inbox_address` and `notify = true`. A failed check deletes the row,
  sends nothing, does not use `notifications_cut`, and adds one to
  `dropped_stale`.
- The exchange calls `wire_slot::bump` immediately before an enqueue or a
  sibling call. If the enqueue fails (or the sibling transport fails before
  delivery), a new `wire_slot::decrement` gives the slot back (P11).
- A same-node receiver (point 2.2-3): `inbox_address` equals this node's
  inbox address. The drive learns that address once per drive with the
  sibling `inbox.address` (cached for the drive). It then calls
  `call_sibling(INBOX, "inbox.notify", input)`, which arrives as
  `Internal`. On success the row becomes `done`; a refusal writes the stop
  and deletes it, as for a remote one.
- The queue reads only rows with `state = queued` and `not_before_secs <=
  now`, oldest `(queued_at_secs, key)` first (P6). At most 20 sends per
  drive (each is a local write, no probe), inside `NOTIFY_WINDOW_MS` and
  the drive deadline. A row refused by the day limit does not block rows
  behind it.
- Status: at most 50 `sent` rows examined per drive, ordered by
  `last_polled_secs` oldest first, with `AppQueued::queued_status` (the
  `poll_status` pattern,
  [withdrawals.rs:276](../../../../crates/roym_exchange/src/app/drive/withdrawals.rs#L276)).
  Each polled row's `last_polled_secs` is set to `now`, so the same 50
  offline receivers cannot hide a later row's answer forever (P21).
  `Delivered` → mark `done` (kept until `keep_until_secs`, withdrawal or
  an `inbox_address` change; P5, P20, P24). `Rejected` → write the stop,
  set `stopped = true`, and keep the row in state `sent` until
  `keep_until_secs`; a stopped row is not polled again (P24). `GivenUp` →
  delete. `Ok(None)` → mark `done` (give up; never re-enqueue), pruned at
  `keep_until_secs` (P11, P24). `Pending`/`Deposited` → keep. A host error →
  keep, add a warning. `sent` rows (stopped or not) never reserve feed time
  and never set `again`; they are polled in the time that is left (P21).

### D-F4-9. The allow-list and the stops

- Allow-list push (client half, every node, D-F4-10): sources (sorted by
  DID) then the distinct addresses of live (not withdrawn) `published_to`
  rows, at most 256 in all. The list's SHA-256 is kept in `node_state`;
  when it differs, or an hour has passed since the last push, call the
  sibling `inbox.set-allowed { exchanges }`. Also called right after
  `add_source`, `remove_source` and a successful `publish_to_source`
  ([client_sources.rs:137](../../../../crates/roym_exchange/src/app/client_sources.rs#L137),
  [:193](../../../../crates/roym_exchange/src/app/client_sources.rs#L193),
  [:232](../../../../crates/roym_exchange/src/app/client_sources.rs#L232)).
  Before `publish_to_source` makes its remote call, if the target address
  is not in the list yet, push a list that includes it (P19); only a
  failed push is a warning, never a refusal of the person's action. After
  the publish succeeds, the normal push updates the list.
- `notify_stops`: key `sha256(inbox_address|own_intent_id)`, row
  `{ own_record_id, stopped_at_secs }`, index `stopped_at_secs`. A row
  applies only while the receiver's intent has that record id and
  `now < stopped_at_secs + 86_400` (P8); a new version starts sending
  again (Q2 (a)). Rows past 24 hours are pruned in the counter prune step
  (D-F4-10). The cost is at most one refused send a day per stopped pair.

### D-F4-10. The drive's steps

```text
prune wire slot counters (and notify_stops, old queue rows)  existing, extended
withdrawals::run                                      existing
load settings; error -> return Err (existing); none ->
    work_queues(host, deadline, None) [allow-list push only], return
feed deadline = if matching_jobs::has_work || notify_queue::has_work
                then deadline - MATCH_RESERVE_MS else deadline
feed rounds, refresh_staleness, policy rewrite        existing; errors -> warnings
work_queues(host, deadline, Some(&settings))          new helper:
    allow_list::push, matching_jobs::run, notify_queue::run
```

- `work_queues(host, deadline_ms, settings: Option<&ExchangeSettings>,
  warnings: &mut Vec<String>) -> bool` lives in
  `drive/work_queues.rs` and is the one place the new steps and the
  allow-list push run. With `None` settings only `allow_list::push` runs.
  With settings it loads `views` and `now` once and passes them to
  `matching_jobs::run(host, settings, &views, now, deadline_ms)` and
  `notify_queue::run(host, settings, &views, now, deadline_ms)`.
- Time reservation (P7, P21): `MATCH_RESERVE_MS = 1_700`. When
  `matching_jobs::has_work` or `notify_queue::has_work(now)` is true (each
  one cheap indexed page of 1 row), the feed rounds stop at
  `deadline_ms.saturating_sub(MATCH_RESERVE_MS)`.
  `matching_jobs::has_work` is true only for a queued job.
  `notify_queue::has_work(now)` is true only for a `queued` row with
  `not_before_secs <= now`; `sent` rows and future-dated rows never reserve
  time. `matching_jobs::run` starts no new job when fewer than
  `NOTIFY_FLOOR_MS = 800` remain, so the queue always has a floor.
  `notify_queue::run` has `NOTIFY_WINDOW_MS = 1_500` from its own start and
  stops at the drive deadline.
- Error handling (P7): the settings load error stays a returned error.
  Feed, staleness and policy rewrite errors become drive `warnings` and do
  not stop `work_queues`. Each new step returns `Ok(more)` or pushes its
  own warning; a step error does not stop later steps and does not set
  `again` (F2 review R4/R13). `again` is set when a job remains or a due
  queued row (`state = queued`, `not_before_secs <= now`) remains. A row
  waiting for `not_before_secs` in the future and any `sent` row (pending
  or otherwise) never set `again` (P21).
- Each step checks the deadline before each job, each send and each status
  poll. `drive_until` moves its feed block into a helper (e.g.
  `drive/feed.rs`) so it stays within 100 lines after adding the reserve
  and `work_queues` calls.

### D-F4-11. `exchange.info` counts

`ExchangeInfoOutput`
([method/exchange.rs:46](../../../../crates/roym_core/src/method/exchange.rs#L46))
gains `#[serde(default)] matching: MatchingCounts { wants_cut,
offerings_cut, notifications_cut, notifications_oversize,
notifications_evicted, dropped_stale, daily_limited, jobs_dropped }`, read
from one `node_state` row the drive updates. `notifications_oversize` counts
size drops separately from the 50-row and row-cap cuts in
`notifications_cut` (P23); `notifications_evicted` counts finished memory
rows evicted at their 50 000-row cap (P25). Counts
are since the node started counting, not per day. An old answer without
`matching` reads with every count zero.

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
  `wire_slots` collection for the day counters (`wire_slot`'s `SlotStore`);
  `SCHEMA_VERSION = 1`. Index `notifications` on `received_at_secs` and
  `seen` (list newest-first and unseen count), and `mutes` on intent id
  (key is the intent id).
- `inbox.notify` input (`deny_unknown_fields`), as EM doc:496-504, plus
  `own_issuer: string` and `valid_until_secs: u64`. Checks, in this order:
  1. Caller: `Internal`, or `Verified(did)` with `did` in `allowed`.
     Otherwise `not-my-exchange`. This check reads one row and writes
     nothing, so a stranger's call costs one read.
  2. Owner issuer: `own_issuer` equals this node's `signing::owner_did`.
     Otherwise `not-yours`; writes nothing and uses no slot (P2).
  3. Size: `serde_json::to_string(&req)` is at most
     `MAX_NOTIFY_FRAME_BYTES` (the shared constant, below 64 KiB).
     Otherwise `too-large`.
  4. Stored row: if `sha256(key|role)` already exists, answer `{}` with no
     new effect and no slot bump (P9).
  5. Expiry: `valid_until_secs > now`. Otherwise `expired` (final refusal,
     P3).
  6. `own_intent_id` is not in `mutes`. Otherwise `muted`.
  7. `matched` verifies (`intent::verify_envelope`,
     [intent.rs:593](../../../../crates/roym_core/src/intent.rs#L593)),
     and fits the key: for role `wanter`, `matched` is an offer with
     `intent_id == key.offering_id` and record id `key.offering_record_id`,
     and `own_intent_id == key.want_id`; for role `offerer`, `matched` is a
     want with `intent_id == key.want_id`, and `own_intent_id ==
     key.offering_id`. Otherwise `not-verified` or `bad-key`.
  8. Day slot (just before the write): `wire_slot::bump(host, INBOX_STORE,
     "day:caller:<caller DID or internal>", now, 20, Window::Day)` (P1).
     Over it: `rate-limited` (Q3 (a)). Prune old inbox counters in a small
     bounded page on write (`delete_old_counters(host, INBOX_STORE, now,
     20)`), so they cannot grow without end (P1).
  9. Store `{ id, key, role, own_intent_id, own_issuer, matched,
     source_exchange, caller, received_at_secs, valid_until_secs,
     seen: false }`; prune rows older than 30 days and above 500 (oldest
     first, at most 50 deleted per write); record `inbox.match`.
- The inbox does not check that `own_intent_id` is one of this person's
  own intents in `catalog`. It cannot without a call to `catalog`, and
  EM-30 says it calls no one. The owner-issuer check (step 2) only proves
  the exchange says the signer is this node's owner. A wrong id only puts
  a useless row in the owner's own list, from one of the owner's own
  exchanges.
- Local methods: `inbox.list { after?, limit? }` (newest first, limit at
  most 100, default 50) → `{ items, unseen, next_after? }`; it omits rows
  past `valid_until_secs` (and deletes them on write) and stops adding
  rows when the next would push the answer past 768 KiB, returning
  `next_after` as the cursor for the rest (P13, P3). `inbox.mark-seen
  { ids }` (at most 100); `inbox.mute { intent_id }`, `inbox.unmute
  { intent_id }`, `inbox.mutes`. `inbox.set-allowed { exchanges }` and
  `inbox.address` use `admit::require_internal_method` and are not in the
  route table.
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
  `exchange.sources`. It resolves the own intent with `intent.get` for its
  title and hides a match whose own want is withdrawn or past its close
  time (P12). It decodes the envelope with the existing intent display
  helpers. Buttons: **Open** (the offering page, as an exchange hit opens
  it), **Mark seen**, **Stop matches for this** (`inbox.mute`). A section
  **Muted** lists `inbox.mutes` with **Turn matches back on**. It shows no
  membership label (B18).
- `matches/badge.ts`: the unseen count on the tab, refreshed by
  `onFeed` for kind `inbox.match` and after **Mark seen**. The badge
  code is in the lazy chunk's imported module or main script; either way
  its size is measured and held to the stops in section 7.4 (P14).
- `wants/editor.ts` and `listings/editor.ts`: one checkbox each, sending
  `notify`; the want box is ticked by default, the offering box is not.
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
- Weekly dedupe of repeat matches per `(want_id, offering_id)` (P10).
- A membership label on a match notification (P12).

### D-F4-17. Where the new code goes

| Code | File |
| --- | --- |
| jobs queue/forget/run | `roym_exchange/src/app/matching_jobs.rs` (+ `matching_jobs/tests.rs`) |
| offering and want job | `matching_jobs/offering.rs`, `matching_jobs/want.rs` |
| reach policy | `roym_exchange/src/app/reach.rs` |
| `open_to` check | `roym_exchange/src/app/open_to.rs` |
| queue send/poll | `roym_exchange/src/app/drive/notify_queue.rs` (+ `notify_queue/tests.rs`) |
| shared enqueue | `roym_exchange/src/app/drive/queued.rs` |
| allow-list push | `roym_exchange/src/app/drive/allow_list.rs` (+ `allow_list/tests.rs`) |
| drive queue steps | `roym_exchange/src/app/drive/work_queues.rs`; feed helper in `drive/feed.rs` |
| inbox methods | `roym_inbox/src/app/notify.rs`, `app/list.rs`, `app/mutes.rs`, `app/allowed.rs` |
| inbox wire types and size cap | `roym_core/src/method/inbox.rs` (`MAX_NOTIFY_FRAME_BYTES`) |
| shared test helper | `roym_core/src/testing.rs` (`register_inbox_address`) |
| Hub | `roym_web/ui/src/matches/{screen,badge}.ts` (+ tests) |
| roymctl | `apps/roymctl/src/commands/roym/inbox.rs` (+ `inbox/tests.rs`) |

## 6. Step-by-step changes

Each step builds, and its tests pass, before the next. Run the targeted
tests for each step; run `mise run verify` at the end of each stage.

**S0. Checks before code** (no commit).
- `cargo nextest list -p syneroym-roym-exchange` and
  `-p syneroym-roym-inbox`: note the counts.
- Read the router path from `QueueOptions.retry_until_secs` through
  `proxy_outbox::max_wait_secs` to `max_wait_secs` in the mailbox deposit
  (point 2.2-5), and show that `retry_until_secs` stops attempts but does
  not set the deposit TTL. Note the state a direct terminal refusal sets
  (`Rejected`).
- Confirm that a sibling call from `exchange` to `inbox` in a wake context
  arrives as `Caller::Internal` on both builds (fact 12, EM doc:188).
- Confirm that an intent's issuer is `signing::owner_did`, the same DID
  the inbox reads as owner (point 2.2-14, P2).
- Run `mise run build:roym` and the Hub build, measure the baselines for
  `exchange`, `inbox`, `catalog`, the Hub main script gzip and the new lazy
  Matches chunk, and write the stop values into section 7.4 before code
  starts (P14, same PR).
- Confirm `delete_old_counters` treats only a `count:day:` row as a day
  bucket, and what `signing::owner_did` reads on a restored node (P1, P2).

### Stage 1: the `inbox` service

**S1. Wire types.** `roym_core::method::inbox`: `NotifyInput` (with
`own_issuer`, `valid_until_secs`), `NotifyKey`, `NotifyRole`, `ListInput`,
`ListOutput` (with `next_after`), `Notification`, `MuteInput`,
`MutesOutput`, `SetAllowedInput`, `AddressOutput`, and
`MAX_NOTIFY_FRAME_BYTES`.

**S2. Service skeleton.** `SCHEMA_VERSION`, collections and indexes,
`handle_wire_invoke` on both builds,
`WIRE_REACHABLE = [("inbox.notify", VerifiedOnly)]`, `inbox.address`. T1.

**S3. `inbox.notify`, list, mutes.** D-F4-13, including the ordered
checks, `not-yours`, `expired`, repeat before the day slot, `day:` counter
with its prune, `valid_until_secs` list filter, the 768 KiB list cap and
the shared size cap (P1, P2, P3, P8, P9, P13). T2 to T7.

**S4. `inbox.set-allowed`.** T8.

**S5. Manifest and routes.** `mailbox_methods` for `inbox`; the five routed
methods in `roym_core::router`
([router.rs:74](../../../../crates/roym_core/src/router.rs#L74)); the
`method_contract` rows; parity scenarios 338 and 339 (T9).

### Stage 2: `inbox_address` and the allow-list

**S6. The record field.** D-F4-1 in `roym_core::intent`. T10.

**S7. `catalog` `notify`.** `depends_on` adds `inbox`; `SetIntentInput`;
the payload builder's effective-notify rule; the shared
`register_inbox_address` test helper and the files listed in D-F4-1; parity
scenario 340. T11, T12.

**S8. The allow-list push.** `drive/allow_list.rs`, the three calls in
`client_sources.rs` plus the pre-publish push in `publish_to_source` (P19);
`exchange` `depends_on` adds `inbox`. T24.

### Stage 3: matching and sending

P1 to P8 are fixed inside this stage, not left for a later change: the
queue, send, size, stop and matching parts below are built here. P5's
same-version replay guard is built first in S10.

**S9. Index fields and policy.** D-F4-2 (including the `kind` and `notify`
indexes), D-F4-5, D-F4-12. `exchange.reindex` writes the new fields. T13,
T18, T26.

**S10. Jobs.** D-F4-3, D-F4-4, D-F4-6; the wake event; `finish_publish`
with `same_version`, `after_publish`, `withdraw_publication` with `forget`;
`match_jobs` cap and indexes; same-issuer skip; `read_listed` and
`exchange_filter` extra clauses (P4, P5, P10, P15, P16, P17). T14 to T17,
T19, T20, T36, parity scenario 341 (T25: the reverse sieve and the job on
real SQLite).

**S11. The queue.** D-F4-7, D-F4-8, D-F4-9 (stops); `drive/queued.rs`
shared with withdrawals; `day:` exchange key with `own_issuer`, queue row
states/pruning, `not_before_secs`, pre-send size check, shared size cap,
send-time recheck, `done` and stopped rows with `keep_until_secs`, `decrement`
on failed enqueue, 24-hour stops, no re-notice on a new want version,
`notifications_oversize`, poll ordering and the split pending/finished
row caps with eviction count (P1 to P6, P8, P11, P20, P21, P23, P24, P25).
T21, T22, T36.

**S12. The drive and info.** D-F4-10, D-F4-11; `drive/work_queues.rs`,
feed reserve and feed helper, feed errors as warnings, starvation test,
precise `has_work`/`again` and poll ordering (P7, P21); oversize and eviction
counts (P23, P25). T27, T28.

**S13. `find-for-want` `published_only`.** The method accepts
`published_only: bool?`, limits sources to this want's live `published_to`
exchanges (none gives `not-published`), and skips a hit whose verified
issuer is this node's owner DID, so **First matches** never shows the
person's own offering (Q1, P10). T23.

**S14. Substrate tests.** T29 (two nodes, allow-list and mailbox), T30 (one
node, `Internal`, and the `valid_until_secs` effect).

### Stage 4: the Hub, `roymctl`, story 94 and docs

**S15. Hub.** D-F4-14; hide closed/withdrawn own wants; badge size within
section 7.4 stops. T31 to T33.

**S16. `roymctl`.** D-F4-15. T34.

**S17. Story 94** (section 9; Alice buyer, Bob exchange owner and seller,
direct path) and the close-out (sections 8 and 9).

## 7. Tests and checks

### 7.1 Tests

| # | Test | Where | Proves |
| --- | --- | --- | --- |
| T1 | `inbox.ping`, `inbox.address` answers the service id; `inbox.address` and `inbox.set-allowed` refuse a person's call with `-32013`; no outbound call | `roym_inbox` `app/tests.rs` | B4 |
| T2 | `inbox.notify`: an allowed verified caller is stored; a caller not in `allowed` gets `not-my-exchange` and writes nothing; `Internal` is admitted; a wrong `own_issuer` gets `not-yours`, writes nothing and uses no slot | `app/notify/tests.rs` | IM-16, EM-30, P2 |
| T3 | a repeat key answers `{}` and stores nothing new; no second event; a repeat after 20 stored calls succeeds and does not bump the slot | same | IM-14, P9 |
| T4 | `matched` that does not verify gives `not-verified`; one that does not fit the key or role gives `bad-key`; over `MAX_NOTIFY_FRAME_BYTES` gives `too-large`; past `valid_until_secs` gives `expired` | same | EM-30, P3, P8 |
| T5 | a muted `own_intent_id` gives `muted`; after `unmute` it is stored | same | EM-32, IM-17 |
| T6 | the 21st call in a day from one exchange gives `rate-limited` with the retry code through `handle_wire_invoke`; after 20 and a `delete_old_counters` run the 21st is still refused; `Internal` counts under `internal`; another exchange has its own count | same | IM-17, Q3, P1 |
| T7 | one `inbox.match` event per stored row, subject `own_intent_id`; `inbox.list` newest first with `unseen`; `mark-seen`; the 30-day, 500-row and expired prune; 100 large rows cap the answer at 768 KiB with `next_after` paging the rest | same and `app/list/tests.rs` | IM-18, P13, P3 |
| T8 | `set-allowed` replaces the list; over 256 entries is refused | `app/allowed/tests.rs` | D-F4-9 |
| T9 | parity: `inbox.notify` (`Internal`), list, mute and their refusals give the same answers on both builds; `method_contract` shapes | parity scenarios 338, 339; `method_contract` | both builds |
| T10 | `inbox_address` round-trips in a signed intent; too long and not `did:key` are refused; an old envelope without it verifies | `roym_core` `intent/tests` | B1 |
| T11 | `intent.set`: a new want gets `inbox_address`, a new offering does not; `notify: true/false` wins; an update without `notify` keeps the prior state; a failing sibling gives `inbox-unavailable`; the shared `register_inbox_address` helper serves `TestHost` tests | `roym_catalog` `intent_ops/tests` | B2, Q4, question 10, P12 |
| T12 | parity: `intent.set` with `notify` gives the same envelope fields on both builds | parity scenario 340 | both builds |
| T13 | `build_index_rows` writes `inbox_address`, `notify`, `want_query` (equal to `query_for_want`), `members_of`; `search_index_indexes` includes `kind` and `notify`; `exchange.reindex` writes them | `search_ops/tests.rs` | D-F4-2, P16 |
| T14 | offering job: wants in the offering's category and in its group are found; a want in another category, without `notify`, closed, unlisted or withdrawn, or with the offering's own issuer is not; area and attributes are checked by the evaluator | `matching_jobs/tests.rs` | IM-10, IM-4, P10 |
| T15 | for every want in the shared 30-intent fixture, the offering job's pairs equal `matching::pair` over the same intents | `matching_jobs/tests.rs` with `fixtures_filters` data | one rule (point 2.2-7) |
| T16 | want job: only offerings with `notify` are queued, as role `offerer`; a pair with the same issuer is skipped | `matching_jobs/tests.rs` | IM-11, question 10, P10 |
| T17 | an intent without `inbox_address` is never queued; the queue row's `own_issuer` and `inbox_address` come from the verified index row; a pair whose own row lacks `inbox_address` or whose own issuer equals the matched issuer is skipped (`not-yours` is tested at the inbox in T2) | same | EM-31, P2, P10, P22 |
| T18 | `default_reach` for both job kinds; no friends | `reach/tests.rs` | EM-42 |
| T19 | 600 matching wants: 500 read, `wants_cut` 1; 60 matches: 50 queued, `notifications_cut` 1; the 5 000-job cap drops the oldest and counts `jobs_dropped`; a job older than 7 days is dropped. Queue caps, using the helper with small test caps (pending 5, finished 8): at the finished cap, one new match is queued and the oldest finished row is evicted (`notifications_evicted` 1); at the pending cap, `notifications_cut` grows and no finished row is evicted; finished rows past `keep_until_secs` are pruned in the queue run | `matching_jobs/tests.rs` | EM-29, P16, P11, P25, P26 |
| T20 | a withdrawn want deletes its job and its rows on either side in every state (queued, sent, done); hiding the offering, removing `inbox_address` by a new version, or suspending the member after queueing drops the row without sending and counts `dropped_stale` | same | IM-13 (half), B8, P4, P20 |
| T21 | send: frame is `["<json>"]`, `deposit_first: true`, key `nt:<sha256>` with `own_issuer` and `valid_until_secs`, `retry_until` is the earlier of close time and 7 days; a same-node receiver gets a sibling call; 20 sends to one receiver in a day persist across a counter prune and the 21st waits with `not_before_secs`; 25 rows for one receiver and 5 for another: the first drive sends 20, the next drive marks the 5 for tomorrow and sends the other 5; `daily_limited` counts once per row per day; an oversized row is never sent and counts `notifications_oversize`; a failed enqueue gives the day slot back; a `sent` row older than `retry_until` plus one day is deleted; a past-`retry_until` row is deleted; a notification read after `valid_until_secs` is refused | `drive/notify_queue/tests.rs` (`TestHost::tracked_calls`) | IM-14, IM-15, IM-17, P1, P2, P3, P6, P8, P11, P23 |
| T22 | status: `Delivered` marks `done` (not deleted), `Rejected` writes a stop, marks the row `stopped` and keeps it in state `sent` (not polled again) and blocks the next job for 24 hours for that receiver and intent version, a new version sends again, an expired stop no longer blocks, `GivenUp` deletes only the row and writes no stop, `Ok(None)` gives up without re-enqueueing; an offline receiver behind a mailbox whose receipt ends `GivenUp` leaves no stop | same (`TestHost::set_queued_status`) | EM-32, Q2, P8, P11, P24 |
| T23 | `find-for-want { published_only }` uses only live `published_to` exchanges; none gives `not-published`; a hit whose issuer is the owner is skipped | `client_find_for_want/tests.rs` | IM-9, Q1, P10 |
| T24 | the allow-list push: sources first, then live `published_to`; 256 cap; pushed on change, after an hour, after add/remove/publish and before a publish to a new address; a failed push is a warning; the pre-publish set-allowed call happens before the remote publish call | `drive/allow_list/tests.rs` | IM-16, P19 |
| T25 | parity on real SQLite: the reverse sieve (`$regex` codes, `notify`, listed) returns the same set as the evaluator; one offering job and one want job queue the same rows on both builds | parity scenario 341 (`exchange_matching.rs`) | point 2.2-8 |
| T26 | `open_to: members`: no cached row passes; a valid row passes; an invalid row fails; another authority passes | `open_to/tests.rs` | question 12 |
| T27 | the drive: allow-list push runs on a node with no settings; a fake feed that uses all its time still lets a reserved job and queue send run; a feed error becomes a warning and the queue still runs; `again` when due work is left and not when a row waits for `not_before_secs`; with only a future-dated queued row and 60 pending `sent` rows the feed keeps its full time and `again` is false; polls rotate by `last_polled_secs` | `drive/tests.rs` | D-F4-10, P7, P21 |
| T28 | `exchange.info` shows the counts (`wants_cut`, `offerings_cut`, `notifications_cut`, `notifications_oversize`, `notifications_evicted`, `dropped_stale`, `daily_limited`, `jobs_dropped`); an old answer without `matching` still reads | `roym_exchange` tests, `method/exchange` tests | B12, P23, P25 |
| T29 | two nodes: B runs an exchange; A (buyer) adds it as a source and publishes a want; C (seller, third node) publishes a matching offering; A's `inbox.list` shows one notification within a few drives; a node not on A's list is refused; A mutes the want, C publishes a new version, A gets nothing new | `crates/substrate/tests/roym_match_notify_e2e.rs` (new, `SubstrateTestContext`, `common/roym_want.rs`) | IM-10, IM-16, EM-32 across nodes |
| T30 | one node with a mailbox for A: A is offline when B sends; A pulls and stores it; a notification read after `valid_until_secs` is refused; plus a one-node case where the exchange and the wanter share the node (`Internal`) | same file, `common/roym_mailbox.rs` | IM-15, EM-30 (EM doc:522), P3 |
| T31 | Matches screen: list, mark seen, mute, unmute, the count from `onFeed`, hides a closed or withdrawn own want | `matches/screen.test.ts`, `matches/badge.test.ts` | B15, IM-18, P12 |
| T32 | the editors send `notify`; the want box is ticked by default, the offering box is not | `wants/wants.test.ts`, `listings` tests | Q4, question 10 |
| T33 | after publish, **First matches** calls `find-for-want` with `published_only` | `wants/publish.test.ts` | IM-9 |
| T34 | `roymctl roym inbox` parsing and output | `inbox/tests.rs` | B16 |
| T35 | story 94 | `demo/94-roym-match-notify.spec.ts` | demo |
| T36 | a same-version publish replay queues no job and records no event; after `Delivered` (row `done`) a repeated job does not queue the same key again; a new want version does not send an old match again (its `done` rows stay, and only a truly new offering is queued); a `done` row of day 8 still blocks a repeat and is removed after `keep_until_secs`; changing `inbox_address` or withdrawing clears the rows so a new address can be notified | `matching_jobs/tests.rs`, `drive/notify_queue/tests.rs` | IM-14, P5, P20, P24 |

### 7.2 Checks

- `mise run verify` with no `--skip` at the end of each stage.
- `cargo nextest list` shows every new test (S0 counts).
- `mise run build:roym` before parity, after every `roym_*` change.
- `python3 .github/scripts/check-planning-refs.py` before each push.
- `cargo dupes report` over the changed files: the shared enqueue helper
  leaves no copy of `enqueue_current`.
- `wc -l` on `publication_ops.rs` (at most 800, the real limit) and on
  the Hub files in section 7.4 before each commit.
- `wc -c` on the built WASM components and `gzip -9` size of the Hub main
  script and lazy Matches chunk against the S0 stops in section 7.4.
- Wire shapes on real nodes (T29, T30), not only in the parity harness.
- `cargo nextest list` shows T1 to T36.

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
- **F1b R4, stop values**: section 7.4 gives the new measured stops for
  `exchange`, `inbox`, `catalog`, the Hub main script gzip and the Matches
  lazy chunk; S0 writes them in the same PR before code starts.
- **F3 R14, new collections stay out of export**: `match_jobs`,
  `notify_queue`, `notify_stops` and the inbox collections are node-local
  and not in any bundle.
- **Plan review round 1**: day counter keys start with `day:` and are
  pruned on both sides (P1); `own_issuer` ties consent to the inbox owner
  (P2); `valid_until_secs` enforces IM-15's time limit at the inbox (P3);
  queued rows are rechecked at send time (P4); same-version replay does
  not re-queue and `done` rows hold dedupe (P5); day-limited rows get
  `not_before_secs` (P6); the feed reserves time and its errors become
  warnings (P7); size is checked before sending and stops last 24 hours
  (P8); repeat is checked before the day slot (P9); same-issuer pairs are
  skipped (P10); queue states and prune are complete (P11).
- **Plan review round 2**: a new want version does not resend old matches
  (P20); `has_work`/`again` cover only due queued work and sent polls
  rotate by `last_polled_secs` (P21); the queue skip uses the same-issuer
  rule and the EM-30 row matches D-F4-13's order (P22); oversize drops have
  their own count (P23).
- **Plan review round 3**: `done` and stopped `sent` rows stay for the
  inbox's 30-day memory window (`keep_until_secs`), while `retry_until_secs`
  still bounds sending (P24).
- **Plan review round 4**: the 5 000-row cap counts only pending work; the
  30-day memory rows have a 50 000-row cap and evict the oldest first with
  `notifications_evicted` (P25).
- **Plan review round 5**: the two cap values are constants and the cap
  helper takes them as parameters, so T19 uses small test caps instead of
  50 000 rows (P26).
- **Every review: a test for every ticked criterion**: section 3.1 names
  them; the implementer fills the Test cells.
- **Imports and why-comments**: grep for `::` chains and planning ids before
  each push.

### 7.4 Size

| File | Lines | Plan |
| --- | --- | --- |
| `roym_exchange/src/app/publication_ops.rs` | 727 | about 6 lines: `same_version` hand-off and the two calls `after_publish`, `forget`; cap 800 (P15) |
| `roym_exchange/src/app/status_cache.rs` | 646 | no change; `open_to.rs` reads through its public functions |
| `roym_exchange/src/app/browse_ops.rs` | 521 | `read_listed` gets `extra_clauses`; existing callers pass `&[]` |
| `roym_exchange/src/app/search_ops.rs` | 452 | about 30 lines; new fields and indexes |
| `roym_exchange/src/app/drive.rs` | 156 | stays within 100 lines per function: feed block moves to `drive/feed.rs`, new calls to `drive/work_queues.rs` |
| `roym_core/src/intent.rs` | 641 | about 15 lines |
| `roym_catalog/src/app/intent_ops.rs` | 662 | about 20 lines; the sibling call in `intent_ops/inbox_address.rs` |
| `roym_web/ui/src/screens/exchanges.ts` | 789 | no change |
| `roym_web/ui/src/listings/editor.ts` | 571 | about 10 lines |
| `roym_web/ui/src/main.ts` | 372 | 1 lazy renderer line (badge stays in the lazy chunk or main as measured) |
| `roymctl/src/commands/roym/tests.rs` | 781 | no new tests here |
| parity `helpers.rs` | 977 (capped) | no change; new scenarios in `inbox.rs` and `exchange_matching.rs` |

About 80 files change: about 18 in stage 1, 14 in stage 2, 28 in stage 3,
20 in stage 4.

**Component stops (P14).** S0 measures the baseline on this branch with a
fresh `mise run build:roym` and the Hub build, writes the measured baseline
and stop in this table in the same PR before code starts, and then each
build is held to its stop. The stop for each component is the measured
baseline plus 10 %, rounded up to the nearest 1 KiB; where an existing stop
is larger, keep the larger existing stop (exchange 2 311 283; inbox
921 600; Hub main script 103 820 gzip bytes). The Hub lazy Matches chunk is
measured in raw and gzip bytes.

| Component | Baseline | Stop |
| --- | --- | --- |
| `exchange` WASM | 2 544 521 | 2 799 616 |
| `inbox` WASM (links verify/signing) | 201 398 | 921 600 |
| `catalog` WASM | 1 648 979 | 1 814 528 |
| Hub main script `gzip -9` | 101 717 | 112 640 |
| Hub lazy Matches chunk | 7 756 raw / 2 741 gzip | 9 216 raw / 3 072 gzip |

After the F4 review fixes (2026-12-22), `exchange` WASM measured 2,544,521
bytes and the lazy Matches chunk measured 7,756 bytes raw / 2,741 bytes gzip.
The owner accepted larger stops for these two on 2026-12-22 because the Hub
**Bid** button, list paging and queue fixes added code: `exchange` stop
2,799,616 bytes, Matches chunk stop 9,216 raw / 3,072 gzip. The other stops
do not change.

**Queue work times (2026-12-23, release WASM, after the R20 fix).** Measured
with a job that queues 50 rows and a drive that tries 20 sends:

| Finished rows | Drive with no work | Drive with a full job and 20 sends |
| --- | --- | --- |
| 0 | 17 ms | 259 ms |
| 25,000 | about 570 ms | 1,004 ms |
| 50,000 | about 890 ms | 2,181 ms |

The time left in a drive with no work comes from the filtered reads in each
drive (prune, `has_work`, due rows and sent rows), because the data layer's
indexes are not used by `query` until the backlog row below is fixed.

**Stop values.** Stop and ask the owner when one trips:
- either WASM component, Hub main script or lazy Matches chunk passes its
  stop in the table above;
- one offering job over 500 matching wants takes more than 1 s on the WASM
  build (measured 182 ms on the release WASM build on 2026-12-22; not a CI
  assertion);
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
  final refusal (Q2 (b); TBD). A stop written from a mailbox receipt can
  come late or never, so a stopped pair may get one more try later (P8).
- An offering listed later by the status cache, with no new version, is not
  matched (point 2.2-6; TBD).
- More want-reach policies than the default (EM question 9; TBD).
- `inbox_address` in already published intents names the old node after a
  restore, until each intent is saved again (point 2.2-10; TBD).
- Old index rows need `exchange.reindex` to carry `inbox_address`, the
  stored want query and `members_of`, and to build the `kind` and `notify`
  indexes (pre-release; until release; P16).
- A notification through a mailbox arrives at the receiver's next pull, not
  at once (point 2.2-4; TBD, with the mailbox "push to wake" row).
- The inbox does not check that `own_intent_id` is the person's own intent
  (D-F4-13; TBD).
- The allow-list holds at most 256 exchanges (D-F4-9; TBD).
- Repeat matches from a new offering version notify again; dedupe per
  `(want_id, offering_id)` for a week is not built (P10; TBD).
- A match notification carries no membership label; the Hub cannot show
  "in good standing" on it (P12; TBD).
- An offering whose record is over about 40 KiB is not notified: the
  escaped frame exceeds the shared `MAX_NOTIFY_FRAME_BYTES` (48 KiB first
  value, measured in S0) that follows the 64 KiB mailbox seal (P23; TBD).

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
  on the two demo nodes, Alice is the buyer and Bob owns the exchange and
  publishes the seller's matching offering. Alice publishes a want for a
  size M kurta to Bob's exchange and sees **First matches** (empty); Bob
  publishes a matching kurta; Alice's **Matches** tab shows 1 and the
  match; Alice taps **Stop matches for this**; Bob publishes a new version;
  nothing new arrives. The story shows the direct path only; the mailbox
  path is covered by T30. List it in the EM doc's `demo:` list.
- [status.md](status.md): the F4 row at each step.

## 10. Exit criteria

- Every row of section 3.1 has a test that passes and a filled Test cell.
- T1 to T36 exist and pass; `cargo nextest list` shows them; the reverse
  sieve is checked on real SQLite (T25).
- Every plan-review fix (P1 to P25) is built and covered by the test named
  in its decision.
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
- No weekly dedupe of repeat matches per `(want_id, offering_id)` (P10)
  and no membership label on a notification (P12).
- No change to search results, their order, the publish answer, admission,
  the status cache or withdrawals.
