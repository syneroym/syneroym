---
status: done
living-docs-touched:
  - AGENTS.md
  - docs/TERMINOLOGY.md
  - docs/system-architecture.md
  - docs/system-requirements-spec.md
  - docs/developer-guide.md
  - docs/roym-integrated-experience-spec.md
  - docs/demo/demo.md
  - docs/planning/deferred-backlog.md
demo:
  - crates/substrate/tests/e2e/demo/70-roym-shop.spec.ts
---
# Roym shop primitives

*Reader: developers who plan and build Milestone 8, and the project owner.*

This change gives every participant a **shop**: a browsable set of their offerings with images, attributes, variants, sections and links. A buyer can browse one shop, or filter offerings from many shops through a directory (an exchange after M08F), with the same query. Every answer is JSON with stable record links. The Hub renders it as pages. Any other client can render it in its own way.

It is built in [M08D](../../milestones/M08D-intents-and-shop/task.md), slices D2 to D5, together with the [intents](../roym-intents/change.md) change. The intents change owns the intent record, the names, and the gate that the shop's wire methods pass through (IN-14 to IN-16). This document owns every `SH-*` criterion: what each shop method returns, and how a buyer's node calls it.

Terms used here:

- **Participant, offering, want, intent, exchange:** see the [Value Exchange](../roym-value-exchange/change.md) change. An **offering** is today's `listing`. An **intent** is an offering or a want.
- **Directory:** today's SynOrg search service (`roym_directory`). This change is built in M08D at the directory. In M08F the directory's search half becomes the **exchange**, and everything this document says about the directory moves with it.
- **Taxonomy:** the shared list of category codes with labels per language (see the [multilingual](../roym-multilingual/change.md) change). M08B already added attribute definitions to it.
- **Attribute:** a typed property of an offering, defined per category. Examples: `fabric = cotton` for clothes, `veg = true` for food, `seats = 4` for a taxi.
- **Facet:** a count of matching offerings per attribute value, returned with a browse answer so a client can show filters ("Cotton (12)").
- **Variant:** one buyable version of an offering, such as size M in blue.
- **Collection:** a named section of one shop, such as "Breakfast" or "Kids".
- **Storefront:** a signed record that describes one shop as a whole.
- **Record link:** a stable reference to a signed record, which any client can resolve.
- **`shop_address`:** the routing id of the owner's `catalog` service, signed into each offering and the storefront (intents change, IN-16).

## Problem

