# Roym intents — review

*Reader: the author of the intents change document, the fix session, and the project owner.*

Document: [change.md](change.md). The shop change document has its own review file: [../roym-shop/review.md](../roym-shop/review.md).
Rules for this file: [session-strategy.md](../../session-strategy.md), section "The review file". Finding ids are P1, P2, … and are never renumbered. The ids are shared with the shop review file: P1 to P17 are here, P18 onwards are there.

## Change doc review round 1 — Claude Sonnet 5.5 (Claude Code), 2026-11-30

Checked against the code on `main` at `b953571e` (the branch `docs/roym-intents-change-doc` adds only docs). "change.md:N" is a line of the draft. The intents doc was written by Claude Opus 5.5. The owner's eight answers (2026-11-30) are not reopened. Where an answer leads to a real problem, the finding says so and leaves the choice to the owner.

**Summary:** 1 blocker, 7 major, 9 minor. All 17 are open.

### What was checked and found correct

- **All 40 file:line links in "Facts checked in the code" are correct on `main`.** Each link was resolved by script, and the target line has the named item. Examples: `PaymentTerms` at `listing.rs:77`, `ListingPayload` at `:187`, the four as-listed fields at `:230` to `:243`, `("listing", 1)` at `record.rs:20`, `derive_listing_id` at `:501`, `derive_slot_id` at `:508`, `ready` at `listing/as_listed.rs:124`, `fixed_payment` at `:146`, `terms_from_listing` at `as_listed.rs:105`, `AsListed.variant` at `:45` and its refusal at `:66`, `Answers::Want` at `deal.rs:198`, `require_internal` at `catalog/app.rs:68`, `SCHEMA_VERSION = 5` at `:25`, `WIRE_REACHABLE` at `directory/api.rs:35`, `admit` at `admit.rs:66`, the search reply cap at `gather.rs:23`, the frame cap at `framing.rs:20`, `AppBlobStore` at `app_host/src/lib.rs:272`.
- **The claim "the `catalog` methods are in `roym_catalog/src/api.rs:27` to `:39`" is right.** M08D task.md now says the same.
- **"`directory.publish` refuses only a draft" is right** (`publication_ops.rs:252`). It also would accept a signed want today. The first refusal of IN-6 is needed.
- **"Today an empty payee gives `price-not-fixed`" is right** (`fixed_payment`, `listing/as_listed.rs:146`).
- **The mapping change is correct for the rows it names.** I read `terms_from_listing` (`as_listed.rs:105` to `:200`) and `counterparty_commitment` (`:210`). The only reads of `PaymentTerms` are: `currency` (also `c2.description` through `amount_text`), `amount_minor` (both declared values), `payee`, `methods` and `fees_minor`. Each is covered by the table. For an offering whose price and `currency` entry copy today's `PaymentTerms`, the built value is the same. `accepts` entries other than `currency` are never read. The build is a pure function of one verified payload, so both nodes get the same value.
- **The admit mechanism does what the doc says.** `admit::admit` (`admit.rs:66`) answers `Internal` for any method, and answers `-32013` for a method that is not in the table. The refusal for an unlisted method and for a `VerifiedOnly` method with an anonymous caller are byte for byte equal (test `anonymous_refusal_on_verified_only_matches_unlisted_refusal_byte_for_byte`). A local sibling call (for example `transaction` calling `catalog`) is `Internal`, so the move from `require_internal` to `admit` changes nothing for local callers.
- **The two documents agree on the image limits** (8, 2 MB, 32 KB) and on the admit table rows (`shop.image` D2, `shop.resolve` D3b, `shop.browse` D4).
- **The "Differences" table is right on every row it has.** The task.md line reference is fixed. The blob-store statement is right: all Roym services import `syneroym:blob-store`, and no Roym service calls it.
- **The slice order builds.** D1a (names) → D1b (record) → D2 (admit table, `shop_address`, images) → D3a (variants) → D3b (storefront, `shop.resolve`) → D4 (`shop.browse`) → D5. Each slice only uses fields that an earlier slice added. One exception is in P15.
- **Backlog rows named in task.md section 7 all exist** in `deferred-backlog.md` (service-list translation §10, stale `catalog` comment §12, category group §11, and the others).

