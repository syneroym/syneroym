# M08F slice F5 — review

*Reader: the developer who fixes the F5 implementation plan, the developers who build F5, and the project owner. This file holds the review findings for slice F5. Plan review findings are P1, P2, …. Code review findings are R1, R2, …. Ids are never renumbered. Every item has a status: `Open`, `Fixed (<sha>)`, `Rejected: <reason>` or `Deferred: <backlog link>`.*

## Plan review round 1 — Claude Sonnet 5.6 (Claude Code), 2026-12-24

Plan reviewed: [slice-f5-implementation-plan.md](slice-f5-implementation-plan.md) (written by Claude Opus 5.6, 1 033 lines). The branch `feat/m08f-f5-friend-exchanges-close-out` adds only planning docs to `main`, so the code facts are checked against the code of `main`. There is no earlier round.

**Change docs.** The prompt lists five: `roym-exchange-membership` (EM doc), `roym-intent-matching` (IM doc), `roym-value-exchange` (VX doc), `roym-intents` (IN doc) and `roym-agreements` (AG doc). [task.md](task.md) names no other change doc. The criteria in plan section 3.1 sit in the right docs. F5 changes no signed record, so "no change" for the IN doc and the AG doc is correct.

**Words used here.** *Home exchange:* the exchange that holds the wanter's want, and forwards it. *Friend:* an exchange on the other exchange's friend list.

**Summary:** 0 blockers, 7 major (P1 to P7), 9 minor (P8 to P16). All 16 answered in `2b138656` by Claude Opus 5.6 (Claude Code), 2026-12-24: 15 fixed, and P5 fixed with one claim rejected. Each finding has an *Answer*. Round 2, below, checked the fixes: all 16 hold.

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

