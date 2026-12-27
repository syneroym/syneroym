# M08G slice G1a — review

*Reader: the developer who fixes the G1a implementation plan, the developers who build G1a, and the project owner. This file holds the review findings for slice G1a. Plan review findings are P1, P2, …. Code review findings will be R1, R2, ….*

## Plan review round 1 — Claude Sonnet 5.6 (Claude Code), 2026-12-26

Plan reviewed: [slice-g1a-implementation-plan.md](slice-g1a-implementation-plan.md), written by Claude Opus 5.6. The branch `feat/m08g-g1a-record-checks` adds only planning docs to `main` (base `5408b5e4`).

**Change docs.** [task.md](task.md) names the same three docs as the review prompt: `roym-reputation` (RP doc), `roym-agreements` (AG doc) and `roym-obligations` (OB doc). There is no other doc to read.

**Words used here.** *EEP:* a signed promise with a face value. The holder gives it back to its issuer to get goods or services. *Issuing deal:* the deal in which the issuer gave the EEP. *Home exchange:* the exchange where the outcome and the opinions of one deal are published. *Hub:* Roym's web screen.

**Summary:** 0 blockers, 2 major (P1, P2), 1 minor (P3). All 3 answered in `bd518391` by Claude Opus 5.6 (Claude Code), 2026-12-26: 3 fixed. Each finding has an *Answer*.

### What was checked and found correct

- **The code links.** All 36 line links in the plan point at the named code. No linked file is missing.
- **Section 2.2, points 1, 3 and 6.** `transaction.counterparties` was fixed before this branch. Only an enquiry quote can be accepted automatically. The signer of a `payment-request` is not the giver.
- **Proof of formation (S11).** `verify_agreement_receipt` requires that the issuer of each half is the party of its role. So two halves in a verified view are one from each party.
- **Failure and step signers (S9).** Both are signed with the person's DID, so the party check in S9 can work.
- **The walk (S6).** No code deletes stored EEP versions. A holder stores a new version only when it already holds the one before it.
- **Callers.** `DemandGetOutput` is built in two places, and the plan names both. The Hub form builds fresh terms. It sends no `category`, and no `home_exchange` for a demand quote, so B2 and B5 break no Hub path.
- **B2.** `DealTermsInput` has `deny_unknown_fields`.
- **Window times (S13)** match rules 1 to 3 of the RP doc and RP-17 and RP-20. A later `final_at` does not move a time into the past.
- **"Not received" (S12 with D-G1a-9)** matches RP-12, including the owner's answer to Q2.
- **Both builds.** T20 covers the changed present and verify paths. No WIT file, manifest edge or wire table changes.
- **Size and order.** `quote_ops.rs` has 787 lines, and S1 and S2 move code out before the slice adds to it. The stages build in order.
- **Backlog.** The two new rows are needed. The two rows that the plan keeps are in the backlog.
- **Change docs for decisions.** Each deviation in section 2.3 is in the doc that owns the rule.
- **"How this is shown to an end user"** has 6 user bullets and 3 developer bullets. See P2 for its first bullet.

I did not check the WASM size numbers, and I ran no build or test.

### Owner questions: reviewer view

All three are answered. I raise no new question.

- **Q1 (a).** Agree. The line is true on the day it ships, and RP-45 can be tested as a whole.
- **Q2 (a).** Agree. A record that holds "I received it" and "I did not receive it" from one signer helps no reader.
- **Q3 (a).** Agree. Terms cannot change after both sides sign, and the Hub does not show the warnings. With the fix of P2, plain enquiry quotes also read the catalog. The answer is still right for them.

### Findings

#### P1 — major — The holder trusts the issuer's own claim about the issuing deal

