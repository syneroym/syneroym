# M08E slice E3 — The obligation service and issue: implementation plan

*Reader: the developer (or AI) who carries out slice E3, the tool that reviews
this plan, and the project owner, who answers the questions in section 2.1. You
do not have the planning conversation. This plan is meant to stand alone.*

**Status: plan fixed after review round 1, 2026-12-10. The owner answered
section 2.1 on 2026-12-10 (Q1 to Q6). Every finding of
[slice-e3-review.md](slice-e3-review.md) is closed in this plan.**

**Base.** Every link was checked on `feat/m08e-e3-obligation-issue` at
`e1dd5fc5`, which is `main` after the merge of E2b
([PR #425](https://github.com/syneroym/syneroym/pull/425)). Links are relative
to this folder. "change.md:N" means line N of
[the obligations change doc](../../changes/roym-obligations/change.md) on this
base.

**Dependencies.** [task.md](task.md), section 4: E3 needs E1 (the revocation
source and `syneroym:signing/revocations`) and E2b (`enqueue-tracked`,
`queued-status` and `receiver_mailbox`). Both are "Merged" in
[status.md](status.md).

**Size and PRs.** task.md sizes E3 as L and asks this plan to check the size
first and to split E3 when it finds a clean cut. It does (section 2.1, Q1). The
recommended cut gives two PRs:

- **E3a — the `obligation` service** ([PR #426](https://github.com/syneroym/syneroym/pull/426),
  branch `feat/m08e-e3-obligation-issue`). The eighth Roym service, its data,
  its wire table, issue and receive as local methods, acknowledgements, the
  drive, backup, and the platform change that lets it deploy with no mailbox.
  No deal change and no Hub screen.
- **E3b — issue in a deal** (a new PR on its own branch, cut from `main` after
  E3a merges). The EEP commitment kinds and their tables, `transaction`'s issue
  path, the `eep` card, the Hub (wallet, card, quote form line) and demo story
  80.

If the owner answers Q1 (b), the two parts are one PR, in the same order.

**Extra points.** The prompt's field for extra points of this slice was
"none".

## 0. Read first, and the rules

- `AGENTS.md`, all of it. The rules this slice touches most:
  - Function length (100 lines) and match arms (about 10 lines). The deal
    tables already use one small function per (kind, state); keep that shape
    (D-E3-9).
  - File size (800 lines). Several `transaction` files are near the limit,
    and one parity test file is exactly at its ratchet cap; see section 7.4.
  - Module layout: `<name>.rs` beside `<name>/`, never `mod.rs`.
  - Imports: types by `use`, functions through their parent module.
  - Comments explain why, never which plan, slice or review finding.
  - Reuse the test harness: `SubstrateTestContext` and `common/roym.rs` for
    substrate tests, the shared `TestHost` for service tests.
  - "New crate naming": `crates/roym_obligation`, package
    `syneroym-roym-obligation`.
  - "Writing for readers" and the section "How this is shown to an end user".
- [session-strategy.md](../../session-strategy.md).
- [task.md](task.md), section 1 (W6, W7, the size rules), the E3 bullet of
  section 3, and section 5.
- [roym-obligations](../../changes/roym-obligations/change.md). The parts E3
  builds:
  - "Where it runs" and "Who signs what" (change.md:244-275).
  - "The EEP record" and "The `eep` commitment field" (change.md:285-366).
  - "Commitments" (change.md:368-410) and "Issue" (change.md:412-425).
  - "The send path" (change.md:601-611).
  - "An issuer or holder with no mailbox" (change.md:709-732).
  - "Restore from an old backup", the first and last paragraphs
    (change.md:807-829).
  - "Single writer and uniqueness", "Rows that grow", "Write order"
    (change.md:840-887).
  - "Records" for `eep-acknowledgement` (change.md:953-964), "Methods"
    (change.md:1030-1095) and "Card types" (change.md:1097-1107).
  - The OB rows of section 3.1 below, and OQ 1, 8, 9, 13, 17, 20, 23.
- [roym-value-exchange](../../changes/roym-value-exchange/change.md): VX-13,
  VX-14, VX-21, VX-50.
- [roym-agreements](../../changes/roym-agreements/change.md): AG-2, AG-4, AG-6,
  AG-24, AG-25. It is `done`; E3 adds Deviations only in the obligations doc.
- [service-mailbox](../../changes/service-mailbox/change.md): `D-C6-5`
  (mailbox.md:357). It is `done`; E3 adds a pointer row (section 2.3).
- [slice-e2b-implementation-plan.md](slice-e2b-implementation-plan.md): the
  queued interface E3 uses (its D-E2b-1).
- [slice-e0-review.md](slice-e0-review.md) to
  [slice-e2b-review.md](slice-e2b-review.md). Section 7.3 says how this plan
  avoids their kinds of findings.

### Terms used in this plan

- **EEP**, **issuer**, **holder**, **version**, **claim**, **fence**,
  **obligation address**: as in the obligations doc, section "Terms".
- **Issuer node / holder node.** The node of the person who signs the EEP /
  the node of the person the EEP names as holder.
- **Writer.** The quote author's `transaction` service, the only writer of an
  agreement's progress (agreements doc). The writer may be the issuer or the
  holder.
- **Tracked call.** A queued call made with `enqueue-tracked`
  ([proxy.wit:222-270](../../../../crates/wit_interfaces/wit/proxy/proxy.wit#L222)).
  Its state, its receiver's mailbox and its deposit proofs are read later with
  `queued-status`.
- **Junk call.** A wire call that names an EEP this node does not know, or is
  signed by someone who is not the holder of the version it names. It gets an
  error only and makes no row (OB-42).
- **Slot.** One of 4,096 per-hour counters for the per-caller limit
  (change.md:1056).

## 1. What E3 does, in one paragraph

E3 adds an eighth service to the Roym app, `obligation`. It is the only writer
and keeper of EEP records on a node. When an agreement that holds an
`eep-issue` commitment forms, the issuer's node signs version 1 of the EEP with
no person action, stores it with a unique insert on `(eep_id, 1)`, and sends it
as an `eep` card in the deal's conversation. The holder's node files the card,
stores the version, signs an acknowledgement and queues it to the issuer's
obligation address with "deposit first" and "retry until". The writer of the
agreement then moves the commitment from `promised` to `issued`. Before a node
signs a quote or an acceptance in which it gives an `eep-issue`, `obligation`
checks that its person has an active offering in that currency. The service
deploys `public`, with a mailbox when the operator gives one; a deploy with no
mailbox now succeeds with a warning. The Hub gains a wallet screen, the `eep`
card and an EEP line in the quote form. Demands, splits, holdings requests and
redemption come in E4a and E4b; their wire methods exist in E3 and answer
`not-built`.

## How this is shown to an end user

- A seller marks an offering "accepts EEPs" (this exists since M08D).
- When the seller writes a quote, the form now offers a line "EEP from the
  buyer", with a face value, a life (12 months by default) and a box
  "transferable", which is ticked.
- The buyer sees the EEP line in the quote, with "not transferable" when the
  box was cleared. The buyer accepts as for any quote.
- In the conversation, both people then see a new "EEP" card: the standard
  earnest-effort sentence, the face value, the expiry and "issued in this
  deal".
- A new "Wallet" tab shows "EEPs I hold" and "EEPs I issued", each with the
  sentence, the face value, the expiry and the state. When the issuer's node
  has no mailbox, the holder's wallet shows a warning.
- E3a alone shows nothing new to an end user: it adds the service and its
  methods. E3b shows the steps above. Demo story 80 (E3b) shows them; E4a and
  E4b extend it.

How a developer can see it work:

- E3a: `cargo nextest run -p syneroym-roym-obligation` runs the service tests;
  `roymctl app deploy roym crates/roym_core/app/roym.toml --mint-masters …`
  deploys eight services and prints one warning, "`obligation` has no mailbox;
  callers reach it only while it is online".
- E3b: `cargo nextest run -p syneroym-substrate --test roym_eep_issue_e2e`
  runs the two-node issue, and `mise run demo` runs story 80.

## 2. Points for the owner

### 2.1 Questions

#### Q1. Split E3 into E3a and E3b

E3 as task.md writes it holds: a new crate with about 20 methods and its
registration in about 40 places (section 5, D-E3-1), a change to the manifest
compiler and `roymctl`, a new host function (Q2), new record types, new
commitment kinds and states that touch every exhaustive match over
`CommitmentState`, `transaction`'s formation and filing paths (where six files
are within 80 lines of the 800-line limit), a new card type, a Hub screen, and a
demo story. It is larger than any M08E slice so far.

The cut is clean. `obligation.issue` and `obligation.receive` are local methods
that a service test can drive with plain inputs; they need no deal type. So:

- **E3a** — the service, its registration as the eighth service, the platform
  change for "no mailbox" (OB-67), the own-address host function (Q2), the EEP
  and acknowledgement records and their id, the store and its fence, `issue`,
  `receive`, `can-issue`, the wire table with acknowledge and deliver, the
  limits, the drive with its copy of proofs and `mailbox_of:`, `eep.get`,
  `eep.list`, `eep.verify`, export and import with the `restore:` row. No deal
  change, no Hub screen, no demo.
- **E3b** — `ResourceKind::Eep`, `eep-issue` and `eep-return` with their tables,
  the validator, the `eep` card, `transaction`'s calls to `can-issue`, `issue`
  and `receive`, the `eep-version` event, the Hub (wallet, card, quote form,
  words), the two-node test and demo story 80.

Options:

- **(a)** Split as above. Two PRs, E3a first. task.md section 3 gets two
  bullets and status.md two rows (S0 does it).
- **(b)** One PR with both parts.

**Recommendation: (a).** Each PR is one coherent review. E3a's service tests
fix the service's behaviour before any deal depends on it. The Hub size limits
are per PR (task.md section 1: Hindi catalog +1 KB per PR), and E3b's Hindi
strings are the largest Hub addition of the milestone, so E3b should carry
nothing else.

**Owner answer: (a), 2026-12-10.** Split E3 into E3a and E3b as above. E3a is
[PR #426](https://github.com/syneroym/syneroym/pull/426) on this branch; E3b
gets its own branch, cut from `main` after E3a merges. S0 replaces the E3
bullet of task.md section 3 with two bullets and adds the second status.md row.

#### Q2. Where the obligation address comes from

Every EEP version carries `issuer_address`, the service id (member master DID)
of the issuer's own `obligation` service (change.md:298, :325). The holder
calls it there. No host function tells a guest its own service id: the
`signing-identity` record has `signing-did`, `pubkey-hex` and `owner-did`, and
no service id
([signing.wit:85-97](../../../../crates/wit_interfaces/wit/signing/signing.wit#L85)).
Today the person's conversation and shop addresses reach a service only because
the person typed them into the profile
([profile_addresses.rs:23-45](../../../../crates/roym_catalog/src/app/profile_addresses.rs#L23)).

Options:

- **(a)** A new function in the `syneroym:invocation` interface,
  `service-id: func() -> string`: the member master DID of the service this
  guest runs as. The sandbox host and the native shim already know it (the
  record signer takes it:
  [record_signer.rs:166-172](../../../../crates/core/src/record_signer.rs#L166)).
  `roym_core::admit::service_id(host)` reads it. About 150 lines across WIT,
  both hosts, `TestHost` and the host parity harness, as E2b did for
  `delivery`.
- **(b)** A new optional `obligation_address` in the signed profile record,
  typed like `shop_address`. `obligation` reads it from `profile`, and
  `can-issue` refuses with `no-obligation-address` while it is missing.
- **(c)** An `obligation` setting that `roymctl roym enrol-signing` writes.

**Recommendation: (a).** The address is a fact the node knows, not a choice the
person makes. (b) adds a person step that can be forgotten or mistyped, and a
wrong address sends every holder's acknowledgement and demand to the wrong
service for the life of the EEP. (c) works only for `roymctl` deploys. (a) is
also what E4b needs for `reply_to` on demands and split requests.

**Owner answer: (a), 2026-12-10.** A new `service-id` function in the
`syneroym:invocation` interface. The owner noted that P6 is true whichever
option is chosen: a restore gives the installation new service addresses, so
the old `issuer_address` in every version signed before it stops reaching the
issuer. That is a fact about restores, not about this choice (section 2.2,
point 13, and a backlog row in section 8).

#### Q3. The keyed hash for the per-caller slot

The slot is "the first 2 bytes of HMAC-SHA256(node salt, caller DID) modulo
4,096" (change.md:1056). `hmac` is a workspace dependency, but
`cargo xtask check-roym-deps` allows only a fixed list for `roym_*` crates
([xtask/src/main.rs:184-200](../../../../xtask/src/main.rs#L184)), and `hmac`
is not on it. `sha2` is.

Options:

- **(a)** Add `hmac` to the allowlist for `roym_*` crates, and use it in
  `roym_obligation` only.
- **(b)** Write HMAC-SHA256 by hand over `sha2` in `roym_core` (about 20 lines,
  with the RFC 4231 test vectors).
- **(c)** Use `SHA-256(salt ‖ caller DID)` instead of HMAC.

**Recommendation: (a).** `hmac` is the RustCrypto crate from the same family as
`sha2`, already in `Cargo.lock`, and small. Hand-written crypto (b) is code to
review for no gain. (c) is probably safe for a slot choice with a secret prefix
of fixed length, but it departs from the design for no saving, and a reviewer
would have to argue why.

**Owner answer: (a), 2026-12-10.** `hmac` joins the allowed list of
`check_roym_deps` for `roym_*` crates, and only `roym_obligation` uses it.

#### Q4. Which record types E3 adds

task.md section 1, W6 says E3 adds "`EepPayload` and its `Cause`, the derived
EEP id, the five other record types". E3 signs only two of the six:
`eep` and `eep-acknowledgement`. `eep-demand`, `eep-decline`,
`eep-split-request` and `eep-holdings-request` are signed and checked only by
the E4b handlers, which answer `not-built` in E3.

Options:

- **(a)** E3 adds `eep` and `eep-acknowledgement` to `RECORD_TYPES`, with their
  payload types and checks. E4b adds the other four with the code that signs
  and checks them.
- **(b)** E3 adds all six types now, as W6 says; four have no caller until E4b.

**Recommendation: (a).** A payload type with no caller has no test that means
anything, and E4b's plan may still refine a field (it owns OB-47's shape
rules). The `cause` variants that need E4 (`returned`, `reinstated`, `split`,
`split-part`) are different: they are part of the `eep` record, so E3 defines
them all and E3's checks refuse the ones it does not build (D-E3-4). task.md and
the Tasks list are updated together in S0 when the owner answers.

**Owner answer: (a), 2026-12-10.** E3a adds `eep` and `eep-acknowledgement`;
E4b adds the other four with the code that signs and checks them. S0 changes
task.md's W6 to say which record types E3 adds.

#### Q5. The life of an EEP when the host stamps the signing time

The design says version 1 matches its commitment only when
"`expires_at_secs` minus the version's `issued_at_secs` equals
`expires_in_secs`" (change.md:388, OB-14). But the guest does not choose
`issued_at_secs`. `RecordDraft` has no time field
([envelope.rs:15-24](../../../../crates/signed_record/src/envelope.rs#L15)),
and the host stamps its own clock when it signs
([record_signer.rs:173-179](../../../../crates/core/src/record_signer.rs#L173)).
The guest must write `expires_at_secs` into the payload and the envelope expiry
before it signs, from its own clock. The two clocks read the same machine, but
a slow signature or a second boundary makes them differ, and in the parity
harness the host clock is fixed a little ahead of the wall clock on purpose.

Options:

- **(a)** The rule becomes: `expires_in_secs - MAX_ISSUE_CLOCK_GAP_SECS <=
  expires_at_secs - issued_at_secs <= expires_in_secs`, with
  `MAX_ISSUE_CLOCK_GAP_SECS = 60`. The issuer writes
  `expires_at_secs = now + expires_in_secs` from its clock, signs, and checks
  the stored version against the same rule before it stores it; when the first
  stamp is outside the window, it signs once more with
  `expires_at_secs = first.issued_at_secs + expires_in_secs`, and a version
  still outside it is dropped unsent, and the next sync tries again.
- **(b)** `RecordDraft` gains an optional `issued_at_secs`; the host refuses a
  draft whose time is more than the verifier skew from its clock, and uses it.
  A change to the `signing` WIT, `signed_record` and both hosts.
- **(c)** Drop the exact-life rule; check only `expires_at_secs > issued_at_secs`.

**Recommendation: (a).** It keeps the holder's protection: an issuer can shorten
the life by at most 60 seconds of a life of at least 7 days. (b) is a platform
change for one rule, and (c) lets a buggy or hostile issuer write any expiry.
The same rule then covers a reinstatement's moved expiry in E4a. The change doc
records it as a Deviation (section 2.3).

**Owner answer: (a), 2026-12-10, only with the fix of P1.** Option (a) as first
written could never pass in the parity harness: the harness pins the host
signing clock at `wall_now + 240`
([helpers.rs:776](../../../../crates/roym_web/tests/dual_build_parity/helpers.rs#L776),
[:935](../../../../crates/roym_web/tests/dual_build_parity/helpers.rs#L935)), and
the guest writes `expires_at_secs` from its own wall clock, so the first stamp
is 240 s short. D-E3-8 therefore signs again when the first stamp is outside
the window, as option (a) now says. The rule that a holder enforces is
unchanged.

#### Q6. Demo story 80 and the mailbox

The demo nodes deploy Roym with no mailbox
([20-roym-setup.sh:17-18](../../../../crates/substrate/tests/e2e/demo/20-roym-setup.sh#L17)).
With E3, Bob's wallet then shows the no-mailbox warning on the EEP Alice issued,
because Alice's `obligation` has no mailbox.

Options:

- **(a)** Keep the demo with no mailbox in E3b. The story shows the warning
  (it is true). E4b's plan decides whether story 80 adds a mailbox for its
  "demand while Alice is offline" step.
- **(b)** Add a mailbox to both demo nodes now.

**Recommendation: (a).** The issue story does not need a mailbox, and the
warning is part of what E3 builds (OB-69, wallet part). A mailbox node in the
demo is real work (a third node or an open mailbox role on S1), and only E4b's
step needs it.

**Owner answer: (a), 2026-12-10.** No mailbox in the demo. The story must wait
for the warning to appear, about 3 minutes, because two drive runs and one
outbox attempt stand between the issue and the warning (P13, D-E3-15).

### 2.2 Points found while reading

1. **No guest can verify a service record (input to E4b, as task.md asks).**
   No WIT function resolves, reads or verifies a `SignedEndpointInfo`. The type
   lives in the native `crates/core`
   ([types.rs:113](../../../../crates/core/src/dht_registry/types.rs#L113)),
   which depends on tokio, reqwest and pkarr. `pkarr` is used only by native
   crates (`core`, `community_registry`), it pulls `mainline`, `reqwest` and
   `tokio`, and `check-roym-deps` forbids it in `roym_*` crates. Building
   pkarr's packet check for `wasm32-wasip2` is not established in this repo and
   would bring a DHT client's dependency tree into every guest. **The likely
   route for E4b is a pure host function** (no network): "verify this signed
   service record text and return its service id, mailbox DID, mailbox key and
   validity", in the `syneroym:signing` package beside `revocations`. The same
   host could later offer "read this DID's current record", which the
   no-mailbox warning before accepting an `eep-issue` needs (backlog row of
   change.md:730). E3 builds neither; this is a finding for E4b's plan.
2. **The parity harness file is at its ratchet cap.**
   [helpers.rs](../../../../crates/roym_web/tests/dual_build_parity/helpers.rs)
   is 1,177 lines, and `xtask/oversized-test-files.txt:20` caps it at 1,177.
   Adding the eighth service adds about 30 lines there, and AGENTS.md forbids
   raising a baseline. So S4 first moves the per-service native wiring (the
   `wire!` rows, the factories and the `NativeDriver` build, about
   [lines 986-1154](../../../../crates/roym_web/tests/dual_build_parity/helpers.rs#L986))
   into a new sibling `dual_build_parity/native_wiring.rs`, then adds
   `obligation` there, and lowers the cap to the new line count.
3. **`TestHost::create` misses a row id repeated inside one call.** The real
   host refuses it; the test host checks only rows that already exist
   ([data_layer.rs:187](../../../../crates/roym_core/src/testing/data_layer.rs#L187)).
   The split write of E4b and E3's issue write make one row per id, so this
   does not bite E3, but S5 fixes the test host so a later bug cannot hide
   (one small test).
4. **`TestHost::enqueue_tracked` always succeeds**
   ([testing.rs:343](../../../../crates/roym_core/src/testing.rs#L343)). The
   drive's "no `sent:` when `enqueue` fails" path (change.md:874) needs a
   failure. S7 adds `TestHost::fail_enqueue(key)`.
5. **`intent.list` gives no price.** Its items carry no currency
   ([input.rs:93-107](../../../../crates/roym_catalog/src/app/intent_ops/input.rs#L93)),
   so `can-issue` cannot learn the offered currencies with one call. D-E3-6
   adds a local `catalog` method `intent.offered-currencies`.
6. **The statement's EEP position has the wrong id type.**
   `EepPosition.eep_id` is `u32`
   ([statement.rs:87](../../../../crates/roym_core/src/statement.rs#L87)); the
   design's id is the string `"eep_…"`. E3 does not touch the statement; E4c,
   which fills the section, must change the type. Recorded in section 8 so it is
   not lost.
7. **`Commitment.eep` already exists as hidden field number ten.** The
   selective-disclosure code already hides it and counts it
   ([sd.rs:136-149](../../../../crates/roym_core/src/deal/sd.rs#L136),
   [disclosure.rs:59-77](../../../../crates/roym_core/src/disclosure.rs#L59)).
   Only two checks refuse a non-null value:
   [deal.rs:362](../../../../crates/roym_core/src/deal.rs#L362) and
   [presentation/validate.rs:198-205](../../../../crates/roym_core/src/presentation/validate.rs#L198).
   So no hidden-field count changes. The field always serializes, as `null`
   for every other kind, and a parity test expects that
   ([dual_build_parity/deal.rs:51](../../../../crates/roym_web/tests/dual_build_parity/deal.rs#L51)).
8. **An old node refuses an EEP quote as a parse error.** `CommitmentKind` and
   `ResourceKind` are closed serde enums. A node without E3b fails to parse
   `"eep-issue"` in `verify_quote`, before any `commitment-kind-not-supported`.
   The product is not released, so there are no old nodes; noted only so a
   reviewer does not expect the friendlier code.
9. **`transaction`'s three paths to formation.** On the writer, the agreement
   forms in `finalize_agreed_deal`
   ([decide.rs:447-508](../../../../crates/roym_transaction/src/app/decide.rs#L447)),
   reached from the decision, a repeat and recovery. On the counterparty, it
   forms when the writer's countersigned half is filed
   ([sync.rs:566-658](../../../../crates/roym_transaction/src/app/sync.rs#L566)).
   E3b does not hook issue into any of these. It adds one idempotent pass,
   run from `transaction.sync` and `transaction.drive`, as
   `confirm_own_reservations` already does after formation
   ([sync/confirm.rs:52](../../../../crates/roym_transaction/src/app/sync/confirm.rs#L52),
   called at [sync.rs:160](../../../../crates/roym_transaction/src/app/sync.rs#L160))
   (D-E3-12). So `decide.rs` (736 lines) and `sync.rs` (658) grow by a few
   lines only.
10. **`CommitmentState` is one enum for every kind.** `Issued`, `Closed` and
    `Reinstated` join it
    ([transition.rs:15-24](../../../../crates/roym_core/src/deal/transition.rs#L15)).
    Every exhaustive match over it changes: `is_final`, the tables, the event
    log ([eventlog.rs:177-233](../../../../crates/roym_core/src/eventlog.rs#L177)),
    and the Hub's state words
    ([agreement_progress.ts:14-22, :57-79](../../../../crates/roym_web/ui/src/cards/templates/agreement_progress.ts#L14)).
    The cancel rule (cancel only while every commitment is `promised` or
    `payment-requested`,
    [progress.rs:268-271](../../../../crates/roym_core/src/progress.rs#L268))
    and the other-failed rule
    ([progress.rs:357](../../../../crates/roym_core/src/progress.rs#L357)) need no
    change: an `issued` EEP blocks cancel (`commitment-moved`) and is not
    cancelled by another commitment's failure, as the doc's table says.
11. **A count the guard test does not cover.** Section 5, D-E3-1 lists every
    place that names the Roym services. A guard test
    ([services/tests.rs](../../../../crates/roym_core/src/services/tests.rs))
    reads about ten of them as text and fails when one misses a service of
    `services::ALL`. Eleven places are not guarded (marked in D-E3-1). S4's
    check greps them.
12. **"Hub UI 28 passed" in status.md is not a real count.** The `hub-ui` gate
    runs 1,036 tests in 102 files (`target/gates/hub-ui.log`). E3's status
    lines quote the numbers from the log.
13. **A restore gives the installation new service addresses (P6).** The
    restore notice says it: "this installation has new addresses"
    ([backup.rs:27-31](../../../../apps/roymctl/src/commands/roym/backup.rs#L27)).
    So every EEP version signed before a restore names the old
    `issuer_address`, and the holder's acknowledgements, demands (E4b) and
    catch-up go to a dead address until the issuer signs a new version of that
    EEP, which it may never do. The design's catch-up assumes holders can
    still reach the issuer (change.md:811). E3 needs no code change: the
    version record is correct, and the address is a fact of the node. It is an
    input to E4b's catch-up, and a backlog row in section 8.

### 2.3 Deviations the implementer writes

S10 (E3a) and T7 (E3b) add these to the obligations doc's `## Deviations`,
under "Different from the design (E3)", each where it is built:

- (Q1 (a)) E3 is two slices, E3a and E3b, and why. task.md and the Tasks list
  name the same OB rows (S0).
- (Q2 (a)) The obligation address comes from a new `invocation.service-id`.
- (Q3 (a)) The slot hash uses the `hmac` crate, and `hmac` is on the
  `roym_*` allowlist of `check_roym_deps`.
- (Q4 (a)) E3 adds two record types; the other four come with E4b.
- (Q5 (a)) The life rule allows the issuer's clock 60 seconds: OB-14's text
  and "What matches means" (change.md:388) change in place, with "(Changed in
  E3)". The issuer may sign a version twice to land inside that window
  (D-E3-8); the holder's check is the same.
- (P3) A wire call that answers an error is a successful answer on the wire.
  `dual_build::handle_invoke` puts the JSON-RPC error inside `Ok(String)`
  ([dual_build.rs:13-30](../../../../crates/roym_core/src/dual_build.rs#L13)),
  so the sender's outbox records it `delivered` and no one retries it. The
  design's "the sender retries later" (change.md:1056) holds only for a
  transport fault. E3 does what it can on its own side (D-E3-7, D-E3-9's
  pacing); demands are where it matters, so the backlog row targets E4b
  (section 8).
- (P10) A repeated `obligation.import` of the same backup makes no second
  `restore:` row, so a re-import cannot widen E4b's catch-up window
  (D-E3-16).
- (P14) OB-38 is a Hub test on the receiving node in E3, not a service test:
  the quote card is what shows "offering rule not checked". T7 writes that
  into OB-38's Test cell.
- (D-E3-5) The issuer stores received acknowledgements as `ackin:` rows in
  `eeps`; the doc names no issuer-side row.
- (D-E3-6) `can-issue` reads a new local `catalog` method,
  `intent.offered-currencies`.
- (D-E3-7) The junk counter is built in E3a for `acknowledge` and `deliver`;
  OB-42's own test (for demands) stays E4b's.
- (D-E3-8) The node salt is two host salts (32 bytes) from `fresh_salts(2)`;
  the guest has no other secure random source.
- (D-E3-12) The issuer's node issues from one idempotent pass after formation,
  not from inside the decision.
- (D-E3-13) OB-38's "not checked" is always shown on the receiving node in E3:
  no node looks up the issuer's offerings.
- The service mailbox doc's `D-C6-5` changes: the compiler accepts
  `mailbox_methods` with no mailbox. A pointer row in the mailbox doc's own
  Deviations names the obligations doc.

## 3. What E3 meets

### 3.1 Criteria, per change doc

**roym-obligations** (each row's Test cell names its files when the slice
closes):

| Row | Part | Where | Tests |
| --- | --- | --- | --- |
| OB-4 | The service test: `obligation` reads both masters' anchors; an unreadable anchor gives `unknown`, and `eep.get` shows "revocation not checked". When the fresh check finds a revoked signing key, `eep.get` answers `revocation: revoked` with `revocation_reason`, so E3b's Hub shows the reason beside "revocation not checked" instead of a raw word | E3a; the Hub labels in E3b (both "revocation not checked" and the revoked reason) | A9 |
| OB-7 | Exact fields, no unknown field, no free text; the Hub shows the sentence of the record version | record: E3a; Hub: E3b | A3, B8 |
| OB-8 | Derived id; issuing twice signs nothing new | E3a | A3, A5 |
| OB-9 | Unique insert on `(eep_id, version)`; the loser's signed record is never sent | E3a | A5 |
| OB-10 | A version verifies after its delegated key's certificate expired, if signed inside it | E3a | A3 |
| OB-11 | Only: the record shows `expired` after `expires_at_secs` (`eep.get`, `eep.list`) | E3a; Hub word E3b | A9, B8 |
| OB-12, OB-13 | `can-issue` and the refusals at `quote.set` and `agreement.accept` | service E3a; signing paths E3b | A6, B4 |
| OB-14 | Issue at formation, the card, `receive` first, the match rule (with Q5) | service E3a; deal E3b | A5, A6, B5, B10 |
| OB-15 | The holder acknowledges once; the issuer stores it; a repeat is a no-op | E3a (two-node in E3b) | A7, B10 |
| OB-16 | Both EEP transition tables, every (state, event) pair | E3b | B2 |
| OB-22 | Only the version-1 case: after a restore of an old backup, the issuer takes version 1 from its own card and signs nothing new | obligation side E3a; transaction side E3b | A10, B6 |
| OB-31 | Exactly five wire methods, verified callers only; every other method `-32013` | E3a | A8, A12 |
| OB-36 | The `eep` card in the card table; the Hub renders it | E3b | B3, B8 |
| OB-37 | The validator's EEP value and life rules | E3b | B1 |
| OB-38 | The receiving node shows the offering rule "not checked" | E3b; the Hub, on the receiving node (P14) | B8 |
| OB-43 | `deliver` stores only an answer to a request this node sent or an extension of a held chain | E3a | A8 |
| OB-48 | No wire request string over 48 KiB; the measured size is written into the doc | E3a | A11 |
| OB-51 | The service test: the drive copies each new proof into its own rows | E3a | A7 |
| OB-57 | 60 calls an hour per slot; two callers in one slot share them | E3a | A8 |
| OB-60 | `demand`, `split`, `holdings` answer `not-built` | E3a | A8 |
| OB-64 | The drive deletes old counter rows, at most 500 a run | E3a | A7 |
| OB-65 | At most 4,096 slot rows per bucket; a new caller is accepted after 10,000 callers | E3a | A8 |
| OB-67 | Deploy with no mailbox succeeds; compiler and plan check accept; `roymctl app deploy` warns; the other refusals stay | E3a | A1 |
| OB-69 | Only the wallet part: `mailbox_of:<issuer>` from the status read, and the Hub warning on held EEPs | row E3a; Hub E3b | A7, B8 |
| OB-71 | `transferable` from the commitment into version 1; the version rule; the Hub default and "not transferable" | record E3a; commitment and Hub E3b | A3, B1, B8 |

The OB rows E3 does not meet stay with E4a, E4b and E4c as task.md says. OB-42's
node-wide junk counter is built in E3a (D-E3-7), but its test row stays E4b's:
E3a's share is that an honest call is never refused by that counter (A8).

Two rules outside the wire table also guard E3a: the Hub routes only the
`obligation` methods a person may call (P2, D-E3-1, a router test in S4), and
`eep.list` shows the revocation status stored with the row, so opening the
wallet reads no anchor (P15, S8).

**roym-value-exchange:** VX-13 (OB-12), VX-14 (OB-13), VX-21 (OB-10), VX-50
(OB-7). Their Test cells name the OB rows' files at close.

**roym-agreements:** AG-24 (OB-12, OB-38), AG-25 (OB-13, OB-37), and the EEP
kinds of AG-2, AG-4 and AG-6 (OB-16, B1, B2). The doc is `done`; E3 records the
EEP parts in the obligations doc's Test cells and leaves the agreements doc's
rows as they are, except the Test cells of AG-24 and AG-25, which say "Built in
M08E. The Test column then names the issuer-side service test": T7 writes the
test names there.

**service-mailbox:** none of its own. `D-C6-5` changes (section 2.3).

### 3.2 Schema versions

- `obligation`'s own `SCHEMA_VERSION = 1` (new service).
- `transaction`'s schema version does not change: an `eep` commitment is the
  same commitment row with a non-null `eep` field, and the `eep` card is a card
  row of a new type.
- `catalog` gains a method and no stored field.
- Record types: `eep` 1 and `eep-acknowledgement` 1 (Q4 (a)).
- Card types: `eep` 1.

## 4. Behaviour-change audit

Every wire or behaviour change is listed here. Everything else stays the same.

| Change | Who sees it | Part |
| --- | --- | --- |
| The manifest compiler and the supervisor's plan check accept `mailbox_methods` with no mailbox (they refused it before) | operators | E3a |
| `roymctl app deploy` prints one warning for each public service with `mailbox_methods` and no mailbox | operators | E3a |
| The Roym app has eight services; `web` and `transaction` depend on `obligation`; `obligation` depends on `catalog` | operators, every Roym node | E3a (`web`), E3b (`transaction`) |
| A new public service record for `obligation` in the registry | other nodes | E3a |
| `obligation` admits five methods over the wire from verified callers; every other method answers `-32013` | other nodes | E3a |
| `obligation.demand`, `.split`, `.holdings` answer the error `not-built` | other nodes | E3a |
| A wire caller over 60 calls an hour in its slot gets a rate-limit error | other nodes | E3a |
| New WIT function `syneroym:invocation/invocation.service-id` (Q2 (a)) | guests | E3a |
| New local `catalog` method `intent.offered-currencies` | `obligation` | E3a |
| `roymctl roym enrol-signing`, `roymctl roym backup` and the Hub's enrolment and backup screens include `obligation` | the person | E3a |
| The Hub routes `obligation.ping`, `.signing-status`, `.install-signing-certificate`, `.export`, `.import` and `eep.*` to `obligation`; the four local methods route nowhere | the Hub | E3a |
| `ResourceKind` gains `eep`; `CommitmentKind` gains `eep-issue` and `eep-return`; `CommitmentState` gains `issued`, `closed`, `reinstated` | every node that reads deals | E3b |
| `quote.set` and `verify_quote` accept `eep-issue` with a typed `eep` field; they refuse `eep-return` with `commitment-kind-not-supported` until E4a | quote authors, receivers | E3b |
| `quote.set` and `agreement.accept` refuse with `no-active-offering` or `currency-not-offered` when this node gives an `eep-issue` it cannot give | the person | E3b |
| An `eep` card is sent and filed; the card table has eleven types | both parties | E3b |
| An `eep-issue` moves `promised` → `issued` on the writer | both parties' progress | E3b |
| The presentation checker accepts a typed `eep` field | third parties | E3b |
| The Hub: wallet tab, `eep` card, EEP line in the quote form, state words | the person | E3b |

Unchanged: plain `enqueue`, `call`, the mailbox, every other Roym method's
admission, every existing commitment kind's table, the cancel rule, the
statement (its EEP section stays `not-available` until E4c), and the event
log's entries for non-EEP commitments.

## 5. Decisions this plan makes

### D-E3-1. The eighth service, and every place that names the services

Add `OBLIGATION` first, then follow the guard test. The list, checked on the
base (G = covered by the guard test in
[services/tests.rs](../../../../crates/roym_core/src/services/tests.rs);
U = not guarded, S4's grep checks it):

- **roym_core.** [services.rs:12-31](../../../../crates/roym_core/src/services.rs#L12):
  `pub const OBLIGATION = Service { name: "obligation", interface:
  "syneroym-roym:obligation/api@0.1.0" }`; `ALL: [Service; 8]` in manifest
  order (after `directory`); `SIBLINGS: [Service; 7]` and its doc comment.
  [router.rs:24-64](../../../../crates/roym_core/src/router.rs#L24): `ROUTES`
  rows for the exact names a person may call through the Hub:
  `("obligation.ping", …)`, `("obligation.signing-status", …)`,
  `("obligation.install-signing-certificate", …)`, `("obligation.export", …)`
  and `("obligation.import", …)`, plus `("eep.", OBLIGATION,
  MethodAuth::Owner)` for `eep.get`, `eep.list` and `eep.verify`. **No
  `"obligation."` prefix row**: `route` matches the first prefix, so a prefix
  row would make `obligation.issue`, `.receive`, `.can-issue` and `.drive`
  reachable from a Hub session, and a local dispatch path is admitted
  (`admit::admit` returns `Caller::Internal` for it). `issue` would then sign
  a binding EEP on a script's word. (P2. E4 adds `demand.`, `split.`,
  `holdings.`, `limit.`, `eeplog.` prefixes with their methods, which are
  person methods.) The test at
  [router.rs:290-295](../../../../crates/roym_core/src/router.rs#L290) (U)
  gains `"obligation"`, and a new test asserts that `obligation.issue`,
  `.receive`, `.can-issue` and `.drive` are not routable (S4).
  [method.rs:26-36](../../../../crates/roym_core/src/method.rs#L26): `pub mod
  obligation;` for the shared input and output types.
- **Manifest** [roym.toml](../../../../crates/roym_core/app/roym.toml):
  `web.depends_on` (:13) gains `obligation`; a new `[services.obligation]`
  (D-E3-2). E3b adds `obligation` to `transaction.depends_on` (:83) and updates
  its comment (:78-82).
- **Workspace and build.** Root `Cargo.toml` workspace dependency
  `syneroym-roym-obligation = { path = "crates/roym_obligation" }`;
  `mise.toml:63`, the `build:roym` loop (G);
  [xtask/src/main.rs:156-164](../../../../xtask/src/main.rs#L156), the
  `siblings` list of `check_roym_deps` (G), and the allowlist for Q3 (a).
- **Substrate.** `crates/substrate/Cargo.toml:41-48` and the `roym` feature
  (:104-114, comment :97); [runtime/roym.rs](../../../../crates/substrate/src/runtime/roym.rs):
  `init_roym_obligation` modelled on `init_roym_scheduling` (:403-443) (G), its
  push at :92-108, the owner loop at :124-134 (U), `ROYM_BINDINGS` at :513-520
  (checked by `runtime/roym/tests.rs:9-37`), comments at :78 and :144;
  [runtime/tests.rs:111-114](../../../../crates/substrate/src/runtime/tests.rs#L111)
  (U): the `NativeHostFactory::new` count goes from 8 to 9. The wake needs no
  code: `register_roym_wakes` reads it from the manifest (:571-593).
- **Test constants.** `crates/core/src/test_constants.rs:169-202`:
  `roym_obligation_wasm_path()` (G).
- **Parity harness** (`crates/roym_web/tests/dual_build_parity/`): first the
  move of point 2.2.2, then the `NativeObligation` wiring (G for
  `wasm_paths` and the two dispatch arms), `test_proxies.rs:11-17, :144-151,
  :201-216` (U), `fixtures.rs:159-170` (`expected_schema_version`) and
  `:479-493` (`WIRE_REFUSED_VERBS` gains `obligation.ping`) (U), and
  `crates/roym_web/Cargo.toml:53-59` (dev-dependency).
- **Method contract** (`crates/roym_web/tests/method_contract/`):
  `contract.rs` (the `obligation_api` import, a typed-input test as for
  catalog at :50-65, the dispatch list at :162-169, and the admitted tables at
  :226-229) (U); `old_record_word.rs:49-58` (U); a new `shapes_obligation.rs`
  in `method_contract.rs:56-65`, with fixtures in `tests/method_shapes/`.
- **roymctl.** [signing.rs:12-13](../../../../apps/roymctl/src/commands/roym/signing.rs#L12)
  `SIGNING_SERVICES` (G); [backup.rs:33-42](../../../../apps/roymctl/src/commands/roym/backup.rs#L33)
  `EXPORT_SERVICES` and `IMPORT_ORDER` (G). `obligation` is exported last and
  imported last: it depends on no service's restored rows.
- **Hub.** [enrolment.ts:7-14](../../../../crates/roym_web/ui/src/session/enrolment.ts#L7)
  (G); [backup.ts:6-45](../../../../crates/roym_web/ui/src/screens/backup.ts#L6)
  (G), `backup.test.ts:24-41, :63-76` (U), the label `backup-bundle-obligation`
  in `en.ftl:304-309` and `hi.ftl:293-298` (U); the Playwright test title
  and count in
  [roym-hub.spec.ts:357-363](../../../../crates/substrate/tests/e2e/tests/roym-hub.spec.ts#L357)
  (U): the title says "shows the six service bundles" and must say seven, and
  the count goes from 6 to 7 (P11).
- **E2e harnesses.** `node-boot.ts:32-40` `ROYM_SERVICES` (G);
  `tests/common/roym.rs:38-39` `SIGNING_SERVICES` (G);
  `roym_restore_e2e.rs:31-36` (G) and `:64` (U); `roym_trust_e2e.rs:346-347`
  (G).
- **Comments and titles** that say six or seven: `.config/nextest.toml:36`,
  `.github/actions/ci-build-and-test/action.yml:32`, `node-boot.ts:66`,
  `fixtures.rs:479`, `runtime/router.rs:172`, `config.sample.toml:296`, and
  the comment "The six services" above the router test at
  [router.rs:290](../../../../crates/roym_core/src/router.rs#L290) (P11). Each
  becomes seven. S4's grep checks the count words too (section 7.2).

### D-E3-2. The manifest entry

```toml
[services.obligation]
service_type = "wasm"
source = "target/wasm32-wasip2/release/syneroym_roym_obligation.wasm"
interfaces = ["syneroym-roym:obligation/api@0.1.0"]
visibility = "public"
# A deferred call can only reach a service through its one `invoke`, so the
# admission table, not this list, decides which methods a mailbox may carry.
mailbox_methods = ["syneroym-roym:obligation/api@0.1.0#invoke"]
# `can-issue` reads the person's active offerings.
depends_on = ["catalog"]

[services.obligation.health_check.rpc]
interface = "syneroym-roym:obligation/api@0.1.0"
method = "status"

[services.obligation.wake]
interface = "syneroym-roym:obligation/api@0.1.0"
method = "invoke"
params = '[ "{\"method\":\"obligation.drive\",\"params\":{}}" ]'
every_secs = 60
timeout_ms = 10000
```

No `mailbox` key: the operator chooses it at deploy (`--mailbox
obligation=<did|auto>`). No `on_events`: nothing on the event bus concerns the
drive.

### D-E3-3. The crate

`crates/roym_obligation`, a copy of `roym_catalog`'s shape: `Cargo.toml` with
`crate-type = ["cdylib", "rlib"]`, the same target-independent dependencies
plus `hmac` and `sha2` (Q3 (a)), the same wasm32 and native dependencies, and
`wit/world.wit` with the same imports as catalog and the `api` interface
(`invoke`, `status`). Files:

| File | Holds |
| --- | --- |
| `src/lib.rs`, `src/guest.rs`, `src/native.rs` | as in `roym_catalog` (`NativeObligation`) |
| `src/api.rs` | `WIRE_REACHABLE`, the `service_methods!` table, `method_table()` |
| `src/app.rs` | `SCHEMA_VERSION`, collection names, `status`, `invoke` (admit, rate limit, dispatch) |
| `src/app/store.rs` | row ids and typed rows of `eeps`, `held`, `settings`, `counters` |
| `src/app/issue.rs` | `can-issue`, `issue` |
| `src/app/receive.rs` | `receive`, the acknowledgement, `deliver` |
| `src/app/wire.rs` | `acknowledge`, the `not-built` handlers, the request size check |
| `src/app/limits.rs` | salt, slot, counters, junk counter |
| `src/app/drive.rs` | `obligation.drive` |
| `src/app/verify.rs` | revocation source, `eep.verify` |
| `src/app/views.rs` | `eep.get`, `eep.list` |
| `src/app/backup.rs` | export, import, `restore:` rows |
| `src/app/<module>/tests.rs` | service tests per module |

The pure types (payloads, id, checks, method inputs and outputs) live in
`roym_core` (`roym_core::eep` and `roym_core::method::obligation`), so
`transaction` and the Hub contract tests share them.

`WIRE_REACHABLE` is exactly the doc's table (change.md:1035-1041). `invoke`:

```text
invoke(host, req):
  caller = admit::admit(host, WIRE_REACHABLE, req.method)?   // -32013 / anonymous refused
  if caller is Verified(did):
      limits::take_slot(host, did, now)?                     // rate-limit error, OB-57
  api::dispatch(host, req) or method_not_found
```

Every refusal of `obligation` is a domain error in the existing form,
`Response::invalid_params("<code>")` (`-32602`, the code as the message), as
`transaction` answers `reserve-failed`
([agreement_ops.rs:291](../../../../crates/roym_transaction/src/app/agreement_ops.rs#L291),
[envelope.rs:62-64](../../../../crates/roym_core/src/envelope.rs#L62)). The rate
limit answers `rate-limited`. No new JSON-RPC code is added: `-32010` to
`-32013` already mean sign-in and ownership states in the Hub's RPC client
([rpc.ts:41-47](../../../../crates/roym_web/ui/src/rpc.ts#L41)).

### D-E3-4. The EEP record in `roym_core::eep`

New module `crates/roym_core/src/eep.rs` with `eep/tests.rs`:

```rust
pub const RECORD_EEP: &str = "eep";
pub const RECORD_EEP_ACKNOWLEDGEMENT: &str = "eep-acknowledgement";
pub const MIN_EEP_LIFE_SECS: u64 = 7 * 24 * 60 * 60;
pub const MAX_EEP_LIFE_SECS: u64 = 5 * 365 * 24 * 60 * 60;
pub const MAX_ISSUE_CLOCK_GAP_SECS: u64 = 60; // Q5 (a)

#[serde(deny_unknown_fields)]
pub struct EepPayload {
    pub eep_id: String, pub version: u32, pub prior: Option<String>,
    pub status: EepStatus,              // live | closed
    pub issuer_did: String, pub holder_did: String, pub issuer_address: String,
    pub currency: String, pub face_value_minor: i64, pub expires_at_secs: u64,
    pub transferable: bool, pub cause: Cause,
}

#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Cause {
    Issued { agreement: String, commitment_id: String },
    SplitPart { parent: String, parent_version: u32, part: u32, parts: u32 },
    Returned { agreement: String, commitment_id: String },
    Reinstated { agreement: String, commitment_id: String },
    Split { request: String, parts: Vec<SplitPartRef> },
    // "transferred" and any unknown kind fail to parse -> cause-not-supported
}

pub fn eep_id(issuer_did: &str, origin: &Origin) -> String;   // content_digest("eep_", …)
pub fn check_payload(p: &EepPayload, envelope_issuer: &str) -> Result<(), EepError>;
pub fn check_issued_version(env: &VerifiedRecord, expect: &IssueFacts) -> Result<(), EepError>;
```

- `eep_id` uses `content_digest("eep_", { issuer_did, origin })`
  ([envelope.rs:224](../../../../crates/signed_record/src/envelope.rs#L224)),
  integers only, with `origin` = `{ agreement, commitment_id }` or
  `{ parent, parent_version, part }` (change.md:337-340).
- `check_payload` holds every field rule of change.md:320-330 that one version
  shows by itself: `version`/`prior` agree; `status` agrees with the cause;
  `holder_did != issuer_did`; `issuer_did` equals the envelope issuer; currency
  known to `money::currency_minor_exponent`; `1 <= face_value_minor <= 10^15`;
  the envelope expiry equals `expires_at_secs`; for `Issued`, `eep_id` is the
  derived id. A `transferred` or unknown cause fails as
  `EepError::CauseNotSupported` (code `cause-not-supported`), because serde
  refuses the tag; the check maps that parse error to the code.
- E3 builds only `Issued`. `check_payload` accepts the other causes' shapes, so
  a held chain can grow in E4 with no format change, but `obligation` itself
  signs only `Issued` in E3.
- `check_issued_version(env, expect)` is the one "matches" rule
  (change.md:388), shared by `obligation.issue` (a found card after a restore),
  `obligation.receive` and `transaction` (E3b): derived id for (agreement,
  commitment), issuer = giver's DID, holder = receiver's DID, `live`,
  version 1, currency, face value, `transferable`, and the life rule of Q5.
- `transferable` rule (OB-71): a later version with another value than its
  prior is refused (`EepError::TransferableChanged`); `check_chain_step(prior,
  next)` holds it, with the version/`prior` link and the unchanged currency and
  face value. In E3 only `deliver` uses it.
- `EepAcknowledgementPayload` (change.md:956-963), `deny_unknown_fields`,
  with `check_ack(env, acked: &VerifiedRecord)`: envelope subject equals
  `acknowledges`, envelope issuer equals `holder_did`, the fields equal the
  acknowledged version's.
- `RECORD_TYPES` ([record.rs:19-37](../../../../crates/roym_core/src/record.rs#L19))
  gains `("eep", 1)` and `("eep-acknowledgement", 1)`; the two constants go
  there too. The old-word test (`record/tests/old_record_word.rs`) walks the
  table and needs no change.
- Every verification of an EEP record uses `VerifyOptions::new(now)
  .allowing_expired().with_revocations(&set)`, then applies the EEP's own
  expiry rule (change.md:280).

### D-E3-5. Rows

All of `obligation`'s rows, by collection. Row ids use `:` as in the doc.

| Collection | Row | Fields | Written by |
| --- | --- | --- | --- |
| `eeps` | `ver:<eep_id>:<version>` | `envelope`, `eep_id`, `version`, `holder_did`, `status`, `expires_at_secs`, `issued_at_secs`, `revocation` (`good` or `unknown`, from the verification that admitted the version) (indexed: `eep_id`, `holder_did`) | `issue` (fence) |
| `eeps` | `ackin:<acked record_id>` | `ack_envelope`, `eep_id`, `version`, `received_at_secs` | `acknowledge` (fence: a repeat is a no-op) |
| `eeps` | `restore:<n>` | `backup_at_secs`, `restored_at_secs` | `import` (fence on the next `n`) |
| `held` | `held:<eep_id>:<version>` | `envelope`, `eep_id`, `version`, `issuer_did`, `issuer_address`, `status`, `expires_at_secs`, `revocation` | `receive`, `deliver` (fence) |
| `held` | `ack:<acked record_id>` | `ack_envelope`, `idempotency_key`, `state`, `receiver_mailbox`, `last_read_at_secs`, `proofs: [string]` | `receive` (fence), the drive (updates) |
| `held` | `out:<idempotency_key>` | `target`, `method`, `request`, `retry_until_secs`, `deposit_first` | in the same `create` as the record it sends |
| `held` | `sent:<idempotency_key>` | `sent_at_secs` | the drive, after `enqueue-tracked` accepted |
| `held` | `mailbox_of:<issuer_did>` | `value` (`none` or a mailbox DID), `read_at_secs` | the drive (overwritten) |
| `settings` | `salt` | `salt_hex` (32 bytes) | first need (fence; the loser reads the winner's) |
| `counters` | `count:<key>:<bucket>` | `n` | `limits` |

- Issuer-side rows live in `eeps`, holder-side rows in `held`, as the doc says
  (change.md:845, :861). The doc names no issuer-side row for a received
  acknowledgement; `ackin:` is that row (section 2.3).
- `out:`/`sent:` rows go in the collection of the record they send; in E3 only
  the holder sends, so they are in `held`. E4b's issuer-side `out:` rows go in
  `eeps` (change.md:859).
- E3 deletes no `out:`/`sent:` pair; that cleanup is E4c's (OB-66). In E3 they
  grow by one pair per acknowledgement, which is bounded by the EEPs this node
  holds.
- The `ack:` row keeps the idempotency key after `out:`/`sent:` are gone, so
  the drive can still read the call's status (change.md:859).

### D-E3-6. `can-issue` and `catalog.intent.offered-currencies`

`obligation.can-issue { currency }` answers `{ ok: true }` or an error with
code `no-active-offering` or `currency-not-offered` (change.md:414). It calls a
new local `catalog` method:

```text
intent.offered-currencies {}  ->  { currencies: [string] }   // sorted, unique
```

It reads every intent of kind `offer` with status `active`, takes the current
version's `price.currency` when the price has one, and returns the set. An
offering with no price offers no currency (change.md:414). It is local-only:
not in `catalog`'s `WIRE_REACHABLE`, so another node gets `-32013`. `can-issue`
answers `no-active-offering` when `catalog` has no active offering at all
(a second field, `active_offers: u32`, in the answer, so one call decides both
codes).

The `catalog` method count in the method contract changes by one.

### D-E3-7. Limits

- **Salt.** `settings/salt`: 32 bytes from `fresh_salts(2)` (the only secure
  random source a guest has,
  [signing.wit:82-85](../../../../crates/wit_interfaces/wit/signing/signing.wit#L82)),
  created with `create`; a race loser reads the winner's row. Not exported:
  a restored node draws a new salt, which only reshuffles the slots.
- **Slot.** `slot = u16::from_be_bytes(hmac_sha256(salt, did)[0..2]) % 4096`;
  key `slot:<n>`, bucket `floor(now / 3600)`, limit 60 (OB-57, OB-65).
- **Junk counter.** Key `junk`, bucket per hour, limit 100 for the whole node.
  A wire method looks up the record its call names first, as it must anyway
  to do any work (one read per record). A call that names a known row, from
  the party that row expects, is never refused by this counter: only a call
  that fails that lookup counts. Past 100 in the bucket, a *junk* call
  answers a rate-limit error instead of `eep-unknown` or `not-holder`
  (D-E3-3). Reading first is what keeps an hour of junk calls from refusing
  honest acknowledgements (P3).
- **Send pacing.** `count:send:<target>:<bucket>`, limit 30 an hour per target
  address: the drive enqueues at most that many `out:` rows to one obligation
  address (D-E3-9). The receiver's 60-per-slot limit counts the caller DID,
  and one holder sends every acknowledgement as the same caller, so the
  sender paces itself below that limit.
- **Counter writes.** Read the row, then `put` `n + 1`. Two racing calls can
  both pass at the edge; the limits bound work, not exact rates
  (change.md:1054), so no fence is needed.
- **Cleanup.** The drive deletes counter rows whose bucket is older than the
  current bucket of its kind, at most 500 per run (OB-64).

### D-E3-8. Issue, on the issuer node (local method)

```text
obligation.issue { agreement, commitment_id, holder_did, currency,
                   face_value_minor, expires_in_secs, transferable,
                   found_card: Option<envelope> } -> { envelope }

1. issuer = signing::owner_did; address = admit::service_id(host)   // Q2 (a)
2. id = eep::eep_id(issuer, Issued{agreement, commitment_id})
3. if ver:<id>:1 exists: return its envelope                       // OB-8
4. if found_card: verify it (allow expired, revocations), check_issued_version
   against the input; ok -> create ver:<id>:1 from it (with the
   verification's revocation status), return it                    // OB-22
                         bad -> error eep-terms-mismatch, store nothing
5. sign version 1 as the person (Principal from signing::person_principal):
   expires_at = now + expires_in_secs; envelope expiry = expires_at
6. verify the signed version (allow expired, revocations of both masters),
   check_payload, check_issued_version(signed, input). Keep the revocation
   status it reports.
   The gap rule (Q5, P1): the host stamps `issued_at` from its own clock, so
   when `expires_at - issued_at` is outside the window, sign once more with
   expires_at = signed.issued_at + expires_in_secs (payload and envelope
   expiry), and verify again. A version still outside the window answers
   issue-clock-gap and stores nothing (the next sync tries again). The
   parity harness makes the first stamp 240 s short on every issue, so this
   retry is the normal path there, and it costs one extra signature.
7. create [ver:<id>:1] with the revocation status; Some(_) (a race) -> read
   and return the stored one, and drop the new signature unsent     // OB-9
8. return the envelope
```

`expires_in_secs` outside 7 days to 5 years answers `eep-life-range` (OB-37's
rule is also checked here, because a local caller could skip the validator).

### D-E3-9. Receive, acknowledge and the send path, on the holder node

```text
obligation.receive { envelope } -> { verified: bool, revocation: good|unknown }
  1. verify (allow expired, revocations of the issuer and holder masters);
     a verify error answers `eep-invalid` with its reason and makes no row.
     check_payload. This node's person must be holder_did, else `not-holder`
     and no row.
  2. if held:<id>:<v> exists: return its stored verdict (no new signature)
  3. create in `held`, one call:
       held:<id>:<v>, ack:<record_id>, out:<key>
     where the acknowledgement is signed first (auto, as the person),
     key = content_digest("ack_", { acks: [record_id] }),
     request = obligation.acknowledge { acknowledgements: [ack], versions: [envelope] },
     target = Service(version.issuer_address), retry_until = ack time + 30 days,
     deposit_first = true
  4. return the verdict (verified, and the revocation status of step 1)
```

Only a version that verifies is stored and acknowledged, and the two accepted
verdicts are exactly `verified: true` with `revocation: good` and with
`revocation: unknown` (an unreadable anchor is not a refusal, OB-4). Every
other outcome is an error with no row: a bad signature, a field rule of
`check_payload`, a lifetime outside the window, or a signing key retired
before the record's own time, or compromised with no countersign (OB-28). So
a version whose key was revoked as compromised, with no countersign, is
neither stored nor acknowledged; its card stays in the conversation as
evidence and the commitment does not move (P8).

The step-3 `create` is all-or-nothing. Of two racing `receive` calls for one
version, one stores all three rows; the other's `create` is refused, so it
reads `held:<id>:<v>` and returns that row's verdict. Its signed
acknowledgement was never stored, so it is dropped and not sent (P8).

`transaction` (E3b) calls `receive` when it files an `eep` card. `receive`
does not check the agreement: `transaction` holds the commitment and runs
`check_issued_version` itself before it moves the commitment.

The wire method on the issuer:

```text
obligation.acknowledge { acknowledgements: [env], versions: [env] } -> {}
  for each ack: find ver:<id>:<v> the ack names in `eeps`   // one read, first
     none -> junk (count it; error eep-unknown, or rate-limited past 100)  // catch-up is E4b's
     verify ack; check_ack against the stored version; signer is its holder
     else -> junk (count it; error not-holder, or rate-limited past 100)
     create ackin:<acked record_id>; Some(_) -> no-op               // OB-15
```

A known version whose acknowledgement is honest is never turned away by the
junk counter, because the counter is only reached after the lookup shows the
call is junk (D-E3-7, P3). `deliver` is the same shape: it looks the chain row
up first.

`versions` is carried for E4b's catch-up; E3 reads only the stored version.
A request with more than 16 acknowledgements is refused (`too-many-records`).

**The drive** (`obligation.drive`, every 60 s), bounded per run like
`transaction.drive`:

1. For each `out:` row with no `sent:` row (at most 50 per run, and at most
   30 an hour to one target address, D-E3-7's send pacing): call
   `enqueue-tracked(Service(target), OBLIGATION.interface, "invoke",
   [request], CallOptions{ idempotency_key: key, .. }, QueueOptions{
   deposit_first, retry_until_secs })`. On `Ok`, create `sent:<key>`. On an
   error, leave it for the next run.
2. For each `ack:` row whose state is not final, oldest `last_read_at_secs`
   first (at most 50 per run): read `queued-status(key)`. Store the state and
   the read time when the read returns one; copy every proof not yet in
   `proofs` (OB-51); and when `receiver_mailbox` is `mailbox(did)` or
   `no-mailbox`, overwrite `mailbox_of:<issuer>` with it and the time
   (OB-69). `unknown` writes nothing.
   - `None` after a *non-final* state, with a `sent:` row, means the router
     lost the row before the call ended: a status row lives until 14 days
     after the call ends, and only an ended row is pruned or evicted to make
     room (`prune`, `make_room`). The call may never have been delivered, so
     delete the `sent:` row and leave the `ack:` row as it is. Step 1 then
     enqueues the same `out:` row again under the same idempotency key, and
     the issuer's `ackin:` fence makes the repeat a no-op (P16). The
     `retry_until_secs` on the `out:` row still bounds this: once it has
     passed, the enqueued call ends `given-up` at once and the next poll
     reads that final state.
   - `None` after a *final* state happens on the one extra read a `delivered`
     call gets. The state becomes `status-lost`, so no later run polls the
     row again; the final state was already known and the copied proofs stay
     (P4).
   - `None` with no `sent:` row is not polled at all: step 1 still has the
     call.
3. Delete counter rows of old buckets, at most 500 (OB-64).
4. Return `{ sent, polled, deleted, again }`; `again` when a bound was hit.

"Final" here is `delivered`, `rejected`, `given-up` or `status-lost`; a
`delivered` call still gets one more read, so a late final receipt is copied
into the proof. Polling by the oldest read is what keeps 50 long-dead rows from
starving newer ones (P4).

Sending at most 30 calls an hour to one issuer address keeps this node under
that receiver's 60-per-slot limit, which counts the caller DID: every
acknowledgement from this holder reaches the issuer as the same caller. A
holder that acknowledges more than 30 EEPs from one issuer in an hour waits a
few more drive runs; nothing is lost, because the `out:` row stays until it is
sent (P3).

### D-E3-10. `deliver` on the holder node (wire)

```text
obligation.deliver { answers: Option<rec>, records: [env] } -> {}
```

The acceptance rule of OB-43. In E3 this node has sent no request (demands,
split and holdings requests are E4b's), so only the second case can pass: a
version whose `prior` is the record id of a `held:` row and that passes
`check_chain_step`. It is stored as `held:<id>:<v+1>` and acknowledged as in
`receive`. Every other record is dropped: no row, error only, counted as junk.
E3 has no producer of such a delivery (closing and reinstated versions arrive
as cards in E4a), so A8 drives it with a hand-built version.

### D-E3-11. The request size limit

`wire::check_request_size(request: &str)` refuses a request string over
48 KiB (49,152 bytes), measured as the one string argument of `invoke` as sent
(change.md:1055). The sender checks before it stores the `out:` row, so a
too-large request is never queued; the receiver checks first in each wire
method. A11 measures one `eep` version with its certificate, and the largest
acknowledge call (16 acknowledgements and 16 versions; E3 sends one of each),
and S10 writes the numbers into change.md:1055.

### D-E3-12. Issue in a deal (E3b, `transaction`)

- **The commitment.** `ResourceKind::Eep`; `CommitmentKind::EepIssue`,
  `CommitmentKind::EepReturn`. `check_kind_pair`
  ([check.rs:43-54](../../../../crates/roym_core/src/extension/check.rs#L43))
  allows `(Eep, EepIssue)` and `(Eep, EepReturn)`. An EEP commitment has no
  extension.
- **The field.** `Commitment.eep` stays `Option<serde_json::Value>` on the
  wire, so the hidden-field code is untouched (point 2.2.7). A new
  `roym_core::eep::CommitmentEep` parses it by `kind`:
  `EepIssueTerms { face_value_minor, expires_in_secs, transferable }` and
  `EepReturnTerms { eep_id, version, eep_record, face_value_minor }`, both
  `deny_unknown_fields`. `validate_commitment`
  ([deal.rs:359-373](../../../../crates/roym_core/src/deal.rs#L359)) replaces
  the null check: a non-EEP kind still needs `null` (`eep-field`); an EEP kind
  needs its terms, with `face_value_minor == declared_value_minor`, value
  1 to 10^15, life 7 days to 5 years for `eep-issue`, and `window`,
  `location`, `details`, `extension` and every currency-only field `null`
  (OB-37). The currency rule needs `DealTerms`, so it sits in
  `DealTerms::validate`: an EEP commitment's currency is `terms.currency` by
  construction (the terms carry no other currency), which is what OB-37
  asks. `presentation/validate.rs:198-205` gets the same parse.
- **`eep-return` waits.** `quote.set` and `verify_quote` refuse `eep-return`
  with `commitment-kind-not-supported` until E4a. Its table exists (OB-16).
- **The tables.** New `step_eep_issue` and `step_eep_return` in
  `transition.rs`, one small function per state, exactly the doc's tables
  (change.md:394-404). New events: `CommitmentEvent::EepVersion(EepOutcome)`
  with `EepOutcome { Issued, Closed, Reinstated }`. For the old kinds every
  `EepVersion` is `Refused`; for the EEP kinds `GiverHalf`, `ReceiverHalf` and
  `PaymentRequest` are `Refused`, and `Failure` is refused for `eep-issue`.
  `is_final` covers `Issued`, `Closed`, `Reinstated`. `claimed` stays `None` on
  the EEP kinds. `transition.rs` grows to about 330 lines; if it passes 400,
  the EEP tables go to `transition/eep.rs`.
- **The progress event.** `AgreementEvent::EepVersion { commitment_id,
  outcome, record_id }`, applied like a half: the record id goes into
  `halves` ([progress.rs:308-334](../../../../crates/roym_core/src/progress.rs#L308)).
- **The event log.** `Issued` and `Closed` map to `CommitmentSettled` with the
  version as the settling record; `Reinstated` maps to `CommitmentFailed`
  (E4a writes it). `eventlog_ops/gather.rs:122-129` finds the version as the
  settling record for an EEP kind.
- **At signing.** `quote.set` (as author) and `agreement.accept` (as
  counterparty) call `obligation.can-issue` for each `eep-issue` this node
  gives, before they sign. In `accept_at` the call goes between the
  reservations and the signature
  ([agreement_ops.rs:193-195](../../../../crates/roym_transaction/src/app/agreement_ops.rs#L193)).
  `obligation` answers a refusal as `invalid_params("<code>")`, so the code is
  the error message and `data` is empty (`-32602`, D-E3-3). `transaction`
  turns `SiblingError::Refused(e)` with code `-32602` into
  `Response::invalid_params(e.message)` (keeping `data` when there is one),
  and every other refusal or transport error into an internal error, as
  [hooks.rs:307](../../../../crates/roym_transaction/src/app/hooks.rs#L307)
  already does for `reservation.prepare`. The person then sees
  `no-active-offering` or `currency-not-offered` unchanged (P7; B4 checks the
  code the Hub sees).
- **After formation (the issue pass).** A new module
  `roym_transaction/src/app/eep_issue.rs`, run from `transaction.sync` beside
  `confirm_own_reservations` and from `transaction.drive`. It looks at each
  formed agreement (writer: decision `agreed`; counterparty: the countersigned
  half is filed) in which this node gives an `eep-issue` (it is the issuer), or
  receives one and is the quote author (it is the holder and the writer), and
  whose commitment has no ledger row:
  1. Read the commitment's state from the latest progress snapshot. A
     commitment that is final there never gets a new version. When it reads
     `issued`, the version exists and was handled, so create the ledger row
     `eep-sent:<agreement>:<commitment_id>` with the value `sent` and stop.
     For every other final state (`cancelled`, `ended-unconfirmed`) create the
     row with the value `ended` and stop. Either way, sign nothing (P18,
     P19). The state is this node's own view of the agreement; a cancel this
     node has not filed yet cannot stop the signing. Only a commitment that
     still reads `promised` reaches step 2.
  2. Get the version. Issuer: its own `eep` card in the conversation when there
     is one, else `obligation.issue`. Holder-writer: the issuer's `eep` card in
     the conversation, which the filing arm stores before it applies anything.
  3. When there is no version yet (the holder has no card, or `issue` answered
     `issue-clock-gap`), stop for this commitment and write no ledger row, so
     the next pass tries again.
  4. As the issuer only, send the version as an `eep` card with
     `send_card_and_file`
     ([app.rs:582-647](../../../../crates/roym_transaction/src/app.rs#L582)).
     A repeat send of the same record is a no-op in `conversation.send`.
  5. As the holder, call `obligation.receive` on the card. It is idempotent:
     when the version is already held it returns the stored verdict and signs
     nothing. When it refuses the card (a verify error, for example a
     compromised key), create the ledger row with the value `refused` and
     stop; the card stays in the conversation as evidence and is not read
     again (P18).
  6. As the writer, run `check_issued_version` against the commitment and, when
     it passes, apply `EepVersion(Issued)` with
     `progress_ops::transition_at`
     ([progress_ops.rs:152-216](../../../../crates/roym_transaction/src/app/progress_ops.rs#L152)).
  7. Create the ledger row `eep-sent:<agreement>:<commitment_id>` with the
     value `sent` last, so later passes skip the agreement. The row ends the
     step, as the change doc's write order says (change.md:874, P5). On the
     holder it marks the card handled; nothing is sent from there.
  A crash between steps 6 and 7 costs nothing: the next pass finds the
  commitment `issued` at step 1, writes the ledger row `sent` and stops, so
  nothing is sent, received or applied a second time (P19). A crash before
  step 6, including the gap between `receive` and the apply in the filing
  arm, is repaired by the next pass because the ledger row is missing and the
  commitment still reads `promised`; the card send is idempotent, `receive`
  returns the stored verdict, and applying `EepVersion(Issued)` twice is "no
  change" in the table (P5). The value of the one ledger row is `sent`,
  `ended` or `refused`; all three make later passes skip the commitment, and
  none of them is deleted. An agreement with no `eep-issue` this node gives or
  receives as the writer costs one ledger read.
- **Filing an `eep` card.** A new arm in `dispatch_later_card`
  ([sync.rs:413-451](../../../../crates/roym_transaction/src/app/sync.rs#L413))
  calls `sync/eep.rs::file_eep_card`: parse; find the agreement and the
  commitment the cause names; when this node is the holder, call
  `obligation.receive`; run `check_issued_version` against the commitment;
  store the card; if this node is the writer and both checks pass, apply
  `EepVersion(Issued)`. A version that fails the match is stored as evidence
  and moves nothing (OB-14). When the agreement it names is not formed on this
  node yet (a card that arrives before the countersigned half), the arm
  returns the deferred result that `sync` already has (`stats.deferred`,
  [sync.rs:140](../../../../crates/roym_transaction/src/app/sync.rs#L140)), so
  the card is filed on a later pass instead of being refused (P9). B5 tests
  the order "`eep` card, then half".
- **Backup.** `transaction`'s import verifies an `eep` card like the others
  ([backup.rs:749-765](../../../../crates/roym_transaction/src/app/backup.rs#L749)),
  and `rebuild_card_data` gets an arm. `backup.rs` is 785 lines: the arm goes
  in `backup/cards.rs` (new), and the match calls it.

### D-E3-13. OB-38 on the receiving node

The receiving node never looks up the issuer's offerings in E3. The quote card
shows "offering rule not checked" next to every `eep-issue` the other party
gives. This meets OB-38 ("not checked unless it found…"), and AG-24's
"receiving node" text. A lookup through the issuer's shop would need the
issuer's shop address in the deal, which no record carries. OB-38's Test cell
asks for a service test on the receiving node, but the only thing that node
computes is the card text, so E3 tests it in the Hub and T7 writes the new test
kind into the cell (P14).

### D-E3-14. The Hub (E3b)

- **Card.** `cards/templates/eep.ts`, a `case "eep"` in
  [render.ts:24-58](../../../../crates/roym_web/ui/src/cards/render.ts#L24),
  `registry.ts` and `card.rs` `CARD_TYPES` together (the test at
  [card.rs:152-192](../../../../crates/roym_core/src/card.rs#L152) compares
  them), a sample in `cards/samples.json`. It shows the sentence, face value and
  currency, expiry, version, cause ("issued in this deal"), and "not
  transferable" when `transferable` is false.
- **The sentence.** One message id, `eep-sentence-v1`, in `en.ftl` and
  `hi.ftl`. The English text is the overview's sentence word for word. A Rust
  test reads `en.ftl` and requires the line, as
  [transaction/tests.rs:384-405](../../../../crates/roym_core/src/transaction/tests.rs#L384)
  does for shared sentences, with the const `EEP_SENTENCE_V1_ID` in
  `roym_core::eep`. A record of another version shows "unknown EEP version"
  instead of a sentence.
- **Quote form.** Row kind `eep` (`deal-kind-eep`) in
  [rows.ts:229-258](../../../../crates/roym_web/ui/src/quote_form/rows.ts#L229)
  and the fallback reader at
  [form.ts:42-85](../../../../crates/roym_web/ui/src/quote_form/form.ts#L42),
  offered only when the offering's `accepts` has `{ kind: "eep" }` (read in
  [defaults.ts:74-131](../../../../crates/roym_web/ui/src/quote_form/defaults.ts#L74))
  or the want's `gives` has it. Fields: giver (the counterparty by default),
  face value (= declared value), life (a select: 1, 3, 6, 12, 24, 60 months;
  12 by default), "transferable" (checked by default). `buildDealTerms`
  ([quote_terms.ts:48](../../../../crates/roym_web/ui/src/screens/quote_terms.ts#L48))
  writes `resource_kind: "eep"`, `kind: "eep-issue"`, `eep: { face_value_minor,
  expires_in_secs, transferable }` and a description from the catalog
  ("EEP"). The quote card's commitment lines
  ([quote.ts:206-251](../../../../crates/roym_web/ui/src/cards/templates/quote.ts#L206))
  show the life, "not transferable", and, for the receiver, "offering rule not
  checked".
- **Words.** `issued`, `closed`, `reinstated` in `COMMITMENT_STATE_WORDS`
  ([agreement_progress.ts:57-66](../../../../crates/roym_web/ui/src/cards/templates/agreement_progress.ts#L57));
  the codes `no-active-offering`, `currency-not-offered`, `eep-terms-mismatch`
  where refusals are worded.
- **Wallet.** A new tab `wallet`: `TabStateMap` in
  [navigation.ts:23-39](../../../../crates/roym_web/ui/src/navigation.ts#L23),
  a lazy renderer in `tabRenderers`
  ([main.ts:167-185](../../../../crates/roym_web/ui/src/main.ts#L167), as `shop`
  at :178), and a button in the tab list (:202-215). `screens/wallet.ts` calls
  `eep.list` and shows two lists with the sentence, face value, expiry, state
  (`live`, `expired`, `closed`), "not transferable", "revocation not checked"
  when the status is not `good`, and, on a held EEP whose issuer row says
  `none`, the no-mailbox warning (change.md:729). No yield, no price history,
  no ranking.
- **Tests.** Vitest: the card template, the quote form row and its terms, the
  wallet with a stubbed `eep.list` (`stubRpc`), and the Hindi screens test
  blocks.

### D-E3-15. Demo story 80 (E3b)

`crates/substrate/tests/e2e/demo/80-roym-eeps.spec.ts`, modelled on
`50-roym-deal.spec.ts:20-230`, serial, reusing the env of story 20 (Q6 (a), no
mailbox):

1. Alice publishes an active offering priced in INR (she needs one to issue).
2. Bob publishes an offering that accepts EEPs and money.
3. Alice asks from Bob's offering; Bob's quote has a money line and an EEP line
   from Alice, both given by Alice.
4. Alice accepts.
5. Both conversations show the `eep` card with the sentence.
6. Both wallets show the EEP; Bob's shows the no-mailbox warning.
7. The story waits for the warning with a bounded poll of Bob's wallet (about
   3 minutes), as the other stories wait for a card. The warning needs one
   drive run to enqueue the acknowledgement (up to 60 s), one outbox attempt,
   and a second drive run to read the status (up to 60 s more), so a fixed
   sleep is too short and a tighter bound is flaky (P13, Q6 (a)).

`hub-helpers.ts`: `fillAsListedSection` (:156) gains an "accepts EEPs" option
and `addCommitment` (:566) the `eep` kind.

## 6. Step-by-step changes

Each step builds, and its tests pass, before the next starts. Run
`mise run build:roym` before any parity run.

### Part E3a (PR #426)

#### 6.0 Step S0 — Start

- The owner's answers are recorded in section 2.1 (2026-12-10). Carry them
  into task.md: with Q1 (a) section 3 replaces the E3 bullet with E3a and E3b
  (the criteria as in section 3.1), section 4's order line becomes
  `E2b ─▶ E3a ─▶ E3b ─▶ E4a`, status.md gets two rows, and the obligations
  doc's Tasks list gets two lines that name the same OB rows. With Q4 (a):
  task.md W6 says which record types E3 adds.
- Re-run the greps of D-E3-1 and check that the line numbers still hold.
- Build `mise run build:roym` and record the "before" sizes of section 7.4.

#### 6.1 Step S1 — No mailbox needed (OB-67)

- [compiler.rs:169-185](../../../../crates/app_orchestration/src/compiler.rs#L169):
  `check_mailbox_methods` drops the "has no mailbox" push (:176); it keeps the
  count and duplicate checks. Its doc comment says the list has no effect with
  no mailbox.
- [member_settings.rs:137-142](../../../../crates/app_orchestration/src/compiler/tests/member_settings.rs#L137):
  the test becomes `mailbox_methods_without_a_mailbox_compile`.
- Supervisor: a test in `crates/app_supervisor/src/service/tests/member_settings.rs`
  that `submit` accepts such a plan (it calls the same check at
  [submit.rs:340](../../../../crates/app_supervisor/src/service/verbs/submit.rs#L340)).
- `roymctl app deploy`
  ([deploy.rs:622-663](../../../../apps/roymctl/src/commands/app/deploy.rs#L622)):
  after `compile_plans` (:647), a new `settings::warn_mailbox_methods_without_mailbox`
  prints `warning: '<service>' has no mailbox; callers reach it only while it
  is online` for each public service with `mailbox_methods` and no mailbox, in
  the style of :659-663. It returns the lines so a test can read them. Tests in
  `apps/roymctl/src/commands/app/tests/settings.rs`: with and without a
  mailbox.
- Unchanged and checked by their existing tests: `roymctl svc deploy`'s
  "--mailbox-method needs --mailbox"
  ([svc/tests.rs:633-644](../../../../apps/roymctl/src/commands/svc/tests.rs#L633)),
  and the explicit `auto` errors
  ([mailbox_auto.rs:204](../../../../crates/sdk/src/deploy/tests/mailbox_auto.rs#L204)).

#### 6.2 Step S2 — `invocation.service-id` (Q2 (a))

As E2b did for `delivery` (its D-E2b-7, D-E2b-8): the WIT function in
`crates/wit_interfaces/wit/invocation/`, the sandbox host (it has the
endpoint's service id), the native shim's `AppInvocation`, the `AppInvocation`
trait ([app_host/src/lib.rs:155](../../../../crates/app_host/src/lib.rs#L155))
and `GuestHost`, `roym_core::admit::service_id`, `TestHost::set_service_id`,
the dual-build fixture and a case in `crates/app_host_native/tests/dual_build_parity/`
(this harness is 824 lines against its cap of 824: the new case goes in a new
file, and no line is added to `helpers.rs`). Run `wasm-tools component wit` on
the package first. Report component sizes (each Roym component grows by a few
bytes at most).

#### 6.3 Step S3 — The record types (`roym_core::eep`)

D-E3-4: the payloads, `Cause`, `eep_id`, the checks, `RECORD_TYPES`, and
`roym_core::method::obligation` with every input and output type of E3a's
methods. Unit tests A3. No service yet.

#### 6.4 Step S4 — The crate and its registration

- Point 2.2.2 first: move the native wiring out of the parity `helpers.rs`,
  with no behaviour change, and set `xtask/oversized-test-files.txt` to the new
  count. Run the parity suite.
- The crate skeleton (D-E3-3) with `ping`, `status`, `signing-status`,
  `install-signing-certificate`, `export` and `import` (S9 fills the sections),
  `drive` (empty), and the `not-built` handlers.
- Every place of D-E3-1 and the manifest of D-E3-2 (the `web` edge only).
- Checks: the guard test, `router.rs`, `runtime/roym/tests.rs`,
  `runtime/tests.rs`, the method contract, `cargo xtask check-roym-deps`, and
  the parity scenario "every service answers `status`".

#### 6.5 Step S5 — Store, issue, receive, can-issue

D-E3-5, D-E3-6, D-E3-8, D-E3-9 (`receive` and its `create`; the drive comes in
S7). The `catalog` method and its test. Point 2.2.3's `TestHost::create` fix.
Tests A5, A6.

#### 6.6 Step S6 — Wire table and limits

D-E3-3's `invoke`, D-E3-7, D-E3-9's `acknowledge`, D-E3-10, D-E3-11. Tests A8,
A11, A12.

#### 6.7 Step S7 — The drive

D-E3-9's drive. `TestHost::fail_enqueue(key)` (point 2.2.4). Test A7.

#### 6.8 Step S8 — Views and verification

`eep.get`, `eep.list` (issued and held, latest version per EEP, state `live`,
`expired` or `closed`, acknowledgement state, `issuer_mailbox` for held ones,
revocation status), and `eep.verify`. `eep.list` reads no anchor: it shows the
`revocation` status that `issue`, `receive` or `deliver` stored with the row,
so opening the wallet does no network lookup and has a fixed cost per EEP.
`eep.get` and `eep.verify` read the anchors now, through
`roym_core::revocations::load(host, &[issuer, holder], now)`
([revocations.rs:13](../../../../crates/roym_core/src/revocations.rs#L13)).
Test A9 (P15).

#### 6.9 Step S9 — Backup and parity

D-E3-16 below in short: `obligation.export` reads `now` first and writes it as
`export_started_at_secs` in a section `meta` (one record), then the sections
`eeps`, `held`, `settings` (without `salt`); `counters` are not exported.
`obligation.import` checks the signed bundle and the schema version, writes the
rows in chunks of 100, and creates `restore:<n>` with `backup_at_secs =
export_started_at_secs` and `restored_at_secs = now`
(change.md:809). Pattern:
[roym_scheduling/src/app/backup.rs:35-95](../../../../crates/roym_scheduling/src/app/backup.rs#L35).
Tests A10, A12, A13.

#### 6.10 Step S10 — Docs (E3a)

The change doc edits (section 9), section 2.3's E3a rows, OB-48's number, and
status.md.

#### 6.11 Step S11 — Verify (E3a)

`mise run verify` in the background, no `--skip`; record the summary.

### Part E3b (its own PR)

#### 6.12 Step T0 — Start

Branch from `main` after E3a merges. Re-check the line links of D-E3-12 to
D-E3-14 (E3a does not touch those files, so they should hold). Record the Hub
"before" sizes (section 7.4).

#### 6.13 Step T1 — The deal model

D-E3-12's kinds, field, validator and presentation check; the tables and
events; `is_final`; the progress event; the event log arms. Tests B1, B2.

#### 6.14 Step T2 — The card type

`CARD_TYPES` and `registry.ts` together. Test B3.

#### 6.15 Step T3 — `transaction`

`transaction.depends_on` gains `obligation` (manifest, `ROYM_BINDINGS`, the
guard test). `can-issue` at signing, the issue pass, the filing arm, the
backup arms. Tests B4, B5, B6, B9.

#### 6.16 Step T4 — The Hub

D-E3-14. Measure the Hub sizes (section 7.4). Tests B8.

#### 6.17 Step T5 — Two-node test and parity

`crates/substrate/tests/roym_eep_issue_e2e.rs` (B10) and the parity scenarios
(B9).

#### 6.18 Step T6 — Demo story 80

D-E3-15. Run `mise run demo`.

#### 6.19 Step T7 — Docs (E3b)

Section 9's E3b items; the change docs' Test cells; section 2.3's E3b rows;
status.md and task.md.

#### 6.20 Step T8 — Verify (E3b)

`mise run verify` in the background, no `--skip`; record the summary.

### D-E3-16. Backup, in full

- Sections: `meta` (`{ export_started_at_secs }`), `eeps`, `held`,
  `settings`. Each with `schema_version = 1`.
- `export_started_at_secs` is taken before the first section is read, so a
  version signed during the export is either in the bundle or after that time
  (change.md:809).
- Import refuses a bundle with no `meta` section (`backup-meta-missing`).
- `restore:<n>`: `n` is one more than the highest existing `restore:` row,
  created with `create`; on a race, retry with the next `n`.
- A repeated import of the same backup makes no second row: when the latest
  `restore:` row has the same `backup_at_secs`, the import writes no row. The
  notice says repeated imports are safe, and E4b's catch-up uses the latest
  restore, so a re-import days later must not widen its window (P10; A10).
- E3 never reads the `restore:` rows. E4b's catch-up does.

## 7. Tests and checks

### 7.1 Tests

| Id | What | File | Rows |
| --- | --- | --- | --- |
| A1 | Compiler accepts methods with no mailbox; supervisor accepts; `roymctl app deploy` warns once per such public service and not with a mailbox; `svc deploy` and explicit `auto` still refuse | `compiler/tests/member_settings.rs`, `app_supervisor/src/service/tests/member_settings.rs`, `roymctl/src/commands/app/tests/settings.rs` | OB-67 |
| A2 | `service-id` answers the service's own id in both builds and in `TestHost` | `sandbox_wasm/.../tests_services.rs`, `app_host_native/tests/dual_build_parity/service_id.rs`, `roym_core/src/testing/tests.rs` | Q2 |
| A3 | Payload: every field rule, unknown field, `transferred` and unknown cause (`cause-not-supported`), derived id stable and different per origin, `check_issued_version` (each field, the Q5 window at both edges), `check_chain_step` (including `transferable` changed), ack checks, a version signed inside an expired certificate verifies | `roym_core/src/eep/tests.rs` | OB-7, OB-8, OB-10, OB-71 |
| A5 | `issue` and `receive`: issue signs once; a repeat returns the stored version; two racing writes store one and the other is not returned; a found card that matches is stored unsigned; one that does not is refused; a first stamp outside the Q5 window signs once more and lands on `expires_in_secs` (a signer clock 240 s ahead); one that misses twice answers `issue-clock-gap`. Receive stores and acknowledges a version with status `good` and one with `unknown`, refuses a retired or compromised one with no row, and the racing loser returns the stored verdict with its acknowledgement dropped | `roym_obligation/src/app/issue/tests.rs`, `receive/tests.rs` | OB-8, OB-9, OB-14, OB-22 |
| A6 | `can-issue`: no offering; an offering in another currency; an offering with no price; ok. `intent.offered-currencies` in `catalog` | `issue/tests.rs`, `roym_catalog/src/app/intent_ops/tests.rs` | OB-12, OB-13 |
| A7 | Drive: enqueues each `out:` once, with deposit-first and retry-until; at most 30 an hour to one target; no `sent:` on an enqueue error; copies new proofs once; writes `mailbox_of:` for `mailbox` and `no-mailbox`, not for `unknown`, and keeps it through `none` then `unknown`; keeps it when the status row is gone; a `None` after a non-final state deletes `sent:` and re-enqueues the same key once, while a `None` after a final state becomes `status-lost` and keeps the proofs; polls the oldest read first; deletes old counter rows, at most 500 | `drive/tests.rs` | OB-51, OB-64, OB-69 |
| A8 | Wire: the five methods admit only verified callers; others `-32013`; anonymous `-32013`; `not-built` for three; `acknowledge` stores once, junk for unknown EEP and non-holder; an honest acknowledgement after 100 junk calls is stored; `deliver` stores an extension of a held chain and drops everything else; the 60-per-slot limit with two callers in one slot; 10,000 callers then a new one accepted; junk limit 100 | `wire/tests.rs`, `limits/tests.rs` | OB-31, OB-43, OB-57, OB-60, OB-65 |
| A9 | Views: state `expired` after the time; revocation `unknown` when an anchor cannot be read (`TestHost::set_anchor`), `good` when read | `views/tests.rs` | OB-4, OB-11 |
| A10 | Export then import: rows back; `restore:<1>` with the export's start time; a second import of the same bundle makes no new `restore:` row and one of a newer bundle does; `issue` after the import with a found card signs nothing | `backup/tests.rs` | OB-22 (obligation side) |
| A11 | Sizes: one version with certificate, one acknowledge call, the 16-record call, all under 48 KiB; a 48 KiB + 1 request refused | `wire/tests.rs` | OB-48 |
| A12 | Parity: issue, receive, acknowledge, export/import and the wire refusal give the same answers in both builds | `roym_web/tests/dual_build_parity/obligation.rs` | OB-31 |
| A13 | Method contract and shapes for `obligation` and the new `catalog` method; the route table sends `obligation.issue`, `.receive`, `.can-issue` and `.drive` nowhere, and the five person methods plus `eep.*` somewhere | `method_contract/contract.rs`, `shapes_obligation.rs`, `roym_core/src/router/tests.rs` | — |
| B1 | Validator: `eep-issue` value equals declared, range, life range, every forbidden field, `null` still required for old kinds, `eep-return` refused, `transferable` required; presentation check | `roym_core/src/deal/tests/eep.rs` | OB-37, OB-71, AG-2, AG-4 |
| B2 | `eep_issue_table_covers_every_state_and_event`, `eep_return_table_covers_every_state_and_event`; old tables refuse `EepVersion`; progress applies `EepVersion` and closes when all final | `deal/transition/tests.rs`, `progress/tests.rs` | OB-16, AG-6 |
| B3 | Card table has `eep` and matches `registry.ts` | `card.rs` tests | OB-36 |
| B4 | `quote.set` and `agreement.accept` refuse with `no-active-offering` and `currency-not-offered` and sign nothing; pass with an offering | `roym_transaction/src/app/tests/eep_issue.rs` | OB-12, OB-13 |
| B5 | Issue pass: issuer writer and issuer counterparty; the holder-writer (whose card is filed and not dispatched again) is repaired by the pass; repeat passes send one card; the writer moves to `issued` only on a matching version; a mismatching card is kept and moves nothing; a commitment that ends (`cancelled`, `ended-unconfirmed`) before a version exists writes the `ended` row, signs nothing and is not selected again; a card `receive` refuses writes the `refused` row and is not read again; a crash on either writer between the apply and the ledger row is repaired by the next pass, which finds `issued` and writes `sent` without a second send or `receive`, and one between `receive` and the apply by the next pass too (`TestHost::crash_on_write`); a pass that finds no version yet writes no ledger row; an `eep` card that arrives before the countersigned half is deferred, then filed | `eep_issue.rs` | OB-14 |
| B6 | After a restore of `transaction` and `obligation` from an old backup, the pass finds the own card and `obligation` signs nothing new | `eep_issue.rs` | OB-22 |
| B8 | Hub: card renders sentence, value, expiry, "not transferable"; quote form row and terms; receiver sees "offering rule not checked"; wallet lists, states, warning, revocation label; Hindi blocks | `cards/templates/templates.test.ts`, `quote_form/quote_form.test.ts`, `screens/wallet.test.ts`, `i18n/hindi-screens.test.ts` | OB-7, OB-36, OB-38, OB-69, OB-71 |
| B9 | Parity: a deal with an `eep-issue` forms and issues in both builds | `dual_build_parity/eep_issue.rs` | OB-14 |
| B10 | Two nodes: Alice (counterparty) issues to Bob (writer); Bob's commitment `issued`; Alice's `ackin:` row exists; and once with the issuer as writer | `crates/substrate/tests/roym_eep_issue_e2e.rs` | OB-14, OB-15 |
| B11 | Demo story 80 | `demo/80-roym-eeps.spec.ts` | — |

### 7.2 Checks

- `grep -rn "Service; 7\]\|Service; 6\]" crates` prints nothing after S4.
- The unguarded places of D-E3-1: `grep -rn "\"directory\"" ` over each named
  file shows `obligation` beside it.
- No count text still says six: `grep -rn "six service\|six services\|The six"`
  over the files of D-E3-1's last bullet prints nothing after S4, and the
  comment at `roym_core/src/router.rs:290` says seven.
- `grep -n "lists mailbox_methods but has no mailbox" -r crates apps` prints
  nothing after S1.
- `cargo xtask check-roym-deps`, `check-file-lengths`, `check-duplication`,
  `check-change-docs`, `check-module-layout` pass.
- No comment names a slice, milestone or finding:
  `git diff main -- '*.rs' '*.ts' | grep -nE '^\+.*(E3[ab]?|M08E|OB-[0-9]|slice)'`
  prints nothing.
- `wasm-tools component wit` on the `invocation` package before S2's Rust.

### 7.3 How E3 avoids the kinds of findings in earlier reviews

- **A caller of a changed signature or list missed** (E1 P6, E2a P3). D-E3-1
  lists every place with its guard; S4 greps the unguarded ones.
- **A ratchet file at its cap** (new here). Point 2.2.2 moves code out of the
  parity `helpers.rs` before adding to it; S2 adds no line to the host parity
  `helpers.rs`.
- **Units** (E2a P2). Every time is seconds; `retry_until_secs` and the
  buckets are seconds; the Q5 window is seconds.
- **A rule with no test** (E2a P10). Each row of section 3.1 names a test.
- **A weak default** (E1 P3). `queued-status` `None` never means "keep
  waiting": after `sent:` it is the final `status-lost` state (P4), and every
  other default in E3's drive is an explicit value.
- **A design change not written down** (E1 R11). Section 2.3 lists every
  difference; S10 and T7 write them.
- **A handed-over job not recorded** (E2a P7). S0 updates task.md, the Tasks
  list and status.md together for Q1 and Q4.
- **Front matter left for later** (E2a P4). S10 replaces nothing in `demo:`
  (E3a adds no story) but adds its `none:` line; T7 adds story 80.
- **A delivered call with no status** (E2b P3). The drive polls an `ack:` row
  once more after `delivered`, so a late final receipt is copied.
- **A test host that hides a bug** (E2b R2, R8). Points 2.2.3 and 2.2.4 fix two
  `TestHost` gaps before tests rely on them.
- **A cap on only one write path** (E2b P12). The slot limit is applied once,
  in `invoke`, for every wire method.
- **A harness clock that differs from the guest's clock** (P1). Every rule
  that compares a guest-written time with a host-written one is tested with a
  signer clock that is 240 s ahead, which is what the parity harness does.
- **A prefix route row that opens a local method** (P2). The route table is
  checked from both sides: the person methods route, and the four local ones
  do not.
- **A wire error that reads as delivered** (P3). Every rule that expects the
  sender to retry after a refusal is re-read against `handle_invoke`'s
  `Ok(String)`, and a test proves an honest call is not refused by the junk
  counter.
- **A plan step whose ledger row is written before its effect** (P5). The
  ledger row ends the step, and a crash test runs on both writers. The pass
  also names the party on each side: the issuer (which gives the
  `eep-issue`) and the holder when it is the writer, because a filed card is
  not dispatched again. It reads the commitment's state first, so a pass can
  never sign for a commitment that already ended (P18).

### 7.4 Size

**Files near a limit.**

| File | Lines now | Plan |
| --- | --- | --- |
| `crates/roym_web/tests/dual_build_parity/helpers.rs` | 1,177 (cap 1,177) | move the native wiring out first (point 2.2.2) |
| `crates/app_host_native/tests/dual_build_parity/helpers.rs` | 824 (cap 824) | no line added; new case in a new file |
| `crates/roym_transaction/src/app/backup.rs` | 785 | arms in a new `backup/cards.rs` |
| `crates/roym_transaction/src/app/sync/settle_receipts.rs` | 772 | not touched |
| `crates/roym_transaction/src/app/decide.rs` | 736 | not touched (D-E3-12) |
| `crates/roym_transaction/src/app.rs` | 722 | one `mod` line |
| `crates/substrate/src/runtime/roym.rs` | 667 | about 45 lines (`init_roym_obligation`) |
| `crates/roym_transaction/src/app/sync.rs` | 658 | about 5 lines (the arm, the pass call) |
| `crates/roym_core/src/deal.rs` | 501 | about 40 lines; the EEP terms live in `eep.rs` |
| `crates/roym_core/src/deal/transition.rs` | 232 | about 100 lines; over 400 → `transition/eep.rs` |

**Duplication.** `init_roym_obligation` repeats `init_roym_scheduling`'s
shape. If `check-duplication` fails, extract the shared body into one
`init_roym_service(name, factory_options)` helper in `runtime/roym.rs` rather
than raising the ratchet.

**Components** (task.md section 1). S0 and T0 record the "before" column, S9
and T5 the "after" column, from one build folder:

| Component | Rule |
| --- | --- |
| `obligation` | new: E3a reports its size; from E3b on, 15% (it has record code) |
| `transaction` | E3b adds record code (EEP terms, tables): at most +15% |
| `web`, `profile`, `conversation`, `catalog`, `scheduling`, `directory` | at most +40 KB; `catalog` gains one method |

Every Roym guest links `roym_core`; the `eep` module is linked only where it is
used, so the other components should grow by under 1 KB. Over a limit: stop and
tell the owner.

**Hub** (E3b, task.md section 1): the main script (`gzip -9`, 86,180 bytes
today) grows by at most 5 KB; the wallet is a lazy chunk; the Hindi catalog
(22,211 bytes today) grows by at most 1 KB. Measured as in M08B
(`for f in dist/assets/*.js; do gzip -9c "$f" | wc -c; done`). The Hindi
limit is the tightest: about 30 new strings, among them the sentence. If it is
over 1 KB, T4 stops and tells the owner before cutting any text.

## 8. Deferred backlog

New rows in [deferred-backlog.md](../../deferred-backlog.md):

- `EepPosition.eep_id` in the statement is `u32`; EEP ids are strings. E4c
  fixes it when it fills the section. Source:
  [statement.rs:87](../../../../crates/roym_core/src/statement.rs#L87).
- No guest can verify or read a service record. E4b needs a verify for the
  deposit proof's step 1; the no-mailbox warning before an `eep-issue` needs a
  read. Target: E4b (verify), TBD (read). Source: point 2.2.1.
- The receiving node never checks the issuer's offering rule (OB-38 always
  "not checked"). Target: TBD. Source: D-E3-13.
- `out:`/`sent:` pairs are not deleted until E4c (OB-66). Target: E4c. Source:
  D-E3-5.
- How a holder learns the issuer's new obligation address after the issuer
  restores on a new device. Every version signed before the restore names the
  old address, so acknowledgements, demands and catch-up reach nothing until
  the issuer signs a new version of that EEP. Options: the issuer re-sends the
  latest version of each live EEP after a restore, or the address becomes
  stable per person. Target: E4b (with catch-up) or TBD. Source: section 2.2,
  point 13.
- A refused wire call reads as `delivered` to the sender:
  `dual_build::handle_invoke` puts the JSON-RPC error inside `Ok(String)`, so
  the outbox does not retry it. E3a paces its own sends and reads first
  (D-E3-7, D-E3-9); the general fix (a status the sender can read as a
  refusal) matters for demands. Target: E4b. Source: section 2.3 (P3).

No `TODO` or `FIXME` marker is added.

## 9. Living docs and the change docs at close-out

**E3a:**

- `docs/system-architecture.md`: eight services (:1156, :1197, :3116); a short
  `obligation` entry beside the other services (its wire table, the drive, its
  public deploy with an optional mailbox); the per-service admission paragraph
  (:559) names `obligation`'s five verified-only methods; the deploy section
  says `mailbox_methods` with no mailbox is accepted with a warning.
- `docs/developer-guide.md`: eight services (:1650, :1685); the `roymctl app
  deploy` warning.
- `docs/demo/demo.md`: eight services (:142, :1148, :1170).
- `AGENTS.md` (:264): eight services, `obligation`'s place, that it holds
  `CallTarget::Service` beside `directory`, and its wire table.
- `docs/roym-integrated-experience-spec.md` (:98, :155) and
  `docs/planning/traceability-matrix.md` (:58, :93, :95): the service count.
- The obligations doc: section 2.3's E3a rows, OB-48's measured number at
  change.md:1055, the Test cells of the E3a rows, the `living-docs-touched`
  list, and a `demo:` line `- none: E3a adds no screen; story 80 comes with
  E3b`.
- The service mailbox doc: the pointer row for `D-C6-5`.

**E3b:**

- `docs/roym-integrated-experience-spec.md`: the wallet, the `eep` card, the
  EEP line of the quote form.
- `docs/system-requirements-spec.md`: EEP issue under `[APP-ESC]`.
- `docs/system-architecture.md`: the card table has eleven types; the EEP
  commitment kinds.
- `docs/TERMINOLOGY.md`: no change; E5 adds the terms.
- The obligations doc: section 2.3's E3b rows; Test cells; `demo:` gains
  `crates/substrate/tests/e2e/demo/80-roym-eeps.spec.ts`. The agreements doc:
  the Test cells of AG-24 and AG-25. The value-exchange doc: the Test cells of
  VX-13, VX-14, VX-21, VX-50.
- `docs/developer-guide.md`: no change; its demo section (:141-170) names
  no single story.

The obligations doc stays `draft` until E5.

## 10. Exit criteria

For each part:

1. The owner's answers are recorded in section 2.1, and the code follows them.
2. Every row of section 4 for the part is built, and nothing else changes
   behaviour.
3. Its tests of section 7.1 exist and pass; the checks of section 7.2 hold.
4. The size tables of section 7.4 are filled in status.md, within the limits.
5. The living docs and change doc edits of section 9 for the part are in the
   PR.
6. status.md and task.md are updated.
7. `mise run verify` passes with no `--skip`, and status.md records its
   summary.

## 11. What E3 does not do

- No demand, decline, split, holdings request, catch-up or fork (E4b). Their
  wire methods answer `not-built`.
- No claim, `eep-return` on the deal path, close, reinstatement, set-off or
  partial redemption (E4a). The `eep-return` kind and table exist and are
  refused by the validator.
- No per-issuer limit, outstanding total, EEP event log or statement section
  (E4c). No cleanup of `out:`/`sent:` pairs (E4c).
- No transfer of any kind (M08H).
- No third-party check of a deposit proof, and no guest verify of a service
  record (E4b; point 2.2.1).
- No lookup of the issuer's offerings by the receiving node (D-E3-13).
- No mailbox in the demo (Q6).
- No change to plain `enqueue`, the mailbox, or any existing commitment kind.
