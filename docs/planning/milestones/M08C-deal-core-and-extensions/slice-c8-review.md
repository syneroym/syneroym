# M08C slice C8 — review

*Reader: the developer who writes or fixes the C8 plan and code, and the
project owner. This file holds the review findings for slice C8
(close-out). Plan review findings are P1, P2, …. Code review findings are
R1, R2, …. Ids are never renumbered.*

## Plan review round 1 — Claude Sonnet 5.5, 2026-11-28

Plan reviewed: [slice-c8-implementation-plan.md](slice-c8-implementation-plan.md)
(written by Claude Opus 5.5, not committed when this round started).
Checkout: `feat/m08c-c7b-record-forward` at `05e9b164`. This branch holds
the C7b code (PR #400, merged according to status.md), so I checked the
plan's facts against the C7b tree, not only against `79344661`. `git
fetch` failed here (no network), so I could not compare with the real
`origin/main`.

**Change docs.** The four docs in the prompt (agreements, overview,
extensions, forwarding) were read. task.md's "Change docs" table also
names a fifth doc, [roym-multilingual](../../changes/roym-multilingual/change.md)
(`done`). It is not in the prompt's list. The plan already covers it
(D-C8-6), so I read the parts D-C8-6 cites and checked them. This is the
first round, so there are no earlier items to re-check.

### Checked and found correct

- **Test names.** I took all 146 backticked names of the plan and ran
  `git grep -w -F 'fn <name>'` for each. Every existing name resolves to
  one function (`setup_agreed_deal` has three definitions, one per test
  file). The names that do not resolve are exactly the five wrong names of
  section 2.2 point 4, the wrong names that the AG-49 row also holds, and
  the new tests T1 to T13. I also ran the same check over the Test column
  of every `AG-*`, `EX-*`, `FW-*` and `VX-*` row: the only missing names
  are the ones the plan lists (AG-44, AG-45, AG-49, AG-50, AG-51; see P13
  for AG-49).
- **Empty Test columns.** The eight empty `EX-*` rows (EX-4, 5, 6, 14,
  17, 20, 21, 22), the eight empty `VX-*` rows (VX-1, 5, 6, 8, 9, 10, 11,
  12) and the `AG-*` rows with a bare kind ("Unit.", "Service.") are as
  the plan says. On this branch every `FW-*` row is filled and its names
  exist.
- **Parity scenarios.** 48, 144, 157, 247, 251, 253, 254, 271 to 273, 275,
  276, 278, 289 and 292 exist. Scenario 255 does not exist (matches the
  backlog row).
- **Card count.** `CARD_TYPES` (`crates/roym_core/src/card.rs:11`) has 10
  entries. `RECORD_TYPES` has `deal-decline`, `step` and `payment-request`.
  The three sentences the plan wants to fix exist: agreements doc `:1026`
  and `:1072`, extensions doc `:149`. The integrated spec already says
  "ten templates".
- **AG-9.** `quote-author-only` is returned by `cancel_at`
  (`progress_ops.rs:241`) and no test checks it. `commitment-moved` is
  `progress_ops.rs:98`. The plan's D-C8-5 reading is right.
- **Differences table.** The table has 14 rows. D-C8-4 maps every one of
  them (it joins the two integrated-spec rows C12 and C14).
- **D-C8-6.** `QuoteTranslation` and `RequestPayload` no longer exist
  (`git grep -w` finds none). Listings (`listing.rs:197`) and profiles
  (`person.rs:45`) keep `translations`. `translation-set-mismatch` exists
  in `roym_core/src/deal.rs`.
- **check-change-docs.** For `status: done` it needs `living-docs-touched`
  and `demo:` to be non-empty with existing paths (`xtask/src/change_docs.rs`).
  It does not check that Tasks are ticked, so the plan's Tasks edits are
  by hand, as the plan says.
- **Size rules.** Current lengths match the plan (`as_listed_owner.rs`
  639, `cancel.rs` 319, `refuse/version.rs` 284, `recover.rs` 626,
  `extension.rs` 300, `roym_deal_e2e.rs` 605, `services/tests.rs` 250,
  `listings.test.ts` 211). No new test file is over 800 lines.
- **Section "How this is shown to an end user"** is present, right after
  the one-paragraph goal, in simple words, and says that an end user sees
  nothing. It gives the developer view. Good.
- **No product code change** is claimed and the step 8 `git diff` command
  would catch one. The new tests are native-only service tests; no WASM
  difference is hidden by this, because no product code changes and the
  parity binary runs in `mise run verify`.
- **Backlog rows.** Every row title of section 8 exists. The line numbers
  are 2 higher than the plan says (see P10).

### Counts

Round 1: blocker 0, major 3 (P1, P2, P3), minor 10 (P4 to P13).
**13 open.**

### Views on the owner's questions

- **Q1 (a), C8 also does the milestone close.** Agree. T8 is a fresh audit
  by a tool that did not write the work. Here the C8 code review is done
  by a different tool than the implementer, and C8 changes no product
  code, so a second session would repeat the first. Keep one condition:
  the C8 code review must use the T8 checklist and say so in the review
  file.
- **Q2 (a), C8 adds the missing tests.** Agree, with one change to the
  stop rule (see P1). T5 will hit the rule at once, and the plan has no
  way to tell "the code is wrong" from "the code refuses for another
  documented reason". Add that second case: the test asserts the real code
  and the doc gets a Deviation. Stop only when the code does not refuse, or
  does something else. The test count is also big for an "S" slice. Still,
  (c) (split C8a and C8b) would cost one more review cycle for little gain
  while the tests are test-only.
- **Q3 (a), keep the criterion text and add "Narrowed: see Deviations".**
  Agree. It keeps the record of what was asked.
- **Q4 (a), target "M08D" for the cut as-listed tests.** Agree. M08D D3
  puts the variant into `as_listed.variant` and `terms_from_listing`
  (M08D task.md, D3 row), so a two-node test written now would be rewritten.
- **Q5 (a), one Hindi table in the C8 row.** Agree, but the list in the
  plan is not complete (see P2). The table must be built from the diff of
  `hi.ftl`, not from the text of status.md.
- **Q6 (a), keep `roym-agreements/review.md`.** Agree. Four planning files
  link to it and the change doc cites decisions that only it records.
- **Q7 (a), branch `feat/m08c-c8-closeout`.** Agree. Every earlier M08C
  branch is `feat/m08c-…`, except the C6 and C7 branches that carry an
  `m08e` or `m08a` prefix, which is already confusing.

## New findings

### P1 — T5 will fail on three of its four cases: `quote.set` after an accepted deal answers `quote-already-accepted` (major)

*Where:* plan section 7.1, T5; section 3.1, row AG-35;
`crates/roym_transaction/src/app/quote_ops.rs:354-370` (`check_prior`),
`crates/roym_transaction/src/app/decline_ops.rs:352`
(`has_unrefused_counterparty_half`), `crates/roym_transaction/src/app.rs:680`
(`is_deal_ended`).

*Problem.* T5 says: for each end `not-formed`, `cancelled` and `closed`,
`quote.set` of a new version "answers `quote-ended`". In `quote.set` the
code checks `has_unrefused_counterparty_half` first. It answers
`quote-already-accepted` when the counterparty's half is filed and was not
refused. It checks `is_deal_ended` only after that. A deal that reached
`cancelled` or `closed` always has a filed counterparty half. A `not-formed`
deal with a deal-level reason (`slot-taken`, `quote-expired`, an extension
reason) also has one (`is_refused_by_snapshot` is false for these
reasons). So for all three ends the answer is `quote-already-accepted`.
The existing tests agree: `revision_after_an_end_is_refused` covers only
`expired` and `declined`, the two ends that have no counterparty half;
`revision_after_acceptance_is_refused` covers the other path. The new
refusal is real (a new version is refused), but its code is not the one
AG-35 names.

*Failure case.* The implementer writes T5 as the plan says. It fails on
`cancelled`. By the Q2 rule the implementer must stop, put the test under
`#[ignore]`, add a backlog row and ask the owner. The plan did not see this
coming, so the slice stops on its first new test.

*Fix.* Decide it in the plan now. Recommended: T5 asserts the real code for
each end (`quote-already-accepted` after an accepted deal ends, `quote-ended`
for `expired` and `declined`, already covered). Add a Deviation bullet in
the agreements doc: "**AG-35: after an accepted deal ends, `quote.set` is
refused with `quote-already-accepted`.** The row says `quote-ended`. The new
version is refused either way; the code names the stronger fact first."
Change the Q2 (a) text to: "If a new test shows another documented refusal
code, assert it and write a Deviation. Stop only if the code does not
refuse, or does something else." Also say in T5 how each end is reached in
the test (`cancelled`: one `agreement.cancel`; `closed`: `setup_agreed_deal`
and the close helper of `settle.rs`; `not-formed`: the `slot-taken` path of
`decide.rs` tests). A cheaper alternative the owner may prefer: keep
`quote-ended` for these ends and change the code order. That is a product
change and C8 does not do it; it would be a backlog row.

*Status:* Fixed (62ad8bfa)

### P2 — The Hindi review table of Q5 leaves out the 46 keys of C3c2 and is built from text, not from the files (major)

*Where:* plan Q5; status.md rows C3c1, C3c2, C6.

*Problem.* Q5 lists keys "for these rows" that status.md marks as ready or
open. It does not list C3c2. The C3c plan (section 7.10, line 1600) adds
**46** new Hindi keys (`as-listed-*`, `listing-acceptance-instant`,
`listing-instant-needs-signing`, and so on). The C3c plan's exit checkbox
says "Owner reviewed the Hindi messages of C3c2 (… ready for owner review at
merge)". That line is ticked, but its own words say the review was not done
yet. The status.md C3c2 row has no word about Hindi. The C3c review file
holds a later Hindi change of the instant form (plan line 2153). The
plan's Q5 looks at status.md only, so a row with no Hindi note is missed.
The milestone would close with 46 messages that nobody checked, which is
exactly what Q5 is meant to prevent.

