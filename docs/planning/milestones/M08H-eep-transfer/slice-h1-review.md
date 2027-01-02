# M08H slice H1 — review

*Reader: the developer who fixes the H1 implementation plan, the developers who build H1, and the project owner. This file holds the review findings for slice H1. Plan review findings are P1, P2, …. Code review findings will be R1, R2, ….*

## Plan review round 1 — Claude Sonnet 5.6 (Claude Code), 2027-01-01

Plan reviewed: [slice-h1-implementation-plan.md](slice-h1-implementation-plan.md), written by Claude Opus 5.6, at `a1adcd63`. The code was read at the same commit.

**Change docs.** [task.md](task.md) names five docs for H1: [roym-obligations](../../changes/roym-obligations/change.md) (**OB doc**), [roym-value-exchange](../../changes/roym-value-exchange/change.md) (**VX doc**), [roym-agreements](../../changes/roym-agreements/change.md) (**AG doc**), [roym-reputation](../../changes/roym-reputation/change.md) (**RP doc**) and [service-mailbox](../../changes/service-mailbox/change.md) (**MB doc**). The review prompt named four. The MB doc is the fifth. Its design part was read. H1 changes no rule in it.

**Words used here.** *A* gives the EEP, *B* gets it, *I* is the issuer. *Writer:* the party that signs the progress snapshots of a deal (the author of the quote). *Pass:* the code of `transaction` that runs at each sync of a conversation. *Receiver fence:* the memory of a node of the call keys that it has already run. A second call with the same key is answered from that memory. The method does not run again ([ADR-0023](../../../decisions/0023-durable-async-primitives.md), section 4).

**Summary:** 1 blocker (P1), 2 major (P2, P3), 5 minor (P4 to P8). All 8 were marked fixed in `35dd1479`. Round 2 reopened P1 to P5.

### What was checked and found correct

- **The code links.** Every `file:line` link of the plan points at the named code.
- **Line counts and numbers.** The line counts in section 7.4 are right (for example `drive.rs` 714, `sync.rs` 679, `backup/sections.rs` 789, `eep.rs` 700). ADR number 0033 is free.
- **The mailbox setting.** `obligation` already takes `invoke` from its mailbox. The admission table decides the method, so `obligation.reissue` needs no manifest change.
- **Routes.** The prefix `eep.` already routes to `obligation`. `transfer.ask-again` needs its own row, as the plan says.
- **The false failure record.** Any refused confirm signs a `commitment-failure`, also when `failure_rule` is `None`. "Confirm makes no call" (D-H1-17) closes this. The confirm pass looks only at `promised`.
- **Claim rounds.** `lapse_claims` reads only `open_claims`, so a reissue round is never freed by time.
- **Numbered keys on B's side (D-H1-10).** Right. The send queue drops a repeated key only while the first call is still in the queue, and I's receiver fence would answer a repeat without a run.
- **The fork gap (D-H1-13), the rule that the holder signs a holder request, `HeldRow` with no holder, and the two places that always sign an acknowledgement** are all as the plan says.
- **Backlog.** The non-goals of section 11 that are real deferrals have rows already.
- **Change docs.** The criteria of section 3.1 are in the docs that the table names. The RP doc is the one exception to "no text changes" (P3).
- **"How this is shown to an end user"** is after the goal, with 5 user bullets and 3 developer bullets.

No build and no test was run. The size estimates were not measured again.

### Open questions

No question is open. The owner decided Q1 to Q4 on 2027-01-01. My view of each, for information only:

- **Q1 (size of `transaction`).** I agree with (a). The high estimate, 4 708 000, is over the stop of 4 700 000. So a stop near the end of part 2 is possible. That is what the stop is for.
- **Q2 (size of `obligation`).** I agree with (a). The high estimate leaves about 60 KB. The fixes for P2 and P4 are small.
- **Q3 (`transfer-not-done` in H1).** I agree with (a). Read P3: the new payment end also needs a rule for "not received".
- **Q4 (the EEP first).** I agree with (a).

### P1 — blocker — The pass never frees A's lock when the transfer ends with no endorsement

