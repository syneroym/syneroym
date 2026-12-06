# M08D: Intents and shop

*Reader: developers who build this sub-milestone, and the project owner.*

**Status: done (2026-12-06). Every slice is merged; D5b and the close-out audit (section 9) merge together in PR #417. The owner answered every question in section 6 on 2026-11-30.** Progress is in [status.md](status.md). Milestone overview and order: [M08-overview.md](../M08-overview.md).

## Goal

Offerings and wants become one **intent** record, with **in-return terms**: what an offering accepts, and what a want can give. Every participant gets a **shop**: images, attributes, variants, sections (collections), links between offerings, and one **browse query** that works on one shop and at a directory.

Both parts reshape today's `listing` record, so they are built together, once.

Terms: an **intent** is an offering or a want. An **offering** is today's `listing`. A **want** is the mirror of an offering: what a participant needs. See the [Value Exchange](../../changes/roym-value-exchange/change.md) change, section "Terms", and the [shop](../../changes/roym-shop/change.md) change, which defines attribute, facet, variant, collection, storefront and record link.

**Demo** (owner confirmed, 2026-11-30, section 6, question 4)**:** a new story `demo/70-roym-shop.spec.ts`. Bob publishes an offering with an image, a fabric attribute and two sizes. Alice opens Bob's shop, filters by size, sees the image, and taps "Agree as listed" on size M. D2 starts the story (the image). D3a adds the attribute and the sizes. D5 adds the shop page, the filter and the tap. D1 extends story 50: the quote form fills from what the offering accepts in return.

## Change docs

Read them first. Each slice below names the change docs it builds part of.

| Change doc | Status | Criteria built here |
| --- | --- | --- |
| [roym-intents](../../changes/roym-intents/change.md) | done (M08D). The owner answered its eight questions on 2026-11-30 (all recommendations accepted). Review round 1 is folded in ([review.md](../../changes/roym-intents/review.md)). | `IN-1` to `IN-18` |
| [roym-shop](../../changes/roym-shop/change.md) | done (M08D). Review round 1 is folded in ([review.md](../../changes/roym-shop/review.md)). The owner answered its question 4 on 2026-11-30: `directory` makes the outbound shop call (`directory.shop-call`). | `SH-1` to `SH-17`. `SH-5` is mostly built in M08B (section 2). Browse across many directories through the federated query library is M08F (section 5). |
| [roym-value-exchange](../../changes/roym-value-exchange/change.md) (overview) | draft | `VX-1`, and `VX-4` for the record only, through the intents doc |
| [roym-agreements](../../changes/roym-agreements/change.md) | done (M08C) | The M08D parts of `AG-44`, `AG-45`, `AG-48` (and `VX-54`) that M08C's task.md, section 5, lists |
| [roym-intent-matching](../../changes/roym-intent-matching/change.md) | draft | `IM-1`, and `IM-2` for the record only. Everything else is M08F. |
| [roym-multilingual](../../changes/roym-multilingual/change.md) | done (M08B) | The rest of `ML-23` (a shop name in any script) and `ML-26` (the hook points for offering, want and storefront display), as two backlog rows say |

The intents doc is the module doc for this sub-milestone. It is written in D0 and reviewed by a different tool before the D1 plan (session strategy, section 4A). Its file name and branch are set by the owner: `docs/planning/changes/roym-intents/change.md`, on `docs/roym-intents-change-doc`.

## 1. Shared parts

| # | Shared part | Used by | Built in |
| --- | --- | --- | --- |
| W1 | **Intent record types** in `roym_core`: the kind (`offer` or `want`), in-return terms (`accepts` on an offering, `gives` on a want), the want's fields (category, required attribute values, approximate area, time window, close time, optional budget). | Every later slice; wants and matching in M08F | D1 |
| W2 | **Image reference** in `roym_core` (`hash`, `media_type`, `width`, `height`, `bytes`, `thumb_hash`, `alt`, `lang`) and the read of an image by hash. | Offerings (D2), storefront (D3b), directory thumbnails (D4), Hub (D5) | D2 |
| W3 | **Wire read gate on `catalog`**: a named table of read-only methods that other nodes may call, as `directory` has (`roym_core::admit::admit` with `api::WIRE_REACHABLE`, `crates/roym_directory/src/app.rs:218`). Every other `catalog` method stays local-only. The intents doc writes its bounds (section 6, question 5). | Image by hash (D2), record resolve (D3b), shop browse (D4) | D2 |
| W4 | **Record link** grammar and parser (`roym:<owner-did>/<record-type>/<record-id>`), in `roym_core` and the Hub. | Links and collections (D3b), offering page (D5); later evidence (M08G) | D3b |
| W5 | **Browse query** type and one evaluator over a set of offerings, shared by `catalog` (one shop) and `directory` (many shops). | D4, D5; hard filters in M08F | D4 |

**Component size limit.** The M08B rule stays (see [M08B task.md](../M08B-language-and-structure/task.md), section 1). Each slice that changes a `roym_*` crate reports the size of every Roym component for `wasm32-wasip2`, before and after, from one build folder. A component with no new record code may grow by at most 40 KB. A component with new record code may grow by at most 15%. Over a limit, stop and tell the owner. The start values are the "after" column of M08C's C7b table (for example `catalog` 960,811 bytes, `directory` 1,504,735 bytes). The main risk is an image library in `catalog` (D2).

**D1a component sizes** (release `wasm32-wasip2`, one `target/` folder, measured 2026-12-01). The "before" column is the merge base of this branch with `main` (`e2660901`), built from a worktree that shares this `target/` folder. The plan first copied the C7b table as the start value, but PR #402 changed `transaction` after C7b, so its start value here is lower.

