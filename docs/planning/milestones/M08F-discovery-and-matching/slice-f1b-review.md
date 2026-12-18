# M08F slice F1b — review

*Reader: the developer who fixes the F1b implementation plan, the developers who build F1b, and the project owner. This file holds the review findings for slice F1b. Plan review findings are P1, P2, …. Code review findings are R1, R2, …. Ids are never renumbered. Every item has a status: `Open`, `Fixed (<sha>)`, `Rejected: <reason>` or `Deferred: <backlog link>`.*

## Plan review round 1 — Claude Sonnet 5.5 (Claude Code), 2026-12-17

Plan reviewed: [slice-f1b-implementation-plan.md](slice-f1b-implementation-plan.md) (written by Claude Opus 5.5, 1 053 lines), on branch `feat/m08f-f1b-membership-status` at `98b751c1`. The code facts are checked on that commit. Its code is the same as `main` (`origin/main` is also `98b751c1`).
Checkout: the main checkout `/Users/pari/gitSyneroym/syneroym`, not a git worktree. `git pull` said the branch has no upstream (it was never pushed). `git fetch` found nothing new. The plan, the EM doc edits (D-EM-9 to D-EM-12) and the F1b row of status.md were uncommitted when I started. I committed them as the author's work first, then this review.
This is round 1, so there are no earlier items to re-check.

**Change docs.** The prompt lists `roym-exchange-membership` (the "EM doc") and `roym-value-exchange` (the "VX doc"). I read both. [task.md](task.md) also names `roym-intent-matching`, `roym-intents` and `roym-agreements` for M08F as a whole. I searched those three for anything F1b builds (reader list, authority, stale, status cache). They define no criterion for F1b. So no criterion is missing from the plan, and I add no doc to the list.

**Summary:** 0 blockers, 7 major, 12 minor (P1 to P19). All 19 fixed in `8bf173c`.

### What was checked and found correct

