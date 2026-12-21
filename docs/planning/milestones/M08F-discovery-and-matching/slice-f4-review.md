# M08F slice F4 — review

*Reader: the developer who fixes the F4 implementation plan, the developers who build F4, and the project owner. This file holds the review findings for slice F4. Plan review findings are P1, P2, …. Code review findings are R1, R2, …. Ids are never renumbered. Every item has a status: `Open`, `Fixed (<sha>)`, `Rejected: <reason>` or `Deferred: <backlog link>`.*

## Plan review round 1 — Claude Sonnet 5.5 (Claude Code), 2026-12-21

Plan reviewed: [slice-f4-implementation-plan.md](slice-f4-implementation-plan.md) (written by Claude Opus 5.5, 1 083 lines). The code facts are checked on the branch `feat/m08f-f4-matching-notifications`. Its only commit past `main` is the plan itself (`a1cacbf0`), so the code is the code of `main`.
This is round 1, so there are no earlier items to re-check. The prompt says "PR 454". That number is F3's merged PR. F4 has no PR yet.

**Change docs.** The prompt lists four: `roym-exchange-membership` (EM doc), `roym-intent-matching` (IM doc), `roym-value-exchange` (VX doc) and `roym-intents` (IN doc). [task.md](task.md) also names `roym-agreements` (AG doc). The plan reads it and says it owns nothing F4 touches. I checked: the AG doc has no row about matching, `inbox` or notifications. The VX doc has no F4 row. It points to the IM doc for "standing wants and match notifications" (VX doc:36), and VX-48 is background only. The IN doc gets one deviation (`inbox_address`), which the plan records. The EM doc owns EM-29 to EM-32 and EM-42, and the IM doc owns IM-9 to IM-18 (IM-15 is the TTL row, see P3). Each criterion in plan section 3.1 sits in the right doc. No doc is missing.

**Summary:** 0 blockers, 8 major, 11 minor (P1 to P19). All 19 fixed in `3c505e1b` (checked in round 2).

### What was checked and found correct

