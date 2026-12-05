# M08D slice D5 — review

*Reader: the developer who fixes the D5 plan and writes the D5 code, and the project owner. This file holds the review findings for slice D5 (Hub shop pages and close-out). Plan review findings are P1, P2, …. Code review findings are R1, R2, …. Ids are never renumbered.*

## Plan review round 1 — Claude Sonnet 5.5, 2026-12-05

Plan reviewed: [slice-d5-implementation-plan.md](slice-d5-implementation-plan.md) (written by Claude Opus 5.5), on `feat/m08d-d4b-browse-query-directory-side` at `1c9779e6` (the plan was written at `b3619ba6`; the commits since then change only docs, so every code link was read at the same code).
Checkout: the main checkout `/Users/pari/gitSyneroym/syneroym`, not a git worktree. The owner asked to work on the current branch and not to pull `main`, so nothing was pulled. D4b (PR #415) is not in `origin/main` yet (`main` is at `9eca8c6c`, D4a), which is what the plan's step S0 expects.
This is round 1, so there are no earlier items to re-check.

**The prompt's fill-in values.** The prompt named `MILESTONE: M08A`, `MILESTONE_DIR: M08A-open-foundation` and `BRANCH: feat/m08d-d5-hub-shop-close-out`. D5 is a slice of M08D, and its plan is in `M08D-intents-and-shop/`. The M08A folder has no D5 plan. I used the M08D folder. The plan's own point P1 (section 2.2) names the same slip. The branch is the one the owner told me to use.

**Change docs.** The prompt lists six docs: roym-intents, roym-shop, roym-value-exchange, roym-agreements, roym-intent-matching and roym-multilingual. [task.md](task.md) section 3 says "Change docs: all" for D5, and its table (lines 21 to 28) lists the same six. No doc that task.md names is missing from the list. I read all six. The plan puts each row in the doc that owns the criterion: SH-6, SH-11, SH-14 to SH-17 in the shop doc; the new `directory.shop-browse` name in the intents doc; AG-44 in the agreements doc; VX-54 in the overview; ML-9 and ML-26 in the multilingual doc. That split is right.

**Summary:** 0 blocker, 5 major, 13 minor. All 18 are open after this round.

### What was checked and found correct

- **Links to code.** I read the target of every `file:line` link in the plan. These are right: `browse_ops.rs:325` (`browse_source`), `output.rs:80` (`ResultCheck`), `reads.rs:25`, `eval.rs:71`, `browse.rs:48` and `:76`, `storefront.rs:28` and `:29`, `filter.rs:284` (`$in`), `api.rs:37` (`WIRE_REACHABLE`), `shop_call.rs:34`, `merge.rs:22` and `:60`, `verify.rs:140`, `intent/as_listed.rs:135`, `contract.rs:101` (`assert_eq!(table.len(), 38)`), `as_listed_tap.ts:79`, `:104` and `:119`, `main.ts:172` and `:202`, `navigation.ts:11`, `directory.ts:58` and `:457`, `record_forward.ts:238`, `i18n.ts:28`, `editor.ts:420`, `resolve.ts:71` and `:96`, `70-roym-shop.spec.ts:69`, `50-roym-deal.spec.ts:263`. One link is wrong: the description prefill in `messages.ts` is at line 588 (`listingInput.value = preFill.listingId`), not 557 (P18).
- **File sizes.** `directory.ts` 569, `messages.ts` 1,253, `listings.ts` 771, `editor.ts` 509, `as_listed_tap.ts` 253 and `browse_ops.rs` 429 lines, as section 7.3 says.
- **`intent_id` is a stored field at both places.** `BrowseRow.intent_id` in `catalog` ([browse_ops.rs:43](../../../../crates/roym_catalog/src/app/browse_ops.rs#L43)) and `BrowseIndexRow.intent_id` in `directory` ([search_ops.rs:88](../../../../crates/roym_directory/src/app/search_ops.rs#L88)) are plain top-level fields, so the plan's `{"intent_id": {"$in": ids}}` clause needs no schema change and no version bump (section 3.2 is right).
- **`can_agree_as_listed` is safe for a variant offering.** `as_listed_ready` calls `ready()`, which does not look at variants. `VariantRequired` comes only from `terms_from_offering`, when the tap names none. So the check's flag stays true for the story's kurta.
- **`directory.` is owner-only by prefix.** The new method needs no route change in `web`. It is not in `WIRE_REACHABLE`, so another node answers `-32013`.
- **The lazy chunk can be served.** `web` serves the Hub from one tar bundle (`mise.toml:55`, `roym.toml:30`), and the Hindi catalog is already a separate file loaded by `import.meta.glob` (`i18n.ts:28`). So a Vite chunk needs no server change.
- **The Hub route has room.** `{ answer, checks }` is at most the 800 KiB raw cap plus one check per result. A check is about 0.3 to 1.5 KB with the two new fields. 50 of them add at most about 75 KB, so the worst case stays under 1,048,576 bytes.
- **The shop's page is cut by bytes.** `shop.browse` cuts a page before the result that would pass 768 KiB and sets `next_cursor`. That cut is what P1 depends on.
- **Parity numbers.** The last browse scenario is 328 ([browse.rs:263](../../../../crates/roym_web/tests/dual_build_parity/browse.rs#L263)), so 329 and later are free. The plan reuses 329 twice (P8).
- **Backlog rows.** Rows 574, 588, 596, 597, 600, 601, 602, 669, 673, 710, 711, 715 and 739 exist in [deferred-backlog.md](../../deferred-backlog.md) with the text the plan quotes.
- **Living-doc lines.** `roym-integrated-experience-spec.md` rows 244 to 246, `developer-guide.md` lines 1845 to 1847, 1976 and 1980, and `system-architecture.md:923` hold what the plan says.
- **"How this is shown to an end user".** It has 6 plain bullets and 3 developer bullets, and its words follow the writing rules. One command in it does not run the new test (P9).
- **Both builds.** The new Rust code is in `roym_core`, `directory` and `roym_federated_query`, shared by both builds. The plan runs `mise run build:roym` before parity. I found no build-specific gap.
- **The write rules.** The plan names no planning id in code, no suppression and no `mod.rs`.

### The extra points of the prompt

The focus is "none". I spent most of the time on what the plan does not cover: what a buyer sees when a page is cut, what the node actually reads under the 50-row limit, which fields the Hub may trust, what the consent text holds when a variant is chosen, and how an offering page gets its record.

### Owner questions — reviewer view

The owner has answered Q1 to Q9 (a). I do not change those answers. My view of each, and where a finding changes its detail:

- **Q1 (two PRs): (a).** The split is clean: D5a is one story a buyer can see, and D5b touches the editor. The close-out must wait for both, as the plan says.
- **Q2 (`directory.shop-browse`): (a).** One evaluator in Rust. (b) skips the "matches the query" test and costs up to 50 calls. (c) is a second evaluator.
- **Q3 (`intent_ids`): (a), with the section rules of P1.** One call per section is right, but the plan does not set the page size, and a page can be cut by bytes. Without P1 the page says an offering is "no longer offered" when it is not.
- **Q4 (a "Search in" choice): (a), with P12.** One place to search. The search text must not go to a stranger's node on every key.
- **Q5 ("Ask" names the variant in the description): (a).** A new signed field would change both nodes for a value nobody checks by code. P3 asks that the label in the description use the reader's language when the offering has it.
- **Q6 (price and unit on a hit): (a).** The row says "directory hits". P7 asks for the price rule for a variant offering, and P13 for the shape files.
- **Q7 (the want hook point moves to M08F): (a).** A hook point with no reader cannot be tested the way a reader uses it.
- **Q8 (all four editor rows): (a).** Each is small once the form loads a saved offering. P15 and P16 ask for two guard tests.
- **Q9 (one lazy chunk, 12 KB; main script +5 KB): (a), with P11.** The English message file is part of the main script, so about 60 new messages count against the +5 KB limit. Measure early, not at S7.

### Findings

- [ ] **P1 — major.** *Where:* [D-D5-6](slice-d5-implementation-plan.md#L599) ("Each section is one `shopBrowse` call with `intent_ids`"; "An id the shop did not answer: '1 offering in this section is no longer offered'"); [`DEFAULT_PAGE_SIZE`](../../../../crates/roym_core/src/browse.rs#L52) (20); [`fill_page`](../../../../crates/roym_core/src/browse/page.rs) (the 768 KiB cut and `next_cursor`).
  *Problem:* The plan counts every id that is not in the answer as "no longer offered" (backlog row 600). But one call answers at most `page.size` results (20 by default). It also ends before the result that would pass 768 KiB, and it sets `next_cursor`. A collection holds up to 32 ids. With `thumbnails: true`, one result can be about 107 KB (a 64 KiB envelope and a 32 KB thumbnail as about 43 KB of base64), so a byte cut can leave only a few results on the page. The plan sets no page size for a section and does not say how the Hub follows `next_cursor`.
  *Failure case:* Bob's "Summer" section names 32 active offerings. Alice opens it. The Hub calls with the default size 20. The answer has 20 results and a cursor. The Hub says "12 offerings in this section are no longer offered". All 12 are active.
  *Fix:* Say in D-D5-6: a section call sets `page.size` to the number of ids (at most 32, under `MAX_PAGE_SIZE` 50). If the answer has `next_cursor`, the section shows "More" and sends the same query with the cursor. The Hub counts "no longer offered" only when the last page has no cursor: ids not seen in any page of that section. Tests in `shop.test.ts`: `a_section_longer_than_one_page_asks_for_more` and `an_id_on_the_next_page_is_not_counted_as_missing`. Also name the page size of "All offerings" (the plan says 20) and say that the featured list is a section with at most 8 ids.
  *Status:* Open.

- [ ] **P2 — major.** *Where:* [D-D5-1](slice-d5-implementation-plan.md#L519) (`shownResults` keeps results whose check is `verified` and `matches_query`, the issuer and the shop address); [D-D5-5](slice-d5-implementation-plan.md#L586); [D-D5-12](slice-d5-implementation-plan.md#L687); [`check.rs:56`](../../../../crates/roym_core/src/browse/check.rs#L59) (`thumb_ok`).
  *Problem:* The check has a field `thumb_ok`: false when the thumbnail bytes do not hash to the signed `thumb_hash`, or the result's thumbnail hash is not the payload's first image. The plan's `shownResults` does not read it, and no test asks for it. A shop or a directory can then send other JPEG bytes, and the Hub draws them as the offering's picture. The same rule is missing for two more fields: the Hub must use `check.intent_id` (from the payload), not the wrapper's `result.intent_id`, and it must drop a second result with an id it has already shown.
  *Failure case:* A shop answers a result whose `thumb.data` is a different JPEG. `verified` and `matches_query` are true. `thumb_ok` is false. The Hub draws the other picture next to the real title and price.
  *Fix:* Add three rules to `shownResults` and one test each in `browse_client.test.ts`: (a) a picture is drawn only when `check.thumb_ok` is true and `thumb.data` is present; with `thumb_ok` false the result is still listed, with no picture and with no "Show photo" button for that hash; (b) the result's identity is `check.intent_id`, and a repeated id is dropped and counted; (c) the data URL type is always `image/jpeg`, never from the answer. D-D5-12 should say when "Show photo" is offered: only when `thumb.data` is absent, `shop_address` and the payload's first image exist, and `thumb_ok` is true.
  *Status:* Open.

- [ ] **P3 — major.** *Where:* [D-D5-9](slice-d5-implementation-plan.md#L651) ("one radio button per variant (label and amount)"); [as_listed_tap.ts:142](../../../../crates/roym_web/ui/src/screens/as_listed_tap.ts#L142) to `:231` (`shownLang`, `viaMt`, `viewed_lang`); [`scope_of`](../../../../crates/roym_core/src/as_listed.rs#L202) and `VARIANT_JOIN` (`as_listed.rs:179`); backlog row 710.
  *Problem:* With a variant, the quote's scope text is the offering title joined with the variant's label, in each language the offering has (`scope_of`). That text is part of what the person agrees to. The tap panel shows the price, the payee and the three deal texts, in `shownLang`. It sets `viewed_lang` and `viewed_via_mt` from how those texts were shown. The plan draws the variant label in an unnamed language and does not show the scope line at all. A Hindi reader of an English-only offering gets machine-translated deal texts (`viewed_via_mt: true`), and an English label "Size M" that no `viewed_lang` covers. Until D5b adds label translation rows, every variant offering made in the Hub has an English-only (author-language-only) label (`editor.ts:420` refuses translations with variants).
  *Failure case:* Alice reads Hindi. Bob's offering is English with sizes. She taps "Agree as listed". The panel shows Hindi (machine) texts and a radio "Size M — ₹1,200" in English. The enquiry says `viewed_lang: hi`, `viewed_via_mt: true`. Nothing tells her that the label she chose is the original English and that it is part of the scope.
  *Fix:* Add a rule to D-D5-9 and a test. (a) The panel shows the scope as two lines, the offering title and the chosen label, never a joined string (so the Hub does not copy `VARIANT_JOIN`). (b) Each line is in `shownLang` when the offering has an author translation for it; otherwise it is the original, with the same "machine version / original binds" note the deal texts get. (c) The radio list uses the label in the reader's language when the offering has it, else the original. Tests in `as_listed_tap.test.ts`: `a_hindi_reader_of_an_english_variant_offering_sees_the_original_label_with_the_note` and `an_authored_hindi_label_is_shown_in_hindi_and_is_not_marked_machine`. Add one sentence to the SH-16 deviation row.
  *Status:* Open.

- [ ] **P4 — major.** *Where:* [D-D5-1](slice-d5-implementation-plan.md#L505) (tab state `{ ownerDid, shopAddress, intentId? }`); [D-D5-7](slice-d5-implementation-plan.md#L618) ("Opened from a result, a find hit ('Open') or a link"); [D-D5-5](slice-d5-implementation-plan.md#L595) (the offering page calls `intent.verify { envelope }`); [`runEnvelope`](../../../../crates/roym_web/ui/src/directory/search.ts) (a find run's stored envelope).
  *Problem:* The offering page needs a signed envelope, but the tab state holds only an id. A result from a list has its envelope. A find hit can get it with `runEnvelope(runId, record_id)`, which works only while the node holds that run and gives the version the directory showed. A link has none. The plan does not say where the page gets its record in each case, or which version "Agree as listed" names. A tap names a record version (`as_listed.record_id` comes from the envelope).
  *Failure case:* Alice taps "Open" on a hit, and the shop tab opens with `intentId` only. The page has nothing to verify. Or she opens it from a hit whose offering has a new price; the page shows the new price, but the hit showed the old one, and nothing says so.
  *Fix:* Say in D-D5-1 and D-D5-7: the offering page always loads the current version from the owner's shop with `resolveIntentLink` (it checks the signature, the issuer, the id and the active state), so the tab state is `{ ownerDid, shopAddress, intentId, envelope? }`. A result from a list passes its already verified envelope as `envelope`, to skip the call. A find hit passes none. The page shows the version it loaded, and "Agree as listed" and "Ask" use that version. Tests in `offering_page.test.ts`: `a_page_opened_with_an_id_loads_the_current_version`, `a_page_opened_with_an_envelope_makes_no_resolve_call`, `a_withdrawn_offering_says_so`.
  *Status:* Open.

- [ ] **P5 — major.** *Where:* [D-D5-6](slice-d5-implementation-plan.md#L615) ("`truncated` with no filter: 'This shop has more offerings. Choose a category.'"); [P5 of section 2.2](slice-d5-implementation-plan.md#L393); [`read_rows`](../../../../crates/roym_catalog/src/app/browse_ops.rs#L186) and [`text_matches`](../../../../crates/roym_catalog/src/app/browse_ops.rs#L306); [`SHOP_READ_LIMIT`](../../../../crates/roym_core/src/browse.rs#L61) (50).
  *Problem:* `shop.browse` reads at most 50 rows in id order for every query, then tests the rest in the guest. The data layer narrows only by category, attribute tokens (eq and in) and price. A text test, an area test, an attribute range and a free-text attribute value run after the read. So the row limit also cuts a text search. The answer says `truncated.results: true` and `truncated.facets`, but the plan shows a message only for an empty query, and says nothing about facet counts. The Hub's filter panel has a text box, so this is the common case.
  *Failure case:* Bob's shop has 120 active offerings. Alice types "kurta" in the shop's search box. The one match is the 90th row in id order. The answer is empty with `truncated.results: true`. The page says "No offerings match." The facet "Size M (1)" counts only 50 rows.
  *Fix:* Replace the rule with: whenever `truncated.results` is true, the list shows a line "Only part of this shop was read. Choose a category or a price to narrow it." under the results, and it shows that line instead of "No offerings match" when the list is empty. Whenever `truncated.facets` is true, the panel marks each facet count as "at least". Tests in `shop.test.ts` and `filter_panel.test.ts`: `an_empty_truncated_answer_does_not_say_no_match`, `a_truncated_facet_count_is_marked`. Add to the new backlog row of section 8: a text search in a shop of more than 50 offerings reads 50 rows only.
  *Status:* Open.

- [ ] **P6 — minor.** *Where:* [D-D5-9](slice-d5-implementation-plan.md#L653) (`{ loadEnvelope, conversationAddress }`; "Ask" calls `conversation.open`); [`as_listed_tap.ts:224`](../../../../crates/roym_web/ui/src/screens/as_listed_tap.ts#L224); [`as_listed.rs:112`](../../../../crates/roym_transaction/src/app/enquiry_ops/as_listed.rs#L112) (`as-listed-wrong-conversation`).
  *Problem:* A find hit has `conversation_address`. A browse result and its check do not. The plan does not say where `conversationAddress` and the prefill's `listingId` come from for a result or the offering page. `enquiry.set` refuses a tap when the offering's `conversation_address` is not the opened conversation's peer.
  *Failure case:* An implementer passes `shop_address` (the owner's `catalog`) as the address. `conversation.open` opens the wrong service. The tap answers `as-listed-wrong-conversation`.
  *Fix:* Add one line to D-D5-9: both come from the verified payload (`payload.conversation_address`, and `check.intent_id` for `listingId`), read as D-D5-5 says. Add a test in `shop/actions.test.ts` that a result's "Ask" opens the payload's address, not the shop address.
  *Status:* Open.

- [ ] **P7 — minor.** *Where:* [D-D5-7](slice-d5-implementation-plan.md#L618) and [D-D5-10](slice-d5-implementation-plan.md#L670) (price and unit); [`ResultCheck.price`](../../../../crates/roym_core/src/browse/output.rs#L80) (`ItemPrice` has no `model`).
  *Problem:* The plan does not say what price a result card shows for an offering with variants, or for a price model that is not fixed. The signed price of a variant offering is its lowest variant amount. With a filter "Size: M", the check's `variant_ids` names the matching variants, and the plan uses neither. A hit's `HitPrice` has a `model`, but the check's price does not.
  *Failure case:* Alice filters by size L (₹1,300). The card says "₹1,200" because that is the lowest amount over all sizes.
  *Fix:* Add to D-D5-7: a card of an offering with variants says "from ₹X"; when `check.variant_ids` is not empty, the Hub reads those variants' amounts from the verified payload and shows the lowest of them, with "from" only if more than one matches. A quote-only or other non-fixed model shows the model's word, not an amount. Test: `a_size_filter_shows_the_matching_variant_price`.
  *Status:* Open.

- [ ] **P8 — minor.** *Where:* [section 6.2](slice-d5-implementation-plan.md#L761) ("parity 329 to 331"); [section 7.1](slice-d5-implementation-plan.md#L825) ("Parity 329" for `intent_ids`, and "Parity 329 to 331" for `directory.shop-browse`, line 834); [section 6.12](slice-d5-implementation-plan.md#L814) ("parity 330").
  *Problem:* The three places give overlapping scenario numbers. 329 is both the `intent_ids` scenario and the first `shop-browse` scenario. Two rows named "330" and "331" mean different things.
  *Failure case:* Two scenarios get the same number, or the contract-row test cites the wrong one.
  *Fix:* Give each scenario one number: 329 `intent_ids` (shop and directory), 330 `directory.shop-browse` of one page, 331 a shop that answers more results than asked, 332 an unreachable shop. Use the same numbers in 6.2, 6.12 and 7.1.
  *Status:* Open.

- [ ] **P9 — minor.** *Where:* ["How this is shown to an end user"](slice-d5-implementation-plan.md#L193) (`cargo nextest run -p syneroym-substrate --test roym_browse_e2e shop_browse`); [section 7.1](slice-d5-implementation-plan.md#L835) (the new test is `node_b_reads_a_collection_of_node_a_with_intent_ids`).
  *Problem:* nextest filters by a substring of the test name. `shop_browse` matches `shop_browse_of_the_read_limit_of_large_offerings_answers_inside_the_call_limit` but not the new test.
  *Failure case:* A developer runs the command from the plan and does not run the new test.
  *Fix:* Name the new test `shop_browse_reads_a_collection_with_intent_ids`, or change the command to name the test.
  *Status:* Open.

- [ ] **P10 — minor.** *Where:* [D-D5-13](slice-d5-implementation-plan.md#L700) (the kurta gets "acceptance `instant`, 'not limited', instant cap 5, quote valid 1 hour, payment after the work, the three deal texts, and a currency payee, as story 50 does"); [`publishListing`](../../../../crates/substrate/tests/e2e/hub-helpers.ts#L174) (its as-listed block also sets the price model to `fixed`, checks `tax included`, and picks a payment method); [`ready()`](../../../../crates/roym_core/src/intent/as_listed.rs#L140) (`TaxNotIncluded`).
  *Problem:* The list leaves out two fields that story 50's setup sets: a fixed price model and `tax included`. Without them `as_listed_ready` answers `tax-not-included` or `price-not-fixed`, `can_agree_as_listed` is false, and the button never appears. Story 70's kurta has no price block today (its price comes from the variants).
  *Failure case:* The implementer follows the plan's list, and test 5 fails at "Agree as listed is visible".
  *Fix:* List the two fields. Better: move story 50's as-listed block steps into one helper used by both stories, so the second story does not copy the first. Say so in D-D5-13.
  *Status:* Open.

- [ ] **P11 — minor.** *Where:* [Q9](slice-d5-implementation-plan.md#L335) and [section 7.4](slice-d5-implementation-plan.md#L893); [section 6.7](slice-d5-implementation-plan.md#L786) (sizes are measured at S7); [`i18n.ts:28`](../../../../crates/roym_web/ui/src/i18n/i18n.ts#L28) (every `.ftl` except `en.ftl` is its own file).
  *Problem:* `en.ftl` is part of the main script. D5a adds about 45 English messages, D5b about 15. The tap panel, the directory select and buttons, the `shop` tab renderer and the `RequestPreFill` change are also in the main script. The limit for the whole of D5 is +5 KB (`gzip -9`). D3b2 added +2,718 for one panel and a parser. The plan measures only at S7, after the code is written.
  *Failure case:* S7 finds the main script +6.5 KB. The tap panel and the messages are already used in five tests.
  *Fix:* Measure after S4 (the tap panel and the messages) and after S6, record the numbers in the PR, and say in Q9 where each part lands. If the English messages for the chunk alone are over about 2 KB, tell the owner at S4, not at S7.
  *Status:* Open.

- [ ] **P12 — minor.** *Where:* [D-D5-8](slice-d5-implementation-plan.md#L638) ("the search box becomes the `text` of a browse query"); [D-D5-12](slice-d5-implementation-plan.md#L687); the shop deviation "New: a browse query tells the asked node the buyer's text and area" ([roym-shop/change.md:369](../../changes/roym-shop/change.md)).
  *Problem:* A browse query sends the buyer's text and area to the shop or directory that is asked. The plan says opening a shop is the person's action, but it does not say when a text box or a filter tick makes a new call. If each key or tick calls, the stranger's node learns every partial word.
  *Failure case:* Alice types "ladies kurta" in a shop's search box. The shop's node sees "l", "la", "lad" and so on.
  *Fix:* Add to D-D5-8 and D-D5-12: a text search runs on the "Search" button or Enter only; a filter tick or a sort change runs one call per action; no call on a key press. Test: `typing_in_the_search_box_makes_no_call_until_search_is_pressed`.
  *Status:* Open.

- [ ] **P13 — minor.** *Where:* [section 4](slice-d5-implementation-plan.md#L490) (the audit names `directory_browse_source.json`); [section 6.2](slice-d5-implementation-plan.md#L763); [D-D5-4](slice-d5-implementation-plan.md#L576) ("Its three callers"); [`method_shapes/directory_find_with_hits.json`](../../../../crates/roym_web/tests/method_shapes/directory_find_with_hits.json); [`roymctl/.../browse/tests.rs:116`](../../../../apps/roymctl/src/commands/roym/browse/tests.rs#L116).
  *Problem:* The plan lists one shape file to update and one to add. Q6 changes `MergedHit`, so `directory_find_with_hits.json` changes too. D-D5-4 changes `ResultCheck`, so `directory_browse_source.json` changes, and a `ResultCheck` literal in the `roymctl` tests needs the two fields. `check_result` has about seven more callers in tests besides the three in code.
  *Failure case:* `mise run verify` fails at S1 or S3 on a shape file or a literal that the plan did not name.
  *Fix:* List in S1, S2 and S3: the shape files `directory_browse_source.json`, `directory_find_with_hits.json` and the new `directory_shop_browse.json`; the `ResultCheck` literal in `roymctl`'s tests; the test calls of `check_result`. In the audit table, add a row for `roymctl roym find --json`, which prints the two new hit fields.
  *Status:* Open.

- [ ] **P14 — minor.** *Where:* [D-D5-1](slice-d5-implementation-plan.md#L507) ("The tab has no button in the tab bar"); [`show` in main.ts](../../../../crates/roym_web/ui/src/main.ts#L186) (each tab replaces its container).
  *Problem:* A person reaches the shop tab from a hit or a result, and every tab click draws a fresh screen. So the person has no way back to the hit list or the shop's list after the offering page, and any tab click loses the shop's filter state. After "Agree as listed" the Hub opens Messages, and Back is not defined either. No tab button is highlighted while the shop tab is open.
  *Failure case:* Alice opens a kurta from a filtered list, reads it, and wants the list again. She has no button for it, and her filter is gone.
  *Fix:* Say in D-D5-1: the offering page has a "Back to the list" button that redraws the shop page with the same query (kept in the tab's state, not in the URL); the shop tab sets no highlighted tab, and the plan says so. State that a tab switch loses the filter state, as the Directory tab does today, and add the word "later" in the backlog row if the owner wants it kept.
  *Status:* Open.

- [ ] **P15 — minor.** *Where:* [D-D5-14](slice-d5-implementation-plan.md#L715) (load a saved offering); [section 7.1, D5b](slice-d5-implementation-plan.md#L864) (`an_edit_keeps_the_variant_ids`, `an_edit_keeps_the_links`); [`variants_section.ts:89`](../../../../crates/roym_web/ui/src/listings/variants_section.ts#L89) (the id follows the label).
  *Problem:* The editor builds more than 20 fields of the payload (`params.*` in `editor.ts`) and each has its own control. A loaded offering must fill all of them and sign the same payload when nothing is changed. The plan tests two fields only. The variant row's code input is rewritten from the label while a person types (`variantIdFromLabel`), so editing the label of a loaded variant can change its id.
  *Failure case:* Bob fixes a typo in "Size M". The id changes from `size-m` to `size-m-1`. An open as-listed enquiry that names `size-m` now fails with `variant-unknown`.
  *Fix:* Add two tests: `an_unchanged_load_and_save_signs_the_same_payload` over a fixture with every field set (compare the payload except the version time), and `editing_a_loaded_variant_label_keeps_its_id`. Say in D-D5-14 that a loaded row's code is fixed and only a new row gets a derived code.
  *Status:* Open.

- [ ] **P16 — minor.** *Where:* [D-D5-14](slice-d5-implementation-plan.md#L730) ("Link from my listing": "adds the link ... and saves"); [S10](slice-d5-implementation-plan.md#L801).
  *Problem:* One tap on the other person's page signs and saves a new version of the person's own offering. If that offering is already published to a directory, the directory keeps the older version until the person publishes again, and the plan says nothing about this. The plan also names no confirmation, no limit on links, and no rule for a draft or withdrawn offering.
  *Failure case:* Alice taps "Link from my listing" by mistake. A new signed version of her offering is saved with a link to Bob's. Nothing asked her first.
  *Fix:* Add to D-D5-14: the button opens a small panel (choose own offering, relation, then "Save link"). It shows the relation and the target title before it saves. It refuses an offering that already has `MAX_LINKS` (16) links, with the node's own code. After the save it says "Publish again to update directories" when the offering has a publication. Tests for each.
  *Status:* Open.

- [ ] **P17 — minor.** *Where:* [D-D5-3](slice-d5-implementation-plan.md#L559); [`reads.rs:25`](../../../../crates/roym_core/src/browse/reads.rs#L25); [`BrowseIndexRow`](../../../../crates/roym_directory/src/app/search_ops.rs#L87).
  *Problem:* `intent_ids` is a field of the shared `BrowseQuery`, so `directory.browse` accepts it too. At a directory it matches the id alone. Two issuers can publish the same `intent_id` only by a content-hash collision, so the risk is small. But the plan's tests and its Behaviour-change audit name only the shop, and the field's doc comment must say it filters ids and not (issuer, id). M08F reuses this query for hard filters, and the plan says `intent_ids` must not block it (section 0).
  *Failure case:* None now. A later reader assumes the id is unique per issuer and builds on it.
  *Fix:* Add a directory case to `intent_ids.rs` (`a_directory_browse_reads_only_the_listed_ids`) and one sentence in the field's doc comment. Add `directory.browse` to the audit row for `BrowseQuery`.
  *Status:* Open.

- [ ] **P18 — minor.** *Where:* [section 2.2 P8](slice-d5-implementation-plan.md#L408) and [section 9](slice-d5-implementation-plan.md#L952) (living docs); [`messages.ts:588`](../../../../crates/roym_web/ui/src/screens/messages.ts#L588); [roadmap.md:66](../../roadmap.md) and [M08-overview.md](../M08-overview.md).
  *Problem:* (a) The plan's link to the prefill in `messages.ts` is line 557. The line is 588 (`listingInput.value = preFill.listingId`), and `descInput` is created at 574. (b) The close-out list has no row for [roadmap.md:66](../../roadmap.md) (M08D is "planning") or the M08 overview's progress line. D5 is the last slice of M08D, so both change. (c) The status row for D4 says "Merged", but PR #415 is not in `main` yet. S0 depends on that merge.
  *Failure case:* The roadmap still says M08D is "planning" after D5b merges.
  *Fix:* Correct the link. Add the roadmap row and the overview's progress line to section 9, or say that a separate milestone close-out slice does them. In S0, check that `git merge-base --is-ancestor` shows #415 in `main` before the branch is cut.
  *Status:* Open.