| Component | Before (bytes) | D1a after (bytes) | Change (bytes) |
| --- | --- | --- | --- |
| `conversation` | 1,068,391 | 1,068,391 | 0 |
| `profile` | 783,714 | 783,710 | −4 |
| `transaction` | 2,886,364 | 2,886,230 | −134 |
| `catalog` | 960,628 | 960,538 | −90 |
| `directory` | 1,504,544 | 1,504,348 | −196 |
| `scheduling` | 716,633 | 716,632 | −1 |
| `web` | 311,299 | 311,299 | 0 |

Every component is within its +40 KB limit.

**D1b component sizes** (release `wasm32-wasip2`, one `target/` folder, measured 2026-12-01). The "before" column is the D1a "after" column above, which is this branch's merge base with `main` (`d634d16e`). `catalog`, `directory` and `transaction` call the new record code, so their limit is 15%; the others stay on +40 KB.

| Component | Before (bytes) | D1b after (bytes) | Change (bytes) | Limit |
| --- | --- | --- | --- | --- |
| `conversation` | 1,068,391 | 1,069,028 | +637 | +40 KB |
| `profile` | 783,710 | 783,639 | −72 | +40 KB |
| `transaction` | 2,886,230 | 2,937,258 | +51,028 | 15% |
| `catalog` | 960,538 | 1,084,691 | +124,153 | 15% |
| `directory` | 1,504,348 | 1,560,798 | +56,450 | 15% |
| `scheduling` | 716,632 | 716,776 | +144 | +40 KB |
| `web` | 311,299 | 311,324 | +25 | +40 KB |

Every component is within its limit. The Hub main script (`gzip -9`) went 85,822 -> 86,624 bytes (+802, limit +5 KB), and the Hindi catalog went 19,287 -> 19,577 bytes (+290, limit +1 KB). The "before" values are built at `d634d16e` in the same folder.

**D2 component sizes** (release `wasm32-wasip2`, the same `target/` folder,
measured 2026-12-02). The "before" column is the D1b "after" column above.

| Component | Before (bytes) | D2 after (bytes) | Change (bytes) | Limit |
| --- | --- | --- | --- | --- |
| `catalog` | 1,084,691 | 1,233,614 | +148,923 | 15% (about +162,700) |
| `directory` | 1,560,798 | 1,587,480 | +26,682 | 15% |
| `transaction` | 2,937,258 | 2,948,273 | +11,015 | 15% |
| `conversation` | 1,069,028 | 1,069,028 | 0 | +40 KB |
| `profile` | 783,639 | 785,824 | +2,186 | +40 KB |
| `scheduling` | 716,776 | 716,776 | 0 | +40 KB |
| `web` | 311,324 | 311,324 | 0 | +40 KB |

Every component is within its limit. `catalog` carries the header walk and the
four image methods, so it grew the most: 13.7% of its own size, 13,800 bytes
under the 15% limit. The Hub main script (`gzip -9`) went 86,624 -> 90,149
bytes (+3,525, limit +5 KB), and the Hindi catalog went 19,577 -> 20,018 bytes
(+441, limit +1 KB). The Hub's own bundle is unchanged in kind; the growth is
the images block, the shop address field and the shop read.

**D3a component sizes** (release `wasm32-wasip2`, the same `target/` folder, measured 2026-12-02). The "before" column is built at `main` (`bc252b03`) in the same folder.

| Component | Before (bytes) | D3a after (bytes) | Change (bytes) | Limit |
| --- | --- | --- | --- | --- |
| `catalog` | 1,233,907 | 1,306,909 | +73,002 | 15% (about +185,000) |
| `directory` | 1,587,480 | 1,601,066 | +13,586 | 15% |
| `transaction` | 2,948,273 | 2,965,417 | +17,144 | 15% |
| `conversation` | 1,069,028 | 1,069,028 | 0 | +40 KB |
| `profile` | 785,824 | 785,824 | 0 | +40 KB |
| `scheduling` | 716,776 | 716,776 | 0 | +40 KB |
| `web` | 311,324 | 311,324 | 0 | +40 KB |

Every component is within its limit. `catalog` grows the most (5.9% of its own size), because it parses the base taxonomy and runs the save-time type check; `directory` and `transaction` grow by about 14 and 17 KB. The other components are unchanged. The Hub main script (`gzip -9`) went 90,149 -> 92,640 bytes (+2,491, limit +5 KB), and the Hindi catalog went 20,018 -> 20,506 bytes (+488, limit +1 KB). The owner reviewed the Hindi text on 2026-12-03.

**D3b component sizes** (release `wasm32-wasip2`, the same `target/` folder, measured 2026-12-03). The "before" column is built at the branch's merge base, `main` at `842b9e0f`, in this folder.

| Component | Before (bytes) | D3b after (bytes) | Change (bytes) | Limit |
| --- | --- | --- | --- | --- |
| `catalog` | 1,269,916 | 1,380,003 | +110,087 | 15% (about +190,500) |
| `directory` | 1,557,295 | 1,596,842 | +39,547 | 15% (about +233,600) |
| `transaction` | 2,874,649 | 2,884,898 | +10,249 | 15% |
| `conversation` | 1,039,564 | 1,039,564 | 0 | +40 KB |
| `profile` | 767,032 | 767,032 | 0 | +40 KB |
| `scheduling` | 696,755 | 696,755 | 0 | +40 KB |
| `web` | 304,965 | 304,997 | +32 | +40 KB |

Every component is within its limit. `catalog` grows the most (8.7% of its own size), because it stores the storefront, parses the record link, checks links on save and runs `shop.resolve`; `directory` grows by 2.5%, because it verifies a storefront and indexes the shop name. The Hub main script and the Hindi catalog do not change in this half: D3b2 adds the screens and their texts.

