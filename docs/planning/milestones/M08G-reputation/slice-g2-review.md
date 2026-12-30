# M08G slice G2 — review

*Reader: the developer who fixes the G2 implementation plan, the developers who build G2, and the project owner. This file holds the review findings for slice G2. Plan review findings are P1, P2, …. Code review findings will be R1, R2, ….*

## Plan review round 1 — Claude Sonnet 5.6 (Claude Code), 2026-12-29

Plan reviewed: [slice-g2-implementation-plan.md](slice-g2-implementation-plan.md), written by Claude Opus 5.6, at `e2a0bed2`. The plan's base is `main` at `1d2557f8`.

**Change docs.** [task.md](task.md) names the same four docs as the review prompt for G2: `roym-reputation` (**RP doc**), `roym-value-exchange` (**VX doc**), `roym-extensions` (**EX doc**) and `roym-multilingual` (**ML doc**). There is no other doc to read.

**Words used here.** *Home exchange:* the exchange where opinions and records about one deal are kept. *Writer:* the party that wrote the quote. *Final proof:* a signed record that shows the home exchange that a deal ended. *Times row:* the one row in which the home exchange keeps the times of one deal. *Watch:* the row in which a party's own node keeps when to ask the home exchange again. *Sealed:* an opinion that nobody can read yet. *Drive:* the background job that a service runs on a timer.

**Summary:** 1 blocker (P1), 4 major (P2 to P5), 10 minor (P6 to P15). All 15 are fixed.

### What was checked and found correct

