# M08E slice E3 — review

*Reader: the developer who fixes the E3 plan and carries out E3, and the project owner. This file holds the review findings for slice E3 (The obligation service and issue). Plan review findings are P1, P2, …. Code review findings are R1, R2, …. Ids are never renumbered. Every item has a status: `Open`, `Fixed (<sha>)`, `Rejected: <reason>` or `Deferred: <backlog link>`.*

## Plan review round 1 — Claude Opus 5.5 (Claude Code), 2026-12-10

Plan reviewed: [slice-e3-implementation-plan.md](slice-e3-implementation-plan.md) (written by Claude Opus 5.5), on `feat/m08e-e3-obligation-issue` at `685f4759` (`main` at `e1dd5fc5` plus the plan commit). Main checkout, not a worktree. This is round 1, so there are no earlier items to re-check.

**Note on the reviewer.** The prompt named the reviewer "Claude Sonnet 5.5". This round was run by Claude Opus 5.5, the same model as the plan author. The session strategy asks for a different tool. The owner may want a second round by another tool.

**Change docs.** The prompt lists the four docs that [task.md](task.md) names for E3 (roym-obligations, roym-value-exchange, roym-agreements, service-mailbox). None is missing. The plan puts each criterion in the right doc: OB rows and every design difference in the obligations doc, VX-13/14/21/50 and AG-24/25 as Test-cell updates only, and `D-C6-5` as a pointer row in the mailbox doc.

**Summary:** 1 blocker, 5 major, 9 minor (P1 to P15). All closed in the plan
by `73137a46` on 2026-12-10; each item names its fix.

### What was checked and found correct

- **Links.** Every relative file link of the plan exists, and every `#L` line number is inside its file (script). Spot checks of the content match: `compiler.rs:169-185`, `deal.rs:359-365`, `check.rs:43-54`, `transition.rs:15-24`, `progress.rs:268-271`, `agreement_ops.rs:191-196`, `app.rs:582`, `progress_ops.rs:152`, `decide.rs:447`, `confirm.rs:52`, `sync.rs:160`, `statement.rs:87`, `presentation/validate.rs:198-205`, `rpc.ts:41-47`, `revocations.rs:13`, `backup.rs:749`, `runtime/tests.rs:111-114` (count 8), `roym-hub.spec.ts:357-363` (count 6), `20-roym-setup.sh:17-18`.
- **Sizes.** `wc -l` matches section 7.4 (785, 772, 736, 667, 658, 501). Both parity `helpers.rs` files are exactly at their ratchet caps (1,177 and 824), so point 2.2.2 and the "new file" rule of S2 are needed.
- **Q2 facts.** No WIT function gives a guest its own service id; `roymctl roym address` says so in a comment (`address.rs`). Both hosts know it (`component_id` in the sandbox, `factory.service_id()` natively). The physical service id is what other nodes call with `CallTarget::Service`.
- **Q3 facts.** `hmac` 0.12 is a workspace dependency and is not on the `check_roym_deps` allowlist; `sha2` is.
- **Q5 facts.** `RecordDraft` has no time field; the host stamps its own clock (`record_signer.rs:173-179`); `roym_core::clock` says the guest clock is not the signing clock.
- **OB-67.** Only `check_mailbox_methods` refuses methods without a mailbox. The sdk mapper builds `MailboxCredentials` only when there is a mailbox key, so dropping the refusal has no other effect.
- **Admission.** `admit::admit` with `WireRule::VerifiedOnly` exists; a mailbox delivery arrives as `Verified(<sender master>)` (`D-C6-6`), so the slot is per sender.
- **Revocations.** `revocations::load` leaves a master out on a failed read, so `unknown` is reachable (OB-4).
- **Error form.** `Response::invalid_params("<code>")` with optional `with_data` is the existing form.
- **Wake.** `register_roym_wakes` reads the manifest; D-E3-2's wake block has the same shape as `transaction`'s.
- **"How this is shown to an end user"** is present, plain, and says E3a shows nothing new.

### Owner questions: reviewer view

- **Q1: (a).** Agreed. The cut is clean and E3b's Hindi strings need a PR of their own.
- **Q2: (a).** Agreed: the address is a fact of the node. But see P6: a restore gives the installation new addresses, so whichever option is chosen, old EEPs point at a dead address. That does not change the choice.
- **Q3: (a).** Agreed.
- **Q4: (a).** Agreed.
- **Q5: (a) only with the fix of P1.** As written, (a) fails in the parity harness, which signs 240 s ahead of the wall clock.
- **Q6: (a).** Agreed, with P13 (the story must wait for the warning).

