# M08E slice E4c — review

*Reader: the developer who fixes the E4c plan and carries out E4c, and the project owner. This file holds the review findings for slice E4c (Limits, totals, event log and statement). Plan review findings are P1, P2, …. Code review findings are R1, R2, …. Ids are never renumbered. Every item has a status: `Open`, `Fixed (<sha>)`, `Rejected: <reason>` or `Deferred: <backlog link>`.*

## Plan review round 1 — Claude Sonnet 5.5 (Claude Code), 2026-12-14

Plan reviewed: [slice-e4c-implementation-plan.md](slice-e4c-implementation-plan.md) (written by Claude Opus 5.5), on branch `feat/m08e-e4c-limits-statement` at `3f16ade9`. The plan's base is `main` at `c4234d0e` (the merge of E4b part 2, [PR #433](https://github.com/syneroym/syneroym/pull/433)). `origin/main` is still `c4234d0e`, and the branch only adds the plan and one status row on top of it. `git pull` could not run as such: the branch has no upstream, and the first try was also blocked by the sandbox; the retry only said "no tracking information". The code on this checkout is the code the plan was written against.
Checkout: the main checkout `/Users/pari/gitSyneroym/syneroym`, not a git worktree.
This is round 1, so there are no earlier items to re-check.

**Change docs.** The prompt lists `roym-obligations`, `roym-value-exchange` and `roym-agreements`. [task.md](task.md), E4c, names the same three, with `roym-agreements` for AG-30. Nothing is missing. The split in the plan is right: OB-26, OB-27, OB-34, OB-35 and OB-66 and every design change belong to the obligations doc; VX-19, VX-45 and VX-46 only get Test cells; AG-30 and the `EepPosition`/`events` shape belong to the agreements doc. One gap in the doc split is in P10.

**Summary:** 0 blocker, 4 major, 9 minor (P1 to P13). All 13 fixed in `39bc9e86` by Gemini 4 Hydrogen on 2026-12-14 (**0 open**).

### What was checked and found correct

- **File and line links.** I checked about 45 links against the code on this base. They are right, with two exceptions (see P2 and P11): `drive.rs:337-340`, `:443-446`, `:209-215`, `:472-478`, `:626`; `resolve.rs:91`; `eventlog_ops.rs:24-28`, `:138`, `:144-180`; `statement_ops.rs:41`, `:65`; `testing.rs:564`; `roym.toml:85`; `issuer.rs:96`, `:339`; `decline.rs:164`; `store.rs:280`, `:628-639`; `views.rs:140`, `:358`; `outbox.rs:35`; `app.rs:21`; `backup.rs:53-58`, `:109-121`, `:163`; `money.rs:40`; `obligation.rs:610-618`; `sqlite.rs:25`; `filter.rs:280-281`; `transaction/app.rs:424`; `wallet.ts:193-223`; `statement.ts:272-283`; `form.ts:733`; `contract.rs:69-101`; `router.rs:24-77`, `:305`; `helpers.rs:799`, `:1061`; `parity/statement.rs:309`; `shapes_transaction.rs:474`; `statement/tests.rs:477`; `roym-deal.spec.ts:520`. The living-doc lines (`system-architecture.md:1164`, `:1167`, `roym-integrated-experience-spec.md:826`, `developer-guide.md:2843`) and the backlog lines (:350, :353, :355, :356) match.
- **Method count.** `obligation`'s table has 31 methods today (`api.rs`), so 31 + 7 = 38. `WIRE_REACHABLE` keeps its five rows. A new `obligation.statement-part` is not matched by any prefix row: `("obligation.outstanding", …)` is an exact-name prefix and does not match it. `contract.rs` and the router test need the edits the plan lists.
- **Security of the new methods.** `limit.*`, `eeplog.*`, `obligation.outstanding` and `obligation.statement-part` are not in `WIRE_REACHABLE`, so `admit::require_internal` keeps them local. `statement-part` signs nothing and its only caller is a sibling. The Hub routes are `Owner`. `eeplog.list` returns counterparty DIDs and face values, so `Owner` is right. `limit.set` is owner-only.
- **A replay of a deleted demand does not open a hole (Q7).** `receive_demand` runs `coded_failure` before it stores a demand. A demand with `reached_at > answer_by_secs` gets a `demand-late` coded decline, so an old demand cannot come back as a `received` row after the cleanup deleted it. (P6 is about the cost of that decline, not about the row.)
- **`demand-unknown` after the row is gone (Q7).** `transaction` handles the refusal in both places: `notify_demand_answered` ignores a fault, and the card filing path turns a `SiblingError::Refused` into "no price check" (`sync/cards/demand.rs:100-114`). The plan's claim holds.
- **`claimed` (A5, Q8).** The Rust consumers of `eep.list` state read `"live"` only on the holder's list or in the quote form's "EEP back" list. A claim is taken in `agreement.accept` and the writer's decision (`hooks/claim.rs`, `reserve_each`), not in `quote.set`, so re-opening a quote form for "Send a new version" does not meet a `claimed` EEP. The plan's note about the form is right.
- **Both builds.** All new service code is in `roym_core`, `roym_obligation` and `roym_transaction`: one source for both builds. No new host function. T28 and the parity harness cover the log and the statement; `every_listed_method_is_dispatched` runs the new methods in both builds.
- **Sizes.** The component baselines match status.md (1,817,034; 3,267,502; 317,957). 15% of 1,817,034 is 272,555. The near-limit table matches `wc -l` (`drive.rs` 697, `drive/tests.rs` 781, `store.rs` 729, `eep.rs` 699, `method/obligation.rs` 618, `eventlog.rs` 337, `statement.rs` 321). Files the table misses are in P11.
- **i18n keys the plan reuses.** `eep-wallet-held`, `eep-wallet-issued`, `eep-cause-split`, `eep-cause-split-part`, `wallet-eep-cause-given-back`, `eep-state-expired`, `wallet-eep-fork` all exist in `en.ftl`. `eep-state-claimed` does not, as the plan says.
- **Step order.** S1 to S9 build in order. S1 changes `EepPosition`/`EepSection` and the paging helper before anything uses them; S5 needs the S4 method and the S1 types; S8 (Hub) is last, so the TypeScript types change after the Rust ones.
- **"How this is shown to an end user".** Present, four plain bullets and three developer commands. It invents no story. One label is wrong (P13).
- **Exit criteria, backlog and living docs.** Sections 8 to 10 follow AGENTS.md. The backlog rows to move match the rows in `deferred-backlog.md`. Missing rows are in P3 and P5.

### The extra points of the prompt

The focus is "none". I spent most of the time on what the plan does not cover: the places the issuer poll deletes its `poll:` entry (P2), rows that still grow after the cleanup (P3, P5), the cost of the derive inside a 10-second wake (P4), and what the limit check misses in a partial redemption (P1).

### Owner questions: reviewer view

