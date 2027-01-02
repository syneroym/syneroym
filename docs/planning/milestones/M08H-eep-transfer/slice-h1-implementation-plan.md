# M08H slice H1 — EEP transfer and reissue: implementation plan

**Reader:** the developer who builds this slice, and the reviewers of the plan and the code.

**Goal:** a person can give an EEP of somebody else to a third person. The issuer's node then signs
the EEP again in the name of the new holder. This also works when the issuer is offline at first.

Base: `main` at `68a65786`. The line numbers below are from that commit.
Branch: `feat/m08h-h1-eep-transfer`. Written 2027-01-01 by Claude Opus 5.6.

H1 is one plan with **two pull requests** ([task.md](task.md), section H1). **Part 1** is the records
and the `obligation` service. **Part 2** is the deal, the Hub and the demo story. Part 2 starts after
part 1 is merged, on a new branch from `main`.

## 0. Read first, and the rules

- `AGENTS.md`, all of it. The rules this slice touches most:
  - Functions have at most 100 lines. Match arms have about 10. Rust files have at most 800 lines.
    Section 7.4 lists the files that are close to a limit.
  - Imports: types by `use`, functions through their parent module.
  - Comments say why. They never name a plan, a slice, an `OB-` id, a question, a review finding or
    a size rule. Run `python3 .github/scripts/check-planning-refs.py`.
  - No fixed port number in any test.
  - The ratchet, demo, living-docs and deferred-backlog rules.