*Failure case.* The owner answers Q5 (a), reviews the 7 + 6 + 1 + C7 keys
of the table, and M08C closes. The `as-listed-*` messages (the owner
answers an instant tap, the counterparty sees "waiting") stay unchecked.

*Fix.* Build the table from the files. In step 10, list every key that is
new or changed in `hi.ftl` since the first M08C commit (`git log -p
--first-parent <first M08C commit>..HEAD -- crates/roym_web/ui/src/i18n/hi.ftl`,
or a diff against the base). Remove the keys that a status.md row says the
owner reviewed (C1a, C2a, C3b, C4b, C6b). Put the rest in the C8 row with
the English and Hindi text, and add a plain sentence to C3c2's row that
its review was never recorded. Add the C3c2 keys to Q5's text so the owner
sees the true size of the question.

*Status:* Fixed (62ad8bfa)

### P3 — T9 and T10 point at the wrong places: the owner's reason line, the instant gate and the cancel action live elsewhere, and the AG-45 Hub tests are dropped (major)

*Where:* plan section 7.1, T9 and T10; section 3.1, row AG-45; section 6,
steps 5 and 6;
`crates/roym_web/ui/src/screens/listings.ts:204-262`,
`crates/roym_web/ui/src/listings/as_listed_section.ts:32-46`,
`crates/roym_web/ui/src/screens/messages.ts:950-996`.

*Problem.* Four facts differ from what the plan assumes.

1. The AG-45 row already names two Hub test files:
   `listings/as_listed_section.test.ts` and `listings/editor.test.ts`. The
   plan's AG-45 line lists unit and service tests only, and T10 adds the
   new Hub cases to `screens/listings.test.ts`. The Test column would lose
   two files that exist.
2. "The Hub's `instant` gate on signing" is built in
   `listings/as_listed_section.ts:32-46`. Its test file
   (`as_listed_section.test.ts`, 68 lines) stubs `signing-status` as
   `installed` in all three cases and never as not installed. The new case
   belongs there, not in `screens/listings.test.ts`.
3. "The owner's reason line" is drawn from `asListedReasonText`
   (`screens/messages.ts:950`), for six reasons. `screens/listings.ts`
   draws only one line (`cap-reached`). No Hub test mentions any of the
   reason keys. T10 case (2) says "shows the reason from
   `deal.as-listed-status`", which is the `listings.ts` line only. It would
   leave five reasons without a test, and the plan does not say where they
   are drawn.
4. There is no single node method for "cancel every unconfirmed instant
   agreement". The Hub loops over `status.open_instant` and calls
   `agreement.cancel` once for each (`listings.ts:236-247`); the agreements
   doc says the same ("each through `agreement.cancel`"). So T9's first test
   ("the method `listings.ts:204` calls; step 5 finds its name") has no
   method to find. At the service level it is "`agreement.cancel` on each
   agreement of `deal.as-listed-status`.open_instant, then
   `deal.as-listed-status` has an empty `open_instant` and the cap line is
   gone". The Hub test is the loop (one call per id, a refused one is not
   counted).

T9's second test has the same problem. It says "an instant quote for a
slot whose last seat is gone ends `not-formed`, `slot-taken`, with no
confirm-first fallback". The `as_listed_owner.rs` fixtures answer an
enquiry; they have no scheduling stub, and the `not-formed` end comes from
the writer's decision (AG-14), not from the answer. So the test as written
either needs the hooks stub or repeats `losing_the_last_seat_ends_not_formed`.
The AG-45 part that is not tested is only the first half: the owner's node
answers with an instant quote although the slot is full (no `waiting`, no
confirm-first).

*Failure case.* The implementer adds the cases to `screens/listings.test.ts`
as the plan says. The reason lines stay untested, the two named Hub files
are not in the Test column, and the cancel test cannot find its method.

*Fix.* Rewrite T9 and T10 with the real surfaces: (a) `as_listed_section.test.ts`:
one case with `signing-status` not installed, `instant` disabled and the note
shown; (b) `messages.test.ts` (or a new sibling test file): one case per
reason of `asListedReasonText`, or a table case over the six keys, and the
counterparty's waiting line (`messages.ts:996`, `deal_state: accepted`);
(c) `listings.test.ts`: the cap line and the cancel loop (one
`agreement.cancel` per id, a refused id is not counted); (d) service: the
cancel of each `open_instant` id through `agreement.cancel`; and the
answer-with-full-slot case defined at the answer step only (instant quote
issued, `deal.as-listed-status` has no `waiting`), with the scheduling stub
of `hooks_fake.rs` if the fixture needs it. Keep the AG-45 Hub tests
(`as_listed_section.test.ts`, `editor.test.ts`) in the Test column. Check
`messages.test.ts` length before adding (the 800-line rule).

*Status:* Fixed (62ad8bfa)

### P4 — T6 needs a stub that can refuse only the second `confirm`; the plan says no harness change (minor)

*Where:* plan T6 and D-C8-9;
`crates/roym_transaction/src/app/tests/hooks_fake.rs:120`
(`refuse_confirms`), `:130` (`fail_call`).

*Problem.* `FakeScheduling::refuse_confirms(code)` refuses **every**
`confirm`. T6 needs "confirms the first and refuses the second".
`fail_call(method, nth)` fails the nth call with a transport error, which is
a different path (a fault, not a refusal). D-C8-9 says "no new harness".

*Failure case.* The implementer uses `refuse_confirms`; the first confirm is
refused too, so the test does not exercise "release a confirmed one" and
passes for the wrong reason (the existing `refused_confirm_stub_ends_not_formed`
already shows that).

*Fix.* Say in T6 that `hooks_fake.rs` (304 lines) gets one small method, for
example `refuse_confirm_number(n, code)`, and that the test asserts
`is_released` for both commitments, the confirmed one too. Change D-C8-9 to
"no new test host".

*Status:* Fixed (62ad8bfa)

### P5 — T7 says the half is "not filed", but the code files it as a refused card (minor)

*Where:* plan T7; `crates/roym_transaction/src/app/sync.rs:489-500` and
`:523` (`validate_receipt_against_quote`, `refuse_card`).

*Problem.* A half whose `terms` differ gets the reason "terms differ from
the quote". The card is **stored**, marked `refused`, with that reason
(`FileCardResult { filed: true, refused: true }`). The plan says "`transaction.sync`
does not file it".

*Failure case.* The implementer asserts that the card is absent, and the
test fails. Or the implementer asserts nothing about the reason and the test
would also pass for any other refusal.

*Fix.* T7 asserts: the card row exists, `refused` is true, `reason` is
"terms differ from the quote"; the agreement row and the progress snapshot do
not change; nothing is countersigned. Make the change by one field of
`terms` (as the plan says) so the other checks of that function (`names the
wrong parties`, `accepted after the quote expired`) are not what fails.

