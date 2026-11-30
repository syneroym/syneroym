# Roym shop primitives — review

*Reader: the author of the shop change document, the fix session, and the project owner.*

Document: [change.md](change.md). The intents change document has its own review file: [../roym-intents/review.md](../roym-intents/review.md). It owns the wire gate on `catalog` (IN-14 to IN-16) and the intent record.
Rules for this file: [session-strategy.md](../../session-strategy.md), section "The review file". Finding ids are P18, P19, … and are never renumbered. The ids are shared with the intents review file: P1 to P17 are there.

## Change doc review round 1 — Claude Sonnet 5.5 (Claude Code), 2026-11-30

Checked against the code on `main` at `b953571e`. The shop doc is a draft with no earlier review. The author is not recorded. The intents doc is the module doc for the same sub-milestone, so this review also checks that the two agree. Where the shop doc depends on an intents decision, the finding says so and points to the intents file.

**Summary:** 0 blocker, 5 major, 3 minor. All fixed in 7001cd33 (see each status); P18 and P23 have a push-back on part of the fix.

### What was checked and found correct

- **The scope of the doc matches task.md.** Images (D2), attributes and variants (D3a), storefront, collections and links (D3b), browse (D4) and the Hub (D5) are all in task.md's slices. The non-goals (video, stock, carts, visitor web page, ranking) match task.md section 8.
- **SH-1 to SH-4 match the owner's image limits** (8 images, 2 MB, 32 KB, one thumbnail at a directory). The first values in "Images" (8, 2 MB, 32 KB) are the owner's answers of 2026-11-30.
- **The browse query shape** (SH-11) has the fields that task.md D4 lists: category, attributes, price, area, text, kind, sort and page. `SearchQuery` today has `text`, `categories`, `area`, `open_to`, `extension` and `limit` (`roym_core/src/directory.rs:163`), so every new filter is a real addition.
- **"Directory search filters only by category, area, free text"** is right in spirit and the backlog row for price and attribute filters exists (`deferred-backlog.md:619`).
- **The record link text form** `roym:<owner-did>/<record-type>/<record-id>` is the same in task.md W4 and in the intents doc.
- **"The same query for one shop and for many"** is feasible: `SearchQuery` and the directory's projection are shared types in `roym_core`. D4 builds one evaluator (W5).
- **The blob store facts that SH-1 to SH-3 rely on are right.** The hash is SHA-256 over the plaintext (`data_blob/src/object_store_impl.rs:16`). The store is namespaced by service id (`:66`). It is encrypted at rest and has a ranged read (`open-download`).

### Items that the doc marks `unverified`

- **"An image crate that builds for `wasm32-wasip2` with the needed formats" — cannot be verified by reading.** No image crate is in the workspace. Only a build and a size probe can say. D2 starts with that probe, as task.md says. Note the second risk in P20: the crate must also decode with bounded memory.

### Open questions — reviewer view

The doc has three open questions. I give a view for each, and say whether task.md section 6 settled it. The owner decides.

1. **Price filter across currencies.** Task.md section 6 does not settle it. View: agree with the recommendation (a filter names one currency, other currencies are skipped, no conversion). Add two details: the answer should say how many offerings it skipped for another currency, so a client can tell "no results" from "results in another currency"; and for an offering with variants the filter must say which price it tests (see P22).
2. **Directory storage per offering.** Settled by task.md section 6, question 3: one thumbnail per offering (the first image), and no per-member byte cap, because "the directory's existing publication limits bound its storage". View: the answer stands, but its reason is not right. The existing limit is a rate (20 publications in 24 hours by default, `safety.rs:56` to `:65`), not a total. See P21. The doc's sentence "Set a per-member cap at the directory" is now out of date and should be removed.
3. **Who adds attributes to the taxonomy.** Task.md section 6 does not settle it. The multilingual change records that the attribute definitions are done (`[x]` at line 543) and live in `crates/roym_core/taxonomy/base.json`, with labels in the Hub's label files (English and Hindi). View: agree with "the same process as category codes", which today is a pull request to the project's data file. No one is blocked meanwhile, because SH-6 allows an unknown attribute and shows it as a raw code. Say so in the doc.

### Findings

