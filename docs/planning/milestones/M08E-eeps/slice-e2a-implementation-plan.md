# M08E slice E2a — Signed stored receipt and deposit proof: implementation plan

*Reader: the developer (or AI) who carries out slice E2a, the tool that reviews
this plan, and the project owner, who answers the questions in section 2.1. You
do not have the planning conversation. This plan is meant to stand alone.*

**Status: plan written 2026-12-08 by Claude Opus 5.5 (Claude Code). Plan
review round 1 and its fixes were folded by DeepSeek V4.1 Flash on 2026-12-08.
The owner accepted every recommendation of section 2.1 on 2026-12-08: Q1 (a),
Q2 (a), Q3 (a), Q4 (b).**

**Base.** Every link was checked on `main` at `25fc56af` (2026-12-08,
"revocations with a time and a reason"). Links are relative to this folder.
"change.md:N" means line N of
[the obligations change doc](../../changes/roym-obligations/change.md) at that
commit. "vx.md:N" means line N of
[the value exchange overview](../../changes/roym-value-exchange/change.md).

**Dependencies.** [task.md](task.md), section 4: E2a needs E0 and, because
both change `crates/mailbox`, runs after E1. Both are `Merged`
([status.md](status.md)). E2b needs E2a (it uses the seeded seal and the
deposit proof).

**Size and PRs.** task.md sizes E2a as M. It touches two production crates
deeply (`mailbox_format`, `mailbox`) and two lightly (`core`: one comment;
`substrate`: one argument). No WIT, no router logic, no Roym crate, no Hub. One
PR, on `feat/m08e-e2a-signed-stored-receipt`.

**Extra points.** The prompt's field for extra points of this slice was not
filled in. This plan has no extra points beyond the standing rules.

## 0. Read first, and the rules

- `AGENTS.md`, all of it. The rules this slice touches most:
  - Function length (100 lines) and match arms (about 10 lines): the deposit
    proof check (D-E2a-7) is a chain of small helpers, not one long function.
  - File size (800 lines): see section 7.4. `crates/mailbox/src/service/tests.rs`
    is 712 lines, so new service tests go to a new sibling file.
  - Module layout: `<name>.rs` beside `<name>/`, never `mod.rs`.
  - Imports: types by `use`, functions through their parent module.
  - Comments: no slice, milestone, review or criterion ids in code. ADR ids are
    fine.
  - Tests: never hard-code a port; reuse `SubstrateTestContext` and
    `common::alloc_ports`.
  - `mise run verify` at the end, as a background job, with no `--skip`.
  - Keep the shell's working folder at the repository root. A `cd` into
    `crates/` makes a stray `crates/.claude` folder that breaks `cargo`.
- [task.md](task.md): sections 1 (W3), 2, 3 (E2a and E2b), 4.
- [status.md](status.md): the E2a row.
- [session-strategy.md](../../session-strategy.md): "The review file".
- The change docs of this slice. task.md names exactly these three, and they
  are the three in the prompt; no other change doc is named for E2a.
  - [roym-obligations](../../changes/roym-obligations/change.md)
    (`status: draft`): OB-5 and OB-6 (change.md:116-118), OB-55 and OB-56
    (change.md:178-179); "The send path" (change.md:594-604); "The signed
    `stored` receipt" (change.md:608-633); "Which demand the receipt covers"
    (change.md:635-682); "Countersigns for every record" (change.md:784-798);
    the Facts rows at change.md:211 and :213; Tasks (change.md:1350);
    Deviations (change.md:1360, the E1 block at :1441).
  - [roym-value-exchange](../../changes/roym-value-exchange/change.md)
    (`status: draft`): VX-49 (vx.md:212), "No answer" (vx.md:422) and the
    mailbox paragraph (vx.md:630).
  - [service-mailbox](../../changes/service-mailbox/change.md) (`status:
    done`): "Sealed message" (HPKE base mode, the fresh ephemeral key),
    "Mailbox methods" (`deposit` returns `stored`), `D-C4-20` (an identical
    repeated deposit answers the current receipt).
- The E1 plan, [slice-e1-implementation-plan.md](slice-e1-implementation-plan.md)
  (section layout), and every review in this folder:
  [slice-e0-review.md](slice-e0-review.md), [slice-e1-review.md](slice-e1-review.md).
  Section 7.3 lists the kinds of findings this plan guards against.

### Terms used in this plan

