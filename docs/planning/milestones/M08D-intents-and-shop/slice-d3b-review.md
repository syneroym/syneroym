# M08D slice D3b — review

*Reader: the developer who fixes the D3b plan and writes the D3b code, and the project owner. This file holds the review findings for slice D3b (storefront, collections and links). Plan review findings are P1, P2, …. Code review findings are R1, R2, …. Ids are never renumbered.*

## Plan review round 1 — Claude Sonnet 5.5, 2026-12-03

Plan reviewed: [slice-d3b-implementation-plan.md](slice-d3b-implementation-plan.md) (written by Claude Opus 5.5), at `b7c9ed97` on `feat/m08d-d3b-storefront`.
Checkout: the main checkout (not a git worktree). `git pull` says the branch is up to date. The branch is on `origin` at the same commit. I could not read PR 412 (`gh` fails the TLS check in the sandbox), so I do not know if it is open.
This is round 1, so there are no earlier items to re-check.

**Change docs.** The prompt lists [roym-shop](../../changes/roym-shop/change.md) and [roym-multilingual](../../changes/roym-multilingual/change.md). `task.md` section 3 names the same two for D3b, so no doc is missing from the list. The plan also reads [roym-intents](../../changes/roym-intents/change.md). That is right: the intents doc owns IN-14, IN-15 and IN-17, the kind table, the names table and the admit table, and it has a D3b task (line 528) and a D3b deviation block (lines 632 to 640). The plan puts each criterion in the doc that owns it: SH-1, SH-8, SH-9, SH-10, SH-17 in the shop doc; ML-23 in the multilingual doc; IN-14, IN-15, IN-17 in the intents doc. The deviation rows that the plan calls "written now" are in all three docs, and they match plan section 2.3. I note that the IN-15 row in the intents doc repeats the sentence that P2 shows to be false, so P2's fix changes that row too.

**Summary:** 0 blocker, 3 major, 7 minor. All 10 are open.

### What was checked and found correct

- **Links to code resolve.** I read the target of about 40 `file:line` links on `main`. These are right: `api.rs:29` (`WIRE_REACHABLE` holds only `shop.image`), `app.rs:88` (`invoke` calls `admit::admit`), `method/shop.rs:87` (`SHOP_CALL_METHODS`), `shop_call.rs:31`, `image_ops.rs:52` (`Owner`), `shop_ops.rs:82` (`owner_row_serves`), `intent_ops.rs:77` to `:104`, `:106`, `:181`, `:224`, `:312`, `checks.rs:27`, `router.rs:32`, `directory.rs:23` (`DIRECTORY_SCHEMA_VERSION` is 8), `app.rs:31` (catalog 9), `person.rs:120` (`is_did_key`), `envelope.rs:224` (`content_digest`), `verdict.rs:11`, `deal.rs:66`, `record.rs:18`, `backup.rs:24`, `publication_ops.rs:58` and `:139`, `search_ops.rs:78`, `:106`, `:526`, `client_sources.rs:275`, `contract.rs:53` (`table.len() == 17`) and `:197`, `directory.rs:717` (parity 117 asserts `8`), `images_section.ts:46`, `shop_fields.ts:29`, `main.ts:149`, `listings.ts:77`, `:123`, `:341`, the backlog lines 232, 281, 588, 589, 598, `AGENTS.md:264`, `system-architecture.md:923`, `developer-guide.md:1951` and `:1955`. One small drift: the `block` helper in `listings.ts` starts at line 99 (its doc comment), not 101 (P10).
- **The size facts hold.** `listings.ts` is exactly 800 lines, and the move of `listingErrorText` and `block` (about 43 lines) leaves about 757. `intent.rs` is 586, `intent_ops.rs` 653, `publication_ops.rs` 584, `search_ops.rs` 572, `contract.rs` 711, `roym_shop_e2e.rs` 285; none of the new files or additions passes 800. None of the touched test files is on `xtask/oversized-test-files.txt`. The component sizes in section 7.4 match [task.md](task.md) section 1 (D3a "after" column).
- **Struct literals.** `rg -n 'IntentPayload \{'` finds 44 lines, as the plan says. `catalog`'s `build_payload` (`intent_ops.rs:465`) is one of them, so S2 must touch it (see P1).
- **The golden file path exists.** `crates/roym_core/src/as_listed/tests/golden_terms.json`. `IntentPayload` has no `deny_unknown_fields`, so an older node reads an offering with `links` and ignores them. Leaving `links` out when empty keeps every existing signed byte.
- **Validation order.** `validate()` ends with `attributes::check_shape` and `variants::validate` for an offering (`intent.rs:290` to `:293`). Putting the link shape check after them keeps every older refusal in place. `images::validate` is already `pub(crate)` and `pub mod images`, so the storefront can call it.
- **`withdraw` must not run the link check.** `write_version` calls `before_signing` for both `set` and `withdraw`, and the D3a fix put `check_attribute_types` in `set` only. The plan copies that pattern for `check_links` (point 6 and section 7.2), with a test. Correct.
- **Counts and numbers.** Catalog methods today: 17. D3b adds `storefront.set`, `.get`, `.verify` and `shop.resolve`: 21. The last parity scenario is 308 (`variants.rs`), so 309 to 316 are free, and 300 uses `shop.browse`, not `shop.resolve`, as its unknown method. `scenario_117` is the only place with the literal `8`. `catalog`'s version is read from the constant by `catalog_schema_version()`.
- **`directory.shop-call`.** One row in `SHOP_CALL_METHODS` is the whole buyer-side change. The method checks the name before it calls out, and refuses an answer over the cap. A remote refusal (`record-not-found`) comes back unchanged (parity 303 already shows this), so the Hub's `resolve.ts` can read `data.code`.
- **The probe covers the new row.** `every_method_answers_off_the_node_as_its_wire_rule_says` reads `WIRE_REACHABLE` itself. `assert_service_table_with_unrouted` takes the wire list as the "unrouted" list, so `shop.resolve` needs no route row, and `storefront.` needs one (it routes to `CATALOG`). Both are what the plan says.
- **The transliteration in story 70 works.** `बॉब` gives `bob` (`ॉ` is `o` in `devanagari.rs`), `के` gives `ke` and `कुर्ते` gives `kurte`. So the search `bob ke kurte` is right.
- **Image owner idea.** A storefront entry with `shown = true` and a row check on `storefronts/main` is enough: `served_by_an_owner` reads each owner's row and the row decides. `MAX_SERVE_CHECKS` is 8; a storefront entry past the eighth owner is only missed when the first eight are all stale, which the add-before and remove-after order already makes rare. No change needed.
- **Both builds.** Every new rule is in `roym_core`, `catalog` or `directory`, which both builds share. `include_str!` of the vectors file is a test-only use. I found no build-specific gap.
- **"How this is shown to an end user"** has the right shape: 5 bullets for Bob, 1 for Alice, 3 for the developer, and it says honestly that Alice sees no shop page until D5.
- **Backlog rows.** Sections 10 and 11 exist in the backlog, and "Recently resolved" exists. The plan's rows are in the right tables.

