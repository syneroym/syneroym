# M08D slice D1 — review

*Reader: the developer who fixes the D1 plan and writes the D1 code, and the project owner. This file holds the review findings for slice D1 (the intent record in `catalog`). Plan review findings are P1, P2, …. Code review findings are R1, R2, …. Ids are never renumbered.*

## Plan review round 1 — Claude Sonnet 5.5, 2026-11-30

Plan reviewed: [slice-d1-implementation-plan.md](slice-d1-implementation-plan.md) (written by Claude Opus 5.5, on `docs/roym-intents-change-doc`, PR #406).
Checkout: the main checkout, branch `docs/roym-intents-change-doc` (pulled; already up to date). `origin/main` is `b953571e`. This branch changes only docs, so I checked every code fact in the working tree, which equals `main`. This is round 1, so there are no earlier items to re-check.

**Change docs.** I read all four docs of the prompt: [roym-intents](../../changes/roym-intents/change.md) (all of it), [roym-value-exchange](../../changes/roym-value-exchange/change.md) (VX-1, VX-4), [roym-intent-matching](../../changes/roym-intent-matching/change.md) (IM-1, IM-2) and [roym-agreements](../../changes/roym-agreements/change.md) (AG-44, AG-45, AG-48). `task.md` names the same four for D1, so no doc is missing from the list. I also read the forwarding and extensions docs, both D0 review files, and the M08C review files for the kinds of findings before.

**Summary:** 0 blocker, 3 major, 16 minor. 19 open.

### What was checked and found correct

- **All 55 file:line links of the plan resolve.** I resolved each link by script and read the target line. Every one names the item the plan says (examples: `record.rs:20` and `:38`, `listing.rs:29`, `:49`, `:501`, `:515`, `router.rs:32`, `membership.rs:73`, `deal.rs:198`, `api.rs:27`, `moderation.rs:71`, `scheduling.json:12`, `record_forward.rs:19`, `:93`, `envelope.rs:72`, every `SCHEMA_VERSION` line). Only the lines that D1a itself moves will be stale, and steps A0 and B0 check them again.
- **The rename counts are right.** `git grep -il listing` outside `docs/` gives 297 files, as the plan says. The Hub's `.ts` files hold `listing` 682 times (counted with `grep -o`). 14 files in `method_shapes/` carry the name (13 `listing_*.json` and `quote_from_listing_missing.json`). `dual_build_parity` has 283 `fn scenario_`; the highest number is 292, so 293 to 297 are free. 35 Hub `.ts` files hold a wire name (the plan says 36). The platform-fixture and plain-English groups (8 and 18 files) are what the plan says. `bindings.rs` of the Roym crates is gitignored (`.gitignore:60`).
- **The start values of the component size table are the "after" column of M08C's C7b table** (`task.md`, "C7b sizes"), byte for byte. The D1b split of limits is right: `catalog`, `directory` and `transaction` call the new record code (+15%). `profile`, `scheduling`, `conversation` and `web` stay on +40 KB, as the intents doc says ("Size of the components").
- **The want-time and area rules match the intents doc, Q8.** `Area` has `Bbox`, `Circle { lat_e6, lon_e6, radius_m }` and `Named` ([area.rs:30](../../../../crates/roym_core/src/area.rs#L30)); `TimeWindow` has `earliest_secs` and `latest_secs` ([transaction.rs:112](../../../../crates/roym_core/src/transaction.rs#L112)). A multiple of 10,000 micro-degrees is 0.01 degree.
- **The 64 KiB measure matches the signer.** `signed_payload_bytes` uses `canonicalize_json_value` and `serde_json::to_vec`, as the draft check does ([envelope.rs:72](../../../../crates/signed_record/src/envelope.rs#L72)). The signer accepts every `i64` and `u64` (`walk_integers`), so the new numeric fields need no extra rule. A forward body may hold 160 KiB (`MAX_CARD_BODY_BYTES`), so a 64 KiB intent can be forwarded.
- **The deviation list is complete for what the plan changes.** I compared the plan with the intents doc row by row. The five rows of `## Deviations` (more Names rows, IN-10, IN-6 place 3, IN-12, IN-6 federated library) are written, and I found no sixth difference that the plan makes against the intents, overview, matching or agreements docs. (The things I did find are inside the plan, not against a doc: see P7, P10 and P14.)
- **The Hub claim "an id shown after Saved now starts with `int_`" is true.** `listing-saved` shows `res.listing_id` ([listings.ts:651](../../../../crates/roym_web/ui/src/screens/listings.ts#L651)).
- **The id prefix `int_` collides with nothing.** The other prefixes are `lst_`, `slot_`, `enq_`, `quo_`, `rsv_`, `rec_`, `sec_`.
- **The module layout works.** `listing.rs` with `listing/` moves to `intent.rs` with `intent/`; `as_listed/tests.rs` (501 lines) can take `as_listed/tests/golden.rs`; `record/tests.rs` already has `record/tests/wire_words.rs`, which holds `find_old_words`. Near-cap files are named in section 7.3. `roymctl` `transaction.rs` has 755 production lines, so its 863 total is fine.
- **The test names of the plan that exist today do exist:** `each_refusal_has_its_code`, `a_listing_with_empty_payee_refuses_price_not_fixed`, `each_mapping_row_builds_its_field`, `a_changed_field_anywhere_in_the_terms_fails_the_check`, `a_quote_with_the_listed_terms_is_accepted_with_no_person`, and the files `as_listed_enquiry.rs`, `as_listed_owner.rs`, `as_listed_accept.rs`, `as_listed_terms.rs`, `as_listed_fixture.rs`.
- **"How this is shown to an end user"** has the right shape: 3 end-user bullets for D1a, 5 for D1b, 3 developer bullets. It does not invent a story. (The dev-data claim in it is wrong: see P6.)

### The extra points of the prompt

- **The D1a / D1b cut.** The cut is clean on the main idea: D1b needs only the new names, and D1a needs nothing from D1b. D1a is *not* names only in three small places: the `Answers::Want` type change (P7), the clap names of `roymctl` that A1 would change (P4), and the false "starts empty" claim (P6). With P1 and P2 fixed, every D1b step can build.
- **The rename's reach.** The count of the plan is right. The places it misses are in P5 (guard scope and `find.rs`), P8 (living docs: `demo.md`, one dev-guide row, the requirements spec, the traceability matrix) and P2 (D1b fixtures). The Hub's `style.css` also holds the word 7 times (the `.listing-*` classes); it stays by Q2 (a), but the table of section 3.4 does not list the file (54 files, not 53 under `ui/src`).
- **Both builds.** The plan runs `mise run build:roym` before a parity run (rule at the head of section 6, and steps A2, A5, B11). `build:roym` also builds the Hub bundle. The rule is correct. One gap: A1 does not build the WASM components, so a rename that breaks only the `wasm32` build shows up late (P4).
- **`SCHEMA_VERSION`.** The table is right for what a bump means in the code: only the backup import and `status` read it. The scheduling row of D1b is inconsistent (P16). The plan's claim about what a bump does to old data is wrong (P6).
- **IN-8.** The proof is named: the golden test, the existing mapping and accept tests, parity 253 and 254, and story 50. The design of the golden file has one open point (P10). Parity 253 and 254 compare the WASM and native answers to each other, not to the old code, so the golden file is the only thing that proves "same as before".
- **Refusal codes.** Every code of the intents doc table has a row and a test. Codes the plan adds without a name or a test are in P12. The claim "parity 258" for `price-required` is wrong (P9).
- **IN-6.** Places in the plan: `directory.publish`, `publish-to-source`, the sender of a forward, the Hub receiver, the federated library. Two more paths are open (P14). A Rust test saves a want with `intent.set` and `kind: want`; this works (the catalog needs only signing enrolment, as `enrol_signing` does in the parity harness). The withdraw path of a want is broken as written (P3).
- **Size.** Start values and the new-record-code list are right (see "correct" above). `IntentPayload::validate` is 93 lines today and has no room for the new rules (P11).
- **`shop_address`.** Optional and filled by nobody before D2: consistent with IN-16. The field has no length bound, against the rule written at [listing.rs:37](../../../../crates/roym_core/src/listing.rs#L38) (P17).
- **Deviations.** Checked: nothing is missing against a change doc (see "correct").

### Owner questions — reviewer view

I do not answer for the owner. My view:

- **Q1 (one PR or two): (a), two PRs.** The cut is clean enough. I agree with the reason (a reviewer cannot see a behaviour change in a 253-file rename). Fix P1 and P2 first, because they change how D1b is cut into commits.
- **Q2 (Hub names): (a), wire names only.** It keeps the e2e selectors stable. The Hub guard must also cover what the Hub's e2e specs read (P5).
- **Q3 (payment methods in the quote form): (a), fill the payee only.** The form has no methods field today (`defaults.ts:69`, `FormValues` has no methods). (b) is a new feature. The new backlog row is right. Note that AG-48 itself lists no methods, so the deviation is a correction of the intents doc, not of the agreements doc.
- **Q4 (the searcher's node drops a want hit): (a).** The place is `verify.rs`, right after `verify_envelope`. It is two lines. One more: the directory's own import path has the same hole (P14).

### Findings

- [ ] **P1 — major.** *Where:* D1b; section 6.2, steps B1 and B2 (and the rule at the head of section 6: "the workspace builds … at its end").
  *Problem:* Step B1 removes `payment` and `PaymentTerms` from the record, but the same crate still reads them. `ready` and `fixed_payment` ([listing/as_listed.rs:124](../../../../crates/roym_core/src/listing/as_listed.rs#L124) to `:155`) and `terms_from_listing` / `counterparty_commitment` ([as_listed.rs:21](../../../../crates/roym_core/src/as_listed.rs#L21), `:105`, `:212`) take `&PaymentTerms`. B1 says the as-listed rules are "unchanged"; B2 changes them. `SetListingInput.payment` in `roym_catalog` ([listing_ops.rs:101](../../../../crates/roym_catalog/src/app/listing_ops.rs#L101)) also names the type, and 12 `PaymentTerms {` sites in 9 Rust files and about 22 `ListingPayload {` literals (25 grep hits, some are the type itself) in several crates build the old record.
  *Failure case:* The implementer commits B1 as written. `cargo build -p syneroym-roym-core` fails (`ready` reads a field that is gone). `roym_catalog`, `roym_transaction` and `roym_federated_query` fail next. The rule "each step builds and passes its named tests" is false for B1, and B2 to B5 each leave another crate broken until the last one.
  *Fix:* Say that B1, B2 and the fixture port of P2 are one build unit in `roym_core`: one commit that adds the new types, switches `ready`, `terms_from_offering` and `counterparty_commitment`, and removes `payment`. Or keep `payment` for one more commit and remove it in the step that ports the last user. Then say, per step, which crates build at its end, and check the rule at the end of B5 (the last crate that reads the record), not at every commit.
  *Status:* Open.

- [ ] **P2 — major.** *Where:* D1b; steps B3, B7, B8, B9; section 7.6; section 3.4.
  *Problem:* No step moves the existing fixtures from `payment` to `price` and `accepts`. Step B8 lists only new tests. Yet `SetIntentInput` has `deny_unknown_fields` ([listing_ops.rs:84](../../../../crates/roym_catalog/src/app/listing_ops.rs#L84)), so every existing test that sends `payment` to `intent.set` fails with `-32602`. Sites on `main`: a JSON `"payment"` block in about 19 Rust test files (3 in `roym_core`, 5 parity files, `method_contract/shapes.rs`, and 10 `substrate/tests/roym_*_e2e.rs`; two more hits in `roymctl` tests are payment commands, not this block); the shape file `listing_verify_good.json` holds `payment`, and the get, list and verify shapes need the new `kind`; at least 11 TypeScript files (`listings.ts`, `listings/editor.ts`, `quote_form/defaults.ts`, `as_listed_tap.ts`, 5 of their tests including `listings.test.ts`, `roym-deal.spec.ts`, `roym-hub.spec.ts`). Section 7.6 counts some of these but no step owns them. Also, step B9 names the wrong e2e files: `roym-deal.spec.ts` has no `.block-payment` selector (it has a JSON `payment` param at `:394`), and `roym-trust.spec.ts:84` uses `.block-payment` and `.payment-amount-input` but is not named. The selectors are at `hub-helpers.ts:159`, `roym-hub.spec.ts` (6 places: `:392`, `:520`, `:751`, `:805`, `:818`, `:1471`) and `roym-trust.spec.ts:84`.
  *Failure case:* B3 lands. `mise run verify` shows test failures in `roym_core`, the parity harness, `method_contract` and 10 substrate binaries, and `roym-trust.spec.ts` fails in Playwright only at the last gate, 20 minutes into the run.
  *Fix:* Add a step (or extend B3) "port the fixtures", and list the sites above by file. Name `roym-trust.spec.ts` and `roym-deal.spec.ts` (JSON param) in B9. Add the changed shape files to B8 (`intent_verify_good.json`, `intent_get_found.json`, `intent_list_with_rows.json` and every directory shape that embeds an offering payload).
  *Status:* Open.

- [ ] **P3 — major.** *Where:* D1b; D-D1-10; step B1 (`validate_times`) and step B3 (`write_version`); IN-5.
  *Problem:* `intent.withdraw` re-signs the stored payload through `write_version` (`withdraw` at [listing_ops.rs:502](../../../../crates/roym_catalog/src/app/listing_ops.rs#L502) calls `write_version`, defined at `:362`). Plan step B3 puts `validate_times(now)` in `write_version`, and `verify_envelope` calls `validate_times(issued_at_secs)` on every version. `want-close-time` fires when `closes_at_secs < issued_at_secs`. A want is saved only for a short time (at most 90 days), so every want passes its close time. After that, the new withdrawn version has a later `issued_at_secs` and fails the rule.
  *Failure case:* Bob saves a want that closes in 3 days. After 4 days he calls `intent.withdraw`. `write_version` answers `want-close-time`. Bob cannot withdraw it, and cannot move it to `draft` either. If the check were skipped only in `write_version`, the signed withdrawn version would still not verify (`verify_envelope` refuses it), so `intent.history` and the backup import (`verify_envelope`) refuse it too.
  *Fix:* Apply the two time rules only when `status` is `active` (draft: your choice, say it). A `withdrawn` version needs no time check. Add tests: `an_expired_want_can_be_withdrawn` (service, both builds) and `a_withdrawn_want_verifies_after_its_close_time` (core). Keep the refusal of an expired `active` want (the owner extends the close time).
  *Status:* Open.

- [ ] **P4 — minor.** *Where:* D1a; D-D1-1; steps A1 and A2 (test lines); step A5.
  *Problem:* (1) A1 says the wire is held still with a temporary `#[serde(rename)]`. But `roymctl` uses `clap` derive, where the Rust name is the flag or command name. `pub listing_id` in `QuoteArgs` ([transaction.rs:61](../../../../apps/roymctl/src/commands/roym/transaction.rs#L61)), `listing` ([:84](../../../../apps/roymctl/src/commands/roym/transaction.rs#L84)), the variant `FromListing` ([:115](../../../../apps/roymctl/src/commands/roym/transaction.rs#L115)) and `Publish { listing_id }` ([directory.rs:73](../../../../apps/roymctl/src/commands/roym/directory.rs#L73)) become `--intent-id`, `--intent`, `from-intent` and a new value name as soon as the Rust name changes. A serde rename does not pin them. (2) The test lines of A1 and A2 do not include `roymctl` (`cli_args.rs:464` asserts `--listing`; `roym/tests.rs:115` passes `--listing`). (3) A2 changes 9 e2e and demo files, but nothing before A5 runs Playwright or `mise run demo`. (4) A1 does not run `mise run build:roym`, so a rename that breaks only the `wasm32` build (code behind `cfg(target_arch = "wasm32")`) is found at A5.
  *Failure case:* After A1, `cargo nextest run -p roymctl` fails (flags changed). The implementer sees it only at A5, after all other work.
  *Fix:* In A1, pin the CLI names with `#[arg(long = "listing-id")]`, `#[arg(long = "listing")]` and `#[command(name = "from-listing")]`, and remove the pins in A2. Add `-p roymctl` to the test lines of A1 and A2. Add `mise run build:roym` to A1, and the Playwright run (or `mise run demo`) to the end of A2.
  *Status:* Open.

- [ ] **P5 — minor.** *Where:* D1a; D-D1-4 (the guard); section 7.2 proof 4; step A2.
  *Problem:* The guard does not cover everything that IN-1 names. (1) Part 2 scans `crates/roym_*/src` only. `apps/roymctl/src` is not scanned, yet [find.rs:98](../../../../apps/roymctl/src/commands/roym/find.rs#L98) reads `hit.get("listing_id")` from a search hit, and `directory.rs` and `transaction.rs` hold `"listing_id"` keys ([transaction.rs:254](../../../../apps/roymctl/src/commands/roym/transaction.rs#L254), `:442`, [directory.rs:273](../../../../apps/roymctl/src/commands/roym/directory.rs#L273)), and [directory.rs:416](../../../../apps/roymctl/src/commands/roym/directory.rs#L416) builds the moderation scope `{ "kind": "listing", "listing_id": … }` by hand. `find.rs` is also not named in step A2 or the mapping table. (2) A quote's selective-disclosure claim name is a string literal, `("listing_id", &listing_val)` ([deal/sd.rs:104](../../../../crates/roym_core/src/deal/sd.rs#L104)). A disclosure is base64, so the JSON samples of part 1 cannot see the name. Part 2 would find the literal, but only if the scan covers it, and no test decodes a real quote's disclosures. (3) The Hub guard reads `ui/src` only. The e2e specs and demo scripts (`crates/substrate/tests/e2e`, 9 files, 286 hits) hold `listing_id`, `listing.set` and `lst_`. (4) Proof 4 says `git grep -n 'lst_' -- crates apps` prints nothing. But the guards must hold the literal `lst_` to look for it, and so must `wire_words.rs` or any test of the word list.
  *Failure case:* D1a merges with `roymctl directory find` printing `?` for every id (the hit key is `intent_id` now), and no test notices.
  *Fix:* Scan `apps/roymctl/src` in guard part 2; add a test that decodes the disclosures of a built quote and checks the claim names; extend the Hub guard (or a `git grep` proof) to `crates/substrate/tests/e2e`; word proof 4 as "outside the guard files". Add `find.rs` to step A2.
  *Status:* Open.

- [ ] **P6 — minor.** *Where:* D1a; section 4.1 ("Derived values"), "How this is shown to an end user" (second bullet of D1a), section 3.3, exit criteria.
  *Problem:* The plan says "a node with data from before D1a starts empty for those services (each `SCHEMA_VERSION` goes up)" and "data … is not read". In the code, `SCHEMA_VERSION` is read in only two places per service: `status` and the backup import check (for example [catalog backup.rs:53](../../../../crates/roym_catalog/src/app/backup.rs#L53)). It does not stop a node from reading its own stored rows. Only `catalog` really starts empty (new collection names). The others keep their collections and read the old rows with the new names: `transaction` (enquiry, quote and as-listed rows; `DealTerms.listing_id` in signed quotes and their disclosures), `scheduling` (the `availability` index on `listing_id`, [app.rs:62](../../../../crates/roym_scheduling/src/app.rs#L62)), `profile` (reports with subject `"listing"`), `directory` (rows and index on `listing_id`), `conversation` (stored forwards of type `listing`, and any stored card whose data names `listing_id`).
  *Failure case:* A developer restarts a persistent dev or demo node (`docs/demo`, `$DEMO_HOME`) on the D1a build. `enquiry.list` fails to parse an old row, `availability.list` finds nothing because the old index has the old field, and a stored report with subject `listing` cannot be read. The e2e harness wipes `.e2e-data`, so tests do not see it.
  *Fix:* Say what is true: no migration, no start check, old rows may fail to read; a developer must delete the node's data. Put one line for developers in the PR text and in `docs/demo/demo.md`. (Optional, owner's call: a refuse-to-start check on the stored schema version is small and says it clearly; I do not add it to the plan.)
  *Status:* Open.

- [ ] **P7 — minor.** *Where:* D1a; section 3.1 (the `Answers::Want` row); step A2; IN-2.
  *Problem:* IN-2 says D1a changes "no behaviour except the names and the values derived from them". The row `Answers::Want { version: u32 }` to `{ record_id: String }` changes the type and the JSON of a field ([deal.rs:198](../../../../crates/roym_core/src/deal.rs#L198)). It is a reserved field that nothing reads, so there is no behaviour risk, but it is not a name. Section 7.2 proof 2 ("same number of assertions") hides it, because the two `deal/tests.rs` tests change `version: 1` to a string.
  *Failure case:* A reviewer who asks "is every changed line a name from the table?" finds a type change and has to ask why.
  *Fix:* Either move this row to D1b (nothing reads it, so there is no cost), or name it as the one exception to IN-2 in the intents doc's Deviations and in the PR text.
  *Status:* Open.

- [ ] **P8 — minor.** *Where:* D1a step A4 and D1b step B10 (living docs).
  *Problem:* The list of lines is not complete. Missing on `main`: [docs/demo/demo.md:1346](../../../demo/demo.md#L1346) (`--listing-id <LISTING-ID>`) and [:1380](../../../demo/demo.md#L1380) (`directory publish <LISTING-ID>`), which are commands a person copies; `docs/developer-guide.md:1911` (the `slot-not-in-listing` row; the plan lists 1692, 1875, 1884, 1905, 1908, 2597, 2707, 2711); `docs/system-requirements-spec.md:726` (`ListingPayload`; the plan lists only 1440 in A4 and 729 in B10). `docs/planning/traceability-matrix.md` is in the intents doc's `living-docs-touched` and its Close-out, but neither step A4 nor B10 touches it (it holds 3 lines with the word; none is a wire name, so the entry may be "no change", but the plan must say so). The ADR `0030-signed-message-origins.md` names `listing` twice; ADRs stay as they are.
  *Failure case:* A person follows `demo.md` after D1a and gets "unexpected argument `--listing-id`".
  *Fix:* Add the lines above to A4. Add one sentence to A4 or B10 about the traceability matrix and the ADR.
  *Status:* Open.

- [ ] **P9 — minor.** *Where:* D1b; section 6.3, row `price-required`.
  *Problem:* The row says "parity 258 (renamed refusal)". Scenario 258 ([catalog.rs:404](../../../../crates/roym_web/tests/dual_build_parity/catalog.rs#L404)) has 5 rows (`instant-not-allowed` twice, `instant-cap-range`, `deal-terms-languages`, `quote-valid-range`). It has no `payment-required` row. Today `payment-required` has only core unit tests ([listing/tests.rs:257](../../../../crates/roym_core/src/listing/tests.rs#L257), `:262`).
  *Failure case:* The reader believes a parity row exists and writes no service-level test for `price-required`.
  *Fix:* Remove "parity 258". Say that `price-required` gets its service-level and parity proof from `intent_set_answers_each_refusal_code` and parity 295.
  *Status:* Open.

- [ ] **P10 — minor.** *Where:* D1a step A3 and D1b; D-D1-9 (golden terms); IN-8.
  *Problem:* The text is not clear on where the placeholders start. D-D1-9 says the D1a test builds terms from four offerings and the file is pasted from its output, and that "in D1b … the test replaces the payload's `intent_id` and the slot ids with `<intent-id>` and `<slot-id>`". The exit criterion says "the D1b diff must not change the JSON file". If D1a stores real ids (`int_…` and `slot_…` digests) the D1b file must change, because `kind` joins the digest. Also D1a's golden file is made by D1a code, not by `main`; the rename's "same as before" is proved only by the existing tests staying green.
  *Failure case:* D1b changes the file and breaks the exit criterion, or the implementer replaces ids in D1b only, and D1a's file holds ids that D1b cannot match.
  *Fix:* Say that D1a already replaces both ids with the placeholders before it compares and before the file is written. State that D1a proves IN-2 by unchanged tests and D1b proves IN-8 by this file. Name the field that carries the id (`DealTerms.intent_id`) and the details field of the slot commitment, so the replacement is defined (a string replace of the known id value is enough).
  *Status:* Open.

- [ ] **P11 — minor.** *Where:* D1b; step B1; Code Quality rule "function length 100".
  *Problem:* `ListingPayload::validate` is 93 lines on `main` ([listing.rs:351](../../../../crates/roym_core/src/listing.rs#L351) to `:443`). B1 adds the kind check, `want-categories`, the price and accepts rules and the want rules to the same ordered run ("`validate()` runs, in this order …"). The old payment block alone is about 25 lines of it. The plan does not say that these move into helper methods.
  *Failure case:* `clippy::too_many_lines` fails; the implementer adds a suppression, which the plan forbids elsewhere.
  *Fix:* Say that `validate` only calls `validate_common`, `validate_kind` (the table), `validate_price`, `validate_accepts`, `validate_want`, `validate_translations` and `validate_as_listed`, each its own method in its own file (`intent/price.rs`, `intent/want.rs`).
  *Status:* Open.

- [ ] **P12 — minor.** *Where:* D1b; step B1 (want rules); section 6.3.
  *Problem:* Some new checks have no code and no test in the table. (1) `required_attributes`: "at most 16, codes by token shape", `AttributeValue.value` 1 to 128 bytes. (2) `Area::validate` failing inside a want (bad latitude, empty or long `Named` label): which code? The intents doc has `want-area` for `Bbox`, small circle and unrounded centre only. (3) Give entries: `methods` count and token shape, and category token shape (the first only is in `accepts-categories`). (4) `want.description` through `LocalText::validate`: its translation errors are not `want-description`. The text "Today's checks keep today's codes (no code)" covers some, but the plan does not say which.
  *Failure case:* A client sends 17 required attributes and gets a message with no `data.code`. The plan's test rows do not show it either way.
  *Fix:* Name the code of each check, or say "no code, message only", and add a unit row for each in section 6.3 (`want.rs`).
  *Status:* Open.

- [ ] **P13 — minor.** *Where:* D1b; D-D1-7 and step B1 (service list translations); IN-13.
  *Problem:* The rule is only "same number of items". Two gaps. (1) The per-item limit is 128 bytes, and the plan ("limits are today's") does not say it applies to a translated item. Bytes are not characters: a Devanagari character is 3 bytes, so a 60-character Hindi item is 180 bytes and is refused, while its English original is allowed. `check_text` already counts bytes for titles, so the convention is the same, but for lists the owner should decide. (2) If `service` is absent, the translation's `includes: Some([…])` has no original to match. "Same number of items as the original" is 0 for an absent list; the plan does not say that `Some(vec![])` passes and `Some(non-empty)` is refused.
  *Failure case:* An author translates "Basic cleaning of the home and the garden" into Hindi, gets `ServiceListItemTooLong`, and cannot see why.
  *Fix:* State the byte limit for translated items and the case of an absent original list, and add a test row for each. Owner's call: a larger byte limit for a translated item (it costs size under the 64 KiB cap that `intent-too-large` guards).
  *Status:* Open.

- [ ] **P14 — minor.** *Where:* D1b; IN-6; D-D1-13 and step B4.
  *Problem:* Two paths stay open. (1) `RecordForwardBody::new(record_type, envelope)` checks `payload.kind` only when the caller's `record_type` is `"intent"`. It never compares that label with the envelope's own `record_type` ([record_forward.rs:93](../../../../crates/roym_core/src/record_forward.rs#L93)). A want envelope sent with `record_type: "profile"` or `"quote"` is stored and sent. (2) The directory's bundle import verifies each publication ([backup.rs:108](../../../../crates/roym_directory/src/app/backup.rs#L108)) but does not call `validate_publishable`; `rebuild_search_index` ([search_ops.rs:551](../../../../crates/roym_directory/src/app/search_ops.rs#L551)) indexes whatever verifies. Neither path calls the new refusal.
  *Failure case:* (1) `conversation.forward-record` with `record_type: "quote"` and a signed want sends the want's full text to a peer; the peer's Hub only shows "not verified". (2) A hand-made bundle puts a want into a directory's index.
  *Fix:* In D-D1-13, read the kind from the envelope whatever the label, or refuse a label that differs from the envelope's `record_type`. In B4, call the want check in the import path, and add one test for each.
  *Status:* Open.

- [ ] **P15 — minor.** *Where:* D1b; step B7 (`as_listed_tap.ts:114`).
  *Problem:* The plan says a missing `currency` entry or an empty payee shows "not complete", "as today". The Hub today does not check the payee at all. It checks `!payment`, `model !== "fixed"`, `amount_minor === undefined` and `!terms` ([as_listed_tap.ts:114](../../../../crates/roym_web/ui/src/screens/as_listed_tap.ts#L114)). So the payee and `currency`-entry check is new Hub code, not a rename.
  *Failure case:* The implementer copies the old condition. An offering with a price and no `currency` entry (allowed: "ask me") opens the tap screen, and the node then refuses the enquiry with `no-currency-accepted`, which the Hub shows as a raw error.
  *Fix:* Say it is new. Add a test row in `as_listed_tap.test.ts` (`an_offering_with_no_currency_entry_is_not_complete`, and the empty-payee case), and say which message key shows the refusal code.
  *Status:* Open.

- [ ] **P16 — minor.** *Where:* D1b; section 3.3, the `scheduling` row (and `profile`, `conversation`).
  *Problem:* D1a bumps `scheduling` (1 to 2) because "every slot id changes value" and rows are keyed by `intent_id`. D1b changes every intent id again (`kind` joins the digest, D-D1-8) and so every slot id again, yet the D1b column says "— no stored shape changes". The same reasoning applies: the stored slots point at intent ids that no longer exist. `conversation` has D-D1-11, which accepts the same effect and does not bump; the plan's rule is therefore different for two services that have the same cause.
  *Failure case:* A D1a bundle of `scheduling` imports into a D1b node (same version), and every slot belongs to no offering.
  *Fix:* Bump `scheduling` (2 to 3) in D1b, or write the rule in section 3.3: "a bump follows a changed shape or a changed derived id, and the owner accepts that `conversation` is the exception because of D-D1-11". Then the table is consistent.
  *Status:* Open.

- [ ] **P17 — minor.** *Where:* D1b; D-D1-7 (`IntentPayload.shop_address`).
  *Problem:* "The 64 KiB payload limit bounds its length". But a stranger's record is stored on a directory owner's disk, and the code says every field has a bound ([listing.rs:37](../../../../crates/roym_core/src/listing.rs#L38)). The same hole exists for `conversation_address` today (only "not empty"), but D1b adds a second one in the same record, and the directory (D4) will copy the offering with it.
  *Failure case:* An offering with a 60 KiB `shop_address` passes `validate`, is stored by every directory it is published to, and is read by every searcher.
  *Fix:* Add `MAX_SHOP_ADDRESS_LEN` (for example 256 bytes, as `MAX_PAYEE_LEN`) and the check `shop-address-too-long` or a message, with a unit row. (Optional: the same for `conversation_address`, a backlog row if not done.)
  *Status:* Open.

- [ ] **P18 — minor.** *Where:* D1b; step B1 (`validate_times`); D-D1-10.
  *Problem:* `validate_times(issued_at_secs)` adds 90 days to `issued_at_secs` and to `closes_at_secs`. `verify_envelope` calls it with the signer's value, and a hostile signer may set `issued_at_secs` to `u64::MAX` (the draft check does not bound it above, and `walk_integers` accepts `u64`). `+` on `u64` panics in a debug build and wraps in release.
  *Failure case:* A directory that verifies a hostile want with `issued_at_secs = u64::MAX` panics (WASM trap) or wraps and accepts a close time in the past.
  *Fix:* Use `saturating_add` (or `checked_add` with a refusal) for both sums. Add a core test with `issued_at_secs = u64::MAX`.
  *Status:* Open.

- [ ] **P19 — minor.** *Where:* D1b; step B3 and section 7.3 (`intent_ops.rs`, 610 lines).
  *Problem:* The plan says `intent_ops.rs` "gets about 40 lines". B3 adds fields to `SetIntentInput`, the as-listed `Option` check, the kind and want checks, two `validate_times` calls, the size check with its `data` object, the `kind` row field, the index and the backup `kind` check. `write_version` is about 50 lines and `build_payload` about 60 lines today, so each has room for about 40 more, but the plan's added work in `write_version` alone (two time checks, the size check, and the error `data` for three kinds of refusal) is close to that.
  *Failure case:* `write_version` passes 100 lines, and `intent_ops.rs` passes 700 before the review starts.
  *Fix:* Say in B3 that the three checks of `write_version` (validate, times, size) go in one helper that returns the `Response`, in `intent_ops/checks.rs`, and that the `kind` handling of `list` goes with the list types in `intent_ops/input.rs` from the start (not "if it passes 700").
  *Status:* Open.

### Items the plan marks or leaves for the owner

None of the plan's questions needs more than the views above. The three owner points that came out of this review are: P6 (whether a refuse-to-start check on old data is wanted), P13 (the byte limit of a translated list item) and P17 (a bound for `shop_address`, and for `conversation_address`).