- [x] **P18 — major.** *Where:* SH-3, SH-12, SH-15; "Images" ("served by a wire-reachable read method"); "Browse query" (`1. One shop, on the owner's node`).
  *Problem:* The doc defines the methods that a node answers but not who calls them. A buyer's client is the Hub, a page in a browser. The Hub reaches one node: its own, through `web`. `web` forwards a method name to a sibling through the route table (`roym_core/src/router.rs`) and has no way to call another person's `catalog`. Today only `directory` (`client_sources.rs:86`) and the federated query library (`gather.rs:55`) use `CallTarget::Service` to reach another node. Nothing in the Roym services calls another node's `catalog`. So SH-3 ("a client gets a full image from the owner's node by hash") and SH-15 (`roymctl roym browse`) have no path. The doc also does not say which local method turns a `shop_address` into a call. Because the address comes from a record signed by a stranger, a local method that calls it is a call to a target that the stranger chose.
  *Failure case:* D2's plan builds `shop.image` on the owner's node, and the Hub test passes against the owner's own node. In D5, Alice's Hub has no method to ask Bob's node. The implementer adds an outbound call in whichever service is nearest (`web` or `directory`), with no review of the outbound target, the time limit or the size limit, in the last slice.
  *Fix:* Add a section "How a client reaches another person's shop". Name the local, owner-only method (for example `shop.open` on the node that serves the Hub, answered by `catalog` or by `directory`) that takes `shop_address` and a method, makes the one outbound call with a time limit and a size cap, and returns the answer. Say which service owns it and what it checks (the answer's size, the signature, the hash). Say that the call target is accepted only when it comes from a verified record. Give it its own criterion. Put the slice of each part in the Tasks.
  *Status:* Fixed (7001cd33). Agreed with the gap: new section "How a client reaches another person's shop", new SH-17, and the slice of each part in Tasks and in task.md. I chose `directory` as the owner (`directory.shop-call`), because it is already the one Roym service that calls a stranger's node, and it links the federated query library with its time limit and size cap. New open question 4 lets the owner confirm. I rejected one part: "accepted only when it comes from a verified record". Anyone can sign a record with any `shop_address`, so a signature does not limit where the call goes. The owner-only caller, the three method names, the time limit and the cap limit it, and the client verifies the answer.

- [x] **P19 — major.** *Where:* SH-9, SH-10; "Record links" ("The link carries no host or address. Resolution uses the normal discovery path"); intents doc, Q6 and "How another node finds the shop".
  *Problem:* A link to another participant's offering (SH-9: "verified when it is shown") cannot be resolved with the design in the two docs. The intents doc says a client resolves a link "through the `shop_address` of the record that holds the link, or through a directory that holds the target record". The record that holds the link is the linker's offering, so its `shop_address` is the linker's `catalog`, which does not hold another person's offering. That leaves the directory. The directory's open methods are `directory.search`, `directory.info` and `directory.standing`. None of them returns one record by owner and id, and a text search by id is not defined. There is also no "normal discovery path" from a DID to a `catalog`: the intents doc itself says "no discovery path maps a person's DID to their `catalog`".
  *Failure case:* An accessory link points at another shop's offering. The Hub shows "link cannot be checked", for every cross-participant link, since no path exists. Only same-owner links work.
  *Fix:* Keep the link text address-free (owner's decision), and add the target's `shop_address` as a separate signed field next to each link in the linking record (`links: [{ relation, link, shop_address? }]`). It is a hint. The target is still checked by its own signature and by the owner DID in the link, so a wrong hint can only fail. Or add an `Open` method `directory.record` that returns one published envelope by owner and id. Choose one, and give SH-9 a test that shows the cross-participant case.
  *Status:* Fixed (7001cd33). Chose the first option: each link to another participant's record carries that participant's `shop_address` as a signed hint (SH-9, "Record links"). SH-9 now names the cross-participant test.

- [x] **P20 — major.** *Where:* SH-1, SH-2, SH-3; "Images".
  *Problem:* The doc says nothing about what an image may contain or how it is decoded. Three risks:
  1. **Location data.** Photos from a phone carry EXIF metadata, often with the GPS position. The intents doc works hard to keep a want's area approximate (VX-4), and the full-size image is served unchanged to anyone who reads it (`shop.image`). A seller's photo of a product taken at home can publish the home.
  2. **Media types.** The doc says the record holds a `media_type` and does not list the allowed ones. SVG can hold script. The Hub draws the image from a hash read.
  3. **Decoding cost.** "2 MB each" bounds the file, not the pixels. A small PNG can decode to hundreds of megabytes. The node makes the thumbnail in `catalog` ("Thumbnails are made on the owner's node"), in a WASM component with a 256 MiB cap (`core/src/config/sandbox.rs:452`).
  *Failure case:* An owner uploads a phone photo. The record is published, and a stranger reads the GPS position from the full image. Or a crafted PNG makes the thumbnail step run out of memory and the component restarts on each retry.
  *Fix:* Add to SH-1 and SH-2: an allowlist of media types (for example `image/jpeg`, `image/png`, `image/webp`; SVG is refused); a limit on width, height and total pixels, checked from the header before decoding; and the node re-encodes the image on upload, which removes the metadata, or refuses an image that carries a GPS tag. If the Hub makes the thumbnail in the browser (the fallback), the node must still check the size and the type, and the full image rule applies in the same way.
  *Status:* Fixed (7001cd33). Agreed: the allowed types (no SVG), a pixel limit read from the header before decoding (first value 4,096 × 4,096, set in the D2 plan), and re-encoding on the node. In the fallback, the browser re-encodes and the node refuses an image that still has metadata. New codes `image-type`, `image-too-large`, `image-metadata` (SH-1, "Images").

- [x] **P21 — major.** *Where:* SH-4; "Open questions" (directory storage); task.md section 6, question 3; D4.
  *Problem:* Two gaps in how a directory stores thumbnails.
  1. **How the thumbnail gets there.** `directory.publish` takes an envelope. The doc does not say how the 32 KB thumbnail reaches the directory. If the publish call carries it, the input grows and the directory must check it against `thumb_hash` before it stores it. If the directory fetches it from the owner (`shop.image`), then every publish makes the directory call out to an address that the publisher chose.
  2. **The storage bound.** The owner's answer says the existing publication limits bound the storage. They limit the rate only: `PublicationLimits { window_secs, max_per_window }`, default 20 per 24 hours (`safety.rs:56` to `:65`). There is no cap on the number of offerings, or on the bytes, that one member keeps. Each stored offering already holds a signed envelope of up to 64 KiB. A thumbnail adds up to 32 KB, which is 50% more. A member can add new offerings every day with no end.
  *Failure case:* A member publishes 20 new offerings a day, each with a full envelope and a thumbnail. The directory stores about 2 MB of rows a day for that member, for as long as it runs, and has no way to say "no more".
  *Fix:* (a) State in SH-4 that the thumbnail travels in the publish input, is checked against `thumb_hash` and the 32 KB limit, and that the directory never calls the publisher. `publish-to-source` reads the blob locally and sends it. (b) The owner's answer can stay. Record the storage growth in the backlog, with a trigger (for example, a per-member count cap when a directory is public). Change the sentence in the open question to say the limit is a rate.
  *Status:* Fixed (7001cd33). (a) SH-4 now says the thumbnail travels in the publish input, is checked against `thumb_hash` and 32 KB, and the directory never calls the publisher. (b) The owner's answer stays. A new section "Directory storage" and a backlog row record the growth with a trigger. task.md D4 no longer says the publication limits bound the storage.

- [x] **P22 — major.** *Where:* SH-7; SH-11; SH-16; intents doc, IN-11 ("the variant's price", "only the amount differs").
  *Problem:* SH-7 says a variant has "a price". It does not say what shape. The intents doc takes the variant's price as an amount that uses the offering's currency, tax rule and fees. Three open points follow.
  1. If the variant `price` is a full `Price` (currency, model, tax flag), a variant can differ from the offering in currency or in `tax_included`. Then "complete terms" for the variant differ from the ones the offering was checked for (IN-7), and the quote's currency may not be the one that the offering's `currency` entry names.
  2. An offering with variants still needs its own `price` for IN-7. The doc does not say what that value means then (the lowest variant price? a default?). The directory and the browse price filter (SH-11) would use it.
  3. The browse price filter on an offering with variants: does the offering match when one variant is inside the range, or the offering's own price? A buyer who filters "under 500" and sees an offering whose size M costs 700 is misled.
  4. There is no per-variant label (see P4 in the intents review). The scope text of a variant offer cannot be built without it.
  *Failure case:* A variant with `tax_included: false` in an offering that is `tax_included: true`. The built quote shows a price that does not match what the person saw.
  *Fix:* Define in SH-7: a variant has `variant_id`, `label: LocalText`, `attributes`, `amount_minor`, optional `sku`. The currency, the tax rule and the fees come from the offering's `price`. The offering's `price.amount_minor` is the lowest variant amount, and `intent.set` refuses a record where it is not. SH-11's price filter tests every variant of the offering, and the answer names which variant matched.
  *Status:* Fixed (7001cd33). Accepted as proposed: the `Variant` block, `variant-price`, and a price filter that matches when any variant is in range and names those variants (SH-7, "Variants").

- [x] **P23 — minor.** *Where:* "Problem" (first paragraph and bullets); "Images" first bullet; "Attributes in the taxonomy"; "Tasks".
  *Problem:* Several statements are out of date on `main`:
  1. `listing.rs:177` is named for `ListingPayload`. It is at `:187`. Line 177 is the end of `ServiceRecordTerms`. The intents doc has the right line.
  2. "The Roym services do not import the `blob-store` interface today" is wrong: every Roym service imports `syneroym:blob-store`, and `AppBlobStore` exists on the native build (`app_host/src/lib.rs:272`). Only the calls are missing. The intents doc records this as a deviation, but the shop doc still says it in the Problem section and in "Images" and the Task "`blob-store` for Roym services".
  3. "Directory search filters only by category, area, free text, `open_to` and booking mode": booking mode is gone (`SearchQuery` has `extension`, `directory.rs:163`).
  4. "This change adds attribute definitions to [the taxonomy]" and the Task "Attribute definitions in the taxonomy" were built in M08B (`taxonomy.rs:40`, `AttributeDef`; 6 attributes in `base.json`; labels in `en.ftl` and `hi.ftl`). D3a adds values on offerings and the parent rule only.
  5. "no typed attributes" in the Problem section is not true for the taxonomy, only for offerings.
  *Fix:* Update the five statements, and list each as a deviation in `## Deviations` (the section is empty). Use the same wording as task.md section 2.
  *Status:* Fixed (7001cd33), in part. The five statements are corrected in place. I did not list them in `## Deviations`. That section records where the built code or a slice plan differs from the doc. A draft with stale text is corrected in place. The intents doc's Differences rows for these statements are marked done.

- [x] **P24 — minor.** *Where:* SH-11, SH-12; "Browse query"; "The same shape serves 1."; intents doc IN-15.
  *Problem:* Four points about the browse method on the owner's node.
  1. SH-12 says "active offerings that the owner has published". The owner decided that every `active` offering counts (Q5). Update the words to the decision, and see P6 in the intents review for the `open_to` case.
  2. The query has `kind: offer | want`. IN-15 says no wire method returns a want. Say that the shop method answers an empty page for `want`.
  3. `sort: relevance` and `text` need a text index. The directory has one (FTS5, `crates/data_db/src/sqlite/text_index.rs`). `catalog` has none: its collections are created with `text_fields: vec![]` (`app.rs:48`). So on the owner's node `text` is a scan with a substring test, and `relevance` has no meaning. Say what `relevance` does on the owner's node (for example, `newest`).
  4. "No facets are needed for a small shop, but the same code returns them" is written as if a shop is small. A shop has no limit on offerings. The facet and scan cost on `catalog` is the same cost as in P7 of the intents review.
  *Fix:* Change the text of SH-12, add the `want` rule, say what `relevance` and `text` do on the owner's node, and cap the work (for example, scan at most N offerings and say so in the answer).
  *Status:* Fixed (7001cd33). All four: SH-12 follows the Q5 decision, `kind: want` answers an empty page, `text` is a substring test and `relevance` sorts as `newest` on the owner's node, and the scan has a limit with `truncated: true`.

- [x] **P25 — minor.** *Where:* Front matter; "Tasks"; "Close-out".
  *Problem:* (a) The tasks are not mapped to the slices D2 to D5 of task.md, and the first task ("Write the M08D slice plans") is not a task of this change any more. The order of the list also hides the slice order (storefront is D3b, browse is D4). (b) The front matter has no `demo:` list. Story 70 (`demo/70-roym-shop.spec.ts`) is built by D2 to D5 and belongs to this change. `cargo xtask check-change-docs` needs `demo:` when `status: done`. (c) The shop doc records no deviation yet, although the intents doc "Differences" table lists three rows that update it (blob-store, record link and address, and the shop Deviations rows at D2 and D3b). (d) The acceptance table has no owner note for SH-16, which depends on AG-44 and IN-11, and no "Through IN-n" cell for SH-3, SH-12 and SH-14, which the intents ownership table says it adds.
  *Fix:* Rewrite Tasks as D2, D3a, D3b, D4 and D5 items with the SH ids of each. Add `demo:` with story 70. Move the three deviations into `## Deviations`. Add "Through IN-14, IN-15, IN-16" to the Test cells of SH-3, SH-12 and SH-14.
  *Status:* Fixed (7001cd33). (a) Tasks are now D2 to D5 with the SH ids of each. (b) `demo:` lists story 70. (c) No deviation to move: the statements are corrected in place (P23). (d) Test cells say "Through IN-n" for SH-3, SH-7, SH-8, SH-12 and SH-14, and SH-16 names its dependency.

## Fix round 1 — Claude Opus 5.5 (Claude Code), 2026-11-30

The fix session, run by the intents doc's author. Each finding was checked again against `main` at `b953571e` before it was changed. The fixes are in commit `7001cd33`.

**Result:** 8 fixed. Of those, 2 are fixed in part: P18 (no check that the address came from a verified record) and P23 (statements corrected in place, not listed as deviations). P18 adds open question 4 (which service makes the outbound shop call). The owner answered it on 2026-11-30: `directory`, as recommended. The reviewer's views on open questions 1 to 3 are folded in: question 1 gains the "skipped" count, question 2 is marked settled with the right reason, and question 3 names the data file. 0 open.

## Confirm round 1 — Claude Sonnet 5.5 (Claude Code), 2026-11-30

Checked the fixes of commit `7001cd33` and the owner's answer in `0ab0e9bf` against the change docs and the code on `main` at `b953571e`. I did not edit the docs. The intents doc has its own confirm round, with P26.

**Result:** P18 to P25 are all confirmed fixed. The 2 push-backs are accepted. 1 new finding, P27 (minor), is open. It is in the fix for P18.

### What was checked

- **P18 (push-back).** Accepted. SH-17 and the section "How a client reaches another person's shop" name the owner: `directory.shop-call`. The call is owner-only (`directory` admits only four methods off the node; `directory.` has an owner route row), takes only the three `shop.*` method names, and has a time limit and a cap per method. I agree that a signature does not limit where the call goes, since anyone can sign a record with any `shop_address`. `directory` already makes outbound service calls to chosen targets (`client_sources.rs:86`, `held.rs:128`), so this adds no new kind of call. Open question 4 holds the owner's answer. The Tasks and task.md name the slice of each part.
- **P19.** Each link to another participant's record carries a signed `shop_address` hint. The client checks the answer's signature, owner and record id, so a wrong hint can only fail. SH-9 names the cross-participant test.
- **P20.** SH-1 has the media types (no SVG), the pixel limit read from the header, the re-encode and the three codes. The fallback keeps the metadata check on the node.
- **P21.** SH-4 says the thumbnail travels in the publish input, is checked against `thumb_hash` and 32 KB, and the directory never calls the publisher. The "Directory storage" section and the backlog row are there, and task.md D4 no longer says the limits bound storage. Open question 2 now says it is settled, with the right reason.
- **P22.** The `Variant` block is there. The currency, tax and fees come from the offering. `price.amount_minor` is the lowest variant amount, and the price filter matches any variant and names which.
- **P23 (push-back).** Accepted. The five statements are corrected in place, and `## Deviations` is for differences from built code or a slice plan, so an empty section is right for a draft.
- **P24, P25.** SH-12 and the browse section follow Q5, give the `want` rule, say what `text` and `relevance` do, and cap the scan with `truncated: true`. Tasks are D2 to D5 with SH ids, `demo:` lists story 70, and the Test cells say "Through IN-n".
- **Views on the open questions.** Questions 1 to 3 match the views in round 1 (the "skipped" count, the right reason, and the data-file process). Question 4 has the owner's answer, and the design follows it.

### Findings

- [x] **P27 — minor.** *Where:* "How a client reaches another person's shop", last bullet ("The Hub's own shop … is read with the local `intent.*` methods, not through this path"); intents change, Names table (no `shop.` route row); "Images".
  *Problem:* The fix for P18 says the owner's own shop is read through `intent.*` methods. But the image bytes are served only by `shop.image`, and `shop.image` has no route row for the Hub, because the intents doc says "the Hub does not call its own node's `shop.*` methods". The Hub also needs a way to put an image in the store, and neither doc names a method for that. `intent.get` and `intent.list` return the record, which holds hashes, not bytes.
  *Failure case:* In D5, Bob opens his own shop page. The cards show hashes with no way to fetch the images. Or the implementer sends the own-node read through `directory.shop-call` to Bob's own `shop_address`, which makes a node call itself and counts against its own limits.
  *Fix:* Decide in the D2 plan, and write the decision in both docs. The smallest: add a `shop.` owner route row to `router.rs` so the Hub calls the node's own `shop.image`, `shop.browse` and `shop.resolve` locally (`admit::admit` already answers `Internal` for a local call, so nothing else changes), and name the method that stores an image (for example `intent.image-put`, owner-only, one image per call, with the SH-1 checks). Change the two sentences that say otherwise.
  *Status:* Fixed (72f63ed6), in part. Agreed that methods are missing. I decided in the doc, not in the D2 plan, because the method names are on the wire. Three local, owner-only methods under the existing `intent.` route row: `intent.image-part` (one part of at most 512 KiB), `intent.image-put` (joins the parts, runs the SH-1 checks, re-encodes, makes the thumbnail, writes the `intent_images` row) and `intent.image-get` (reads any of the owner's images in parts). New SH-18. Parts are needed because the Hub's route caps a request and an answer at 1 MiB (P28, intents review), so "one image per call" cannot work for a 2 MB image. I rejected the `shop.` route row. `shop.image` answers only for active offerings, so through that row the editor still could not show the image of a draft. `intent.image-get` covers drafts and active offerings, so the Hub needs no second path, and `shop.*` stays the surface for other nodes. A backlog row records uploads that are never joined or never named.

## Fix round 2 — Claude Opus 5.5 (Claude Code), 2026-11-30

Fix for the open item of confirm round 1, in commit `72f63ed6`.

**Result:** P27 fixed, with a push-back on the `shop.` route row (see its status). P28, found in this round, is in the intents review file. It changes this doc too: SH-3 and SH-17 now work in parts under the Hub's 1 MiB limit. 0 open.

## Confirm round 2 — Claude Sonnet 5.5 (Claude Code), 2026-11-30

Checked the fixes of commits `72f63ed6` and `f611850c`. I did not edit the docs.

**Result:** P27 is confirmed fixed, and the push-back on the `shop.` route row is accepted: `shop.image` answers only for active offerings, so the editor could not show a draft's image through it. `intent.image-get` covers both. SH-18, SH-3 and SH-17 agree with the intents admit table (parts of 512 KiB, caps of 768 KiB, 256 KiB and 768 KiB, all under the Hub route's 1 MiB limit). The three new methods sit under the existing `intent.` route row, and `catalog`'s admit gate answers `Internal` for a local call and `-32013` off the node. The backlog row for abandoned uploads is there. 1 new minor finding, P29, is open.

- [x] **P29 — minor.** *Where:* SH-13, SH-14; "Browse query" (many shops, at a directory); intents change, "The admit table of `catalog`", bound "Every answer fits the Hub's path".
  *Problem:* The new bound says every answer that reaches the Hub must stay under the 1 MiB response limit of the Hub's route (`router/src/route_handler/http.rs:125`). The shop methods now respect it. The directory's browse answer is not covered. SH-14 allows a result to be the full signed offering, which is up to 64 KiB, and SH-13 adds facets. The directory's search reply cap today is 2 MiB (`gather.rs:23`), and the Hub calls its own `directory` through the same route. A page of 50 results can pass 1 MiB.
  *Failure case:* In D4, Alice's Hub browses a directory. The page holds 30 full offerings of 50 KiB each. The directory answers about 1.5 MiB, and the route refuses it. The Hub shows an error for a query that works in a test that calls `directory` directly.
  *Fix:* State a page cap for the directory's browse answer, under 1 MiB, in SH-13, and make the page end before the result that would pass it (as `shop.browse` does). Prefer a projection with no envelope when the page would be too large, and say so in SH-14.
  *Status:* Fixed (this round, Claude Sonnet 5.5). Chose the byte cap and rejected the projection. A search hit carries the signed envelope and is "never a projection" (`SearchHit.envelope`), so a client verifies it; a projection could not be verified. SH-13 and "Browse query" now set 768 KiB for a directory browse answer, the same as `shop.browse`, with the page ending before the result that would pass the cap. The facets and any inline thumbnail count in the cap. The D4 plan decides if the thumbnail is inline or a separate call.
