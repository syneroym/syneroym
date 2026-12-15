# M08E slice E5 — Close-out: implementation plan

*Reader: the developer (or AI) who carries out slice E5, the tool that reviews
this plan, and the project owner, who answers the questions in section 2.1. You
do not have the planning conversation. This plan is meant to stand alone.*

**Status: plan written 2026-12-15. Owner answers to section 2.1 are
recorded (2026-12-15). Plan review round 1 findings P1 to P15 are closed.**

**Base.** Every link was checked on `feat/m08e-e4c-limits-statement` at
`af8d6967` ("docs(planning): close M08E slice E4c"). That is E4c's tip, not
`main`: `main` is at `c4234d0e` (E4b part 2, [PR
#433](https://github.com/syneroym/syneroym/pull/433)), and E4c's 22 commits
([PR #434](https://github.com/syneroym/syneroym/pull/434)) are not on `main`
yet. The owner asked for this plan on the E4c branch, in parallel with E4c's
close. Step S0 runs every check again on `main` after #434 merges (section
6). Code links are relative to this folder. "OB doc:N" means line N of [the
obligations change doc](../../changes/roym-obligations/change.md), "VX doc:N"
line N of [the value exchange change doc](../../changes/roym-value-exchange/change.md),
"AG doc:N" line N of [the agreements change doc](../../changes/roym-agreements/change.md)
and "MB doc:N" line N of [the service mailbox change doc](../../changes/service-mailbox/change.md),
all on this base.

**Dependencies.** [task.md](task.md), section 4: E5 needs E4c, and through
it every earlier slice. [status.md](status.md) says "Merged" for E0 to E4c.
For E4c that is ahead of the facts: PR #434 is not merged on the base above.
The owner merges it before E5 starts (question Q6). The audit of section 5
must run on the merged code, because a late E4c fix can rename a test.

**Change docs.** The prompt named four: roym-obligations, roym-value-exchange,
roym-agreements and service-mailbox. task.md says "all four" for E5
(task.md:209). No other change doc is involved. Each fact below is written in
the doc that owns the criterion or the design it is about (question Q1).

**Size and PR.** task.md sizes E5 as S. It is one PR, mostly documents, plus
at most a few small test additions (question Q3). The prompt names PR 435; I
could not check it on GitHub from this machine (the `gh` call failed on TLS),
so S0 confirms the number.

**Branch.** The prompt's branch is `feat/m08e-e4c-limits-statement`, the E4c
branch, and the owner asked to stay on it. Question Q6 asks how E5 reaches
`main` after #434.

**Extra points.** The prompt's field for extra points was "none".

## 0. Read first, and the rules

- `AGENTS.md`, all of it. The rules this slice touches most:
  - "Writing for readers": every living doc text E5 writes is for its named
    reader, in short sentences, with exact names, codes and limits.
  - "Mandatory Living-Docs Close-out", "Mandatory Demo Close-out" and
    "Mandatory Deferred-Backlog Update". E5 is where M08E does all three for
    the whole sub-milestone.
  - "Do not rewrite an ADR to change its language." E5 changes no ADR.
  - "Mandatory Pre-Completion Verification": `mise run verify` with every
    gate, in the background, even for a change that is mostly documents
    (E0 review P3: a docs slice that changed `Cargo.lock` still needed it).
  - Comments in code never cite slices or reviews. E5 adds no production
    code; a test it adds follows the same rule.
- [session-strategy.md](../../session-strategy.md), section 4D (the close-out
  session) and section 6 ("Evidence-based", "Serialize shared-file edits").
- [task.md](task.md): the E5 bullet (task.md:202-209), section 1 (sizes),
  section 5 (criteria a later sub-milestone finishes), section 7 (backlog
  rows) and section 8 (not in M08E).
- The obligations doc: the criteria (OB doc:106-207), Tasks (OB
  doc:1371-1384), Deviations (OB doc:1386-1623) and Close-out (OB
  doc:1625-1637).
- The value exchange doc: VX-13 to VX-24 and VX-50 (VX doc:169-181), VX-45,
  VX-46 and VX-49 (VX doc:210, :211, :215), Tasks (VX doc:729-745),
  Deviations (VX doc:747-791), Close-out (VX doc:793-804).
- The agreements doc: AG-2, AG-4, AG-6, AG-24 to AG-26 and AG-30 (AG
  doc:116-161), `Answers` (AG doc:375-382), reason codes (AG doc:632-655),
  card types (AG doc:1017-1029), the M08E Deviation blocks (AG
  doc:1566-1577).
- The service mailbox doc: "Changed after this change was done" and
  Close-out (MB doc:416-435).
- [M08D task.md, section 9](../M08D-intents-and-shop/task.md) and the [D5
  plan's D-D5-15](../M08D-intents-and-shop/slice-d5-implementation-plan.md):
  the last sub-milestone close-out. E5 follows its form.
- [slice-e4c-implementation-plan.md](slice-e4c-implementation-plan.md): this
  plan copies its layout.
- Every review in this folder. Section 7.3 lists what this plan takes from
  them.

### Terms used in this plan

- **EEP** (earnest effort promise): a signed promise by its **issuer** to
  make an earnest effort to accept it against the issuer's own offerings, at
  a face value. The person who holds it is the **holder**. Each change is a
  new signed **version**.
- **Criterion row**: one `OB-*`, `VX-*` or `AG-*` row of a change doc. It has
  a "Test" cell that names the files and test functions that prove it.
- **Audit**: E5's check of every criterion row that M08E owns: does each
  named file and test exist, does it run, and does it prove what the row
  says.
- **Met / met in part / later**: the three results of the audit for one row.
  "In part" names what is missing. "Later" names the sub-milestone (task.md
  section 5).
- **Living docs**: the requirements spec, the architecture doc, the developer
  guide, the integrated experience spec, the traceability matrix,
  TERMINOLOGY.md, the demo runbook and AGENTS.md (see
  [docs/README.md](../../../README.md)).
- **`done` doc**: a change doc whose front matter says `status: done`.
  `cargo xtask check-change-docs` then needs `living-docs-touched` and `demo`
  to be filled ([change_docs.rs:116](../../../../xtask/src/change_docs.rs#L116)).
- **Retry later** (`-32089`): the JSON-RPC code a receiving service answers
  when a retry can fix the refusal and it made no lasting change
  ([proxy.rs:165](../../../../crates/rpc/src/proxy.rs#L165)).

## 1. What E5 does, in one paragraph

E5 closes M08E. It checks every criterion row that M08E owns against the
code and the tests it names, fixes the rows whose text or test names are
wrong, and records what is met only in part. It sets the obligations doc to
`done`, ticks the M08E task of the overview, and writes a short M08E block in
each change doc whose design M08E changed. It brings the living docs up to
date where earlier slices left a gap: EEP terms in TERMINOLOGY.md, the
`[APP-ESC]` requirement and its architecture sections, the traceability rows,
the `obligation` row of the Roym records table, the retry-later rule of the
router and the mailbox, the guest functions M08E added, and a demo runbook
section. It adds the backlog rows the obligations doc's close-out lists. It
confirms that demo stories 80 and 81 run in `mise run demo`, sweeps remaining
M08E future references, and marks M08E done in task.md, status.md, the
roadmap and the M08 overview.

## How this is shown to an end user

An end user sees nothing new from E5. It changes documents and, at most,
adds a few tests.

How a developer can see it work:

- `mise run demo`: stories 80 (`80-roym-eeps.spec.ts`) and 81
  (`81-roym-eep-demand.spec.ts`) pass with the other stories.
- `cargo xtask check-change-docs`: passes with the obligations doc at
  `status: done`.
- The audit script of D-E5-1 prints no missing file and no missing test name
  for `OB`, `VX` and `AG`.

## 2. Points for the owner

### 2.1 Questions

#### Q1. Where E5 writes the facts that another doc's design owns

M08E changed four designs that another doc owns. The obligations doc already
lists each in its Deviations, written while it was designed:

- The agreements doc: the reason-code table gains 16 EEP codes (OB
  doc:1437), the card table grows to eleven (OB doc:1406), `Answers` gains
  `demand` (OB doc:1404). The cancel rule and the `commitment-failure` signer
  are already in the agreements doc (AG doc:1568-1570).
- The value exchange doc: VX-15 holds only for an issuer with a mailbox,
  VX-17 only under option A, VX-18's split is signed by the issuer's node
  with no person action (OB doc:1393, :1411, :1443).
- The service mailbox doc: the retry-later rule changes the router's call
  fence and the mailbox pull (OB doc:1601).

The prompt's rule: each criterion, decision and deviation is written in the
doc that owns the criterion or design, and only there.

- **(a)** Add one short block to each owning doc ("Written when M08E closed
  out", agreements and overview; one bullet under "Changed after this change
  was done", mailbox). Each row says what changed and links the section of
  the obligations doc that has the reason. Fix the agreements design text in
  place where it now lies (the `Answers` block, the card count sentence, the
  reason-code table), as M08D's close-out did for four agreements lines. Do
  not delete the obligations doc's rows: they are the record of how its
  design differed when it was written.
- **(b)** As (a), and also delete the obligations doc's rows about other
  docs, so each fact is in one place only.
- **(c)** Leave the owning docs as they are; the obligations doc's rows are
  enough.

**Recommendation: (a).** It meets the rule for the owning docs, which a
reader of the agreements or mailbox doc opens first. (b) rewrites a design
record after the fact, and many Deviation rows also explain the obligations
design itself, so they cannot move cleanly. (c) leaves the agreements doc
saying "ten card types" and `Answers` with two kinds, which is false.

**Owner answer: (a), 2026-12-15.** Also rewrite the whole `Answers` block of
the agreements doc, and add the VX-16 line to the overview's block.

#### Q2. The obligations doc becomes `done`, and M08H extends it later

task.md says E5 sets the obligations doc to `done` (task.md:204). M08H's
first slice H0 "extends the obligations module change doc" ([M08H
task.md](../M08H-eep-transfer/task.md), H0).

- **(a)** `done` now. When H0 starts, it sets the status to `in-progress` and
  adds its own sections; M08H's close-out sets `done` again. The checker
  allows that order.
- **(b)** Keep `draft` until M08H closes.

**Recommendation: (a).** The doc describes what M08E built, and `done` makes
the checker hold its living-docs and demo lists now. (b) would leave the
M08E close-out with no checked end for months.

**Owner answer: (a), 2026-12-15.**

#### Q3. What E5 does with a test that proves less than its row says

The audit will find some. Two are known now (section 2.2, points 4 and 7):
AG-2's unit test has no EEP kind, and OB-68's two-node test covers the issuer
that comes back but not the one that never does.

- **(a)** Add a test in E5 when it is small: at most about 40 lines, in an
  existing test file, with no production change, at unit or service level.
  Record every larger gap in a list "Found at the M08E close-out" in the doc
  that owns the row, and add one backlog row that points at the list.
- **(b)** Write no test. Record every gap.
- **(c)** Write every missing test, including two-node ones.

**Recommendation: (a).** It closes the cheap gaps (AG-2 is about 10 lines)
and keeps E5 an S slice. M08D's close-out used (b), and its backlog row of
test gaps is still open; small fixes should not wait. (c) can make E5 an L
slice of two-node tests, whose own rows already have unit proof.

**Owner answer: (a), 2026-12-15.** T1 goes in `deal/tests/eep.rs`.

#### Q4. The `[APP-ESC]` requirement and its traceability row

The requirements spec still promises "a native ledger token and a bilateral
IOU mutual credit system" ([system-requirements-spec.md:1499-1503](../../../system-requirements-spec.md#L1499)).
The backlog row says EEPs replace them and there is no native token
([deferred-backlog.md:347](../../deferred-backlog.md#L347)). The overview's
close-out asks to "replace the native ledger token in `[APP-ESC]` with EEPs"
(VX doc:797), at the end of all of M08. The traceability row says Target TBD,
Status "Envisioned", while EEPs are built
([traceability-matrix.md:72](../../traceability-matrix.md#L72)).

- **(a)** Do it now. The `[APP-ESC]` heading becomes "Escrow and Earnest
  Effort Promises". The "System Coins and Mutual Credit" block says that EEPs
  replace a native token and mutual credit, and that Syneroym has no
  blockchain token. The traceability row gets Target M08E and Status
  "Implemented", with escrow and dispute holds named as Envisioned in its
  description, as `[PRD-TRU]` does for its envisioned part. The requirement
  id stays `[APP-ESC]`.
- **(b)** Leave the heading and the status until the M08 close-out; only add
  the M08E evidence.

**Recommendation: (a).** The text is false today, and M08E is the
sub-milestone that built the replacement. The overview's close-out item is
then done early, and E5 ticks it there.

**Owner answer: (a), 2026-12-15.** The architecture doc's coin and mutual
credit text changes in the same change.

#### Q5. A demo runbook section for EEPs

The demo runbook ([docs/demo/demo.md](../../../demo/demo.md)) has Roym
sections R0 to R7 and no EEP section. M08D updated the runbook for its shop
story. The obligations doc lists the runbook as touched only because E3a
changed "seven services" to "eight".

- **(a)** Add "R8 Earnest effort promises", after R7: the steps of stories 80
  and 81 by hand (Alice issues part of a price as a promise, both wallets show
  it, Bob redeems it in the conversation, then sends a demand from Alice's
  offering page and Alice answers with a quote), each with an **Expect:**
  line, marked "Rehearse" until someone runs it live.
- **(b)** No runbook section; add a backlog row.

**Recommendation: (a).** The runbook is what a person uses in a live talk.
The stories exist, so the steps are known; the section is about 40 lines.

**Owner answer: (a), 2026-12-15.** R8 also shows the E4c steps of story 81
(limit notice, stated total, statement). The whole section stays "Rehearse".

#### Q6. How E5 reaches `main`

The prompt's branch is E4c's branch, and PR #434 is still open.

- **(a)** Merge #434 first. Then start E5 from `main` on a new branch,
  `docs/m08e-e5-close-out`, carry this plan file over, and open the E5 PR
  (the prompt names 435).
- **(b)** Push E5's commits onto #434 and merge both together.

**Recommendation: (a).** The audit must read E4c's final code (Dependencies
above). One PR per slice is the M08E rule (task.md section 3), and (b) would
mix a code review of E4c with a docs review of E5.

**Owner answer: (a), 2026-12-15.** S0's check changes because of squash
merges.

### Owner answers

Recorded 2026-12-15. The owner accepted the reviewer's view of every question in [the plan review](slice-e5-review.md) (round 1), which agrees with each recommendation above. The conditions are part of the answer:

- **Q1: (a).** Also rewrite the whole `Answers` block of the agreements doc (P7), and add the VX-16 line to the overview's block (P8).
- **Q2: (a).**
- **Q3: (a).** T1 goes in `deal/tests/eep.rs` (P9).
- **Q4: (a).** The architecture doc's coin and mutual credit text changes in the same change (P2).
- **Q5: (a).** R8 also shows the E4c steps of story 81 (limit notice, stated total, statement). The whole section stays "Rehearse".
- **Q6: (a).** S0's check changes because of squash merges (P3).

Plan review round 1 findings P1 to P15 are closed.

### 2.2 Points found while reading

Each point says what is wrong, where, and what E5 does. The audit (D-E5-1)
may find more.

1. **OB-43 names a test that does not exist.** OB doc:175 names
   `deliver_drops_a_record_with_no_held_chain`. The test is
   `deliver_drops_a_record_with_no_held_chain_without_reading_an_anchor`
   ([wire/tests.rs:397](../../../../crates/roym_obligation/src/app/wire/tests.rs#L397)).
   E5 corrects the name.
2. **OB-60 describes a state that no longer exists.** OB doc:193 names
   `demand_split_and_holdings_answer_not_built`, which E4b removed when it
   built the three methods. The row stays (ids are never removed). E5
   rewrites its Test cell: "Met in E3a, then replaced: E4b built all three
   methods (OB-17, OB-25, OB-33), and the `not-built` answer and its test
   are gone."
3. **Test cells and Deviation lines that still point at a later slice.**
   OB-4 ("The service test through `obligation` comes with E3", OB doc:125;
   its "Files:" part already names the service tests, so delete the sentence),
   OB-7 ("the Hub sentence is E3b", OB doc:130), OB-11 ("the Hub word is E3b",
   :134), OB-14 and OB-22 ("is E3b:", :138, :147), OB-38 ("E3 checks no
   node's offerings", :170), and the E4a Deviation line at :1561 ("the event
   log that records it comes with E4c"). E5 fixes them: OB-4 drops the stale
   sentence; OB-7 and OB-11 name
   [templates.test.ts](../../../../crates/roym_web/ui/src/cards/templates/templates.test.ts)
   (`renderEep`) and [wallet.test.ts](../../../../crates/roym_web/ui/src/screens/wallet.test.ts)
   (`renderWallet`, after the audit confirms which case shows `expired`);
   OB-14 and OB-22 drop the slice word; OB-38 says "No node checks the
   issuer's offerings" and links the backlog row
   ([deferred-backlog.md:351](../../deferred-backlog.md#L351)); :1561 says
   "recorded in `eep_log` since E4c as an `eep-conflict` entry".
4. **AG-2, AG-4 and AG-6 name no EEP test.** Each cell ends "Built in M08E
   for EEP kinds" (AG doc:116, :119, :122).
   [`every_giver_can_give_every_built_resource_kind`](../../../../crates/roym_core/src/deal/tests.rs#L118)
   loops over the three M08C kinds only, and
   [deal/tests/eep.rs](../../../../crates/roym_core/src/deal/tests/eep.rs)
   uses one giver (`QuoteAuthor`, :23). The two-node tests cover both givers
   of an `eep-issue`
   ([roym_eep_issue_e2e.rs:145, :206](../../../../crates/substrate/tests/roym_eep_issue_e2e.rs#L145)).
   AG-6's EEP tables are tested
   ([transition/tests.rs:513, :564](../../../../crates/roym_core/src/deal/transition/tests.rs#L513)).
   Under Q3 (a), E5 adds `either_party_can_give_each_eep_kind` in
   `deal/tests/eep.rs` (T1) and names the tests in all three cells.
5. **VX-22's cell is out of date.** "No Roym service passes a revocation
   source until `obligation`" (VX doc:178). `obligation` exists and passes
   one. E5 rewrites it: "Only `obligation` passes a revocation source (OB-4,
   OB-28, OB-49)".
6. **The OB doc's Methods table has no `evidence.verify`.** The method is in
   the code ([api.rs](../../../../crates/roym_obligation/src/api.rs)) and in
   the E4b Deviation "`evidence.verify` is routed" (OB doc:1583), but not in
   the table (OB doc:1073-1097). E5 adds a row after `demand.send`.
7. **OB-68's two-node test covers one of its two cases.** The row asks for
   an issuer that comes back before `answer_by_secs` and one that does not
   (OB doc:204).
   [`a_demand_waits_for_an_offline_issuer_and_arrives_when_it_returns`](../../../../crates/substrate/tests/roym_eep_demand_e2e.rs#L147)
   covers the first. The "could not reach the issuer" level of the second is
   a unit test only. A two-node test of 7 days is not possible in a test run.
   Under Q3 (a), E5 records it under "Found at the M08E close-out" with that
   reason.
8. **TERMINOLOGY.md has no EEP term.** The E4c plan links it for EEP terms
   ([slice-e4c-implementation-plan.md:83](slice-e4c-implementation-plan.md#L83)), and both the overview's and the obligations doc's
   close-outs ask for the terms. A search for "earnest" finds nothing
   ([TERMINOLOGY.md](../../../TERMINOLOGY.md)). E5 adds an "EEP terms"
   section (D-E5-7).
9. **The Roym records table lacks E4c's methods.** The `Obligation` row
   ([roym-integrated-experience-spec.md:102](../../../roym-integrated-experience-spec.md#L102))
   lists methods up to E4b; it has no `limit.*`, `obligation.outstanding`,
   `eeplog.*` or `obligation.statement-part`.
10. **The `[APP-ESC]` text misses E4a and E4c.** The EEP bullet
    ([system-requirements-spec.md:1494](../../../system-requirements-spec.md#L1494))
    has no set-off, partial redemption, per-issuer limit, stated total, or
    EEP section of the statement. Q4 covers the rest of `[APP-ESC]`.
11. **Three traceability rows lack M08E evidence.** `[APP-ESC]` (Q4);
    `[PLT-ASY]`/`[TOP-ROB]` ([traceability-matrix.md:56](../../traceability-matrix.md#L56))
    has no signed `stored` receipt or tracked call; `[TOP-DSC]`
    ([:26](../../traceability-matrix.md#L26)) has no revocation time and
    reason.
12. **The retry-later rule is in the code and in no living doc.** A
    receiver's `-32089` makes the call fence keep no record
    ([call_dedup.rs:125](../../../../crates/router/src/call_dedup.rs#L125)),
    the outbox retry
    ([proxy_outbox.rs:132](../../../../crates/router/src/proxy_outbox.rs#L132)),
    and the mailbox puller leave the message unacknowledged
    ([mailbox_pull/message.rs:239](../../../../crates/router/src/mailbox_pull/message.rs#L239)).
    A WASM guest's error keeps this code only when it is `-32089`
    ([proxy.rs:175](../../../../crates/rpc/src/proxy.rs#L175)). The
    architecture doc describes the fence
    ([system-architecture.md:2906](../../../system-architecture.md#L2906))
    and the puller (:2127) without it. The mailbox doc does not have it.
13. **The developer guide has no section on the guest functions M08E
    added.** It names `syneroym:signing`'s `revocations` and
    `deposit-proofs` ([developer-guide.md:1706](../../../developer-guide.md#L1706)),
    but not `syneroym:proxy/queued` (`enqueue-tracked`, `queued-status`),
    `syneroym:invocation`'s `delivery` and `service-id`, or the `-32089`
    answer ([invocation.wit:42, :48](../../../../crates/wit_interfaces/wit/invocation/invocation.wit#L42),
    [proxy.wit:225](../../../../crates/wit_interfaces/wit/proxy/proxy.wit#L225)).
    The architecture doc has tracked calls (:645). E5 adds a short guest
    author's section beside "Calling Another Service from a WASM Component"
    (developer-guide.md:574).
14. **The mailbox doc's E3a note is under the wrong heading.** "Added by
    M08E, slice E3a" sits under Close-out (MB doc:433-435), not under
    "Changed after this change was done" (MB doc:416). E5 moves it, without
    the slice name in the heading, and adds the retry-later bullet (Q1).
15. **Backlog rows the obligations doc's close-out asks for** (OB doc:1637).
    Present: the no-mailbox warning on the issuer's wallet and before an
    `eep-issue` ([deferred-backlog.md:350](../../deferred-backlog.md#L350)),
    the Hub key revoke screen (:218). Missing: pruning expired EEPs (OB
    doc:601), revocation checks in the other Roym services (two rows exist
    for membership records and listing hits, :667, :668, and task.md section
    7 asks E5 to point them at the new rule), the prekey bundle in a demand
    (OB doc:1311, OQ 15), fork settlement (M08H), claim rows lost in a
    restore (OB doc:833), and the two ways of OQ 19 (OB doc:1335). D-E5-8
    lists them.
16. **The obligations doc's `demo:` list mixes stories and `none` lines.**
    Five `none` lines (OB doc:15-19) were each true for one slice. For a
    `done` doc with two stories they say "no story" next to two stories.
    E5 keeps the two stories and removes the five `none` lines; each reason
    is already in that slice's plan and status row.
17. **Places that still say M08E is not done.** The roadmap row
    ([roadmap.md:67](../../roadmap.md#L67), "planning, Outline"), the M08
    overview's progress line ([M08-overview.md:38](../M08-overview.md#L38)),
    the overview's M08E task box (VX doc:737), task.md's status line
    (task.md:5) and the E5 Tasks box (OB doc:1382). The D5 review asked
    M08D's close-out for the first two (D5 P14).
18. **Hand-offs to M08G and M08H are not in their outlines.** The obligations
    doc's close-out asks the M08G reputation doc to attribute a failure to the
    signer of its `commitment-failure` (OB doc:1634). That doc is not written
    yet. task.md section 5 names more for M08G (the "no answer" levels, a
    standing card for the stated total, VX-17 option C) and M08H (fork
    settlement, AG-26). [M08G task.md](../M08G-reputation/task.md) and
    [M08H task.md](../M08H-eep-transfer/task.md) name none of them. E5 adds
    one "From M08E" list to each, under "Open before planning".
19. **VX-16 is stronger than what is built, and no Deviation says so.**
    VX-16 (`VX doc:172`, `:422`) says "A holder redeems an EEP at no more
    than the issuer's signed list price at that moment", whereas OB-19 (`OB
    doc:144`) builds a visible warning ("above the listed price") that never
    blocks. No Deviation in `roym-obligations` or `roym-value-exchange`
    records this. E5 adds a bullet to the overview's M08E Deviations block,
    marks VX-16 "met in part" in the audit, and notes it in the PR text.

### 2.3 Deviations the implementer writes

E5 adds no design. The only Deviation is in the obligations doc, at the end
of its Deviations section, under "Different from the plan (E5)", and only if
the implementation differs from this plan. If the audit finds a design line
that the code does not match and no Deviation covers, the implementer writes
the difference as a new row of the owning doc's M08E block (Q1) and tells
the owner in the PR text. E5 does not change code to match a doc.

## 3. What E5 meets

### 3.1 Criteria, per change doc

E5 builds no criterion. It confirms, per row, that the criteria M08E built
are met, and fixes the records.

| Change doc | Rows E5 audits | What E5 writes |
| --- | --- | --- |
| roym-obligations | OB-1 to OB-71, all of them | Each Test cell names existing tests; "Found at the M08E close-out" for gaps; Tasks E5 ticked; `status: done` |
| roym-value-exchange | VX-13 to VX-24, VX-49, VX-50; the EEP parts of VX-45 and VX-46 | Test cells corrected (VX-22); M08E task ticked; an M08E block in Deviations; stays `draft` (M08F to M08H are open) |
| roym-agreements | The EEP kinds of AG-2, AG-4, AG-6; AG-24, AG-25, AG-30 | Test cells name the EEP tests; `Answers`, card count, reason codes fixed (Q1); stays `done`; AG-26 stays "Built in M08H" |
| service-mailbox | None of its own (task.md:29) | The E3a note moved; the retry-later bullet; stays `done` |

Rows finished by a later sub-milestone stay as task.md section 5 says: VX-15
(weaker form for an issuer with no mailbox, none planned), VX-17 option C
(M08G), VX-24 settling a fork (M08H), AG-26 (M08H), how a reader weighs
OB-49's levels (M08G), OB-27's standing card (M08G).

### 3.2 Schema versions

None change. E5 changes no record, method or wire format.

## 4. Behaviour-change audit

E5 changes no wire format, no method, no record, no screen and no runtime
behaviour. Everything else stays the same.

| # | Change | Kind | Who can notice |
| --- | --- | --- | --- |
| A1 | `either_party_can_give_each_eep_kind` in `deal/tests/eep.rs` covers `eep-issue` and `eep-return` for both givers (T1, Q3 (a)) | test only | nobody at run time |
| A2 | Any other small test of Q3 (a) | test only | nobody at run time |
| A3 | Change docs, living docs, backlog, task.md, status.md, roadmap, M08 overview, M08F/M08G/M08H outlines | documents | readers |

If the audit finds a production bug, E5 does not fix it. It stops, tells the
owner, and records the bug in the backlog (section 11).

## 5. Decisions this plan makes

### D-E5-1. The audit method

Three passes over each criterion row, in this order. The output is one table
per change doc, kept in a new file `slice-e5-audit.md` next to this plan
(not in `slice-e5-review.md`, which stays strictly for review findings),
not in the change doc: row, result (met / met in part / later), and one line
of evidence. The change doc gets only the corrected cells and the list of
gaps. The code review of E5 re-checks every row marked "met in part" or
"later", plus at least 10 rows marked "met" that the reviewer picks, by
opening their tests, and records the sample in a round section of
`slice-e5-review.md`.

**Pass 1, names exist.** Run this from the repository root on the merged
base. It prints every named file that does not exist and every named Rust
test function that no file defines. It does not check Rust names under 15
characters, which file defines a name, short paths not starting with
`crates/`/`apps/`/`xtask/`, or Hub strings; run the Hub loop below for Hub
test names, and check exact files and short paths in pass 3.

```bash
git ls-files 'crates/*.rs' 'apps/*.rs' | xargs grep -hoE 'fn [a-z_][a-z0-9_]*' \
  | sed 's/^fn //' | sort -u > target/e5-fns.txt
cat > target/e5-audit.py <<'EOF'
import os, re, sys
doc, prefix, fns = sys.argv[1], sys.argv[2], set(open(sys.argv[3]).read().split())
rows = [l for l in open(doc) if re.match(r'\| ' + prefix + r'-\d+ ', l)]
print("rows", len(rows))
for r in rows:
    rid = r.split('|')[1].strip()
    cell = r.rstrip().rstrip('|').rsplit('|', 1)[-1]
    for t in re.findall(r'`([^`]+)`', cell):
        if re.match(r'^(crates|apps|xtask)/', t):
            p = t.split(' ')[0].rstrip(',')
            if not os.path.exists(p):
                print("MISSING FILE", rid, p)
        elif re.fullmatch(r'[a-z][a-z0-9_]{14,}', t) and t not in fns:
            print("MISSING FN", rid, t)
EOF
for pair in "roym-obligations OB" "roym-value-exchange VX" "roym-agreements AG"; do
  python3 -I target/e5-audit.py "docs/planning/changes/${pair% *}/change.md" "${pair#* }" target/e5-fns.txt
done
```

For the Hub test strings in Test cells (backtick strings that are not a path
or a Rust test name), search for each literal string in the Hub test files:
`grep -rnF --include='*.test.ts' -- '<string>' crates/roym_web/ui/src`.

**Pass 2, tests run.** A `tests.rs` that no module declares never runs (E4a
review R1), two-node tests skip early when built Roym artifacts are missing,
and `dual_build_parity` loads pre-built WASM. First build the artifacts:
`mise run build:roym`. Then run `cargo nextest list --workspace > target/e5-nextest.txt 2>&1`
(not bare `cargo nextest list`, so no pager runs) and confirm each Rust test
name of pass 1 appears in it (`grep -w`). Next, run the named tests with
`cargo nextest run --success-output final` (or `--no-capture`) using a
filter built from the pass 1 names for the crates and test files named by
the rows, saving the log under `target/` (for example
`target/e5-nextest-run.log`). Because nextest hides passing-test output
unless `--success-output final` or `--no-capture` is passed, do not omit
those flags. Check both: (1) grep the log for `skipping:` — a row whose
only two-node test printed `skipping:` is not "met", and (2) check the run
time of each two-node test in the nextest summary — real two-node runs take
tens to hundreds of seconds (30+ s), whereas a skipped test finishes in
about 0 s. For the Hub, run `npm test -- --run` in `crates/roym_web/ui` and
confirm each named test file ran and passed.

**Pass 3, tests prove the row.** Open the file the row names and find the
test in it, then read each named test against its row. A row is **met**
when its tests check every rule the row states, at the kind of test the
row names (unit, service, two-node, Hub). It is **met in part** when a rule
or a named test kind is missing; the result line says which. A row whose Test
cell says "One node only" or "Reference code only" is met by the test on
the one node. Read the row's design section when the row is short.

This is the slow pass: about 90 rows. Two rules keep it honest:

- Do not mark a row met from its Test cell alone. Open the test.
- Write the result line before moving to the next row.

### D-E5-2. The obligations doc

- Test cells and Deviations: the fixes of points 1 to 4 and 7 (including
  the `:1561` Deviation line in point 3), and every fix the audit finds. A
  cell keeps its row text; only names and slice words change.
- Design text: the Methods row of point 6, and every line the audit finds
  false that no Deviation covers.
- A new subsection at the end of Deviations, "Found at the M08E close-out":
  one bullet per row that is met in part, saying what is missing and why
  (for example point 7).
- Tasks: tick E5 (OB doc:1382): "E5: close-out; every row audited; demo
  stories 80 and 81 run in `mise run demo`."
- Front matter: `status: done`; `living-docs-touched` adds
  `docs/TERMINOLOGY.md` and keeps the eight it has (each was touched by a
  slice, and E5 touches most again); `demo:` keeps the two stories and drops
  the `none` lines (point 16).
- The Close-out section (OB doc:1625-1637) stays as written. It is the
  checklist E5 worked from.

### D-E5-3. The value exchange doc (stays `draft`)

- Test cells: VX-22 (point 5), and any fix the audit finds in VX-13 to
  VX-24, VX-45, VX-46, VX-49 and VX-50.
- Tasks: tick the M08E box (VX doc:737). Its words stay; "split signed by
  the issuer" is still true, because the issuer's node signs.
- Deviations: a block "Written when M08E closed out (date)", in the form of
  the M08D block (VX doc:785):
  - VX-13 to VX-24, VX-49 and VX-50 are met through the OB rows the
    obligations doc names in each Test cell.
  - VX-15: met for an issuer whose record names a mailbox; for one with no
    mailbox, the demand waits in the holder's outbox and arrives only when
    both nodes are online (link OB doc "An issuer or holder with no
    mailbox").
  - VX-16: met as a visible warning, not a block. The holder's node never
    accepts a quote that answers a demand on its own, and shows both values
    before the person signs (OB-19). (Also mark VX-16 "met in part" in the
    audit with this gap, and note it in the PR text.)
  - VX-17: met for option A (reinstate when the issuer made no claim of
    delivery); option C is M08G.
  - VX-18: the issuer's node signs every split with no person action,
    inside fixed limits, and declines above them with `split-limit`.
  - VX-24: a fork is detected and proved; settling one is M08H.
  - VX-45 and VX-46: EEP events are in `obligation`'s own log, and the
    statement takes its EEP section from `obligation.statement-part`.
  - Under Q4 (a): both Close-out items ("replace the native ledger token in
    `[APP-ESC]` with EEPs" at VX doc:797, and "Remove the legal review gate
    for mutual credit, by the owner decision above" at VX doc:799) are done
    in the living docs (point to the requirements spec and the architecture
    doc).
- Front matter: `living-docs-touched` already lists every file E5 touches
  for it; no change. `demo:` already lists stories 80 and 81.
- The Close-out list stays: it is for all of M08.

### D-E5-4. The agreements doc (stays `done`)

Under Q1 (a):

- Test cells of AG-2, AG-4 and AG-6: replace "Built in M08E for EEP kinds"
  with the EEP tests: T1 (`either_party_can_give_each_eep_kind` in
  `crates/roym_core/src/deal/tests/eep.rs`) next to
  `every_giver_can_give_every_built_resource_kind` (AG-2); the face-value
  cases of [deal/tests/eep.rs](../../../../crates/roym_core/src/deal/tests/eep.rs)
  and the currency case of
  [eep/tests.rs:223](../../../../crates/roym_core/src/eep/tests.rs#L223)
  (`an_unknown_currency_and_a_face_value_out_of_range_are_refused`) (AG-4);
  `eep_issue_table_covers_every_state_and_event` and
  `eep_return_table_covers_every_state_and_event` (AG-6). AG-4 keeps "M08H
  for `eep-transfer`".
- AG-24 and AG-25 (`AG doc:154-155`): replace "published" with "active", and
  link OB-12 and OB-13.
- `Answers` (`AG doc:380-382`): rewrite the block to the three variants of
  [deal.rs:214-218](../../../../crates/roym_core/src/deal.rs#L214):
  `{ kind: "enquiry", record_id: string }`,
  `{ kind: "want", intent_id: string, record_id: string }` (drop "reserved,
  built in M08F"; note that the variant exists and its Want-Bid end-to-end
  test is M08F), and
  `{ kind: "demand", record_id: string } // a quote that answers an EEP demand; built in M08E`.
- Card types (`AG doc:1029`): "grows from seven types to ten" becomes the
  history plus one sentence: M08E adds `eep`, so the table has eleven
  ([card.rs:11](../../../../crates/roym_core/src/card.rs#L11)).
- Reason codes (`AG doc:632-655`): one row that names the 16 EEP codes (OB
  doc:1437) and links the obligations doc, where each is defined. Not 16
  rows: the obligations doc owns their meaning.
- Deviations: a block "Written when M08E closed out" listing all of these
  changes (`Answers`, card count, reason codes, and AG-24/AG-25 `active`
  wording), one line each.
- Front matter: no change. `demo:` already has story 81; story 80 is listed
  as `none: … EEP issue is demoed in story 80 under roym-obligations`. E5
  replaces that `none` line with the story 80 path, because the agreements
  doc's AG-24 and AG-25 are shown there.

### D-E5-5. The service mailbox doc (stays `done`)

- Move "Added by M08E, slice E3a" (MB doc:433-435) under "Changed after this
  change was done" (MB doc:416), as a plain bullet with no slice name.
- Add one bullet there: a receiving service may answer `-32089` (retry
  later) when it made no lasting change; the router's call fence then keeps
  no record, the sender's outbox retries, and the puller leaves a mailbox
  message unacknowledged so the next pull runs it. Link the obligations doc
  section that uses it.

### D-E5-6. The living docs

Each change below is a fact that is false or missing today (section 2.2).
Write each for the doc's reader. Check every statement in the code before
writing it, and link the code as the doc already does.

| Doc | Change | Point |
| --- | --- | --- |
| [system-requirements-spec.md](../../../system-requirements-spec.md) | `[APP-ESC]`: the EEP bullet (:1494) adds set-off, partial redemption with a change EEP, expiry, the per-issuer limit warning, the stated total and the EEP section of the statement; Q4 (a) for the heading and the "System Coins" block (:1491, :1499-1503) | 10, Q4 |
| [traceability-matrix.md](../../traceability-matrix.md) | `[APP-ESC]` (:72): Q4 (a), and E4c evidence (`holding_limit`, `statement_part`, `eeplog`, `roym_eep_issue_e2e.rs`); `[PLT-ASY]`/`[TOP-ROB]` (:56): the signed `stored` receipt and tracked calls, with `mailbox_service_e2e.rs` and `mailbox_tracked_e2e.rs`; `[TOP-DSC]` (:26): the revocation entry with time and reason, with `crates/signed_record/src/revocation/tests.rs` and `revoke_key_e2e.rs` | 11 |
| [roym-integrated-experience-spec.md](../../../roym-integrated-experience-spec.md) | The `Obligation` row (:102): add `limit.set`, `.list`, `.check`, `obligation.outstanding`, `eeplog.list`, `.rebuild` (Hub) and `obligation.statement-part` (`transaction` only) | 9 |
| [system-architecture.md](../../../system-architecture.md) | The dedup fence (`:2906`) and the puller (`:2127`): the retry-later rule; the durable outbox paragraph (`:643`) one sentence that points to it. Under Q4 (a): the Payments part (`:1118-1145`), decision row 12 (`:1797`), the DLN / Flexible Payment Integration part (`:3158-3166`) and OQ-9 (`:3243`) say that EEPs replace the coin and mutual credit, and remove the legal review gate (keeping the "Envisioned" notes for escrow and external gateways). | 12, Q4 |
| [developer-guide.md](../../../developer-guide.md) | A new subsection after "Calling Another Service from a WASM Component" (:574): `invocation.caller`, `.delivery`, `.service-id`; `proxy/queued` (`enqueue-tracked`, `queued-status`, the two options, the limits of :752-755 of the architecture doc by link); when a guest answers `-32089` | 13 |
| [TERMINOLOGY.md](../../../TERMINOLOGY.md) | An "EEP terms" section (D-E5-7) after "Shop terms" (`:162`); no row in "Which document owns what" (living docs never link change docs) | 8 |
| [demo/demo.md](../../../demo/demo.md) | Q5 (a): "R8 Earnest effort promises" after R7 (`:1471`), covering stories 80 and 81 including the E4c steps of story 81 (limit notice, stated total, statement), whole section marked "Rehearse"; the Contents list | Q5 |
| AGENTS.md | No change: its Roym paragraph already names `obligation`'s methods, wire table, `CallTarget::Service`, its wake and its E4c methods. The audit checks it once more. | — |

The other living docs the close-outs name are already current on this base:
the architecture doc's `obligation` row (:1167) and its signed `stored`
receipt (:2141), the requirements spec's revocation entry (:864) and
mailbox receipt (:1102), the integrated spec's Hub section (:822-826). The
audit reads them once against the code and fixes what it finds.

### D-E5-7. The EEP terms

A new section "EEP terms" after "Shop terms" (TERMINOLOGY.md:162), in the
bullet form of "Shop terms" (`- **Term (…):** …`, with one trap per bullet
as "Not the …"), or in a new three-column table with a short note why.
Before writing a term, grep `TERMINOLOGY.md` for existing entries (for
example "In-return terms" at `:81` mentions EEP) to avoid two definitions.
The section must link no change doc and no milestone or slice ID. The
meaning of each term uses the obligations doc's definition (OB doc:37-58) or
the overview's as a source, shortened, with no new rule:

EEP (earnest effort promise); issuer; holder; version (and live, closing
version); redemption; claim (and claim round); set-off; reinstatement;
change EEP; split; demand; decline (by the person, coded by the node);
redemption notice; obligation address; deposit proof; known restore and
catch-up; fork; outstanding and stated total; per-issuer limit; revocation
effective time, with `retired` and `compromised`; countersign.

Twenty-one rows. "Not to confuse with" is the one-word trap for each, for
example "EEP: a payment, a token or an investment", "claim: a reservation of
a slot".

### D-E5-8. The backlog

In [deferred-backlog.md](../../deferred-backlog.md), section 6 ("Payments &
economics"), unless the row is about a platform part. First delete the
blank line at `:349` so section 6 is one continuous markdown table (verify
every line between the header and the next heading starts with `|`), and
add the new rows below the last E4c row (`:368`):

| Row | What | Target | Source |
| --- | --- | --- | --- |
| New | EEP versions and fence rows are never deleted, also after expiry | TBD | OB doc:601 |
| New | Only `obligation` passes a revocation source; deal records in `transaction`, profile and conversation records do not | TBD | OB doc:102, OQ 12 |
| Changed | "Issuer-key revocation is not checked on any membership record" (:667) and "A listing hit is never checked against a revocation list" (:668): the source text says the time and countersign rule is built in `signed_record` and the anchor read is `syneroym:signing/revocations`, so the fix is to pass a source | TBD | task.md section 7 |
| New | A demand carries no prekey bundle, so the issuer's quote reaches an offline holder only after its node is online once | TBD | OQ 15, OB doc:487; link the conversation row (:409) |
| New | A fork is detected and proved, never settled | M08H | VX-24, task.md section 5 |
| New | A restore from an old backup loses the claim rows taken after it; until the holder shows a newer version, a second agreement could claim a returned version | TBD | OB doc:833 |
| New | More evidence for an issuer with no mailbox: (A) the holder deposits its acknowledgement in any mailbox for a third-party time; (B) the issuer's node signs a "received" receipt in the direct reply | TBD | OQ 19, OB doc:1335 |
| New, under Q3 (a) | The M08E test gaps listed under "Found at the M08E close-out" | TBD | the obligations doc |
| Kept | No-mailbox warning (:350), Hub key revoke screen (:218), "System coins & mutual credit" (:347; Q4 changes its source text only) | as is | — |

Move nothing to "Recently resolved" unless the audit finds a row that M08E
already fixed. No in-code marker is added: M08E's diff from `02b2f449` adds
no `TODO` or `FIXME` line (checked on this base).

### D-E5-9. Milestone records

- [task.md](task.md): the status line (:5) says M08E is done, with the date
  and the E5 PR; the table at `:26` changes `OB-1` to `OB-70` to `OB-1` to
  `OB-71`; an "E5 result" paragraph after the E5 bullet; a new section
  "9. Close-out" in the form of M08D's (M08D task.md:406-426): one bullet per
  change doc, what moved to later milestones, sizes and the open count.
- [status.md](status.md): set the E4c row to its merge sha (once #434 is
  merged); append the E5 row (:21), never replace earlier text (E1 review
  R12). Name the machine of the `mise run verify` run, the sha it ran on,
  any gates `verify` skipped for a docs-only change, and the CI run of the
  PR tip (E4c review R5).
- [roadmap.md:67](../../roadmap.md#L67): M08E "done (date)", with a short
  note and links, as the M08D row (:66).
- [M08-overview.md:38](../M08-overview.md#L38): one sentence for M08E in the
  progress line, as for M08D.
- **Sweep remaining `M08E` future references:** run `grep -rn 'M08E' docs
  --include=*.md` (excluding `docs/archive`, `docs/ideas` and
  `docs/planning/milestones/M08E-eeps`) and fix every hit that is now false.
  Fix at least:
  - [roym-intents](../../changes/roym-intents/change.md) (`:70`, `:243`,
    `:255`, `:478`, `:496`): record in its `## Deviations` that M08E kept
    the EEP flag in `accepts` and `gives` data-free (owner decision, M08E
    task.md section 6, Q2); the doc stays `done`.
  - [demo-stories](../../changes/demo-stories/change.md) (`:141-142`): add a
    row for M08E stories 80 and 81, and record it in its `## Deviations`;
    the doc stays `done`.
  - [M08F task.md](../M08F-discovery-and-matching/task.md) (`:5`): update
    the status note so it no longer waits on M08E, and add under "Open
    before planning" that the EEP flag in `accepts` and `gives` stays
    data-free (M08E task.md Q2).

### D-E5-10. Hand-offs to M08G and M08H

Under "Open before planning" of each outline, a list "From M08E", one line
each, with a link to the source:

- M08G: a failure counts against the signer of its `commitment-failure`, so
  a `failed` `eep-return` with `eep-claimed` counts against the issuer (OB
  doc:1634); how a reader weighs the "no answer" levels (OB-49, OB-23); a
  standing card for the stated total (OB-27); VX-17 option C, with the
  agreements doc's question 15.
- M08H: settling a fork (VX-24); AG-26; the obligations doc goes back to
  `in-progress` when H0 starts (Q2 (a)).

### D-E5-11. Demo

E5 adds no story. It runs `mise run demo` and records the result (19 demo
tests in 9 story files on the E4c base). Story 80 and story 81 must pass. If
either fails, E5 finds the cause before closing; a failure that is not E5's
goes to the owner, and E5 does not close.

## 6. Step-by-step changes

Each step is one commit. Each step changes only documents, except S2. After
each step, `cargo xtask check-change-docs` and `mise run check:file-lengths`
pass.

### 6.0 Step S0 — Start on the merged base

- Under Q6 (a): after #434 merges, `git switch main && git pull`, then
  `git switch -c docs/m08e-e5-close-out`, and bring this plan file over
  (and `slice-e5-review.md` and the E5 `status.md` row).
- Confirm E4c is on `main` (squash-merge safe):
  `git log --oneline main | grep '(#434)'` (or
  `gh pr view 434 --json state,mergeCommit`) and confirm the E4c files exist
  on `main` (for example
  `git cat-file -e main:crates/roym_obligation/src/app/statement_part.rs`).
- Update the **Base** line of this plan with the new `main` SHA (`af8d6967`
  will not exist on `main` after the squash merge).
- Confirm the PR number the owner gave (435) is free or is this PR.
- Run pass 1 of D-E5-1 (including the Hub string loop). If it prints more
  than points 1 and 2, add the new names to section 2.2's list in the E5
  review file.
- Start `mise run build:roym` and `cargo nextest list --workspace > target/e5-nextest.txt 2>&1`
  for pass 2.

### 6.1 Step S1 — The audit (D-E5-1)

- Run pass 2 (targeted `cargo nextest run --success-output final` for the
  audited tests, grep log for `skipping:`, check two-node test run times,
  and Hub `npm test -- --run`) and pass 3 for every row of section 3.1.
  Write the result tables into `slice-e5-audit.md` (new file), and commit
  that file.
- If a row is met in part and Q3 (a) allows a small test, note it for S2.

### 6.2 Step S2 — Small tests (Q3 (a))

- T1 (`either_party_can_give_each_eep_kind` in `deal/tests/eep.rs`), and any
  other small test S1 found.
- `cargo nextest run -p <crate> <filter>` for each; then the crate's whole
  test set.
- No production file changes. If a test fails, it found a bug: stop and
  tell the owner (section 4).

### 6.3 Step S3 — The obligations doc (D-E5-2)

- Every Test cell fix, the Methods row, the `:1561` Deviation fix, "Found at
  the M08E close-out", and the Tasks box. Do not set `done` yet (living
  docs and backlog are not updated until S5 and S6).

### 6.4 Step S4 — The value exchange, agreements and mailbox docs (D-E5-3 to D-E5-5)

### 6.5 Step S5 — Living docs (D-E5-6, D-E5-7)

- One commit per doc is fine. Check each statement in the code first.
- Q5 (a): add "R8 Earnest effort promises" to `demo/demo.md`, covering
  stories 80 and 81 including the E4c steps of story 81 (limit notice,
  stated total, statement). Mark the whole section "Rehearse" until someone
  runs it live.

### 6.6 Step S6 — Backlog (D-E5-8)

### 6.7 Step S7 — Demo, `done` front matter, and the gate

- Set the obligations doc's front matter (`status: done`, the updated
  `living-docs-touched` list, and `demo:` with the two stories and no
  `none` lines), and run `cargo xtask check-change-docs`.
- Run `mise run demo` (record the count: 19 demo tests in 9 story files).
- Run `mise run verify` with no `--skip` in the background. Read the first
  lines of its output for `"Docs-only change detected -- skipping ..."`:
  record in `status.md` which gates ran, which gates `verify` skipped for a
  docs-only change, and the commit SHA it ran on. When E5 has no test
  change, state that in `status.md`; S1's targeted `cargo nextest run` is
  the test evidence.
- `cargo dupes report` recipe of AGENTS.md over the changed `.rs` files
  (only if S2 changed one).

### 6.8 Step S8 — Close the milestone and remaining docs (D-E5-9, D-E5-10)

- Only prose and milestone files change here: `task.md`, `status.md`
  (including the E4c merge SHA), `roadmap.md`, `M08-overview.md`, the `M08F`,
  `M08G` and `M08H` outlines, `roym-intents` and `demo-stories`.
- State in `status.md` that S8 changed only documents after `verify` and
  re-ran `cargo xtask check-change-docs`, `mise run check:file-lengths` and
  `python3 .github/scripts/check-planning-refs.py`.

### 6.9 Step S9 — The PR

- PR text: what E5 audited, the counts (met, met in part, later), the gaps
  (including VX-16) and their backlog row, the living docs changed, the demo
  and verify results, and the CLA line of AGENTS.md verbatim.
- Ensure the code review checks `slice-e5-audit.md` per D-E5-1 (every
  "met in part"/"later" row plus at least 10 "met" rows) and records the
  sample in `slice-e5-review.md`.

## 7. Tests and checks

### 7.1 Tests

| Id | Test | File | Proves |
| --- | --- | --- | --- |
| T1 | `either_party_can_give_each_eep_kind`: loops over `[QuoteAuthor, Counterparty]`, builds `issue_terms(good_issue())` and `commitment(CommitmentKind::EepReturn, ResourceKind::Eep, return_terms())`, sets `c.giver`, and calls `terms(c).validate().expect(...)` | [deal/tests/eep.rs](../../../../crates/roym_core/src/deal/tests/eep.rs) | AG-2 for the EEP kinds, at unit level |
| T2… | Any other small test S1 finds, one row each | — | the row it closes |

`deal/tests/eep.rs` is 249 lines on this base (well under 800) and already
holds the private `commitment`, `terms`, `issue_terms`, `good_issue` and
`return_terms` helpers, so T1 needs no visibility changes. Keep comments free
of "Test N" and "exit criterion" (`check-planning-refs.py` matches them).

### 7.2 Checks

- Pass 1 of D-E5-1 (both the Python check and the Hub string check) prints
  nothing after S3.
- `cargo xtask check-change-docs`: the obligations doc passes as `done`
  before `verify` (S7) and after S8.
- `mise run demo`: stories 80 and 81 pass (19 demo tests in 9 story files).
- `mise run verify`: every gate that `verify` did not skip for a docs-only
  change passes, with no `--skip`, on a named machine; skipped gates are
  named and pass 2's targeted `cargo nextest run` covers the audited tests;
  and the CI run of the PR tip is green.
- Links: every link E5 adds points to an existing file and, for a `#L`
  link, the right line on the merged base. A quick check: `grep -o
  '](\.\./[^)#]*' <file> | sort -u` and `ls` each path.
- Stale slice words in the obligations doc's Test column and Deviations:
  `awk -F'|' '/^\| OB-/ {print $1 $2 $4}' docs/planning/changes/roym-obligations/change.md | grep -n 'is E[0-9]\|comes with E\|until E[0-9]\|E[0-9][a-c]* \(checks\|builds\|adds\)'`
  prints nothing; and
  `grep -n 'comes with E\|until E\|will be built\|is built in E' docs/planning/changes/roym-obligations/change.md`
  prints only intentional historical Deviation notes, not `:1561`.

### 7.3 How E5 avoids the kinds of findings in earlier reviews

| Earlier finding | What E5 does |
| --- | --- |
| A close-out list misses the roadmap and the overview progress line (D5 P14) | D-E5-9 names both, plus the `M08E` grep sweep |
| Wrong links and line numbers (E0 P6, E4c P11) | every link checked on the merged base in S0 and S8; section 7.2 |
| A docs slice skips the full gate (E0 P3) | S7 runs `mise run verify` with no `--skip`, and pass 2 runs the audited tests |
| status.md evidence overwritten, or "all gates pass" while CI is red (E1 R12, E4c R5) | D-E5-9: append; name the machine, sha, skipped gates and the CI run |
| An undeclared `tests.rs` does not run, or e2e tests skip early (E4a R1) | pass 2 of D-E5-1 builds `roym` artifacts, runs `nextest` with `--success-output final`, greps for `skipping:`, and checks two-node run times |
| A living-doc close-out misses facts (E4c P10) | section 2.2 lists each gap with its line; the audit reads the "already current" docs once more |
| The behaviour-change audit misses a change (E0 P8, E4c P10) | section 4: E5 changes no behaviour; S2 stops on a failing test |
| Over-claiming a result or self-judging an audit (D5 R25) | D-E5-1's "met in part" and the gaps list in `slice-e5-audit.md`; code review re-checks every partial/later row plus 10 met rows |

### 7.4 Size

- No production code changes, so no Roym component and no Hub size changes.
  E5 reports "unchanged" in status.md with no measurement.
- Files: `deal/tests/eep.rs` (T1, ~12 lines). Documents have no line limit,
  but keep `TERMINOLOGY.md`'s new section to the 21 rows of D-E5-7 and the
  runbook section to about 40 lines.

## 8. Deferred backlog

The rows of D-E5-8. Under Q3 (a), one more row for the gaps the audit
records. Nothing else is deferred by E5 itself.

## 9. Living docs and the change docs at close-out

- **Obligations doc:** D-E5-2; `status: done`.
- **Value exchange doc:** D-E5-3; stays `draft`.
- **Agreements doc:** D-E5-4; stays `done`.
- **Service mailbox doc:** D-E5-5; stays `done`.
- **Other change docs (`roym-intents`, `demo-stories`):** D-E5-9 sweep; stay `done`.
- **Living docs:** D-E5-6 and D-E5-7.
- **Milestone records:** D-E5-9 and D-E5-10.

## 10. Exit criteria

1. The audit result tables are in `slice-e5-audit.md`, one row per criterion
   of section 3.1, each met, met in part (with the gap) or later (with the
   sub-milestone), and the code reviewer's sample re-check is recorded in
   `slice-e5-review.md`.
2. Pass 1 of D-E5-1 (including the Hub string check) prints nothing, and the
   Test-column stale-word grep prints nothing.
3. Every gap is in "Found at the M08E close-out" and in one backlog row
   (Q3).
4. The obligations doc is `done`, and `cargo xtask check-change-docs`
   passes in S7 (before `verify`) and in S8.
5. The living docs of D-E5-6 and D-E5-7 are changed, and the backlog rows of
   D-E5-8 are added or changed.
6. `mise run demo` passes with stories 80 and 81 (19 demo tests in 9 story
   files); every gate that `mise run verify` did not skip for a docs-only
   change passes with no `--skip` (skipped gates are named, and pass 2's
   targeted run covers the audited tests); the CI run of the PR tip is
   green.
7. task.md, status.md, the roadmap, the M08 overview, the M08F/M08G/M08H
   outlines, `roym-intents` and `demo-stories` say what D-E5-9 and D-E5-10
   say.
8. The E5 review file (`slice-e5-review.md`) has 0 open items at merge.

## 11. What E5 does not do

- No production code change. A bug the audit finds goes to the owner and the
  backlog, not into this PR.
- No new criterion, no new design and no ADR.
- No two-node or Playwright test for a gap (Q3 (a)), and no new demo story.
- No change to the value exchange doc's status, or to its Close-out list,
  except the `[APP-ESC]` item under Q4 (a).
- No backlog rows from the overview's "On approval" list (VX doc:743):
  they belong to all of M08, not to M08E.
- No M08G or M08H design: E5 only lists what those sub-milestones receive.