### The extra points of the prompt

The focus is "none". I spent most of the time on what the plan does not cover: the shapes of the new methods, the `catalog.import` path, the directory publish path (rate budget, replay, what an empty storefront does), what `shop.resolve` and the storefront show to a stranger, the Hub's list limit, and the demo's real flow.

### Owner questions — reviewer view

The owner answered all six on 2026-12-03 (all (a)). I do not answer for the owner. My view of each:

- **Q1 (the name travels with each publish): (a), but the owner should read P3 first.** (a) closes the backlog row with the existing index and no new hit kind. The cost is bigger than the plan says. A rename reaches a directory only with a new publish of each offering, and each publish spends one unit of the owner's publish budget at that directory (20 per 24 hours by default). A shop with more than 20 offerings cannot update its name in one day. P3 gives a fix that needs no change of the answer.
- **Q2 (own listings only in the Hub): (a).** A person cannot get another person's link and hint in D3b anyway. The Rust and two-node tests cover both kinds. The backlog row for D5 is right.
- **Q3 (a panel at the top of Listings): (a).** One note: the panel needs the person's active listings, and `intent.list` stops at 100 rows by default (P8).
- **Q4 (the fixed id `main`): (a).** A client writes the link from the DID alone. The id is not a signed field, so the resolver checks the issuer, the record type and the subject only. The plan says this; keep it in the Hub's `resolveStorefront` test.
- **Q5 (the limits): accept.** The arithmetic holds: 16 × 32 ids of about 56 bytes is about 29 KB, under the 64 KiB check. The limits count bytes, so a 128-byte name is about 42 Devanagari characters and a 64-byte section name is about 21. The existing backlog row "Text limits count bytes" covers this; the plan could name it.
- **Q6 (two PRs): (a).** The two halves share no code file, as the plan shows, and D3b2 reads a merged wire. One cost the plan could say: D3b2 cannot start until the owner merges D3b1, so the Hindi review and the story wait for that merge.

### Findings