I give a view only. The owner decides. The owner has already accepted every recommendation (2026-12-14); I agree with all eight, and the points I would still write down are in the findings named below.

- **Q1, when the log is derived: (a), derive on read.** It keeps stranger-driven wire calls cheap, as E4b asked. Two conditions: the derive inside the drive must be bounded (P4), and the OB doc's table row for `eep_log` must stop saying the log is bounded by its rows (P5).
- **Q2, when a pair is deleted: (a).** It changes no poll path. But the plan's `gc:` write misses the main poll-delete branch (P2), so as written (a) would clean almost nothing on the issuer's side.
- **Q3, which events the statement lists: (a).** No event is shown twice. A row is dated by the receiver's settling half and an event by the version's `issued_at_secs`, so for an `eep-return` they can fall in two periods that are a few days apart. Nothing is lost: the position lists change. I would write that in the Deviation so nobody reads "none is lost" as "always the same period".
- **Q4, where the warning shows: (a).** One code path, same for both roles. The notice must net out the EEPs the party gives back in the same quote (P1), or the warning is wrong in the partial redemption that Q4 itself names.
- **Q5, the size rule: (a).** 40 KB is not reachable with seven methods. Keep the stop at +150 KB. For the record, E4b2 already grew `obligation` by +12% (197,375 bytes); E4c's +90 to +150 KB is in line with that.
- **Q6, the demo: (a).** Story 81 has 186 lines, so +35 stays far below the split rule. The order of steps is right: the limit step must run before Alice accepts, because the notice goes away when the quote is agreed (`isEndedOrAgreed`).
- **Q7, an unanswered demand row: (a).** The deletion is safe (see above). The log keeps the facts.
- **Q8, both backlog rows: (a).** Both are small and both rows name E4c. `eep-conflict` is the only entry that no row can rebuild; D-E4c-9 handles that by carrying it in the backup.

### Findings

#### P1 — major — The limit notice counts what the party receives and ignores what it gives back in the same quote

*Where:* Q4, D-E4c-5 (`limit.check`, "`add_minor` below 0 refuses `limit-invalid`"), D-E4c-10 (`eepLimitNotice`), T14, T31.

*Problem:* OB-26 says a quote "that would make the EEPs it holds from that issuer exceed the limit shows a warning". The plan sums only the `eep-issue` lines the party receives, and adds that to `held_minor`. It never subtracts the `eep-return` lines the party gives away. A partial redemption (OB-45) is one agreement with an `eep-return` of the whole old EEP and an `eep-issue` of the change. Q4 names this case itself. The returned EEP is still a `held:` row while the quote is open, so `held_minor` still counts it. The notice then says "you would hold X" with the returned EEP counted twice over. The Hub cannot send the net as `add_minor`, because a negative `add_minor` is refused.

*Failure case:* Alice holds one ₹500 EEP from Bob, with a limit of ₹500. Bob answers her demand with a partial redemption: Alice returns the ₹500 EEP, gets goods for ₹400 and a ₹100 change EEP. After the deal Alice holds ₹100. The notice computes 500 + 100 = ₹600, says "over your limit of ₹500", and the warning is shown on a deal that lowers her holding. A set-off with a change EEP gives the same wrong warning.

*Fix:* Let `limit.check` take the lines that leave: `{ issuer_did, currency, add_minor, returning: [{ eep_id, version }] }`. The service subtracts the face value of each listed version that it really holds as the latest live version from that issuer in that currency (an unknown or not-held entry is ignored, so the Hub cannot lower the total by naming something it does not hold), and then tests `held - returned + add > limit`. `eepLimitNotice` fills `returning` from the `eep-return` lines whose giver is this party and whose EEP is from that issuer, and its text then says "you would hold" the net. Tests: T14 gets a return that nets out, one that names a version the node does not hold, and one in another currency; T31 gets a partial-redemption card that shows no "over".

*Status:* Fixed (39bc9e86)

#### P2 — major — The `gc:` entry is written on three of the four places where the issuer poll deletes its `poll:` entry, and the missing one is the normal path

*Where:* D-E4c-7 rule 2, A7, S6, T18, section 2.2 point 5.