*Status:* Fixed (62ad8bfa)

### P6 — T4 does not say which card's `deal_state` is "still quoted", and half of T4 already exists (minor)

*Where:* plan T4; `crates/substrate/tests/roym_deal_e2e.rs:517-605`.

*Problem.* The existing test already accepts version 2 and asserts
`agreed` with `pair.state == complete` (lines 576-604). The only missing
assert is "the deal is still `quoted`". The plan says "on both nodes" but
not on which card. After the refusal, X's agreement row for **version 1** is
`not-formed` with `quote-superseded` (the test asserts it at line 591), so
"the deal is not-formed" is also true for version 1.

*Fix.* Say: after the refusal shows, `transaction.thread` on X and on Y shows
the version-2 quote card with `deal_state: "quoted"`, while the version-1
card shows the refusal. Drop "then accept the latest version" from T4: it is
already there.

*Status:* Fixed (62ad8bfa)

### P7 — New test files need a `mod` line, and T2 can go in the file that already holds its sibling test (minor)

*Where:* plan T2, T7, T9, section 7.3.

*Problem.* `crates/roym_transaction/src/app/tests/refuse.rs` lists its
children (`mod helpers; mod version; mod writer;`), so `refuse/terms.rs`
needs `mod terms;`. The same holds for `presentation/tests/outcomes.rs`
(`presentation/tests.rs` is 657 lines) and for a sibling
`as_listed_cancel.rs` (`app/tests.rs`). The plan does not say so. For T2,
`presentation/tests.rs` already has the helpers (`setup_test_deal`,
`sign_test_record`) and the nearest test
(`presentation_without_disclosures_shows_kinds_and_outcomes`, which already
asserts that `claimed` and `reason` reach the view). About 70 more lines
stay under 800.

*Fix.* Name the `mod` line for each new file. For T2, prefer the existing
file unless it would pass 800 lines. Also say in T2 that the new case adds
only the three states the existing test does not hold
(`ended-unconfirmed` with `claimed: false`, `failed`, `cancelled`).

*Status:* Fixed (62ad8bfa)

### P8 — T12 proves less than AG-50 says (minor)

*Where:* plan T12; AG-50.

*Problem.* AG-50 says "the driver adds no call from `conversation` to
`transaction`". T12 reads `roym.toml` and checks that `conversation` does
not list `transaction` in `depends_on`. That is a good check only if the
host refuses a sibling call to a service that is not declared, in both
builds. The plan states this ("a sibling call needs a declared dependency")
but does not show it. The driver itself runs in the substrate
(`WakeWorker`) and calls `transaction`; that is not a `conversation` call.

*Fix.* Step 1 finds the place where the declared-dependency rule is
enforced (WASM host and native shim) and names it in T12's comment-free
test description or in the AG-50 Test column. If it is not enforced in the
native build, add a source check instead: no `transaction` call target in
the `conversation` crates. Also name the test so it says what it checks
("a sibling call to `transaction` is not declared").

*Status:* Fixed (62ad8bfa)

### P9 — The living-doc list misses statements that M08C made false (minor)

*Where:* plan section 9; agreements doc, "Close-out" list
(`change.md:1537-1541`); `docs/roym-integrated-experience-spec.md:541-546`,
`:564-567`; `docs/planning/changes/roym-extensions/change.md:165`.

*Problem.*

1. The close-out list names "the cancellation and booking rules". The plan
   handles booking. The cancellation rule (`:564-567`: "only while all
   commitments remain open (`promised`)") is not in section 9. AG-9 also
   allows `payment-requested`.
2. The state diagram (`:541-546`) shows `ended-unconfirmed` as an end of the
   agreement. `AgreementState` has only `agreed`, `closed`, `cancelled` and
   `not-formed` (`progress.rs:39`). `ended-unconfirmed` is a commitment
   state. The plan only adds `accepted` and `declined`; it must also fix
   this, or the diagram stays false.
3. The close-out list names "the `transaction` service's collections **and
   the event log**" for the architecture doc. Section 9 names collections
   only.
4. "barter": the grep of step 9 covers the seven living docs. But
   `roym-extensions/change.md:165` says "a barter with a booking on each
   side", two lines above the `:167` sentence that step 8.2 edits, and the
   Differences row for the term says "Overview Terms and text". It is not
   in the plan.

*Fix.* Add the four items to section 9 and step 8/9.

*Status:* Fixed (62ad8bfa)

### P10 — File and line references are already stale on this branch (minor)

*Where:* plan sections 2.2, 3, 8, 9.

*Problem.* The plan says it read `main` at `79344661`, and step 0 tells the
implementer to re-read after C7b. Several lines have moved already: `progress_ops.rs:238` is `:241` and
`:92` is `:98`; the backlog rows are 2 lines lower (`:690` is `:692`,
`:666` is `:668`, `:672` is `:674`, `:716` is `:718`); the developer guide's
`deal_state` sentence is `:2703`, not `:2691`; the integrated spec's
"`request`" record name is `:874`, and `:862` is now the "### Languages"
heading. The plan also says "13 rows" have a gap (section 2.1 Q2): there are
12 (11 AG rows and EX-4); there are 13 new tests.

*Fix.* In the plan, name the function, constant or text instead of a line
number where the doc will change, or add one line "line numbers are for the
C7b tree; re-check each in step 0". Fix the count.

*Status:* Fixed (62ad8bfa)

### P11 — The plan's decision ids `D-C8-1` to `D-C8-9` collide with ids that already exist (minor)

*Where:* plan section 5; integrated spec; agreements doc `change.md:1538`;
EX-6.

*Problem.* `D-C8-2` and `D-C8-14` are decisions of an older slice, cited by
the agreements doc's close-out list and by EX-6 ("`D-C8-2` in the integrated
spec"). The mailbox change doc also has `D-C8-1` to `D-C8-26`. A search for
"D-C8-2" finds three different things.

*Fix.* Use another prefix in this plan, for example `D-M08C8-1`. The plan
references them only inside itself.

*Status:* Fixed (62ad8bfa)

### P12 — T11's second and third test are one code path (minor)

*Where:* plan T11;
`crates/roym_transaction/src/app/as_listed_ops/accept.rs:82` and `:214-225`.

*Problem.* The counterparty's node treats "a held decline" and "a withdrawal"
the same way: one `declined()` function (pointer `declined_at_secs` or a
decline row) shows the quote as a normal quote with the reason `withdrawn`.
Two tests named "declined" and "withdrawn" suggest two paths.

*Fix.* Either set up the two storage forms (pointer field and ledger row)
as two cases of one test, or write one test and say why. State the
expected reason code in the test description.

*Status:* Fixed (62ad8bfa)

### P13 — Section 2.2 point 4 miscounts the wrong names of AG-49 (minor)

*Where:* plan section 2.2 point 4; section 3.1, row AG-49.

*Problem.* The AG-49 row names seven tests. Six do not exist
(`a_missing_offering_declines_offering_withdrawn`,
`a_withdrawn_offering_declines_offering_withdrawn`,
`an_expired_consent_declines_consent_expired`,
`a_changed_offering_answers_from_current_version_with_quote`,
`a_quote_issued_after_consent_valid_until_is_shown_consent_expired`,
`a_declined_enquiry_is_never_auto_accepted`). The plan says "five names" for
AG-49. Section 3.1 maps three of them to real tests and gives the other two to
T11, which is right; the text should say six, not five.

*Fix.* Correct the count in 2.2 point 4. In step 1, say that the AG-49 and
AG-45 Test columns get the real names plus the new names of T9 and T11 (so
the cancel test is written once, under the name T9 gives it).

*Status:* Fixed (62ad8bfa)

## Plan review round 2 — Claude Sonnet 5.5, 2026-11-28

This round checks the 13 items marked Fixed in `62ad8bfa` against the plan
at `f575db52` and the code on this branch (which now has `main` with C7b
merged as `954af3fc`). I did not review the plan from the start again.
The owner answers to Q1 to Q7 (all (a)) are recorded in the plan; I have
no disagreement with them.

### Round 1 items

| Item | Result |
| --- | --- |
| P1 | Fixed. T5 now asserts the real code per end. D-M08C8-10 holds the AG-35 Deviation, and Q2 and step 7 carry the wider stop rule. The code path it names is the one I read (`quote_ops.rs`, `decline_ops.rs`, `app.rs`). |
| P2 | Fixed. Q5 and step 10.3 build the table from the `hi.ftl` diff and name C3c1 and C3c2. The "53 keys" claim is right: the C3c2 squash commit `aa25961b` adds 53 lines in `hi.ftl`. |
| P3 | Fixed. T9 is the `agreement.cancel` loop plus an answer-time full-slot case. T10 is split over `as_listed_section.test.ts`, `messages.test.ts` (or a sibling) and `listings.test.ts`. The AG-45 row keeps the two existing Hub files. |
| P4 | Fixed. T6 and D-M08C8-9 name `refuse_confirm_number(n, code)` in `hooks_fake.rs`. |
| P5 | Fixed. T7 asserts a stored, refused card with the reason. |
| P6 | Fixed. T4 names the version-2 card and drops the existing accept step. |
| P7 | Fixed. The `mod` lines are named (T2, T7, T9). |
| P8 | Fixed. T12 and step 1.6 name `HostState::resolve_target`. I checked that the native build uses the same host (`app_host_native` has its own `DependencyNotBound` parity test in `call_all.rs`), so the claim is plausible; step 1.6 still confirms it before the test is written. |
| P9 | Fixed. Section 9 and steps 8.2 and 9 now hold the cancellation rule (`apply_cancel` allows `promised` and `payment-requested`; I checked), the `ended-unconfirmed` diagram error, the event log, and the "barter" at `roym-extensions` `:165`. |
| P10 | Fixed. The plan says its line numbers are for the C7b tree and step 0 rechecks them. I checked a sample on this branch: backlog `:668`, `:674`, `:692`, `:718`, spec `:874`, `progress_ops.rs:98` and `:241` all match. The gap count is now 12 rows and 13 tests. |
| P11 | Fixed. The ids are `D-M08C8-n`; no `D-C8-` text is left in the plan. |
| P12 | Fixed. T11 is one test with two storage forms of `declined()`. |
| P13 | Fixed. The AG-49 count is "six of its seven names", and step 1.1 says how the AG-45 and AG-49 columns are written. |

### Counts

Round 2: blocker 0, major 0, minor 1 (P14). **1 open.**

### P14 — T10 says "check the 800-line rule" for `messages.test.ts`, but the file already has 1,201 lines (minor)

*Where:* plan section 7.1, T10, case (2) and step 6;
`crates/roym_web/ui/src/screens/messages.test.ts`.

*Problem.* T10 puts the reason-line cases in `messages.test.ts` "or a new
sibling if it would pass 800 lines". The file is already 1,201 lines, so
the condition is always true. The text suggests a choice that does not
exist. Step 6 also tells the implementer to run `messages.test.ts`
"only if the new case goes there".

*Failure case.* Low. The implementer adds the cases to `messages.test.ts`
and makes a long file longer, against the rule in AGENTS.md (new test
code in a file over 800 lines).

*Fix.* Say "a new sibling file, for example `messages_as_listed.test.ts`;
`messages.test.ts` is already over 800 lines". Update step 6 to run the
sibling.

*Status:* Fixed (108e9fa1)

### Smaller notes (no finding)

- The status.md C8 row and plan sections 2.2 points 1 and 2 still say the
  plan "starts only after PR #400 merges". It is merged now. This is only
  old wording; step 0.1 handles it.

## Code review round 1 — Claude Opus 5.5, 2026-11-28

This is the first code review of slice C8 (close-out), PR #403 (draft),
branch `feat/m08e-c8-closeout` at `00bdf928`, main checkout (not a
worktree), `git pull` up to date. The diff is `git diff
origin/main...HEAD` (37 files). The code was written by Deepseek V4.1.
There was no earlier code review, so new findings start at R1.

The branch sits on PR #402 (`fix/as-listed-declined-lookup`, one commit
`24cf96a3`, written by the owner). Its commit is the first commit of this
branch, so this round also reviews it.