- [session-strategy.md](../../session-strategy.md), [task.md](task.md), [status.md](status.md).
- **The OB doc**: [roym-obligations/change.md](../../changes/roym-obligations/change.md). Read the
  section [Transfer to another person (M08H)](../../changes/roym-obligations/change.md#transfer-to-another-person-m08h)
  completely, before you write code. It has every record format, every table and every race. **This
  plan does not repeat them.** It says where each rule goes in the code, and what the section left
  open. When this plan and that section differ, section 2.3 lists the difference. Any other
  difference is a mistake in this plan: stop and ask.
- The other change docs, for the rows that H1 meets or edits:
  [VX](../../changes/roym-value-exchange/change.md) (the overview),
  [AG](../../changes/roym-agreements/change.md),
  [RP](../../changes/roym-reputation/change.md) and
  [MB](../../changes/service-mailbox/change.md) (the mailbox). H1 changes `RP-12` in RP in part 2: it only
  learns the new states of `eep-transfer` (Q5). H1 changes no rule in MB. MB was not in
  the list of change docs for this plan, but `task.md` names it for H1, so it was read too.

### Terms used in this plan

| Term | Meaning |
| --- | --- |
| **A, B, I** | The old holder, the new holder, the issuer of the EEP. |
| **v, v+1** | The version that A holds, and the next one. |
| **Endorsement** | A's signed record: "version v is now held by B". |
| **Reissue** | I's signed version v+1 that names B. |
| **Refusal** | I's signed record that it will not reissue, with one reason. |
| **Lock** | Rows on A's node. While the lock holds, A's node does not use version v for anything else. |
| **Take row** | The row on B's node for one endorsement that B received. |
| **Claim round** | The numbered rows on I's node that let only one use of a version win ([claim.rs:275](../../../../crates/roym_obligation/src/app/claim.rs#L275)). |
| **Drive** | The background run of a service. `obligation.drive` runs every 60 seconds and `transaction.drive` every 30 ([roym.toml](../../../../crates/roym_core/app/roym.toml)). |
| **Fence** | A row that can be created only once. Of two writers, one wins. |
| **Writer** | The party that wrote the quote. Its node signs the progress reports of the deal. |
| **Sibling call** | A call to another service of the same Roym installation. It never leaves the node. |

## 1. What H1 does, in one paragraph

**Part 1** adds three records (`eep-endorsement`, `eep-reissue-request`, `eep-reissue-refusal`) and
changes the `eep` record. `obligation` gets three pieces of work. A's side locks a version and signs
the endorsement. B's side takes the endorsement and sends the request. I's side answers the request
once, with a reissue or with a refusal, and survives a stop after every write. **Part 2** adds the
commitment kind `eep-transfer`. `transaction` starts the lock and the endorsement, and it follows the
answer. It keeps no copy of the records: it asks `obligation` on its own node. The Hub gets the line
in the quote form, the checks before Accept, and the states in the wallet and in the deal.

## How this is shown to an end user

After part 2. Part 1 alone shows an end user nothing new.

- You hold a promise from Carol for ₹300. Open **Wallet** and press **Give to someone**. Choose the
  chat with Bob, and choose the whole promise or a part of it.
- Bob sees the offer. It shows who made the promise, its value and its last day. Your Roym and Bob's
  Roym have checked Carol's signature. Bob can press **What is known about Carol** before he accepts.
- Bob presses **Accept**. Nobody has to do anything more. Your wallet says "On its way to Bob".
- Carol's computer can be off. When it comes back, her Roym signs the promise again with Bob's name.
- Bob's wallet then shows the promise, with "You got this from Alice". Your wallet says "Passed to
  Bob" and the day.
- If Carol's Roym refuses, both of you see why, in plain words. If you still hold the promise, the
  wallet says so.

For a developer:

- `cargo nextest run -p syneroym-roym-obligation reissue transfer` runs each rule on the three nodes'
  services (part 1).
- `cargo nextest run -p syneroym-substrate --test roym_eep_reissue_e2e` shows one real issuer node
  that signs a reissue for a stranger (part 1).
- `mise run demo` runs story 82: three nodes, and the issuer is off when the deal is made (part 2).

## 2. Points for the owner

### 2.1 Questions

The owner decided all five on 2027-01-01, each as recommended. Q5 came from the plan review. No
question is open.

**Q1. How large may `transaction` become?** You decided on 2027-01-01 that this plan sets the limit.

*The size today.* 4 458 276 bytes on `main`. The limit is 4 500 000, so 41 724 are left.

*What makes it large.* I built the component once more with function names and counted:

| Part of the code | Bytes | Share |
| --- | --- | --- |
| Reading and writing JSON (`serde`), made again for each record and input type | 1 916 038 | 45% |
| The component's own code. The largest: card filing (`sync`) 171 704, contact questions 150 707, publishing (`outcome_ops`) 145 525, backup 120 754 | 1 583 702 | 37% |
| Shared code of `roym_core` | 438 157 | 10% |
| The rest: standard library, signatures | 334 820 | 8% |

So each new *type* that `transaction` reads or writes costs about as much as the logic around it.

*What can move.* D-H1-15 keeps all transfer records and their checks in `obligation`. `transaction`
then needs one new answer type and no new collection. My guess is that this saves 60 to 100 KB. Of
the old code, nothing can move cheaply: card filing, backup and publishing all read the deal rows.

*What can shrink.* I also built it with the compiler setting `opt-level = "z"` in place of `"s"`.
`transaction` becomes 3 953 640 bytes (504 636 less, 11%) and `obligation` 1 914 560 (224 740 less).
It is one line in `Cargo.toml`. **The cost in speed is not measured.** (Both builds used the same code. My
build with `"s"` has the same code size as the one in `target/`, within 600 bytes.)

*Estimate.* Part 1: + 10 to 40 KB, from shared types only. Part 2: + 130 to 210 KB, for 700 to 1 000
lines at about 200 bytes a line (M08G's G4 part 1: 942 lines, 201 899 bytes). The high end of both parts
together is about 4 708 000.

- **(a) A new limit of 4 750 000, and a stop at 4 700 000 (recommended).** At the stop, the developer
  stops and asks. Measure after B3, B6 and B9. The setting `"z"` becomes a backlog row with these
  numbers. It is tried in a small change of its own, where its speed is measured.
- (b) Keep 4 500 000, and switch to `"z"` in part 2. It makes room at once. But the change touches the
  speed of every call, in the same pull request that adds the transfer.
- (c) Raise to 5 000 000. Then no stop warns in H1, and H2 and H3 use the room with no question.

**Decided 2027-01-01, owner:** (a).

**Q2. How much may `obligation` grow?** Open question 34 allows 15% for one slice without your yes.
Counted from the last accepted size (2 115 018), that is 2 432 270. Today it is 2 139 300. Part 1 adds
about 1 700 to 2 000 lines there. At 166 to 200 bytes a line, the component becomes **2 420 000 to
2 540 000**. So it can pass the limit.

- **(a) A limit of 2 600 000 for H1 (recommended).** That is 23% over the last accepted size.
  Measure after A6 and at the end. The size at the end of H1 becomes the new accepted size for the 15%
  rule.
- (b) Keep 2 432 270 and stop when it passes. The stop then comes in the middle of part 1, most likely
  at partial transfer.

**Decided 2027-01-01, owner:** (a).

**Changed 2027-01-02, owner:** the limit for H1 is 3 200 000. Part 1 measured 2 954 883 after the code
review fixes. The rest of (a) stays.

**Q3. What happens to B's payment when I refuses?** In H1, B's payment can wait for the transfer. The
rule that cancels such a payment (`transfer-not-done`, `OB-104`) is planned for H2. With only H1, B's
payment stays open after a refusal. After its end date it says "no confirmation", as if B had not
paid. B did nothing wrong.

- **(a) Move the rule for one transfer from H2 to H1 part 2 (recommended).** It is one more event in
  two state tables. It runs in the same step as `awaited-ended`, which H1 builds in any case. H2 keeps
  the tests for bundles. `OB-104` is then met in H1 for a commitment that names one transfer.
- (b) Leave it in H2. Then a wrong mark against B is possible until H2 is merged.
- (c) Let H1 refuse a payment that waits for a transfer. Then B must always pay first, and B carries
  all the risk.

**Decided 2027-01-01, owner:** (a).

**Q4. Who goes first when an EEP is paid with money?** The form must choose a default.

- **(a) The EEP first, then the payment (recommended).** B pays only after I has signed the EEP in B's
  name. The overview says that waiting fits most deals, and the OB doc gives one more reason: only a
  reissue shows that the version was real. The form says to A: "You give first. Bob pays after he holds
  it."
- (b) The payment first. It is safer for A. But B can lose the money when I refuses.
- (c) No default. The person must choose each time.

In each case the person can change the order in the form, and the form says who carries the risk.

**Decided 2027-01-01, owner:** (a).

**Q5. May the quote's writer say "not received" about a transfer?** An earlier text of this plan
gave the writer a special rule: no "not received" for `endorsed`, `reissued`, `refused`, or
`ended-unconfirmed` with `no-answer-seen`.

- **(a) No special rule (recommended).** The new states follow the rules of today: `endorsed` like
  `promised`, `reissued` like `fulfilled`, `refused` like `cancelled`, and `ended-unconfirmed` with
  any reason. So the writer can still not list `reissued` or `refused`. The writer can list a
  transfer that had no answer, and an `endorsed` one when rule (c) of `RP-12` holds. It is true that
  B got nothing, and a dispute is not a failure of either party.
- (b) Keep the special rule. It protects an A who did nothing wrong, but only when B is the writer.
  When A is the writer, the special rule does not stop B.

The cost of (a): A's item can show as disputed although A did nothing wrong.

**Decided 2027-01-01, owner:** (a).

### 2.2 Points found while reading the code

None of these needs an answer. Each one changes what the developer must do.

1. **A refused confirm would sign a false record.** After the deal is formed, the counterparty's node
   confirms its holds. Any refusal makes it sign a `commitment-failure`
   ([confirm.rs:148](../../../../crates/roym_transaction/src/app/sync/confirm.rs#L148)). For a transfer
   no such record may exist. So the confirm of a transfer makes no call and always answers "confirmed"
   (D-H1-17).
2. **Two functions do not warn when a new kind is missing.** `hold_owner` and `failure_rule` use `if`
   and `else`, not a full `match`
   ([commitment_failure.rs:67](../../../../crates/roym_core/src/commitment_failure.rs#L67)).
   `failure_rule` calls `hold_owner`. So giving A a hold also makes A a signer of failures. Five more
   places filter with `kind != EepReturn` or `== EepReturn`. B2 lists all of them.
3. **The design's answer table misses one case.** Version v+1 names *this* endorsement, but the row
   `answer:` is gone. This happens after I restores a backup and learns v+1 from B (catch-up). With the
   table as written, no row fits. D-H1-7 adds the row: send v+1 again.
4. **One lock row is not enough.** The design keeps the endorsement in the lock row. Two runs at one
   time could then each sign an endorsement of one version. That is a double spend by an honest A.
   D-H1-4 stores the endorsement by `create`, so the second one is never sent.
5. **One queue key cannot carry two calls.** The design says that the key of the call is the request's
   record id. It also says that B sends the same request again in a new call, with its first deposit
   proof. The queue drops a second call with the same key
   ([proxy_outbox.rs:320](../../../../crates/router/src/proxy_outbox.rs#L320)). D-H1-10 numbers the keys.
6. **Two criteria of part 1 have a piece in part 2.** `OB-98`: finding A's own card in the chat is work
   of `transaction`. `OB-116`: A sends the version to B as a card. Part 1 builds and tests the service
   half, part 2 the other half.
7. **A may not use the EEP for a long time when B's node is silent.** A accepts B's offer, and B's node
   never answers. The lock then holds until 30 days after the offer's end, as a claim does today
   ([hooks.rs:431](../../../../crates/roym_transaction/src/app/hooks.rs#L431)). A shorter time is not
   safe: B's half can still arrive, and A would then have to give an EEP that it used. The wallet shows
   the last day.
8. **The daily limit can cost days when I has no mailbox.** The sixth reissue of one EEP in a day gets
   `retry-later`, and nothing is stored. With a mailbox, the message keeps its first time. Without one,
   the time of the first try is lost, so an EEP that ends on that day can end as `eep-expired`. Five
   transfers of one EEP in one day, on its last day, with no mailbox, is very rare. It becomes a known
   limit in the OB doc.
9. **Old EEPs of test installations stop working with deals that name an exchange.** Their version 1
   has no `home_exchange`. The product is not released, so there is no migration.

### 2.3 Deviations from the design

Write them into the OB doc, section "Deviations", in the part that builds them.

| # | The design says | This plan does | Why |
| --- | --- | --- | --- |
| 1 | The lock row later holds the endorsement | Its own row `lockuse:`, made by `create` (D-H1-4) | 2.2, point 4 |
| 2 | The answer table has ten rows | One more row, before `double-spend` (D-H1-7) | 2.2, point 3 |
| 3 | I stores the signed refusal in the row with the facts | In its own row `refsig:`, made by `create` (D-H1-8) | two runs at one time must not sign two refusals |
| 4 | The key of the call is the request's record id | `<record id>:<n>` (D-H1-10) | 2.2, point 5 |
| 5 | B's running time is kept in a row for each commitment | One clock for the node, and one start mark for each late commitment (D-H1-20) | the drive visits at most 8 chats a run, so a count for each commitment would be too low |
| 6 | `transfer-not-done` is H2 | H1 part 2, for one transfer | Q3 |
| 7 | I changes the row `answer:` when the end date passed before the signature | Also a fence row `done:` (D-H1-8) | two runs at one time must not reissue and refuse |
| 8 | An `eep-return` beside a transfer is not described | The holder gets the returned EEP back when the transfer did not end `reissued` (D-H1-19) | the code needs an answer for the new kind |
| 9 | `not_received` accepts a `refused` commitment only when A gave one EEP to two people | H1 part 2 treats it like `cancelled`, so a publisher that is not the writer can list it with no such proof. H3 closes this with `OB-113`. It must keep that a writer cannot block "not received" by writing `refused` | H1 publishes no record that can show that A gave one EEP to two people |

## 3. What H1 meets

### 3.1 Criteria, per change doc

Write each test name only in the doc that owns the row.

| Doc | Criterion | Part | How |
| --- | --- | --- | --- |
| OB | `OB-74`, `OB-81`, `OB-83`, `OB-84`, `OB-88`, `OB-94` | 1 | D-H1-6 to D-H1-9; T5, T6, T7 |
| OB | `OB-75`, `OB-125` (H1 part) | 1 | D-H1-1, D-H1-2; T1, T3 |
| OB | `OB-76`, `OB-77` | 1 | D-H1-5, D-H1-11; T9, T10 |
| OB | `OB-78`, `OB-98` (service half), `OB-115`, `OB-116` (service half) | 1 | D-H1-4, D-H1-10; T8 |
| OB | `OB-79`, `OB-86`, `OB-87`, `OB-117` | 1 | D-H1-7, D-H1-8; T6 |
| OB | `OB-80` | 1 | D-H1-3; T2 |
| OB | `OB-85` | 1 | D-H1-9; T7 |
| OB | `OB-93` (records and service) | 1 | D-H1-12; T11 |
| OB | `OB-95`, `OB-121`, `OB-124` | 1 | D-H1-13, D-H1-7, D-H1-14; T12, T6, T13 |
| OB | `OB-96`, `OB-119` (records and service) | 1 | D-H1-2; T4 |
| OB | `OB-97`, `OB-118` | 1 | D-H1-14; T14, T13 |
| OB | `OB-72`, `OB-73` | 2 | T24, T25 |
| OB | `OB-82`, `OB-89`, `OB-90`, `OB-91`, `OB-92`, `OB-120` | 2 | D-H1-16 to D-H1-20; T17 to T22 |
| OB | `OB-99`, `OB-100`, the warnings of `OB-96` and `OB-119` | 2 | D-H1-21, D-H1-22; T23 |
| OB | `OB-101` | rows in 1, screen in 2 | T15, T24 |
| OB | `OB-103` for one transfer | count in 1, notice in 2 | T10, T23 |
| OB | `OB-104` for one transfer | 2 | D-H1-16; T18 |
| OB | The multi-node runs of `OB-79`, `OB-93`, `OB-116`; the release by the deal in `OB-115` | 2 | T24, T20 |
| VX | `VX-25` to `VX-28` | 2 | through the OB rows above |
| VX | `VX-19` for one transfer | 2 | through `OB-103` |
| AG | `AG-26`, and `AG-4` for `eep-transfer` | 2 | `OB-82`, `OB-89`, `OB-91` |

`VX-29` and the open part of `VX-24` stay open for H2. RP: `RP-12` gets the new states of `eep-transfer`
(part 2, B2 and B10), with no new rule (Q5). MB: no row is met or changed.

### 3.2 Schema and record versions

- Three new record types at version 1: `eep-endorsement`, `eep-reissue-request`, `eep-reissue-refusal`.
  The record `eep` and the two requests change in place at version 1.
- Two new card types in part 2: `eep-endorsement` 1 and `eep-reissue-refusal` 1.
- No new collection in `obligation` and in `transaction`. New rows use new id prefixes in `held`,
  `eeps` and `outbox`. So no schema version changes. Check this against how each service declares its
  indexes: no new index is needed.
- No migration (2.2, point 9).

## 4. Behaviour-change audit

Everything that is not in this table stays the same.

| # | Part | What changes | Who notices |
| --- | --- | --- | --- |
| 1 | 1 | New wire method `obligation.reissue`, `VerifiedOnly`. The wire table grows from five entries to six ([api.rs:39](../../../../crates/roym_obligation/src/api.rs#L39)). | every node that can reach an issuer |
| 2 | 1 | Every `eep` version has `home_exchange`. A version 1 whose value is not the deal's is refused by the holder's node and by the writer. | holders and writers of `eep-issue` deals |
| 3 | 1 | The causes `transferred`, and `split` with an `endorsement`, are accepted. Before, they were refused ([eep.rs:277](../../../../crates/roym_core/src/eep.rs#L277), [eep.rs:357](../../../../crates/roym_core/src/eep.rs#L357)). | every reader of an EEP, also an exchange |
| 4 | 1 | `eep-split-request` loses two fields that were always null. An old request with them is refused. | nobody today |
| 5 | 1 | `eep-holdings-request` has `versions`. I also answers for versions that it has passed on, and it can sign a decline `version-unknown`. | holders that ask for their EEPs |
| 6 | 1 | A split part that answers a holdings request is stored. Before, it was dropped. | a holder that lost its rows |
| 7 | 1 | A demand or a split request with a version that is not I's stored one: I records the fork and signs `version-unknown`. Before: the error `eep-invalid` ([wire_request.rs:209](../../../../crates/roym_obligation/src/app/wire_request.rs#L209)). | a holder of one side of a fork |
| 8 | 1 | Every reader of held rows skips a version that names another holder. Today no such row exists. | nobody until a transfer happens |
| 9 | 1 | A demand, a split request, a return and an endorsement are refused with `eep-being-passed` while a lock holds. | A |
| 10 | 1 | The node compares a demand quote with the version's own `home_exchange`. The words "your node cannot check the exchange" go away for a split part. | holders of a split part |
| 11 | 1 | After an import, `obligation` asks each issuer about its EEPs by itself. | a person who restores; each issuer gets one request |
| 12 | 2 | The kind `eep-transfer` with its states and reasons. A quote with it was refused before. | both parties; older nodes refuse the quote |
| 13 | 2 | Track ends change for a deal that has an `eep-transfer`. Deals without one keep their ends. | both parties |
| 14 | 2 | `after` decides when A endorses. For every other kind it is still only shown. It also cancels a payment when its transfer did not succeed. | both parties |
| 15 | 2 | `agreement.cancel` can answer `eep-transfer-started`. | a writer |
| 16 | 2 | New routed methods: `transfer.ask-again`, and `eep.double-spend-proof` through the prefix `eep.`. All others of 6.0 stay local. | the Hub |
| 17 | 2 | `limit.check` adds EEPs that are on their way in. | B |
| 18 | 2 | Words for the new states in every screen that shows how a commitment ended, also for shown and published deals. | readers of a record |

**Callers that do not change.** `roymctl` names no EEP method: it only deploys the services and makes
backups. `catalog`, `conversation`, `inbox`, `membership`, `profile` and `scheduling` need no code.
`exchange` is built again, because it checks deals with the shared code of `roym_core`. It publishes
nothing new about transfers: a transfer's records are refused there as `eep-record-unrelated` until H3
([eep_records.rs:86](../../../../crates/roym_core/src/reputation/eep_records.rs#L86)).

## 5. Decisions this plan makes

### Part 1

**D-H1-1. Where the record code goes.** `crates/roym_core/src/eep.rs` has 700 lines, so new code goes
beside it.

- `eep/transfer.rs`: the three payloads, their constants, the checks and the pure time rules.
- `eep/chain.rs`: `check_chain_step` moves here from
  [eep.rs:608](../../../../crates/roym_core/src/eep.rs#L608) and then decides by cause. Move first, in a
  commit with no other change.
- `eep/double_spend.rs`: the proof of D-H1-3.
- `method/obligation/transfer.rs`: the inputs and outputs of the new methods.

```rust
pub const MAX_ENDORSEMENT_LIFE_SECS: u64 = 30 * 24 * 60 * 60;
pub const ENDORSEMENT_GRACE_SECS: u64 = 24 * 60 * 60;
pub const LATE_REQUEST_WAIT_SECS: u64 = 7 * 24 * 60 * 60;
pub const MAX_AFTER_REFUSALS: usize = 8;

pub enum RefusalReason { DoubleSpend, EepClaimed, EepExpired, EepNotTransferable,
                         EndorsementEnded, VersionUnknown }
impl RefusalReason { pub const fn is_allowed(self) -> bool }   // true for the first four

pub fn check_endorsement(p: &EepEndorsementPayload, env: &VerifiedRecord,
                         version: &VerifiedRecord) -> Result<(), EepError>;
pub fn check_reissue_request(p: &EepReissueRequestPayload, env: &VerifiedRecord,
                             endorsement: &VerifiedRecord) -> Result<(), EepError>;
pub fn check_refusal(p: &EepReissueRefusalPayload, env: &VerifiedRecord) -> Result<(), EepError>;

/// Whether `refusal` is an answer to this endorsement.
pub fn refusal_answers(refusal: &EepReissueRefusalPayload, endorsement_id: &str) -> bool;
/// The one end date that both parties can compute. None when no time is left.
pub fn endorsement_end(signed_at_secs: u64, track_end_secs: u64) -> Option<u64>;
/// The expiry of v+1, from the old expiry, the arrival and the signing time.
pub fn reissued_expiry(expires_at_secs: u64, arrived_at_secs: u64, signed_at_secs: u64) -> u64;
```

`refusal_answers` is true when the refusal names the endorsement. It is also true when the refusal is
for the version (`endorsement: null`), except for the endorsement in its `used_by`.

**D-H1-2. The `eep` record.** `EepPayload` gets `home_exchange: Option<String>`. `Cause` gets
`Transferred { endorsement: String }`, and `Split` gets `endorsement: Option<String>`. `IssueFacts` and
`IssueInput` get `home_exchange`. `check_issued_version` compares it, also when one side is `null`, with
the new error code `home-exchange-mismatch`.

The chain rule by cause:

| Cause of the next version | Holder | Expiry | Everything else |
| --- | --- | --- | --- |
| `transferred` | must change, and is not I | the same, or at most 30 days and 60 seconds later | the same |
| `split` with an endorsement | the same | as above | the same. Exactly two parts. Part 1 names another holder, part 2 names A. |
| all others | the same | as today | the same |

`home_exchange` never changes in a chain. A part copies it from the closing version.

*Comparing a demand quote.* The holder's `demand.get` answer already has `issued_in`
([demand.rs:283](../../../../crates/roym_obligation/src/app/demand.rs#L283)). Add
`version_home: Option<VersionHome { home_exchange: Option<String> }>`. It is `None` only when the node
holds no such version. `quote_ops/issuing_home.rs` uses it first, and the deal row only when it is
`None`.

**D-H1-3. The double-spend proof.** One pure function, with the four rules of the OB doc:

```rust
pub struct Signed<'a> { pub envelope: &'a str, pub record: &'a VerifiedRecord }
pub fn double_spend(a: &Signed<'_>, b: &Signed<'_>, refusals: &[Signed<'_>],
                    used: Option<&Signed<'_>>) -> Result<(), DoubleSpendError>;
```

`DoubleSpendError` has the codes `not-endorsements`, `same-record`, `not-one-version`,
`refusal-missing`, `answered-before` and `not-at-one-time`. The local method `eep.double-spend-proof`
verifies the records with their keys, and then calls it. Its model is `fork::proof`
([fork.rs:25](../../../../crates/roym_obligation/src/app/fork.rs#L25)). H3 calls the same function in
`exchange`.

*Countersigns.* `stored_countersigns`
([records.rs:93](../../../../crates/roym_obligation/src/app/records.rs#L93)) finds only
acknowledgements. Add: a reissue request by another person than A, and I's version or refusal that names
the endorsement. A deposit time comes through `Countersign::from_deposit`. For that,
`EvidenceRow` ([evidence.rs:29](../../../../crates/roym_core/src/eep/evidence.rs#L29)) gets
`ReissueRequest`. Its binding is version v. Its signer is `to_did` or `from_did` of the endorsement in
the same call, not the holder of the version.

**D-H1-4. A's lock.** All rows are in `held`. `<n>` is the round, from 1.

| Row | Made by | Holds |
| --- | --- | --- |
| `lock:<id>:<v>:<n>` | `create` | agreement, commitment, B, part, the refusals of earlier rounds, time |
| `lockuse:<id>:<v>:<n>` | `create` | **either** the signed endorsement with its end date, **or** `freed` with a reason |
| `lockfree:<id>:<v>:<n>` | `create` | why the lock ended after an endorsement |
| `lockanswer:<id>:<v>:<n>` | `create` | I's answer: a version, or a refusal |

```text
lock holds  =  lock: exists, lockuse: is not "freed", and lockfree: does not exist
```

`lockuse:` is the fence between "sign the endorsement" and "the deal is over". Only one of them can win.
When `endorse` loses against another `endorse`, it returns the stored record, and it never sends its own.

The refusals of earlier rounds come from `lockanswer:` of those rounds. So nothing else has to remember
them. `transfer-check` and `transfer-lock` share one function:

```rust
pub(crate) async fn usable_for_transfer<H: AppHost>(host: &H, want: &TransferTarget, now: u64)
    -> Reply<Usable>;   // or a coded error
```

It refuses with: `eep-not-held`, `version-superseded`, `eep-expired`, `eep-not-transferable`,
`eep-being-passed`, `eep-in-use` (an open demand, split request or return), `quote-misses-refusal`,
`ask-issuer-first`. The code `eep-in-use` is new, and the OB doc does not name it. Add it there.

*An unfinished return.* `obligation` on A's node cannot see it today. So `held` gets the row
`returning:<id>:<v>:<agreement>`.

- `HeldCheckInput` gets the optional field `for_deal: { agreement, commitment_id, quote_expires_at_secs }`.
  With it, `held-check` writes the row. Without it (a quote is only being made), no row is written.
- `transaction` passes `for_deal` at the two places where a deal takes its holds: the counterparty's
  acceptance, and the writer's decision. The call belongs in `hooks.rs`, not in `decide.rs`.
- The row ends when a newer version arrives, when the deal ends with no newer version
  (`obligation.transfer-unlock` with the same agreement), or 30 days after the quote's end.
- **A transfer and a return at one time.** Each side writes its own row first and then reads the row of the
  other. So at least one of them sees the other and stops. Both may stop. That is safe. A lock that stops in
  this way is freed.

This needs `transaction` code, so it is built in part 2 (B3). Part 1 builds and tests the service side.

*Other uses while a lock holds.* `demand::send`, `split::request` and `receive::held_check_at` call
`lock::holds(host, eep_id, version)` first, and refuse with `eep-being-passed`.

**D-H1-5. B's take row.** `take:<endorsement>` in `held`, made by one `create` with the signed request
in it. A second `take` of the same endorsement returns the stored row. It keeps: the endorsement, v, the
refusals, the agreement, the commitment, the request, the sends, the first deposit proof, I's answer,
and for a partial transfer the closing version.

**D-H1-6. I's admission.** A new file `reissue/admit.rs`. It does not use `RequestSpec`, because there
the signer must be the version's holder
([wire_request.rs:169](../../../../crates/roym_obligation/src/app/wire_request.rs#L169)). It uses the
same smaller functions: `load_versions`, `try_catch_up`, the fork check, `wire::junk`. The order is
steps 1 to 4 of the OB doc.

The arrival is the earliest of: the mailbox's stored time of this call, the time of a direct call, and a
good `first_deposit`. A bad proof is ignored. It is not an error.

**D-H1-7. I's answer is one pure function.** The handler reads the facts, and this function decides:

```rust
pub(crate) struct ReissueFacts<'a> {
    pub(crate) endorsement_id: &'a str,
    pub(crate) version: u32,
    pub(crate) latest: Option<u32>,
    pub(crate) next: Option<NextVersion<'a>>,  // the version after v: its record id and cause
    pub(crate) round: RoundState,              // Free { next } | Return { agreement } | Other
    pub(crate) transferable: bool,
    pub(crate) valid_until_secs: u64,
    pub(crate) expires_at_secs: u64,
    pub(crate) arrived_at_secs: u64,
    pub(crate) now: u64,
}
pub(crate) enum Decision {
    SendAgain,                                       // v+1 answers this endorsement
    RefuseVersion { reason: RefusalReason, used_by: UsedBy },
    RefuseEndorsement { reason: RefusalReason, used_by: Option<UsedBy> },
    RetryLater,
    Late,
    Reissue { round: u32 },
}
pub(crate) fn decide(f: &ReissueFacts<'_>) -> Decision;
```

The order is the table of the OB doc, with one new row **before** `double-spend`: "the version after v
names this endorsement" gives `SendAgain`. The daily limit is checked after `decide`, and only for
`Reissue`.

*Which kind of round.* `ClaimRow` gets `purpose: ClaimPurpose { Return, Split, Transfer }` with the
default `Return`. Today a split is known only by the word in `commitment_id`
([split.rs:295](../../../../crates/roym_obligation/src/app/split.rs#L295)). A reissue round gets no row
in `open_claims`, as a split. So `lapse_claims` never frees it.

Two readers of claim rounds check `purpose` so a pending reissue does not look like a redemption:

- `ledger.rs` ([ledger.rs:140](../../../../crates/roym_obligation/src/app/ledger.rs#L140)) and `views.rs`
  ([views.rs:73](../../../../crates/roym_obligation/src/app/views.rs#L73),
  [views.rs:123](../../../../crates/roym_obligation/src/app/views.rs#L123)): keep `Transfer` apart from
  `Return`, so I's wallet shows that the EEP is being passed, not redeemed.
- `coded_version_check` ([wire_request.rs:315](../../../../crates/roym_obligation/src/app/wire_request.rs#L315)):
  when the active round's `purpose` is `Transfer`, answer `retry-later` instead of declining with
  `eep-claimed`.

*The limits.* `day:reissue:<id>` (5) and `day:refusal:<id>:<v>` (5) use `limits::bump`, as
`take_decline_day` does ([limits.rs:77](../../../../crates/roym_obligation/src/app/limits.rs#L77)). When
I signs a partial transfer, it writes the parent's count of that day to both parts.

**D-H1-8. The rule for every signature: a signed record is stored by `create`, never by `put`.** Two
runs can sign the same thing at one time. Then only the first stored one may be sent.

| I's rows in `eeps` | Made by | Holds |
| --- | --- | --- |
| `answer:<endorsement>` | `create` | reissue or refusal, the facts, the arrival, the two addresses |
| `pendreissue:<endorsement>` | the same `create` | the request, v, the endorsement and the round |
| `refusal:<id>:<v>` | `create` | the reason and the facts of a refusal for the version |
| `refsig:<refusal row id>` | `create` | the signed refusal |
| `late:<endorsement>` | `create` | a late request and its time |
| `done:<endorsement>` | `create` | `reissued` or `ended`: how a pending reissue ended |
| `ver:<id>:<v+1>`, `confirmed:…`, `out:…` | one `create` | the reissue |

The index rows in `outbox` are written **before** the rows they point to, because two collections are
never one step. This is the built pattern
([split.rs:285](../../../../crates/roym_obligation/src/app/split.rs#L285)). The drive drops an index row
that points to nothing, after its waiting time.

*Why `done:`.* A pending reissue can end in two ways: the drive signs v+1, or the end date has passed and
the drive frees the round. Two runs with a small difference in time could do one each. Then I would have
v+1 and also a signed `endorsement-ended`. So both steps put `done:<endorsement>` into their one `create`,
and only one of them wins. The loser reads again.

*A clash never ends with silence.* After a clash the handler reads the facts again and calls `decide`
again, at most three times, and then answers `retry-later`. `handle_split_clash` can leave a request
with no answer. Do not copy it.

*Sending again.* `hour:answer:<endorsement>:<hash of the address>` with a limit of 1. Over the limit, the
direct reply is still `{}`. For every send of an answer or a stored refusal (the first send and each
later one), build each chunk's key as `<request record id>:<send time>:<address number>:<chunk>` (in
place of `<request record id>:<chunk>` at
[wire.rs:56](../../../../crates/roym_obligation/src/app/wire.rs#L56)). Do not store a send number;
use the current time in seconds when creating the `out:` rows. The hourly limit makes the time new on
each repeat, also for a stored refusal of a version sent to a later loser with no `answer:` row. Give
the request's `reply_to` address number `0`, and the endorsement's `reply_to` address number `1` when
it differs. When both addresses are equal, write one set of rows (address `0` only) so `create` never
gets duplicate `out:` row ids ([store.rs:548](../../../../crates/roym_obligation/src/app/store.rs#L548)).
Update `deliver_chunks` ([wire.rs:44](../../../../crates/roym_obligation/src/app/wire.rs#L44)) to take
the send time and address number as inputs. Also include the send time and address number in each
chunk's delivery send row id (in place of `reqsend:<request>:<chunk>` at
[split.rs:471](../../../../crates/roym_obligation/src/app/split.rs#L471)), so two addresses or a
later send never collide in `create`. This avoids collisions in the `out:` row, the send row, the
`sent:` row, and the receiver fence.

**D-H1-9. The drive.** `drive.rs` has 714 lines. New work goes into `drive/transfer.rs`, with one call
from `drive_at`. In each run, in this order, and each with its own small limit and with an error in one
row that does not stop the others:

1. `late:` rows that are 7 days old: make the `answer:` row for `eep-expired`, or delete `late:` when an
   answer exists.
2. Refusals with no `refsig:`: sign, then one `create` of `refsig:` and the `out:` rows.
3. `pendreissue:` rows: check the end date, sign, store (steps 2 to 4 of the OB doc).
4. A's and B's rows: the next send, and the locks that must end.

`drive::HolderSendRow` ([drive.rs:378](../../../../crates/roym_obligation/src/app/drive.rs#L378)) is
implemented for the take row and for A's own request. `cleanup.rs` must learn every new send row.
Without this, it deletes their `out:` and `sent:` rows as orphans. It also gets the keep rule for
refusals.

**D-H1-10. The request: one signed record, several calls.** B sends the request in call 1 with the key
`<request id>:1`. Each call lives for `min(7 days, until valid_until_secs)`. Make the next call at
once only after `given-up` or `status-lost` ([drive.rs:283](../../../../crates/roym_obligation/src/app/drive.rs#L283))
when no answer is there, with `first_deposit` = the first deposit proof it has. After `delivered`,
`call-failed` ([outbox_forwarding.rs:273](../../../../crates/router/src/proxy/outbox_forwarding.rs#L273)),
or `undeliverable` ([outbox_parked.rs:242](../../../../crates/router/src/proxy/outbox_parked.rs#L242)),
wait 7 days (as A's own request does) before making the next call, because each of those means I was
reached. At most 5 calls fit in 30 days. The same code sends A's own request, 7 days after A's
endorsement. "Ask again" signs a new request and starts at call 1, at most once an hour. I's answers
use send time and address number per D-H1-8.

`wire::check_request_size` allows 48 KiB. A request with 8 refusals and a deposit proof may come close.
T5 prints the real size. When a call is too large, the node sends it with no proof.

**D-H1-11. Who holds what.** `HeldRow` gets `holder_did`. One function decides, and every reader uses it:

```rust
impl HeldRow { pub(crate) fn is_mine(&self, me: &str) -> bool }
```

The readers: `latest_held_live` ([receive.rs:41](../../../../crates/roym_obligation/src/app/receive.rs#L41)),
`held_check_at`, `views::list`, `views::get`, `demand::send`, `split::request`, `holding_limit::check_at`
and `list_at`, `holdings::request`, `eeplog::derive_holder_entries`, `statement_part`, and `ledger`.
`latest_held_live` must look at the newest version first. If that one names B, the EEP is not held, also
when an older row names A.

Nobody acknowledges a version that names another person. Today `store_held_and_ack` and `deliver_store`
always make an acknowledgement in the name of the version's holder
([receive.rs:144](../../../../crates/roym_obligation/src/app/receive.rs#L144),
[receive.rs:375](../../../../crates/roym_obligation/src/app/receive.rs#L375)).

**D-H1-12. Partial transfer uses the split's own steps.** `build_split_rows`
([split.rs:440](../../../../crates/roym_obligation/src/app/split.rs#L440)) takes the holders of the parts
and the list of deliveries as inputs. Then both the split and the partial transfer call it. Part 1 is B's,
part 2 is A's. B gets the closing version and part 1. A gets the closing version and both parts. Each
delivery is one call, with the closing version first.

Acceptance is in the new file `receive/transfer.rs`:

1. A closing version or a `transferred` version is taken when its endorsement is in a take row or in a
   `lockuse:` row, and it is the next version after v.
2. A part is taken when its closing version was taken in that way, and the closing version's list has
   this part with this value and holder.
3. A refusal is taken when `refusal_answers` is true for such a row.
4. Anything else goes on to the rules of today.

`obligation.receive` and `obligation.deliver` both call it. So a card from A (`OB-116`) and a delivery
from I follow one rule.

**D-H1-13. A fork in a demand or a split request.** In `verify_revocations_and_stored`, when the stored
version has another record id than the sent one: first check the sent version with its keys, then record
the fork with `check_issuer_fork_verified`
([fork.rs:130](../../../../crates/roym_obligation/src/app/fork.rs#L130)), then answer with the signed
decline `version-unknown`. A reissue request gets the refusal `version-unknown`. Both use the limit of 5
declines a day. An acknowledgement gets no signed answer, as the criterion says.

**D-H1-14. Restore, and the holdings request.**

- The request names up to 64 versions. I's answer has three kinds of entry, and each one is taken on its
  own: a version that is still the latest, the version after it (with the parts that name the holder), or
  the decline `version-unknown`.
- In `holdings.rs` ([holdings.rs:132](../../../../crates/roym_obligation/src/app/holdings.rs#L132)), I
  answers `eep-unknown` only when I knows no version of the requester at all, not when
  `live_latest_held_versions` is empty.
- In `receive/decline.rs` ([decline.rs:20](../../../../crates/roym_obligation/src/app/receive/decline.rs#L20)),
  A's node also accepts an `eep-decline` that answers a holdings request (not only a demand or a split
  request), and stores I's word in `asked:<id>:<v>`.
- A's node stores I's word in `asked:<id>:<v>` with the time. `usable_for_transfer` refuses with
  `ask-issuer-first` when a `restore:` row exists, v was signed before the backup time, and no `asked:`
  row is newer than the restore.
- It also refuses when an earlier endorsement of v has ended by its date with no answer.
- `import` puts one request for each issuer into the queue. It signs nothing itself: the drive does.
  Ask only while a live version from before the backup has no `asked:` row newer than the restore.
  Keep at most one open holdings request for each issuer, and wait at least one hour after the last
  holdings request to that issuer. Make the next request only when the earlier one has its answer, or
  its call has ended, using the waiting times of D-H1-10 (`given-up` or `status-lost` at once;
  `delivered`, `call-failed`, or `undeliverable` after 7 days). Ask only for live versions, and ask
  the ones first that were asked longest ago (never-asked first, then oldest `asked:` time).
- The backup carries every new row, because `held` and `eeps` are in it. `rebuild_outbox`
  ([backup.rs](../../../../crates/roym_obligation/src/app/backup.rs)) must know the new prefixes:
  `pendreissue:`, `late:`, an `answer:` or `refusal:` row with no `refsig:`, and all send rows.

**ADR-0033** is written in part 1, from open question 35: the issuer reissues, and what each record shows
to whom. It says the four new facts that the OB doc lists under "ADR-0032 and a new ADR".

### Part 2

**D-H1-15. `obligation` knows, `transaction` asks.** `transaction` stores no endorsement, no refusal and
no version of a transfer. It calls `obligation.transfer-state { agreement, commitment_id }` on its own
node and maps the answer to events:

```rust
pub struct TransferStateOutput {
    pub lock: LockWord,                            // none | held | endorsed | freed
    pub endorsement: Option<EndorsementView>,      // envelope, record_id, issued_at_secs,
                                                   // valid_until_secs, after_refusals, part_minor
    pub answer: Option<TransferAnswer>,            // Reissued { record_id, envelopes }
                                                   // | Refused { record_id, reason, envelope }
    pub asked_at_secs: Option<u64>,
    pub issuer_got_it_at_secs: Option<u64>,
}
```

Every signature in this answer was checked by `obligation` before it was stored. So the writer never
judges an unchecked record (`OB-82`). This also keeps `transaction` small (Q1).

**D-H1-16. The deal core.** The state table is in the OB doc, "States". In code:

- `deal/transition/transfer.rs`: `step_eep_transfer`. `CommitmentState` gets `Endorsed`, `Reissued` and
  `Refused`. `EepOutcome` gets `Reissued`. `CommitmentEvent` gets `Endorsement`, `Refusal { reason }` and
  `AwaitedEnded` and `TransfersEnded`.
- `deal/transition/ends.rs`: `commitment_track_end` moves here and follows the table "Track ends". The
  callers stay the same ([progress.rs:434](../../../../crates/roym_core/src/progress.rs#L434),
  [progress_ops.rs:314](../../../../crates/roym_transaction/src/app/progress_ops.rs#L314),
  [agreement_ops.rs:113](../../../../crates/roym_transaction/src/app/agreement_ops.rs#L113),
  [eep_return.rs:198](../../../../crates/roym_transaction/src/app/eep_return.rs#L198)). The `after` graph
  has no cycle and at most 16 commitments. Keep the ends that are already computed in a small map, so a
  hand-made deal cannot cost much time.
- `progress.rs`: after each event, `apply` runs `settle_waiting` until nothing changes. It finds
  commitments whose `after` has ended, and it gives them `AwaitedEnded` or `TransfersEnded`. So one
  snapshot shows both facts. It does not run for an agreement that is cancelled.
- `halves` keeps the record id of the endorsement and then of the answer. `release_ended` skips a
  commitment with a half ([hooks.rs:472](../../../../crates/roym_transaction/src/app/hooks.rs#L472)). So
  the deal never frees a lock after an endorsement. Only `obligation` does.
- Validation: neither party is the issuer (`eep-transfer-party`). An `eep-issue` or an `eep-return` may
  not name a transfer in `after` (`after-not-supported`).

`EepTransferTerms` is in `eep/transfer.rs`, as the OB doc gives it.

**D-H1-17. The lock is a hold.** `hold_owner` answers the giver for `eep-transfer`. So the built steps
take the lock at the right time: before the counterparty signs
([agreement_ops.rs:207](../../../../crates/roym_transaction/src/app/agreement_ops.rs#L207)) and in the
writer's decision ([decide.rs:126](../../../../crates/roym_transaction/src/app/decide.rs#L126)). A new
file `hooks/lock.rs` has three functions:

- `reserve` calls `obligation.transfer-lock`. A coded refusal stops the deal, as for a claim.
- `confirm` makes no call and answers `Confirmed` (2.2, point 1).
- `release` calls `obligation.transfer-unlock`.

`failure_rule` answers `None` for `eep-transfer`, and it says so before it calls `hold_owner`.

**D-H1-18. The pass of `transaction`.** `app/eep_transfer.rs`, run in `sync_direct` in two steps
around `tick_conversation_at` ([sync.rs:173](../../../../crates/roym_transaction/src/app/sync.rs#L173)).
Do not call `tick_agreement_at` from `agreement.get`
([agreement_ops.rs:514](../../../../crates/roym_transaction/src/app/agreement_ops.rs#L514)) or
`agreement.progress` ([progress_ops.rs:278](../../../../crates/roym_transaction/src/app/progress_ops.rs#L278))
when the deal has an open `eep-transfer` commitment. Loop over every formed deal with an `eep-transfer`
commitment, whatever the state of the commitment or of the agreement; each step checks its own facts:

```text
before tick_conversation_at:
    if I am the receiver:
        an endorsement card was filed and there is no take row (also after an end)
                                         -> take
        an answer card was filed         -> receive
    if I am the giver:
        `after` settled, time left, no endorsement, commitment not final
                                         -> find my own card, endorse { existing }, send the card
    if I am the writer:
        transfer-state -> Endorsement (only if it counts), EepVersion, Refusal -> transition_at

after tick_conversation_at:
    if I am the giver:
        transfer-state says `held` (no endorsement), and the commitment is final
                                         -> transfer-unlock
        an answer to my own request exists
                                         -> send it to B as a card (once)
```

- Write a ledger row when nothing is left to do for the commitment on this node. Only
  `collect_candidates` ([drive.rs:227](../../../../crates/roym_transaction/src/app/drive.rs#L227))
  reads this row to keep the conversation in its candidates, also when the agreement is terminal.
  Unlike `eep_return.rs:118` ([eep_return.rs:118](../../../../crates/roym_transaction/src/app/eep_return.rs#L118)),
  the pass does not skip a commitment because of this row; each step checks its own guard, so a card
  that arrives later is still taken.
  - Giver: the commitment is final, `transfer-state` shows no lock (unlocked or answered), and any
    answer card to B was sent.
  - Receiver: the commitment is final, and either a take row exists or no endorsement card is filed.
  - Writer (when neither applies): the commitment is final.
  - In every role, write the row in any case once 30 days after the track end have passed, so a silent
    issuer cannot keep the deal in the 8-slot drive list forever.

- "Settled" and "final" are read from the newest snapshot that this node has. When A is not the writer
  and has no snapshot, A computes the track end itself.
- The ledger row that says "card sent" is written last. So a stop before it sends the same card again.
- `find_card_envelope` ([eep_cards.rs:35](../../../../crates/roym_transaction/src/app/eep_cards.rs#L35))
  looks only for `eep` cards. It gets the card type and a match function as inputs.
- A partial transfer's answer is two `eep` cards: the closing version, then B's part. `file_eep_card`
  ([sync/eep.rs:31](../../../../crates/roym_transaction/src/app/sync/eep.rs#L31)) refuses causes with no
  deal today. For the new causes it asks `obligation.receive`.

**D-H1-19. A return beside a transfer.** `eep/resolve.rs` decides what I does with a returned EEP, from
the other things that I gives in the same deal. For an `eep-transfer` in that list: `reissued` counts as
given; `refused` and `ended-unconfirmed` count as not given, so the returned EEP goes back to its holder;
`cancelled` stays as today. The track end of the return uses the transfer's own end.

**D-H1-20. When an endorsement counts.** One pure function in `roym_core`, used by B's node and by the
writer:

```rust
pub fn endorsement_counts(e: &EndorsementView, terms: &EepTransferTerms, t: &TransferTimes) -> bool;
pub struct TransferTimes { pub agreed_at_secs: u64, pub track_end_secs: u64, pub overdue: bool, pub now: u64 }
```

*Overdue.* `DriveState` ([drive.rs:54](../../../../crates/roym_transaction/src/app/drive.rs#L54)) gets
`ran_secs` and `last_run_secs`. Each run adds `min(now - last_run_secs, 300)`. This row is written on
every run today, so there is no new write. When an endorsement is 7 days late, the pass writes a ledger
row with the value of `ran_secs`. The commitment is overdue when `ran_secs` has grown by 24 hours. After
a restore `ran_secs` can be smaller than the stored mark. Then write the mark again. The commitment becomes
overdue later, which is in A's favour.

**D-H1-21. The check before Accept.** When B's node files the quote, it calls `obligation.transfer-check`
for the receiver's side. The result goes into `QuoteChecks`
([checks.rs:13](../../../../crates/roym_transaction/src/app/quote_ops/checks.rs#L13)) as
`transfers: [{ commitment_id, result, warnings }]`. `result` is `good`, a refusal code, or `not-checked`.
The Hub enables **Accept** only when every result is `good`. `not-checked` shows **Check again**.
`agreement.accept` runs the check again and refuses with the code. The place is `require_eep_gates`
([eep_issue.rs:451](../../../../crates/roym_transaction/src/app/eep_issue.rs#L451)), for both sides.

**D-H1-22. The Hub.** The main script has 3 642 bytes left, so almost everything is in lazy chunks.

- New folder `src/transfer/`: the words, the state lines, the warnings and the "Ask again" button. It is
  loaded by a small slot, as `view_slot.ts` does. Its texts are in their own text file, loaded as
  `loadReputationTexts` does ([i18n.ts:136](../../../../crates/roym_web/ui/src/i18n/i18n.ts#L136)).
- In the main script: the two card types in `cards/registry.ts`, two small card templates, one slot in
  the quote card ([quote.ts:309](../../../../crates/roym_web/ui/src/cards/templates/quote.ts#L309)) and
  one in the agreement panel.
- The quote form: "Give an EEP I hold" in `quote_form/rows.ts`, and the order of Q4.
- The wallet: **Give to someone**, and the states of a passed EEP.
- `viewSlot` for the issuer at three places, with no `foundAt`.
- `deals/eep_limit.ts` counts `eep-transfer` lines too. The issuer is then not the other party.
- English and Hindi for every text.

## 6. Step-by-step changes

Each step builds, and its tests pass. Commit after each step.

### 6.0 The methods

| Method | Rule | Input | Output |
| --- | --- | --- | --- |
| `obligation.reissue` | wire | `request, version, endorsement, refusals[], first_deposit?` | `{}` |
| `obligation.transfer-check` | local | `side: giver \| receiver`, the terms, currency, A's DID | `{ issuer_mailbox, expires_at_secs, home_exchange, revocation }` or a code |
| `obligation.transfer-lock` | local | agreement, commitment, the terms, B's DID, quote expiry | `{ round }` |
| `obligation.transfer-unlock` | local | agreement, commitment, why | `{}` |
| `obligation.endorse` | local | agreement, commitment, `track_end_secs`, `existing?` | `{ envelope, record_id, valid_until_secs }` |
| `obligation.take` | local | agreement, commitment, endorsement, version, refusals | `{ request_record_id }` |
| `obligation.transfer-state` | local | agreement, commitment | D-H1-15 |
| `eep.double-spend-proof` | owner | `a, b, refusals[], used?` | `{ proof: bool, code? }` |
| `transfer.ask-again` | owner | agreement, commitment | `{}` |

`transfer.ask-again` needs a row in the router table of `roym_core`
([router.rs:127](../../../../crates/roym_core/src/router.rs#L127)). Add the exact name, not the prefix
`transfer.`. The test there that lists the methods which must *not* route gets the six local ones
([router.rs:410](../../../../crates/roym_core/src/router.rs#L410)).

### Part 1

- **A1. Move, no new behaviour.** `check_chain_step` to `eep/chain.rs`. `ClaimPurpose`. `build_split_rows`
  takes holders and deliveries. `HeldRow.holder_did` and `is_mine`, with every reader of D-H1-11. All
  existing tests pass. The only test edits are new fields in constructors. The compiler finds them: search
  for `EepPayload {`, `HeldRow {`, `ClaimRow {` and `IssueFacts {` in `roym_core`, `roym_obligation` and
  `roym_transaction`.
- **A2. `home_exchange`.** The field, `IssueInput`, `IssueFacts`, and both checks. In `transaction`:
  `issue_facts_for` ([eep_issue.rs:477](../../../../crates/roym_transaction/src/app/eep_issue.rs#L477))
  reads `row.terms.home_exchange`, and `issuing_home.rs` reads the version first.
- **A3. The records.** `eep/transfer.rs`, `eep/double_spend.rs`, the two causes, the chain rule, the
  entries in `RECORD_TYPES` ([record.rs:19](../../../../crates/roym_core/src/record.rs#L19)), one signing
  function for each record in `records.rs`, and the removed split fields. Every `match` on `Cause` gets
  its arm; the compiler lists them.
- **A4. A's side.** New `transfer/lock.rs` and `transfer/endorse.rs`, `store/transfer.rs`, and the
  refusals in `demand`, `split` and `held_check`.
- **A5. I's side: whole transfer.** New `reissue.rs` with `reissue/admit.rs`, `reissue/decide.rs`,
  `reissue/rows.rs` and `reissue/sign.rs`, the wire method, the limits, `drive/transfer.rs`, the cleanup.
  An open demand of A gets the decline `version-superseded`.
- **A6. B's side.** `transfer/take.rs`, `transfer/ask.rs` (shared by B and A), `receive/transfer.rs`,
  `transfer-state`, `ask-again`. **Measure `obligation` now** (Q2).
- **A7. Partial transfer.** D-H1-12, in `reissue/partial.rs`.
- **A8. Forks, holdings and restore.** D-H1-13 and D-H1-14: the `eep-unknown` check in `holdings.rs`,
  holdings declines in `receive/decline.rs`, and the drive's one-at-a-time live-version holdings loop.
- **A9. The proof, the log, the limit check.** `eep.double-spend-proof` and the countersigns. The events
  `eep-passed`, `eep-taken`, `eep-reissued` and `reissue-refused` in `eep/log.rs`. `limit.check` adds
  `take:` rows with no answer.
- **A10. Close part 1.** ADR-0033. Parity and the real-node test. Sizes of every component. Section 9 for
  part 1. `mise run verify`.

### Part 2

- **B1. The deal core.** D-H1-16, D-H1-19 and D-H1-20, all pure. The pair in
  [check.rs:43](../../../../crates/roym_core/src/extension/check.rs#L43), and `parse_commitment_eep`.
- **B2. Every place that asks for the kind.** The compiler finds the full `match`es. **It does not find
  these, so check each by hand:**

  | Place | What it must do |
  | --- | --- |
  | `commitment_failure::hold_owner`, `failure_rule` ([:67](../../../../crates/roym_core/src/commitment_failure.rs#L67)) | the giver; `None` |
  | `hooks.rs:179`, `:208`, `:231` | call `hooks/lock.rs` |
  | `hooks.rs:405` | a lock is not a seat: leave it out |
  | `hooks.rs:445` | a lock waits 30 days, as a claim |
  | `deal.rs:117` `carries_eep` | true |
  | `eep/resolve.rs:45`, `transition.rs:101` | D-H1-19 |
  | `deal.rs:320` `counterparty_closes_at_once` | no change: the transfer has its own cancel rule |
  | `eep_issue.rs:451`, `:468` | the gate of D-H1-21 |
  | `reputation/eep_records.rs` | no transfer EEP records yet (H3) |
  | `reputation/not_received.rs` | no special rule for the writer (Q5). The new states follow the rules of today: treat `endorsed` like `promised` (rule (c)), `reissued` like `fulfilled` (rule (b)), and `refused` like `cancelled` (rule (d)). `ended-unconfirmed` stays allowed with every reason (rule (a)) |
  | `deal/transition.rs:68` (`is_final`) | add `Reissued` and `Refused` |
  | `eventlog.rs:240` (`derive_commitments`), `:338` (`failure_event`) | `Reissued` gives `CommitmentSettled`; `Refused` gives `CommitmentFailed`; `Endorsed` stays in the open arm with no log entry |
  | Hub: every `c.kind === "eep-return"` and `"eep-issue"` | search `crates/roym_web/ui/src` |

- **B3. The gates and the lock.** `hooks/lock.rs`, the mark of an unfinished return (D-H1-4), `require_eep_gates`, the cancel rule in `cancel_at`
  ([progress_ops.rs:225](../../../../crates/roym_transaction/src/app/progress_ops.rs#L225)).
  **Measure `transaction`** (Q1).
- **B4. The cards.** `CARD_TYPES` in Rust ([card.rs:11](../../../../crates/roym_core/src/card.rs#L11)) and
  in the Hub (a test compares the two lists). `sync/transfer_cards.rs`, called from `dispatch_later_card`.
- **B5. The pass.** D-H1-18, with the running clock.
- **B6. The writer.** The events from `transfer-state`. The statement, `close_ops.rs:191` and
  `eventlog_ops/gather.rs:131` treat the kind as the other EEP kinds. The backup accepts the new ledger
  rows ([backup/eep.rs](../../../../crates/roym_transaction/src/app/backup/eep.rs)). In
  `write_imported_cards` ([backup.rs:676](../../../../crates/roym_transaction/src/app/backup.rs#L676)),
  treat `eep-endorsement` and `eep-reissue-refusal` like contact cards and shown cards: no history store
  holds them in `transaction`, so import sets `verified: false` with a reason of their own
  (`transfer-card-from-backup`), not `referenced record history not present in import`; add
  `transfer-card-from-backup` to `cards/refused.ts` ([refused.ts:6](../../../../crates/roym_web/ui/src/cards/refused.ts#L6)).
  For `may_list` ([evidence.rs:143](../../../../crates/roym_transaction/src/app/outcome_ops/evidence.rs#L143)),
  keep `check_not_received` and leave out only a commitment whose receipt this node's own rows show
  (for example, a transfer whose new EEP version the node holds). **Measure again.**
- **B7. The Hub: form and quote card.** D-H1-21 and D-H1-22.
- **B8. The Hub: wallet, agreement panel, words.** Also the words for the new states in shown and
  published deals. They follow the table "What a reader sees for each end", but without the lines that
  need a proof. Those are H3.
- **B9. Real nodes, parity, story 82.** **Measure every component.**
- **B10. Close part 2.** Section 9 for part 2. `mise run verify`.

## 7. Tests and checks

### 7.1 Tests

Names say what is true, for example `a_second_endorse_returns_the_stored_one`.

**Part 1**

| # | Kind | What it checks |
| --- | --- | --- |
| T1 | Unit, core | Each record: good, and one failure for each rule. Unknown fields are refused. The chain table of D-H1-2, one row for each change that a cause forbids. |
| T2 | Unit, core | `double_spend`: every line of `OB-80`, each with its code. |
| T3 | Unit | The countersigns of `OB-125`: saved by B's request, by the mailbox's time, by I's version. Not saved by A's own request, and not with none. |
| T4 | Unit and service | `home_exchange`: same, different, and `null` on each side; on the holder's node and on the writer's node. A demand quote for a split part is compared. |
| T5 | Service, I | Admission: one case for each line of `OB-74`. After a bad request there is no row and no record, and the junk counter has grown. An anchor that cannot be read gives `retry-later` and no row. Prints the size of the largest request. |
| T6 | Unit and service, I | `decide`: every row of the table, and each pair of rows that could both fit. Then with real rows: both orders for two transfers, for a transfer and a claim, and for a transfer and a split; two requests at one time; 20 losers and one refusal; 5 reissues a day; 64 live EEPs of B. A demand or split request during a pending reissue gets `retry-later`, and I's wallet shows that the EEP is being passed, not redeemed. |
| T7 | Service, I | **A stop after each write** of a reissue, a partial transfer and both kinds of refusal. Then a restart: one answer, and both A and B get it. Use a test host that fails at write number *n*, and run *n* from 1 until the flow is complete. So a new write is tested without a new test. Also two drives at one time, one just before the end date and one just after it. |
| T8 | Service, A | Lock and endorse: each refusal code; two `endorse` calls at one time give one record; a transfer and a return at one time, both orders; `unlock` against `endorse`, both orders; each end of the lock in `OB-115` with a moved clock; the next endorsement names all refusals. |
| T9 | Service, A and B | What `deliver` and `receive` take and drop (D-H1-12). A makes no acknowledgement for a version that names B. |
| T10 | Service, A | After the reissue: one case for each reader in D-H1-11. When B passes it back, A holds v+2. `limit.check` counts an EEP on its way in. |
| T11 | Unit and service | Partial transfer on all three sides. The sum is equal. "Ask again" brings the same parts. A part under one major unit is refused. The day count goes to the parts. |
| T12 | Service, I | A fork in a demand, in a split request and in an acknowledgement. |
| T13 | Service | `OB-118` and `OB-124`. An old backup of A (including when A passed its only EEP, and with 65 live versions taking two requests in turn; when the issuer is off for three days, only one request waits), and one of I. After I's restore and catch-up, a repeat of the winner's request gets v+1 (2.2, point 3). |
| T14 | Service | The exact fields of each call that leaves A, B and I. `given-up` and `status-lost` send the next call at once; `delivered`, `call-failed`, and `undeliverable` wait 7 days. |
| T15 | Unit and service | The log on the three nodes. The positions at the end of a period. |
| T16 | Parity, and **real node** | New `dual_build_parity/reissue.rs`: one whole and one partial transfer, and one refusal, in both builds. New `roym_eep_reissue_e2e.rs`: a real issuer node. The test itself holds the keys of A and B, signs as they would, and calls `obligation.reissue` from outside (as [mailbox_client.rs](../../../../crates/substrate/tests/common/mailbox_client.rs) calls a service). I signs v+1 and one refusal. With the real queue and the real receiver fence: B runs the first answer and refuses it, B calls again, and B gets the EEP. Also test a stored refusal of a version sent again to a later loser, two different `reply_to` addresses (no duplicate `out:` row id), and equal `reply_to` addresses (one set of rows). |

T16's real node is not optional. Parity uses one owner for everything, so it hides a service that tries to
sign while it answers a stranger.

**Part 2**

| # | Kind | What it checks |
| --- | --- | --- |
| T17 | Unit, core | The whole state table, every state and every event. A new file, because `transition/tests.rs` has 691 lines. `is_final` covers `reissued` and `refused`, and one event-log test checks `reissued` (`commitment-settled`), `refused` (`commitment-failed`) and `endorsed` (no entry yet). |
| T18 | Unit, core | Track ends with chains of `after`, among them "EEP, payment, lesson". `settle_waiting` with a chain of three. A deal without a transfer has the same ends as before. `TransfersEnded`: the three ends of a transfer, and a payment that was already claimed. |
| T19 | Unit, core | `endorsement_counts`: the end date with a 60-second difference and with 61; signed before the deal; overdue. A return beside a transfer, one case for each end. `check_not_received` for `eep-transfer`, once with the publisher as the writer and once not: `endorsed` like `promised`, `reissued` like `fulfilled`, `refused` like `cancelled`, and `ended-unconfirmed` with `no-answer-seen` is allowed. |
| T20 | Service | The lock through the deal: not formed; final with no endorsement (including when A is the writer, and the tick ends the transfer and closes the agreement in one sync); a writer that was off past the track end, with a sync first and with `agreement.get` first (both give `reissued`); no snapshots; the 30 days after a silent writer; a deal with no issuer answer leaves the drive candidate list 30 days after its track end. A confirm never makes a `commitment-failure`. One backup test checks that restored `eep-endorsement` and `eep-reissue-refusal` cards carry `verified: false` and `transfer-card-from-backup`. |
| T21 | Service | `OB-91` with the running clock: a node that is always on, one that runs 8 hours a day, and one that was off until day 26. Once with A and once with B as the writer. |
| T22 | Service | `OB-82`, `OB-90` and `OB-92`, one case for each check, on each side. An old quote after a new refusal, with A and with B as its author. |
| T23 | Hub | The form and its order; Accept off, on and "Check again"; each warning; each wallet and deal state; the refusal words; "Ask again"; the limit notice for the issuer; the view at three places with no `foundAt`; every code has words in both languages; the publisher's node lists what `check_not_received` passes and hides the "not received" box only for a commitment whose receipt its own rows show (for example, a transfer whose new EEP version the node holds). |
| T24 | Three nodes | New `roym_eep_transfer_e2e.rs`: a whole transfer with all nodes on, and nobody acts after the deal forms; a part of ₹200; two receivers, where one gets the proof; A asks when B is off; I with no mailbox and off at first. The statement and the log on each node. |
| T25 | Three nodes | New `roym_eep_transfer_mailbox_e2e.rs`: I is off and has a mailbox. |
| T26 | Parity | A deal with a transfer in both builds, up to `reissued` and up to `refused`. |
| T27 | Demo | Story `82-roym-eep-transfer.spec.ts`. The third node starts as in story 97 ([97-roym-carol.sh](../../../../crates/substrate/tests/e2e/demo/97-roym-carol.sh)). Alice gives Bob an EEP of Carol. Carol's node is off. Bob opens what is known about Carol, and accepts. Carol's node starts again, and Bob's wallet shows the EEP. |

The seven-day and thirty-day rules are tested with a moved clock, never on real nodes. Timing on real
nodes: two drives of 60 seconds and one of 30 lie on the path. Use the shared waits of
[roym_wait.rs](../../../../crates/substrate/tests/common/roym_wait.rs), not a fixed sleep.

### 7.2 Checks

- `mise run build:roym` before every parity run. Parity loads built components, so an old build tests old
  code.
- `mise run verify` as a background job, with no `--skip`, at the end of each part.
- `cargo xtask check-change-docs`, `cargo dupes report` on the changed files.
- Break each of these once by hand, and see that a test fails: the row `SendAgain` in `decide`; the
  `create` of `lockuse:`; the `create` of `done:`; the check in `is_mine`; the end date in the drive; the order of the index row
  and its row.
- Run story 82 five times in a row.

### 7.3 How this plan uses earlier reviews

This folder has no earlier slice plan and no slice review. So the lessons are from H0's review
([review.md](../../changes/roym-obligations/review.md), rounds 10 to 13), M08E and M08G.

| Finding in an earlier review | Here |
| --- | --- |
| A wire handler cannot sign in the owner's name, and parity hides it | only the drive signs (D-H1-8, D-H1-9); T16, T24 |
| A clash left a split request with no answer | D-H1-8: read again and decide again; T6 |
| Refusals with a daily limit could hide a proof (P53) | no limit on a refusal for the version; T6 |
| A released claim changed a written reason (P58) | the facts are stored first and never judged again; T7 |
| The late mark blamed an honest A (P81) | D-H1-20; T21 |
| New send rows were deleted by the cleanup | D-H1-9; T7 looks at `out:` rows after 30 runs |
| A new store was forgotten in the backup | D-H1-14; T13 |
| A crash between two rows | the index row first (D-H1-8); T7 |
| A code with no words in the Hub | T23 |
| The Hub said more than it knows | "no answer was seen", never "the issuer was silent" |
| Size estimates were too low (G3: 352 764 bytes, planned 50 to 90 KB) | four measuring points, and a stop (Q1, Q2) |
| A living doc still said the old thing | section 9 names each place |

### 7.4 Size

| File | Lines now | What this slice may add |
| --- | --- | --- |
| `roym_obligation/src/app/drive.rs` | 714 | two calls. The rest is in `drive/transfer.rs`. |
| `roym_obligation/src/app/store.rs` | 688 | the new fields. Rows and keys are in `store/transfer.rs`. |
| `roym_obligation/src/app/drive/tests.rs` | 764 | nothing. New tests in `drive/tests/transfer.rs`. |
| `roym_core/src/eep.rs` | 700 | less than today: the chain rule moves out |
| `roym_core/src/eep/tests.rs`, `eep/requests/tests.rs` | 719, 704 | new fields only |
| `roym_core/src/deal/transition/tests.rs` | 691 | nothing. New file for T17. |
| `roym_transaction/src/app/sync.rs` | 679 | one call and two arms |
| `roym_transaction/src/app/decide.rs`, `quote_ops.rs` | 745, 721 | nothing |
| `roym_transaction/src/app/backup/sections.rs` | 789 | one enum line. The check goes into `backup/eep.rs`. |
| `roym_web/ui/src/quote_form/form.ts` | 866 | as little as possible. The new line goes into its own file. |

| Component | Now (local build) | Estimate | Stop |
| --- | --- | --- | --- |
| `obligation` | 2 139 300 | part 1: + 280 to 400 KB; part 2: + 0 to 20 KB | 3 200 000 (Q2, changed 2027-01-02) |
| `transaction` | 4 458 276 | part 1: + 10 to 40 KB; part 2: + 130 to 210 KB | 4 700 000, limit 4 750 000 (Q1) |
| `exchange` | 4 190 606 | + 10 to 40 KB, from shared code | 4 400 000 |
| `web` and the six others | as in [task.md](task.md) | + 0 to 5 KB each | ask at + 5% |
| Hub main script, `gzip -9` | 108 998 | + 700 to 2 000 | 112 640 |

**If part 1 alone brings `transaction` over 4 500 000,** stop and ask. Part 1 should add
only shared types there, so this size would show a mistake. The
estimates are not measured. Report the size of every component before and after, from one build folder.

Lines without tests: part 1 about 2 900, part 2 about 2 300 with the Hub. Both are large. Part 1 must
stay one piece: a lock without the reissue, or a reissue without its refusals, cannot be reviewed for
safety.

## 8. Deferred backlog

Change in [deferred-backlog.md](../../deferred-backlog.md):

| Row | Part | Change |
| --- | --- | --- |
| "A holdings request does not bring back a split part" | 1 | resolved |
| "`transaction` and `exchange` are close to their size limits" | both | the new limits and what is left |
| "More demo stories" | 2 | story 82 |
| "A fork is detected and proved, never settled" | 1 | the fork check now also covers demands and split requests. It stays open for H2. |

Add:

| Row | Reason | Target |
| --- | --- | --- |
| **The components could use `opt-level = "z"`** | It makes `transaction` 11% and `obligation` 10.5% smaller. The cost in speed is not measured. | TBD |
| **The daily reissue limit can cost days with no mailbox** | 2.2, point 8. | TBD |
| **A lock stays for 30 days when the writer is silent** | 2.2, point 7. | TBD |
| **No evidence about a transfer can be published** | The records are not tied to a deal on an exchange yet. | M08H, slice H3 |
| **`not_received` accepts a refused transfer with no proof of one EEP to two people** | The design allows it only with that proof. H1 publishes no transfer records (2.3, row 9). A writer must still not be able to block "not received". | M08H, slice H3 |

## 9. Living docs and change docs at close-out

The last slice, H3, closes M08H. But a doc may not be false in between. So each part updates what it makes
false.

| Doc | Part | What changes |
| --- | --- | --- |
| [system-architecture.md](../../../system-architecture.md) | 1, 2 | line 1198 (`obligation`), line 1277 (the `eep` record), the record table: three new records; lines 1316 to 1328: the new kind, its states, its cancel rule and its lock; the message flow between three nodes |
| [system-requirements-spec.md](../../../system-requirements-spec.md) | 2 | line 1504 (EEPs): giving an EEP to somebody, and refusals; line 712: the wire methods |
| [developer-guide.md](../../../developer-guide.md) | 1, 2 | the methods of 6.0, the new codes, the rows, the new test files |
| [roym-integrated-experience-spec.md](../../../roym-integrated-experience-spec.md) | 2 | lines 504 and 844 (cards), 1011 to 1013 (form, card, wallet), the new view places |
| [TERMINOLOGY.md](../../../TERMINOLOGY.md) | 1 | endorsement, reissue, refusal, transfer lock, double spend; line 331 (holder) |
| [demo.md](../../../demo/demo.md) | 2 | R8: story 82 |
| [traceability-matrix.md](../../traceability-matrix.md) | 2 | the row `[APP-ESC]` |
| `AGENTS.md` | 1, 2 | the `roym` paragraph: the wire table of `obligation`, the new rows and methods |
| [ADR-0033](../../../decisions/) | 1 | new |

Change docs, each fact only in the doc that owns it:

- **OB**: the test names of its rows; the deviations of 2.3; the known limits of 2.2, points 7 and 8; the
  extra row of the answer table; the box "H1" in "Tasks"; `demo:` gets story 82 in part 2. The status
  stays `in-progress`.
- **VX**: `VX-26` (what counts as proof: the OB doc's rule, not "two endorsements" alone) and `VX-27` (the
  fourth reason `eep-not-transferable`). The section
  ["Transfer and reissue"](../../changes/roym-value-exchange/change.md#transfer-and-reissue) is no longer
  true in three places: the three reasons, the proof, and **"Chain length"**, which says that an EEP can
  pass through several hands before the reissue. Open question 24 decided against that. The test names of
  `VX-25` to `VX-28`, and of `VX-19` for one transfer.
- **AG**: `AG-26` (four allowed reasons, and the two values that are no allowed reasons) and the test names
  of `AG-4` and `AG-26`. The row `after` (line 414) says "never a gate". That is now false for
  `eep-transfer`. The state table (line 677) gets `cancelled` and `ended-unconfirmed` with their reasons.
  The reason codes `not-endorsed`, `no-answer-seen`, `awaited-not-settled` and
  `transfer-not-done`. The track ends.
- **RP**: update `RP-12` in part 2 (step B10, after the owner reviews the wording): add the states
  of `eep-transfer` (`endorsed` like `promised`, `reissued` like `fulfilled`, `refused` like
  `cancelled`). `ended-unconfirmed` stays allowed with every reason. The writer gets no special
  rule (Q5).
- **MB**: no text changes. Check that no sentence there is now false.

Then [task.md](task.md): a "H1 result" paragraph, and the sizes.
[status.md](status.md): the row of H1 names both pull requests.

## 10. Exit criteria

**Part 1**

1. For one version, I's node signs at most one v+1, in every order and after a stop at every write (T6, T7).
2. Every good request gets an answer: a reissue, a signed refusal, or `retry-later` (T6).
3. An honest A never signs two endorsements that form a proof (T2, T8).
4. After the reissue, no reader on A's node shows the EEP as held (T10).
5. A real issuer node signs for a stranger (T16).
6. A restored node does not pass an EEP before its issuer has answered (T13).
7. ADR-0033 is accepted. The sizes are under their stops. `mise run verify` passes.

**Part 2**

8. Three nodes: B holds the EEP, and nobody acted after the deal was formed (T24). The same with I off at
   first, with a mailbox and without one (T24, T25).
9. Every end of a transfer has its state, its reason and its words (T17, T23).
10. No transfer ever makes a `commitment-failure` (T20).
11. Deals without a transfer have the same states and the same end dates as before (T18, and every existing
    test of them unchanged).
12. Bob cannot accept before the check has passed (T22, T23).
13. Story 82 passes five times in a row. The sizes are under their stops. `mise run verify` passes.

## 11. What H1 does not do

- Two or more transfers in one deal as a promised feature. The states allow it, and nothing blocks it, but
  the tests, the form and the limit for each issuer are H2.
- A swap, and making an EEP transferable. The wallet says "not transferable" and offers nothing more (H2).
- Settling a fork (H2). H1 only finds more of them.
- EEPs in offerings, wants and matching (H3).
- Any published evidence about a transfer, and the lines "gave one EEP to two people" in the reputation
  view (H3).
- Passing an EEP on before the reissue. The backlog has a row for it.
- A public report about an issuer that never answers a new holder.
- A proof against an A that passed an EEP and also used it with I.
- A migration of old EEPs.
- A change in the router or in the mailbox.