### Items that the doc marks `unverified`

- **Blob store hash algorithm — can now be verified.** The hash is SHA-256 of the plaintext (`data_blob/src/object_store_impl.rs:16`, `plaintext_hasher: Sha256`, finished in `provider.rs:78` and `:131`). A blob is stored at `{service_id}/{hash[0..2]}/{hash[2..]}` (`object_store_impl.rs:66`). So a blob belongs to one service. Only `catalog` can read the images that `catalog` wrote. The doc can drop `unverified` here, and the image reference can name `sha256`.
- **How a service learns its own routing id — can be verified, and the answer is "it cannot".** See P2.
- **Image library for `wasm32-wasip2` (shop doc) — cannot be verified by reading.** No image crate is in the workspace. Only a build and a size probe can answer. D2's first step stays right.

### Owner questions — reviewer view

No question was reopened. Each answer has a consequence that the doc does not state:

- **Q1 / Q2 (names):** fine, but the rename reaches more than the Names table lists (P3) and D1a is not names only (P9).
- **Q3 (currency entry):** fine.
- **Q4 (`not_limited` for the whole offering):** fine.
- **Q5 (every `active` offering is shown off the node):** leads to a real problem for offerings that are not open to anyone (P6).
- **Q6 (`shop_address`):** the source of the value is missing (P2).
- **Q7 (`Answers::Want { intent_id, record_id }`):** fine.
- **Q8 (first values for a want):** a `Named` area is free text, so it cannot be checked as approximate (P13).

### Findings

- [ ] **P1 — blocker.** *Where:* IN-3; "The intent record" (`intent_id: content_digest("int_", {issuer, slug})`); `listing_ops.rs:412` (`build_payload`) and `:429`.
  *Problem:* The id of an intent is a digest of the issuer and the slug only. It does not include `kind`. The slug comes from the title (`slug_from_title`) when the caller gives none. So a want and an offering with the same title have the same slug and the same `intent_id`. `intent.set` has no check that the kind of a new version equals the kind of the stored version. The doc says nothing about a change of kind.
  *Failure case:* Bob has an active offering "Honey" (slug `honey`). He saves a want "Honey" for a friend's gift. `intent.set` builds the same `intent_id`, finds the stored row, and writes a new version that supersedes the offering. The offering is now a want. `intent.list` no longer shows it as an offering. The copy in a directory is now stale, and a counterparty's `as_listed` enquiry for the old `record_id` points at a version that is a want. IN-3 ("one identity can hold intents of both kinds, with no role switch") fails for the most natural case.
  *Fix:* Include `kind` in the digest: `content_digest("int_", {issuer, kind, slug})`. The ids change anyway in D1a, so this costs nothing. Also add a refusal `kind-change` in `intent.set` and in the verifier for a version whose `kind` differs from the one it supersedes. Add both to IN-3 with a test (same title, both kinds, two different ids).
  *Status:* Open

- [ ] **P2 — major.** *Where:* IN-16; "How another node finds the shop"; "Facts checked in the code" last bullet; Q6.
  *Problem:* IN-16 says `intent.set` fills `shop_address` "as it fills `conversation_address` today". But `conversation_address` is not computed by the service. It is a free string that the person types into their profile (`ui/src/screens/profile.ts:70`, `profile.set`), and `listing.set` copies it from the profile through the `catalog -> profile` call (`listing_ops.rs:63`) or takes it from the input (`SetListingInput.conversation_address`). I looked for a host interface that tells a service its own routing id. There is none. The `signing` interface answers `signing-did`, which is a key derived from the owner and the service id (`core/src/record_signer.rs:99` to `:112`, `derive_service_identity`). It is a different value from the routing service id. `invocation` answers only the caller. `app-config` is a key-value store with no such key. So `catalog` cannot produce its own routing id. The doc leaves this `unverified` for D2, but it decides whether IN-16 can be met at all.
  *Failure case:* The D2 implementer finds no source. Either `shop_address` becomes a field of `SetIntentInput` that the Hub fills (then it is a free string, as `conversation_address` is), or `shop_address` is added to the profile (then the profile record changes, and the profile review and schema are touched in D2). The doc names neither. The Hub then needs a place where the person (or the deploy plan) gives it.
  *Fix:* Decide before the D1 plan, since D1b adds the field. The consistent choice with `conversation_address` is: the profile carries `shop_address` as it carries `conversation_address`, the Hub reads both from the deploy plan, and `intent.set` copies it with `address_from_profile`. Say so in "How another node finds the shop", add `profile` to the places that change (schema version, `profile.set` input, Hub profile screen), and make `intent.set` refuse an offering when the profile has none (`shop-address-required`). Say what a client does with a wrong value: it gets `-32601` or a timeout from a service that is not a `catalog`, and shows no image. This is safe, since a record read through `shop.resolve` is checked by signature, and an image by hash.
  *Status:* Open

