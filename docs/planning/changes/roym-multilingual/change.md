---
status: done
living-docs-touched:
  - docs/planning/deferred-backlog.md
  - docs/system-architecture.md
  - docs/system-requirements-spec.md
  - docs/planning/traceability-matrix.md
  - docs/developer-guide.md
  - docs/demo/demo.md
  - docs/roym-integrated-experience-spec.md
  - docs/decisions/0007-data-layer-wit-interface.md
  - docs/TERMINOLOGY.md
  - docs/decisions/0029-machine-translation-host-interface.md
  - AGENTS.md
demo:
  - crates/substrate/tests/e2e/demo/40-roym-languages.spec.ts
  - crates/substrate/tests/e2e/demo/60-roym-step.spec.ts
  - crates/substrate/tests/e2e/demo/20-roym-chat.spec.ts
  - crates/substrate/tests/e2e/demo/70-roym-shop.spec.ts
  - none: the opinion translation hook point draws no action while the node has no translation engine, so a viewer sees nothing new.
---
# Roym multilingual foundation

*Reader: developers who plan and build Milestone 8, and the project owner.*

This change lets people use Roym in their own language. It also lets two people who speak different languages trade with each other. People can mix languages and scripts, for example Hindi typed in Latin letters, in chat, in contact names and in search. It is built as **M08B**, right after [Roym open foundation](../roym-open-foundation/change.md) (M08A) and before the [Value Exchange](../roym-value-exchange/change.md) work, so every screen and record that M8 adds is multilingual from the start.

Terms used here:

