# M08E slice E4c — Limits, totals, event log and statement: implementation plan

*Reader: the developer (or AI) who carries out slice E4c, the tool that reviews
this plan, and the project owner, who answers the questions in section 2.1. You
do not have the planning conversation. This plan is meant to stand alone.*

**Status: plan reviewed 2026-12-14 (round 1 folded by Gemini 4 Hydrogen; P1 to P13 closed). On 2026-12-14 the owner accepted the recommendation of every question in section 2.1 (Q1 to Q8).**

**Base.** Every link was checked on `feat/m08e-e4c-limits-statement` at
`c4234d0e`, which is `main` after the merge of E4b part 2
([PR #433](https://github.com/syneroym/syneroym/pull/433)). Code links are
relative to this folder. "OB doc:N" means line N of
[the obligations change doc](../../changes/roym-obligations/change.md), "VX
doc:N" line N of [the value exchange change doc](../../changes/roym-value-exchange/change.md),
and "AG doc:N" line N of [the agreements change doc](../../changes/roym-agreements/change.md),
all on this base.

**Dependencies.** [task.md](task.md), section 4: E4c needs E4b. E4b part 1
([PR #432](https://github.com/syneroym/syneroym/pull/432), `020d60e1`) and
part 2 ([PR #433](https://github.com/syneroym/syneroym/pull/433), `c4234d0e`)
are both on `main`. Note: when this plan was started, status.md already said
"Merged" for E4b2 while PR #433 was still open. The owner merged it before
the plan was written, so the check holds now.

**Change docs.** The prompt named three: roym-obligations, roym-value-exchange
and roym-agreements. task.md names the same three for E4c (roym-agreements
for AG-30 only). No other change doc is involved.

**Size and PR.** task.md sizes E4c as M. It is one PR. The PR is not open
yet; the prompt's PR number (434) does not exist on GitHub.

**Extra points.** The prompt's field for extra points of this slice was
"none".

## 0. Read first, and the rules

- `AGENTS.md`, all of it. The rules this slice touches most:
  - Function length (100 lines) and match arms (about 10 lines).
  - File size (800 lines). See section 7.4: `drive.rs` (697 lines),
    `drive/tests.rs` (781) and `store.rs` (729) are close to the limit.
  - Module layout: `<name>.rs` beside `<name>/`, never `mod.rs`.
  - Imports: types by `use`, functions through their parent module. This was
    the most common code-review finding in M08E (E1 R4, R14; E2a R8; E3 R10a,
    R24d, R29; E4b R8, R21, R23). Grep your added lines for `::` chains
    before each commit.
  - Comments explain why, never which plan, slice or review finding. Run
    `python3 .github/scripts/check-planning-refs.py` before each push.
  - Reuse the test harness: the shared `TestHost` and the `obligation` test
    fixtures in `crates/roym_obligation/src/app/tests.rs` for service tests;
    `SubstrateTestContext` and `common/roym.rs` for substrate tests.
  - "Writing for readers" and the section "How this is shown to an end user".
- [session-strategy.md](../../session-strategy.md).
- [task.md](task.md): section 1 (the size rules), the E4c bullet of section 3
  (task.md:190), section 5 (OB-27 is finished in M08G) and section 7.
- The obligations change doc:
  - Expiry (OB doc:596 to 602), Per-issuer limit and the stated total (OB
    doc:604 to 607).
  - Rows that grow, and their cleanup (OB doc:855 to 876). The `out:`/`sent:`
    row, the demand row and the `decline:` row are the three OB-66 rules.
  - The write order (OB doc:878 to 896) and the demand states (OB doc:926
    to 952).
  - Methods (OB doc:1039 to 1104): `limit.*`, `obligation.outstanding`,
    `obligation.statement-part`, `eeplog.*`.
  - The event log (OB doc:1118 to 1146) and the statement hook (OB doc:1148
    to 1188).
  - Rejected options: "A signed outstanding total record in M08E" (OB
    doc:1222).
  - The Deviations of E3a to E4b (OB doc:1385 to 1607).
- The agreements doc: Event log and statement (AG doc:875 to 979), AG-30 (AG
  doc:160).
- The value exchange doc: VX-19 (VX doc:175), VX-45 and VX-46 (VX doc:210,
  :211), and the note "one event log per writer" (VX doc:782).
- [slice-e4b-implementation-plan.md](slice-e4b-implementation-plan.md): this
  plan copies its layout.
- Every review in this folder. Section 7.3 lists what this plan takes from
  them.

### Terms used in this plan

- **EEP** (earnest effort promise): a signed promise by its **issuer** to
  accept it against what the issuer offers. It names a **holder**, a face
  value and an expiry. Each change is a new signed **version**. See
  [docs/TERMINOLOGY.md](../../../TERMINOLOGY.md).
- **Live version**: the latest version of an EEP, with `status: live` and an
  expiry still in the future.
- **Outstanding at a time T**: the rule of OB doc:1177 to 1184. The latest
  version signed before T is live, and it had not expired at T.
- **Position**: one outstanding version, as the statement lists it
  (`EepPosition`). A fork gives two positions.
- **Fork**: two different versions with the same `(eep_id, version)`, both
  signed by the issuer. A **fork row** (`fork:` in `eeps` or `held`) keeps
  the second one.
- **Claim round**: a lock that `transaction` takes on a version that an
  agreement returns (E4a). A round is **open** while its `claim:` row exists
  and no `free:` row exists for it.
- **Per-issuer limit**: a private amount a holder sets for one (issuer,
  currency). The Hub warns when a quote would take the holder over it. It
  never blocks.
- **Stated total**: the count and total face value of the live versions a
  node issued, per currency. "Stated" because nobody else checks it.
- **Event log** (`eep_log`): `obligation`'s own list of EEP events. Entries
  are only ever created. The agreements' own log is in `transaction`
  (`event_log`).
- **Derive**: build the log entries from the stored rows, and create the
  missing ones. A repeat creates nothing.
- **Statement part**: the EEP section of `transaction`'s `statement.export`,
  which `obligation.statement-part` builds.

## 1. What E4c does, in one paragraph

E4c finishes the bookkeeping around EEPs. A holder can set a private limit
for the promises it holds from one issuer, and the Hub warns when a quote
would take it over that limit. An issuer's wallet shows the total of the
promises it has outstanding, labelled "stated by you", and shows "in a
redemption" for a promise with an open claim. `obligation` gets its own event
log (`eeplog.list`, `eeplog.rebuild`), derived from the rows it already
keeps. `transaction`'s statement now asks `obligation` for its EEP section,
so the statement lists the promises outstanding at the start and at the end
of the period, and the EEP events that no agreement row already shows.
`obligation.drive` deletes old rows that a stranger or the node itself can
add without end: sent outbox rows, finished demand rows, and coded declines.

## How this is shown to an end user

- Alice holds several promises from Bob. In her wallet, under "Limits for
  promises you hold", she sets "at most ₹500 from Bob".
- Later Bob sends Alice a quote in which he gives her another promise of
  ₹300, while she already holds ₹400 from him. Under the quote, Alice's Hub
  says that she would then hold ₹700 from Bob, which is over her limit of
  ₹500. She can still accept.
- Bob opens his wallet. Above "Earnest effort promises I issued" he sees
  "Promises outstanding, stated by you: 3 promises, ₹900". A promise that a
  buyer is now giving back in a deal shows "in a redemption".
- Alice exports her statement for the month. Its promise section lists the
  promises she held at the start and at the end of the month, and the events
  that no deal row already shows: for example a promise that was split, or
  one that expired.

How a developer can see it work:

- `cargo nextest run -p syneroym-roym-obligation eeplog`: the log derives each
  event once, and a second list or a rebuild adds nothing.
- `cargo nextest run -p syneroym-substrate --test roym_eep_issue_e2e`: two
  nodes issue a promise, both statements list the same position, the issuer's
  stated total counts it, and the holder's limit check reports "over".
- `mise run demo` runs story 81 to the steps where Bob sets a limit on Alice's
  promises from the quote, and Alice's wallet shows her stated total (Q6).

## 2. Points for the owner

### 2.1 Questions

**Answered 2026-12-14: the owner accepted every recommendation below:**
Q1 (a), Q2 (a), Q3 (a), Q4 (a), Q5 (a), Q6 (a), Q7 (a), Q8 (a). The rest of
this plan is written for those answers.

**Q1. When is the event log derived?** OB doc:1122 says: "Every call that
writes a record runs the same derive step as `eeplog.rebuild`". A full
derive reads every row of `eeps` and `held` (there is no index on `ver:` or
`held:` rows, see point 2.2-5). Five of `obligation`'s write paths are wire
calls that a stranger can make (`demand`, `split`, `holdings`, `acknowledge`,
`deliver`). E4b's reviews refused expensive work on such calls (E4b P19,
R15). And nothing reads the log on the deal path (OB-34): only
`eeplog.list`, `statement-part` and the backup read it.

- (a) **Derive on read.** Run the full derive before each `eeplog.list`,
  `eeplog.rebuild`, `obligation.statement-part` and `obligation.export`, and
  in `obligation.drive` only on a run where the cleanup is about to delete a
  row (so a deleted row's entries exist first, D-E4c-8). `recorded_at_secs`
  is the time of the derive that created the entry, which keeps the list
  cursor correct ("an old event appended late is not skipped").
- (b) Append in each write path, plus a full derive in the drive as the
  repair. About 15 write paths each gain a log call; a missed one is a silent
  gap until the next drive. The drive reads all of `eeps` every 60 seconds.
- (c) The design as written: a full derive after every writing call,
  including a stranger's wire call.

**Recommendation: (a).** It reads each row only when someone reads the log,
it has one code path, and the log is still complete whenever it is read.
`transaction` does the same before `eventlog.list` and `statement.export`
(`eventlog_ops.rs:138`, `statement_ops.rs:41`). In `obligation.drive`,
cleanup derives only the demand entries for the due rows of that run (not
the full log), and a failing derive leaves those rows untouched and sets no
`again`. The Deviation is written in the obligations doc.

**Owner answer: (a), 2026-12-14.**

**Q2. When may the drive delete an `out:`/`sent:` pair?** OB-66 says "1 day
after `sent:` exists". But the drive polls a holder's send only while its
`sent:` row exists ([drive.rs:337-340](../../../../crates/roym_obligation/src/app/drive.rs#L337),
[drive.rs:443-446](../../../../crates/roym_obligation/src/app/drive.rs#L443)),
and an issuer's send only while its `eeps` `sent:` row exists
([drive.rs:209-215](../../../../crates/roym_obligation/src/app/drive.rs#L209)).
A demand waits in a mailbox for up to 7 days, and an acknowledgement retries
for up to 30 days. If the pair goes after 1 day, its send is never polled
again: the demand never reaches `delivered`, and no new proof is copied.

- (a) **Delete the pair 1 day after `sent:` exists and once the send it
  serves is final and read** (`is_final(state) && final_read`), or its send
  row no longer exists. A send that is still open keeps its pair. The pair is
  still bounded: every send ends (`delivered`, `given-up`, `rejected` or
  `status-lost`) by its retry time, at most 30 days.
- (b) Delete after 1 day as written, and change both polls to read the
  status of any send whose row has no `out:` row (the send was handed over),
  with `status-lost` when the router no longer knows it.

**Recommendation: (a).** It changes no poll path, which E3 and E4b spent
several review rounds on (E3 P4, P16; E4b P4, P21), and it can never lose a
proof. The Deviation is written in the obligations doc.

**Owner answer: (a), 2026-12-14.**

**Q3. Which events does the statement list?** The struct comment says "one
of the `EepLogEntry` events, except `eep-received` and the demand events"
(OB doc:1170). The text below it says "An EEP given or returned inside an
agreement is already a commitment row of the statement. The section does not
repeat it, and adds the positions and the events that have no agreement (a
split, an expiry)" (OB doc:1186). The two disagree for `eep-issued`,
`eep-returned` and `eep-reinstated`. A reinstatement is never a commitment
row, because a reinstated `eep-return` is a failed commitment, and failed
commitments are not rows (AG doc:946).

- (a) **Leave out every event that a statement row already shows:**
  `eep-issued`, `eep-received` (the issue, seen by the holder) and
  `eep-returned` (the settled `eep-issue` and `eep-return` rows), and the
  demand events. List `eep-reinstated`, `eep-split`, `eep-split-part`,
  `eep-expired`, `eep-caught-up`, `eep-forked`, and `eep-conflict` if Q8 (b)
  is taken.
- (b) The struct comment: list everything except `eep-received` and the
  demand events. `eep-issued` and `eep-returned` then appear twice for the
  issuer, once as a row and once as an event.
- (c) The text: list only events with no agreement. A reinstatement then
  shows nowhere in the statement, except as a position.

**Recommendation: (a).** No event is shown twice, and none is lost (the
settling half and the version carry different signed times, so for an
`eep-return` the row and the event can fall in two adjacent periods; the
position lists still show the change). The Deviation is written in the
obligations doc.

**Owner answer: (a), 2026-12-14.**

**Q4. Where does the limit warning show?** OB doc:606: "When the Hub shows a
quote in which this party receives an `eep-issue` from that issuer, it calls
`limit.check`". Either party may be the receiver. In story 80 the seller
(Bob) writes the quote and receives Alice's promise; in a partial redemption
the issuer writes the quote and the buyer receives the change promise.

- (a) **On the newest open quote card, for whichever party receives an
  `eep-issue`**, in the quote's action area: the line "With this quote you
  would hold ₹A from this person" (netting out any `eep-return` lines this
  party gives back to that issuer in the same quote), "This is over your
  limit of ₹L" when it is, and a small "Set a limit" form. For the quote
  author this shows after sending, while the quote can still be changed with
  "Send a new version".
- (b) Also in the quote form, before the author sends. The form would call
  `limit.check` each time an `eep-issue` row changes.

**Recommendation: (a).** One small code path, the same for both roles, and
the person still sees it before the deal forms. (b) is a backlog row.

**Owner answer: (a), 2026-12-14.**

**Q5. Which size limit applies to `obligation`?** task.md section 1: "A
component with no new record code may grow by at most 40 KB. A component with
new record code may grow by at most 15%." E4c adds no signed record type. It
adds three stored row types (the log entry, the limit, the cleanup index),
seven methods and their `serde_json` paths. E4b2 measured about 172 KB for
the dispatch future alone, which grows with each method. My estimate for
E4c is +90 to +150 KB.

- (a) **Count the new stored rows and their `serde_json` paths as record
  code**: limit +15% of 1,817,034 = 272,555 bytes. Stop and report at +150
  KB.
- (b) Keep +40 KB, and stop at step S3 if the measure is over.

**Recommendation: (a).** 40 KB is not reachable with seven new methods.
`transaction` and `web` stay at +40 KB: they gain only one sibling call and
three route rows.

**Owner answer: (a), 2026-12-14.**

**Q6. The demo.** task.md says "none, unless the plan finds a visible step
worth adding to story 80 (the limit warning)". AGENTS.md's demo close-out
asks for a story step when a viewer can see something new. E4c adds three
visible things: the limit warning, the stated total and the statement's
promise section.

- (a) **Extend story 81** (186 lines), not story 80 (252 lines, near the
  300-line split rule E4b used). In story 81 Bob writes the quote that gives
  him Alice's promise (step "Bob's screen: quote the lesson with Alice's
  promise", `81-roym-eep-demand.spec.ts:88`). Add three steps: Bob sets a
  limit lower than the promise from his quote card and sees the warning;
  after Alice accepts, Alice's wallet shows "stated by you"; Bob's
  statement for this month lists Alice's promise as outstanding at the end.
  About +35 lines.
- (b) No demo; Hub unit tests only.

**Recommendation: (a).**

**Owner answer: (a), 2026-12-14.**

**Q7. When is an unanswered demand row deleted on the issuer's node?** OB-66
deletes "an issuer-side demand row 30 days after its final state". On the
issuer's node a demand row is `received`, `quoted` or `declined`
([issuer.rs:96](../../../../crates/roym_obligation/src/app/demand/issuer.rs#L96),
[:339](../../../../crates/roym_obligation/src/app/demand/issuer.rs#L339),
[decline.rs:164](../../../../crates/roym_obligation/src/app/demand/decline.rs#L164)).
`unanswered` is shown from `answer_by_secs`, and is not final: a late quote
or decline is still allowed (`answered-late`). So a demand that is never
answered is never deleted. The holder of a known version can store a new
one every 7 days per version.

- (a) **Treat `received` as final for the cleanup 30 days after
  `answer_by_secs`.** A late answer is still possible during those 30 days.
  After the row is gone, `demand.answered` answers `demand-unknown`, which
  `transaction` already handles by filing the quote without a price check
  (E4b R5).
- (b) Keep unanswered rows for ever.

**Recommendation: (a).** The log keeps `demand-received` and
`demand-unanswered` for it, and the holder keeps its own signed demand. The
Deviation is written in the obligations doc.

**Owner answer: (a), 2026-12-14.**

**Q8. Two backlog rows that name E4c.**
[deferred-backlog.md:355](../../deferred-backlog.md) "The issuer's wallet has
no `claimed` word" and
[deferred-backlog.md:356](../../deferred-backlog.md) "A `ver:<id>:<v+1>` with
another cause has no log entry".

- (a) **Build both.** The `claimed` word reuses the open-round read that the
  `eep-expired` rule needs anyway (D-E4c-2). The conflict entry is one
  create in `resolve_return` at its `version-superseded` refusal
  ([resolve.rs:91](../../../../crates/roym_obligation/src/app/resolve.rs#L91)),
  with a new event `eep-conflict`. OB doc:887 already says the node "records
  a conflict in its log", but the event list (OB doc:1129) has no name for
  it. This entry is the only one that is not derived: no row records the
  refusal. It rides the backup with the rest of the log (D-E4c-9).
- (b) Build the `claimed` word only. Move the conflict row to TBD: the
  pass already stops with `ended` (E4a Deviations), and no code path makes
  such a version.
- (c) Build neither; move both to E5 or TBD.

**Recommendation: (a).** Both are small, and both rows target this slice. The
`claimed` state applies in order (`closed`, then `claimed`, then `expired`,
then `live`), so an open claim round keeps `claimed` even after
`expires_at_secs`.

**Owner answer: (a), 2026-12-14.**

### 2.2 Points found while reading

1. **`EepPosition.eep_id` is a `u32`**
   ([statement.rs:87](../../../../crates/roym_core/src/statement.rs#L87)).
   EEP ids are strings (`"eep_…"`). The backlog already names it
   ([deferred-backlog.md:350](../../deferred-backlog.md)). E4c makes it a
   `String`, and `EepSection::Available.events` a typed `Vec<EepEvent>` in
   place of `Vec<serde_json::Value>`
   ([statement.rs:108](../../../../crates/roym_core/src/statement.rs#L108)).
   The unit test `eep_section_serializes_to_agreements_doc_json`
   ([statement/tests.rs:477](../../../../crates/roym_core/src/statement/tests.rs#L477))
   changes with it.
2. **`not-available` cannot happen in the Roym app any more.** `transaction`
   declares `depends_on = [... "obligation"]`
   ([roym.toml:85](../../../../crates/roym_core/app/roym.toml#L85)), so a
   deployment without `obligation` fails. E4c keeps the variant (its shape is
   fixed by AG doc:960), and `statement.export` never makes it: a failed call
   is `unavailable` with the reason. The Hub keeps rendering all three
   states ([statement.ts:272-283](../../../../crates/roym_web/ui/src/screens/statement.ts#L272)),
   and the mocked e2e route in `roym-deal.spec.ts:520` keeps its
   `not-available` body. The agreements doc gets a Deviation for AG-30.
3. **Every `transaction` test that calls `statement.export` needs a fake
   `obligation.statement-part`.** `TestHost` panics for a sibling call with
   no handler
   ([testing.rs:564](../../../../crates/roym_core/src/testing.rs#L564)). The
   affected test file is
   [tests/statement.rs](../../../../crates/roym_transaction/src/app/tests/statement.rs)
   (`statement_export_before_and_after_counterparty_files_snapshot` asserts
   `NotAvailable` at :207). The parity harness wires a real `obligation` in
   both builds
   ([helpers.rs:799](../../../../crates/roym_web/tests/dual_build_parity/helpers.rs#L799),
   [:1061](../../../../crates/roym_web/tests/dual_build_parity/helpers.rs#L1061)),
   so scenario 270 now sees `available` with empty lists
   ([statement.rs:309](../../../../crates/roym_web/tests/dual_build_parity/statement.rs#L309)).
   The method shape fixture
   [statement_export.json](../../../../crates/roym_web/tests/method_shapes/statement_export.json)
   changes from `not-available` to the `available` form
   ([shapes_transaction.rs:474](../../../../crates/roym_web/tests/method_contract/shapes_transaction.rs#L474)).
4. **The cleanup must not break the polls** (Q2). The holder's polls skip a
   send with no `sent:` row, and a missing router status deletes `sent:` so
   that the `out:` row is sent again
   ([drive.rs:472-478](../../../../crates/roym_obligation/src/app/drive.rs#L472)).
   So `out:` must be deleted before `sent:`: a crash between the two then
   leaves only `sent:`, which the next run deletes, and never a lone `out:`
   that would be sent again.
5. **The issuer's `sent:` and `out:` rows in `eeps` have no index.** The
   issuer side finds its sends only through the `outbox` index (`pending:`,
   then `poll:`), and `poll_issuer_sends` deletes the `poll:` entry in four
   places: answer row missing
   ([drive.rs:203](../../../../crates/roym_obligation/src/app/drive.rs#L203)),
   answer row not a `SendState`
   ([drive.rs:207](../../../../crates/roym_obligation/src/app/drive.rs#L207)),
   already final and read
   ([drive.rs:211](../../../../crates/roym_obligation/src/app/drive.rs#L211)),
   and after a status read once `final_read` becomes true in
   `apply_issuer_poll_outcome`
   ([drive.rs:278](../../../../crates/roym_obligation/src/app/drive.rs#L278)).
   (`drive.rs:270-272` deletes `sent:` on a missing non-final status so it
   re-enqueues, not `poll:`.) After `poll:` is deleted, nothing names the
   pair. E4c reads `sent:<key>` once at the top of the `poll_issuer_sends`
   loop and routes all four `poll:` deletes through one helper
   `finish_poll`: when `sent:` exists, it writes a `gc:<key>` entry in
   `outbox` before deleting `poll:`; when `sent:` is missing, it deletes
   `poll:` without writing `gc:` (D-E4c-7). The holder side needs no index:
   the drive already reads all of `held` each run
   ([drive.rs:114](../../../../crates/roym_obligation/src/app/drive.rs#L114)).
6. **`DeclineRow` and `HoldingsReqRow` have no indexed field.** `DeclineRow`
   ([store.rs:280](../../../../crates/roym_obligation/src/app/store.rs#L280))
   and `HoldingsReqRow`
   ([store.rs:327](../../../../crates/roym_obligation/src/app/store.rs#L327))
   have no `kind`. `eeps` indexes `kind`
   ([store.rs:628-639](../../../../crates/roym_obligation/src/app/store.rs#L628)),
   and the demand and fork rows already use it (E4b R10, R20). E4c adds
   `kind: "decline"` on `DeclineRow` and `kind: "holdreq"` on
   `HoldingsReqRow`, so the cleanup finds coded declines and holdings
   requests without reading all of `eeps`. Pre-release rule: no migration;
   each field has `#[serde(default)]` only so that an old test row still
   reads.
7. **`eep.list` reads all of `eeps` twice** (`version_rows` and
   `received_acks`,
   [views.rs:140](../../../../crates/roym_obligation/src/app/views.rs#L140),
   [:358](../../../../crates/roym_obligation/src/app/views.rs#L358)). E4c
   adds one shared reader that reads `eeps` once into typed lists (versions,
   forks, claim and free ids, acknowledgements), as `read_held` already does
   for `held`. `eep.list`, the derive, `statement-part`, `outstanding` and
   the claimed word all use it (D-E4c-1). On the wallet screen, `eep.list`
   reads `eeps` once, and `obligation.outstanding` and `limit.list` make
   their own reads (`eeps` and `held`).
8. **The statement's events and the agreement rows.** See Q3.
9. **`ackin:` and `reqsend:` rows are not in the "Rows that grow" table**
   (OB doc:855 to 876). `obligation.acknowledge` stores one
   `ackin:<ack record id>` row per acknowledgement record
   ([wire.rs:200-208](../../../../crates/roym_obligation/src/app/wire.rs#L200)).
   The holder of a known version can sign many acknowledgements of it, each
   with a new record id, limited only by its 60 calls an hour. E4c does not
   change this (it is not an OB-66 row); section 8 adds a backlog row.
   `reqsend:<request>:<chunk>` is bounded by splits (one split per version,
   at most 64 live EEPs per holder) and is kept; `holdreq:` and
   `holdingsend:` are cleaned up by rule 5 (D-E4c-7).
10. **No roymctl command for the EEP log.** `roym transaction eventlog`
    exists
    ([transaction.rs:182](../../../../apps/roymctl/src/commands/roym/transaction.rs#L182)),
    but that file is already 926 lines. A `roym eeplog` command is a backlog
    row; the Hub and the tests show the log.
11. **The developer guide says the statement's EEP section is
    `not-available`**
    ([developer-guide.md:2843](../../../developer-guide.md)). E4c fixes it.
12. **`messages.ts` is 1,264 lines.** The limit warning goes in a new file,
    `deals/eep_limit.ts`; `messages.ts` gains only the call (about 3 lines).

### 2.3 Deviations the implementer writes

Write each in the change doc that owns the design it changes, under its
Deviations section, with the date.

**Obligations doc**, in a block "Different from the design (E4c)":

- The answer to Q1 (derive on read; `recorded_at_secs` is the derive time;
  the drive derives only the due demand rows of that run), and `eep_log` is
  bounded by the number of demands ever received (plus EEP, version and fork
  events) rather than by live rows, because rule 3 deletes demand rows 30
  days after they end while their log entries stay.
- The answer to Q2 (an `out:`/`sent:` pair waits for its send to be final
  and read), and the `gc:` index in `outbox` (point 2.2-5).
- The answer to Q3 (the statement's event list, and that an `eep-return`'s
  settling row and event have different signed times so they can fall in
  different periods while the position lists show the change).
- The answer to Q7 (an unanswered demand row is deleted 30 days after
  `answer_by_secs`), and coded declines are deleted
  `max(answer_by_secs, decline envelope issued_at_secs) + 30 days` after
  signing (a replay of a deleted late demand costs one signature, limited by
  the daily decline cap).
- The answer to Q8 (`eep-conflict`, and the `claimed` state word).
- The "Rows that grow, and their cleanup" table (OB doc:855 to 876) gains
  `holdreq:` and `holdingsend:` (rule 5: deleted 30 days after
  `created_at_secs` once every chunk's send is final and read) and lists
  `reqsend:` (bounded by splits, kept). `HoldingsReqRow` gains
  `kind: "holdreq"` (`#[serde(default)]`).
- A fork entry's id is `<eep_id>:<version>:eep-forked:<other record_id>`:
  one version can have more than one fork row, and the design's id form
  would keep only the first; a rule-5 fork row uses the other record's
  `version` and adds no position when `version != existing_version`.
- `demand-quoted` takes `occurred_at_secs` from the time this node marked
  the demand quoted, not the quote's signing time: the quote record is
  `transaction`'s, and the demand rows keep only the mark time. Demand events
  are not in the statement, so the two nodes' times need not match.
- The holder logs `eep-expired` when the expiry has passed and its latest
  held version is live (D-E4c-2). It cannot see the issuer's claim rounds,
  so a claim taken before the expiry may add `eep-returned` or
  `eep-reinstated` after it.
- `eep_log` is a backup section (D-E4c-9). The design says the log "never
  leaves the node, except in the participant's own statement and backup";
  `transaction` does not export its own log, but `obligation`'s log keeps
  entries of rows the cleanup deleted, which a rebuild cannot make again.
  `obligation.export` derives the log before exporting, so export may write
  missing entries.
- `DeclineRow` has `kind: "decline"` (point 2.2-6).
- `limit.set` with `max_minor: null` removes a limit; `limit.check` takes
  `returning: [{ eep_id, version }]` and subtracts matching latest live held
  versions from that issuer in that currency (so partial redemptions and
  set-offs net out), and counts only the latest held version of each EEP
  (not a holder-side fork's second version, D-E4c-5).
- `statement.export` never stays `not-available` in the Roym app, because
  `transaction` depends on `obligation` (matching the agreements doc's
  Deviation, OB doc:1188).
- Any size or timing difference found while building.

**Agreements doc**, in its Deviations: `statement.export` never answers
`not-available` in the Roym app, because `transaction` depends on
`obligation`; a failed sibling call answers `unavailable` with the error
text as the reason. `EepPosition.eep_id` is a string, and `events` is typed
(`EepEvent`).

**Value exchange doc:** no Deviation row. VX-19, VX-45 and VX-46 get their
Test cells.

## 3. What E4c meets

### 3.1 Criteria, per change doc

**Obligations doc** (task.md, E4c; OB doc:1380).

| Id | What E4c builds | Where | Tests (section 7.1) |
| --- | --- | --- | --- |
| OB-26 | `limit.set`, `.list`, `.check`; the Hub's warning on a quote that gives this party an `eep-issue`; it never blocks | `holding_limit.rs`; `deals/eep_limit.ts` | T14, T31, T29 |
| OB-27 | `obligation.outstanding`; the wallet line "stated by you"; a fork counts both versions | `ledger.rs`; `screens/wallet/limits.ts` | T13, T30, T29 |
| OB-34 | the log, derived once per event; a repeat list or a rebuild adds nothing; nothing on the deal path reads it | `eeplog.rs` | T9, T10, T11 |
| OB-35 | `obligation.statement-part` returns the `available` form; `transaction` puts it in the statement | `statement_part.rs`; `statement_ops.rs` | T12, T23, T28 |
| OB-66 | the five cleanup rules; a person's decline, a version and a fence row are never deleted; a coded decline makes no log entry | `drive/cleanup.rs` | T17 to T21, T10 |

**Value exchange doc:**

| Id | What E4c builds | Tests |
| --- | --- | --- |
| VX-19 | through OB-26 | T14, T31 |
| VX-45, EEP events | through OB-34 | T9, T10 |
| VX-46, the statement's EEP section | through OB-35 | T12, T23, T28, T29 |

**Agreements doc:**

| Id | What E4c builds | Tests |
| --- | --- | --- |
| AG-30 | with the `obligation` sibling, the section is `available` and lists the EEPs outstanding (issued and held) at the start and at the end; a failed call is `unavailable` with the reason; the section is never left out | T7, T23, T28 |

### 3.2 Schema versions

No new signed record type. `obligation`'s backup `SCHEMA_VERSION` stays 1
([app.rs:21](../../../../crates/roym_obligation/src/app.rs#L21)): the new
section `eep_log` is skipped by an import that does not find it, the limit
rows ride the existing `settings` section, and `DeclineRow.kind` and
`HoldingsReqRow.kind` have `#[serde(default)]`. Pre-release rule: no compatibility shim. The
statement's `statement_version` stays 1: its `eeps` shape is the one the
agreements doc fixed; only the placeholder types change (point 2.2-1).

## 4. Behaviour-change audit

Every wire or behaviour change. Everything not listed stays the same.

| # | Change | Who sees it |
| --- | --- | --- |
| A1 | `statement.export` calls `obligation.statement-part` once and answers `eeps` as `available` or `unavailable { reason }`; it no longer answers `not-available` | the Hub's statement screen, roymctl's `roym transaction statement` |
| A2 | `EepPosition.eep_id` is a string; `events` holds typed `EepEvent` objects | statement readers |
| A3 | New local `obligation` methods: `limit.set`, `limit.list`, `limit.check`, `obligation.outstanding`, `obligation.statement-part`, `eeplog.list`, `eeplog.rebuild`. Only `statement-part` is unrouted (its caller is `transaction`) | the Hub, `transaction` |
| A4 | New route rows `limit.`, `eeplog.` and `obligation.outstanding` to `obligation`, all `Owner` | the Hub |
| A5 | `eep.list` and `eep.get` answer `state: "claimed"` for an issued EEP whose latest version is not `closed` and has an open claim round (`closed` → `claimed` → `expired` → `live`, so an open claim stays `claimed` past `expires_at_secs`) | the issuer's Hub; the quote form's "EEP back" list (it lists only `live` items, [form.ts:733](../../../../crates/roym_web/ui/src/quote_form/form.ts#L733), so a claimed EEP drops off it; a second claim would fail anyway) |
| A6 | `obligation.drive` deletes old `out:`/`sent:` pairs, issuer demand rows, coded declines and finished `holdreq:`/`holdingsend:` rows (OB-66), and reports `cleaned` in `DriveOutput` | both roles |
| A7 | `poll_issuer_sends` writes a `gc:` entry in `outbox` before it deletes a `poll:` entry when a `sent:` row exists (all four `poll:` delete branches) | the issuer |
| A8 | `DeclineRow` gains `kind: "decline"` and `HoldingsReqRow` gains `kind: "holdreq"` | the issuer's `eeps` |
| A9 | `obligation.export` derives missing `eep_log` entries (so export may write rows) and adds a new section `eep_log`; `obligation.import` puts its rows and rebuilds `gc:` entries | backup and restore |
| A10 | `resolve-return` appends an `eep-conflict` log entry at its `version-superseded` refusal (Q8 (a)) | the issuer's log |
| A11 | `transaction`'s `eventlog.list` uses the paging helper moved to `roym_core::eventlog` (same output) | none |
| A12 | Hub: the wallet's stated total, "Limits for promises you hold", the `claimed` word; the limit notice on an open quote; the statement's promise section | end user |
| A13 | Demo story 81 gains three steps (Q6 (a)) | demo |

Not changed: the wire table (`WIRE_REACHABLE` keeps its five rows,
[api.rs:34-40](../../../../crates/roym_obligation/src/api.rs#L34)); the issue,
claim, resolve, demand, split and holdings paths (except A10); the deal
core; `enqueue` and `queued-status`; every other Roym service; the card
table; the statement's rows, `open_at_end` and totals.

## 5. Decisions this plan makes

### D-E4c-1. One reader for each collection

New module `crates/roym_obligation/src/app/ledger.rs`. It reads a
collection once and splits the rows by id prefix, as `read_held` does
([drive.rs:114-152](../../../../crates/roym_obligation/src/app/drive.rs#L114)).

```rust
/// The rows of `eeps` the log, the statement part, the total and the views
/// read, from one pass over the collection.
pub(crate) struct IssuerRows {
    pub(crate) versions: Vec<VersionRow>,          // `ver:`
    pub(crate) forks: Vec<ForkRow>,                // `fork:`
    pub(crate) received_acks: Vec<ReceivedAckRow>, // `ackin:`
    pub(crate) open_rounds: BTreeSet<(String, u32)>, // (eep_id, version) with a `claim:` and no `free:`
    pub(crate) demands: Vec<(String, IssuerDemandRow)>, // `dmd:`
    pub(crate) declines: Vec<(String, DeclineRow)>,      // `decline:`
}

pub(crate) struct HolderRows {
    pub(crate) versions: Vec<HeldRow>,                    // `held:`
    pub(crate) forks: Vec<ForkRow>,                       // `fork:`
    pub(crate) demands: Vec<(String, HolderDemandRow)>,   // `demand:`
}

pub(crate) async fn read_issuer_rows<H: AppHost>(host: &H) -> Reply<IssuerRows>;
pub(crate) async fn read_holder_rows<H: AppHost>(host: &H) -> Reply<HolderRows>;
/// The rows `limit.check` needs: the `held:` rows of one issuer, through the
/// `issuer_did` index.
pub(crate) async fn held_from<H: AppHost>(host: &H, issuer_did: &str) -> Reply<Vec<HeldRow>>;
```

`open_rounds` is built from the ids alone: `claim:<id>:<v>:<r>` minus
`free:<id>:<v>:<r>`. A confirmed round stays open until its version is
closed, because `confirmed:` does not free it (E4a). Reuse
`parse_claim_suffix`
([drive.rs:626](../../../../crates/roym_obligation/src/app/drive.rs#L626))
by moving it to `ledger.rs`.

`views::list` and `views::get` switch to `read_issuer_rows`, so `eeps` is
read once per `eep.list` call (not twice as before; on the wallet screen as
a whole, `obligation.outstanding` also calls `read_issuer_rows` and
`limit.list` reads `held`, point 2.2-7). `held_from` reads through the
`issuer_did` index on `held` and keeps only rows whose id starts with
`held:` (ignoring `demand:`, `split:` and `holdings:` rows that share the
index). The issuer state word follows `closed` → `claimed` (open claim
round on the latest version) → `expired` → `live`, so an open claim round
keeps `claimed` past `expires_at_secs`. The views output is the same,
except A5.

### D-E4c-2. The log: types and the derive table

New pure module `crates/roym_core/src/eep/log.rs` (tests in
`eep/log/tests.rs`). `eep.rs` gains only `pub mod log;`.

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EepLogEvent {
    EepIssued, EepReceived, EepReturned, EepReinstated, EepSplit, EepSplitPart,
    EepExpired, EepCaughtUp, EepForked, EepConflict,
    DemandSent, DemandReceived, DemandDeclined, DemandQuoted, DemandUnanswered,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EepLogEntry {
    pub id: String,
    pub occurred_at_secs: u64,
    pub recorded_at_secs: u64,
    pub event: EepLogEvent,
    pub role: EepRole,                 // reuse `statement::EepRole`
    pub eep_id: String,
    pub version: u32,
    pub counterparty_did: String,
    pub currency: String,
    pub face_value_minor: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agreement: Option<String>,
    pub records: Vec<String>,
}
```

The derive takes plain facts, so it has no host and no I/O:

```rust
pub struct VersionFact<'a> {
    pub record_id: &'a str,
    pub issued_at_secs: u64,
    pub payload: &'a EepPayload,
    pub caught_up: bool,          // always false on the holder side
}
pub struct ForkFact<'a> { pub existing_record_id: &'a str, pub other: VersionFact<'a> }
pub struct DemandFact<'a> {
    pub demand_record_id: &'a str,
    pub signed_at_secs: u64,      // the demand envelope's issued_at_secs
    pub eep_id: &'a str, pub version: u32,
    pub counterparty_did: &'a str, pub currency: &'a str, pub face_value_minor: i64,
    pub answer_by_secs: u64,
    pub answer: Option<DemandAnswerFact<'a>>,
}
pub struct DemandAnswerFact<'a> {
    pub quoted: bool,             // false: a person's decline
    pub record_id: &'a str,       // the quote (the agreement id) or the decline
    pub at_secs: u64,
}
pub struct LogFacts<'a> {
    pub role: EepRole,
    pub versions: Vec<VersionFact<'a>>,
    pub forks: Vec<ForkFact<'a>>,
    pub open_rounds: &'a BTreeSet<(String, u32)>, // empty on the holder side
    pub demands: Vec<DemandFact<'a>>,
}

/// Every entry the facts imply, with `recorded_at_secs = 0`. The service
/// creates the ones whose id it does not have yet.
#[must_use]
pub fn derive(facts: &LogFacts<'_>, now_secs: u64) -> Vec<EepLogEntry>;
```

The derive table. `role` is the node's role; `counterparty_did` is the
holder seen from the issuer and the issuer seen from the holder; `currency`
and `face_value_minor` come from the version (or, for a demand, from the
demanded version).

| Source | Event | `occurred_at_secs` | `agreement` | `records` | `id` |
| --- | --- | --- | --- | --- | --- |
| a version, `caught_up` | `eep-caught-up` | its `issued_at_secs` | the cause's agreement, if any | its record id | `<eep_id>:<v>:eep-caught-up` |
| a version, cause `issued` | issuer `eep-issued`; holder `eep-received` | same | `cause.agreement` | same | `<eep_id>:<v>:<event>` |
| cause `returned` | `eep-returned` | same | `cause.agreement` | same | same form |
| cause `reinstated` | `eep-reinstated` | same | `cause.agreement` | same | same form |
| cause `split` (closing) | `eep-split` | same | none | same | same form |
| cause `split-part` | `eep-split-part` | same | none | same | same form |
| the latest version is live, `expires_at_secs <= now`, and (issuer only) `(eep_id, v)` is not in `open_rounds` | `eep-expired` | `expires_at_secs` | none | the latest version's record id | `<eep_id>:<v>:eep-expired` |
| a fork row | `eep-forked` | the other version's `issued_at_secs` | none | existing, other | `<eep_id>:<v>:eep-forked:<other record_id>` |
| issuer: a demand row | `demand-received` | `signed_at_secs` | none | the demand | `<demand record_id>:demand-received` |
| holder: a demand row | `demand-sent` | `signed_at_secs` | none | the demand | `<demand record_id>:demand-sent` |
| a demand with a quote answer | `demand-quoted` | `answer.at_secs` | the quote's record id | demand, quote | `<demand record_id>:demand-quoted` |
| a demand with a person's decline | `demand-declined` | `answer.at_secs` | none | demand, decline | `<demand record_id>:demand-declined` |
| a demand with no answer and `now >= answer_by_secs` | `demand-unanswered` | `answer_by_secs` | none | the demand | `<demand record_id>:demand-unanswered` |

- A coded decline makes no entry, and a demand that only got one makes no
  issuer entry, because the issuer stores no demand row for it (OB doc:1122).
  On the holder's side the demand row exists (the person made it), so it
  makes `demand-sent`; its coded decline makes no entry.
- Which facts the service passes: the issuer's `DemandFact.answer` is the
  `quote_record_id` and `answered_at_secs` of a `quoted` row, or a person's
  `DeclineRow` (`coded == false`) of a `declined` row (its record id from
  the envelope, its `issued_at_secs` as `at_secs`). The holder's comes from
  `HolderDemandRow.answer`: kind `quote`, or kind `decline` whose decline
  payload has no `code`.
- A fork row's `version` in `eep-forked` is the fork row's `version` (the
  other record's version, which differs from `existing_version` for a rule-5
  row), and its id is `<eep_id>:<version>:eep-forked:<other record_id>`.
- `eep-conflict` is not in this table: it has no source row (D-E4c-4).
- The derive sorts its output by id, so a test can compare whole lists.

### D-E4c-3. The log in `obligation`

New module `crates/roym_obligation/src/app/eeplog.rs` (tests in
`eeplog/tests.rs`).

- Collection `eep_log`, indexes `recorded_at_secs` and `occurred_at_secs`
  (`IndexType::Numeric`), as `transaction` indexes `event_log`
  ([app.rs:424](../../../../crates/roym_transaction/src/app.rs#L424)).
  `ensure_eep_log` goes in `store.rs` beside the other `ensure_*`.
- `derive_all(host, now) -> Reply<u32>`: `read_issuer_rows`,
  `read_holder_rows`, `signing::owner_did`; builds two `LogFacts` (issuer and
  holder) and calls `eep::log::derive` on each; reads existing entry ids once
  with `paging::filter_map(host, EEP_LOG, None, |row| Some(row.id))` without
  parsing payloads (`paging` has no field projection, so transferring payloads
  across the host boundary is accepted for now); creates the missing entries
  with `recorded_at_secs = now`, in batches of at most 200 rows
  (`MAX_BATCH_SIZE`,
  [sqlite.rs:25](../../../../crates/data_db/src/sqlite.rs#L25)). If a batch
  answers that a row exists (another derive won the race), it creates that
  batch's entries one by one and skips the existing ones. Returns the count
  made.
- `derive_demand_entries(host, due_demands, now) -> Reply<()>`: bounded
  helper used by `drive/cleanup.rs` (D-E4c-7). It takes only the due
  `IssuerDemandRow`s for that run (at most `MAX_CLEANED`) plus any matching
  person `DeclineRow`s, builds `LogFacts` for those demands alone, calls
  `eep::log::derive`, and creates any missing entries (checking/skipping
  existing ids without reading all of `eeps`, `held` or `eep_log`).
- `eeplog.list { after?: { recorded_at_secs, id }, limit? }`: `derive_all`,
  then the same page as `eventlog.list`, on `eep_log`. Output
  `{ entries, next? }`.
- `eeplog.rebuild {}`: `derive_all`, output `{ made }`.
- **The paging helper is shared, not copied.** Move `EventLogCursor`, the
  cursor filter, `drop_before_cursor` and `compute_next`
  ([eventlog_ops.rs:24-28](../../../../crates/roym_transaction/src/app/eventlog_ops.rs#L24),
  [:144-180](../../../../crates/roym_transaction/src/app/eventlog_ops.rs#L144))
  into `roym_core::eventlog` as:

  ```rust
  pub trait LogRow { fn recorded_at_secs(&self) -> u64; fn row_id(&self) -> &str; }
  pub fn page<T: LogRow>(rows: Vec<T>, after: Option<&EventLogCursor>, limit: u32)
      -> (Vec<T>, Option<EventLogCursor>);
  pub fn cursor_filter(after: Option<&EventLogCursor>) -> Option<String>;
  ```

  `EventLogEntry` and `EepLogEntry` implement `LogRow`. `transaction`'s
  `list_at` keeps its output. Its tests do not change.
- **Nothing on the deal path reads the log** (OB-34). Only `eeplog.rs`,
  `statement_part.rs`, `backup.rs`, `resolve.rs` (the conflict create,
  D-E4c-4), `drive/cleanup.rs` (the bounded demand derive before a delete),
  `store.rs` (`EEP_LOG` and `ensure_eep_log`) and `app.rs` (if it references
  `eeplog::` for dispatch) name `EEP_LOG` or call `eeplog::`. Test T11
  checks this by reading the crate's sources.

### D-E4c-4. The conflict entry (Q8 (a))

At [resolve.rs:91](../../../../crates/roym_obligation/src/app/resolve.rs#L91),
before it answers `version-superseded`, `resolve_return` creates one entry:
event `eep-conflict`, role issuer, version `next_version`, `occurred_at_secs`
the stored v+1's `issued_at_secs`, `agreement` the input's agreement,
`records` [the stored v+1's record id], id
`<eep_id>:<next_version>:eep-conflict`. A repeat is a no-op (unique id). A
failed create is ignored: the refusal is the answer that matters, and the
entry is information only. `eep-conflict` joins the statement's events under
Q3 (a).

### D-E4c-5. The per-issuer limit

New module `crates/roym_obligation/src/app/holding_limit.rs` (tests in
`holding_limit/tests.rs`). The name keeps it apart from `limits.rs`, which
holds the wire rate limits.

- Row `limit:<issuer_did>:<currency>` in `settings`:
  `LimitRow { issuer_did, currency, max_minor: i64, set_at_secs: u64 }`. The
  `settings` section of the backup already carries it
  ([backup.rs:58-69](../../../../crates/roym_obligation/src/app/backup.rs#L58)).
- `limit.set { issuer_did, currency, max_minor: i64 | null } -> {}`.
  Refuses `limit-invalid` when `issuer_did` fails `person::is_did_key`, is
  this node's owner, `currency` fails `money::is_currency_shape`
  ([money.rs:40](../../../../crates/roym_core/src/money.rs#L40)), or
  `max_minor` is below 0 or above `MAX_SAFE_INTEGER`. `null` deletes the
  row.
- `limit.list {} -> { limits: [{ issuer_did, currency, max_minor, held_minor }] }`,
  sorted by issuer, then currency.
- `limit.check { issuer_did, currency, add_minor, returning? } -> { held_minor, projected_minor, limit_minor?, over }`.
  `returning` (`#[serde(default)] Vec<LimitReturnItem>`, where
  `LimitReturnItem { eep_id, version }`) lists the EEPs the party returns in
  the same quote. `held_minor` is the sum of the face values of the latest
  live version of each EEP this node holds from that issuer in that currency
  (`held_from`, then the holder positions of D-E4c-6 at now). A holder-side
  fork's second version is not counted: it is one promise the holder holds,
  signed twice. For each unique `eep_id` in `returning` whose `(eep_id,
  version)` matches one of those counted latest live held versions, subtract
  its face value once (`returned_minor`); any unknown, not-held, non-latest,
  closed/expired, other-issuer or other-currency entry is ignored.
  `projected_checked = (held_minor - returned_minor).checked_add(add_minor)`,
  `projected_minor = projected_checked.unwrap_or(i64::MAX)`, and
  `over = limit_minor.is_some_and(|l| projected_checked.is_none_or(|p| p > l))`.
  `add_minor` below 0 refuses `limit-invalid`.

### D-E4c-6. Positions, the stated total and the statement part

Pure, in `roym_core::eep::log`:

```rust
pub struct PositionSource<'a> {
    pub record_id: &'a str,
    pub issued_at_secs: u64,
    pub payload: &'a EepPayload,
}

pub struct ForkPositionSource<'a> {
    pub source: PositionSource<'a>,
    pub existing_version: u32,
}

/// The positions of one role at a time: the latest version signed before
/// `existed_before` is live and its expiry is after `alive_at`; the node is
/// the issuer (role issuer) or the version's holder (role holder). Each
/// fork's other version that has `version == existing_version` and meets
/// the same rules adds a position, once per record id (rule-5 stale rows are
/// excluded).
#[must_use]
pub fn positions(
    role: EepRole,
    owner_did: &str,
    versions: &[PositionSource<'_>],
    forks: &[ForkPositionSource<'_>],
    existed_before: u64,
    alive_at: u64,
) -> Vec<EepPosition>;

/// The statement's events: entries with `occurred_at_secs` in
/// `[from_secs, to_secs)` whose event Q3 keeps, sorted by time, then id.
#[must_use]
pub fn statement_events(entries: &[EepLogEntry], from_secs: u64, to_secs: u64) -> Vec<EepEvent>;
```

The statement passes `existed_before = alive_at = T`, as OB doc:1177 to 1184
says. A read "now" (the stated total, the limit) passes
`existed_before = now + 1` and `alive_at = now`, so a version signed in this
second counts and an EEP that expires at `now` does not (the same edge as
`state_word`,
[obligation.rs:610-618](../../../../crates/roym_core/src/method/obligation.rs#L610)).

**`obligation.outstanding {} -> { totals: [{ currency, count, total_minor }] }`**
(new module `statement_part.rs` holds it with the statement part): issuer
positions now, forks included, grouped by currency, sorted by currency. A sum
over `MAX_SAFE_INTEGER` refuses `statement-total-overflow`, as the statement
does ([statement.rs:296-301](../../../../crates/roym_core/src/statement.rs#L296)).

**`obligation.statement-part { from_secs, to_secs } -> StatementPart`**:

```rust
pub struct StatementPart {          // in roym_core::statement
    pub outstanding_at_start: Vec<EepPosition>,
    pub outstanding_at_end: Vec<EepPosition>,
    pub events: Vec<EepEvent>,
}
pub struct EepEvent {               // in roym_core::statement
    pub occurred_at_secs: u64,
    pub event: EepLogEvent,
    pub role: EepRole,
    pub eep_id: String, pub version: u32,
    pub counterparty_did: String, pub currency: String, pub face_value_minor: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agreement: Option<String>,
    pub records: Vec<String>,
}
```

It refuses `bad-period` for `from_secs >= to_secs`. It runs `derive_all`,
reads both row sets once, builds the issuer and holder positions at
`from_secs` and at `to_secs` (both roles in one list, issuer first, then by
`eep_id` and `version`), and reads the entries with
`{"occurred_at_secs": {"$gte": from, "$lt": to}}` (the data layer has both
operators, [filter.rs:280-281](../../../../crates/data_db/src/filter.rs#L280)).

`EepSection::Available` becomes
`{ outstanding_at_start: Vec<EepPosition>, outstanding_at_end: Vec<EepPosition>, events: Vec<EepEvent> }`;
`EepPosition.eep_id` becomes `String`. `EepRole` stays where it is.

**`transaction`.** In
[statement_ops.rs](../../../../crates/roym_transaction/src/app/statement_ops.rs),
after `build` (:65), one call
`call_sibling::<_, StatementPartInput, StatementPart>(host, services::OBLIGATION, "obligation.statement-part", …)`.
`Ok(part)` sets `eeps = EepSection::Available { … }`; `Err(e)` sets
`EepSection::Unavailable { reason: e.to_string() }`. `build` keeps setting
`NotAvailable` (it has no host); `export_at` replaces it. The statement never
fails because of this call.

The input and output types go in a new file
`crates/roym_core/src/method/obligation/ledger.rs` (the method file is 618
lines), re-exported from `method/obligation.rs` by name.

### D-E4c-7. The cleanup (OB-66)

New module `crates/roym_obligation/src/app/drive/cleanup.rs` (tests in
`drive/tests/cleanup.rs`, declared from `drive/tests.rs`).
`drive` calls it once, after `lapse_claims`, and adds its count to a new
field `DriveOutput.cleaned` and its "stopped by the bound" flag to `again`.
Bound: `MAX_CLEANED = 200` deleted rows per run, over all five rules.

1. **Holder `out:`/`sent:` pairs in `held`.** From the `HeldRows` the drive
   already read: `held.sent` changes from ids to `(id, SentRow)`. A pair is
   due when `sent_at_secs + 86_400 <= now` and its idempotency key is not
   the key of an `ack:`, `demand:`, `split:` or `holdings:` row whose send is
   not final and read (Q2 (a)). Delete `out:<key>` first, then `sent:<key>`
   (point 2.2-4). A `sent:` row with no `out:` row is due by the same rule.
2. **Issuer `out:`/`sent:` pairs in `eeps`.** New `outbox` entry
   `gc:<key>` = `GcRow { collection: String, sent_at_secs: u64 }`.
   `poll_issuer_sends` reads `sent:<key>` once at the top of the loop body
   and routes all four `poll:` delete branches (`drive.rs:203` answer row
   missing, `:207` not a send, `:211` already final and read, and `:278` in
   `apply_issuer_poll_outcome` once `final_read` becomes true) through one
   helper `finish_poll(host, poll_id, key, sent_at_secs)`: when `sent:`
   exists (`Some(sent_at_secs)`), it writes `gc:<key>` before deleting
   `poll_id`; when `sent:` is missing, it deletes `poll_id` without writing
   `gc:`. `read_outbox` collects `gc:` entries
   ([outbox.rs:35](../../../../crates/roym_obligation/src/app/drive/outbox.rs#L35)).
   A `gc:` entry is due when `sent_at_secs + 86_400 <= now`: delete `out:`,
   then `sent:` in its collection, then the `gc:` entry.
3. **Issuer demand rows** (`kind = "demand"` in `eeps`). Due when `state` is
   `quoted` or `declined` and `answered_at_secs + 30 days <= now`, or `state`
   is `received` and `answer_by_secs + 30 days <= now` (Q7 (a)).
4. **Coded declines** (`kind = "decline"` in `eeps`, `coded == true`). Due
   when `max(answer_by_secs, decline_issued_at_secs) + 30 days <= now`
   (`decline_issued_at_secs` from `Envelope::from_json(&row.envelope)`,
   falling back to `answer_by_secs`). Delete `decline:<demand id>` and
   `declrec:<decline record id>` (the record id from the envelope). A
   person's decline (`coded == false`) is never deleted.
5. **Issuer holdings requests** (`kind = "holdreq"` in `eeps`). Due when
   `created_at_secs + 30 days <= now` and every chunk row
   `holdingsend:<request>:<1..=chunks>` (`chunks =
   version_count.div_ceil(MAX_RECORDS)`) is either missing or has
   `is_final(&send.state) && send.final_read`. Delete the `holdingsend:`
   rows first, then `holdreq:<request>` last.

**Derive before delete.** When rule 3 has due rows, the cleanup takes up to
its remaining `MAX_CLEANED` budget of them and calls
`eeplog::derive_demand_entries` once in that run, before deleting those rows,
so each row's `demand-received`, `demand-quoted`, `demand-declined` and
`demand-unanswered` entries exist. If `derive_demand_entries` fails, rule 3
deletes nothing on this run and sets no `again`. Rules 1, 2, 4 and 5 delete
nothing the log derives from (a coded decline makes no entry).

**Never deleted:** `ver:`, `fork:`, `claim:`, `free:`, `confirmed:`,
`key:`, `req:`, `reqsend:`, `held:`, `ack:` and a person's `decline:`. T20
checks them.

**Errors.** A cleanup error (in derive or delete) ends the cleanup for this
run with no `again` (the next normal run tries again) and never changes the
drive's result for the earlier steps (E4b R22).

### D-E4c-8. Constants

In `drive/cleanup.rs`: `MAX_CLEANED = 200`, `SENT_KEEP_SECS = 86_400`,
`ANSWERED_KEEP_SECS = 30 * 86_400`. No other new constant.

### D-E4c-9. Backup

- **Export:** `eeplog::derive_all` first, then `eep_log` joins
  `collect_sections` as `SECTION_EEP_LOG = "eep_log"`
  ([backup.rs:53-56](../../../../crates/roym_obligation/src/app/backup.rs#L53)).
- **Import:** `ensure_eep_log`, then `(SECTION_EEP_LOG, EEP_LOG)` joins the
  section loop ([backup.rs:109-121](../../../../crates/roym_obligation/src/app/backup.rs#L109)).
  A bundle with no `eep_log` section imports as before; the next read
  derives the log.
- **`rebuild_outbox`** ([backup.rs:163](../../../../crates/roym_obligation/src/app/backup.rs#L163))
  writes a `gc:` entry for each `sent:` key in `eeps` whose send row is final
  and read, or has no send row. A `sent:` key whose send is open gets its
  `poll:` entry as today.

### D-E4c-10. The Hub

- **Routes** ([router.rs:24-77](../../../../crates/roym_core/src/router.rs#L24)):
  `("limit.", OBLIGATION, Owner)`, `("eeplog.", OBLIGATION, Owner)`,
  `("obligation.outstanding", OBLIGATION, Owner)`. The router test
  `obligation_local_methods_are_not_routable_and_person_methods_are` (:305)
  adds `obligation.statement-part` to the "not routable" list and the five
  routed names to the other.
- **Wallet**
  ([wallet.ts:193-223](../../../../crates/roym_web/ui/src/screens/wallet.ts#L193)):
  a new file `screens/wallet/limits.ts` with
  `renderStatedTotal(container)` (calls `obligation.outstanding`; shows one
  line per currency, "Promises outstanding, stated by you: {count}, {amount}";
  nothing when the list is empty or when the call fails, without blanking the
  wallet) and `renderLimits(container, held)`
  (calls `limit.list`; one row per limit with "Change" and "Remove"; an
  "Add a limit" row for each issuer of a held promise with no limit; if
  `limit.list` fails, renders nothing or an inline section note without
  blanking the wallet).
  `STATE_WORDS` gains `claimed` → `eep-state-claimed` ("in a redemption").
- **The limit notice on a quote** (Q4 (a)): new file `deals/eep_limit.ts`,
  `eepLimitNotice(card: CardRow, myDid: string): HTMLElement | null`. It
  returns `null` when the shown quote has no `eep-issue` whose receiver is
  this party. Else it sums the face values of those `eep-issue` lines per
  (issuer, currency) (`c.eep.face_value_minor`, the giver's DID from
  `quote_author_did` or `counterparty_did`), collects any `eep-return` lines
  in the same quote whose giver is this party and whose receiver (the other
  party in the quote, i.e. the issuer) matches that `issuer_did` as
  `returning: [{ eep_id, version }]`, and calls `limit.check`. On success it
  renders "With this quote you would hold {projected_minor} from this person",
  and "This is over your limit of {limit}" with the class `quote-limit-over`
  when `over`. A "Set a limit" button opens an amount input and calls
  `limit.set`, then checks again. If `limit.check` fails, `eepLimitNotice`
  renders nothing (never breaks `renderQuoteActions` or the card).
  `renderQuoteActions`
  ([messages.ts:1120-1149](../../../../crates/roym_web/ui/src/screens/messages.ts#L1120))
  appends it for the counterparty and for the author, only on the newest
  quote that is not ended.
- **Statement**: a new file `screens/statement_eeps.ts` renders the
  `available` form: two lists ("At the start", "At the end"), each row with
  the role, the counterparty, the face value and the expiry, and the events
  list with the date, the event word and the face value. `renderStatementEep`
  ([statement.ts:272](../../../../crates/roym_web/ui/src/screens/statement.ts#L272))
  calls it for `available`. The CSV stays one line per commitment row
  (AG doc:948); the JSON download already carries the whole section.
- **Strings.** Reuse existing words where they fit, to keep the Hindi
  catalog inside +1 KB: the role lists reuse `eep-wallet-held` and
  `eep-wallet-issued`; the event words reuse `eep-cause-split`,
  `eep-cause-split-part`, `wallet-eep-cause-given-back`, `eep-state-expired`
  and `wallet-eep-fork`. New: the stated total, the limits section (title,
  add, change, remove, save, "no limit"), the quote notice (two lines), the
  start and end titles, `eep-state-claimed`, "caught up" and "conflict".
  About 15 new strings. Fallback if the gzipped Hindi catalog grows over
  +1 KB: merge the two quote-notice lines into one string with a
  placeholder, and map `eep-caught-up` and `eep-conflict` in the statement
  list to a shared existing word.

### D-E4c-11. Demo (Q6 (a))

In `81-roym-eep-demand.spec.ts`, after the step at :88 (Bob's quote with
Alice's promise):

1. "Bob's screen: set a limit on Alice's promises from the quote" — Bob's
   own quote card shows the notice; Bob sets a limit below the face value;
   the notice shows "over your limit".
2. After Alice accepts (the step at :112): "Alice's wallet shows the total
   she stated" — the "stated by you" line counts the new promise.
3. "Bob's statement lists Alice's promise" — Bob opens the statement for
   this month; the promise section lists Alice's promise at the end.

## 6. Step-by-step changes

Each step builds, and its tests pass, before the next starts. Run
`mise run build:roym` before any parity run. Every step that adds an
`obligation` method updates `contract.rs`
([contract.rs:69-101](../../../../crates/roym_web/tests/method_contract/contract.rs#L69):
`table.len()` from 31 to 38 at the end, and the unrouted list gains
`obligation.statement-part`), the router test, and runs
`cargo nextest run -p syneroym-roym-web --test method_contract`.

**S0. Checks before code.** On the branch tip, paste in the first commit
message:
- the component sizes at the base (section 7.4), from one build folder;
- `rg -n 'eep_id: 1\b|EepSection::|EepPosition' crates --type rust` (the
  places point 2.2-1 changes);
- `rg -n 'statement.export' crates --type rust` (every test that now needs
  the fake of point 2.2-3, plus `dual_build_parity/statement.rs` scenario 277
  — verify `signing::owner_did` works without `enrol_signing(&h,
  "obligation")` because `configure_service_registry` sets `owner_did` for
  all services — and `roym_statement_e2e.rs:87-90`).

**S1. `roym_core`: types and pure rules.** `statement.rs`: `EepPosition.eep_id:
String`, `EepEvent`, `StatementPart`, typed `events`. `eep/log.rs`:
`EepLogEvent`, `EepLogEntry`, the facts, `derive`, `positions`,
`statement_events`. `eventlog.rs`: `LogRow`, `page`, `cursor_filter`,
`EventLogCursor` (moved), and `transaction`'s `list_at` uses them.
`method/obligation/ledger.rs`: the I/O types of the seven methods. Tests: T1
to T8.

**S2. `obligation`: the readers, the claimed word, the total and the limit.**
`ledger.rs` (D-E4c-1), the views switch, `state: "claimed"`,
`obligation.outstanding`, `holding_limit.rs` and its three methods, route
rows. Tests: T13 to T15.

**S3. `obligation`: the log.** `ensure_eep_log`, `eeplog.rs`, the two
methods, the conflict entry, the backup section. Tests: T9 to T11, T16, T22
(log part).

**S4. `obligation`: the statement part.** `statement_part.rs`. Test: T12.

**S5. `transaction`: the statement calls the part.** D-E4c-6 in
`statement_ops.rs`; a `fake_statement_part(host, answer)` helper in
`tests/statement.rs`; update the `depends_on` comment above
`[services.transaction]` in
[roym.toml:78-84](../../../../crates/roym_core/app/roym.toml#L78) to name
`statement-part`; the parity scenario 270 assertion and check scenario 277
(10-second assert) and `roym_statement_e2e.rs`; the shape fixture
(`UPDATE_METHOD_SHAPES=1`, then review the diff). Tests: T23, T24, T27.

**S6. `obligation`: the cleanup.** `DeclineRow.kind`, `HoldingsReqRow.kind`,
`gc:` entries (`finish_poll` helper on all four `poll:` delete branches in
`poll_issuer_sends`, `read_outbox`, `rebuild_outbox`), `drive/cleanup.rs`
(rules 1 to 5 and bounded `derive_demand_entries`), `DriveOutput.cleaned`.
Tests: T17 to T21, T22 (`gc:` part).

**S7. Parity and substrate.** `dual_build_parity/eep_log.rs` (reuse
`a_peer_eep_quote`, `form_an_agreement_as_holder` and `peer_eep_version` from
[eep_issue.rs](../../../../crates/roym_web/tests/dual_build_parity/eep_issue.rs);
make them `pub(super)`). The two-node test in `roym_eep_issue_e2e.rs`
(keep `common/roym.rs` unchanged; put any new T29 helper in
`roym_eep_issue_e2e.rs`). Tests: T28, T29.

**S8. Hub.** D-E4c-10 (including failure handling and Hindi catalog
fallback). Tests: T30 to T33. Measure the Hub sizes.

**S9. Demo, docs, close.** D-E4c-11; `mise run demo`; the Deviations of
section 2.3 (including the `roym-obligations` `not-available` and
rows-that-grow additions); the Test cells of section 3.1; the living docs of
section 9 (including `roym.toml`); the backlog rows of section 8; the
component sizes; `cargo xtask check-duplication`, `check-lint-suppressions`
and `check-file-lengths` (lower a baseline when a gate reports an
improvement); `cargo dupes report` over the changed files; `mise run verify`
in the background, with no `--skip`. status.md: append the evidence to the
E4c row; never replace it.

## 7. Tests and checks

### 7.1 Tests

**`roym_core`** (`eep/log/tests.rs`, `statement/tests.rs`,
`eventlog/tests.rs`):

- T1 `derive_names_each_version_by_its_cause_for_both_roles`: one version per
  cause and role gives the event, id, `occurred_at_secs`, `agreement`,
  `counterparty_did` and `records` of the D-E4c-2 table; `caught_up` wins
  over the cause.
- T2 `expired_waits_for_a_free_claim_on_the_issuer`: an issuer EEP past its
  expiry with an open round gives no `eep-expired`; with the round freed it
  gives one at `expires_at_secs`; a closed latest version gives none; the
  holder gives one with no round check.
- T3 `two_forks_of_one_version_give_two_entries`: includes a rule-5 fork row
  (`version != existing_version`, logged once with the other record's
  `version`).
- T4 `demand_events_follow_the_answer`: sent or received, quoted, a person's
  decline, unanswered at `answer_by_secs`; a coded decline gives nothing; a
  late quote gives both `demand-unanswered` and `demand-quoted`.
- T5 `positions_follow_the_four_rules_and_count_both_fork_versions`: a
  version signed at T is not outstanding at T; an expiry at T is not; a
  closed latest version is not; a version whose holder is another DID is not
  a holder position; a fork's other version is a second position once when
  `version == existing_version`, and a rule-5 stale fork adds no position.
- T6 `statement_events_keep_only_what_no_row_shows`: the Q3 (a) filter and
  the `[from, to)` edges.
- T7 `eep_section_serializes_to_agreements_doc_json` (changed): `eep_id` a
  string, a typed event.
- T8 `page_keeps_the_eventlog_cursor_rules`: the moved helper, the same cases
  as `transaction`'s list tests; those tests keep passing unchanged.

**`obligation`** (service tests on the shared `TestHost`):

- T9 `a_second_list_and_a_rebuild_add_no_entry` (OB-34): `eeplog.list`
  twice, then `eeplog.rebuild`; the same ids, `made == 0`; the cursor pages
  through 3 entries with `limit: 2`.
- T10 `every_eep_event_is_logged_once` (OB-34, OB-66 last sentence): states
  built through the real methods (issue, receive, claim and resolve, split
  through the drive, a demand quoted and one declined by a person, a coded
  decline, catch-up, a fork); the log holds one entry per event and none for
  the coded decline.
- T11 `only_the_log_readers_name_the_log` (OB-34): reads the crate's `src`
  files and checks that only the modules of D-E4c-3 name `EEP_LOG` or
  `eeplog::`.
- T12 `statement_part_lists_positions_and_events` (OB-35): an issued EEP, a
  held EEP, a split in the period and an expiry; start and end positions,
  both roles; `bad-period`.
- T13 `outstanding_counts_live_versions_and_both_fork_versions` (OB-27):
  per currency; closed and expired versions and rule-5 fork rows are not
  counted.
- T14 `limit_set_list_check_and_remove` (OB-26): each `limit-invalid` case
  (including `person::is_did_key`); `null` removes; `over` both ways; another
  issuer, another currency, a holder-side fork and open `demand:`/`holdings:`
  rows from that issuer in `held` are not counted; `returning` nets out a
  held live version, ignores a version not held and ignores one in another
  currency.
- T15 `an_issued_eep_with_an_open_round_is_claimed`: `claimed` while the
  round is open (also after `expires_at_secs`, moving to `expired` on
  `claim-release`), `live` after `claim-release` before expiry; a holder item
  is never `claimed`.
- T16 `a_superseded_return_logs_one_conflict` (Q8 (a)): two
  `resolve-return` calls give one `eep-conflict` entry.
- T17 `holder_pairs_go_a_day_after_their_send_is_final` (OB-66): an open
  send keeps its pair; a final-and-read send's pair goes after 1 day; a lone
  `sent:` goes; no `out:` is ever left without `sent:` (fault on the second
  delete, then a second run).
- T18 `issuer_pairs_go_through_gc_entries` (OB-66): drives the real path
  (two polls to final-and-read at `drive.rs:278`) first, then the
  crash-leftover branch (`:211`), then `:203` and `:207`, plus a missing
  `sent:` row writes no `gc:`; the pair goes after 1 day; the `gc:` entry
  goes last.
- T19 `issuer_demand_rows_go_thirty_days_after_their_end` (OB-66, Q7):
  quoted, declined and unanswered rows; their four entries exist after the
  delete; a failing derive keeps the demand rows and sets no `again`.
- T20 `coded_declines_go_and_records_stay` (OB-66): a coded decline and its
  `declrec:` go 30 days after `max(answer_by_secs, decline issued_at_secs)`
  (with a late decline case and a replay after the delete within the daily
  cap); rule 5 deletes `holdreq:` and `holdingsend:` 30 days after
  `created_at_secs` once every chunk's send is final and read; a person's
  decline, versions, fork rows, `reqsend:` and every fence row stay.
- T21 `the_cleanup_stops_at_its_bound_and_a_failure_asks_for_no_rerun`:
  201 due rows give `cleaned == 200` and `again`; a failing derive or delete
  gives no `again` and keeps earlier drive step results intact.
- T22 `the_bundle_carries_the_log_and_rebuilds_gc_entries`: export, wipe,
  import; the log, the limit rows and the `gc:` entries are back.

**`transaction`** (`tests/statement.rs`):

- T23 `statement_export_takes_the_part_or_says_why_not` (AG-30): the fake
  answers a part → `available` with it; the fake refuses or fails →
  `unavailable` with the reason; never `not-available`.
- T24 the existing statement tests register the fake and keep their
  assertions on rows, `open_at_end` and totals; `dual_build_parity/statement.rs`
  scenario 277 passes its 10-second assert and `roym_statement_e2e.rs`
  passes with a real `obligation`.

**Router and contract:**

- T25 the router test of D-E4c-10.
- T26 `every_obligation_method_has_typed_input_and_output`: 38 methods; the
  unrouted list gains `obligation.statement-part`.
- T27 the `statement_export` shape fixture.

**Parity and substrate:**

- T28 `dual_build_parity/eep_log.rs`: after a holder receives a peer's EEP
  card, `eeplog.list` and `statement.export`'s `eeps` match between the
  builds, with record ids normalized (the builds sign with different keys,
  OB doc Deviations, E3a). Scenario 270 asserts `available` with empty
  lists.
- T29 `roym_eep_issue_e2e.rs`, new test
  `both_nodes_state_the_same_position_after_an_issue`: after
  `the_counterparty_issuer_issues_to_the_writer`'s steps (reuse its
  helpers), both statements list one position with the same `eep_id`,
  `version` and `record_id` and opposite roles; the issuer's
  `obligation.outstanding` counts it; the holder's `limit.check` with a lower
  limit answers `over: true`.

**Hub** (vitest):

- T30 `wallet.test.ts`: the stated total line; the limits section (set,
  change, remove, add for a held issuer); the `claimed` word; failing
  `obligation.outstanding` or `limit.list` still draws the wallet.
- T31 `deals/eep_limit.test.ts`: no notice without an `eep-issue` to this
  party; the notice for the author and for the counterparty; "over" and
  "within"; a partial-redemption card shows no "over"; "Set a limit" calls
  `limit.set` and checks again; a failing `limit.check` shows no notice and
  keeps the card intact.
- T32 `statement.test.ts`: the `available` form renders both lists and the
  events; `not-available` and `unavailable` unchanged.
- T33 `hindi-screens.test.ts` and the i18n key tests: every new key exists
  in both catalogs and is used.

**Demo:** T34 story 81's three new steps (D-E4c-11).

### 7.2 Checks

- `mise run verify` with every gate, no `--skip`, in the background.
- `cargo nextest list` shows every new test name (E4a R1: an undeclared
  `tests.rs` does not run).
- `rg -n '::[a-z_]+::[A-Za-z_]+' ` over the added lines finds no inline
  paths.
- `python3 .github/scripts/check-planning-refs.py`.
- `cargo dupes report` over the changed files (AGENTS.md recipe).

### 7.3 How E4c avoids the kinds of findings in earlier reviews

| Earlier finding | What E4c does |
| --- | --- |
| Expensive work on a stranger's wire call (E4b P19, R15) | Q1 (a): no wire path derives the log or reads all of `eeps` |
| Full scans on every drive run (E3 R7, R21; E4a R7; E4b R10, R20) | the cleanup reads the rows the drive already has, and the `kind` and `gc:` indexes; the drive derives only the due demand rows of that run |
| A pending row that keeps failing reruns the drive (E4b R22) | a failed delete never sets `again` (T21) |
| An index written after its fence (E4a R10; E4b P21) | `gc:` is written before `poll:` is deleted; `out:` is deleted before `sent:` |
| Loss across export and import (E4b R17) | the log is a section; `gc:` is rebuilt (T22) |
| Size not planned (E4a CR4; E4b R2, R16) | Q5 and section 7.4, with a stop at +150 KB |
| Copied helpers (E4b R9, R21) | the paging helper moves to `roym_core`; one reader per collection |
| An unwired `tests.rs` (E4a R1) | T-names checked with `cargo nextest list` |
| Wrong refusal shape between fake and real (E4a P15, P18) | the fake `statement-part` answers the same `-32602` form `refused` makes |
| i18n keys unused or missing (E3 R26; E4a P8) | T33 |
| Harness misuse (E4a R2; E3 R20) | T10 builds every state through real calls |
| status.md evidence overwritten (E1 R12) | append, never replace; counts from `cargo nextest list` |

### 7.4 Size

**Components.** The base is E4b part 2's "after" column in status.md:
`obligation` 1,817,034 bytes, `transaction` 3,267,502, `web` 317,957. Under
Q5 (a), `obligation` may grow +15% (272,555 bytes); stop and tell the owner
above +150 KB. `transaction` and `web` +40 KB. Expected: `obligation` +90 to
+150 KB (seven methods and their futures in the dispatch, the derive, the
cleanup); `transaction` +5 to +15 KB (one sibling call, the typed section);
`web` under +1 KB (three route rows); every other component unchanged.

**Hub.** Main script +5 KB `gzip -9` (the quote notice is in the main
script), Hindi catalog +1 KB. The wallet and statement changes are in their
lazy chunks. About 15 new strings (D-E4c-10).

**Files near the limit** (lines on this base):

| File | Lines | Plan |
| --- | --- | --- |
| `crates/roym_obligation/src/app/drive.rs` | 697 | the cleanup in `drive/cleanup.rs`; `drive.rs` gains about 10 lines |
| `crates/roym_obligation/src/app/drive/tests.rs` | 781 | new tests in `drive/tests/cleanup.rs` |
| `crates/roym_obligation/src/app/store.rs` | 729 | only `kind` on `DeclineRow` and `HoldingsReqRow`, and `ensure_eep_log`; `GcRow` lives in `drive/cleanup.rs`, `LimitRow` in `holding_limit.rs` |
| `crates/roym_core/src/method/obligation.rs` | 618 | the new types in `method/obligation/ledger.rs` |
| `crates/roym_core/src/eep.rs` | 699 | only `pub mod log;` |
| `crates/roym_core/src/statement/tests.rs` | 779 | edit `eep_section_serializes_to_agreements_doc_json` in place; put any new tests in `statement/tests/` |
| `crates/roym_transaction/src/app/tests/eep.rs` | 774 | unchanged; the fake goes in `tests/statement.rs` (290) |
| `crates/roym_web/tests/dual_build_parity/statement.rs` | 774 | one assertion changes; new scenarios in `eep_log.rs` |
| `crates/roym_web/tests/method_contract/contract.rs` | 764 | add the seven methods; if near 800, move the obligation list to `method_contract/obligation.rs` |
| `crates/substrate/tests/common/roym.rs` | 795 | unchanged; put any new T29 helpers in `roym_eep_issue_e2e.rs` |
| `crates/roym_web/ui/src/screens/messages.ts` | 1,264 | not Rust; only the call to `eepLimitNotice` |
| `crates/roym_web/ui/src/screens/statement.ts` | 427 | not Rust; the section in `statement_eeps.ts` |
| `apps/roymctl/src/commands/roym/transaction.rs` | 926 | unchanged (point 2.2-10) |

## 8. Deferred backlog

Rows to add, move or change in [deferred-backlog.md](../../deferred-backlog.md):

- Move to "Recently resolved" when E4c merges: "The statement's EEP position
  uses `u32` for `eep_id`" (:350), "`out:`/`sent:` pairs are not deleted"
  (:353), and, under Q8 (a), "The issuer's wallet has no `claimed` word"
  (:355) and "A `ver:<id>:<v+1>` with another cause has no log entry" (:356).
- New: "The quote form shows no limit warning before the author sends" (Q4
  (a)) — target TBD.
- New: "No roymctl command reads the EEP log" (point 2.2-10) — target TBD.
- New: "`ackin:` rows are bounded only by the sender's rate" (point 2.2-9) —
  one row per acknowledgement record, so the holder of a known version can
  add up to 60 an hour; target TBD; source
  [wire.rs:200](../../../../crates/roym_obligation/src/app/wire.rs#L200).
- New: "The `eep_log` has no pruning" (OB doc:875) — grows by 2 to 3 entries
  per demand ever received after rule 3 deletes demand rows; target TBD.
- Unchanged: pruning expired EEPs (OB doc:601), and the M08G standing card
  for the stated total (task.md section 5).

## 9. Living docs and the change docs at close-out

- **Obligations doc:** the E4c Tasks box (OB doc:1380), the Test cells of
  OB-26, OB-27, OB-34, OB-35 and OB-66, the E4c Deviations block (section
  2.3, including the `not-available` statement Deviation at OB doc:1188 and
  the "Rows that grow" additions), the event list (OB doc:1129) gains
  `eep-conflict` under Q8 (a), the front matter `demo:` (story 81). The doc
  stays `draft`; E5 closes it.
- **Value exchange doc:** the Test cells of VX-19, VX-45 and VX-46.
- **Agreements doc:** the Test cell of AG-30 and the Deviation of section
  2.3.
- **`roym.toml`:** the `depends_on` comment above `[services.transaction]`
  (:78-84) names `statement-part`.
- **`system-architecture.md`:** the `obligation` row (:1167) gains the limit,
  the stated total, the event log, the statement part and the cleanup; the
  `transaction` row (:1164) says the statement reads the EEP section from
  `obligation`.
- **`roym-integrated-experience-spec.md`:** the wallet paragraph (:826)
  gains the stated total, the limits and the `claimed` word; the quote card
  gains the limit notice; the statement's promise section.
- **`developer-guide.md`:** the `statement.export` line (:2843).
- **AGENTS.md architecture paragraph:** `obligation`'s local owner-only
  methods gain `limit.*`, `obligation.outstanding` and `eeplog.*`; its local
  `obligation.statement-part` is called by `transaction`.

## 10. Exit criteria

1. Every criterion of section 3.1 has a test that passes, and its Test cell
   names the file.
2. `mise run verify` passes with all gates, no `--skip`.
3. Story 81 runs in `mise run demo` with the three new steps.
4. Component and Hub sizes are recorded in status.md and inside their
   limits.
5. The Deviations of section 2.3 are written; the change docs stay `draft`.
6. The backlog rows of section 8 are added or moved.
7. status.md has the E4c row up to date, with tool names and evidence
   appended.

## 11. What E4c does not do

- No limit warning in the quote form before the author sends (Q4 (a)).
- No signed outstanding total, and no standing card that shows it to others
  (M08G, OB doc:1222).
- No pruning of expired EEPs, versions or fence rows (OB doc:601).
- No cleanup of `ackin:` rows (point 2.2-9).
- No roymctl command for the EEP log or the limits.
- No join of the two logs: `eventlog.list` keeps only agreement events, and
  `eeplog.list` only EEP events; the statement is where they meet.
- No change to the wire table, the issue, claim, resolve, demand, split or
  holdings paths (except the conflict entry, A10).
- No transfer and no `eep-transfer` limit check (M08H).
