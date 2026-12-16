# M08E: EEPs between two parties

*Reader: developers who build this sub-milestone, and the project owner.*

**Status: done (2026-12-15). The plan was refreshed against `main` at `02b2f449`, and all slices E0 to E5 are merged (E4c merged at `09dd411c` in [PR #434](https://github.com/syneroym/syneroym/pull/434), E5 merged at `ea4e1576` in [PR #435](https://github.com/syneroym/syneroym/pull/435)).** Progress is in [status.md](status.md). Milestone overview and order: [M08-overview.md](../M08-overview.md).

## Goal

Earnest effort promises (EEPs) between an issuer and one holder: issue, redemption, decline, set-off, split and expiry. An EEP is a signed promise by its issuer to make an earnest effort to accept it against the issuer's own offerings, at a face value. The person who holds it is the holder. Transfer to a third person comes later, in [M08H](../M08H-eep-transfer/task.md), after discovery and reputation. There is no legal gate (owner decision, 2026-10-26). Features that present EEPs as investments stay out.

Two platform changes come first, because EEP evidence needs them:

- A key revocation gets a time from which it counts (`effective_from_secs`) and a reason (`retired` or `compromised`). Today a revoked key would fail every record it ever signed.
- The mailbox signs its `stored` receipt. With a deposit proof, a holder can then show that a mailbox stored its demand for the issuer at a given time.

Terms: **EEP**, **issuer**, **holder**, **version**, **claim**, **demand**, **decline**, **set-off**, **split** and **obligation address** are defined in the [obligations](../../changes/roym-obligations/change.md) change doc, section "Terms". **Mailbox**, **master DID** and **instance DID** are in [TERMINOLOGY.md](../../../TERMINOLOGY.md).

**Demo** (owner confirmed, 2026-12-07, section 6, question 3; changed 2026-12-12)**:** a new story `demo/80-roym-eeps.spec.ts`. Alice has an active offering. She buys from Bob and pays part of the price with an EEP she issues. Both Hubs show the EEP in the wallet, with the standard sentence. Later Bob redeems it: first inside their conversation, then with a demand that Alice answers with a quote, with both nodes online (the offline path is proven by the substrate tests, not the demo). E3 starts the story, E4a and E4b extend it.

## Change docs

Read them first. Each slice below names the change docs it builds part of.

| Change doc | Status | Criteria built here |
| --- | --- | --- |
| [roym-obligations](../../changes/roym-obligations/change.md) | done (M08E, refreshed in E0 and audited in E5). Every open question decided. | `OB-1` to `OB-71` |
| [roym-value-exchange](../../changes/roym-value-exchange/change.md) (overview) | draft | `VX-13` to `VX-24`, `VX-49`, `VX-50`; the EEP parts of `VX-45` (EEP events in the log) and `VX-46` (the statement's EEP section). VX-15 holds only for an issuer with a mailbox (obligations doc, Deviations). |
| [roym-agreements](../../changes/roym-agreements/change.md) | done (M08C) | `AG-24` and `AG-25` (as `OB-12`, `OB-13`, `OB-37`, `OB-38`); the EEP kinds of `AG-2`, `AG-4` and `AG-6` (as `OB-16`); the EEP section of `AG-30` (as `OB-35`). `AG-26` is M08H. The obligations doc lists the agreement rules it changes (cancel rule, reason codes, `commitment-failure` signer, card count). |
| [service-mailbox](../../changes/service-mailbox/change.md) | done (M06D) | None of its own. E2a and E2b change what it built: the signed `stored` receipt, sealing from a seed, two `enqueue` options, the deposit status read, `invocation.delivery()`. E3 changes `D-C6-5` (`mailbox_methods` with no mailbox). Each slice records these in the obligations doc's Deviations, and the close-out updates the mailbox doc. |

The obligations doc is the module doc for this sub-milestone. E0 refreshes it and closes its open questions before the first slice plan (session strategy, section 4A).

## 1. Shared parts

| # | Shared part | Used by | Built in |
| --- | --- | --- | --- |
| W1 | **Revocation entry and time rule.** `RevokedKey { key, revoked_at_secs, effective_from_secs, reason }` in the master anchor; `RevocationSource::check_key(master, key)` in `signed_record`; the `retired` and `compromised` rules; the countersign rule. | Every EEP record check (E3 to E4c) | E1 |
| W2 | **Anchor read for a guest.** One host function that returns the revoked-key entries of a master DID, with a short cache, through the dual-build shim and the shared `TestHost`. | `obligation`'s revocation source (E3) | E1 |
| W3 | **Signed `stored` receipt and deposit proof.** `StoredStatement`, `MailboxProof`, the seeded random source for `hpke` (through `hpke::rand_core`), `DepositProof`, and `verify_message` in `mailbox_format`. The generic proof has no `binding` field; the caller verifies the receiver record and passes its facts. | Acknowledgements (E3), demands and their evidence (E4b) | E2a |
| W4 | **Send path for queued calls.** The "deposit first" and "retry until" `enqueue` options, and the deposit status read with `receiver_mailbox`. | `obligation.drive` (E3 on) | E2b |
| W5 | **Stored time for the receiver.** `invocation.delivery()`: the mailbox and the stored time of a call delivered from a mailbox. | The demand checks `eep-expired` and `demand-late` (E4b) | E2b |
| W6 | **EEP types in `roym_core`.** `EepPayload` and its `Cause`, the derived EEP id, the record types, the `eep` card, the EEP resource and commitment kinds with their transition tables. | E3 to E4c | E3 (the `eep` and `eep-acknowledgement` records, `eep-issue` and both tables); E4b (the other four record types: `eep-demand`, `eep-decline`, `eep-split-request`, `eep-holdings-request`); E4a (`eep-return` on the deal path) |
| W7 | **The `obligation` service.** A new crate `crates/roym_obligation` (package `syneroym-roym-obligation`), deployed `public`, with the wire table of five methods and `obligation.drive` on a 60-second wake. | E3 to E4c | E3 |

**Component size limit.** The M08B rule stays (see [M08B task.md](../M08B-language-and-structure/task.md), section 1). Each slice that changes a `roym_*` crate reports the size of every Roym component for `wasm32-wasip2`, before and after, from one build folder. A component with no new record code may grow by at most 40 KB. A component with new record code may grow by at most 15%. Over a limit, stop and tell the owner. The start values are the "after" column of M08D's D5a table (for example `transaction` 2,976,146 bytes, `catalog` 1,629,282 bytes). `obligation` is a new component: E3 measures and reports it, and from then on the 15% and 40 KB rules apply to it. The main risk is `transaction`, which gains the EEP kinds in E3 and E4a. The owner accepted one exception on 2026-12-13: `obligation` after E4b part 1 may reach 1,652,342 bytes (+60% of E4a's 1,032,714). The new record rows, the demand and decline paths, the evidence check and their serde paths are the measured cause; boxing the dispatch future was tried and made the component larger. The owner accepted a second exception on 2026-12-14: `obligation` after E4b part 2 may reach 1,817,034 bytes (+12.2% over part 1). The split, holdings, catch-up and fork code are the measured cause; the largest functions are the dispatch future (172,688 bytes), `drive` (61,255), `backup::import` (18,437), `receive_split` (14,436), `demand::send` (13,508) and `evidence::check_record` (10,666), plus their `serde_json` paths. The owner accepted a third exception on 2026-12-14, adjusted +169 bytes for code review fixes on 2026-12-15: `obligation` after E4c may reach 2,115,018 bytes (+297,984 bytes / +16.4% over E4b part 2, 25,429 bytes over the +15% limit of 2,089,589). The dispatch future (200,080 bytes core), `drive` (61,918), the reader and log methods, limits, `statement-part`, `cleanup`, `cleanup_errors`, `max_minor` key check, and their `serde_json` paths are the measured cause.

**Hub size limit.** As in M08D: the Hub main script (`gzip -9`) grows by at most +5 KB per slice, and the Hindi catalog by at most +1 KB per PR. The wallet screen is a lazy chunk, as the Shop tab is.

**Parity runs need a fresh WASM build.** Every slice that changes a `roym_*` crate runs `mise run build:roym` before it trusts a parity run.

## 2. Facts checked in the code for this plan

Checked on `main` at `02b2f449` (2026-12-07). The obligations doc checked its facts at `933fb399` (2026-11-26). Each item confirms or corrects a line of that doc's "Facts checked in the code".

**Still true**

- `MasterAnchorPayload.revoked_keys` is a `Vec<String>` (`crates/core/src/dht_registry/master_anchor.rs:27`). `RevocationSource` has only `check_did(did)`, and `RevocationSet` is one flat set (`crates/signed_record/src/verify.rs:13`, `:31`). Every Roym caller uses `EmptyRevocations`.
- `Receipt::Stored` holds only a time (`crates/mailbox_format/src/receipt.rs:117`). `MAX_SEALED_BYTES` is 64 KiB and `OPEN_MAX_TTL_SECS` is 7 days (`crates/mailbox_format/src/lib.rs`).
- The `invocation` WIT has only `caller()` (`crates/wit_interfaces/wit/invocation/`). No WIT interface reads a master anchor.
- The compiler still refuses `mailbox_methods` with no mailbox (`check_mailbox_methods`, `crates/app_orchestration/src/compiler.rs:169`; its test is `compiler/tests/member_settings.rs:141`).
- The outbox attempt budget is 54 attempts with a 900-second backoff cap (`crates/core/src/config/roles.rs:130`, `:137`).
- The Roym app has seven services (`services::ALL`, `crates/roym_core/src/services.rs:27`). `transaction` depends on `conversation`, `scheduling` and `catalog`; `web` depends on the other six (`crates/roym_core/app/roym.toml`). There is no `obligation` crate.
- The card table has ten types (`CARD_TYPES`, `crates/roym_core/src/card.rs:11`). `ResourceKind` has `service-in-slot`, `goods-or-service` and `currency`; `CommitmentKind` has `fulfilment` and `currency`. `Commitment.eep` exists and the validator refuses any value but `null` (`DealError::EepField`, `crates/roym_core/src/deal.rs:175`, `:363`).
- The statement's EEP section is `EepSection::NotAvailable` (`crates/roym_core/src/statement.rs:101`, `:188`).
- `AppDataLayer::create` takes at most 200 rows (`MAX_BATCH_SIZE`, `crates/data_db/src/sqlite.rs:25`).
- `roymctl identity revoke-key` and `RegistryClient::revoke_key` (`crates/core/src/dht_registry/client.rs:553`) write a revocation. The supervisor's `revoke-instance` is in `crates/wit_interfaces/wit/supervisor/supervisor.wit:243`.

**Changed since the obligations doc was written**

- **M08D renamed listings to intents.** `ListingPayload` in `listing.rs` is now `IntentPayload` in `crates/roym_core/src/intent.rs`, and it carries `conversation_address` (`:204`). `PaymentTerms` is now `Price` and the `accepts` list (`crates/roym_core/src/intent/price.rs`); `PaymentModel` keeps its four models. The doc's demand record still has `listing_id` and `listing_record`, and its text says "active listing" where the code now has an active offering (an intent of kind `offer`). E0 fixes these names (backlog row in section 7). Fixed in E0.
- **`Answers`** has `Enquiry { record_id }` and `Want { intent_id, record_id }` (`deal.rs:197`). E4b adds `Demand`.
- **`catalog` has a wire table since M08D D2** (`crates/roym_catalog/src/api.rs:35`). The doc says `directory` has the only one, and that `obligation` is the second. `obligation` is the third. Fixed in E0.
- **An offering can say "I accept EEPs", with no data.** `AcceptEntry::Eep` (`intent/price.rs:45`) and a want's `GiveEntry::Eep` (`intent/want.rs:55`) carry no issuer and no amount. Agree as listed never builds an EEP commitment (`as_listed.rs` sets `eep: None`). The obligations doc does not say how this flag relates to an EEP commitment (section 6, question 2).
- **`hpke` is 0.15.2 in `Cargo.lock`, not 0.15.1.** `single_shot_seal_with_rng` is still there and still takes a `rand_core` 0.10 source (0.10.1 is in the lock). The new `danger` module has only streaming encryption, so the doc's point holds: a seeded random source is the only public way to seal the same bytes again. Fixed in E0.
- **The Hub has no key revoke action.** Its "revoke" screens withdraw membership credentials, not keys. OB-61 asks "the Hub's revoke action" to require `effective_from_secs` for `compromised` (section 6, question 4). Fixed in E0.
- **The outline said "E3 needs E0, E1, M08C".** E3 also needs E2b: OB-51 (the service copies deposit proofs), OB-69 (the no-mailbox warning reads `receiver_mailbox`) and the "deposit first" acknowledgements all use the deposit status read.

**Other facts**

- Demo stories 10 to 70 exist (`crates/substrate/tests/e2e/demo/`). The newest ADR is 0031.

## 3. Slices

Every slice is one PR that passes `mise run verify`. Sizes are S, M and L, as in M08C and M08D. The outline had one E2 and one E4. E2 is split into E2a (pure formats, no WIT) and E2b (router and WIT), because the obligations doc calls E2 its largest part and the cut is clean. E4 is split into three, because it held three separate features: redemption inside an agreement, requests over the wire, and the totals and logs.

### E0 — Obligations change doc refresh (docs only, M)

- Fix the code facts that section 2 lists as changed, in the doc's "Facts checked in the code" and wherever the design text uses them: the intent names (`intent_id`, `intent_record`, "active offering"), the wire tables, `hpke` 0.15.2.
- Record the owner's answers to section 6 in the doc: the remaining open questions (question 1), the EEP flag in `accepts` and `gives` (question 2), and OB-61's Hub part (question 4).
- Change the Tasks section to the slices of this plan (E2a, E2b, E4a, E4b, E4c) and the OB rows each one builds.
- A different tool than the author checks the changed text (a confirm round in [review.md](../../changes/roym-obligations/review.md)).
- Demo: none (docs only).

Change docs: roym-obligations.

**E0 result (2026-12-08):** done in [PR #421](https://github.com/syneroym/syneroym/pull/421), merged as `5f652a78`. The obligations doc uses the intent names, every open question OQ 1 to OQ 22 is decided, the Tasks list matches section 3, the backlog row is in "Recently resolved", and the confirm round closed with 0 open. No code changed beyond the `serde_json` lock bump for RUSTSEC-2026-0649. Evidence: [status.md](status.md), [slice E0 review](slice-e0-review.md) (0 open) and the E0 exit criteria in the [plan](slice-e0-implementation-plan.md).

### E1 — Revocations with a time and a reason (L)

- W1 and W2. Each `revoked_keys` entry becomes `RevokedKey`. Every reader and writer changes in place: the auth service, the mailbox caller check, the UCAN edge check, `RegistryClient::revoke_key` and `roymctl identity revoke-key`, the supervisor's `revoke-instance` (as `retired`), and `mailbox/test_support.rs`. The live-key readers still refuse a listed key at once (OB-50).
- The time rule and the countersign rule go into `signed_record`, so every caller gets them. Only `obligation` passes a revocation source in M08E.
- The plan measures how many entries fit in the master anchor's pkarr record, and says what happens past that.
- The anchor read host function, with its WIT, the dual-build shim and a setter on the shared `TestHost`. Its service test through `obligation` (OB-4) runs in E3.
- Criteria: OB-1 to OB-3, OB-50, OB-61; the host function part of OB-4; VX-22 (rule only).
- Demo: none. The only visible change is a new `roymctl identity revoke-key` option; the plan adds it to the developer guide.

Change docs: roym-obligations, roym-value-exchange (VX-22).

**E1 result (2026-12-08):** implemented in [PR #423](https://github.com/syneroym/syneroym/pull/423) on `feat/m08e-e1-revocation-time-reason`, CI green at `3ebaa594`. A master anchor entry is now `RevokedKey` (key, `revoked_at_secs`, `effective_from_secs`, `retired` or `compromised`), the live-key readers keep "refused at once", and the record verifier applies the time and countersign rules. `roymctl identity revoke-key` takes `--reason` (required) and `--effective-from`. A new `syneroym:signing/revocations` host function reads a master's entries through both builds and `TestHost`. The measured limit is 7 entries in the longest form. No Roym service passes a revocation source yet, so no Roym record verifies differently. Component growth is between 0 and +1,728 bytes, under the +40 KB limit for every component. The full `mise run verify` passed at close (all 16 gates); test counts and the gate summary are in [status.md](status.md).

### E2a — Signed `stored` receipt and deposit proof (M)

- W3. The mailbox signs every `stored` receipt (`StoredStatement`). A repeated deposit returns the same signed receipt.
- The seeded random source for `hpke`: a small generator over HKDF-SHA256 in `mailbox_format`, which names the `rand_core` 0.10 traits through `hpke`'s own re-export, and a known-answer test. Sealing from a seed.
- `DepositProof` and its check, and `verify_message` (the receiver's whole open check as one pure function).
- No WIT and no router change. The router does not use the seed yet.
- Criteria: OB-5; OB-6 (unit part); OB-56; VX-49. OB-55 and the record parts of OB-6 are E4b's.
- Demo: none (no screen or command).

Change docs: roym-obligations, roym-value-exchange (VX-49), service-mailbox (Deviations).

**E2a result (2026-12-09):** done in [PR #424](https://github.com/syneroym/syneroym/pull/424) on `feat/m08e-e2a-signed-stored-receipt`, CI green at `fd6583d6`. The mailbox signs every `stored` receipt with its node key, a seeded seal rebuilds the same sealed bytes, and `DepositProof::check` runs the re-seal, the stored receipt, the receiver's open check at the stored time, the call, the sender key and the final receipt's key. Code review closed with 0 open. Targeted tests: `syneroym-mailbox-format` 123, `syneroym-mailbox` 147, `syneroym-router` 545, `syneroym-core` 214, `mailbox_service_e2e` 7. Every CI job passes. Details are in [status.md](status.md) and [slice-e2a-review.md](slice-e2a-review.md).

### E2b — Send path and stored time (L)

- W4 and W5. The `enqueue` options "deposit first" (seals from a seed and keeps the proof) and "retry until". The deposit status read, with `receiver_mailbox` (`none` or `unknown` kept apart). The router keeps every deposit's proof for the life of the outbox row plus 14 days.
- `invocation.delivery()`: the WIT, the puller, the dual-build shim's `AppInvocation`, `roym_core::admit::delivery`, and a setter on the shared `TestHost`.
- Criteria: OB-63; the host-function test of OB-51; the router test of OB-68 ("retry until"); the router test of OB-69 (a failed lookup gives `unknown`).
- Demo: none (no screen or command).

Change docs: roym-obligations, service-mailbox (Deviations).

**E2b result (2026-12-10):** implemented in [PR #425](https://github.com/syneroym/syneroym/pull/425) on `feat/m08e-e2b-send-path-stored-time`. A guest can queue a tracked call (`enqueue-tracked`) with "deposit first" and "retry until", read its state, `receiver_mailbox` and kept deposit proofs (`queued-status`), and a call delivered from a mailbox tells the receiving service the mailbox and the stored time (`invocation.delivery`). Code review closed with 0 open. Components grew by at most +16 bytes, under the +40 KB limit. `mise run verify` passed on 2026-12-10 with all 16 gates (nextest 6,121 run, 6,121 passed, 6 skipped; doctests 2 passed; Playwright 17 passed); the doc-only close edits after it re-passed `check-change-docs` and `check-file-lengths`. Targeted tests: `syneroym-router` 594, `syneroym-async-queue` 111, `mailbox_tracked_e2e` 1, parity `dual_build_parity` 63. Details are in [status.md](status.md) and [slice-e2b-review.md](slice-e2b-review.md).

### E3a — The `obligation` service and issue (L)

- The eighth Roym service, deployed `public`, with a mailbox when the operator gives one. `web` depends on it.
- The compiler and the supervisor's plan check accept `mailbox_methods` with no mailbox, and `roymctl app deploy` warns (OB-67).
- `invocation.service-id`, the host function that tells a guest its own service id, which every EEP version's `issuer_address` needs.
- The EEP record (`eep` and `eep-acknowledgement`) and its derived id, the unique insert on `(eep_id, version)`, expiry, the revocation source from W2.
- Issue as local methods: `can-issue`, `issue`, `receive`, the holder's acknowledgement, and the local `catalog` method `intent.offered-currencies`.
- The wire table with all five entries. `acknowledge` and `deliver` are built. `demand`, `split` and `holdings` answer `not-built` until E4b (OB-60). The per-caller slot limit, the junk counter and the counter cleanup.
- `obligation.drive`, `eep.get`, `eep.list`, `eep.verify`, and `obligation.export` and `.import` with the backup section, `export_started_at_secs` and the `restore:` row.
- Criteria: OB-4 (service test), OB-7 to OB-11 (the record shows `expired`), OB-12 and OB-13 (the service part), OB-14 (the service part), OB-15 (the service part), OB-22 (the obligation side of the version-1 case), OB-31, OB-43, OB-48, OB-51 (service test), OB-57, OB-60, OB-64, OB-65, OB-67, the wallet-row part of OB-69, OB-71 (the record part); VX-13, VX-14, VX-21, VX-50 (the record part); AG-24, AG-25 (the issuer-side service part).
- Demo: none. E3a adds the service and its methods; story 80 comes with E3b.

Change docs: roym-obligations, roym-value-exchange, roym-agreements (AG-24, AG-25), service-mailbox (`D-C6-5` deviation).

**E3a result (2026-12-10):** merged in [PR #426](https://github.com/syneroym/syneroym/pull/426) as `347f26e0`. Adds the eighth Roym service `obligation` (deployed `public`, optional mailbox, 60-second wake), `invocation.service-id`, `eep` and `eep-acknowledgement` records, local `issue`/`receive`/`can-issue` (with `catalog.intent.offered-currencies`), five-method `VerifiedOnly` wire table (`acknowledge` and `deliver` built, three `not-built`), slot and junk limits, drive with proof copy and `mailbox_of:`, `eep.get`/`list`/`verify`, backup with `restore:` row, and `roymctl app deploy` warning without a mailbox. Details are in [status.md](status.md) and [slice-e3-review.md](slice-e3-review.md).

### E3b — Issue in a deal, the card and the Hub (L)

- `ResourceKind::Eep`, `CommitmentKind::EepIssue` and `EepReturn` with their tables, the `eep` commitment field and the validator, the `eep` card, and the presentation check.
- `transaction`'s calls to `obligation.can-issue`, `issue` and `receive`, the idempotent issue pass, the filing arm, and the `eep-version` event.
- The Hub: the wallet screen, the `eep` card, the EEP line in the quote form with the "transferable" choice, and the state words.
- Criteria: OB-14 (the deal part), OB-15 (two-node), OB-16, OB-22 (the transaction side), OB-36, OB-37, OB-38, OB-69 (the Hub part), OB-71 (the commitment and Hub parts); VX-13, VX-14, VX-21, VX-50 (the Hub parts); the EEP kinds of AG-2, AG-4 and AG-6.
- Demo: story 80 starts (Alice pays part with an EEP she issues; both wallets show it).

Change docs: roym-obligations, roym-value-exchange, roym-agreements.

**E3b result (2026-12-12):** implemented in [PR #430](https://github.com/syneroym/syneroym/pull/430) on `feat/m08e-e3b-obligation-issue`. Adds `ResourceKind::Eep`, `CommitmentKind::EepIssue` and `EepReturn` with their transition tables, the `eep` field and validator, `transaction`'s `can-issue` signing gate, idempotent issue pass, filing arm and `eep_history` backup section, `eep-version` progress and event-log mapping, the Hub wallet, `eep` card and quote-form line with Hindi strings, and demo story 80 (no-mailbox warning on online nodes moved to E4b). Code review closed in 4 rounds with 0 open; CI green across all jobs (6,255 nextest, 1,049 Hub UI, 104 Playwright including story 80). Details are in [status.md](status.md) and [slice-e3-review.md](slice-e3-review.md).

### E4a — Redemption inside an agreement (L)

- The claim with claim rounds (`claim`, `claim-confirm`, `claim-release`), `held-check`, the `eep-return` kind on the deal path, and the `commitment-failure` with `eep-claimed`.
- Resolving a return (close, or reinstate under option A of the doc's question 3), the issuer's last-resort resolution, and the in-agreement records after a restore.
- Partial redemption with a change EEP, set-off, and the narrow `agreement.cancel` rule.
- The Hub: "redeem" in the conversation, and the closed or reinstated state in the wallet.
- Criteria: OB-11 (a claim of an expired EEP is refused, and a claim taken before the expiry still resolves after it), OB-20 to OB-22 (OB-22 without the version-1 case), OB-24, OB-39 to OB-41, OB-45, OB-46, OB-52, OB-62; VX-17, VX-20.
- Demo: story 80 grows (Bob redeems inside the conversation; the EEP is closed).

Change docs: roym-obligations, roym-value-exchange, roym-agreements (Deviations).

**E4a result (2026-12-12):** implemented in [PR #431](https://github.com/syneroym/syneroym/pull/431) on `feat/m08e-e4a-redemption-in-agreement`. Adds claim rounds (`claim`, `claim-confirm`, `claim-release`, `open_claims` index), `held-check`, `eep-return` on the deal path (`HoldDeal`, `ReleaseWhy`, `hold_owner`, signing gates before holds, `commitment-failure` with `eep-claimed`, track end, narrow `agreement.cancel` rule), `resolve-return` and the resolve pass (close, reinstate under option A, last-resort tick, set-off, partial redemption with a change EEP), the Hub quote form's "EEP back" line and change suggestion, wallet cause words, and demo story 80's redemption steps. Code review closed in 4 rounds with 0 open. Details are in [status.md](status.md) and [slice-e4a-review.md](slice-e4a-review.md).

### E4b — Requests over the wire (L)

- The handlers of `demand`, `split` and `holdings`. The automatic checks and coded declines, a person's decline, the quote that answers a demand (`Answers::Demand`), and the "no answer" levels from the deposit status read.
- Split inside its limits, holdings requests, catch-up after a known restore, and forks.
- The node-wide junk limit, the per-holder holdings limit, and the cap on coded declines.
- Under Q2 (a), this slice also builds OB-55, the record parts of OB-6's unit test (the record, binding, version and 24-hour rules), the guest route for step 1 of the deposit proof check, and the `Countersign` constructor for a checked deposit proof (it must live in `signed_record`, because the fields are private; report the component sizes). The pkarr timestamp is in microseconds: divide it by 1,000,000 before passing `signed_at_secs`.
- The Hub: the demand screen and its states, the decline with an optional reason, and the split request.
- Criteria: OB-6 (three-node), OB-11 (split refused, demand declined), OB-17 to OB-19, OB-23, OB-25, OB-28 to OB-30, OB-32, OB-33, OB-42, OB-44, OB-47, OB-49, OB-53, OB-54, OB-58, OB-59, OB-68 (two-node), the demand-screen part of OB-69, OB-70; VX-15, VX-16, VX-18, VX-23, VX-24.
- Demo: story 80 grows (Bob sends a demand from Alice's offering page; Alice answers with a quote; both nodes stay online, section 6, question 3).

Change docs: roym-obligations, roym-value-exchange.

**E4b result (2026-12-14):** built in two PRs. Part 1 (the demand) merged as [PR #432](https://github.com/syneroym/syneroym/pull/432) (`020d60e1`); part 2 (split, holdings, catch-up and forks) in [PR #433](https://github.com/syneroym/syneroym/pull/433). A holder can now send a signed demand to an issuer's obligation address, with no conversation, and the issuer answers with a quote or a signed decline; the holder's wallet shows the request, its state and the "no answer" evidence level. A wire refusal reaches the sender as a failed call, not a delivery. A third party can check a deposit proof for a record through one new host function, and a split, a holdings request, catch-up after a known restore and fork detection are built. `obligation` grew to 1,817,034 bytes, under the owner-accepted part 2 ceiling. All review items are closed (0 open), the exit criteria are met, and `mise run verify` passed on 2026-12-14. Details are in [status.md](status.md) and [slice-e4b-review.md](slice-e4b-review.md).

### E4c — Limits, totals, event log and statement (M)

- The per-issuer limit and its warning, and the stated outstanding total.
- `obligation`'s own event log (`eeplog.list`, `eeplog.rebuild`), with no entry for a coded decline, and the cleanup of old demand and decline rows.
- `obligation.statement-part`, so the statement's EEP section is `available`.
- Criteria: OB-26, OB-27, OB-34, OB-35, OB-66; VX-19; the EEP parts of VX-45 and VX-46; AG-30.
- Demo: none, unless the plan finds a visible step worth adding to story 80 (the limit warning).

Change docs: roym-obligations, roym-value-exchange, roym-agreements (AG-30).

**E4c result (2026-12-15):** implemented in [PR #434](https://github.com/syneroym/syneroym/pull/434) on `feat/m08e-e4c-limits-statement`. Adds per-issuer holding limits (`limit.set`, `.list`, `.check` with `returning` netting) and the non-blocking quote-card limit notice, the issuer's stated outstanding total (`obligation.outstanding` and "Promises outstanding, stated by you"), `state: "claimed"` for live issued EEPs with an open claim round, `obligation`'s derived `eep_log` (`eeplog.list`, `.rebuild`, backup section `eep_log`, and `eep-conflict` on `version-superseded`), `obligation.statement-part` wired into `statement.export` (`available`/`unavailable`, string `eep_id`, typed `EepEvent`), bounded cleanup rules 1 to 5 in `obligation.drive` (with `gc:` outbox entries and `cleanup_errors`), and three new steps in demo story 81. Code review closed in 2 rounds with 0 open; `obligation` WASM closed at 2,115,018 bytes (owner-accepted ceiling on 2026-12-15). Details are in [status.md](status.md) and [slice-e4c-review.md](slice-e4c-review.md).

### E5 — Close-out (S)

- Audit every `OB-*` row and every criterion of section 3 against the code and the tests it names. Set the obligations doc to `status: done`.
- Update the living docs that the obligations doc's Close-out lists, and the service mailbox doc, where slices have not done so already.
- Add the backlog rows that the obligations doc's Close-out lists, and any the slices deferred.
- Demo: confirm story 80 runs in `mise run demo`.

Change docs: all four.

**E5 result (2026-12-15):** audited every `OB-1` to `OB-71`, `VX-13` to `VX-24`/`45`/`46`/`49`/`50`, and M08E `AG-*` criterion in [slice-e5-audit.md](slice-e5-audit.md); added three small Q3(a) tests (`either_party_can_give_each_eep_kind`, `wallet.test.ts` expired row, `evidence_verify_accepts_a_compromised_sender_only_before_the_effective_time`); updated `roym-obligations` (`status: done`), sibling change docs, living docs (including `[APP-ESC]`, `TERMINOLOGY.md` 21 EEP terms, `demo.md` R8), `deferred-backlog.md`, and milestone records. `mise run demo` passed 19 tests in 9 story files, and `mise run verify` passed all 16 gates at `02450f74` (`Darwin arm64`, `nextest` 6,416 passed, 6 skipped; `doctests` 3 passed; `hub-ui` 1,076 in 104 files; Playwright 83 + 4 + 19). Details are in [status.md](status.md).

## 4. Order and parallel work

```text
E0 ─▶ E1 ─▶ E2a ─▶ E2b ─▶ E3a ─▶ E3b ─▶ E4a ─▶ E4b ─▶ E4c ─▶ E5
E2a may run beside E1 when both plans show no shared file
```

- E0 comes first. Every plan needs the doc's open questions decided and its names fixed.
- E1 and E2a have no need of each other. E1 also changes `crates/mailbox` (the caller check and `test_support.rs`), and E2a changes the mailbox's store. So they run in order unless both plans show that no file is shared.
- E2b comes after E1, because both add a host function to the dual-build shim and to the shared `TestHost`. It needs E2a's seeded seal for "deposit first".
- E3 needs E1 (the revocation source) and E2b (the deposit status read and "deposit first").
- E4a, E4b and E4c each change `obligation` and the Hub wallet, so they run in order. E4a comes before E4b, because a demand ends in a quote whose agreement returns the EEP. E4c comes last, because the event log has an entry for each event that E3 to E4b make.

## 5. Criteria that a later sub-milestone finishes

Record each in the obligations doc's `## Deviations` when its slice is planned.

| Criterion | Part built in M08E | Part finished later |
| --- | --- | --- |
| VX-15 | A demand through the issuer's mailbox (OB-17), and the holder's outbox for an issuer with no mailbox (OB-68) | None planned. For an issuer with no mailbox it holds only in a weaker form (owner decision, 2026-11-26) |
| VX-17 | Reinstatement when the issuer made no claim of delivery (option A) | A signed "not received" claim (option C): M08G, with the agreements doc's question 15 |
| VX-24 | Fork detection and `eep.fork-proof` | Settling a fork: M08H |
| AG-26 | Nothing | M08H |
| OB-49, the "no answer" levels | The evidence records and their levels | How a reader weighs them: M08G |
| OB-27 | The total in the issuer's own Hub | A standing card that shows it to strangers: M08G |

## 6. Questions for the owner

All four were answered on 2026-12-07. The owner accepted each recommendation.

1. **The open questions of the obligations doc that have no recorded decision.** You decided questions 3, 13, 16, 17 and 18 on 2026-11-26. Questions 1, 2, 4 to 12, 14, 15 and 19 still say only "Recommendation". Among them: a 12-month default life (7 days to 5 years), a 7-day redemption notice, "deposit first" for demands, version 1 signed with no person action, "active offering" for VX-13, revocation checks only in `obligation`. **Recommendation:** accept every remaining recommendation. E0 marks each "Decided". **Answer:** accepted.
2. **The EEP flag in `accepts` and `gives`.** M08D left it as a yes-or-no flag and asked M08E to decide (backlog row, section 7). The flag says "I accept EEPs from my buyers" (an `eep-issue` by the buyer). It has nothing to do with redemption: an issuer's duty covers its own offerings whatever their flag says. **Recommendation:** keep the flag with no data in M08E. The quote form offers an `eep-issue` line when the offering accepts EEPs, and no node rule ties the flag to an EEP commitment, because the seller signs the quote anyway. Issuer lists or limits on the flag go to M08H (EEPs listed for trade). E0 writes this into the obligations doc. **Answer:** accepted.
3. **The demo.** **Recommendation:** story 80 as in the Demo line above. E3 starts it with the issue, E4a adds the redemption in the conversation, E4b adds the demand to an offline issuer. **Answer:** accepted. **Changed 2026-12-12** (the owner's answer to Q6 (a) of the [E4b plan](slice-e4b-implementation-plan.md)): E4b's demand step runs with both nodes online. The demo nodes have no mailbox role and the demo harness cannot stop one node. The substrate tests prove the demand to an offline issuer (OB-17, OB-68).
4. **OB-61's Hub revoke action does not exist.** The Hub cannot revoke a key today. Building a key revoke screen is new work. **Recommendation:** E1 changes `RegistryClient::revoke_key` and `roymctl identity revoke-key` only. E0 removes the Hub from OB-61, and E1 adds a backlog row for a Hub key revoke screen (target TBD). **Answer:** accepted.

## 7. Deferred-backlog rows for M08E

| Row | What M08E does |
| --- | --- |
| EEP entries in an intent's in-return terms are a yes-or-no flag, and the obligations change doc still names the old listing code (new, 2026-12-06) | E0 fixes the names, and records the answer to section 6, question 2 (no data on the flag in M08E). The row moves to "Recently resolved" when E0 merges. |
| System coins and mutual credit (DLN) | Not work: the row records that EEPs replace them. It stays. |
| Issuer-key revocation is not checked on any membership record; a listing hit is never checked against a revocation list | Not in M08E. E1 gives every caller the time rule, but only `obligation` passes a revocation source (the obligations doc's question 12). E5 points both rows at the new rule. |

The obligations doc's Close-out names more rows for E5 to add: pruning expired EEPs, revocation checks in the other Roym services, the prekey bundle in a demand, fork settlement (M08H), claim rows lost in a restore, the no-mailbox warning on the issuer's wallet and before accepting an `eep-issue`, and the two ways of its question 19.

## 8. Not in this plan

- Transfer to a third person: endorsement, reissue request, refusal, double-spend proof, bundles, two-party swaps, EEPs listed for trade, partial transfer to another holder (M08H, which first extends the obligations doc in its slice H0).
- Features that present EEPs as investments: an expected return, a price history, a ranking of issuers by gain.
- Reputation views of EEP evidence, and a standing card with the outstanding total (M08G).
- Settling a fork (M08H).
- Revocation checks for the records of other Roym services.
- Recovery after the compromise of a person's master key. M08E handles a compromised delegated key only.
- Data migration. The product is not released, so formats change in place.

## 9. Close-out (2026-12-15)

All slices (`E0` to `E5`) are merged; `E5` closed out in [PR #435](https://github.com/syneroym/syneroym/pull/435) (`ea4e1576`) ([status.md](status.md)). The [E5 audit](slice-e5-audit.md) checked every criterion M08E owns or closes against the code and the tests named. Audit counts: 94 rows — 85 met, 8 met in part (`OB-37`, `OB-45`, `OB-49`, `OB-68`, `VX-15`, `VX-16`, `VX-17`, `VX-24`), 1 later (`AG-26`).

- [roym-obligations](../../changes/roym-obligations/change.md) (`OB-1` to `OB-71`): set to `status: done`. Stale slice text and wrong test names (`OB-43`, `OB-60`) were fixed, `evidence.verify` was added to the Methods table, and `OB-37`, `OB-45`, `OB-49`, and `OB-68` are recorded under "Found at the M08E close-out".
- [roym-value-exchange](../../changes/roym-value-exchange/change.md): stays `draft` (M08F to M08H are open); `VX-22` test cell updated, M08E task ticked, and an M08E block added under Deviations recording `VX-13` to `VX-24`, `VX-45`, `VX-46`, `VX-49`, `VX-50`, and `VX-16` (warning-only, not a block).
- [roym-agreements](../../changes/roym-agreements/change.md): stays `done`; EEP test names added to `AG-2`, `AG-4`, and `AG-6`, `AG-24`/`AG-25` updated to `active` offerings, `Answers`, card count (eleven with `eep`), and the sixteen EEP reason codes recorded with an M08E Deviations block; `AG-26` stays `M08H`.
- [service-mailbox](../../changes/service-mailbox/change.md): stays `done`; E3a's `D-C6-5` note moved under "Changed after this change was done" alongside `-32089` retry-later.
- [roym-intents](../../changes/roym-intents/change.md) and [demo-stories](../../changes/demo-stories/change.md): both stay `done`; recorded that `{ kind: "eep" }` stayed data-free in M08E and added stories 80 and 81 to `demo-stories`.

Moved to later milestones or open in [deferred-backlog.md](../../deferred-backlog.md):

- **M08G:** `VX-17` option C (contesting unconfirmed delivery claims with agreements OQ 15), how a reader weighs `"no answer"` demand evidence levels (`OB-23`, `OB-49`), a standing card for stated outstanding totals (`OB-27`), and blaming `commitment-failure` on its signer (`eep-claimed` against issuer).
- **M08H:** fork settlement (`VX-24`), `AG-26` (`eep-transfer` refusals), non-transferable toggle (`transferable: true`), and moving `roym-obligations` back to `in-progress` when H0 starts.
- **TBD:** pruning expired EEPs/fences, wiring revocation checks in other Roym services (listings, agreements, profiles, membership, chat origins), prekey bundles in demands (OQ 15), claim rows lost on restore, more evidence for mailbox-less issuers (OQ 19), no-mailbox warnings on issuer wallets / before `eep-issue`, and the M08E close-out test/UI gaps (`OB-45`, `OB-49` Hub demand/decline display, `OB-68` 7-day offline test).

Component sizes and open findings: earlier slices `E0` to `E4c` all closed with **0 open** review findings; `obligation` WASM finalized at `2,115,018` bytes (owner-accepted ceiling 2026-12-15; details in [status.md](status.md)). E5 changed only tests and docs.
