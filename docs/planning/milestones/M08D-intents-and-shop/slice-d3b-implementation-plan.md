# M08D slice D3b — Storefront, collections and links: implementation plan

*Reader: the developer (or AI) who builds slice D3b, and the project owner,
who answers the questions in section 2.1. You do not have the planning
conversation. This plan is meant to stand alone.*

**Status: plan written, 2026-12-03, by Claude Opus 5.5 (Claude Code). The
owner answered section 2.1 on 2026-12-03: Q1 to Q5 are (a), the plan's
recommendation (Q5 accepts the limits as written). Q6 is (a), two PRs,
because the split is convenient for the coding agent and the reviewers
(see "Owner answers" under Q6). The change docs record the same answers.**

**Base.** Every link was checked on `main` at `842b9e0f` (2026-12-03). That
tree holds slice D3a (PR #411, merged as `842b9e0f`). [status.md](status.md)
marks D3a "Merged". Step S0 checks the links again when the branch is cut
for the code. Links are relative to this folder.

**Dependencies.** [task.md](task.md), section 4: D3b comes after D3a, and
nothing runs beside it. D1, D2 and D3a are "Merged" in
[status.md](status.md). Their reviews have 0 open items. The owner answered
section 2.1 on 2026-12-03. The code work starts after a different tool
reviews this plan.

**Size and PRs.** task.md sizes D3b as M. Checked against the code, it is
about 1,700 lines of production code (`roym_core` 470, `catalog` 430,
`directory` 60, Hub 740) and about 1,600 lines of tests. That is more than
D3a (about 1,000 and 1,300). The owner chose two PRs (Q6 (a)): **D3b1** (the node: link, storefront, links,
`shop.resolve`, the shop name in the directory index, steps S1 to S7) and
**D3b2** (the Hub, story 70, the living docs, steps S8 to S11). Branch for
this plan: `feat/m08d-d3b-storefront`, cut from `main` at `842b9e0f`. No PR
is open yet; the first D3b PR is expected to be #412.

## 0. Read first, and the rules

- `AGENTS.md`. The rules this slice touches most:
  - `mise run verify` before you finish (background job, about 20 minutes,
    no `--skip` in the final run).
  - No planning ids in code, comments, test names or `.wit`, `.toml`,
    `.json`, `.ftl` files: no "M08D", "D3b", "SH-9", "IN-15", "Q4",
    "D-D3b-2" or review ids. ADR numbers are allowed.
  - Comments never cite size rules.
  - **File size.** Production files at most 800 lines (the Hub's `.ts`
    files too, by review). New test `.rs` files at most 800 lines. Files on
    `xtask/oversized-test-files.txt` may not grow (section 7.3). The Hub's
    `screens/listings.ts` is exactly 800 lines today: step S8 moves code
    out before anything is added.
  - **Function size.** `clippy::too_many_lines` at 100. Add no suppression.
  - **Module layout.** `foo.rs` beside `foo/`, never `mod.rs` in `src/`.
  - **Ports.** Two-node tests use the shared harness
    (`crates/substrate/tests/common`), never a port literal.
  - **Look for an existing helper before writing a new one.** The
    storefront write path has the same shape as the intent write path
    (sign a draft, write the pointer row, then the history row). Step S3
    moves the shared parts out of `intent_ops.rs` and both paths call them
    (section 7.3, "Duplication").
  - The import clean-up pass, the deferred backlog, the living-docs
    close-out, the demo close-out and the ratchet updates.
  - Every `roym_*` crate change needs `mise run build:roym` before you
    trust a parity run ([task.md](task.md), section 1).
  - Keep the shell's working folder at the repository root. A `cd` into
    `crates/` makes a stray `crates/.claude` folder that breaks `cargo`.
  - Do not commit on `main`.
- [task.md](task.md): section 3 (D3b), section 1 (component size limit,
  shared parts W2, W3 and W4), section 4 (order), section 7 (backlog rows).
- The shop change: [roym-shop](../../changes/roym-shop/change.md). It owns
  SH-1, SH-8, SH-9, SH-10 and SH-17, "Storefront and collections", "Record
  links" and "How a client reaches another person's shop". Its
  `## Deviations` section wins over its main text.
- The multilingual change:
  [roym-multilingual](../../changes/roym-multilingual/change.md). It owns
  ML-23 (a shop name in any script) and "Names in any script".
- The intents change: [roym-intents](../../changes/roym-intents/change.md).
  task.md does not name it for D3b, but it owns the bounds of every method
  in `catalog`'s admit table (IN-14, IN-15, "The admit table of
  `catalog`"), the kind table ("The fields of each kind"), the names table,
  and IN-17 (schema versions). Its Tasks list has "D3b: `shop.resolve`
  added to the table, inside IN-15's bounds". So the rows about those parts
  go there.
- The D3a plan ([slice-d3a-implementation-plan.md](slice-d3a-implementation-plan.md))
  for the layout after D3a, and all three review files. Section 7.6 says how
  this plan avoids the kinds of findings they hold.

### Terms used in this plan

- **Record link:** a text that names one signed record:
  `roym:<owner-did>/<record-type>/<record-id>`. It names no host and no
  address, so it stays valid when the owner moves to another node.
- **Storefront:** a signed record that describes one person's shop as a
  whole: a name, an about text, images, collections and featured
  offerings. Each person has at most one current storefront.
- **Collection:** a named section of one shop, such as "Summer" or "Kids":
  a name and an ordered list of the owner's own offering ids.
- **Featured offerings:** up to 8 of the owner's offering ids, shown first.
- **Link (on an offering):** one entry `{ relation, link, shop_address? }`.
  `relation` says how the target relates (`related`, `accessory`,
  `alternative`, `part-of`). `shop_address` is the **hint**: the routing id
  of the target owner's `catalog`, needed when the target belongs to
  another person.
- **Resolve:** read the current version of a linked record from its owner's
  node with `shop.resolve`, then verify it (signature, owner DID, record
  id).
- **Shop address:** the routing id of a person's `catalog` service (IN-16).
- **Save-time check:** a check that only the owner's node runs, in
  `intent.set` or `storefront.set`, before it signs. **Shape check:** a
  check in `validate`, which every node runs when it verifies a record.
- **Search key:** the folded, transliterated form of a text that the data
  layer's FTS5 index stores next to it, so `ram` finds `राम`
  (multilingual change, "Search").

## 1. What D3b does, in one paragraph

After D3b, a person can describe their shop: a name in any script, an about
text, images, sections ("collections") of their own offerings, and up to 8
featured offerings. This is a new signed record, `storefront`, one per
person, kept in their `catalog`. An offering can link to other offerings
with a record link and a relation code; a link to another person's offering
carries that person's shop address as a hint. A new wire method on
`catalog`, `shop.resolve`, answers the current version of one active
offering or of the storefront for a record link, so any node can read a
linked record and verify it. The buyer's node calls it through
`directory.shop-call`. When an offering is published to a directory, the
owner's shop name goes with it into the directory's text index, so a search
for the shop name in another script finds the shop's offerings (Q1 (a)).
In the Hub, the owner gets a "Your shop" panel and a "Related listings"
part in the listing editor. A buyer sees nothing new until D5 adds the shop
page.

## How this is shown to an end user

D3b, the person who offers something (Bob):

- Bob opens "Listings". At the top he sees a new panel, "Your shop".
- He types a shop name, "बॉब के कुर्ते", a short "About" text, and adds a
  photo of his stall.
- He adds a section "Summer" and ticks his "Cotton kurta" for it. He also
  ticks the kurta as "featured". He saves. The panel says the shop is
  visible to anyone who has his shop address.
- In the listing editor of his "Cotton kurta", a new part "Related
  listings" lets him pick his "Cotton scarf" as an "accessory".
- He publishes the kurta to a directory again.

D3b, the person who looks (Alice):

- Alice types "bob ke kurte" in the directory search. She finds Bob's
  "Cotton kurta", because the search now also looks at the shop name, in
  any script. She sees no shop page yet: D5 adds the shop page, the
  sections and the related listings.

How a developer can see it work:

- `cargo nextest run -p syneroym-roym-core link storefront`: the link
  grammar, each refusal, and the storefront's shape rules.
- `cargo nextest run -p syneroym-substrate --test roym_shop_e2e
  a_link_to_another_persons_offering_resolves_and_verifies`: node A's
  offering links to node B's offering; node A resolves the link at node B's
  shop and verifies the answer.
- `mise run demo`: story 70 shows Bob naming his shop and adding a section,
  then Alice's node reading Bob's storefront and finding the kurta by the
  shop name in Latin letters.

## 2. Points for the owner

### 2.1 Questions

Each question has options and a recommendation. A decision that a change
doc or task.md already records is not asked again (section 5 lists the ones
this plan follows).

#### Q1. Where does a shop name get its search keys (the rest of ML-23)?

task.md says "the shop name has search keys, so a name in any script is
found". The search keys come from the data layer: a collection declares a
text field, and the FTS5 index stores its key (as the contacts list does
for `display_name`, [roym_profile app.rs:59](../../../../crates/roym_profile/src/app.rs#L59)).
So the name must sit in a collection that someone searches. Today the only
search over other people's records is the directory's `search_index`, whose
one text field `text` holds an offering's title, summary, categories and
translations ([search_ops.rs:78](../../../../crates/roym_directory/src/app/search_ops.rs#L78)).
No slice of task.md publishes a storefront to a directory.

- (a) **The name travels with each publish.** `directory.publish-to-source`
  reads the owner's current storefront from `catalog` (a sibling call it
  already makes for the offering) and sends its envelope next to the
  offering's. The directory verifies it (same issuer as the offering),
  keeps the name in the publication row, and adds it to the offering's
  index `text`. A search for the shop name, in any script, finds the shop's
  offerings. No new collection, no new hit shape. A changed name reaches
  the directory with the next publish of each offering.
- (b) **Defer the search keys to D4.** D3b stores the name as written and
  tests that. D4, which already adds columns to the directory index,
  decides how a shop name is searched.
- (c) **Publish the storefront as its own record.** `directory.publish`
  takes a storefront, the directory keeps one per member in a new
  collection with `name` as a text field, and search answers a new kind of
  hit, "shop". The Hub must draw the new hit (D5).
- **Recommendation: (a).** It closes the backlog row with a real search
  and no new machinery: the existing index, the existing publish path and
  the existing search answer. (b) moves work to D4, which is already L.
  (c) adds a collection, a hit kind and a Hub view for one name. The cost
  of (a) is two things: a stale name until the next publish of each
  offering, and one unit of the owner's publish budget at that directory
  for each publish (20 per 24 hours by default). A shop with more than 20
  offerings cannot refresh every name in one day. A backlog row records
  the stale name (section 8), and the ML-23 deviation records the budget
  cost.

  **Review round 1 added option (a').** As (a), and a republish whose
  `record_id` equals the stored row's `record_id` refreshes the row's
  `shop_name` and search text without `check_rate_limit` or
  `record_publication_and_prune`: the offering bytes are unchanged, so the
  directory does not grow. **Owner answer: (a'), 2026-12-03.** The plan
  builds it (D-D3b-6), because it changes no stored offering and only
  stops one needless budget spend. The cost text above applies to a new
  version.

#### Q2. How does a Hub user link to another person's offering?

The record and `intent.set` accept a link to anyone's offering, with a
shop address hint. The question is the Hub's form in D3b. A person can only
link to another person's offering if the Hub knows that offering's link and
shop address; the Hub gets both from a verified offering.

- (a) **Own listings only in D3b.** The "Related listings" part offers the
  person's own listings in a list. Links to other people's offerings come
  with D5's offering page, as a "Link from my listing" action that reads the
  link and the hint from the verified offering. The node and the API take
  both kinds now; the Rust tests cover both.
- (b) **A text field now.** The person pastes a record link and a shop
  address into two fields.
- **Recommendation: (a).** (b) asks a person to copy an address and an id,
  which SH-16 rules out for the actions on an offering, and the Hub has no
  place yet that shows another person's record link. D3b still builds the
  Hub's resolver for another person's link (`records/resolve.ts`), with its
  tests, so D5 only calls it.

#### Q3. Where is the storefront editor in the Hub?

- (a) **A "Your shop" panel at the top of the Listings tab.** Collections
  and featured offerings are picked from the person's own listings, which
  this tab already lists.
- (b) **A new tab, "Shop".** A 13th tab, next to "Listings".
- **Recommendation: (a).** The editor needs the list of the person's own
  listings, which the Listings tab already loads, and the person thinks of
  the shop and its listings together. The panel is its own file
  (`listings/storefront_editor.ts`), so `screens/listings.ts` gains only
  the call (after step S8 moves code out of it).

#### Q4. What is the record id of a storefront in a link?

A record link has a record id. An offering's id is its `intent_id`. A
person has at most one current storefront.

- (a) **The fixed id `main`.** `roym:did:key:z6Mk…/storefront/main`. Any
  client can write the link from the owner's DID alone, with no
  computation. A later change could allow more than one storefront per
  person with other ids.
- (b) **A derived id**, `content_digest("sfr_", {issuer})`, as an offering
  id is derived. A client must compute the digest (canonical JSON and
  SHA-256) to write the link.
- **Recommendation: (a).** D5's shop page starts from a directory hit, which
  names the owner's DID and shop address. With (a) the Hub writes the link
  directly. (b) adds a digest in the Hub for no gain: there is only one
  storefront.

#### Q5. The first limits

| Limit | Value | Why |
| --- | --- | --- |
| shop name | 1 to 128 bytes, not only white space | as a profile's `display_name` (`MAX_DISPLAY_NAME_LEN`) |
| about text | at most 2,048 bytes in each language | as an offering's summary |
| images | at most 8 | as an offering (SH-1) |
| collections | at most 16 | one screen of sections |
| collection name | 1 to 64 bytes in each language | a section heading |
| offerings in one collection | at most 32, no id twice | keeps the record far under 64 KiB: 16 × 32 ids of about 56 bytes is about 29 KB |
| featured offerings | at most 8, no id twice | one row on a page |
| links on an offering | at most 16, no pair of relation and link twice | one list on a page |
| record link text | at most 256 bytes | a `did:key` is about 56 bytes, an `intent_id` about 56 |

Every storefront also passes the signed-size check (64 KiB) at save, as an
offering does (IN-18).

- (a) Accept these values.
- (b) Change some of them.
- **Recommendation: (a).** Each value is far above what a small shop needs
  and keeps the record under the signed-size limit.

#### Q6. One PR or two?

- (a) **Two PRs.** D3b1: the node (steps S1 to S7). D3b2: the Hub, story 70
  and the living docs (S8 to S11). Each passes `mise run verify`. D3b2
  starts when D3b1 is merged.
- (b) **One PR**, as D3a.
- **Recommendation: (a).** About 3,300 lines of code and tests is much more
  than D3a. The node half stands alone: every wire change has its Rust
  tests, and nothing in the Hub calls the new methods until D3b2. M08A's A1
  and D1's split showed that smaller PRs get better reviews.

### Owner answers (recorded 2026-12-03)

- Q1 to Q5: (a), each the plan's recommendation. Q5 accepts the limits as
  written.
- Q6: (a), two PRs. The owner asked for two PRs only if they are really
  convenient for the coding agent and the reviewers (context size and
  drift). They are, for these reasons:
  - **No shared code files.** D3b1 changes Rust crates and Rust tests.
    D3b2 changes the Hub's TypeScript, the `.ftl` files and story 70. The
    only files both touch are docs, and both only add rows there.
  - **Less drift, not more.** D3b2 starts from a merged `main` whose wire
    shapes are fixed and tested. The Hub coder reads finished Rust code,
    not code that is still changing in the same branch.
  - **Smaller context.** Each half is about 1,500 to 2,200 lines of code
    and tests, against about 3,300 for one PR. D3a, at about 2,300 lines,
    needed four code review rounds. A reviewer of D3b1 checks the wire and
    the bounds; a reviewer of D3b2 checks the screens and the story.
  - **The cost is small.** One more `mise run verify` run (about 20
    minutes) and one more review cycle. Story 70's new step needs both
    halves, so it goes in D3b2, as planned.
- Q1's option (a'): accepted, 2026-12-03. A republish of the same signed
  version refreshes the shop name without spending the publish budget
  (D-D3b-6).

### 2.2 Points found while reading

1. **`catalog` has one admit row today.** `WIRE_REACHABLE` holds only
   `shop.image` ([api.rs:29](../../../../crates/roym_catalog/src/api.rs#L29)).
   `invoke` already calls `admit::admit` with it
   ([app.rs:88](../../../../crates/roym_catalog/src/app.rs#L88)). Adding
   `shop.resolve` is one row. The off-node probe reads the table itself
   ([contract.rs:197](../../../../crates/roym_web/tests/method_contract/contract.rs#L197)),
   so it covers the new row with no change. The count assert
   `table.len() == 17` ([contract.rs:53](../../../../crates/roym_web/tests/method_contract/contract.rs#L53))
   becomes 21, and the comment above it names `shop.image` alone.
2. **The two-node probe names "only `shop.image`".** `a_stranger_reaches_only_shop_image`
   ([roym_shop_e2e.rs:243](../../../../crates/substrate/tests/roym_shop_e2e.rs#L243))
   lists the local-only methods by hand. It must add the three
   `storefront.*` methods, check `shop.resolve` too, and be renamed
   `a_stranger_reaches_only_the_shop_reads`.
3. **The buyer's call has a table.** `SHOP_CALL_METHODS` holds
   `("shop.image", 768 * 1024)` ([method/shop.rs:87](../../../../crates/roym_core/src/method/shop.rs#L87)).
   `directory.shop-call` looks the method up there and refuses any other
   name ([shop_call.rs:31](../../../../crates/roym_directory/src/app/shop_call.rs#L31)).
   Adding `("shop.resolve", 256 * 1024)` is the whole buyer-side change.
4. **The image owner entry names only an offering.** `Owner { intent_id,
   shown }` ([image_ops.rs:52](../../../../crates/roym_catalog/src/app/image_ops.rs#L52)).
   The intents doc says an owner entry names "an `intent_id`, or
   `storefront`" ("The admit table of `catalog`"). `shop.image`'s serving
   check reads only the `intents` row of each owner
   ([shop_ops.rs:82](../../../../crates/roym_catalog/src/app/shop_ops.rs#L82)).
   D3b renames the field `owner_id` and teaches the check to read the
   storefront row for the owner id `storefront` (D-D3b-5).
5. **The write path is intent-only.** `write_version`
   ([intent_ops.rs:312](../../../../crates/roym_catalog/src/app/intent_ops.rs#L312))
   signs with `sign_offering_draft` (`:181`), writes with
   `persist_offering_records` (`:224`), and reads the person's addresses
   with `addresses_from_profile` (`:84`). `resolve_principal_and_owner`
   (`:106`) is shared by nothing else. The storefront needs the same steps.
   Step S3 moves the signer, the principal lookup and the profile read to
   `app/signed_write.rs` and `app/profile_addresses.rs`, so both write paths
   use one copy. `intent_ops.rs` is 653 lines; it shrinks.
6. **The save-time check must stay out of `before_signing`.** D3a's plan
   review P1 found that `intent.withdraw` runs `checks::before_signing`
   through `write_version`. A link check that reads the taxonomy of
   relation codes or the node's own offerings must run in `intent_ops::set`
   only, next to `check_attribute_types`
   ([checks.rs:27](../../../../crates/roym_catalog/src/app/intent_ops/checks.rs#L27)),
   or an owner could not withdraw an offering whose linked offering was
   removed.
7. **A schema version is asserted as a literal.** Parity scenario 117
   asserts the directory's bundle version as `8`
   ([directory.rs:717](../../../../crates/roym_web/tests/dual_build_parity/directory.rs#L717)).
   D3b bumps the directory (section 3.2), so step S6 makes the test read
   `DIRECTORY_SCHEMA_VERSION`, as D3a's R10 and R14 did for `catalog`.
   `catalog`'s version is already read from the constant everywhere
   (`fixtures.rs:148`, `roym_conversation_e2e.rs:46`).
8. **The catalog bundle has one section.** `catalog.export` collects
   `SECTION_INTENTS` only ([backup.rs:42](../../../../crates/roym_catalog/src/app/backup.rs#L42)),
   and `import` refuses any other section name (`:72`). The storefront is
   the owner's own signed record, so it goes into the bundle as a new
   section `storefronts`. Images stay out of the bundle (D2 plan Q5 (a)).
9. **No `roym:` text exists yet.** Neither `roym_core` nor the Hub has a
   record link parser. The Hub already reads JSON files of `roym_core` in a
   test (`import.meta.glob("../../../../roym_core/extensions/*.json")` in
   `extensions/registry.test.ts:20`). So one file of test vectors can drive
   both parsers (D-D3b-1).
10. **`is_did_key` accepts any text after `did:key:`**
    ([person.rs:120](../../../../crates/roym_core/src/person.rs#L120)). The
    link grammar needs a stricter DID part (no `/`, a bounded length), so
    the grammar states its own rule for it.
11. **The route table has no `storefront.` row.** Owner methods reach
    `catalog` through `("intent.", CATALOG, Owner)` and `("catalog.", …)`
    ([router.rs:32](../../../../crates/roym_core/src/router.rs#L32)). D3b
    adds `("storefront.", CATALOG, MethodAuth::Owner)`. `shop.resolve` gets
    no route row: the Hub reads its own records with local methods, as for
    `shop.image`.
12. **`screens/listings.ts` is exactly 800 lines.** Any line added there
    needs a move first (step S8).
13. **A link's DID can be the owner's DID, which the verifier does not
    know.** `IntentPayload::validate` is payload-only; the issuer is known
    only in `verify_envelope` ([intent.rs:542](../../../../crates/roym_core/src/intent.rs#L542)).
    So the rules "a hint is required for another person's link" and "an
    offering does not link to itself" are save-time checks in `catalog`,
    where the owner's DID is known (D-D3b-3).

### 2.3 Deviations written now

This plan differs from the change docs in the places below. Each row is
written now in the `## Deviations` section of the doc that owns the
criterion or the design, in a block "Written when the D3b plan was written
(2026-12-03)". A row that depends on an owner answer names the question.

- [roym-shop](../../changes/roym-shop/change.md): SH-10's exact grammar and
  the storefront id `main` (Q4); the storefront's fields and limits (Q5);
  SH-9's save-time checks and the relation code as a token; links to
  another person's offering in the Hub with D5 (Q2); SH-1's storefront owner
  entry; SH-17's `shop.resolve` input, answer and code; the storefront has
  no status; the shop name in the publish input (Q1).
- [roym-intents](../../changes/roym-intents/change.md): IN-15 for
  `shop.resolve` (one not-found answer for every case, no schema write);
  the kind table's `links`; the owner entry's rename; the `storefront.`
  route row and three local methods in the names table; IN-17's bumps
  (`catalog` 10, `directory` 9).
- [roym-multilingual](../../changes/roym-multilingual/change.md): ML-23's
  shop name is found through the offerings it publishes (Q1).

## 3. What D3b meets

### 3.1 Criteria

| Criterion | Owner doc | Part | How D3b meets it |
| --- | --- | --- | --- |
| SH-1 | shop | the storefront | `StorefrontPayload.images` (at most 8), with the same reference, upload methods and stored check as an offering; `shop.image` serves a hash the current storefront names. |
| SH-8 | shop | all | The `storefront` record: name, about, language, images, collections, featured offerings and `shop_address` (copied from the input or the profile, as IN-16 does for an offering). `storefront.set`, `.get`, `.verify`. |
| SH-9 | shop | all but the Hub's link to another person (Q2) | `IntentPayload.links`; the hint; the save-time checks; the Hub resolver; the two-node test of a link to another person's offering, resolved and verified. |
| SH-10 | shop | all | `roym_core::link` and the Hub's `records/link.ts`, one grammar, one set of test vectors. |
| SH-17 | shop | `shop.resolve` | `directory.shop-call` accepts `shop.resolve` with a 256 KiB cap. |
| IN-14, IN-15 | intents | `shop.resolve` | The admit row; the bounds of D-D3b-4; the probe tests. |
| IN-17 | intents | D3b's bumps | `catalog` 10, `directory` 9 (section 3.2). |
| ML-23 | multilingual | the shop name (Q1 (a)) | The name is stored as written; the directory finds an offering by its shop name across scripts. |

Not in D3b: the shop page, the offering page and the display of links and
collections to a buyer (D5); the browse query (D4); the translation hook
point for storefront display (D5, ML-26).

### 3.2 `SCHEMA_VERSION` (IN-17)

The rule of the D1 plan, section 3.3: a service bumps when a stored row
that it writes changes its shape.

| Service | Today | D3b | Why |
| --- | --- | --- | --- |
| `catalog` | 9 ([app.rs:31](../../../../crates/roym_catalog/src/app.rs#L31)) | 10 | new collections `storefronts` and `storefront_history`, a new bundle section, the stored record gains `links`, and the image owner entry's field is renamed |
| `directory` | 8 ([directory.rs:23](../../../../crates/roym_core/src/directory.rs#L23)) | 9 | `PublicationRow` gains `shop_name` and `storefront_issued_at_secs` (Q1 (a)); `reindex` reads both |
| `profile`, `transaction`, `scheduling`, `conversation`, `web` | — | — | nothing stored changes. `transaction` reads an offering's payload, and an unknown `links` field is a new optional field there |

With Q1 (b), the directory does not bump.

## 4. Behaviour-change audit

**Wire changes (between nodes).**

- A new record type, `storefront`, version 1, in `RECORD_TYPES`
  ([record.rs:18](../../../../crates/roym_core/src/record.rs#L18)).
  Subject: the owner's DID. One current version per person; an edit is a
  new envelope with `supersedes`.
- The intent payload gains `links` (offerings only, at most 16). It is left
  out of the JSON when empty, so an offering without links signs the same
  bytes as before, and the golden terms file does not change. `validate`
  (every verifier) refuses a want with links (`field-not-for-kind`, field
  `links`) and checks the shape of every link (D-D3b-3).
- `catalog`'s admit table gains `shop.resolve` (`Open`). Input
  `{ link }`; answer `{ envelope }`. Every case that is not a current
  active offering or the current storefront of this node's owner answers
  the same `record-not-found` (D-D3b-4).
- `shop.image` also serves a hash that the current storefront names.
- `directory.shop-call` accepts `shop.resolve` (cap 262,144 bytes).
- With Q1 (a): `directory.publish`'s input gains an optional `storefront`
  envelope. A directory checks it and adds the shop name to the offering's
  index text. An older directory ignores the field (the input type never
  refuses unknown fields, [method/directory.rs:1](../../../../crates/roym_core/src/method/directory.rs#L1)).
  A newer directory that gets no storefront keeps the shop name it held
  before (D-D3b-6).

**Local method changes.**

- New on `catalog`, local and owner-only, through a new route row
  `("storefront.", CATALOG, MethodAuth::Owner)`: `storefront.set`,
  `storefront.get`, `storefront.verify`.
- `intent.set` takes `links`, and runs the save-time link checks
  (`link-relation`, `link-target`, `link-hint-required`, `link-unknown`).
  When the saved version is active, a link to the owner's own offering must
  name an active offering; a draft may link to a draft. `intent.withdraw`
  never runs these checks.
- `storefront.set` names only active offerings of kind `offer` in its
  collections and featured list (`storefront-intent-unknown`). A later
  withdrawal may leave the id in place.
- `catalog.export` writes a second section, `storefronts`; `catalog.import`
  reads at most one row with the id `main`, verifies it and updates the
  image owners.
- With Q1 (a): `directory.publish-to-source` reads the storefront with one
  more sibling call (`storefront.get`) and sends it with the offering. A
  node with no storefront sends none.

**Visible behaviour changes (Hub, D3b2).** The Listings tab shows the "Your
shop" panel (Q3 (a)). The listing editor has a "Related listings" part with
the person's own listings (Q2 (a)). A directory search finds an offering by
its owner's shop name (Q1 (a)).

**Stays the same.** Every other method, code and answer; an offering
without links and its built terms (the golden file); `directory.search`'s
answer shape; the publication limit (a storefront does not count as a
publication); `shop.image`'s answer for an offering's image; the Hub's
search result card; every existing Fluent key; the agreement and
conversation paths.

**Grows with no cap.** A collection can name an offering that is later
withdrawn. The storefront keeps the id; `shop.resolve` answers
`record-not-found` for it, and D5's page skips it. Section 8 records it.

## 5. Decisions this plan makes

Decisions recorded in change docs or task.md are followed, not asked again:
the record link names no address and each link carries a `shop_address`
hint (shop "Record links", intents Q6); `directory` makes the outbound call
(shop Q4); `shop.resolve` is `Open` with a 256 KiB cap (intents "The admit
table of `catalog`"); a type check that depends on this build's data runs at
save only, never in a verifier (D3a Q1 (a), the same reason: a newer node's
data must never make an older node refuse a record).

### D-D3b-1. The record link (W4, SH-10)

```text
link        = "roym:" did "/" record-type "/" record-id
did         = "did:key:" 1*120( ALPHA / DIGIT )     ; base58btc, so no "/" and no ":"
record-type = 1*32( %x61-7A / DIGIT / "-" )          ; lower case, e.g. "intent", "storefront"
record-id   = 1*80( %x61-7A / DIGIT / "-" / "_" )    ; e.g. "int_ybndr…", "main"
whole text  : at most 256 bytes (MAX_LINK_LEN)
```

- `int_` ids are `int_` plus z-base-32 (`content_digest`,
  [envelope.rs:224](../../../../crates/signed_record/src/envelope.rs#L224)),
  so lower case letters, digits and `_` cover them.
- Rust, a new module `roym_core::link` (`link.rs`, with `link/tests.rs`):

```rust
pub const MAX_LINK_LEN: usize = 256;
pub const STOREFRONT_ID: &str = "main";
pub const LINK_TYPE_INTENT: &str = "intent";
pub const LINK_TYPE_STOREFRONT: &str = "storefront";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordLink {
    pub owner_did: String,
    pub record_type: String,
    /// The stable id: an `intent_id`, or `main` for a storefront. It is
    /// not the id of one signed version (`Envelope::record_id`).
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LinkError {
    #[error("a record link is at most {MAX_LINK_LEN} bytes")]
    TooLong,
    #[error("a record link starts with 'roym:'")]
    Scheme,
    #[error("a record link has three parts: a did:key, a record type and a record id")]
    Parts,
    #[error("'{0}' is not a did:key of letters and digits")]
    Did(String),
    #[error("'{0}' is not a record type of a-z, 0-9 and '-'")]
    RecordType(String),
    #[error("'{0}' is not a record id of a-z, 0-9, '-' and '_'")]
    RecordId(String),
}

impl RecordLink {
    pub fn parse(text: &str) -> Result<Self, LinkError>;   // the grammar above
    pub fn intent(owner_did: &str, intent_id: &str) -> Self;
    pub fn storefront(owner_did: &str) -> Self;            // id STOREFRONT_ID
}
impl fmt::Display for RecordLink { /* "roym:{did}/{type}/{id}" */ }
```

- `parse` splits after `roym:` with `rsplitn(3, '/')`, so a DID with no `/`
  is the first part. `format(parse(x)) == x` for every valid `x`.
- **The field is `id`, not `record_id`.** In this code base `record_id`
  already means the id of one signed version (`Envelope::record_id`,
  `IntentRow.record_id`, `RecordVerdict.record_id`,
  `IntentWriteOutput.record_id`). A coder who compares a link's
  `record_id` with a verdict's would write a bug that no test of this plan
  catches. The vectors file uses `id` too.
- **The errors are checked in this order:** `too-long` (bytes), `scheme`,
  `parts`, `did`, `record-type`, `record-id`. `too-long` counts bytes with
  `text.len()` in Rust; the Hub counts bytes with
  `new TextEncoder().encode(text).length`, not `text.length` (UTF-16
  units), so both parsers answer the same word for a multi-byte text.
- **One set of test vectors.** `crates/roym_core/src/link/vectors.json`
  holds `{ "valid": [ { text, owner_did, record_type, id } ],
  "invalid": [ { text, error } ] }`. The Rust test reads it with
  `include_str!`; the Hub test reads it with `import.meta.glob`, as
  `extensions/registry.test.ts` does. `error` is the Rust variant's name,
  in kebab-case (`scheme`, `parts`, `did`, `record-type`, `record-id`,
  `too-long`), and the Hub's parser answers the same word. The rows must
  include: an empty text; only `roym:`; an upper-case scheme; a space at
  either end (it is not trimmed); a fourth `/` part; a trailing `/`; a DID
  with `:` after the key part; a DID of 121 characters; an upper-case
  record type; an id of 81 characters; a multi-byte text under 256
  characters and over 256 bytes; and exactly 256 bytes (valid). About 20
  rows in all.
- Hub: `records/link.ts` with `parseLink(text): RecordLink | { error }`,
  `formatLink(link)`, `intentLink(did, id)` and `storefrontLink(did)`.

### D-D3b-2. The storefront record (SH-8, SH-1)

A new module `roym_core::storefront` (`storefront.rs` and
`storefront/tests.rs`):

```rust
pub const STOREFRONT_VERSION: u32 = 1;
pub const MAX_SHOP_NAME_LEN: usize = 128;
pub const MAX_STOREFRONT_ABOUT_LEN: usize = 2048;
pub const MAX_COLLECTIONS: usize = 16;
pub const MAX_COLLECTION_NAME_LEN: usize = 64;
pub const MAX_COLLECTION_INTENTS: usize = 32;
pub const MAX_FEATURED: usize = 8;

/// One person's shop. Subject: the owner's DID.
pub struct StorefrontPayload {
    /// Stored and signed as written, in any script. A name is never
    /// translated.
    pub name: String,
    pub lang: LangTag,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<LocalText>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<ImageRef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub collections: Vec<Collection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub featured: Vec<String>,          // intent_ids of the owner's offerings
    pub shop_address: String,           // required, at most MAX_SHOP_ADDRESS_LEN
}

pub struct Collection {
    pub name: LocalText,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub intent_ids: Vec<String>,
}
```

- **Shape rules** (`StorefrontPayload::validate`, every node), in this
  order, each with its code: `name` not only white space and at most 128
  bytes (`storefront-name`); `shop_address` not empty and at most 256 bytes
  (`shop-address-required`, the same code as IN-16); `about` through
  `LocalText::validate` with 2,048 bytes
  ([deal.rs:66](../../../../crates/roym_core/src/deal.rs#L66)), and its
  `lang` must be the storefront's `lang` (`storefront-about`); `images`
  through the offering's own rule (`intent::images::validate`, made
  `pub(crate)` reachable; `images-too-many` or a message); at most 16
  collections (`collections-too-many`); each collection name through
  `LocalText::validate` with 64 bytes and the storefront's `lang`, each id
  list at most 32 with no id twice, each id an `int_` id shape
  (`collection-shape`, `data.collection` the index); `featured` at most 8,
  no id twice, each an `int_` id (`featured-shape`).
- **One error type.** `StorefrontPayload::validate` returns
  `StorefrontError`, a new enum in `storefront/error.rs` with `code()`,
  `field()` and `data_collection()` like `IntentError`. It has its own
  variants for `name`, `shop_address`, the collection count and shape, and
  `featured`, and it wraps the other two sources: a `TranslationError`
  from `LocalText::validate` maps to `storefront-about` (the about text)
  or `collection-shape` with `data.collection` (a collection name), and
  the `IntentError` from `intent::images::validate` is passed through
  unchanged, so `images-too-many` keeps its code and an image's reference
  message stays a message. `contract_storefront.rs` reads each code.
- **A text's translations are free.** Each `LocalText` may carry any
  translations that `LocalText::validate` accepts. Unlike a variant's label,
  the storefront's texts are not part of a deal's scope, so they do not
  need the same languages everywhere: a reader shows a translation when
  there is one and the original otherwise (`text_in`).
- **Verify** (`storefront::verify_envelope(envelope, now) ->
  RecordVerdict<StorefrontPayload>`, the generic verdict of
  [verdict.rs:11](../../../../crates/roym_core/src/verdict.rs#L11)): the
  signature, record type `storefront` version 1, `subject == issuer`, and
  `validate`. As `person::verify_profile_envelope` does for a profile.
- **No status.** A storefront has no `draft` or `withdrawn`. Once a person
  saves one, `shop.resolve` serves its current version. The person changes
  it by saving again. Section 11 and a backlog row record this.
- **No signed id field.** The record id in a link is always `main` (Q4 (a));
  the payload does not repeat it.

### D-D3b-3. Links on an offering (SH-9)

```rust
/// One link from an offering to another record.
pub struct IntentLink {
    /// A code of `[a-z0-9-]`, 1 to 32 characters. The owner's node accepts
    /// only `related`, `accessory`, `alternative` and `part-of` when it saves.
    pub relation: String,
    pub link: String,                         // a record link (D-D3b-1)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shop_address: Option<String>,         // the target owner's catalog
}
pub const MAX_LINKS: usize = 16;
pub const LINK_RELATIONS: [&str; 4] = ["related", "accessory", "alternative", "part-of"];
```

- In `roym_core::intent::links` (`intent/links.rs`); `IntentPayload` gains
  `#[serde(default, skip_serializing_if = "Vec::is_empty")] pub links:
  Vec<IntentLink>` after `variants`. The kind table
  ([kind.rs:20](../../../../crates/roym_core/src/intent/kind.rs#L20)) gains
  `("links", !payload.links.is_empty())` for a want.
- **Shape (every verifier), at the end of `validate`** after `variants`, so
  every older refusal keeps its place: at most 16 (`links-too-many`); each
  `relation` a token; each `link` parses; each `shop_address`, when
  present, not empty and at most 256 bytes; no pair of relation and link
  twice. All but the count answer `link-shape` with `data.link` (the link
  text).
- **Save-time (`intent.set` only, in `checks::check_links`, called after
  `check_attribute_types`):**
  - `relation` is one of `LINK_RELATIONS` (`link-relation`,
    `data.relation`).
  - the record type is `intent`, and the link does not name this offering
    itself (`link-target`, `data.link`).
  - a link whose DID is not the owner's carries `shop_address`
    (`link-hint-required`, `data.link`).
  - a link to the owner's own offering names an `intents` row of kind
    `offer`, and its status follows the version being saved: when this
    version is `active`, the target must be `active` (`link-unknown`,
    `data.link`); when this version is a draft, the target may be a draft
    too. A draft that links to a draft becomes public only when both are
    active.
- **A draft's id never becomes public.** An `intent_id` is derived from
  the issuer, the kind and the slug (`derive_intent_id`), and the issuer
  and the slug are public. So a link or a storefront entry that names a
  draft would let a stranger compute the slug and learn that the draft
  exists. The rules above and in D-D3b-5 enforce the invariant where the
  id becomes public: an active offering links only to an active offering,
  and an active storefront entry names only an active offering. A later
  withdrawal can leave the id in place; it was public already.
- **Why at save only.** A relation code that a later build adds must not
  make an older verifier refuse the whole offering, the same reason as D3a
  Q1 (a). The hint rule and the self rule need the owner's DID, which
  `validate` does not have (point 13).
- **The resolve and the check (the client).** For a link to another person's
  offering, the client calls `directory.shop-call` with the hint, method
  `shop.resolve` and `{ link }`, then `intent.verify` on the answer, then
  checks: verified, `issuer` equals the link's DID, `intent_id` equals the
  link's id, `status` is `active`. A wrong hint can only make this fail.
  A link to the owner's own offering uses the offering's own `shop_address`.
  The Hub's `records/resolve.ts` does exactly this (D-D3b-7).

### D-D3b-4. `shop.resolve` (SH-17, IN-15)

```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolveInput { pub link: String }        // unknown fields ignored
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolveOutput { pub envelope: String }
```

In `roym_core::method::shop`, beside `ImageReadInput`. `catalog`'s
`shop_ops::resolve`:

1. Parse the link. A text that does not parse answers `invalid_params`
   with `link-shape` and `data.link` (the text).
2. Read the owner's DID (`signing::owner_did`). A node with no recorded
   owner (`CertificateError::NoOwner`) answers `record-not-found`, the
   same as any other DID, so a stranger cannot tell a fresh node from a
   used one. A different DID answers `record-not-found`.
3. `intent`: a plain `AppDataLayer::get(INTENTS, link.id)`, with no
   `ensure_*` call (as `owner_row_serves`,
   [shop_ops.rs:82](../../../../crates/roym_catalog/src/app/shop_ops.rs#L82)).
   Serve the row's `envelope` only when the row is `kind: offer` and
   `status: active`.
4. `storefront`: the link's `id` must be `main`; a plain `get(STOREFRONTS,
   "main")`; serve its `envelope`.
5. Every other case (a missing collection, a missing row, a want, a draft,
   a withdrawn offering, another record type, another id) answers the same
   `record-not-found` (`invalid_params`, `data.code`). One answer for every
   case, so a caller cannot learn that a draft exists; the storefront and
   links name only offerings that were active when they were saved.

Bounds: no write, no `ensure_*`, no call out; one or two row reads; the
answer is one envelope (at most 64 KiB of payload), under the 256 KiB cap.
An older version is never served: the link names the stable id, and the
answer is the current version. The client checks the version it needs.
`open_to` does not hide an offering: `shop.resolve` serves an active
offering to any caller, whatever `relationship.open_to` says (`anyone`,
`members`, `referral`, `past-counterparties`). The field states who may
agree, not who may see; a directory hit and `shop.image` already work this
way.

### D-D3b-5. Storage, images and backup in `catalog`

- New collections: `storefronts` (one row, id `main`) and
  `storefront_history` (one row per signed version, id `record_id`). The row:

```rust
struct StorefrontRow {
    envelope: String,
    record_id: String,
    updated_at_secs: u64,
    version_count: u64,
    image_hashes: Vec<String>,   // every image and thumbnail hash it names
}
```

- **The three methods.** `service_methods!` needs a typed input and output
  for each. The local inputs use `#[serde(deny_unknown_fields)]`; the
  method-table check refuses a local method that accepts an unknown field
  and refuses a bare `Value` in an input or an output.

| Method | Input | Output |
| --- | --- | --- |
| `storefront.set` | `StorefrontSetInput`: `name: String`, `lang: LangTag`, `about: Option<LocalText>`, `images: Vec<ImageRef>`, `collections: Vec<Collection>`, `featured: Vec<String>`, `shop_address: Option<String>`; `deny_unknown_fields` | `StorefrontWriteOutput { record_id: String, version_count: u64 }` |
| `storefront.get` | `NoParams` | `Option<StorefrontGetOutput { envelope: String, record_id: String, updated_at_secs: u64, version_count: u64 }>`; `None` when the node has no storefront |
| `storefront.verify` | `VerifyInput` | `RecordVerdict<StorefrontPayload>` |

- `storefront.get` answers `Ok(None)` when there is no row, so
  `publish_to_source` sends no storefront. The three types live in a new
  `roym_core::method::storefront` module beside `method/shop.rs`, so both
  the method table and the directory can name them.

- `storefront.set` follows `write_version`'s order
  ([intent_ops.rs:312](../../../../crates/roym_catalog/src/app/intent_ops.rs#L312)):
  owner and principal; build the payload (the `shop_address` from the input,
  else the profile, else `shop-address-required`); shape check and the
  signed size (`storefront-too-large`, as IN-18); `image_ops::check_stored`;
  the save-time id check: every id in `collections` and `featured` names an
  `intents` row of kind `offer` **and status `active`**
  (`storefront-intent-unknown`, `data.intent_id`). A later withdrawal can
  leave the id in place; it was public already. Then add owner entries;
  sign; write the pointer row, then the history row; remove the owner
  entries of dropped hashes.
- **The image owner entry.** `Owner.intent_id` becomes `owner_id`
  ([image_ops.rs:52](../../../../crates/roym_catalog/src/app/image_ops.rs#L52)).
  It holds an `intent_id`, or the word `storefront`. `owners::add_owners`,
  `remove_owners` and `update_after_import` take the owner id unchanged.
  `owners::hashes` gets a twin for a storefront payload (both call one
  private helper over `&[ImageRef]`). The serving check
  `owner_row_serves` reads `storefronts/main` when the owner id is
  `storefront`, and serves when that row's `image_hashes` hold the hash.
  A storefront entry's `shown` is always `true`.
- **Backup.** `SECTION_STOREFRONTS = "storefronts"` in `roym_core::backup`
  ([backup.rs:24](../../../../crates/roym_core/src/backup.rs#L24)).
  `catalog.export` calls `ensure_storefronts` before it reads the
  collection, then collects both sections, so a node with no storefront
  exports an empty section. `catalog.import` accepts at most one row in the
  `storefronts` section, and its id must be `main` (otherwise
  `invalid_params`). It verifies the row with
  `storefront::verify_envelope` and the owner's DID (as
  `verify_intent_record` does for an offering), so `subject == issuer ==
  owner`; stamps `image_hashes`; and runs a storefront twin of
  `update_after_import` with the owner id `storefront` (`shown` is always
  true, because a storefront has no kind or status). The history
  collection is not exported, as today for offerings.

### D-D3b-6. The shop name in the directory index (ML-23, Q1 (a))

- `PublishInput` gains `#[serde(default, skip_serializing_if =
  "Option::is_none")] pub storefront: Option<String>`
  ([method/directory.rs:14](../../../../crates/roym_core/src/method/directory.rs#L14)).
- `publish_to_source`
  ([client_sources.rs:275](../../../../crates/roym_directory/src/app/client_sources.rs#L275))
  calls `storefront.get` on `catalog` after `intent.get`. `Ok(None)` or a
  refusal sends no storefront; a transport error is an error. A refusal
  (a `catalog` older than this build) is treated as no storefront, so the
  publish still succeeds and the stored name is kept.
- `directory.publish` ([publication_ops.rs:139](../../../../crates/roym_directory/src/app/publication_ops.rs#L139)):
  after the offering's checks, when `storefront` is present, it runs
  `storefront::verify_envelope`. A storefront that does not verify, or whose
  issuer is not the offering's, is refused (`invalid_params`, code
  `storefront-mismatch`) and nothing is stored. The verified name goes into
  `PublicationRow.shop_name: Option<String>`, and its `issued_at_secs`
  goes into `PublicationRow.storefront_issued_at_secs: Option<u64>`
  ([publication_ops.rs:58](../../../../crates/roym_directory/src/app/publication_ops.rs#L58)).
  The directory keeps neither the storefront nor its envelope.
- **A publish with no storefront keeps the stored name.** When the input
  carries no storefront, the row keeps its stored `shop_name` and
  `storefront_issued_at_secs` (both stay `None` when it had none), and the
  search rows are rebuilt with that name. A storefront cannot be removed
  (section 11), so "no storefront" only means that this publisher did not
  send one. A name moves forward only through a newer storefront. This
  stops a member who republishes Bob's offering with no storefront from
  erasing Bob's name. Test:
  `a_publish_with_no_storefront_keeps_the_shop_name`.
- **An older storefront does not replace a newer name.** When the row has a
  stored `storefront_issued_at_secs` and the incoming storefront's
  `issued_at_secs` is older, the directory ignores the incoming name and
  reindexes with the stored one. The offering's own version still passes
  `check_not_stale`, so a member cannot block a newer offering by replaying
  an old storefront. Test:
  `an_older_storefront_does_not_replace_a_newer_name`.
- **A republish of the same signed version (option (a')).** When the
  offering's `record_id` equals the stored row's `record_id`, the offering
  bytes are unchanged. The offering's verification, `validate_publishable`,
  `check_not_stale` and `require_member` still run; the directory then
  verifies the storefront, updates `shop_name`, `storefront_issued_at_secs`
  and the search rows through `store_publication_and_index`, and returns
  before `check_rate_limit` and `record_publication_and_prune`; the row
  does not grow. A different `record_id` still spends one budget unit, even
  when it carries the same storefront. Tests:
  `a_republish_of_the_same_version_with_a_new_shop_name_is_not_rate_limited`,
  `a_new_version_still_spends_the_budget`.
- `index_text` ([search_ops.rs:78](../../../../crates/roym_directory/src/app/search_ops.rs#L78))
  takes the shop name as a second argument and adds it to the text.
  `build_index_rows` (`:106`) and `reindex` (`:526`) pass the row's
  `shop_name`. The data layer makes the search keys of `text`, so the name
  is found in any script with no new code.
- The name is stored as written: no case change, no NFC. A test stores a
  decomposed Devanagari name and reads the same bytes back from
  `storefront.get`, as `scenario_234` does for a contact.

### D-D3b-7. The Hub (D3b2)

- `records/link.ts` (D-D3b-1).
- `records/resolve.ts`:
  `resolveIntentLink(link, hint, ownShopAddress): Promise<ResolvedIntent |
  { failed: "not-found" | "unreachable" | "mismatch" }>`. It picks the
  address (the hint, else the own one), calls `directory.shop-call` with
  `shop.resolve`, then `intent.verify`, then the checks of D-D3b-3.
  `resolveStorefront(did, shopAddress)` does the same with
  `storefront.verify`. Nothing in D3b2's screens calls them for another
  person yet; D5 does. They have their own tests.
- `listings/storefront_editor.ts` (Q3 (a)): the "Your shop" panel. Fields:
  name, language (`textLangSelect`), about, images (`imagesSection`, reused
  from the listing editor, [images_section.ts:46](../../../../crates/roym_web/ui/src/listings/images_section.ts#L46)),
  collections (rows: a name and a tick list of the person's own listings, in
  list order, "Add section" and "Remove"), featured (a tick list, at most 8).
  It loads `storefront.get` once and `intent.list` once with
  `{ status: "active", limit: 500 }`, so the panel offers only active
  listings and covers a shop of up to 500. When the list comes back with
  500 rows, the panel shows a short note (`shop-list-truncated`, with the
  count), so a person with more listings knows why the oldest are missing.
  It saves with `storefront.set`. Under the name: the note that the shop
  is visible to anyone with the shop address (`activeNote` of
  [shop_fields.ts:29](../../../../crates/roym_web/ui/src/listings/shop_fields.ts#L29)).
  The texts are written in the main language only; translation rows for the
  storefront come with D5's hook point (ML-26).
- `listings/links_section.ts`: "Related listings" in the listing editor.
  Rows: a relation select (the four codes, labels from the string catalog)
  and a select of the person's own listings (not the one being edited).
  `read()` builds each link with `intentLink(ownerDid, intentId)` and no
  hint. Like the variant rows, the form does not load a saved offering's
  links (the D3a backlog row "The Hub's listing form does not load a saved
  offering" names links too).
- `renderListings` ([listings.ts:123](../../../../crates/roym_web/ui/src/screens/listings.ts#L123))
  draws the panel above the list. `buildEditor` (`:341`) adds the links
  section and sends `links` in `intent.set`.
- The owner's DID reaches the screen the way `renderTabs(container, did)`
  ([main.ts:149](../../../../crates/roym_web/ui/src/main.ts#L149)) has it.

## 6. Step-by-step changes

Each step builds, and its tests pass, at its end. D3b1 is S0 to S7; D3b2 is
S8 to S11 (Q6 (a)).

### 6.0 Step S0 — Start the branch

`git switch main && git pull`, then `git switch -c feat/m08d-d3b1-node`.
Check every link of this plan on the new `main` and fix a changed line
number in this plan first.

### 6.1 Step S1 — The record link (`roym_core`)

- `link.rs`, `link/tests.rs`, `link/vectors.json` (D-D3b-1). `lib.rs`
  gains `pub mod link;`.
- Tests: section 7.1, SH-10.

### 6.2 Step S2 — The storefront and the links (`roym_core`)

- `storefront.rs`, `storefront/tests.rs`, `storefront/error.rs`
  (D-D3b-2), `RECORD_STOREFRONT` and `("storefront", 1)` in `record.rs`.
- `intent/links.rs`, `intent/tests/links.rs` (D-D3b-3); `links` on
  `IntentPayload`; the kind table row; `IntentError` gains `LinksTooMany`
  and `LinkShape(String)` with their codes in `error.rs`, and
  `data_link()` returns the text of a `LinkShape`.
- `method/storefront.rs`: the three method input and output types of
  D-D3b-5. `method.rs` gains `pub mod storefront;`.
- Every struct literal of `IntentPayload` gains `links: vec![]`. Count them
  first with `rg -n 'IntentPayload \{' crates apps --type rust` (44 lines
  match on `main`, type uses included) and change all of them in this commit, so the workspace builds (D1 review P1).
- `method/shop.rs`: `ResolveInput`, `ResolveOutput`, and the row
  `("shop.resolve", 256 * 1024)` in `SHOP_CALL_METHODS`.
- `method/directory.rs`: `PublishInput.storefront` (Q1 (a)).
- `backup.rs`: `SECTION_STOREFRONTS`.
- Check: the golden terms file does not change
  (`git diff --exit-code crates/roym_core/src/as_listed/tests/golden_terms.json`).

### 6.3 Step S3 — `catalog`: move the shared write parts first

- New `app/signed_write.rs`: `resolve_principal_and_owner` and a
  record-type-neutral `sign_draft(host, record_type, version, subject,
  payload_json, supersedes, principal, owner) -> Result<Signed, Response>`
  (the body of `sign_offering_draft`). `intent_ops` calls them.
- New `app/profile_addresses.rs`: `ProfileAddresses` and
  `addresses_from_profile`, moved from `intent_ops.rs:77` to `:104`.
- Rename `Owner.intent_id` to `owner_id` (D-D3b-5).
- No behaviour change in this step. All `catalog` tests, `method_contract`
  and parity pass as before.

### 6.4 Step S4 — `catalog`: the storefront and `shop.resolve`

- `app.rs`: `STOREFRONTS`, `STOREFRONT_HISTORY`, `ensure_storefronts`;
  `SCHEMA_VERSION` 10 with one sentence in its comment.
- New `app/storefront_ops.rs` (about 300 lines) with
  `storefront_ops/tests.rs`: `set`, `get`, `verify` (D-D3b-5), the
  `StorefrontError` mapping of D-D3b-2 and the active-id check.
- `app/shop_ops.rs`: `resolve` (D-D3b-4); the serving check reads the
  storefront row for the owner id `storefront`.
- `app/image_ops/owners.rs`: the storefront hash helper.
- `app/backup.rs`: the `storefronts` section (D-D3b-5).
- `app/intent_ops/input.rs`: `SetIntentInput.links: Vec<IntentLink>`
  (default empty). `intent_ops.rs`'s `build_payload` copies
  `links: p.links`.
- `app/intent_ops/checks.rs`: `check_links` after `check_attribute_types`
  in `set` (D-D3b-3). It builds its four refusals as `Response`s with
  `field: "links"` and `data.link`, `data.relation` and `data.intent_id`
  (section 6.12) through one small helper. `checks::refusal` gains a sixth
  `link` key from `data_link()`, so a `link-shape` refusal that comes from
  `validate` also carries `data.link`; its other five keys stay. The
  own-target rule reads the target's `status` and compares it with the
  version being saved.
- `api.rs`: the three `storefront.*` rows and `shop.resolve`; the admit
  table gains `("shop.resolve", WireRule::Open)`, and its comment names
  both reads.
- `roym_core/src/router.rs`: the `storefront.` route row.

### 6.5 Step S5 — `directory`: the shop name (Q1 (a))

- `client_sources.rs`: the `storefront.get` sibling call.
- `publication_ops.rs`: the storefront check, `storefront-mismatch`,
  `PublicationRow.shop_name` and `storefront_issued_at_secs`; the
  no-storefront, older-storefront and same-version rules of D-D3b-6.
- `search_ops.rs`: `index_text(payload, shop_name)`, its two callers.
- `roym_core/src/directory.rs`: `DIRECTORY_SCHEMA_VERSION` 9 with one
  sentence in its comment.
- With Q1 (b), skip this step and its tests. Option (a') is accepted
  (2026-12-03), so build the same-version branch and its two tests.

### 6.6 Step S6 — Tests over both builds

- `mise run build:roym` first.
- `method_contract`: new `contract_storefront.rs` and `contract_links.rs`
  (section 7.1); `contract.rs`: the table count 21 and its comment; the
  `method_contract.rs` module lines.
- Method shape cases, written once with `UPDATE_METHOD_SHAPES=1` and then
  read through without it: `storefront_set_new`, `storefront_get_found`,
  `storefront_get_missing`, `storefront_verify_good`,
  `shop_resolve_offering`, `shop_resolve_storefront` and
  `directory_shop_call_resolve`. Check that no other shape file changes:
  `git diff --exit-code crates/roym_web/tests/method_shapes` apart from the
  new files. `old_record_word.rs` reads the whole folder, so the new files
  must pass it too.
- Parity: new `dual_build_parity/storefront.rs` with scenarios 309 to 314;
  `shop.rs` gains 315; `search_scripts.rs` gains 316 (Q1 (a)); the module
  line in `dual_build_parity.rs`. Scenario 117 reads
  `DIRECTORY_SCHEMA_VERSION` instead of `8` (point 7).
- Two nodes: `roym_shop_e2e.rs` gains
  `a_link_to_another_persons_offering_resolves_and_verifies` and
  `a_wrong_hint_finds_no_record`; `a_stranger_reaches_only_shop_image`
  becomes `a_stranger_reaches_only_the_shop_reads` (point 2).

### 6.7 Step S7 — D3b1 close-out

- Component sizes in task.md section 1 (section 7.4), measured with a
  "before" built at the merge base in the same `target/` folder.
- The change docs' Test cells for SH-10, SH-8 (node half), SH-9 (node half),
  SH-17 (`shop.resolve`), IN-14, IN-15, IN-17 and ML-23.
- Living docs of the node half (section 9).
- Backlog rows (section 8).
- `mise run verify` with no `--skip`. Open the PR as a draft.

### 6.8 Step S8 — The Hub: move first (D3b2)

Cut `feat/m08d-d3b2-hub` from `main` after D3b1 is merged.

- Move `listingErrorText` (`listings.ts:77`) and `block` (`:101` to
  `:121`, with its doc comment) to `listings/editor_parts.ts`.
  `screens/listings.ts` goes from 800 to about 758 lines. No behaviour change; the Hub tests pass
  as before.

### 6.9 Step S9 — The Hub

- `records/link.ts`, `records/link.test.ts` (reads `vectors.json`).
- `records/resolve.ts`, `records/resolve.test.ts`.
- `listings/storefront_editor.ts`, `listings/storefront_editor.test.ts`.
- `listings/links_section.ts`, `listings/links_section.test.ts`.
- `screens/listings.ts`: the panel and the links section (about +12 lines).
- `listings/editor.ts`: `links` in the input it builds (about +6 lines).
- `en.ftl`, `hi.ftl`: the new messages (section 7.5), and the error lines
  for every new code.
- `screens/directory.test.ts` is not changed: the search card is the same.

### 6.10 Step S10 — Story 70

A new test in `demo/70-roym-shop.spec.ts`, after the existing two:
"Roym shop story: Bob names his shop and Alice finds it by the name".

1. Bob's Hub: open "Listings". In "Your shop", type the name
   `बॉब के कुर्ते`, the about text, add the section "Summer", tick the kurta
   in it and as featured. Save. Check the saved line.
2. Bob's page: `storefront.get` answers an envelope whose payload `name`
   is the same string.
3. Bob's Hub: the same Publish action as the second test, with
   `BOB_DIRECTORY_DID`; the row's `.publish-status` shows
   `listing-published`.
4. Alice's page: `directory.shop-call` with Bob's shop address,
   `shop.resolve` and `roym:<bob's DID>/storefront/main`, then
   `storefront.verify` on the answer: verified, and the name is Bob's.
   Bob's DID is the issuer of the envelope from step 2.
5. Alice's Hub: open a new Alice context, log in with her delegated key
   (`loginWithDelegatedKey`), open "Directory" (her node still has Bob's
   directory as a source, so she need not add it again), search
   `bob ke kurte`, and see the kurta's card. (With Q1 (b), this step is
   left out.)

The new test reads the module-level `listingTitle` and `listingId` that
the second test sets, so it runs after it in the same file
(`test.describe.configure({ mode: "serial" })`). It skips itself when
`listingId` is empty, because it cannot run alone. The story's header
comment gains one sentence for the new part. The step opens each screen
before it uses it (D1 review R12).

### 6.11 Step S11 — Docs, sizes, backlog and checks

- Hub sizes (main script `gzip -9`, Hindi catalog) in task.md section 1.
- The change docs' Test cells for the Hub half; tick the D3b task in the
  shop doc and the intents doc.
- Living docs of the Hub half (section 9); `docs/demo/demo.md` story 70.
- `mise run verify` with no `--skip`.

### 6.12 Each new refusal code and its tests

| Code | Where | Shape or save | Tests |
| --- | --- | --- | --- |
| `link-shape` | `validate`, `shop.resolve` input | shape | `intent/tests/links.rs` `each_link_shape_is_refused` (with `data.link`); `contract_links.rs` `a_malformed_link_is_refused_by_name` (with `data.link`), `shop_resolve_refuses_a_text_that_is_not_a_link` (with `data.link`) |
| `links-too-many` | `validate` | shape | `intent/tests/links.rs` `sixteen_links_pass_and_seventeen_do_not` |
| `field-not-for-kind` (`links`) | `validate` | shape | `intent/tests/links.rs` `a_want_with_links_is_refused` |
| `link-relation` | `intent.set` | save | `contract_links.rs` `an_unknown_relation_is_refused_on_save`, `a_hand_signed_unknown_relation_still_verifies` |
| `link-target` | `intent.set` | save | `contract_links.rs` `a_link_to_a_storefront_is_refused_on_save`, `a_link_to_itself_is_refused` |
| `link-hint-required` | `intent.set` | save | `contract_links.rs` `another_persons_link_needs_a_hint` |
| `link-unknown` | `intent.set` | save | `contract_links.rs` `a_link_to_an_unknown_own_offering_is_refused`, `an_active_offering_cannot_link_to_a_draft`, `a_draft_may_link_to_a_draft` |
| `storefront-name` | `validate` | shape | `storefront/tests.rs` `name_rows`; `contract_storefront.rs` `storefront_set_answers_each_refusal_code` |
| `storefront-about` | `validate` | shape | `storefront/tests.rs` `about_rows`; the same contract row |
| `collections-too-many` | `validate` | shape | `storefront/tests.rs` `sixteen_collections_pass_and_seventeen_do_not` |
| `collection-shape` | `validate` | shape | `storefront/tests.rs` `collection_rows` (name, 32/33 ids, an id twice, a bad id) |
| `featured-shape` | `validate` | shape | `storefront/tests.rs` `featured_rows` (8/9, twice, a bad id) |
| `storefront-too-large` | `storefront.set` | save | `contract_storefront.rs` `a_storefront_over_the_signed_limit_is_refused` |
| `storefront-intent-unknown` | `storefront.set` | save | `contract_storefront.rs` `a_collection_naming_an_unknown_offering_is_refused`, `a_want_id_in_a_collection_is_refused`, `a_draft_id_in_a_collection_is_refused` |
| `shop-address-required` | `storefront.set` | save | `contract_storefront.rs` `a_storefront_with_no_shop_address_is_refused`, `the_profile_shop_address_is_copied_to_the_storefront` |
| `images-too-many`, `image-unknown` | `storefront.set` | shape, save | `contract_storefront.rs` `nine_storefront_images_are_refused`, `an_unstored_storefront_image_is_refused` |
| `record-not-found` | `shop.resolve` | — | `contract_storefront.rs` `shop_resolve_answers_not_found_for_each_hidden_case` (draft, withdrawn, want, another DID, another type, another storefront id, a node with no collection, a node with no owner) |
| `storefront-mismatch` | `directory.publish` | — | `contract_storefront.rs` `a_storefront_of_another_person_is_refused_by_the_directory` (Q1 (a)) |

`intent.withdraw` of an offering whose own link target was removed: the
row `withdraw_does_not_run_the_link_checks` in `contract_links.rs` (point
6).

## 7. Tests

### 7.1 New tests, by criterion

**SH-10, the record link.**

- `roym_core` `link/tests.rs`: `every_valid_vector_parses_and_formats_back`,
  `every_invalid_vector_answers_its_error`, `a_did_keeps_its_case`,
  `intent_and_storefront_build_their_links`.
- Hub `records/link.test.ts`: the same two vector tests, and
  `storefrontLink uses the id main`.

**SH-8 and SH-1, the storefront.**

- `roym_core` `storefront/tests.rs`: the rows of section 6.12, and
  `a_storefront_round_trips`, `verify_refuses_a_subject_that_is_not_the_issuer`,
  `verify_refuses_another_record_type`, `translations_may_differ_between_texts`.
- `contract_storefront.rs` (both builds):
  `a_storefront_set_and_get_round_trip`,
  `a_second_set_supersedes_the_first`, the refusal rows of section 6.12,
  `storefront_set_refuses_an_unknown_field`,
  `storefront_get_refuses_an_unknown_field`,
  `storefront_verify_refuses_an_unknown_field`,
  `a_storefront_image_is_served_by_shop_image`,
  `a_removed_storefront_image_is_not_served`,
  `a_hash_shared_with_an_offering_stays_until_both_drop_it`,
  `export_and_import_carry_the_storefront`,
  `an_imported_storefront_of_another_person_is_refused`,
  `an_imported_storefront_with_another_id_is_refused`,
  `a_bundle_with_two_storefronts_is_refused`.
- `catalog` `storefront_ops/tests.rs` and `shop_ops/tests.rs` (pure parts):
  the storefront row's `image_hashes`, `owner_serves` for the owner id
  `storefront`.
- Parity `storefront.rs`: 309 `scenario_309_a_storefront_set_and_get_parity`,
  310 `scenario_310_the_profile_shop_address_is_copied_to_the_storefront_parity`,
  311 `scenario_311_a_storefront_image_is_served_parity`.

**SH-9, links.**

- `roym_core` `intent/tests/links.rs`: the shape rows of section 6.12,
  `an_offering_without_links_signs_the_same_bytes`,
  `the_existing_refusals_come_first` (a payload with a bad link and an
  older error answers the older error).
- `contract_links.rs` (both builds): the save rows of section 6.12,
  `intent_set_takes_links`, `withdraw_does_not_run_the_link_checks`,
  `an_offering_with_an_own_link_and_another_persons_link_saves`.
- Parity `storefront.rs`: 312 `scenario_312_an_offering_with_links_saves_parity`.
- Two nodes `roym_shop_e2e.rs`:
  `a_link_to_another_persons_offering_resolves_and_verifies` (node A saves
  an offering that links to node B's active offering with B's catalog id as
  the hint; node A calls `directory.shop-call` with `shop.resolve`, then
  `intent.verify`; the verdict is verified, its issuer is B's owner DID,
  its `intent_id` is the link's id, and its status is active) and
  `a_wrong_hint_finds_no_record` (the same link with A's own catalog as
  the hint answers `record-not-found`).
- Hub `records/resolve.test.ts`: `a resolved link that verifies is
  returned`, `an issuer that differs is a mismatch`, `an intent id that
  differs is a mismatch`, `a withdrawn status is a mismatch`, `a refused
  call is not-found`, `an unreachable shop is unreachable`, `an own link
  uses the own address`.
- Hub `listings/links_section.test.ts`: the four relation labels, the
  listing being edited is not offered, `read()` builds an own link with no
  hint, "Remove" drops a row.

**SH-17 and IN-14, IN-15, `shop.resolve`.**

- The probe `every_method_answers_off_the_node_as_its_wire_rule_says`
  covers the new admit row with no change.
- `contract_storefront.rs`: `shop_resolve_serves_an_active_offering`,
  `shop_resolve_serves_the_storefront`,
  `shop_resolve_serves_only_the_current_version`,
  `shop_resolve_ignores_unknown_input_fields`, and the not-found row of
  section 6.12.
- Parity `storefront.rs`: 313
  `scenario_313_an_offering_resolved_through_the_shop_call_parity`, 314
  `scenario_314_the_storefront_resolved_through_the_shop_call_parity`.
  `shop.rs`: 315
  `scenario_315_a_hidden_record_answers_not_found_through_the_shop_call_parity`.
- `roym_core` `method/shop.rs` test: `the_resolve_cap_is_256_kib` (the
  table row).
- Two nodes: `a_stranger_reaches_only_the_shop_reads` (point 2).

**ML-23, the shop name.**

- Parity `search_scripts.rs`: 316
  `scenario_316_directory_finds_an_offering_by_its_shop_name_in_another_script_parity`
  (a storefront named `राम किराना`, an offering published with it, a search
  for `ram kirana` finds the offering, and `storefront.get` answers the
  decomposed name's exact bytes).
- `contract_storefront.rs`: `publish_with_no_storefront_indexes_as_before`,
  `a_publish_with_no_storefront_keeps_the_shop_name`,
  `an_older_storefront_does_not_replace_a_newer_name`,
  `a_republish_of_the_same_version_with_a_new_shop_name_is_not_rate_limited`,
  `a_new_version_still_spends_the_budget`, `reindex_keeps_the_shop_name`.

**Hub, the panel.** `listings/storefront_editor.test.ts`: it loads a saved
storefront into the fields; it sends the name, language, about, images,
collections in order and featured; more than 8 featured is refused before
the call; "Add section" and "Remove" work; the visible-to-anyone note is
drawn; `the panel offers only active listings`; a 500-row list shows the
`shop-list-truncated` note; each new error code shows its message.
`i18n/hindi-screens.test.ts` gains the panel in Hindi.

**Story 70:** step S10.

### 7.2 Runs and proofs

- Before each parity or `method_contract` run: `mise run build:roym`.
- Each new test is run once against the old code (or with its check
  removed) and fails as its name says; the PR text lists each failure, as
  D3a's fix round did (D3a review R5).
- `git diff --exit-code` of the golden terms file.
- `git diff --exit-code crates/roym_web/tests/method_shapes` apart from
  the seven new files named in step S6.
- `rg -n 'check_links' crates/roym_catalog/src` shows a call from `set`
  only (point 6).
- Targeted runs while working: `cargo nextest run -p syneroym-roym-core
  link storefront`, `cargo nextest run -p syneroym-roym-catalog`,
  `cargo nextest run -p syneroym-roym-web --test method_contract storefront
  links`, `--test dual_build_parity storefront shop search_scripts`,
  `cargo nextest run -p syneroym-substrate --test roym_shop_e2e`, and the
  Hub's `npm test` in `crates/roym_web/ui`.

### 7.3 Size risks (files)

- `roym_core` `intent.rs` (586): +4 lines (the field). `intent/kind.rs`
  (60): +1. `intent/error.rs` (219): about +18 (the codes and
  `data_link()`). `record.rs` (63): +2.
  `method/shop.rs`: about +20. New: `link.rs` (about 130),
  `intent/links.rs` (about 80), `storefront.rs` (about 230),
  `storefront/error.rs` (about 50), `method/storefront.rs` (about 60).
- `catalog` `intent_ops.rs` (653): S3 moves out about 90 lines; S4 adds
  about 3. It ends near 565. `intent_ops/input.rs`: +2.
  `intent_ops/checks.rs` (66): about +48 (four link refusals and the sixth
  key).
  `shop_ops.rs` (91): about +70. `image_ops/owners.rs` (101): about +15.
  `backup.rs` (214): about +45. New: `signed_write.rs` (about 90),
  `profile_addresses.rs` (about 35), `storefront_ops.rs` (about 300).
- `directory` `publication_ops.rs` (584): about +40. `search_ops.rs` (572):
  about +5. `client_sources.rs` (330): about +20.
- Tests: `roym_shop_e2e.rs` (285) about +110; `shop.rs` parity (181) about
  +30; `search_scripts.rs` (324) about +45; `contract.rs`: +1; new files
  `contract_storefront.rs` (about 560) and `contract_links.rs` (about 320),
  `storefront.rs` parity (about 260). None is on the oversized list.
- Hub: `screens/listings.ts` (800) −42 then +12; `listings/editor.ts`
  (504) +6. New: `records/link.ts` (about 70), `records/resolve.ts` (about
  90), `listings/storefront_editor.ts` (about 330),
  `listings/links_section.ts` (about 110).
- **Duplication.** The storefront write path and the intent write path
  share `signed_write.rs` and `profile_addresses.rs` (S3). The pointer row
  and history row writes are two `AppDataLayer::put` calls each; a helper
  for two lines would not pay. Run the `cargo dupes` recipe of `AGENTS.md`
  over the changed files after S4 and S9. If the workspace percent drops
  below the baseline, lower `MAX_EXACT_DUPLICATE_PERCENT` in the same
  commit (the ratchet rule).

### 7.4 Component size

The M08B rule (task.md section 1). Release `wasm32-wasip2`, one `target/`
folder; the "before" column is built at the merge base in the same folder.

| Component | Before (D3a after) | Limit | Why |
| --- | --- | --- | --- |
| `catalog` | 1,306,909 | +15% (about 196,000) | the storefront record, the link parser, `shop.resolve` |
| `directory` | 1,601,066 | +15% (about 240,100) | verifies a storefront (Q1 (a)) and links the link shape check |
| `transaction` | 2,965,417 | +15% (about 444,800) | links the link shape check through `IntentPayload::validate` |
| `profile` | 785,824 | +40 KB | no new record code |
| `conversation` | 1,069,028 | +40 KB | no new record code |
| `scheduling` | 716,776 | +40 KB | no new record code |
| `web` | 311,324 | +40 KB | no new record code |

Expected: `catalog` +30 to +60 KB, `directory` +10 to +25 KB, `transaction`
+3 to +10 KB. The Hub main script may grow by at most 5 KB (`gzip -9`);
D3b2 adds about 740 lines, which is more than D3a's 520 (+2,491 bytes), so
measure after S9, and stop and tell the owner if it passes. The Hindi
catalog may grow by at most 1 KB.

### 7.5 Hindi text

New messages, each in `en.ftl` and `hi.ftl`. The owner reviews the Hindi
before the merge of D3b2. About 27: `shop-heading`, `shop-name`,
`shop-about`, `shop-language`, `shop-images`, `shop-sections`,
`shop-section-add`, `shop-section-remove`, `shop-section-name`,
`shop-featured`, `shop-save`, `shop-saved`, `shop-visible-note`,
`shop-list-truncated` (with the count as a Fluent variable),
`listing-links-heading`, `listing-link-add`, `listing-link-remove`,
`listing-link-relation-related`, `listing-link-relation-accessory`,
`listing-link-relation-alternative`, `listing-link-relation-part-of`,
`listing-link-target`, `shop-error-featured-too-many`, and the error lines
for `storefront-name`, `storefront-intent-unknown`, `link-unknown` and
`shop-address-required` on the panel. The exact ids are fixed when the code
is written; `i18n/catalog.test.ts` checks both files.

### 7.6 How D3b avoids the kinds of findings in earlier reviews

- **A save-time check that also blocks a withdraw** (D3a P1): the link
  checks run in `set` only, with a test that withdraws past them (point 6).
- **A schema version asserted as a literal** (D3a R10, R14): scenario 117
  reads the constant (point 7), and section 3.2 lists every bump.
- **Struct literals missed, a step that does not build** (D1 P1, P2): S2
  counts and changes every `IntentPayload` literal in one commit.
- **Check order changed with no deviation** (D1 R14, D2 R2): the link
  shape check runs at the end of `validate`;
  `the_existing_refusals_come_first` proves it.
- **A test that proves a library, not product code** (D2 R7): the hint
  test runs `shop.resolve` and `intent.verify` on real nodes, and the Hub's
  mismatch rows run `resolve.ts`.
- **A demo step that does not open its screen** (D1 R12): S10 opens
  "Listings" and "Directory" before it uses them.
- **Planned tests not written, or named for another thing** (D1 R13, R23;
  D2 P21): section 6.12 and section 7.1 name the same tests, and the exit
  criteria name each file.
- **A test or doc that names one wire method when there are now two** (D2
  R5): points 1 and 2 and section 9 name each place.
- **New backlog rows outside their tables, blank lines in tables** (D3a R2,
  R12, D1 R18, R22): checked in status.md, the backlog and this plan before
  each commit.
- **Sizes not comparable** (D3a R3): section 7.4 builds "before" at the
  merge base in the same folder.
- **A number input that throws with no caller catching it** (D3a R11): the
  panel's save reads every section inside one `try` that writes the error
  line, as `buildEditor` does now.
- **History text in change docs edited** (D1 R16): new rows only.

## 8. Deferred backlog

- **Resolve** "A shop name in any script has no record and no search keys"
  ([deferred-backlog.md:588](../../deferred-backlog.md#L588)), with Q1 (a):
  move to "Recently resolved". With Q1 (b), change its target to D4 and
  say that the record exists.
- **Extend** "Translation hook points for opinions, and offering, want and
  storefront display" (`:589`): the storefront record now exists; its
  display and hook point are D5.
- **Extend** the row on unfenced read, change and write sequences (`:281`):
  `storefront.set`'s owner update is one more such sequence.
- **Extend** "Images are not in the `catalog` backup bundle" (`:232`): it
  covers storefront images too, and the bundle now has a `storefronts`
  section.
- **New** "A storefront cannot be hidden or withdrawn" (§10, target TBD): a
  saved storefront is served until the person saves another. Source:
  `crates/roym_catalog/src/app/storefront_ops.rs`.
- **New** "A changed shop name reaches a directory only with the next
  publish of each offering" (§11, target TBD, Q1 (a)): the name rides the
  publish input, and each new version spends one unit of the daily publish
  budget. The accepted option (a') of D-D3b-6 removes the spend for a
  republish of the same signed version. Source:
  `crates/roym_directory/src/app/publication_ops.rs`.
- **New** "A collection or featured list can name a withdrawn offering"
  (§10, target M08D D5): the record keeps the id; D5's page must skip an id
  that `shop.resolve` does not serve. Source:
  `crates/roym_core/src/storefront.rs`.
- **New** "A Hub user cannot link to another person's offering" (§10,
  target M08D D5, Q2 (a)): the node and the API accept it; the Hub's offering
  page adds the action. Source:
  `crates/roym_web/ui/src/listings/links_section.ts`.
- **Extend** "The Hub's listing form does not load a saved offering"
  (`:598`): it loses links too.
- No new `TODO` marker is added.

## 9. Living docs and the change docs at close-out

- **Shop change:** the Test cells of SH-1 (storefront), SH-8, SH-9, SH-10
  and SH-17 (`shop.resolve`); tick the D3b task; the deviations of section
  2.3. `status` stays `draft` until D5.
- **Intents change:** the Test cells of IN-14, IN-15 (`shop.resolve`) and
  IN-17 (D3b's bumps); tick the D3b task; the deviations of section 2.3.
- **Multilingual change:** the ML-23 Test cell gains scenario 316; the
  deviation of section 2.3. `status` stays `done`.
- `AGENTS.md:264`: "`catalog`'s makes `shop.image` reachable — that one
  read-only method …" is false after D3b1. New text: `catalog`'s table
  makes two read-only methods reachable, `shop.image` and `shop.resolve`,
  each answering only for an active offering or the current storefront.
- `docs/system-architecture.md:923`: "`catalog` answers one read-only method
  to other nodes, `shop.image`" becomes two methods; add the storefront
  record and the record link in the same paragraph.
- `docs/developer-guide.md`: the part on the image methods (near `:1837`)
  gains "The shop methods": `storefront.*`, `shop.resolve`, the link grammar
  and its vectors file. It says that `shop.resolve` serves an active
  offering to any caller, whatever its `open_to` says; `open_to` is a
  stated rule, not a gate. The codes table (near `:1951`) gains the new
  codes; the `shop-answer-too-large` row (`:1955`) names the 256 KiB cap of
  `shop.resolve`.
- `docs/TERMINOLOGY.md`: "Storefront", "Collection" and "Record link".
- `docs/roym-integrated-experience-spec.md`: the listing owner's setup
  step gains the shop panel (D3b2).
- `docs/system-requirements-spec.md`: check for a sentence on shops or
  links; change only if one is now false.
- `docs/demo/demo.md`: story 70's new part (D3b2).
- `docs/planning/traceability-matrix.md`: change only if a row names
  `catalog`'s wire methods.
- The demo close-out: the shop doc's `demo:` already lists story 70.

## 10. Exit criteria

- [x] The owner's answers to Q1 to Q6 are recorded in this plan and in the
      change docs' deviations (2026-12-03: all (a); Q1 also accepts option
      (a')).
- [x] Each code of section 6.12 has its tests, and they pass in both
      builds. Proof: the rows of section 6.12 name their tests, and the
      code-review rounds R1 to R19 closed every finding with a failing run
      and a passing run after the undo.
- [x] Every test of section 7.1 exists and passes: `link/tests.rs`,
      `storefront/tests.rs`, `intent/tests/links.rs`,
      `contract_storefront.rs`, `contract_links.rs`, parity `storefront.rs`
      (309 to 314), `shop.rs` (315), `search_scripts.rs` (316 and 317 to
      318), `roym_shop_e2e.rs` (the two new rows and the renamed probe),
      and the Hub tests. Counts: 1,139 crate rows; 145 `method_contract`;
      337 parity rows (1 skipped); 7 `roym_shop_e2e`; 954 Hub rows in 92
      files.
- [x] The method shape cases exist: `storefront_set_new`,
      `storefront_get_found`, `storefront_get_missing`,
      `storefront_verify_good`, `shop_resolve_offering`,
      `shop_resolve_storefront` and `directory_shop_call_resolve`. No other
      shape file changed, except `directory_publications_with_row.json`,
      whose key order changed when `directory.publications` gained two
      optional fields (recorded as a deviation).
- [x] A link to another person's offering is resolved at that person's
      node and verified. Proof:
      `a_link_to_another_persons_offering_resolves_and_verifies` passes.
- [x] `shop.resolve` serves only an active offering and the current
      storefront, with one not-found answer for every other case. Proof:
      `shop_resolve_answers_not_found_for_each_hidden_case` in both builds.
- [x] The golden terms file is unchanged. Proof:
      `git diff --exit-code 842b9e0f..HEAD -- crates/roym_core/src/as_listed/tests/golden_terms.json`
      is empty.
- [x] `intent.withdraw` does not run the link checks. Proof:
      `withdraw_does_not_run_the_link_checks`.
- [x] Story 70 passes in `mise run demo`, and the other stories still pass.
      Proof: `mise run verify` runs the Playwright demo suite.
- [x] `catalog` 10 and `directory` 9, each with its comment; scenario 117
      reads the constant.
- [x] Sizes (components, Hub script, Hindi catalog) recorded in task.md
      section 1 and within limits; the owner reviewed the Hindi
      (2026-12-04).
- [x] Test cells, deviations, living docs and backlog rows of sections 8
      and 9 are done.
- [x] `mise run verify` passes with no `--skip`, for each PR: D3b1
      ([#412](https://github.com/syneroym/syneroym/pull/412)) and D3b2
      ([#413](https://github.com/syneroym/syneroym/pull/413), verify passed
      2026-12-04).

## 11. What D3b does not do

- A shop page, an offering page, or any display of a storefront, its
  collections or an offering's links to a buyer (D5).
- A Hub action to link to another person's offering (D5, Q2 (a)).
- A browse query, facets or `shop.browse` (D4).
- A storefront at a directory, or a "shop" search hit (Q1 (a)); the
  directory keeps only the name, for search.
- A way to hide or withdraw a storefront (section 8).
- Translation rows for the storefront's texts in the Hub, and the
  translation hook point for storefront display (D5, ML-26).
- Links on a want, or links from a storefront (the record has collections
  and featured offerings, not links).
- A link to a record type other than `intent` from an offering; the grammar
  allows any type, `shop.resolve` serves `intent` and `storefront`.
- A Hub edit form that loads a saved offering's links (the D3a backlog row).
- Video, stock or a shop for a visitor with no node (shop doc non-goals).
