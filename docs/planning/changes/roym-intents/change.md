---
status: done
living-docs-touched:
  - AGENTS.md
  - docs/TERMINOLOGY.md
  - docs/roym-integrated-experience-spec.md
  - docs/system-requirements-spec.md
  - docs/system-architecture.md
  - docs/developer-guide.md
  - docs/demo/demo.md
  - docs/planning/traceability-matrix.md
  - docs/planning/deferred-backlog.md
demo:
  - crates/substrate/tests/e2e/demo/50-roym-deal.spec.ts
  - crates/substrate/tests/e2e/demo/70-roym-shop.spec.ts
  - crates/substrate/tests/e2e/demo/91-roym-want-bid.spec.ts
  - crates/substrate/tests/e2e/demo/94-roym-match-notify.spec.ts
---
# Roym intents

*Reader: developers who plan and build M08D (intents and shop), and the project owner, who answers the questions under [Open questions](#open-questions).*

This change turns today's `listing` record into one **intent** record. An intent is an **offering** (what a participant gives) or a **want** (what a participant needs). An offering states its price and what it **accepts in return**. A want states what its author can **give in return**. After this change, a participant can save both kinds on their own node with no role switch, and the "Agree as listed" path reads its terms from the offering's in-return terms.

This is the **intents module** change document of the [Roym Value Exchange](../roym-value-exchange/change.md) (the overview). The overview gives the rules. This document gives the exact record, the names on the wire, the validation, the changes to "Agree as listed", and the bounds of the first `catalog` methods that other nodes can call. It is built in [M08D](../../milestones/M08D-intents-and-shop/task.md), together with the [shop](../roym-shop/change.md) change.

Terms used here:

- **Participant, resource, resource kind, offering, want, intent, enquiry, bid, quote author, counterparty, EEP:** see the overview, section "Terms". An **EEP** (earnest effort promise) is a signed promise to make an earnest effort to accept it against the issuer's own offerings. EEPs were built in M08E ([roym-obligations](../roym-obligations/change.md)). Both M08D and M08E keep `{ kind: "eep" }` as a yes-or-no flag without fields.
- **In-return terms:** what an intent takes or gives in return. An offering lists what it **accepts**. A want lists what its author can **give**. Each entry names one resource kind.
- **Price:** the value of what an offering gives, in one currency, as the **unit of account** (the currency used to state values). It is not the same as "accepts currency": an offering can state a price in rupees and accept only goods in return.
- **Agree as listed:** a counterparty's one action that agrees to an offering's own signed terms. See the [agreements](../roym-agreements/change.md) change, section "Agree as listed".
- **Complete terms:** an offering that states everything a quote needs, so it can be agreed as listed (AG-44).
- **Wire-reachable method:** a method that another node can call. Every other Roym method answers only local calls (`roym_core::admit::require_internal`).
- **Admit table:** a service's named list of wire-reachable methods, each with its rule (`WireRule::Open` or `WireRule::VerifiedOnly`). `directory` has one today.
- **Routing id:** the address that another node uses to call one service of a person's Roym app. A listing already carries the person's `conversation_address`, which is the routing id of their `conversation` service.
- **Variant:** one buyable version of an offering, such as size M. Defined in the [shop](../roym-shop/change.md) change.
- SynApp, SynOrg, substrate: see [TERMINOLOGY.md](../../../TERMINOLOGY.md).

## Problem

Roym has one published intent today: the `listing`. It says what a participant gives and how they want to be paid. Three things are missing for the Value Exchange:

1. **Payment is always in a currency.** A listing has one `PaymentTerms` block ([`listing.rs:77`](../../../../crates/roym_core/src/listing.rs#L77)): a currency, a price model, an amount, payment methods and a payee. A teacher cannot say "I also take rice or EEPs". The overview says `PaymentTerms` becomes a list of accepted resource kinds, and M08C's quote builder already lets a quote hold any mix of resources. Only the offering cannot say it.
2. **There is no want.** A participant cannot write down what they need, with what they can give for it. M08F publishes wants and matches them. It needs the record first.
3. **The names are only about offerings.** The record type is `listing`, the methods are `listing.*`, and `listing_id` appears in `transaction`, `directory`, `scheduling`, the Hub, `roymctl`, the parity harness and the backup bundle (about 170 files). The agreements change reserved `intent_id` for the bid path (`Answers::Want`, [`deal.rs:198`](../../../../crates/roym_core/src/deal.rs#L198)) and says `listing_id` and `as_listed` "are renamed in place when M08D renames listings to intents". The same names are also used by every later M8 change, so they must be settled once, now.

Two more needs come from the shop change. Other nodes must be able to read a shop's offerings, images and links from the owner's node. Today every `catalog` method answers only local calls ([`app.rs:68`](../../../../crates/roym_catalog/src/app.rs#L68)). This document sets the bounds of the first wire-reachable `catalog` methods. The shop change defines what each method does.

## What a participant can do after this change

- Save an offering that states its price and what it accepts in return: currency (with payment methods and a payee), EEPs (yes or no), and goods or services (by category).
- Save a want: what they need (categories, description, optional required attribute values), a rough area, a time window, a close time, what they can give in return, and an optional budget. In M08D a want stays on their own node. Publishing and matching come in M08F.
- Hold offerings and wants under one identity, with no role switch.
- Tap "Agree as listed" on an offering that accepts currency, as today. The quote form fills from the offering's price and in-return terms.
- Let other nodes read their shop (images, record links, browse) through a small, named set of read-only methods. Nothing else on their `catalog` is reachable from the network.

## Scope and non-goals

- In scope:
  - The names of the record, its id, its methods and its error codes, for every service, the Hub and `roymctl` ([Q1](#open-questions), [Q2](#open-questions)).
  - The intent record: its `kind`, the fields of each kind, and their validation.
  - The price and the `accepts` list of an offering. The `gives` list and the budget of a want (IM-1, IM-2).
  - Which offerings have complete terms for agree as listed, and how `terms_from_listing` changes (AG-44). Where `not_limited` lives (AG-45).
  - How a chosen variant becomes deal terms (the variant part of AG-44; the variant record itself is SH-7 in the shop change).
  - Author translations for the service lists (`includes`, `excludes`, `prerequisites`) (backlog row "Listing service lists have no author translation").
  - The admit table of `catalog` and its bounds (M08D task.md, W3).
  - The routing id that lets another node reach the owner's `catalog` ([Q6](#open-questions)).
  - The image limits that the owner set on 2026-11-30 (recorded here; the shop change owns the image criteria).
- Not in scope:
  - Publishing wants, bids, the exchange, matching, standing wants and notifications (M08F, [intent matching](../roym-intent-matching/change.md)).
  - EEPs as a resource beyond the yes-or-no flag in `accepts` and `gives` (M08E, M08H).
  - Agree as listed for offerings priced per hour, per unit, by quote, before tax, or done at the receiver's address (owner answer 2026-11-30, M08D task.md section 6, question 2; target TBD).
  - Choosing a slot before "Agree as listed" (owner answer 2026-11-30, question 1; target TBD).
  - Agree as listed with anything other than currency in return ([Q3](#open-questions)).
  - Images, attributes, variants, the storefront, record links and the browse query themselves. They are in the [shop](../roym-shop/change.md) change.
  - More than one currency in one agreement (overview non-goal).
  - Compatibility with older nodes. The product is not released. Records change in place, with no migration.

## Acceptance criteria

The names in these rows are the ones the owner chose for [Q1](#open-questions) (2026-11-30).

| ID | Criterion | Test |
| --- | --- | --- |
| **Names** | | |
| IN-1 | No Roym record type, method name, route prefix, wire field, signed tag value, error code, id prefix, collection name or backup section names the record "listing". The record type is `intent`, its id field is `intent_id` with the prefix `int_`, and its methods are `intent.*`. The act "agree as listed" keeps its name (`as_listed`, `can_agree_as_listed`). The Hub's visible words and their Fluent keys keep "listing" ([Q2](#open-questions)), and IN-1 does not cover them. A test lists every name in the covered sets (the record registry, the method tables, the route table, `method_shapes/`, the error codes) and fails on the old word. | D1a: `cargo nextest run -p syneroym-roym-core old_record_word`, `cargo nextest run -p syneroym-roym-web --test method_contract old_record_word`, the Hub test `old_record_word.test.ts`, and the two `git grep` proofs of the D1 plan, section 7.2. |
| IN-2 | The rename changes no behaviour except the names and the values derived from them: record ids, slot ids, collection names and backup sections. Each service whose stored names change bumps its `SCHEMA_VERSION` in the same PR. The parity harness, `method_contract` and the e2e and demo stories pass with only these changes, in a PR that contains nothing else. | D1a: the two commits (Rust names, then wire names) with the proofs of the D1 plan, section 7.2; 1,619 Roym and `roymctl` Rust tests, 175 substrate Roym tests, 809 Hub tests and the Playwright suite pass. |
| **The intent record** | | |
| IN-3 | An intent has `kind` `offer` or `want`. One identity can hold intents of both kinds on one node, with no role switch (VX-1). The `kind` is part of the `intent_id` digest, so an offering and a want with the same slug have two different ids, and no version can change the kind. `intent.set` refuses a field that the kind does not allow (see [The fields of each kind](#the-fields-of-each-kind)) with `field-not-for-kind` and the field name. | D1b: `kind.rs` (`an_offering_and_a_want_with_one_slug_have_two_ids`, `a_version_cannot_change_the_kind`, `each_field_a_want_cannot_hold_is_refused_by_name`); `contract_intents.rs` `one_identity_saves_an_offering_and_a_want`; parity 293. |
| IN-4 | An offering states an optional `price` and an optional `accepts` list. `accepts` holds 1 to 3 entries, at most one of each kind (`currency`, `eep`, `goods-or-service`). The `currency` entry names the price's currency and carries the payment methods and the payee. A `goods-or-service` entry names 1 to 8 category codes. An offering with a `currency` entry needs a `price`. Each refusal has the code in [Refusal codes](#refusal-codes). | D1b: `price.rs` rows; `contract_intents.rs` `intent_set_answers_each_refusal_code`; parity 295. |
| IN-5 | A want carries 1 to 8 categories, a description, optional required attribute values, one approximate area, a time window, a close time, a `gives` list and an optional budget. The area, the time window and the close time follow the limits of [Q8](#open-questions); the close time is measured from the envelope's `issued_at_secs`. A want has no address field, no price, no variants and no as-listed fields (IM-2 and VX-4 for the record). Each refusal has the code in [Refusal codes](#refusal-codes). | D1b: `want.rs` rows; `contract_intents.rs` (`intent_set_answers_each_refusal_code`, `a_want_with_as_listed_input_is_refused_before_defaults`); `roym_want_e2e.rs`. D3a: `intent/tests/attributes.rs` (`a_want_may_not_repeat_a_code`, `check_types_reads_variants_and_wants`); `contract_variants.rs` (`a_want_with_a_wrong_required_value_type_is_refused_on_save`). |
| IN-6 | **M08F F2 (2026-12-19) updated this row in place:** refusals 1 to 3 are removed. An exchange takes a want through `exchange.publish`, `exchange.publish-to-source` and a record forward; `exchange.import` takes a want and `exchange.search` answers `kind: want` until the want's close time or withdrawal. The rest holds: no wire-reachable `catalog` method returns a want, `shop.browse` with `kind: want` answers an empty page, `intent.list` lists offerings unless the caller asks for wants, and saving a want does not count against the publication limit. The earlier M08D wording kept here: a want stayed on its owner's node; `directory.publish` refused a want with `want-not-published`; `directory.publish-to-source` refused it before calling out; a record forward refused a want (`want-not-published`) on sender and receiver. | D1b: `record_forward/tests.rs`; `contract_intents.rs` (`intent_list_lists_offerings_unless_asked`, `a_want_does_not_count_against_the_publication_limit`); `roym_want_e2e.rs`; parity 297; Hub `record_forward.test.ts`. M08F F2: `contract_intents.rs` (`exchange_import_takes_a_bundle_with_a_want_and_it_is_searchable`), `contract_browse_exchange_queries.rs` (`exchange_browse_with_kind_want_answers_a_saved_want`), parity `exchange_publish.rs` (`a_want_is_found_by_kind_and_leaves_at_its_close_time_parity`), `roym_want_e2e.rs`, `roym_want_bid_e2e.rs`. |
| **Agree as listed** | | |
| IN-7 | An offering has complete terms only when it has a fixed price, tax included, a `currency` entry in `accepts` with a payee, and `deal_terms`, and its other fields pass today's rules. With no `currency` entry, `terms_from_offering` refuses with `no-currency-accepted`, and the directory hit carries `can_agree_as_listed: false`. Other entries in `accepts` never change the built terms ([Q3](#open-questions)). | D1b: `as_listed/tests.rs` (`each_refusal_has_its_code`, `an_offering_with_empty_payee_refuses_no_currency_accepted`); `as_listed_tap.test.ts`; `quote_defaults.test.ts`. An offering with no `currency` entry is tested only in the Hub (`as_listed_tap.test.ts`); no test shows that other `accepts` entries leave the built terms unchanged, or that such a directory hit carries `can_agree_as_listed: false` (found at the M08D close-out; backlog row). |
| IN-8 | `terms_from_offering` builds the same terms as today's `terms_from_listing` for an offering whose `price` and `currency` entry hold today's `PaymentTerms` values. The counterparty commitment takes `payee` and `methods` from the `currency` entry. Both nodes build and compare as today (AG-44). | D1b: `golden.rs` `the_built_terms_equal_the_recorded_terms`; parity 253, 254, 296; story 50. |
| IN-9 | `acceptance`, `not_limited`, `instant_cap` and `deal_terms` stay on the offering and keep today's rules (AG-45). `intent.set` refuses them on a want. `not_limited` is set for the whole offering ([Q4](#open-questions)). | D1b: `kind.rs` `as_listed_fields_on_a_want_are_refused`; `contract_intents.rs` `a_want_with_as_listed_input_is_refused_before_defaults`. |
| IN-10 | An enquiry with `as_listed` that names a want is refused (`not-an-offering`), and `quote.from-offering` refuses a want. | D1b: `as_listed/tests.rs` `a_want_is_not_an_offering`; `as_listed_enquiry.rs` `an_as_listed_enquiry_for_a_want_is_refused`; `as_listed_owner.rs` `quote_from_offering_refuses_a_want`. |
| IN-11 | For an offering with variants, `as_listed.variant` must name one variant of the stored version (`variant-required`, `variant-unknown`). For an offering without variants it must be absent (`variant-not-offered`). The built terms take the variant's amount as both declared values, and the scope's text is the offering title joined with the variant's signed `label`, in each language of the offering. Both nodes build and compare as before (the variant part of AG-44). | D3a: `as_listed/tests/variant.rs` `each_variant_refusal_has_its_reason`, `the_built_terms_take_the_variant_amount`, `the_scope_joins_the_title_and_the_label_in_each_language`, `an_offering_without_variants_builds_the_same_terms`, `an_instant_offering_with_variants_is_allowed`, `the_largest_variant_terms_pass_the_size_check`; `transaction/tests/as_listed.rs` `a_malformed_variant_id_is_refused`; `transaction` `as_listed_variant.rs`; parity 307 and 308; `roym_as_listed_e2e.rs`. D5, the Hub part: `as_listed_tap.test.ts` (a chosen kind is sent in `as_listed.variant`; the two label-language cases); story 70 test 5. |
| **Clients** | | |
| IN-12 | The Hub's quote form fills the currency and the amount from the offering's `price`, and the payee and the payment methods from its `currency` entry, in the order of AG-48. The listing editor shows and edits `accepts`. | D1b: `accepts_section.test.ts`; `screens/listings.test.ts`; `quote_defaults.test.ts`; `as_listed_tap.test.ts`; story 50. The form fills no payment methods, because it has no such field (see Deviations, IN-12). |
| IN-13 | A service list item (`includes`, `excludes`, `prerequisites`) has an author translation in each of the offering's translation languages. `intent.set` refuses a translation whose lists do not have the same number of items as the original (`service-list-translation`). | D1b: `translation.rs` rows; `contract_intents.rs` `translated_service_lists_round_trip`. |
| IN-18 | `intent.set` refuses an intent whose signed payload would pass the 64 KiB envelope limit with `intent-too-large`, before it signs, and the error names the size and the limit. A test saves an offering with full service lists in five languages and checks the code. | D1b: `size.rs` `the_measure_is_the_signers_measure`; `contract_intents.rs` `full_service_lists_in_five_languages_are_too_large`. |
| **Wire reach of `catalog`** | | |
| IN-14 | `catalog` has an admit table. Only the methods in it answer a call from another node. Every other `catalog` method answers `-32013` off the node. A test probes every `catalog` method off the node and checks the answer against the table. | D2: `method_contract` `contract::every_method_answers_off_the_node_as_its_wire_rule_says` (both admit tables, each with a verified and an anonymous caller); `roym_shop_e2e.rs` `a_stranger_reaches_only_the_shop_reads` (the three shop reads and 12 of the 19 local-only `catalog` methods over real QUIC; the `method_contract` probe covers every method). D3b adds the `shop.resolve` row to the table; the probe reads the table itself, and the two-node test names the new row. |
| IN-15 | A method in the admit table only reads. It answers only from the current version of an active offering, or the current storefront, of this node's owner. It never returns a want, a draft, a withdrawn or older version, the history, the limits, the settings or the signing state. An image read answers only for a hash that such a record names, checked by one row read (no scan). It answers one part of at most 512 KiB per call and never reads past the image's stored size. Each method has the size caps in [The admit table of `catalog`](#the-admit-table-of-catalog), and `shop.browse` ends a page before the next result would pass the cap. Each ignores unknown input fields (OF-18). | D2, for `shop.image`: `contract_images.rs` `an_active_offering_image_is_served`, `a_draft_image_is_not_served`, `a_withdrawn_offering_image_is_not_served`, `a_removed_image_is_not_served_while_another_offering_keeps_it`, the two restore rows, `shop_image_ignores_unknown_input_fields`, `shop_image_never_reads_past_the_stored_size`, `shop_image_on_a_node_with_no_images_answers_not_found`; `catalog`'s `shop_ops/tests.rs` (the pure `owner_serves`, and a row written before images; the storefront owner's serving check). D3b, for `shop.resolve`: `contract_storefront.rs` `shop_resolve_serves_an_active_offering`, `shop_resolve_serves_the_storefront`, `shop_resolve_serves_only_the_current_version`, `shop_resolve_ignores_unknown_input_fields`, `shop_resolve_answers_not_found_for_each_hidden_case`; parity 313, 314 and 315. D4a, for `shop.browse`: `contract_browse.rs` `shop_browse_lists_only_current_active_offerings`, `shop_browse_with_kind_want_answers_an_empty_page`, `shop_browse_on_a_node_with_no_offerings_answers_an_empty_page`, `shop_browse_with_an_unreadable_thumbnail_answers_without_data`, `a_row_withdrawn_between_the_scan_and_the_read_is_not_returned` (in `catalog`'s `browse_ops/tests.rs`); parity 321. Two tests are weaker than their names: `shop_browse_with_kind_want_answers_an_empty_page` and parity 321 save no want first, and `shop_image_never_reads_past_the_stored_size` reads only the first part (found at the M08D close-out; backlog row). D5, for the local check: `contract_shop_browse.rs` `an_unreachable_shop_answers_shop_unreachable`, `more_results_than_asked_are_refused`; parity 331 and 332. |
| IN-16 | Every offering carries `shop_address`, the routing id of the owner's `catalog`, under the owner's signature. The `profile` record carries it next to `conversation_address`, and `intent.set` copies it from the input or the profile, as it does `conversation_address` today ([Q6](#open-questions)). From D2, `intent.set` refuses an offering with none (`shop-address-required`). The storefront half is the shop change's SH-8. | D1b: the optional field and its 256-byte limit, `intent/tests.rs` `a_long_shop_address_is_refused`. D2: `contract_images.rs` `an_offering_with_no_shop_address_is_refused`, `the_profile_shop_address_is_copied`; parity `shop.rs` 304 and 305; `person.rs` `a_shop_address_is_bounded`; `roymctl` `address_lines_name_both_ids_by_their_fixed_prefix`; story 70. |
| **Storage** | | |
| IN-17 | The stored shapes change in place. Each slice that changes a stored shape bumps the `SCHEMA_VERSION` of that service: `catalog` (5 today), `directory` (6), `transaction` (9), `scheduling` (1), `profile` (2) and `conversation` (5) are each touched by D1a, D1b or D2. A backup bundle of an older version is refused. No migration code is written. | D1a and D1b: the bumps of section 3.3 of the D1 plan; the older-bundle refusals run with the new numbers. D3a: `catalog` 9 and `transaction` 12; the parity version map in `dual_build_parity/fixtures.rs` reads both constants, and the older-bundle refusals run against the new numbers. D3b: `catalog` 10 (the storefront, its history collection, the bundle section and the offering links) and `directory` 9 (the stored shop name); scenario 117 and `expected_schema_version` read the exchange's `SCHEMA_VERSION` (`DIRECTORY_SCHEMA_VERSION` before M08F), the parity map reads both constants, and the older-bundle refusals run with the new numbers. D4a: `catalog` 11 (the `intent_browse` rows); `contract_browse.rs` `export_and_import_rebuild_the_browse_columns` and `an_intents_row_without_a_browse_row_is_not_listed`, and the parity version map reads the constant. D4b: `directory` 10 (the browse columns and `BrowseItem` on `search_index`, plus the `thumbnails` collection); `contract_browse_exchange.rs` `reindex_fills_the_new_columns` and `a_stored_thumbnail_is_deleted_by_unpublish_prune_and_import`, plus the parity version map and scenario 8 reading the exchange's `SCHEMA_VERSION`. M08F: `exchange` 13 (it starts from `directory`'s number), `membership` 2 and `inbox` 1. |

### Criteria of other change docs that this change builds

Each criterion stays in the document that defines it. Its test column there says "Through IN-n" for the part built here.

| Criterion | Owner doc | Part built through this doc | Part built elsewhere |
| --- | --- | --- | --- |
| VX-1 | overview | IN-3 | — |
| VX-4 | overview | the record: IN-5 (no address, approximate area) | the public want: M08F |
| IM-1 | intent matching | IN-4 (`accepts`), IN-5 (`gives`, budget) | — |
| IM-2 | intent matching | IN-5 (the record and its validation) | publishing and matching: M08F |
| AG-44 | agreements | IN-7, IN-8 (D1), IN-11 (D3a) | the actions on the offering page: SH-16 (D5) |
| AG-45 | agreements | IN-9 | — |
| AG-48 | agreements | IN-12 | — |
| SH-3, SH-12, SH-14 (the wire path) | shop | the admit table and its bounds: IN-14, IN-15, IN-16 | what each method returns, and the caller's outbound call: the shop change |
| SH-8 (the storefront's `shop_address`) | shop | where the value comes from: IN-16 | the storefront record: the shop change |
| SH-7 | shop | how a variant becomes deal terms: IN-11 | the variant record: the shop change |

The shop change owns every `SH-*` criterion. This document owns the gate that the shop's wire methods pass through, and the intent record that the shop's fields are added to. When a slice changes both, the slice plan names both documents.

## Design

### Facts checked in the code

Checked on `main` at `b953571e` (2026-11-30).

- `ListingPayload` is at [`listing.rs:187`](../../../../crates/roym_core/src/listing.rs#L187). It has `payment: Option<PaymentTerms>` ([`:77`](../../../../crates/roym_core/src/listing.rs#L77)), `product`, `service`, `location`, `relationship`, `service_record`, `extension`, `booking`, and the four as-listed fields `acceptance`, `not_limited`, `instant_cap` and `deal_terms` ([`:230`](../../../../crates/roym_core/src/listing.rs#L230) to [`:243`](../../../../crates/roym_core/src/listing.rs#L243)). It has no kind field.
- The record type is registered as `("listing", 1)` ([`record.rs:20`](../../../../crates/roym_core/src/record.rs#L20)), with `RECORD_LISTING` at [`:38`](../../../../crates/roym_core/src/record.rs#L38). The id is `derive_listing_id(issuer, slug)` ([`listing.rs:501`](../../../../crates/roym_core/src/listing.rs#L501)) with the prefix `lst_` ([`:49`](../../../../crates/roym_core/src/listing.rs#L49)). Slot ids are derived from the listing id ([`derive_slot_id`, `:508`](../../../../crates/roym_core/src/listing.rs#L508)), and the scheduling extension's `details` carry `listing_id` ([`extension/check.rs:274`](../../../../crates/roym_core/src/extension/check.rs#L274)).
- `ListingTranslation` ([`:179`](../../../../crates/roym_core/src/listing.rs#L179)) translates the title and the summary only. `ServiceDetail` ([`:114`](../../../../crates/roym_core/src/listing.rs#L114)) holds the three lists as plain strings.
- The refusals of agree as listed are in `ready` ([`listing/as_listed.rs:124`](../../../../crates/roym_core/src/listing/as_listed.rs#L124)): not active, no fixed price, tax not included, at the receiver's address, no `deal_terms`, unknown extension. The instant rule is in `validate_as_listed` ([`:161`](../../../../crates/roym_core/src/listing/as_listed.rs#L161)). `terms_from_listing` is at [`as_listed.rs:105`](../../../../crates/roym_core/src/as_listed.rs#L105); its counterparty commitment takes `payee`, `methods` and `fees_minor` from `PaymentTerms` ([`:210`](../../../../crates/roym_core/src/as_listed.rs#L210)).
- `AsListed` ([`as_listed.rs:37`](../../../../crates/roym_core/src/as_listed.rs#L37)) has `record_id`, `slot` (a `SlotChoice` with `slot_id` and `window`), a reserved `variant` ([`:45`](../../../../crates/roym_core/src/as_listed.rs#L45)) that `validate` refuses ([`:66`](../../../../crates/roym_core/src/as_listed.rs#L66)), and `valid_until_secs`.
- `Answers::Want` already exists in code as `{ intent_id, version: u32 }` ([`deal.rs:198`](../../../../crates/roym_core/src/deal.rs#L198)). An intent has no version counter. Its versions are envelopes, each with its own `record_id`, linked by `supersedes` ([Q7](#open-questions)).
- The `catalog` methods are listed in [`roym_catalog/src/api.rs:27`](../../../../crates/roym_catalog/src/api.rs#L27) to `:39`. (M08D task.md section 2 points at `roym_core/src/method/catalog.rs`, which holds only the shared input and output types.) `catalog` is deployed `visibility = "public"` ([`roym.toml:64`](../../../../crates/roym_core/app/roym.toml#L64)), but every call passes `admit::require_internal` first ([`app.rs:68`](../../../../crates/roym_catalog/src/app.rs#L68)). `SCHEMA_VERSION` is 5 ([`app.rs:25`](../../../../crates/roym_catalog/src/app.rs#L25)).
- `directory` admits off-node calls through `admit::admit` with its table `WIRE_REACHABLE` ([`roym_directory/src/api.rs:35`](../../../../crates/roym_directory/src/api.rs#L35), used at [`app.rs:218`](../../../../crates/roym_directory/src/app.rs#L218)). `admit` and `WireRule` are in [`roym_core/src/admit.rs:35`](../../../../crates/roym_core/src/admit.rs#L35) and [`:66`](../../../../crates/roym_core/src/admit.rs#L66).
- `directory.publish` verifies the envelope and refuses only a draft ([`publication_ops.rs:252`](../../../../crates/roym_directory/src/app/publication_ops.rs#L252)). It would accept a want today, if a want could be signed.
- The federated query library computes `can_agree_as_listed` with `as_listed_ready` ([`roym_federated_query/src/verify.rs:131`](../../../../crates/roym_federated_query/src/verify.rs#L131)). A search reply is capped at 2 MiB ([`gather.rs:23`](../../../../crates/roym_federated_query/src/gather.rs#L23)). An RPC frame is capped at 16 MiB ([`rpc/src/framing.rs:20`](../../../../crates/rpc/src/framing.rs#L20)).
- The blob store host API is `AppBlobStore` ([`app_host/src/lib.rs:272`](../../../../crates/app_host/src/lib.rs#L272)): `put_blob` returns a hash, `get_blob` reads by hash. `catalog` already imports `syneroym:blob-store` ([`roym_catalog/Cargo.toml`](../../../../crates/roym_catalog/Cargo.toml)). The hash is SHA-256 of the plaintext ([`data_blob/src/object_store_impl.rs:16`](../../../../crates/data_blob/src/object_store_impl.rs#L16)). A blob is stored under the service id ([`:66`](../../../../crates/data_blob/src/object_store_impl.rs#L66)), so only `catalog` reads the images that `catalog` wrote. `get-blob` reads the whole blob into memory; `open-download` reads it in parts ([`blob-store.wit:28`](../../../../crates/wit_interfaces/wit/blob-store/blob-store.wit#L28), [`:33`](../../../../crates/wit_interfaces/wit/blob-store/blob-store.wit#L33)).
- A signed payload is capped at 64 KiB (`MAX_PAYLOAD_BYTES`, [`signed_record/src/envelope.rs:7`](../../../../crates/signed_record/src/envelope.rs#L7)). Today a payload over the cap fails only at sign time.
- `verify_envelope` derives the id again from the payload and the issuer, and refuses a mismatch ([`listing.rs:639`](../../../../crates/roym_core/src/listing.rs#L639)). So whatever goes into the id digest is bound to every version.
- Other names that hold the word "listing" outside the record: the Hub's route row `("listing.", CATALOG, MethodAuth::Owner)` ([`router.rs:32`](../../../../crates/roym_core/src/router.rs#L32)); the signed moderation scope `ModerationScope::Listing { listing_id }` ([`membership.rs:73`](../../../../crates/roym_core/src/membership.rs#L73)); the stored report subject `ReportSubject::Listing` ([`roym_profile/src/app/moderation.rs:71`](../../../../crates/roym_profile/src/app/moderation.rs#L71)); the field `listing_id` of the details schema in [`extensions/scheduling.json:12`](../../../../crates/roym_core/extensions/scheduling.json#L12), which the Hub imports too; and `RECORD_FORWARD_TYPES` ([`record_forward.rs:19`](../../../../crates/roym_core/src/record_forward.rs#L19)), whose values are stored inside `conversation` messages.
- `listing.set` counts every save against the owner's publication limit (`count_publication`, [`listing_ops.rs:391`](../../../../crates/roym_catalog/src/app/listing_ops.rs#L391)).
- The attribute definitions in the taxonomy hold codes only ([`taxonomy.rs:40`](../../../../crates/roym_core/src/taxonomy.rs#L40)). Their labels are in the Hub's Fluent files, for English and Hindi. `roym_core` cannot turn an attribute value into a label.
- `catalog` collections have no text fields ([`app.rs:48`](../../../../crates/roym_catalog/src/app.rs#L48)), and a filtered query scans the collection (backlog row "Roym's `conversation` / `catalog` read verbs scan the whole collection").
- The substrate has no per-caller rate limit for a service call. Only the mailbox has one.
- The Hub calls its own node through `web`, on a guest HTTP route. That route caps a request body and a response body at 1 MiB each ([`router/src/route_handler/http.rs:119`](../../../../crates/router/src/route_handler/http.rs#L119), [`:125`](../../../../crates/router/src/route_handler/http.rs#L125)). So every answer that reaches the Hub, including one that `directory.shop-call` passes on, must stay under 1 MiB, and a 2 MB image cannot travel in one call in either direction. The blob store's `blob-writer` cannot live across two calls, but `open-download` takes an offset ([`blob-store.wit:33`](../../../../crates/wit_interfaces/wit/blob-store/blob-store.wit#L33)).
- The Hub's quote form reads `listing.payment` ([`quote_form/defaults.ts:74`](../../../../crates/roym_web/ui/src/quote_form/defaults.ts#L74)). The listing editor is `crates/roym_web/ui/src/listings/editor.ts`.
- The profile's `conversation_address` is "the routing service id `open-direct` takes" ([`person.rs:37`](../../../../crates/roym_core/src/person.rs#L37)). The service does not compute it. The person types it in the Hub's profile screen ([`profile.ts:70`](../../../../crates/roym_web/ui/src/screens/profile.ts#L70)), and `listing.set` copies it from the input or the profile ([`listing_ops.rs:433`](../../../../crates/roym_catalog/src/app/listing_ops.rs#L433)). No host interface tells a service its own routing id: `signing` answers a derived signing DID, `invocation` answers only the caller, and `app-config` has no such key. So `catalog` cannot fill `shop_address` by itself ([Q6](#open-questions), [How another node finds the shop](#how-another-node-finds-the-shop)).

### Names

As decided for [Q1](#open-questions) and [Q2](#open-questions). Developer names follow the overview's terms. The Hub keeps the words people already see.

| Today | After | Where |
| --- | --- | --- |
| record type `listing` | `intent` | `record.rs`, record forward (`FW-*`), backup bundle |
| `listing_id`, prefix `lst_` | `intent_id`, prefix `int_` | every record, method, row and test that names it; `DealTerms.listing_id` (a hidden field); the enquiry; `SearchHit`; the scheduling `details` |
| `listing.ping`, `.set`, `.withdraw`, `.get`, `.list`, `.history`, `.verify`, `.limits`, `.set-limits` | `intent.ping`, `.set`, `.withdraw`, `.get`, `.list`, `.history`, `.verify`, `.limits`, `.set-limits` | `catalog` |
| route row `("listing.", CATALOG, MethodAuth::Owner)` | `("intent.", CATALOG, MethodAuth::Owner)` | `roym_core/src/router.rs`. No `shop.` row: the Hub reads its own offerings and their images (drafts too) with `intent.*` methods. `shop.image` answers only for active offerings, so it could not show a draft's image in the editor. |
| collections `listings`, `listing_history`; backup section `SECTION_LISTINGS = "listings"` | `intents`, `intent_history`; `"intents"` | `catalog`, `roym_core/src/backup.rs` |
| `ModerationScope::Listing { listing_id }`, `ListingRef` (signed tag `listing`) | `ModerationScope::Intent { intent_id }`, `IntentRef` (tag `intent`) | `roym_core/src/membership.rs`, inside the signed `moderation-decision` record |
| `ReportSubject::Listing` (stored as `"listing"`) | `ReportSubject::Intent` (`"intent"`) | `profile` report rows |
| details field `listing_id` of `scheduling/slot@1` | `intent_id`; the schema id stays `@1` and the manifest `version` stays, because the product is not released and nothing older reads it | `roym_core/extensions/scheduling.json` (also read by the Hub) |
| record forward type `listing` | `intent` | `RECORD_FORWARD_TYPES` (Rust and the Hub); stored forwards in `conversation` messages |
| — | `intent.image-part`, `intent.image-put`, `intent.image-get` | `catalog`, local and owner-only: the Hub uploads an image in parts and reads its own images (D2, the shop change, "Images"). |
| — | `shop.image`, `shop.resolve`, `shop.browse` | the wire-reachable reads of `catalog` (D2, D3b, D4). The prefix marks every method that another node can call. |
| — | `directory.shop-browse` | `directory`, local and owner-only: calls one shop's `shop.browse` and checks each result on the buyer's node (D5). It is not in the admit table. |
| `quote.from-listing` | `quote.from-offering` | `transaction` |
| `terms_from_listing`, `as_listed_ready` | `terms_from_offering`, `as_listed_ready` | `roym_core` |
| `ListingPayload`, `ListingStatus`, `ListingError`, `ListingVerdict`, `ListingTranslation`, `ListingDealTerms` | `IntentPayload`, `IntentStatus`, `IntentError`, `IntentVerdict`, `IntentTranslation`, `OfferingDealTerms` | `roym_core` Rust types |
| `PaymentTerms` | `Price` and `Accepts` (below) | `roym_core` |
| error `listing-not-active` | `offering-not-active` | `NotComplete` codes |
| `as_listed`, `can_agree_as_listed`, `AsListed` | unchanged | "Agree as listed" is the name of the act a person does, and the Hub button says it |
| Hub words "listing", "listing owner", and their Fluent keys (`listing-*`) | unchanged ([Q2](#open-questions)); a want is "want" | Hub, user docs, `TERMINOLOGY.md` |

`directory` keeps its own method names. It becomes `exchange` and `membership` in M08F, which renames it then.

### The intent record

Record type `intent`, version 1. One current version per `intent_id`, as today: an edit is a new envelope with `supersedes`. The product is not released, so the version number stays 1 and nothing is migrated.

```text
IntentPayload {
  intent_id:            "int_…"   // content_digest("int_", {issuer, kind, slug}); kind is new
  kind:                 offer | want
  slug, title, summary, lang, translations, categories, status   // as today
  conversation_address: string    // as today
  shop_address:         string?   // new, IN-16; offerings only (Q6); optional in D1b, required by intent.set from D2

  // offerings only
  price:        Price?
  accepts:      [AcceptEntry]     // 0 or 1..3
  extension, booking, product, service, location, relationship, service_record   // as today
  acceptance, not_limited, instant_cap, deal_terms                               // as today

  // wants only
  want:         WantTerms?
}
```

The shop change adds `images`, `attributes`, `variants` and `links` to offerings in D2, D3a and D3b. Each slice adds its field to this table in its plan.

The id digest includes `kind` (IN-3). Without it, a want and an offering with the same title get the same slug, so the same id, and saving the want would supersede the offering. `verify_envelope` already derives the id again and refuses a mismatch, so no version can change the kind, and no separate refusal code is needed.

`intent.set` measures the signed payload before it signs and refuses one over 64 KiB with `intent-too-large` (IN-18). It names the size and the limit, so the person knows to shorten the translations or the lists. The check measures the real payload, so it needs no table of worst cases, and the item limits stay as they are. Most offerings are far below the limit. The full service lists in five languages can pass it.

#### The fields of each kind

| Field | `offer` | `want` |
| --- | --- | --- |
| `slug`, `title`, `summary`, `lang`, `translations`, `categories`, `status`, `conversation_address` | yes | yes (`categories` required, 1 to 8) |
| `shop_address` | yes | no |
| `price`, `accepts`, `extension`, `booking`, `product`, `service`, `location`, `relationship`, `service_record` | yes | no |
| `acceptance`, `not_limited`, `instant_cap`, `deal_terms` | yes | no |
| `images`, `attributes`, `variants`, `links` (shop change) | yes | `attributes` only, as required values (IM-2) |
| `want` | no | yes, required |

A field that the kind does not allow is refused with `field-not-for-kind` and the field name in `error.data.field` (IN-3). This is one check over the table, so a field added later must name its kinds.

The check runs in two places. `SetIntentInput` takes `acceptance`, `not_limited` and `instant_cap` as `Option`, and `intent.set` refuses any `Some` on a want. On a verified payload, these three fields have serde defaults and are left out when they hold the default, so a default value and an absent field have the same bytes. There, a want with a non-default value is refused, and a default value counts as absent. The IN-9 test covers both cases.

#### Price and in-return terms

`PaymentTerms` mixes two things: the price (the value of what is given, in the unit of account) and how the owner is paid in currency. The overview names both: "its price in the unit of account, and what it accepts in return". So the record splits them.

```text
Price {
  currency:     ISO 4217, a code money::currency_minor_exponent knows
  model:        fixed | per-hour | per-unit | quote-only     // as today
  amount_minor: i64?        // absent only for quote-only, as today
  tax_included: bool        // as today
  fees_minor:   i64?        // as today
}

AcceptEntry =
  | { kind: "currency", methods: [code], payee: string }       // methods 0..16, payee 0..256 bytes, as today
  | { kind: "eep" }                                            // yes or no; the rest is M08E
  | { kind: "goods-or-service", categories: [code] }           // 1..8 category codes
```

Rules (IN-4):

- `accepts` is absent, or holds 1 to 3 entries with at most one entry of each kind (`accepts-duplicate-kind`).
- A `currency` entry needs a `price` (`price-required`), and its currency is the price's currency. The entry does not repeat the currency, so the two cannot differ. One currency per agreement is an overview rule, and an offering that accepts two currencies would need two prices.
- `payee` and `methods` move from `PaymentTerms` to the `currency` entry with today's limits ([`listing.rs:39`](../../../../crates/roym_core/src/listing.rs#L39) to `:41`). The rule on `payee` stays: it is a free string, and it becomes binding only inside an `agreement-receipt`. An empty payee is valid in the record, as today: the offering can still say which methods it takes, and it is answered by "Ask". It only blocks agree as listed (`no-currency-accepted`, IN-7).
- `fees_minor` stays on the price, because it is part of what the counterparty pays, whatever kind they pay with.
- An offering with a price and no `accepts` is allowed. It says "ask me". It cannot be agreed as listed (IN-7).
- An offering that names an extension still needs a price, as today (`payment-required` becomes `price-required`).
- The `eep` entry has no fields in M08D. Which issuers and how much are agreed in the quote (overview, "Resources and intents"). M08E kept it data-free (owner decision, M08E task.md section 6, question 2); any issuer or limit fields belong to M08H.
- A `goods-or-service` entry names category codes from the taxonomy, checked by shape only, as `categories` are today. IM-4 (a child category counts as its parent) is applied by matching in M08F, not here.

Rejected: keeping `PaymentTerms` and adding a second list for non-currency kinds (two places say what the owner accepts, and a client must read both); one price per accepted kind ("₹500 or 2 kg of rice") (it makes every offering a price table, and a declared value in a quote already says what each side gives).

#### The want

```text
WantTerms {
  description:  LocalText           // what is needed; required; 4096 bytes
  required_attributes: [AttributeValue]   // 0..16; shape from the shop change (SH-6)
  area:         Area                // one; approximate (Q8)
  window:       TimeWindow          // when it is needed (Q8)
  closes_at_secs: u64               // after this, no bid is taken (Q8)
  gives:        [GiveEntry]         // 1..3, at most one per kind
  budget:       { currency, max_minor }?   // optional
}

GiveEntry =
  | { kind: "currency", methods: [code] }        // no payee: the wanter pays
  | { kind: "eep" }
  | { kind: "goods-or-service", categories: [code] }
```

Rules (IN-5):

- `gives` has the shape of `accepts`, without `payee`, so M08F's in-return check compares the two lists entry by entry (IM-3, IM-4).
- `budget` names one currency. M08F compares it only with an offering's price in the same currency (IM-3).
- A want never holds an address. It holds one `Area`, which must be approximate by the rule of [Q8](#open-questions). The exact address is shared only inside a conversation, as today (VX-4).
- `description` is a `LocalText`, as in the agreements change, so a want's text has a language tag and author translations in one value. The title and summary of the common fields still use `lang` and `translations`, as offerings do.
- A want's `status` is `draft`, `active` or `withdrawn`, as for an offering. In M08D only the owner's own node reads it.
- `required_attributes` is checked by shape in D1 and by type in D3a, when attribute values exist (SH-6).
- `closes_at_secs` is measured from the envelope's `issued_at_secs`, the one clock that both the owner's node and a later reader see.
- A `Named` area holds a free `label` ([`area.rs:29`](../../../../crates/roym_core/src/area.rs#L29)). The record cannot tell whether a person typed a town or a street address, as it cannot for `description`. The rule of [Q8](#open-questions) bounds what a client sends as coordinates. It does not check free text. The want editor (M08F) warns the person not to type an address, and a backlog row records the limit.
- Saving a want does not count against the publication limit. Nothing leaves the node in M08D, and `listing.set` counts every save today ([`listing_ops.rs:391`](../../../../crates/roym_catalog/src/app/listing_ops.rs#L391)), so without this rule 20 wants would block a new offering for a day.

**A want stays on the owner's node in M08D** (IN-6). These places refuse it or leave it out:

1. `directory.publish` refuses an envelope of kind `want` with `want-not-published`, before it stores anything. Without this, a directory would accept a want today, because it checks only that the record verifies and is not a draft.
2. `directory.publish-to-source` refuses it before it calls out, so the person gets a clear error with no network call.
3. A record forward refuses it: `RecordForwardBody::new` on the sender and the check on the receiver both refuse an `intent` of kind `want` with `want-not-published`. Forwarding is sharing with one person, but a signed want is meant to stay local until M08F decides its rules.
4. No `shop.*` method returns a want (IN-15). `shop.browse` with `kind: want` answers an empty page.
5. `intent.list` without a `kind` filter lists offerings only, so today's callers (the Hub's listing screen, the publish picker) see no wants.

M08F removes refusals 1 to 3 when the exchange takes wants.

**How tests save a want.** The Hub has no want editor in M08D, and `roymctl` has no `intent` command. Rust tests save a want by calling `intent.set` with `kind: want`: `method_contract`, the `catalog` tests, the parity harness, and a substrate integration test for the wire half of IN-6 (a second node calls each `shop.*` method and never gets the want). No e2e story saves a want in M08D.

#### Refusal codes

Each code goes in `error.data.code`. Today's checks keep today's codes (for example a payee that is too long, too many methods, an unknown currency). Only a code that names "listing" is renamed. These are the new codes:

| Code | Where | When |
| --- | --- | --- |
| `field-not-for-kind` | `intent.set`, `validate` | a field that the kind does not allow; `error.data.field` names it (IN-3) |
| `accepts-too-many` | `intent.set`, `validate` | more than 3 entries in `accepts` (IN-4) |
| `accepts-duplicate-kind` | `intent.set`, `validate` | two entries of one kind in `accepts` (IN-4) |
| `price-required` | `intent.set`, `validate` | a `currency` entry or an extension with no `price`; replaces `payment-required` (IN-4) |
| `accepts-categories` | `intent.set`, `validate` | a `goods-or-service` entry with 0 or more than 8 codes, in `accepts` or `gives` (IN-4, IN-5) |
| `want-required` | `intent.set`, `validate` | a want with no `want` block (IN-5) |
| `want-description` | `intent.set`, `validate` | an empty or too long `description` (IN-5) |
| `want-categories` | `intent.set`, `validate` | a want with 0 or more than 8 categories (IN-5) |
| `want-gives` | `intent.set`, `validate` | `gives` with 0 or more than 3 entries, or two of one kind (IN-5) |
| `want-area` | `intent.set`, `validate` | a `Bbox`, a `Circle` under 1,000 m, or a centre not rounded to 0.01 degree (IN-5) |
| `want-close-time` | `intent.set`, `validate` | `closes_at_secs` before `issued_at_secs`, or more than 90 days after it (IN-5) |
| `want-window` | `intent.set`, `validate` | a window that ends before it starts, or ends more than 90 days after `closes_at_secs` (IN-5) |
| `want-budget` | `intent.set`, `validate` | a budget with an unknown currency, or `max_minor` of 0 or less (IN-5) |
| `service-list-translation` | `intent.set`, `validate` | a translated list with a different number of items (IN-13) |
| `intent-too-large` | `intent.set` | the payload would pass 64 KiB (IN-18) |
| `shop-address-required` | `intent.set` | an offering with no `shop_address` in the input or the profile, from D2 (IN-16) |
| `want-not-published` | `directory.publish`, `publish-to-source`, record forward | the record is a want (IN-6) |
| `not-an-offering` | `AsListed::validate`, `terms_from_offering`, `quote.from-offering` | the record is a want (IN-10) |
| `no-currency-accepted` | `ready`, `terms_from_offering` | no `currency` entry, or an empty payee (IN-7) |
| `offering-not-active` | `ready` | replaces `listing-not-active` |
| `variant-required`, `variant-unknown`, `variant-not-offered` | `AsListed::validate`, `terms_from_offering` | see IN-11 (D3a) |

The D1b plan may merge two rows into one code if a test shows no client needs them apart. It records that as a deviation.

### Agree as listed with intents

The flow, the driver, the consent and the build-and-compare check stay as the agreements change defines them. Only the inputs change.

**Complete terms** (IN-7). `ready` keeps its checks and adds one:

- not active → `offering-not-active`;
- no `price`, a price model other than `fixed`, or no amount → `price-not-fixed`;
- `tax_included: false` → `tax-not-included`;
- **no `currency` entry in `accepts`, or a `currency` entry with an empty payee → `no-currency-accepted`** (new);
- at the receiver's address → `at-receiver`;
- no `deal_terms` → `no-deal-terms`;
- an unknown extension → `extension-unknown`.

Today an empty payee gives `price-not-fixed` (`fixed_payment`, [`listing/as_listed.rs:146`](../../../../crates/roym_core/src/listing/as_listed.rs#L146)). It moves to `no-currency-accepted`, because the payee now lives on the currency entry.

**The mapping** (IN-8). Only these rows of the agreements change's mapping table change:

| Field | Before | After |
| --- | --- | --- |
| `currency` | `payment.currency` | `price.currency` |
| `listing_id` | `listing_id` | `intent_id` |
| `c1.declared_value_minor`, `c2.declared_value_minor` | `payment.amount_minor` | `price.amount_minor`, or the chosen variant's price (IN-11) |
| `c2.payee`, `c2.payment_methods` | `payment.payee`, `payment.methods` | the `currency` entry's `payee` and `methods` |
| `c2.fees_minor` | `payment.fees_minor` | `price.fees_minor` |

Every other row is unchanged. The `eep` and `goods-or-service` entries never enter the built terms ([Q3](#open-questions)). A person who wants to pay with them uses "Ask", and the quote author writes those commitments, as today.

**Kind.** `terms_from_offering` takes an `IntentPayload` and refuses a want with `not-an-offering`. `AsListed::validate` and `quote.from-offering` refuse it too (IN-10). A want is never agreed as listed: its answer is a bid (M08F).

**The as-listed fields stay where they are** (IN-9). `acceptance`, `not_limited`, `instant_cap` and `deal_terms` are already on the listing record. The record becomes the intent record in place, so nothing moves. `not_limited` stays one value for the whole offering ([Q4](#open-questions)). An owner with a variant that can run out keeps the offering `confirm-first`.

**Variants** (IN-11, built in D3a). The shop change defines the variant record (SH-7). This document defines only how a variant becomes deal terms:

- Each variant has a `variant_id`, stable across versions of the offering, `[a-z0-9-]`, 1 to 32 characters, unique in the offering. The shop change confirms the shape in its D3a plan.
- `AsListed.variant` is no longer refused. For an offering with variants it is required (`variant-required`) and must name a variant of the stored version (`variant-unknown`). For an offering with no variants it must be absent (`variant-not-offered`).
- Each variant has its own `amount_minor`. The currency, `tax_included` and `fees_minor` come from the offering's `price`, so a variant can never change them. The built terms take the variant's amount as both declared values.
- Each variant has a signed `label: LocalText` that the owner writes, for example "size M", in the offering's language and its translation languages. The scope's text is the offering title, then `" — "`, then the label, in each language: `"Cotton kurta — size M"`. The join text is part of the contract, because both nodes must build the same value. The label is signed text, not a lookup of attribute labels, because those labels are in the Hub's Fluent files only and `roym_core` cannot read them. The shop change defines `label` in SH-7.
- D3a also reconsiders the two-node as-listed test and parity scenario 255 (backlog row). Its plan says whether it builds them.

### Service list translations

`IntentTranslation` gains three optional lists, `includes`, `excludes` and `prerequisites` (IN-13). A translation's list has the same number of items as the original's, in the same order, so a client can show item n in any language. A translation may leave a list out, and the client then shows the original items. Limits are today's (32 items, 128 bytes each).

Rejected: one `LocalText` per item. It allows a different set of languages per item, which the record's one translation list does not allow, and it makes `ServiceDetail` larger for every listing with no translations.

### Where intents live and travel

| Place | Change |
| --- | --- |
| `catalog` storage | The collections `listings` and `listing_history` become `intents` and `intent_history`, with an index on `kind`. `intent.list` takes an optional `kind` filter, and lists offerings when it is absent. D2 adds the collections `intent_images` and `image_parts` (see the admit table bounds and the shop change, "Images"). `SCHEMA_VERSION` goes up in D1a and again in each later slice that changes a stored shape (IN-17). |
| `catalog` backup bundle | The same shapes, and the section `"intents"`. A bundle of an older version is refused, as today. |
| `directory` | Stores and indexes offerings only (IN-6). `SearchHit.listing_id` becomes `intent_id`. Its stored rows name `intent_id`, so its schema version goes up too. `ModerationScope::Intent` in its moderation decisions. |
| federated query library | `MergedHit` names `intent_id`. `can_agree_as_listed` uses the new `ready`. |
| `transaction` | The enquiry's `listing_id`, `DealTerms.listing_id`, `quote.from-offering`, the as-listed rows. `SCHEMA_VERSION` goes up. |
| `scheduling` | `details.data.listing_id` becomes `intent_id`, in `scheduling.json` too. `derive_slot_id` takes the intent id, so every slot id changes value. `SCHEMA_VERSION` goes up. Development nodes start empty. |
| `profile` | `ReportSubject::Intent` in stored reports (D1a). The profile record gains an optional `shop_address` and the profile screen a field for it (D2). `SCHEMA_VERSION` goes up in each. |
| `conversation` | A record forward of type `intent` (FW-*). The receiver checks it with `intent.verify` and refuses a want. Stored forwards of type `listing` no longer parse, so `SCHEMA_VERSION` goes up and development nodes start empty. |
| Hub | Every call, card and screen that names the old names. The editor edits `price` and `accepts`. A want editor is not built in M08D: the Hub shows wants only in M08F. `intent.set` with `kind: want` is reached by tests and `roymctl` only. |
| `roymctl` | `roymctl roym transaction` uses the new names. `roymctl roym browse` (SH-15, D4) is the first command that reads intents. |
| parity harness, `method_contract`, `method_shapes/` | renamed, and the new fields added; new rows for each refusal code. |

### The admit table of `catalog`

The owner chose a named admit table on `catalog` (M08D task.md section 6, question 5), as `directory` has. `invoke` changes from `require_internal` to `admit::admit(host, api::WIRE_REACHABLE, &req.method)`. The shop change defines what each method returns. This section gives the bounds that every method in the table must keep (IN-14, IN-15).

| Method | Rule | Added in | Answer cap |
| --- | --- | --- | --- |
| `shop.image` | `Open` | D2 | one part of one image or thumbnail per call: input `{hash, offset}`, at most 512 KiB of image bytes (about 683 KiB of base64); at most 768 KiB of JSON |
| `shop.resolve` | `Open` | D3b | one record envelope per call; at most 256 KiB |
| `shop.browse` | `Open` | D4 | page size at most 50; at most 768 KiB of JSON. The page ends before the result that would pass the cap, and the cursor points at that result, so a page of large offerings is shorter. |

`Open` admits any caller, as `directory.search` does. A shop reads only what the owner publishes on purpose, so asking for an identity adds nothing. `VerifiedOnly` is kept for a method that writes, and the table has none.

Bounds:

- **Read only.** No method in the table writes a row, calls another service, or calls another node.
- **Only current, active offerings and the current storefront.** Each answer is built from the current version of an offering with `kind: offer` and `status: active`, or the current `storefront` record (D3b). Drafts, withdrawn and older versions, wants, `intent_history`, publication limits, settings and signing state are never read by these methods ([Q5](#open-questions)). `relationship.open_to` does not hide an offering. It says who may agree, not who may see, and a directory already shows such offerings and filters on `open_to`. Because `active` now means "anyone who has the shop address can read it", the Hub says so next to the status in the editor (D2), and the user doc says it.
- **Every answer fits the Hub's path.** The caps above are under the 1 MiB response cap of the route between the Hub and `web`, with room for the `directory.shop-call` wrapper. A cap over 1 MiB would make an answer that another node can read but the buyer's Hub cannot.
- **Images only by reference, with one row read.** The collection `intent_images` has one row per image or thumbnail hash (the hash is the row id). `intent.image-put` writes the row when it stores the image. The row holds the hash, `media_type`, `bytes` (the stored size) and `owners`. Each owner entry names one record that names the hash (an `intent_id`, or `storefront`) and a flag `shown`: true when that record's current version is an active offering or the current storefront. `intent.set` (and the storefront set, D3b) adds or updates its own entry for each hash its new version names, and removes its entry from each hash the version no longer names. When the last owner is removed, the row and the blob are deleted. So two records that share a hash (a storefront banner that is also an offering's image) keep it until both stop naming it. `shop.image` reads that one row and answers only when an entry has `shown: true`. Any other hash, even one in the blob store, answers `not-found`. So the blob store is never a general read path, and a call for a wrong hash costs one row read, not a scan. Older versions in `intent_history` do not keep an image alive: the Hub shows "image removed" for them.
- **Images read in parts, up to the stored size.** `shop.image` takes `{hash, offset}`, reads with `open-download` (not `get-blob`) from that offset, and answers at most 512 KiB, with `media_type` and `bytes` from the row. It never reads past `bytes`, and a blob that ends before `bytes` answers an error. The caller asks for each part in turn and checks the hash over the whole image. A thumbnail (at most 32 KB) is one part.
- **Cost of one call.** `shop.image`: one row read, then at most 512 KiB read and about 683 KiB of base64 written; a few copies of the part sit in guest memory at once (about 2 MB). `shop.resolve`: one row read. `shop.browse`: a scan of the current active offerings, because `catalog` has no index for filters or text (the backlog row on `catalog` scans); the shop change caps the work per call (SH-12). Each call also runs inside the sandbox's per-call time limit and the component's memory cap, as every guest call does.
- **The `owners` list is changed by read, change and write.** Two saves at the same moment that name the same hash could lose one entry, and the image would then be deleted while a record still names it. The owner's Hub saves one record at a time, and the same unfenced pattern is already a backlog row for `catalog`. That row now names this sequence.
- **Unknown fields are ignored.** As every wire-reachable method (OF-18), so a newer node can call an older one.
- **No new deploy visibility.** `catalog` is already `public`. It holds no `mailbox_methods`, and none of these methods is mailbox-eligible: a read is useless after a delay.
- **Rate.** Nothing limits how often one caller calls. The substrate has no per-caller limit for a service call (only the mailbox has one), and `directory.search` has none either. Many parallel `shop.image` calls for a real hash can slow the owner's node. The answer caps bound the cost of each call, not the number of calls. A backlog row records this with the costs above.

Every other `catalog` method stays local-only and answers `-32013` off the node, with the same message as today. A test probes each method of the table and each method outside it from a verified and an anonymous caller (IN-14), as `every_method_answers_off_the_node_as_its_wire_rule_says` does for `directory`.

### How another node finds the shop

A wire call needs the routing id of the owner's `catalog`. A record link (`roym:<owner-did>/<record-type>/<record-id>`, shop change SH-10) names the owner's master DID, which is a person, not a service. A directory hit names the offering's `conversation_address`, which reaches `conversation`, not `catalog`. So today nothing tells another node where the shop is.

Owner decision ([Q6](#open-questions), 2026-11-30): every offering and every storefront carries `shop_address`, the routing id of the owner's `catalog`, signed with the rest of the record (IN-16). The record link stays address-free, as the shop change says.

**Where the value comes from.** A service cannot learn its own routing id (see [Facts checked in the code](#facts-checked-in-the-code)). So `shop_address` comes from the same place as `conversation_address`: the person's `profile` record. D2 adds an optional `shop_address` to the profile, and a field for it on the Hub's profile screen. The person gets the value as they get the conversation address today. `intent.set` copies it from its input, or from the profile through the existing `catalog -> profile` call. From D2, an offering with neither is refused (`shop-address-required`). D1b adds the field to the record as optional, because nobody can fill it before D2.

**A wrong value is safe.** A client that calls a wrong address reaches a service that is not a `catalog`, and gets `-32601`, `-32013` or a time-out. The client then shows no image and no shop. It cannot be misled: a record read through `shop.resolve` is checked by its signature and owner, and an image is checked by its hash.

A client that holds a record link to another person's record reads the target's `shop_address` from the link hint that the shop change adds next to each link (SH-9), or from a directory that holds the target record. How the buyer's node makes the call is the shop change's section "How a client reaches another person's shop".

### Image limits

Recorded from the owner's answer of 2026-11-30 (M08D task.md section 6, question 3). The shop change owns the criteria (SH-1, SH-2, SH-4).

| Limit | Value |
| --- | --- |
| Images per offering | 8 |
| Bytes per image | 2 MB (2,000,000 bytes) |
| Bytes per thumbnail | 32 KB (32,768 bytes) |
| Thumbnails per offering at a directory | 1 (the first image) |
| Per-member byte cap at a directory | none (owner answer). The publication limit bounds the rate (20 per 24 hours by default), not the total, so a backlog row records the growth (shop change, SH-4). |

### Size of the components

The M08B rule applies to every slice (M08D task.md, section 1). The rename (D1a) adds no code and should change no component size by more than a few KB. D1b adds the want validation and the kind table to `roym_core`. A component counts as having new record code only when it calls that code: in D1b that is `catalog`, `directory` and `transaction` (limit 15%). Every other component (`profile`, `scheduling`, `conversation`, `web`) stays on the 40 KB limit, and the linker drops code it does not call. Each slice plan copies the start value of every component from M08C's C7b table, not only `catalog` and `directory`.

## Differences from the overview and sibling changes

Each row is a statement in another document that this document changes. The last column names the document that is updated, and when.

| Rule there | This document | Why | Updated |
| --- | --- | --- | --- |
| Overview: `PaymentTerms` "becomes this list of accepted resource kinds" | The price stays a block of its own (`Price`). Only the payment methods and the payee move into the `currency` entry of `accepts`. | The overview also says an offering has "its price in the unit of account". A mixed offering still needs a price. | Overview, "Resources and intents", at D1 close-out. |
| Overview M08D task: "The instant or confirm-first mode moves into the intent record" | Nothing moves. M08C already put the four fields on the listing, which becomes the intent record in place. | The code changed after the overview was written. | Overview, Tasks, at D5. |
| Agreements, "Where other changes connect": "the listing's `acceptance` and `not_limited` fields move into the intent record" | Nothing moves (as above). `listing_id` becomes `intent_id`; `as_listed` keeps its name ([Q1](#open-questions)). | "Agree as listed" names the act, which stays. | Agreements Deviations, at D1. |
| Agreements and `deal.rs:198`: `Answers::Want { intent_id, version: u32 }` | `{ intent_id, record_id }` ([Q7](#open-questions)). `Answers::Enquiry`, the only other kind, is unchanged. | An intent has no version counter. Its versions are record ids, as `AsListed.record_id` already uses. | Agreements Deviations and the code, at D1. |
| Intent matching IM-1: an offering's currency entry has "payment method codes" | It also carries the payee. A want's currency entry has no payee. | The payee was on `PaymentTerms` and must go somewhere. | Intent matching, IM-1, at D1. |
| Intent matching IM-2 and IM-3: a want carries "a category", and O's category must be W's category or under it | A want carries 1 to 8 categories, the common field of every intent. M08F decides whether one matching category is enough. | One shape for the common fields of both kinds. | Intent matching, IM-2 and IM-3, at D1. |
| Intent matching IM-3 and IM-21: the time filter checks the offering's "validity dates" | The intent record has no validity or expiry field. Only `deal_terms` has a validity, and it is the validity of a quote built from the offering. | M08D adds no field that M08D does not use. | Intent matching, at D1: M08F adds a field or drops the rule. |
| Intent matching, "Why not `catalog`": "`catalog` is local-only today … making it `public` would put its mailbox and a wire path on the network" | `catalog` is already deployed `public`. The gate is the admit check, and no method is mailbox-eligible. M08D opens three read-only methods through an admit table, and still no mailbox. The argument for a separate `inbox` service stays: `notify` writes, and these methods only read. | Checked in the code. | Intent matching, at D2. |
| Shop: "the Roym services do not import the `blob-store` interface today" | They all import it, and the native build has `AppBlobStore`. No service calls it yet. | Checked in the code. | Shop, "Problem" and "Images". Done (D0 review fixes). |
| Shop: a record link "carries no host or address. Resolution uses the normal discovery path." | The link stays address-free. The records carry `shop_address` ([Q6](#open-questions)), and each link has a `shop_address` hint next to it, because no discovery path maps a person's DID to their `catalog`. | A wire call needs a service routing id. | Shop, "Record links". Done (D0 review fixes). |
| M08D task.md, section 2: the `catalog` methods are at `roym_core/src/method/catalog.rs:27` to `:39` | They are at `roym_catalog/src/api.rs:27` to `:39`. | Line reference. | M08D task.md. Done (D0). |
| Message forwarding: a record forward carries "a `listing`, a `profile` or a `quote`" | an `intent`, a `profile` or a `quote` | The rename. | Forwarding change and `TERMINOLOGY.md`, at D1. |
| Extensions: the scheduling `details` hold `listing_id` | `intent_id`; slot ids change value | The rename. | Extensions change, at D1. |

## Rejected options

- **Two record types, `offering` and `want`.** The overview asks for one intent record with a kind field. Two types would double the verify path, the record forward, the backup sections and the directory projection, and M08F's matching would read two shapes.
- **Keeping the name `listing` on the wire.** It names only offerings, so a want would be a "listing of kind want". The agreements change already reserved `intent_id`. Renaming later would also rename everything M08E to M08H add.
- **Renaming "agree as listed" too.** It is the name of the person's action and the Hub's button. "As listed" stays plain English for an offering.
- **A separate `shop` service** for the wire reads. Owner answer 2026-11-30: it would need its own copy of the offerings.
- **A new deploy visibility** for `catalog`. It is already `public`. The admit table is the gate.
- **Publishing wants to a directory in M08D.** Owner answer in M08D task.md: wants are published in M08F, with the exchange.
- **Letting agree as listed build EEP or goods commitments** in M08D. EEPs do not exist until M08E, and goods in return need a description and a value that the offering cannot state for the counterparty ([Q3](#open-questions)).

## Open questions

The owner answered all eight on 2026-11-30 and accepted every recommendation. The answers are in [Decisions](#decisions). The design above follows them. The options stay here as the record of what was weighed.

1. **The names on the wire** (D0's main question, M08D task.md slice D0).
   - (a) The record type, its id and its methods become `intent`, `intent_id` (`int_`) and `intent.*`. `quote.from-listing` becomes `quote.from-offering`. The wire-reachable reads are `shop.*`. "As listed" keeps its name everywhere. The full table is in [Names](#names).
   - (b) As (a), but methods named by kind: `offering.*` and `want.*` over one record type `intent`.
   - (c) Keep `listing` on the wire. Rename only in docs.
   - **Recommendation: (a).** It matches the overview's term and the `intent_id` that the agreements change reserved. One method set serves both kinds, so M08F adds no second set. The rename is mechanical, and it costs less now than after M08E to M08H add fields. D1a ships it alone, with no behaviour change, as A1 did in M08A.
2. **The words a person sees** in the Hub and the user docs.
   - (a) Keep "listing" and "listing owner" for an offering. Say "want" for a want.
   - (b) Say "offering" and "offering owner".
   - **Recommendation: (a).** The Hub already says "offer" for a quote (`TERMINOLOGY.md`, "Offer"). "Offering" next to "offer" would confuse people, and "listing" is plain English that people already see. Developer docs use "offering", as the overview does.
3. **What "complete terms" means for in-return terms** (AG-44).
   - (a) Agree as listed needs a `currency` entry with a payee. It always builds one currency commitment from the counterparty, even when the offering also accepts EEPs or goods.
   - (b) The person picks one accepted kind at the tap.
   - **Recommendation: (a).** An EEP commitment needs M08E. A goods commitment needs a description and a declared value that only the counterparty can state, so it cannot come from the signed offering, and the build-and-compare check would have nothing to compare. A person who wants to pay in goods or EEPs uses "Ask". The row "Agree as listed refuses some offerings" can name this case for later.
4. **Where `not_limited` lives** (AG-45).
   - (a) One value for the whole offering, as today. Variants share it.
   - (b) Per variant. `instant` is allowed only when every variant is not limited.
   - (c) Per variant, with `instant` decided per variant.
   - **Recommendation: (a).** It keeps one rule and one `instant_cap` per offering. An owner whose sizes can run out keeps the offering `confirm-first`. (c) would need a cap per variant and a mode per variant in the Hub, with no user asking for it yet.
5. **Which offerings the shop's wire methods may show.** SH-12 says "active offerings that the owner has published", and a node has no flag for "published".
   - (a) Every offering with `status: active`. A draft is private. A withdrawn offering is gone.
   - (b) Only offerings that the owner has published to at least one directory.
   - (c) A new signed flag per offering, `in_shop`, default true.
   - **Recommendation: (a).** `active` already means "I offer this". An owner who wants an offering private keeps it as a draft. (b) makes the shop depend on the directory, and loses offerings shared only by link. (c) adds a field with no clear need. An offering `open_to: members` is still shown: it states its rule, and the enquiry path checks it.
6. **How another node reaches the owner's `catalog`.**
   - (a) Every offering and storefront carries `shop_address` under the owner's signature. Record links stay address-free.
   - (b) The `profile` record carries `shop_address`. A client reads the profile first.
   - (c) A record link carries an address hint after the id.
   - **Recommendation: (a).** A hit already carries `conversation_address` the same way, so a client that holds any offering can reach the shop with no second lookup. (b) needs an address to get the profile in the first place. (c) puts a routing detail in a link that should outlive a move to another node. D2 must first check how a service learns its own routing id (`unverified`).
7. **The reserved bid field** `Answers::Want { intent_id, version: u32 }`.
   - (a) Change it to `{ intent_id, record_id }`.
   - (b) Add a version counter to the intent record.
   - **Recommendation: (a).** Intents have versions as envelopes, and `AsListed` already names a version by `record_id`. A counter would be a second way to say the same thing, and the owner's node would have to keep it in step. D1 changes the reserved field; nothing reads it until M08F.
8. **First values for a want** (IN-5, VX-4).
   - (a) `closes_at_secs` at most 90 days after signing. `window` ends no later than 90 days after `closes_at_secs`. The area is one `Named` area, or one `Circle` with `radius_m` at least 1,000 and a centre rounded to 0.01 degree (`lat_e6` and `lon_e6` multiples of 10,000). A `Bbox` is refused.
   - (b) The same rules as an enquiry's area today (any `Area`), and no close-time limit.
   - **Recommendation: (a).** A want is meant to be public in M08F, so its area must never pin a home. Rounding in the record, not only in the Hub, means a client that sends exact coordinates is refused. 90 days keeps standing wants from living forever; the owner can raise it when M08F is planned.

## Tasks

Mapped to the slices of [M08D task.md](../../milestones/M08D-intents-and-shop/task.md), section 3.

- [x] **D0 (docs).** This document. Written, and the owner answered its questions (2026-11-30). The M08D task.md links to it, and its line reference is fixed. Reviewed by a different tool together with the shop change ([review.md](review.md), round 1), and the findings folded in.
- [x] **D1a: names only** (if the D1 plan finds the clean cut). Built on `feat/m08d-d1a-intent-names`; IN-1 and IN-2. The [Names](#names) table across `roym_core` (the route row, moderation scope, record forward, backup sections), `catalog`, `transaction`, `scheduling` (and `scheduling.json`), `directory`, `profile`'s report subject, the federated query library, `conversation`'s record forward, the Hub, `roymctl`, the parity harness, `method_contract`, `method_shapes/`, the e2e and demo stories. `Answers::Want` moves to D1b (see [Deviations](#deviations)). Each changed `SCHEMA_VERSION` goes up. Run `mise run build:roym` before the parity run, because the WASM side loads built components. IN-1, IN-2.
- [x] **D1b: the intent record.** `kind` in the record and the id; the kind table; `Price` and `accepts`; `WantTerms` and `gives`; the refusal codes; `intent-too-large`; `directory.publish`, `publish-to-source` and the record forward refuse a want; `intent.list` lists offerings by default; a want does not count against the publication limit; `ready` and `terms_from_offering` with `no-currency-accepted` and `not-an-offering`; service list translations; `shop_address` as an optional field; `SCHEMA_VERSION` bumps; the Hub's quote form fill and the editor's `accepts` section; the stale `catalog` module comment (backlog row). Story 50: the quote form fills from what Bob's offering accepts. IN-3 to IN-10, IN-12, IN-13, IN-17, IN-18; through them VX-1, IM-1, IM-2 and VX-4 (record), AG-45, AG-48.
- [x] **D2: the admit table and `shop_address`.** `catalog`'s `WIRE_REACHABLE` with `shop.image` (in parts), the `intent_images` collection with its `owners` list, the off-node probe test, `shop_address` in the profile and the profile screen, `intent.set` copies it and refuses an offering without it, the Hub's "visible to anyone" note next to `active`. IN-14, IN-15 (for `shop.image`), IN-16. The image work itself is the shop change's.
- [x] **D3a: variants in deal terms.** `AsListed.variant`, the three variant refusals, the variant's price and scope in `terms_from_offering`. IN-11; through it the variant part of AG-44.
- [x] **D3b:** `shop.resolve` added to the table, inside IN-15's bounds.
- [x] **D4:** `shop.browse` added to the `catalog` admit table (`IN-15`); `directory.browse` added to the `directory` admit table (`WireRule::Open`), local `directory.browse-source` added, and `directory` bumped to 10 (`IN-17`).
- [x] **D5: close-out.** Every `IN-*` row names its tests. The criteria of other docs in [the ownership table](#criteria-of-other-change-docs-that-this-change-builds) say "Through IN-n". Living docs updated. `status: done`.

**On approval** (done in the D0 PR)

- [x] Add a backlog row: the `shop.*` methods have no per-caller rate limit (target TBD, with the exchange's limits in M08F).
- [x] Extend the row "Agree as listed refuses some offerings" with offerings that accept no currency ([Q3](#open-questions)).
- [x] Add a backlog row: a want's `Named` area label is free text and can hold an exact address.

## Decisions

Owner answers, 2026-11-30. Each accepts the recommendation of the question with the same number.

1. **Names on the wire:** option (a). The record type is `intent`, its id is `intent_id` with the prefix `int_`, and its methods are `intent.*`. `quote.from-listing` becomes `quote.from-offering`. The wire-reachable reads are `shop.*`. "As listed" keeps its name. D1a ships the rename alone, with no behaviour change, if the D1 plan finds the clean cut.
2. **Words a person sees:** option (a). The Hub and the user docs keep "listing" and "listing owner" for an offering, and say "want" for a want.
3. **Complete terms:** option (a). Agree as listed needs a `currency` entry with a payee, and it always builds one currency commitment.
4. **`not_limited`:** option (a). One value for the whole offering.
5. **What the shop shows off the node:** option (a). Every offering with `status: active`.
6. **Reaching the owner's `catalog`:** option (a). Every offering and storefront carries a signed `shop_address`. Record links stay address-free. D2 checks first how a service learns its own routing id.
7. **The reserved bid field:** option (a). `Answers::Want` becomes `{ intent_id, record_id }`, in D1.
8. **First values for a want:** option (a). Close time at most 90 days after signing. The window ends at most 90 days after the close time. The area is one `Named` area, or one `Circle` of at least 1,000 m with its centre rounded to 0.01 degree. A `Bbox` is refused.

## Deviations

Add one line each time the code or a slice plan differs from what this document says. Write it at the moment you notice, not at the end.

Written when the D1 plan was written (2026-11-30, [slice-d1-implementation-plan.md](../../milestones/M08D-intents-and-shop/slice-d1-implementation-plan.md)). The last two rows follow the owner's answers to that plan's questions Q3 and Q4 (both (a), 2026-11-30).

- **Names: more rows (IN-1).** The [Names](#names) table misses these wire names, which also say "listing": the error codes `as-listed-needs-listing` (becomes `as-listed-needs-offering`), `as-listed-own-listing` (`as-listed-own-offering`), `slot-not-in-listing` (`slot-not-in-offering`, also a decline code) and the mapping code `listing-id-mismatch` (`intent-id-mismatch`); the answer key `listings` of `intent.list` (`intents`); the types `ListingKeyInput` and `ListingGetOutput` (`IntentKeyInput`, `IntentGetOutput`); `LISTING_VERSION`, `RECORD_LISTING` and `derive_listing_id` (`INTENT_VERSION`, `RECORD_INTENT`, `derive_intent_id`); the `roymctl` flags `--listing` and `--listing-id` and the command `quote from-listing` (`--intent`, `--intent-id`, `quote from-offering`); and the record type example in the `signing.wit` comment. The Hub's Fluent keys `decline-code-slot-not-in-listing` and `safety-kind-listing` stay (Q2); only the code values in the Hub change.
- **IN-10: `AsListed::validate` does not refuse a want.** It holds only the enquiry's id, and the kind cannot be read back from the id digest. A want is refused with `not-an-offering` by `terms_from_offering`, which both nodes call: the counterparty's `enquiry.set` before it signs, and the owner's answer and `quote.from-offering`. The row of `not-an-offering` in [Refusal codes](#refusal-codes) does not apply to `AsListed::validate`.
- **IN-6, place 3: the receiver's check is the Hub.** `conversation` stores a received forward body as it is and links no record code, so no Rust code on the receiver reads the record. The sender's `RecordForwardBody::new` refuses a want by reading `payload.kind` from the envelope JSON it already parses. The receiver's Hub calls `intent.verify` at draw time, as for every forwarded record, and draws a verified want as not shown, with the code `want-not-published`.
- **IN-12: the quote form fills no payment methods.** The quote form has no payment methods field, and AG-48 lists none. D1b fills the currency and the amount from `price` and the payee from the `currency` entry. A backlog row records the missing methods field (target TBD).
- **IN-6: one more place.** The federated query library refuses a verified hit of kind `want` with the reason `not-an-offering`, so a hostile or broken directory cannot make a searcher's Hub show a want as an offering.

Written at the D1 plan's fix round 1 (2026-11-30, after its [plan review](../../milestones/M08D-intents-and-shop/slice-d1-review.md)). The last row follows the owner's answer to that plan's question Q7 ((a), 2026-11-30).

- **IN-5: the time rules apply only to an `active` want.** `want-close-time` and `want-window` are checked for a version whose `status` is `active`, not for a `draft` or `withdrawn` one. Every want passes its close time, and `intent.withdraw` signs a new version with a later `issued_at_secs`. If the rules ran on every version, the owner could not withdraw an expired want, and the withdrawn version would fail verification in `intent.history` and the backup import. An expired `active` want is still refused. The "90 days after" sums saturate, so a hostile `issued_at_secs` cannot overflow.
- **IN-6: two more places.** (1) `RecordForwardBody::new` refuses a body whose `record_type` label differs from the envelope's own `record_type` (code `record-type-not-supported`). Without it, a want sent with the label `quote` would pass the want check. (2) The `directory` backup import refuses a publication of kind `want` with `want-not-published`, right after it verifies it, so a hand-made bundle cannot put a want into the store or the search index.
- **Tasks: `Answers::Want` moves to D1b.** The D1a task listed `Answers::Want` to `{ intent_id, record_id }`. That changes a type, not a name, so it does not belong in a names-only PR (IN-2). D1b, step B1, makes the change. The field is still reserved and still refused.
- **IN-16: `shop_address` has a length limit.** At most 256 bytes (as `MAX_PAYEE_LEN`), refused with a message and no code, because a directory stores a stranger's record and every field has a bound. `conversation_address` has only "not empty"; a backlog row records it for D2.

Written while building D1a (2026-11-30).

- **Names: the scheduling field label key follows the field.** The Hub derives `ext-scheduling-slot-<field>`, so the field `intent_id` gives `ext-scheduling-slot-intent-id`. The old key `ext-scheduling-slot-listing-id` cannot stay without a special case. The label text keeps the visible word ("Listing code:"), as Q2 asks.
- **Names: the record forward card's class follows the record type.** The Hub writes `record-forward-<record_type>`, so its class and its one e2e selector change from `record-forward-listing` to `record-forward-intent`. This class is derived from a wire value; the hand-written Hub classes and Fluent keys stay.
- **D1a also updates three file links in `docs/planning/traceability-matrix.md`.** The D1 plan said "no change", but the links pointed at `listing.rs` and `listing/as_listed.rs`, which moved. The words in those rows stay.
- **Error message prose says `intent` or `offering` instead of `listing`.** Where the check is the record type, the message says "intent" (`intent.rs`, the `catalog` backup import). Where the code is about an offering only, it says "offering" (the `transaction` as-listed answer). The words in a message change; no rule does.

Written while building D1b (2026-12-01).

- **IN-6: the two-node tests replace the two contract tests.** `directory_publish_refuses_a_want` and `publish_to_source_refuses_a_want_without_calling_out` in `contract_intents.rs` are replaced by `a_directory_refuses_a_signed_want` and `publish_to_source_refuses_a_want_with_no_network_call` in `roym_want_e2e.rs`, which check the same refusals across two nodes.
- **The price block's Fluent keys follow the block.** `listing-block-payment` and `listing-label-fees` become `listing-block-price` and `listing-price-fees`, because the block itself changed from payment terms to a price.
- **Demo: story 50's goods category is `groceries`.** The plan wrote "grain" as an example, and the base taxonomy has no `grain`; the category picker accepts only taxonomy codes. The offering still accepts money and goods, and the quote form fill is the part story 50 shows.
- **IN-11 is unchanged by D1b.** D1b adds no variant; `AsListed::validate` still refuses one, as D0 records.

Written when the D2 plan was written (2026-12-01, [slice-d2-implementation-plan.md](../../milestones/M08D-intents-and-shop/slice-d2-implementation-plan.md)). A row that depends on an owner answer names the plan's question; the owner had not answered when it was written.

- **IN-16: the listing editor has a shop address field (D2 plan Q3 (a)).** As for the conversation address, the person can type it in the profile screen or in the listing editor; `intent.set` takes the input first, then the profile. `roymctl roym address` prints the value (the `catalog` service id).
- **IN-16: `conversation_address` gets a 256-byte limit.** The record refuses a longer value (a message, no code), the same limit as `shop_address` and the profile's conversation address. This closes the backlog row "`conversation_address` has no length limit".
- **IN-15: a thumbnail is served with its image.** A thumbnail's `intent_images` row has the same owner entries as its image's row, written by the same update. `shop.image` for a hash with no owner whose `shown` is true answers `image-not-found`.
- **IN-14: the probe also runs from an anonymous caller.** The existing probe (`every_method_answers_off_the_node_as_its_wire_rule_says`) used only a verified caller. From D2 it reads both admit tables and runs once with each caller, and a two-node test checks the same over real QUIC.

Written in fix round 1 of the D2 plan review (2026-12-01, [slice-d2-review.md](../../milestones/M08D-intents-and-shop/slice-d2-review.md)). These rows add to the D2 rows above; where one changes a row above, it says so.

- **IN-15: `shop.image` checks the offering itself on every call.** This changes the bound "Images only by reference, with one row read" and the row "IN-15: a thumbnail is served with its image" above. The `intents` row gains `image_hashes` (every image and thumbnail hash of the current version). `shop.image` reads the `intent_images` row, then the `intents` row of each candidate owner, at most 8, and answers only when one is `kind: offer`, `status: active`, and holds the hash in `image_hashes`. The `shown` flag on an owner entry is only a hint for which rows to read first. Reason: the backup import replaces `intents` rows with no owner update, and an owner update can fail after a version is stored. With this check, a stale owner entry can hide an image, but never serve the image of a withdrawn offering or an image the owner removed.
- **IN-15: the order of the owner update.** `intent.set` and `intent.withdraw` add owner entries for the new version's hashes before they store it, and remove the entries for dropped hashes after. A failure then keeps a blob, and never deletes one that a record still names. The import recomputes `image_hashes` from each verified envelope and runs the same update. The owner list has no length cap, because a withdrawn offering keeps its entry.
- **"Read only": no schema write on the wire path.** `shop.image` never creates a collection. A missing `intent_images` collection answers `image-not-found`.
- **"Cost of one call".** One `shop.image` call reads one `intent_images` row and at most 8 `intents` rows (usually 1). It answers at most 256 KiB (the shop doc's D2 row on the read part), but the blob store decrypts an encrypted blob from byte 0, so a call at offset `n` decrypts `n` + 256 KiB. The last part of a 2 MB image costs a 2 MB decrypt, and a full read of it is 8 calls and about 9 MB decrypted. The rate-limit backlog row gets these numbers.

Written in fix round 2 of the D2 plan review (2026-12-01, [slice-d2-review.md](../../milestones/M08D-intents-and-shop/slice-d2-review.md)).

- **IN-15: the import checks `status` as it checks `kind`.** `shop.image` decides from the `intents` row's `kind` and `status`, so the backup import now refuses a bundle row whose `status` differs from its signed payload's (`invalid_params`, no code, the same as the existing `kind` check). The row then always matches the signed record.
- **"Read only": the owner rows are read with a plain `get`.** `shop.image` reads each candidate owner's `intents` row with no collection or index create call (the owner's own reader creates them first, so `shop.image` does not use it). It parses only `kind`, `status` and `image_hashes`, and a missing, damaged or pre-D2 row counts as an owner that does not serve.

The owner's answers to the D2 plan's questions (recorded 2026-12-01): Q1 (a), Q2 (c), Q3 (a), Q4 (a), Q5 (a), Q6 (a), each the plan's recommendation. The row "IN-16: the listing editor has a shop address field (D2 plan Q3 (a))" above holds, and "Cost of one call" uses the 256 KiB read part of Q6 (a).

Written while building D2 (2026-12-02, DeepSeek V4.1 Flash). These rows add
to the D2 rows above; none of them edits an earlier row.

- **IN-15: a stored image whose blob is gone answers `image-not-found`.**
  `shop.image` and `intent.image-get` map the blob store's `not-found` for a
  stored image to `image-not-found`, not to an internal error (the D2 plan's
  D-D2-6 names an internal error for a blob that ends early). A row that
  names a blob this node does not hold is a damaged or restored store, and
  the client's answer is the same as for an image it may not read.
- **IN-16: `roymctl roym address` prints the catalog id under one fixed
  prefix.** The two new lines are `catalog service id (shop address): <id>`
  and its `profile.set as \`shop_address\`` hint, after the conversation
  block and before the Hub host. The printing is a pure function with a test
  that reads each line by its prefix, because the demo setup script does.

Written when the D3a plan was written (2026-12-02, [slice-d3a-implementation-plan.md](../../milestones/M08D-intents-and-shop/slice-d3a-implementation-plan.md)). A row that depends on an owner answer names the plan's question; the owner had not answered when it was written.

- **IN-11: three of the variant names are reasons, not codes.** `variant-required`, `variant-unknown` and `variant-not-offered` from `terms_from_offering` travel as `data.reason` under `as-listed-not-complete` (the tap) or `as-listed-waiting` (the owner's answer), as `not-an-offering` does. The refusal-code row for variants holds them as reasons.
- **IN-11: a malformed variant id is the code `variant-unknown`.** `AsListed::validate`, on every node, refuses an `as_listed.variant` that is not 1 to 32 characters of `[a-z0-9-]` with `variant-unknown`, because such an id can never name a variant. The reserved code `variant-not-supported` is gone.
- **IN-11: `enquiry.set` reports a malformed variant id as the reason `variant-unknown`.** The record check keeps the code `variant-unknown`; the local tap path answers `as-listed-not-complete` with `data.reason` `variant-unknown`, so a client reads every variant refusal in one place.
- **IN-11: a variant that the current version dropped makes the owner's node wait.** The owner answers from the current version. When it no longer holds the named variant, the answer waits with the reason `variant-unknown`, as for every other incomplete reason, and the owner answers with a normal quote.
- **IN-11: the scope joins the title and the label with `" — "`** (U+2014 with one space on each side) in each language of the offering; both declared values are the variant's `amount_minor`. The owner's description stays the offering's summary.
- **The intent record gains `attributes` and `variants`.** Both are offering fields, left out of the JSON when empty, so an offering without them signs the same bytes as before. The kind table gains two want rows: `attributes` and `variants` are `field-not-for-kind` on a want. The new checks run at the end of `validate`, after `validate_as_listed`, so every earlier refusal keeps its place.
- **The want's `required_attributes` are typed.** They use the shop's value (a string, an integer or a boolean) and the save-time type check of the shop doc's SH-6 row. Today's string values stay valid. The shared shape check also refuses two values with one code (`attribute-duplicate`); a want that must ask for two values of one attribute is a question for M08F (backlog row).
- **IN-17: D3a bumps `catalog` to 9 and `transaction` to 12.** `catalog` stores the new record fields; `transaction`'s as-listed row gains the chosen `variant`, which the automatic acceptance reads. `directory` is not bumped: it stores a stranger's envelope unchanged.

The owner's answers to the D3a plan's questions (recorded 2026-12-02): Q1 (a), Q2 (a), Q3 (a), Q4 (a), Q5 (a), Q6 (a), each the plan's recommendation. The rows above that name a question hold as written.

Written when the D3b plan was written (2026-12-03, [slice-d3b-implementation-plan.md](../../milestones/M08D-intents-and-shop/slice-d3b-implementation-plan.md)). A row that depends on an owner answer names the plan's question; the owner had not answered when it was written.

- **IN-15: `shop.resolve` answers one not-found for every hidden case.** A draft, a withdrawn offering, a want, another person's DID, another record type, another storefront id and a node with no collection all answer the same `record-not-found`, so a caller cannot learn that a draft exists; a node with no recorded owner answers the same. The storefront and links name only offerings that were active when they were saved. The method reads with a plain `get` and no `ensure_*` call, as `shop.image` does, so a stranger's call never runs a schema write. It serves an active offering to any caller, whatever its `open_to` says; `open_to` is a stated rule, not a gate.
- **The intent record gains `links`.** An offering field, left out of the JSON when empty, so an offering without links signs the same bytes as before. The kind table gains a want row: `links` is `field-not-for-kind` on a want. The shape check runs at the end of `validate`, so every earlier refusal keeps its place.
- **The image owner entry is renamed `owner_id`.** It holds an `intent_id` or the word `storefront`, as "The admit table of `catalog`" says. The serving check reads the storefront row for the owner `storefront`.
- **Names: a `storefront.` route row and three local methods.** `storefront.set`, `storefront.get` and `storefront.verify` are the owner's own, through `("storefront.", CATALOG, MethodAuth::Owner)`. `shop.resolve` has no route row.
- **IN-17: D3b bumps `catalog` to 10 and `directory` to 9.** `catalog` stores the storefront, a new bundle section, the `links` field and the renamed owner field. `directory`'s publication row gains `shop_name` (D3b plan Q1); with Q1 (b), `directory` is not bumped.

The owner's answers to the D3b plan's questions (recorded 2026-12-03): Q1 (a) and option (a') of Q1, Q2 (a), Q3 (a), Q4 (a), Q5 (a), Q6 (a), each the plan's recommendation. The `directory` bump of the IN-17 row holds (Q1 (a)).

Written during D3b1 (2026-12-03), while the code and its tests were built.

- **IN-17: the parity fixture reads the directory version.** `expected_schema_version` in the parity fixtures now reads `DIRECTORY_SCHEMA_VERSION` instead of the literal `8`, as scenario 117 does. The next bump then cannot break `scenario_8_status_on_all_six_services`.

Written when the D4 plan was written (2026-12-04, [slice-d4-implementation-plan.md](../../milestones/M08D-intents-and-shop/slice-d4-implementation-plan.md)), after plan review round 1. The owner's answers are below the rows.

- **IN-15: `shop.browse`'s bounds.** It reads only rows with `kind = offer` and `status = active`, makes no schema write (a node with no `intents` collection answers an empty page), calls no other service, and stops each read at a limit that a measurement sets (see the shop change). After it chooses a page, it reads each row again and leaves out a row that is no longer the same active offering. A thumbnail it cannot read gives a result with no picture data, never an error.
- **IN-17: D4 bumps `catalog` to 11 and `directory` to 10.** `catalog` gains the `intent_browse` collection, whose rows hold the browse columns and the projection. `directory`'s index rows gain the browse columns and the projection, and it gains a `thumbnails` collection.
- **Names: two new `directory` methods.** `directory.browse` (wire-reachable, `Open`) and `directory.browse-source` (local, owner-only).

The owner's answers to the D4 plan's questions (recorded 2026-12-04): Q1, Q2, Q4 and Q5 (a), with plan review changes; Q3 (a); Q6 (a) except the shop read limit, which a measurement sets; Q7 (a); Q8 (a). The rows above follow these answers.

Written with the D5 plan (2026-12-05, [slice-d5-implementation-plan.md](../../milestones/M08D-intents-and-shop/slice-d5-implementation-plan.md)). The owner's answers are below the rows.

- **Names: one new `directory` method, `directory.shop-browse`** (local, owner-only; D5 plan Q2 (a)). It is not in `directory`'s admit table, so another node gets `-32013`.

The owner's answers to the D5 plan's questions (recorded 2026-12-05): Q1 to Q9 (a), each the plan's recommendation. The rows above hold as written.

Written while fixing the D5a code review (2026-12-06).

- **IN-7, SH-14: `intent.verify` answers `can_agree_as_listed` for a verified record.** A page opened from a link or a find hit has no result check to read. The verdict carries `Some(as_listed_ready(payload).is_ok())` when the record verifies and nothing when it does not, so the offering page shows "Agree as listed" on the same rule a list result and a find hit use, not on a Hub copy of the terms. The field is left out of the JSON when absent, so a refused verdict keeps its old shape.

Written while building D5b (2026-12-06).

- **IN-11: the Hub's editor sends a variant label in every offering language.** The form shows one label input per translation language and refuses a save with a missing one before the node sees it, so a variant offering with translations no longer fails `variant-label-languages`.
- **IN-13: the editor sends a translated service list only when every item has a text.** An incomplete list is left out, which the record allows; the client then shows the original items. The same editor now shows the three deal texts for each translation language.

Found at the M08D close-out (2026-12-06). Every `IN-*` row is met in the code; every named test exists. These rows have weaker tests than their text, and the backlog row "Some M08D criteria have weaker tests than their rows say" holds them.

- **IN-7:** the no-`currency`-entry case has only a Hub test. No test shows that other `accepts` entries leave the built terms unchanged, or the directory hit's `can_agree_as_listed: false` for such an offering.
- **IN-14:** the two-node probe covers 12 of the 19 local-only `catalog` methods. `method_contract` covers all of them.
- **IN-15:** the `kind: want` browse tests save no want first; the image read test reads only the first part. The node serves image parts of 256 KiB (`READ_PART_BYTES`), under the row's 512 KiB bound.

Recorded at the M08E close-out (2026-12-15):

- **IN-4 (`{ kind: "eep" }` entry):** M08E kept the EEP entry in `accepts` and `gives` data-free without issuer or limit fields (owner decision, M08E task.md section 6, question 2).

Written while building M08F F2 (2026-12-19):

- **IN-6 (deviation 15):** Refusals 1 to 3 of IN-6 and the three M08D want refusals are removed. `exchange.publish` takes a want (refusing only a want past its close time with `want-closed` or one failing verification), `exchange.publish-to-source` sends it, `RecordForwardBody::new` accepts a want, the federated query library accepts a verified want hit for `kind: want` (and refuses an offering hit for `kind: want` with `not-a-want`), `exchange.import` takes a want, and `exchange.search` answers wants for `kind: want` until `closes_at_secs` or withdrawal. Refusals 4 and 5 stay: no wire-reachable `catalog` method returns a want, and `shop.browse` with `kind: want` answers an empty page. `intent.list` still lists offerings unless asked for wants, and saving a want still does not count against the publication limit. See the updated IN-6 row for the tests.


Written at the M08F F3 close-out (2026-12-20):

- **IN-4: `accepts` stays optional; matching treats a priced offering with no `accepts` as taking currency.** The intent record does not change. For the hard in-return filter (IM-3 and IM-4), an offering with a price and empty `accepts` counts as taking `currency`; one with neither a price nor `accepts` states nothing and fails the filter. This is the owner answer Q3 (c) to the M08F F3 plan.

Written while building M08F F4 (2026-12-21 to 2026-12-22):

- **The intent record gains `inbox_address`.** It is optional on both kinds, sits under the owner's signature, and is at most a `did:key` routing id (256 bytes, the same bound as the other addresses). There is no kind rule in `field_not_for_kind`, because both kinds allow it. An old envelope without it verifies. A want has it by default when saved with notification on; an offering carries it only when its owner opts in. When the field is present, `intent.set` checks its shape and signs it as given.

## Close-out

Before merge of D5, update the living docs so they describe the result, then set `status: done` and fill in `living-docs-touched`. Expected changes:

- `docs/TERMINOLOGY.md`: intent, offering, want, in-return terms, price, `shop_address`; the record forward entry.
- `docs/roym-integrated-experience-spec.md`: the Records table (`intent` replaces `listing`), Phase 1 (the listing owner sets up), and the rule that a want never holds an address.
- `docs/system-requirements-spec.md`: wants and in-return terms.
- `docs/system-architecture.md`: "Catalog Search": the record name, and the `catalog` admit table.
- `docs/developer-guide.md`: the client guide's method names.
- `docs/planning/traceability-matrix.md` and `docs/planning/deferred-backlog.md`.

Record anything postponed in [deferred-backlog.md](../../deferred-backlog.md).