**D3b2 Hub sizes** (the same `target/` folder, measured 2026-12-04). The "before" column is D3a's after column; D3b1 did not change the Hub.

| Bundle | Before (bytes) | D3b2 after (bytes) | Change (bytes) | Limit |
| --- | --- | --- | --- | --- |
| Hub main script (`gzip -9`) | 92,640 | 95,358 | +2,718 | +5 KB |
| Hindi catalog (`gzip -9`) | 20,506 | 20,947 | +441 | +1 KB |

Both are within their limit. The growth is the shop panel, the related-listings part and the link parser and resolver. The D3b2 code review fixes add 520 and 61 bytes to the main script and the Hindi catalog.

**D4a component sizes** (release `wasm32-wasip2`, one `target/` folder, measured 2026-12-04). The "before" column is built at the branch's merge base, `main` at `c74b680c`, in this folder. D4 adds no new record type, so the limit is +40 KB (plan section 7.4).

| Component | Before (bytes) | D4a after (bytes) | Change (bytes) | Limit |
| --- | --- | --- | --- | --- |
| `conversation` | 1,069,053 | 1,069,149 | +96 | +40 KB |
| `profile` | 785,849 | 785,889 | +40 | +40 KB |
| `transaction` | 2,975,911 | 2,976,047 | +136 | +40 KB |
| `catalog` | 1,416,734 | 1,618,744 | +202,010 | +40 KB |
| `directory` | 1,642,092 | 1,642,045 | −47 | +40 KB |
| `scheduling` | 716,801 | 716,550 | −251 | +40 KB |
| `web` | 311,372 | 311,372 | 0 | +40 KB |

