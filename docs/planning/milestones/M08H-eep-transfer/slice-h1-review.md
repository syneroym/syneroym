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
