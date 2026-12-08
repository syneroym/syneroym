# M08E slice E0 — review

*Reader: the developer who fixes the E0 plan and carries out E0, and the project owner. This file holds the review findings for slice E0 (Obligations change doc refresh). Plan review findings are P1, P2, …. Code review findings are R1, R2, …. Ids are never renumbered.*

## Plan review round 1 — Claude Sonnet 5.5, 2026-12-07

Plan reviewed: [slice-e0-implementation-plan.md](slice-e0-implementation-plan.md) (written by Claude Opus 5.5), on `docs/m08e-e0-obligations-refresh` at `2924c74b` (the plan was written at `86ae6118`; the one later commit changes only `Cargo.lock`, see P3).
Checkout: the main checkout `/Users/pari/gitSyneroym/syneroym`, not a git worktree. `git pull` said "Already up to date". `origin/main` has no commit after `c0aac765`, so `change.md` did not change on `main` since the plan's base.
This is round 1, so there are no earlier items to re-check.

**Change docs.** The prompt lists one doc: `roym-obligations`. [task.md](task.md) names the same one for E0 ("Change docs: roym-obligations"). Nothing is missing. I also read the two docs the plan cites for names, `roym-intents` (IN-1, line 85; the `eep` entry, lines 243 and 255) and `roym-agreements` (line 1027). Both are `status: done`, and the plan does not edit them.