- [x] **P1 — major.** *Where:* [D-D3b-2](slice-d3b-implementation-plan.md#L570) and [D-D3b-5](slice-d3b-implementation-plan.md#L721) (the three storefront methods); [D-D3b-3](slice-d3b-implementation-plan.md#L638) and steps [S2](slice-d3b-implementation-plan.md#L840) and [S4](slice-d3b-implementation-plan.md#L869); [input.rs:19](../../../../crates/roym_catalog/src/app/intent_ops/input.rs#L19) (`SetIntentInput`); [intent_ops.rs:385](../../../../crates/roym_catalog/src/app/intent_ops.rs#L385) (`build_payload`); [checks.rs:38](../../../../crates/roym_catalog/src/app/intent_ops/checks.rs#L38) (`refusal`); [check.rs:111](../../../../crates/roym_core/src/method/check.rs#L111) (`check_probe_unknown_fields`); [deal.rs:66](../../../../crates/roym_core/src/deal.rs#L66) (`LocalText::validate`).
  *Problem:* The plan names `storefront.set`, `storefront.get` and `storefront.verify` but gives no input or output type for any of them, and four things around them are not in any step.
  1. No type for the three methods. `service_methods!` needs one. `method_contract` requires every local method's input to refuse an unknown field (`deny_unknown_fields`) and no input or output to hold a bare `Value`. The directory's `publish_to_source` also needs to know what `storefront.get` answers when there is no storefront (the plan says `Ok(None)`, so the output is `Option<…>`), and the Hub's TypeScript needs the field names.
  2. `intent.set` takes `links`, but `SetIntentInput` has `deny_unknown_fields` and no `links` field, and `build_payload` copies each field into the payload by name (`variants: p.variants` at `:465`). No step adds the field or the copy. As planned, the Hub's `links` would be refused as an unknown field.
  3. `checks::refusal` writes `data.code`, `field`, `reason`, `attribute` and `variant` only. The plan promises `data.link`, `data.relation` and `data.intent_id` (section 6.12) and does not say where they come from. The four save-time codes (`link-relation`, `link-target`, `link-hint-required`, `link-unknown`) need the owner's DID and the `intents` rows, so they cannot be `IntentError` variants from `roym_core`; the plan does not say what they are.
  4. `StorefrontPayload::validate` mixes three error sources: `LocalText::validate` returns `TranslationError`, `images::validate` returns `IntentError`, and the plan's own codes (`storefront-name`, `collections-too-many`, …) are neither. The plan does not name the error type or map the other two into it.
  *Failure case:* The coder invents the shapes. The Hub (D3b2) and the directory then depend on shapes that no reviewer has seen, and the first `method_contract` run fails on a missing `deny_unknown_fields` or a `Value`. `intent.set` with `links` answers `invalid_params: unknown field "links"`.
  *Fix:* Add to D-D3b-5 a table of the three methods, each with its input and output type. For example: `storefront.set` takes the storefront's input fields (`name`, `lang`, `about`, `images`, `collections`, `featured`, `shop_address`) and answers `{ record_id, version_count }`; `storefront.get` takes `NoParams` and answers `Option<StorefrontGetOutput { envelope, record_id, updated_at_secs, version_count }>`; `storefront.verify` takes `VerifyInput` and answers `RecordVerdict<StorefrontPayload>`. Say that the local inputs have `deny_unknown_fields`. In S2 add `StorefrontError` (a new enum in `storefront/error.rs`, with `code()` and `field()` like `IntentError`) and say how `TranslationError` and the image refusal map into it. In S4 add: `SetIntentInput.links`, the copy in `build_payload`, a `data_link()` and `data_relation()` pair (or a small struct the catalog builds), and say that `check_links` builds its four `Response`s in `catalog` with the data keys of section 6.12. Add the tests `intent_set_takes_links` and one `method_contract` row per new method that proves the unknown-field rule.
  *Status:* Fixed (dd83627).

- [x] **P2 — major.** *Where:* [D-D3b-3, "Save-time"](slice-d3b-implementation-plan.md#L665) (`link-unknown`: "any status"); [D-D3b-5](slice-d3b-implementation-plan.md#L736) (`storefront-intent-unknown`: "any status"); [D-D3b-4](slice-d3b-implementation-plan.md#L711) and the [IN-15 deviation row](../../changes/roym-intents/change.md) ("so a caller cannot learn that a draft exists"); [intent.rs:432](../../../../crates/roym_core/src/intent.rs#L432) (`derive_intent_id`).
  *Problem:* The plan says one not-found answer for every case means "a caller cannot learn that a draft exists". The design then lets the owner put a draft's `intent_id` into the storefront (collections, featured) and into the `links` of an offering. The storefront has no status, so it is served to anyone as soon as it is saved, and an active offering is public. So any stranger can read the id of a draft.
  An `intent_id` is `content_digest("int_", {issuer, kind, slug})` and the issuer DID is public. A slug is a short readable word. So a stranger can compute the id for a guessed slug such as `autumn-launch` and see that Bob has a draft with that slug.
  *Failure case:* Bob adds a draft "autumn-launch" to a section of his storefront while he prepares it. Alice fetches `roym:<bob>/storefront/main`, takes the id, computes `derive_intent_id(bob, offer, "autumn-launch")` and gets the same id. `shop.resolve` says `record-not-found` for it, but the storefront has already told her that it exists.
  *Fix:* Keep the invariant and enforce it where the id becomes public.
  - `storefront.set`: every id in `collections` and `featured` must name an `intents` row of kind `offer` and status `active` (`storefront-intent-unknown`, say "active" in the code's message). A later withdrawal can leave the id in place; it was public already.
  - `intent.set`: when the version being saved is `active`, each link to the owner's own offering must name an `active` offering of kind `offer`; a `draft` offering may still link to a draft. Say so in D-D3b-3.
  - Change the IN-15 row in the intents doc and the D-D3b-4 sentence to: "…and the storefront and links name only offerings that were active when they were saved".
  - Add tests: `a_draft_id_in_a_collection_is_refused`, `an_active_offering_cannot_link_to_a_draft`, `a_draft_may_link_to_a_draft`.
  *Status:* Fixed (dd83627).

- [x] **P3 — major.** *Where:* Q1 and its "cost of (a)" sentence ([plan lines 196 to 201](slice-d3b-implementation-plan.md#L196)); [section 8](slice-d3b-implementation-plan.md#L1224) (the stale-name backlog row); [publication_ops.rs:139](../../../../crates/roym_directory/src/app/publication_ops.rs#L139) (`publish`); [check_not_stale](../../../../crates/roym_directory/src/app/publication_ops.rs#L284); [roym-multilingual ML-23 deviation](../../changes/roym-multilingual/change.md).
  *Problem:* The plan says the cost of Q1 (a) is "a stale name until the next publish of each offering". That is true, but it leaves out that every publish spends the owner's publish budget. `directory.publish` calls `check_rate_limit` and `record_publication_and_prune` for every non-withdraw publish, including a publish of the same signed version (`check_not_stale` lets the same `record_id` through). The default is 20 publishes per 24 hours for one `published_by`. The owner chose (a) without this fact.
  *Failure case:* Bob has 30 published offerings and renames his shop. The Hub has one publish button per row. After 20 publishes the directory answers a rate-limit refusal. The other 10 offerings keep the old name in the search index for another day, and nothing tells Bob which ones. The same limit also blocks Bob's ordinary new publishes that day.
  *Fix:* Do two things.
  1. State the cost in Q1, in the backlog row (section 8) and in the ML-23 deviation: "a rename needs one publish per offering, and each one spends the daily publish budget".
  2. Offer the owner one small code change as option (a'), so the plan is not stuck on the cost: in `directory.publish`, a publish whose `record_id` equals the stored row's `record_id` only refreshes the row (the offering bytes are the same, so the directory does not grow), so it skips `check_rate_limit` and `record_publication_and_prune`. Add the tests `a_republish_of_the_same_version_with_a_new_shop_name_is_not_rate_limited` and `a_new_version_still_spends_the_budget`. If the owner declines (a'), keep the text of step 1 only.
  *Status:* Fixed (dd83627).

- [x] **P4 — minor.** *Where:* [step S10](slice-d3b-implementation-plan.md#L942), steps 3 and 5; [70-roym-shop.spec.ts:132 to :182](../../../../crates/substrate/tests/e2e/demo/70-roym-shop.spec.ts#L132).
  *Problem:* Step 3 says "publish the kurta to Alice's directory again". The existing story publishes to **Bob's own** directory (`bob.directoryDid`, after `ensureOwnSynOrg` and `issueOwnCredential`), and Alice adds Bob's directory as a search source. Bob is not a member of Alice's directory, so a publish there fails. Step 5 also forgets that the second story's Alice context is closed in its `finally`, so a third test starts with a new browser context that must log in again (`loginWithDelegatedKey`) before it opens "Directory". Alice's node keeps the source, so she need not add it again.
  *Failure case:* A coder who follows the text writes `.publish-directory-did` with `ALICE_DIRECTORY_DID`, and the step shows `listing-published` never, or a membership refusal.
  *Fix:* Rewrite step 3 as "the same Publish action as the second test, with `BOB_DIRECTORY_DID`; the row's `.publish-status` shows `listing-published`". In step 5 say: "open a new Alice context, log in with her delegated key, open Directory (her node still has Bob's directory as a source), search `bob ke kurte`". Say where `listingTitle` and `listingId` come from (the module state the second test sets), so the new test runs after it in one file, and name that the test is skipped if run alone.
  *Status:* Fixed (dd83627).

- [x] **P5 — minor.** *Where:* [D-D3b-5, "Backup"](slice-d3b-implementation-plan.md#L754); [backup.rs:42 to :135](../../../../crates/roym_catalog/src/app/backup.rs#L42); [owners.rs:77](../../../../crates/roym_catalog/src/app/image_ops/owners.rs#L77) (`update_after_import`).
  *Problem:* The plan says `import` "verifies each storefront row … and runs the owner update with the owner id `storefront`" and that `update_after_import` "takes the owner id unchanged". Three details do not fit the code.
  1. `update_after_import(host, intent_id, prior: Option<&IntentPayload>, next: &IntentPayload)` takes an `IntentPayload` and computes `shown` from its kind and status. A storefront payload cannot be passed to it. A twin for `StorefrontPayload` (`shown` always true) is needed, as the plan did for `hashes`.
  2. The import takes the row's `id` from the bundle and never checks it against the payload. For an intent the id is the digest in the payload. For a storefront the only valid id is `main`; any other id puts the row where `shop.resolve` and the serving check never look, and the storefront is silently lost. A bundle may also hold more than one storefront row.
  3. `export` calls `ensure_intents` before it reads the collection. The storefront collection needs `ensure_storefronts` there too, so a node with no storefront exports an empty section rather than an error.
  *Failure case:* A hand-edited bundle holds a storefront row with the id `x`. The import says success and `shop.resolve` answers `record-not-found` for the storefront.
  *Fix:* In D-D3b-5 add: the storefront section must hold at most one row, with the id `main` (otherwise `invalid_params`); the verify step also checks `subject == issuer == owner`; `update_after_import` gets a storefront twin; `export` calls `ensure_storefronts`. Add `an_imported_storefront_with_another_id_is_refused` and `a_bundle_with_two_storefronts_is_refused` to `contract_storefront.rs`.
  *Status:* Fixed (dd83627).

- [x] **P6 — minor.** *Where:* [D-D3b-1](slice-d3b-implementation-plan.md#L506); [envelope.rs](../../../../crates/signed_record/src/envelope.rs) (`Envelope::record_id`); [verdict.rs:11](../../../../crates/roym_core/src/verdict.rs#L11) (`RecordVerdict.record_id`).
  *Problem:* Three small things in the grammar.
  1. The struct field `RecordLink.record_id` holds the stable id (`intent_id`, or `main`). In this code base "record id" already means the id of one signed version: `Envelope::record_id()`, `IntentRow.record_id`, `RecordVerdict.record_id`, `IntentWriteOutput.record_id`. A coder who compares the link's `record_id` with the verdict's `record_id` writes a bug that no test of the plan catches (the resolver tests compare `intent_id`).
  2. `MAX_LINK_LEN` is in **bytes**. JavaScript's `string.length` counts UTF-16 units. A text with multi-byte characters that is under 256 units and over 256 bytes is `too-long` in Rust and something else in the Hub. The plan does not give the order in which the six errors are checked, so the two parsers may answer different words for one bad text, and the shared vectors file (`error` word per row) would fail.
  3. The vectors list "about 20 rows" without naming the edge cases.
  *Failure case:* The Hub reads `link.length > 256` and answers `record-id` for a 300-byte text with Devanagari characters, where Rust answers `too-long`; the vectors test fails in one language only.
  *Fix:* Rename the field `id` (JSON in the vectors file: `id`). State the order: `too-long` (bytes: `new TextEncoder().encode(text).length` in the Hub), `scheme`, `parts`, `did`, `record-type`, `record-id`. List the vector rows that must exist: empty text, only `roym:`, upper-case scheme, a space at either end (not trimmed), a fourth `/` part, a trailing `/`, a DID with `:` after the key part, a DID of 121 characters, an upper-case record type, an id of 81 characters, a multi-byte text under 256 characters and over 256 bytes, and exactly 256 bytes (valid).
  *Status:* Fixed (dd83627).

- [x] **P7 — minor.** *Where:* [D-D3b-6](slice-d3b-implementation-plan.md#L763); [publication_ops.rs:284](../../../../crates/roym_directory/src/app/publication_ops.rs#L284) (`check_not_stale`).
  *Problem:* D-D3b-6 does not say what happens in three cases, and has no test for them.
  1. A later publish of the same offering that carries **no** storefront. The new `PublicationRow` is written with `shop_name: None`, so the name is cleared. That may be right (the owner removed the storefront, or the catalog answered a refusal), but the plan says "a newer directory that gets no storefront indexes as today" and does not say the old name is dropped.
  2. A storefront that is **older** than the one stored. `check_not_stale` guards the offering only. `directory.publish` is open to any verified caller. Anyone who holds Bob's current offering and an **old** storefront of Bob can publish both; the directory then indexes the old name. The signature is valid, so `storefront-mismatch` does not fire.
  3. `storefront.get` answering a refusal (a catalog older than this build) is treated as "no storefront" without a trace.
  *Failure case:* Bob renames his shop from "Bob's kurtas" to "Bob and Sons". A third party, a member of the same directory, republishes an old copy. A search for the old name finds Bob's offerings again.
  *Fix:* State the rule for each case in D-D3b-6. For case 2 keep `storefront_issued_at_secs` in the row and refuse (or ignore) a storefront whose `issued_at_secs` is older than the stored one for that offering (a `Some` stored name with an older storefront keeps the newer name). Add tests: `a_publish_with_no_storefront_clears_the_shop_name`, `an_older_storefront_does_not_replace_a_newer_name`, `reindex_keeps_the_shop_name` (already in the plan). Bump nothing extra: `directory` is already 9.
  *Status:* Fixed (dd83627).

- [x] **P8 — minor.** *Where:* [D-D3b-7](slice-d3b-implementation-plan.md#L799) ("It loads `storefront.get` and `intent.list` once"); [intent_ops.rs:583 to :600](../../../../crates/roym_catalog/src/app/intent_ops.rs#L583) (`list`: default `limit` 100, sorted by update time, all statuses).
  *Problem:* The panel's tick lists come from `intent.list`, which stops at 100 rows by default and includes drafts and withdrawn offerings. A shop with more than 100 listings cannot tick the older ones, and the person is offered offerings that P2's fix refuses (drafts) or that a buyer cannot open (withdrawn). The limits allow up to 512 ids (16 × 32), which one list of 100 cannot fill.
  *Failure case:* Bob has 140 listings. His oldest 40 never appear in the panel. He cannot put them in a section, and no message says why.
  *Fix:* The panel calls `intent.list` with `status: "active"` and a `limit` that covers the shop (for example 500), and says in a Hub test what the panel shows when the list is cut (a short note "showing the first 500"). Add the row `the panel offers only active listings` to `storefront_editor.test.ts`.
  *Status:* Fixed (dd83627).

- [x] **P9 — minor.** *Where:* [D-D3b-4](slice-d3b-implementation-plan.md#L688), steps 2 and 3; [signing::owner_did use at intent_ops.rs:106](../../../../crates/roym_catalog/src/app/intent_ops.rs#L106); [intent.rs:160](../../../../crates/roym_core/src/intent.rs#L160) (`RelationshipTerms.open_to`, "stating the rule, not enforcing it"); [IN-15 row](../../changes/roym-intents/change.md).
  *Problem:* Two small gaps in what a stranger can learn from `shop.resolve`.
  1. Step 2 reads the owner DID with `signing::owner_did`. The plan does not say what a node with no recorded owner (`CertificateError::NoOwner`) answers. By the plan's own rule it must be `record-not-found`, not an `internal_error`, or a stranger can tell a fresh node from a used one.
  2. An active offering with `open_to` set to `members`, `referral` or `past-counterparties` is served to anyone who has the link and the hint, as an image of it is today and as a directory hit is. The field only states a rule; nothing enforces it. This is not new, but `shop.resolve` is the first method that returns the whole envelope off the node, so the doc should say it.
  *Fix:* In D-D3b-4 add step 2's second sentence ("a node with no owner answers `record-not-found`") and a test row in `shop_resolve_answers_not_found_for_each_hidden_case`. Add one sentence to the IN-15 deviation row and to the developer guide's "shop methods": "`shop.resolve` serves an active offering to any caller, whatever its `open_to` says; `open_to` is a stated rule, not a gate".
  *Status:* Fixed (dd83627).

- [x] **P10 — minor.** *Where:* [section 7.1](slice-d3b-implementation-plan.md#L1001) (tests for `storefront.*` and `shop.resolve`); [shapes_catalog.rs](../../../../crates/roym_web/tests/method_contract/shapes_catalog.rs); `crates/roym_web/tests/method_shapes/` (253 files, for example `intent_get_found.json`, `directory_shop_call_image.json`); [section 6.12](slice-d3b-implementation-plan.md#L972) and [step S4](slice-d3b-implementation-plan.md#L869); [section 6.9](slice-d3b-implementation-plan.md#L930).
  *Problem:* The `method_contract` suite has a snapshot of the shape of each method's answer (`assert_shape("intent_get_found", …)`, checked against `method_shapes/<case>.json`; a missing file panics). Every earlier slice that added a method added its shape cases (the image methods have `intent_image_part.json`, `intent_image_get.json`, `directory_shop_call_image.json`). The plan adds four methods and never mentions the shape cases, and it does not say that `links`, left out when empty, keeps `intent_get_found.json` unchanged. The IN-1 guard (`old_record_word.rs`) also reads the whole `method_shapes` folder, so the new files must pass it.
  *Fix:* In S6 add: shape cases `storefront_set_new`, `storefront_get_found`, `storefront_get_missing`, `storefront_verify_good`, `shop_resolve_offering`, `shop_resolve_storefront`, `directory_shop_call_resolve`, written with `UPDATE_METHOD_SHAPES=1` and read through; and the check "no existing shape file changes" (`git diff --exit-code crates/roym_web/tests/method_shapes` apart from the new files). Add the file names to the exit criteria in section 10. Also fix the small drift in step S8: the `block` helper starts at `listings.ts:99` (its doc comment), not `:101`.
  *Status:* Fixed (dd83627).
  *Note:* The shape cases are in S6 and section 10. The `block` line drift is not applied: on this tree the helper's doc comment starts at `listings.ts:101`, so S8 keeps `:101`.

## Plan review round 2 (confirm) — Claude Sonnet 5.5, 2026-12-03

Plan reviewed: [slice-d3b-implementation-plan.md](slice-d3b-implementation-plan.md) at `c8c3cd0e` (fix commit `dd836273`, close commit `c8c3cd0e`). Same checkout, branch up to date. I read the whole diff of the plan and of the three change docs since `d9152727`, and checked each fix against the code.

**Summary:** P1 to P10 are confirmed fixed. 4 new minor items (P11 to P14). **4 open** (0 blocker, 0 major, 4 minor).

### Fixed items, checked

- **P1 confirmed.** D-D3b-5 now has a table of the three methods. `StorefrontSetInput` has `deny_unknown_fields`; `storefront.get` answers `Option<StorefrontGetOutput>`; `storefront.verify` takes `VerifyInput` and answers `RecordVerdict<StorefrontPayload>`, which holds no bare `Value`, so the method-table check in `check.rs` passes. D-D3b-2 adds `StorefrontError` and the mapping of `TranslationError` and the image refusal. S4 adds `SetIntentInput.links`, the copy in `build_payload`, and `check_links` with its own `Response`s. The unknown-field tests are in section 7.1. One part of the old item is not closed: `link-shape` still promises `data.link` (P14).
- **P2 confirmed.** Storefront ids need `kind: offer` and `status: active`; an active offering links only to an active own offering, and a draft may link to a draft. The IN-15 row, the shop doc's SH-8 and SH-9 rows and D-D3b-4 say the same, and 6.12 has the three new tests. The cases hold: a draft becomes public only when it is saved as active, and that save runs the check.
- **P3 confirmed, with one open question about the new option (a').** Q1's cost text, the backlog row and the ML-23 and shop deviations now name the budget cost. (a') is written as the recommended refinement and says how S5 changes if the owner declines it. See my view below and P13.
- **P4 confirmed.** Step 3 uses `BOB_DIRECTORY_DID`, step 5 opens a new Alice context and logs in, and the new test is serial and skips itself without `listingId`.
- **P5 confirmed.** At most one row with id `main`, `subject == issuer == owner`, the storefront twin of `update_after_import`, `ensure_storefronts` on export, and two new tests.
- **P6 confirmed.** The field is `id`, the error order is written, the Hub counts bytes with `TextEncoder`, and the vector rows are listed.
- **P7 confirmed as written, but one rule has a side effect (P13).** No-storefront and older-storefront rules and tests exist.
- **P8 confirmed.** `{ status: "active", limit: 500 }`, the note at 500 rows, and a test row. The note's message is missing from the Hindi list (P12).
- **P9 confirmed.** `NoOwner` answers `record-not-found` with a test row, and the `open_to` sentence is in D-D3b-4, the IN-15 and SH-17 rows and the developer guide item.
- **P10 confirmed, and I was wrong about the drift.** The `block` doc comment starts at `listings.ts:101` (I miscounted lines in round 1), so S8's `:101` is right. The seven shape cases are in S6, 7.2 and the exit criteria.

### New open question: option (a')

The owner accepted Q1 (a) before (a') existed and has not answered (a'). I do not answer for the owner. My view: **accept (a'), with the rule of P13.** A same-version refresh adds no row and no bytes, so it needs no budget unit. The plan builds it as the recommended branch and keeps a clean way to drop it (S5 skips the branch and its two tests), which is the right shape for an unanswered question.

**Owner answer (2026-12-03): (a'), with the rule of P13.** Q1 in the plan records it, S5 builds the same-version branch, and P13 keeps the stored name when a publish sends no storefront.

### Findings

- [x] **P11 — minor.** *Where:* [step S2](slice-d3b-implementation-plan.md#L972) ("`method/mod.rs` gains `pub mod storefront;`"); [AGENTS.md](../../../../AGENTS.md) (module layout); [method.rs](../../../../crates/roym_core/src/method.rs).
  *Problem:* `roym_core` has `method.rs` beside `method/`; there is no `method/mod.rs`, and `mod.rs` is never used under `src/`. A coder who follows S2 literally creates the forbidden file.
  *Failure case:* `cargo xtask check-module-layout` fails on the new `method/mod.rs`, and the module is declared twice.
  *Fix:* Write "`method.rs` gains `pub mod storefront;`".
  *Status:* Fixed (5dbece04).

- [x] **P12 — minor.** *Where:* [section 7.5](slice-d3b-implementation-plan.md#L1326); [D-D3b-7](slice-d3b-implementation-plan.md#L927) and section 7.1 ("showing the first 500").
  *Problem:* P8's fix adds a user-visible note, "showing the first 500", but the list of new messages in 7.5 does not name a key for it, and its count ("about 26") is unchanged. The note needs an English and a Hindi text, and the owner reads every new Hindi message before the merge.
  *Failure case:* The note is written as a literal string in the TypeScript, or its Hindi text reaches the owner's review late.
  *Fix:* Add a key (for example `shop-list-truncated`, with the number as a Fluent variable) to the 7.5 list and make the count 27.
  *Status:* Fixed (5dbece04).

- [x] **P13 — minor.** *Where:* [D-D3b-6, "A publish with no storefront clears the name"](slice-d3b-implementation-plan.md#L876) and ["A republish of the same signed version"](slice-d3b-implementation-plan.md#L889); [publication_ops.rs:139](../../../../crates/roym_directory/src/app/publication_ops.rs#L139) (`publish` is open to any verified caller).
  *Problem:* Two rules combine into a way to erase a shop name for free. The plan says a publish with no storefront clears the name "for an owner who removed the storefront". But a storefront cannot be removed (it has no status, and the plan says so in section 11), so "no storefront" never means "removed"; it only means "this publisher did not send one". With (a'), a republish of the same version also skips the budget. So any verified caller who holds Bob's current offering can publish it with no storefront, as often as they like, and clear Bob's name from the index. Bob can repair it with his own free republish, but nothing stops the next wipe.
  The same rule has a second gap: (a') says what is skipped but not that `require_member` still runs. It sits before the rate limit in `publish`, so it probably does, but the plan should say so.
  *Failure case:* A member of Bob's directory republishes Bob's offering with no storefront every minute. A search for Bob's shop name finds nothing.
  *Fix:* Change the rule to: a publish with no storefront **keeps** the stored `shop_name` and `storefront_issued_at_secs` (the name moves forward only, through a newer storefront). Change the test to `a_publish_with_no_storefront_keeps_the_shop_name`. Update the shop doc's "A publish with no storefront clears the stored name" sentence. State in (a') that `require_member` and the staleness check still run before the skip.
  *Status:* Fixed (5dbece04).

- [x] **P14 — minor.** *Where:* [D-D3b-3, "Shape"](slice-d3b-implementation-plan.md#L714) ("`link-shape` with `data.link`"); [step S4](slice-d3b-implementation-plan.md#L1011) ("`checks::refusal` keeps its five keys"); [checks.rs:38](../../../../crates/roym_catalog/src/app/intent_ops/checks.rs#L38) (`refusal`).
  *Problem:* The shape refusals (`link-shape`, `links-too-many`) come from `validate`, and `intent.set` answers them through `checks::refusal`. The plan promises `data.link` for `link-shape` and also says `refusal` keeps its five keys (`code`, `field`, `reason`, `attribute`, `variant`). Both cannot hold. P1's fix gave the four save-time codes their own helper, but `link-shape` is not one of them.
  *Failure case:* `intent.set` with a bad link answers `link-shape` with no `data.link`, and the Hub cannot say which link is wrong. A test that expects `data.link` fails.
  *Fix:* Choose one. Either add `IntentError::data_link()` and a sixth key `link` in `refusal` (and say so in S4 and in the `checks.rs` size note), or drop `data.link` from `link-shape` and name the link in the message and in `reason`. The first matches D3a's `data.attribute` and `data.variant`.
  *Status:* Fixed (5dbece04).

## Plan review round 3 (confirm) — Claude Sonnet 5.5, 2026-12-03

Plan reviewed: [slice-d3b-implementation-plan.md](slice-d3b-implementation-plan.md) at `dfb859c0` (fix commit `5dbece04`, close commit `dfb859c0`). Same checkout, branch up to date. I read the diff of the plan, the shop doc and the multilingual doc since `97e683ae`, and searched the plan for left-over text of the old rules (`clears`, `declines`, `mod.rs`, "showing the first 500", "has not answered"): none is left except the rule text in section 0 that forbids `mod.rs`.

**Summary:** P11 to P14 are confirmed fixed. No new findings. **0 open** (0 blocker, 0 major, 0 minor).

### Fixed items, checked

- **P11 confirmed.** S2 now says "`method.rs` gains `pub mod storefront;`". `crates/roym_core/src/method.rs` exists and there is no `method/mod.rs`.
- **P12 confirmed.** D-D3b-7 and section 7.1 name `shop-list-truncated`. Section 7.5 lists it with the count as a Fluent variable, and the count is now "about 27" (26 plus one).
- **P13 confirmed.** A publish with no storefront keeps the stored `shop_name` and `storefront_issued_at_secs`; the test is `a_publish_with_no_storefront_keeps_the_shop_name` (section 7.1). The rule "a name moves forward only through a newer storefront" holds together with the older-storefront rule. Option (a') now says that the offering's verification, `validate_publishable`, `check_not_stale` and `require_member` still run, and the budget is skipped after them. That matches the order in `publish`. The "no storefront" text is changed in section 4, D-D3b-6, the shop doc and the ML-23 row, with no old wording left.
- **P14 confirmed.** S2 adds `data_link()` on `IntentError::LinkShape`; S4 gives `checks::refusal` a sixth `link` key from it, and the file-size notes (+18 and +48 lines) match. D-D3b-4 and section 6.12 now say `link-shape` carries `data.link` in `validate`, `intent.set` and `shop.resolve`, each with a test.
- **Owner answer on option (a').** The plan (Q1, "Owner answers", S5) and the review file record "owner answer (a'), 2026-12-03, with the rule of P13". I rely on that record; I cannot see the owner's answer myself. The shop and ML-23 rows cite it too. One non-blocking note: the "owner's answers" lines at the end of the deviation blocks in the shop and multilingual docs still say "Q1 (a) … each the plan's recommendation". The rows above them state the (a') answer, so nothing is false; the fix session can add "and Q1's option (a')" to those two lines when it next touches them.

### Findings

No new findings.

**0 open.**