- **Mailbox.** A native service on a node with the `mailbox` role. It holds
  sealed messages for a service that is offline. Its id is the node DID of the
  host, which is the `did:key` of the node's Ed25519 key
  ([substrate.rs:255](../../../../crates/identity/src/substrate.rs#L255)). A
  receiving service names its mailbox, and its mailbox key, in its signed
  service record (`EndpointInfo.mailbox`,
  [types.rs:109](../../../../crates/core/src/dht_registry/types.rs#L109)).
- **Deposit.** What a sender gives the mailbox: destination, a random 16-byte
  deposit id, a time-to-live, and the sealed bytes
  ([deposit.rs:31](../../../../crates/mailbox_format/src/deposit.rs#L31)).
- **Sealed bytes / plaintext.** The sender writes the call, its own instance
  certificate and its signature as JSON (the private `SealedContent`,
  [message.rs:120](../../../../crates/mailbox_format/src/message.rs#L120)). That
  JSON is the plaintext. HPKE seals it to the receiver's mailbox key. Today the
  HPKE ephemeral key comes from the OS random source, so nobody can rebuild the
  same sealed bytes again.
- **Receipt.** What a sender reads back about a deposit (`Receipt`,
  [receipt.rs:116](../../../../crates/mailbox_format/src/receipt.rs#L116)):
  `stored`, `delivered`, `rejected`, `expired` or `unknown`. Today only the
  receiver signs a receipt (`delivered`, and `rejected` for a sender fault).
  The `stored` receipt holds only a time.
- **Signed `stored` receipt.** New in E2a: the mailbox signs a statement
  "these sealed bytes, from this sender, for this destination, were stored at
  this time" (`StoredStatement`, change.md:613).
- **Seal seed.** New in E2a: 32 random bytes from which HPKE takes its
  ephemeral key. With the seed, the plaintext and the mailbox's public key,
  anyone can rebuild the exact sealed bytes.
- **Deposit proof.** New in E2a: the seed, the plaintext, the `stored` receipt
  and the facts around them. A third party can check from it that a mailbox
  stored *this* message at time T (change.md:643-676).
- **Receiver's open check.** What the receiver's node runs on a message from a
  mailbox: the signature (`check_signature`) and the sender's certificate and
  send time (`check_sender`)
  ([message.rs:402](../../../../crates/mailbox_format/src/message.rs#L402),
  [:440](../../../../crates/mailbox_format/src/message.rs#L440)).
- **Revocation source.** From E1: what a caller passes so a check can ask "is
  this key revoked in its master's anchor?" (`RevocationSource::check_key`,
  [revocation.rs:135](../../../../crates/signed_record/src/revocation.rs#L135)).

## 1. What E2a does, in one paragraph

Today the mailbox answers a deposit with an unsigned `stored` receipt, and the
sealed bytes depend on a random key that nobody keeps. So a sender cannot show
anyone else that its message reached the mailbox, or which message it was. E2a
makes the mailbox sign every `stored` receipt with its node key, over the
mailbox DID, the destination, the sender, the deposit id, the SHA-256 of the
sealed bytes, the time-to-live and the time. A repeated deposit returns the
same signed receipt. E2a adds a second way to seal, from a 32-byte seed, so the
same seed, key and plaintext always give the same bytes. It adds
`verify_message`, the receiver's whole open check as one pure function over a
plaintext. And it adds the deposit proof and its check: re-seal, check the
mailbox signature, run the open check at the stored time, check the call, check
the sender key against revocations (the E1 time rule), and check a `delivered`
receipt and its signing key if the proof has one. Everything new is in `mailbox_format` and is pure,
so it also builds for `wasm32-wasip2`. The router does not use the seed yet;
E2b does. No WIT, no router change, no Roym change.

## How this is shown to an end user

- An end user sees nothing new from E2a. No screen changes, and no command
  changes.
- What changes out of sight: when a node leaves a message for an offline
  service at its mailbox, the mailbox now signs a note that says "I stored this
  message at this time". The note is kept by the mailbox, as today, and given
  back to the sender.
- The first time a person can see it is in E4b. Bob sends Alice a demand to
  redeem an EEP while Alice is offline. Later, Bob's Hub can show that the
  demand reached Alice's mailbox at a given time, and anyone Bob shows it to can
  check that (demo story 80, the E4b part).

How a developer can see it work:

- `cargo nextest run -p syneroym-mailbox-format`: the seeded-seal known-answer
  test, the stored-receipt tests and the deposit-proof table pass.
- `cargo nextest run -p syneroym-mailbox stored`: the mailbox signs a new
  deposit, and a repeated deposit and `status` answer the same signed receipt.
- `cargo nextest run -p syneroym-substrate --test mailbox_service_e2e`: on a
  real node, the `deposit` answer verifies against the mailbox's node DID.

## 2. Points for the owner

### 2.1 Questions

#### Q1. Which key signs the `stored` receipt

The change doc leaves this to the plan (change.md:629, "unverified"). The
mailbox's id in a service record is the node DID of its host, and the record
check already requires that (`CheckedRecord::check`,
[record.rs:38-45](../../../../crates/mailbox/src/record.rs#L38)). The node DID
is the `did:key` of the node key. So a signature by the node key verifies
against the mailbox DID with no certificate.

- **(a)** The node key signs directly. `MailboxProof` is `{ signature }`, with
  no certificate field. The verifier checks the signature against the mailbox
  DID that the receiver's record names (`verify_json_signature`,
  [substrate.rs:204](../../../../crates/identity/src/substrate.rs#L204)).
- **(b)** The node key issues a short-lived delegated key for the mailbox, and
  each receipt carries that key's certificate
  (`MailboxProof { signer_certificate, signature }`, as change.md:625 sketches).
- **(c)** As (a), but keep an optional `signer_certificate` field, always empty,
  for later.

**Owner answer: (a), 2026-12-08.**

**Recommendation: (a).** It is the smallest change and needs no new key
handling. The node key already signs this node's own records
(`NodeRecordSigner`, [router.rs:452](../../../../crates/substrate/src/runtime/router.rs#L452)).
(b) adds a key life cycle (renewal, revocation in an anchor the node does not
have) for no gain today: a node's key and its DID are the same thing, so a
stolen node key is a stolen mailbox in both designs. (c) keeps a field that no
code fills or reads. The product is not released, so a later change of form is
cheap. The cost of (a): the node key signs one more kind of statement. The
statement has its own domain tag (`syneroym-mailbox-stored-v1`), so it cannot be
mistaken for another signed object.

#### Q2. Which parts of the deposit proof check E2a builds

The change doc's check has seven steps (change.md:659-676). Three of them need
things E2a cannot have:

- **Step 1** verifies the receiver's signed service record. That record is a
  pkarr packet (`SignedEndpointInfo::verify`,
  [types.rs:150](../../../../crates/core/src/dht_registry/types.rs#L150)), and
  `syneroym-core` does not build for `wasm32-wasip2`. The first verifier in
  M08E is the `obligation` guest (E4b, OB-49). Step 1 also checks `binding`, a
  signed EEP record (an issuer-signed version or a holder-signed request), and
  those record types do not exist until E3 and E4b.
- **Steps 5 and 6** check the JSON request inside the call: the method of R's
  row of the table, R byte-identical at the place the row names, R's signer,
  R signed at most 24 hours before T, and T not after a demand's
  `answer_by_secs`. Every row of that table is an `obligation` method with an
  EEP record (change.md:668-674). All five rows share one interface and the
  WIT method `invoke`; they differ only inside the JSON. So OB-55 ("one check
  for every record type, with the destination and method of its row") is
  entirely about steps 5 and 6.

Options:

- **(a)** E2a builds the generic, transport part in `mailbox_format`: steps 2,
  3, 4 and 7, the interface and WIT method of step 5, and the sender-key rule
  of OB-56. The caller passes what step 1 found in the record (the mailbox DID,
  the mailbox key, the record's validity) and gets back the opened message.
  `binding` leaves the generic proof: the EEP evidence record of E4b holds it
  next to the proof. OB-55, and the record, binding, version, demand and
  24-hour parts of OB-6's unit test, move to E4b, where every row's record type
  exists. The E3 plan checks how a guest verifies a service record (a host
  function, or pkarr's packet check built for `wasm32-wasip2`).
- **(b)** As (a), and E2a also adds a host-side helper in `syneroym-core` that
  turns a `SignedEndpointInfo` into the facts the check needs, with tests.
  E4b's guest still needs its own route, so this helper may have no production
  caller.
- **(c)** E2a builds every step, with the row table as plain data (method name
  and JSON place) and test records made of arbitrary JSON, and proves that
  pkarr's packet check builds for `wasm32-wasip2`.

**Owner answer: (a), 2026-12-08.** The three jobs that move to E4b are OB-55,
the record parts of OB-6, and the `Countersign` constructor (P7).

**Recommendation: (a).** It builds what E2a can test for real and leaves each
remaining step to the slice that has its inputs. (b) builds code that might
never run in production. (c) tests rows whose records do not exist yet, so E4b
would rewrite them, and it pulls a WASM question about pkarr into a slice that
has no guest. What (a) changes in the change doc: the Tasks list puts OB-55,
the record parts of OB-6 and the `Countersign` constructor on the E4b line,
task.md's E2a and E4b bullets say the same, and a Deviation row says that
`binding` is outside the generic proof (section 2.3).

#### Q3. How `mailbox_format` names `rand_core` 0.10

`hpke` 0.15.2 takes its random source as `impl rand_core::CryptoRng` of
`rand_core` 0.10. The change doc says to add a direct dependency
`rand_core = { version = "0.10", default-features = false }` (change.md:639).
But `hpke` re-exports the crate it uses: `pub use rand_core;`, with the comment
that its traits are exposed in `hpke`'s own API (cached
`hpke-0.15.2/src/lib.rs:112-118`).

- **(a)** Use `hpke::rand_core`. No new line in `Cargo.toml`.
- **(b)** Add the direct dependency, as the change doc says.

**Owner answer: (a), 2026-12-08.**

**Recommendation: (a).** The seeded generator must implement exactly the traits
that `hpke` asks for. The re-export makes that true by construction, also when
`hpke` later moves to another `rand_core`; a direct dependency could then
silently name a second, different `rand_core` and fail to compile only at that
moment. (a) also keeps `cargo xtask check-dep-versions` and `cargo shear`
unchanged. The deviation is recorded (section 2.3).

#### Q4. Where E2a records that the mailbox's design changed

The [service-mailbox](../../changes/service-mailbox/change.md) doc is `done`,
and its design returns an unsigned `stored`. task.md section 3 lists
"service-mailbox (Deviations)" for E2a, while its change-doc table says that
each slice records the change in the obligations doc and the close-out (E5)
updates the mailbox doc.

- **(a)** E2a writes its code-vs-design rows in the obligations doc only. E5
  updates the mailbox doc.
- **(b)** As (a), and E2a also adds one row to the mailbox doc's
  `## Deviations`, under a new heading "Changed after this change was done":
  the mailbox signs `stored` with its node key, and a repeated deposit answers
  the stored row; the design and reasons are in the obligations doc. The
  mailbox doc stays `done`.

**Owner answer: (b), 2026-12-08.** The pointer row says two things: the mailbox
signs every `stored` receipt with its node key, and a sender may now seal from a
seed (still a fresh random value for every message).

**Recommendation: (b).** The obligations doc owns the design of the signed
receipt (change.md:608), so every detail and every code-vs-plan difference goes
there. But a reader of the mailbox doc would read a false design for months
until E5. One pointer row costs nothing and matches task.md section 3.

### 2.2 Points found while reading

1. **The sender ignores the `deposit` answer.** The router takes "any answer"
   as "the mailbox took it" and learns the rest from `status`
   ([mailbox.rs:306](../../../../crates/router/src/proxy/mailbox.rs#L306)). Its
   poll maps `Stored { .. }` to "waiting"
   ([poll.rs:113](../../../../crates/router/src/proxy/mailbox/poll.rs#L113)).
   So a new field on `Stored` changes nothing for a sender, and E2a needs no
   router change.
2. **The `stored` receipt must stay readable without a signature.** The change
   doc says a sender that reads a `stored` receipt with a missing or bad
   signature handles it as today (change.md:631). The receipt enum has no
   `deny_unknown_fields`, because senders read mailboxes of other operators
   ([receipt.rs:108-113](../../../../crates/mailbox_format/src/receipt.rs#L108)).
   So the proof is an `Option` on the wire (D-E2a-5), not a required field as
   change.md:624 writes it.
3. **The repeated-deposit answer is rebuilt today, not read.** While the
   message is still in the queue, `deposit` answers a new
   `Receipt::Stored { at_secs: existing.at }`
   ([deposit.rs:53-64](../../../../crates/mailbox/src/store/deposit.rs#L53)).
   With a signature, it must answer the stored row instead. Every stored message
   has a receipt row, written in the same transaction
   ([deposit.rs:106-118](../../../../crates/mailbox/src/store/deposit.rs#L106)),
   and the row is changed only when the message leaves
   ([store.rs:242-291](../../../../crates/mailbox/src/store.rs#L242)). So the
   receipt-row branch alone (`check_existing_receipt`, :201) answers every
   repeat, and `check_existing_message` can go (D-E2a-6).
4. **The signed `stored` receipt does not outlive delivery at the mailbox.**
   When the receiver acknowledges, the row's receipt becomes `delivered` or
   `rejected` (`remove_message`, [store.rs:277](../../../../crates/mailbox/src/store.rs#L277)).
   So the sender must keep the signed `stored` receipt it got at deposit time,
   or read it by `status` before delivery. Keeping it is E2b's job ("the router
   keeps every deposit's proof", change.md:603). E2a changes nothing here; the
   E2b plan must read the `deposit` answer instead of ignoring it.
5. **A seal seed must never come from a caller.** HPKE draws only the ephemeral
   key from the random source (`encap_with_rng` →
   `gen_keypair_with_rng`, cached `hpke-0.15.2/src/kem/dhkem.rs:241-249`), and
   the AES-GCM key and nonce follow from it. One seed used for two different
   plaintexts to one key gives the same AES-GCM key and nonce twice, which
   breaks AES-GCM. So the public seeded seal draws its own seed, and the
   function that takes a seed is crate-private (D-E2a-2). The check re-seals
   only the plaintext that the proof already reveals, so it is safe.
6. **`mailbox_format` already builds for `wasm32-wasip2`.**
   `cargo check -p syneroym-mailbox-format --target wasm32-wasip2 --offline`
   passed on `25fc56af`. `syneroym-signed-record` builds there too (every Roym
   guest links it). So the new check can run in the `obligation` guest later.
   S6 runs the same check again.
7. **No Roym component links `mailbox_format`.** `cargo tree -p
   syneroym-roym-web --target wasm32-wasip2 -e normal -i
   syneroym-mailbox-format` prints nothing, and `roym_core` does not depend on
   it. So E2a changes no Roym component size, and no parity run needs a fresh
   WASM build.
8. **`signed_record` must not depend on `mailbox_format`.** Every Roym guest
   links `signed_record`, and `mailbox_format` brings `hpke`, AES-GCM and
   X25519. So the dependency goes the other way: `mailbox_format` →
   `signed_record`, for the revocation types of OB-56 (D-E2a-8). One effect for
   E4b: a `Countersign` built from a deposit proof
   ([revocation.rs:248](../../../../crates/signed_record/src/revocation.rs#L248))
   cannot take a `mailbox_format` type. The E1 plan said "E2a adds that
   constructor" (E1 plan, section 11); under Q2 (a) it moves to E4b, because a
   countersign must name record R, which only steps 5 and 6 confirm. E4b adds
   it as a second constructor in `signed_record` itself, because the fields are
   private, and reports the component sizes, because every Roym guest links
   that crate.
9. **The change doc's Facts rows become false.** "A `stored` receipt is not
   signed" (change.md:211) and the sealing row's "fresh random ephemeral key"
   (change.md:213) change. S6 updates both rows.
10. **A deposit proof can be larger than one `obligation` wire call.** A sealed
    message may be 64 KiB, so a proof's plaintext may be about 87 KB as
    base64url, and OB-48 caps a wire request at 48 KiB. EEP records are small,
    so a real proof is far below that. E2a changes nothing here; section 11
    names it for the E3 and E4b plans.

### 2.3 Deviations the implementer writes

The signed receipt and the deposit proof are designed in
[roym-obligations](../../changes/roym-obligations/change.md) (change.md:606-682).
The implementer adds these rows to its `## Deviations`, under a new heading
"Different from the design (E2a)", in step S6:

- The mailbox signs with its node key, and `MailboxProof` has only a signature
  (Q1).
- The proof on `Receipt::Stored` is optional on the wire, so a mailbox that
  does not sign is read as today (point 2).
- `hpke`'s re-export of `rand_core` is used, with no direct dependency (Q3).
- The generic `DepositProof` in `mailbox_format` has no `binding` field. The
  caller verifies the receiver record (step 1) and passes its facts; steps 1
  (record and binding), 5 (the JSON method and R's place) and 6 are built with
  the records in E4b. OB-55 and the record parts of OB-6 move to E4b (Q2).
- The plaintext and seed are base64url without padding, and a proof with an
  unknown field or `proof_version` other than 1 is refused (D-E2a-7).
- The check refuses a stored time more than the clock allowance ahead of the
  verifier's clock, and a stored time outside the receiver record's validity,
  using the record's signed time minus the clock allowance (D-E2a-7).
- The proof checks the signing key of a final receipt against the receiver
  master's anchor (D-E2a-9), and keeps a `delivered` receipt whose key was
  retired after the receipt time. change.md:676 asks only for `verify_signed`.
  `CheckedFinal` carries the status, so E4b can show "revocation not checked".
- The statement signs the sender, so OB-5's row now names it and says
  `verify_stored` refuses another sender. change.md:613 already had it; the row
  was shorter than the statement (P6).
- The `Countersign` constructor for a checked deposit proof moves from E2a to
  E4b (Q2, P7). It must live in `signed_record`, because the fields are
  private. Every Roym guest links `signed_record`, so E4b reports the component
  sizes.

[roym-value-exchange](../../changes/roym-value-exchange/change.md) gets no
Deviation row: VX-49 is built as the overview states it. Its VX-49 row gets
its test files (section 9).

[service-mailbox](../../changes/service-mailbox/change.md) gets the one pointer
row of Q4 (b). The row says that the mailbox signs every `stored` receipt with
its node key, and that a sender may now seal from a seed (still a fresh random
value for every message).

## 3. What E2a meets

### 3.1 Criteria, per change doc

**roym-obligations**

| Row | What E2a builds | Test (section 7) |
| --- | --- | --- |
| OB-5 | The mailbox signs every `stored` receipt over the domain, mailbox DID, destination, sender, deposit id, SHA-256 of the sealed bytes, time-to-live and time. A repeated deposit returns the same signed receipt. `Receipt::verify_stored` refuses other sealed bytes, another destination, another sender and another mailbox. | T3, T4, T5, T6 |
| OB-6, unit part (with Q2 (a): the transport part) | `DepositProof::check`: re-seal and compare through the signed hash; the open check at the stored time with `BadCertificate`, `TooOld`, `FromFuture`; another interface or WIT method; a changed plaintext, seed, destination, sender, deposit id or time-to-live; a `delivered` receipt checked against the rebuilt statement, and its signing key checked against the receiver master's anchor (D-E2a-9). | T2, T7 |
| OB-56 | The sender-key rule: a `retired` key verifies when the send time is before `effective_from_secs`; a `compromised` key only when the stored time is before it. | T8 |
| OB-55 | Under Q2 (a): nothing in E2a; moves to E4b. Under (c): the row table as data. | — |

E2a also builds what OB-49 and OB-51 rest on (the proof and its check), but
those rows need the records and the router's kept proofs, in E2b to E4b.

**roym-value-exchange:** VX-49, fully: the mailbox signs its `stored` receipt,
so a holder can prove that a message was deposited for a destination at a
given time (T3 to T6). What message it was is the deposit proof (T7).

**service-mailbox:** no criterion of its own (task.md, change-doc table). E2a
changes what it built: the `stored` receipt and the repeat answer (`D-C4-20`
keeps its meaning).

### 3.2 Schema versions

- `Receipt` keeps its tag and states. `stored` gains an optional `proof`
  object. No version field changes.
- New domain tag `syneroym-mailbox-stored-v1` for the signed statement, as
  change.md:614 names it.
- New HKDF `info` tag `syneroym-mailbox-seal-seed-v1` for the seeded random
  source. A new tag would give unrelated bytes, so it is pinned by the
  known-answer test.
- New `DepositProof.proof_version` = 1.
- The mailbox store schema does not change: the signed receipt is JSON in the
  existing `receipts.receipt_json` column. An old row with no proof still
  parses (point 2). No migration (the product is not released).
- No WIT, record type, card or Roym row changes.

## 4. Behaviour-change audit

Everything not in this table stays as it is.

| Change | Where | Who sees it |
| --- | --- | --- |
| `Receipt::Stored` gains `proof: Option<MailboxProof>`, left out of the JSON when absent | [receipt.rs:117](../../../../crates/mailbox_format/src/receipt.rs#L117) | Wire: the `deposit` answer and the `status` answer of a stored message now carry `proof.signature`. Senders: no change (point 1) |
| The mailbox signs every new deposit's `stored` receipt with its node key | [deposit.rs:106-121](../../../../crates/mailbox/src/store/deposit.rs#L106) | Senders get the signature; nobody checks it yet outside tests |
| A repeated identical deposit while the message is in the queue answers the receipt row (the same signed receipt), not a rebuilt unsigned one | [deposit.rs:53-74](../../../../crates/mailbox/src/store/deposit.rs#L53) | Senders: the same state and time as before, plus the signature. After the message left, the answer is the final receipt, as today (`D-C4-20`) |
| A receipt row whose JSON does not parse answers an unsigned `stored` with the row's deposit time, as today | [deposit.rs:217-218](../../../../crates/mailbox/src/store/deposit.rs#L217) | No change in result |
| `MailboxStore::open` and `MailboxService::open` take the node key, and `open` fails when its DID is not the host's node DID | [store.rs:35](../../../../crates/mailbox/src/store.rs#L35), [service.rs:77](../../../../crates/mailbox/src/service.rs#L77) | Code only; a wrong key is a wiring bug and stops the boot |
| `init_mailbox` takes the node identity | [runtime/mailbox.rs:38](../../../../crates/substrate/src/runtime/mailbox.rs#L38), called at [router.rs:154](../../../../crates/substrate/src/runtime/router.rs#L154) | Code only |
| New pure API in `mailbox_format`: `StoredFacts`, `MailboxProof`, `Receipt::sign_stored`, `Receipt::verify_stored`, `seal_seeded`, `SeededSeal`, `SealSeed`, `Plaintext`, `verify_message`, `DepositProof`, `ReceiverMailbox`, `ExpectedCall`, `CheckedDeposit`, `CheckedFinal`, `DepositProofError`; `ReceiptError` gains `NotStored` | [lib.rs:18-28](../../../../crates/mailbox_format/src/lib.rs#L18) | Code only; no production caller outside the mailbox until E2b |
| `open` runs through the same plaintext check that `verify_message` uses | [message.rs:375](../../../../crates/mailbox_format/src/message.rs#L375) | No change in result: the same checks in the same order |
| `mailbox_format` depends on `syneroym-signed-record` | `crates/mailbox_format/Cargo.toml` | Build graph only; no Roym component links `mailbox_format` (point 7) |

What does **not** change: `seal` still draws its ephemeral key from the OS
random source; the router's deposit, poll and pull; the receiver's `open` result
and its acks; every receiver-signed receipt; the mailbox limits, rate limits,
eviction, sweep and settled-receipt cap; the error codes; every WIT interface;
every Roym service, record, card and Hub screen.

## 5. Decisions this plan makes

Each decision follows the owner's answers in section 2.1 (every recommendation
accepted).

### D-E2a-1. Where the code lives

All new types and functions are in `syneroym-mailbox-format`, in three new
modules beside the existing ones, so `receipt.rs` and `message.rs` stay small:

- `src/seed.rs`: `SealSeed`, `Plaintext`, the crate-private `SeedRng`.
- `src/stored.rs`: `StoredFacts`, `MailboxProof`, and the `impl Receipt` block
  with `sign_stored` and `verify_stored`.
- `src/proof.rs`: `DepositProof`, `ReceiverMailbox`, `ExpectedCall`,
  `CheckedDeposit`, `CheckedFinal`, and the check.
- `message.rs` gains `seal_seeded`, `SeededSeal` and `verify_message`.
- `error.rs` gains `DepositProofError`, and `ReceiptError` gains `NotStored`.
- `lib.rs` re-exports every new public name, and gains
  `pub const STORED_DOMAIN: &str = "syneroym-mailbox-stored-v1";` beside
  `RECEIPT_DOMAIN`.

`crypto.rs` stays the only file that names `hpke` (its own comment,
[crypto.rs:1-2](../../../../crates/mailbox_format/src/crypto.rs#L1)), so the
generator's trait implementations go there too (D-E2a-2).

### D-E2a-2. The seeded random source

```rust
// seed.rs
/// 32 random bytes from which a seeded seal takes its HPKE ephemeral key.
/// Text form: base64url without padding. Whoever holds it, the plaintext and
/// the receiver's mailbox public key can rebuild the sealed bytes, and can
/// read that one message. It reveals nothing about the mailbox key.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct SealSeed([u8; 32]);

impl SealSeed {
    /// Crate-private on purpose: one seed for two plaintexts to one key gives
    /// one AES-GCM key and nonce twice. Only `seal_seeded` draws a seed.
    pub(crate) fn random() -> Result<Self, getrandom::Error>;
    pub(crate) fn as_bytes(&self) -> &[u8; 32];
}
// Debug prints "SealSeed(..)", never the bytes.

/// The HKDF `info` of the seeded random source. A new string gives
/// unrelated bytes.
const SEAL_SEED_INFO: &[u8] = b"syneroym-mailbox-seal-seed-v1";

/// A random source whose output is HKDF-SHA256 of the seed, in 32-byte
/// blocks: block i is `Expand(PRK, SEAL_SEED_INFO || i as u64 big-endian, 32)`,
/// with `PRK = Extract(salt = none, ikm = seed)`.
pub(crate) struct SeedRng {
    hkdf: Hkdf<Sha256>,
    block: [u8; 32],
    used: usize,   // 32 means "block is spent"
    counter: u64,
}
```

- `SeedRng::new(seed: &SealSeed)` and a crate-private
  `fn fill(&mut self, dst: &mut [u8])` that copies from the current block and
  expands the next one when it is spent.
- The expansion of one 32-byte block cannot fail (HKDF-SHA256 allows up to
  8,160 bytes), but `Hkdf::expand` returns a `Result`. Write one helper
  `fn expand_block(&self, counter: u64) -> [u8; 32]` with
  `#[expect(clippy::expect_used, reason = "32 bytes is below HKDF-SHA256's 8160-byte output limit")]`.
- In `crypto.rs`, with `use hpke::rand_core::{TryCryptoRng, TryRng, Infallible, utils};` (Q3 (a)):

```rust
impl TryRng for SeedRng {
    type Error = Infallible;
    fn try_next_u32(&mut self) -> Result<u32, Infallible> { utils::next_word_via_fill(self) }
    fn try_next_u64(&mut self) -> Result<u64, Infallible> { utils::next_word_via_fill(self) }
    fn try_fill_bytes(&mut self, dst: &mut [u8]) -> Result<(), Infallible> { self.fill(dst); Ok(()) }
}
impl TryCryptoRng for SeedRng {}
```

  `rand_core` 0.10's blanket implementations then give `Rng` and `CryptoRng`
  (cached `rand_core-0.10.1/src/lib.rs:65`, `:97`), which
  `single_shot_seal_with_rng` asks for (cached
  `hpke-0.15.2/src/single_shot.rs:138-145`).
- `hkdf` 0.12 and `sha2` 0.10 are already dependencies of the crate. `hpke`
  uses its own `hkdf` 0.13 internally; the two do not meet.
- The generator and the way `hpke` draws from it are part of the proof format.
  The draw is not in `hpke`'s API, so a later `hpke` release could change it,
  and every kept proof would stop verifying. A failing known-answer test after
  an `hpke` change means the new version may not be taken, or the old draw must
  be kept. Never update the pinned values to make the test pass. A comment
  above the `hpke` line of the root `Cargo.toml` says the same.

### D-E2a-3. Sealing from a seed

```rust
// crypto.rs
/// Like `seal_to`, but the ephemeral key comes from `seed`: the same seed,
/// key and plaintext always give the same bytes.
pub(crate) fn seal_to_seeded(
    public_key: &[u8; 32],
    plaintext: &[u8],
    seed: &SealSeed,
) -> Result<Vec<u8>, CryptoError>;
```

It calls `hpke::single_shot_seal_with_rng::<Aead, Kdf, MailboxKem>` with
`&mut SeedRng::new(seed)`, and joins `enc || ciphertext` as `seal_to` does
([crypto.rs:40-57](../../../../crates/mailbox_format/src/crypto.rs#L40)).
Factor the shared tail (key parse and join) into one private helper, so the two
functions differ only in the HPKE call.

```rust
// seed.rs
/// The exact plaintext of a sealed message (the sender's signed JSON).
/// Text form: base64url without padding. At most
/// `MAX_SEALED_BYTES - SEAL_OVERHEAD` bytes; a longer text is refused before
/// it is decoded.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct Plaintext(Vec<u8>);
// pub fn as_slice(&self) -> &[u8]; Debug prints the length only, as SealedBytes does.

// message.rs
/// What a seeded seal gives: the deposit and what the sender keeps, as
/// `seal` gives them, plus the seed and the plaintext for a deposit proof.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeededSeal {
    pub sealed: Sealed,
    pub seal_seed: SealSeed,
    pub plaintext: Plaintext,
}

/// `seal`, with a fresh random seal seed. The same checks as `seal`.
pub fn seal_seeded(
    content: &MessageContent,
    recipient: Recipient<'_>,
    sender: Sender<'_>,
    ttl_secs: u64,
    now_secs: u64,
) -> Result<SeededSeal, SealError>;
```

- Refactor [`seal_unchecked`](../../../../crates/mailbox_format/src/message.rs#L306)
  into a private `fn build_plaintext(content, recipient, sender, deposit_id,
  sent_at_secs) -> Result<(Vec<u8>, SentDeposit), SealError>` (statement,
  hash, signature, JSON, size check) and the sealing call. `seal_unchecked`
  keeps its signature and result, and `seal` is unchanged.
- `seal_seeded` runs the same sender-side checks as `seal`
  ([message.rs:285-299](../../../../crates/mailbox_format/src/message.rs#L285)):
  move them into one private `fn check_sender_side(recipient, sender, ttl_secs,
  now_secs) -> Result<(), SealError>`, called by both. Then it draws a
  `DepositId::random()` and a `SealSeed::random()` (`SealError::Random` on
  failure), calls `build_plaintext`, and seals with `crypto::seal_to_seeded`.
- Tests in this crate need a seeded seal with a fixed seed and an unchecked
  time; give them a `#[cfg(test)] pub(crate) fn seal_seeded_with(...)` with a
  `seed` and `sent_at_secs` argument. Do not export it under `test-support`:
  E2b decides whether it needs one.

### D-E2a-4. `verify_message`: the receiver's open check on a plaintext

```rust
// message.rs
/// The receiver's whole open check on an already decrypted plaintext, run
/// with `at_secs` as "now" and the open mailbox limits (`OpenPolicy::default()`):
/// the sender's signature over `destination` and `deposit_id`, its
/// certificate at the send time, and the send time against `at_secs`.
/// A deposit proof runs it at the stored time.
pub fn verify_message(
    plaintext: &Plaintext,
    destination: &str,
    deposit_id: &DepositId,
    at_secs: u64,
) -> Result<OpenedMessage, OpenError>;
```

- Split [`open`](../../../../crates/mailbox_format/src/message.rs#L375): a
  private `fn check_plaintext(bytes: &[u8], own_service_id, deposit_id, policy,
  now_secs) -> Result<OpenedMessage, OpenError>` parses `SealedContent`
  (`Malformed` on failure), then runs `check_signature` and `check_sender`.
  `decrypt_inner` returns the plaintext bytes, and `open` calls
  `check_plaintext` with its own policy. `verify_message` calls it with
  `OpenPolicy::default()`.
- The open limit is the right one for a proof: the change doc asks for it
  (change.md:664), and the send time is always just before the stored time,
  so a dedicated mailbox's longer limit adds nothing.

### D-E2a-5. The signed `stored` receipt

```rust
// stored.rs
/// What the mailbox signs when it stores a deposit, without the time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredFacts {
    /// The mailbox node DID: the signer.
    pub mailbox: String,
    /// The receiver's member master DID.
    pub destination: String,
    /// The depositor's member master DID, as the mailbox checked it.
    pub sender: String,
    pub deposit_id: DepositId,
    /// SHA-256 of the sealed bytes, exactly as deposited.
    pub sealed_hash: [u8; 32],
    pub ttl_secs: u64,
}

impl StoredFacts {
    /// The facts of `deposit` as `mailbox` stores it for `sender`.
    #[must_use]
    pub fn for_deposit(mailbox: &str, sender: &str, deposit: &Deposit) -> Self;
}

/// The mailbox's signature over a `stored` statement. The mailbox signs with
/// its node key, whose `did:key` is the mailbox DID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailboxProof {
    /// z-base-32 Ed25519 signature over the stored statement.
    pub signature: String,
}

impl Receipt {
    /// Signs a `stored` receipt. Refuses with `SignerMismatch` when
    /// `mailbox`'s DID is not `facts.mailbox`.
    pub fn sign_stored(mailbox: &Identity, facts: &StoredFacts, at_secs: u64) -> Result<Self, ReceiptError>;

    /// Checks a signed `stored` receipt against facts the verifier built
    /// itself. Answers the stored time. `NotStored` for any other state,
    /// `Unsigned` for a `stored` with no proof, `BadSignature` when any fact
    /// differs.
    pub fn verify_stored(&self, facts: &StoredFacts) -> Result<u64, ReceiptError>;
}
```

- The statement is the JSON object of change.md:613-622, every field a string
  except `ttl_secs` and `at_secs`:
  `{ "domain": STORED_DOMAIN, "mailbox", "destination", "sender",
  "deposit_id": <32 lowercase hex>, "sealed_hash": <64 lowercase hex>,
  "ttl_secs", "at_secs" }`. Signed with `Identity::sign_json` and checked with
  `verify_json_signature(&facts.mailbox, …)`, the pair the receiver's receipt
  already uses ([receipt.rs:203](../../../../crates/mailbox_format/src/receipt.rs#L203),
  :263). Both canonicalize the JSON.
- `Receipt::Stored` becomes:

```rust
Stored {
    at_secs: u64,
    /// The mailbox's signature. Absent from a mailbox that does not sign;
    /// a sender reads such a receipt as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    proof: Option<MailboxProof>,
},
```

- Update the doc comment of `Receipt` (receipt.rs:105-106: "The mailbox
  stores a receiver-signed receipt as it got it; it cannot make one"): the
  mailbox signs `stored` itself; it still cannot make a `delivered` or a
  signed `rejected`.
- The crate doc (lib.rs:1-9) says every function is pure and that revocation
  is not checked here. Keep "pure"; say that the deposit proof check takes a
  revocation source from the caller.

### D-E2a-6. The mailbox signs

- `MailboxStore` holds the signer: two new fields, `signer: Arc<Identity>` and
  `mailbox_did: String` (derived once with `substrate::derive_did_key`).
  `MailboxStore::open(path, limits, leases, signer: Arc<Identity>)`. The two
  `#[cfg(test)]` constructors (`open_in_memory`, `open_in_memory_with_leases`,
  [store.rs:51-64](../../../../crates/mailbox/src/store.rs#L51)) generate a
  random key, and a `#[cfg(test)] pub(crate) fn mailbox_did(&self) -> &str`
  lets tests verify.
- `MailboxStore::deposit` ([deposit.rs:27](../../../../crates/mailbox/src/store/deposit.rs#L27)):
  - Delete `check_existing_message` and `ExistingMessage` (:53-64, :165-192).
    The receipt-row branch (:66-74) answers every repeat (point 3). Add one
    line to `check_existing_receipt`'s doc: every stored message has a row,
    written in the same transaction.
  - After `make_room` and the total check, build
    `StoredFacts::for_deposit(&self.mailbox_did, sender, deposit)`, sign it
    with `Receipt::sign_stored(&self.signer, &facts, now)`, and put that
    receipt into `put_receipt` and the answer (:106-121). A signing error maps
    to `MailboxError::Internal`, and the transaction is not committed.
  - The fallback for a row that does not parse (:218) becomes
    `Receipt::Stored { at_secs: deposited_at, proof: None }`.
- `MailboxService::open(role, db_dir, host, node_key: Arc<Identity>, anchors)`
  ([service.rs:77](../../../../crates/mailbox/src/service.rs#L77)): fails with
  an `anyhow` error "the mailbox node key is not the key of node DID …" when
  `derive_did_key(node_key.public_key()) != host.node_did`, then passes the
  key to `MailboxStore::open`. The `info` answer already names the mailbox
  (`node_did`, :184), so a sender learns the signer from it too.
- `init_mailbox(config, host, node_identity: Arc<Identity>, shared,
  endpoint_registry)` ([runtime/mailbox.rs:38](../../../../crates/substrate/src/runtime/mailbox.rs#L38)).
  `setup_router` holds `secret_key`
  ([router.rs:133-154](../../../../crates/substrate/src/runtime/router.rs#L133)) and passes
  `Arc::new(Identity::from_bytes(&secret_key))`, as other places of the
  runtime build their node `Identity` (router.rs:371). The `not(feature =
  "mailbox")` branch ignores the argument.
- Callers of the two `open` functions that change (P6 of the E1 review: list
  callers of changed signatures, not only users of a field):
  - production: `crates/substrate/src/runtime/mailbox.rs:58`,
    `crates/mailbox/src/service.rs:88`;
  - tests: `crates/mailbox/src/service/tests.rs:28-37` (the static `HOST`
    becomes a static key plus the host made from its DID),
    `crates/mailbox/src/service/tests/passport.rs:88` (`Operator` gains
    `node: Arc<Identity>`; for `unowned` it is a second `Identity` from
    `root.to_bytes()`, for `controlled` the existing `node`,
    [test_support.rs:202-219](../../../../crates/mailbox/src/test_support.rs#L202)),
    `crates/router/src/proxy/tests/mailbox_helpers.rs:87` (make the key, take
    its DID instead of `fresh_did()`),
    `crates/router/src/mailbox_pull/tests/helpers.rs:309` (pass the existing
    `mailbox_identity` in an `Arc`), and
    `crates/mailbox/src/store/tests/settled_receipts.rs:194`, `:206`,
    `crates/mailbox/src/store/tests/settled_paths.rs:58`, `:66`, and
    `crates/mailbox/src/store/tests/plaintext.rs:23` (`MailboxStore::open`
    with a fresh key).
- The list comes from this command on `25fc56af`; run it again in S0:
  `grep -rn -e "MailboxStore::open(" -e "MailboxService::open(" -e
  "init_mailbox(" crates apps xtask --include='*.rs'`.
- Every test that compares a whole `Receipt::Stored { at_secs }` value changes
  to match the state and time and to check the proof:
  `crates/mailbox/src/store/tests/deposit.rs:39`, `:44`, `:62-63`, `:297`,
  `:360`; `crates/mailbox/src/store/tests/claim.rs:135`, `:231`;
  `crates/mailbox/src/store/tests/settled_receipts.rs:133`, `:148`, `:164`;
  `crates/core/src/mailbox/tests.rs:48` (add `proof: None`);
  `crates/mailbox_format/src/receipt/tests.rs:330`, `:366` (the JSON form of
  an unsigned `stored` is unchanged; add a signed one). The `matches!(…,
  Receipt::Stored { .. })` asserts in the router and substrate tests need no
  change.
- `crates/core/src/mailbox.rs:177-178`: the comment "answers a
  `Receipt::Stored`" becomes "answers a `Receipt::Stored` signed by the
  mailbox's node key".

### D-E2a-7. The deposit proof and its check

```rust
// proof.rs
pub const DEPOSIT_PROOF_VERSION: u32 = 1;

/// What a sender keeps of one deposit so that anyone can check that a mailbox
/// stored this message for this destination at the stored time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DepositProof {
    pub proof_version: u32,
    /// The receiver's signed service record the sender used, as JSON text.
    /// This crate does not read it: the caller verifies it and passes what it
    /// names as `ReceiverMailbox`.
    pub receiver_record: String,
    pub destination: String,
    /// The depositor's member master DID.
    pub sender: String,
    pub deposit_id: DepositId,
    pub ttl_secs: u64,
    pub seal_seed: SealSeed,
    pub plaintext: Plaintext,
    /// `stored`, with the mailbox's proof.
    pub stored_receipt: Receipt,
    /// The final receipt, when one came.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub final_receipt: Option<Receipt>,
}

/// What the receiver's signed service record says, after the caller verified it.
#[derive(Debug, Clone, Copy)]
pub struct ReceiverMailbox<'a> {
    /// The record's service id.
    pub destination: &'a str,
    /// The record's mailbox service id: the mailbox node DID.
    pub mailbox: &'a str,
    /// The record's mailbox key.
    pub key: &'a MailboxPublicKey,
    /// The record's signed time, in Unix seconds. The pkarr packet timestamp
    /// is in microseconds: divide it by 1,000,000 before passing it here.
    pub signed_at_secs: u64,
    /// The record's `not_after`, in Unix seconds as `EndpointInfo.not_after`
    /// stores it. No conversion.
    pub not_after_secs: u64,
}

/// The call the message must carry.
#[derive(Debug, Clone, Copy)]
pub struct ExpectedCall<'a> {
    pub interface: &'a str,
    pub method: &'a str,
}

/// A final receipt that verified, with the revocation check of the key that
/// signed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedFinal {
    pub outcome: SignedOutcome,
    /// `Unknown` when the receiver master's anchor was missing, stale or
    /// unreadable. The receipt still counts, but a caller may show
    /// "revocation not checked".
    pub key_status: RevocationStatus,
}

/// A deposit proof that passed every check of this crate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedDeposit {
    /// The opened message: content, sender certificate, send time, deposit
    /// id and message hash.
    pub message: OpenedMessage,
    /// T: when the mailbox stored it.
    pub stored_at_secs: u64,
    /// `Unknown` when the sender master's anchor could not be read.
    pub sender_key_status: RevocationStatus,
    /// A `delivered` (or signed `rejected`) final receipt that verified and
    /// whose signing key passed D-E2a-9. `None` when there is none, or it did
    /// not verify, or its key failed that rule.
    pub final_outcome: Option<CheckedFinal>,
}

impl DepositProof {
    pub fn check(
        &self,
        receiver: ReceiverMailbox<'_>,
        call: ExpectedCall<'_>,
        revocations: &dyn RevocationSource,
        now_secs: u64,
    ) -> Result<CheckedDeposit, DepositProofError>;
}
```

The check, in this order. Each numbered line is one small private helper, so
`check` reads as the list:

1. `proof_version == DEPOSIT_PROOF_VERSION`, else `UnsupportedVersion`.
2. `receiver.destination == self.destination`, else `WrongDestination`.
3. Re-seal: `crypto::seal_to_seeded(receiver.key.as_bytes(),
   self.plaintext.as_slice(), &self.seal_seed)`, else `Seal`. Build a
   `Deposit { destination, deposit_id, ttl_secs, sealed }` from it and the
   proof, and `StoredFacts::for_deposit(receiver.mailbox, &self.sender, &deposit)`.
4. `T = self.stored_receipt.verify_stored(&facts)`, else `NotStored(e)`. A
   changed plaintext, seed, destination, sender, deposit id, time-to-live or
   mailbox key gives another statement, so the signature fails here.
5. `T <= now_secs + MAX_CLOCK_SKEW_SECS`, else `StoredInFuture`.
   `receiver.signed_at_secs <= T + MAX_CLOCK_SKEW_SECS` and `T <=
   receiver.not_after_secs`, else `OutsideRecord { at_secs: T }`.
6. `verify_message(&self.plaintext, &self.destination, &self.deposit_id, T)`,
   else `Message(e)` (`BadCertificate`, `TooOld` and `FromFuture` come as
   `OpenError::Refused`).
7. The message's `sender_master_did() == self.sender`, else `WrongSender`.
8. `content.interface == call.interface && content.method == call.method`,
   else `WrongCall { interface, method }`.
9. The sender-key rule (D-E2a-8) gives `sender_key_status`, or an error.
10. If `final_receipt` is set: rebuild `SentDeposit { deposit_id,
    receiver_service_id: destination, sender_master_did: sender, message_hash:
    message.message_hash, sent_at_secs: message.sent_at_secs }`, call
    `verify_signed(&sent, MAX_CLOCK_SKEW_SECS, now_secs)`
    ([receipt.rs:230](../../../../crates/mailbox_format/src/receipt.rs#L230)),
    then run the final-key rule of D-E2a-9. `Some(CheckedFinal { outcome,
    key_status })`; any failure, including a failed key rule, gives `None` (the
    change doc's "a receipt that fails this is ignored", change.md:676).

```rust
// error.rs
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum DepositProofError {
    #[error("deposit proof version {0} is not supported")]
    UnsupportedVersion(u32),
    #[error("the proof is for another destination than the receiver record")]
    WrongDestination,
    #[error("the plaintext does not seal to the mailbox key: {0}")]
    Seal(String),
    #[error("the stored receipt does not cover these sealed bytes: {0}")]
    NotStored(ReceiptError),
    #[error("the stored time is in the future")]
    StoredInFuture,
    #[error("the stored time {at_secs} is outside the receiver record's validity")]
    OutsideRecord { at_secs: u64 },
    #[error("the receiver would not open this message at the stored time: {0}")]
    Message(OpenError),
    #[error("the message names another sender")]
    WrongSender,
    #[error("the message calls {interface}#{method}, not the expected call")]
    WrongCall { interface: String, method: String },
    #[error("the sender key was retired from {effective_from_secs}")]
    SenderKeyRetired { effective_from_secs: u64 },
    #[error("the sender key was revoked as compromised from {effective_from_secs}")]
    SenderKeyCompromised { effective_from_secs: u64 },
}

// in ReceiptError
#[error("the receipt is not a stored receipt")]
NotStored,
```

Why `deny_unknown_fields` here and not on `Receipt`: a proof is evidence that
one party hands to another, checked whole; a new field comes with a new
`proof_version`. A `Receipt` is read from mailboxes of other versions, so it
stays lenient (receipt.rs:108).

### D-E2a-8. The sender-key rule (OB-56)

```rust
fn sender_key_rule(
    revocations: &dyn RevocationSource,
    message: &OpenedMessage,
    stored_at_secs: u64,
) -> Result<RevocationStatus, DepositProofError> {
    match revocations.check_key(message.sender_master_did(), message.sender_instance_did()) {
        KeyCheck::NotListed => Ok(RevocationStatus::Good),
        KeyCheck::Unknown => Ok(RevocationStatus::Unknown),
        KeyCheck::Listed(entry) => match entry.reason {
            RevocationReason::Retired => /* Good when message.sent_at_secs < entry.effective_from(), else SenderKeyRetired */,
            RevocationReason::Compromised => /* Good when stored_at_secs < entry.effective_from(), else SenderKeyCompromised */,
        },
    }
}
```

- The rule is the change doc's (change.md:680): a `retired` key counts for a
  message whose send time (written by the sender) is before the effective
  time; a `compromised` key counts only when the stored time, written by a
  third party, is before it. `effective_from()` is E1's reader, which takes
  the smaller of the two times
  ([revocation.rs:99](../../../../crates/signed_record/src/revocation.rs#L99)).
- Only the instance key is checked, against the sender master's own anchor
  (`check_key` never reads another master's anchor). The record verifier
  works the same way.
- `syneroym-signed-record` becomes a dependency of `mailbox_format`
  (`syneroym-signed-record.workspace = true`); it brings no new crate to the
  lock file. Point 8 explains the direction.

### D-E2a-9. The final receipt's signing key

The live sender refuses a `delivered` or `rejected` receipt whose signing
instance key is in the receiver master's anchor, whatever the time
(`receiver_key_revoked`,
[poll.rs:140](../../../../crates/router/src/proxy/mailbox/poll.rs#L140)), because
`verify_signed` checks only the certificate window. The proof check must do at
least that much. It applies the time rule, so that a routine redeploy does not
void a receipt signed before it.

```rust
// proof.rs
/// The time and the signing key of a `delivered` or signed `rejected` receipt.
fn final_receipt_key(receipt: &Receipt) -> Option<(u64, &str)> {
    match receipt {
        Receipt::Delivered { at_secs, proof }
        | Receipt::Rejected { at_secs, proof: Some(proof), .. } => {
            Some((*at_secs, proof.receiver_certificate.temporary_did.as_str()))
        }
        _ => None,
    }
}

/// Applies `master`'s entry for the receipt's key. `None` means the receipt
/// does not count.
fn final_key_status(
    revocations: &dyn RevocationSource,
    master: &str,
    key: &str,
    at_secs: u64,
) -> Option<RevocationStatus> {
    match revocations.check_key(master, key) {
        KeyCheck::NotListed => Some(RevocationStatus::Good),
        KeyCheck::Unknown => Some(RevocationStatus::Unknown),
        // The receipt time is written by the receiver, so it can only excuse a
        // `retired` key. A `compromised` key has no third-party time to use.
        KeyCheck::Listed(entry) => match entry.reason {
            RevocationReason::Retired if at_secs < entry.effective_from() => {
                Some(RevocationStatus::Good)
            }
            _ => None,
        },
    }
}
```

- `master` is `self.destination`: `verify_signed` already refused a certificate
  of another master.
- This is the one place where the proof check does more than change.md:676
  asks. The change doc says "checked as the sender checks one today", and the
  live sender does the revocation check. The time rule is E1's rule for every
  key, not a new one.
- The sender-key rule (D-E2a-8) is unchanged.

## 6. Step-by-step changes

Each step ends with the workspace building and the named tests passing. Run
`cargo +nightly-2026-04-06 fmt --all` and `cargo clippy -q --workspace
--all-targets --all-features -- -D warnings` at the end of each step. Commit
after each step (the branch is not `main`), with a Conventional Commits subject.

### 6.0 Step S0 — Start

- On `feat/m08e-e2a-signed-stored-receipt`. `git fetch` and check that `main`
  has no new commit touching the files of section 4; if it has, re-check the
  links of this plan before going on.
- Run the caller `grep` of D-E2a-6 and add any new caller to that list.
- No component sizes to record: no `roym_*` crate changes (point 7).

### 6.1 Step S1 — The plaintext check and `verify_message` (OB-6, part)

- D-E2a-4: `check_plaintext`, `open` through it, and public `verify_message`
  with `Plaintext` (D-E2a-3's type, added here in `seed.rs`).
- Tests T1. Every existing `open` test still passes unchanged.
- `cargo nextest run -p syneroym-mailbox-format`.

### 6.2 Step S2 — The seeded seal

- D-E2a-2 and D-E2a-3: `SealSeed`, `SeedRng` with the `hpke::rand_core`
  traits, `seal_to_seeded`, `build_plaintext`, `check_sender_side`,
  `seal_seeded`, `SeededSeal`, the test-only `seal_seeded_with`.
- One comment above the `hpke` line of the root `Cargo.toml`, saying that the
  generator and the draw from it are part of the deposit-proof format
  (D-E2a-2).
- Tests T2.
- `cargo nextest run -p syneroym-mailbox-format`.

### 6.3 Step S3 — The stored statement and its proof (OB-5, format part)

- D-E2a-5: `StoredFacts`, `MailboxProof`, `STORED_DOMAIN`, `sign_stored`,
  `verify_stored`, `ReceiptError::NotStored`, and the optional `proof` on
  `Receipt::Stored`.
- So that the workspace builds, add `proof: None` in the mailbox store's two
  constructions (`deposit.rs:115`, `:121`), the fallback (:218), the existing
  test values of D-E2a-6's list, and `crates/core/src/mailbox/tests.rs:48`.
  The mailbox signs from S4.
- Tests T3.
- `cargo nextest run -p syneroym-mailbox-format -p syneroym-mailbox -p syneroym-core`.

### 6.4 Step S4 — The mailbox signs (OB-5, VX-49)

- D-E2a-6: the store's signer, the new `deposit` order and repeat answer, the
  two `open` signatures, `init_mailbox` and `setup_router`, and every caller
  and test of D-E2a-6's lists.
- Tests T4, T5, T6.
- `cargo nextest run -p syneroym-mailbox -p syneroym-router -p syneroym-core`,
  then `cargo nextest run -p syneroym-substrate --test mailbox_service_e2e`
  (needs the sandbox off, like every substrate test that binds ports).

### 6.5 Step S5 — The deposit proof (OB-6 part, OB-56)

- D-E2a-7, D-E2a-8 and D-E2a-9: `proof.rs`, `DepositProofError`, the
  `syneroym-signed-record` dependency, the `lib.rs` re-exports.
- Tests T7, T8.
- `cargo nextest run -p syneroym-mailbox-format`, and
  `cargo check -p syneroym-mailbox-format --target wasm32-wasip2`.

### 6.6 Step S6 — Docs

- The living docs of section 9.
- The obligations change doc (it stays `status: draft`):
  - the "Different from the design (E2a)" rows of section 2.3, including the
    final-receipt key rule (D-E2a-9), the OB-5 sender correction and the
    `Countersign` move;
  - change.md:629 states the choice of Q1;
  - the Facts rows at change.md:211 and :213 (point 9);
  - OB-5's text gains `sender` in the signed list and "another sender" in the
    refusals, and its test cell names its test files;
  - OB-56's test cell names its test file;
  - OB-6's cell names its unit test file and, under Q2 (a), says the record
    parts are E4b's;
  - the Tasks list (change.md:1350-1354) already has OB-55, the record parts
    of OB-6 and the `Countersign` constructor on the E4b line (it must live in
    `signed_record`, because the fields are private; report the component
    sizes): confirm this, and tick E2a;
  - its `living-docs-touched` list already names
    `docs/system-architecture.md` and `docs/system-requirements-spec.md`, the
    two living docs E2a changes: confirm this and add any that is missing;
  - add one `demo:` line: `- none: no screen, command or working path a viewer
    can see changes (the mailbox signs a receipt that no screen shows)`.
- The value exchange doc: VX-49's test cell (vx.md:212) names the test files.
- The service mailbox doc: one pointer row under a new heading "Changed after
  this change was done". It says that the mailbox signs every `stored` receipt
  with its node key, and that a sender may now seal from a seed (still a fresh
  random value for every message). The design and reasons are in the
  obligations doc. The doc stays `done`.
- [task.md](task.md): the E2a "result" paragraph; the E2a criteria line loses
  OB-55 (Q2 (a)); the W3 bullet says `hpke::rand_core`, not a direct
  `rand_core` dependency (Q3 (a)); under Q2 (a), the E4b bullet gains OB-55,
  the record parts of OB-6's unit test, "the guest route for step 1 of the
  deposit proof check", the `Countersign` constructor (in `signed_record`;
  report the component sizes) and the sentence that the pkarr timestamp is in
  microseconds (divide by 1,000,000); the E3 bullet gains "check how a guest
  verifies a service record" (as input to E4b). Section 1's W3 row: no
  `binding` in the generic proof.
- [status.md](status.md): the E2a row.

### 6.7 Step S7 — Verify

- The import cleanup pass over every edited `.rs` file (AGENTS.md).
- `python3 .github/scripts/check-planning-refs.py` exits 0 over the changed
  files (the comment rule).
- `cargo dupes report` for the changed files (recipe in AGENTS.md). The stored
  statement and the receiver statement are both small `json!` builders; keep
  them separate, they sign different domains.
- If `check-duplication` or `check-file-lengths` names a new baseline, record
  the better value in the same change (AGENTS.md, Mandatory Ratchet Update).
- `mise run verify` in the background, with no `--skip`. Record the gate
  summary and the test counts in status.md.

## 7. Tests and checks

### 7.1 Tests

| Id | Test | File | Criterion |
| --- | --- | --- | --- |
| T1 | `verify_message`: the plaintext of a normal seal (from `seal_seeded_with`) passes at its send time and gives the same `OpenedMessage` (content, certificate, time, deposit id, message hash) that `open` gives; another destination or deposit id gives `BadSignature`; a send time older than `at_secs - (7 days + 24 h)` gives `Refused(TooOld)`; newer than `at_secs + 24 h` gives `Refused(FromFuture)`; a certificate not valid at the send time gives `Refused(BadCertificate)`; bytes that are not `SealedContent` give `Malformed`; a `Plaintext` text over the size limit is refused at parse | `crates/mailbox_format/src/message/tests/verify_message.rs` (new sibling; `message/tests.rs` gains one `mod` line) | OB-6 (part) |
| T2 | Seeded seal: (a) known answer: seed `[7; 32]`, the mailbox key from `MailboxSecretKey` seed `[9; 32]`, plaintext `b"syneroym seeded seal known answer"`: pin the whole sealed bytes as lowercase hex, and also their SHA-256 and the first 32 bytes (`enc`); (b) the same seed, key and plaintext seal to equal bytes twice; (c) another seed gives other bytes that open with `crypto::open_with` to the same plaintext; (d) `SeedRng`: pin the first 64 bytes for seed `[0; 32]`, and `try_next_u64` of a fresh generator equals the little-endian first 8 bytes; (e) `seal_seeded`'s sealed bytes open with `open` and pass every check, and re-sealing its `plaintext` with its `seal_seed` gives its exact `deposit.sealed`; (f) `SealSeed` and `Plaintext` text round trip, and a 31- or 33-byte seed and non-base64url text are refused; (g) `Debug` of `SealSeed` shows no bytes | `crates/mailbox_format/src/seed/tests.rs`; (a) to (c) in `crates/mailbox_format/src/crypto/tests.rs` | OB-6 (re-seal), change.md:639 known-answer test |
| T3 | Stored statement: `sign_stored` then `verify_stored` with the same facts gives `at_secs`; each changed fact (mailbox, destination, sender, deposit id, sealed hash, time-to-live) gives `BadSignature`; a changed `at_secs` in the receipt gives `BadSignature`; a `stored` with `proof: None` gives `Unsigned`; `delivered`, `expired` and `unknown` give `NotStored`; `sign_stored` with a key whose DID is not `facts.mailbox` gives `SignerMismatch`; JSON: an unsigned `stored` serializes as today (`{"state":"stored","at_secs":5}`) and a signed one round trips; `StoredFacts::for_deposit` hashes the raw sealed bytes, not the base64 text | `crates/mailbox_format/src/stored/tests.rs` | OB-5 |
| T4 | Mailbox store: a new deposit answers a `stored` receipt that `verify_stored` accepts for the store's `mailbox_did()`, the sender, the deposit's facts and the deposit time; `status` answers the same value; an identical repeat while the message is queued answers a byte-identical JSON receipt; an identical repeat after `ack` answers the final receipt, as today; a repeat with other content or time-to-live gives `DuplicateDeposit`, as today; a row with broken JSON answers an unsigned `stored`; a signed receipt survives a reopen of the store with the same key (a restart), and `status` and an identical repeat after the reopen answer it and it still verifies | `crates/mailbox/src/store/tests/deposit.rs` (existing cases updated, new cases in a sibling `store/tests/stored.rs` if the file would pass 400 lines) | OB-5, D-C4-20 |
| T5 | Mailbox service: `deposit` through `dispatch_at` answers a receipt that verifies against the node DID the service was opened with; a second identical `deposit` answers the same JSON; `MailboxService::open` with a key whose DID is not the host's node DID fails | new `crates/mailbox/src/service/tests/stored.rs` (`service/tests.rs` is 712 lines; it gains one `mod stored;` line) | OB-5 |
| T6 | Substrate end to end: in `mailbox_service_e2e.rs`, after the first deposit (line 253) and the duplicate (line 407), `verify_stored` accepts the answer for `node.did()`, the sender master, the deposit's facts; the duplicate's answer equals the first | `crates/substrate/tests/mailbox_service_e2e.rs` | OB-5 (service, real wiring of the node key) |
| T7 | Deposit proof, a table from one valid proof (built with `seal_seeded_with`, `sign_stored` by a test mailbox key, an `EmptyRevocations` source): the valid proof passes with `sender_key_status: Unknown`; one changed copy each of `plaintext`, `seal_seed`, `destination` (with the receiver changed to match, so step 4 fails), `sender`, `deposit_id`, `ttl_secs` and the stored time, each refused with `NotStored`; a `stored_receipt` that is `delivered`, `expired` or `unknown` gives `NotStored(NotStored)`, and a `stored` with no proof gives `NotStored(Unsigned)`; the receiver's key or mailbox changed gives `NotStored`; `receiver.destination` different gives `WrongDestination`; `proof_version` 2 gives `UnsupportedVersion`; an unknown JSON field fails to parse, and a proof serializes to JSON and reads back equal; a `Plaintext` of exactly `MAX_SEALED_BYTES - SEAL_OVERHEAD` bytes parses and one byte more is refused at parse, and a proof whose plaintext is that large verifies; two signed `stored` receipts over the same facts with different times each verify; T after `now + 24 h` gives `StoredInFuture`; T after `not_after_secs`, and `signed_at_secs` after `T + 24 h`, give `OutsideRecord`; a message sealed with a certificate not valid at its send time, a send time more than 7 days + 24 h before T, and one more than 24 h after T, each give `Message(Refused(…))` with `BadCertificate`, `TooOld`, `FromFuture` (built with `seal_seeded_with` and a matching signed receipt, so only the open check fails); another `interface` and another `method` give `WrongCall`; a message whose certificate names another master than `sender`, with a receipt signed for `sender`, gives `WrongSender`; a valid `delivered` final receipt gives `final_outcome: Some(CheckedFinal { outcome: Delivered, key_status: Unknown })`; a valid signed `rejected` gives `Some(Rejected(code))`; a `delivered` receipt for another message hash, and an unsigned `rejected`, give `None` and the proof still passes | `crates/mailbox_format/src/proof/tests.rs` (and `proof/tests/` sub-files if it grows past 400 lines) | OB-6 (unit, transport part) |
| T8 | Sender-key rule with a `RevocationSet` holding a fresh anchor for the sender master: not listed → `Good`; `retired` with `effective_from` after the send time → `Good`, at or before it → `SenderKeyRetired`; `compromised` with `effective_from` after T → `Good`, at or before T → `SenderKeyCompromised`, also when the send time is before it; the key listed only in **another** master's anchor → `Good`; a stale anchor that does not list the key → `Unknown`. Final-receipt key rule (D-E2a-9), with the destination master's anchor: a `delivered` receipt by an unlisted key gives `final_outcome.key_status: Good`; by a key in a stale anchor gives `Unknown`; by a `retired` key whose effective time is after the receipt time gives `Good`; by the same key at or after that time gives `None`; by a `compromised` key at any time gives `None`; the proof still passes in every `None` case | `crates/mailbox_format/src/proof/tests/revocation.rs` | OB-56, D-E2a-9 |

No Playwright test and no demo story: nothing a viewer can see changes
(section 9).

### 7.2 Checks

- `grep -rn "Receipt::Stored { at_secs" --include=*.rs crates apps` prints
  only places that also name `proof` or use `..`.
- `grep -rn "pub fn seal_to_seeded\|pub fn random" crates/mailbox_format/src`
  shows no public function that takes or returns a seal seed other than
  `seal_seeded` (point 5).
- `cargo check -p syneroym-mailbox-format --target wasm32-wasip2` passes
  (point 6).
- `cargo tree -p syneroym-roym-web --target wasm32-wasip2 -e normal -i
  syneroym-mailbox-format` still prints nothing (point 7).
- `python3 .github/scripts/check-planning-refs.py` exits 0 over the changed
  `.rs` files (comment rule). It is the gate CI runs, and it also finds design
  ids, task ids and "review round N".
- The ratchet gates of AGENTS.md ("Mandatory Ratchet Update") pass, and a
  number that got better is recorded in the same change.

### 7.3 How E2a avoids the kinds of findings in earlier reviews

- **A caller of a changed signature missed** (E1 P6). D-E2a-6 lists every
  caller of `MailboxStore::open`, `MailboxService::open` and `init_mailbox`,
  and every test that compares a whole `Receipt::Stored`, from a `grep` of the
  call and of the value, not only of a field name. The `grep` command is in
  D-E2a-6, and S0 runs it again.
- **A constructor that silently gives a weak default** (E1 P3). The store has
  no default signer in production; only the two `#[cfg(test)]` constructors
  make a random one. `MailboxService::open` refuses a key that is not the
  node's.
- **A design change not written down** (E1 R11). Section 2.3 lists every
  difference from change.md:606-682, and S6 writes them; the Facts rows that
  become false are named (point 9).
- **Two places say different things** (E1 R5, R9). The change doc's "E2a
  plan's choice (unverified)" at change.md:629, its Tasks list and task.md's
  E2a and E4b bullets are all changed in S6, in the same commit.
- **A stale link.** Every link was checked at `25fc56af`; S0 re-checks when
  `main` moved.
- **A file over its limit.** Section 7.4.

### 7.4 Size

**Files near a limit.**

| File | Lines now | Plan |
| --- | --- | --- |
| `crates/mailbox/src/service/tests.rs` | 712 | gains one `mod stored;` line; T5 is a new sibling file |
| `crates/substrate/src/runtime/router.rs` | 722 | one changed call line |
| `crates/substrate/tests/mailbox_service_e2e.rs` | 535 | about 15 lines of asserts (T6) |
| `crates/router/src/mailbox_pull/tests/helpers.rs` | 536 | one changed argument |
| `crates/mailbox_format/src/message.rs` | 473 | about 70 lines (`seal_seeded`, `verify_message`, the two private helpers); stays under 600 |
| `crates/mailbox_format/src/receipt/tests.rs` | 433 | one new case; T3 goes to `stored/tests.rs` |
| `crates/mailbox_format/src/message/tests.rs` | 405 | one `mod` line; T1 is a sibling |
| `crates/mailbox/src/store/tests/deposit.rs` | 364 | the changed asserts; new cases to a sibling if it would pass 400 |

No file is on the oversized list (`xtask/oversized-test-files.txt` names no
mailbox file). `DepositProof::check` is a list of calls to the helpers of
D-E2a-7, well under 100 lines.

**Components.** No Roym component changes (point 7), so there is no size table
for E2a. **Hub.** No Hub change.

## 8. Deferred backlog

No new row in [deferred-backlog.md](../../deferred-backlog.md). The parts that
E2a does not build are planned work of this milestone, not deferrals:

- under Q2 (a), OB-55, the record parts of OB-6, the guest route for step 1
  and the `Countersign` constructor go to E4b (and the E3 plan's check of the
  guest route), written into task.md and the obligations doc's Tasks list in
  S6;
- the router's use of the seeded seal and its kept proofs are E2b (task.md).

No `TODO` or `FIXME` marker is added.

## 9. Living docs and the change docs at close-out

- **`docs/system-architecture.md`**, "Service Mailbox":
  - The `deposit` row of the methods table (line 2122): "Answers
    `Receipt::Stored`, signed by the mailbox's node key over the mailbox DID,
    destination, sender, deposit id, SHA-256 of the sealed bytes, time-to-live
    and time. An identical repeated deposit answers the stored receipt
    again."
  - One short paragraph after the methods table, "**Signed `stored`
    receipt.**": what the mailbox signs, with which key and domain tag; that a
    sender reads an unsigned one as before; that a sender can later show the
    receipt with the seed and plaintext of a seeded seal, so that anyone can
    check which message was stored (`DepositProof` in `mailbox_format`); and
    that today no sender seals from a seed or keeps proofs (the router does
    from E2b). Do not cite the change doc or slice ids (living-doc rule).
  - The `receipts` store bullet
    ([line 2130](../../../system-architecture.md#L2130)) stays true; no change.
    Read lines 2107-2160 once for any sentence that calls the `stored` receipt
    unsigned; there is none today.
- **`docs/system-requirements-spec.md`**, the Service Mailbox line (1102): add
  one sentence: "The mailbox signs each `stored` receipt with its node key, so
  a sender can show a third party when its message was stored."
- **`docs/developer-guide.md`**: no change. It describes mailbox metrics and
  config, and neither changes.
- **`docs/TERMINOLOGY.md`**: no change in E2a. "Deposit proof" is defined in
  the obligations doc's Terms when E5 adds that doc's terms.
- **`AGENTS.md`**: no change.
- **Traceability matrix**: no change; E5 audits the OB rows.
- **Change docs**: the edits of S6. Both change docs stay `draft`. The
  obligations doc's `living-docs-touched` list already names the two living
  docs E2a changes; confirm it keeps them. Its `demo` list gains one line for
  E2a: `- none: no screen, command or working path a viewer can see changes
  (the mailbox signs a receipt that no screen shows)`. The mailbox doc gets the
  pointer row.
- **Demo close-out:** none. No screen, command or working path a viewer can see
  changes; the `deposit` answer gains a field that no screen shows. task.md
  says the same ("Demo: none"), and the obligations doc's new `demo` line says
  it too.

## 10. Exit criteria

1. The owner's answers to Q1 to Q4 are recorded in this plan, in section 2.1,
   and the code follows them.
2. Every row of section 4 is built, and nothing outside it changes behaviour.
3. Tests T1 to T8 exist and pass; the checks of section 7.2 hold.
4. The living docs of section 9 and the change doc edits of S6 are in the PR.
5. status.md and task.md are updated (S6).
6. `mise run verify` passes with no `--skip`, and status.md records its
   summary.

## 11. What E2a does not do

- The router does not seal from a seed, does not read the `deposit` answer and
  keeps no proof. No "deposit first" and no "retry until". That is E2b, whose
  plan must read the signed `stored` receipt at deposit time, because the
  mailbox replaces it at delivery (point 4).
- No sender checks the `stored` signature. A sender reads an unsigned or badly
  signed `stored` as today (change.md:631).
- No WIT, no host function, no `invocation.delivery()` (E2b).
- Under Q2 (a): no check of the receiver's service record or of `binding`
  (step 1), no record rows (steps 5 and 6, OB-55), no 24-hour rule, and no
  `Countersign` built from a deposit proof (point 8). All E4b. The constructor
  is a second one in `signed_record`, because the fields are private, and E4b
  reports the component sizes.
- No change to the mailbox's limits, eviction, sweep, receipt cap or error
  codes.
- No Roym change, no component size change, no Hub change.
- Nothing about the size of a proof inside an `obligation` wire call
  (point 10). The E3 and E4b plans check it against OB-48.