**Where:** D-H1-18. [sync.rs:172](../../../../crates/roym_transaction/src/app/sync.rs#L172) (`eep_return::run`, then the tick at line 173), [drive.rs:227](../../../../crates/roym_transaction/src/app/drive.rs#L227), [progress.rs:281](../../../../crates/roym_core/src/progress.rs#L281).

**Problem:** The plan loops "for each formed deal with a transfer that is **not final**". Its first line for the giver is "**final**, and no endorsement → transfer-unlock". That line can never run. Two more things make it worse, also after the loop is changed:

1. The pass runs after `eep_return::run`, so it runs **before** the tick. When A is the writer, the tick makes the transfer final after the pass looked at it.
2. When all commitments are final, the agreement closes itself. The drive takes timed candidates only from agreements that are not terminal. So no later sync is sure to come.

No other code frees this lock. `release_ended` frees only `failed` and `cancelled`. The drive of `obligation` has a time end only for a lock **with** an endorsement.

The same filter stops two more steps. B never calls `take` when the writer's snapshot already shows an end, but the OB doc says "B's node sends the request in any case". A's one-time card with I's answer is never tried again.

**Failure case:** A's transfer waits for a service of B (`after`). B never delivers. The transfer ends `ended-unconfirmed`, `awaited-not-settled`. A's lock stays for ever. A can never pass, demand, split or return this EEP. B's failure takes A's EEP out of use. This breaks the OB doc ("Every lock has an end") and `OB-115`.

**Fix:**

- Loop over every formed deal with an `eep-transfer` commitment, whatever the state of the commitment or of the agreement. Guard each step by its own facts.
- Giver: when `transfer-state` says `held` (no endorsement) and the commitment is final, call `transfer-unlock`. Send the answer card when there is one.
- Receiver: call `take` when an endorsement card is filed and there is no take row, also after an end.
- Run the pass **after** `tick_conversation_at`.
- Write a ledger row when nothing is left to do, as `eep_return` does. Until then, the drive keeps the conversation in its candidates, also when the agreement is terminal.
- Add to T20: the deal where A is the writer, the tick ends the transfer and closes the agreement in one sync, and the lock is gone after that sync.

*Status:* Fixed (fa145b92). Confirmed in round 4.

**Round 2 note.** The loop, the guards and the candidate list are right. Two points are not.

1. **The order "after the tick" is wrong for the writer. It was my own suggestion in round 1.** The tick gives the transfer a final state, and a final state changes nothing later. So the writer must record the endorsement and I's answer **before** the tick. Also, the tick does not run only in a sync. `agreement.get` and `agreement.progress` tick too ([agreement_ops.rs:514](../../../../crates/roym_transaction/src/app/agreement_ops.rs#L514), [progress_ops.rs:278](../../../../crates/roym_transaction/src/app/progress_ops.rs#L278)).
   - **Failure case:** the writer's node is off from a day before the track end (day 37 or later) to a day after it. When it is back, it has I's v+1, by delivery or by card. The tick runs first and writes `ended-unconfirmed`, `not-endorsed`. The pass then changes nothing. The deal says that A did not pass the EEP on, and this counts against A. But B holds the EEP.
   - **Fix:** in `sync_direct`, run `take` and the writer's step before the tick, and the unlock and card steps after it. `agreement.get` and `agreement.progress` do not tick a deal that has an open transfer. Test a writer that was off past the track end, with a sync first and with `agreement.get` first. Both give `reissued`.
2. **"Nothing is left to do" has no end.** When I never answers, the step "an answer to my own request exists" never runs, so the ledger row is never written. Such a deal stays in the candidate list for ever, and it shares the 8 places of each drive run with live deals.
   - **Fix:** say for each role what "nothing left" means. Write the row in any case when a last date has passed, for example 30 days after the track end.

**Round 3 note.** The order of the pass and the two screen reads are right now. One point is left, in the ledger row (the row that says that a node has finished with one commitment).

The receiver writes it when the commitment is final and "no endorsement card is filed". The plan compares the row with `eep-resolved:`, and `eep_return` skips a commitment that has that row ([eep_return.rs:118](../../../../crates/roym_transaction/src/app/eep_return.rs#L118)). So a card that arrives later is never taken. The same decision says "take … (also after an end)".

**Failure case:** B is the writer and was off past the track end. Its drive runs before A's card arrives. It ends the transfer and writes the row. Then the card arrives, and the pass skips it. A's own request already made I reissue to B. B's node accepts v+1 only with a take row (D-H1-12), so B never gets the EEP.

**Fix:** say that only `collect_candidates` reads the row. The pass does not skip a commitment because of it, as each step has its own guard. A new card starts a sync anyway.

### P2 — major — I "sends the answer again" under the same key, so nothing arrives

**Where:** D-H1-8 "Sending again", D-H1-10. The key is `<request record id>:<chunk>` ([wire.rs:56](../../../../crates/roym_obligation/src/app/wire.rs#L56)). [drive/outbox.rs:180](../../../../crates/roym_obligation/src/app/drive/outbox.rs#L180), [call_dedup.rs:119](../../../../crates/router/src/call_dedup.rs#L119).

**Problem:** The plan numbers the keys of B's calls, but gives no key rule for I's answers. B's calls 2 to 5 carry the same request record. An answer built with `deliver_chunks` then has the same key as the first answer. Three things follow:

1. The `out:` row of that key may still exist. The plan stores by `create`, which refuses it.
2. For at least one day after the first send, I has a `sent:` row for the key. The drive sees it and finishes with no send.
3. Later the queue sends it. But A's or B's receiver fence has run this key already. It answers from memory, and `obligation.deliver` does not run. A stored error is repeated too.

**Failure case:** I's answer reaches B's node. B refuses it, or B later restores an older backup on the same node. B's node calls again. I decides `SendAgain`. B never runs the delivery. Only "Ask again" (a new record, so a new key) helps. A test with a fake queue passes. This breaks the OB doc ("The same request again: the same answer is sent again") and part of `OB-84`.

**Fix:** Give each send its own key: `<request record id>:<send number>:<chunk>`. Keep the send number in the `answer:` row, and raise it in the same write that makes the new `out:` rows. Use this for `SendAgain` and for stored refusals. Say that the existing `deliver_chunks` gets the send number as an input. Add one test with the real queue and the real receiver fence: B runs the first answer and refuses it, B calls again, B gets the EEP.

*Status:* Fixed (c6614d88). Confirmed in round 3.

**Round 2 note.** The send number is right for an answer that has an `answer:` row. A stored refusal of a **version** also goes to each later loser. Its row is `refusal:<id>:<v>`, and such a loser has no `answer:` row. So there is no place for its send number, and a repeat can use the same key again.

**Fix:** store no number. Use the time when the `out:` rows are made. There is at most one send an hour for one address, so this time is always new. See also P9.

### P3 — major — B can publish "not received" against an A who did nothing wrong

**Where:** section 4, the B2 row "`reputation/not_received.rs` … no evidence about a transfer yet"; section 9, "RP: no text changes". [not_received.rs:115](../../../../crates/roym_core/src/reputation/not_received.rs#L115).

**Problem:** By the code, evidence about a deal with a transfer is accepted in H1. Only the transfer's EEP records are refused. `state_allows` looks at the state only, not at the kind or the reason:

- `ended-unconfirmed` is allowed for every kind, also with the reason `no-answer-seen`. A endorsed, and I did not answer. The OB doc says that this end counts against **nobody**.
- `cancelled` is allowed for a publisher that is not the writer. This covers a transfer `awaited-not-settled` (B did not pay) and, with Q3, B's payment `transfer-not-done` (I refused).
- The three new states `endorsed`, `reissued` and `refused` need an arm. The compiler asks for it. The plan does not say what it is.

`OB-122` is about the reputation view and is built in H3. It does not stop the record from being published in H1.

**Failure case:** I is off for 37 days. The transfer ends "no answer was seen". B publishes "I did not receive" against A. The exchange accepts it, and readers see it on A.

**Fix:** In `check_not_received`, allow an `eep-transfer` commitment only when it is `ended-unconfirmed` with `not-endorsed` (the case that the OB doc allows), or `promised` under the rule of today. Refuse `endorsed`, `reissued`, `refused`, `cancelled` and `no-answer-seen`. Refuse every commitment that ended `transfer-not-done`. Hide the "not received" box for these in the Hub. Add unit tests. Change `RP-12` in the RP doc, and change section 9 to say so.

*Status:* Fixed (fa145b92). Confirmed in round 4.

**Round 2 note.** The plan does what I asked in round 1, and what I asked was too wide. The new refusals also apply when the publisher is **not** the writer. Then the writer can block "not received" by what it writes in its own snapshot. Two documents say that it must not be able to:

- RP doc, "How far the writer can block it": a giver who is also the writer could mark its own commitment `cancelled`, and cases (b) to (d) of `RP-12` still let the receiver say "not received".
- OB doc, "When A is the writer": B's node still shows `not-endorsed`, and B can list the commitment.

**Failure cases:**

- A is the giver and the writer. A never endorses. A's changed node writes `cancelled`, `no-answer-seen` or `reissued`. B's "not received" is refused.
- B is the writer and the payer. A passed the EEP. B's changed node writes the payment as `cancelled`, `transfer-not-done`. A's "not received" is refused.

**Fix:**

- Apply the new refusals only when the publisher **is** the writer. Then the state is the publisher's own report. Refuse `endorsed`, `reissued`, `refused` and `no-answer-seen` there. Case (d) already refuses `cancelled`, so the sentence about `transfer-not-done` can go.
- When the publisher is not the writer, keep the rules of today. Treat `endorsed` like `promised`, `reissued` like `fulfilled`, and `refused` like `cancelled`.
- The honest case of round 1 is then handled by the publisher's node: it offers the box only when its own view shows that it did not get the thing.
- The RP doc is `status: done`, and its new `RP-12` text describes code of part 2. Move this edit to part 2 (step B10), with its tests. Then `main` does not state a rule that part 1 does not build.

**Round 3 note.** The exchange rule is right, and the RP doc is back as it was. One test row is not right. T23 says that the publisher's node hides the box for `endorsed`, `reissued`, `refused`, `cancelled`, `no-answer-seen` and `transfer-not-done`, whoever the writer is. The node builds its list with the exchange's own rule ([evidence.rs:143](../../../../crates/roym_transaction/src/app/outcome_ops/evidence.rs#L143)), and no build step adds a second rule.

**Failure case:** built as T23 says, a writer that records its own transfer as `cancelled` still blocks the other party, now in the app.

**Fix:** the node lists what `check_not_received` passes. It takes out only a thing that its own rows show that it got, for example a transfer whose new EEP version the node holds. Say this in B6, and write T23 in the same words.

**After round 4.** The owner decided on 2027-01-01 that the writer has no special rule (plan, Q5). This replaces the writer part of the round 2 fix. The part about the node's list stays. No item is open again. The plan now also records a design rule that all four rounds missed: `not_received` on a `refused` commitment (plan, section 2.3, row 9). The owner left it to H3.

### P4 — minor — Three parts of the holdings recovery are not in the steps

**Where:** D-H1-14, A8. [holdings.rs:132](../../../../crates/roym_obligation/src/app/holdings.rs#L132), [decline.rs:20](../../../../crates/roym_obligation/src/app/receive/decline.rs#L20).

**Problem:**

1. I answers `eep-unknown` when the requester has no **live latest** version. The OB doc says: only when I knows no version of the requester at all. The plan does not name this change.
2. A's node takes a decline only for a demand or a split request. The OB doc adds the holdings request. The plan does not name `receive/decline.rs`.
3. One request names at most 64 versions, and I answers one an hour. `import` queues one request for each issuer. No rule sends the next one.

**Failure case:** A passed its only EEP of I, then restores an old backup. I answers `eep-unknown`. A gets no v+1 and stays at `ask-issuer-first`.

**Fix:** Add the three changes to A8. For the third: while a version stored before the backup has no `asked:` row, the drive sends a request for the next 64 of them, at most one an hour for each issuer. Add "A passed its only EEP" and "65 live versions" to T13.

*Status:* Fixed (fa145b92). Confirmed in round 4.

**Round 2 note.** All three changes are in the plan. But the new loop of the third change has no stop. I proposed it in this form in round 1.

- It signs a new request each hour while a version has no `asked:` row. Each call is kept for retry for 30 days ([holdings.rs:33](../../../../crates/roym_obligation/src/app/holdings.rs#L33)).
- I answers only an entry where its record names A. So some versions can have no row for ever. "The next 64" has no order, so these can block the others.

**Failure case:** I is off for a month. A's node then has about 720 waiting calls for one issuer. The limit of one service is 10 000 waiting calls ([types.rs:92](../../../../crates/async_queue/src/queue/types.rs#L92)). Some silent issuers fill it, and then `obligation` can queue no call at all. When I has a mailbox, A's node also deposits one message each hour, and each stays for up to 7 days. That is 168 of the 500 places of I's mailbox ([mailbox.rs:61](../../../../crates/core/src/config/mailbox.rs#L61)). Three such holders leave no place for other people.

**Fix:** at most one open holdings request for each issuer. Make the next one only when the earlier one has its answer, or its call has ended, with the waiting times of D-H1-10. Ask only for live versions, and ask the ones first that were asked longest ago. Add one test: the issuer is off for three days, and one request waits.

**Round 3 note.** One open request for each issuer is right. Two rules were lost when the text was changed.

1. **No stop.** The old text asked "while a version stored before the backup time has no `asked:` row newer than the restore". The new text has no such condition. Read as written, the node asks for ever, in turn over all live versions.
2. **No time between two requests.** The words "at most once an hour" are gone. I answers one holdings request an hour for one holder. A request that follows an answer at once is usually refused with `rate-limited`. That is `call-failed`, so the node waits 7 days.

**Failure case:** A has 65 live versions of one issuer. The second request is refused, and A cannot pass that version for a week (`ask-issuer-first`). T13 expects two requests in turn.

**Fix:** ask only while a live version from before the backup has no `asked:` row newer than the restore. Wait at least one hour after the last request to that issuer.

### P5 — minor — "A call has ended" can use all five calls in a few minutes

**Where:** D-H1-10. [drive.rs:576](../../../../crates/roym_obligation/src/app/drive.rs#L576).

**Problem:** The plan makes the next call "when a call has ended and no answer is there". `delivered` is a final state. With I online, call 1 is `delivered` at once, and the signed answer comes only after I's drive has run.

**Failure case:** I's drive is slow or fails for some minutes. B's node makes calls 2 to 5. Later, no automatic call is left.

**Fix:** Say which ends count. Make the next call when the last one ended **without** reaching I (`call-failed`, `given-up`, `undeliverable`). After `delivered`, wait (for example 7 days, as A's own request does). Add one test.

*Status:* Fixed (c6614d88). Confirmed in round 3.

**Round 2 note.** The wait after `delivered` is right. The list of states is wrong. `call-failed` means that the receiver **got** the call and answered with an error ([outbox_forwarding.rs:273](../../../../crates/router/src/proxy/outbox_forwarding.rs#L273)). `undeliverable` also covers a refusal that the receiver signed ([outbox_parked.rs:242](../../../../crates/router/src/proxy/outbox_parked.rs#L242)). So both mean that I was reached. Also, `status-lost` is not named ([drive.rs:283](../../../../crates/roym_obligation/src/app/drive.rs#L283)).

**Failure case:** I answers with an error, for example `eep-unknown` after its own restore. B's node makes the next call at once, and all five calls go in a few minutes. Or B's node was off for three weeks, the status is gone, and B's node never calls again.

**Fix:** make the next call at once only after `given-up` and `status-lost`. After `delivered`, `call-failed` and `undeliverable`, wait 7 days. Change T14 in the same way.

### P6 — minor — A pending reissue looks like a redemption on I's node

**Where:** D-H1-7, D-H1-8. [views.rs:122](../../../../crates/roym_obligation/src/app/views.rs#L122), [wire_request.rs:297](../../../../crates/roym_obligation/src/app/wire_request.rs#L297).

**Problem:** A reissue takes a claim round. The ledger counts every claim round with no `free:` row as a redemption, whatever its purpose. So I's wallet shows "In a redemption" until v+1 is signed. A demand or a split request that arrives in this time is declined with `eep-claimed`. The plan adds `ClaimPurpose` but no reader uses it for these two.

**Failure case:** I's owner opens the wallet while a reissue waits and reads that the EEP is being redeemed. It is not.

**Fix:** These two readers look at `purpose`. For `Transfer`, the wallet says that the EEP is being passed, and the demand or split request gets `retry-later`.

*Status:* Fixed (35dd1479). Confirmed in round 2.

### P7 — minor — Two state lists that the compiler does not check

**Where:** section 5, B2. [transition.rs:68](../../../../crates/roym_core/src/deal/transition.rs#L68) (`is_final`), [eventlog.rs:338](../../../../crates/roym_core/src/eventlog.rs#L338) (`failure_event`).

**Problem:** B2 lists places that the compiler does not find. Two are missing. `is_final` uses `matches!`, so `reissued` and `refused` must be added by hand. `failure_event` ends with `_ => None`. The full `match` above it makes the developer choose a group for the new states, but the plan does not say what the deal's event log records for a reissued or a refused transfer.

**Failure case:** `refused` is put beside `failed`. `failure_event` answers `None`, and the log says nothing about the refusal.

**Fix:** Add both functions to the B2 table. State the log event for `reissued` and for `refused`. Add the two states to T17 and one log test.

*Status:* Fixed (35dd1479). Confirmed in round 2.

### P8 — minor — After a restore, the two new cards read "not verified"

**Where:** B4 and B6. [backup.rs:676](../../../../crates/roym_transaction/src/app/backup.rs#L676).

**Problem:** A stored card row does not keep the envelope. At import, a card is checked against a history store of its kind. A type with no history becomes `verified: false` with "referenced record history not present in import". `transaction` keeps no endorsement and no refusal (D-H1-15), so the two new types have no history.

**Failure case:** A restores. Every transfer card in the chat shows as not verified.

**Fix:** Name the rule for the two types in B6: treat them like contact cards and shown cards (a reason of their own), or keep a history store for them. Add one backup test.

*Status:* Fixed (35dd1479). Confirmed in round 2.


## Plan review round 2 — Claude Sonnet 5.6 (Claude Code), 2027-01-01

Checked: the changes of `35dd1479` to the plan and to the RP doc, at `e7c84790`. The code was read at the same commit. No build and no test was run.

**Summary:** 0 blocker, 3 major (P1, P3, P4), 3 minor (P2, P5, P9) reopened or added in round 2. All 6 were marked fixed in `c6614d88`. Round 3 reopened P1, P3, P4 and P9.

| Item | Result |
| --- | --- |
| P1 | Open again, major. The order with the tick, and no end for the candidate list. |
| P2 | Open again, minor. A refusal of a version has no place for the send number. |
| P3 | Open again, major. A writer can now block "not received". |
| P4 | Open again, major. The hourly holdings loop has no stop. |
| P5 | Open again, minor. `call-failed` and `undeliverable` mean that I was reached. |
| P6 | Confirmed. The two readers are right. The other readers of claim rounds need no change. |
| P7 | Confirmed. The statement uses a `commitment-failed` entry only to mark an item as ended. It blames nobody. |
| P8 | Confirmed. For the builder: the Hub turns reason codes into words in [refused.ts:6](../../../../crates/roym_web/ui/src/cards/refused.ts#L6). Add `transfer-card-from-backup` there. |

The new `file:line` links of the plan point at the named code.

### Open questions

No question is open. My view of Q1 to Q4 is the same as in round 1: I agree with (a) for all four.

One thing for the owner: the fix of P3 changed `RP-12`, a rule of a finished document, and the owner was not asked. The owner should see the text that the fix of P3 gives.

### P9 — minor — I sends each answer to two addresses under one key

**Where:** D-H1-8, D-H1-9. [wire.rs:56](../../../../crates/roym_obligation/src/app/wire.rs#L56), [store.rs:548](../../../../crates/roym_obligation/src/app/store.rs#L548). OB doc, "Steps of a reissue", step 4. Round 1 missed this.

**Problem:** I sends its answer to the `reply_to` of the request and to the `reply_to` of the endorsement. The key is `<request record id>:<send number>:<chunk>`. It has no part for the address, and the id of the `out:` row is made from the key. So the two addresses give the same row ids. `create` writes nothing when one id appears twice.

**Failure case:** an implementer calls `deliver_chunks` once for each address. The one `create` of `ver:`, `confirmed:` and `out:` rows writes nothing, and the drive fails in the same way at each run. No reissue is ever stored. The first test finds this, so it is minor.

**Fix:** put the address number into the key, for example `<request record id>:<send time>:<address number>:<chunk>`. Make one set of rows when the two addresses are equal. Say this in D-H1-8, for the first send and for each later one.

*Status:* Fixed (fa145b92). Confirmed in round 4.

**Round 3 note.** The `out:` rows are right now. The same write has a second row for each chunk, the *send row*, which keeps the state of that delivery. Its id has only the request and the chunk number, for example `reqsend:<request>:<chunk>` for a split ([split.rs:471](../../../../crates/roym_obligation/src/app/split.rs#L471)). I did not name this row in round 2. With two addresses its id appears twice, and `create` writes nothing. At a later send the id exists already, with the same result.

**Fix:** the send row id also takes the send time and the address number. Say this in D-H1-8. The new cases of T16 find this, so it is also safe to leave it to the builder.

## Plan review round 3 — Claude Sonnet 5.6 (Claude Code), 2027-01-01

Checked: the changes of `c6614d88` to the plan and to the RP doc, at `c2bca03e`. The code was read at the same commit. No build and no test was run.

**Summary:** 0 blocker, 0 major, 4 minor (P1, P3, P4, P9) reopened in round 3. All 4 fixed in `fa145b92` (0 open). There is no new item. Each of the four needs one or two sentences in the plan. The notes are under the items.

| Item | Result |
| --- | --- |
| P1 | Open again, minor. The order is right. The ledger row can stop a late `take`. |
| P2 | Confirmed. The key is right. The send row is in P9. |
| P3 | Open again, minor. The exchange rule is right. T23 asks the node to hide too much. |
| P4 | Open again, minor. The stop condition and the hour between requests are gone. |
| P5 | Confirmed. The states are right. |
| P9 | Open again, minor. The send rows still use one id twice. |

The RP doc is the same as before round 1. Its `RP-12` change now comes in part 2 (step B10).

### Open questions

No question is open. My view of Q1 to Q4 is the same as before: I agree with (a) for all four. The owner has still to see the new `RP-12` rule before step B10. My view: it is right, because the receiver can still answer a writer that records a false end.

## Plan review round 4 — Claude Sonnet 5.6 (Claude Code), 2027-01-01

Checked: the changes of `fa145b92` to the plan, at `a4ae7d44`. This round checked the four open items and the changed text, as [session-strategy.md](../../session-strategy.md) says for a later review. The code was read at the same commit. No build and no test was run.

**Summary:** 0 blocker, 0 major, 0 minor. **0 open.** P1, P3, P4 and P9 are confirmed fixed. There is no new item. The plan is ready to build.

| Item | Result |
| --- | --- |
| P1 | Confirmed. Only the candidate list reads the row. To run the writer's step again is safe: an event that changes nothing signs no new snapshot ([progress_ops.rs:170](../../../../crates/roym_transaction/src/app/progress_ops.rs#L170)). For the builder: on a closed agreement such an event answers `Terminal` ([progress.rs:255](../../../../crates/roym_core/src/progress.rs#L255)). The pass ignores this error and goes on with the next commitment. |
| P3 | Confirmed. The node keeps the exchange's rule and hides only what its own rows show. For the builder: T23 is a Hub test, so test the node's rule in `transaction` too. |
| P4 | Confirmed. The stop condition and the hour are back. |
| P9 | Confirmed. The send rows now have different ids. |

### One limit of the design (not a finding)

B is the writer, and its node is off past the track end. Its first drive can run before A's card arrives. Then the deal says that A did not pass the EEP on. This stays, also when B later gets the EEP. The OB doc ends the transfer at the track end, so the plan follows the design. Consider a backlog row when part 2 is built.

### Open questions

No question is open. My view of Q1 to Q4 is the same as before: I agree with (a) for all four. The owner has still to see the new `RP-12` rule before step B10.

## Code review round 1 — Claude Opus 5.6, 2027-01-02

Reviewed at `c8d620fc`. The base is `main` at `68a65786`. This is [PR #481](https://github.com/syneroym/syneroym/pull/481), part 1 of H1: the records, and the work of `obligation`. Line numbers are at `c8d620fc`.

*A* gives the EEP, *B* gets it, *I* is the issuer. *v* is the version that A holds.

**Counts: 2 blockers, 12 major, 13 minor. 27 open.**

The base design is there and the normal path works. The problems are in two places: what happens when one party is not honest (R1 to R4, R7), and what happens after a restore, a long wait or a second drive (R5, R6, R8, R10, R12).

### What was checked and found correct

- **The wire method.** `obligation.reissue` is `VerifiedOnly`. The six local methods of `transaction` cannot be called from outside. `transfer.ask-again` has its own route.
- **Only the drive signs.** The wire handler stores facts. A signed record is stored by `create`. `done:` lets only one of "reissued" and "ended" win.
- **The order of the answers.** `decide` follows the table of the OB doc. "Send again" comes before `double-spend`. The one missing row is R1.
- **A's lock.** Two `endorse` calls give one record. A lock and a return write first and then read, so one of them stops.
- **Who holds what.** `is_mine` is used by the list, the get, the newest version and the log. The positions of a statement follow the holder, for a whole and for a partial transfer. Nobody acknowledges a version that names another person.
- **The records.** `home_exchange` stays the same along a chain. The two reserved split fields are gone. A record that has expired can still be verified for a proof.
- **Forks.** A demand and a split request with another text of the same version record the fork and get a signed `version-unknown`.
- **Limits.** The sixth reissue of a day gets `retry-later`. The per-issuer limit counts an EEP that is on its way in.
- **Backup.** The export has the new rows, and the import builds the index rows of `pendreissue:` and `anssend:` again.
- **Crash tests.** A whole reissue and a partial one are stopped after each write in `eeps`, and both end with one answer.
- **Changed functions.** In `demand`, `split`, `holdings` and `transaction` I compared the bodies with `main`. I found no changed order of checks and no new error that the plan does not name.
- **Deviations.** The nine rows of plan section 2.3 are in the OB doc, with the same meaning. The backlog rows of section 8 are there.
- **Sizes of files.** No Rust file of the diff is over 800 lines.

### Tests and CI

- `gh pr checks 481`: all checks passed on `c8d620fc` (the six Rust test jobs, lints and licenses, Playwright E2E, CLA). Benchmarks and Coverage did not run. I did not run the full suite.
- `status.md` gives no test counts, so there was nothing to compare.
- The proofs below come from temporary tests in `roym_obligation`, which I deleted. A finding with no *Proof* comes from reading the code.

### New findings

#### R1 — blocker — A closed EEP can be reissued and is live again

*Where:* [transfer.rs:124-192](../../../../crates/roym_core/src/eep/transfer.rs#L124) (`check_endorsement`), [decide.rs:50-110](../../../../crates/roym_obligation/src/app/reissue/decide.rs#L50) (`decide`), [chain.rs:9-55](../../../../crates/roym_core/src/eep/chain.rs#L9) (`check_chain_step`).

*Problem.* Nothing on I's side checks that version v is `live`. `check_endorsement` compares ids, holder and times, but not the status. `decide` has no fact for it. `check_chain_step` does not refuse a next version after a closed one. Only A's own node checks `live`, and A can use a changed node.

*Failure case.* I honours A's EEP. Version 2 has the status `closed`. A signs an endorsement of version 2 for Carol, and Carol sends the request. I's drive signs version 3: `live`, full value, holder Carol. I now owes the same promise a second time.

*Proof.* A temporary service test closed the EEP, then sent the request. The answer was `{}` and the drive signed version 3 with `live`.

*Fix.* Refuse a version that is not `live` in `check_endorsement` and in `check_chain_step` (for every cause that continues an EEP, except `reinstated` if the design needs it). In `reissue.rs`, also read the status of I's stored version, not only of the sent text. Answer `eep-invalid` and store nothing, as for other bad requests. Add a core test for each place and a service test with a redeemed EEP and with a split one.

*Status:* Fixed (5e606b53). Proof: reverting the live-status check in core failed `a_closed_version_cannot_be_endorsed_or_extended_except_by_reinstatement`; reverting the stored-status check failed `a_closed_stored_version_and_a_split_closing_version_are_not_reissued`. Confirmed in round 2.

#### R2 — blocker — A new holder can lengthen an EEP with a deposit proof from its own mailbox

*Where:* [reissue.rs:255-274](../../../../crates/roym_obligation/src/app/reissue.rs#L255) (`verify_the_rest`), [reissue.rs:441-444](../../../../crates/roym_obligation/src/app/reissue.rs#L441) (`finish_admission`).

*Problem.* `first_deposit` decides the arrival time, and the waiting days are added to the expiry (OB-83). The host checks that the proof is correct for the `destination` that the proof names. It does not know which destination is right. The caller must compare it, as [evidence.rs:111](../../../../crates/roym_core/src/eep/evidence.rs#L111) does. `reissue.rs` never reads `checked.destination`. It also does not compare the stored time with the time of the endorsement. The OB doc says that the mailbox must be the one that I's own service record named.

*Failure case.* B runs a service and a mailbox of its own. B's mailbox signs a `stored` receipt for B's request with a time 20 days ago. I takes this as the arrival. I also takes a request after the expiry as in time. A and B can do this again with each transfer, so the EEP never ends.

*Proof.* A temporary service test used a proof with another destination, stored 20 days before the endorsement was signed. Version 2 ended 38 days from now. Without the old time it ended in 18 days.

*Fix.* Use the proof only when `checked.destination` is this service's own id, and when the stored time is not before the signing time of the endorsement and of the request (with the normal clock difference). Otherwise ignore the proof, as the OB doc says. Do the same check in `records.rs` (`push_endorsement_counters`). Tests: another destination, and a stored time before the endorsement. In both, the expiry stays the same.

*Status:* Fixed (5e606b53). Proof: disabling the destination/time checks in reissue failed `a_proof_for_another_destination_or_before_the_endorsement_is_ignored`; disabling them in records failed `a_proof_with_another_destination_or_before_the_endorsement_is_not_a_countersign`. Confirmed in round 2.

#### R3 — major — Any old deposit proof saves an endorsement signed with a compromised key

*Where:* [reissue.rs:261-269](../../../../crates/roym_obligation/src/app/reissue.rs#L261).

*Problem.* The stored time of `first_deposit` is added as a countersign of the endorsement before `proof_matches` is called (line 270). So the proof does not have to contain this endorsement. [records.rs:223-235](../../../../crates/roym_obligation/src/app/records.rs#L223) does it in the right order.

*Failure case.* A thief has A's delegated key. A marks the key as compromised. After that, the thief signs an endorsement to itself with an earlier date. It sends any real deposit proof from before the revocation, for example of an old demand. I accepts the endorsement and gives the EEP to the thief.

*Proof.* A temporary service test: with no proof the answer is `eep-invalid`. With a proof of an `obligation.demand` call the request is accepted and an `answer:` row exists.

*Fix.* Build the countersign only inside the `if proof_matches(…)` block, and after the checks of R2. Add a test with a proof of another call.

*Status:* Rejected: part 1 has no `eep-transfer` commitment kind, so no transfer deal reaches `check_not_received`; `names` already rejects `Cause::Transferred`, and Q5 plus the node's list are part 2 (B2, B6). **Round 2:** confirmed as fixed. This note was wrong: it speaks about another function. The code now checks the proof before it is used as a countersign, and `a_proof_of_another_call_does_not_save_a_compromised_endorsement` tests it.

#### R4 — major — The double-spend rule does not check who signed the records

*Where:* [double_spend.rs:85-91](../../../../crates/roym_core/src/eep/double_spend.rs#L85) (`endorsement`), [double_spend.rs:93-128](../../../../crates/roym_core/src/eep/double_spend.rs#L93) (`check_named_refusals`), [double_spend.rs:130-146](../../../../crates/roym_core/src/eep/double_spend.rs#L130) (`check_used`).

*Problem.* The rule compares the payloads of the two endorsements. It does not check that the signer of each endorsement is its `from_did`. It does not check that a refusal is signed by `issuer_did`, or that it names the same EEP, version and `eep_record`. It does not check that the `used` version is signed by the issuer and is the version after v of this EEP.

*Failure case.* (1) Mallory signs two endorsements with Alice's DID in `from_did`. `eep.double-spend-proof` answers `proof: true` against Alice. (2) A cheating A signs a refusal itself and names it, so a real proof against A answers `answered-before`. (3) A made-up `used` version removes the time rule. H3 will publish these proofs, so this is the rule that decides who cheated.

*Proof.* A temporary test with two endorsements signed by another person got `proof: true`.

*Fix.* Check `record.issuer == from_did` for both endorsements. Check signer, `eep_id`, `version` and `eep_record` for each refusal. Check signer, `eep_id`, `version == v + 1` and `prior == eep_record` for `used`. One core test for each case. The test `different_versions_and_signers_are_refused` uses two honest holders, so it does not cover this.

*Status:* Fixed (2431e378). Proof: disabling each signer check failed `endorsements_signed_by_another_key_are_not_endorsements`, `a_named_refusal_must_be_signed_by_the_issuer_and_name_the_version`, and `a_used_version_must_be_signed_by_the_issuer_and_follow_the_endorsement`. Confirmed in round 2.

#### R5 — major — After a restore, one answer from I clears every version of the holdings request

*Where:* [transfer.rs:541-559](../../../../crates/roym_obligation/src/app/receive/transfer.rs#L541) (`mark_asked_entries`).

*Problem.* One holdings request names up to 64 versions. When one entry of the answer is accepted, the function writes `asked:` rows for all versions of the request. D-H1-14 and OB-118 say that each entry is taken on its own.

*Failure case.* A restores an old backup. A's node still shows two EEPs, but A gave the second one away after the backup. I answers in several calls. After the first one arrives, `transfer-check` also accepts the second EEP. A, who is honest, signs a second endorsement of it. This is a double spend, and the proof names A.

*Proof.* A temporary test with two EEPs and one answer: both `asked:` rows exist, and the check of the other EEP succeeds.

*Fix.* Mark only the version that the accepted record answers: the same version, the version before the one that arrived, or the `eep_id` and `version` of the decline. A part of a split marks the closed version only together with the closing version. Test: two versions, one answer; the other one still gives `ask-issuer-first`.

*Status:* Fixed (5e606b53). Proof: marking every requested version failed `a_holdings_answer_marks_each_entry_on_its_own` after the first answer. **Round 2:** the failure case is fixed, but the fix made a new problem, R29.

#### R6 — major — When an endorsement ends by date with no answer, A can never pass the EEP again

*Where:* [transfer.rs:487-514](../../../../crates/roym_obligation/src/app/receive/transfer.rs#L487), [transfer.rs:87-99](../../../../crates/roym_obligation/src/app/drive/transfer.rs#L87), [sends.rs:141](../../../../crates/roym_obligation/src/app/drive/transfer/sends.rs#L141), [ask.rs:168-251](../../../../crates/roym_obligation/src/app/transfer/ask.rs#L168).

*Problem.* Three things come together. (1) The drive writes `lockfree:` when the date passes. Later the signed refusal arrives. `lockanswer:` and `lockfree:` are made in one `create`, so the old `lockfree:` stops both, and the result is ignored (`let _ =`). The refusal is lost. (2) A's own calls stop at `valid_until_secs`. (3) After the end, `transfer.ask-again` queues a call with a "retry until" that is already in the past, so the outbox ends it without a send.

*Failure case.* A passes an EEP to B. I is offline for 35 days. Then I signs `endorsement-ended`, and it arrives at A. A still gets `ask-issuer-first`, also when the new terms name this refusal. Each new "Ask again" changes nothing. A must redeem the EEP or lose it. OB-78 and OB-115 say that A can pass it again.

*Proof.* A temporary test on the real clock delivered the refusal twice. No `lockanswer:` row was made, and both checks gave `ask-issuer-first`. The queued call had its end 2 073 701 seconds in the past.

*Fix.* Store `lockanswer:` in its own `create`, and make `lockfree:` only if it is missing. Do not ignore the result. For a request after the end date, use a fixed time from now (for example 30 days) as "retry until". Let A's own sends go on after the end while no answer exists. Test with a moved clock: freed by date, then the refusal, then a new lock that names it.

*Status:* Fixed (5e606b53). Proof: skipping a lock round when `lockfree:` exists failed `a_refusal_after_the_end_date_is_stored_and_a_new_lock_names_it`. Confirmed in round 2.

#### R7 — major — A and B accept a reissue to the wrong person or with the wrong value

*Where:* [transfer.rs:89-142](../../../../crates/roym_obligation/src/app/receive/transfer.rs#L89) (`accept_for_take`), [transfer.rs:145-203](../../../../crates/roym_obligation/src/app/receive/transfer.rs#L145) (`accept_for_lock`).

*Problem.* Both functions check the link to v and the endorsement id in `cause`. They do not compare the new version with the endorsement: `holder_did` with `to_did`, or the parts of a split with `part_minor`.

*Failure case.* I signs version v+1 with Carol as the holder, and puts the endorsement for B in `cause`. B's node stores the answer `reissued`, and so does A's. In part 2 the commitment becomes `reissued` and B pays, but B holds nothing.

*Proof.* A temporary test delivered a version for another person. Both `take:` and `lockanswer:` got `reissued`.

*Fix.* Before anything is stored, check: for a whole transfer, `holder_did == to_did` and no `part_minor`; for a partial one, part 1 has `to_did` and `part_minor`, and part 2 has A and the rest. A version that fails is not taken. Put the rule in `roym_core`, so that `check_used` (R4) can use it too.

*Status:* Fixed (5e606b53). Proof: dropping `version_matches_endorsement` from acceptance failed `a_version_for_another_holder_is_not_taken_by_a_take_or_a_lock`. Confirmed in round 2.

#### R8 — major — Two drives in the same second lose the answer

*Where:* [rows.rs:44-105](../../../../crates/roym_obligation/src/app/reissue/rows.rs#L44) (`prepare_deliveries`, `queue_deliver_with`), [reissue.rs:78-79](../../../../crates/roym_obligation/src/app/drive/transfer/reissue.rs#L78), [refusals.rs:224-225](../../../../crates/roym_obligation/src/app/drive/transfer/refusals.rs#L224).

*Problem.* The index rows in `outbox` have a key made of the request id, the second, the address and the chunk. Two runs in the same second write the same keys. The loser of the `create` then deletes its index rows, and these are also the rows of the winner. The send code finds work only through these rows.

*Failure case.* A timer and a wake start two drives in the same second. Run 1 signs version v+1 and its `out:` rows. Run 2 loses and deletes the index. The answer stays in `out:` and is never sent. A and B hear nothing until B's next call, 7 days later.

*Proof.* A temporary test stopped run 1 after its `create` and let run 2 finish. `out:` was there, and no index row was left.

*Fix.* After a clash, delete an index row only if the `out:` row it points to does not exist. The drive already drops an index row that points to nothing (D-H1-8), so it is also safe to delete nothing. Add the "two drives at one time" test of T7. [split.rs:439](../../../../crates/roym_obligation/src/app/split.rs#L439) has the same pattern on `main`; fix it here or add a backlog row.

*Status:* Fixed (5e606b53). Proof: deleting the pending index unconditionally failed `deleting_an_outbox_index_keeps_the_row_that_has_its_out_row`. Confirmed in round 2.

#### R9 — major — A refusal of a version reaches only one of several waiting endorsements

*Where:* [transfer.rs:464-478](../../../../crates/roym_obligation/src/app/receive/transfer.rs#L464).

*Problem.* A refusal for the version (`endorsement: null`) answers every endorsement of v. The loop returns after the first `take:` row. It also writes over an answer that is already there, also over `reissued`. The same function stores only one round for A.

*Failure case.* A offers the same EEP to B in two deals. I refuses the version. Only one of B's two deals gets the answer. The other one waits until its end date, and B cannot prove the refusal there.

*Proof.* A temporary test with two `take:` rows: one has the answer, the other has none.

*Fix.* Store the refusal in every row that it answers and that has no answer. Never change an existing `reissued`. Do the same for the rounds of A's lock.

*Status:* Fixed (5e606b53). Proof: stopping take answers after the first failed `a_version_refusal_answers_every_waiting_take_and_every_lock_round`. Confirmed in round 2.

#### R10 — major — One bad row stops all work of the drive

*Where:* [transfer.rs:20-31](../../../../crates/roym_obligation/src/app/drive/transfer.rs#L20), [reissue.rs:29-97](../../../../crates/roym_obligation/src/app/drive/transfer/reissue.rs#L29), `transfer::process(host, now).await?` in [drive.rs](../../../../crates/roym_obligation/src/app/drive.rs).

*Problem.* Every step and every row uses `?`. An error in one row ends the whole drive. The steps after it, the sends and the cleanup do not run. The next drive reads the same row first and stops again. D-H1-9 also asks for a limit of rows in each step, and there is none.

*Failure case.* One `pendreissue:` row cannot be read, or the signing of one row fails each time. From then on, this node signs no reissue and no refusal for anybody, and it cleans nothing.

*Proof.* A temporary test with one broken pending row and one good one: the drive answers `-32603`, and the good one is not signed.

*Fix.* Handle the error of each row: log it, count it, go on with the next row. Keep `?` only for errors of the store itself. Give each step a limit of rows, and return `again: true` when rows are left.

*Status:* Fixed (5e606b53). Proof: propagating the bad row's parse error failed `a_bad_reissue_row_does_not_stop_a_good_one`. **Round 2:** the failure case is fixed, but the new limit made a new problem, R28.

#### R11 — major — A pending transfer still looks like a redemption

*Where:* [wire_request.rs:302-325](../../../../crates/roym_obligation/src/app/wire_request.rs#L302) (`coded_version_check`), [ledger.rs:144-150](../../../../crates/roym_obligation/src/app/ledger.rs#L144), [views.rs:80-82](../../../../crates/roym_obligation/src/app/views.rs#L80).

*Problem.* D-H1-7 names two readers of claim rounds that must check `purpose`. Neither does. The Deviations do not name this.

*Failure case.* (1) A demand or a split request arrives while a reissue waits for the drive. I signs the decline `eep-claimed`. The right answer is `retry-later`. The signed reason is false, and the holder does not try again. (2) I's wallet says `claimed` for an EEP that is being passed.

*Proof.* Two temporary tests: `coded_version_check` gives `EepClaimed`, and `eep.list` gives the state `claimed`.

*Fix.* In `coded_version_check`, answer `retry-later` when the active round is `Transfer`. In `ledger.rs` and `views.rs`, keep the two purposes apart and give a transfer its own state. Add the two checks of T6.

*Status:* Fixed (5e606b53). Proof: removing the transfer retry-later branch or the `passing` state failed `the_wallet_shows_a_pending_reissue_as_passing_and_a_split_gets_retry_later`. Confirmed in round 2.

#### R12 — major — After a restore, I signs a double-spend refusal with an empty proof

*Where:* [rows.rs:482-538](../../../../crates/roym_obligation/src/app/reissue/rows.rs#L482) (`build_used_by`).

*Problem.* `build_used_by` reads the winning endorsement from the `answer:` row. When this row is gone, it uses an empty text. Missing refusals are left out with no error, and the id of the version is used in the place of its text.

*Failure case.* I restores a backup and learns version v+1 through catch-up. The loser asks. I signs `double-spend` with `endorsement_envelope: ""`. This refusal is stored once for all later losers (`refsig:`). A loser can never prove the double spend with it (OB-80, OB-125).

*Proof.* A temporary test removed the `answer:` row. The signed refusal has the reason `double-spend` and an empty endorsement.

*Fix.* Never sign `double-spend` without both texts. When the winning endorsement is missing, use the answer that the OB doc gives for this case, and record it in the OB doc if the table has no row for it. Make `check_refusal` in `roym_core` refuse an empty envelope. Test: remove the `answer:` row, then send the losing request.

*Status:* Fixed (5e606b53). Proof: removing the fallback failed `a_missing_winner_answer_falls_back_to_eep_claimed_with_the_next_version`. Confirmed in round 2.

#### R13 — major — `obligation` is 310 737 bytes over the stop that the owner set

*Where:* [status.md](status.md), [the plan](slice-h1-implementation-plan.md), section 7.4 and Q2.

*Problem.* The stop is 2 600 000 bytes. The component has 2 910 737. Part 1 added 771 437 bytes. The plan expected 280 000 to 400 000. The plan says to stop and ask. The developer wrote the number down in three places and went on. This is honest, but the decision is still missing. H2 and H3 also add to this component.

*Failure case.* The PR is merged with no decision. Then the size at the end of H1 becomes the accepted size without a yes from the owner.

*Fix.* The owner decides before the merge. First look for the cause: [eeplog.rs:1](../../../../crates/roym_obligation/src/app/eeplog.rs#L1) has many parse helpers that do the same thing, and each call of `paging::filter_map` makes its own copy of the code. My view: measure again after the fixes and after this cleanup, then ask with the real number.

*Status:* Fixed (5e606b53): cleanup done and component measured at 2 875 612 bytes after the fixes (from 2 910 737); still over the 2 600 000 stop. Owner decision on the limit remains open before merge. **Round 2:** closed. The owner set the limit for H1 to 3 200 000 bytes on 2027-01-02. In this checkout the size is 2 954 883 bytes.

#### R14 — major — Tests of the plan are missing, and two tests prove nothing

*Where:* [tests.rs:166](../../../../crates/roym_obligation/src/app/transfer/tests.rs#L166), [tests.rs:288-293](../../../../crates/roym_obligation/src/app/transfer/tests.rs#L288), [OB doc](../../changes/roym-obligations/change.md), "Tests not built for every listed case".

*Problem.* (1) `double_spend_proof_rejects_a_lone_endorsement` has no assertion. (2) Line 166 has `assert!(… || true)`, which is always true. (3) T5 (one case for each rule of OB-74, no row and no record after each) is not there. (4) The list in the OB doc names nine missing cases. It does not name "two drives at one time" of T7, a demand during a pending reissue of T6, or T5. No backlog row exists for any of them. (5) The list ends with "The code paths exist for each". R8 and R12 show that two of these paths are wrong.

*Failure case.* R1, R4, R8, R11 and R12 are all inside cases that the plan asked for. CI is green with all of them.

*Fix.* Write the missing tests of T5, T6 and T7, and a test for each finding here. For a test that is really not needed, give the reason in the Deviations and add a backlog row. Give the two empty tests a real assertion or delete them.

*Status:* Fixed (5e606b53): T5, T6/T7 and the finding tests are added; the remaining deferred service and real-queue cases are in the backlog and OB Deviations. Confirmed in round 2.

#### R15 — minor — A request can get no answer and no error

*Where:* [rows.rs:155-160](../../../../crates/roym_obligation/src/app/reissue/rows.rs#L155), [rows.rs:435-480](../../../../crates/roym_obligation/src/app/reissue/rows.rs#L435).

*Problem.* D-H1-8 says that a clash never ends with silence. When an answer row exists and is not ready, or when the `create` of a refusal clashes, the handler returns `{}` and queues nothing for this request.

*Failure case.* A's own request arrives first and waits for the drive. B's request arrives one second later. The answer goes only to the addresses of the first request. B hears it after its next call, 7 days later.

*Fix.* After a clash, read the facts and decide again, at most three times, then answer `retry-later`. For a repeat of a pending answer, answer `retry-later` too, or add this request's address to the row.

*Status:* Fixed (5e606b53). Proof: returning `{}` for a pending answer failed `a_repeat_of_a_pending_answer_is_retry_later_and_queues_nothing`. Confirmed in round 2.

#### R16 — minor — A repeated partial transfer sends A's part to B

*Where:* [rows.rs:166-168](../../../../crates/roym_obligation/src/app/reissue/rows.rs#L166) (`send_answer_again`).

*Problem.* The first answer sends each person the right records (D-H1-12). A repeat sends all stored records to both addresses.

*Failure case.* B asks again and gets three records: the closing version, its own part and A's part. B's node also stores A's part in `held`. B then knows the id of A's EEP. `is_mine` hides the row, so no wrong balance is shown.

*Proof.* A temporary test: the repeat to B has 3 records, and B's `held` has two parts.

*Fix.* Choose the records for each address in the same way as `sign_partial` does. In `accept_part`, B takes only the part that names B.

*Status:* Fixed (5e606b53). Proof: sending all stored envelopes to both addresses failed `a_repeated_partial_answer_sends_b_only_its_part_and_b_takes_only_that_part`. Confirmed in round 2.

#### R17 — minor — The new rows are never deleted

*Where:* [drive/cleanup.rs](../../../../crates/roym_obligation/src/app/drive/cleanup.rs).

*Problem.* The OB doc says that refusal rows are kept for 30 days after the expiry, and at least 30 days after the end of the endorsement, and are then deleted. D-H1-9 asks for this rule. There is no rule for `answer:`, `refusal:`, `refsig:`, `done:`, `late:`, `refusalwait:` and `anssend:`. The Deviations do not say so.

*Failure case.* A holder can make I store up to 5 signed refusals a day for each version. They stay for ever, and each drive reads them all.

*Fix.* Add the keep rule, with a test on a moved clock. Or add a deviation and a backlog row.

*Status:* Fixed (5e606b53). Proof: skipping transfer-row cleanup failed `transfer_rows_are_kept_until_thirty_days_past_expiry_and_end_then_deleted`. Confirmed in round 2.

#### R18 — minor — The limit of 5 refusals a day counts only `version-unknown`

*Where:* [reissue.rs:107-121](../../../../crates/roym_obligation/src/app/reissue.rs#L107).

*Problem.* The OB doc and D-H1-7 limit every refusal of one endorsement to 5 a day for one version. The code counts only the reason `version-unknown`.

*Failure case.* A signs 1 000 endorsements that have already ended. I signs 1 000 `endorsement-ended` records on one day.

*Fix.* Count every `RefuseEndorsement`, and also the `eep-expired` refusals of `late:` rows. Test the sixth one.

*Status:* Fixed (5e606b53). Proof: counting only `version-unknown` failed `every_endorsement_refusal_counts_against_the_daily_limit`. Confirmed in round 2.

#### R19 — minor — The holdings recovery waits 7 days after a good answer

*Where:* [holdings_loop.rs:59-76](../../../../crates/roym_obligation/src/app/drive/transfer/holdings_loop.rs#L59).

*Problem.* The next request waits 7 days after every `delivered` call, also when I has answered. The plan allows one request an hour.

*Failure case.* A restores a backup with 65 live EEPs of I. The first request names 64. The last EEP stays blocked with `ask-issuer-first` for 7 days.

*Fix.* When the last request has its answers, wait only one hour. Build the test with 65 versions from the plan.

*Status:* Fixed (5e606b53). Proof: always waiting 7 days failed `sixty_five_live_versions_take_two_holdings_requests_one_hour_apart`. Confirmed in round 2.

#### R20 — minor — A node asks again although it has the answer

*Where:* [sends.rs:177-235](../../../../crates/roym_obligation/src/app/drive/transfer/sends.rs#L177) (`next_own_sends`), [ask.rs:168-251](../../../../crates/roym_obligation/src/app/transfer/ask.rs#L168).

*Problem.* Neither place checks for `lockanswer:`.

*Failure case.* A has the refusal or the new version. A's node still sends up to five calls.

*Fix.* Stop when `lockanswer:` exists. `next_own_sends` also has code that can never run (lines 226-233); delete it.

*Status:* Fixed (5e606b53). Proof: ignoring `lockanswer:` in `lock_answered` failed `an_own_request_stops_when_the_answer_is_here`. Confirmed in round 2.

#### R21 — minor — After a crash, A's open demand gets no decline

*Where:* [reissue.rs:99-133](../../../../crates/roym_obligation/src/app/drive/transfer/reissue.rs#L99) (`recover_done`), [reissue.rs:205-213](../../../../crates/roym_obligation/src/app/drive/transfer/reissue.rs#L205).

*Problem.* `recover_done` stops when the answer is already `reissued`. A crash after `update_answer` and before `decline_open_demands` is then never repaired. Also, when the daily limit of declines is reached, the demand is marked `declined` with no signed decline.

*Failure case.* A's demand for v ends as "no answer" against I. OB-87 says that it gets `version-superseded`.

*Fix.* Run `decline_open_demands` also when the answer is already `reissued`. On `decline-cap`, leave the demand open and try again on the next day.

*Status:* Fixed (5e606b53). Proof: marking a demand declined on `decline-cap` failed `a_decline_cap_leaves_the_demand_open_and_it_is_declined_the_next_day`. Confirmed in round 2.

#### R22 — minor — Two writes of a `take:` row can lose data

*Where:* [sends.rs:88-91](../../../../crates/roym_obligation/src/app/drive/transfer/sends.rs#L88) (`next_take_sends`).

*Problem.* The new call number and the `out:` row are written with two `put` calls. The whole `take:` row is written from a copy that was read earlier.

*Failure case.* An answer arrives between the read and the write, and the old copy without the answer replaces it. Or the node stops between the two writes, and the call is never sent.

*Fix.* Read the row again just before the write and keep its answer. Write the `out:` row first.

*Status:* Fixed (5e606b53). **Round 2:** open again. `take:` is fixed, `ask:` is not (see round 2).

#### R23 — minor — The lock call cannot be repeated, and rounds sort as text

*Where:* [lock.rs:128-198](../../../../crates/roym_obligation/src/app/transfer/lock.rs#L128), [endorse.rs:32](../../../../crates/roym_obligation/src/app/transfer/endorse.rs#L32), [state.rs:32](../../../../crates/roym_obligation/src/app/transfer/state.rs#L32).

*Problem.* A second `transfer-lock` with the same agreement and commitment answers `eep-being-passed`, not the existing round. Two places take the newest round with `.last()` on keys that sort as text.

*Failure case.* (1) `transaction` stops after the lock and before it stores the result. Its next run gets an error for its own lock. (2) In round 10, "10" sorts before "2", so `endorse` and `transfer-state` read an old round.

*Proof.* A temporary test called the lock twice: the second call gives `eep-being-passed`.

*Fix.* Return the existing round for the same agreement, commitment and terms. Take the maximum of the round as a number. Test both.

*Status:* Fixed (5e606b53). Proof: skipping the existing-round match failed `a_second_lock_with_the_same_terms_returns_the_existing_round_and_newest_round_is_numeric`. **Round 2:** the failure case is fixed, but the repeat also returns a freed round, R30.

#### R24 — minor — `transfer-check` misses cases on both sides

*Where:* [transfer.rs:135-168](../../../../crates/roym_obligation/src/app/transfer.rs#L135) (`in_use`), [transfer.rs:242-259](../../../../crates/roym_obligation/src/app/transfer.rs#L242), [transfer.rs:271-315](../../../../crates/roym_obligation/src/app/transfer.rs#L271).

*Problem.* (1) A split request with no answer blocks the EEP for ever, while a demand stops to block at `answer_by_secs`. (2) The giver side does not check the part value or the currency; the lock finds a bad part later. (3) The receiver side does not check that B is not A and not I (`eep-transfer-party`).

*Failure case.* I never answers a split request. A can never pass this EEP.

*Fix.* Give the split the same kind of end. Do the same checks in `transfer-check` and in `transfer-lock`, in one shared function.

*Status:* Fixed (5e606b53). Proof: removing the split end-time check failed `a_split_with_no_answer_stops_blocking_after_seven_days`; bypassing the shared term check failed `giver_check_and_lock_share_the_part_and_currency_checks_and_receiver_rejects_self`. Confirmed in round 2.

#### R25 — minor — The acknowledgement of a holdings decline has no address

*Where:* [decline.rs:68-82](../../../../crates/roym_obligation/src/app/receive/decline.rs#L68).

*Problem.* When A no longer has the version, `issuer_address` becomes an empty text. The node then signs an acknowledgement and sends a call to the address "".

*Failure case.* The call fails in the outbox, and I never learns that A has the decline.

*Proof.* A temporary test shows an `obligation.acknowledge` call with an empty target.

*Fix.* Use the issuer address of the holdings request. The row is already loaded (`DeclineTargetRow::Holdings`).

*Status:* Fixed (5e606b53). Proof: dropping the holdings issuer address failed `a_holdings_decline_acknowledgement_uses_the_issuer_address`. Confirmed in round 2.

#### R26 — minor — The docs are not complete

*Where:* [OB doc](../../changes/roym-obligations/change.md), [ADR-0033](../../../decisions/0033-eep-transfer-and-reissue.md), [task.md](task.md).

*Problem.* (1) The Test column of OB-74 to OB-125 names no test for part 1. The VX and AG docs do. (2) The row `refusalwait:` is in no document. (3) The ADR says that the component "grows past the limit" and that "the plan records this as an open size question". This is a state of today, and Q2 is decided. An ADR is permanent. (4) The plan (line 654) wants the ADR to say what each record shows to each person. It does not. (5) `task.md` lists a component `directory`, which no longer exists.

*Failure case.* A later reader cannot find the proof of a criterion, and the ADR will be wrong after the size decision.

*Fix.* Add test names for the criteria that part 1 meets. Add `refusalwait:` to the Deviations and the developer guide. Remove the size sentence from the ADR and add the four disclosures. Delete the stale size.

*Status:* Fixed (81dea2fe). ADR disclosures added; OB test columns, deviations, backlog and developer guide updated; planning-reference and change-doc checks pass. Confirmed in round 2.

#### R27 — minor — Code rules of AGENTS.md

*Where:* [records.rs:1](../../../../crates/roym_obligation/src/app/records.rs#L1), [eeplog.rs:1](../../../../crates/roym_obligation/src/app/eeplog.rs#L1), [lock.rs:195-196](../../../../crates/roym_obligation/src/app/transfer/lock.rs#L195), [rows.rs:133](../../../../crates/roym_obligation/src/app/reissue/rows.rs#L133), [chain.rs:6-8](../../../../crates/roym_core/src/eep/chain.rs#L6).

*Problem.* (1) About 15 lines like `let _ = take_key;` hide values that nobody uses. (2) Many paths inside the code have more than one `::`. The import pass was not done. (3) Five functions use `#[allow(clippy::too_many_arguments)]`; the others use `#[expect]` with a reason. (4) `eeplog.rs` has parse helpers twice (`v_face` and `parse_face`, `v_envelope_currency` and `parse_currency`). (5) The comment of `check_chain_step` says "unchanged … holder". This is now false. (6) D-H1-12 says that the split and the partial transfer share `build_split_rows`. `sign_partial` builds its own rows, and the Deviations do not say so.

*Failure case.* An unused value that is hidden is often a check that was forgotten.

*Fix.* Delete the hidden values and the parameters behind them. Do the import pass. Merge the helpers, which also makes the component smaller (R13). Correct the comment. Use `build_split_rows`, or write a deviation.

*Status:* Fixed (5e606b53). Hidden values and duplicate helpers removed, imports cleaned, suppressions use `expect`, chain comment fixed, and the partial-transfer deviation recorded in 81dea2fe. Confirmed in round 2.

## Code review round 2 — Claude Opus 5.6, 2027-01-02

Reviewed at `5c969dae`. This round checks the fixes of R1 to R27 and the code that the fixes changed. Line numbers are at `5c969dae`.

**Counts: 0 blockers, 3 major, 5 minor. 8 open at the review; 7 open after the owner decided R13.**

- Major: R13 (closed by the owner on 2027-01-02), R28, R29.
- Minor: R22 (open again), R30, R31, R32, R33.

### What was checked and found correct

- **Both blockers are fixed.** R1: `check_endorsement`, `check_chain_step` and the stored status all refuse a version that is not `live`. R2: a deposit proof counts only when its destination is the issuer's address, its time fits the endorsement and the request, and it carries the same request.
- **R3 is fixed, not rejected.** The author's note is about `check_not_received`, which is another function. The finding was about the countersign, and that code is right now.
- **The other fixed findings:** R4, R6 to R9, R11, R12, R14 to R21, R24 to R27. The code does what each *Fix* asks. I read each change and the name and aim of its test.
- **R5, R10 and R23:** the failure case of round 1 is gone. Each fix made a new problem: R29, R28 and R30.
- **`anssend:` rows** keep their `kind` and their creation time when the drive writes a new send state, so the cleanup finds them.

### Tests and CI

- CI is **not finished** for `5c969dae`. CLA and "Lints, licenses & checks" pass. The six Rust test jobs and Playwright E2E were still waiting when this was written. Read `gh pr checks 481` again before the merge.
- CI **failed** on `6a96adfc`, which changed documents only: one test of this slice is not stable (R33).
- I ran the tests of the two crates: `roym-obligation` 180 passed, `roym-core` 1114 passed. `status.md` said 1108 for core (R32).
- The proofs below come from temporary tests in `roym_obligation`, which I deleted.

### Open from round 1

**R13 — major — size of `obligation`.** The author wrote 2 875 612 bytes. A build in this checkout gives **2 954 883** bytes, which is 354 883 over the stop of 2 600 000. In this checkout the components with no change, for example `catalog` (1 679 767), have the same size as in round 1. In the author's numbers they are all 2% to 3% smaller. So the author measured with another build setup, and the two numbers cannot be compared. With one setup, the fixes made `obligation` 44 146 bytes larger (2 910 737 before). The owner decides with the larger number. *Status:* Closed. **Decided 2027-01-02, owner:** the limit for H1 is 3 200 000 bytes. Measure again after the next fixes and at the end of part 2.

**R22 — minor — the `ask:` row is still written before its `out:` row.** *Where:* [sends.rs:239](../../../../crates/roym_obligation/src/app/drive/transfer/sends.rs#L239) (`next_own_sends`). `next_take_sends` is right now. In `next_own_sends`, a stop between the two writes leaves a counted call that is never sent. *Fix.* Write the `out:` row first, as for `take:`. *Status:* Fixed (08352bcd). Proof: reverting the transfer drive steps to `c29df882` failed `an_own_send_writes_its_out_row_before_counting_the_ask`. Confirmed in round 3.

### New findings

#### R28 — major — After 50 finished rows, the drive never reaches new rows

*Where:* `MAX_STEP_ROWS` in [drive/transfer.rs:21](../../../../crates/roym_obligation/src/app/drive/transfer.rs#L21), used at [drive/transfer.rs:63](../../../../crates/roym_obligation/src/app/drive/transfer.rs#L63), [refusals.rs:36](../../../../crates/roym_obligation/src/app/drive/transfer/refusals.rs#L36), [refusals.rs:102](../../../../crates/roym_obligation/src/app/drive/transfer/refusals.rs#L102), [refusals.rs:168](../../../../crates/roym_obligation/src/app/drive/transfer/refusals.rs#L168), [refusals.rs:270](../../../../crates/roym_obligation/src/app/drive/transfer/refusals.rs#L270), [sends.rs:55](../../../../crates/roym_obligation/src/app/drive/transfer/sends.rs#L55), [sends.rs:137](../../../../crates/roym_obligation/src/app/drive/transfer/sends.rs#L137), [sends.rs:213](../../../../crates/roym_obligation/src/app/drive/transfer/sends.rs#L213), [holdings_loop.rs:65](../../../../crates/roym_obligation/src/app/drive/transfer/holdings_loop.rs#L65), [reissue.rs:43](../../../../crates/roym_obligation/src/app/drive/transfer/reissue.rs#L43).

*Problem.* Each step reads all its rows, takes the first 50, and then skips the rows that need no work. Many of these rows stay in the store after they are finished: a signed `refusal:`, a freed `lock:`, an answered `take:`, an answered `ask:`. Others only wait: `late:`, `refusalwait:`, or a pending row with an error. The order is the order of the ids, and it does not change. So the same 50 rows are taken in every run. `more` is also true in every run, so the drive answers `again: true` for ever. The wake worker then calls the drive about once a second and not once a minute.

*Failure case.* (1) A passes more than 50 EEPs over the years. No rule deletes `lock:` rows. A new lock that sorts after the first 50 is never freed by date, and A's own request after 7 days is never made. A cannot use that EEP. (2) I has signed 50 refusals. The next refusal is never signed, so an honest B gets no answer until old rows are deleted. (3) B has 50 answered `take:` rows. The second call for a new one is never made.

*Proof.* Two temporary tests. With 60 `refusal:` rows, 50 were signed in run 1 and still 50 after run 5, with `again: true` each time. With 50 freed locks and 10 locks whose quote ended long ago, none of the 10 was freed in 4 runs, also with `again: true`.

*Fix.* First remove the rows that need no work, then take 50. The step already reads the whole collection, so it can collect the ids of `refsig:`, `lockuse:`, `lockfree:` and `lockanswer:` in one read. Set `more` only when a row with work is left. A row that waits for a time or had an error is not "more". Test each step with 51 finished rows and one new row, and check that `again` is false at the end.

*Status:* Fixed (08352bcd). Proof: reverting the transfer drive steps to `c29df882` failed all ten step tests: `fifty_plus_finished_locks_do_not_hide_a_new_lock`, `fifty_plus_waiting_lates_do_not_hide_a_due_late`, `fifty_plus_signed_refusals_do_not_hide_a_new_refusal`, `fifty_plus_bad_pending_refusals_do_not_hide_a_new_answer_refusal`, `fifty_plus_waiting_refusal_waits_do_not_hide_a_ready_one`, `fifty_plus_waiting_takes_do_not_hide_a_new_take_send`, `fifty_plus_finished_locks_do_not_hide_a_new_own_request`, `fifty_plus_waiting_asks_do_not_hide_a_new_own_send`, `fifty_plus_waiting_holdings_issuers_do_not_hide_a_due_issuer`, `fifty_plus_bad_pending_reissues_do_not_hide_a_new_ended_one`. Each test uses more than 50 rows that need no work, one new row, and checks that `again` is false at the end. Confirmed in round 3; one rest is R34.

#### R29 — major — After a restore, A can never pass a part of a split

*Where:* [receive/transfer.rs:626](../../../../crates/roym_obligation/src/app/receive/transfer.rs#L626) (`mark_asked_for_version`).

*Problem.* The fix of R5 returns at once for every version with the cause `split-part`. This is right for the closed parent. But a part is also an EEP of its own, and A's holdings request names it. When I answers with this part, no `asked:` row is written for it.

*Failure case.* A passes a part of an EEP and keeps the rest. Later A restores a backup. A's node asks I, and I answers with A's part. `transfer-check` still gives `ask-issuer-first`. Each later answer has the same result, so A can never pass this EEP, and A's node asks I again every hour. OB-118 says that A can pass it after I's answer. The same happens for a part of a plain split.

*Proof.* A temporary test with a partial transfer, a restore, one holdings request and its answer. The request named both EEPs. Only the parent got an `asked:` row. The check of A's part gave `ask-issuer-first`.

*Fix.* Mark the exact `eep_id` and version that arrived, for every cause. `mark_asked_entries` already ignores an entry that the request does not name. Do not mark the parent because of a part. Test: a part that A holds is asked about and answered, and then `transfer-check` accepts it.

*Status:* Fixed (4686cf07). Proof: restoring the early return for `SplitPart` failed `after_a_restore_an_answered_split_part_is_accepted_for_passing`. Confirmed in round 3.

#### R30 — minor — A repeated lock returns a round that is already freed

*Where:* [lock.rs:160](../../../../crates/roym_obligation/src/app/transfer/lock.rs#L160) (`transfer_lock`).

*Problem.* The fix of R23 returns the existing round when the terms are the same. It does not check if this round is freed.

*Failure case.* `transaction` locks, unlocks, and locks again with the same terms, for example when a stopped run is repeated. The second lock answers `round: 1` as a success, but no lock holds. A can redeem the EEP at the same time. Later `endorse` refuses with `eep-being-passed`, and the deal cannot go on. There is no double spend.

*Proof.* A temporary test: lock, unlock, lock. The last call answered `round: 1`, `lock::holds` was false, and `endorse` gave `eep-being-passed`.

*Fix.* Return the existing round only when it has no `lockuse:` row with `Freed` and no `lockfree:` row. If it is freed, go on with the normal checks and make the next round.

*Status:* Fixed (4686cf07). Proof: restoring the old existing-round match failed `a_repeated_lock_after_unlock_makes_the_next_round` (got round 1, expected 2). Confirmed in round 3.

#### R31 — minor — The new state `passing` is not in the docs and has no words in the Hub

*Where:* [views.rs:251](../../../../crates/roym_obligation/src/app/views.rs#L251), [wallet.ts:52](../../../../crates/roym_web/ui/src/screens/wallet.ts#L52).

*Problem.* `eep.list` and `eep.get` can now answer the state `passing`. The plan, the OB doc and the developer guide do not name it. The comment of `issuer_state_word` lists the states without it. `STATE_WORDS` in the Hub has no entry for it.

*Failure case.* The wallet of the issuer shows the code word `passing`, also in a Hub that is not in English.

*Fix.* Add the state to the Deviations of the OB doc and to the developer guide. Add a message for it in each language, or write in the Deviations that part 2 adds it.

*Status:* Fixed (43b606d8), docs in b87e129e. Proof: deleting `eep-state-passing` from `en.ftl` failed `catalog.test.ts` (the Hindi id list and the source id list). The UI suite passed (1693 tests). Confirmed in round 3.

#### R32 — minor — Some written results are not right

*Where:* [status.md](status.md), [task.md](task.md), [deferred-backlog.md](../../deferred-backlog.md), [the OB doc](../../changes/roym-obligations/change.md), and two test files.

*Problem.* (1) The sizes of the other components in `task.md` and the backlog come from another build setup (see R13). The size of `obligation` was corrected with the decision on R13. (2) `status.md` said 1108 tests for core; it is 1114. (3) Five lines that hide an unused value are left in tests: [core transfer/tests.rs:194](../../../../crates/roym_core/src/eep/transfer/tests.rs#L194) and line 317, and [extra.rs:61](../../../../crates/roym_obligation/src/app/transfer/tests/extra.rs#L61) and lines 241 and 502.

*Failure case.* A later size check compares with a number that is too small.

*Fix.* Measure all components again after the fixes, with `mise run build:roym` in the main checkout, and use these numbers in all four documents. Delete the five lines.

*Status:* Fixed (b87e129e, 9d303de7). Measured in the main checkout with `mise run build:roym` after the fixes: `obligation` 2 979 559 bytes (limit 3 200 000), `transaction` 4 471 650, `exchange` 4 198 532, `web` 320 327, `catalog` 1 679 767, `conversation` 1 084 489, `membership` 959 778, `inbox` 820 026, `profile` 791 607, `scheduling` 720 970. All four documents use these numbers. The five hidden lines are deleted. Tests: roym-core 1114 passed, roym-obligation 193 passed. Confirmed in round 3.

#### R33 — minor — A test of this slice fails from time to time

*Where:* [extra.rs:301](../../../../crates/roym_obligation/src/app/transfer/tests/extra.rs#L301), in `a_late_request_waits_seven_days_then_gets_eep_expired`.

*Problem.* The handler of `obligation.reissue` stores the `late:` row with the real clock. The test reads the clock earlier, as `real_now`, and then runs the drive at exactly `real_now + 7 days`. When one second passes between the two reads, the 7 days of the row are not over, and the drive signs nothing.

*Failure case.* CI on a slow machine is red with no code change.

*Proof.* "Test 3/6" on `6a96adfc` failed at the check `refusals.len() == 1` with 0. The same code passed on `c8d620fc`. 40 runs on this machine all passed, so it is rare. The fixes did not change this test.

*Fix.* Run the second drive some time after the limit, for example at `real_now + 7 * DAY + 60`. Look for the same form in the other new tests that use `clock_now()` with a handler.

*Status:* Fixed (9d303de7). Proof: with a one-second delay after the clock read, the old exact `real_now + 7 * DAY` drive failed `a_late_request_waits_seven_days_then_gets_eep_expired` (0 refusals, expected 1); with `+ 60` the same delayed test passed. Other new tests that read `clock_now()` with a handler were checked and have no exact boundary. Confirmed in round 3.

## Code review round 3 — Claude Opus 5.6, 2027-01-02

Reviewed at `4716d279`. This round checks the fixes of R22 and R28 to R33. Line numbers are at `4716d279`.

**Counts: 0 blockers, 0 major, 1 minor. 1 open (R34).**

### What was checked and found correct

- **R22.** `next_own_sends` reads the row again, writes the `out:` row first and then the `ask:` row. The test stops the second write.
- **R28.** Every step now removes finished and waiting rows before it takes 50. I ran my two tests of round 2 again. 60 refusals are all signed after 2 runs, and 60 locks are all freed after 2 runs. Then `again` is false. The new file `bounds.rs` has one test for each step.
- **R29.** A part of a split gets its own `asked:` row, and the parent gets none from it. The new test does the partial transfer, the restore and the answer, and then `transfer-check` accepts the part.
- **R30.** A freed round is not returned again. The next lock makes round 2, and it holds.
- **R31.** The Hub has words for `passing` in English and Hindi. The OB doc and the developer guide name the state.
- **R32.** The build in this checkout is 2 979 559 bytes for `obligation`, as the documents say. This is under the limit of 3 200 000. The sizes of `transaction` and `exchange` also match. The five unused values are gone.
- **R33.** The test now runs the drive 60 seconds after the limit.

### Tests and CI

- I ran the tests of the two crates: `roym-core` 1114 passed, `roym-obligation` 193 passed. These are the numbers of `status.md`.
- CI is **not finished** for `4716d279`. CLA passes, and all other jobs were waiting. Read `gh pr checks 481` again before the merge.
- The proof below comes from a temporary test, which I deleted.

### New finding

#### R34 — minor — Late requests over the daily limit keep the drive busy and hide other late requests

*Where:* [refusals.rs:53-68](../../../../crates/roym_obligation/src/app/drive/transfer/refusals.rs#L53) (`process_late`).

*Problem.* This is the rest of R28. A `late:` row whose 7 days are over counts as work. But the drive answers only 5 a day for one EEP version (`take_refusal_day`). The other rows stay, and they count as work again in the next run. `store_late` has no limit of its own for one EEP.

*Failure case.* A holder of one expired EEP signs 60 endorsements of it and sends 60 requests. After 7 days the drive answers 5 and keeps 55. So `again` is true in every run, and the drive runs about once a second and not once a minute, for many days. If these rows sort first, the late request of another holder is not answered until fewer than 50 of them are left. No value is lost.

*Proof.* A temporary test sent 70 requests for one EEP from one caller. 60 were stored and 10 got `rate-limited`. After 7 days, 55 rows were left in each of 3 runs, with `again: true`. In a second test with 120 such rows, the one late request for another EEP was not answered in 5 runs.

*Fix.* When the work list is built, leave out the rows of an EEP version whose count for today is full, and take at most 5 rows for one version. They are not "more" today. Test: 60 due rows of one version and one of another version. The other one is answered in the first run, and `again` is false at the end. A `pendreissue:` row that waits for the next day because of `decline-cap` has the same form; leave it out of "more" in the same way.

*Status:* Fixed (9026d994), docs in a1e625e9. Proof: restoring the old drive step files failed both `sixty_due_late_requests_of_one_version_do_not_hide_another` (55 rows left after 5 answers, and the other version was not answered in the first run) and `pending_reissues_waiting_on_the_decline_cap_are_not_more_work`. Tests: roym-core 1114 passed, roym-obligation 195 passed; parity reissue and obligation passed; real-node reissue e2e passed. `obligation` is 2 987 588 bytes after the fix, under the limit of 3 200 000. Confirmed in round 4.

## Code review round 4 — Claude Opus 5.6, 2027-01-02

Reviewed at `05e507d3`. This round checks the fix of R34.

**Counts: 0 blockers, 0 major, 0 minor. 0 open.** R1 to R34 are closed.

### What was checked and found correct

- **Late requests.** `process_late` takes only as many rows of one EEP version as the daily limit still allows. I ran my test of round 3 again, now over 13 days. 60 late requests for one EEP are answered 5 a day. The second run of each day answers `again: false`. The author's test shows that the late request for another EEP is answered in the first run.
- **Pending reissues.** A finished reissue that waits only for the decline limit is not counted as work on that day.
- **The limits are only read, not used up.** `refusal_day_left` and `decline_day_left` use the same counter keys as the functions that count.
- **Size.** `obligation` is 2 987 588 bytes in this checkout, as the documents say. The limit is 3 200 000.

### A note, not a finding

If the node stops just after it stores a reissue, and the decline limit of this EEP is full, and a demand is open, then the recovery now waits for the next day ([reissue.rs:55-81](../../../../crates/roym_obligation/src/app/drive/transfer/reissue.rs#L55)). Until then the answer row says `pending-reissue`, and a repeated request gets `retry-later`. The new version is already queued to both people, so nothing is lost. A temporary test shows that the next day's run repairs the row. No change is needed.

### Tests and CI

- I ran the tests of the two crates: `roym-core` 1114 passed, `roym-obligation` 195 passed. These are the author's numbers.
- CI passed on `79461fd6`, which has the fixes of R1 to R33. For `05e507d3`, with the fix of R34, CLA and "Lints, licenses & checks" pass, and the test jobs were not finished. Read `gh pr checks 481` again before the merge.

## Code review round 5 — Claude Opus 5.6, 2027-01-02

Reviewed at `78451672`, [PR #482](https://github.com/syneroym/syneroym/pull/482), against `origin/main`. This round reads part 2, stages B1 to B10.

**Counts: 2 blockers, 13 major, 9 minor. 24 open** (R35 to R58). R1 to R34 stay closed. Round 4 left nothing open, so no earlier fix had to be checked again.

The happy path works: one whole transfer, all nodes on, no stop, no refusal. The findings are about what happens when something goes wrong: a stop, a refusal, a restore, a long deal, a partial transfer. No service test covers these cases (R48).

### What was checked and found correct

- **The state table** of `eep-transfer` in [transfer.rs](../../../../crates/roym_core/src/deal/transition/transfer.rs) is the table of the OB doc. Deals with no transfer keep their track ends.
- **The lock as a hold.** `confirm` makes no call, and `failure_rule` is `None` for a transfer. So a transfer never signs a `commitment-failure` (D-H1-17).
- **The parties.** The issuer cannot be a party of the transfer. The check runs at quote, at accept and at filing. `after-not-supported` is refused.
- **Cancel** answers `eep-transfer-started` when the counterparty gives a transfer whose `after` is empty or settled.
- **The running clock** adds at most 300 seconds a run and is written before the sync. After a restore the mark moves down, in A's favour.
- **Access.** There is no new wire method. All new calls between services are local. `obligation.take` now sends to the issuer's address from the version, which fixes a real error of part 1.
- **The backup** checks the three new ledger kinds.
- **`not_received`** follows Q5. The publisher's node hides the box only when its own rows show the new version.
- **A part amount** in the quote form reaches the record: the declared value and `face_value_minor` are always equal.

### Tests and CI

- CI is **not finished** for `78451672`. "Lints, licenses & checks" and CLA pass. "Playwright E2E" and "Test 1/6" to "Test 6/6" are pending. Read `gh pr checks 482` again before the merge.
- I ran the tests of the three crates: `roym-core`, `roym-obligation` and `roym-transaction` 1874 passed. The Hub's unit tests: 1693 passed. Both are the numbers of `status.md`. The Hub number is the same as before part 2, so part 2 added no Hub test.
- The sizes in `status.md` are **not** the sizes of this checkout. See R49.
- R36, R37 and R39 were proven with temporary tests in `roym-core`, which I deleted. The others come from reading the code. I say so where a finding needs a test to be sure.

### New findings: blockers

#### R35 — blocker — A lost endorsement card is never sent again, and the EEP can be lost

*Where:* [eep_transfer.rs:310](../../../../crates/roym_transaction/src/app/eep_transfer.rs#L310) and [:358](../../../../crates/roym_transaction/src/app/eep_transfer.rs#L358) (`giver_before`).

*Problem.* `obligation.endorse` stores the endorsement first. Then the card is sent. The result of the send is dropped (`let _ = send_card_and_file(…)`). In the next pass, `state.endorsement.is_some()` is true, so `giver_before` returns before the code that looks for the card (`has_outgoing_card`) and sends it. D-H1-18 wants the opposite: a stop before the card is sent must send the same card again.

*Failure case.* A's node stops between the two writes, or `conversation` answers an error once. B never gets the card, so B's node has no `take:` row. After 7 days A's node asks I by itself, and I reissues to B. A's wallet no longer has the EEP. B's node refuses the new version: with no `take:` row, `check_held_chain` ([receive.rs:150](../../../../crates/roym_obligation/src/app/receive.rs#L150)) answers `eep-terms-mismatch`, because B never held version v. So nobody can use the EEP. When B is the writer, the deal also ends `not-endorsed`, which blames A.

*Fix.* Split the two steps. When an endorsement exists, skip `endorse`, but still run the card step: if there is no outgoing card with this record id, send the envelope from `state.endorsement`. Do it also when the commitment is already final and B may have no take row. Test: the send fails once, and the next pass sends the same record id. Also let B's node take the endorsement later: a card that arrives after I's version must still end with B holding it.

*Status:* Open

#### R36 — blocker — A return beside a refused transfer stays locked for ever

*Where:* [resolve.rs:49-56](../../../../crates/roym_core/src/eep/resolve.rs#L49); the same rule is fixed as correct in [resolve/tests.rs](../../../../crates/roym_core/src/eep/resolve/tests.rs) (`a_return_beside_a_transfer_follows_its_end`).

*Problem.* `resolve` answers `NotReached` for `Refused`. D-H1-19, and the OB doc's own Deviations, say that `refused` counts as **not given**, so the returned EEP goes back to its holder (`Reinstate`). `NotReached` means "the claim is released by the failure of the deal". That is true for `failed`, because then `other-failed` also cancels the return. But a refusal does not send `other-failed`. In `transaction`, `outcome_of(NotReached)` is `None` ([eep_return.rs:211](../../../../crates/roym_transaction/src/app/eep_return.rs#L211)), so nothing is signed. And `lapse_claims` skips a confirmed claim ([drive.rs:689-705](../../../../crates/roym_obligation/src/app/drive.rs#L689)).

*Failure case.* B holds an EEP of A. They agree: B gives it back, and A passes an EEP of Carol to B. Carol's node refuses. B's return stays `promised`, then ends `ended-unconfirmed`. A signs no version. A's node keeps the claim on the version for ever. B got nothing and can never use the EEP again.

*Proof.* A temporary test applied the refusal to such a deal: the return is `Promised`, `resolve` answers `NotReached`, and a tick 400 days later gives `EndedUnconfirmed`.

*Fix.* Treat `Refused` as not claimed, so `resolve` answers `Reinstate`, as for `EndedUnconfirmed`. Change the test. Check `Cancelled` too: a commitment that `settle_waiting` cancels (`awaited-not-settled`, `transfer-not-done`) also sends no `other-failed`, so a return beside it is stuck in the same way. Reinstate there, or send the event. Add one service test that ends with B's reinstated version.

*Status:* Open

### New findings: major

#### R37 — major — A second try after a refusal never counts

*Where:* [eep/transfer.rs:53-59](../../../../crates/roym_core/src/eep/transfer.rs#L53) (`endorsement_counts`).

*Problem.* The function compares `terms.refusals` with `after_refusals`. The first list holds whole signed **envelopes**. The second holds **record ids** ([endorse.rs:62](../../../../crates/roym_obligation/src/app/transfer/endorse.rs#L62)). They are equal only when both are empty.

*Failure case.* I refused once, for example because of an open claim. A passes the same EEP again and names the refusal, as the rules want. The endorsement does not count. The commitment stays `promised`. If I refuses again, the writer ignores it. If I is silent, the deal ends `not-endorsed`, which blames A. And when A is the writer, A can still cancel after it endorsed.

*Proof.* A temporary test with a correct endorsement: with no refusal it counts, with one refusal it does not.

*Fix.* Turn each envelope into its record id before the compare. An envelope that does not parse means "does not count". Test with one and with two refusals, in another order, and with one missing.

*Status:* Open

#### R38 — major — After a restore, A signs a second endorsement

*Where:* [backup.rs:679-683](../../../../crates/roym_transaction/src/app/backup.rs#L679), [sync.rs:289-295](../../../../crates/roym_transaction/src/app/sync.rs#L289), [eep_cards.rs:55-60](../../../../crates/roym_transaction/src/app/eep_cards.rs#L55).

*Problem.* An imported endorsement or refusal card gets `verified: false`. The sync skips every message that already has a card row, so the card is never checked again. `matching_card_envelopes` skips every card with `verified: false`. So the lookup that exists for a restore never finds a restored card.

*Failure case.* A restores a backup whose `obligation` part was made before the endorsement, and whose card is in the `transaction` part. The lock is `held`. `existing` is `None`, so A's node signs a new endorsement with a new time and a new id. This breaks `OB-98`. For B, a restored endorsement card is never taken, and a restored answer card is never used.

*Fix.* Keep `verified: false` on the row, as the plan wants. In the lookup, do not trust the flag for these two card types: take the envelope from the message and check its signature there. Or let the sync file such a row again. Service test: import, then sync, and the record id of the endorsement is the same.

*Status:* Open

#### R39 — major — A refused transfer cancels A's own other duty

*Where:* [progress.rs:509-526](../../../../crates/roym_core/src/progress.rs#L509) (`waiting_event`).

*Problem.* When the giver of the waiting commitment is also the giver of the transfer, `named_transfers` is empty. The code then goes on to the `leads_to_transfer` branch and sends `AwaitedEnded`. `OB-104` and "Bundles" say that this commitment is not touched: "A still owes that other thing". The OB doc also has no `awaited-ended` for `currency` and `fulfilment` at all. The chain test (`settle_waiting_cascades_a_chain_of_three`) uses this extra rule, and no Deviation names it.

*Failure case.* A passes an EEP and then gives a lesson, with the lesson after the transfer. B paid. The issuer refuses. The lesson becomes `cancelled`, `awaited-not-settled`. B paid and A owes nothing more.

*Proof.* A temporary test with such a deal gives `Cancelled`, `awaited-not-settled` for A's own work.

*Fix.* Return `None` when the waiting commitment names a transfer of its own giver. For the chain "EEP, payment, lesson", where the payment was cancelled, the rule is useful. Keep it only for that case, and write it in the OB doc's table and in the Deviations; or remove it. Ask the owner which one.

*Status:* Open

#### R40 — major — The lock of a formed deal ends 30 days after the quote's end

*Where:* [drive/transfer.rs:101-106](../../../../crates/roym_obligation/src/app/drive/transfer.rs#L101) (`ExpireQuote`), [eep_transfer.rs:310](../../../../crates/roym_transaction/src/app/eep_transfer.rs#L310) and [:571](../../../../crates/roym_transaction/src/app/eep_transfer.rs#L571).

*Problem.* The drive of `obligation` frees every lock with no endorsement 30 days after the quote's end. It does not know that the deal was formed. Until part 2 no deal used the lock, so this did no harm. Now `giver_before` needs `LockWord::Held`. The list "Every lock has an end" in the OB doc has no such end for a formed deal.

*Failure case.* The transfer waits in `after` for work with a window in two months, or for a payment that is confirmed on day 32. On that day the lock is `freed`. A's node never endorses. B has worked or paid, gets no EEP, and the deal ends `not-endorsed`.

*Fix.* Tell `obligation` that the deal is formed, for example with the track end on the lock row, and let the drive free the lock only after that. A's node must also end the lock by its own clock when it is not the writer and gets no snapshot: today `after_one` returns when the commitment is not final. Service test with a moved clock: a payment settled on day 40, and then an endorsement.

*Status:* Open

#### R41 — major — The mark of an unfinished return is not removed when the deal ends

*Where:* [receive.rs:107](../../../../crates/roym_obligation/src/app/receive.rs#L107) writes `returning:`; [hooks.rs:544](../../../../crates/roym_transaction/src/app/hooks.rs#L544) (`release_ended`).

*Problem.* D-H1-4 says that the row ends when the deal ends with no newer version, by `obligation.transfer-unlock` with the same agreement. `transaction` calls this method only for `eep-transfer` ([hooks/lock.rs:88](../../../../crates/roym_transaction/src/app/hooks/lock.rs#L88), [eep_transfer.rs:589](../../../../crates/roym_transaction/src/app/eep_transfer.rs#L589)). For an `eep-return`, the hold belongs to the issuer, so the holder's node releases nothing.

*Failure case.* A accepts a deal in which A returns an EEP. The author declines it, or cancels it. A still holds the EEP, but every transfer is refused with `eep-in-use` until 30 days after the quote's end.

*Fix.* When a deal with an `eep-return` that this node gives ends `not-formed`, `declined` or `cancelled`, or the return ends `cancelled`, call `transfer-unlock` once. Service test: cancel, and then `transfer-check` answers good.

*Status:* Open

#### R42 — major — A sends the issuer's answer to B only after the commitment is final

*Where:* [eep_transfer.rs:571-596](../../../../crates/roym_transaction/src/app/eep_transfer.rs#L571) (`after_one`).

*Problem.* `if !final_now { return }` comes before `send_answer`. D-H1-18 has no such condition: an answer to A's own request is sent to B once.

*Failure case.* This is `OB-116`. B is the writer, and the issuer's answer to B was lost. A asks and gets the new version. On A's node the commitment is `endorsed`, because only B can move it, and B does not know the answer. So A never sends it. The commitment becomes final only at the track end, with `no-answer-seen`. Then A sends the card. The deal has a wrong end, and B waits up to 37 days for an EEP that is already in B's name.

*Fix.* Send the answer before the test for "final". Send it only when A asked by itself (`asked_at_secs` of A's own request), as the plan says; today A sends the card in every transfer. Service test with B as the writer and no answer on B's node.

*Status:* Open

#### R43 — major — In a partial transfer, half of the answer counts as the whole answer

*Where:* [receive/transfer.rs:120-131](../../../../crates/roym_obligation/src/app/receive/transfer.rs#L120) and [:211-226](../../../../crates/roym_obligation/src/app/receive/transfer.rs#L211); [eep_transfer.rs:210](../../../../crates/roym_transaction/src/app/eep_transfer.rs#L210), [:395](../../../../crates/roym_transaction/src/app/eep_transfer.rs#L395), [:671-733](../../../../crates/roym_transaction/src/app/eep_transfer.rs#L671).

*Problem.* The answer is stored as `reissued` as soon as the closing version arrives. B's part comes later. Three places read this as complete:

- The writer moves the commitment to `reissued`. The OB doc says that the writer must hold the closing version **and** B's part.
- `send_answer` sends only the closing version and writes the "sent" mark. B's part is then never sent.
- `receive_answer_cards` runs only while there is no answer. When the two cards come in two syncs, the card with B's part is never read.

*Failure case.* A gives ₹200 of a ₹300 EEP and sends the answer as two cards. The second card comes one sync later. B's deal says `reissued`, but B's wallet has no EEP.

*Fix.* Add to the answer whether it is complete: for a split, the part that names B is there. Use this in the writer's step, in `send_answer`, and in the test before `receive_answer_cards`. Service test: a sync between the two cards, on both nodes.

*Status:* Open

#### R44 — major — The Hub can never pass an EEP again after a refusal

*Where:* [form.ts:809](../../../../crates/roym_web/ui/src/quote_form/form.ts#L809) (`loadEepReturns`).

*Problem.* The form always sends `refusals: []`. A's node knows the earlier refusals and answers `quote-misses-refusal`. No screen can fill them in.

*Failure case.* The issuer had an open claim and refused once. The claim ends. A may pass the EEP again, but every quote from the Hub is refused, and A sees the raw code.

*Fix.* Give the known refusals of a version to the Hub, for example in `eep.get`, and put them into the line. Or let `quote.set` add them on A's own node. Hub test with one refusal. Fix R37 in the same step.

*Status:* Open

#### R45 — major — The agreement panel shows wrong names, wrong dates and wrong buttons

*Where:* [panel.ts:123-175](../../../../crates/roym_web/ui/src/transfer/panel.ts#L123), [agreement_panel.ts:153-183](../../../../crates/roym_web/ui/src/deals/agreement_panel.ts#L153).

*Problem.* These are all in the same few lines:

- "Passed to … on *date*" shows **today's** date (`Date.now()`), so the date changes each day.
- `other` is the wrong person when the counterparty gives the EEP: each viewer sees their own DID. When the author gives it, B sees "Passed to A". The names are raw DIDs.
- `role` is given but not used. B sees A's words, for example "You still hold this EEP" for an EEP that B never had.
- `promised` says "Waiting for the issuer". The issuer was not asked yet. A transfer that is `cancelled` with `awaited-not-settled` says the same, for ever.
- `no-answer-seen` says "You still hold this EEP". Nobody knows this: the issuer may have reissued it.
- While the transfer is open, the row has the button **I delivered** or **I received**, because `isFinal` is now false for a transfer. It calls `fulfilment.sign`, which refuses this kind.
- "Ask again" shows at once, also in `promised`, when there is nothing to ask about.

*Failure case.* Alice passes an EEP to Bob. Bob's panel says "Passed to did:key:…Alice… on" today's date.

*Fix.* Write one function from (role, state, reason) to words, with one test for each pair. Take the date from the record. Use the contact's name. Show no settle button for the three EEP kinds. Show "Ask again" only in `endorsed`, and only when an answer is late.

*Status:* Open

#### R46 — major — The wallet does not show the states of a transfer

*Where:* [wallet.ts:121-122](../../../../crates/roym_web/ui/src/screens/wallet.ts#L121), [:147-152](../../../../crates/roym_web/ui/src/screens/wallet.ts#L147).

*Problem.* The plan's section "How this is shown to an end user", `OB-99` and D-H1-22 promise "On its way to Bob", "Passed to Bob" with the day, and "You got this from Alice". The wallet has one new line: "Passed on", for every version with the cause `transferred`.

*Failure case.* Bob gets the EEP. His wallet says **"Passed on"** on an EEP that he holds. That says the opposite of the truth. Story 82 even checks for these words on Bob's page. Alice's wallet names nobody and no day, shows no refusal, and has no "Ask again".

*Fix.* Give the wallet the other person, the time and the state, and show the words of the plan for A and for B. Change story 82. Hub tests for each state.

*Status:* Open

#### R47 — major — The view of the issuer opens at one place, not at three

*Where:* [panel.ts:113-120](../../../../crates/roym_web/ui/src/transfer/panel.ts#L113) is the only new use of `viewSlot`.

*Problem.* `OB-100`, the criterion of this PR, asks for the quote card, the agreement panel and a held EEP. The last two are missing. The Deviations of the OB doc say that the agreement panel has the issuer view. That is not true. `OB-100` names `view_places.test.ts` as its proof, and part 2 changes no Hub test except the one of the text catalog.

*Failure case.* Bob holds an EEP of Carol, whom he does not know. His wallet gives him no way to look her up.

*Fix.* Add the slot at the two places, with no `foundAt`, and add the three places to the test.

*Status:* Open

#### R48 — major — Most tests of part 2 do not exist, and the owner did not decide this

*Where:* the backlog row "H1 part 2 tests deferred", and the last Deviation of the OB doc.

*Problem.* T20, T21, T22, T23, T25 and T26, and most of T24, are put off with the target "TBD". The new pass, its checks and the filing of its cards are about 1 100 lines, and they have no service test at all. This is the code that decides whether an EEP is lost. R35, R38, R40, R41, R42 and R43 would each fail one of these tests. The Hub has no new test, and R44 to R47 are the result. Parity has no deal with a transfer. Round 1 had the same finding for part 1 (R14).

*Failure case.* `OB-82`, `OB-90` to `OB-92`, `OB-99`, `OB-100`, `OB-115` and `OB-116` belong to this PR, and nothing proves their deal part. `OB-72` also wants `reissued` on **B's** node. [roym_eep_transfer_e2e.rs:220-234](../../../../crates/substrate/tests/roym_eep_transfer_e2e.rs#L220) checks only A's.

*Fix.* Write T20, T21, T22, T23 and T26 in this PR, and the check on B's node in the e2e test. If some runs of T24 and T25 must wait, ask the owner, and give the row a real target.

*Status:* Open

#### R49 — major — `transaction` is 4 200 bytes under the stop, and the documents give other numbers

*Where:* [status.md](status.md), and the size row in [deferred-backlog.md](../../deferred-backlog.md).

*Problem.* `mise run build:roym` in the main checkout gives:

| Component | This checkout | The documents | Stop |
| --- | --- | --- | --- |
| `transaction` | **4 695 800** | 4 549 252 | 4 700 000 |
| `exchange` | 4 205 987 | 4 075 284 | 4 400 000 |
| `obligation` | 2 988 844 | 2 909 122 | 3 200 000 |

The documents give sizes of another build setup, 2% to 3% smaller. `obligation` there is smaller than after part 1, although it only grew. This is the error of R13 again.

*Failure case.* The fixes of this round need more than 4 200 bytes in `transaction`. So the stop of Q1 will be passed, and the author does not expect it.

*Fix.* Write the sizes of this checkout in both documents. Ask the owner about the stop **before** the fixes start.

*Status:* Open

### New findings: minor

#### R50 — minor — A good endorsement can stop counting later

*Where:* [eep_transfer.rs:374-378](../../../../crates/roym_transaction/src/app/eep_transfer.rs#L374), [:408](../../../../crates/roym_transaction/src/app/eep_transfer.rs#L408); [eep/transfer.rs:70](../../../../crates/roym_core/src/eep/transfer.rs#L70).

*Problem.* The writer judges "too late" again in each pass, with the time of today, also when the state is already `endorsed`. The late mark is never removed.

*Failure case.* The endorsement came on day 9, and the commitment was overdue. It counted, because 28 days were left. The refusal comes when fewer than 7 days are left. Now `counts` is false, the refusal is ignored, and the deal ends `no-answer-seen`.

*Fix.* Judge lateness only in `promised`. In `endorsed`, compare only the record id with the one in `halves`. Test both times.

*Status:* Open

#### R51 — minor — Two documents say different things about a refusal with no allowed reason

*Where:* [eep_transfer.rs:409](../../../../crates/roym_transaction/src/app/eep_transfer.rs#L409), [:428-446](../../../../crates/roym_transaction/src/app/eep_transfer.rs#L428).

*Problem.* For `endorsement-ended` and `version-unknown`, AG-26 (b) says that the commitment does not end `refused`. `OB-82` says "a known reason", and the OB table "What a reader sees for each end" has a line for both as `refused`. The code follows AG-26, and no Deviation says so. The two functions also repeat `RefusalReason::as_str` and `is_allowed`.

*Failure case.* The issuer answers `version-unknown`. The deal ends `no-answer-seen`, "about nobody". The OB doc wants a line about the issuer.

*Fix.* Ask the owner, then correct one document. Parse the reason into `RefusalReason` and use its own functions.

*Status:* Open

#### R52 — minor — Cards get the mark "verified" without a check against the deal

*Where:* [transfer_cards.rs:122-156](../../../../crates/roym_transaction/src/app/sync/transfer_cards.rs#L122) (`file_refusal`), [sync/eep.rs:280-329](../../../../crates/roym_transaction/src/app/sync/eep.rs#L280) (`find_transfer_agreement`).

*Problem.* A refusal card is stored as verified when its signature fits its own `issuer_did`. Nothing ties it to a deal of this conversation. A version card is matched by id, number and prior, but not by the issuer, and it is stored as verified also when `obligation.receive` refuses it. The search takes the first agreement that matches, also when it is not formed and a later one is.

*Failure case.* B sends A a "refusal" that B signed with B's own key as issuer. A's chat shows a verified refusal card. No EEP moves, because `obligation` checks the chain.

*Fix.* Find the deal for a refusal too, compare the issuer with the terms, and prefer a formed agreement. Otherwise refuse the card. Test both.

*Status:* Open

#### R53 — minor — Each sync checks old quotes again

*Where:* [checks.rs:141-165](../../../../crates/roym_transaction/src/app/eep_transfer/checks.rs#L141), called at [sync.rs:177](../../../../crates/roym_transaction/src/app/sync.rs#L177).

*Problem.* For each received quote with no stored checks or with a result that is not `good`, every sync reads and checks the whole signed quote. This includes quotes that are expired or already used, and quotes with no transfer at all. It never stops, because a quote with no transfer stores nothing.

*Failure case.* A chat with 200 old quotes costs 200 signature checks in each drive, under a 5-second limit for the call.

*Fix.* Skip quotes that are expired or have an agreement, and quotes with no `eep-transfer` line. Re-check only `not-checked` in the background, and the coded refusals only on **Check again**.

*Status:* Open

#### R54 — minor — The quote card shows raw codes, and two warnings do not work

*Where:* [messages.ts:1078-1110](../../../../crates/roym_web/ui/src/screens/messages.ts#L1078), [panel.ts:17-34](../../../../crates/roym_web/ui/src/transfer/panel.ts#L17).

*Problem.*

- `messages.ts` shows the code itself (`refused.result`). `reasonWord` has no words for `quote-misses-refusal`, `eep-terms-mismatch`, `eep-in-use`, `eep-being-passed`, `ask-issuer-first`, `version-superseded` and `eep-not-held`. T23 wants words for every code in both languages.
- The warning `issuer-not-contact` has words, but no code ever makes it. The experience spec ([line 1013](../../../roym-integrated-experience-spec.md)) says that the card shows it.
- When the stored quote has no check row, `transferChecks` is empty and **Accept** is on. D-H1-21 wants it on only when every result is `good`. The node checks again at accept, so nothing wrong is signed.
- With `not-checked` there are two **Check again** buttons. The one in the panel does not refresh the card, because `quote.ts` passes no `onRefresh`.
- The two new card templates show raw DIDs and the raw reason.

*Fix.* One word list for all codes, used by every place. Count the transfer lines and compare them with the results. Keep one button. Hub tests.

*Status:* Open

#### R55 — minor — The quote form and "Give to someone" are confusing

*Where:* [form.ts:210-219](../../../../crates/roym_web/ui/src/quote_form/form.ts#L210), [panel.ts:177-225](../../../../crates/roym_web/ui/src/transfer/panel.ts#L177), [rows.ts:144-146](../../../../crates/roym_web/ui/src/quote_form/rows.ts#L144), [:326-329](../../../../crates/roym_web/ui/src/quote_form/rows.ts#L326).

*Problem.*

- "You give first. They pay after they hold it." shows in **every** quote form, also for a haircut with no EEP.
- "Give to someone" asks for a person's DID. It has a field for a part amount that does nothing (`void item`). The backlog row says "does not yet carry", but the person sees a field and types into it.
- The value is filled only when the kind changes. When the person picks another EEP of the list, the old value stays.
- The error text of a transfer line is the one for a return. The comment of `buildEepReturnSection` now stands above the transfer function.

*Fix.* Show the hint only when a line is a transfer. Choose the person from the contacts, and remove the amount field until it works. Fill the value when the EEP changes.

*Status:* Open

#### R56 — minor — Documents say things that are not true

*Where and what:*

- `transfer-not-done` is named as an end of an `eep-transfer` in [system-architecture.md:1206](../../../system-architecture.md), [TERMINOLOGY.md:343](../../../TERMINOLOGY.md), [developer-guide.md:2004](../../../developer-guide.md) and the AG doc (lines 677 and 1614). It is an end of the **other party's** payment or work. A transfer never has it.
- The developer guide calls `not-endorsed` and `no-answer-seen` "cancellation refusals". They are reasons of `ended-unconfirmed`. It also names `eep_transfer.rs` of `transaction` as a place of tests. It has none.
- The OB doc's Deviations say that `run_before` sends the issuer's answer. `run_after` does it.
- The OB doc's Deviations say that `refused` gives the returned EEP back. The code does not (R36).

*Fix.* Correct each line in the same commit as the code.

*Status:* Open

#### R57 — minor — Code rules

*Where:* mainly [eep_transfer.rs](../../../../crates/roym_transaction/src/app/eep_transfer.rs), [transfer_cards.rs](../../../../crates/roym_transaction/src/app/sync/transfer_cards.rs), [sync/eep.rs](../../../../crates/roym_transaction/src/app/sync/eep.rs), [outcome_ops/evidence.rs](../../../../crates/roym_transaction/src/app/outcome_ops/evidence.rs) and [progress.rs](../../../../crates/roym_core/src/progress.rs).

*Problem.*

- Unused values are kept and hidden: `let _ = now`, `let _ = owner`, `let _ = record_id`, `let _ = (envelope, now)`, `let _ = (&found.agr, &found.commitment)`, and the parameters `_agreed_at_secs` and `_conversation`.
- Long paths are written in the code, for example `syneroym_roym_core::transaction::PairState::Complete`. AGENTS.md wants `use`. `checks.rs` has a `use` inside a function.
- 7 days, 30 days and 24 hours are written as numbers, although constants exist (`LATE_REQUEST_WAIT_SECS`, `ENDORSEMENT_GRACE_SECS`).
- `mod checks;` stands at the end of `eep_transfer.rs`.
- Most results of the pass are dropped with `let _ =` and no log line. R35 was hidden by this.

*Fix.* Remove the unused values, add the imports, use the constants, and log each error that the pass does not return.

*Status:* Open

#### R58 — minor — The table test does not test the table

*Where:* [transition/tests/transfer.rs:72-79](../../../../crates/roym_core/src/deal/transition/tests/transfer.rs#L72).

*Problem.* `eep_transfer_table_covers_every_state_and_event` loops over every state and event and drops each result (`let _ = …`). It proves only that there is no panic. The name and `OB-82` say more. No step out of a final state is checked.

*Failure case.* A change that lets `refused` go back to `reissued` passes all tests.

*Fix.* Write the expected step for each pair, as the older tests of the other kinds do, and compare.

*Status:* Open

### For the owner

Three answers are needed before the fixes: the size stop of `transaction` (R49), the meaning of a refusal with no allowed reason (R51), and the extra rule for a chain after a cancelled payment (R39).
