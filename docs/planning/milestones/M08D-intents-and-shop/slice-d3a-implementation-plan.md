# M08D slice D3a — Attribute values and variants: implementation plan

*Reader: the developer (or AI) who builds slice D3a, and the project owner,
who answers the questions in section 2.1. You do not have the planning
conversation. This plan is meant to stand alone.*

**Status: plan written, 2026-12-02, by Claude Opus 5.5 (Claude Code). Plan
review round 1 (Claude Sonnet 5.5) is folded: 8 items fixed, 0 open
(2026-12-02). The owner answered section 2.1 on 2026-12-02: Q1 to Q6 are
all (a), the plan's recommendation (Q3 accepts the limits as written). The
change docs' deviation rows record the same answers.**

**Base.** Every link was checked on `main` at `bc252b03` after plan review
round 1 (2026-12-02). That tree holds slice D2 (PR #409, merged as
`bc252b03`) and #410. [status.md](status.md) marks D2 "Merged". Step S0
checks the links again on `main` when the branch is cut. Links are relative
to this folder.

**Dependencies.** [task.md](task.md), section 4: D3a comes after D2, and
nothing runs beside it. D1 and D2 are "Merged" in [status.md](status.md).
Their reviews ([slice-d1-review.md](slice-d1-review.md),
[slice-d2-review.md](slice-d2-review.md)) have 0 open items. The owner
answered section 2.1 and a different tool reviewed this plan (round 1, now
0 open), so the code work can start.

**Size and PRs.** task.md sizes D3a as M. Checked against the code, it is
about 1,000 lines of production code (core 380, `catalog` 30, `transaction`
40, `roymctl` 15, Hub 520) and about 1,300 lines of tests. That is M. This
plan keeps **one PR**. The record fields, the as-listed change and the editor
share one wire shape, and a reviewer needs all three to check it. Branch:
`feat/m08d-d3a-attributes-variants`, cut from `main` at `bc252b03`.

## 0. Read first, and the rules

- `AGENTS.md`. The rules this slice touches most:
  - `mise run verify` before you finish (background job, about 20 minutes,
    no `--skip` in the final run).
  - No planning ids in code, comments, test names or `.wit`, `.toml`,
    `.json`, `.ftl` files: no "M08D", "D3a", "SH-7", "IN-11", "Q4",
    "D-D3a-2" or review ids. ADR numbers are allowed.
  - Comments never cite size rules.
  - **File size.** Production files at most 800 lines (the Hub's `.ts`
    files too, by review). New test `.rs` files at most 800 lines. Files on
    `xtask/oversized-test-files.txt` may not grow (section 7.3).
  - **Function size.** `clippy::too_many_lines` at 100. Add no suppression.
  - **Module layout.** `foo.rs` beside `foo/`, never `mod.rs` in `src/`.
  - **Ports.** Two-node tests use the shared harness
    (`crates/substrate/tests/common`), never a port literal.
  - The import clean-up pass, the deferred backlog, the living-docs
    close-out, the demo close-out and the ratchet updates.
  - Every `roym_*` crate change needs `mise run build:roym` before you
    trust a parity run ([task.md](task.md), section 1).
  - Do not commit on `main`.
- [task.md](task.md): section 3 (D3a), section 1 (component size limit),
  section 4 (order), section 5 (criteria a later slice finishes), section 7
  (backlog rows).
- The shop change: [roym-shop](../../changes/roym-shop/change.md). It owns
  SH-5, SH-6 and SH-7, "Attributes in the taxonomy" and "Variants". Its
  `## Deviations` section wins over its main text.
