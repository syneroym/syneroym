# M08H slice H1 — review

*Reader: the developer who fixes the H1 implementation plan, the developers who build H1, and the project owner. This file holds the review findings for slice H1. Plan review findings are P1, P2, …. Code review findings will be R1, R2, ….*

## Plan review round 1 — Claude Sonnet 5.6 (Claude Code), 2027-01-01

Plan reviewed: [slice-h1-implementation-plan.md](slice-h1-implementation-plan.md), written by Claude Opus 5.6, at `a1adcd63`. The code was read at the same commit.

**Change docs.** [task.md](task.md) names five docs for H1: [roym-obligations](../../changes/roym-obligations/change.md) (**OB doc**), [roym-value-exchange](../../changes/roym-value-exchange/change.md) (**VX doc**), [roym-agreements](../../changes/roym-agreements/change.md) (**AG doc**), [roym-reputation](../../changes/roym-reputation/change.md) (**RP doc**) and [service-mailbox](../../changes/service-mailbox/change.md) (**MB doc**). The review prompt named four. The MB doc is the fifth. Its design part was read. H1 changes no rule in it.

**Words used here.** *A* gives the EEP, *B* gets it, *I* is the issuer. *Writer:* the party that signs the progress snapshots of a deal (the author of the quote). *Pass:* the code of `transaction` that runs at each sync of a conversation. *Receiver fence:* the memory of a node of the call keys that it has already run. A second call with the same key is answered from that memory. The method does not run again ([ADR-0023](../../../decisions/0023-durable-async-primitives.md), section 4).

**Summary:** 1 blocker (P1), 2 major (P2, P3), 5 minor (P4 to P8). All 8 fixed in `35dd1479` (0 open).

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

*Status:* Fixed (35dd1479)

### P2 — major — I "sends the answer again" under the same key, so nothing arrives