- **The code links.** I printed the target line of each distinct `#L` link in the plan (about 55). Each one points at the named code, or within one or two lines of it. No link points at the wrong function. The facts behind them hold: `TestHost::call_all` is `unimplemented!()` ([testing.rs:571](../../../../crates/roym_core/src/testing.rs#L571)); `call_all` takes 16 calls, runs 8 at once, and 4 guests may wait on a node ([sandbox.rs:97-119](../../../../crates/core/src/config/sandbox.rs#L97)); the wake re-runs a drive within one second when it answers `again` ([wake.rs:98](../../../../crates/substrate/src/runtime/wake.rs#L98), [:268](../../../../crates/substrate/src/runtime/wake.rs#L268)); `membership.changes` is checked after `admit::admit` and before dispatch ([roym_membership/src/app.rs:97-108](../../../../crates/roym_membership/src/app.rs#L97)).
- **The file-size table (section 7.4).** The numbers are right: `exchange_status.rs` 750, `helpers.rs` 1 009 (capped), `fixtures.rs` 719, `contract.rs` 755, roymctl `tests.rs` 778, `common/roym.rs` 778, `status_cache.rs` 594, `status_cache/tests.rs` 579, `publication_ops.rs` 654, `synorg_exchange.ts` 459. P19 lists what the table leaves out.
- **Who the reader is.** A verified caller's DID is the calling service's member master DID, and that is the service's routing id ([admit.rs:97](../../../../crates/roym_core/src/admit.rs#L97), EM doc:520). So a reader list of routing ids works, and T25 proves it on two real nodes.
- **The owner's answers.** Q1 to Q4 in the plan match D-EM-9 to D-EM-12 in the EM doc. The Tasks row for F1b (EM-9 to EM-11, EM-13, EM-14; VX-30 to VX-32) matches section 3.1 of the plan. EM-7 is built here and the plan says so.
- **No manifest change is needed.** Collections are created in code (`ensure_coll`), so `readers` needs no manifest line. The router table is a list of exact names ([router.rs:61-69](../../../../crates/roym_core/src/router.rs#L61)), so the three reader methods need three rows. The plan says so.
- **`PublishingPolicy::validate`** does not refuse a duplicate issuer ([method/exchange.rs:103-138](../../../../crates/roym_core/src/method/exchange.rs#L103)). Point 2.2-9 is right.
- **Point 2.2-11** (the second exchange reaches the first one's authority through a local route in the parity harness) is right: `exchange2` is registered in the same app instance as the primary services, so its sibling `membership` is the primary one ([helpers.rs:744-750](../../../../crates/roym_web/tests/dual_build_parity/helpers.rs#L744)). P7 is about what the plan does not add.
- **Backlog.** The rows named in section 8 exist ([deferred-backlog.md:711](../../deferred-backlog.md#L711), `:684`, `:685`). The existing parity test that expects `authority-not-supported` ([exchange_status.rs:177](../../../../crates/roym_web/tests/dual_build_parity/exchange_status.rs#L177)) is the only test or code that uses the word besides [synorg.rs:108](../../../../crates/roym_exchange/src/app/synorg.rs#L108).
- **The Playwright helpers** do not use any class of the own-authority box that S7 moves (`ensureOwnSynOrg` uses `.setup-both`), so the move breaks no existing spec.

### Owner questions: reviewer view

The owner has decided all four. I give a view on each decision. I raise no new owner question.

- **Q1 (a), a stale rule per authority.** Agree. A per-row rule unlists every stable member once a day (F1a R16). Two things must be fixed for (a) to work as written: the 24 hours must start at the first try, also when it fails (P6), and the rule must not fail when `status_cache_secs` is near 24 hours (P9). Also say in the developer guide that an authority which removes an exchange from its reader list leaves that exchange blind to revocations for up to 24 hours.
- **Q2 (a), remote authorities through `exchange.set-settings`.** Agree. One write path is simpler than two. The save now makes outbound calls, so it needs the same busy handling as the drive (P1) and an honest error word (P17).
- **Q3 (a), prove EM-11 with an aged state and a real two-node test.** Agree. The test as planned has only 5 seconds of margin on a bound of 120 seconds (P9). Give it 150 seconds, and fix the rule that causes the missing margin.
- **Q4 (a), a new story 92.** Agree. The env key it needs already exists (P13), and its last step needs a drive, which can take up to 60 seconds (P13).

### Findings

#### P1 — major — The publish-time batch holds one of the node's four `call-all` slots on a path that any verified caller can reach

*Where:* D-F1b-2 ([plan:512-536](slice-f1b-implementation-plan.md#L512)); B7 ([plan:470](slice-f1b-implementation-plan.md#L470)); section 7.3, row "An unmetered call path for a stranger" ([plan:924](slice-f1b-implementation-plan.md#L924)); [admission.rs:41-66](../../../../crates/roym_exchange/src/app/admission.rs#L41) (today's loop); [capabilities_call_all.rs:152-182](../../../../crates/sandbox_wasm/src/host_capabilities/capabilities_call_all.rs#L152); [sandbox.rs:117](../../../../crates/core/src/config/sandbox.rs#L117); EM doc:194 (fact 20) and :607 (security note); F0 review P6.

*Problem.* Today the publish-time read is one plain sibling call, and it takes no slot. In F1b, `call_many` sends two or more calls through one `call_all`. B7 makes the publish-time read such a batch whenever two listed authorities need a read, for example the own authority and one remote one. A `call_all` holds one of the 4 waiting slots of the whole node until its slowest call ends. `exchange.publish` is open to any verified caller, and the plan's only protection is the per-caller rate limit. F0 review P6 already decided that a per-caller limit is not enough for work that holds a node-wide slot: a verified caller is only a caller with a key, and anyone can make many keys. The EM doc's security note says the same. A dead remote authority makes every batch last the full 2 s call timeout. And the batch is started again and again for the same member, because `cache_needs_read` ([status_cache.rs:433](../../../../crates/roym_exchange/src/app/status_cache.rs#L433)) tests the authority's `last_ok_secs`, not the row. So a valid cached row does not stop the read while the authority is down.

*Failure case.* The authority on another node is offline. A stranger uses 3 keys and publishes twice a second. Each publish is refused, but each one runs a batch of two calls and holds a slot for 2 s. All 4 slots are full. Now every other `call_all` on the node gets "call-all busy": the drive's remote batch (D-F1b-3), the owner's `exchange.find`, and every other app. `call_many` turns a whole-batch error into the same error in every slot, so the drive reads nothing and records an error for each authority. After 24 hours of this, every remote authority is stale (Q1), and all its members leave the search. Honest members are also refused: their publish-time read fails, the error is ignored ([admission.rs:56](../../../../crates/roym_exchange/src/app/admission.rs#L56)), the row is missing, and the verdict is `not-admitted`.

*Fix.* (1) Make the publish-time read use no `call_all`. Read the own authority with a plain sibling call, then each remote authority that needs a read with a plain `call`, one after another in policy order, stop at the first `Valid` verdict, and start no call with less than 2 s left. A plain call takes no slot (the plan says so in point 2.2-3). Or, if you want the batch, start at most one publish-time batch each second for the whole exchange, with a conditional write on a `node_state` row as EM-37 does for forwarded searches, and decide from the cache when over the limit. (2) Do not read an authority at publish time when its last drive try failed less than 60 s ago (`last_error` is set): decide from the cached row. (3) In the drive, when `call_all` answers busy, read the remote authorities of this round with plain calls instead of failing every slot. (4) Add the test: a burst of publishes from many verified callers, with one dead authority, leaves a slot free and the drive still reads the live authorities. Put the new limit in the backlog if you choose the one-per-second rule.

*Status:* Fixed (8bf173c)

#### P2 — major — Answers from a remote authority are stored with no bound

*Where:* D-F1b-2, D-F1b-3 ([plan:512-596](slice-f1b-implementation-plan.md#L512)), point 2.2-7 ([plan:332-340](slice-f1b-implementation-plan.md#L332)); [status_cache.rs:250-279](../../../../crates/roym_exchange/src/app/status_cache.rs#L250) (`call_membership`), [:357-431](../../../../crates/roym_exchange/src/app/status_cache.rs#L357) (`store_member_row`, `store_members`); [feed.rs:157-180](../../../../crates/roym_exchange/src/app/status_cache/feed.rs#L157) (`update_pass_after_page`); [remote_call.rs:50](../../../../crates/roym_exchange/src/app/remote_call.rs#L50) (`check_answer_cap`); [membership.rs:35-36](../../../../crates/roym_core/src/membership.rs#L35).

*Problem.* In F1a the feed came from the sibling `membership`, which obeys its own limits (100 members, 512 KiB, 4 credentials, 8 decisions). In F1b the feed comes from any node whose address the operator listed, and the plan checks only the issuer. The exchange parses the whole raw answer with no size cap (`check_answer_cap`, which `shop_call.rs` uses for other remote answers, is not used here). It does not check that the page has at most the `limit` it asked for. It stores each member's evidence strings whole: `evaluate` takes only the first 4 credentials, 4 revocations and 8 decisions, but the store keeps every string at any size. It stores `next` without checking that it moves forward. There is no bound on the rows per authority or on the pages in one pass.

*Failure case.* A compromised or faulty authority answers every `membership.changes` with `next` equal to the position it was asked for. The pass never ends, so the authority stays due. Each drive makes 5 rounds, `again` re-wakes it every second, and the exchange makes about 10 calls a second to that node and writes up to 500 rows a second, for ever. A second case: a page of 100 members with 2 MiB of evidence each is parsed in the guest (200 MiB) and stored. The first case needs no attack, only a bug in the authority.

*Fix.* Add one function `check_feed_page(resp, requested_limit, pinned_issuer, asked_position)` that runs before any apply, and put the numbers in `roym_core::exchange`: the raw answer at most 768 KiB (use `check_answer_cap`, code word `answer-too-large`); `members.len()` at most the `limit` sent; each member's evidence within `MAX_EVIDENCE_CREDENTIALS`, the same number of revocations, `MAX_EVIDENCE_DECISIONS`, and each envelope string within the record size limit; `next` strictly after the asked position; `updated_at_secs` at most one day in the future; at most `MAX_CACHE_ROWS_PER_AUTHORITY` rows (for example 50 000) and at most a fixed number of pages in one pass. When a check fails, store nothing, write the code word to `last_error`, and do not set `again`. Use the same size and evidence checks on the `membership.status` answer of the publish-time read. Add a hostile-feed test: oversize answer, repeating `next`, too many members, large evidence. Each stores nothing and ends with `again` false.

*Status:* Fixed (8bf173c)

#### P3 — major — A failing remote authority is not defined as harmless: as written, the rotation stops and later authorities starve

*Where:* D-F1b-3 ([plan:538-596](slice-f1b-implementation-plan.md#L538)), B12 ([plan:475](slice-f1b-implementation-plan.md#L475)), T19 ([plan:895](slice-f1b-implementation-plan.md#L895)); [feed.rs:90-110](../../../../crates/roym_exchange/src/app/status_cache/feed.rs#L90) and [:190-200](../../../../crates/roym_exchange/src/app/status_cache/feed.rs#L190) (`Err(record_error(…).await?)`); [drive.rs:42-44](../../../../crates/roym_exchange/src/app/drive.rs#L42) (`.map_err(…)?`).

*Problem.* Today every feed failure leaves `read_feed_round` as `Err`, and `drive_until` returns it with `?`: the drive stops and answers an error. That is fine for the node's own authority. A remote authority fails in normal life: it is offline, it answers `not-a-reader`, its issuer changed, a call times out. The plan keeps the shape `apply_*(…) -> Result<bool, String>` and the pseudo-code says only "for each authority in rotation order, apply its results". It does not say what an `Err` does. If the port keeps `?`, the first failing authority ends the drive, the pages already fetched for the later authorities are dropped, and the last line of the pseudo-code ("advance `feed_rotation` by one") is never reached.

*Failure case.* The policy has R1 (offline) and R2 (live, many changes). The rotation starts at R1. Each drive: apply R1 gives `Err`, the drive returns, R2's page is never stored, and the rotation never moves, so R2 starves for ever. R2's `last_ok_secs` is not renewed, so after 24 hours R2 is stale and its members leave the search. The wake also logs "wake call failed" every minute. B12 says "a failed feed call no longer sets `again`", but today it does not either (the drive returns `Err`, so there is no `again`). The real change is that a failure must not stop the drive.

*Fix.* Write the rule in D-F1b-3: an authority's failure is recorded by `fail_page` (code word of D-F1b-6) and is not an error of the drive. The apply functions return a value for "more work" and "failed", and the loop goes on to the next authority. The drive returns `Err` only when its own settings, views or rotation row cannot be read or written. The rotation always advances. Change B12 to say this. Extend T19: the first authority in the rotation fails, the second is stored, the rotation advances, and the drive answers `Ok` without `again` for the failed one.

*Status:* Fixed (8bf173c)

#### P4 — major — With 8 remote authorities the full reads never run, and the drive re-wakes every second for ever

*Where:* D-F1b-3 ([plan:573-574](slice-f1b-implementation-plan.md#L573), "first the change (or initial) page of each due authority, then full pages while slots are left"); D-F1b-4 ([plan:600-610](slice-f1b-implementation-plan.md#L600)); [feed.rs:250-324](../../../../crates/roym_exchange/src/app/status_cache/feed.rs#L250) (`read_feed_round` reads a change page every round).

*Problem.* "Due" includes "a full read is in progress". So an authority in the middle of its full read asks for a change page and a full page in each round, and the change pages take the first slots. A policy may hold 8 authorities, and an exchange with no own authority of its own has 8 remote ones. Then 8 change pages fill the 8 slots of every round, and no full page ever gets a slot. With 5 to 7 remote authorities the full pages share the leftover slots, and they always go to the authorities first in the order, so the later ones wait for the earlier ones to finish (the rotation changes the order only once per drive).

*Failure case.* A new exchange lists 8 authorities with 300 members each. The first answer of each authority is page 1 of its full read, and it leaves `full_read_started_secs` set. After that every round is 8 empty change pages and no full page. The full reads never end, so the members after page 1 are never cached by the drive. As work remains, `again` is set, the drive re-wakes each second and makes 5 rounds of 8 calls: about 40 calls a second to 8 nodes, for ever.

*Fix.* Ask for a change page only when the change feed is due (`now + slack ≥ last_ok + status_cache_secs`, or a change pass is open). An authority whose only open work is the full read asks for the full page alone. Then give every authority with open work a slot in turn (round robin by the rotation), not "all change pages first". Add the test: 8 remote authorities with 250 members each; all full reads end within a stated number of drives, then `again` is false and the last drive makes no call.

*Status:* Fixed (8bf173c)

#### P5 — major — The search guard runs on up to 200 offerings, not 50, so the cost estimate and test T18 measure the wrong thing

*Where:* point 2.2-15 ([plan:391-397](slice-f1b-implementation-plan.md#L391)); T18 ([plan:894](slice-f1b-implementation-plan.md#L894)); section 7.4 "Search cost" ([plan:949-951](slice-f1b-implementation-plan.md#L949)); [browse_ops.rs:140-175](../../../../crates/roym_exchange/src/app/browse_ops.rs#L140) (`read_listed`); [browse.rs:66-70](../../../../crates/roym_core/src/browse.rs#L66) (`EXCHANGE_READ_LIMIT` 200, `EXCHANGE_ROW_LIMIT` 800); [status_cache.rs:170-199](../../../../crates/roym_exchange/src/app/status_cache.rs#L170) (`listed`); [membership.rs:512](../../../../crates/roym_core/src/membership.rs#L512) (`evaluate`).

*Problem.* The plan sizes the cost as "8 authorities and 50 hits: up to 400 reads". But `read_listed` calls `listed()` for every candidate offering, up to 200 of them, before the page is cut to 50. So the worst case is 200 × 8 = 1 600 cache reads. Each existing row also goes through `member_verdict`, which verifies up to 16 signatures (4 credentials, 4 revocations, 8 decisions). `exchange.search` is open to anonymous callers. T18 builds "50 hits", so it measures a quarter of the real worst case, and the stop value in section 7.4 would pass although the real case may not.

*Failure case.* An anonymous search returns 200 candidate offerings from 200 members. Each member has a row at every one of the 8 authorities (a row exists for any member the authority's feed lists, valid or not), and the valid one is the last in policy order. The guest reads 1 600 rows and runs `evaluate` on up to 1 400 of them. That can pass the 5 s limit of the guest, and the caller pays nothing.

*Fix.* (1) Size T18 as 200 candidate offerings and 8 authorities, with a row at each authority and a valid one only at the last, and a second case with no valid row. Measure time and instructions on the WASM build. (2) Choose the fix before building, not after the measurement: store on the index row which authority gave its listed window (`listed_by`, the issuer DID, written by `rewrite_listed_windows`), so `listed()` checks that one row; or at least keep a per-call map of loaded rows, so a member with several offerings is read once. (3) Say in section 7.4 which of these the stop value leads to.

*Status:* Fixed (8bf173c)

#### P6 — major — An authority whose first call fails is never stale, so its members cannot be removed

*Where:* D-F1b-3 ([plan:548-551](slice-f1b-implementation-plan.md#L548): "`apply_initial_page` also sets `first_seen_secs = now`"); D-F1b-5 ([plan:620-624](slice-f1b-implementation-plan.md#L620), `is_stale`); [feed.rs:263-306](../../../../crates/roym_exchange/src/app/status_cache/feed.rs#L263), [:63-72](../../../../crates/roym_exchange/src/app/status_cache/feed.rs#L63) (`record_error`); [status_cache.rs:288-336](../../../../crates/roym_exchange/src/app/status_cache.rs#L288).

*Problem.* `first_seen_secs` is set only inside `apply_initial_page`. An authority whose first call fails (offline, `not-a-reader`, `issuer-mismatch`) never reaches it. Today the failing first call saves a fresh state through `record_error` with no times at all. For such a state, `is_stale` computes `now − last_ok_secs.or(first_seen_secs).unwrap_or(now)`, which is 0. The authority is never stale.

*Failure case.* Bob adds Alice's guild before Alice adds his exchange as a reader. This is a likely order, because the operators talk first. Every drive gets `not-a-reader`, and the state has no `last_ok_secs` and no `first_seen_secs`. A member of Alice's guild publishes. The publish-time read works (`membership.status` is open), and it stores a row. The next day Alice revokes the member. Bob's feed is still refused, so nothing renews the row, and the authority is never stale. The offering stays listed for ever. This is the hole Q1 and EM-14 are meant to close.

*Fix.* Set `first_seen_secs = now` when the state row is created, by the first try, whatever its result. For example `AuthorityState::new(address, now)`, saved in the same write as `last_error`. In `is_stale`, treat a state with neither time as `first_seen = now` and save it, instead of answering false. Add to T14: the first call fails, the state has `first_seen_secs`, and 24 hours and 1 s later the authority is stale. Add a parity case: `not-a-reader` from the start, a publish-time row, the state aged by 24 hours: the offering is no longer listed.

*Status:* Fixed (8bf173c)

#### P7 — major — The parity harness has one authority, so T15, T18 and T20 cannot be built as written; and the step order contradicts itself

*Where:* S6 ([plan:820-831](slice-f1b-implementation-plan.md#L820)); T15 ([plan:891](slice-f1b-implementation-plan.md#L891)); T18 ([plan:894](slice-f1b-implementation-plan.md#L894)); T20 ([plan:896](slice-f1b-implementation-plan.md#L896)); [native_wiring.rs:143](../../../../crates/roym_web/tests/dual_build_parity/native_wiring.rs#L143); [helpers.rs:546-553](../../../../crates/roym_web/tests/dual_build_parity/helpers.rs#L546) and [:744-750](../../../../crates/roym_web/tests/dual_build_parity/helpers.rs#L744); [fixtures_exchange.rs:117-141](../../../../crates/roym_web/tests/dual_build_parity/fixtures_exchange.rs#L117); [trust_fixtures.rs:47-55](../../../../crates/roym_web/tests/dual_build_parity/trust_fixtures.rs#L47).

*Problem.* In the harness `exchange2` has its own owner (`dir2_owner_did`) but no authority of its own: its sibling `membership` is the primary one, whose issuer is the primary owner. So for `exchange2` the primary authority is the only authority there is, and after F1b it is remote. S6 adds one route, for that authority. T20 says "`exchange2` lists two authorities (the remote one and its own)". There is no "own" one: an own authority of `exchange2` needs the issuer `dir2_owner_did` and a sibling that reports it, and the own-authority check of `set-settings` would refuse any entry the sibling does not confirm. T15 ("another listed authority's members stay listed") needs a second authority with its own signed evidence. T18 needs 8. The order is also unclear: section 6 says each step builds and its tests pass before the next starts, but S6 says "build S6 right after S3", because the parity tests of S4 and S5 need it.

*Failure case.* The implementer reaches S4, finds that T15 and T20 have no second authority, and has to add harness work that the plan neither sizes nor places. S4's tests (all parity) cannot pass at the end of S4 either.

*Fix.* Say how the harness gets more authorities, and add that work to S6. Choose one: (a) add `membership2` (a `SERVICE_ROWS` row, a WASM and a native instance, owner `dir2_owner_did`, a second wire route), make the sibling of `exchange2` resolve to it, and update `ensure_dir2_synorg` to name the primary authority through the wire route; this gives T15 and T20 a real own and a real remote authority; or (b) keep one sibling and seed the extra authorities' `status_cache` and `authority_state` rows directly, with credentials signed by test keys (a helper in `fixtures_status.rs`), and answer their feed calls from canned replies; this is enough for T15 and T18 but not for T20's "own". Then renumber the steps so that the order in the list is the build order (S6 before S4).

*Status:* Fixed (c3dc1da9)

#### P8 — minor — The publish-time read overwrites the feed's `last_error` and saves the whole state row

*Where:* [status_cache.rs:288-336](../../../../crates/roym_exchange/src/app/status_cache.rs#L288) (lines 303-314: `state.last_error = …`, `state.address = …`, `save_state`); D-F1b-6 ([plan:644-659](slice-f1b-implementation-plan.md#L644)); B10 ([plan:473](slice-f1b-implementation-plan.md#L473)); T25 ([plan:901](slice-f1b-implementation-plan.md#L901)).

*Problem.* `read_member_status` loads the authority's feed state, sets `last_error` to `None` on success or to the debug text of the error on failure, and saves the whole row. `membership.status` is open, so it succeeds even while the feed answers `not-a-reader`. The plan builds the operator's view on `last_error` and says it holds one of six code words. This path writes another kind of value (raw text) and it clears the feed's word. It also saves the cursor it loaded earlier: the drive runs in another guest instance at the same time and may have saved a newer cursor, so the cursor can go back (the page is then read again, which is harmless but wasteful).

*Failure case.* Alice has not added Bob's exchange as a reader. The drive records `not-a-reader`. A member publishes. The publish-time read succeeds and clears the word. Bob's screen now shows no error and no read time, and Bob cannot tell why the guild is never read.

*Fix.* The publish-time read never writes `authority_state`; its own comment says it "neither advances nor creates feed state". Remove the two writes (`last_error` and `address`). Add a test: after a publish-time read, the state row is unchanged.

*Status:* Fixed (8bf173c)

#### P9 — minor — The "due" rule leaves no margin on EM-11's bound, and `status_cache_secs` near 24 hours makes every authority flip stale

*Where:* D-F1b-4 ([plan:607-610](slice-f1b-implementation-plan.md#L607)); D-F1b-5 `is_stale` ([plan:623-624](slice-f1b-implementation-plan.md#L623)); Q3 and T25 ([plan:239-260](slice-f1b-implementation-plan.md#L239), [:901](slice-f1b-implementation-plan.md#L901)); EM doc:130 (EM-11); [wake.rs:98](../../../../crates/substrate/src/runtime/wake.rs#L98); [method/exchange.rs:69-71](../../../../crates/roym_core/src/method/exchange.rs#L69) (`status_cache_secs` 60 to 86 400); [nextest.toml](../../../../.config/nextest.toml) (CI retries substrate tests twice).

*Problem.* (a) A remote authority is due when `now − last_ok_secs ≥ status_cache_secs`. Drives run about 60 s apart, and `last_ok_secs` is a whole second written when the read ends. When a read ends in the second after its drive started, the check made `status_cache_secs / 60` drives later sees `status_cache_secs − 1` and fails, and the authority waits one more drive. So the read interval is `status_cache_secs` or `status_cache_secs + 60`, and a revocation made just after a read shows `status_cache_secs + 60` seconds plus the drive time later. EM-11's bound is exactly that number, so it has no margin. T25 polls for 125 s on a bound of 120 s. A slow CI machine fails it, and CI runs it again twice. (b) `status_cache_secs` may be 86 400, which equals `STATUS_STALE_SECS`. With a value above about 86 340 an authority is stale at the start of the drive, before the drive reads it. It flips to stale, every index row is rewritten, it is read, it flips back, and every row is rewritten again. Its members leave the search between the two rewrites. This happens every day.

*Fix.* (a) Make an authority due when `now + 5 ≥ last_ok + status_cache_secs` (name the 5 as a constant), and give T25 150 s. Keep EM-11's words ("plus 60 s"). (b) Make the stale limit `max(STATUS_STALE_SECS, 2 × status_cache_secs)` and write this as part of Deviation 1; or lower the upper limit of `status_cache_secs` for every exchange.

*Status:* Fixed (8bf173c)

#### P10 — minor — A stale flag is cleared one drive late and the window rewrite starts one drive after that; T15 gives too few drives

*Where:* D-F1b-3 pseudo-code ([plan:560-565](slice-f1b-implementation-plan.md#L560)); D-F1b-5 ([plan:631-640](slice-f1b-implementation-plan.md#L631)); T15 ([plan:891](slice-f1b-implementation-plan.md#L891)).

*Problem.* The order in a drive is: `finish_policy_rewrite`, `remove_dropped_authorities`, `refresh_staleness`, then the reads. `refresh_staleness` runs before the reads. So an authority that answers in drive N is still marked stale in drive N. Drive N + 1 clears the flag and calls `mark_policy_rewrite`, but `finish_policy_rewrite` has already run in that drive, and `again` is false. The rewrite starts in drive N + 2, 60 s later. Until then the host filter keeps the members out of the search (the guest guard can only remove hits, not add them). T15 says "after the authority answers again and one more drive, they are back". That needs two more drives.

*Fix.* Run `refresh_staleness` first and again after the reads, so an answer in this drive clears the flag at once. Run `finish_policy_rewrite` last, with the time that is left. When `refresh_staleness` marks a rewrite, set `again`. Change T15 to the number of drives that holds, or assert it after the fix.

*Status:* Fixed (8bf173c)

#### P11 — minor — The list of callers that must take the authority views is incomplete

*Where:* S0 ([plan:779-786](slice-f1b-implementation-plan.md#L779)); D-F1b-5 ([plan:625-630](slice-f1b-implementation-plan.md#L625)); [publication_ops.rs:509](../../../../crates/roym_exchange/src/app/publication_ops.rs#L509), [hide_ops.rs:177](../../../../crates/roym_exchange/src/app/hide_ops.rs#L177), [search_ops.rs:361](../../../../crates/roym_exchange/src/app/search_ops.rs#L361), [browse_ops.rs:164](../../../../crates/roym_exchange/src/app/browse_ops.rs#L164) and [:280](../../../../crates/roym_exchange/src/app/browse_ops.rs#L280), [drive.rs:36](../../../../crates/roym_exchange/src/app/drive.rs#L36), [admission.rs:47-61](../../../../crates/roym_exchange/src/app/admission.rs#L47).

*Problem.* D-F1b-5 says the views go to `listed_window_for`, `listed`, `valid_pairs_for`, `rewrite_listed_windows`, `rewrite_intent_windows`, `finish_policy_rewrite` and admission. It does not say who loads them. Seven call sites use these functions: a new publication writes its window (`publication_ops`), hide and unhide rewrite an intent's windows (`hide_ops`), the reindex (`search_ops`), the search guard and the pairs (`browse_ops`), the drive, and admission. The S0 grep lists only `own_membership_target`, `own_authority`, `authority-not-supported` and `require_internal_method`, which does not find them. If a caller loads the views for each member, `store_members` makes up to 800 state reads for one page (100 members, 8 states).

*Fix.* Add `listed_window_for|rewrite_listed_windows|rewrite_intent_windows|valid_pairs_for|status_cache::listed|cache_needs_read|read_member_status` to the S0 grep. In D-F1b-5 say: the entry point of each guest call loads the views once (at most 8 state reads) and passes them down, also through `store_members`, and list the seven call sites.

*Status:* Fixed (8bf173c)

#### P12 — minor — `TestHost::call_all` as planned cannot show the batch shape that T12, T16 and T19 assert

*Where:* S1 ([plan:788-790](slice-f1b-implementation-plan.md#L788)); T1, T12, T16, T19 ([plan:877](slice-f1b-implementation-plan.md#L877), [:888](slice-f1b-implementation-plan.md#L888), [:892](slice-f1b-implementation-plan.md#L892), [:895](slice-f1b-implementation-plan.md#L895)); [testing.rs:571-576](../../../../crates/roym_core/src/testing.rs#L571).

*Problem.* S1 makes `call_all` run each call through `call`, in order. After that, a batch of three calls and three plain calls leave the same trace (`last_call` only keeps the last one). T12 asserts "exactly one batch with two calls", T16 "3 calls: one `call_all`", T19 "the own authority is called alone before the batch". None of this can be seen. T16 also needs a whole-batch error ("a whole-batch error fills every slot"), and `TestHost` cannot make `call_all` fail as a whole. No test shows that EM-12 (the same-node removal within 5 s) still holds when the policy also lists a dead remote authority, which is the reason for "own first".

*Fix.* In S1, give `TestHost` a log of calls with their kind (`Single` or `Batch(n)`) and a way to make the next `call_all` fail as a whole (`fail_call_all(ProxyError)`). Rewrite T1, T12, T16 and T19 to assert on that log. Add one case to the parity or the trust substrate test: a policy with the own authority and a dead remote one, a revocation of an own member, and the offering gone within 5 s.

*Status:* Fixed (8bf173c)

#### P13 — minor — Story 92: the env key already exists, and its last step needs a drive that may be 60 s away

*Where:* D-F1b-10 ([plan:726-749](slice-f1b-implementation-plan.md#L726)); S10 ([plan:859-860](slice-f1b-implementation-plan.md#L859)); [20-roym-setup.sh:36-37](../../../../crates/substrate/tests/e2e/demo/20-roym-setup.sh#L36).

*Problem.* (a) The plan says `20-roym-setup.sh` must write `ALICE_MEMBERSHIP_DID`. The script already writes `${upper}_MEMBERSHIP_DID` for both nodes. S10 has nothing to add there. (b) Step 6 says the authority row shows a "last read" time. Bob's exchange reads Alice's feed in its next drive. Drives run every 60 s, and the `membership.status` event wakes only an exchange on the same node as the authority. Nothing starts a drive when `exchange.set-settings` adds an authority. So step 6 can wait up to 60 s, or fail with a short wait. The Hub's authority row also shows "not read yet" for up to a minute after the operator adds it. (c) `hub-helpers.ts` has 690 lines and has no helper for "set up Membership only", "add a reader" or "add an authority". Story 92 needs them.

*Fix.* Remove the env step from D-F1b-10 and S10. For (b), either make step 6 wait up to 70 s for the time, or let `exchange.set-settings` run one bounded drive when the policy gains an authority (as `exchange.import` does), which also gives the Hub a read time at once; write the choice in the plan. For (c), name the new helpers and the file they go in (a new `hub-helpers-synorg.ts` keeps `hub-helpers.ts` under 800 lines).

*Status:* Fixed (8bf173c)

#### P14 — minor — "Own or remote" is decided by the issuer, so one owner's authority on another of their own nodes cannot be listed

*Where:* D-F1b-1 ([plan:489-510](slice-f1b-implementation-plan.md#L489)); D-F1b-9 step 3 ([plan:712-715](slice-f1b-implementation-plan.md#L712)); EM doc:332; [roym_exchange/src/app.rs:179](../../../../crates/roym_exchange/src/app.rs#L179) (`issuer_did` is the installation's owner); [status_cache.rs:424](../../../../crates/roym_exchange/src/app/status_cache.rs#L424).

*Problem.* An authority is "own" when its issuer DID equals the exchange's owner DID. A person who owns two nodes with one identity, and runs the authority on one and the exchange on the other, gets the authority treated as own on the exchange's node. `set-settings` then asks the sibling `membership.info`, which has no settings or another address, and refuses with `not-own-authority`. The message does not say why, and the person cannot list their own guild at all.

*Fix.* Decide the rule on purpose. Either (a) keep the issuer rule, say in the plan and the developer guide that the own authority is the one on the same node, and make the `not-own-authority` message say "an authority of your own identity must run on this node"; add a backlog row. Or (b) decide by address: an authority is own when its address equals the address in the sibling's `membership.info` (one sibling call per drive), and anything else is remote even with the same issuer. (b) costs one call and needs the same pin check. Record the choice as a Deviation.

*Status:* Fixed (8bf173c)

#### P15 — minor — `roymctl` cannot make an exchange that has only remote authorities

*Where:* B14 ([plan:477](slice-f1b-implementation-plan.md#L477)); S8, T28 ([plan:851-853](slice-f1b-implementation-plan.md#L851), [:904](slice-f1b-implementation-plan.md#L904)); [roymctl exchange.rs:293-326](../../../../apps/roymctl/src/commands/roym/exchange.rs#L293).

*Problem.* B14 says `--authority` is "added to the own authority, or to the `--open` policy". A node with no authority settings and no `--open` is still an error ("this node has no membership authority settings … or pass --open"). So the main case of VX-30 and EM-9, an exchange that runs no authority and accepts the members of another SynOrg (mode `members`, only remote authorities), cannot be made with `roymctl`. Only the Hub or raw JSON-RPC can do it.

*Fix.* Let `--authority` alone build mode `members` with those authorities (and no own one). With own authority settings, the own authority comes first. With `--open`, mode `open` with the authorities. Add the case to T28.

*Status:* Fixed (8bf173c)

#### P16 — minor — A feed page has a fixed 2 s limit, so a slow link never gets a page through

*Where:* D-F1b-2 ([plan:526-531](slice-f1b-implementation-plan.md#L526), `membership_call` copies today's options); [status_cache.rs:263-271](../../../../crates/roym_exchange/src/app/status_cache.rs#L263) (`timeout_ms: DEFAULT_SOURCE_TIMEOUT_MS`, 2 000); [feed.rs:59](../../../../crates/roym_exchange/src/app/status_cache/feed.rs#L59) (`has_time_for_call`); [method/membership.rs:76-82](../../../../crates/roym_core/src/method/membership.rs#L76) (`limit` is an input).

*Problem.* A feed page may hold 100 members and 512 KiB. On a link of 2 Mbit/s it needs about 2 s, plus the time to connect through a relay. The call times out every time, the state stays at the same position, `last_error` says `timed-out`, and after 24 hours the authority is stale although it works. Search sources have the same 2 s, but nobody needs their pages to be complete.

*Fix.* Keep a page size in the authority state (`page_limit`, 100 at the start). After a `timed-out` answer, halve it down to 10; after a success, double it back up to 100. The input `limit` already exists. Add a test where the handler times out for 100 and answers for 25.

*Status:* Fixed (8bf173c)

#### P17 — minor — Small gaps in the audit and in the outputs

*Where:* B10 ([plan:473](slice-f1b-implementation-plan.md#L473)); B12 ([plan:475](slice-f1b-implementation-plan.md#L475)); point 2.2-7 ([plan:332-340](slice-f1b-implementation-plan.md#L332)); D-F1b-9 ([plan:702-724](slice-f1b-implementation-plan.md#L702)); the section "How this is shown to an end user" ([plan:138-167](slice-f1b-implementation-plan.md#L138)); [method/membership.rs:66-72](../../../../crates/roym_core/src/method/membership.rs#L66).

*Problem.* (a) B10 lists a field `reading` and nothing says what it means. The fields of `AuthorityStatusView` are given only for `exchange.info`, not for `exchange.authority-states`. (b) B12 says a failed feed call "no longer sets `again`". It does not today either (see P3). (c) `check_issuer` is given the issuer of the answer. `StatusOutput.issuer_did` and `MembershipInfoOutput.issuer_did` are `Option`. The plan does not say that `None` is a mismatch. (d) `exchange.import` ends with one bounded drive. With remote authorities that drive makes outbound calls (up to 2 s) inside an owner call. The audit does not list it, and it does not say that the restored policy is not probed (its pins come from the bundle). (e) When `call_all` is busy or too large, `set-settings` answers `authority-unreachable`, which hides the cause. (f) The bullets for the end user use "node", "cache time" and "read": "Meera's node stays offline", "(Bob's cache time)". AGENTS.md asks for words a person who is not technical can follow.

*Fix.* (a) Define `reading` (a full read or a change pass is open) and write the output types in full. (b) Reword B12 and merge it with the P3 fix. (c) Write: an answer with no issuer, or another one, is a mismatch. (d) Add B16 for `exchange.import`. (e) Give the error a `data.reason` (`unreachable`, `busy`, `too-many`). (f) Use "Meera's guild cannot be reached" and "(the time Bob chose)".

*Status:* Fixed (8bf173c)

#### P18 — minor — Living-docs close-out misses a false sentence in AGENTS.md and the in-place marks in the EM doc

*Where:* section 9 ([plan:997-1021](slice-f1b-implementation-plan.md#L997)); AGENTS.md, the Roym paragraph under "Architecture"; the EM doc, EM-14 (:132), :296, :312, :326, :332; F1a review P15.

*Problem.* (a) Section 9 names the AGENTS.md sentence about `membership.changes` ("admits only a same-node sibling call"). The same paragraph has a second sentence that becomes false: "`exchange.drive` wakes every 60 s and on `membership.status` with a 5 s timeout, reads the own authority's changes feed under a 3 s budget". (b) D-EM-9 to D-EM-12 are in the EM doc, but the old rules stay in the body without a mark: EM-14's text ("a status row that could not be read again"), `exchange.add-authority` (:296), the per-row stale text and "F1a has no stale guard" (:326), the `authority_address` field (:312), and "the authority whose issuer is this installation's owner" (:332). F1a review P15 asked for an in-place mark such as "(replaced by D-EM-9)", and it was done for D-EM-5 to D-EM-7. A reader who reads only the body is told the old rule.

*Fix.* (a) Add the second sentence to the AGENTS.md item in section 9. (b) Add to S11: mark each replaced rule in place, naming those lines, as D-EM-5 to D-EM-7 were marked.

*Status:* Fixed (8bf173c)

#### P19 — minor — Size and helper gaps in the test files

*Where:* T2, T3 ([plan:878-879](slice-f1b-implementation-plan.md#L878)); section 7.4 table ([plan:956-969](slice-f1b-implementation-plan.md#L956)); [method/tests.rs](../../../../crates/roym_core/src/method/tests.rs) (776 lines); [common/roym_exchange.rs:58-82](../../../../crates/substrate/tests/common/roym_exchange.rs#L58) (`serve_exchange` fixes `status_cache_secs` at 900); [hub-helpers.ts](../../../../crates/substrate/tests/e2e/hub-helpers.ts) (690 lines).

*Problem.* T2 and T3 go to `roym_core/src/method/tests.rs`, which has 776 lines and is not on the oversized list. Two tests of about 20 lines each pass 800 and fail `check-file-lengths`. The folder `method/tests/` already has `exchange.rs` (298) and `membership.rs` (81) for these topics. T25 needs `status_cache_secs: 60`, but `serve_exchange` fixes it at 900, so the helper needs a parameter, and its other callers change. The size table lacks these files.

*Fix.* Put T2, T3 and the reader-type tests in `method/tests/exchange.rs` and `method/tests/membership.rs`. Add a `status_cache_secs` parameter to `serve_exchange` (or a second helper) and list its callers. Add the three files to the size table.

*Status:* Fixed (8bf173c)

### Also checked, nothing to change

- **The reader list holds at most 32 exchanges and each reader may call as often as it likes.** `membership.changes` sorts a whole change window in the guest on each call (backlog row at `deferred-backlog.md`, "sorts the change read in the guest"). With 32 readers the cost grows. This is acceptable for a list the operator keeps, and the first new backlog row of section 8 can say so.
- **`exchange.info` is open and now shows `address`, `last_ok_secs` and `stale`.** EM doc:539 already says the info lists the authorities with `last_ok_secs`. `last_error` stays local (D-F1b-6), which is right.
- **`membership` still makes no outbound call.** The reader list only reads and writes local rows.

## Plan review round 2 (fixes confirmed) — Claude Sonnet 5.5 (Claude Code), 2026-12-18

Plan reviewed: [slice-f1b-implementation-plan.md](slice-f1b-implementation-plan.md) after the fix commit `8bf173c` (1 426 lines), with the EM doc change in the same commit, on branch `feat/m08f-f1b-membership-status` at `5d020e70`. Checkout: the main checkout, not a git worktree. `git fetch` found no new commits. The owner asked me to verify the fixes, so this round follows the plan review rule for a later round: check each item marked Fixed, then read the whole plan again for new items.

**Summary:** 18 of the 19 items are confirmed fixed. P7 goes back to Open (major): the fix is right in content but puts the harness change in a step where it cannot pass. There are 3 new minor items (P20 to P22). **Open after this round: 4 (0 blockers, 1 major, 3 minor).** All 4 (P7, P20, P21, P22) fixed in `c3dc1da9`.

### The fixes, checked against the plan text and the code

| Item | Verdict | Where the fix is in the plan |
| --- | --- | --- |
| P1 | Fixed | D-F1b-13 (plain calls, policy order, stop at first `Valid`, 2 s rule inside a 4 s budget), point 2.2-17, D-F1b-3 (whole-batch busy falls back to plain calls), T12, T31. The skip rule it adds has gaps: P20 |
| P2 | Fixed | D-F1b-12 (`check_feed_page` and all bounds), D-F1b-2 (size cap before parse), T33, T34 |
| P3 | Fixed | D-F1b-3 (`ApplyOutcome { more, failed }`, failure is not a drive error, the rotation always advances), B12, T19 |
| P4 | Fixed | D-F1b-4 (`change_due` and `full_due` are separate, one request per authority in turn), T35. Small gap in T35: P22 |
| P5 | Fixed | D-F1b-14 (`listed_by`, per-call row map), point 2.2-15, T18 at 200 offerings and 8 authorities, section 7.4 stop value |
| P6 | Fixed | D-F1b-3 and D-F1b-5 (`AuthorityState::new(address, now)` sets `first_seen_secs` before the first call), T14, T30 (order of its steps: P20) |
| P7 | **Reopened** | Harness work is now named (S4, point 2.2-11), but S4 cannot pass. See below |
| P8 | Fixed | D-F1b-13 (`read_member_status` never writes `authority_state`), T12, T34 |
| P9 | Fixed | D-F1b-4 (5 s slack), D-F1b-5 and D-EM-9 (`max(STATUS_STALE_SECS, 2 × status_cache_secs)`), T25 and D-EM-11 at 150 s, Deviation 1 |
| P10 | Fixed | D-F1b-3 pseudo-code (stale refresh before and after the reads, rewrite last), D-F1b-5, T15 |
| P11 | Fixed | D-F1b-5 (views loaded once per guest call, the seven call sites named), S0 grep |
| P12 | Fixed | S1 and point 2.2-1 (`Single` / `Batch(n)` log, `fail_call_all`), T1, T12, T16, T19, T32 (setup gap: P21) |
| P13 | Fixed | D-F1b-10 (no env change, 70 s wait, `hub-helpers-synorg.ts`), S10, T27 |
| P14 | Fixed | D-F1b-1 (rule stated, message, Deviation 10, backlog row in section 8) |
| P15 | Fixed | B14, S8, T28 |
| P16 | Fixed | D-F1b-16 (`page_limit` 100 down to 10 and back), B18, T29 |
| P17 | Fixed | (a) `reading` in B10 and D-F1b-15, (b) B12, (c) point 2.2-7 and D-EM-10 ("or none"), (d) B16 and Deviation 15, (e) `data.reason` in B4, D-F1b-9 and D-EM-10, (f) the user bullets |
| P18 | Fixed | Section 9 (both AGENTS.md sentences, in-place marks with line numbers) and S11 |
| P19 | Fixed | T2, T3 and T36 in `method/tests/*.rs`, S9 and `serve_exchange` (caller gap: P22), the size table |

### What else was checked and found correct

- **Links.** I printed the target line of every distinct `#L` link again (about 55, including the new `synorg_exchange.ts:150` and `exchange_status.rs:317`). All point at the named code.
- **File sizes in section 7.4.** All numbers match: `native_wiring.rs` 195, `test_proxies.rs` 215, `fixtures_exchange.rs` 147, `exchange_status.rs` 750, `helpers.rs` 1 009, `common/roym_exchange.rs` 109, `method/tests.rs` 776, `method/tests/exchange.rs` 298, `method/tests/membership.rs` 81, roymctl `tests.rs` 778, `hub-helpers.ts` 690, `synorg_exchange.ts` 459. The two 10 % stop values are right (2 213 934 and 1 021 791).
- **EM doc.** Only D-EM-9, D-EM-10 and D-EM-11 changed in the fix commit. They now match the plan (the `2 ×` stale limit, `data.reason`, 150 s).
- **Facts the fixes rely on.** `check_answer_cap` exists ([remote_call.rs:50](../../../../crates/roym_exchange/src/app/remote_call.rs#L50)); `MAX_CARD_BODY_BYTES` exists in `card.rs`; the evidence caps 4, 4 and 8 match [membership.rs](../../../../crates/roym_core/src/membership.rs) (revocations use `MAX_EVIDENCE_CREDENTIALS`); T6 can use `wire_invoke_as` with a verified caller as the F1a test does; every doc file named in section 9 exists (the matrix is `docs/planning/traceability-matrix.md`); `serve_exchange` and `establish_synorg` exist as described.
- **Owner questions.** No new question. My round 1 views stand. D-EM-9 now carries the `2 ×` rule I asked for.

### P7 reopened — the harness change is in a step that cannot pass

*Where:* S4 ([plan:1115-1135](slice-f1b-implementation-plan.md#L1115)) and point 2.2-11 ([plan:364-386](slice-f1b-implementation-plan.md#L364)); S5 (set-settings with remote authorities, [plan:1137-1145](slice-f1b-implementation-plan.md#L1137)); S6 (remote publish-time read, [plan:1147-1150](slice-f1b-implementation-plan.md#L1147)); [fixtures_exchange.rs:120-147](../../../../crates/roym_web/tests/dual_build_parity/fixtures_exchange.rs#L120); [trust_fixtures.rs:70](../../../../crates/roym_web/tests/dual_build_parity/trust_fixtures.rs#L70); [synorg.rs:111-135](../../../../crates/roym_exchange/src/app/synorg.rs#L111).

*Problem.* The content is now right: `membership2`, a second app instance, a wire route with a verified caller, and helpers that seed more authorities. The order is not. S4 says `ensure_dir2_synorg` must name both `exchange2`'s own authority (`membership2`) and the primary authority, and that "every `exchange2` scenario must pass" at the end of S4. But at S4 the code is still F1a code. F1a `set_settings` refuses any authority that is not the sibling's own one with `authority-not-supported`, and `ensure_dir2_synorg` asserts that `exchange.set-settings` succeeds. Remote authorities are accepted only from S5. Also, the members of `exchange2` get their credentials from the primary authority (`issue_credential` runs on the primary). Until S6 adds the remote publish-time read, an exchange that lists `membership2` as its own authority does not admit them. The plan's own rule ("each step builds, and its tests pass, before the next starts", [plan:1069](slice-f1b-implementation-plan.md#L1069)) cannot hold.

*Failure case.* The implementer finishes S4 as written. Every parity scenario that calls `ensure_dir2_synorg` fails: `trust_sources.rs` (2 tests), `browse.rs`, `exchange_publish.rs` (3 tests). The implementer has to guess which later step to pull forward.

*Fix.* Keep S4 to changes that alter no existing scenario: the `hForeignAuthority` route in both proxies, the `membership2` service row (present but not yet used), the moved seed helpers and the new `fixtures_status.rs` helpers. Move the rewiring (`roym2` app instance, `exchange2`'s logical `membership` mapped to `membership2`, `ensure_dir2_synorg` naming both authorities, `exchange2` added to the primary readers) to the start of S6, after S5 and with the remote publish-time read. Tests of S5 that need a second authority (T13, T15, T18, T35) use the seeded rows from `fixtures_status.rs`; they do not need `membership2`. State at the end of S4 and S6 that the whole parity suite passes. (Other way: move D-F1b-9 and the remote publish-time read before S4. That makes S4 bigger and S5 smaller, so I do not recommend it.)

*Status:* Fixed (c3dc1da9)

### New findings

#### P20 — minor — The publish-time skip rule ("`last_error` is set") is not carried into the tests, and its reason word is missing

*Where:* D-F1b-13 ([plan:976-1004](slice-f1b-implementation-plan.md#L976)); T25 ([plan:1226](slice-f1b-implementation-plan.md#L1226)); T30 ([plan:1231](slice-f1b-implementation-plan.md#L1231)); B7 ([plan:531](slice-f1b-implementation-plan.md#L531)).

*Problem.* The fix for P1 skips an authority at publish time whenever its `last_error` is set, and `last_error` is cleared only by the next successful drive read. For `not-a-reader` this is a long state, not a 60 s one. Three things follow. (1) T25 says: before A adds B as a reader, B shows `not-a-reader`; after, A's owner publishes and is admitted. Right after `add-reader` the state still has `not-a-reader` (the next drive may be 60 s away), so the publish skips A's authority and is refused. (2) T30 says: `not-a-reader` from the start, then a publish-time row, then age the state. After the first drive wrote `not-a-reader`, no publish-time row can be made, because the authority is skipped. The publish must come before the first drive. (3) A skipped authority gives a verdict, but the plan does not say which `reason` word. The refusal lists each authority's verdict (EM-9), so the owner and the publisher will see it.

*Failure case.* The implementer writes T25 as it reads, and the test fails at the first publish. They then add a long wait or remove the skip rule, and P1's protection is lost.

*Fix.* In T25, poll `exchange.authority-states` until `last_error` is empty and `last_ok_secs` is set, then publish. In T30, publish first, then drive, then age the state. Name the reason word of a skipped authority (for example `authority-unreadable`) in D-F1b-13, B7 and T12. In section 9 (developer guide) say that members of an authority cannot publish to an exchange while that authority refuses the exchange's feed reads.

*Status:* Fixed (c3dc1da9)

#### P21 — minor — Tests that need a dead remote authority cannot save it, and T9 cannot make a whole batch fail

*Where:* D-F1b-9 step 4 ([plan:872-878](slice-f1b-implementation-plan.md#L872)); T9 ([plan:1210](slice-f1b-implementation-plan.md#L1210)); T31, T32 ([plan:1232-1233](slice-f1b-implementation-plan.md#L1232)); D-F1b-13 ([plan:987-988](slice-f1b-implementation-plan.md#L987)).

*Problem.* (a) `set-settings` refuses a new remote authority that does not answer (`authority-unreachable`). T31 and T32 both start from "a policy with … a dead remote one". They cannot get that policy through the method. (b) T9 is a parity test, and its list includes `data.reason` `busy` and `too-many`. A whole-batch failure can be made only by `TestHost::fail_call_all` (S1), not in the parity harness. (c) T31 uses one dead authority. After the first drive it has `last_error`, and publishes skip it, so T31 does not test the 4 s read budget against the guest's 5 s limit. That limit is the one place the plain-call design can still fail.

*Failure case.* The implementer cannot build T31 or T32 as written, or builds them with a store write that bypasses the check and does not say so.

*Fix.* (a) Say in T31 and T32: save the policy while the remote node is up, then stop it. (b) Move the `busy` and `too-many` cases of T9 to a `TestHost` unit test next to T12; keep `unreachable` in the parity test. (c) Add to T31 a second case: two remote authorities that were added and stopped before any drive, a publish that has to wait on both, and a check that the call ends in under 5 s on the WASM build.

*Status:* Fixed (c3dc1da9)

#### P22 — minor — Small gaps in the pseudo-code, the tests and the numbers

*Where:* as listed in each point.

*Problem and fix, one line each.*

- (a) D-F1b-3 pseudo-code ([plan:694](slice-f1b-implementation-plan.md#L694)): `again |= any authority still due at the end` can be read to include the own authority, which the pseudo-code calls "due (always)". Then `again` would be true on every drive and the wake would re-run it every second. Say "any remote authority".
- (b) T35 ([plan:1236](slice-f1b-implementation-plan.md#L1236)) says "within a stated number of drives" and states none. Give it: 8 authorities × 3 pages is 24 requests, which is 3 rounds of 8, so at most 2 drives.
- (c) T17 ([plan:1218](slice-f1b-implementation-plan.md#L1218)) expects `issuer-mismatch` for a feed answer with no `issuer_did`. In [method/membership.rs:105](../../../../crates/roym_core/src/method/membership.rs#L105) the field of `MembershipChangesOutput` is a plain `String`, so a missing field fails to parse and gives `bad-answer`. Only `StatusOutput` and `MembershipInfoOutput` have an optional issuer. Say so in point 2.2-7, D-F1b-6 and T17.
- (d) The step texts miss two tests the table assigns to them: S2 omits T36 ([plan:1105-1107](slice-f1b-implementation-plan.md#L1105)), S6 omits T34 ([plan:1147-1150](slice-f1b-implementation-plan.md#L1147)).
- (e) The header says "About 45 files change" ([plan:32](slice-f1b-implementation-plan.md#L32)); section 7.4 says "About 50". Use one number.
- (f) S9 says to add a `status_cache_secs` parameter to `serve_exchange` and update its callers in `roym_exchange_e2e.rs` ([plan:1178-1180](slice-f1b-implementation-plan.md#L1178)). `establish_synorg` in the same file ([roym_exchange.rs:97](../../../../crates/substrate/tests/common/roym_exchange.rs#L97)) also calls it, and many end-to-end tests call `establish_synorg`. Add a second helper (for example `serve_exchange_with_cache`) and leave the callers as they are.
- (g) The F1b row in status.md still says "not committed yet (the F1a close-out is still being finished)". The plan is committed (`fbbc25fc`). Correct the sentence when the author next edits the row.

*Status:* Fixed (c3dc1da9)

## Plan review round 3 (fixes confirmed) — Claude Sonnet 5.5 (Claude Code), 2026-12-18

Plan reviewed: [slice-f1b-implementation-plan.md](slice-f1b-implementation-plan.md) after the fix commit `c3dc1da9`, on branch `feat/m08f-f1b-membership-status` at `889ba8bb`. Main checkout, not a git worktree. I read the whole diff of the plan since round 2, and checked the new text against the code. I did not run any tests.

**Summary:** all 4 open items (P7, P20, P21, P22) are confirmed fixed. No new findings. **0 open (0 blockers, 0 major, 0 minor).**

### The fixes, checked

| Item | Verdict | Where the fix is in the plan |
| --- | --- | --- |
| P7 | Fixed | S4 now adds only the unused `membership2` row, the `hForeignAuthority` route and the seed helpers, and says the parity suite passes at the end of S4. S5 uses seeded rows and does not need `membership2`. S6 starts with the `exchange2` rewiring, after S5 (remote `set-settings`) and before the remote publish-time read. Point 2.2-11 matches. I checked that the new row needs no `helpers.rs` line: WASM instances are loaded from `SERVICE_ROWS` ([helpers.rs:763](../../../../crates/roym_web/tests/dual_build_parity/helpers.rs#L763), [:941](../../../../crates/roym_web/tests/dual_build_parity/helpers.rs#L941)), and the registry lines that need the move are used only from S6 |
| P20 | Fixed | `authority-unreadable` is named in D-F1b-13, B7, Deviation 11 and T12. T25 polls for `last_error` empty and `last_ok_secs` set before it publishes. T30 publishes before the first drive. Section 9 names the effect for the developer guide |
| P21 | Fixed | T31 and T32 save the policy while the node is up, then stop it. T31 has a second case with two stopped authorities and a 5 s check. T9 keeps only `unreachable`; `busy` and `too-many` move to the new T37 (`TestHost`, S5) |
| P22 | Fixed | (a) remote-only `again`, with a note for the own authority; (b) T35 says at most 2 drives; (c) changes feed missing issuer is `bad-answer`, optional issuer fields are `issuer-mismatch` (point 2.2-7, D-F1b-3, D-F1b-6, T17, Deviation 6); (d) S2 lists T36, S6 lists T34; (e) the file count is 50 in both places; (f) `serve_exchange_with_cache`, callers unchanged; (g) the status.md sentence is corrected |

### New items

None. The reorder keeps every test in a step that has what it needs: T9, T10, T13, T15, T21, T22, T30, T35 and T37 are in S5, T11, T12, T20, T24 and T34 are in S6, and the table and the step texts agree.


## Code review round 1 — Claude Opus 5.5 (Claude Code), 2026-12-18

Reviewed: [PR #452](https://github.com/syneroym/syneroym/pull/452), `git diff origin/main...9e9b91df` (28 commits, `fbbc25fc..9e9b91df`; 104 files). Checkout: the main checkout `/Users/pari/gitSyneroym/syneroym`, not a git worktree. `git pull` said "Already up to date". This is the first code review round, so there are no earlier R items to re-check.

**Summary:** 1 blocker, 3 major, 6 minor (R1 to R10). **10 open.**

### What was checked and found correct

- **CI.** `gh pr checks 452` on `9e9b91df`: the job "Lints, licenses & checks" fails in `cargo audit` (R1). Inside that job, nightly fmt and clippy passed; `cargo deny`, file lengths, lint suppressions, module layout, change docs, dependency versions, duplication, Hub UI tests and doctests were skipped after the failure. Test 1/6 to 6/6 and Playwright E2E had not run yet when I wrote this. CLA passes. So CI does not yet prove that the full suite passes. I ran no full suite and no `mise run verify`.
- **What I ran.** Locally: `cargo xtask check-file-lengths` (pass), `python3 .github/scripts/check-planning-refs.py` (pass), `cargo xtask check-change-docs` (fails only on an untracked, empty `docs/planning/changes/.claude/` folder in my checkout, not in the PR). Two temporary unit tests (R2, R3), both removed; the tree is clean. `cargo nextest list` for `syneroym-roym-core`, `-exchange` and `-web` gives 1 598 tests and for `roymctl` 264, which matches status.md.
- **Reader list (D-F1b-7, B1 to B3).** `membership.invoke` runs the wire table, then `readers::require_reader`, then dispatch. `membership.changes` admits `Caller::Internal`, and a `Caller::Verified(did)` only when `readers` has the key `did`; a read error refuses. A refused caller gets the same `-32013` as before, before its params are parsed (unit test with malformed params). The three new methods are routed `Owner` by exact name and are not in `WIRE_REACHABLE`. 32 rows, 64-byte labels, re-add replaces the label, `no-authority` without settings. The backup has a `readers` section and `SCHEMA_VERSION` 2. `membership` still makes no outbound call.
- **Batch helper and answer checks (D-F1b-2, D-F1b-6, D-F1b-12).** `call_many` makes no call for 0, a plain `call` for 1, `call_all` otherwise, and fills every slot on a whole-batch error. `parse_membership_answer` checks the 768 KiB cap before parsing and maps `-32013`, `no-authority` and other errors to code words. `check_feed_page` checks the issuer, the page size against the sent limit, evidence counts and envelope sizes, the clock-ahead bound, and that `next` moves forward and equals the last member. The publish-time read checks the issuer (absent is a mismatch), the evidence caps and the member DID, and writes no `authority_state`.
- **Targets (D-F1b-1).** `target_for` uses the sibling call for the own issuer and `CallTarget::Service(address)` otherwise. `own_membership_target`, `own_authority` and `authority-not-supported` are gone from `crates` and `apps`.
- **`set-settings` (D-F1b-9, B4).** Duplicate issuers are refused with `duplicate-authority` before `validate`. Own authorities keep the sibling `membership.info` check and give `not-own-authority`. Only remote authorities whose `(address, issuer_did)` pair is new are probed, in one `call_many`; `unreachable`, `busy`, `too-many` and `issuer-mismatch` refuse the whole save before any write. A label change makes no call (parity test counts proxy calls).
- **Publish-time admission (D-F1b-13, B7).** A fresh, valid row of a non-stale authority admits with no call. Then plain calls, own first and then policy order, stop at the first `Valid`. A stale authority gives `authority-stale`; one with `last_error` set, a failed read, or less than 2 s left of 4 s gives `authority-unreadable`. Open mode returns before the loop. The refusal keeps the F1a shape, verdicts in policy order.
- **Stale rule and views (D-F1b-5, D-EM-9).** `is_stale` uses `max(86 400, 2 × status_cache_secs)` from `last_ok_secs` or `first_seen_secs`. `AuthorityState::new` sets `first_seen_secs`. `refresh_staleness` runs before and after the reads and starts the policy rewrite on a flip. The window rules, the guard, `valid_pairs_for` and admission skip a stale authority. `exchange.info` shows `last_ok_secs` and `stale`, never `last_error`.
- **Drive (D-F1b-3, D-F1b-4, D-F1b-8, D-F1b-16).** The own authority is read alone and first in each round; remote work is planned one request per authority first, then a second pass, up to 8; whole-batch busy falls back to plain calls under the deadline; the rotation advances each drive; dropped authorities lose their rows and state; `page_limit` halves on `timed-out` and doubles on success. But see R3 for a failed authority, and R5 for the page caps.
- **The cursor rules (D-EM-6).** I compared `apply_change_page` and `apply_full_page` line by line with `read_one_change_page` and `read_one_full_page` on `main`. The rules are unchanged; only the call moved out, plus the code-word failures and the page counters. `apply_initial_page` now stores before it moves the cursor; that fix is recorded in the Deviations.
- **Search pairs.** A result now carries every valid pair (at most 2), not only the first. The shape of `memberships` does not change. This is in the Deviations with its reason.
- **Wire changes.** B1 to B18 are each in the plan or in the EM doc's Deviations: `exchange.info` `address` and `authorities`, `exchange.authority-states`, the reader methods, the new code words, `authority-unreadable`, `idempotent: false`, the category `cook`. `exchange.authority-states` is local only.
- **Change docs.** D-EM-9 to D-EM-12 match Q1 to Q4 of the plan (same numbers, same meaning) and sit in the EM doc. The replaced rules are struck through in place (EM-14, `exchange.add-authority`, `authority_address`, the stale text, the own-authority drive). The VX doc changes only the Test cells of VX-30 and VX-31. The EM doc stays `draft`; story 92 is in `demo:`.
- **Living docs and backlog.** AGENTS.md, the developer guide, the architecture, requirements and experience specs, TERMINOLOGY and demo.md are updated. The backlog has the five rows of plan section 8, the changed import row, the T18 row and the "refused feed cannot publish" row.
- **Sizes and rules.** No production file passes 800 lines; the oversized list changed only downward. No new `TODO`/`FIXME`. No planning reference in a comment. `roymctl` `--authority` parse and `serve` order match B14.

### Findings

#### R1 — blocker — CI fails: `cargo audit` reports three new wasmtime advisories

*Where:* [Cargo.toml:213-214](../../../../Cargo.toml#L213) (`wasmtime = "48.0.11"`, `wasmtime-wasi = "48.0.11"`, patch-pinned); CI run [50290403725](https://github.com/syneroym/syneroym/actions/runs/50290403725), job "Lints, licenses & checks", step "Run Lints, Audit & Licenses".

*Problem.* `rustsec/audit-check` fails on RUSTSEC-2026-0691, RUSTSEC-2026-0692 and RUSTSEC-2026-0693 (all wasmtime 48.0.11, published 2026-12-17). Patched versions: `>=48.0.12, <49.0.0`. F1b did not cause this; `main` has the same lock. But the job stops there, so the rest of its gates are skipped, and the PR cannot merge. 0692 is a guest-to-host memory corruption in Winch; the other two let a guest panic or abort the host.

*Failure case.* Any CI run on this branch (or on `main`) fails at the audit step, and `cargo deny`, the xtask checks, Hub UI tests and doctests never run.

*Fix.* Raise both pins to `48.0.12` (keep the `# patch-pin:` comment, and give the advisories as the reason), run `cargo update -p wasmtime -p wasmtime-wasi`, and check that every `wasmtime-*` crate in `Cargo.lock` moved together. Do not add an ignore to `.cargo/audit.toml`: a patched release exists. Then wait for the whole CI run, including the six test shards and Playwright, to pass on the new head.

*Status:* Fixed (0658cc85) — `cargo audit` passes and every `wasmtime-*` crate in `Cargo.lock` is `48.0.12`.

#### R2 — major — The stored listed window always starts at 0, so a timed suspension no longer moves its start

*Where:* [status_cache.rs:149](../../../../crates/roym_exchange/src/app/status_cache.rs#L149) (`let mut from = 0u64;`) and [:165](../../../../crates/roym_exchange/src/app/status_cache.rs#L165) (`from = from.min(win_from)`), in `listed_window_for`.

*Problem.* On `main` the union started from the first window (`fold(None, …)`), so `from` was the smallest start of the authorities' windows. Now `from` starts at 0, and `min(0, x)` is always 0. `membership::listed_window` gives a start after 0 when the member has a timed suspension (`from = until_secs` of the decision). That start is now lost. This is a change of D-F1a-6 that no plan step asks for. The `listed_by` choice at :172 is also made from this wrong `from`, and it picks the longest `until` even when that window has not started yet (D-F1b-14 says "valid at the rewrite time").

*Failure case.* Proved with a temporary unit test: a member with a credential to `now + 300` and a membership suspension until `now + 50`. `membership::listed_window` gives `(now + 50, now + 300)`. `listed_window_for` stores `((0, now + 300), Some(issuer))`. The host filter (`listed_from_secs <= now`) then passes this row during the suspension. The guard `listed()` still drops it, so the member is not shown, but each such row costs the guard's evidence checks and takes one of the `EXCHANGE_READ_LIMIT` (200) candidate slots. With enough suspended members, valid offerings fall past the read limit and the page and facets come back truncated or short.

*Fix.* Start from the first window again (for example `Option<(u64, u64)>` folded as on `main`, or `from = u64::MAX` and map "no window" to `(0, 0)`). Choose `listed_by` only among windows with `win_from <= now < win_until`, as D-F1b-14 says. Add the case above as a unit test in `status_cache/tests.rs`, plus one with two authorities where one window starts later.

*Status:* Fixed (3dac90a5) — the union folds from the first active window, `listed_by` is chosen only among windows active at the rewrite time, and `status_cache/tests/windows.rs` covers the suspended start, a later window, and an expired one.

#### R3 — major — A failed remote authority is called again in every later round and on every re-wake

*Where:* [rounds.rs:237-295](../../../../crates/roym_exchange/src/app/drive/rounds.rs#L237) (`pending_for`, `plan_remote_works`); [drive.rs:71-89](../../../../crates/roym_exchange/src/app/drive.rs#L71) (the round loop plans again each round); [rounds.rs:414-433](../../../../crates/roym_exchange/src/app/drive/rounds.rs#L414) (`any_remote_still_due`).

*Problem.* The plan's pseudo-code (D-F1b-3) plans "remote authorities that are due and not finished in this drive", and B12 says "a remote authority that fails is tried again at the next 60 s drive". The code plans each round from the stored state only. A failed call does not change `last_ok_secs`, so the failed authority stays due and is called again in rounds 2 to 5 whenever another authority has more work. `again` is then true because of that other authority, so the wake runs the next drive within about 1 s, and the failed authority is called again there too. Only the drive's own `again` ignores it (`failed_last`); the calls do not.

*Failure case.* Proved with a temporary `TestHost` test: authority A refuses every feed call, authority B answers a long full read (one member per page, `next` set). One `drive_until` ran 5 rounds, made 9 calls to A, and returned `again: true`. So A (for example an authority whose operator has not yet added this exchange as a reader, answering `not-a-reader`) gets about 9 calls per second while B catches up, from every exchange that lists it. With an authority that times out instead, each round costs a 2 s wave, and B gets only one round per drive.

*Fix.* Keep a set of authorities whose call failed in this drive and leave them out of `plan_remote_works` for the rest of the drive. For re-wakes, store the time of the last failed try (for example `last_error_secs`) and treat an authority with `last_error` set as not due until 60 s after it (the wake interval). Add both cases to `drive/tests.rs`: the call count to A in one drive is 1, and a second drive right after makes no call to A.

*Status:* Fixed (3dac90a5) — a failed authority is skipped for the rest of the drive and for 60 s after `last_error_secs`; `drive/tests.rs` checks one call in the drive, none in the next drive right away, and a retry after the wait.

#### R4 — major — The T18 stop value tripped, and the work went on without the owner's answer

*Where:* plan section 7.4 "Search cost" ("Stop and tell the owner if it passes 1 s on the WASM build"); [exchange_status_remote_load.rs:18](../../../../crates/roym_web/tests/dual_build_parity/exchange_status_remote_load.rs#L18) (`SEARCH_PAGE_BUDGET` 4 s); [deferred-backlog.md:717](../../deferred-backlog.md#L717); status.md F1b row.

*Problem.* T18 measured 1.4 to 1.6 s quiet and up to 2.9 s under load, against the 1 s stop value. The plan says to stop and ask. The implementer recorded it, raised the test budget to 4 s, and asked the owner in a backlog row and a Deviation, but the owner has not answered. A guest call has a 5 s limit, so 2.9 s under load leaves little room, and a 4 s test budget can still pass at 3.9 s. The deviation says the time is "mostly in ed25519 checks", so the `listed_by` fast path does not help the case with no valid row: there, each of the 200 hits still checks every authority's row (up to 1 600 evidence checks).

*Failure case.* A searcher's page on an exchange with 8 authorities and 200 matching offerings of non-members takes about 3 s on a busy node; one more slow step (a larger page, a slower machine) makes the guest call time out, and the search fails with no answer.

*Fix.* Ask the owner now, before merge. My recommendation: do not re-verify signatures in the search guard. A cache row is written only after `check_feed_page`, and its verdict is computed when the window is rewritten. Store the per-authority verdict window in the cache row at write time (`valid_from_secs`, `valid_until_secs`, synced with `listed_windows_synced`), let `listed()` and `valid_pairs_for` read those numbers, and keep the signature checks for the pairs actually sent (at most 2 per member on the 50-row page). Then set the test budget back near the plan's 1 s. If the owner accepts the current cost instead, write that answer in the EM doc's Decisions and keep the backlog row.

*Status:* Fixed (3dac90a5, f38a62bb) — cache rows store their verdict window and the search guard reads it; T18 measured 659.97 ms and 726.58 ms locally (about 0.7 s, under the 1 s stop value) and its budget is 1.5 s; the backlog row moved to Recently resolved in `a4fdaf68`.

#### R5 — minor — The page caps lock an authority for good, and they disagree with the row cap

*Where:* [feed.rs:237-264](../../../../crates/roym_exchange/src/app/status_cache/feed.rs#L237) (`check_page_limits`); the only resets are at the end of a pass ([:336](../../../../crates/roym_exchange/src/app/status_cache/feed.rs#L336), [:385-389](../../../../crates/roym_exchange/src/app/status_cache/feed.rs#L385), [:427](../../../../crates/roym_exchange/src/app/status_cache/feed.rs#L427), [:446](../../../../crates/roym_exchange/src/app/status_cache/feed.rs#L446), [:516](../../../../crates/roym_exchange/src/app/status_cache/feed.rs#L516)).

*Problem.* (a) When `full_pages` or `change_pages` reaches `MAX_FEED_PAGES_PER_PASS`, the page is refused, but the counter is never reset and the pass never ends. `full_read_started_secs` stays set, so every drive makes the same call again and refuses it, `reading` stays true, and `last_error` flips between `too-many-pages` and empty as the change reads succeed. Only removing and re-adding the authority clears it. (b) The page cap counts pages, but `page_limit` can drop to 10, so a full read of an honest authority with more than 10 000 members over a slow link hits the cap, though `MAX_CACHE_ROWS_PER_AUTHORITY` allows 50 000. (c) `too-many-rows` adds the whole page length to the stored row count, though most rows of a page update existing rows; an authority near 50 000 members is refused on pages that add nothing. (d) Each page runs a `paging::count` over the authority's rows.

*Failure case.* An authority with 12 000 members on a slow link: timeouts halve `page_limit` to 10, the full read stops at page 1 000 with `too-many-pages`, and from then on it is called and refused every drive. Rows of members that left are never deleted (the delete runs only at the end of a full read).

*Fix.* Bound a pass by members, not pages (for example `MAX_CACHE_ROWS_PER_AUTHORITY` members per pass). When a pass passes its bound, end it: record the code word, reset the counter and the cursor, and start over at the next `FULL_READ_INTERVAL_SECS` (full) or next due time (change). Count only new keys for `too-many-rows`, or check the count once per pass. Add a test that a refused pass is not called again in the next drive, and that it starts over later.

*Status:* Fixed (3dac90a5) — passes are bounded by `MAX_FEED_MEMBERS_PER_PASS`, a limited pass ends and defers its next due time, and only new keys count toward the row cap; `status_cache/tests/feed.rs` covers both and `drive/tests.rs` covers the retry delay.

#### R6 — minor — T31 does not show what the plan says it shows

*Where:* [roym_membership_remote_e2e.rs:216-298](../../../../crates/substrate/tests/roym_membership_remote_e2e.rs#L216) (`publishing_while_a_listed_authority_is_down_stays_fast_and_leaves_the_feed_read_working`); plan T31.

*Problem.* The plan says: a burst of publishes from many verified callers, publish-time reads take no `call-all` slot, and a concurrent drive still reads the live authority; second case, two remote authorities stopped before any drive, a publish waits on both and ends under 5 s. The test (a) sends all publishes from B's own owner through the local gateway, not from many verified callers over the wire; (b) checks the live authority only after the burst, not while it runs; (c) does not control the drive: if a drive already ran after the stop, both authorities have `last_error` set, the publish makes no call at all, and the "waits on both" case passes without any wait. The assertions (`< 5 s`, two `authority-unreadable`) hold in both cases.

*Failure case.* A change that makes the publish-time read wait 3 s on each dead authority (6 s) passes this test whenever a drive ran first, because no call is then made.

*Fix.* For the second case, stop both authorities before the first drive can read them (for example `status_cache_secs` large and the policy saved just before stop, then publish at once), and check that the publish really called them: the elapsed time is over the call timeout, or B's `authority-states` still shows no `last_error` for them afterwards. For the burst, publish from other nodes' services (verified callers) and run the drive check while the burst is in flight (`join` both). If that is too heavy for a substrate test, say in the EM doc's Test cell what T31 proves, and rely on T12 for the call kinds.

*Status:* Fixed (f38a62bb, a4fdaf68) — the burst joins the live-authority wait and the EM doc says what T31 proves and relies on T12 for verified-caller call kinds; the stopped-authority case is its own test and checks the publish waited and wrote no error. Proof: temporarily making the publish-time read skip calls made the new test fail with `the publish did not wait on a stopped authority: 42.068167ms`; the mutation was reverted.

#### R7 — minor — T13 and T35 are weaker than the plan, and the Deviation that says so is hard to read

*Where:* [exchange_status_remote_load.rs:25-76](../../../../crates/roym_web/tests/dual_build_parity/exchange_status_remote_load.rs#L25) (T35: `for _ in 0..3` × `drive_until_quiet(…, 8)`); [exchange_status_remote.rs:208-238](../../../../crates/roym_web/tests/dual_build_parity/exchange_status_remote.rs#L208) (T13); [EM doc:916](../../changes/roym-exchange-membership/change.md#L916).

*Problem.* T35 in the plan: every full read ends within at most 2 drives. The test allows up to 24 drives, and its comment says a drive can return `again: false` with rows still unread (a timed-out page). T13 in the plan: the cursor moves on each drive; the test does not check that. The Deviation says "up to 8 drives per round and up to 3 rounds", which uses "round" for the test's outer loop, not for a drive round, and does not say why 2 drives is not reached.

*Failure case.* A change that makes the drive stop one authority's full read after one page per drive still passes T35, because 24 drives are allowed.

*Fix.* Measure the real number of WASM drives T35 needs on CI and assert a bound close to it, with the reason in a comment (time budget, not rounds). Assert in T13 that `since_secs`/`after_member` of the authority state change on every drive that returns `again: true`. Rewrite the Deviation in plain terms: "T35 allows up to N drives because …; T13 checks …".

*Status:* Fixed (f38a62bb, a4fdaf68, CI follow-up) — T35 measured 2 drives locally and allows at most 8 because the 3 s budget can add drives on a loaded CI machine, while still rejecting the 24-drive one-page-per-drive regression; its helper allows up to 30 drives so the native build can settle under load. T13 asserts both cursors move on every drive that returns `again: true`; the Deviation is rewritten in plain terms. Proof: temporary one-round drives and a frozen change cursor made T13 fail with `the wasm cursor must move on drive 1 that returns again` and T35 fail with `the full reads took 3 drives`; both mutations were reverted.

#### R8 — minor — The `exchange.info` Deviation names a field that does not exist

*Where:* [EM doc:905](../../changes/roym-exchange-membership/change.md#L905); [method/exchange.rs](../../../../crates/roym_core/src/method/exchange.rs) `AuthorityStatusView`.

*Problem.* The Deviation says `exchange.info`'s `authorities` carry `address`, `issuer_did`, `label`, `last_ok_secs`, `stale`. `AuthorityStatusView` has no `address` (B9 and D-F1b-15 also have none). It also says "never an error", which reads as "`exchange.info` never fails"; it now answers `internal_error` when the state rows cannot be read. The meaning is "never `last_error`".

*Failure case.* A client developer reads the change doc, expects `authorities[].address`, and finds none.

*Fix.* Write `authorities` (`issuer_did`, `label`, `last_ok_secs`, `stale`), "never `last_error`". Check the developer guide's sentence on `exchange.info` for the same words.

*Status:* Fixed (a4fdaf68) — the Deviation lists `authorities` (`issuer_did`, `label`, `last_ok_secs`, `stale`) and says never `last_error`; the developer guide says the same.

#### R9 — minor — Inline paths in tests, and three copies of the page apply call

*Where:* [status_cache/tests/batch.rs:178-185](../../../../crates/roym_exchange/src/app/status_cache/tests/batch.rs#L178) (`crate::app::status_cache::AuthorityState::new`, `::apply_initial_page`, `::PageAsk`); [readers/tests.rs:148](../../../../crates/roym_membership/src/app/readers/tests.rs#L148) and [:156](../../../../crates/roym_membership/src/app/readers/tests.rs#L156) (`crate::app::invoke`); [apps/roymctl/src/commands/roym/tests.rs:778](../../../../apps/roymctl/src/commands/roym/tests.rs#L778) (`super::exchange::exchange_policy_for_info`). [rounds.rs:128-202](../../../../crates/roym_exchange/src/app/drive/rounds.rs#L128) and [:318-370](../../../../crates/roym_exchange/src/app/drive/rounds.rs#L318).

*Problem.* AGENTS.md "Mandatory Import Cleanup": types by `use`, functions through their parent module, no inline chains with several `::`. The lines above break it. Also, `run_own_round` and `run_remote_round_with_slots` each build a `PageAsk` and call `apply_initial_page`, `apply_change_page` or `apply_full_page` in three near-identical blocks (six in all). That is the same shape the plan's R32 row wanted removed.

*Failure case.* None at run time; the next change to `PageAsk` or to one apply function has to be made in six places.

*Fix.* Import `AuthorityState`, `PageAsk` and `status_cache` (call `status_cache::apply_initial_page`), `app` (call `app::invoke`), and `exchange` in the roymctl test. Add one `apply_page(kind, …)` in `feed.rs` that matches on `FeedPage` and calls the right apply function, and use it in both places.

*Status:* Fixed (3dac90a5, 1e2a7092) — inline paths import their module and types, and `apply_page` with `PageWork` is the one page apply call in both rounds.

#### R10 — minor — The status.md row leaves the implementer column empty

*Where:* [status.md:15](status.md#L15), the F1b row.

*Problem.* Step is "Implemented", but the "Implemented by" column is "—". The text says "Implemented by Claude Sonnet 5.5 (Claude Code) … steps S5 to S10". Steps S0 to S4 (`777f3769..e2c591d5`) have no tool trailer; the review prompt names DeepSeek v4.1 Flash as the author. session-strategy.md says every row records the tool for each job.

*Failure case.* A reader of status.md cannot tell which tool built which steps.

*Fix.* Fill the column with both tools and the steps each did (for example "DeepSeek v4.1 Flash (OpenCode) S0 to S4; Claude Sonnet 5.5 (Claude Code) S5 to S10"), after the owner confirms who built S0 to S4.

*Status:* Fixed (a4fdaf68) — the Implemented by column reads `DeepSeek v4.1 Flash (OpenCode) S0 to S4; Claude Sonnet 5.5 (Claude Code) S5 to S10`.

## Code review round 2 — Claude Opus 5.5 (Claude Code), 2026-12-18

Reviewed: the round 1 fixes in `0658cc85`, `3dac90a5`, `1e2a7092`, `f38a62bb`, `a4fdaf68` and `4a7f2812`, as `git diff 3f8a1c70..4a7f2812`, and the code they touch. Also the owner's follow-up commit `0f97eba8` (T35 bound), which was made during this review and is not pushed yet. [PR #452](https://github.com/syneroym/syneroym/pull/452). Checkout: the main checkout, not a git worktree.

**Summary:** R1 to R10 are confirmed fixed in the code. R7 is confirmed for T13 and the Deviation text. Its T35 part made CI fail (R11), and the follow-up `0f97eba8` makes the bound too loose to catch a one-round drive (R12). 2 new findings: 1 blocker (R11), 0 major, 1 minor (R12). **2 open.**

### Round 1 items, confirmed

- **R1.** `Cargo.toml` pins `wasmtime` and `wasmtime-wasi` to `48.0.12` with the three advisories in the `# patch-pin:` comment. All 15 `wasmtime-*` entries in `Cargo.lock` are `48.0.12`. There is no new ignore. CI "Lints, licenses & checks" passes on `4a7f2812`.
- **R2.** `listed_window_for` ([status_cache.rs:187](../../../../crates/roym_exchange/src/app/status_cache.rs#L187)) folds an `Option<(u64, u64)>` from the first window, so a timed suspension keeps its start. `window_for_authority` drops windows that already ended. `listed_by` is chosen only among windows with `from <= now < until`. `tests/windows.rs` covers the suspended start, a later window and an ended one.
- **R3.** A failed authority goes into `failed_this_drive` and `plan_remote_works` skips it for the rest of the drive. `fail_page` sets `last_error_secs`, and `in_retry_backoff` ([feed.rs:132](../../../../crates/roym_exchange/src/app/status_cache/feed.rs#L132)) keeps it out of `pending_for` and `any_remote_still_due` for `FAILED_AUTHORITY_RETRY_SECS` (60 s). So a drive does not answer `again: true` only because of an authority that waits. A new authority whose first call fails is saved, so it is not "new" on the next drive. `drive/tests.rs` checks 1 call in the drive, 0 in the next drive, and 1 more after the wait.
- **R4.** Each cache row stores `valid_from_secs`, `valid_until_secs` and `intent_suspensions`, computed by `membership::listed_window_summary` when the row is written: by the feed, by a full read and by the publish-time read. `listed()` ([status_cache.rs:257](../../../../crates/roym_exchange/src/app/status_cache.rs#L257)) reads only those numbers. The old guard passed no categories or areas, so it never checked scope. The new guard gives the same answer: credential choice, revocation, membership and offering suspensions, and expiry. `valid_pairs_for` still checks the evidence of the pairs it sends. On CI, T18 passed under its 1.5 s page budget. The backlog row is in "Recently resolved".
- **R5.** A pass is bounded by `MAX_FEED_MEMBERS_PER_PASS` members. `finish_limited_pass` ([feed.rs:249](../../../../crates/roym_exchange/src/app/status_cache/feed.rs#L249)) resets the cursor and counters, sets `last_ok_secs`, and moves the next try to the normal due time. So a limited authority is neither stuck nor called on every drive. `rows_counted` is counted once per pass and grows only for new keys. An update of an existing row is still stored at the cap. `tests/feed.rs` covers both.
- **R6.** T31's burst runs together with the wait for the live authority's read. The stopped-authority case is its own test. Both authorities are stopped before any drive, and the publish must take at least 1.5 s and write no error state. The author's mutation proof shows that the lower bound catches a publish that skips the calls. The EM doc's EM-13 row and Deviation say what T31 proves and point to T12 for verified-caller calls.
- **R7.** T13 asserts that both cursors move after every drive that answers `again: true`, on both builds. The Deviation is plain now. For the T35 bound, see R11 and R12.
- **R8.** The `exchange.info` Deviation lists `authorities` (`issuer_did`, `label`, `last_ok_secs`, `stale`) and says "never `last_error`". The developer guide matches.
- **R9.** The inline paths in `batch.rs` tests, `readers/tests.rs` and the roymctl test are imports now. `apply_page` with `PageWork` replaces the six copies in `rounds.rs`. For the full page, `asked_since` is 0, as before.
- **R10.** The "Implemented by" column reads `DeepSeek v4.1 Flash (OpenCode) S0 to S4; Claude Sonnet 5.5 (Claude Code) S5 to S10`.

### Also checked

- **CI.** `gh pr checks 452` on `4a7f2812`: lints, Playwright E2E, Test 1/6 to 4/6, Test 6/6 and CLA pass. **Test 5/6 fails** in 3 of 3 tries at T35, so the CI Pipeline fails (R11). The other remote-status tests pass on CI: T18 (`a_search_page_over_two_hundred_offerings_…`), the `exchange_status_remote` scenarios, both `roym_membership_remote_e2e` tests and the new unit tests.
- **Tests I ran.** `cargo nextest run` on `roym-core`, `roym-exchange` and `roym-membership`: 1 019 passed. `dual_build_parity exchange_status_remote`: 13 passed (T35 in 8.5 s). The WASM artifacts were built after `3dac90a5`. T35 at `0f97eba8`: 1 passed (7.1 s). I changed no code.
- **Old cache rows.** A row written before `3dac90a5` has a zero window. It is rewritten only when its evidence changes, so such a member stays out of search until then. This needs no migration, because the product is not released. A node with old test data needs a fresh exchange.

### Findings

#### R11 — blocker — CI fails at T35 on the reviewed head

*Where.* [exchange_status_remote_load.rs](../../../../crates/roym_web/tests/dual_build_parity/exchange_status_remote_load.rs) (`eight_authorities_with_many_members_settle_and_then_make_no_call_parity`) at `4a7f2812`. CI run 50303572812, job "Test 5/6".

*Problem.* The R7 fix set T35's bound to the 2 drives measured locally, with at most 4 drives in each `drive_until_quiet` call. On CI the test takes 15 to 25 s, against 7 to 9 s locally. It failed in all 3 tries. Two tries failed with `native drive did not settle in 4`. One failed with `wasm drive did not settle in 4: {"result":{"again":false,"rounds":1}}`, which means 4 drives answered `again: true` first. Round 1 asked to measure the bound on CI, not locally.

*Failure case.* Every CI run on a loaded runner fails Test 5/6, so the PR cannot merge.

*Fix.* `0f97eba8` raises the bound to 8 WASM drives and lets the helper run up to 30 drives. That should pass on CI, but it is not pushed yet. Push it and wait for a full green CI run on the new head. Change the bound as R12 says, if possible in the same push.

*Status:* Fixed (0f97eba8) — pushed, and `04d68c1c` adds the R12 rounds check.

#### R12 — minor — At 8 drives, T35 no longer catches a drive that stops after one round

*Where.* [exchange_status_remote_load.rs:39-54](../../../../crates/roym_web/tests/dual_build_parity/exchange_status_remote_load.rs#L39) at `0f97eba8`. The R7 status line in this file. The T35 Deviation at [change.md:917](../../../changes/roym-exchange-membership/change.md#L917).

*Problem.* Eight authorities with three pages each make 24 calls, sent in three waves of 8. A drive that runs only one round reads one wave, so it settles in 3 drives. The test's own comment and the Deviation say the bound catches "a regression that reads one page per drive (24 drives)". But the regression that matters here is a drive that stops after one round, so `MAX_DRIVE_ROUNDS` or the round loop is broken. The R7 status line still names the proof "T35 fail with `the full reads took 3 drives`". With a bound of 8, that same mutation now passes. A drive count cannot tell a slow machine from a broken loop.

*Failure case.* A change makes `drive_until` stop after the first round, for example a wrong `did_work` or a wrong loop condition. T35 still passes with 3 drives. Only T13 might notice, and T13 checks that the cursor moves, not that rounds run.

*Fix.* Bound the rounds, not the drives. `drive_until_quiet` already records each drive's answer and time. Assert that a WASM drive which answers `again: true` either ran at least 2 rounds or used at least 1 s, because only then can its budget have stopped it. Keep a loose drive bound (8) as a guard against hangs. Then run the one-round mutation again and record the new failure message in the R7 or R12 status. Fix the "24 drives" sentence in the test comment and in the Deviation.

*Status:* Fixed (04d68c1c) — T35 now asserts that a WASM drive which answers `again: true` ran at least two rounds or spent at least one second, keeps the 8-drive hang guard, and the comment and Deviation are corrected. Proof: temporarily setting `MAX_DRIVE_ROUNDS = 1` made the test fail with `wasm drive 1 answered again after 1 round(s) in 851.277917ms`; the mutation was reverted.

## Code review round 3 — Claude Opus 5.5 (Claude Code), 2026-12-19

Reviewed: the round 2 fixes in `0f97eba8`, `04d68c1c` and `c74aa181`, as `git diff 4a7f2812..c74aa181`, and the code they touch. [PR #452](https://github.com/syneroym/syneroym/pull/452). Checkout: the main checkout, not a git worktree. The three commits match `origin`.

**Summary:** R11 and R12 are confirmed fixed. No new findings. **0 open (0 blockers, 0 major, 0 minor).**

### Round 2 items, confirmed

- **R11.** `gh pr checks 452` on `c74aa181` (run 50321654473): lints, Test 1/6 to 6/6, Playwright E2E, CLA and the CI Pipeline pass. T35 passed on its first try in 29.2 s, with no retry. T18 passed in 78.2 s under its 1.5 s page budget.
- **R12.** T35 now drives the WASM build itself. Every drive that answers `again: true` must report `rounds >= 2` or a time of at least 1 s. The 1 s matches the code: `has_time_for_call` starts a call only when `DEFAULT_SOURCE_TIMEOUT_MS` (2 000 ms) fits in the 3 000 ms `DRIVE_WORK_MS`. So a drive with 1 round and less than 1 s spent stopped for another reason. The 8-drive bound on WASM and the 30-drive bound on native only guard against a hang. The test comment and the Deviation at [change.md:917](../../../changes/roym-exchange-membership/change.md#L917) no longer name 24 drives. The author's mutation proof (`MAX_DRIVE_ROUNDS = 1` gives `wasm drive 1 answered again after 1 round(s) in 851.277917ms`) shows that the check catches a one-round drive on a quiet machine.

### Also checked

- **Tests I ran.** `dual_build_parity exchange_status_remote` at `c74aa181`: 13 passed, T35 in 7.6 s. I changed no code.
- **A limit of the check, not a finding.** On a machine so slow that one round takes 1 s, the rounds check cannot see a one-round drive. The quiet-machine run catches it. Also, if a feed call times out during T35, that authority waits 60 s (R3), the drive answers `again: false`, and the 2 000-row assert fails. That would be a flaky failure, not a code bug. It did not happen on CI. If it shows up, give the parity harness a longer call timeout before you loosen the assert.
