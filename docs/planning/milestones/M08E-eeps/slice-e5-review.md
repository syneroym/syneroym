# M08E slice E5 — review

*Reader: the developer who fixes the E5 plan and carries out E5, and the project owner. This file holds the review findings for slice E5 (Close-out). Plan review findings are P1, P2, …. Code review findings are R1, R2, …. Ids are never renumbered. Every item has a status: `Open`, `Fixed (<sha>)`, `Rejected: <reason>` or `Deferred: <backlog link>`.*

## Plan review round 1 — Claude Sonnet 5.5 (Claude Code), 2026-12-15

Plan reviewed: [slice-e5-implementation-plan.md](slice-e5-implementation-plan.md) (written by Claude Opus 5.5), on branch `feat/m08e-e4c-limits-statement` at `af8d6967`. The plan and the E5 status row are not committed yet. `main` is still `c4234d0e`, and [PR #434](https://github.com/syneroym/syneroym/pull/434) is not merged.
Checkout: the main checkout `/Users/pari/gitSyneroym/syneroym`, not a git worktree (`git rev-parse --git-dir` and `--git-common-dir` are both `.git`).
This is round 1, so there are no earlier items to re-check.

**Change docs.** The prompt lists `roym-obligations`, `roym-value-exchange`, `roym-agreements` and `service-mailbox`. [task.md](task.md), E5 (task.md:209), says "all four". `git diff --stat 02b2f449..HEAD -- docs/planning/changes` shows that M08E touched exactly these four docs. Nothing is missing from the list. Other change docs that still talk about M08E as future work are in P11. The split of facts is right: criteria and designs go to the doc that owns them (Q1 (a)); the agreements doc owns `Answers`, the card table and the reason codes; the mailbox doc owns the retry-later rule of the call fence and the puller; the overview owns VX-15, VX-17, VX-18 and VX-24.

**Summary:** 0 blocker, 2 major, 13 minor (P1 to P15). All 15 fixed (uncommitted) by Gemini 4 Hydrogen on 2026-12-15 (**0 open**).

### What was checked and found correct

- **The plan's facts about the code.** I checked the links and claims below against the base. They are right: [change_docs.rs:116](../../../../xtask/src/change_docs.rs#L116) (the `done` rules); [proxy.rs:165](../../../../crates/rpc/src/proxy.rs#L165) (`-32089`) and `wasm_guest_error_code` (:175); [call_dedup.rs:125](../../../../crates/router/src/call_dedup.rs#L125); [proxy_outbox.rs:132](../../../../crates/router/src/proxy_outbox.rs#L132); [mailbox_pull/message.rs:239](../../../../crates/router/src/mailbox_pull/message.rs#L239); [invocation.wit:42, :48](../../../../crates/wit_interfaces/wit/invocation/invocation.wit#L42); [proxy.wit:225](../../../../crates/wit_interfaces/wit/proxy/proxy.wit#L225); [card.rs:11](../../../../crates/roym_core/src/card.rs#L11) (eleven types); [deal.rs:217](../../../../crates/roym_core/src/deal.rs#L217) (`Answers::Demand`); [wire/tests.rs:397](../../../../crates/roym_obligation/src/app/wire/tests.rs#L397); [roym_eep_demand_e2e.rs:147](../../../../crates/substrate/tests/roym_eep_demand_e2e.rs#L147); [roym_eep_issue_e2e.rs:145, :206](../../../../crates/substrate/tests/roym_eep_issue_e2e.rs#L145); [transition/tests.rs:513, :564](../../../../crates/roym_core/src/deal/transition/tests.rs#L513); `deal/tests.rs` has 530 lines.
- **Living-doc and backlog lines.** `system-architecture.md` :643, :645, :752-755, :1167, :2127, :2141, :2906; `developer-guide.md` :574, :1706; `traceability-matrix.md` :26, :56, :72; `system-requirements-spec.md` :864, :1102, :1491-1503; `roym-integrated-experience-spec.md` :102, :822-826; `TERMINOLOGY.md` :151 and "Shop terms" at :162; `demo/demo.md` "R7" at :1471; `roadmap.md` :66-67; `M08-overview.md` :38; backlog :218, :347, :350, :351, :409, :667, :668. All match.
- **Pass 1 of D-E5-1.** I ran the script as written (output to `$TMPDIR`). It reads 71 `OB`, 56 `VX` and 52 `AG` rows and prints exactly `OB-43` and `OB-60`, as point 2.2-1 and 2.2-2 say.
- **Points 2.2-1, 2, 5, 6, 8, 9, 12, 13, 14, 15, 17, 18.**
  - Point 6: `evidence.verify` is the only `api.rs` method missing from the Methods table (OB doc:1073-1097). I compared every method name.
  - Point 9: the integrated spec's `Obligation` row ends at E4b and lacks `limit.*`, `obligation.outstanding`, `eeplog.*` and `obligation.statement-part`.
  - Point 12: the architecture doc has no word on `-32089` or retry later. Point 13: the developer guide has no word on `enqueue-tracked`, `queued-status`, `delivery` or `service-id`.
  - Point 14: the E3a note is under Close-out (MB doc:433-435), not under "Changed after this change was done" (MB doc:416).
  - Point 15: the backlog has the no-mailbox row (:350) and the key revoke screen (:218). It has no row for the other items listed. E4c already added "The `eep_log` has no pruning" (:368), which the plan correctly leaves out.
  - Point 17: roadmap, overview progress line, VX Tasks box (VX doc:737), task.md status line and the OB E5 box all still say M08E is open.
  - Point 18: M08G and M08H task.md files have "Open before planning" sections and no "From M08E" list.
- **Point 7 (OB-68).** `roym_eep_demand_e2e.rs` has three tests; only one keeps the issuer offline and brings it back. The "could not reach the issuer" level is a unit test in `eep/requests/tests.rs:526`. The row says "(both cases)", so the plan's reading is right.
- **No `TODO` or `FIXME` line** is added in code by `02b2f449..HEAD`. The in-code markers section needs no row.
- **Component sizes and Hub size** do not change (docs only, plus one unit test).
- **"How this is shown to an end user"** is present: one plain sentence for the end user and three developer bullets. It invents no story.
- **Section 2.2 and D-E5-8 do not repeat E4c rows.** The plan keeps `ackin:`, `eep_log` pruning and the other E4c backlog rows out of its list. That is right.
- **The count "21 rows" in D-E5-7** matches the list.
- **Step order.** S0 to S9 build in order, except the S7/S8 order (P14). Each step changes documents only, except S2. No step needs a code file that a later step creates.
- **CLA line** is in S9. **Both builds:** no production change, so nothing to check. **Security:** E5 adds no method, route or wire change. The only new text that makes a security claim is the retry-later rule (point 12); its facts are right (a service may answer `-32089` only when it made no lasting change, [proxy.rs:162-165](../../../../crates/rpc/src/proxy.rs#L162)).

### The extra points of the prompt

The focus is "none". I spent most of the time on what the plan does not cover: whether pass 2 and pass 3 give real proof that a test ran (P1), what Q4 (a) leaves false in the other living docs (P2), the stale words that the plan's own grep would find (P6), and the docs outside the four that still talk about M08E as future (P11).

### Owner questions: reviewer view

I give a view only. The owner decides.

- **Q1, where the facts go: (a).** It meets the rule for the owning docs and keeps the obligations doc's rows as the record. Two conditions: fix the whole `Answers` block of the agreements doc, which is out of date by more than `demand` (P7); and add the VX-16 line to the overview's block (P8).
- **Q2, the obligations doc becomes `done`: (a).** `check-change-docs` is stateless: `in-progress` is a legal status and `done` is checked again at M08H's close-out. The overview stays `draft`, as M08D did.
- **Q3, small tests in E5: (a).** The 40-line limit holds. T1 is smaller than the plan says, and it belongs in `deal/tests/eep.rs` (P9). Record each larger gap in "Found at the M08E close-out" and in the one backlog row, as planned.
- **Q4, `[APP-ESC]`: (a), with one addition.** The requirements text is false today, and M08E built the replacement. But the architecture doc still describes a Syneroym Coin and a mutual credit ledger as planned, with a legal gate. Do both docs together, or neither (P2).
- **Q5, the runbook section: (a).** Story 81 now also shows the limit notice, the stated total and the statement's EEP part (E4c), so R8 should list those steps too. Mark the whole section "Rehearse" until someone runs it live.
- **Q6, how E5 reaches `main`: (a).** One PR per slice. Note that #433 and the earlier slices were squash-merged, so the ancestor check in S0 must change (P3). The plan file and the E5 status row are uncommitted: carry them over with `git stash` or commit them on the E4c branch first, as the owner prefers.

### Owner answers

The owner accepted the reviewer view of Q1 to Q6 on 2026-12-15, with the conditions above. They are recorded in the plan under "Owner answers".

### Findings

#### P1 — major — "Tests run" is never proved, and `mise run verify` can skip the test gates by itself

*Where:* D-E5-1 pass 2, section 6 steps S1 and S7, section 7.2, exit criteria 6; `xtask/src/verify.rs`.

*Problem:* Pass 2 is `cargo nextest list` plus `grep -w`. A listing proves that a test exists, not that it ran or what it did. Three things make the gap real.
1. The two-node test files of M08E (`roym_eep_issue_e2e.rs`, `_return_`, `_split_`, `_demand_`, `_demand_mailbox_`) call `roym_artifacts_present()` and return early with "skipping: Roym wasm/UI artifacts not built" when the built Roym WASM files are missing. Such a test passes in no time. Nothing in pass 2 or pass 3 notices.
2. The parity suites (`dual_build_parity/*.rs`, named by OB-31, OB-33, OB-34, OB-35 and others) load pre-built WASM. They run stale code unless `mise run build:roym` ran first. The plan names `build:roym` nowhere in S0 to S2.
3. `verify` computes "docs only" as every path of `git diff --name-only main...` plus the working tree being a `.md` file or under `docs/` ([verify.rs:194-199](../../../../xtask/src/verify.rs#L194) and `changed_paths` below it). For such a change `nextest`, `hub-ui`, `doctests` and `e2e` are skipped without any `--skip`. On the E4c branch the diff holds E4c code, so all gates run. After #434 merges, an E5 branch with no T1 is docs-only, and `verify` prints "Docs-only change detected -- skipping …". Exit criterion 6 ("all gates, no `--skip`") is then true and says nothing.

*Failure case:* The implementer marks OB-20 "met". Its two-node test (`two_nodes_race_two_deals_for_one_eep`) was listed, but ran as an early return because the artifacts were old or missing. `verify` on the docs-only E5 branch skips `nextest` and `e2e`. Status.md says "all gates pass", and the row is never really checked at run time.

*Fix:* (a) In pass 2, run the tests, not only list them: `mise run build:roym`, then `cargo nextest run` with a filter built from the names of pass 1, for the crates and test files named by the rows. Keep the log in `target/` and grep it for `skipping:`. A row whose only two-node test printed `skipping:` is not "met". (b) Say in S7 that the implementer reads the first lines of `verify` for the "Docs-only change detected" note and records which gates ran. When E5 has no test change, S7 says so in status.md, and the targeted run of (a) is the test evidence. (c) Replace "all gates, no `--skip`" in criterion 6 with "every gate that `verify` did not skip for a docs-only change; the skipped gates are named".

*Status:* Fixed (uncommitted) — re-fixed to use `--success-output final` (or `--no-capture`) and check two-node run times in D-E5-1 pass 2, S1, and 7.3.

#### P2 — major — Q4 (a) makes the requirements spec true and leaves the architecture doc saying the opposite

*Where:* Q4, D-E5-6 (the table row for the requirements spec), D-E5-3 last bullet.

*Problem:* The plan changes `[APP-ESC]` so that EEPs replace the native token and the mutual credit, and "Syneroym has no blockchain token". It does not look at the architecture doc. That doc still says, in the Payments part:
- [:1143](../../../system-architecture.md#L1143): "Mutual credit … legal review required before rollout";
- [:1145](../../../system-architecture.md#L1145): "Syneroym Coin … Internal ledger token … legal review required before launch";
- [:1797](../../../system-architecture.md#L1797), [:3158-3166](../../../system-architecture.md#L3158) (the Dynamic Ledger Network) and the open question OQ-9 ([:3243](../../../system-architecture.md#L3243)): regulatory review for mutual credit and the coin.

The overview's close-out names the same item for the architecture doc: "Remove the legal review gate for mutual credit, by the owner decision above" (VX doc:799). The overview also says (VX doc:134) that the native token and the mutual credit ledger are out of scope. The plan ticks the overview's `[APP-ESC]` item "early" and so the pair of living docs would contradict each other. AGENTS.md's Living-Docs Close-out asks exactly "is any statement now false".

*Failure case:* A reader opens the requirements spec ("no native token; EEPs replace it") and then the architecture doc ("the Syneroym Coin and a bilateral IOU ledger, pending legal review"). One of them is wrong, and the plan changed only one.

*Fix:* Extend Q4 (a) and D-E5-6: the architecture doc's Payments part (:1118-1145), the decision row at :1797, the DLN part at :3158-3166 and OQ-9 at :3243 say that EEPs replace the coin and the mutual credit; the "Envisioned" notes for escrow stay. If the owner prefers not to touch the architecture doc now, Q4 must be (b) for both docs. Either way, tick the overview's `[APP-ESC]` item and its architecture item together, or neither. The backlog row at :347 already says "Replaced by EEPs"; keep it.

*Status:* Fixed (uncommitted)

#### P3 — minor — S0's check that E4c is on `main` cannot pass after a squash merge

*Where:* Step S0, second bullet.

*Problem:* `git merge-base --is-ancestor <E4c tip> main` is true only for a merge or fast-forward. This repository squash-merges: `main` has one commit per PR (`c4234d0e … (#433)`, `020d60e1 … (#432)`), and `git merge-base --is-ancestor d936b922 main` (a commit of #433) is false. After #434 merges, the check fails for a correct state, and an implementer may stop or think #434 is missing.

*Failure case:* The implementer runs S0 on a correct `main` and reads "not an ancestor" as "E4c is not merged".

*Fix:* Replace it with a check that works for a squash: `git log --oneline main | grep '(#434)'`, or `gh pr view 434 --json state,mergeCommit`, and a test that the E4c files exist on `main` (for example `git cat-file -e main:crates/roym_obligation/src/app/statement_part.rs`). Also tell the implementer that `af8d6967` will not exist on `main`, so the "Base" line of the plan needs the new base sha, written by S0.

*Status:* Fixed (uncommitted)

#### P4 — minor — The audit result is written into the review file, which is the reviewers' place

*Where:* D-E5-1 ("one table per change doc, kept in the E5 review file's first section"), S1, exit criterion 1 and 8.

*Problem:* [session-strategy.md](../../session-strategy.md), "The review file", makes the file the one place for review findings. Each round is a section with the kind, round, tool and date, and the file ends with open and fixed items. The plan puts the implementer's audit tables into the first section of the same file. That file already starts with this plan review round, so "first section" is wrong now. It also lets the implementer judge its own audit in the place that the reviewer must use for the code review, and nothing in the plan makes a second tool check the audit. The audit is E5's main product; the cross-tool rule of session-strategy section 1 and 6 applies to it as to any slice.

*Failure case:* The code reviewer opens the review file, finds 90 result lines written by the implementer in the first section, and has no way to see which lines were checked by anyone else.

*Fix:* Write the tables to their own file, `slice-e5-audit.md`, next to the plan (the implementer's record, one line of evidence per row). Keep `slice-e5-review.md` for findings. Add to the plan: the code review of E5 re-checks every row marked "met in part" or "later", plus at least 10 rows marked "met" that the reviewer picks, by opening their tests; and records the sample in a round section. Update criterion 1 and 8 and the "Evidence-based" row of 7.3.

*Status:* Fixed (uncommitted)

#### P5 — minor — D-E5-6 and D-E5-7 would put a change doc into a living doc, and the form is not the form of the section it follows

*Where:* D-E5-6, the `TERMINOLOGY.md` row ("a row in 'Which document owns what' (:151) for the obligations doc"); D-E5-7 ("the same three-column form").

*Problem:* (a) "Which document owns what" lists living docs only (THESIS, VISION, requirements, architecture, …). `grep "changes/"` over `TERMINOLOGY.md`, the architecture doc, the developer guide, the requirements spec and the integrated spec finds no link to a change doc. AGENTS.md says living docs "must not cite change docs or milestone/slice IDs; link ADRs only". A row for the obligations doc, a change doc that becomes archived, breaks that rule. (b) "Shop terms" (:162), after which the new section goes, is a bullet list (`- **Term (…):** …`), not a table. The only three-column table is "Component names (engineering)" (:29). (c) The plan says each meaning is "the obligations doc's definition (OB doc:37-58)". That is right as a source, but the new rows must not link it.

*Failure case:* The EEP terms section links `changes/roym-obligations/change.md`. A later cleanup moves the change docs and the living doc has dead links.

*Fix:* Drop the "Which document owns what" row. Write the EEP terms in the form of "Shop terms" (bullets with a bold term; one trap per bullet as "Not the …"), or in a new three-column table with a short note why. Say in D-E5-7 that the section links no change doc, as D-E5-6 already says for the other living docs. Before writing a term, grep `TERMINOLOGY.md` for an existing entry (it has "In-return terms", which mentions EEP, at :81) to avoid two definitions.

*Status:* Fixed (uncommitted)

#### P6 — minor — The plan's own stale-word grep finds text that the plan does not list, and cannot print "nothing"

*Where:* Section 2.2 point 3, section 7.2 (the last bullet), D-E5-2.

*Problem:* `grep -n 'is E3b\|comes with E\|until E4b' …/roym-obligations/change.md` today prints: line 19 (front matter, a `none:` line that D-E5-2 removes), :125 (**OB-4**: "The service test through `obligation` comes with E3."), :130 (OB-7), :134 (OB-11), :138 (OB-14), :147 (OB-22) and :1561 (a Deviation of E4a: "the event log that records it comes with E4c"). Of these, point 3 lists OB-7, OB-11, OB-14, OB-22 and OB-38. It misses OB-4 (:125). Line :1561 is not a Test cell, so the check cannot "print nothing in a Test cell". It is also out of date: E4c resolved it (backlog :1030, "`resolve-return` writes an `eep-conflict` entry"). Other slice words in the cells are history and are fine, but this grep is the only automatic check of 2.2-3.

*Failure case:* The implementer fixes the five rows of point 3, runs the grep, sees OB-4 and :1561, and has no rule for them. Or the implementer leaves them and writes "prints nothing" in the PR.

*Fix:* Add OB-4 (its "Files:" part already names the service tests, so the sentence "comes with E3" is deleted) and line :1561 ("recorded in `eep_log` since E4c as an `eep-conflict` entry") to point 3. Change the check to run on the Test column only: `awk -F'|' '/^\| OB-/ {print $1 $2 $4}' … | grep -n 'is E[0-9]\|comes with E\|until E[0-9]'`. Add a second grep over the Deviations section for "comes with E", "until E", "will be built" and "is built in E", and list what it finds.

*Status:* Fixed (uncommitted)

#### P7 — minor — The agreements doc fixes are right but incomplete, and two lines name the wrong test file

*Where:* D-E5-4.

*Problem:* (a) The `Answers` block (AG doc:375-382) is out of date by more than `demand`: it says `{ kind: "want", intent_id: string, version: u32 }  // Want-Bid: a bid; reserved, built in M08F`, but the code has `Want { intent_id, record_id }` ([deal.rs:216](../../../../crates/roym_core/src/deal.rs#L216)), and M08D already uses it. The plan adds one line for `demand` and leaves this one. (b) AG-4's cell: the plan says "the face-value and currency cases of `deal/tests/eep.rs`". That file has no currency case: its only "currency" is `currency: "INR"` in the `terms` helper. The currency rule for an EEP version is tested in [eep/tests.rs:223](../../../../crates/roym_core/src/eep/tests.rs#L223) (`an_unknown_currency_and_a_face_value_out_of_range_are_refused`). (c) AG-24 and AG-25 (AG doc:154-155) still say "no *published* offering" and "own published offerings"; OB-12 and OB-13 say "active offering", and the obligations doc has a Deviation for it. (d) AG-30's cell is fine; it needs only the closing "Substrate" test names, which it has.

*Failure case:* The agreements doc ends `done` with an `Answers` block that matches neither code nor `demand`, and an AG-4 cell that points at a test that does not exist.

*Fix:* Rewrite the `Answers` block to the three variants of `deal.rs:214-218`, and drop "reserved, built in M08F" from the `want` line (its Want-Bid end-to-end test is M08F; the variant exists). Name `eep/tests.rs` for the currency part of AG-4. Replace "published" by "active" in AG-24 and AG-25, with a link to OB-12 and OB-13. Add all three to the "Written when M08E closed out" block.

*Status:* Fixed (uncommitted)

#### P8 — minor — VX-16 is stronger than what is built, and no Deviation says so

*Where:* D-E5-3, section 2.2 (the list of known gaps).

*Problem:* VX-16 says "A holder redeems an EEP at no more than the issuer's signed list price at that moment." OB-19 builds a warning: the holder's Hub shows "above the listed price" and "never blocks: the holder may accept". The overview's own design text (VX doc:422) says "List price is a maximum. The holder redeems at no more than the list price". The obligations doc's Deviations (OB doc:1386-1623) have no row for this. D-E5-3 lists VX-15, VX-17, VX-18, VX-24, VX-45 and VX-46 but not VX-16. The audit will find it, but it is known now, like points 4 and 7.

*Failure case:* The audit marks VX-16 "met" because OB-19's tests pass. The overview keeps a criterion that the product does not enforce, with no Deviation.

*Fix:* Add VX-16 to section 2.2 as a point, and to the M08E block of the overview's Deviations: "VX-16 is met as a visible warning, not a block. The holder's node never accepts a quote that answers a demand on its own, and shows both values before the person signs (OB-19)." Mark it "met in part" in the audit with that sentence as the gap, and say in the PR text that the owner sees it.

*Status:* Fixed (uncommitted)

#### P9 — minor — T1 is in the wrong place, and the helpers are not visible from there

*Where:* Section 7.1, T1, Q3 (a), section 2.2 point 4.

*Problem:* T1 extends `every_giver_can_give_every_built_resource_kind` in `deal/tests.rs`. The EEP helpers (`commitment`, `terms`, `issue_terms`, `good_issue`, `return_terms`) are private functions of the child module `deal/tests/eep.rs`, and `commitment()` fixes `giver: QuoteAuthor` and the id `c1`. A parent module cannot call them without `pub(super)` on each, so "call them through the module" needs five visibility edits. `eep-return` also needs `return_terms()`, which the plan does not mention. The parent's own helpers (`sample_*_commitment`) take no EEP terms.

*Failure case:* The implementer starts T1 in `deal/tests.rs`, meets the visibility errors, and copies the helpers, which the plan forbids ("Look for an existing helper").

*Fix:* Put T1 in `deal/tests/eep.rs` as a new test, for example `either_party_can_give_each_eep_kind`: for each `giver` in `[QuoteAuthor, Counterparty]` build `issue_terms(good_issue())` and `commitment(CommitmentKind::EepReturn, ResourceKind::Eep, return_terms())`, set `c.giver = giver`, and `terms(c).validate().expect(…)`. About 12 lines, no visibility change. AG-2's cell then names that test next to `every_giver_can_give_every_built_resource_kind`. Keep comments free of "Test N" and "exit criterion" (`check-planning-refs.py` matches them).

*Status:* Fixed (uncommitted)

#### P10 — minor — The backlog table of section 6 is split by a blank line, and E5 adds rows below it

*Where:* D-E5-8.

*Problem:* [deferred-backlog.md:349](../../deferred-backlog.md#L349) is an empty line between the "Exchange showcase" row and the "No guest can read a service record's current mailbox" row (the blank line comes from July, `git blame`). Every row after it, including all E3 to E4c rows and the new E5 rows, is outside the table: GitHub shows them as lines of text with `|` marks, not as a table. D-E5-8 says "Kept: No-mailbox warning (:350)", and adds rows to this section. The E2b close fixed "a broken backlog table", so this kind of break is known.

*Failure case:* The E5 rows are written in the right place but render as plain text, and a reader of the backlog cannot find them in the table.

*Fix:* In D-E5-8, add one step: delete the blank line at :349 so the section is one table (check with a markdown preview, or `awk` that every line between the header and the next heading starts with `|`). Add the new rows below the last E4c row (:368).

*Status:* Fixed (uncommitted)

#### P11 — minor — Other docs still describe M08E as future work, and the plan sweeps only the four

*Where:* D-E5-9, section 9.

*Problem:* M08D's close-out also corrected docs outside its own list (`demo-stories` and `roym-obligations` named M08D as future work, M08D task.md section 9). E5 has no such sweep. `grep -rn M08E docs` outside the E5 folder shows:
- [roym-intents](../../changes/roym-intents/change.md) (`done`): :70 "EEPs as a resource beyond the yes-or-no flag … (M08E, M08H)", :243 "yes or no; the rest is M08E", :255 "The obligations change may add fields in M08E", :478 "EEPs do not exist until M08E" and :496 "An EEP commitment needs M08E". The owner decided in M08E (task.md section 6, question 2) that the flag keeps no data, so these lines are now wrong.
- [demo-stories](../../changes/demo-stories/change.md) (`done`): the table at :141-142 records "M08C added story 50" and "M08D added story 70". It has no row for the EEP stories 80 and 81.
- [task.md](task.md) itself: the table at :26 says `OB-1` to `OB-70`; the doc has OB-71.
- [M08F task.md](../M08F-discovery-and-matching/task.md):5 says the full plan is written "when M08E is near its end". D-E5-10 gives hand-offs to M08G and M08H only; M08F's outline has none, though E5 can tell it whether the EEP flag in `accepts` and `gives` stays data-free (task.md Q2) so that matching does not wait for a decision.

*Failure case:* A developer plans M08F, reads roym-intents ("the rest is M08E"), and looks for a data field on the EEP entry that M08E decided not to build.

*Fix:* Add a bullet to D-E5-9: run `grep -rn 'M08E' docs --include=*.md` (excluding `docs/archive`, `docs/ideas` and the M08E folder) and list each hit that is now false. Fix at least the four items above. Record the intents and demo-stories fixes in each doc's Deviations, as M08D did; both docs stay `done`.

*Status:* Fixed (uncommitted)

#### P12 — minor — Pass 1 is weaker than "prints nothing" suggests, and the claim about the Hub names was not run

*Where:* D-E5-1 pass 1 (script and the sentence after it).

*Problem:* I ran the script, and a stricter version. The script (a) checks a test name only if it has 15 or more characters; (b) accepts a name if any file defines it, not the file the row names; (c) checks a file only when the path starts with `crates/`, `apps/` or `xtask/`, so short forms like OB-6's `proof/tests/stored_time.rs` pass unchecked; (d) does not look at Hub names at all, but the text says "on this base every one exists" (true: I checked `renderEep`, `renderWallet`, `a quote with an eep-issue commitment`, `buildDealTerms with an EEP line`, but no script did). My stricter version (name must sit under a path of the same row, short paths listed) found no new fault: the short paths exist, and the five "name not under the named path" hits are false alarms (`transaction`, `split` and `demand` are word-like tokens, and `verify_quote` and `formed_as` are named in prose). So the result stands, but the written claim is stronger than the tool.

*Failure case:* A future row names a 10-character test (`reply_to`) that is later renamed; pass 1 stays silent.

*Fix:* In the plan, say what the script does not check (names under 15 characters, the file of a name, short paths, Hub strings), and add one more loop for the Hub: for every backtick string in a Test cell that is not a path or a Rust name, `grep -rF` it in `crates/roym_web/ui/src/**/*.test.ts`. Keep the strict variant as the rule for pass 3: "open the file the row names and find the test in it".

*Status:* Fixed (uncommitted)

#### P13 — minor — Small fact errors

*Where:* Section 2.2 point 16; D-E5-11; status text.

*Problem:* (a) Point 16 says the five `none` lines are OB doc:14-18. They are lines 15-19 (line 12 is `demo:`, 13 and 14 are the two stories). (b) D-E5-11 and the plan say "19 stories". The demo folder has 9 story files (`10`, `20`, `30`, `40`, `50`, `60`, `70`, `80`, `81`) with 19 `test()` cases in total. `mise run demo` reports 19 passed tests. (c) The "Dependencies" paragraph is right that the E4c status row says "Merged" while #434 is open (Q6). D-E5-9's status.md step should also write the merge sha of #434 into the E4c row after it merges.

*Failure case:* The implementer edits the wrong lines of the front matter, or reports "19 stories passed" and a reviewer counts 9.

*Fix:* Change the line numbers to :15-19, the wording to "19 demo tests in 9 story files", and add "set the E4c row to its merge sha" to D-E5-9.

*Status:* Fixed (uncommitted)

#### P14 — minor — The full verify runs before the last edits, and `done` is checked only after it

*Where:* Section 6, S7 and S8; section 7.2; exit criteria 4 and 6.

*Problem:* S3 says "Do not set `done` yet". S7 runs `mise run verify` (about 20 minutes). S8 then sets `status: done`, edits `task.md`, `status.md`, the roadmap, the overview and the outlines. Exit criterion 6 wants "the CI run of the PR tip is green" and the full gate "on a named machine". But the `done` rules of `check-change-docs` (the `living-docs-touched` and `demo` lists must be filled and exist) first run at S8, after the full gate; `verify` at S7 sees a `draft` obligations doc and checks nothing of them. This repeats E3b's and E2b's "only docs changed after verify" notes, but here the doc that makes `check-change-docs` strict changes last.

*Failure case:* `verify` passes at S7, S8 sets `done` with a wrong `living-docs-touched` path, and `check-change-docs` fails in CI at the PR tip, after the evidence in status.md was written.

*Fix:* Move the front-matter change (`status: done`, the two lists) to the end of S3 or into S7's start, and run `cargo xtask check-change-docs` after it. Leave only prose (task.md, status.md, roadmap, overview, outlines) for S8. Write the verify result into status.md with the sha it ran on, and say that S8 changed only documents and re-ran `check-change-docs` and `check-planning-refs`.

*Status:* Fixed (uncommitted)

## Plan review round 1 — re-check of the fixes — Claude Sonnet 5.5 (Claude Code), 2026-12-15

Checked: the changed [plan](slice-e5-implementation-plan.md) (978 lines, uncommitted) against each item, and against the code on the base `af8d6967`.

**Confirmed fixed (13):**
- **P2:** D-E5-6 now names the architecture doc's Payments part (:1118-1145), decision row 12 (:1797), the DLN part (:3158-3166) and OQ-9 (:3243). D-E5-3 ticks both overview close-out items (VX doc:797 and :799). Q4's owner answer records it.
- **P3:** S0 uses `git log --oneline main | grep '(#434)'` or `gh pr view`, and `git cat-file -e main:crates/roym_obligation/src/app/statement_part.rs`. I ran the `cat-file` form on `HEAD`: the file exists. S0 also updates the Base line.
- **P4:** the audit goes to `slice-e5-audit.md`. D-E5-1, S1, S9, 7.3 and exit criterion 1 name the reviewer's re-check (every partial or later row, plus at least 10 met rows).
- **P5:** the "Which document owns what" row is dropped. D-E5-7 uses the bullet form, forbids change-doc links, and asks for a grep for existing terms.
- **P6:** point 3 now lists OB-4 and the `:1561` Deviation. I ran the new `awk` check: it prints OB-4, OB-7, OB-11, OB-14 and OB-22 today, which are exactly the cells point 3 fixes. The second grep prints lines 19, 125, 1532 and 1561: 19, 125 and 1561 are fixed by the plan, and 1532 is a history note. (A gap in the regex is P15.)
- **P7:** the whole `Answers` block, AG-4's currency test (`eep/tests.rs:223`) and AG-24/AG-25 "active" are in D-E5-4 and in its Deviations block.
- **P8:** point 19 and the VX-16 bullet in D-E5-3, with "met in part" in the audit and the PR text.
- **P9:** T1 is `either_party_can_give_each_eep_kind` in `deal/tests/eep.rs`. The helpers it names (`commitment`, `terms`, `issue_terms`, `good_issue`, `return_terms`) exist there, and the file has 249 lines.
- **P10:** D-E5-8 deletes the blank line at :349 first and adds the rows below :368.
- **P11:** D-E5-9 has the `M08E` grep sweep and names roym-intents (:70, :243, :255, :478, :496), demo-stories (:141-142), the M08F outline and task.md `OB-70` to `OB-71`.
- **P12:** the limits of pass 1 are written down, and a Hub string check is added. (The tool it names is P15.)
- **P13:** OB doc:15-19, "19 demo tests in 9 story files", and the E4c merge sha in D-E5-9 are all in.
- **P14:** S7 sets `done` and runs `check-change-docs` before `demo` and `verify`; S8 changes prose only and re-runs the three checks.

**Reopened (1):**
- **P1:** the fix has all three parts the finding asked for (build `roym` artifacts, run the tests, state the docs-only skip), but the check that finds a skipped test does not work. D-E5-1 pass 2 says to save the `cargo nextest run` log and grep it for `skipping:`. Those two-node tests print that text with `eprintln!` and then pass. Nextest hides the output of a passing test unless asked ([nextest.toml](../../../../.config/nextest.toml) sets only `failure-output`), so the log never holds the word and the grep always finds nothing. The check would give a green result for the very case it is meant to catch.

**New (1):**
- **P15**, below.

#### P15 — minor — Two of the new checks name a tool or a pattern that does not work

*Where:* D-E5-1 (the Hub string loop), section 7.2 (the first stale-word check).

*Problem:* (a) The Hub loop uses `rg -F`. `ripgrep` is not in `mise.toml`, so a clean checkout has no `rg` (it works in this session only through a shell function of the Claude app). AGENTS.md says build tools go in `mise.toml`. `grep -rF` does the same job. (b) The `awk` check finds `is E[0-9]`, `comes with E` and `until E[0-9]`. OB-38's stale text is "E3 checks no node's offerings", which none of the three matches. Point 3 fixes OB-38 by hand, but the check cannot show that it was fixed.

*Failure case:* An implementer without `rg` sees "command not found" for the Hub loop, skips it, and records pass 1 as clean. OB-38 keeps its slice word and the exit check stays silent.

*Fix:* Use `grep -rnF -- '<string>' crates/roym_web/ui/src --include='*.test.ts'`. Add `E[0-9][a-c]* checks` to the pattern (or match `\bE[0-9][a-c]\? \(checks\|builds\|adds\)`), and run it once now to see that it prints the OB-38 row.

*Status:* Fixed (uncommitted) — uses `grep -rnF --include='*.test.ts' -- '<string>' crates/roym_web/ui/src` in D-E5-1, and adds `E[0-9][a-c]* \(checks\|builds\|adds\)` to section 7.2's `awk` check.

### How to close P1

In pass 2, run the tests with their output shown, for example `cargo nextest run --no-capture <filter>` or `--success-output final`, and grep that log for `skipping:`. Or, as a second check that needs no output, read the run time of each two-node test in the nextest summary: the real runs take tens to hundreds of seconds (status.md: 33 s to 376 s), and a skipped run takes about 0 s. Write both in D-E5-1 and in 7.3's row for E4a R1.

## Plan review round 1 — second re-check — Claude Sonnet 5.5 (Claude Code), 2026-12-15

**P1 confirmed fixed.** Pass 2 of D-E5-1 now runs `cargo nextest run --success-output final` (or `--no-capture`) and says why: nextest hides the output of a passing test. It makes two checks: grep the log for `skipping:`, and read each two-node test's run time (30+ s real, about 0 s skipped). S1 and section 7.3 say the same. `cargo nextest run --help` lists both flags.

**P15 confirmed fixed.** The Hub loop uses `grep -rnF --include='*.test.ts' -- '<string>' crates/roym_web/ui/src`, and no `rg` is left in the plan. The stale-word pattern now has `E[0-9][a-c]* \(checks\|builds\|adds\)`. I ran the `awk` check on the obligations doc: it prints OB-4, OB-7, OB-11, OB-14, OB-22 and OB-38, the six cells that point 3 fixes.

The plan header and the owner-answers section say "P1 to P15 are closed", which is now true.

**Round 1 result: 15 findings, 0 open.**

## Code review round 1 — Claude Opus 5.5 (Claude Code), 2026-12-15

Reviewed: `git diff origin/main...HEAD` of [PR #435](https://github.com/syneroym/syneroym/pull/435) (draft), branch `feat/m08e-e5-close-out`, tip `78011258`, base `main` at `09dd411c`. The code was written by Gemini 3.8 Flash.
Checkout: the main checkout `/Users/pari/gitSyneroym/syneroym`, not a git worktree (`git rev-parse --git-dir` and `--git-common-dir` are both `.git`). `git pull` says "Already up to date".
This is code review round 1, so there are no earlier code review items to re-check. The plan review items P1 to P15 were all fixed before this round; I checked only the ones that the diff could break (P3, P5, P6, P7, P9, P10, P11, P13; see below).

**Summary:** 0 blocker, 0 major, 5 minor (R1 to R5). **5 open.**

**CI.** `gh pr checks 435` at review time: `Check CLA Agreement` passes; `Lints, licenses & checks`, `Playwright E2E` and `Test 1/6` to `6/6` are still **pending** (run 49508873146). So exit criterion 6 ("the CI run of the PR tip is green") is not shown yet. The CI failure on `main` (run 49477110209, tip `09dd411c`) is the `e2e` job: 1 failed, 18 passed in the demo project. The failing test is `demo/50-roym-deal.spec.ts:329` (Alice's enquiry is not visible in Bob's thread within the 60 s `DELIVERY_WAIT_MS`). The E5 diff touches no story, no Hub code and no production code, so I treat it as an existing delivery timing problem, not an E5 problem. Nobody should mark the PR ready before its own Playwright job passes. No CI fix is on this branch (9 commits, none changes CI or an e2e file).

### What was checked and found correct

- **The diff is what the plan says, and no more.** Code files changed: three test additions only ([deal/tests/eep.rs](../../../../crates/roym_core/src/deal/tests/eep.rs), [evidence/tests.rs](../../../../crates/roym_obligation/src/app/evidence/tests.rs), [wallet.test.ts](../../../../crates/roym_web/ui/src/screens/wallet.test.ts)). No production file, WIT file, schema, wire method, `Cargo.toml` or `mise.toml` changes. So "both builds", wire changes and security have nothing to check; E5 adds no method, route or error. The only edit to existing test code is an import tidy in `evidence/tests.rs` (`demand::{self, tests as demand_tests}` replaces three inline `crate::app::demand::tests::…` paths), which follows the import rule.
- **The three new tests run and prove what their names say.** I ran them: `either_party_can_give_each_eep_kind` (1 passed), and `evidence_verify_*` in `syneroym-roym-obligation` (3 passed, including the new one). The evidence test reads the real branch: [evidence.rs:51](../../../../crates/roym_obligation/src/app/evidence.rs#L51) returns `saved-by-countersign` and [evidence.rs:110](../../../../crates/roym_obligation/src/app/evidence.rs#L110) returns `signed-with-compromised-key`; the test hits both with `effective_from = stored_at + 60` and `= stored_at`. The wallet test uses the real class `.wallet-eep-state` ([wallet.ts:107](../../../../crates/roym_web/ui/src/screens/wallet.ts#L107)). T1 sits in `deal/tests/eep.rs` as P9 asked, with no visibility change, about 12 lines.
- **Counts in status.md.** `syneroym-roym-core` 918 tests (917 skipped + 1 run) and `syneroym-roym-obligation` 127 (124 + 3) match what nextest prints. Hub 1,075 → 1,076 matches one new test. I did not run the whole suite (CI does); the nextest total of 6,416 and the Playwright counts are the implementer's local run at `02450f74`, and CI will show them again.
- **Pass 1 of D-E5-1.** I ran the plan's script on the tip: 71 `OB`, 56 `VX`, 52 `AG` rows, and it prints nothing. A stricter check (a test name must sit under a path of the same row) prints only the four false alarms that P12 already listed (`answer_by_secs`, `verify_quote`, `formed_as`, `viewed_via_mt`). Every file and test name in `slice-e5-audit.md` exists. The section 7.2 stale-word `awk` check prints nothing; the Deviations grep prints only the historical line about E3a's junk counter.
- **Living-doc text.** `check-planning-refs.py` is clean, and no added line of a living doc cites a slice, milestone or change doc. `cargo xtask check-change-docs`: 15 valid. New relative links in changed docs all resolve (the broken links that my link check found are in `roym-intents` lines I did not touch, and `traceability-matrix.md:59`, also not in the diff). The anchors that the backlog and the M08G outline use (`#expiry`, `#open-questions`, `#restore-from-an-old-backup`, `#found-at-the-m08e-close-out`, `#close-out`, `#no-answer`, `#per-issuer-limit-and-the-stated-total`) exist as headings.
- **Facts written into docs, checked against code.** The developer guide section matches [invocation.wit](../../../../crates/wit_interfaces/wit/invocation/invocation.wit) (`caller`, `delivery-info { mailbox, stored-at-secs }`, `service-id`) and [proxy.wit](../../../../crates/wit_interfaces/wit/proxy/proxy.wit) (`queue-options`, `queued-state`, `receiver-mailbox`, `enqueue-tracked`, `queued-status`), and the limits (16 proofs, 20,000 rows, 14 days) match architecture :645 and :754-755. The architecture and mailbox `-32089` text matches OB doc :1598. The integrated spec's `Obligation` row has `limit.*`, `obligation.outstanding`, `eeplog.*` and `obligation.statement-part`. TERMINOLOGY has exactly the 21 terms of D-E5-7, uses the bullet form, and links no change doc. The R8 selectors (`.quote-limit-set-button`, `.quote-limit-over`, `.wallet-stated-total-line`, `.statement-eep-end`, `.shop-demand-open`, `.wallet-demand-answer`, `.wallet-demand-sent`, `.quote-price-check`) all exist in stories 80 and 81.
- **Plan items done.** OB-43 and OB-60 fixed; OB-4, OB-7, OB-11, OB-14, OB-22, OB-38 slice words gone; the `:1561` Deviation fixed; `evidence.verify` is in the Methods table; Tasks E5 ticked; obligations doc `status: done`, `living-docs-touched` +`TERMINOLOGY.md`, `demo:` has the two stories and no `none` lines; "Found at the M08E close-out" has OB-45, OB-49 and OB-68. VX-22 fixed, M08E task box ticked, VX Deviations block has VX-16 ("met as a visible warning, not a block"), VX-15, VX-17, VX-18, VX-24, VX-45 and VX-46. Agreements: `Answers` has the three variants, AG-2/AG-4/AG-6 name EEP tests, AG-24/AG-25 say "active", the card count sentence and the reason-code row are in, and `demo:` names story 80. Mailbox doc: E3a note moved, retry-later bullet added. roym-intents and demo-stories get their Deviations; M08F/M08G/M08H outlines get "From M08E" lines; roadmap, overview progress line and task.md section 9 are written.
- **Backlog.** Section 6 is one continuous table (P10: I checked that every line from the header to the next heading starts with `|`). All rows of D-E5-8 are in, and rows :667 and :668 point at the new rule. The CLA line is in the PR text, verbatim and checked. The PR text says VX-16 is met in part (P8). No `TODO`/`FIXME` is added.
- **Sample of the audit (D-E5-1, "at least 10 met rows by opening their tests").** I opened the test bodies of OB-19 (`price_check_covers_models_variants_currency_and_commitments`: within, above, partial redemption), OB-37, OB-44 (exponents 0, 2, 3, both minimum rules), OB-47, OB-54, OB-57, OB-59 (daily cap, bucket edge), OB-62, OB-64 (500 then 20), OB-65 (10,000 callers, slot cap, new caller accepted), plus the Hub test for OB-26 and the three new tests (OB-11, OB-49, AG-2). Eleven rows hold except OB-37 (R1). I also re-read every "met in part" and "later" row: OB-11, OB-45, OB-49, OB-68, VX-15, VX-16, VX-17, VX-24, AG-2, AG-26. The gaps they name are real: the Hub has no text "signed with a key revoked as compromised" at all (`en.ftl` has only `eep-revocation-revoked`, which [wallet.ts:67-72](../../../../crates/roym_web/ui/src/screens/wallet.ts#L67) shows for EEP versions only), and OB-45's Test cell names a service test and a Hub test where the row says "Two-node".

### The extra points of the prompt

The focus is "none". Most of the time went to whether "met" rows are true (the sample above), to the closing text of `[APP-ESC]` across the living docs (R3), and to whether the runbook steps give the numbers a person would really see (R4).

### Findings

#### R1 — minor — The audit marks OB-37 "met" and names a currency test that does not exist

*Where:* [slice-e5-audit.md:65](slice-e5-audit.md#L65) (OB-37 line); OB doc OB-37 (`change.md:165`).

*Problem:* The audit says `crates/roym_core/src/deal/tests/eep.rs` "covers integer bounds, currency match, declared-value match, life bounds, and forbidden fields". That file has no currency case: `grep -n -i currency` finds only `currency: "INR"` in the `terms` helper (line 43). It cannot have one, because the `eep` field of a commitment has no currency ([deal.rs:414-432](../../../../crates/roym_core/src/deal.rs#L414) reads face value, life and `transferable` only). The rule "the EEP currency differs from `terms.currency`" is checked later, on the signed version against the commitment ([eep.rs:421](../../../../crates/roym_core/src/eep.rs#L421), `CurrencyMismatch`), and that is tested in [eep/tests.rs:316](../../../../crates/roym_core/src/eep/tests.rs#L316) and by the OB-14 tests. P7(b) already found the same false claim for AG-4's cell, and the plan's D-E5-4 fixed AG-4; the audit repeated it for OB-37. The OB-37 Test cell itself does not claim a currency case, so the cell is fine, but its row text still says "Every node refuses an `eep` commitment whose … EEP currency differs from `terms.currency`".

*Failure case:* A reader trusts the audit line, looks for the currency test in `deal/tests/eep.rs`, and finds none. The audit is E5's main product, and "met" must mean every rule of the row is checked.

*Fix:* In the audit, write for OB-37: "met in part: face value, declared value, life and forbidden fields are tested in `deal/tests/eep.rs`; the currency clause is checked on the signed version (`eep.rs:421`, tested in `eep/tests.rs:316` and by OB-14), because a commitment's `eep` field carries no currency". Then either add one sentence of that to OB-37's Test cell, or word the row so that it names the version check. If it stays "met in part", add it to "Found at the M08E close-out" (no new backlog row is needed: the clause is tested elsewhere).

*Status:* Fixed (4e23bc24)

#### R2 — minor — OB-38's backlog link points at the wrong row

*Where:* OB doc [change.md:166](../../changes/roym-obligations/change.md#L166) (OB-38 Test cell).

*Problem:* The cell links `deferred-backlog.md#L351`. That was the row "The receiving node never checks the issuer's offering rule" when the plan was written. S6 deleted the blank line at :349 (P10), so the row is now at :350, and :351 is "How a holder learns the issuer's new obligation address after a restore". The plan's own check (section 7.2, "every link … the right line on the merged base") should have caught it.

*Failure case:* A reader follows the link from OB-38 and lands on an unrelated row.

*Fix:* Change `#L351` to `#L350`, or link the row by its title.

*Status:* Fixed (4e23bc24)

#### R3 — minor — The `[APP-ESC]` change leaves "system coins and mutual credit" as future work in two other places

*Where:* [system-requirements-spec.md:700](../../../system-requirements-spec.md#L700) and [:730](../../../system-requirements-spec.md#L730); [TERMINOLOGY.md:147](../../../TERMINOLOGY.md#L147).

*Problem:* Q4 (a) and P2 said the requirements spec and the architecture doc must say the same thing, and AGENTS.md's Living-Docs Close-out asks "is any statement now false". The diff fixes `[APP-ESC]` (:1491-1501), the architecture doc's Payments part, decision row 12, the DLN part and OQ-9. But:
- :700 still says "Envisioned. Not built yet. … in-app escrow custody, system coins, and mutual credit rails." and :730 says "… decentralized escrow, system coins, and mutual credit networks." Both are in the payment requirements and now contradict `[APP-ESC]` ("Earnest effort promises replace a native ledger coin and bilateral IOU mutual credit. Syneroym has no blockchain token").
- `TERMINOLOGY.md:147` still gives the allowed phrase "Syneroym Coin is 'not a cryptocurrency or blockchain-based token'", for a coin that the architecture doc now says is not planned.

*Failure case:* A reader of the payments requirement is told that system coins and mutual credit rails are Envisioned; a reader of `[APP-ESC]` is told they are replaced and not planned.

*Fix:* In :700 and :730 delete "system coins, and mutual credit rails/networks" (or say "earnest effort promises are built; see `[APP-ESC]`"). In `TERMINOLOGY.md:147` drop the Syneroym Coin clause (keep "no blockchains or cryptocurrency"). Run `grep -n -i 'coin\|mutual credit' docs/*.md` once more over the living docs and fix what is left. Note it in the obligations doc's `living-docs-touched` (the spec and TERMINOLOGY are already listed).

*Status:* Fixed (59b0067d)

#### R4 — minor — Runbook R8 chains story 80 and story 81 into one run, but its numbers only hold for story 81 from a clean start

*Where:* [docs/demo/demo.md:1492-1506](../../../demo/demo.md#L1492), steps 2 and 3.

*Problem:* Step 2 (story 80) has Alice issue a ₹200 promise that Bob holds. Step 3 (story 81) then says "On a second quote issuing ₹300 from Alice … **Expect:** … Alice's **Wallet** shows `₹300` under `.wallet-stated-total-line`, and Bob's **Statement** shows `₹300`". A person who follows R8 in order has ₹200 + ₹300 live, and the stated total and the statement sum live EEPs per currency (OB-27, OB-35). They will see ₹500, and the limit projection `.quote-limit-projected` will also read ₹500, not ₹300. Story 81 shows ₹300 because it starts from fresh accounts. R8 is marked "Rehearse" so nobody has run it live yet; this is the kind of mistake a rehearsal would find, but it should not be written down wrong.

*Failure case:* A presenter follows R8 in a live talk, sees ₹500, and thinks the stated total is broken.

*Fix:* Either say in step 3 "from fresh accounts (as story 81 does), or add the ₹200 of step 2: the totals read ₹500", or write the Expect lines with the sum. Say once at the top of R8 that steps 1 to 2 and 5 are story 80 and steps 3 to 4 are story 81, and that each story starts from new accounts.

*Status:* Fixed (483a889d)

#### R5 — minor — The audit has no counts, and two fixed rows still read "met in part"

*Where:* [slice-e5-audit.md:39](slice-e5-audit.md#L39) (OB-11), [:126](slice-e5-audit.md#L126) (AG-2); PR #435 text; task.md section 9.

*Problem:* Step S9 asks the PR text for "the counts (met, met in part, later)". The PR text and task.md section 9 give no counts, and the audit file has none. The audit lines for OB-11 and AG-2 say "met in part … (fixed in S2)", so a reader cannot tell if they are open. After S2 they are met (the new tests exist and pass), and neither is in "Found at the M08E close-out". By my count of the file: OB 71 rows = 68 met (OB-11 after S2) + 3 met in part (OB-45, OB-49, OB-68) (+ OB-37 if R1 is accepted); VX 16 rows = 12 met + 4 met in part (VX-15, VX-16, VX-17, VX-24); AG 7 rows = 6 met (AG-2 after S2) + 1 later (AG-26).

*Failure case:* The owner asks "how many rows are not fully met?", and the PR gives no answer; a later review double-counts OB-11 and AG-2.

*Fix:* Set the OB-11 and AG-2 results to "met (gap fixed in S2 by `<test name>`)", add a "Counts" line at the top of the audit, and copy it into the PR text and task.md section 9.

*Status:* Fixed (4e23bc24)
