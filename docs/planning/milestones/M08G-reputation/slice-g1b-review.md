# M08G slice G1b — review

*Reader: the developer who fixes the G1b implementation plan, the developers who build G1b, and the project owner. This file holds the review findings for slice G1b. Plan review findings are P1, P2, …. Code review findings will be R1, R2, ….*

## Plan review round 1 — Claude Sonnet 5.6 (Claude Code), 2026-12-27

Plan reviewed: [slice-g1b-implementation-plan.md](slice-g1b-implementation-plan.md), written by Claude Opus 5.6, at `b66006aa`. The branch `feat/m08g-g1b-evidence-records` adds only planning docs to `main` (base `d4a3a165`).

**Change docs.** [task.md](task.md) names the same four docs as the review prompt: `roym-reputation` (**RP doc**), `roym-value-exchange` (**VX doc**), `roym-exchange-membership` (**EM doc**) and `roym-obligations` (**OB doc**). There is no other doc to read.

**Words used here.** *Home exchange:* the exchange a deal belongs to. *Evidence record:* the signed record in which one party (the *publisher*) shows how a deal ended. The other party is the *subject*. *Writer:* the party that wrote the quote. Only the writer signs the progress report (the *snapshot*). *EEP:* a signed promise with a face value. A holder asks for it with a *demand*, and the issuer can *decline*.

**Summary:** 0 blockers, 6 major (P1 to P6), 12 minor (P7 to P18). All 18 are fixed (P17 in `fa4c272e`, the rest in `15181c87`); 0 open.

### What was checked and found correct