*Where:* [D-G1a-5](slice-g1a-implementation-plan.md), S7 and S8. Criterion RP-45 (RP doc). Code: [receive.rs](../../../../crates/roym_obligation/src/app/receive.rs#L144) (`store_held_and_ack`), [eep_issue.rs](../../../../crates/roym_transaction/src/app/eep_issue.rs#L486) (the issuer of an EEP is the giver of its commitment).

*Problem.* The "issuing deal" is the deal that version 1's `cause` names. The issuer signs that cause. The holder's node stores it and does not compare it with the deal. D-G1a-5 then asks only two things: the `AGREEMENTS` row exists, and the EEP's issuer is a party of it. Every deal between these two people passes, also a deal with no EEP in it.

*Failure case.* Asha and Bala have an old deal A. It has no EEP, and its home exchange is Bala's own exchange. Later they make deal B on exchange E, and Bala gives Asha an EEP in it. Bala's changed node signs version 1 with a cause that names deal A. When Asha asks to redeem, the quote carries Bala's exchange. Asha's node compares it with deal A and shows "same". RP-45 wants a warning here, and open question 9 says that no party may choose a friendlier exchange later. A split part of this EEP gives the same wrong result.

*Fix.* In `issuing_home::read`, answer `Held` only when all of these are true. Else answer `NotHeld`.

1. The row is a formed deal (`agreed_at_secs` is set).
2. Its terms hold the commitment `issued_in.commitment_id`.
3. The kind of that commitment is `eep-issue`.
4. The DID of its giver is the EEP's issuer.

Add these cases to the table of D-G1a-5 and to T9. The row is already read, so this needs no new read. One narrow case stays open: the same issuer owes this holder another `eep-issue` commitment that has no EEP yet. No change is needed for it.

*Answer:* D-G1a-5, S7, T8 and T9. `issuing_home::read` now makes your checks 2 to 4, through the existing `eep_issue::issue_facts_for`. Two differences. (1) For "formed" the plan uses `pair_state` = `Complete`, not `agreed_at_secs`: the receipt filing sets `agreed_at_secs` from the quote author's half alone. (2) The failure case cannot come by an `eep` card. [sync/eep.rs](../../../../crates/roym_transaction/src/app/sync/eep.rs#L126) refuses a card whose cause is not an `eep-issue` commitment given by the signer, before it calls `obligation.receive`, and `obligation.deliver` takes a version 1 only for a split part. The checks are still right to add, because `obligation.receive` itself does not make them. The old deal A is a T9 case.

*Status:* Fixed (bd518391)

#### P2 — major — A plain enquiry quote made in the Hub gets no category and no home exchange

*Where:* D-G1a-3, S3, the audit in section 4, and the first bullet of "How this is shown to an end user". Criteria RP-3, RP-21 and RP-45 (RP doc). Code: [form.ts](../../../../crates/roym_web/ui/src/quote_form/form.ts#L316-L320), [quote_terms.ts](../../../../crates/roym_web/ui/src/screens/quote_terms.ts#L244) (`buildDealTerms`), [quote_ops.rs](../../../../crates/roym_transaction/src/app/quote_ops.rs#L221), [home.rs](../../../../crates/roym_transaction/src/app/quote_ops/home.rs#L37).

*Problem.* For a quote that answers an enquiry, the plan takes the category from `terms.intent_id`. The Hub does not send `terms.intent_id` for a plain enquiry. The form reads `data.demand_intent_id` and `data.terms.intent_id`. An enquiry card has neither. Its offering is in `data.intent_id`. The node also does not take it from the enquiry. So these quotes get no category. They also get no home exchange, because `home_exchange_for` answers `None` when there is no intent id. The home exchange part is already true on `main`.

*Failure case.* Asha finds an offering on exchange E and sends an enquiry. Bala presses "Quote" in Messages. The signed quote has no `category` and no `home_exchange`. Both sign. RP-3 is not met, and no opinion about this deal can ever be published (RP-21). The tests can still pass, because a test that calls `quote.set` can set `terms.intent_id` by hand. As-listed quotes and bids are not affected.

*Fix.* In S3: when a quote answers an enquiry and the input has no `intent_id`, use the `intent_id` of the verified enquiry. Put it into the terms input before `prepare_terms`. Then the home exchange, the category and the booking hook all use one id. The booking hook already needs it to equal the commitment's `data.intent_id`, and the Hub takes that from the same enquiry. `intent_id` is a hidden term, so no third person sees more. An id that is not in the catalog is not an error: the quote gets no category and no home exchange. Add a T4 case: an enquiry with an intent id and a `quote.set` with none, and check both fields. Add a row to section 4.

*Answer:* D-G1a-3, S3, B3, B13, B14, T4 and T23, and a new AG deviation. The node takes the enquiry's `intent_id` when the input has none, before `prepare_terms`. Two additions. (1) It copies the id only when the own catalog holds an offering with that id. The customer writes the enquiry and `EnquiryPayload::validate` does not check the id, so a wrong or very long id could get into the author's signed terms. (2) The id is a hidden field and counts in the size limit, so the Hub adds it to the terms it sends to `quote.measure`. One correction: the Hub's quote form sends no slot today, so the change in the booking hook reaches only API callers (B14). T23 uses quote terms with no `intent_id`, as the Hub does.

*Status:* Fixed (bd518391)

#### P3 — minor — An old quote version's card shows the checks of the newest version

*Where:* S8, the `thread.rs` bullet. Code: [thread.rs](../../../../crates/roym_transaction/src/app/thread.rs#L130-L145) (`enrich_quote_row`).

*Problem.* The thread view finds the record pointer by `quote_id`. It puts the pointer's `price_check` on every card of that quote. S8 says to add `checks` "in the same way". The pointer holds only the newest version's checks.

*Failure case.* Version 1 of a demand quote names no exchange, so its line is a warning. Version 2 names the right exchange. The holder's thread then shows "same exchange" on the card of version 1. The rule "an old result never stands beside a new quote" covers storage only.

*Fix.* Insert `checks` only when `ptr.record_id` is the card's `record_id`. Do the same for `price_check`, which has this fault today. Add the case to T10.

*Answer:* S8, B15 and T10. `checks` and `price_check` go only on the card whose `record_id` is the pointer's.

*Status:* Fixed (bd518391)

## Plan review round 2 — Claude Sonnet 5.6 (Claude Code), 2026-12-26

Plan reviewed: the plan at `bd518391`, with the answers of `1e807a48`. This round checks the three fixes against the code. Then it reviews the changed parts of the plan and what they touch. I ran no build or test.

**Summary:** 0 blockers, 0 major, 2 minor (P4, P5). P1, P2 and P3 are fixed. P4 and P5 answered in `ec7beafe` by Claude Opus 5.6 (Claude Code), 2026-12-26: both fixed.

### The three fixes

- **P1: fixed.** The new checks close the gap. `pair_state` = `Complete` is right, and my `agreed_at_secs` was wrong: [filing the quote author's half alone sets it](../../../../crates/roym_transaction/src/app/sync.rs#L625). `issue_facts_for` answers `None` for a commitment that is not `eep-issue`, and gives the giver's DID.
  - *One claim in the answer is not right.* `obligation.deliver` also takes a version 1 with an `issued` cause, when it answers a holdings request ([`accept_holdings_delivery`](../../../../crates/roym_obligation/src/app/receive.rs#L332)). The Hub has a panel that sends this request. So the failure case of P1 can happen. The new checks cover it, so the plan needs no change.
  - *Answer:* Correct, my claim was wrong. D-G1a-5 now names this path and the wider open case (`ec7beafe`).
  - The open case is a little wider than the plan says. A deal that was cancelled before the EEP was given also holds an `eep-issue` commitment with no EEP. I do not raise it: it needs changed software and such a deal between the same two people.
- **P2: fixed.** Both additions are right. `EnquiryPayload::validate` does not check the id. `intent.get` answers `null` for an id it does not have, so a wrong id does not stop the quote. The size line only shows text and does not stop sending. The Hub's quote form sends no slot, so B14 reaches only API callers. The new id does not let a hand-made Hub quote be accepted automatically: the Hub sends `tax_minor: 0` on a payment, and the built terms have none.
- **P3: fixed.** A quote card carries the verified record id, the same one as the pointer.

Owner questions: no change. I agree with all three answers.

### New findings

#### P4 — minor — T23 publishes in a way that records no address

*Where:* section 7.1, the text "For T23" after the table. Code: [client_sources.rs](../../../../crates/roym_exchange/src/app/client_sources.rs#L320) (`record_publish`), [home.rs](../../../../crates/roym_transaction/src/app/quote_ops/home.rs#L30) (`home_exchange_for`).

*Problem.* The plan says to call `exchange.publish` on the issuer's node. Only `exchange.publish-to-source` writes a `published_to` row. `home_exchange_for` answers an address only when such a row exists.

*Failure case.* The developer follows the text. The issuing deal gets no `home_exchange`. The demand quote then has none, and the holder's thread says `none`, not `same`, so T23 fails. This sentence was already there in round 1, and I missed it.

*Fix.* Say: add the issuer's own exchange as a source, and publish with `exchange.publish-to-source`. The helper [`publish_offering_to`](../../../../crates/substrate/tests/common/roym_match.rs#L75) does both and returns the intent id. `found_at` is the issuer's exchange DID (`node.dids["exchange"]`).

*Answer:* Section 7.1, "For T23", now four steps with `publish_offering_to` and `found_at`. One step added: the owner needs a membership credential first. `establish_synorg` sets a members-only policy and issues none, so the publish would be refused.

*Status:* Fixed (ec7beafe)

#### P5 — minor — Section 9 leaves out the new `quote.set` behaviour

*Where:* section 9, the developer guide row. Doc: [developer-guide.md](../../../developer-guide.md#L2968).

*Problem.* B13 and B14 change what `quote.set` does for API callers. The developer guide says how a quote that answers an enquiry gets `home_exchange`. The row of section 9 names only the demand case.

*Failure case.* An API caller sends a slot of another offering in reply to an enquiry and gets `slot-not-in-offering`. The guide does not say that the node takes the intent id from the enquiry, so the caller cannot see why.

*Fix.* Add to the row: `quote.set` takes `intent_id` from the enquiry when the input has none (only an offering of the own catalog). So a slot of another offering needs `terms.intent_id`.

*Answer:* Section 9, the developer guide row, as proposed. It now also names `category-read-failed`.

*Status:* Fixed (ec7beafe)

## Code review round 1 — Claude Sonnet 5.6 (Claude Code), 2026-12-26

Code reviewed: `git diff origin/main...HEAD` at `89ed167c` (base `5408b5e4`), [PR #463](https://github.com/syneroym/syneroym/pull/463). There is no earlier code review round in this file or for another M08G slice.

**Independence.** The same model, Claude Sonnet 5.6, wrote this code and did this review. The session strategy asks for a different tool. A review by another model is still useful before merge.

**Summary:** 0 blockers, 0 major, 4 minor (R1 to R4). All 4 fixed by Claude Sonnet 5.6 (Claude Code), 2026-12-27.

### What was checked and found correct

- **Moved code.** `hold_owner` and `failure_rule`, `check_step_type`, the split of `collect_records`, `store_received_quote` and `rows_in_order` behave as on `main`, apart from the new `checks` value.
- **Category.** Every path that builds quote terms sets it: enquiry, bid, demand and as-listed. An input `category` is refused. A failed catalog read refuses the quote and signs nothing.
- **The enquiry's intent id.** It goes into the terms only when the own catalog holds an offering with that id. An unknown or strange id does not block the quote. The later EEP gates do not read `intent_id`.
- **Demand quote.** The walk to the issuing agreement, the holder's `checks` on the stored row, and `price_check` on the newest card only match the plan. An older quote version is refused before the checks are written.
- **Presentation.** The checks for failures and steps refuse another deal, another conversation, an unknown commitment, a wrong signer, a wrong reason and a repeat. An unknown extension adds a `not_checked` line.
- **The new pure rules.** "Not received" matches RP-12, with the owner's answer to Q2 and the recorded deviation about payment requests. The window times match RP-17, RP-18 and RP-20.
- **Backup import** keeps the stored rows, so `checks` is not lost.
- **Scope.** No wire table, manifest edge or WIT file changes. `eep/resolve.rs`, `deal/transition.rs` and `progress.rs` have no change outside tests, so RP-14 holds.
- **Docs.** TERMINOLOGY, the developer guide, the architecture and the integrated spec claim no more than the code does. The backlog has the new rows.
- **Counts in status.md.** 2200 tests run and 1 ignored in the four Roym crates, 1182 Hub tests, and 4 tests in `roym_eep_demand_e2e.rs` match.
- **CI at the time of writing.** `Lints, licenses & checks`, `Playwright E2E`, the CLA check and test shards 1 and 3 pass. Test shards 2, 4, 5 and 6 were still running. The push of this review cancels that run and starts a new one on the same code. Check the new run before merge.

**Tests run here:** the Hub tests with `TZ=UTC` (1182 passed) and the `roym_core` tests for presentation failures, steps and fault (12 passed).

### New findings

#### R1 — minor — The developer guide's error table has no `category-invalid`

*Where:* [developer-guide.md](../../../developer-guide.md#L2122), lines 2122 and 2123. Code: [deal.rs](../../../../crates/roym_core/src/deal.rs#L304).

*Problem.* The slice adds the error code `category-invalid`. The table lists `home-exchange-invalid` and `category-read-failed`, but not the new code.

*Failure case.* An API caller reads or presents a record whose quote terms have a badly formed `category`. The call answers `category-invalid`. The caller cannot find the code in the guide.

*Fix.* Add one row: a `category` in quote terms does not have the form of a category code.

*Status:* Fixed (4515cbb8)

#### R2 — minor — No test sends an `eep-return` failure through the verifier

*Where:* [presentation/tests/later.rs](../../../../crates/roym_core/src/presentation/tests/later.rs#L144). Code: [presentation/later.rs](../../../../crates/roym_core/src/presentation/later.rs#L80).

*Problem.* The second sentence of RP-32 says that an `eep-claimed` failure counts against the issuer of the EEP. The plan says that this follows from the signer check of the verifier. All failure cases in the verifier tests and in `present_later.rs` use a reservation commitment, where the signer is the giver. For an `eep-return`, the signer is the receiver. The test in `reputation/tests/proof.rs` builds the view by hand, so it does not run the check.

*Failure case.* A later change makes `check_failures` compare the signer with `commitment.giver`. All tests still pass. The verifier then accepts an `eep-claimed` failure signed by the holder, refuses the one signed by the issuer, and `fault_of` names the holder.

*Fix.* Add a case with an `eep-return` commitment to `presentation/tests/later.rs`. A failure signed by the receiver verifies. A failure signed by the giver is refused with `party-mismatch`.

*Status:* Fixed (8f59162b). Proof: with `check_failures` comparing the signer with `commitment.giver`, only the new test (`the_receiver_of_an_eep_return_signs_its_failure`) failed. The other 6 tests of the file passed.

#### R3 — minor — The thread card can accept a want bid with no category warning

*Where:* [want_bids/bids.rs](../../../../crates/roym_transaction/src/app/want_bids/bids.rs#L300) and [messages.ts](../../../../crates/roym_web/ui/src/screens/messages.ts#L1042) (`renderCounterpartyQuoteActions`).

*Problem.* RP-3 says that a receiving node that holds the intent shows a warning when the category differs. For a want bid, only `transaction.bids` adds `category-differs`, so only the Wants screen shows it. The quote card in Messages has its own Accept button and no `checks.category` for a bid. The plan asked only for the notice, and the RP doc does not record this limit.

*Failure case.* The owner of a want in one category gets a bid with another category. The owner opens the conversation and presses Accept there. No warning is shown.

*Fix.* Either set `checks.category` on the received quote card when the quote answers a want of the owner, with a line that names the want and not "the offering you chose". Or add the limit to the Deviations of the RP doc.

*Status:* Fixed (45ba2bd1). The first of the two fixes: the received bid card has `checks.category`, and its line names the want. The bid list and the card use one function. The RP doc records the difference from the plan. Proof: when the check is not saved, `the_card_of_a_bid_in_another_category_carries_the_warning` fails. Without the want flag in `renderQuote`, the new Hub test fails.

#### R4 — minor — A new test uses an inline path

*Where:* [category/tests.rs](../../../../crates/roym_core/src/category/tests.rs#L33).

*Problem.* The line calls `std::slice::from_ref`. The import rule of AGENTS.md says to import the parent module and to remove inline paths.

*Failure case.* No wrong behaviour. The file does not follow the import rule.

*Fix.* Add `use std::slice;` and call `slice::from_ref`.

*Status:* Fixed (36ced7ca)

## Code review round 2 — Claude Opus 5.6 (Claude Code), 2026-12-27

Reviewed at `584208a3`. The base is `main` at `5408b5e4`. This round checked the four fixes of round 1. Then it read the whole slice again, to find what round 1 missed.

**Counts: 0 blockers, 0 major, 3 minor. 3 open.** All 3 fixed by Claude Sonnet 5.6 (Claude Code), 2026-12-27.

### The four fixes

- **R1: fixed.** The error table has the row for `category-invalid`.
- **R2: fixed.** The new test sends an `eep-return` failure through the verifier. With the signer rule changed to "the giver", the test fails. So it proves the rule.
- **R3: fixed.** The thread card and `transaction.bids` use one shared check (`checks::bid_category`). The card shows a warning that names the want. With the store step switched off, the new test fails.
- **R4: fixed.** The test imports `slice`.

### What was checked and found correct

- **Production code.** All changed code in `roym_core`, `roym_transaction`, `roym_obligation` and the Hub was read again against D-G1a-1 to D-G1a-14. Apart from the findings below, it does what the plan says.
- **Tests.** The tests for the category, the home exchange, the walk to the issuing deal, the presentation, the proof, "not received" and the windows test what their names say. The parity scenario and the two-node test use real signed records.
- **Numbers.** The size test prints 48 491 bytes, and 59 994 bytes with 8 EEP versions, as the reputation change doc says. The four Roym crates list 2202 tests and 1 ignored. The Hub has 1183 passing tests. Both match `status.md`. This round ran the tests of `roym_core`, `roym_transaction` and `roym_obligation` (1570 passed) and the Hub tests.
- **Docs.** The three change docs, the living docs and the two backlog rows match the code, except for R7.

### CI

CI on `584208a3` is **red**: Test 1/6 and Test 6/6 fail, with one failed test each. All other required jobs pass. This slice changes neither test, nor the code that they test. Both passed in the run on `ac1a8697`.

- `test_chunked_upload_decline_and_round_trip_meets_performance_budget` took 464 to 489 ms in three tries. Its limit is 450 ms. A slow CI machine is the likely cause.
- `the_drive_polls_the_oldest_read_first` ([tests.rs](../../../../crates/roym_obligation/src/app/drive/tests.rs#L282)) reads the clock, and then `drive::drive` reads it again. When a second passes between the two reads, the values differ by one.

CI must be green before the merge. These two tests are not findings of this slice.

### New findings

#### R5 — minor — A new quote version keeps the price result of the old version

*Where:* [received.rs:49](../../../../crates/roym_transaction/src/app/quote_ops/received.rs#L49), and [demand.rs:119 and 171](../../../../crates/roym_transaction/src/app/sync/cards/demand.rs#L119).

*Problem.* When a new version of a quote is filed, `checks` starts empty, but `price_check` is copied from the old version. The new result replaces it only when `demand.answered` works. If that call fails, the old result stays. `transaction.thread` then shows it on the card of the new version. The copy was there before this slice. But the slice says that `price_check` is only on the card of the newest version (B15), so a reader now takes it as the result of that version.

*Failure case.* Version 1 costs 50.00, and the price check says it is not above the listed price. The issuer sends version 2 for 90.00. The `obligation` service of the holder answers with an error. The card of version 2 still shows the good result of version 1. A temporary test proved that the old result stays on the new card.

*Fix.* In `received.rs`, keep `price_check` only when the prior row has the same `record_id`, as the code already does for `checks`. Add a test: version 1 has a price result, `demand.answered` fails for version 2, and the card of version 2 has no `price_check`.

*Status:* Fixed (03f870b6). Proof: with `price_check` copied from any prior version, `a_new_version_does_not_keep_the_old_price_result` fails.

#### R6 — minor — A publisher can list as "not received" a return that it refused itself

*Where:* [not_received.rs](../../../../crates/roym_core/src/reputation/not_received.rs), `publisher_confirmed` and the `Failed` case of `state_allows`. The rule is RP-12 (d) in the [reputation change doc](../../changes/roym-reputation/change.md).

*Problem.* RP-12 (d) accepts every `failed` commitment when the publisher is not the writer. It does not look at who caused the failure. RP-32 says that a failed `eep-return` with reason `eep-claimed` counts against the EEP's issuer. The issuer is also the receiver of that return. So one record can hold the issuer's own signed failure, and also its statement "I did not receive this" against the holder. The code follows RP-12 as written. The gap is in the rule.

*Failure case.* The counterparty of a deal issued the EEP. It signs `eep-claimed` for the return. Then it publishes evidence with that commitment in `not_received`. `fault_of` names the issuer, but `check_not_received` accepts the id, and readers see a dispute against the holder. A temporary test proved both results on one view.

*Fix.* Refuse the id when `proof::fault_of(view, commitment_id)` is the publisher. Add this to RP-12, and add a test. The publisher can still leave its failure record out of the evidence. Then the subject's response must show it, so say in RP-12 that the check covers only what the record holds. G1b uses this rule in the exchange, so fix it before G1b.

*Status:* Fixed (fb375d72). The check does not use `fault_of`. `fault_of` answers `None` when the snapshot state is not `failed`, so the publisher's own signed failure would still pass, for example with `ended-unconfirmed`. The id is now refused when the record holds a failure of that commitment signed by the publisher, in every state. RP-12 says so, with the limit that the check covers only what the record holds. Proof: without the check, `the_publishers_own_failure_refuses_every_state` fails.

#### R7 — minor — The category warning does not name the expected category, and the doc gives a wrong reason

*Where:* [quote_checks.ts:21](../../../../crates/roym_web/ui/src/cards/templates/quote_checks.ts#L21), and the [Deviations](../../changes/roym-reputation/change.md#L687) of the reputation change doc.

*Problem.* The plan (S8) asked for the category name from `categoryLabel`. The doc says that "the line has no category name to show". But the node sends `checks.category.expected`, and the Hub type has the field. The Hub does not use it.

*Failure case.* A person reads "the category of this quote is not the category of the offering you chose". The person cannot see which category was expected, although the node knows it.

*Fix.* Show the label of `expected` when it is present, and remove the deviation. Or keep the short line, and write the real reason in the deviation.

*Status:* Fixed (6be2b435). The first of the two fixes: the line shows the label of `expected`, and the deviation is removed. The short line stays for a quote with no expected category. Proof: when the card ignores `expected`, 2 tests of `quote_checks.test.ts` fail.

## Code review round 3 — Claude Opus 5.6 (Claude Code), 2026-12-27

Reviewed at `77ec1204`. The base is `main` at `5408b5e4`. This round checked the fixes of R5 to R7, and read every other commit since round 2 for new problems.

**Counts: 0 blockers, 0 major, 0 minor. 0 open.**

### The three fixes

- **R5: fixed.** `price_check` and `checks` now follow one rule: they stay only when the prior row holds the same record. With the old copy put back, `a_new_version_does_not_keep_the_old_price_result` fails.
- **R6: fixed.** The rule refuses the id when the record holds the publisher's own signed failure of that commitment, in every state. This is better than the fix that round 2 proposed: `fault_of` gives no answer when the snapshot state is not `failed`. RP-12 and the deviations say the same as the code. With the check removed, `the_publishers_own_failure_refuses_every_state` fails.
- **R7: fixed.** The warning names the expected category, for an offering and for a want, in English and Hindi. The short line stays when the node sends no category. The wrong deviation is gone.

### The other commits

- **The upload test runs alone.** The new nextest rule names one test. The test passed in CI on `77ec1204`, on a machine of the slow kind (see below).
- **The obligation drive tests** read the clock once and give that time to `drive_at`. The checks are the same or stricter.
- **The parity and contract tests** leave out only fields that hold a time of writing, with the helper that the parity suite already uses. `scenario_188` still verifies each manifest signature against its own bundle.
- **Numbers.** `roym_core`, `roym_transaction` and `roym_obligation`: 1572 passed. Hub: 1183 passed. The four Roym crates list 2204 tests and 1 ignored, which matches `status.md`.

### CI

CI on `77ec1204` is **red**. In Test 3/6, `shop_browse_of_the_read_limit_of_large_offerings_answers_inside_the_call_limit` ([roym_browse_e2e.rs](../../../../crates/substrate/tests/roym_browse_e2e.rs#L320)) failed three times. The call took 1.07, 1.16 and 1.41 s, and the limit is 1 s. All other required jobs pass.

This is not a finding of the slice. The slice does not change the browse code or this test. The last CI runs show two kinds of machine: the whole test takes 40 to 44 s on a fast one, and 60 to 74 s on a slow one. Slow runs also happen on branches without this slice (`15e78f22`: 68 s, `9213add6`: 71 s). A retry runs on the same machine, so it does not help.

CI must be green before the merge. The test needs a fix like the one for the upload test, or a backlog row.