**T8 checklist.** The owner's answer to Q1 asks this review to use the T8
checklist ("Close a milestone", `prompt-templates.md`). This round does.
Each of its points is under "Checked and found correct" or in a finding:
(1) every slice row in status.md is "Merged" with a PR, except C8 itself;
(2) the change docs that name M08C are the four in the prompt, plus
`roym-multilingual` (`done`, gets its bullet), `demo-stories` and
`roym-open-foundation` (both `done`; their M08C lines are history, no
change needed); (3) criteria: see the table checks below and R1, R4, R5,
R11, R13; (4) living docs: R2, R6, R7; (5) backlog: checked, below;
(6) demo: stories 20, 50 and 60 are named, and C8 shows nothing new;
(7) task.md, `M08-overview.md` and `roadmap.md` mark M08C done (R3 is
about one claim there); (8) the one code gap was fixed by the owner in
PR #402, not in this PR.

**CHANGE_DOCS.** The prompt names `roym-roym-message-forwarding`. That
directory does not exist; I read
`docs/planning/changes/roym-message-forwarding/change.md`.

**CI.** `gh pr checks 403` on `00bdf928` (run 46173079467): "Lints,
licenses & checks", Playwright E2E and the CLA check **passed**. Test 1/6
to 6/6 were still **pending**. So CI does not yet prove that the full
Rust suite passes on this branch. `gh pr checks 402` (run 46171358479):
all ten jobs passed, the six test shards included.

**Tests I ran** (targeted only; the tree was clean after each):

- `cargo nextest list`: `syneroym-roym-transaction` 299 tests,
  `syneroym-roym-core` 612, `syneroym-substrate --test roym_deal_e2e` 6.
  These match the C8 row. The roym WASM artifacts in `target/` were built
  today, after the last product change (`24cf96a3`), so the
  `roym_artifacts_present()` guard of the two-node tests does not skip.
- A temporary print in `cancel_of_unconfirmed_instant_agreements_frees_their_places`:
  before the cancels `waiting` is `["cap-reached"]`, after them it is
  `[]` (see R8).
- A temporary test in `decide.rs` that drives a real `not-formed`
  `quote-expired` decision with `decide::run` and then calls `quote.set`
  for a new version. The answer is `quote-ended`, not
  `quote-already-accepted` (see R1).

### Checked and found correct