- **The code links.** Every line link in the plan points at the named code.
- **Change docs.** Each row of section 3.1 is in the doc that the plan names. The G2 task line of the RP doc does not list RP-46 (point 6 of 2.2).
- **The three places that refuse `target: opinion`** (point 4 of 2.2) and `load_deal`, which refuses a deal with no home exchange (point 5).
- **The size numbers.** 57 471 bytes are left for `transaction`, and 412 743 for `exchange`. I did not build a component.
- **The wake can sign.** The wake calls a drive as the service itself ([wake.rs](../../../../crates/substrate/src/runtime/wake.rs#L254)), so `transaction.drive` can sign a final proof with no person.
- **Older readers.** `EvidenceOutput` does not refuse unknown fields, so an older reader ignores the new lists (B5).
- **The signature count of D-G2-18.** 12 for one opinion with everything, 240 for twenty.
- **Publication does not move later.** The formula of [`resolution_end`](../../../../crates/roym_core/src/reputation/windows.rs#L71) supports the property of D-G2-5.
- **The 600 calls an hour** also count the three new wire methods, because the count is taken for every verified wire call.
- **"How this is shown to an end user"** has 6 bullets and 3 developer bullets, after the goal. P5 is about the second developer bullet.

I ran no build and no test.

### Owner questions: reviewer view

I raise no new owner question.

- **Q1 (b), two PRs.** The owner noted on 2026-12-29 that fewer PRs are better if the quality of the feature does not suffer, because each PR needs the owner's own monitoring and review. This is a suggestion, not a decision.
  - Join PR 1 and PR 2 of the plan (S1 to S14) into one node PR. Neither shows anything to a person, so the split between them protects little.
  - Keep the Hub as a second PR. A mistake is costly in the seal, the windows and the backup (P1, P2). A reviewer sees these better with no screen code and texts in the same change.
  - Not (a): one PR would hold all of G2, the largest slice of M08G.
  - The cost of (b): the node PR is large, so its code review can need more rounds.
  - If the owner picks (b), change 2.1, the PR column of section 4 and the headings of section 6.
- **Q2 (b).** Agree. Tell the owner the bytes that are left when the node work ends.
- **Q3 (b).** Agree. Only `exchange` knows its own routing id. The plan already lists the change to the local methods as a deviation.
- **Q4 (b).** Agree.
- **Q5 (b).** Agree.
- **Q6 (b).** Agree. P7 and P10 are about two details of it.
- **Q7 (b).** Agree. P10 asks for the same rule when the owner of the exchange removes the opinion.
- **Q8 (a).** Agree.

### Findings

#### P1 — blocker — The evidence backup can drop an opinion with no error

*Where:* [the plan](slice-g2-implementation-plan.md) D-G2-2 ("its `key()` ends in `:opinion`"), S7, T15. Code: [fill_part](../../../../crates/roym_exchange/src/app/evidence/backup.rs#L112), [key_row_id](../../../../crates/roym_exchange/src/app/evidence/rows.rs#L74).

*Problem.* The export walks the key rows in the order of their ids. With `:opinion` at the end, the ids of one deal and publisher sort like this:

```
D:P
D:P:opinion
D:P:opinion:response
D:P:opinion:withdrawal
D:P:response
D:P:withdrawal
```

The evidence rows and the opinion rows are mixed. To go on, the export takes the last key of the part. It starts again [after `D:P:withdrawal`](../../../../crates/roym_exchange/src/app/evidence/backup.rs#L126). All `D:P:opinion…` rows are before that point.

[`key_rows`](../../../../crates/roym_exchange/src/app/evidence/backup.rs#L188) also reads the list row with `store::row`, which reads only the `evidence` collection. So it would not find the list row of an opinion.

*Failure case.* The evidence record `D:P` fills a part. The next key, `D:P:opinion`, does not fit. The part ends, and its cursor names `D:P`. The next call starts after `D:P:withdrawal`. The opinion is never exported. The export and the import both report success. After a restore the opinion is gone. T15 has few rows, so it has one part, and it passes.

*Fix.*

1. Change the key form, so that the rows of one key are next to each other and never inside another key. For example `"{deal}:opinion:{publisher}"`. Every DID starts with `did:`, so these keys sort after all evidence keys of the deal.
2. Say that the export and the import have a section for `opinions`, and that `key_rows` and `parse_part` read the right collection for each key.
3. T15: add a test with more than one part. The boundary must fall between the evidence record and the opinion of one publisher. Count the rows before the export and after the import.

*Status:* Fixed (c2c93cd9)

#### P2 — major — A final proof does not move the publication time

*Where:* D-G2-4 (only `write_opinion` calls `settle`), D-G2-5, D-G2-8, S3 ("the three existing writes call `times::note`").

*Problem.* Public reads, totals, counterparty sets and retention use the stored `publish_at_secs`. A final proof, and an evidence record with a complete final snapshot, set `final_at`. That moves the end of the resolution window earlier. No step computes the stored time again after them.

*Failure case.* Alice and Bob both write before the work ended. There is no final snapshot yet, so both opinions are stored with publication at the cap plus 7 days. The work ends. A node sends its final proof. RP-20 says that the opinions are published 7 days later. The stored time does not change, and neither party has a reason to write again. The opinions stay closed to the public for about a year. A test of the state function alone passes, because the computed state is right.

*Fix.*

1. Every write that can change the times row calls `settle`: `write-opinion`, `report-final`, `publish-evidence`, `respond` and `withdraw`. Their no-op paths call it too, so a crash is healed.
2. T7: both write with no final snapshot, then one final proof arrives. Read with `exchange.evidence` at a given time, not with the state function. The opinions are there 7 days after `final_at`.

*Status:* Fixed (c2c93cd9)

#### P3 — major — The store code cannot be used "as it is" for opinions

*Where:* D-G2-2 ("`commit`, `claim`, `repair` and `receipts` are used as they are"), S4.

*Problem.* The store code is written for the evidence collection only.

- [`write_row`](../../../../crates/roym_exchange/src/app/evidence/store.rs#L296) reads and writes `ROWS`, and takes its first row from `Fields::first_row`.
- [`row`](../../../../crates/roym_exchange/src/app/evidence/store.rs#L224) returns an `EvidenceRow`.
- [`stored_fields`](../../../../crates/roym_exchange/src/app/evidence/store.rs#L347), which `repair` uses, checks a stored record and its response as evidence.

`commit` and `repair` call these. So they cannot store or repair an opinion without changes.

*Failure case.* The implementer adds opinion `Fields` and calls `commit`. `first_row` returns nothing for them, and the write answers "the evidence row is missing". Or the implementer makes a second copy of `commit` and `repair`. Then the duplication gate fails, or the two copies handle a crash in different ways.

*Fix.* Add a decision: how the store takes the target. It chooses the list collection, the row type, the fields that a repair builds again, and the checks of a stored opinion and its answer. List the other functions that read only `evidence` today, with what each does for opinions: `stored_evidence`, the retention pass, `clear_signer`, `require_room` and the export. Then check the line count of `store.rs` (423 today, the plan splits at 600).

*Status:* Fixed (c2c93cd9)

#### P4 — major — The Hub cannot read a second page of opinions

*Where:* D-G2-10, S2, S11, S17, B13. Code: [ReadEvidenceInput](../../../../crates/roym_core/src/method/exchange/reputation.rs#L179), [page_of](../../../../crates/roym_exchange/src/app/reputation_client/read.rs#L69), [the Hub list](../../../../crates/roym_web/ui/src/reputation/evidence_list.ts#L37).

*Problem.* The plan adds `opinions_cursor` to the wire method. S2 changes `EvidenceInput` and `EvidenceOutput` only. The Hub does not call the wire method. It calls `exchange.read-evidence`, whose input refuses unknown fields and has one cursor. So nothing passes `opinions_cursor`, `opinion_totals` or `next_opinions_cursor` to the Hub. The plan also gives no rule for the number of opinions on one page, or for what `limit` means now (RP-10: 20 by default, at most 50).

*Failure case.* A provider has 30 published opinions. The list shows the first page and "more" loads only evidence. The reader never sees the other opinions. An opinion on a later page that was "not checked yet" cannot be opened by `record_ids`.

*Fix.* S2 and S11: add `opinions_cursor` to `ReadEvidenceInput`, and `opinions`, `opinion_totals` and `next_opinions_cursor` to `ReadEvidenceOutput`. `page_of` passes them on. Set the largest number of opinions on a page, and check it in the reader as it checks evidence. S17: the list keeps two cursors, and a read by id sends the cursor of its own list. Add a two-page case to T28.

*Status:* Fixed (c2c93cd9)

#### P5 — major — The two-node test cannot show the automatic final proof

*Where:* D-G2-13 ("first after 0 to 24 hours"), T24, exit criterion 4, the second developer bullet of "How this is shown".

*Problem.* T24 says: "both write, the seal opens; the final proof is sent with no button". Two things stop this.

1. **A final proof is not needed when both write.** The opinion of a finished deal carries the final snapshot, so each author's window already ends by its own snapshot (RP doc, "Times"). A final proof is wanted only when one party wrote and the window of the other is still set by the cap. For the writer, a snapshot from anyone sets the window. So the only case is: **the writer writes, and the other party writes nothing**.
2. **The first ask is up to 24 hours away.** The delay comes from a hash, and a test cannot choose it.

*Failure case.* T24 is written with both parties writing. No node ever signs a final proof, and the test fails. Or the line is removed, and no real node ever runs the one thing that G2 does with no button.

*Fix.*

1. T24 has two deals, or two steps: in the first both write and both read the other opinion. In the second only the writer writes.
2. For the second, say how the watch becomes due. Recommended: `transaction.drive` creates the watch, the test calls `exchange.read-opinion-state` (what a person who opens the deal does), the next `transaction.drive` signs, and the test waits for "accepted".
3. The scheduled ask in `exchange.drive` then needs its own test: a parity scenario with a stored watch that is already due.
4. Change the words of exit criterion 4 and of the developer bullet to match.

*Status:* Fixed (c2c93cd9)

#### P6 — minor — The receipt of a final proof has no clear place to live

*Where:* D-G2-8 ("That row has an empty `envelope`. It has no key row"), D-G2-7, D-G2-14.

*Problem.* The plan stores the receipt in `evidence_records`. It does not say three things.

- **The `key` of that row.** If it is the evidence key `{deal}:{publisher}`, [retention](../../../../crates/roym_exchange/src/app/evidence/retention.rs#L67) deletes it with the evidence record. If it is another value, nothing ever deletes it. D-G2-7 does not name it.
- **The backup.** No key row means that the export never sees it. But the export does carry the times row, which names the final proof id.
- **What a second final proof gets when the text is gone.** [`receipt_of`](../../../../crates/roym_exchange/src/app/evidence/store.rs#L203) answers an internal error: "a current record has no stored text".

*Failure case.* With another key, every deal with a final proof leaves one row for ever. With the evidence key, retention can delete the row while the sender still waits for it. The same happens when the exchange is restored from a backup at that moment: the sender sends the same envelope again, the exchange finds a `final_proof_id` and no text, and answers an internal error. The sender then tries for 30 days and stops, with the code `exchange-unreachable`, which is the wrong reason.

*Fix.* Keep what the receipt needs, and the signed receipt, in a place that the export carries and that is removed with the times row. For example a small collection `final_proofs` with its own export section and an index on "not signed yet". Say what happens when the receipt is missing: sign it again. Add to T15: export, import, send the same final proof again, get a receipt.

*Status:* Fixed (c2c93cd9)

The receipt is kept in the times row itself, not in a new collection. The export of the times rows then carries it, and it cannot be missing while the row is there. So nothing has to be signed again.

#### P7 — minor — `report-final` skips the certificate check

*Where:* D-G2-8. Code: [require_signing](../../../../crates/roym_exchange/src/app/evidence/receipts.rs#L31) is called only from [take_daily](../../../../crates/roym_exchange/src/app/evidence/limits.rs#L54).

*Problem.* `report-final` takes no daily count, so it never checks that the exchange can sign. The RP doc says that an exchange with no usable certificate stores nothing.

*Failure case.* The certificate of the exchange expired. A final proof is stored and moves the windows. Its receipt is never signed. The sender gets "not signed yet" for 30 days.

*Fix.* `report-final` calls `require_signing` before it stores. Add the case to T9.

*Status:* Fixed (c2c93cd9)

#### P8 — minor — The second lock does not cover totals or counterparty sets

*Where:* D-G2-5 ("A wrong stored value then hides an opinion. It never shows one"), T12.

*Problem.* The second check runs only when a public read puts an opinion into an answer. `opinion_totals` and `counterparty-sets` are database counts over the stored `publish_at_secs`.

*Failure case.* A stored value is too early. The text stays hidden. The totals and the counterparty sets still count the sealed opinion, with its rating. T12 "with a wrong `publish_at_secs` in the row" fails for these two reads.

*Fix.* Say that the second lock covers only the records, and that the counts depend on `settle` being right. Limit that case of T12 to the records. Or say how the counts are protected too.

*Status:* Fixed (c2c93cd9)

#### P9 — minor — Who is the subject of a final-proof receipt

*Where:* D-G2-8, S9. Code: [open](../../../../crates/roym_exchange/src/app/reputation_client/sends.rs#L130), [checked_receipt](../../../../crates/roym_exchange/src/app/drive/reputation_sends.rs#L331).

*Problem.* A receipt names a `subject_did`, and the sender compares it with its own value. A `final-proof` record has no `subject_did`. The plan does not say which DID both sides use. Also, when S9 accepts an "earlier" receipt for a second final proof, the same value [sets `already_withdrawn`](../../../../crates/roym_exchange/src/app/drive/reputation_sends.rs#L269).

*Failure case.* The exchange uses the other party and the sender uses the signer. The sender stops the send with `receipt-not-valid`, although the exchange stored the final proof.

*Fix.* Write it down, for example "the signer", as for a response. In S9, accept an "earlier" receipt for a final proof and leave `already_withdrawn` false. T16 covers both.

*Status:* Fixed (c2c93cd9)

#### P10 — minor — No rule when the owner removes a signer whose opinion is sealed

*Where:* D-G2-7, D-G2-9, Q7, B9.

*Problem.* `exchange.remove-signer` clears the signer's opinions. The plan does not say whether a removed sealed opinion still counts as "wrote" for the reveal, or what the other party sees.

*Failure case.* If it does not count, the other party's sealed opinion waits until the removed person's window ends. That person cannot write any more, so the window ends only at the cap, up to a year later, unless their node sends a final proof. If it does count, the other party must be told something, and no text says what.

*Fix.* State the rule. Recommended: the same as Q7, so it counts as written, and `opinion-state` says that the opinion is not there any more. Add the case to T14.

*Status:* Fixed (c2c93cd9)

As recommended: it counts as written, and `opinion-state` answers `other_removed_sealed`.

#### P11 — minor — The plan shows a publication date that the exchange does not send

*Where:* point 9 of 2.2 and D-G2-19, against D-G2-9.

*Problem.* Point 9 says that the Hub always shows the date of publication, with "at the latest" while a final proof can still make it earlier. D-G2-9 sends `publish_at_secs` only when it is in the past or can no longer change.

*Fix.* Choose one. The exchange always sends the latest possible date from the reveal on. Or the Hub computes its own bound from the deal date (at most `formed_at` plus 372 days). Say which, and add the case to T26.

*Status:* Fixed (c2c93cd9)

The exchange sends the latest possible date from the reveal on, with `publish_may_move_earlier`.

#### P12 — minor — The `opinion-state` answer has no size limit

*Where:* D-G2-9, D-G2-13, T17 ("an answer that is too large").

*Problem.* The answer holds two opinions, each with up to two versions and an answer. One signed record may hold 64 KiB, so the four versions alone can pass 256 KiB. That is the limit of the sender's [other call](../../../../crates/roym_exchange/src/app/drive/reputation_sends.rs#L53). The plan gives no number. The drive needs only the flags, but it gets all the texts each time.

*Failure case.* An implementer uses 256 KiB. For a large deal the answer is refused after the reveal, and the person cannot read the other opinion.

*Fix.* Give one limit for the exchange and for the client, and test it with the largest records.

*Status:* Fixed (c2c93cd9)

#### P13 — minor — The drive work has no bound

*Where:* D-G2-13, D-G2-14. Code: [collect_candidates](../../../../crates/roym_transaction/src/app/drive.rs#L204).

*Problem.*

- "The drive already loads all agreements, so this needs no second scan" is not true as written. `collect_candidates` keeps only the conversations of deals that are not ended, and returns no agreement.
- Step 2 sends **every** `Watching` row on every drive. A row can live for a year, and the drive runs every 30 seconds with a limit of 10 seconds.
- `exchange.drive` asks a due watch only when a call is left. Two due sends in each run can stop all asks.

*Failure case.* A seller has 1 000 ended deals. Each drive of `transaction` makes 10 sibling calls and reads 1 000 rows, for a year.

*Fix.* Say that the final-proof work loads the agreements itself, or takes them from a changed `collect_candidates`. Give each run a fixed share of the rows, with a cursor, as the drive does for conversations. In `exchange.drive`, keep one call for a watch that is long overdue. Add a many-rows case to T23.

*Status:* Fixed (c2c93cd9)

#### P14 — minor — The behaviour-change audit misses the old backups

*Where:* section 3.2 and B10.

*Problem.* `SCHEMA_VERSION` 15 means that a node refuses a backup that was made before G2. B10 says that the archive format does not change, and no row says that old backups stop working.

*Fix.* Add one row to section 4: a backup of `exchange` or `transaction` made before G2 is refused (`bundle-version`). Say it in the PR text.

*Status:* Fixed (c2c93cd9)

Only `exchange.import-evidence` answers `bundle-version`. The imports of `exchange` and `transaction` answer a plain message about the schema version. The plan says both.

#### P15 — minor — The Hub can say that a final proof was sent when it was not

*Where:* D-G2-19 ("When the other party wrote: the sentence of the RP doc, with the date").

*Problem.* The sentence says "Roym told the exchange that the deal ended". No final proof is sent when the person's window already ends by a final snapshot: for the writer, or after an evidence record that carried it.

*Fix.* Show that sentence only when the node's final proof was accepted. Otherwise say "<name> wrote about this deal at <exchange>. Your window to write ends on <date>." Add both to T26.

*Status:* Fixed (c2c93cd9)

## Plan review round 2 — Claude Sonnet 5.6 (Claude Code), 2026-12-29

Two gaps that round 1 did not find. The fix session of round 1 saw them, and the owner asked for both fixes. This round checked only these two points, not the whole plan.

#### P16 — major — A published opinion of a removed signer loses its marker

*Where:* D-G2-5 (pages match `removed = 0`), against RP-40. Code: [page_rows](../../../../crates/roym_exchange/src/app/evidence/read.rs#L81).

*Problem.* Public pages left out every removed row. So the marker "removed by the exchange's owner" would not show. RP-40 says that every read shows it. A removed evidence record keeps its place with the marker.

*Failure case.* The owner of an exchange removes a real reviewer after publication. The opinion is not on the page any more, and no reader can see that the owner removed something.

*Fix.* Pages keep removed rows that were published. Counts and counterparty sets leave them out. An opinion that was sealed at the removal shows nothing (P10).

*Status:* Fixed (3d213d83)

#### P17 — major — A withdrawn sealed opinion can make the exchange answer an internal error

*Where:* D-G2-4 step 1 and the state table. Code: [receipt_of](../../../../crates/roym_exchange/src/app/evidence/store.rs#L203).

*Problem.* The withdrawal of a sealed opinion removes its text. The receipt is in the same row. The same opinion envelope sent again is a no-op that answers with this receipt.

*Failure case.* A node is restored from a backup and sends the opinion again, or another caller sends the old envelope. The exchange answers "a current record has no stored text". A sender tries for 30 days.

*Fix.* The withdrawal empties the text and keeps the row with its receipt. The import takes such a row.

*Status:* Fixed (3d213d83)

## Plan review round 3 — Claude Sonnet 5.6 (Claude Code), 2026-12-29

Plan reviewed at `33df5949`. The code facts are from `main` at `1d2557f8`. This round checked P1 to P17, and then the whole plan again.

**Summary:** P1 to P17 are confirmed. 1 major (P18) and 3 minor (P19 to P21) are new. All four are fixed. No blocker.

### Round 1 and 2 items: confirmed

All 17 are confirmed. These ones needed a check against the code:

- **P1.** All evidence keys of a deal start with `{deal}:did:`, so they sort before `{deal}:opinion:`. The export goes on after `{key}:withdrawal`, so it loses no row.
- **P3.** Confirmed. One detail for the implementer: `Fields::patch` reads `previous.not_received` for an evidence record. So the small row type of D-G2-21 must give that field too. The compiler shows it.
- **P5.** The first author's write does not set the other party's `final_at`. So `final_proof_wanted` becomes true in deal 2 of T24.
- **P9.** It fits `checked_receipt`: an earlier final-proof receipt names the same signer and agreement.
- **P13.** The work now has a bound. How much it can carry is P21.
- **P17.** `receipts::sign` uses only `about`, so an emptied text can still get its receipt.

The split into two PRs is written in all places. The Hub stays safe between them: for a deal with no home exchange, [outcomeSlot](../../../../crates/roym_web/ui/src/reputation/outcome_slot.ts) calls nothing.

### Owner questions

None is open. The owner answered all eight on 2026-12-29.

### New findings

#### P18 — major — An opinion has no membership label

*Where:* D-G2-10, D-G2-18, S2, S11, section 3.1 (rows RP-7 and VX-39). Code: [fill](../../../../crates/roym_exchange/src/app/evidence/read.rs#L112), [add_source](../../../../crates/roym_exchange/src/app/reputation_client/read/check.rs#L39).

*Problem.* [RP-7](../../changes/roym-reputation/change.md) says that every evidence record **and opinion** that a reader fetches carries its author's `memberships`. Its row ends with "Labels on opinions come with G2". `task.md`, W3, lists credential labels for the store in G2. The plan never says that the exchange adds these pairs for opinion authors, or that the reader labels opinions. Today the exchange adds pairs only for publishers of evidence records. Round 1 missed this.

*Failure case.* A customer has a credential from an authority that the reader trusts. The customer writes an opinion and no evidence record. The page has no pairs for this author. The card shows no label, or "no credential".

*Fix.*

1. `exchange.evidence` adds the pairs of each opinion author to `memberships`, with the same `Memberships` helper, so that one author is listed once. This also holds for a page with only opinions. The bytes count in the 768 KiB, and in the 384 KiB of the opinions.
2. S11 labels each checked opinion, and its type gets `membership`. The signatures of the pairs count in the 560. D-G2-18 counts none today.
3. S15: the card shows the label.
4. `opinion-state` (`mine`, `theirs`): do the same inside `MAX_STATE_ANSWER_BYTES`, or write a deviation that says why not.
5. T13, T19 and T25: an opinion author with a credential and no evidence record.

*Status:* Fixed (dda4f6f2)

`opinion-state` carries the pairs too. So `MAX_STATE_ANSWER_BYTES` is now 768 KiB, not the 512 KiB of P12: two authors can have two pairs each, with up to 16 signed records in a pair.

#### P19 — minor — Two tests cannot pass in their step

*Where:* section 6: S4 ("Tests T5 to T8"), T5, T7.

*Problem.* T7 sends a final proof, which S5 builds, and reads opinions with `exchange.evidence`, which S7 builds. T5 checks `withdrawn`, and S6 builds the withdrawal of an opinion. The plan says that the tests of each step pass.

*Failure case.* At the end of S4 these cases cannot be written.

*Fix.* Move the cases of T7 that need a final proof or the public read to S7. Move the `withdrawn` case of T5 to S6.

*Status:* Fixed (dda4f6f2)

#### P20 — minor — The cleanup of old rows can stop making progress

*Where:* D-G2-7. Code: [step](../../../../crates/roym_exchange/src/app/evidence/retention.rs#L41) and [query](../../../../crates/roym_exchange/src/app/evidence/remove.rs#L130), which reads the first rows that match, in the order of the ids, with no cursor.

*Problem.* The plan says when a times row and a taken-away opinion row are removed, but not how the pass finds them. A row can match a search and still have to stay. One example is a times row whose deal still has an evidence record (retention can be 5 years). Another is a taken-away row before its cap, if the search is by a flag. With the pattern of today, the same rows are read in each run.

*Failure case.* On an exchange with a long retention, 100 such times rows fill each batch. The pass never reaches another times row. Taken-away opinion rows also stay in the 50 000 limit.

*Fix.* Keep `remove_after_secs` (the cap plus 7 days) on the times row and on a taken-away row, with an index. Search for values up to now. When a row is due but must stay, move the value later, for example by one day. Add to T14: more blocked rows than one batch, with one row behind them that can go.

*Status:* Fixed (dda4f6f2)

#### P21 — minor — The schedule has no stated limit and no order

*Where:* D-G2-13, B14.

*Problem.* `exchange.drive` asks at most one watch in a run, so about 1 440 questions a day. More runs happen only when events wake the drive. One ended deal with no write needs about 65 questions: 1, then 14 daily, then about 50 weekly. So about 22 new ended deals a day fill the schedule. The plan also does not say which due watch goes first.

*Failure case.* A busy seller ends 50 deals a day. Watches run days late, or some never, if the query goes by id. The seller learns late that a buyer wrote, and can miss the 14 days to write. A busy buyer's node sends its final proof late, and the seller's opinion waits longer, up to the cap.

*Fix.*

1. Ask the watch with the oldest due time first, and say how the query does this.
2. Use every free call of `CALLS_PER_DRIVE` for watches, not only one.
3. State the limit that is left, in the developer guide and in section 8.
4. T18: more due watches than one run takes, and each one gets its turn.

*Status:* Fixed (dda4f6f2)

The limit is about 44 new ended deals a day. The plan writes it in the developer guide and in section 8. The note on P3 in this round is also in D-G2-21: the small row type has `not_received`.

## Plan review round 4 — Claude Sonnet 5.6 (Claude Code), 2026-12-29

Plan reviewed at `4a9b21ab`. The code facts are from `main` at `1d2557f8`. This round checked P18 to P21, and the text that their fix changed.

**Summary:** P18 to P21 are confirmed. 2 minor items (P22, P23) are new. Both are fixed. No blocker and no major. My view: both fixes are a few lines, and they need no new plan review round. The code review can check them.

### Round 3 items: confirmed

- **P18.** The public read, the state answer and the reader carry the pairs. The reader builds its labels from `memberships`, so the new pairs are used. Their size is P23.
- **P19.** S4, S6 and S7 now say which cases each one tests.
- **P20.** A row that must stay moves one day later, so the pass goes on to the other rows.
- **P21.** The data layer's `aggregate` has `$match`, `$group` with `$min`, `$sort` and `$limit`. 2 880 questions a day for 65 each is 44 deals. One detail for the implementer: a watch that ended has no `next_ask_at_secs`. So give the row an `ended_at_secs` with an index, as `reputation_sends` has. The removal after 30 days can then find it.

### New findings

#### P22 — minor — A late watch can take the only call of a run

*Where:* D-G2-13. Code: [owed_step](../../../../crates/roym_exchange/src/app/drive/reputation_sends.rs#L100), [CALL_FLOOR_MS](../../../../crates/roym_exchange/src/app/drive/reputation_sends.rs#L41), [DRIVE_WORK_MS](../../../../crates/roym_exchange/src/app/status_cache.rs#L31), [feed_deadline](../../../../crates/roym_exchange/src/app/drive/work_queues.rs#L103).

*Problem.* A drive has 3 000 ms. A call starts only with 2 100 ms left. The feed of an exchange can use all of the time, or all but a reserve. So the end of a run can have no time for a call. That is why a send that got no call is "owed" and goes at the start of the next run. The plan gives this start call to a watch that is a day late. So "late watches cannot stop all sends" is not always true. Rounds 1 and 3 missed this.

*Failure case.* A node with its own exchange was off for a week. All its watches are now more than a day late. In each run the first call goes to a watch, and the feed uses the rest of the time. With one run a minute, 200 watches keep the opinions in the queue for more than 3 hours. With more new deals than the limit of D-G2-13, the watches stay late, and a writing window can close before its opinion is sent.

*Fix.* At the start of a run, when an owed send and a late watch both wait, give the call to them in turn. One value in the node state is enough. Change the sentence in D-G2-13. T18: runs with no time left at their end, with one due send and one late watch. Both get a call within two runs.

*Status:* Fixed (b75a710f)

Taking turns was not enough alone. Today a send is marked owed only when a run made no call at all (`reputation_sends.rs:153`), and a status question is a call. So D-G2-13 now counts only send calls for this.

#### P23 — minor — The 768 KiB limit does not bound the membership pairs

*Where:* D-G2-9, D-G2-10, T13, T17. Code: [check_evidence_bounds](../../../../crates/roym_core/src/exchange.rs#L124), [MAX_FEED_ENVELOPE_BYTES](../../../../crates/roym_core/src/exchange.rs#L112).

*Problem.* The exchange accepts 16 records in one pair, each up to 160 KiB, in one answer of an authority of up to 768 KiB. So one pair can be as large as the whole limit of the state answer. With an honest authority the records are a few KiB, and there is no problem. The plan says that the test builds "the largest records and membership pairs", and gives no rule for an answer that is too large.

*Failure case.* A listed authority runs changed software and signs very large records for one member. The state answer passes the limit. The other party's node refuses it, so it cannot read the opinion before publication. A test with the largest pairs that the exchange accepts fails.

*Fix.* Give the pairs of one author a size limit, for example 96 KiB. Leave a larger set out, in `opinion-state` and in the public read, and mark it, so that the reader does not show "no credential". Never refuse an opinion because of its pairs. T13 and T17 check the cut.

*Status:* Fixed (b75a710f)

The limit is `MAX_AUTHOR_PAIRS_BYTES`, 96 KiB, and the answer names a person over it in `memberships_left_out`. It is in the shared helper, so it also holds for publishers of evidence (B5). The detail of P21 (`ended_at_secs` on a watch) is in D-G2-13 too.

## Plan review round 5 — Claude Sonnet 5.6 (Claude Code), 2026-12-29

Plan reviewed at `b435cedf`. The code facts are from `main` at `1d2557f8`. This round checked P22, P23 and the text that their fix changed. Rounds 1 to 3 read the whole plan.

**Summary:** P22 and P23 are confirmed. No new item. 0 open. The plan is ready for the build.

### Round 4 items: confirmed

- **P22.** Turns, and the new rule that only a send call counts for "owed", are enough. Without the new rule, a watch at the start would hide the waiting send. One send call in a run is enough for a send to move on, because the row keeps the identity of the exchange between runs ([step](../../../../crates/roym_exchange/src/app/drive/reputation_sends.rs#L203)).
- **P23.** The reader's types allow no label, and the Hub then writes "Membership: unknown". The [labeler](../../../../crates/roym_federated_query/src/trust.rs#L115) alone would say "no credential" for a person with no pairs, so the skip in S11 and T19 is needed. The largest state answer has four versions and two responses of up to 64 KiB each, two small withdrawals, and 192 KiB of pairs. That is about 576 KiB before JSON escaping, so 768 KiB leaves room.
- **P21, the detail.** A send already has the index on `ended_at_secs`.

### Two notes for the build, no item

- D-G2-13 links line 153 of `reputation_sends.rs`. The line that counts the calls is 155.
- T13 checks the cut with an opinion author. A second case with a publisher of evidence would cover that part of B5.

## Code review round 1 — Claude Opus 5.6 (Claude Code), 2026-12-29

Reviewed at `16706190`. The base is `main` at `1d2557f8`. This is PR 1 of 2, the node work: steps S1 to S14. The Hub screens and the demo story (PR 2) are not in the diff and were not reviewed. Line numbers are at `16706190`.

**Counts: 0 blockers, 2 major, 7 minor. 0 open.**

"A temporary test showed" means: a small test was written in this review, it showed the result, and it was removed again.

### What was checked and found correct

- **Wire surface.** `exchange.write-opinion`, `.report-final` and `.opinion-state` are `VerifiedOnly`. `exchange.read-opinion-state` and `.deal-watches` are for the owner. `exchange.watch-deals` has no router row, so only a sibling reaches it.
- **Order of the checks (D-G2-6).** `write_opinion` runs them in the order of the plan. The same envelope again gets its receipt, uses no daily count, and repairs the publication time.
- **Evidence paths.** `publish`, `respond` and `withdraw` keep the checks, the order and the codes that they have on `main`. The new part is the times row and the publication time. `check_deal` is split, and evidence still refuses a missing report.
- **Windows and state.** The ends are half open. The state comes from the stored times at each read. Over random orders of writes, publication never moves later or into the past.
- **Sealed (D-G2-20).** The public read tests the state again, so a wrong stored time shows nothing. The other party learns only that an opinion was written. An answer to a sealed opinion gets the same code as one to an opinion that does not exist.
- **Taken away while sealed.** The text is emptied, the receipt stays, and the opinion counts as written. A temporary test stopped a withdrawal after each of its writes. The next send finished it each time.
- **Removed signers and retention.** The marker rule also holds before the drive reaches the row. Rows that must stay move one day later, so they do not hide the others.
- **Final proof.** No presentation is stored. A second one gets the first receipt. A removed signer may still send one. Each party has its own receipt flag.
- **The drive.** A late question and an owed send take the early call in turn, and only a send counts as a send. The oldest question goes first.
- **Backup.** Import accepts an empty text only under an opinion key. After a restore, a final proof that was on its way is watched again.
- **Change docs.** Each deviation is in the RP doc, which owns the design. The VX and EX docs only point to it. The ML doc does not change, because ML-26 is in PR 2. The planned backlog rows are there.
- **Numbers.** The four crates list 2572 tests, which is the 2571 run and 1 skipped of `status.md`. Core, exchange and transaction ran here: 1919 passed. The web, Hub and two-node tests and the component sizes were not run or measured again.
- **Gates run here.** File lengths, lint suppressions, duplication, module layout, dependency versions, Roym dependencies, change docs and planning references pass.

### CI

On `16706190` ([run](https://github.com/syneroym/syneroym/actions/runs/52534457728)): `Lints, licenses & checks`, `Playwright E2E` and `Test 1/6`, `2/6`, `4/6`, `5/6` and `6/6` pass. **`Test 3/6` was still running when this round was written.** So the full suite is not proven yet.

### New findings

#### R1 — major — An author can lose the membership label on the first page

*Where:* [read.rs:109-116](../../../../crates/roym_exchange/src/app/evidence/read.rs#L109) and [pairs.rs:45](../../../../crates/roym_exchange/src/app/evidence/pairs.rs#L45).

*Problem.* `Memberships::of` gives the pairs of a person once, and then nothing. `add_opinions` calls it before it knows that the opinion fits in its half of the answer. When the opinion does not fit, its pairs are dropped. `add_evidence` then runs for the same answer. If the same person also has an evidence record, `of` gives nothing for it, and the person is not in `memberships_left_out`. On `main` this did no harm, because there was only one list. Also, `size` counts the opinion that was not added, so evidence gets less room.

*Failure case.* A temporary test had six members with one opinion and one evidence record each about the same person, and large membership records. The answer had 3 opinions and all 6 evidence records. One of the six publishers was in neither `memberships` nor `memberships_left_out`. A reader labels this member "no credential", which is false. RP-7 and D-G2-10 forbid this.

*Fix.* Mark a person as done only when the item goes into the answer. Add to `size` only what was added. Do the same in `add_evidence`, so that the two loops have one rule. Add the test above: every author on the page is in one of the two lists.

*Status:* Fixed (6c874abd). With the fix reverted, the new test fails: one author has no label and is not in `memberships_left_out`.

#### R2 — major — A reader accepts an opinion of another deal as the "first version"

*Where:* [opinions.rs:94-100 and 108](../../../../crates/roym_exchange/src/app/reputation_client/read/check/opinions.rs#L94) of the reader.

*Problem.* `earlier` checks the record id, the author, the subject and the exchange of the first version. It does not check that the first version is about the same agreement as the current one. `only_if` in `read_opinion_state` looks at the current version only. The file says that nothing is shown as checked before its tie to the deal holds.

*Failure case.* The same two people had two deals. A changed exchange sends the opinion of deal 1 as the first version of the opinion of deal 2. A temporary test showed both results. With an old rating of `0`, the reader shows "checked", so people read that the author changed `0` to `1`. With an old rating of `2`, the good opinion fails with `rating-lowered`.

*Fix.* Compare `payload.agreement` of the first version with the current one in `earlier`, and fail the first version with `record-refused` when they differ. A first version that failed must not be used for the rating rule, as now. Add both cases to T17 or T19.

*Status:* Fixed (3b70e7a6). With the fix reverted, the new test fails: the first version about another deal is shown as `Checked`.

#### R3 — minor — The signature limit counts too little for an opinion with a work step

*Where:* [opinions.rs:44-54](../../../../crates/roym_exchange/src/app/reputation_client/read/check/opinions.rs#L44) of the reader, and [opinion.rs:88-91](../../../../crates/roym_core/src/reputation/check/opinion.rs#L88) in `roym_core`.

*Problem.* With a step, `check_opinion_contents` verifies the whole presentation again. The cost counts each record once, and the step once. The comment of the limit says "Each signature counts each time it is checked".

*Failure case.* An opinion with a progress report and a step costs 5 in the budget, and 8 signatures are checked. With a first version of the same form it is 10 and 16. So a read of 560 can check about 900. The test of the largest page has no step, so it does not see this.

*Fix.* Verify the presentation once, with the step in it. Or count the records twice when there is a step. Give the opinions of the largest-page test a step.

*Status:* Fixed (4de1101a). With the fix reverted, the new test fails: a read with 555 credentials is `Checked`. The two parity ceiling tests now use a work step.

#### R4 — minor — `transaction.outcome` says "window-closed" for a deal that has no window

*Where:* [status.rs:136](../../../../crates/roym_transaction/src/app/outcome_ops/status.rs#L136).

*Problem.* A deal with no home exchange keeps its opinion on the node, and `write_opinion` takes it at any time. `opinion_part` uses the times of an exchange for this deal too. Also, the test is `now > cap`, but the exchange refuses from `now == cap` on.

*Failure case.* A deal with no home exchange is one year old. `transaction.outcome` answers `refused: window-closed` (a temporary test showed it), so the Hub of PR 2 would say that no opinion can be written. `transaction.write-opinion` still takes the opinion.

*Fix.* Leave out `first_write_until_secs` and `refused` when the deal has no home exchange. Use `now >= cap`. Test both.

*Status:* Fixed (fab7f340). With the fix broken, both new tests fail: a deal with no home exchange says `window-closed`, and at the second of the latest time the status does not say it.

#### R5 — minor — A refused correction replaces the words that the exchange holds

*Where:* [state.rs:293-308](../../../../crates/roym_transaction/src/app/outcome_ops/state.rs#L293).

*Problem.* The node keeps one copy of the words. A new version writes over it before the exchange answers. When the exchange refuses the version, the old words are gone, and nothing says which version the words belong to. D-G2-15 says that the Hub shows these words while the opinion is sealed, and fills the correction form from them.

*Failure case.* A person's opinion "On time.", rating `2`, is accepted. A correction to "Revenge.", rating `0`, is refused with `rating-lowered`. A temporary test showed that `transaction.outcome` gives "Revenge." and `0` as the words, next to a `published_record_id` that names the first opinion. While an opinion is sealed, for example after `members-only`, the author cannot read the accepted words anywhere, because the exchange does not show them to the author either.

*Fix.* Keep the words of the accepted version until the new one is accepted. For example, store the new words beside the old ones, and move them in `apply`. Then answer the words of `published_record_id`. The refused words can be a second field. Test a refused correction.

*Status:* Fixed (fab7f340). With the fix reverted, the new test fails: it shows the words of the refused version.

#### R6 — minor — An opinion that arrives during an export is lost after the restore

*Where:* [backup.rs:130-133](../../../../crates/roym_exchange/src/app/evidence/backup.rs#L130) and [times.rs:1-3](../../../../crates/roym_exchange/src/app/evidence/backup/times.rs#L1).

*Problem.* An export of many parts gives all times rows first, and then the keys. A deal that first arrives after the times are done has its opinion in a later part, but not its times. An import makes no times for it.

*Failure case.* `roymctl roym backup create` runs on a live exchange with more than 512 KiB of records. An opinion of a new deal arrives between two parts. A temporary test restored such a backup. The old node shows the opinion after publication, and the new node does not. `exchange.respond` and `exchange.withdraw` answer an internal error, "an opinion with no times", so the senders try again for 30 days. The author's node has a receipt, so it does not send the opinion again. Only a later write about the deal that carries its proof makes the times again.

*Fix.* Add the times row of the deal to the rows of each opinion key in `key_rows`, or only when the times section did not have it. `import` already keeps a row that exists. Test an opinion that is written between two parts.

*Status:* Fixed (1870b511). With the fix reverted, the new test fails with a missing `deal_times` row. One more case is in the [deferred backlog](../../deferred-backlog.md): an opinion of the second party for a deal whose times were already exported.

#### R7 — minor — A closed deal with no complete report is checked again in every run, for ever

*Where:* [final_proof.rs:103-107](../../../../crates/roym_transaction/src/app/outcome_ops/final_proof.rs#L103).

*Problem.* A deal gets its row only when the node holds a complete progress report. A deal that is closed or cancelled, and has none, gets no row. So each turn verifies its signatures again: 2 without a report, 5 with one that is not complete. There is no end, also not after the 365 days in which a final proof can help.

*Failure case.* The other party's node went away before it sent the last report. Each such deal stays in the list. With 100 of them, every run of `transaction.drive` can check up to 500 signatures and find nothing. The same call also syncs conversations and signs, and it has 10 seconds.

*Fix.* Skip a deal whose cap is over, before any signature check. Read the stored report before `load_deal`, and go on only when there is one that this node has not tried yet. Test that a deal older than the cap costs no check.

*Status:* Fixed (b53e3d47). With the fix reverted, the new test fails: the drive checks the two halves and gives a warning.

#### R8 — minor — Four statements in the docs are wrong

*Where:* [developer guide, line 2081](../../../developer-guide.md#L2081) and [line 2097](../../../developer-guide.md#L2097); [backlog, line 625](../../deferred-backlog.md#L625); [RP doc, line 708](../../changes/roym-reputation/change.md#L708).

*Problem.*

1. The guide says that a party's 14 days start with a final proof "from that party, or from the writer of the progress report". This is the wrong way round. A proof from the writer does not start the time of the other party. For the writer, a proof from either party starts it. The guide also does not name the extra rule: a first opinion that carries a complete report older than 14 days is refused when the other party wrote nothing.
2. The guide and the backlog say that a watched deal takes "up to 21 days of daily questions, so about 44" deals a day. The 44 comes from about 65 questions for one deal: daily for 14 days, then weekly until the cap. With 21 questions the number would be 137.
3. The RP doc says that the times of a deal go when "the longest retention time passed". The code and D-G2-7 use the cap plus 7 days.
4. The guide says that the Hub's Backup screen does not hold evidence records. It does not hold opinions either.

*Failure case.* A developer of another client tells a customer that 14 days are left, because the provider sent a final proof. The customer has up to a year.

*Fix.* Correct the four places.

*Status:* Fixed (4a81a4ed)

#### R9 — minor — Some tests do not show what their names or the plan say

*Where:* [write.rs:31 and 46](../../../../crates/roym_exchange/src/app/evidence/tests/opinions/write.rs#L31), and the tests below.

*Problem.*

- `an_opinion_of_the_writer_needs_no_report_and_may_name_a_step` has no step. RP-16 names it as the service test for a step. No test sends an opinion with a step to an exchange.
- `an_opinion_is_stored_with_its_receipt_and_no_publication_date` checks that there **is** a date.
- T7 asks for a read one second before publication. `a_final_proof_moves_the_publication_earlier` reads only one day after it.
- T11 asks for a crash between a withdrawal and the emptying of the text. There is no such test. The code is right (see above).
- T12 asks for the walk of D-G2-20. `exchange.info` and `exchange.search` are not in it.
- T15 asks for a part that ends between the evidence record and the opinion of one publisher, and for a published opinion. The test checks only that there is more than one part, and no opinion in it is published.

*Failure case.* A later change breaks a step at the exchange, or shows an opinion one second early, and all tests pass.

*Fix.* Add a step to the first test, and rename the second one. Add the missing cases.

*Status:* Fixed (55a616e7). Each new case fails with its behaviour broken: a step is refused; a publication shows one second early (this needs both time checks broken); a repair does not empty the text; `exchange.info` names a stored opinion; an export skips the rest of a deal; an import drops the publication time.

### Notes, no item

- When a correction arrives in the same second as the reveal, and one more follows, the kept first version is the second text, and the first text stays in the store with no row. A temporary test showed it. It needs two writes in one second, so it is no item. A small guard in [kept_first](../../../../crates/roym_exchange/src/app/evidence/store/opinion.rs#L17) removes it: keep a `first_record_id` that is already set.
- After a restore, a deal whose final proof was accepted is not watched again. The Hub then has no stored state for it until the person opens the deal. D-G2-13 says that the rows of open deals come back.

## Code review round 2 — Claude Opus 5.6 (Claude Code), 2026-12-29

Reviewed at `32c2c872`: the fixes of round 1 (`6c874abd` to `1dd252ec`). This is still PR 1 of 2, the node work.

**Counts: 0 blockers, 0 major, 0 minor new. R1 to R9 confirmed. 0 open.**

### The items of round 1

"Broken again" means: the fix was undone in the working tree, the named test failed, and the fix was put back.

| Item | Result |
|---|---|
| R1 | Confirmed. A person counts as given only when the pairs go into the answer, in both lists. `size` counts only what was added. Broken again: `every_author_on_a_cut_page_is_labelled_or_named_as_left_out` fails. |
| R2 | Confirmed. A first version about another agreement fails with `record-refused` and is not used for the rating rule. Broken again: `a_first_version_about_another_deal_fails_and_decides_nothing` fails. |
| R3 | Confirmed. A version with three records and a step counts 8. Broken again: `a_step_has_the_deal_verified_twice_and_each_signature_counts` fails. The largest-page test now has a step in each opinion and passes at the same instruction limit. |
| R4 | Confirmed. A deal with no home exchange has `words` only, and the limit is `now >= cap`. Each of the two parts broken again: its test fails. |
| R5 | Confirmed. The words that the exchange holds stay until it holds the new version. No second version can start while one is on its way, so the kept words belong to `published_record_id`. Broken again: `a_refused_correction_leaves_the_words_that_the_exchange_holds` fails. |
| R6 | Confirmed. Each opinion key brings the times of its deal in the same part. Broken again: `an_opinion_written_between_two_parts_keeps_its_times` fails. The case that stays (older times of a deal that was already exported) loses no opinion and is in the backlog. |
| R7 | Confirmed. The latest time and the stored report are read before any signature. The stored report is the one that `final_report` uses, and the condition is the same. Each of the two parts broken again: `a_deal_with_nothing_to_prove_costs_no_signature_check` fails. |
| R8 | Confirmed. The four places agree with `times.rs` and `check_window`. 2 880 calls a day and 65 questions for one deal give 44. |
| R9 | Confirmed. The step goes to an exchange, the test has a true name, and the missing cases of T7, T11, T12 and T15 are there. |

### What else was checked

- **Tests run here.** Exchange and transaction: `853 tests run: 853 passed, 0 skipped`. The backup tests of opinions use random deals, so they ran 15 times: all passed. The evidence, opinion and final proof tests of `syneroym-roym-web`, with new WASM: `27 tests run: 27 passed`.
- **Sizes.** A new local build gives 3 892 324 bytes for `transaction` and 4 153 226 for `exchange`, as in the RP doc.
- **Docs.** The three deviations are in the RP doc, which owns the design. The new backlog row is there.
- **CI.** On `32c2c872` ([run](https://github.com/syneroym/syneroym/actions/runs/52566231604)) all jobs that ran pass, with all six test parts and `Playwright E2E`. So the full suite is proven for this commit.

### Notes, no item

- When a send stopped with no answer, but the exchange did store the opinion, the node does not know it. The next version is then refused, and the status shows no words, because the words of the first one were dropped. This needs a restore from a backup made before the receipt came, or an exchange that was away for 30 days.
- An evidence record of a new deal that arrives during an export still comes back without the times of its deal. It is shown as before. Only the record of when its parties wrote is lost, as in the new backlog row.
- The two notes of round 1 stay as they are.

## Code review round 1 of part 2 — Claude Opus 5.6 (Claude Code), 2026-12-30

Reviewed at `c68f702d`. The base is `main` at `acba8c9f`, which has part 1. This is [PR #470](https://github.com/syneroym/syneroym/pull/470): the Hub, the demo story and the close-out (steps S15 to S20). The two code review rounds above are about part 1, and round 2 confirmed all their items. Line numbers are at `c68f702d`.

**Counts: 0 blockers, 2 major, 6 minor. 0 open.**

"A temporary test showed" means: a small test was written in a copy of the Hub code outside the repository, and it showed the result.

### What was checked and found correct

- **No node code, no wire change.** The diff has no Rust file. The Hub calls only methods that part 1 added.
- **The code that moved.** `ownerWarning`, `textEntry` and `signedText` do what the old code did, with the same class names. The answer form and the withdrawal form of a record send the same calls as on `main`. The new part of `ownerWarning` is the "could not check" line, as S18 says.
- **The first write.** The Hub offers it with the times that the exchange counts: 14 days after the signing time of the final report, or the end that the exchange gives when the other party wrote.
- **Ratings.** After the reveal the form offers only what `check_revision` accepts, for all six cases.
- **The state lines.** "Told the exchange" shows only after the final proof was accepted. "At the latest" shows only while `publish_may_move_earlier` is true. A sealed opinion that was withdrawn or removed has its own line, without the text.
- **The list.** Each list has its own cursor, and a read by id sends the cursor of the page that holds the opinion. The Hub names an opinion that was listed twice, also on another page. The totals are the exchange's.
- **The closed deal.** The line comes from `exchange.deal-watches`, which is a local call. No exchange is asked.
- **Codes.** Every code of D-G2-6 and D-G2-9 has words. The new messages are in `en.ftl` and in `hi.ftl`. The two Hindi lines about "वापसी" are now feminine.
- **Translation.** An opinion, its first version, the answer and the person's own words all go through `recordText` with the key `opinion:<record_id>`.
- **Change docs.** The deviations are in the RP doc, which owns the design. The ML doc has its own entry for ML-26. The VX doc only removes a sentence that is no longer true. The planned backlog rows moved, and the work step has a new row.

### Tests, sizes and CI

- CI passed on `c68f702d` ([run](https://github.com/syneroym/syneroym/actions/runs/52594645771)): all six Rust test jobs, lints, 86 and 4 Playwright tests, and 26 demo tests. Story 96 took 5.9 minutes there.
- Run here: Hub `Tests  1480 passed (1480)` in 136 files, as in `status.md`. `tsc`, `check-change-docs`, `check-duplication`, `check-file-lengths` and the planning reference check are clean.
- The built main script in this checkout has 109 263 bytes with `gzip -9`, as in `status.md`. It was not built again.

### New findings

#### R10 — major — The Hub says that the other party cannot read a closed opinion, also when they run the exchange

*Where:* [en.ftl:1791](../../../../crates/roym_web/ui/src/i18n/en.ftl#L1791) (`opinion-form-who`), [1792](../../../../crates/roym_web/ui/src/i18n/en.ftl#L1792) (`opinion-form-change-sealed`), [1795](../../../../crates/roym_web/ui/src/i18n/en.ftl#L1795) (`opinion-take-back-sealed`), [1797](../../../../crates/roym_web/ui/src/i18n/en.ftl#L1797) (`opinion-sealed-mine`), and the same lines in `hi.ftl`; [en.ftl:1607](../../../../crates/roym_web/ui/src/i18n/en.ftl#L1607) (`home-notice-other-runs`); [roym-integrated-experience-spec.md:899](../../../roym-integrated-experience-spec.md#L899); [demo.md:1526](../../../demo/demo.md#L1526).

*Problem.* A sealed opinion is not encrypted. The RP doc states this as a known limit ("A party can run the home exchange"): that party "can read the other's sealed opinion early, and write its own after it". The Hub warns in this case, but with the wrong risk. The warning says only "They can remove records there." Next to it, the form says that the other person can read the opinion "when both of you have written". After the send, the panel says "{ $name } cannot read it yet", and later "Nobody has read your opinion". For this deal the Hub cannot know that, and it knows who runs the exchange. The spec says "only the writer can read it".

*Failure case.* This is the deal of story 96: Bob sells, and he runs the exchange. Alice reads "Bob cannot read it yet" and writes a harsh but true opinion. Bob reads it in his own store, and then writes a revenge opinion. The seal exists to stop exactly this, and the Hub told Alice that it holds.

*Fix.*

1. In the opinion form, when the owner of the exchange is the other party, say: "The other person in this deal runs this exchange. They can read your opinion before they write theirs, and they can remove it." When the owner could not be checked, say that whoever runs the exchange can read it.
2. Use words for the closed state that are true for each exchange, for example "The exchange keeps your opinion closed. It does not show it to { $name } yet", and "The exchange has shown your opinion to nobody".
3. Change the sentence in the spec, and the words "which Bob cannot read" in `demo.md`. Name the owner of the exchange in both.
4. Test the form with the other party as the owner, with a third party, and with an owner that is not known.

*Status:* Fixed (86c65212). The form, the notice and the closed state now say what each exchange can do. With the old words put back in each of the three notice lines, the matching test fails.

#### R11 — major — "Take your opinion back" can say that the opinion is removed when it stays visible for ever

*Where:* [outcome_panel.ts:481](../../../../crates/roym_web/ui/src/reputation/outcome_panel.ts#L481) (`renderOutcome`), [opinion_part.ts:161](../../../../crates/roym_web/ui/src/reputation/opinion_part.ts#L161) (`takeBackAbout`), [opinion_part.ts:155](../../../../crates/roym_web/ui/src/reputation/opinion_part.ts#L155) (`revealed`).

*Problem.* The panel reads the state once and keeps it while the page is open. Closing the part and opening it again reads nothing. Both forms take their words from this old state:

- Take back: "Nobody has read your opinion. If you take it back, it is removed".
- Change: "Nobody has read your opinion, so you can change anything", with all four ratings.

The RP doc's own deviation says why this matters: "what they do depends on who has read the opinion". A read from three days ago does not say that. An open form also keeps its old words after a new read. And a withdrawal waits for the timers, so the reveal can also come between the press and its arrival.

*Failure case.* On Monday Alice writes, and leaves the Hub open in a tab. On Wednesday Bob writes, and both opinions open. On Thursday Alice opens the deal again and presses **Take your opinion back**. She reads that it is removed. In fact it was revealed, so it stays visible to everyone with a label. She cannot undo this, and she cannot write a new one. With **Change**, her first text becomes public beside the new one, and the form does not say so.

*Proof.* A temporary test showed: 0 calls when the part is opened again after the state changed; the form then says "Nobody has read your opinion"; and after **Check again** the panel says "The opinions of this deal are open to you and …", while the open form still says "Nobody has read your opinion. If you take it back, it is removed".

*Fix.*

1. Read the state again when the person opens one of these two forms, or at least when the part is opened. When the state changed, draw the new state first.
2. In the sealed case, say both results, because the other opinion can arrive before the withdrawal does: "If { $name } still cannot read it when the exchange gets this, it is removed. If they can, it stays visible, marked as taken back." Do the same for a change.
3. When a new read moves the state from sealed to revealed, change the words and the ratings of an open form. Keep the text that the person typed.
4. Test: open again after a reveal; a reveal while a form is open.

*Status:* Fixed (8c1f0caa). The Hub reads the exchange again before these two forms, and an open form follows a new read. With no new read, or with no update of an open form, the new tests fail.

#### R12 — minor — The Hub offers to change an opinion that the exchange does not have any more

*Where:* [opinion_part.ts:43](../../../../crates/roym_web/ui/src/reputation/opinion_part.ts#L43) (`own`), [opinion_part.ts:167](../../../../crates/roym_web/ui/src/reputation/opinion_part.ts#L167) (`ownButtons`), [opinion_words.ts:75](../../../../crates/roym_web/ui/src/reputation/opinion_words.ts#L75) (`sharedLines`).

*Problem.* `held` is true for ever once the exchange accepted an opinion. Three states are then wrong. A temporary test showed each one:

1. The owner of the exchange removed the opinion after the reveal. The card says "The owner of the exchange removed this opinion", and above it stands "Until then you can change your opinion or take it back". There is no button.
2. The owner removed it while it was sealed. After the reveal the answer has no `mine`. The Hub does not say that the opinion is gone. It offers **Change** and **Take back**.
3. The exchange answers `unknown`, for example after the times of an old deal were removed. The Hub shows no line about it, and offers both buttons.

*Failure case.* In case 2, Alice changes her opinion, waits some minutes, and gets "The owner of the exchange takes no records from you". Until then she believes that her opinion stands.

*Fix.* From the reveal on, an opinion that this node had accepted and that is not in the answer is gone, except when the person took it back. The same holds for `unknown`. Show one line for it, "The exchange does not have your opinion any more", and no buttons. Give `removed` to `OpinionFacts`, so that the resolution line is not shown for case 1. Test the three cases.

*Status:* Fixed (8c1f0caa). With the gone state never seen, the removed line not hidden, or an old `unknown` believed, the new tests fail.

#### R13 — minor — An opinion is shown with no date

*Where:* [opinion_card.ts:127](../../../../crates/roym_web/ui/src/reputation/opinion_card.ts#L127) (`bodyEls`).

*Problem.* The RP doc says, in "Times" under `formed_at`: "Each opinion is shown with this date." The card shows neither the date of the deal nor the date of the opinion. The answer has both: the signing times of the halves in `view.records`, and `first_received_at_secs`. `formedOn` in [record_words.ts:215](../../../../crates/roym_web/ui/src/reputation/record_words.ts#L215) already computes the first one. No deviation says that it is left out.

*Failure case.* A reader opens the list about a seller and sees five "Bad" opinions. They cannot see whether these are from last month or from four years ago.

*Fix.* Add one line to the card: the date of the deal, and the date when the opinion arrived. Use `formedOn`. Test it in the card. `testing/opinion.ts` gives an empty view today, so it needs the two halves.

*Status:* Fixed (412ef73f). With no date line, or with the newest arrival time in place of the first, the card test fails.

#### R14 — minor — After a failed read, the Hub says that the time to write ended, and it cannot know that

*Where:* [opinion_words.ts:107](../../../../crates/roym_web/ui/src/reputation/opinion_words.ts#L107) (`firstWriteLines`), `canWriteFirst` in [opinion_part.ts](../../../../crates/roym_web/ui/src/reputation/opinion_part.ts).

*Problem.* `first_write_until_secs` is the end only when the other party wrote nothing. When they wrote, the time is longer. When the exchange does not answer, the Hub does not know which one holds. It still says "Your time to write ended on …" and shows no button. A temporary test showed it.

*Failure case.* Bob wrote on day 13. On day 16 the closed deal of Alice says "The other person wrote about this deal." She opens it while the exchange is off for an hour. The panel says that her time ended on day 14. She stops, although she still has days to write.

*Fix.* With no answer of the exchange, use the state in the watch of this deal: it has `other_wrote` and `window_ends_at_secs`, and the thread already read it. When there is no watch either, say that the time may have ended, and that **Check again** tells it. Test a failed read after `first_write_until_secs`, with and without a watch that says that the other party wrote.

*Status:* Fixed (8c1f0caa). With the watch not used, or the sure words after a failed read, the new tests fail.

#### R15 — minor — Many rules of the deal panel have no test, and two checks prove nothing

*Where:* [opinion_part.test.ts:106](../../../../crates/roym_web/ui/src/reputation/opinion_part.test.ts#L106), [96-roym-evidence.spec.ts:273](../../../../crates/substrate/tests/e2e/demo/96-roym-evidence.spec.ts#L273); section 7.1 of the plan.

*Problem.* The plan says: "For each rule, remove the rule once and see the test fail." This review broke 14 rules, one at a time, in a copy. A test of the card failed for one of them. For the other 13, below, the whole Hub suite passed (1 480 of 1 480), with one exception: the change of the take-back words fails only in `catalog.test.ts`, because a message is then used nowhere. No test looks at what that form says.

- `messages.ts` does not read the watches, so no closed deal ever shows its line;
- the take-back form always says that the opinion is removed;
- the panel always gives the change form `revealed: false`, so it offers lower ratings after the reveal;
- an open answer form moves to the place of the write form in a redraw;
- the buttons stay on during a read;
- the change and take-back buttons show while a withdrawal is on its way, or after the owner removed the opinion;
- **Write** and its line show while the first opinion is on its way;
- **Answer** stays on while an answer is on its way, and also shows for an opinion that the owner removed;
- the resolution line shows after the opinion was taken back;
- more than 100 deals go into one read of the watches, which the node refuses.

Two checks look right and prove nothing:

- "keeps an opinion closed while only its author wrote" uses an answer with `state: "sealed"` and `mine`. An exchange never sends `mine` while sealed. The real case, with the words from this node, has no test.
- In story 96, `not.toContainText(aliceOpinion)` runs on Bob's panel, which has read nothing since before Alice wrote (see R11). Her opinion may not be at the exchange yet either. The PR text calls this "a check that Bob cannot see Alice's opinion before writing".

*Fix.* Add a case for each line above. Use a sealed answer without `mine`. In the story, wait until the exchange has Alice's opinion and press **Check again** on Bob's panel before the check. If that wait costs too much time, remove the check and the sentence in the PR text: the node tests prove the seal.

*Status:* Fixed (876a3df8, 82aac264). Each of the 13 rules was removed once in a copy and a test failed. So did the closed words with a sealed answer without `mine`. The story now reads the exchange on Bob's screen after it has Alice's opinion. With the seal removed from `exchange.opinion-state`, story 96 fails there, because Bob's panel shows her words.

#### R16 — minor — The traceability matrix still says that the Hub shows no opinions

*Where:* [traceability-matrix.md:68](../../traceability-matrix.md#L68), row `[P2P-REP]`.

*Problem.* The row says "the Hub does not show opinions yet". Section 9 of the plan names this row. The PR does not change the file, and the statement is now false.

*Fix.* Say what the Hub does, and add `opinion_part.test.ts`, `opinion_card.test.ts` and story 96 to the row.

*Status:* Fixed (cdaa4572)

#### R17 — minor — Two lines in the panel say the wrong thing

*Where:* [outcome_panel.ts:423](../../../../crates/roym_web/ui/src/reputation/outcome_panel.ts#L423) (`contents`), [outcome_words.ts:168](../../../../crates/roym_web/ui/src/reputation/outcome_words.ts#L168) (`EARLIER_STANDS`).

*Problem.* A temporary test showed both:

1. The open part of a deal with no exchange has the heading "Publish the outcome". The line above it says that nothing of this deal can be published.
2. A change that is refused with `rating-lowered` or `opinion-published` says "The exchange may still have an earlier version". The exchange gives these two codes only when it holds an earlier version. So the sure line, "The exchange still has an earlier version", is right.

*Failure case.* In case 2, a person reads that their opinion may be gone, although the exchange just said that it holds it.

*Fix.* Draw the heading only for a deal with a home exchange. Add the two codes to `EARLIER_STANDS`. Test both.

*Status:* Fixed (2bbb796b). With the heading always drawn, or the two codes out of the list, the new tests fail.

### Notes, no item

- `task.md` has no "G2 result" line yet. Section 9 of the plan asks for it. Add it when the slice closes.
- The full `mise run verify` was not run for this PR. CI ran everything except `outbound-calls`. Run that gate locally before the close, as for G1c.
- The first comment of `outcome_slot.ts` has one line that is much longer than the others.

## Code review round 2 of part 2 — Claude Opus 5.6 (Claude Code), 2026-12-30

Reviewed at `1a9c14b5`: the fixes of round 1 of part 2 (`86c65212` to `1a9c14b5`). This is still [PR #470](https://github.com/syneroym/syneroym/pull/470). Line numbers are at `1a9c14b5`.

**Counts: 0 blockers, 0 major, 3 minor new. R10 to R17 confirmed. 0 open.**

### The items of round 1

"Broken again" means: the fix was undone in a copy outside the repository, and a test failed.

| Item | Result |
|---|---|
| R10 | Confirmed. The form, the closed state and the notice say what the exchange shows, and who can read an opinion early. The form is tested for four kinds of owner: the other party, a third party, not known, and not named. The spec, `demo.md` and the RP doc agree. Three other lines keep the old kind of words: R19. |
| R11 | Confirmed. The Hub reads the exchange before it opens one of the two forms, and a read that fails opens no form. An open form follows a new read, and keeps the text and a rating that is still allowed. Broken again in five ways: each time a test fails. Two forms stay open when they should not: R18. |
| R12 | Confirmed. The three cases show the right line and no buttons. Broken again in six ways: each time a test fails. |
| R13 | Confirmed. The card shows the date of the deal and the first arrival. Broken again in both parts: the card test fails. |
| R14 | Confirmed. After a failed read the time comes from the watch, and with no watch the Hub says that the time may have ended. Broken again in three ways: each time a test fails. |
| R15 | Confirmed. Each of the 13 rules was broken again, and a test of its behaviour fails. In story 96 Bob's panel now presses **Check again** after the exchange has Alice's opinion, so the check is real. |
| R16 | Confirmed. The row says what the Hub does and names the two tests. Story 96 was there already. |
| R17 | Confirmed. Both parts broken again: the tests fail. |

### What else was checked

- **Tests run here.** Hub `Tests  1512 passed (1512)` in 138 files, as in `status.md`. `tsc`, `check-change-docs`, `check-duplication` (6.22%), `check-file-lengths` and the planning reference check are clean. The built main script in this checkout has 109 493 bytes with `gzip -9` (stop 110 500). It was not built again.
- **Rules broken.** 36 changes, one at a time, with the whole Hub suite: a test catches 32. Two of the other four are in R20. The last two change nothing that a person can see: a second guard against two reads at once, and which of two equal end times is used.
- **Two reads at once.** Temporary tests pressed **Check again**, or closed and opened the part, while the read before a form was running. The panel ends in the right state.

### CI

CI is **not green** on `1a9c14b5` ([run](https://github.com/syneroym/syneroym/actions/runs/52675935292)). `Playwright E2E` failed. Lints and all six Rust test parts pass.

- The failure is in `roym-trust.spec.ts`, in the tests at lines 151, 184 and 254. This PR does not cause it. The PR has no Rust change and does not touch that test. The same three tests failed with the same error on `main` at `acba8c9f` ([run](https://github.com/syneroym/syneroym/actions/runs/52580790494)), and in M08F on 2026-12-22 ([run](https://github.com/syneroym/syneroym/actions/runs/50955648808)).
- The first error is "maximum concurrent limit of 10 for component instances reached", when the Hub publishes a listing. The two retries then fail for another reason: the tests before had suspended the member, and a retry starts again with that state.
- The multi-hop tests and the demo stories run after this test in the same job, so they **did not run**. The new version of story 96 is proven only by the local run in `status.md`. CI must pass on the last code commit before the merge.
- The run on `71995284`, which changed only planning docs, also failed: one performance test in `http_passthrough_e2e.rs`. It passes on `1a9c14b5`.

### New findings

#### R18 — minor — An open form stays when a new read says that it can do nothing

*Where:* [opinion_part.ts:208](../../../../crates/roym_web/ui/src/reputation/opinion_part.ts#L208) (`updateForms`), [opinion_form.ts:110](../../../../crates/roym_web/ui/src/reputation/opinion_form.ts#L110) (`updateOpinionForm`).

*Problem.* A new read can say that the opinions are published, or that the exchange does not have this person's opinion any more, or that its owner removed it. The panel then takes away the button of the form. A form that is already open stays, with its send button on. Its words are then wrong. A temporary test showed each case:

- The line says "The opinions of this deal are published. Everyone can read them." The open change form below it says "You can keep your rating or raise it". A published opinion cannot be changed.
- The line says "The exchange does not have your opinion any more." The open take-back form says "Your opinion stays visible, marked as taken back." After the answer `unknown`, the change form says "The exchange has shown your opinion to nobody, so you can change anything."

*Failure case.* Alice types a long change and presses **Check again**. The opinions are published now. She sends the form, and it closes. Some minutes later she reads "The opinion is published, so it cannot be changed." Nothing wrong is stored, but the form promised something that it cannot do.

*Fix.* When the panel offers no button for a form, turn off its send button, and put the reason in place of its first lines. Keep the text, so that the person can copy it. Use one rule for the button and for the form. Test a change form after `published`, and both forms after `unknown` and after a removal.

*Status:* Fixed (`5fd7cc61`). One rule now decides the buttons and the open forms. A form that can send nothing says why, hides its send button and keeps the text; a later read that allows it brings both back. The first-write form follows the same rule. The answer form and the forms of the published record are not changed. Proof: with the button left shown, the reason left out of either form, the published rule removed, the change form not marked, the first-write form skipped or the removal reason removed, a test fails each time.

#### R19 — minor — Three lines still say that nobody else read an opinion

*Where:* [en.ftl:1801](../../../../crates/roym_web/ui/src/i18n/en.ftl#L1801) (`opinion-revealed`), [1806](../../../../crates/roym_web/ui/src/i18n/en.ftl#L1806) (`opinion-other-withdrew`), [1807](../../../../crates/roym_web/ui/src/i18n/en.ftl#L1807) (`opinion-other-removed`), and the same lines in [hi.ftl:1771](../../../../crates/roym_web/ui/src/i18n/hi.ftl#L1771), 1776 and 1777.

*Problem.* The new deviation in the RP doc says: 'The Hub says that the exchange "shows" a closed opinion to nobody, not that nobody can read it.' These lines do not follow it: "Other people cannot read them yet", "They took their opinion back before anyone read it", and "The exchange's owner removed their opinion before anyone read it". The Hub cannot know this, because the owner of the exchange can read it. It is minor, because no choice of the person depends on these lines.

*Failure case.* Bob runs the exchange. He reads Alice's closed opinion in his own store, and then she takes it back. His Hub says that she did this "before anyone read it".

*Fix.* Use the words of `opinion-taken-back-sealed`: "The exchange does not show them to other people yet", "They took their opinion back before the exchange showed it to anyone", and "The exchange's owner removed their opinion before it was shown to anyone". Change `hi.ftl` too.

*Status:* Fixed (`4bcf92ae`). The three lines in `en.ftl` and `hi.ftl` use the words of the item. No test reads the literal words, so there is no break to show.

#### R20 — minor — One new test fails on a busy machine, and one rule has no test

*Where:* [opinion_read_first.test.ts:72](../../../../crates/roym_web/ui/src/reputation/opinion_read_first.test.ts#L72) (`opened`), [opinion_part.ts:74](../../../../crates/roym_web/ui/src/reputation/opinion_part.ts#L74) (`gone`).

*Problem.*

1. The first test of the file, "says both results while the opinion is closed: opinion-take-back", loads the whole panel inside `vi.waitFor`. That waits at most 1 second. Alone the test takes 0.2 to 0.4 seconds. With four copies of the unchanged suite at once, it failed in 1 of 8 runs with "expected null not to be null". With five copies, each with one change that has nothing to do with this test, it failed in at least 12 of 37 runs.
2. `gone` is false after the person took the opinion back, and while that is on its way. With each of these two conditions removed, all 1 512 tests pass. The test "offers no change while the opinion is being taken back" looks at the line `gone`, but only with answers that cannot give it: `sealed`, and `revealed` with `mine`.

*Failure case.* For 1: the test fails for a developer who builds something else at the same time. For 2: Alice took her opinion back while it was closed, and later the other opinion opens. If the condition is lost, her Hub says "The exchange does not have your opinion any more", as if the owner had removed it.

*Fix.* For 1: load the panel (`await import("./outcome_panel")`) in `beforeEach`, or give the first wait more time. For 2: add the answer `revealed` with no `mine`, once with an accepted withdrawal and once with a waiting one, and check that the line `gone` is not there.

*Status:* Fixed (`67e13136`). The panel loads in `beforeEach`, and the `gone` rule is tested with an accepted and a waiting withdrawal. Proof: with each of the two conditions removed a test fails; with the panel load slowed by 1.5 seconds the file passes with the new load and 18 tests fail without it. Five Hub suites at once, twice: all 10 runs passed.

### Notes, no item

- The text of PR #470 still has the numbers from before the fixes: 1480 Hub tests and 109 263 bytes. Update it before the PR is marked ready.
- The warning about the other party's exchange also shows in the form that publishes a record. There it now also talks about reading an opinion. It is true, and the form has a hint about opinions, so this is not an item.
- The three notes of round 1 stay as they are.

## Code review round 3 of part 2 — Claude Opus 5.6 (Claude Code), 2026-12-30

Reviewed at `64d0eb8c`: the fixes of round 2 of part 2 (`5fd7cc61` to `64d0eb8c`), and `9445142e`, which removes a clock flake in two parity tests. This is still [PR #470](https://github.com/syneroym/syneroym/pull/470). Line numbers are at `64d0eb8c`.

**Counts: 0 blockers, 0 major, 1 minor new. R18 to R20 confirmed. 0 open.**

### The items of round 2

| Item | Result |
|---|---|
| R18 | Confirmed. One rule (`takes`) decides the buttons and the open forms. Temporary tests ran 17 sequences on the change, take-back and first-write forms: published, unknown, no opinion in the answer, removed, taken back here or in the answer, sent from another place, the time to write over, and a failed read after each kind of answer. Each time the form gives a true reason, has no send button and keeps the text. A later read that allows it brings the form back, with only the ratings that are allowed then. No style shows a hidden button. |
| R19 | Confirmed. The three lines follow the deviation in the RP doc, in English and in Hindi. No other opinion line says that nobody read an opinion. |
| R20 | Confirmed. The panel loads in `beforeEach`. The unchanged Hub suite passed while the machine was also compiling and running four other copies of the suite (load 60 to 90 on 8 cores). With each of the two conditions of `gone` removed, a test fails. |

### What else was checked

- **Tests run here.** Hub `Tests  1522 passed (1522)`, as in `status.md`. `tsc`, lint, `check-change-docs`, `check-duplication` (6.22%), `check-file-lengths` and the planning reference check are clean. The built main script has 109 507 bytes with `gzip -9`, as in the RP doc (stop 110 500). It was not built again.
- **Rules broken.** 22 changes to the new code, one at a time, with the whole Hub suite. In 18 of them a test of the behaviour fails. Three of the other four are in R21. The last one changes only which ratings show in a form that cannot be sent.
- **The clock flake (`9445142e`).** In a clone outside the repository, both tests waited 1.1 seconds between the two builds, so that their clocks always differ. Both tests pass. The new helper checks that the two times are close, and removes only the expiry, the record id and the signature.

### CI

CI was not finished on `64d0eb8c` ([run](https://github.com/syneroym/syneroym/actions/runs/52693639776)) when this was written. Lints passed. The Rust tests and `Playwright E2E` were still running. The push of this review starts a new run on the same code, and that can stop the older one. So the new version of story 96 is still proven only by the local run in `status.md`. CI must pass, with the demo stories, before the merge. The `roym-trust.spec.ts` failure of round 2 is not fixed on this branch, so it can come again.

### New finding

#### R21 — minor — Three rules of the opinion buttons and forms have no test

*Where:* [opinion_part.ts:213](../../../../crates/roym_web/ui/src/reputation/opinion_part.ts#L213) (`takes`) and [opinion_part.ts:230](../../../../crates/roym_web/ui/src/reputation/opinion_part.ts#L230) (`whyOff`).

*Problem.* Each of these rules was removed, and no test of the behaviour failed:

1. While this person's opinion or its change is on its way (`mine.sending`), the panel offers no change and no take-back. All 1 522 tests pass without this condition. Round 2 removed it only together with `takingBack`, so it did not see this gap.
2. The panel offers no change when the node does not know the words of the opinion (`words !== undefined`). All 1 522 tests pass without it.
3. A form that is off because the person took the opinion back says so. Without that line, only the check for unused messages fails. No test looks at the form.

*Failure case.* For 1: Alice sends a change, and the exchange does not answer yet. If the condition is lost, her panel offers **Change** and **Take back** again, and her node refuses what she sends. For 2: the node knows that the exchange holds an opinion, but not its words. If the condition is lost, **Change** opens an empty form with the words of a first opinion.

*Fix.* Add three tests: an accepted opinion whose change has the state `waiting`, with no buttons; an accepted opinion with no words, with only the take-back button; and an open form after an accepted withdrawal, with the text `opinion-form-off-withdrawn`.

*Status:* Fixed (`ee886351`). Three tests in `opinion_part.test.ts` and `opinion_read_first.test.ts`, as the item lists them. Proof: each rule was removed in turn, and a test failed each time (`mine.sending`: 1 test; the words condition: 1; the taken-back reason: 2).

### Notes, no item

- The text of PR #470 still has the numbers from before the fixes (1480 tests, 109 263 bytes). It also says "No Rust code changed", which is not true any more: `9445142e` changes four Rust test files. Update both before the PR is marked ready.
- An open form that answers the other opinion also stays when that opinion is removed. R18 did not ask for this form, and the Hub has words for the refusal, so this is not an item.
- `visible-text.test.ts`, an older test that reads the whole Hub source, failed in 3 of the 22 changed runs at that load. It passed when the three were run again with less load. The reason was not looked at.
- The three notes of round 1 stay as they are.

## Code review round 4 of part 2 — Claude Opus 5.6 (Claude Code), 2026-12-30

Reviewed at `c30c3f98`: the fix of round 3 of part 2 (`ee886351`), which adds only tests. This is still [PR #470](https://github.com/syneroym/syneroym/pull/470).

**Counts: 0 blockers, 0 major, 0 minor new. R21 confirmed. 0 open.**

### The item of round 3

| Item | Result |
|---|---|
| R21 | Confirmed. The three tests are the ones that the item asks for. Each rule was removed again in a copy outside the repository, with the whole Hub suite. Without `mine.sending`, 1 test fails. Without the rule about the words, 1 test fails. Without the reason "taken back", 2 tests of the forms fail, and also the check for unused messages. |

### What else was checked

Hub `Tests  1526 passed (1526)`, as in `status.md`. `tsc`, lint, `check-change-docs`, `check-duplication` (6.22%), `check-file-lengths` and the planning reference check are clean. No production code changed after round 3, so the size of the main script is the same.

### CI

- **A correction of round 3.** Round 3 said that only a local run proves the new version of story 96. That was wrong. CI had already passed on `9445142e` ([run](https://github.com/syneroym/syneroym/actions/runs/52682470118)): lints, all six Rust test parts, 86 and 4 Playwright tests, and 26 demo tests with story 96. That commit has all fixes of round 1 of part 2, and the clock flake fix.
- **Still to pass.** The fixes of rounds 2 and 3 came after that commit. They change only the Hub: two source files, the two language files and two test files. The run on `c30c3f98` ([run](https://github.com/syneroym/syneroym/actions/runs/52697555800)) was not finished when this was written, and the push of this review can stop it. CI must pass on the last code before the merge.

### Notes, no item

- **Story 96 took 10.4 minutes in that CI run.** It took 5.9 minutes in CI on `c68f702d`, and 5.7 minutes on the author's machine. Its limit is 15 minutes. All demo stories together took 16.4 of 30 minutes. The likely reason is the timers; the step times were not looked at. A send that gets `retry-later` waits 60 seconds, and the wake of `exchange` runs every 60 seconds, so a try can miss its turn and wait 120. Since the fix of R15 the story waits for each of its six sends in turn. If the story ever fails on time, raise its limit first.
- The text of PR #470 is still the old one: 1480 tests in 136 files, 109 263 bytes, and "No Rust code changed". Now it is 1526 tests in 138 files, 109 507 bytes, and four changed Rust test files. Update it before the PR is marked ready.
- The other notes of rounds 1 and 3 stay as they are.
