# M08F slice F5 — review

*Reader: the developer who fixes the F5 implementation plan, the developers who build F5, and the project owner. This file holds the review findings for slice F5. Plan review findings are P1, P2, …. Code review findings are R1, R2, …. Ids are never renumbered. Every item has a status: `Open`, `Fixed (<sha>)`, `Rejected: <reason>` or `Deferred: <backlog link>`.*

## Plan review round 1 — Claude Sonnet 5.6 (Claude Code), 2026-12-24

Plan reviewed: [slice-f5-implementation-plan.md](slice-f5-implementation-plan.md) (written by Claude Opus 5.6, 1 033 lines). The branch `feat/m08f-f5-friend-exchanges-close-out` adds only planning docs to `main`, so the code facts are checked against the code of `main`. There is no earlier round.

**Change docs.** The prompt lists five: `roym-exchange-membership` (EM doc), `roym-intent-matching` (IM doc), `roym-value-exchange` (VX doc), `roym-intents` (IN doc) and `roym-agreements` (AG doc). [task.md](task.md) names no other change doc. The criteria in plan section 3.1 sit in the right docs. F5 changes no signed record, so "no change" for the IN doc and the AG doc is correct.

**Words used here.** *Home exchange:* the exchange that holds the wanter's want, and forwards it. *Friend:* an exchange on the other exchange's friend list.

**Summary:** 0 blockers, 7 major (P1 to P7), 9 minor (P8 to P16). All 16 answered in `2b138656` by Claude Opus 5.6 (Claude Code), 2026-12-24: 15 fixed, and P5 fixed with one claim rejected. Each finding has an *Answer*. The fixes are not checked by a second review yet.

### What was checked and found correct

- **The code links.** All 66 distinct `#L` links in the plan point at the named code.
- **Points 1 to 12 of section 2.2.** The important ones are true in the code. A refusal from `exchange` is a normal answer, so the host records "delivered" (point 2). `mark_source_ok` creates a missing source row (point 4). `delete_old_counters` knows only hour and day buckets (point 7). `recheck_row` needs the matched offering in this exchange's own `publications` (point 9). `sources[0]` is chosen by address (point 10). `serve_exchange` sends no `friends` (point 11).
- **The callers.** The callers of `exchange.search`, the readers of `sources[0]` and the writers of the exchange settings are complete.
- **Both builds.** `exchange` uses `handle_invoke` in both builds today, so S9 must change both. A call from the same node is `Internal` in both builds (see P1).
- **F4 note.** The F4 review asked F5 to decide whose name a forwarded match shows. D-F5-13 decides it.
- **No WIT file and no manifest change.** This is correct. `exchange` needs no new wake event or `depends_on` edge.
- **Backlog rows** 630, 649, 650, 681, 682, 695, 726 and 729 say what section 8 says.
- **Size rules.** S7 and S8 split the two large files before adding to them.
- **"How this is shown to an end user"** has 6 user bullets and 3 developer bullets.

### Owner questions: reviewer view

All four are answered. I raise no new question.

- **Q1 (b).** Agree. The numbers add up: 1 700 + 700 + 250 + 2 300 = 4 950 ms, under 5 000 ms. The new 2 s gap also lowers the whole exchange to 30 forwarded searches a minute. That is now equal to the limit for one caller (P10). Keep the measurement in S6.
- **Q2 (a).** Agree. Also decide what happens when the person removes the tick later (P13).
- **Q3 (a).** Agree. Section 8 adds the backlog row.
- **Q4 (a).** Agree. The four stages build in order.
- **One thing the owner can decide early.** The Hub Matches chunk has 49 gzip bytes left (section 7.4). S13 will probably pass the stop, and the implementer will then stop and ask. A new stop value chosen now avoids that pause.

**Owner decisions after this round (2026-12-24).**

- The owner confirmed Q1 (b), Q2 (a), Q3 (a) and Q4 (a). P10 and P13 stayed open then, because confirming an answer does not close them. Both are now fixed in the plan (see below).
- The owner accepted a new stop for the Hub Matches chunk: 10 240 raw / 3 584 gzip bytes. It is recorded in the plan, section 7.4.

### Findings

#### P1 — major — A friend on the same node has no DID, and the plan does not say what happens

