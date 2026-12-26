# Roym reputation — review

*Reader: the author of the reputation change document, the fix session, and the project owner.*

Documents: [change.md](change.md) and
[ADR-0032](../../../decisions/0032-disclosure-of-deal-evidence.md).
Rules for this file: [session-strategy.md](../../session-strategy.md), section
"The review file". Finding ids are P1, P2, … and are never renumbered.

## Doc review round 1 — Claude Opus 5.6 (Claude Code), 2026-12-26

Checked against the code at `8f028142`, the tip of
`claude/roym-reputation-change-doc-cd3c96`. The branch changes only docs, so the
code is the same as `main` at `1cb8ffe2`. "change.md:N" is a line of the draft.
"ADR" is ADR-0032. The drafts were written by Claude Opus 5.5, so this is a
review by a different model.

**Summary:** 3 blockers, 20 major, 11 minor. All are open.

The three blockers have one common cause. The design trusts something that one
party controls: the caller's identity (P1), a deal that only one party signed
(P2), and a progress snapshot that only one party signs (P3).

### What was checked and found correct

- **Links.** Every file link, line link and anchor in both documents resolves,
  and each line link points at the item the text names.
- **Facts 1 to 17** of change.md match the code, with two small gaps (P32).
- **Hidden and visible terms.** The ADR's lists for the terms and for each
  commitment match `crates/roym_core/src/disclosure.rs`. Other visible fields
  are missing from the ADR (P12).
- **No grant today.** `deal.present` adds a disclosure for every path in
  `show`, with no check.
- **Option A.** `eep::resolve` closes the EEP when the issuer claimed the
  delivery. "Not received" needs no change there (RP-14).
- **Service edges.** `transaction` to `profile` makes no cycle.
- **Category facts.** The base taxonomy has 14 top-level codes.
  `physiotherapy` is under `health`, and `legal-help` is under `professional`.
- **Criteria.** Each RP row refines the right VX, EX, AG or OB row. VX-37 to
  VX-44, VX-51 to VX-53 and EX-9 each have at least one RP row. VX-37 also
  covers opinions, but no RP row does (P2).
- **Owner rules.** No merged score, no migration, no legal gate, and nothing
  presents an EEP as an investment. The `on_behalf` trust rule is not narrowed.
  P1 is about where that proof can be used, not about who may use it.
- **Both builds.** The record checks are pure code in `roym_core`, so the WASM
  and native builds can share them. The deposit proof is the exception (P10).
- **Change-doc gate.** `cargo xtask check-change-docs` passes.

**Sizes measured.** A throwaway test (not committed) signed real records with
delegation certificates. The numbers are bytes of the evidence record's JSON
payload.

| Commitments | Two receipt halves + snapshot | + quote | + two settlement halves for each commitment | + 2 EEP versions |
| --- | --- | --- | --- | --- |
| 1 | 6 147 | 8 290 | 10 777 | 13 638 |
| 4 | 10 347 | 14 311 | 24 259 | 27 120 |
| 8 | 15 947 | 22 339 | 42 235 | 45 096 |
| 16 | 27 168 | 38 423 | 78 229, refused | 81 090, refused |

"Refused" means that signing fails. An envelope payload may hold at most
65 536 bytes (`crates/signed_record/src/envelope.rs:7`).

### Owner questions — reviewer view

These are the reviewer's views. The owner has answered all seven questions. The
views do not change those answers.

1. **Size cap.** Agree with 64 KiB. The formula gives exactly that: 27 120
   doubled and rounded up is 65 536. But legal deals exist that do not fit
   (P13).
2. **Price history.** Agree. The backlog row that the answer asks for is
   missing (P31).
3. **Default `ask`.** Agree. It needs the rules in P18, so that an answer does
   not show a sealed opinion.
4. **A bid that names another home exchange.** Agree with the notice. It is not
   enough alone. An enquiry quote has the same problem and shows no notice (P8).
   The notice also cannot say that a party runs the exchange (P9).
5. **End of the writing window.** Option (a) is the right goal. The way the
   exchange learns "final" is not safe (P3). The 180-day cap can end before a
   deal that is booked far ahead (P21).
6. **Where the code lives.** Agree with keeping it in `exchange`. G1 should
   measure evidence and opinions together, or the owner sets the limit twice.
   Decide P10 first, because a new host import also adds code.
7. **No relay.** Agree. A direct call works. It needs signer-based identity (P1)
   and a retry when the home exchange is offline (P23).

### Findings

#### Blockers

- [x] **P1 — blocker. The person checks cannot be built as written.**
  *Where:* change.md:254-255, 261, 284-285.
  *Problem:* The tables say "caller is the subject", "caller is the author" and
  "caller is a party". Check 1 says the signer "is the verified caller, or the
  caller presents an on-behalf proof". On the wire, the verified caller is the
  routing id of the calling **service**. `crates/roym_core/src/admit.rs:54` says
  it is "never a person". A guest also cannot read an on-behalf proof. ADR-0016,
  Amendment 3, says that only `resolve-relation` reads it, and
  `invocation.wit` does not give it to the guest.
  *Failure case:* Asha's node sends her evidence. The caller is her `exchange`
  service, and the signer is Asha. The two DIDs are never equal, so check 1
  refuses every honest record. If a builder removes the check, `opinion-state`
  shows a revealed opinion to any verified caller.
  *Fix:* For writes, the envelope's issuer is the person, as in
  `exchange.publish`. The caller only pays the wire slot. Any caller can send an
  old envelope again, so add a rule: the same envelope is a no-op, and an older
  one never replaces a newer one. For `opinion-state`, take a signed request
  record. It names the agreement, the exchange, the caller's routing id and a
  time, and it expires after a few minutes. `eep-holdings-request` is a model.
  Remove the on-behalf sentence from check 1. This does not narrow the
  `on_behalf` trust rule, because that rule is about a different check.
  *Status:* Fixed (c7fcb586). Every write after the first must name the stored id in `supersedes`; replaced ids are refused for ever; a replay is a no-op with no daily budget (RP-5, Records).
  *Still wrong (round 1 confirm):* The person is now the envelope's issuer,
  and the state request is signed. Both are right. One part is missing.
  change.md:275 says "an older version never replaces a newer one", but no
  rule does this. RP-5 accepts an equal `seq`, and only the record that is
  stored now is a no-op. A new response replaces the old one with no order at
  all (RP-8). Withdrawals, and revisions that keep the rating, have no order
  either.
  *Failure case:* Ravi publishes evidence (version 1). Later he publishes
  version 2 with `not_received`. The snapshot did not change, so `seq` is
  equal. Asha saved version 1 from the open read. She sends it to
  `publish-evidence`, which is `VerifiedOnly`. Version 1 replaces version 2,
  and Ravi's complaint is gone. Readers see only "changed on". If a replay
  counts in the daily limit, Asha can also use all of Ravi's 20 records.
  *Fix:* A replacement must have a later signing time than the stored record,
  or must name the stored record id in `supersedes`. Keep the ids of replaced
  records and refuse them. State this for evidence, response, withdrawal and
  opinion. Add a Service test: an older envelope that is sent again changes
  nothing and uses no daily budget.


- [x] **P2 — blocker. Nothing checks that the other party agreed.**
  *Where:* change.md:118 (RP-4), 131 (RP-15), 259-268, 317.
  *Problem:* The design relies on "the presentation verifies". A presentation
  with only a quote verifies (`presentation/verify.rs:429-440`), and so does
  one with only the quote author's receipt half (`verify.rs:441-452`). One
  person can sign both alone. No check asks for the other half. No RP row gives
  admission checks for an opinion at all.
  *Failure case:* Mallory signs a quote that names Asha as counterparty and an
  exchange as home. Asha never answers. Mallory publishes evidence and a rating
  of 0 about Asha. This breaks VX-37 and needs no second identity.
  *Fix:* Require both receipt halves, one signed by each party, over the same
  agreement and the same terms. Refuse a snapshot whose deal is `not-formed`.
  Use a new code, for example `agreement-not-proved`. Apply it to evidence,
  opinions and contact answers. Add an RP row for opinions with the checks of
  RP-4, and a test with a quote-only presentation.
  *Status:* Fixed (39ca5964)

