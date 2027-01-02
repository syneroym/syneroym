# Roym obligations — review

*Reader: the author of the obligations change document, the fix session, and the project owner.*

Document: [change.md](change.md).
Rules for this file: [session-strategy.md](../../session-strategy.md), section
"The review file". Finding ids are P1, P2, … and are never renumbered.

## Doc review round 1 — Claude Sonnet 5.5 (Claude Code), 2026-11-26

Checked against the code at `04d879b7` on
`claude/m08e-obligations-doc-review-f00454` (the draft's branch tip). The commit
changes only docs, so the code is the same as `main` at `933fb399`. Library
facts come from the cached crate source in `~/.cargo/registry`. "change.md:N"
is a line of the draft. The draft was written by Claude Opus 5.5, so this is a
review by a different model.

**Summary:** 2 blockers, 11 major, 11 minor.

**Open-question verdicts (details in P21).** Questions 2, 4 to 15 look right.
Question 1 gives a reason that is not true, and its limits clash with the
quote rules (P5). Question 3 is the owner's call, but its reason misreads the
overview and it leaves the holder no way to contest (P21).

**The M08H split (details in P20).** The EEP record leaves room for
endorsement, reissue, refusal, bundles and swaps. Two small changes now avoid
a second format change later. The one-line edit of
[M08E task.md](../../milestones/M08E-eeps/task.md) is correct and minimal.

What was checked and found correct:

- **Coverage of the overview.** Every VX criterion that M08E owns maps to an
  OB row: VX-13 (OB-12), VX-14 (OB-13), VX-15 (OB-17), VX-16 (OB-18, OB-19),
  VX-17 (OB-20, OB-21), VX-18 (OB-25), VX-19 (OB-26), VX-20 (OB-24), VX-21
  (OB-10), VX-22 (OB-1 to OB-3, OB-28), VX-23 (OB-29), VX-24 (OB-30), VX-49
  (OB-5, OB-6), VX-50 (OB-7), and VX-45 and VX-46 for EEP events (OB-34,
  OB-35). Each item under "Notes for the module documents → Obligations" is
  covered or moved to M08H on purpose: unique insert, `allow_expired`, new
  record and card types, the proof that a `stored` receipt covers a demand,
  and partial transfer (see P20, P22).
- **The "Facts checked in the code" table.** These match the code:
  - `VerifyOptions::new` uses `EmptyRevocations`, and no Roym caller passes a
    revocation source. `with_revocations` is called only in tests
    ([verify.rs:101](../../../../crates/signed_record/src/verify.rs#L101)).
    Callers such as `transaction.rs:410`, `payment.rs:231`, `verdict.rs:81`
    use `VerifyOptions::new`.
  - A revoked key fails every record with no time
    ([verify.rs:216-223](../../../../crates/signed_record/src/verify.rs#L216)).
  - The verifier checks `issued_at_secs` against the certificate's own window
    ([verify.rs:204](../../../../crates/signed_record/src/verify.rs#L204)).
    `verify_chain_at` uses the current time only to refuse a certificate
    issued in the future
    ([delegation.rs:230-234](../../../../crates/identity/src/delegation.rs#L230)).
    So OB-10 (VX-21) already holds today.
  - `MasterAnchorPayload.revoked_keys` is `Vec<String>`
    ([master_anchor.rs:27](../../../../crates/core/src/dht_registry/master_anchor.rs#L27)).
  - No WIT interface reads a master anchor. `anchor-did` in
    `authorizer.wit:24` is a caller field, not a read function.
  - `Receipt::Stored` holds only `at_secs`
    ([receipt.rs:117](../../../../crates/mailbox_format/src/receipt.rs#L117)).
    `delivered` and sender-fault `rejected` receipts are signed by the
    receiver (`is_sender_fault`, `receipt.rs:91`).
  - The mailbox stores only sealed bytes
    ([store/deposit.rs:57-79](../../../../crates/mailbox/src/store/deposit.rs#L57)).
    The message hash is made from the plaintext statement
    ([message.rs:270](../../../../crates/mailbox_format/src/message.rs#L270)).
  - `hpke` 0.15.1 has `single_shot_seal_with_rng`
    (`hpke-0.15.1/src/single_shot.rs:138`). It takes `&mut impl CryptoRng`
    from `rand_core` 0.10. See P24 for a point the draft leaves out.
  - `OPEN_MAX_TTL_SECS` is 7 days and `DEDICATED_MAX_TTL_SECS` is 30 days
    ([lib.rs:41-45](../../../../crates/mailbox_format/src/lib.rs#L41)).
    `MAX_SEALED_BYTES` is 64 KiB.
  - Eligibility is per `<interface>#<method>` (`HostedMailbox::accepts`,
    [mailbox.rs:92](../../../../crates/core/src/mailbox.rs#L92)). Every Roym
    service exports one `invoke`
    ([world.wit:4](../../../../crates/roym_transaction/wit/world.wit#L4)).
  - A verified caller's DID names the calling service, not a person
    ([admit.rs:32-36](../../../../crates/roym_core/src/admit.rs#L32)). The
    only wire table today is `directory`'s `WIRE_REACHABLE`
    ([api.rs:35](../../../../crates/roym_directory/src/api.rs#L35)).
  - `CARD_TYPES` has ten entries
    ([card.rs:11-22](../../../../crates/roym_core/src/card.rs#L11)).
  - `Commitment.eep` exists and any value but `null` is refused
    ([deal.rs:174](../../../../crates/roym_core/src/deal.rs#L174),
    [:361](../../../../crates/roym_core/src/deal.rs#L361)). `Answers` has
    only `Enquiry` and `Want`
    ([deal.rs:196](../../../../crates/roym_core/src/deal.rs#L196)).
  - `create` is all rows or none, and `MAX_BATCH_SIZE` is 200
    ([sqlite.rs:25](../../../../crates/data_db/src/sqlite.rs#L25)).
  - Seat rows are never deleted, and each state change is a new row
    ([rows.rs:1-5](../../../../crates/roym_scheduling/src/app/reservation/rows.rs#L1)).
    See P4 for what the draft did not copy from it.
  - The `bundle-manifest` is signed by the person
    ([backup.rs:79](../../../../crates/roym_core/src/backup.rs#L79)).
  - `transaction` depends on `conversation`, `scheduling` and `catalog`, and
    wakes every 30 seconds
    ([roym.toml](../../../../crates/roym_core/app/roym.toml)). `catalog`
    depends only on `profile`, so the new edge `obligation → catalog` makes no
    cycle.
- **Reuse of the agreements model.** The draft does not redefine the
  commitment model, the single writer, selective disclosure or the event log.
  It adds three things the agreements document allows or leaves open: the EEP
  kinds' transition tables, a receiver-owned hold, and `Answers.demand`. The
  separate `obligation` log follows the agreements decision. Each of these is
  in `## Deviations`.
- **The `stored` receipt idea.** Re-sealing the kept plaintext with a kept
  seed does bind the stored bytes to one plaintext. A holder cannot make a
  different message produce the same sealed hash, and cannot frame an issuer
  with random bytes. P1 shows what the check still lets through.
- **The seed.** The seed opens one message only. It does not reveal the
  mailbox secret key. The ephemeral key alone gives the message key.

## Findings

### P1 — blocker — A holder can build a valid deposit proof for a message the issuer will never accept

**Where:** change.md:511-524 (the check, steps 1 to 6, and "A holder cannot use
the proof to frame an issuer").

**Problem:** The draft says the proof cannot frame an issuer, because step 3
rebuilds the exact bytes. That stops random bytes. It does not stop a message
that is well formed but that the issuer's router must refuse. Step 4 only runs
`check_signature`. That function checks that the key named in the sender's
certificate signed the message. Its own comment says this is "not yet 'the
master allowed it': that is `check_sender`"
([message.rs:398-401](../../../../crates/mailbox_format/src/message.rs#L398)).
`check_sender` is the part that checks:

- the sender's certificate against its master, at `sent_at_secs`
  ([message.rs:440-452](../../../../crates/mailbox_format/src/message.rs#L440)):
  a failure is `BadCertificate`;
- `sent_at_secs` against the receiver's clock, with the TTL and the skew
  ([:455-472](../../../../crates/mailbox_format/src/message.rs#L455)): a
  failure is `TooOld` or `FromFuture`.

The mailbox cannot read the inner message. It checks only the depositor's own
identity (service mailbox change, `D-C4-20`). So a holder's node can seal an
inner message that has a made-up certificate, or a `sent_at_secs` seven days in
the past. The mailbox stores it and signs `stored`. The proof passes steps 1 to
6. The issuer's router then refuses it as `BadCertificate` or `TooOld`. Neither
is a sender fault, so the receiver signs nothing
([receipt.rs:35-40](../../../../crates/mailbox_format/src/receipt.rs#L35),
`is_sender_fault`). The issuer never sees the demand. The holder shows the
issuer a "weaker negative" record (the table at change.md:534-539, third row)
for a demand the issuer could never have collected. This is the framing the
draft says is impossible. It breaks the main claim of OB-6 and VX-49.

**Fix:** Make step 4 run the whole open check, not only the signature:

1. Export a pure `verify_message(plaintext, destination, deposit_id,
   stored_at_secs)` from `mailbox_format`. It runs `check_signature` and
   `check_sender` with `stored_at_secs` as "now" and the mailbox's TTL limit.
2. Add to the proof's "what it shows" that the sender's instance key may have
   been revoked, which no proof can show.
3. Add a test row to OB-6: one proof per refusal reason (`BadCertificate`,
   `TooOld`, `FromFuture`, wrong interface) that must not verify.

**Status:** Fixed (f72b2a8e). Agreed. Step 4 runs the whole open check through a new pure `verify_message(plaintext, destination, deposit_id, at_secs)` in `mailbox_format` (`check_signature` and `check_sender`, with the stored time as "now"). The text names `BadCertificate`, `TooOld` and `FromFuture` as cases it refuses, says a later revocation of the sender instance cannot be shown and is checked against the anchor at verify time, and OB-6 has one test per refusal reason. Step 6 also refuses a demand signed more than 24 hours before the stored time, so a back-dated demand cannot shorten the issuer's notice.

### P2 — blocker — The claim safety net can release the claim of an agreement that has formed

**Where:** change.md:405 (safety net), 398 (`claim-confirm`), 389
(counterparty claims in `agreement.accept`), 630 (claim table).

**Problem:** The safety net says: `obligation.drive` releases an unconfirmed
claim once the quote's expiry has passed. Look at the case where the issuer is
the counterparty (the holder wrote the quote):

1. The issuer's `agreement.accept` takes the claim and signs its half.
2. The holder's node is the writer. It files the half just before the quote
   expires and countersigns.
3. The countersigned half reaches the issuer's node after the expiry. A phone
   can be offline for hours. No clock skew is needed.
4. By then the issuer's drive released the claim, because the issuer confirms
   only "when it files the countersigned half" (agreements document, "Reserve,
   confirm and release", item 3).

Now the agreement is formed and the holder has returned version v. The claim row
is free. A second agreement can claim v. The "returned version cannot be spent
elsewhere" rule (VX-17, OB-20) fails. `claim-confirm` is also not defined for a
freed round: change.md:398 says it "never fails for a claim that exists", and
the round exists but is free. `obligation.resolve-return` "checks that the claim
round of `key:` holds" (change.md:632), so it fails too. The commitment can then
only reach `ended-unconfirmed`.

The writer-is-issuer case is safe. There the claim is confirmed before the
countersign.

The scheduling extension avoids this. A reservation there has its own expiry
(15 minutes), and a confirm after it gives `reservation-lost` and a
`commitment-failure`. The draft says a claim "never lapses on a timer"
(change.md:398) and then adds a timer.

**Fix:** Pick one rule and state it with a test:

- The expiry of the quote is the deadline for the writer's decision, not for
  the issuer to see the result. So release an unconfirmed claim only when
  `transaction` says the deal ended (it already runs `claim-release` for
  `expired`, `not-formed`, `declined` and `cancelled`), or after the quote's
  expiry plus the card retry time (30 days, as for conversation cards). Keep
  the drive's timer only as that last resort.
- Define `claim-confirm` on a freed round. If no other claim took the version,
  take a new round. If another claim did, answer `eep-claimed` so
  `transaction` can send a `commitment-failure` for the `eep-return` (the
  agreements document limits `commitment-failure` to extension hooks; add the
  EEP kinds there, as a deviation).
- Add a service test with a controllable clock: accept, advance past the quote
  expiry, file the countersign, confirm.

**Status:** Fixed (f72b2a8e). Agreed, as proposed. Nothing releases an unconfirmed claim at the quote's expiry. `transaction` releases it when the deal ends, and the drive only 30 days after the quote's expiry (the conversation card retry time). `claim-confirm` on a freed round takes a new round when the version is free, else answers `eep-claimed`, and the issuer signs a `commitment-failure` for the `eep-return`, signed by the receiver (new deviation). `eep-return` gains the `failed` end. New OB-39.

### P3 — major — The send path cannot do what the write order and the demand states need

**Where:** change.md:623 (`sent:` rows), 636, 495-496 (how the proof reaches
the guest), 668-688 (demand states `deposited`, `delivered`, `undeliverable`),
785.

**Problem:** The service mailbox change says a synchronous call never deposits
(line 242: "eligibility is the kind of call: a proxy-outbox row … A synchronous
`call` never deposits"). So every demand, acknowledgement, split request and
`deliver` must use `proxy.enqueue`. The WIT says the guest "never sees the
result … success here means 'accepted for delivery', not 'delivered'"
([proxy.wit:124-129](../../../../crates/wit_interfaces/wit/proxy/proxy.wit#L124)).
The router keeps only `DepositContext { mailbox, sent }` and no sealed bytes
([mailbox.rs:45-48](../../../../crates/router/src/proxy/mailbox.rs#L45)). Its
poll returns only an enum (`Waiting`, `Delivered`, `Rejected`, `Retry`;
[poll.rs:57-60](../../../../crates/router/src/proxy/mailbox/poll.rs#L57)). The
draft depends on four things that this path does not give:

1. **`sent:` rows.** "`obligation.drive` … creates `sent:` after the receiver
   answered or the mailbox stored it" (change.md:623). With `enqueue`, drive
   never learns either. If drive calls `enqueue` and creates `sent:` at once,
   the outbox is the retry queue and `out:` rows are redundant. If it does
   not, nothing ever creates `sent:`.
2. **The demand states.** `deposited`, `delivered` and `undeliverable` come
   from receipts. The guest sees none.
3. **The proof.** The seed, the plaintext, the `stored` receipt and the
   `delivered` receipt must be saved by the router and given to the guest. The
   draft leaves this to the E2 plan as "unverified". It is the main work of
   E2, not a detail.
4. **A retry makes a new seal.** `seal` "makes a new deposit id" on each call
   ([message.rs:275-277](../../../../crates/mailbox_format/src/message.rs#L275)).
   The proof for the first, lost deposit is gone, and the second has a later
   `at_secs`.

**Fix:** Add a short "Send path" section that says:

- Every obligation call uses `enqueue`, with the idempotency key of
  change.md:786.
- A new host feature, for example `proxy.deposit-result(idempotency-key)`,
  returns the state and the proof (seed, plaintext, receipts) for one queued
  call. The guest reads it from `obligation.drive`. Drop `out:`/`sent:` rows if
  `enqueue` is the queue, or keep them and say who owns retries.
- Which receipt rows are kept in the router's backup or not, and what a restore
  loses.
- Move the demand-state rows that depend on this out of OB-23 until the
  feature exists, or make E2 deliver it first.

**Status:** Fixed (f72b2a8e), with a change to the proposal: the `out:`/`sent:` rows stay, but only to cover the gap between storing a record and handing it to `enqueue`; `sent:` is written when `enqueue` accepts, and the proxy outbox owns retries. New section "The send path": every call is `proxy.enqueue`; E2 adds the "deposit first" option and a deposit status read that returns the state and one proof per deposit (a retry is a new seal); `obligation.drive` copies each proof into its own data, so it rides in `obligation`'s backup, and what a substrate-only restore loses is stated. OB-23 stays, and says its receipt states are built when the read exists, instead of moving them out. New OB-51.

### P4 — major — The claim key has no generation, so a claim after a release is undefined

**Where:** change.md:615 (`key:<agreement>:<commitment_id>`), 397 ("Idempotent on
that key"), 631 (release only "when the round is the one `key:` names").

**Problem:** The draft says its claim rounds copy the scheduling extension. The
scheduling extension also has a `Key` row with a `generation` that points at the
newest reservation of one (agreement, commitment)
([rows.rs:51-58](../../../../crates/roym_scheduling/src/app/reservation/rows.rs#L51),
[reservation.rs:93-116](../../../../crates/roym_scheduling/src/app/reservation.rs#L93)).
The reason: after a release, the same pair can be reserved again. The draft's
`key:` row has no generation. Take the flow where `agreement.accept` claims
EEP A, then another reserve fails, so it releases A and returns
`reserve-failed`. The person retries the same accept (same version, so same
agreement id). `claim` finds `key:` and, being "idempotent on that key",
answers success for a round that is free. The version is not locked, but the
caller thinks it is. The same happens in the writer's recovery
(change.md:630, "reruns the decision") after a release.

**Fix:** Give `key:` a generation, as the scheduling extension does, or say
that `claim` reads the round's `free:` row and takes a new round when it is
free. State what `claim` answers for a freed round that another agreement has
since taken (`eep-claimed`). Add both cases to OB-20.

**Status:** Fixed (f72b2a8e). Agreed. `key:` rows carry a generation, as the scheduling extension's `Key` rows do. A repeat answers success only while the newest generation's round holds; a claim after a release takes a new round, or answers `eep-claimed` if another agreement took the version. Both cases added to OB-20.

### P5 — major — Version 1's expiry can be too short, or already past, when the agreement forms

**Where:** change.md:256 (field rule), 291 (validator), 312 (what "matches"
means).

**Problem:** Two rules use two different start times.

- The validator (change.md:291) checks `expires_at_secs` against the **quote's**
  `issued_at_secs`: from 7 days to 5 years.
- The field rule (change.md:256) checks it against **version 1's**
  `issued_at_secs`, which is the time the agreement forms.

A quote lives 300 seconds to 90 days
([transaction.rs:79-80](../../../../crates/roym_core/src/transaction.rs#L79);
confirmed by the agreements review). Take a quote signed on day 0 with an EEP
expiry on day 8. The agreement forms on day 30. Version 1 would be signed with
an expiry that is already past, and the "matches" rule (change.md:312) forces
it, because the version's expiry must equal the commitment's. The issuer's
version 1 would break its own field rule. The holder gets an EEP that was born
expired. VX-14 and OB-11 do not cover this.

**Fix:** Pick one:

- Store a duration (`expires_in_secs`, from 7 days to 5 years) in
  `EepIssueTerms`, and let version 1 compute `expires_at_secs` from its own
  `issued_at_secs`. Then the "matches" rule compares the duration.
- Or keep the absolute time and make the writer refuse formation when the time
  left at formation is below 7 days, with a reason code (for example
  `eep-expiry-too-near`) in the agreements reason table.

Add a service test with a controllable clock for both.

**Status:** Fixed (f72b2a8e). Took the first option: `EepIssueTerms` holds a life (`expires_in_secs`, 7 days to 5 years), and version 1 computes `expires_at_secs` from its own signing time. The "matches" rule compares the life. OB-14 and the new OB-37 test it.

### P6 — major — `eep-return` ends `ended-unconfirmed` in the same sync that should close or reinstate it

**Where:** change.md:331 (track end), 322-327 (table), 330 ("A close that
arrives after the commitment ended `ended-unconfirmed` … Only the commitment's
state stays"), 409-417.

**Problem:** The `eep-return` track end is "the latest track end of the other
commitments the issuer gives" (change.md:331). The issuer resolves the return
when those commitments are final, and they become final by `tick` at their
track end. So at that moment `eep-return` ticks to `ended-unconfirmed` too. The
version (close or reinstatement) comes later, as a card. It arrives when the
commitment is already final, and "no change" applies. So on the unconfirmed
paths (rows 3 and 4 of the resolve table) the `eep-return` commitment will
nearly always read `ended-unconfirmed`, never `closed` or `reinstated`. The EEP
is correct (closed or live), but the commitment evidence is wrong and the
`reinstated` end is almost unreachable. M08G would read a holder's `eep-return`
as unconfirmed when the issuer in fact closed it.

**Fix:** Do not tick an `eep-return` that has a claim until the resolution is
done. For example: its track end is the latest other track end plus a fixed
resolution window (for example 7 days), and a `tick` only moves it if the
issuer's snapshot shows no version. Add an OB row (or extend OB-21) that checks
the commitment's state after each row of the resolve table, not only the EEP.

**Status:** Fixed (f72b2a8e). Agreed. The `eep-return` track end is the latest track end of the issuer's other commitments plus a 7-day resolution window, and its `tick` moves it only when no matching version is held. OB-21 now checks the commitment's state, not only the EEP.

### P7 — major — Closing a pure set-off at once races with `agreement.cancel`

**Where:** change.md:413 (row 1: "close at once"), 436, 403, and the agreements
document's `cancel` event ("allowed only when every commitment … is
`promised` or `payment-requested`").

**Problem:** When the issuer gives nothing else (row 1), its node closes the
returned EEP at the first snapshot (`agreed`, seq 1). The holder's
`eep-return` stays `promised` until the closing card reaches the writer. Until
then `agreement.cancel` is allowed, because every commitment is still
`promised`. Take a deal where the holder A is the writer and returns B's EEP,
and the issuer B is the counterparty and gives nothing else. B's node files
seq 1 and closes the EEP at once. A cancels before B's card arrives. A's
snapshot says `cancelled`. B's EEP is closed, and A lost it in a cancelled
deal. The draft only says a close after a final state "still ends the EEP"
(change.md:330), which makes this the intended result. A two-way set-off is
safer: if the writer is also an issuer, its own close moves a commitment on its
own node, so `cancel` is refused. The one-way case is not safe.

**Fix:** Pick one rule and test it:

- The issuer closes a pure set-off only after the writer's snapshot shows that
  every commitment has moved out of `promised` (so cancel is refused with
  `commitment-moved`), or
- `agreement.cancel` is refused whenever the agreement has an `eep-return`
  (add it to the agreements reason table), or
- the issuer waits for a short grace period after seq 1.

Add a two-node race test for set-off plus cancel.

**Status:** Fixed (f72b2a8e), with a change to the proposal, pending the owner: open question 18. None of the three options fits. Refusing cancel for every `eep-return` removes "cannot deliver" from every redemption; a grace period does not help an offline node; "wait for a moved commitment" never ends in a pure set-off, where nothing else moves. The race exists only when the counterparty receives an `eep-return`, so the writer refuses `agreement.cancel` with `eep-return-to-counterparty` in exactly that case. It narrows the agreements document's cancel rule, so it is an owner question. New OB-41, deviation added. **Decided 2026-11-26, owner:** open question 18 accepted as recommended (the narrow rule of round 2, P30).

### P8 — major — The resolve table is ambiguous and incomplete

**Where:** change.md:411-417.

**Problem:**

- Rows 3 and 4 both say "any". An agreement with one issuer-given commitment
  `ended-unconfirmed` with `claimed: true` and another with `claimed: false`
  matches both rows ("close" and "reinstate"). Nothing says which wins.
- An `eep-issue` commitment that the issuer gives (for example the change EEP
  of "Partial redemption", change.md:424-432) can end `ended-unconfirmed`. But
  "`claimed` is absent on the EEP kinds" (change.md:329), so rows 3 and 4 do not
  apply. The case is not in the table. A redemption with goods fulfilled and a
  change EEP never issued has no result.
- The table lists `issued` for row 2 but says nothing for a mix of `fulfilled`
  and `ended-unconfirmed`.

**Fix:** Write the rule as a function with a clear order, for example: any
`failed`/`cancelled` is handled elsewhere; otherwise reinstate if any
issuer-given commitment is `ended-unconfirmed` and not claimed (an `eep-issue`
that was not issued counts as not claimed); otherwise close. Test it with a
table over all combinations, not "one case per row" (OB-21 says one case per
row, which would miss mixes).

**Status:** Fixed (f72b2a8e). Agreed. The table is now a function with an order: failed or cancelled is handled elsewhere; reinstate if any issuer-given commitment is unconfirmed and "not claimed" (an `eep-issue` that was never issued counts as not claimed); otherwise close. Mixes decide by the worst case. OB-21 tests every combination of up to three commitments. Option B of open question 3 is one line of the function.

### P9 — major — A confirmed claim has no exit when the writer's snapshots stop

**Where:** change.md:658 ("A claim always ends"), 409, 331.

**Problem:** A confirmed claim ends only through [Resolving a
return](#resolving-a-return), which runs when the issuer "writes or files a
snapshot" showing the other commitments final. When the issuer is the
counterparty, the final states reach it only through snapshots from the writer
(the holder). The writer's `tick` makes a commitment final. If the writer never
syncs again (a lost phone, an uninstalled app), the issuer's node holds a
confirmed claim for ever, and the holder's EEP is locked. The text says "every
commitment becomes final at its track end". That is true only on the writer's
node. The "ways out" column of the states table says a claim always ends. That
is the check this review was asked to make: every state has a way out.

**Fix:** Let the issuer's node apply `tick` itself for the commitments it gives,
at the track end it computes from its own disclosures (the agreements document
says each party computes the date), plus a grace period. Then it resolves with
`claimed` read from the last snapshot it holds. State this as the last-resort
rule and add a test (OB-21 variant) where the writer stops.

**Status:** Fixed (f72b2a8e). Agreed. At the `eep-return`'s own track end plus 7 days, the issuer's node resolves from its own view: a commitment its snapshots do not show final counts as unconfirmed, and `claimed` is whether the issuer itself signed a giver's half, which it always knows. The states table lists it as a way out. New OB-40.

### P10 — major — The wire methods let any verified caller make the receiver sign, store and send

**Where:** change.md:356-363 (automatic declines), 782-787 (admission and
limits), 795 (`deliver`), 762.

**Problem:** A verified caller is only a service DID. Any node can have one.
The limit is 60 calls per hour per caller (change.md:787), and one call can
carry 16 records. So one caller can make 960 demands an hour. Each demand
for an unknown EEP makes the node sign an `eep-decline` with `eep-unknown`,
create `decline:` and `out:` rows, and send a call to the demand's `reply_to`.
The `reply_to` is chosen by the demand's signer, and the signer can be any
fresh key. So:

- Storage and signing work grow with caller count, which costs an attacker
  nothing.
- The node sends calls to any address the attacker names (a reflection
  channel; the sent records are small, but the number is not capped by caller).
- For `obligation.deliver` the draft says "Verifies each against the EEP and the
  issuer, stores it, acknowledges new versions" (change.md:795). On the
  holder's node, an EEP version of an EEP it never heard of has nothing to be
  verified "against". The node would store any issuer's record and acknowledge
  it. The wallet fills with junk from strangers.

**Fix:**

- For `eep-unknown`, `not-holder` and any decline that needs no record of the
  EEP, answer in the call's own reply and sign nothing. Sign a decline only for
  a demand from the holder of a known EEP.
- Add the acceptance rule for `deliver` on the holder's node: store a record
  only when it answers something the node asked (a demand, a split request, a
  holdings request) or extends an EEP it already holds.
- Add a total cap on stored open demands per EEP and a limit that does not
  depend on the caller DID (one open demand per EEP version already exists;
  also add an unknown-EEP counter).
- Add an OB row for each.

**Status:** Fixed (f72b2a8e), with a change to the proposal: "answer in the call's own reply" only reaches a direct caller; on the mailbox path nothing comes back, which is acceptable for a caller that is not a holder. `eep-unknown` and `not-holder` sign and store nothing. `deliver` on the holder's node stores only records that answer a request it sent or extend a chain it holds. One open demand per (EEP, version) on the issuer. A node-wide limit of 100 such calls an hour, whatever the caller, because a fresh caller DID costs nothing. New OB-42, OB-43.

### P11 — major — A split is automatic for any holder and has no limit, and this is not in the deviations

**Where:** change.md:449 ("A split is mechanical … the node does it with no
person action, and a refusal … would count against the issuer"), 440-449, 258,
633; overview "Split".

**Problem:** The overview says "The issuer signs every split" and "A holder asks
the issuer to split". It does not say the issuer may not refuse. The draft adds
a rule that a refusal counts against the issuer, and makes the node sign with no
person present. This is a change from the overview, and it is not in
`## Deviations`. It is also an abuse path. A holder of a ₹300 EEP can split it
into 16 parts and split each part again. The only stop is 1 minor unit per
part. Each split costs the issuer 17 signatures, about 20 rows and a delivery,
and the parts raise the "outstanding" count and the issuer's wallet. The 60 per
hour limit is per caller DID and so does not stop it.

**Fix:**

- Add the rule to `## Deviations` and to the open questions, with the owner's
  decision: may an issuer refuse a split, and for which reasons?
- Add a limit (for example a smallest part, a largest number of live EEPs per
  holder per issuer, or a cooldown) and let the issuer's person decline a
  split above it with a coded decline.
- Add OB rows for the limit.

**Status:** Owner decision: open question 16. The doc now says the overview does not settle whether an issuer may refuse a split, records it in `## Deviations`, and applies the recommendation marked "pending open question 16": automatic inside limits (parts of at least 100 minor units or the whole value, at most 64 live EEPs of one issuer per holder), `split-limit` above them, and Roym does not mark a refusal as evidence. New OB-44. Applied in f72b2a8e. **Decided 2026-11-26, owner:** open question 16 accepted as recommended. The "pending" marks are removed.

### P12 — major — The countersign rule is weaker than the draft says for third parties, and it does not cover other records

**Where:** change.md:569-578, 137 (OB-28), 105 (OB-3).

**Problem:**

1. The draft says a forger with a stolen key cannot make a fake EEP valid
   because "the issuer's own store stops that case". That holds only for the
   issuer's own node. A third party that checks evidence (a reader in M08G, a
   new holder in M08H) has no access to the issuer's store. The forger holds the
   stolen key and can make a second identity of their own act as "holder". That
   identity signs an `eep-acknowledgement` of the forged version with a
   backdated `issued_at_secs` earlier than `effective_from_secs`. OB-3 only
   needs "an identity other than the master", a "countersign that verifies on its
   own", and a date. All three are met. The countersign's date is signer-written,
   like the date it protects.
2. OB-3 applies to any record signed with a compromised key. But the draft makes
   a countersign for EEP versions only (the holder's acknowledgement). An
   `eep-decline`, a `eep-demand`, a `eep-split-request` and a
   `eep-holdings-request` have no countersign in the design. So every demand or
   decline signed by a key that is later revoked as `compromised` stops
   verifying. A holder's "no answer" evidence (OB-23) and an issuer's decline
   would disappear after the first compromise. The acknowledgement itself (the
   countersign) has the same problem if the holder's key is the one that leaks.

**Fix:**

- State plainly that for a third party, a countersign by an identity the
  verifier has no other reason to trust is weak. Add a stronger anchor if one
  exists: a countersign is accepted only with a third-party-signed time (for
  example the mailbox `stored` receipt for the acknowledgement's message, or a
  `delivered` receipt). Otherwise record this as a known limit of the
  overview's rule, in `## Deviations`, with an owner decision.
- Say what happens to demands, declines and requests after a `compromised`
  revocation. Either add a countersign (for example the issuer's `delivered`
  receipt for a demand), or say that they stop counting as evidence and the
  Hub shows it.

**Status:** Point 1: Owner decision: open question 17. The doc states the limit plainly (a third party cannot see the issuer's store, and an acknowledgement's time is written by its signer) and recommends that a third party count an acknowledgement at full strength only with a mailbox `stored` time of its own deposit. Point 2: Fixed (f72b2a8e). New subsection "Countersigns for every record": the holder acknowledges declines as well as versions, and a demand, request, decline or acknowledgement sent "deposit first" has a third-party time through its deposit proof. A record with no countersign shows as "signed with a key revoked as compromised". New OB-49. The case where both keys are compromised is stated as a limit. **Point 1 decided 2026-11-26, owner:** open question 17 accepted as recommended. A third party counts an acknowledgement at full strength only with a third-party `stored` time.

### P13 — major — E1 changes the type that three other crates already read, and the draft does not list them

**Where:** change.md:547-576, 1010 (E1 task), 158-162.

**Problem:** `revoked_keys` is read as a plain list of strings in more places
than the draft names:

- [auth/service.rs:292-293](../../../../crates/auth/src/service.rs#L292) checks
  `revoked_keys.contains(temp_did)` and also the **hex** form of the public key.
  The draft's `RevokedKey.key` is "the delegated key's `did:key`" only.
- [mailbox/caller.rs:105](../../../../crates/mailbox/src/caller.rs#L105) checks
  the instance DID against the list.
- [core/dht_registry/revocation.rs:25](../../../../crates/core/src/dht_registry/revocation.rs#L25)
  checks the audience of a UCAN edge.
- `RegistryClient::revoke_key`
  ([client.rs:553-581](../../../../crates/core/src/dht_registry/client.rs#L553))
  writes the list, and the supervisor's `revoke-instance` writes it too
  ([supervisor.wit:225-243](../../../../crates/wit_interfaces/wit/supervisor/supervisor.wit#L225)).
  So does `mailbox/test_support.rs:147`.

Each of these must now read `RevokedKey.key`. For these callers a revoked key
stays refused at once. The `effective_from_secs` time only matters to the
record verifier. The draft also does not say how an existing entry is written
by `revoke-instance` (which reason? which time?). Nor how `RevocationSource`
(`check_did(&str)`, no master argument,
[verify.rs:14](../../../../crates/signed_record/src/verify.rs#L14)) knows whose
anchor lists a key. The existing `RevocationSet` is a flat bag of DIDs. If E1
fills one set from the issuer's anchor and the holder's anchor together, a
holder could list the issuer's delegated key in its own anchor and make the
issuer's records fail. Rule 1 (change.md:566) says "M's anchor", which is
right, but the trait cannot say it.

**Fix:** List every reader and writer of `revoked_keys` in E1, and say what each
does with the new entry (key forms accepted, reason chosen by `revoke-instance`
and `revoke_key`). Change `RevocationSource` so a check takes the master DID
(`check_key(master, key)`), and add a test that a key listed in the wrong
master's anchor has no effect.

**Status:** Fixed (f72b2a8e). Agreed. E1 lists every reader and writer of `revoked_keys` (auth with both key forms, the mailbox caller check, the UCAN edge check, `revoke_key`, `revoke-instance`, test support) and what each does: live-key checks still refuse at once; `revoke_key` takes a reason and a time (default `compromised`, now); `revoke-instance` writes `retired`. `RevocationSource` becomes `check_key(master, key)` over a map by master. New OB-50 tests that a key in the wrong master's anchor has no effect.

### P14 — minor — It is not said who verifies an `eep` card, or in what order the holder moves the commitment

**Where:** change.md:312-313, 340-341, 635, 820-821.

**Problem:** The commitment moves to `issued` when "the writer holds a version 1
that matches". `transaction` must read the card. OB-4 says `obligation` applies
the revocation rule to every EEP record. The draft does not say whether
`transaction` verifies the card itself (with `EmptyRevocations`, as today) or asks
`obligation`. If `transaction` moves the commitment first and `obligation.receive`
then fails (for example a retired key), the commitment is `issued` (final) but
no held EEP exists. The same holds for `obligation.issue` with a "found card"
(change.md:629): the draft does not say that `obligation` checks the card
equals what it would have signed (derived id, cause, holder, face value).

**Fix:** Say that `transaction` calls `obligation.receive` first and moves the
commitment only on its success, and that `obligation` returns the verdict. Say
that a found card is checked against the derived id and the commitment before it
is stored.

**Status:** Fixed (f72b2a8e). Agreed. The filing node calls `obligation.receive` (or `eep.verify`) first and moves the commitment only on success. A found card given to `obligation.issue` is checked against the derived id and the commitment before it is stored (OB-14).

### P15 — minor — The deposit proof is not complete

**Where:** change.md:498-518, 529-541.

**Problem:**

- Step 1 needs "an issuer-signed version of the EEP that D names" to tie the
  service id to the issuer. `DepositProof` carries no version, so the verifier
  has no way to get one. Add it to the proof, or say the bundle is
  `DepositProof` + demand + version.
- `delivered_receipt` is in the struct but no step checks it. The "negative"
  row of the table (change.md:537) depends on it. It needs: the certificate's
  master equals `destination`, the signature over the statement rebuilt from the
  plaintext (the receipt statement signs `sender`, `message_hash`, `state`,
  `at_secs`; [receipt.rs:137-158](../../../../crates/mailbox_format/src/receipt.rs#L137)),
  and `at_secs` rules as in `verify_signed`.
- A message that the issuer received but answered with an error ends as an
  unsigned `rejected(call_failed)` (see change.md:785 and `RejectCode::CallFailed`).
  The holder then reads it as "stored, never collected". The table should have a
  row for it, or the Hub should not say "never collected".
- `StoredStatement` has no `sender`, but the `delivered` statement does.
  Another holder who knows the sealed bytes could present the same stored
  receipt. Add `sender` (the depositor's master DID), as the delivered receipt
  does.
- `ttl_secs` of the demand's deposit is not said. Say it is the smaller of the
  mailbox's limit and `answer_by_secs` minus now, or why not.

**Fix:** Add these to the proof struct and the check, one test each.

**Status:** Fixed (f72b2a8e). Agreed, with one addition: for the `rejected(call_failed)` case the doc does both things the reviewer offered: a row in the "No answer" table that does not count it against the issuer, and Hub wording that never says "never collected" for it. `DepositProof` gains `eep_version` and `sender`; `StoredStatement` gains `sender`; step 7 checks a `delivered` receipt as `verify_signed` does; the deposit's time-to-live is the smaller of the mailbox limit and the time left to `answer_by_secs`.

### P16 — minor — Catch-up and restore details

**Where:** change.md:582-600.

**Problem:**

- Rule 3 allows `w.issued_at_secs` up to 24 hours after `restored_at_secs`. The
  text says a version after the restore "would be in the node's own new state".
  So rule 3 should have no skew. With it, a back-dated forgery between the
  restore time and 24 hours later is accepted if the node signed nothing for
  that EEP since (rule 5). The skew has no stated reason: both times come from
  the same node's clock.
- `backup_at_secs` is the manifest's `issued_at_secs`. The manifest is signed at
  the end of the export. A version signed during the export is in neither the
  bundle nor above `backup_at_secs`, so rule 2 refuses a true version. Use the
  time the export started.
- Rule 4 needs the anchor read. If the read fails, say whether catch-up is
  refused or allowed. It should be refused.
- The claim rows are lost in a restore too. A returned version can be claimed
  again by a second agreement until the holder shows it. This is the same class
  as the stale reissue, but the draft does not say so. Add a sentence and a
  backlog row.

**Fix:** Edit the rules as above.

**Status:** Fixed (f72b2a8e), with a change to the proposal: the manifest has no start time, so `obligation.export` writes `export_started_at_secs` in its own section, which the signed manifest digest covers. Rule 3 has no skew. Rule 4 never allows catch-up on an unreadable anchor: the node signs nothing and retries on the next drive. Lost claim rows are named, with a backlog row at close-out.

### P17 — minor — The 16-record limit does not keep a call under the size of a sealed message

**Where:** change.md:787, 272, 633.

**Problem:** A sealed message is at most 64 KiB, and the call's JSON carries each
envelope as an escaped string. An EEP version with its delegation certificate is
about 2 to 3 KB ("a few hundred bytes of payload plus the envelope and its
certificate", change.md:272). `obligation.acknowledge` carries up to 16
acknowledgements and 16 versions. A split's `deliver` carries the closing
version, 16 parts and up to 17 envelopes. Both can pass 64 KiB. A deposit over
the limit fails with `TooLarge` and is not retried. The cards in this repo
stay under `MAILBOX_CARD_BODY_BYTES` (13 KiB,
[card.rs:40](../../../../crates/roym_core/src/card.rs#L40)).

**Fix:** Give a byte limit per call (and split larger sets into several calls
with different idempotency keys). Measure an `eep` version in E3, as the draft
says, and write the number here.

**Status:** Fixed (f72b2a8e). Agreed. A call's request is at most 48 KiB of JSON; a larger set goes as several calls with their own keys. E3 measures an `eep` version and writes the number. New OB-48.

### P18 — minor — The idempotency key of `deliver` blocks a second legitimate delivery

**Where:** change.md:786, 762.

**Problem:** The key is "a hash of the sorted `record_id`s". The receiving node
answers a repeat of the same key from the first answer without running the call
(`proxy.wit:61-66`; [call_dedup.rs](../../../../crates/router/src/call_dedup.rs)).
A holder that lost its data a second time sends a new holdings request. The
issuer sends the same records. The key is the same, so the holder's node does
not run `deliver`, if the first answer is still in its fence. The hourly limit
makes it worse: the holder can ask only once an hour.

**Fix:** Include the request's `record_id` (or a counter) in the key of every
answer, so one logical answer per request.

**Status:** Fixed (f72b2a8e). Agreed. The key of every answer names the request it answers (plus a part number when split), so one logical answer per request.

### P19 — minor — The "above the listed price" check is not defined for every listing

**Where:** change.md:380, 125 (OB-19), 358.

**Problem:** OB-19 compares the quote's declared value with "that listing
version's fixed price". `PaymentTerms` has four models: `Fixed`, `PerHour`,
`PerUnit` and `QuoteOnly`, and `amount_minor` is optional
([listing.rs:68-90](../../../../crates/roym_core/src/listing.rs#L68)). For `PerUnit`
and `PerHour`, the declared value depends on a quantity the quote does not carry
as a field. The comparison gives a false warning. The listing's currency can
also differ from the agreement's (the EEP's currency only has to appear in
*one* active listing, change.md:336). The text says "A listing with no fixed
price shows 'price not checked'", which covers only two of the four cases.

**Fix:** Say the check runs only for `Fixed` listings in the same currency, and
shows "price not checked" in all other cases. Add both cases to OB-19.

**Status:** Fixed (f72b2a8e). Agreed. The check runs only for a `fixed` listing with an amount in the agreement's currency; every other case shows "price not checked". OB-19 has one case per model and one for another currency.

### P20 — minor — Two small changes would leave more room for M08H, and the task-file edit is correct

**Where:** change.md:743-751, 237-245, 907-922; M08E `task.md:16`.

**Problem:**

- The closing version lists parts with a `holder_did` each, so partial transfer
  can reuse it. But the **request** has `parts: [ i64 ]`
  (change.md:748), with no holder. For a partial transfer the request needs one
  holder per part, and the old holder's endorsement. So H0 would need a second
  version of `eep-split-request`.
- `Cause.split-part` has no field for an endorsement, and `Cause.transferred`
  is not defined. The overview also says each record type has a version that
  fixes the meaning. Adding a cause kind later is a change of version 1 for a
  node that refuses an unknown field (OB-7).
- The overview's partial-transfer note says "the issuer reissues two EEPs in one
  step". The draft's answer is sound: M08E builds one atomic write that closes
  a version and makes the parts, and partial redemption uses a change EEP. H0
  adds the endorsement, the double-spend rule and the refusal. That meets
  "without a reshape" if the request changes below.

**Fix:** Make `parts` an array of `{ face_value_minor, holder_did? }` now. An
absent holder means "the same holder", and M08E refuses any other value. Add
`endorsement: null` as a reserved optional field to `split-part`, or say in the
"Left for M08H" table that H0 raises `eep` and `eep-split-request` to version 2
and keeps version-1 EEPs valid. The `task.md` edit is correct: the new text
matches this document and the M08H task (H0 extends the module doc with
endorsement, reissue, refusal, swaps), and nothing else changed.

**Status:** Fixed (f72b2a8e), with a change to the proposal: the split request's `parts` are objects with `holder_did` (null in M08E), and the reserved `endorsement` is on the request, not on the `split-part` cause, because the old holder signs the request and the endorsement is its consent. `{ kind: "transferred", endorsement }` is reserved and refused by M08E nodes with `cause-not-supported`; if H0 needs more, it raises `eep` to version 2 with the same sentence. The "Left for M08H" table says so.

### P21 — minor — Two open-question recommendations need a correction

**Where:** change.md:947-949 (question 1), 954-957 (question 3).

**Problem:**

- **Question 1.** The reason says the 7-day lower limit means "a holder can
  always make one demand that the issuer must answer before the EEP ends". That
  is not true. A holder who signs a demand on day 6 of a 7-day EEP gets a
  notice that ends on day 13, but the EEP ends on day 7, so the node declines
  with `eep-expired` at once. The reason only holds if the limit is measured
  after the demand. Also see P5 for the start time of the limit.
- **Question 3.** Closing on an unconfirmed delivery that the issuer claimed
  shifts a new risk to the holder. The overview says "the holder carries only the
  risk that the issuer fails to deliver". With this rule the holder also carries
  the risk of a false claim of delivery, and the holder has no way in the
  protocol to say "not received" (the receiver's half only says "received"). The
  draft's reason ("not, on its own, negative evidence") answers a different
  point. This is the owner's call, but the document should say that the holder
  has no way to contest, and offer one: for example a holder's signed
  "not received" half that moves the result to reinstate.

The rest of the recommendations (2, 4 to 15) are consistent with the code and the
overview. For question 13, add what a node does when it can find no mailbox
host (the deploy should fail clearly or fall back).

**Fix:** Edit both texts, and ask the owner about the holder's "not received"
half in question 3.

**Status:** Question 1: Fixed (f72b2a8e). The reason is rewritten: a demand that reached the issuer or its mailbox before expiry must still be answered in its notice, and the lower limit is the open mailbox's longest hold. Question 13: Fixed (f72b2a8e): with no mailbox host the deploy fails with a clear error and does not fall back. Question 3: Owner decision: open question 3. It now lists options A (the draft), B (the overview's reading) and C (A plus the reviewer's signed "not received" half), with the reviewer's point on the risk to the holder. Recommendation: A now, and decide C together with the agreements document's open question 15, which the owner placed with M08G. **Decided 2026-11-26, owner:** question 3 accepted as recommended: option A in M08E, and option C is decided in M08G with the agreements document's open question 15. Question 13 is reversed by the owner: `obligation` is not required to have a mailbox, and a deploy without one succeeds with a warning. The "deploy fails" fix above no longer holds; see the owner decisions note at the end.

### P22 — minor — Some differences from the overview and the agreements document are not in `## Deviations`

**Where:** change.md:1016-1036.

**Problem:** The draft lists 17 deviations. Each one given is justified. These
are missing:

1. Endorsement, refusal, swap, and the bundle-refund decision (overview note
   "New record and card types" and open question "A refused EEP in a bundle")
   are moved to M08H by the owner. A short row keeps the overview's list in
   step.
2. A split is automatic and cannot be refused (P11).
3. EEP records carry no hidden fields (change.md:215). The overview's rule is
   that deal amounts are hidden by default. An `eep` version shows its face
   value to whoever receives it, and links to the agreement by `cause`.
4. `obligation` is the second wire-reachable service with its own wire table,
   and its first `VerifiedOnly`-only table (the AGENTS.md paragraph changes;
   close-out lists it, deviations do not).
5. New reason codes (`eep-claimed`, `eep-expired`, and the others) need rows
   in the agreements document's reason-code table. Close-out names the
   service mailbox change and the overview, but not the agreements document.
6. `commitment-failure` for the EEP kinds, if P2 is fixed that way.
7. The claim has a timer after all (P2), against "never lapses".

**Fix:** Add the rows, and add the agreements document to the close-out list.

**Status:** Fixed (f72b2a8e). Agreed. All seven rows are in `## Deviations` under "Added in review round 1", plus the life field, the track window, the issuer's own tick and the split of AG-24/AG-25. The close-out names the agreements document (reason codes, cancel rule, `commitment-failure`, card count).

### P23 — minor — OB rows missing, and the E3/E4 split of rows is wrong in one place

**Where:** change.md:100-148, 1012-1013.

**Problem:** These rules in Design have no OB row:

- Partial redemption with a change EEP ("What a participant can do", change.md:56;
  Design change.md:424-432).
- The holder's `held-check` before it signs an `eep-return`.
- The drive's release of a claim (P2) and the claim's `confirmed:` row.
- `demand-open` (change.md:726) and `answer_by_secs` (signing time plus 7 days).
- The limits of change.md:787 and the once-an-hour holdings answer (change.md:762).
- The Hub text "revocation not checked" is in OB-4, but not "price not checked",
  "above the listed price" without a price, or the three "no answer" levels
  (OB-23 covers one).
- OB-13 holds three rules in one row (the listing rule on the issuer's node,
  the integer range on every node, "not checked" on the receiver). Split it so
  each can fail on its own.
- The task list puts OB-32 (demand acceptance) and OB-31 (the wire table) in E3
  (change.md:1012), but the demand handler is in E4. E3 cannot test them.

**Fix:** Add the rows and move OB-31/OB-32 to E4, or build the wire table and
the demand acceptance in E3 and say so.

**Status:** Fixed (f72b2a8e), with a change to the proposal: instead of moving OB-31 to E4, E3 builds the wire table with all five entries and the `acknowledge` and `deliver` handlers (both are needed for E3's acknowledgements), and E4 adds the `demand`, `split` and `holdings` handlers with OB-32. New rows OB-37 to OB-51 cover partial redemption, `held-check`, the late confirm, `demand-open` and `answer_by_secs`, the limits, the Hub texts and the split of OB-13. OB-23 now names all "no answer" levels.

### P24 — minor — Small facts and wording

**Where:** several.

**Problem:**

- change.md:633 says "At most 21 rows" for a split. The list is 1 claim, 1
  closing version, 16 parts, 1 `req:` and 1 `out:`, which is 20.
- change.md:494 leaves the seeded generator to E2. `hpke` 0.15.1 needs
  `rand_core` 0.10, and the workspace pins `rand = "0.9"`, which uses
  `rand_core` 0.9. No `rand_chacha` for 0.10 is in the cache (only 0.3.1 and
  0.9.0). So E2 needs a new generator crate or a small wrapper. The seed can
  also feed `Kem::derive_keypair`, which `crypto.rs` already uses, and that may
  avoid the new crate. Say so in the E2 task.
- change.md:392-399: `obligation.claim` names the code "of the table above" for
  every failure, but a mismatch of face value or currency has no code in that
  table. Add one (for example `eep-terms-mismatch`).
- "Fence", "derive step", "catch-up" and "outstanding" are used without a
  definition in [Terms](#terms). The agreements document defines the first two.
  Link or define them (the writing rules ask for this).
- change.md:1009 says the first task is "Owner review", which is not a build
  task. It is fine, but it should be marked as the E0 slice of the task file.

**Fix:** Edit the lines.

**Status:** Fixed (f72b2a8e), with a change to one point. The split row count is 20. `eep-terms-mismatch` is added. Fence, derive step, catch-up and outstanding are defined in Terms. The first task is marked E0. On the generator: the facts are right, but `Kem::derive_keypair` does not help, because `single_shot_seal_with_rng` takes a random source, not a key pair, and the only API that takes an ephemeral key is `hpke`'s `danger` module, which says its API is unstable. (Corrected in round 2, P36: the `danger` module takes no ephemeral key either; no public `hpke` API does. The conclusion stays.) So E2 writes a small `rand_core` 0.10 generator that expands the seed with HKDF-SHA256, with no new crate.

## Fix session round 1 — Claude Opus 5.5 (Claude Code), 2026-11-26

Fixes are in `f72b2a8e` on `claude/m08e-obligations-change-doc-62dcfb`.
All 24 findings are handled. Every finding was checked against the code
first (P1 `check_sender`, P3 `proxy.wit` and the router's
`DepositContext`, P13 the `revoked_keys` readers, P19 `PaymentModel`,
P24 `hpke` 0.15.1); all are correct.

Changed from the proposal, with the reason in the item's status: P3
(the `out:` rows stay for the gap before `enqueue`), P7 (a narrower
cancel rule than any of the three options), P10 (an error reply reaches
only a direct caller), P15 (both the table row and the Hub wording),
P16 (the export start time lives in `obligation`'s own section), P20
(the reserved endorsement is on the request), P23 (E3 builds the whole
wire table) and P24 (no `derive_keypair`; a small HKDF generator).

Owner decisions: open question 3 (P21, with the reviewer's signed "not
received" half as option C), open question 16 (P11, may an issuer
refuse a split), open question 17 (P12 point 1, strength of an
acknowledgement for a third party) and open question 18 (P7, the cancel
rule). The design text applies each recommendation, marked "pending
open question N".

New OB rows: OB-37 to OB-51, appended; no id was renumbered. Open
question 1 has a new reason, and questions 7 and 13 have more text.


## Doc review round 2 (fixes check) — Claude Sonnet 5.5 (Claude Code), 2026-11-26

Checked `change.md` at `f2f3ffde` on `claude/m08e-obligations-change-doc-62dcfb`
(fixes in `f72b2a8e`, statuses in `f2f3ffde`). The round 1 text of this file
on that branch matches what I wrote (`782ace05` was cherry-picked as
`4478aa4b` with no change). This round checks the fixes of P1 to P24, and
reads the text the fixes added. Code facts are from the same checkout and
from the cached `hpke-0.15.1` and `rand_core-0.10.1` source.

**Summary:** P1 to P24 are all handled. 20 are confirmed fixed in the text.
4 depend on an owner decision that the text records and applies as a
recommendation: P7 (question 18), P11 (question 16), P12 point 1 (question
17) and P21 question 3. None of the 24 is wrong. The new text creates 13 new
findings, P25 to P37: 0 blocker, 4 major, 9 minor.

**Descriptions of the open questions.** Question 3 is described correctly:
A is the draft, B is the overview's VX-17 wording, C is A plus the signed
"not received" half. The agreements document's question 15 does exist and
the owner placed it with M08G on 2026-11-20 (agreements change.md:1184-1188).
Question 16 is described correctly: the overview says only that the issuer
signs every split. Question 17 is described correctly, with one limit in
P32. Question 18 describes the race correctly, but its recommended rule is
wider than the race (P30).

What was checked and found correct:

- **P1.** Fixed. Step 4 now runs `verify_message` (`check_signature` and
  `check_sender` with the stored time as "now", change.md:601). OB-6 has one
  proof per refusal reason. Step 6 adds the 24-hour rule. See P29 for one
  sentence in "What it does not show".
- **P2.** Fixed. Nothing releases an unconfirmed claim at the quote's expiry
  (change.md:445-447). The drive waits 30 days. `claim-confirm` on a freed
  round takes a new round or answers `eep-claimed`. OB-39 covers both. See P25
  and P31 for gaps the fix opens.
- **P3.** Fixed, and the route is sound. Keeping `out:`/`sent:` only for the
  gap before `enqueue` is right. The WIT says the guest never sees the result
  ([proxy.wit:124-129](../../../../crates/wit_interfaces/wit/proxy/proxy.wit#L124)),
  so a status read keyed by the idempotency key is the smallest change. The
  router keeps one proof per deposit, which fits `seal` making a new deposit
  id each time. Copying the proof into `obligation`'s own data puts it in the
  backup. Stating that E2 is the largest part is honest. See P34 for the task
  mapping.
- **P4.** Fixed. `key:<agreement>:<commitment_id>:<generation>`
  (change.md:439, 723) copies the scheduling `Key` row. OB-20 has both cases.
- **P5.** Fixed. `EepIssueTerms` holds `expires_in_secs`, version 1 computes
  `expires_at_secs` from its own signing time, and the "matches" rule compares
  the life (change.md:309, 321, 344). OB-37 and OB-14 test it.
- **P6.** Fixed. The `eep-return` track end has a 7-day resolution window, and
  its `tick` moves it only when no version is held (change.md:364-365). OB-21
  checks the commitment's state. See P35 for one unclear sentence.
- **P7.** The race is closed, pending question 18. The drafter's route is
  sound for the case it names, and the reasons given against my three options
  are right. See P30: the rule is wider than the race.
- **P8.** Fixed. `resolve(G)` is a function with an order (change.md:453-471).
  Mixes decide by the worst case, and an unissued change EEP counts as "not
  claimed". OB-21 tests every combination of up to three commitments.
- **P9.** Fixed. The issuer's own tick resolves a confirmed claim when the
  writer's snapshots stop (change.md:475, OB-40), and the states table lists
  it as a way out (:766).
- **P10.** Fixed, and the change from my proposal is right. "Answer in the
  call's own reply" reaches only a direct caller. On the mailbox path nothing
  comes back, and that is acceptable for a caller that is not a holder. The
  node-wide limit of 100 an hour is the right shape: a fresh caller DID costs
  nothing, so only a limit that ignores the caller bounds the work. It counts
  only the junk calls, so it cannot block a real holder's known EEP. See P26
  and P34 for gaps.
- **P11.** Recorded as question 16 and applied as a recommendation, with a
  deviation row and OB-44. See P33 for the limit values.
- **P12.** Point 2 is fixed: the new "Countersigns for every record"
  subsection covers declines and, through deposit proofs, demands and
  requests. Point 1 is stated plainly (change.md:682) and is question 17. See
  P28 and P32.
- **P13.** Fixed. Every reader and writer of `revoked_keys` is listed in a
  table (change.md:647-658), both key forms are kept, and `check_key(master,
  key)` over a map by master closes the wrong-anchor hole (:666, OB-50). I
  checked the list against `auth/service.rs:292`, `mailbox/caller.rs:105`,
  `revocation.rs:25`, `client.rs:553` and `supervisor.wit:243`. Nothing is
  missing.
- **P14.** Fixed (change.md:345, OB-14).
- **P15.** Fixed, and doing both the table row and the Hub wording is right
  (change.md:620, 624). `DepositProof` has `eep_version` and `sender`, step 7
  checks the `delivered` receipt, and the deposit's time-to-live is set.
- **P16.** Fixed, and the route is sound. The signed `Bundle` manifest holds
  one digest per section (`SectionDigest`,
  [backup.rs:54](../../../../crates/roym_core/src/backup.rs#L54)), so a time
  written inside `obligation`'s own section is covered by the person's
  signature. Rules 3 and 4 are as proposed (change.md:688-696). The lost
  claim rows are named (:704).
- **P17.** Fixed (48 KiB per call, OB-48). See P37.
- **P18.** Fixed (change.md:903).
- **P19.** Fixed (change.md:418, OB-19).
- **P20.** Fixed, and the route is sound. The reserved `endorsement` is on the
  request, and the old holder signs the request, so the field is its consent.
  `transferred` is reserved and refused with `cause-not-supported`
  (change.md:272-275, 860-868). The "Left for M08H" table matches. The
  one-line change to `M08E-eeps/task.md` stays correct.
- **P21.** Question 1 and question 13 are fixed. Question 3 is rewritten as
  options A, B and C, with the recommendation moved to M08G's decision.
- **P22.** Fixed. All seven rows are in `## Deviations` (change.md:1186-1202),
  and the close-out names the agreements document.
- **P23.** Fixed, and the route is sound. Building the whole wire table in E3
  is better than moving OB-31. See P34 for two follow-ups. All 51 OB rows
  appear in exactly one slice of the task list.
- **P24.** Fixed. The row count is 20 (change.md:741), `eep-terms-mismatch` is
  added, and the terms are defined. **The pushback is right in its result.**
  `Kem::derive_keypair` gives a recipient key pair from key material, not an
  ephemeral key. The public `Kem` trait has only `encap` and `encap_with_rng`
  (`hpke-0.15.1/src/kem.rs:133-155`). `encap_with_eph` and `encap_det` exist
  only inside `cfg(test)` and `kat` code (`kat_tests.rs:29-37`). So a seeded
  random source is the only public route, and it fits
  `single_shot_seal_with_rng(.., &mut impl CryptoRng)` (`single_shot.rs:138-144`)
  from `rand_core` 0.10. `hkdf` 0.12 and `sha2` 0.10 are already direct
  dependencies of `mailbox_format`. One detail is wrong: see P36.

### P25 — major — A confirmed claim cannot be released when the deal ends `not-formed`

**Where:** change.md:437 (`claim-release`), 739 (Release row), 443; agreements
change.md:750 ("Release after confirm").

**Problem:** The agreements document says that in the writer's decision step 4
a failed confirm releases "every other reservation of this agreement, also the
ones already confirmed", and that `release` "must free a reservation in any
state, confirmed too". The new text says `claim-release` frees a claim "only
while … the claim is not confirmed", with one exception: `cancelled: true`,
which `transaction` sends for an `eep-return` that "ended `cancelled`"
(change.md:739). A `not-formed` deal has no commitments, so that flag is never
set. Take a writer that is the issuer, with an `eep-return` and a slot
reservation. The claim is taken and confirmed. The slot confirm is refused
(EX-22). The writer stores a `not-formed` snapshot and releases every
reservation, but `claim-release` refuses the confirmed claim. The holder's
version stays `claimed` for ever: nothing resolves it, because no agreement
formed and no `eep-return` exists. A later agreement that returns the same
version gets `eep-claimed`.

**Fix:** Let `claim-release` free a confirmed claim when `transaction` says the
deal ended `not-formed` or `expired` (for example one flag `deal_ended: true`),
and keep the rule "no `ver:<id>:<v+1>`". Add a service test: confirm a claim,
fail the next confirm, check that the version is free and can be claimed again.

**Status:** Fixed (2e402ac1), with a change to the proposal: one input `why` (`deal-ended` or `commitment-cancelled`) replaces round 1's `cancelled: true`, instead of adding a second flag. `deal-ended` frees a confirmed round, as the agreements document's "release after confirm" requires; the rule "no `ver:<id>:<v+1>`" stays, and the drive's safety net still frees only an unconfirmed round. New OB-52 (confirm, fail the next confirm, claim again).

### P26 — major — Catch-up and `not-holder` need a version that a demand and a split request do not carry

**Where:** change.md:396-402 (automatic checks), 690 (catch-up: "in a demand, a
split request or an acknowledgement"), 913 (`obligation.demand` input
`{ demand }`), 823-835 (`EepDemandPayload`), 860-866 (split request).

**Problem:** Catch-up rule 1 needs the version w "verifies, with `issuer_did`
equal to this node's person". An acknowledgement call carries `versions:
[envelope]`, so it can show w. A demand carries only `eep_record`, a record id,
and the `obligation.demand` input is `{ demand }`. So a demand cannot show w. The
text for `not-holder` says "by the version the demand carries" (change.md:401),
which also has nothing to read. There is a second problem with the order.
`eep-unknown` is the first check and answers "error only, no record". After a
known restore, an EEP made after the backup is wholly unknown, and that is the
common loss. The holder's demand gets an error, and catch-up never runs.
Catch-up is defined only for a version "newer than the issuer's latest stored
version of that EEP", which is empty here. So a holder cannot redeem an EEP that
the restored issuer lost. This was already so in round 1; the new first-two-checks
rule makes it final.

**Fix:** Make the input `{ demand, version }` and `{ request, version }`, where
`version` is the latest issuer-signed version the holder holds. Run the checks in
this order: (1) verify the demand and the version together; (2) with a known
restore, an unknown EEP or a newer version goes to catch-up first; (3) only
then `eep-unknown` and `not-holder` as error only. Say that catch-up also
accepts the case where the issuer has no version of that EEP. Add OB-29 cases:
an EEP created after the backup, shown in a demand.

**Status:** Fixed (2e402ac1). Agreed, as proposed. `obligation.demand` takes `{ demand, version }` and `obligation.split` takes `{ request, version }`. The node verifies the demand and the version together, runs catch-up first when it has a known restore, and only then `eep-unknown` and `not-holder`. Catch-up also accepts an EEP with no record at all. New OB-53.

### P27 — major — The issuer's service cannot see the time the mailbox stored a demand

**Where:** change.md:405 (`eep-expired`: "'Reached' is the `stored` time when the
demand came from the issuer's mailbox"), 407 (`demand-late`), 410, OB-11.

**Problem:** A guest sees only `invocation.caller()`, which answers `internal`,
`verified(did)` or `anonymous`
([invocation.wit:14-33](../../../../crates/wit_interfaces/wit/invocation/invocation.wit#L14)).
Nothing tells it that the call came from a mailbox, or when the mailbox stored
it. The mailbox change (`D-C6-6`) gives the caller no time either. So
`obligation.demand` cannot compute "reached" for a mailbox demand. It can only
use the time of the call, which is the pull time. Then a demand that was
stored on day 6 of a 7-day EEP and collected on day 8 is declined with
`eep-expired`, against the rule that it "must still be answered in its notice"
(change.md:410). The same gap breaks `demand-late`.

**Fix:** Pick one: (a) add the stored time (and a flag "from a mailbox") to the
caller context, as one more E2 host feature, covered by a test; or (b) say that
`obligation` uses the demand's own signed `issued_at_secs`, which step 6 of the
deposit check already ties to within 24 hours of the stored time, and say that
a demand is "reached" at `issued_at_secs` for both codes. Option (b) needs no
host feature, but a holder could back-date by up to 24 hours. State that limit.
Add an OB-11 case with a controllable clock.

**Status:** Fixed (2e402ac1) with option (a), and a pushback on option (b). The code supports (a): the mailbox's `claim` answer already gives the puller `deposited_at_secs` for each message (`ClaimAnswer` in `crates/mailbox/src/store/claim.rs`), so E2 only passes it on as `from-mailbox: option<stored-at-secs>` in the delivery caller context. Option (b) does not hold as stated: on the issuer's node the only bound on a demand's signed `issued_at_secs` is the open check's time-to-live plus skew (8 days), not 24 hours. The 24-hour rule is in the third-party proof check, which the issuer does not run. A deviation from `D-C6-6` is added. New OB-54. Round 3 correction (f9f65008): the type is `ClaimedMessage` in `crates/core/src/mailbox.rs`, not `ClaimAnswer`. And the bound on a demand's own time is its `answer_by_secs` (about 7 days), not the open check's 8 days, which bounds the sealed message's send time. The conclusion (use the mailbox's time) stands; the text is corrected.

### P28 — major — The deposit proof check is written only for a demand, but it is also used as the countersign of every other record

**Where:** change.md:677-678 (countersign table), 596-604 (the check), 583-584
(`eep_version`).

**Problem:** To fix P12 point 2, the draft says a deposit proof is the
countersign of "any record the signer sent … with deposit first: demands,
split and holdings requests, declines, acknowledgements". The check has steps
that only fit a demand:

- Step 1 needs `P.destination` to equal the `issuer_address` of an issuer-signed
  version. A decline is sent to the holder, and an acknowledgement goes to the
  issuer. Only the second fits. A decline's destination is the holder's
  obligation address (`reply_to`), which no version names.
- Step 5 needs the method `obligation.demand` with a byte-identical `demand`.
  A decline travels in `obligation.deliver { records }`, and an
  acknowledgement in `obligation.acknowledge { acknowledgements }`.
- Step 6 needs `D.answer_by_secs`, which only a demand has.

So the countersign by deposit proof, and the "third-party time" of question 17,
cannot be checked as written for four of the five record types.

**Fix:** State a general check: "P proves that a mailbox stored a message that
carries record R, sent to destination X at time T". X is the issuer's address
for demands, split requests, holdings requests and acknowledgements, and the
`reply_to` of the answered request for declines and delivered versions. The method
is the one that record type uses (a small table). The 24-hour rule applies to
every record that has a signed time. Keep steps 1 to 4 and 7 as they are. Move
step 5 and 6 into the per-type table. Add one valid and one changed proof per
record type to OB-6 or OB-49.

**Status:** Fixed (2e402ac1). Agreed. The check is now written for any record R: steps 1 to 4 and 7 stay, step 1 binds the destination through `P.binding` (renamed from `eep_version`), and steps 5 and 6 read R's row of a new table that gives, for each of the five record types, its signer, its destination and what binds it, and its method and place. For a decline or a delivered version, the destination is the `reply_to` of the holder-signed request it answers. The 24-hour rule applies to every type, and `answer_by_secs` only to a demand. New OB-55.

### P29 — minor — The proof check fails every earlier proof after a routine instance revocation

**Where:** change.md:608 ("a revoked sender instance makes the proof fail"),
655 (`revoke-instance` writes `retired`, `effective_from_secs` = now).

**Problem:** The text says a verifier checks the sender master's anchor and a
revoked sender instance "makes the proof fail". It uses no time. But the new
rule says a `retired` key is valid for records signed before `effective_from_secs`,
and `revoke-instance` now writes exactly that. After any redeploy that revokes
the holder's `obligation` instance, every earlier proof (and so every "no
answer" evidence) would fail. That throws away the evidence this design builds.

**Fix:** Use the same rule as for records: the sender's instance key is valid
for a message whose send time is before `effective_from_secs` when the reason
is `retired`. For `compromised`, the stored receipt itself is the third-party
time and is enough when it is before `effective_from_secs`. Add a case to OB-6.

**Status:** Fixed (2e402ac1). Agreed. The sender instance key uses the same time rule as records: `retired` is valid for a send time before `effective_from_secs`, and `compromised` only when the third-party `stored` time is before it. A routine `revoke-instance` writes `retired`, so it keeps earlier proofs. New OB-56.

### P30 — minor — The cancel rule of question 18 is wider than the race it fixes

**Where:** change.md:477, 945, 1066, 1151-1153, OB-41, deviation row at :1199.

**Problem:** The race exists only when the issuer is the counterparty and gives
nothing else, so that it closes at the first snapshot (change.md:477, 1151:
"gives nothing else"). With another commitment in `G`, the issuer does not
close until `G` is final, so a cancel before that releases the claim and is safe.
But the rule, the question's recommendation, OB-41 and the deviation row all
refuse `agreement.cancel` whenever the counterparty receives an `eep-return`.
That includes the common redemption in which the holder writes the quote ("I
give ₹300 EEP, you give 2 kg of wheat") and the issuer accepts. The holder can
never cancel, even while the issuer has done nothing. The rejected-options line
(:1066) says the other options "took away 'cannot deliver'", and this rule does
the same for the holder in this case.

**Fix:** Narrow the rule to: refuse `agreement.cancel` with
`eep-return-to-counterparty` only when the counterparty receives an
`eep-return` and the issuer gives no other commitment (`G` is empty). Change
the rule text, OB-41 (add a case with a non-empty `G` that cancels) and the
deviation row. Question 18 is the owner's to decide, so the owner should see
the narrower rule as an option.

**Status:** Fixed (2e402ac1). The recommendation is narrowed, and it is still the owner's call (open question 18). The rule applies only when the counterparty receives an `eep-return` and gives no other commitment. Reason it is safe: a counterparty issuer that gives something else closes only after the writer's snapshot shows that commitment final, and by then cancel is already refused (`commitment-moved`). Question 18 now shows both the narrow rule (recommended) and round 1's wide rule as options. OB-41 has both cases, and the deviation row is narrowed.

### P31 — minor — A `failed` `eep-return` signed by the issuer reads as the holder's failure

**Where:** change.md:331, 339, 447, 1195; agreements document (VX-12: the
snapshot names every failed commitment, and the agreement names its giver).

**Problem:** When a late countersign finds the version taken by another claim,
the issuer signs a `commitment-failure` and the `eep-return` ends `failed`. The
giver of an `eep-return` is the holder. Reputation (M08G) reads a failed
commitment as the giver's. Here the cause is on the issuer's side: its own
drive released the claim, or it lost a row. A holder who did nothing wrong gets
a failed commitment in its evidence.

**Fix:** Say that the evidence of this failure is attributed by the signer: the
failure record is signed by the receiver, and M08G must not count it against the
giver. Or give the end its own name (for example `claim-lost`) so a reader can
tell it from the giver's `failed`. Add a sentence to "Left for M08H" or to the
M08G task that readers attribute by signer.

**Status:** Fixed (2e402ac1) with the first option. A failure is attributed to the signer of its `commitment-failure`, not to the commitment's giver, and reason `eep-claimed` is only ever signed by the receiver. I did not add a `claim-lost` state: it would need its own rows in every transition table and its own `other-failed` behaviour, while the signer and the reason already tell the cases apart. The rule is a deviation from VX-12's reading, and the close-out passes it to the M08G reputation change document.

### P32 — minor — `revoke_key` defaults to `effective_from = now` for `compromised`

**Where:** change.md:654 (the `revoke_key` row), 682, 1147 (question 17's
reason).

**Problem:** For a `compromised` key, `effective_from_secs` is the earliest time
that records of the key can no longer be trusted without a countersign. Setting
it to "now" by default means that everything signed from the real compromise
until today still counts if it has a countersign. Question 17's reason says the
mailbox `stored` time is "the only time in the design that the forger cannot
write". That is true, but the forger can deposit a forged record at a mailbox
at any time between the compromise and `effective_from`. A default of "now"
makes that window as long as possible.

**Fix:** Make the time a required argument when the reason is `compromised` (no
default). Say in the Hub text and in `roymctl` help that the person should give
the earliest time it suspects. Add one sentence to question 17's reason that
the protection is only as good as `effective_from_secs`.

**Status:** Fixed (2e402ac1). Agreed. For `compromised`, `effective_from_secs` is required with no default, and the Hub and `roymctl` ask for the earliest suspected time; `retired` defaults to now. Open question 17's reason and the countersign section now say the protection is only as good as `effective_from_secs`. New OB-61.

### P33 — minor — The split limits are not defined per currency, and OB-25 now disagrees

**Where:** change.md:513-514 (limits), 136 (OB-25), 161 (OB-44), 1142.

**Problem:** "At least 100 minor units (for example ₹1)" is one number for
every currency. A currency has 0, 2 or 3 minor digits
(`money::currency_minor_exponent`), so 100 minor units is 100 yen, ₹1 or 0.1
dinar. The words "or the whole face value when that is less" are unclear: a
part cannot be the whole value. OB-25 still says "each at least 1 minor unit",
while OB-44 declines under 100. A test cannot satisfy both.

**Fix:** Define the smallest part as `10^max(exponent-2, 0)` minor units (one
major unit of a 2-digit currency) or as a table per currency, and say what
happens when the face value is less than twice the smallest part (the split is
refused with `split-limit`). Change OB-25 to "each at least the smallest part
of OB-44", or say OB-25 is the validator and OB-44 is the policy.

**Status:** Fixed (2e402ac1), with a change to the proposal: the formula `10^max(exponent-2, 0)` gives 1 paisa for INR (exponent 2), which is not the "one major unit" the proposal means. The smallest part is one major unit of the currency, `10^exponent` minor units (₹1, ¥1, 1 dinar), and a face value under twice that cannot be split. OB-25 says it holds the validator's rules, and OB-44 holds the policy limits with one test per exponent (0, 2, 3). Open question 16 uses the same words.

### P34 — minor — Task mapping and test rows

**Where:** change.md:1159-1161 (E2, E3, E4), 159 (OB-42), 165 (OB-48), 797
(demand states).

**Problem:**

- OB-51 is in E2, but it tests `obligation` "with a fake proxy", and the service
  is built in E3. E2 can test the host function only.
- E3 builds the wire table with all five entries but only the `acknowledge` and
  `deliver` handlers. The text does not say what `demand`, `split` and
  `holdings` answer until E4, so OB-31 is not fully testable in E3.
- OB-42 says "sign nothing and store nothing" and also "counts such calls".
  A counter is a stored row. Say "no record and no row except one counter per
  hour".
- OB-48 holds three separate rules (the size, 60 an hour per caller, one
  holdings answer an hour). Split it.
- The demand diagram (change.md:776-783) does not show the new `call-failed`
  state, although the table does.
- The 100-an-hour limit counts only unknown-EEP and non-holder calls. A real
  holder of a closed or claimed EEP can still make the node sign a decline for
  each demand (up to 60 calls of 16 records an hour, per caller, and callers
  are free). Say whether a per-holder limit applies.

**Fix:** Move OB-51's service test to E3 (keep a unit test of the host function
in E2). Add "an unbuilt method answers `not-built` until E4". Edit OB-42,
OB-48 and the diagram. Add the per-holder limit or say why it is not needed.

**Status:** Fixed (2e402ac1). Agreed on all six. OB-51 is split: a host-function test in E2 and the service test in E3. Until E4, `demand`, `split` and `holdings` answer `not-built` (new OB-60). OB-42 says "no record and no row, except one counter per hour". OB-48 is split into OB-48 (size), OB-57 (60 an hour per caller) and OB-58 (one holdings answer an hour). The diagram shows `call-failed`. For the per-holder limit: a coded decline is signed once per (EEP, version, code), and a later demand gets the stored one again (new OB-59). So a holder of a closed or claimed EEP cannot make the node sign without limit, and no separate per-holder limit is needed. Round 3 (f9f65008): the sixth point's answer (one stored decline per code) was unsound, see P39. It is replaced by one signed decline per demand, with a cap of 5 per (EEP, version) per day.

### P35 — minor — "Track end plus 7 days" is used for two different things

**Where:** change.md:364, 475, 766, 1198, OB-40.

**Problem:** Line 364 says the `eep-return`'s own track end already includes a
7-day resolution window. Line 475 says the issuer's own tick runs "at the
`eep-return`'s own track end plus 7 days". A reader cannot tell whether this is
7 days or 14 days after the other commitments end. The states table (:766) and
OB-40 repeat the phrase.

**Fix:** Name two constants, for example `RESOLUTION_WINDOW_SECS` (7 days, in the
track end) and `ISSUER_TICK_GRACE_SECS` (the extra time before the issuer
resolves alone), and use the names in the text and in OB-40.

**Status:** Fixed (2e402ac1). Agreed. Two names: `RESOLUTION_WINDOW_SECS` (7 days, inside the `eep-return` track end) and `ISSUER_TICK_GRACE_SECS` (7 more days before the issuer resolves alone). The text, OB-40 and the states table use them, and the issuer's own tick says the track end already holds the resolution window. Round 3 (f9f65008): the two leftovers (the states table and the round 1 deviation row) now use the constant names, see P40.

### P36 — minor — E2 details for the seeded generator

**Where:** change.md:576, 1159; the status of P24 above.

**Problem:** The fix status says "the only API that takes an ephemeral key is
`hpke`'s `danger` module". That is not right. `danger::streaming_enc` builds
encryption contexts from a given AEAD key and nonce
(`hpke-0.15.1/src/danger.rs`). It takes no ephemeral key. No public `hpke` API
does (see P24 above). The conclusion stays the same. The E2 task also needs:

- `mailbox_format` gains a direct dependency on `rand_core` 0.10 (it is already
  in `Cargo.lock`, so "no new crate" is right, but it is a new line in the
  crate's `Cargo.toml`, with `default-features = false` and the major.minor
  rule of `check-dep-versions`).
- The generator implements `TryRng<Error = Infallible>` and `TryCryptoRng`. The
  `Rng` and `CryptoRng` traits that `hpke` asks for follow from blanket
  implementations (`rand_core-0.10.1/src/lib.rs:49-97`, `:249`).
- A known-answer test: the same seed, key and plaintext give the same sealed
  bytes, and a different seed gives different bytes that open to the same
  plaintext.

**Fix:** Correct the sentence and add the three items to the E2 task.

**Status:** Fixed (2e402ac1). Agreed: my round 1 sentence about the `danger` module was wrong, and P24's status now says so. The doc now says no public `hpke` API takes an ephemeral key (`Kem` has only `encap` and `encap_with_rng`; deterministic encapsulation is test code only), and the E2 task lists the three items: a direct `rand_core = "0.10"` dependency of `mailbox_format` with `default-features = false`, a generator that implements `TryRng<Error = Infallible>` and `TryCryptoRng`, and the known-answer test.

### P37 — minor — The 48 KiB limit must be measured on the escaped request

**Where:** change.md:905, 903, OB-48.

**Problem:** A Roym request reaches the mailbox as the one string argument of
`invoke` (the wake manifest shows the shape: `[ "{\"method\":…}" ]`). The
envelopes inside it are JSON with many quotes, and each quote is escaped when
the request is a string value. That adds about 10 to 20 percent. 48 KiB of
request becomes about 55 to 58 KiB of message, plus the sender certificate, the
signature and the HPKE overhead of 48 bytes. This is under 64 KiB but with
little room.

**Fix:** State that the 48 KiB is the size of the request string as sent, not of
the unescaped records, and let E3 measure the real margin (the draft already
plans to measure one `eep` version).

**Status:** Fixed (2e402ac1). Agreed. The 48 KiB is the size of the request string as sent (the escaped argument of `invoke`), and the text says what the escaping and the sealed message add. E3 measures the margin. OB-48 says the same.

## Fix session round 2 — Claude Opus 5.5 (Claude Code), 2026-11-26

Fixes are in `2e402ac1` on `claude/m08e-obligations-change-doc-62dcfb`,
which fast-forwarded to the round 2 review commit `de9bd0f4` first.
All 13 findings, P25 to P37, are fixed. Each was checked against the
code; P27 led to a new fact: the mailbox's `claim` answer already holds
`deposited_at_secs`.

Fixed differently from the proposal, with the reason in the item's
status: P25 (one `why` input instead of a second flag), P27 (option (a);
option (b)'s 24-hour bound does not hold on the issuer's node, where only
the 8-day open check bounds a demand's time), P31 (attribution by
signer, no `claim-lost` state) and P33 (the proposed formula gives 1
paisa for INR; the smallest part is one major unit, `10^exponent` minor
units). P36 also corrects my round 1 status of P24.

Open questions: question 18 is narrowed (P30): the recommended rule now
refuses cancel only when the counterparty receives an `eep-return` and
gives nothing else, and round 1's wider rule is shown as the other
option. Question 16 uses the per-currency smallest part (P33). Question
17's reason says the protection is only as good as
`effective_from_secs` (P32). No new open question. Questions 3, 16, 17
and 18 still wait for the owner.

New OB rows: OB-52 to OB-61, appended; no id was renumbered. New
deviations are under "Added in review round 2".


## Doc review round 3 (fixes check) — Claude Sonnet 5.5 (Claude Code), 2026-11-26

Checked `change.md` at `1d2d9768` on `claude/m08e-obligations-change-doc-62dcfb`
(fixes in `2e402ac1`, statuses in `1d2d9768`). My branch was fast-forwarded to
that tip first and already held my round 2 commit `de9bd0f4`. This round checks
P25 to P37 and reads the text the fixes added: OB-52 to OB-61, the new tables,
and the round 2 deviations.

**Summary:** 11 of P25 to P37 are confirmed fixed. P34 is fixed except for
one point whose replacement is unsound (P39), and P35 is half applied (P40).
The new text also reopens part of P2 (P38). The new findings are P38 to P41: 0
blocker, 2 major, 2 minor. So this file has open items, and it cannot yet say
that every finding is closed.

**Open question 18.** It now matches the race. The race needs three things:
the counterparty is the issuer, it receives an `eep-return`, and its `G` is
empty, so it closes at the first snapshot. The new rule and the new option
text say exactly that. They also give the reason that the other case is safe
(a non-empty `G` closes only after a commitment has moved, and then cancel is
refused with `commitment-moved`). I checked this against the states: it holds.
The wide rule is kept as the second option, described correctly. One wording
detail is in P40. I did not decide questions 3, 16, 17 or 18.

What was checked and found correct:

- **P25.** Confirmed fixed. One input `why` (`deal-ended` or
  `commitment-cancelled`) replaces the second flag, which is simpler than my
  proposal. `deal-ended` frees a confirmed round, the rule "no `ver:<id>:<v+1>`"
  stays, and the drive frees only an unconfirmed round (change.md:460, the
  Release row). OB-52 is the test I asked for. See P38 for how this
  interacts with `expired`.
- **P26.** Confirmed fixed. `obligation.demand { demand, version }` and
  `obligation.split { request, version }` (change.md, Methods table). The order
  is: verify both together, catch-up with a known restore, then `eep-unknown`
  and `not-holder` as error only. Catch-up accepts an EEP with no record at all.
  OB-53 tests both.
- **P27.** Confirmed fixed with option (a), and the code supports it. The
  mailbox's `claim` answer carries `deposited_at_secs` for each message
  (`ClaimedMessage`, [mailbox.rs:198](../../../../crates/core/src/mailbox.rs#L198);
  built at `store/claim.rs:125`), so the puller has the time. E2 only has to pass
  it on. The cited type is `ClaimedMessage` in `core/mailbox.rs`, not
  `ClaimAnswer` in `claim.rs`; this is a small slip. OB-54 tests it. **The
  pushback on option (b) is right in its result, but the reason is wrong.** See
  the next bullet and P40.
- **The 8-day claim.** The draft says the only bound on a demand's signed
  `issued_at_secs` on the issuer's node is "the open check's time-to-live plus
  the skew (8 days)". In the code, `check_sender` bounds the sealed message's
  `sent_at_secs`, not the demand record's `issued_at_secs`
  ([message.rs:440-472](../../../../crates/mailbox_format/src/message.rs#L440)).
  A holder can sign a demand and send it days later. The real bound is the
  demand's own `answer_by_secs = issued_at_secs + 7 days`: after that, the node
  answers `demand-late`. So a holder can back-date a demand by up to about 7
  days, which would cut the issuer's notice to almost nothing if the demand's
  time were used as "reached". The number is 7 days, not 8, and it comes from
  `answer_by_secs`. The conclusion (use the mailbox's time) stands.
- **P28.** Confirmed fixed. The check works for any record R. `P.binding`
  replaces `eep_version`, and a table gives, for each of the five types, its
  signer, its destination and what binds it, its method and its place. OB-55
  has one valid and one changed proof per type.
- **P29.** Confirmed fixed. The sender instance key follows the same time rule
  as records, and a routine `revoke-instance` (`retired`) keeps earlier proofs.
  OB-56 tests both reasons.
- **P30.** Confirmed fixed, and OB-41 has both cases. See P40 for one word.
- **P31.** Confirmed fixed, and I accept the route. Attributing a failure to
  the signer of its `commitment-failure`, with reason `eep-claimed` only ever
  signed by the receiver, needs no new state. A `claim-lost` state would add a
  row to every transition table and its own `other-failed` behaviour, and the
  signer and the reason already tell the two cases apart. The three deviation
  rows (VX-12, the demand carrying a version, and the M08G pass-on) are
  recorded.
- **P32.** Confirmed fixed. `compromised` needs an explicit
  `effective_from_secs`, and `retired` defaults to now. Question 17's reason and
  the countersign paragraph both say the protection is only as good as that
  time. OB-61 tests it.
- **P33.** Confirmed fixed, and **the pushback is right**. `10^max(exponent-2,0)`
  gives 1 paisa for INR (exponent 2), which is not "one major unit". The
  correct value is `10^exponent` minor units: ₹1 = 100 paise, ¥1 = 1, 1 dinar =
  1000 fils (`money::currency_minor_exponent` returns 2, 0 and 3). My formula
  was wrong. A face value under twice that cannot be split. OB-25 now says it
  holds the validator's rules, OB-44 the policy limits, with one test per
  exponent (0, 2, 3).
- **P34.** Five of the six points are confirmed fixed: OB-51 split between E2
  and E3, `not-built` (OB-60), OB-42 reworded, OB-48 split into OB-48, OB-57 and
  OB-58, and the diagram shows `call-failed`. The sixth point, a limit per
  holder, is replaced by "a coded decline is signed once per (EEP, version,
  code)" (OB-59). That replacement is not sound: see P39.
- **P35.** Fixed in the Commitments section and in OB-40 (`RESOLUTION_WINDOW_SECS`
  and `ISSUER_TICK_GRACE_SECS` are used and defined), but two places still say
  "track end plus 7 days": the states table and the round 1 deviation row. See
  P40.
- **P36.** Confirmed fixed. The status of P24 is corrected, and the text now
  says no public `hpke` API takes an ephemeral key (`Kem` has only `encap` and
  `encap_with_rng`; `encap_with_eph` and `encap_det` are test code,
  `hpke-0.15.1/src/kat_tests.rs:29-37`). The E2 task has the direct `rand_core`
  0.10 dependency with `default-features = false`, `TryRng<Error = Infallible>`
  plus `TryCryptoRng`, and the known-answer test.
- **P37.** Confirmed fixed (change.md, Limits). The 48 KiB is the request
  string as sent, and OB-48 says the same.
- **OB-52 to OB-61.** Each is testable as written. OB-57 and OB-58 are now one
  rule each. Every row appears in exactly one slice of the task list.

### P38 — major — A release for `expired` still frees an unconfirmed claim at the quote's expiry

**Where:** change.md:460 (Release: "when `transaction` sees the deal end
`expired`, …"), 462 ("So nothing releases an unconfirmed claim at the quote's
expiry"), the Release row of the write-order table, OB-39; agreements
change.md "Deal and agreement" (`expired` is "computed" by each node's clock).

**Problem:** The text says two opposite things. Line 462 says nothing releases an
unconfirmed claim at the quote's expiry. Line 460 says `transaction` releases it
when it sees the deal end `expired`. In the agreements document, `expired` is
not an event that a node waits for. Each node computes it from its own clock
when `quote_expires_at_secs` passes and it holds no countersigned half signed
before that time. So an issuer that is the counterparty gets `expired` at the
quote's expiry, `transaction` calls `claim-release { why: deal-ended }` at once,
and the unconfirmed claim is freed. That is the case P2 was about. A countersigned
half signed before the expiry may still arrive later (the agreements document
lets it move the deal from `expired` to `agreed`). Now `claim-confirm` takes a
new round if the version is free. If another agreement took it in between, the
formed agreement's `eep-return` ends `failed` by the issuer's own
`commitment-failure`. The holder returned the version in a formed agreement and
it was claimed elsewhere first. That is the "cannot be spent elsewhere" rule of
VX-17 failing for this agreement, and OB-39 does not catch it: the test frees the
claim, then confirm takes it back, and passes.

**Fix:** Pick one rule and write it once:

- For a counterparty that holds an `accepted` row, treat `expired` as a release
  trigger only after the quote's expiry plus the card retry time (30 days), the
  same bound as the drive's safety net. Before that, `expired` frees nothing.
  `not-formed`, `declined` and `cancelled` are certain ends and release at once.
- Or accept the outcome and say so: an `expired` deal releases at expiry, and a
  late countersigned half may then fail the `eep-return` with `eep-claimed`.
  Then change line 462 and the P2 text, and add a test with a competing claim
  between the expiry and the late half.

I recommend the first. It matches what this document already says in line 462.

**Status:** Fixed (f9f65008) with the first option, as recommended. Release at once only on certain ends (`not-formed`, `declined`, `cancelled`, a cancelled `eep-return`). For a claim taken as the counterparty, `expired` releases only after the quote's expiry plus 30 days, the same bound as the drive's safety net. The text adds why this rarely holds the version that long: a writer that files the acceptance after the expiry sends a `not-formed` snapshot with `quote-expired`, which is a certain end. The `why: deal-ended` input, the states table and the round 1 deviation row say the same, and there is a new deviation row against the agreements document's `expired`. New OB-62, with a competing claim between the expiry and the late half.

### P39 — major — A decline signed once per (EEP, version, code) is sent again for a different demand, and it no longer answers that demand

**Where:** change.md:427 (Repeated declines), OB-59 (change.md:177),
`EepDeclinePayload` (change.md:872-873: `answers` names the one demand declined),
the demand states (a decline "was filed").

**Problem:** This replaces my proposal for a limit per holder. A decline carries
`answers: "rec_…"`, the record id of the one demand it declines. OB-59 says a
later demand that hits the same code "gets the stored decline sent again". That
decline's `answers` names the first demand, not this one. The holder's node
matches a decline to a demand by `answers`, so the second demand never reaches
the state `declined`. After 7 days it ends `unanswered`, and the evidence may
read "received, not answered", or "stored, never collected". That counts against
an issuer that did answer. The time can also be wrong: a stored `eep-claimed`
decline may be weeks old, and the claim it states may be gone, so the second
demand would get an old fact. The text also reads as if the issuer never
signs for the same code twice, but a decline for a different holder of the same
EEP and version (after a transfer in M08H) would be skipped as well.

**Fix:** Keep the aim (the node cannot be made to sign without limit) and keep
`answers` true. For example:

- Sign a coded decline for every demand, but allow at most N signed declines
  per (EEP, version) per day (for example 5). Past that, answer in the direct
  reply with an error and sign nothing, and say that an honest holder's evidence
  in that case is its demand and the issuer's error. The 60-call limit per
  caller still applies.
- Or let the decline name more than one demand (`answers` becomes a list). Then a
  stored decline can be extended only by signing again, so this is not cheaper.

Change OB-59 to match, with a test that a second demand gets a decline whose
`answers` names it, and that the N+1th gets an error only.

**Status:** Fixed (f9f65008) with the first option. Every demand that hits a coded decline gets its own signed decline, whose `answers` names it and whose time is the time of this answer. A stored decline is never sent for another demand. At most 5 coded declines are signed per (EEP, version) per day; past that, the direct reply carries an error and nothing is signed. The cap is per (EEP, version), whatever the holder, so it also holds in M08H. OB-59 is rewritten in place with the two tests (a second demand gets a decline naming it; the sixth gets an error only). I kept the OB id, because the row's rule is the same one, corrected; its text marks the change.

### P40 — minor — Wording and leftovers

**Where:** change.md:425 (the stored-time paragraph), 158 (OB-41), 630 (the
table row for `eep-decline` and `eep` versions), 794 (the states table), 1234
(a deviation row).

**Problem:**

- Line 425 gives "8 days" and the open check as the bound on a demand's
  `issued_at_secs`. See the bullet above: the bound is `answer_by_secs`, 7 days.
  Fix the number and the reason.
- OB-41 and the rule say "gives no other commitment". In a two-way set-off the
  counterparty also gives an `eep-return`, so the words read as "the rule does
  not apply". That is the right result (the writer is also an issuer, and its
  own close moves a commitment, so cancel is refused), but the text should say
  "no other commitment than an `eep-return`" and state this case in OB-41.
- The row for an `eep` version sent by `deliver` is subject to the 24-hour rule.
  An old version sent again in answer to a holdings request is older than 24
  hours, so its proof never verifies. This is harmless, because
  acknowledgements are the countersign for versions, but then the row is not
  needed. Remove the row or exempt it.
- The states table (change.md:794) and the deviation row (:1234) still say "track
  end plus 7 days" (P35). Use the two constant names. The states table also lists
  only "the release of a cancelled `eep-return`" as an end of a confirmed claim.
  Add `deal-ended`.

**Fix:** Edit the five places.

**Status:** Fixed (f9f65008). All five places: the stored-time paragraph now gives the bound as `answer_by_secs` (about 7 days), with the reason that the open check bounds the sealed message, not the demand; the rule, OB-41, the open question and the deviation row say "no commitment other than `eep-return` commitments", and OB-41 tests the two-way set-off; the `eep` version is removed from the deposit proof table, because its countersign is the holder's acknowledgement; the states table and the round 1 deviation row use `RESOLUTION_WINDOW_SECS` and `ISSUER_TICK_GRACE_SECS`, and the states table lists both `why` values as ends of a confirmed claim.

### P41 — minor — The stored-time feature needs a named host change and test host

**Where:** change.md:425, E2 task, deviation row for `D-C6-6`.

**Problem:** The text says the delivery caller context "gains `from-mailbox:
option<stored-at-secs>`, which the guest reads with the caller". Today the guest
reads the caller through `caller: func() -> caller-origin`, a variant whose
`verified` arm holds one string
([invocation.wit:14-33](../../../../crates/wit_interfaces/wit/invocation/invocation.wit#L14)).
A new field needs either a new variant arm payload or a new function. It also
touches `AppInvocation::caller` in the dual-build shim, `roym_core::admit::Caller`
and the shared `TestHost`, which the Roym service tests use. The E2 task lists
the feature in one phrase.

**Fix:** Name the WIT shape (for example a new function
`delivery: func() -> option<delivery-info>`, so no existing guest changes), and
add the shim, `admit` and `TestHost` to the E2 task. OB-54's "fake mailbox
caller context" then has a concrete place.

**Status:** Fixed (f9f65008). Agreed, with the proposed shape: a new function `delivery: func() -> option<delivery-info>` in the `invocation` interface, with `delivery-info { mailbox, stored-at-secs }`, so `caller()` and every existing guest stay unchanged. The guest reads it with `roym_core::admit::delivery(host)`. The E2 task lists the WIT, the puller, the dual-build shim's `AppInvocation`, `admit` and a setter on the shared `TestHost`. New OB-63.

## Fix session round 3 — Claude Opus 5.5 (Claude Code), 2026-11-26

Fixes are in `f9f65008` on `claude/m08e-obligations-change-doc-62dcfb`,
which fast-forwarded to the round 3 review commit `271b04e9` first.
P38 to P41 are fixed, and so are the open parts of P34 and P35. Their
statuses (and P27's, for its two slips) have a "Round 3" note. Every
finding P1 to P41 is now closed in the text, except the four that wait
for the owner: P7 (question 18), P11 (question 16), P12 point 1
(question 17) and P21 question 3.

Fixed as proposed: P38 (first option), P39 (first option), P40 and
P41. One choice to note: OB-59 keeps its id and is rewritten in place,
because the row's rule is the same rule, corrected, and its text says
so. All other new rows are appended: OB-62 and OB-63.

Open questions: no new one, and none changed in substance. Question 18's
rule now says "no commitment other than `eep-return` commitments", which
is the same narrow rule in clearer words and names the two-way set-off.


## Doc review round 4 (fixes check) — Claude Sonnet 5.5 (Claude Code), 2026-11-26

Checked `change.md` at `2f5dd5f6` on `claude/m08e-obligations-change-doc-62dcfb`
(fixes in `f9f65008`, statuses in `2f5dd5f6`). My branch was fast-forwarded to
that tip first. This round checks P38 to P41, the open parts of P34 and P35,
and reads only the text that the fixes added.

**Summary:** P38 to P41 are confirmed fixed, and the open parts of P34 and P35
are closed. The new text creates 1 new minor finding, P42. Every finding in this
file is closed, apart from the owner questions (3, 16, 17 and 18) and P42.

What was checked and found correct:

- **P38.** Confirmed fixed. `expired` now releases a claim that this node took
  as the counterparty only when the quote's expiry plus 30 days has passed
  (change.md, Release and `claim-release` rows). `not-formed`, `declined` and
  `cancelled` are named as certain ends and release at once. The text says why:
  each node computes `expired` from its own clock, and a countersigned half
  signed before the expiry can still move the deal to `agreed` (agreements
  change.md, "One way out of an end state"). The sentence "when the writer files
  the acceptance after the expiry, it sends `not-formed` with `quote-expired`"
  matches the agreements document, so in practice a release comes sooner. The
  writer-is-issuer case needs no `expired` rule, because the writer writes the
  `not-formed` snapshot itself. The states table, line 462 and the deviation
  rows now say the same thing. OB-62 tests exactly the case I described: accept,
  move past the expiry, a competing claim, then the late countersign, and the
  competitor gets `eep-claimed`. It is in E4.
- **P39.** Confirmed fixed. Every demand that hits a coded decline gets its own
  signed decline, and its `answers` names that demand and its time is the time
  of this answer. At most 5 coded declines are signed per (EEP, version) per
  day. Past that, the demand gets an error in the direct reply and nothing is
  signed (OB-59). A non-holder cannot use up the 5, because `not-holder` and
  `eep-unknown` are error only. On the mailbox path the error ends as an unsigned
  `rejected(call_failed)`, which the "No answer" table already says is not counted
  against the issuer. So an honest holder is not harmed.
- **P34 and P35.** Closed. OB-59 is the sound version of P34's sixth point. The
  states table and the deviation row now use `RESOLUTION_WINDOW_SECS` and
  `ISSUER_TICK_GRACE_SECS`, and the states table lists `why: deal-ended` and
  `why: commitment-cancelled` as ends of a confirmed claim.
- **P40.** Confirmed fixed, all five. The stored-time paragraph now says the open
  check bounds the sealed message's send time and not the demand's own time, and
  that the real bound is `answer_by_secs` (about 7 days). OB-41 and the rule say
  "no commitment other than `eep-return` commitments", name the two-way set-off,
  and OB-41 has three cases. The `eep` version row is gone from the proof table
  (the countersign table never listed it). The states table and the deviation
  row are updated.
- **P41.** Confirmed fixed. `invocation.delivery()` is a new function with a
  `delivery-info` record (`mailbox`, `stored-at-secs`) that answers `none` for
  every call that did not come from a mailbox. A new function in the same
  interface leaves `caller()` and every existing guest unchanged, which is the
  claim the text makes. The E2 task now names the WIT, the puller, the
  `AppInvocation` shim, `roym_core::admit::delivery` and a `TestHost` setter,
  and OB-63 tests it.
- **OB-59 rewritten in place.** This is acceptable. The rule "ids are never
  renumbered" keeps references stable: a finding, a task or a deviation that
  says "OB-59" must still point at the same rule. The corrected row is the same
  rule (what a repeated demand gets), the id is unchanged, and the row says
  "(Changed in review round 3, P39)". This document is still a draft with no
  built tests, so no test file names OB-59 yet. Earlier rounds did the same for
  OB-6, OB-13, OB-14, OB-19, OB-21, OB-25, OB-40, OB-41, OB-42, OB-44 and OB-48.
  I would add a new id only when a row changes what it tests, for example if
  OB-59 were split in two. The older status lines of P34 in this file still
  describe the first OB-59 ("signed once per (EEP, version, code)"). They stay as
  history, and the round 3 note replaces them.
- **Open question 18.** Still matches the race, now with the clearer words "no
  commitment other than `eep-return` commitments", which includes the two-way
  set-off. I did not decide it.

### P42 — minor — The "per day" window of OB-59 is not defined

**Where:** change.md, "Repeated declines" and OB-59 ("at most 5 coded declines
are signed per (EEP, version) per day"; test: "the sixth in one day gets an
error only"). The same gap is in OB-42, OB-57 and OB-58 ("an hour").

**Problem:** A day or an hour can be a fixed bucket (`floor(now / 86400)`) or a
rolling window (the last 86 400 seconds). The two give different answers at the
edge: a fixed bucket allows 10 declines in two minutes across midnight, and a
rolling window does not. A test cannot be written without the choice, and the
counter row differs (one row per bucket, or a list of times). The counter is a
stored row, which OB-42 already allows ("one counter per hour").

**Fix:** Say once, in the Limits list, that every "per hour" and "per day" limit
in this document uses a fixed bucket of `floor(now / 3600)` or
`floor(now / 86400)` seconds, counted on the receiving node's clock, with one
counter row per key and bucket. Say that the doubled burst at a bucket edge is
accepted. Add the boundary case to OB-59's test.

**Status:** Fixed (08e80be3). Agreed, as proposed. The Limits list says once that every per-hour and per-day limit (OB-42, OB-57, OB-58, OB-59) uses a fixed bucket on the receiving node's clock, with one counter row per key and bucket, and that the doubled burst at a bucket edge is accepted. OB-59's test adds the bucket-edge case.

## Fix session round 4 — Claude Opus 5.5 (Claude Code), 2026-11-26

The fix is in `08e80be3` on `claude/m08e-obligations-change-doc-62dcfb`,
which fast-forwarded to the round 4 review commit `30bf777b` first. P42 is
fixed as proposed. No open question changed. Every finding P1 to P42 is
closed, except the four that wait for the owner (questions 3, 16, 17, 18).


## Doc review round 5 (fixes check) — Claude Sonnet 5.5 (Claude Code), 2026-11-26

Checked `change.md` at `ab5ae3c9` on `claude/m08e-obligations-change-doc-62dcfb`
(fix in `08e80be3`, status in `ab5ae3c9`). My branch was fast-forwarded to that
tip first. This round checks P42 and reads only the changed text.

**Summary:** P42 is confirmed fixed. The changed text creates 1 new minor
finding, P43. So this file is not yet closed.

- **P42.** Confirmed fixed. The Limits list now has one bullet, "How limits
  count" (change.md:948), that says every "per hour" and "per day" limit uses a
  fixed bucket, `floor(now / 3600)` or `floor(now / 86400)`, on the receiving
  node's own clock, with one counter row per key and bucket. It names OB-42,
  OB-57, OB-58 and OB-59, says that a rolling window is not used, and accepts a
  burst of up to twice the limit at a bucket edge. I searched the document for
  every limit with a time unit: OB-42 and the Methods bullet (100 an hour,
  node-wide), OB-57 and its bullet (60 an hour per caller), OB-58 and its bullet
  (one holdings answer per holder per hour), the one-per-hour counter of the
  automatic checks, and OB-59 (5 per day). All of them are covered by that
  bullet, and none is left with another definition.
- **Testability.** OB-42, OB-57, OB-58 and OB-59 can be tested as written. A
  service test has a controllable clock (see "Kinds of test"), so a test can fill
  a bucket and step over its edge. OB-59 now says exactly that: a second demand
  gets a decline naming it, the sixth in one bucket gets an error only, and
  after `floor(now / 86400)` changes the next demand is signed again. OB-57 and
  OB-58 say only "Service", but their window is now defined, so the edge case
  follows from the bullet.

### P43 — minor — The counter rows of the limits are never removed

**Where:** change.md:948 ("one counter row per key and bucket, for example
`count:<key>:<bucket>`"), OB-57.

**Problem:** A fixed bucket needs one row per key and bucket. Nothing says when
an old row goes. For OB-58 and OB-59 the number of keys is bounded by the
holders and the EEPs the node knows. For OB-57 the key is the caller DID, and a
caller DID costs nothing (the reason given for the node-wide limit at
change.md:951). Each new DID that makes one call adds a row, and the 60-call
limit never stops it, because each DID stays under the limit. So the number of
rows grows with the number of distinct callers for as long as the node runs.
The rest of the design says "no row is ever deleted" only for claims and the
event log, which need it. These counters do not.

**Fix:** Say that `obligation.drive` deletes counter rows older than the
current bucket (one bucket back is enough), in a bounded number per run, as
`transaction.drive` bounds its work. Add one case to OB-57: a row from an old
bucket is gone after the next drive.

**Status:** Fixed (0500d51f). Agreed, as proposed, plus one more bound. `obligation.drive` deletes every counter row of a bucket older than the current one, at most 500 rows per run (OB-64, with the old-bucket case). Deleting old buckets alone still lets one hour hold a row per fresh caller DID, so a bucket holds at most 10,000 caller-DID rows, and a new caller in a full bucket gets the rate-limit error and makes no row (OB-65). Counters live in their own collection, `counters`.

## Fix session round 5 — Claude Opus 5.5 (Claude Code), 2026-11-26

The fix is in `0500d51f` on `claude/m08e-obligations-change-doc-62dcfb`, which
fast-forwarded to the round 5 review commit `0d241311` first. P43 is fixed,
with one extra bound (a cap of caller-DID rows per bucket). Every finding
P1 to P43 is closed, except the four that wait for the owner (questions 3,
16, 17, 18). No open question changed.

**The check of every row type.** A new section, "Rows that grow, and their
cleanup", lists every row type with what bounds it or what removes it. What
the check found:

- **Counter rows:** had no cleanup (P43). Now deleted by bucket, and capped
  per bucket for caller DIDs. A holdings request from someone who holds no
  live EEP of this issuer now makes no counter row.
- **`out:`/`sent:` rows:** had no cleanup. Now deleted 1 day after `sent:`
  exists, because the proxy outbox owns the retries.
- **Issuer-side demand rows:** had no cleanup. Now deleted 30 days after a
  final state. The holder keeps the evidence.
- **Coded decline rows:** capped per day, but kept for ever, so they grew
  with time. Now deleted 30 days after the demand's `answer_by_secs`. A
  person's decline is kept.
- **`eep_log`:** append-only, and coded declines would have added up to 5
  entries per EEP version per day for ever. Coded declines, and the demands
  they answer, now make no log entry. This is a deviation from VX-45,
  recorded.
- **Bounded already, kept:** versions and forks (only the issuer's own
  signatures, splits limited); claim, free, confirmed and key rows (only
  agreements this node signs; they are the fence); split `req:` rows (one
  per version); restore rows; the holder's held, ack and demand rows and
  proofs (only accepted records, one open demand per version); limit
  settings; the router's deposit status rows (outbox lifetime plus 14 days).
- **Junk wire calls and junk deliveries:** make no row beyond the counters
  (OB-42, OB-43).

New OB rows: OB-64 and OB-65 (E3), OB-66 (E4). Two deviation rows are
under "Added in review round 5".

## Owner decisions, 2026-11-26

Recorded by Claude Opus 5.5 (Claude Code). The owner's words: "I agree to the 4 recommendations. Plus for 13, the mailbox criteria provides limited benefit anyways. The issuer can later drop the mailbox, mailbox owner could drop the receiver, etc. so I am ok to not enforce mailbox, or maybe just a warning."

**Accepted as recommended.**

- Question 3: option A in M08E. Option C (a signed "not received" half) is decided in M08G, together with the agreements document's open question 15. (P21)
- Question 16: the node splits automatically inside the limits and declines above them with `split-limit`. (P11)
- Question 17: a third party counts an acknowledgement at full strength only with a third-party `stored` time. (P12 point 1)
- Question 18: the narrow cancel rule. (P7)

Each is marked "Decided 2026-11-26, owner" in the change doc, and every "pending open question N" mark is removed from the design text, the OB rows and the deviations.

**Question 13 reversed.** `obligation` may run without a mailbox. What changed in the change doc:

- **Where it runs:** the operator chooses the mailbox at deploy, as for any public service. The deploy no longer fails without one.
- **New section "An issuer or holder with no mailbox":** every call goes direct; a demand waits in the holder's own outbox and arrives only when both nodes are online at the same time; the "no answer" evidence has strength "none" for a third party; acknowledgements have no third-party time, so by question 17 a third party never counts them at full strength; a demand that went direct has no countersign. It also covers a holder with no mailbox, and an issuer that drops its mailbox later.
- **A code fact this found:** the proxy outbox ends a call to a receiver with no mailbox after its attempt budget, about 10 hours (54 attempts, backoff capped at 15 minutes). Without a change, a demand to an issuer offline for longer would be lost. The send path gains a "retry until" `enqueue` option (E2): retry until `answer_by_secs` for a demand, 30 days for other records. A retry past the receiver's dedup window may run twice, which is harmless because every wire method is idempotent.
- **Warning (recommendation):** both places. `roymctl svc deploy` and `app deploy` warn for any public service that lists `mailbox_methods` and has no mailbox (a generic rule). The holder's Hub warns on the issuer's EEPs and on the demand screen, from a new `receiver_mailbox` field of the deposit status read. A warning on the issuer's own wallet, and one before accepting an `eep-issue`, are left out: they need a read of a service record's mailbox that no guest has today. Backlog.
- **"No answer" table and OB-23:** two new levels, "received by the issuer's node, no proof" and "could not reach the issuer" (not counted against the issuer).
- **OB rows:** OB-17 is scoped to an issuer with a mailbox. OB-23 gains the two levels. New OB-67 (deploy warning), OB-68 (retry until `answer_by_secs`), OB-69 (Hub warning), OB-70 (a proof made before the mailbox was dropped still verifies).
- **States:** no new state. A demand to an issuer with no mailbox never reaches `deposited` or `call-failed`.
- **VX-15 does not hold as written.** It holds only for an issuer with a mailbox. This is in `## Deviations` under "Added by the owner's decisions, 2026-11-26", with three more rows (VX-49 evidence, the acknowledgement rule, the outbox attempt budget).
- **New open question 19:** two ways to give back some evidence without a mailbox (a deposit to any mailbox only for a timestamp; a signed "received" receipt in the direct reply). Recommendation: neither in M08E.

**For the owner to look at again.**

- A redemption demand to an issuer with no mailbox works only when both nodes are online at the same time before the 7-day notice ends. Two phones may never overlap. Redemption inside a conversation still works.
- "Stored, never collected" reads the same whether the issuer dropped its mailbox or the mailbox operator dropped the issuer's queue.

## Doc review round 6 — Claude Sonnet 5.5 (Claude Code), 2026-11-26

Checked `change.md` at `82ad0464` on `claude/m08e-obligations-change-doc-62dcfb`
(P43 fix in `0500d51f`, its status in `215bb668`, owner decisions in
`82ad0464`). My branch was fast-forwarded to that tip first. This round checks
P43 and the whole-document check of rows that grow, the four owner decisions
(questions 3, 16, 17, 18), and the reversal of question 13 through the whole
document. I did not re-decide any of them.

**Summary:** P43 is confirmed fixed, with one side effect (P45). The four
decisions are marked and applied. The reversal of question 13 is followed
through most of the document and is correct against the proxy outbox code, but
it leaves 4 new findings, P44 to P47: 0 blocker, 2 major, 2 minor. So this file
has open items.

What was checked and found correct:

- **P43 and the check of every row type.** Confirmed. The new section "Rows that
  grow, and their cleanup" (change.md:807-826) lists every row type with who can
  make it and what bounds or removes it. Counter rows are deleted by bucket
  (OB-64). Old `out:`/`sent:` pairs, issuer-side demand rows and coded decline
  rows are deleted (OB-66). Fence rows (`ver:`, `claim:`, `free:`, `confirmed:`,
  `key:`) are kept on purpose, with the reason that deleting them would reopen
  the race. I went through the doc for a row type that is missing: the router's
  deposit status rows, the restore rows, the holder's rows and limit settings are
  all listed, and the `eep_log` is bounded because coded declines make no entry
  (a deviation from VX-45, recorded under "Added in review round 5"). I found no
  missing row type. See P45 for a side effect of the cap in OB-65.
- **Questions 3, 16, 17 and 18.** Each is marked "Decided 2026-11-26, owner:
  as recommended" (question 3 gives option A for M08E and sends option C to
  M08G with the agreements document's question 15). I searched the whole file
  for "pending": the word is left only as the state name `pending` in the
  deposit status read (change.md:226, 583). The marks "pending open question N"
  are gone from the design text, OB-41 and OB-44, and the deviations. The reason
  lines of questions 17 and 18 still say "so the owner decides", followed by the
  decided line. That reads as history and is fine.
- **The outbox claim, checked against the code.** Correct. The default attempt
  budget is 54 (`default_supervisor_queue_max_attempts`,
  [roles.rs:130](../../../../crates/core/src/config/roles.rs#L130)), the backoff
  starts at 100 ms, doubles, and stops at 900 s (`:137`). The doubling reaches the
  ceiling after 14 steps (about 27 minutes in all), and the other 40 attempts
  wait 15 minutes each, so the total is about 10.5 hours: "about 10 hours" is
  right. A call to a receiver with no mailbox ends then, and only a call to a
  receiver with a mailbox can reach the row age limit of 30 days
  (`MAX_ROW_AGE_MS`,
  [proxy_outbox.rs:55](../../../../crates/router/src/proxy_outbox.rs#L55);
  `settle_pending`,
  [outbox_forwarding.rs:133-138](../../../../crates/router/src/proxy/outbox_forwarding.rs#L133)).
  The receiver's dedup window is the retry window plus one visibility timeout
  (`DedupConfig::derive`,
  [dedup.rs:127-134](../../../../crates/async_queue/src/dedup.rs#L127)), so a
  retry past it can run twice. The doc's answer, that every wire method is
  idempotent by its own key, holds for each method: `demand` stores by record
  id, `decline:<demand>` exists, `acknowledge` and `deliver` are keyed by record
  ids, and a repeated holdings answer only sends the same records again.
- **"Retry until" and the new levels.** The option is a real need (without it a
  demand to an issuer offline for more than 10 hours is lost) and is placed in E2.
  The two new "No answer" levels are right, and "could not reach the issuer" is
  never counted against the issuer, in the table, in OB-23 and in the Hub text.
  OB-17 is scoped to an issuer with a mailbox, and OB-68 covers the other case.
  OB-23, OB-68 and OB-70 can be tested as written. OB-67 and OB-69 cannot: see
  P44 and P47.
- **Question 17 with no mailbox.** Correct. A holder's acknowledgement goes to the
  issuer's mailbox. So an issuer with no mailbox gives no third-party time for any
  of its holders' acknowledgements, and a holder with no mailbox does not change
  this. The "A holder with no mailbox" paragraph says the issuer's declines
  wait in the issuer's outbox, and that the holder's acknowledgement of a decline
  still counts, which is right if the issuer has a mailbox.
- **The VX-15 deviation rows.** Four rows are under "Added by the owner's
  decisions" (VX-15, VX-49 evidence, the acknowledgement rule, the outbox
  attempt budget). Together with the facts rows (change.md:226-227) they cover
  every change the reversal makes in the design text.

### P44 — major — "Deploying with no mailbox succeeds" is false today, and the change it needs is not listed

**Where:** change.md:188 (OB-67), 701 (the deploy warning), 1007, 1278 (E3), and
the facts row at :227; `crates/app_orchestration/src/compiler.rs:174-177`.

**Problem:** OB-67 says deploying `obligation` with no mailbox succeeds and only
prints a warning. But the manifest compiler refuses exactly this: "A service
lists `mailbox_methods` only with a mailbox" (`check_mailbox_methods`, which
pushes the error `'<name>' lists mailbox_methods but has no mailbox`,
[compiler.rs:167-177](../../../../crates/app_orchestration/src/compiler.rs#L167)).
The design needs `obligation` to list `syneroym-roym:obligation/api@0.1.0#invoke`
in `mailbox_methods` (change.md:1007), and the manifest `roym.toml` is static,
with the mailbox chosen only at deploy (service mailbox change, K-3). So the
first deploy of the Roym app without a mailbox fails at the compile step, with
this error. The rule comes from `D-C6-5` ("only with a mailbox"). The facts row
at :227 cites K-3, `D-C7-6`, `D-C5-2` and `D-C6-10` as if a public service
without a mailbox already works, and says nothing about this check. E3 lists "the
deploy warning" but not the change of the compiler. The `roymctl svc deploy
--mailbox-method` path and the SDK mapper (`crates/sdk/src/mapper.rs:404`) must
be checked for the same rule.

**Fix:** Say plainly that the compiler's error becomes a warning (or is removed)
for a service that lists `mailbox_methods` and has no mailbox, and that the
substrate and `svc deploy` paths are checked for the same rule. Add it to the
facts table as a code fact, to the E3 task, and as a deviation from the service
mailbox change (`D-C6-5`). OB-67 then tests the compiler: an app with
`mailbox_methods` and no mailbox compiles with one warning.

**Status:** Fixed. Agreed, checked in the code. The refusal is in `check_mailbox_methods`, called from `validate_plan_member_settings`, which runs in both `compile` and the supervisor's `submit`. `roymctl app deploy` applies `--mailbox` to the manifest before `compile`, so only a deploy with no mailbox at all fails. Nothing else depends on the refusal: the SDK mapper sends the methods only inside `MailboxCredentials`, which exist only with a mailbox key (`mapper.rs:402-406`), and no Roym manifest lists `mailbox_methods` today. The one test that expects the refusal (`compiler/tests/member_settings.rs`) changes. E3 removes the refusal from `validate_plan_member_settings` (both paths), and `app deploy` warns. `roymctl svc deploy` keeps "--mailbox-method needs --mailbox": there the operator types the methods for one service, so it is a usage error, and Roym is not deployed that way. So I chose "removed" with a warning in `app deploy`, not a compiler warning, because `compile` has no warning channel. New facts row, E3 task, OB-67 rewritten (compiler, plan check, `app deploy`), and a deviation from `D-C6-5` under "Added in review round 6".

### P45 — major — The cap of caller rows lets 10,000 false callers block every new caller for an hour

**Where:** change.md:813 (counter rows), OB-65 (change.md, "Added in review round
5").

**Problem:** The fix for P43 says that inside one hour bucket at most 10,000
caller-DID counter rows exist, and "a call from a caller with no row in a full
bucket gets the rate-limit error and makes no row". The caller DID costs
nothing: any key can certify itself as a master (service mailbox change,
`D-C5-22`), and every call through a mailbox arrives with such a verified DID.
An attacker who makes 10,000 calls from 10,000 fresh DIDs (about 3 a second)
fills the bucket. For the rest of the hour, every caller that has no row yet is
refused. That is every holder who contacts this node for the first time, which
is the case VX-15 exists for ("a holder who never talked to the issuer"). The
cost to the attacker is low, and the harm repeats each hour.

**Fix:** Do not refuse a new caller because the bucket is full. Use a counter
table of fixed size instead of one row per caller: for example 4,096 slots per
bucket, with the slot chosen by a hash of the caller DID. Two callers may then
share a slot, which makes the 60-call limit slightly stricter for them, but no
caller is ever refused for being new, and the storage is bounded without a
cap on callers. Change OB-65 to test that a full table still answers a new
caller, and OB-57 for a shared slot.

**Status:** Fixed, as proposed, with one addition. 4,096 slots per hour bucket. The slot is a keyed hash, HMAC-SHA256 with a 32-byte node salt that `obligation` keeps in its data, so a caller cannot choose another caller's slot. With a plain hash an attacker could pick DIDs that land in one victim's slot and lock that holder out with 60 calls. With the salt, blocking one honest caller needs every slot full, about 245,000 calls an hour, which the doc names as a flood that no per-caller limit stops. OB-57 tests a shared slot, OB-65 tests that a new caller is accepted after 10,000 callers, and the rows table says at most 4,096 rows per bucket.

### P46 — minor — A mailbox that the issuer drops does not leave a demand "never collected"

**Where:** change.md:697 ("When the issuer drops its mailbox later"), OB-70, the
"No answer" table (rows 4 and 5).

**Problem:** The text says a demand still waiting in the dropped mailbox "is
never collected", so the level reads "stored, never collected". In the code, an
`unregister` turns every message of the queue into an `Expired` receipt
(`unregister`,
[queue.rs:126-150](../../../../crates/mailbox/src/store/queue.rs#L126)). The
sender's router treats an `Expired` receipt as one that does not verify
(`judge`,
[poll.rs:108-121](../../../../crates/router/src/proxy/mailbox/poll.rs#L108): the
`verify_signed` error becomes `retry`), and the outbox then goes back to direct
attempts. The issuer's record now names no mailbox, and "retry until" keeps the
call alive until `answer_by_secs`. So the same demand can be delivered directly
when both nodes are online. The holder then has a `stored` receipt, an `expired`
one, and a successful direct call. The table has no rule for this mix: row 4
("stored … or an `expired` one") would still read "never collected", and row 5
says a direct delivery has strength "none". The first is wrong, because the
issuer did receive it.

**Fix:** Say what the router does after an `Expired` receipt, and add the order of
precedence: a later successful direct delivery replaces "stored, never
collected" by the row for a direct delivery (row 5). Add this case to OB-70
(deposit, drop the mailbox, bring both nodes online, check the level).

**Status:** Fixed. Agreed, checked in the code: `unregister` (`crates/mailbox/src/store/queue.rs`) writes `Expired` for each queued message, and `judge` (`crates/router/src/proxy/mailbox/poll.rs`) answers "retry" when `verify_signed` refuses it, so the outbox goes back to direct attempts, and "retry until" keeps the call alive to `answer_by_secs`. The "drops its mailbox" paragraph now says this. The "No answer" table has an order: the first row that applies, from the top, sets the level, and row 4 now says "and no later direct delivery". So a direct delivery after an `expired` receipt reads "received by the issuer's node, no proof". I added one limit: a holder can show a third party only the deposit proof and hide the direct delivery, and nothing the issuer holds corrects that. OB-70 covers both outcomes (online in time, and the issuer kept offline).

### P47 — minor — `receiver_mailbox` cannot tell "no mailbox" from "record not read"

**Where:** change.md:583 ("`receiver_mailbox`, or none"), 702, OB-69.

**Problem:** The warning "this issuer has no mailbox" is shown when the
`receiver_mailbox` of the last call is none. A call can fail before the router
reads the issuer's service record (the record cannot be fetched, or it is
expired). The status read has no mailbox then, too. The holder's Hub would tell
the holder that an issuer has no mailbox when the router only could not find the
record. OB-69 tests only the case "none".

**Fix:** Give the field three values: the mailbox DID, "none" (a record that was
read and names no mailbox), and "unknown" (no record was read). The warning shows
only for "none". Add the case "unknown shows no warning" to OB-69.

**Status:** Fixed, as proposed. `receiver_mailbox` is the mailbox DID, `none` (a valid record read, naming no mailbox) or `unknown` (no valid record read). The warning shows only after a `none`, and an `unknown` leaves the shown state unchanged. OB-69 tests each value and `none` then `unknown`, and E2 gains a router test that a failed lookup gives `unknown`.

## Fix session round 6 — Claude Opus 5.5 (Claude Code), 2026-11-26

Fast-forwarded to the review commit `15ea0f32`. All four findings are fixed in
`change.md`. No owner question is new.

- **P44:** checked in the code. The compiler and the supervisor's plan check
  share the refusal. E3 removes it; `app deploy` warns; `svc deploy` keeps its
  own usage refusal. Nothing at runtime depends on it. New facts row, E3 task,
  OB-67 rewritten, deviation from `D-C6-5`.
- **P45:** a fixed table of 4,096 slots per hour bucket, chosen by a salted
  HMAC of the caller DID, so a caller cannot aim at another caller's slot.
  OB-57 and OB-65 rewritten.
- **P46:** checked in the code. A dropped mailbox gives `Expired`, the sender
  goes back to direct attempts, and "retry until" can still deliver. The "No
  answer" table now has an order of rows, and OB-70 covers both outcomes.
- **P47:** `receiver_mailbox` has three values (DID, `none`, `unknown`); the
  warning shows only after `none`. OB-69 rewritten.

OB ids are unchanged: OB-57, OB-65, OB-67, OB-69 and OB-70 are changed in
place, each with a "(Changed in review round 6, Pn.)" note. No new OB row.

## Doc review round 7 (fixes check) — Claude Sonnet 5.5 (Claude Code), 2026-11-26

Checked `change.md` at `e8baf3bb` on `claude/m08e-obligations-change-doc-62dcfb`,
directly on top of my round 6 commit `15ea0f32`. My branch was fast-forwarded to
it first. This round checks P44 to P47 against the code and reads only the text
that the fixes changed.

**Summary:** P44 to P47 are confirmed fixed. The changed text creates 1 new
minor finding, P48. So this file has one open item.

- **P44.** Confirmed fixed, and the claim that nothing else depends on the
  refusal holds.
  - The refusal is `check_mailbox_methods`, called from
    `validate_plan_member_settings`
    ([compiler.rs:138-150](../../../../crates/app_orchestration/src/compiler.rs#L138)).
    That function runs in `compile` (`compiler.rs:52`) and in the supervisor's
    `submit` ([submit.rs:340](../../../../crates/app_supervisor/src/service/verbs/submit.rs#L340)).
    These are its only two callers, so removing the refusal there covers both
    paths, as the status says.
  - The plan's `mailbox_methods` is read in four places: the compiler (the check
    itself and the copy into the plan), `refuse_reserved_mailbox_methods` (it
    checks only names), and the SDK mapper
    ([mapper.rs:402-406](../../../../crates/sdk/src/mapper.rs#L402)). The mapper
    sends the methods only inside `MailboxCredentials`, and it builds those only
    when a mailbox key exists for the service. A key is made only when the service
    has a mailbox (`member_mailbox`, `None => Ok(None)`,
    [certify.rs:207-208](../../../../crates/sdk/src/deploy/certify.rs#L207), and the
    insert at `:296`). So a listed method with no mailbox never reaches the
    substrate, and it has no effect, as the new text says. If an operator adds a
    mailbox in a later redeploy, the methods start to count, which is right.
  - `roymctl app deploy` applies the mailbox options to the manifest before
    `compile` (`apply_mailbox_overrides`,
    [deploy.rs:646](../../../../apps/roymctl/src/commands/app/deploy.rs#L646)), so a
    deploy that gives a mailbox is not affected. `svc deploy` keeps its own
    refusal ([deploy.rs:105](../../../../apps/roymctl/src/commands/svc/deploy.rs#L105),
    tested at `svc/tests.rs:643`). The one test that expects the compiler's
    refusal is `mailbox_methods_without_a_mailbox_are_refused`
    (`compiler/tests/member_settings.rs:137-141`), and OB-67 says it changes. No
    `.toml` manifest in the repository lists `mailbox_methods` today, so no
    existing manifest changes meaning.
  - The deviation from `D-C6-5` is under "Added in review round 6", the facts
    table has the new row, and E3 names the removal of the refusal and of its
    test. One small point: the supervisor's `submit` gets no warning, only
    `roymctl app deploy` does. That is acceptable, because the warning is for
    the operator, and a client that skips `roymctl` is outside what the draft
    designs.
- **P45.** Confirmed fixed. The slot is the first 2 bytes of
  HMAC-SHA256(node salt, caller DID) modulo 4,096. Two bytes give 65,536 values,
  which divide evenly by 4,096, so the slots are not biased. The salt is secret
  and kept in `obligation`'s data, so a caller cannot aim at another caller's
  slot, and the draft is right that a plain hash would let an attacker lock out
  one holder with 60 calls. A new caller is never refused for being new, which
  was the harm of P45. There are at most 4,096 rows per bucket. The figure "about
  245,000 calls an hour" is 4,096 × 60. It is a lower bound: an attacker cannot
  choose slots, so random callers need more calls to fill every slot with 60
  (about 1.5 times as many, by the usual count for filling every bin). The order
  of magnitude is right, so the text may keep it. OB-57 (two callers sharing a
  slot, with a test salt) and OB-65 (a new caller accepted after 10,000) test it.
- **P46.** Confirmed fixed. "The first row that applies, from the top, sets the
  level", and row 4 now ends "and no later direct delivery". A case with a
  `stored` receipt, an `expired` one and a later direct delivery now falls to
  row 5, "received by the issuer's node, no proof". The text is right about the
  code: `unregister` writes `Expired` for each queued message
  ([queue.rs:138-148](../../../../crates/mailbox/src/store/queue.rs#L138)), and
  `judge` turns a receipt that does not verify into `retry`
  ([poll.rs:108-121](../../../../crates/router/src/proxy/mailbox/poll.rs#L108)), so
  the outbox goes back to direct attempts. The added limit is correct and honest:
  a holder can show a third party only the deposit proof, and nothing that the
  issuer holds can correct that. OB-70 tests both outcomes (online in time, and
  the issuer kept offline).
- **P47.** Confirmed fixed. `receiver_mailbox` has three values: the mailbox DID,
  `none` (a valid record that names no mailbox) and `unknown` (no valid record
  was read, for example a failed lookup or an expired record). The warning shows
  only after `none`. OB-69 has one case per value and the sequence `none` then
  `unknown`, and the E2 task has the router test that a failed lookup gives
  `unknown`. See P48.
- **The five rows changed in place** (OB-57, OB-65, OB-67, OB-69 and OB-70).
  Acceptable, for the same reason as OB-59 in round 4: each keeps its id and its
  rule, each carries "(Changed in review round 6, Pn.)", and no test names them
  yet. The two rows that are mostly new text (OB-65 and OB-67) still test the
  same rule as before.

### P48 — minor — "The last call that read a record" needs a stored value

**Where:** change.md, OB-69 ("A later call with `unknown` leaves the shown state
as it was") and the Hub bullet under "Where the warning appears" ("the warning
shows only when the last call that read a record got `none`").

**Problem:** The warning depends on the last known value of an issuer's
`receiver_mailbox`. But the deposit status read keeps its rows only for the life
of the outbox row plus 14 days (change.md, "The send path"). After that, nothing
holds the value. A holder that has made no call to that issuer for a month, or
whose last calls all gave `unknown`, would lose the warning without any change in
the issuer. Nothing says where "the shown state" is kept, or when it is written.
`obligation.drive` already copies each new proof from the status read into its
own data, so it is the natural place.

**Fix:** Say that `obligation.drive` writes the value to a row for the issuer
(`mailbox_of:<issuer>`, the latest `none` or DID, with the time) whenever a status
read gives a value other than `unknown`, and that the Hub reads that row. Add the
case "no call for longer than the status rows are kept; the warning stays" to
OB-69.

**Status:** Fixed, as proposed. `obligation.drive` writes `mailbox_of:<issuer>` (the mailbox DID or `none`, with the time of the read) whenever a status read gives a value other than `unknown`, and the Hub reads that row. OB-69 has the case where the status rows are gone and the warning stays. The row is in "Rows that grow, and their cleanup": one per issuer of a held version, overwritten, kept as the versions are.

## Fix session round 7 — Claude Opus 5.5 (Claude Code), 2026-11-26

Fast-forwarded to `f5765f41`. P48 is fixed: a per-issuer row
`mailbox_of:<issuer>` holds the last known mailbox value, written by
`obligation.drive` and read by the Hub. OB-69 is changed in place, and the row
is listed in "Rows that grow, and their cleanup". No new OB row and no owner
question.

## Doc review round 8 (fixes check) — Claude Sonnet 5.5 (Claude Code), 2026-11-26

Checked `change.md` at `1fb9caa3` on `claude/m08e-obligations-change-doc-62dcfb`,
directly on top of my round 7 commit `f5765f41`. My branch was fast-forwarded to
it first. This round checks only P48 and the text that the fix changed.

**Summary:** P48 is confirmed fixed. The changed text has no new finding.

**Every finding in this file is closed.**

- **P48.** Confirmed fixed. Each time a deposit status read gives a value other
  than `unknown`, `obligation.drive` writes it, with the time of the read, to the
  row `mailbox_of:<issuer>` (change.md, the Hub bullet under "Where the warning
  appears"). The Hub reads that row and shows the warning only when it says
  `none`. A value of `unknown` writes nothing, so a failed lookup never shows a
  false warning, and the row outlives the router's status rows, which is the gap
  that P48 named. A later DID overwrites a `none`, so the warning clears when the
  issuer adds a mailbox. OB-69 now names the row and has the case where the
  status rows are gone and the warning stays, so it can be tested as written.
- **The cleanup entry.** Confirmed. "Rows that grow, and their cleanup" has a new
  line for `mailbox_of:<issuer>` in the `held` collection. Only this node can
  make it, from its own status reads. There is one row per issuer of an EEP
  version this node holds, and it is overwritten, not added again, so it is
  bounded by the issuers the holder deals with. It is kept for as long as those
  versions are kept. A stranger cannot raise the number of these rows, which is
  the test that section sets for a row type.

## E0 refresh — DeepSeek V4.1 Flash, 2026-12-07

This is not a review round and has no findings. It is the map for the confirm
round: it says what E0 changed in [change.md](change.md) and why. The
[E0 plan](../../milestones/M08E-eeps/slice-e0-implementation-plan.md) items
D-E0-1 to D-E0-10 are the source of each change, and section 4 of that plan
lists every design change.

The change was made on `docs/m08e-e0-obligations-refresh` against `main` at
`c0aac765`. `git log c0aac765..origin/main -- docs/planning/changes/roym-obligations/`
printed nothing before the work started, so the document had not changed on
`main` since the plan was written.

By heading of the document:

- **Facts checked in the code:** the header now says the facts were checked on
  `main` at `c0aac765` (2026-12-07). Six rows change: the `hpke` version,
  `admit` with two wire tables, the card count with widgets as chat messages,
  the offering payload, `Price` with variants, and the `rand_core` version.
  Five rows are added under "*Refreshed in E0:*": the deal's single
  `terms.intent_id`, the `eep` entry, IN-1's ban on the old record word, the
  `catalog` list items, and the Hub's revoke screens (D-E0-1, plan section 2.2).
- **Issue:** the refusal code is `no-active-offering`, "active offering" means
  an intent of kind `offer` with status `active` in the issuer's own `catalog`,
  an offering with no `price` offers no currency, and a new subsection after
  step 5 fixes what the `eep` entry means (D-E0-2, D-E0-7, point 6).
- **Redemption → The demand:** the fields `intent_id`, `intent_record` and
  `variant_id`; the offering envelope that `demand.send` verifies and keeps;
  the shape rules for both demand validators, with a shape failure answered by
  an error in the direct reply only (no signed record and no stored demand
  row); step 1 names the variant; step 4's quote is one `fulfilment` at the
  demanded amount with the hidden `terms.intent_id` set, and keeps the list
  price answer; `offering-withdrawn` names a kind, a status and a catalog
  (D-E0-3).
- **List price is a maximum:** the rewritten rule, the input and answer of
  `demand.answered`, and the limit that a `fixed` price is the price of the
  whole offering (D-E0-3, OQ 22).
- **Rows that grow, and their cleanup:** a holder-side demand row keeps one
  offering envelope (a payload of up to 64 KiB, plus its signature and
  delegation certificate), for every demand ever made (D-E0-3).
- **The send path, the mailbox side, the demand states and OQ 7:** slice names
  only (E2a, E2b), and the three "not built until E2" hedges are removed
  (D-E0-4).
- **Revocations:** the `RegistryClient::revoke_key` row drops the Hub, and
  OB-61 names the client method and `roymctl` only (D-E0-6, OQ 21).
- **Card types and Deviations:** ten card types and eleven with `eep`;
  `obligation` is the third wire table, and the first whose every entry is
  `VerifiedOnly`; the reason-code row adds `no-active-offering` and
  `currency-not-offered`, and names the second use of `offering-withdrawn`
  (D-E0-2, D-E0-5).
- **Open questions:** every question has a decision. OQ 1, 2, 4 to 12, 14, 15
  and 19 are decided 2026-12-07 as recommended, OQ 9's recommendation says
  "active offering", and OQ 20 to 22 are new (D-E0-8).
- **Tasks:** the five old slices become the nine slices of the milestone plan,
  each with the OB rows it builds (D-E0-9).

The new questions:

- **OQ 20, the `eep` entry in `accepts` and `gives`:** the flag keeps no data
  in M08E, and no node rule ties it to an EEP commitment.
- **OQ 21, OB-61's Hub revoke action:** the Hub has no key revoke action in
  M08E, so OB-61 names `RegistryClient::revoke_key` and `roymctl` only.
- **OQ 22, the list price check after intents and variants:** the demand names
  the offering and the variant, and the check runs on one `fulfilment` for the
  demanded offering.

The OB rows changed in place, each with a "(Changed in E0, …)" note except
OB-22: OB-12, OB-13, OB-19, OB-23, OB-38, OB-51, OB-60, OB-61, OB-68 and
OB-69. OB-22's row text is unchanged: its split by case is in the Tasks list
and in the milestone plan (owner answer Q3 (a)).

Differences from the plan's stated text, recorded under "Different from the
plan (E0)" in the document's Deviations: OQ 22 describes the old rule as one
that "read a field that no commitment carries", so no renamed code name remains
in the document and the plan's check holds; and the `hpke` facts row keeps its
first sentence, the HPKE cipher suite, which is still true, and changes only
the version and adds the `danger` note. The suite is named nowhere else in the
document, so dropping it would lose a fact. The code review round adds three
more: step 4 of "The demand" says the quote is one `fulfilment` at the demanded
amount with `terms.intent_id` set; a demand that fails verification gets an
error in the direct reply only; and the offering envelope's bound is its
payload plus its signature and delegation certificate.

## Doc review round 9 (E0 confirm) — Claude Opus 5.5, 2026-12-07

This is the E0 confirm round of the
[E0 plan](../../milestones/M08E-eeps/slice-e0-implementation-plan.md) (section
6.10). E0 changes only this change doc, so the confirm round was done as the
slice's code review: see "Code review round 1" in
[slice-e0-review.md](../../milestones/M08E-eeps/slice-e0-review.md). That round
checks the changed facts against the code at the branch base, checks that the
audit table of the plan is complete, and checks that OQ 20 to 22 say what the
owner decided. Its findings are R1 to R7 there, with their statuses. This
section holds no findings of its own, because the findings are in the slice
review file.

## Doc review round 10 (H0 round 1) — Claude Sonnet 5.6, 2027-01-01

Checked [change.md](change.md) at `2aaa5609` on
`docs/m08h-h0-eep-transfer-change-doc`. The branch changes docs only, so the
code is the same as on `main`. The M08H design was written by Claude Opus 5.6.
"change.md:N" is a line of that version. This round reviews the M08H design and
the older rules that it changes. I also read the EEP parts of
[roym-intents](../roym-intents/change.md) and
[roym-intent-matching](../roym-intent-matching/change.md), the time limits of
[service-mailbox](../service-mailbox/change.md), and
[ADR-0032](../../../decisions/0032-disclosure-of-deal-evidence.md).

**Summary:** 4 blockers, 8 major, 6 minor. All 18 are open.

- **Blockers:** P49 (the double-spend proof accuses honest holders), P50 (a
  partial transfer loses both new parts), P51 (the transfer lock can stay for
  ever), P52 (a swap lets one party keep both EEPs).
- **Major:** P53 to P60.
- **Minor:** P61 to P66.

### What was checked and found correct

- **Code links.** Every `file:line` link of the new text points to the item it
  names. `form.ts` has 866 lines. ADR number 0033 is free.
- **The fork gap found in H0 is real.** Only `obligation.acknowledge` calls the
  fork check ([wire.rs:124](../../../../crates/roym_obligation/src/app/wire.rs#L124)).
  A demand or a split request with another version under the same number gets
  `eep-invalid` and no fork row
  ([wire_request.rs:209](../../../../crates/roym_obligation/src/app/wire_request.rs#L209)).
- **The facts about built rules are right.** A split part cannot name another
  holder. A chain step cannot change the holder or `transferable`. A holder
  request must be signed by the version's holder. `latest_held_live` does not
  check the holder. The outbox and the mailbox pull both retry after
  `retry-later`. Expired envelopes can still be verified.
- **Backup.** The `obligation` section holds `eeps` and `held`, so the new rows
  are in it.
- **Whole transfer.** The write order of a reissue is sound: a claim round,
  then `ver:<id>:<v+1>`, each in one `create`. I found no crash or restart of A,
  B or I inside a reissue that loses the EEP or makes two valid holders. A
  restore of I makes a fork, as the design says. The problems are in the
  refusal, the lock, partial transfer and the swap.
- **Old content.** OB-1 to OB-71, OQ 1 to 23, the rejected options and the old
  deviations are unchanged, except for the "(Changed by M08H)" notes and one
  link in OQ 23. Every row of the old "Left for M08H" table has a place in the
  new design. The removed paragraph under that table was explanation only.
- **Task and backlog.** Every "Open before planning" point of the M08H
  `task.md` is covered, and so are the two M08H backlog rows (fork settlement;
  a holder with no deal) and the M08H demo line.
- **Slices.** OB-72 to OB-114 each belong to one slice (H1 two PRs, H2, H3).
  None is missing and none is named twice.

### View on the open questions

The owner decides. These are my views only.

| OQ | View | Reason, and any missing option |
| --- | --- | --- |
| 24 | Agree: A | No chain, and one fence. |
| 25 | Agree: A, after P55 and P63 are fixed | A needs no refund. But today's track ends make the payer look bad when the issuer is slow. |
| 26 | Part 1: agree. Part 2: agree with A, but name its cost | With A, a changed node of A can pass a version and then return it to I. B gets `eep-claimed` and nobody is counted. **Missing option D:** A signs a small "I return this version" record when a return forms, and I puts it in the refusal. A reader can then check a double spend with no deal terms. It brings back the return endorsement that OQ 5 dropped. |
| 27 | Agree: A for the end; not the reason code that names I | See P55. The code should say only that no answer was seen. |
| 28 | Agree: A | The issuer chose the flag, so a person should change it. |
| 29 | Agree: A | A stolen old key can make a false fork. The Hub should ask the issuer to check its keys first. |
| 30 | Agree: A, only with the check of P59 | Without that check the issuer can choose any exchange. |
| 31 | Agree: A, with the rules of P60 | **Missing option:** the version signed by I is itself the spam gate, so this basis does not need `no-publication-here`. A stranger often has no publication at I's home exchange. |
| 32 | Do not agree with A as written (P52) | Take A with the order rule of P52, or take C. H2 is already large. |
| 33 | Agree: A | Issuer, face value and expiry day together are close to an id (P65). |
| 34 | Agree: A | Nothing is measured yet. |
| 35 | Agree: A | Write the ADR after OQ 24 to 32 are decided. Put in it what counts as a double-spend proof (P49) and the swap order (P52). If H1 writes it, the swap rules of H2 must already be fixed. |

**Slice split.** Two PRs for H1 is the smallest split I would accept. PR 1
holds everything that can lose an EEP, which is right. It is large: the closest
built slice (E4b part 1) added about 11,000 lines under `crates/`, tests
included. H2 as one PR is too large, because the swap is a protocol of its own.
If OQ 32 keeps the swap, give it its own PR (5 PRs). If not, 4 PRs stay. H3
depends on H2 in one place (P64).

### P49 — blocker — The double-spend proof also accuses honest holders

**Where:** change.md:238 (OB-80), 236 (OB-78), 1430 (reason `double-spend`),
1437 (a refusal is final), "Double spend".

**Problem:** The proof is "two records signed by one holder for one
`(eep_id, version)`". Honest holders often sign two such records:

1. A holder signs an `eep-acknowledgement` of each version it gets. It names
   `eep_id`, `version` and `holder_did`. So an honest A has a signed
   acknowledgement of v and a signed endorsement of v. OB-80, as written,
   accepts this pair. A demand of A for v fits too.
2. The design accepts a split request as the second record. A split request
   gives nothing away. A declined split request (for example `split-limit`) and
   a later, honest endorsement make a "proof".
3. A refusal is final and opens A's lock, and the design says A can pass v
   again. Then A has signed two endorsements of v. A swap half whose other half
   never came gives the same. This also breaks OB-78 ("at most one endorsement
   for a version").

**Failure case:** I refuses B's request with `eep-claimed`. Nobody can check
this reason. It can be an unconfirmed claim that is released later, or it can be
false. A's lock opens and A passes v to C. A dishonest I then refuses C with
`double-spend` and puts B's endorsement in `used_by`. Every third party can
check two endorsements of A for v. The reason "holds", so it counts against A,
and C can publish it (OB-113). A did nothing wrong. With an honest I, anyone
who gets both cards can make the same proof.

**Fix:**

- A proof is only two `eep-endorsement` records, or endorsements inside two
  complete `eep-swap` records. Never another record type, and never one half of
  a swap.
- A new endorsement of a version that I refused before names I's signed
  refusal (for example `replaces_refused: ["rec_…"]`). A pair is not a double
  spend when one record names I's refusal of the other. Change OB-78 to match.
- A plain split gives no proof of a double spend. Its refusal says that the
  issuer already split this version, and it counts against nobody.
- Add test rows: acknowledgement, demand or split request with an endorsement,
  and refused-then-passed-again, are all refused by the proof.

**Status:** Fixed, as proposed, with one addition. A proof is only two `eep-endorsement` records ("Double spend"). A new endorsement names every refusal that the holder got before, in `after_refusals`. Addition: an endorsement now has an end date (`valid_until_secs`), so a second endorsement after that date is no double spend either. A split request or an acknowledgement is never a proof. OB-78, OB-80, OB-82 and OB-113 are changed.

### P50 — blocker — A partial transfer loses both new parts

**Where:** change.md "Partial transfer" and "What `deliver` accepts now", 251
(OB-93); `accept_delivery`
([receive.rs:288](../../../../crates/roym_obligation/src/app/receive.rs#L288))
and `accept_v1_delivery`
([receive.rs:439](../../../../crates/roym_obligation/src/app/receive.rs#L439)).

**Problem:** The new rule accepts a version "that names an endorsement" of a
`take:` row or a lock. In a partial transfer, no delivered version names one.
The cause `split` of the closing version names the reissue request. The cause
`split-part` of a part names its parent. The built rule accepts a split part
only for a split request that this node sent. Neither A nor B sent one.

So B drops the closing version (B holds no earlier version) and drops its part.
A stores the closing version, because it extends a chain that A holds, and drops
its own part.

**Failure case:** A gives B ₹200 of a ₹300 EEP. I closes v. A's wallet shows
it closed. Neither wallet gets a part. "Ask again" sends the same records, and
they are dropped again. I's records name both. A holdings request is the only
way back, and the Hub offers it only on a held EEP of I, which B may not have.

**Fix:**

- Add the endorsement's record id to the cause `split` of a partial transfer.
- A node accepts the closing version when it names an endorsement of its `take:`
  row or lock and passes the chain check against the version that row holds.
- It then accepts each part whose `parent` and `parent_version` are that closed
  version, whose index and value fit its list, and whose holder is the one the
  list names.
- Send the closing version and the parts in one `deliver` call.
- Extend OB-93 and OB-85: after a partial transfer, after each restart and after
  "Ask again", B holds its part and A holds its part.

**Status:** Fixed, as proposed. Checked in `accept_v1_delivery`: it needs the node's own split request. The cause `split` gets the field `endorsement`. "Partial transfer" now gives the two acceptance rules and the one `deliver` call. OB-85 and OB-93 are changed.

### P51 — blocker — The transfer lock can stay for ever

**Where:** change.md "The transfer lock", 1420 (`version-unknown`),
"The eep-transfer commitment" (track end, when A endorses); `release_ended`
([hooks.rs:472](../../../../crates/roym_transaction/src/app/hooks.rs#L472)).

**Problem:** The lock opens only when the deal does not form, when the
commitment ends `cancelled`, or on I's signed refusal. Four ordinary paths give
none of these:

1. A waits for a payment in `after`. B never pays. A never signs. The
   commitment ends `ended-unconfirmed`, not `cancelled`. The built release code
   frees only `failed` and `cancelled`.
2. A signs. B's node never sends the request: B stays offline, loses its data,
   or the card fails B's check. I never hears of it, so I never refuses.
3. I refuses, but A never gets the copy (A is offline for more than 30 days, or
   moved its service). Only B has "Ask again".
4. I answers `version-unknown`. That is a decline, not a refusal.

In each case I's records still name A. But A's node will not demand, split,
return or pass that EEP. A restore does not help, because a lock is never
dropped on import.

**Failure case:** Case 1 is the normal protection of a giver: "pay first". The
buyer does not pay, and the giver loses the use of its EEP.

**Fix:**

- Release the lock when the commitment reaches any final state and no
  endorsement is signed. A's node checks that the commitment is not final before
  it signs one.
- After the endorsement, give A its own way to an answer. Let
  `obligation.reissue` also accept a request that A signs for its own
  endorsement. The endorsement then needs B's obligation address. I handles it
  with the same fence: it reissues to B, or answers with the stored refusal.
  Give A "Ask again" too.
- Consider a `use_by_secs` in the endorsement, judged by the stored time, as the
  swap has. Then A's lock has an end even when I never answers.
- Add one criterion for each of the four cases.

**Status:** Fixed, with both of your ideas. Checked in `release_ended`: it frees only `failed` and `cancelled`. "The transfer lock" now has a table of four ends. The end date of the endorsement gives every lock a certain end, also when the issuer never answers. The old holder can ask the issuer itself. Its answer goes to the new holder as a card, so the endorsement needs no address of the new holder. New rows OB-115 and OB-116; OB-91 is changed.

### P52 — blocker — In a swap, one party can get the other's EEP and keep its own

**Where:** change.md "Two-party swaps", 265 (OB-106); the mailbox keeps a
message at most 7 days
([lib.rs:54](../../../../crates/mailbox_format/src/lib.rs#L54)).

**Problem:** Only the first signer's leg has a time limit
(`first_use_by_secs`, 7 days). The second signer's leg has none. A late request
for the first leg gets an error only.

Call the first signer A and the second B. B signs and sends its half to A as a
card. B's request to I1 must arrive by day 7. It can be late with no fault of
B: I1 has no mailbox and is offline on days 1 to 8, or the deposit expires in
I1's mailbox and the outbox sends a new one with a new stored time.

**Failure case:** B's request is late and gets an unsigned error. A holds the
full record, and B's leg has no date. A asks I2 for B's EEP and gets it. A's
own lock ends on day 37, and A still holds its EEP. B lost its EEP, got
nothing, and has no signed proof. An I1 that is A's friend can do this on
purpose by not answering B.

A second result of the same rule: the second signer's lock never ends. If A is
gone and never uses B's leg, B cannot use its EEP again.

**Fix:** Make the second leg depend on the first.

- I2 accepts A's request only when it also carries I1's signed reissue of the
  first leg. I1 already sends it to A as the old holder. So A gets B's EEP only
  after B really got A's.
- B's lock can then end 30 days after `first_use_by_secs`, when B holds no
  reissue of the first leg. When B holds one, B owes its EEP, and the lock
  stays until I2 answers (B can also file that leg for A, as in P51).
- A risk stays on A's side: I2 can refuse B's leg after I1 reissued A's. A has
  I2's refusal as proof. Say this in OQ 32.
- Add criteria: I1 offline past the date; a new deposit after the mailbox time
  limit; a request for the second leg with no reissue of the first.

**Status:** Fixed, and the recommendation of OQ 32 is changed. With the order rule that you propose, the swap record is almost the same as two transfers where the second waits for the first. So the document now recommends that form (option B), with no new record. Option A stays designed, with your order rule and with an end for both locks. Option B changes an overview rule, so the owner decides. OB-105 is rewritten. OB-106 holds only for option A, with your three cases.

### P53 — major — The double spender can keep the loser from getting proof

**Where:** change.md:252 (OB-94), "Limits, privacy and security".

**Problem:** I signs at most 5 refusals a day for one version. The next request
gets `retry-later`, and the design says a real loser gets its proof later. That
is not sure. The double spender A can endorse the same version to 5 new keys of
its own each day, and send those 5 requests just after the day changes. The
loser retries at most every 15 minutes and is usually too late. A new key and a
call cost A nothing. Any old holder of an old version can do the same.

**Failure case:** A double spends and sends 5 cheap requests each day. B, who
paid, gets `retry-later` until the EEP expires and never gets the proof that
VX-26 promises.

**Fix:** Do not sign one refusal for each request. Sign one record for each used
version and reason ("this version was used by this record"), once, and send
the stored record to every later loser. Then there is no signing work to limit
and no daily cap. The writer accepts it for any endorsement of that version
except the one that won. Change OB-84 and OB-94.

**Status:** Fixed, as proposed. The issuer signs one refusal for each used version and sends the stored record to every later loser. The daily limit is gone. OB-79, OB-84 and OB-94 are changed.

### P54 — major — The issuer can stop a valid transfer by being slow

**Where:** change.md:241 (OB-83), "Races" (transfer and expiry), the reason
table (`eep-expired`).

**Problem:** I judges the expiry when its drive signs, and I controls that time.
A request that reached I, or I's mailbox, before the expiry can be signed after
it. It gets `eep-expired`, which counts against nobody. The built rule for a
demand is the opposite: a demand that arrived in time stays a duty (OB-54).

**Failure case:** B pays for an EEP that expires in 40 days. B's request is in
I's mailbox in minutes. I's node is "offline" until the expiry and then
refuses. I's duty ends, and no reader counts it.

**Fix:** Judge the expiry by the time the request reached I, as for a demand.
For a request in time, reissue with a later expiry, as a reinstatement does (the
later of the old date and 30 days after signing). Let the chain rule allow this
for `transferred`. Change OB-83 and the table. If the owner wants to keep the
old expiry, then a refusal must count against I when B's proof shows a request
in time.

**Status:** Fixed, with another expiry rule. The arrival decides, as OB-54 does for a demand. But the new version gets back only the waiting days (at most 30), not 30 new days: with 30 new days, two people could pass an EEP between them each month and it would never end. New owner question 36 has all three options. OB-75 and OB-83 are changed. Limit, now in the text: an issuer that is silent until the endorsement ends stops the transfer, and no record blames it.

### P55 — major — The end states blame people who did nothing wrong

**Where:** change.md "The eep-transfer commitment" (track end, when A
endorses), "Bundles" (payment rule); the track window of
[roym-agreements](../roym-agreements/change.md).

**Problem:** A transfer ends after 37 days. A payment ends after 30.

1. The design says that B can wait to pay until the reissue arrives. When I is
   silent, B's payment ends `ended-unconfirmed` on day 30, before the transfer
   ends. Readers see that B did not pay.
2. When A waits for B's payment and B never pays, the transfer ends
   `not-endorsed`, which the design says is "about A". A did what the deal says.
3. `issuer-silent` is "about I". It is also the end when B never sent the
   request, or when I answered with an unsigned error. I may never have heard of
   the deal.
4. No rule says what the reputation view shows for `refused` or for the new
   ends. The giver of the commitment is A, so a reader can take a refused or
   silent transfer as A's failure, also for `eep-claimed`.

**Failure case:** B follows the advice of the design, waits for a silent issuer,
and gets a bad record.

**Fix:** A commitment that waits on another one, or names it in `after`, ends
after it (plus 7 days, as `eep-return` does). A transfer whose `after` was never
settled ends `cancelled`. Name the other end "no answer seen"; say
`issuer-silent` only when B's node holds a `delivered` receipt from I. Say in
RP-32 and the view rules what a reader sees for `refused` and for each new end,
and whom it is about. Add table rows and tests.

**Status:** Fixed. A commitment that waits ends after the one it waits for (table "Track ends"). A transfer whose `after` was not settled ends `cancelled`. `issuer-silent` is replaced by `no-answer-seen`, which counts against nobody. I did not keep `issuer-silent` for the case with a `delivered` receipt, because an evidence record carries no mailbox receipt in version 1, so no reader could check it. A new table says what a reader sees for each end. New rows OB-120 and OB-122; OB-89 is changed.

### P56 — major — The issuer's `version-unknown` answer never arrives

**Where:** change.md:1416 (table row), 1420, "What `deliver` accepts now", 253
(OB-95);
[decline.rs:20](../../../../crates/roym_obligation/src/app/receive/decline.rs#L20).

**Problem:** The answer is an `eep-decline` to B. The built rule accepts a
decline only for a demand or a split request that this node sent, from a node
that holds that version. B sent neither and holds no version. The new `deliver`
cases accept a version or a refusal, not a decline. So B drops it, and A gets no
copy. A decline also names `holder_did`, and B is not the holder. OB-95 asks
for a signed decline also after an acknowledgement call, which has no request to
decline.

**Failure case:** I lost v in a restore. B never learns that the issuer's
records are behind and has no evidence about I. A stays locked (P51, case 4).

**Fix:** Give this answer its own shape for a reissue: a record that names the
endorsement, which `take:` rows and locks accept. It is not a VX-27 reason. It
counts against I, and it opens A's lock. Or write the acceptance rule for the
decline, and what `holder_did` then means. Add it to the OB rows. In OB-95, say
that the signed decline goes only for demand and split requests.

**Status:** Fixed, with your first option. Checked in `decline::accept`. For a reissue, `version-unknown` is a value of the signed refusal. It is not an allowed reason of VX-27 and always counts against the issuer. It opens the lock. OB-81 and OB-95 are changed, and the deviation is recorded.

### P57 — major — After a restore, A cannot learn that it gave an EEP away

**Where:** change.md "Event log, statement and backup", 1467 (restart table),
OB-98; `receive_holdings`
([holdings.rs:99](../../../../crates/roym_obligation/src/app/holdings.rs#L99)).

**Problem:** The design says that after a restore A asks the issuer again, and
`holdings.request` then shows the truth. It does not. The issuer sends only the
live versions whose holder is the requester. A passed version is not in that
list, and the holder's node removes nothing that the answer leaves out. When A
holds no other live EEP of I, the call gets `eep-unknown`. The card rule helps
only inside the same conversation.

**Failure case:** A restores a backup from before the transfer. The wallet shows
the EEP as held, and "ask again" changes nothing. A passes it to C in another
conversation. I refuses C with `double-spend`. C can prove that an honest A used
one version twice.

**Fix:** Let the holdings request list the `(eep_id, version)` pairs that A
holds, and let I answer each one: still yours, or used, with the record that
used it. After a known restore, A's node signs no endorsement for a version from
before the backup until I has answered. Add a criterion.

**Status:** Fixed, as proposed. Checked in `receive_holdings`. The holdings request lists the versions that the holder believes it holds, and the issuer answers each one. After a known restore, the node signs no endorsement before that answer. New row OB-118.

### P58 — major — The write order of a refusal is not given

**Where:** change.md "The reissue on the issuer's node" (steps 4 to 6),
"Repeats, lost answers and restarts", OB-84, OB-85.

**Problem:** Steps 4 to 6 describe a reissue. Step 4 writes the next claim
round, and step 6 writes `ver:`. For most refusals there is no claim round to
write (a claim holds, or the version has moved). The document does not say what
rows a refusal writes, what fences it, whether the drive checks the reason again
before it signs, or what happens to a claim round taken for a request that is
then refused (`eep-expired`, found at signing). The restart table and OB-85 test
only a reissue. OB-84 needs a stored refusal.

**Failure case:** I decides `eep-claimed` and stops before it signs. The claim
is released before the next drive. One build reissues and another refuses, and a
second request for the same endorsement can race the first.

**Fix:** Give a refusal its own steps: one `create` of the fence
`reissue:<endorsement>` and a pending row with the reason and the record it
rests on; the drive checks the reason again; one `create` of the signed refusal
and its `out:` rows. Say when a reissue claim round is released. Add restart rows
and extend OB-85.

**Status:** Fixed. "Steps of a refusal" gives the rows, the fence and the order. One difference: the drive does not check the reason again. The row fixes what was true when it was written, so the answer is the same after every restart. The restart table and the races have the new cases. New row OB-117; OB-84 and OB-85 are changed.

### P59 — major — The issuer can choose the exchange for its own evidence

**Where:** change.md:254 (OB-96), "The home exchange after a transfer", "What a
new holder can publish", 476 (what "matches" means).

**Problem:** OQ 31 rests on this: the issuer signed the exchange into the
version. But no node compares version 1 with the deal that issued it. The
"matches" rule of `eep-issue` does not name `home_exchange`, and OB-96 compares
only later demand quotes with the version. So I can write its own exchange, or
`null`, into version 1.

**Failure case:** The deal names exchange X. I signs version 1 with exchange Y,
which I controls. A new holder can publish a refused demand only at Y, and Y
drops it. No screen showed the change.

**Fix:** The first holder's node, and the writer's "matches" rule, refuse a
version 1 whose `home_exchange` differs from `terms.home_exchange`, also when
one side is `null`. Add a test to OB-96. When the field is `null`, warn B before
Accept that it cannot publish about this issuer.

**Status:** Fixed, as proposed. The first holder's node and the writer compare `home_exchange` with the deal, also for `null`. The Hub warns before Accept. New row OB-119.

### P60 — major — What a new holder publishes is not complete

**Where:** change.md "What a new holder can publish", "What each person
learns", OB-112, OB-113.

**Problem:**

1. A published double spend shows A's other record whole. It holds the winner's
   DID, the id of the winner's deal with A, and A's obligation address
   (`reply_to`). The winner is innocent and had no say. The privacy table speaks
   only of what the loser learns. ADR-0032 decision 5 lists EEP versions,
   demands and declines, not endorsements or split requests. The new ADR of OQ 35
   names three new facts, and this is not one of them.
2. In the basis `held-version`, "the publisher is the version's holder". A
   former holder is the holder of an old version. After A passes v, a changed
   node of A can demand v, get I's signed `version-superseded` decline, and
   publish it as "a demand with I's signed decline".
3. The design does not say which decline codes can be published, or what a
   reader sees for each.

**Failure case:** A passes an EEP and then publishes a record about I that
holds no true complaint. Separately, C, who only received an EEP, is named at a
public exchange next to a double spend.

**Fix:** Say in the privacy table what readers of an exchange see, and tell the
publisher before it publishes that the record names another person. Give the
list of decline codes that can be published, without `version-superseded`,
`eep-closed`, `eep-claimed`, `eep-expired` and `demand-late`. Say what line the
view shows for each. Add criteria.

**Status:** Fixed. "What a new holder can publish" has a table of the allowed records with the line for each, and refuses every other decline code. The privacy table says what readers of an exchange see, and the Hub tells the publisher that the report names another person. OQ 35 lists this as a new disclosure. New row OB-123. Your extra option for OQ 31 (no need for a publication) is in the question as option D, but I do not recommend it: one person can make two free keys and sign an EEP from one to the other, so the version is no gate.

### P61 — minor — Fork settlement names the wrong holder, and may have no address

**Where:** change.md "Settling a fork", 267 (OB-108); the acknowledgement
payload has no `reply_to`
([eep.rs:655](../../../../crates/roym_core/src/eep.rs#L655)).

**Problem:** The text says that the "second holder" gets the new EEP. After a
restore, I does not know its first reissue. So `ver:` holds the later one, and
the fork row holds the first holder's. Also, a fork that I learns from an
acknowledgement gives no address to send the new EEP to.

**Failure case:** The issuer presses the button, and the new EEP stays on I's
node.

**Fix:** Say "the holder of the version in the fork row". Keep that holder's
address when a demand or split request shows the version. Else send the new EEP
with that holder's next request or holdings answer, and say so in the Hub.

**Status:** Fixed, as proposed. The new EEP goes to the holder of the version in the fork row. That row keeps the address when a request shows it; otherwise the new EEP goes out with that holder's next request. The Hub asks the issuer to check its keys first. OB-108 is changed.

### P62 — minor — Partial transfers avoid the split limits

**Where:** change.md "Partial transfer", "What I may not use as a reason",
OB-44.

**Problem:** A split has limits so that a holder cannot make the issuer sign
without end (OQ 16). A partial transfer does the same work, and the limit of 64
live EEPs does not apply to it. A holder with a second key can cut a large EEP
into one-unit parts. Whole transfers back and forth between two keys are also
free.

**Failure case:** I signs thousands of records for one holder, and VX-27 does
not let it refuse.

**Fix:** Allow only a delay: a daily cap of reissues for one EEP and its parts,
with `retry-later`. Give a first value and a test.

**Status:** Fixed. 5 reissues a day for one EEP, then `retry-later`. A part starts with its parent's count of that day. A count shared by all parts would let one holder delay the others. New owner question 37 and new row OB-121.

### P63 — minor — The payment rule has no place in the state tables

**Where:** change.md "Bundles" (payment rule), 263 (OB-104).

**Problem:** The rule adds an event, "a named transfer was refused", to
`currency`, `fulfilment` and `eep-transfer`, but no table shows it. OB-104 asks
for a transition-table test. The rule covers only commitments of the other
party. It does not say what happens when several transfers are named and one
ends `ended-unconfirmed`.

**Failure case:** B's payment names two transfers. One is refused and one ends
with no answer. The rule never cancels the payment, and it ends against B.

**Fix:** Add the event column for each kind. Cancel when every named transfer is
final and none is `reissued`. Cover a commitment of the same party, or say why
not.

**Status:** Fixed, as proposed. "Bundles" has the table for each kind. The rule covers every end that is not `reissued`. A commitment of the same party is not covered, with the reason. The reason code is now `transfer-not-done`. OB-104 is changed.

### P64 — minor — The slice split misses some dependencies and parts

**Where:** change.md:2047 ff. (Tasks).

**Problem:**

- H3 accepts `eep-swap` as an evidence record, and H2 builds it. So "no part of
  H3 uses code of H2" is not true.
- OB-103 (the limit warning for transfers) is only in H2. H1 ships a transfer
  with no limit warning, but the H1 quote card shows "over your limit for this
  issuer".
- OB-93 names a "two-person Hub flow in the demo". Story 82 passes a whole EEP.
- "Without their deal and Hub parts" does not say which part of each row is in
  which PR.

**Failure case:** H3 starts before H2 and cannot build its evidence checks. H1
PR 2 has no rule for the warning it shows.

**Fix:** Say that H3 needs H2 for the swap part, or move that part to H2. Move
the single-transfer part of OB-103 to H1 PR 2. Add a partial transfer to story
82, or remove that wording. Name the parts of OB-93, OB-96 and OB-97.

**Status:** Fixed. H3 needs H2 for the close-out, and for swap evidence only with OQ 32 option A. The part of OB-103 for one transfer is in H1 PR 2. The task list names the parts of the shared rows. OB-93 now names service tests, one multi-node run and story 82.

### P65 — minor — Criteria with no source, and small contradictions

**Where:** change.md:230-275 (the M08H rows), "EEPs listed for trade",
Deviations.

**Problem:**

- These rows name no source: OB-77, 78, 83, 87, 88, 90 to 94, 97 to 99, 101,
  106, 107, 109 to 111 and 114. "RP view" (OB-100), "IM rows" (OB-109) and
  "VX-29 area" (OB-105) are not ids.
- OB-97 says that I receives no term of the deal of A and B. The endorsement
  carries the agreement id, the commitment id and `part_minor`.
- An offering leaves out the EEP id so that nobody can follow one EEP. Issuer,
  face value and expiry day are close to an id, and the text does not say so.
- A decline now goes to a person who is not the holder (`version-unknown`), and
  no deviation records it.

**Failure case:** An implementer cannot tell which rule a test proves, and a
reader believes that offerings of one EEP cannot be linked.

**Fix:** Give each row a VX, AG, RP or OQ id, or "(New)". Reword OB-97. Add one
sentence about linking to the privacy table. Record the deviation when P56 is
fixed.

**Status:** Fixed. Each M08H row names a source or "(New)". OB-97 names the facts that the issuer receives. The privacy table says that two offerings of one EEP can often be linked.

### P66 — minor — The issuer's steps do not cover a swap

**Where:** change.md "Two-party swaps", "The reissue on the issuer's node"
(steps 1 and 2), "The transfer lock", "What `deliver` accepts now".

**Problem:** The steps speak only of `eep-endorsement`. A swap is one payload in
two envelopes, so it has two record ids (the id covers the whole signed
envelope). Both legs are in the one record. The design does not say which id the
fence `reissue:<endorsement>`, the `take:` row and the lock use, or how the
issuer checks the leg that a request names.

**Failure case:** One issuer signed both EEPs, and the two legs use one key. The
request for the second leg reads as a repeat of the first and gets its answer.
One party never gets its EEP.

**Fix:** Say what a swap request holds and what step 1 checks for it. Say that
the fence key holds a record id and the leg. Add a swap test with one issuer for
both EEPs.

**Status:** Fixed for OQ 32 option A: the swap has one id of its own plus a leg number, and the text says what a request holds and what the issuer checks. With option B there is no swap record, so the normal steps apply. OB-105 has a test with one issuer for both EEPs.

## Fix session round 10 — Claude Opus 5.6 (Claude Code), 2027-01-01

Worked on `f3f51f12`. All 18 findings are right, and all are fixed in
[change.md](change.md). I checked the code facts of P50, P51, P56 and P57 again.
Each finding has its answer in its **Status** line. No code is changed.

**The largest changes:**

- An endorsement has an end date, and names the refusals that came before it
  (P49, P51).
- The issuer signs one refusal for each used version, not one for each request
  (P53).
- The recommended swap is two transfers, one after the other (P52).
- Waiting days are given back (P54), and no end of a transfer blames a person
  who did nothing wrong (P55).

**Where the fix differs from the proposal:** P52 (another option is now
recommended), P54 (only the waiting days), P55 (`issuer-silent` is gone), P58
(the drive does not decide again), and the extra option for OQ 31 (in the
question, not recommended).

**Criteria:** new rows OB-115 to OB-123. Changed rows have a "Changed in review
round 10" note. No id is renumbered.

**For the owner:** questions 24 to 35 are still open. Questions 25, 26, 27, 29,
30, 31, 32 and 35 have new text, and 32 has a new recommendation. Questions 36
and 37 are new.

**Please check first in the next round:** the rule for which endorsements a
refusal covers, the four conditions of a double-spend proof, and the table of
track ends. They are new.

## Doc review round 11 (H0 round 2, fixes check) — Claude Sonnet 5.6, 2027-01-01

Checked [change.md](change.md) at `d503dd3a` on
`docs/m08h-h0-eep-transfer-change-doc`. "change.md:N" is a line of that
version. I read the whole change of the fix session. I checked the code facts of
the new findings in the code. I ran no test and no node.

**Summary:** 14 of the 18 findings are confirmed fixed. 4 are fixed only in part
(P54, P55, P57, P64). There are 12 new findings: 3 blocker, 5 major, 4 minor.
**12 items are open.**

The three blockers have one cause. The new rules trust what the old holder
writes (`valid_until_secs`, `after_refusals`) and one time rule that the old
holder controls. With them, a dishonest old holder can take a payment, keep the
EEP, and leave no record that counts against it (P67 to P69).

### The fixes

| Finding | Result |
| --- | --- |
| P49 | Confirmed. Only two endorsements are a proof, and an honest second try is visible. The new rules open P67, P69 and P70. |
| P50 | Confirmed for a normal delivery. The restore case is P73. |
| P51 | Confirmed. Each of the four paths now ends the lock. |
| P52 | Confirmed. The second person cannot lose its EEP for nothing. Option A has P78. |
| P53 | Confirmed. One refusal for a used version needs no limit. The change causes P74. |
| P54 | **In part.** Right for a wait of up to 7 days. See P72. |
| P55 | **In part.** The direct cases are right. See P75 and P76. |
| P56 | Confirmed. |
| P57 | **In part.** Right for a whole transfer. See P73. |
| P58 | Confirmed. One rule of the new steps is wrong for `eep-expired` (P71). |
| P59, P60, P61, P62, P63, P65, P66 | Confirmed. |
| P64 | **In part.** See P77. |

### View on the open questions

The owner decides. These are my views only.

| OQ | View on the recommendation |
| --- | --- |
| 24 | Agree (A). |
| 25 | Agree (A). It now covers a cancel and "no answer" too. |
| 26 | Agree. Add to "Cost of A": the same holds when the old holder splits the EEP first and then passes the closed version. My proposal in P49 caused this. I's signed split version shows that the split was done, so it could be a proof later. |
| 27 | Agree (A), only with the fix of P68. Without it the old holder chooses the end date. |
| 28 | Agree (A). |
| 29 | Agree (A). "The holder in the fork row" is right. |
| 30 | Agree (A), now with the check of P59. |
| 31 | Agree (A). I proposed option D in round 10. The answer to it is right (two free keys can sign a version), so I withdraw it. |
| 32 | Agree (B). This changes my round 10 view. With the order rule, option A adds little to B, and B needs no new record. B needs the fix of P68: without it the second person can take the first EEP and get no mark. |
| 33 | Agree (A). |
| 34 | Agree (A). |
| 35 | Agree (A). Fix the order against the PR split (P77). The ADR must say what each node checks in an endorsement. |
| 36 | Agree (A). As written it works only for 7 days (P72). |
| 37 | Agree (A). It only delays, and 5 a day is far above real use. |

### P67 — blocker — A double spender hides behind an ended endorsement

**Where:** change.md:1500 (proof rule 4), 1504, OB-80.

**Problem:** A pair is a proof only when the later endorsement was signed before
the earlier one ended. The rule does not ask if I **used** the earlier one. An
endorsement that I reissued on is used for ever.

**Failure case:** A, with a changed node, passes v to a second key of its own. I
reissues. A waits until that endorsement ends, plus one day. Then A offers v to
B. B's check passes, because I signed v and v names A. I refuses B with
`double-spend` and puts the first endorsement inside. Rule 4 fails, so nobody is
blamed. A still controls the EEP. If B paid first, B lost the money. A can do
this with each new buyer.

**Fix:** Remove the time rule for an endorsement that I used: it and any other
endorsement of that version are a double spend, unless the other one names a
refusal that covers it. For the honest case of line 1504 (a lost answer), use
the rule of P57 also after a lock ends by date: A's node asks I about its
versions before it signs again. Add this case to OB-80 and OB-113.

**Status:** Fixed, as proposed. Proof rule 4 has no time rule when I used one of the two endorsements. For the honest case, A's node may sign again only with I's signed answer about the earlier endorsement. One addition: an unsigned answer would not protect an honest A from an issuer that signs a back-dated version later. So `endorsement-ended` is now a signed refusal for one endorsement, and the next endorsement names it. OB-78, OB-80, OB-113 and OB-115 are changed.

### P68 — blocker — No node checks the end date that the old holder writes

**Where:** change.md:1369 (`valid_until_secs`), 1433 ("Too late"), 1564
("Before B signs").

**Problem:** The text says what the end date is. No check is written for B's
node, the writer or I. Only I acts on it, by refusing after it.

**Failure case:** A, with a changed node, signs an endorsement that ends one
second later. B sends its request. I answers with the unsigned error
`endorsement-ended` and signs nothing. The transfer ends `no-answer-seen`, which
counts against nobody. A's lock ends a day later, and A still holds the EEP. A
seller who asked for money first keeps both, again and again. With OQ 32 option
B, the second person can do the same after it got the first EEP.

**Fix:** Give the old holder no choice. For example, the end date is exactly the
transfer's track end minus 7 days, which every party of the agreement can
compute. B's node and the writer treat another value as no endorsement: the
commitment stays `promised` and ends `not-endorsed`, which is about the right
person. Add cases to OB-91 and OB-92.

**Status:** Fixed, with a small change and one addition. The end date is the earlier of 30 days after the signing time and 7 days before the track end. Both times can be computed by B's node and the writer: the signing time is in the envelope, and the agreement time is the same on both nodes (checked, `sync.rs:638`). "Track end minus 7 days" alone could lock the EEP for 60 days when `after` names a payment. I checks the 30 days. Another value is no endorsement, and the commitment ends `not-endorsed`. Addition: with a correct date, A could still hold the card back until the last hour. So a card that comes too late to a running node does not count either ("Which endorsement counts"). OB-74, OB-91 and OB-92 are changed.

### P69 — blocker — A made-up refusal id turns off the proof

**Where:** change.md:1370, 1499 (rule 3), 1502, the issuer's steps (1430 ff.).

**Problem:** Rule 3 answers `refusal-missing`, "which is not a proof", when an
endorsement names a refusal that the caller does not have. I never checks the
ids in `after_refusals`. Line 1502 says that B's node wants the refusals. That
is true only for the node that receives that endorsement. A second key of A
checks nothing.

**Failure case:** A endorses v to B. A also endorses v to its own second key,
with one random id in `after_refusals`, and sends that request first. I reissues
to the second key. B gets `double-spend`. The pair names an unknown refusal, so
it is not a proof, on B's node and on the exchange.

**Fix:** The reissue request carries the refusals that the endorsement names. I
gives an error and signs nothing when one is missing, is not signed by I, or is
for another version. A `double-spend` refusal also carries the refusals that the
winner named, so a reader can check rule 3. Add the case to OB-74 and OB-80.

**Status:** Fixed, as proposed. The reissue request carries the refusals, and I gives an error when one is missing, not signed by I, or for another version. A `double-spend` refusal carries the winner's refusals. `refusal-missing` is now an error to the caller, not the answer "no proof". OB-74 and OB-80 are changed.

### P70 — major — An old refusal cancels a new buyer's endorsement

**Where:** change.md:1371 (what a refusal covers), 1432 (step 4).

**Problem:** A refusal covers every endorsement of its version that does not
name it, also one signed later. Only A decides what a new endorsement names. B
cannot know that a refusal exists.

**Failure case:** A once got a refusal that can go away (`eep-claimed` for an
open claim, or `version-unknown`). Later A endorses v to B and leaves the
refusal out. I answers B with the old refusal. It counts against nobody, or
against I. A's lock ends. One old refusal works against every later buyer.

**Fix:** For the two reasons that can go away, a refusal covers only the
endorsement that it answered. Any other endorsement is judged by the state at
that time. Limit these refusals by delay, as OQ 37 does. Add the case to OB-82
and OB-84.

**Status:** Fixed, as proposed. A refusal is now for the version (the state never goes back) or for one endorsement (`endorsement: "rec_…"`). The second kind never answers another endorsement. Limit: 5 a day for one version, then `retry-later`. OB-82 and OB-84 are changed.

### P71 — major — A late request can get an in-time request refused

**Where:** change.md:1432 (step 4), 1463 ("the state that they rest on never
goes back").

**Problem:** `eep-expired` does not rest on a state of the version. It rests on
the arrival time of one request. But its row is stored for the version, and step
4 gives it to every later request before I looks at that request's arrival.

**Failure case:** B's request reaches I before the expiry. A's own request for
the same endorsement arrives after it. I reads A's first and stores
`eep-expired`. B's request was in time, and gets that refusal. This is against
OB-83.

**Fix:** Judge the arrival of each request first. A stored `eep-expired` refusal
answers only a request that also arrived late. Add the two-request case to
OB-83.

**Status:** Fixed. Each request is judged by its own arrival. `eep-expired` is for one endorsement, and I signs it only 7 days after the late request. By then I has every request that a mailbox stored in time. OB-83 is changed.

### P72 — major — Waiting days are lost after 7 days

**Where:** change.md:1465 ("Days spent waiting"), OB-83, OQ 36.

**Problem:** A sender asks a mailbox to keep a message at most 7 days
([mailbox.rs:336](../../../../crates/router/src/proxy/mailbox.rs#L336)). After
that the request is gone. A new deposit, or a direct call, has a new arrival
time.

**Failure case:** The example of OQ 36: an EEP has 5 days left, and I comes back
after 10 days. B's first deposit ended on day 7. I sees only a request from day
7 or later, after the expiry, and refuses with `eep-expired`. OB-83 tests "10
days" and can pass only with a stored time that no real mailbox gives.

**Fix:** Let B's request carry the deposit proofs that B already keeps (its
`take:` row). I takes the earliest stored time that it can check. Say the limit
for an issuer with no mailbox. Change the OQ 36 example and OB-83 to fit.

**Status:** Fixed, as proposed. Checked in `mailbox.rs:336`: 7 days. B's node sends the proof of its first deposit with a later request (`first_deposit`), and I checks it with the deposit proof check that exists. The limit for an issuer with no mailbox is in the text, in OQ 36 and on the quote card. The example of OQ 36 is right with this proof. OB-83 is changed.

### P73 — major — A split part does not come back after a restore

**Where:** change.md:1898 (the holdings request), 1619 ("How A and B accept
them"), OB-118.

**Problem:** The text says that I also sends the parts of a split that name A.
The built node sends every version-1 part to the split path
([receive.rs:325](../../../../crates/roym_obligation/src/app/receive.rs#L325)),
which needs a row of the node's own split request
([receive.rs:452](../../../../crates/roym_obligation/src/app/receive.rs#L452)).
A holdings answer has no such row, so the part is dropped. The new rule for
parts needs a `take:` row or a lock, which a restore can lose. The built code
has this gap today for an ordinary split: OB-33 says that a holdings request
brings back every live EEP, and it does not bring back a split part. (From
reading the code. Not run.)

**Failure case:** A restores a backup from before a partial transfer and asks I.
A's node stores the closed version and drops A's own part. The wallet no longer
shows the rest, and asking again changes nothing. The same happens to B's part.

**Fix:** Accept a split part that answers this node's holdings request, with the
checks that any other version gets there (issuer and holder). Add a partial
transfer to OB-118 and a split to the holdings test. Also: when I does not know
a listed version, answer `version-unknown` for it. Else A can never pass that
EEP.

**Status:** Fixed. The split part is OB-124, which was added after this round. For a listed version that I does not know, I sends a signed `version-unknown` decline, only to a requester that it knows as a holder. The holder's node then takes a decline for a holdings request. This opens the way to pass the EEP. OB-118 has both cases, and a partial transfer.

### P74 — major — The loser's endorsement has no countersign now

**Where:** change.md:1390 ("Countersigns"), the countersign table.

**Problem:** A refusal no longer names the endorsement that it refuses. So B's
endorsement has no record of another person with a time. A record with no
countersign stops counting after its key is revoked as compromised.

**Failure case:** A signs B's endorsement with a delegated key used only for
this. After the double spend, A revokes that key as compromised, from a time
before the signature. B's endorsement no longer counts, and the proof fails.

**Fix:** Count B's reissue request as a countersign of the endorsement that it
names, as an acknowledgement counts for a version. Put the request in the
evidence. Add a test.

**Status:** Fixed, as proposed, with a stronger one beside it. B's reissue request is a countersign of the endorsement. The mailbox's stored time of that call is one too, because the call carries the endorsement. The request is in the evidence. New row OB-125.

### P75 — minor — Track ends do not follow a chain of `after`

**Where:** change.md:1585 (the table of track ends).

**Problem:** The rule moves the end of a commitment that names a transfer. A
commitment that waits for **that** commitment keeps 30 days.

**Failure case:** A gives an EEP, then B pays, then A teaches the lesson. The
payment can end on day 44. The lesson ends on day 30, against A.

**Fix:** When a chain of `after` reaches a transfer, each commitment in it ends
at least 7 days after the ones it names. Add the chain to OB-120.

**Status:** Fixed, as proposed. The rule holds for a whole chain of `after`, with the example. OB-120 is changed.

### P76 — minor — A double-spend refusal with no proof has no view line

**Where:** change.md:1596 (the view table), OB-122.

**Problem:** The table has a line for `double-spend` with a proof, and one for a
reason that does not hold (about I). It has none for a `double-spend` that holds
but is no proof. The text says that this counts against nobody.

**Failure case:** A developer shows it as "refused without a valid reason", and
an honest I is blamed.

**Fix:** Add the line "the issuer says it was already passed on", about nobody.

**Status:** Fixed, as proposed. Also a line for `endorsement-ended`, about nobody. OB-122 is changed.

### P77 — minor — H1 PR 1 writes the ADR before its questions are decided

**Where:** change.md:2234 (H1, PR 1), 2195 (OQ 35).

**Problem:** OQ 35 says that the ADR is written after questions 24 to 32 are
decided. H1 PR 1 writes it and needs only 24, 26, 27, 30 and 34 to 37.

**Failure case:** PR 1 stops at the ADR, or the ADR fixes a rule that the owner
has not decided.

**Fix:** Make PR 1 need OQ 24 to 32, or say that the ADR leaves out what is not
decided.

**Status:** Fixed. The owner decided every question on 2027-01-01, so PR 1 waits for none.

### P78 — minor — Option A: leg 2 can move after the transfer ended

**Where:** change.md:1717.

**Problem:** Leg 2 ends 30 days after leg 1, so up to 60 days after the
agreement. With no `after` between the two commitments, its track ends on day
37. The track-end text says that I cannot move an EEP after its transfer ended.

**Failure case:** I2 reissues leg 2 on day 50. The commitment already reads
`ended-unconfirmed`.

**Fix:** Let the commitment of leg 2 name leg 1 in `after`, or end leg 2 seven
days before its track end. This matters only with OQ 32 option A.

**Status:** Closed. The owner chose OQ 32 option B, so there is no second leg. The design of option A is removed, and OB-106 says "Not built".

## Fix session round 11 — Claude Opus 5.6 (Claude Code), 2027-01-01

Worked on `26dd0487`, with the OB-124 edits that were in the working tree. All 12
findings are right. 11 are fixed in [change.md](change.md), and P78 is closed by
an owner decision. With P72, P75, P76, P73 and P77, the open parts of P54, P55,
P57 and P64 are fixed too. No code is changed.

**The largest changes:**

- A fixed rule gives the end date of an endorsement, and both parties check it
  (P68).
- A refusal is for the version or for one endorsement (P70).
- A second endorsement always needs the issuer's signed answer to the first one,
  so the proof needs no time rule for a used endorsement (P67).
- The request carries the refusals and the first deposit proof (P69, P72).

**Owner decisions, 2027-01-01:** questions 24 to 37 are decided, all as
recommended. The owner's comments: 26 gets one more cost (split first, then
pass). 27 and 32 need the fix of P68. Each question has its decision line.

**Criteria:** new row OB-125. OB-106 is not built. Changed rows name round 11.
Four rows are added to the deferred backlog for what M08H leaves out.

**Please check first in the next round:** "Which endorsement counts" (the
`overdue` mark), the order of the table of the issuer's answers, and the 7-day
wait before `eep-expired`. They are new.

## Doc review round 12 (H0 round 3, fixes check) — Claude Sonnet 5.6, 2027-01-01

Checked [change.md](change.md) at `b391c582` on
`docs/m08h-h0-eep-transfer-change-doc`. "change.md:N" is a line of that
version. I read the whole change of the fix session. I checked two code links
(`sync.rs:638`, `decline.rs:20`) and the size limit of a mailbox message.
`cargo xtask check-change-docs` passes. I ran no test and no node.

**Summary:** all 12 findings of round 11 are confirmed. The open parts of P54,
P55, P57 and P64 are fixed with them. There are 3 new findings: 0 blocker, 0
major, 3 minor. **3 items are open.** Each needs one or two sentences.

### The fixes

| Finding | Result |
| --- | --- |
| P67 | Confirmed. A used endorsement has no time rule, and an honest A needs the issuer's signed answer before it endorses again. |
| P68 | Confirmed. The end date follows a rule that B's node and the writer check. The new late mark has P81. |
| P69 | Confirmed. The request carries the refusals, and the issuer checks them. |
| P70 | Confirmed. A refusal of one endorsement answers no other one. P80 is about an old quote. |
| P71 | Confirmed. A late request no longer answers one that was in time. |
| P72 | Confirmed. The proof of the first deposit fits in one mailbox message. |
| P73 | Confirmed, both points. |
| P74 | Confirmed. |
| P75, P76, P77 | Confirmed. |
| P78 | Confirmed closed. Option A is removed. |

The owner decisions on questions 24 to 37 follow the recommendations. I have no
new view on them.

### P79 — minor — OB-81 does not know `endorsement-ended`

**Where:** change.md:239 (OB-81), 1382.

**Problem:** OB-81 says that the reason type has exactly the four allowed values,
and `version-unknown`. The record now also has `endorsement-ended`.

**Failure case:** H1 writes the type and its test from OB-81. Then the issuer
cannot sign `endorsement-ended`, and after an endorsement ends A can never pass
the EEP again.

**Fix:** Name `endorsement-ended` in OB-81, as a value that is no allowed reason
and counts against nobody.

**Status:** Fixed, as proposed. OB-81 names `endorsement-ended` as a value that is no allowed reason and counts against nobody.

### P80 — minor — An old quote can stop an honest A's endorsement

**Where:** change.md:1596 (`transfer-check`), 1611 ("its fields match").

**Problem:** A's endorsement must name every earlier refusal. It counts only
when its refusals are those of the quote. No step checks that the quote holds
all of them.

**Failure case:** A makes a quote for B2. Before B2 accepts, A's transfer to B1
is refused, because a claim was open. Then B2 accepts the old quote. If A names
the refusal, the endorsement does not match the quote, and the commitment ends
`not-endorsed` against A. If A does not name it, A's node breaks OB-78.

**Fix:** `transfer-check` and the lock step refuse a quote that does not hold all
the refusals that A has for this version. The person then makes a new quote. Add
the case to OB-92.

**Status:** Fixed, as proposed. `transfer-check` and the lock step refuse a quote that does not hold every refusal that A has for this version (`quote-misses-refusal`), and no deal is formed. OB-92 is changed, with a case for each author of the quote.

### P81 — minor — The late mark can blame A when B's node was off

**Where:** change.md:1613 ("it did not come too late"), OB-91.

**Problem:** "A running node marks the commitment `overdue`." A node that was off
for weeks is running again. It can write the mark before the card from A
arrives. The text and OB-91 say that no mark is written in this case.

**Failure case:** A sends the card on day 0. B's node is off until day 26. It
starts, writes the mark, and then gets the card. 4 days are left, so the card
does not count. If the issuer does not answer in those days, the commitment ends
`not-endorsed` against A.

**Fix:** Write the mark only when B's node has run for one full day after the 7
days ended, and no card came. A's retries can arrive in that day.

**Status:** Fixed, with one change. The mark needs 24 hours of running time after the 7 days. The time is counted in total, not in one stretch. Otherwise a node that runs only some hours a day would never write the mark, and A could hold the card back against it. OB-91 has your case and the 8-hours-a-day case.

## Fix session round 12 — Claude Opus 5.6 (Claude Code), 2027-01-01

Worked on `7f834825`. All 3 findings are right and are fixed in
[change.md](change.md). P81 differs from the proposal in one point: the running
time is counted in total. OB-81, OB-91 and OB-92 are changed in place. There is
no new row and no owner question. No item of this file's M08H rounds is open.

## Doc review round 13 (H0 round 4, fixes check) — Claude Sonnet 5.6, 2027-01-01

Checked [change.md](change.md) at `b81ac41b` on
`docs/m08h-h0-eep-transfer-change-doc`. I read the whole change of the fix
session. I checked the facts behind the P81 fix in the code:

- `transaction.drive` runs every 30 seconds
  ([roym.toml:100](../../../../crates/roym_core/app/roym.toml#L100)).
- A card that did not arrive is tried again with at most 5 minutes between tries
  ([outbox.rs](../../../../crates/conversation/src/outbox.rs), `backoff_for_age`).
- A card that still waits in a mailbox at its deadline goes back to direct
  sending ([parked.rs](../../../../crates/conversation/src/outbox/parked.rs)).

`cargo xtask check-change-docs` passes. I ran no test and no node.

**Summary:** P79, P80 and P81 are confirmed fixed. There is no new finding.
**0 items are open.** The doc review of H0 is closed.

| Finding | Result |
| --- | --- |
| P79 | Confirmed. OB-81 names `endorsement-ended`. |
| P80 | Confirmed. The check and the lock step refuse an old quote. OB-92 tests it. |
| P81 | Confirmed. Counting the time in total is better than my proposal. |

**One note for the H1 plan (not a finding):** "The lock step checks the same
again" must mean the whole `transfer-check`, also `ask-issuer-first`. The last
sentence of that rule depends on it.

## Doc review round 14 — Claude Sonnet 5.6, 2027-01-02

Checked commit `ca49f1e5` on `feat/m08h-h1-eep-transfer`. It changes the H3
design: EEPs also match by trade (category) and area. The owner decided that,
so this round does not ask it again. "change.md:N" is a line of that version. I
read the commit, [change.md](change.md), slice H3 of the M08H `task.md`, and the
code that H3 builds on. `cargo xtask check-change-docs` passes. I ran no test
and no node.

**Summary:** 0 blockers, 4 major, 9 minor. **13 items are open.**

- **Major:** P82 (`eep` cannot be added to the taxonomy), P83 (the `eep` block
  has no stored columns), P84 (a swap quote cannot get the other person's EEP),
  P85 (privacy of issuer lists).
- **Minor:** P86 to P94.

### What was checked and found correct

- **The direction of the category rule.** "The want's category is the same as,
  or under, the offering's" is the rule for goods today
  ([in_return.rs:93](../../../../crates/roym_core/src/browse/in_return.rs#L93)).
  The filter of an offering query adds the group of each code, and the filter of
  a want query adds the children
  ([in_return.rs:66](../../../../crates/roym_core/src/browse/in_return.rs#L66)).
  So the same method gives one answer in SQL and in the evaluator for a group
  and its child, in both directions.
- **Entry cases.** "Only issuers" and "only categories" do not fit, in SQL and
  in the evaluator. Both lists mean "either one". A stored entry with two empty
  lists is found by the "any" token. A query entry with two empty lists has one
  problem, see P86.
- **Matching reuses one rule.** `query_for_want` copies the want's `gives` into
  `in_return`
  ([matching.rs:28](../../../../crates/roym_core/src/matching.rs#L28)), so the
  entry rule reaches search and both match jobs.
- **A want for a service.** A want that does not name `eep` never matches an
  offering whose only category is `eep`: the category test is on the intent's
  own categories
  ([eval.rs:106](../../../../crates/roym_core/src/browse/eval.rs#L106)). Browse
  and search with no category do list EEP offerings beside services. That is
  right for browse. The two holes are in P89 and in the fix of P82.
- **The area rule.** A want has one area. Its query sets `include_remote`
  ([matching.rs:41](../../../../crates/roym_core/src/matching.rs#L41)), so a
  remote offering of an EEP also matches. The one hole is P91.
- **Sizes.** 16 DIDs per list pair stay far under the 64 KiB signed payload.
  The filters stay under the depth limit of 10
  ([filter.rs:20](../../../../crates/data_db/src/filter.rs#L20)). The limits of
  the query do have a problem, see P87.
- **Agree as listed.** It needs a currency entry with a payee today
  ([as_listed.rs](../../../../crates/roym_core/src/intent/as_listed.rs)). So an
  offering that accepts only EEPs is refused already. OB-111 covers the others.
- **Redemption by a holder who never talked to the issuer.** The button exists:
  it shows when the node holds a live EEP of the offering's owner
  ([demand_form.ts:109](../../../../crates/roym_web/ui/src/shop/demand_form.ts#L109)).
  A search hit has **Open shop**
  ([hit_card.ts:104](../../../../crates/roym_web/ui/src/exchanges/hit_card.ts#L104)).
  Steps 6 and 7 of story 84 follow from M08E.
- **The swap order.** The second person's node endorses by itself after the
  first reissue (change.md:1753). Step 4 of the story agrees.
- **The first matches.** `find-for-want` does not need the offering's `notify`,
  so step 3 works right after Asha publishes.
- **Backlog.** The two new rows agree with "Known limits".

### P82 — major — `eep` cannot be added to the taxonomy as the design says

**Where:** change.md:1797 ("the new base category `eep`"), OB-110.

**Problem:** The base taxonomy has two levels. A category with no parent is a
group, and a group must have a child
([taxonomy.rs:159](../../../../crates/roym_core/src/taxonomy.rs#L159),
[taxonomy.rs:191](../../../../crates/roym_core/src/taxonomy.rs#L191)). A new
top-level `eep` is refused with `GroupWithoutChildren`.

**Failure case:** H3 adds `{ "code": "eep" }` to `base.json`. The file does not
load, `taxonomy::base()` returns nothing, and `exchange.search` answers "the
base taxonomy did not load".

**Fix:** Say where the code goes. For example: a new group `promise` with one
child `eep`. No other code goes into this group, so no service want can reach
`eep` through a group. Add both codes to the Hub labels. (Or change the group
rule, and say so.)

**Status:** Fixed as proposed. H3 adds the group `promises` with one child, `eep`. The code `promises` is also refused as a category of an intent.

### P83 — major — The `eep` block has no stored columns, so the caps lose matches

**Where:** change.md:1805 ("so that browse, search and want matching use one
rule"), 1814.

**Problem:** The design gives tokens for the `eep` **entry** only. It gives no
stored column and no SQL clause for the `eep` **block**. The stored columns have
no place for it
([columns.rs:23](../../../../crates/roym_core/src/browse/columns.rs#L23)). All
EEP intents have the one category `eep`, and the read limits apply before the
evaluator:

- search reads a limited number of rows and then evaluates them
  ([browse_ops.rs:257](../../../../crates/roym_exchange/src/app/browse_ops.rs#L257)),
  200 offerings;
- the offering job picks standing wants by category only
  ([offering.rs:266](../../../../crates/roym_exchange/src/app/matching_jobs/offering.rs#L266)),
  at most 500
  ([matching_jobs.rs:41](../../../../crates/roym_exchange/src/app/matching_jobs.rs#L41));
- friends' wants are picked the same way
  ([forwarded.rs:166](../../../../crates/roym_exchange/src/app/matching_jobs/forwarded.rs#L166)).

Today the category of a want for a plumber narrows these reads. For EEPs, every
trade is in one group of rows.

**Failure case:** An exchange holds 300 offerings of EEPs of many trades.
Binod's is not among the rows that Asha's search reads. She does not find it.
The same for the other direction: with 500 open wants for EEPs, Binod's new
offering may never reach Asha's want.

**Fix:** Add the block to the stored columns, for offerings and wants: issuer
and category tokens (with their own prefixes), currency, face value and expiry.
The read clauses (results, facets, other currency) filter on them. The offering
job and the friends' job select wants by these tokens. `query_for_want` copies
the block, and the browse item carries it. The table test of OB-109 also
compares SQL and evaluator for the block.

**Status:** Fixed as proposed. "Stored columns" names the columns, the three reads and the two jobs. OB-110 tests it with more rows of other trades than the read limits.

### P84 — major — A swap quote cannot get the other person's EEP

**Where:** change.md:1595 (`version_envelope`), 1883 ("Give an EEP I hold"),
2725 (step 4 of story 84). OB-92, OB-105.

**Problem:** A quote needs the version envelope of every EEP that it passes. In
a swap, one person writes the quote, so that person needs the other person's
version. No rule and no screen brings it there before the quote. Today the only
`eep` card goes from the issuer to the holder
([eep_issue.rs:345](../../../../crates/roym_transaction/src/app/eep_issue.rs#L345)).
The design adds one from A to B (OB-116), but that is the new version, after the
reissue. A person cannot forward an `eep` record
([record_forward.rs:21](../../../../crates/roym_core/src/record_forward.rs#L21)).
The quote form offers only EEPs that its own node holds. OB-92 and the H1 plan
test "B as the author of a quote where A gives", but B has no way to make that
quote.

**Failure case:** Story 84, step 4. Binod writes the quote. He can add Pavan's
EEP. He cannot add the line for Tara's EEP that Asha holds. The same for Asha.
No swap can be formed in the Hub.

**Fix:** Add a screen and a rule, in H1 PR 2 or H2: a holder sends a held
version to one person in a chat ("Show this EEP"). The receiving node checks
I's signature, keys, and that the holder is the sender. The quote form then
offers "An EEP that <name> showed me". The card passes nothing. Write the steps
of story 84 step 4: Asha asks from the offering, shows her EEP, Binod writes
the quote, Asha accepts. Also say that Tara and Pavan publish at the same
exchange as Binod, or step 3 cannot find Pavan's offering.

**Status:** Fixed. New criterion OB-126 in H2: a holder shows a held EEP to one person in a direct chat. Story 84 has the new steps, and all four people use one exchange. The card also carries the issuer's earlier refusals, because a quote must hold them.

### P85 — major — Issuer lists publish who holds whose EEP, and the table does not say it

**Where:** change.md:1782 ("the Hub asks a person who gives an EEP to name
both"), 1937 (privacy table).

**Problem:** The table has one row for H3 listings, about readers of an
offering. Two cases are not there:

- A want with `gives: eep { issuers }`, or an offering with `accepts: eep
  { issuers }`, is public. A want also has an area, and it can go to friend
  exchanges. Readers learn that this person can give an EEP of that issuer.
  The design tells the Hub to ask for the issuer.
- The issuer is a third person. The offering names the issuer, with a trade and
  an area that the seller chose. Nobody asks the issuer, and the issuer cannot
  remove it. Any person can publish a false one.

**Failure case:** Asha only wants a plumber's EEP. Her want also says that she
can give an EEP of Tara. Every reader of the exchange learns that a person near
this place holds a promise of that teacher.

**Fix:** Add a row for readers of a want and of an `accepts` list, and one for
the named issuer. The Hub fills in the trade, leaves the issuer out unless the
person adds it, and says before publishing what readers learn when it is
added. An entry with only categories does not fit an entry with only issuers,
and the Hub says that too. Record the issuer's case as a known limit (the
exchange owner can hide an offering).

**Status:** Fixed. The privacy table has three new rows. The Hub leaves the issuer out of in-return terms and shows a notice when it is added. The issuer's case is a known limit with a backlog row.

### P86 — minor — A query entry with two empty lists needs the plain `eep` token

**Where:** change.md:1782 ("an entry with two empty lists adds a token for
'any'").

**Problem:** A query entry with two empty lists fits every stored `eep` entry.
The design names a token for each issuer, each category and "any". It does not
say that every stored `eep` entry also keeps the token `eep`
([in_return.rs:25](../../../../crates/roym_core/src/browse/in_return.rs#L25)).
Without it, the filter cannot ask for "any `eep` entry".

**Failure case:** A person browses with "I give an EEP" and names nothing. The
evaluator fits an offering that accepts only `tuition`. The SQL filter does not
return it.

**Fix:** State the token list: every `eep` entry stores `eep`; each issuer and
category adds one token; an entry with two empty lists adds "any". A query entry
with no lists asks for `eep`. A query entry with lists asks for "any", its
issuers and its categories.

**Status:** Fixed as proposed, with a table of the tokens.

### P87 — minor — The 8 category limit of a query can refuse a valid want

**Where:** change.md:1772, 1789, 1805.

**Problem:** A query counts the category codes of all its `in_return` entries
together, at most 8
([browse.rs:387](../../../../crates/roym_core/src/browse.rs#L387)). A want can
have 8 codes in its goods entry and 8 in its `eep` entry, and its `gives`
become `in_return`. The design does not say if the new codes count, and it gives
no limit for the lists of a query or of the block filter.

**Failure case:** H3 adds the `eep` codes to the same count. A valid want with 6
goods codes and 3 trades is refused by the exchange when its owner looks for
matches.

**Fix:** Say that each `eep` entry has its own limit of 8 issuers and 8
categories, that `BrowseQuery.check` tests these and the block filter, and that
the shared count of 8 stays for goods only.

**Status:** Fixed as proposed. Each `eep` entry has its own limits. The shared 8 stays for goods.

### P88 — minor — A DID is a safe token only with a strict check

**Where:** change.md:1771, 1788.

**Problem:** A real `did:key` uses letters and digits only, so it is safe in a
token string. But the check today accepts any text after `did:key:`
([person.rs:120](../../../../crates/roym_core/src/person.rs#L120)), with no
length limit. Tokens are split by `|`, and the filter is a `LIKE` pattern with
no escape
([filter.rs:379](../../../../crates/data_db/src/filter.rs#L379)). `LIKE` also
ignores letter case. The evaluator runs after SQL, so no wrong result is
shown. But SQL and the evaluator disagree, and false rows use the read limits.

**Failure case:** An offering names the "issuer" `did:key:x|eep`. SQL returns
it for a query where the evaluator refuses it.

**Fix:** Each issuer in an entry, a block and a query is `did:key:z` and base58
characters only, at most the address limit. Say that the SQL filter may return
more rows than the evaluator (letter case), and never fewer.

**Status:** Fixed, with another length limit: 120 characters after the prefix, as `MAX_DID_KEY_LEN` in link.rs. The text says that SQL can return a row too many, never one too few.

### P89 — minor — `eep` without a block, or beside other categories, is not refused

**Where:** change.md:1797 ("Such an intent has exactly one category"), OB-110.

**Problem:** The rule is about an intent that has the block. No rule refuses the
category `eep` on an intent with no block, or `eep` in a goods-or-service entry.
A want matches any one of its categories.

**Failure case:** A want has the categories `plumbing` and `eep` and no block.
It matches offerings of EEPs of every trade. So "a want for a service never
matches an offering of an EEP" is not true for it.

**Fix:** `eep` is a category of an intent if and only if the intent has the
block, and then it is the only one. Refuse `eep` in goods-or-service entries. A
block filter refuses an item with no block.

**Status:** Fixed as proposed. The group code is refused in the same places.

### P90 — minor — The block filter has no rule for a want query

**Where:** change.md:1805.

**Problem:** "The browse query gets the same block as an optional filter." The
matching rule is only for offerings. A query can also ask for wants. For a want,
the stored block has a face value range and an earliest expiry, so the
comparison goes the other way, and the design does not give it.

**Failure case:** A builder uses the offering comparison for a want query. A
holder of a ₹300 EEP searches wants and gets wrong results or none.

**Fix:** Either say how a want query compares (the asked face value is inside
the want's range, and so on), or refuse the block filter on a want query.

**Status:** Fixed with the first option. A query for wants takes the place of the offering in the one comparison. The offering job needs this direction too.

### P91 — minor — An offering of an EEP can have no area

**Where:** change.md:1799.

**Problem:** "No field is added." An offering's location is optional. A want
query always has an area, and an offering with no area and no remote flag never
matches it
([eval.rs:20](../../../../crates/roym_core/src/browse/eval.rs#L20)).

**Failure case:** Binod publishes without an area. His offering is listed, but
Asha's want never finds it. The card also says "in this area" with no area.

**Fix:** An offering with the block needs a location with at least one area, or
`remote`. The intent check refuses it otherwise.

**Status:** Fixed as proposed.

### P92 — minor — An offering of an expired EEP stays listed

**Where:** change.md:1795, 1801 to 1803, 1811.

**Problem:** The Hub offers to withdraw when the EEP is passed or returned, not
when it expires. Browse without the block, and a want with an old
`expires_after_secs`, both accept an expired EEP.

**Failure case:** A year later, readers still see the offering. A buyer gets a
quote, and the check then refuses it (`not expired`).

**Fix:** An offering of an EEP whose expiry is past never matches and is not in
a browse answer. State it in the rule and in the table test.

**Status:** Fixed as proposed. The Hub also offers to withdraw the offering when the EEP expires.

### P93 — minor — A match does not check the currency of the EEP given in return

**Where:** change.md:1818 ("Known limits").

**Problem:** The `eep` entry has no currency. A swap needs both EEPs in the
currency of the agreement (change.md:1748). The known limits name the area and
the face values, not the currency.

**Failure case:** The match says that the two fit. The other EEP is in another
currency, so no single agreement can hold both lines.

**Fix:** Add it to the known limits and to the backlog row about swaps, and let
the Hub show the currency problem in the quote form.

**Status:** Fixed as proposed.

### P94 — minor — Two places still describe the old `eep` entry

**Where:** change.md:528; [roym-value-exchange](../roym-value-exchange/change.md)
line 290.

**Problem:** change.md:528 says that the entry "is about issue only". With H3,
"I take EEPs of these people" also covers an EEP that the buyer holds and
passes. The paragraph also does not say if the quote form offers an
`eep-issue` line when the buyer is not in the lists. The overview says "a want
for EEPs of one issuer".

**Failure case:** A builder follows line 528 and offers only an `eep-issue` line
for an offering that accepts the EEPs of plumbers.

**Fix:** Say in that section that from H3 the entry covers issue and transfer,
and when the quote form offers each line. In the overview, write "of one issuer,
or of a trade in an area". H3 already edits roym-intents and
roym-intent-matching; the sentence about the exact issuer
([roym-intent-matching](../roym-intent-matching/change.md), line 121) changes
there too.

**Status:** Fixed in both places. The form never hides a line, because the lists are a hint. roym-intent-matching describes what is built, so H3 changes its sentence. "Who owns the shared criteria" says so.

## Fix session round 14 — Claude Opus 5.6 (Claude Code), 2027-01-02

Worked on `06e6c7c8`. All 13 findings are right, and all are fixed in
[change.md](change.md). I checked the code facts of P82, P83, P87, P88 and P91
again. Each finding has its answer in its **Status** line. No code is changed.

**The largest changes:**

- H2 gets a new part: a holder shows an EEP to one person (P84, OB-126). It
  adds a record, a card and a screen.
- The exchange stores columns for the `eep` block, and the two match jobs use
  them (P83).

**Where the fix differs from the proposal:** P88 (the length limit) and P94
(the sentence in roym-intent-matching changes in H3, not now).

**Please check first in the next round:** the rules of `shown-eep`, and the
comparison for a query that searches wants. They are new.