A listing today has a title, a summary, up to 8 categories, prices, and product or service details ([`listing.rs:187`](../../../../crates/roym_core/src/listing.rs#L187)). It has:

- no images. Every Roym service imports the `blob-store` interface, and the native build has `AppBlobStore` ([`app_host/src/lib.rs:272`](../../../../crates/app_host/src/lib.rs#L272)), but no service calls it yet;
- no attribute values. The taxonomy defines attributes since M08B ([`taxonomy.rs:40`](../../../../crates/roym_core/src/taxonomy.rs#L40)), but an offering cannot carry them, so a buyer cannot filter by size, material or diet;
- no variants;
- no way to group listings into sections or to link related ones;
- no shop page. A buyer sees single listings in a directory search, never one participant's whole range.

Directory search filters only by category, area, free text, `open_to` and `extension` ([`directory.rs:163`](../../../../crates/roym_core/src/directory.rs#L163)). Price and product terms are signed but not filterable (a deferred-backlog row from M06C).

## Scope and non-goals

- In scope:
  - Images on offerings and on the storefront: stored in the owner's blob store, referenced by content hash, with a small thumbnail.
  - Attribute values on offerings, checked against the taxonomy's definitions, and the parent rule.
  - Variants with their own attribute values, label and amount.
  - Collections and featured offerings, in a signed storefront record.
  - Links between offerings (own and other participants').
  - One **browse query** shape, used on a participant's own node (to browse one shop) and at a directory (to browse many). It returns results, facets and a cursor.
  - Wire-reachable, read-only shop methods on a participant's node, so another node can browse a shop with no directory.
  - The local method on the buyer's node that calls another person's shop.
  - Hub pages: shop page, offering page with images, filter side panel.
- Not in scope:
  - Stock counts, carts, delivery tracking. These are work steps, so they belong in [Roym extensions](../roym-extensions/change.md).
  - Video. Images only in M8.
  - A web page for visitors who have no node (for example a link opened in any browser). The JSON answer would serve it later. The delivery path (the WebRTC browser path or a public gateway) is a backlog row.
  - Ranking by reputation. See the [intent matching](../roym-intent-matching/change.md) change.
  - Browse across many directories through the federated query library (M08F, M08D task.md section 5).

## Acceptance criteria

| ID | Criterion | Test |
| --- | --- | --- |
| **Images** | | |
| SH-1 | An owner adds up to 8 images to an offering and to the storefront. Each image is stored in the owner's blob store. The signed record holds its SHA-256 hash, media type, width, height, bytes, and alt text with a language tag. Only `image/jpeg`, `image/png` and `image/webp` are accepted (`image-type`). An image over 2 MB, or whose header declares more than the pixel limit, is refused before it is decoded (`image-too-large`). The stored image carries no metadata: the node re-encodes it, or, in the fallback, refuses one that carries metadata (`image-metadata`). | D2: `cargo nextest run -p syneroym-roym-core image::` (29 tests: each format, each refused segment or chunk, the trailing-byte rule, the ICC exception, both side limits); `contract_images.rs` `image_put_answers_each_refusal_code`; story 70 uploads a photo with a GPS block and checks the stored bytes. D3b, for the storefront: `contract_storefront.rs` `a_storefront_image_is_served_by_shop_image`, `a_removed_storefront_image_is_not_served`, `a_hash_shared_with_an_offering_stays_until_both_drop_it`; parity 311. |
| SH-2 | Each image has one thumbnail, at most 32 KB (the Hub makes it, and the owner's node checks it; see Deviations). The thumbnail's hash is in the signed record too. | D2: `contract_images.rs` `a_thumbnail_is_served_with_its_image`, `a_second_thumbnail_for_a_stored_image_keeps_the_first`, `an_image_that_is_its_own_thumbnail_is_stored_once`, `a_png_thumbnail_is_refused`; `contract_image_limits.rs` `a_thumbnail_of_exactly_the_limit_is_accepted_and_one_more_byte_is_not`. |
| SH-3 | A client gets a full image from the owner's node by hash, in parts of at most 512 KiB (`shop.image` with an offset; the node serves 256 KiB parts, see Deviations), through the buyer's node (SH-17). A changed image byte fails the hash check over the whole image, and the image is not shown. | Through IN-14, IN-15, IN-16. D2: `roym_shop_e2e.rs` `node_b_reads_node_a_image_through_its_own_node` (joins the parts and checks the SHA-256); the Hub's `images/read.test.ts` (12 rows, including `shows nothing when one byte changed`) and `screens/directory.test.ts` `a tap shows photo not available when the hash differs`; story 70. |
| SH-4 | A directory stores one thumbnail per offering published to it (the first image), so search results show an image when the owner's node is offline. The thumbnail travels in the publish input. The directory checks it against `thumb_hash` and the 32 KB limit, and never calls the publisher to fetch it. | D4b: `thumbnail_ops` and `contract_browse_directory.rs` (`a_wrong_thumbnail_is_refused_before_any_write`, `a_withdraw_with_a_wrong_thumbnail_still_withdraws`, `a_replay_with_no_thumbnail_keeps_the_stored_one`, `a_new_version_with_another_image_deletes_the_stored_thumbnail`, `a_refresh_from_a_newer_node_adds_the_thumbnail`, `a_stored_thumbnail_is_deleted_by_unpublish_prune_and_import`); `directory_publish_with_thumbnail.json`; parity 326; `roym_browse_e2e.rs` `the_directory_answers_with_the_thumbnail_while_the_owner_is_stopped`. |
| **Attributes and variants** | | |
| SH-5 | The taxonomy defines attributes per category: a code, a type (choice, number with unit, yes or no, text), allowed value codes for a choice, and labels per language. A child category has its parent's attributes too. | D3a: Hub `taxonomy/taxonomy.test.ts` `attributesFor` (a category's own attributes, a group's attribute on its child and on the group itself, two categories give each attribute once, an unknown code gives none). D4: `taxonomy/tests.rs` `attributes_for_a_child_include_its_groups`, `browse/tests/facets.rs` `facets_follow_the_taxonomy_order_with_the_parent_rule`. |
| SH-6 | An offering carries attribute values. A value of a defined attribute is checked against its type. A value of an unknown attribute is allowed, and shown as raw code and text. | D3a: `intent/tests/attributes.rs` (the value's JSON types, the shape rules, `check_types_rows`, an unknown attribute, a known attribute outside the categories); `contract_variants.rs` `a_wrong_type_is_refused_on_save_with_its_attribute`, `a_hand_signed_wrong_type_still_verifies`, `withdraw_works_for_a_value_the_taxonomy_does_not_know`; parity 306 and 307. D5: `shop/offering_page.test.ts` `shows labels, an unknown value, a wrongly typed value and the unit`. |
| SH-7 | An offering can have variants. Each variant has a `variant_id`, a signed `label`, attribute values, an `amount_minor`, and an optional SKU. The currency, the tax rule and the fees are the offering's. The offering's `price.amount_minor` is the lowest variant amount (`variant-price`). A buyer's enquiry names one variant. | D3a: `intent/tests/variants.rs` (round trip, 32/33, id shape, label, label languages, 8/9 values, price rows, SKU, check order); `as_listed/tests/variant.rs` (the three reasons, the variant amount, the joined scope); `contract_variants.rs` (save, each refusal code, 32 variants); `transaction` `as_listed_variant.rs` (the tap's row, the owner's answer and wait, the automatic acceptance, the status read); parity 306 to 308; `roym_as_listed_e2e.rs`; story 70. D5: `listings/load.test.ts` ("an edit keeps the variant ids", "editing a loaded variant label keeps its id"), `listings/translation_rows.test.ts` (a label in each offering language); story 70's edit step. Through IN-11 for the deal terms. |
| **Storefront, collections, links** | | |
| SH-8 | A participant signs one storefront record: name, about text, language tag, images, collections (each with a name and an ordered list of offering ids), featured offerings and `shop_address`. | D3b: `storefront/tests.rs` (the shape rows, a round trip, the verify rows); `contract_storefront.rs` (`a_storefront_set_and_get_round_trip`, `a_second_set_supersedes_the_first`, `storefront_set_answers_each_refusal_code`, the three unknown-field rows, `nine_storefront_images_are_refused`, `an_unstored_storefront_image_is_refused`, `a_storefront_over_the_signed_limit_is_refused`, `a_collection_naming_an_unknown_offering_is_refused`, `a_want_id_in_a_collection_is_refused`, `a_draft_id_in_a_collection_is_refused`, `a_storefront_with_no_shop_address_is_refused`, `the_profile_shop_address_is_copied_to_the_storefront`, `export_and_import_carry_the_storefront`, `an_imported_storefront_of_another_person_is_refused`, `an_imported_storefront_with_another_id_is_refused`, `a_bundle_with_two_storefronts_is_refused`); parity 309 and 310. Hub: `listings/storefront_editor.test.ts` (a saved storefront loads into the fields; the fields save in order; only active listings are offered; the `shop-visible-note` is drawn; the 500-row note; each refusal message; a saved listing reaches the panel); `i18n/hindi-screens.test.ts` draws the panel in Hindi; story 70. D5: `listings/storefront_editor.test.ts` (`shows a row per translation and keeps an edited one`). Through IN-16 for `shop_address`. |
| SH-9 | An offering can link to other offerings by record link, with a relation code (`related`, `accessory`, `alternative`, `part-of`). A link to another participant's offering carries that participant's `shop_address` as a signed hint next to the link, and is verified when it is shown. A test shows a link to another participant's offering, resolved and verified. | D3b: `intent/tests/links.rs` (the shape rows, a want with links, the existing refusals first, the unchanged bytes); `contract_links.rs` (each save refusal, a hand-signed unknown relation, a withdraw past the checks); parity 312; `roym_shop_e2e.rs` `a_link_to_another_persons_offering_resolves_and_verifies` and `a_wrong_hint_finds_no_record`. Hub: `records/resolve.test.ts` (a resolved link verifies; a wrong issuer, a wrong id and a withdrawn status are mismatches; a refused call is not-found; an unreachable shop is unreachable; an own link uses the own address) and `listings/links_section.test.ts` (the four labels, an own link with no hint, Remove) and `listings/links_section.test.ts` ("does not offer the listing whose slug is being edited"); story 70 resolves a storefront link only, and no story links two offerings (backlog row). D5: `shop/offering_page.test.ts` (`links from my listing with the target's shop address as the hint`, `refuses a seventeenth link before it saves`, `says to publish again when the listing is published`), `listings/load.test.ts` ("an edit keeps the links, with the hint"). |
| SH-10 | A record link has one text form that any client can parse and resolve: the owner's DID, the record type and the record id. | D3b: `roym_core::link` `every_valid_vector_parses_and_formats_back`, `every_invalid_vector_answers_its_error`, `a_did_keeps_its_case`, `intent_and_storefront_build_their_links`, over `link/vectors.json`. Hub: `records/link.test.ts` reads the same vectors file (every valid vector parses and formats back; every invalid vector answers its word; a space at either end is not trimmed; `storefrontLink` uses the id `main`). |
| **Browse** | | |
| SH-11 | One browse query shape: category code (with sub-categories), attribute filters, price range in one currency, area, text, intent kind, sort, page size and cursor. | D4a: `browse/tests/check.rs` (one row per bound, in the check order; an unknown input field is ignored; a cursor for another sort and a price sort with no currency are refused); `contract_browse.rs` `shop_browse_refuses_each_bad_field`; parity 320. D5: `browse/tests/intent_ids.rs` (`only_the_listed_ids_are_read`, `facets_count_only_the_listed_ids`, `an_id_outside_the_list_does_not_match`, `a_directory_browse_reads_only_the_listed_ids`, `too_many_ids_are_refused`, `a_bad_id_is_refused`, `a_repeated_id_is_refused`); parity 329. |
| SH-12 | A participant's node answers the browse query over its own active offerings, through a wire-reachable read-only method (`shop.browse`). `kind: want` answers an empty page. On the owner's node, `text` is a substring test over the title and the summary, `sort: relevance` is the same as `newest`, and the method scans at most a fixed number of offerings per call and says so in the answer when it stopped early. | D4a: `contract_browse.rs` `shop_browse_lists_only_current_active_offerings`, `shop_browse_with_kind_want_answers_an_empty_page`, `shop_browse_text_is_a_substring_of_title_or_summary`, `shop_browse_finds_an_offering_past_the_read_limit_by_category`, `shop_browse_without_a_filter_stops_at_the_read_limit_and_says_so`, `shop_browse_ignores_unknown_input_fields`, `shop_browse_filters_by_area`, `the_largest_query_compiles_and_answers`, `export_and_import_rebuild_the_browse_columns`, `an_intents_row_without_a_browse_row_is_not_listed`; parity 319 to 323; `roym_browse_e2e.rs` `shop_browse_of_the_read_limit_of_large_offerings_answers_inside_the_call_limit`. No test checks that `sort: relevance` orders as `newest` (found at the M08D close-out; backlog row). |
| SH-13 | A directory answers the same query over the offerings published to it, and returns facets: counts per attribute value and per sub-category for the current filters. A browse answer is at most 768 KiB of JSON, so it fits the 1 MiB limit of the Hub's route. The page ends before the result that would pass the cap, and the cursor names the last result kept. The facets, and any thumbnail sent in the page, count in the cap. | D4b: `search_ops/tests.rs` (`browse_index_row_serializes_its_columns`, `measure_largest_index_row`), `remote_call/tests.rs` (`cap_check_accepts_at_limit_and_refuses_one_byte_over`), `browse/tests/page.rs` (`a_page_ends_before_the_result_that_passes_the_cap`, `the_largest_result_always_fits_one_page`); `contract_browse_exchange.rs` and `contract_browse_exchange_queries.rs` (`exchange_browse_filters_by_price_and_counts_other_currencies`, `exchange_browse_facets_count_without_their_own_filter`, `exchange_browse_sends_each_issuers_evidence_once`, `exchange_browse_leaves_out_a_suspended_member`, `exchange_browse_with_kind_want_answers_a_saved_want`, `exchange_browse_ignores_unknown_input_fields`, `exchange_browse_filters_by_area`, `exchange_browse_stops_at_the_read_limit_and_says_so`, `exchange_browse_stops_at_the_row_limit_with_multi_area_offerings`, `exchange_browse_with_thumbnails_on_a_fresh_exchange_answers`, `a_standing_change_keeps_the_browse_columns`, `reindex_fills_the_new_columns`, `the_largest_query_compiles_and_answers`); `exchange_browse.json` and `exchange_browse_source.json`; parity 118, 324, 325, 327, 328; `roym_browse_e2e.rs` `a_full_browse_source_page_from_many_issuers_fits_the_time_and_the_hub_route`. M08D built one directory. M08F built the search across many exchanges with the same query (`exchange.find`, EM-18 and EM-19 in the [exchange and membership change](../roym-exchange-membership/change.md)) and a real relevance order at the exchange (IM-6). A shop still orders `relevance` as `newest` (backlog), and no test checks that. |
| SH-14 | Each result is the signed offering itself (or a projection that names the record and its hash), plus its thumbnail hash and source. The client verifies it as it does today. | D4a: `browse/tests/check_result.rs` `check_result_takes_fields_from_the_payload`, `check_result_flags_a_result_that_does_not_match`, `check_result_drops_an_unknown_variant_id`, `check_result_flags_a_thumbnail_that_does_not_hash`, `check_result_flags_a_want_a_draft_and_a_withdrawn_version`; `roymctl` browse tests (`a_failed_verify_is_flagged`, `a_result_that_does_not_match_the_query_is_flagged`, `a_wrong_variant_id_is_not_printed`, `a_thumbnail_that_does_not_hash_is_refused`, `a_result_from_another_shop_is_flagged`); story 70. D4b: `contract_browse_directory.rs` `browse_source_checks_each_result` (bad signature, wrong thumbnail bytes, wrong category, lapsed member) and `roymctl` `directory_reply_prints_membership_and_json`. Through IN-15. D5: `browse/tests/check_result.rs` `the_check_names_the_issuer`, `can_agree_as_listed_follows_the_payload`; `contract_shop_browse.rs` `checks_each_result_of_a_shop_page`, `a_result_from_another_owner_is_named_by_its_issuer`; parity 330 and 331; `roym_browse_e2e.rs` `shop_browse_reads_a_collection_with_intent_ids`. |
| SH-15 | A browse answer is JSON only. The Hub renders it as a shop page and a filtered list. A test drives the same answer through `roymctl` to prove no Hub logic is needed. | D4a, `roymctl` part: `browse/tests.rs` (`build_query_fills_each_flag`, `typed_attribute_values`, `a_value_that_does_not_parse_is_refused`, `prints_results_facets_and_the_next_page`, `an_at_least_count_says_so`); `cli_args.rs` `roym_browse_help_lists_the_filters`; story 70's terminal step. D4b, `roymctl --directory`: `directory_reply_prints_membership_and_json`, `cli_args.rs` (`--directory`), story 70's terminal step (`--directory`). D5, the Hub part: `shop/browse_client.test.ts` (`shownResults` hides a failed check, a non-matching result, another issuer and another shop, counts them, drops a repeated id and always draws `image/jpeg`); `screens/shop.test.ts` (the storefront and its sections, More across a cut page, a missing id, a truncated read, the matching variant's price, a search only on Search); `shop/filter_panel.test.ts` (facet counts, an at-least count, an attribute filter, a price that needs a currency, typing makes no call); `shop/offering_page.test.ts` (load by id or envelope, a withdrawn offering, pictures and links on a tap); `screens/directory_browse.test.ts` (the Search in choice and a source page with membership lines); story 70 test 5. |
| **Actions on an offering** | | |
| SH-16 | An offering page and a search result each offer two actions. "Agree as listed" appears when the offering has complete terms (agreements AG-44). For an offering with variants it names the chosen variant in `as_listed.variant`. "Ask" opens the conversation with the owner, with an enquiry form that already names the offering (and the variant) and its category. Neither action asks the person to copy an address or an id. | Depends on AG-44 and IN-11. D5: `screens/as_listed_tap.test.ts` ("needs a choice before Send and names the chosen kind", "follows the choice in the price line", "choosing a second kind clears the first", "confirming the machine text before choosing a kind allows send", the two label-language cases, `tapTerms` cases); `shop/actions.test.ts` ("fills the description with the title and the chosen kind", "opens the payload's conversation, not the shop address", "names the one variant a filter matched on a result card", "shows Ask alone on a slot offering"); `shop/offering_page.test.ts` ("shows Agree as listed on a complete offering with no links field", "follows the node verdict for Agree, not the payload", "shows Ask alone on a slot offering"); `screens/directory_hit.test.ts` ("Open shop and Open open the shop tab with the signed address"); `screens/directory.test.ts` ("hit-engage button is named Ask and opens conversation with listing id and categories"); `screens/messages.test.ts` (the description prefill); story 70 test 5 and its Ask step. |
| **Reaching another shop** | | |
| SH-17 | The buyer's node has one local, owner-only method that calls a `shop.*` method on another node's `catalog`: `directory.shop-call`. It takes a `shop_address`, a method name and its input. It accepts only the three `shop.*` method names, makes one outbound call with a time limit, refuses an answer over that method's cap, and returns the answer unchanged. The client verifies the answer (signature, owner, hash). | D2, for `shop.image`: parity `shop.rs` scenarios 298 to 303 (the read, an anonymous caller, a refused method name, an oversized answer, an unreachable shop, a remote refusal); `roym_shop_e2e.rs` `a_full_read_part_of_another_node_fits_the_hub_route`. D3b, for `shop.resolve`: parity 313, 314 and 315; `roym_shop_e2e.rs` the link test and `a_wrong_hint_finds_no_record`; `method/tests.rs` `the_resolve_cap_is_256_kib`; `contract_storefront.rs` the `shop.resolve` rows. D4a, for `shop.browse`: `method/tests.rs` `the_browse_cap_is_above_the_page_cut`; parity 322; `roym_browse_e2e.rs` `node_b_browses_node_a_shop_and_the_answer_fits_the_hub_route`. |
| SH-18 | The owner's Hub uploads an image in parts of at most 512 KiB (`intent.image-part`), joins them into one image (`intent.image-put`), and reads any of the owner's own images in parts, drafts too (`intent.image-get`). Every request and every answer on the Hub's path stays under its 1 MiB limit. `intent.set` refuses an image reference whose hash `intent.image-put` did not store, or whose size or type differs from the stored one (`image-unknown`). | D2: `contract_images.rs` (29 rows) and `contract_image_limits.rs` (5 rows, each limit inside and outside); `roym_shop_e2e.rs` `the_hub_route_holds_a_full_upload_part`, `a_two_megabyte_image_round_trips_in_four_parts` (each asserts both body lengths are under 1,048,576); Hub `images/upload.test.ts` (5) and `images/codec.test.ts` (5). |

## Design

### Images

- Roym services use the `blob-store` host interface they already import. Images are written to the owner's blob store, which is content-addressed (SHA-256 of the plaintext) and encrypted at rest. A blob is stored under the service id, so only `catalog` reads the images that `catalog` wrote.
- The record holds `{hash, media_type, width, height, bytes, thumb_hash, alt, lang}` per image. Limits (owner answer, 2026-11-30): 8 images, 2 MB each, 32 KB thumbnails.
- **Allowed types:** `image/jpeg`, `image/png`, `image/webp`. SVG is refused, because it can hold a script. The node checks the type from the file's first bytes, not from the name the client gives.
- **Decoding cost:** "2 MB" bounds the file, not the pixels. A small PNG can decode to hundreds of MB, and `catalog` runs in a WASM component with a 256 MiB cap. So the node reads the width and the height from the header first, and refuses an image over a pixel limit before it decodes it. The D2 plan sets the limit (a first value: 4,096 × 4,096) and chooses a library that decodes with bounded memory.
- **No metadata:** a phone photo often holds its GPS position in EXIF data. A seller's product photo taken at home could publish the home. The node re-encodes each image when it makes the thumbnail, and stores the re-encoded image, so no metadata is kept.
- **Fallback:** thumbnails are made on the owner's node, in Rust (`unverified`: an image crate that builds for `wasm32-wasip2` with the needed formats, within the size limit). If none fits, the Hub re-encodes the image and makes the thumbnail in the browser (drawing to a canvas removes metadata). The node then checks the type, the size and the pixel limit from the header, and refuses an image that still carries metadata (a JPEG `APP1` EXIF segment, a PNG `eXIf` chunk, a WebP `EXIF` chunk).
- **One call is under 1 MiB.** The Hub reaches its own node on a route that caps a request and an answer at 1 MiB each, so a 2 MB image travels in parts of at most 512 KiB (about 683 KiB of base64), up and down. The blob store's `blob-writer` cannot live across two calls, so each uploaded part is stored as its own small blob until the parts are joined.
- **Upload (SH-18).** Three local, owner-only methods on `catalog`, under the existing `intent.` route row:
  - `intent.image-part { data }` stores one part (at most 512 KiB) as a blob, with a row in `image_parts`, and answers `{ part_hash }`.
  - `intent.image-put { parts: [part_hash] }` (1 to 4 parts, at most 2 MB in total) reads the parts in order, checks the type, the size and the pixel limit from the header, decodes, re-encodes, makes the thumbnail, and stores both with `open-upload`. It writes an `intent_images` row for each, with no owners yet, deletes the parts, and answers `{ hash, media_type, width, height, bytes, thumb_hash }`. The Hub puts that reference into the offering, and `intent.set` adds the offering as an owner (intents change, "The admit table of `catalog`"). In the fallback, the call also takes `thumb_parts`, the thumbnail that the browser made, and checks it instead of making one.
  - `intent.image-get { hash, offset }` answers one part of any image that has an `intent_images` row, with or without owners. The editor uses it to show the image of a draft. `shop.image` cannot, because it answers only for active offerings.
- An upload that is never joined, or an image that is joined but never named by a record, stays in the blob store. A backlog row records the cleanup.
- Full images are served to other nodes by `shop.image` on the owner's node, by hash and offset, only for a hash that a current active offering or the current storefront names. The bounds of this method are in the intents change, "The admit table of `catalog`".

### How a client reaches another person's shop

The Hub is a page in a browser. It talks to one node, its own, through `web`, and `web` passes a method to a sibling service through the route table. No Roym service calls another person's `catalog` today. Only `directory` calls other nodes (`client_sources.rs`, and the federated query library it links). So a buyer's client needs a local method that makes the outbound call.

- **Where:** `directory`, as `directory.shop-call`. `directory` is already the one Roym service that talks to a stranger's node, and it links the federated query library, whose outbound call has a time limit and a size cap. A second service with outbound calls would need a second review of the same risks. In M08F the method moves with the directory's client half.
- **Who can call:** the owner's own clients only (`require_internal`, as every `directory` method except the four in its admit table). It is not in `directory`'s admit table, so another node cannot use it to make this node call out.
- **Input:** `{ shop_address, method, input }`. `method` must be `shop.image`, `shop.resolve` or `shop.browse`. Any other name is refused before a call is made.
- **The call:** one outbound call with `CallTarget::Service(shop_address)`, a time limit (a first value: 10 s), and the answer cap of that method (768 KiB, 256 KiB, 768 KiB). An answer over the cap is refused. Nothing is stored. Every cap leaves room under the 1 MiB answer limit of the Hub's route. For a full image, the Hub calls once per part.
- **Checks:** the method returns the answer as it came. The client verifies it: a record by its signature and its owner DID, an image by its hash. The method does not need to check that `shop_address` came from a verified record. Anyone can sign a record with any `shop_address`, so a signature would not limit where the call goes. What limits the call is the owner-only caller, the three method names, the time limit and the cap.
- **The Hub:** reads `shop_address` from a verified offering, a directory hit, the storefront, or a link hint (SH-9), and calls `directory.shop-call`. The Hub's own shop (the person's own offerings, drafts too) is read with the local `intent.*` methods, and its images with `intent.image-get`, not through this path. There is no `shop.` route row.

### Attributes in the taxonomy

M08B added the attribute definitions to the taxonomy data file (`crates/roym_core/taxonomy/base.json`), with labels in the Hub's label files (English and Hindi). This change adds attribute values on offerings and the rule that a child category has its parent's attributes (D3a). Values of a choice attribute are codes with labels, so filtering works across languages with no translation. Text attributes are free text with the record's language tag.

### Variants

```text
Variant {
  variant_id:   [a-z0-9-], 1..32 characters, unique in the offering, stable across versions
  label:        LocalText   // "size M", in the offering's languages; part of the deal scope (IN-11)
  attributes:   [AttributeValue]
  amount_minor: i64         // in the offering's price.currency
  sku:          string?
}
```

- The currency, `tax_included` and `fees_minor` come from the offering's `price`. A variant cannot change them, so the complete terms that IN-7 checks on the offering hold for every variant.
- An offering with variants still has a `price`. Its `amount_minor` must be the lowest variant amount (`variant-price`), so a reader that does not know variants (a directory sort, an older client) shows a "from" price.
- The browse price filter tests every variant. An offering matches when at least one variant's amount is inside the range, and the result names the variant ids that are inside it.

### Storefront and collections

`storefront` is a new signed record type, one current version per participant, published with the participant's offerings. Collections live in the storefront, not in each offering, so reordering a section changes one record. The storefront carries `shop_address`, copied from the profile as for an offering (intents change, IN-16).

### Record links

Text form: `roym:<owner-did>/<record-type>/<record-id>`. The exact grammar is set in the D3b plan. The link text carries no host or address, so it stays valid when the owner moves to another node.

To resolve a link to another participant's record, a client needs that participant's `shop_address`. No discovery path maps a person's DID to their `catalog`, and the `shop_address` of the linking record names the linker's shop, not the target's. So each link in a record carries the target's `shop_address` as a signed hint next to the link text:

```text
links: [ { relation, link, shop_address? } ]   // shop_address is required when the link's owner is not the record's owner
```

The client calls `shop.resolve` at the hint through `directory.shop-call` (SH-17), then checks the answer: its signature, its owner (must be the DID in the link) and its record id (must be the id in the link). A wrong hint can only make the check fail. It cannot make a wrong record look right. A link to the owner's own record uses the record's own `shop_address`.

### Browse query

```text
kind:        offer | want
category:    taxonomy code; matches the code and its sub-categories
attributes:  [ { code, op: eq | in | range, value(s) } ]
price:       { currency, min_minor, max_minor }
area:        an Area (as today)
text:        free text
sort:        relevance | newest | price-asc | price-desc
page:        { size, cursor }
```

The same shape serves:

1. **One shop**, on the owner's node (`shop.browse`). Every current active offering counts (intents change, [Q5](../roym-intents/change.md#open-questions)). `kind: want` answers an empty page, because no wire method returns a want (IN-15). `catalog` has no text index, so `text` is a substring test over the title and the summary, and `relevance` sorts as `newest`. The method scans the current active offerings, because `catalog` has no index for these filters. A shop has no limit on offerings, so the method scans at most a fixed number of them per call (the D4 plan sets it), and the answer says `truncated: true` when it stopped early. Facets are computed over the scanned offerings.
2. **Many shops**, at a directory. The directory's index adds attribute and price columns to today's projection, and its FTS5 text index serves `text` and `relevance`. A result is the signed envelope, as a search hit is today (`SearchHit.envelope` is never a projection, so a client can verify it). An envelope can be up to 64 KiB, so a page of 50 can be about 3 MiB. The Hub reaches its own directory on a route that caps an answer at 1 MiB, so the page is cut by bytes: at most 768 KiB, ending before the result that would pass it. The cap is the same as for `shop.browse`, for every caller, so a client pages in the same way on one shop and on many.
3. **Many directories**, through the federated query library (see [Roym open foundation](../roym-open-foundation/change.md)), in M08F.

The [intent matching](../roym-intent-matching/change.md) change uses this query shape as the "hard filter" step.

### Directory storage

A thumbnail adds up to 32 KB per offering at a directory, next to an envelope of up to 64 KiB. The owner chose no per-member cap (M08D task.md section 6, question 3). The publication limit bounds the rate (20 per 24 hours by default, `PublicationLimits` in [`roym_core/src/safety.rs`](../../../../crates/roym_core/src/safety.rs)), not the total: a member who publishes new offerings every day grows the directory with no end. A backlog row records this, with the trigger to add a per-member count cap.

## Open questions

The owner decides. Questions 1, 2 and 4 are settled.

1. **Price filter across currencies.** Recommendation: a price filter names one currency and skips offerings in other currencies. No conversion. The answer says how many offerings it skipped for another currency, so a client can tell "no results" from "results in another currency". **Owner answer, 2026-12-04: the recommendation (D4 plan Q1 (a)).** The count stops at 50 and then says "at least" (see Deviations).
2. **Directory storage per offering.** Settled by M08D task.md section 6, question 3: one thumbnail per offering (the first image), no per-member byte cap. See [Directory storage](#directory-storage) for the backlog row.
3. **Who adds attributes to the taxonomy.** Recommendation: the same process as category codes, which today is a pull request to the project's data file (`crates/roym_core/taxonomy/base.json`). Nobody is blocked meanwhile, because SH-6 allows an unknown attribute and shows it as a raw code.
4. **Which service makes the outbound shop call** (SH-17).
   - (a) `directory`, as `directory.shop-call`.
   - (b) `web`, next to the Hub.
   - (c) `catalog`, next to the shop methods.
   - **Recommendation: (a).** `directory` is already the one Roym service that calls a stranger's node, and it links the federated query library with its time limit and size cap. (b) and (c) would add a second service with outbound calls, and `catalog` would then both answer strangers and call them. **Owner answer, 2026-11-30: (a).** The design above follows it.

## Tasks

Mapped to the slices of [M08D task.md](../../milestones/M08D-intents-and-shop/task.md), section 3. The intents change's tasks cover the gate on `catalog` in the same slices.

- [x] **D2: images.** Size probe for the image library first. Image upload in parts on offerings (`intent.image-part`, `intent.image-put`) with the type, size, pixel and metadata rules; thumbnails; `intent.image-get` for the editor; `shop.image` in parts; `directory.shop-call` with `shop.image`. SH-1 (offerings), SH-2, SH-3, SH-17 (for `shop.image`), SH-18.
- [x] **D3a: attribute values and variants.** Attribute values and the parent rule; variants with `label` and `amount_minor`; `variant-price`. SH-5 (the rest), SH-6, SH-7.
- [x] **D3b: storefront, collections and links.** The record link grammar and parser; the `storefront` record with images and `shop_address`; links with the `shop_address` hint; `shop.resolve`, and `directory.shop-call` accepts it. The Hub's shop panel, related listings, link parser and resolver. SH-1 (storefront), SH-8, SH-9, SH-10, SH-17 (for `shop.resolve`).
- [x] **D4: browse.** The browse query type and one evaluator; `shop.browse` on the owner's node with its scan limit; the same query at the directory with price and attribute columns and facets; the directory stores the thumbnail from the publish input; `directory.shop-call` accepts `shop.browse`; `roymctl roym browse`. SH-4, SH-11 to SH-14, SH-15 (`roymctl`), SH-17 (for `shop.browse`).
- [x] **D5: Hub and close-out.** The shop page, the offering page with images, the filter panel and the results list; the two actions on each offering. Story 70. SH-15 (Hub), SH-16. Every `SH-*` row names its tests. Living docs updated. `status: done`.

## Deviations

Add one line each time the code or a slice plan differs from what this document says. Write it at the moment you notice, not at the end.

Written when the D2 plan was written (2026-12-01, [slice-d2-implementation-plan.md](../../milestones/M08D-intents-and-shop/slice-d2-implementation-plan.md)). A row that depends on an owner answer names the plan's question; the owner had not answered when it was written.

- **SH-1, SH-2, "Images": the fallback is used (D2 plan Q1 (a)).** The size probe (release `wasm32-wasip2`, the workspace's release profile) adds 556,795 bytes for `image` 0.25.10 with JPEG, PNG and WebP, 379,947 bytes with JPEG and PNG, and 263,291 bytes with JPEG only. `catalog`'s 15% limit is about 162,700 bytes, so every variant is over it. The browser re-encodes each image as JPEG and makes the thumbnail; the node checks the type, the size, the width and height and the metadata from the bytes, and stores the bytes it receives. "The node re-encodes each image" and "The owner's node makes one thumbnail" do not hold.
- **"Images", the metadata rule.** The node refuses every JPEG segment, PNG chunk or WebP chunk that is not on a short allowed list (the D2 plan, D-D2-2), not only the three EXIF places named in "Fallback". A phone's XMP block also holds the GPS position.
- **SH-17: the time limit is 2 seconds, not 10.** A guest call is stopped after 5 seconds of wall clock, and the wait for an outbound call counts (`roym_core::directory`, `FIND_SOURCE_TIMEOUT_MS`). `directory.shop-call` uses `DEFAULT_SOURCE_TIMEOUT_MS` (2,000 ms), as `directory.publish-to-source` does.
- **SH-18: one thumbnail part, and `put-blob`.** `intent.image-put` takes `parts` (1 to 4) and one `thumb_part`, because a thumbnail (at most 32,768 bytes) is always one part. It stores the image and the thumbnail with `put-blob`, not `open-upload`: an image is at most 2,000,000 bytes, and the interface asks for `open-upload` only beyond a few MB.
- **SH-18: a part is deleted only when no row names its hash.** The blob store keys a blob by its hash, so a one-part image has its part's hash, and an image uploaded again has the hash of the stored one. After a join, a part's blob is deleted only when its hash is not the image's or the thumbnail's, and no `intent_images` row holds it. An image's blob is deleted only when its last owner is removed and no `image_parts` row holds its hash.
- **New refusal codes.** `image-part-unknown` (`intent.image-put`: a part with no row, or 0 or more than 4 parts), `images-too-many` (`intent.set`: more than 8), `image-not-found` (`shop.image`, `intent.image-get`), `shop-method-not-allowed`, `shop-answer-too-large` and `shop-unreachable` (`directory.shop-call`). `image-type`, `image-too-large` and `image-metadata` carry `data.image` (`part`, `full` or `thumb`), and `image-metadata` carries `data.segment`.
- **SH-14, early (D2 plan Q2 (a)).** From D2, a merged directory hit carries `shop_address` and the first image's `thumb_hash`, read from the verified offering, and the Hub shows that thumbnail through `directory.shop-call`. D4 adds the directory's stored copy (SH-4).
- **Images are not in the `catalog` backup bundle (D2 plan Q5 (a)).** After a restore, an offering names images the new node does not hold, and the Hub shows "image missing". A backlog row records it.

Written in fix round 1 of the D2 plan review (2026-12-01, [slice-d2-review.md](../../milestones/M08D-intents-and-shop/slice-d2-review.md)). These rows add to the D2 rows above; where one changes a row above, it says so.

- **"Images", the metadata rule: three more refusals.** Nothing may follow a JPEG's `EOI` or a PNG's `IEND` (`image-metadata`, `data.segment: "trailing"`): a phone can append a second picture with its own EXIF. A JPEG `APP0` is allowed only as `JFIF\0` with a zero-size thumbnail; `JFXX` and a JFIF thumbnail are refused. A JPEG `APP2` is allowed only as `ICC_PROFILE\0`; the Multi-Picture Format (`MPF\0`, which points at a second picture such as a depth map) and FlashPix are refused. An ICC profile can hold text tags, and the node accepts this on purpose, because a colour profile is needed to show the colours right. If a browser engine writes a segment that the list refuses, the Hub removes it before the upload; the node's list is not widened.
- **SH-2: a thumbnail is always JPEG.** `intent.image-put` refuses any other thumbnail type (`image-type`, `data.image: "thumb"`). The record signs only the full image's `media_type`, so a reader shows a thumbnail as `image/jpeg` and never uses a type from an answer.
- **SH-3, "Images": a read part is at most 256 KiB (D2 plan Q6 (a)).** `shop.image` and `intent.image-get` answer at most 262,144 bytes per call, inside this doc's "at most 512 KiB". A call crosses the network inside a 2-second limit, and a 512 KiB part needs about 2.8 Mbit/s. An upload part stays 512 KiB.
- **SH-3: the client trusts only the hash.** The Hub's reader bounds its loop by the signed size (a thumbnail by 32,768 bytes): it stops on too many calls, an empty part that is not the end, a wrong offset or hash in an answer, a part over 256 KiB, or a size claim over the record's. Then it hashes.
- **SH-18: the upload is sequential, with one retry.** The Hub uploads images one after the other. On `image-part-unknown` it uploads all parts again once. A row can have both roles (image and thumbnail) when the bytes are equal, and a write merges a role, never replaces it.
- **New code `storage-full`.** `intent.image-part` and `intent.image-put` answer it when the blob store answers `quota-exceeded`. A part whose blob is gone answers `image-part-unknown`.
- **SH-14, early: on a tap (D2 plan Q2 (c)).** This changes the row "SH-14, early (D2 plan Q2 (a))" above. A hit carries `shop_address` and `thumb_hash` as that row says, but the Hub reads the thumbnail only when the person taps "Show photo". The node that a hit names is chosen by whoever signed the offering, and a call tells that node that this node looked. If the owner chooses automatic loading instead, the Hub limits it (one call per distinct address per page, at most 4 at once, at most 10 per page, no retry, a cache by hash, and a setting that turns it off).

Written in fix round 2 of the D2 plan review (2026-12-01, [slice-d2-review.md](../../milestones/M08D-intents-and-shop/slice-d2-review.md)).

- **"Images", the metadata rule: `APP14`.** A JPEG `APP14` is allowed only as the Adobe block: its length field is exactly 14, and its data starts with `Adobe`. Any other `APP14` is refused (`image-metadata`, `data.segment: "APP14"`), because an `APP14` can hold up to 65,533 bytes of any data. A browser writes only the 12-byte Adobe block.

The owner's answers to the D2 plan's questions (recorded 2026-12-01): Q1 (a), Q2 (c), Q3 (a), Q4 (a), Q5 (a), Q6 (a), each the plan's recommendation.

- **The rows above that name these answers hold:** the fallback (Q1 (a)), images not in the backup bundle (Q5 (a)), a read part of at most 256 KiB (Q6 (a)), every image and thumbnail JPEG (Q4 (a)), and "SH-14, early: on a tap (D2 plan Q2 (c))".
- **The row "SH-14, early (D2 plan Q2 (a))" does not hold.** The Hub does not load a hit's photo by itself; it loads it only on a tap. The limits written for automatic loading are not built.

Written while building D2 (2026-12-02, DeepSeek V4.1 Flash). These rows
add to the D2 rows above; none of them edits an earlier row.

- **"Images", the metadata rule: a refused segment is named as text.** The
  node's walk reports the refused segment or chunk as a `String`
  (`ImageError::Metadata`), so an unknown PNG chunk or a JPEG marker the list
  does not know still appears in `error.data.segment`. The D2 plan sketched a
  `&'static str`, which cannot name a chunk nobody listed.
- **SH-17: the answer is a transparent wrapper.** `directory.shop-call`'s
  output type is `ShopAnswer(pub Value)`, `#[serde(transparent)]`, so the
  method table names a type a contract check can read; the JSON on the wire is
  the remote answer unchanged. A bare `serde_json::Value` output is refused by
  the method-table check.
- **SH-17: `shop-unreachable` is `internal_error` (-32603)**, with
  `data.code` and `data.reason`. The plan named the code, not the JSON-RPC
  number. `data.reason` is the same word a directory source uses
  (`timed-out`, `not-found`, `refused`, …).
- **SH-1, SH-2: the Hub runs a segment filter (`images/strip.ts`).** WebKit's
  own canvas encoder writes a JPEG `APP1` Exif block and an `APP13`
  Photoshop block, and the node refuses both. The Hub drops every `APPn` that
  is not one of the three the node allows, and every `COM`, on every output.
  The node's list did not change. Playwright's Firefox cannot start in the
  build environment (macOS denies its `plugin-container` sandbox extension),
  so its output was not recorded; the filter is not specific to one engine,
  and both recorded engine outputs are fixtures that a `roym_core` test runs
  through the node's own walk
  (`each_browser_engines_output_passes_the_walk`).
- **SH-18: where the new test rows live.** The picture and upload helpers are
  in `dual_build_parity/image_fixtures.rs`, because both test binaries share
  them; the limit-edge rows are in `contract_image_limits.rs`. A test cannot
  delete a blob directly, so the plan's `a_missing_part_blob_…` row is
  `a_part_hash_with_no_row_answers_image_part_unknown`, and the mapping of a
  missing blob is the `catalog` unit test `a_missing_blob_answers_image_part_unknown`.
- **IN-14's probe needed one rule for a shared input type.** `shop.image`
  and the local `intent.image-get` read one `ImageReadInput`, so the
  method-table check now allows a local method whose input type is a wire
  method's own type. One shape cannot both refuse unknown fields and ignore
  them.
- **SH-3: the client hash rule is proven by the Hub tests.** `roym_shop_e2e.rs`
  no longer has `a_changed_byte_fails_the_hash_check`: it changed a byte in the
  test's own copy, so it proved a property of SHA-256, not of product code.
  The Hub's `images/read.test.ts` `shows nothing when one byte changed` and
  `screens/directory.test.ts` `a tap shows photo not available when the hash
  differs` prove the rule in the code that shows a picture.
- **SH-18: two test names differ from the plan's.** The plan's
  `a_full_part_goes_through_the_hub_route` is
  `the_hub_route_holds_a_full_upload_part` in `roym_shop_e2e.rs`. The plan's
  `person.rs` rows `a_long_shop_address_is_refused` and
  `an_empty_shop_address_is_refused` are one test,
  `a_shop_address_is_bounded`; the name `a_long_shop_address_is_refused` is the
  record's own test in `intent/tests.rs`, as the plan says.
- **SH-18: where the Hub's new parts live.** `listings/shop_fields.ts` holds
  the editor's shop address field and its note, `listings/images_section.ts`
  holds the images block, and `listings/verify_box.ts` holds `buildVerifyBox`,
  which moved out of `screens/listings.ts` as the plan asked, so that file
  stays under its limit. `screens/listings.ts` keeps only the edits that call
  these parts.
- **SH-18: story 70's photo is drawn at test time.** `demo/photo.ts` builds a
  1,600 × 1,200 PNG with fine grain and an `eXIf` GPS block, in place of the
  5,461-byte `assets/kurta.jpg`. The browser's JPEG of it is several hundred
  kilobytes, so the story covers a real photo size and the Hub's copy of a
  large scan before the upload (`images/strip.ts`). The story asserts the
  stored image is over 200,000 bytes.

Written when the D3a plan was written (2026-12-02, [slice-d3a-implementation-plan.md](../../milestones/M08D-intents-and-shop/slice-d3a-implementation-plan.md)). A row that depends on an owner answer names the plan's question; the owner had not answered when it was written.

- **SH-6: the type check runs at save only (D3a plan Q1 (a)).** `intent.set` checks each value of a known attribute against its type in this build's base taxonomy, on the owner's node, before it signs (`attribute-value`, `data.attribute`). Every verifier (a directory, a searcher, `transaction`) checks the shape only, so a choice or attribute that a newer taxonomy adds never makes an older node refuse the record. A hand-signed record with a wrong type verifies; D4's filter and facets and D5's page treat such a value as an unknown value. The check runs in `intent.set` only; `intent.withdraw` never runs it, so taking an offering down does not depend on the taxonomy.
- **SH-6: the value's JSON type.** A value is a JSON string (a choice code or a text), a JSON integer (a number, within ±(2^53 − 1), because the Hub reads a number as a double) or a JSON boolean (a yes-or-no). An unknown attribute may hold any of the three. A want's `required_attributes` use the same value.
- **SH-6: a known attribute outside the offering's categories is allowed (D3a plan Q2 (a)).** It is checked by its type, whatever the categories are. The Hub offers only the attributes of the chosen categories.
- **SH-6: showing a value to another person moves to D5.** D3a stores and checks values; the offering page that shows them, and the raw code and text of an unknown attribute, come with D5.
- **SH-5: the parent rule is in the Hub in D3a.** The listing editor's `attributesFor` offers a group's attributes on its children. The Rust rule comes with D4's facets, because no Rust check in D3a looks at the categories.
- **SH-7: the first limits (D3a plan Q3).** At most 16 attribute values on an offering, 32 variants, 8 attribute values on a variant; a `variant_id` of 1 to 32 characters of `[a-z0-9-]`; a label of 1 to 128 bytes in each language; a `sku` of at most 64 bytes; an `amount_minor` of 0 to 10^15. A code is either on the offering or on its variants, never both (`attribute-duplicate`).
- **SH-7: a variant's label has exactly the offering's languages (D3a plan Q4 (a)).** Its `lang` is the offering's `lang`, and its translations have the offering's translation languages; otherwise `variant-label-languages`. The Hub writes the label in the main language only, so it refuses variants on a listing with translations until D5 adds the translation rows.
- **SH-7: the refusal codes.** `attribute-duplicate`, `attribute-value` (save only), `variants-too-many`, `variant-id`, `variant-label`, `variant-label-languages` and `variant-price`, each with `data.variant` or `data.attribute` where it names one. A want with `attributes` or `variants` is refused with `field-not-for-kind`.
- **SH-7: the Hub makes the variant id when a row is created, and the owner can edit it.** Lower case, runs of other characters to `-`, at most 32 characters; `v<n>` when nothing is left or the id is taken, with `n` the lowest number not used by another row in the form. The row shows the id in a "Code" field, prefilled and kept when the owner edits the label in this form. The form does not load a saved offering's ids; the D5 edit form must load them to keep an id across saves (backlog row).
- **SH-7: the Code field fills from the first label the owner writes.** A new row starts with the lowest free `v<n>`. When the owner first writes a label, the code becomes the label's lower-case form (`Size M` becomes `size-m`) and then stays when the label changes; an owner can edit the Code field at any time, which stops the automatic fill. The plan's wording said the code was prefilled when the row was created, which would leave `v1` and `v2` for the rows story 70 writes. The ids still do not survive a save until the D5 edit form loads them (backlog row).

The owner's answers to the D3a plan's questions (recorded 2026-12-02): Q1 (a), Q2 (a), Q3 (a), Q4 (a), Q5 (a), Q6 (a), each the plan's recommendation. The rows above that name a question hold as written.

Written when the D3b plan was written (2026-12-03, [slice-d3b-implementation-plan.md](../../milestones/M08D-intents-and-shop/slice-d3b-implementation-plan.md)). A row that depends on an owner answer names the plan's question; the owner had not answered when it was written.

- **SH-10: the exact grammar.** `roym:<did>/<record-type>/<record-id>`, with `did` = `did:key:` and 1 to 120 letters and digits, `record-type` = 1 to 32 characters of `[a-z0-9-]`, `record-id` = 1 to 80 characters of `[a-z0-9_-]`, and at most 256 bytes in all. One file of test vectors (`crates/roym_core/src/link/vectors.json`) drives the Rust parser and the Hub's parser.
- **SH-8, SH-10: a storefront's record id in a link is `main` (D3b plan Q4).** A person has at most one storefront, so `roym:<did>/storefront/main` names it, and a client writes the link from the DID alone. The payload has no id field; the envelope's subject is the owner's DID.
- **SH-8: the storefront's fields and first limits (D3b plan Q5).** `name` (1 to 128 bytes, stored as written, never translated), `lang`, `about` (a `LocalText` of at most 2,048 bytes), `images` (at most 8, the offering's rules), `collections` (at most 16; each a `LocalText` name of 1 to 64 bytes and at most 32 offering ids), `featured` (at most 8 offering ids) and `shop_address` (required). Each text's translations are free: the storefront's texts are not part of a deal's scope. `storefront.set` checks that every named id is one of the owner's offerings of kind `offer` and status `active` (`storefront-intent-unknown`), and the 64 KiB signed size (`storefront-too-large`). A later withdrawal may leave the id in place; it was public already.
- **SH-8: a storefront has no status.** Once saved, it is served until the person saves another. A backlog row records that it cannot be hidden.
- **SH-8: three local methods.** `storefront.set`, `storefront.get` and `storefront.verify` on `catalog`, through a new route row `storefront.`.
- **SH-9: the relation is a code checked at save.** Every verifier checks the shape only (a token, a parsed link, a hint of at most 256 bytes, at most 16 links, no pair twice: `link-shape`, `links-too-many`). `intent.set` alone checks the four relation codes (`link-relation`), that the target is an `intent` and not the offering itself (`link-target`), that a link to another person carries the hint (`link-hint-required`), and that a link to the owner's own offering names one of the owner's offerings (`link-unknown`). When the saved version is `active`, the own target must be an `active` offering; a draft may link to a draft. `intent.withdraw` runs none of these. A later relation code then never makes an older verifier refuse a record.
- **SH-9: a link to another person's offering in the Hub comes with D5 (D3b plan Q2).** The node and the API take both kinds of link in D3b. The Hub's "Related listings" offers the person's own listings only; D5's offering page adds "Link from my listing", which reads the link and the hint from a verified offering. D3b builds the Hub's resolver and its tests.
- **SH-1: a storefront image has the owner entry `storefront`.** The image row's owner field is renamed `owner_id` and holds an `intent_id` or `storefront`. `shop.image` serves a hash that the current storefront's row names.
- **SH-17: `shop.resolve`.** Input `{ link }`, answer `{ envelope }`, the current version only. `directory.shop-call` accepts it with a cap of 262,144 bytes. A text that is not a link answers `link-shape`; every case that is not an active offering or the current storefront of this node's owner answers `record-not-found`, including a node with no recorded owner. The method serves an active offering to any caller, whatever its `relationship.open_to` says; `open_to` is a stated rule, not a gate.
- **The shop name travels with each publish (D3b plan Q1).** `directory.publish-to-source` sends the owner's current storefront next to the offering, and the directory adds the verified name to the offering's search text. The storefront is not stored at a directory. A storefront of another person is refused (`storefront-mismatch`); a storefront this build cannot verify is ignored, so a later storefront version never blocks a publish. A changed name reaches a directory with the next publish of each offering, and each new version spends one unit of the owner's daily publish budget (20 per 24 hours by default). A same-version republish refreshes the name without spending the budget only when it brings a newer storefront (owner answer 2026-12-03: option (a')); a free refresh also restarts the retention clock, and it happens at most once for each storefront version the owner signs. A publish with no storefront keeps the stored name, and an older storefront does not replace a newer name (the row keeps `storefront_issued_at_secs`). A name moves forward only through a newer storefront.

The owner's answers to the D3b plan's questions (recorded 2026-12-03): Q1 (a) and option (a') of Q1, Q2 (a), Q3 (a), Q4 (a), Q5 (a), Q6 (a), each the plan's recommendation. The rows above that name a question hold as written.

Written during D3b1 (2026-12-03), while the code and its tests were built.

- **SH-10: the longest valid link is 247 bytes, not 256.** The grammar's own parts add up to 247 bytes: the `roym:` and `did:key:` prefixes, a 120-character key, two separators, a 32-character record type and an 80-character record id. No valid link reaches the 256-byte cap, so the vectors file holds the 247-byte longest valid link and a text over 256 bytes as `too-long`. The cap stays 256.
- **SH-8: the catalog bundle shape snapshots change.** The `catalog.export` and `catalog.import` method shape files now show the `storefronts` section the bundle gains. The only other shape file that changes is `directory_publications_with_row.json`, and only its key order, as the row below records.
- **SH-8, SH-17: `directory.publications` answers the shop name.** The stored row and the method's answer gain two optional fields, `shop_name` and `storefront_issued_at_secs`. The answer's shape file `directory_publications_with_row.json` changes only its key order, because its publication carries no storefront; a publication that carries one records the two fields.
- **SH-8: a storefront this build cannot read never blocks a publish.** `directory.publish` verifies the optional `storefront` next to the offering. A storefront that does not verify (a later record version, or a limit this build does not know) is ignored: the publish proceeds and the directory keeps the stored name and clock. `storefront-mismatch` is kept for a storefront that verifies and names another issuer, which is a caller error.

Written during D3b2 (2026-12-04), while the Hub half was built.

- **The panel draws its own visibility note and reuses the images block.** The "Your shop" panel draws `shop-visible-note`, because the shop has no status and is visible from the first save; the listing editor keeps `listing-active-visible-note`. It reuses the shared `imagesSection` and its heading, and adds its own messages for the name, about text, sections, featured list, save, list cut and the refusal codes.
- **One `intent.list` load serves the panel and the related-listings part.** The panel loads `intent.list` with `{ status: "active", limit: 500 }`, and gives the same active list to the listing editor's "Related listings" select. It re-reads the list after a listing is saved or withdrawn and after a shop save, so both stay current; a redraw of the rows alone does not read it again.
- **A shop save keeps the loaded translations and the ids the cut page cannot show.** The panel sends back the translations of an about text or a section name that it did not change, and only while the shop language is still the text's language; a kept translation in the text's own language is left out. When `intent.list` is cut at 500, it also keeps a saved section or featured id that is not in the returned page. A text or language changed in the panel drops the older translations.
- **Story 70 opens one new Alice browser context for both the node read and the search.** The plan named a new context at step 5; the read at step 4 needs an Alice page too, so the test opens one context before the read and reuses it for the Hub search.

Written when the D4 plan was written (2026-12-04, [slice-d4-implementation-plan.md](../../milestones/M08D-intents-and-shop/slice-d4-implementation-plan.md)), after plan review round 1. The owner's answers are below the rows.

- **SH-11: the query type and its bounds.** `roym_core::browse::BrowseQuery`: `kind`, `category`, `attributes` (`eq`, `in`, `range`; at most 16, `in` at most 32 values, `range` on numbers only), `price` (`currency`, `min_minor`, `max_minor`, 0 to 10^15), `area`, `text` (at most 256 bytes), `sort`, `page` (`size` 1 to 50, default 20; `cursor` at most 160 bytes) and `thumbnails`. A price sort needs `price.currency`. Every bound answers one code, `browse-query` (-32602), with `data.field`. Unknown input fields are ignored.
- **SH-11: an offering with variants matches when one variant passes every test at once.** Each attribute filter is checked against the variant's own value for that code, else the offering's, together with the variant's amount. The result names every variant that passes. A value of the wrong type never matches.
- **SH-12, SH-13: both places store browse columns and narrow each read in SQL.** Next to each offering: the category tokens, the attribute tokens (`code=value`, for every value whose text form is a token, variants included), the price currency and the lowest and highest amount. The category, the `eq` and `in` attribute filters, the price and (at the directory) the area and the text narrow the read. An attribute `range` filter, a free-text attribute value and the shop's text are tested in the guest only, so a narrower `range` or shop text does not reach past a read limit. At the shop the columns live only in `intent_browse`, with the `BrowseItem` projection, the service areas and the lowercase text, and its browse scans read that row. So a category, attribute or price filter reaches an offering past the shop's read limit. The columns always come from the verified payload, also on `catalog.import`.
- **SH-12: the shop's read limit is set by a measurement.** The worst `shop.browse` (a result read, a facet read and a currency-count read) over as many of the largest offerings as the read limit, with 50 more in another currency, must answer within 1 second on the WASM build through `directory.shop-call` (half of its 2-second call). The plan starts at 500; the first D4 PR records the time and the chosen limit.
- **SH-12: the shop's text test** is a lowercase substring test over the title, the summary and each translation's title and summary (D4 plan Q2 (a)). It does not fold scripts as the directory's search does.
- **SH-13: `relevance` sorts as `newest` at the directory too.** The data layer's text search filters but gives no rank.
- **SH-13: up to three reads per call.** The result read; a facet read when the query has an attribute filter or a sub-category (it leaves out the attribute filters and widens the sub-category to its group); a currency count read when the query has a price filter. At a directory each read stops after the page (100 rows) in which it reaches 200 distinct offerings, or at 800 index rows, whichever comes first (an offering has one row per area, up to 8). The answer's `truncated` says which read stopped (`results`, `facets`).
- **SH-13: facets ignore their own filter** (D4 plan Q5 (a)), and exist only for choice and yes-no attributes: at most 16 attributes with 32 values each. The category facet counts the children of the asked group, or the groups when no category is asked.
- **SH-13: `skipped_currency` is `{ count, at_least }`.** The count read stops at 50 distinct offerings; `at_least` is then true.
- **SH-13: the page cursor names the last result in the page.** The next page starts after it, for a size cut and a byte cut alike.
- **SH-14: a result is the signed envelope at both places**, never a projection, with `variant_ids`, `area_match` and `thumb { hash, source, data? }`. A directory sends each issuer's membership evidence once, in `issuers`, not in each result.
- **SH-14: the client trusts only the envelope.** It takes every field from the verified payload, runs the evaluator again, drops a variant id that is not in the payload, checks that the thumbnail bytes hash to the signed `thumb_hash`, and computes the membership verdict itself. Facet counts are the source's claim. `directory.browse-source` does these checks on the buyer's node; `roymctl` does them for a shop. D5 decides how the Hub does them for a shop.
- **SH-4: the thumbnail check.** `directory.publish` takes an optional `thumbnail`. A wrong one (no image, more than 32,768 bytes, a hash that differs from `images[0].thumb_hash`, bytes that fail the D2 thumbnail walk, or a thumbnail that is not a JPEG) refuses the whole publish with `thumbnail-mismatch` and writes nothing. The check runs after the withdraw return, so a withdraw never reads it.
- **SH-4: a publish with no thumbnail keeps the stored one** when the signed `thumb_hash` is the same, so a replay of the current envelope cannot remove it. It is deleted when a new version has no image or another image, at a withdraw, at an unpublish, and by the retention prune with its publication. The thumbnails are not in the directory's backup.
- **SH-17: `shop.browse`'s call cap is 819,200 bytes** (800 KiB). The cap is on the raw answer, which adds a frame around the 768 KiB page.
- **New: `directory.browse-source { source, query }`.** A local, owner-only method that calls `directory.browse` at one directory (cap 819,200 bytes; `source-unreachable`, and `source-answer-too-large` either for the byte cap with `data.bytes` and `data.cap` or for more results than `query.page.size` with `data.reason = "results"`, `data.count`, `data.limit`) and returns the answer unchanged with one check per result.
- **New: a browse query tells the asked node the buyer's text and area.** `directory.shop-call` and `directory.browse-source` send them to the shop or directory that is asked. A client asks only after a person's action, as "SH-14, early: on a tap" says for photos.
- **IM-3 note.** The matching change's hard filters let a quote-only offering pass a budget test and a remote offering pass an area test. M08F adds two optional query fields, `include_unpriced` and `include_remote`, both false by default, so the evaluator stays one function and no wire change breaks.

The owner's answers to the D4 plan's questions (recorded 2026-12-04): Q1, Q2, Q4 and Q5 (a), with the changes of plan review items P3, P10, P13 and P18; Q3 (a), with the changes of P3; Q6 (a) except the shop read limit, which a measurement sets (P1, P2); Q7 (a), with the story step in the first D4 PR; Q8 (a), two PRs. The rows above follow these answers. Open question 1 is answered: (a). After plan review round 2, the owner also accepted the cap of 800 index rows per directory read (2026-12-04).

Written while building D4a (2026-12-04), the shop side. Each row is a difference found in the code, not a change of a decision.

- **SH-12: the measured shop read limit is 100 offerings, read from `intent_browse`.** D4b lowered it to 50; see the D4b row below. The plan's rule says that if even 200 offerings do not fit, the browse columns and the projection go to their own small collection with no envelope. That happened: `intent_browse` holds one row per offering (the columns, the `BrowseItem` projection, the service areas and the lowercase text), is written with the `intents` row, and `catalog.import` rebuilds it from the verified payload. A scan no longer moves or parses the signed envelopes; only the page's rows read their envelope again. The measurement test stores 100 offerings with the largest payloads the save limits allow (32 variants, 8 images, 4 translations), 100 more with `fabric = silk` so the facet read is not all cache hits, and 50 more in USD. It calls `shop.browse` through `directory.shop-call` on the WASM build with a `fabric = cotton` filter and an INR price filter, so the call makes the result read, the facet read and the currency-count read. The answer was 723,444 bytes in 496 ms on a laptop; a limit of 200 answered the same call in 680 ms, too close to the 1-second bound for the slower CI runner. Because intent ids are content hashes, a read takes a fixed subset in hash order when more offerings match than the limit; `newest` sorts only that subset, and `truncated.results` says so. The owner confirms this value in the D4a PR.
- **Component size: `catalog` grew by 202,010 bytes, over the 40 KB limit.** D4 adds no new signed record type, so the +40 KB limit of plan section 7.4 applies. `catalog` links the shared `roym_core::browse` module (query, evaluator, facets, paging and the client check), `shop.browse` with its admission row, and the `intent_browse` row type the scans read; no second copy of a serde type was found. The other components stay within a few hundred bytes of the merge base. The sizes are in [task.md](../../milestones/M08D-intents-and-shop/task.md) section 1. The owner accepts the excess or the code shrinks before D4a merges.
- **SH-14: a check also carries what the client shows.** `ResultCheck` holds `verified`, `title`, `price`, `area_match`, `shop_address`, `matches_query`, `variant_ids` and `thumb_ok`. The plan named only the checks; carrying the verified title, price, area and shop address lets `roymctl` print the payload's values without parsing the envelope a second time. The wrapper's fields are still never trusted.
- **SH-14: a result must name the shop the client asked.** A shop can send another person's signed offering, which verifies and matches. `roymctl` compares the verified payload's `shop_address` with the `--shop` it called and prints "not from this shop" when they differ. An offering signed before its owner's profile filled the address has no `shop_address`; the client prints "shop not stated in the offering", so it is not shown as this shop's.
- **SH-12, SH-13: the shared read builder leaves the base, area and text clauses to each service.** `browse::reads` builds the category, attribute and price clauses over the browse columns. `shop.browse` adds `status = active` and `kind = offer`; a directory will add its listed window, area and `$search`. The shop tests area and text in the guest because it has no column for them. This follows the plan's own split of the clauses, and makes the one query usable at both places.

Written while building D4b (2026-12-05), the directory side.

- **Component size: `directory` grew by 324,336 bytes (`1,642,045` -> `1,966,381`), over the +40 KB limit.** D4 adds no signed record type, so +40 KB applies. `directory` links `roym_core::browse` (including both `Serialize` for `directory.browse` and `Deserialize` plus `browse::check_result` for `directory.browse-source`), `BrowseIndexRow`, and `roym_core::image::scan_thumbnail` for thumbnail checks; `catalog` grew `+6,596` bytes (`1,618,744` -> `1,625,340`) and `conversation` `+29` bytes (`1,069,149` -> `1,069,178`) from shared core edits and the batched `$in` page-read path; the other components did not change. No duplicate copy of a serde type was found. The full table and measurements are in [task.md](../../milestones/M08D-intents-and-shop/task.md) section 1. The owner approved continuing after S10 and accepted the `+324,336`-byte (`283,376` over +40 KB) excess on 2026-12-05.
- **SH-12, SH-13 performance & call limit alignment:** `shop.browse` deserializes `intent_browse` into `BrowseReadRow` (omitting `#[serde(flatten)]` columns during scan) and batches page envelope reads with one `$in` query in both `catalog` and `directory`; `SHOP_READ_LIMIT` is lowered from 100 to 50 (one read page) so `shop_browse_of_the_read_limit_of_large_offerings_answers_inside_the_call_limit` keeps the 1-second bound (half of the 2-second `DEFAULT_SOURCE_TIMEOUT_MS` call) and answers in 394 ms (723,444 bytes). On 2026-12-05 the owner accepted `SHOP_READ_LIMIT = 50` (including hash-order truncation at 50 rows and no `next_cursor` at page size 50), and ruled that if the 1-second test fails on CI, the test bound is loosened up to `DEFAULT_SOURCE_TIMEOUT_MS` rather than lowering the limit further. It did fail on 2026-12-27, on slow CI machines (1.07 to 1.41 s), so the bound of the test is now `DEFAULT_SOURCE_TIMEOUT_MS` (2 seconds).
- **SH-14, SH-17: `directory.browse-source` refuses oversized result lists before verifying.** When a directory returns more results than `query.page.size` (default `20`, max `50`), `directory.browse-source` refuses the answer with `source-answer-too-large` (`data.reason = "results"`, `data.count`, `data.limit`) before checking signatures or membership, keeping guest verification within the 5-second budget. The byte-cap check (`data.bytes`, `data.cap`, no `reason`) stays unchanged via `check_answer_cap`.
- **SH-14: `ResultCheck` gains `membership: Option<MembershipVerdict>`.** Carrying each result's verified standing on `ResultCheck` lets `directory.browse-source` and `roymctl roym browse --directory` return and print the membership verdict per result alongside the envelope check without breaking `shop.browse` clients.
- **Test layout splits to stay under 800 lines per file.** Directory query filter, facet, issuer, suspension, read-limit, and large-query contract tests live in `contract_browse_directory_queries.rs` alongside `contract_browse_directory.rs`, and the canned lying directory (`did:key:hLyingBrowse`) lives in `dual_build_parity/browse_canned.rs` instead of `trust_harness.rs`.

Written with the D5 plan (2026-12-05, [slice-d5-implementation-plan.md](../../milestones/M08D-intents-and-shop/slice-d5-implementation-plan.md)). The owner's answers are below the rows.

- **SH-14, SH-17: `directory.shop-browse` checks a shop's page on the buyer's node (D5 plan Q2 (a)).** A new local, owner-only method on `directory`, `{ shop_address, query }`, makes the same call as `directory.shop-call` with `shop.browse`, refuses an answer over 800 KiB or with more results than the page size (`shop-answer-too-large`), and runs `browse::check_result` on each result. It answers `{ answer, checks }`, the shape of `directory.browse-source` without membership. The Hub then runs no copy of the evaluator. `directory.shop-call` stays the transparent wrapper SH-17 describes.
- **SH-11: the query gains `intent_ids` (D5 plan Q3 (a)).** At most 32 offering ids (`MAX_IN_VALUES`, the same number as `MAX_COLLECTION_INTENTS`), each a valid id, no repeats; checked first, error field `intent_ids`. Every read adds the id list, so facets count only those offerings, and the evaluator answers no match for an id outside it. The shop page reads one collection or the featured list in one call. A node that ignores the field answers a wider page; the check flags each extra result as not matching.
- **SH-14: a check also carries `issuer` and `can_agree_as_listed`.** `issuer` comes from the verified envelope, so a client can show who offers a directory result and can see a shop result signed by another person. `can_agree_as_listed` is `as_listed_ready` on the verified payload, the same function a find hit uses.
- **SH-15, the Hub part: one lazy chunk and a "Search in" choice (D5 plan Q4 (a), Q9 (a)).** The shop page, offering page, filter panel and results list load the first time a person opens a shop or a directory browse. The Directory tab chooses between "All my directories" (`directory.find`, no filter panel) and one directory (`directory.browse-source`, with the panel). The Hub reads display fields only from an envelope whose check says verified and matching.
- **SH-16: "Ask" names the variant in the enquiry's description (D5 plan Q5 (a)).** A plain enquiry has no variant field. The form fills the description with the offering title and the chosen variant's label; the person can change it. "Agree as listed" sends `as_listed.variant` as written. The tap panel shows the scope as two lines (the offering title and the chosen label, never joined), each in the shown language when the offering has an author translation for it or else in the original with the machine-translation note, and the radio list uses each label in the reader's language when present, else the original.
- **SH-6: a value of the wrong type shows as unknown.** The offering page shows an attribute value whose type does not match the taxonomy as its raw code and text, as an unknown attribute, the same as the evaluator treats it.

The owner's answers to the D5 plan's questions (recorded 2026-12-05): Q1 to Q9 (a), each the plan's recommendation. The rows above hold as written.

Written while building D5a (2026-12-05), the node and buyer half. Each row is a difference found in the code, not a change of a decision.

- **SH-15: the Hub loads four lazy chunks, not one.** Vite puts the shared modules in their own chunks because both the Shop tab and the Directory tab load them with `import()`: `shop` (3.75 KB gzip), `browse_client` (0.51 KB), `filter_panel` (1.49 KB) and `results_list` (1.92 KB), 7.67 KB in all. Nothing is in the main script, and the total is under the 12 KB limit. The main script grew by 3,122 bytes (`95,358` -> `98,480`, limit +5 KB) and the Hindi catalog by 835 bytes (`20,947` -> `21,782`, limit +1 KB).
- **SH-16, the demo: the receipt card does not print an amount.** Story 70 test 5 checks the ₹1,200 price on the offering page and in the tap panel after choosing size M, and the receipt card's scope (`Size M`). The agreement receipt template draws no amount row, so the thread text does not repeat the figure; adding one is not part of this slice.
- **SH-14, SH-17: the answer type keeps its name.** `directory.shop-browse` answers the existing `BrowseSourceOutput` (`{ answer, checks }`); the plan allowed a rename to `CheckedBrowse`, but the name did not read wrong enough to justify touching the method table again.

Written while building D5b (2026-12-06), the owner-side editor and close-out. Each row is a difference found in the code, not a change of a decision.

- **SH-7: the editor loads a saved offering and keeps its variant ids.** A row's "Edit" button reads `intent.get`, fills every field the form edits, and saves the same ids. A loaded variant row's code is fixed; only a newly added row derives one from its label. A variant label now carries one translation for each offering language, so the old refusal (`listing-error-variants-translations`) is gone.
- **SH-8: the shop panel shows and edits the translations it loads.** Each about text and section name has one row per loaded translation, and a save keeps the edited rows. The panel no longer drops a translation when its text changes; the person sees the row and can change or remove it. The panel has no "Add translation" button, so a new translation needs the API; the backlog records that gap.
- **SH-9: "Link from my listing" on the offering page.** The person chooses one of their draft or active offerings and a relation, sees the relation and the target title, and the node signs the new version with the target's `shop_address` as the hint. The panel refuses a seventeenth link before it saves, and says to publish again when the chosen offering appears in this node's `directory.publications`. A publication at a directory source this node does not run is not visible to that check, so the notice is a hint, not a rule.
- **"Different from the plan": the editor moved to `listings/form.ts`.** The plan kept `buildEditor` in `screens/listings.ts` and added a few lines for the "Edit" button. Filling every field would have pushed that file past its size habit, so the form lives in its own file and `screens/listings.ts` keeps the list, the row and the button. `listings/load.ts` and `listings/translation_rows.ts` are the new files the plan named.
- **Hub sizes after D5b.** The Listings tab now loads its screen with `import()`, so the listing editor left the main script: the main script went 98,480 -> 86,180 bytes (`gzip -9`, −12,300 in D5b; D5 as a whole went 95,358 -> 86,180, within the +5 KB limit for D5). The Hindi catalog went 21,782 -> 22,211 bytes (+429, under the +1 KB limit for one PR). A shop visit loads the shop chunk (4,129), the results list (3,637) and the shared link chunk (509), 8,275 bytes in all, under the 12 KB the shop pages share. The link panel loads only on its button: its chunk is 888 bytes, plus the load chunk it shares with the Listings screen (5,754).

Found at the M08D close-out (2026-12-06). Every `SH-*` row is met in the code; every named test exists. Stale row text and wrong test locations were corrected in the rows (SH-2, SH-3, SH-5, SH-7, SH-9, SH-13, SH-16, SH-17). These gaps stay, in the backlog row "Some M08D criteria have weaker tests than their rows say":

- **SH-9:** no demo story links two offerings; story 70 resolves a storefront link only.
- **SH-12, SH-13:** no test checks that `sort: relevance` orders as `newest`.
- **SH-13:** M08D builds the browse at one directory. Browse across many directories is M08F.
- **Demo:** the D5b editor parts (translation rows, storefront translation rows, "Link from my listing") appear in no story.

Found at the M08F close-out (2026-12-26). M08F renamed `directory` to `exchange`, so read every `directory.*` method in this doc as `exchange.*`. `directory.browse` is now `exchange.search`.

- **SH-13:** the row names the renamed tests. The search across many exchanges and the relevance order at the exchange are built. The merged page of a search across exchanges has no facets, no sort across sources and no next page (backlog).
- **SH-11:** the query gained `include_unpriced`, `include_remote`, `in_return` and `categories` (EM-20).

## Close-out

Before merge of D5, update the living docs (integrated spec, requirements, architecture, terminology) so they describe the result. Then set `status: done` and fill in `living-docs-touched`. Record anything you postponed in [deferred-backlog.md](../../deferred-backlog.md).
