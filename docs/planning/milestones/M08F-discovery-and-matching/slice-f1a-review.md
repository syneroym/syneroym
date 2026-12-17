# M08F slice F1a — review

*Reader: the developer who fixes the F1a implementation plan, the developers who build F1a, and the project owner. This file holds the review findings for slice F1a. Plan review findings are P1, P2, …. Code review findings are R1, R2, …. Ids are never renumbered. Every item has a status: `Open`, `Fixed (<sha>)`, `Rejected: <reason>` or `Deferred: <backlog link>`.*

## Plan review round 1 — Claude Sonnet 5.5 (Claude Code), 2026-12-16

Plan reviewed: [slice-f1a-implementation-plan.md](slice-f1a-implementation-plan.md) (written by Claude Opus 5.5, 1 202 lines), on branch `feat/m08f-f1a-split-directory` at `c68d9b6d`. The code facts are checked on that commit. Its code is the same as `main` at `263142aa` (the branch changes only docs).
Checkout: the main checkout `/Users/pari/gitSyneroym/syneroym`, not a git worktree. `git pull` said "Already up to date".
This is round 1, so there are no earlier items to re-check.

**Change docs.** The prompt lists `roym-exchange-membership` (the "EM doc") and `roym-value-exchange` (the "VX doc"). I read both. [task.md](task.md) also names `roym-intent-matching`, `roym-intents` and `roym-agreements` for the M08F program. I read the parts of those three that touch F1a. None of them defines a criterion that F1a builds (the inbox, wants and refusals belong to F2 and F4). So no criterion is missing from the plan. The owner may still want to add them to the prompt's list for later slices.

**Summary:** 0 blockers, 7 major, 7 minor (P1 to P14). All 14 fixed in `8c06511e` by Claude Opus 5.5 (Claude Code); P2, P4 and P11 with a change to the proposed fix (see each status). P1, P2 and P4 change the EM doc's design and are recorded there as D-EM-5 to D-EM-7.

### What was checked and found correct

- **The code links in the plan.** I printed the target line of each of the 60 distinct `#L` links. Each one points at the named code, or within one or two lines of it (for example `publication_ops.rs:316` is a blank line inside the loopback block that spans 316 to 327, and `app.rs:112` is blank). No link points at the wrong function.
- **The file-size table (section 7.4).** The numbers are right: `runtime/roym.rs` 715, `helpers.rs` 1 145 (capped), `dual_build_parity/directory.rs` 981 (capped), `trust_harness.rs` 800, `contract.rs` 765, `common/roym.rs` 795, `fixtures.rs` 762, `publication_ops.rs` 685, `search_ops.rs` 682, `federated_query/tests/helpers.rs` 572, `screens/directory.ts` 725. `contract.rs` has 39 directory rows today. There are 45 `directory_*` shape files.
- **Q2 (a), the sibling call is local.** A call from one service to another in the same app instance arrives as `Internal` in both builds (`InvocationOrigin::Local` becomes `CallerOrigin::Internal`), so `membership.changes` and `membership.status` can admit only `Internal` and still be reached by `exchange`. `admit::require_internal` and `admit::admit` are as the plan describes ([admit.rs](../../../../crates/roym_core/src/admit.rs)).
- **The wake path.** The wake worker ticks every second ([wake.rs](../../../../crates/substrate/src/runtime/wake.rs)). A wake event is app-instance wide and cross-service (`transaction` already wakes on `conversation.message`) and is matched by event `kind` only. So "an event wakes the exchange within 5 s" (EM-12) is reachable. The limits in `WakeSpec` are as the plan says: `every_secs` 5 to 86 400, at most 8 event kinds, `timeout_ms` up to 30 000 (see P1 for what that number does not buy).
- **The feed read orders (D-F1a-4).** The data layer returns rows in `id` order only, with an `id > cursor` cursor ([data-layer.wit](../../../../crates/wit_interfaces/wit/data-layer.wit), [query.rs](../../../../crates/data_db/src/sqlite/query.rs)). It has a numeric index and a `$gte` filter. So the full read by `member_did` and the change read with a guest-side sort both work, and plan point 2.2-1 is right that there is no server-side sort.
- **The events.** Events are in memory (window 10 000 events or 24 hours) and the feed is owner-only, so a member DID as event subject does not leak. `AppEvents::record_event` is used the same way by `emit_card_event` ([cards.rs](../../../../crates/roym_transaction/src/app/cards.rs)).
- **`ROYM_BINDINGS`.** The test that compares it with the manifest exists (T31). The route table has no prefix collision for `trust.` and `membership.`. The `check-roym-deps` list in `xtask` needs the three new crates, and the plan lists it.
- **The backlog rows** named in section 8 all exist.
- **The owner decisions.** Q1 to Q5 in the plan match D-EM-1 to D-EM-4 in the EM doc. The Tasks rows for F1a and F1b in the EM doc (EM doc:843-844) match the plan's move of EM-17 and part of EM-13.
- **Parity harness.** It has `native_event_bus` and an `events.rs` scenario for `conversation.message`. This matters for P12.

### Owner questions: reviewer view

All five questions are already decided. I give a view on each decision. I raise no new owner question.

- **Q1 (two PRs: parts 1 and 2 in PR 439, part 3 in a second PR).** Agree. The survey of about 120 files makes one PR too large. Inside PR 439 the order of S8 and S9 must be fixed first (P7), because S8 as written does not build alone.
- **Q2 (a), a sibling call to `membership`.** Agree. The call arrives as `Internal` in both builds. The EM doc's text must say it (the plan's deviation 1 does).
- **Q3 (a), a publish-time read of a missing row.** Agree with the aim: a member who gets a credential can publish at once, as today. But the read must be metered and must not write rows for strangers. Without that it is a write path open to every verified caller (P3).
- **Q4 (a), `check-status` in F1a.** Agree. The old method has no issuer to judge with after the pin goes, so the replacement belongs in the same slice.
- **Q5 (a), drop `open_to` and `extension`.** Agree. No Hub or `roymctl` caller sent them. Add the backlog row, and remove the scenario that tests them (the plan says so for `directory_extension.rs`).

### Findings

#### P1 — major — The drive's time budget is longer than a guest may run