`catalog` is 161,050 bytes over its +40 KB limit. The growth is the shared `roym_core::browse` module (query, evaluator, facets, paging and the client check), `shop.browse` with its admission row, and the `intent_browse` row type that the scans read; no second copy of a serde type was found. The owner accepts the excess or the code shrinks before D4a merges (PR #414).

**D4b component sizes** (release `wasm32-wasip2`, one `target/` folder, measured 2026-12-05). The "before" column is `main` at `9eca8c6c` (D4a's "after" column) in the same folder.

| Component | Before (bytes) | D4b after (bytes) | Change (bytes) | Limit |
| --- | --- | --- | --- | --- |
| `catalog` | 1,618,744 | 1,625,340 | +6,596 | +40 KB |
| `conversation` | 1,069,149 | 1,069,178 | +29 | +40 KB |
| `directory` | 1,642,045 | 1,966,381 | +324,336 | +40 KB |
| `profile` | 785,889 | 785,889 | 0 | +40 KB |
| `scheduling` | 716,550 | 716,550 | 0 | +40 KB |
| `transaction` | 2,976,047 | 2,976,047 | 0 | +40 KB |
| `web` | 311,372 | 311,372 | 0 | +40 KB |

`directory` is 283,376 bytes over the +40 KB limit (+19.8%), because it links the shared `roym_core::browse` module (serializer and deserializer for `directory.browse-source` plus `check_result`), `BrowseIndexRow`, and `roym_core::image::scan_thumbnail` for incoming thumbnail verification; no duplicate copy of a serde type was found, and the owner approved continuing after S10.

Measured directory numbers in D4b:
- Largest `BrowseIndexRow`: 60,527 bytes (`x 800 = 48,421,600` bytes).
- Typical `BrowseResult` without thumbnail: 2,609 bytes; one `MembershipEvidence` entry in `issuers`: 2,350 bytes.
- Largest `directory.browse` query (WASM + native contract test): 32 ms.
- 50 offerings from 50 issuers via `directory.browse-source` on real nodes (`roym_browse_e2e.rs`): 229 ms, 240,325 bytes (under the 4 s bound and the 1,048,576-byte Hub route limit).

**D5a component sizes** (release `wasm32-wasip2`, one `target/` folder, measured 2026-12-06). The "before" column is built at the branch's merge base, `main` at `03cc5a10`, in the same folder. D5a adds no new record type, so every component keeps the +40 KB limit (plan section 7.4).

| Component | Before (bytes) | D5a after (bytes) | Change (bytes) | Limit |
| --- | --- | --- | --- | --- |
| `conversation` | 1,069,178 | 1,069,178 | 0 | +40 KB |
| `profile` | 785,889 | 785,889 | 0 | +40 KB |
| `transaction` | 2,976,047 | 2,976,146 | +99 | +40 KB |
| `catalog` | 1,626,195 | 1,629,282 | +3,087 | +40 KB |
| `directory` | 1,968,144 | 1,984,288 | +16,144 | +40 KB |
| `scheduling` | 716,550 | 716,550 | 0 | +40 KB |
| `web` | 311,372 | 311,372 | 0 | +40 KB |

Every component is within its limit. `directory` grows the most, by 16,144 bytes, because it gains `directory.shop-browse` and shares the page check; `catalog` grows by 3,087 bytes, from the new check fields and the id filter; `transaction` grows by 99 bytes from the verdict field. The other four are unchanged. The Hub main script (`gzip -9`) went 95,358 -> 98,480 bytes (+3,122, limit +5 KB), and the Hindi catalog went 20,947 -> 21,782 bytes (+835, limit +1 KB).

**D5b Hub sizes** (the same `target/` folder, measured 2026-12-06). D5b changes no Rust crate, so the D5a component sizes hold. The "before" column is the D5a Hub numbers above.

| Bundle | Before (bytes) | D5b after (bytes) | Change (bytes) | Limit |
| --- | --- | --- | --- | --- |
| Hub main script (`gzip -9`) | 98,480 | 86,180 | −12,300 | +5 KB for D5 |
| Hindi catalog (`gzip -9`) | 21,782 | 22,211 | +429 | +1 KB |
| Listings chunk (`gzip -9`) | — | 13,289 | — | none set |
| Load chunk (`gzip -9`) | — | 5,754 | — | none set |
| Shop chunk (`gzip -9`) | — | 4,129 | — | 12 KB for a shop visit |
| Results list chunk (`gzip -9`) | — | 3,637 | — | none set |
| Directory browse chunk (`gzip -9`) | — | 721 | — | none set |

The Listings tab now loads its screen with `import()`, as the Shop tab does, so the listing editor and its saved-offering loader left the main script. The main script went 98,480 -> 86,180 bytes in D5b, and D5 as a whole went 95,358 -> 86,180 (−9,178, within the +5 KB limit for D5). The Hindi catalog grew by 429 bytes in D5b and 835 in D5a, each under the +1 KB limit for one PR. A shop visit loads the shop chunk (4,129), the results list (3,637) and the shared link chunk (509), 8,275 bytes in all, under the 12 KB the shop pages share. The link panel is not part of that visit: its button loads the panel chunk (888) and the load chunk it shares with the Listings screen (5,754).

**Parity runs need a fresh WASM build.** The dual-build parity harness loads pre-built `wasm32-wasip2` components. Every slice that changes a `roym_*` crate runs `mise run build:roym` before it trusts a parity run.

## 2. Facts checked in the code for this plan

Checked on `main` at `b953571e` (2026-11-30). Each item corrects or confirms a line of the old outline or of a change doc.

**The listing record** (`crates/roym_core`)

- `ListingPayload` (`src/listing.rs:187`) still has `PaymentTerms` (`:77`, one currency, a model, an amount, `methods`, a payee). It has no in-return terms, no images, no attribute values, no variants and no kind field.
- M08C C3c already put `acceptance`, `not_limited`, `instant_cap` and `deal_terms` on `ListingPayload` (`:230` to `:243`). So D1 does not move these fields between records. The listing becomes the intent record in place, and the fields stay where they are, under the new names that D0 sets. The product is not released, so there is no migration.
- `AsListed` (`src/as_listed.rs:37`) has a reserved `variant` field. `AsListed::validate` refuses it today (`:66`). `terms_from_listing` is at `:105`. `as_listed_ready` is in `src/listing/as_listed.rs:119`.
- The catalog's `SCHEMA_VERSION` is 5 (`crates/roym_catalog/src/app.rs:25`). The backup bundle checks it.

**Images**

- The shop change says "the Roym services do not import the `blob-store` interface today". That is no longer true. Every Roym service imports `syneroym:blob-store` (each `Cargo.toml`), and the native build has `AppBlobStore` (`crates/app_host/src/lib.rs:272`). But no Roym service calls it. So D2 does not wire a capability. It builds the image upload, the thumbnail, the image reference and the read by hash on top of it. D0 records this as a deviation of the shop doc.
- No image library is in the workspace. Whether one builds for `wasm32-wasip2` and fits the size limit is not checked (`unverified` in the shop doc). D2 measures it first.

**Attributes** (M08B)

- The taxonomy already defines attributes (`crates/roym_core/src/taxonomy.rs:40`, `AttributeDef`: a code, its categories, and a type of choice, number with unit, yes or no, or text). `taxonomy/base.json` has 105 categories and 6 attributes (`diet`, `fabric`, `size`, `seats`, `home-visit`, `brand`). Their labels are in the Hub's `src/i18n/taxonomy/<tag>.ftl` files, in English and Hindi (ML-28). So SH-5 is mostly built. D3a adds values on offerings, checks them, and makes a child category use its parent's attributes.

**Search** (`crates/roym_directory`)

- `SearchQuery` (`crates/roym_core/src/directory.rs:163`) has `text`, `categories`, `area`, `open_to`, `extension` and `limit`. It has no price, no attribute filter, no kind, no sort and no cursor.
- Text search uses FTS5 since M08B (`$search` in `src/app/search_ops.rs:290`, the index in `crates/data_db/src/sqlite/text_index.rs`).
- A category group does not find its children (backlog row). SH-11 fixes this in D4.
- The federated query library runs only `directory.search` (backlog row, target M08F).

**Wire reach**

- `catalog` is deployed with `visibility = "public"` (`crates/roym_core/app/roym.toml:64`), but every method passes `admit::require_internal` (`crates/roym_catalog/src/app.rs:68`). So the shop's wire-reachable read methods need a named admit table (W3), not a new deploy visibility. The intent-matching doc says `catalog` is "local-only today" and that making it `public` would expose a mailbox. Only the first half is true: the gate is the admit check, and no method is in a mailbox list. The intents doc records this.
- `scheduling` is `private`. A searcher's node cannot read an owner's free slots, so a slot offering shows "Ask" alone on a directory hit (agreements doc, Deviations, Q4).

**Methods and clients**

- `catalog` methods: `listing.ping`, `.set`, `.withdraw`, `.get`, `.list`, `.history`, `.verify`, `.limits`, `.set-limits`, and `catalog.export`, `.import`, `.signing-status`, `.install-signing-certificate` (`crates/roym_catalog/src/api.rs:27` to `:39`).
- `roymctl roym` has `directory`, `find`, `transaction` and other commands, but no command for listings. SH-15 needs a `roymctl` browse command (D4).
- Demo stories: 10, 20, 30, 40, 50 and 60. The newest ADR is 0031.

## 3. Slices

Every slice is one PR that passes `mise run verify`. Sizes are S, M and L, as in M08C.

### D0 — Intents change doc (docs only, M)

- Write `docs/planning/changes/roym-intents/change.md`, the module doc for intents. It gives the exact intent record and in-return terms (W1), with acceptance criteria.
- It names the record and the methods: whether `listing.*` and `listing_id` keep their names on the wire or become `intent.*` (or `offering.*`). The agreements doc renames `listing_id` and `as_listed` "in place when M08D renames listings to intents" (its section "Where other changes connect"). D0 decides it once, for every service, the Hub and `roymctl`.
- It says how `PaymentTerms` becomes `accepts` (currency with payment methods, EEPs yes or no, goods or services by category code), and what a want's `gives` and budget are (IM-1, IM-2).
- It says which in-return terms count as complete terms for `terms_from_listing` (AG-44), and whether `not_limited` is set for the offering or for each variant (AG-45).
- It writes the bounds of the shop's wire read methods on `catalog` (W3, section 6, question 5): read-only, published and active offerings only, a size cap per answer.
- It records the image limits of section 6, question 3.
- It records the deviations from the shop and intent-matching docs that section 2 lists.
- A different tool reviews it, and the shop doc with it, before the D1 plan (section 6, question 6). Each doc gets a review file next to it.
- Demo: none (docs only).

Change docs: roym-intents (new), roym-value-exchange, roym-intent-matching, roym-agreements, roym-shop.

### D1 — Intent record in `catalog` (L)

- W1. Today's listing becomes the intent record of kind `offer`. A record of kind `want` is accepted and validated, but stays on the owner's node: publishing wants is M08F.
- In-return terms replace `PaymentTerms` on the offering (IM-1). The want has `gives`, an optional budget, a category, required attribute values, an approximate area, a time window and a close time (IM-2, VX-4 for the record). One identity can hold both kinds with no role switch (VX-1).
- The names D0 sets, in place, across `roym_core`, `catalog`, `directory`'s projection, `transaction` (`as_listed`, the enquiry's listing id, `terms_from_listing`), the backup bundle, `method_contract`, the parity harness, the Hub and `roymctl`. `SCHEMA_VERSION` goes up, with no migration.
- The Hub's quote form fills from the offering's in-return terms instead of `PaymentTerms` (AG-48). The listing editor shows what the offering accepts.
- Listing service lists (`includes`, `excludes`, `prerequisites`) get author translations (backlog row "Listing service lists have no author translation").
- The stale `catalog` module comment about availability is fixed (backlog row).
- The plan checks the size first. A1 in M08A showed that a rename across every Roym file is best merged alone. If the plan finds a clean cut, it splits D1 into D1a (names only, no behaviour change) and D1b (in-return terms, the want kind, the quote form fill), and records why.
- Criteria: IM-1; IM-2 and VX-4 for the record only; VX-1; AG-48 (the fill from in-return terms).
- Demo: extend story 50 (the quote form fills from what Bob's offering accepts).

Change docs: roym-intents, roym-value-exchange (VX-1, VX-4), roym-intent-matching (IM-1, IM-2), roym-agreements (AG-48).

**D1 result (2026-12-01):** done in two PRs, D1a ([#407](https://github.com/syneroym/syneroym/pull/407)) and D1b ([#408](https://github.com/syneroym/syneroym/pull/408)). The record is `intent` with `kind`, `price`, `accepts`, `want` and an optional `shop_address`; a want stays on its node; agree as listed builds the same terms as before and the golden file is unchanged; the quote form fills from the price and the currency entry. Evidence: [status.md](status.md), [slice D1 review](slice-d1-review.md) (0 open) and the D1 exit criteria in the [plan](slice-d1-implementation-plan.md).

### D2 — Images (M)

- First, a size probe: build `catalog` with the chosen image library for `wasm32-wasip2` and measure it against the 15% limit. If no library builds, or it is over the limit, use the shop doc's fallback: the Hub re-encodes the image and makes the thumbnail in the browser, and the node checks the media type, the size, the pixel limit and that no metadata is left. The plan reports the result and the choice.
- W2. An owner adds images to an offering. Each image goes to the owner's blob store. The signed record holds the image reference (SH-1, offerings only; storefront images come in D3b).
- One thumbnail per image, up to the size cap, with its hash in the record (SH-2).
- W3 and the first read method on it (`shop.image`): another node gets a full image by hash, for current active offerings only. A changed byte fails the hash check, and the Hub does not show the image (SH-3).
- The buyer's side: `directory.shop-call`, the local method that calls another node's `shop.*` methods (SH-17), first for `shop.image`.
- `shop_address` in the profile and the profile screen; `intent.set` copies it (IN-16).
- Limits: 8 images per offering, 2 MB each, 32 KB per thumbnail (section 6, question 3).
- Hub: image upload in the listing editor, and the image on the owner's own listing.
- Criteria: SH-1 (offerings), SH-2, SH-3, SH-17 (`shop.image`); IN-14, IN-15, IN-16.
- Demo: starts story 70 (Bob adds an image to an offering).

Change docs: roym-shop, roym-intents.

**D2 result (2026-12-02):** done in [PR #409](https://github.com/syneroym/syneroym/pull/409). The Hub draws each picture again as a JPEG and makes its thumbnail; `catalog` checks the header, stores the image in the owner's blob store, and serves `shop.image` in parts to other nodes while a current active offering names it; `directory.shop-call` makes the buyer's read; the profile and every offering carry `shop_address`; story 70 shows Bob adding a photo and Alice tapping "Show photo". Evidence: [status.md](status.md), [slice D2 review](slice-d2-review.md) (0 open) and the D2 exit criteria in the [plan](slice-d2-implementation-plan.md).

### D3a — Attribute values and variants (M)

- An offering carries attribute values. A value of a defined attribute is checked against its type. A value of an unknown attribute is allowed and shown as a raw code and text (SH-6). A child category uses its parent's attributes too (the rest of SH-5).
- Variants: each has attribute values, a price, and an optional SKU (SH-7). The enquiry names one variant. `as_listed.variant` is no longer refused, and `terms_from_listing` takes the variant's price (AG-44, AG-45 for variants).
- `not_limited` per offering or per variant, as D0 decides.
- D3a rewrites `as_listed`, so it reconsiders the two-node as-listed test and parity 255 (backlog row; its pickup trigger stays). The plan says whether D3a builds them.
- Hub: attribute fields and a variant table in the listing editor, labels from the string catalog.
- Criteria: SH-5 (the rest), SH-6, SH-7; AG-44 and AG-45 for variants.
- Demo: extend story 70 (Bob sets the fabric and two sizes).

Change docs: roym-shop, roym-intents, roym-agreements.

**D3a result (2026-12-02):** done in [PR #411](https://github.com/syneroym/syneroym/pull/411). An offering carries up to 16 typed attribute values and up to 32 variants; every node checks their shape, and `intent.set` checks a known attribute's type before it signs; an as-listed tap names one variant and both nodes build the variant's amount and the joined scope; the Hub's editor has the attribute fields and the "Kinds and sizes" table, and its tap panel says "Ask" on a variant offering until D5. Evidence: [status.md](status.md), [slice D3a review](slice-d3a-review.md) (0 open) and the D3a exit criteria in the [plan](slice-d3a-implementation-plan.md).

### D3b — Storefront, collections and links (M)

- W4. The record link grammar and parser (SH-10).
- `storefront`: a new signed record type, one current version per participant: name, about text, language tag, images, collections (each a name and an ordered list of offering ids) and featured offerings (SH-8). Storefront images use W2 (the rest of SH-1).
- The shop name has search keys, so a name in any script is found (the rest of ML-23, backlog row "A shop name in any script has no record and no search keys").
- Links between offerings by record link, with a relation code (`related`, `accessory`, `alternative`, `part-of`). A link to another participant's offering is verified when it is shown (SH-9).
- A record resolve read method on W3 (`shop.resolve`), so a client can resolve a link at the owner's node, and `directory.shop-call` accepts it. A link to another participant's record carries that participant's `shop_address` as a signed hint (SH-9).
- Hub: a storefront editor.
- Criteria: SH-1 (storefront), SH-8, SH-9, SH-10, SH-17 (`shop.resolve`); ML-23 (the rest).
- Demo: none of its own, or a step in story 70 (the plan confirms).

Change docs: roym-shop, roym-multilingual (ML-23).

**D3b result (2026-12-04):** done in two PRs, D3b1 ([#412](https://github.com/syneroym/syneroym/pull/412), merged) and D3b2 ([#413](https://github.com/syneroym/syneroym/pull/413)). A person signs one `storefront` record (name in any script, about text, images, sections and featured offerings); an offering links to another offering by record link with an optional shop-address hint; `shop.resolve` answers one active offering or the current storefront and one `record-not-found` for every other case; a directory adds the verified shop name to the offering's search text, so a Latin search finds a Devanagari name; the Hub has a "Your shop" panel and a "Related listings" part. Evidence: [status.md](status.md), [slice D3b review](slice-d3b-review.md) (0 open) and the D3b exit criteria in the [plan](slice-d3b-implementation-plan.md).

### D4 — Browse query (L)

- W5. One browse query: category code with its sub-categories, attribute filters, price range in one currency, area, text, intent kind, sort, page size and cursor (SH-11).
- On the owner's node: a wire-reachable, read-only browse method on W3 (`shop.browse`) over the owner's own current active offerings, with a scan limit per call (SH-12). `directory.shop-call` accepts it.
- At the directory: the same query over published offerings, with attribute and price columns in the projection, and facets: counts per attribute value and per sub-category (SH-13). A category group now finds its children (backlog row). Price and attribute terms become filters (backlog row "`SearchQuery` filters on category, area, free text, `open_to` and `extension` only").
- Each result is the signed offering, or a projection that names the record and its hash, plus its thumbnail hash and source. The client verifies it as today (SH-14).
- The directory stores one thumbnail per offering published to it (the first image). The thumbnail travels in the publish input, and the directory never calls the publisher. There is no per-member byte cap (SH-4, section 6, question 3). The publication limit bounds only the rate, so a backlog row records the growth.
- `roymctl roym browse` drives the same answer with no Hub logic (SH-15, the `roymctl` part).
- Criteria: SH-4, SH-11 to SH-14; SH-15 (`roymctl`), SH-17 (`shop.browse`).
- Demo: none (D5 shows it in the Hub).

Change docs: roym-shop.

**D4 result (2026-12-05):** done in two PRs, D4a ([#414](https://github.com/syneroym/syneroym/pull/414), merged) and D4b ([#415](https://github.com/syneroym/syneroym/pull/415)). `roym_core::browse` gives the shared query, browse columns, evaluator, facets, sort, cursor, 768 KiB page cut and client `check_result`; `catalog` (`SCHEMA_VERSION` 11) adds `intent_browse` and `shop.browse` (read limit 50, measured 393.7 ms) and `directory.shop-call` accepts it; `directory` (`DIRECTORY_SCHEMA_VERSION` 10) adds `BrowseIndexRow`, group expansion in `directory.search`, validated 32 KB JPEG thumbnails in `thumbnails`, `directory.browse` (200 offerings or 800 rows) and local `directory.browse-source`; `roymctl roym browse` (`--shop` and `--directory`) checks and prints results; story 70 runs both terminal commands. Evidence: [status.md](status.md), [slice D4 review](slice-d4-review.md) (0 open) and the D4 exit criteria in the [plan](slice-d4-implementation-plan.md).

### D5 — Hub shop pages and close-out (L)

- Hub: the shop page (storefront, collections, offerings), the offering page with images, the filter side panel with facets, and the browse results list (SH-15, the Hub part).
- On each offering page and search result: "Agree as listed" when the offering has complete terms, naming the chosen variant in `as_listed.variant`; and "Ask", which opens the conversation with the owner and an enquiry form that already names the offering, the variant and its category (SH-16).
- The translation hook point for offering, want and storefront display (the rest of ML-26, backlog row).
- Directory hits and the offering page show the product unit (backlog row "The Hub shows no other person's product unit").
- The listing form gets one row per translation for the as-listed texts (backlog row "The listing form's as-listed texts have no translation rows").
- Close-out: every `SH-*` row and every row of the intents doc names its tests on `main`, or a later sub-milestone (section 5). Update the living docs that each change doc's close-out lists. Set `roym-shop` and `roym-intents` to `status: done`. `roym-intent-matching` and the overview stay `draft`; tick the overview's M08D task. Close the backlog rows in section 7.
- Criteria: SH-15 (Hub), SH-16; ML-26 (the rest); the M08D parts of AG-44 and VX-54.
- Demo: finish story 70 (Alice opens the shop, filters by size, and taps "Agree as listed" on size M).

Change docs: all.

**D5 result (2026-12-06):** two PRs, D5a ([PR #416](https://github.com/syneroym/syneroym/pull/416), merged) and D5b ([PR #417](https://github.com/syneroym/syneroym/pull/417), with the milestone close-out). `roym_core` gains `intent_ids` and two check fields; `directory.shop-browse` checks one shop's page on the buyer's node; a merged find hit carries `price` and `unit`; the Hub draws the shop page, the offering page, the filter panel, the results list and a Directory "Search in" choice, with both actions and the variant choice; the listing editor loads a saved offering and shows translation rows for the deal texts, service lists and kind labels; the shop panel shows storefront translation rows; the offering page adds "Link from my listing"; story 70 runs to the deal at ₹1,200 on size M. Evidence: [status.md](status.md), [slice D5 review](slice-d5-review.md) (0 open) and the D5 exit criteria in the [plan](slice-d5-implementation-plan.md).

## 4. Order and parallel work

```text
D0 ─▶ D1 ─▶ D2 ─▶ D3a ─▶ D3b ─▶ D4 ─▶ D5
D2's size probe may run at any time after D0 (it changes no shared file)
```

- D0 comes first. The D1 plan needs the exact record and its names.
- D1 renames across every Roym service and the Hub. No other slice runs beside it.
- D2, D3a and D3b all add fields to the intent record and change `catalog` and the listing editor. So they run in order. The old outline let D2 start with no need; that is no longer right, because D2 adds the image field to the record that D1 rewrites.
- D3a comes before D3b, because the storefront's collections and links name offerings that D3a has already reshaped, and D3a rewrites `as_listed`, which `transaction` shares.
- D4 needs the attribute values (D3a) and the record link (D3b) for its results.
- D5 needs every earlier slice.

## 5. Criteria that a later sub-milestone finishes

Record each in the change doc's `## Deviations` when its slice is planned.

| Criterion | Part built in M08D | Part finished later |
| --- | --- | --- |
| IM-2, VX-4 | The want record and its validation (D1) | Publishing wants, want screens and the public want's approximate area: M08F |
| IM-3 to IM-21 | The browse query that the hard filters reuse (D4) | M08F |
| SH-13 (many directories) | One directory (D4) | Browse across many directories through the federated query library: M08F (backlog row "The federated query library runs only `directory.search`") |
| AG-44, AG-45, VX-54 | The mode in the intent record (D1), variants (D3a), the actions on the offering page (D5) | Per-hour, per-unit, by-quote, before-tax and at-receiver offerings: TBD (section 6, question 2). Choosing a slot before the tap: TBD (section 6, question 1). On a slot offering, the offering page shows "Ask" alone, as the directory hit does |
| ML-26 | Offering, want and storefront display (D5) | Opinions: M08G |

## 6. Questions for the owner

All six were answered on 2026-11-30. The owner accepted each recommendation.

1. **Choosing a slot before "Agree as listed".** M08C's Value Exchange deviation (VX-54) says choosing a slot before agreeing is "in the deferred backlog, for the offering page in M08D". There was no such row; this PR adds it. Building it needs a new wire read of an owner's free slots, from `scheduling`, which is `private`. The outline did not include it. **Answer:** leave it out of M08D. The offering page shows "Ask" alone on a slot offering, as the directory hit does. Target TBD.
2. **Agree as listed for more offering kinds.** The backlog row "Agree as listed refuses some offerings" targets "M08D or later" (per hour, per unit, by quote, before tax, at the receiver's address). A variant does not carry a quantity or a duration, so M08D does not make these possible on its own. **Answer:** M08D lifts none of them. The row's target becomes TBD.
3. **Image and thumbnail limits.** **Answer:** the shop doc's first values: 8 images per offering, 2 MB each, 32 KB per thumbnail. At a directory, one thumbnail per offering (the first image), so the directory's existing publication limits bound its storage. No separate per-member byte cap.
4. **The demo.** **Answer:** story 70 as in the Demo line above, and D1 extends story 50.
5. **The place of the shop's wire read methods.** **Answer:** a named admit table on `catalog` (W3), as `directory` has, with only read-only methods in it. A separate `shop` service would need its own copy of the offerings. D0 writes the bounds.
6. **A review of the shop doc.** The shop doc is `draft` and has no review file. **Answer:** a different tool reviews it together with the intents doc in D0, before the D1 plan, as M08C did for the agreements doc.

## 7. Deferred-backlog rows for M08D

| Row | Section | What M08D does |
| --- | --- | --- |
| Listing service lists have no author translation | §10 | D1 adds them. |
| A stale `catalog` module comment still names availability | §12 | D1 fixes it (the first slice that changes `catalog`). |
| A shop name in any script has no record and no search keys | §10 | D3b closes it with the storefront record and its search keys. |
| A search by a category group does not find its children | §11 | D4 closes it (SH-11). |
| `SearchQuery` filters on category, area, free text, `open_to` and `extension` only | §11 | D4 adds price and attribute filters (SH-11 to SH-13). |
| The two-node as-listed test, parity 255, the native wiring test and the extra Playwright cases are not built | §12 | D3a rewrites `as_listed` and says whether it builds them. The pickup trigger stays. |
| The Hub shows no other person's product unit | §10 | D5 shows it on hits and on the offering page. |
| The listing form's as-listed texts have no translation rows | §12 | D5 adds them. |
| Translation hook points for opinions, and offering, want and storefront display | §10 | D5 builds the offering, want and storefront hook points. The row keeps M08G. |
| Agree as listed refuses some offerings | §10 | Not in M08D (section 6, question 2). Target is now TBD. |
| A slot offering cannot be agreed as listed from a search hit (new, 2026-11-30) | §12 | Not in M08D (section 6, question 1). Target TBD. |
| Two instant taps at the same moment can pass the instant cap by one (new, 2026-11-30) | §12 | Not targeted. Recorded because M08C's deviation says it is in the backlog. |
| More demo stories | §13 | Story 70, and a step in story 50 (section 6, question 4). The row no longer lists M08D as `TBD at planning`. |
| Shop media is images only; a shop cannot be opened by a visitor who has no node | §10 | Not in M08D (shop doc non-goals). |

## 8. Not in this plan

- Publishing wants, bids, the exchange, matching, standing wants and match notifications (M08F). D1 builds only the want record and its validation.
- Browse across many directories through the federated query library (M08F).
- Stock counts, carts and delivery tracking. These are extension work steps.
- Video. A web page for visitors with no node.
- Ranking by reputation (M08G).
- EEPs as a resource in `accepts` and `gives` beyond the yes-or-no flag (M08E, M08H).

## 9. Close-out (2026-12-06)

All slices (D0 to D5b) are merged; D5b merges with this close-out in [PR #417](https://github.com/syneroym/syneroym/pull/417) ([status.md](status.md)). The audit checked every criterion that M08D owns against the code and the tests it names.

- [roym-intents](../../changes/roym-intents/change.md) (`IN-1` to `IN-18`) and [roym-shop](../../changes/roym-shop/change.md) (`SH-1` to `SH-18`): every row is met, and every named test exists. Both docs are `status: done`. Stale row text and wrong test locations were corrected. Some tests prove less than their row says; each doc lists them under "Found at the M08D close-out", and one backlog row holds them for the owner to decide on.
- [roym-value-exchange](../../changes/roym-value-exchange/change.md): VX-1 is met, VX-4 for the record only, and the M08D part of VX-54. The doc stays `draft`; its Deviations now have an M08D block.
- [roym-agreements](../../changes/roym-agreements/change.md): the M08D parts of AG-44, AG-45 and AG-48 are met. Four design lines that still described M08D as future work were corrected.
- [roym-intent-matching](../../changes/roym-intent-matching/change.md): IM-1 is met, IM-2 for the record only. The doc stays `draft`; its empty Deviations section now records the M08D differences.
- [roym-multilingual](../../changes/roym-multilingual/change.md): the rest of ML-23 and the offering and storefront parts of ML-26 are met; ML-9's reader view is met. The rows no longer say "Later (M08D)". The Hindi shop page test that a deviation named does not exist; that sentence is corrected and the gap is in the backlog.
- [demo-stories](../../changes/demo-stories/change.md) and [roym-obligations](../../changes/roym-obligations/change.md) named M08D as future work in one line each; both are corrected.

Moved to later milestones (each is a row in the [deferred backlog](../../deferred-backlog.md)):

- **M08F:** publishing wants, want screens and the public want's area (IM-2, VX-4); the want display hook point (ML-26); browse across many directories (SH-13); the hard filters and matching (IM-3 to IM-21); the browse query options `include_unpriced` and `include_remote` (new row).
- **M08G:** the opinion hook point (ML-26); ranking by reputation.
- **M08E, M08H:** EEPs beyond the yes-or-no flag in `accepts` and `gives`, and the obligations change doc's stale names for the old listing code (new row, target M08E).
- **TBD (owner decisions 2026-11-30):** choosing a slot before "Agree as listed" (section 6, question 1); agree as listed for more offering kinds (question 2); the two-node as-listed parity 255 and the native wiring test (pickup trigger kept); the M08D test gaps found by this audit (new row).

The owner read the D5b Hindi lines on 2026-12-06 (D5 exit criterion 7, review item R25). Code review rounds 2 and 3 of D5b confirmed R19 to R28, and [slice-d5-review.md](slice-d5-review.md) has 0 open. Nothing in M08D's folder is open. Component sizes: the owner accepted `catalog` (+202,010 bytes in D4a) and `directory` (+324,336 bytes in D4b) over the +40 KB limit; every other change is within its limit (section 1).