- [ ] **P3 — major.** *Where:* "Names"; "Where intents live and travel"; IN-1; IN-17.
  *Problem:* The rename reaches more places than the two tables list. I counted 297 files that name "listing" outside `docs/`, and `listing_id` in 64 files of `roym_web`, 39 of `roym_core`, 38 of `roym_transaction`, 14 of `substrate`, 7 of `roym_scheduling`, 6 of `roym_federated_query`, 6 of `roym_directory`, 3 of `roymctl` and 1 of `roym_catalog`. These are not in the tables:
  1. `roym_core/src/router.rs:32`: the route row `("listing.", CATALOG, MethodAuth::Owner)`. Without a new row for `intent.`, the Hub cannot call any `intent.*` method (`-32601`). The `shop.` prefix has no row either. This is the Hub's route to local methods, so a `shop.` row is only needed if the Hub calls `shop.*` on its own node (see P18).
  2. `roym_core/src/membership.rs:73`: `ModerationScope::Listing { listing_id }`, and `ListingRef`. This is inside a signed `moderation-decision` record that other nodes verify. Its tag value `listing` and its field `listing_id` are wire fields. IN-1 says no wire field names the record "listing", so IN-1 cannot pass unless this is decided.
  3. `roym_profile/src/app/moderation.rs:71`: `ReportSubject::Listing`, serialized as `"listing"`, and stored in `report` rows of `profile`. `profile` is not in the schema-bump list.
  4. `roym_core/extensions/scheduling.json:12`: the manifest field `listing_id` of the details schema `scheduling/slot@1`. The Hub imports the same file (`ui/src/extensions/registry.ts:7`). The doc names `extension/check.rs:274` only. The schema id `@1` and the manifest `version` must be kept or bumped on purpose.
  5. `conversation`: stored messages hold a record forward with `record_type: "listing"` (`record_forward.rs:19`, `RECORD_FORWARD_TYPES`). After the rename, an old stored forward fails to parse (`UnsupportedRecordType`). `conversation` has `SCHEMA_VERSION = 5` and is not in the bump list.
  6. The Hub's i18n keys (`listing-*`) and Hub card labels. Q2 keeps the word "listing" for people. IN-1 says no "card label" names the record "listing". These two statements cannot both be true (see below).
  *Failure case:* The IN-1 test "lists every name and fails on the old word". It will fail on items 2, 3 and 6 with no decision to guide the fix, or it will be loosened by the implementer until it passes.
  *Fix:* Add items 1 to 5 to the Names table with a decision for each (for example `ModerationScope::Intent { intent_id }` and `ReportSubject::Intent`). Add `profile`, `conversation` and `roym_scheduling`'s manifest to IN-17's bump list. Change IN-1 to say what it covers: record type, method name, wire field, error code, id prefix, and the Fluent key (not the Hub words that Q2 keeps). State that the Hub's visible words are not tested by IN-1.
  *Status:* Open