*Where:* D-F1a-6 ("`exchange.drive` … Start no new round after 20 s", [plan:647](slice-f1a-implementation-plan.md#L647)), B17 ([plan:512](slice-f1a-implementation-plan.md#L512), "timeout 30 s"), `exchange.import` ([plan:686](slice-f1a-implementation-plan.md#L686)); [sandbox.rs:68](../../../../crates/core/src/config/sandbox.rs#L68); [service.rs:109](../../../../crates/app_supervisor/src/service.rs#L109); [saga/types.rs:23](../../../../crates/async_queue/src/saga/types.rs#L23).

*Problem.* The plan lets one drive run up to 5 rounds and start no new round after 20 s. It sets the wake `timeout_ms` to 30 000. But every guest dispatch in the WASM build is stopped by a wall-clock epoch of `dispatch_epoch_timeout_secs`, which is 5 s by default. The `timeout_ms` of a wake or a schedule does not extend it. The code says so in its own comments: "a budget above the guest's own `dispatch_epoch_timeout_secs` (5s) buys no extra work". The existing drives do not use a time limit. They use a count (`MAX_DRIVE_CONVERSATIONS` = 8, [drive.rs:22](../../../../crates/roym_transaction/src/app/drive.rs#L22)). The native build has no epoch, so the two builds would also behave differently.

*Failure case.* The own authority has 5 000 members and the exchange starts with an empty cache. One round reads a page of 100 members. For each one it writes a cache row and then calls `rewrite_listed_windows`, which reads every index row of that member and rewrites it ([search_ops.rs:580](../../../../crates/roym_directory/src/app/search_ops.rs#L580)). A page that takes more than 5 s traps the guest in the middle of the page. The cursor is saved only after the page, so the next drive starts at the same page and traps again, for ever. The same holds for `exchange.import`, which runs a full read to its end in one call. Both builds pass in the parity harness (native has no epoch), so no test would show it.

*Fix.* (1) Bound one drive by work and by time: stop after about 3 s measured with `clock::now_ms()` (it exists), and save the cursor after each page, never only at the end of the call. (2) Size a page by work, for example at most 20 members rewritten per round when a member has many index rows, or stop at the time bound inside a page and save the cursor at the last member done. (3) In `exchange.import`, read at most one page or one time slice, and leave the rest to the drive. Then change T29 so that "lists again" means "after the drive has run", not "in the same call". (4) Keep `timeout_ms` at or below 5 000 so the manifest does not promise more than the sandbox gives. (5) Add a test on the WASM build with a cache of several thousand members that checks the drive makes progress over several calls. (6) The EM doc has the same numbers ("drive's order and time"). Record the change as a deviation.

*Status:* Fixed (8c06511e). D-F1a-6 "The time bound": the drive stops starting new work after 3 s (`DRIVE_WORK_MS`), checks after each member, and saves its cursor after each page and when it stops; `exchange.import` runs one bounded drive. Fix (4) changed: the wake's `timeout_ms` is 5 000 (not 10 000 like the other two drives), so the manifest promises no more than the sandbox gives. T29 changed, T54 added (3 000 members, WASM build). EM doc: D-EM-5, deviation 9.

#### P2 — major — The feed cursor has no rule for how it moves, so a change can be missed

*Where:* D-F1a-4 ([plan:605](slice-f1a-implementation-plan.md#L605)) and D-F1a-6 (`authority_state` has `since_secs`, `after_member`, `full_after_member`; no rule); EM doc:272 and :318 (the reader asks "from `since_secs - 60`"); T10 ([plan:1001](slice-f1a-implementation-plan.md#L1001)).

*Problem.* The EM doc says the reader asks again from its last seen time minus 60 s, and that this loses nothing when a clock steps back a little. The plan does not copy that rule. It never says what the reader stores after the last page (`next` is absent), what `since_secs` and `after_member` become, or what happens after the first full pass, after a `reload`, or when a drive stops in the middle of a pass.

*Failure case.* A reader stores `(T, last_member)` after its last page. In the same second T the authority writes a credential for a member whose DID sorts before `last_member`. The reader's next call starts after `(T, last_member)` and skips that member. It stays skipped until the 24-hour full read. The member is shown as not admitted, or (worse) a revocation is not seen for up to 24 hours. T10 tests only the paging inside one read. It does not test two reads in the same second. The event-woken drive makes this case likely: two credentials issued together for two members wake the drive twice in the same second.

*Fix.* Write the rule in D-F1a-6: after a complete pass the reader stores `since_secs = max(seen updated_at_secs) - 60` and `after_member = None`. During a pass it stores the `next` it was given. After a `reload` or at the start of a full read it sets `since_secs = 0`, and moves back to the change cursor when the full read ends. Skip the cache write and the index rewrite when the evidence did not change, because the 60 s overlap makes every read return the same members again. Add a test with two reads in the same second and a smaller `member_did` written between them.

*Status:* Fixed (8c06511e). D-F1a-6 "The cursor rule". One change to the proposed fix: the next pass starts at the first page's `answered_at_secs` minus 60 s, not at the largest seen `updated_at_secs` minus 60 s. The largest seen time can be more than 60 s past a write in the cursor's second when a pass spans several drives. The full read deletes only rows it did not return and that were last read before it started. Unchanged evidence skips the index rewrite (and the authority keeps `updated_at_secs` for an unchanged write, D-F1a-5). T53 added, T10 extended. EM doc: D-EM-6, deviation 10.

#### P3 — major — The publish-time read is an unmetered write path for any verified caller

*Where:* Q3 (a) and S9 ([plan:232](slice-f1a-implementation-plan.md#L232), [plan:908](slice-f1a-implementation-plan.md#L908)); [publication_ops.rs:204](../../../../crates/roym_directory/src/app/publication_ops.rs#L204) (`require_member`) and [:217](../../../../crates/roym_directory/src/app/publication_ops.rs#L217) (`check_rate_limit`).

*Problem.* In `publish` the member check runs before the rate limit, and only accepted publishes are counted in `publication_log`. A refused publish costs the caller nothing today, because the check reads a local row. After F1a the same check makes a sibling call to `membership.status` and writes a `status_cache` row for the publisher. The plan also says the read happens when the row is "missing or older than `status_cache_secs`". The row's `read_at_secs` is set only when the feed returns the row, and the change feed returns only changed members. So a member whose status is stable looks stale again after `status_cache_secs`, and every publish of theirs reads again, unless the publish-time read also sets `read_at_secs` (the plan does not say it does).

*Failure case.* A verified peer signs an offering with a fresh `did:key` for each call. Each call is refused with `not-admitted`, is never counted, and still costs one sibling call (up to 16 signature checks inside `membership.status`) and one new cache row, with empty evidence. The cache grows without limit, and the 30-day prune rule covers only the authority's own rows, not the exchange's.

*Fix.* (1) Do the publish-time read after `check_rate_limit`, and count a refused publish in the limit, or use a separate small counter for it. (2) Read only when the row is missing, or when the authority's `last_ok_secs` is older than `status_cache_secs`; do not use the row's own `read_at_secs` for this. (3) Do not store a row from a publish-time read when the evidence is empty, or cap the number of such rows and delete them at the end of the drive. (4) Say that a publish-time read sets `read_at_secs`. (5) Test it: 100 refused publishes for fresh DIDs write no more than the cap and are counted against the limit.

*Status:* Fixed (8c06511e). D-F1a-6 "The publish-time read": admission runs after `check_rate_limit`, and a refused publish is counted in the publication log (the EM doc already said it counts, EM doc:316). The read happens when the publisher's row is missing or empty, or the authority's `last_ok_secs` is absent or older than `status_cache_secs`; never by the row's own `read_at_secs`. An empty answer is not stored. Note: the limit counts the verified caller (`published_by`, `publication_ops.rs:328`), so a fresh signing key per call does not get around it. T55 added; audit B13.

#### P4 — major — The client's pair check has no cap, so a hostile exchange can make `find` trap

*Where:* D-F1a-2 ([plan:543](slice-f1a-implementation-plan.md#L543), steps 1 to 3 of the label function); T7 ([plan:998](slice-f1a-implementation-plan.md#L998)) and T9 ([plan:1000](slice-f1a-implementation-plan.md#L1000)); F0 review P1 ([slice-f0-review.md](slice-f0-review.md)).

*Problem.* The label function evaluates every pair of a member whose issuer is trusted. A member's evaluation checks up to 4 credentials and 8 decisions, each a signature check. The plan caps the envelope checks (70) but not the pair checks. It also says "at most one pair per member" only for the plan's own exchange (D-F1a-6, "in F1a that is at most one pair per member"). A hostile or buggy exchange is not bound by this.

*Failure case.* The person trusts 16 authorities (the plan's maximum). A hostile exchange puts 16 pairs on each of 70 results, one for each public issuer DID (DIDs of trusted authorities are public). That is 1 120 evaluations of up to 16 signature checks each. The measurement in the EM doc (fact 22) put 80 results with one full evidence each at about 73 % of the instruction budget of one WASM call. So `find` runs out of fuel and traps, and the person's find is denied for as long as that exchange is in the source list. Even with honest exchanges, two pairs per member (F1b) doubles the arithmetic of EM doc fact 22.

*Fix.* (1) The client keeps at most 2 pairs per member, after removing duplicates by `(member_did, issuer_did)`, and prefers a trusted issuer. (2) Add a cap on evaluations for one `find` (for example 160). A result that would pass the cap gets `NoCredential`-like label `unchecked`, or is left out; say which. (3) T9 must include a hostile page with pairs for all trusted issuers, and check the find completes and the remaining labels are right. (4) Update the F0 fact-22 arithmetic in the EM doc for 2 pairs.

*Status:* Fixed (8c06511e). D-F1a-2 label rules: duplicates removed by `(member_did, issuer_did)`; at most 2 trusted pairs verified per member, stopping at the first `Valid`; at most 70 pair checks per find (`MAX_PAIR_CHECKS`). Past the cap a result gets the existing verdict `Unknown { reason: "check-limit" }`, so no new label kind. A hostile page then costs at most 70 evidence plus 70 envelope checks, below the 80 of fact 22. T5 and T9 (hostile case) extended. EM doc: D-EM-7, deviation 11.

#### P5 — major — "Each pair is verified once per page" needs a change to `membership::evaluate` that the plan does not list

*Where:* D-F1a-2 ([plan:587](slice-f1a-implementation-plan.md#L587)); S1 and S2 ([plan:832](slice-f1a-implementation-plan.md#L832)); T5 and T7; [membership.rs:488](../../../../crates/roym_core/src/membership.rs#L488); [merge.rs](../../../../crates/roym_federated_query/src/merge.rs) (`membership_of`).

*Problem.* `membership::evaluate` checks every signature again on each call. Today `membership_of` in `merge.rs` calls it once for each (hit, source row). The plan says the pairs of one member are "verified once for one page, not once per result" and T7 tests "each pair verified once per page". But S1 lists only new types, and S2 only the rewrite of `gather.rs`, `verify.rs` and `merge.rs`. Nothing splits the signature check (once per pair) from the judgement against one offering (once per result: categories, areas, time windows).

*Failure case.* The implementer builds the label function as written. A member with 30 results is judged 30 times, and each judgement repeats up to 16 signature checks. T7 then fails, or (if it counts differently) the budget in T9 fails on the WASM build only after the code is written.

*Fix.* Add to S1: split `evaluate` into `verify_evidence(pair, issuer) -> VerifiedEvidence` (checks signatures, once) and `judge(&VerifiedEvidence, intent_ref, now) -> MembershipVerdict` (no signature work). Keep `evaluate` as the two calls in a row for the old callers. The label function calls `verify_evidence` once per `(member_did, issuer_did)` and `judge` once per result. Add a unit test that counts signature checks.

*Status:* Fixed (8c06511e). S1 splits `evaluate` into `verify_evidence` and `judge`; `evaluate` stays as the two calls for its callers. The page keeps a `PairChecks` table (D-F1a-2). T7 extended; T57 added (`evaluate` equals the split on every fixture, and `judge` takes no envelope string, so it cannot check a signature).

#### P6 — major — What the Hub's find shows after the merge is not stated

*Where:* "How this is shown to an end user" ([plan:155](slice-f1a-implementation-plan.md#L155)); D-F1a-2; S6 ([plan:871](slice-f1a-implementation-plan.md#L871)); the behaviour audit (section 4); [directory_browse.ts](../../../../crates/roym_web/ui/src/shop/directory_browse.ts), [screens/directory.ts](../../../../crates/roym_web/ui/src/screens/directory.ts).

*Problem.* The Hub's Directory tab has two modes today. The multi-source find has a text box and a category picker and no filter panel. Browsing one source has the filter panel (facets, sort, cursor). The plan says Carol "searches with the same filter panel she uses at a shop". But the merged page that the library returns has no facets and no cursor, and the round-robin merge ignores `sort`. So a `price-asc` sort would show a list that is not sorted, and a facet count would have nothing to count. The plan does not say what `find` does with `page.cursor`, with `page.size` above `MAX_SEARCH_RESULTS` (50), or with `sort`.

Each source sorts its own page by `sort`, but the merge takes the results in turns from each source, so the merged list is not sorted across sources. I checked the read limits too: `directory.search` and `directory.browse` both look at up to 200 distinct offerings ([search_ops.rs:317](../../../../crates/roym_directory/src/app/search_ops.rs#L317), `DIRECTORY_READ_LIMIT`), so the recall of one source does not change. The change is in what the screen can show.

*Failure case.* Carol picks "price, low to high" with three sources. Each source's results are in price order, but the merged list jumps up and down. Or Carol asks for page 2 and the screen has nothing to send as `page.cursor`, because the merged page has none.

*Fix.* Decide and write: (1) the find screen shows no facets and no sort control, or it sorts the merged page in the client for `newest` and `price-*` and says "per page"; (2) `page.cursor` is refused with `-32602` for a find and `page.size` is clamped to 50; (3) the "How this is shown" bullet says what Carol sees; (4) add a behaviour-audit row for the missing facets, the cursor and the sort across sources, and say whether a backlog row covers it.

*Status:* Fixed (8c06511e). D-F1a-2 bullet "What a find across sources does with the page fields": `page.cursor` refused with `cursor-not-supported`, `page.size` clamped to 50, `sort` sent on to each source with no sort across sources. The Hub's find screen keeps today's text box and one category; browsing one source keeps the full panel. The end-user bullet, S6, audit B5b, a backlog row (target F3) and T58 changed or added.

#### P7 — major — S8 and S9 cannot build as two separate steps, and part 2 grows a capped parity file

*Where:* S8 and S9 ([plan:892](slice-f1a-implementation-plan.md#L892)); the rule at [plan:811](slice-f1a-implementation-plan.md#L811) ("Each step builds, and its tests pass, before the next starts"); T14, T17, T20 to T25, T27, T29; [dual_build_parity/directory.rs](../../../../crates/roym_web/tests/dual_build_parity/directory.rs) (981 lines, capped).

*Problem.* S8 says "**Move** `credential_ops.rs`, `moderation_ops.rs`, `standing.rs` → `status.rs`" and re-routes `member.`, `credential.` and `revocation.` to `membership`. S9 then says "Remove the authority code and collections from `directory`". After S8 alone, `directory` has lost the code that `publication_ops`, `search_ops` and `synorg.rs` call (`own_verdict`, `listed_window_for`, `rebuild_for`), so it does not build. The directory's parity and substrate flows (credential, then publish, then search) cannot pass either, because the method moved before the cache exists. Also, the parity scenarios for T14, T17, T20 to T25, T27 and T29 are part 2, but the plan splits `dual_build_parity/directory.rs` only in S13 (part 3). The file is capped at 981, and part 2 adds at least eight scenarios to the area it covers.

*Failure case.* The implementer follows S8, then S9, with a green build at each step as the plan requires. They cannot. Or they merge the two steps and break the rule that each step is small. Or they add the new scenarios to `directory.rs` and the size gate fails.

*Fix.* Make S8 additive: build the `membership` crate as a copy, wire it, route only `membership.*`, and leave `directory`'s own code and routes alone. S9 then removes the old code and routes in the same step that adds the cache, and so is the step where `member.*`, `credential.*` and `revocation.*` change owner. Say so. Say where the part 2 scenarios go: new files under `dual_build_parity/` (for example `membership.rs` and `exchange_status.rs`), and do not add a line to `directory.rs`. The same holds for `helpers.rs` (D-F1a-11 first).

*Status:* Fixed (8c06511e). S8 is now additive (copy, route only `membership.*`); S9 removes the old code and moves `member.`, `credential.`, `revocation.` in the same step. New parity scenarios go in new `membership.rs` and `directory_status.rs`; S9 moves the `standing` scenarios out of `directory.rs` and lowers its cap. Size table updated.

#### P8 — minor — A trusted authority's identity and address have no uniqueness rule, and part 2 reworks part 1 without a step

*Where:* S4 and S6 ([plan:852](slice-f1a-implementation-plan.md#L852), [plan:871](slice-f1a-implementation-plan.md#L871)); S8 and S9; Q4 (a).

*Problem.* In part 1 `trust.add` calls `directory.info` at an address and pins the `issuer_did` that the exchange reports. In part 2 the authority has its own address (`membership.info`) and `check-status` calls `membership.status`. S8 and S9 do not list the change of `trust.add`, `trust.list`, `check-status` or the Hub's offer, so the part 1 code is left pointing at the exchange. The plan does not say what the key of a `trusted_authorities` row is (the address or the `issuer_did`). `check-status { issuer_did, … }` names an issuer, and two rows with one issuer and two addresses make this ambiguous. In part 1 the Hub's offer shows the `issuer_did` and a label that the exchange itself reports, so a look-alike label can lead the person to trust the wrong DID.

*Failure case.* The person adds exchange X, which reports the `issuer_did` and the name of a well-known SynOrg. They tick "trust". They now trust a DID they did not check, on the word of X.

*Fix.* (1) Make `issuer_did` the key and refuse a second row for the same issuer (replace the address). (2) In S9 list the change of `trust.add` to call `membership.info` at the authority's own address, and of `check-status` to call `membership.status`. (3) In the Hub's offer, show the full DID and let the person confirm it; in part 2 take the name from the authority's own `membership.info`, not from the exchange.

*Status:* Fixed (8c06511e). S4: the trust row key is `issuer_did`; a second `add` replaces the address. S9: `trust.add` asks the authority's own `membership.info` (address from the exchange's `info.policy`), and `check-status` calls `membership.status`. S6: the offer shows the full DID and says the name is self-reported; the person ticks to confirm. Audit B7.

#### P9 — minor — A change of policy does not rewrite the stored index windows, and `set-settings` has no rules for other authorities

*Where:* B12 to B14 and D-F1a-6 (`listed_window_for`, [plan:670](slice-f1a-implementation-plan.md#L670)); S9.

*Problem.* The listed window of an offering is written into its index row when the cache row changes (`rewrite_listed_windows`). If the owner changes the policy (mode `members` to `open`, or the list of authorities), the stored windows do not change, and `listed()` reads them. The plan does not say that `exchange.set-settings` rewrites all windows or that the window is computed at read time. It also does not say what `set-settings` accepts in F1a for an authority that is not the own one (F1b has no `add-authority`), nor what it does when the own authority's `issuer_did` does not match the address.

*Failure case.* The owner switches from `open` to `members`. Offerings from non-members stay listed, because their stored window is still `(0, OPEN_LISTED_UNTIL_SECS)`.

*Fix.* Say that `set-settings` with a changed policy runs one rewrite pass over the index in the next drive (with the P1 time bound), or that `listed()` always checks the policy at read time. Say that F1a accepts only the own authority in `policy.authorities`, and name the code for a refusal. Add a test for the switch.

*Status:* Fixed (8c06511e). D-F1a-6 "A change of policy": `policy_rewrite_after` makes the drive rewrite every window under the time bound, and `listed()` applies the current policy meanwhile. F1a accepts only the own authority (`authority-not-supported`). Audit B32, B33; T51, T56.

#### P10 — minor — Bulk writes in `membership` have no stated event or row rule

*Where:* D-F1a-5 ([plan:625](slice-f1a-implementation-plan.md#L625)); B22; `reindex` ([plan:762](slice-f1a-implementation-plan.md#L762)); [standing.rs](../../../../crates/roym_directory/src/app/standing.rs) (`rebuild_all`).

*Problem.* `rebuild_all` rewrites every member today, and `directory.reindex` calls it and returns `{ rebuilt, standing }` ([search_ops.rs:635](../../../../crates/roym_directory/src/app/search_ops.rs#L635)). The plan says each status write records one event and that an empty-evidence row replaces a delete, but not what happens in bulk: one event per member for 5 000 members, or one event for the pass? After the split `rebuild_all` lives in `membership`, and the exchange cannot call it. The plan does not say what `exchange.reindex` does instead (rebuild the index and the windows from the cache rows?), what its `standing` output field means, or whether `membership.import` writes status rows and events.

*Failure case.* A `membership.import` of 5 000 rows records 5 000 events (the in-memory event window is 10 000), wakes the drive many times, and pushes older events out of the window. And `exchange.reindex` has no code to call after the move.

*Fix.* A bulk pass records one `membership.status` event with no subject, and the exchange treats a no-subject event as "read the feed". Write what `exchange.reindex` and `membership.import` do to rows, and change the `reindex` output (drop `standing`, or keep it with a new meaning).

*Status:* Fixed (8c06511e). D-F1a-5: a bulk pass records one `membership.status` event with no subject; an unchanged write records none; `membership` has no `reindex` and its import runs `rebuild_all`. S9 and audit B31: `reindex` rebuilds the index and windows from the cache and answers `{ rebuilt }`. T52 added.

#### P11 — minor — "A `directory` bundle is refused by name" has no mechanism

*Where:* EM-40 and T36 ([plan:460](slice-f1a-implementation-plan.md#L460), [plan:1027](slice-f1a-implementation-plan.md#L1027)); B30; [backup.rs](../../../../crates/roym_core/src/backup.rs) (the `Bundle` manifest).

*Problem.* The bundle manifest holds the `subject_did` and a schema version per section ([backup.rs](../../../../crates/roym_core/src/backup.rs)). It has no service name. So nothing can refuse a bundle "by name". Also the `membership` and `exchange` bundles of B22 share two section names: `synorg` (settings) and `moderation_decisions`. A wrong-service bundle is refused only through the other sections, and only if the import refuses unknown sections before it writes anything.

*Failure case.* An old `directory` bundle carries all nine sections. Imported into `membership`, it must be refused for `publications`; imported into `exchange`, for `credentials`. If one import path skips that check, the service takes the shared `synorg` and `moderation_decisions` rows and silently ignores the rest, and the person thinks the restore worked.

*Fix.* Add a `service` field to the manifest and refuse a mismatch, or say in T36 which section makes each wrong-way import fail. Test three cases: an old `directory` bundle into each new service, a `membership` bundle into `exchange`, and an `exchange` bundle into `membership`. Say that the check runs before the first write.

*Status:* Fixed (8c06511e), with a different mechanism. No `service` field is added. Each import already refuses an unknown section and a wrong schema version before its first write (`roym_directory/src/app/backup.rs:82-94`), and every export writes all its sections. S11 removes the shared names (`authority_settings`, `authority_decisions`, `exchange_settings`, `hide_decisions`), so each wrong-way bundle has a section the target does not know. T36 now has the three cases and checks the target's rows are unchanged; EM-40 and B30 say "by its section names".

#### P12 — minor — Wiring facts: `ROYM_BINDINGS`, the native event bus, and a test that runs only on `TestHost`

*Where:* S8 ([plan:902](slice-f1a-implementation-plan.md#L902)); D-F1a-10; T16 ([plan:1007](slice-f1a-implementation-plan.md#L1007)); [runtime/roym.rs](../../../../crates/substrate/src/runtime/roym.rs); [helpers.rs](../../../../crates/roym_web/tests/dual_build_parity/helpers.rs).

*Problem.* (1) S8 says `ROYM_BINDINGS` gets `web → membership`. `web` is not in that table; its edges come from the `SIBLINGS` loop. Only `directory → membership` (part 3: `exchange → membership`) belongs there. (2) The native `membership` factory must be built with the event bus (`with_event_bus`), or its `membership.status` event goes nowhere in the native build. D-F1a-10 and D-F1a-11 do not say it. (3) T16 uses `TestHost`, so it shows the event in neither real build.

*Failure case.* The native build records no event. The drive wakes only on its 60 s tick, so a revocation takes up to a minute to show. The parity harness has no wake worker and so does not see it. Only T44 (5 s, through the real wake) fails, late, in the e2e stage after all the code is written.

*Fix.* Correct the `ROYM_BINDINGS` line. Say in D-F1a-10 that every native factory that records events takes the bus. Add a parity scenario in `events.rs` that checks both builds record `membership.status` after a credential is issued.

*Status:* Fixed (8c06511e). (1) S8 and S9: `web`'s edge comes from the `SIBLINGS` loop; `ROYM_BINDINGS` gains only `(directory, membership)`. (2) Checked: all eight native factories already take the bus (`runtime/roym.rs`), and so does the parity harness (`helpers.rs:978-992`); D-F1a-10 now says the generic init keeps it. (3) T52 added in `events.rs`, both builds; T16 stays as the unit test.

#### P13 — minor — Small gaps in the behaviour audit and the code layout

*Where:* Section 4; D-F1a-12 ([plan:753](slice-f1a-implementation-plan.md#L753)); S3, S8; [roymctl trust.rs](../../../../apps/roymctl/src/commands/roym/trust.rs).

*Problem.* (1) In part 2 the route prefix `directory.` still reaches `directory.drive` from an owner call, although the EM doc says the drive is not routed. It is harmless, but the audit should say so. (2) The plan does not say in which `roym_core` files the new types go (`AuthoritySettings`, `PublishingPolicy`, the `changes` input and output, the hides). Without it the implementer may grow `directory.rs` in `roym_core`. (3) `roymctl` already has `trust.rs` with the credential, standing and memberships handlers, while part 1 adds a `roym trust` group and B29 moves `status` and `memberships` to `roym exchange`. The plan does not say which file holds which group.

*Failure case.* Two implementers add the same handler to two files, or a type lands in a file that then passes 800 lines.

*Fix.* Add one table to section 4 or 6: new type, file; `roymctl` command group, file; and one row on `directory.drive` routing.

*Status:* Fixed (8c06511e). New D-F1a-15, a table of new types and `roymctl` groups to files (today's `roymctl` `trust.rs` is renamed `credential.rs` first). The routing note on `directory.drive` is in D-F1a-15 and B17.

#### P14 — minor — The change-doc mapping misses two items

*Where:* Section 2.3 deviation 5 ([plan:426](slice-f1a-implementation-plan.md#L426)); section 9 ([plan:1143](slice-f1a-implementation-plan.md#L1143)); the EM doc's `## Differences` section.

*Problem.* Deviation 5 changes the `ThumbSource` wire value `"directory"` to `"exchange"` and the merged hit's `sources[].directory` to `sources[].source`. The value was set by the shop change doc (already `done`), and the EM doc does not list either change. The living-docs list in section 9 has no entry for the shop and browse text that names the value. The EM doc's `issuers` to `memberships` change on `BrowseOutput` is also not listed.

*Failure case.* The close-out check passes (it checks only front matter), and the living docs and the shop doc still describe the old value.

*Fix.* Add the two changes to the EM doc's Deviations list, and add the living-doc files that name `ThumbSource` and `issuers` to section 9.

*Status:* Fixed (8c06511e). Plan deviation 5 now also lists `issuers` to `memberships`. The EM doc's "Differences from the overview and sibling changes" table has two new rows (the `ThumbSource` value and `sources[].source`; `issuers` to `memberships`). Section 9 names the developer guide's browse paragraphs (`developer-guide.md:1869-1871`) for part 1 and the thumbnail value for part 3.

## Plan review round 2 — Claude Sonnet 5.5 (Claude Code), 2026-12-16

Plan reviewed: [slice-f1a-implementation-plan.md](slice-f1a-implementation-plan.md) at `82b09ee0` (1 419 lines), on branch `feat/m08f-f1a-split-directory`. The fixes are in `8c06511e`. I also read the EM doc changes (D-EM-5 to D-EM-7 and two table rows).
Checkout: the main checkout, not a git worktree. `git pull` said "Already up to date".

**Summary:** all 14 items of round 1 are confirmed fixed. 2 new minor findings (P15, P16). 0 blockers, 0 major. Both fixed in `b6b43231` by Claude Opus 5.5 (Claude Code); P16 with a small change (see its status).

### Round 1 items, confirmed

- **P1.** D-F1a-6 "The time bound" uses `DRIVE_WORK_MS` 3 000, checks after each member, saves the cursor after each page and on stop. The wake `timeout_ms` is 5 000 in S9 and B17. `exchange.import` runs one bounded drive. T29 and T54 match. The native build uses the same bound, so the two builds do the same work.
- **P2.** The cursor rule restarts at `pass_started_at - 60`. This is better than my proposed fix. `answered_at_secs` is in the EM doc's output type (EM doc:265). Every write after the first page has `updated_at_secs` at or after it, so the same-second case is covered. The full-read delete rule keeps a row that the change read wrote during the full read. T53 tests both.
- **P3.** Admission runs after `check_rate_limit`. I checked the new claim: `published_by` is the verified caller ([publication_ops.rs:151](../../../../crates/roym_directory/src/app/publication_ops.rs#L151), `resolve_published_by`), so a fresh signing key per call does not get around the limit. An empty answer is not stored. T55 tests it. (The plan cites EM doc:316; the sentence is at :317. See P15.)
- **P4.** At most 2 trusted pairs per member and 70 pair checks per find. `Unknown { reason }` exists ([membership.rs:145](../../../../crates/roym_core/src/membership.rs#L145)), so no new verdict kind. 70 pair checks plus 70 envelope checks stay under the 80 full checks of fact 22.
- **P5.** The split is possible: `evaluate` ([membership.rs:488](../../../../crates/roym_core/src/membership.rs#L488)) checks credentials first, then revocations and decisions, then judges scope and time. T57 asks for equal results on every fixture.
- **P6.** `cursor-not-supported`, the clamp to 50, the Hub find keeping today's controls, B5b, a backlog row and T58 are all there.
- **P7.** S8 is additive. S9 moves the owner, the scenarios and the cap in one step. New parity scenarios go in new files.
- **P8.** The key is `issuer_did`, and the offer shows the full DID. One gap remains (P16).
- **P9, P10.** B31 to B33, T51, T52 and T56 are there. `rebuild_all` records one event with no subject. An unchanged write records nothing.
- **P11.** A different mechanism, and a sound one. I checked [backup.rs:60-120](../../../../crates/roym_directory/src/app/backup.rs#L60): `import` builds all its mutations first and refuses an unknown section or a wrong schema version before it writes. S11 gives each service its own section names, so each wrong-way bundle has an unknown section. T36 has all four cases.
- **P12.** Eight native factories take the bus (`runtime/roym.rs`, 8 lines of `with_event_bus`), so D-F1a-10's one function must keep it. It does. T52 covers both builds.
- **P13.** D-F1a-15 is a clear table. The file sizes it gives are right (`membership.rs` 618, `method/directory.rs` 115). `roymctl` has `trust.rs` and no `credential.rs`, so the rename is possible.
- **P14.** The EM doc has the two new rows, and section 9 names the developer guide paragraphs.

### Findings

#### P15 — minor — The EM doc's body still states the three rules that D-EM-5 to D-EM-7 replace

*Where:* EM doc:272, :328 ("from its last seen time minus 60 s"), :330 and :562 ("starts no new work after 20 s"), and fact 16 (:190, call limit up to 30 000 ms); the plan's citation "EM doc:316" (D-F1a-6, publish-time read) for the sentence that is at :317.

*Problem.* D-EM-5 and D-EM-6 say they change these places, but the places themselves are not changed or marked. F1b and F2 to F5 are planned from the EM doc. A planner who reads :330 or :562 sees 20 s and takes it as true. The plan's rule is that the doc's Deviations are written during the build, so the body can stay for now. But a one-line pointer costs nothing.

*Failure case.* The F5 plan reads the limits table (:562), uses "20 s" and plans forwarded-want work inside it. The guest stops at 5 s.

*Fix.* Add "(replaced by D-EM-5)" at :330 and :562, and "(replaced by D-EM-6)" at :272 and :328. Fix the line number of the citation to :317.

*Status:* Fixed (b6b43231). The EM doc marks each replaced rule in place: fact 16 (the call limit does not extend the 5 s guest limit), :272 and :328 "(replaced by D-EM-6 …)", :330 and the limits table "(replaced by D-EM-5 …)". The plan's citation is now EM doc:317.

#### P16 — minor — In part 2, `trust.add` does not say which address it takes or what the row stores

*Where:* S4 and S9 ([plan:852](slice-f1a-implementation-plan.md#L852)); B7 and B21.

*Problem.* In part 1, `trust.add { address }` takes the exchange's address and the row keeps it. In part 2 the plan says `trust.add` calls `membership.info` "at the authority's address (taken from the exchange's `info.policy`)". So the input is still the exchange's address, but the row must hold the authority's address, because `check-status` calls `membership.status` "at the trusted row's address". The plan does not say this. B21 does not say that `info.policy` carries each authority's address.

*Failure case.* The implementer stores the exchange's address in the row. `check-status` then calls `membership.status` on the exchange and gets `-32601`.

*Fix.* Write in S9 and B7: input is the exchange's address; the row stores the authority's own address and DID from `membership.info`; `trust.list` shows both. Say in B21 that each entry of `policy.authorities` has `{ issuer_did, address }`.

*Status:* Fixed (b6b43231), with a small change: the input of `trust.add { address }` is always the authority's address, not the exchange's. In part 1 they are the same, because `directory` is the authority; in part 2 the Hub takes it from the exchange's `info.policy.authorities[].address`. So `trust.add` needs no extra call to the exchange. The row stores `{ issuer_did, address, name }` with the authority's own address, and `trust.list` shows all three. S4, S9, B7 and B21 (each `policy.authorities` entry is `{ issuer_did, address }`) say so.

## Code review round 1 — Claude Opus 5.5 (Claude Code), 2026-12-16

Reviewed: part 1 of F1a (S0 to S6: one query and trusted authorities), [PR #439](https://github.com/syneroym/syneroym/pull/439), `git diff origin/main...HEAD` at `4743cf31`. Base `origin/main` is `263142aa`. The part 1 code is in `7f86349d..ce2fcf6f`. `4743cf31` also merges `2bd3931f`, a first contact change doc that is not part of F1a; I did not review it.
Checkout: the main checkout `/Users/pari/gitSyneroym/syneroym`, not a git worktree. `git pull` said "Already up to date".
This is the first code review round, so there are no earlier R items to re-check. Every P item is a plan item and was closed in plan review round 2.

**Summary:** 0 blockers, 3 major, 9 minor (R1 to R12). 12 open.

### What was checked and found correct

- **CI.** `gh pr checks 439` passes on `4743cf31`: lints, the six test shards, Playwright E2E and the CLA check. I did not run the full suite.
- **Test counts.** `cargo nextest list` gives 365 `dual_build_parity` tests (plus the 1 ignored measurement), 187 `method_contract` tests, and 1 230 for `syneroym-roym-core`, `-federated-query`, `-directory` and `roymctl`. They match status.md.
- **The split of `membership::evaluate`** ([membership.rs](../../../../crates/roym_core/src/membership.rs)). `verify_evidence` does every signature check once. `judge` takes no envelope string and checks no signature. `evaluate` is the two calls in a row. The old `evaluate` tests in `membership/tests.rs` are unchanged and pass against it, so behaviour is the same. (T57 itself compares `evaluate` with the same two calls, so it cannot fail; see R12.)
- **The request.** `build_requests` calls `directory.browse` with `thumbnails: false`, `idempotent: true` and `FIND_SOURCE_TIMEOUT_MS`. The size cap is `BROWSE_CALL_CAP_BYTES`. With no remote source no call is made. The dispatch time rule is unchanged (D-F1a-3).
- **The page fields of a find (B5b).** `page.cursor` is refused with `cursor-not-supported`, `page.size` is clamped to 50, and `sort` is sent on (T58).
- **The envelope bound (EM-19).** At most 70 envelope checks, 50 hits and 20 refused; a source is no longer cut to 10 (T4).
- **The label rules (D-F1a-2, D-EM-7).** A trusted verdict, else `unknown-authority`, else `no-credential`; an untrusted pair is never verified; at most 2 trusted pairs for one result, stopping at the first `Valid`; past 70 pair checks the label is `Unknown { reason: "check-limit" }` (T5, T7). `MembershipLabel` has the JSON shape of T6.
- **`fill_directory_page`** counts each new pair against the cap once and drops it with its result (T1).
- **The directory.** `directory.search`, `SearchQuery`, `SearchHit` and `SearchOutput` are gone, and `directory.search` left `WIRE_REACHABLE`. `trust.list`, `.add` and `.remove` are routed `Owner` under `trust.` and are not wire-reachable. `directory.add-source` refuses `issuer_did` with `-32602` (`deny_unknown_fields`). `check-status` refuses an issuer that is not trusted with `-32602` and calls the trusted row's address. The schema version is 11 and the bundle has a `trusted_authorities` section. `browse` still prunes expired publications, as `search` did.
- **The Hub.** The find sends the text and one category. The trusted authorities list exists. The offer after adding a source starts unticked, shows the full DID and says the name is self-reported (but see R3).
- **`roymctl`.** `find --category` once and `--size`; `standing --issuer --member`; `add` without `--issuer`; `roym trust list|add|remove`.
- **Sizes and gates.** No production file passes 800 lines. `dual_build_parity/directory.rs` went from 981 to 956 lines, and its line in `xtask/oversized-test-files.txt` was lowered. The planning-ref gate passes. The diff adds no `TODO` or `FIXME`.
- **Change docs.** D-EM-1 to D-EM-7 in the EM doc match the plan's Q2 to Q5 and P1, P2, P4 (same numbers, same meaning). The part 1 Deviations are written there. The VX-32 Test cell points to the EM rows. The EM doc stays `draft`.
- **Backlog.** The four part 1 rows moved to "Recently resolved", the trust-on-first-use row was edited, and the two new rows (Q5 (a) and B5b) exist (gaps in R8).
- **What I ran.** Three temporary unit tests in `roym_federated_query` to prove R1 and R2, and one temporary parity run of the ceiling with the old 2 000-character summary (R4). I removed both changes; the tree is clean.
- **Process notes, no finding.** D-F1a-15 asked for the rename of `roymctl`'s `trust.rs` to `credential.rs` in its own commit; it is in `71c343b5` with the new `trust.rs`. The S0 greps are summarised in `7f86349d`'s message, not pasted.

### Findings

#### R1 — major — The library groups results by what a source claims, and checks only the first copy

*Where:* [verify.rs:62-90](../../../../crates/roym_federated_query/src/verify.rs#L62) (only `group.occurrences.first()` is checked; a failure refuses the whole group, with every source's name); [merge.rs:179](../../../../crates/roym_federated_query/src/merge.rs#L179) and [:212](../../../../crates/roym_federated_query/src/merge.rs#L212) (the group key is the claimed `result.intent_id`, the order is the claimed `result.issued_at_secs`); [verify.rs:202](../../../../crates/roym_federated_query/src/verify.rs#L202) (no check that the verified `intent_id` equals the group key).

*Problem.* On `main`, the library verified each source's rows first, and merged on the verified `intent_id` and `issued_at_secs`. Now it groups the unchecked rows by their claimed `intent_id`, sorts each group by the claimed `issued_at_secs`, and verifies only the first copy. When that copy fails, the whole group goes to `refused`, and the copies from other sources are never tried. When it passes, nothing compares the verified payload's `intent_id`, `record_id` and `issued_at_secs` with the row's claims.

*Failure case.* I proved both cases with a temporary unit test. (1) Carol searches exchange A (honest) and exchange H. A returns offering X. H returns a row with X's `intent_id`, `issued_at_secs` 9 999 and the envelope `"garbage"`. X is not shown. It is listed in `refused` with sources `[A, H]`, so A looks as if it served a broken record. (2) H returns X's `intent_id` with the valid envelope of another offering Y. X disappears and Y is shown in its place. Intent ids are public (every browse page carries them), so one exchange on Carol's list can hide any honest offering of every other exchange. On `main` this was not possible.

*Fix.* (1) A copy becomes the winner only after it verifies and its verified `intent_id`, `record_id` and `issued_at_secs` equal its row's claims. (2) A copy that fails is refused for its own source only, and the next copy of the same group is tried, newest claimed first. Every try counts against `MAX_ENVELOPE_CHECKS`. (3) A refused row names only the sources whose copy failed. (4) Add the two cases above as tests in `tests/verify.rs`. (5) Write the rule in the EM doc's Deviations; the plan says "verify candidates in merge order" and does not say which copy of a candidate is checked.

*Status:* Fixed (f1ada8eb). Proof: making `check_claims` ignore the row claims failed both mismatch tests; restoring it passed. `try_group` tries the next newest copy, only failed sources appear in the refused row and are excluded from the hit's sources, and every try counts against the envelope cap.

#### R2 — major — One pair-check table for all sources, so one exchange's evidence decides another exchange's label

*Where:* [trust.rs:143-160](../../../../crates/roym_federated_query/src/trust.rs#L143) (the table key is `(member_did, issuer_did)`); [verify.rs:46](../../../../crates/roym_federated_query/src/verify.rs#L46) (one `Labeler` for the whole find); `build_verified_hit` labels each source's copy with it; the EM doc's first Deviations entry ("once per pair per find").

*Problem.* D-F1a-2 keeps one `PairChecks` table for a page and removes duplicate pairs in page order. The code keeps one table for the whole find, keyed only by `(member_did, issuer_did)`. Two exchanges can carry different evidence for the same pair: one has the revocation, the other is stale or leaves it out. The first one verified is then reused for the other exchange's copy. The `JudgedPair` returned for that copy holds evidence that was never verified.

*Failure case.* I proved it with a temporary unit test. Exchange `s0` carries Asha's credential from Bob's guild without the revocation. Exchange `sA` carries the credential and the revocation. Both list Asha's offering, and Carol trusts Bob's guild. `s0`'s copy is labelled first (address order), so its `Valid` result is cached. The Hub's line for `sA` also says "valid member", although `sA`'s own signed evidence shows the revocation. Carol never sees the revocation that the honest exchange sent.

*Fix.* Key the table by `(source, member_did, issuer_did)`, or add a digest of the evidence to the key. Every check still counts against `MAX_PAIR_CHECKS`. Inside one source, a pair is still verified once (T7). Add a test with two sources that carry different evidence for one pair, in both orders. Correct the Deviations text.

*Status:* Fixed (f1ada8eb). Proof: reusing one source's cached pair for another failed `one_pair_in_two_sources_is_verified_once_per_source_and_never_shared`; the per-source pair table passed both orders. Verified evidence is judged from a reference and cloned once per unique judged pair for retention.

#### R3 — major — Trust is not bound to the DID the person confirmed, and any exchange can move a trusted authority's address

*Where:* the Hub's [directory.ts:255-262](../../../../crates/roym_web/ui/src/screens/directory.ts#L255) (the offer reads `directory.probe-info`); [trusted_authorities.ts:107](../../../../crates/roym_web/ui/src/screens/trusted_authorities.ts#L107) (`trust.add { address }`, no DID); [trust.rs:65-84](../../../../crates/roym_directory/src/app/trust.rs#L65) (`trust.add` asks `directory.info` again, stores the DID of that second answer, and replaces the address of a known issuer); [held.rs:126](../../../../crates/roym_directory/src/app/held.rs#L126) (`check-status` calls the stored address).

*Problem.* (a) The offer shows the DID from one `directory.info` answer. The tick calls `trust.add`, which asks again and stores whatever DID the second answer names. The Hub does not compare the stored DID with the one it showed. So the confirmation that P8 asked for is not bound to what is stored. (b) An exchange that names a DID the person already trusts gets the offer again, and a tick replaces the stored address (the rule of B7). From then on `check-status` for that issuer asks the new exchange.

*Failure case.* (a) Exchange X answers Bob's guild's DID the first time and its own DID the second time. Carol confirms Bob's guild's DID, but she now trusts X's DID under the name "Bob's guild". X signs credentials for anyone, and they show as valid. (b) Carol already trusts Bob's guild at Bob's address. She adds exchange X, which claims Bob's guild's DID. She ticks, because she knows the DID. Bob's address is replaced by X's. Bob revokes Asha. X answers `directory.standing` with Asha's old credential and no revocation, so `check-status` says valid. EM-17 ("a revocation shows at the next check, whatever any exchange holds in its cache") is broken by one tick.

*Fix.* (1) `trust.add { address, issuer_did }`: refuse with `-32602` and `data.code = "issuer-mismatch"` when the info answer names another DID. The Hub sends the DID it showed. (2) When the issuer is already trusted at another address, refuse with `data.code = "issuer-already-trusted"`. The person removes the old row first, or a later explicit `replace` shows both addresses. (3) The Hub does not offer an issuer that is already on the list; it can say "already trusted". (4) Tests: a parity scenario for each refusal, and a Vitest for the offer. This changes the plan's rule "adding the same issuer again replaces its address" (B7, from P8 and P16), so the owner should confirm it. Record it as D-EM-8.

*Status:* Fixed (841d0fed). Proof: disabling both refusals failed `scenario_187`; restored, it passed. `trust.add { address, issuer_did }` refuses `issuer-mismatch` and `issuer-already-trusted`; the Hub skips an already trusted issuer, adds the confirmed DID, and the full list/remove/offer/failure Vitest covers the screen. D-EM-8 records the rule.

#### R4 — minor — T9 does not run the worst case that EM-19 and D-EM-7 rely on

*Where:* [directory_find.rs:411-461](../../../../crates/roym_web/tests/dual_build_parity/directory_find.rs#L411) (ceiling) and [:533-554](../../../../crates/roym_web/tests/dual_build_parity/directory_find.rs#L533) (hostile pairs); [trust_ceiling.rs:252-291](../../../../crates/roym_web/tests/dual_build_parity/trust_ceiling.rs#L252); [trust_hostile.rs:35-53](../../../../crates/roym_web/tests/dual_build_parity/trust_hostile.rs#L35); the EM doc's EM-19 Test cell.

*Problem.* Each ceiling page has 50 results from one member, so the find checks 8 evidence bundles in all (one per source's issuer). On `main` the same test judged full evidence for 80 rows. The hostile case has 36 results, and each pair holds one credential, so it runs 36 envelope checks and 70 one-signature evidence checks. D-EM-7's bound is 70 full evidence checks (up to 16 signatures each) plus 70 envelope checks. No test reaches it on the WASM build. (I ran the ceiling once with the old 2 000-character summary. It passes, WASM 164 ms, so the page size is not the problem.)

*Failure case.* A later change makes the evidence checks dearer, or R2's fix runs more of them. The worst real page traps the guest on the WASM build, and every test still passes.

*Fix.* Make the hostile fixture 50 results from 50 distinct members whose envelopes verify, each with 2 trusted pairs of full evidence (`build_ceiling_evidence`), the first pair not valid so that both are checked, plus 20 forged results. That is 70 envelope checks and 70 full evidence checks. Run it on the WASM build with the default sandbox limits, and assert the labels, `check-limit` and the time.

*Status:* Fixed (71a251f0). Proof: removing the pair cap failed `seventy_pair_checks_are_the_cap_and_more_get_check_limit` and the WASM parity test `find_with_hostile_trusted_pairs_stops_at_the_pair_cap_on_wasm`; restored, the parity test passed (harness plus 70 envelope/70 full-evidence checks, under 5 s). The fixture has 20 refused rows and 50 distinct members with the labels and `check-limit` asserted; the later empty pairs are never verified past the cap and keep the canned page under 800 KiB.

#### R5 — minor — An exchange's own sort is not kept inside its part of the merged page

*Where:* [merge.rs:93-133](../../../../crates/roym_federated_query/src/merge.rs#L93) (`dedupe_source` sorts each remote page newest first, by the claimed `issued_at_secs`); the plan's D-F1a-2 ("each source's part is in that order"); [deferred-backlog.md:698](../../deferred-backlog.md) ("each source's own sort applies inside its part"); T58 checks only the request.

*Problem.* The code sends `sort` to each source and then throws the source's order away. The plan and the backlog row say the order is kept.

*Failure case.* A client sends `sort: price-asc` to 8 exchanges. Each exchange answers in price order. The client sorts each page newest first again, and the round robin takes the newest few of each. The merged page does not start with the cheapest offering of each exchange. Today the Hub sends the default sort and `roymctl` sends none, so a person does not see this yet.

*Fix.* Keep each remote page's own order (remove duplicates and keep the first position, as the local part does). Add a merge test with one page in price order. If newest first is wanted instead, say so in D-F1a-2, the backlog row and the Deviations.

*Status:* Fixed (f1ada8eb). Proof: making `try_group` stop after the first failed copy failed `a_failed_copy_is_refused_for_its_own_source_and_the_next_copy_is_tried`. Each source page keeps its own order through `dedupe_source`; added `a_remote_page_keeps_its_own_sort_order`.

#### R6 — minor — A find's copy replaces the authority's own answer in `held_memberships`

*Where:* [held.rs:73-97](../../../../crates/roym_directory/src/app/held.rs#L73) (`remember` overwrites the row `issuer|member` with no check); [client_runs.rs:122](../../../../crates/roym_directory/src/app/client_runs.rs#L122) (called for every judged pair of a find); [held.rs:173](../../../../crates/roym_directory/src/app/held.rs#L173) (`check-status` writes the same row); `stale_or_unknown` (falls back to that row).

*Problem.* The row key changed from `source#member` to `issuer|member` (B9). Now a find's copy from any exchange and the authority's own answer from `check-status` write the same row, and the last write wins. `as_of_secs` is set to the time of the find, so an exchange's old copy looks fresh.

*Failure case.* Carol presses "Check again". The authority answers "revoked", and the row stores it. Her next find goes through exchange H, which still serves Asha's credential without the revocation. The row now holds H's copy, and the Memberships tab shows "valid, checked moments ago". If the authority cannot be reached later, `check-status` answers from H's copy.

*Fix.* A find never replaces a row whose `source` is the trusted authority's address, and never replaces a newer row. Or key the row `issuer|member|source`, and let the Memberships tab show the authority's row first. Add a parity test: `check-status` says revoked; a find through a stale source; `directory.memberships` still says revoked.

*Status:* Fixed (bf9c94cb, test 841d0fed). Proof: disabling the authority-address guard failed `check_status_answer_is_not_replaced_by_a_find_through_a_stale_source_parity`; restored, it passed. A find keeps an authority-address row and a newer row; the parity test checks `check-status` says revoked, a stale source still serves a valid find label, and `directory.memberships` stays revoked.

#### R7 — minor — "Check again" is shown only for a valid label

*Where:* the Hub's [directory.ts:61-80](../../../../crates/roym_web/ui/src/screens/directory.ts#L61) (`issuerDidOf` returns an issuer only for `state: "valid"`); [label.rs](../../../../crates/roym_core/src/membership/label.rs) (`Verdict` does not carry the issuer DID).

*Problem.* Only `MembershipVerdict::Valid` names its issuer. So a result that a trusted authority's evidence labels suspended, expired, revoked or out of scope has no "Check again" button. On `main` every line had it. B8, B9 and the Deviations do not list this change.

*Failure case.* Bob suspends Asha and lifts the suspension an hour later. Carol's search still shows "suspended" from an exchange's copy. She cannot ask Bob's guild again from the result. She must find the row on the Memberships tab.

*Fix.* Carry the judging authority's DID with the label (for example `Verdict { issuer_did, verdict }`, or `issuer_did` on `HitSource` and `ResultCheck`), and show the button for every verdict from a trusted authority. Update the golden shapes and add a `directory.test.ts` case.

*Status:* Fixed (f1ada8eb). `MembershipLabel::Verdict` carries `issuer_did` for every verdict, the Shape JSON and Hub types are updated, and `membershipLine` shows Check again for any trusted verdict; a Vitest case checks a suspended verdict calls `check-status` with its issuer DID.

#### R8 — minor — Living docs and backlog rows still describe `directory.search` and the pinned issuer

*Where:* [AGENTS.md:264](../../../../AGENTS.md) (`directory`'s table makes `directory.search`/… reachable; `directory.browse` "carries each page issuer's membership evidence once"); [system-architecture.md](../../../system-architecture.md) :1039 ("against the group that it pinned for that directory"), :1163 ("five `directory` methods", `directory.search`), :1209, :1303, :1378, :1403-1404 and :3090; [deferred-backlog.md](../../deferred-backlog.md) :584 (`handle_standing_reply`), :655, :670 and :684 (name `directory.search` as the method in use).

*Problem.* Part 1 makes these statements false. D-F1a-14 says each part fixes what it makes false. The plan's part 1 list (section 9) did not name these two files, and part 2's list covers only the membership statements.

*Failure case.* A planner of F1b reads the architecture doc and plans against `directory.search` and a pinned issuer, which no longer exist.

*Fix.* Update them in PR 439, at the latest in part 2's close-out: four wire methods on `directory`, `directory.browse` with `memberships`, trusted authorities in place of the pin, and the backlog rows renamed to `directory.browse` and `directory.find`.

*Status:* Fixed (9894cbfa). AGENTS.md, system-architecture.md, developer-guide.md, the integrated experience spec and the backlog now say four `directory` wire methods, `directory.browse` with `memberships`, trusted authorities instead of a pin, and the renamed find/browse rows.

#### R9 — minor — Dead constants, stale comments and dead index columns

*Where:* [roym_core directory.rs:34-37](../../../../crates/roym_core/src/directory.rs#L34) (`MAX_QUERY_TEXT_LEN`, whose comment names `directory.search`; browse has its own), :43-45 (`MAX_HITS_PER_SOURCE`, no user), :46-47 (`MAX_REFUSED_RESULTS`: "a directory serving forgeries crowds nothing out", but refused results now use the shared 70 checks), :54-57 (`MAX_STORED_PER_SOURCE`, no user), :58-59 ("check-standing"); [search_ops.rs:54-57](../../../../crates/roym_directory/src/app/search_ops.rs#L54) and :150-151, :167-168, :199-200 (`open_to` and `extension` are computed and written to every index row, and nothing reads them after Q5 (a)); [client_find.rs:49-70](../../../../crates/roym_directory/src/app/client_find.rs#L49) (a second cursor check and clamp that the library also makes; `TooManySources` changed from `-32603` to `-32602`, which the audit does not list).

*Problem.* Code and comments that describe the removed search path, kept beside the new one.

*Failure case.* A reader trusts the `MAX_REFUSED_RESULTS` comment and believes a forging exchange cannot reduce honest results. It can: its refused results use the same 70 checks.

*Fix.* Delete the unused constants and the two index columns (pre-release: no migration). Fix the comments. Leave the cursor check to the library, so `cursor-not-supported` is answered in one place.

*Status:* Fixed (bf9c94cb). Removed unused search constants and the `open_to`/`extension` index columns, corrected the refusal and check-status comments, deleted the duplicate cursor and clamp checks in `client_find.rs` (the library answers `cursor-not-supported`), and restored `TooManySources` to its internal-error mapping.

#### R10 — minor — Import rule: inline paths in added code

*Where:* [merge.rs:63](../../../../crates/roym_federated_query/src/merge.rs#L63) (`syneroym_roym_core::intent::PaymentModel`, which `main` imported); [verify.rs:113](../../../../crates/roym_federated_query/src/verify.rs#L113) and :171; [client_find.rs:53](../../../../crates/roym_directory/src/app/client_find.rs#L53) and :68 (`serde_json::json!`); tests: `tests/trust.rs:51-53`, `tests/verify.rs:186-187` and :205-206, `tests/helpers.rs:504` and :508, `tests/find.rs:337`; parity `trust_ceiling.rs:66`, :204, :263, :297 and `trust_hostile.rs:69` (`intent::IntentKind::Offer`).

*Problem.* AGENTS.md's mandatory import cleanup: types by `use`, functions through their parent module, no inline chains. The plan named this as the most common finding of M08E.

*Failure case.* None at run time. The next change copies the pattern.

*Fix.* Import the types with `use`; keep functions through their parent module.

*Status:* Fixed (f1ada8eb, 841d0fed). Inline paths are replaced with `use` imports in the federated query code and tests, the parity trust fixtures, ceiling/hostile fixtures and `client_find.rs`.

#### R11 — minor — The labeler copies the page's evidence for every result

*Where:* [trust.rs:107](../../../../crates/roym_federated_query/src/trust.rs#L107) (`label_with_pair` clones the whole deduplicated pair list on each call), :146-147 (clones the cached `VerifiedEvidence` for each judgement), :180 (clones the evidence for each `JudgedPair`), :67 (`Rc<RefCell<Shared>>`, although no `Labeler` is ever cloned); [browse_ops.rs](../../../../crates/roym_directory/src/app/browse_ops.rs) (`browse-source` calls `label` once per result).

*Problem.* In `browse-source` the pairs can fill most of the 768 KiB page. Each of 50 results clones them all.

*Failure case.* A page of 50 results with pairs near the cap copies about 38 MB and makes as many allocations in one WASM guest call, inside the 5 s guest limit and the instruction budget. `find` also clones every judged copy's evidence.

*Fix.* Index the pairs by member once (`BTreeMap<&str, Vec<usize>>`), judge from a reference to the cached `VerifiedEvidence`, return the pair's index in place of a clone, and use plain fields with `&mut self` in place of `Rc<RefCell<…>>`.

*Status:* Fixed (f1ada8eb). `Labeler` indexes pairs by member once, judges from cached references, returns a pair index instead of cloning evidence, and uses plain fields with `&mut self`; `browse-source` constructs its labeler once without cloning the pair list per result, and find clones each judged pair's evidence once for retention.

#### R12 — minor — Part 1 test gaps

*Where:* [roym_trust_e2e.rs:193](../../../../crates/substrate/tests/roym_trust_e2e.rs#L193) and `e2e/tests/roym-trust.spec.ts` (T45); [trusted_authorities.ts](../../../../crates/roym_web/ui/src/screens/trusted_authorities.ts) (no test file); [trust_sources.rs:134-179](../../../../crates/roym_web/tests/dual_build_parity/trust_sources.rs#L134) (scenario 187); [trust.rs:376](../../../../crates/roym_web/tests/dual_build_parity/trust.rs#L376) (scenario 188) and `method_shapes/directory_export.json` (`"trusted_authorities": []`); [membership/tests/label.rs](../../../../crates/roym_core/src/membership/tests/label.rs) (T57).

*Problem.* (a) T45 asks for `unknown-authority` after removal. Neither the substrate test nor the Playwright spec removes a trusted authority; only parity scenario 187 does. (b) The new Hub screen (list, remove, offer, add failure) has no Vitest. (c) Scenario 187 says "adding it again replaces its address", but adds the same address twice, so no replace is shown. (d) No test shows that a non-empty `trusted_authorities` section survives `export` and `import`. (e) T57 compares `evaluate` with `judge(verify_evidence(…))`, but `evaluate` is now exactly that call, so it cannot fail; the old `evaluate` tests are the real guard.

*Failure case.* A broken remove button, a lost trust list after restore, or a changed replace rule passes every test.

*Fix.* Add the removal step and the `unknown-authority` check to `roym_trust_e2e.rs` and `roym-trust.spec.ts`. Add `trusted_authorities.test.ts`. In scenario 187 add the same issuer through a second address (or change the claim with R3's fix). Add a trust row to scenario 188 and check it after the import. Say in T57's comment that the old `evaluate` tests hold the behaviour.

*Status:* Fixed (841d0fed; T57 note f1ada8eb). Proof: the new `trusted_authorities.test.ts` failed 5 list tests before the screen's `refiller` was invoked; after the fix all 8 pass. Scenario 187 now shows `issuer-mismatch` and `issuer-already-trusted`; scenario 188 carries a trust row through export/import (proof: mapping the export section away failed it with an empty list). T45 removes an authority and checks `unknown-authority` in `roym_trust_e2e.rs` and `roym-trust.spec.ts` (both passed); T57's comment names the older tests as the behaviour guard.

## Code review round 2 — Claude Opus 5.5 (Claude Code), 2026-12-16

Reviewed: the round 1 fixes in `f1ada8eb`, `bf9c94cb`, `841d0fed`, `71a251f0`, `9894cbfa` and `66743bd7`, as `git diff 96374bc2..66743bd7`, and the code they touch. Checkout: the main checkout, not a git worktree; `git pull` brought the six commits.

**Summary:** all 12 items of round 1 are confirmed fixed in the code. CI fails, because the R3 fix breaks 4 Playwright tests (R15). 3 new findings: 1 blocker (R15), 0 major, 2 minor (R13, R14). 3 open.

### Round 1 items, confirmed

- **R1.** `try_group` ([verify.rs:218-251](../../../../crates/roym_federated_query/src/verify.rs#L218)) tries the copies newest claimed first, and each try counts against `MAX_ENVELOPE_CHECKS`. `check_claims` makes a copy the winner only when the verified `intent_id`, `record_id` and `issued_at_secs` equal the row's claims. A failed copy is refused for its own source only. The two cases of round 1 are tests in `tests/verify.rs`, and the rule is in the Deviations. One gap is left in the copies after the winner (R13).
- **R2.** The `Labeler` ([trust.rs:63-91](../../../../crates/roym_federated_query/src/trust.rs#L63)) keeps one `SourcePairs` table for each source, keyed by the pair's index in that source. So no source reuses another source's verified evidence. `MAX_PAIR_CHECKS` is one count for the whole find. The test with two sources runs both orders. The Deviations text says "once per pair per source page".
- **R3.** `trust.add { address, issuer_did }` refuses `issuer-mismatch` and `issuer-already-trusted` ([trust.rs:57-93](../../../../crates/roym_directory/src/app/trust.rs#L57)). The Hub sends the DID it showed, and does not offer an issuer that is on the list. Scenario 187 runs both refusals on both builds. D-EM-8 records the rule. The owner still has to confirm D-EM-8, because it changes the plan's B7 rule.
- **R4.** The hostile page has 20 forged results and 50 valid ones from distinct members. The first 35 members have 2 trusted pairs with 4 credentials and 4 revocations each, and the first pair is expired, so both pairs are checked. That is 70 envelope checks and 70 full evidence checks. The WASM test checks the labels, `check-limit` for the last 15 and a time under 5 s.
- **R5.** `dedupe_source` keeps each page's own order for every source ([merge.rs:90-116](../../../../crates/roym_federated_query/src/merge.rs#L90)). There is a merge test with one page in price order.
- **R6.** `remember` keeps a row written at the trusted authority's address and keeps a newer row. `check-status` writes through `remember_authority` ([held.rs:74-130](../../../../crates/roym_directory/src/app/held.rs#L74)). The parity test is the case of round 1.
- **R7.** `MembershipLabel::Verdict` carries `issuer_did` for every verdict, and the Hub shows "Check again" for each one. A Vitest case checks a suspended verdict.
- **R8.** `AGENTS.md`, `system-architecture.md`, the developer guide, the integrated experience spec and the backlog no longer name `directory.search` or a pinned issuer as current. The only mentions left are in "Recently resolved" rows and one row about filters that went away with it.
- **R9.** The unused constants and the `open_to` and `extension` index columns are gone. The comments are correct. `client_find.rs` leaves the cursor and the clamp to the library, and `TooManySources` is an internal error again. The removal of `serde_str` left its doc comment behind (R14).
- **R10.** The listed inline paths are now imports. Three test lines are left (R14).
- **R11.** The labeler indexes pairs by member once, judges from a reference, returns an index, and uses plain fields with `&mut self`. `browse-source` builds it once.
- **R12.** `roym_trust_e2e.rs` and `roym-trust.spec.ts` remove the authority and check `unknown-authority`. `trusted_authorities.test.ts` covers list, remove, offer and failure. Scenario 187 shows both refusals. Scenario 188 carries a trust row through export and import. T57's comment names the older `evaluate` tests.

### Also checked

- **CI.** `gh pr checks 439` on `66743bd7`: lints, the six test shards and the CLA check pass. **Playwright E2E fails** (4 failed, 38 passed), so the CI Pipeline fails too; see R15. The fix evidence in status.md ran only `roym-trust.spec.ts`, not the whole Playwright suite.
- **Test counts.** `cargo nextest list`: 366 `dual_build_parity`, 187 `method_contract`, and 1 234 for `roym-core`, `federated-query`, `directory` and `roymctl`. They match status.md.
- **The Playwright spec.** The shared search step now accepts "already trusted" in place of the tick. That is right, because the spec is serial and the first test trusts the authority. The later tests still need the trust to pass, so a broken offer still fails the spec.
- **What I ran.** One temporary unit test in `roym_federated_query` to prove R13. I removed it; the tree is clean.

### Findings

#### R13 — minor — The copies after the winner are listed as sources without a check

*Where:* [verify.rs:282-303](../../../../crates/roym_federated_query/src/verify.rs#L282) (`build_verified_hit` lists every copy that did not fail, and only copies up to the winner were tried); [verify.rs:318](../../../../crates/roym_federated_query/src/verify.rs#L318) (`versions_differ` comes from the claimed `record_id` of those copies).

*Problem.* `try_group` stops at the first copy that passes. The copies after it are never verified. But `build_verified_hit` still lists each of them as a source of the hit, with its claimed `record_id` and `received_at_secs`. `versions_differ` is computed from those claims. On `main`, every listed source's copy was verified.

*Failure case.* I proved it with a temporary unit test. Exchange A serves offering X. Exchange H serves a row with X's `intent_id`, `record_id` `"rec_forged"`, an older `issued_at_secs` and the envelope `"garbage"`. The hit lists both A and H as sources, `versions_differ` is `true`, and nothing is refused. So any exchange can appear as a source of any honest offering it knows the id of, and can make the Hub say that versions differ. The content and the labels stay correct: the content comes from A's verified copy, and H's label line comes from H's own evidence, which is verified.

*Fix.* A later copy whose envelope is byte-equal to the winner's is the same signed record, so list it with no new check. Verify any other later copy, counting against `MAX_ENVELOPE_CHECKS`. List it only if it passes `check_claims`, and refuse it for its own source if it fails. When the budget is spent, leave the unchecked copies out. Compute `versions_differ` only from listed copies. Add the case above as a test.

*Status:* Fixed (716c4c7f). Proof: listing every later copy without a check failed `a_later_unverified_copy_is_not_listed_as_a_source` (the hit listed `did:key:sH` and `versions_differ`); restoring the claims check and budget passed it and `an_identical_later_copy_is_listed_as_a_source`. Later copies with the winner's bytes are listed without a new check; any other later copy is verified within `MAX_ENVELOPE_CHECKS`, listed only when it passes `check_claims`, otherwise refused for its own source; unchecked copies past the budget are omitted, and `versions_differ` uses only listed copies. The change doc records the rule.

#### R14 — minor — Two leftovers from the round 1 cleanup

*Where:* [app.rs:215-221](../../../../crates/roym_directory/src/app.rs#L215) (the doc comment of the removed `serde_str` now sits on `pub async fn invoke`); [directory_find.rs:537](../../../../crates/roym_web/tests/dual_build_parity/directory_find.rs#L537) and [:558](../../../../crates/roym_web/tests/dual_build_parity/directory_find.rs#L558), and [trust_harness.rs:534](../../../../crates/roym_web/tests/dual_build_parity/trust_harness.rs#L534) (`super::trust_hostile::…` inline paths).

*Problem.* The comment above `invoke` describes a serde helper that no longer exists, so `cargo doc` shows it as the documentation of the service's entry point. The three test lines break the import rule that R10 fixed elsewhere.

*Failure case.* A reader of `invoke` reads about "a value's own serde wire spelling" and looks for the wrong thing.

*Fix.* Delete the seven comment lines above `invoke`. Add `use super::trust_hostile;` and call `trust_hostile::hostile_issuer_did(…)` and `trust_hostile::hostile_target_response(…)`.

*Status:* Fixed (53d8c8fb). The stale serde comment above `invoke` is deleted, and `directory_find.rs` and `trust_harness.rs` import `trust_hostile` and call it through the module path.

#### R15 — blocker — The R3 fix breaks four Playwright tests in `roym-hub.spec.ts`

*Where:* [roym-hub.spec.ts:588-593](../../../../crates/substrate/tests/e2e/tests/roym-hub.spec.ts#L588) (`tickTrustOffer` waits for `.trust-offer-tick`); its 11 callers, from :626; `removeAllSources` just above it (removes sources, not trusted authorities); the Hub's [trusted_authorities.ts](../../../../crates/roym_web/ui/src/screens/trusted_authorities.ts) (`offerAuthority` shows `.trust-offer-already` and no tick for an issuer already on the list).

*Problem.* The tests in this spec share one Hub. Test 14 adds the loopback directory and ticks its authority. Each later test removes its sources but keeps the trusted authority. Before R3's fix, a second tick replaced the row. Now the Hub shows "already trusted" and no tick, so `tickTrustOffer` waits 15 s and fails. The fix changed `roym-trust.spec.ts` for the same reason, but not this spec.

*Failure case.* CI on `66743bd7`: tests 16, 18, 22 and 23 fail, and so do their retries, at `roym-hub.spec.ts:590`, `locator('.trust-offer-tick')` not found. The PR cannot merge while this check is red.

*Fix.* Make each test start with no trusted authority: in the reset helper next to `removeAllSources`, also remove every `.trust-authority-row`. Then `tickTrustOffer` stays strict and still tests the tick in every caller. (Accepting `.trust-offer-already` in `tickTrustOffer`, as `roym-trust.spec.ts` does, also works, but then this spec no longer checks the tick after test 14.) Run the whole Playwright suite (`mise run test:e2e`) before you mark this fixed.

*Status:* Fixed (341f7f56). Proof: removing the trusted-authority removal loop from `removeAllSources` made `roym-hub.spec.ts` test 16 fail at `.trust-offer-tick` after test 14 trusted the authority; restoring the reset fixed it. Demo story 70 also accepts an already trusted authority and passes the issuer to its terminal `roym trust add`. Whole suite `mise run test:e2e` passed: 84 browser tests, 4 multihop tests and 19 demo tests (107 passed).

## Code review round 3 — Claude Opus 5.5 (Claude Code), 2026-12-16

Reviewed: the round 2 fixes in `716c4c7f`, `53d8c8fb`, `341f7f56` and `5810a910`, as `git diff 274590e9..5810a910`. Checkout: the main checkout, not a git worktree; `git pull` brought the four commits.

**Summary:** R13, R14 and R15 are confirmed fixed. No new findings. 0 blockers, 0 major, 0 minor. 0 open.

### Round 2 items, confirmed

- **R13.** `try_group` ([verify.rs:218-263](../../../../crates/roym_federated_query/src/verify.rs#L218)) keeps going after the winner. A later copy with the winner's envelope bytes is listed only when its claims match the winner's verdict. Any other later copy is verified inside `MAX_ENVELOPE_CHECKS`, listed only when `check_claims` passes, and refused for its own source when it fails. A copy past the budget is left out. `build_verified_hit` lists only `listed`, and `versions_differ` comes only from them. The case of round 2 is the test `a_later_unverified_copy_is_not_listed_as_a_source`; `an_identical_later_copy_is_listed_as_a_source` covers the cheap path. The Deviations text says the same.
- **R14.** The doc comment above `invoke` is gone. `directory_find.rs` and `trust_harness.rs` import `trust_hostile` and call it through the module.
- **R15.** `removeAllSources` in `roym-hub.spec.ts` also removes every trusted authority, so `tickTrustOffer` stays strict. Demo story 70 accepts "already trusted" (its two stories share Alice's Hub) and passes `--issuer` to `roym trust add`, which the CLI now requires.

### Also checked

- **CI.** `gh pr checks 439` on `5810a910`: every check passes, Playwright E2E included. The first run of Test 6/6 failed in `keyed_call_in_batch_timing_out_within_grace_records_dead_letter` (`crates/router/tests/proxy_call_all.rs:212`, "expected 1 dead letter"). This PR does not change `crates/router` or `crates/rpc`, the test passed on `66743bd7`, and it passed 5 of 5 times locally. It waits for a row on a loaded runner, so it is a timing flake that this PR does not cause. I re-ran only that job, and it passed.
- **No new problems** in the four commits.
- **Still open for the owner:** D-EM-8 changes the plan's B7 rule (a second add for the same issuer no longer replaces its address). The owner should confirm it before merge.

## Code review round 1 of part 2 — Claude Opus 5.5 (Claude Code), 2026-12-17

Reviewed: part 2 of F1a (S7 to S12: the `membership` authority, the exchange status cache and drive, policy admission and the publish-time read, hides, split backups, the Hub SynOrg screen and `roymctl membership`). [PR #440](https://github.com/syneroym/syneroym/pull/440), `git diff 3fb59f60...e8b5dc1d`. `3fb59f60` is the merge of part 1 ([PR #439](https://github.com/syneroym/syneroym/pull/439)) on `main`. The part 2 commits are `f13ae67e`, `d234346b`, `b0352b8d`, `5905f46a`, `1e277a60`, `e6f3c34a` and `e8b5dc1d`.
Checkout: the main checkout `/Users/pari/gitSyneroym/syneroym`, not a git worktree. `git pull` said "Already up to date".
This is the first round for part 2, so there are no open R items to re-check. R1 to R15 are part 1 items and were closed in round 3.

**Summary:** 0 blockers, 3 major, 11 minor (R16 to R29). 14 open.

### What was checked and found correct

- **CI.** `gh pr checks 440` passes on `e8b5dc1d`: CI Pipeline, Lints, Playwright E2E, the six test shards and the CLA check. Benchmarks and Coverage are skipped, as usual. I did not run the full suite or `mise run verify`.
- **Test counts.** `cargo nextest list -p syneroym-roym-web` gives 575 tests (381 `dual_build_parity`, 188 `method_contract`, 6 lib) and 1 ignored measurement. This matches status.md. I did not count the Hub UI (1,084) or the workspace nextest total (6,446).
- **Access control.** `membership.invoke` runs the admit wire table first, then `admit::require_internal_method(&["membership.changes"])`, then dispatch. `WIRE_REACHABLE` has `membership.info` and `.status` Open and `.changes` VerifiedOnly, and a wire caller of `.changes` gets `-32013` (T15, scenarios 77 and 78). The `web` routes send `membership.*` by exact rows (no `.changes`) and `member.`, `credential.`, `revocation.` by prefix to `membership`. The directory reads `membership` through `CallTarget::Dependency("membership")`, so the call arrives as `Caller::Internal`.
- **Wiring (D-F1a-10, D-F1a-11).** `roym.toml` has the `membership` service. `directory` has `depends_on = ["catalog", "membership"]` and the wake `on_events = ["membership.status"]`, `every_secs = 60`, `timeout_ms = 5000`. `ROYM_BINDINGS` has the `(directory, membership)` edge. The generic init in `runtime/roym.rs` keeps `.with_event_bus`.
- **The feed (D-F1a-4).** A change read orders by `(updated_at_secs, member_did)` with the cursor; a full read (`since_secs` 0) orders by member and returns `next.since_secs` 0. A `since` older than 30 days answers `reload`. The change read still sorts in the guest; the backlog has that row.
- **Status rows and events (D-F1a-5).** Unchanged evidence writes nothing and records no event. `membership.import` rebuilds the rows and records one bulk `membership.status` event with subject `"*"` (T52, two tests in `events.rs`).
- **The cursor and the time bound (D-EM-5, D-EM-6).** `drive_until(now + 3000)`, the policy rewrite finishes first, at most 5 rounds. A page cut by the time bound keeps the position of the last finished member. The next pass starts 60 s before the earlier pass started.
- **Publish-time read (D-EM-2).** A member with no cache row is read once from `membership.status` at publish. A refusal is `{admission: "not-admitted", verdicts}`. A publish that `refuse_if_hidden` refuses is checked before the rate limit.
- **The listed window (D-F1a-6).** `listed_window_for` takes the union of the authority windows; a missing row gives `(0, 0)`; Open mode gives `(0, OPEN_LISTED_UNTIL_SECS)`; the hide cut is applied last. But see R16 for a rule that the plan does not have.
- **Hides (D-F1a-8).** `directory.hide`, `.unhide` and `.decisions` are owner-only; the hide window is cut from the listed window; scope is checked.
- **Backups.** The directory refuses an unknown section before any write, rebuilds the index, and resets the authority state. `membership` export and import carry their own sections (T29, T36 in `bundles.rs`).
- **The proofs in parity.** T20, T51, T24, T56, T17, T27, T22, T23, T54 and T55 in `directory_status.rs` run on both builds. T44 in `roym_trust_e2e.rs` waits 5 s for the wake, which is inside the 60 s interval.
- **Sizes.** No production file passes 800 lines. In `xtask/oversized-test-files.txt`, `directory.rs` went from 956 to 936 and `helpers.rs` from 1 145 to 1 009. The duplication ceiling went from 6.8 to 6.7. The diff adds no `TODO` or `FIXME`.
- **Change docs.** D-EM-1 to D-EM-8 in the EM doc are unchanged. The part 2 Deviations are written there, including "friends to empty". The EM doc stays `draft`, as part 3 is still to come.
- **What I ran.** `mise run build:roym` (172 s, it rebuilt the WASM, the artifacts were older than the commits). One temporary unit test in `status_cache/tests.rs` (R16). One temporary parity test with 3 000 members in `directory_status.rs`, on the WASM build (R17). I removed both; the tree is clean.
- **Process note, no finding.** Q1 said parts 1 and 2 go in PR 439. PR 439 merged with part 1 only, and part 2 is in draft PR 440 on the same branch. Both PRs are reviewed, so nothing is lost, but status.md still says "Q1 two PRs: parts 1 and 2 in PR 439" (R29).

### Findings

#### R16 — major — A rule that is not in the plan unlists valid members for part of every day

*Where:* [status_cache.rs:29](../../../../crates/roym_directory/src/app/status_cache.rs#L29) (`STATUS_STALE_SECS` 86 400) and [:125-127](../../../../crates/roym_directory/src/app/status_cache.rs#L125) (`row_is_fresh` on `row.read_at_secs`); it is used in `window_for_authority` [:156](../../../../crates/roym_directory/src/app/status_cache.rs#L156), in `listed()` [:213](../../../../crates/roym_directory/src/app/status_cache.rs#L213) and in `valid_pairs_for` [:688](../../../../crates/roym_directory/src/app/status_cache.rs#L688). The full read runs every `FULL_READ_INTERVAL_SECS` 86 400 [:32](../../../../crates/roym_directory/src/app/status_cache.rs#L32), and `last_full_secs` is set when the full read ends [:491](../../../../crates/roym_directory/src/app/status_cache.rs#L491).

*Problem.* D-F1a-6 says a missing row gives `(0, 0)` and says nothing about an old row. The rule for stale rows is EM-14, and it is in F1b. The code treats a row older than 24 h as missing. A change read returns only the members whose row changed, so the `read_at_secs` of a stable member moves only at a full read. A full read starts 24 h after the last one ended. So each row is older than 24 h for the time of one full read plus the next drive. In that time the member is unlisted, and browse pages carry no `memberships` pair for them. With many members, or with a full read cut by the 3 s budget, the gap grows.

*Failure case.* I proved it with a temporary unit test. A member has a valid cache row with `read_at_secs` = now − 86 401. The authority state has `last_ok_secs` = now − 60 and `last_full_secs` = now − 86 300, so no full read is due. One `read_feed_round` with an empty change page runs. Then `listed()` does not return the member. The authority answered a minute ago, and the member is valid. Every member of a SynOrg whose status did not change disappears from the exchange's browse once a day.

*Fix.* Remove `row_is_fresh` from the three call sites in F1a, so a row counts until a read replaces it, as D-F1a-6 says. Keep the stale rule for F1b, and there base it on the authority's `last_ok_secs` (the feed answered) and not on the row's own read time. Add the case above as a unit test. If you want to keep a stale rule in F1a, write it as a Deviation in the EM doc with its reason, and make the full read start before any row can pass the limit (for example, full read every 12 h with a 24 h limit), with the same test.

*Status:* Fixed (efa6d1ec). The 24 h stale guard is removed from the window lookup, browse listing and valid-pair checks. Proof: restoring the `read_at_secs` stale check failed `an_old_cache_row_still_lists_a_valid_member`; after removing it the test passed.

#### R17 — major — Every `membership.changes` call reads every stable row older than 30 days

*Where:* [changes.rs:39-61](../../../../crates/roym_membership/src/app/changes.rs#L39) (`prune_empty_rows`: `query_all_with_ids` with `updated_at_secs <= now − 30 days`, then at most 100 deletes); [:133-135](../../../../crates/roym_membership/src/app/changes.rs#L133) (it runs on every call, and its error fails the call).

*Problem.* The prune wants to delete empty rows older than 30 days. But the filter selects every row older than 30 days, empty or not, and decodes all of them with their evidence. A SynOrg where most members are stable has most rows in that set. The exchange calls `membership.changes` at least once a minute and once per page of a full read. So each call pays a full scan of the stable rows. The plan's 7.3 says full scans on every drive are avoided. Also, a prune error answers `internal_error` for the whole changes read, though the pages were already built.

*Failure case.* Measured on the WASM build with a temporary parity test: 3 000 members, each with about 1.5 KB of evidence. When the rows are older than 30 days, a drive that does a full read takes about 0.92 to 1.05 s, and a steady drive takes 66 ms. With recent rows, the same drives take 0.54 to 0.63 s and 27 ms. The extra time grows with the number of stable members times their evidence size, and it eats into the 3 s drive budget and the 2 s call timeout. At about 10 000 members the full read cannot finish a page.

*Fix.* Select only empty rows. For example, store `empty_since_secs` (set when the evidence becomes empty, cleared when it is not), index it, and query `empty_since_secs <= now − 30 days` with a limit of 100. Or prune in the wake of `membership`, not in the read. Log a prune error and still answer the page. Add a test that a changes call with many old non-empty rows reads no more than the page.

*Status:* Fixed (efa6d1ec). Status rows carry `empty_since_secs`; `membership.changes` queries only empty rows older than 30 days with limit 100, and a prune failure no longer fails the page. Proof: changing the prune filter back to `updated_at_secs` failed `old_non_empty_rows_are_not_read_or_pruned`; restoring the empty filter passed.

#### R18 — major — Moved and changed code lost its "why" comments

*Where:* (lines at `origin/main` → now)
- `standing.rs` → [status.rs](../../../../crates/roym_membership/src/app/status.rs): the invariant of the cap in `select_evidence_decisions` (main :57, now :60) and the reasons of its two branches; the revocation dedupe note; the field docs of `IssuedRecordRow` (main :17, now :26); the order note of `rebuild_all` (main :218, now :196).
- `credential_ops.rs`, `moderation_ops.rs` (moved to `roym_membership`): the two "idempotent retry after a partial failure" notes, the reason for refusing a supersede, why `until_secs` has its type, why `VerifyOptions` is scoped (it is not `Send`), and the docs of `upsert_member` and `list_issued`.
- `search_ops.rs`: `listed` (main :356) and `rewrite_listed_windows` (main :386) moved into `status_cache.rs` without their notes (why the second guard exists; why a rewrite puts and does not delete, for a crash).
- `publication_ops.rs`: the note on `require_member` (a withdrawal never reaches it, so a suspended member can still take an offering down).
- directory `synorg.rs`: in `info`, why a refusal must look like a network fault, and why the prune is best effort.
- directory `app.rs`, `api.rs`, `backup.rs`: the module doc on the two halves, the full reason for `NODE_STATE`, the index docs of `search_runs` and `search_index`, what `issuer_did` `None` means, the reason for `WIRE_REACHABLE`, and the note that `SECTIONS` is derived.
- Hub `synorg.ts` and `synorg_exchange.ts`: the reason for the roster refusal and the doc of `buildLimitEditor`.

*Problem.* The review rules ask for function bodies moved without lost "why" comments. These comments hold invariants (the decision cap, the idempotent retry, the non-`Send` scope, the crash note) that a later change will break when nobody can read them.

*Failure case.* A developer changes `select_evidence_decisions` to cap after the dedupe. Without the comment, nothing says that the cap must keep the newest decision per subject, so a suspension can drop out of the evidence and a suspended member reads as valid.

*Fix.* Restore each comment from `origin/main` next to the moved code, reworded only where a name changed. Run `git diff origin/main...HEAD -M --stat` and, for each moved file, `git diff -M origin/main...HEAD -- <old> <new>` and check every removed `//` and `///` line.

*Status:* Fixed (efa6d1ec, 6429f824, 4bc7dcc2). Restored the lost why comments from `origin/main` in the moved membership modules, the exchange app/api/backup/synorg/search files, the status cache, and the Hub screens.

#### R19 — minor — A crash between the cache write and the index rewrite is not repaired, and the backlog says it is

*Where:* [status_cache.rs:386-422](../../../../crates/roym_directory/src/app/status_cache.rs#L386) (`store_member_row` writes the cache row first, then calls `rewrite_listed_windows`; when the evidence is unchanged it only updates `read_at_secs` and returns); [:474-492](../../../../crates/roym_directory/src/app/status_cache.rs#L474) (the end of a full read deletes cache rows with `read_at_secs < started` and rewrites no window); the "crash between standing write and index rewrite" row in `deferred-backlog.md` "Recently resolved"; the plan's 7.3 ("a crash leaves an old window that the next read fixes").

*Problem.* If the node stops after the cache write and before the rewrite, the next read finds the same evidence in the cache and skips the rewrite. The index keeps the old window until the evidence changes again. And when a full read deletes a member's cache row, the member's index window stays, though D-F1a-6 says a missing row is `(0, 0)`.

*Failure case.* A member is suspended. The drive writes the new evidence to the cache, and the node stops before the rewrite. After restart, every read sees unchanged evidence. The suspended member stays listed until their credential ends.

*Fix.* Rewrite the windows first and write the cache row last, or compare the stored index window with the computed one when the evidence is unchanged. After the delete at the end of a full read, rewrite the windows of the deleted members. Move the backlog row back to the open list until this is fixed, and add a test that stops between the two writes (a test hook or a direct write of only the cache row).

*Status:* Fixed (efa6d1ec). `CacheRow.listed_windows_synced` is written false before the index rewrite and true after it, so an unchanged read finishes a crashed rewrite; the full read also rewrites windows of deleted members. Backlog row updated in `f437ccb7`. Proof: ignoring the marker failed `an_unsynced_cache_row_repairs_its_index_window`; restoring the repair passed.

#### R20 — minor — The policy wire types break their module's rules

*Where:* [method/directory.rs:3-7](../../../../crates/roym_core/src/method/directory.rs#L3) (module rule: never `deny_unknown_fields`); `AuthorityRef` [:104-111](../../../../crates/roym_core/src/method/directory.rs#L104) and `PublishingPolicy` [:113-120](../../../../crates/roym_core/src/method/directory.rs#L113) use `deny_unknown_fields`, and so do `FriendRef` (:164) and `ExchangeSettings` (:172); `PublishingPolicy.mode` has `#[serde(default)]` and `PolicyMode` defaults to `Open` [:96-103](../../../../crates/roym_core/src/method/directory.rs#L96); `DirectoryInfoOutput.policy` has `#[serde(default)]` [:76-77](../../../../crates/roym_core/src/method/directory.rs#L76) under the comment "a default here would make a false claim"; `label` has no length bound.

*Problem.* EM-10 (F0 P18) says the policy has no default. With the default, `policy: {}` or `{authorities: [...]}` without `mode` becomes Open without an error. And a `directory.info` answer from a newer node that adds a field to the policy fails to parse on this node, because the parse refuses unknown fields. A missing policy in an info answer is read as "open", which is the false claim the comment warns about.

*Failure case.* An operator sets `{"policy": {"authorities": [A]}}` and forgets `mode`. The exchange becomes open to everyone, and nothing tells them.

*Fix.* Make `mode` required in the settings input and in `DirectoryInfoOutput`; make `policy` required in `DirectoryInfoOutput`. Keep `deny_unknown_fields` only on the input types that `set-settings` parses, and remove it from the types read from another node. Bound `label` (for example 64 characters) with a `-32602` refusal. Add method-contract tests for a missing `mode` and for an unknown policy field in an info answer.

*Status:* Fixed (6429f824, 4bc7dcc2). `policy` and its `mode` are required, core wire types no longer use `deny_unknown_fields`, authority labels are bounded to 64 bytes, and method-contract tests cover missing mode and unknown info-policy fields. Proof: restoring the mode default and `deny_unknown_fields` failed `directory_policy_requires_mode_and_ignores_unknown_info_policy_fields`; restoring the fix passed.

#### R21 — minor — The drive keeps its state too late and loses errors

*Where:* [status_cache.rs:563-617](../../../../crates/roym_directory/src/app/status_cache.rs#L563) (`read_feed_round` saves the state once, at the end; a call error returns with `?`); [:527-560](../../../../crates/roym_directory/src/app/status_cache.rs#L527) (`read_one_change_page` starts a call without checking the deadline, and drops `done` on a reload page: `let _ = done;`); [:523](../../../../crates/roym_directory/src/app/status_cache.rs#L523) (`let _ = (host, settings, authority, deadline_ms);`); [:315-364](../../../../crates/roym_directory/src/app/status_cache.rs#L315) (`read_member_status`).

*Problem.* (1) D-EM-6 says the cursor is saved after each page. Here a round reads a change page and a full page and saves once. If the full page call fails, the `?` returns before the save, so the change page's progress is lost and is read again. (2) On the drive path a feed error is never written to `last_error`, so `directory.info` and the Hub cannot show that the authority does not answer. (3) A call starts even when the 3 s budget is almost spent; with the 2 s call timeout the drive can run past the 5 s wake timeout. (4) `read_member_status`, the publish-time read, sets `last_ok_secs` and, when no state exists, creates one with `since_secs` 0. The next drive's change pass with `since` 0 is then a full read in member order. (5) Two `let _ =` lines are dead code.

*Failure case.* The full page call times out on every drive (a large SynOrg). The change page is read and stored, but its cursor is never saved, so every drive reads the same change page again, and `last_error` stays empty.

*Fix.* Save the state after each page and before any `?`. Write `last_error` when a feed call fails, then save. Check `clock::now_ms() + DEFAULT_SOURCE_TIMEOUT_MS <= deadline` before each call. In `read_member_status`, do not touch `last_ok_secs` of the feed and do not create a feed state. Remove the dead lines and the unused parameters. Add a test where the full page fails after a change page.

*Status:* Fixed (efa6d1ec). Each feed page saves its state before another call or error can drop it, feed failures write and save `last_error`, calls check the remaining budget first, `read_member_status` leaves feed state alone, and dead lines are removed; feed code moved to `status_cache/feed.rs`. Proof: removing the full-page error save failed `a_failed_full_page_keeps_the_change_page_cursor_and_error`; restoring it passed.

#### R22 — minor — The import's drive budget starts after the unbounded rebuild

*Where:* [backup.rs:114-131](../../../../crates/roym_directory/src/app/backup.rs#L114).

*Problem.* The import rebuilds the whole search index, deletes the authority states, and only then computes `deadline` for `drive_until`. The rebuild has no bound, so the import can take much longer than 3 s, and the drive still gets a full 3 s after it.

*Failure case.* An import with 5 000 publications takes 4 s to rebuild, then the drive adds 3 s. A caller with a 5 s timeout sees the import fail, though it finished.

*Fix.* Compute the deadline once at the start of the import, or do not drive in the import and record the wake event, so the normal drive does the work.

*Status:* Fixed (efa6d1ec). `directory.import` computes its drive deadline once at the start of the import, before the rebuild.

#### R23 — minor — Admission reads membership also when the policy is Open

*Where:* [admission.rs:38-51](../../../../crates/roym_directory/src/app/admission.rs#L38) (the loop over authorities and the publish-time read run before [:70](../../../../crates/roym_directory/src/app/admission.rs#L70) checks `PolicyMode::Open`).

*Problem.* In Open mode the verdicts are not used, but each publish still calls `membership.status` for each listed authority and can write the cache and the authority state. This is work and writes that D-EM-2 does not ask for.

*Failure case.* An Open exchange with an authority in its list makes one sibling call per publish, and a slow `membership` slows every publish.

*Fix.* Return early for Open mode before the loop. Add a parity check that an Open publish makes no `membership.status` call.

*Status:* Fixed (efa6d1ec). Open mode returns before the authority loop, so an open publish makes no membership call and writes no cache or authority state. Proof: putting the loop back in open mode failed `an_open_publish_makes_no_membership_status_call_parity`; the early return passed it.

#### R24 — minor — A failed read of hide decisions lists a hidden offering

*Where:* [hide_ops.rs:124-139](../../../../crates/roym_directory/src/app/hide_ops.rs#L124) (`load_intent_decisions_best_effort` turns a read error into no rows; `cut` then returns the base window); also used in `active_hide_for_intent` [:344-349](../../../../crates/roym_directory/src/app/hide_ops.rs#L344).

*Problem.* A hide is a moderation decision. If the decisions read fails, the window is written as if there were no hide, and the index keeps it until the next rewrite.

*Failure case.* The owner hides an offering. Later a data-layer error happens during a rewrite of that member's windows. The offering is listed again.

*Fix.* Return the error from `cut` (the rewrite then fails and is tried again), or return `(0, 0)` on an error. Keep best effort only where the answer is shown and not stored.

*Status:* Fixed (efa6d1ec). `hide_ops::cut` propagates a decision read error (and ensures the decisions collection exists), so a failed rewrite is retried instead of listing the hidden offering; best effort remains only for the shown-not-stored check.

#### R25 — minor — The `friends` field and the Hub Friends editor belong to F5

*Where:* `ExchangeSettingsInput.friends` in directory [synorg.rs:44](../../../../crates/roym_directory/src/app/synorg.rs#L44) and :64; `MAX_FRIENDS` in [method/directory.rs:90](../../../../crates/roym_core/src/method/directory.rs#L90); the Friends editor in the Hub `synorg_exchange.ts`.

*Problem.* The plan's B12 settings do not have friends. The Deviations say "friends to empty", but the Hub shows an editor that saves a list with no effect, so an operator can think that friends work.

*Failure case.* An operator adds a friend exchange and expects its offerings to show. Nothing changes, and nothing says why.

*Fix.* Remove the Hub editor in F1a (keep the field empty on the wire if the schema needs it), or label it "not used yet". Write the reason in the Deviations entry.

*Status:* Fixed (4bc7dcc2). The Hub Friends editor and its six string ids are removed in F1a; the wire field is preserved and the reason is recorded in the EM change doc (`f437ccb7`).

#### R26 — minor — The Hub names an authority by the exchange's label

*Where:* [screens/directory.ts:267](../../../../crates/roym_web/ui/src/screens/directory.ts#L267) (`name: authority.label || info.name`).

*Problem.* Part 1 (P8 fix 3, R3) shows an authority's name as self-reported by the authority. Here the offer shows the label from the exchange's policy, which the exchange wrote. The stored name in `trust.add` comes from the authority's own `membership.info`, so the offer and the stored row can differ.

*Failure case.* An exchange labels a stranger's authority "City Plumbers Guild". The person trusts it under that name, and the list later shows a different name.

*Fix.* Show the name from the authority's own `membership.info`, and show the exchange's label only as "the exchange calls it …". Add a Vitest case.

*Status:* Fixed (4bc7dcc2). New local owner method `trust.probe { address }` asks the authority's own `membership.info` without storing; the offer shows that self-reported name and keeps the exchange label separate. Proof: using the exchange label as the name failed both the `trusted_authorities` and `directory` Vitest cases; restoring the fix passed them.

#### R27 — minor — Settings tests were deleted and not replaced, and two proofs are weaker than the plan

*Where:* `roym_core/src/directory.rs` (the five `SynOrgSettings` validation tests were deleted with the type); `roym_membership` unit tests (`assert_no_outbound` is called in only 3 of them); T54 in `dual_build_parity/directory_status.rs`.

*Problem.* There are no tests for the validation of `ExchangeSettings` and `AuthoritySettings`: name bounds, retention bounds, category codes, area caps, `status_cache_secs` bounds, members mode without an authority, `MAX_POLICY_AUTHORITIES`, `MAX_FRIENDS`. T18 says every `membership` module checks, at the end, that it made no outbound call. T54 seeds only members with empty evidence and no offerings, so the cost of the per-member index rewrite is never measured.

*Failure case.* A change drops the check for members mode without an authority. No test fails, and an exchange can be set to admit nobody.

*Fix.* Port the five deleted tests to the two new settings types and add the bounds above. Call `assert_no_outbound` at the end of every `membership` unit test. Give T54's members valid evidence and one offering each.

*Status:* Fixed (efa6d1ec, 6429f824). Settings validation tests cover the ported checks and new bounds; every membership unit test calls `assert_no_outbound`; T54 seeds valid credentials and one offering per member and asserts the window rewrite. Proof: disabling the members-mode authority check failed `exchange_members_mode_needs_an_authority`, and skipping the window rewrite failed T54 with 0 of 3,000 windows rewritten; restoring both passed.

#### R28 — minor — Inline paths and a duplicate settings type

*Where:* [changes.rs:31](../../../../crates/roym_membership/src/app/changes.rs#L31) (`syneroym_app_host::types::data_layer::RecordReadValue`); `status.rs` (`syneroym_app_host::types::data_layer::IndexDefinition`, `syneroym_app_host::AppDataLayer::delete_many`, `syneroym_roym_core::person::is_did_key`); membership [synorg.rs](../../../../crates/roym_membership/src/app/synorg.rs) (`syneroym_roym_core::method::membership::AuthoritySettings`, `::directory::Member`, `::area::Area`) and `AuthoritySettingsInput` [:21-60](../../../../crates/roym_membership/src/app/synorg.rs#L21), which copies `AuthoritySettings` field for field; [status_cache.rs:241](../../../../crates/roym_directory/src/app/status_cache.rs#L241), :264, :321, :752; directory [synorg.rs:44](../../../../crates/roym_directory/src/app/synorg.rs#L44); `search_ops.rs` (`syneroym_roym_core::clock::now_secs()`); `backup.rs` (`syneroym_roym_core::intent::verify_envelope`, `super::publication_ops::refuse_want`).

*Problem.* AGENTS.md asks for types by `use` and functions through their parent module, with no lines that chain many `::`. `main` had imports for several of these. The input type duplicates the wire type, so a new field must be added twice.

*Failure case.* A new field is added to `AuthoritySettings` and not to `AuthoritySettingsInput`. `set-settings` refuses it with `-32602`, though the type allows it.

*Fix.* Import the types and parent modules. Parse `AuthoritySettings` directly (it already has `deny_unknown_fields`), or derive the input from it.

*Status:* Fixed (efa6d1ec, 6429f824). Inline paths in the listed files now use imports or parent modules, and `membership.set-settings` parses `AuthoritySettings` directly, removing the duplicate `AuthoritySettingsInput`.

#### R29 — minor — Status and task text do not match the work

*Where:* the F1a row in `status.md` (sizes `directory` 1,942,310, `membership` 897,087, `web` 313,021, `obligation` 2,056,588; "Q1 two PRs: parts 1 and 2 in PR 439"); the F1a row in [task.md:26](task.md).

*Problem.* My `mise run build:roym` at `e8b5dc1d` gives `directory` 1,998,026, `membership` 922,061, `web` 318,597 and `obligation` 2,115,018. All four are larger than status.md says. The `directory` stop limit (2,290,640) still holds. Part 2 is in PR 440, not PR 439. The task row says part 1 holds "the `membership` split", but the split is part 2.

*Failure case.* The next slice measures its size against a base that is 56 KB too small for `directory`.

*Fix.* Measure the sizes again on the head commit with a fresh `mise run build:roym` and record them, with the commit. Add a note to status.md that part 2 is PR 440. Fix the task row: part 1 is one query and trust; part 2 is the `membership` split and the rest.

*Status:* Fixed (f437ccb7). Sizes were measured on `4bc7dcc2` with a fresh `mise run build:roym` and recorded in status.md, part 2 is noted as PR #440, and the task row separates part 1 from part 2.

## Code review round 2 of part 2 — Claude Opus 5.5 (Claude Code), 2026-12-17

Reviewed: the fixes for R16 to R29 in `efa6d1ec`, `6429f824`, `4bc7dcc2`, `f437ccb7` and `baaf52a5`, as `git diff 71584720..baaf52a5`, and the code they touch. [PR #440](https://github.com/syneroym/syneroym/pull/440). Checkout: the main checkout, not a git worktree; the five commits were already local and match `origin`.

**Summary:** R16 to R29 are confirmed fixed in the code. 2 new findings: 0 blockers, 1 major (R30), 1 minor (R31). 2 open.

### Part 2 round 1 items, confirmed

- **R16.** `row_is_fresh` and `STATUS_STALE_SECS` are gone from `status_cache.rs`. A row counts until a read replaces it. `an_old_cache_row_still_lists_a_valid_member` is my round 1 case. The EM doc now says F1a has no stale guard, and that F1b bases the stale rule on the authority's `last_ok_secs` (see "Also checked").
- **R17.** A status row carries `empty_since_secs`, set when it is written empty, and `status_indexes` indexes it. `prune_empty_rows` queries `empty_since_secs <= now − 30 days` with `limit: Some(100)` ([changes.rs:40-61](../../../../crates/roym_membership/src/app/changes.rs#L40)), so it reads only empty rows. A prune error no longer fails the page. `old_non_empty_rows_are_not_read_or_pruned` covers it.
- **R18.** The comments are back: the decision cap and its two branches, the revocation dedupe, the `IssuedRecordRow` field docs and the `rebuild_all` order note in `status.rs`; the idempotent-retry, supersede, `until_secs` and non-`Send` notes in `credential_ops.rs` and `moderation_ops.rs`; the second-guard and crash notes on `listed` and `rewrite_listed_windows`; the `require_member` note (now on `admit_publish`); the two `info` notes in directory `synorg.rs`; the module, index, `issuer_did`, `WIRE_REACHABLE` and `SECTIONS` docs; the Hub limit editor doc. One restored comment is now wrong in its new place (R31).
- **R19.** `CacheRow.listed_windows_synced` is written `false` before the rewrite and `true` after it, and an unchanged read finishes a rewrite that did not finish. The end of a full read reads the rows it deletes and rewrites their windows. `an_unsynced_cache_row_repairs_its_index_window` covers it. The backlog row is updated. The publish-time read sets the marker without a rewrite (R30).
- **R20.** `PolicyMode` has no default, and `PublishingPolicy.mode` and `DirectoryInfoOutput.policy` are required. No type in `method/directory.rs` uses `deny_unknown_fields`; `ExchangeSettingsInput` keeps it. `label` is bounded to 64 bytes. `directory_policy_requires_mode_and_ignores_unknown_info_policy_fields` covers both cases.
- **R21.** The feed code is in `status_cache/feed.rs`. Each page saves the state; a failed feed call writes and saves `last_error`; `has_time_for_call` refuses to start a call unless 2 s of the budget is left; `read_member_status` neither creates nor advances feed state; the dead lines are gone. `a_failed_full_page_keeps_the_change_page_cursor_and_error` is my round 1 case. One error path is left (R31).
- **R22.** `directory.import` computes its deadline once, before the rebuild ([backup.rs](../../../../crates/roym_directory/src/app/backup.rs)).
- **R23.** `admit_publish` returns before the authority loop in Open mode ([admission.rs:33-35](../../../../crates/roym_directory/src/app/admission.rs#L33)). The parity test `an_open_publish_makes_no_membership_status_call_parity` covers it.
- **R24.** `hide_ops::cut` returns the read error; best effort is left only in `active_hide_for_intent`, whose answer is shown and not stored.
- **R25.** The Hub Friends editor and its strings are gone. The wire field stays, and the EM doc says why.
- **R26.** The new owner-only method `trust.probe { address }` reads the authority's own `membership.info` and stores nothing. It is routed under `trust.` and is not in `WIRE_REACHABLE`. The offer shows that name and shows the exchange's label apart, as "what the exchange calls it". Vitest cases in `directory.test.ts` and `trusted_authorities.test.ts`, and a method-contract shape, cover it.
- **R27.** Settings validation tests are in `method/tests/directory.rs` and `method/tests/membership.rs`, including the members-mode-needs-an-authority case. Every `membership` unit test calls `assert_no_outbound`. T54 seeds valid credentials and one offering per member and checks that all 3 000 windows are rewritten on both builds.
- **R28.** The inline paths in the listed files are imports now. `membership.set-settings` parses `AuthoritySettings` directly, and `AuthoritySettingsInput` is gone. (`guest.rs` and `native.rs` keep the generated shim's paths, as every other service does.)
- **R29.** Sizes were measured again at `4bc7dcc2`; `directory` 2,010,167 is under its stop limit of 2,290,640. status.md says part 2 is PR 440. The task row puts the split in part 2.

### Also checked

- **CI.** `gh pr checks 440` on `baaf52a5`: every check passes (CI Pipeline, Lints, Playwright E2E, the six test shards, CLA). Benchmarks and Coverage are skipped.
- **What I ran.** `cargo nextest run -p syneroym-roym-directory -p syneroym-roym-membership -p syneroym-roym-core`: 959 passed. One temporary unit test in `status_cache/tests.rs` to prove R30, plus a control run of it; I removed it, and the tree is clean.
- **Sizes.** `status_cache.rs` is 594 lines, `feed.rs` 302, `status_cache/tests.rs` 485, `directory_status.rs` 700. No file passes its limit.
- **For the owner, no finding.** The fix rewrote the EM doc's EM-14 text for F1b: the stale rule will use the authority's `last_ok_secs`, not the row's `read_at_secs`. That is what R16 suggested, but it changes F1b's design while the EM doc's question 4 is open. The owner should confirm it when F1b is planned.

### Findings

#### R30 — major — The publish-time read marks a cache row "windows synced" without rewriting the windows

*Where:* [status_cache.rs:288-334](../../../../crates/roym_directory/src/app/status_cache.rs#L288) (`read_member_status` writes the cache row with `listed_windows_synced: true` at :330 and does not call `rewrite_listed_windows`); `store_member_row` [:369](../../../../crates/roym_directory/src/app/status_cache.rs#L369) (unchanged evidence and a synced row: no rewrite).

*Problem.* The field's doc says it is false until the index windows for this evidence are written. The publish-time read writes new evidence and sets it true, but the member's other offerings still have windows from the old evidence. Later the feed brings the same evidence. `store_member_row` sees equal evidence and a synced row, so it skips the rewrite. The old windows stay until the evidence changes again or the window ends. Admission calls this read when the row is missing or when the feed has not answered for `status_cache_secs` (`cache_needs_read`).

*Failure case.* I proved it with a temporary unit test. A member's cache row and index row have a credential that ends at 2 000. The publish-time read returns a new credential that ends at 9 000. Then the feed stores the same new evidence. The index row still ends at 2 000. Without the publish-time read, the same feed store rewrites it to 9 000. The bad case is the reverse: the feed has not answered for 15 minutes, a suspended member tries to publish, and the publish-time read stores the suspension. The publish is refused, but the member's existing offerings stay listed, and the feed never fixes them.

*Fix.* In `read_member_status`, write the row with `listed_windows_synced: false`. Then the next feed read rewrites the windows. Or rewrite the windows in the read. Writing `false` is simpler and keeps the publish path short. Add my case above as a unit test.

*Status:* Fixed (76856093). The publish-time read stores its cache row with `listed_windows_synced: false`, so the next feed read rewrites the member's existing index windows; the new test `publish_time_read_leaves_windows_unsynced_until_the_feed_rewrites_them` covers the case. Proof: restoring `listed_windows_synced: true` failed that test; restoring `false` passed it.

#### R31 — minor — Two small gaps left by the fixes

*Where:* [credential_ops.rs:204-209](../../../../crates/roym_membership/src/app/credential_ops.rs#L204); [feed.rs:208](../../../../crates/roym_directory/src/app/status_cache/feed.rs#L208) and [:216](../../../../crates/roym_directory/src/app/status_cache/feed.rs#L216).

*Problem.* (1) The restored comment in `credential_ops.rs` says a failed retry "leaves the member looking unrevoked until someone runs `directory.reindex` by hand". In `membership` there is no `rewrite_listed_windows` and no `directory.reindex`: the retry rebuilds the status row, and the exchange's feed rewrites the windows. (2) In `read_one_change_page`, both `store_members` calls return with `?`. On an error the page's cursor and `last_ok_secs` are not saved and `last_error` is not written, though the R21 fix says every page saves its state before an error can drop it. `read_one_full_page` handles the same error.

*Failure case.* (1) A reader of `revoke` looks for a `directory.reindex` step that this service does not have. (2) A data-layer error in the middle of a change page: the members already stored are read again (that is safe), but `directory.info` shows no error.

*Fix.* (1) Reword: "or a retry after the rebuild failed leaves the member's status row without the revocation, and the exchange's feed never sees it." (2) Handle the `store_members` error as `read_one_full_page` does: write `last_error`, save the state, return the error.

*Status:* Fixed (76856093). The revocation retry comment now names the member's status row and the exchange feed, not `rewrite_listed_windows` or `directory.reindex`. In `read_one_change_page`, both `store_members` errors now write `last_error`, save the state and return the error; `a_failed_change_page_store_keeps_state_and_error` covers the change-page case. Proof: reverting the change-page store handler to `?` failed that test; restoring it passed.

## Code review round 3 of part 2 — Claude Opus 5.5 (Claude Code), 2026-12-17

Reviewed: the fixes for R30 and R31 in `76856093` and `e0ab66e8`, as `git diff 9d780883..e0ab66e8`, and the code they touch. [PR #440](https://github.com/syneroym/syneroym/pull/440). Checkout: the main checkout, not a git worktree; both commits were already local and match `origin`.

**Summary:** R30 and R31 are confirmed fixed in the code. 1 new finding: 0 blockers, 0 major, 1 minor (R32). 1 open.

### Part 2 round 2 items, confirmed

- **R30.** `read_member_status` writes its cache row with `listed_windows_synced: false` ([status_cache.rs:330](../../../../crates/roym_directory/src/app/status_cache.rs#L330)), so the next feed read of the same evidence rewrites the member's index windows. `publish_time_read_leaves_windows_unsynced_until_the_feed_rewrites_them` is my round 2 case. I put `true` back for one run: the test failed. With the fix it passes. The EM doc's "Status cache and drive" text now says the publish-time read stores its row unsynced. A suspended member's other offerings are now cut at the next feed read that returns the suspension.
- **R31.** (1) The revocation retry comment in `credential_ops.rs` now names the member's status row and the exchange's feed. (2) Both `store_members` errors in `read_one_change_page` write `last_error`, save the state and return the error. In the reload branch the saved state already holds the restarted cursor and the started full read, so the next round goes on with the full read and does not ask for the reload again; that is correct. `a_failed_change_page_store_keeps_state_and_error` covers the normal branch. The reload branch's store error has no test (R32).

### Also checked

- **CI.** `gh pr checks 440` on `e0ab66e8`: every check passes (CI Pipeline, Lints, Playwright E2E, the six test shards, CLA). Benchmarks and Coverage are skipped. The PR is still a draft.
- **What I ran.** `cargo nextest run -p syneroym-roym-directory -p syneroym-roym-membership -p syneroym-roym-core`: 961 passed. The R30 test with the old line put back for one run, as above; I restored the file, and the tree is clean.
- **Sizes.** `status_cache.rs` is 594 lines, `feed.rs` 322, `status_cache/tests.rs` 608. No file passes its limit. The author's `directory` size at `76856093` (2,010,995) is under its stop limit of 2,290,640; I did not rebuild it.

### Findings

#### R32 — minor — The feed's error handling is copied seven times, and the new tests copy the settings block again

*Where:* [feed.rs](../../../../crates/roym_directory/src/app/status_cache/feed.rs): the same "write `last_error`, save the state, return the error" lines at :93, :109, :192, :211, :232, :263 and :291; the change-page calls pass the literal `100` at :187 and :260, while the full page uses `FEED_PAGE_LIMIT`. [status_cache/tests.rs](../../../../crates/roym_directory/src/app/status_cache/tests.rs): the same members-mode settings JSON at :124, :153, :357, :406, :441, :504 and :569, beside the `test_settings` helper at :23.

*Problem.* Each new error path in the feed must copy the save-and-return lines again. R31(2) was exactly one missed copy. Two of the seven copies (the two `store_members` matches) take 15 lines each because of the call around them. The tests repeat a 12-line settings block seven times when `test_settings` builds the same value except the authority list. The page size is written two ways, so a change to `FEED_PAGE_LIMIT` would miss the change pages.

*Failure case.* No wrong answer today. A future feed error path that forgets the save repeats R31(2): the drive fails and `authority_state.last_error` stays empty, so the owner sees no reason. The reload branch's store error is one of the paths with no test.

*Fix.* (1) Add one helper in `feed.rs`, for example `async fn record_error(host, issuer_did, state, e) -> String` that writes `last_error`, saves the state and returns `e` (or returns the save error), and use it at all seven places; the matches shrink to `.map_err` or a short `match`. (2) Use `FEED_PAGE_LIMIT` in both change-page calls. (3) Give `test_settings` an authority parameter (or add `members_settings(issuer)`) and use it in the seven tests. (4) Add a test for a failed store in the reload branch, checking `last_error` and that the saved state has `full_read_started_secs` set.

*Status:* Fixed (d7084c8b). All seven feed error paths now call `record_error`; both change-page calls use `FEED_PAGE_LIMIT`; `test_settings` takes an authority list and all seven members-mode tests use it; the new reload-branch test checks `last_error` and `full_read_started_secs`. Proof: reverting the reload store handler to `?` failed `a_failed_reload_page_store_keeps_error_and_started_full_read`; restoring the helper path passed.

## Code review round 4 of part 2 — Claude Opus 5.5 (Claude Code), 2026-12-17

Reviewed: the fix for R32 in `d7084c8b` and `1f1ff244`, as `git diff dd6dd388..1f1ff244`. [PR #440](https://github.com/syneroym/syneroym/pull/440). Checkout: the main checkout, not a git worktree; both commits were already local and match `origin`.

**Summary:** R32 is confirmed fixed. No new findings: 0 blockers, 0 major, 0 minor. 0 open.

### Part 2 round 3 items, confirmed

- **R32.** (1) `record_error` in [feed.rs](../../../../crates/roym_directory/src/app/status_cache/feed.rs#L63) writes `last_error`, saves the state and returns the error. All seven error paths use it, and none still sets `last_error` by hand. A failed save still returns the save error, as before. (2) Every `call_changes` call passes `FEED_PAGE_LIMIT`. (3) `test_settings` takes the authority list, and the seven tests use it; no settings block is copied in `status_cache/tests.rs` now. (4) `a_failed_reload_page_store_keeps_error_and_started_full_read` covers a failed store on the reload branch: it checks `last_error`, the restarted cursor (`answered_at_secs - 60`) and that the full read has started.

### Also checked

- **CI.** `gh pr checks 440` on `1f1ff244` when I committed this round: Lints, licenses & checks, Playwright E2E and CLA pass; the six test shards had not started yet; Benchmarks and Coverage are skipped. The slice closure must check that the six test shards pass on the final commit before merge.
- **What I ran.** `cargo nextest run -p syneroym-roym-directory -p syneroym-roym-membership -p syneroym-roym-core`: 962 passed. I changed no file.
- **Sizes.** `feed.rs` is 324 lines and `status_cache/tests.rs` 579. No file passes its limit. The change is a refactor plus one test, so the WASM sizes in status.md still hold.

### Findings

None.

## Code review round 1 of part 3 — Claude Opus 5.5 (Claude Code), 2026-12-17

Reviewed: part 3 (S13 to S19) as `git diff origin/main...HEAD` at `cef94663`, [PR #451](https://github.com/syneroym/syneroym/pull/451) (branch `feat/m08f-f1a3-rename-directory`; the prompt named `feat/m08f-f1a-split-directory`, which is the branch of the merged PRs #439 and #440). Checkout: the main checkout, not a git worktree; the branch matches `origin`. The owner asked me to also review an uncommitted change in the working tree (a `cargo update` and two fixes for it); it is R40.

**Summary:** the rename, the `inbox` shell and the two EM-3 checks do what the plan says. Most findings are about words left behind by the rename. 8 new findings: 0 blockers, 1 major, 7 minor (R33 to R40). 8 open.

### What I checked and found correct

- **Server and library code.** I compared each renamed file in `crates/roym_exchange/src/app/` with its `crates/roym_directory` version on `main` (`browse_ops`, `client_sources`, `publication_ops`, `synorg`, `search_ops`, `backup`). The only changes are names, error texts and the request frames. No check moved, no error was added, and no "why" comment was lost. `exchange.search` takes `SearchInput { query }` without `deny_unknown_fields`, so `hops`, `budget_ms` and `visited` pass (B25). The library (`gather.rs`) and `exchange.browse-source` both send `{ "method": "exchange.search", "params": { "query": … } }`. `ThumbSource::Exchange` is `"exchange"` (B27).
- **Routing (D-F1a-12).** `ROUTES` has exact rows for every person-facing `exchange.*` name, and no row for `exchange.drive` or `membership.changes`. `trust.`, `member.`, `credential.` and `revocation.` stay prefixes. `inbox.ping` is one exact row. The new `row_matches` makes a row without a trailing `.` match only that exact name. This is stricter for the older exact `obligation.*` and `membership.*` rows too (`obligation.demand-x` no longer reaches `obligation`); no caller is affected. `no_prefix_is_a_prefix_of_another` now uses the same rule.
- **Manifest, services and wiring.** `roym.toml`, `services::ALL` and `SIBLINGS` (10 and 9 entries), `ROYM_BINDINGS` (`exchange`→`catalog`, `exchange`→`membership`), the native init row for `inbox`, `mise.toml`, `test_constants.rs`, `check-roym-deps`, the signing lists (`inbox` is not in them), the Hub `BUNDLES`, and `roymctl`'s `EXPORT_SERVICES`/`IMPORT_ORDER` (`membership` before `exchange`; no `inbox`) all match S13 and S14.
- **`inbox` (S14, B26).** `public`, no `depends_on`, no mailbox, empty `WIRE_REACHABLE`, only `inbox.ping`; `status` answers schema version 1; the unit test asserts no outbound call (T18).
- **EM-3 checks (S15, T42, T43).** `cargo xtask check-outbound-calls` is in `GATES`. The source scan covers each `crates/roym_*/src` except the three allowed crates, skips `bindings.rs`, `tests.rs`, `tests/` and `roym_core::testing`, and matches both forms. The `cargo metadata` check allows only `syneroym-roym-exchange` to depend on `syneroym-roym-federated-query`. I ran the gate: it passes. A check of this kind cannot see a helper in `roym_core` that builds a `CallTarget::Service` for another crate. Today `roym_core` has no such helper outside `testing.rs`.
- **Guards (T40, exit criterion 4).** `old_service_word.rs` reads all ten method tables, every shape file, the production string literals of every Roym crate and `roymctl`, and every `rs`/`ts`/`toml`/`sh`/`json` file for `services::DIRECTORY` and `roym:directory`. `old_service_word.test.ts` checks the Hub's wire strings and both Fluent catalogs. The Hindi catalog no longer has `डायरेक्टरी` (it had 30). `rg -n 'services::DIRECTORY|roym:directory|roym_directory|"directory\.'` over `crates apps xtask mise.toml` finds nothing.
- **Tests named by the plan.** T35 (`exchange_search_ignores_unknown_wire_fields_parity`), T41 (`old_directory_method_names_answer_method_not_found_locally_parity`), T32 (`exchange_settings_only_info_answers_null_and_credential_issue_answers_no_authority_parity`), T47 (`exchange_serve_without_open_needs_authority_settings`), T48 (story 90) and the unknown-field contract test exist and assert what the plan says.
- **`roymctl` (B29).** `roym exchange` has `sources`, `add`, `remove`, `find`, `publish`, `info`, `serve`, `hide`, `unhide`, `status`, `publications` and `memberships`; `roym membership` has `serve`, `member`, `credential`, `revocation` and `status`; `credential.rs` is gone.
- **Sizes and ratchets.** The `dual_build_parity/directory.rs` entry is gone from `xtask/oversized-test-files.txt`; `exchange.rs` is 732 lines and `exchange_status.rs` 750. `runtime/roym.rs` is 499. No Rust file passes its limit.
- **Change docs.** The VX-30 to VX-32 cells name the new files. The EM doc's Tasks box ticks F1a. The part 3 Deviation names the rename, `--exchange` on `roymctl roym browse`, the Hub ids, the `inbox` shell and the gate.
- **CI.** `gh pr checks 451` at `cef94663` when I wrote this round: "Lints, licenses & checks" and CLA pass; Playwright E2E and the six test shards were still pending; Benchmarks and Coverage are skipped. The fix session or the slice closure must check that every shard passes before merge.
- **What I ran.** `cargo xtask check-outbound-calls` (passes). I did not run nextest, because the owner's build with the changed `.cargo/config.toml` was running in the same target folder. I changed no code file.

### Findings

#### R33 — major — The living docs and AGENTS.md name `exchange.browse`, which does not exist

*Where:* `exchange.browse` (not `exchange.browse-source`) at [AGENTS.md:264](../../../../AGENTS.md#L264) (three times, including its wire table "`exchange.browse`/`.info` Open"); [system-requirements-spec.md:711](../../../system-requirements-spec.md#L711) (the `WireRule::Open` list); [system-architecture.md](../../../system-architecture.md) lines 559, 932, 1039, 1165, 1213, 1382, 1407, 1408, 3094, 3206; [developer-guide.md:1890](../../../developer-guide.md#L1890) (twice); [TERMINOLOGY.md:211](../../../TERMINOLOGY.md#L211); [roym-integrated-experience-spec.md](../../../roym-integrated-experience-spec.md) lines 106, 247; [traceability-matrix.md:58](../../traceability-matrix.md#L58); [deferred-backlog.md](../../deferred-backlog.md) lines 655, 670, 683, 698. Also: "an `exchange` exchange" at system-architecture.md:1382 and "the Roym `exchange` exchange side" at :3094; the backlog row at deferred-backlog.md:696 says the `open_to` and `extension` filters "went with `exchange.search`"; the comments at [membership.rs:26](../../../../crates/roym_core/src/membership.rs#L26) and [trust_harness.rs:144](../../../../crates/roym_web/tests/dual_build_parity/trust_harness.rs#L144) name `exchange.standing`.

*Problem.* The rename replaced the word `directory` with `exchange`, but `directory.browse` became `exchange.search` (D-F1a-12), not `exchange.browse`. So about 28 sentences name a method that answers `-32601`. AGENTS.md is read by every agent session, and its wire table and the requirements spec's `WireRule::Open` list now name a wire method that does not exist. The developer guide also does not say that `exchange.search` takes `{ query }` and not a bare browse query (B25), so a client written from the guide's text sends the old shape and gets `-32602`. The backlog row is wrong about history: the filters went with `directory.search`, which part 1 removed; `exchange.search` is the browse method. `exchange.standing` does not exist either; it is `membership.status`.

*Failure case.* A developer reads the developer guide and calls `exchange.browse` with a browse query: `-32601`. They change it to `exchange.search` with the same bare query: `-32602`, because `query` is missing. An agent that trusts AGENTS.md adds `exchange.browse` to a wire table or a test.

*Fix.* (1) Replace every `exchange.browse` that is not `exchange.browse-source` with `exchange.search` in the files above. (2) In developer-guide.md:1890, say that `exchange.search` takes `{ query }`, where `query` is the browse query, and that it ignores unknown fields. (3) "an `exchange` exchange" → "an `exchange` service"; "the Roym `exchange` exchange side" → "the Roym `exchange` service". (4) In the backlog row at :696, write "went with `directory.search` (removed in F1a part 1)". (5) `exchange.standing` → `membership.status` in the two comments. (6) Optional, to stop this coming back: a test in `method_contract/old_service_word.rs` that reads AGENTS.md and the five living docs, collects each backticked `exchange.<name>` and `membership.<name>`, and asserts that each one is in the method tables (allowing `exchange.browse-source` and the planned names listed in the change docs).

*Status:* Fixed (bc23c4f0). Replaced every standalone `exchange.browse` with `exchange.search` in AGENTS.md and the living docs, said `exchange.search` takes `{ query }` and ignores unknown fields in the developer guide, fixed the "exchange exchange" prose and the backlog history row, changed the stale `exchange.standing` comments to `membership.status`, and added `living_docs_only_name_methods_in_the_tables` in `old_service_word.rs` (it passed in the 194-test `method_contract` run). Proof: adding a temporary `exchange.browse` token to `developer-guide.md` failed that test naming the token; restoring the doc passed.

#### R34 — minor — Code names and comments still say "directory", and one comment links a deleted file

*Where:* `fill_directory_page` ([page.rs:88](../../../../crates/roym_core/src/browse/page.rs#L88)) and its callers; `directory_filter` ([browse_ops.rs:132](../../../../crates/roym_exchange/src/app/browse_ops.rs#L132)); the module comment at browse_ops.rs:7 ("calls one remote directory"); comments in `client_sources.rs:260`, `publication_ops.rs:34,39,142`, `search_ops.rs:232`, `roym_core/src/method/exchange.rs:25-27`, `roym_core/src/intent.rs:202,384`, `roym_core/src/membership.rs:109`, `roym_core/src/browse/output.rs:17,100`, `roym_federated_query/src/merge.rs:40`, `verify.rs:283`; [roym_core/src/exchange.rs:187](../../../../crates/roym_core/src/exchange.rs#L187) links `roym_web/tests/dual_build_parity/directory.rs`, which part 3 split and deleted; the comments "directory.browse over wire…", "directory.standing over wire…" in [contract_exchange.rs:126-148](../../../../crates/roym_web/tests/method_contract/contract_exchange.rs#L126). Hub: `renderDirectory` ([directory.ts:124](../../../../crates/roym_web/ui/src/screens/directory.ts#L124)), `createDirectoryBrowse`/`DirectoryBrowseOptions`/`DirectoryBrowseView` (`shop/directory_browse.ts`), `publishToDirectory` and the class `publish-to-directory` (`screens/listings.ts:160,239,241`), and the file names `ui/src/directory/`, `screens/directory*.ts`, `shop/directory_browse.ts`.

*Problem.* The plan says every method, Hub screen and test moves to the new names (section 1, S13, S16). The guards check wire strings only, by design, so these were missed. A comment that says "the directory" now describes a service that does not exist, and the link at exchange.rs:187 points at no file.

*Failure case.* A reader of `exchange.rs:187` looks for `dual_build_parity/directory.rs` and finds nothing. A developer who searches the Hub for the Exchanges screen finds `renderDirectory` in `screens/directory.ts`.

*Fix.* Rename `fill_directory_page` → `fill_exchange_page` and `directory_filter` → `listed_filter` (or `exchange_filter`). Rename the Hub files and symbols (`screens/exchanges.ts`, `renderExchanges`, `shop/exchange_browse.ts`, `createExchangeBrowse`, `publishToExchange`, class `publish-to-exchange`, folder `ui/src/exchanges/`), with their tests and imports. Change the comments to say "exchange", and point exchange.rs:187 at `dual_build_parity/exchange.rs`. If the owner prefers to keep the Hub file names, write that in the EM doc's part 3 Deviation and do only the Rust names and the comments.

*Status:* Fixed (029762a2). Renamed `fill_directory_page` to `fill_exchange_page`, `directory_filter` to `exchange_filter`, the Hub files and symbols (`screens/exchanges.ts`, `exchanges/`, `shop/exchange_browse.ts`, `renderExchanges`, `createExchangeBrowse`, `publishToExchange`, `publish-to-exchange`) and updated imports, tests and comments; `exchange.rs` now links `dual_build_parity/exchange.rs`. Hub UI 107 files / 1,088 tests passed; eslint and `tsc --noEmit` clean.

#### R35 — minor — `membership` imports its own types from the exchange modules, and `AreaMatch`/`SourceError` did not move to `browse`

*Where:* `Member` ([exchange.rs:115](../../../../crates/roym_core/src/exchange.rs#L115)), `normalize_category` (:151) and the category and area caps (`MAX_CATEGORIES`, `MAX_CATEGORY_LEN`, `MAX_AREAS`) in `roym_core::exchange`; `StandingInput`/`StandingOutput` ([method/exchange.rs:47](../../../../crates/roym_core/src/method/exchange.rs#L47)). They are used by `roym_membership` (`api.rs:9,39`, `app/status.rs:18`, `app/synorg.rs:10`, `app/credential_ops.rs:10`, `app/moderation_ops.rs:9`) and by `roym_core::membership`. `AreaMatch` (exchange.rs:124) and `SourceError` (:138) stayed in `roym_core::exchange`.

*Problem.* S13 says to move the `roym_core::directory` items to `roym_core::exchange` and `method::exchange`. Done literally, this put the authority's member row, the input and output of `membership.status`, and the category rule of a credential under the exchange's name. So the authority, which the EM doc keeps apart from the exchange, now reads the exchange's modules for its own types. S1 also says `AreaMatch` and `SourceError` move to `roym_core::browse` in part 3; they did not, and no Deviation says so.

*Failure case.* F1b changes `StandingInput` for remote authorities and must edit `method::exchange` to change a `membership` method. A reader of `roym_membership/src/api.rs` sees `membership.status` typed with `exchange::StandingInput` and thinks the exchange owns it.

*Fix.* Move `Member` to `roym_core::membership` (or a small `synorg` module), `StandingInput`/`StandingOutput` to `method::membership` (as `StatusInput`/`StatusOutput`, to match the method name), and `normalize_category` with the category caps to a module both use (for example `roym_core::category`, or `taxonomy`). Move `AreaMatch` and `SourceError` to `roym_core::browse` as S1 says, or record in the EM doc's part 3 Deviation why they stay.

*Status:* Fixed (c3d34691). Moved `Member` to `roym_core::membership`, `StandingInput`/`StandingOutput` to `method::membership` as `StatusInput`/`StatusOutput` (with their test), `AreaMatch` and `SourceError` to `roym_core::browse`, and `normalize_category` with `MAX_CATEGORIES`/`MAX_CATEGORY_LEN` to the new `roym_core::category`; `exchange` uses `area::MAX_AREAS`. Updated all callers and imports; targeted nextest 1,354 passed and clippy `-D warnings` is clean.

#### R36 — minor — A behaviour fix rides in the rename commit, and its test is inline

*Where:* [credential_ops.rs:161-186](../../../../crates/roym_membership/src/app/credential_ops.rs#L161) and the inline `mod tests` at :327, in commit `43cbe758` ("feat(roym): rename directory service to exchange").

*Problem.* `current_credential_id` now leaves out every credential that another credential names in `supersedes`, before it picks the newest. I checked the logic: it fixes the same-second chain (the old sort picked the smallest `record_id`, which could be an already superseded row), and the fallback to all rows covers a cycle. The EM doc records it as a Deviation. But part 3 is the mass rename, which the owner split out so a reviewer can read it quickly (Q1); a change to how `credential.issue` and `revocation` pick the credential is hidden in it, and the commit message does not name it. The new test is an inline `mod tests` in a production file, while the plan puts unit tests in `<file>/tests.rs` (section 7.1) and the rest of `roym_membership` does that.

*Failure case.* A reader who bisects a credential problem skips `43cbe758` as "a rename". The next test added for `credential_ops` goes into a second place.

*Fix.* Move the test to `crates/roym_membership/src/app/credential_ops/tests.rs` (with `#[cfg(test)] mod tests;` in `credential_ops.rs`). Name the fix in the PR description under its own heading. If the history is cleaned before merge, put the fix in its own `fix(roym-membership): …` commit.

*Status:* Fixed (8349ec5b). Moved the inline test to `crates/roym_membership/src/app/credential_ops/tests.rs` with `#[cfg(test)] mod tests;`, and imported `json`/`to_string` there; targeted nextest includes it (1,354 passed).

#### R37 — minor — Story 90 differs from D-F1a-13 with no Deviation, and one "screen" step is an RPC call

*Where:* [90-roym-exchange.spec.ts:40-47](../../../../crates/substrate/tests/e2e/demo/90-roym-exchange.spec.ts#L40); [demo.md:1417-1424](../../../demo/demo.md#L1417).

*Problem.* (1) D-F1a-13 has Carol, a third person, add Bob's exchange, tick the guild and search. The demo nodes have only Alice and Bob, so Bob searches his own exchange. That is a sensible change, but no Deviation records it. (2) The step "Bob's screen: issue Alice a credential" calls `rpcCall(page, 'credential.issue', …)`, so a viewer of the demo sees nothing on Bob's screen in that step. The Membership part of the SynOrg screen has a credential panel (S12) that the story could use. (3) demo.md says "one Hub … issues a member credential, publishes an offering", but Alice's Hub publishes, and the CLI part below it says "Alice runs a SynOrg; bob searches it", the opposite of the story.

*Failure case.* A person who watches story 90 sees a credential appear with no click. A reader compares the story with D-F1a-13 and cannot tell whether Carol was dropped on purpose.

*Fix.* Issue the credential through the Membership part's credential panel. Add one line to the EM doc's part 3 Deviation: story 90 runs on the two demo nodes, so Bob, the exchange's owner, is the searcher. Make demo.md say who does each step (Bob sets up and issues, Alice publishes, Bob searches) and say in the CLI part that it uses other roles than the story.

*Status:* Fixed (2f8df1f6). Story 90 now issues Alice's credential through the Membership panel (`.issue-member-did`, `.issue-days`, `.issue-credential`) and checks the current row; `demo.md` says Bob sets up and issues, Alice publishes and Bob searches, and says the CLI part uses other roles; the EM doc's part 3 Deviation records story 90 on the two demo nodes with Bob as searcher. `mise run demo` passed: 20 stories passed (story 90 included).

#### R38 — minor — Two Test cells of the EM doc are wrong or empty

*Where:* [change.md:119](../../changes/roym-exchange-membership/change.md#L119) (EM-3) and [:167](../../changes/roym-exchange-membership/change.md#L167) (EM-41).

*Problem.* The EM-3 cell names `crates/../xtask/src/outbound_calls.rs`, which is not a repository path. The EM-41 cell is empty, though story 90 is built and section 9 of the plan says to fill the Test cells of the rows F1a builds; story 91 stays for F2.

*Failure case.* `cargo xtask check-change-docs` does not check the cells. A reader of the EM doc cannot find the story 90 test from EM-41.

*Fix.* EM-3: `xtask/src/outbound_calls.rs`. EM-41: "Story 90: `crates/substrate/tests/e2e/demo/90-roym-exchange.spec.ts` (F1a). Story 91: F2."

*Status:* Fixed (2f8df1f6). EM-3's test cell names `xtask/src/outbound_calls.rs`; EM-41's Test cell now names story 90 (`90-roym-exchange.spec.ts`, F1a) and story 91 (F2).

#### R39 — minor — Small leftovers in the new check and test code

*Where:* [outbound_calls.rs:45,70](../../../../xtask/src/outbound_calls.rs#L45); [old_service_word.rs:250](../../../../crates/roym_web/tests/method_contract/old_service_word.rs#L250); [router.rs:265-288](../../../../crates/roym_core/src/router.rs#L265); [roym.toml:165-166](../../../../crates/roym_core/app/roym.toml#L165).

*Problem.* (1) `walk_src` takes `crate_name` and then throws it away with `let _ = crate_name;`. (2) `old_service_word.rs` imports `services` only to write `let _ = services::EXCHANGE;`. (3) The router test loops over `exchange` with a special case (`want = if svc == "exchange" …`) and then checks `exchange`'s two edges again right after. (4) `roym.toml` has two blank lines before `[services.inbox]`. (5) The outbound-call unit tests check `scan_source_text` and `metadata_violations`, but nothing checks that `check_source` skips the three allowed crates and scans the others.

*Failure case.* No wrong result today. A reader of `walk_src` looks for what `crate_name` is used for.

*Fix.* Remove the parameter and the `let _` lines and the unused import. Take `exchange` out of the loop, since the next block checks it. Remove one blank line. Make `check_source` take the crate list (or the root) so a test can run it on a temporary tree with one allowed and one other crate, each with a `CallTarget::Service` line.

*Status:* Fixed (426b3eae). Removed the unused `crate_name` walk parameter and `services` import, took `exchange` out of the router's shared loop, removed the extra blank line in `roym.toml`, and split `check_source`/`scan_source_crates` so a temp-tree unit test proves allowed crates are skipped and other crates are scanned. Proof: removing the allowed-crate skip made `source_scan_skips_allowed_crates_and_scans_the_rest` fail with the `roym_exchange` violations; restoring passed. `xtask` 68 tests passed; clippy `-D warnings` clean.

#### R40 — minor — The owner's uncommitted dependency update: the TLS fix is right; keep the other two changes apart

*Where:* the working tree at review time (not in the PR): `test-components/miniapp-demo1-web/src/lib.rs:381-388`, `.cargo/config.toml:12-16`, `Cargo.lock`.

*Problem and check.* (1) **TLS fix: correct.** The workspace turns on `rustls` with `aws-lc-rs`, and `ring` is also on through other crates, so `ServerConfig::builder()` cannot pick a provider by itself; it needs a process default. `main.rs` installs one, but `crates/substrate/tests/basic_lifecycle.rs:418` calls `run_server` directly and installs none. `builder_with_provider(aws_lc_rs::default_provider())` with `with_safe_default_protocol_versions()` gives the same versions as `builder()` and no longer depends on the process default. (2) **`.cargo/config.toml`: works, but it is not part of F1a.** `[target.'cfg(target_os = "macos")'] rustflags = ["-C", "link-arg=-Wl,-no_compact_unwind"]` applies to every macOS build, release builds too, not only the debug substrate binary that the comment names. It only removes a linker warning. A `RUSTFLAGS` variable in the environment replaces it with no message, and changing it rebuilds the whole local target folder once. It has no effect on CI (Linux) or on the `wasm32-wasip2` builds. (3) **`Cargo.lock`.** The update moves about 80 crates. It overlaps the open dependabot branches for `tokio` 1.54.2 and `webrtc` 0.21.4, and it adds new crates (`ml-kem`, `kem`, `sha3`, `keccak`, `shake`, `sponge-cursor`, `module-lattice`, `manyhow`, `proc-macro-utils`). I could not run `cargo deny check licenses` or `cargo audit` on it: the sandbox has no network.

*Failure case.* If all three go into a part 3 commit, a reviewer of the rename also reviews an 80-crate update and a linker flag. A later `git bisect` for a TLS or WebRTC change lands on a rename commit.

*Fix.* Commit the three as their own commits, not mixed with a review fix: `build(deps): update Cargo.lock`, `fix(test-components): give the demo server its own crypto provider`, and, if the owner wants it, `build: silence the macOS compact unwind warning`. Better still, put the lock update and the linker flag in a separate small PR and close the two dependabot PRs it replaces. Run `cargo deny check licenses` and `cargo audit` on the new lock before pushing.

*Status:* Fixed (11683061, 28442dd2). Split the owner's dependency update into `build(deps): update Cargo.lock` and `fix(test-components): use own TLS provider in demo`; the linker flag was dropped because `rustflags = ["-C", "link-arg=-Wl,-no_compact_unwind"]` broke panic unwinding on macOS: with it the should_panic test `check_fails_on_duplicate_name` aborted with `failed to initiate panic, error 5`, and without it passed. `cargo deny check licenses` and `cargo audit` both passed on the new lock.

## Code review round 2 of part 3 — Claude Opus 5.5 (Claude Code), 2026-12-17

Reviewed: the fix commits `11683061..733a2e9e` on [PR #451](https://github.com/syneroym/syneroym/pull/451) (branch `feat/m08f-f1a3-rename-directory`), against the open items R33 to R40. Checkout: the main checkout, not a worktree.

**Summary:** all 8 round 1 items are fixed. CI at `733a2e9e` shows two failures: one is a real test failure that part 3 added and round 1 missed (R41); the cause of the other is not known yet (R42). 3 new findings: 0 blockers, 1 major, 2 minor (R41 to R43). 3 open.

### Round 1 items confirmed

- **R33 — Fixed.** No living doc, AGENTS.md or the backlog names a bare `exchange.browse`, or says "`exchange` exchange" or `exchange.standing`. [developer-guide.md:1890](../../../developer-guide.md#L1890) says `exchange.search` takes `{ query }` and ignores unknown fields. The backlog row at [deferred-backlog.md:696](../../deferred-backlog.md#L696) now says the filters went with `directory.search`. The new guard `living_docs_only_name_methods_in_the_tables` passes.
- **R34 — Fixed** for every place R34 listed: `fill_exchange_page`, `exchange_filter`, `renderExchanges`, `shop/exchange_browse.ts`, `screens/exchanges.ts`, `ui/src/exchanges/`, `publishToExchange` and the comments. `roym_core/src/exchange.rs:139` links `dual_build_parity/exchange.rs`, which exists. The production code under `crates/roym_*/src` and the Hub source has no "directory" left. The test code still has some (R43).
- **R35 — Fixed.** `Member` is in `roym_core::membership`, `StatusInput`/`StatusOutput` are in `method::membership`, `AreaMatch` and `SourceError` are in `roym_core::browse`, and `normalize_category` with its caps is in the new `roym_core::category`, with its test in `category/tests.rs`. Nothing imports these from `exchange` any more.
- **R36 — Fixed.** The test is in `credential_ops/tests.rs`. The PR description names the supersession fix in its own paragraph, and the EM doc's Deviations has the entry "Same-second credential supersession".
- **R37 — Fixed.** Story 90 issues the credential through the Membership panel (`.issue-member-did`, `.issue-days`, `.issue-credential`) and checks the current credential row; it no longer imports `rpcCall`. `demo.md` names who does each step and says the CLI part uses other roles. The EM doc's part 3 Deviation names the two demo nodes. Story 90 passed in CI.
- **R38 — Fixed.** The EM-3 cell names `xtask/src/outbound_calls.rs`; the EM-41 cell names story 90 (F1a) and story 91 (F2).
- **R39 — Fixed.** `walk_src` has no unused parameter, `old_service_word.rs` has no `let _ = services::EXCHANGE`, the router test checks `exchange` only in its own block, and `roym.toml` has no double blank line. The new test `source_scan_skips_allowed_crates_and_scans_the_rest` covers the allowed-crate skip.
- **R40 — Fixed.** The lock update (`11683061`) and the TLS fix (`28442dd2`) are separate commits. `.cargo/config.toml` is the same as on `main`. Dropping the linker flag is right, given the panic-unwind failure the fix session reports.

### CI and what I ran

- **CI.** `gh pr checks 451` at `733a2e9e` (run 50051495807), when I wrote this: Test 2/6, 3/6 and 6/6 pass; **Test 1/6 fails** (R41); **Playwright E2E fails** (R42); Test 4/6, 5/6 and "Lints, licenses & checks" are still running; CLA passes; Benchmarks and Coverage are skipped. The CI runs at `cef94663`, `5242015f` and `b6d4995b` were all cancelled by later pushes, so `733a2e9e` is the first commit of part 3 whose shards ran to the end.
- **What I ran.** `cargo nextest run -p syneroym-roym-web --test method_contract living_docs old_service` (5 passed). `cargo nextest run -p syneroym-substrate --lib every_production_factory_in_runtime_is_fully_wired` (fails as in CI; see R41). I changed no code file.

### Findings

#### R41 — major — The runtime wiring test expects 9 Roym services and fails in CI

*Where:* [crates/substrate/src/runtime/tests.rs:113](../../../../crates/substrate/src/runtime/tests.rs#L113) (`every_production_factory_in_runtime_is_fully_wired`).

*Problem.* The test counts `init_roym_service(` calls in `crates/substrate/src/runtime/` and asserts exactly 9. Part 3 added the `inbox` init call in `runtime/roym.rs` (commit `43cbe758`), so the count is 10. The fix session's targeted nextest did not include `syneroym-substrate`, and round 1 missed this because the shards were still pending. The number is also a second copy of the service count, so it drifts each time a service is added.

*Failure case.* CI "Test 1/6" fails at `733a2e9e`: `expected exactly 9 init_roym_service calls in runtime, found 10`. The same failure happens locally. The PR cannot merge while this fails.

*Fix.* Compare against `syneroym_roym_core::services::ALL.len()` if the substrate test can name it (it is behind the `roym` feature), so the next service needs no edit. Otherwise change 9 to 10. Then run `cargo nextest run -p syneroym-substrate --lib runtime::tests`.

*Status:* Fixed (e00caf31). The test now compares `roym_service_init_count` against `services::ALL.len()` instead of a second copy of the service count. Proof: setting the expected count one below `ALL.len()` failed `every_production_factory_in_runtime_is_fully_wired` with `expected exactly 9 init_roym_service calls in runtime, found 10`; restoring passed (3 `runtime::tests` passed). Clippy `-D warnings` clean.

#### R42 — minor — Demo story 50 fails in CI at the forward picker; the cause is not known

*Where:* [crates/substrate/tests/e2e/demo/50-roym-deal.spec.ts:138](../../../../crates/substrate/tests/e2e/demo/50-roym-deal.spec.ts#L138), step "Alice's screen: the Hub warns that a forwarded quote shows both people of the deal".

*Problem.* In the Playwright job of run 50051495807, `.forward-picker` was not visible within 15 s after `.record-forward-continue`. The picker appears only after `conversation.list` answers ([forward_picker.ts:38](../../../../crates/roym_web/ui/src/chat/forward_picker.ts#L38)). None of the fix commits changes this path: `record_forward.ts` and `dom.ts` changed only in comments. The fix session reports that `mise run demo` passed all 20 stories locally. So it is a timing flake, or it comes from the lock update (`11683061` moves `iroh`, `tokio` and `webrtc`). The last `main` CI run (`8283a16e`) also failed Playwright, but in a different test (`webrtc.spec.ts` "File Upload and Download").

*Failure case.* The Playwright job stays red, and the PR cannot merge. If the lock update caused it, a person who forwards a quote sees no chat list.

*Fix.* Rerun the Playwright job. If story 50 passes, write "flake" here with the run id. If it fails again, read `e2e-server-logs` from the run for the `conversation.list` call. Then run story 50 locally with and without `11683061` to see whether the lock update causes it.

*Status:* Fixed (826372ae, 8bc97e6c). The rerun of the old Playwright job was cancelled when the review commit `7581fbbe` moved the PR; run `50062269295` on that commit failed in the main suite before the demo. The main suite hit `globalTimeout: 300_000` in `playwright.config.ts`, which includes global setup (about 1.5 min) plus the 84 tests (about 4.3 min on CI), so WebRTC test 80 was killed at five minutes (the same failure seen on `main`). Raised it to 600_000. Story 50's picker now appends to the DOM before `conversation.list` returns and stops click events reaching the outer Forward button, so `.forward-picker` is visible at once; a unit test covers the pending-list case. Proof: moving the append back below the list call failed `opens before the conversation list answers` with `expected null not to be null`; restoring passed (4 passed). `mise run test:e2e` passed: main 84, multihop 4, demo 20 (story 50 included).

#### R43 — minor — The parity tests still say "directory" in test names, a service id and comments

*Where:* test names such as `scenario_328_directory_browse_source_unreachable_parity`, `scenario_327_directory_browse_source_to_second_directory_parity`, `scenario_324_…`, `scenario_325_…`, `scenario_330_…` ([browse.rs:133-346](../../../../crates/roym_web/tests/dual_build_parity/browse.rs#L133)), `scenario_170_directory_export_is_signed_and_imports_parity` (`bundles.rs:292`), `scenario_10_directory_service_call_target` (`profile.rs:223`), `directory_import_refuses_a_bundle_with_a_want` (`method_contract/contract_intents.rs:349`) and `a_storefront_of_another_person_is_refused_by_the_directory` (`contract_storefront.rs:786`); the second exchange's service id `"directory2"` and the field `native_directory2` ([test_proxies.rs:53](../../../../crates/roym_web/tests/dual_build_parity/test_proxies.rs#L53), `native_wiring.rs:143`, `helpers.rs:412,546`); comments in about 20 files under `dual_build_parity/`. Also `style.css:147` ("Directory & SynOrg"), `roym_core/src/intent/tests.rs:314`, and `use std::collections::HashSet;` inside the body of `living_docs_only_name_methods_in_the_tables` ([old_service_word.rs:286](../../../../crates/roym_web/tests/method_contract/old_service_word.rs#L286)) instead of in the file's top `use std::{…}`.

*Problem.* S16 moves the tests to the new names. R34 listed the production places only, so these stayed. The tests whose names keep "directory" on purpose (`old_directory_method_names_…`, the old-word guards) are fine.

*Failure case.* A developer who looks for the parity test of `exchange.browse-source` runs `cargo nextest run … exchange_browse_source` and finds nothing, because the test is named `scenario_328_directory_browse_source_unreachable_parity`.

*Fix.* Rename the test functions and the `directory2`/`native_directory2` names to `exchange…`/`exchange2`, and change the comments to say "exchange". Keep the names that test the old word on purpose. Move the `HashSet` import to the top of `old_service_word.rs`.

*Status:* Fixed (a674fe4f). Renamed the parity and method-contract test functions, the `directory2` service id and `native_directory2` field to `exchange…`/`exchange2`, and updated comments; kept `old_directory_method_names_answer_method_not_found_locally_parity` and the old-word guard, moved the `HashSet` import to the top of `old_service_word.rs`, and changed the `style.css` and `intent/tests.rs` comments. `syneroym-roym-web` 585 tests passed (1 skipped).

## Code review round 3 of part 3 — Claude Opus 5.5 (Claude Code), 2026-12-17

Reviewed: the fix commits `e00caf31..8ee7eb50` on [PR #451](https://github.com/syneroym/syneroym/pull/451) (branch `feat/m08f-f1a3-rename-directory`), against the open items R41 to R43. Checkout: the main checkout, not a worktree.

**Summary:** R41, R42 and R43 are fixed, and CI is green at `8ee7eb50`. No new findings. 0 open.

### Round 2 items confirmed

- **R41 — Fixed.** [runtime/tests.rs](../../../../crates/substrate/src/runtime/tests.rs) compares the `init_roym_service(` count against `services::ALL.len()`, so a new service needs no edit there. `every_production_factory_in_runtime_is_fully_wired` passes locally, and CI "Test 1/6" passes.
- **R42 — Fixed.** [forward_picker.ts](../../../../crates/roym_web/ui/src/chat/forward_picker.ts) appends the dialog before `conversation.list` answers, and stops clicks inside the dialog from reaching the message around it. The new unit test `opens before the conversation list answers` passes (4 passed). The raise of `globalTimeout` from 300 000 to 600 000 ms in `playwright.config.ts` has a reason: the main suite alone took 4.7 min in this CI run, and global setup adds about 1.5 min, so 5 min was too short (the same failure as on `main`). Story 50 passed in CI (17.1 s). Note: the cause of the first story 50 failure (run 50051495807) is not proven. If `conversation.list` is slow, the story now waits at the row click instead, within the 60 s test timeout.
- **R43 — Fixed.** The parity and method-contract test names, the `exchange2` service id and its field, and the comments say "exchange". In `dual_build_parity`, only `old_directory_method_names_answer_method_not_found_locally_parity` and the old-name value in `exchange.rs:725` keep the word, both on purpose. `HashSet` is imported at the top of `old_service_word.rs`.

### CI and what I ran

- **CI.** `gh pr checks 451` at `8ee7eb50` (run 50069194795): "Lints, licenses & checks", Test 1/6 to 6/6, Playwright E2E (main 84, multihop 4, demo 20) and the CI Pipeline pass; Benchmarks and Coverage are skipped.
- **What I ran.** `cargo nextest run -p syneroym-substrate --lib every_production_factory_in_runtime_is_fully_wired` (1 passed), `npx vitest run src/chat/forward_picker.test.ts` (4 passed), and `cargo nextest list` on `dual_build_parity` to check the test names. I changed no code file.