*Where:* [D-F5-9](slice-f5-implementation-plan.md#L540), [D-F5-12](slice-f5-implementation-plan.md#L638), [D-F5-13](slice-f5-implementation-plan.md#L656). Criteria EM-38 (EM doc) and IM-12 (IM doc). Code: `invoke_local` ([router.rs:239](../../../../crates/router/src/proxy/router.rs#L239)) and `caller` ([host.rs:735](../../../../crates/app_host_native/src/host.rs#L735)).

*Problem.* A call between two services on one node is a local call. It arrives as `Caller::Internal`, in the WASM build and in the native build. It has no DID. `admit` lets `Internal` pass a `VerifiedOnly` method. D-F5-9 says "check that the caller is on this exchange's friend list". D-F5-13 says `source_exchange` must be the caller. Neither can be done for an `Internal` caller. Two installations of `exchange` on one node can list each other as friends.

*Failure case.* One owner runs two exchanges on one node, and each lists the other. If the implementer compares a DID, every `forward-want` and `forwarded-match` is refused. It is retried 5 times and then stops. Nothing tells the owner why. If the implementer treats `Internal` as a friend, any local service can put wants into `forwarded_wants` and matches into the notify queue, with any `source_exchange`.

*Fix.* Decide one rule and write it into D-F5-9. The simplest: the two methods refuse `Internal` with `not-a-friend`, and `set_settings` refuses a friend that is an exchange on this node, or the plan records that same-node friends are not supported in the EM doc and in the backlog. If same-node friends must work, the plan must say how the receiver learns which installation is calling. Add a test on both builds.

*Answer:* D-F5-9: both methods refuse `Internal` with `not-a-friend`. Forwarded wants between two exchanges on one node are not supported. `set_settings` cannot refuse such a friend, because a guest cannot see where an address runs, so the EM doc, the developer guide and a backlog row say it. A forwarded search between them works. Test T36, on both builds.

*Status:* Fixed (2b138656)

#### P2 — major — A friend can hide your exchange's own result on the client

*Where:* [D-F5-3](slice-f5-implementation-plan.md#L428), [S5](slice-f5-implementation-plan.md#L821). Criteria EM-33 and VX-33. Code: `dedupe_source` ([merge.rs:121](../../../../crates/roym_federated_query/src/merge.rs#L121)).

*Problem.* D-F5-3 says that two versions of one intent both stay, and the client chooses the newest. Across exchanges this is true. Inside the answer of one exchange it is not. `dedupe_source` keeps one row for each `intent_id` from one exchange. It keeps the row with the highest *claimed* `issued_at_secs`, before any signature is checked. With forwarding, the answer of one exchange holds the own copy and the friend copy of the same intent. The claimed time of the friend copy is not checked by anyone before this step.

*Failure case.* A friend returns a copy of an offering that your exchange also holds, with a larger `issued_at_secs` and an envelope that does not match. The client keeps the friend row and drops your exchange's row. Then verification refuses the friend row. The offering is gone, and it shows only as refused. Search is open, so a friend can read the own results of the exchange and build such copies.

*Fix.* In the client, key `dedupe_source` on `(intent_id, record_id)` for an exchange answer. `try_group` already tries the copies in turn and takes the first one that verifies. Add a test: the friend copy claims a newer time and fails, and the own copy still shows. T6 and T10 must include it.

*Answer:* D-F5-3 and S5, with a stronger rule than the proposed key. `record_id` is also only a claim, so a friend can copy it. The client now runs `dedupe_source` once for each origin inside an answer (the exchange itself, or one friend). The forwarding exchange had the same fault: it joined copies by record id alone. It now joins them only when the envelope and the claimed fields are equal too. Tests T6, T10 and T11.

*Status:* Fixed (2b138656)

#### P3 — major — The exchange's own hides do not cover friend results or friend matches

*Where:* [D-F5-3](slice-f5-implementation-plan.md#L428), [S4](slice-f5-implementation-plan.md#L781), [D-F5-12](slice-f5-implementation-plan.md#L638). Criterion EM-15 (EM doc). Code: `hide_cut` and `active_hide_for_intent` ([hide_ops.rs:64](../../../../crates/roym_exchange/src/app/hide_ops.rs#L64), [:346](../../../../crates/roym_exchange/src/app/hide_ops.rs#L346)).

*Problem.* The owner of an exchange hides one intent with `exchange.hide`. The EM doc says: a hidden intent is not listed. Today that covers every result the exchange can give. With forwarding, the same intent can come back from a friend. The plan adds friend results to the answer, and friend matches to the notify queue, and it does not check the hide list in either place. The plan checks hides only for the *want* (D-F5-14, T25). `intent_id` contains the issuer, so a hide names exactly one publisher's intent.

*Failure case.* A publisher publishes a scam offering to exchange A and to friend B. The owner of A hides it. A search at A still shows it, from B. A new want at A gets a match for it, and A notifies the wanter.

*Fix.* When forwarding, A drops every friend result whose `intent_id` has an active hide at A. A also drops a forwarded match for such an intent, in `forwarded-match` and again at send time in `recheck_row`. Add tests for both. Say in D-F5-3 that the hide list applies to the merged answer. An authority suspension or a publishing policy stays the friend's own business, as today.

*Answer:* D-F5-3, D-F5-12, S4 and S12: the hide list applies to friends' results, to a friend's match when it arrives, and again when it is sent. EM-15 is now in section 3.1. Tests T6, T22 and T25. Found on the way: `exchange.hide` needs a publication on this exchange, so an owner cannot hide an intent that only a friend holds. Section 8 adds a backlog row for it.

*Status:* Fixed (2b138656)

#### P4 — major — A stranger can choose the higher search limit and still make the exchange forward

*Where:* [D-F5-6](slice-f5-implementation-plan.md#L498), [S4](slice-f5-implementation-plan.md#L781). Criterion EM-37.

*Problem.* D-F5-6 calls a search "forwarded" when the last entry of `visited` is the caller's own DID. Such a search uses `min:fwd`, 60 a minute (3 600 an hour), and not the 600-an-hour slot. D-F5-6 says this gives a stranger nothing new, because "a forwarded search only reads the own index". That is not true. S4 step 2 decides forwarding from the caller, the cursor, `hops` and the friend list. It does not look at `visited` for the class. A stranger sends `hops: 1` and `visited: [own DID]`. The call counts as forwarded, and it forwards, because the caller itself is only removed from the friend list.

*Failure case.* One key sends such searches. It gets 6 times more searches than the hourly limit allows. 30 of them each minute can reach the friends, which is every step the exchange has (P10).

*Fix.* A call counts as forwarded only when `visited` ends with the caller **and** `hops` is 0 or absent. A real forwarding exchange sends `hops: 0` while `MAX_HOPS` is 1. With `hops` of 1 or more, the call uses the hour slot. Then the argument in D-F5-6 is true. Add this case to T13.

*Answer:* D-F5-6 and S3: a call counts as forwarded only when `hops` is 0 or absent too. Test T13 has the case.

*Status:* Fixed (2b138656)

#### P5 — major — A call that the host gives up on is not handled, and the plan's "30 days" is wrong

*Where:* [D-F5-10](slice-f5-implementation-plan.md#L560), [section 11](slice-f5-implementation-plan.md#L1231), [S10](slice-f5-implementation-plan.md#L945). Criteria IM-12 and IM-13. Code: the queue attempt limit ([sandbox.rs:326](../../../../crates/core/src/config/sandbox.rs#L326)), `enqueue_tracked` ([router.rs:665](../../../../crates/router/src/proxy/router.rs#L665)), and the retry of `GivenUp` ([withdrawals.rs:168](../../../../crates/roym_exchange/src/app/drive/withdrawals.rs#L168)).

*Problem.* `exchange` has no mailbox. The host stops a queued call to such a node after 54 attempts, about 10 hours. The state is then `GivenUp`. `retry_until_secs` can only end it earlier. D-F5-10 handles only "a refused call". Section 11 says that a friend misses a want only when it is off for more than 30 days or until the want closes. That is not true. Also, a refusal can arrive in two ways: as `Rejected` in a later poll, or as an `Err` from `enqueue_tracked` at once, because the host tries the call right away. The plan names only the first.

*Failure case.* A friend is off overnight. The want, the withdrawal or the match is `GivenUp`. If the implementer handles only `Rejected`, the row stays "sent" and is never sent again. A closed want then stays open at the friend until its close time, and the friend keeps sending matches.

*Fix.* In D-F5-10, treat `GivenUp` like a refusal: a new idempotency key, a wait, at most 5 tries. Treat an `Err` from `enqueue_tracked` the same way. Correct section 11. One try ends after about 10 hours. Five tries with no wait end after about 2 days. Add the backlog row for the limit. Add a `GivenUp` case to T23.

*Answer:* Fixed in part, one claim not accepted. **Accepted:** `GivenUp`, an `Err` from `enqueue_tracked` and a missing status were not handled. D-F5-10 now has a table with every outcome, and T23 tests each line. **Not accepted:** "the host stops after 54 attempts, about 10 hours" and "`retry_until_secs` can only end it earlier". With `retry_until_secs` set, the host goes on past the attempt limit until that time ([outbox_forwarding.rs:253](../../../../crates/router/src/proxy/outbox_forwarding.rs#L253), test `retry_until_defers_past_the_budget_then_delivers` in [tracked_retry.rs:61](../../../../crates/router/src/proxy/tests/tracked_retry.rs#L61), and the text in [proxy.wit:236](../../../../crates/wit_interfaces/wit/proxy/proxy.wit#L236)). So a friend that is off overnight still gets the want, and no backlog row is needed. Section 11 is corrected for another reason: after 30 days the exchange starts a new try, so only the want's close time ends it.

*Status:* Fixed (2b138656); one claim Rejected: the code does the opposite, see the answer

#### P6 — major — One friend that is off can stop the feed reads and delay matching

*Where:* [D-F5-11](slice-f5-implementation-plan.md#L616), T23. Code: `DRIVE_WORK_MS` 3 000 ([status_cache.rs:31](../../../../crates/roym_exchange/src/app/status_cache.rs#L31)), `has_time_for_call` ([feed.rs:116](../../../../crates/roym_exchange/src/app/status_cache/feed.rs#L116)), probe budget 2 s ([proxy.rs:99](../../../../crates/router/src/proxy.rs#L99)).

*Problem.* The new step runs before the feed reads and the match and notify work. A first try to a node that is off can take 2 s. The feed starts a call only when 2 s are left. So after one such try, no feed read can start in that drive. "A row is tried once" is true for one row, not for one friend: 100 rows for an off friend give 100 drives with the same problem. `again` is true while rows wait, so the drives follow each other. D-F5-11 compares the worst case (3 s) with the 5 s of the wake. It does not compare it with the drive's own work budget, which is 3 s.

*Failure case.* A friend is off. The exchange has 200 match rows for it. For many minutes, each drive spends 2 s on that friend. The feed does not run, so membership status and revocations are not refreshed. Matches and notifications for other people also wait.

*Fix.* Hold the friend, not only the row: after a slow or failed try, set `not_before_secs` on all waiting rows of that friend (for example 10 minutes). Also start a send only if `DEFAULT_SOURCE_TIMEOUT_MS` is still left after it, or move the step after the feed and the work queues. Test: an off friend with many rows does not stop a feed read or a notification.

*Answer:* D-F5-11: the step is now the last one of the drive, and a slow or failed first try holds the **friend** for 10 minutes, in one row. The other proposed fix (start a send only if 2 s are left after it) cannot work: a 2 s try plus 2 s is more than the 3 s of the drive. Test T23 has an off friend with 200 rows.

*Status:* Fixed (2b138656)

#### P7 — major — One friend can fill `friend_sends`, and then own forwards and withdrawals are lost

*Where:* [D-F5-10](slice-f5-implementation-plan.md#L560), [S11](slice-f5-implementation-plan.md#L969). Criteria IM-12 and IM-13.

*Problem.* One table holds want rows, withdrawal rows and match rows, with one cap of 5 000. Finished rows stay until the want closes, at most 30 days. S11 writes up to 50 match rows for one forwarded want. So 100 forwarded wants from one friend can fill the whole table. When it is full, "a row is not written". That also drops the exchange's own want rows and withdrawal rows.

*Failure case.* Friend A forwards 100 wants to exchange B, and B has many offerings. B's table is full. A wanter at B publishes a want. It is not sent to B's friends. Or the wanter closes it, and no friend is told. Only a counter rises.

*Fix.* Use separate caps: one for match rows **per friend** (for example 1 000), and a reserved part for want and withdrawal rows. A withdrawal row must never be dropped by the cap. Count a finished match row apart, or keep only its key. Add the cap cases to T23.

*Answer:* D-F5-10: a cap for each friend and each kind of row, with finished match rows counted apart. There is now one want row for each friend and want. A withdrawal changes that row, so it needs no new row and no cap can drop it. Test T23.

*Status:* Fixed (2b138656)

#### P8 — minor — The client does not limit what another exchange sends

*Where:* [D-F5-3](slice-f5-implementation-plan.md#L428), [S5](slice-f5-implementation-plan.md#L821), [S13](slice-f5-implementation-plan.md#L1003).

*Problem.* The friend check of D-F5-5 runs in the forwarding exchange. The client trusts the forwarding exchange. An exchange can send many `parts`, repeated names in `sources`, long labels, or more than 4 friends. Only the 800 KiB answer limit bounds them. S13 also calls `exchange.probe-info` for each listed exchange and shows the friend names by itself.

*Failure case.* A bad exchange sends thousands of names and parts. The check "each name is the exchange or one of its parts" then runs in quadratic time, or makes thousands of source entries. The whole `find` fails, so the results of the good exchanges are lost too.

*Fix.* The client refuses the answer as `unreadable` when it has more than 4 parts, a repeated or non-`did:key` part, a part that is the answering exchange, or more than 5 names on one result. `probe-info` readers keep at most 4 friends and cut a label at 64 bytes. Use the same check as the forwarder.

*Answer:* D-F5-3 and S5 give the limits. `exchange.probe-info` cleans its friend list with the same function. Test T10.

*Status:* Fixed (2b138656)

#### P9 — minor — The `find` answer loses the friend list

*Where:* [S5](slice-f5-implementation-plan.md#L821), [S7](slice-f5-implementation-plan.md#L868). Criterion EM-36.

*Problem.* S5 puts friend, outcome, count and `next_cursor` into `Page` and `SourceReport`. It does not carry the `friends` list (address and label) of the answer. S7 takes the names of "Found at B, through A" from that list. With `hops: 0` or `max_hops: 0` there are no parts at all, so the Hub cannot offer a direct search of a friend. EM-36 says the client can search a friend directly.

*Fix.* Carry `friends` in `SourceReport` and in the `find` output. Show **Search this friend** for them also when no part exists. Update the golden files.

*Answer:* S5 and S7: `SourceReport` and the `find` output carry `friends`, also when there is no part. Test T9.

*Status:* Fixed (2b138656)

#### P10 — minor — The limit for one caller equals the capacity of the whole exchange

*Where:* [D-F5-1](slice-f5-implementation-plan.md#L383), [D-F5-7](slice-f5-implementation-plan.md#L518). Criterion EM-37.

*Problem.* `FORWARD_PER_CALLER_MINUTE` is 30. The gap is one forwarded search in each 2 s, so the exchange can do 30 a minute in total. One caller can use every step. Then everyone else gets their friends as `rate-limited`.

*Fix.* Lower the limit for one caller, for example to 10 a minute, and write why in D-F5-1.

*Answer:* D-F5-1: 10 a minute for one caller, with the reason. Section 2.3 lists it as a deviation. Test T13.

*Status:* Fixed (2b138656)

#### P11 — minor — EM-37 has no matching test, and its text still says "each second"

*Where:* [T15](slice-f5-implementation-plan.md#L1055), [S14](slice-f5-implementation-plan.md#L1019). EM doc, row EM-37 and the **Limits** paragraph.

*Problem.* EM-37 asks: a test sends a burst of verified searches from many keys and checks that the drive still gets a `call-all` slot. No test in section 7.1 does this. T15 only checks the gap. Also the row and the **Limits** paragraph still say "one forwarded search each second" and "waits less than 1 s". D-EM-31 changed it to 2 s. The plan says not to write the decision again, so no step corrects the criterion.

*Fix.* Add the burst test (a node with a real `call-all` limit, so parity or substrate). In S14, change the EM-37 row and the paragraph to "each 2 seconds", as the earlier slices changed rows in place.

*Answer:* New test T35 (S6), on the WASM engine with the real `call-all` limit. S14 names every text of the EM doc to correct: EM-37, "Limits", "First values" and "Security notes".

*Status:* Fixed (2b138656)

#### P12 — minor — Removing a friend does not stop sends to it

*Where:* [D-F5-10](slice-f5-implementation-plan.md#L560), [S11](slice-f5-implementation-plan.md#L969).

*Problem.* Nothing checks the friend list at send time. Waiting want rows are still sent to a removed friend. A friend that removed the home exchange still keeps its stored wants and sends new matches to it, because S11 checks only the want and the offering. Both exchanges are public, so the harm is small. But the owner asked to stop.

*Fix.* Before a `want` or `match` row is sent, check that the other exchange is still on the list, and delete the row if not. Do not check it for withdrawals. At the friend, also prune the stored wants of a forwarder that is no longer listed. Add a test.

*Answer:* D-F5-10, S9, S10 and S11: the friend list is checked before each send, except for a withdrawal. Saving settings without a friend deletes the wants stored for it. Tests T23 and T37.

*Status:* Fixed (2b138656)

#### P13 — minor — Removing the "notify me" tick does not stop the friends

*Where:* [section 2.1, Q2](slice-f5-implementation-plan.md#L151), [D-F5-12](slice-f5-implementation-plan.md#L638).

*Problem.* A new version of a want without an `inbox_address` is not forwarded (Q2 (a)). The friend keeps the old version and keeps matching it until the close time. D-F5-12 does not list a check that the current want still has an `inbox_address`.

*Fix.* Send each new version to the friends that already have the want, also when it has no `inbox_address`. A friend treats such a version as a stop: it removes the jobs and matches, as for a withdrawn version. D-F5-12 refuses a match when the current want has no `inbox_address`. Add a test.

*Answer:* D-F5-8, D-F5-10 and D-F5-12: a version without an `inbox_address` goes as `paused` to the friends that have the want, and the home exchange refuses a match for it. Tests T18, T19 and T22.

*Status:* Fixed (2b138656)

#### P14 — minor — Forwarded want jobs share the job cap and the two jobs per drive

*Where:* [S9](slice-f5-implementation-plan.md#L908). Code: `MATCH_JOBS_CAP` 5 000 and `MAX_JOBS_PER_DRIVE` 2 ([matching_jobs.rs:34](../../../../crates/roym_exchange/src/app/matching_jobs.rs#L34)).

*Problem.* Forwarded jobs go into the same queue, first in first out, with a cap that removes the oldest. Four friends can send 1 000 wants each. Own jobs then wait behind them, or the oldest are removed.

*Fix.* Run own jobs before forwarded jobs, or give forwarded jobs their own cap. Test: many forwarded wants do not delay the own offering job.

*Answer:* S9: own jobs run first, and the cap counts own jobs only. Forwarded jobs are bounded by the 1 000 stored wants for each friend. Test T37.

*Status:* Fixed (2b138656)

#### P15 — minor — A friend part: what a too-large result does is not defined

*Where:* [D-F5-5](slice-f5-implementation-plan.md#L475). Code: `fill_exchange_page` ([page.rs:91](../../../../crates/roym_core/src/browse/page.rs#L91)).

*Problem.* "A result that alone is over the cap is left out." Today the loop stops at the first result that does not fit, and sets the cursor to the last one sent. With `keep_first: false` and a large first result, the natural change stops at index 0 with no cursor. Then the friend's whole part is empty and has no next page. A result can be large because its membership evidence counts against the cap. Also, the friend's answer holds `facets`, `truncated` and `skipped_currency`. The forwarder does not send them on, but they use the 96 KiB and the friend's time.

*Fix.* Say that the friend skips such a result and continues, and that the cursor moves past it. A forwarded search does not read facets or count other currencies. Add a test with one large result between two small ones.

*Answer:* D-F5-5: a result that does not fit on an empty page is skipped, and the cursor moves past it. A forwarded search reads no facets and counts no other currency. Test T7.

*Status:* Fixed (2b138656)

#### P16 — minor — A parity test cannot prove that the friend's DID equals the call target

*Where:* [S0](slice-f5-implementation-plan.md#L711), step 4. Code: the parity proxies set the caller by hand (`test_proxies.rs`).

*Problem.* S0.4 says S9's first parity test proves that the friend sees the same DID as the routing id it calls. The parity harness writes that DID itself, so the test only proves what the harness wrote.

*Fix.* Use T33 (two nodes, real router) as the proof. F4's `roym_match_notify_e2e` shows the same fact for the inbox, so S0.4 can name it too.

*Answer:* S0 step 4: T32 and T33 (two nodes, real router) are the proof, and F4's `roym_match_notify_e2e` is named.

*Status:* Fixed (2b138656)
