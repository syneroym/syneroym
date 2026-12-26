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
  *Status:* Fixed (39ca5964)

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
  *Status:* Fixed (39ca5964). Times are receive times; final proof is per party, and the writer's own snapshot ends the writer's window whoever sends it. The longest delay is stated. `seen_at` defines formation for the cap.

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
  *Status:* Fixed (39ca5964). RP-12 now has cases (a) to (c); a response may carry the subject's settlement records.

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
  *Status:* Fixed (39ca5964)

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
  *Status:* Fixed (39ca5964). Evidence reads get their own permit, one in each 4 seconds; parts keep their first record.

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
  *Status:* Fixed (39ca5964). Gate and per-person limit added. No per-subject limit: a cartel could fill it with praise and block real bad records.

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
  *Status:* Fixed (39ca5964). The resolution window ends no earlier than 7 days after final, and early opinions get a label. The cap's length is new open question 8 (owner).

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
  *Status:* Fixed (39ca5964). `transaction` signs; `exchange.send-reputation { envelope, home_exchange }` queues; local method table added.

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
  *Status:* Fixed (39ca5964)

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
  *Status:* Fixed (39ca5964)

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