**Where:** D-H1-8 "Sending again", D-H1-10. The key is `<request record id>:<chunk>` ([wire.rs:56](../../../../crates/roym_obligation/src/app/wire.rs#L56)). [drive/outbox.rs:180](../../../../crates/roym_obligation/src/app/drive/outbox.rs#L180), [call_dedup.rs:119](../../../../crates/router/src/call_dedup.rs#L119).

**Problem:** The plan numbers the keys of B's calls, but gives no key rule for I's answers. B's calls 2 to 5 carry the same request record. An answer built with `deliver_chunks` then has the same key as the first answer. Three things follow:

1. The `out:` row of that key may still exist. The plan stores by `create`, which refuses it.
2. For at least one day after the first send, I has a `sent:` row for the key. The drive sees it and finishes with no send.
3. Later the queue sends it. But A's or B's receiver fence has run this key already. It answers from memory, and `obligation.deliver` does not run. A stored error is repeated too.

**Failure case:** I's answer reaches B's node. B refuses it, or B later restores an older backup on the same node. B's node calls again. I decides `SendAgain`. B never runs the delivery. Only "Ask again" (a new record, so a new key) helps. A test with a fake queue passes. This breaks the OB doc ("The same request again: the same answer is sent again") and part of `OB-84`.

**Fix:** Give each send its own key: `<request record id>:<send number>:<chunk>`. Keep the send number in the `answer:` row, and raise it in the same write that makes the new `out:` rows. Use this for `SendAgain` and for stored refusals. Say that the existing `deliver_chunks` gets the send number as an input. Add one test with the real queue and the real receiver fence: B runs the first answer and refuses it, B calls again, B gets the EEP.

*Status:* Fixed (35dd1479)

### P3 — major — B can publish "not received" against an A who did nothing wrong

**Where:** section 4, the B2 row "`reputation/not_received.rs` … no evidence about a transfer yet"; section 9, "RP: no text changes". [not_received.rs:115](../../../../crates/roym_core/src/reputation/not_received.rs#L115).

**Problem:** By the code, evidence about a deal with a transfer is accepted in H1. Only the transfer's EEP records are refused. `state_allows` looks at the state only, not at the kind or the reason:

- `ended-unconfirmed` is allowed for every kind, also with the reason `no-answer-seen`. A endorsed, and I did not answer. The OB doc says that this end counts against **nobody**.
- `cancelled` is allowed for a publisher that is not the writer. This covers a transfer `awaited-not-settled` (B did not pay) and, with Q3, B's payment `transfer-not-done` (I refused).
- The three new states `endorsed`, `reissued` and `refused` need an arm. The compiler asks for it. The plan does not say what it is.

`OB-122` is about the reputation view and is built in H3. It does not stop the record from being published in H1.

**Failure case:** I is off for 37 days. The transfer ends "no answer was seen". B publishes "I did not receive" against A. The exchange accepts it, and readers see it on A.

**Fix:** In `check_not_received`, allow an `eep-transfer` commitment only when it is `ended-unconfirmed` with `not-endorsed` (the case that the OB doc allows), or `promised` under the rule of today. Refuse `endorsed`, `reissued`, `refused`, `cancelled` and `no-answer-seen`. Refuse every commitment that ended `transfer-not-done`. Hide the "not received" box for these in the Hub. Add unit tests. Change `RP-12` in the RP doc, and change section 9 to say so.

*Status:* Fixed (35dd1479)

### P4 — minor — Three parts of the holdings recovery are not in the steps

**Where:** D-H1-14, A8. [holdings.rs:132](../../../../crates/roym_obligation/src/app/holdings.rs#L132), [decline.rs:20](../../../../crates/roym_obligation/src/app/receive/decline.rs#L20).

**Problem:**

1. I answers `eep-unknown` when the requester has no **live latest** version. The OB doc says: only when I knows no version of the requester at all. The plan does not name this change.
2. A's node takes a decline only for a demand or a split request. The OB doc adds the holdings request. The plan does not name `receive/decline.rs`.
3. One request names at most 64 versions, and I answers one an hour. `import` queues one request for each issuer. No rule sends the next one.

**Failure case:** A passed its only EEP of I, then restores an old backup. I answers `eep-unknown`. A gets no v+1 and stays at `ask-issuer-first`.

**Fix:** Add the three changes to A8. For the third: while a version stored before the backup has no `asked:` row, the drive sends a request for the next 64 of them, at most one an hour for each issuer. Add "A passed its only EEP" and "65 live versions" to T13.

*Status:* Fixed (35dd1479)

### P5 — minor — "A call has ended" can use all five calls in a few minutes

**Where:** D-H1-10. [drive.rs:576](../../../../crates/roym_obligation/src/app/drive.rs#L576).

**Problem:** The plan makes the next call "when a call has ended and no answer is there". `delivered` is a final state. With I online, call 1 is `delivered` at once, and the signed answer comes only after I's drive has run.

**Failure case:** I's drive is slow or fails for some minutes. B's node makes calls 2 to 5. Later, no automatic call is left.

**Fix:** Say which ends count. Make the next call when the last one ended **without** reaching I (`call-failed`, `given-up`, `undeliverable`). After `delivered`, wait (for example 7 days, as A's own request does). Add one test.

*Status:* Fixed (35dd1479)

### P6 — minor — A pending reissue looks like a redemption on I's node

**Where:** D-H1-7, D-H1-8. [views.rs:122](../../../../crates/roym_obligation/src/app/views.rs#L122), [wire_request.rs:297](../../../../crates/roym_obligation/src/app/wire_request.rs#L297).

**Problem:** A reissue takes a claim round. The ledger counts every claim round with no `free:` row as a redemption, whatever its purpose. So I's wallet shows "In a redemption" until v+1 is signed. A demand or a split request that arrives in this time is declined with `eep-claimed`. The plan adds `ClaimPurpose` but no reader uses it for these two.

**Failure case:** I's owner opens the wallet while a reissue waits and reads that the EEP is being redeemed. It is not.

**Fix:** These two readers look at `purpose`. For `Transfer`, the wallet says that the EEP is being passed, and the demand or split request gets `retry-later`.

*Status:* Fixed (35dd1479)

### P7 — minor — Two state lists that the compiler does not check

**Where:** section 5, B2. [transition.rs:68](../../../../crates/roym_core/src/deal/transition.rs#L68) (`is_final`), [eventlog.rs:338](../../../../crates/roym_core/src/eventlog.rs#L338) (`failure_event`).

**Problem:** B2 lists places that the compiler does not find. Two are missing. `is_final` uses `matches!`, so `reissued` and `refused` must be added by hand. `failure_event` ends with `_ => None`. The full `match` above it makes the developer choose a group for the new states, but the plan does not say what the deal's event log records for a reissued or a refused transfer.

**Failure case:** `refused` is put beside `failed`. `failure_event` answers `None`, and the log says nothing about the refusal.

**Fix:** Add both functions to the B2 table. State the log event for `reissued` and for `refused`. Add the two states to T17 and one log test.

*Status:* Fixed (35dd1479)

### P8 — minor — After a restore, the two new cards read "not verified"

**Where:** B4 and B6. [backup.rs:676](../../../../crates/roym_transaction/src/app/backup.rs#L676).

**Problem:** A stored card row does not keep the envelope. At import, a card is checked against a history store of its kind. A type with no history becomes `verified: false` with "referenced record history not present in import". `transaction` keeps no endorsement and no refusal (D-H1-15), so the two new types have no history.

**Failure case:** A restores. Every transfer card in the chat shows as not verified.

**Fix:** Name the rule for the two types in B6: treat them like contact cards and shown cards (a reason of their own), or keep a history store for them. Add one backup test.

*Status:* Fixed (35dd1479)