- [ ] **P4 — major.** *Where:* IN-11; "Variants (IN-11, built in D3a)": "the scope's text is the offering title followed by the variant's attribute labels in the offering's language … and the same rule for each translation".
  *Problem:* `terms_from_offering` is in `roym_core`. It runs inside both WASM guests and the native build. The labels of attribute values (for example "size M") are not in `roym_core`. `Taxonomy` and `AttributeDef` hold codes only (`taxonomy.rs:25` to `:55`). The labels are in the Hub's Fluent files, `ui/src/i18n/taxonomy/en.ftl` and `hi.ftl`. They exist for two languages only, and an offering may carry four translation languages. So the function cannot build the label text. If it used the code (`m`), the text would not be "size M" in any language.
  *Failure case:* The D3a implementer cannot follow the contract. The options are all bad: put labels into `roym_core` (a new data file in every component), read them in the Hub only (then the two nodes build different text, and the check fails for every variant offer), or use raw codes (the person agrees to "kurta — size m" in a language they may not read).
  *Fix:* Make the variant carry its own label as signed text: `Variant.label: LocalText`, written by the owner in the offering's languages (same translation set as the offering, as `deal_terms` does). Then the scope is `title + " — " + variant.label` in each language, with no lookup. Say so in IN-11 and tell the shop doc to define `label` in SH-7 (see P22).
  *Status:* Open