*Problem:* `poll_issuer_sends` deletes a `poll:` entry in four places: [drive.rs:203](../../../../crates/roym_obligation/src/app/drive.rs#L203) (answer row missing), [:207](../../../../crates/roym_obligation/src/app/drive.rs#L207) (not a send), [:211](../../../../crates/roym_obligation/src/app/drive.rs#L211) (already final and read) and [:278](../../../../crates/roym_obligation/src/app/drive.rs#L278) (in `apply_issuer_poll_outcome`, after a status read). The plan names three branches and cites `drive.rs:270-272` as one of them. Lines 270-272 delete the `sent:` row of a send that is not final, so the node can send it again; that is not a `poll:` delete. The fourth place, `:278`, is the normal one: `apply_send_status` sets `final_read = was_final`, so a send becomes "final and read" on its second poll, and that poll ends at `:278`. Line 211 is reached only when an earlier run crashed before the delete. If the plan is built as written, the common path writes no `gc:` entry, and the issuer's `out:`/`sent:` pairs (declines, split chunks, holdings chunks) are never deleted. T18 says "each of the three branches", so a test written from the plan would pass.

A second gap: in the first three branches the code has not read the `sent:` row yet (it is read after them, at `:214`), and `poll:` is written before `sent:` ([outbox.rs:212-223](../../../../crates/roym_obligation/src/app/drive/outbox.rs#L212)), so the `sent:` row can be missing. The plan does not say what `sent_at_secs` is then.

*Failure case:* An issuer sends a coded decline. The first poll reads `delivered`; the second sets `final_read` and deletes `poll:` at `:278`. No `gc:` entry exists, so `out:` and `sent:` stay for ever, once per decline, per split chunk and per holdings chunk. OB-66's first rule is not met on the issuer's node, and nothing in T17 to T22 fails.

*Fix:* Name all four places, and write the `gc:` entry through one small helper that every one of them calls (`finish_poll(host, poll_id, key, sent_at)`), so a fifth path cannot be forgotten. Read the `sent:` row once at the top of the loop body. When it does not exist, write no `gc:` entry (nothing was handed to the queue, so no pair needs a cleanup) and leave the `pending:` index to its own orphan rule. In T18 drive the real path (two polls to final-and-read) first, then the crash-leftover branch at `:211`, then `:203` and `:207`.

*Status:* Fixed (39bc9e86)

#### P3 — major — Holdings request rows grow without end and are in no cleanup rule

*Where:* D-E4c-7, section 2.2 point 9, section 8; OB-66 and the "Rows that grow" table (OB doc:855 to 876).

*Problem:* `receive_holdings` stores a `holdreq:<request>` row, one `holdingsend:<request>:<chunk>` row per chunk of 16 versions, and an `out:` row per chunk, for every accepted holdings request ([holdings.rs:162-206](../../../../crates/roym_obligation/src/app/holdings.rs#L162)). The limit is one answered request per holder per hour, so one holder of a live EEP can add 24 `holdreq:` rows a day for ever, each with its chunk rows. The OB doc's table has no row for `holdreq:` or `holdingsend:`, and the plan names only `ackin:` as an unlisted row (point 2.2-9). Rule 2 of the cleanup removes the `out:`/`sent:` pairs of these sends (through `gc:`, once P2 is fixed), but `holdreq:` and `holdingsend:` stay. OB-66 states the rule: a row that someone else can add without end needs a cleanup. `holdreq:` is read in one place only, as the fence of a repeated request (`holdings.rs:107`).

*Failure case:* A holder of one live EEP sends a holdings request every hour. After a year the issuer holds about 8,760 `holdreq:` rows and as many `holdingsend:` rows, and `eep.list`, the derive and the drive read all of `eeps` each time.

*Fix:* Add rule 5 to the cleanup: delete `holdreq:<request>` and its `holdingsend:<request>:*` rows 30 days after `created_at_secs`, once every chunk's send is final and read. A deleted fence cannot be used to replay for gain: the request has no freshness check, but the hourly counter (`take_holdings_hour`) applies to a replay as much as to a new request. Add the rows to the OB doc's table in the Deviations, and a test in T20. If the owner prefers to keep them, add a backlog row with a target, and list `holdreq:`, `holdingsend:` and `reqsend:` (bounded by splits, so kept) in point 2.2-9 together with `ackin:`.

*Status:* Fixed (39bc9e86)

#### P4 — major — The derive inside the drive is unbounded, runs in a 10-second wake, and has no failure rule

*Where:* Q1 (a), D-E4c-3, D-E4c-7 "Derive before delete", D-E4c-8, T19, T21.

*Problem:* When rule 3 has a due demand row, the drive calls `eeplog::derive_all`. That reads all of `eeps` and `held`, parses every envelope, and creates every missing entry in batches of 200. `MAX_CLEANED = 200` bounds the deletes only. The obligation wake has `timeout_ms = 10000` ([roym.toml:144](../../../../crates/roym_core/app/roym.toml#L144)). The first derive on a node with a few thousand rows (and the first run after an upgrade, when no entry exists yet) creates all of them in one call. The plan also says what happens when a delete fails, but not when the derive fails: if it errors and the drive goes on to delete the rows, the demand entries are lost for ever, because a deleted row cannot be derived again. If it errors and the drive returns the error, `cleanup` runs last, so it only fails the result of the pass, but the same error repeats every minute.

*Failure case:* An issuer with 5,000 versions and 300 old demand rows reaches the first run with a due row. The derive creates about 8,000 entries inside the wake, passes the 10-second timeout, and the pass is cut. The next run starts the same work again.

*Fix:* In the drive, derive only the demand entries of the rows that are due in this run (a function `derive_demand_entries(rows)` that takes the due rows and the existing ids, at most `MAX_CLEANED` rows), not the whole log. A full derive stays for `eeplog.list`, `eeplog.rebuild`, `statement-part` and `export`, which an owner starts. If the demand derive fails, delete nothing in rule 3 on this run and set no `again`. A cleanup error never changes the drive's result for the earlier steps. Add this to T19 and T21 (a failing derive keeps the demand rows).

*Status:* Fixed (39bc9e86)

#### P5 — minor — The log is bounded by its rows only until the cleanup deletes them, and each derive reads the whole log

*Where:* D-E4c-3 (`derive_all` "reads the existing entry ids once"), Q7, section 8.

*Problem:* OB doc's table says `eep_log` entries are "bounded because every entry comes from a row that is itself bounded". Rule 3 deletes the demand rows 30 days after they end, and the entries stay (they must, for the derive to be right). So the log now grows by two to three entries per demand for ever, at the rate a holder of a known version can make demands (one open demand per (EEP, version), so about one a week per version). Also `derive_all` reads every entry payload to get the ids, so each `eeplog.list`, statement and export costs more as the log grows.

*Failure case:* A holder with 64 live EEPs of one issuer, over a year: about 3,300 demands, 8,000 to 10,000 entries on the issuer's node, all read on every statement export.

*Fix:* Write the new fact in the Deviations: the log is bounded by the number of demands ever received, not by live rows. Add a backlog row "The `eep_log` has no pruning" (target TBD). Read ids only, with a field projection or an index scan if `paging` has one; if not, state that the cost is accepted for now.

*Status:* Fixed (39bc9e86)

#### P6 — minor — A coded decline can be due for deletion before its send ends, and a replay after the deletion makes a new signed decline

*Where:* D-E4c-7 rule 4, T20, section 2.3.

*Problem:* Rule 4 is "`answer_by_secs` + 30 days". But a `demand-late` decline is made after `answer_by_secs` (the demand arrived late), and its send retries for 30 days from that later time (`DECLINE_RETRY_SECS`, [decline.rs:29](../../../../crates/roym_obligation/src/app/demand/decline.rs#L29)). So the `decline:` row, which holds the send state, can be deleted while the send is still open. The poll then takes the "answer row missing" branch and stops; the router keeps the retry. Nothing is lost, but the plan says "every send ends … at most 30 days" as the reason for Q2 (a), and this case is outside it. Also: before the cleanup, a repeated demand found `decline:<id>` and signed nothing. After rule 4 deletes it, a replay of the same late demand passes `admit_request`, takes the decline cap (5 a day per (EEP, version)) and signs a new decline. The cap bounds this, but the plan does not say so.

*Fix:* Use `max(answer_by_secs, decline envelope issued_at_secs) + 30 days`, so a late decline is deleted 30 days after it was signed. Add one sentence to the Deviation: a replay of a deleted demand costs one signature, limited by the daily decline cap. Add a T20 case: a late decline, and a replay after the delete.

*Status:* Fixed (39bc9e86)

#### P7 — minor — A fork row whose `version` differs from its `existing_version` is not defined in the derive and the positions

*Where:* D-E4c-2 (`eep-forked` row, `ForkFact`), D-E4c-6 (`positions`, "each fork's other version … adds a position"), T3, T5, T13.

*Problem:* [store.rs:360-378](../../../../crates/roym_obligation/src/app/store.rs#L360) says a "rule 5" fork row pairs a stale holder version with the issuer's newer chain, so its `version` can differ from `existing_version`. The plan's id is `<eep_id>:<v>:eep-forked:<other record_id>` and its fork is "two versions with the same `(eep_id, version)`". It does not say which `v` a rule-5 row uses, or whether its other version is a position. If it is, a stale version (say v3 live, while the issuer's own chain is at v5, closed) adds a live position to the issuer's stated total and to the statement. OB-27 says a fork counts both versions, and a stale rule-5 version is not the same promise.

*Fix:* Decide and write it: the entry's `version` is the row's `version` (the other record's version); a position is added only when `version == existing_version`. Add a rule-5 row to T3 and T13 (logged once, not counted in the total).

*Status:* Fixed (39bc9e86)

#### P8 — minor — `claimed` against `expired` is not ordered

*Where:* A5, Q8 (a), `state_word`, T15.

*Problem:* The OB doc's state table says an EEP whose claim was taken before the expiry stays `claimed` after it (`expired: … A claim taken before the expiry stays in claimed and resolves as usual`), and D-E4c-2 relies on this (no `eep-expired` while a round is open). But A5 says `claimed` applies to "an issued EEP whose latest version is live and has an open claim round", and `state_word` answers `expired` as soon as `now >= expires_at_secs`. Which word wins is not written, and T15 tests only `live` and `claimed`.

*Failure case:* A redemption is accepted a day before the expiry and resolves two days after it. If `expired` wins, the issuer's wallet says "expired" for an EEP that is still in a redemption, and the log has no `eep-expired` entry yet; the two disagree.

*Fix:* Write the order: closed, then `claimed` (open round on the latest version), then expired, then live. Add the case to T15 and to the OB doc's state text if it differs.

*Status:* Fixed (39bc9e86)

#### P9 — minor — `limit.set` and `held_from` need two input rules

*Where:* D-E4c-5, D-E4c-1 (`held_from`).

*Problem:* (1) `limit-invalid` for an `issuer_did` that "does not start with `did:`" is weaker than the check the rest of the crate uses, `person::is_did_key` ([requests.rs:326](../../../../crates/roym_core/src/eep/requests.rs#L326), `check_holdings_request`). The row id is `limit:<issuer_did>:<currency>`, so a long or odd string becomes part of a row id. (2) `held_from` reads through the `issuer_did` index. In `held`, `demand:`, `split:` and `holdings:` rows also have an `issuer_did` field, so the index returns them too. Only `held:` rows are versions.

*Fix:* Use `person::is_did_key` in `limit.set`. Say that `held_from` keeps only ids with the `held:` prefix, and add a T14 case with an open demand and a holdings request to the same issuer (they must not change `held_minor`).

*Status:* Fixed (39bc9e86)

#### P10 — minor — The behaviour-change audit and the doc close-out miss four facts

*Where:* section 4, section 2.3, section 9, point 2.2-7.

*Problem:* (1) `obligation.export` becomes a call that writes: it derives the log before it reads the sections (D-E4c-9). A9 lists the new section but not that the export now creates rows. A test or a caller that assumes a read-only export (a restore test that compares row counts) can be surprised. (2) Point 2.2-7 and D-E4c-1 say a wallet load reads `eeps` once. The wallet then also calls `obligation.outstanding`, which runs its own `read_issuer_rows`, so the wallet reads `eeps` twice (and `limit.list` reads `held`). Either say it, or let `outstanding` share the pass (for example one `eep.list` field per currency). (3) The OB doc's "statement hook" text says the section "stays `not-available`" when `obligation` is missing and that events exclude "`eep-received` and the demand events"; the plan puts the `not-available` change only in the agreements doc. Both docs state the rule, so both need a Deviation sentence. (4) The comment above `depends_on` for `transaction` in [roym.toml:78-84](../../../../crates/roym_core/app/roym.toml#L78) says why `obligation` is a dependency (`can-issue`, `issue`, `receive`); it does not name `statement-part`.

*Fix:* Add the four to section 4 or section 2.3 and to the close-out list.

*Status:* Fixed (39bc9e86)

#### P11 — minor — Wrong links, and files and callers the size and test lists miss

*Where:* section 2.2 point 9, section 8, section 6 S0 and S5, section 7.1, section 7.4.

*Problem:* (1) The `ackin:` store is at [wire.rs:200-208](../../../../crates/roym_obligation/src/app/wire.rs#L200), not `wire.rs:216-224` (that range is `peek_ack` and `junk`). (2) The cite `drive.rs:270-272` for a `poll:` delete is wrong (see P2). (3) The near-limit table has no row for `crates/roym_core/src/statement/tests.rs` (779 lines; T7 changes a test there), `crates/roym_web/tests/method_contract/contract.rs` (764; seven new methods and the unrouted list), `crates/substrate/tests/common/roym.rs` (795; T29 may need a helper for `limit.check` or `obligation.outstanding`) and `drive/tests.rs` is listed but the `HeldRows` change touches its call sites. (4) The callers of `statement.export` that S0 must find include `dual_build_parity/statement.rs` scenario 277 (a timed run with a 10-second assert, now with one more sibling call and a derive), `transaction_validation.rs:58` and `substrate/tests/roym_statement_e2e.rs:87-90`; the plan names only scenario 270. Scenario 277 does not enrol `obligation` for signing; check that `signing::owner_did` works there. (5) T11's allow-list of modules that may name `EEP_LOG` omits `store.rs`, where the constant and `ensure_eep_log` live, and `app.rs`.

*Fix:* Correct the links, add the three files to section 7.4 with a move-out plan (new helper files, as E4b did), name scenario 277 and the e2e in S0 and T24, and add `store.rs` to T11.

*Status:* Fixed (39bc9e86)

#### P12 — minor — The Hub does not say what happens when the new calls fail

*Where:* D-E4c-10, T30, T31.

*Problem:* `obligation.outstanding` refuses `statement-total-overflow` when a sum passes `MAX_SAFE_INTEGER`, and `limit.check`/`limit.list` can fail when `obligation` is down. The plan says nothing about the screen. The notice is drawn on every refresh of the thread, so a failure there must not break the card; the stated total is drawn in the wallet, so it must not blank the wallet.

*Fix:* Write the rule: a failed `limit.check` or `obligation.outstanding` shows no notice or no total line (as `loadEepReturns` does for a wallet it cannot read), and the rest of the screen still draws. Add one failing-call case to T30 and T31.

*Status:* Fixed (39bc9e86)

#### P13 — minor — Two wording points in the user-facing text

*Where:* "How this is shown to an end user", D-E4c-10 (Hindi strings).

*Problem:* (1) The third bullet says Bob sees the total "above 'EEPs I issued'". The label in the Hub is "Earnest effort promises I issued" (`eep-wallet-issued`). A quoted label must be the real one. (2) The plan estimates about 15 new strings in +1 KB of Hindi catalog. Hindi lines are about 100 bytes each, so 15 lines are 1.5 to 2 KB raw, and about 0.8 to 1 KB after `gzip -9`. That is at the limit. The plan has a step to measure, but no fallback.

*Fix:* Quote the real label. State the fallback if the catalog goes over: merge the two notice lines into one string with a placeholder, and drop "caught up" and "conflict" from the statement list to a shared word.

*Status:* Fixed (39bc9e86)

## Code review round 1 — Claude Sonnet 5.5 (Claude Code), 2026-12-15

Code reviewed: `git diff origin/main...HEAD` on `feat/m08e-e4c-limits-statement` at `a75e9068` (written by Gemini 3.8 Flash; [PR #434](https://github.com/syneroym/syneroym/pull/434), draft). `main` is `c4234d0e`. Checkout: the main checkout `/Users/pari/gitSyneroym/syneroym`, not a git worktree. `git pull --ff-only` answered "Already up to date".
CI: `gh pr checks 434` (run [49370040265](https://github.com/syneroym/syneroym/actions/runs/49370040265)): **Test 5/6 and Test 6/6 fail**; Lints, Test 1/6 to 4/6, Playwright E2E and CLA pass. Both failures are a stack overflow in a `dual_build_parity` test (R1).
This is round 1 of code review, so there are no earlier code review items to re-check. The 13 plan review items (P1 to P13) were checked against the code instead: see "What was checked" below.
Note for the owner: the working tree of this checkout has an uncommitted edit in `crates/roym_core/src/method.rs` that this review did not make (it boxes the handler future in `typed`). This review reads the committed tip only, and the commit of this round adds only the review file and `status.md`.

**Summary: 1 blocker, 0 major, 4 minor (R1 to R5). 5 open.** After the re-check below: 1 blocker, 0 major, 5 minor (R1 to R6), **6 open**.

### What was checked and found correct

- **Plan review items P1 to P13 are in the code.** P1: `limit.check` takes `returning`, matches only the latest live held version of that issuer and currency, ignores any other entry, and the Hub fills it from the `eep-return` lines ([holding_limit.rs:151-163](../../../../crates/roym_obligation/src/app/holding_limit.rs#L151), [eep_limit.ts:56-67](../../../../crates/roym_web/ui/src/deals/eep_limit.ts#L56)). P2: `finish_poll` is the only code that deletes a `poll:` entry, `sent:` is read once at the top of the loop, and all four branches call it ([drive.rs:208-221](../../../../crates/roym_obligation/src/app/drive.rs#L208), [:299-303](../../../../crates/roym_obligation/src/app/drive.rs#L299)); `issuer_pairs_go_through_gc_entries` walks the real two-poll path first. P3: rule 5 deletes `holdingsend:` first and `holdreq:` last. P4: the drive calls `derive_demand_entries` on the due rows only, and a failure there deletes nothing. P6: rule 4 uses `max(answer_by_secs, decline issued_at_secs) + 30 days`. P7: a fork entry uses the fork row's own `version`, and `positions` adds a fork position only when `version == existing_version`. P8: the state order is closed, claimed, expired, live (`issuer_state_word`). P9: `limit.set` uses `person::is_did_key`, and `held_from` keeps only `held:` ids. P12: a failed `limit.check`, `limit.list` or `obligation.outstanding` draws nothing and does not break the screen.
- **Access control.** `limit.*`, `eeplog.*`, `obligation.outstanding` and `obligation.statement-part` are not in `WIRE_REACHABLE` (unchanged), so `admit::require_internal` keeps them local. The router adds three `Owner` rows, and `obligation.statement-part` has no route, as the router test asserts. No new `CallTarget`, no new host function.
- **Cleanup safety.** Holder pairs are skipped while an `ack:`, `demand:`, `split:` or `holdings:` row that uses the key is not final and read. `out:` is deleted before `sent:` on both sides, so a crash leaves only a `sent:` row. Issuer pairs are found only through `gc:`, which `finish_poll` writes before it deletes `poll:`. A person's decline, versions, forks, claim rows, `reqsend:` and fence rows are never listed by any rule. Each rule is bounded by `MAX_CLEANED` through `budget_allows`.
- **Both builds.** All new service code is in `roym_core`, `roym_obligation` and `roym_transaction`, one source for both builds. `eep_log::holder_eep_log_and_statement_eeps_match_across_builds` compares `eeplog.list` and the statement section across the builds with record-bound fields normalized.
- **Moved paging helper.** `eventlog::page` and `cursor_filter` give the same order, the same cursor edge and the same 1 to 500 clamp as the code they replace in `eventlog_ops.rs`.
- **Wire and change docs.** No wire table change. The seven new methods and the behaviour changes A1 to A13 are in the obligations doc's "Different from the design (E4c)" block and in the agreements doc's Deviations. Decision text matches the plan: `returning`, the `max()` rule for declines, the fork id, the state order, `eep_log` as a backup section. The "Rows that grow" table has `holdreq:`, `holdingsend:`, `gc:` and the log row. The backlog moves the four resolved rows to "Recently resolved" and adds the four new rows (no `eep_log` pruning, `ackin:`, roymctl log command, quote-form limit warning). AGENTS.md already describes the new methods, so it needs no change.
- **Tests and counts.** All 25 test names the plan lists exist. `cargo nextest list` shows 126 (`syneroym-roym-obligation`), 917 (`syneroym-roym-core`) and 359 (`syneroym-roym-transaction`), the same numbers as status.md. The cleanup tests fault the second delete and prove the order. T21 proves the bound (201 rows give 200 and `again`) and that a failing derive asks for no rerun while the earlier `sent` count stays.
- **AGENTS.md checks I ran.** `check-planning-refs.py`, `check-file-lengths`, `check-change-docs`, `check-module-layout`, `check-duplication` (6.54% against the 6.8% ceiling) and `check-lint-suppressions` (38 of 38) all pass. No inline multi-segment paths in the added non-test Rust lines. No comment cites a plan, a slice or a size rule.

### The stack overflow in CI (the request in the review prompt)

Both CI failures are the same crash: `a_holder_receives_a_peer_eep_card_in_both_builds` (an old test) and `holder_eep_log_and_statement_eeps_match_across_builds` (a new test) "overflowed its stack" on the 2 MiB test thread on Linux. I measured the margin on macOS with the committed tip (the unoptimized test binary built at `a75e9068`, as CI builds it; `RUST_MIN_STACK` set per run; `cargo nextest run --retries 0`):

| `RUST_MIN_STACK` (bytes) | `a_holder_receives_a_peer_eep_card_in_both_builds` | `holder_eep_log_and_statement_eeps_match_across_builds` |
| --- | --- | --- |
| 2,097,152 (default) | passes | passes |
| 2,050,000 / 2,000,000 / 1,950,000 | passes (not reliable, see the re-check) | not run |
| 1,900,000 | overflows | overflows |
| 1,750,000 / 1,600,000 | overflows | overflows |

So the old test needs more than 1.9 MB (about 1.8 MiB) on macOS, which is over 90% of the default. E3 R15 recorded "just under 1.6 MiB" for the same test, so the need has grown by about 0.2 MiB since E3, over E4a, E4b and E4c. Linux debug frames are larger than macOS frames, so CI has no margin left. I found no recursion and no loop in the E4c code: the new code on this path adds only more `service_methods!` arms (the `obligation` `dispatch` poll frame is 10,400 bytes in the test binary) and the new sibling call in `statement.export`. I could not attribute the growth to E4c alone without a Linux backtrace or a build of `main` at the same stack sizes, and I did not do either.

### Findings

#### R1 — blocker — Two parity tests overflow their stack on Linux CI, so Test 5/6 and 6/6 are red

*Where:* [crates/roym_web/tests/dual_build_parity/eep_log.rs:23-27](../../../../crates/roym_web/tests/dual_build_parity/eep_log.rs#L23) (new test); [eep_issue.rs](../../../../crates/roym_web/tests/dual_build_parity/eep_issue.rs) `a_holder_receives_a_peer_eep_card_in_both_builds` (old test, red since this branch); the shared causes are the native `dispatch` macro ([method.rs:452-470](../../../../crates/roym_core/src/method.rs#L452), `typed` at [:352-371](../../../../crates/roym_core/src/method.rs#L352)), the new sibling call at [statement_ops.rs:73](../../../../crates/roym_transaction/src/app/statement_ops.rs#L73) and `derive_all` at [statement_part.rs:82](../../../../crates/roym_obligation/src/app/statement_part.rs#L82).

*Problem:* In an unoptimized native build every `service_methods!` arm keeps its handler future in the `dispatch` poll frame, and the sibling-call chain `transaction` to `obligation` nests two of these frames, plus the host and harness frames, on one 2 MiB test thread. The E3 R15 fix left about 0.4 MiB of margin and E4a to E4c used it. This cause is likely, not proven: the `obligation` `dispatch` poll frame measures only 10,400 bytes, so the deep frames are not yet named (see the re-check). The test author already wrapped the new test in `Box::pin(run())`; that moves only the test body to the heap and does not shrink the frames below it.

*Failure case:* CI runs on Linux with the default stack: Test 5/6 and Test 6/6 abort with SIGABRT on every retry. The branch cannot merge.

*Fix:* Do not raise `RUST_MIN_STACK` (E3 R15 rejected that). Reduce the frames on the path, then show both tests green in CI. (1) Box the handler future in `typed` for non-wasm builds, so no arm's future lives in a `dispatch` frame. The uncommitted edit in the working tree of this checkout does that; it is not reviewed here. (2) Box the two largest new futures that run inside a dispatch: `eeplog::derive_all` (it holds both full row sets and their parsed copies) at its four callers (`eeplog::list_at`, `rebuild_at`, `statement_part_at` and `backup::export`), and the sibling call in `statement_ops::export_at`. (3) Re-run the table above: the old test must pass at 1,600,000 bytes again on macOS, which is the margin that E3 R15 settled on. Keep that table in the fix note.

*Status:* Fixed (4838c758)

#### R2 — minor — The cleanup stops at the first error, so one bad row starves every later rule

*Where:* [drive/cleanup.rs:38-69](../../../../crates/roym_obligation/src/app/drive/cleanup.rs#L38) (`run` and `run_inner`).

*Problem:* `run_inner` uses `?` on each rule in turn, and `run` turns any error into `(cleaned, false)` with no trace. A rule that fails on every run (a delete that the data layer refuses for one row) therefore stops rules 2 to 5 for ever, and nobody can see it. The plan says "a cleanup error ends the cleanup for this run"; it does not say that this must also hold for the later rules on the next run.

*Failure case:* `clean_held_pairs` fails on one corrupt `sent:` row every minute. `gc:` entries, demand rows, coded declines and holdings requests are never cleaned, which is the unbounded growth that OB-66 exists to stop. `DriveOutput.cleaned` stays 0 and the drive looks healthy.

*Fix:* Run all five rules on every pass. Keep the first error, stop the failing rule only, and return `again = false` as now. Report the failure the way other drive steps report theirs (a counter or a returned note), not only by `cleaned == 0`. Add a case to `the_cleanup_stops_at_its_bound_and_a_failure_asks_for_no_rerun` in which rule 1 fails and rule 3 still deletes.

*Status:* Fixed (4838c758)

#### R3 — minor — `limit.set` without `max_minor` removes the limit

*Where:* [method/obligation/ledger.rs:12-15](../../../../crates/roym_core/src/method/obligation/ledger.rs#L12), `LimitSetInput.max_minor: Option<i64>`; [holding_limit.rs:55-69](../../../../crates/roym_obligation/src/app/holding_limit.rs#L55).

*Problem:* The plan says `max_minor` is "`i64 | null`" and that `null` removes the row. With a plain `Option<i64>`, serde also accepts a body where the key is missing, and treats it as `null`. A client that forgets the field, or that is built from an older shape, deletes the person's limit without any error. The unknown-field check (`deny_unknown_fields`) catches a misspelled key but not an absent one.

*Failure case:* `{ "issuer_did": "did:key:z…", "currency": "EUR" }` answers `{}` and the limit row is gone.

*Fix:* Require the key to be present: `#[serde(deserialize_with = "…")]` that rejects a missing field (or a separate `limit.remove`), and a test in T14 that a body without `max_minor` answers `-32602`.

*Status:* Fixed (4838c758)

#### R4 — minor — The Hub test card has a field that real quote cards do not have, so the production path of `eepLimitNotice` is not tested

*Where:* [eep_limit.test.ts:28-36](../../../../crates/roym_web/ui/src/deals/eep_limit.test.ts#L28), [eep_limit.ts:35-37](../../../../crates/roym_web/ui/src/deals/eep_limit.ts#L35).

*Problem:* A quote card's `data` is the quote record's payload (`QuotePayload`: `quote_id`, `conversation`, `sequence`, `answers`, `counterparty_did`, `terms`). It has no `quote_author_did`. The code falls back to `card.issuer` for that case, and the demo story proves the fallback works. The unit-test fixture sets `quote_author_did` in `data`, so the fallback is never run in T31, and a change to it would pass the unit tests.

*Failure case:* A refactor that drops the `card.issuer` fallback keeps T31 green and breaks the notice on every real quote; only the Playwright story would show it, one CI shard later.

*Fix:* Build the fixture in the real shape (no `quote_author_did` in `data`; the author in `card.issuer`), and keep one case with the key present only if some path still sends it.

*Status:* Fixed (4838c758)

#### R5 — minor — status.md says the gates pass and the slice is done, while CI is red

*Where:* [status.md:20](status.md#L20) (E4c row, Evidence).

*Problem:* The row says "`mise run verify`: all 16 gates pass … `dual_build_parity` 365 with 1 skipped". That was true on the author's Mac, where the stack margin is larger. The row does not say that the CI run for the pushed tip is red, so a reader takes "all gates pass" as the state of the PR. E3 had the same pattern (R15 and the CI note in its row).

*Failure case:* The owner reads "all 16 gates pass" and marks the PR ready while Test 5/6 and 6/6 fail.

*Fix:* Name the machine the gates ran on, and append the CI result of the tip (run id, which shards fail) to the Evidence cell. Replace it with the green run after R1 is fixed. Do not remove the earlier text.

*Status:* Fixed (this docs commit).

### Code review round 1 fixes — Gemini 3.8 Flash, 2026-12-15

Code fixes committed in `4838c758` on `feat/m08e-e4c-limits-statement`:

- **R1 (blocker, stack overflow):** Boxed `handler(host, input)` in `typed` for `#[cfg(not(target_arch = "wasm32"))]` ([method.rs:363](../../../../crates/roym_core/src/method.rs#L363)), boxed `eeplog::derive_all` under `#[cfg(not(target_arch = "wasm32"))]` at its four callers (`eeplog::list_at`, `eeplog::rebuild_at`, `statement_part_at`, `backup::export`), and boxed the sibling call in `statement_ops::export_at` ([statement_ops.rs:73](../../../../crates/roym_transaction/src/app/statement_ops.rs#L73)). Re-measured on macOS aarch64 against the rebuilt unoptimized `dual_build_parity` binary (`RUST_MIN_STACK` set per run):

| `RUST_MIN_STACK` (bytes) | `a_holder_receives_a_peer_eep_card_in_both_builds` | `holder_eep_log_and_statement_eeps_match_across_builds` |
| --- | --- | --- |
| 2,097,152 (default) | passes | passes |
| 1,900,000 | passes | passes |
| 1,750,000 | passes | passes |
| 1,600,000 | passes | passes |
| 1,200,000 | passes | passes |

- **R2 (minor, cleanup errors):** Changed [cleanup.rs](../../../../crates/roym_obligation/src/app/drive/cleanup.rs) to run all five rules on each pass while budget allows, stopping only a failing rule, returning `again = false` when any error occurred, and reporting `cleanup_errors: u32` (`#[serde(default, skip_serializing_if = "is_zero_u32")]`) in [DriveOutput](../../../../crates/roym_core/src/method/obligation.rs#L307). Extended `the_cleanup_stops_at_its_bound_and_a_failure_asks_for_no_rerun` to fault rule 1 on `HELD` while rule 3 still deletes a due demand row and `cleanup_errors == 1`.
- **R3 (minor, `limit.set` `max_minor` key):** Added `deserialize_required_nullable_i64` to [LimitSetInput](../../../../crates/roym_core/src/method/obligation/ledger.rs#L8) so a request missing `"max_minor"` returns `-32602` (`InvalidParams`), while `"max_minor": null` still removes the limit; tested in `holding_limit::tests::assert_invalid_inputs`.
- **R4 (minor, Hub quote card fixture):** Updated [eep_limit.test.ts](../../../../crates/roym_web/ui/src/deals/eep_limit.test.ts#L13) so `quoteCard` matches the real `QuotePayload` shape (author on `card.issuer`, no `data.quote_author_did`), with an explicit check for optional `data.quote_author_did`.
- **R5 (minor, `status.md` CI reporting):** Named the machine (`macOS aarch64`) on the local `mise run verify` run in [status.md:20](status.md#L20), set Step to `Fixes done`, updated sizes after the owner approved the `+169`-byte adjustment (`2,115,018` B for `obligation`, `3,299,297` B for `transaction`), and recorded `4838c758` fixes with CI pending on push.

Targeted checks on `4838c758`: `cargo +nightly-2026-04-06 fmt --all -- --check`, `cargo clippy -q --workspace --all-targets --all-features -- -D warnings`, `python3 .github/scripts/check-planning-refs.py`, `check-file-lengths`, `check-duplication` (6.54%), `syneroym-roym-core` (917) + `syneroym-roym-obligation` (126) + `syneroym-roym-transaction` (359) + `syneroym-roym-web` (lib 6, `dual_build_parity` 365 with 1 skipped, `method_contract` 187): **1,959 passed, 1 skipped**; Hub UI **1,075 passed across 104 files** (`visible-text` 28 passed); `mise run build:roym` `obligation` 2,115,018 B (owner-accepted ceiling 2026-12-15), `transaction` 3,299,297 B, all others unchanged (R1 to R5 closed; R6 follows below).

### Re-check — Claude Opus 5.5 (Claude Code), 2026-12-15

The owner asked a second model to re-check round 1. I read the committed code at `8c482c51` (the tip of round 1; the code is the same as at `a75e9068`) with `git show`, not the working tree. Another session is editing the working tree to fix R1 to R5, so the working tree is not the reviewed code. I did not run a new build.

**Corrections to round 1.**

- **The stack table.** The test binary in `target/` was rebuilt at 07:41 and 07:51. `crates/roym_core/src/method.rs` in the working tree changed at 07:22, after the probe build at 07:21. So only the first probe rows (2,097,152 passes; 1,900,000, 1,750,000 and 1,600,000 overflow) measure the committed tip. The 1,950,000 to 2,050,000 rows may measure the uncommitted edit that boxes the handler future in `typed`, and they are marked "not reliable" in the table above. The conclusion stays: the old test needs more than 1.9 MB of the 2,097,152-byte default on macOS, and CI fails on Linux.
- **The cause in R1.** Round 1 said the `dispatch` arms are the cause. That is a likely cause, not a measured one. The `obligation` `dispatch` poll frame is 10,400 bytes, and boxing `typed` alone may not win back 0.3 MiB. The R1 fix should start by naming the deep frames. One way: launch the test binary under `lldb` (launch, not attach) with `RUST_MIN_STACK=1600000` and `--exact` on the test name, then take `bt` at the crash and subtract the stack pointers of neighbour frames. Then box the largest futures on that path. The pass bar of R1 stays: the old test passes at 1,600,000 bytes on macOS, then CI is green.
- **R5.** "True on the author's Mac" is my assumption about where `mise run verify` ran. The fix does not change: say where the gates ran, and add the CI result.

**Round 1 items confirmed.** R1: CI run 49370040265 fails Test 5/6 and 6/6 on these two tests, and no code in E4c recurses on this path. R2: `run_inner` returns at the first `?`, and `run` drops the error, so rules after a failing one never run. R3: `LimitSetInput.max_minor` is a plain `Option<i64>`; serde reads a missing key as `None`, and `set_at` then deletes the row. R4: a quote card row's `data` is `disclosures::plain_view` of the `QuotePayload` (`file_own_card` in `crates/roym_transaction/src/app.rs`, and the sync path), which has no `quote_author_did`; the author comes from `CardRow.issuer`.

**Also checked and found correct.** All 17 new i18n keys have the same placeholders in `en.ftl` and `hi.ftl`. The output changes `DriveOutput.cleaned` and the `claimed` state word are in rows A6 and A5 of the plan. `LimitCheckInput.returning` is in the plan's `limit.check` spec and the obligations doc's E4c block. `EepPosition.eep_id` as a string and the typed `EepEvent` are in the agreements doc's Deviations. The cleanup constants (200 rows, 86,400 seconds, 30 days) match the OB doc's "Rows that grow" table.

#### R6 — minor — The shared log cursor skips an entry created in the same second as the cursor

*Where:* [crates/roym_core/src/eventlog.rs](../../../../crates/roym_core/src/eventlog.rs) `page` and `cursor_filter` (moved here by E4c); [eeplog.rs:42-53](../../../../crates/roym_obligation/src/app/eeplog.rs#L42) (`list_at` derives, then pages); the same rule in `transaction`'s `eventlog_ops::list_at`.

*Problem:* The derive stamps each new entry with `recorded_at_secs = now` and the list pages by `(recorded_at_secs, id)`. The agreements doc promises that "an old event that is appended late is not skipped by the cursor". That holds only across seconds. If page 1 ends with the cursor `(T, id_k)` and a derive in the same second T creates an entry whose id sorts before `id_k`, page 2 keeps only rows with `recorded_at_secs > T`, or `= T` with `id > id_k`. So that entry is never listed. The rule is older than E4c (the `transaction` log has it), but E4c moves it into the shared helper and gives it to `eeplog.list`, where the plan's Q1 relies on the same promise.

*Failure case:* A client lists `eeplog.list { limit: 2 }` at second T and gets a cursor. In the same second, a card files a new version whose entry id sorts first, and the client asks for the next page, still at second T. The new entry is never returned to that client, even by later pages.

*Fix:* In `page`, return only rows with `recorded_at_secs < now` (pass `now`), so a cursor never ends inside a second that can still get entries. An entry then shows up to one second late. Or use a per-log sequence number as the cursor's first key. Add a test to T8 (`page_keeps_the_eventlog_cursor_rules`) that creates a lower-id entry in the cursor's second and finds it on the next page. If the owner keeps the rule, write the limit into the agreements doc next to "Two times".

*Status:* Fixed (owner decision, this docs commit). On 2026-12-15 the owner kept the `(recorded_at_secs, id)` cursor rule (since `recorded_at_secs < now` hides entries just derived inside `list_at`, and changing the cursor to a sequence key breaks the `EventLogCursor` shape) and recorded the same-second boundary next to "Two times" in [roym-agreements/change.md](../../changes/roym-agreements/change.md#L917). All 6 items (R1 to R6) closed: **0 open.**

## Code review round 2 — Claude Opus 5.5 (Claude Code), 2026-12-15

Code reviewed: the fix commits `4838c758` (code) and `fad98359` (docs) on `feat/m08e-e4c-limits-statement`, tip `fad98359`. This round checks the fixes of R1 to R6 only, plus the new code they add.
CI: run [49450940770](https://github.com/syneroym/syneroym/actions/runs/49450940770) at `fad98359`: **all jobs pass** (Lints, Test 1/6 to 6/6, Playwright E2E, CLA, CI Pipeline). Test 5/6 and 6/6, red in round 1, are green.

**Summary: R1 to R6 confirmed fixed. 0 blocker, 0 major, 1 minor new (R7). 1 open.**

### What I ran

- `mise run build:roym` (exit 0), so the parity tests load WASM built from `fad98359`.
- `cargo nextest run -p syneroym-roym-obligation -p syneroym-roym-core -p syneroym-roym-transaction`: 1,402 passed, 0 skipped (126 + 917 + 359, the counts in status.md).
- The two parity tests of R1, each alone, `--retries 0`, macOS aarch64, unoptimized test binary:

| `RUST_MIN_STACK` (bytes) | `a_holder_receives_a_peer_eep_card_in_both_builds` | `holder_eep_log_and_statement_eeps_match_across_builds` |
| --- | --- | --- |
| 2,097,152 (default) | passes | passes |
| 1,600,000 | passes | passes |
| 1,400,000 | passes | passes |
| 1,200,000 | passes | passes |

- `npx vitest run src/deals/eep_limit.test.ts`: 3 passed.

### Fixes confirmed

- **R1 — Fixed.** `typed` boxes the handler future on non-wasm builds ([method.rs:363-369](../../../../crates/roym_core/src/method.rs#L363)). The four callers of `eeplog::derive_all` box it on non-wasm builds, and `statement_ops::export_at` boxes the sibling call in both builds. Both tests now pass at 1,200,000 bytes, below the 1,600,000-byte bar this finding set, and CI is green on Linux. The stack size was not raised. The WASM build keeps the unboxed path, so the size cost stays out of the components (`obligation` grew by 169 bytes over the whole fix commit, from R2 and R3).
- **R2 — Fixed.** `cleanup::run` runs the next rule after a failing one, counts the failure in `DriveOutput.cleanup_errors`, and answers `again = false` when any rule failed. A rule that hits the 200-row bound still stops the later rules, as before. The extended test faults a rule-1 delete and shows rule 3 deleting a due demand row in the same pass, with `cleanup_errors == 1`.
- **R3 — Fixed.** `max_minor` uses `deserialize_with`, so serde no longer treats a missing key as `None`, and the missing-key body answers `-32602`. `"max_minor": null` still removes a limit. `assert_invalid_inputs` in `holding_limit/tests.rs` covers the missing key.
- **R4 — Fixed.** The `quoteCard` fixture now has the author on `card.issuer` and no `quote_author_did` in `data`, so the default cases run the production fallback. One added case keeps an explicit `quote_author_did` and checks that it wins.
- **R5 — Fixed.** The status row names the machine of the local `mise run verify` run (macOS aarch64). The CI result of the fix tip is added to the row in this round.
- **R6 — Fixed (owner kept the rule).** The agreements doc now states the one-second limit of the cursor next to "Two times", names `eeplog.list` too, and says what a reader does. The reason given holds: filtering to `recorded_at_secs < now` would hide the entries that `list_at` derives just before it pages.

### Findings

#### R7 — minor — The `obligation.drive` doc comment now documents `is_zero_u32`, and `DriveOutput` has no doc

*Where:* [crates/roym_core/src/method/obligation.rs:301-307](../../../../crates/roym_core/src/method/obligation.rs#L301) at `fad98359`.

*Problem:* The fix put `fn is_zero_u32` between the line `/// \`obligation.drive\`: one bounded pass of the outbox and the counters.` and `pub struct DriveOutput`. The doc comment now belongs to the helper. `DriveOutput`, a public wire type, has no doc, and rustdoc shows a wrong sentence on a private function. The new field `cleanup_errors` has no doc either, while the fields near it that need one (`again`) have one.

*Failure case:* A reader of the generated docs or of an IDE hover on `DriveOutput` sees nothing, and the hover on `is_zero_u32` says it is `obligation.drive`.

*Fix:* Move `is_zero_u32` above the doc comment (or below the struct), so the comment sits on `DriveOutput` again. Add one line on `cleanup_errors`: the number of cleanup rules that failed in this pass; any failure makes `again` false.

*Status:* Fixed (the commit that adds this line): `is_zero_u32` moved above the doc comment, which is on `DriveOutput` again, and `cleanup_errors` has a doc line. Comments only, so no component size change. fmt, clippy `-D warnings` on `syneroym-roym-core` and its 917 tests pass. **0 open.**