**Summary:** 0 blocker, 2 major, 10 minor. All 12 were open after this round. All 12 are closed by the plan fixes of 2026-12-07 (each item's status says how).

### What was checked and found correct

- **Every code link in the plan resolves.** I resolved all 43 distinct `file:line` links by script. Each points at the named item: `IntentPayload` (`intent.rs:182`), `IntentStatus` (`:76`), `AcceptEntry::Eep` (`price.rs:45`), `GiveEntry::Eep` (`want.rs:55`), `Commitment` (`deal.rs:149`), `DealTerms.intent_id` (`:187`), `Variant.amount_minor` (`variants.rs:28`), the "from" price rule (`variants.rs:87`), `CARD_TYPES` (`card.rs:11`), both `WIRE_REACHABLE` tables (`roym_catalog/src/api.rs:35`, `roym_directory/src/api.rs:37`), `IntentListInput` and `IntentListItem` (`input.rs:83`, `:94`), `variant-unknown` (`intent/as_listed.rs:120`), `is_docs_only_change` (`verify.rs:198`), and the rest. Two links are fine as links but point at the wrong thing for the sentence they sit in (P4).
- **Q1's facts are right.** A `Commitment` has no offering id (`deal.rs:149-175`). `DealTerms.intent_id` is one optional field for the whole deal, and it is one of the five hidden terms fields (`deal/sd.rs:90`). `check_lowest` makes `price.amount_minor` equal to the lowest variant amount, and refuses a variant list with a `quote-only` price (`variants.rs:87-97`). So a demand for the "L" variant would show a false warning under option (b), as the plan says. `terms_from_offering` builds exactly one `fulfilment` and one `currency` commitment, so "exactly one fulfilment" is the as-listed shape. The as-listed path refuses a price that is not `fixed` (`price-not-fixed`), so the check's `fixed` condition matches it.
- **The `eep` entry (Q2).** `AcceptEntry::Eep` and `GiveEntry::Eep` carry no data. `as_listed.rs` sets `eep: None` on both commitments (`:271`, `:314`). The intents doc says "The obligations change may add fields in M08E" and stays true if E0 decides not to. Writing the decision only in the obligations doc is right.
- **IN-1 (point 1).** IN-1 names "error code" and `old_record_word.rs` has the test at `:184`. The obligations doc has `no-active-listing`, `listing_id` and `listing_record`. A script over `change.md` finds `listing` on 20 lines (121, 122, 129, 155, 219, 224, 234, 396, 397, 414, 418, 436, 461, 469, 937, 938, 1028, 1224, 1225, 1300). The audit table of section 4 covers every one of them.
- **Card count (point 2).** `CARD_TYPES` has ten entries. The agreements doc says widgets are chat messages, not cards (line 1027). Eleven with `eep` is right.
- **Three wire tables (point 3).** `catalog` has `shop.image`, `shop.resolve`, `shop.browse` (all `Open`). `directory` mixes `Open` and `VerifiedOnly`. So `obligation` is the third table, and the first whose every entry is `VerifiedOnly`.
- **`hpke` (point 4).** `Cargo.lock` has `hpke` 0.15.2 and 0.14.1, and `rand_core` 0.10.1. The cached 0.15.2 source has `single_shot_seal_with_rng` taking `csprng: &mut impl CryptoRng`, asks for `rand_core` 0.10.1 with `default-features = false`, and its `danger` module holds only `streaming_enc.rs`. The workspace asks for `hpke = "0.15"` (`Cargo.toml:158`). The design text of `change.md:622` still holds.
- **The hedges (point 5).** Under task.md's order E2b (which builds the deposit status read) comes before E3, and demands are built in E4b. So the three "not built until E2" sentences (OB-23, :587, :904) are false after the refresh, and removing them is right.
- **`intent.list` (point 6).** `IntentListInput` filters by `kind` and `status`. `IntentListItem` has no price. `Price.currency` is required even for `quote-only`, and `price` itself is optional, so "an offering with no `price` offers no currency" is exact.
- **The Hub has no key revoke action (point 7).** The only "revoke" screens are `directory/membership.ts` and `screens/synorg_members.ts` (credentials). `RegistryClient::revoke_key` is at `client.rs:553`.
- **The facts table (D-E0-1, point 8).** I looked for 47 identifiers in the 31 files that the rows of "Facts checked in the code" name (verifier, delegation, receipts, `message_hash`, `check_signature`, `check_sender`, `seal_to`, `MAX_SEALED_BYTES`, `admit`, `DepositContext`, `settle_pending`, `MAX_ROW_AGE_MS`, `DedupConfig::derive`, `check_mailbox_methods`, `apply_mailbox_overrides`, `MailboxCredentials`, `deposited_at_secs`, `invocation.wit`, and so on). Every one is still there. I did not re-run the behaviour claims (for example the 10-hour figure of the outbox), so "no other fact row is stale" rests on the identifiers and the plan's own check.
- **OB coverage.** I expanded the OB ranges of D-E0-9 and of task.md section 3 by script. Every id from OB-1 to OB-70 is in both lists. The two lists agree slice by slice, except that the plan puts OB-22 in E3 as well, which is Q3 (a). The ids that span slices are OB-4, OB-6, OB-11, OB-22, OB-51, OB-68 and OB-69, as the plan says.
- **Counts.** `change.md` has 5 `Decided 2026-1` lines today (OQ 3, 13, 16, 17, 18). The plan adds 14 (OQ 1, 2, 4 to 12, 14, 15, 19) plus 3 new, so 22 is the right total. `review.md` has no open item, and its last id is P48, so P49 is the right next id for the confirm round.
- **The backlog row** exists at `deferred-backlog.md:339` with the text the plan quotes, and "Recently resolved" starts at line 774.
- **Both builds.** E0 changes no code. The OB-19 rule is advisory and sits in the Hub and the services, so I found no build-specific gap. See P1 for the one place the rule needs a decision.
- **The writing rules.** Section 1 and "How this is shown to an end user" are in simple words. The end user section has one plain sentence and then three developer bullets, as the rules ask. The plan names no planning id for code.

### The extra points of the prompt

The focus is "none". I spent most of the time on what the plan does not cover: how the holder's node gets the offering version that OB-19 needs, what the new demand fields do at the edges, which build items no slice owns, and what the Tasks and audit tables leave out.

### Owner questions: reviewer view

The owner answered Q1 to Q3 (a) on 2026-12-07. I do not change those answers. My view of each, and where a finding changes its detail:

- **Q1: (a).** The check needs the offering version in every option except (c), so the new field adds little cost. (b) gives false warnings for variant offerings. (c) leaves OB-19 with nothing to test. A cheaper variant of (a) exists: warn only when the declared value is above the *highest* variant amount. It needs no new field but misses an overcharge on a cheaper variant, so I prefer (a). (a) is not finished as written: P1 (where the version comes from), P4 (the "quantity" claim) and P5 (the edges of `variant_id`).
- **Q2: (a).** The obligations doc owns EEP commitments, and nothing in the intents doc becomes false. See P11 for the two living-doc rows that name the `eep` entry.
- **Q3: (a).** It matches how OB-4, OB-6, OB-11, OB-51, OB-68 and OB-69 are split. But the E3 test of OB-22 restores an old backup, and no slice builds `obligation`'s export and import (P2).

### Findings

- [x] **P1 — major.** *Where:* [D-E0-3](slice-e0-implementation-plan.md#L465) ("The holder's node keeps the offering version it saw (the `intent_record` envelope) on its demand row when `demand.send` signs, so the check reads no other node"; "`demand.send` refuses a `variant_id` that the `intent_record` version does not hold"); change.md:414 (step 1 of "The demand"), :825 (the holder-side demand row), :1037 (the `demand.send` row of Methods).
  *Problem:* The new rule only works if `demand.send` has the offering envelope. The demand record holds only the id `intent_record` (a `rec_…` string). The doc says only "the holder picks … one active listing … that it saw", and the Methods row for `demand.send` has no input. The plan does not say that the Hub passes the envelope, who verifies it, what is checked, or which service later does the comparison. The data is split: the version is in `obligation`'s demand row, and the quote's terms are in `transaction` (it calls `demand.answered`). Without this, three things are open: `variant-unknown` cannot be decided, the stored version could be any bytes, and the E4b plan must invent the interface.
  *Failure case:* An implementer of `demand.send` takes `{ eep, intent_id, intent_record, variant_id }` and signs the demand. It then has no version to check `variant_id` against or to keep. Or it takes an envelope with no check, and a holder stores an envelope of another person's offering, or of a version that does not match `intent_record`. The warning then compares against a made-up price.
  *Fix:* Add to D-E0-3, the demand notes and the Methods row of `demand.send`: the input also carries the offering envelope. `obligation` verifies it before it signs (signature; issuer equals the demand's `issuer_did`; `payload.intent_id` equals `intent_id`; `kind` is `offer`; the envelope's `record_id` equals `intent_record`), and refuses a mismatch. It keeps the verified envelope on the demand row. Say where the compare runs. I recommend `obligation`: `demand.answered` takes the quote's terms from `transaction` and returns `{ above: { listed_minor, declared_minor } | not-checked }`, so the Hub reads one answer and the version never leaves `obligation`. Add to the "Rows that grow" row for holder-side demand rows: each now holds one offering envelope (at most 64 KiB), which is bounded by one open demand per (EEP, version) and kept.
  *Status:* Closed, 2026-12-07, Claude Opus 5.5. Fixed in D-E0-3: `demand.send` takes the offering envelope, verifies it (signature, signer is the EEP's issuer, kind `offer`; new local code `offering-invalid`) and takes `intent_id` and `intent_record` from it, so they cannot disagree. The holder's `obligation` runs the check in `demand.answered` and answers `{ above: … }` or `not-checked`; `transaction` keeps it with the quote. The issuer's node always answers `not-checked`. The Methods rows and the holder-side "Rows that grow" row are in the audit table.

- [x] **P2 — major.** *Where:* [D-E0-9](slice-e0-implementation-plan.md#L586) (the E3 and E4b lines); [task.md](task.md) section 3 (E3, E4a, E4b); [Q3](slice-e0-implementation-plan.md#L205); change.md:1047 (`obligation.export`, `.import`), :772 ("Recording a restore"), OB-22, OB-29, OB-53.
  *Problem:* The Methods table gives `obligation` `export` and `import` ("As in every Roym service. `import` records the restore"). They also write `export_started_at_secs` into the bundle and the `restore:<n>` rows that make a restore "known", and they need a new backup section constant in `roym_core::backup`. `grep` finds the word "restore" in task.md only under E4a ("in-agreement records after a restore") and E4b ("catch-up after a known restore"). No slice says it builds `export` and `import`. Q3 (a) makes this worse: it puts the version-1 case of OB-22 in E3, and OB-22's test is "restore an old backup, then sync".
  *Failure case:* E3 builds the `obligation` service with `eep` cards but no export and import. The OB-22 version-1 test needs a restore, so the E3 implementer either builds it unplanned (a large, unreviewed part of an L slice) or fakes a restore by deleting rows, and the real path is built first in E4b with no test of the backup section. E5 then finds `restore:` rows that only E4b's catch-up reads.
  *Fix:* Add one clause to the E3 line of D-E0-9 and to E3 in task.md: "`obligation.export` and `.import` with the backup section, `export_started_at_secs` and the `restore:` row (the restore test of OB-22's version-1 case)". E4b keeps "catch-up after a known restore" (OB-29, OB-53), which reads those rows. If the owner wants E3 smaller, say instead that E3 tests the OB-22 case by a unit test of the "find my own card first" step and leaves the restore round trip to E4a. Either way, say it in one place.
  *Status:* Closed, 2026-12-07, Claude Opus 5.5. Fixed as recommended (first option): E3 builds `obligation.export` and `.import` with the backup section, `export_started_at_secs` and the `restore:` row, and tests OB-22's version-1 case with a restore. E4b keeps catch-up after a known restore. In D-E0-9, D-E0-10 and the Q3 owner answer.

- [x] **P3 — minor.** *Where:* the plan's header ("Base. … the code is the same"), [section 6](slice-e0-implementation-plan.md#L625) ("Every step changes only `*.md` files"), section 6.9 ("On a docs-only change it runs the docs gates and skips the long ones"), [section 10](slice-e0-implementation-plan.md#L772) item 8; commit `2924c74b` (`fix(deps): upgrade serde_json for RUSTSEC-2026-0649`).
  *Problem:* The branch holds a `Cargo.lock` change (3 lines) that is not docs. `git diff --stat main...HEAD` lists `Cargo.lock`. `is_docs_only_change` ([verify.rs:198](../../../../xtask/src/verify.rs#L198)) is true only when every changed path is `*.md` or under `docs/`. So with this commit on the branch it is false, and `mise run verify` runs nextest, doctests, hub-ui and e2e too (about 20 minutes).
  *Failure case:* The implementer runs `mise run verify` as the plan says, expects a short docs run, and waits for the long run or kills it. Or a reviewer reads "docs only" in the PR and finds a lock file change.
  *Fix:* Say in the header that the branch carries `2924c74b` (the `audit` gate fix) and that the PR therefore changes `Cargo.lock`. Change "docs only" in sections 6, 6.9 and 10 to "docs and `Cargo.lock`", and say `verify` runs every gate (as a background job, sandbox off). Or land `2924c74b` in its own PR first and rebase this branch, and then the plan is right as written. The owner picks.
  *Status:* Closed, 2026-12-07, Claude Opus 5.5. Fixed: the header says the branch carries `2924c74b` (the owner chose this branch) and the PR changes `Cargo.lock`. Section 6, 6.9 and exit criterion 8 say `verify` runs every gate, or the owner records that CI verifies.

- [x] **P4 — minor.** *Where:* [D-E0-3](slice-e0-implementation-plan.md#L489) ("A quote with more lines, or a quantity, reads 'price not checked' rather than a false warning"); [Q1's recommendation](slice-e0-implementation-plan.md#L178) (links `as_listed.rs:271` and `:314`).
  *Problem:* (a) A commitment has no quantity field (`deal.rs:149-175`). The node cannot see "a quantity". For a `fixed` offering at ₹1,400, a quote for two items declares ₹2,800 in one `fulfilment`. The rule then says "above the listed price", and it is a false warning. The claim "a quantity reads price not checked" is not true for the `fixed` model. (b) The two links are the `eep: None` lines of the two commitment builders (`as_listed.rs:271`, `:314`). They do not show "exactly one fulfilment". The shape is the `commitments` list at `as_listed.rs:140`.
  *Failure case:* Alice redeems an EEP for two kurtas at the "L" price. The Hub says "above the listed price" for an honest quote. She learns to ignore the warning. A reader of the plan thinks the node handles this.
  *Fix:* Remove "or a quantity" from the new text of D-E0-3 and OB-19. Write the limit in the "List price is a maximum" paragraph: a `fixed` price is the price of the whole offering, so a quote for more than one is read as above it. It never blocks, and the person can accept. Point the Q1 link at `as_listed.rs:140`.
  *Status:* Closed, 2026-12-07, Claude Opus 5.5. Fixed: "or a quantity" removed. D-E0-3 states that a commitment has no quantity, so a quote for more than one item at a `fixed` price reads as above it, never blocks. Q1's link now points at `as_listed.rs:140`.

- [x] **P5 — minor.** *Where:* [D-E0-3](slice-e0-implementation-plan.md#L465) (the list price rule; the `EepDemandPayload` note); change.md:436 (the `offering-withdrawn` row).
  *Problem:* Three edges of the new demand fields are not decided. (1) The version has variants and the demand names no `variant_id`. The rule says the list price is the version's `price.amount_minor` only "when the version has no variants", so for this case it defines nothing. (2) The issuer's node "does not check `variant_id`", but it stores the signed demand as evidence. No shape rule is written for `variant_id` (or `intent_id`). A holder can put a long string in a signed record. The code has the rule for variant ids: `valid_token` with `MAX_VARIANT_ID_LEN` (32). (3) `offering-withdrawn` reads "the offering the demand names is not active". A demand whose `intent_id` names a `want`, or an id that does not exist, is not covered.
  *Failure case:* (1) The Hub treats null as "no variant" and compares the demand to the "from" price, which is the false warning that Q1 was meant to remove. (2) A demand with a 40 KB `variant_id` is stored by the issuer. (3) An issuer's node answers an unknown id with an error code the doc does not list.
  *Fix:* State each edge. (1) A null `variant_id` for a version with variants reads "price not checked"; add one case for it to OB-19's test column. (2) The demand validator checks `variant_id` with the as-listed token rule (at most 32 bytes) and `intent_id` with the id shape, on both nodes. (3) Define `offering-withdrawn` as "the `intent_id` the demand names is not an active offering (kind `offer`, status `active`) in this node's catalog", which covers a want and an unknown id.
  *Status:* Closed, 2026-12-07, Claude Opus 5.5. Fixed in D-E0-3: (1) a null `variant_id` on a version with variants is not checked, with its own test case in OB-19; (2) both validators check `intent_id` with `is_intent_id` and `variant_id` with the 32-character token rule; (3) `offering-withdrawn` now names kind `offer`, status `active`, in this node's `catalog`.

- [x] **P6 — minor.** *Where:* [D-E0-4](slice-e0-implementation-plan.md#L511) (the list ":111, :168, :178, :189, :190, :440, :612, :622, :1217"); [section 4](slice-e0-implementation-plan.md#L417); change.md:111 and :579.
  *Problem:* (a) change.md:579 ("so M08E needs one new host feature, and slice E2 builds it first") names E2, and it is not in the list or in the audit table. The second grep of section 7.1 would find it, but the audit table says it lists every design change, and the confirm round checks the table is complete. (b) The header at :111 covers OB-5 and OB-6 only. Both are built in E2a (OB-6's three-node test is E4b). The plan makes it "(slices E2a and E2b)", which names E2b for rows it has nothing to do with.
  *Failure case:* The confirm round finds :579 as a "change not in the audit table" and records a finding on the plan's own work. A reader of OB-5 thinks E2b builds part of it.
  *Fix:* Add :579 to D-E0-4 and to the "Slice names" row of section 4: "E2" becomes "E2b" (the send path is E2b). Change :111 to "(slice E2a)".
  *Status:* Closed, 2026-12-07, Claude Opus 5.5. Fixed: :579 is in D-E0-4 and the audit table (E2b); :111 becomes "(slice E2a)".

- [x] **P7 — minor.** *Where:* [D-E0-9](slice-e0-implementation-plan.md#L586); [task.md](task.md) section 3; OB-11 (change.md:119) and OB-69 (:190).
  *Problem:* Two OB rows have a part that no slice owns. OB-11 says "A claim taken before the expiry still resolves after it". E3 has "the record shows expired", E4a "a claim of an expired EEP is refused", E4b "split refused, demand declined". The resolve-after-expiry sentence is in none. OB-69 says the warning shows "on that issuer's EEPs and on the demand screen". E3 has the first (wallet). The demand screen is E4b, and E4b's OB list has only OB-68 and not OB-69. The plan says the lists must "name the same OB rows" but only checks that every id appears once.
  *Failure case:* E5 audits OB-11 and OB-69 and finds a clause with no test and no owner.
  *Fix:* Add "OB-11, a claim taken before the expiry still resolves after it" to E4a (it builds resolving a return), and "the demand-screen part of OB-69" to E4b, in D-E0-9 and task.md section 3. Then S8's script checks the same.
  *Status:* Closed, 2026-12-07, Claude Opus 5.5. Fixed: E4a gains the resolve-after-expiry part of OB-11; E3 has the wallet part of OB-69 and E4b the demand-screen part, in D-E0-9 and D-E0-10. S8 now checks parts of spanning rows by eye.

- [x] **P8 — minor.** *Where:* [section 4](slice-e0-implementation-plan.md#L396) ("Every design change is listed here"); [section 3.1](slice-e0-implementation-plan.md#L363) (OB-22 row; "Each changed row ends with '(Changed in E0, <reason>.)'"); [D-E0-8](slice-e0-implementation-plan.md#L574) (OQ 9).
  *Problem:* The audit table does not list two edits. (a) OB-22's split by case (Q3). Section 3.1 lists it as a changed row and says changed rows end with "(Changed in E0 …)". D-E0-9 changes only the Tasks list, so it is unclear whether the OB-22 row text changes. (b) OQ 9's new title and recommendation text (D-E0-8). The owner decided OQ 9's old wording; the new wording is the same meaning but a changed text, and the confirm round cannot tell.
  *Failure case:* The confirm round has a diff line (the OQ 9 title) that its audit table does not explain, and records a finding.
  *Fix:* Add both to the table of section 4. For OB-22 say "the row is unchanged; the split is in the Tasks list and task.md only", and drop OB-22 from the "(Changed in E0)" sentence of 3.1 (or add a test-column note "E3: version 1; E4a: the rest" and keep it). For OQ 9 add a row "Title and recommendation: listing → offering, same meaning".
  *Status:* Closed, 2026-12-07, Claude Opus 5.5. Fixed: OB-22's row text is unchanged (section 3.1 says so; the split is in the Tasks list and task.md). OQ 9 has an audit row. Note: OQ 9's title already says "offering" on `main`, so only its recommendation changes; D-E0-8 now says so.

- [x] **P9 — minor.** *Where:* [D-E0-2](slice-e0-implementation-plan.md#L453); change.md:1337 (the Deviations row "Agreements, the reason-code table. Adds …"); the Close-out (change.md:1362, "its reason-code table").
  *Problem:* The reason-code row of the Deviations lists the codes this doc adds to the agreements doc's table, and it does not list `no-active-offering` (renamed in E0) or `currency-not-offered`. Both are refusal codes of `quote.set` and `agreement.accept` (OB-12, OB-13). The agreements doc has no `no-active-*` or `currency-not-offered` code (grep). It has `offering-withdrawn` (line 650), as a `deal-decline` code of an as-listed enquiry. The obligations doc reuses that string as the code of an `eep-decline`, which is a different record. The Close-out tells E5 to update the table only for codes the Deviations name.
  *Failure case:* E5 updates the agreements doc's table from the Deviations list. `no-active-offering` and `currency-not-offered` are never added, and a reader of the table does not know them.
  *Fix:* In D-E0-2, add the two codes to the Deviations row at :1337, and add a note that `offering-withdrawn` is used with a second meaning (an `eep-decline` code for a demand) that the table should name. Add this row to the audit table.
  *Status:* Closed, 2026-12-07, Claude Opus 5.5. Fixed in D-E0-2 and the audit table: the Deviations reason-code row (:1337) adds `no-active-offering` and `currency-not-offered`, and names the second use of `offering-withdrawn`.

- [x] **P10 — minor.** *Where:* [section 7.1 and 7.2](slice-e0-implementation-plan.md#L707); [exit criteria](slice-e0-implementation-plan.md#L772) 3 and 4.
  *Problem:* The checks are weaker than the exit criteria say. (a) The first grep lists only the code names. Prose such as "active listing" and "the listing the demand names" is not checked, and a grep for the plain word cannot print nothing (OQ 9 keeps its history sentence, and the new IN-1 fact row names the word). (b) `grep -c 'Decided 2026-1' … ≥ 22` proves a count, not that each of OQ 1 to OQ 22 has one. A twice-written line and a missing one give the same count.
  *Failure case:* "active listing" stays in one OB row and no check finds it. Or OQ 12 has no decision line and 22 lines still exist.
  *Fix:* (a) Add `grep -nE 'listing' change.md` and list the expected hits: the OQ 9 history sentence, the IN-1 fact row, and the "Hub words" sentence. Anything else fails. (b) Replace the count with a short script that, for each `N. **` open question, finds a `Decided 2026-1` line before the next question, and prints the questions that have none. It is like the OB check of S8. Do not commit it.
  *Status:* Closed, 2026-12-07, Claude Opus 5.5. Fixed: new section 7.1a, `grep -n listing` with two allowed hits (OQ 9's reason, the IN-1 fact row). Section 7.2 replaces the count with a per-question script. Exit criterion 3 updated.

- [x] **P11 — minor.** *Where:* [section 9](slice-e0-implementation-plan.md#L761) ("Living docs: none change. No living doc describes EEPs").
  *Problem:* Two living docs name the `eep` entry: `docs/TERMINOLOGY.md:81` ("Each entry names one resource kind: currency …, an EEP, or goods and services") and `docs/system-requirements-spec.md:729` (the `accepts` list "an EEP"). The closing rule of AGENTS.md asks "is any statement now false or incomplete". Both statements stay true after E0's decision. But "No living doc describes EEPs" is not exact.
  *Failure case:* A reviewer who greps the living docs for "EEP" finds both and doubts the section.
  *Fix:* Write: "Two living docs name the `eep` entry (TERMINOLOGY.md:81, system-requirements-spec.md:729). Both stay true. The meaning of the entry (issue only, no data) is added at E5."
  *Status:* Closed, 2026-12-07, Claude Opus 5.5. Fixed: section 9 names TERMINOLOGY.md:81 and system-requirements-spec.md:729, says both stay true, and that E5 adds the entry's meaning.

- [x] **P12 — minor.** *Where:* [D-E0-9](slice-e0-implementation-plan.md#L586) (replaces change.md:1277-1284); change.md:1281 (the old E2 line).
  *Problem:* The old E2 line has build details that appear nowhere else in `change.md`: the dual-build shim's `AppInvocation`, and the setter on the shared `TestHost` (grep: both words are only on line 1281; `rand_core`/`TryRng` are also at :622). The new lines drop them. [task.md](task.md) keeps them (E2b), so the facts are not lost, but the obligations doc is the module doc, and the plan says only "a few words of what it builds".
  *Failure case:* A reader of the obligations doc alone does not learn that E2b must change the dual-build shim and `TestHost`, and the E2b plan misses a caller.
  *Fix:* Keep the details in the E2b line: "`invocation.delivery()` (the WIT, the puller, the dual-build shim's `AppInvocation`, `roym_core::admit::delivery`, and a setter on the shared `TestHost`)". Or say in the sentence under the list that task.md holds the build details.
  *Status:* Closed, 2026-12-07, Claude Opus 5.5. Fixed: the E2b line keeps the `invocation.delivery()` build details (the WIT, the puller, `AppInvocation`, `roym_core::admit::delivery`, the `TestHost` setter). The `rand_core` details stay at change.md:622.

## Plan review round 2 — Claude Sonnet 5.5, 2026-12-07

Plan re-checked at `a97e57f1` (the fix commit of the Opus 5.5 round). I read the full diff of the plan from `bb800b20` to `a97e57f1`, and checked each new statement against `main` and `change.md`. `cargo xtask check-change-docs` passes (15 docs valid). The branch is clean.

**Summary:** P1 to P12 are all verified fixed. 0 blocker, 0 major, 3 minor new (P13 to P15). 3 were open; all 3 are closed by the plan fixes of 2026-12-07.

### P1 to P12: verified

- **P1.** The envelope path is now complete on the `demand.send` side: input `{ eep_id, version, intent_envelope, variant_id }`; verified before signing (signature, signer is the EEP issuer, kind `offer`); `intent_id` and `intent_record` are taken from the envelope, so they cannot disagree; new local code `offering-invalid`. The compare runs in `obligation`, so the version never leaves it. The 64 KiB bound is real (`card.rs:68`, `MAX_PAYLOAD_BYTES`). The `demand.answered` input is not stated (P13).
- **P2.** E3 now builds `obligation.export` and `.import` with the backup section, `export_started_at_secs` and the `restore:` row. D-E0-9, D-E0-10 and the Q3 answer agree. E4b keeps catch-up after a known restore.
- **P3.** Header, section 6, 6.9 and exit criterion 8 say the branch changes `Cargo.lock` and `verify` runs every gate.
- **P4.** "or a quantity" is gone. The limit (a `fixed` price is the price of the whole offering) is written. The Q1 link now points at `as_listed.rs:140`, which is the `commitments` list.
- **P5.** All three edges are decided. `is_intent_id` (`intent.rs:281`) and the 32-character `[a-z0-9-]` token rule (`MAX_VARIANT_ID_LEN`, `variants.rs:34`; text at `error.rs:131`) exist as the plan says. A null `variant_id` on a version with variants has its own test case. `offering-withdrawn` now covers a want and an unknown id.
- **P6.** `:579` is in D-E0-4 and the audit table. `:111` becomes "(slice E2a)".
- **P7.** E4a gains the resolve-after-expiry part of OB-11. E3 has the wallet part of OB-69 and E4b the demand-screen part. Both lists and task.md section 3 agree in the plan's text. S8 checks the spanning rows by eye.
- **P8.** OQ 9 has an audit row. I confirmed its title already says "offering" on `main` (`change.md:1223`), and the plan now says so. OB-22's row text is unchanged.
- **P9.** The Deviations row (`change.md:1337`) is extended in the audit table. The second meaning of `offering-withdrawn` is named.
- **P10.** The new `grep listing` has two allowed hits. I ran it on today's `change.md`: 20 lines now. Every one is in the audit table or is rewritten by D-E0-1 (`:219`, `:224`) except `:1225`, whose history sentence is the first allowed hit. The IN-1 fact row is added by E0, so it is the second. The per-question script replaces the count.
- **P11.** Section 9 names `TERMINOLOGY.md:81` and `system-requirements-spec.md:729`, and the link paths resolve.
- **P12.** The E2b line keeps the build details.

### Findings

- [x] **P13 — minor.** *Where:* [D-E0-3](slice-e0-implementation-plan.md#L519) ("`obligation` runs the check there"); the audit row for `demand.answered` (plan section 4).
  *Problem:* P1 asked for the compare to run in `obligation` and for `demand.answered` to take the quote's terms. The plan says what `demand.answered` answers, but not what it receives. The check needs the issuer-given commitments, their hidden `intent_id`, their declared amounts and the agreement's currency, and it needs to know which demand the quote answers. The current Methods row says only "Marks a demand `quoted` when a quote answers it." The "What does not change" list also says only the inputs of `demand.send` and `demand.answered` change, but no text defines the second.
  *Failure case:* The E4b implementer invents the input. `transaction` passes a whole deal, or only the demand id, and then `obligation` has nothing to compare.
  *Fix:* In D-E0-3 and the Methods row of `demand.answered`, write the input: the demand `record_id`, and the quote's issuer-given commitments (each with its `intent_id` and declared amount) and the agreement's currency. Say which side reads which field of `DealTerms` (`terms.intent_id` is per deal, `deal.rs:187`).
  *Status:* Closed, 2026-12-07, Claude Opus 5.5. Fixed in D-E0-3 and its Methods text: the input is `{ demand, intent_id, currency, issuer_given }`. `demand` is the `record_id` from the quote's `answers`; `intent_id` is `terms.intent_id`, once per deal, because a commitment has no intent id of its own (`deal.rs:149-175`, `:187`); `currency` is `terms.currency`; `issuer_given` lists each commitment whose `giver` is the issuer's role, as `{ kind, declared_value_minor }`. The answer also gains `within`, for a checked price that is not above.

- [x] **P14 — minor.** *Where:* [Step S3](slice-e0-implementation-plan.md#L729) (and S5, S6); [section 4](slice-e0-implementation-plan.md#L414).
  *Problem:* The step text of S3 names OB-19, "List price is a maximum", the demand record and "The demand" step 1. The audit table has four more places that belong to this change: the Methods rows `:1037` and `:1039`, step 4 `:418`, `offering-withdrawn` `:436`, and the "Rows that grow" row `:825`. An implementer who follows the steps gets them only if they also read section 4 for every step. S2 says "the places of the audit table", but S3 does not.
  *Failure case:* The implementer finishes S3 as written and leaves the `:825` row or the Methods rows unchanged. The confirm round finds them.
  *Fix:* Change S3 to "OB-19, "List price is a maximum", the demand record and the other rows of section 4 that name review P1, P4 or P5 (`:418`, `:436`, `:825`, `:1037`, `:1039`)".
  *Status:* Closed, 2026-12-07, Claude Opus 5.5. Fixed: S3 now names every place (:129, :414, :418, :436, :459-463, :825, :931-943, :1037, :1039) and says each section 4 row for Q1 (a), P1, P4 or P5 is done by the end of the step. S5 and S6 list their places too.

- [x] **P15 — minor.** *Where:* D-E0-3 ("Rows that grow" text: "bounded by the same one open demand per (EEP, version). Kept."); change.md:825.
  *Problem:* The row says each demand holds one envelope "bounded by the same one open demand per (EEP, version)". The existing limit is on *open* demands. A closed, declined or quoted demand is kept ("they are the holder's evidence"), so its envelope is kept too. The count of envelopes is the count of all demands ever made, not one per (EEP, version). Each envelope is at most 64 KiB.
  *Failure case:* A holder makes and loses many demands over a long time. The rows grow by up to 64 KiB each, and the "Rows that grow" table says they are bounded.
  *Fix:* Say it plainly: one envelope per demand, kept with the demand, at most 64 KiB, and growth is as fast as demands are made (at most one open per (EEP, version) and then at most 7 days apart, OB-47). Or keep only the fields the check needs (the price and variant amounts) in place of the whole envelope, which is smaller but loses the signature. The owner may choose; I prefer to write the cost and keep the envelope, because the signed envelope is the evidence.
  *Status:* Closed, 2026-12-07, Claude Opus 5.5. Fixed as you preferred: the row now says one envelope per demand ever made, up to 64 KiB each, kept as evidence; only the node's own person makes demands, at most one open per (EEP, version). The whole envelope is kept, because its signature is the evidence.

## Code review round 1 — Claude Opus 5.5, 2026-12-07

Reviewed: `git diff origin/main...HEAD` on `docs/m08e-e0-obligations-refresh` at `76a1e2dc` (PR [#421](https://github.com/syneroym/syneroym/pull/421), draft), written by DeepSeek V4.1 Flash. Checkout: the main checkout, not a git worktree. `origin/main` is still `c0aac765`, the plan's base, so no rebase is needed.
This is code review round 1, so there are no earlier R items to re-check. The plan rounds (P1 to P15) are all closed.

**CI.** `gh pr checks 421` at `76a1e2dc`: every job passes (Lints, licenses & checks; Test 1/6 to 6/6; Playwright E2E; CLA). Code Coverage and Benchmarks skip, as on every PR. I ran no suite.

**Summary:** 0 blocker, 1 major, 6 minor (R1 to R7). All 7 were open; all 7
are fixed by DeepSeek V4.1 Flash on 2026-12-08 (see each item's status).

### What was checked and found correct

- **The plan's greps.** Section 7.1: both greps print nothing on `change.md`. Section 7.1a: `grep -n listing` prints exactly the two allowed lines (the IN-1 fact row, :232, and OQ 9's history sentence, :1245).
- **Open questions.** A script over "Open questions" finds a `Decided 2026-1` line for every question 1 to 22. The intro line names who decided which, and when. OQ 20 to 22 say what the owner decided (task.md section 6, questions 2 and 4; Q1 (a) of the plan).
- **The Tasks list.** A script expands every OB range in the new list: OB-1 to OB-70 each appear. Slice by slice, each line names the same OB rows and the same part of each spanning row (OB-4, OB-6, OB-11, OB-22, OB-51, OB-68, OB-69) as task.md section 3 after this PR. task.md E3, E4a and E4b carry the changes of D-E0-10.
- **"(Changed in E0 …)" notes.** Exactly OB-12, OB-13, OB-19, OB-23, OB-38, OB-51, OB-60, OB-61, OB-68 and OB-69 carry one, as section 3.1 of the plan says. OB-22's text is unchanged. No OB id is added, removed or renumbered.
- **The audit table (plan section 4) against the diff.** Every hunk of `change.md` maps to a row of the table, to D-E0-8, or to the two "Different from the plan (E0)" rows, which the doc's own Deviations intro allows ("Code-vs-plan differences … are added here too"). I found no design change outside the table, except R1, where a rename left a false statement.
- **Code facts.** `Commitment` has `giver: DealRole`, `kind: CommitmentKind` (`Fulfilment`, `Currency`) and `declared_value_minor`, and no offering id; `DealTerms.intent_id` is one optional field (`deal.rs:149-192`). So `demand.answered`'s `issuer_given: { kind, declared_value_minor }` names real fields. `is_intent_id` is the `int_` prefix plus the record-id rules (`intent.rs:281`). `valid_token` with `MAX_VARIANT_ID_LEN` = 32 is the variant rule (`intent.rs:275`, `variants.rs:34`). `variant-unknown` is at `intent/as_listed.rs:120`, and the link path resolves from the change doc. `AcceptEntry::Eep` carries no data; `Price.currency` is required and `price` is optional, so "an offering with no `price` offers no currency" is exact. `as_listed.rs` sets `eep: None` (`:271`, `:314`). HPKE's cipher suite is named once in the doc, so keeping that sentence (second "Different from the plan" row) is right.
- **Counts and tables.** Card count 10 → 11 at :1078 and in the Deviations; `obligation` is the third wire table; the reason-code Deviations row adds `no-active-offering` and `currency-not-offered` and names the second use of `offering-withdrawn` (D-E0-2).
- **Slice names and hedges.** Every "E2"/"E4" names E2a, E2b or E4b as D-E0-4 says, and the three hedges (OB-23, the send path, the demand states) are gone.
- **OB-61 and the revoke row** match D-E0-6. No backlog row is added for a Hub key revoke screen, as the plan says (E1 owns it).
- **Backlog.** The row "EEP entries in an intent's in-return terms …" left the open table and is in "Recently resolved" with the text of plan section 8.
- **The E0 map** in the change doc's `review.md` lists every changed heading, OQ 20 to 22, the ten OB rows with notes, and the two differences from the plan. It says correctly that it is not a review round.
- **status.md.** The E0 row's claims I could check hold: 9 step commits, `9ae9c6d4` to `e9473bea`; the greps; 22 decision lines; the Tasks list against task.md. The test counts (nextest 5973, doctests 3, Playwright 17) are from the implementer's `verify` run; CI is green at the same head.
- **AGENTS.md rules.** No code changes, so the size, import, match-arm, comment and duplication rules do not apply. The change doc stays `status: draft`; `cargo xtask check-change-docs` passes in CI. No living doc becomes false (plan section 9). No demo is due.
- **Security and access.** `demand.send` and `demand.answered` stay local-only (Hub and `transaction`). The envelope check (signature, signer is the EEP's issuer, kind `offer`) and taking `intent_id`/`intent_record` from the verified envelope close the forged-version path of P1. No wire method changes.

### Findings

- [x] **R1 — major.** *Where:* [change.md:426](../../changes/roym-obligations/change.md) ("The demand", step 4, "A quote": "a commitment from the issuer that names the demanded offering at its current price").
  *Problem:* E0 renamed "listing" to "offering" here, but the sentence still says a commitment *names* the offering. After M08D no commitment names an offering; the new facts row says so in this same doc ("A commitment names no offering", :230, under "Refreshed in E0"). The new OB-19 and "List price is a maximum" run the check only when the quote's hidden `terms.intent_id` is the demanded `intent_id`. Step 4 is the only place that says how the Hub builds the quote that answers a demand, and it does not say to set `terms.intent_id`. `DealTerms.intent_id` is optional (`skip_serializing_if = "Option::is_none"`). It also says "at its current price", which for an offering with variants does not say which amount.
  *Failure case:* The E4b implementer builds the quote form from step 4. The form fills one `fulfilment` at the offering's `price.amount_minor` and leaves `terms.intent_id` unset. OB-19's service tests build their own quotes with `intent_id` set and pass. In the real Hub path every redemption quote reads "price not checked", so VX-16's "list price is a maximum" never warns. For a variant offering, the issuer's form fills the "from" price, not the demanded variant's.
  *Fix:* Rewrite the quote bullet of step 4: "fills a quote: an `eep-return` from the holder, and one `fulfilment` from the issuer at the current amount of the demanded offering (the demanded variant's amount when the demand names one), with the hidden `terms.intent_id` set to the demand's `intent_id`." Add this sentence to the audit map in `review.md` and to OB-19's Hub test ("the Hub's quote form for a demand sets `terms.intent_id`").
   *Status:* Fixed (6812232). Step 4 says one `fulfilment` at the demanded
   amount, with `terms.intent_id` set. OB-19's test column names the Hub case,
   and the E0 map and the Deviations name the change.

- [x] **R2 — minor.** *Where:* [change.md:1308](../../changes/roym-obligations/change.md) (OQ 20's decision line, link `#the-eep-entry-of-an-offering-or-a-want`); the target at :409.
  *Problem:* The target is a bold lead-in ("**The `eep` entry of an offering or a want.**"), not a heading, so no anchor with that id exists. The link is broken. Every other in-doc link in OQ 20 to 22 points at a real heading.
  *Failure case:* A reader of OQ 20 clicks the link and lands nowhere; a link checker fails it.
  *Fix:* Make the paragraph a heading (`#### The `eep` entry of an offering or a want`, under "Issue", with the paragraph text below it), or point the link at `#issue`.
   *Status:* Fixed (6812232). The `eep` entry is a `####` heading with its
   paragraph below it, so the OQ 20 anchor exists. Proof: a script that
   resolves every in-doc `](#…)` link fails on the old text (`broken anchors:
   the-eep-entry-of-an-offering-or-a-want`, exit 1) and passes now (52
   anchors, exit 0).

- [x] **R3 — minor.** *Where:* [change.md:957](../../changes/roym-obligations/change.md) (the demand "Shape" note: "A demand that fails is refused when it is made and when it is filed"); the demand verify paragraph (:430) and the automatic-checks table (:432-445).
  *Problem:* On the issuer's node, "refused when it is filed" names no answer. The checks table gives each refusal an answer kind, and the doc forbids signing anything for a call that may come from any verified caller (the first two rows). A shape failure has no row and no rule, so it is open whether the node signs a coded decline.
  *Failure case:* The E4b implementer adds the shape check after the automatic checks and answers with a signed `eep-decline`. A verified caller with a fresh key sends demands with a bad `variant_id` and makes the issuer sign, store and send a decline to an address the caller picks, which is the abuse the first two rows prevent.
  *Fix:* Put the shape check into the verify step of :430 ("The node first verifies both together: … and the demand's `intent_id` and `variant_id` have the shapes of [The demand record]"), and say that a demand that fails verification gets an error in the direct reply only, with no record and no row, as for `eep-unknown`. Add the sentence to the audit map.
   *Status:* Fixed (6812232). The verify step names the shape of `intent_id`
   and `variant_id` and says a failure gets an error in the direct reply only:
   no signed record and no stored demand row, before catch-up. The E0 map and
   the Deviations name it.

- [x] **R4 — minor.** *Where:* [change.md:835](../../changes/roym-obligations/change.md) (holder-side demand rows: "one offering envelope (its payload at most 64 KiB) … grow by up to 64 KiB for every demand ever made"); the `review.md` E0 map ("up to 64 KiB").
  *Problem:* 64 KiB is the payload ceiling (`MAX_PAYLOAD_BYTES`). The kept envelope also holds the signature, other envelope fields and the delegation certificate; `card.rs:68-75` sizes a whole envelope body at up to 160 KiB with escaping. "Grow by up to 64 KiB" understates the bound that the "Rows that grow" table exists to state.
  *Failure case:* An E4b or E4c reviewer sizes the `held` collection from this row and is low by the certificate per demand; a later limit set from it is too tight.
  *Fix:* Write "one offering envelope: a payload of at most 64 KiB, plus its signature and delegation certificate", and "grow by about one envelope (a little over 64 KiB at most) for every demand ever made". Same in the E0 map.
   *Status:* Fixed (6812232). Both places now say a payload of at most 64 KiB
   plus its signature and delegation certificate, and "a little over 64 KiB at
   most" for the growth.

- [x] **R5 — minor.** *Where:* `Cargo.lock:1790` (`data-encoding-macro-internal` 0.1.19), commit `2924c74b`.
  *Problem:* The commit says it upgrades only `serde_json` (1.0.154 → 1.0.157), and the plan's "Base" says the same. It also moves `data-encoding-macro-internal`'s `syn` from 3.0.10 to 1.0.109. Its requirement is `syn >= 1, < 4`, so both are valid, but it is an unrelated downgrade that nobody asked for, and the `syn` 1.x build now serves two crates (`nom-derive-impl` and this one) instead of one. Likely a `cargo update -p serde_json` run with a different cargo than the one that wrote `main`'s lock.
  *Failure case:* None at run time (CI is green). The risk is review noise: the next `cargo update` on `main` flips it back, and a reader of the PR cannot tell from the message why `syn` changed.
  *Fix:* Re-make the lock from `main`'s: `git checkout origin/main -- Cargo.lock && cargo update -p serde_json --precise 1.0.157`, check that the diff is only the `serde_json` version and checksum, and amend or add a commit. Or keep it and say so in the commit message and the plan's "Base".
   *Status:* Fixed (02cf1f0). The lock is `main`'s plus `serde_json` 1.0.157
   only: `git diff -- Cargo.lock` shows the version and checksum lines and
   nothing else. Proof: `cargo metadata --locked` exit 0, `cargo audit` exit 0
   (no vulnerabilities), and `cargo check -p syneroym-coordinator-iroh` exit 0,
   which builds `data-encoding-macro-internal` against `syn` 3.0.10.

- [x] **R6 — minor.** *Where:* [task.md:26](task.md) (the roym-obligations row: "Confirm round in review.md."); [plan section 6.10 and exit criterion 7](slice-e0-implementation-plan.md#L793).
  *Problem:* The plan's S10 asks for "Doc review round 9 (E0 confirm)" in the change doc's `review.md`, with findings from P49, and exit criterion 7 needs it. This PR has the E0 map but no confirm round, and the review that is happening is this code review, in `slice-e0-review.md`, with R ids. task.md already says the confirm round is in `review.md`, which is not true yet.
  *Failure case:* E0 merges with exit criterion 7 unmet, or a later reader of `review.md` looks for round 9 and finds none.
  *Fix:* Treat this code review as the confirm round, and say so in one place: add a short section "Doc review round 9 (E0 confirm) — Claude Opus 5.5, 2026-12-07" to `review.md` that points to this round of `slice-e0-review.md` and holds no findings of its own; change S10 and exit criterion 7 of the plan to say the confirm round is the slice code review. Keep task.md's sentence only once that section exists.
   *Status:* Fixed (dad8ea5). `review.md` ends with "Doc review round 9 (E0
   confirm)", which points to this code review and holds no findings of its
   own. Plan section 6.10 and exit criterion 7 say the confirm round is the
   slice's code review, so task.md's sentence is now true.

- [x] **R7 — minor.** *Where:* [change.md:471](../../changes/roym-obligations/change.md) ("'Exactly one `fulfilment`' is the shape that 'agree as listed' builds. A quote with more lines reads 'price not checked' …").
  *Problem:* The plan wrote this text inside a double-quoted block and used single quotes there; E0 copied the single quotes into the doc. Everywhere else the doc writes Hub words in double quotes ("price not checked", "above the listed price"), and a Hub string is an exact label.
  *Failure case:* A grep for `"price not checked"` misses this line; a reader may think the label differs.
  *Fix:* Use double quotes for the three quoted phrases on that line.
   *Status:* Fixed (6812232). The three phrases use double quotes.
   `grep -n "'price not checked'"` finds nothing, and
   `grep -n '"price not checked"'` finds the line.

## Code review round 1 — fixes confirmed — Claude Opus 5.5 (Claude Code desktop), 2026-12-08

Checked the fix commits `02cf1f02`..`0fbddb15` against R1 to R7. Every
item is fixed as written. No new item is open.

- **R1.** Step 4 of "The demand" (change.md:428) now says one `fulfilment`
  from the issuer at the current amount of the demanded offering, the
  variant's amount when the demand names one, with the hidden
  `terms.intent_id` set to the demand's `intent_id`. Nothing in the step
  says a commitment names an offering any more. OB-19's test column adds the
  Hub case "the quote form for a demand sets `terms.intent_id`". The
  Deviations name the change.
- **R2.** The `eep` entry is now the heading "#### The `eep` entry of an
  offering or a want" (change.md:411), under "### Issue". Its slug is
  `the-eep-entry-of-an-offering-or-a-want`, which is what OQ 20's link
  (change.md:1310) names, and no other heading has that slug. The sentence
  about `issuer_address` stays in the Issue text above the new heading.
- **R3.** The verify step (change.md:432) adds the shape of `intent_id` and
  `variant_id` to the checks, and says a failure gets an error in the direct
  reply only, before catch-up, with no signed record and no stored demand
  row, as for `eep-unknown`. This matches `not-holder` and `eep-unknown` in
  the table below it, and the Deviations give the reason.
- **R4.** "Rows that grow" (change.md:837) and the E0 map in review.md both
  say a payload of at most 64 KiB plus its signature and delegation
  certificate.
- **R5.** `git diff origin/main...HEAD -- Cargo.lock` shows only the
  `serde_json` version (1.0.154 → 1.0.157) and its checksum.
  `data-encoding-macro-internal` uses `syn 3.0.10` again, as on `main`.
  `cargo metadata --locked` exits 0.
- **R6.** review.md ends with "Doc review round 9 (E0 confirm)", which points
  to this file and holds no findings. Plan section 6.10 and exit criterion 7
  say the confirm round is the slice's code review, so task.md:26 is now
  true.
- **R7.** change.md:473 uses double quotes for "Exactly one `fulfilment`",
  "agree as listed" and "price not checked". No single-quoted Hub label is
  left in the document.

`cargo xtask check-change-docs` passes. CI for `0fbddb15` was still running
when this section was written, so it is not yet proof for the fix commits.
The only code-facing change since the green run at `76a1e2dc` is the lock,
which now equals `main`'s plus `serde_json`.
