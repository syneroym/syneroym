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

## Code review round 1 — Claude Opus 5.5 (Claude Code), 2026-12-10

Code reviewed: `git diff origin/main...HEAD` of part E3a on `feat/m08e-e3-obligation-issue`, PR #426 head `3a2c91d1` (written by DeepSeek V4.1 Flash: `0c3ef08c` to `3a2c91d1`), against the plan after plan review round 5 and against AGENTS.md. `origin/main` is still `e1dd5fc5`, the merge base. Checkout: the main checkout `/Users/pari/gitSyneroym/syneroym`, not a git worktree. The local branch has one more commit, `6a2d8f17` (`chore: cargo update`, `Cargo.lock` only, by the owner, not pushed); the code is the same as at `3a2c91d1`. Line numbers below are at `3a2c91d1`. This is the first code review round, so there are no earlier R items to re-check.

**CI.** Run [48530477402](https://github.com/syneroym/syneroym/actions/runs/48530477402) on `460ee242` passed: Lints/licenses/checks, Test 1/6 to 6/6, Playwright E2E and CI Pipeline (Benchmarks and Code Coverage skipped, as on every PR). `3a2c91d1` changes only status.md after it; its own run (48537565998) had Lints and CLA passed and the test jobs still pending when this round was written.

**Targeted runs (this review).** `cargo nextest run -p syneroym-roym-obligation`: 44 run, 44 passed, 0 skipped (status.md says 43; see R8). A temporary test (added, run, then removed; the tree is clean) proved R1: an acknowledgement whose status reads `delivered` is polled on each of 5 drive runs, and when the status row is later gone its state becomes `status-lost`.

**Summary:** 0 blocker, 2 major, 8 minor (R1 to R10). **10 open.**

### What was checked and found correct

- **Owner answers.** Q1 (a): only E3a is in the PR, with no deal, card or Hub screen change. Q2 (a): `invocation.service-id` is in the WIT, the sandbox host (`component_id`), the native host (`factory.service_id()`), `GuestHost`, `TestHost::set_service_id`, the dual-build fixture and a parity case; `roym_core::admit::service_id` reads it. Q3 (a): `hmac` is on the `roym_*` allowlist and only `roym_obligation` uses it. Q4 (a): `RECORD_TYPES` gains only `eep` and `eep-acknowledgement`. Q5 (a) with P1: `sign_and_check` signs once more from the first stamp and answers `issue-clock-gap` on a second miss; `life_is_inside` is `L - 60 <= actual <= L`, the plan's rule.
- **Routing and admission (P2).** `ROUTES` has the five exact person names and `eep.`, with no `obligation.` prefix row. The router test checks both sides. `WIRE_REACHABLE` is exactly the five `VerifiedOnly` methods; the parity test shows `-32013` for `issue`, `receive`, `drive` from a verified stranger and for all five from an anonymous caller in both builds.
- **The record (D-E3-4).** `EepPayload` and `Cause` are `deny_unknown_fields`; `transferred` and an unknown cause answer `cause-not-supported`; `eep_id` uses `content_digest("eep_", …)` over the issuer and the origin; `check_payload`, `check_issued_version`, `check_chain_step` (with `TransferableChanged`) and `check_ack` hold the plan's rules.
- **Issue (D-E3-8).** Repeat returns the stored version; the `ver:` fence; a fence loser returns the winner's envelope; a found card is checked and stored with no signature; the life range and face value are checked before signing.
- **Receive (D-E3-9).** The holder check, one `create` for `held:`, `ack:` and `out:`, a racing loser drops its signature, `deposit_first` and `retry_until` of 30 days, the idempotency key from `content_digest("ack_", …)`.
- **Acknowledge and the junk counter (P3).** The version row is looked up before any verify, and only a failed lookup or check is counted as junk; the test with 100 junk calls then an honest acknowledgement passes. `too-many-records` over 16.
- **Limits (D-E3-7).** Salt from `fresh_salts(2)` (32 bytes) with a fenced create; HMAC slot modulo 4,096; limits 60, 100 and the send pace 30; counter cleanup at most 500 a run.
- **Backup (D-E3-16).** `export_started_at_secs` read first, the `meta` section, no salt and no counters, `backup-meta-missing`, schema check per section, the `restore:` row with no second row for the same backup.
- **Platform (OB-67).** The compiler drops only the "has no mailbox" error; the supervisor test and the two `roymctl app deploy` warning tests exist; `svc deploy` is unchanged.
- **Registration (D-E3-1).** `services::ALL` and `SIBLINGS`, the manifest, `ROYM_BINDINGS` (`obligation` → `catalog`), the owner loop, `mise.toml`, `check_roym_deps`, `roymctl` signing and backup lists, the Hub enrolment and backup screens (with the Hindi label), the e2e harness lists and the count words. The parity `helpers.rs` moved its native wiring out and its ratchet went down from 1,177 to 1,145.
- **Rules.** No new `.rs` file is over 800 lines; no `mod.rs`; no slice or milestone id in a code comment (the plan's grep prints only `from_slice`); `cargo xtask` checks pass in CI. Component sizes are inside the limits.
- **Change docs.** The E3a Deviations are in the obligations doc, the pointer row for `D-C6-5` is in the mailbox doc, the agreements and value-exchange docs are untouched, the six backlog rows of plan section 8 exist, and the `demo:` `none:` line is there.

### Findings

- [x] **R1 — major.** *Where:* [drive.rs:126](../../../../crates/roym_obligation/src/app/drive.rs#L126), [drive.rs:175-178](../../../../crates/roym_obligation/src/app/drive.rs#L175) (`apply_status`), [drive.rs:145-153](../../../../crates/roym_obligation/src/app/drive.rs#L145); the Deviations row "The `ack:` row carries one extra local field, `final_read`".
  *Problem:* `final_read` is set to `true` only when a status read answers `None`. When a read answers a final state (`delivered`, `rejected`, `given-up`), `apply_status` leaves `final_read` at `false`. So the skip at line 126 never fires for a finished call: it is read again on every drive run, every 60 seconds, until the router prunes its status row (14 days after the call ended). Then the read answers `None`, and line 148 overwrites the real final state with `status-lost`. The Deviations row says the opposite ("a finished call is not polled for the life of the row"). The test `a_delivered_status_copies_its_proofs_and_the_no_mailbox_fact` stops after the second run, so it does not see this.
  *Failure case:* A holder acknowledges 200 EEPs. Every one is `delivered`. For 14 days, every drive run spends its 50 polls on these finished rows (oldest read first), so a new pending acknowledgement waits about 4 runs for each read. After 14 days, every acknowledgement in `eep.list` shows `status-lost` instead of `delivered`, so the wallet tells the person that the issuer never got it. (Proved with a temporary test: 5 runs poll 5 times; the later `None` gives `status-lost`.)
  *Fix:* In `apply_status`, set `row.final_read = true` when the row was already final before this read (this read is the one extra read), and `false` otherwise. Keep the `None` arm as it is: with the fix it is reached only on the one extra read. Extend the test: a third run polls 0, and the state stays `delivered`.
  *Status:* Fixed (d0c1f0e6). `apply_status` marks the row final after the read
  that already saw a final state, so a delivered call is polled once more and
  then not again; the extended test's third run polls 0 and keeps `delivered`.
  Proof: with the old `final_read` assignment restored, the third run fails
  (`polled` 1, not 0).

- [x] **R2 — major.** *Where:* [receive.rs:131-148](../../../../crates/roym_obligation/src/app/receive.rs#L131) (`deliver`), [receive.rs:159-186](../../../../crates/roym_obligation/src/app/receive.rs#L159) (`accept_delivery`); plan D-E3-7, D-E3-9 ("`deliver` is the same shape: it looks the chain row up first"), D-E3-10.
  *Problem:* `deliver` is wire-reachable. For each record it first runs `records::verify_eep`, which reads the revocation anchors of the `issuer_did` and `holder_did` that the unverified payload names (`peek_parties`), and only then looks for a held prior, by reading every row of `held` (`query_all_with_ids`, all row kinds) and parsing each envelope. There is no limit on the number of records in one call (only the 48 KiB size). The junk counter is taken after all this work, once per call, so it never saves any work. This is the order the plan's P3 fix exists to avoid.
  *Failure case:* A stranger with a verified identity sends `obligation.deliver` with 30 small records, each naming two new DIDs. The node makes up to 60 anchor reads (each a registry or DHT lookup for an unknown DID, and each one evicts the short anchor cache) and 30 full scans of `held`. Caller DIDs cost nothing, so the per-slot limit does not bound the total. The 101st junk call in the hour gets `rate-limited`, but only after the same work.
  *Fix:* Refuse more than `MAX_RECORDS` records, as `acknowledge` does. For each record, parse the envelope and payload without verifying, then read `held:<eep_id>:<version - 1>` directly and compare its record id with `prior`; a missing row is junk (count it, no verify). Only then verify the record and run `check_chain_step`. Add a test that a delivery naming no held chain makes no anchor read (`TestHost` records anchor reads or counts `revoked_keys` calls).
  *Status:* Fixed (232cfa3e). `deliver` refuses over `MAX_RECORDS`, and each
  record is parsed and its `held:<eep_id>:<version-1>` row read before any
  verify, so a record with no chain is junk with no anchor read. Proof: with an
  early `verify_eep` put back, the no-chain test fails (2 anchor reads, not 0).

- [x] **R3 — minor.** *Where:* [records.rs:44-56](../../../../crates/roym_obligation/src/app/records.rs#L44) (`verify_eep`), [eep.rs:252](../../../../crates/roym_core/src/eep.rs#L252) (`check_payload`), [eep.rs:351](../../../../crates/roym_core/src/eep.rs#L351) (`check_issued_version`).
  *Problem:* No check compares the envelope's `record_type` with `eep` or its record `version` with 1. `check_ack` checks both for acknowledgements; the version checks do not. `receive`, `issue` (found card) and `eep.verify` therefore accept any signed record whose payload parses as `EepPayload`.
  *Failure case:* A later build signs `eep` record version 2 with the same payload fields. This build stores it and shows the version-1 sentence for it, which the plan (D-E3-14, "a record of another version shows 'unknown EEP version'") forbids. Any other record type with a matching payload would also be stored as an EEP.
  *Fix:* In `check_payload` (or `verify_eep`), refuse `env.record_type != RECORD_EEP` or `env.version != EEP_VERSION` with `eep-invalid`. Add one unit case for each.
  *Status:* Fixed (dc0be2e3). `check_payload` refuses an envelope whose record
  type or version is not this build's `eep` record, with `eep-invalid`. Proof:
  with the check removed, both new unit cases fail (`Ok`, not `NotAnEep`).

- [x] **R4 — minor.** *Where:* [eep.rs:396-398](../../../../crates/roym_core/src/eep.rs#L396) (doc comment of `life_is_inside`); [change.md:393](../../changes/roym-obligations/change.md#L393) ("What matches means"); the Deviations row "The life rule allows the issuer's clock 60 seconds" ([change.md:1521](../../changes/roym-obligations/change.md#L1521)).
  *Problem:* All three say the life may be 60 seconds off "either side" of `expires_in_secs`. The code and the plan (Q5 (a)) allow only a shorter life: `L - 60 <= actual <= L`. A life longer than `L` is refused.
  *Failure case:* An E3b or E4a implementer reads the change doc, writes a holder check that accepts `L + 30`, and the two checks disagree: one node moves the commitment and the other does not.
  *Fix:* Say "at most 60 seconds shorter than `expires_in_secs`, never longer" in the comment, in "What matches means" and in the Deviations row.
  *Status:* Fixed (5adb88d0). The comment, "What matches means" and the
  Deviation now say the life may be at most 60 seconds shorter than
  `expires_in_secs`, never longer.

- [x] **R5 — minor.** *Where:* [views.rs:26-62](../../../../crates/roym_obligation/src/app/views.rs#L26) (`eep.get`); plan S8 ("`eep.get` and `eep.verify` read the anchors now, through `roym_core::revocations::load`"), A9; the OB-4 row.
  *Problem:* `eep.get` shows the revocation status stored when the version was admitted, like `eep.list`. It reads no anchor. The plan reserves the stored status for `eep.list` only (P15). The OB-4 Test cell names `the_revocation_status_is_the_one_the_admission_stored`, which tests the stored status, not OB-4's "verifies against the current revocations". This difference is not in the Deviations.
  *Failure case:* The issuer's key is revoked as compromised after the holder stored the version. Opening that one EEP (`eep.get`) still shows `good`, so the holder has no way to see the revocation until E4.
  *Fix:* In `eep.get`, verify the latest version again with `records::verify_with_revocations` (issuer and holder masters) and show that status; keep `eep.list` as it is. Add the A9 case: `eep.get` shows `unknown` when the anchor read now fails, after an admission with `good`. Or, if the owner prefers the stored status, record it as a Deviation and change the OB-4 Test cell wording.
  *Status:* Fixed (551b2282). `eep.get` verifies the latest version again with
  both masters and shows that status; `eep.list` keeps the stored status and
  reads no anchor. Proof: with the stored status used again, the new test fails
  (`good`, not `unknown`).

- [x] **R6 — minor.** *Where:* [views.rs:201](../../../../crates/roym_obligation/src/app/views.rs#L201), [views.rs:252-270](../../../../crates/roym_obligation/src/app/views.rs#L252) (`acknowledgement_of`); plan S8 ("`eep.list` … acknowledgement state").
  *Problem:* `acknowledgement_of` reads only the holder's `ack:` rows in `held`. For an EEP this node issued, the holder's acknowledgement is an `ackin:` row in `eeps`, keyed by the acknowledgement's own record id, and no view reads it. So an issued EEP's item always has `acknowledgement: None`, even after the holder acknowledged it.
  *Failure case:* E3b's wallet "EEPs I issued" can never show that the holder received the EEP; the only proof the issuer has (OB-15) is invisible to the person.
  *Fix:* For the issuer role, find the `ackin:` row whose `eep_id` and `version` match (the `eeps` collection has an `eep_id` index; or key the row `ackin:<eep_id>:<version>:<ack record id>`), and show `state: "received"` with the time. Add a view test. If the owner wants no issuer-side state, say so in the `EepListItem` doc comment.
  *Status:* Fixed (551b2282). An issuer's `eep.list`/`eep.get` item reads the
  `ackin:` rows once and shows `state: "received"` with `received_at_secs`.
  Proof: with the issuer branch answering `None`, the new view test fails (no
  acknowledgement).

- [x] **R7 — minor.** *Where:* [drive.rs:43-52](../../../../crates/roym_obligation/src/app/drive.rs#L43), [drive.rs:105-119](../../../../crates/roym_obligation/src/app/drive.rs#L105), [limits.rs:136](../../../../crates/roym_obligation/src/app/limits.rs#L136).
  *Problem:* Each drive run reads the whole `held` collection four times (all `out:` candidates, all `sent:` ids, all `ack:` rows, all `sent:` ids again) and the whole `counters` collection once, and decodes every row as each type. `out:`, `sent:` and `ack:` rows are never deleted in E3 (backlog row for E4c), so this cost grows with every EEP the node has ever held, every 60 seconds, even when there is nothing to send. The `MAX_SENT` and `MAX_POLLED` bounds limit the writes, not the reads.
  *Failure case:* A holder with 2,000 held versions has about 8,000 `held` rows: each idle drive run reads 32,000 rows across the guest boundary.
  *Fix:* Read `held` once per run and split the rows by id prefix (`out:`, `sent:`, `ack:`) in memory; this cuts the reads by four with no data change. Better, add a `kind` field to these rows with an index and filter by it. Note the remaining growth in the existing `out:`/`sent:` backlog row.
  *Status:* Fixed (d0c1f0e6). The drive reads `held` once per run and splits
  `out:`, `sent:` and `ack:` rows in memory; the growth note stays in the
  `out:`/`sent:` backlog row.

- [x] **R8 — minor.** *Where:* the tests of plan section 7.1 and status.md.
  *Problem:* Several cases the plan names are missing or weaker than their row claims:
  (a) A7: no test that the drive polls the oldest read first; none for `ReceiverMailbox::Mailbox(did)`; none that `mailbox_of:` stays when the status row is gone (OB-69's Test cell says this case exists); the "re-enqueues the same key once" case checks only that `sent:` is deleted and does not run the drive again.
  (b) A5: no case for a compromised key with no countersign (only `retired`).
  (c) A8 / OB-65: `a_new_caller_is_accepted_after_every_slot_row_exists` seeds 4,096 rows by hand. It does not make 10,000 callers and does not count that at most 4,096 slot rows exist, which is what OB-65 says.
  (d) A10: no "issue after the import with a found card signs nothing" case.
  (e) A12: the parity file covers issue, ping, list, an empty acknowledge, the refusals and the export manifest. `receive`, an acknowledge that stores a row, and `import` are not run in both builds.
  (f) status.md says `syneroym-roym-obligation` 43; the crate runs 44 at `3a2c91d1`.
  *Failure case:* R1 is exactly the kind of bug (a), with one more drive run, would have caught. A build-specific break in `receive` (for example a host difference in `create`) passes every test today.
  *Fix:* Add the cases above; for (c), call `take_slot` for 10,000 DIDs and assert the slot rows of the bucket are at most 4,096 and a new caller is accepted; for (e), add a parity scenario that issues in one build's harness, receives the envelope in both builds, and imports the exported bundle in both. Correct the count in status.md.
  *Status:* Fixed (f0bd1e11, c5ce432a; the A7 cases in d0c1f0e6). (a) the drive
  tests cover oldest-first (51 rows, 50 polled), a mailbox DID, the mailbox fact
  when the status row is gone, and a second run that sends the same key once;
  (b) a compromised key with no countersign is refused with no row; (c) 10,000
  callers leave at most 4,096 slot rows and a new caller is accepted (proof:
  with the slot keyed by the caller DID, the test fails with 10,000 rows);
  (d) an issue after an import returns the restored row and signs nothing
  (proof: with `load_version` answering `None`, it fails); (e) a parity scenario
  imports one build's bundle into both, stores a peer acknowledgement and
  receives a peer-signed version (6 parity tests pass); (f) status.md now
  records 50.

- [x] **R9 — minor.** *Where:* [developer-guide.md:516-519](../../../developer-guide.md#L516); `AGENTS.md` (the Roym paragraph: "in E3a only `acknowledge` and `deliver` are built"); plan section 9 (architecture "deploy section"); the backlog row "`obligation` has no method-shape fixtures".
  *Problem:* (a) The developer guide still says `mailbox_methods` is allowed "only with a `mailbox`". The new paragraph at :729 says the opposite for `app deploy`, so the guide now contradicts itself. (b) `AGENTS.md` names a slice id ("in E3a"), which goes stale when E4b builds the other three. (c) The plan asks the architecture doc's deploy section to say that `mailbox_methods` with no mailbox is accepted with a warning; it does not. (d) The backlog row for the missing method-shape fixtures has target `TBD`, but E3b's wallet calls `eep.list` from the Hub, so the Hub contract will need the shape then.
  *Failure case:* An operator reads :518, removes `mailbox_methods` from a manifest to deploy without a mailbox, and later adds a mailbox with the methods gone.
  *Fix:* (a) Change :518 to "(at most 64; `app deploy` accepts the list with no `mailbox` and warns, `svc deploy --mailbox-method` needs `--mailbox`)". (b) Say "`demand`, `split` and `holdings` answer `not-built` until they are built". (c) Add the sentence to the architecture deploy section. (d) Set the backlog target to E3b.
  *Status:* Fixed (5adb88d0). (a) the developer guide says `app deploy` accepts
  the list with no mailbox and warns, while `svc deploy --mailbox-method` needs
  `--mailbox`; (b) AGENTS.md says `demand`, `split` and `holdings` answer
  `not-built` until built, with no slice id; (c) the architecture note says a
  public service with `mailbox_methods` and no mailbox is accepted with a
  warning; (d) the missing method-shape fixtures are due at E3b.

- [x] **R10 — minor.** *Where:* several files of the crate.
  *Problem:* Rules and small code faults:
  (a) Imports: inline multi-segment paths in production code: `crate::app::refused` and `crate::app::not_built` (16 uses), `syneroym_app_host::AppDataLayer::delete` ([drive.rs:159](../../../../crates/roym_obligation/src/app/drive.rs#L159), [limits.rs:150](../../../../crates/roym_obligation/src/app/limits.rs#L150)), `syneroym_app_host::AppSigning::fresh_salts` ([limits.rs:37](../../../../crates/roym_obligation/src/app/limits.rs#L37)), `serde_json::Value::as_str` ([records.rs:38-39](../../../../crates/roym_obligation/src/app/records.rs#L38)), `crate::envelope::Response` ([eep.rs:231-232](../../../../crates/roym_core/src/eep.rs#L231)).
  (b) Comments: "the redemption slice" ([wire.rs:64, :136, :142, :147](../../../../crates/roym_obligation/src/app/wire.rs#L136)) names a plan slice; the comment convention asks for the reason only ("not built yet; the method stays so a peer learns it exists"). Typo "reverations" ([records.rs:17](../../../../crates/roym_obligation/src/app/records.rs#L17)).
  (c) Leftovers: `let _ = prior_row;` ([receive.rs:181](../../../../crates/roym_obligation/src/app/receive.rs#L181)) and `let _ = stub_catalog;` ([limits/tests.rs:105](../../../../crates/roym_obligation/src/app/limits/tests.rs#L105)).
  (d) `EepError::code` has two arms with the same answer ([eep.rs:206-214](../../../../crates/roym_core/src/eep.rs#L206)).
  (e) `issue` answers an unknown currency or `holder_did == issuer` as `EepError::FaceValue(..)` ([issue.rs:52-57](../../../../crates/roym_obligation/src/app/issue.rs#L52)): the code is right (`eep-invalid`), the variant and its message are wrong. A found card that does not verify answers `eep-invalid`, where D-E3-8 step 4 says `eep-terms-mismatch`.
  (f) The parity comment at [obligation.rs:63-64](../../../../crates/roym_web/tests/dual_build_parity/obligation.rs#L63) says the record id differs between builds, and the next line asserts the two `eep.list` answers (record ids included) are equal.
  *Failure case:* The next reader trusts a wrong comment, or a later fix to one `code()` arm misses the other.
  *Fix:* Import `refused`/`not_built` (or `use crate::app;` and call `app::refused`), import the traits and `Value`; reword the four comments and fix the typo; remove the two leftovers; merge the `code()` arms; use `UnknownCurrency` and `SelfHeld` in `issue`, and map a found card's verify failure to `eep-terms-mismatch` as the plan says (or record the difference); fix the parity comment.
  *Status:* Fixed (81b0435e, dc0be2e3). Host traits, `Value` and the service's
  refusals are imported; the wire comments name the reason without a slice; the
  typo, the two leftovers and the duplicate `code()` arm are gone; `issue` uses
  `UnknownCurrency` and `SelfHeld`, and a found card that does not verify answers
  `eep-terms-mismatch`; the parity comment now matches its assertion.

### Fix round 1 — DeepSeek V4.1 Flash, 2026-12-10

R1 to R10 are closed. Code: `d0c1f0e6` (drive reads and the finished poll),
`232cfa3e` (delivery chain lookup), `dc0be2e3` (record type and version),
`551b2282` (views), `81b0435e` (imports, comments and refusals). Tests:
`f0bd1e11`, `c5ce432a`, plus the A7 cases in `d0c1f0e6`. Docs: `5adb88d0`.

Targeted runs: `syneroym-roym-obligation` 50 passed, `syneroym-roym-core` 867
passed (its `eep::` tests 20), `dual_build_parity obligation::` 6 passed,
`method_contract` 186 passed; clippy with `-D warnings` clean; nightly fmt
clean; `check-file-lengths`, `check-duplication` (6.68%) and `check-change-docs`
pass. Proofs: R1, R2, R3, R5, R6 and R8's (c) and (d) cases each fail when the
fixed behaviour is put back; each status names the result.

## Code review round 2 — fixes checked — Claude Opus 5.5 (Claude Code), 2026-12-10

Checked: the fix commits `d0c1f0e6` to `7e2a5c06` (`git diff 54866246..HEAD`) against R1 to R10, at `7e2a5c06`. Checkout: the main checkout, not a git worktree. Line numbers below are at `7e2a5c06`.

**CI.** Run [48547639476](https://github.com/syneroym/syneroym/actions/runs/48547639476) on `7e2a5c06` passed: Lints/licenses/checks, Test 1/6 to 6/6, Playwright E2E and CI Pipeline; the CLA check passed (Benchmarks and Code Coverage skipped, as on every PR).

**Targeted runs (this review).** `cargo nextest run -p syneroym-roym-obligation`: 50 run, 50 passed. `syneroym-roym-core eep::`: 20 run, 20 passed. A temporary test (added, run, then removed; the tree is clean) proved R11.

**Summary:** R1 to R10 fixed as written. 0 blocker, 0 major, 2 minor new (R11, R12). **2 open.**

### R1 to R10

- **R1 fixed.** `apply_status` sets `final_read` to whether the row was final before this read ([drive.rs:190-195](../../../../crates/roym_obligation/src/app/drive.rs#L190)). A call read as `delivered` is read once more and then skipped; `status-lost` is now reached only when that one extra read finds no row. The extended test's third run polls 0.
- **R2 fixed.** `deliver` refuses more than `MAX_RECORDS`, and `accept_delivery` reads `held:<eep_id>:<version-1>` and compares its record id with `prior` before `verify_eep` ([receive.rs:164-191](../../../../crates/roym_obligation/src/app/receive.rs#L164)). The verified payload then shadows the unverified one, and `check_chain_step` checks the id and version against the prior, so the unverified `eep_id` only picks the row. `TestHost::anchor_reads` proves a no-chain record makes no anchor read.
- **R3 fixed.** `check_payload` refuses a record type other than `eep` or a record version other than `EEP_VERSION` with `NotAnEep` (`eep-invalid`) ([eep.rs:258](../../../../crates/roym_core/src/eep.rs#L258)), with two unit cases.
- **R4 fixed.** The comment, "What matches means" and the Deviations row say "at most 60 seconds shorter, never longer".
- **R5 fixed.** `eep.get` verifies the latest version again with both masters; `eep.list` keeps the stored status. See R11 for the one case this new read does not handle.
- **R6 fixed.** An issuer's item shows `state: "received"` and `received_at_secs` from the `ackin:` row; `AcknowledgementView` documents the new field.
- **R7 fixed.** `read_held` reads `held` once and splits it by prefix. The `counters` scan remains, and the backlog row keeps the growth note.
- **R8 fixed.** All six parts: the A7 drive cases, the compromised-key case, 10,000 callers, issue after import, the new parity scenario, and the count (50, which this round's run confirms).
- **R9 fixed.** The developer guide, AGENTS.md (no slice id), the architecture note and the backlog target (E3b).
- **R10 fixed.** Imports, the wire comments, the typo, the two leftovers, the merged `code()` arm, `UnknownCurrency`/`SelfHeld`, the found card's `eep-terms-mismatch`, and the parity comment.

### New findings

- [x] **R11 — minor.** *Where:* [views.rs:52](../../../../crates/roym_obligation/src/app/views.rs#L52) and `current_revocation` ([views.rs:238-248](../../../../crates/roym_obligation/src/app/views.rs#L238)); `records::verify_with_revocations` ([records.rs:22-33](../../../../crates/roym_obligation/src/app/records.rs#L22)).
  *Problem:* The R5 fix calls `verify_with_revocations` with `?`. That function answers every verify failure as an `eep-invalid` error. So when the issuer's key is revoked as compromised after the version was stored, with an effective time before the version's signing time, `eep.get` fails as a whole. It does not show the EEP with a status. `eep.list` still lists the same EEP with its stored status. OB-4 and A9 name only `good` and `unknown`, so no test covers this case.
  *Failure case:* Bob holds an EEP from Alice. Alice later reports her service key as compromised from a time before the EEP was signed. Bob's wallet list still shows the EEP. When he opens it, `eep.get` answers `-32602 eep-invalid`, so the Hub (E3b) can only show an error page. It cannot show the EEP, its versions, or why it is no longer valid. (Proved with a temporary test: the issuer's `eep.get` answers `Err("eep-invalid")` after the compromise entry is set, while `eep.list` still answers the item.)
  *Fix:* In `current_revocation`, turn a verify failure into a status word (for example `revoked`) and keep the reason. Do not return an error. Add the A9 case: after a later compromise entry, `eep.get` answers the EEP with that word. E3b's Hub label then has a value to show. If the owner wants the error, record it as a Deviation, and make E3b's plan handle the error on the EEP page.
  *Status:* Fixed (c7161717). `current_revocation` answers the status `revoked`
  and the reason when the fresh check fails, and `EepVersionView` carries the
  reason in `revocation_reason`; `eep.get` returns the view, not `eep-invalid`.
  Proof: with the error returned again, the new test fails with `eep-invalid`.

- [x] **R12 — minor.** *Where:* [status.md](status.md) E3a row; [change.md:122](../../changes/roym-obligations/change.md#L122) (OB-4 Test cell); the new view tests ([views/tests.rs](../../../../crates/roym_obligation/src/app/views/tests.rs), `crate::app::tests::holder_did()`, and `crate::app::receive::receive` in the same file).
  *Problem:* (a) The fix round replaced the whole Evidence cell of the E3a row. The implementation record is gone: the 12 commits, the targeted runs, the OB-48 sizes, the pointer to the component-size table and the CI run at `460ee242`. Every other row in status.md keeps its history and appends to it. (b) The OB-4 Test cell still names only `the_revocation_status_is_the_one_the_admission_stored`. The test that proves OB-4's "verifies against the current revocations" is now `eep_get_reads_the_anchor_again_while_the_list_keeps_the_stored_status`. (c) The new tests use inline multi-segment paths, which the import rule forbids.
  *Failure case:* At slice close, the reader of status.md cannot find which commits made E3a or what OB-48 measured. The traceability row points at a test that does not prove its own claim.
  *Fix:* (a) Restore the implementation text from `54866246` in the E3a row, and append the fix-round text after it. (b) Add the new test name to OB-4's Test cell. (c) Import `holder_did` and `receive` in the test module.
  *Status:* Fixed (c7161717). (a) the E3a row keeps its implementation record
  from `54866246` and adds the round 1 and round 2 notes; (b) OB-4's Test cell
  names the two `eep.get` tests; (c) `holder_did` and `receive` are imported in
  the view tests.

### Fix round 2 — DeepSeek V4.1 Flash, 2026-12-10

R11 and R12 are closed in `c7161717`. `eep.get` now shows a version whose fresh
check fails with `revocation: "revoked"` and the reason in
`revocation_reason`, instead of answering `eep-invalid`; the wallet can still
open the EEP. OB-4's Test cell names both `eep.get` tests, the view tests import
`holder_did` and `receive`, and the E3a status row keeps its implementation
record with the round 1 and round 2 notes appended.

Targeted runs: `syneroym-roym-obligation` 51 passed, `syneroym-roym-core eep::`
20 passed, `dual_build_parity obligation::` 6 passed, `method_contract` 186
passed; clippy with `-D warnings`, nightly fmt, `check-file-lengths`,
`check-duplication` and `check-change-docs` pass. Proof for R11: with the old
`Err(resp)` arm restored, the new test fails with `eep-invalid`.

## Code review round 3 — fixes checked — Claude Opus 5.5 (Claude Code), 2026-12-10

Checked: `c7161717` and `17d02c19` (`git diff bcaed4cf..HEAD`) against R11 and R12, at `17d02c19`. Checkout: the main checkout, not a git worktree.

**CI.** Run [48569315411](https://github.com/syneroym/syneroym/actions/runs/48569315411) on `17d02c19`: Lints/licenses/checks and the CLA check passed. Test 1/6 to 6/6 and Playwright E2E were still pending when this round was written. `c7161717` was pushed together with `17d02c19`, so it has no run of its own. The last fully green run is [48561762188](https://github.com/syneroym/syneroym/actions/runs/48561762188) on `bcaed4cf`, before the R11 code change.

**Targeted runs (this review).** `cargo nextest run -p syneroym-roym-obligation`: 51 run, 51 passed.

**Summary:** R11 and R12 fixed as written. 0 blocker, 0 major, 1 minor new (R13). **1 open.**

### R11 and R12

- **R11 fixed.** `current_revocation` answers `("revoked", Some(reason))` when the fresh check fails, and `eep.get` returns the view ([views.rs:242-266](../../../../crates/roym_obligation/src/app/views.rs#L242)). A stored version passed the same check (with expiry allowed) when it was admitted, so a later failure can only come from the revocation set. The word `revoked` is therefore accurate. `EepVersionView.revocation_reason` is optional, is skipped when absent, and is `None` in the stored-row `versions` list. The new test sets a compromise entry from before the signing time. It checks `revoked` with a reason in `eep.get`, and `good` still in `eep.list`.
- **R12 fixed.** (a) The E3a row in status.md has its implementation record back from `54866246`, and each round's notes follow it. (b) The OB-4 Test cell names all three view tests. (c) `holder_did` and `receive` are imported in the view tests. The two `crate::app::store::…` paths in `a_held_eep_lists_with_the_issuers_mailbox_fact_and_its_acknowledgement` were there before this branch's fix rounds, so they are not part of R12.

### New findings

- [x] **R13 — minor.** *Where:* the E3a Deviations of [change.md:1524](../../changes/roym-obligations/change.md#L1524) (the list that ends with "The issuer stores received acknowledgements as `ackin:` rows in `eeps`"); plan OB-4 row ([slice-e3-implementation-plan.md:518](slice-e3-implementation-plan.md#L518)).
  *Problem:* The R11 fix adds a third revocation word, `revoked`, and a new response field, `revocation_reason`, to `eep.get`. The plan and the change doc know only `good` and `unknown`. OB-4 names one Hub label for E3b ("revocation not checked"). No Deviation records the new word or the field.
  *Failure case:* The E3b implementer builds the EEP page from the plan. The page maps `good` and `unknown` and has no label for `revoked`. So the one case R11 exists for shows a raw word or nothing, and the reason is never shown.
  *Fix:* Add one E3a Deviation: "`eep.get` checks the latest version again; when that check fails, it shows `revocation: revoked` with `revocation_reason`, not an error. `eep.list` keeps the stored status." In the plan's OB-4 row, name the E3b Hub label for `revoked` (with the reason) beside "revocation not checked".
  *Status:* Fixed (233c56fe). The E3a Deviations of the obligations doc record the `revoked` word and the `revocation_reason` field, and say that `eep.list` keeps the stored status. The plan's OB-4 row names the E3b Hub label for `revoked` with the reason, beside "revocation not checked". Checked: `cargo xtask check-change-docs` passes.

### Fix round 3 — DeepSeek V4.1 Flash, 2026-12-10

R13 is closed at `233c56fe`. It is a docs-only finding: the code already
answers `revoked` and `revocation_reason`, and E3b reads the plan. The
change doc now owns the word and the field, and the OB-4 row tells the E3b
implementer to label both cases. No code changed.

## Code review round 1 (E3b) — Claude Opus 5.5 (Claude Code), 2026-12-11

Code reviewed: `git diff origin/main...HEAD` of part E3b on `feat/m08e-e3b-obligation-issue`, PR #430 head `f6d3fd38` (written by DeepSeek V4.1 Flash, 13 commits), against the plan (D-E3-12 to D-E3-15, steps T0 to T7, tests B1 to B11) and against AGENTS.md. `origin/main` is `347f26e0`, the merge base. Checkout: the main checkout `/Users/pari/gitSyneroym/syneroym`, not a git worktree. Line numbers below are at `f6d3fd38`. This is the first code review round of E3b, so there are no earlier E3b items to re-check; R1 to R13 belong to E3a and are closed.

**CI.** Run [48710669723](https://github.com/syneroym/syneroym/actions/runs/48710669723) on `f6d3fd38` is **red**. Lints/licenses/checks, Test 2/6 to 6/6 and the CLA check pass. Playwright E2E fails (demo story 80, R14). Test 1/6 fails: one dual-build parity test overflows its stack on all three tries (R15). No earlier run of this branch finished: the runs on `42d1523b`, `4a0b4137`, `dc739720` and `5a301b87` were cancelled. `main` at the merge base passed (run 48592134755).

**Targeted runs (this review).** `cargo nextest list`: `syneroym-roym-core` 884 tests (status.md says 884), `syneroym-roym-transaction` 321 (status.md says 320). Two temporary tests in `roym_transaction` (added, run, then removed; the tree is clean) proved R17 and R18, and one temporary backup test proved R16. A Hub build into a scratch folder (`npx vite build --outDir …`, then `gzip -9`) measured the sizes in R22.

**Summary:** 3 blocker, 2 major, 6 minor (R14 to R24). **11 open.**

### What was checked and found correct

- **Owner answer Q1 (a).** The PR holds only E3b: issue in a deal, the card, the Hub and story 80. No `obligation` code changes.
- **The deal model (D-E3-12).** `ResourceKind::Eep`, `CommitmentKind::EepIssue` and `EepReturn`, and `check_kind_pair` allows exactly `(Eep, EepIssue)` and `(Eep, EepReturn)`. `validate_eep_commitment` keeps `null` required for the old kinds, needs the terms for the EEP kinds, refuses every other resource field, checks the face value (1 to 10^15, equal to the declared value) and the life (7 days to 5 years), and refuses `eep-return` with `commitment-kind-not-supported`. The terms are `deny_unknown_fields`. The currency rule holds by construction, as the plan says. The presentation check runs the same rules, with the equality only when the declared value is shown.
- **The tables.** `step_eep_issue` and `step_eep_return` match the change doc's tables (change.md:398-410) for every (state, event) pair. `is_final` covers the three new states, the old tables refuse `EepVersion`, and `claimed` stays `None`. `apply_eep_version` adds the version to `halves`, also on "no change" in a final state, which is the doc's "keeps the version as evidence". `track_end` gives `eep-issue` `agreed_at_secs + TRACK_WINDOW_SECS`, because the commitment has no window.
- **The event log.** `issued` and `closed` map to `commitment-settled`, `reinstated` to `commitment-failed`, and `gather.rs` takes the version from `halves`.
- **At signing.** `quote.set` calls `require_can_issue` after `prepare_terms` and before it signs; `accept_at` calls it between the reservations and the signature, as the plan says. A `-32602` refusal keeps its code as the message; every other error is internal.
- **The issue pass, as written.** It reads the commitment state first, writes `ended` for a final state other than `issued` and `sent` for `issued`, signs nothing for a final commitment, and writes the ledger row last. The holder-writer is a target; the holder-counterparty is not, as the plan says.
- **Registration.** `transaction` depends on `obligation` in the manifest and in `ROYM_BINDINGS`; `eep` is in `CARD_TYPES`, `registry.ts` and `render.ts`.
- **The Hub (D-E3-14).** The wallet is a lazy tab. It reads `eep.list` once and calls `eep.get` only for the EEP a person opens. It shows "revocation not checked" for a stored status other than `good`, the `revoked` reason from `eep.get`, "not transferable", and the no-mailbox warning for `issuer_mailbox: "none"`. The quote form offers the EEP line only when the offering's `accepts` or the want's `gives` holds `eep`, with 12 months and "transferable" as defaults. `buildDealTerms` writes the plan's fields. The quote card shows the life, "not transferable" and, for a line the other party gives, "offering rule not checked". The three state words and the three refusal sentences exist in both catalogs.
- **The sentence.** `eep-sentence-v1` in `en.ftl` is the value-exchange doc's sentence (its line 374) word for word.
- **The two-node test.** `roym_eep_issue_e2e.rs` covers both directions: the counterparty issuer (the writer reads `issued`, the holder's wallet shows `live`, and the issuer's wallet shows the acknowledgement `received`) and the writer issuer.
- **Living docs.** The architecture doc and the experience spec name eleven card types; the experience spec has the EEP section; the requirements doc has EEPs under `[APP-ESC]`; AGENTS.md names the `obligation` edge and the pass. The Test cells of OB-14, OB-15, OB-16, OB-22, OB-36 to OB-38, OB-71, AG-24, AG-25, VX-13, VX-14, VX-21 and VX-50 name files that exist. `demo:` lists story 80.
- **Comments.** The plan's grep over the diff for slice, milestone and OB ids in `.rs` and `.ts` prints nothing.

### Findings

- [x] **R14 — blocker.** *Where:* [80-roym-eeps.spec.ts:58-73](../../../../crates/substrate/tests/e2e/demo/80-roym-eeps.spec.ts#L58) (step "Bob's screen: publish an offering that accepts EEPs"); CI job Playwright E2E of run 48710669723.
  *Problem:* Demo story 80 fails in CI. Bob publishes his offering in `language-lessons` to `bob.directoryDid`, and the directory answers "Not published: this group did not admit this listing. Membership does not cover this listing: language-lessons". The last commit (`f6d3fd38`) fixed the same error for Alice's step with `ensureOwnSynOrg`, but not for Bob's. So every later step of the story never ran in CI: the quote form's EEP line, Alice's accept, both `eep` cards, both wallets and the no-mailbox warning. The plan's demo (D-E3-15, B11) is not proven, and status.md does not say that `mise run demo` passed.
  *Failure case:* `mise run verify` and the "Playwright E2E" CI job fail on every run of this branch, so the PR cannot merge.
  *Fix:* Give Bob's step what Alice's has: `ensureOwnSynOrg(bobPage, bob.directoryDid, 'language-lessons', 'en')` before `publishListing`, or publish Bob's offering in a category his membership covers and search for it there. Then run `mise run demo` (or the one spec) to the end, and record that run in status.md.
  *Status:* Fixed (4e53d5e9, 788ad5ce). Bob's step calls `ensureOwnSynOrg` before it publishes, and the full Playwright gate passed 18 stories, story 80 included.

- [x] **R15 — blocker.** *Where:* `crates/roym_web/tests/dual_build_parity/as_listed.rs`, test `scenario_254_quote_from_offering_answers_a_confirm_first_tap_parity`; CI job Test 1/6 of run 48710669723; [drive.rs:94-96](../../../../crates/roym_transaction/src/app/drive.rs#L94); [agreement_ops.rs:194](../../../../crates/roym_transaction/src/app/agreement_ops.rs#L194).
  *Problem:* The test aborts with "has overflowed its stack" on try 1 and on both retries. It passes on `main` at the merge base (run 48592134755), so this branch made a future too large for a test thread's stack on Linux. The Deviation "Its future holds a whole issue step, so `drive` boxes it (it overflowed a test thread's stack when inline)" shows the same kind of fault was found once and fixed in one place only. The as-listed tap runs inside the drive and reaches `accept_at`, which now also awaits `require_can_issue`. status.md says "dual-build parity 550 (1 skipped)" passed, but CI shows that this test does not pass there.
  *Failure case:* Test 1/6 fails on every run, so the PR cannot merge. In the native build, the same deep future runs on a runtime worker thread, so a production node may also overflow its stack on the as-listed path.
  *Fix:* Find which future grew (for example with `-Z print-type-sizes`, or by boxing each new await one at a time) and box the new await at its source: `require_can_issue` in `accept_at` and `set_at`, and `eep_issue::run` in `sync_direct`. Do not raise the stack size. Run the test on Linux (CI) until it passes three times, and record the real parity count.
  *Status:* Fixed (ea2a4b2b). The as-listed answer left the enquiry card arm, so its chain no longer sits on top of the sync chain: `transaction.sync` answers the conversation's waiting taps after the card loop, and `transaction.drive` answers after its own future returns. The drive future stays boxed. No stack size was raised. Proof on macOS: `scenario_254` needs a stack just under 1.6 MiB now, and it needed 2.09 MiB before; it overflows at 1.5 MiB on both. It passes the default 2 MiB locally; CI must confirm on Linux.

- [x] **R16 — blocker.** *Where:* [sections.rs:500-568](../../../../crates/roym_transaction/src/app/backup/sections.rs#L500) (`validate_ledger_entry`); [backup.rs:748-767](../../../../crates/roym_transaction/src/app/backup.rs#L748) (the card arms); [eep_issue.rs:383-385](../../../../crates/roym_transaction/src/app/eep_issue.rs#L383) (`find_card_envelope` reads only `verified` cards); plan D-E3-12 "Backup" and B6.
  *Problem:* The plan's backup arms were not built, and no Deviation says so. (a) The export writes the whole `ledger` collection ([backup.rs:71](../../../../crates/roym_transaction/src/app/backup.rs#L71)), and that now holds `eep-sent:<agreement>:<commitment>` rows. `validate_ledger_entry` has no arm for them, so `transaction.import` refuses the whole bundle with "ledger 'eep-sent:…': unknown ledger kind" (proved with a temporary test). (b) The card import verifies a card only against a record in `imported_history`, and no `transaction` history holds an `eep` record, so every `eep` card row comes back with `verified: false` and "referenced record history not present in import". After a restore, `find_card_envelope` skips unverified cards, so the issuer's pass cannot take its own card: it calls `obligation.issue` with no `found_card`. When `obligation` was restored from an older backup, `issue` signs a second, different version 1, which is what OB-22 forbids. The B6 test (`after_a_restore_the_pass_takes_the_stored_card_and_signs_nothing`) writes a verified card row directly and never runs the import, so it cannot see either fault.
  *Failure case:* A person settles one deal with an EEP, exports their backup, loses the phone, and imports the backup on a new one. The import fails, so the whole `transaction` backup (every quote, agreement and receipt) cannot be restored. If (a) is fixed alone, the restored `eep` cards show as not verified, and a restore of `obligation` from an older bundle makes the issuer sign a forked version 1.
  *Fix:* (a) Add an `eep-sent:` arm: kind `EepIssue`, the agreement held in the bundle, a commitment of kind `eep-issue`, and `state` one of `sent`, `ended`, `refused`. (b) Keep the version envelope where the import can verify it: write it to a `transaction` history row when the card is filed (own and incoming), and verify it on import with `record::verify_json` and `eep::check_payload`. Then `rebuild_card_data` gets its `eep` arm, as the plan says. Add a round-trip test: run the pass, export, import into a fresh host, and run the pass again with `obligation` emptied: the card row is verified, `issue` gets the card, and nothing new is signed.
  *Status:* Fixed (34a29942). An `eep-sent:` arm validates the kind, agreement, commitment and outcome. The envelope of every filed `eep` card, own and incoming, is kept in a new `eep_history` collection, exported as `SECTION_EEP_HISTORY`; the import verifies it with `record::verify_json` and `eep::check_payload`, and `rebuild_card_data` has its `eep` arm. `an_import_accepts_an_eep_sent_row_and_verifies_the_card` proves both halves.

- [x] **R17 — major.** *Where:* [sync/eep.rs:70-76](../../../../crates/roym_transaction/src/app/sync/eep.rs#L70) (`file_eep_card`: `let _ = receive(host, envelope).await;` then `apply_issued`); plan D-E3-12 "Filing an `eep` card"; OB-14 and change.md:395 ("The commitment moves only on success").
  *Problem:* The filing arm drops the verdict of `obligation.receive`. (a) On a holder that is also the writer, the arm applies `EepVersion(Issued)` after `receive` refused the version, because `apply_issued` checks only the facts (`check_issued_version`), not the revocation rule. The plan says the writer applies only "if both checks pass". (b) On a holder that is the counterparty, a transport fault of `receive` is ignored, the card is stored as filed, and a filed card is never dispatched again. The holder-counterparty is not a target of the pass, so nothing ever calls `receive` again. The pass's `refused` path is dead for (a), because the arm already moved the commitment; the test `a_refused_card_gets_a_refused_ledger_row_and_no_move` files its card with owner `did:key:zNobody`, so it skips the arm's holder and writer branches.
  *Failure case:* (a) Proved with a temporary test: a holder-writer whose fake `obligation.receive` refuses with `eep-invalid` files the issuer's card through `sync::file_incoming_card`, and the commitment reads `issued`. So a version signed with a key reported as compromised moves Bob's commitment to `issued` while Bob holds no valid EEP. (b) Bob (counterparty) syncs while his `obligation` is restarting: the card shows in the conversation, but his wallet never lists the EEP and he never acknowledges it.
  *Fix:* Match the result. `Ok` → continue to the writer check. `Refused` → keep the card stored as evidence, do not apply; on the writer, write the `refused` ledger row. A transport fault → return an error before the card is stored, so the next sync files it again (or store it and include the holder-counterparty in the pass). Test both through `file_incoming_card` with the real owner DID: refusal on a holder-writer (stays `promised`), and a fault then success on a holder-counterparty (the second sync calls `receive`).
  *Status:* Fixed (34a29942). A refusal keeps the card as evidence, writes `refused` on a writer, and does not move the commitment; a transport fault returns an error before the card is stored, so the next sync files it again. `a_refused_version_files_as_evidence_and_writes_refused_on_the_writer` and `a_receive_fault_leaves_no_card_and_the_next_sync_files_it` prove both.

- [x] **R18 — major.** *Where:* [eep_issue.rs:200-201](../../../../crates/roym_transaction/src/app/eep_issue.rs#L200) and [:234](../../../../crates/roym_transaction/src/app/eep_issue.rs#L234) (`issue_one`); [eep_issue.rs:340-352](../../../../crates/roym_transaction/src/app/eep_issue.rs#L340) (`send_version_card`: `let _ = send_card_and_file(…)`); plan D-E3-12 steps 4 and 7.
  *Problem:* `send_version_card` throws away the send error, and `issue_one` then writes the `sent` ledger row. So a send that fails is never tried again. Its own comment says the opposite ("a send that fails leaves the next pass to try again"). The plan's crash argument ("the ledger row ends the step") holds only if the step's effect happened. On the issuer-writer, the commitment also moves to `issued` after a failed send.
  *Failure case:* Proved with a temporary test: an issuer (counterparty) whose `conversation.send` answers an error runs the pass twice. `issue` is called once, no `eep` card is sent, and the ledger reads `sent` after both passes. The holder never gets the version, and on an issuer-writer the commitment reads `issued` while the holder holds nothing.
  *Fix:* Return the `send_card_and_file` result. When it reports an error and no message id, return from `issue_one` with no ledger row and no apply, so the next pass sends again (`issue` returns the stored version, and a repeat send is a no-op). Add a test: a send that fails, then succeeds on the second pass, sends one card and only then writes `sent`.
  *Status:* Fixed (34a29942). `send_version_card` returns the send result; a failed send leaves no ledger row and no move. `a_send_failure_writes_no_ledger_row_and_the_next_pass_sends` proves one card after the retry.

- [x] **R19 — minor.** *Where:* [eep_issue.rs:396-401](../../../../crates/roym_transaction/src/app/eep_issue.rs#L396) (`card_is_for`); [eep_issue.rs:316-321](../../../../crates/roym_transaction/src/app/eep_issue.rs#L316) (`issue_version` maps every refusal to "no version yet"); [sync/eep.rs:51-70](../../../../crates/roym_transaction/src/app/sync/eep.rs#L51).
  *Problem:* The filing arm stores any well-signed `eep` card whose cause names an agreement on this node as `verified`. It does not check that the signer is the commitment's giver. `card_is_for` matches only the version, the agreement and the commitment id, not the issuer. So a card that the other party signs about this agreement (its own `issuer_did`, which `check_payload` allows) can be taken as the issuer's "own" card. `obligation.issue` then refuses it with `eep-terms-mismatch`, `issue_version` treats the refusal as "no version yet", and every later pass does the same.
  *Failure case:* Bob (the holder) sends Alice a card that he signed himself and that names their agreement. On Alice's node, the pass picks Bob's card, `issue` refuses it on every pass, and Alice never signs. The commitment ends `ended-unconfirmed` at its track end, which counts as evidence against Alice as the issuer.
  *Fix:* In `file_eep_card`, refuse a card whose signer is not the giver of the named commitment (`refuse_card`). In `card_is_for`, also compare `/issuer_did` with `target.issuer_did()`. Add one test for each.
  *Status:* Fixed (34a29942, efc92f8a). `file_eep_card` refuses a signer that is not the commitment's giver, and `card_is_for` compares the payload's `issuer_did`. `a_card_the_holder_signed_about_the_agreement_is_refused` proves the first through `sync::file_incoming_card` with the real owner DID; `the_pass_ignores_a_stored_card_whose_issuer_is_not_the_giver` proves the second through the pass.

- [x] **R20 — minor.** *Where:* [tests/eep/filing.rs](../../../../crates/roym_transaction/src/app/tests/eep/filing.rs), [dual_build_parity/eep_issue.rs](../../../../crates/roym_web/tests/dual_build_parity/eep_issue.rs), [eep/tests.rs:513-523](../../../../crates/roym_core/src/eep/tests.rs#L513); plan B4, B5, B9 and D-E3-14.
  *Problem:* Several cases that the plan names are missing or weaker than their claim: (a) B4: no `agreement.accept` case, and no `currency-not-offered` case (only `quote.set` with `no-active-offering`). (b) B5: no mismatching card on a writer (kept, nothing moves); no crash test with `TestHost::crash_on_write` (the test `a_version_the_writer_already_holds_writes_sent_and_sends_nothing` starts from `issued`, which is not a crash between the apply and the ledger row); no crash between `receive` and the apply; no service case for an issuer that is the counterparty; and the deferred-card test does not file the card later ("then filed"). (c) B9: the parity scenario runs only the issuer-writer, so the holder's filing arm and `receive` never run in both builds. (d) The `en.ftl` test checks only that the line `eep-sentence-v1 = ` exists, not the word-for-word text D-E3-14 asks for. (e) status.md says `syneroym-roym-transaction` 320; the crate lists 321 at `f6d3fd38`.
  *Failure case:* R17 and R18 are exactly the faults that (a)'s accept path, (b)'s crash and fault cases and (c)'s holder path would have found.
  *Fix:* Add the cases above, with the holder and writer cases filed through `sync::file_incoming_card` with the real owner DID. In (d), compare the line with the sentence text kept as a const in `roym_core::eep`. Correct the count.
  *Status:* Fixed (34a29942, f440c3ce). (a) `accept_refuses_when_can_issue_refuses` covers `agreement.accept` with `currency-not-offered`; (b) the refusal, fault and send-failure cases are in `tests/eep/filing.rs`; (c) `a_holder_receives_a_peer_eep_card_in_both_builds` makes the owner the holder: both builds file the peer's card through the filing arm and call `obligation.receive`; (d) `EEP_SENTENCE_V1_TEXT` holds the sentence and the catalog test compares the whole line; (e) status.md records 326. Proof for (c): with the old progress-snapshot gate, the case answers `deferred: 1` and `filed: 0`.

- [x] **R21 — minor.** *Where:* [drive.rs:94-96](../../../../crates/roym_transaction/src/app/drive.rs#L94); [eep_issue.rs:142-156](../../../../crates/roym_transaction/src/app/eep_issue.rs#L142) (`run_conversations`); the E3b Deviation "The issue pass runs in `transaction.sync` and, in `transaction.drive`, through the sync it already performs for each conversation".
  *Problem:* The drive runs the pass twice. `sync_batch` already runs it for each synced conversation through `sync_direct`, and then `run_conversations` reads every row of `agreements` and runs the pass again for each conversation that has an agreed `eep-issue` target, even when its ledger row is already written. That second walk has no bound, unlike the drive's own `MAX_DRIVE_CONVERSATIONS`. The Deviation says only the first walk happens and that other conversations cost "one in-memory check"; the full read of `agreements` every 60 seconds is not in it.
  *Failure case:* A node with 2,000 agreements reads all 2,000 rows every drive run. For each open agreement with an EEP, it also re-reads that conversation's agreements and a ledger row, with no limit per run.
  *Fix:* Run the pass only through `sync_direct`, or give `run_conversations` a cursor and a per-run limit as the drive's other walks have, and skip targets whose ledger row exists before the conversation query. Make the Deviation say what the code does.
  *Status:* Fixed (34a29942). The drive's second walk is removed; the pass runs only from `sync_direct`. The Deviation now says that.

- [x] **R22 — minor.** *Where:* [status.md](status.md) E3b row; the E3b Deviations of the obligations doc ([change.md:1541](../../changes/roym-obligations/change.md#L1541)); [deferred-backlog.md:356](../../deferred-backlog.md#L356); plan section 2.3, section 7.4 and step T4.
  *Problem:* (a) No E3b size table exists. The plan asks T0 for the "before" sizes and T4/T5 for the "after" sizes of every component (`transaction` at most +15%) and of the Hub (exit criterion 4). This review measured the Hub only: main script 88,093 bytes (`gzip -9`, +1,860 from E3a's 86,233), Hindi catalog 22,991 (+754 from 22,237), wallet chunk 914. Both are inside the limits, but they are not recorded, and the components were not measured. (b) Plan section 2.3 asks T7 for the row "(D-E3-12) The issuer's node issues from one idempotent pass after formation, not from inside the decision"; it is not in the E3b Deviations. (c) The backlog row "`obligation` has no method-shape fixtures" went back from E3b (set by R9 (d)) to `TBD`, with no reason, although the Hub now reads `eep.list`.
  *Failure case:* At slice close, nobody can tell whether `transaction` stayed under +15%, and the next plan does not know why the method-shape fixtures moved.
  *Fix:* Add an "E3b component sizes" table (before at `347f26e0`, after at the fix head) and the Hub numbers. Add the missing Deviation row. Give the backlog row a target and a one-line reason, or add the `eep.list` shape.
  *Status:* Fixed (34a29942). status.md has the E3b component table (before at the E3a after values, after at this run; `transaction` +4.0%) and the Hub numbers; the obligations doc has the missing D-E3-12 row; the backlog row targets E4a with its reason.

- [x] **R23 — minor.** *Where:* [eep.ts:58-65](../../../../crates/roym_web/ui/src/cards/templates/eep.ts#L58); [quote.ts:250-256](../../../../crates/roym_web/ui/src/cards/templates/quote.ts#L250).
  *Problem:* The card shows "unknown EEP version" when `data.version` is not 1. But `data.version` is the payload's chain version (1, 2, 3 … of one EEP), not the record version. The record version already chose this template through the card's `(type, version)` in `registry.ts`. So a valid later version of an EEP (a reinstatement or a split part, from E4a and E4b) will show "unknown EEP version 2" with no sentence. Separately, the quote card shows "unknown EEP version 1" when the `eep` terms have no life, which is the wrong message.
  *Failure case:* In E4a, Bob's reinstated EEP (version 2) shows no promise text in the conversation, which goes against VX-50 ("every EEP shows the standard sentence of its record version").
  *Fix:* Always show `eep-sentence-v1` in this template, which is only reached for record version 1, and keep `eep-version-line` for the chain version. In the quote card, show no life line (or a neutral word) when `expires_in_secs` is missing. Add a template test with `version: 2`.
  *Status:* Fixed (34a29942). The template always shows the sentence for record version 1, and `data.version` stays the chain version in its own line. The quote card omits the life line when the terms carry none. The template test covers a chain version 2.

- [x] **R24 — minor.** *Where:* [eep_issue.rs:490](../../../../crates/roym_transaction/src/app/eep_issue.rs#L490) and [:500](../../../../crates/roym_transaction/src/app/eep_issue.rs#L500); [sync/eep.rs:33](../../../../crates/roym_transaction/src/app/sync/eep.rs#L33); [check.rs:50](../../../../crates/roym_core/src/extension/check.rs#L50); [tests/eep.rs:499-502](../../../../crates/roym_transaction/src/app/tests/eep.rs#L499); [deal/tests/eep.rs:119](../../../../crates/roym_core/src/deal/tests/eep.rs#L119) and [:132](../../../../crates/roym_core/src/deal/tests/eep.rs#L132); [transition/tests.rs:649](../../../../crates/roym_core/src/deal/transition/tests.rs#L649).
  *Problem:* Rules and small code faults: (a) `issue_facts_for` computes `role` and then writes `let _ = role;`, the same kind of leftover R10 (c) removed in E3a; its `owner` parameter therefore only checks membership. (b) `file_eep_card` takes `_conversation` and never checks that the card came in the agreement's own conversation. (c) `check_kind_pair` replaced an exhaustive match with `_ =>`, so a new `ResourceKind` or `CommitmentKind` becomes `KindMismatch` with no compile error that asks for a decision. (d) Inline multi-segment paths in new test code: `crate::app::CardRow`, `syneroym_roym_core::conversation::Direction::Outgoing`, `crate::transaction::TimeWindow`, `crate::deal::ExtensionRef`, `crate::progress::open`/`apply`.
  *Failure case:* A later reader thinks the owner's role matters in `issue_facts_for`; a later kind is refused silently instead of being decided.
  *Fix:* (a) Drop `role` and the `owner` parameter (the caller passes the writer's DID only to get here), or use it. (b) Compare `agr.conversation` with the card's conversation, and refuse a card from another one. (c) List the refused pairs again, or list each kind in the arm. (d) Import the types and modules.
  *Status:* Fixed (34a29942). `issue_facts_for` loses the unused role and owner; the filing arm checks the card's conversation; `check_kind_pair` lists every refused pair; the new test code imports its types.

## Fix round 2 (E3b) — DeepSeek V4.1 Flash, 2026-12-11

The review file carried no round-2 findings. R20 was the one item still open,
in part (c), so this round closes it at `f440c3ce`: a parity case now makes the
owner the holder, forms the deal from the peer's quote, and files the peer's
`eep` card through the filing arm in both builds, so `obligation.receive` runs
in both. The case exposed the gate that deferred it: the arm read the progress
snapshot, which a holder that is not the quote author never opens, so it now
waits for both receipt halves instead. `6fa1b296` moves the two `eep` backup
checks into `backup/cards.rs`, because the inline arms took `backup.rs` over
the production line limit. All R14 to R24 boxes are ticked; no item was
rejected or deferred.

Targeted runs: `syneroym-roym-transaction` 326 passed, `dual_build_parity`
359 passed (1 skipped), `syneroym-roym-obligation` 51 passed,
`syneroym-roym-core eep::` 33 passed; clippy with `-D warnings` clean; nightly
fmt clean; `check-file-lengths`, `check-duplication` (6.66%) and
`check-change-docs` pass.

## Code review round 2 (E3b) — Claude Opus 5.5 (Claude Code), 2026-12-11

Reviewed `git diff 2894a940..8ccc2419`: the fix commits `4e53d5e9`,
`788ad5ce`, `34a29942`, `867eb52a`, `f440c3ce`, `6fa1b296`, `b782ca4b` and
`8ccc2419`. This round confirms R14 to R24 and checks the new code.

**CI.** Run 48755744526 at `8ccc2419` is red. Playwright E2E, Test 1/6, 3/6,
4/6 and 5/6 and the CLA check pass. Three jobs fail:

- *Lints, licenses & checks*: the Hub test `catalog.test.ts` "has no message
  that nothing uses" finds `eep-unknown-version` (R26).
- *Test 2/6*: `method_contract shapes_transaction::sync_backup_shapes` fails
  with "shape mismatch for case 'transaction_export'" on all three tries
  (R25).
- *Test 6/6*: `dual_build_parity as_listed::scenario_254_…` aborts with "has
  overflowed its stack" on all three tries (R15).

**Targeted runs** (after `mise run build:roym`; nothing skipped):

- `syneroym-roym-transaction`: 326 passed.
- `dual_build_parity eep_issue`: 2 passed.
- `syneroym-roym-core eep::`: 33 passed.
- `method_contract shapes_transaction::sync_backup_shapes`: fails locally the
  same way as in CI. The new `eep_history` section is in the export, but not
  in `transaction_export.json`.
- Hub `src/i18n/catalog.test.ts`: fails locally the same way as in CI.
- `scenario_254` passes on macOS at the default 2 MiB test stack. With a
  smaller `RUST_MIN_STACK` (1.625, 1.75 and 1.875 MiB) it overflows on this
  branch **and on `main` at 347f26e0**. So on `main` this test already had
  very little stack left. On Linux, the branch uses more than is left.
- Two temporary changes did not move the overflow on macOS at 1.5 MiB: boxing
  the `eep` arm of the card `match` in `sync.rs`, and boxing `sync_batch`,
  `answer_waiting` and `accept_waiting` in `drive_at`. So the deep frame is not
  on those paths. Both changes were reverted.

### Summary

- Confirmed fixed: R14, R16, R17, R18, R20, R21, R22, R23 and R24.
- Reopened: R15 (blocker) and R19 (minor).
- New: R25 and R26 (blocker), R27 (major), R28 and R29 (minor).
- Open now: 3 blocker, 1 major, 3 minor. **7 open.**

### What was checked and found correct

- **R14.** Bob's step calls `ensureOwnSynOrg`. Story 80 passes in CI
  (Playwright E2E, run 48755744526). The money line uses the form's own
  amount field.
- **R16.** `validate_eep_issue_entry` checks the id form, the row kind, the
  agreement, the commitment, the outcome (`sent`, `ended` or `refused`) and
  that the commitment is an `eep-issue`. `eep_history` is exported and
  imported. `backup/cards.rs` verifies the signature, the record type and
  version, and `check_payload`. `rebuild_card_data` has its `eep` arm. The
  test covers both halves.
- **R17.** A refusal stores the card as evidence, writes `refused` on a
  writer, and does not move the commitment. A fault stores no card. Both
  tests pass. (R27 is a new problem in how the fault is returned.)
- **R18.** `send_version_card` returns whether the send worked. A failed send
  writes no ledger row and moves nothing. The test sees one card after the
  retry.
- **R19 code.** `file_eep_card` refuses a card that the giver did not sign.
  `card_is_for` compares `issuer_did`. The tests are missing (see R19).
- **R20.** (a) `accept_refuses_when_can_issue_refuses`, (b) the refusal,
  fault and send-failure tests, (c) `a_holder_receives_a_peer_eep_card_in_both_builds`,
  (d) `EEP_SENTENCE_V1_TEXT` and the catalog comparison, (e) 326 in
  status.md. All pass. The filing arm now waits for both receipt halves
  (`pair_state == Complete`). This is right for a holder that did not write
  the quote.
- **R21.** `run_conversations` is gone. The pass runs only from
  `sync_direct`. The Deviation says so.
- **R22.** status.md has the E3b size table and the Hub numbers. The
  obligations doc has the `eep_history` row. The backlog row now targets E4a
  and gives its reason.
- **R23.** The `eep` template always shows the version 1 sentence, and the
  chain version on its own line. The quote card leaves out the life line when
  the terms have none. The template test covers chain version 2.
- **R24.** `issue_facts_for` has no unused role. The filing arm checks the
  conversation. `check_kind_pair` lists every refused pair. (R29 is about
  new code with the same import problem.)
- **The no-mailbox warning.** Story 80 no longer shows it. The obligations doc
  and a backlog row (target E4b) explain why: on two online nodes, the probe
  delivers the acknowledgement directly and learns nothing about the
  receiver's mailbox. The reason is correct. This drops a visible part of
  OB-69 from the slice. The owner accepted the move to E4b on 2026-12-11. It
  is not a finding.

### Findings

- [x] **R25 — blocker.** *Where:* [backup.rs:87-91](../../../../crates/roym_transaction/src/app/backup.rs#L87) (export adds `SECTION_EEP_HISTORY`); `crates/roym_web/tests/method_shapes/transaction_export.json`; CI job Test 2/6 of run 48755744526.
  *Problem:* The export now has an `eep_history` section. The stored shape `transaction_export.json` does not have it. So `method_contract shapes_transaction::sync_backup_shapes` fails.
  *Failure case:* CI Test 2/6 fails on all three tries with "shape mismatch for case 'transaction_export'". It fails locally the same way.
  *Fix:* Run the test once with `UPDATE_METHOD_SHAPES=1`. Check that the only change in `transaction_export.json` is the new `eep_history` section, and commit that file.
  *Status:* Fixed (61e339cf). `transaction_export.json` now has the `eep_history` section shape and its empty array; that is the only change. The shape test passes.

- [x] **R26 — blocker.** *Where:* [en.ftl:172](../../../../crates/roym_web/ui/src/i18n/en.ftl#L172) and [hi.ftl:165](../../../../crates/roym_web/ui/src/i18n/hi.ftl#L165) (`eep-unknown-version`); CI job Lints, licenses & checks of run 48755744526.
  *Problem:* The R23 fix removed the last two uses of `eep-unknown-version` (in `eep.ts` and `quote.ts`). The message is still in both catalogs, and no code uses it.
  *Failure case:* `catalog.test.ts` "has no message that nothing uses" fails with `expected [ 'eep-unknown-version' ] to deeply equal []`, so the lint job is red. It fails locally the same way.
  *Fix:* Delete `eep-unknown-version` from `en.ftl` and `hi.ftl`. Run the Hub tests (`npx vitest run` in `crates/roym_web/ui`).
  *Status:* Fixed (2954dbae). `eep-unknown-version` is gone from `en.ftl` and `hi.ftl`; `src/i18n/catalog.test.ts` passes 27 tests.

- [x] **R27 — major.** *Where:* [sync/eep.rs:91-93](../../../../crates/roym_transaction/src/app/sync/eep.rs#L91) (a receive fault returns `Err`); [sync.rs:147](../../../../crates/roym_transaction/src/app/sync.rs#L147) (`Err(e) => return Err(SyncError::Internal(e))`); [sync.rs:154-163](../../../../crates/roym_transaction/src/app/sync.rs#L154).
  *Problem:* When `obligation.receive` gives a transport fault or a bad reply, `file_eep_card` returns `Err`. The sync loop then returns `SyncError::Internal` at once. It does not save the cursor. It does not look at the later messages of the conversation. It does not run `confirm_own_reservations`, the issue pass, the progress tick or the event-log step. A failed sibling call for one card should hold back only that card. The loop already has an outcome for this: `Deferred` keeps the cursor before the card and still files the later ones.
  *Failure case:* `obligation` is restarting, or answers in a shape this build cannot read (`BadReply`, which does not go away by itself). Every `transaction.sync` of that conversation now fails with an internal error. No later card is filed: a fulfilment receipt, a payment card, a second EEP. The Hub's sync of the conversation shows an error, and the drive adds a warning each run. With a lasting `BadReply`, the conversation stays stuck.
  *Fix:* In `file_eep_card`, answer a transport fault or bad reply with `Ok(deferred())` before the card is stored, not with `Err`. Then the cursor stays before this card, the next sync tries it again, and the other messages are still filed. Change `a_receive_fault_leaves_no_card_and_the_next_sync_files_it` to go through `sync_direct`, with one more card after the `eep` card. Assert that the second card is filed in the first sync, and the `eep` card in the second.
  *Status:* Fixed (efc92f8a). A transport fault or bad reply answers `Ok(deferred())`, so the cursor stays before the card and the later messages file. `a_receive_fault_holds_its_card_and_still_files_the_later_one` runs through `sync_direct` with a second card: the first sync files the later card, the second files the `eep` card.

- [x] **R28 — minor.** *Where:* [app.rs:556-559](../../../../crates/roym_transaction/src/app.rs#L556) and [sync/eep.rs:84](../../../../crates/roym_transaction/src/app/sync/eep.rs#L84) (`let _ = put_bytes(host, EEP_HISTORY, …)`).
  *Problem:* The R16 fix depends on the `eep_history` row: without it, an imported `eep` card comes back unverified. Both writes drop their error. If the write fails and the card row is stored, the card is filed but the backup cannot verify it.
  *Failure case:* The `eep_history` write fails once (for example, a full disk), and the card write after it succeeds. Export and import on a new node: the card is unverified, `find_card_envelope` skips it, and the issuer's pass may sign a new version 1. This is the OB-22 case that R16 was about.
  *Fix:* Return the error with `?` in both places, before the card row is stored. Then a failed write files nothing, and the next sync or pass tries again.
  *Status:* Fixed (efc92f8a). Both `eep_history` writes return their error with `?` before the card row is stored.

- [x] **R29 — minor.** *Where:* [app.rs:556](../../../../crates/roym_transaction/src/app.rs#L556) (`syneroym_roym_core::record::RECORD_EEP`); [disclosures.rs:349-357](../../../../crates/roym_transaction/src/app/backup/disclosures.rs#L349) (the new `eep` arm of `rebuild_card_data`); [tests/eep/filing.rs:263-305](../../../../crates/roym_transaction/src/app/tests/eep/filing.rs#L263) (`std::collections::HashMap::new()`, `crate::app::backup::sections::validate_eep_issue_entry`, `crate::app::backup::import_history_section`, `crate::app::get_bytes`, `syneroym_roym_core::paging::query_all`).
  *Problem:* The new code uses inline fully qualified paths. AGENTS.md (Mandatory Import Cleanup) asks for `use` imports. The R24 status says "the new test code imports its types", but this test does not.
  *Failure case:* None at run time. The code breaks the import rule in a file that R24 already cleaned up.
  *Fix:* Import `RECORD_EEP` in `app.rs`, and `record::{self, VerifyOptions}` and `eep` in `disclosures.rs`. Import `HashMap`, the backup functions, `get_bytes`, `EEP_HISTORY` and `paging` at the top of `filing.rs`.
  *Status:* Fixed (efc92f8a). `app.rs` imports `RECORD_EEP`; `disclosures.rs` imports `eep` and `record::{self, VerifyOptions}`; the filing tests import `HashMap`, the backup helpers, `get_bytes`, `EEP_HISTORY` and `paging`.

R15 and R19 are reopened. Their new details:

- **R15.** Boxing `require_can_issue`, `eep_issue::run` and `issue_one` did not fix the overflow on Linux. On macOS the test overflows below 2 MiB on `main` too, so the problem is a deep frame that `main` already had, and this branch adds a little to it. *Fix:* find the deep path. Do not raise the stack size. Two ways to find it: run the test on Linux with `RUST_MIN_STACK` near 2 MiB under a debugger and read the backtrace; or build the native test with `-Zprint-type-sizes` and box the largest futures on the `transaction.drive` path. The native sibling-call dispatch is one candidate, because the paths in `transaction` that I boxed as a test did not change anything. Then show the test passing in CI.
- **R19.** Add the two tests the fix asked for. First: an incoming `eep` card that the holder signed about this agreement is refused ("the card is not signed by the issuer"), and the commitment does not move. Second: `card_is_for`, or the pass, does not take a stored card whose `issuer_did` is not the giver.

## Fix round 3 (E3b) — DeepSeek V4.1 Flash, 2026-12-11

R15, R19 and R25 to R29 are closed. `ea2a4b2b` moves the as-listed answer
out of the enquiry card arm and out of `drive_at`, so the card chain and the
answer chain are never on the stack together; the parity case now passes at
1.6 MiB on macOS. `efc92f8a` defers a card whose `receive` faults, returns
both `eep_history` write errors, imports the new helpers and adds the two R19
tests. `61e339cf` records the `eep_history` export shape and `2954dbae`
removes the unused `eep-unknown-version` message.

Targeted runs: `syneroym-roym-transaction` 328 passed; `dual_build_parity`
359 passed (1 skipped); `method_contract shapes_transaction::sync_backup_shapes`
1 passed; Hub `catalog.test.ts` 27 passed; clippy `-D warnings`, nightly fmt,
`check-file-lengths`, `check-duplication` (6.66%) and `check-change-docs`
pass.

## Code review round 3 (E3b) — Claude Opus 5.5 (Claude Code), 2026-12-11

Reviewed `git diff ca71c0b3..ff5932b7`: the fix commits `ea2a4b2b`,
`efc92f8a`, `61e339cf`, `2954dbae` and `ff5932b7`. This round confirms R15,
R19 and R25 to R29, and checks the new code.

**CI.** Run 48813729111 at `ff5932b7` is green: Lints, Playwright E2E, Test
1/6 to 6/6 and the CLA check pass. `scenario_254` ran and passed in Test 3/6.
One test was flaky in Test 2/6: `intent::scenario_296_quote_from_offering_holds_only_the_currency_commitment`
failed once and passed on the retry. The two builds gave `expires_at_secs`
one second apart, so it is a race on the wall clock. This branch does not
change `intent.rs` or `as_listed.rs`, so it is not this slice's fault. It
is not a finding here. The slice close should fix it or add a backlog row,
as E1's close did for the same race in `variants.rs`.

**Targeted runs** (after `mise run build:roym`; nothing skipped):

- `syneroym-roym-transaction`: 328 passed.
- `method_contract shapes_transaction`: 4 passed.
- `dual_build_parity`: 359 passed, 1 skipped (the same as the fix round).
- `scenario_254` with `RUST_MIN_STACK`: passes at 2 MiB and 1.5 MiB, and
  overflows at 1 MiB. In round 2 it overflowed at 1.875 MiB. So it now has
  about 0.5 MiB of headroom.
- Hub: `TZ=UTC vitest run` (the package's `test` script) passes 1,049 tests
  in 103 files. Without `TZ=UTC`, 9 tests fail on a machine in another time
  zone. That is the test setup, not this branch.
- A temporary test (reverted) proves R30: an `eep` card that names an
  agreement this node does not hold is still deferred 30 days after it was
  signed.

### Summary

- Confirmed fixed: R15, R19, R25, R26, R27, R28 and R29.
- New: R30 (major) and R31 (minor).
- Open now: 0 blocker, 1 major, 1 minor. **2 open.**

### What was checked and found correct

- **R15.** The as-listed answer no longer runs inside the enquiry card arm.
  `transaction.sync` answers the conversation's waiting taps after its card
  loop (`answer_waiting_in`). `transaction.drive` answers and accepts after
  its boxed `drive_at` has returned. Both callers of `sync_direct` (the
  `sync` method and the drive) answer afterwards, so no tap is left
  unanswered. The test passes in CI and locally with smaller stacks. No
  stack size was raised.
- **R19.** `a_card_the_holder_signed_about_the_agreement_is_refused` goes
  through `file_incoming_card` and checks the refusal reason.
  `the_pass_ignores_a_stored_card_whose_issuer_is_not_the_giver` checks that
  the pass signs its own version.
- **R25.** The only change in `transaction_export.json` is the `eep_history`
  section and its empty array.
- **R26.** `eep-unknown-version` is gone from both catalogs, and no code uses
  it.
- **R27.** A transport fault or bad reply now answers `deferred`. The test
  goes through `sync_direct` with a later card, and the later card is filed
  in the first sync. (R30 is about how long the deferral lasts.)
- **R28.** Both `eep_history` writes return their error before the card row
  is written.
- **R29.** `app.rs`, `disclosures.rs` and `tests/eep/filing.rs` use imports.

### Findings

- [x] **R30 — major.** *Where:* [sync/eep.rs:56-58](../../../../crates/roym_transaction/src/app/sync/eep.rs#L56) (agreement missing), [:75-78](../../../../crates/roym_transaction/src/app/sync/eep.rs#L75) (receipt pair not complete), [:92-95](../../../../crates/roym_transaction/src/app/sync/eep.rs#L92) (`receive` fault); compare [receipts.rs:23-41](../../../../crates/roym_transaction/src/app/sync/receipts.rs#L23) (`defer_or_refuse`, which stops after `MAX_DEFER_SECS`).
  *Problem:* The `eep` arm defers a card in three cases, and none of them has a time limit. A deferred card holds the sync cursor just before it. So every later sync reads again from that card, and reads at most `SYNC_WINDOW` (500) messages. The receipt arms limit a deferral to `MAX_DEFER_SECS` (7 days) and then refuse the card. The `eep` arm does not. The first case can be caused by the other party: any well-signed version 1 `eep` record whose cause names an agreement id this node does not hold is deferred for ever. (I missed this case in round 1. The third case comes from my own R27 fix text, which did not give a limit.)
  *Failure case:* The peer sends one `eep` card that names a made-up agreement id. It stays deferred for ever: a temporary test saw it still deferred 30 days after it was signed. Each sync of the conversation reads again from that card. After 500 more messages, the window never reaches the newer ones, so no newer card in that conversation is ever filed: no quote, receipt, payment or EEP. The same happens without a bad peer if `obligation.receive` keeps answering a bad reply.
  *Fix:* For the first two cases, use `receipts::defer_or_refuse` with the envelope's `issued_at_secs`, so the card is refused after `MAX_DEFER_SECS`. For a `receive` fault, do not defer at all: store the card as verified evidence and do not move the commitment. The holder's issue pass already finds a stored verified card and calls `receive` again (`issue_one`, the path where the owner does not give). On success it moves the commitment when the owner is the writer. Add a test for each case: a card naming an unknown agreement is refused after `MAX_DEFER_SECS`, and after a `receive` fault the next `eep_issue::run` calls `receive` again and moves the commitment.
  *Status:* Fixed (f1a031cc). The missing-agreement and not-yet-formed cases use `receipts::defer_or_refuse` with the envelope's `issued_at_secs`, so the card is refused after `MAX_DEFER_SECS`. A `receive` fault stores the card as verified evidence and does not move the commitment; the holder's issue pass finds it, calls `receive` again and moves the commitment on success. `an_eep_card_for_an_unknown_agreement_is_refused_after_the_deferral_window` and `a_receive_fault_stores_the_card_and_the_next_pass_moves_the_commitment` prove both. The R27 case now expects the card stored, not deferred.

- [x] **R31 — minor.** *Where:* [system-architecture.md:1170](../../../system-architecture.md#L1170) (the list of `transaction`'s collections).
  *Problem:* The architecture doc lists every collection that `transaction` keeps, but not the new `eep_history`. So the living doc is incomplete after this change (AGENTS.md, Mandatory Living-Docs Close-out).
  *Failure case:* A developer reading the doc does not learn that a backup carries the `eep` card envelopes, or why an imported `eep` card is verified.
  *Fix:* Add `eep_history` to the list, with one short clause: the envelope of every `eep` card the node filed, which an import uses to verify the card. Add the file to the obligations change doc's `living-docs-touched` list.
  *Status:* Fixed (35937a05). The `transaction` state list names `eep_history`, with one clause on what its rows carry. `docs/system-architecture.md` is already in the obligations change doc's `living-docs-touched` list.

## Fix round 4 (E3b) — DeepSeek V4.1 Flash, 2026-12-11

R30 and R31 are closed. `f1a031cc` bounds the two structural deferrals with
`receipts::defer_or_refuse`, so a card that names no agreement or an
agreement not yet formed is refused after `MAX_DEFER_SECS`. A `receive`
fault now stores the card as verified evidence; the holder's issue pass
calls `receive` again and moves the commitment on success. `35937a05`
names `eep_history` in the architecture doc's transaction state list.

Targeted runs: `syneroym-roym-transaction` 330 passed (the two new cases
included); `dual_build_parity` 359 passed (1 skipped); clippy
`-D warnings`, nightly fmt, `check-file-lengths`, `check-duplication`
(6.66%) and `check-change-docs` pass.

## Code review round 4 (E3b) — Claude Opus 5.5 (Claude Code), 2026-12-12

Reviewed `git diff f710aea1..1a842700`: the fix commits `f1a031cc`,
`35937a05` and `1a842700`. This round confirms R30 and R31.

**CI.** Run 48831617099 at `1a842700` is green: Lints, Playwright E2E, Test
1/6 to 6/6 and the CLA check pass. No test needed a retry in this run.

**Targeted runs** (after `mise run build:roym`; nothing skipped):
`syneroym-roym-transaction` 330 passed; `dual_build_parity eep_issue` 2
passed; `cargo clippy -p syneroym-roym-transaction --all-targets -- -D
warnings` is clean.

### Summary

- Confirmed fixed: R30 and R31.
- New: none.
- Open now: 0 blocker, 0 major, 0 minor. **0 open.**

### What was checked and found correct

- **R30.** A card that names an agreement this node does not hold, and a card
  for an agreement that is not yet formed here, now go through
  `receipts::defer_or_refuse`. It uses the envelope's `issued_at_secs`, so the
  card is refused after `MAX_DEFER_SECS`, the same limit as the receipt
  arms. A `receive` fault no longer defers. It stores the card as verified
  evidence and does not move the commitment. The holder's issue pass then
  finds the stored card, calls `receive` again, and moves the commitment
  when the owner is the writer. The `eep` arm has no deferral left without a
  limit. The tests cover each case: refusal after the window, with its
  reason; the fault stores the card and the later card is filed in the same
  sync; the next pass calls `receive` again and moves the commitment to
  `issued`, with ledger value `sent`.
- **The 7-day limit for an agreement that is not formed here.** The `eep` card
  comes after the receipt cards in the conversation. So a holder that was
  offline files the receipts first, in the same sync, and the pair is
  complete before the `eep` card is reached. The limit refuses a card only
  when the receipts themselves never arrive. That is the same rule the
  receipt arms use.
- **R31.** The architecture doc lists `eep_history` and says what its rows
  carry. `docs/system-architecture.md` is already in the obligations change
  doc's `living-docs-touched` list.

Still for the slice close: the flaky `intent::scenario_296` from round 3
(a race on the wall clock in a test this branch does not touch) did not
repeat in this run. It still needs a fix or a backlog row.
