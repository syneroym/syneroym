# M08E slice E4b — Requests over the wire: implementation plan

*Reader: the developer (or AI) who carries out slice E4b, the tool that reviews
this plan, and the project owner, who answers the questions in section 2.1. You
do not have the planning conversation. This plan is meant to stand alone.*

**Status: plan written 2026-12-12. Plan review rounds 1 and 2 closed (21 items
fixed, [slice-e4b-review.md](slice-e4b-review.md)). The owner answered section 2.1 on
2026-12-12 by accepting the reviewer's view of each question: Q1 (a), two PRs;
Q2 (a), with the fixes of P11; Q3 (a) for part 1, and in E4b2 a reserved router
"retry later" code that the call fence does not store and `disposition_of`
reads as `Retry` (P1); Q4 (a), per slice; Q5 (a); Q6 (a), recorded in task.md
section 6; Q7 (a); Q8 (a).**

**Base.** Every link was checked on `feat/m08e-e4b-wire-requests` at
`ca4bfbf0`, which is `main` after the merge of E4a
([PR #431](https://github.com/syneroym/syneroym/pull/431)). Links are relative
to this folder. "OB doc:N" means line N of
[the obligations change doc](../../changes/roym-obligations/change.md), and
"VX doc:N" line N of
[the value exchange change doc](../../changes/roym-value-exchange/change.md),
both on this base.

**Dependencies.** [task.md](task.md), section 4: E4b needs E4a. E4a is
"Merged" in [status.md](status.md) (`ca4bfbf0`, PR #431).

**Change docs.** The prompt named two: roym-obligations and
roym-value-exchange. task.md names the same two for E4b. No other change doc
is involved. The service mailbox change doc gets no new row from E4b; with Q3
(a) and Q7 (a) answered, the obligations doc records the router changes in its
Deviations, as E2b did.

**Size and PRs.** task.md sizes E4b as L, and it is the largest slice of
M08E. Under Q1 (a), E4b is split into two PRs: E4b1 (part 1, steps S1 to S11)
and E4b2 (part 2, steps S12 to S17), in that order:

- **Part 1 — the demand** (steps S1 to S11). The four new record types, the
  refusal path a sender can read, the deposit proof check for records, the
  demand from end to end (send, the issuer's checks, coded and person
  declines, the quote that answers a demand, the list price check, the "no
  answer" levels), countersigns in EEP verification, the Hub demand screens,
  the three-node tests and demo story 80.
- **Part 2 — split, holdings, catch-up and forks** (steps S12 to S17).

**Extra points.** The prompt's field for extra points of this slice was
"none".

## 0. Read first, and the rules

- `AGENTS.md`, all of it. The rules this slice touches most:
  - Function length (100 lines) and match arms (about 10 lines).
  - File size (800 lines). See section 7.4 for the files near the limit.
  - Module layout: `<name>.rs` beside `<name>/`, never `mod.rs`.
  - Imports: types by `use`, functions through their parent module. This was
    the most common code-review finding in M08E (E1 R4, R14; E2a R8; E3 R10a,
    R24d, R29). Grep your added lines for `::` chains before each commit.
  - Comments explain why, never which plan, slice or review finding. Run
    `python3 .github/scripts/check-planning-refs.py` before each push.
  - Reuse the test harness: `SubstrateTestContext`, `common/roym.rs` and
    `common/mailbox_world.rs` for substrate tests; the shared `TestHost` for
    service tests; the E3b `FakeObligation` for `transaction` tests.
  - "Writing for readers" and the section "How this is shown to an end user".
- [session-strategy.md](../../session-strategy.md).
- [task.md](task.md): section 1 (the size rules), the E4b bullet of section
  3, section 5 (VX-15, VX-24 and OB-49 are finished later in part) and
  section 7 (backlog rows).
- The obligations change doc:
  - Redemption and the demand (OB doc:433 to 486), List price is a maximum
    (OB doc:487 to 493).
  - Split (OB doc:575 to 592), Expiry (OB doc:594 to 600).
  - The send path (OB doc:607 to 617), Which demand the receipt covers and its
    check (OB doc:648 to 695), No answer (OB doc:697 to 713), An issuer or
    holder with no mailbox (OB doc:715 to 738).
  - Countersigns for every record (OB doc:797 to 811), Restore from an old
    backup and Forks (OB doc:813 to 844).
  - Rows that grow (OB doc:853 to 874), Write order rows Split, Decline and
    Demand (OB doc:891 to 894), the demand states (OB doc:924 to 952).
  - Records (OB doc:954 to 1035), Methods (OB doc:1037 to 1103).
  - The Deviations blocks of E2a, E3a, E3b and E4a (OB doc:1482 to 1568).
- [slice-e4a-implementation-plan.md](slice-e4a-implementation-plan.md):
  this plan copies its layout.
- Every review in this folder. Section 7.3 lists what this plan takes from
  them.

### Terms used in this plan

- **EEP** (earnest effort promise): a signed promise by its **issuer** to
  accept it against what the issuer offers. It names a **holder**, a face
  value and an expiry. Each change is a new signed **version**. See
  [docs/TERMINOLOGY.md](../../../TERMINOLOGY.md).
- **Obligation address**: the service id of a participant's `obligation`
  service. Other nodes call this address. Every EEP version repeats its
  issuer's address in `issuer_address`.
- **Demand**: the holder's signed request to redeem an EEP against one of the
  issuer's offerings. It travels to the issuer's obligation address, also
  when the two never talked.
- **Decline**: the issuer's signed answer "not now". A **coded decline** is
  signed by the node alone and carries a code (for example `eep-expired`). A
  **person's decline** has no code and an optional reason.
- **Wire call**: a call from another node to one of the five methods in
  `obligation`'s `WIRE_REACHABLE` table.
- **Error only**: a wire call that the issuer refuses with an error in the
  direct answer, with no signed record and no stored row (OB-42).
- **Deposit proof**: what the sender's router keeps when a call waits in the
  receiver's mailbox. It lets anyone rebuild the sealed bytes and check that
  the mailbox stored this exact call at a given time (E2a).
- **Stored time**: the time the receiver's mailbox stored a call. The
  receiver reads it with `invocation.delivery()` (E2b).
- **Known restore**: a restore from a backup that the node itself recorded in
  a `restore:<n>` row, with the backup's time (E3a).
- **Catch-up**: the issuer accepts a newer version that a holder shows, after
  a known restore.
- **Fork**: two different versions with the same `(eep_id, version)`, both
  signed by the issuer.

## 1. What E4b does, in one paragraph

A holder can now ask the issuer to redeem an EEP over the wire, with no
conversation. The holder's Hub picks one of the issuer's offerings, and
`obligation` signs an `eep-demand` and queues it to the issuer's obligation
address, "deposit first" and "retry until" its `answer_by_secs` (7 days). The
issuer's `obligation.demand` checks the call in a fixed order: cheap shape
and lookup checks first (an error only), then the coded checks (a signed
decline). A demand that passes is stored, and the issuer's Hub lists it. The
person answers with a quote (an ordinary deal whose `answers` names the
demand) or a decline. The holder's node compares the quote with the listed
price it kept, and shows "above the listed price" without blocking. When
nobody answers before `answer_by_secs`, the holder's Hub shows the evidence
level it holds, from "received, not answered" down to "could not reach the
issuer". A wire refusal now reaches the sender as a refusal, not as
`delivered`. Anyone can check a deposit proof for an EEP record through one
new host function, and a checked proof counts as a countersign after a key
compromise. Part 2 adds the split, the holdings request, catch-up after a
known restore, and fork detection.

## How this is shown to an end user

- Bob holds a ₹300 promise (an EEP) from Alice. He opens one of Alice's
  offerings in the Shop. The page shows a new button: "Redeem with Alice's
  promise".
- Bob picks the promise, may add a short note, and taps "Send". His wallet
  now shows the request as "sent", then "delivered".
- Alice opens her wallet. A list "Requests to answer" shows Bob's request,
  with the offering and the date by which she should answer.
- Alice taps "Answer with a quote". A conversation with Bob opens, with a
  quote already filled: the lesson at its listed price, and Bob's promise
  back. She sends it. If she cannot help now, she taps "Decline" and may write
  why.
- Bob sees the quote in the new conversation. If the price is above the
  listed price, his Hub says so before he accepts. From here it is a normal
  deal.
- If Alice never answers in 7 days, Bob's wallet shows "no answer", with how
  sure that is (for example "received, not answered").

Part 2 adds: "Ask to split" on a held promise (a ₹300 promise becomes ₹100
and ₹200), and "Ask for my promises again" after Bob lost his data.

How a developer can see it work:

- `cargo nextest run -p syneroym-substrate --test roym_eep_demand_e2e`: two
  nodes send a demand, decline it, and answer it with a quote; an issuer with
  no mailbox gets a demand after a long time offline.
- `cargo nextest run -p syneroym-substrate --test roym_eep_demand_mailbox_e2e`:
  three nodes. The issuer is offline, the demand waits in its mailbox, and a
  fourth identity checks the deposit proof.
- `mise run demo` runs story 80 to the step where Alice answers Bob's demand
  with a quote.

## 2. Points for the owner

### 2.1 Questions

**Q1. One PR or two?**

E4b holds two groups of features that do not need each other: the demand
(with the platform pieces it needs) and the requests that change a version
(split, holdings, catch-up, forks). Each group touches `obligation`, the Hub
and the tests. Part 1 alone also touches the router, the WIT, both builds of
the host, `signed_record`, `roym_core` and `transaction`.

- (a) Two PRs: E4b1 (part 1, steps S1 to S11) and E4b2 (part 2, steps S12 to
  S17). Each gets its own row in status.md, its own size table and its own
  review. After E4b1, `obligation.split` and `obligation.holdings` still
  answer `not-built`.
- (b) One PR, with a pushed checkpoint after part 1, as E4a did.

**Recommendation: (a).** Part 1 alone is larger than E4a. The cut is clean:
part 2 reads only rows that part 1 or E3a store (versions, acknowledgements,
`restore:` rows), and it reuses part 1's decline path. Two reviews of a
coherent half each find more than one review of the whole.

**Owner answer: (a), 2026-12-12.** Two PRs: E4b1 (part 1, steps S1 to S11) and E4b2 (part 2, steps S12 to S17).

**Q2. Where does a deposit proof get checked?**

Steps 2, 3, 4 and 7 of the check exist in `mailbox_format`
([proof.rs:97](../../../../crates/mailbox_format/src/proof.rs#L97)). Step 1
needs the receiver's signed service record (`SignedEndpointInfo`) verified,
which is `syneroym-core` code over pkarr
([types.rs:169](../../../../crates/core/src/dht_registry/types.rs#L169)).
Step 3 re-seals with `hpke`. No Roym guest links either crate
(`check_roym_deps`, [xtask main.rs:186](../../../../xtask/src/main.rs#L186)),
and no WIT function verifies a service record (backlog row "No guest can
verify or read a service record",
[deferred-backlog.md:351](../../deferred-backlog.md)). OB-6 asks that "a
fourth identity's verifier" accept the proof, so the check must run inside a
Roym service.

- (a) One new host function, `syneroym:signing/deposit-proofs.check`. The host
  verifies the receiver record's signature (no network), takes its mailbox,
  key and signing time (pkarr microseconds divided by 1,000,000), and runs
  `DepositProof::check` with the node's revocation reader. It answers the
  checked facts and the JSON request inside the call. `obligation` then runs
  the record parts (the binding, the method and R's place in the request, R
  itself, the 24-hour rule) in pure `roym_core` code.
- (b) Link `mailbox_format` and a record verifier into `obligation`, and run
  the whole check in the guest. `hpke`, `x25519`, AES-GCM and HKDF enter the
  component, and pkarr's packet code has to be split out of `syneroym-core`
  first.
- (c) Check proofs only in native unit tests, with no route in a service. OB-6
  three-node, OB-49 and OB-55 stay unmet.

**Recommendation: (a).** It adds no crypto to any component, one host
function in the package that already holds `revocations`, and it closes the
backlog row's "verify" half. (b) costs about the whole size budget of
`obligation` (Q4) and a crate split. The cost of (a) is one more WIT
function in both builds of the host and in `TestHost`, the same shape of work
E1 and E2b did.

**Owner answer: (a), 2026-12-12.** Use the host function in `crates/sandbox_wasm` (with `syneroym-mailbox-format`) and pre-read up to two anchors into an in-memory `RevocationSource` (P11).

**Q3. How does a refused wire call reach its sender?**

`dual_build::handle_invoke` encodes every answer, an error too, as
`Ok(String)` ([dual_build.rs:13](../../../../crates/roym_core/src/dual_build.rs#L13)).
The router reads only the outer answer
([dispatch.rs:93](../../../../crates/router/src/route_handler/dispatch.rs#L93)),
so a refused call is `delivered` to the sender's outbox, and the mailbox
signs a `delivered` receipt for it
([message.rs:226](../../../../crates/router/src/mailbox_pull/message.rs#L226)).
For a demand this is wrong evidence: the holder would show "received, not
answered" against an issuer that did answer, with an error (backlog row,
[deferred-backlog.md:355](../../deferred-backlog.md)).

- (a) `obligation`'s guest and native `invoke` use a new
  `dual_build::handle_wire_invoke(host, request, wire_table, f)`. For a method
  in the wire table, an error answer becomes the `Err` arm, so the router
  sees a callee error: the direct path ends the call
  `rejected { call_failed, unsigned }`
  ([outbox_forwarding.rs:272](../../../../crates/router/src/proxy/outbox_forwarding.rs#L272)),
  and the mailbox path acks an unsigned `rejected(call_failed)`
  ([message.rs:238](../../../../crates/router/src/mailbox_pull/message.rs#L238)).
  The holder's demand then reads `call-failed`: "the issuer's service answered
  with an error", which the obligations doc already counts as not the
  issuer's fault. A `rate-limited` answer also ends this way, with no retry.
  A demand in `call-failed` or `undeliverable` is not "open", so the person
  can send a new one. Every other service keeps `handle_invoke`.
- (b) As (a), plus a reserved RPC code for "try again later", which
  `disposition_of`
  ([proxy_outbox.rs:116](../../../../crates/router/src/proxy_outbox.rs#L116))
  reads as `Retry`. `rate-limited` uses it, so a holder whose slot is shared
  with a flooder retries.
- (c) Leave it. A refused demand reads `delivered`.

**Recommendation: (a).** An honest holder's node paces its own sends below
the receiver's slot limit (`SEND_LIMIT` 30 an hour,
[limits.rs:22](../../../../crates/roym_obligation/src/app/limits.rs#L22)), so
`rate-limited` reaches an honest holder only under a flood, and a person can
send the demand again. (b) adds a router code and a rule for one rare case.
It can come later with no format change.

**Owner answer: (a), 2026-12-12.** Use (a) for part 1. In E4b2, add one reserved router RPC code (`CALL_RETRY_LATER_RPC_CODE`) that `CallDedupGuard::settle` releases (does not record) and `disposition_of` reads as `Retry`, mapped from `retry-later` and `rate-limited` (P1).

**Q4. How is the size limit for `obligation` read?**

task.md, section 1 says: "Each slice ... reports the size of every Roym
component ... before and after ... A component with new record code may grow
by at most 15%." The E4a code review read its own +15% budget as a cumulative
cap for the rest of M08E, and wrote that "E4b has under 5 KB left"
([slice-e4a-review.md:314](slice-e4a-review.md)).

- (a) Per slice, as task.md says: the base is E4a's "after" (1,032,714
  bytes), so E4b1 may add 154,907 bytes, and E4b2 15% of E4b1's "after".
- (b) A total since E3b's "after" (902,276 bytes, the base E4a already used):
  E4b has 135,341 − 130,438 = 4,903 bytes left, which no plan for E4b can
  meet.

**Recommendation: (a).** It is what task.md says, E4a already used a per-slice
base (`902,276` to `1,032,714`), and the growth of each slice is still
checked. Under (a) and Q2 (a), the expected growth is about +70 to +110 KB for
part 1 and +50 to +80 KB for part 2 (section 7.4).

**Owner answer: (a), 2026-12-12.** Per slice, with no extra ceiling.

**Q5. Where does a holder start a demand?**

The demand needs one of the issuer's offering envelopes (OB doc:992). The EEP
version names only the issuer's obligation address, not its shop. The wallet
keeps no shop address (backlog row "A Redeem button on a held EEP",
[deferred-backlog.md:359](../../deferred-backlog.md)).

- (a) The offering page shows "Redeem with <issuer>'s promise" when this node
  holds a live EEP whose issuer is the offering's owner (the envelope's
  issuer). The holder finds the offering as any buyer does: Directory, a
  shared link, or the Shop tab. The wallet's held row shows a short hint: "To
  redeem, open one of <issuer>'s offerings". The backlog row closes.
- (b) As (a), plus a "Redeem" button in the wallet that opens a list of the
  issuer's offerings. It needs the issuer's shop address, which no record the
  holder keeps carries. A field in the EEP version would change the record
  format.
- (c) The wallet asks the holder to paste an offering link.

**Recommendation: (a).** It reuses the offering page, which already holds the
verified envelope, the owner and the variant choice. It adds no record field.

**Owner answer: (a), 2026-12-12.** Start a demand from the offering page.

**Q6. The demo step.**

task.md says story 80 grows with "Bob sends a demand while Alice is offline;
Alice answers with a quote". The demo nodes have no mailbox role
([node-boot.ts:265](../../../../crates/substrate/tests/e2e/node-boot.ts#L265)
renders no `mailbox` role), and the demo harness cannot stop and start one
node.

- (a) Both nodes stay online. Bob sends the demand from Alice's offering page;
  Alice answers it from "Requests to answer" with a quote; Bob sees the quote.
  The offline path is proven by the substrate tests (OB-17, OB-68), not the
  demo.
- (b) Add a mailbox role to one demo node and a stop/start helper to the demo
  harness, and show the offline path in story 80.

**Recommendation: (a).** The demo shows working paths to a viewer. A viewer
cannot see "offline" in a browser story, and (b) adds harness work that no
test needs. task.md's line changes; the E4b Deviations record it.

**Owner answer: (a), 2026-12-12.** Both nodes stay online in demo story 80 (recorded in [task.md](task.md) section 6).

**Q7. The probe that learns nothing about the receiver's mailbox.**

A tracked call that the first probe delivers directly records
`receiver_mailbox = unknown`, so the holder never learns that its issuer has
no mailbox while both nodes are online (backlog row,
[deferred-backlog.md:356](../../deferred-backlog.md); E3b Deviations,
OB doc:1552). OB-69 asks for the no-mailbox warning on the demand screen too.

- (a) In E4b1: the probe records the mailbox fact of the record it resolved
  (`mailbox(did)` or `no-mailbox`) when it delivers, and `unknown` only when
  it resolved no record. The warning then shows after the first
  acknowledgement, and in demo story 80.
- (b) Leave it. The warning shows only after a status read that resolved the
  record (an offline issuer).

**Recommendation: (a).** It is a small router change with its own router
test, and without it the warning that OB-69 asks for almost never shows
between two online phones. The owner moved it to E4b on 2026-12-11.

**Owner answer: (a), 2026-12-12.** Record the resolved mailbox fact on delivery in the probe.

**Q8. The issuer's new obligation address after a restore.**

A restore onto a new installation gives the issuer's services new addresses,
so every older version names the old `issuer_address` (backlog row,
[deferred-backlog.md:354](../../deferred-backlog.md)). Catch-up and the
holdings request need the holder to reach the issuer.

- (a) Keep the row at TBD. E4b's catch-up covers a restore on the same
  installation (`obligation.import` of an older bundle), where the address
  stays the same. The E4b Deviations say so.
- (b) After a known restore, the issuer re-sends the latest version of each
  live EEP to its holder. That needs a new version (the address is signed in
  the version), so each live EEP gets a version with a new cause.

**Recommendation: (a).** (b) adds a cause to the record format and a signed
version per EEP for a case no M08E test can set up (the harness restores into
the same installation). A stable address per person is the better fix, and it
belongs with the identity work.

**Owner answer: (a), 2026-12-12.** Keep the backlog row at TBD; E4b catch-up covers same-installation restores.

### 2.2 Points found while reading

1. **The counter cleanup assumes hour buckets.** `delete_old_counters` deletes
   every row whose bucket is older than `now / 3600`
   ([limits.rs:130](../../../../crates/roym_obligation/src/app/limits.rs#L130)).
   The cap of 5 coded declines per (EEP, version) per day (OB-59) needs a day
   bucket. A day counter written with an hour bucket would be deleted after
   one hour, and the cap would allow 5 an hour. D-E4b-10 gives each counter a
   kind.
2. **The drive sends only from `held`.** `read_held` and `send_outbox` read
   `out:` rows from `held` only
   ([drive.rs:57](../../../../crates/roym_obligation/src/app/drive.rs#L57)).
   Declines and split answers are issuer-side and must be written in the same
   `create` as their fence rows in `eeps` (OB doc:891, 892). D-E4b-9 adds an
   `outbox` index collection, with the same order and cleanup rules as E4a's
   `open_claims`.
3. **`check_ack` cannot acknowledge a decline.** It reads `issuer_did` from
   the acknowledged record's payload
   ([eep.rs:651](../../../../crates/roym_core/src/eep.rs#L651)), but
   `EepDeclinePayload` has no `issuer_did` (OB doc:999). A decline's issuer is
   its envelope issuer. D-E4b-1 changes `check_ack` to take the issuer from
   the envelope for both record types.
4. **`quote.set` needs a stored enquiry.** `QuoteSetInput` has only
   `enquiry_record_id`
   ([quote_ops.rs:45](../../../../crates/roym_transaction/src/app/quote_ops.rs#L45)),
   and `set_at` loads it first (`load_verified_enquiry`, line 173). The filing
   of a quote card refuses anything but `Enquiry`
   ([cards.rs:128](../../../../crates/roym_transaction/src/app/sync/cards.rs#L128)).
   `QuotePayload::validate` refuses `Want`
   ([transaction.rs:325](../../../../crates/roym_core/src/transaction.rs#L325)).
   D-E4b-6 lists all six places that match on `Answers`.
5. **`acknowledge` ignores `versions`.** The input has them
   ([method/obligation.rs:283](../../../../crates/roym_core/src/method/obligation.rs#L283)),
   and an unknown version is junk today
   ([wire.rs:65](../../../../crates/roym_obligation/src/app/wire.rs#L65)).
   Part 2's catch-up reads them.
6. **`receive` answers a repeat by key only.** A second, different v+1 with
   the same `(eep_id, version)` is answered as a repeat
   ([receive.rs:86](../../../../crates/roym_obligation/src/app/receive.rs#L86);
   backlog row, [deferred-backlog.md:366](../../deferred-backlog.md)). Part
   2's fork check compares the record id.
7. **The Roym substrate harness deploys no mailbox.** `RoymNode` deploys with
   empty `mailbox_keys` and `mailbox_child_tokens`
   ([roym.rs:483](../../../../crates/substrate/tests/common/roym.rs#L483)).
   No test runs a Roym service behind a mailbox. `common/mailbox_world.rs`
   builds a mailbox node for the dual-build fixture. S10 extends `RoymNode`
   with an option to give `obligation` a mailbox on another node.
8. **`DepositProof` has no `binding` field.** The caller verifies the receiver
   record and passes the binding
   ([proof.rs:18](../../../../crates/mailbox_format/src/proof.rs#L18); E2a
   Deviations, OB doc:1485). The evidence check of D-E4b-8 takes the binding
   as a separate input.
9. **The `Countersign` fields are private, with one constructor**,
   `from_verified`
   ([revocation.rs:263](../../../../crates/signed_record/src/revocation.rs#L263)).
   A deposit proof is not a record, so it needs a second constructor in
   `signed_record` (D-E4b-8).
10. **The demand's `conversation_address` is the holder's own.** `obligation`
    does not call `profile`. The Hub passes the address with `demand.send`, as
    the listing editor fills it
    ([load.ts:236](../../../../crates/roym_web/ui/src/listings/load.ts#L236)).
    A wrong value only hurts the holder: the issuer's quote cannot reach it,
    or can go to someone else if the holder names another address, which is
    the holder's own choice.
11. **`obligation` method count.** `contract.rs` asserts 22 methods and lists
    the unrouted ones
    ([contract.rs:71](../../../../crates/roym_web/tests/method_contract/contract.rs#L71)).
    Each step that adds a method updates both and the router test (E4a P4).
12. **`obligation` has no method-shape fixtures** (backlog row,
    [deferred-backlog.md:357](../../deferred-backlog.md)). E4b1 adds the Hub
    reads it changes (`eep.list`, `demand.list`, `demand.get`) to
    `crates/roym_web/tests/method_shapes/`, and the row moves to "Recently
    resolved".
13. **AGENTS.md names `not-built`.** The architecture paragraph says
    "`demand`, `split` and `holdings` answer `not-built` until they are
    built". E4b1 changes it for `demand`, E4b2 removes it.

### 2.3 Deviations the implementer writes

Write each in the change doc that owns the design it changes, under its
Deviations section, with the date. All E4b rows go to the **obligations
doc**, in a block "Different from the design (E4b)":

- The answer to Q2: the deposit proof check runs in a host function
  (`syneroym:signing/deposit-proofs`), and the record parts run in
  `roym_core::eep::evidence`.
- The answer to Q3: an error answer of a wire method reaches the sender as a
  callee error, and the demand reads `call-failed`. The holder sees only "the
  issuer's service answered with an error", never the issuer's refusal code
  (`eep-unknown`, `decline-cap`, `rate-limited`). A demand in `call-failed`
  or `undeliverable` is not open (OB-47). In E4b2, a reserved RPC code
  (`CALL_RETRY_LATER_RPC_CODE`) lets `retry-later` and `rate-limited` bypass
  the router's call fence and retry.
- The answer to Q5 (the offering page starts a demand), Q6 (the demo) and Q7
  (the probe).
- `check_ack` takes the acknowledged record's issuer from its envelope (point
  3).
- `demand.answered` takes `quote_record_id` and the quote's issuer too
  (D-E4b-6), so `demand.get` links the quote and the holder's node checks that
  the quote comes from the demand's issuer.
- `quote.set` takes `demand: { record_id }` in place of `enquiry_record_id`
  for a quote that answers a demand (D-E4b-6), and opens the conversation at
  `demand.conversation_address` itself.
- Counters have a kind (hour or day), and the cleanup uses each kind's bucket
  (point 1).
- The issuer-side outbox has an `outbox` index collection (point 2).
- The `Countersign::from_deposit` constructor (D-E4b-8).
- New methods and their types: `demand.send`, `.get`, `.list`, `.decline`,
  `.answered`, `evidence.verify` (part 1); `split.request`,
  `holdings.request`, `eep.fork-proof` (part 2).
- Any size or timing difference found while building.

The **value exchange doc** gets no Deviation row. VX-15, VX-16, VX-18,
VX-23 and VX-24 get their Test cells. VX-15's weaker form for an issuer with
no mailbox is already a row (VX doc and OB doc:1440).

## 3. What E4b meets

### 3.1 Criteria, per change doc

**Obligations doc** (task.md, E4b). The last column says which part.

| Id | Part E4b meets | Where | Part |
| --- | --- | --- | --- |
| OB-6 | the record, binding, version and 24-hour parts; three-node: a demand to an offline issuer, then the proof verifies on a fourth identity's verifier | `deposit-proofs.check`, `eep::evidence`, `evidence.verify` | 1 Tests: `eep/evidence/tests.rs`, `app/evidence/tests.rs`, `substrate/tests/roym_eep_demand_mailbox_e2e.rs`. |
| OB-11 | a demand that reached the issuer after the expiry is declined `eep-expired`; a split of an expired EEP is refused | `obligation.demand`; `obligation.split` | 1; 2 Tests: `app/demand/tests/issuer.rs`. |
| OB-17 | a demand reaches an offline issuer through its mailbox, with no conversation | three-node | 1 Tests: `substrate/tests/roym_eep_demand_mailbox_e2e.rs`. |
| OB-18 | quote or decline; a person's decline has a reason and no code; every coded decline | `obligation.demand`, `demand.decline` | 1 Tests: `app/demand/tests/issuer.rs`, `app/tests/eep/demand.rs`, `substrate/tests/roym_eep_demand_e2e.rs`. |
| OB-19 | the list price check; never accepted on its own | `eep::requests::price_check`; `demand.answered` | 1 Tests: `eep/requests/tests.rs`, `app/tests/eep/demand.rs`, `ui/src/screens/wallet.test.ts`, `ui/src/cards/templates/templates.test.ts`. |
| OB-23 | the "no answer" levels and `answered-late` | `eep::requests::no_answer_level`; `demand.get` | 1 Tests: `eep/requests/tests.rs`, `app/demand/tests/send.rs`, `ui/src/screens/wallet.test.ts`. |
| OB-25 | split validator, one write, repeat, `not-holder` | `obligation.split` | 2 |
| OB-28 | a version signed with a key revoked `compromised` verifies with the holder's acknowledgement dated before the effective time | `records::verify_eep` with countersigns | 1 Tests: `app/receive/tests.rs`, `signed_record/src/revocation/tests.rs`. |
| OB-29 | catch-up rules after a known restore | `catch_up.rs` | 2 |
| OB-30 | fork detection and `eep.fork-proof` | `fork.rs` | 2 |
| OB-32 | any verified caller; the answer goes to `reply_to` | `obligation.demand` | 1 Tests: `app/demand/tests/issuer.rs`. |
| OB-33 | holdings request and answer | `obligation.holdings` | 2 |
| OB-42 | error only for unknown EEP and non-holder; the node-wide 100 an hour (for demands) | `obligation.demand` (part 1), `.split`, `.holdings` (part 2) | 1, 2 Tests: `app/demand/tests/issuer.rs`. |
| OB-44 | the split limits | `obligation.split` | 2 |
| OB-47 | `answer_by_secs` rule; `demand-open` | `eep::requests`; `demand.send` | 1 Tests: `eep/requests/tests.rs`, `app/demand/tests/send.rs`. |
| OB-49 | a demand, decline or acknowledgement counts after a `compromised` revocation with a countersign; else "signed with a key revoked as compromised" | `evidence.verify`, `demand.get`, the Hub | 1 Tests: `app/evidence/tests.rs`, `app/demand/tests/send.rs`. |
| OB-53 | catch-up runs before `eep-unknown` and `not-holder` | `obligation.demand`, `.split` | 2 |
| OB-54 | the stored time decides `eep-expired` and `demand-late` | `obligation.demand` | 1 Tests: `app/demand/tests/issuer.rs`. |
| OB-55 | one deposit proof check for every record type of the countersign table | `eep::evidence` | 1 Tests: `eep/evidence/tests.rs`, `app/evidence/tests.rs`. |
| OB-58 | one holdings answer per holder per hour | `obligation.holdings` | 2 |
| OB-59 | one coded decline per demand; at most 5 per (EEP, version) per day | `obligation.demand` | 1 Tests: `app/demand/tests/issuer.rs`, `app/limits/tests.rs`. |
| OB-68 | two-node: the issuer with no mailbox is offline past the attempt budget and back before `answer_by_secs`; and once not back (evidence `never_through = true`; level `CouldNotReach` proven in T5 and T19) | `roym_eep_demand_e2e.rs`, `eep/requests/tests.rs`, `demand/tests/send.rs` | 1 Tests: `substrate/tests/roym_eep_demand_e2e.rs`. |
| OB-69 | the demand-screen warning | Hub, `demand.get` | 1 Tests: `router/src/proxy/tests/tracked.rs`, `ui/src/screens/wallet.test.ts`. |
| OB-70 | the issuer drops its mailbox; the proof still verifies; the levels (substrate proves stored proof, `expired` receipt and direct delivery; T5 and T19 prove the levels) | three-node; `no_answer_level`, `demand/tests/send.rs` | 1 Tests: `substrate/tests/roym_eep_demand_mailbox_e2e.rs`. |

**Value exchange doc:**

| Id | Part E4b meets | Test | Part |
| --- | --- | --- | --- |
| VX-15 | a demand with no conversation, to an offline issuer with a mailbox (and, weaker, with none) | OB-17, OB-68 tests | 1 Tests: `substrate/tests/roym_eep_demand_mailbox_e2e.rs`. |
| VX-16 | the list price is a maximum; a decline with a reason | OB-18, OB-19 tests | 1 Tests: `substrate/tests/roym_eep_demand_e2e.rs`, `ui/src/cards/templates/templates.test.ts`. |
| VX-18 | the issuer signs every split; the parts add up | OB-25 test | 2 |
| VX-23 | catch-up after a known restore | OB-29 test | 2 |
| VX-24 | fork proof; both holders keep a claim (settling: M08H) | OB-30 test | 2 |

**Agreements doc:** no criterion. `Answers` gains `demand`, which the
obligations doc's Deviations already record (OB doc:1401).

### 3.2 Schema versions

Four record types are new, each at version 1: `eep-demand`, `eep-decline`,
`eep-split-request`, `eep-holdings-request`. `quote` stays version 1: its
`answers` is a tagged enum, and `demand` is a new tag that an E4a node refuses
to parse. Pre-release rule: no compatibility shim. `obligation`'s backup
`SCHEMA_VERSION` stays 1: the new rows are in the existing `eeps` and `held`
sections, and the new `outbox` collection is rebuilt from `eeps` on import
(D-E4b-9). `transaction`'s backup changes one field of an existing row kind
(the quote row's `price_check`, D-E4b-6), with `#[serde(default)]`.

## 4. Behaviour-change audit

Every wire or behaviour change. Everything not listed stays the same.

| # | Change | Who sees it | Part |
| --- | --- | --- | --- |
| T1 | Four record types join `RECORD_TYPES` | every node that verifies records | 1 |
| T2 | `check_ack` takes the acknowledged record's issuer from its envelope; `obligation.acknowledge` branches on `record_type` and reads `declrec:<decline record id>` -> `decline:<demand record id>` to verify and store `ackin:` for an `eep-decline` | the issuer | 1 |
| T3 | A wire method of `obligation` that answers an error answers it as a callee error (`-32603`, Q3). The sender's queued call ends `rejected { call_failed, unsigned }` (direct) or gets an unsigned `rejected(call_failed)` (mailbox), not `delivered`. In E4b1 this covers `acknowledge`, `deliver` and `demand` refusals (including `rate-limited`, which is final for that key until E4b2). | the sender's outbox and status read | 1 |
| T4 | New host function `syneroym:signing/deposit-proofs.check` in both builds and `TestHost`; `obligation`'s world imports it | `obligation` | 1 |
| T5 | `Countersign::from_deposit` in `signed_record` | `obligation` | 1 |
| T6 | `obligation.demand` is built (it answered `not-built`) | the issuer | 1 |
| T7 | New local methods: `demand.send`, `.get`, `.list`, `.decline`, `.answered`, `evidence.verify` | the Hub, `transaction` | 1 |
| T8 | `obligation.deliver` also accepts an `eep-decline` that answers a demand this node sent, and acknowledges it | the holder | 1 |
| T9 | The drive also sends issuer-side `out:` rows (through the `outbox` index) and polls demand and decline rows | both | 1 |
| T10 | Counter rows have a kind; the day counter `decline:<eep_id>:<version>` exists | the issuer | 1 |
| T11 | `Answers::Demand { record_id }` in `quote`; `IssueQuote` takes `answers: Answers`; `quote.set` takes `demand: { record_id }` and opens `demand.conversation_address`; `file_quote_card` handles `Answers::Demand` in both directions (issuer marks `quoted`; holder checks `counterparty_did`, calls `obligation.demand.answered`, and keeps `price_check`) | both | 1 |
| T12 | `records::verify_eep` passes stored acknowledgements as countersigns | both | 1 |
| T13 | The probe of a tracked call records the resolved record's mailbox fact on delivery (Q7 (a)) | every tracked call's status | 1 |
| T14 | Hub: "Redeem with <issuer>'s promise" on the offering page; the demand form; "Requests to answer" and "My requests" in the wallet; quote from a demand; decline with a reason; the price warning on the quote card; the "no answer" levels; the no-mailbox warning on the demand screen | end user | 1 |
| T15 | Demo story 80 gets the demand steps | demo | 1 |
| T16 | `obligation.split` and `obligation.holdings` are built; new local `split.request`, `holdings.request`, `eep.fork-proof`; router adds `CALL_RETRY_LATER_RPC_CODE` so `retry-later` and `rate-limited` release the call fence and retry | both | 2 |
| T17 | `obligation.acknowledge`, `.demand` and `.split` run catch-up after a known restore before the `eep-unknown` and `not-holder` checks | the issuer | 2 |
| T18 | `receive` and `deliver` compare the record id of a stored version, and record a fork | both | 2 |
| T19 | Hub: "Ask to split", "Ask for my promises again", the fork warning, the split part words | end user | 2 |

Not changed: the issue, claim and resolve paths; the deal core's holds; the
wire table (`WIRE_REACHABLE` keeps its five rows); every other Roym service's
`invoke` (they keep `handle_invoke`); `enqueue` and `queued-status`; the
mailbox and its receipts; `transaction`'s card table.

## 5. Decisions this plan makes

### D-E4b-1. The four record types

New file `crates/roym_core/src/eep/requests.rs` (module `eep::requests`),
beside `eep/resolve.rs`. `eep.rs` is 678 lines, so nothing new goes there but
the `pub mod requests;` line.

```rust
pub const EEP_DEMAND_VERSION: u32 = 1;
pub const EEP_DECLINE_VERSION: u32 = 1;
pub const EEP_SPLIT_REQUEST_VERSION: u32 = 1;
pub const EEP_HOLDINGS_REQUEST_VERSION: u32 = 1;
/// The redemption notice: how long the issuer has to answer a demand.
pub const REDEMPTION_NOTICE_SECS: u64 = 7 * 24 * 60 * 60;
/// A deposit proof's record counts only when the record was signed at most
/// this long before the stored time.
pub const EVIDENCE_MAX_AGE_SECS: u64 = 24 * 60 * 60;
pub const MAX_NOTE_BYTES: usize = 512;
pub const MAX_REASON_BYTES: usize = 512;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EepDemandPayload {
    pub eep_id: String,
    pub version: u32,
    pub eep_record: String,
    pub issuer_did: String,
    pub intent_id: String,
    pub intent_record: String,
    pub variant_id: Option<String>,
    pub note: Option<LocalText>,
    pub conversation_address: String,
    pub reply_to: String,
    pub answer_by_secs: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DeclineCode {
    VersionUnknown, VersionSuperseded, EepClosed, EepExpired, EepClaimed,
    DemandLate, OfferingWithdrawn, SplitLimit, NotHolder,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EepDeclinePayload {
    pub answers: String,
    pub eep_id: String,
    pub version: u32,
    pub holder_did: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<DeclineCode>,
    pub reason: Option<LocalText>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SplitPartRequest {
    pub face_value_minor: i64,
    pub holder_did: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EepSplitRequestPayload {
    pub eep_id: String,
    pub version: u32,
    pub eep_record: String,
    pub issuer_did: String,
    pub parts: Vec<SplitPartRequest>,
    pub endorsement: Option<serde_json::Value>,
    pub reply_to: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EepHoldingsRequestPayload {
    pub issuer_did: String,
    pub reply_to: String,
}
```

`NotHolder` is a code only for a split decline from a known version
(OB doc:580 keeps `not-holder` error-only, so in practice it is never
signed; keep it out if the implementer finds no signed use, and say so in the
Deviations). `code` is skipped when absent, so a person's decline has no
`code` key at all ("absent", OB doc:1004). `LocalText` is the agreements
type already used by quotes; its byte limit is checked by each validator
below.

Pure checks in the same module, each returning `EepError` (add variants
`DemandShape(String)`, `DeclineShape(String)`, `SplitShape(String)`,
`HoldingsShape(String)`, all with code `eep-invalid`):

- `check_demand(payload, env: &VerifiedRecord) -> Result<(), EepError>`:
  record type and version; `env.issuer` is the signer (the holder);
  `issuer_did` differs from `env.issuer`; `is_intent_id(intent_id)`
  ([intent.rs](../../../../crates/roym_core/src/intent.rs), `is_intent_id`);
  `intent_record` starts `rec_`; `variant_id` 1 to 32 of `[a-z0-9-]`
  (`MAX_VARIANT_ID_LEN`); `note` at most 512 bytes; `answer_by_secs ==
  env.issued_at_secs + REDEMPTION_NOTICE_SECS` (OB-47);
  `env.expires_at_secs == Some(answer_by_secs)` (the envelope expiry rule,
  OB doc:286); `version >= 1`; `eep_record` starts `rec_`.
- `check_decline(payload, env)`: record type and version; `answers` starts
  `rec_`; a decline with `code` has no `reason`; `reason` at most 512 bytes;
  no envelope expiry.
- `check_split_request(payload, env)`: 2 to 16 parts, each at least 1; every
  `holder_did` is `None` (M08E refuses any other value); `endorsement` is
  `None`; `reply_to` not empty. The sum rule needs the version, so it is in
  `check_split_against(payload, version: &EepPayload)` (part 2).
- `check_holdings_request(payload, env)`: `issuer_did` differs from
  `env.issuer`; `reply_to` not empty.

`check_ack` (point 2.2-3) changes: the acknowledged record's issuer is
`acknowledged.issuer` (the envelope), and for an `eep` it must also equal the
payload's `issuer_did` (as today). `holder_did` stays a payload field of both
types.

`RECORD_TYPES` ([record.rs:19](../../../../crates/roym_core/src/record.rs#L19))
gains the four types at version 1, and `record.rs` gets four `RECORD_EEP_*`
constants. The test `old_record_word.rs` lists record names; it passes with
these names. If the Hub keeps a list of record types, add them there too
(grep `eep-acknowledgement` in `crates/roym_web/ui/src`).

### D-E4b-2. A wire refusal the sender can read (Q3 (a))

In `crates/roym_core/src/dual_build.rs`, beside `handle_invoke`:

```rust
/// As `handle_invoke`, but an error answer of a method in `wire` becomes the
/// `Err` arm, so the sender's router reads a refusal instead of a delivery.
/// Local methods keep the `Ok` arm: their callers read the error body.
pub async fn handle_wire_invoke<'a, H, F, Fut>(
    host: &'a H,
    request: &str,
    wire: &[(&str, WireRule)],
    f: F,
) -> Result<String, String>
```

It parses the request once, reads `method`, calls `f`, and when
`wire.iter().any(|(m, _)| *m == method)` and the response has an `error`,
returns `Err(serde_json::to_string(&response))`. `obligation`'s
`guest.rs` and `native.rs` call it with `api::WIRE_REACHABLE`.

**Real wire error shape (P2).** On the WASM path, `execute_wasm_json_from_wire`
turns a guest `Err(s)` into `anyhow!("component returned error: {}", val_to_json(err))`
([conversions.rs:463](../../../../crates/sandbox_wasm/src/conversions.rs#L463)),
and `dispatch.rs:299` answers JSON-RPC code `-32603` with that text, logs at
`error!`, and counts `substrate.request.errors`. Keep `dispatch.rs:300`'s
`error!` level unchanged in E4b1 (the 60/hr slot limit and 100/hr junk limit
bound the log rate). The native shim answers `RpcError::InternalError(e)`,
also `-32603` with the raw string
([native.rs:46](../../../../crates/roym_obligation/src/native.rs#L46)). No
structured `error.data` crosses the wire on either build, and the holder's
status read records only `rejected { call_failed, unsigned }`.

**Part 1 vs part 2 for the call fence (P1, P20).** In part 1, `CallDedupGuard::settle`
([call_dedup.rs:125](../../../../crates/router/src/call_dedup.rs#L125)) records
every `ProxyError::Callee` as `FirstOutcome::CalleeError` under the
idempotency key, so `rate-limited` is final for that key. In E4b2 (S13), add
one reserved RPC code `CALL_RETRY_LATER_RPC_CODE` (in `syneroym-rpc`):
- `CallDedupGuard::settle` releases the claim for it (as for
  `precedes_execution`).
- `disposition_of` ([proxy_outbox.rs:116](../../../../crates/router/src/proxy_outbox.rs#L116))
  reads it as `Retry`.
- `handle_wire_invoke` maps `retry-later` and `rate-limited` to that code in
  its JSON-RPC error response.
- **Native shim** ([native.rs:46](../../../../crates/roym_obligation/src/native.rs#L46)):
  when the parsed `Err` JSON-RPC response carries `CALL_RETRY_LATER_RPC_CODE`,
  return `Err(RpcError::Custom(CALL_RETRY_LATER_RPC_CODE, payload, None))`;
  every other `Err` stays `RpcError::InternalError(e)` (`-32603`).
- **WASM dispatch** ([dispatch.rs:299](../../../../crates/router/src/route_handler/dispatch.rs#L299)):
  parse the guest's error text as the JSON-RPC response written by
  `handle_wire_invoke` (unwrapping the `"component returned error: "` prefix
  and JSON string from `conversions.rs:463`), and use `CALL_RETRY_LATER_RPC_CODE`
  only when its `error.code == CALL_RETRY_LATER_RPC_CODE`; every other guest
  error stays `-32603`.
- **Mailbox pull** ([message.rs:238](../../../../crates/router/src/mailbox_pull/message.rs#L238)):
  in `answer_receipt`, when `DeferredOutcome::Failed { code }` has
  `code == CALL_RETRY_LATER_RPC_CODE`, return
  `Handled::NoAck("service asked to retry later".into())`, so the message stays
  in the mailbox and the next pull runs it again (the fence released it). Every
  other `DeferredOutcome::Failed { code }` still acks
  `Receipt::unsigned_rejection(RejectCode::CallFailed, now)`.

**S0 check before writing code.** Find what code the wasm sandbox and the
native host give the `Err` arm of `invoke` on the wire (grep the export call
in `crates/sandbox_wasm/src` and `crates/app_host_native/src`). It must be a
`ProxyError::Callee` that `disposition_of` reads as `Terminal`. If it is a
code that `disposition_of` reads as `Retry` (for example "service not
found"), stop and tell the owner: Q3 then needs (b). *(Checked in review
round 1: both answer `-32603`, which `disposition_of` reads as `Terminal`.)*

Tests: a unit test of `handle_wire_invoke` (a wire method's error is `Err`,
a local method's error is `Ok`, a wire success is `Ok`); `wire_invoke_with` in
[fixtures.rs:542](../../../../crates/roym_web/tests/dual_build_parity/fixtures.rs#L542)
gets an `Err` arm instead of `.expect`; `both_builds_refuse_the_same_off_node_calls`
([obligation.rs:163](../../../../crates/roym_web/tests/dual_build_parity/obligation.rs#L163))
compares `-32603` and the refusal code parsed from the message (normalizing the
WASM wrapper text); one router-level test in the three-node file: a demand for
an unknown EEP ends `rejected(call_failed)` on the holder.

### D-E4b-3. The demand on the holder's node

**`demand.send`** (local, routed for the Hub). Input and output in
`method/obligation.rs`:

```rust
pub struct DemandSendInput {
    pub eep_id: String,
    pub version: u32,
    pub intent_envelope: String,
    #[serde(default)]
    pub variant_id: Option<String>,
    #[serde(default)]
    pub note: Option<LocalText>,
    pub conversation_address: String,
}
pub struct DemandSendOutput { pub record_id: String, pub answer_by_secs: u64 }
```

Order:

1. Read `held:<eep_id>:<version>`; it must be this node's latest held version
   (no `held:<eep_id>:<version+1>`), `live`, not expired. Else `eep-not-held`
   (the code `held_check` already uses,
   [receive.rs:27](../../../../crates/roym_obligation/src/app/receive.rs#L27);
   reuse its row reads through a shared helper, do not copy them).
2. Verify `intent_envelope` (`record::verify_json`, allowing no expiry): its
   issuer is the version's `issuer_did`, record type `intent`, kind `offer`.
   Else `offering-invalid`. Take `intent_id` from `payload.intent_id` and
   `intent_record` from its record id.
3. `variant_id`, when given, must be a variant of that intent version. Else
   `variant-unknown` (the as-listed code).
4. `demand-open`: refuse when a holder demand row for this `(eep_id,
   version)` is open. "Open" means its state is `sent`, `deposited` or
   `delivered` and it has no answer and `now < answer_by_secs`. A demand in
   `call-failed`, `undeliverable`, `quoted`, `declined`, `unanswered` or
   `answered-late` is not open. Read the rows through the `held` index on
   `eep_id`.
5. Sign the `eep-demand` (envelope expiry = `answer_by_secs`; `reply_to` =
   this node's `invocation.service-id`, as issue does for
   `issuer_address`).
6. One `create` in `held`: `demand:<record_id>` (`HolderDemandRow`) and
   `out:<record_id>` (`OutRow { target: version.issuer_address, method:
   "obligation.demand", request: { demand, version }, retry_until_secs:
   answer_by_secs, deposit_first: true }`). The idempotency key is the
   demand's `record_id` (OB doc:1059).

```rust
pub struct HolderDemandRow {
    pub envelope: String,
    pub eep_id: String,           // indexed (held's index)
    pub version: u32,
    pub issuer_did: String,       // indexed (held's index)
    pub intent_envelope: String,
    pub variant_id: Option<String>,
    pub answer_by_secs: u64,
    pub send: SendState,          // shared with AckRow
    #[serde(default)]
    pub answer: Option<DemandAnswer>,
    #[serde(default)]
    pub price_check: Option<PriceCheck>,
}
pub struct SendState {
    pub idempotency_key: String,
    pub state: String,
    pub receiver_mailbox: Option<String>,
    pub last_read_at_secs: u64,
    pub proofs: Vec<String>,
    pub final_read: bool,
}
pub struct DemandAnswer {
    pub kind: String,             // "quote" or "decline"
    pub record_id: String,
    pub at_secs: u64,             // when this node filed it
    #[serde(default)]
    pub envelope: Option<String>, // the decline; a quote stays in transaction
}
```

`AckRow` keeps its wire fields (`#[serde(flatten)] send: SendState` keeps
the same JSON), so `poll_acks` and a new `poll_demands` share one
`apply_status(send: &mut SendState, issuer_did, status)` that copies proofs
and writes `mailbox_of:<issuer>` (the code at
[drive.rs:189](../../../../crates/roym_obligation/src/app/drive.rs#L189)
moves into it). The ack path's issuer lookup (`ack_issuer`) stays; the
demand row carries `issuer_did`.

**Polling bound.** `poll_demands` reads only demand rows whose state is not
final, oldest read first, at most `MAX_POLLED` per run together with the
acks. A demand row's `send.state` final words are the same as an ack's
(`is_final`). `call-failed` is read from `QueuedState::Rejected` with
`code == "call_failed"` and `signed == false`; any other `Rejected` is
`undeliverable`.

**Derived states.** The stored row has the send state and the answer. The
view derives the demand state (OB doc:924 to 952) at read time, with no
write: `quoted` / `declined` when `answer` is set and `answer.at_secs <=
answer_by_secs`; `answered-late` when it is later; `unanswered` when `now >=
answer_by_secs` and no answer; else the send state word. A pure function
`requests::holder_demand_state(send_state, answer, answer_by, now) -> &str`
holds this, with a table test.

**`demand.get` and `demand.list`** (routed). `list` answers two arrays:
`sent` (holder rows) and `received` (issuer rows, D-E4b-4), each item with
the derived state, the EEP id and version, the offering title (read from the
kept envelope on the holder side; the issuer side reads it from
`catalog.intent.get`, or shows the id when the intent is gone), `answer_by_secs`,
on the holder side `evidence` (`DemandEvidence` booleans) at any time, `level`
(D-E4b-7) once `unanswered`, and `issuer_mailbox` (`mailbox_of:<issuer>`),
and on the issuer side `decline_send_state` (`DeclineRow.send.state`) when
declined. `get { record_id }` adds the envelopes, the proofs, the decline
(on holder side, checked with OB-49's `ack:` countersign when the issuer key
was revoked as `compromised`), and the decline's `send` state on the issuer
side.

### D-E4b-4. The demand on the issuer's node

`obligation.demand { demand, version }` replaces the stub
([wire.rs:139](../../../../crates/roym_obligation/src/app/wire.rs#L139)).
New file `crates/roym_obligation/src/app/demand.rs` (and `demand/tests.rs`).
`wire.rs` keeps only the dispatch line. The order is fixed; each step names
its answer:

1. **Shape, cheap.** Parse both envelopes (no verify). The demand's record
   type is `eep-demand`, the version's is `eep`. Read `eep_id`, `version`,
   `eep_record` from the demand. Else **junk** `eep-invalid` (error only,
   counted with `take_junk`).
2. **Repeat.** If `dmd:<demand record_id>` exists, answer `{}`. If
   `decline:<demand record_id>` exists, answer `{}` (the decline is already
   queued).
3a. **Verify signatures and shapes (no revocation reads, P19).** Check
    `issuer_did == me` first. Verify both envelopes with pure crypto only:
    `record::verify_json(text, &VerifyOptions::new(now).allowing_expired())`
    (no anchor reads). Check that the carried version's `issuer_did` is this
    node's person, the demand's `eep_record` equals the carried version's
    record id, `eep_id` and `version` match, the demand's signer equals the
    carried version's `holder_did`, and `check_demand` passes. Any failure:
    **junk** `not-holder` (signer mismatch) or `eep-invalid` (the rest). This
    refuses forged or mismatched records with zero anchor reads, and refuses
    a non-holder of the carried version before catch-up (OB doc:450).
4. **Known EEP.** Read `ver:<eep_id>:<n>` rows for this EEP (the `eeps`
   index on `eep_id`). None: in part 2, catch-up runs here (D-E4b-14 — reads
   `restore:latest` first; if absent, returns `NotNewer` with zero anchor
   reads; if catch-up refuses an unknown EEP, count `take_junk` and answer
   `eep-unknown`); in part 1, **junk** `eep-unknown` (still zero anchor
   reads).
3b. **Verify revocations (after known EEP or catch-up candidate, P19).** Now
    that the EEP is known (or a catch-up candidate under a known restore),
    verify both envelopes with `records::verify_with_revocations` (both
    masters; for the carried version, use lazy countersigns only on
    `compromised` failure, D-E4b-8). Any failure: **junk** `eep-invalid`.
5. **Compare stored version and `reached_at`.** When `ver:<eep_id>:<version>`
   exists, the carried version must be byte-equal to the stored envelope
   (else **junk** `eep-invalid`). In part 2, if `version` is newer than the
   latest stored, run catch-up before step 6's `version-unknown` check. Then
   read `reached_at = admit::delivery(host).await.map_or(now, |d|
   d.stored_at_secs)` ([admit.rs:74](../../../../crates/roym_core/src/admit.rs#L74)).
6. **Coded checks**, in the order of OB doc:454 to 464 after the two error-only
   rows:
   - `version-unknown`: the demand names a version newer than the latest
     stored (part 2: after catch-up refused it);
   - `version-superseded`: older than the latest;
   - `eep-closed`: the latest is `closed`;
   - `eep-expired`: `reached_at >= expires_at_secs` (the `state_word` rule,
     [method/obligation.rs:334](../../../../crates/roym_core/src/method/obligation.rs#L334));
   - `eep-claimed`: an open claim round holds the version (reuse
     `claim.rs`'s round reader, do not copy it);
   - `demand-late`: `reached_at > answer_by_secs`;
   - `offering-withdrawn`: `catalog.intent.get { intent_id }`
     ([catalog api.rs:50](../../../../crates/roym_catalog/src/api.rs#L50))
     answers none, or kind is not `offer`, or status is not `active`.

   A failed coded check goes to the **coded decline path**: take the day
   counter `decline:<eep_id>:<version>` (limit 5, D-E4b-10). Full: **error
   only** `decline-cap`, without a junk count (it is a known holder of a known
   version). Else sign an
   `eep-decline { answers: demand record_id, code, reason: None }` and store
   it (D-E4b-5). Answer `{}`.
7. **Open demand.** If an issuer demand row for this `(eep_id, version)` is
   open (state `received` and `now < answer_by_secs`), answer `{}` and store
   nothing (OB doc:483).
8. **Store.** One `create` in `eeps`: `dmd:<record_id>`
   (`IssuerDemandRow`). Answer `{}`.

```rust
pub struct IssuerDemandRow {
    pub envelope: String,
    pub version_envelope: String,
    pub eep_id: String,          // indexed
    pub version: u32,
    pub holder_did: String,      // indexed
    pub intent_id: String,
    pub variant_id: Option<String>,
    pub reply_to: String,
    pub conversation_address: String,
    pub answer_by_secs: u64,
    pub reached_at_secs: u64,
    #[serde(default)]
    pub via_mailbox: Option<String>,
    pub state: String,           // "received", "quoted", "declined"
    #[serde(default)]
    pub answered_at_secs: Option<u64>,
}
```

The issuer's derived states: `received`, `quoted`, `declined`, `unanswered`
(`now >= answer_by_secs`, no answer; the Hub says "you did not answer"),
`answered-late`. Same pure-function shape as the holder's.

**Why this order.** Steps 1 to 4 cost at most a parse, a keyed read and, for
a known EEP, two anchor reads (cached). Nothing is signed or stored for a
stranger (E0 R3, E3 R2). The coded decline is signed only for the verified
holder of a known version, and capped.

### D-E4b-5. Declines: signing, sending and receiving

**Issuer.** One helper `decline::store_and_queue(host, demand: &VerifiedRecord,
demand_payload, code: Option<DeclineCode>, reason: Option<LocalText>)`:

1. If `decline:<demand record_id>` exists, return it (sign nothing).
2. Sign the decline (no envelope expiry).
3. Write the `outbox` index entry `pending:<key>` (D-E4b-9), then one
   `create` in `eeps`: `decline:<demand record_id>` (`DeclineRow { envelope,
   coded: bool, answer_by_secs, #[serde(flatten)] send: SendState }`,
   initial `send.state = "sent"`), `declrec:<decline record id>` →
   `{ demand_record_id }` (so `obligation.acknowledge` finds the decline by
   its own record id, P3), and `out:<key>` (`OutRow { target:
   demand.reply_to, method: "obligation.deliver", request: { answers:
   demand record_id, records: [decline] }, retry_until_secs: now + 30 days,
   deposit_first: true }`). The key is the demand's record id plus
   `:decline` (the `deliver` idempotency rule, OB doc:1059).
4. A person's decline also writes the demand row's state `declined` (a
   `put` of `dmd:`), after the create.

`drive.rs` polls `DeclineRow`s via `outbox`'s `poll:` entries in the same
`MAX_POLLED` budget as acks and demands, copying proofs and updating
`send.state` and `final_read` (without writing `mailbox_of:` in `held`, P4).

**Issuer `acknowledge` handler (`wire.rs:52`, P3).** `accept_acknowledgement`
branches on `payload.record_type`: for `AcknowledgedType::Eep` it reads
`ver:<eep_id>:<version>` as today; for `AcknowledgedType::EepDecline` it
reads `declrec:<acknowledges>` then `decline:<demand record id>` in `eeps`
(missing -> junk `eep-unknown`), verifies the stored decline
(`record::verify` allowing expired), runs `check_ack(&ack, &stored_decline)`,
and stores `ackin:<ack record id>` in `eeps`.

`demand.decline { record_id, reason }` (routed) calls it with `code: None`.
It refuses a demand that is not `received` (`demand-answered`), and one past
`answer_by_secs` is allowed (an `answered-late` decline).

**Holder.** `accept_delivery`
([receive.rs:246](../../../../crates/roym_obligation/src/app/receive.rs#L246))
today accepts only `eep` records. It gains an `eep-decline` arm, in a new
function in `receive/decline.rs`:

- `DeliverInput.answers` must name a holder demand row of this node; the
  decline's `answers` must equal it; else drop (junk, as today).
- Verify the decline with the issuer's and holder's revocations; its envelope
  issuer must be the demand's `issuer_did`; `holder_did` this node's person;
  `eep_id` and `version` the demand's.
- One `create` in `held`: `ack:<decline record id>` and its `out:` row (the
  acknowledgement of the decline, `record_type: eep-decline`). Then `put` the
  demand row's `answer`. A repeat finds `ack:` and only re-writes `answer`
  if it is empty.

### D-E4b-6. A quote that answers a demand

**`roym_core`.** `Answers` ([deal.rs:214](../../../../crates/roym_core/src/deal.rs#L214))
gains `Demand { record_id: String }`. `QuotePayload::validate`
([transaction.rs:325](../../../../crates/roym_core/src/transaction.rs#L325))
accepts it with the `rec_` rule. Every match on `Answers` handles it:

| Place | Today | With `Demand` |
| --- | --- | --- |
| `transaction.rs:325` (`validate`) | `Want` refused | `Demand` checked like `Enquiry` |
| `quote_ops/issue.rs:52` (`IssueQuote`) | takes `enquiry_record_id`, builds `Answers::Enquiry` | takes `answers: Answers` |
| `quote_ops.rs:360` (`resolve_quote_sequence`) | checks `prior.request_record_id` against `enquiry_record_id` | checks against `enquiry_record_id` or `demand.record_id` |
| `quote_ops.rs:489` (`build_quote_pointer`) | `Enquiry` → `request_record_id` | `Demand` → `request_record_id` too |
| `quote_ops.rs:650` (`store_received_quote`) | same | same |
| `backup.rs:426` | `Enquiry` → `Some` | `Demand` → `Some` |
| `backup/as_listed.rs:95`, `:141` | as-listed only for `Enquiry` | unchanged (`Demand` never as-listed) |
| `sync/cards.rs:128` | needs a stored enquiry | `Demand` → the demand arm below |
| `sync/cards.rs:179` (auto-accept) | `Enquiry` only | unchanged: never accepted on its own (OB-19) |

Grep `Answers::` again at S7 and list every hit in the commit message, so a
new caller since this base is not missed (E1 P6).

**`quote.set`.** `QuoteSetInput` gets an exclusive alternative:

```rust
pub struct QuoteSetInput {
    #[serde(alias = "request_record_id", default)]
    pub enquiry_record_id: Option<String>,
    #[serde(default)]
    pub demand: Option<QuoteDemandRef>,
    ...
}
pub struct QuoteDemandRef { pub record_id: String }
```

Exactly one of the two is set (else `-32602 answers-missing`). For a demand,
`set_at` calls `obligation.demand.get { record_id }` on its sibling instead
of `load_verified_enquiry`. The demand must be a `received` (or
`unanswered`) issuer row. The counterparty is the demand's holder; `quote.set`
calls `conversation.open { address: demand.conversation_address }` on the
`conversation` sibling itself and uses the `conversation_id` it answers (P10).
Then the normal path: sequence, `require_eep_gates`, `issue_quote` with
`answers: Answers::Demand { record_id }`. After the quote is stored and sent,
call `obligation.demand.answered { demand, quote_record_id, issuer_did: me,
intent_id, currency, issuer_given }` and ignore its price answer (the
issuer's always `not-checked`). A transport fault there is retried by the
next `quote.set` repeat or the next outgoing card sync (the issuer's demand
row stays `received` until then; the quote is the evidence).

**Filing a demand quote card (`sync/cards/demand.rs`, P8).** `cards.rs` gets
a demand arm in a new file `sync/cards/demand.rs`, so the arm in `cards.rs`
stays one call. It runs for both directions:

- **Outgoing (the issuer):** calls `obligation.demand.answered { demand,
  quote_record_id: rid, issuer_did: owner, intent_id: terms.intent_id,
  currency: terms.currency, issuer_given }`, which marks the issuer's demand
  row `quoted` (this is the retry path if `quote.set`'s call faulted).
- **Incoming (the holder):** checks `payload.counterparty_did == owner`
  (replacing the enquiry check `req_v.issuer == payload.counterparty_did`),
  then calls `obligation.demand.answered { demand, quote_record_id: rid,
  issuer_did: quote envelope issuer, intent_id: terms.intent_id, currency:
  terms.currency, issuer_given }`.

A refusal (`demand-unknown`, `not-issuer`) refuses the card. A transport fault
defers it with `receipts::defer_or_refuse` (E3 R30). Success stores the quote
as today, with the answer kept on the quote row:

```rust
#[serde(default, skip_serializing_if = "Option::is_none")]
pub price_check: Option<PriceCheck>,
```

and the Hub reads it from the quote view.

**`demand.answered`** (local, unrouted). Input `{ demand, quote_record_id,
issuer_did, intent_id, currency, issuer_given: [{ kind, declared_value_minor }] }`.

- On the holder: the demand row must exist and name `issuer_did`
  (`not-issuer` else). Write `answer = { kind: "quote", record_id:
  quote_record_id, at_secs: now }` (keep the first one, P7), run
  `requests::price_check(intent payload from the kept envelope, variant_id,
  demand intent_id, input)`, store it on the row, answer it.
- On the issuer: the issuer row's state becomes `quoted`; answer
  `not-checked`.

```rust
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum PriceCheck {
    Above { listed_minor: i64, declared_minor: i64 },
    Within,
    NotChecked,
}
```

`price_check` is pure, in `eep::requests`, by OB doc:489: checked only when
`intent_id` equals the demand's, exactly one `fulfilment` in
`issuer_given`, the kept intent's `price.model` is `fixed` with an amount in
`currency`; the list price is the variant's amount, or `price.amount_minor`
when there is no variant and the intent has no variants; no variant on an
intent with variants → `NotChecked`.

### D-E4b-7. The "no answer" levels

Pure, in `eep::requests`:

```rust
pub enum NoAnswerLevel {
    ReceivedNotAnswered,      // a delivered receipt that checked
    StoredServiceError,       // a stored proof and an unsigned rejected(call_failed)
    StoredNeverCollected,     // a stored proof, no final or expired, no later direct delivery
    ReceivedNoProof,          // a direct delivery
    CouldNotReach,            // never got through
    NoProof,                  // the demand only
}
pub struct DemandEvidence {
    pub delivered_receipt: bool,
    pub call_failed: bool,
    pub stored_proof: bool,
    pub direct_delivered: bool,
    pub never_through: bool,
}
pub fn no_answer_level(e: &DemandEvidence) -> NoAnswerLevel
```

The rows are checked from the top of the table at OB doc:701 (a signed
decline is not a "no answer", so it is not a level). `direct_delivered` is
"the status is `delivered` and no kept proof has a `delivered` final
receipt". `never_through` is "the status is `pending` or `given-up` and no
kept proof". The holder's view builds `DemandEvidence` from the row's
`send` and the proofs. To read a proof's final receipt the view does **not**
call the host check: it parses the proof JSON's `final_receipt.state` only
(the router checked the proof when it kept it, E2b Deviations OB doc:1495).
The full check is `evidence.verify` (D-E4b-8). A unit table covers every
combination, and the OB-70 case "an expired receipt, then a direct delivery"
reads `ReceivedNoProof`.

Hub words (en and hi): "received, not answered", "stored, the issuer's
service answered with an error", "stored, never collected", "received by the
issuer's node, no proof", "could not reach the issuer", "no proof of
delivery", each followed by "weaker than a signed decline" (OB-23).

### D-E4b-8. The deposit proof check for records (Q2 (a))

**WIT**, new interface in `crates/wit_interfaces/wit/signing/` (the package
that holds `revocations`, [signing.wit:107](../../../../crates/wit_interfaces/wit/signing/signing.wit#L107)):

```wit
interface deposit-proofs {
    variant key-status { good, unknown }
    variant final-outcome { delivered, rejected(string) }
    record checked-final { outcome: final-outcome, at-secs: u64, key-status: key-status }
    record checked-deposit {
        destination: string,
        sender: string,
        mailbox: string,
        stored-at-secs: u64,
        sent-at-secs: u64,
        /// The one string argument of `invoke` in the sealed call.
        request: string,
        sender-key-status: key-status,
        final-receipt: option<checked-final>,
    }
    /// Checks one deposit proof with no network beyond up to two anchor reads
    /// through the revocation reader: the receiver record's signature, then
    /// `DepositProof::check` for the interface given and method `invoke`.
    /// The error is a short code.
    check: func(proof: string, interface-name: string) -> result<checked-deposit, string>;
}
```

Run `wasm-tools component wit` on the package before writing Rust (E2b P1).
`obligation`'s world imports `syneroym:signing/deposit-proofs@0.1.0`, beside
`revocations` ([world.wit:18](../../../../crates/roym_obligation/wit/world.wit#L18)).

**Host (both builds, P11).** One shared function in `crates/sandbox_wasm`,
beside `capabilities_revocations.rs` (add `syneroym-mailbox-format` to
`crates/sandbox_wasm/Cargo.toml`; its crypto is already in the tree through
`syneroym-core`). `crates/app_host_native` calls the same `HostState`
helper, as it does for `revocations`:

1. Parse `DepositProof`; parse `receiver_record` as `SignedEndpointInfo`;
   `verify_signature()` (not `verify()`: the record may have expired since);
   `signed_at_secs = timestamp_micros / 1_000_000`.
2. `info.service_id` is `proof.destination`, and `info.mailbox` is `Some`.
   Else `no-mailbox-record`.
3. Read up to two anchors asynchronously through `reader.read(&master).await`
   (`proof.destination` and, when different, `proof.sender`) and place any
   readable anchor in an in-memory `RevocationSource` (an unreadable anchor
   gives `KeyCheck::Unknown`).
4. Run `proof.check(ReceiverMailbox { destination, mailbox, key,
   signed_at_secs, not_after_secs: info.not_after }, ExpectedCall { interface,
   method: "invoke" }, &revocations, now)`.
5. Read the request: `extract_request_param(&message.content.params)`
   ([dual_build.rs:35](../../../../crates/roym_core/src/dual_build.rs#L35)
   has the same shape rule; the host uses its own copy or a shared one in
   `syneroym-rpc`, not `roym_core`).

`TestHost` gets `set_deposit_proof_check(closure)`, as E1 did for
`revocations` ([testing.rs](../../../../crates/roym_core/src/testing.rs)).
A parity test runs one real proof through both builds
(`dual_build_parity/deposit_proofs.rs`, new; build the proof with
`mailbox_format`'s seeded seal in the test, as
[tracked.rs:79](../../../../crates/router/src/proxy/tests/tracked.rs#L79)
does).

**`roym_core::eep::evidence`** (new file `eep/evidence.rs`), pure:

```rust
pub enum EvidenceRow { Demand, SplitRequest, HoldingsRequest, Acknowledgement, Decline }

pub struct CheckedDepositFacts {   // the WIT record, mapped
    pub destination: String, pub sender: String, pub mailbox: String,
    pub stored_at_secs: u64, pub request: String,
    pub sender_key_good: bool, pub final_delivered_at: Option<u64>,
}

/// Steps 1 (binding), 5 (the JSON method and R's place) and 6 (R, its
/// signer and the time rules) of the deposit proof check.
pub fn check_record(
    row: EvidenceRow,
    facts: &CheckedDepositFacts,
    record: &VerifiedRecord,
    binding: &VerifiedRecord,
) -> Result<(), EvidenceError>
```

The rows, from OB doc:681 to 687:

| Row | Binding must | Method | R's place in `params` | Signer |
| --- | --- | --- | --- | --- |
| `Demand` | be an `eep` version whose `issuer_address == destination` and whose `eep_id` is R's | `obligation.demand` | `demand` | R's `version`'s `holder_did`, read from the binding when its version equals R's |
| `SplitRequest` | as `Demand` | `obligation.split` | `request` | as `Demand` |
| `HoldingsRequest` | an `eep` version with `issuer_address == destination` and `holder_did == R.issuer` | `obligation.holdings` | `request` | the holder |
| `Acknowledgement` | as `Demand` | `obligation.acknowledge` | one of `acknowledgements` | the holder |
| `Decline` | a holder-signed request (demand or split request) whose `reply_to == destination` and whose record id is R's `answers` | `obligation.deliver` | one of `records` | the issuer |

Time rules: `R.issued_at_secs + EVIDENCE_MAX_AGE_SECS >= stored_at_secs`;
for a demand also `stored_at_secs <= R.answer_by_secs`. R is compared
byte for byte with the string inside `request` (parse `request` as JSON,
take the field, compare the string).

**`Countersign::from_deposit`** in `signed_record`
([revocation.rs:248](../../../../crates/signed_record/src/revocation.rs#L248)):

```rust
/// A countersign from a third party's time: a mailbox's signed `stored`
/// receipt or the receiver's signed `delivered` receipt, carried by a
/// deposit proof that the caller checked in full. `witness` is the DID
/// that signed that time, never the record's own master. Returns `None`
/// when `witness_key_good` is false, so it fails closed like `from_verified`.
pub fn from_deposit(
    names_record_id: &str,
    witness: &str,
    at_secs: u64,
    proof_id: &str,
    witness_key_good: bool,
) -> Option<Self>
```

`proof_id` fills the private `record_id` (the SHA-256 hex of the proof
text), so a verified record reports which proof saved it. Only
`obligation::evidence` calls it, after `check_record` passed. The doc
comment says so. A unit test in `signed_record`: a `compromised` signer
with a deposit countersign dated before `effective_from_secs` verifies, one
dated at or after it does not, `witness_key_good == false` returns `None`,
and a witness equal to the record's master does not (`check_signing_key`
already refuses the same issuer,
[revocation.rs](../../../../crates/signed_record/src/revocation.rs)).

**`evidence.verify`** (routed, new file `app/evidence.rs`). Input `{ row,
record, proof, binding }`. Calls the host check with `obligation`'s
interface, maps to `CheckedDepositFacts`, verifies `binding` and `record`
(allowing expired; with revocations; for `record`, always builds the
`from_deposit` countersign from the mailbox's `stored` time with
`witness = facts.mailbox` and `witness_key_good = true`, so a `compromised`
signer key is saved when the stored time is before its effective time — if
a `delivered` receipt's time is ever used later, it must pass
`witness_key_good = (final_key_status == Good)`, P12), runs `check_record`,
and answers:

```rust
pub struct EvidenceVerifyOutput {
    pub stored_at_secs: u64,
    pub mailbox: String,
    pub sender_key: String,        // "good" | "unknown"
    pub record_revocation: String, // "good" | "unknown" | "saved-by-countersign"
    pub final_delivered_at_secs: Option<u64>,
}
```

An error answers the step's code (`proof-invalid`, `binding-mismatch`,
`record-mismatch`, `record-too-old`, `after-answer-by`,
`signed-with-compromised-key`). The holder's demand view offers "Check" on
each kept proof; the Hub shows the answer.

**OB-28 and OB-49 in everyday verification (P14).** `records::verify_eep`
([records.rs:46](../../../../crates/roym_obligation/src/app/records.rs#L46))
and `verify_with_revocations` verify with `&[]` (no countersigns) first so
the hot path costs zero extra reads. Only when verification fails with a
`Compromised` signing key do they load stored acknowledgements for that
version (`ack:<version record id>` in `held` by keyed read, and `ackin:`
rows in `eeps` via the `eep_id` index), verify each acknowledgement with
`Good` revocation status, build `Countersign::from_verified(ack, version
record id)`, and re-verify. A record that still fails with a compromised key
answers `eep-invalid` with `data.reason`, and `eep.get` / `demand.get` show
"signed with a key revoked as compromised". Keep the countersign list small:
at most the acknowledgements of that one version.

OB-49's decline and acknowledgement parts use the same rule:
- **Decline (holder's `demand.get`):** verify the decline envelope with
  revocations; on a `Compromised` failure, read `ack:<decline record id>` in
  `held`, verify it with `Good` revocation status, build
  `Countersign::from_verified(ack, decline record id)`, and re-verify. A
  saved decline still counts; without a valid countersign, `demand.get`
  shows "signed with a key revoked as compromised".
- **Acknowledgement (holder or third party):** `evidence.verify` with
  `EvidenceRow::Acknowledgement`, `record = ack_envelope`, `binding =
  version_envelope`, and `proof = kept deposit proof` saves an
  acknowledgement whose signer key was later compromised using
  `Countersign::from_deposit`.

### D-E4b-9. The issuer-side outbox (point 2.2-2, P4)

New collection `outbox` (`store::OUTBOX`), no indexes, like `open_claims`.
It holds two prefixes:
- `pending:<idempotency key>` → `{ collection: "eeps", answer_row_id, created_at_secs }` (unsent `out:` rows).
- `poll:<idempotency key>` → `{ answer_row_id }` (sent issuer answer rows such as `decline:<demand record id>`, `reqsend:<request>:<n>` for split, and `holdingsend:<request>:<n>` for holdings, each holding one `SendState` whose `final_read` is false).

- **Write order.** Write the `pending:` row first (a `put`), then the
  `create` in `eeps` that holds the `out:` row, the answer row (`DeclineRow`),
  and its fence rows. A fault between them leaves an orphan `pending:` row
  (E4a R10).
- **Drive (P21).** `send_outbox` reads `out:` rows from `held` as today, plus
  the rows that `outbox`'s `pending:` entries point to (`get_row` in `eeps`
  by key). For a sent row, write `poll:<key>` into `outbox` (`put`, idempotent)
  **before** writing `sent:` (`put`) in the same collection as its `out:` row,
  and then delete `pending:<key>`. A `poll:` row whose call has no status yet
  is polled again later; if a crash leaves `sent:` present with `pending:`
  still present, the next run sees `sent:`, writes `poll:<key>` (`put`), and
  deletes `pending:<key>`. A `pending:` row with no `out:` row is deleted only
  when it is older than 1 day. `poll_issuer_sends` reads `poll:` rows from
  `outbox` inside the same `MAX_POLLED` budget as acks and holder demands,
  calls `queued_status`, updates the answer row's `send` (`proofs`, `state`,
  `final_read`) without writing `mailbox_of:` in `held`, and deletes `poll:<key>`
  once `send.final_read` is true.
- **Import.** `obligation.import` rebuilds `outbox` from `eeps`: `pending:`
  for `out:` rows without a `sent:` row, and `poll:` for `DeclineRow`s,
  `reqsend:` rows, and `holdingsend:` rows with `!send.final_read`, as it
  rebuilds `open_claims`
  ([backup.rs:127](../../../../crates/roym_obligation/src/app/backup.rs#L127)).
- The deletion of old `out:`/`sent:` pairs stays E4c (OB-66).

### D-E4b-10. Counter kinds (point 2.2-1)

`counter_key(key, bucket)` stays. `bump` gets a `Window` argument:

```rust
pub(crate) enum Window { Hour, Day }
impl Window { fn secs(self) -> u64 { match self { Self::Hour => 3_600, Self::Day => 86_400 } } }
```

Day counters use keys that start `day:` (`day:decline:<eep_id>:<version>`).
`delete_old_counters` computes the current bucket per row from its key's
kind: `day:` rows against `now / 86_400`, every other row against
`now / 3_600`. Existing hour keys (`slot:`, `junk`, `send:`) keep their
names. Test: a day row survives the next hour's cleanup and is gone after
the next day's.

Limits used in E4b: `DECLINE_DAY_LIMIT = 5` per (EEP, version) (OB-59);
`HOLDINGS_HOUR_LIMIT = 1` per holder, key `holdings:<holder>` (OB-58, part
2).

### D-E4b-11. The Hub (part 1)

All new screens are in the wallet's lazy chunk or the shop chunk, except
the quote-card price line (main chunk).

- **Offering page** ([offering_page.ts:295](../../../../crates/roym_web/ui/src/shop/offering_page.ts#L295)):
  when `eep.list` `held` has a live EEP whose `issuer_did` is the envelope's
  issuer, show "Redeem with <name>'s promise". It opens the demand form in
  place: a choice of the held live EEPs of that issuer, the variant (reuse
  `askVariant`), an optional note (with "the note may be shown to others"),
  and "Send". It calls `demand.send { eep_id, version, intent_envelope:
  envelope, variant_id, note, conversation_address }` and then opens the
  wallet at "My requests". The conversation address comes from the person's
  own profile, as the listing editor reads it.
- **Wallet, "My requests"** (holder): each row shows the offering title, the
  EEP's face value, the derived state, `answer_by` date, the level once
  `unanswered`, the decline reason or code sentence, "answered late", the
  no-mailbox warning when `issuer_mailbox == "none"` (OB-69), a link to open
  the quote using `answer.record_id` (`quote_record_id`, P7), and "Check
  proof" (calls `evidence.verify`, shows the stored time and the mailbox).
  The held EEP row shows the hint of Q5 (a).
- **Wallet, "Requests to answer"** (issuer): received and unanswered demands
  (plus declined rows showing their `decline_send_state`, P4), each open one
  with "Answer with a quote" and "Decline". "Answer with a quote" calls
  `conversation.open { address: conversation_address }`, then opens the quote
  form in that conversation with a prefill: an `eep-return` line from them
  (the demanded version, through the E4a "EEP back" line), one `fulfilment`
  line from me at the demanded offering's current amount (or the variant's),
  `terms.intent_id` = the demand's `intent_id`. The form submits `quote.set`
  with `demand: { record_id }` (no `conversation_id`, P10). When revising a
  quote whose `answers.kind === "demand"` in `form.ts:290`, the quote form
  also sends `demand: { record_id }` instead of `enquiry_record_id` (P9).
  "Decline" asks for an optional reason and calls `demand.decline`.
- **Quote card** (holder): "above the listed price: listed ₹X, quoted ₹Y" or
  "price not checked", from the quote view's `price_check`, before Accept.
  "Answers your request" names the demand.
- **Sentences** for every new refusal code the Hub can show: `eep-not-held`
  (existing), `offering-invalid`, `variant-unknown`, `demand-open`,
  `demand-answered`, `answers-missing`, `decline-cap` (P18), and each decline
  code (map `decline-cap` in `dom.ts` error mapping and `en.ftl`/`hi.ftl`).
- Each new string has an English and a Hindi entry, a test that renders it,
  and is used (E3 R26). Measure the main script and the Hindi catalog with
  `gzip -9` before and after.

### D-E4b-12. Demo story 80 (Q6 (a))

After the closed EEP of E4a's steps, add:

1. Alice issues Bob a new EEP in a small deal (reuse the E3b steps through a
   helper, or extend the first deal to two EEP lines if the story stays
   short).
2. Bob opens Alice's offering in the Shop and taps "Redeem with Alice's
   promise", picks it, sends.
3. Bob's wallet shows the request as "sent" or "delivered".
4. Alice's wallet shows it under "Requests to answer". She taps "Answer with
   a quote" and sends the prefilled quote.
5. Bob's new conversation shows the quote with "Answers your request" and the
   price line.

The story stays one test. If it passes 300 lines, split the new steps into
`demo/81-roym-eep-demand.spec.ts` with its own setup, and list both in the
change doc's `demo:`.

### D-E4b-13. Split (part 2)

`obligation.split { request, version }` in `app/split.rs`:

1. Shape, repeat (`req:<request record id>` exists → re-queue nothing,
   answer `{}`), 3a (pure crypto verify and signer rule, zero anchor reads),
   4 (known EEP / catch-up), 3b (revocations), 5 (compare stored version) —
   in the same order and with the same error-only answers as a demand (P13,
   P19). Shared code: steps 1 and 3a to 5 of D-E4b-4 go into
   `wire_request::admit_request(host, kind, request, version)` used by both.
2. Coded checks: `version-superseded`, `eep-closed`, `eep-expired` (OB-11),
   `eep-claimed`, then `check_split_against` (sum, 2 to 16, each at least 1:
   `eep-invalid` error only, because a validator failure of the holder's own
   record is the holder's fault), then the limits (`split-limit`, OB-44):
   each part at least `10^exponent`; the face value at least twice that;
   after the split the holder would hold at most 64 live EEPs of this issuer
   (count `ver:` latest rows with this holder through the `holder_did`
   index). A coded failure uses the decline path of D-E4b-5 with the day cap.
3. Sign the closing version (`cause: split`, `parts` with derived ids
   `eep_id(issuer, SplitPart { parent, parent_version, part })`) and each
   part (version 1, `cause: split-part`, same currency, holder, expiry,
   `transferable`).
4. `pending:` index rows, then one `create` in `eeps`: a claim round owned
   by the request (`claim:<id>:<v>:<r>` with `ClaimRow { agreement: request
   record id, commitment_id: "split", .. }`, `confirmed:` for the same round),
   `ver:<id>:<v+1>`, `ver:<part>:1` for each part, `req:<request>`, one
   tracking row `reqsend:<request>:<n>` (holding one `SendState` for `poll:`
   tracking, P21) per `out:` row, and the `out:` rows. At most 16 parts plus
   1 closing version fit two `deliver` calls of at most 16 records each
   (`MAX_RECORDS`), so the `out:` and `reqsend:` rows are at most two each:
   `<request>:1` and `<request>:2`. Total rows at most 1 + 1 + 1 + 16 + 1 + 2
   + 2 = 24, under the 200 limit.
5. A clash (another claim or version won) drops the signed records and
   declines `eep-claimed` or `version-superseded`.

**Holder:** `split.request { eep_id, version, parts: [face_value_minor] }`
(routed) signs the request and queues it ("deposit first", retry until 30
days); `deliver` accepts the closing version (it extends a held chain) and
each part whose `cause.parent` is a held EEP that this node asked to split
(a `split:<request record id>` row in `held`), and acknowledges each part.
`check_chain_step` already allows a `split` closing version.

### D-E4b-14. Catch-up after a known restore (part 2)

New file `app/catch_up.rs`, one function used by `demand`, `split` and
`acknowledge`:

```rust
pub(crate) enum CatchUp { Accepted, NotNewer, Refused(DeclineCode), RetryLater }
pub(crate) async fn try_catch_up<H: AppHost>(host: &H, w: &str, now: u64) -> Reply<CatchUp>
```

**No `eeps` scan (P5).** `record_restore` writes `restore:latest` in
`settings` beside `restore:<n>` in `eeps`
([backup.rs:201](../../../../crates/roym_obligation/src/app/backup.rs#L201)).
`latest_restore` reads only that one fixed key `restore:latest` in `settings`
(never scanning `eeps`). When `restore:latest` is absent, `try_catch_up`
returns `NotNewer` at once with no `eeps` read. When catch-up refuses an
unknown EEP (`NotNewer` or `Refused(..)`), the caller counts the call as
junk (`take_junk`), so the 100-an-hour limit bounds rule 1's signature check
and rule 4's anchor read.

Rules 1 to 5 of OB doc:817 to 823, against `restore:latest`:

1. `w` verifies, `issuer_did` is this node's person.
2. `w.issued_at_secs > backup_at_secs`.
3. `w.issued_at_secs < restored_at_secs`.
4. The issuer's own anchor read now (`revocations::load` with a known
   answer): no entry for `w`'s key with `effective_from_secs <=
   w.issued_at_secs`. An `unknown` anchor → `RetryLater`: the call answers
   an error only (`retry-later`), stores nothing, and in E4b2
   `handle_wire_invoke` maps `retry-later` (and `rate-limited`) to
   `CALL_RETRY_LATER_RPC_CODE`, which `CallDedupGuard::settle` releases and
   `disposition_of` reads as `Retry`, so the holder's outbox sends again
   under the same idempotency key (P1). This differs from the doc's "keeps
   the request and runs the check again on the next drive" (Deviation):
   keeping a stranger's request would be a row a stranger can make.
5. No `ver:<id>:<n>` row with `n > ` the old latest and `issued_at_secs >
   restored_at_secs` exists. If one exists, it is a fork (D-E4b-15).

Accepted: `create` `ver:<id>:<w.version>` with a `caught_up: true` field on
`VersionRow` (`#[serde(default)]`). No restore row → every unknown newer
version is `version-unknown` (for an unknown EEP: error only
`eep-unknown`).

### D-E4b-15. Forks (part 2)

- `eep.fork-proof { a, b }` (routed): both verify, both `eep` records, same
  `eep_id` and `version`, same `issuer_did`, different record ids. Answers
  `{ eep_id, version, issuer_did, a: record_id, b: record_id }`.
- The issuer records a fork when a version of its own EEP arrives (a card
  through `receive`, catch-up, an acknowledgement's `versions`) and the
  stored `ver:` row for the same `(eep_id, version)` has another record id:
  one `create` of `fork:<eep_id>:<version>:<other record id>`. The wallet
  shows "two versions of this promise exist" on that EEP.
- `receive` and `accept_delivery` on the holder compare the record id of an
  existing `held:` row: a different record is stored as `fork:` in `held`
  and answered `{ verified: true, fork: true }`; it does not replace the
  held row (backlog row 366 closes).
- The stated total counting both versions is E4c (OB-27).

### D-E4b-16. Holdings (part 2)

`obligation.holdings { request }`: shape; verify; the signer must hold at
least one live latest `ver:` row of this issuer (`holder_did` index) — else
error only (OB doc:859, no row); the hour counter `holdings:<holder>`
(limit 1, OB-58; over the limit: error only `rate-limited`); then `pending:`
rows and one `create` of one tracking row `holdingsend:<request>:<n>`
(with one `SendState` for `poll:` tracking, P21) per `out:` row and the
`out:` rows with the latest live versions, at most 16 per `deliver` call,
key `<request record id>:<n>`. `holdings.request
{ issuer_address, issuer_did }` (routed) signs and queues it. `deliver` on
the holder accepts a version 1 that answers a holdings request this node
sent (`holdings:<request>` row in `held`, naming the issuer), and any version
of an EEP whose issuer is that request's issuer, when this node holds no
newer one. Hub: "Ask for my promises again" on the wallet, with a choice of
issuer from the held rows (and from `mailbox_of:` rows).

### D-E4b-17. Backup

- New `eeps` rows (`dmd:`, `decline:`, `declrec:`, `req:`, `reqsend:`,
  `holdingsend:`, `fork:`, `out:`/`sent:`) and `held` rows (`demand:`,
  `split:`, `holdings:`, `fork:`) go in the existing sections. `section_rows`
  imports every row as it is
  ([backup.rs:158](../../../../crates/roym_obligation/src/app/backup.rs#L158)).
- `outbox` (`pending:` and `poll:`) is rebuilt on import (D-E4b-9). The export
  shape fixture in `crates/roym_web/tests/method_shapes/` is updated if the
  bundle shape changes (E3 R25).
- A round-trip test: export with one open holder demand, one issuer demand
  and one queued decline; import into a fresh host; the drive sends the
  decline once.

## 6. Step-by-step changes

Each step builds, and its tests pass, before the next starts. Run
`mise run build:roym` before any parity run. Every step that adds an
`obligation` method updates `contract.rs` (`table.len()` and the unrouted
list), the router test, and runs `cargo nextest run -p syneroym-roym-web
--test method_contract` (E4a P4).

**S0. Checks before code.** Re-run on the branch tip, and paste the results
in the first commit message:
- the grep `rg -n 'Answers::' crates --type rust` (expect the places of
  D-E4b-6);
- the code that the `Err` arm of a guest `invoke` gets (D-E4b-2); stop if
  it is a retry code;
- `rg -n 'eep-acknowledgement' crates/roym_web/ui/src` (a Hub list of record
  types);
- the component sizes at the base (section 7.4).

### Part 1 (the demand)

**S1. `roym_core`: records and pure rules.** D-E4b-1 (`eep::requests`, the
four types, `check_ack`), `Answers::Demand` and `validate`, `price_check`,
`no_answer_level`, the two state functions, `eep::evidence::check_record`.
Tests: T1 to T6.

**S2. Wire refusal.** D-E4b-2. `handle_wire_invoke`, `obligation`'s guest
and native `invoke`, the parity expectation. Tests: T7, T8.

**S3. Router: the probe's mailbox fact** (Q7 (a)). In
`crates/router/src/proxy_outbox/queued_status.rs` and the probe path that
writes `delivered` with `receiver_mailbox = unknown` (E2b Deviations,
OB doc:1504): pass the resolved record's mailbox fact. Test: T9.

**S4. The deposit proof host function and `Countersign::from_deposit`.**
D-E4b-8 (WIT, both hosts, `TestHost`, the parity test, the `signed_record`
constructor). Tests: T10 to T13.

**S5. `obligation`: counters and the outbox index.** D-E4b-10, D-E4b-9
(`pending:` and `poll:` in `outbox`), including the import rebuild. Tests:
T14, T15.

**S6. `obligation`: the holder's demand.** D-E4b-3: `demand.send`,
`SendState`, `poll_demands`, `demand.get`, `demand.list` (holder side).
Tests: T16 to T19.

**S7. `obligation`: the issuer's demand and declines.** D-E4b-4, D-E4b-5
(including `declrec:`, `accept_acknowledgement`'s decline branch, and
`DeclineRow.send` polling), `demand.decline`, the decline arm of `deliver`,
the issuer side of the views. Tests: T20 to T26.

**S8. `transaction`: a quote that answers a demand.** D-E4b-6 on both sides,
and `demand.answered` in `obligation`. Grow `FakeObligation` with
`demand.get` and `demand.answered`. Tests: T27 to T30.

**S9. `obligation`: `evidence.verify` and countersigns.** D-E4b-8 (service
part), OB-28 and OB-49 in `verify_eep`. Tests: T31 to T33.

**S10. Substrate tests and parity.** Put the mailbox option for `RoymNode`
in a new sibling `crates/substrate/tests/common/roym_mailbox.rs` (reuse
`mailbox_world.rs`'s mailbox node builder; do not expand `common/roym.rs`
past 800 lines, P15). `roym_eep_demand_e2e.rs` and
`roym_eep_demand_mailbox_e2e.rs`; parity `dual_build_parity/demand.rs`.
Tests: T34 to T39.

**S11. Hub, demo, docs, close of part 1.** D-E4b-11, D-E4b-12, the method
shapes (point 2.2-12), the Test cells of every part 1 row in section 3.1,
the Deviations of section 2.3, AGENTS.md, the living docs of section 9 for
part 1, the backlog rows of section 8, sizes, `cargo xtask
check-duplication`, `check-lint-suppressions`, `check-file-lengths`
(lower a baseline when a gate reports an improvement), `mise run demo`, and
`mise run verify` in the background. Tests: T40 to T43. Under Q1 (a), this
is the end of E4b1: status.md gets an E4b1 row; push; open the PR.

### Part 2 (split, holdings, catch-up and forks)

**S12. `roym_core`: split rules.** `check_split_against`, the split limit
function (pure, by currency exponent). Tests: T44, T45.

**S13. `obligation`: catch-up and router retry code.** D-E4b-14 (`restore:latest`
in `settings`, P5), used by `acknowledge` first (its `versions`), then
`demand`. Also add the router retry-later change (P1, P20):
`CALL_RETRY_LATER_RPC_CODE`, `CallDedupGuard::settle` release,
`disposition_of` -> `Retry`, `handle_wire_invoke` mapping `retry-later` and
`rate-limited`, `dispatch.rs:299` parsing the guest JSON-RPC code,
`native.rs:46` returning `RpcError::Custom`, and `answer_receipt`
(`mailbox_pull/message.rs:238`) returning `Handled::NoAck`. Tests: T46 to
T48.

**S14. `obligation`: split.** D-E4b-13, `admit_request` shared with
`demand`. Tests: T49 to T52.

**S15. `obligation`: holdings and forks.** D-E4b-16, D-E4b-15. Tests: T53
to T56.

**S16. Substrate tests and parity.** `roym_eep_split_e2e.rs` (new): split
round trip, holdings after a holder data wipe (`RoymNode::stop(Some(..))`,
[roym.rs:642](../../../../crates/substrate/tests/common/roym.rs#L642)), a
catch-up after an issuer import of an older bundle. Parity
`dual_build_parity/split.rs`. Tests: T57 to T60.

**S17. Hub, docs, close.** "Ask to split", "Ask for my promises again", the
fork warning, the split-part cause words; Test cells of the part 2 rows; the
E4b Tasks box; Deviations; living docs; sizes; gates; `mise run verify`.
Under Q1 (a), this is the end of E4b2: `status.md` gets an E4b2 row; push;
open the PR. Tests: T61, T62.

## 7. Tests and checks

### 7.1 Tests

Each test must fail when its rule is reverted. Write the mutation in the
commit message ("Proof:"), as every M08E slice since E1 has done.

| Id | What | File | Rows |
| --- | --- | --- | --- |
| T1 | each record validator: valid; every field rule broken once; `answer_by_secs` off by one; a note of 513 bytes; an unknown field | `crates/roym_core/src/eep/requests/tests.rs` (new) | OB-47 |
| T2 | `check_ack` of a decline and of a version; a decline acknowledgement that names another issuer | `crates/roym_core/src/eep/tests.rs` | OB-15, OB-49 |
| T3 | `Answers::Demand` round trip; `validate` refuses a demand id without `rec_` | `crates/roym_core/src/transaction` tests | OB-18 |
| T4 | `price_check`: one case per price model, another currency, a variant above the "from" price, no variant on an intent with variants, two fulfilments, another `intent_id`, a change EEP beside one fulfilment | `eep/requests/tests.rs` | OB-19 |
| T5 | `no_answer_level` over every combination, and the OB-70 order | same | OB-23, OB-70 |
| T6 | `check_record`: one valid and one changed case per row (record, binding, method, place, signer, 24 hours, after `answer_by`) | `crates/roym_core/src/eep/evidence/tests.rs` (new) | OB-6, OB-55 |
| T7 | `handle_wire_invoke`: wire error → `Err`, local error → `Ok`, wire success → `Ok` | `crates/roym_core/src/dual_build` tests | — |
| T8 | parity: `wire_invoke_with` handles `Err`; an off-node refusal of a wire method answers `-32603` and the same refusal code parsed from the message in both builds | `crates/roym_web/tests/dual_build_parity/obligation.rs` | OB-31 |
| T9 | router: a tracked call delivered by the probe records `no-mailbox` for a record with none, and the mailbox DID for one with a mailbox | `crates/router/src/proxy/tests/tracked.rs` | OB-69 |
| T10 | host check: a valid proof, a wrong interface, a record with no mailbox, a record whose signature fails, a micro-second time read as seconds | the sandbox and native host tests, beside the `revocations` tests | OB-6 |
| T11 | parity: one proof through both builds gives the same facts | `crates/roym_web/tests/dual_build_parity/deposit_proofs.rs` (new) | OB-6 |
| T12 | `TestHost` returns what it was given | `crates/roym_core/src/testing/tests.rs` | — |
| T13 | `Countersign::from_deposit`: before, at and after `effective_from_secs`; `witness_key_good == false` returns `None`; witness equal to the master | `crates/signed_record/src/revocation/tests.rs` | OB-49 |
| T14 | a day counter survives an hour's cleanup and goes after a day; hour counters unchanged | `crates/roym_obligation/src/app/limits/tests.rs` | OB-59, OB-64 |
| T15 | the outbox index: written before the fence; an orphan kept a day, then deleted; rebuilt on import; `poll:` written before `sent:` so a fault after `sent:` keeps polling and cleans `pending:`; a sent row deletes its `pending:` entry | `crates/roym_obligation/src/app/drive/tests.rs`, `backup/tests.rs` | — |
| T16 | `demand.send`: not held, older version, closed, expired, offering of another owner, a want, unknown variant, `demand-open`; a `call-failed` demand lets a new one through | `crates/roym_obligation/src/app/demand/tests/send.rs` (new) | OB-47 |
| T17 | the queued call: deposit first, retry until `answer_by_secs`, key = record id | same | OB-17, OB-68 |
| T18 | polling a demand or a decline copies proofs (and for demands, the mailbox fact); `rejected(call_failed, unsigned)` → `call-failed`; a signed rejection → `undeliverable` | `drive/tests.rs` | OB-23, OB-51, OB-69 |
| T19 | the holder's derived states at, before and after `answer_by_secs`; `answered-late` | `demand/tests/send.rs` | OB-23 |
| T20 | the issuer's order: junk shape, repeat, pure-crypto verify-both and signer rule before EEP lookup (bad signature with unknown holder DID reads zero anchors on `TestHost` `revoked_keys`, P19; carried version signed by non-holder → error only), unknown EEP (error only, junk counted, no row, zero anchors), revocations after known EEP, the carried version differs from the stored one | `crates/roym_obligation/src/app/demand/tests/issuer.rs` (new) | OB-42 |
| T21 | each coded decline: `version-superseded`, `eep-closed`, `eep-expired`, `eep-claimed`, `demand-late`, `offering-withdrawn`; each signs one decline naming its demand and queues it to `reply_to`, not the caller | same | OB-11, OB-18, OB-32 |
| T22 | stored time: a demand stored before the expiry and collected after it is stored, not declined; the same for `answer_by_secs` | same | OB-54 |
| T23 | the decline cap: the sixth in a day is an error only; after the day edge a new one is signed | same | OB-59 |
| T24 | 101 junk calls in an hour from 101 caller DIDs: the 101st is `rate-limited` | same | OB-42 |
| T25 | a second demand while one is open stores nothing | same | OB-18 |
| T26 | `demand.decline` signs once with a reason and no code; a repeat signs nothing; the holder's `deliver` stores it only when it answers its own demand, and acknowledges it once; the issuer's `acknowledge` stores the decline's acknowledgement (`ackin:`) with no junk count | `demand/tests/issuer.rs`, `receive/tests.rs`, `wire/tests.rs` | OB-18, OB-43, OB-49 |
| T27 | `quote.set` with `demand`: opens `demand.conversation_address` and sets counterparty from the demand; neither or both of `enquiry_record_id` and `demand` is refused; revising a demand quote (`quote_id` given, sequence 2) checks `prior.request_record_id` and `prior.conversation` | `crates/roym_transaction/src/app/tests/eep/demand.rs` (new) | OB-18 |
| T28 | filing a demand quote in both directions: outgoing on issuer marks `quoted`; incoming on holder checks `counterparty_did == owner`, refuses mismatch, calls `demand.answered`, and keeps `price_check`; a refusal refuses the card; a fault defers it | same | OB-19 |
| T29 | a demand quote is never accepted on its own (the as-listed path ignores it) | same | OB-19 |
| T30 | backup: a quote row with `price_check` round trips | same | — |
| T31 | `evidence.verify` through `TestHost`: valid, each error code | `crates/roym_obligation/src/app/evidence/tests.rs` (new) | OB-6, OB-55 |
| T32 | a version signed with a compromised key verifies with an acknowledgement dated before the effective time, not after | `crates/roym_obligation/src/app/receive/tests.rs` | OB-28 |
| T33 | OB-49 for all three record types: a demand signed with a compromised key counts with a deposit countersign (without it, `demand.get` shows it); a decline signed with a compromised key counts with the holder's `ack:` row in `demand.get`; an acknowledgement signed with a compromised key counts with its deposit proof in `evidence.verify` | `evidence/tests.rs`, `demand/tests/send.rs` | OB-49 |
| T34 | two nodes: demand, quote that answers it, holder files it with the price check | `crates/substrate/tests/roym_eep_demand_e2e.rs` (new) | OB-18, OB-19, VX-16 |
| T35 | two nodes: a person's decline with a reason reaches the holder and is acknowledged | same | OB-18 |
| T36 | two nodes, no mailbox: the issuer is offline longer than the attempt budget (shorten the budget in the node config) and back before `answer_by_secs`; the demand arrives; once not back after the attempt budget, the demand stays pending with nothing delivered and `evidence.never_through = true` (`CouldNotReach` level proven in T5 and T19) | same | OB-68, VX-15 |
| T37 | three nodes: the issuer is offline behind its mailbox; the demand waits and is handled; a fourth identity's `evidence.verify` accepts the proof | `crates/substrate/tests/roym_eep_demand_mailbox_e2e.rs` (new) | OB-6, OB-17, VX-15 |
| T38 | three nodes: the issuer redeploys without its mailbox; the proof still verifies; the demand is delivered directly and reads `ReceivedNoProof`; once with the issuer kept offline, `demand.get` holds a stored proof, `evidence.stored_proof = true`, and no final or direct delivery (`StoredNeverCollected` level proven in T5 and T19) | same | OB-70 |
| T39 | parity: send, the issuer's handling and a coded decline in both builds | `crates/roym_web/tests/dual_build_parity/demand.rs` (new) | — |
| T40 | Hub: the offering page button shows only with a live EEP of that owner; the demand form sends the right input | `crates/roym_web/ui/src/shop/offering_page.test.ts` | — |
| T41 | Hub: "My requests" states, levels, reasons, no-mailbox warning, "Check proof" | `crates/roym_web/ui/src/screens/wallet.test.ts` | OB-23, OB-69 |
| T42 | Hub: "Requests to answer"; the quote prefill sets `terms.intent_id`, one fulfilment at the demanded amount, the EEP back line; revising a demand quote sends `demand: { record_id }`; decline with a reason | `wallet.test.ts`, `quote_form/quote_form.test.ts` | OB-19 |
| T43 | Hub: quote card price line; `decline-cap` sentence in `errors.test.ts`; Hindi screens and catalog | `cards/templates/templates.test.ts`, `i18n/errors.test.ts`, `i18n/hindi-screens.test.ts`, `catalog.test.ts` | OB-19 |
| T44 | `check_split_against`: sum, 2 and 16, 17, a part of 0 | `eep/requests/tests.rs` | OB-25 |
| T45 | split limits per exponent 0, 2, 3; the 64-EEP limit | same | OB-44 |
| T46 | catch-up rules 1 to 5, one case each; no restore row → `version-unknown` reading only `restore:latest` in `settings` (no `eeps` scan); `unknown` anchor → `retry-later` and no row; router: same idempotency key runs again after `CALL_RETRY_LATER_RPC_CODE`, WASM guest `retry-later` returns `CALL_RETRY_LATER_RPC_CODE` and retries, and `answer_receipt` returns `Handled::NoAck` for it | `crates/roym_obligation/src/app/catch_up/tests.rs` (new), `crates/router/src/call_dedup/tests.rs`, `crates/router/src/mailbox_pull/tests/messages.rs`, `crates/roym_web/tests/dual_build_parity/obligation.rs` | OB-29, VX-23 |
| T47 | catch-up through `acknowledge`'s `versions` and through a demand, before `eep-unknown` and `not-holder` | same | OB-53 |
| T48 | a version dated before the backup → `version-unknown`; after the restore → refused | same | OB-29 |
| T49 | split: one write; a repeat returns the same parts; a non-holder → error only; an expired EEP → `eep-expired` | `crates/roym_obligation/src/app/split/tests.rs` (new) | OB-11, OB-25 |
| T50 | split race with a claim: one wins | same | OB-25 |
| T51 | split answer in two `deliver` calls of at most 16 records; the holder stores and acknowledges every part | same | OB-25, OB-48 |
| T52 | split decline over a limit names the limit | same | OB-44 |
| T53 | holdings: the latest live versions only; once an hour; a signer with no live EEP → error only, no row | `crates/roym_obligation/src/app/holdings/tests.rs` (new) | OB-33, OB-58 |
| T54 | fork: a card with another record id for a stored `(eep_id, version)` makes a `fork:` row; `eep.fork-proof` accepts the pair and refuses two equal records or two issuers | `crates/roym_obligation/src/app/fork/tests.rs` (new) | OB-30, VX-24 |
| T55 | the holder's `receive` of a different v+1 stores a fork, not a repeat | `receive/tests.rs` | OB-30 |
| T56 | a catch-up that finds a newer own version records a fork | `catch_up/tests.rs` | OB-30 |
| T57 | two nodes: split round trip | `crates/substrate/tests/roym_eep_split_e2e.rs` (new) | OB-25, VX-18 |
| T58 | two nodes: holdings after the holder's data wipe | same | OB-33 |
| T59 | two nodes: the issuer imports an older bundle; the holder's acknowledgement catches it up | same | OB-29 |
| T60 | parity: split and holdings in both builds | `dual_build_parity/split.rs` (new) | — |
| T61 | Hub: "Ask to split" builds valid parts; "Ask for my promises again"; the fork warning | `wallet.test.ts` | — |
| T62 | Hub: Hindi screens and catalog for part 2 | `hindi-screens.test.ts`, `catalog.test.ts` | — |

### 7.2 Checks

- `mise run verify` (all gates, no `--skip`), in the background, at the end
  of each PR.
- `cargo dupes report` filtered to the changed files (AGENTS.md recipe). The
  demand and split admission share `admit_request`; the decline path is one
  helper; the poll is one `apply_status`.
- `cargo xtask check-duplication`, `check-lint-suppressions`,
  `check-file-lengths`; lower a baseline when a gate reports an improvement.
- `python3 .github/scripts/check-planning-refs.py`.
- `mise run build:roym` before any parity run.
- Component sizes and Hub sizes (section 7.4) in status.md, before and
  after.
- `mise run demo` for story 80.

### 7.3 How E4b avoids the kinds of findings in earlier reviews

| Earlier finding | What E4b does |
| --- | --- |
| A refused wire call read as `delivered` (E3 P3) | D-E4b-2 and T7, T8, T37 |
| Expensive work before cheap checks on a wire method (E0 R3, E3 R2) | the fixed order of D-E4b-4; T20 |
| Full scans on every drive run (E3 R7, R21; E4a R7) | the `outbox` index; demand rows read through the `eep_id` index; per-run bounds |
| An index written after its fence; orphan handling (E4a R10, R11) | D-E4b-9 copies `open_claims`; T15 |
| A cap on only one write path (E2b P5, P12) | one decline helper with the cap; one counter `bump` |
| A deferral with no time limit (E3 R30) | `defer_or_refuse` for a demand quote card |
| Swallowed errors, one fault aborting a sync (E3 R17, R18, R27, R28) | every sibling result matched; a `demand.answered` fault defers only that card |
| Ledger row before the effect (E3 P5) | `pending:` index before, `out:` with the fence; the demand row's `answer` after the stored record |
| Backup shapes and unknown row kinds (E3 R16, R25; E4a P13) | D-E4b-17, the round-trip test, the shape fixture |
| i18n keys unused or missing (E3 R26; E4a P8) | D-E4b-11's rule; T43, T62 |
| Stack overflow in parity (E3 R15) | the demand arm of the card filing is boxed like the EEP card arm; no new await chain inside the card arm beyond one sibling call |
| Size not planned (E4a CR4) | Q4 and section 7.4 |
| Harness misuse (E4a R2; E3 R20) | states are built through real calls (`demand.send`, the drive, the issuer handler), with the real owner DID |
| An unwired `tests.rs` (E4a R1) | each new `tests/<topic>.rs` is declared in its parent `tests.rs`; S11 runs `cargo nextest list` and checks the new names |
| Clock problems (E3 P1; E2a P2) | fixed clocks in service tests; the pkarr time divided by 1,000,000 in the host check and T10 |
| Wrong refusal shape between fake and real (E4a P15, P18) | every `obligation` refusal is the code in `error.message` (`refused`); the fake answers the same |
| Callers missed (E1 P6) | S0's greps and D-E4b-6's table |
| Hub lists not filtered (E4a R3) | the offering page button and "Requests to answer" filter by owner and by role |
| status.md evidence overwritten (E1 R12) | append, never replace; counts from `cargo nextest list` |

### 7.4 Size

**Components.** The base is E4a's "after" column in status.md:
`obligation` 1,032,714 bytes, `transaction` 3,182,393. Both gain record code,
so the limit is +15% per slice (Q4 (a)): `obligation` +154,907,
`transaction` +477,358. Every other component +40 KB.

Expected, under Q2 (a): part 1 `obligation` about +70 to +110 KB (four
record types, the demand handler, the views, the evidence check), part 2
about +50 to +80 KB; `transaction` part 1 about +10 to +20 KB (the demand
arm), part 2 none. Every other component under +2 KB (`roym_core`'s new
modules are linked only where used; `signed_record`'s constructor is small).
If part 1 measures over +120 KB for `obligation`, stop and tell the owner
before part 2.

**Hub.** Main script +5 KB `gzip -9` per PR, Hindi catalog +1 KB per PR. The
offering page change is in the shop chunk and the demand screens in the
wallet chunk. Part 1's Hindi growth is the largest risk: about 30 new
strings. Keep each short, and reuse existing ones (the EEP sentence, the
date and value formats). If the Hindi catalog passes +1 KB, move the level
explanations into one shared sentence with a parameter.

**Files near the limit** (lines on this base):

| File | Lines | Plan |
| --- | --- | --- |
| `crates/roym_transaction/src/app/quote_ops.rs` | 673 | the demand branch goes in `quote_ops/demand.rs` |
| `crates/roym_transaction/src/app/sync/cards.rs` | 193 | the demand arm in `sync/cards/demand.rs`, so the filing stays a table |
| `crates/roym_core/src/eep.rs` | 678 | only `pub mod requests; pub mod evidence;` and `check_ack` |
| `crates/roym_obligation/src/app/receive.rs` | 288 | the decline arm in `receive/decline.rs` |
| `crates/roym_obligation/src/app/drive.rs` | 333 | the demand poll in `drive/poll.rs` if it passes ~450 |
| `crates/roym_web/ui/src/quote_form/form.ts` | 835 | the demand prefill in `quote_form/demand.ts` |
| `crates/roym_web/ui/src/i18n/en.ftl`, `hi.ftl` | 1,302, 1,272 | not Rust; no line cap |
| `crates/roym_web/tests/dual_build_parity/obligation.rs` | 221 | new scenarios in new files |
| `crates/substrate/tests/common/roym.rs` | 776 | keep unchanged; put the mailbox option in `common/roym_mailbox.rs` (P15) |

## 8. Deferred backlog

Rows to add or change in [deferred-backlog.md](../../deferred-backlog.md):

- Move to "Recently resolved" when E4b1 merges: "A refused wire call reads
  as `delivered`" (Q3), "A tracked call's probe learns nothing" (Q7 (a)),
  "No guest can verify or read a service record" — its verify half (Q2 (a);
  the read half stays TBD), "`obligation` has no method-shape fixtures", "A
  Redeem button on a held EEP" (Q5 (a)).
- Move to "Recently resolved" when E4b2 merges: "A restored holder that
  lacks version v" (the holdings request), "`receive` of v+1 compares only
  the held key" (forks), and the E4b1 "A rate-limited wire call is not
  retried" row (closed by `CALL_RETRY_LATER_RPC_CODE`, P1).
- Keep, with a note: "How a holder learns the issuer's new obligation
  address after a restore" — target TBD (Q8 (a)).
- New (Q3 (a), E4b1 only): "A rate-limited wire call is not retried" — the
  router's call fence (`CallDedupGuard::settle`) records `CalleeError` under
  the idempotency key, so the refusal is final for that key; the holder may
  send a new demand; closed in E4b2 by `CALL_RETRY_LATER_RPC_CODE` (P1).
- New: "A catch-up with an unreadable anchor is not kept" (D-E4b-14) — the
  holder's own retry sends it again; target TBD, only if seen.
- New (Q6 (a)): "Demo story 80 shows no offline demand" — target TBD.
- Keep and extend the existing row "The issuer-writer does not check the
  counterparty's hold at `quote.set`" with "also a quote that answers a
  demand" (P17).

## 9. Living docs and the change docs at close-out

- **Obligations doc:** the E4b Tasks box (OB doc:1377), the Test cells of
  the OB rows in section 3.1, the E4b Deviations block, the front matter
  `demo:` (story 80, and 81 if split out).
- **Value exchange doc:** the Test cells of VX-15, VX-16 (part 1), VX-18,
  VX-23, VX-24 (part 2).
- **`system-architecture.md`:** `obligation`'s new local and built wire
  methods, the issuer-side outbox, the deposit-proof host function in
  `syneroym:signing`, the wire refusal rule.
- **`system-requirements-spec.md`:** the demand and decline under
  `[APP-ESC]`, if the EEP section already lists issue and redemption (check;
  else E5).
- **`roym-integrated-experience-spec.md`:** the demand screens, the offering
  page button.
- **`developer-guide.md`:** the new host function, if the guide lists host
  functions (check).
- **`traceability-matrix.md`:** the OB and VX rows E4b meets.
- **AGENTS.md architecture paragraph:** `demand` (part 1), `split` and
  `holdings` (part 2) are built; remove "answer `not-built` until they are
  built".

## 10. Exit criteria

For each PR (E4b1, then E4b2):

1. Every criterion of its part in section 3.1 has a test that passes, and its
   Test cell names the file.
2. `mise run verify` passes with all gates, no `--skip`.
3. E4b1: story 80 runs in `mise run demo` to the quote that answers the
   demand.
4. Component and Hub sizes are recorded and inside their limits.
5. The Deviations of section 2.3 are written; the change docs stay `draft`
   (E5 closes them).
6. The backlog rows of section 8 for that part are added or moved.
7. status.md has the row up to date, with tool names and evidence appended.

## 11. What E4b does not do

- No per-issuer limit, stated total, event log, statement part or row cleanup
  (E4c). Demands and declines make no `eep_log` entry yet.
- No transfer, endorsement, reissue to another holder or fork settlement
  (M08H).
- No reputation reading of "no answer" levels or declines (M08G).
- No guest read of a service record's current mailbox (the no-mailbox
  warning before an `eep-issue` and on the issuer's own wallet stay in the
  backlog).
- No stable obligation address across installations (Q8).
- In part 1, no retry code for a rate-limited wire call (Q3 (a); E4b2 adds
  `CALL_RETRY_LATER_RPC_CODE` for `retry-later` and `rate-limited`, P1).
- No change to the issue, claim, resolve or cancel paths of E3 and E4a.