### Findings

- [x] **P1 — blocker.** *Where:* Q5 (a), D-E3-8 steps 5-6, tests A12 and B9.
  *Problem:* The roym_web parity harness pins the host signing clock at `wall_now + 240` (`dual_build_parity/helpers.rs:776`, `:935`). The guest writes `expires_at_secs` from its own wall clock. So `expires_at - issued_at = L - 240 + (seconds since the harness was built)`, outside the 60-second window of Q5 (a).
  *Failure case:* Every `obligation.issue` in a parity scenario answers `issue-clock-gap`; A12 and B9 can never pass. After a scenario runs more than 240 s, the difference is above `L` and fails the upper bound too.
  *Fix:* Do not take the life from the guest clock when it misses. Sign once; if the version is outside the window, sign again with `expires_at_secs = first.issued_at_secs + L` (payload and envelope expiry). The second stamp is at or after the first, so the difference is `L` minus the time between the two signatures (0 with a fixed clock). Only then answer `issue-clock-gap`. Keep the verify rule of Q5 (a). Add an A5 case with a signer clock 240 s ahead.
  *Status:* Fixed (73137a46). Option (a) and D-E3-8 sign once more when the first
  stamp is outside the window, with `expires_at_secs = first.issued_at_secs + L`
  in the payload and the envelope expiry; A5 has the 240-second-ahead case. The
  rule the holder enforces is unchanged.

- [x] **P2 — major.** *Where:* D-E3-1, the `ROUTES` row `("obligation.", OBLIGATION, MethodAuth::Owner)`.
  *Problem:* `route` matches the first prefix. The row makes every `obligation.*` method reachable from the Hub, including `obligation.issue`, `.receive`, `.can-issue` and `.drive`, whose only caller is `transaction` or the wake (change.md Methods table). `issue` signs a binding EEP as the person with no person action. The existing rule keeps such hooks unrouted (`reservation.*`, router.rs comment above `availability.`).
  *Failure case:* Any script with the owner session calls `obligation.issue` with any agreement id, holder and face value and gets a signed version 1.
  *Fix:* Route exact names only: `obligation.ping`, `.signing-status`, `.install-signing-certificate`, `.export`, `.import`, plus the `eep.` prefix. Add a router test that `obligation.issue`, `.receive`, `.can-issue`, `.drive` are not routable.
  *Status:* Fixed (73137a46). D-E3-1 routes the five exact person names plus
  `eep.`, with no `obligation.` prefix row (and says why), and A13 adds the
  router test both ways: the person methods route, the four local ones do not.

