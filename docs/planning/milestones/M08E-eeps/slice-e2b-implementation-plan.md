# M08E slice E2b — Send path and stored time: implementation plan

*Reader: the developer (or AI) who carries out slice E2b, the tool that reviews
this plan, and the project owner, who answers the questions in section 2.1. You
do not have the planning conversation. This plan is meant to stand alone.*

**Status: plan written 2026-12-09 by Claude Opus 5.5 (Claude Code). Plan review
round 1 by Claude Sonnet 5.5 on 2026-12-09; plan fixes applied by DeepSeek V4.1
Flash on 2026-12-09. The owner accepted every recommendation of section 2.1 on
2026-12-09: Q1 (a), Q2 (a), Q3 (a), Q4 (a), Q5 (a). The owner then accepted the
reviewer view on Q1 to Q5 with the conditions recorded under each question.
Plan review round 2 by Claude Sonnet 5.5 on 2026-12-09 found P12 and P13; plan
fixes applied by DeepSeek V4.1 Flash on 2026-12-09. Waiting for plan review
round 3.**

**Base.** Every link was checked on `feat/m08e-e2b-send-path-stored-time` at
`8c436f63`. That is `main` at `3fe3ee05` (the merge of E2a,
[PR #424](https://github.com/syneroym/syneroym/pull/424)) plus one docs commit.
E2b uses E2a's code (`seal_seeded`, `Receipt::verify_stored`, `DepositProof`).
Links are relative to this folder. "change.md:N" means line N of
[the obligations change doc](../../changes/roym-obligations/change.md) on this
base. "mailbox.md:N" means line N of
[the service mailbox change doc](../../changes/service-mailbox/change.md).

**Dependencies.** [task.md](task.md), section 4: E2b needs E2a (the seeded seal,
the signed `stored` receipt and the deposit proof). It runs after E1, because
both add a host function to the dual-build shim and to `TestHost`. E3 needs E2b
(OB-51, OB-69 and the "deposit first" acknowledgements).

**Size and PRs.** task.md sizes E2b as L. It touches the router deeply (the
proxy outbox, the mailbox sender path, the puller), `async_queue` and `rpc`
lightly, and the whole host function chain: WIT, the sandbox host, the native
shim, `app_host`, `roym_core`, the parity harness and the dual-build fixture.
No Roym service and no Hub. One PR, [PR #425](https://github.com/syneroym/syneroym/pull/425),
on `feat/m08e-e2b-send-path-stored-time`, cut from `main` after PR #424 merged.

**Extra points.** The prompt's field for extra points of this slice was
"none". This plan has no extra points beyond the standing rules.

## 0. Read first, and the rules

- `AGENTS.md`, all of it. The rules this slice touches most:
  - Function length (100 lines) and match arms (about 10 lines). The outbox
    settle paths are already split into small functions; keep them that way
    (D-E2b-5).
  - File size (800 lines). Several files are near the limit; see section 7.4.
    `crates/app_host_native/src/host.rs` is 746 lines, so new native host code
    goes to sibling files.
  - Module layout: `<name>.rs` beside `<name>/`, never `mod.rs`.
  - Imports: types by `use`, functions through their parent module.
  - Comments explain why, never which plan or slice.
  - Reuse the test harness: router tests use the helpers in
    `crates/router/src/proxy/tests/` and `crates/router/src/mailbox_pull/tests/`.
- [session-strategy.md](../../session-strategy.md).
- [task.md](task.md), section 1 (W4 and W5, the size rules) and the E2b bullet
  of section 3.
- [roym-obligations](../../changes/roym-obligations/change.md):
  - "The send path" (change.md:595-605).
  - "How the issuer's service learns the stored time" (change.md:456-466).
  - "Which demand the receipt covers" (change.md:636-682).
  - "An issuer or holder with no mailbox" (change.md:703-726).
  - The rows OB-51, OB-63, OB-68, OB-69 (change.md:174, 188, 195, 196).
  - The Facts rows at change.md:228 and change.md:232, which become partly false.
- [service-mailbox](../../changes/service-mailbox/change.md): the sender flow
  and `D-C5-4`, `D-C5-7`, `D-C5-19`, `D-C6-3`, `D-C6-6`, `D-C8-1`. It is
  `done`; E2b only adds a pointer row (section 2.3).
- [slice-e2a-implementation-plan.md](slice-e2a-implementation-plan.md),
  points 4 and 10 of its section 2.2, and section 6.2.
- [slice-e0-review.md](slice-e0-review.md), [slice-e1-review.md](slice-e1-review.md)
  and [slice-e2a-review.md](slice-e2a-review.md). Section 7.3 says how this plan
  avoids their kinds of findings.

### Terms used in this plan

- **Outbox row.** One queued call in a service's proxy outbox (the `outbox`
  table of the service's encrypted `async.db`). Its `queue_key` is the call's
  idempotency key.
- **Parked row.** An outbox row whose sealed copy waits at the receiver's
  mailbox. The outbox sends no direct attempt for it and only polls the
  mailbox (`D-C5-19`).
- **Tracked call.** A queued call made with the new `enqueue-tracked`. Only a
  tracked call has a status row and kept proofs (D-E2b-1).
- **Status row.** What the router keeps about one tracked call: its state, what
  the last attempt learned about the receiver's mailbox, and the deposit
  proofs.
- **Deposit proof.** `DepositProof` from E2a
  ([proof.rs:20](../../../../crates/mailbox_format/src/proof.rs#L20)): the
  receiver record, the seed and plaintext of a seeded seal, the signed `stored`
  receipt and, when it came, the final receipt. Anyone can check with it that a
  mailbox stored this message for this destination at this time.
- **Deposit first.** A queue option: deposit at once when the receiver has a
  mailbox, without the short direct attempt.
- **Retry until.** A queue option: keep retrying a receiver with no mailbox
  past the attempt budget, until a given time.
- **`receiver_mailbox`.** What the last attempt learned about the receiver's
  mailbox: the mailbox DID; `no-mailbox` (a valid record was read and names no
  mailbox); or `unknown` (no valid record was read).
- **Stored time.** `deposited_at_secs` of a message, as the mailbox's `claim`
  answer gives it to the receiver's puller.
- **Puller.** The receiver node's loop that claims its services' messages from
  their mailbox and delivers them (`crates/router/src/mailbox_pull/`).

## 1. What E2b does, in one paragraph

E2b gives a guest two things it does not have today. First, a guest can queue a
call and later read what became of it. A new host function `enqueue-tracked`
takes two options: "deposit first" and "retry until". For a tracked call, the
router seals from a seed, reads and checks the mailbox's signed `stored`
receipt, keeps a deposit proof for every deposit, and adds the final receipt to
the proof when it comes. A second new host function, `queued-status`, returns
the call's state (`pending`, `deposited`, `delivered`, `rejected`, `given-up`),
what the router learned about the receiver's mailbox, and the proofs. The
router keeps them until 14 days after the call ends. Second, a guest that
handles a call delivered from a mailbox can read which mailbox it came from and
when the mailbox stored it, through a new `invocation.delivery()`. Plain
`enqueue` and every other call path behave as today. No Roym service uses
either function yet: E3's `obligation` service is the first user.

## How this is shown to an end user

- An end user sees nothing new from this slice. It adds host functions that no
  Roym service calls yet.
- The visible story starts in E3 (the wallet's no-mailbox warning, from
  `receiver_mailbox`) and E4b (the demand screen's delivery levels, from the
  kept proofs and the stored time).

How a developer can see it work:

- `cargo nextest run -p syneroym-router tracked` runs the router tests of the
  tracked send path: deposit first, retry until, the kept proofs and the status
  read. Each test prints the status it reads.
- `cargo nextest run -p syneroym-router mailbox_pull::tests::messages` shows
  that a call delivered from a mailbox carries the mailbox DID and the stored
  time to the service.
- `cargo nextest run -p syneroym-app-host-native --test dual_build_parity
  queued delivery` shows that the WASM build and the native build answer both
  new functions the same way (run `mise run build:roym` first).

## 2. Points for the owner

### 2.1 Questions

#### Q1. The WIT shape of the two queue options and the status read

change.md:599-602 says "an `enqueue` option" and "for example
`proxy.queued-status(idempotency-key)`". Today `enqueue` takes `call-options`
([proxy.wit:45-70](../../../../crates/wit_interfaces/wit/proxy/proxy.wit#L45)),
which `call` and `call-all` also take. There are 19 `CallOptions {` literals in
Rust code (Roym services, test components, sandbox tests).

- **(a)** A new interface `queued` in the `syneroym:proxy` package, beside
  `proxy` and `saga`. It has `enqueue-tracked` (the same parameters as
  `enqueue`, plus a `queue-options` record with `deposit-first` and
  `retry-until-secs`) and `queued-status`. Plain `enqueue` does not change.
  Only a tracked call gets a status row. The WIT text is in D-E2b-1.
- **(b)** Add `deposit-first` and `retry-until-secs` to `call-options`, and
  `queued-status` to the `proxy` interface. Every queued call gets a status
  row.
- **(c)** As (b), but the options are a new optional last parameter of
  `enqueue`.

**Owner answer: (a), 2026-12-09. The owner accepted the reviewer view on
2026-12-09: the record that holds the status is named `call-status`, not
`queued-status`, because WIT does not allow a type and a function with the same
name (P1). D-E2b-1, D-E2b-7, section 4, T8 and T12 use `call-status`; the
function stays `queued-status`.**

**Recommendation: (a).** It changes no existing signature and no existing
literal. The two options mean nothing for `call` and `call-all`, so (b) adds
fields that two of three functions ignore. A separate interface follows the E1
pattern (`syneroym:signing/revocations`): a component that does not use it does
not import it, so the Roym components do not grow (section 7.4). Tracking only
the calls that ask for it keeps today's `enqueue` path at zero extra writes.
(c) changes the signature of every guest's `enqueue` import.

#### Q2. "Deposit first" when the deposit fails

With "deposit first", the router skips the 5 s direct attempt when the
receiver's record names a mailbox. The deposit can still fail (the mailbox is
down, refuses, or the seal fails). Today, a failed deposit returns the error of
the direct attempt, and the row tries again later
([mailbox.rs:262-277](../../../../crates/router/src/proxy/mailbox.rs#L262)).

- **(a)** After a failed deposit, make the one short direct attempt in the same
  pass. If it works, the call is `delivered` with no proof.
- **(b)** No direct attempt. The row retries later, and the next attempt again
  deposits first.
- **(c)** As (b) for the first N failed deposits, then (a).

**Owner answer: (a), 2026-12-09. The owner accepted the reviewer view on
2026-12-09: "deposit first" applies only to the first deposit of a call. After
the row has made one deposit, every later attempt is the normal order: the
short direct attempt first, then a deposit if the receiver cannot be reached
(P2). D-E2b-2 adds a `deposits` counter, and D-E2b-6 passes `deposit_first`
only while it is 0.**

**Recommendation: (a).** Delivery matters more than evidence. A demand that
reaches the issuer directly is still handled; only its third-party time is
missing, and the delivery levels of change.md already cover "received by the
issuer's node, no proof". With (b), a mailbox that is down for a day holds back
every tracked call, also when the receiver is online. (c) adds a counter for a
case that (a) handles well.

#### Q3. How many deposit proofs the router keeps for one call

change.md:602 says the router keeps every deposit's proof. A row goes back to
direct attempts after any answer that is not a signed final receipt (expired,
unknown, unsigned, a bad signature; mailbox.md, sender flow), and the next
attempt deposits again. A mailbox that loses messages could make the router
deposit once a minute for 30 days. A proof holds the receiver record and the
whole plaintext, so it can be up to about 87 KB as base64url (E2a point 10).

- **(a)** Keep the first 16 proofs of a call. After that, deposits still
  happen, but no more proofs are kept; a counter
  `substrate.proxy.mailbox.proof_not_kept` counts them, and the state still
  updates.
- **(b)** Keep every proof, no limit.
- **(c)** Keep only the first and the last proof.

**Owner answer: (a), 2026-12-09. The owner accepted the reviewer view on
2026-12-09: the cap of 16 proofs per call stays, and a cap per service is added
(P5). A proof is about 87 KB as base64url (E2a point 10), so 16 proofs are about
1.4 MB.**

**Recommendation: (a).** The first proofs are the ones that matter: the
earliest stored time is the strongest evidence for a demand. 16 covers a
normal life of a call with a 7-day time-to-live (at most 5 deposits in 30
days) with room for some lost messages. (b) lets one bad mailbox fill the
sender's disk. (c) can drop the proof that has the earliest final receipt. A
cap per call still does not bound the table; D-E2b-2 adds
`MAX_STATUS_ROWS_PER_SERVICE`.

#### Q4. Where the stored time travels to the host

The puller builds the delivered call's caller in `delivery_caller`
([message.rs:37](../../../../crates/router/src/mailbox_pull/message.rs#L37)).
The caller then goes through `dispatch_deferred` and the JSON-RPC pipeline to
the guest's `HostState.caller`. The host answers `delivery()` from there.

- **(a)** A new field `delivery: Option<MailboxDelivery>` on `CallerContext`
  ([native.rs:23](../../../../crates/rpc/src/native.rs#L23)). Only
  `delivery_caller` sets it. About 62 struct literals in 34 files must add
  `delivery: None` (each of them names `on_behalf_did`; S0 lists them with the
  grep of D-E2b-8).
- **(b)** A new field inside `CallerProof`, which derives `Default` (22
  literals, 11 already use `..Default::default()`).
- **(c)** A new parameter along `dispatch_deferred` → `dispatch_fenced` → the
  pipeline → the sandbox and native host factories.

**Owner answer: (a), 2026-12-09. The owner accepted the reviewer view on
2026-12-09: no condition; `CallerProof` stays an identity proof.**

**Recommendation: (a).** It says what it is: a fact about how this call
reached the node, next to `on_behalf_did`, which was added the same way
(ADR-0016 Amendment 3). The edits are mechanical. (b) puts a delivery fact into
an identity proof, and `CallerProof` is passed on in `on_behalf`, so it could
travel further than it should. (c) changes many function signatures in the
pipeline for one optional value.

#### Q5. The state of a tracked call that ends with an error answer

change.md:602 lists the states `pending`, `deposited`, `delivered`, `rejected`
(with the code and whether it is signed) and `given-up`. A direct attempt can
also end in a terminal error: the receiver's service answered with an error
(`ProxyError::Callee`), or the call was refused for good (`PermissionDenied`,
a dependency that no longer resolves, an unreadable row). The mailbox already
acknowledges "the service answered an error" with an unsigned
`rejected(call_failed)` (`D-C6-3`), and the sender then gets the same answer
directly.

- **(a)** A terminal `Callee` error gives `rejected { code: "call_failed",
  signed: false }`, the same code the mailbox uses for the same case. Every
  other terminal end (attempt budget, row age, retry until passed, a refusal,
  an unreadable row) gives `given-up`.
- **(b)** Every terminal end that is not a signed `rejected` receipt gives
  `given-up`.
- **(c)** As (a), and add the last error text to the status.

**Owner answer: (a), 2026-12-09. The owner accepted the reviewer view on
2026-12-09: E3 must not read `call_failed` as the issuer's fault, because the
status loses the real error code. That is a rule for E3, not a new state here.
T6's `rejected` case uses `deposit_first: true`, so it tests the P2 fix.**

**Recommendation: (a).** A reader can tell "the receiver ran it and said no"
from "it never got there", and it reads the same whether the answer came
directly or from a mailbox. (c) puts free text into a status that E3 copies
into its own data; the operator already has the dead-letter table for it.

### 2.2 Points found while reading

1. **The base is fixed.** PR #424 is merged (`3fe3ee05`). This plan is written
   on `feat/m08e-e2b-send-path-stored-time` at `8c436f63`, which is `main` plus
   one docs commit. All code links are checked on that tree. S0 re-checks only
   the parts that moved since.
2. **The router ignores the `deposit` answer today.** "Any answer means the
   mailbox took it" ([mailbox.rs:306-307](../../../../crates/router/src/proxy/mailbox.rs#L306)).
   E2a point 4: the mailbox replaces the `stored` receipt with the final
   receipt when the message is delivered, so a later `status` cannot give the
   signed `stored` receipt. E2b reads it from the `deposit` answer (D-E2b-3).
3. **A record with no mailbox and a failed substrate lookup reads as
   `unknown`, not `no-mailbox`.** `substrate_mechanisms` returns the error of
   the substrate lookup when the record names no mailbox
   ([net_iroh.rs:262-263](../../../../crates/router/src/net_iroh.rs#L262)), so
   `resolve_peer` fails although it read a valid record. The design says that
   case is `no-mailbox`. D-E2b-4 fixes it.
4. **A receiver on this node reads as `unknown`.** `deliver_resolved` calls a
   same-node receiver before any record is read
   ([mailbox.rs:217-221](../../../../crates/router/src/proxy/mailbox.rs#L217)).
   No record was read, so by the design's rule the value is `unknown`. E3 then
   writes no `mailbox_of:` row for a same-node issuer, which is right: a
   same-node issuer is never offline for its own node.
5. **The poll returns only a state, not the receipt.**
   `poll_deposits_inner` ([poll.rs:35](../../../../crates/router/src/proxy/mailbox/poll.rs#L35))
   returns `Vec<DepositStatus>`. E2b needs the final receipt to add it to the
   proof. The trait method `ServiceProxy::poll_deposits` stays as it is,
   because the conversation outbox uses it (D-E2b-3).
6. **An unsigned `rejected(call_failed)` never ends a parked row.** `judge`
   gives `Retry` for it ([poll.rs:116-119](../../../../crates/router/src/proxy/mailbox/poll.rs#L116)),
   and the next direct attempt gets the same error from the receiver fence
   (`D-C6-3`). E2b keeps that receipt as the proof's `final_receipt` ("rejected,
   signed or not", change.md:656), and the call ends `rejected` unsigned
   through the direct path (Q5).
7. **A retry past the receiver's dedup window can run twice.** The window is
   derived from the attempt budget (`DedupConfig::derive`,
   [route_handler.rs:274](../../../../crates/router/src/route_handler.rs#L274)).
   change.md:600 accepts this: every wire method of `obligation` is idempotent
   by its own key. A receiver with a mailbox keeps a 31-day window.
8. **"Deposit first" skips the `enqueue` probe, but only for a remote target.**
   The probe makes a 2 s direct attempt (`ENQUEUE_PROBE_BUDGET`,
   [proxy.rs:98](../../../../crates/router/src/proxy.rs#L98); `D-C5-7`), which
   would deliver directly and leave no proof. So a tracked call with "deposit
   first" is stored at once, and its first attempt waits for the next worker
   tick (`queue_tick_secs`, default 5 s,
   [services.rs:258](../../../../crates/substrate/src/runtime/services.rs#L258)).
   The receiver then gets the call at its next mailbox pull, even when it is
   online. The puller runs every 60 seconds (`PULL_INTERVAL`,
   [mailbox_pull.rs:46](../../../../crates/router/src/mailbox_pull.rs#L46)).
   So a "deposit first" call arrives up to about 65 seconds later than a direct
   call. This is the cost that open question 7 accepted (change.md:1256). A
   same-node target is never deposited, so the probe is not skipped for it
   (P8); otherwise the skip would only add the worker-tick wait to a call that
   would arrive in milliseconds. A tracked call that the probe itself delivers
   records `delivered` with `receiver_mailbox = unknown`, because the probe
   discards the record it reads (P3). `obligation` should set "deposit first"
   if it wants the router to learn the receiver's mailbox on the first attempt.
   The "Deposit first" bullet of "The send path" (change.md:599) now says the
   delay too, and section 9 adds it to the architecture doc.
9. **A natively linked Roym service never gets a mailbox delivery.** A native
   service is never published; only `roym.rs` and the parity tests call
   `host_for_wire` ([factory.rs:239](../../../../crates/app_host_native/src/factory.rs#L239)).
   The native shim still answers `delivery()` from its `HostState`, so both
   builds agree, and the parity test drives it through `host_for_wire`.
10. **A tracked call's proofs can be large.** Up to 16 proofs of up to about
    87 KB as base64url each (Q3 (a)) make a status read of about 1.4 MB in the
    worst case. The status read is a local host call, not a wire call, so no
    wire cap applies. A cap per call does not bound the table; D-E2b-2 adds
    `MAX_STATUS_ROWS_PER_SERVICE`. E3's plan checks how much of it `obligation`
    copies (OB-48).
11. **The deposit time-to-live does not change.** It stays
    `min(7 days, time left of the row's 30 days)` ([mailbox.rs:262](../../../../crates/router/src/proxy/mailbox.rs#L262)).
    "Retry until" does not shorten it (D-E2b-6).

### 2.3 Deviations the implementer writes

The send path is designed in
[roym-obligations](../../changes/roym-obligations/change.md) (change.md:595-605
and 456-466). The implementer adds these rows to its `## Deviations`, under a
new heading "Different from the design (E2b)", in step S8:

- The two queue options and the status read are a new interface
  `syneroym:proxy/queued` with `enqueue-tracked` and `queued-status`. Plain
  `enqueue` does not change, and only a tracked call has a status row (Q1).
- The status record is `call-status`; the function stays `queued-status` (P1).
- The router seals from a seed for every deposit of a tracked call, with or
  without "deposit first". change.md:601 names only "deposit first". A proof is
  kept only when the mailbox's `stored` receipt verifies; otherwise the deposit
  counts as today and no proof is kept.
- After a failed deposit, "deposit first" makes the short direct attempt (Q2).
  "Deposit first" applies only until the call has made its first deposit; after
  that, every attempt is direct first, then a deposit (P2).
- At most 16 proofs are kept for one call, and at most 20,000 status rows (with
  their proofs) per service (Q3, P5).
- A terminal error answer ends the call `rejected { call_failed, unsigned }`;
  every other terminal end is `given-up` (Q5).
- "Retry until" bounds only new attempts. A parked row waits for its receipt
  until its own deadline. After "retry until", no new attempt starts and the
  call ends `given-up` (D-E2b-6).
- `receiver_mailbox` is `unknown` for a receiver on the same node (point 4).
- `resolve_peer` returns a valid record that names no mailbox, also when the
  substrate lookup fails, so that case reads as `no-mailbox` (point 3,
  D-E2b-4).
- The stored time reaches the host as `CallerContext.delivery` (Q4).
- A tracked call that the probe delivers records `delivered` with
  `receiver_mailbox = unknown`; a probe `Terminal` answer leaves no row (P3).
- `receiver_mailbox` keeps the last value that is not `unknown`; `unknown`
  means "no attempt has learned anything yet" (P7).

The Facts rows at change.md:228 ("the guest that enqueues never sees the
result", "keeps only the mailbox and the `SentDeposit`") and change.md:232
("ends after the outbox's attempt budget") become false for a tracked call. S8
adds "(Changed in E2b: …)" to each, as E2a did for its rows.

[service-mailbox](../../changes/service-mailbox/change.md) gets one more
pointer row under "Changed after this change was done" (mailbox.md:416), as
the owner chose for E2a (Q4 (b) of the E2a plan): "A guest can queue a tracked
call (`enqueue-tracked`): the router then seals from a seed, keeps a proof for
each deposit, can deposit at once without a direct attempt, and keeps
retrying a receiver with no mailbox until a given time. A delivered message
tells the service the mailbox and the stored time (`invocation.delivery`). The
design and the reasons are in the obligations change document
([roym-obligations](../roym-obligations/change.md), "The send path")."

[roym-value-exchange](../../changes/roym-value-exchange/change.md) gets no
row: E2b builds no VX criterion.

## 3. What E2b meets

### 3.1 Criteria, per change doc

**roym-obligations**

| Row | What E2b builds | Test (section 7) |
| --- | --- | --- |
| OB-51, the host-function part | `queued-status` returns the state, `receiver_mailbox` and every kept proof, each with its final receipt when it came; rows live until 14 days after the call ends | T5, T6, T7, T12 (unit and router); T13 (substrate) |
| OB-63 | `invocation.delivery()` answers the mailbox DID and the stored time for a call delivered from a mailbox, and none for every other call, in both builds; `TestHost::set_delivery` fakes it | T9 (puller), T10 (sandbox host), T11 (parity), T14 (`TestHost`) |
| OB-68, the router part | "retry until": a retryable failure past the attempt budget is retried at the backoff ceiling until the given time; after it, the call ends `given-up` | T4 |
| OB-69, the router part | a failed lookup gives `unknown`; a valid record with no mailbox gives `no-mailbox`, also when its substrate record is missing; a record with a mailbox gives the mailbox DID | T3 |

E2b also builds "deposit first" (change.md:599), which OB-17 and OB-49 rest on
in E4b, and which E3's acknowledgements use (T2).

**service-mailbox:** no criterion of its own. E2b changes what it built (the
sender path) only for tracked calls; T1 checks that plain `enqueue` and the
conversation outbox behave as before.

**roym-value-exchange:** none.

### 3.2 Schema versions

- WIT: a new interface `queued` in `syneroym:proxy@0.1.0` with the status
  record `call-status`, and a new function `delivery` with a record
  `delivery-info` in `syneroym:invocation@0.1.0`. The package versions stay:
  the product is not released, and no existing function or type changes.
- `QueuedCall` (the outbox payload,
  [proxy.rs:200](../../../../crates/rpc/src/proxy.rs#L200)) gains three fields
  with `#[serde(default)]`: `tracked`, `deposit_first`, `retry_until_ms`. A row
  written before E2b still parses.
- `DepositContext` (the parked row's context,
  [mailbox.rs:45](../../../../crates/router/src/proxy/mailbox.rs#L45)) gains
  `#[serde(default)] tracked: bool`.
- The new `queued_status` table has a `deposits` counter (P2); it is part of
  the new table, so it needs no migration of an old one.
- Two new tables in each service's `async.db`, created with `IF NOT EXISTS`
  when the router opens the queue (D-E2b-2). No migration: the product is not
  released.
- `DepositProof.proof_version` stays 1.
- No record type, card, Roym row or Hub change.

## 4. Behaviour-change audit

Everything not in this table stays as it is.

| Change | Where | Who sees it |
| --- | --- | --- |
| New WIT interface `syneroym:proxy/queued` (`enqueue-tracked`, `queued-status`, record `call-status`), in the `proxy-import` and `host-environment` worlds | [proxy.wit](../../../../crates/wit_interfaces/wit/proxy/proxy.wit), [host.wit:14](../../../../crates/wit_interfaces/wit/host/host.wit#L14) | Guests that import it (none in E2b except the test fixture) |
| New WIT function `invocation.delivery()` | [invocation.wit](../../../../crates/wit_interfaces/wit/invocation/invocation.wit) | Guests that call it (none in E2b except the fixture) |
| A tracked call writes a status row in the same transaction as its outbox row, and every outcome of a tracked row updates it in the same transaction as the queue change; `receiver_mailbox` keeps the last value that is not `unknown` | new `crates/router/src/proxy_outbox/queued_status.rs`; [outbox_forwarding.rs:120-181](../../../../crates/router/src/proxy/outbox_forwarding.rs#L120), [outbox_parked.rs:99-125](../../../../crates/router/src/proxy/outbox_parked.rs#L99) | The guest, through `queued-status` |
| A tracked call that the `enqueue` probe delivers (an `Ok` answer or `Disposition::Delivered`) records `delivered` with `receiver_mailbox = unknown`; a `Terminal` probe answer leaves no status row | [router.rs:596-629](../../../../crates/router/src/proxy/router.rs#L596) | The guest, through `queued-status` (P3) |
| A tracked call's status table is capped per service at 20,000 rows: `start` and `record_direct` both call `make_room`, which deletes the oldest settled rows; `start` refuses with `ProxyError::UnsupportedTarget` when only pending rows remain, and `record_direct` writes no row and still returns `Ok` because the call was delivered | new `crates/router/src/proxy_outbox/queued_status.rs` | The guest, through `enqueue-tracked` (P5, P12) |
| A tracked call with "deposit first" skips the `enqueue` probe for a remote target and is stored at once | [router.rs:596-628](../../../../crates/router/src/proxy/router.rs#L596) | The first attempt starts at the next worker tick (point 8); a same-node target keeps the probe (P8) |
| A tracked call with "deposit first" skips the 5 s direct attempt when the receiver has a mailbox, but only until its first deposit; after a failed deposit it makes that attempt (Q2, P2) | [mailbox.rs:234-277](../../../../crates/router/src/proxy/mailbox.rs#L234) | The receiver gets the call from its mailbox, not directly |
| A tracked call's deposit is sealed from a seed, and the router reads the `deposit` answer, checks it with `verify_stored`, and keeps a proof | [mailbox.rs:282-316](../../../../crates/router/src/proxy/mailbox.rs#L282) | The guest, through `queued-status`; counter `substrate.proxy.mailbox.stored_unverified` when the check fails |
| For a tracked parked row, the poll also returns the receipt, and a final receipt is added to its proof | [poll.rs:35-102](../../../../crates/router/src/proxy/mailbox/poll.rs#L35) | The guest, through `queued-status` |
| "Retry until": a retryable failure whose next `fail` would dead-letter the row is deferred to `now + max backoff` instead, while before the given time; at or after it, no new attempt starts | [outbox_forwarding.rs:120-181](../../../../crates/router/src/proxy/outbox_forwarding.rs#L120) | A tracked call to a receiver with no mailbox lives past about 10 hours; counter `substrate.proxy.outbox.retry_extended` |
| Status rows of calls that ended more than 14 days ago are deleted, at most 256 per service per worker tick | [outbox_forwarding.rs:84-93](../../../../crates/router/src/proxy/outbox_forwarding.rs#L84) | Nobody; the guest gets `none` after that |
| `replay_dead_letter` finds the queue key in the dead letter first and sets the status of that key back to `pending`; the two writes are not atomic | [proxy_outbox.rs:454](../../../../crates/router/src/proxy_outbox.rs#L454) | `roymctl svc proxy-outbox replay`; the guest (P6) |
| `resolve_peer` gives `addr: None` instead of an error when a record names no mailbox and its substrate lookup fails | [net_iroh.rs:262-263](../../../../crates/router/src/net_iroh.rs#L262) | Callers map both to `ServiceNotFound` as today (D-E2b-4); only the inner text of `resolve_iroh_addr`'s error changes |
| `ResolvedPeer` gains `record: SignedEndpointInfo` | [net_iroh.rs:180](../../../../crates/router/src/net_iroh.rs#L180) | Code only |
| `CallerContext` gains `delivery: Option<MailboxDelivery>`; only the puller sets it | [native.rs:23](../../../../crates/rpc/src/native.rs#L23), [message.rs:37](../../../../crates/router/src/mailbox_pull/message.rs#L37) | The guest, through `delivery()` |
| `ServiceProxy` gains `queued_status`, with a default body that refuses | [proxy.rs:387](../../../../crates/rpc/src/proxy.rs#L387) | Code only; the 20 other `ServiceProxy` impls keep the default |
| `AppHost` gains the `AppQueued` trait and `AppInvocation::delivery` | [lib.rs:152](../../../../crates/app_host/src/lib.rs#L152) | Code only; `GuestHost`, `NativeAppHost`, `TestHost` implement them |
| `roym_core::admit::delivery(host)` and `TestHost::set_delivery`, `set_queued_status`, `tracked_calls` | [admit.rs:55](../../../../crates/roym_core/src/admit.rs#L55), [testing.rs:121](../../../../crates/roym_core/src/testing.rs#L121) | Roym service tests (from E3) |
| `async_queue`: `TxQueue` gains `complete`, `fail`, `defer`, `enqueue_if_absent`; `Queue` gains `max_backoff_ms()` | [queue.rs:670](../../../../crates/async_queue/src/queue.rs#L670) | Code only; the `Queue` methods behave as before |

What does **not** change: plain `enqueue`, `call`, `call-all` and sagas; the
conversation outbox (it calls `deliver_or_deposit` and `poll_deposits`, which
keep their signatures and results); the deposit eligibility rules
(`deposit_sender`, `worth_a_deposit`); the deposit time-to-live; the poll
interval, the parked deadline and `judge`'s rules; the attempt budget and the
30-day row age for untracked rows; the puller's screening, acks and receipts;
`invocation.caller()`; every mailbox method and error code; every Roym service,
record, card and Hub screen.

## 5. Decisions this plan makes

### D-E2b-1. The WIT

In `crates/wit_interfaces/wit/proxy/proxy.wit`, after `interface saga`:

```wit
/// Queued calls whose outcome the calling service reads later. The same
/// delivery as `proxy.enqueue`, plus a status row that the host keeps until
/// 14 days after the call ends.
interface queued {
    use proxy.{call-target, call-options, proxy-error};

    record queue-options {
        /// When the receiver's signed record names a mailbox, deposit there
        /// at once, without a direct attempt. No effect otherwise.
        deposit-first: bool,
        /// Unix seconds. Keep retrying a receiver that cannot be reached
        /// past the attempt budget, at the backoff ceiling, until this time.
        /// No new attempt starts after it. The outbox's 30-day row age still
        /// applies.
        retry-until-secs: option<u64>,
    }

    /// What the router has learned about the receiver's mailbox so far.
    variant receiver-mailbox {
        /// A valid record named this mailbox (the mailbox node DID).
        mailbox(string),
        /// A valid record named no mailbox.
        no-mailbox,
        /// No attempt has read a valid record yet. A later attempt that reads
        /// one replaces this value; a later `unknown` attempt keeps the last
        /// one that is not `unknown` (P7).
        unknown,
    }

    record rejection {
        code: string,
        /// True only for a `rejected` receipt the receiver signed.
        signed: bool,
    }

    variant queued-state {
        pending,
        deposited,
        delivered,
        rejected(rejection),
        given-up,
    }

    record call-status {
        state: queued-state,
        receiver-mailbox: receiver-mailbox,
        /// One `DepositProof` JSON text per kept deposit, oldest first. A
        /// proof gains its final receipt when the receipt comes.
        deposit-proofs: list<string>,
    }

    /// `proxy.enqueue`, with a status row. The same checks and refusals.
    enqueue-tracked: func(
        target: call-target,
        %interface: string,
        method: string,
        params: string,
        options: option<call-options>,
        queue: queue-options,
    ) -> result<_, proxy-error>;

    /// The status of this service's tracked call with this idempotency key.
    /// None when there is no such call, or its row was removed 14 days after
    /// the call ended.
    queued-status: func(idempotency-key: string)
        -> result<option<call-status>, proxy-error>;
}

world proxy-import {
    import proxy;
    import queued;
}
```

`host.wit`'s `host-environment` world gains
`import syneroym:proxy/queued@0.1.0;`, so `host.rs`'s `bindgen!` makes a
`queued::Host` trait. The guest module `wit_interfaces/src/proxy.rs` already
generates `proxy-import`, so it gets `queued` with no new file.

WIT does not allow a type and a function with the same name. The record is
`call-status` (Rust `queued::CallStatus`); the function keeps the name
`queued-status` that change.md:602 and E3 use (P1). S7 runs
`wasm-tools component wit crates/wit_interfaces/wit/proxy` before any Rust is
written.

In `invocation.wit`, inside `interface invocation`:

```wit
    record delivery-info {
        /// The mailbox node DID the message came from.
        mailbox: string,
        /// When the mailbox stored the message (its `claim` answer).
        stored-at-secs: u64,
    }

    /// None for a call that did not come from a mailbox.
    delivery: func() -> option<delivery-info>;
```

The option name `no-mailbox` is used instead of change.md:602's `none`, so the
WIT case cannot be read as `option`'s `none`. E3's `mailbox_of:` row still
stores `none` (change.md:722); E3 maps it.

### D-E2b-2. The status store

A new module `crates/router/src/proxy_outbox/queued_status.rs`
(`proxy_outbox.rs` is 678 lines, so it gets a sibling directory). Two tables in
the same `async.db` as the outbox, so a status change and a queue change commit
together through `Queue::transaction`
([queue.rs:287](../../../../crates/async_queue/src/queue.rs#L287)), the
existing way for "an owner whose own tables live in the same file":

```sql
CREATE TABLE IF NOT EXISTS queued_status (
    idempotency_key  TEXT PRIMARY KEY,
    state            TEXT NOT NULL,     -- pending|deposited|delivered|rejected|given-up
    reject_code      TEXT,
    reject_signed    INTEGER,
    receiver_mailbox TEXT,              -- a DID, 'no-mailbox', or NULL for unknown
    deposits         INTEGER NOT NULL DEFAULT 0,  -- deposits made for this call
    updated_at_ms    INTEGER NOT NULL,
    settled_at_ms    INTEGER            -- set when the call ends
);
CREATE INDEX IF NOT EXISTS queued_status_settled ON queued_status(settled_at_ms);
CREATE TABLE IF NOT EXISTS queued_deposits (
    idempotency_key  TEXT NOT NULL,
    deposit_id       TEXT NOT NULL,
    seq              INTEGER NOT NULL,  -- 1, 2, ... in deposit order
    proof_json       TEXT NOT NULL,
    PRIMARY KEY (idempotency_key, deposit_id)
);
```

- **Schema.** `ProxyOutbox::queue_for`
  ([proxy_outbox.rs:201](../../../../crates/router/src/proxy_outbox.rs#L201))
  runs `ensure_schema` once, right after `Queue::open_encrypted`, inside the
  same `spawn_blocking`.
- **Write order.** Every write for a tracked row is one transaction: the status
  change and the queue change together. So the status never says more than the
  queue did. This needs four small `TxQueue` methods in `async_queue`
  (`complete`, `fail`, `defer`, `enqueue_if_absent`); each reuses the body of
  its `Queue` method, moved into a private function over a `&Connection`
  (`Transaction` derefs to it). `TxQueue::park` and `unpark` already exist
  ([parked.rs:66-79](../../../../crates/async_queue/src/queue/parked.rs#L66)).
  An untracked row keeps the plain `Queue` calls, so its path has no extra
  write.
- **Start.** `ProxyOutbox::store` for a tracked call runs
  `enqueue_if_absent` and `start(key)` in one transaction. `start` inserts the
  row as `pending` with `deposits = 0`, or, when a row with this key exists and
  has ended, sets it back to `pending`, clears `settled_at_ms` and sets
  `deposits = 0`. It keeps the kept proofs. When `enqueue_if_absent` finds a
  pending row, the status row is not touched.
- **Probe delivery (P3).** `enqueue_call` delivers through its short probe
  before `store` runs. For a tracked call, an `Ok` answer or
  `Disposition::Delivered` runs `record_direct(key)`, which inserts the row as
  `delivered`, `settled_at_ms = now`, `receiver_mailbox = NULL` and
  `deposits = 0`. It inserts only when no row exists or the existing row has
  ended (`settled_at_ms` is set). It never changes a live row (`pending` or
  `deposited`) and never deletes proofs (P13): the probe runs before `store`'s
  dedup, so a second enqueue with a key whose first copy is still queued must
  not clobber that call's state or proofs. The probe reads no record for this
  value, so the guest sees `unknown`. `record_direct` runs before
  `enqueue_call` returns; when it fails, the router logs the error and still
  returns `Ok`, because the call was delivered. A `Disposition::Terminal`
  probe answer returns the error to the guest and writes no row. `Retry` or a
  probe timeout calls `store`, which starts the row as `pending`.
- **Keep time.** `prune(now)` deletes the status row and its proofs where
  `settled_at_ms < now - 14 days`, at most 256 rows per service per tick
  (`WHERE idempotency_key IN (SELECT … LIMIT 256)`). `drain_outboxes_once`
  calls it once per service per tick
  ([outbox_forwarding.rs:84-93](../../../../crates/router/src/proxy/outbox_forwarding.rs#L84)).
  The 14 days are the mailbox's receipt keep time (change.md:602). A
  dead-lettered row also counts as ended.
- **The per-service cap (P5).** `MAX_STATUS_ROWS_PER_SERVICE = 20_000`, twice
  `max_pending_rows` (10,000). One private `make_room` function, called by
  `start` and `record_direct`, checks it: when the service is at the cap, the
  same transaction first deletes its oldest settled rows and their proofs, as
  many as needed to make room for one. When no settled row exists, `start`
  refuses with `ProxyError::UnsupportedTarget`, like `store` does for the
  pending cap; `record_direct` writes no row and still returns `Ok`, because
  the call was delivered, and logs it (P12). So no write path can pass the
  cap, and a loop of ended tracked calls cannot fill the disk. The cap is not
  configurable in E2b; section 8 records it as an operator limit.
- **Read.** `ProxyOutbox::queued_status(service_id, key)` uses
  `existing_queue_for` ([proxy_outbox.rs:375](../../../../crates/router/src/proxy_outbox.rs#L375)),
  so a read never creates an `async.db`; no file gives `Ok(None)`.
- **`receiver_mailbox` (P7).** A write from an attempt that learned
  `Mailbox(did)` or `NoMailbox` replaces the stored value. A write from an
  attempt that learned `Unknown` does not change it:
  `receiver_mailbox = COALESCE(?new, receiver_mailbox)`. So `unknown` means
  "no attempt has learned anything yet", and a later failed lookup does not
  erase an earlier fact.
- **The proof cap (Q3 (a)).** `add_proof` inserts only while the call has fewer
  than 16 rows in `queued_deposits`. A name for the number:
  `MAX_KEPT_PROOFS_PER_CALL = 16`. A proof is about 87 KB as base64url, so one
  call keeps at most about 1.4 MB.

### D-E2b-3. Tracked sending, in the router

The router keeps one delivery path. A new internal function returns more than
`Delivery`, and the existing public path drops the extra:

```rust
/// How a queued call may use the receiver's mailbox.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::proxy) struct SendMode {
    /// Seal from a seed and keep a deposit proof.
    pub keep_proof: bool,
    /// Deposit without a direct attempt when the receiver has a mailbox.
    /// Set only for the call's first deposit (P2).
    pub deposit_first: bool,
}

/// One attempt, and what it learned.
pub(in crate::proxy) struct Attempt {
    pub outcome: Result<Delivery, ProxyError>,
    pub receiver_mailbox: ReceiverMailbox,
    pub proof: Option<DepositProof>,
}
```

- `deliver_or_deposit_inner(req, max_wait)` becomes
  `self.send(req, max_wait, SendMode::default()).await.outcome`. The
  conversation outbox and plain `enqueue` rows use it, as today.
- `send` is today's `deliver_resolved` plus the `receiver_mailbox` it learned:
  a same-node receiver gives `Unknown`; `resolve_peer` failing gives `Unknown`;
  a record with a mailbox gives `Mailbox(did)`; a record without gives
  `NoMailbox`.
- `deliver_to_peer` takes the `SendMode`. With `deposit_first` and both a
  mailbox and an eligible sender, it deposits first; when the deposit fails, it
  makes today's short direct attempt (Q2 (a)). Without `deposit_first`, it runs
  as today. `settle_pending` passes `deposit_first` only while the call's
  `deposits` counter is 0, so a row that comes back after an unsigned
  `rejected(call_failed)` makes the direct attempt first and reaches
  `rejected { call_failed }` (P2).
- `deposit` takes `keep_proof`. With it, it calls `seal_seeded`
  ([message.rs:301](../../../../crates/mailbox_format/src/message.rs#L301))
  instead of `seal`, parses the `deposit` answer as a `Receipt`, and checks it
  with `receipt.verify_stored(&StoredFacts::for_deposit(&mailbox.service_id,
  &sealed.sent.sender_master_did, &sealed.deposit))`. When the check passes,
  it builds the `DepositProof` (`receiver_record` is the JSON text of
  `peer.record`; `final_receipt: None`). When the answer does not parse or does
  not verify, the deposit still counts, as today, no proof is kept, and the
  counter `substrate.proxy.mailbox.stored_unverified` grows. Each of the two
  `TTL_TOO_LONG` tries seals again with a new seed. The test-only
  `seal_seeded_with` of E2a stays test-only: E2b's router tests use a real
  mailbox store, so they need no fixed seed (E2a §6.2 asked E2b to decide).
- **The poll.** `poll_deposits_inner` is split: a new
  `poll_receipts(sender_service_id, contexts) -> Vec<(DepositStatus,
  Option<Receipt>)>` does the work, and `poll_deposits_inner` maps it to the
  status alone. `poll_chunk` keeps the receipt beside the status. The parked
  pass uses `poll_receipts` and, for a row whose `DepositContext.tracked` is
  set, adds a `delivered` or a `rejected` receipt (signed or not) to the proof
  of that deposit id, if one is kept. An `expired` or `unknown` receipt is not
  added: it is not final (change.md:656).
- **Mailbox DID in the proof.** `StoredFacts.mailbox` is the mailbox node DID
  (`EndpointMailbox.service_id`), the same value E2a's mailbox signs with.
- **The probe (P8).** `enqueue_call` skips the probe for a tracked call with
  `deposit_first` only when `self.registry.lookup(&target, &call.interface)`
  finds no local endpoint, the same check `deliver_resolved` makes. A
  same-node target keeps the probe and is delivered at once.

### D-E2b-4. `resolve_peer` and the receiver record

- `ResolvedPeer` gains `record: SignedEndpointInfo`, the record `record_of`
  returned. The deposit proof needs it as JSON text.
- `substrate_mechanisms` for a record with no mailbox: a failed substrate lookup
  now gives no mechanisms and a `debug!` line, instead of an error. So
  `resolve_peer` returns `Ok(ResolvedPeer { addr: None, mailbox: None, .. })`
  and the router reads `no-mailbox`.
- Every caller already handles `addr: None` the same way as an error
  (grep of D-E2b-8):
  - `resolve_peer_target` ([router.rs:306-313](../../../../crates/router/src/proxy/router.rs#L306))
    maps both to `ServiceNotFound`.
  - `deliver_to_peer` with no mailbox maps `addr: None` to `ServiceNotFound`
    ([mailbox.rs:245-248](../../../../crates/router/src/proxy/mailbox.rs#L245)).
  - `resolve_iroh_addr` ([net_iroh.rs:298-304](../../../../crates/router/src/net_iroh.rs#L298))
    returns its own "No valid Iroh mechanism found" error instead of the lookup
    error. Its callers log the error text only.
  - Tests: `net_iroh/tests.rs:72,83,94,115` and
    `substrate/tests/mailbox_record_e2e.rs:158,174,178`. S2 runs them; none
    expects an error for this case, so none needs a change (review round 1).
- `ResolvedPeer` literals: [net_iroh.rs:291](../../../../crates/router/src/net_iroh.rs#L291)
  and the two test helpers `peer` and `peer_without_mailbox`
  ([mailbox_helpers.rs:227-240](../../../../crates/router/src/proxy/tests/mailbox_helpers.rs#L227)).
  The helpers use the record they already build with
  `test_support::sleeping_peer_record`.

### D-E2b-5. Settling a tracked row

The outbox settle code stays a table of small cases. One new function,
`settle_tracked(queue, item, key, change)`, runs one transaction with a status
change and a queue change. It keys the status write on `item.queue_key`, which
every claimed item has, not on the parsed payload (P6). The table:

| Event | Status | Queue change |
| --- | --- | --- |
| `Delivery::Direct`, or a `Delivered` disposition | `delivered`, ended | `complete` |
| `Delivery::Deposited`, with a proof | `deposited`; proof added; `deposits + 1` | `park` |
| `Delivery::Deposited`, no proof | `deposited`; `deposits + 1` | `park` |
| Retryable error, before "retry until", budget left | `pending` | `fail` (not terminal), as today |
| Retryable error, before "retry until", budget spent | `pending` | `defer(now + max backoff)` (D-E2b-6) |
| Retryable error, no "retry until", budget spent | `given-up`, ended | `fail`, which dead-letters |
| Terminal `Callee` error | `rejected { call_failed, unsigned }`, ended (Q5) | `fail(terminal)` |
| Other terminal error, row too old, claimed too often, unreadable payload, target gone, "retry until" passed | `given-up`, ended | `fail(terminal)` |
| Undeployed service, before the payload is read | `given-up`, ended | `complete` (by key, P6) |
| Parked: signed `delivered` receipt | `delivered`, ended; receipt added to the proof | `complete` |
| Parked: signed `rejected` receipt | `rejected { code, signed }`, ended; receipt added | `fail(terminal)` |
| Parked: `Retry` | `pending`; an unsigned `rejected` receipt is added to the proof | `unpark` |
| Parked: `Waiting` | no write | `park` again, as today |
| Parked: row too old | `given-up`, ended | `fail(terminal)` |

Every row also writes `receiver_mailbox` from the attempt, when there was an
attempt, with `COALESCE(?new, receiver_mailbox)` (P7). A parked poll does not
change it. `deposits` is raised by one in the same transaction as the `park` of
a deposit, whether or not a proof was kept (P2). "Budget spent" is
`item.attempts + 1 >= queue.max_attempts()`, the same test `Queue::fail` makes
([queue.rs:460](../../../../crates/async_queue/src/queue.rs#L460)).

Every terminal path uses `settle_tracked`, including the three checks in
`settle_pending` that run before the payload is read (undeployed, claimed too
often, too old) and the unreadable-payload case. The update by key matches no
row for an untracked call, so it costs one cheap statement on an end that is
already rare. Without this, a tracked row ended on one of those paths kept
`pending` for ever, and `prune` never removed it because it was not settled.

`replay_dead_letter` reads the queue key of the dead letter first
(`queue.dead_letters()`), replays it, then resets the status of that key to
`pending`. The two steps are not atomic; the next attempt writes the status
again anyway (P6).

A crash between two transactions loses nothing: the row comes back after the
visibility timeout, and the next attempt writes the status again. A second
delivery is safe, because the receiver fence runs the call once.

### D-E2b-6. Retry until

- `QueuedCall.retry_until_ms: Option<i64>`, from `retry-until-secs * 1000`
  (saturating). A value in the past is accepted: the call then gets its first
  attempt and no extension.
- **No new attempt after it.** At the top of `settle_pending`, after the
  existing claim-count and age checks
  ([outbox_forwarding.rs:129-138](../../../../crates/router/src/proxy/outbox_forwarding.rs#L129)),
  a tracked row with `now >= retry_until_ms` ends `given-up` with
  `fail(terminal)`. So a demand is never sent after its `answer_by_secs`.
- **Deposit first stops after one deposit (P2).** `settle_pending` reads the
  status row's `deposits` and passes
  `SendMode.deposit_first = call.deposit_first && deposits == 0`. The
  `deposits` counter is raised in the same transaction as the park (D-E2b-2 and
  D-E2b-5). A row that returns after an unsigned `rejected(call_failed)` then
  makes its direct attempt first, which is what ends it `rejected` (Q5).
- **Past the budget.** In `settle_failed_delivery`
  ([outbox_forwarding.rs:162](../../../../crates/router/src/proxy/outbox_forwarding.rs#L162)),
  a `Retry` disposition with the budget spent and `now < retry_until_ms` calls
  `defer(id, now + max_backoff_ms)` instead of `fail`. `defer` charges no
  attempt and un-counts the claim
  ([queue.rs:306](../../../../crates/async_queue/src/queue.rs#L306)), so the
  claim-count bound does not fire. The new `Queue::max_backoff_ms()` reads the
  configured ceiling (`queue_max_backoff_secs`, default 900 s,
  [roles.rs:137](../../../../crates/core/src/config/roles.rs#L137)) beside
  `max_attempts()`. Counter `substrate.proxy.outbox.retry_extended`.
- **The 30-day age** (`MAX_ROW_AGE_MS`,
  [proxy_outbox.rs:55](../../../../crates/router/src/proxy_outbox.rs#L55))
  still ends every row, so no clamp is needed.
- **Parked rows are not cut.** A deposit already stored is the evidence, and its
  final receipt is still useful after the time. The parked row waits until its
  own deadline, as today. When it comes back as due after "retry until", the
  check above ends it.

### D-E2b-7. The host functions

- **Sandbox.** A new file
  `crates/sandbox_wasm/src/host_capabilities/capabilities_queued.rs`
  (`capabilities_proxy.rs` is 495 lines) with `impl queued::Host for
  HostState`. `enqueue-tracked` reuses the checks and the `QueuedCall` build of
  `enqueue` ([capabilities_proxy.rs:217-320](../../../../crates/sandbox_wasm/src/host_capabilities/capabilities_proxy.rs#L217)):
  that code moves into a helper `queued_call(...) -> Result<QueuedCall, _>`
  that both use, and `enqueue-tracked` sets `tracked`, `deposit_first` and
  `retry_until_ms`. `queued-status` calls
  `ServiceProxy::queued_status(&self.component_id, &key)`. `read_only`
  instances are refused for `enqueue-tracked` as for `enqueue`; `queued-status`
  is a read and is allowed. `engine/init.rs` adds
  `queued::add_to_linker` ([init.rs:396-414](../../../../crates/sandbox_wasm/src/engine/init.rs#L396)).
- **`delivery()`** in `impl invocation::Host for HostState`
  ([capabilities_services.rs:95](../../../../crates/sandbox_wasm/src/host_capabilities/capabilities_services.rs#L95)):
  `None` for `InvocationOrigin::Local`; for `Wire`, `self.caller.delivery`
  mapped to `DeliveryInfo`. The origin check matters: a guest that handles a
  mailbox delivery and calls a sibling forwards its caller, and the sibling's
  call is `Local`, so the sibling sees `None`.
- **Rpc types.** `syneroym_rpc::proxy` gains `ReceiverMailbox`,
  `QueuedState`, `QueuedStatus { state, receiver_mailbox, deposit_proofs:
  Vec<String> }` and `ServiceProxy::queued_status` with a default body that
  answers `Err(Internal("this proxy has no durable outbox behind it"))`, the
  same as `enqueue`. `ProxyRouter` overrides it.
- **`app_host`.** A new trait `AppQueued { enqueue_tracked, queued_status }` in
  the `AppHost` supertrait, beside `AppRevocations`, and
  `AppInvocation::delivery`. `types.rs` re-exports the WIT types as
  `queued::{QueueOptions, CallStatus, QueuedState, ReceiverMailbox, Rejection}`
  and `invocation::DeliveryInfo`. `GuestHost` calls the generated `queued::*`
  and `inv::delivery()`.
- **Native shim.** `NativeAppHost` delegates to the sandbox's `HostState`
  implementation, as for revocations: new files
  `crates/app_host_native/src/host/queued.rs` and, if a conversion is needed,
  `convert/queued.rs`. `delivery` goes into the existing `impl AppInvocation
  for NativeAppHost` ([host.rs:705](../../../../crates/app_host_native/src/host.rs#L705));
  `host.rs` is 746 lines and gains about 8.
- **`roym_core`.** `admit::delivery<H: AppHost>(host) -> Option<Delivery>`
  with `Delivery { mailbox: String, stored_at_secs: u64 }`, beside
  `admit::caller` ([admit.rs:55](../../../../crates/roym_core/src/admit.rs#L55)).
- **`TestHost`** ([testing.rs](../../../../crates/roym_core/src/testing.rs)):
  `set_delivery(Option<DeliveryInfo>)`; `impl AppQueued` that records each
  `enqueue_tracked` call (readable through `tracked_calls()`) and answers
  `queued_status` from `set_queued_status(key, Option<queued::CallStatus>)`.
  The existing `AppProxy::enqueue` stays `unimplemented!()`.
- **Fixture.** `test-components/dual-build-fixture` gains two dispatch methods:
  one that returns `delivery()` as JSON, and one that calls `enqueue-tracked`
  and then `queued-status`. They drive the parity tests (T11, T12). Its
  `wit/world.wit` gains `import syneroym:proxy/queued@0.1.0;`, and
  `src/guest.rs`'s `with:` map gains
  `"syneroym:proxy/queued@0.1.0": syneroym_wit_interfaces::proxy::syneroym::proxy::queued`
  (P4).

### D-E2b-8. The puller passes the stored time, and the callers of every changed signature

- `delivery_caller(opened, now)` becomes
  `delivery_caller(opened, mailbox, stored_at_secs, now)` and sets
  `caller.delivery = Some(MailboxDelivery { mailbox, stored_at_secs })`. The
  mailbox is `pass.fact.mailbox`; the time is `claimed.deposited_at_secs`.
  `deliver` ([message.rs:180](../../../../crates/router/src/mailbox_pull/message.rs#L180))
  gains the `ClaimedMessage` time as a parameter, passed from `handle`
  ([message.rs:100](../../../../crates/router/src/mailbox_pull/message.rs#L100)).
- `MailboxDelivery { mailbox: String, stored_at_secs: u64 }` lives in
  `crates/rpc/src/native.rs` beside `CallerProof`. `CallerContext` stays
  never-serialized ([native.rs:15-21](../../../../crates/rpc/src/native.rs#L15)).
- **Callers to update, by grep.** S0 runs these and writes the counts into the
  PR description:

```sh
grep -rn "on_behalf_did:" crates apps test-components --include='*.rs'        # CallerContext literals (62 lines, 34 files)
grep -rn "QueuedCall {" crates apps test-components --include='*.rs'          # 5 literals
grep -rn "ResolvedPeer {" crates --include='*.rs'                             # 3 literals
grep -rn "resolve_peer(" crates --include='*.rs'                              # 4 callers + tests
grep -rn "delivery_caller(\|fn deliver(" crates/router/src/mailbox_pull        # the puller
grep -rn "impl.*AppInvocation for\|impl.*AppRevocations for" crates test-components --include='*.rs'  # 3 hosts
grep -rn "poll_deposits_inner\|deliver_or_deposit_inner\|fn deposit(" crates/router/src --include='*.rs'
```

  The `QueuedCall` literals today:
  [capabilities_proxy.rs:310](../../../../crates/sandbox_wasm/src/host_capabilities/capabilities_proxy.rs#L310),
  [router.rs:41](../../../../crates/router/src/proxy/router.rs#L41),
  [proxy_outbox.rs:492](../../../../crates/router/src/proxy_outbox.rs#L492),
  [helpers.rs:317](../../../../crates/router/src/proxy/tests/helpers.rs#L317),
  [outbox_mailbox.rs:17](../../../../crates/router/src/proxy/tests/outbox_mailbox.rs#L17).
  Each takes `..Default::default()` if `QueuedCall` can derive `Default`
  (`QueuedTarget` needs one), else the three new fields.
- **The vendored `invocation.wit` copies (P4).** Eight crates keep a regular
  file copy under `wit/deps/invocation/invocation.wit`; `proxy.wit` is already
  a symlink in all of them. S7 replaces the eight copies with symlinks to
  `crates/wit_interfaces/wit/invocation/invocation.wit`. The fixture's path is
  at the same depth as its `proxy` link.

## 6. Step-by-step changes

Each step builds, and its tests pass, before the next starts. One commit per
step.

### 6.0 Step S0 — Start

Start on `feat/m08e-e2b-send-path-stored-time` (see **Size and PRs**). Re-check
the links of this plan on the current base at `8c436f63`. Run the greps of
D-E2b-8 and note the counts. Record the component sizes before any change
(section 7.4): `mise run build:roym` and `ls -l` of each Roym `.wasm` and the
fixture.

### 6.1 Step S1 — `async_queue`: transaction methods and the backoff getter

`TxQueue::{complete, fail, defer, enqueue_if_absent}`, each reusing the body of
its `Queue` method through a private function over `&Connection`;
`Queue::max_backoff_ms()`. Unit tests T15.

### 6.2 Step S2 — `resolve_peer` and the receiver record (OB-69, router part)

D-E2b-4. `ReceiverMailbox` in `syneroym_rpc::proxy`. Tests T3 and the existing
`net_iroh` and `mailbox_record_e2e` tests.

### 6.3 Step S3 — The status store

D-E2b-2: `proxy_outbox/queued_status.rs`, the schema in `queue_for`, `store`
for a tracked call, `record_direct`, `prune`, the per-service cap,
`replay_dead_letter` (by queue key), `ProxyOutbox::queued_status` and
`ServiceProxy::queued_status`. `QueuedCall` gains its three fields.
Unit tests T5.

### 6.4 Step S4 — Tracked sending and the proof (OB-51, router part)

D-E2b-3 and D-E2b-5: `SendMode`, `Attempt`, deposit first (first deposit
only, P2), the seeded seal, the `stored` check, the proof, the poll with
receipts, `settle_tracked`, the probe skip for a remote target (P8) and
`record_direct` for a probe delivery (P3). Tests T1, T2, T6, T7.

### 6.5 Step S5 — Retry until (OB-68, router part)

D-E2b-6. Test T4.

### 6.6 Step S6 — The stored time (OB-63, router part)

`MailboxDelivery`, `CallerContext.delivery` and every literal (D-E2b-8), the
puller change. Test T9.

### 6.7 Step S7 — WIT and the hosts (OB-51 host part, OB-63)

D-E2b-1 and D-E2b-7: the WIT, the sandbox host, `app_host`, the native shim,
`roym_core`, `TestHost`, the fixture. Before any Rust, run
`wasm-tools component wit crates/wit_interfaces/wit/proxy` and confirm the
`queued` interface parses (P1). Replace the eight vendored `invocation.wit`
files with symlinks to the shared file (P4). Add the `queued` import to the
fixture's `wit/world.wit` and the `with:` map in its `src/guest.rs`. `mise run
build:roym` and the fixture build before the parity tests. Tests T8, T10, T11,
T12, T13, T14. Record the component sizes after (section 7.4).

### 6.8 Step S8 — Docs

- The obligations change doc: the Deviations of section 2.3; the two Facts rows
  (change.md:228, 232); the OB-51, OB-63, OB-68, OB-69 rows name their E2b
  test files; the E2b line of the Tasks list (change.md:1352) is ticked; the
  front matter's `demo` list gains
  `- none: no screen, command or working path a viewer can see changes (new host functions that no Roym service calls yet)`;
  `living-docs-touched` keeps its entries.
- The service mailbox change doc: the pointer row of section 2.3.
- The living docs of section 9.
- task.md: if the owner's answers move anything between slices, its E2b and E3
  bullets say so, and so do the Tasks list and a Deviations row (E2a P7).
- status.md: the E2b row.

### 6.9 Step S9 — Verify

`mise run verify` with no `--skip`, in the background. Record its summary in
status.md.

## 7. Tests and checks

### 7.1 Tests

| Id | Test | File | Criterion |
| --- | --- | --- | --- |
| T1 | Unchanged paths: a plain `enqueue` to a receiver with a mailbox still makes the 5 s direct attempt first and deposits only after it fails; its deposit is sealed with `seal` (no proof), and no `queued_status` row exists; the conversation outbox's `deliver_or_deposit` and `poll_deposits` give the same results as before | `crates/router/src/proxy/tests/outbox_mailbox.rs` (existing cases, plus one assert that no status row exists) | regression |
| T2 | Deposit first: a tracked call with `deposit_first` to a receiver with a mailbox and a working address is deposited without a direct attempt (the receiver's direct handler counts 0 calls), its status is `deposited` with one proof, and `enqueue_call` stored it without a probe; with the mailbox down, the call is delivered directly (Q2 (a)) and the status is `delivered` with no proof; to a receiver with no mailbox, `deposit_first` has no effect and the call is delivered directly; a same-node target with `deposit_first` is delivered by the probe and reads `delivered` (P8); after an `expired` receipt the next attempt is direct first (the receiver's direct handler counts 1) and, when that fails, a second deposit adds a second proof (P2) | new `crates/router/src/proxy/tests/tracked.rs` | change.md:599 |
| T3 | `receiver_mailbox`: a record with a mailbox gives `Mailbox(did)`; a record with no mailbox and a working substrate gives `NoMailbox`; a record with no mailbox whose substrate lookup fails gives `NoMailbox` and `ServiceNotFound` (D-E2b-4); a registry that fails (`test_support::dead_registry_url`) and no stored record give `Unknown`; a same-node receiver gives `Unknown`; a later `Unknown` attempt keeps an earlier `NoMailbox` (P7; the router keeps the last value that is not `unknown`) | `crates/router/src/proxy/tests/tracked.rs`, and `crates/router/src/net_iroh/tests.rs` for the `resolve_peer` case | OB-69 (router) |
| T4 | Retry until, with `outbox_sender_node(max_attempts: 3)` and a receiver with no mailbox that is down: (a) without "retry until", the row dead-letters after 3 attempts and the status is `given-up`; (b) with "retry until" one hour ahead, after 3 failed attempts the row is deferred by the max backoff (not dead-lettered), `attempts` stays at 2, and the status is `pending`; then the receiver comes up and the next attempt delivers: `delivered`; (c) with "retry until" passed, the next due row ends `given-up` without an attempt (the receiver counts 0 calls); (d) a parked row whose "retry until" passes keeps waiting for its receipt and ends `delivered` when the receipt comes; (e) `claim_count` stays within the budget through several defers | `crates/router/src/proxy/tests/tracked_retry.rs` | OB-68 (router) |
| T5 | Status store, with an in-memory queue: `start` makes `pending` with `deposits = 0`; `start` on an ended row resets it to `pending`, clears `settled_at_ms` and `deposits`, and keeps its proofs; `start` while a row is pending does not touch the status; `record_direct` makes `delivered` with `receiver_mailbox = NULL`; it inserts only when no row exists or the row ended, so a live row keeps its state and proofs (P13); each settle of D-E2b-5's table writes the named state, and a park raises `deposits` by one with or without a proof; `add_proof` stops at 16 and the 17th is not kept; a final receipt is added to the proof with the same deposit id only; `prune` removes rows ended more than 14 days ago, at most 256 per service, and keeps a row that ended 13 days ago and every pending row; `start` at `MAX_STATUS_ROWS_PER_SERVICE` deletes the oldest settled row first, and refuses with `UnsupportedTarget` when no settled row exists; `record_direct` at the cap deletes the oldest settled row first, and writes no row and still succeeds when no settled row exists (P12); a status change and a queue change roll back together when the closure fails | `crates/router/src/proxy_outbox/queued_status/tests.rs` | OB-51 (unit) |
| T6 | Proofs: a tracked deposit at a real mailbox store (the helpers' `SenderNode`) keeps a proof that `DepositProof::check` accepts with the receiver record's facts; a mailbox that answers an unsigned `stored` gives `deposited` with no proof and the counter grows; after the receiver acks `delivered`, the next poll adds the signed receipt to the proof and the state is `delivered`; an `expired` receipt is not added, the row goes back to direct attempts, the next attempt is direct first, and when that fails the next deposit adds a second proof with a new deposit id (oldest first); an unsigned `rejected(call_failed)` is added as the final receipt, and a call with `deposit_first: true` ends `rejected { call_failed, unsigned }` through the direct path (Q5, P2) | `crates/router/src/proxy/tests/tracked.rs` | OB-51 (router), change.md:602 |
| T7 | `queued_status` through `ServiceProxy`: an unknown key gives `None`; a service with no `async.db` gives `None` and creates no file; a replayed dead letter reads `pending` again; a tracked call that the probe delivered with an `Ok` answer or `Disposition::Delivered` reads `delivered` with `receiver_mailbox = unknown`; a `Terminal` probe answer leaves no row; a `Retry` or timed-out probe reads `pending` | `crates/router/src/proxy/tests/tracked.rs` | OB-51 (P3) |
| T8 | The sandbox host: `enqueue-tracked` refuses what `enqueue` refuses (no key, a key over the limit, a read-only instance); `queued-status` passes the component id and the key to the proxy and maps every state, `receiver_mailbox` value and `CallStatus` field | `crates/sandbox_wasm/src/host_capabilities/tests/tests_queued.rs` (new, listed in `tests.rs`) | OB-51 (host) |
| T9 | The puller: in `a_message_is_delivered_as_its_sender_and_acked_delivered` ([messages.rs:37](../../../../crates/router/src/mailbox_pull/tests/messages.rs#L37)), the dispatched caller's `delivery` is the mailbox DID of the pass and the claimed `deposited_at_secs`; a direct (non-mailbox) dispatch in the same file has `delivery: None` | `crates/router/src/mailbox_pull/tests/messages.rs` | OB-63 (puller) |
| T10 | `delivery()` in the sandbox host: a `Wire` instance whose caller has `delivery` answers it; a `Wire` instance without answers `None`; a `Local` instance whose caller has `delivery` answers `None` | a case in the existing `crates/sandbox_wasm/src/host_capabilities/tests/tests_services.rs` (it already builds `HostState` with a caller, whose `CallerContext` literal also gains `delivery: None`) | OB-63 (shim) |
| T11 | Parity: the fixture's `delivery` method answers the same JSON in both builds for a `host_for_wire` caller with `delivery`, one without, and a `host_for` (local) caller with `delivery` | `crates/app_host_native/tests/dual_build_parity/delivery.rs` | OB-63 (shim) |
| T12 | Parity: the fixture's tracked method makes the same `enqueue_tracked` call on the stub proxy in both builds (`stub_proxy.rs` records it with its options), and both builds read the same `call-status` the stub answers, for every state and `receiver_mailbox` value | `crates/app_host_native/tests/dual_build_parity/queued.rs` | OB-51 (host) |
| T13 | Substrate end to end: two nodes and a mailbox node (the `mailbox_service_e2e` setup); the receiver's node is stopped; a guest-free native drive makes a tracked call with `deposit_first` through `ServiceProxy::enqueue`; the status read gives `deposited` with one proof that checks; the receiver's node starts, pulls, and the status read gives `delivered` with the receipt in the proof; the receiving service saw `delivery` with the mailbox DID and a stored time equal to the proof's `stored_receipt.at_secs` | `crates/substrate/tests/mailbox_tracked_e2e.rs` (new; uses `common::SubstrateNode` and `alloc_ports`) | OB-51, OB-63 (substrate) |
| T14 | `TestHost`: `set_delivery` is what `admit::delivery` returns, and `None` by default; `tracked_calls` lists each `enqueue_tracked` with its options; `queued_status` answers what `set_queued_status(key, Option<CallStatus>)` set, `None` for another key | `crates/roym_core/src/testing/tests.rs` (or the crate's existing test module for `testing`) | OB-63 (service test through `TestHost`) |
| T15 | `async_queue`: each `TxQueue` method has the same effect as its `Queue` method (one case each, compared on `all()` and `dead_letters()`), and a failing closure rolls back both; `max_backoff_ms` equals the configured ceiling | `crates/async_queue/src/queue/tests/tx.rs` | — |

No Playwright test and no demo story: nothing a viewer can see changes
(section 9).

### 7.2 Checks

- `python3 .github/scripts/check-planning-refs.py` exits 0 over the changed
  `.rs` and `.wit` files (comment rule). It is the gate CI runs.
- `wasm-tools component wit crates/wit_interfaces/wit/proxy` exits 0 before any
  Rust is written, so the type and function names do not collide (P1).
- The greps of D-E2b-8 show no literal left without the new field.
- The eight `wit/deps/invocation/invocation.wit` files are symlinks to
  `crates/wit_interfaces/wit/invocation/invocation.wit`: `git ls-files -s`
  shows mode 120000 for each, or a loop over `git ls-files` with `[ -L ]`
  passes (P4).
- `cargo tree -p syneroym-roym-web --target wasm32-wasip2 -e normal -i
  syneroym-mailbox-format` still prints nothing: no Roym component links
  `mailbox_format` because of E2b.
- `wasm-tools component wit` of each Roym component built in S7 shows no
  `syneroym:proxy/queued` import and no `delivery` function in its
  `invocation` import: no Roym code calls them yet (section 7.4).
- The ratchet gates of AGENTS.md ("Mandatory Ratchet Update") pass: file
  lengths, `too_many_lines` suppressions and duplication. A number that got
  better is recorded in the same change.

### 7.3 How E2b avoids the kinds of findings in earlier reviews

- **A caller of a changed signature missed** (E1 P6, E2a P3). D-E2b-8 lists
  every changed signature and literal with the grep that finds it; S0 runs the
  greps again and the PR lists the counts.
- **Units** (E2a P2). `retry-until-secs` is seconds on the WIT and
  `retry_until_ms` in the row, converted in one place with saturation;
  `stored-at-secs` is the mailbox's seconds, with no conversion. The test T4
  uses millisecond clocks and checks the conversion.
- **A rule with no test** (E2a P10). Each row of D-E2b-5's table and each
  rule of D-E2b-6 has a case in T4, T5 or T6.
- **A weak default** (E1 P3). `ServiceProxy::queued_status`'s default refuses;
  it never answers `None`, which would read as "no such call".
- **A design change not written down** (E1 R11). Section 2.3 lists every
  difference, and S8 writes them, with the Facts rows.
- **A handed-over job not recorded** (E2a P7). Nothing moves to another slice
  unless an owner answer says so; then S8 updates task.md, the Tasks list and
  a Deviations row together.
- **Front matter left for later** (E2a P4). S8 adds the `demo` line now.
- **The revocation check on a final receipt** (E2a P1). The router adds a
  final receipt to the proof only after `judge` accepted it, which includes
  the revocation check ([poll.rs:120-124](../../../../crates/router/src/proxy/mailbox/poll.rs#L120)).
  The unsigned `rejected` has no key to check. The proof's own check
  (`DepositProof::check`) checks the key again for a third party.
- **A stale link.** The base is fixed at `8c436f63`; S0 re-checks only the
  parts that moved.
- **A WIT name collision** (P1). S7 runs `wasm-tools component wit` on the
  proxy package before any Rust, so the record and the function cannot share a
  name.
- **A repeat path with no end** (P2). "Deposit first" stops after the first
  deposit, so a call that a mailbox keeps rejecting cannot deposit for 30 days.
- **A delivered call with no status** (P3). The probe's `Ok` and `Delivered`
  endings write `delivered`, so a tracked call never answers `none` after it
  was delivered.
- **A cap on only one write path** (P12). `start` and `record_direct` share
  `make_room`, so both row-creating paths obey the per-service cap.
- **A reset that clobbers a live call** (P13). `record_direct` inserts only
  when no row exists or the row ended, so a second enqueue with a live key
  leaves that call's state and proofs alone.

### 7.4 Size

**Files near a limit.**

| File | Lines now | Plan |
| --- | --- | --- |
| `crates/app_host_native/src/host.rs` | 746 | about 8 lines (`delivery`); `AppQueued` goes to `host/queued.rs` |
| `crates/router/src/proxy/router.rs` | 703 | about 10 lines (the probe skip, the tracked store); more goes to `proxy_outbox` |
| `crates/router/src/proxy_outbox.rs` | 678 | about 20 lines (`queued_status`, the replay hook); the store is the new `proxy_outbox/queued_status.rs` |
| `crates/router/src/proxy/tests/helpers.rs` | 677 | one field per literal; new tests in new files |
| `crates/async_queue/src/queue.rs` | 728 | the four `TxQueue` methods go to a new `queue/tx.rs`; the moved bodies keep `queue.rs` about the same size |
| `crates/app_host/src/guest.rs` | 527 | about 25 lines |
| `crates/sandbox_wasm/src/host_capabilities/capabilities_proxy.rs` | 495 | the `queued_call` helper is moved, not added; `queued` is the new sibling |
| `crates/roym_core/src/testing.rs` | 480 | about 50 lines |
| `crates/router/src/proxy/mailbox.rs` | 331 | about 70 lines (`SendMode`, `Attempt`, the proof); under 450 |
| `crates/router/src/mailbox_pull/tests/messages.rs` | 325 | about 15 lines |

No touched file is on the oversized list (`xtask/oversized-test-files.txt`).
`settle_pending` and `settle_failed_delivery` stay under 100 lines because the
tracked cases call `settle_tracked`.

**Components** (task.md §1: report every Roym component's `wasm32-wasip2`
size before and after; a component with no new record code may grow by at
most 40 KB). No Roym service calls the new functions, so each component's
size should change by under 1 KB (the `GuestHost` methods that no code calls
are removed by the linker). S0 records the "before" column and S7 the "after"
column of this table in status.md:

| Component | Before (bytes) | After (bytes) | Change |
| --- | --- | --- | --- |
| `roym_web` | S0 | S7 | |
| `roym_profile` | S0 | S7 | |
| `roym_conversation` | S0 | S7 | |
| `roym_catalog` | S0 | S7 | |
| `roym_transaction` | S0 | S7 | |
| `roym_scheduling` | S0 | S7 | |
| `roym_directory` | S0 | S7 | |

**Hub.** No Hub change.

## 8. Deferred backlog

New rows in [deferred-backlog.md](../../deferred-backlog.md), theme "5.
Messaging":

- `roymctl svc proxy-outbox` does not show a tracked call's status or its
  proofs. Operators see the outbox row as today. Target: TBD. Source:
  [roym-obligations, Deviations](../changes/roym-obligations/change.md#deviations)
  (the row S8 adds).
- Deposits past the 16-proof cap keep no proof (Q3 (a)). If a real mailbox
  loses messages often, the cap may need a "keep the first and the newest"
  rule. Target: TBD. Source: D-E2b-2.
- The status table is capped at 20,000 rows per service and the proofs at 16
  per call (Q3, P5); neither limit is configurable in E2b. Target: TBD.
  Source: D-E2b-2. An operator who needs more must change the code.

No `TODO` or `FIXME` marker is added.

## 9. Living docs and the change docs at close-out

- **`docs/system-architecture.md`**:
  - "Durable outbox" ([line 643](../../../system-architecture.md#L643)): one
    paragraph "**Tracked calls.**": a guest can queue a call with
    `enqueue-tracked` and read its state, its receiver's mailbox and its
    deposit proofs with `queued-status`; the host keeps them until 14 days
    after the call ends; "retry until" keeps a call to a receiver with no
    mailbox past the attempt budget.
  - "Service Mailbox", "Sender side" ([line 2111](../../../system-architecture.md#L2111)):
    add that a tracked call is sealed from a seed, that the sender checks the
    signed `stored` receipt and keeps a deposit proof for each deposit (at most
    16), and that "deposit first" skips the direct attempt on the call's first
    deposit only, so a receiver that is online gets the call at its next pull,
    up to about 65 seconds later than a direct call. A later attempt after a
    failed receipt is direct first. `receiver_mailbox` keeps the last value
    that is not `unknown`.
  - "Service Mailbox", the receiver side: add that a delivered call tells the
    service the mailbox and the stored time (`invocation.delivery`).
  - The limits table ([line 750](../../../system-architecture.md#L750)): one row
    "Deposit proofs kept per tracked call | 16 | Fixed in the router", one row
    "Status rows kept per service | 20,000 | Fixed in the router" and one row
    "Status rows of a tracked call kept after it ends | 14 days | Fixed in
    the router".
- **`docs/system-requirements-spec.md`**, the Service Mailbox line
  ([line 1102](../../../system-requirements-spec.md#L1102)): "Senders do not
  keep these receipts yet." becomes false. Replace it with: "A sender that
  queues a tracked call keeps each signed `stored` receipt with the seed and
  plaintext of its seal, so a third party can check which message was stored
  and when. A delivered call tells the receiving service the mailbox and the
  stored time."
- **`docs/developer-guide.md`**: the metrics list, if it names the
  `substrate.proxy.mailbox.*` counters, gains `stored_unverified`,
  `proof_not_kept` and `substrate.proxy.outbox.retry_extended`. S8 greps it;
  today it does not list them, so likely no change.
- **`docs/TERMINOLOGY.md`**: no change in E2b; E5 adds the obligations terms.
- **`AGENTS.md`**: the architecture paragraph names the WIT interfaces of
  `syneroym-wit-interfaces`; `proxy` already covers `queued`, so no change.
- **Traceability matrix**: no change; E5 audits the OB rows.
- **Change docs**: the edits of S8. Both stay as they are (`draft` and `done`).
- **Demo close-out**: none. No screen, command or working path a viewer can see
  changes; the new host functions have no caller in a Roym service yet. task.md
  says the same ("Demo: none").

## 10. Exit criteria

1. The owner's answers to Q1 to Q5 are recorded in section 2.1, and the code
   follows them.
2. Every row of section 4 is built, and nothing outside it changes behaviour.
3. Tests T1 to T15 exist and pass; the checks of section 7.2 hold.
4. The component size table of section 7.4 is filled in status.md, and no
   component grew by more than 40 KB.
5. The living docs of section 9 and the change doc edits of S8 are in the PR.
6. status.md and, if needed, task.md are updated (S8).
7. `mise run verify` passes with no `--skip`, and status.md records its
   summary.

## 11. What E2b does not do

- No Roym service calls `enqueue-tracked`, `queued-status` or `delivery()`.
  The `obligation` service, its `out:`/`sent:` rows, its copy of the proofs and
  its `mailbox_of:` row are E3.
- No check of a deposit proof by a third party, no record or binding check, and
  no `Countersign` from a proof. E4b.
- No change to plain `enqueue`, `call`, `call-all`, sagas or the conversation
  outbox.
- No operator view of tracked calls in `roymctl` (section 8).
- No guest read of a service record's mailbox before a call (change.md:724
  leaves it to the E3 plan).
- No change to the mailbox service, its receipts, limits or error codes.
- No Hub change and no demo story.
