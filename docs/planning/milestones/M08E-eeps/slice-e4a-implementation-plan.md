# M08E slice E4a — Redemption inside an agreement: implementation plan

*Reader: the developer (or AI) who carries out slice E4a, the tool that reviews
this plan, and the project owner, who answers the questions in section 2.1. You
do not have the planning conversation. This plan is meant to stand alone.*

**Status: plan reviewed 2026-12-12 (round 1 folded; 18 items closed). The owner answered
section 2.1 on 2026-12-12: Q1 (b), one PR; Q2 to Q5 as recommended.**

**Base.** Every link was checked on `feat/m08e-e4a-redemption-in-agreement` at
`db420bb1`, which is `main` after the merge of E3b
([PR #430](https://github.com/syneroym/syneroym/pull/430)). Links are relative
to this folder. "OB doc:N" means line N of
[the obligations change doc](../../changes/roym-obligations/change.md), "VX
doc:N" line N of [the value exchange change doc](../../changes/roym-value-exchange/change.md),
and "AG doc:N" line N of [the agreements change doc](../../changes/roym-agreements/change.md),
all on this base.

**Dependencies.** [task.md](task.md), section 4: E4a needs E3b. E3b is
"Merged" in [status.md](status.md) (`db420bb1`, PR #430).

**Change docs.** The prompt named three: roym-obligations, roym-value-exchange
and roym-agreements. task.md names the same three for E4a. No other change doc
is involved.

**Size and PRs.** task.md sizes E4a as L. The owner chose one PR (section
2.1, Q1 (b)), on this branch. The steps still come in two parts, in this
order, so each part can be checked before the next starts:

- **Part 1 — the claim** (steps S1 to S6). The claim rounds in `obligation`,
  `held-check`, the `eep-return` kind on the deal path, the
  `commitment-failure` with `eep-claimed`, the new track end, and the narrow
  `agreement.cancel` rule. No Hub change.
- **Part 2 — resolving a return** (steps S7 to S12). `resolve-return`, the
  resolve pass in `transaction`, the filing of a closing or reinstating `eep`
  card, partial redemption, set-off, the Hub and demo story 80.

**Extra points.** The prompt's field for extra points of this slice was
"none".

## 0. Read first, and the rules

- `AGENTS.md`, all of it. The rules this slice touches most:
  - Function length (100 lines) and match arms (about 10 lines).
  - File size (800 lines). Several `transaction` files are at or near the
    limit: `backup/sections.rs` is 782 lines and `backup.rs` 792. See
    section 7.4.
  - Module layout: `<name>.rs` beside `<name>/`, never `mod.rs`.
  - Imports: types by `use`, functions through their parent module.
  - Comments explain why, never which plan, slice or review finding.
  - Reuse the test harness: `SubstrateTestContext` and `common/roym.rs` for
    substrate tests, the shared `TestHost` for service tests, the E3b
    `FakeObligation` for `transaction` tests.
  - "Writing for readers" and the section "How this is shown to an end user".
- [session-strategy.md](../../session-strategy.md).
- [task.md](task.md), section 1 (the size rules), the E4a bullet of section 3,
  and section 5 (VX-17 option A in M08E).
- The obligations change doc: [The claim](../../changes/roym-obligations/change.md#the-claim)
  (OB doc:495), [Resolving a return](../../changes/roym-obligations/change.md#resolving-a-return)
  (OB doc:526), Partial redemption (OB doc:559), Set-off (OB doc:569), Expiry
  (OB doc:594), "In-agreement records after a restore" (OB doc:833), the claim
  rows (OB doc:850), the write order rows Claim, Release and Resolve
  (OB doc:887 to 889), the EEP states (OB doc:897 to 921), Methods
  (OB doc:1076 to 1079, 1095 to 1101), and the `eep-return` table
  (OB doc:405 to 416).
- The agreements change doc: the commitment failure (AG doc:534 to 546), the
  states and reason codes (AG doc:602 to 654), the commitment events
  (AG doc:683, 684), "Who reserves" (AG doc:768 to 780).
- [slice-e3-implementation-plan.md](slice-e3-implementation-plan.md): D-E3-12
  (the E3b issue pass and filing arm). E4a copies its shape.
- Every review in this folder: [slice-e0-review.md](slice-e0-review.md),
  [slice-e1-review.md](slice-e1-review.md), [slice-e2a-review.md](slice-e2a-review.md),
  [slice-e2b-review.md](slice-e2b-review.md), [slice-e3-review.md](slice-e3-review.md).
  Section 7.3 lists what this plan takes from them.

### Terms used in this plan

- **EEP** (earnest effort promise): a signed promise by its **issuer** to
  accept it against what the issuer offers. It names a **holder**, a face
  value and an expiry. Each change is a new signed **version**. See
  [docs/TERMINOLOGY.md](../../../TERMINOLOGY.md).
- **Redemption**: an ordinary agreement in which the holder gives an
  `eep-return` commitment (it gives the EEP back) and the issuer gives what the
  holder asked for, usually a `fulfilment`.
- **Claim**: the issuer's lock on the returned version, taken on the issuer's
  own node when the agreement is signed. It works like a seat reservation of
  the scheduling extension. A claim lives in **rounds**: a new round is taken
  after a release.
- **Writer**: the quote author. It is the only node that writes the
  agreement's progress snapshots.
- **G**: the commitments the issuer gives in the agreement, other than
  `eep-return` commitments. The issuer resolves a return when every one of G is
  final.
- **Resolve**: the issuer signs version v+1: `closed` with cause `returned`
  (a close), or `live` with cause `reinstated` (a reinstatement).
- **Hold**: in this plan, a reservation (extension) or a claim (EEP). The
  "owner" of a hold is the node that takes, confirms and releases it.

## 1. What E4a does, in one paragraph

A holder can now give an EEP back inside an agreement. The issuer's node
**claims** the returned version when it signs: in the writer's decision when
it is the writer, in `agreement.accept` when it is the counterparty. The claim
uses the same reserve, confirm and release steps that the deal core already
runs for scheduling seats, so the decision, recovery, "release after confirm",
the counterparty's confirm, the `commitment-failure` and the backup re-reserve
all work for claims with no second copy. The holder's node checks with
`held-check` that it holds the version before it signs. When every other
commitment the issuer gives is final, the issuer's node **resolves** the
return: it signs a closing version, or a reinstatement when the issuer never
delivered or never claimed delivery. The version goes as an `eep` card, and
the writer moves the `eep-return` commitment to `closed` or `reinstated`. A
partial redemption (a change EEP) and a set-off (two returns in one
agreement) need no new mechanism. The writer refuses `agreement.cancel` when
the counterparty issuer would close at once. The Hub's quote form gets an
"EEP back" line, and the wallet shows the closed or reinstated EEP.

## How this is shown to an end user

- Bob holds a ₹200 promise (an EEP) from Alice. Bob sends Alice a normal
  enquiry in their conversation: "I want your lesson, and I pay with your
  promise."
- Alice opens the quote form. She adds a line "EEP back" and picks the ₹200
  promise that Bob holds. She sends the quote.
- Bob accepts. The deal forms. If the same promise is already used in another
  deal, the deal does not form, and both Hubs say "Another deal already
  claimed this promise".
- Alice gives the lesson and marks it done. Bob confirms it.
- Alice's Hub then sends a card "returned": the promise is closed. Both
  wallets show the promise as closed.
- If Alice never gives the lesson, the promise comes back to Bob as a new
  version, and his wallet shows "given back to you".

How a developer can see it work:

- `cargo nextest run -p syneroym-substrate --test roym_eep_return_e2e`: two
  nodes redeem an EEP, set off two EEPs, and race two agreements for one EEP.
- `cargo nextest run -p syneroym-roym-core eep::resolve`: the table of every
  combination of issuer-given commitment states (OB-21).
- `mise run demo` runs story 80 to the step where both wallets show the EEP
  closed.

Part 1 alone shows nothing new to an end user: it has no Hub change. Part 2
shows all of the above.

## 2. Points for the owner

### 2.1 Questions

**Q1. One PR or two?**

E4a touches `obligation` (claim rounds, resolve, held-check, a second receive
path), `roym_core` (failure reason, track end, the resolve table), the deal
core's hold machinery in `transaction` (every call site of
`hooks::Reservations`), the filing arm, backup, the Hub and the demo. E3 was
split at a similar point and each part was reviewed in 3 to 4 rounds.

- (a) Two PRs: E4a1 (the claim, steps S1 to S6) and E4a2 (resolve, Hub, demo,
  steps S7 to S12). After E4a1, an `eep-return` deal forms and claims, but the
  claim only ends by a release, or the `eep-return` ends `ended-unconfirmed`
  at its track end. No Hub offers the line yet, so no person can reach that
  state.
- (b) One PR.

**Recommendation: (a).** Each half has its own tests and its own reviewer
focus (hold machinery, then resolution and the Hub). The cut is clean: E4a2
only reads what E4a1 stores.

**Owner answer (2026-12-12): (b), one PR.** The split was only about review
size, not about meaning: no design choice depends on it. One PR also removes
the in-between state of (a), where `main` accepts an `eep-return` that can
never resolve. To keep review findings few, the implementer runs the part 1
checkpoint (S6) before part 2, and a reviewer may review part 1's commits
first.

**Q2. How does the Hub start a redemption in the conversation?**

The obligations doc says a redemption starts "as for any deal" when the two
already talk (OB doc:437), and that the Hub has a "redemption form"
(OB doc:567). It does not say what the form looks like.

- (a) The quote form gets one new line kind, "EEP back" (`eep-return`). With
  giver "them", it lists the live EEPs this node issued whose holder is the
  other person (from `eep.list`, `issued`). With giver "me", it lists the
  live EEPs this node holds whose issuer is the other person (`eep.list`,
  `held`). The face value fills the declared value and cannot be edited. The
  holder starts with a normal enquiry. The option shows only when the list is
  not empty.
- (b) As (a), plus a "Redeem" button on a held EEP in the wallet that opens
  the conversation of the agreement that issued it, with an enquiry form.
- (c) As (a), but only the issuer's direction (giver "them").

**Recommendation: (a).** Both directions are needed for a set-off
(OB-24, VX-20), where the writer gives one return and receives the other.
(b) needs a way from a held EEP to its conversation that the wallet does not
have (the held row keeps no conversation), and the demand of E4b is the
holder's real "Redeem" path. Record (b) in the backlog for E4b.

**Owner answer (2026-12-12): (a).**

**Q3. The change EEP of a partial redemption.**

OB doc:567 says "the Hub's redemption form offers this when the chosen goods
cost less than the face value".

- (a) When the form has an "EEP back" line from the other person and the
  lines this node gives (other than EEP lines) declare less than its face
  value, the form shows "Give ₹100 back as a new EEP". One tap adds an
  `eep-issue` line from this node with that value. The person can remove it.
- (b) No suggestion. The person adds an `eep-issue` line by hand.

**Recommendation: (a).** It is the only place the person sees that the values
do not balance. It adds one hint and one button, and it reuses the E3b EEP
line.

**Owner answer (2026-12-12): (a).**

**Q4. The issuer's wallet word while a claim holds.**

On the issuer's node, an EEP inside an open redemption is still `live` by
its latest version. The wallet could say "claimed".

- (a) Add a `claimed` state word on the issuer's list in E4a. `eep.list`
  then reads the claim rows of every issued EEP.
- (b) Leave it for E4c (limits, totals and the event log), with a backlog row.

**Recommendation: (b).** No criterion of E4a needs it, the conversation
already shows the open deal, and E4c reads the same rows for the stated
total.

**Owner answer (2026-12-12): (b).**

**Q5. How a claim gets the facts it checks.**

`obligation.claim` must check the holder's DID, the currency and the quote's
expiry (OB doc:508, 520). The deal core's hold calls today pass only the
agreement id and the commitment (`Reservations::reserve(host, agreement,
commitment)`,
[hooks.rs:78](../../../../crates/roym_transaction/src/app/hooks.rs#L78)). At
`agreement.accept` the agreement row may not be stored yet
([agreement_ops.rs:355](../../../../crates/roym_transaction/src/app/agreement_ops.rs#L355)
builds it in memory and stores it at line 214, after the reservations), so the
EEP branch cannot read it.

- (a) Change the trait to take a small `HoldDeal` value: the agreement id, the
  terms and the two party DIDs, built from the agreement row at each call
  site. `release` also gets a `ReleaseWhy` (`deal-ended` or
  `commitment-cancelled`). One `impl`, nine call sites in `src` and seven in
  tests (section 4, row T1).
- (b) Store the agreement row before the reservations in `agreement.accept`,
  and let the EEP branch read it. Smaller diff, but the row is then stored for
  an acceptance that may still fail, and the hold code reads storage it does
  not own.
- (c) A separate claim path beside the trait. Every step of the decision,
  recovery, confirm, failure and backup would need a second copy.

**Recommendation: (a).** The data the hold needs is passed, not read on the
side. It is a mechanical change, and the compiler finds every call site.

**Owner answer (2026-12-12): (a).**

### 2.2 Points found while reading

1. **The cancel rule is written two ways in the obligations doc.** OB-41
   (OB doc:171) and "Resolving a return" (OB doc:552) say: refuse when the
   counterparty receives an `eep-return` and gives no commitment other than
   `eep-return` commitments. Methods (OB doc:1101) says: refuse when the
   agreement has any `eep-return` whose receiver is the counterparty. The
   owner decided the narrow rule (open question 18, 2026-11-26). E4a builds
   the narrow rule and fixes OB doc:1101 at close-out.
2. **`agreement.accept` can leave a hold behind today.** It reserves
   ([agreement_ops.rs:192](../../../../crates/roym_transaction/src/app/agreement_ops.rs#L192))
   and then calls `require_can_issue` (line 193). A refusal of `can-issue`
   returns with the seats still held until the quote expires. E4a moves both
   signing gates (`can-issue` and the new `held-check`) before the holds, so a
   refused gate never leaves a claim (D-E4a-5). The same order is used in
   `quote.set`.
3. **The scheduling extension's key row is a hint, not a fence.**
   `key:<agreement>:<commitment>` is overwritten and holds the newest
   generation
   ([rows.rs:96](../../../../crates/roym_scheduling/src/app/reservation/rows.rs#L96));
   the unique row per generation is `rsv:<digest>`. The obligations doc
   writes the claim key as `key:<agreement>:<commitment_id>:<generation>`
   (OB doc:850), created once and never overwritten. E4a follows the doc: no
   row is overwritten, and a reader probes generations from 1 upward. The
   number of generations of one pair is small (one per release and re-claim).
4. **The `eep-return` track end does not exist yet.** `apply_tick` uses
   `track_end(window, agreed_at)` for every commitment
   ([progress.rs:421](../../../../crates/roym_core/src/progress.rs#L421)), and
   so do the tick check
   ([progress_ops.rs:298](../../../../crates/roym_transaction/src/app/progress_ops.rs#L298))
   and `AgreementView.track_ends`
   ([agreement_ops.rs:107](../../../../crates/roym_transaction/src/app/agreement_ops.rs#L107)).
   An `eep-return` has no window, so it would end 30 days after agreement,
   with no resolution window. `RESOLUTION_WINDOW_SECS` and
   `ISSUER_TICK_GRACE_SECS` are in no source file. D-E4a-8 adds one function
   for all three callers.
5. **`obligation.receive` stores any version whose holder is the person**
   ([receive.rs:26](../../../../crates/roym_obligation/src/app/receive.rs#L26)).
   That was enough for version 1. A closing or reinstating version must
   extend a chain the node holds (OB-43), as `deliver` already checks
   ([receive.rs:164](../../../../crates/roym_obligation/src/app/receive.rs#L164)).
   E4a makes `receive` use the same chain check for a version above 1.
6. **The writer's failure filing names the giver only.**
   `check_against_agreement` refuses a failure unless the commitment's giver
   is the counterparty and the signer is the counterparty
   ([sync/failure.rs:52](../../../../crates/roym_transaction/src/app/sync/failure.rs#L52)),
   and it never checks the reason against the commitment. For an
   `eep-return`, the signer is the receiver (OB doc:522). E4a checks by kind,
   and checks the reason too.
7. **`FailureReason` has one value**
   ([commitment_failure.rs:36](../../../../crates/roym_core/src/commitment_failure.rs#L36)).
   The transition table already maps a `failure` of an `eep-return` to
   `failed` with `eep-claimed`
   ([transition.rs:320](../../../../crates/roym_core/src/deal/transition.rs#L320)),
   but `apply_failure` writes the record's reason over it
   ([progress.rs:386](../../../../crates/roym_core/src/progress.rs#L386)). So
   the record must carry `eep-claimed`. E4a adds `FailureReason::EepClaimed`.
8. **The validator still refuses `eep-return`**
   ([deal.rs:417](../../../../crates/roym_core/src/deal.rs#L417)), after it
   checks the return terms. Part 1 removes the refusal.
9. **The obligation event log is E4c.** OB doc:889 says a `ver:<id>:<v+1>`
   with another cause records a conflict in the log. The log (`eeplog.*`)
   is built in E4c ([task.md](task.md), E4c). E4a answers
   `version-superseded` and keeps the stored version; E4c adds the log entry
   (backlog row, section 8).
10. **The import of `obligation` checks no row.** `section_rows` puts every
    row as it is
    ([backup.rs:122](../../../../crates/roym_obligation/src/app/backup.rs#L122)).
    The new claim rows are in the same `eeps` section, so they are exported
    and imported with no change. They are not checked at import, as no
    `eeps` row is today. Backlog row (section 8).
11. **A version that arrived but was not received yet can lose to the tick.**
    `agreement.progress` ticks the agreement directly
    ([progress_ops.rs:275](../../../../crates/roym_transaction/src/app/progress_ops.rs#L275)).
    If a closing card was filed but `receive` faulted, and the track end
    passes before the next sync, the `eep-return` ends `ended-unconfirmed`.
    The obligations doc already accepts this: the version still ends the EEP
    on both nodes, and only the commitment's state stays (OB doc:413). The
    resolution window (7 days) makes it rare. No change.

### 2.3 Deviations the implementer writes

Write each in the change doc that owns the design it changes, under its
Deviations section, with the date:

- **Obligations doc, E4a block:**
  - The claim key rows are probed from generation 1 upward; no pointer row
    (point 3).
  - `obligation.receive` checks the chain for a version above 1 (point 5).
  - A `ver:<id>:<v+1>` with another cause answers `version-superseded`; the
    log entry comes with the log in E4c (point 9).
  - Claim rows are not checked at import (point 10).
  - A re-claim after an expiry is refused; the claim row comes back with the
    `obligation` bundle.
  - A closing version (`returned`) uses `expires_at_secs = max(original,
    now + 30 days)`, the same rule as a reinstatement, because
    `RecordDraft::validate` refuses an expiry in the past (the obligations doc
    gives this rule for a reinstatement only, OB doc:555).
  - `obligation.held-check` takes `{ eep_id, version, eep_record, issuer_did }`
    and answers `{ held: true }` (or `eep-not-held` / `eep-terms-mismatch`).
    `obligation.claim`, `.claim-confirm`, `.claim-release` and `.resolve-return`
    use `ClaimInput` (with `eep_record`, `face_value_minor`, `currency`,
    `holder_did`, `quote_expires_at_secs`), `ClaimOutput`, `ClaimReleaseInput`,
    `ResolveReturnInput` and `ResolveReturnOutput`.
  - The Hub's "EEP back" line and change suggestion, as the owner answers Q2
    and Q3.
  - The answer to Q4.
  - Any size or timing difference found while building.
- **Agreements doc** (status `done`; add rows to its Deviations only):
  - The receiver owns the hold of an `eep-return` (AG doc:770 says the
    receiver case "is not in v1").
  - A `commitment-failure` of an `eep-return` is signed by its receiver, with
    reason `eep-claimed` (AG doc:536, 543, 684, 708).
  - `agreement.cancel` is also refused with `eep-return-to-counterparty`
    (AG doc:647, 683; AG-9).
  - The hold calls carry the deal's terms and parties, and a release carries
    why (Q5).
  - The signing gates run before the holds in `agreement.accept` (point 2).
- **Value exchange doc:** none expected. VX-17 and VX-20 get their Test cells.

## 3. What E4a meets

### 3.1 Criteria, per change doc

**Obligations doc** (task.md, E4a):

| Id | Part E4a meets | Where | Step part |
| --- | --- | --- | --- |
| OB-11 | a claim of an expired EEP is refused (`eep-expired`); a claim taken before the expiry still resolves (closes or reinstates) after it | `obligation` claim, resolve (`resolve-return`) | part 1, part 2 |
| OB-20 | one version, two agreements: one forms, the other `not-formed` / `reserve-failed` with `eep-claimed`; re-claim after release | claim rounds; deal core holds | part 1 (service), part 2 (two-node) |
| OB-21 | close or reinstate by `resolve(G)`; release on cancel or not-formed | `roym_core::eep::resolve`; resolve pass | part 2 (part 1 for the release part) |
| OB-22 | a closing version or reinstatement after a restore is taken from the node's own card (no version-1 case: E3b did it) | resolve pass, `resolve-return` with `found_card` | part 2 |
| OB-24 | set-off: both versions closed at formation | resolve pass with G empty | part 2 |
| OB-39 | late countersign on the counterparty issuer: confirm or new round, else failure `eep-claimed` | `claim-confirm`; `sync/confirm.rs` | part 1 |
| OB-40 | the issuer's own last-resort resolution | resolve pass | part 2 |
| OB-41 | `agreement.cancel` refused with `eep-return-to-counterparty`, narrow rule | `progress_ops::cancel_at` | part 1 (service), part 2 (two-node race) |
| OB-45 | partial redemption with a change EEP | existing issue pass plus resolve | part 2 |
| OB-46 | the holder refuses to sign a return of a version it does not hold live (`eep-not-held`) | `held-check`; `quote.set`, `agreement.accept` | part 1 |
| OB-52 | a confirmed claim of a deal that ends `not-formed` is released and can be claimed again | `release_each` after a refused confirm | part 1 |
| OB-62 | the counterparty issuer keeps the claim until quote expiry plus 30 days on `expired`; `not-formed` releases at once | `hooks::release_after_quote_expiry` | part 1 |

**Value exchange doc:**

| Id | Part E4a meets | Test |
| --- | --- | --- |
| VX-17 | a returned EEP cannot be spent elsewhere (the claim); option A of the reissue (reinstate only when the issuer never delivered or never claimed delivery) | OB-20, OB-21 tests |
| VX-20 | set-off in one bilateral step | OB-24 test |

**Agreements doc:** no criterion changes. AG-9 (cancel) and AG-16
(commitment failure) keep their tests; E4a adds Deviations only (section 2.3).

### 3.2 Schema versions

No record type gets a new version. `commitment-failure` stays version 1: its
`reason` is an enum on the wire, and `eep-claimed` is a new value that an E3b
node refuses to parse. Pre-release rule: no compatibility shim (the product is
not released). `eep` records are unchanged: E3a already defined the `returned`
and `reinstated` causes ([eep.rs:82](../../../../crates/roym_core/src/eep.rs#L82)).
The `obligation` and `transaction` backup schema versions stay: the new rows
are in existing sections, and the new ledger row kind is validated by a new
arm (D-E4a-11).

## 4. Behaviour-change audit

Every wire or behaviour change. Everything not listed stays the same.

| # | Change | Who sees it | Step part |
| --- | --- | --- | --- |
| T1 | `hooks::Reservations` methods take `&HoldDeal` instead of `agreement: &str`; `release` takes a `ReleaseWhy`. `ExtensionHooks` sends the same `reservation.*` calls as before. | internal only | part 1 |
| T2 | `hooks::reserved_by(terms, role)` also yields each `eep-return` that `role` **receives** | decision, accept, confirm, release, backup re-reserve | part 1 |
| T3 | An `eep-return` hold calls `obligation.claim`, `.claim-confirm`, `.claim-release` | `obligation` | part 1 |
| T4 | `release_after_quote_expiry` releases an `eep-return` claim only once now ≥ quote expiry + 30 days, with its own marker `released:<agreement>:<commitment>`. Extension seats keep today's timing and marker. | counterparty issuer | part 1 |
| T5 | `quote.set` and `agreement.accept` call `obligation.held-check` for each `eep-return` this node gives; refusal `eep-not-held` | the holder's Hub | part 1 |
| T6 | In `agreement.accept`, `can-issue` and `held-check` run **before** the counterparty's holds (they ran after the seats) | the counterparty | part 1 |
| T7 | `deal::validate` accepts `eep-return` (it answered `commitment-kind-not-supported`) | every node that sets or verifies a quote | part 1 |
| T8 | `commitment-failure` reason may be `eep-claimed`; the counterparty signs it when a `claim-confirm` is refused | both parties | part 1 |
| T9 | The writer files a failure by kind: an `eep-return` failure must be signed by its receiver (the counterparty) with `eep-claimed`; every other failure must be signed by its giver (the counterparty) with `reservation-lost`. Today any reason from the giver was accepted. | the writer | part 1 |
| T10 | Track end of an `eep-return` = latest track end of the receiver's other given commitments (or agreed + 30 days) + 7 days. Used by `apply_tick`, the tick check and `track_ends`. Other kinds unchanged. | both parties; Hub progress card | part 1 |
| T11 | `agreement.cancel` refused with `eep-return-to-counterparty` when the counterparty receives an `eep-return` and gives only `eep-return` commitments | the writer's Hub | part 1 |
| T12 | New local `obligation` methods: `claim`, `claim-confirm`, `claim-release`, `held-check` (part 1), `resolve-return` (part 2). The wire table (`WIRE_REACHABLE`) does not change. | `transaction` only | part 1, part 2 |
| T13 | `obligation.drive` frees an unconfirmed claim whose quote expiry + 30 days has passed | the issuer | part 1 |
| T14 | `obligation.receive` of a version above 1 needs the held prior version and the chain rule; otherwise `eep-terms-mismatch` | the holder | part 2 |
| T15 | `transaction.sync` and `drive` run a resolve pass after the issue pass; it signs v+1, sends an `eep` card, moves the commitment, writes `eep-resolved:<agreement>:<commitment>` | both parties; conversation | part 2 |
| T16 | The `eep` filing arm accepts versions with cause `returned` or `reinstated` for an `eep-return` commitment (also after `ended-unconfirmed`) | both parties | part 2 |
| T17 | New ledger row kind `eep-return` (`eep-resolved:` ids) in the `transaction` backup | backup import | part 2 |
| T18 | `EepListItem` gains `cause` (the latest version's cause kind); `EepListItem.record_id` and `EepVersionView.record_id` return the envelope's `rec_…` record id instead of the row key | Hub wallet; quote form | part 2 |
| T19 | Hub: "EEP back" line in the quote form, the change suggestion, the quote card line, new refusal and conflict sentences, the wallet cause line | end user | part 2 |
| T20 | Demo story 80 gets new steps | demo | part 2 |

Not changed: the `eep-issue` path, the issue pass and its ledger rows; the
wire table of `obligation`; the scheduling extension's hooks and seats; every
`reservation-lost` path; `agreement.close` (it already skips EEP kinds,
[close_ops.rs:191](../../../../crates/roym_transaction/src/app/close_ops.rs#L191));
the event log mapping of EEP kinds
([gather.rs:131](../../../../crates/roym_transaction/src/app/eventlog_ops/gather.rs#L131)).

## 5. Decisions this plan makes

### D-E4a-1. The claim goes through the deal core's hold machinery

The obligations doc says the writer's decision and recovery "are unchanged,
with 'reservation' read as 'reservation or claim'" (OB doc:514). The code has
one place for that: the `Reservations` trait and its helpers in
[hooks.rs](../../../../crates/roym_transaction/src/app/hooks.rs):
`reserve_each` (212), `confirm_each` (236), `release_each` (254),
`release_own` (268), `release_after_quote_expiry` (332), `release_ended`
(391), `release_ended_of_row` (447). Their callers are:

- writer's decision: [decide.rs:38](../../../../crates/roym_transaction/src/app/decide.rs#L38),
  `reserve_author_holds` (decide.rs:428), `confirm_each` (decide.rs:132,
  584);
- recovery: [recover.rs:32](../../../../crates/roym_transaction/src/app/decide/recover.rs#L32)
  (`release_own`), recover.rs:181 (`confirm_each`);
- counterparty accept: `reserve_counterparty_slots`
  ([agreement_ops.rs:275](../../../../crates/roym_transaction/src/app/agreement_ops.rs#L275));
- counterparty confirm: [sync/confirm.rs:35](../../../../crates/roym_transaction/src/app/sync/confirm.rs#L35);
- releases on end: [progress_ops.rs:139](../../../../crates/roym_transaction/src/app/progress_ops.rs#L139),
  progress_ops.rs:348 and 350, `sync/receipts.rs:362`,
  `agreement_ops.rs:506`;
- backup re-reserve: [backup/reservations.rs:75](../../../../crates/roym_transaction/src/app/backup/reservations.rs#L75).

E4a makes the hold rule depend on the kind:

```rust
/// The party whose node takes, confirms and releases the hold of `c`:
/// the giver for an extension with a reserve hook, the receiver (the
/// issuer) for an `eep-return`, and nobody for every other commitment.
pub(crate) fn hold_owner(c: &Commitment) -> Option<DealRole>

pub(crate) fn reserved_by(terms, role) -> impl Iterator<Item = &Commitment> {
    terms.commitments.iter().filter(move |c| hold_owner(c) == Some(role))
}
```

`needs_reservation` stays for the extension case and gets one new caller less
(`sync/failure.rs` uses `hold_owner`, D-E4a-6).

`ExtensionHooks` keeps its name and becomes the one hold client: its
`reserve`, `confirm` and `release` call `claim::reserve` / `confirm` /
`release` (new file `hooks/claim.rs`) when `c.kind == EepReturn`, and the
extension hooks otherwise. Its doc comment says so. Every caller and every
test that uses `ExtensionHooks` keeps working with no change in behaviour for
seats.

For a claim or `claim-confirm` refusal, `obligation` puts the refusal code in
`error.message` with no `data.code` (`Response::invalid_params(code)`), unlike
the scheduling extension which puts it in `error.data.code`. So
`hooks/claim.rs` reads the code from `error.message` when `error.code == -32602`
(as `can_issue` does at `eep_issue.rs:456`) and checks it with
`is_reason_code`, instead of calling `hooks::refusal_reason`. `FakeObligation`
and the parity suite use that same shape.

### D-E4a-2. `HoldDeal` and `ReleaseWhy` (Q5 (a))

```rust
/// What a hold call needs to know about the deal.
pub(crate) struct HoldDeal<'a> {
    pub(crate) agreement: &'a str,
    pub(crate) terms: &'a DealTerms,
    pub(crate) quote_author_did: &'a str,
    pub(crate) counterparty_did: &'a str,
}
impl<'a> HoldDeal<'a> { pub(crate) fn of(row: &'a AgreementRow) -> Self }
```

`ReleaseWhy` (`DealEnded`, `CommitmentCancelled`, kebab-case on the wire) is
defined once in `roym_core::method::obligation` and used directly by
`hooks::Reservations::release` and `ClaimReleaseInput`, so `hooks` does not
convert between two copies.

- `Reservations::reserve(&self, host, deal: &HoldDeal<'_>, c)`, and the same
  for `confirm`. `release(&self, host, deal, c, why)`.
- The helpers take `&HoldDeal` where they took `agreement: &str`. Every caller
  has the row, or the terms and the DIDs, at hand
  (`reserve_counterparty_slots` gets the row it is called from).
- `why`: `release_each` and `release_own` pass `DealEnded` (the deal did not
  form, or ended, or the quote expired). `release_ended` passes `DealEnded`
  when the agreement is `not-formed` or `cancelled`, and
  `CommitmentCancelled` when only the commitment ended `failed` or
  `cancelled`. `ExtensionHooks` ignores `why` for a seat.
- `ReservationKey`, `ReserveInput` and the scheduling wire do not change.

### D-E4a-3. The claim in `obligation`

New file `crates/roym_obligation/src/app/claim.rs`, with `claim/tests.rs`.

**Inputs** (new types in
[method/obligation.rs](../../../../crates/roym_core/src/method/obligation.rs)):

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReleaseWhy { DealEnded, CommitmentCancelled }

pub struct ClaimInput {
    pub agreement: String,          // rec_…
    pub commitment_id: String,
    pub eep_id: String,
    pub version: u32,
    pub eep_record: String,         // the version's record id
    pub face_value_minor: i64,
    pub currency: String,           // terms.currency
    pub holder_did: String,         // the commitment's giver
    pub quote_expires_at_secs: u64,
}
pub struct ClaimOutput { pub round: u32 }
pub struct ClaimReleaseInput { pub agreement: String, pub commitment_id: String, pub why: ReleaseWhy }
pub struct HeldCheckInput {
    pub eep_id: String,
    pub version: u32,
    pub eep_record: String,
    pub issuer_did: String,         // the commitment's receiver
}
pub struct HeldCheckOutput { pub held: bool }   // always true; a miss is a refusal
```

`claim-confirm` takes `ClaimInput` too, because it may take a new round.

**Rows**, all in `eeps` (OB doc:850), each created with `store::create_rows`
([store.rs](../../../../crates/roym_obligation/src/app/store.rs)) and never
overwritten or deleted:

| Row | Payload |
| --- | --- |
| `claim:<eep_id>:<version>:<round>` | `ClaimRow { agreement, commitment_id, quote_expires_at_secs, created_at_secs }` |
| `free:<eep_id>:<version>:<round>` | `FreeRow { why: deal-ended \| commitment-cancelled \| lapsed, at_secs }` |
| `confirmed:<eep_id>:<version>:<round>` | `ConfirmedRow { at_secs }` |
| `key:<agreement>:<commitment_id>:<generation>` | `KeyRow { eep_id, version, round }` |

`lapsed` is the drive's safety net. Key functions go beside the others in
`store.rs`.

**Reads.** `newest_round(eep_id, version)` and `newest_key(agreement,
commitment)` probe ids from 1 upward with `store::get_row` until one is
missing (point 2.2-3). A round "holds" when its `claim:` row exists and its
`free:` row does not.

**`claim`** (OB doc:508). Checks, in this order, each a `refused(code)`
([app.rs](../../../../crates/roym_obligation/src/app.rs)):

1. `eep-unknown`: no `ver:<eep_id>:1` on this node.
2. Repeat check: if the newest key of `(agreement, commitment)` names a round
   that holds, answer it (OB doc:508, 597). A held claim therefore still
   answers success when repeated after the EEP's expiry.
3. For a new round, check in order: `version-superseded` (a
   `ver:<eep_id>:<version+1>` exists), `eep-closed` (the version's status is
   `closed`), `not-holder` (its `holder_did` is not `input.holder_did`),
   `eep-terms-mismatch` (its record id is not `eep_record`, or its face value
   or currency differs), `eep-expired` (now ≥ its `expires_at_secs`, OB-11).
4. Then take the round: if the newest round of the version holds, answer
   `eep-claimed`. Else create `claim:<…>:<r+1>` and `key:<…>:<g+1>` in one
   `create_rows`. A clash means another claim won: read again once, and answer
   the repeat or `eep-claimed`.

**`claim-confirm`.** If the newest key's round holds: create `confirmed:` if
missing, answer success. If it was freed, run `claim` (a new round) and then
confirm it. A refusal of that `claim` is the refusal (OB-39). No key at all
(the node lost the claim, for example by a restore): also run `claim`.

**`claim-release`.** If the newest key's round holds and no
`ver:<eep_id>:<version+1>` exists, create `free:` with `why`. Otherwise answer
success and change nothing (idempotent, OB doc:888). A release never frees a
round that another key names.

**Safety net in `drive`.** `obligation.drive` scans `claim:` rows whose round
holds, has no `confirmed:` row, and whose `quote_expires_at_secs + 30 days ≤
now`, and creates `free:` with `lapsed`. At most `MAX_DELETED`-style bound
(new `MAX_LAPSED = 100` per run), with `again: true` past it, like the other
passes of [drive.rs:33](../../../../crates/roym_obligation/src/app/drive.rs#L33).
The 30 days is one constant, `eep::CLAIM_HOLD_AFTER_QUOTE_EXPIRY_SECS`, in
`roym_core`, also used by D-E4a-4.

**`held-check`** (OB-46), in
[receive.rs](../../../../crates/roym_obligation/src/app/receive.rs) beside
`receive`: the latest `held:<eep_id>:*` row is `version`, its envelope's
record id is `eep_record`, its status is `live`, and now < its expiry;
otherwise `refused("eep-not-held")`. Also check its `issuer_did` equals
`input.issuer_did`; otherwise `refused("eep-terms-mismatch")`.

All five methods are local-only rows in the `service_methods!` table
([api.rs](../../../../crates/roym_obligation/src/api.rs)); `WIRE_REACHABLE`
does not change.

### D-E4a-4. The counterparty issuer and `expired` (OB-62)

[hooks.rs:332](../../../../crates/roym_transaction/src/app/hooks.rs#L332)
`release_after_quote_expiry` releases every counterparty hold once the quote
expired with no countersigned half, and writes `released:<agreement>`. E4a
splits it into two independent parts so the seat marker's early return never
skips a claim in a mixed agreement that holds both a seat and an `eep-return`:

- seats (`c.kind != CommitmentKind::EepReturn`): as today, guarded by and
  writing `released:<agreement>`;
- `eep-return` claims: only when now ≥ `quote_expires_at_secs +
  CLAIM_HOLD_AFTER_QUOTE_EXPIRY_SECS`, each released through `release_marked`
  with the per-commitment marker `released:<agreement>:<commitment>`
  (`released_commitment_id`, hooks.rs:372) and `ReleaseWhy::DealEnded`.

When a late countersigned half arrives after an expiry+30-day release and
`sync/confirm.rs` (`confirm_one`) confirms a new claim round, `confirm_one`
deletes `released:<agreement>:<commitment>` (`delete_row`) before writing
`confirmed:<agreement>:<commitment>`, so a later `release_ended` never skips
releasing that new round.

The caller,
[progress_ops.rs:348](../../../../crates/roym_transaction/src/app/progress_ops.rs#L348),
already runs it on every sync after the expiry while no countersigned half is
held, so no new trigger is needed. A `not-formed` snapshot from the writer
releases at once through `release_ended` (no change).

### D-E4a-5. The holder's gate, and the gate order

New `require_eep_gates(host, terms, role, quote_author_did, counterparty_did)`
in `eep_issue.rs`, replacing `require_can_issue` at both call sites
([quote_ops.rs:190](../../../../crates/roym_transaction/src/app/quote_ops.rs#L190),
[agreement_ops.rs:193](../../../../crates/roym_transaction/src/app/agreement_ops.rs#L193)):
it runs `can_issue` when `role` gives an `eep-issue` (as today), then
`held-check` (passing the commitment's receiver DID as `issuer_did`) for each
`eep-return` that `role` gives. A refusal keeps its code
as the message of a `-32602` answer, as `can_issue` does
([eep_issue.rs:444](../../../../crates/roym_transaction/src/app/eep_issue.rs#L444)).
It stays boxed (`Box::pin`), as E3b found it needed.

In `accept_at`, the call moves above `reserve_counterparty_slots` (point
2.2-2). `eep_issue.rs` is 526 lines; if the gate pushes it near the limit,
move the gates into a new `eep_gates.rs`.

### D-E4a-6. The failure of a claim

- **Sign.** `make_failure`
  ([sync/confirm.rs:138](../../../../crates/roym_transaction/src/app/sync/confirm.rs#L138))
  picks the reason from the kind: `EepClaimed` for an `eep-return`,
  `ReservationLost` otherwise. `confirm_or_retake` (line 119) needs no
  change: `claim-confirm` never answers `reservation-unknown`, because it
  takes a new round itself.
- **Core.** `FailureReason::EepClaimed` (`"eep-claimed"`) in
  [commitment_failure.rs:36](../../../../crates/roym_core/src/commitment_failure.rs#L36);
  its doc comment says who signs each.
- **File and backup import.** Define one shared helper `failure_rule(c:
  &Commitment) -> Option<(DealRole, FailureReason)>` (in `hooks.rs` or
  `roym_core`) returning the allowed signer role (`hold_owner(c)`) and the
  expected `FailureReason` (`EepClaimed` for an `eep-return`,
  `ReservationLost` otherwise). `check_against_agreement`
  ([sync/failure.rs:30](../../../../crates/roym_transaction/src/app/sync/failure.rs#L30),
  replacing lines 52 to 57) checks that `failure_rule(commitment)` gives
  `(Counterparty, expected_reason)`, the signer is the counterparty, and
  `p.reason == expected_reason`. `backup/failure.rs` calls the same helper
  (D-E4a-11). The refusal texts stay short and say which rule failed.
- The writer's own claim never needs a failure: a refused confirm in the
  decision ends the deal `not-formed`, as for a seat (AG doc:536).

### D-E4a-7. The validator

[deal.rs:414](../../../../crates/roym_core/src/deal.rs#L414): the `Return`
arm returns `Ok(())` after `check_return_terms`. The doc comment above
`validate_eep_commitment` (line 395) loses "A return has a table but no path
from a quote yet". `DealError::CommitmentKindNotSupported` stays for
`eep-transfer`.

### D-E4a-8. Track end

In [transition.rs](../../../../crates/roym_core/src/deal/transition.rs), beside
`track_end` (line 78):

```rust
pub const RESOLUTION_WINDOW_SECS: u64 = 7 * 24 * 60 * 60;
pub const ISSUER_TICK_GRACE_SECS: u64 = 7 * 24 * 60 * 60;

/// The track end of one commitment of `terms`. An `eep-return` waits for
/// the issuer's other commitments to end, and then for the issuer to
/// resolve.
pub fn commitment_track_end(terms: &DealTerms, c: &Commitment, agreed_at_secs: u64) -> u64
```

For an `eep-return`: the latest `track_end` of the commitments whose giver is
`c`'s receiver and whose kind is not `eep-return`, or `agreed_at_secs +
TRACK_WINDOW_SECS` when there are none, plus `RESOLUTION_WINDOW_SECS`. For
every other kind: `track_end(c.window, agreed_at_secs)`. The three callers
(point 2.2-4) use it. `ISSUER_TICK_GRACE_SECS` is used by D-E4a-10.

### D-E4a-9. The cancel rule (OB-41)

In [progress_ops.rs:225](../../../../crates/roym_transaction/src/app/progress_ops.rs#L225)
`cancel_at`, after the writer check and before `transition_at`:

```rust
/// True when the counterparty, as issuer, would close a returned EEP at
/// the first snapshot: it receives an `eep-return` and gives nothing else
/// that could still be open.
fn counterparty_closes_at_once(terms: &DealTerms) -> bool
```

True when some commitment has `kind == EepReturn` and `giver ==
QuoteAuthor`, and every commitment whose giver is `Counterparty` is an
`eep-return`. Then refuse with `eep-return-to-counterparty`. This is a pure
function in `roym_core::deal` (so the Hub's error text and the test table use
the same rule), with a table test of the three cases of OB-41.

### D-E4a-10. Resolving a return (part 2)

**Core rule.** New `crates/roym_core/src/eep/resolve.rs` (with
`resolve/tests.rs`):

```rust
pub enum Resolution { NotYet, NotReached, Close, Reinstate }

/// The issuer's result for one `eep-return`, from the states of G.
/// `own_half_signed` answers whether the issuer signed a giver's half for a
/// commitment; it is used only when `last_resort` is true, where a
/// commitment that is not final counts as `ended-unconfirmed`.
pub fn resolve(
    terms: &DealTerms,
    issuer: DealRole,
    progress: &[CommitmentProgress],
    last_resort: bool,
    own_half_signed: impl Fn(&str) -> bool,
) -> Resolution
```

It is the function at OB doc:531 to 545, in its order: any failed or
cancelled → `NotReached`; any not final (and not `last_resort`) → `NotYet`;
any `ended-unconfirmed` "not claimed" → `Reinstate`; else `Close` (G empty is
`Close`). "Not claimed": `fulfilment` or `currency` with `claimed:
Some(false)` (or, in the last resort, no own giver's half), and `eep-issue`
always.

**`obligation.resolve-return`** (new `crates/roym_obligation/src/app/resolve.rs`):
input `{ agreement, commitment_id, outcome: close | reinstate, found_card:
Option<String> }`, output `{ envelope }`.

1. The newest key of (agreement, commitment) names a round that holds **and
   is confirmed**; else `claim-not-held`.
2. If `ver:<eep_id>:<v+1>` exists: answer it when its cause names this
   agreement and commitment with the asked outcome; else
   `version-superseded` (point 2.2-9).
3. If `found_card` verifies as this node's own v+1 with that cause, store it
   (`issue::store_under_fence`,
   [issue.rs:122](../../../../crates/roym_obligation/src/app/issue.rs#L122))
   and answer it (OB-22).
4. Else sign v+1 with a new `records::sign_next_version(prior, status,
   cause, expires_at_secs)` beside `sign_eep_version`
   ([records.rs:62](../../../../crates/roym_obligation/src/app/records.rs#L62)).
   Both outcomes use `expires_at_secs = max(prior.expires_at_secs, now + 30
   days)` from one helper: `RecordDraft::validate` refuses an expiry in the
   past and `check_payload` requires the envelope expiry to equal
   `expires_at_secs`. A closed version is final, so its expiry has no other
   meaning; `check_chain_step` does not compare expiries and
   `verify_with_revocations` allows expired records. Close = `closed`, cause
   `returned`; reinstate = `live`, cause `reinstated` (OB doc:555). Check it
   with `eep::check_chain_step`
   ([eep.rs:525](../../../../crates/roym_core/src/eep.rs#L525)) and store it
   under the fence. No `out:` row: it goes as a card.

**The pass in `transaction`.** New `crates/roym_transaction/src/app/eep_return.rs`,
the same shape as the issue pass
([eep_issue.rs:139](../../../../crates/roym_transaction/src/app/eep_issue.rs#L139)),
run right after it in
[sync.rs:166](../../../../crates/roym_transaction/src/app/sync.rs#L166) and
boxed. For each `agreed` agreement of the conversation, its targets are the
`eep-return` commitments this node **receives** (it is the issuer), and the
ones it **gives while it is the writer** (the holder-writer takes the
issuer's card). For each target with no `eep-resolved:<agreement>:<commitment>`
ledger row:

- Commitment `closed` or `reinstated`: write the ledger row `closed` or
  `reinstated` and stop.
- Commitment `cancelled` or `failed`: write the ledger row `ended` and stop
  (the claim is released by `release_ended`).
- Commitment `ended-unconfirmed` (OB doc:413, 915):
  - **Issuer:** if the node still holds a confirmed claim (and no v+1 exists
    yet), still run `resolve` (with `last_resort` as below) and sign/send the
    v+1 `eep` card (the commitment keeps `ended-unconfirmed`; the version ends
    the EEP on both nodes). Write `eep-resolved: ended` only after v+1 is
    obtained and sent, or when `resolve-return` answers `claim-not-held`.
  - **Holder-writer:** if the issuer's card of v+1 is in the conversation,
    call `receive`, check it, and write `ended` (if `receive` faults, stop
    without writing the row so the next pass retries; the commitment stays
    `ended-unconfirmed`). If no card is present yet, stop without blocking the
    filing arm.
- **Issuer (when `promised`):** require the hold confirmed (the writer: the
  decision is `agreed`; the counterparty: the `confirmed:` ledger row of
  [ledger.rs](../../../../crates/roym_transaction/src/app/ledger.rs)). Run
  `resolve`, with `last_resort` true when this node is the counterparty and
  now ≥ `commitment_track_end + ISSUER_TICK_GRACE_SECS`.
  `own_half_signed` reads this node's own giver halves (the `payments` and
  `fulfilments` rows the close flow writes). `NotYet`: stop. `NotReached`:
  stop (the release is `release_ended`'s job). `Close`/`Reinstate`: find its
  own card of v+1 (below), call `resolve-return`, send the `eep` card, and,
  when it is the writer, apply `eep-version` with the matching
  `EepOutcome`.
- **Holder-writer (when `promised`):** take the issuer's card of v+1 from the
  conversation, `receive` it, check it, and apply `eep-version`.
- Write the ledger row last (`closed`, `reinstated`, or `ended` when the
  commitment was already `ended-unconfirmed`).

`find_card_envelope` and `card_is_for`
([eep_issue.rs:366, 391](../../../../crates/roym_transaction/src/app/eep_issue.rs#L366))
take a small matcher (`eep_id`, `version`, `issuer_did`, `cause kind`,
agreement, commitment) so both passes share them. `eep_issue.rs` moves its
shared card helpers into `eep_cards.rs` if it grows past about 600 lines.

**Check of a return version.** New `eep::check_return_version(verified,
&ReturnFacts)` beside `check_issued_version`
([eep.rs:366](../../../../crates/roym_core/src/eep.rs#L366)): `prior` is the
commitment's `eep_record`, `version` is its version + 1, `eep_id` matches,
`issuer_did` is the receiver, `holder_did` is the giver, the cause names this
agreement and commitment, and status and cause agree (`closed`+`returned` →
`EepOutcome::Closed`, `live`+`reinstated` → `EepOutcome::Reinstated`). It must
not require `expires_at_secs` to equal the prior version's expiry. It
answers the outcome. `return_facts_for(row, commitment)` sits beside
`issue_facts_for` ([eep_issue.rs:483](../../../../crates/roym_transaction/src/app/eep_issue.rs#L483)).

**The filing arm** ([sync/eep.rs:53](../../../../crates/roym_transaction/src/app/sync/eep.rs#L53)):
`issued_cause` becomes `deal_cause(payload) -> Option<(kind, agreement,
commitment)>` for `issued`, `returned` and `reinstated`. For the two new
causes the commitment must be an `eep-return`, the signer its receiver, and
the facts come from `return_facts_for`. Because the holder of an `eep-return`
is the commitment's giver while the holder of an `eep-issue` is the other
party, replace or parameterize `owner_is_holder` ([eep_issue.rs:509](../../../../crates/roym_transaction/src/app/eep_issue.rs#L509))
by cause/kind so an issuer filing its own `returned`/`reinstated` card never
calls `receive`. The holder calls `receive`; the writer applies `eep-version`
with the checked outcome (which is a no-op when the commitment is already
final, keeping the version as evidence). `write_outcome`
([eep_issue.rs:230](../../../../crates/roym_transaction/src/app/eep_issue.rs#L230))
takes the `LedgerKind` and row id (`eep-sent:` vs `eep-resolved:`). Every
deferral uses `receipts::defer_or_refuse` (as E3b's R30 fix).

**Receive above version 1** (point 2.2-5): `obligation.receive` reuses the
chain part of `accept_delivery`
([receive.rs:164](../../../../crates/roym_obligation/src/app/receive.rs#L164))
for `version > 1`: the prior held row must exist and match `prior`, and
`check_chain_step` must pass (answering `EepError::ChainBroken` →
`eep-terms-mismatch`). Then `store_held_and_ack` as today (the holder
acknowledges a closing version too: it is the holder's evidence that it saw
it).

**Ledger row.** `LedgerKind::EepReturn`, id
`eep-resolved:<agreement>:<commitment>`, state `closed | reinstated | ended
| refused`. `refused`: the version does not verify, or `receive` refused it
(as E3b's `refused`).

### D-E4a-11. Backup

- **`transaction`.** A new arm for `eep-resolved:` in `validate_ledger_entry`
  ([backup/sections.rs:493](../../../../crates/roym_transaction/src/app/backup/sections.rs#L493)):
  the agreement is held, the commitment is an `eep-return`, the state is one
  of the four. `sections.rs` is 782 lines, so E4a moves
  `validate_eep_issue_entry` (line 577) and the new arm into a new
  `backup/eep.rs`, and `sections.rs` shrinks. Also update
  `validate_failure_entry` ([backup/failure.rs:129 to 135](../../../../crates/roym_transaction/src/app/backup/failure.rs#L129))
  to call the shared `failure_rule` helper (D-E4a-6) so an `eep-claimed`
  failure signed by the `eep-return` commitment's receiver imports cleanly and
  a wrong signer or wrong reason is refused. The `eep` cards of v+1 are in
  `eep_history`, which the import already checks
  (`backup/cards.rs`, E3b R16).
- **`obligation`.** The claim rows are in the `eeps` section: no change
  (point 2.2-10).
- **Re-reserve after import** ([backup/reservations.rs:75](../../../../crates/roym_transaction/src/app/backup/reservations.rs#L75)):
  through D-E4a-1 it now also re-claims an open `eep-return` this node
  receives. `claim` is idempotent while the round holds, and takes a new
  round when `obligation`'s bundle is older. A version that was resolved
  since answers `version-superseded`, which is listed in `failed`, as a lost
  seat is today.

### D-E4a-12. The Hub (part 2)

- **Views (`eep.list` and `eep.get`).** In
  [views.rs](../../../../crates/roym_obligation/src/app/views.rs), set
  `record_id` on `EepListItem` and `EepVersionView` to the envelope's
  `rec_…` record id (`Envelope::record_id()`), instead of the data-layer row
  key (`ver:…` or `held:…`), so the quote form gets the `eep_record` that
  `held-check` and `claim` check.
- **Quote form** ([quote_form/rows.ts](../../../../crates/roym_web/ui/src/quote_form/rows.ts),
  [screens/quote_terms.ts](../../../../crates/roym_web/ui/src/screens/quote_terms.ts)):
  kind option `eep-return` ("EEP back") beside `eep`, shown only when the
  form's EEP list for the chosen giver is not empty (Q2). The form loads
  `eep.list` once when it opens (one call, the wallet's). A select lists each
  EEP as face value and expiry. The row's value is the face value, read-only.
  `quote_terms.ts` builds `{ resource_kind: "eep", kind: "eep-return", eep:
  { eep_id, version, eep_record: item.record_id, face_value_minor } }`. The
  change suggestion of Q3 lives in
  [form.ts](../../../../crates/roym_web/ui/src/quote_form/form.ts)
  beside `addEepRow` (line 392).
- **Quote card** ([cards/templates/quote.ts:247](../../../../crates/roym_web/ui/src/cards/templates/quote.ts#L247)):
  an `eep-return` line says "gives back an EEP of ₹200 (version 1)".
- **Agreement panel and close list**
  ([deals/agreement_panel.ts:103](../../../../crates/roym_web/ui/src/deals/agreement_panel.ts#L103),
  [deals/close_list.ts:40](../../../../crates/roym_web/ui/src/deals/close_list.ts#L40)):
  add `issued`, `closed` and `reinstated` to the final-state lists in both
  files, and skip commitments of kind `eep-issue` and `eep-return` in
  `closeList` and in `agreement_panel.ts`'s action buttons (EEP commitments
  settle through `obligation`, never `fulfilment.sign` or `agreement.close`).
- **Errors** ([dom.ts:35](../../../../crates/roym_web/ui/src/dom.ts#L35)
  `EEP_REFUSALS`): `eep-not-held`, `eep-return-to-counterparty`. For
  `reserve-failed` (returned by `agreement.accept` with the claim code in
  `err.data.reason`,
  [agreement_ops.rs:292](../../../../crates/roym_transaction/src/app/agreement_ops.rs#L292)),
  `rpcErrorText` reads `err.data?.reason` when `err.code === -32602` and
  `err.message === "reserve-failed"` and looks it up in `EEP_REFUSALS`
  (reusing the same message ids as `CONFLICT_SENTENCES` below for the claim
  codes). **Commitment failure card**
  ([cards/templates/commitment_failure.ts:21](../../../../crates/roym_web/ui/src/cards/templates/commitment_failure.ts#L21)
  `REASON_SENTENCES`): add `eep-claimed` (`commitment-failure-eep-claimed`).
  **Not-formed reasons**
  ([agreement_progress.ts](../../../../crates/roym_web/ui/src/cards/templates/agreement_progress.ts)
  `CONFLICT_SENTENCES`): `eep-claimed`, `eep-expired`, `eep-closed`,
  `version-superseded`, `eep-terms-mismatch`, `not-holder`, `eep-unknown`.
  Only codes a test or a screen uses get a key (R26).
- **Wallet** ([screens/wallet.ts](../../../../crates/roym_web/ui/src/screens/wallet.ts)):
  `closed` already has a word (line 47). Add a cause line from the new
  `cause` field: `reinstated` → "given back to you" (holder) / "given back"
  (issuer); `returned` → "returned in a deal". The `eep` card already has the
  cause words ([eep.ts:32](../../../../crates/roym_web/ui/src/cards/templates/eep.ts#L32)).
- Hindi strings for every new key; the Hindi screens test.

### D-E4a-13. Demo story 80 (part 2)

[80-roym-eeps.spec.ts](../../../../crates/substrate/tests/e2e/demo/80-roym-eeps.spec.ts)
continues after "Bob's wallet shows the EEP he holds" (line 146):

1. Bob's screen: find Alice's offering, tap Ask, send an enquiry.
2. Alice's screen: the quote form; add an "EEP back" line and pick Bob's ₹200
   EEP; her lesson line is ₹200; send.
3. Bob's screen: the quote shows "gives back an EEP"; Bob accepts.
4. Both screens: close the deal with the existing helper `closeEverything`
   ([hub-helpers.ts:631](../../../../crates/substrate/tests/e2e/hub-helpers.ts#L631),
   used by story 50): Alice calls it with `'giver'` and Bob calls it with
   `'receiver'`. This works because `close_ops` skips the EEP kinds
   ([close_ops.rs:191](../../../../crates/roym_transaction/src/app/close_ops.rs#L191)),
   so the close list holds only the lesson.
5. Both conversations show the `eep` card "returned"; both wallets show the
   EEP closed.

The story shows the working path only (no claim race, no reinstatement).

## 6. Step-by-step changes

Each step builds, and its tests pass, before the next starts. Run
`mise run build:roym` before any parity run.

### Part 1 (the claim)

**S1. `roym_core` and track-end callers: failure reason, validator, track end, cancel rule.**
`FailureReason::EepClaimed`; the validator accepts `eep-return`
(D-E4a-7); `commitment_track_end` and the two constants (D-E4a-8), used by
`apply_tick` in `roym_core` and by both `transaction` callers
(`progress_ops::tick_agreement_at` and `AgreementView::from`'s `track_ends`);
`counterparty_closes_at_once` (D-E4a-9);
`eep::CLAIM_HOLD_AFTER_QUOTE_EXPIRY_SECS`; `ReleaseWhy` and the new method
types (D-E4a-2, D-E4a-3). Tests: T1 to T4.

**S2. `obligation`: claim rounds and `held-check`.** `claim.rs`, the rows,
the repeat-then-new checks, confirm, release; `held-check` (including
`issuer_did`); the api rows; update `method_contract` (`contract.rs`,
`table.len()` 17 → 21, add the four new unrouted methods) and `router.rs`
(`obligation_local_methods_are_not_routable_and_person_methods_are`); the
drive's safety net. Tests: T5 to T10.

**S3. `transaction`: `HoldDeal`, `ReleaseWhy`, `hold_owner`.** The
mechanical trait change (D-E4a-2, using `roym_core`'s `ReleaseWhy`) with no
behaviour change; then `hold_owner`/`reserved_by` and the EEP branch in
`hooks/claim.rs` (D-E4a-1, reading refusals from `error.message`). Every
existing hook test passes unchanged in meaning. Tests: T11.

**S4. `transaction`: gates and their order.** `require_eep_gates`; the move
in `accept_at`; the `quote.set` call (D-E4a-5). Tests: T12, T13.

**S5. `transaction`: confirm, failure, expiry release, cancel.** D-E4a-4
(including deleting `released:` on confirm), D-E4a-6 (including the shared
`failure_rule` helper), D-E4a-9. Tests: T14 to T18.

**S6. Part 1 checkpoint.** Deviations (section 2.3) written as they
happen; OB-20 (service part), OB-39, OB-41 (service), OB-46, OB-52, OB-62 and
OB-11 (claim part) get their Test cells. Run `cargo nextest run -p
syneroym-roym-core -p syneroym-roym-obligation -p syneroym-roym-transaction`
and `-p syneroym-roym-web --test method_contract`, clippy with `-D warnings`,
and `mise run build:roym` plus the parity suite. Push the part 1 commits and
say so in `status.md` before starting S7, so a reviewer can review part 1
first. No full `mise run verify` here: it runs once at the end (S12).

### Part 2 (resolving a return)

**S7. `roym_core`: `resolve` and `check_return_version`.** D-E4a-10, core
part. Tests: T19 (the OB-21 table), T20.

**S8. `obligation`: `resolve-return`, receive above version 1, and `views.rs` `record_id`.**
D-E4a-10 (`resolve-return`, `receive` above version 1); D-E4a-12 (`views.rs`
`record_id` = `Envelope::record_id()` for `eep.list` and `eep.get`); update
`method_contract` (`contract.rs`, `table.len()` 21 → 22, add
`obligation.resolve-return`), `router.rs`, and the parity tests that read
`eep.list` (`dual_build_parity/obligation.rs:66`). Run `-p syneroym-roym-web
--test method_contract`. Tests: T21 to T23.

**S9. `transaction`: the resolve pass, the filing arm, the ledger row, the
backup arm.** D-E4a-10, D-E4a-11 (including `backup/failure.rs`). Tests: T24
to T29.

**S10. Two-node and parity.** `roym_eep_return_e2e.rs` and
`dual_build_parity/eep_return.rs`. Tests: T30 to T34.

**S11. Hub.** D-E4a-12. Tests: T35 to T38.

**S12. Demo, docs, close.** D-E4a-13; the remaining Test cells (OB-11
resolve part, OB-20 two-node, OB-21, OB-22, OB-24, OB-40, OB-41 race, OB-45,
VX-17, VX-20); the E4a Tasks box in the obligations doc; confirm
`80-roym-eeps.spec.ts` is listed in the obligations doc's `demo:` list; the
living docs (section 9); sizes; run `cargo xtask check-duplication`,
`check-lint-suppressions` and `check-file-lengths` and lower any baseline in
`xtask/` if a gate reports an improvement; `mise run verify`; `mise run demo`.

## 7. Tests and checks

### 7.1 Tests

| Id | What | File | Rows |
| --- | --- | --- | --- |
| T1 | `eep-return` passes the validator; `eep-transfer` still refused | `crates/roym_core/src/deal/tests.rs` (or its EEP test file) | AG-2 kinds |
| T2 | `commitment_track_end`: an `eep-return` after a windowed fulfilment, after none, two returns in a set-off | `crates/roym_core/src/deal/transition/tests/track_end.rs` (new) | OB-40 |
| T3 | `apply_tick` leaves an `eep-return` `promised` before its own track end | `crates/roym_core/src/progress/tests.rs` | OB-21 |
| T4 | `counterparty_closes_at_once`: one-way set-off, two-way set-off, a non-empty G, issuer is the writer | `crates/roym_core/src/deal/tests.rs` | OB-41 |
| T5 | new `claim` refusals in order: unknown, superseded, closed, not-holder, terms-mismatch, expired, claimed | `crates/roym_obligation/src/app/claim/tests.rs` (new) | OB-11, OB-20 |
| T6 | repeat claim answers the same round (also after the EEP expired); freed round repeated after expiry → `eep-expired`; release then claim takes round 2; another agreement took it → `eep-claimed` | same | OB-11, OB-20 |
| T7 | `claim-confirm` on a freed round takes a new round or answers `eep-claimed` | same | OB-39 |
| T8 | `claim-release` never frees another key's round, nor after v+1 | same | OB-52 |
| T9 | drive frees an unconfirmed claim only after quote expiry + 30 days; never a confirmed one | `crates/roym_obligation/src/app/drive/tests.rs` | OB-62 |
| T10 | `held-check`: held live, older version, closed, expired, other record, other issuer (`eep-terms-mismatch`) | `crates/roym_obligation/src/app/receive/tests.rs` | OB-46 |
| T11 | the writer-issuer's decision claims, confirms and countersigns; a second agreement for the same version ends `not-formed` with `eep-claimed`; `-32602` with code in `error.message` (no `data.code`) maps to `Refused`, not a fault | `crates/roym_transaction/src/app/tests/eep/claim.rs` (new) with the E3b `FakeObligation` grown | OB-20 |
| T12 | a refused confirm of another hold ends `not-formed` and releases the confirmed claim with `deal-ended`; the version can be claimed again | same | OB-52 |
| T13 | `agreement.accept` by a holder of no live version → `eep-not-held`, nothing reserved; `quote.set` the same | same | OB-46 |
| T14 | the counterparty issuer's accept claims; `reserve-failed` with `eep-claimed` when taken | same | OB-20 |
| T15 | the counterparty's late countersign after the quote expiry: confirm holds; with a second claim in between: one failure `eep-claimed` is signed and sent | `crates/roym_transaction/src/app/tests/eep/claim.rs` | OB-39, OB-62 |
| T16 | `release_after_quote_expiry`: seats at the expiry, the claim only after + 30 days (including an agreement with both a seat and an `eep-return` claim); late confirm after expiry+30d release deletes `released:` so a later cancel releases the new round; `not-formed` releases at once | same | OB-62 |
| T17 | the writer files an `eep-return` failure only from its receiver with `eep-claimed`; refuses a giver-signed one and a wrong reason; a seat failure with `eep-claimed` is refused | `crates/roym_transaction/src/app/tests/commitment_failure_writer.rs` | OB-39, AG-16 |
| T18 | `agreement.cancel`: the three cases of OB-41 | `crates/roym_transaction/src/app/tests/cancel.rs` | OB-41 |
| T19 | `resolve` over every combination of states of up to three issuer-given commitments (fulfilment, currency, eep-issue), with and without `last_resort` | `crates/roym_core/src/eep/resolve/tests.rs` (new) | OB-21 |
| T20 | `check_return_version`: close, reinstate, wrong prior, wrong issuer, wrong cause, status/cause mismatch | `crates/roym_core/src/eep/tests.rs` or a new `eep/tests/return_version.rs` | OB-21 |
| T21 | `resolve-return`: needs a confirmed round; signs once; repeat answers the stored version; the other cause → `version-superseded`; close and reinstate after original expiry (and at the 60s signer offset) both use `max(original, now + 30 days)` and verify; `views::list` / `views::get` return `rec_…` `record_id` (`views/tests.rs` and `dual_build_parity/obligation.rs`) | `crates/roym_obligation/src/app/resolve/tests.rs` (new), `views/tests.rs` | OB-11, OB-21 |
| T22 | `resolve-return` with a found card stores it and signs nothing | same | OB-22 |
| T23 | `receive` of v+1 needs the held prior; v+1 with no held prior or a broken chain answers `eep-terms-mismatch` and stores nothing | `crates/roym_obligation/src/app/receive/tests.rs` | OB-43 |
| T24 | the pass closes after the fulfilment is final (and after the EEP expired, with a controllable clock); reinstates when it ended unconfirmed and unclaimed; still resolves and writes `eep-resolved: ended` only after v+1 when the `eep-return` is already `ended-unconfirmed` (both counterparty-issuer and writer-issuer); sends one card; moves the commitment; writes the ledger row last | `crates/roym_transaction/src/app/tests/eep/resolve.rs` (new) | OB-11, OB-21 |
| T25 | the issuer counterparty resolves by its own tick at track end + 7 days when the writer stops | same | OB-40 |
| T26 | after a restore, the pass takes its own card and signs nothing | same | OB-22 |
| T27 | the filing arm: a closing card from the receiver moves the writer's commitment (and still calls `receive` when the commitment is already `ended-unconfirmed`); when the owner is the issuer and the card is its own, it does not call `receive`; a card signed by the giver is refused; an unknown agreement is deferred and then refused | `crates/roym_transaction/src/app/tests/eep/filing.rs` | OB-21 |
| T28 | partial redemption: the change EEP is issued and the return closed | `crates/roym_transaction/src/app/tests/eep/resolve.rs` | OB-45 |
| T29 | backup: an `eep-resolved:` row imports and a bad one is refused; an `eep-claimed` `failure:` row signed by the receiver imports, while a giver-signed or wrong-reason (`reservation-lost`) row is refused | `crates/roym_transaction/src/app/tests/eep/resolve.rs` (as E3b tests `eep-sent:` in `tests/eep/filing.rs`) | — |
| T30 | two nodes: redeem, close the fulfilment, the EEP is closed on both | `crates/substrate/tests/roym_eep_return_e2e.rs` (new) | OB-21, VX-17 |
| T31 | two nodes: one-way and two-way set-off close at formation | same | OB-24, VX-20 |
| T32 | two nodes: two agreements race for one version; one forms | same | OB-20 |
| T33 | two nodes: one-way set-off and a cancel race; the cancel is refused | same | OB-41 |
| T34 | parity: claim, resolve and the filing arm in both builds | `crates/roym_web/tests/dual_build_parity/eep_return.rs` (new) | — |
| T35 | quote form: the "EEP back" option shows only with a list; builds the right commitment both ways (using `rec_…` `record_id`) | `crates/roym_web/ui/src/quote_form/quote_form.test.ts` | OB-24 |
| T36 | the change suggestion appears when goods are less than the face value, and adds an `eep-issue` row | same | OB-45 |
| T37 | wallet cause line; quote card line; refusal, `reserve-failed` `data.reason` and not-formed sentences; `commitment-failure-eep-claimed`; `close_list` and `agreement_panel` final EEP states and skipped EEP kinds | the wallet, quote, close_list, agreement_panel and dom tests | — |
| T38 | Hindi screens and catalog tests | `i18n/hindi-screens.test.ts`, `catalog.test.ts` | — |

### 7.2 Checks

- `mise run verify` (all gates, no `--skip`), in the background, at the end
  of the PR (S12).
- `cargo dupes report` filtered to the changed files; reuse the issue pass
  helpers rather than copy them.
- `cargo xtask check-duplication`, `cargo xtask check-lint-suppressions` and
  `cargo xtask check-file-lengths`; lower any baseline in `xtask/` if a gate
  reports an improvement.
- `mise run build:roym` before any parity run.
- Component sizes (section 7.4) recorded in status.md, before and after.
- `mise run demo` for story 80 (part 2).

### 7.3 How E4a avoids the kinds of findings in earlier reviews

| Earlier finding | What E4a does |
| --- | --- |
| A deep future overflowed the stack on Linux in parity (E3 R15) | the resolve pass is boxed like the issue pass; `require_eep_gates` stays boxed; run parity on the default stack |
| An export shape lacked a new section (E3 R25) | no new section; if `transaction_export` shape changes, update `crates/roym_web/tests/method_shapes/` in the same commit |
| An i18n key was unused (E3 R26) | add a key only with its screen or test (D-E4a-12) |
| A card was deferred with no time limit (E3 R30) | every new deferral uses `receipts::defer_or_refuse` |
| A backup row kind could not be imported (E3 R16) | the `eep-resolved:` arm and its test (T29) |
| A `receive` fault failed the whole sync (E3 R27) | a fault in the pass or the arm stores the card and leaves the next pass to retry |
| A card signer was not checked (E3 R19) | the arm checks the signer is the receiver (T27) |
| Ledger row written before the work (E3 P5) | the `eep-resolved:` row is written last |
| A stale commitment state was used (E3 P18) | the pass reads the commitment state first |
| A list of callers was incomplete (E1 P6) | section D-E4a-1 lists every caller of the hold helpers |
| Living docs list drift (E3 R31) | section 9 |
| Signer clock in the harness (E3 P1) | reuse the harness's 240-second signer offset for claim/expiry tests |

### 7.4 Size

**Components.** The base is the E3b "after" column in status.md:
`transaction` 3,121,095 bytes, `obligation` 902,276. Both gain record code
(the claim rows, v+1 signing and checks), so the limit is +15% for each
(task.md section 1). Every other component: +40 KB. Expected:
`transaction` about +60 to +90 KB (the pass, the arm, the hold branch),
`obligation` about +40 to +60 KB. Hub main chunk +5 KB gzip and Hindi +1 KB
for the PR; the quote form is in the main chunk. One PR carries both parts,
so the component numbers are measured once, at the end.

**Files near the limit** (lines on this base):

| File | Lines | Plan |
| --- | --- | --- |
| `crates/roym_transaction/src/app/backup.rs` | 792 | do not touch |
| `crates/roym_transaction/src/app/backup/sections.rs` | 782 | move the EEP arms out (D-E4a-11) |
| `crates/roym_transaction/src/app/payment_ops.rs` | 740 | do not touch |
| `crates/roym_transaction/src/app/decide.rs` | 736 | only the `HoldDeal` call sites |
| `crates/roym_transaction/src/app/quote_ops.rs` | 666 | one call changes |
| `crates/roym_transaction/src/app/sync.rs` | 664 | one line for the pass |
| `crates/roym_core/src/eep.rs` | 610 | `check_return_version` (~40 lines) |
| `crates/roym_transaction/src/app/eep_issue.rs` | 526 | gates and matcher; split to `eep_cards.rs` past ~600 |
| `crates/roym_transaction/src/app/tests/eep.rs` | 616 | new tests go in `tests/eep/claim.rs` and `tests/eep/resolve.rs` |
| `crates/roym_core/src/deal/transition/tests.rs` | 688 | new tests in `transition/tests/track_end.rs` |
| `crates/roym_transaction/src/app/hooks.rs` | 465 | the EEP branch goes in `hooks/claim.rs` |

No file in `xtask/oversized-test-files.txt` is touched, except maybe
`dual_build_parity/helpers.rs` (1,145, capped); new parity code goes in
`eep_return.rs`.

## 8. Deferred backlog

Rows to add to [deferred-backlog.md](../../deferred-backlog.md):

- The issuer's wallet word `claimed` (Q4 (b)) — target E4c.
- A "Redeem" button on a held EEP in the wallet (Q2 (b)) — target E4b, with
  the demand.
- The log entry for a `ver:<id>:<v+1>` with another cause (point 2.2-9) —
  target E4c.
- Import checks of `obligation` claim rows (point 2.2-10) — target TBD.
- A filed but not yet received version can lose to the tick (point 2.2-11) —
  accepted by the obligations doc; target TBD, only if seen.
- A holder that restored from an old backup and lacks version v gets a v+1
  card that `receive` refuses (`eep-terms-mismatch`), leaving its wallet
  showing v as live until catch-up — target E4b.
- A re-claim after a restore past the EEP's expiry is refused (`eep-expired`),
  while the claim row comes back with the `obligation` bundle — target TBD.
- The issuer-writer does not check at `quote.set` that the counterparty holds
  the version it quotes for; the deal fails at the decision with
  `eep-claimed` or `not-holder` — target TBD.
- `receive` of v+1 compares only the `held:<eep_id>:<version>` key, so a
  different v+1 for the same version (a fork) is answered as a repeat — target
  E4b (with forks).

## 9. Living docs and the change docs at close-out

- **Obligations doc:** E4a Tasks box (OB doc:1375); Test cells of the OB rows
  in section 3.1; Deviations E4a block; fix OB doc:1101 to the narrow rule.
- **Value exchange doc:** Test cells of VX-17 and VX-20.
- **Agreements doc:** the Deviations rows of section 2.3.
- **`system-architecture.md`:** `obligation`'s local methods (claim,
  claim-confirm, claim-release, held-check, resolve-return) and
  `transaction`'s resolve pass; "a hold is a reservation or a claim".
- **`traceability-matrix.md`:** the OB and VX rows E4a meets.
- **AGENTS.md architecture paragraph:** the `eep-return` sentence (claim at
  signing, resolve after G, the cancel rule).
- **developer-guide.md:** only if it names `Reservations` or the hook flow
  (check; it did not on this base).

## 10. Exit criteria

1. Every criterion of section 3.1 has a test that passes, and its Test cell
   names the file.
2. `mise run verify` passes with all gates, no `--skip`, at the end of the
   PR.
3. Story 80 runs in `mise run demo` to the closed EEP (part 2).
4. Component sizes are recorded and inside their limits.
5. The Deviations of section 2.3 are written; the change docs stay `draft`
   (E5 closes them).
6. The backlog rows of section 8 exist.
7. status.md has the E4a row up to date.

## 11. What E4a does not do

- No demand, split, holdings request or catch-up (E4b).
- No limits, stated total, event log or statement part (E4c).
- No `eep-transfer` (M08H).
- No signed "not received" half (option C of VX-17, M08G).
- No reputation reading of `eep-claimed` failures (M08G); the close-out
  passes "a failure is attributed to its signer" (OB doc:524) to that doc.
- No wallet "Redeem" button and no `claimed` word (Q2, Q4).
- No change to the scheduling extension or its hooks.