- [x] **P3 — blocker. One party controls when the writing window ends.**
  *Where:* change.md:133 (RP-17), 287-289, D-RP-6.
  *Problem:* "Final" comes from the progress snapshot. Only the quote author's
  node writes snapshots. The text says a held-back snapshot does no harm,
  "because the other party can send its own". The counterparty can only send a
  snapshot that the author signed and gave to it. The window also starts from
  the snapshot's **signing time**, which the author chooses.
  `signed_record/src/verify.rs` refuses a time in the future, but not a time in
  the past. The text says the windows are "on the home exchange's clock", so it
  also contradicts itself. And a snapshot that leaves commitments out verifies
  (`verify.rs:526-533` checks only for extra ones), so "every commitment is
  final" is true for an empty list.
  *Failure case 1:* Asha is the quote author and did bad work. She signs a
  snapshot dated 20 days ago in which every commitment is final. She sends it
  with a good opinion. The window has already ended. Ravi can never write. This
  breaks RP-22 and VX-42.
  *Failure case 2:* Asha never sends a final snapshot to Ravi and writes no
  opinion. Ravi's bad opinion stays sealed for up to 187 days.
  *Fix:* Use the time at which the exchange **received** the proof, never a
  signing time. Every commitment of the terms must be in the snapshot. A
  snapshot that one party sends may shorten only that party's own window, until
  the other party also sends final proof or signs the receiver's half of each
  commitment it receives. Say the longest possible delay in the text. Also define
  "the agreement forms": for example, the time the exchange first sees both
  halves for the start, and the later signing time of the two halves for the
  180 days. Then change RP-17 so a test can check the exact times.
  *Status:* Fixed (733fbd5e). The 60-day end is removed. A party's window ends only by its own final proof or the cap. An honest node sends its final proof once `opinion-state` shows the other party wrote (RP-46). The reason of question 8 is corrected again. The
  author's note was: Honest nodes send a `final-proof` by themselves
  (`exchange.report-final`); the other party's window ends at the latest 60
  days after a final proof; the longest delay and the reason of question 8 are
  corrected. The owner asked the author to decide question 8; 365 days stays,
  with the true reason.
  *Still wrong (round 1 confirm):* Receive times and the per-party rule are
  right. The longest delay is wrong. change.md:110 and 397 say that a sealed
  opinion waits for the cap when the writer never sends a final snapshot. It
  also waits when the other party sends nothing: `final_at(X)` for a party
  that is not the writer needs an upload by that party. There is also no
  method that sends only a final proof. So a party that wrote before the end
  must write again to set its own `final_at`. Owner question 8 was decided on
  the reason "the cap only acts on deals that never report an end". That
  reason is not true.
  *Failure case:* Asha, the writer, gives an honest bad opinion about a
  customer who did not pay. The customer writes nothing and publishes nothing,
  as most people will. The opinion stays sealed until `seen_at` plus 365 days,
  then 7 more. The subject delays it by doing nothing. VX-43 means a window of
  14 days.
  *Fix:* When the exchange holds a complete final snapshot from either party,
  end the other party's window a fixed time after that receipt, at the latest
  (for example 60 days). Its own final proof can end it sooner. The writer can
  start this clock early, so keep the time much longer than 14 days and show
  it to the party (P45). Let a node send a final snapshot alone. Ask the owner
  question 8 again.
  *Still wrong (round 3):* The silent party is solved. But the new 60-day rule
  gives the writer the control that this item is about. `final_at` starts with
  any complete final snapshot, and only the writer signs snapshots. The
  exchange cannot check the states. The other party's node asks
  `opinion-state` only after its own deal becomes final (change.md:403). So a
  node whose copy is not final never asks. My round 1 fix text suggested this
  rule. It was wrong.
  *Failure case:* Asha books work for June. Ravi writes the snapshots. On day
  1 Ravi's changed node signs a snapshot with every commitment final, sends it
  only to the exchange, and writes a `0`. Asha's window ends on day 61.
  Nothing tells her, and her node still shows the work as promised. The
  opinion is published on day 68. When the work fails in June, Asha's opinion
  is refused (`window-closed`).
  *Fix:* Remove the rule "`final_at` + 60 days". A party's window then ends by
  its own final proof (the writer's also by its own snapshot from any sender),
  or at the cap. An honest silent party sends its final proof automatically,
  so the old problem does not return. A changed silent node can delay to the
  cap, which the document already accepts for a changed writer. If the owner
  does not want automatic sending (P51), keep the rule only when each node
  also asks `opinion-state` for every deal that can still have an open window,
  and warns the person.

#### Major: evidence and "not received"

- [x] **P4 — major. A snapshot signed by the wrong party is accepted.**
  *Where:* change.md:118-119 (RP-4, RP-5), 262.
  *Problem:* `check_progress_record` accepts a snapshot signed by the
  counterparty (`verify.rs:513-522`). The result is only marked
  `WriterCheck::NotChecked`. The document never mentions this mark.
  *Failure case:* Ravi is the counterparty. He signs his own snapshot in which
  Asha's commitment is `failed`, with a very high `seq`. The exchange stores it
  as the outcome.
  *Fix:* Refuse any presentation whose writer is not `Checked`, with its own
  code. Add it to the check list and to a test. Also say that a commitment state
  is a statement by the quote author, unless a signed half supports it.
  *Status:* Fixed (39ca5964)

- [x] **P5 — major. The quote author can prevent "not received", and one of the
  two "signed statements" may not exist.**
  *Where:* change.md:127-128 (RP-12, RP-13), 241-244, D-RP-7.
  *Problem:* RP-12 accepts an id only when the snapshot says `claimed` or
  `ended-unconfirmed`. The quote author writes that snapshot. RP-13 says "both
  statements are signed". The `claimed` mark in a snapshot is signed by the quote
  author, who may be the receiver and not the giver.
  *Failure case 1:* Asha is giver and quote author. She writes `fulfilled` with
  no receiver half. Or she leaves the state at `promised` and never moves it.
  Ravi received nothing, but the exchange refuses his `not_received`.
  *Failure case 2:* Ravi is receiver and quote author. Asha claimed the
  delivery, but Ravi's snapshot leaves the claim out. Readers see "time ran
  out". Asha can answer only with text, not with her signed claim.
  *Fix:* Accept an id when the subject gives the commitment and the publisher's
  own receiver half is not in the record. Refuse only `failed`, `cancelled`, and
  a state the publisher confirmed with its own signature. For a commitment whose
  time has not ended, accept it only with a giver half. Show "the giver says
  done" only when the giver's `fulfilment-receipt` (or its payment record) is
  present. Let a response carry the subject's own settlement halves, with no
  disclosures. Then change RP-12 and RP-13 to match.
  *Status:* Fixed (c7fcb586). Case (c) accepts `promised` or no snapshot after 30 days (`TRACK_WINDOW_SECS`); case (b) covers `issued`.
  *Still wrong (round 1 confirm):* Cases (a) to (c) cover the `fulfilled`
  state and the claim that was left out. One case stays. A giver who is also
  the writer does no work, leaves the state at `promised` and signs no giver
  half. Case (c) needs that half. The exchange cannot see the window, which is
  hidden, and only the writer's node marks `ended-unconfirmed`
  (`progress_ops.rs:301`). Also, `issued` is in no case, and case (c) can
  never apply to `eep-issue`, which has no giver half (`transition.rs:297`).
  So "for every commitment kind" (D-RP-7) is not true.
  *Failure case:* Asha never delivers and runs a changed node. Ravi's "not
  received" is refused with `not-received-invalid`, a year later too.
  *Fix:* A track never ends before `agreed_at` plus 30 days
  (`commitment_track_end`). So accept `promised` and `payment-requested`
  without a giver half when the later receipt half is more than 30 days old.
  Label it "the writer's report says promised". Add a case for `issued`:
  accept it when the record holds no EEP version of that commitment, and let a
  response carry one.


- [x] **P6 — major. Replacing an evidence record removes its history.**
  *Where:* change.md:119 (RP-5), 122-123 (RP-8, RP-9), 211, 215.
  *Problem:* A response and a withdrawal point at a `record_id`. A new evidence
  record has a new id. The text does not say what happens to the old response or
  withdrawal.
  *Failure case:* Ravi publishes "not received". Asha answers with a good
  explanation. Ravi publishes the same record again with a new signing time and
  the same `seq`. Asha's answer now points at nothing and disappears. Or Ravi
  withdraws, and then replaces the record, and the withdrawal label is gone.
  This breaks VX-40.
  *Fix:* Store responses and withdrawals by agreement and publisher. Keep a
  response after a replacement, with the label "written for an earlier version".
  After a withdrawal, refuse a replacement or keep the label. Show "changed on
  <date>" when a `not_received` list changes. Say what equal `seq` does.
  *Status:* Fixed (39ca5964)

- [x] **P7 — major. "No rating" can become a revenge rating.**
  *Where:* change.md:135 (RP-19), 291.
  *Problem:* `null` counts as lower than `0`. So a change from none to `0` is a
  raise, and it is allowed after the author has read the other opinion.
  *Failure case:* Asha always writes first with no rating. After the reveal she
  sees a `0` from Ravi. She revises none to `0`. The seal exists to stop
  exactly this (VX-43).
  *Fix:* A revision may not go from none to a rating. Or it may go from none
  only to `2`. State it in RP-19 with a test. The text of a revision can also
  become hostile. Say that the label "revised during resolution" is the only
  defence there, and let the reader see the first version.
  *Status:* Fixed (39ca5964). Chosen: none may change only to `2`; the first version is published beside the current one.

- [x] **P8 — major. The quote author can avoid every opinion.**
  *Where:* change.md:137 (RP-21), 170, 399-404.
  *Problem:* The quote author sets `home_exchange`. With `None`, nothing can be
  published. For a bid, the wanter sees a notice. For an enquiry, there is none.
  `same_terms` also accepts `None` without a word
  (`as_listed_ops/accept.rs:165-168`).
  *Failure case:* A shop runs changed software that always sends `None`. Every
  customer accepts. The shop never gets a review, and no customer knows why.
  *Fix:* The customer's node knows its own `found_at`. Before Accept, compare it
  with the quote. If the quote has no home exchange or names another one, show
  "opinions about this deal cannot be published" or "will be published at
  <name>". For as-listed deals, show the notice and do not accept by itself when
  `found_at` is set and the quote has `None`. Add an RP row and a Hub test.
  *Status:* Fixed (39ca5964)

- [x] **P9 — major. A hostile home exchange is not covered.**
  *Where:* change.md:97-103, 270, 376.
  *Problem:* The text says the home exchange is already trusted. But any person
  can run an exchange and publish a listing on it. Then a **party** is the home
  exchange. It can read a sealed opinion, tell its owner, delay it, or drop it.
  The other party has no proof that it sent anything. "Neither party can choose a
  friendlier exchange later" is true, but a party can choose one before.
  *Failure case:* Asha lists on her own exchange. Ravi finds her there. Asha
  reads Ravi's sealed `0`, writes her own `0`, and drops Ravi's opinion.
  *Fix:* Return a signed receipt for each accepted record: record id, subject,
  time, exchange. The author keeps it and can show it. In the Hub, show who runs
  the home exchange before Accept and before writing an opinion, and warn when
  that person is the other party. Add this to the known limits.
  *Status:* Fixed (c7fcb586). RP-44 warns whenever the reported owner is the other party, also when it equals `found_at`, and before writing; second identities are a known limit.
  *Still wrong (round 1 confirm):* Exchange receipts and the known limit are
  in (see P36 and P48 for what a receipt can do). RP-44 still misses two
  things that P9 asked for. It puts the warning in the sentence about "another
  exchange". In P9's own failure case Asha runs the exchange where Ravi found
  her, so `home_exchange` equals `found_at`. And change.md:109 promises a
  warning before writing, but no RP row tests it. The owner name also comes
  from `exchange.info.issuer_did`, which the exchange reports about itself.
  *Failure case:* A builder passes RP-44 and shows no warning in the case that
  P9 described.
  *Fix:* In RP-44, warn whenever the reported owner of the home exchange is
  the other party, also when the exchange equals `found_at`, and also before
  writing. Say in the known limits that a party can run an exchange under a
  second identity.
  Severity of what remains: minor.


- [x] **P10 — major. The EEP evidence does not have the shape the text gives.**
  *Where:* change.md:120 (RP-6), 152 (RP-33), 199, 234, 265.
  *Problem:* There are three errors.
  (a) RP-6 says a **presentation** carries EEP records. The design says
  `eep_records` carries them, and not the presentation.
  (b) `eep_records` is a list of envelopes. Proof that a `stored` receipt covers
  a demand is a `DepositProof`
  (`crates/mailbox_format/src/proof.rs`). It is not an envelope. It holds the
  message's plaintext and the seal seed.
  (c) The text says "existing pure checks". The deposit proof is checked by the
  host interface `syneroym:signing/deposit-proofs`. Only `obligation` imports it.
  *Failure case:* A holder publishes "stored, never collected". The exchange can
  check only that some mailbox stored something. The reader sees a level that
  nobody checked.
  *Fix:* Correct RP-6. Then choose: either leave mailbox receipts out in v1, so
  that a third party sees only the levels it can check, or add the import to
  `exchange` and state the size, the plaintext that becomes public, and which
  levels stay "stated by the holder". The first is simpler.
  *Status:* Fixed (39ca5964). Chosen: mailbox receipts are left out in v1, with a backlog row and a deviation.

- [x] **P11 — major (ADR). Decision 5 covers EEP versions only.**
  *Where:* ADR decision 5; change.md:114 (RP-1), 120, 199.
  *Problem:* The evidence record also carries `eep-demand` and `eep-decline`.
  A demand has a free text `note`, a `conversation_address`, a `reply_to` and an
  `intent_id`. A decline can have a free text `reason`
  (`crates/roym_core/src/eep/requests.rs:40-45`, `:90`). The ADR does not decide
  about them. Two more leaks are not stated. A split version names other people:
  `Cause::Split` lists each part's holder and value. And the ADR says the leak is
  "limited to EEP commitments", but an `eep-return` shows its value too. In a
  deal with two commitments, that is often the price of the other side.
  *Failure case:* A holder writes "please come to 12 Lake Road, my father is ill"
  in the demand's note. The issuer publishes the demand.
  *Fix:* Decide for each record type. Suggested: allow versions, and allow a
  demand or a decline only when it has no `note` or `reason`. Or make those texts
  hidden fields now, because the product is unreleased. State the addresses, the
  split and the `eep-return` leaks.
  *Status:* Fixed (39ca5964)

- [x] **P12 — major (ADR). The list of visible fields is not complete.**
  *Where:* ADR, "The visible fields" and decision 1.
  *Problem:* Decision 1 says an outcome is "exactly" the listed fields. The
  records show more. A quote has `quote_id`, `sequence`, `conversation` and
  `answers`. For a bid, `answers` holds the want's `intent_id` and `record_id`
  in clear. The ADR says the intent id is hidden. A receipt half shows
  `viewed_lang` and `viewed_via_mt`. A snapshot shows `conversation` and
  `cancel_reason`.
  *Failure case:* A bidder publishes evidence. A reader follows the `intent_id`
  to the public want and sees the location, the budget and the description that
  decision 2 protects.
  *Fix:* Leave the quote out of an evidence record. The two receipt halves hold
  the same signed terms, so nothing is lost, and the record is 2 to 11 KB
  smaller. The exchange refuses a presentation with a quote. Then list the other
  visible fields in the ADR and accept each one with a reason.
  *Status:* Fixed (39ca5964)

- [x] **P13 — major. Some legal deals cannot be published.**
  *Where:* change.md:225, 267, 359, 383-386.
  *Problem:* A deal may have 16 commitments (`MAX_COMMITMENTS`). With all its
  settlement records, the payload is 78 229 bytes. Signing refuses it. The cap of
  64 KiB is the same as the signing limit, so the code `too-large` can almost
  never happen: the publisher's own node fails first. The opinion also carries a
  presentation, and it has no size rule at all.
  *Failure case:* A quote author splits a job into 16 small commitments. The
  customer cannot publish the complete outcome.
  *Fix:* Say which records go in. Leave the quote out (P12). An opinion carries
  only the two halves and the snapshot (27 168 bytes at 16). Evidence adds at
  most one settlement half for each commitment, and both only where the state is
  disputed. Add a unit test that a 16-commitment deal fits. Without the quote but
  with all settlement halves, the size is still about 67 KB (calculated from the
  table), so leaving out the quote alone is not enough. Give the opinion a cap.
  *Status:* Fixed (39ca5964). The cap is the 64 KiB payload limit; at most one settlement record per commitment and at most 8 EEP records; a 16-commitment unit test.

#### Major: reads, storage and labels

- [x] **P14 — major. Forwarded reads can hide bad evidence, and today's limits
  do not fit them.**
  *Where:* change.md:152 (RP-34), 343.
  *Problem:* There are four gaps.
  (a) A friend cuts its part to 96 KiB, newest first. One record of a
  4-commitment deal is about 32 KB inside an answer. So a part holds about three
  records.
  (b) A record too large for an empty part is skipped with no sign
  (`browse/page.rs:125-134`, `keep_first: false`).
  (c) "The same limits" exist only for search. `COUNTED_APART` names one
  method. `is_forwarded_search` and `roym_federated_query::forward` know only
  `exchange.search`. A forwarded evidence read would use the hourly slot that a
  friend also needs for `forward-want`.
  (d) Evidence reads and searches share one permit in each 2 seconds. A few
  readers of evidence can stop all forwarded searches.
  *Failure case:* A subject has one bad record at a friend exchange. It
  publishes three new large records from fake identities. The reader sees three
  good records and no hint that there are more.
  *Fix:* Each part returns the total number of records, the number withdrawn or
  with `not_received`, and `truncated: true` when it was cut or a record was
  skipped. The Hub then offers a direct read at that exchange, with a cursor.
  Make the counted-apart rule a list of methods, and write the new limits for
  evidence reads. Give evidence reads their own permit, or say why sharing is
  fair. Plan the generic forward code as a task in G4.
  *Status:* Fixed (c7fcb586). One shared permit row for both kinds, so at most 2 forwarded calls are open; text corrected; EM-37-style test.
  *Still wrong (round 1 confirm):* The totals and `truncated` are in. The slot
  arithmetic is wrong. A permit is one row for each time step
  (`forward_search.rs:254`), so two starts can be a few milliseconds apart
  across a step border. A forwarded call holds a slot for up to 1.75 s
  (D-EM-31), not 2.4 s. Every 4 s a border of the 2 s steps and a border of
  the 4 s steps are at the same moment.
  *Failure case:* At such a moment two searches and two evidence reads can be
  open at once. All 4 `call-all` slots are taken and the drive gets none. This
  breaks EM-37.
  *Fix:* Allow at most 2 open forwarded calls for both kinds together, for
  example with one shared permit row. Correct change.md:464 and add a test
  like the EM-37 test.


- [x] **P15 — major. Any two identities can fill any exchange.**
  *Where:* change.md:259-272.
  *Problem:* A deal can name any `did:key` as its home exchange, and that
  exchange does not agree to it. The old rule "the subject must be listed" was
  also a gate against spam. The new rule removes it. No limit replaces it. The
  600 calls an hour are for each calling service, and identities are free.
  *Failure case:* A script makes identities in pairs. It publishes 600 records
  of 64 KiB an hour for each caller. This is about 38 MB an hour, on an exchange
  that never listed any of them.
  *Fix:* Add limits like `publication_limits`: for each signer a day, for each
  subject a day, and a total for the store. Name the refusal codes
  (`rate-limited`, `store-full`). Say what a full store removes first, and never
  let new records push out old bad ones. Consider this gate: at least one party
  has, or had, a listing or a want on this exchange. It still accepts Want-Bid
  deals, because the wanter published there.
  *Status:* Fixed (c7fcb586). Exchange-wide 2 000 a day, and `exchange.remove-signer` with a visible marker.
  *Still wrong (round 1 confirm):* The gate and the limit for each person are
  in. They do not stop the failure case. With an open publishing policy one
  listing passes the gate, and identities are free. With members only, one
  member M is still enough: many new keys sign deals with M, each passes the
  gate, and each may write 20 records a day.
  *Failure case:* 2 500 keys fill 50 000 records in one day. After that every
  honest record gets `store-full`, for up to the retention time. The exchange
  owner has no method to remove the false records.
  *Fix:* Add a limit of accepted records a day for the whole exchange, so a
  flood takes weeks. Give the owner a method that removes all records of one
  signer. If v1 does neither, state it as a known limit with a backlog row.


- [x] **P16 — major. The retention setting can delete an opinion before it is
  published.**
  *Where:* change.md:272, 292.
  *Problem:* `retention_secs` may be as low as 3 600 seconds
  (`crates/roym_core/src/exchange.rs:20`). The windows last up to 187 days. The
  text says retention covers "published opinions" and says nothing about sealed
  ones. It also counts from the "last change", so a response or a withdrawal
  makes a record live longer.
  *Failure case:* An exchange keeps records for one day. Evidence is gone before
  the opinion window ends. A subject who wants good evidence to stay answers it
  again each month.
  *Fix:* Sealed and revealed opinions are never deleted by retention. Retention
  for opinions starts at publication. For evidence it starts at the record's
  first acceptance, and a response does not extend it. After deletion, keep a
  small marker, so that the same record cannot be published again as new.
  `exchange.info` shows the retention time.
  *Status:* Fixed (39ca5964)

- [x] **P17 — major. The closed-group label marks honest new shops.**
  *Where:* change.md:148 (RP-30), 335, D-RP-9.
  *Problem:* The share counts counterparties "that are the subject or another
  reviewer". A first-time customer has one counterparty: the subject. Its share
  is 100%.
  *Failure case:* A new plumber gets five reviews from five new users. The Hub
  says "5 of 5 reviewers mostly trade with each other". None of them ever met.
  *Fix:* Do not count the subject. Count only reviewers with at least two other
  counterparties, and need at least 5 of those. Fix the words: RP-30 uses one
  share for the group, and the label text counts reviewers. Define one of them
  exactly. `counterparty-sets` also needs a maximum for each DID and a
  `truncated` flag, because one DID can have thousands. Add a unit test for the
  new-shop case.
  *Status:* Fixed (39ca5964)

- [x] **P18 — major. A contact question can break the seal.**
  *Where:* change.md:141 (RP-24), 315-317.
  *Problem:* The answer includes "the contact's own opinions of the subject". No
  rule says that the opinion must be published. The subject itself can also be
  the asker, because it can be in the contact's Contacts.
  *Failure case:* Asha asks Ravi's node about herself. Ravi clicks "send". Asha
  reads his sealed opinion before she writes hers. This breaks VX-43.
  *Fix:* An answer may hold only an opinion that the home exchange has published,
  or one for a deal with no home exchange. The node refuses a question whose
  hash matches the asker's own DID. Say the same for an opinion that its author
  shows in chat, at least as a Hub warning.
  *Status:* Fixed (39ca5964)

- [x] **P19 — major. The contact cards have no format and do not fit.**
  *Where:* change.md:302-319, 189-191, 356.
  *Problem:* There are three gaps.
  (a) The records list has no type for the question or the answer. A Roym card
  carries a signed envelope, and `CARD_TYPES` is a fixed list.
  (b) Ten presentations do not fit. One with 4 commitments is about 10 to 24 KB.
  The payload limit is 64 KiB, a card is at most 160 KiB, and a card through a
  mailbox is at most 13 KiB.
  (c) A signed question proves who asked about whom. The contact can show it to
  anyone, and it can test the hash later.
  *Failure case:* A contact's node was offline and gets the question through its
  mailbox. Its answer has three deals and is refused by the size limit. The asker
  sees nothing.
  *Fix:* Define both record types and both card types with versions. Send one
  deal in each card, with a small first card that gives the count. Say what
  happens over 13 KiB through a mailbox. Prefer a question that proves its sender
  only through the conversation. If it must be signed, state the risk in the
  known limits.
  *Status:* Fixed (39ca5964). Cards are signed envelopes, so the question is signed; the risk is in the known limits. Over 13 KiB uses pending direct delivery.

#### Major: opinions, terms and plan

- [x] **P20 — major. `category` misses the as-listed path.**
  *Where:* change.md:116 (RP-3), 224.
  *Problem:* The text says `quote_ops` sets the category. An as-listed quote is
  built by `as_listed::terms_from_offering` (`crates/roym_core/src/as_listed.rs`)
  and not by `quote_ops`. The customer's node builds the same terms and compares
  them (`same_terms`). Also, no rule says that the receiving node checks the
  category.
  *Failure case 1:* Only one side sets the field. The terms differ, and automatic
  Accept stops for every as-listed deal. Or neither side sets it, and the most
  common deals have no category.
  *Failure case 2:* A changed client writes `health` on a cleaning job. The
  customer's node accepts it without a word.
  *Fix:* Put one function in `roym_core` that gives the category for an intent.
  Call it in `terms_from_offering`, `quote_ops`, the bid path and the demand
  path. The receiving node compares the value when it holds the intent, and
  shows a warning. Name these places in the design: `DealTerms`, `SignedTerms`
  and `TERMS_SET.visible`.
  *Status:* Fixed (39ca5964)

- [x] **P21 — major. An opinion can be written and published before the work.**
  *Where:* change.md:133 (RP-17), 289-292, D-RP-6.
  *Problem:* The window opens at formation. When both opinions are in, the reveal
  happens at once, and seven days later they are published. After that, no
  revision is possible. The cap of 180 days is counted from formation, but a
  service can be booked for later than that.
  *Failure case 1:* Asha asks Ravi to "write your review now for a discount". On
  day 1 both write. On day 8 the opinions are published. On day 20 the work is
  bad. Ravi can only withdraw his rating of `2`.
  *Failure case 2:* A wedding photographer is booked 8 months ahead. The window
  ends two months before the wedding.
  *Fix:* Keep the early start, but let the resolution window end no earlier than
  7 days after final, or at the cap. Label an opinion that was signed before
  final as "written before the work ended". For the cap, choose one: count it
  from the latest visible time, or let a party that is not final yet ask for more
  time. Or state clearly that deals booked more than about 6 months ahead cannot
  be reviewed. The owner should see this effect of question 5.
  *Status:* Fixed (c7fcb586). `final_at` is the first final proof from either party; the RP-20 test covers one-sided final proof.
  *Still wrong (round 1 confirm):* The label and the cap question are done.
  The new end rule has no value when one party never sends final proof.
  change.md:387 says `final_at` exists only when both parties have one.
  change.md:394 and RP-20 use it.
  *Failure case:* Asha and Ravi both write on day 1. Ravi's opinion has a
  snapshot that is not final, and he sends nothing more. One builder publishes
  on day 8. Another waits for `final_at`, so nothing is published before the
  cap. Both can say they pass RP-20.
  *Fix:* Say what `final_at` is when only one party has final proof (for
  example, the writer's `final_at`). Add this case to the RP-20 test.


- [x] **P22 — major. The slices do not build in order.**
  *Where:* change.md:433-437; `M08G-reputation/task.md`.
  *Problem:* G1 holds the category, the presentation change, three records, five
  wire methods, the labels and a Hub form. This is more than one slice. Some rows
  are in the wrong place. RP-8 and RP-10 speak of published opinions, but
  opinions come in G2. RP-2 has the contact answer, which comes in G3. RP-35 is
  in G4, but G2 builds it. G3 says it needs only G0, but its answer needs the
  opinion record (G2) and the presentation change (G1).
  *Failure case:* G1 closes with RP-8 and RP-10 marked as done, but half of each
  has no test.
  *Fix:* Split G1. G1a: `category`, the presentation change, and the measured
  sizes. G1b: the evidence store, its wire methods and limits. G1c: the Hub form
  and the labels. Move RP-35 to G2, and split RP-2, RP-8, RP-10 and RP-11 into an
  evidence part and an opinion part. Make G3 need G1 and G2. Update `task.md` in
  the same change. The document names it as the source for the order.
  *Status:* Fixed (39ca5964). Also updated the M08G task.md slice table.

- [x] **P23 — major. The local side is not designed.**
  *Where:* change.md:276, 251-258, 282-285.
  *Problem:* `exchange.send-evidence { agreement }` cannot work. `exchange` has
  no edge to `transaction`, so it cannot read the deal. The reverse edge exists,
  so a new one would make a cycle. No table lists the local methods for sending
  an opinion, a response or a withdrawal, for reading the state, or for reading
  evidence. `exchange.*` rows in `router.rs` are exact, so each needs a row.
  Nothing says what happens when the home exchange is offline.
  *Failure case:* Ravi writes his opinion on the last day. The home exchange is
  down for an hour. The Hub shows an error. The window ends, and his opinion is
  lost.
  *Fix:* Pass `{ envelope, home_exchange }`. Add a table of local methods with
  the service, the caller and the errors. Add a send queue with retries, like the
  want withdrawals in `exchange.drive`, and show "waiting to send" in the Hub.
  Say what a send after the window's end does.
  *Status:* Fixed (c7fcb586). `exchange.read-evidence` and `.read-counterparty-sets` added; one call checks at most 70 envelopes; WASM worst-case test.
  *Still wrong (round 1 confirm):* The send methods and the queue are in (the
  queue itself is P36). Reading is still missing, and P23 named it. Every
  `exchange.*` row in `router.rs` is a local owner method, so the Hub needs
  client methods that read `exchange.evidence` and `counterparty-sets` at
  another exchange, like `exchange.shop-call`. None is listed. There is also
  no limit on checking. change.md:465 says the reader's node verifies every
  record it shows, and one 768 KiB page can hold several hundred signed
  envelopes. Search allows at most 70 for one find (EM-19), and 80 full
  results used about 73 % of the WASM instruction limit.
  *Failure case:* A reader opens the view of a subject with many records. The
  call stops at the instruction limit, and the column stays empty.
  *Fix:* Add the two client methods with their routes. Say how many envelopes
  one call may check, and check the rest when the reader opens a record. Add a
  worst-case test on the WASM build, as EM-19 has.


#### Minor

- [x] **P24 — minor. The two open reads have no limits.**
  *Where:* change.md:256-257, 124-125.
  *Problem:* `exchange.evidence` and `counterparty-sets` are `Open`. Anonymous
  callers take no slot (`forward_search.rs:221-223`). No default page size, no
  maximum `limit` and no answer size is given.
  *Failure case:* One anonymous script reads who traded with whom for the whole
  exchange.
  *Fix:* State the page size, the maximum, and the 768 KiB answer cap. Make
  `counterparty-sets` `VerifiedOnly`, or say why the trade graph may be read
  anonymously. ADR decision 3 accepts that one DID is visible, not the whole
  graph in one call.
  *Status:* Fixed (39ca5964)

- [x] **P25 — minor. The hash of the contact question is not exact.**
  *Where:* change.md:140 (RP-23), 304-313.
  *Problem:* The text does not say how the salt and the hash are written, or
  which DID text is hashed. The same salt goes to all contacts, so two contacts
  can see that they got the same question. The Hub may also send the question to
  the subject itself, when the subject is a contact. `counterparties` includes
  deals that never formed, and returns 200 rows by default.
  *Failure case:* Asha is in Ravi's Contacts. Ravi asks about Asha, and Asha's
  own node gets the question.
  *Fix:* Give the encoding (for example, 16 raw bytes, then the UTF-8 bytes of
  the DID, output as lower-case hex) and one test vector. Use a new salt for each
  contact. Leave the subject out of the receivers. Ask with `limit: 500`, count
  only formed deals, and state the 500 limit.
  *Status:* Fixed (c7fcb586). `did:key:h…` form and a new test vector.
  *Still wrong (round 1 confirm):* The encoding is clear and the hash of the
  test vector is right (computed again). The DID form is wrong. change.md:420
  says `did:key:z…`, and the vector uses `did:key:z6Mk…`. This product makes
  only `did:key:h…`, and `resolve_did_z32` refuses other forms
  (`identity/src/substrate.rs:150`).
  *Failure case:* A developer builds the hash input or a test from a DID form
  that no record holds.
  *Fix:* Write `did:key:h…`, and compute the vector again with such a DID.


- [x] **P26 — minor. An EEP holder with no deal cannot publish.**
  *Where:* change.md:118 (RP-4), 194-201.
  *Problem:* Evidence needs an agreement between publisher and subject. A person
  who got an EEP by a split has no agreement with the issuer.
  *Failure case:* The issuer ignores this holder's demand. The holder has signed
  proof and no place to publish it.
  *Fix:* State it as a known limit and add a backlog row. It becomes more common
  when EEPs can be passed on (M08H).
  *Status:* Fixed (39ca5964)

- [x] **P27 — minor. The states for responses and withdrawals are not clear.**
  *Where:* change.md:122 (RP-8), 136 (RP-20), 211, 291.
  *Problem:* RP-8 and the `response` record allow a response only to a
  **published** opinion. The resolution window allows one before that. A revision
  gets a new id, so a response to the first version points at nothing. The text
  does not say if a sealed opinion can be withdrawn.
  *Failure case:* Asha answers on day 2. Ravi revises on day 3. Asha's answer is
  lost at publication.
  *Fix:* Add a small state table: sealed, revealed, published, withdrawn, and
  which method each state accepts. Key a response by agreement and author, as in
  P6.
  *Status:* Fixed (c7fcb586). `withdrawn` row added; every later write must name the stored id.
  *Still wrong (round 1 confirm):* The table has no `withdrawn` state, which
  P27 asked for. The text also does not say that `supersedes` must name the
  version that is stored now.
  *Failure case:* After the reveal Asha reads a `0` from Ravi. She withdraws
  her `2`. Then she writes a new opinion with a `0` and no `supersedes`. RP-19
  speaks only of a revision, so a builder can accept it. That is the revenge
  rating that VX-44 stops.
  *Fix:* Add the `withdrawn` row. After a withdrawal refuse every new write
  from that author (`withdrawn`). Treat every write after the first one as a
  revision: it must name the stored record id.
  Severity of what remains: major.


- [x] **P28 — minor. Public evidence can show what a sealed opinion says.**
  *Where:* change.md:226, 241.
  *Problem:* Evidence is public at once. A `not_received` list tells the other
  party that a bad opinion is coming.
  *Failure case:* Asha sees Ravi's "not received" and writes a `0` before the
  reveal.
  *Fix:* State the limit. In the Hub, offer to write the opinion first and
  publish the outcome after it.
  *Status:* Fixed (39ca5964)

- [x] **P29 — minor. No rule covers showing the other party's opinion.**
  *Where:* change.md:290, 317, 325.
  *Problem:* After the reveal, each party holds the other's signed opinion. VX-42
  says a held opinion goes to a third party only when its author agrees.
  *Failure case:* Ravi withdraws his opinion during resolution. Asha still shows
  the signed copy to others.
  *Fix:* The Hub offers no action to forward another person's unpublished
  opinion. Say that a changed client can still do it. Readers should check the
  home exchange for a withdrawal.
  *Status:* Fixed (39ca5964)

- [x] **P30 — minor. The drive must not decide the windows.**
  *Where:* change.md:292.
  *Problem:* The text says the drive publishes when the window ends. The drive
  has a 5-second timeout and a 3-second work budget, and it already does other
  work. It can be late.
  *Failure case:* A busy exchange publishes hours late. A revision that arrives
  in that time is accepted after the window.
  *Fix:* Compute the state from the stored times at each read and write. The
  drive only records events and cleans up.
  *Status:* Fixed (39ca5964)

- [x] **P31 — minor. Two backlog rows are missing or old.**
  *Where:* change.md:84, 92, 391, 399-404; `deferred-backlog.md:350`, `:734`.
  *Problem:* The text says each item outside v1 has a backlog row. The issuer's
  price history has none. Row 350 is about features that present EEPs as
  investments, which is a different thing and "Not planned". Row 734 still says
  that a stronger rule for bids may be needed. The owner has now decided.
  *Failure case:* The next planner opens the bid question again.
  *Fix:* Add the price-history row. Update row 734 with the decision, and keep
  open only the part about naming the exchange in the notice.
  *Status:* Fixed (39ca5964)

- [x] **P32 — minor. Small facts and old text.**
  *Where:* ADR, "What the code does today"; change.md:172, 439;
  `M08G-reputation/task.md`, row G2.
  *Problem:* The ADR was checked at `2349d83e` and change.md at `1cb8ffe2`. Fact
  12 gives the maximum of `counterparties` (500) but not the default (200).
  `task.md` still says G2 publishes "through a friend if needed", but question 7
  removed the relay.
  *Failure case:* A G2 builder reads `task.md` and plans a relay.
  *Fix:* Update the commit in the ADR, add the default, and correct row G2.
  *Status:* Fixed (39ca5964)

- [x] **P33 — minor. A stolen key is not handled.**
  *Where:* change.md:97-103, 261.
  *Problem:* The obligations module has rules for a key that is revoked as
  compromised (OB-49). This document does not say if `exchange` checks
  revocations. Today only `obligation` gives a revocation source to the verifier.
  *Failure case:* A thief uses Ravi's old key to withdraw all his opinions.
  *Fix:* Say what happens: check revocations at acceptance, or state the limit
  and add a backlog row.
  *Status:* Fixed (39ca5964)

- [x] **P34 — minor. Some view rules cannot be tested yet.**
  *Where:* change.md:147 (RP-29), 336, 341.
  *Problem:* The two weak-signal labels (closed within 10 minutes, more than 5
  deals in one day) have no RP row. The text does not say which exchange "Published
  at" reads when the person uses several exchanges, or none. RP-29 warns when
  "only sources 1 and 3" support a subject, but "support" is not defined.
  *Failure case:* Two builders show the warning in different cases, and both pass
  review.
  *Fix:* Add the two labels to RP-31. Say that source 3 reads the exchange where
  the person met the subject, then the person's own list. Define "support" as
  "source 2 has no answer that holds a deal".
  *Status:* Fixed (39ca5964)

## Doc review round 1, fixes confirmed — Claude Sonnet 5.6 (Claude Code, high effort), 2026-12-26

Checked at `d5b7e5a0`, the tip of `claude/roym-reputation-change-doc-cd3c96`.
The code is the same as `main` at `1cb8ffe2`. "change.md:N" is a line at
`d5b7e5a0`. No code was built or tested. The only run was the hash of the
contact-question test vector.

**Summary of open items:** 3 blockers, 16 major, 7 minor (26 open).

- Confirmed fixed (24): P2, P4, P6, P7, P8, P10, P11, P12, P13, P16, P17,
  P18, P19, P20, P22, P24, P26, P28, P29, P30, P31, P32, P33, P34. What is
  left of P4 is in P46, of P6 in P1, and of P12 in P43.
- Reopened, partly fixed (10): P1, P3 (blockers); P5, P14, P15, P21, P23, P27
  (major); P9, P25 (minor). Each has a note in its place above.
- New (16): P35 to P50.

Two items need the owner: P35 (the exchange of a redemption deal) and P3
(open question 8).

### What was checked and found correct

- **Links.** Every file link and line link in change.md and ADR-0032 points at
  the item that the text names.
- **Facts.** Facts 18 to 21 match the code. Fact 12 does not (P37).
- **Hash.** The test vector's SHA-256 value is right for its input.
- **Sizes.** The 16-commitment estimate (about 47 KB with one settlement record
  for each commitment) follows from the measured table.
- **Slices.** Every RP row is in a slice, and the M08G `task.md` table agrees
  with change.md.
- **Backlog.** Each "Not in v1" item has a row, and the bid row has the owner's
  decision.
- **As-listed Accept.** `same_terms` already refuses another home exchange, so
  RP-44's rule for a missing one closes the last gap.
- **Owner rules.** No merged score, no migration, no legal gate on EEPs,
  nothing presents EEPs as investments, and the `on_behalf` trust rule is not
  narrowed.

### Open questions — reviewer view

The owner has decided all eight. These views do not change the decisions.

1. **Size cap.** Agree with 64 KiB.
2. **Price history.** Agree, not in v1.
3. **Default `ask`.** Agree. Fix P41 first, or a passed-on question shows the
   wrong name and the person approves it.
4. **A bid that names another home exchange.** Agree with the notice. It is not
   enough alone, because the exchange reports its own owner (P9).
5. **End of the writing window.** Option (a) is the right aim. The rule that
   builds it still has gaps (P3, P45).
6. **Where the code lives.** Agree with `exchange`.
7. **No relay.** Agree. A direct call works, but the client must be able to
   read the reply (P36).
8. **Length of the cap.** Please look at it again. The stated reason is not
   true (P3). With P3 fixed, 365 days is reasonable. Also count from the other
   party's signing time (P40).

### Findings

#### Blockers

- [x] **P35 — blocker. A redemption deal can never carry "not received".**
  *Where:* change.md:194 (fact 10), 321, 340 (check 4), 594 (D-RP-5);
  `crates/roym_transaction/src/app/quote_ops.rs:230-231`.
  *Problem:* A quote that answers an EEP demand gets no home exchange: the
  node sets `None`. So a redemption deal of this kind is refused at every
  exchange (`not-home-exchange`): no "not received", no failed `eep-return`,
  no opinion. D-RP-7 keeps option A because the holder still has a visible
  dispute. At an exchange there is none. Source 1 shows what the subject
  chooses to show. Source 2 reaches only the holder's own contacts, and its
  cards have no `not_received` field.
  *Failure case:* Ravi holds Asha's EEP and demands redemption. Asha quotes,
  Ravi accepts and returns the EEP. Asha claims the delivery and does nothing.
  The EEP closes (option A). Ravi cannot publish anything at any exchange, and
  Asha's next customers see nothing.
  *Fix:* Give a demand quote the home exchange of the agreement that issued
  the EEP (follow split parts back where the node holds them). The holder's
  node compares it and shows the RP-44 notice. Add an RP row and a two-node
  test. Where the issuing deal had none, state it. The owner should see this,
  because D-RP-7 rests on the visible dispute.
  *Status:* Fixed (c7fcb586). RP-45: the demand quote carries the issuing agreement's home exchange. Put to the owner as open question 9 (recommendation (a)).

#### Major

- [x] **P36 — major. The send queue cannot return the receipt or the refusal
  code.**
  *Where:* change.md:329-333, 351, 372; RP-41;
  `crates/wit_interfaces/wit/proxy/proxy.wit:259-288`;
  `crates/router/src/proxy/outbox_forwarding.rs:272`;
  `crates/roym_core/src/dual_build.rs:62-69`;
  `crates/roym_exchange/src/api.rs:58`.
  *Problem:* "As it sends want withdrawals" means `enqueue_tracked`. Its
  status is `pending`, `deposited`, `delivered`, `rejected` or `given-up`,
  with no reply body. A refused call is `rejected` with the code
  `call_failed`. And a wire error reaches the queue as a failure only when the
  method is in `QUEUED_WIRE`. If not, the queue counts it as `delivered`.
  *Failure case:* The exchange refuses Ravi's opinion with `window-closed`.
  The Hub shows "sent", or a failure with no reason. An accepted opinion
  brings no receipt, so the defence against a home exchange that drops it (P9)
  does not exist.
  *Fix:* Say how the client reads the reply. For example, after `delivered` or
  `rejected`, make one direct call with the same envelope and store the
  receipt or `data.code`. So all four writes must answer the same envelope
  with the stored receipt. Add the write methods to `QUEUED_WIRE`. Say which
  refusals are tried again: the queue does this only for the messages
  `rate-limited` and `retry-later`. When the home exchange is this node, apply
  the write in the process, as withdrawals do.
  *Status:* Fixed (c7fcb586). Writes added to `QUEUED_WIRE`; one direct call with the same envelope after `delivered` or `rejected` reads the receipt or code; retried codes named; same-node writes in process.

- [x] **P37 — major. `counterparties` returns the owner's own DID.**
  *Where:* change.md:196 (fact 12), 424-431, RP-24;
  `crates/roym_transaction/src/app/counterparties.rs:47-48`; `app.rs:233`;
  `crates/roym_web/ui/src/exchanges/personal_rank.ts`.
  *Problem:* An agreement row stores the two roles. `counterparty_did` is the
  party with the counterparty role, not "the other party". `counterparties`
  reads only that field. `owner_role_and_counterparty` does this correctly and
  is not used here. So for every deal where the node's owner was the customer,
  the result is the owner.
  *Failure case:* Ravi booked Dev. Asha asks her contact Ravi about Dev.
  Ravi's node finds only Ravi's own DID and sends nothing. So source 2 is
  empty for the most common case, a customer's experience of a provider. The
  same bug is live on `main`: personal ranking (M08F) never raises a provider
  that the person dealt with. Found by reading the code, not by a run.
  *Fix:* Use `owner_role_and_counterparty` in `counterparties` and in the
  answer code. Add a test where the owner is the counterparty. A node never
  matches its own DID. The fix on `main` does not need this document.
  *Status:* Fixed (c7fcb586). The design names `owner_role_and_counterparty`. The code bug on `main` is fixed in a separate session and PR.

- [x] **P38 — major. State for one agreement must also name the two parties.**
  *Where:* change.md:385, 393, 492; RP-18, RP-35.
  *Problem:* The agreement id is the quote record id. The quote is left out,
  so nothing proves that an id belongs to the two signers: any two keys can
  sign two receipt halves with any id. The text keys `seen_at`, pairing and
  "both opinions are in" by the agreement.
  *Failure case:* Asha's opinion about Ravi is sealed. Ravi knows the id. He
  signs two receipt halves with the same id between two new keys and sends one
  opinion. If "both opinions are in" counts by id, Asha's opinion is revealed.
  Ravi reads it with `opinion-state` and only then writes. This breaks VX-43.
  *Fix:* The key of all state for one agreement is the agreement id and the
  two party DIDs. Pair an opinion only with the opinion whose author is its
  subject and whose subject is its author. Keep `seen_at` under the same key,
  and never remove it by retention. Add a Service test with this attack.
  *Status:* Fixed (c7fcb586)

- [x] **P39 — major. A changed writer can still block "not received".**
  *Where:* change.md:318, 339 (check 3); RP-12.
  *Problem:* Evidence needs a snapshot, and only the writer signs snapshots.
  RP-12 also refuses `cancelled` and `failed`. A presentation holds no record
  that proves a cancellation to a third person, so the writer's word is all
  there is. So "the writer cannot block it" is not true.
  *Failure case:* (1) Asha's changed node countersigns and never sends a
  snapshot. Ravi cannot publish any evidence about Asha. (2) Asha marks her
  own commitment `cancelled`. Readers see "cancelled", and Ravi cannot dispute
  it.
  *Fix:* Accept evidence without a snapshot, label it "the writer sent no
  progress report", and allow `not_received` for each commitment that the
  subject gives. Allow it on `cancelled` and `failed` when the publisher is
  not the writer, and show both statements. Correct change.md:318.
  *Status:* Fixed (c7fcb586)

- [x] **P40 — major. The writing window of an old deal can open years later.**
  *Where:* change.md:385, 388, 392; D-RP-6.
  *Problem:* The cap counts from `seen_at`, the first time the exchange gets a
  proof. Before that no window runs. The overview's window is 14 days after
  the agreement closes.
  *Failure case:* A deal ended in 2027 and nobody published. In 2030 Ravi is
  angry and writes a `0` with the final snapshot. The windows of both parties
  open in 2030. Asha has 14 days from that upload and may not know it (P45).
  *Fix:* Also end a party's window 365 days after the signing time of the
  other party's receipt half, taken from the author's own write. An author
  cannot change the other party's signing time. Show the date of the deal with
  each opinion.
  *Status:* Fixed (c7fcb586). The cap counts from the earlier of `seen_at` and `formed_at` (the later receipt half's signing time); each opinion shows the deal date.

- [x] **P41 — major. Another person can pass a contact question on.**
  *Where:* change.md:261-263, 417-431; RP-24.
  *Problem:* The question names no addressee and no conversation. Step 1
  checks that "the asker" is in Contacts and does not say how the asker is
  known. Other cards name their conversation and are refused in any other one
  (`sync/cards.rs:48`).
  *Failure case:* Ravi asks the contacts about Dev. Asha gets the question and
  forwards the card to Mira, who has Ravi in Contacts. Mira's node reads the
  signer and accepts, and the Hub says "Ravi asks". Mira agrees. The answer
  goes to the conversation that brought the card, so Asha gets Mira's deals
  with Dev.
  *Fix:* The question carries `conversation`, as other cards do. A node
  answers only when the signer is the contact whose conversation address is
  the other side of this conversation. It ignores a `question_id` that it has
  seen.
  *Status:* Fixed (c7fcb586)

- [x] **P42 — major. The asker does not check that the contact took part in
  the deal.**
  *Where:* change.md:435; RP-36.
  *Problem:* The asker's node checks each deal with the proof of formation.
  That proves that two parties signed. It does not say that one of them is the
  contact and the other is the subject, or that the contact wrote the opinion.
  "First-hand only" is a rule for the sender only.
  *Failure case:* Mira's changed node sends deals between the subject and keys
  that Mira made, or records of other people. The asker's Hub shows them as
  "from your contact Mira".
  *Fix:* Accept a card only when the contact that got the question signed it,
  `question_id` matches, the two parties of the deal are that contact and the
  subject, and an opinion's issuer is that contact. Add a test for each rule.
  *Status:* Fixed (c7fcb586)

- [x] **P43 — major. Source 1 still carries the quote.**
  *Where:* RP-2, change.md:441; ADR decision 1;
  `crates/roym_transaction/src/app/present_ops.rs:49-68`.
  *Problem:* The ADR says the quote is never part of evidence, but only the
  exchange and contact answers refuse it. RP-2 forbids disclosures only, and
  `deal.present` includes the quote by default. `answers` names the want's
  `intent_id`.
  *Failure case:* A bidder shows a past deal to a new customer. The customer
  follows `intent_id` to the old want and reads the location, budget and
  description (ADR decision 2).
  *Fix:* RP-2: reputation presentations and forwards carry no disclosures and
  no quote. The Hub passes `include.quote = false`. Add a Hub test.
  *Status:* Fixed (c7fcb586)

- [x] **P44 — major. A direct read has no totals, so praise can hide bad
  records.**
  *Where:* RP-10, RP-34; change.md:332, 463.
  *Problem:* Only a friend's part gives the total and the counts of withdrawn
  and `not_received` records. The exchange's own answer gives the 20 newest.
  P14 fixed this for friend parts only.
  *Failure case:* Asha has one "not received" against her. She makes ten keys
  and publishes 40 small good deals. The reader sees page 1: all good. No
  number says that there is a disputed record further down.
  *Fix:* Every answer gives the number of evidence records, how many are
  withdrawn, how many list `not_received`, and the number of opinions. The Hub
  shows these numbers and can show disputed records first and low ratings
  first. No merged score is needed.
  *Status:* Fixed (c7fcb586)

- [x] **P45 — major. A party cannot know when its window ends.**
  *Where:* change.md:372, 381, 386.
  *Problem:* The times are at the exchange. `opinion-state` returns only
  `sealed`, `revealed` or `published`. An upload by the other party can start
  the writer's 14 days. So the Hub cannot show "less than 2 days left".
  *Failure case:* Ravi writes early with a final snapshot. Asha's 14 days
  start, and her node knows nothing. She writes on day 20 and gets
  `window-closed`.
  *Fix:* `opinion-state` also returns the end of the caller's window, and
  whether final proof or the cap set it, also while sealed. The node asks
  after the deal is final, and then once a day. State that this tells the
  caller that a final snapshot arrived, not what came with it.
  *Status:* Fixed (c7fcb586)

#### Minor

- [x] **P46 — minor. A state in evidence is the writer's word at one time.**
  *Where:* change.md:310; RP-5, RP-13.
  *Problem:* change.md:310 says the view labels such states (RP-13), but RP-13
  covers only the `not_received` ids. "Time ran out" reads as a fact. A
  response cannot carry a newer snapshot.
  *Failure case:* Ravi publishes right after the deal forms, with everything
  `promised`. Asha does the work. Readers still see "promised", and Asha
  cannot add the newer report.
  *Fix:* Label each state "the writer's report of <date>" unless a signed half
  supports it. Let a response carry a later writer snapshot, and show both.
  *Status:* Fixed (c7fcb586). Every state is labelled as the writer's report unless a signed record supports it; a response may carry a later writer snapshot.

- [x] **P47 — minor. The EEP check asks for a name that is hidden.**
  *Where:* RP-6; change.md:300; `crates/roym_core/src/disclosure.rs:75`.
  *Problem:* "An EEP the deal names" is the commitment's `eep` field. It is a
  hidden field, and evidence has no disclosures.
  *Failure case:* A builder reads the field, finds nothing and refuses every
  `eep-return` record, or drops the check.
  *Fix:* Tie a record to the deal by the version's cause (`issued`, `returned`
  and `reinstated` name the agreement and commitment), or by the `eep_id` that
  an `eep-issue` commitment gives. Accept a demand or decline only when one of
  these gives its `eep_id`.
  *Status:* Fixed (c7fcb586)

- [x] **P48 — minor. A third person cannot check an exchange receipt.**
  *Where:* change.md:109, 220, 258-260, 351;
  `crates/core/src/record_signer.rs:118-126`.
  *Problem:* The deal names the exchange's routing id. The exchange signs with
  another key: the host derives the service key from the routing id, or the
  owner's delegated key signs. Only `exchange.info`, which the exchange
  reports about itself, links the key to the id.
  *Failure case:* Ravi shows a receipt. Asha, who runs the exchange, says that
  the key is not hers. Nobody can decide it.
  *Fix:* Say which key signs. The author's node stores the key that
  `exchange.info` gave before the write. Change change.md:109: the receipt
  convinces only a person who trusts that link.
  *Status:* Fixed (c7fcb586). States the signing key and stores the `exchange.info` link; the known limit is weakened as asked.

- [x] **P49 — minor. ADR decision 1 does not cover two record types.**
  *Where:* ADR-0032, decision 1; change.md:77; RP-6, RP-16.
  *Problem:* Decision 1 lists receipt halves, the snapshot and settlement
  records. The design also shows `commitment-failure` and `step`. change.md:77
  cites decision 6 for them, which is about the category only.
  *Failure case:* A developer reads the ADR as the list of what may be shown
  and refuses a `commitment-failure`.
  *Fix:* Add both records and their visible fields to decision 1 (the ADR is
  still Proposed). Correct the citation.
  *Status:* Fixed (c7fcb586)

- [x] **P50 — minor. No RP row has a Parity test.**
  *Where:* change.md:123 and the criteria table.
  *Problem:* The text defines "Parity" (both builds), and no row uses it.
  *Failure case:* A check works in the native build and stops at the
  instruction or time limit in WASM. No test sees it.
  *Fix:* Add Parity to RP-4, RP-10, RP-12, RP-18, RP-24 and RP-34.
  *Status:* Fixed (c7fcb586)

## Doc review round 3 — fixes confirmed — Claude Sonnet 5.6 (Claude Code), 2026-12-26

Checked at `5dbc23ab` (the fixes are in `c7fcb586`). The code is the same as
`main` at `1cb8ffe2`. "change.md:N" is a line at `5dbc23ab`. No code was built
or tested.

**Summary of open items:** 2 blockers, 1 major, 6 minor (9 open). The review
cannot be closed yet.

- Confirmed fixed (25 of 26): P1, P5, P9, P14, P15, P21, P23, P25, P27, P35 to
  P50.
- Reopened (1): P3 (blocker). The note is in its place above.
- New (8): P51 (blocker), P52 (major), P53 to P58 (minor). Most of them come
  from new text in `c7fcb586`.

**For the M08G start.** G1a builds "the window times as a pure function". That
function waits for P3. P56 and P58 also touch G1a, and they are small.

### What was checked and found correct

- **Test vector.** The DID is `ed01` and the bytes 0 to 31 in z-base-32, and
  the SHA-256 value is right.
- **30-day rule.** No commitment track ends before 30 days after the deal
  formed (`deal/transition.rs:82-87`), so RP-12 (c) has a safe lower limit.
- **Shared permit.** One start in each 2-second step and a call of at most
  1.75 s give at most 2 open forwarded calls.
- **Exchange receipts.** A service record signed with a delegation carries the
  owner's DID as issuer (`roym_core/src/signing.rs`), as the text says.
- **Window cap.** A party cannot move `formed_at` below the other party's
  signing time, so it cannot shorten the other's window with it.
- **ADR decision 1.** `step` hides only `data`, as the new text says.

### Notes for the slice plans (not findings)

- **P23, G1b.** No method is named that checks the records shown as "not checked
  yet".
- **P36, G1b.** Say what the drive does for `given-up`, and when its one direct
  reply call fails.

### Open question 9 — reviewer view

Agree with (a). The holder and the issuer met at that exchange, and neither can
choose a friendlier one later. Add the warning of P58. The owner chose (a) in
`654be3c4`, made while this round was running. That commit changes only the
record of this question and RP-45, and no finding here.

### Findings

#### Blockers

- [x] **P51 — blocker. The automatic final proof sends every finished deal to
  the home exchange.**
  *Where:* change.md:253 (the record), 387; ADR-0032 decision 1; "What a
  participant can do after this change" (change.md:64).
  *Problem:* When a deal with a home exchange becomes final, the node sends
  both receipt halves and the final snapshot. "An honest node needs no person
  for this." That shows both DIDs, the category, every commitment state and
  the cancel reason. It happens also for a deal that nobody wants to publish
  or review. ADR-0032 says that a party *may* show these records. It does not
  say that the software shows them by itself. The user section does not
  mention it. RP-42 does not remove these records.
  *Failure case:* Asha finds a therapist on her village exchange and takes one
  session. Nobody writes anything. The person who runs the exchange gets a
  signed record: Asha, this therapist, category `health`, done. Nobody asked
  Asha.
  *Fix:* The owner decides this, and ADR-0032 records it. My recommendation: a
  setting like `answer_contacts` ("tell the home exchange when a deal ends"),
  shown to the person in clear words before it acts. With "no", the window
  runs to the cap. After the checks, the exchange stores only the times and
  the agreement key, not the presentation. Say it in the user section.
  *Status:* Fixed (5cfecb6b). The request carries `agreement_key`, a hash of the agreement id and the asker's DID; the exchange keeps that value for both parties of each stored agreement; the first ask has a random delay of up to one day. ADR-0032 decision 1 and the user section name the asks. Question 10 has a correction note for the owner. The
  author's note was: Nothing goes to the exchange unless a party acts. The one
  exception: a final proof is sent by itself when the exchange already holds
  the other party's write. This is recorded in ADR-0032 decision 1, RP-46 and
  the user section, and put to the owner as open question 10 (recommendation
  (a)).
  *Still wrong (round 4):* Full records are no longer sent. But each party's
  node asks `opinion-state` for every finished deal with a home exchange
  (change.md:391), and the request names the agreement id in clear. Both
  parties use the same id. So the exchange can pair the two signed requests
  and learn who dealt with whom, also when nobody writes. The text says that
  the exchange learns "that a DID had a deal with that agreement id, and
  nothing more". The user section (change.md:71) says that nothing goes to the
  exchange unless a party acts. The reason for the owner's choice on question
  10 says that the exchange learns a deal only from a person who chose to
  write. All three are not true.
  *Failure case:* Asha takes one session with a therapist from her village
  exchange. Nobody writes. The owner of the exchange gets two requests with
  one agreement id, one signed by Asha and one by the therapist.
  *Fix:* The request carries `sha256(agreement id ‖ asker DID)` and not the
  id. For every stored write, the exchange indexes this value for both
  parties, so it can still answer. Two requests of one deal then have
  different values, and the exchange cannot pair them without the id. Start
  the first ask after a random delay of up to one day, so that the times do
  not pair them either. Name the asks in ADR-0032 decision 1 and in the user
  section: the exchange sees that this person asked. Tell the owner, because
  question 10 was decided on the old statement.

#### Major

- [x] **P52 — major. `exchange.report-final` has no checks, limits or
  retention.**
  *Where:* change.md:339-357 (the checks), 400 (the method); RP-1, RP-40,
  RP-42.
  *Problem:* The method table says only "the issuer is a party". The publish
  checks and RP-1, RP-40 and RP-42 name evidence, responses and opinions. No
  text says that a final proof must name this exchange, must prove the
  agreement, must carry no quote and no disclosure, counts in a daily limit,
  or is ever removed.
  *Failure case:* Two new keys send final proofs of up to 64 KiB, as many as
  they want. They are not in the 50 000 store limit and are never removed. The
  disk becomes full.
  *Fix:* Add an RP row. `report-final` runs publish checks 1 to 6, with a
  complete snapshot required. It has a daily limit for each signer and a store
  limit, and it stores only the times (P51). Say whether it uses the 2 000
  records of one day. If it does, honest automatic sends use the budget of
  real evidence.
  *Status:* Fixed (733fbd5e). RP-46: `agreement-unknown`, publish checks 1 to 6 with a complete snapshot, only the times are stored, no daily record limit, removed with the agreement's records.

#### Minor

- [x] **P53 — minor. A removed signer can send the same records again.**
  *Where:* change.md:365; RP-40.
  *Problem:* `remove-signer` leaves a marker that reads show. No text says
  that the marker refuses a new send. The removed records were public through
  `exchange.evidence`. Also, a flood uses many keys, and one removal takes one
  key.
  *Failure case:* The owner removes false records. The signer, or any reader
  who kept a copy, sends them again, and they are stored again.
  *Fix:* The marker refuses every later write of that signer. Add removal of
  all records that name one party, for many keys that deal with one member.
  Say in the known limits that a flood can fill the store in about 25 days.
  *Status:* Fixed (733fbd5e). The marker refuses the signer's later writes (`signer-removed`); up to 100 signers in one call; the 25-day fill is a known limit. Rejected in part: no removal by subject, because it would remove the subject's honest reviewers with one call.

- [x] **P54 — minor. Check 6 names two different time limits.**
  *Where:* change.md:352.
  *Problem:* The check says "holds, or held within `retention_secs`". The next
  sentence keeps the row for `MAX_RETENTION_SECS` (5 years), so that an EEP
  redeemed long after still passes.
  *Failure case:* With a short `retention_secs`, one builder refuses the
  evidence of a redemption deal (`no-listing-here`), and another accepts it.
  *Fix:* Name one limit in check 6.
  *Status:* Fixed (733fbd5e). Check 6 names only `MAX_RETENTION_SECS`.

- [x] **P55 — minor. The `counterparties` bug is not fixed on `main`.**
  *Where:* change.md:453 (step 4).
  *Problem:* The text says "fixed on `main` apart from this change". At this
  check `main` is `1cb8ffe2` and has no fix. The fix is uncommitted work in
  another session.
  *Failure case:* G3 is built on this sentence. The builder does not change
  `counterparties`, and contact questions find no past provider.
  *Fix:* Write that a separate change must fix it, and make G3 depend on it.
  Or merge that fix first.
  *Status:* Fixed (733fbd5e). The text says a separate code change fixes it; G3 needs it merged (change.md tasks and task.md).

- [x] **P56 — minor. "Not received" can be listed before the work is due.**
  *Where:* RP-12 (c); the known limits.
  *Problem:* Case (c) opens 30 days after the deal formed. The work can be due
  months later. This came from my P5 fix text.
  *Failure case:* Asha books a hall for a date in six months. On day 31 the
  customer publishes "not received". A reader sees a complaint about work that
  is not due.
  *Fix:* Add it to the known limits. Show the deal date and "the work may not
  be due yet" beside a claim that rests only on the 30 days.
  *Status:* Fixed (733fbd5e). Known limit and the RP-13 label "the work may not be due yet" with the deal date.

- [x] **P57 — minor. A response cannot carry an EEP version.**
  *Where:* RP-8, RP-12 (b), RP-13; the `response` record (change.md:243).
  *Problem:* RP-12 (b) lets a publisher dispute an `issued` commitment by
  leaving the EEP version out of its record. A response can carry settlement
  records, a confirmation or a snapshot, but not an EEP version.
  *Failure case:* Asha issued the EEP, and Ravi's record leaves it out. Asha
  cannot show the signed version. Readers see only words.
  *Fix:* Let a response carry the subject's EEP versions of that commitment,
  and let RP-13 read them.
  *Status:* Fixed (733fbd5e). A response carries `eep_records`, and RP-8 and RP-13 read them.

- [x] **P58 — minor. A different exchange on a demand quote gets no warning.**
  *Where:* RP-45.
  *Problem:* The holder's node "compares" the two exchanges. No text says what
  happens when they are different.
  *Failure case:* A changed issuer puts its own exchange in the demand quote.
  The holder sees only the normal line "opinions will be published at …" and
  accepts.
  *Fix:* Warn when they are different, and name the exchange of the issuing
  agreement.
  *Status:* Fixed (733fbd5e). RP-45 warns, names the issuing exchange, and blocks automatic acceptance; it also says when it cannot check.

## Doc review round 4 — fixes confirmed — Claude Sonnet 5.6 (Claude Code), 2026-12-26

Checked at `cae6522a` (the fixes are in `733fbd5e`). The code is the same as
`main` at `1cb8ffe2`. "change.md:N" is a line at `cae6522a`. No code was built
or tested.

**Summary of open items:** 1 blocker, 1 major, 1 minor (3 open). The review
cannot be closed yet.

- Confirmed fixed (8 of 9): P3, P52, P53, P54, P55, P56, P57, P58.
- P53: I accept the rejected part. Removal of all records about one subject
  would also remove the subject's honest reviewers.
- Reopened (1): P51 (blocker). The note is in its place above.
- New (2): P59 (major), P60 (minor). Both come from the new rule of question 10.

**For the M08G start.** P3 is closed, so G1a can build the window function.
P59 can add one rule to it, and the owner has to choose that first. The two
other open items are G2 work.

### What was checked and found correct

- **False final snapshot (P3).** A writer's snapshot now ends only the writer's
  window. The other party keeps its window until its own final proof or the
  cap.
- **`report-final` (P52).** It needs a known agreement and publish checks 1 to
  6, stores only a time, and a second one changes nothing. So it cannot fill the
  store.
- **Send queue.** `given-up` and a failed reply call now have a rule.
- **Unchecked records.** `read-evidence` with `record_ids` checks them.

### Note for the slice plans (not a finding)

- **P57, G1b.** Verify each EEP version in a response and tie it to the deal by
  its cause, as publish check 7 does.

### Findings

#### Major

- [x] **P59 — major. The first writer now has up to a year, not 14 days.**
  *Where:* RP-17, RP-46; "Writing window of party X" (change.md:419); D-RP-6
  (change.md:641).
  *Problem:* A window ends early only by the party's own final proof. A node
  sends one only after the other party wrote. So when nobody writes, no window
  ends before the cap, and the first writer can write on any day of that year.
  D-RP-6 says that the window ends 14 days after the deal became final. VX-43
  and the overview say the same. Question 10 did not tell the owner about this
  effect.
  *Failure case:* A deal ends well in January and nobody writes. In November
  Ravi is angry about another thing and writes a `0`. Asha's node sees it
  within 7 days, and Asha has 14 days to answer about work from ten months
  before.
  *Fix:* The owner chooses. (a) Keep it, change D-RP-6, and state it in the
  known limits and the user section. (b) Keep 14 days for the first write: the
  Hub offers it only that long, and when the exchange holds no write from the
  other party, it refuses a write whose final snapshot was signed more than 14
  days before. A changed writer can sign a new snapshot, so state that. I
  recommend (b).
  *Status:* Fixed (5cfecb6b). Option (b) is written in RP-17 and the windows: with no write from the other party, an opinion whose final snapshot was signed more than 14 days earlier is refused; the Hub offers the first write for 14 days. The weak point is a known limit. Put to the owner as open question 11 (recommendation (b)).

#### Minor

- [x] **P60 — minor. Two sentences give two ask schedules.**
  *Where:* change.md:391, 407, 424.
  *Problem:* Line 391 and question 10 say: once a day for 14 days, then once a
  week. Line 407 adds "once a day while its own window is open". A window with
  no final proof is open until the cap. Line 424 also says that the other node
  sees a write "at most 7 days after that party's deal is final". A write can
  come months after that.
  *Failure case:* One builder sends a request each day for a year for every
  finished deal. Another sends one each week.
  *Fix:* Keep one schedule. Write "at most 7 days after the write, or after
  the deal is final, whichever is later".
  *Status:* Fixed (5cfecb6b). One schedule in Automatic final proof; the longest delay says "at most 7 days after the write, or after the deal is final, whichever is later".

## Doc review round 5 — fixes confirmed — Claude Sonnet 5.6 (Claude Code), 2026-12-26

Checked at `adc63fea` (the fixes are in `5cfecb6b`). The code is the same as
`main` at `1cb8ffe2`. "change.md:N" is a line at `adc63fea`. No code was built
or tested.

**Summary of open items:** 0 blocker, 0 major, 2 minor (2 open).

- Confirmed fixed (3 of 3): P51, P59, P60.
- New (2): P61 and P62, both minor. Both are gaps in the new text.
- Owner questions 10 and 11 are decided. I do not raise them again.

**For the M08G start.** No blocker or major is open. P61 and P62 are text
fixes. Fix them before the merge, because ADR-0032 is a permanent record.

### What was checked and found correct

- **Hashed asks (P51).** The agreement id is the record id of the quote, so the
  exchange cannot guess it for a deal that nobody wrote about. The two parties
  send different values.
- **Late first opinion (P59).** After one party writes, the other party's node
  sends its final proof, and then the first party's node does the same. So both
  windows end.
- **One schedule (P60).** The schedule and the longest delay agree.

### Note for the slice plans (not a finding)

- **G2.** "The first opinion" rule says "an opinion" (change.md:422). Apply it
  to the author's first write only. A later revision must not be refused
  because its snapshot is old.

### Findings

#### Minor
- [x] **P61 — minor. The text around the new 14-day rule does not agree with
  itself.**
  *Where:* change.md:72, 112, 163 (RP-20), 422; RP-46; "Times".
  *Problem:* (a) Line 112 promises the label "written <N> days after the work
  ended". No RP criterion asks for it. RP-20 gives only "written before the
  work ended". The exchange also cannot compute N: `report-final` stores only
  `final_at`, which is a receive time, and not the time the snapshot was
  signed. (b) "Times" says that no signing time is used except the deal date.
  RP-17 now uses the signing time of the final snapshot. (c) The Hub counts
  its 14 days from "its own copy of the deal became final" (line 422). The
  exchange counts from the signing time. (d) Line 72 says that the second
  party has "14 days after its own deal ends". Its window ends 14 days after
  its final proof, which can be later.
  *Failure case:* Asha's node is offline for three weeks. Then her copy
  becomes final, and the Hub offers to write. The exchange answers
  `window-closed`.
  *Fix:* `report-final` also stores the signing time of the final snapshot.
  Put the "written <N> days after" label in RP-20. Add the second exception to
  "Times". The Hub counts from the signing time. On line 72, say "14 days
  after its software tells the exchange that the deal ended".
  *Status:* Fixed (a0d61a81). `report-final` also stores the snapshot's signing time; RP-20 has the "written <N> days after" label; "Times" names the second exception; the Hub counts from the signing time; the user section says "after its software tells the exchange". The G2 note is applied too: the rule covers the author's first opinion only.
- [x] **P62 — minor. The text says that the two asks cannot be paired; the
  times can still suggest a pair.**
  *Where:* ADR-0032 decision 1; change.md:71, 394, 622.
  *Problem:* Both schedules start within one day of the same event, and later
  run weekly. A random delay of one day does not hide this when the exchange
  has only a few asks. The ADR also says "about once a week". The schedule is
  once a day for the first 14 days.
  *Failure case:* A village exchange gets two new series of asks on one
  Tuesday and no other series that week. Its owner can guess that the two
  people had one deal.
  *Fix:* Say "the exchange cannot pair the two asks by their content; when it
  has few asks, the times can still suggest a pair". Say "daily for the first
  14 days, then weekly". Put the limit in the known limits too. No design
  change.
  *Status:* Fixed (a0d61a81). The ADR, the user section, the schedule and the question 10 note now say "by their content" and "daily for the first 14 days, then weekly"; the time limit is in the known limits.

## Doc review round 6 — fixes confirmed — Claude Sonnet 5.6 (Claude Code), 2026-12-26

Checked at `9d2cb16e` (the fixes are in `a0d61a81`). The code is the same as
`main` at `1cb8ffe2`. No code was built or tested.

**Summary of open items:** 0 blocker, 0 major, 0 minor (0 open). The review is
closed.

- Confirmed fixed (2 of 2): P61, P62.
- No new finding.

### Notes for the slice plans (not findings)

Two short sentences say less than the full rule. Follow the full rule.

- **G2.** RP-17 says "an opinion" for the 14-day refusal. The rule is in
  "Writing window of party X": only the author's first opinion.
- **G2.** Item 4 of "The windows" gives only "written before the work ended".
  RP-20 also says when the label changes to "written <N> days after the work
  ended".