- **Roym:** the SynApp for local commerce and chat. See [roym-integrated-experience-spec.md](../../../roym-integrated-experience-spec.md).
- **SynApp, SynOrg, substrate:** see [TERMINOLOGY.md](../../../TERMINOLOGY.md).
- **Hub:** the Roym web UI in the browser (`crates/roym_web/ui`).
- **Signed record:** a Roym record (`profile`, `listing`, `request`, `quote`, and others) inside a signed envelope. The list is `RECORD_TYPES` in `crates/roym_core/src/record.rs:18`.
- **Language tag:** a code for a language, in [BCP 47](https://www.rfc-editor.org/info/bcp47) form. Examples: `hi` (Hindi), `ta` (Tamil), `mr` (Marathi), `en` (English), `hi-Latn` (Hindi written in Latin letters, often called Hinglish).
- **Taxonomy:** the shared list of category codes, with a label for each code in each language.
- **String catalog:** the file of all UI text for one language.
- **Machine translation (MT):** text translated by software, not by the author.
- **Script:** a writing system, such as Devanagari, Tamil or Latin. A BCP 47 tag can name it (`hi-Latn` is Hindi in Latin letters).
- **Transliteration:** writing the same words in another script, by sound (`राम` and `ram`). It is not translation.
- **Search key:** a form of a text that search compares instead of the text itself: Unicode NFC, lower case, and a Latin transliteration for non-Latin scripts.
- **Translation hook point:** a place in a Roym flow where the translation interface is called. With no engine, the call does nothing.

## Problem

Roym users in India speak many languages. Many people want to use Roym fully in their own language, with others who speak it. People also need to trade across languages. A Tamil-speaking buyer may need a Hindi-speaking plumber.

Today Roym is English only:

- The Hub has hard-coded English strings. There is no string catalog. The 41 Hub source files set visible text in about 420 places: literal `textContent` assignments, calls of the `text()` helper, `field()` labels, and `placeholder` and `title` values. `index.html` says `lang="en"`.
- Dates use `toLocaleString()` with the browser default (`screens/listings.ts:487`). Money shows as `35.50 INR` (`money.ts:66`, `formatMinor`), not as `₹35.50` with Indian digit grouping.
- `ProfilePayload.locale: Option<String>` exists (`crates/roym_core/src/person.rs:26`). `profile.set` stores it (`crates/roym_profile/src/app/profile_ops.rs:140`). Nothing reads it.
- Listing categories are free-form English tokens of `[a-z0-9-]` (`crates/roym_core/src/listing.rs:188`). Each group picks its own words. A Hindi speaker cannot search for "plumber" in Hindi.
- No signed record says which language its free text is in.
- Directory text search keeps only ASCII letters, digits, spaces and hyphens (`normalize_text`, `crates/roym_core/src/directory.rs:225`). A query in Devanagari or Tamil script has no searchable characters. `directory.search` refuses it with `-32602` (`crates/roym_directory/src/app/search_ops.rs:265`). A listing title in Hindi is never found by text search. The [deferred backlog](../../deferred-backlog.md) already has a row for this.

The requirement `[APP-A11Y]` in [system-requirements-spec.md](../../../system-requirements-spec.md) lists localisation as "Envisioned".

## The four layers

The design has four layers. Each layer removes a part of the problem.

| Layer | What it does | Needs translation? |
| --- | --- | --- |
| **A. UI localisation** | The Hub shows its own text in the user's language, with local date, number and `₹` formats and readable Indic fonts. | No. A human translates the string catalog once. |
| **B. Language-neutral structure** | Categories, units, areas and (in M8) commitment kinds are **codes**. Each code has a label per language. | No. Two people who search, filter and compare by code need no translation. |
| **C. Language-tagged free text** | Every record with free text says which language the text is in. The author may add their own signed translations. | Only by the author, by choice. |
| **D. Machine translation** | A pluggable engine translates free text for the reader, on the reader's own node. | Yes, but only for display. Not built in v1. |

Most cross-language trade needs only layers A and B. The buyer searches by category code and area. The listing's price, slot, unit and payment terms are structured fields. Each party reads them in their own language. Free text (title, summary, chat) is the only part that needs C or D.

## Scope and non-goals

- In scope:
  - A string catalog for the Hub, with English and Hindi. Hindi proves the design works for an Indic script.
  - Local formats in the Hub: dates, times, numbers with Indian grouping, and money with the currency sign (`₹`).
  - A UI language setting in the Hub. It is a local preference, not signed.
  - A category taxonomy: codes with labels in English and Hindi. The process to add a code (see [Open questions](#open-questions)).
  - Units of measure as codes, with labels.
  - A language tag on every signed record type that has free text today: `profile`, `listing`, `request`, `quote`. And on `opinion` when M8 adds it.
  - Optional translations signed by the author, on the same records.
  - `languages` on the profile: an ordered list of language tags the person speaks. It replaces `locale`.
  - Optional language tags on chat messages, up to 3 per message, for messages that mix languages.
  - Names in any script: contact names, display names and shop names, with search keys so a name typed in one script finds the same name in another.
  - Search with SQLite FTS5 over search keys, so text search works in every script and across scripts by transliteration.
  - Attribute definitions in the taxonomy (used by the [shop](../roym-shop/change.md) change).
  - Widget and extension labels from the string catalog (see [Roym extensions](../roym-extensions/change.md)).
  - A fixed list of translation hook points (see [Translation hook points](#translation-hook-points)). All of them do nothing in v1.
  - A new substrate host interface for machine translation, with one implementation that always answers "unavailable". The Hub hides the translate action when no engine is available.
  - The agreement records which language each party viewed it in.
- Not in scope:
  - A real translation engine. It comes with or after M9A (local inference).
  - Voice input, voice output, speech-to-text.
  - Right-to-left scripts. Urdu (`ur`) is right-to-left. The Hub layout is not checked for it in this change. Urdu is recorded as known future work.
  - String catalogs for languages other than English and Hindi. Adding one later is a data change only (see ML-2).
  - Translating the taxonomy into every Indian language. This change ships English and Hindi labels.
  - Localised error text from the substrate or from `roymctl`. Only the Hub is localised.

## Acceptance criteria

| ID | Criterion | Test |
| --- | --- | --- |
| **UI localisation** | | |
| **ML-1** | Every user-visible string in the Hub comes from the string catalog. A check fails the UI build when a string literal is set as visible text outside the catalog. | `crates/roym_web/ui/src/i18n/visible-text.test.ts` ("sets no visible text outside the string catalog", and one case for each rule of the check; `npm run build` runs it); `crates/roym_web/ui/src/i18n/hindi-screens.test.ts` (each screen drawn in Hindi has no English word left, and a raw code or an English screen makes the sweep fail); `crates/roym_web/ui/src/i18n/catalog.test.ts` (every Hindi message has a Devanagari letter) |
| **ML-2** | Adding a new language needs only a new catalog file and taxonomy labels. No code change. A missing message in that language falls back to English, never to a raw message id. | `crates/roym_web/ui/src/i18n/i18n.test.ts` ("falls back to English for a message the language lacks"); `crates/roym_web/ui/src/i18n/catalog.test.ts` (file names are canonical tags; every used id is in `en.ftl`; `hi.ftl` has the ids of `en.ftl`; taxonomy label files match base.json and have Devanagari letters in Hindi); `crates/roym_web/ui/src/taxonomy/taxonomy.test.ts` ("falls back to English when a language lacks taxonomy labels") |
| **ML-3** | A user switches the Hub language between English and Hindi. The choice survives a reload. The first choice comes from the browser's preferred languages. | `crates/roym_web/ui/src/i18n/i18n.test.ts` (`pickLanguage`, the stored choice); `crates/roym_web/ui/src/i18n/picker.test.ts`; `crates/substrate/tests/e2e/tests/roym-hub.spec.ts` ("the Hub opens in Hindi with no choice made", browser set to `hi-IN`); story 40 `crates/substrate/tests/e2e/demo/40-roym-languages.spec.ts` ("Roym languages story: Alice reads her Hub in Hindi, and it stays Hindi") |
| **ML-4** | Dates, times and numbers use the Hub language's format. ₹1,00,000.50 shows with Indian digit grouping and the `₹` sign in both English and Hindi. | `crates/roym_web/ui/src/i18n/format.test.ts`; `crates/roym_web/ui/src/money.test.ts` ("groups rupees the Indian way in English and in Hindi"); story 40 `crates/substrate/tests/e2e/demo/40-roym-languages.spec.ts` ("Roym languages story: Alice, in Hindi, finds an English listing and accepts a quote from its owner": the quote total `₹1,00,000.50` in a Hindi Hub, from real records) |
| **ML-5** | The Hub sets `lang` on the page, and on each block of user text to that text's language tag, so the browser picks a correct font and screen readers read it in the right language. | Page `lang`: `crates/roym_web/ui/src/i18n/i18n.test.ts` ("sets the page language and the format locale"); record text: `crates/roym_web/ui/src/records/record_text.test.ts` ("with one version: no note, no button, lang set", "with multiple versions: displays best version, note and switch button"), `crates/roym_web/ui/src/screens/directory.test.ts`, `crates/roym_web/ui/src/cards/templates/templates.test.ts`, `crates/substrate/tests/e2e/tests/roym-hub.spec.ts` ("an English reader sees the author's English title of a Hindi listing and can open the original"), story 40 `crates/substrate/tests/e2e/demo/40-roym-languages.spec.ts` |
| **ML-6** | The Hub shows service errors by error code from the catalog. It does not show English error text from a service to a Hindi user, except as an extra detail line. | `crates/roym_web/ui/src/i18n/errors.test.ts` (including a `HubError`, a browser error, a thrown string and an `RpcError` with no message); `crates/roym_web/ui/src/rpc.test.ts`; `crates/roym_web/ui/src/session/login.test.ts` (a failed sign-in in Hindi); the editor error table in `crates/roym_web/ui/src/listings/editor.test.ts` |
| **Language-neutral structure** | | |
| **ML-7** | A listing's categories are codes from the taxonomy. The Hub shows each code's label in the reader's language. A code with no label in that language shows its English label. A code not in the taxonomy shows as the code itself. | `crates/roym_web/ui/src/taxonomy/taxonomy.test.ts` ("shows English labels, and in Hindi different text with a Devanagari letter", "falls back to English when a language lacks taxonomy labels", "shows unknown codes as they came, for each of the five label functions", which holds the `constructor` cases); `crates/roym_web/ui/src/taxonomy/category_picker.test.ts`; `crates/roym_web/ui/src/i18n/hindi-screens.test.ts` (each picker and each shown category in Hindi); `crates/roym_web/ui/src/screens/directory.test.ts`, `crates/roym_web/ui/src/cards/templates/templates.test.ts` and `crates/roym_web/ui/src/screens/synorg_members.test.ts`; story 40 `crates/substrate/tests/e2e/demo/40-roym-languages.spec.ts` ("Roym languages story: Alice, in Hindi, finds an English listing and accepts a quote from its owner": a Hindi reader finds another node's English listing by the Hindi label of its category, and the hit shows the category in Hindi) |
| **ML-8** | A Hindi-language Hub user and an English-language Hub user search with the same category code and get the same results. | `crates/roym_web/ui/src/screens/directory.test.ts` ("a category search sends the same query in English and in Hindi"); `crates/substrate/tests/e2e/tests/roym-hub.spec.ts` ("a category search finds the same listings in English and in Hindi"); story 40 `crates/substrate/tests/e2e/demo/40-roym-languages.spec.ts` ("Roym languages story: Alice, in Hindi, finds an English listing and accepts a quote from its owner": the Hindi search finds the listing of another node) |
| **ML-9** | A product listing's unit is a code from a unit list. The Hub shows its label in the reader's language. | `crates/roym_web/ui/src/screens/listings.test.ts` ("unit list starts at piece and has one option per unit with its label", in the active language); `crates/roym_web/ui/src/taxonomy/taxonomy.test.ts` ("shows English labels, and in Hindi different text with a Devanagari letter"); `crates/roym_web/ui/src/i18n/hindi-screens.test.ts` ("the listing screen, in Hindi": the editor with its unit list); `crates/roym_core/src/intent/tests.rs` (`unit_code_rules`). A reader's view of another node's product unit (M08D): `crates/roym_web/ui/src/shop/offering_page.test.ts` ("shows labels, an unknown value, a wrongly typed value and the unit") and `crates/roym_web/ui/src/screens/directory_hit.test.ts` ("a hit shows its price and product unit"), see Deviations |
| **Language-tagged free text** | | |
| **ML-10** | `profile`, `listing`, `request` and `quote` each carry a `lang` field. The signer must set it. A record with a missing, malformed or non-canonical tag fails validation. | `crates/text_lang/src/tests.rs` (the S0 table, `tag_table_malformed_inputs`, `parse_canonical_enforces_exact_form`, `serde_round_trip_and_canonical_enforcement`); `crates/roym_core/src/person.rs` (`profile_payload_deserialization_requires_canonical_lang`, `payload_with_locale_and_no_lang_fails_deserialization`), `crates/roym_core/src/listing/tests.rs` (`payload_deserialization_requires_canonical_lang`), `crates/roym_core/src/transaction/tests/lang.rs` (`request_verify_refuses_missing_malformed_and_non_canonical_lang`, `quote_verify_refuses_missing_malformed_and_non_canonical_terms_lang`), `crates/roym_web/tests/method_contract/contract.rs` (`invalid_language_tags_in_record_set_methods_are_rejected`), `apps/roymctl/src/commands/roym/transaction.rs` (`build_request_params_validates_lang`, `build_quote_params_validates_lang`) |
| **ML-11** | The author can add up to a fixed number of translations of the free-text fields, inside the same signed record. Each translation has its own language tag and is shown as "translated by the author". | `crates/roym_core/src/listing/tests.rs` (`listing_translation_rules`), `crates/roym_core/src/transaction/tests/lang.rs` (`request_translation_validation`, `quote_translation_count_and_tags`, `quote_translation_field_validation`), `crates/roym_core/src/person.rs` (`profile_translations_validation`), `crates/roym_web/ui/src/records/record_text.test.ts`, `crates/roym_web/ui/src/listings/editor.test.ts`, `crates/substrate/tests/e2e/tests/roym-hub.spec.ts`, story 40 `crates/substrate/tests/e2e/demo/40-roym-languages.spec.ts` |
| **ML-12** | The Hub shows the version of a record's text that best matches the reader's languages: the original, or an author translation. It always shows which one it shows, and the reader can always open the original. | `crates/roym_web/ui/src/records/record_text.test.ts` (`bestVersion` table, note and button tests); `crates/substrate/tests/e2e/tests/roym-hub.spec.ts` ("an English reader sees the author's English title of a Hindi listing and can open the original") |
| **ML-13** | A profile carries `languages`, an ordered list of language tags. `locale` is removed. | `crates/roym_core/src/person.rs` (`profile_languages_validation`, `payload_with_locale_and_no_lang_fails_deserialization`), `crates/roym_web/tests/method_contract/contract.rs` (`invalid_language_tags_in_record_set_methods_are_rejected`), `crates/roym_web/ui/src/screens/profile.test.ts` (list editor, max 8, reordering, preservation of `about` and `translations`) |
| **ML-14** | A chat message may carry up to 3 language tags, main language first. A message without one is shown as "language not stated". | `crates/text_lang/src/tests.rs` (`check_tag_list_enforces_count_and_uniqueness`, `parse_message_languages_validates_tags_and_list`), `crates/conversation/src/envelope.rs` (`payload_with_languages_verifies_and_detects_tampering`, `put_and_take_languages_roundtrip_and_safety`), `crates/conversation/src/dag.rs` (`encode_and_decode_body_roundtrip_and_safety`), `crates/conversation/src/host_impl/tests.rs` (`send_with_valid_languages_is_stored_and_returned_by_get_and_history`, `send_with_invalid_languages_is_refused_with_invalid_argument_and_stores_nothing`), `crates/conversation/src/transport/tests/delivery.rs` (`direct_message_with_languages_is_stored_and_non_canonical_is_refused`), `crates/conversation/src/group/tests/languages.rs` (`group_message_with_languages_is_stored_in_db_and_read_back`, `group_message_with_non_canonical_language_tag_is_refused_and_not_stored`, `host_send_group_with_languages_is_stored_and_returned_by_history`), `crates/conversation/src/store/tests/backup_roundtrip.rs` (`backup_roundtrip_preserves_language_tags_and_rejects_non_canonical`), `crates/roym_web/tests/method_contract/contract.rs` (`conversation_send_languages_contract`), `crates/roym_web/tests/dual_build_parity/conversation.rs` (`scenario_53_conversation_send_is_never_optimistic_parity`), `crates/roym_web/tests/dual_build_parity/group.rs` (`scenario_210_group_message_with_languages_parity`), `crates/roym_web/ui/src/chat/message_text.test.ts`, `crates/roym_web/ui/src/screens/messages.test.ts`, `crates/roym_web/ui/src/screens/groups.test.ts`, `crates/roym_web/ui/src/i18n/hindi-screens.test.ts` |
| **Machine translation** | | |
| **ML-15** | A WIT interface for translation exists. Roym services can call it through the host. | Host: `crates/sandbox_wasm/src/host_capabilities/tests/tests_translation.rs` (`targets_are_empty`, `translate_is_unavailable`, `detect_is_unavailable`, `no_op_host_makes_no_call`). Both builds: `crates/app_host_native/tests/dual_build_parity/translation.rs` (`translation_answers_unavailable_on_both_builds`). `web`: `crates/roym_core/src/router.rs` (`web_routes_do_not_overlap_sibling_routes`, `translation_methods_need_the_owner`); `crates/roym_web/tests/dual_build_parity/translation.rs` (`scenario_236_translation_methods_parity`, `translation_methods_need_a_signed_in_owner`); `crates/roym_web/tests/method_contract/contract.rs` (`web_answers_three_typed_methods_of_its_own`) and `shapes_directory.rs` (`translation_targets_shape`). The four refusals and the call loop: `crates/roym_web/src/app/translation/tests.rs` (`each_refusal_has_its_documented_code_message_and_data`, `the_first_refusal_stops_the_loop_and_is_the_answer`). Not served on the local `invoke` path: `crates/roym_web/tests/dual_build_parity/translation.rs` (`translation_methods_are_not_served_on_the_internal_invoke_path`) |
| **ML-16** | The v1 host implementation answers "unavailable" to every call. With it, the Hub shows no translate action anywhere. | The host tests of ML-15; `crates/roym_web/ui/src/translation/translation.test.ts` ("a node that does not answer in time leaves no targets", "an older node that does not know the method leaves no targets", `startTranslation`); each hook point has a "node with no engine" case that checks no action is drawn and no `translation.translate` call is made: `crates/roym_web/ui/src/records/record_text.test.ts` ("a node with no engine draws no translate action and makes no call"), `crates/roym_web/ui/src/chat/message_text.test.ts`, `crates/roym_web/ui/src/cards/templates/templates.test.ts`, `crates/roym_web/ui/src/screens/directory_translate.test.ts`, `crates/roym_web/ui/src/screens/messages_translate.test.ts`, `crates/roym_web/ui/src/screens/groups.test.ts`; `crates/substrate/tests/e2e/tests/roym-hub.spec.ts` ("the search box offers no translation with a v1 node": the answer `{"targets": []}` and no language choice or translate button in the search box; the record and chat hook points are covered by the unit tests named above) |
| **ML-17** | No code path sends a chat message, a record or any user text to a remote host for translation unless the node owner has configured a remote engine by name. v1 has no such configuration. | `crates/sandbox_wasm/src/host_capabilities/tests/tests_translation.rs` (`no_op_host_makes_no_call`: the answers need no proxy, no network and no state). v1 has no engine and no configuration key that names one. The rule for a later remote engine is in [ADR-0029](../../../decisions/0029-machine-translation-host-interface.md) |
| **Agreements** | | |
| **ML-18** | Each party's signed acceptance of an agreement records the language tag of the text it viewed, and whether that text was a machine translation. | `crates/roym_core/src/transaction/tests/viewed.rs` (`receipt_requires_viewed_fields`, `receipt_refuses_non_canonical_viewed_lang`, `receipt_refuses_mt_of_the_original`, `halves_differing_in_viewed_fields_still_agree`, `verify_round_trips_viewed_fields`); `crates/roym_web/tests/dual_build_parity/agreement_lang.rs` (`scenario_237_accept_records_what_was_viewed_parity` for the native build, `author_countersigns_the_original_when_the_peer_read_a_translation`); `crates/roym_web/tests/method_contract/contract.rs` (`agreement_accept_viewed_fields_contract`); two nodes in Rust: `crates/substrate/tests/roym_transaction_e2e.rs` (`accepting_an_author_translation_is_signed_and_the_pair_completes`); Hub: `crates/roym_web/ui/src/screens/messages_translate.test.ts` ("Accept says what the person read"); two nodes in a browser, in the WASM build that the demo nodes deploy: story 40 `crates/substrate/tests/e2e/demo/40-roym-languages.spec.ts` ("Roym languages story: Alice, in Hindi, finds an English listing and accepts a quote from its owner": Alice's signed half, read back through `agreement.verify`, says `viewed_lang` is `en` and `viewed_via_mt` is false, and the pair is `complete` on both nodes) |
| **ML-19** | Before a party accepts an agreement whose free text it viewed through machine translation, the Hub shows a warning that the original, in the named language, is what binds. | `crates/roym_web/ui/src/screens/messages_translate.test.ts` ("Accept after a machine translation": warns first, cancel, asks twice, unavailable engine); `crates/roym_web/ui/src/cards/templates/templates.test.ts` ("a machine version of a quote says the original binds"); `crates/roym_web/ui/src/i18n/hindi-screens.test.ts` ("draws the translate action, the machine note and the warning before acceptance") |
| **Search** | | |
| **ML-20** | Text search finds a listing by a word of its title in Devanagari, and in Tamil script. | Storage half: `crates/data_db/src/sqlite/text_index/tests/search.rs` (`search_finds_devanagari_and_tamil_words`, `search_matches_nfc_equivalent_forms`); dual-build parity `both_builds_text_search_round_trip` in `crates/app_host_native/tests/dual_build_parity/data_layer.rs`; Directory half: `crates/roym_web/tests/dual_build_parity/search_scripts.rs` (`scenario_231_directory_finds_titles_in_every_script_parity`, `scenario_232_directory_accepts_a_query_in_any_script_parity`); `crates/text_lang/src/search_key/tests/` table tests |
| **ML-29** | A query word of 1 or 2 characters (after folding) is matched as a whole word or a word prefix through a second index, not through the trigram index. A query made only of such words still returns results, and never runs a full table scan. | Storage half: `crates/data_db/src/sqlite/text_index/tests/search.rs` (`short_terms_match_words_and_word_prefixes`, `search_plan_never_scans_the_collection`; `search_plan_never_scans_the_collection` verifies 150 rows where SQLite avoids scans with and without `ANALYZE`); sqlite tokenizer checks in `crates/data_db/src/sqlite/text_index/tests/sqlite_build.rs`; Chat half: `crates/conversation/src/store/tests/search_keys.rs` (`short_terms_use_the_word_table_and_never_scan`); `crates/roym_web/tests/dual_build_parity/search_scripts.rs` (`scenario_235_chat_search_short_and_cross_script_parity`, `scenario_231_directory_finds_titles_in_every_script_parity`) |
| **Mixed languages and scripts** | | |
| **ML-21** | A search for `nal wala` (Latin letters) finds a listing titled `नल वाला`, and a search for `नल वाला` finds a listing tagged `hi-Latn` with the title `nal wala`. | `crates/text_lang/src/search_key/tests/spelling.rs` (`required_spelling_rows_meet`); `crates/roym_web/tests/dual_build_parity/search_scripts.rs` (`scenario_231_directory_finds_titles_in_every_script_parity`); `crates/data_db/src/sqlite/text_index/tests/search.rs` (`search_finds_across_scripts`); Latin letters to a Devanagari title: story 40 `crates/substrate/tests/e2e/demo/40-roym-languages.spec.ts` ("Roym languages story: Alice reads her Hub in Hindi, and it stays Hindi"); both directions: `crates/substrate/tests/e2e/tests/roym-hub.spec.ts` ("a Latin search finds a Devanagari listing, and the other way") |
| **ML-22** | Common spelling variants in Latin letters match each other (for example `naal waala` and `nalwala` match `nal wala`). The folding rules are a fixed table, tested with real samples. | `crates/text_lang/src/search_key/tests/spelling.rs` (`spelling_rows_match_the_owner_decisions`, `required_spelling_rows_meet`); `crates/text_lang/src/search_key/tests/fold.rs` (`fold_rules_table`, `fold_reaches_a_fixed_point`) |
| **ML-23** | A contact, display name or shop name in any script is stored as written. Contact search finds `राम` with `ram`, and `Ram` with `राम`. | `crates/roym_web/tests/dual_build_parity/search_scripts.rs` (`scenario_234_contacts_list_text_finds_names_across_scripts_parity`: a decomposed name is stored and read back as written); `crates/roym_web/tests/method_contract/contract.rs` (`contacts_list_text_parameter_contract`); `crates/substrate/tests/e2e/tests/roym-hub.spec.ts` ("contact search finds a name in another script"). A shop name (M08D), see Deviations: `crates/roym_web/tests/dual_build_parity/search_scripts.rs` (`scenario_316_directory_finds_an_offering_by_its_shop_name_in_another_script_parity`: a storefront whose name contains the precomposed `\u{0958}` travels with an offering's publish, a search for `ram qirana` finds the offering, and `storefront.get` and the directory's `shop_name` answer the name's exact bytes; `scenario_317_publish_to_source_sends_the_shop_name_parity`: `directory.publish-to-source` saves a Devanagari name at the source and a Latin search finds it; `scenario_318_publish_to_source_with_no_storefront_sends_none_parity`: with no storefront saved, the publish succeeds and the source keeps no name). Hub: story 70 names the shop in Devanagari, publishes the offering again, and a search for `bob ke kurte` finds it |
| **ML-24** | The Hub sorts names with the browser's collation for the UI language. Names in other scripts are grouped by script, not mixed by byte order. | `crates/roym_web/ui/src/names.test.ts`; `crates/roym_web/ui/src/screens/contacts.test.ts` ("lists Latin names first in an English Hub", "lists Devanagari names first in a Hindi Hub"); `crates/roym_web/ui/src/screens/groups.test.ts` ("draws group members in sortByName order"); `crates/substrate/tests/e2e/tests/roym-hub.spec.ts` ("contact search finds a name in another script") |
| **ML-25** | A message that mixes Hindi and English words keeps its text as written. Its tags list both languages. The Hub sets `lang` from the first tag. | `crates/conversation/src/host_impl/tests.rs` (`send_with_valid_languages_is_stored_and_returned_by_get_and_history`), `crates/conversation/src/group/tests/languages.rs` (`host_send_group_with_languages_is_stored_and_returned_by_history`), `crates/substrate/tests/roym_conversation_e2e.rs` (`roym_conversation_survives_restarts_blocks_and_round_trips`), `crates/roym_web/tests/dual_build_parity/conversation.rs` (`scenario_53_conversation_send_is_never_optimistic_parity`), `crates/roym_web/ui/src/chat/message_text.test.ts` (`['hi', 'en']: body span has lang='hi' and text byte for byte; no note`), `crates/substrate/tests/e2e/tests/roym-hub.spec.ts` (`messages tab: a message in two languages keeps its text and has its main language`), story 40 `crates/substrate/tests/e2e/demo/40-roym-languages.spec.ts` |
| **Translation hook points** | | |
| **ML-26** | Each hook point in [Translation hook points](#translation-hook-points) calls the translation interface. With the v1 implementation, each call returns `unavailable`, and the flow continues with the original text. A test covers every hook point. | Four hook points (see Deviations). Each has a node-with-no-engine case that checks no action is drawn and no call is made. Search box and listing hit: `crates/roym_web/ui/src/screens/exchanges_translate.test.ts` (no-engine, exact-params and `unavailable` cases for each; renamed from `directory_translate.test.ts`). Record text: `crates/roym_web/ui/src/records/record_text.test.ts` (all three cases). Chat message: `crates/roym_web/ui/src/chat/message_text.test.ts` (all three cases). Request and quote cards: `crates/roym_web/ui/src/cards/templates/templates.test.ts` (no-engine and exact-params cases; no `unavailable` case). Chat and group screens: `crates/roym_web/ui/src/screens/messages_translate.test.ts` and `crates/roym_web/ui/src/screens/groups.test.ts` (no-engine case). Agreement review: `crates/roym_web/ui/src/screens/messages_translate.test.ts` ("Accept after a machine translation", which includes an engine that is unavailable). The `unavailable` cases use a stub engine that answers `-32020`. Widget answer: `crates/roym_web/ui/src/widgets/generic.test.ts` ("the widget-answer translate action"). Offering and storefront display (M08D): `crates/roym_web/ui/src/shop/hook_points.test.ts` (four cases for each). Want display (M08F F2): `crates/roym_web/ui/src/shop/hook_points.test.ts` ("the want display hook point": four cases, exact signed params and the Hindi label), `crates/roym_web/ui/src/chat/record_forward.test.ts` (a verified forwarded want is drawn through the same hook point). Opinion (M08G G2): `crates/roym_web/ui/src/shop/hook_points.test.ts` ("the opinion display hook point": four cases, exact signed params and the Hindi label) |
| **ML-27** | A translate action appears in the Hub only at a hook point, and only when `supported-targets` is not empty. | The tests of ML-26 (no action with an empty list; the action only where the list holds a language the reader reads and the text is not already in); `crates/roym_web/ui/src/translation/translation.test.ts` (`targetFor`); `crates/roym_web/ui/src/i18n/hindi-screens.test.ts` ("translation, in Hindi": each action and label drawn in Hindi) |
| **Extension and taxonomy labels** | | |
| **ML-28** | Taxonomy attribute names and choice values, widget labels and extension step names come from the string catalog and show in the reader's language, with the English label as fallback. | Taxonomy attributes and choices: `crates/roym_web/ui/src/taxonomy/taxonomy.test.ts` (the label, fallback and unknown-code cases of ML-7 cover attribute and choice labels too), `crates/roym_core/src/taxonomy/tests.rs` (the attribute checks). Extension field and choice labels: `crates/roym_web/ui/src/cards/fields.test.ts`, `crates/roym_web/ui/src/i18n/catalog.test.ts` ("the extension messages"), `crates/roym_web/ui/src/i18n/hindi-screens.test.ts` ("draws the quote card with a slot's reference codes and an unknown extension's data"). Extension step names: `crates/roym_web/ui/src/cards/templates/templates.test.ts` ("renderStep": a known step is named from the catalog, an unknown one is drawn as it came), `crates/roym_web/ui/src/i18n/hindi-screens.test.ts` ("draws a step card with its name in Hindi, and an unknown extension's step as it came"), and the catalog test above, which covers the step name ids. Widget labels and messages: `crates/roym_web/ui/src/widgets/poll.test.ts`, `crates/roym_web/ui/src/widgets/generic.test.ts`, `crates/roym_web/ui/src/widgets/render.test.ts`, `crates/roym_web/ui/src/i18n/hindi-screens.test.ts` ("draws a poll in Hindi"). See Deviations |

## Design

### Rules for every layer

1. **The signed original always wins.** A record means what its author signed, in the language its author tagged. A translation by software is for display only. It is labelled. It is never signed as the author's words.
2. **Translation runs on the reader's own node.** Chat is end-to-end encrypted. Roym never sends user content to a server for translation by default. A remote engine is allowed only if the node owner chooses it by name, and its output is labelled with that name.
3. **Structure before text.** If a field can be a code, it is a code. Codes are never translated. Only their labels are.
4. **No migrations.** The product is not released. Records change in place. Every signed record already has an explicit `version`. This change keeps `version` at 1 for each record type it changes, as earlier unreleased changes did. The project-wide position is no migration before release ([ADR-0018](../../../decisions/0018-service-record-visibility.md) section 5).

### A. UI localisation

**String catalog.** One catalog file per language under `crates/roym_web/ui/src/i18n/`. Each message has a stable id. The Hub looks up every visible string by id. The recommended format is [Fluent](https://projectfluent.org/) (see [Which catalog format](#which-catalog-format)).

**Language choice.** The Hub keeps the user's UI language as a local preference. The first value comes from `navigator.languages`, matched against the catalogs the build ships. The UI language is a device setting. It is separate from the profile's `languages` list, which tells other people what the person speaks.

**Formats.** All formatting goes through the browser's `Intl` API with the Hub language:

- Dates and times: `Intl.DateTimeFormat`. Replace every `toLocaleString()` call with no locale.
- Numbers: `Intl.NumberFormat`. For `en-IN` and `hi-IN` this gives Indian grouping (`1,00,000`). `unverified` in every target browser.
- Money: keep `formatMinor` as the one place that turns minor units into text. Change its output to `Intl.NumberFormat` with `style: "currency"`. Amounts stay integer minor units on the wire.
- Digits: Latin digits (`0-9`) by default in every language. Native digits (for example Devanagari `०-९`) are a later user option.

**Fonts.** Today the Hub uses `font-family: system-ui, -apple-system, sans-serif` (`style.css:2`). Android, iOS, macOS and Windows ship fonts for the major Indic scripts (`unverified` for older Android versions). The first step uses system fonts and the correct `lang` attribute (ML-5). A bundled web font is added only if a test device shows broken shaping. See [Open questions](#open-questions).

**Errors.** Services return English error text. The Hub maps known error codes to catalog messages (ML-6). 22 places in the Hub read `.message` from an error today. Each one is checked.

**Decided 2026-11-06, how the Hub does it** (the mechanism):

- **Files and loading.** `src/i18n/en.ftl` is imported with `?raw` into the main script and is always there, as the fallback. Every other `src/i18n/<tag>.ftl` is found with `import.meta.glob` and is its own script file, loaded only when that language is chosen. A new file is a new language, with no code change (ML-2). The file name is the language tag in canonical form (`new Intl.Locale(name).toString()` equals the name, not `und`). A catalog test checks this.
- **Bundles.** One `FluentBundle` for English and one for the active language, both made with `useIsolating: false`. The Hub has no right-to-left language yet, and the isolation marks would sit in every copied amount. The backlog records that they must come back with Urdu.
- **`t(id, args)`.** The English bundle is built when the module loads, so `t()` works in unit tests and before `initLanguage()` ends. It reads the active bundle, then English. It never throws. For an id that English lacks, it returns the id and calls `console.error`. Codes, ids and years are passed as strings, because Fluent groups the digits of a number argument. Fluent removes a space at the start or end of a message, so a label is followed by its value through `labelled()` in `dom.ts`, and a separator that keeps its spaces is written `{ " - " }`. An id kept in a table is a `messageId("…")` in a `Map` and is read with `lookupText()`; every other `t()` call has a literal id, and a catalog test checks that by parsing the source.
- **Format locale.** The catalog tag with region `IN` added when the tag has no region, and Latin digits (`hi-IN-u-nu-latn`). A tag that names a region keeps it (`pt-BR-u-nu-latn`). This meets ML-4 in every browser, for example an `en-US` one.
- **Formats** (`src/i18n/format.ts`). `formatNumber`, `formatDateTime` (local time with the zone name), `formatTime`, `formatUtcDate`, `formatAge` (`Intl.RelativeTimeFormat`), and `timeElement`. `formatMinor` stays the one place for money: it builds the exact decimal string from the minor units and gives it to `Intl.NumberFormat` with `style: "currency"`. A code that `Intl` rejects is shown as `<amount> <code>`. On a card, a time that ends a row is a `<time datetime>` element, whose `datetime` the Hub computes from a number. A time inside a sentence is a `$date` variable of one whole message, so a translator can move it.
- **Language choice.** `pickLanguage(stored, preferred, available)`: the stored choice, else the first `navigator.languages` entry whose language and script match a catalog, else English. A failed catalog load keeps English and draws the Hub; `lang` changes only after the load works. The choice is the `localStorage` key `roym-hub-language`. The language list is in the session bar. A choice is saved and the page reloads. When the browser does not keep the choice, the Hub does not reload and shows a one-line note beside the list.
- **Errors.** `errText()` picks the catalog message by JSON-RPC code (a `Map` of ids). The service's own English text is the `$detail` variable: an English message is often just `{ $detail }`, and a Hindi message is a Hindi sentence that ends with `विवरण: { $detail }`. An HTTP failure keeps its status as the code. A `fetch` that fails, or a reply that is not JSON, becomes an `RpcError` with code `0` and its own message.
- **Hindi text.** An agent writes it. The owner reviews `hi.ftl` before the Hub screens slice merges; a comment at the top of the file says so.
- **Pinned English.** The 8 booking sentences and 10 group sentences that the Rust crate also holds are one line each in `en.ftl`. So are the data-use notice, the address-disclosure notice and the two membership notices (`request-data-use-notice`, `quote-address-disclosure-notice`, `membership-no-instant-removal`, `membership-withheld-revocation`). Four Rust tests read `en.ftl` and check the whole `id = text` line; a comment above each line says so. The two delete notes are not read by a Rust test, but a comment above them says they match the note that the conversation service returns.

**Decided 2026-11-06, every screen and the build check:**

- **What moves.** Every string a person can see comes from `t()`: text, labels, placeholders, `title` and `aria-label` values, option labels, help text, empty states, progress and status lines, errors that the Hub makes, and the words for codes. Data does not: a name, a listing title, a DID, a message body, an amount (it goes through `formatMinor`) or a date (it goes through `format.ts`). The English text of a message is the text the code showed before. A sentence that the code built from parts is one message with variables. Improving English wording is not part of this.
- **The check.** `findVisibleText(source, fileName)` in `src/i18n/scan.ts` parses a source file with the TypeScript compiler. Rule 1 reports a string literal (or a fixed part of a template, or either branch of `?:` and `+`, or the right side of `??`, `||` and `&&`) that reaches a place where text is shown: `textContent`, `innerText`, `placeholder`, `title`, `alt`, `ariaLabel` or `label` assigned; `setAttribute` of `aria-label`, `aria-description`, `aria-placeholder`, `title`, `placeholder`, `alt` or `label`; an argument of `append`, `prepend`, `replaceChildren`, `before`, `after`, `replaceWith`, `createTextNode`, `alert`, `confirm` or `prompt`; the text arguments of the Hub helpers `text`, `field`, `labelled`, `input` and `checkbox`; the first argument of `new Option` or of `new …Error`; and a `label`, `text`, `title`, `placeholder` or `hint` key of an object. Rule 2 reports any literal outside a type with two letters and white space between them, unless it is a `console.*` argument, the right side of an assignment to `className` or `rel`, the third argument of `text()` (a class list), or an argument of `classList.add`, `.remove`, `.toggle`, `.replace`, `querySelector`, `querySelectorAll`, `closest` or `matches`. The exemptions are by position, never by the look of the text. There is no comment that turns the check off. The files read are every `src/**/*.ts` except the tests, `src/testing/`, `src/i18n/i18n.ts` and `src/i18n/scan.ts`. `index.html` is not read: its only visible text is the page title, which `main.ts` replaces with `t("hub-title")` at start-up. The check cannot see a single word kept in a variable and drawn later (a backlog row records this).
- **Where the check runs.** `npm run build` is `eslint src/ && tsc && vitest run src/i18n/visible-text.test.ts && vite build`. The Hub unit tests (the `hub-ui` gate) run the same test.
- **Hub-made errors and browser errors.** `HubError` (`src/hub-error.ts`) is a failure whose message the Hub shows as it is, with no wrapper: Hub-made text in the language of the Hub, or a service text that the Hub shows as the detail of its own message. It is not a promise that the message is translated. `MoneyInputError` and `ListingInputError` extend it. `errText` shows a `HubError` as it is, an `RpcError` by its code, and any other error or value as the `$detail` of `error-unexpected` (English is just the detail, Hindi is a Hindi sentence and then `विवरण:` and the detail).
- **Text that is signed.** The data-use notice of a request and the three default quote terms come from the string catalog, and the person signs the text that was shown or left in the field. A Hindi Hub signs Hindi text. English `roymctl` and the English Hub are unchanged. The Rust constants stay the English text, and a test checks that `request-data-use-notice` and `quote-address-disclosure-notice` in `en.ftl` equal them (the membership notices the same way, with the whole `id = text` line). The records carry no language tag until the language-tagged records land.
- **Codes shown as words.** A code (a message state, a listing status, a booking mode, a pricing model, a condition, an address disclosure, a listing block, a report category, kind and status, a credential status, a revocation status) is a `Map` of message ids read with `codeWord` (see "Code words" below). The English word is the code. A code that the table lacks is shown as it came. The option `value`, the class name and `dataset` keep the code. A category code of a credential and a verifier `reason` from the node stay as they came: the category labels are the taxonomy work.
- **One copy of each helper.** The Hub has one `text()`, one `field()`, one `input()` and one `checkbox()`, all in `dom.ts`. A shared fake `/rpc` for screen tests is `src/testing/stub-rpc.ts`.
- **Counts and sentences.** One message per sentence. A value is a variable. A count is a number argument, so a translator can add plural variants and the digits are grouped (1,000 and more). A code, an id or a DID is a string argument. A text that ends in an optional reason or has parts that depend on a value uses a Fluent selector in the same message. A space at the start or end of a label is a separate text node.
- **Sample data is data.** The sample cards of the gallery are `src/cards/samples.json`, so the check needs no exception.
- **The Hindi sweep.** `src/i18n/hindi-screens.test.ts` draws every screen and dialog in Hindi with a fake `/rpc` and fails when a Latin word of two or more letters is left. Values that a person types or another node sends hold the marker `Zq` and are removed. Codes are never marked, so a screen that shows a code as it came fails. The Latin words that may stay are a fixed list in `src/testing/latin-words.ts`, each with a reason; an item matches as a whole word only. A catalog test checks that every Hindi message has a Devanagari letter, except a short named list.
- **Shared messages.** A message is shared between two places only when the English text and the meaning are the same and the sentence is generic: `common-load-failed`, `common-save-failed`, `common-saved`, `common-cancel` and `common-remove`. Every other message has its own id under its screen's prefix, even when the English text is the same as another.
- **Code words.** `codeWord(table, code)` in `src/i18n/i18n.ts` is the one place that reads a table of code words. The only other reader is `errText`, because an error code that the table lacks has a message of its own and is not shown as it came. A code that the table lacks is shown as it came. `select` and `codeOptions` in `dom.ts` build a list of codes.
- **Message ids.** Lower case, `-` between words, the screen's prefix first (`profile-`, `contacts-`, `messages-`, `request-`, `quote-`, `group-`, `listing-`, `directory-`, `membership-`, `synorg-`, `safety-`, `backup-`, `setup-`, `login-`, `common-`, `error-`). Each `.ftl` file is ordered in sections with a `##` heading.
- **Hindi review.** An agent wrote the Hindi text. The owner reads all of `hi.ftl` before the slice merges, with a side-by-side file that marks the messages with legal or safety weight; the first comment of `hi.ftl` then says `# owner review: done <date>`. The owner did this review on 2026-11-07 and asked for no changes.

### B. Language-neutral structure

**Categories.** A category stays a token of `[a-z0-9-]`, as today. The wire shape of `ListingPayload.categories` does not change. What changes is where the tokens come from:

- Roym ships a **base taxonomy**: a data file in `crates/roym_core` with each code and its parent code (for a simple tree). The codes and structure live in the data file. Labels per language live in the Hub's taxonomy label files (`src/i18n/taxonomy/<tag>.ftl`), one per language. M08D adds attribute labels to the same label files.
- The Hub category picker offers taxonomy codes, plus a "use your own code" choice for a well-formed code not in the taxonomy. It shows labels in the user's language, and it searches those labels in the UI language, English, and the code itself.
- `ListingPayload::validate` still accepts any well-formed token. A code outside the base taxonomy is allowed, so a group can use its own codes before they are added. The Hub shows such a code as the raw code (ML-7).
- The same codes are used in `request.categories` and, in M8, in wants.

Rejected: validating categories against the taxonomy inside `validate`. Then every taxonomy change would need a new build on every node before old nodes could read new listings.

**Decided 2026-11-07, the base taxonomy:**

- **Data file and parser.** The base taxonomy is `crates/roym_core/taxonomy/base.json`, parsed and validated by `roym_core::taxonomy`. It holds 105 categories (14 groups, 91 children), 17 units, 6 payment methods, and 6 attributes across 12 categories with 16 choices.
- **Hierarchy.** Two levels: groups (no parent) and leaf categories (parent). Only leaf categories can be picked; groups serve as headings. Search by group came with M08D: a category group finds its children.
- **Labels and joined loader.** Kept in `src/i18n/taxonomy/<tag>.ftl` (English and Hindi), with IDs following `taxonomy-category-<code-word>`, `taxonomy-unit-<code-word>`, `taxonomy-method-<code-word>`, `taxonomy-attribute-<code-word>`, and `taxonomy-choice-<attribute-word>_<choice-word>`. The loader starts catalog and taxonomy loads together with `Promise.all` and joins them when present (D-B2-4). `taxonomyMessageIds()` ensures complete coverage between the data file and label catalogs. M08D adds attribute labels to the same label files.
- **Vite JSON import.** The Hub reads `base.json` through a Vite JSON import. There is no `web` RPC method for the base taxonomy (Q2, D-B2-5).
- **Code rules across services.** Listing `product.unit`, listing `payment.methods`, quote `terms.payment_methods`, payment acknowledgement `method`, and SynOrg settings `categories` all enforce lowercase `[a-z0-9-]`. The five checks return typed error variants mapped to JSON-RPC `-32602` Invalid Params (D-B2-10).
- **Hub pickers.** A shared category picker component is used across the listing editor, request form, directory search, and SynOrg settings. It offers taxonomy categories and an own-code option for well-formed custom codes. Filter searches the UI language, English, and the code itself.
- **Shown labels.** Cards, directory search hits, and SynOrg credential displays show labels for taxonomy codes, falling back to the raw code for unknown or own codes.
- **Owner review.** The initial Hindi taxonomy labels require owner review before merge (D-B2-12). The owner completed this review on 2026-11-08 with no changes; `taxonomy/hi.ftl` says `# owner review: done 2026-11-08`, and `taxonomy-review.md` was deleted.

**Units.** `ProductDetail.unit` is a free string today (`crates/roym_core/src/listing.rs:104`, up to 32 bytes). It becomes a code (any well-formed code; the Hub offers the base unit list from `crates/roym_core`, for example `kg`, `g`, `l`, `ml`, `piece`, `dozen`, `hour`). Each code has labels per language. Using [UN/CEFACT Recommendation 20](https://unece.org/trade/uncefact/cl-recommendations) codes was considered. They are hard to read in records (`KGM`, `H87`), and Roym needs only a few units. Roym keeps its own short codes.

**Areas.** Geometric areas (`Bbox`, `Circle`) are already language-neutral. `Area::Named` has a free `label` and an optional `code` (`crates/roym_core/src/area.rs:29`). The label is free text in the record's language. The `code` is how a named area becomes language-neutral (for example an Indian PIN code). Which code system to use is not decided here.

**Payment methods.** `PaymentTerms.methods` holds short free strings today (`listing.rs:88`). They become codes (for example `upi`, `cash`, `bank-transfer`) with labels, the same way as units.

**Commitment kinds and extension fields** (M8). The Value Exchange adds resource kinds and commitment kinds. Roym extensions add schema fields, step types and widgets. Each of these is a code with catalog labels, never free text. This change states the rule. The deal core (M08C) and the extensions follow it.

**Attributes.** The taxonomy also defines attributes per category, for the [shop](../roym-shop/change.md) change. A choice attribute's values are codes with labels, like categories.

### C. Language-tagged free text

**One tag per record.** Each record type with free text gets a required field:

```text
lang: string   // BCP 47 tag of all free text in this record, e.g. "hi", "ta", "hi-Latn"
```

One tag covers every free-text field in the record. A person writes one record in one language. A tag per field was rejected: it adds a field to every string, and mixed-language records are rare. A record that mixes languages is tagged with its main language.

Free-text fields, by record, today:

| Record | Free-text fields |
| --- | --- |
| `profile` | `display_name`, `about` |
| `listing` | `title`, `summary`, `service.includes`, `service.excludes`, `service.prerequisites`, `Area::Named.label`, `payment.payee` |
| `request` | `description`, `data_use_notice` |
| `quote` | `terms.scope`, `terms.cancellation_terms`, `terms.refund_terms`, `terms.dispute_path`, `location.address` |
| `opinion` (M8) | its text fields |

Names (`display_name`, `payee`) and addresses are not translated. They are covered by the tag so the Hub can mark the text with the right `lang` (ML-5).

**Author translations.** A record may carry `translations`: a short list. Each entry has its own `lang` and the same translatable fields as the record (for a listing: `title` and `summary`). The author signs them with the record. The Hub shows them as "translated by the author". The original `lang` text still binds. The maximum number of entries is set in the plan (a small number such as 4, to keep record size bounded, as other limits in `listing.rs` do).

**Tag validation.** The Rust side is the new crate `syneroym-text-lang` (see `## Deviations`). It checks that each tag is a well-formed BCP 47 tag in canonical syntax form: fixed letter case and order (`hi-Latn`). A tag that is not in canonical form (`HI-latn`) is refused with `-32602`. It uses `icu_locale_core` 2.4.0 from the ICU4X project, with `default-features = false, features = ["alloc"]`. The parse functions need `alloc`. No other feature is needed (no `serde`, `zerovec` or `databake`). Decided 2026-11-05: the node does not use the CLDR form, where old codes are replaced by new ones (`iw` becomes `he`). That form needs the larger `icu_locale` crate and its CLDR data, and the cost would land in every Roym guest.

Checked: `icu_locale_core` builds for `wasm32-wasip2` and runs in `wasmtime`. It has no C code. Its normal dependencies are `litemap`, `tinystr` and `writeable`, and the `displaydoc` proc-macro. It adds about 17 KB to a test component built with the workspace release profile. The underscore form `hi_IN` is refused. The Hub uses `Intl.Locale` to parse tags. The same 15 inputs went through both parsers:

| Input | `icu_locale_core` | `Intl.Locale` (Node 22) |
| --- | --- | --- |
| `hi`, `HI` | `hi` | `hi` |
| `hi-latn` | `hi-Latn` | `hi-Latn` |
| `hi-Latn-IN`, `ta-IN`, `und`, `hi-Deva`, `zh-hant-tw` (printed `zh-Hant-TW`), `en-u-nu-deva` | syntax form, same as `Intl.Locale` | syntax form |
| `en-us` | `en-US` | `en-US` |
| `iw` | `iw` | `he` |
| `hi_IN`, `x-private`, `toolongsubtag`, empty string | refused | refused |

The only input where the two differ is `iw`: Rust keeps it and `Intl.Locale` turns it into `he`. A record from another node can carry any tag, so the Hub follows two rules:

1. The Hub wraps every `new Intl.Locale(tag)` in `try`/`catch`. A throw means "unknown tag": the Hub shows the raw tag and does no best-match.
2. Language matching in the Hub compares both the stored tag and its `Intl.Locale` form. A stored `iw` then matches a reader whose browser asks for `he`.

The [deferred backlog](../../deferred-backlog.md) records that tags are not CLDR-canonicalised.

**Profile languages.** `ProfilePayload.locale: Option<String>` is replaced by:

```text
languages: Vec<String>   // BCP 47 tags, most preferred first, at most 8 (limit set in the plan)
```

The Hub shows it on the profile ("Speaks Hindi, Marathi"). The Hub may use it to rank author translations and, later, to offer MT.

**Decided 2026-11-09, language-tagged records:**

- **`syneroym-text-lang` crate outside `roym_core`.** Tag parsing and canonical form validation live in a lightweight crate (`syneroym-text-lang`) exposing `LangTag`, `LangTagError`, `MAX_TAG_LEN = 35`, `parse`, and `parse_canonical`, so CLI tools and dependencies can validate tags without linking `roym_core`.
- **`lang` and `translations` locations.** In `ProfilePayload`, `ListingPayload` and `RequestPayload`, `lang` is top-level. In `QuotePayload`, `lang` is in `terms: AgreedTerms` (because all free-text terms in a quote live in `AgreedTerms`), while `translations: Vec<QuoteTranslation>` sits on `QuotePayload`.
- **Translated fields.** Profile translation covers `about` (requires `about` on the profile; `TranslationWithoutAbout` is refused). Request translation covers `description`. Quote translation covers `scope`, `cancellation_terms`, `refund_terms`, and `dispute_path`. Listing translation covers `title` and `summary` only (listing service lists `includes`, `excludes`, `prerequisites` have no author translation; deferred to M08D).
- **Profile `languages` rules.** 0 to 8 BCP 47 tags (`MAX_PROFILE_LANGUAGES = 8`), no duplicates, empty allowed. Refuses duplicates and tags beyond 8. Replaces `locale`.
- **Tag canonical form.** Canonical syntax form is enforced everywhere by `syneroym-text-lang::LangTag`. Non-canonical tags (e.g. `HI-latn`) are refused with JSON-RPC error `-32602` Invalid Params naming the canonical tag.
- **Translation limits.** 0 to 4 author translations per record (`MAX_TRANSLATIONS = 4`). Duplicates and translations matching the primary `lang` are refused.
- **Reader language order and `bestVersion`.** UI language, then `navigator.languages`. Picks the original if it matches any reader language, else the first matching translation, else the original. A record with one version shows no note and no toggle button.
- **Author translations in Hub authoring.** In the Hub, author translations are added in the listing editor only. Requests, quotes and profiles accept translations via API; the profile form preserves stored `about` and `translations` on save.
- **Curated record languages.** The Hub offers `RECORD_LANGUAGES` (13 tags) in the text language select and profile languages list. A record in an unlisted language adds that tag to the select options.
- **Five `-label` messages.** Separate label messages (`terms-scope-label`, `terms-cancellation-label`, `terms-refund-label`, `terms-dispute-label`, `terms-location-address-label`) in Fluent keep labels distinct from translated text values.
- **`roymctl --lang`.** `roym transaction request` and `quote` require `--lang` and validate canonical BCP 47 syntax before building parameters.
- **Dual-build directory hits.** Directory search hits expose `lang` and `translations` across both native and WASM builds.

**Chat messages.** A message is not a signed record. The conversation `message` WIT record has a `content-type` (`crates/wit_interfaces/wit/conversation/`). This change adds an optional list of up to 3 language tags next to it, main language first. People in India often mix languages in one message, so one tag is not enough. A signed record still has one tag: its main language. The Hub sets it from the UI language, and the sender can change it. Putting the tag inside `content-type` as a parameter was rejected: it is not a standard parameter, and code that compares content types would break.

**Decided 2026-11-10, chat message languages:**
- **Chat tag count and validation (D-B3b-1):** 0 to 3 tags (`MAX_MESSAGE_LANGUAGES = 3`), main language first. Refuses duplicates, counts over 3, and non-canonical tags. Shared helper `check_tag_list` enforces list rules; `parse_message_languages` parses into canonical `LangTag`s.
- **Payload and envelope canonical bytes (D-B3b-2):** 1:1 `DeliveryPayload` and group plaintext `encode_body` carry `languages` written via shared helper `put_languages`. 1:1 signature covers tags; receiver checks signature and verifies tags.
- **Refusal on invalid list (D-B3b-4):** Senders and receivers refuse messages whose language list violates the rules; 1:1 responds `invalid-argument`, group entries are unapplied, and backup import rejects non-canonical or invalid tag lists.
- **Storage in `messages` table (D-B3b-5):** Persisted in column `languages TEXT NOT NULL DEFAULT ''` (joined by one space (a tag has no space)); empty string represents no stated language. Backup export/import round-trips the field.
- **Method inputs and view output (D-B3b-6, D-B3b-7):** `SendInput.languages` is optional (0 to 3 tags). `MessageView.languages` is always present, `[]` when none. Cards carry no message languages.
- **Hub compose boxes (D-B3b-10):** Shared `languageList` component for profile, direct, and group compose boxes offering `RECORD_LANGUAGES`. Prefix-based classes, `role="group"` with `aria-label`, buttons have `type="button"`.
- **Hub message text rendering (D-B3b-11):** `messageText` sets `lang` attribute from the first tag (or `""` when none), and appends "Language not stated" (`chat-text-not-stated`) for text messages with empty languages. Cards, deleted messages, binary messages, and group system events show no note.
- **String catalog additions (D-B3b-12):** English and Hindi messages for `messages-languages-*`, `group-languages-*`, and `chat-text-not-stated`.

### D. Machine translation

**Host interface.** A new WIT package under `crates/wit_interfaces/wit/translation/`, in the style of `signing`. A first draft:

```wit
package syneroym:translation@0.1.0;

interface translation {
    variant translation-error {
        /// No engine on this node. The v1 implementation always returns this.
        unavailable,
        /// The engine cannot translate between these two languages.
        unsupported-pair(tuple<string, string>),
        /// The text is longer than the engine accepts.
        too-long(u32),
        engine-failed(string),
    }

    record engine-info {
        /// Shown to the reader next to every translation.
        name: string,
        /// True when the text leaves this node.
        remote: bool,
    }

    record translated {
        text: string,
        /// The source language the engine used (stated or detected).
        source-lang: string,
        engine: engine-info,
    }

    record detected {
        lang: string,
        /// 0..=1000.
        confidence: u16,
    }

    /// Empty when no engine is configured. The Hub hides the translate
    /// action when this is empty.
    supported-targets: func() -> list<string>;
    detect-language: func(text: string) -> result<list<detected>, translation-error>;
    translate: func(text: string, source-lang: option<string>, target-lang: string)
        -> result<translated, translation-error>;
}
```

The exact names are set in the plan. The rules are fixed here:

- The host owns the engine. A guest cannot choose a remote engine.
- The v1 implementation returns `unavailable` from every call and an empty list from `supported-targets`.
- Every successful result names its engine and says whether it was remote. The Hub labels every translation with this.
- The output is a plain string for display. No API takes a translation as input to signing.

**How the Hub reaches it.** The Hub calls a local-only Roym method, and that service calls the host interface. Which Roym service holds the method is set in the plan. `web` is the likely home, because it already serves the Hub. The method is local-only (`roym_core::admit::require_internal`), like every Roym method except the four `directory` methods.

**Later engines.** Two kinds are expected:

1. A local model on the node. This fits the M9A local inference work ([meta-implementation-plan.md](../../meta-implementation-plan.md), Milestone 9A).
2. A remote service that the node owner chooses by name in the substrate config. Its results show a label such as "translated by `<engine name>`, sent off this device".

Neither is built in this change.

- **Decided 2026-11-13, translation interface** ([ADR-0029](../../../decisions/0029-machine-translation-host-interface.md)):
  - The package is `syneroym:translation@0.1.0` with the three calls of the draft above and the same names. It is a host import, like `events` and `signing`. It is not part of `wit/host/host.wit`, and not in the list of interfaces another node may call (D-B5-1, D-B5-2).
  - **Every Roym component and the dual-build fixture import it** (Q2). The `AppHost` supertrait gets a new `AppTranslation` trait, so all builds of every service see the same host. A component built after this change does not instantiate on a substrate built before it.
  - **One no-op, two builds.** The no-engine answers are plain functions of `HostState` that read no state. The native build calls the same functions, so the builds cannot drift (D-B5-2).
  - **`web` answers two local-only methods itself:** `translation.targets` (no params, returns `{"targets": [..]}`) and `translation.translate` (`texts` of 1 to 8 entries, each at most 8,192 bytes and 32,768 bytes in all, an optional canonical `source_lang`, a canonical `target_lang`). Both need the owner, both run only on the HTTP path, and an unknown `translation.*` name is `-32601`. A refusal by the host is `-32020` with `data.kind` `unavailable`, `unsupported-pair`, `too-long` or `engine-failed` (D-B5-3, D-B5-4).
  - **The Hub asks `translation.targets` once after sign-in,** with a 3-second limit that gives an empty list. A translate action is drawn only when the list holds a language the reader reads and the text is not already in. A record has at most one machine version. A machine version is never signed or stored (D-B5-6, D-B5-7). It is always made from the original text, never from an author translation of it, so a machine version is one step away from what binds. The switch button visits every version in order: the original, each author translation, then the machine version. A page keeps the machine versions it made, by the text sent, so a redraw of a chat thread shows a version again with no second call. The page does not store them: a reload starts empty.
  - **The search query is translated in the Hub** (Q1). The person sees the translated words in the search box and can change them. `roymctl roym directory find` has no hook.
  - **`detect-language` stays in the WIT and the host** but has no Roym method (Q6).
  - **The accept button sends what was on screen:** the shown version's language and whether it is machine translation, read from `data-shown-lang` and `data-shown-via` on the text element. A machine translation first shows a warning that the original binds, and asks again (D-B5-8, D-B5-9, ML-19).
  - **A link is never sent to an engine.** A field whose value is a link is left out of the texts and kept as the author signed it (D-B5-7).
  - **In v1 there is no cost limit and no rate limit** on `translation.*`. A later engine must add both before the node owner can name a remote engine.

### Agreements across languages

Each party agrees to the original text, in the language the author tagged. Structured fields (price, currency, slot, unit, category, commitment kinds) need no translation. Each party sees them in its own UI language.

For free text, each party's signed acceptance records what that party viewed:

```text
viewed_lang: string          // the language tag of the text shown
viewed_via_mt: bool          // true if it was a machine translation
```

Today an `agreement-receipt` is made of halves, one signed by each party (`ReceiptHalf`, `crates/roym_core/src/transaction.rs:220`). The two fields go into the payload each party signs. The deal core (M08C) changes the canonical bytes of the quote and the receipt for selective disclosure (see the [Value Exchange](../roym-value-exchange/change.md) change, "Agreements made of commitments"). This change adds these fields first. M08C keeps them.

Before acceptance through MT, the Hub shows: the original binds, it is in the named language, and the shown text is a machine translation (ML-19). An author translation (layer C) is not MT. It is signed by the author, so `viewed_via_mt` is false. The original still binds.

- **Decided 2026-11-13, what each party viewed:**
  - `AgreementReceiptPayload` has two new required fields after `terms`: `viewed_lang` (a canonical tag) and `viewed_via_mt` (a boolean). They are outside `terms`, so `halves_agree` ignores them and the two halves of one agreement may differ in them. The record version stays 1 (D-B5-5).
  - `viewed_via_mt` true with `viewed_lang` equal to `terms.lang` is refused by `AgreementReceiptPayload::validate`.
  - `agreement.accept` takes both as optional inputs. Without them, the signed record says the quote's own language and `false`. `agreement.get` keeps its own input and still refuses these fields (Q3, D-B5-5).
  - `agreement.accept` checks them against the quote. Not machine translation: the tag is `terms.lang` or the tag of one author translation. Machine translation: any canonical tag except `terms.lang`. A bad tag is `-32602` with `data.field` `viewed_lang`, and machine translation of the original is `-32602` with `data.field` `viewed_via_mt` (Q4). The check runs before the agreement row is created, so a refusal leaves no row. A repeated call with bad values is refused too.
  - The quote author's automatic countersignature signs `terms.lang` and `false`: the author wrote the original, and no person reads anything at that point.
  - A receiving node does not check the other party's `viewed_lang` against the quote. It is that party's own statement.
  - A node refuses an `agreement-receipt` half without the two fields, on receive, on `agreement.verify` and on backup import. An old node ignores the two fields in a half from a new node. The product is unreleased, so there is no migration (rule 4).
  - The agreement receipt card does not show what each party read (Q5).
  - The names, types and place are the same as roym-agreements AG-32, so M08C keeps them.

- **Decided 2026-11-14, close-out** (the booking test and the check of the criteria):
  - The booking test is a second test in demo story 40, on the two demo nodes (D-B6-1, owner answer Q1). The main Playwright suite has one node and one owner. The story runs in `mise run demo`, in `npm test` and in the verify e2e gate.
  - The test ends at the signed agreement: a request, a quote, Accept, and a `complete` pair on both nodes. It has no time slot, because the Hub quote form has no slot field (Q2).
  - The request names the category only. A directory hit does not show the listing id, so the person cannot copy it into the request form (Q3).
  - The listing is in `gardening` on Bob's own directory. Alice's directory also holds `gardening` listings, so the test finds Bob's listing by its id and not by its title (D-B6-2).
  - Every check in Alice's Hindi Hub uses the message id (`hubMessage('hi', id)`), never English text (D-B6-3). Every text has a run tag, so the story can run again on the same nodes (D-B6-4).
  - The test reads Alice's signed half through the node: `agreement.list`, then `agreement.verify` of her `counterparty.envelope`. It checks `viewed_lang` is `en` and `viewed_via_mt` is false (D-B6-5).
  - The test runs the WASM build that the demo nodes deploy. The native build is covered by `scenario_237_accept_records_what_was_viewed_parity`.
  - The Test column names every path from the repository root, in backticks. A later part is written as "Later: ..." with its milestone. ML-29 is listed under Search, after ML-20 (D-B6-6).
  - B6 changes no product code (D-B6-7). A product bug found by the booking test would stop the slice for an owner answer. The booking test found one (see Deviations), and the owner decided on 2026-11-14 to fix it in B6.
  - A Latin letter search that finds a Devanagari title needs no new test. Story 40 (Latin to Devanagari) and `roym-hub.spec.ts` (both directions) show it (Q4).
  - `[APP-A11Y]` is split in the living docs: `[APP-L10N]` Localisation is `Implemented`, and `[APP-A11Y]` Accessibility stays `Envisioned` (Q5).
  - The change is `status: done` only after the owner has read the 13 Hindi messages of the translation slice, two of which carry legal weight (Q6). The owner read them on 2026-11-14 and asked for no change. The four rows that a later milestone finishes (ML-9, ML-23, ML-26, ML-28) each have a deviation and a backlog row (Q7). This slice does not close the milestone (Q8).

### Search

Category search is language-neutral after layer B. Text search is not. Today:

- The directory index stores an ASCII-folded `text` field. A search builds a `$regex` filter. `data_db` compiles `$regex` to `json_extract(payload, ?) LIKE '%pattern%'` (`crates/data_db/src/filter.rs:286`). There is no SQLite FTS table. So the SQLite FTS tokenizer question does not apply today.
- `normalize_text` drops every non-ASCII character. So Devanagari and Tamil text is not indexed, and such a query is refused.

**Decision (2026-10-26): search moves to SQLite FTS5 over search keys, in this change.**

- **Search key.** Each indexed text is turned into a search key: Unicode NFC, lower case, then a Latin transliteration for every non-Latin script, then a loose folding of Latin spelling (for example long and short vowels fold together, doubled letters fold to one). Combining marks (Unicode `Mn` and `Mc`, such as Devanagari vowel signs and the virama) are kept until the transliteration step, so words do not break. The index stores both the NFC original and the key. NFC comes from `icu_normalizer` 2.4.0, with `default-features = false, features = ["compiled_data"]`. It is already in the host build (through `url` and `idna`) and comes from the same project as the tag crate. It builds for `wasm32-wasip2`. It gave the expected result on six test inputs, including the Devanagari nukta forms and the Tamil two-part vowel sign. `unicode-normalization` 0.1.26 gave the same results but was larger (a test component grew by 124 KB, against 69 KB for `icu_normalizer`). A guest that uses only the tag type does not pay for NFC code it never calls: with a library that has a public `nfc()` calling `icu_normalizer`, a test guest that calls only the tag function was the same size (93,305 bytes) with and without `nfc()`. A guest that also calls `nfc()` grew by 68,764 bytes.
- **The query gets the same treatment.** A query in Devanagari and a query in Latin letters both become the same kind of key. So `nal wala`, `naal waala` and `नल वाला` meet (ML-21, ML-22).
- **FTS5 with the trigram tokenizer.** It works for any script, with no word list per language, and finds a word inside a longer word. It replaces the `$regex` and `LIKE` path for text search. Category, area and attribute filters stay structured.
- **Short words.** The trigram index cannot match a query term shorter than 3 characters, and short transliterated words are common (`ek`, `do`, `na`). So each text field is also indexed in a second FTS5 table with the `unicode61` word tokenizer and a prefix index for 1 and 2 characters, over the same search keys. Search keys are in Latin letters, so word tokens work for every script. A query term of 1 or 2 characters goes to this index as a whole-word or prefix match. Longer terms go to the trigram index. A query with only short terms never falls back to a scan (ML-29).
- **The transliteration table** is a fixed table in `syneroym-text-lang`, one per script, starting with Devanagari and Tamil. It is lossy by design: it only has to make two spellings of the same word meet. ISO 15919 is the starting point. The folding rules are tested with a set of real spellings collected for the test data. After a survey of seven crates (2026-11-05), we decided to write our own tables. The rules were: pure Rust, builds for `wasm32-wasip2`, allowed license, covers Devanagari and Tamil, recent release, fixed output, stable output over time. One crate, `lipilekhika`, passed all seven (rule 7 from a summary of its changelog only; its 1.1.0 release broke the API). We still write our own tables. Its output is close to ISO 15919, but it differs where we want the standard form (`kzilā` for `क़िला`, `cheṉṉai` for `சென்னை`, and `ṁ` for Tamil `ம்`). Our tables start from ISO 15919 and differ from it where search needs it (see Deviations). Every stored search key depends on the exact output, so we want it to change only in a reviewed change to our own table, not with a crate upgrade.
- The SQLite build used by `data_db` (`rusqlite` with `bundled-sqlcipher`) has FTS5, the trigram tokenizer, and the `unicode61` tokenizer with `prefix='1 2'` enabled and verified: one- and two-character prefix queries return matching rows and do not error. The chat store already creates a trigram table (`crates/conversation/src/store/schema.rs:115`). SQLite always runs in the host, so this one build serves both the native and the WASM build of Roym.
- **A guest cannot create an FTS5 table today.** Guests reach storage only through `data-layer` collections. `execute-ddl` is unreachable from a service method (deferred-backlog §11). So `data-layer` gains a full-text option on a collection (the fields to index, kept in sync by the host) and a text-match filter operator. This is a substrate change, and it is planned first.
- **Decided 2026-11-11, the full-text option in data-layer:**
  - `collection-schema` WIT record adds `text-fields: list<string>`.
  - The host maintains two FTS5 virtual tables per indexed collection: `_text_<c>_tri` (trigram tokenizer) and `_text_<c>_word` (`unicode61` tokenizer with `prefix='1 2'`).
  - Text index rows are keyed by the collection row's SQLite `rowid`. Mutations update both FTS tables inside the same SQLite transaction. A `VACUUM` would change rowids and requires rebuilding the index (Q6).
  - Declaring text fields is idempotent: an empty list keeps an existing index; a different set of fields drops and rebuilds it; field lists are compared as sets with exact case (Q2).
  - Schema limits: at most 8 text fields per collection, and no field name listed twice ignoring ASCII case (D-B4a-7).
  - Term cleaning: query terms are split on Unicode whitespace, edge punctuation/symbols are trimmed while Unicode marks (virama, pulli, nukta) are kept, and interior punctuation is preserved (Q4).
  - Operator limits: `$search` accepts at most 16 words, up to 1024 bytes, and rejects NUL `\0` bytes (D-B4a-8).
  - Write validation: non-string values in declared text fields are rejected on write with `schema-violation`. On rebuild, non-string values are skipped and logged. A patch checks only the text fields it names (Q5).
  - Filter language adds the field operator `{"<field>": {"$search": "<text>"}}` for `query` and `delete-many`. Terms are converted to search keys (NFC canonical composition and lowercase); terms >= 3 characters match against the trigram table; terms of 1 or 2 characters match against the word prefix index. Every word must match (AND semantics).
  - `$search` is allowed only as an `AND` conjunct (at the top level or within `$and`). It is rejected inside `$or`, `$not`, `aggregate`, and policy caveats.
  - Queries with text search order by `+c.id` (unary plus) to prevent SQLite from walking the primary index and forcing a full collection table scan.
  - The prefix `_text_` is reserved for host-managed text tables and cannot be used as a collection name.
  - An internal metadata table `_text_index` records the key version. Declared fields are inspected from the word virtual table columns (D-B4a-5).
  - Rebuilding an index on large collections temporarily blocks the single writer thread for that service (D-B4a-10).
  - Full-text search and `$search` operator additions are recorded as an amendment to ADR-0007 (Q7).
- **Decided 2026-11-13, search in every script:**
  - The key has four steps (`syneroym_text_lang::search_key`, key version 2): NFC and lower case; a Latin transliteration of Devanagari and Tamil letters; then the Latin fold (D-B4b-2, D-B4b-7). Text in any other script keeps its NFC and lower-case form, so only a query in the same script finds it.
  - The Latin fold is a fixed, ordered list of rules (`w`→`v`, `ee`→`i`, a doubled letter → one, `h` after a consonant dropped, and others). It runs until the word stops changing. It does not fold vowel quality, so English loanwords in a native script do not meet their English spelling (owner answer Q1, D-B4b-5). Only Latin letters are folded: a doubled digit or a doubled letter of another script is kept.
  - Tamil stops (`க ச ட த ப`) take their Latin form by position in the word, with no Latin rule for them (Q2, D-B4b-4). Hindi `ड़` is `d` and `ढ़` is `dh` (Q3, D-B4b-3). Tamil `ஃப` is `f`. `ta/ennai` and `enna`, `hi/saree` and `sadi`, and `hi/jharu` and `jaru` are accepted merges.
  - A word break is any character that is not a letter, a digit or a mark. A query word with inner punctuation becomes two terms (D-B4b-2, D-B4b-6).
  - The trigram table holds the key with spaces removed (the joined key), so a long term matches across a word break. The word table holds the key words. Both tokenizer strings, the joined key and the match builder live in `syneroym_text_lang::fts`, shared by `data_db` and the chat store (D-B4b-8).
  - The directory declares `text` as a text field and sends raw text: title, summary, categories and the title and summary of each author translation. It searches with `$search`. A `$search` refusal is `-32602` (D-B4b-10 to D-B4b-12).
  - Chat search keeps two FTS5 tables over search keys (`messages_tri`, `messages_word`), has no `LIKE` scan, and rebuilds them when it opens a database whose key version differs. Query limits: 1,024 bytes, 16 words, and at least one word (D-B4b-14 to D-B4b-17).
  - An existing directory index is not rebuilt automatically. The node owner runs `directory.reindex` (Q7, D-B4b-13).
- The index shape changes. The product is unreleased, so the index is rebuilt in place.

The same search keys serve the conversation search (`conversation.search`) and the contact list.

### Names in any script

A name (contact, display name, shop name) is stored exactly as written, in any script. Next to it, the node stores its search key (see [Search](#search)). Contact search and the contact picker compare keys, so `ram` finds `राम` (ML-23). The Hub sorts names with `Intl.Collator` for the UI language, and groups names by script (ML-24). A name is never translated. The reader's node may show a transliteration next to a name in a script the reader does not read. This is a display choice, not a signed field.

- **Decided 2026-11-13, names in any script:**
  - `contacts.list` takes an optional `text` that searches the display name. A blank text sends no filter. A contact name is stored as written (D-B4b-18).
  - The Hub sorts the contact list and the group member list with `Intl.Collator` for the Hub language, grouped by script: the script of the Hub language first, then Latin, Devanagari, Tamil, then the others (Q5, Q6, D-B4b-19). The Hub has no contact picker today, so nothing else compares keys.
  - The contact screen has a search box and button. Its messages are in the English and Hindi catalogs (D-B4b-20, D-B4b-21).

### Translation hook points

The translation interface is called at these points, and at no others. With the v1 engine, every call returns `unavailable`, and the flow uses the original text (ML-26).

| Hook point | What is translated | Where it runs |
| --- | --- | --- |
| Search query | the query text, into the languages of the indexed records | the searching participant's node, before the query is sent |
| Record display | free text of an offering, want, storefront, quote | the reader's node |
| Chat message | the message text | the reader's node |
| Widget answer | free-text fields of a widget answer or step record | the reader's node |
| Opinion | the opinion text | the reader's node |
| Agreement review | the free text of an agreement before acceptance, with ML-18 and ML-19 | the reader's node |

A translation is always labelled with its engine and is never signed (rule 1 above).

### Which catalog format

Recommended: **Fluent** (`@fluent/bundle`), from Mozilla.

- It lets a translator add plural and gender variants in one language without a code change. Hindi verbs agree with the gender of the subject. English does not. With Fluent the Hindi file can have the variant and the English file does not need it.
- The file format is plain text and easy for non-developers to read and edit.
- It is mature. Firefox uses it.
- It has no framework dependency. The Hub has none either.

Considered:

- **ICU MessageFormat 1** (for example `intl-messageformat`): widely used. Its syntax is harder for translators. A gender or plural variant needs the developer to put the selector in every language's message.
- **Unicode MessageFormat 2**: the new standard, and partly based on Fluent's ideas. Browser support (`Intl.MessageFormat`) is still a proposal (`unverified` as of this writing). A later move from Fluent to MF2 is a file conversion.
- **A plain JSON map of id to string**: simplest, but it has no plurals or gender. Every such case would become code in the Hub.

Checked: `@fluent/bundle` 0.19.1 (Apache-2.0, no runtime dependencies) adds 4,205 bytes after `gzip -9` to the Hub JavaScript (31,769 to 35,974 bytes; 11,443 bytes more before `gzip`). The limit was 25 KB after `gzip -9`, so Fluent stays. The built code has no `eval`, `Function(...)` or `new Function`, so it works with the Hub's Content Security Policy (`script-src 'self'`). The 25 KB limit covers the library only. The slice that adds the catalogs reports the total, library and catalogs together, because Hindi text is 3 bytes per character before `gzip`. With the English catalog in the main script and Hindi as its own script file, measured with `gzip -9`: the main script is 31,769 bytes before and 39,819 after (+8,050); the Hindi file is 4,763; together +12,813. The main script has no Hindi letter, and `bundle.tar.gz` holds both script files. After every screen moved, measured the same way: the main script is 45,160 bytes (+5,272 from 39,888 measured on the same base) and the Hindi file is 13,980.

## Rejected options

- **Translate messages on a server.** Chat is end-to-end encrypted. A server would see every message. It would also create a central service that a peer-to-peer product should not depend on.
- **Translate structured fields.** Price, slot, unit and category are codes or numbers. Translating them adds error and gains nothing. Each reader sees their labels.
- **Keep free-form categories.** Then cross-language search on category would need translation. Each group would also keep its own words for the same thing, so search across groups (M8 federation) would not match.
- **Sign machine translations.** A signature means "the signer said this". A machine translation is not what the author said. Signing it would make an agreement bind to words nobody wrote.
- **Validate categories against a fixed list in `ListingPayload::validate`.** Every taxonomy change would then need every node updated first. See [Categories](#b-language-neutral-structure).
- **A language tag per field.** See [One tag per record](#c-language-tagged-free-text).
- **Keep `locale` as one value.** Many people in India speak two or three languages. One value cannot say that.

## Open questions

- **Search over Indic scripts, and cross-script search.** Decided 2026-10-26: in scope, with FTS5 and search keys (see [Search](#search)).
- **Spelling test data.** The folding rules need real samples of Hindi and Tamil typed in Latin letters. Decided 2026-11-05: 200 word pairs per language. An agent drafts them, and the owner checks them before search is built. The data is `crates/text_lang/src/search_key/tests/spelling-pairs.tsv`. The owner checked it on 2026-11-13.
- **Who maintains the taxonomy and its labels.** Decided 2026-11-05: the Roym project maintains the base taxonomy in the repository. A group can use its own codes at once (they show as raw codes). A group then proposes a code for the base taxonomy through the normal contribution process. Labels in a new language come with that language's string catalog. A later option: an exchange (M8) publishes labels for its own group codes.
- **The first taxonomy.** Decided 2026-11-05: a small hand-made list of local services and goods, 50 to 150 codes. No existing product taxonomy is adapted.
- **Named area codes.** Is a PIN code the right language-neutral code for `Area::Named.code`? Or a code from India's Local Government Directory? Not decided. Open, in the [deferred backlog](../../deferred-backlog.md).
- **Font size and bundle cost.** If system fonts are not enough on some devices, a Noto font for each script must be bundled or loaded on demand. Size per script is `unverified`. A font file is loaded only if `index.html` also gets `font-src 'self'`; today `default-src 'none'` blocks every font. Open, in the [deferred backlog](../../deferred-backlog.md).
- **Native digits.** Decided 2026-11-05: `123` by default in every language. Native digits (`१२३`) are a later user option. Users have not been asked yet.
- **Catalog format.** Decided 2026-11-05: Fluent.
- **Who checks the Hindi text.** Decided 2026-11-05: an agent writes the first Hindi catalog and taxonomy labels, and the owner reviews them before they merge.

## Tasks

- [x] Write all the M08B slice plans with exact field names, limits and WIT names.
- [x] Hub: add the i18n module, the Fluent catalogs (`en`, `hi`), and the language setting. Move every visible string into the catalog.
- [x] Hub: add a build check that fails on a visible string literal outside the catalog (ML-1).
- [x] Hub: format dates, numbers and money with `Intl` and the Hub language. Set `lang` on the page and on user text.
- [x] Hub: map service error codes to catalog messages.
- [x] `roym_core`: add the base taxonomy, unit codes and payment-method codes, each with `en` and `hi` labels.
- [x] Hub: category, unit and payment-method pickers use codes and show labels.
- [x] `roym_core`: add `lang` and `translations` to `profile`, `listing`, `request`, `quote`. Validate tags.
- [x] `roym_core`: replace `ProfilePayload.locale` with `languages`. Update `profile.set`.
- [x] Conversation: add up to 3 optional language tags to the `message` WIT record and the stored row.
- [x] `syneroym-text-lang`: search keys (NFC, transliteration tables for Devanagari and Tamil, Latin folding) and their tests with real samples.
- [x] FTS5 index over search keys for the directory (and later the exchange), conversation search and contacts.
- [x] Names in any script: search keys on contacts, collation and grouping in the Hub.
- [x] Taxonomy attribute definitions with `en` and `hi` labels.
- [x] Call the translation interface at every hook point. A test for each.
- [x] Add the `syneroym:translation` WIT package and the host implementation that answers `unavailable`. Link it for native and WASM builds.
- [x] Add the local-only Roym method that calls it. The Hub hides translate when `supported-targets` is empty.
- [x] Add `viewed_lang` and `viewed_via_mt` to each party's signed acceptance. Add the Hub warning (ML-19).
- [x] Replace `normalize_text` and the `LIKE` search with the FTS5 path (ML-20 to ML-22). Close the matching deferred-backlog row.
- [x] Integration and Hub tests for each ML row. Playwright e2e: a Hindi Hub user finds a listing written in English by category, sends a request and accepts the quote (the test ends at the signed agreement).
- [x] Update `[APP-A11Y]` and the new `[APP-L10N]` in the requirements, the matrix, the integrated spec and the architecture doc at close-out.

## Deviations

- **The language tag type and the search keys live in a new substrate crate, not in `roym_core`.** The chat store and chat search run in the host crate `crates/conversation`, which cannot depend on `roym_core`. Both chat tags and chat search need these parts in the host. So they go into `crates/text_lang` (package `syneroym-text-lang`), which `roym_core`, `data_db` and `crates/conversation` use. `data_db` computes the search key for each declared text field, so a guest sends raw text when it writes and when it queries. Owner decision, 2026-11-05.
- **The Hub shell moves with the cards.** The first plan moved only the word tables and the cards. The shell (`main.ts`: title, session bar, tab names, sign-in box and card gallery) moves too, so a Hindi Hub shows Hindi above the cards. Owner decision, 2026-11-06.
- **Card times change too, not only the four `toLocale*` calls.** Nine `toISOString()` calls in four card templates also follow the Hub format. A time that ends a row is a `<time>` element. A time inside a sentence is plain text in one whole message, because a translated sentence cannot hold an element. Owner decision, 2026-11-06.
- **Fluent isolation is off** (`useIsolating: false`). See the decisions in section A.
- **A network failure or a reply that is not JSON becomes an `RpcError` with code `0`**, so it has a catalog message. Before, the browser's own English text reached the person.
- **Different from the plan: `formatAge`.** The first plan gave `1 hour ago` for 3600 seconds. The thresholds are kept from the old `ageWords` (minutes until 90 minutes, hours until 48 hours), so 3600 seconds is `60 minutes ago`. The test uses 7200 seconds.
- **Different from the plan: dates in `membership.test.ts`.** Four expectations of this test also change, from `2027-01-14` to `14 Jan 2027`, because the membership dates use `formatUtcDate`.
- **Different from the plan: typing of `Intl.NumberFormat.format`.** TypeScript accepts a `string` only as a `` `${number}` `` template type, so `minorToDecimal` returns that type.
- **Different from the plan: more exports in `i18n.ts`.** `activateWith` and `initLanguageWith` take the loaders as a parameter, so the tests can add a language and a failing loader without a file. `cached` in `format.ts` is exported for `formatMinor`. `languagePicker` takes the reload function as a parameter, because jsdom cannot replace `location.reload`.
- **Different from the plan: one message is exempt from the "no unused message" check.** `group-add-unreachable` is a sentence the Rust crate holds. The service sends it as the error text of a `-32602` refusal, so no Hub screen shows it from the catalog. A Hindi user who adds a person who is offline reads the generic `error-invalid-input` sentence, with the English sentence after `विवरण:`. The backlog records this.
- **Different from the plan: a time that is not a date does not stop a screen.** `formatDateTime`, `formatTime` and `formatAge` give the text `Invalid Date` (`date-invalid`) for a value that is not a date, as `toLocaleString()` printed before, because one such time in a group message must not hide the rest of the thread. This also applies to the two card rows that put a date inside a sentence. `timeElement` and `formatUtcDate` still throw a `RangeError`, as `toISOString()` did.
- **Different from the plan: `common-` messages are added when first used.** The catalog test fails for a message that nothing uses, so `common-saved`, `common-save-failed`, `common-remove`, `common-load-failed` and `common-cancel` were added in the step that first draws them and not in the first step.
- **Different from the plan: a failed login with a service text has its own message.** The service text would have shown with no `विवरण:` label if it had been a plain `HubError`, because `login-failed` has no label. A new `login-error-service` (English `{ $detail }`, Hindi a sentence and then `विवरण:` and the detail) wraps it, so a Hindi person reads the label once and the English text last.
- **Different from the plan: a revocation status table.** The directory screen shows `revocation: good` or `unknown`, a code from the node. It is a table of message ids like the others (`directory-revocation-good`, `directory-revocation-unknown`), so the Hindi sweep passes. English is unchanged.
- **Different from the plan: the backup import line.** The services answer an import with a map of counts (conversation, catalog, directory), a flag (transaction) or other fields (profile), never a number, so the old code showed `[object Object]` or `true` and the first version of this change showed `{$count}`. The Hub now adds up a map of counts, and otherwise says `Imported: bundle record(s).`. This is a change of English text from `[object Object]`/`true` to a count or `bundle`.
- **Different from the plan: the Hindi sign-in messages name only the cause.** `login-error-http`, `login-error-challenge`, `login-error-service` and `login-error-methods` do not repeat "sign-in failed", because `login-failed` already says it. `login-error-http` has no Devanagari letter (`HTTP { $status }`).
- **Different from the plan: `NO_WORDS` in `catalog.test.ts`.** It holds `terms-range-separator`, `tab-synorg` and the messages that are only values and punctuation (`listing-version`, `listing-slot-line`, `safety-report-row`, `login-error-http`). There is no command message in the list, because every command sits inside a Hindi sentence.
- **Different from the plan: more entries in the list of allowed Latin words, and whole-word matching.** The sweep also needs `HTTP`, `JSON`, `ISO-4217`, `EUR` and `USD` (Hindi messages that name a protocol, a format or an example code), `did:key:...`, `item` (the unit the listing editor starts with), and `am` and `pm`, which `Intl` writes in Latin letters for Hindi times (a backlog row records this). An item matches as a whole word, so `am` does not hide the start of another word.
- **Labels in Fluent files and not in the base data file.** `crates/roym_core/taxonomy/base.json` defines codes and hierarchy without language strings. Labels live in `src/i18n/taxonomy/<tag>.ftl`, loaded per language with English fallback, keeping the data file compact and localization unified.
- **The code rule applies to five fields, not two.** Listing `product.unit`, listing `payment.methods`, quote `terms.payment_methods`, payment acknowledgement `method`, and SynOrg settings `categories` all enforce `listing::valid_token` (`[a-z0-9-]`, 1..=32 or 1..=64 bytes).
- **The category picker offers an own-code choice.** When the user types a valid code not present in the taxonomy, the picker shows an option to use that own code.
- **Category groups cannot be picked.** Only leaf categories can be selected; groups serve as visual headings. Searching by group is deferred to M08D (built there: a category group finds its children).
- **The category picker searches the UI language, English, and the code itself.** It does not search across all installed languages, avoiding premature loading of untargeted catalogs.
- **A reader's view of another node's product unit is deferred to M08D.** In B2, the unit appears only in the listing editor; directory hits do not display product units until shop browse lands in M08D.
- **Different from the plan: `tEnglish` is exported from `i18n.ts`.** The category picker needs English fallback labels when searching and showing taxonomy items regardless of the active UI language, so `tEnglish` is exported.
- **A tag not in canonical form is refused, not rewritten.** A node refuses `HI-latn` and tells the client to send `hi-Latn`. This holds on input and on verify. It keeps the signed bytes equal to the struct. The canonical text is covered by signatures, so the S0 table is a golden test, and an `icu_locale_core` upgrade that changes printer output needs an owner decision.
- **Quote's `lang` is in `terms`, translations on `QuotePayload`.** Free text in quote is in `terms` (`scope`, `cancellation_terms`, `refund_terms`, `dispute_path`), so `lang` is in `AgreedTerms` alongside them. `QuotePayload` carries `translations` (which translates those terms).
- **Translations can be added in listing editor only in the Hub.** Profile, request, and quote forms take translations via API. The Hub profile form preserves stored `about` and `translations` envelopes on save.
- **Fixed language list `RECORD_LANGUAGES` in Hub.** Text language select and profile languages list draw from a curated list of 13 languages.
- **Directory search does not index author translations in B3a.** Hits expose `lang` and `translations`, but search indexes the primary text (deferred to B4b).
- **Reader languages do not include reader's profile languages.** Hub ranks author translations by UI language and browser preferred languages (`navigator.languages`), not profile languages (avoids `profile.get` before every card).
- **ML-5 covers record text of the 4 records and fulfilment receipt.** Names and own listing rows do not carry `lang`.
- **ML-12 deviation.** A record with no author translation shows no note.
- **The warning line `record-text-original-binds` is drawn for an author translation and for a machine translation.** `viewed_lang` and `viewed_via_mt` now exist in the signed acceptance, so the line is no longer a stand-in. It is shown on the quote card whenever the version on screen is not the original.
- **Signed request notice is drawn without `lang` attribute.** Because the notice text is drawn in the writer's UI language.
- **Component size: four components grew by more than the plan's +40 KB stop limit. The owner accepted this on 2026-11-10.** The plan expected about +17 KB per component, the size S0 measured for a test component that only parses a tag. Measured growth on `wasm32-wasip2`, before on `main` at `4c7b699c`: profile +76,539 bytes (+11.1%), catalog +87,408 (+10.4%), transaction +111,779 (+8.0%), directory +86,887 (+6.3%), conversation +18,592 (+2.5%), web +1,941 (+0.8%). Conversation links the same `roym_core` and `syneroym-text-lang`, but it gets almost no new record code. So its +18,592 bytes is the shared cost of the tag type, close to what S0 measured. The rest of the growth in the other four components is the record code this change adds: the serde code for the new `lang`, `translations` and `languages` fields, the validation rules and their error text. Nothing avoidable is linked: `icu_locale_core` is built with `default-features = false` and only `alloc`, the only new dependency is `syneroym-text-lang`, and the release profile already uses `opt-level = "s"`, LTO and `strip = true`. The 40 KB limit came from the S0 test component, which had no record code, so it was too low for this change. Later slices use a two-part limit instead, set in the M08B plan: +40 KB for the shared code, and +15% for a component that gets new record code.
- **Cards carry no message languages (Q5).** The transaction service sends cards with `SendInput` without languages. The record inside the card has its own `lang`, and the Hub already sets `lang` from it. Cards never show "Language not stated".
- **The chat box offers only `RECORD_LANGUAGES` (D-B3b-10).** The chat composer language list draws from the same curated 13 languages as records. An unlisted language can be sent through the API only.
- **A message with no tag has `lang=""` (D-B3b-11).** In HTML, `lang=""` explicitly marks the language as unknown so the element does not inherit the enclosing page language.
- **A tagged message shows no language name (Q4).** Only the `lang` attribute is set on the text; no language name is rendered under the message. The reader sees the script, and B5 adds the translate action at the chat hook point.
- **A receiver refuses a whole message whose tag list breaks the rule (Q1).** 1:1 delivery returns `invalid-argument`, and group entries with invalid tags are not applied.
- **The conversation WIT version stays `0.1.0` (Q2).** The `message` record and `send` function gain `languages: list<string>` without bumping the package version.
- **Warning log on invalid group message tag is not asserted in unit tests.** An incoming group entry with non-canonical or invalid language tags logs a warning and returns unapplied (`Ok((false, None, None))`). Because `tracing-subscriber` is not a dev-dependency of `syneroym-conversation`, the log line itself is not captured and asserted in unit tests.
- **A third host metadata table, `_text_index`, stores text key version.** A table `_text_index (collection TEXT PRIMARY KEY, key_version INTEGER NOT NULL)` records the search key version. Declared text fields are read directly from the word table columns via `pragma_table_info`.
- **Operator named `$search`.** Following standard field operator conventions alongside `$gt`, `$in`, `$regex`.
- **The word table keeps marks as token characters.** Unicode general category Mark (`Mn`, `Mc`, `Me`) characters are retained in word boundaries rather than treated as token delimiters, preserving Indic combining marks and viramas.
- **A text search returns rows in `id` order, not by relevance.** Ranking algorithms (e.g. BM25) and relevance scoring are deferred; results come in collection id order.
- **`$search` is refused in `aggregate` and in policy caveats.** Neither aggregation match pipelines nor FDAE RLS/CLS policy caveat filters accept `$search`.
- **`$search` is refused inside `$or` or `$not`.** To prevent fallback to full table scans, `$search` is only valid as an AND conjunct (top level or within `$and`).
- **The native route does not accept `text_fields`.** Control plane native dispatch sets `text_fields: vec![]`.
- **The table prefix `_text_` is reserved.** Collection names beginning with `_text_` are refused by `validate_identifier` to prevent collision with internal FTS tables.
- **Full collection scan on very small tables after `ANALYZE` (R3).** After `ANALYZE` of a table of about 100 rows or fewer, SQLite's cost estimator may choose a full table scan instead of virtual table lookups because scanning ~5-50 rows in memory is judged cheaper than subquery index traversal. On larger tables or on any table without `ANALYZE` (the production default), SQLite always uses the FTS index and rowid search without scanning the collection table.
- **`both_builds_text_search_round_trip` now shows cross-script search.** The dual build fixture tests five queries: `"वाला"` and `"வாலா"` both match `["t1", "t4"]` (both words have the key `vala`), `"PLUMB"` matches `["t2"]`, `"ek teen"` matches `["t3"]`, and `"nal"` (Latin) matches `["t1"]`. Cross-script search works on both builds.
- **Our tables are not ISO 15919 output.** They start from ISO 15919 and differ where search needs it: `च` is `ch` and `ड़` is `d`; Hindi schwa deletion (`नल` is `nal`); dental and retroflex letters are merged and long vowels lose the macron; `क़` is `q` and the fold makes it `k`; Tamil `ழ` is `zh` and the fold makes it `l`; Tamil stops are voiced by position. A stored key is not ISO output.
- **The fold runs to a fixed point.** One pass of the rules can make a new doubled letter or a new `ea`, so the whole list repeats until the word does not change.
- **Vowel quality is not folded.** English loanwords in a native script (`plumber` / `प्लंबर`) do not meet their English spelling, because a vowel rule would also merge real words. Some English words meet (`sheet`, `seat`, `sit`), because a query has no language.
- **Only Devanagari and Tamil have tables.** Text in any other script is found by a query in the same script, never by a Latin query.
- **Punctuation breaks a word.** B4a kept punctuation inside a query word. B4b splits the word there, so `plumber's` is two terms and `50%` finds `500`.
- **The FTS5 tokenizer strings moved** from `data_db` to `syneroym_text_lang::fts`, so the chat store and `data_db` share one copy.
- **The chat index is two ordinary FTS5 tables**, not an external-content table, because an external-content table cannot hold a key that differs from the body.
- **An existing directory index is not rebuilt automatically.** The node owner runs `directory.reindex`. No migration code before release.
- **The chat snippet starts at the beginning of a cross-script hit**, because the Hub cannot find the matched word in another script.
- **ML-26 is met in M08B for four hook points, and M08C C4 adds the widget answer hook point.** M08B builds the hook points that exist then: the search query, record display (`listing`, `request`, `quote`), the chat message and agreement review. M08C C4 adds the widget answer hook point in `crates/roym_web/ui/src/widgets/generic.ts` (tested in `generic.test.ts`). The opinion hook point comes with M08G (opinions), and the display of offerings, wants and storefronts with M08D.
- **ML-28 is met in M08B for taxonomy attribute names and choice values, and M08C adds extension and widget labels.** In M08C, extension field labels come from the string catalog (built in C3a1), extension step names (built in C3a2), and widget labels come from the catalog in C4 (tested in `poll.test.ts`, `generic.test.ts`, `render.test.ts`, `hindi-screens.test.ts`).
- **Hook points ask for the list of target languages once and make no `translate` call with the v1 node.** ML-26 reads as if each hook point calls the interface and gets `unavailable`. The Hub asks `translation.targets` once after sign-in, and a hook point draws its translate action only when the list allows it (ML-16, ML-27). With the v1 node the list is empty, so no hook point calls `translate`. The `unavailable` answer is tested with a stub engine that answers `-32020`, not by the v1 node.
- **The search-query hook point runs in the Hub, not in the directory service (Q1).** The person sees the translated query and can change it before the search. A query translated inside the service would change results silently. `roymctl` has no translation.
- **`detect-language` has no Roym method (Q6).** Every hook point knows the source language of its text or sends none, so no caller exists in v1. The host function and the WIT stay, and the parity test calls it on both builds.
- **Every Roym component imports `syneroym:translation` (Q2).** This is the pattern `events` used. It costs a few bytes of import glue in each component.
- **The `viewed_lang` and `viewed_via_mt` inputs of `agreement.accept` are optional (Q3).** The signed record always carries both.
- **The `web` component grew by 53,291 bytes (+20.8%), over the plan's +40 KB limit. The owner accepted this on 2026-11-13.** Before on `main` at `6083ddb3`: 256,742 bytes. After: 310,033. About 29 KB of it is the canonical language-tag check (`LangTag::parse_canonical`) that `translation.translate` runs on `target_lang` and `source_lang`. The rest is the two methods and their serde code. The other five components changed by -79 to +8,179 bytes: conversation 811,898 -> 811,880, profile 771,796 -> 771,718, catalog 929,637 -> 929,558, directory 1,467,405 -> 1,467,413, transaction 1,508,349 -> 1,516,528 (+0.5%, limit +15%).
- **Different from the plan: `readerLanguages` moved from `records/record_text.ts` to `i18n/text_lang.ts`.** The translation module needs it, and `record_text.ts` imports the translation module, so it could not stay in `record_text.ts` without a circular import.
- **Different from the plan: the button that shows an already-made machine version again uses the words of the translate button.** After the person has translated a record, the switch from the original to the machine version reads "Translate into { $language }". No new message was needed, and no second call is made.
- **Different from the plan: Translate on a record starts from the original, and the switch visits every version.** The plan sent the version on screen to the engine, so a machine version could be a translation of the author's translation. It now always sends the original and its language. The plan's switch went only between the original and the version looked at last, so an author translation could not be reached again once a machine version existed. The switch now goes to the next version in order and returns to the original after the last.
- **Different from the plan: a machine version is kept for the page, by the text sent.** The plan kept it only in the card, so every new event in the open chat or group drew the thread again and lost it, and a second call to the engine (which may cost money) was needed. The translation module keeps up to 200 results by the source language, target language and texts. A card or message drawn again with the same text uses the kept result, with no call. The same card opens in the machine version only if the person had it on screen there (the card is named by its quote, request or listing id). Another card with the same text opens in its best version, and the machine version is one click away. An open warning before acceptance still closes on a redraw; pressing Accept again shows it again.
- **Different from the plan: a refusal by the translation host is told by its kind.** The plan showed every `-32020` as "Translation is not available" inside "Could not translate". The Hub now has one message for each of `unavailable`, `unsupported-pair`, `too-long` and `engine-failed`, drawn on their own. Another failure (a network error, a refusal to a person who is not signed in) is still shown inside "Could not translate". The Hindi text of these four messages is new and is part of the owner's review of the Hindi messages.
- **Different from the plan: `agreement.accept` checks the viewed fields before the agreement row is created.** The plan put the check just before the already-accepted answer. A refusal now leaves no row.
- **Different from the plan: the Hub sends `viewed_lang` only when it knows it.** A quote card with no `terms.lang` sends only `viewed_via_mt: false`, and the node then uses the quote's own language.
- **Different from the plan: a fourth `impl AppTranslation`, in test code only.** The `web` unit tests (`crates/roym_web/src/app/translation/tests.rs`) use a scripted engine, so the four refusals and the call loop can be tested without an engine. `GuestHost`, `NativeAppHost` and `TestHost` are still the only hosts.
- **Different from the plan: some tests live in new files.** Hub hook point tests for accept, chat and the search box are in `screens/messages_translate.test.ts` and `screens/directory_translate.test.ts`. The contract test for the accept inputs is in `method_contract/contract.rs` and reads the method table probes. Two helpers of the two-node e2e, `send_quote_with` and `accept_quote_with`, take the exact params, and `send_quote` and `accept_quote` call them.

- **ML-23 is met for contacts only. A shop name has no record before the shop (M08D).** A contact name is stored as written. `scenario_234_contacts_list_text_finds_names_across_scripts_parity` stores a decomposed name and reads it back. A profile display name is free text in a signed record, and search does not read it. The shop name gets its record and its search keys with the shop. The deferred backlog has a row.
- **ML-9 is met for the listing editor only.** See the earlier deviation on a reader's view of another node's product unit (M08D). The deferred backlog has a row.
- **The booking test ends at the signed agreement and has no time slot.** The Hub quote form has no slot field, so a slot booking with `booking-progress` runs only through `roymctl` and the Rust tests. The demo text and the test title say "accepts a quote", not "books".
- **A request made from a directory hit does not name the listing.** The hit shows only the owner's address, and no person can copy the listing id from it. The test sends a request in the same category, and the listing id box stays empty. The deferred backlog has a row.
- **Different from the plan: the contact list is not the last child of the contacts screen.** The plan said the list is the last element child of `.contacts-screen`. `renderContacts` adds the add-contact form after the list, so the test reads the one bare `div` that is a direct child of `.contacts-screen`.
- **Different from the plan: `openMessages` matches the tab name exactly.** In a Hindi Hub the Messages tab name (`संदेश`) is also a part of the name of the "Message this listing owner" button of a directory hit, so a match on a part of the name finds three buttons. The helper now matches the whole name. English callers are not affected.
- **Different from the plan: B6 fixes a Hub bug.** In the Messages screen, each event of the event feed for the open conversation drew the whole thread again, and removed an open quote form, decline or delete dialog, or warning before an acceptance, with the text in it. The booking test opens the quote form across two nodes, so it hung when an event came just after the form opened (2 of 8 local runs, and one CI run). The bug is older than this change. A redraw from the event feed now waits while such an element is open, and runs once when it closes. The check is made again just before the new thread replaces the old one, because a form can be opened while the redraw waits for the node. A redraw that the person asks for (send, request, quote send, accept, decline, delete, retry) still runs at once, even when a redraw from the event feed starts after it. So it closes every form or dialog that is open in the thread, with the text in it. The deferred backlog has a row for the thread that waits.
- **Different from the plan: `[APP-L10N]` is the last section of Phase 6 of the requirements.** The plan said "after the `[APP-ROY]` text". That text is followed by the Hub and the user sections of the same phase. The new section follows them, as `[APP-DUL]` follows the other sections of its phase, and its matrix row is next to the `[APP-ROY]` row.

**Rules and differences in C4b (2026-11-25, [slice plan](../../milestones/M08C-deal-core-and-extensions/slice-c4-implementation-plan.md)).**

- **Widget labels come from the Fluent catalog (ML-28).** All widget UI text, composer prompts, option numbers, hints, error messages, and actions are localized in `en.ftl` and `hi.ftl` (`widget-poll-count`, `widget-poll-your-choice`, `widget-votes-visible`, `widget-answer-send`, `widget-answers-heading`, `widget-unknown-heading`, `widget-refused`, `widget-too-large`, `widget-answer-failed`, `widget-poll-button`, `widget-poll-question`, `widget-poll-option`, `widget-poll-add-option`, `widget-poll-remove-option`, `widget-poll-send`, `widget-poll-needs-two`, `widget-poll-options-differ`, `widget-send-failed`).
- **Free-text widget answers provide translation hook points (ML-26).** In `renderGenericWidget`, string answers provide translation hooks (`messageText`) so reader language translations can be displayed.
- **All 18 new English and Hindi widget messages are staged for owner review.**

- **Deal records use a `LocalText` per field (M08C).** Each free-text field of an enquiry, quote and settlement record is a `LocalText` with its own translations. All `LocalText` fields of one record have the same set of translation languages (`translation-set-mismatch` otherwise). This replaces the one `translations` list for these records; `QuoteTranslation` and `RequestPayload` no longer exist. Listings and profiles keep their `translations` list.

Written when the D3b plan of M08D was written (2026-12-03, [slice-d3b-implementation-plan.md](../../milestones/M08D-intents-and-shop/slice-d3b-implementation-plan.md)). The row depends on the plan's question Q1; the owner had not answered when it was written.

- **ML-23: a shop name is found through the offerings it publishes (D3b plan Q1).** The shop name lives in the signed `storefront` record and is stored as written. When an offering is published to a directory, the owner's storefront travels with it, and the directory adds the verified name to the offering's search text, whose search keys the data layer already makes. So a search for `ram kirana` finds the offerings of the shop `राम किराना`. The directory keeps no storefront and has no "shop" hit. A rename reaches a directory only with the next publish of each offering, and each new version spends one unit of the owner's daily publish budget (20 per 24 hours by default); a republish of the same signed version refreshes the name without spending it (owner answer 2026-12-03: option (a')). A publish with no storefront keeps the stored name.

The owner answered the D3b plan's question Q1 on 2026-12-03: (a) and option (a') of Q1, the plan's recommendations. The ML-23 row above holds as written.

Written with the D5 plan of M08D (2026-12-05, [slice-d5-implementation-plan.md](../../milestones/M08D-intents-and-shop/slice-d5-implementation-plan.md)). The owner's answers are below the rows.

- **ML-26: the want display hook point moves to M08F (D5 plan Q7 (a)).** A want never leaves its owner's node in M08D (intents change, IN-6), so no reader sees another person's want before wants are published. D5 builds the offering and storefront display hook points.
- **ML-9: a reader sees another node's product unit (D5 plan Q6 (a)).** A find hit, a browse result and the offering page show the unit's label in the reader's language, next to the price. The merged find hit gains `price` and `unit` from the verified payload.

The owner's answers to the D5 plan's questions (recorded 2026-12-05): Q1 to Q9 (a), each the plan's recommendation. The rows above hold as written.

Written while building D5 (2026-12-06), the Hub half.

- **ML-26: the offering and storefront display hook points are built.** The offering page and each browse result call `recordText` with the card key `offering:<intent_id>`; the shop about text and each section name call it on the shop page; the shop name stays as written. Tests: `crates/roym_web/ui/src/shop/hook_points.test.ts` (the four cases for each hook point, the Hindi action label among them). The planned `hindi-screens.test.ts` case "the shop page, in Hindi" was not written (found at the M08D close-out; backlog row). The want hook point moves to M08F.
- **ML-9: the reader's view of another node's product unit is built.** A find hit, a browse result and the offering page show the unit's label next to the price. Tests: `shop/offering_page.test.ts` (the unit label) and `screens/directory_hit.test.ts` ("a hit shows its price and product unit").

Written while building M08F F2 (2026-12-19):

- **ML-26: the want display hook point is built.** `wants/want_text.ts` calls `recordText` with the card key `want:<intent_id>` for a want's title, summary and description, and both the want search hit and a forwarded want draw through it. Tests: `shop/hook_points.test.ts` (four cases) and `chat/record_forward.test.ts` (a verified forwarded want). The search-box and listing-hit test file is `screens/exchanges_translate.test.ts`.

Written while building M08G G2 (2026-12-29):

- **ML-26: the opinion display hook point is built.** The deal panel and the list of a person's records draw an opinion with one card, which calls `recordText` with the card key `opinion:<record_id>`. Tests: `shop/hook_points.test.ts`.

## Close-out

Before merge, update the living docs (requirements, architecture, user guide) so they describe the result. Then set `status: done` and fill in `living-docs-touched`. Record anything you postponed in [deferred-backlog.md](../../deferred-backlog.md).