- [ ] **P5 — major.** *Where:* IN-6; IN-15; "The want"; `record_forward.rs:19`; `listing_ops.rs:391`.
  *Problem:* IN-6 lists three refusals (`directory.publish`, `publish-to-source`, no `shop.*` method). The criterion says "a want stays on its owner's node". Other ways exist:
  1. **Record forward.** `RECORD_FORWARD_TYPES` holds the record type that becomes `intent`. A want is of this type, so the Hub can forward it to another person in a chat, and `intent.verify` accepts it. The doc lists the forward as a place that is renamed, and does not say whether a want may be forwarded.
  2. **`intent.list` default.** The doc adds an optional `kind` filter and does not say the default. If the default is "all", then every existing caller of the list (the Hub's listing screen, the publish picker, `publish-to-source`) shows wants.
  3. **Publication limiter.** `listing.set` always counts against the owner's publication budget (`listing_ops.rs:391`, `count_publication: true`, default 20 in 24 hours, `safety.rs:63`). Nothing is published in M08D when a want is saved. Wants would use up the budget of real publications.
  4. **`kind` in the shop's browse query.** SH-11 has `kind: offer | want`. IN-15 says no shop method returns a want. The browse method must refuse or ignore `kind: want`, and the docs do not say which.
  *Failure case:* A person forwards a want in a chat, and a stranger holds a signed record that they meant to keep local. Or an owner who writes 20 wants cannot save an offering for a day.
  *Fix:* In IN-6, add: a want is refused in the record forward (`RECORD_FORWARD_TYPES` takes only `offer` intents; `RecordForwardBody::new` checks the kind), `intent.list` defaults to `offer`, `intent.set` of kind `want` does not count against the publication limiter, and `shop.browse` answers `kind: want` with an empty page. M08F decides whether a want may be forwarded.
  *Status:* Open

- [ ] **P6 — major.** *Where:* Q5 and Decision 5; IN-15; "The admit table of `catalog`", bounds.
  *Problem:* The owner chose (a): every offering with `status: active` is shown to any caller. Q5 names only `open_to: members` as the example. `OpenTo` has four values (`listing.rs:152`): `anyone`, `members`, `referral` and `past-counterparties`. Today an active offering leaves the node only when the owner chooses a directory, or forwards it. After D2, `active` alone makes the offering, its price and its images readable by any caller on the network, without a directory and without a record in any log the owner sees. An offering for `referral` or `past-counterparties` is by its own signed rule not for strangers. Existing active offerings that the owner kept for known people become public at the D2 upgrade, and the Hub gives no sign. The doc says "an owner who wants an offering private keeps it as a draft", but a draft cannot be agreed as listed or quoted, so the owner loses the use of the offering.
  *Failure case:* A teacher has an active offering with `open_to: past-counterparties`, priced for her old students. After D2, anyone with her `shop_address` can read the price and the images. She learns this only when a stranger refers to it.
  *Fix:* The decision (a) can stay. Add to IN-15: an offering whose `relationship.open_to` is not `anyone` is answered only to a `Verified` caller, and only as `status` and title (no price, no images), or not at all, as the owner prefers. If the owner wants all `active` offerings shown, then the Hub must say "visible to anyone on the network" next to the `active` status, and the D2 change must be in the user doc.
  *Status:* Open

- [ ] **P7 — major.** *Where:* IN-15 ("An image read answers only for a hash that such a record names"); bounds "So a stranger's call costs one read of the owner's own store"; "Rate".
  *Problem:* The cost of one anonymous call is stated as "one read". It is not, for three reasons.
  1. To know that a hash is named by an active offering, `catalog` has no index. The backlog says every filtered `query` is a full scan, because the filter binds the JSON path as a parameter and SQLite cannot use the index (`deferred-backlog.md:277`). `ensure_coll` also declares no text fields (`app.rs:48`). So each `shop.image` call scans and parses every active offering, up to 64 KiB of JSON each, to look for one hash. An anonymous caller can repeat it with no limit.
  2. The blob read is `get-blob`, which "buffers the full payload in guest and host memory" (`blob-store.wit`). The record's `bytes` field is written by the owner and is not checked against the stored blob. The cap "3 MiB of JSON" is only as strong as the read. A blob that is larger than the declared size is read in full before the size is checked.
  3. The answer is a base64 string in JSON. A 2 MB image takes about 2.7 MB of base64, and copies of it exist at the same time in the guest (the blob, the base64, the response text). That is a memory use of about 10 MB in a component with a 256 MiB cap, for each parallel call.
  The same scan applies to `shop.browse` (price and attribute filters on an unindexed collection) and to `shop.resolve`.
  *Failure case:* An anonymous client sends 100 `shop.image` calls in parallel for random hashes. Each one scans the whole store, and a real hash makes each one read and encode 2 MB. The owner's node serves the owner's own Hub slowly, with no log line that names a cause.
  *Fix:* (a) Keep a small collection `intent_images` with the hash as the row id, written by `intent.set` and removed by `withdraw`. The check is then one `get`. (b) Read with `open-download` and stop at the declared `bytes` (and refuse a blob whose length differs). (c) Add a per-answer time and memory bound to the doc. (d) Change the sentence "costs one read" to the real cost. (e) The backlog row for the missing rate limit is on the "On approval" list but is not in `deferred-backlog.md` yet (see P16). Put the cost estimate in it. Say what the substrate already limits (the router has a per-peer limit, if one exists) or say that nothing does.
  *Status:* Open

- [ ] **P8 — major.** *Where:* IN-13; IN-15 and the admit table (`shop.browse`: "page size at most 50; at most 2 MiB"); `signed_record/src/envelope.rs:7`.
  *Problem:* A signed record's payload is capped at 64 KiB (`MAX_PAYLOAD_BYTES`). The doc adds, to the same payload, author translations of the three service lists, and (in the shop change) images, attributes, variants and links. The largest service list today is 3 lists × 32 items × 128 bytes = 12 KB. With IN-13, each of up to 4 translation languages can repeat all three lists, so the lists alone can be about 60 KB. Add the title, summary and `deal_terms` texts in five languages, and a valid offering exceeds 64 KiB. `intent.set` then fails at sign time with a payload error, after all validation passed. The doc gives no worst-case size, and no refusal code. (The agreements change did this work for the quote, "about 41 KB".) A second effect: `shop.browse` caps a page at 50 results and 2 MiB. 50 offerings of 41 KB, or of up to 64 KiB, are 2 to 3.2 MiB. The reply can pass its own cap, and the doc does not say what then happens.
  *Failure case:* An owner who fills in the service lists in all languages saves an offering that fails to sign with an error that names no field. Or a browse over a busy shop answers more than 2 MiB and the caller drops it.
  *Fix:* Add to the record rules: a worst-case size table, a refusal code `intent-too-large` in `validate` (not only at sign time), and lower item limits if the translated lists cannot fit (for example the translated lists share one budget). For `shop.browse`, page by bytes: stop when the next result would pass the cap, and return the cursor. Say that in IN-15.
  *Status:* Open

- [ ] **P9 — minor.** *Where:* IN-2; "Tasks" D1a; "Where intents live and travel" (catalog storage row); IN-17.
  *Problem:* IN-2 says D1a is "a PR that contains nothing else" and changes no behaviour. But renaming the id prefix changes every derived id (the digest input includes the prefix, `derive_listing_id`), renaming the key in `derive_slot_id` changes every slot id, renaming the record type changes the signed `record_type`, and the collections `listings` and `listing_history` and the backup section `SECTION_LISTINGS = "listings"` (`roym_core/src/backup.rs:24`) change name. Old stored rows are unreadable. The doc puts `SCHEMA_VERSION` 5 → 6 in IN-17, which is built in D1b. D1a would then ship a build that silently ignores the old collection, with no version bump.
  *Fix:* Say D1a bumps every changed `SCHEMA_VERSION` (catalog, directory, transaction, scheduling, profile, conversation), and that IN-2 means "no behaviour change except the names and the values derived from them". Tell the D1a plan to run `mise run build:roym` before the parity run (the WASM side loads pre-built components).
  *Status:* Open

- [ ] **P10 — minor.** *Where:* "Price and in-return terms" (`AcceptEntry`: `payee: string // 1..256 bytes`); "Complete terms" (`no-currency-accepted` when "a `currency` entry with an empty payee"); `listing.rs:397`.
  *Problem:* Today only an upper bound is checked on the payee (`p.payee.len() > MAX_PAYEE_LEN`). An empty payee is valid, and the empty case is handled in `fixed_payment` only. The new text says the payee is 1 to 256 bytes. If `validate` enforces 1 or more, then the `ready` branch for an empty payee can never run, and an offering that has a price and methods but no payee (valid today, used for the plain enquiry path) cannot keep its methods. If `validate` keeps today's rule, then "1..256" is wrong.
  *Fix:* Choose one. The simpler: `payee` is 0 to 256 bytes in the entry as today, and an empty payee gives `no-currency-accepted`. Fix the comment in the `AcceptEntry` block. Add a unit test for the empty-payee entry.
  *Status:* Open

- [ ] **P11 — minor.** *Where:* IN-4; IN-5; IN-13; "Rules (IN-5)".
  *Problem:* IN-4 says "each refusal has its own code" and the text names `accepts-duplicate-kind` and `price-required`. Missing codes: more than 3 entries, an empty `goods-or-service` list, more than 8 categories, a bad method code, a payee that is too long, a currency that is unknown. IN-5 names no code at all (budget with an unknown currency, `gives` with 0 or more than 3 entries, an empty description, a close time in the past, a window that ends before it starts). A test needs a code to assert. Also: IN-5's "limits of Q8" and IN-6's "no wire-reachable `catalog` method returns a want" need the want to be reachable in a test, but "Hub shows wants only in M08F" and `roymctl` has no `intent` command in M08D ("`roymctl roym browse` is the first command that reads intents"), so the doc must say how a want is saved in the e2e tests (a raw JSON-RPC call in the test harness is enough).
  *Fix:* Add one table of refusal codes, with the `error.data.code` of each, for `intent.set`. Say which test harness saves a want.
  *Status:* Open

- [ ] **P12 — minor.** *Where:* IN-3; IN-9; "The fields of each kind"; `listing.rs:226` to `:243`.
  *Problem:* `acceptance`, `not_limited` and `instant_cap` have serde defaults (`confirm-first`, `false`, `20`) and are skipped when they hold the default. A payload that carries the default value has the same bytes as one that omits the field. So a verifier cannot tell "a want that sets `instant_cap: 20`" from "a want that says nothing". `field-not-for-kind` can be checked on the `intent.set` input (where the fields are `Option` or the input is raw JSON), but not on a payload read from an envelope. `SetListingInput` today uses `deny_unknown_fields` with non-optional `acceptance` and `instant_cap` defaults.
  *Fix:* Say where the check runs. For the input, `SetIntentInput` takes these as `Option` and refuses `Some` on a want. For a verified payload, a want with a non-default value is refused, and a default value is accepted (it equals absence). Add both cases to the IN-9 test.
  *Status:* Open

- [ ] **P13 — minor.** *Where:* Q8, Decision 8; IN-5; VX-4.
  *Problem:* Decision 8 allows "one `Named` area". `Area::Named` holds a free `label` of up to 128 bytes and an optional `code` (`area.rs:29`, `MAX_NAMED_LABEL_LEN`). Nothing can check that a label is approximate: "12 Rose Lane, Pune" is a valid label. The doc says "Rounding in the record, not only in the Hub, means a client that sends exact coordinates is refused". That holds for `Circle`. It does not hold for `Named`.
  *Failure case:* A client (or a person typing in the area field) puts a street address into a `Named` label. In M08F that is published as the want's area.
  *Fix:* The decision can stay. Add a rule for `Named`: it needs a `code` (a known area code, checked by shape) and the label is shown only as the Hub's display text. Or refuse a label that has a digit-and-letter pattern of a street address and say in the doc that this is only a guard. Say that a person's free text is not checked, and that the Hub warns.
  *Status:* Open

- [ ] **P14 — minor.** *Where:* "Differences from the overview and sibling changes".
  *Problem:* Differences the table does not list:
  1. IM-2 says a want carries "a category". The record has 1 to 8 `categories` (the common field). IM-3 says "O's category is W's category or under it". With several categories, the doc must say whether one match is enough.
  2. IM-3 and IM-21 use the offering's "validity dates". The intent record has no validity or expiry field. M08F will need one, or must drop the rule.
  3. The overview says a want is published, and VX-4 is about a "public" want. Fine, but IN-5's `closes_at_secs` is relative to signing (`at most 90 days after signing`). Say which clock: the envelope's `issued_at_secs`.
  4. `Answers::Want` is listed (row 4), but `Answers` of the other kinds (for example the bid answer on an offering) are not mentioned, so a reader cannot tell if they change.
  *Fix:* Add rows 1 and 2 to the table (with the document that is updated and when). Add the clock to IN-5.
  *Status:* Open

- [ ] **P15 — minor.** *Where:* "The intent record" (`shop_address: string // new, IN-16; offerings only`); Tasks D1b and D2; IN-16.
  *Problem:* The record block shows `shop_address` as a required string. IN-16 is built in D2, and D1b builds the record. In D1b nobody can fill the field (see P2), so D1b either carries an empty string or a second change of the record in D2 (a field change under a signed type, with no version bump). IN-16 also says "every storefront carries `shop_address`", but the storefront is defined in the shop change, so the criterion's owner is split.
  *Fix:* Mark the field `Option` in D1b and make it required by `intent.set` in D2. Say in the IN-16 row that the storefront half is tested in the shop change's SH-8, and name it in the ownership table.
  *Status:* Open

- [ ] **P16 — minor.** *Where:* "Tasks → On approval"; front matter `demo:`; "Close-out".
  *Problem:* (a) The owner has answered, but the two "On approval" tasks are not done: there is no backlog row for "`shop.*` has no per-caller rate limit" and the row "Agree as listed refuses some offerings" (`deferred-backlog.md:586`) does not name offerings that accept no currency (Q3). (b) `demo:` names story 50. Story 70 is declared in task.md as the shop story, and it shows part of IN-14 to IN-16. If the shop doc owns story 70, the shop front matter needs `demo:` (see P25).
  *Fix:* Do (a) in the D0 PR. For (b), see P25.
  *Status:* Open

- [ ] **P17 — minor.** *Where:* "Size of the components".
  *Problem:* The text says D1b "counts as new record code (limit 15%)" because every Roym component links `roym_core`. task.md says a component with no new record code may grow by 40 KB only. If every component gets 15% for D1b, the 40 KB rule means nothing for `profile`, `scheduling`, `web` and `conversation`, which gain no record code that they use. Also the start values list only `catalog` and `directory`.
  *Fix:* Say per slice which components count as having new record code (D1b: `catalog`, `directory`, `transaction`; the others stay on 40 KB), and copy all start values from the C7b table into the D1 plan.
  *Status:* Open