- [x] **P3 — major.** *Where:* D-E3-7 (junk counter), D-E3-9 (`acknowledge`, the drive), OB-15, OB-57.
  *Problem:* A Roym `invoke` returns a JSON-RPC error inside `Ok(string)` (`dual_build::handle_invoke`), so the sender's outbox records the call as `delivered`. A refused acknowledgement is never retried by anyone, though change.md says "the sender retries later". Worse, D-E3-7 says that past 100 junk calls, `acknowledge` and `deliver` answer a rate-limit error "without reading the EEP", so they refuse honest calls too.
  *Failure case:* A stranger sends 100 junk calls an hour; every honest acknowledgement in that hour is refused, the holder's drive sees `delivered`, and the issuer never stores it (OB-15 fails silently). A holder with more than 60 acknowledgements an hour to one issuer loses the rest the same way.
  *Fix:* (1) Look up the named `ver:` row first (one read); count and refuse only calls that are junk; a known EEP is never refused by the junk limit. (2) The holder's drive paces its own enqueues to one issuer address under the slot limit (for example at most 30 an hour). (3) Write in section 2.3 that a refused wire call reads as `delivered` to the sender, and add a backlog row (E4b, where demands make it matter). (4) A8: an honest acknowledgement after 100 junk calls is stored.
  *Status:* Fixed (73137a46). D-E3-7 looks the named row up first and counts
  only a junk call; the drive paces its sends to 30 an hour per target address
  (D-E3-7's send pacing, D-E3-9); section 2.3 and section 8 record the
  delivered-reads-as-ok fact with an E4b row; A8 has the honest acknowledgement
  after 100 junk calls.

- [x] **P4 — major.** *Where:* D-E3-9, drive step 2 ("`None` (no row in the router yet) changes nothing").
  *Problem:* `enqueue-tracked` creates the status row at once, so `None` after `sent:` never means "not yet". The WIT says it means "no such call, or its row was removed 14 days after the call ended" (`proxy.wit:285-288`). It also follows a restore of the substrate alone. The plan then polls that `ack:` row on every run forever, and the 50-per-run bound lets such rows starve newer ones.
  *Failure case:* A node off for 15 days after an acknowledgement was delivered but before the drive read it: the row stays non-final forever; with 50 such rows no new acknowledgement is ever polled, so no proof is copied (OB-51) and `mailbox_of:` is never written (OB-69).
  *Fix:* Treat `None` after `sent:` as final state `status-lost` (keep the copied proofs), and test it. Poll in order of the oldest last read, not row id.
  *Status:* Fixed (73137a46). D-E3-9 treats `None` after `sent:` as the final
  `status-lost` and keeps the copied proofs, and polls by the oldest
  `last_read_at_secs`; D-E3-5 adds that field to the `ack:` row; A7 covers
  both.

- [x] **P5 — major.** *Where:* D-E3-12, the issue pass steps 4-5, and the filing arm.
  *Problem:* The ledger row `eep-sent:` is written (step 4) before the writer applies `EepVersion(Issued)` (step 5), and later passes skip any agreement with that row. On the holder-writer, the filing arm applies the event while filing the card; a filed card is not dispatched again. This breaks "the row that ends a step is written last" (change.md:871).
  *Failure case:* A crash between step 4 and 5 (or after `receive` and before the apply on the holder-writer) leaves the commitment `promised`; at the track end it ticks to `ended-unconfirmed` although a valid EEP exists.
  *Fix:* Apply the event before the ledger row; and let the pass, for each formed agreement whose `eep-issue` is still `promised` on the writer, apply it from the stored own version or the filed card. Add a crash test (`TestHost::crash_on_write`) for both writers to B5.
  *Status:* Fixed (73137a46). D-E3-12 applies `EepVersion(Issued)` before the
  `eep-sent:` ledger row, which is written last, and the pass repairs a
  commitment that still reads `promised` from the stored version or the filed
  card; B5 adds the crash cases on both writers.
  *Round 2:* Open again, partly fixed. The issuer side is right. The holder
  side is not: see round 2. Closed in round 2's fix, `20710755`.

- [x] **P6 — major.** *Where:* Q2, section 2.2, section 8.
  *Problem:* A Roym restore gives the installation new service addresses (`RESTORE_DATA_SUCCESS_NOTICE`, `apps/roymctl/src/commands/roym/backup.rs`). Every version signed before the restore names the old `issuer_address`. The design's catch-up (change.md:811) assumes holders can still reach the issuer after a restore. The plan does not say this.
  *Failure case:* After the issuer restores on a new device, holders' acknowledgements, demands (E4b) and the catch-up through `versions` go to a dead address until the issuer signs a new version for that EEP, which it may never do.
  *Fix:* Add the fact to section 2.2 as input to E4b and to the owner, and a backlog row (target E4b or TBD): how a holder learns the issuer's new address (for example the issuer re-sends the latest version of each live EEP after a restore, or the address is stable per person). E3 code needs no change.
  *Status:* Fixed (73137a46). Section 2.2 point 13 records that a restore gives
  the installation new addresses and what that does to old versions, and
  section 8 has the backlog row (target E4b with catch-up, or TBD). No code
  change.

- [x] **P7 — minor.** *Where:* D-E3-3 vs D-E3-12 ("At signing").
  *Problem:* D-E3-3 puts the code in the error message (`invalid_params("<code>")`); D-E3-12 says `transaction` copies `data.code`, which is never set.
  *Fix:* `transaction` maps a `SiblingError::Refused` with code `-32602` to `invalid_params(<its message>)` when the message is one of the two codes; anything else is an internal error. B4 checks the code the Hub sees.
  *Status:* Fixed (73137a46). D-E3-12 maps `SiblingError::Refused` with code
  `-32602` to `invalid_params` of its message (keeping `data`), and every other
  refusal or transport error to an internal error, as `hooks.rs:307` does; B4
  checks the code the Hub sees.

- [x] **P8 — minor.** *Where:* D-E3-9 `receive`.
  *Problem:* The verdict values and what each does are not fixed. Not said: whether a version whose signing key is revoked (`compromised`, effective before signing) is stored and acknowledged, which verdicts let the filing arm move the commitment, and what the loser of two racing `receive` calls returns.
  *Fix:* Store and acknowledge only for `good` and `unknown`; any other verdict is an error with no row; the `create` loser reads and returns the stored row (its ack signature is dropped unsent). A5/A9 cases.
  *Status:* Fixed (73137a46). D-E3-9 names the two accepted verdicts exactly
  (`good` and `unknown`) and makes every other outcome an error with no row,
  including a compromised key with no countersign (OB-28); the racing `create`
  loser reads the stored row and drops its signed acknowledgement unsent. A5
  now covers `receive`'s accepted and refused verdicts and the racing loser,
  and A9 covers the `unknown` status.

- [x] **P9 — minor.** *Where:* D-E3-12, the filing arm.
  *Problem:* When the issuer is the writer, its `eep` card can be filed on the holder before the countersigned half is. The arm says "find the agreement", with no case for an agreement not yet formed. `sync` already has a deferral path (`stats.deferred`).
  *Fix:* Defer the card while its agreement is not formed on this node; test the order "eep card, then half".
  *Status:* Fixed (73137a46). D-E3-12's filing arm returns the deferred result
  that `sync` already has while the agreement is not formed, and B5 tests the
  order "`eep` card, then half".

- [x] **P10 — minor.** *Where:* D-E3-16, `restore:<n>`.
  *Problem:* The restore notice says repeated imports are safe, and each import makes a new `restore:` row with a later `restored_at_secs`. E4b's catch-up rule 3 uses the latest restore, so a re-import days later widens the catch-up window.
  *Fix:* Do not create a new row when the latest `restore:` row has the same `backup_at_secs`; A10 case.
  *Status:* Fixed (73137a46). D-E3-16 writes no new `restore:` row when the
  latest row has the same `backup_at_secs`; A10 covers both the repeat and a
  newer bundle.

- [x] **P11 — minor.** *Where:* D-E3-1.
  *Problem:* Two count texts are missing: the Playwright test title "shows the six service bundles" (`roym-hub.spec.ts:357`) and the comment "The six services" in `router.rs` (`every_certificate_mounted_service_routes_under_its_own_name`).
  *Fix:* Add both to the U list and the S4 grep.
  *Status:* Fixed (73137a46). D-E3-1 names the Playwright title at
  `roym-hub.spec.ts:357` and the comment "The six services" at
  `roym_core/src/router.rs:290`; section 7.2 adds a grep for the count words,
  and the `expected` array of the router test gains `"obligation"`.

- [x] **P12 — minor.** *Where:* A7, OB-69.
  *Problem:* OB-69's test cell asks for a case "`none` then `unknown`" (the warning stays). A7 lists single values only.
  *Fix:* Add the sequence case to A7.
  *Status:* Fixed (73137a46). A7 adds the `none` then `unknown` sequence, and
  says the warning stays.

- [x] **P13 — minor.** *Where:* D-E3-15, step 6.
  *Problem:* Bob's warning needs a drive run to enqueue (up to 60 s), an outbox attempt, and a second drive run to read the status (up to 60 s more). The story does not say how it waits.
  *Fix:* Poll the wallet with a bounded wait (about 3 minutes), as other stories wait for a card; say so in the plan.
  *Status:* Fixed (73137a46). D-E3-15 step 7 polls Bob's wallet with a bounded
  wait of about 3 minutes and says why two drive runs and one outbox attempt
  stand between the issue and the warning. Q6's answer records the wait.

- [x] **P14 — minor.** *Where:* D-E3-13, OB-38 in section 3.1.
  *Problem:* OB-38's test cell says "Service, on the receiving node"; the plan tests it only in the Hub (B8), and section 2.3 does not record the change of test type.
  *Fix:* Either expose `offering_rule: "not-checked"` in the quote view of `transaction` and test it there, or add the test-type change to section 2.3.
  *Status:* Fixed (73137a46). OB-38's row names the Hub on the receiving node,
  D-E3-13 says why, and section 2.3 says T7 writes that test kind into the
  cell.

- [x] **P15 — minor.** *Where:* S8, `eep.list`.
  *Problem:* `eep.list` returns a revocation status per EEP, which reads two anchors per EEP on every Hub load. An anchor read can be a network lookup. No bound is given.
  *Fix:* `eep.list` shows the status stored at `receive`/`issue` time; only `eep.get` and `eep.verify` read anchors now. Say so in S8.
  *Status:* Fixed (73137a46). D-E3-5 stores `revocation` on the `ver:` and
  `held:` rows; S8 says `eep.list` reads no anchor and shows that stored status,
  and only `eep.get` and `eep.verify` read the anchors now.

### Fix round 1 — DeepSeek V4.1 Flash, 2026-12-10

Every item is closed in the plan at `73137a46`; each status names what changed.
The owner's six answers are recorded under their questions in section 2.1
(Q1 (a), Q2 (a), Q3 (a), Q4 (a), Q5 (a) with P1's fix, Q6 (a) with P13's wait),
and the steps follow them: D-E3-8 signs twice, D-E3-1 routes exact names, A13
and A5 carry the new tests, and section 8 gains the two backlog rows. No code
changed in this round. The reviewer's note that this round was run by the plan
author's model is unchanged: the owner may want a second round by another tool.

## Plan review round 2 — Claude Opus 5.5 (Claude Code), 2026-12-10

Plan checked at `3112a565` (fix round in `73137a46`). Main checkout, not a worktree. As in round 1, the reviewer is the same model as the plan author.

**Summary:** P1 to P4 and P6 to P15 are fixed as written. P5 was only partly fixed and was Open again. Two new minor items (P16, P17). **All three are closed** in the plan by `20710755` (P5, P16) and in this file by the same commit (P17).

### What was checked

- **P1.** D-E3-8 step 6 signs once more with `expires_at_secs = first.issued_at_secs + L`. The second stamp is at or after the first, so the difference is `L` minus the time between the two signatures: 0 with the parity harness's fixed clock, 0 or 1 s with the system clock. Both are inside `[L - 60, L]`. An EEP record has no `_sd`, so the second signature uses no seeded salt, and both builds take the same path. A5 has the 240-second case. Fixed.
- **P2.** D-E3-1 has exact rows for the five person methods plus `eep.`, no `obligation.` row, and A13 tests both sides. `route` matches by prefix, so an exact name works as a row. `roymctl roym enrol-signing` and the backup screens use only the routed names. Fixed.
- **P3.** D-E3-7 looks the row up before it counts junk, and the drive paces sends to 30 an hour per target, below the receiver's 60 per slot. A8, section 2.3 and section 8 have the rest. Fixed.
- **P4.** `None` after `sent:` becomes `status-lost`, and the drive polls by the oldest `last_read_at_secs`. Fixed (but see P16).
- **P6** to **P15.** Each is in the plan as its status says. New links resolve: `backup.rs:27`, `dual_build.rs:13`, `hooks.rs:307` (the `call_sibling` match), `sync.rs:140`, `roym-hub.spec.ts:357`.
- **Owner answers.** Q1 to Q6 are recorded under each question and in status.md. Q5's answer carries P1's fix, and Q6's answer carries P13's wait.

### Findings

- [x] **P5 — major.** *Where:* D-E3-12, "After formation (the issue pass)".
  *Problem:* The pass selects agreements "in which this node gives an `eep-issue` that has no ledger row". The holder does not give the `eep-issue`; it receives it. So the pass never runs on the holder-writer, although the crash note says it repairs "a crash between `receive` and the event on the holder-writer". In the filing arm, a card that is filed and stored is not dispatched again, so on the holder-writer nothing repairs that crash. The steps also do not say what happens when no version exists yet (the holder has no card yet, or `issue` answers `issue-clock-gap`). If step 4 still runs, the ledger row makes later passes skip the agreement for good.
  *Failure case:* The holder is the writer. Its sync files the `eep` card and calls `receive`, then crashes before it applies `EepVersion(Issued)`. The card is already stored, so it is not filed again, and the pass skips the agreement because this node does not give the `eep-issue`. The commitment ticks to `ended-unconfirmed` at its track end, although a valid EEP is held.
  *Fix:* Select agreements in which this node gives the `eep-issue`, or receives it and is the writer, and whose commitment has no ledger row. When no version is available yet, stop for that commitment and write no ledger row. B5's holder-writer crash case then tests this path.
  *Status:* Fixed (20710755). D-E3-12 now selects the issuer (which gives the
  `eep-issue`) and the holder when it is the quote author (the writer). Step 1
  gets the version, step 2 stops with no ledger row when there is none yet
  (no card, or `issue-clock-gap`), and the holder's step 4 calls `receive`
  again, which is idempotent. B5 names the holder-writer repair and the
  no-version-yet case.

- [x] **P16 — minor.** *Where:* D-E3-9, drive step 2 (`status-lost`).
  *Problem:* The router keeps a status row until 14 days after the call *ended*. So `None` after a non-final state (`pending` or `deposited`) cannot come from that 14-day rule. It means the router lost the row, for example after a restore of the substrate alone. Then the call itself is lost too, and the acknowledgement never reaches the issuer. The plan marks it `status-lost` and stops.
  *Failure case:* The holder's substrate is restored before the acknowledgement was delivered. The drive reads `None` and marks the row `status-lost`. The issuer never stores the acknowledgement (OB-15), and nothing sends it again.
  *Fix:* When `None` follows a non-final state, delete the `sent:` row, so that step 1 enqueues the same `out:` row again with the same idempotency key. The issuer's `ackin:` fence makes a repeat harmless. Keep `status-lost` only for `None` after a final state. Add an A7 case.
  *Status:* Fixed (20710755). D-E3-9 now deletes `sent:` and re-enqueues the
  same call when `None` follows a non-final state, and keeps `status-lost` for
  `None` after a final state; A7 adds both cases.

- [x] **P17 — minor.** *Where:* this file, the round 1 summary line.
  *Problem:* It says the items were closed "by `6e9a1778`", but each item and the fix round section say `73137a46`. `6e9a1778` is not on any branch.
  *Fix:* Write `73137a46` in the summary line.
  *Status:* Fixed (20710755). The round 1 summary names `73137a46`.

### Fix round 2 — DeepSeek V4.1 Flash, 2026-12-10

P5, P16 and P17 are closed at `20710755`. P5: the issue pass selects the issuer
and the holder when it is the writer, gets the version, stops with no ledger row
when there is none yet, and calls `receive` again on the holder, which is
idempotent; B5 tests the holder-writer repair. P16: a missing status row after a
non-final state deletes `sent:` and re-enqueues the same call with the same key,
while `status-lost` stays for a missing row after a final state; A7 has both
cases and D-E3-9 says why only an ended row is pruned. P17: the round 1 summary
names the real fix commit. No code changed. The reviewer is still the plan
author's model, so the owner may want a round by another tool.

## Plan review round 3 — Claude Opus 5.5 (Claude Code), 2026-12-10

Plan checked at `a9dc11be` (fix round in `20710755`). Main checkout, not a worktree. The reviewer is still the plan author's model.

**Summary:** P5, P16 and P17 are fixed as written. One new minor item (P18). **All closed** in the plan by `0e357521`.

### What was checked

- **P5.** D-E3-12 now selects the issuer and the holder that is the quote author (the writer, as the plan's terms define it). Step 2 stops with no ledger row while there is no version, the holder's step 4 calls `receive` again (idempotent), and the ledger row is still last. The holder-writer crash after the filing arm stored the card is now repaired by the pass. Fixed.
- **P16.** `None` after a non-final state deletes `sent:`, so step 1 sends the same `out:` row again with the same key. I checked the router: `enqueue-tracked` does not refuse a `retry_until_secs` in the past (`capabilities_queued.rs:20-31`), and the drain ends such a call at once as a terminal failure (`outbox_forwarding.rs:162-168`), so the next poll reads a final state, as the plan says. The issuer's `ackin:` fence makes a repeat harmless. Fixed.
- **P17.** The round 1 summary names `73137a46`. Fixed.

### Findings

- [x] **P18 — minor.** *Where:* D-E3-12, the issue pass selection ("whose commitment has no ledger row").
  *Problem:* The selection does not look at the commitment's state on this node. A commitment that ended without a version (`cancelled`, `ended-unconfirmed`) never gets a ledger row, because step 2 stops before step 6. So the pass selects it on every sync and every drive, for the life of the agreement. On the issuer it calls `obligation.issue` again each time. If `issue` then succeeds, it signs and sends version 1 for a commitment that is already `cancelled` or `ended-unconfirmed` here. On the holder-writer, a card that `receive` refuses (for example a compromised key) is also selected again on every pass, and each `receive` reads two anchors.
  *Failure case:* The writer cancels the agreement before the issuer's node issues, and the issuer's node has filed the cancel. Or `issue` answered `issue-clock-gap` until the track end ticked the commitment to `ended-unconfirmed`. In both cases a later pass signs an EEP that no live commitment backs. In the refused-card case, every sync makes two anchor reads for that commitment until the agreement is gone.
  *Fix:* Select only commitments that still read `promised` on this node. When this node finds the commitment in a final state, or `receive` refuses the card, write the ledger row with the outcome (`ended` or `refused`) so later passes skip it. Add a B5 case for each.
  *Status:* Fixed (0e357521). D-E3-12 step 1 reads the commitment's state from
  the latest progress snapshot; a final commitment gets the ledger row with the
  value `ended` and no signature, and only a `promised` commitment goes on. A
  card that `receive` refuses gets the row `refused`. The row's value is now
  `sent`, `ended` or `refused`, and none is deleted. B5 adds both cases.

### Fix round 3 — DeepSeek V4.1 Flash, 2026-12-10

P18 is closed at `0e357521`. The pass reads the commitment's state first, so an
agreement that ends before a version exists is marked `ended` and never signed
for, and a card that `receive` rejects is marked `refused` and not read again.
B5 covers both. No code changed. The reviewer is still the plan author's model,
so the owner may want a round by another tool.

## Plan review round 4 — Claude Opus 5.5 (Claude Code), 2026-12-10

Plan checked at `eef465c7` (fix round in `0e357521`). Main checkout, not a worktree. The reviewer is still the plan author's model.

**Summary:** P18 is fixed. One new minor item (P19), a wrong label and a stale crash note that P18's fix brought in; the behaviour is right. **All closed** in the plan by `63b237c5`.

### What was checked

- **P18.** D-E3-12 step 1 reads the commitment's state first and writes `ended` for a final commitment, so no pass signs for a commitment that ended on this node. Step 5 writes `refused` for a card that `receive` refuses, so the card is not read again. B5 has both cases. The plan says openly that a cancel this node has not filed yet cannot stop the signing. That is the design's race, not this plan's. Fixed.

### Findings

- [x] **P19 — minor.** *Where:* D-E3-12, step 1 and the crash note after step 7.
  *Problem:* `issued` is a final state too (`is_final`). After a crash between step 6 (the apply) and step 7 (the ledger row), the next pass stops at step 1 and writes `ended`. But step 1 says a final commitment "never gets a version", and this one has one. The crash note below step 7 still says the next pass sends the card again, calls `receive` again and applies the event again. With P18's step 1, it does none of these. The behaviour is right: the card was already sent and the commitment already reads `issued`. Only the text and the stored value are wrong, and E4c's event log may read the value later.
  *Failure case:* An implementer follows the crash note and writes a B5 crash test that expects a second send or a second `receive`. Or a later reader of the ledger row sees `ended` for an EEP that was issued.
  *Fix:* In step 1, write `sent` when the state is `issued`, and `ended` for every other final state. Change the crash note: a crash between steps 6 and 7 makes the next pass find `issued` at step 1, write `sent` and stop.
  *Status:* Fixed (63b237c5). D-E3-12 step 1 writes `sent` when the state is
  `issued` and `ended` for every other final state. The crash note says the
  next pass finds `issued`, writes `sent` and stops, with no second send,
  `receive` or apply, and B5's crash case expects exactly that.

### Fix round 4 — DeepSeek V4.1 Flash, 2026-12-10

P19 is closed at `63b237c5`. Step 1 tells `issued` (the version exists and was
handled) from the states that ended before a version (`ended`), and the crash
note after step 7 now matches: the next pass writes `sent` and stops. B5's
crash case names that. No code changed. The reviewer is still the plan author's
model, so the owner may want a round by another tool.

## Plan review round 5 — fixes confirmed — Claude Opus 5.5 (Claude Code), 2026-12-10

Plan checked at `63b237c5`. D-E3-12 step 1 now writes `sent` for an `issued` commitment and `ended` for every other final state. The crash note after step 7 says the next pass writes `sent` and stops, with no second send, `receive` or apply. B5's crash case expects exactly that. P19 is fixed, and no new item was found. **0 open.** P1 to P19 are all closed. The plan is ready for S0.

The reviewer of all five rounds was Claude Opus 5.5, the same model as the plan author. The owner may still want one round by another tool.