- **PR #402.** The fix is right. Both stores of a decline are keyed by the
  enquiry's own id: the `enquiries` pointer (`put_row(host, ENQUIRIES,
  &ep.enquiry_id, …)` in `sync/decline.rs` and `enquiry_ops.rs`) and the
  ledger row (`decline_id(&deal)` where `deal` is `e_payload.enquiry_id`
  in `decline_ops.rs` and `payload.deal` in `sync/decline.rs`). The old
  code used the enquiry record id, which is the key of the `as_listed`
  row only. `verify_enquiry` allows expired certificates, so a held
  enquiry verifies later too. The new test fails with the old lookup (the
  commit says so; the two cases set exactly the two keys). Smaller points
  are in R9.
- **No other product change.** `git diff --name-only 24cf96a3...HEAD --
  ':!*.md' ':!**/tests/**' ':!**/tests.rs' ':!*.test.ts'` prints only
  `xtask/src/duplication.rs` (the ratchet, 7.0 → 6.9). No wire, method,
  error code or stored row changes. No WASM difference can hide in
  test-only code.
- **Test names and paths.** I took every snake_case name in the Test
  column of every `AG-*`, `EX-*`, `FW-*` and `VX-*` row (111, 67, 10 and 1
  names) and ran `git grep -w -F 'fn <name>'`: all exist. Every file path
  in those columns exists, except one (R5).
- **The new tests, against plan section 7.1.** T1
  (`each_party_quotes_the_other_and_both_deals_agree`) accepts both cross
  quotes and waits for `agreed` on both nodes, and checks `mine` for each
  side. T2 adds `ended-unconfirmed` with `claimed: false`, `failed` with
  `reservation-lost` and `cancelled` with `other-commitment-failed`. T3
  reaches `quote-author-only` in `cancel_at` (the owner is not the row's
  `quote_author_did`) and checks that the row and `seq` do not change. T4
  checks the version-1 card `not-formed` and the version-2 card `quoted`
  on both nodes. T6's `refuse_confirm_number` counts per method from 0
  (`seen` in `FakeScheduling::handle`), so `1` refuses only the second
  confirm, and the test checks both releases. T7 checks the stored,
  refused card with reason "terms differ from the quote", no agreement row
  and no snapshot. T8 drops one disclosure and sees `not-disclosed`. T10's
  three Hub cases test the signing gate, the six reason lines, the waiting
  line, the cap line and the cancel loop (a refused id is not counted).
  T12 reads `roym.toml`. T13 records the state pair after each of the four
  steps and compares the lists.
- **The AG-9 Deviation** (D-M08C8-5) matches `cancel_at`
  (`progress_ops.rs`) and its test.
- **D-M08C8-3.** The eight VX pointers are the plan's, row by row.
- **D-M08C8-4.** Every Differences row has its target edit, except the
  FW-7 pointer (R11) and the integrated spec part of "Agreement life"
  (R6). The card count says ten in all three places, and matches
  `CARD_TYPES`. "barter" is gone from the overview and the extensions
  doc.
- **D-M08C8-6.** The multilingual bullet is at the end of its Deviations;
  `QuoteTranslation` and `RequestPayload` do not exist; `listing.rs` and
  `person.rs` keep `translations`.
- **Front matter.** `roym-agreements` and `roym-extensions` are `done`
  with `living-docs-touched` and `demo:` filled; the overview stays
  `draft` with its M08C task ticked. "Lints, licenses & checks" passed, so
  `check-change-docs` passes.
- **Living docs.** The developer guide's `availability.*` paragraph
  matches `crates/roym_scheduling/src/app/availability.rs` and
  `roym_core::method::scheduling` (fields and answers). The `formed_as`
  values match `FormedAs`. The requirements spec's commitment states match
  `CommitmentState`, and the cancel rule matches `apply_cancel`. The
  traceability rows say seven services and link `roym_scheduling`. The
  step 9 grep (`barter`, `BookingMode`, `request.set`, `request.*`,
  `BookingProgressPayload`, `InteractionReceipt`) over the seven living
  docs finds nothing. No added living-doc line names a slice or change
  doc.
- **Backlog.** The rows of plan section 8 are updated as planned: the
  as-listed row targets M08D with its trigger, the "withdraw a sent quote"
  row is narrowed and drops `D-06C-3`, `enquiry.set` is renamed, the demo
  row lists the six stories, `RECORD_TYPES` has no line numbers. task.md
  section 7 has its Result column. PR #402 closes its own gap, so no new
  row is needed.
- **Hindi table.** Every key that an unreviewed slice added or changed is
  in the table (I compared the `+key =` lines of each squash commit since
  `3dfada58` with the table: none is missing). See R12 for keys that
  should not be there.
- **AGENTS.md rules.** Every changed test file is under 800 lines (the
  largest is `decide.rs`, 759). No new test function is over 100 lines.
  No added code line names a plan, slice or review id. Imports are
  grouped; the new code has no long inline paths, except the
  `syneroym_roym_core::progress::AgreementState` and
  `syneroym_roym_core::transaction::QuotePayload` paths in
  `refuse/version.rs` (fold into R1's fix). The duplication ratchet is
  lowered to match (6.69%).

### Counts

Round 1: blocker 0, major 3 (R1, R2, R3), minor 10 (R4 to R13).
**13 open.**

### Process note (no finding)

PR #403 holds the commit of PR #402. Merge #402 first. If it is
squash-merged, rebase #403 on the new `main`, so the fix is not applied
twice.

### R1 — The AG-35 Deviation is false for `quote-expired`, and its test cannot tell an ended deal from an open one (major)

*Where:* `docs/planning/changes/roym-agreements/change.md:1535` (the AG-35
bullet) and the AG-35 row (`:127`);
`crates/roym_transaction/src/app/tests/refuse/version.rs:308`
(`revision_after_a_deal_end_is_refused_with_its_real_code`, the seeded
row at `:354`); `crates/roym_transaction/src/app/decide.rs:102` and `:217`
(`handle_refusal` writes `refused:<half>`);
`crates/roym_transaction/src/app/decline_ops.rs:360`.

*Problem.* The bullet says that a `not-formed` deal with a deal-level
reason "(`slot-taken`, `quote-expired`, an extension reason)" has a filed,
unrefused counterparty half, so `quote.set` answers
`quote-already-accepted`. For `quote-expired` this is false. The writer
ends such a deal through `handle_refusal`, which writes the row
`refused:<counterparty half record id>`. `has_unrefused_counterparty_half`
skips a half that has this row. So `quote.set` goes on to
`is_deal_ended`, which is true, and answers `quote-ended`. Only
`slot-taken` and the extension reasons (through `handle_not_formed`)
write no `refused:` row.

The test did not catch this because it does not reach any end. It writes
an `AgreementRow` by hand with a counterparty half and a `state`. The
first check in `quote.set` looks only at the half and the `refused:`
row, never at `state`. The test passes the same with `state:
Some(AgreementState::Agreed)`: it proves the existing
`revision_after_acceptance_is_refused` again, three times. The
Deviation's "Different from the C8 plan" bullet says seeding is enough
because "the criterion is what `quote.set` answers after an end". But the
answer depends on the rows the real end writes (`refused:`), which the
seed leaves out. That is exactly the case that is wrong.

*Failure case.* I drove a real `quote-expired` end with `decide::run` after
the quote's expiry: the row is `not-formed`, `quote-expired`. A new
version through `quote_ops::set_at` answers
`{"code":-32602,"message":"quote-ended"}`. The Deviation tells a reader
`quote-already-accepted`.

*Fix.* (1) In the AG-35 bullet, remove `quote-expired` from the list. Say
that a `not-formed` deal whose half was refused by the writer
(`quote-expired`, `quote-superseded`, `quote-already-agreed`) answers
`quote-ended`, and only `cancelled`, `closed`, and `not-formed` with
`slot-taken` or an extension reason answer `quote-already-accepted`.
(2) Make the test reach the ends with the rows they really write:
`cancelled` with `progress_ops::cancel_at` on an agreed deal (as
`cancel.rs` does), `not-formed` `slot-taken` with `decide::run` and the
reserve stub (as `losing_the_last_seat_ends_not_formed`), and add a
`not-formed` `quote-expired` case with `decide::run` after the expiry that
asserts `quote-ended`. `closed` can stay seeded if driving it is long,
but then say so in the doc comment. (3) Rewrite the "Different from the
C8 plan" bullet to match. (4) While editing `version.rs`, import
`AgreementState` and `QuotePayload` instead of the two inline
`syneroym_roym_core::…` paths.

*Status:* Fixed (9213a2e1). Proof: with the writer's refused-row write disabled, the `quote-expired` case failed with `quote-already-accepted`; the write was restored.

### R2 — The integrated spec's records table still leaves out `deal-decline` and `step`, and its paragraph about the missing types is false (major)

*Where:* `docs/roym-integrated-experience-spec.md:478-494` (the table
"Records and what each one proves") and `:511-515`; plan section 9
("Records table … add `deal-decline` and `step` … The paragraph at
`:508` to `:512` … name the card types that are not in the records
list, from the code"); `crates/roym_core/src/record.rs` (`RECORD_TYPES`).

*Problem.* Plan section 9 lists this edit, and the exit criterion says
every statement of section 9 is true. The branch does not touch the
table. `RECORD_TYPES` holds `deal-decline` and `step`, and both are
signed records a person makes, but the table that says what each signed
record proves has no row for them. The paragraph under it says "Two
types in the card table carry a *Signed by* column but are not in the
list above", naming `payment-request` and `agreement-progress`. With
`deal-decline` and `step` also missing, that count is wrong.

*Failure case.* A reader asks what a signed `deal-decline` proves (for
example, that the counterparty withdrew an enquiry at a stated time). The
spec that is meant to say this for every record has no answer, and its
own paragraph says only two types are left out.

*Fix.* Add the two rows: `deal-decline` (signed by the decliner; proves
that this party declined this quote or enquiry, or withdrew its own
enquiry, at this time; does not prove why) and `step` (signed by the
party the extension's manifest allows; proves that this party recorded
this step for this commitment; does not prove the work happened). Then
rewrite the paragraph from the code: which card types of `CARD_TYPES` are
not in the table (`payment-request`, `agreement-progress`) and why. Add
the spec to the agreements doc's `living-docs-touched` if it is not
there (it is).

*Status:* Fixed (d208243a)

### R3 — task.md says `mise run verify` passed, but no run is recorded, and the CI test shards had not finished (major)

*Where:* `docs/planning/milestones/M08C-deal-core-and-extensions/task.md:442`
("`mise run verify` passed"); `status.md:30` (the C8 row); plan step 11.4
and the exit criterion "`mise run verify` with no `--skip` passes; the
result is in the C8 row"; AGENTS.md "Mandatory Pre-Completion
Verification".

*Problem.* The C8 row lists only targeted runs (`roym-transaction`,
`roym_deal_e2e`, Vitest, `roym-core`, the four xtask checks, clippy) and
says "CI runs the full suite on push". It records no `mise run verify`
run. task.md states that it passed. At review time `gh pr checks 403`
shows the six test shards still pending, so CI does not show it either.
The row also says "The 13 rows of the plan's section 3 that had no test",
and task.md says "thirteen rows". The plan (after P10) says 12 rows (11
AG rows and EX-4) and 13 tests.

*Failure case.* M08C is marked done in task.md, the overview and the
roadmap on the strength of a verify run that nobody can find. If a test
shard fails, the done docs already say it passed.

*Fix.* Run `mise run verify` with no `--skip` on the final commit (in the
background, sandbox off), and write its summary line into the C8 row, or
cite the CI run id once all shards pass. Until then, remove "`mise run
verify` passed" from task.md. Change "13 rows" and "thirteen rows" to
"12 rows" (13 new tests).

*Status:* Fixed (2db84e0a)

### R4 — The AG-45 Test column dropped three tests that exist, and names none for "a full slot ends `not-formed`" (minor)

*Where:* `docs/planning/changes/roym-agreements/change.md:161` (AG-45);
plan section 3.1, row AG-45.

*Problem.* The plan's AG-45 line names
`instant_needs_an_offering_open_to_anyone`
(`crates/roym_core/src/listing/as_listed/tests.rs:78`),
`the_cap_makes_an_instant_offering_wait` and
`a_failing_certificate_makes_the_offering_wait`
(`as_listed_owner.rs:246`, `:312`). The last one is the real name of the
wrong `a_failing_certificate_on_transaction_answers_as_confirm_first` on
`main`, so it was meant to replace it. The new column has none of the
three. These are the only tests of three parts of the criterion:
`open_to` must be `anyone`, the owner's node waits at `instant_cap`, and
it waits while signing fails. The criterion's "A full slot ends
`not-formed` with `slot-taken`, with no fallback" is the writer's
decision; the plan says `losing_the_last_seat_ends_not_formed` covers it,
but that name is not in the column either.

*Failure case.* A reader checks AG-45's "otherwise it refuses with
`instant-not-allowed`" for `open_to` other than `anyone` and finds no
test named for it, though one exists.

*Fix.* Add the three names to the Unit and Service parts of the AG-45
column, and `crates/roym_transaction/src/app/tests/decide.rs`
(`losing_the_last_seat_ends_not_formed`) for the full-slot end.

*Status:* Fixed (d208243a)

### R5 — The AG-12 Test column names a file that does not exist (minor)

*Where:* `docs/planning/changes/roym-agreements/change.md:126` (AG-12).

*Problem.* The column names
`crates/roym_transaction/src/app/tests/sync/tests.rs`
(`test_progress_fork_detection`). The test is in
`crates/roym_transaction/src/app/sync/tests.rs:12`. The C8 row says every
name was checked with `git grep`; the name was, the path was not.

*Failure case.* A reader opens the named path and finds nothing.

*Fix.* Use `crates/roym_transaction/src/app/sync/tests.rs`. Check the
paths of every column with a loop like the names loop (`[ -e <path> ]`).

*Status:* Fixed (d208243a)

### R6 — The new state diagram puts `expired` and `not-formed` under the wrong states (minor)

*Where:* `docs/roym-integrated-experience-spec.md:545-548`.

*Problem.* The diagram draws `declined` under `quoted`, `expired` under
`accepted`, and `cancelled / not-formed` under `agreed`. A quote expires
while it is `quoted` (nobody accepted). `not-formed` is the writer's
decision on an `accepted` deal (`slot-taken`, `quote-expired`,
`quote-superseded`); an `agreed` deal never becomes `not-formed`
(`AgreementState::NotFormed` is only set by the decision). Only
`cancelled` follows `agreed`. `declined` also follows `enquiry` (an
enquiry decline or withdrawal).

*Failure case.* A developer reads the diagram and writes Hub code that
expects `not-formed` after `agreed`, or `expired` only after an
acceptance.

*Fix.* Draw `declined` and `expired` under `quoted` (and `declined` also
from `enquiry`), `not-formed` under `accepted`, and `cancelled` under
`agreed`. Check it against `deal_state` in `transaction.thread`.

*Status:* Fixed (d208243a)

### R7 — The architecture doc's list of `transaction` collections is not complete, and one word changed meaning (minor)

*Where:* `docs/system-architecture.md:1159` and `:1270`;
`crates/roym_transaction/src/app.rs` (the collection constants).

*Problem.* (1) The sentence "`transaction` keeps its state in …" reads as
the full list, but it leaves out `sync_state`, `drive_state` and
`drive_pending`, which `app.rs` defines and `ensure_collections` creates.
The plan says "Step 9 reads the full list from the code before writing."
(2) "The signing `agreement-progress` snapshot writes the reason" was
"signed" on `main`; "signing" is not a word that fits a snapshot.

*Failure case.* An operator who restores a node from the doc's list
misses the driver's state.

*Fix.* Add the three collections (or say "among others" and name only the
ones the sentence needs). Change "signing" back to "signed".

*Status:* Fixed (d208243a)

### R8 — Two new as-listed tests prove less than their names say (minor)

*Where:* `crates/roym_transaction/src/app/tests/as_listed_owner.rs:691`
(`a_full_slot_still_gets_an_instant_quote`, `:718`, `:723`);
`crates/roym_transaction/src/app/tests/as_listed_cancel.rs:48`, `:69`.

*Problem.* (1) The full-slot test fills the slot with
`f.scheduling.take_seat`, then replaces the fake's `reservation.prepare`
with its own stub. The answer path calls only `prepare` (`answer.rs`,
`SlotCheck`), and neither the fake's nor the real `prepare`
(`roym_scheduling/src/app/prepare.rs`) reads seats. So `take_seat` has no
effect, and the test passes the same with a free slot. What it really
shows is "the answer reserves nothing and does not look at seats". (2)
The cancel test asserts after the cancels that no waiting row has
`cap-reached`, but never asserts that one had it before. My probe shows
it did (`["cap-reached"]` before, `[]` after), so the test works today,
but a change to the fixture that stops the cap line from showing would
leave the last assert true for the wrong reason.

*Failure case.* (1) A later change makes `prepare` refuse full slots (so
the owner's node quotes into a slot it knows is full no more). The test
still passes, because its stub never looks. (2) The cap rule changes
and the `waiting` list is empty from the start; the test still passes.

*Fix.* (1) Keep the fake's `prepare` (give the listing the fake's
`FAKE_LISTING` id and window, as the other slot tests do), so the seat
state is the fake's real state; or drop `take_seat` and rename the test
to what it checks (for example
`the_answer_quotes_a_slot_without_reserving_it`). (2) Add
`assert!(before.waiting.iter().any(|w| w.reason == "cap-reached"))`
before the cancels.

*Status:* Fixed (3f6bdb78). Proof: with the tap cap raised to 3 while two places were held, the new cap-line assert failed; restored.

### R9 — PR #402: the new helper copies an existing one, and its fallback key can never match (minor)

*Where:* `crates/roym_transaction/src/app/as_listed_ops/accept.rs:222`
and `:238` (`held_enquiry_id`);
`crates/roym_transaction/src/app/as_listed_ops/status.rs:160`
(`held_enquiry`); `crates/roym_transaction/src/app/tests/as_listed_accept.rs:521`.

*Problem.* (1) `held_enquiry_id` reads `ENQUIRY_HISTORY`, decodes UTF-8
and runs `verify_enquiry`, the same body as `status.rs`'s
`held_enquiry` (which also returns the issuer). AGENTS.md asks to reuse
an existing helper. (2) When the envelope is missing or does not verify,
`declined` falls back to the enquiry record id. No decline store is
keyed by a record id, so this lookup always answers "not declined", and
the auto-accept goes on to sign. The commit says the fallback keeps
"no other caller" changed, but `declined` has one caller. On today's
paths the envelope is stored before the `as_listed` row, so the case is
rare (a backup import of the row without its history is the likely
one); still, the check fails open. (3) The second test case writes a
`DeclineRow` whose `deal` is the record id; a real row has the enquiry
id there (`payload.deal`). The lookup reads only the key, so the test
still proves the fix, but the fixture shows a row the code never writes.

*Failure case.* A restored node holds an `as_listed` row whose enquiry
envelope is missing, and a decline row for that enquiry. The next
driver pass signs the quote with no person at the screen.

*Fix.* Move one `held_enquiry` helper to `as_listed_ops` (the parent
module) and call it from `status.rs` and `accept.rs`. When it answers
`None`, make `auto_accept` show the quote (`not-complete`, which it
already uses when the listing does not verify) instead of looking up a
key that cannot match. Set `deal: enquiry2_id.clone()` in the test row.

*Status:* Fixed (b212036d). Proof: with the missing-envelope case falling back to the record id, `a_tap_with_no_enquiry_envelope_is_shown` failed with `Accepted`; the lookup was restored.

### R10 — An AG-49 test asserts "no decline" under a key no decline uses (minor, pre-existing)

*Where:* `crates/roym_transaction/src/app/tests/as_listed_owner.rs:563`
(`a_resumed_answer_whose_consent_passed_ends_without_a_card`), the
assert at `:602-607`. Named in AG-49's Test column by C8.

*Problem.* This is the same key mistake that PR #402 fixed in product
code. The test asserts that `LEDGER` has no row at
`decline_ops::decline_id(&enquiry)`, where `enquiry` is the enquiry
**record** id (from `tap`). The owner's decline is keyed by the enquiry
id (`resolve_declined_target` answers `e_payload.enquiry_id`), so this
row can never exist, and the assert is always true. The test's claim
"the owner sends no decline card for a tap that ended" is not checked.

*Failure case.* A change makes the owner's node send a `deal-decline` for
a tap whose consent passed. The test still passes.

*Fix.* Derive the enquiry id (`transaction::derive_enquiry_id(CONVERSATION,
&peer_did, 1)`, as PR #402's test does) and use it for the key, or,
better, assert that `f.host.sent_cards()` holds no `deal-decline` card.

*Status:* Fixed (3f6bdb78). Proof: with the consent-expired resume sending a decline card, the new sent-card assert failed; restored.

### R11 — The FW-7 row has no "Narrowed" pointer, but the Differences row says it is done (minor)

*Where:* `docs/planning/changes/roym-message-forwarding/change.md:72`
(FW-7); `docs/planning/changes/roym-agreements/change.md`, Differences
row "FW-7 … Done (C8)"; plan D-M08C8-1, D-M08C8-4 and section 3.3 ("C8
adds no `FW-*` text, except the FW-7 pointer of D-M08C8-4").

*Problem.* FW-7's criterion says a forwarded quote "verifies as it does
today", and the forwarding doc's Deviation "Forwarded records (FW-7)"
narrows it (visible fields only). D-M08C8-1 says a narrowed row ends with
"Narrowed: see Deviations, \"<bullet title>\"." The FW-7 Test column has
no such line, and the forwarding doc is not in the diff. The Differences
row is still marked "Done (C8)".

*Failure case.* A reader of FW-7 alone expects a forwarded quote to show
its price.

*Fix.* Add `Narrowed: see Deviations, "Forwarded records (FW-7)".` (with
the bullet's exact title) to the FW-7 Test column.

*Status:* Fixed (d208243a)

### R12 — status.md: the C3c2 sentence is missing, and the Hindi table holds keys the owner already reviewed (minor)

*Where:* `docs/planning/milestones/M08C-deal-core-and-extensions/status.md:21`
(C3c2), `:30` (C8), `:35` (the table header); plan step 10.3 and its exit
criterion ("the C3c2 row says its review was not recorded").

*Problem.* (1) The C3c2 row has no sentence about its Hindi review. (2)
The table header says it lists the changed keys "minus the keys that a
status row above says the owner reviewed (C2a, C3b1, C3b2, C4b, C6b)".
It has 156 keys. The keys that the unreviewed commits (C1b, the Engage
fix, C3a1, C3c2, C4a, C7a, C7b) add or change, minus the ones a reviewed
commit changed later, are 106. About 49 rows come only from reviewed
slices, for example `commitment-failure-title` and
`commitment-state-failed` (C3b2), `quote-size-line` (C2a) and
`receipt-quote-by`. The owner will review more than needed; the header
does not say what was done. (3) The C8 row's "Plan review by" says
"round 1", but there were two rounds (both Claude Sonnet 5.5).

*Failure case.* The owner trusts the header and thinks the C3b2 messages
were never reviewed, or spends time on 49 rows again.

*Fix.* Add the plain sentence to the C3c2 row. Rebuild the table from the
per-commit diff (keys of reviewed commits out), or change the header to
say what it holds. Write "rounds 1, 2" in the C8 row.

*Status:* Fixed (2db84e0a)

### R13 — The EX-17 cell says the slot search is clean, but `catalog` still describes itself as holding availability (minor)

*Where:* `docs/planning/changes/roym-extensions/change.md:94` (EX-17);
`crates/roym_catalog/src/app.rs:5`.

*Problem.* The cell says the search "finds no `availability`, `booking`
or `seat` code in `crates/roym_catalog/src`". The catalog module doc
still says the service holds "unsigned availability state". That was
true before availability moved to `scheduling`. It is a comment, not
code, but it is a false statement in the crate the criterion is about,
and the cell's result hides it.

*Failure case.* A developer reads the catalog module doc and looks for
availability there.

*Fix.* C8 changes no product code, so either say in the EX-17 cell that
one stale module comment names availability and add a backlog row to fix
it, or let the fix session change that one doc comment (a comment-only
change) with the owner's OK.

*Status:* Fixed (d208243a)

## Code review round 2 — Claude Opus 5.5, 2026-11-29

This round checks the fixes of round 1 on branch `feat/m08e-c8-closeout`
at `b2ec83bd`, main checkout (not a worktree), `git pull` up to date. The
branch was rebased onto `main` after PR #402 merged as `9b1cec7c`, so
round 1's commit is now `60de580c`. The fix commits are `9213a2e1` (R1),
`b212036d` (R9), `3f6bdb78` (R8, R10), `d208243a` (R2, R4 to R7, R11,
R13), `2db84e0a` (R3, R12) and `b2ec83bd` (statuses). I read `git diff
60de580c..HEAD` in full.

The fix session added the item id to the end of each round 1 heading
("… (major)R1"). This round removes those suffixes, so the headings read
as written. No other reviewer text was changed.

**CI.** `gh pr checks 403` on `b2ec83bd` (run 46177937393): every job
**passed**: "Lints, licenses & checks", Playwright E2E, Test 1/6 to 6/6,
"CI Pipeline" and the CLA check. This is the full-suite proof that R3
asked for.

**Tests I ran** (targeted only; the tree was clean after each):

- `cargo nextest run -p syneroym-roym-transaction`: 300 passed, 0
  skipped (the C8 row says 300).
- `cargo xtask check-file-lengths`: passes. The largest changed test file
  is `as_listed_accept.rs`, 625 lines.
- A temporary print at the end of `deal_ended` in `refuse/version.rs`:
  `Cancelled` reaches `cancelled`, `SlotTaken` reaches `not-formed` /
  `slot-taken` with no `refused:` row, `Closed` is `closed`, and
  `QuoteExpired` reaches `not-formed` / `quote-expired` with a `refused:`
  row. So each case reaches the end it names (see R14 for why the test
  should say so itself).

### Round 1 items

| Item | Result |
| --- | --- |
| R1 | Fixed (9213a2e1), verified. The AG-35 bullet now splits the ends by the `refused:` row: `cancelled`, `closed`, and `not-formed` with `slot-taken` or an extension reason answer `quote-already-accepted`; `quote-expired`, `quote-superseded` and `quote-already-agreed` answer `quote-ended`. The test drives `cancelled` (`decide::run` then `cancel_at`), `slot-taken` (the fake's one seat taken, then `decide::run`) and `quote-expired` (`decide::run` after the expiry), and seeds only `closed`, which its doc comment and the rewritten "Different from the C8 plan" bullet say. The `quote-expired` case asserts `quote-ended`. The two inline paths are now imports. New, smaller point: R14. |
| R2 | Fixed (d208243a), verified. The records table has `deal-decline` and `step` rows, and the paragraph now names only `payment-request` and `agreement-progress`, which matches `CARD_TYPES` against the table. |
| R3 | Fixed (2db84e0a), verified. task.md no longer claims a `mise run verify` run and says "12 rows … (13 new tests)". The C8 row says verify was not run locally and CI runs the suite. CI has now passed on `b2ec83bd` (above), so the exit criterion is met through CI, as the review prompt allows. |
| R4 | Fixed (d208243a), verified. AG-45 names `instant_needs_an_offering_open_to_anyone`, `the_cap_makes_an_instant_offering_wait`, `a_failing_certificate_makes_the_offering_wait`, the renamed `the_answer_quotes_a_slot_without_reserving_it` and `losing_the_last_seat_ends_not_formed`. |
| R5 | Fixed (d208243a), verified. AG-12 names `crates/roym_transaction/src/app/sync/tests.rs`. |
| R6 | Fixed (d208243a), verified. The diagram has `declined` under `enquiry` and `quoted`, `expired` under `quoted`, `not-formed` under `accepted` and `cancelled` under `agreed`. |
| R7 | Fixed (d208243a), verified. The list has all 19 collections of `app.rs`, `sync_state`, `drive_state` and `drive_pending` included, and "signed" is back. |
| R8 | Fixed (3f6bdb78), verified. The slot test is renamed `the_answer_quotes_a_slot_without_reserving_it`, `take_seat` is gone, and the doc comment says what it checks. The cancel test asserts `cap-reached` before the cancels. The plan's T9 row uses the new name. |
| R9 | Fixed (b212036d), verified. One `held_enquiry` now lives in `as_listed_ops.rs` and both `status.rs` and `accept.rs` call it. `declined` answers `None` when the envelope is missing or does not verify, and `auto_accept` then shows the quote as `not-complete` instead of signing. The new test `a_tap_with_no_enquiry_envelope_is_shown` drops the envelope with a decline row in place and sees `Shown("not-complete")` and no agreement. The test row's `deal` is now the enquiry id. New, smaller point: R15. |
| R10 | Fixed (3f6bdb78), verified. The assert now reads `f.host.sent_cards()` and checks that no body has `"type": "deal-decline"`. `Card` serializes `card_type` as `type` (`crates/roym_core/src/card.rs`), so the check can fail. |
| R11 | Fixed (d208243a), verified. FW-7 ends with `Narrowed: see Deviations, "Forwarded records (FW-7)".` |
| R12 | Fixed (2db84e0a), verified. The C3c2 row says its Hindi review was never recorded. The table has 106 keys; I compared it with my own per-commit list from round 1, and the two sets are equal. The C8 row says "rounds 1, 2". |
| R13 | Fixed (d208243a), verified. The EX-17 cell names the stale module comment, and a backlog row targets it to M08D. |

### Counts

Round 2: blocker 0, major 0, minor 2 (R14, R15). All 13 round 1 items
are verified fixed. **2 open.**

### R14 — The AG-35 test does not check that each case reached its end (minor)

*Where:* `crates/roym_transaction/src/app/tests/refuse/version.rs`
(`deal_ended`, the `match end` block; `revision_after_a_deal_end_is_refused_with_its_real_code`).

*Problem.* `deal_ended` drives each end, but only `cancel_at` fails loudly
if its step does not happen. For `SlotTaken` it calls `decide::run(…)
.expect(…)`, which checks only that the call did not error; `Ok(true)`
(agreed) also passes. An `agreed` deal also answers
`quote-already-accepted`, so if the seat setup stops filling the slot
(for example the fake gets two seats, or the slot window changes), the
`SlotTaken` case silently tests an open deal, which is the round 1
problem again. My probe shows each case reaches its end today.

*Failure case.* `SEATS_PER_SLOT` in `hooks_fake.rs` becomes 2. The writer
agrees the "slot-taken" deal. The test still passes, and AG-35 cites it
for `slot-taken`.

*Fix.* At the end of `deal_ended`, read the agreement row and assert its
`state` and `state_reason` for the case (`cancelled`; `not-formed` with
`slot-taken`; `closed`; `not-formed` with `quote-expired`), and for
`QuoteExpired` that the `refused:<half>` row exists.

*Status:* Fixed (10ad1bf1). Proof: with `SEATS_PER_SLOT` set to 2, the slot-taken case failed with `Some(Agreed)` instead of `Some(NotFormed)`; restored.

### R15 — The R9 fix changes product code in C8, and no doc says so (minor)

*Where:* `crates/roym_transaction/src/app/as_listed_ops.rs`,
`as_listed_ops/accept.rs` and `as_listed_ops/status.rs` (b212036d); plan
section 4 ("No production `.rs` … file changes"), section 10 ("No
production file changed"), section 11; the agreements doc's "Different
from the C8 plan" bullets (AG-49 is the row it touches).

*Problem.* `git diff --name-only origin/main...HEAD -- ':!*.md'
':!**/tests/**' ':!**/tests.rs' ':!*.test.ts'` now prints the three
`as_listed_ops` files (and `xtask/src/duplication.rs`). The change is
right, and round 1 asked for it. But it changes what a node does: a tap
whose held enquiry envelope is missing or does not verify was signed
before and is now shown as `not-complete`. The plan's step 8 check and
exit criterion say no product file changes, and the agreements doc,
which owns AG-49, records only two differences from the C8 plan, both
about test placement. task.md's "C8 result" names only PR #402 as the
code change.

*Failure case.* A reader of the done docs trusts "C8 changes no product
code" and does not look at `auto_accept` when a restored node shows an
as-listed quote as `not-complete`.

*Fix.* Add a bullet to the agreements doc's "Different from the C8 plan":
C8 changes `auto_accept` (`as_listed_ops/accept.rs`) so that a tap whose
held enquiry envelope is missing or does not verify is shown as
`not-complete` and never signed, and moves `held_enquiry` to
`as_listed_ops.rs` for `status.rs` and `accept.rs`; the test is
`a_tap_with_no_enquiry_envelope_is_shown`. Add
`a_tap_with_no_enquiry_envelope_is_shown` to the AG-49 Test column, and
say the same in one sentence of task.md's "C8 result".

*Status:* Fixed (e1a3a0ce)

## Code review round 3 — Claude Opus 5.5, 2026-11-29

This round checks the fixes of round 2 on branch `feat/m08e-c8-closeout`
at `374a6294`, main checkout (not a worktree), `git pull` up to date. The
fix commits are `10ad1bf1` (R14), `e1a3a0ce` (R15) and `374a6294`
(statuses). I read `git diff fede054a..HEAD` in full: one test file and
four docs.

**CI.** `gh pr checks 403` on `374a6294` (run 46215357342): "Lints, licenses
& checks", Playwright E2E and the CLA check **passed**; Test 1/6 to 6/6
were still **pending**. The last full green run is on `b2ec83bd` (run
46177937393, every job passed). Since then the only code change is the
assertions that R14 added to `refuse/version.rs`, and I ran that crate
(below). Before merge, read `gh pr checks 403` again.

**Tests I ran:** `cargo nextest run -p syneroym-roym-transaction`: 300
passed, 0 skipped.

### Round 2 items

- **R14 — Fixed (10ad1bf1), verified.** `deal_ended` now reads the
  agreement row after each end and asserts `cancelled`; `not-formed`
  with `slot-taken`; `not-formed` with `quote-expired` and the
  `refused:<half>` row (through `decide::refused_id` and `RefusedRow`);
  and `closed`. These are the same states my round 2 probe printed. The
  fix note's proof (two seats make the slot case fail with `Agreed`) is
  the failure case of R14.
- **R15 — Fixed (e1a3a0ce), verified.** The agreements doc has a bullet
  under "Different from the C8 plan" that says what `auto_accept` now
  does with a missing or unverified held enquiry, why, where
  `held_enquiry` moved, and the test. AG-49 names
  `a_tap_with_no_enquiry_envelope_is_shown`, and task.md's "C8 result"
  says C8 changes this one product path.

I found no new problem in the fix commits.

### Counts

Round 3: blocker 0, major 0, minor 0. R14 and R15 are verified fixed.
Every finding of rounds 1 and 2 (R1 to R15) is closed. **0 open.**