- **Base code.** `git log` shows one commit past `main`: the plan. No code differs from `main`.
- **The code links.** I printed the target line of each distinct `#L` link in the plan (about 70). Each one points at the named code, or within a line or two.
- **The wire facts behind Q2 and Q3.** `handle_wire_invoke` ([dual_build.rs](../../../../crates/roym_core/src/dual_build.rs)) maps the messages `rate-limited` and `retry-later` to code -32089, which the router retries. A callee error is final: the outbox row becomes `Rejected { code: "call_failed", signed: false }`. Transport and service-not-found errors are retried ([proxy_outbox.rs](../../../../crates/router/src/proxy_outbox.rs)). So Q3 (a) works as the plan says. The refusal word is not kept in `Rejected`, which is why Q2 (a) has to stop on any `Rejected` (see P8).
- **`skip_probe`** applies only for a tracked, `deposit_first` call to a receiver that is not on this node, as the plan says.
- **`enqueue_current` shape.** The frame goes inside a one-item array, the key and `idempotent` option are as the plan copies them ([withdrawals.rs:359](../../../../crates/roym_exchange/src/app/drive/withdrawals.rs#L359)).
- **Matching code the plan reuses.** `listed_clauses`, `matching::pair`, `query_for_want`, `BrowseIndexRow` and `build_index_rows` have the shapes the plan describes. `Window::Day` exists. The taxonomy has two levels, so `group_of` is enough.
- **`intent.withdraw`** re-reads the old payload and sets `status = Withdrawn`. It keeps `inbox_address` and makes no sibling call, so `transaction.want-closed` and `close-want` do not depend on `inbox`.
- **Old readers.** `IntentPayload` has no `deny_unknown_fields`, so an old reader ignores the new `inbox_address`.
- **The `depends_on` graph has no cycle.** `inbox` depends on nothing, and `exchange` and `catalog` need no edge from `inbox`.
- **The wake.** `exchange` has two `on_events` kinds today; a third (`exchange.job`) is under the limit of eight. The event limits (kind at most 64 characters of `[a-z0-9.-]`, subject non-empty at most 128) fit `exchange.job` and `inbox.match`.
- **Test helpers.** `TestHost` has `tracked_calls`, `set_queued_status`, `last_call`, `set_caller_origin` and `set_service_id`. It ignores `$regex`, and the plan already covers that with a real SQLite parity test (T25).
- **Free numbers.** Parity scenarios stop at 337 (338 to 341 are free). Demo stories stop at 93 (94 is free).
- **Backlog rows.** Rows 414, 682, 683, 694 and 725 say what the plan says.
- **Old index rows.** A running node's old rows read the new fields as defaults, as section 3.2 says; `exchange.reindex` fixes them (no migration, pre-release).

### Owner questions: reviewer view

All six are open. I give a view on each. I raise no new owner question.

- **Q1, first matches as a client search after publish (a).** Agree. Building the page inside `exchange.publish` (b) would make the publish call do search work and change its answer. Do P5 first: (a) works only if a replay does not queue the job again.
- **Q2, stop on any final refusal (a).** Agree, with two changes. The exchange cannot tell `muted` from `too-large`, because `Rejected` keeps only `call_failed`. So (a) is the only choice that does not need a host change. But a stop that lasts until the receiver edits the intent is too long for `not-my-exchange` (the allow-list may only be late). Give the stop a 24-hour end, and check the size before sending so `too-large` never causes a stop. See P8. Also note that behind a mailbox the first refusal is an unsigned receipt, so the stop may come late or not at all (P8).
- **Q3, the inbox daily limit keeps `rate-limited` and is retried (a).** Agree. The router already retries it. But the limit itself does not work as written (P1), and a retried refusal must not block the queue (P6).
- **Q4, a want carries `inbox_address` by default (a).** Agree, but only with the consent check in P2. Without it the default makes every want a way to send mail to someone else's inbox. Also state what the change does to every existing `intent.set` test and caller (P12).
- **Q5, one Matches tab (a).** Agree. The tab is a lazy chunk. The badge is in the main script, so its size cost belongs in section 7.4 (P14). Hide matches of a closed want (P12).
- **Q6, one PR with four stages (a).** Agree, the same as F2 and F3. The stages build in order: stage 1 (the `inbox` service) has no caller, stage 2 adds `inbox_address` and the allow-list, stage 3 needs both. Fix P1 to P8 inside stage 3, not later.

### Findings

#### P1 — major — The daily limit is lost at the next drive: the counter key does not start with `day:`

*Where:* D-F4-7 ([plan:621-630](slice-f4-implementation-plan.md#L621)), D-F4-13 (the inbox day slot); [wire_slot.rs:100](../../../../crates/roym_core/src/wire_slot.rs#L100) (`counter_key`), [wire_slot.rs:268](../../../../crates/roym_core/src/wire_slot.rs#L268) (`delete_old_counters`), [drive.rs:37](../../../../crates/roym_exchange/src/app/drive.rs#L37).

*Problem.* `bump` writes the row `count:{key}:{bucket}`. `delete_old_counters` treats a row as a day bucket only when its id starts with `count:day:`. Every other row is read as an hour bucket. The plan's exchange key is `notify:<inbox_address>`, so the row is `count:notify:<address>:20500` (the day number). The prune compares `20500` with the current hour number (about 492 000), sees an old bucket, and deletes the row. The prune runs at the start of every drive that has at least 1 s left. So the counter is gone before the next send. The existing day users (the obligation service uses `day:decline:…`) avoid this with the `day:` prefix. The inbox side has the same problem, and it has no prune at all, so its counters would also grow without end.

*Failure case.* A want gets 25 matches. The exchange sends 20 in one drive and the counter row is written. The next drive (60 s later, or on any event) deletes the row first, then sends the other 5. The "20 a day" limit (EM-30, question 11) holds only inside one drive. The same drive can then repeat each day's quota many times a day. A test that sends 21 rows in one drive passes.

*Fix.* Use the `day:` prefix in both keys: `day:notify:<inbox_address>` at the exchange and `day:caller:<routing id>` at the inbox. Add a counter prune to the inbox (on write, with a small page, or in a cheap loop in `inbox.notify`). Add a test that sends 20, runs `delete_old_counters`, and checks that the 21st is still refused. Add the same test for the inbox. Do not write the day limit test with a hand-made counter row.

*Status:* Fixed (3c505e1b)

#### P2 — major — `inbox_address` is not proof that the inbox owner agreed: any publisher can name someone else's inbox

*Where:* D-F4-1 ([plan:484-509](slice-f4-implementation-plan.md#L484)), D-F4-13 checks 1 to 6, the note that `inbox` does not check `own_intent_id`; EM-31, and EM doc:770 (question 10: "The signed field is the consent, so nobody else can opt an owner in").

*Problem.* The intent record is signed by its publisher, and `inbox_address` is a field the publisher chooses. Nothing ties the address to the owner of that inbox. Anyone who can publish at an exchange can sign a want with `inbox_address` set to a stranger's inbox. The plan's `inbox` checks the sender (allow-list), the size, the mute and the `matched` record. It does not check that the intent in `own_intent_id` was signed by the inbox owner. The signature proves that the publisher agreed. It does not prove that the inbox owner agreed, so the sentence in EM doc:770 is false as the plan builds it.

*Failure case.* Mallory publishes a want with `inbox_address = <Asha's inbox>` at an exchange that Asha uses as a source. Mallory also publishes ten offerings that match it. The exchange sends ten notifications to Asha. Asha's 20-a-day slot at that exchange is spent on junk, and later real matches get `rate-limited`. Asha's list (500 rows) fills. On the exchange side, Mallory can name any address, so the exchange spends outbox rows and mailbox deposits on strangers (up to 5 000 queued rows). A stranger whose inbox does not allow the exchange answers `not-my-exchange`, and the stop (D-F4-9) ends sends for that one intent only. It does not bound the waste: Mallory only needs a new intent id for the next try.

*Fix.* Carry the intent's issuer in the notification (`own_issuer`, from the verified index row at the exchange, never from the request). The inbox compares it with its own owner DID (`signing::owner_did`) before it bumps any slot, and refuses `not-yours` otherwise. Key the exchange's day counter by `(inbox_address, own_issuer)`. S0 must confirm that the issuer of an intent equals the DID that `inbox` reads as owner. Add tests: a notification with another issuer is refused and writes nothing and does not use a slot; the exchange does not queue a row for a pair whose issuer did not publish the address. Record this check as an EM doc deviation.

*Status:* Fixed (3c505e1b)

#### P3 — major — IM-15's time limit is not met: the mailbox deposit ignores `retry_until_secs`

*Where:* Section 2.2 point 5 ([plan:318-326](slice-f4-implementation-plan.md#L318)), D-F4-7 and D-F4-8, S0 ([plan:824](slice-f4-implementation-plan.md#L824)), T21, T30; [proxy/mailbox.rs:336](../../../../crates/router/src/proxy/mailbox.rs#L336), [proxy_outbox.rs:61](../../../../crates/router/src/proxy_outbox.rs#L61).

*Problem.* The plan says the deposit time-to-live is `OPEN_MAX_TTL_SECS.min(max_wait_secs)` and that `max_wait_secs` comes from the call's `retry_until_secs`. S0 is asked only to confirm it. It is not true. `max_wait_secs` is `proxy_outbox::max_wait_secs(created_at, now)`: what is left of the row's age limit (30 days). `retry_until_secs` only stops new send attempts. So the deposit lives 7 days whatever the plan sets. IM-15 wants "the want's remaining time, up to the mailbox's maximum".

*Failure case.* A want closes in 1 hour. The exchange sends a notification and the receiver is offline, so it goes to the mailbox with a 7-day life. The receiver comes back on day 5. The inbox stores a match for a want that closed 5 days ago.

*Fix.* Add a field `valid_until_secs` to `inbox.notify` (the want's close time, or now + 7 days if that is earlier). The inbox refuses after that time (`expired`, final) and the Hub does not show it. Keep `retry_until_secs` too (it stops needless sends). Change section 2.2 point 5 and S0: S0 should confirm the router path and then show that the option does not set the TTL. Record an IM doc deviation on IM-15. T21 and T30 must test the effect: a notification read after `valid_until_secs` is refused, not only the option value.

*Status:* Fixed (3c505e1b)

#### P4 — major — A queued row is not rechecked when it is sent, and a withdrawal does not remove the rows of its own intent

*Where:* B8 and D-F4-3 ([plan:543](slice-f4-implementation-plan.md#L543)), D-F4-7, D-F4-8, T20; [hide_ops.rs](../../../../crates/roym_exchange/src/app/hide_ops.rs), [publication_ops.rs:405](../../../../crates/roym_exchange/src/app/publication_ops.rs#L405).

*Problem.* `forget(host, intent_id)` deletes rows by `match_intent_id` only. When a want is withdrawn, its rows are not removed: they have `own_intent_id` = the want. The rows stay up to 7 days and are sent. In the other cases nothing rechecks the row at send time: (1) the owner saves a new version of the want without `inbox_address` (consent taken back), (2) a newer version of the matched offering replaces the one in the row, (3) the matched offering or the want is hidden, its member is suspended or revoked, or the authority has become stale. Hides work by cutting the index window (`hide_ops`), so the row still exists and the queued notification still goes out. EM-11 says a revoked or suspended member's intents leave `exchange.search` within `status_cache_secs` plus 60 s. A queued notification would still carry the record out of the exchange after that time.

*Failure case.* An exchange operator hides a seller's offering at 10:00. At 10:01 the drive sends the 20 queued notifications about that offering to wanters. The seller's matched record is shown to buyers on purpose after it was hidden.

*Fix.* At send time, reread the matched publication and both index rows. Drop the row (no send, `notifications_cut` is not used, count `dropped_stale`) unless the stored `record_id` equals `matched_record_id` and `own_record_id`, `status_cache::listed` passes for both, and the want's row still has the same `inbox_address`. In `forget` and when a new version is stored, delete queued rows by either side: `own_intent_id` or `match_intent_id`, and rows whose `own_record_id` or `inbox_address` differ from the new version. Tests: withdraw the want (its own rows go), hide the offering after queueing (not sent), remove the address by a new version (not sent), suspend the member (not sent).

*Status:* Fixed (3c505e1b)

#### P5 — major — A same-version replay of `exchange.publish` queues the job again, and delivered rows are deleted, so notifications repeat

*Where:* B7, D-F4-3 ([plan:528-547](slice-f4-implementation-plan.md#L528)), D-F4-7 bound 3, D-F4-8 (`Delivered` deletes the row); [publication_ops.rs:195-203](../../../../crates/roym_exchange/src/app/publication_ops.rs#L195), [publication_ops.rs:250](../../../../crates/roym_exchange/src/app/publication_ops.rs#L250).

*Problem.* The publish code says that "any verified caller can replay the current envelope". A replay passes the rate limit and reaches `finish_publish`, which is where the plan queues the job. A job finds the same matches. Bound 3 ("a row whose key exists is not written again") protects only while the old row exists. The plan deletes a row on `Delivered`, so after the first delivery nothing remembers it. The key `nt:<sha256(...)>` is stable, so the outbox's idempotency may suppress a second send, but only while the outbox row for that key is kept, and the plan's own text (D-F4-8) does not promise it. The `done` state in the row's schema is not used (see P11).

*Failure case.* A replayer (each replay uses one of its 20 publications a day) sends the same offering envelope again and again. Each replay queues up to 50 notifications. Every one is a repeat, and each repeat spends a slot of the wanter's 20 a day at the inbox and at the exchange. Real matches then get `rate-limited`. The inbox stores a repeat only once (idempotency), so the wanter sees nothing wrong, but the budget is gone.

*Fix.* Queue a job only when the record id changed (compare with `existing_row` / `same_version` in `finish_publish`). Keep a finished row (`done`) until `retry_until_secs` passes or a new version of the want or the offering replaces it, then delete it. Add tests: a replay does not queue a job; after a `Delivered`, a repeated job does not queue the same key again.

*Status:* Fixed (3c505e1b)

#### P6 — major — A day-limited row stays first in the queue and blocks the rows behind it

*Where:* D-F4-7 ([plan:621-626](slice-f4-implementation-plan.md#L621)), D-F4-8 ("at most 20 sends per drive"), D-F4-10; B12 (`daily_limited`).

*Problem.* A row refused by the day limit "stays `queued` and is tried on a later day". It has no `not_before` time, so each drive reads it again, oldest first. The plan does not say if a refused row counts toward the 20. If it counts, 20 blocked rows use the whole budget of every drive, and rows for other receivers are never reached. If it does not count, the loop scans all blocked rows inside the 500 ms window and never reaches the rest. Also `daily_limited` grows on each try, not once per row.

*Failure case.* One want gets 60 matches, 20 are sent, 40 are refused. For the rest of the day each drive reads those 40 first. A buyer with one new match at another receiver waits until the next day.

*Fix.* Add `not_before_secs` to the row. When the day limit refuses a row, set it to the start of the next day (the bucket's end). The loop reads only `state = queued` and `not_before_secs <= now`, oldest first (declare the indexes, see P16). Count `daily_limited` once per row and per day. Test: 25 rows for one receiver and 5 rows for another; the first drive sends 20 and 5.

*Status:* Fixed (3c505e1b)

#### P7 — major — Matching can be starved by the feed rounds, and a feed error skips the new steps

*Where:* D-F4-10 ([plan:679-694](slice-f4-implementation-plan.md#L679)); [drive.rs:56-156](../../../../crates/roym_exchange/src/app/drive.rs#L56), [drive.rs:75](../../../../crates/roym_exchange/src/app/drive.rs#L75), [drive.rs:90](../../../../crates/roym_exchange/src/app/drive.rs#L90), [status_cache.rs:31](../../../../crates/roym_exchange/src/app/status_cache.rs#L31).

*Problem.* The plan puts `matching_jobs::run` and `notify_queue::run` last and starts them only with at least 1 200 ms and 500 ms left. The feed loop runs up to 5 rounds until the 3 000 ms deadline, and a large authority's full read can use all of it. Then the new steps never start. The feed sets `again`, so the next drive does the same. Second: "an error in one step is a warning and does not stop the later steps" is true for the new steps only. Most of the existing steps in `drive_until` end in `.map_err(Response::internal_error)?` (for example lines 75, 79, 83, 97 and 115), so a feed error returns early and the new steps are skipped. Third: `drive_until` is 101 lines now. The plan adds two calls to it and does not say how it stays within the function-length rule.

*Failure case.* An exchange follows one authority with 5 000 members. Each drive spends 3 s on the feed. A publisher publishes a want. The match job waits until the feed settles, which can be hours.

*Fix.* Reserve time: when `match_jobs` or `notify_queue` has rows (one cheap count each), the feed rounds stop at `deadline − MATCH_RESERVE_MS` (about 1 700 ms). Or run the queue before the jobs and give each step a floor. Move the new steps (and the allow-list push) into one helper `work_queues(host, deadline, warnings)` so `drive_until` does not grow. Also say which existing early returns stay. Add a starvation test with a fake feed that uses all the time.

*Status:* Fixed (3c505e1b)

#### P8 — major — The Q2 (a) stop rule and the size limit: one large match or a late allow-list stops a want for good

*Where:* Q2 ([plan:205-216](slice-f4-implementation-plan.md#L205)), D-F4-9 (`notify_stops`), D-F4-13 check 3 ([plan:729](slice-f4-implementation-plan.md#L729)); [mailbox_format/src/lib.rs:50](../../../../crates/mailbox_format/src/lib.rs#L50) (`MAX_SEALED_BYTES` 64 KiB), [mailbox_pull/message.rs](../../../../crates/router/src/mailbox_pull/message.rs).

*Problem.* Q2 (a) stops sending to a receiver for an intent version after any final refusal. `muted` is the receiver's choice, so a stop fits. `too-large`, `not-verified` and `bad-key` are about one matched record, not about the receiver. `not-my-exchange` can be a short delay: the receiver's allow-list is pushed by the receiver's node, and the exchange may be added a minute after the first send. One bad match silences the want for the whole version and up to 90 days. Second, the size: the inbox limit is 80 KiB, but a mailbox message is at most 64 KiB sealed, and the frame is the JSON of a 64 KiB signed record, escaped again inside the `["<json>"]` array. A large match cannot go through the mailbox at all. Third, behind a mailbox the first refusal is an unsigned receipt and the sender then tries direct. If the receiver is offline the row ends `GivenUp`, and no stop is written. So the stop is best effort.

*Failure case.* Asha's want gets a first match with a 60 KiB offering. It grows to over 64 KiB after the escape. The remote send is refused as too large, `Rejected`, and the stop is written. Her next 30 matches that week are all dropped.

*Fix.* Keep (a) but change three things. (1) Check the size at the exchange before sending (one shared constant below 64 KiB, with the escape growth counted), drop that row and count it in `notifications_cut`; never send it. (2) End each stop 24 hours after it is written, not after 90 days, so a late allow-list or a mute that was lifted recovers; the cost is one refused send a day per stopped pair. (3) Say in the backlog row that a stop behind a mailbox can come late or never, and add a T22 variant for a receiver that is offline. Set the inbox's `too-large` limit to the same constant.

*Status:* Fixed (3c505e1b)

#### P9 — minor — `inbox.notify` uses a day slot before the repeat check

*Where:* D-F4-13 order of checks ([plan:718-745](slice-f4-implementation-plan.md#L718)); EM-30.

*Problem.* The plan's order is: allow-list, day slot, size, mute, repeat (idempotency), then `matched`. EM-30 names the size cap first, then the daily limit, then the idempotency key, so the plan already differs from EM-30 in the first two. A repeat of a stored notification still bumps the day slot. The outbox retries a call, so a delivery whose answer was lost can come twice. Each repeat uses one of the 20 slots, and at a full day a repeat gets `rate-limited` and is retried until its end.

*Fix.* Read the stored row (by the idempotency key) first. If it exists, answer the same success and do not bump. Move the bump to just before the write. Record the order as an EM deviation. Add a test: 20 stored plus 1 repeat of the first gives success.

*Status:* Fixed (3c505e1b)

#### P10 — minor — A person is notified of their own offering, and the same offering is notified on every new version

*Where:* D-F4-4, D-F4-6 ([plan:548-604](slice-f4-implementation-plan.md#L548)); IM-10.

*Problem.* The jobs pair a want with an offering by terms only. A person who has a want and an offering that match each other (same issuer) gets a notification about their own offering. And every new version of an offering notifies the same wanter again (IM-10 says once per version, so this is by design), up to the 20 a day.

*Fix.* Skip pairs with the same issuer in the jobs and in **First matches** (one test). For the second, state it in the plan as a known limit and add a backlog row (dedupe per `(want_id, offering_id)` for a week) rather than leave it silent.

*Status:* Fixed (3c505e1b)

#### P11 — minor — `notify_queue` states and error cases have gaps

*Where:* D-F4-7 and D-F4-8 ([plan:606-660](slice-f4-implementation-plan.md#L606)); [withdrawals.rs:276](../../../../crates/roym_exchange/src/app/drive/withdrawals.rs#L276).

*Problem.* (1) The row has a `done` state but D-F4-8 deletes on `Delivered` (see P5). (2) `queued_status` can answer `Ok(None)` for a `sent` row (the outbox row is gone). The plan does not handle it, and the withdrawals code enqueues the same key again. (3) A `sent` row has no age limit, so a lost outbox row stays for ever. (4) `bump` runs before `enqueue`, so a failed enqueue spends a slot. (5) The cap of 5 000 rows is checked at queue time only.

*Fix.* Keep `done` rows as P5 says. Treat `Ok(None)` as "give up" and delete after `retry_until_secs`. Delete any `sent` row older than `retry_until_secs + 1 day`. Bump after a successful enqueue, or give the slot back (`decrement`) on failure. Add one test each.

*Status:* Fixed (3c505e1b)

#### P12 — minor — The behaviour-change audit misses what a default-on `notify` does to existing saves

*Where:* Section 4 ([plan:453-480](slice-f4-implementation-plan.md#L453)), D-F4-1; [intent_ops.rs](../../../../crates/roym_catalog/src/app/intent_ops.rs), [input.rs](../../../../crates/roym_catalog/src/app/intent_ops/input.rs).

*Problem.* A want now defaults to `notify: true`, so every want save calls the sibling `inbox.address`, and refuses with `inbox-unavailable` if the call fails. `TestHost` errors on a sibling call with no handler. So every existing unit test, parity scenario and Hub test that saves a want fails until each registers an `inbox.address` handler. The audit has no row for this. Also missing: (1) `intent.set` builds the payload from the input only, so a re-save that does not say `notify` flips it back to the default; say which value a re-save without `notify` keeps. (2) After a restore from a bundle the address may be wrong; a re-save fixes it, say so. (3) A notification carries no membership label, so the Hub cannot show "in good standing"; say it is out of scope. (4) The Matches tab must hide matches of a want that is closed or withdrawn (resolve the own title with `intent.get`).

*Fix.* Add the rows above to the audit. Add a shared test helper that registers the `inbox.address` handler, and list the files that need it. State the re-save rule.

*Status:* Fixed (3c505e1b)

#### P13 — minor — `inbox.list` has no byte limit

*Where:* D-F4-13 local methods ([plan:748-758](slice-f4-implementation-plan.md#L748)).

*Problem.* `inbox.list` returns up to 100 notifications, each with the full signed `matched` envelope, up to 64 KiB. That is up to 6.4 MB in one answer. Other lists in this code have a 768 KiB cap.

*Fix.* Cap the answer at 768 KiB (return fewer rows and a cursor), or return a summary with the envelope on demand (`inbox.get`). Add a test with 100 large rows.

*Status:* Fixed (3c505e1b)

#### P14 — minor — Section 7.4 gives no size stops for `exchange`, `inbox`, `catalog` or the Hub script

*Where:* Section 7.4 ([plan:968-992](slice-f4-implementation-plan.md#L968)), section 7.3 (cites "F1b R4, stop values").

*Problem.* 7.3 says the size stops are set, but 7.4 gives none for the components F4 grows. The `inbox` component will link `verify_envelope` and the signing code. Its F1a stop is 921 600 bytes and the shell is 202 114, so there is room, but the number must be measured and written. The Hub main script has a gzip stop (103 820 bytes) and the badge adds code to it. The `exchange` stop is 2 311 283.

*Fix.* In S0 measure each size, then write the new stops in 7.4 (exchange, inbox, catalog, Hub main script gzip, and the new lazy chunk). Say that the stops are written in the same PR.

*Status:* Fixed (3c505e1b)

#### P15 — minor — `publication_ops.rs` has little room: the plan budgets about 10 lines, and P4 and P5 need more

*Where:* Section 2.2 point 12 ([plan:358](slice-f4-implementation-plan.md#L358)), section 7.2 ([plan:937](slice-f4-implementation-plan.md#L937), "at most 740"), section 7.4 ([plan:972](slice-f4-implementation-plan.md#L972)); [publication_ops.rs](../../../../crates/roym_exchange/src/app/publication_ops.rs) (727 lines).

*Problem.* The file is 727 lines and the limit for a production file is 800. The plan keeps the job code in `matching_jobs.rs` and adds only a call, which is the right idea. But the fixes for P4 (clean up rows when a new version is stored) and P5 (queue only when the record id changed) add code at the same place, and `withdraw_publication` also gains a `forget` call. About 10 lines will not hold, and 740 is a number chosen by the plan, not a rule.

*Fix.* Keep every new line in `matching_jobs` behind two calls: `matching_jobs::after_publish(host, &row, same_version, now)` and `matching_jobs::forget(host, intent_id)`. Keep the check at 800, the real limit, and say how many lines the two calls add.

*Status:* Fixed (3c505e1b)

#### P16 — minor — The index claim in D-F4-2 is wrong, and `match_jobs` has no cap

*Where:* D-F4-2 ([plan:521-525](slice-f4-implementation-plan.md#L521)), D-F4-3; [app.rs:167](../../../../crates/roym_exchange/src/app.rs#L167) (`search_index_indexes`).

*Problem.* The plan says the standing wants have "an index on the columns". `search_index_indexes` has four: `intent_id`, `status`, `issuer`, `listed_until_secs`. `kind`, `closes_at_secs` and the new `notify` have none (a query still works, because the data layer does not require one, but each match job scans every active listed row). The new collections have no declared indexes either (`notify_queue` by `state` and `not_before_secs`, `match_jobs` by `queued_at_secs`). Also `match_jobs` has no row cap and no age limit: a publisher with many intents queues one job per intent and the table grows.

*Fix.* Add `kind` and `notify` to `search_index_indexes` (and say `exchange.reindex` is needed). Declare indexes for the new collections where they are created. Cap `match_jobs` (for example 5 000 rows, oldest dropped and counted) and drop a job older than 7 days.

*Status:* Fixed (3c505e1b)

#### P17 — minor — The inputs of `matching_jobs::run` and its reader are not specified

*Where:* D-F4-4 and D-F4-6 ([plan:561](slice-f4-implementation-plan.md#L561), [plan:597](slice-f4-implementation-plan.md#L597)); [browse_ops.rs](../../../../crates/roym_exchange/src/app/browse_ops.rs).

*Problem.* The plan reuses `read_listed` "with ceiling 500 and page 100". The function takes a `BrowseContext` and fixes `EXCHANGE_ROW_LIMIT` inside. The plan does not say what `matching_jobs::run` is given (settings, views, now) or how the `notify` clause is added to the query (`query_part`).

*Fix.* Write the signature of `run` and the reader's new parameters (ceiling, page size, extra clauses) in D-F4-4, and say which existing callers change.

*Status:* Fixed (3c505e1b)

#### P18 — minor — Story 94 does not say which node plays which role

*Where:* D-F4-17 and stage 4 ([plan:879-886](slice-f4-implementation-plan.md#L879)), story 94.

*Problem.* The story names a buyer, a seller and an exchange. The demo has two nodes (Alice and Bob; Bob owns the exchange). The story shows only one delivery path (the same node or direct), not the mailbox.

*Fix.* Write the roles: for example Alice is the buyer, Bob owns the exchange and the seller's offering. Say that the story shows the direct path and that the mailbox path is covered by T30 only.

*Status:* Fixed (3c505e1b)

#### P19 — minor — The allow-list push comes after `publish_to_source`, so the first notification can race it

*Where:* D-F4-9 ([plan:661-678](slice-f4-implementation-plan.md#L661)); [client_sources.rs:232](../../../../crates/roym_exchange/src/app/client_sources.rs#L232).

*Problem.* The plan pushes the allow-list after `publish_to_source` succeeds. A match job can run right after the publish, and the notification may reach the inbox before the push. The answer is `not-my-exchange`, a final refusal, and Q2 (a) then writes a stop.

*Fix.* Push before the publish call for an address that is not yet in the list (a failed push is still only a warning). With P8's 24-hour stop the damage is also small. Add a test for the order.

*Status:* Fixed (3c505e1b)

## Plan review round 2 — Claude Sonnet 5.5 (Claude Code), 2026-12-21

Plan reviewed: [slice-f4-implementation-plan.md](slice-f4-implementation-plan.md) after `3c505e1b` (1 425 lines). The change docs EM and IM were also changed in that commit, so I read their new rows too. The code is still the code of `main` (the only commits past it are documents). I read the whole plan again, not only the changed parts, and checked each claimed fix against the plan text and the code.

**Summary:** 0 blockers, 1 major, 3 minor (P20 to P23). All 19 round 1 fixes hold. P20 to P23 fixed in `569c889c` (checked in round 3).

### The round 1 fixes, one by one

| Id | Fixed in the plan | Checked |
| --- | --- | --- |
| P1 | `day:notify:<inbox_address>\|<own_issuer>` at the exchange and `day:caller:<caller or internal>` at the inbox (D-F4-7, D-F4-13 step 8); the inbox prunes with `delete_old_counters` on write; T6 and T21 run a prune between two sends | Correct. `delete_old_counters` ([wire_slot.rs:268](../../../../crates/roym_core/src/wire_slot.rs#L268)) takes the bucket from the last `:` part, so a key with colons (`did:key:…`) still parses. The existing prune covers the collection, so the second `SlotStore` is pruned too. |
| P2 | `own_issuer` from the verified index row; inbox step 2 `not-yours` before any slot; day key per `(inbox_address, own_issuer)`; point 2.2-14; T2, T17; S0 check | Correct. I checked point 2.2-14 in the code: an intent is signed under `signing::owner_did`, and the write is refused when the envelope's issuer differs ([signed_write.rs:85](../../../../crates/roym_catalog/src/app/signed_write.rs#L85)). So the issuer on the index row is the DID `inbox` reads as owner. P22 is only about two unclear sentences. |
| P3 | `valid_until_secs` in `inbox.notify`; inbox step 5 `expired`; `inbox.list` hides expired rows; point 2.2-5 now says the true router path; IM-15 deviation; T4, T21, T30 test the effect | Correct. The IM doc row says the same. |
| P4 | `forget` deletes by either side; send-time recheck of both index rows, the publication, `status_cache::listed`, `inbox_address` and `notify`; `dropped_stale` count; T20 | Correct. See P20 for one side effect of the same cleanup. |
| P5 | `finish_publish` gets `same_version`; `after_publish` does nothing for a replay; `done` rows kept; bound 3 covers `done` and `sent`; T36 | The replay guard is correct. The `done` rows are deleted on a new version of the own side. That brings P5's problem back for an edited want (P20). |
| P6 | `not_before_secs`, `daily_limited_day`, index, the queue reads only due rows; T21 has the 25 and 5 case | Correct. |
| P7 | `MATCH_RESERVE_MS`, `work_queues` helper, feed block moved to `drive/feed.rs`, feed errors become warnings, T27 | Correct in design. P21 asks for a precise `has_work` and `again`. |
| P8 | 24-hour stop (`notify_stops` with `stopped_at_secs`); size checked before queueing on the escaped params; `MAX_NOTIFY_FRAME_BYTES` shared by the exchange and the inbox; backlog row for the mailbox case; T22 has the offline variant | Correct. See P23 for the size value. |
| P9 | Order: caller, owner issuer, size, repeat, expiry, mute, verify, day slot just before the write; T3 | Correct. P22 notes that the EM-30 row lists the checks in a different order. |
| P10 | Same-issuer pairs skipped in both jobs and in **First matches** (S13); backlog row for the weekly dedupe | Correct. |
| P11 | `done` state used; `Ok(None)` marks `done`; `sent` rows deleted after `retry_until_secs` plus one day; `wire_slot::decrement` (new; it does not exist in the code today, and the plan says "new"); queue cap pruned in the run | Correct. |
| P12 | B2 (re-save keeps state), B17, B18, B19, the shared `register_inbox_address` helper and the file list | Correct. I checked that every file named in D-F4-1 exists. `wants/publish.test.ts` is a new file (T33). |
| P13 | `inbox.list` stops at 768 KiB and returns `next_after`; T7 | Correct. |
| P14 | Section 7.4 table and the rule "baseline plus 10 %, never below the old stop"; S0 measures before code | Correct. The baselines are measured in S0, which is the right place. |
| P15 | About 6 lines, cap 800; section 7.2 now says "at most 800" | Correct. |
| P16 | `kind` and `notify` added to `search_index_indexes`; indexes declared for the new collections; `match_jobs` capped at 5 000 and 7 days | Correct. |
| P17 | Signatures of `matching_jobs::run`, `has_work`, `read_listed` and `exchange_filter` (with `extra_clauses`) written | Correct. I checked the callers in [browse_ops.rs](../../../../crates/roym_exchange/src/app/browse_ops.rs): `read_listed` is called at lines 132, 216 and 283 and `exchange_filter` at 167 and in `ranked.rs`; all can pass `&[]`. |
| P18 | Story 94 names the roles and says it shows the direct path only | Correct. |
| P19 | Push before the remote call of `publish_to_source` when the address is new; T24 | Correct. |

**Other checks.** The new line links in the plan (`drive.rs:62`, `:71`, `browse_ops.rs:150`, `:159`, `status_cache.rs:298`, `search_ops.rs:403`, `intent.rs:593`, `taxonomy.rs:115`) point at the named code. The EM doc rows EM-29 to EM-32, the new EM decisions D-EM-25 to D-EM-30 and the IM deviations say what the plan says. The six owner answers in section 2.1 match what status.md records. `python3 .github/scripts/check-planning-refs.py` passes and `cargo xtask check-change-docs` says all 17 change docs are valid (an empty `docs/planning/changes/.claude/.cc-writes` folder, made by the tool sandbox, first failed it; I removed it with `rmdir`).

### Findings

#### P20 — major — Editing a want deletes its `done` rows, so the next job sends every old match again and the inbox ignores them

*Where:* D-F4-3 ([plan:668-672](slice-f4-implementation-plan.md#L668)), D-F4-7 last bullet ([plan:810-816](slice-f4-implementation-plan.md#L810)), T36 ([plan:1220](slice-f4-implementation-plan.md#L1220)); the key in D-F4-7 and the repeat check in D-F4-13 step 4.

*Problem.* The queue key is `nt:<sha256(want_id|offering_id|offering_record_id|role)>`, and the inbox stores a notification under the same `(key, role)`. The key has no record id of the person's own intent. A new version of a want has the same `want_id`. The plan deletes the `done` rows of the intent on either side when a new version is stored, "so a new version can notify again". For a want, the old rows have the same keys as the rows the new job will queue. So the exchange sends them again. The inbox finds the stored key and answers `{}` with no new effect (step 4). The person sees nothing new, but each repeat used one of the 20 sends a day at the exchange, and the outbox gets the same idempotency key a second time. This is the failure P5 was meant to stop, now caused by a normal action (editing a want). It also makes T36's last sentence false.

*Failure case.* Asha's want has 30 matches, all `done`. She changes the budget and publishes version 2. The job finds the same 30 offerings (plus 2 new ones), and 32 rows are queued. 20 are sent that day. The inbox ignores the 18 repeats it has stored (the 2 new ones may be in the queue behind them, or blocked until tomorrow by the day limit). For the next day, Asha's real new matches wait behind repeats.

*Fix.* Do not delete `done` or `sent` rows when the own side gets a new version. Delete them only when the intent is withdrawn, or when `inbox_address` changed. Keep the old `queued` rows rule (the send-time recheck drops a queued row whose `own_record_id` is old, and the new job queues it again). Then bound 3 skips the pairs that were already sent, and only really new offerings are queued. Say in the text and in T36: "a new want version does not send an old match again". If the owner wants a re-notice after an edit, the key must carry the own record id, and then the inbox stores a second row for the same offering. Say which one is chosen. I recommend not sending again.

*Status:* Fixed (569c889c)

#### P21 — minor — `has_work` and `again` are not defined for the new queue, so the feed reserve may stay on for days

*Where:* D-F4-10 ([plan:906-923](slice-f4-implementation-plan.md#L906)), D-F4-8 status bullet ([plan:854-861](slice-f4-implementation-plan.md#L854)), T27.

*Problem.* The feed rounds stop 1 700 ms early when `notify_queue::has_work` is true. The plan does not say which rows count. If a `sent` row counts (a receiver with a mailbox may take days to pull), or a `queued` row that waits for tomorrow, the feed is cut from 3 000 ms to 1 300 ms in every drive for as long as that row lives. A large authority then needs more drives to read, and the status cache goes stale sooner. The text for `again` says "a `sent` row poll remains", which is not clear either: a `Pending` row is polled in each drive and is never "done polling". Also the poll takes "the oldest 50 `sent` rows" each time. If 50 receivers stay offline, the same 50 rows are polled in each drive and a later row's `Rejected` (the stop) is never read.

*Fix.* Define: `has_work` is true for a job, or a `queued` row with `not_before_secs <= now`. `sent` rows never reserve time and never set `again`; they are polled in the time that is left. Order the poll by a `last_polled_secs` field (oldest poll first) so every row is read in turn. Add a T27 case: only a future-dated row and 60 pending `sent` rows exist, the feed keeps its full time and `again` is false.

*Status:* Fixed (569c889c)

#### P22 — minor — Two sentences cannot be tested as written: "a different issuer" (D-F4-7, T17) and the EM-30 row's check order

*Where:* D-F4-7 second bullet ([plan:774-776](slice-f4-implementation-plan.md#L774)), T17; EM-30 row in [the EM doc](../../changes/roym-exchange-membership/change.md).

*Problem.* (1) The plan says a pair is skipped when the receiver's own row "has a different issuer". Different from what? The exchange cannot know who owns the inbox. It knows only the issuer on the row, so the only check it can make is the inbox's `not-yours`. A developer will not know what to build or what T17 must show. (2) The new EM-30 row lists the checks as "owner issuer, a shared size cap, the idempotency key before the daily limit, expiry, mutes, the daily limit per exchange and the matched intent's signature". The plan checks the signature before the day slot (step 7, then 8) so a bad `matched` does not use a slot. A developer who follows EM-30 spends the slot first.

*Fix.* (1) Replace "different issuer" with the real rule: the row carries `own_issuer` from the index row, and the exchange skips a pair whose own issuer equals the matched issuer (the P10 rule). The `not-yours` case is tested at the inbox only (T2). Change T17 to match. (2) Put the signature check before the daily limit in the EM-30 row, in the same order as D-F4-13.

*Status:* Fixed (569c889c)

#### P23 — minor — The 48 KiB size cap drops large offerings with no sign to anyone, and shares a count with the 50-row cut

*Where:* D-F4-7 bound 4 and the `MAX_NOTIFY_FRAME_BYTES` bullet ([plan:784-794](slice-f4-implementation-plan.md#L784)), B12, section 8.

*Problem.* An intent record may be up to 64 KiB. The cap is 48 KiB for the whole request, and the check runs on the escaped `["<json>"]` string, so a record of about 40 KiB or more is never notified. It is counted in `notifications_cut`, the same count as "more than 50 matches for one version". An operator who sees the count cannot tell the two apart. The backlog has no row for it.

*Fix.* Count the size drops in their own field (for example `notifications_oversize`) in `MatchingCounts`, or say in B12 that the count has two causes. Add one backlog row: "An offering whose record is over about 40 KiB is not notified; the cap follows the 64 KiB mailbox seal". Note the value (48 KiB) is measured in S0, as a seal of a full frame must fit.

*Status:* Fixed (569c889c)

## Plan review round 3 — Claude Sonnet 5.5 (Claude Code), 2026-12-21

Plan reviewed: [slice-f4-implementation-plan.md](slice-f4-implementation-plan.md) after `569c889c` (1 461 lines). I read the diff of that commit (plan, EM doc, IM doc) and then searched the whole plan for old text that the fixes should have changed.

**Summary:** 0 blockers, 0 major, 1 minor (P24). P20 to P23 hold. 1 open.

### The round 2 fixes, one by one

| Id | Fixed in the plan | Checked |
| --- | --- | --- |
| P20 | `after_publish` no longer deletes `done` or `sent` rows for a new version; they go only on withdrawal (`forget`, every state), on an `inbox_address` change, or at `retry_until_secs`. D-F4-3, D-F4-7, B8, D-EM-25, the IM-14 deviation, T20 and T36 all say the same | Correct. Bound 3 now skips every pair already sent, so an edited want queues only offerings it did not meet before. A new offering version has a new key (the offering record id is in it), so it still notifies. No sentence in the plan still says "a new version can notify again" (I searched). P24 is about the end of the `done` row's life. |
| P21 | `has_work` is true only for a queued job, or a `queued` row with `not_before_secs <= now`; `sent` rows never reserve time and never set `again`; polls order by `last_polled_secs` (new field and index); T27 has the 60 pending `sent` rows case | Correct. D-F4-10, D-F4-8, D-EM-27 and the 2.3 list agree. The diagram in D-F4-10 shows `has_work` without `(now)`, which is only a short form. |
| P22 | D-F4-7 and T17 now use the real rule (own issuer equals matched issuer is skipped; `not-yours` is tested at the inbox only, T2); the EM-30 row lists the checks in D-F4-13's order, the day limit last | Correct. B5, section 2.3 and the EM-30 row now give the same order. |
| P23 | New count `notifications_oversize` in B12, D-F4-11, T21, T28, the EM-29 row and D-EM-26; backlog row for records of about 40 KiB or more; S0 measures the 48 KiB value | Correct. |

The other plan sections that mention the counts (`notifications_cut` in T19, line 852) are right: they are about the 50-row cut and the stale drop.

### Findings

#### P24 — minor — A `done` row is deleted after at most 7 days, but the inbox remembers a notification for 30, so an old want edited later sends its matches again

*Where:* D-F4-7 (`retry_until_secs` and the `done` rule, [plan:818-832](slice-f4-implementation-plan.md#L818)); D-F4-13 step 9 (30-day prune).

*Problem.* P20's fix keeps a `done` row "until `retry_until_secs`". That value is the earlier of the want's close time and 7 days after queueing. A want may stay open much longer (up to 90 days). After day 7 the `done` rows are gone, bound 3 no longer sees them, and the inbox still holds the notification (30 days) and ignores a repeat. So an edit of a week-old want queues its old matches again. Each repeat uses a send of the exchange's 20 a day, and the inbox ignores it. This is P20's failure, but only after the first week.

*Fix.* Keep a `done` row (and a stopped `sent` row) until the earlier of the want's close time and 30 days after it was queued, the same age as the inbox's memory. The 5 000-row cap and its prune already bound the table. Keep `retry_until_secs` for the send only. Add a T36 case: a `done` row of day 8 still blocks a repeat.

*Status:* Fixed (02868d1d)

## Plan review round 4 — Claude Sonnet 5.5 (Claude Code), 2026-12-21

Plan reviewed: [slice-f4-implementation-plan.md](slice-f4-implementation-plan.md) after `02868d1d`. I read the diff of that commit (plan, EM doc, IM doc) and searched the plan for every place that names `retry_until_secs`, `keep_until_secs` and the 5 000-row cap.

**Summary:** 0 blockers, 1 major, 0 minor (P25). P24 holds. 1 open.

### The round 3 fix, checked

| Id | Fixed in the plan | Checked |
| --- | --- | --- |
| P24 | New row fields `keep_until_secs` (the earlier of the want's close time and 30 days after queueing, the inbox's memory time) and `stopped`; `done` and stopped `sent` rows stay until `keep_until_secs`; `retry_until_secs` bounds sending only; a `Rejected` row is kept as a stopped `sent` row and is not polled again; T22 and T36 (the day 8 case) test it; D-EM-25, D-EM-27, the IM-9 and IM-14 deviations agree | Correct for the repeat problem. The plan has no old "until `retry_until_secs`" text left for `done` rows. A stopped row also blocks a re-send of the same refused key for 30 days. That is fine: the refusal was final for that notification, and new matches have new keys. |

### Findings

#### P25 — major — Memory rows now live 30 days but count toward the 5 000-row cap, so a busy exchange stops sending new notifications

*Where:* D-F4-7 bound 5 and the prune bullet ([plan:803-804](slice-f4-implementation-plan.md#L803), [plan:837-841](slice-f4-implementation-plan.md#L837)), T19.

*Problem.* Bound 5 says "at most 5 000 rows in all; past that, a cut adds to `notifications_cut`". Before P24, a finished row lived at most 7 days. Now every `done` and stopped `sent` row lives up to 30 days. They are only memory (they block a repeat); they send nothing. An exchange that queues about 170 notifications a day fills the 5 000 rows in 30 days. After that every new notification is cut, and the table frees only as old rows reach `keep_until_secs`. The plan does not say that the prune frees finished rows first to make room. T19 says "finished rows are pruned in the queue run", which can mean only the rows past `keep_until_secs`.

*Failure case.* An exchange with a few hundred active members sends 200 notifications a day. On day 26 the table is full. From then on a new match for a person is counted in `notifications_cut` and never sent, until some row from day 1 ends. The service looks healthy, and `exchange.info` shows only a growing count.

*Fix.* Count only `queued` and not-finished `sent` rows against the 5 000 cap. Give the finished rows (`done` and stopped) their own cap, for example 50 000, and when it is full delete the oldest finished rows first (this loses only a little repeat memory, never a pending send). Say it in bound 5 and in the prune bullet, count the finished-row eviction in `exchange.info` or in the node's warnings, and add a T19 case: 5 000 finished rows and one new match: the new match is queued and the oldest finished row is evicted.

*Status:* Fixed (cea8ee72)

## Plan review round 5 — Claude Sonnet 5.5 (Claude Code), 2026-12-21

Plan reviewed: [slice-f4-implementation-plan.md](slice-f4-implementation-plan.md) after `cea8ee72`. I read the diff of that commit (plan, EM doc, IM doc) and searched the plan for every mention of the row caps.

**Summary:** 0 blockers, 0 major, 1 minor (P26). P25 holds. 1 open.

### The round 4 fix, checked

| Id | Fixed in the plan | Checked |
| --- | --- | --- |
| P25 | Bound 5 counts only pending rows (`queued`, or `sent` and not stopped) against 5 000; finished rows (`done` and stopped `sent`) have their own 50 000-row cap and the oldest go first (by `keep_until_secs`, then `queued_at_secs`); new count `notifications_evicted` in B12, D-F4-11, T28 and the EM-29 row; the queue run enforces both caps; an eviction is also a drive warning; D-EM-25 and the IM-14 deviation agree | Correct. A busy exchange keeps sending when memory rows are many, and an eviction loses only a repeat memory, never a pending send. The stored row holds ids and addresses, not the envelope, so 50 000 rows are small. P26 is only about the test. |

### Findings

#### P26 — minor — T19 cannot show the eviction: it uses 5 000 finished rows, but eviction starts at 50 000

*Where:* T19 ([plan:1257](slice-f4-implementation-plan.md#L1257)), D-F4-7 bound 5 ([plan:805-812](slice-f4-implementation-plan.md#L805)).

*Problem.* T19 says: "with 5 000 finished rows and one new match, the new match is queued and the oldest finished row is evicted (`notifications_evicted` 1)". The finished cap is 50 000. With 5 000 finished rows nothing is evicted, so the test as written fails, or it passes only if the developer reads "5 000" as a typing error. A test that writes 50 000 rows is slow.

*Fix.* Say in T19 that the two caps are constants the test can set small (for example `PENDING_CAP` 5 and `FINISHED_CAP` 8 in test builds), or that the test writes 50 000 small rows directly with one `create` call. Keep the check: at the finished cap, one new match is queued and the oldest finished row is evicted (`notifications_evicted` 1); at the pending cap, `notifications_cut` grows and no finished row is evicted.

*Status:* Fixed (eef544a9)

## Plan review round 6 — Claude Sonnet 5.5 (Claude Code), 2026-12-21

Plan reviewed: [slice-f4-implementation-plan.md](slice-f4-implementation-plan.md) after `eef544a9`. I read the diff of that commit and searched the plan for the cap names.

**Summary:** 0 blockers, 0 major, 0 minor. P26 holds. No new findings. 0 open.

### The round 5 fix, checked

| Id | Fixed in the plan | Checked |
| --- | --- | --- |
| P26 | The caps are named constants (`PENDING_CAP = 5_000`, `FINISHED_CAP = 50_000`); one helper takes both as parameters; production passes the constants and tests pass small values (5 and 8); T19 now has the finished-cap case (one new match queued, the oldest finished row evicted, `notifications_evicted` 1), the pending-cap case (`notifications_cut` grows, no eviction) and the prune past `keep_until_secs` | Correct. The queue run in D-F4-8 uses the same helper, and the old "5 000 finished rows" wording is gone. |

No other plan text changed in that commit, so the earlier checks still hold. The plan, the EM doc and the IM doc agree on the caps, the counts and the check order.