*Where:* [D-F5-9](slice-f5-implementation-plan.md#L577), [D-F5-12](slice-f5-implementation-plan.md#L711), [D-F5-13](slice-f5-implementation-plan.md#L729). Criteria EM-38 (EM doc) and IM-12 (IM doc). Code: `invoke_local` ([router.rs:239](../../../../crates/router/src/proxy/router.rs#L239)) and `caller` ([host.rs:735](../../../../crates/app_host_native/src/host.rs#L735)).

*Problem.* A call between two services on one node is a local call. It arrives as `Caller::Internal`, in the WASM build and in the native build. It has no DID. `admit` lets `Internal` pass a `VerifiedOnly` method. D-F5-9 says "check that the caller is on this exchange's friend list". D-F5-13 says `source_exchange` must be the caller. Neither can be done for an `Internal` caller. Two installations of `exchange` on one node can list each other as friends.

*Failure case.* One owner runs two exchanges on one node, and each lists the other. If the implementer compares a DID, every `forward-want` and `forwarded-match` is refused. It is retried 5 times and then stops. Nothing tells the owner why. If the implementer treats `Internal` as a friend, any local service can put wants into `forwarded_wants` and matches into the notify queue, with any `source_exchange`.

*Fix.* Decide one rule and write it into D-F5-9. The simplest: the two methods refuse `Internal` with `not-a-friend`, and `set_settings` refuses a friend that is an exchange on this node, or the plan records that same-node friends are not supported in the EM doc and in the backlog. If same-node friends must work, the plan must say how the receiver learns which installation is calling. Add a test on both builds.

*Answer:* D-F5-9: both methods refuse `Internal` with `not-a-friend`. Forwarded wants between two exchanges on one node are not supported. `set_settings` cannot refuse such a friend, because a guest cannot see where an address runs, so the EM doc, the developer guide and a backlog row say it. A forwarded search between them works. Test T36, on both builds.

*Status:* Fixed (2b138656)

#### P2 — major — A friend can hide your exchange's own result on the client

*Where:* [D-F5-3](slice-f5-implementation-plan.md#L429), [S5](slice-f5-implementation-plan.md#L894). Criteria EM-33 and VX-33. Code: `dedupe_source` ([merge.rs:121](../../../../crates/roym_federated_query/src/merge.rs#L121)).

*Problem.* D-F5-3 says that two versions of one intent both stay, and the client chooses the newest. Across exchanges this is true. Inside the answer of one exchange it is not. `dedupe_source` keeps one row for each `intent_id` from one exchange. It keeps the row with the highest *claimed* `issued_at_secs`, before any signature is checked. With forwarding, the answer of one exchange holds the own copy and the friend copy of the same intent. The claimed time of the friend copy is not checked by anyone before this step.

*Failure case.* A friend returns a copy of an offering that your exchange also holds, with a larger `issued_at_secs` and an envelope that does not match. The client keeps the friend row and drops your exchange's row. Then verification refuses the friend row. The offering is gone, and it shows only as refused. Search is open, so a friend can read the own results of the exchange and build such copies.

*Fix.* In the client, key `dedupe_source` on `(intent_id, record_id)` for an exchange answer. `try_group` already tries the copies in turn and takes the first one that verifies. Add a test: the friend copy claims a newer time and fails, and the own copy still shows. T6 and T10 must include it.

*Answer:* D-F5-3 and S5, with a stronger rule than the proposed key. `record_id` is also only a claim, so a friend can copy it. The client now runs `dedupe_source` once for each origin inside an answer (the exchange itself, or one friend). The forwarding exchange had the same fault: it joined copies by record id alone. It now joins them only when the envelope and the claimed fields are equal too. Tests T6, T10 and T11.

*Status:* Fixed (2b138656)

#### P3 — major — The exchange's own hides do not cover friend results or friend matches

*Where:* [D-F5-3](slice-f5-implementation-plan.md#L429), [S4](slice-f5-implementation-plan.md#L854), [D-F5-12](slice-f5-implementation-plan.md#L711). Criterion EM-15 (EM doc). Code: `hide_cut` and `active_hide_for_intent` ([hide_ops.rs:64](../../../../crates/roym_exchange/src/app/hide_ops.rs#L64), [:346](../../../../crates/roym_exchange/src/app/hide_ops.rs#L346)).

*Problem.* The owner of an exchange hides one intent with `exchange.hide`. The EM doc says: a hidden intent is not listed. Today that covers every result the exchange can give. With forwarding, the same intent can come back from a friend. The plan adds friend results to the answer, and friend matches to the notify queue, and it does not check the hide list in either place. The plan checks hides only for the *want* (D-F5-14, T25). `intent_id` contains the issuer, so a hide names exactly one publisher's intent.

*Failure case.* A publisher publishes a scam offering to exchange A and to friend B. The owner of A hides it. A search at A still shows it, from B. A new want at A gets a match for it, and A notifies the wanter.

*Fix.* When forwarding, A drops every friend result whose `intent_id` has an active hide at A. A also drops a forwarded match for such an intent, in `forwarded-match` and again at send time in `recheck_row`. Add tests for both. Say in D-F5-3 that the hide list applies to the merged answer. An authority suspension or a publishing policy stays the friend's own business, as today.

*Answer:* D-F5-3, D-F5-12, S4 and S12: the hide list applies to friends' results, to a friend's match when it arrives, and again when it is sent. EM-15 is now in section 3.1. Tests T6, T22 and T25. Found on the way: `exchange.hide` needs a publication on this exchange, so an owner cannot hide an intent that only a friend holds. Section 8 adds a backlog row for it.

*Status:* Fixed (2b138656)

#### P4 — major — A stranger can choose the higher search limit and still make the exchange forward

*Where:* [D-F5-6](slice-f5-implementation-plan.md#L535), [S4](slice-f5-implementation-plan.md#L854). Criterion EM-37.

*Problem.* D-F5-6 calls a search "forwarded" when the last entry of `visited` is the caller's own DID. Such a search uses `min:fwd`, 60 a minute (3 600 an hour), and not the 600-an-hour slot. D-F5-6 says this gives a stranger nothing new, because "a forwarded search only reads the own index". That is not true. S4 step 2 decides forwarding from the caller, the cursor, `hops` and the friend list. It does not look at `visited` for the class. A stranger sends `hops: 1` and `visited: [own DID]`. The call counts as forwarded, and it forwards, because the caller itself is only removed from the friend list.

*Failure case.* One key sends such searches. It gets 6 times more searches than the hourly limit allows. 30 of them each minute can reach the friends, which is every step the exchange has (P10).

*Fix.* A call counts as forwarded only when `visited` ends with the caller **and** `hops` is 0 or absent. A real forwarding exchange sends `hops: 0` while `MAX_HOPS` is 1. With `hops` of 1 or more, the call uses the hour slot. Then the argument in D-F5-6 is true. Add this case to T13.

*Answer:* D-F5-6 and S3: a call counts as forwarded only when `hops` is 0 or absent too. Test T13 has the case.

*Status:* Fixed (2b138656)

#### P5 — major — A call that the host gives up on is not handled, and the plan's "30 days" is wrong

*Where:* [D-F5-10](slice-f5-implementation-plan.md#L597), [section 11](slice-f5-implementation-plan.md#L1323), [S10](slice-f5-implementation-plan.md#L1026). Criteria IM-12 and IM-13. Code: the queue attempt limit ([sandbox.rs:326](../../../../crates/core/src/config/sandbox.rs#L326)), `enqueue_tracked` ([router.rs:665](../../../../crates/router/src/proxy/router.rs#L665)), and the retry of `GivenUp` ([withdrawals.rs:168](../../../../crates/roym_exchange/src/app/drive/withdrawals.rs#L168)).

*Problem.* `exchange` has no mailbox. The host stops a queued call to such a node after 54 attempts, about 10 hours. The state is then `GivenUp`. `retry_until_secs` can only end it earlier. D-F5-10 handles only "a refused call". Section 11 says that a friend misses a want only when it is off for more than 30 days or until the want closes. That is not true. Also, a refusal can arrive in two ways: as `Rejected` in a later poll, or as an `Err` from `enqueue_tracked` at once, because the host tries the call right away. The plan names only the first.

*Failure case.* A friend is off overnight. The want, the withdrawal or the match is `GivenUp`. If the implementer handles only `Rejected`, the row stays "sent" and is never sent again. A closed want then stays open at the friend until its close time, and the friend keeps sending matches.

*Fix.* In D-F5-10, treat `GivenUp` like a refusal: a new idempotency key, a wait, at most 5 tries. Treat an `Err` from `enqueue_tracked` the same way. Correct section 11. One try ends after about 10 hours. Five tries with no wait end after about 2 days. Add the backlog row for the limit. Add a `GivenUp` case to T23.

*Answer:* Fixed in part, one claim not accepted. **Accepted:** `GivenUp`, an `Err` from `enqueue_tracked` and a missing status were not handled. D-F5-10 now has a table with every outcome, and T23 tests each line. **Not accepted:** "the host stops after 54 attempts, about 10 hours" and "`retry_until_secs` can only end it earlier". With `retry_until_secs` set, the host goes on past the attempt limit until that time ([outbox_forwarding.rs:253](../../../../crates/router/src/proxy/outbox_forwarding.rs#L253), test `retry_until_defers_past_the_budget_then_delivers` in [tracked_retry.rs:61](../../../../crates/router/src/proxy/tests/tracked_retry.rs#L61), and the text in [proxy.wit:236](../../../../crates/wit_interfaces/wit/proxy/proxy.wit#L236)). So a friend that is off overnight still gets the want, and no backlog row is needed. Section 11 is corrected for another reason: after 30 days the exchange starts a new try, so only the want's close time ends it.

*Status:* Fixed (2b138656); one claim Rejected: the code does the opposite, see the answer

#### P6 — major — One friend that is off can stop the feed reads and delay matching

*Where:* [D-F5-11](slice-f5-implementation-plan.md#L678), T23. Code: `DRIVE_WORK_MS` 3 000 ([status_cache.rs:31](../../../../crates/roym_exchange/src/app/status_cache.rs#L31)), `has_time_for_call` ([feed.rs:116](../../../../crates/roym_exchange/src/app/status_cache/feed.rs#L116)), probe budget 2 s ([proxy.rs:99](../../../../crates/router/src/proxy.rs#L99)).

*Problem.* The new step runs before the feed reads and the match and notify work. A first try to a node that is off can take 2 s. The feed starts a call only when 2 s are left. So after one such try, no feed read can start in that drive. "A row is tried once" is true for one row, not for one friend: 100 rows for an off friend give 100 drives with the same problem. `again` is true while rows wait, so the drives follow each other. D-F5-11 compares the worst case (3 s) with the 5 s of the wake. It does not compare it with the drive's own work budget, which is 3 s.

*Failure case.* A friend is off. The exchange has 200 match rows for it. For many minutes, each drive spends 2 s on that friend. The feed does not run, so membership status and revocations are not refreshed. Matches and notifications for other people also wait.

*Fix.* Hold the friend, not only the row: after a slow or failed try, set `not_before_secs` on all waiting rows of that friend (for example 10 minutes). Also start a send only if `DEFAULT_SOURCE_TIMEOUT_MS` is still left after it, or move the step after the feed and the work queues. Test: an off friend with many rows does not stop a feed read or a notification.

*Answer:* D-F5-11: the step is now the last one of the drive, and a slow or failed first try holds the **friend** for 10 minutes, in one row. The other proposed fix (start a send only if 2 s are left after it) cannot work: a 2 s try plus 2 s is more than the 3 s of the drive. Test T23 has an off friend with 200 rows.

*Status:* Fixed (2b138656)

#### P7 — major — One friend can fill `friend_sends`, and then own forwards and withdrawals are lost

*Where:* [D-F5-10](slice-f5-implementation-plan.md#L597), [S11](slice-f5-implementation-plan.md#L1051). Criteria IM-12 and IM-13.

*Problem.* One table holds want rows, withdrawal rows and match rows, with one cap of 5 000. Finished rows stay until the want closes, at most 30 days. S11 writes up to 50 match rows for one forwarded want. So 100 forwarded wants from one friend can fill the whole table. When it is full, "a row is not written". That also drops the exchange's own want rows and withdrawal rows.

*Failure case.* Friend A forwards 100 wants to exchange B, and B has many offerings. B's table is full. A wanter at B publishes a want. It is not sent to B's friends. Or the wanter closes it, and no friend is told. Only a counter rises.

*Fix.* Use separate caps: one for match rows **per friend** (for example 1 000), and a reserved part for want and withdrawal rows. A withdrawal row must never be dropped by the cap. Count a finished match row apart, or keep only its key. Add the cap cases to T23.

*Answer:* D-F5-10: a cap for each friend and each kind of row, with finished match rows counted apart. There is now one want row for each friend and want. A withdrawal changes that row, so it needs no new row and no cap can drop it. Test T23.

*Status:* Fixed (2b138656)

#### P8 — minor — The client does not limit what another exchange sends

*Where:* [D-F5-3](slice-f5-implementation-plan.md#L429), [S5](slice-f5-implementation-plan.md#L894), [S13](slice-f5-implementation-plan.md#L1085).

*Problem.* The friend check of D-F5-5 runs in the forwarding exchange. The client trusts the forwarding exchange. An exchange can send many `parts`, repeated names in `sources`, long labels, or more than 4 friends. Only the 800 KiB answer limit bounds them. S13 also calls `exchange.probe-info` for each listed exchange and shows the friend names by itself.

*Failure case.* A bad exchange sends thousands of names and parts. The check "each name is the exchange or one of its parts" then runs in quadratic time, or makes thousands of source entries. The whole `find` fails, so the results of the good exchanges are lost too.

*Fix.* The client refuses the answer as `unreadable` when it has more than 4 parts, a repeated or non-`did:key` part, a part that is the answering exchange, or more than 5 names on one result. `probe-info` readers keep at most 4 friends and cut a label at 64 bytes. Use the same check as the forwarder.

*Answer:* D-F5-3 and S5 give the limits. `exchange.probe-info` cleans its friend list with the same function. Test T10.

*Status:* Fixed (2b138656)

#### P9 — minor — The `find` answer loses the friend list

*Where:* [S5](slice-f5-implementation-plan.md#L894), [S7](slice-f5-implementation-plan.md#L947). Criterion EM-36.

*Problem.* S5 puts friend, outcome, count and `next_cursor` into `Page` and `SourceReport`. It does not carry the `friends` list (address and label) of the answer. S7 takes the names of "Found at B, through A" from that list. With `hops: 0` or `max_hops: 0` there are no parts at all, so the Hub cannot offer a direct search of a friend. EM-36 says the client can search a friend directly.

*Fix.* Carry `friends` in `SourceReport` and in the `find` output. Show **Search this friend** for them also when no part exists. Update the golden files.

*Answer:* S5 and S7: `SourceReport` and the `find` output carry `friends`, also when there is no part. Test T9.

*Status:* Fixed (2b138656)

#### P10 — minor — The limit for one caller equals the capacity of the whole exchange

*Where:* [D-F5-1](slice-f5-implementation-plan.md#L383), [D-F5-7](slice-f5-implementation-plan.md#L555). Criterion EM-37.

*Problem.* `FORWARD_PER_CALLER_MINUTE` is 30. The gap is one forwarded search in each 2 s, so the exchange can do 30 a minute in total. One caller can use every step. Then everyone else gets their friends as `rate-limited`.

*Fix.* Lower the limit for one caller, for example to 10 a minute, and write why in D-F5-1.

*Answer:* D-F5-1: 10 a minute for one caller, with the reason. Section 2.3 lists it as a deviation. Test T13.

*Status:* Fixed (2b138656)

#### P11 — minor — EM-37 has no matching test, and its text still says "each second"

*Where:* [T15](slice-f5-implementation-plan.md#L1137), [S14](slice-f5-implementation-plan.md#L1101). EM doc, row EM-37 and the **Limits** paragraph.

*Problem.* EM-37 asks: a test sends a burst of verified searches from many keys and checks that the drive still gets a `call-all` slot. No test in section 7.1 does this. T15 only checks the gap. Also the row and the **Limits** paragraph still say "one forwarded search each second" and "waits less than 1 s". D-EM-31 changed it to 2 s. The plan says not to write the decision again, so no step corrects the criterion.

*Fix.* Add the burst test (a node with a real `call-all` limit, so parity or substrate). In S14, change the EM-37 row and the paragraph to "each 2 seconds", as the earlier slices changed rows in place.

*Answer:* New test T35 (S6), on the WASM engine with the real `call-all` limit. S14 names every text of the EM doc to correct: EM-37, "Limits", "First values" and "Security notes".

*Status:* Fixed (2b138656)

#### P12 — minor — Removing a friend does not stop sends to it

*Where:* [D-F5-10](slice-f5-implementation-plan.md#L597), [S11](slice-f5-implementation-plan.md#L1051).

*Problem.* Nothing checks the friend list at send time. Waiting want rows are still sent to a removed friend. A friend that removed the home exchange still keeps its stored wants and sends new matches to it, because S11 checks only the want and the offering. Both exchanges are public, so the harm is small. But the owner asked to stop.

*Fix.* Before a `want` or `match` row is sent, check that the other exchange is still on the list, and delete the row if not. Do not check it for withdrawals. At the friend, also prune the stored wants of a forwarder that is no longer listed. Add a test.

*Answer:* D-F5-10, S9, S10 and S11: the friend list is checked before each send, except for a withdrawal. Saving settings without a friend deletes the wants stored for it. Tests T23 and T37.

*Status:* Fixed (2b138656)

#### P13 — minor — Removing the "notify me" tick does not stop the friends

*Where:* [section 2.1, Q2](slice-f5-implementation-plan.md#L151), [D-F5-12](slice-f5-implementation-plan.md#L711).

*Problem.* A new version of a want without an `inbox_address` is not forwarded (Q2 (a)). The friend keeps the old version and keeps matching it until the close time. D-F5-12 does not list a check that the current want still has an `inbox_address`.

*Fix.* Send each new version to the friends that already have the want, also when it has no `inbox_address`. A friend treats such a version as a stop: it removes the jobs and matches, as for a withdrawn version. D-F5-12 refuses a match when the current want has no `inbox_address`. Add a test.

*Answer:* D-F5-8, D-F5-10 and D-F5-12: a version without an `inbox_address` goes as `paused` to the friends that have the want, and the home exchange refuses a match for it. Tests T18, T19 and T22.

*Status:* Fixed (2b138656)

#### P14 — minor — Forwarded want jobs share the job cap and the two jobs per drive

*Where:* [S9](slice-f5-implementation-plan.md#L989). Code: `MATCH_JOBS_CAP` 5 000 and `MAX_JOBS_PER_DRIVE` 2 ([matching_jobs.rs:34](../../../../crates/roym_exchange/src/app/matching_jobs.rs#L34)).

*Problem.* Forwarded jobs go into the same queue, first in first out, with a cap that removes the oldest. Four friends can send 1 000 wants each. Own jobs then wait behind them, or the oldest are removed.

*Fix.* Run own jobs before forwarded jobs, or give forwarded jobs their own cap. Test: many forwarded wants do not delay the own offering job.

*Answer:* S9: own jobs run first, and the cap counts own jobs only. Forwarded jobs are bounded by the 1 000 stored wants for each friend. Test T37.

*Status:* Fixed (2b138656)

#### P15 — minor — A friend part: what a too-large result does is not defined

*Where:* [D-F5-5](slice-f5-implementation-plan.md#L512). Code: `fill_exchange_page` ([page.rs:91](../../../../crates/roym_core/src/browse/page.rs#L91)).

*Problem.* "A result that alone is over the cap is left out." Today the loop stops at the first result that does not fit, and sets the cursor to the last one sent. With `keep_first: false` and a large first result, the natural change stops at index 0 with no cursor. Then the friend's whole part is empty and has no next page. A result can be large because its membership evidence counts against the cap. Also, the friend's answer holds `facets`, `truncated` and `skipped_currency`. The forwarder does not send them on, but they use the 96 KiB and the friend's time.

*Fix.* Say that the friend skips such a result and continues, and that the cursor moves past it. A forwarded search does not read facets or count other currencies. Add a test with one large result between two small ones.

*Answer:* D-F5-5: a result that does not fit on an empty page is skipped, and the cursor moves past it. A forwarded search reads no facets and counts no other currency. Test T7.

*Status:* Fixed (2b138656)

#### P16 — minor — A parity test cannot prove that the friend's DID equals the call target

*Where:* [S0](slice-f5-implementation-plan.md#L784), step 4. Code: the parity proxies set the caller by hand (`test_proxies.rs`).

*Problem.* S0.4 says S9's first parity test proves that the friend sees the same DID as the routing id it calls. The parity harness writes that DID itself, so the test only proves what the harness wrote.

*Fix.* Use T33 (two nodes, real router) as the proof. F4's `roym_match_notify_e2e` shows the same fact for the inbox, so S0.4 can name it too.

*Answer:* S0 step 4: T32 and T33 (two nodes, real router) are the proof, and F4's `roym_match_notify_e2e` is named.

*Status:* Fixed (2b138656)

## Plan review round 2 — Claude Sonnet 5.6 (Claude Code), 2026-12-24

Plan reviewed: [slice-f5-implementation-plan.md](slice-f5-implementation-plan.md) after `2b138656` (1 247 lines). The branch still adds only planning docs to `main`, so the code facts are checked against the code of `main`. I checked each fix against the plan text, and against the code where the fix depends on it. I also read the whole plan again.

**Summary:** 0 blockers, 1 major (P17), 5 minor (P18 to P22). All 6 fixed in `bdf97416` by Claude Opus 5.6 (Claude Code), 2026-12-24, with an *Answer* at each finding. Round 3 checked these fixes: all 6 hold. All 16 round 1 fixes hold. The rejected claim in P5 is correct: my claim was wrong.

### The round 1 fixes, one by one

| Id | Result |
| --- | --- |
| P1 | Holds. D-F5-9, S9 and T36 refuse `Internal`. A same-node refusal still reaches the sender as an error, because `handle_wire_invoke` chooses by method name, not by caller. |
| P2 | Holds. `dedupe_source` runs once for each origin, and `try_group` takes the first copy that verifies. So the own copy shows. My round 1 key was not enough, because a friend can copy a record id. Two side effects are P20 and P21. |
| P3 | Holds. The hide list applies to the merged answer, to a match when it arrives and when it is sent. `exchange.hide` does need a publication ([hide_ops.rs:189](../../../../crates/roym_exchange/src/app/hide_ops.rs#L189)), so the new backlog row is right. |
| P4 | Holds. The higher limit needs `hops` 0 or absent, so such a call never starts a forward. |
| P5 | Holds, and the rejection is right. With `retry_until_secs` the host does not stop at the attempt limit ([outbox_forwarding.rs:252](../../../../crates/router/src/proxy/outbox_forwarding.rs#L252)). The new table covers the other results. P19 names the gaps that are left. |
| P6 | Holds for the drive. The step is the last one. My other proposal could not work, because 2 s plus 2 s is more than 3 s. The plan's sentence about the cost of a friend that is off is not true for the whole node (P17). |
| P7 | Holds. Each cap is for one friend and one kind of row, and a withdrawal changes a row that already exists. P18 is about removing old rows. |
| P8 | Holds. P22 is about how the label is cut. |
| P9 | Holds. |
| P10 | Holds: 10 a minute for one caller. |
| P11 | Holds. T35 is new, and S14 names the old texts. With one start in each 2 s step and a wait of at most 1.75 s, at most 2 batches can wait at the same time. |
| P12 | Holds. |
| P13 | Holds. A `paused` version also needs a new call key (P19). |
| P14 | Holds. The job run reads all due jobs before it sorts them ([matching_jobs.rs:293](../../../../crates/roym_exchange/src/app/matching_jobs.rs#L293)), so "own jobs first" works. |
| P15 | Holds. |
| P16 | Holds. |

The new stop for the Hub Matches chunk is in section 7.4. The four owner answers did not change.

### Findings

#### P17 — major — Calls to a friend that is off collect in the host's queue

*Where:* [D-F5-10](slice-f5-implementation-plan.md#L597), [D-F5-11](slice-f5-implementation-plan.md#L678), [T23](slice-f5-implementation-plan.md#L1145). Code: the queue loop ([outbox_forwarding.rs:72](../../../../crates/router/src/proxy/outbox_forwarding.rs#L72), [:109](../../../../crates/router/src/proxy/outbox_forwarding.rs#L109)), 16 calls in a turn ([proxy_outbox.rs:69](../../../../crates/router/src/proxy_outbox.rs#L69)), the longest wait of 900 s ([sandbox.rs:329](../../../../crates/core/src/config/sandbox.rs#L329)), the limit of 10 000 ([types.rs:92](../../../../crates/async_queue/src/queue/types.rs#L92), [proxy_outbox.rs:307](../../../../crates/router/src/proxy_outbox.rs#L307)).

*Problem.* D-F5-11 says that a friend that is off costs at most one slow try in 10 minutes. This is true for the drive only. Each such try leaves one call in the host's queue. The host then tries that call again, at least every 15 minutes, until the want closes (at most 30 days). So the waiting calls add up: 144 a day for one friend, up to about 2 000 (1 000 want rows and 1 000 match rows). One loop sends the queued calls of **all services on the node**. It takes up to 16 calls of one service in a turn, and sends them one after another. A try to a node that does not answer can take more than 5 s ([router.rs:618](../../../../crates/router/src/proxy/router.rs#L618)). One service can have at most 10 000 waiting calls. `exchange` uses the same queue for its notifications (up to 5 000) and its withdrawals.

*Failure case.* One friend is off for one day, and 144 of its calls wait. At 5 s for a try, they need 720 s of work in each 900 s. Queued calls of every service on the node then wait much longer, notifications too. With 4 friends off for two weeks, about 8 000 calls wait. `exchange` is then near its limit, and new calls can be refused.

*Fix.* Keep at most one waiting call for each friend in the host's queue. Store its key in the `friend-hold` row. While its status is `Pending` or `Deposited`, send nothing more to this friend. When it ends, send the next one. This takes the place of the 10 minute timer, or stands next to it. When the friend returns, the host delivers the waiting call within 15 minutes, and the drive then sends the rest. In T23: after many drives, with a friend that is off and 200 rows, the host's queue holds one call for that friend. F4's notifications have the same property with a smaller bound (20 a day for one receiver, 7 days), so add a backlog row for the host's loop.

*Answer:* D-F5-10 and D-F5-11: at most one open call for each friend. Its key is in the row `friend-call:<address>`, which takes the place of the 10 minute timer. The row is stored before the call, so a drive that stops in between loses nothing. Test T23 has an off friend with 200 rows and one call in the host's queue. No new backlog row: the backlog already has "One unreachable peer slows the whole outbox tick". Section 8 adds the notifications of `exchange` to it.

*Status:* Fixed (bdf97416)

#### P18 — minor — No step removes old `friend_sends` rows

*Where:* [D-F5-10](slice-f5-implementation-plan.md#L597), [S10](slice-f5-implementation-plan.md#L1026), [T23](slice-f5-implementation-plan.md#L1145).

*Problem.* Each row has `keep_until_secs`, and "the row stays until the want closes". No step says who removes it after that. S9 removes old `forwarded_wants` rows only. T23 does not test it.

*Failure case.* If nothing removes them, the want rows of one friend reach the cap of 1 000 after 1 000 wants. From then on, no new want goes to that friend. Only `forwards_cut` rises.

*Fix.* The step removes rows past `keep_until_secs`, in every state, at most 100 in one run. Say what `keep_until_secs` is for each kind of row. Add the case to T23.

*Answer:* D-F5-10, "Old rows", and S10: the drive deletes rows past `keep_until_secs` in every state, at most 100 in one run. For a want row that is the want's close time, and for a match row the close time of the forwarded want. Test T23.

*Status:* Fixed (bdf97416)

#### P19 — minor — The call key after a new version, and the state `Deposited`

*Where:* [D-F5-10](slice-f5-implementation-plan.md#L597). Code: the receiver's memory of calls ([dedup.rs:248](../../../../crates/async_queue/src/dedup.rs#L248)), `withdrawal_key` ([withdrawals.rs:242](../../../../crates/roym_exchange/src/app/drive/withdrawals.rs#L242)), `Deposited` ([withdrawals.rs:163](../../../../crates/roym_exchange/src/app/drive/withdrawals.rs#L163)).

*Problem.* (1) The receiver remembers its answer by sender and key only. It does not compare the content. D-F5-10 says that a failed try gets a new key. It does not say how a key is built, or that a new version gets a new key. The row key `want|<friend>|<intent_id>` is the same for every version. (2) The plan does not say what a new version does to `state` and `tries`. (3) The table has no line for the status `Deposited`. The Roym `exchange` has no mailbox, but the code must still choose what to do.

*Failure case.* The implementer builds the call key from the row key and the try number. The friend already answered that key for the first version. So a `paused` or `withdrawn` version gets the old answer: the sender reads `done`, and the friend never sees the change. Also: a row stopped after 5 tries, because the friend had not added this exchange yet. A later version of the want is then never sent.

*Fix.* The call key is a digest of the friend, the record id, what is sent and the try number, like `withdrawal_key`. A new version, or a new thing to send, sets `state` to `waiting` and sets `tries` and `not_before_secs` to 0, also for a `stopped` or `done` row. Treat `Deposited` like `Pending`. Add these cases to T23.

*Answer:* D-F5-10: the call key is a digest of the friend, the kind of row, the record ids, what is sent and the try number. A new version sets the row back to `waiting` with 0 tries, also from `done` or `stopped`. `Deposited` is handled like `Pending`. The result of an older call does not change a row that has a newer version. Test T23.

*Status:* Fixed (bdf97416)

#### P20 — minor — Bad copies from friends use the shared check budget

*Where:* [D-F5-3](slice-f5-implementation-plan.md#L429), [T11](slice-f5-implementation-plan.md#L1133). Code: at most 70 checks ([verify.rs:28](../../../../crates/roym_federated_query/src/verify.rs#L28)), the loop ends there ([verify.rs:69](../../../../crates/roym_federated_query/src/verify.rs#L69)), the order of copies ([merge.rs:203](../../../../crates/roym_federated_query/src/merge.rs#L203)).

*Problem.* One `find` checks at most 70 envelopes. The copies of one intent are checked in the order of their **claimed** time, newest first. So a friend's bad copy with a false, newer time is checked before the good copy. Each bad copy uses one of the 70 checks. A friend can learn the own results, because search is open. A source that the person added could already do this. With forwarding, a node that the person never chose can do it too.

*Failure case.* The person's exchange has 50 good results. Four friends send bad copies of 10 different results each. 40 results now need 2 checks each. The 70 checks end after 35 results, so 15 good results are not shown. T11 passes, because it only counts the checks.

*Fix.* After 20 failed checks of copies that came through a friend, skip every other copy that came through a friend. At least 50 checks then stay for good results. T11 also checks that all 50 own results still show.

*Answer:* D-F5-3, "The check budget": the limit of 20 failed friend copies, as proposed. Two additions. After 5 failed copies from one friend part, only that part is skipped, so one bad friend does not hide the good ones. A friend copy with another envelope is not checked when the group already has a verified copy. Without this, a friend could use up the budget with real but older versions, which do not fail. Test T11 checks that all 50 own results show.

*Status:* Fixed (bdf97416)

#### P21 — minor — A refused friend copy: whose name and whose count

*Where:* [S5](slice-f5-implementation-plan.md#L894), [T10](slice-f5-implementation-plan.md#L1132). Code: `verify_outcomes` ([verify.rs:74](../../../../crates/roym_federated_query/src/verify.rs#L74)).

*Problem.* Today a refused copy is listed under the exchange that answered, and counted in its `refused` number. The plan says that a result belongs to its origin. It does not say what a refused copy shows.

*Failure case.* A friend sends one bad copy. The person's screen says that their own exchange sent a result that failed the check.

*Fix.* A refused copy names its origin in `sources`. It counts in the report of that friend, not in the `refused` number of the exchange that answered. Add it to T10.

*Answer:* D-F5-3, "A refused copy", and S5: it names the friend, and counts in that friend's part. Test T10.

*Status:* Fixed (bdf97416)

#### P22 — minor — A label cut at 64 bytes must end on a full character

*Where:* [D-F5-3](slice-f5-implementation-plan.md#L429), "Limits the client checks". Code: `truncate_utf8` ([method.rs:310](../../../../crates/roym_core/src/method.rs#L310)).

*Problem.* The client "cuts a label to 64 bytes". In Rust, a cut in the middle of a character panics and stops the guest. A Hindi letter uses 3 bytes.

*Failure case.* A bad exchange sends a long Hindi label. The cut stops the `find`, so the results of all exchanges are lost. P8 was written to prevent exactly this.

*Fix.* Cut at the last full character at or before 64 bytes, as `truncate_utf8` does. T10 uses a long Hindi label.

*Answer:* D-F5-3: the cut uses `truncate_utf8`. Test T10 has a long Hindi label.

*Status:* Fixed (bdf97416)

## Plan review round 3 — Claude Sonnet 5.6 (Claude Code), 2026-12-24

Plan reviewed: [slice-f5-implementation-plan.md](slice-f5-implementation-plan.md) after `bdf97416` (1 313 lines). The code facts are checked against the code of `main`. I checked each round 2 fix, and then I looked for new problems in the text that changed.

**Summary:** 0 blockers, 0 major, 3 minor (P23 to P25). All 3 fixed in `8701cc78` by Claude Opus 5.6 (Claude Code), 2026-12-24, with an *Answer* at each finding. Round 4 checked these fixes: all 3 hold. All 6 round 2 fixes hold. No item stops the implementation. Each new item is a small change to the plan.

### The round 2 fixes, one by one

| Id | Result |
| --- | --- |
| P17 | Holds. There is one open call for each friend. The table covers every result of that call, and rows that change while it is open. No new backlog row is needed: the row "One unreachable peer slows the whole outbox tick" already covers the host's loop. P25 is one small gap. |
| P18 | Holds. Each kind of row has a `keep_until_secs`, and the drive deletes at most 100 old rows in one run. T23 covers it. |
| P19 | Holds. The key covers the record ids, what is sent and the try number. A new version sets the row back to `waiting`. |
| P20 | Holds for the copies that it names. A false time always fails the check, because `claims_match` compares the time too ([verify.rs:284](../../../../crates/roym_federated_query/src/verify.rs#L284)). So it counts in the new limits. P23 is another kind of copy. P24 is about what the Hub shows. |
| P21 | Holds. |
| P22 | Holds. `truncate_utf8` is private, but `method/exchange/friends.rs` is inside the `method` module, so it can call it. |

The owner questions did not change. All four are answered and confirmed, and my view is the same: I agree with Q1 (b), Q2 (a), Q3 (a) and Q4 (a).

### Findings

#### P23 — minor — A friend can make a second copy of an offering that also passes the check

*Where:* [D-F5-3](slice-f5-implementation-plan.md#L429), "The check budget", [S5](slice-f5-implementation-plan.md#L894), [T11](slice-f5-implementation-plan.md#L1133). Code: the signature and the record id are computed from the parsed envelope ([envelope.rs:189](../../../../crates/signed_record/src/envelope.rs#L189), [:198](../../../../crates/signed_record/src/envelope.rs#L198)), and unknown fields are not refused. The order of copies ([merge.rs:203](../../../../crates/roym_federated_query/src/merge.rs#L203)). `try_group` checks a copy with another envelope text ([verify.rs:235](../../../../crates/roym_federated_query/src/verify.rs#L235)).

*Problem.* A friend can take a real envelope and add one space, or one unknown field. The copy still passes, with the same record id and time. I ran this with a temporary test in `syneroym-signed-record`, which passed and which I then removed. The forwarding exchange keeps the copy as a separate result, because the text differs. The new limits count only failed checks, so they do not see it.

S5 has the rule that stops this: "an own copy goes before a copy through a friend". Then the friend's copy comes second and is skipped. But the plan gives the rule for the first name in `sources` (point 2.2-10). It does not say the order in which copies are **tried**, and no test has such a copy.

*Failure case.* The code keeps today's try order (time, record id, address), and only moves the own exchange to the front of `sources` afterwards. T10 and T11 still pass. Then a friend whose address sorts first is checked first, and its text is the one that is kept. Four friends can each do this for 10 different own results. These 40 results then cost 2 checks each, and only 35 of 50 own results show.

*Fix.* In S5, write the try order as sort keys: the newest claimed time, then a copy that is not through a friend, then merge order. Add to T11: four friends, with addresses that sort first, send own results with one added field. All 50 own results show, and each keeps the own envelope.

*Answer:* D-F5-3 has the try order as three sort keys: newest claimed time, then a copy that is not through a friend, then merge order. S5 says that this replaces the sort in `build_order`. S5 also gives `sources` its own order, made after the check: a source that is not through a friend goes first. With one order for both, a friend with a real newer version would become `sources[0]`, against point 2.2-10. Test T11 has the four friends with one added field, and the friend with a newer version.

*Status:* Fixed (8701cc78)

#### P24 — minor — The Hub does not show a friend part that is `truncated`

*Where:* [D-F5-3](slice-f5-implementation-plan.md#L429), [S7](slice-f5-implementation-plan.md#L947), [T28](slice-f5-implementation-plan.md#L1150). Code: how one source line is shown today ([exchanges.ts:491](../../../../crates/roym_web/ui/src/screens/exchanges.ts#L491)).

*Problem.* D-F5-3 says that a part with a skipped copy is `truncated`, "so the Hub offers **Search this friend**". But S7 gives the line and the button only for a friend "that did not answer `ok`". A truncated part did answer `ok`. Also, the third rule of the check budget skips a friend's older version. That is normal, because a friend can be behind. It is not a reason to mark the part.

*Failure case.* The limit of 5 skips the rest of a friend's part. The own results do not fill the page. The person sees no line and no button, so they do not know that there is more.

*Fix.* In S7 and T28, show the line and the button also for a part that is `truncated`, with words that say there is more, not that the friend failed. In D-F5-3, only the two limits (5 and 20) mark a part.

*Answer:* D-F5-3: only the two limits (5 and 20) mark a part as `truncated`. S7: the line and the button are also there for a `truncated` part, with words that say there is more, and `roymctl` prints the same. Tests T11 and T28.

*Status:* Fixed (8701cc78)

#### P25 — minor — A resend after a stopped drive can leave a withdrawn want at a friend

*Where:* [D-F5-10](slice-f5-implementation-plan.md#L597), the row "no status" and the text below the table.

*Problem.* The step stores the open-call row first, and then the row as `sent`. A drive can stop between the two writes. The row is then still `waiting`, and maybe without `sent_before`. The table says to send again with the same key. It does not say that the resend marks the row. The text below says that a result changes the row only when it is `sent`.

*Failure case.* The resend goes to a friend that is off, so the call stays open for days. The owner withdraws the want. The row has no `sent_before`, so it is deleted. The friend comes back, gets the old `active` version, and keeps the want until it closes.

*Fix.* For "no status", send again only when the row is `sent`. For any other row, delete only the open-call row. The row then goes out in the normal way. Add this case to T23.

*Answer:* D-F5-10: "no status" now has two lines in the table. The call is sent again only when the row is `sent` with this key. For any other row, only the open-call row is deleted. The text also says that `sent` and `sent_before` are stored in one write, before the call. Test T23.

*Status:* Fixed (8701cc78)

## Plan review round 4 — Claude Sonnet 5.6 (Claude Code), 2026-12-24

Plan reviewed: [slice-f5-implementation-plan.md](slice-f5-implementation-plan.md) after `8701cc78` (1 333 lines). This round checks only the three round 3 fixes and the text that they changed.

**Summary:** 0 open. All three fixes hold. No new item. The plan review is closed, and the implementation can start.

### The round 3 fixes, one by one

| Id | Result |
| --- | --- |
| P23 | Holds. The try order has the three sort keys, so the own copy is checked first. A friend's second copy is then skipped by the third rule of the check budget. T11 has the case with one added field. |
| P24 | Holds. Only the limits of 5 and 20 mark a part, and the Hub and `roymctl` show a line for it. |
| P25 | Holds. A row is stored as `sent` before the call, and a resend happens only for such a row. T23 has both places where a drive can stop. |

### Two notes, not findings

- [S5](slice-f5-implementation-plan.md#L917) says that the two orders differ only when a friend has a newer version. They also differ when two of the person's own exchanges hold different versions. The rule itself is complete. The Hub uses the first source for a label, for `home_exchange` and for `found_at`, and it loads the envelope by record id ([want_hit.ts:91](../../../../crates/roym_web/ui/src/exchanges/want_hit.ts#L91)). So nothing breaks.
- A friend with more than 10 matches and no skipped copy gets no line, unless own results fill the page. The person sees 10 of them. `find` has no next page for any exchange today, and the backlog already records that ("A find across exchanges has no facets, no sort across sources and no next page"). So this is not an item. If the owner wants a "more results" line, the part's `next_cursor` is enough to draw it.

## Code review round 1 — Claude Opus 5.6 (Claude Code), 2026-12-25

Branch reviewed: `feat/m08f-f5-friend-exchanges-close-out` at `4bc07104` (PR [#458](https://github.com/syneroym/syneroym/pull/458)). Diff reviewed: `git diff origin/main...HEAD` (144 files, base `2349d83e`). This is the first code review round. The review request names DeepSeek v4.1 Flash as the author of the code. The commits and the status row name Claude Sonnet 5.6 (Claude Code). This round did not change that column.

**CI proof on `4bc07104`: the full suite passes.** `Test 1/6` to `Test 6/6`, `Playwright E2E`, `Lints, licenses & checks` and `Check CLA Agreement` pass. `Benchmarks` and `Code Coverage` are skipped.

**Local proofs run in this round.** No full suite and no `mise run verify` was run.

- `cargo nextest run -p syneroym-roym-exchange -p syneroym-roym-core -p syneroym-roym-federated-query`: 1,247 passed.
- `cargo xtask check-change-docs`, `check-file-lengths`, `check-lint-suppressions` and `check-module-layout` pass.
- Temporary unit tests for R1, and a temporary parity test for R2 on a release WASM build of this sha. All were removed.
- The other counts in `status.md` (2,157 Rust tests, 1,168 Hub tests, the e2e and demo runs) were not repeated here.

**Summary:** 0 blockers, 2 major, 12 minor (R1 to R14). 14 open.

### What was checked and found correct

- **Who may call.** `exchange.forward-want` and `exchange.forwarded-match` refuse a same-node caller and any caller that is not a listed friend. The refusals reach the sender as errors on both builds. An anonymous search, a search with a cursor, and a search with `hops` 0 are never passed on. A friend that the search already visited, the caller, and the exchange itself are left out.
- **Search limits (D-F5-3 to D-F5-8).** The page limits (352 KiB and 96 KiB), the lowered `budget_ms`, the one start in each 2 seconds, the minute counters and `max_hops` match the plan. The merge rule needs all five fields to be equal. The forwarding exchange writes `sources` from the address it called, not from the answer.
- **The client (D-F5-15).** It limits the parts and the names in an answer. It checks at most 5 failed copies for one friend, 20 in all, and 70 envelopes. Evidence from one friend never labels a result of another friend.
- **Sending (D-F5-10, D-F5-11).** A friend has one open call. The row is stored as `sent` before the call. A withdrawal goes before other rows, and also to a friend that was removed. Own jobs run before friends' jobs. R3 to R5 are the exceptions.
- **A friend's match (D-F5-12, D-F5-13).** The envelope, the kind, the issuer, the match rule and the members-only rule are checked again before the row is queued, and at send time. R1 is the exception.
- **Moved code.** The split of `notify_queue` and the move of the hit card change no behaviour. `wire_rpc_error` is one shared helper.
- **Hub and `roymctl`.** Each writer of the settings keeps `friends` and `max_hops`. All new strings are in English and Hindi.
- **Docs.** The wire changes are in the plan or in `## Deviations` of the correct change doc. D-EM-31, D-EM-32 and the IM-12 rows agree with the owner's four answers. The backlog rows of plan section 8 exist, and no open row still targets M08F. The two exceeded limits are recorded with the owner's agreement.

### Findings

#### R1 — major — With a `members` policy, the owner's hide does not work for friends

*Where:* [status_cache.rs:257-292](../../../../crates/roym_exchange/src/app/status_cache.rs#L257), called at [friend_sends.rs:384-404](../../../../crates/roym_exchange/src/app/drive/friend_sends.rs#L384), [friends/matches.rs:79-115](../../../../crates/roym_exchange/src/app/friends/matches.rs#L79) and [recheck.rs:67-90](../../../../crates/roym_exchange/src/app/drive/notify_queue/recheck.rs#L67)

*Problem.* A hide sets the listed window of the index row to `(0, 0)`. `listed` tests that window only when the policy mode is `open`. In `members` mode it looks only at the membership rows, and a hide does not change those. The doc comment says why this was safe: the host filter "has already removed rows outside their listed window". The new callers read rows with `rows_for_intent`, which has no such filter. All hide tests of this slice use an `open` policy.

*Failure case (proven with temporary unit tests).* The owner hides an intent of a member in good standing.

| After the hide | `open` policy | `members` policy |
| --- | --- | --- |
| A hidden want that waits for two friends | 0 calls | sent to both friends |
| A friend sends a match for a hidden want | `want-unknown` | accepted, and the person is notified |
| A hidden offering that waits as a match for a friend | dropped | sent to the friend |

This breaks D-F5-14, D-F5-12 and EM-15. `members` is the default mode in the Hub, so this is the usual case. The same guard is used by the send-time recheck and the match jobs ([want.rs:107](../../../../crates/roym_exchange/src/app/matching_jobs/want.rs#L107), [offering.rs:133](../../../../crates/roym_exchange/src/app/matching_jobs/offering.rs#L133)). Those came with F4, so own notifications probably have the same fault. That part was read, not tested.

*Fix.* In `listed`, return `false` first when `now` is outside the window, for both modes. Then do the membership check. Correct the doc comment. Run each hide test of `friends/tests/matches.rs` in both modes, and add the two send cases of the table. Add one own-match case.

*Status:* Fixed (0d2e8a57) — proof: reverting the listed-window check first made 4 hide tests fail in members mode.

#### R2 — major — Friends' signed offerings stay in the notification queue, and the whole queue is read into guest memory

*Where:* [notify_queue.rs:75-78](../../../../crates/roym_exchange/src/app/drive/notify_queue.rs#L75), [notify_queue.rs:298](../../../../crates/roym_exchange/src/app/drive/notify_queue.rs#L298), [caps.rs:30-47](../../../../crates/roym_exchange/src/app/drive/notify_queue/caps.rs#L30), called at [friends/matches.rs:211](../../../../crates/roym_exchange/src/app/friends/matches.rs#L211) and [work_queues.rs:46](../../../../crates/roym_exchange/src/app/drive/work_queues.rs#L46)

*Problem.* A row for a friend's match holds the signed offering, up to about 48 KB. The row keeps it after the notification is sent, for up to 30 days. `QueueCaps::load` reads and decodes every row only to count them. The queue may hold 5,000 pending and 50,000 finished rows. This load now also runs on each `exchange.forwarded-match` call. Before this slice the rows were small. A guest has 256 MB by default.

*Failure case (measured on the release WASM guest; the host was a debug build, so the times on a real node are shorter).* All rows are finished.

| Finished rows | Envelope in each | One `forwarded-match` call | One drive with no new job |
| --- | --- | --- | --- |
| 25,000 | none (as before F5) | 0.6 s | 0.6 s |
| 3,500 | 45 KB | 2.6 s | 4.1 s |
| 6,000 | 45 KB | fails: `Wasm execution exceeded memory limit` | 6.7 s, no work done |

A friend may send 50 matches for one want. So four friends fill 6,000 rows with 30 wants, and one friend with 120 wants. The size comes from sellers on the friend's exchange, whom this owner does not choose. It needs large offerings: with 4 KB in each, 25,000 rows still fit in memory. A drive with a due job runs the same load, so it should fail in the same way (read, not tested). Then **all** notifications of the exchange stop, not only those from friends, until the rows expire.

*Fix.* Remove `matched_envelope` when the row leaves `queued`. Count with `paging::count` and a state filter; do not load rows. Read due and sent rows in bounded pages. Add a parity test with many large finished rows. Consider a limit on the pending envelope bytes for one friend.

*Status:* Fixed (04060bdf) — proof: restoring the full-queue load made scenario 345 fail on WASM with MemoryFault: Wasm execution exceeded memory limit.

#### R3 — minor — An error on one row stops the send step again and again

*Where:* [friend_sends.rs:180-183](../../../../crates/roym_exchange/src/app/drive/friend_sends.rs#L180)

*Problem.* When `send` returns an error, the code writes a warning and leaves the loop. It does not set a wait on the row. D-F5-11 says: "An error becomes a warning and a wait on that row, never a stop."

*Failure case.* The stored publication of one want cannot be read. Its row stays the first due row. Each drive stops at it and answers `again: true`, so the drives follow each other. No other friend gets anything.

*Fix.* Set `not_before_secs` on the row, store it, and go on with the next friend. Test: one bad row and one good row for another friend; the good row is sent and `again` is false.

*Status:* Fixed (e9885801) — proof: making one row error stop the send step made `an_error_on_one_row_waits_on_it_and_the_other_friend_still_gets_its_row` fail.

#### R4 — minor — A repeated send is outside the limits of the drive

*Where:* [friend_sends.rs:447-497](../../../../crates/roym_exchange/src/app/drive/friend_sends.rs#L447), called from the loop at [line 155](../../../../crates/roym_exchange/src/app/drive/friend_sends.rs#L155)

*Problem.* When the host has no status for an open call, `read_call` sends the row again. This does not check the 500 ms floor. It does not count as one of the 2 sends of a drive.

*Failure case.* The host lost the statuses of four open calls, and the four friends are off. Each try can take 2 s. The step takes 8 s, and the wake stops the drive at 5 s. The worst case of 4.5 s in D-F5-11 is then not true.

*Fix.* Check the floor before a repeat, and count it as a send. Leave the other open calls for the next drive.

*Status:* Fixed (e9885801) — proof: removing the floor and send count made `a_repeat_send_obeys_the_floor_and_the_two_send_limit_and_turns` fail.

#### R5 — minor — "The oldest first" is true only inside the first 25 rows by id

*Where:* [friend_sends.rs:219-256](../../../../crates/roym_exchange/src/app/drive/friend_sends.rs#L219), [friend_sends.rs:127-133](../../../../crates/roym_exchange/src/app/drive/friend_sends.rs#L127), comment at [line 42](../../../../crates/roym_exchange/src/app/drive/friend_sends.rs#L42)

*Problem.* `due_row` reads the first `100 / friends` rows, ordered by id, and takes the oldest of them. The id is not a time. `delete_old_rows` also takes rows by id. The comment on `MAX_ROWS_EXAMINED` says it is the most rows that one drive reads. But each pass of the loop reads up to three groups of rows for each friend again.

*Failure case.* A friend has a steady flow of more than 25 waiting matches. A row with a high id is not read while rows with lower ids arrive. T23 asks for "none starved".

*Fix.* Order the read by `queued_at_secs` with an index. Correct the comment. Test: 60 rows where the oldest has the highest id; it goes first.

*Status:* Fixed (e9885801) — proof: keeping only the first 50 rows by id made `the_oldest_row_goes_first_even_when_it_has_the_highest_id` fail.

#### R6 — minor — A new offering is checked only against the first 500 friends' wants, and nothing says so

*Where:* [forwarded.rs:31](../../../../crates/roym_exchange/src/app/matching_jobs/forwarded.rs#L31), [forwarded.rs:142-169](../../../../crates/roym_exchange/src/app/matching_jobs/forwarded.rs#L142), [forwarded.rs:74](../../../../crates/roym_exchange/src/app/matching_jobs/forwarded.rs#L74)

*Problem.* Four friends may store 4,000 wants here. `wants_for_offering` reads one page of 500 rows by id and ignores the cursor. No counter shows the cut. The stop at 50 matches for one want is also not counted. Own wants have a counter for this (`wants_cut`).

*Failure case.* 700 friends' wants are in one category. The same 200 wants are never matched with a new offering. The owner sees nothing in `exchange.info.matching`.

*Fix.* Add to `wants_cut` when the page has a cursor, and count the stop at 50. Start each friend's share at its own page, so one friend cannot fill all 500. If the limit stays, add a backlog row.

*Status:* Fixed (079116d4) — proof: giving every friend all 500 made the sharing test fail (501 rows, expected 251); dropping the 50-cut count made the cut test fail (0, expected 1).

#### R7 — minor — A failed read of the hides shows hidden results

*Where:* [hide_ops.rs:366-392](../../../../crates/roym_exchange/src/app/hide_ops.rs#L366), used at [forward_search.rs:159](../../../../crates/roym_exchange/src/app/forward_search.rs#L159); [hide_ops.rs:125-130](../../../../crates/roym_exchange/src/app/hide_ops.rs#L125)

*Problem.* `hidden_intents` answers an empty set when the store fails or the owner's DID cannot be read. The search then shows everything the friends sent. No warning is written.

*Failure case.* The database is locked for a short time during a search. An offering that the owner hid shows from a friend.

*Fix.* Return a `Result`. On an error, leave out the friends' results of this answer and set an outcome on each part. Do the same for a match in `active_hide_for_intent`: answer an error, so the friend tries again.

*Status:* Fixed (2a42eae1) — proof: returning no hides/None made the two hide-read tests fail.

#### R8 — minor — A friend's want can lose its match job

*Where:* [friends/wants.rs:164-176](../../../../crates/roym_exchange/src/app/friends/wants.rs#L164), [forwarded.rs:88-100](../../../../crates/roym_exchange/src/app/matching_jobs/forwarded.rs#L88)

*Problem.* `store` writes the job first and the want row second. A drive can run between the two writes. It finds no want for the job and ends the job.

*Failure case.* The row is then stored with no job. A repeat of the same version does nothing. So the want is not matched with the offerings that are already listed. This was found by reading; it was not reproduced.

*Fix.* Write both in one batch. Then no order is wrong.

*Status:* Fixed (37281990) — proof: ending a job on a missing want row made `a_forwarded_job_waits_for_its_want_row` fail.

#### R9 — minor — The caller's minute counter is taken after the page is built

*Where:* [forward_search.rs:59-70](../../../../crates/roym_exchange/src/app/forward_search.rs#L59)

*Problem.* Plan S4 has the counter as step 4 and the own page as step 5. The code reads the 352 KiB page first. This difference is not in `## Deviations`.

*Failure case.* A caller uses up its 10 forwarded searches in one minute. The next answer has no friends, and it also has the smaller own page. The plan gives that caller the full page of 768 KiB.

*Fix.* Take the counter and the permit first, then choose the page limit. Or record the difference and the reason in the EM change doc.

*Status:* Fixed (1d03c67a) — proof: using the smaller own page after the caller limit made `a_caller_over_its_forward_limit_gets_its_full_own_page` fail (8 results, expected 9).

#### R10 — minor — Some tests claim more than they check

*Where:* [exchange_forward_wants.rs:73-79, 162 and 175](../../../../crates/roym_web/tests/dual_build_parity/exchange_forward_wants.rs#L73), `friend_sends/tests.rs`

*Problem.*

1. `both_refuse` gets an empty code for the two bad envelopes. `contains("")` is always true, so these two checks also pass for an answer with no error. Today the answers are real errors (`malformed record`); this was checked.
2. The name of scenario 344 says "every refusal". It does not have `no-exchange`, `want-closed`, `too-many-wants` or `too-many-matches`. Three of them have a unit test. No test has `want-closed` for `exchange.forward-want`.
3. T23 says that the feed read and a notification still go in a drive with a friend that is off. The tests call `friend_sends::run` alone, so this is not proven.

*Fix.* Assert that `error` is an object, and give the real message. Add the missing refusals, or change the name. Add one test that runs `exchange.drive` with a friend that is off, a due feed read and a due notification.

*Status:* Fixed (a256e0d0) — proof: skipping the closed-want check made scenario 344 fail on `{"result":{}}`; skipping the work queues made the drive test fail; old queue load made scenario 345 fail.

#### R11 — minor — Two living docs promise a check that does not exist

*Where:* [system-architecture.md:1382](../../../system-architecture.md#L1382), [system-requirements-spec.md:392](../../../system-requirements-spec.md#L392)

*Problem.* The architecture says that, for a search, the exchange "checks every friend's envelope before it uses it". The requirements say it MUST "check every friend result before it uses it". For a search, the forwarding exchange checks the size and the limits, and applies its hides. It checks no signature. The person's own node does that. Only a friend's **match** is verified by the exchange.

*Failure case.* A developer reads this and removes the check in the client, or trusts `exchange.search` results that nobody verified.

*Fix.* Say that the exchange limits and merges the friends' answers and leaves out what it hides, and that the person's node verifies each envelope.

*Status:* Fixed (aa9fc4eb)

#### R12 — minor — The Hub shows poor names for a friend exchange

*Where:* [matches/screen.ts:297-304](../../../../crates/roym_web/ui/src/matches/screen.ts#L297), [hit_card.ts:37-49](../../../../crates/roym_web/ui/src/exchanges/hit_card.ts#L37)

*Problem.* The match card takes names only from the person's own source list. A friend of the exchange is usually not in that list, so the card shows a raw `did:key:…`. The hit card uses the label that a remote exchange gave to its friend, without the address. One map holds these labels for all sources, and the last answer wins.

*Failure case.* (1) A person reads "Found at did:key:z6Mk…, sent by Near Exchange". (2) A remote exchange gives its friend the name of another, well-known exchange. The person sees that name and cannot see the difference. `roymctl` shows the label and the address.

*Fix.* Show a label from a remote exchange together with a short address, and keep it for each answering exchange. On the match card, show the short address, or the label from `exchange.info` of the sender with that address.

*Status:* Fixed (f6c206c) — proof: reverting short-address fallback and per-answer labels made the 3 new UI tests fail.

#### R13 — minor — Small cleanups

*Where:* [roym_core/src/exchange.rs:71-75](../../../../crates/roym_core/src/exchange.rs#L71), [forward_search.rs:136-137](../../../../crates/roym_exchange/src/app/forward_search.rs#L136), [hi.ftl](../../../../crates/roym_web/ui/src/i18n/hi.ftl)

*Problem.*

1. `MAX_FORWARDED_WANTS`, `MAX_WAITING_MATCHES` and `MAX_FINISHED_MATCHES` are not used. `roym_exchange` has its own copies with other names (`friends/wants.rs:30`, `friends/sends.rs:20` and `:22`). A change of one does not change the other.
2. A search that names 8 visited exchanges is accepted. The exchange adds itself, so it sends 9, and every friend refuses the call.
3. Four new Hindi strings use "ज़रूरत" for a want. The other strings on these screens use "चाहत".

*Fix.* Keep one set of constants and use it. Do not forward when `visited` is full. Use "चाहत".

*Status:* Fixed (1d03c67a, f164d91f) — proof: removing the visited bound made `a_full_visited_list_does_not_forward` fail.

#### R14 — minor — Records that do not agree with the branch

*Where:* the F5 row of [status.md](status.md), [plan section 10](slice-f5-implementation-plan.md#L1334), [value exchange change doc](../../changes/roym-value-exchange/change.md), commit `4bc07104`

*Problem.*

1. `4bc07104` updates many dependencies in `Cargo.lock` (560 lines). It is not part of the slice, and the PR text does not name it. It is the last commit, so the test counts and the WASM size in `status.md` are from before it. A local build at this sha gives an `exchange` component of 2,793,871 bytes. That is under the stop of 2,799,616. The recorded size is 2,816,120. The tools here are not the same as the author's, so measure it again.
2. The status row does not say that `mise run verify` was not run, or that one timing test was left out. The PR text says both.
3. All boxes of the exit criteria are empty.
4. The `demo:` list of the value exchange doc does not have story 95, but its VX-33 row names it.

*Fix.* Move the dependency update to its own PR, or name it in this one. Measure the size again and correct the records if it is under the stop. Run `mise run verify` with no `--skip`, tick the criteria that hold, and add the story.

*Status:* Fixed (aa9fc4eb) — proof: size measured 2 740 146 bytes under 2 799 616; dependency update 4bc07104 named in PR body; exit criteria ticked except full verify/demo, not run in this fix round (status row records it).

## Code review round 2 — Claude Opus 5.6 (Claude Code), 2026-12-25

Branch reviewed: `feat/m08f-f5-friend-exchanges-close-out` at `d46124dc` (PR [#458](https://github.com/syneroym/syneroym/pull/458)). This round reads the fix commits `0d2e8a57` to `d46124dc` (36 files) and checks R1 to R14.

**CI proof on `d46124dc`: not finished.** `Lints, licenses & checks` and `Check CLA Agreement` pass. `Test 1/6` to `Test 6/6` and `Playwright E2E` were still running when this was written, so this round does not confirm that the full suite passes. `Benchmarks` and `Code Coverage` are skipped.

**Local proofs run in this round.** No full suite and no `mise run verify` was run.

- The `roym-exchange`, `roym-core` and `roym-federated-query` crate tests: 1,261 passed. The Hub tests: 1,171 passed. Both counts agree with `status.md`.
- The `exchange_forward` parity tests on a new release WASM build of this sha: 6 passed, none skipped.
- `cargo xtask check-change-docs`, `check-file-lengths`, `check-lint-suppressions` and `check-module-layout` pass.
- Temporary tests for R15, R16, R17 and R18. All were removed.

**Summary:** Both major items are fixed. 12 of the 14 fixes hold. R8 holds in part (R17), and R12 holds in part (R15). New findings: 0 blockers, 0 major, 5 minor (R15 to R19). 5 open.

### Round 1 items checked

- **R1 — confirmed fixed.** `listed` tests the window first, in both policy modes. So the send-time recheck and the match jobs are also correct now. The hide tests run in both modes, and there are new tests for a hidden want and a hidden offering that wait for a friend.
- **R2 — confirmed fixed.** The envelope leaves the row when the row leaves `queued`. The counts use filters, and the reads use pages. Scenario 345 has 4,200 finished rows of 64 KB, and the call passes on WASM. R16 is a new problem with the paged read.
- **R3 — confirmed fixed.** The row waits one hour, and the other friend still gets its row.
- **R4 — confirmed fixed.** A repeat checks the floor, counts as one of the 2 sends, and takes the friend's turn.
- **R5 — confirmed fixed.** The oldest row goes first. R18 is about the cost of the new read.
- **R6 — confirmed fixed.** Each friend has an equal share of the 500 rows. Both cuts are counted, and the backlog has a row for the rest.
- **R7 — confirmed fixed.** A failed read of the hides leaves out the friends' results and marks their parts `unreadable`. A friend's match gets an error, so the friend tries again.
- **R8 — fixed in part.** The first version of a want is safe now: its job waits for the row. A newer version is not safe (R17).
- **R9 — confirmed fixed.** The caller's counter comes before the page. A caller over the limit gets its full own page.
- **R10 — confirmed fixed.** The checks need an error object and a real message. `want-closed` is tested on both builds. One test runs the whole drive with a friend that is off.
- **R11 — confirmed fixed.** Both docs say that the person's node verifies each envelope.
- **R12 — fixed in part.** Labels are kept for each answering exchange. The short address does not help (R15).
- **R13 — confirmed fixed.**
- **R14 — confirmed fixed**, with two corrections in R19.

### Findings

#### R15 — minor — The short address is the same for every exchange

*Where:* [groups/words.ts:22-26](../../../../crates/roym_web/ui/src/groups/words.ts#L22), used at [hit_card.ts:57-63](../../../../crates/roym_web/ui/src/exchanges/hit_card.ts#L57) and [matches/screen.ts:239 and 300](../../../../crates/roym_web/ui/src/matches/screen.ts#L239)

*Problem.* `shortAddress` keeps the first 12 characters. Every address here starts with `did:key:h` and then the encoded key type, so these 12 characters are always `did:key:h7wy`. This was checked with four different keys: all four gave `did:key:h7wy…`. The new Hub test shows the same fault: two different exchanges give "Found at did:key:z6Mk…, sent by did:key:z6Mk…".

*Failure case.* (1) A match comes from a friend exchange that is not in the person's list. The card says "Found at did:key:h7wy…". Before the fix it showed the full address, so this is now worse. (2) A remote exchange gives its friend the name of a well-known exchange. The address next to it is the same as the address of the real one, so the false name still cannot be seen.

*Fix.* Show characters that differ, for example the last 8: `did:key:h…pxmh9y4k`. Put the full address in the `title` of the element. Change the helper itself, because the group screens have the same fault. Test: two real addresses give two different texts.

*Status:* Fixed (2ef08e00) — proof: restoring the old 12-char prefix made 6 UI assertions fail; two real addresses now give different texts, and the full address is in the element title.

#### R16 — minor — Notifications are no longer sent oldest first

*Where:* [notify_queue.rs:417-432](../../../../crates/roym_exchange/src/app/drive/notify_queue.rs#L417)

*Problem.* `send_due` now reads pages of 50 rows in the order of the row id, and sorts only inside one page. The id is a hash. The F4 plan asks for the oldest `(queued_at_secs, key)` first, and the code did that before this fix. No deviation records the change. This is the same fault as R5, in the other queue. The new loop also skips a row that cannot be decoded, with no warning.

*Failure case (proven with a temporary unit test).* 60 rows are due, and the oldest one has the highest id. 20 new rows arrive before each next drive. After 6 drives and 120 sends, the oldest row is still `queued`. In real use the drives follow each other, so the queue empties if new rows come slower than that. Then the order is wrong, but nothing is lost.

*Fix.* Read all pages and keep only the oldest rows, as `poll_sent` does now with `keep_oldest`. Keep the id and the time only, and load the full row (with its envelope) just before the send. Rows that the day limit stops must not block the rows behind them. Add a warning for a row that cannot be decoded.

*Status:* Fixed (d8cbcab1) — proof: removing the metadata sort made the oldest-send test fail (a001 vs zzz-oldest); breaking on a day-limited row made the day-limit test fail ([] vs ["a-good"]).

#### R17 — minor — A new version of a friend's want can still lose its match job

*Where:* [forwarded.rs:101-116](../../../../crates/roym_exchange/src/app/matching_jobs/forwarded.rs#L101), [friends/wants.rs:161-175](../../../../crates/roym_exchange/src/app/friends/wants.rs#L161)

*Problem.* The fix of R8 handles a want row that is missing. When a friend sends a new version, the old row is still there. The job has the new record id, and the row has the old one. `open_want` answers `Closed`, and the job is deleted.

*Failure case (proven with a temporary unit test that does the steps in this order).* Version 1 is stored and worked. The job of version 2 is written. A drive runs. Then the row of version 2 is stored. No job is left. A repeat of version 2 does nothing, so the new version is not matched with the offerings that are already listed.

*Fix.* When the record id of the row is not the record id of the job, answer `Missing`, so that the job tries again. A job for a really old version cannot exist, because a new version overwrites the job under the same key. Add the test for a new version.

*Status:* Fixed (f96a8a24) — proof: removing the record-id mismatch retry made the new-version test fail because the job was deleted.

#### R18 — minor — The friend send step reads every waiting row again for each row it handles

*Where:* [friend_sends.rs:253-275](../../../../crates/roym_exchange/src/app/drive/friend_sends.rs#L253), index at [sends.rs:143](../../../../crates/roym_exchange/src/app/friends/sends.rs#L143)

*Problem.* To find the oldest row, `due_row` loads and decodes all waiting rows of the friend. The loop calls it for each row, up to 100 times in a drive. A withdrawal row also holds its signed envelope. The new index on `queued_at_secs` is not used by any filter or order.

*Failure case (measured on the release WASM guest with a debug host, so a real node is faster).* 1,000 match rows wait for one friend, and their want is gone, so each row is only deleted. One drive needs 2.6 s and deletes 36 to 49 rows. `again` stays true, so more than 20 such drives follow each other. A drive with no waiting rows needs 0.1 s.

*Fix.* Read the waiting rows of a friend once in a drive. Keep the ids and the times, sorted, and load one row when its turn comes. Remove the index if nothing uses it.

*Status:* Fixed (3395721f) — proof: reloading waiting rows on each lookup made the new test count 62 waiting-row reads instead of at most 1.

#### R19 — minor — Two records are not correct

*Where:* [plan section 10](slice-f5-implementation-plan.md#L1343), [EM change doc](../../changes/roym-exchange-membership/change.md), the F5 row of [status.md](status.md)

*Problem.*

1. The box "The times of S6 are in section 7.4 and under their stops" is ticked. The offering job takes 2.0 s, and its stop is 1 s. The owner accepted this, but the box does not say so. The fixes also changed the reads of this job, and the time was not measured again.
2. The records give 2,740,146 bytes for the `exchange` component, so it looks 59 KB under its stop. A build at this sha here (`cargo component build --release`, Rust 1.101.0) gives 2,798,410 bytes. That is only 1,206 bytes under the stop of 2,799,616. At `4bc07104` the same tools gave 2,793,871.

*Failure case.* The next change to `exchange` goes over the stop, and the author believes that there is space.

*Fix.* Add "or the owner accepted it (offering job time)" to the box. Measure the size on a clean build and write the Rust version next to it. Use the larger number if both are correct.

*Status:* Fixed (7ae5f203) — proof: clean build measured 2 736 473 bytes with Rust 1.101.0 and 2 754 802 bytes with Rust 1.99.0 here; the records use the larger 2 798 410 bytes with Rust 1.101.0 and note the accepted offering job time.

### Small notes, not counted

- In `forwarded.rs`, after 50 matches the job still checks each remaining offering, only to count the cut once. A `break` after the count does the same with less work.
- When the host has lost the status of an open call and the publication of that row cannot be read, `send_again` gives an error in each drive, and this friend gets nothing more. The wait of R3 covers only waiting rows. This is very rare.
- The fix commits have only a subject line. `AGENTS.md` asks for a body that says what and why.
- The box for `mise run verify` and `mise run demo` is still open, and that is correct. Both must run before the PR is ready.

## Code review round 3 — Claude Opus 5.6 (Claude Code), 2026-12-25

Branch reviewed: `feat/m08f-f5-friend-exchanges-close-out` at `df6a1b59` (PR [#458](https://github.com/syneroym/syneroym/pull/458)). This round reads the fix commits `2ef08e00` to `df6a1b59` (21 files) and checks R15 to R19.

**CI proof.** The run on `1a196c37` is green in full. It has the code of `d46124dc`, so it proves the fixes of round 1. On `df6a1b59`, `Lints, licenses & checks` and `Check CLA Agreement` pass, but `Test 1/6` to `Test 6/6` and `Playwright E2E` were still running when this was written. The run on `6a0ff15f`, the first commit of this review, has the same code. It is **red**: `Test 2/6` and `Test 4/6` fail, with one test each. All other jobs pass. Neither failure comes from the fixes of round 2:

- `a_publish_waiting_on_two_stopped_authorities_ends_under_the_guest_limit`: a race in the test (R22).
- `test_chunked_upload_decline_and_round_trip_meets_performance_budget`: the upload took 471 to 490 ms in three tries, and the limit is 450 ms. No commit of this round touches this path. It passed on `1a196c37`. The likely cause is a slow CI machine, but this was not proven.

**Local proofs run in this round.** No full suite and no `mise run verify` was run.

- The `roym-exchange`, `roym-core` and `roym-federated-query` crate tests: 1,265 passed. The Hub tests: 1,172 passed. Both counts agree with `status.md`.
- The `exchange_forward` parity tests on a new release WASM build of this sha: 6 passed, none skipped.
- `cargo xtask check-change-docs`, `check-file-lengths`, `check-lint-suppressions` and `check-module-layout` pass.
- Temporary parity tests for R18 and R20, and clean builds of `exchange` for R21. All were removed.

**Summary:** 4 of the 5 fixes hold, and R19 holds in part (R21). New findings: 0 blockers, 0 major, 3 minor (R20 to R22). 3 open.

### Round 2 items checked

- **R15 — confirmed fixed.** The short address keeps the last 8 characters, and the full address is in the `title`. The tests use real addresses and check that two addresses give two texts. The group screens get the same fix.
- **R16 — confirmed fixed.** The ids and times of all due rows are sorted together, and a row is loaded just before its send. A row at its day limit does not block the next one. A row that cannot be decoded gives a warning. R20 is about the cost of the new read.
- **R17 — confirmed fixed.** A job for another version than the stored one tries again. The new test does the steps in the order of the failure case.
- **R18 — confirmed fixed.** The waiting rows of a friend are read once in a drive. The measurement of round 2 again (1,000 match rows whose want is gone, release WASM, debug host): a drive now takes 0.45 s and deletes 100 rows. Before, it took 2.6 s and deleted fewer than 50. The unused index is gone.
- **R19 — fixed in part.** The box in the plan is correct now, and the record says that the time was not measured again. The size is not correct (R21).

### Findings

#### R20 — minor — Listing the due notifications uses the time for sending them

*Where:* [notify_queue.rs:422-444](../../../../crates/roym_exchange/src/app/drive/notify_queue.rs#L422)

*Problem.* `send_due` has a window of 1.5 s. The clock starts before the listing. The listing now reads every due row with its envelope, up to 5,000 rows, and the envelopes are not needed for it. When the listing takes 1.5 s, the loop stops before the first row. The next drive does the same work again and also sends nothing. `again` stays true, so the drives follow each other. New rows only make it slower. The rows leave the queue unsent when their retry time ends, after at most 7 days.

*Failure case (measured on the release WASM guest; the rows were only tried, not delivered).* The table shows the rows that one drive tried, as a range over three drives.

| Due rows | Host | Before the fix of R16 | At this sha |
| --- | --- | --- | --- |
| 5,000 of 4 KB | optimized | 718 to 783 | 376 to 528 |
| 5,000 of 20 KB | optimized | 550 to 625 | 318 to 386 |
| 1,000 of 150 KB | optimized | 147 to 200 | 55 to 86 |
| 5,000 of 20 KB | debug (slower) | 371 to 423 | **0** |
| 5,000 of 60 KB | optimized | 0 | 0 |

So a fast node with normal envelopes is safe. A slow node with a full queue can stop sending. The last row was already so before the fix, and there the feed also gets no time (`rounds: 0`).

*Fix.* Start the 1.5 s window after the listing, and always try at least one row when the drive has time left. Better: keep the envelope in its own collection, under the same key. Then the listing, `has_work` and the counts read only small rows, and the last row of the table is also solved. If the second part is not done now, add it to the backlog.

*Status:* Fixed (d36d17b8) — the 1.5 s send window starts after the due-row listing and at least one row is tried while the drive has deadline left; the separate envelope collection is deferred to the backlog.

#### R21 — minor — The `exchange` component is over its size stop on a clean Linux build

*Where:* [EM change doc](../../changes/roym-exchange-membership/change.md#L1026), the F5 row of [status.md](status.md), the section "Over the plan's limits" of the PR text

*Problem.* The records say 2,798,410 bytes, "the larger clean-build measurement", 1,206 bytes under the stop. That number is from round 2, at `d46124dc`. The fixes of this round added code. A clean build of this sha here, in an empty target directory (`cargo component build --release --target wasm32-wasip2 -p syneroym-roym-exchange`, Rust 1.101.0, Linux x86-64), gives **2,813,438 bytes**. That is 13,822 bytes over the stop of 2,799,616.

The author measured 2,736,473 bytes with the same Rust version. The cause of the difference was not found. It is not a constant offset of this machine: a clean build of `main` here gives 2,527,748 bytes, which is less than the 2,545,686 in the plan.

*Failure case.* The plan says "Stop and ask the owner" when a component passes its stop. The owner reads that the component is under it, and does not get the question. CI also builds on Linux.

*Fix.* Correct the number and the sha in the three places, and write the operating system next to each size. Then ask the owner to accept the size or to set a new stop. Use one reference build for this limit, for example the Linux build of CI.

*Owner decision (2026-12-25):* the size of 2,813,438 bytes is accepted. No new stop was set. The records still have to be corrected.

*Status:* Fixed (04476979) — records and PR text now give the clean Linux x86-64 Rust 1.101.0 size 2 813 438 bytes at `df6a1b59` (13 822 bytes over the stop, and accepted by the owner on 2026-12-25) and the macOS aarch64 Rust 1.101.0 size 2 812 504 bytes at `d36d17b8`, with Linux x86-64 as the reference build.

#### R22 — minor — A publish test fails when the machine is slow

*Where:* [roym_membership_remote_e2e.rs:323-334](../../../../crates/substrate/tests/roym_membership_remote_e2e.rs#L323). The test is older than this slice, and the slice does not change it.

*Problem.* The test stops two authorities and expects that a publish waits at least 1.5 s for them. But `exchange.drive` wakes every 60 s. When it runs after the stop and before the publish, it stores the failure of each authority. Then the publish does not call them and answers at once, which is correct. The comment in the test says "before any drive can read them", but nothing makes sure of this.

*Failure case.* In CI on `6a0ff15f` the test failed in all three tries, with a publish of 76 to 79 ms. Those tries took 83 to 84 s, and the passing CI runs before took 57 and 66 s. Proof here: the test passes unchanged, and with a wait of 65 s after the two stops it fails with the same message (82 ms).

*Fix.* Do not depend on the time of the setup. For example, switch the wake of `exchange` off in this test, or give it a long interval. Do not remove the check of 1.5 s, and do not add more retries.

*Status:* Fixed (8a04b60b) — the exchange in this test uses a one-day wake interval with no event triggers, so no drive runs between the two stops and the publish; the test passed in 54.5 s.

### Small notes, not counted

- The first three small notes of round 2 were not changed: the loop in `forwarded.rs` after 50 matches, the open call whose publication cannot be read, and commits with only a subject line (two of the seven here). None of them must be fixed for this slice.
- The full address is in a `title`, which a phone does not show. A person on a phone sees only the last 8 characters.
- `mise run verify` and `mise run demo` still have to run before the PR is ready.

## Code review round 4 — Claude Opus 5.6 (Claude Code), 2026-12-25

Branch reviewed: `feat/m08f-f5-friend-exchanges-close-out` at `aef5e7d4` (PR [#458](https://github.com/syneroym/syneroym/pull/458)). This round reads the commits `d36d17b8` to `aef5e7d4` (9 files) and checks R20 to R22.

**CI proof.** CI is green on `aef5e7d4`: `Test 1/6` to `Test 6/6`, `Playwright E2E`, `Lints, licenses & checks`, `CI Pipeline` and `Check CLA Agreement` all pass. `Benchmarks` and `Code Coverage` are skipped. The two tests that failed on `6a0ff15f` did not fail this time. So the upload time limit was missed in one CI run only, which fits a slow machine.

**Local proofs run in this round.** No full suite and no `mise run verify` was run.

- The `roym-exchange`, `roym-core` and `roym-federated-query` crate tests: 1,265 passed.
- The `exchange_forward` parity tests on a new release WASM build of this sha: 6 passed, none skipped.
- The publish-wait test of R22, unchanged and with an added wait of 65 s: both passed.
- `cargo xtask check-change-docs`, `check-file-lengths`, `check-lint-suppressions` and `check-module-layout` pass.
- Temporary tests for R20 and R22. All were removed.

**Summary:** all 3 fixes hold. New findings: 0 blockers, 0 major, 0 minor. **0 open.**

### Round 3 items checked

- **R20 — confirmed fixed.** The 1.5 s window starts after the listing, and one row is always tried while the drive has time left. The part about a separate collection for the envelope is in the backlog, as the item allowed. Measured with full queues on the release WASM and the slow debug host, as the rows that one drive tried, over three drives:

  | Due rows | At `df6a1b59` | At this sha |
  | --- | --- | --- |
  | 5,000 of 20 KB | 29 to 67 (0 in round 3) | 98 to 204 |
  | 2,000 of 45 KB | 77 to 126 | 135 to 192 |

- **R21 — confirmed fixed.** The change doc, the status row and the PR text give the size, the sha and the operating system, and name Linux x86-64 as the reference. The larger number in the records, 2,816,120 bytes, is also correct: the owner accepted that size for the first build (`b2b04975`). A build of this sha here gives 2,813,462 bytes, which is within it.
- **R22 — confirmed fixed.** The `exchange` of this test wakes once after the deploy, and then not for a day and not on events. With a wait of 65 s after the two stops, the old test failed and the new one passes. The check of 1.5 s is still there.

### Small notes, not counted

- No test covers the new start of the send window. If a later change moves it back, all tests still pass.
- When the notification queue is full of large rows on a slow node, the last step of the drive (sends to friends) gets no time until the queue is smaller. In the test, 1,000 waiting friend rows stayed at 1,000 over three drives. The two builds before this one do the same, so it is not new. Add this effect to the new backlog row, because the separate envelope collection should solve it too.
- `load_roym_manifest` does nothing, without an error, when the manifest has no `exchange` service or no `wake` block. Then the race of R22 can come back unseen. An `expect` is safer.
- `mise run verify` and `mise run demo` still have to run before the PR is ready.