- **The code links.** All 51 line links in the plan point at the named code. No linked file is missing.
- **Base.** G1a is on `main` as `d4a3a165`.
- **The wire surface today (B1, B2).** `exchange` answers 5 methods on the wire. A verified caller takes one wire slot. An anonymous caller takes none.
- **B3, B4.** There are 23 record types. `ExchangeSettings` has 12 fields, and an absent `max_hops` keeps the stored value, so the new field can do the same.
- **Q4 facts.** The router refuses a request body and a response body over 1 MiB.
- **Sibling edges.** `transaction` depends on `exchange` and on `obligation`. `exchange` does not depend on `transaction`. So the direction in S18 is right.
- **Reach of `exchange.send-reputation`.** The router lists `exchange` methods one by one, so a method with no row cannot be called from the web.
- **Both builds.** `aggregate` exists for the WASM build and for the native build. Only the test host lacks it, as D-G1b-8 says.
- **Counters.** `wire_slot::bump` with `Window::Day` and a key that holds a DID works with the pruning of old counters.
- **Size rules.** The line counts in section 7.4 are right.
- **Change docs.** Each criterion of section 3.1 is in the doc that the plan names. Each deviation of section 2.3 is in the doc that owns the rule. The new deviations that P1 and P3 need belong to the RP doc.
- **"How this is shown to an end user"** has the one sentence, names G1c, and has 3 developer bullets.
- **Small gaps, no finding.** S13 to S19 name no router rows for `exchange.read-evidence`, `.read-counterparty-sets` and `.reputation-sends` (section 7.4 counts them). Two lists in [trust_fixtures.rs](../../../../crates/roym_web/tests/dual_build_parity/trust_fixtures.rs#L123) must change: the wire verbs and the export sections. The gates will show both.

I did not check the WASM size numbers, and I ran no build or test.

### Owner questions: reviewer view

All five are answered. I raise no new owner question. P17 may need one.

- **Q1 (a).** Agree. The room is small. The Linux base 2 813 438 plus the top estimate 740 000 is 3 553 438, which is 6 562 bytes under the stop of 3 560 000. The estimate comes from macOS builds, and the fixes below add code. S0 should expect to ask the owner.
- **Q2 (b).** Agree. One direct call gives the reply and needs one state. P7 and P10 are about its time and its errors.
- **Q3 (b).** Agree, when the measurement covers the whole check path (P18).
- **Q4 (b).** Agree, but it works only with P1 and P2. Without P2, the owner gets the result of option (c).
- **Q5 (a).** Agree. The size rules must count the failures too (P16).

### Findings

#### P1 — major — Signed records in `reputation_sends` and `outcomes` make both exports too large

*Where:* [the plan](slice-g1b-implementation-plan.md) D-G1b-3 (`reputation_sends` holds "the signed text"), S11, S13 ("Rows that ended are kept 30 days"), S18, B9 and B10. RP doc, "Storage, backup and schema": it calls `reputation_sends` a small collection. Code: [backup.rs](../../../../apps/roymctl/src/commands/roym/backup.rs#L240).

*Problem.* A send row holds a whole signed record. One record is about 15 KB for 4 commitments and about 48 KB for 16. These rows go into `exchange.export`. `outcomes` goes into `transaction.export`. Each export is one answer of at most 1 MiB. Ended sends stay 30 days. The plan sets no end at all for `outcomes`.

*Failure case.* A shop publishes 70 outcomes of 4-commitment deals in 30 days. The `reputation_sends` section is now over 1 MiB, and `exchange.export` fails. `roymctl roym backup create` stops at the first export that fails. So the owner gets no backup at all: no identity, no deals, no listings. For `transaction`, the same happens after enough publications in the whole life of the node.

*Fix.*

1. Remove the signed text from a send row when it becomes `accepted` or `stopped`. Keep the ids, the state, the code, the receipt and the `issuer_did`.
2. Keep `reputation_sends` out of `exchange.export`, or limit the number of `waiting` rows so that the section cannot pass the limit. With P12, `transaction` can queue a lost send again.
3. Say what an `outcomes` row holds. It should hold no signed text after the record is accepted. If the owner must keep the text (RP doc), export it in parts, as the evidence is.
4. Add a Service test: after 100 sends, both exports are under 1 MiB.
5. Write the deviation in the RP doc.

*Status:* Fixed (15181c87): no export holds the signed text (D-G1b-3, S11, S13, S18; T24).

#### P2 — major — Nothing calls the new evidence export, so a backup loses all evidence

*Where:* Q4, S11, section 4 ("Callers checked"), sections 8 and 9. Code: [roymctl backup.rs](../../../../apps/roymctl/src/commands/roym/backup.rs#L37), [the Hub's Backup screen](../../../../crates/roym_web/ui/src/screens/backup.ts#L8), [developer-guide.md](../../../developer-guide.md#L332).

*Problem.* Two callers use `exchange.export` and `exchange.import`: `roymctl roym backup` and the Hub's Backup screen. Neither will call `exchange.export-evidence`. The plan changes neither of them, and it has no backlog row.

*Failure case.* An exchange owner makes the normal backup, moves to a new node and restores. The settings and listings come back. All the evidence that the members earned is gone, with no message. This is the result of option (c), which the owner did not choose.

*Fix.* Add a step: `roym backup create` calls `export-evidence` until there is no cursor and keeps the parts in the archive. `restore-data` imports each part. Extend [roym_restore_e2e.rs](../../../../crates/substrate/tests/roym_restore_e2e.rs). Do the same in the Hub's Backup screen, or show one line there ("this backup does not hold evidence records") and write a backlog row. Update the developer guide.

*Status:* Fixed (15181c87): `roym backup` carries the parts; the Hub shows one line and has a backlog row (B11, B12, S11; T26).

#### P3 — major — An EEP version, demand or decline from any key counts as related

*Where:* S2, D-G1b-11, T2. RP doc, RP-6 and "Presentations that carry more records". Code: [eep.rs](../../../../crates/roym_core/src/eep.rs#L289) (`check_payload` compares only the issuer with the signer, and requires a different holder), [requests.rs](../../../../crates/roym_core/src/eep/requests.rs#L120) (`check_demand` and `check_decline` compare the signer only with the other DID in the same record).

*Problem.* S2 ties a version to the deal only by the agreement id and the commitment id in its `cause`. The signer of the version writes the `cause`. Nothing compares the version's issuer and holder with the two parties of the deal. A demand and a decline are tied only by the `eep_id`.

*Failure case.* Bala gives Asha an EEP in their deal. Asha publishes. Asha adds her demand, and a "decline" that a second key of Asha signed, with the same `eep_id` and `holder_did` = Asha. Every check passes, and the exchange signs a receipt. A reader sees that Bala declined. Bala signed nothing.

*Fix.* Give S2 the two party DIDs and the commitments from the view.

- A version is related only when its `issuer_did` and `holder_did` are the two parties. For `issued`, the commitment kind is `eep-issue` and the issuer is the giver. For `returned` and `reinstated`, the kind is `eep-return` and the holder is the giver. These are the roles of [owner_is_holder_for](../../../../crates/roym_transaction/src/app/eep_issue.rs#L552).
- A demand is related only when its signer is that version's holder and its `issuer_did` is that version's issuer.
- A decline is related only when its signer is the issuer, its `holder_did` is the holder, and `answers` names a demand in the same record.

Refuse the rest with `eep-record-unrelated`. Add one T2 case for each line. RP-6 ties a record to the deal by `cause` only, so write the stronger rule as a deviation in the RP doc.

*Status:* Fixed (15181c87): new D-G1b-15, S2, T2; deviation in the RP doc.

#### P4 — major — The builder has no safe rule for which EEP records to leave out

*Where:* D-G1b-11, S17, T23. Criteria RP-6 and RP-33.

*Problem.* (1) A demand and a decline go in "when they have no free text". A decline with a reason stays out, and the text does not say that its demand stays out too. (2) "The node removes EEP records from the end" can remove a decline and keep its demand, or remove a version and keep its demand. (3) The only reason to remove is the 64 KiB size. There is no rule for more than 8 EEP records.

*Failure case.* Bala declines Asha's demand and writes why. Asha publishes. The record holds the version and the demand, and no decline. Readers think that Bala did not answer. Second case: a deal has 10 EEP records. `check_contents` refuses the record before it is signed, so this deal can never be published.

*Fix.* Treat one EEP as one group: its versions, its demand and its decline. A demand goes in only when it has no decline, or when the decline goes in too. Remove whole groups, in a fixed order, until the record has at most 8 EEP records and at most 64 KiB. Name them in `left_out`. T23 covers a decline with a reason, 9 records, and the size case.

*Status:* Fixed (15181c87): whole groups, a fixed order, and `outcome-too-large` (D-G1b-11; T23).

#### P5 — major — The exchange can confirm a record that it does not list

*Where:* D-G1b-4 and D-G1b-6 step 1, S7, T9, T10.

*Problem.* The signed text is stored (step 2) before the key row is made (step 3). Step 1 says "the same record is stored, so return its receipt". The plan adds only one check: that the `evidence` row exists.

*Failure cases.*

1. A crash between steps 2 and 3. The author sends again. The text is there, so the key row is never made. A later, different record of the same publisher for the same deal then passes `create`. The deal now has two listings (RP-5).
2. Two different first records arrive at the same time. The loser's text stays in `evidence_records`, and it gets `retry-later`. On the next try, step 1 finds the text, and the `evidence` row exists (the winner's). The loser gets a receipt. Its node shows `accepted`. No reader ever sees the record.

*Fix.* The key row decides. Return the stored receipt only when the key row names this record id. Make the key row before the other writes, so a repeat can finish them. A text row that no key row names is an orphan: run all checks again for it. T9 adds a crash after step 2. T10 checks that the loser of two first writes never gets a receipt.

*Status:* Fixed (15181c87): the key row decides. The text stays first, and a repair step finishes a write (D-G1b-4, D-G1b-6; T9, T10).

#### P6 — major — A reader does not check that a response or a withdrawal belongs to the record

*Where:* S3 (`open_withdrawal` only), S15, D-G1b-14, S8 (`AttachedItem` has no fields).

*Problem.* The reader compares only the publisher and the subject of the record with what the exchange says. It has no rule for a withdrawal: the agreement, the subject and the signer. It does not say that it runs `check_response`. An exchange, also one that a party runs, can attach any signed withdrawal to any record. Anyone can read old withdrawals, because `exchange.evidence` is `Open`.

*Failure case.* Bala runs the home exchange. Asha publishes a complaint about Bala. Asha once withdrew another record with the label "complaint withdrawn". Bala's changed exchange attaches that withdrawal to the new complaint. The signature is good, so readers see "complaint withdrawn".

*Fix.* Add one pure check, used by the exchange on a write and by the reader on a read:

- A response: the signer is the subject; the agreement is the record's; the target is `evidence`; `author_did` is the publisher.
- A withdrawal: the signer is the publisher; the agreement and `subject_did` are the record's; the target is `evidence`.

The reader marks an item that fails as `failed`, also for a withdrawal. Define the fields of `AttachedItem`, with its checked state. T18 covers a withdrawal and a response moved from another deal.

*Status:* Fixed (15181c87): `check_response` and `check_withdrawal`, used by both sides; `AttachedItem` has fields (S3, S8, S15; T18). The `seq` rule is now only for a write, else an honest older response fails at the reader.

#### P7 — minor — The sends get no time when the parts before them are busy

*Where:* S14, B7, D-G1b-12. Code: [drive.rs](../../../../crates/roym_exchange/src/app/drive.rs#L96), [work_queues.rs](../../../../crates/roym_exchange/src/app/drive/work_queues.rs#L100).

*Problem.* A send starts only when 2 100 ms of 3 000 ms are left, and it runs after all other parts. The feed keeps time only for match jobs and notifications. S14 gives the reason "as `friend_sends` does". That reason does not hold: a friend send is a queued call that needs 500 ms, and a reputation send is a direct call that waits for the reply.

*Failure case.* An exchange owner also sells on another exchange. Their own exchange has notifications or match jobs for a long time. Each drive ends with less than 2 100 ms, so their outcome stays `waiting`.

*Fix.* Keep time for a send that is due, as `MATCH_RESERVE_MS` does for matching. Say that `exchange.info` and the write can run in two different drives. T17 adds a case with a busy drive.

*Status:* Fixed (15181c87): a send that got no time makes one call first in the next drive. A fixed reserve would stop the feed (S14; T17).

#### P8 — minor — The response check names no function for the snapshot

*Where:* S3 (`check_response`), D-G1b-2, S17, T3. Code: [verify.rs](../../../../crates/roym_core/src/presentation/verify.rs#L700), [proof.rs](../../../../crates/roym_core/src/reputation/proof.rs#L42).

*Problem.* S3 allows "one writer snapshot". `verify_presentation` also accepts a snapshot that the other party signed, a snapshot that leaves commitments out, and a quote. `check_proof` refuses all three. The plan does not say that `check_response` runs it. Also, D-G1b-2 says the author's node runs the same checks, but that node does not hold the evidence record that it answers.

*Failure case.* A subject that is not the writer signs its own progress report with a higher `seq`, which says that all is done. A reader sees it as the writer's report.

*Fix.* `check_response` runs `check_proof` on the view of the two halves and the response's records. T3 adds: a snapshot that the writer did not sign, an incomplete one, and a quote. Say what `transaction.respond` checks before it signs, and whether it reads the record first.

*Status:* Fixed (15181c87): `check_response_records` runs `check_proof`; the subject's node does not read the record first (D-G1b-2, S3; T3).

#### P9 — minor — `snapshot-missing` and the verify errors have no place

*Where:* S3 (`check_deal`, `CheckError`), T1, exit criteria. RP doc, publish check 3.

*Problem.* A publisher that is the writer must include its snapshot (`snapshot-missing`). `check_proof` does not check this, because it does not know the publisher. S3 does not name the code. S3 says that `CheckError` wraps `ProofError`. It says nothing about the errors of `verify_presentation`, so a failed check there has no named `data.code`.

*Fix.* `check_deal` compares the signer of the outer record with the writer and answers `snapshot-missing`. Map the code of a `PresentationError` to `data.code`. T1 and the developer guide list these codes.

*Status:* Fixed (15181c87): S3, T1, section 9.

#### P10 — minor — Some errors stop a send that should try again

*Where:* D-G1b-5, D-G1b-12, S7. Code: [signing.rs](../../../../crates/roym_core/src/signing.rs#L258).

*Problem.* `sign_synorg_record` answers `signing-not-enrolled` with no `data.code`, and an expired certificate as an internal error. D-G1b-12 says that every other code stops the send. So these two stop it, and so does a short database error at the exchange.

*Fix.* S7 changes every signing error to `retry-later` with `data.code`. D-G1b-12 tries an internal error (`-32603`) again. T8 covers no certificate and an expired one.

*Status:* Fixed (15181c87): D-G1b-5, D-G1b-12, S7; T8, T17.

#### P11 — minor — The stored record id of `not-latest` does not reach `transaction`

*Where:* D-G1b-13, S13, S14, S18.

*Problem.* `transaction` keeps the id from `data.record_id`. It learns about the send only from `exchange.reputation-sends`. The send row, that answer and the list in S18 hold the code and not the id.

*Fix.* Add `stored_record_id?` to the send row and to the answer of `reputation-sends`, and store it in `outcomes`. T23 already asks for the recovery.

*Status:* Fixed (15181c87): `stored_record_id` (D-G1b-13, S13, S18).

#### P12 — minor — A `waiting` outcome with no send row blocks the deal

*Where:* S17, S18, D-G1b-13.

*Problem.* Only a `not-queued` row is sent again. When `reputation-sends` does not know an id that `outcomes` calls `waiting`, nothing happens. This can occur after a restore where one bundle is imported and the other is not.

*Failure case.* The owner restores `transaction` and the `exchange` import fails. The outcome stays `waiting` for ever, and `publish-outcome` answers `outcome-in-progress` for that deal.

*Fix.* When the answer lacks an id, `transaction` queues the record again. The same record is a no-op at the exchange. If it no longer holds the signed text, it marks the row `stopped`. Add a T23 case.

*Status:* Fixed (15181c87): queued again, or `send-lost` with no text (S18; T23).

#### P13 — minor — A replacement, a response and a withdrawal have no write order

*Where:* D-G1b-4 (the first record only), S7, T9, T11.

*Problem.* These writes change rows that exist. The plan gives no order and no rule for two calls at the same time. Two replacements with the same `supersedes` can both pass and both get a receipt. A `put` of the whole `evidence` row can remove a response that another call just wrote. A crash after the old id is marked `replaced` can leave no current record.

*Fix.* Write the new text first. Use `create` of one fence row for each (key, replaced id), so only one replacement wins. Change the `evidence` row with `patch`, only the fields of that write. Mark the old text `replaced` last.

*Status:* Fixed (15181c87): one write order for all three kinds, with the fence `evidence_replaced` (D-G1b-4; T9 to T11).

#### P14 — minor — Totals and counterparties still count a removed signer

*Where:* D-G1b-8, D-G1b-9, S9, S10.

*Problem.* The markers are written first, and the rows are cleared later, 200 in the call and the rest by the drive. Totals and counterparty sets use `aggregate` on the `evidence` rows, which cannot see the markers. The plan does not say what "clear" does to a row, and does not say whether a removed record counts in the totals.

*Failure case.* The owner removes a flood of 2 000 records. The totals and the counterparty sets still count most of them for many drives.

*Fix.* Say what clearing changes (for example, the three total numbers become 0 and a `removed` field is set), and filter it in both reads. Either mark all rows of the signer in the call, or say that the numbers are late until `more` is false. T15 checks the totals and the sets.

*Status:* Fixed (15181c87): a `removed` field that both reads match; the numbers are late until the work is done (D-G1b-9; T15).

#### P15 — minor — The export parts must walk the key rows

*Where:* S11, D-G1b-10, T24.

*Problem.* A record that retention removed has a key row and no `evidence` row. A replaced id stays only in `evidence_records`. S11 says "the key row, the `evidence` row and its texts". An export that walks `evidence` loses both.

*Failure case.* After a restore, the exchange accepts a removed record or a replaced record again (RP-42, RP-5).

*Fix.* The export walks `evidence_keys` and takes every `evidence_records` row of the key, also the `replaced` ones. A key with very many replaced ids must be able to use more than one part. T24 restores a removed key and a replaced id.

*Status:* Fixed (15181c87): the export walks `evidence_keys` (S11; T24).

#### P16 — minor — Two size limits are too small for Q5

*Where:* S1 (`MAX_RESPONSE_RECORDS`), S17 (`transaction.respond`), D-G1b-11, T6.

*Problem.* (a) The default response takes one record for each commitment, and also the failures. With 16 commitments that all have a record, and one failure, that is 17, over the limit of 16. (b) The RP doc measured 48 491 bytes for 16 confirmations, before Q5. A failure record adds to that. With many failures the payload can pass 64 KiB with no EEP record, and D-G1b-11 removes only EEP records.

*Fix.* Say in which order the node leaves records out of a response and out of an evidence record, and report them in `left_out`, or name a refusal. T6 measures a payload with failures.

*Status:* Fixed (15181c87): the order for leaving out (D-G1b-11; T6, T23).

#### P17 — minor — The subject cannot show its own decline

*Where:* S1 (`ResponsePayload.eep_records`), S3. RP doc, "Records".

*Problem.* A response can carry EEP versions only. A publisher with a changed node can leave the decline out and keep the demand. The subject can then answer only with free text. This is the same problem that Q5 solves for failures.

*Fix.* Choose one. (a) A response can carry the subject's `eep-decline` with no reason, which answers a demand in the record. This changes the RP doc, so ask the owner. (b) Write it as a known limit in the RP doc and the backlog.

*Status:* Fixed (fa4c272e): choice (a), owner, 2026-12-27. A response carries the subject's decline with its demand (Q6, D-G1b-11, S3, S17; T3, T23). `15181c87` first had choice (b).

#### P18 — minor — The measurement does not cover the whole read

*Where:* Q3, S0 step 4, D-G1b-14, S15, T19.

*Problem.* S0 measures `verify_presentation` alone. The read also checks EEP records, "not received", the response (which checks the two halves again), the withdrawal and the memberships. S15 does not say if the records of a response and a withdrawal count in the 560.

*Failure case.* S0 confirms 560. T19, at the end of the slice, is over 70 %, and the limit changes late.

*Fix.* Say what counts as one signed record, also halves that are checked twice. T19's page holds responses, withdrawals and EEP records. Measure again when stage 1 is ready.

*Status:* Fixed (15181c87): what counts is stated (D-G1b-14); new step S4a measures the whole path; T19.

## Code review round 1 — Claude Opus 5.6 (Claude Code), 2026-12-27

Reviewed at `3e21d033`. The base is `main` at `d4a3a165`. This is PR 1 of 2: steps S0 to S12. The client half and the `transaction` part (PR 2) are not in the diff and were not reviewed. Line numbers are at `3e21d033`.

**Counts: 0 blockers, 4 major, 7 minor. 0 open.**

### What was checked and found correct

- **Wire surface.** The five new methods have the planned rules: `exchange.evidence` is `Open`, the other four are `VerifiedOnly`. None of them can be queued. Four methods have an owner-only row in the router.
- **Order of the publish checks.** It is the order of D-G1b-6. The first failing check gives the code.
- **Writes and repair (D-G1b-4).** The order is text, key row, list row. Of two writes at once, one wins, and the loser gets no receipt. The next write repairs a write that a crash stopped.
- **EEP records (D-G1b-15).** The parties, the roles and the signers are compared for a version, a demand and a decline. A test covers each line.
- **Responses and withdrawals.** Only the subject answers, and only the publisher withdraws. A second withdrawal is a no-op.
- **Settings.** An absent `evidence_members_only` keeps the stored value.
- **Retention, export and import.** The export walks the key rows. A removed key and a replaced id are still refused after an import.
- **Reads.** The totals and the counterparty sets leave out removed records. The page limit, the cursor and the 768 KiB cap are right.
- **Test host.** `patch`, `aggregate` and a paged `query` give the same answers as the real data layer. A test compares them.
- **Code that existed before.** `giver_did` and `names` in `not_received.rs` changed only their visibility. The code that moved from `helpers.rs` to `volatile.rs` is the same.
- **Change docs.** The three other change docs do not change in this part. That is right: the EM-19 line is about `exchange.read-evidence`, which is PR 2. The deviations are in the RP doc, which owns the rules.
- **Numbers.** `roym_core` and `roym_exchange` run 1318 tests (1061 and 257), and all passed here. The size test prints 47 094, 58 845 and 61 245 bytes. Both match `status.md`. The web, Hub and two-node counts were not run again.
- **Gates run here.** File lengths, lint suppressions, duplication, module layout, dependency versions and planning references pass.

### CI

CI on `3e21d033` is **red** ([run](https://github.com/syneroym/syneroym/actions/runs/52124608163)). `Lints, licenses & checks` fails (R1), `Playwright E2E` fails (R2), and `Test 1/6` fails (R5). `Test 2/6` to `Test 6/6` pass. All three failures come from this branch.

### New findings

#### R1 — major — The dependency gate fails

*Where:* [Cargo.toml:24](../../../../crates/roym_core/Cargo.toml#L24) and the gate in [main.rs:187](../../../../xtask/src/main.rs#L187).

*Problem.* `syneroym-roym-core` now has `syneroym-identity` and `z32` in `[dependencies]`. They are optional, and only the feature `test-host` uses them. `cargo xtask check-roym-deps` reads the names only, and refuses both.

*Failure case.* The gate prints "contains unallowed dependency" for both names, in CI and on a local run. So `mise run verify` cannot pass. The PR text says that the checks are clean.

*Fix.* Teach the gate one exception: a dependency of `roym_core` that is `optional = true` and that only the feature `test-host` turns on. Do not add the two names to the shared list, because then every Roym service could use them. Correct the PR text.

*Status:* Fixed (9697a5a4): the gate allows what only `test-host` turns on, and fails when a shipped build turns it on. Proof: with `features = ["test-host"]` in a `[dependencies]` of `roym_exchange` the gate failed, and with `z32` there it failed too. The PR text is corrected.

#### R2 — major — The new backup line breaks a Hub end-to-end test

*Where:* [backup.ts:88](../../../../crates/roym_web/ui/src/screens/backup.ts#L88).

*Problem.* The new line uses the class `backup-separate-note`, which the line above it has already. The Playwright test finds the first note by this class, and now it finds two elements.

*Failure case.* "8. backup tab" in `roym-hub.spec.ts` fails in 3 of 3 tries. Also, the plan (B12) puts the line under the exchange bundle. It is above all bundles now, so a reader does not see which file it is about.

*Fix.* Give the line its own class, and put it in the row of the exchange bundle. Check its text in the same test.

*Status:* Fixed (f8452caa, 69c43b8e): the line has its own class, is in the row of the exchange bundle, and the test checks its text. Proof: with the line back above the bundles, “8. backup tab” failed.

#### R3 — major — A subject can lose the right to replace its response

*Where:* [respond.rs:47-52](../../../../crates/roym_exchange/src/app/evidence/respond.rs#L47).

*Problem.* Two rules work against each other. The snapshot in a new response must be newer than the one in the evidence record. And a new response with no snapshot is "older" when the stored response had one. After the publisher adds the same snapshot to its own record, no response can pass both rules.

*Failure case.* The evidence has a snapshot with `seq` 4. The subject answers with `seq` 5. The publisher replaces its record with `seq` 5. Now the subject wants to correct its text. No snapshot, `seq` 4 and `seq` 5 all give `older-record`. Only `seq` 6 passes, and only the writer can sign it. When the publisher is the writer and the deal has ended, there is no `seq` 6. The old response stays for ever, against RP-8 ("a new response replaces the old one"). A temporary test showed all four results.

*Fix.* Skip the `is_older` check when the evidence record's `snapshot_seq` is at least the stored `response_snapshot_seq`. The evidence then shows that report already. Add a test with this order of calls, and write the rule in RP-8.

*Status:* Fixed (d0cde3a7): the `older-record` check is skipped when the evidence record already shows the report; RP-8 says so. Proof: without the fix, `a_response_may_drop_a_report_that_the_record_shows` failed.

#### R4 — major — A response that the owner removed leaves no marker

*Where:* [remove.rs:104-110](../../../../crates/roym_exchange/src/app/evidence/remove.rs#L104) and [read.rs:203](../../../../crates/roym_exchange/src/app/evidence/read.rs#L203).

*Problem.* To clear a removed subject's response, the code sets all four response fields to `null`. The read then shows `response: null`, as if the subject never answered. RP-40 says that the marker is visible "in every read". The developer guide says that the read still shows the record's place. D-G1b-9 of the plan says to clear the fields, so the plan and the RP doc disagree. No deviation says so.

*Failure case.* An owner removes a subject who answered a bad record. `exchange.remove-signer` clears up to 200 rows in the same call, so the response is gone at once. Readers see an unanswered record, and nothing shows what the owner did. A temporary test showed `response: null` right after the call.

*Fix.* Delete only the text, and keep the response fields. Mark the row, for example with `response_removed: 1`, so that the clearing step does not find it again. `item` then shows the response with `removed_at_secs` and no text, as it does for a withdrawal. Change `removing_the_subject_takes_only_its_response`, which expects the empty fields now, and read the record in it. Correct D-G1b-9.

*Status:* Fixed (ef43a166): only the text is deleted, and the row has `response_removed`; D-G1b-9 is corrected. Proof: without the fix, `removing_the_subject_takes_only_its_response` failed.

#### R5 — minor — A backup test fails when a second passes

*Where:* [backup.rs:176](../../../../crates/roym_exchange/src/app/evidence/tests/backup.rs#L176) (test).

*Problem.* `an_import_brings_back_nothing_that_was_removed_or_replaced` publishes a record inside `work_deal_with_record`. Then it signs the record again to learn its id. The fixture signs with the current time, so the second record has another id when a second has passed.

*Failure case.* CI `Test 1/6` failed with `not-latest` at line 179. The product code is right.

*Fix.* Return the published envelope from the helper and use its id. Or let the fixture read the time once for each deal.

*Status:* Fixed (f5b59ff7): each fixture party signs at one time. Proof: with a second signing 1.1 s later, the test passes; with the old signing time back, it fails with `not-latest`.

#### R6 — minor — An exchange that cannot sign uses up the daily limits

*Where:* [publish.rs:52](../../../../crates/roym_exchange/src/app/evidence/publish.rs#L52), [respond.rs:53](../../../../crates/roym_exchange/src/app/evidence/respond.rs#L53) and [withdraw.rs:46](../../../../crates/roym_exchange/src/app/evidence/withdraw.rs#L46), before [store.rs:319](../../../../crates/roym_exchange/src/app/evidence/store.rs#L319).

*Problem.* The daily counters go up before `require_signing` runs. The Deviations and test T8 say that a refused record uses no budget.

*Failure case.* The certificate of the exchange has expired. A sender gets `retry-later` and tries again, as it should. After 20 tries it gets `rate-limited`. When the owner renews the certificate, the sender must still wait for the next day. The tries also count in the 2 000 a day for all signers. A temporary test showed `rate-limited` on try 21, with nothing stored.

*Fix.* Call `require_signing` before the counters. Let `with_no_way_to_sign_nothing_is_stored` also check that `WIRE_SLOTS` is empty.

*Status:* Fixed (26f0308e): the signing check is the first thing of `take_daily`. Proof: with the check back in `commit`, `with_no_way_to_sign_nothing_is_stored` failed on 2 counter rows.

#### R7 — minor — The clearing of removed signers ignores the time limit

*Where:* [retention.rs:50](../../../../crates/roym_exchange/src/app/evidence/retention.rs#L50) and [remove.rs:57](../../../../crates/roym_exchange/src/app/evidence/remove.rs#L57).

*Problem.* The Deviations say that retention has 500 ms of each drive. `clear_pending` gets no deadline. It can clear 200 rows, with up to 3 writes for each. The feed and the matching run after it, in the same call of 5 s.

*Failure case.* The owner removes a flood of some thousand records on a slow device. Each drive then spends its time here, and the feed gets less time or none. This was not measured.

*Fix.* Give `clear_pending` the deadline, and stop between two rows. `exchange.remove-signer` can pass its own limit.

*Status:* Fixed (a1bd1201): no row starts after the time limit; `remove-signer` gives itself 2 seconds. Proof: without the two row checks, `clearing_starts_no_row_after_the_time_limit` failed.

#### R8 — minor — The living docs say that the responder can withdraw

*Where:* [developer-guide.md:2027](../../../developer-guide.md#L2027) ("the publisher or the responder a **withdrawal**") and [system-architecture.md:1048](../../../system-architecture.md#L1048) ("each writer a **withdrawal**"). The PR text says the same.

*Problem.* Only the publisher can withdraw, and only its evidence record (RP-9). The code does this, and `only_the_publisher_withdraws` proves it.

*Failure case.* A developer builds a "withdraw my response" button from the guide. The exchange answers `no-such-record`.

*Fix.* Say in the three places that the publisher can withdraw its evidence record, and that a response can only be replaced.

*Status:* Fixed (4cbcb05c): the guide and the architecture say that only the publisher withdraws. The PR text is corrected.

#### R9 — minor — Some refusals have no `data.code`

*Where:* [read.rs:37](../../../../crates/roym_exchange/src/app/evidence/read.rs#L37), [remove.rs:36](../../../../crates/roym_exchange/src/app/evidence/remove.rs#L36), and [backup.rs:56, 248, 284, 287, 322, 329 and 331](../../../../crates/roym_exchange/src/app/evidence/backup.rs#L56).

*Problem.* The exit criteria of the plan say that every refusal of the new methods has a `data.code`, and that the developer guide lists it. These refusals have a message only.

*Failure case.* Another node calls `exchange.evidence` with an empty `subject_did`. It gets a sentence and no code to act on.

*Fix.* Use `refused` with a code, at least for `exchange.evidence`, which is on the wire. Then add the codes to the guide. Or limit the exit criterion, and the sentence in the guide, to the refusals of a record.

*Status:* Fixed (a1bd1201): every refusal of the new methods has a `data.code`, listed in the guide.

#### R10 — minor — The change doc has old size numbers

*Where:* [change.md:316](../../changes/roym-reputation/change.md#L316).

*Problem.* The doc says that the size test measured 48 491 bytes, and 59 994 bytes with 8 EEP versions. This branch wrote the test again. It now prints 47 094 and 58 845, and also 61 245 with 16 failures.

*Failure case.* A reader who plans the limits of PR 2 uses numbers that no test gives, and does not see the largest case. That case leaves about 4 300 bytes.

*Fix.* Write the three new numbers in the doc.

*Status:* Fixed (4cbcb05c): the three numbers, as the size test prints them.

#### R11 — minor — The field `counted` is stored and never read

*Where:* [rows.rs:154](../../../../crates/roym_exchange/src/app/evidence/rows.rs#L154) and [store.rs:108](../../../../crates/roym_exchange/src/app/evidence/store.rs#L108).

*Problem.* `counted` is always 1. The totals count rows with `"$sum": 1`, and only tests read the field. The comment above the struct speaks of three numbers, and there are four.

*Failure case.* A developer sets `counted` to 0 to leave a record out of the totals. Nothing changes.

*Fix.* Remove the field.

*Status:* Fixed (9c54a4da): the field is removed.

## Code review round 2 — Claude Opus 5.6 (Claude Code), 2026-12-28

Reviewed at `4a2f3664` against `origin/main` at `c8b8ea47`. This is PR 2 of 2: steps S13 to S19 (send, read, build), with the fixes of round 1 and the commit `52372a5a`. Line numbers are at `4a2f3664`.

**Counts: 0 blockers, 1 major, 5 minor. 0 open.**

### What was checked and found correct

- **Round 1 fixes.** R1 to R11 were read again in the code of today. Each one does what its status line says, and none goes back to Open. Their tests were not run again one by one.
- **The import of evidence and a removed signer (`52372a5a`).** An import stores no text that a removed signer signed, and counts it in `skipped`. The repair, the read and a signer that is already cleared all behave. Its test covers a clean node and the node that made the export.
- **Access.** There is no new wire method. `exchange.send-reputation` has no row in the router and answers only a sibling. `exchange.reputation-sends`, `exchange.read-evidence` and `exchange.read-counterparty-sets` have owner-only rows.
- **States of a send.** `retry-later` and `rate-limited` are tried again. The pauses double from 60 seconds to 6 hours. After 30 days the send stops with its last code. A receipt that is not valid does not make a send `accepted`. An outcome whose send row is lost is queued again, or ends as `send-lost`. No row stays `waiting` for ever.
- **The caller is not the owner.** The two-node test `a_customer_and_a_seller_publish_answer_withdraw_and_read` publishes and withdraws from the buyer's node to the seller's exchange. `a_record_waits_for_a_home_exchange_that_is_off` covers an exchange that is off.
- **Reads.** The node checks each signature itself, takes at most 560 of them, and keeps its answer under 900 KiB. Labels use the reader's own authorities. A response or a withdrawal from another deal is `failed`.
- **Instruction limit.** Measured here with a temporary test on the WASM build. A page with about 400 checked signatures passes at 3.0 billion instructions and fails at 2.5 billion. A page with about 500 passes at 3.5 and fails at 3.0. The limit is 10 billion, so 560 signatures use about 40 %. The number 560 can stay.
- **Time limits.** A send starts only with 2 100 ms left, and a drive makes at most 2 calls. The turn-taking of D-G1b-12 is in the code (but see R16).
- **Exports.** `reputation_sends` is in no export. `outcomes` in `transaction.export` holds no signed text of the person's own record.
- **Moved code.** `backup/history.rs` in `transaction` is a move only.
- **Sizes.** The local build of `exchange` is 3 786 459 bytes. That is under 3 800 000, so no extra note is needed. The Linux build is still not measured. `transaction` is 3 780 240, under its limit of 3 850 000.
- **Gates run here.** File lengths, lint suppressions, module layout, change docs, dependency versions and planning references pass.

### CI

CI on `4a2f3664` is **green** ([run](https://github.com/syneroym/syneroym/actions/runs/52228320776)): `Lints, licenses & checks`, `Test 1/6` to `Test 6/6` and `Playwright E2E` pass. `Code Coverage` and `Benchmarks` are skipped. The three tests of `roym_evidence_e2e` passed on the first try, in 56, 219 and 279 seconds.

Three tests passed only on the second try. Two are performance budgets in `http_passthrough_e2e`. The third is `exchange_import_takes_a_bundle_with_a_want_and_it_is_searchable`: the two builds wrote `last_published_at_secs` one second apart. This PR does not change these tests, so they are not findings of this round.

### New findings

#### R12 — major — A withdrawal can pass the record that it withdraws, and is then lost

*Where:* [outcome_ops.rs:97](../../../../crates/roym_transaction/src/app/outcome_ops.rs#L97), [reputation_sends.rs:175](../../../../crates/roym_exchange/src/app/drive/reputation_sends.rs#L175) and [reputation_sends.rs:307](../../../../crates/roym_exchange/src/app/drive/reputation_sends.rs#L307).

*Problem.* `transaction.withdraw` asks only if another withdrawal is open. It does not look at an evidence record of the same deal that is still on its way. `next_due` takes the row with the oldest `next_try_secs`, and knows no order between the two. `no-such-record` stops a send.

*Failure case.* The home exchange is off when a person publishes. The record waits, up to 6 hours after some tries. The exchange comes back. The person changes their mind and withdraws. The withdrawal is due at once and goes first. The exchange has no record yet, so the withdrawal stops with `no-such-record`. Later the evidence goes out and is `accepted`. The complaint is public, and the person thinks that they took it back. A temporary test with the real exchange code gave this result: withdrawal `Stopped`, evidence `Accepted`. From reading the code, the same can happen when the evidence is `not-queued` and the withdrawal is queued. When the exchange is on, there is no problem: it stores the record at the first try.

*Fix.* In `withdraw`, also call `state::ready` for `OutcomeKind::Evidence`, so that it answers `outcome-in-progress` while the record is open. The guide explains that code as "a record of this kind for this deal is still on its way", so change that line too. If a person must be able to stop a record that waits, let `exchange` hold the withdrawal while an evidence send of the same deal is `waiting`. Add a test: evidence waits, the person withdraws, and at the end the record is never public without its withdrawal.

*Status:* Fixed (c26d6b50): `withdraw` answers `outcome-in-progress` while the evidence record of the deal is open; `exchange` does not hold the withdrawal. The guide and the RP doc say so. Proof: without the fix, `a_withdrawal_waits_until_the_exchange_has_the_evidence_record` failed.

#### R13 — minor — A receipt for another deal, of any size, is accepted

*Where:* [reputation_sends.rs:329](../../../../crates/roym_exchange/src/app/drive/reputation_sends.rs#L329) and [sends.rs:68](../../../../crates/roym_exchange/src/app/reputation_client/sends.rs#L68).

*Problem.* The agreement and the subject of a receipt are compared only for a withdrawal. For evidence and a response, only the record id, the exchange and the signer are compared. The only size limit is the 256 KiB of the whole answer.

*Failure case.* A temporary test gave a receipt with another subject and an `agreement` of 60 000 bytes. The send became `accepted`, and a receipt of 61 002 bytes was stored. The receipt goes into `outcomes` and into `transaction.export`, which has a limit of 1 MiB. So about 17 such receipts from bad home exchanges stop the person's backup.

*Fix.* Keep the agreement and the subject in the send row for all three kinds, and compare them always. Refuse a receipt over a small size, for example 4 KiB. Add a test for each.

*Status:* Fixed (9d3f0977): the send row keeps the agreement and the subject for all three kinds, and a receipt over 4 KiB is refused. Proof: without the two checks, `a_receipt_that_names_another_deal_or_person_stops_the_send` and `a_receipt_over_the_size_limit_stops_the_send` failed.

#### R14 — minor — A reader shows the same record many times as checked

*Where:* [check.rs:51](../../../../crates/roym_exchange/src/app/reputation_client/read/check.rs#L51).

*Problem.* The reader checks each item of a page alone. It does not see that an item repeats, or that two items are two versions of one record. An honest exchange lists one record for each deal and publisher.

*Failure case.* A bad exchange answers with version 2, version 1 and version 2 again of one complaint. A temporary test got `checked` for all three. The reader sees three complaints from a real publisher, each with a valid signature. An exchange that wants to hurt a person can do this with one old record.

*Fix.* In `checked`, keep a set of (agreement, the two parties, publisher). Only the first item of each one can be `checked`. Mark the others `failed` with a code such as `repeated-record`, and add the code to the guide. This covers one page. Write in the guide that a caller who reads more pages must do the same over the pages.

*Status:* Fixed (3b9f9dd7): only the first item of one deal and publisher that passes is `checked`; the others are `failed` with `repeated-record`, and the guide says what a caller of more pages must do. Proof: without the fix, `one_record_of_a_deal_and_publisher_is_shown_as_checked` failed.

#### R15 — minor — The guide says wrongly when the progress report goes in

*Where:* [developer-guide.md:2074](../../../developer-guide.md#L2074) and [collect.rs:77](../../../../crates/roym_transaction/src/app/outcome_ops/collect.rs#L77).

*Problem.* The guide says that `publish-outcome` adds the progress report "when this node wrote the deal's quote". The code adds the newest report that the node holds, for both parties. The other party stores each report that it receives ([receipts.rs:343](../../../../crates/roym_transaction/src/app/sync/receipts.rs#L343)). A temporary test showed the report in the record of the other party. The code is right, because RP-12 needs the report.

*Failure case.* A developer who builds the publish form of G1c tells the buyer that the seller's report is not part of the record. It is, and it becomes public.

*Fix.* Write: "adds the newest progress report that this node holds. The party that wrote the quote must have one."

*Status:* Fixed (0630f808): the guide has the sentence of the item.

#### R16 — minor — Three rules have no test that fails without them

*Where:* [evidence.rs:74](../../../../crates/roym_transaction/src/app/outcome_ops/evidence.rs#L74), [response.rs:84](../../../../crates/roym_transaction/src/app/outcome_ops/response.rs#L84), [drive.rs:79](../../../../crates/roym_exchange/src/app/drive.rs#L79) and [outcome.rs:354](../../../../crates/roym_transaction/src/app/tests/outcome.rs#L354).

*Problem.* Each rule was broken on purpose here, all three at once, and all 719 tests of `exchange` and `transaction` still passed. The parity and two-node tests were not run with the broken rules.

1. The giver's claim always stays in when `not_received` names its commitment.
2. The node's own choice for a response stops at 16 records.
3. A drive gives a send its turn first when the last drive had no time for it (T17: "a drive with matching work every time still sends").

Also, the test `the_writer_adds_its_progress_record_and_a_not_received_commitment` never passes a `not_received` id. The Test cell of RP-12 in the [change doc](../../changes/roym-reputation/change.md#L153) names it as proof. No test in `transaction` publishes a `not_received` that is taken.

*Failure case.* Someone removes the call of `run_owed` as a simplification. All service tests pass. On a node with much matching work, the evidence of its owner is never sent.

*Fix.* Add four tests: a publication with a `not_received` id that is taken, with a claim; the same, where the size rule must remove records and the claim stays; a deal with more than 16 records to answer with; and a full drive with an owed send and matching work. Rename the test, and correct the Test cell of RP-12.

*Status:* Fixed (86759449): four tests, the rename and the Test cell of RP-12. No real deal reaches 64 KiB, because the commitment texts are hidden in the halves. So the size test runs the choice of the node through the size rule with the limit stated as reached (a helper that only tests build). Proof: with the claim rule, the limit of 16 and the call of `run_owed` removed, and `not_received` left empty, the four new tests failed.

#### R17 — minor — One plan difference and one measured number are not written down

*Where:* [reputation_sends.rs:296](../../../../crates/roym_exchange/src/app/drive/reputation_sends.rs#L296), [change.md, "Different from the plan"](../../changes/roym-reputation/change.md#L696), and section 10 of the [plan](slice-g1b-implementation-plan.md).

*Problem.* Step S14 of the plan says `idempotent: true`. The code uses `false`, so each try is one attempt. The reason is good, and the PR text gives it. The change doc does not, and `AGENTS.md` wants every difference there. Also, the exit criteria want the number of the worst read written down. [status.md](status.md) has only the number for the page that the exchange serves. The test proves that the read stays under 7 billion, but no doc says so.

*Failure case.* A later change sets `idempotent: true` "as the plan says". Then a try to an exchange that is off lasts longer than the drive, and is never recorded. That is the bug that this branch had.

*Fix.* Add one line for the single attempt under "Different from the plan". Write the instruction number of the worst read in `status.md`, and in the "Checking what is read" paragraph of the change doc.

*Status:* Fixed (c362fdbc): the single attempt is under "Different from the plan", and the number is in the change doc and in [status.md](status.md).

### Check of the fixes — Claude Opus 5.6 (Claude Code), 2026-12-28

Checked at `a22653cb`. R12 to R17 are fixed as their status lines say. **0 open. No new findings.**

- **Tests.** All 727 tests of `exchange` and `transaction` pass here.
- **Each fix has a test.** The code of R12, R13 and R14 and the three rules of R16 were taken out, all at once. Eight tests failed, and at least one covers each of them. The code was then put back.
- **Documents.** The guide, the change doc, the backlog and `status.md` say what the code does.
- **CI is green** ([run](https://github.com/syneroym/syneroym/actions/runs/52243100296)). The three tests of `roym_evidence_e2e` passed on the first try, so receipts of real nodes are under the new limit of 4 KiB. One test passed only on its second try: `a_placed_members_endpoint_record_resolves_to_its_own_substrate`. This PR does not change it.
- **To watch.** The two send tests took 350 and 365 seconds in this run, and 219 and 279 in the run before. The test runner stops a test after 9 minutes.