- The intents change: [roym-intents](../../changes/roym-intents/change.md).
  It owns IN-11 (how a variant becomes deal terms), the kind table ("The
  fields of each kind"), the refusal codes, IN-17 (schema versions), and
  the want's `required_attributes` ("The want").
- The agreements change: [roym-agreements](../../changes/roym-agreements/change.md).
  It owns AG-44 and AG-45, the `AsListed` block and the mapping table of
  "Agree as listed".
- The D2 plan ([slice-d2-implementation-plan.md](slice-d2-implementation-plan.md))
  for the layout after D2, and both review files. Section 7.6 says how this
  plan avoids the kinds of findings they hold.

### Terms used in this plan

- **Attribute:** a typed property of an offering, such as `fabric`,
  `size` or `seats`. The base taxonomy defines some attributes: a code, the
  categories it belongs to, and a **type** (`choice` with a list of choice
  codes, `number` with an optional unit, `yes-no`, or `text`). See
  [TERMINOLOGY.md](../../../TERMINOLOGY.md), "Taxonomy (Roym)".
- **Attribute value:** one `{ code, value }` pair in a record. The value is
  a JSON string, a JSON integer or a JSON boolean.
- **Known attribute:** an attribute code that the base taxonomy of this
  build defines. **Unknown attribute:** any other well-formed code.
- **Parent rule:** a child category has its own attributes and the
  attributes of its group. `groceries` (child of `food`) has `diet`.
- **Variant:** one buyable version of an offering, such as "Size M". It
  has an id, a signed label, attribute values, an amount and an optional SKU
  (stock-keeping unit, the owner's own product code).
- **Lowest amount rule:** an offering with variants keeps its `price`, and
  `price.amount_minor` must equal the lowest variant amount. A reader that
  does not know variants then shows a "from" price.
- **Tap:** a person's one action "Agree as listed". The tap sends an
  enquiry with an `as_listed` block (`AsListed`), signed by the person.
- **Save-time check:** a check that only `intent.set` runs, on the owner's
  own node, before it signs. **Shape check:** a check in
  `IntentPayload::validate`, which every node runs when it verifies a
  record (the owner's node, a directory, a searcher, `transaction`).

## 1. What D3a does, in one paragraph

After D3a, an offering can carry attribute values (for example
`fabric = cotton`) and up to 32 variants (for example "Size M" for ₹1,200
and "Size L" for ₹1,300). Every node checks their shape. The owner's node
also checks, when it saves, that a value of a known attribute has the
attribute's type (a `fabric` must be one of its choice codes). A value of an
unknown attribute is kept as it is. "Agree as listed" now names one variant:
the enquiry's `as_listed.variant` is no longer refused, and both nodes build
the deal terms from that variant's amount, with the variant's label joined
to the offering title in the deal's scope. In the Hub, the listing editor
shows the attributes of the chosen categories (with the parent rule) and a
table of variants. The search result does not yet let a person pick a
variant: on an offering with variants, the tap panel says "Ask" (section
2.1, Q5); D5 adds the choice.

## How this is shown to an end user

D3a, the person who offers something (Bob):

- Bob opens "Listings" and writes an offering, "Cotton kurta". He picks the
  category "Clothing".
- The form now shows the fields of that category: "Fabric" and "Size". Bob
  picks "Cotton" for the fabric.
- In a new part, "Kinds and sizes", Bob adds two rows: "Size M" for ₹1,200
  and "Size L" for ₹1,300, and picks the size of each row.
- The price field now says the listing starts at ₹1,200. He saves.

D3a, the person who looks (Alice):

- Alice sees nothing new on her search result. If Bob's listing can be
  agreed as listed, the "Agree as listed" panel says that this listing comes
  in more than one kind, and asks her to use "Ask". D5 lets her pick the
  size and agree.

How a developer can see it work:

- `cargo nextest run -p syneroym-roym-core variant attribute`: each shape
  rule, each type check, and the built terms of a tap on "Size L".
- `cargo nextest run -p syneroym-substrate --test roym_as_listed_e2e`
  (Q6 (a)): node B taps "Agree as listed" on node A's size L; both nodes
  reach `agreed` with the size L amount and the scope
  `"Cotton kurta — Size L"`.
- `mise run demo`: story 70 shows Bob setting the fabric and two sizes, and
  reads the saved record back with `intent.get`.

## 2. Points for the owner

### 2.1 Questions

Each question has options and a recommendation. A decision that a change
doc or task.md already records is not asked again (section 5 lists the ones
this plan follows).

#### Q1. Where is a value checked against its attribute's type?

SH-6 says "a value of a defined attribute is checked against its type". The
base taxonomy is compiled into each build
([taxonomy.rs:19](../../../../crates/roym_core/src/taxonomy.rs#L19)), so a
newer build can know an attribute or a choice that an older build does not.
Today no record field is checked against the taxonomy, "so a node accepts a
code that a newer taxonomy adds"
([system-architecture.md:925](../../../system-architecture.md#L925)).

- (a) **At save only.** `intent.set` checks each value of a known attribute
  against its type, on the owner's node, before it signs. Every verifier (a
  directory, a searcher, `transaction`) checks the shape only. A record
  signed by hand with `fabric = 42` verifies everywhere, and a reader shows
  such a value as raw code and text, as it shows an unknown attribute.
- (b) **Everywhere.** `IntentPayload::validate` checks the types, so every
  verifier refuses a wrong type.
- **Recommendation: (a).** With (b), a choice code added in a later build
  makes every older node refuse the new offering: it drops out of search on
  an older directory, and an older searcher cannot verify it. (a) keeps the
  rule of the architecture doc. The owner's own Hub never sends a wrong type,
  because it offers only the defined choices. The cost of (a): a reader
  (D4's filter, D5's page) must treat a value whose type does not match as
  an unknown value. D4 and D5 take this rule from the shop doc's deviation.

**Owner answer: (a), 2026-12-02.**

#### Q2. May an offering carry a known attribute that its categories do not define?

`fabric` is defined for `clothing`. A seller may put `fabric = silk` on an
offering in `home-repair`, or on an offering whose only category is a
group's own code that the base taxonomy does not have (for example
`handloom`).

- (a) **Allowed.** The value is checked by its type (Q1), whatever the
  categories are. The Hub offers only the attributes of the chosen
  categories, with the parent rule.
- (b) **Refused** (`attribute-not-for-category`), with the parent rule.
  An offering whose categories are all outside the base taxonomy can then
  carry only unknown attributes.
- **Recommendation: (a).** (b) blocks the group-own categories that the
  taxonomy allows on purpose, and it gives the record a second reason to
  depend on the build's taxonomy. The Hub's choice of fields already guides
  the person. D4's facets count a value under its code, so a stray value
  costs nothing.

**Owner answer: (a), 2026-12-02.**

#### Q3. The first limits

| Limit | Value | Why |
| --- | --- | --- |
| Attribute values on one offering | 16 | the want's limit today ([want.rs:22](../../../../crates/roym_core/src/intent/want.rs#L22)) |
| Variants on one offering | 32 | 6 sizes × 5 colours fits; a larger range is more than one offering |
| Attribute values on one variant | 8 | a variant differs in a few properties |
| `variant_id` | 1 to 32 characters of `[a-z0-9-]` | the intents doc, "Variants" |
| Variant `label` | 1 to 128 bytes in each language | the attribute value limit ([want.rs:24](../../../../crates/roym_core/src/intent/want.rs#L24)) |
| Variant `sku` | at most 64 bytes | `MAX_SKU_LEN` ([intent.rs:59](../../../../crates/roym_core/src/intent.rs#L59)) |
| Variant `amount_minor` | 0 to 10^15 | `MAX_DECLARED_VALUE_MINOR` ([deal.rs:23](../../../../crates/roym_core/src/deal.rs#L23)), so the built terms never fail on the amount |
| A number value | −(2^53 − 1) to 2^53 − 1 | the Hub reads a JSON number as a double; a larger integer loses digits |
| A text or choice value | 1 to 128 bytes | today's `MAX_ATTRIBUTE_VALUE_LEN` |

- **Recommendation: accept these values.** The signed size check
  (`intent-too-large`, IN-18) still bounds the whole record: 32 variants
  with labels in five languages are about 27 KB.

**Owner answer: (a), 2026-12-02 (the limits are accepted as written).**

#### Q4. In which languages is a variant's label?

The deal's scope is the offering title joined with the label, "in each
language of the offering" (IN-11). Every text of a deal must have the same
set of languages (AG-39, `check_record_text`,
[deal.rs:496](../../../../crates/roym_core/src/deal.rs#L496)).

- (a) **Exactly the offering's languages.** The label's `lang` is the
  offering's `lang`, and its translations have the offering's translation
  languages, as the deal texts must today
  ([intent/as_listed.rs:202](../../../../crates/roym_core/src/intent/as_listed.rs#L202)
  to `:208`). Otherwise `variant-label-languages`. The Hub writes the label
  in the main language only in D3a, so the Hub refuses variants on a listing
  that has translations, with a message. D5 adds the translation rows,
  together with the deal texts' rows (backlog row "The listing form's
  as-listed texts have no translation rows").
- (b) **Translations optional.** A label may leave out a translation
  language; the scope in that language uses the original label.
- **Recommendation: (a).** The label is contract text that the counterparty
  agrees to. With (b), a person who reads Hindi agrees to a scope whose
  variant name the owner never wrote in Hindi. (a) is also the rule the
  deal texts already follow, so the Hub has one limit to lift in D5, not
  two.

**Owner answer: (a), 2026-12-02.**

#### Q5. What does the "Agree as listed" panel do on an offering with variants?

The panel ([as_listed_tap.ts:78](../../../../crates/roym_web/ui/src/screens/as_listed_tap.ts#L78))
sends a tap with no variant. The node would refuse it with
`variant-required`.

- (a) **"Ask" until D5.** The panel says "This listing comes in more than
  one kind. Ask the owner, or choose a kind on the listing's page when it
  comes." and sends nothing, as it does for a slot offering today
  ([:113](../../../../crates/roym_web/ui/src/screens/as_listed_tap.ts#L113)
  to `:116`). D5 adds the choice on the offering page and on the search
  result (SH-16).
- (b) **A choice now.** The panel gets a list of the variants with their
  prices; the tap names the chosen one.
- **Recommendation: (a).** task.md puts the Hub's choice in D5 ("naming
  the chosen variant in `as_listed.variant`"), and story 70's tap is D5's
  step. D3a proves the path in Rust and through `roymctl` (Q6). The cost:
  between D3a and D5 a Hub user cannot agree as listed to an offering with
  variants.

**Owner answer: (a), 2026-12-02.**

#### Q6. Does D3a build the deferred two-node as-listed test and parity 255?

The backlog row "The two-node as-listed test, parity 255, the native wiring
test and the extra Playwright cases are not built"
([deferred-backlog.md:700](../../deferred-backlog.md#L700)) has the
trigger "when a feature needs the two-node Rust test or parity 255", and
task.md asks this plan to decide.

- (a) **Build one two-node test.** `roym_as_listed_e2e.rs` with one test:
  a counterparty taps size L of an instant offering, and both nodes reach
  `agreed` with the size L terms. Leave parity 255, the native wiring test
  and the extra Playwright cases in the row, with a narrower text.
- (b) **Build none.** Rely on service tests on each side.
- (c) **Build all four.**
- **Recommendation: (a).** The variant is the first as-listed field that
  must travel from the counterparty's signed enquiry to the owner's build
  and back, and no story can show it before D5 (Q5). Each side's service
  test uses a hand-made envelope, so only a two-node test proves that both
  builds agree on the same signed bytes. Parity 255 and the others add
  nothing for the variant.

**Owner answer: (a), 2026-12-02.**

### 2.2 Points found while reading

1. **No production code reads the taxonomy today.** `Taxonomy::parse` and
   `BASE_JSON` are used only by `roym_core`'s own tests
   ([taxonomy/tests.rs:5](../../../../crates/roym_core/src/taxonomy/tests.rs#L5)).
   The Hub reads `base.json` itself
   ([taxonomy.ts:1](../../../../crates/roym_web/ui/src/taxonomy/taxonomy.ts#L1)).
   So the save-time check (Q1 (a)) adds the parse and the 6,666-byte file
   to `catalog` only (section 7.4).
2. **Two types share one name.** The taxonomy's type definition is
   `taxonomy::AttributeValue`
   ([taxonomy.rs:47](../../../../crates/roym_core/src/taxonomy.rs#L47)),
   and the want's value is `intent::want::AttributeValue`
   ([want.rs:81](../../../../crates/roym_core/src/intent/want.rs#L81)). D3a
   renames the first to `AttributeType` (a Rust name only; the JSON keeps
   `"value": { "type": ... }`), and moves the second to
   `intent/attributes.rs`, where offerings use it too.
3. **The want's value is a placeholder.** `AttributeValue.value` is a
   `String`, checked by shape only, "until the shop's typed value replaces
   it" ([want.rs:78](../../../../crates/roym_core/src/intent/want.rs#L78)
   to `:84`). The backlog row "A want's `required_attributes` hold a code
   and a text only" ([deferred-backlog.md:596](../../deferred-backlog.md#L596))
   targets D3a. D3a widens the value (D-D3a-1) and runs the save-time check
   on a want's values too. A want's stored values are strings, which stay
   valid.
4. **`intent.rs` is 728 lines.**
   ([intent.rs](../../../../crates/roym_core/src/intent.rs)). Two fields
   and about ten error variants would pass 800. Step S1 first moves
   `IntentError` and its `impl` (lines 252 to 408, 157 lines) to
   `intent/error.rs`, with no other change.
5. **`screens/listings.ts` is 794 lines.** Mounting the two new sections
   adds about 12 lines. Step S9 first moves `availabilityEditor`
   ([listings.ts:702](../../../../crates/roym_web/ui/src/screens/listings.ts#L702)
   to `:766`, 65 lines) to `listings/availability_editor.ts`, with no
   other change.
6. **The variant is refused in one place, and built as `None` in four.**
   `AsListed::validate` refuses `variant` with `variant-not-supported`
   ([as_listed.rs:66](../../../../crates/roym_core/src/as_listed.rs#L66),
   code at [transaction/error.rs:164](../../../../crates/roym_core/src/transaction/error.rs#L164)).
   `EnquiryPayload::validate` calls it on every node
   ([transaction.rs:279](../../../../crates/roym_core/src/transaction.rs#L279)).
   `transaction` builds a consent with `variant: None` in four places: the
   tap ([enquiry_ops/as_listed.rs:123](../../../../crates/roym_transaction/src/app/enquiry_ops/as_listed.rs#L123)),
   the owner's answer ([answer.rs:343](../../../../crates/roym_transaction/src/app/as_listed_ops/answer.rs#L343)),
   the owner's status read ([status.rs:118](../../../../crates/roym_transaction/src/app/as_listed_ops/status.rs#L118))
   and the automatic acceptance ([accept.rs:98](../../../../crates/roym_transaction/src/app/as_listed_ops/accept.rs#L98)).
   Each must carry the variant (D-D3a-5).
7. **The automatic acceptance reads its consent from a stored row.**
   `AsListedRow` keeps `record_id`, `slot` and `valid_until_secs` from the
   signed enquiry, but no variant
   ([enquiry_ops/as_listed.rs:53](../../../../crates/roym_transaction/src/app/enquiry_ops/as_listed.rs#L53)
   to `:70`). D3a adds `variant` to the row, and `transaction`'s
   `SCHEMA_VERSION` goes from 11 to 12
   ([app.rs:66](../../../../crates/roym_transaction/src/app.rs#L66)).
8. **The tap's input has no variant.** `AsListedInput` has
   `deny_unknown_fields` and no `variant`
   ([enquiry_ops/as_listed.rs:25](../../../../crates/roym_transaction/src/app/enquiry_ops/as_listed.rs#L25)
   to `:36`). `roymctl roym transaction enquiry --as-listed <file>` builds
   it ([roymctl transaction.rs:228](../../../../apps/roymctl/src/commands/roym/transaction.rs#L228)
   to `:251`). D3a adds `variant` to the input and `--variant` to `roymctl`.
9. **The new fields break 14 Rust literals of `IntentPayload` in 9 files**
   (the D1 review's P2 lesson): `catalog`'s `build_payload`
   ([intent_ops.rs:438](../../../../crates/roym_catalog/src/app/intent_ops.rs#L438));
   in `roym_core`, `as_listed/tests.rs` (`:67`; `:462` spreads `base()`, so
   it needs no change), `intent/as_listed/tests.rs` (`:35`),
   `intent/tests.rs` (`:81`, `:641`), `record/tests/wire_words.rs` (`:286`);
   `directory`'s `search_ops/tests.rs` (`:14`); the query library's
   `tests/helpers.rs` (`:122`, `:174`, `:216`, `:291`, `:411`);
   `transaction`'s `tests/as_listed_fixture.rs` (`:43`); parity's
   `as_listed.rs` (`:148`). Step S2 changes all 14 in one commit, so the
   workspace builds at its end. `AsListed` already has its `variant` field,
   so no `AsListed` literal breaks.
10. **The want's value type change breaks 4 test literals**
    (`intent/tests/want.rs:149`, `:160`, `:171`, and `:172`, which names the
    renamed `AttributeValueLength`). Step S1 owns them.
11. **The Hub's deal texts have no translations either.** `asListedBlock`
    writes each deal text in the main language only
    ([editor.ts:331](../../../../crates/roym_web/ui/src/listings/editor.ts#L331)
    to `:351`), so a listing with translations cannot have deal terms in the
    Hub today. Q4 (a) gives variants the same limit, and D5 lifts both.
12. **The category picker has no change callback.**
    `CategoryPickerOptions` has `className`, `max` and `selected` only
    ([category_picker.ts:10](../../../../crates/roym_web/ui/src/taxonomy/category_picker.ts#L10)
    to `:14`). The attribute part must redraw when the categories change, so
    D3a adds an optional `onChange`.
13. **The Hub already has the attribute and choice labels.** `taxonomy.ts`
    has `attributeLabel` and `choiceLabel`
    ([taxonomy.ts:114](../../../../crates/roym_web/ui/src/taxonomy/taxonomy.ts#L114)
    to `:120`), and both label files hold them (`en.ftl:153` to `:181`). D3a
    adds no taxonomy label. It adds `attributesFor(categories)` with the
    parent rule.
14. **A removed variant makes the owner's node wait.** The owner's node
    answers from the current version
    ([answer.rs:343](../../../../crates/roym_transaction/src/app/as_listed_ops/answer.rs#L343)).
    If that version no longer has the named variant, `terms_from_offering`
    refuses with `variant-unknown`, and `evaluate` returns
    `Verdict::Wait` with that reason
    ([answer.rs:372](../../../../crates/roym_transaction/src/app/as_listed_ops/answer.rs#L372)
    to `:375`), as for every other `NotComplete` reason. The owner's Hub
    shows the default text "not complete"
    ([messages.ts:988](../../../../crates/roym_web/ui/src/screens/messages.ts#L988)
    to `:1007`), and the owner answers with a normal quote. D3a keeps this.
15. **The owner's enquiry card does not show the variant.** It shows
    "agree as listed" and the intent id
    ([enquiry.ts:126](../../../../crates/roym_web/ui/src/cards/templates/enquiry.ts#L126)
    to `:133`). D3a adds the variant id to that line, so the owner knows
    which size was asked for.

### 2.3 Deviations written now

This plan differs from the change docs in the places below. Each row is
written now in the `## Deviations` section of the doc that owns the
criterion or the design, in a block "Written when the D3a plan was written
(2026-12-02)". A row that depends on an owner answer names the question.

- [roym-shop](../../changes/roym-shop/change.md), Deviations: SH-6 save-time
  check (Q1); the value's JSON types; a known attribute outside the
  categories (Q2); SH-6's display half moves to D5; SH-5's parent rule in
  the Hub only, the Rust rule with D4's facets; SH-7's limits (Q3), label
  languages (Q4), the new codes, and the Hub's variant ids.
- [roym-intents](../../changes/roym-intents/change.md), Deviations: IN-11's
  three codes are reasons, not codes; a malformed variant id; a removed
  variant waits; the want's typed values; the kind table's top-level
  `attributes`; IN-17's two bumps.
- [roym-agreements](../../changes/roym-agreements/change.md), Deviations:
  AG-44's mapping with a variant; the Hub's tap panel until D5 (Q5).

## 3. What D3a meets

### 3.1 Criteria

| Criterion | Owner doc | Part | How D3a meets it |
| --- | --- | --- | --- |
| SH-5 | shop | the rest: the parent rule | The Hub's `attributesFor` offers a group's attributes on its children; Hub tests. The Rust rule comes with D4's facets (deviation). |
| SH-6 | shop | values and the check | `IntentPayload.attributes`; shape check everywhere; type check of known attributes at save (Q1 (a)); unknown attributes kept. Showing a value is D5 (deviation). |
| SH-7 | shop | all | `IntentPayload.variants` with `variant_id`, `label`, `attributes`, `amount_minor`, `sku`; the lowest amount rule (`variant-price`); an enquiry names one variant through `as_listed.variant`. |
| IN-11 | intents | all | `AsListed::validate` checks the id's shape; `terms_from_offering` refuses `variant-required`, `variant-unknown`, `variant-not-offered`, takes the variant's amount for both declared values, and joins the title and the label in each language. |
| AG-44 | agreements | variants | Both nodes build and compare the variant terms; the two-node test (Q6 (a)). The Hub's choice is D5 (Q5 (a)). |
| AG-45 | agreements | variants | No change: `not_limited` and `instant_cap` stay one value per offering (intents Q4, decided). A test shows an instant offering with variants. |
| IN-5 | intents | `required_attributes` "by type in D3a" | The want's values use the typed value and the save-time check. |
| IN-17 | intents | D3a's bumps | `catalog` 9, `transaction` 12 (section 3.2). |

Not in D3a: SH-16 (the Hub's choice of a variant, D5); D4's facets and the
browse price filter over variants (SH-11, SH-13); showing attribute values
to another person (D5).

### 3.2 `SCHEMA_VERSION` (IN-17)

The rule of the D1 plan, section 3.3: a service bumps when a stored row
that it writes changes its shape.

| Service | Today | D3a | Why |
| --- | --- | --- | --- |
| `catalog` | 8 ([app.rs:29](../../../../crates/roym_catalog/src/app.rs#L29)) | 9 | its own stored records gain `attributes` and `variants`; an older build would drop them on import and build terms with no variant |
| `transaction` | 11 ([app.rs:66](../../../../crates/roym_transaction/src/app.rs#L66)) | 12 | `AsListedRow` gains `variant` |
| `directory` | 8 | — | it stores a stranger's envelope unchanged, and no column or index changes (as for images in D2) |
| `profile`, `scheduling`, `conversation`, `web` | — | — | nothing stored changes |

## 4. Behaviour-change audit

**Wire changes (between nodes).**

- The intent payload gains `attributes` (offerings, at most 16) and
  `variants` (offerings, at most 32). Both are left out of the JSON when
  empty, so an offering without them signs the same bytes as before, and
  the golden terms file does not change.
- `validate` (every verifier) refuses a want with either field
  (`field-not-for-kind`, field `attributes` or `variants`), and checks the
  shape of every value and variant (D-D3a-2, D-D3a-3).
- A want's `required_attributes` values may now be a string, an integer or
  a boolean. Today's string values stay valid.
- A want's `required_attributes` may no longer hold two values with one code
  (`attribute-duplicate`). Wants are local in M08D, so no stored want is
  affected. A want that must ask for two values of one attribute is a design
  question for M08F (section 8).
- An enquiry's `as_listed.variant` is accepted when it is 1 to 32
  characters of `[a-z0-9-]`. A malformed one is refused with
  `variant-unknown`. The code `variant-not-supported` is gone.
- `terms_from_offering`: an offering with variants needs a variant
  (`variant-required`); the variant must be one of the version's
  (`variant-unknown`); an offering without variants refuses one
  (`variant-not-offered`). These are reasons (`data.reason`) under
  `as-listed-not-complete` or `as-listed-waiting`, as `not-an-offering` is
  ([developer-guide.md:1932](../../../developer-guide.md#L1932)).
- The built terms of a variant tap: both declared values are the variant's
  amount; the counterparty's description is that amount's text; the scope is
  `"<title> — <label>"` in each language.

**Local method changes.**

- `intent.set` takes `attributes` and `variants`, refuses the new codes,
  and checks the type of each known attribute value before it signs
  (`attribute-value`, with `data.attribute`). It runs the type check on a
  want's `required_attributes` too. `intent.withdraw` never runs the type
  check: taking an offering down does not depend on the taxonomy.
- `enquiry.set`'s `as_listed` input takes `variant`. The tap's row stores
  it. The owner's answer, the owner's status read and the automatic
  acceptance use it.
- `roymctl roym transaction enquiry --as-listed <file> --variant <id>`.

**Visible behaviour changes (Hub).** The listing editor shows the
attributes of the chosen categories, and a "Kinds and sizes" table with a
"Code" field per row. With variants, the amount input is read-only and shows
the lowest amount (with the note "From the lowest kind"), the Hub sends that
amount, and it refuses a `quote-only` model with a message. The Hub refuses
variants on a listing with translations, with a message (Q4 (a)). The
"Agree as listed" panel says "Ask" on an offering with variants (Q5 (a)).
The owner's enquiry card names the variant id.

**Stays the same.** Every other method and code; an offering without
variants and its built terms (the golden file); `can_agree_as_listed` on a
directory hit (`as_listed_ready` does not look at variants, so an offering
with variants still shows the action, and the panel then says "Ask");
directory search itself, publication and the publication limit; images;
`not_limited` and `instant_cap`; every existing Fluent key; the
directory's stored rows.

**Grows with no cap.** The code of `directory.search` does not change, but
its answer grows when offerings carry variants. It has no byte cap until
D4's cap (SH-13), and a page of 50 large envelopes can pass the Hub route's
1 MiB answer limit. D3a records this in section 8 and does not add the cap.

## 5. Decisions this plan makes

Decisions recorded in change docs or task.md are followed, not asked again:
`not_limited` is one value for the whole offering (intents Q4), complete
terms need a currency entry (intents Q3), the scope joins the title and the
label with `" — "` (intents, "Variants"), the lowest amount rule
(`variant-price`, shop "Variants"), the variant record (shop SH-7), and the
taxonomy as the place for attribute definitions (shop Q3).

### D-D3a-1. The attribute value type

`intent/attributes.rs` (new) holds the one value type that offerings,
variants and wants use. It replaces the want's placeholder.

```rust
/// One attribute value. The JSON type follows the attribute's type: a choice
/// code or a text is a string, a number is an integer, a yes-or-no is a
/// boolean. An unknown attribute may hold any of the three.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttributeValue {
    pub code: String,
    pub value: AttributeScalar,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum AttributeScalar {
    YesNo(bool),
    Number(i64),
    Text(String),
}

pub const MAX_ATTRIBUTES: usize = 16;          // on an offering, and a want's required values
pub const MAX_VARIANT_ATTRIBUTES: usize = 8;
pub const MAX_ATTRIBUTE_CODE_LEN: usize = 64;  // moved from want.rs
pub const MAX_ATTRIBUTE_VALUE_LEN: usize = 128; // moved from want.rs
/// The Hub reads a JSON number as a double, so a larger integer would lose digits.
pub const MAX_ATTRIBUTE_NUMBER: i64 = 9_007_199_254_740_991;
```

- `untagged` tries `bool`, then `i64`, then `String`. A signed payload holds
  no non-integer number, so a float never reaches it.
- Rejected: a value that is always a string (`"4"`, `"true"`). It needs one
  more parse in D4's filter and a rule for `"04"`, and the JSON already has
  the three types.
- Rejected: a tagged value (`{ "choice": "cotton" }`). A choice and a text
  are both strings on the wire; the taxonomy tells them apart, and an
  unknown attribute has no type to tag.

**The shape check** (`attributes::check_shape(values, max)`, in
`validate`, every node):

| Rule | Error | Code |
| --- | --- | --- |
| more than `max` values | `IntentError::TooManyAttributes` | none (a message), as today |
| a code not 1 to 64 of `[a-z0-9-]` | `IntentError::AttributeCodeShape(code)` | none, as today |
| two values with one code | `IntentError::AttributeDuplicate(code)` | `attribute-duplicate`, `data.attribute` |
| a text of 0 or over 128 bytes, or a number outside ±`MAX_ATTRIBUTE_NUMBER` | `IntentError::AttributeValueShape(code)` (renamed from `AttributeValueLength`) | none |

The two existing errors keep "no code", because the Hub never sends such a
value: its fields come from the taxonomy. The duplicate gets a code because
the Hub's two places for a value (the offering and a variant) can collide
(D-D3a-3).

**The type check** (`attributes::check_types(payload, taxonomy)`, save
only, Q1 (a)). For each value of the offering, of each variant, and of a
want's `required_attributes`, when the code is a known attribute:

| Type | Accepted value | Otherwise |
| --- | --- | --- |
| `choice` | a string that is one of its choice codes | `attribute-value` |
| `number` | an integer (the unit is the taxonomy's, never in the value) | `attribute-value` |
| `yes-no` | a boolean | `attribute-value` |
| `text` | a string | `attribute-value` |

The error is `IntentError::AttributeValue { code: String }`, with code
`attribute-value` and `data.attribute` naming the attribute. An unknown
code passes. The check does not look at the categories (Q2 (a)).

The check runs from `catalog`'s `intent.set` only, through
`checks::check_attribute_types`. It is not part of `checks::before_signing`,
because `write_version` calls that function too, and `intent.withdraw` must
never refuse to take an offering down because this build's taxonomy changed.

**The taxonomy at run time.** `taxonomy::base() -> Option<&'static Taxonomy>`
parses `BASE_JSON` once (`std::sync::OnceLock`) and answers `None` if it
does not parse. The base file is checked by `base_taxonomy_parses_and_validates`,
so `None` is a build bug: `intent.set` answers an internal error then, and
never skips the check. `taxonomy::AttributeValue` becomes
`taxonomy::AttributeType` (point 2 of section 2.2), and
`Taxonomy::attribute(code) -> Option<&AttributeDef>` finds one definition.

### D-D3a-2. The variant record

`intent/variants.rs` (new):

```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Variant {
    /// Stable across versions of the offering; unique in it.
    pub variant_id: String,
    /// Signed text in the offering's languages; part of a deal's scope.
    pub label: LocalText,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attributes: Vec<AttributeValue>,
    /// In the offering's `price.currency`.
    pub amount_minor: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sku: Option<String>,
}

pub const MAX_VARIANTS: usize = 32;
pub const MAX_VARIANT_ID_LEN: usize = 32;
pub const MAX_VARIANT_LABEL_LEN: usize = 128;
```

`IntentPayload` gains, after `images`:

```rust
    /// Values of the offering's attributes. Offerings only; a want states
    /// its required values in `want`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attributes: Vec<AttributeValue>,
    /// The buyable versions of the offering. Offerings only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variants: Vec<Variant>,
```

**The checks** (`variants::validate(payload)`, in `validate`, every node),
in this order:

| # | Rule | Code |
| --- | --- | --- |
| 1 | more than 32 variants | `variants-too-many` |
| 2 | a `variant_id` not 1 to 32 of `[a-z0-9-]`, or one that appears twice | `variant-id`, `data.variant` |
| 3 | a `label` that `LocalText::validate("variant label", 128)` refuses (empty text, too long, a bad translation) | `variant-label`, `data.variant` |
| 4 | a `label` whose `lang` is not the offering's `lang`, or whose translation languages are not the offering's translation languages (Q4 (a)) | `variant-label-languages`, `data.variant` |
| 5 | a variant's attributes fail the shape check with max 8, or name a code that the offering's own `attributes` name | as D-D3a-1 (`attribute-duplicate` for the second) |
| 6 | an `amount_minor` below 0 or over 10^15 | `variant-price`, `data.variant` |
| 7 | a `sku` over 64 bytes | `IntentError::SkuTooLong`, no code, as today |
| 8 | variants present, and no `price`, or `price.model` is `quote-only`, or `price.amount_minor` is not the lowest variant amount | `variant-price` |

The new `IntentError` variants carry the variant id as a `String`, and a
new accessor `IntentError::data_variant()` (and `data_attribute()`) gives
`catalog`'s `checks::refusal` the value for `data.variant` (or
`data.attribute`), next to `field()` and `reason()`
([checks.rs:29](../../../../crates/roym_catalog/src/app/intent_ops/checks.rs#L29)
to `:42`).

**Where the checks run in `validate`.** After `validate_as_listed`, at the
end, for an offering only:

```rust
pub fn validate(&self) -> Result<(), IntentError> {
    self.validate_common()?;
    self.validate_kind()?;
    match self.kind { /* unchanged */ }
    self.validate_translations()?;
    self.validate_as_listed()?;
    if self.kind == IntentKind::Offer {
        attributes::check_shape(&self.attributes, MAX_ATTRIBUTES)?;
        variants::validate(self)?;
    }
    Ok(())
}
```

So every refusal that exists today keeps its place (the D1 review's R14
lesson), and the label languages are compared with translations that have
already passed their own check.

**The kind table** ([kind.rs:20](../../../../crates/roym_core/src/intent/kind.rs#L20)
to `:43`) gains two want rows, after `images`:
`("attributes", !payload.attributes.is_empty())` and
`("variants", !payload.variants.is_empty())`.

**The want's own values.** `want.rs`'s `validate_attributes` becomes a
call to `attributes::check_shape(&want.required_attributes, MAX_ATTRIBUTES)`.
`MAX_REQUIRED_ATTRIBUTES` stays as a name for the same 16. This adds one
refusal that today's want check does not make: two values with one code
(`attribute-duplicate`). A want that needs two values of one attribute ("size
`m` or `l`") is a design question for M08F (section 8).

### D-D3a-3. The variant attributes and the offering attributes

A code is either on the offering or on its variants, never both (row 5
above). Two variants may hold the same codes with different values (size
`m` and size `l`), and they may hold different codes. Two variants may also
hold equal values: the label tells them apart, and refusing it would add a
rule that no reader needs.

### D-D3a-4. Agree as listed with a variant

In [as_listed.rs](../../../../crates/roym_core/src/as_listed.rs):

- `AsListed.variant`'s doc comment says what it is: "The variant the person
  chose, by `variant_id`. Required when the offering has variants."
- `AsListed::validate` ([:62](../../../../crates/roym_core/src/as_listed.rs#L62)
  to `:82`): replace the refusal with a shape check. A variant that is not
  1 to 32 of `[a-z0-9-]` is refused with
  `TransactionError::VariantUnknown` (renamed from `VariantNotSupported`,
  code `variant-unknown`, [transaction/error.rs:113](../../../../crates/roym_core/src/transaction/error.rs#L113)).
  A malformed id can never name a variant, so the reason is the same.
- `NotComplete` ([intent/as_listed.rs:80](../../../../crates/roym_core/src/intent/as_listed.rs#L80)
  to `:122`) gains `VariantRequired`, `VariantUnknown` and
  `VariantNotOffered`, with the codes `variant-required`,
  `variant-unknown` and `variant-not-offered`.
- `terms_from_offering` ([as_listed.rs:105](../../../../crates/roym_core/src/as_listed.rs#L105)):
  after the slot match and the id check, before the amount:

  ```rust
  let variant = chosen_variant(offering, as_listed.variant.as_deref())?;
  let amount_minor = match variant {
      Some(v) => v.amount_minor,
      None => price.amount_minor.ok_or(NotComplete::Invalid("amount-minor-missing"))?,
  };
  ```

  ```rust
  /// The variant a tap names. An offering with variants needs one of its
  /// own; an offering without variants takes none.
  fn chosen_variant<'a>(
      offering: &'a IntentPayload,
      named: Option<&str>,
  ) -> Result<Option<&'a Variant>, NotComplete> {
      match (offering.variants.is_empty(), named) {
          (true, None) => Ok(None),
          (true, Some(_)) => Err(NotComplete::VariantNotOffered),
          (false, None) => Err(NotComplete::VariantRequired),
          (false, Some(id)) => offering
              .variants
              .iter()
              .find(|v| v.variant_id == id)
              .map(Some)
              .ok_or(NotComplete::VariantUnknown),
      }
  }
  ```

- The scope ([:149](../../../../crates/roym_core/src/as_listed.rs#L149)
  to `:157`) moves into `scope_of(offering, variant)`:

  ```rust
  /// The offering title, joined with the variant's label in each language.
  /// The join text is part of the contract: both nodes build the same value.
  const VARIANT_JOIN: &str = " — ";

  fn scope_of(offering: &IntentPayload, variant: Option<&Variant>) -> LocalText {
      let join = |title: &str, label: Option<&str>| match label {
          Some(label) => format!("{title}{VARIANT_JOIN}{label}"),
          None => title.to_string(),
      };
      LocalText {
          lang: offering.lang.clone(),
          text: join(&offering.title, variant.map(|v| v.label.text.as_str())),
          translations: offering
              .translations
              .iter()
              .map(|t| TextTranslation {
                  lang: t.lang.clone(),
                  text: join(&t.title, variant.map(|v| label_in(&v.label, &t.lang))),
              })
              .collect(),
      }
  }
  ```

  `label_in` reads the label's translation in that language. Row 4 of
  D-D3a-2 makes it always present on a verified offering; if it is missing,
  `label_in` falls back to the label's own text, so the function never
  panics and the size check still runs. `VARIANT_JOIN` is U+2014 with one
  space on each side, as the intents doc writes it.
- `owner_commitment` and `counterparty_commitment` already take
  `amount_minor` and `amount_text`; they get the variant's. The owner's
  `description` stays the offering's summary (the intents doc changes only
  the scope).
- `ready` and `as_listed_ready` do not change. A directory hit of an
  offering with variants still carries `can_agree_as_listed: true`.

### D-D3a-5. The variant in `transaction`

- `AsListedInput` gains `#[serde(default)] pub variant: Option<String>`.
  `resolve` puts it into the consent
  ([enquiry_ops/as_listed.rs:123](../../../../crates/roym_transaction/src/app/enquiry_ops/as_listed.rs#L123)
  to `:128`). `terms_from_offering` then refuses a missing, unknown or
  unwanted variant before the enquiry is signed, with
  `as-listed-not-complete` and the reason
  ([:177](../../../../crates/roym_transaction/src/app/enquiry_ops/as_listed.rs#L177)
  to `:181`, unchanged).
- `AsListedRow` gains
  `#[serde(default, skip_serializing_if = "Option::is_none")] pub(crate) variant: Option<String>`,
  copied in `store` from the signed enquiry's consent, as `slot` is
  ([:159](../../../../crates/roym_transaction/src/app/enquiry_ops/as_listed.rs#L159)
  to `:173`).
- `accept.rs:98` builds the consent with `variant: row.variant.clone()`.
- `answer.rs:343` and `status.rs:118` build the consent with
  `variant: consent.variant.clone()`, from the signed enquiry, as they do
  for `slot`.
- `SCHEMA_VERSION` 11 to 12, with its comment.

### D-D3a-6. The Hub

- **`taxonomy.ts`**: `attributesFor(categories: readonly string[]): RawAttribute[]`,
  exported with the type. It returns, in taxonomy order and with no
  repeat, every attribute whose `categories` hold one of the codes or the
  group of one of the codes (`categoryGroupOf`). `attributeType(code)`
  answers the definition of one code.
- **`category_picker.ts`**: `CategoryPickerOptions.onChange?: (codes: string[]) => void`,
  called after each add and remove.
- **`listings/attribute_controls.ts`** (new): one control per attribute
  definition: a `select` of the choice labels (`choiceLabel`) with an empty
  first entry for a choice; an integer input with the unit label for a
  number; a `select` "—", "Yes", "No" for yes-no; a text input for text.
  `read()` answers the set values as `{ code, value }` with the JSON type of
  D-D3a-1. Each control has the class `listing-attribute-<code>` (offering)
  or `listing-variant-attribute-<code>` (variant row).
- **`listings/attributes_section.ts`** (new): a fieldset "Details of this
  listing" that redraws its controls from `attributesFor` on each
  `onChange` of the category picker, and keeps the values of the codes
  that are still shown.
- **`listings/variants_section.ts`** (new): a fieldset "Kinds and sizes"
  with "Add a kind" and, per row, a label input (`listing-variant-label`),
  a code input (`listing-variant-id`) prefilled with `variantIdFromLabel`
  when the row is created and kept when the owner edits the label in this
  form, an amount input (`listing-variant-amount`), a SKU input
  (`listing-variant-sku`), the attribute controls of the chosen categories,
  and "Remove". At most 32 rows. `read()` answers the rows, with each row's
  code.
- **`listings/variants.ts`** (new, pure): `variantIdFromLabel(label, taken)`
  (lower case, runs of other characters to `-`, trimmed, at most 32; when
  nothing is left or the id is taken, `v<n>` where `n` is the lowest
  positive integer not used by another row in this form), and
  `variantParams(rows, lang, exponent, offeringCodes)`, which builds the
  `variants` array with each row's `variant_id`, refuses an empty label or
  amount, an id that is not 1 to 32 characters of `[a-z0-9-]`
  (`listing-error-variant-id`), and a code that the offering already sets
  (`ListingInputError` with a message), and answers the lowest amount.
- **`editor.ts`**: `ListingForm` gains `attributes` and `variants`.
  `buildSetListingParams` sends `attributes` when any is set, and
  `variants` when any row exists. With variants it refuses translations
  (`listing-error-variants-translations`, Q4 (a)), turns the price on, and
  uses the lowest variant amount as `price.amount_minor`. While a row
  exists it refuses a `quote-only` price model
  (`listing-error-variants-price-model`) before calling the node, uses the
  price block's currency for every variant amount, and refuses an empty or
  unknown currency with the existing message.
- **`screens/listings.ts`**: mounts the two sections after the categories
  and before the price, and passes `onChange` to the picker. The first
  variant row turns the price block on: its enabled box is checked, so the
  owner does not check it. While a variant row exists, the price block's
  amount input is read-only and shows the lowest amount, with the note
  "From the lowest kind".
- **`screens/as_listed_tap.ts`**: `ListingPayload` gains
  `variants?: unknown[]`. After the slot check, a payload with variants
  shows `as-listed-variant-offering` and sends nothing (Q5 (a)).
- **`cards/templates/enquiry.ts`**: `as_listed` gains `variant?: string`;
  with a variant, the line is `request-agree-as-listed-variant`
  ("Agree as listed: { $id }, kind { $variant }").

### D-D3a-7. `roymctl`

`roymctl roym transaction enquiry --as-listed <file> --variant <id>`: a new
`#[arg(long)] variant: Option<String>` next to `as_listed`
([transaction.rs:87](../../../../apps/roymctl/src/commands/roym/transaction.rs#L87)).
`--variant` without `--as-listed` is refused by the command, as
`--slot-window` without `--slot` is. The entry gets `"variant"` when set.

## 6. Step-by-step changes

Each step builds, and its named tests pass, at its end. The whole Rust
workspace builds at the end of every step from S2 on (S1 changes only
`roym_core`). `npm test` passes from S9; Playwright from S10.

### 6.0 Step S0 — Start the branch

- `git switch main && git pull && git switch -c
  feat/m08d-d3a-attributes-variants`.
- Check the links of this plan again on that tree (they were checked on
  `main` at `bc252b03`).
- Record the "before" sizes (section 7.4) in one `target/` folder.

### 6.1 Step S1 — The value type and the type check (`roym_core`)

**Commits:**

1. `refactor(roym-core): move the intent error to its own file`: move
   `IntentError` and its `impl` from `intent.rs` (`:252` to `:408`) to
   `intent/error.rs`, `pub use error::IntentError;` in `intent.rs`. No
   other change. `cargo nextest run -p syneroym-roym-core` passes.
2. `feat(roym-core): type attribute values`: `intent/attributes.rs`
   (D-D3a-1) with `AttributeValue`, `AttributeScalar`, the constants,
   `check_shape` and `check_types`; `want.rs` uses them (point 10 of
   section 2.2 fixes the four test literals); `IntentError` gains
   `AttributeDuplicate(String)`, `AttributeValue { code: String }`,
   renames `AttributeValueLength` to `AttributeValueShape(String)`, and
   gains `data_attribute()`; `taxonomy.rs` renames `AttributeValue` to
   `AttributeType` and adds `base()` and `Taxonomy::attribute`.
- Tests: `intent/tests/attributes.rs` (section 7.1).
- At its end: `cargo nextest run -p syneroym-roym-core attribute taxonomy want`.

### 6.2 Step S2 — The variant record, and every literal (`roym_core` and fixtures)

**Commit:** `feat(roym-core): add offering attributes and variants`.

- `intent/variants.rs` (D-D3a-2), the two fields on `IntentPayload`, the
  two kind-table rows, the `validate` tail, the new `IntentError` variants
  with codes, and `data_variant()`.
- Add `attributes: Vec::new(), variants: Vec::new()` to the 14 literals of
  point 9 of section 2.2, in every crate, in this commit.
- Add `mod attributes;` and `mod variants;` to `intent/tests.rs`.
- `catalog`'s `build_payload` takes the two fields from the input (S4 adds
  them to `SetIntentInput`; in this commit it fills empty vectors).
- Tests: `intent/tests/variants.rs` and the two want rows in
  `intent/tests/kind.rs` (section 7.1).
- Closing check: `cargo nextest list -p syneroym-roym-core | grep -c variants`
  is not 0, so a missing `mod` line would show.
- At its end: `cargo clippy -q --workspace --all-targets --all-features`
  and `cargo nextest run -p syneroym-roym-core`.

### 6.3 Step S3 — Agree as listed with a variant (`roym_core`)

**Commit:** `feat(roym-core): build as-listed terms for a variant`.

- D-D3a-4: `AsListed::validate`, the renamed `TransactionError` variant,
  the three `NotComplete` variants, `chosen_variant`, `scope_of`,
  `label_in`.
- Tests: `as_listed/tests/variant.rs`; the changed row in
  `transaction/tests/as_listed.rs` (`variant_is_reserved_and_refused`
  becomes `a_malformed_variant_id_is_refused`). The golden test passes
  with no change to `golden_terms.json`.
- At its end: `cargo nextest run -p syneroym-roym-core as_listed`.

### 6.4 Step S4 — `catalog`

**Commit:** `feat(catalog): save attribute values and variants`.

- `SetIntentInput` gains `#[serde(default)] pub attributes: Vec<AttributeValue>`
  and `#[serde(default)] pub variants: Vec<Variant>`
  ([input.rs:19](../../../../crates/roym_catalog/src/app/intent_ops/input.rs#L19)
  to `:65`); `build_payload` copies them.
- `checks::check_attribute_types(payload)` calls
  `attributes::check_types(payload, taxonomy)`; `intent_ops::set` calls it
  right after its own `checks::before_signing` and before
  `image_ops::check_stored`. `checks::before_signing`, and so
  `write_version` and `intent.withdraw`, never calls it, so taking an
  offering down does not depend on the taxonomy. With `base()` = `None` it
  answers `Response::internal_error("the base taxonomy does not parse")`.
- `checks::refusal` adds `data.attribute` and `data.variant`.
- `SCHEMA_VERSION` 8 to 9, with its comment.
- Tests: `method_contract/contract_variants.rs` (new) and the shape
  `intent_get_variants.json` in `shapes_catalog.rs`.
- At its end: `cargo nextest run -p syneroym-roym-web --test method_contract variant attribute`.

### 6.5 Step S5 — `transaction`

**Commit:** `feat(transaction): carry the chosen variant of a tap`.

- D-D3a-5.
- Tests: `app/tests/as_listed_variant.rs` (new); `as_listed_fixture.rs`
  gains `variant_offering()` (two variants, `m` 1,200 and `l` 1,300, EUR).
- At its end: `cargo nextest run -p syneroym-roym-transaction as_listed`.

### 6.6 Step S6 — `roymctl`

**Commit:** `feat(roymctl): name a variant in an as-listed enquiry`.

- D-D3a-7, with a unit test of the params it builds.
- At its end: `cargo nextest run -p roymctl transaction`.

### 6.7 Step S7 — Parity and the two-node test

**Commit:** `test(roym): agree as listed to a variant on both builds and two nodes`.

- `mise run build:roym` first.
- `dual_build_parity/variants.rs` (new, `mod variants;` in
  `dual_build_parity.rs`): scenarios 306, 307 and 308 (section 7.1). The
  variant offering's params go in `fixtures_variants.rs` (new, with its
  `#[path = "dual_build_parity/fixtures_variants.rs"] pub(crate) mod
  fixtures_variants;` line in `dual_build_parity.rs`), so `fixtures.rs`
  (742 lines) does not grow.
- `crates/substrate/tests/roym_as_listed_e2e.rs` (new, Q6 (a)).
- At its end: `cargo nextest run -p syneroym-roym-web --test dual_build_parity variants`
  and `cargo nextest run -p syneroym-substrate --test roym_as_listed_e2e`.

### 6.8 Step S8 — The Hub: move first

**Commit:** `refactor(roym-ui): move the availability editor to its own file`.

- Move `availabilityEditor` (`screens/listings.ts:702` to `:766`) to
  `listings/availability_editor.ts`, with its imports. No other change.
  `npm test` passes.

### 6.9 Step S9 — The Hub

**Commits** (one or more): `feat(roym-ui): edit attribute values and variants`,
`feat(roym-ui): say ask on a variant offering`.

- D-D3a-6, and the Fluent messages of section 7.5 in `en.ftl` and
  `hi.ftl`.
- Tests: section 7.1, Hub rows.
- Measure the Hub main script after this step (section 7.4).
- At its end: `mise run test:roym-ui`.

### 6.10 Step S10 — Story 70

**Commit:** `test(demo): bob sets the fabric and two sizes`.

- In story 70's first Bob step, after the category: pick "Cotton" in
  `.listing-attribute-fabric`; click "Add a kind" twice; fill the two rows
  ("Size M", `1200`, size `m`; "Size L", `1300`, size `l`).
- Delete the two old price lines in that step: the `.block-price
  .block-enabled` check and the `.price-amount-input` fill of `1200`. The
  first kind turns the price block on and makes the amount read-only, so the
  fill would fail with "element is not editable". The save step below proves
  the amount is 120000.
- In the save step, after the image checks: read `intent.get` and assert
  `attributes` is `[{ code: "fabric", value: "cotton" }]`, the two
  `variant_id`s are `size-m` and `size-l`, their amounts are 120000 and
  130000, and `price.amount_minor` is 120000.
- The story's top comment names the new part. Every step still opens its
  screen first (the D1 review's R12 lesson): the new actions are inside
  Bob's open editor.
- At its end: `mise run demo`.

### 6.11 Step S11 — Docs, sizes, backlog and checks

**Commit:** `docs: record attribute values and variants`.

- Sections 8 and 9. Add rows to the Deviations of the three change docs
  for anything the code did differently from this plan; never edit an
  earlier row.
- Sizes in task.md section 1 (section 7.4).
- `cargo dupes report` on the changed files, `cargo xtask check-file-lengths`,
  `check-duplication`, `check-change-docs`, then `mise run verify` with no
  `--skip`.

### 6.12 Each new refusal code and its tests

| Code | Where | Test (section 7.1) |
| --- | --- | --- |
| `attribute-duplicate` | `validate` | `an_attribute_code_appears_once`, `a_want_may_not_repeat_a_code`, `a_variant_may_not_repeat_an_offering_attribute`; contract row |
| `attribute-value` | `intent.set` (save) | each row of `check_types_rows`; contract `a_wrong_type_is_refused_on_save_with_its_attribute`; `a_hand_signed_wrong_type_still_verifies` |
| `variants-too-many` | `validate` | `thirty_two_variants_are_accepted_and_thirty_three_are_not` |
| `variant-id` | `validate` | `a_variant_id_has_a_shape`, `a_variant_id_appears_once` |
| `variant-label` | `validate` | `a_variant_label_is_not_empty_or_too_long` |
| `variant-label-languages` | `validate` | `a_variant_label_has_the_offerings_languages` |
| `variant-price` | `validate` | `variant_price_rows` (no price, quote-only, not the lowest, below 0, over 10^15) |
| `field-not-for-kind` (`attributes`, `variants`) | `validate` | `a_want_may_not_hold_offering_attributes_or_variants` |
| `variant-unknown` (code) | `AsListed::validate` | `a_malformed_variant_id_is_refused` |
| `variant-required`, `variant-unknown`, `variant-not-offered` (reasons) | `terms_from_offering` | `each_variant_refusal_has_its_reason`; `enquiry_set_refuses_each_variant_reason`; parity 307 |

## 7. Tests

### 7.1 New tests, by criterion

**SH-6, D-D3a-1** — `roym_core/src/intent/tests/attributes.rs` (new):

- `each_scalar_type_round_trips` (`"cotton"`, `4`, `true` through JSON
  and back, and a want's old string value).
- `an_attribute_code_appears_once` (`attribute-duplicate`).
- `a_want_may_not_repeat_a_code` (the shared check also applies to a want's
  `required_attributes`).
- `sixteen_attributes_are_accepted_and_seventeen_are_not`.
- `an_attribute_code_has_a_shape`, `a_text_value_is_one_to_128_bytes`
  (0, 1, 128, 129 bytes).
- `a_number_value_fits_a_double` (±(2^53 − 1) accepted, ±2^53 refused).
- `check_types_rows`: `fabric` `"cotton"` passes; `fabric` `"khadi"`,
  `fabric` `4`, `seats` `"4"`, `seats` `4` passes, `home-visit` `"yes"`,
  `home-visit` `true` passes, `brand` `true`; each refusal names the code.
- `an_unknown_attribute_takes_any_type`.
- `a_known_attribute_outside_the_categories_is_checked_by_type` (Q2 (a):
  `fabric` on a `plumbing` offering passes as `"silk"`, fails as `4`).
- `check_types_reads_variants_and_wants`.
- In `taxonomy/tests.rs`: `the_base_taxonomy_loads_once_at_run_time`
  (`base()` is `Some` and finds `fabric`).

**SH-7, D-D3a-2, D-D3a-3** — `roym_core/src/intent/tests/variants.rs` (new):

- `an_offering_with_variants_round_trips`.
- `thirty_two_variants_are_accepted_and_thirty_three_are_not`.
- `a_variant_id_has_a_shape` (empty, 33 characters, `M`), `a_variant_id_appears_once`.
- `a_variant_label_is_not_empty_or_too_long` (128 and 129 bytes).
- `a_variant_label_has_the_offerings_languages` (a missing translation, an
  extra one, another main language).
- `eight_variant_attributes_are_accepted_and_nine_are_not`.
- `a_variant_may_not_repeat_an_offering_attribute`.
- `variant_price_rows` (no price; `quote-only`; `amount_minor` 1,300 with
  variants of 1,200 and 1,300; an amount of −1; 10^15 + 1; 10^15 passes).
- `a_variant_sku_is_bounded`.
- `the_existing_refusals_come_first` (an offering with a bad extension and
  a bad variant answers `extension-shape`).
- `intent/tests/kind.rs`: `a_want_may_not_hold_offering_attributes_or_variants`.

**IN-11, AG-44** — `roym_core/src/as_listed/tests/variant.rs` (new):

- `each_variant_refusal_has_its_reason` (`variant-required`,
  `variant-unknown`, `variant-not-offered`).
- `the_built_terms_take_the_variant_amount` (both declared values, the
  counterparty's description `"EUR 13.00"`).
- `the_scope_joins_the_title_and_the_label_in_each_language` (English and
  Hindi: `"Cotton kurta — Size L"`, `"सूती कुर्ता — साइज़ L"`).
- `an_offering_without_variants_builds_the_same_terms` (with `variant: None`).
- `an_instant_offering_with_variants_is_allowed` (AG-45: `not_limited` on
  the offering).
- `the_largest_variant_terms_pass_the_size_check` (a 160-byte title, a
  128-byte label, five languages).
- `transaction/tests/as_listed.rs`: `a_malformed_variant_id_is_refused`
  replaces `variant_is_reserved_and_refused`.
- The golden test is unchanged and passes.

**`catalog`** — `roym_web/tests/method_contract/contract_variants.rs` (new):

- `intent_set_saves_attributes_and_variants` (and `intent.get` reads them
  back).
- `intent_set_answers_each_new_refusal_code` (one row per code of section
  6.12 that `intent.set` answers, with `data.attribute` or
  `data.variant`).
- `a_wrong_type_is_refused_on_save_with_its_attribute`.
- `a_want_with_a_wrong_required_value_type_is_refused_on_save`.
- `a_hand_signed_wrong_type_still_verifies` (Q1 (a): an envelope signed in
  the test with `fabric = 42` passes `intent.verify`).
- `withdraw_works_for_a_value_the_taxonomy_does_not_know` (P1: a stored
  version with `fabric = "khadi"` is withdrawn successfully, so the type
  check cannot block taking an offering down).
- `thirty_two_variants_save` and `seventeen_attributes_do_not`.
- `shapes_catalog.rs`: the shape `intent_get_variants`.

**`transaction`** — `roym_transaction/src/app/tests/as_listed_variant.rs` (new):

- `enquiry_set_signs_the_variant_and_stores_it_in_the_row`.
- `enquiry_set_refuses_each_variant_reason` (missing, unknown, not offered).
- `the_owner_answers_with_the_variant_amount`.
- `the_owner_waits_when_the_current_version_dropped_the_variant` (reason
  `variant-unknown`, no decline).
- `the_automatic_acceptance_builds_with_the_stored_variant`.
- `the_status_read_names_the_variant_reason`.

**Parity** — `roym_web/tests/dual_build_parity/variants.rs` (new):

- `scenario_306_an_offering_with_attributes_and_variants_reads_back_parity`.
- `scenario_307_attribute_and_variant_refusals_agree_parity` (each
  `intent.set` code, and the three `enquiry.set` reasons).
- `scenario_308_quote_from_offering_takes_the_variant_amount_parity` (as
  scenario 254, [as_listed.rs:402](../../../../crates/roym_web/tests/dual_build_parity/as_listed.rs#L402),
  with variant `l`).

**Two nodes (Q6 (a))** — `crates/substrate/tests/roym_as_listed_e2e.rs` (new):

- `a_variant_tap_forms_an_agreement_at_the_variant_amount`: node A saves an
  instant offering (open to anyone, not limited, deal terms, variants `m`
  and `l`); node B verifies A's envelope and taps `l` through
  `enquiry.set`; with no `transaction.sync` by hand, both nodes reach
  `agreed`; the quote's terms on each node have declared values 1,300 and
  the scope `"Cotton kurta — Size L"`. It uses `RoymNode::full_bring_up`
  and the helpers of `common::roym_flow`.

**`roymctl`**: `as_listed_entry_names_the_variant` and
`a_variant_without_as_listed_is_refused`.

**Hub** (`crates/roym_web/ui/src`):

- `taxonomy/taxonomy.test.ts`: `attributesFor` rows (`clothing` gives
  `fabric` and `size`; `groceries` gives `diet` by its group; `food`
  itself gives `diet`; two categories give each attribute once; an
  unknown code gives none).
- `taxonomy/category_picker.test.ts`: `onChange` runs after an add and a
  remove.
- `listings/attribute_controls.test.ts` (new): each type reads back its
  JSON type; an empty control is not sent.
- `listings/attributes_section.test.ts` (new): the controls follow the
  categories, and a value of a code still shown is kept.
- `listings/variants.test.ts` (new): `variantIdFromLabel` rows (Latin,
  Devanagari gives `v1`, a taken id, 40 characters, and a new row takes the
  lowest free `v<n>`); `variantParams` rows (the lowest amount, an empty
  label, a bad id, a duplicate code with the offering).
- `listings/variants_section.test.ts` (new): add, remove, at most 32 rows;
  the code field is prefilled and kept when the label changes;
  `variants_keep_their_ids_when_a_row_is_added_first`.
- `listings/editor_variants.test.ts` (new): `buildSetListingParams` sends
  `attributes` and `variants`, sets `price.amount_minor` to the lowest
  amount, uses the price block's currency for the variant amounts, refuses
  variants with a translation, and refuses a `quote-only` price while a
  variant row exists.
- `screens/listings.test.ts`: `the first kind turns the price block on and
  makes the amount read-only`.
- `screens/as_listed_tap.test.ts`: `an offering with variants shows ask`.
- `cards/templates/enquiry.test.ts`: `names the variant of an as-listed request`.
- `i18n/catalog.test.ts` covers the new ids in both files.

**Demo** — story 70 (step S10).

### 7.2 Runs and proofs

- After every step: `cargo clippy -q --workspace --all-targets
  --all-features` (from S2) and the step's targeted run, redirected to a
  file (AGENTS.md, "Context Budget").
- `mise run build:roym` before every parity run.
- **Agree as listed is unchanged for other offerings.**
  `git diff main -- crates/roym_core/src/as_listed/tests/golden_terms.json`
  prints nothing.
- **The type check is save-only.** `a_hand_signed_wrong_type_still_verifies`
  and `withdraw_works_for_a_value_the_taxonomy_does_not_know` pass.
  `git grep -n 'check_types' -- crates` shows the definition, the
  `checks::check_attribute_types` wrapper, its one call in `intent_ops::set`,
  and tests; never in `before_signing`.
- **The old code is gone.** `git grep -n 'variant-not-supported' -- crates docs`
  prints nothing outside `docs/planning/milestones/`.
- **Each new test fails on the old code** (the D2 review's practice): run
  each new Rust test once against the code before its step, and note the
  failure in the PR text.
- **Story 70 shows the fabric and the sizes.** `mise run demo` passes.

### 7.3 Size risks (files)

- `intent.rs` (728): S1 moves `IntentError` out (−157); S2 adds about 15
  lines. It ends near 590.
- `intent/error.rs` (new, about 190 lines after S2).
- `as_listed.rs` (312): about +45 lines (`chosen_variant`, `scope_of`,
  `label_in`).
- `intent/as_listed.rs` (217): about +8 lines.
- `want.rs` (193): about −20 lines.
- `catalog`'s `intent_ops.rs` (650): +2 lines; `input.rs` (105): +4;
  `checks.rs` (49): +10.
- `transaction`'s `enquiry_ops/as_listed.rs` (about 230): +4;
  `accept.rs`, `answer.rs`, `status.rs`: one line each.
- `as_listed_owner.rs` (769) and `as_listed_accept.rs` (625): no change;
  the new tests go in `as_listed_variant.rs`.
- `as_listed/tests.rs` (532): no change; the new tests go in
  `as_listed/tests/variant.rs`.
- Parity `fixtures.rs` (742): no change; `fixtures_variants.rs` is new.
  `helpers.rs` (1,177, oversized list): no change.
- `apps/roymctl/src/commands/roym/transaction.rs` (864 lines, 756 outside
  the test module): about +15 lines in S6.
- Hub `screens/listings.ts` (794): S8 moves out 65 lines, S9 adds about
  14. It ends near 745.
- Hub `listings/editor.ts` (463): about +35 lines.
- Hub `listings/attribute_controls.ts`, `listings/attributes_section.ts`,
  `listings/variants.ts` and `listings/variants_section.ts`: new, about 90,
  60, 90 and 120 lines.
- Hub `screens/as_listed_tap.ts`: +6 lines.

### 7.4 Component size

The M08B rule (task.md section 1). Release `wasm32-wasip2`, one `target/`
folder, before (D2's "after" column) and after.

| Component | Before (D2 after) | Limit | Why |
| --- | --- | --- | --- |
| `catalog` | 1,233,614 | +15% (about 185,000) | new record code, the taxonomy parse and its 6,666-byte file |
| `directory` | 1,587,480 | +15% (about 238,100) | verifies records, so it links the variant checks |
| `transaction` | 2,948,273 | +15% (about 442,200) | the variant terms |
| `profile` | 785,824 | +40 KB | no new record code |
| `conversation` | 1,069,028 | +40 KB | no new record code |
| `scheduling` | 716,776 | +40 KB | no new record code |
| `web` | 311,324 | +40 KB | no new record code |

Expected: `catalog` +25 to +50 KB, `directory` and `transaction` +5 to +15
KB each. The Hub main script may grow by at most 5 KB (`gzip -9`); D3a adds
about 520 lines, so measure after S9 and stop and tell the owner if it
passes. The Hindi catalog may grow by at most 1 KB.

### 7.5 Hindi text

New messages, each in `en.ftl` and `hi.ftl`. The owner reviews the Hindi
before the merge. About 21: `listing-attributes-heading`,
`listing-attribute-unset`, `listing-attribute-yes`, `listing-attribute-no`,
`listing-variants-heading`, `listing-variant-add`, `listing-variant-remove`,
`listing-variant-label`, `listing-variant-id`, `listing-variant-amount`,
`listing-variant-sku`, `listing-price-from-lowest`,
`listing-error-variant-id`, `listing-error-variant-label-required`,
`listing-error-variant-amount`, `listing-error-variants-translations`,
`listing-error-variants-price-model`, `listing-error-attribute-twice`,
`as-listed-variant-offering`, `request-agree-as-listed-variant`, and the
error line for the codes `attribute-value` and `variant-price`. The exact
ids are fixed when the code is written; `i18n/catalog.test.ts` checks both
files.

### 7.6 How D3a avoids the kinds of findings in earlier reviews

- **Struct literals and fixtures missed** (D1 P1, P2): section 2.2 points
  9 and 10 count them, and steps S1 and S2 own each one.
- **A step that does not build** (D1 P1): S2 changes every literal in the
  same commit as the fields.
- **Check order changed with no deviation** (D1 R14, D2 R2): the new
  checks run at the end of `validate`, and the type check runs after
  `checks::before_signing` in `intent_ops::set`; `the_existing_refusals_come_first`
  proves it.
- **A code that is really a reason** (D1 R15): section 4 and the intents
  deviation say which names are reasons.
- **A demo step that does not open its screen** (D1 R12): step S10's new
  actions sit inside Bob's open editor.
- **Planned tests not written, or named for another thing** (D1 R13, R23;
  D2 P21): section 6.12 and section 7.1 name the same tests, and the exit
  criteria name each file.
- **A test that proves a library, not product code** (D2 R7):
  `a_hand_signed_wrong_type_still_verifies` runs `intent.verify`, and the
  scope test runs `terms_from_offering`.
- **History text in change docs edited** (D1 R16): step S11 adds rows and
  never edits earlier rows.
- **A blank line that splits a table** (D1 R18, R22): checked in
  status.md, the backlog and this plan before each commit.
- **Living docs that keep a false sentence** (D2 R5): section 9 names each
  sentence that D3a makes false.
- **Oversized files that grow** (the ratchet): section 7.3.

## 8. Deferred backlog

- **Resolve** "A want's `required_attributes` hold a code and a text only"
  ([deferred-backlog.md:596](../../deferred-backlog.md#L596)): move to
  "Recently resolved".
- **Narrow** "The two-node as-listed test, parity 255, the native wiring
  test and the extra Playwright cases are not built"
  ([:700](../../deferred-backlog.md#L700)), with Q6 (a): the two-node test
  is built (`roym_as_listed_e2e.rs`, one variant test); parity 255, the
  native wiring test and the extra Playwright cases stay, with the same
  trigger.
- **Extend** "The listing form's as-listed texts have no translation rows"
  (§12, target D5), with Q4 (a): the Hub refuses variants on a listing with
  translations until variant labels get translation rows too.
- **New** (Q5 (a)): "A Hub user cannot agree as listed to an offering with
  variants" (§10, target M08D D5): the panel says "Ask" until the offering
  page and the search result let a person pick a variant (SH-16).
- **New** (Q1 (a)): "A record can carry a value of a known attribute with
  the wrong type" (§11, target M08D D4 and D5): a hand-signed record
  verifies; D4's filter and facets and D5's page must treat such a value
  as an unknown value. Close it when both slices name their test.
- **New** (P2): "The Hub's listing form does not load a saved offering"
  (§10, target M08D D5): every save rebuilds the variant ids from the Code
  fields, so an edit form that loads the saved variants is needed to keep an
  id across saves. Source: `crates/roym_web/ui/src/screens/listings.ts`.
- **New** (P5): "A want cannot ask for two values of one attribute" (§10,
  target M08F): the shared shape check refuses two values with one code
  (`attribute-duplicate`). Decide whether a want may ask for "size `m` or
  `l`". Source: `crates/roym_core/src/intent/want.rs`.
- **New** (P6): "`directory.search` has no answer byte cap" (§11, target
  M08D D4): 50 hits of large envelopes can pass the Hub route's 1 MiB answer
  limit and fail the search with no hint. Add the cap with SH-13's 768 KiB
  rule. Source: `crates/roym_directory/src/app/search_ops.rs`.
- No new `TODO` marker is added.

## 9. Living docs and the change docs at close-out

- **Shop change:** the Test cells of SH-5 (the Hub's parent rule), SH-6
  and SH-7; tick the D3a task; the deviations of section 2.3. `status`
  stays `draft` until D5.
- **Intents change:** the Test cell of IN-11; tick the D3a task; the
  deviations of section 2.3; add `attributes` and `variants` to the record
  of "The intent record" only through a deviation row (the text above stays
  as history).
- **Agreements change:** the AG-44 Test cell gains the variant tests and
  `roym_as_listed_e2e.rs`; the deviations of section 2.3.
- `docs/system-architecture.md`, "Base Taxonomy and Structured Codes"
  (`:925`): the sentence "No field is checked against the taxonomy" is
  false after D3a. New text: only `intent.set` on the owner's node checks
  a value of a known attribute against its type; every verifier checks the
  shape, so a node still accepts a code or a choice that a newer taxonomy
  adds.
- `docs/system-requirements-spec.md`, "Service Variation Dimensions"
  (`:724`): two bullets, attribute values and variants.
- `docs/developer-guide.md`: the codes table (near `:1932`) gains the new
  codes and the three reasons; "Add a code to the base taxonomy" (`:1780`)
  says that a new choice is checked at save from the next build; the
  `roymctl` enquiry example gains `--variant`.
- `docs/TERMINOLOGY.md`: "Attribute value" and "Variant".
- `docs/roym-integrated-experience-spec.md`: the listing owner's setup step
  gains attributes and kinds.
- `docs/demo/demo.md`: story 70's new part.
- `AGENTS.md`: no sentence is made false (checked: the architecture
  paragraph names services and admit tables, not record fields).
- `docs/planning/traceability-matrix.md`: change only if a row names
  listing fields.
- The demo close-out: the shop doc's `demo:` already lists story 70.

## 10. Exit criteria

- [x] The owner's answers to Q1 to Q6 are recorded in this plan and in the
      change docs' deviations (2026-12-02: all (a)).
- [x] Each code and reason of section 6.12 has its tests, and they pass in
      both builds. Proof: the rows of section 6.12 name their tests, and
      `mise run verify` runs them in both builds (`method_contract`,
      `dual_build_parity` 306 to 308) and in `roym_core`, `transaction` and
      `roymctl`.
- [x] Every test of section 7.1 exists and passes:
      `intent/tests/attributes.rs`, `intent/tests/variants.rs`,
      `as_listed/tests/variant.rs`, `method_contract/contract_variants.rs`,
      `app/tests/as_listed_variant.rs`, `dual_build_parity/variants.rs`
      (306 to 308), `roym_as_listed_e2e.rs`, the `roymctl` tests and the
      Hub tests. Proof: the full suite in `mise run verify` passes.
- [x] A hand-signed record with a wrong type verifies, and `intent.set`
      refuses the same values. Proof:
      `a_hand_signed_wrong_type_still_verifies` and
      `a_wrong_type_is_refused_on_save_with_its_attribute` pass in
      `method_contract`.
- [x] The two-node test reaches `agreed` on both nodes with the variant's
      amount and scope. Proof: `roym_as_listed_e2e` passes.
- [x] The golden terms file is unchanged. Proof: a `git diff` of
      `crates/roym_core/src/as_listed/tests/golden_terms.json` against
      `origin/main` prints nothing.
- [x] Story 70 passes in `mise run demo`, and the other stories still pass.
      Proof: the Playwright job of `mise run verify` runs every demo story.
- [x] `catalog` 9 and `transaction` 12, each with its comment. Proof:
      `crates/roym_catalog/src/app.rs` and
      `crates/roym_transaction/src/app.rs`.
- [x] Sizes (components, Hub script, Hindi catalog) recorded in task.md
      section 1 and within limits; the owner reviewed the Hindi. Proof: the
      sizes are in task.md section 1; the owner reviewed the Hindi text on
      2026-12-03.
- [x] Test cells, deviations, living docs and backlog rows of sections 8
      and 9 are done.
- [x] `mise run verify` passes with no `--skip`.

## 11. What D3a does not do

- Let a Hub user pick a variant and agree as listed (D5, Q5 (a)).
- Show attribute values or variants to another person (D5's offering
  page).
- Facets, the browse query, the price filter over variants, or the
  directory's attribute and price columns (D4).
- The parent rule in Rust (D4, with the facets).
- Check a value's type when a record is verified (Q1 (a)).
- Refuse an attribute that the offering's categories do not define (Q2 (a)).
- Translation rows for variant labels in the Hub (D5, Q4 (a)).
- A per-variant `not_limited`, stock or instant cap (intents Q4).
- Agree as listed for more offering kinds (task.md section 6, question 2).
- Parity 255, the native wiring test, or more Playwright as-listed cases
  (Q6 (a)).
- An edit form that loads a saved offering and keeps its variant ids (D5,
  P2).
- A byte cap on a directory search answer (D4, SH-13, P6).
- The storefront, collections and record links (D3b).
