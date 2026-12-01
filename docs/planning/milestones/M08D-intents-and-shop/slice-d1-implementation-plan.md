# M08D slice D1 — The intent record in `catalog`: implementation plan

*Reader: the developer (or AI) who builds slice D1, and the project owner,
who answers the questions in section 2.1. You do not have the planning
conversation. This plan is meant to stand alone.*

**Status: plan written, 2026-11-30, by Claude Opus 5.5 (Claude Code), on
`docs/roym-intents-change-doc` (the D0 branch, PR #406). Plan review round
1 by Claude Sonnet 5.5 ([slice-d1-review.md](slice-d1-review.md)): 19
findings, all fixed in this text (fix round 1, Claude Opus 5.5). Confirm
round 1 by Claude Sonnet 5.5: P1 to P19 confirmed; P20 (the Hub guard
misses the renamed error codes) fixed in this text (fix round 2, Claude
Opus 5.5). The owner answered section 2.1 on 2026-11-30: (a) for Q1 to
Q7.**

**Base.** Every file path and line number below was checked on `main` at
`b953571e` (2026-11-30). The D0 branch changes only docs, so the code is
the same there. Links are relative to this folder. Step A0 and step B0
check each line again, because D1a moves many of them.

**Dependencies.** [task.md](task.md), section 4: D1 comes after D0 and
nothing runs beside it. D0 is on PR #406 and not merged yet. Both D0 review
files have no item with status `Open` (checked 2026-11-30, after the P29
fix `c1d3d7b8`): [intents review](../../changes/roym-intents/review.md),
[shop review](../../changes/roym-shop/review.md). This plan merges with D0
in PR #406. The code work starts after PR #406 merges.

**Size and PRs (Q1).** task.md sizes D1 as L. Checked against the code, the
rename alone changes about 253 files (section 2.2, point 1), and the record work
adds about 1,700 lines of production code. This plan splits D1 into two
parts. Each part is one PR that passes `mise run verify`:

- **D1a — Names only (L, mostly mechanical).** The record, its id, its
  methods, its error codes, its collections, its backup section and every
  other wire or stored name take the names of the intents doc's
  [Names](../../changes/roym-intents/change.md#names) table. No behaviour
  changes, except the values that come from the names: record ids, intent
  ids, slot ids, collection names and backup sections. A guard test keeps
  the old word out. IN-1, IN-2. Branch: `feat/m08d-d1a-intent-names`.
- **D1b — The intent record (L).** The `kind`, `price` and `accepts` on an
  offering, the want with `gives` and a budget, the refusal codes, the
  places that keep a want on its node, the new "complete terms" rule, the
  service list translations, the size check before signing, an optional
  `shop_address`, the Hub's quote form fill and the editor's
  "accepts" section, and story 50. IN-3 to IN-10, IN-12, IN-13, IN-17,
  IN-18. Branch: `feat/m08d-d1b-intent-record`, cut from `main` after D1a
  merges.

## 0. Read first, and the rules

- `AGENTS.md`. The rules this slice touches most:
  - `mise run verify` before you finish each PR (background job, about 20
    minutes, no `--skip` in the final run).
  - No planning ids in code, comments, test names or `.wit`, `.toml`,
    `.json`, `.ftl` files: no "M08D", "D1a", "IN-3", "Q2", "D-D1-4" or
    review ids. ADR numbers are allowed.
  - Comments never cite size rules.
  - **File size.** Production `.rs` files at most 800 lines (the gate
    counts code lines, without in-file test modules); new test `.rs` files
    at most 800 lines. Section 7.3 lists the files near the cap. Put new
    code in new files.
  - **Function size.** `clippy::too_many_lines` at 100. Add no suppression.
  - **Module layout.** `foo.rs` beside `foo/`, never `mod.rs` in `src/`.
    A file move (`listing.rs` to `intent.rs`) moves its folder too.
  - **Ports.** Two-node tests use `common::alloc_ports` and the shared
    harness (`crates/substrate/tests/common`), never a literal.
  - The import clean-up pass, the deferred backlog, the living-docs
    close-out, the demo close-out and the ratchet updates.
  - Every `roym_*` crate change needs `mise run build:roym` before you
    trust a parity run ([task.md](task.md), section 1).
  - Do not commit on `main`.
- [task.md](task.md): section 3 (D0, D1), section 1 (shared part W1 and the
  component size limit), section 2 (facts), section 4 (order), section 7
  (backlog rows).
- The intents doc, all of it:
  [roym-intents](../../changes/roym-intents/change.md). It owns every
  `IN-*` row. Its table "Criteria of other change docs that this change
  builds" names the owner of each shared row. Its `## Deviations` section
  wins over its main text; this plan adds rows there (section 2.3).
- The other change docs this slice builds part of:
  [roym-value-exchange](../../changes/roym-value-exchange/change.md)
  (VX-1, VX-4),
  [roym-intent-matching](../../changes/roym-intent-matching/change.md)
  (IM-1, IM-2),
  [roym-agreements](../../changes/roym-agreements/change.md) (AG-44,
  AG-45, AG-48, and "Agree as listed").
- The docs whose details the rename touches:
  [roym-message-forwarding](../../changes/roym-message-forwarding/change.md)
  (the record forward types) and
  [roym-extensions](../../changes/roym-extensions/change.md) (the
  scheduling `details`).
- The M08A A1 plan
  ([slice-a1-implementation-plan.md](../M08A-open-foundation/slice-a1-implementation-plan.md)),
  sections 4 and 5. D1a uses its method: Rust names first with the wire
  held still, then the wire in its own commit.
- The M08C plan review files (`slice-c*-review.md`). Section 7.6 says how
  this plan avoids the kinds of findings they hold.

### Terms used in this plan

- **Intent:** the signed record that today is the `listing`. It has a
  **kind**: `offer` (an **offering**, what a participant gives) or `want`
  (what a participant needs).
- **Wire name:** a name that another program reads: a method name, a route
  prefix, a JSON field or value, a record type, an id prefix, an error
  code, a signed tag value, a collection name, a backup section, a
  `roymctl` flag. A **Rust name** is a type, function, variable, module or
  test name that only the compiler reads.
- **Stored name:** a wire name that is also written to a node's storage
  (a collection, a row field, a section, a value inside a stored record).
- **Derived value:** a value computed from a name: a record id (the digest
  of the signed bytes), an intent id (`int_` + digest), a slot id (digest
  of the intent id and the window).
- **The guard:** the tests of step A3 that fail when a wire name says
  "listing" (IN-1).
- **Golden terms:** a JSON file with the deal terms that today's code
  builds from fixed offerings. D1a writes it, and D1b must build the same
  terms (IN-8).

## 1. What D1 does, in one paragraph

Today Roym has one published intent, the `listing`, with one
`PaymentTerms` block. D1 makes it the `intent` record. D1a only renames:
every wire and stored name that says "listing" takes the name the owner
chose (`intent`, `intent_id`, `int_`, `intent.*`, `quote.from-offering`),
and a guard test keeps the old word out. D1b changes the record: an intent
has a `kind`, an offering states a `price` and what it `accepts` in return
(currency with methods and a payee, EEPs yes or no, goods or services by
category), and a want states what is needed, a rough area, a time window,
a close time, what its author `gives` and an optional budget. A want stays
on its owner's node: the directory, the publish path and the record
forward refuse it. "Agree as listed" reads the price and the `currency`
entry, and builds exactly the terms it builds today. The Hub's listing
editor edits the price and the in-return terms, and the quote form fills
from them.

### Why D1 is split in two (Q1)

- **D1a is a rename across about 253 files with no behaviour change.** Its
  reviewer asks one question: "is every changed line a name from the
  mapping table, and does every test pass with only these changes?" A
  diff of that size hides any real change, so it must hold none. M08A A1
  showed this: a rename across every Roym file is easiest to review alone.
- **D1b is the record.** Its reviewer asks: "does each refusal fire, does a
  want never leave the node, and does agree as listed build the same
  terms?" Without the rename in the same diff, those changes are easy to
  see.
- **The cut is clean.** D1a needs nothing from D1b. D1b needs the new names
  only. Each part keeps the product working, and each has its own tests.
- Sizes (production code; tests are about the same again): D1a about
  0 new lines and about 1,500 changed lines (renames), plus the guard
  (about 200 lines of test code). D1b about 1,700 new lines: core 750,
  `catalog` 200, `directory` and the query library 60, `transaction` 40,
  `conversation` 20, Hub 600.

## How this is shown to an end user

D1a:

- A person sees nothing new. The Hub looks and works as before.
- An id that the Hub shows after "Saved" now starts with `int_`, not
  `lst_`.
- A development or demo node that holds data from before D1a must start
  again with an empty data folder. Old rows may fail to read (section
  4.1). The product is not released, so nobody loses real data.

D1b, the person who offers something:

- Bob opens "Listings" in the Hub and writes an offering, for example
  "Hindi lessons, ₹100".
- Under "What you accept in return" he ticks "Money", picks UPI and types
  who gets paid. He can also tick "EEPs" and "Goods or services" and pick
  categories, for example "grain".
- He saves. The offering looks as before in the directory.

D1b, the person who answers:

- Alice finds Bob's offering and taps "Ask". Bob opens the quote form from
  her request. The form already shows ₹100 and the person to pay, taken
  from what the offering accepts.
- "Agree as listed" works as before on an offering that accepts money.
  On an offering that does not accept money, the hit shows only "Ask".

A want is not shown to anyone in D1b. M08F adds the want screens.

How a developer can see it work:

- D1a: `cargo nextest run -p syneroym-roym-core old_record_word` and
  `cargo nextest run -p syneroym-roym-web --test method_contract old_record_word`:
  the guard finds no "listing" in any method, route, record type, shape or
  code. `git grep -n 'lst_' -- crates apps` prints only the guard files
  and `wire_words.rs`, which hold the old words to look for them.
- D1b: `cargo nextest run -p syneroym-roym-core intent:: as_listed::`:
  each refusal code, the want rules and the golden terms.
- D1b: `cargo nextest run -p syneroym-substrate --test roym_want_e2e`: a
  node saves a want; publishing it to a directory on a second node is
  refused, and a hand-made `directory.publish` of the signed want is
  refused by that directory.

## 2. Points for the owner

### 2.1 Questions

Each question has options and a recommendation. A decision that a change
doc already records is not asked again (section 5 lists the ones this plan
follows).

**Owner answers (2026-11-30):** (a) for each of Q1 to Q7, the recommended
answer. The plan is written for these answers. The questions stay below as
the record of what was decided and why
([slice-d1-review.md](slice-d1-review.md), "Owner answers").

#### Q1. One PR or two?

- **(a) Two PRs: D1a (names only), then D1b (the record).** Recommended.
  The cut is clean (section 1). D1a is large but mechanical, and its
  review is a check against one mapping table. D1b is about 1,700 lines of
  new production code, and its review can read it without the rename
  noise. The intents doc and task.md both ask for this cut when it is
  clean.
- (b) One PR. Saves one review cycle and one `mise run verify`. The diff
  would be about 253 renamed files plus the record work. A reviewer could
  not see a behaviour change inside the rename, and IN-2 asks for "a PR
  that contains nothing else".

#### Q2. Which names change in the Hub's own code?

The owner chose (intents doc, question 2) that the Hub keeps the word
"listing" for people, and that the Fluent keys stay. The Hub's TypeScript
also has its own names: 51 files hold `listing` 682 times. Most are local
names (`renderListings`, `ListingForm`, `listingId`), file names
(`screens/listings.ts`, `listings/editor.ts`), CSS classes
(`.listing-save-result`) and HTML attributes (`data-listing-id`). The e2e
stories select on the CSS classes and attributes.

- **(a) Change only wire names in the Hub.** Recommended. A method string,
  a JSON field (`listing_id` to `intent_id`), a record type value, a scope
  or subject value, an error code in a `case`, and the `lst_` prefix in
  tests. The TS types that mirror a record keep their Hub names. Files,
  local names, CSS classes, `data-*` attributes and Fluent keys stay.
  The Hub's word for the screen is "listing", so its code may say it too.
  A Hub guard test (step A3) fails on a wire name only.
- (b) Rename everything in the Hub that names the record (types, files,
  functions, CSS classes, attributes) to "intent" or "offering". The code
  then matches the Rust names, but not the screen's word. It about doubles
  the Hub diff and changes every e2e selector.

#### Q3. Does the quote form fill payment methods (IN-12)?

IN-12 says the quote form fills "the payee and the payment methods from its
`currency` entry". The quote form has no payment methods field today
([defaults.ts:69](../../../../crates/roym_web/ui/src/quote_form/defaults.ts#L69)
returns no methods; `rows.ts` and `form.ts` have no methods input). AG-48,
which IN-12 builds, lists "currency, price, payment timing, location,
payee" and no methods. A hand-made quote never carries `payment_methods`
today. Only agree as listed does.

- **(a) Fill the payee only, as today's AG-48 says.** Recommended. The
  form takes the currency and the amount from `price` and the payee from
  the `currency` entry. Methods stay out of the hand-made quote, as today.
  A deviation on IN-12 records it, and a new backlog row records the
  missing methods field (target TBD).
- (b) Add a methods field to the quote form's money row (checkboxes, as in
  the listing editor), fill it from the `currency` entry, and send
  `payment_methods`. About 120 more Hub lines, 2 new messages in each
  language, and changes to two Playwright helpers. It is a new feature of
  the quote form, which is not what D1 is about.

#### Q4. Does a searcher's node drop a want that a directory returns?

IN-6 lists the places that keep a want on its node. A directory refuses to
store one (IN-6, place 1). But a hostile or broken directory can still
return any signed envelope as a hit, and a person can sign a want with a
changed node. Today the searcher's node verifies each hit
([verify.rs:131](../../../../crates/roym_federated_query/src/verify.rs#L131))
and would show a want as an offering with no price.

- **(a) The federated query library refuses a hit whose kind is `want`,
  with the reason `not-an-offering`, in the refused list.** Recommended.
  It is two lines in the place that already verifies each hit, and a hit
  is an offering by contract. A deviation on IN-6 records the added place.
- (b) Leave it. The Hub shows such a hit with no price and with "Ask"
  only. M08F changes the search path anyway.

#### Q5. Does a node refuse to start on data from an older build?

`SCHEMA_VERSION` is read in two places only: `status` and the backup
import check. It does not stop a node from reading its own stored rows.
After D1a, most services keep their collections and read old rows with the
new names (section 4.1). Old rows may fail to parse, and an old index may
find nothing.

- (a) No start check. The PR text and `docs/demo/demo.md` tell a developer
  to delete the data folder of a development or demo node. Recommended.
  The product is not released, and the project writes no migration or
  compatibility code before release. A start check needs a stored version
  in every service, which is a new mechanism for one rename.
- (b) Each service stores its `SCHEMA_VERSION` and refuses to start on a
  different stored value. About 15 lines per service and one test each. It
  says the problem clearly, but it is the start of a migration mechanism.

#### Q6. What is the limit of a translated service list item?

An item of `includes`, `excludes` or `prerequisites` is at most 128
bytes today. D1b keeps that limit for each translated item. Bytes are not
characters: a Devanagari character is 3 bytes, so a Hindi item holds about
42 characters. Titles already count bytes in the same way (`check_text`).

- (a) The same 128-byte limit for every item, original or translated.
  Recommended. The limit is the same for an author who writes the original
  in Hindi, so a larger limit for translations only would not fix the real
  problem. A backlog row records that text limits count bytes, which gives
  non-Latin scripts fewer characters (section 8).
- (b) 384 bytes for a translated item. It helps a translator but not an
  author who writes in Hindi, and it uses more of the 64 KiB record limit.

#### Q7. Does `shop_address` get a length limit in D1b?

The code says every field of a record has a bound, because a directory
stores a stranger's record
([listing.rs:38](../../../../crates/roym_core/src/listing.rs#L38)). The
intents doc gives `shop_address` no limit. `conversation_address` has only
"not empty" today.

- (a) `MAX_SHOP_ADDRESS_LEN = 256` bytes, the same as `MAX_PAYEE_LEN`,
  refused with a message and no code (D2 fills the field from the profile,
  so a person never types it into `intent.set`). `conversation_address`
  gets a backlog row with target D2, because D2 touches both addresses.
  Recommended. A deviation records the limit.
- (b) No limit in D1b; the 64 KiB record limit bounds it. D2 adds a limit
  when it fills the field.

### 2.2 Points found while reading

1. **The rename changes about 253 files, not "about 170".** `git grep
   -il listing` on `main`, outside `docs/`, gives 297 files. Of these, 8
   are platform test fixtures that use `"listing"` as an example record
   type string (`signed_record`, `core`, `sandbox_wasm`,
   `app_host_native`, the `conversation` store test,
   `substrate/tests/record_signing_e2e.rs`); they stay (D-D1-3). 18 use the
   word in its plain English sense ("listing the queues", a test helper
   that lists DIDs, `control-plane.wit:234`); they stay. The 2 Fluent
   files keep their keys and words (intents doc Q2). That leaves 269 files
   in reach. With Q2 (a), about 35 of the Hub's 51 `.ts` files hold a wire
   name (34 to 36, by the grep pattern; step A2 lists them by grep), so
   about 253 files change in D1a. The Hub's `style.css` holds the word on 6
   lines, in `.listing-*` classes; it stays (Q2 (a)). Section 3.4 has the
   table.
2. **The Names table misses some wire names.** These also say "listing"
   and IN-1 covers them: the error codes `as-listed-needs-listing`
   ([error.rs:163](../../../../crates/roym_core/src/transaction/error.rs#L163)),
   `as-listed-own-listing`
   ([enquiry_ops/as_listed.rs:102](../../../../crates/roym_transaction/src/app/enquiry_ops/as_listed.rs#L102)),
   `slot-not-in-listing`
   ([method/scheduling.rs:97](../../../../crates/roym_core/src/method/scheduling.rs#L97),
   also a decline code in
   [decline.rs:25](../../../../crates/roym_core/src/transaction/decline.rs#L25))
   and `listing-id-mismatch`
   ([as_listed.rs:119](../../../../crates/roym_core/src/as_listed.rs#L119));
   the list answer key `listings` of `listing.list`
   ([listing_ops.rs:155](../../../../crates/roym_catalog/src/app/listing_ops.rs#L155));
   the input and output types `ListingKeyInput` and `ListingGetOutput`
   ([method/catalog.rs](../../../../crates/roym_core/src/method/catalog.rs));
   the `roymctl` flags `--listing` (enquiry, member suspend),
   `--listing-id` (quote, directory publish) and the command
   `quote from-listing`
   ([transaction.rs:61](../../../../apps/roymctl/src/commands/roym/transaction.rs#L61),
   [:84](../../../../apps/roymctl/src/commands/roym/transaction.rs#L84),
   [:115](../../../../apps/roymctl/src/commands/roym/transaction.rs#L115),
   [directory.rs:73](../../../../apps/roymctl/src/commands/roym/directory.rs#L73),
   [:173](../../../../apps/roymctl/src/commands/roym/directory.rs#L173));
   the WIT doc comment in
   [signing.wit:51](../../../../crates/wit_interfaces/wit/signing/signing.wit#L51).
   Three more places hold the field `listing_id` where no type names it:
   `roymctl directory find` reads it from a search hit
   ([find.rs:98](../../../../apps/roymctl/src/commands/roym/find.rs#L98)),
   `roymctl` builds a moderation scope by hand
   ([directory.rs:416](../../../../apps/roymctl/src/commands/roym/directory.rs#L416)),
   and a quote's selective-disclosure claim is named by a string literal
   ([deal/sd.rs:104](../../../../crates/roym_core/src/deal/sd.rs#L104)).
   A disclosure is base64, so a JSON sample cannot see that name.
   Section 3.1 gives their new names. A deviation adds them to the Names
   table (section 2.3).
3. **`AsListed::validate` cannot refuse a want (IN-10).** It holds only the
   enquiry's id ([as_listed.rs:62](../../../../crates/roym_core/src/as_listed.rs#L62)),
   and the kind cannot be read back from an id digest. The refusal happens
   in `terms_from_offering`, which both nodes call: the counterparty's
   `enquiry.set` before it signs
   ([enquiry_ops/as_listed.rs:132](../../../../crates/roym_transaction/src/app/enquiry_ops/as_listed.rs#L132)),
   and the owner's answer and `quote.from-offering`. A deviation records
   it.
4. **The receiver of a record forward does not check it in Rust.**
   `conversation` stores a received forward body as it is and links no
   record code ([forward_record.rs:1](../../../../crates/roym_conversation/src/app/forward_record.rs#L1),
   M08C C7 question 12). `RecordForwardBody::parse` runs only in tests. The
   receiver's check is the Hub: it calls the owning service's verify method
   at draw time
   ([record_forward.ts:50](../../../../crates/roym_web/ui/src/chat/record_forward.ts#L50)).
   So IN-6, place 3, is built as: the sender's `RecordForwardBody::new`
   refuses a want (a read of `payload.kind` in the JSON it already parses),
   and the receiver's Hub draws a verified want as not shown, with the code
   `want-not-published`. A deviation records it.
5. **The quote form has no payment methods field** (Q3).
6. **No two-node as-listed test exists.** `roym_as_listed_e2e` was planned
   in M08C and is a backlog row (task.md section 7, target D3a). So IN-8's
   "both nodes" is proven by the service tests that run each node's side
   (`as_listed_accept.rs`, `as_listed_owner.rs`), the parity scenarios 253
   and 254, the golden terms test (D-D1-9), and story 50's second test,
   which runs two real nodes and two Hubs.
7. **`catalog` has no tests in its own crate.** Its tests are in
   `crates/roym_web/tests/method_contract/` (both builds), the parity
   harness, and the substrate tests. D1b adds its service tests there.
8. **The generated `bindings.rs` files are not committed.** Each Roym
   crate's `src/bindings.rs` copies the `signing.wit` comment, but only
   two `bindings.rs` files are in git (none of the Roym ones). Changing the
   WIT comment changes no committed file except the `.wit`.
9. **`validate` has no clock.** The want's close time is measured from the
   envelope's `issued_at_secs` (IN-5), which `validate` does not see. D1b
   adds `validate_times(issued_at_secs)`, called by `verify_envelope` and by
   `intent.set` after it signs (D-D1-10).
10. **`screens/listings.ts` is 783 lines**, and it builds the listing form.
    The `accepts` section goes in a new file `listings/accepts_section.ts`,
    as `as_listed_section.ts` did. (The file-size gate counts `.rs` files
    only, but the same rule keeps the Hub readable.)
11. **`apps/roymctl/src/commands/roym/transaction.rs` is 863 lines.** Its
    production part is under 800 (the gate does not count its test
    module). D1a only renames inside it.
12. **The as-listed fields are not `Option` today.** `SetListingInput` takes
    `acceptance`, `not_limited` and `instant_cap` with serde defaults
    ([listing_ops.rs:113](../../../../crates/roym_catalog/src/app/listing_ops.rs#L113)).
    The intents doc's IN-9 check needs `Option`, so D1b changes them to
    `Option` in `SetIntentInput` (the intents doc already says so).

### 2.3 Deviations written now

This plan differs from the intents doc in nine places. Each is written now
in that doc's `## Deviations` section (the intents doc owns IN-*). The
first five came with the plan; the last four came from plan review round
1:

- The Names table gets the missing rows of section 2.2, point 2.
- IN-10: `AsListed::validate` does not refuse a want (point 3).
- IN-6, place 3: the receiver's check is the Hub (point 4).
- IN-12: the quote form fills no payment methods (Q3 (a)).
- IN-6: the federated query library refuses a want hit (Q4 (a)).
- IN-5: the close-time and window rules apply only to an `active` version,
  so an expired want can be withdrawn (D-D1-10).
- IN-6: two more places. The record forward refuses a body whose label
  differs from the envelope's `record_type`, and the directory's backup
  import refuses a want (D-D1-13, step B3).
- Tasks: `Answers::Want { intent_id, record_id }` moves from D1a to D1b,
  because it changes a type, not a name (IN-2).
- IN-16: `shop_address` has a 256-byte limit (Q7 (a)).

The other docs' `## Deviations` and texts that the intents doc's
"Differences" table says are updated "at D1" are changed by the D1 PRs, not
now (steps A4 and B10), because they describe built code.

## 3. What D1 meets

### 3.1 The mapping table (D1a)

The intents doc's [Names](../../changes/roym-intents/change.md#names)
table, plus the rows of section 2.2, point 2. A test diff outside this
table is a review finding.

| Old | New | Where |
| --- | --- | --- |
| record type `listing` (`RECORD_LISTING`) | `intent` (`RECORD_INTENT`) | [record.rs:20](../../../../crates/roym_core/src/record.rs#L20), [:38](../../../../crates/roym_core/src/record.rs#L38); record forward types; backup import check ([catalog backup.rs:92](../../../../crates/roym_catalog/src/app/backup.rs#L92)) |
| `LISTING_VERSION` | `INTENT_VERSION` (value stays 1) | [listing.rs:29](../../../../crates/roym_core/src/listing.rs#L29) |
| field `listing_id` | `intent_id` | every record, input, output, row and test; `DealTerms.listing_id` (hidden); the enquiry; `SearchHit`; `MergedHit`; `ListingVerdict`; the scheduling `details`; `availability.*`; `deal.as-listed-status`; `directory.publish-to-source`, `.unpublish`, `.publications`; the selective-disclosure claim name ([deal/sd.rs:104](../../../../crates/roym_core/src/deal/sd.rs#L104)); `roymctl` [find.rs:98](../../../../apps/roymctl/src/commands/roym/find.rs#L98), [transaction.rs:254](../../../../apps/roymctl/src/commands/roym/transaction.rs#L254), `:442`, [directory.rs:273](../../../../apps/roymctl/src/commands/roym/directory.rs#L273), `:416` (the moderation scope built by hand) |
| prefix `lst_` | `int_` | [listing.rs:49](../../../../crates/roym_core/src/listing.rs#L49) |
| `derive_listing_id` | `derive_intent_id` | [listing.rs:501](../../../../crates/roym_core/src/listing.rs#L501); the slot id digest key `listing_id` becomes `intent_id` ([:515](../../../../crates/roym_core/src/listing.rs#L515)) |
| methods `listing.ping`, `.set`, `.withdraw`, `.get`, `.list`, `.history`, `.verify`, `.limits`, `.set-limits` | `intent.*` | [roym_catalog/src/api.rs:27](../../../../crates/roym_catalog/src/api.rs#L27) to `:35`; the two sibling calls `listing.get` ([client_sources.rs:284](../../../../crates/roym_directory/src/app/client_sources.rs#L284), [answer.rs:488](../../../../crates/roym_transaction/src/app/as_listed_ops/answer.rs#L488)) |
| answer key `listings` of `listing.list` | `intents` | [listing_ops.rs:155](../../../../crates/roym_catalog/src/app/listing_ops.rs#L155) |
| route row `("listing.", CATALOG, Owner)` | `("intent.", CATALOG, Owner)` | [router.rs:32](../../../../crates/roym_core/src/router.rs#L32) |
| `quote.from-listing` | `quote.from-offering` | `transaction` api, `roymctl`, Hub `messages.ts`, tests |
| collections `listings`, `listing_history` | `intents`, `intent_history` | [catalog app.rs:27](../../../../crates/roym_catalog/src/app.rs#L27) |
| backup section `SECTION_LISTINGS = "listings"` | `SECTION_INTENTS = "intents"` | [backup.rs:24](../../../../crates/roym_core/src/backup.rs#L24) |
| `ModerationScope::Listing { listing_id }` (tag `listing`) | `ModerationScope::Intent { intent_id }` (tag `intent`) | [membership.rs:73](../../../../crates/roym_core/src/membership.rs#L73); Hub `directory/membership.ts:11`, `screens/synorg_members.ts` |
| `ReportSubject::Listing` (`"listing"`) | `ReportSubject::Intent` (`"intent"`) | [moderation.rs:71](../../../../crates/roym_profile/src/app/moderation.rs#L71), `:79`; Hub `screens/safety.ts:94` (the value only; the key `safety-kind-listing` stays) |
| `scheduling/slot@1` details field `listing_id` | `intent_id` (schema id and manifest version stay) | [scheduling.json:12](../../../../crates/roym_core/extensions/scheduling.json#L12); [check.rs:274](../../../../crates/roym_core/src/extension/check.rs#L274); [as_listed.rs:261](../../../../crates/roym_core/src/as_listed.rs#L261); `roymctl` [transaction.rs:442](../../../../apps/roymctl/src/commands/roym/transaction.rs#L442) |
| record forward type `listing` | `intent` | [record_forward.rs:19](../../../../crates/roym_core/src/record_forward.rs#L19); Hub `chat/record_forward.ts:10`, `:12`, `:52`, `:63`, `:190`; Hub `screens/directory.ts:479` |
| error code `listing-not-active` (`NotComplete::ListingNotActive`) | `offering-not-active` (`OfferingNotActive`) | [listing/as_listed.rs:110](../../../../crates/roym_core/src/listing/as_listed.rs#L110) |
| error code `as-listed-needs-listing` | `as-listed-needs-offering` | [error.rs:163](../../../../crates/roym_core/src/transaction/error.rs#L163) |
| error code `as-listed-own-listing` | `as-listed-own-offering` | [enquiry_ops/as_listed.rs:102](../../../../crates/roym_transaction/src/app/enquiry_ops/as_listed.rs#L102) |
| hook and decline code `slot-not-in-listing` | `slot-not-in-offering` | [method/scheduling.rs:97](../../../../crates/roym_core/src/method/scheduling.rs#L97), [decline.rs:25](../../../../crates/roym_core/src/transaction/decline.rs#L25), [answer.rs:539](../../../../crates/roym_transaction/src/app/as_listed_ops/answer.rs#L539) to `:567`; Hub `cards/templates/deal_decline.ts:32` (the `case` value only; the key `decline-code-slot-not-in-listing` stays) |
| error code `listing-id-mismatch` (`NotComplete::Invalid`) | `intent-id-mismatch` | [as_listed.rs:119](../../../../crates/roym_core/src/as_listed.rs#L119), `:121` |
| `roymctl roym transaction enquiry --listing`, `quote --listing-id`, `quote from-listing`; `roymctl roym directory publish <listing_id>`; `member suspend --listing` | `--intent`, `--intent-id`, `quote from-offering`, `publish <intent_id>`, `--intent` | `apps/roymctl/src/commands/roym/{transaction,directory}.rs`; `cli_args.rs:464`; `roym/tests.rs:115`; demo `60-roym-step-quote.sh:30` |
| WIT comment "`listing`, `quote`, ..." | "`intent`, `quote`, ..." | [signing.wit:51](../../../../crates/wit_interfaces/wit/signing/signing.wit#L51) |
| `method_shapes/listing_*.json` (13 files), `quote_from_listing_missing.json` | `intent_*.json`, `quote_from_offering_missing.json` | `crates/roym_web/tests/method_shapes/`; the case names in `shapes_catalog.rs`, `shapes_transaction.rs` |

**Rust names** (D-D1-2): `ListingPayload` to `IntentPayload`,
`ListingStatus` to `IntentStatus`, `ListingError` to `IntentError`,
`ListingVerdict` to `IntentVerdict`, `ListingTranslation` to
`IntentTranslation`, `ListingDealTerms` to `OfferingDealTerms`,
`ListingKeyInput` to `IntentKeyInput`, `ListingGetOutput` to
`IntentGetOutput`, `SetListingInput` to `SetIntentInput`,
`ListingWriteOutput`, `ListingListInput`, `ListingListItem`,
`ListingListOutput`, `ListingRow` to `Intent…`, `ListingRef` to
`IntentRef`, `CurrentListing` to `CurrentOffering`, `FromListingInput` to
`FromOfferingInput`, `terms_from_listing` to `terms_from_offering`,
`answer_from_listing` to `answer_from_offering`, `load_current_listing` to
`load_current_offering`; modules `roym_core::listing` to
`roym_core::intent` (file `src/intent.rs` and folder `src/intent/`),
`roym_catalog::app::listing_ops` to `intent_ops`. `as_listed`,
`AsListed`, `as_listed_ready` and `can_agree_as_listed` keep their names.
Test helpers and test function names: "listing" becomes "offering" when
the code is about an offering, and "intent" when it is about the record of
any kind (for example `full_listing_params` to `full_offering_params`,
`listing_set_new` to `intent_set_new`).

**Not in D1a:** `Answers::Want { intent_id, version: u32 }` becomes
`{ intent_id, record_id: String }` (intents doc Q7) in D1b, step B1
([deal.rs:198](../../../../crates/roym_core/src/deal.rs#L198)). It
changes a type, not a name, so it does not belong in a names-only PR
(IN-2). D1a does not touch it (its field is already `intent_id`). A
deviation records the move.

**Kept on purpose:** `as_listed` and every "as listed" name; the Hub's
words and Fluent keys (intents doc Q2); the Hub's own code names (Q2 of
this plan); the platform test fixtures of section 2.2, point 1; the
history text of the deferred backlog and of change docs.

### 3.2 Criteria

| Criterion | Owner doc | Part | How D1 meets it |
| --- | --- | --- | --- |
| IN-1 | intents | D1a | The mapping table; the guard tests of step A3 (Rust structured, Rust source scan, Hub). |
| IN-2 | intents | D1a | Two commits (Rust names, then wire); the proofs of section 7.2; the `SCHEMA_VERSION` table (section 3.3). |
| IN-3 | intents | D1b | `kind` in the record and in the id digest; the kind table; `field-not-for-kind` with `data.field`. |
| IN-4 | intents | D1b | `Price`, `AcceptEntry`, their rules and codes. |
| IN-5 | intents | D1b | `WantTerms`, `GiveEntry`, budget, area, window, close time and their codes; the time rules for an `active` want only (D-D1-10). |
| IN-6 | intents | D1b | `directory.publish`, `publish-to-source`, the directory backup import, the record forward (with its label check), the receiver's Hub, the federated query library (point 4, Q4, D-D1-13); want not counted against the publication limit. |
| IN-7 | intents | D1b | `ready` with `no-currency-accepted`; `can_agree_as_listed: false` without a `currency` entry. |
| IN-8 | intents | D1b | The new mapping; the golden terms test; the existing as-listed tests and parity 253, 254. |
| IN-9 | intents | D1b | The as-listed fields stay; `field-not-for-kind` on a want, in the input and in a verified payload. |
| IN-10 | intents | D1b | `not-an-offering` from `terms_from_offering` and `quote.from-offering` (point 3). |
| IN-12 | intents | D1b | The quote form fill; the editor's "accepts" section (Q3). |
| IN-13 | intents | D1b | `IntentTranslation` service lists and `service-list-translation`. |
| IN-16 | intents | D1b, part | `shop_address` as an optional signed field, at most 256 bytes (Q7). Filling it and `shop-address-required` are D2. |
| IN-17 | intents | D1a, D1b | The bumps of section 3.3. |
| IN-18 | intents | D1b | The canonical size check before signing, `intent-too-large`. |
| VX-1 | overview | D1b | Through IN-3. |
| VX-4 | overview | D1b, the record | Through IN-5 (no address field; the area rule). The public want is M08F. |
| IM-1 | intent matching | D1b | Through IN-4 and IN-5. |
| IM-2 | intent matching | D1b, the record | Through IN-5. Publishing and matching are M08F. |
| AG-44 | agreements | D1b, part | Through IN-7 and IN-8. Variants are D3a (IN-11); the offering page is D5. |
| AG-45 | agreements | D1b | Through IN-9. |
| AG-48 | agreements | D1b | Through IN-12. |

Not in D1: IN-11 (D3a), IN-14 and IN-15 (D2 to D4), the filling half of
IN-16 (D2).

### 3.3 `SCHEMA_VERSION` (IN-2, IN-17)

**The rule.** A service bumps its version in the same PR when a stored
row changes its shape, or when a stored row is keyed or indexed by a
derived id that changes value. A value that only refers to another record
(a report's subject id, a forwarded envelope) does not need a bump: an old
reference just finds nothing. The PR updates the history comment next to
the constant. No migration code.

**What a bump does.** The code reads `SCHEMA_VERSION` in two places only:
`status`, and the backup import check, which refuses an older bundle (for
example [catalog backup.rs:53](../../../../crates/roym_catalog/src/app/backup.rs#L53)).
A bump does not stop a node from reading its own stored rows. A node with
data from an older build is not supported: a developer deletes its data
folder (Q5, section 4.1).

| Service | Today | D1a | Why (D1a) | D1b | Why (D1b) |
| --- | --- | --- | --- | --- | --- |
| `catalog` | 5 ([app.rs:25](../../../../crates/roym_catalog/src/app.rs#L25)) | 6 | collections, section, record type, ids | 7 | the record shape; the `kind` row field and index |
| `directory` | 6 (`DIRECTORY_SCHEMA_VERSION`, [directory.rs:20](../../../../crates/roym_core/src/directory.rs#L20)) | 7 | stored rows name `intent_id`; stored moderation scopes | 8 | stored envelopes have the new payload shape |
| `transaction` | 9 ([app.rs:64](../../../../crates/roym_transaction/src/app.rs#L64)) | 10 | stored enquiries, quotes (`DealTerms.intent_id`) and `as_listed` rows | 11 | stored offering versions in `as_listed` rows have the new shape |
| `scheduling` | 1 ([app.rs:28](../../../../crates/roym_scheduling/src/app.rs#L28)) | 2 | rows keyed by `intent_id`; every slot id changes value | 3 | every intent id and slot id changes value again (`kind` joins the digest, D-D1-8), and the `availability` index is on `intent_id` ([app.rs:62](../../../../crates/roym_scheduling/src/app.rs#L62)) |
| `profile` | 2 ([app.rs:25](../../../../crates/roym_profile/src/app.rs#L25)) | 3 | stored report subject `intent` | — | a report's subject id only refers to an intent; `shop_address` comes in D2, which bumps it |
| `conversation` | 5 ([app.rs:39](../../../../crates/roym_conversation/src/app.rs#L39)) | 6 | stored record forwards of type `listing` no longer parse | — | a forward body only refers to a record; its shape does not change (D-D1-11) |
| `web` | 1 | — | stores nothing named | — | — |

### 3.4 The rename's reach (counts on `main` at `b953571e`)

Files that hold "listing" (any case), and the number of times. "src" is
production code, "tests" is test code.

| Area | Files | Times | Notes |
| --- | --- | --- | --- |
| `roym_core` src | 37 | 369 | the record, as-listed, transaction, membership, record forward, router, backup, directory types, method types, scheduling extension check, comments |
| `roym_core` tests | 24 | 463 | |
| `roym_core` `extensions/scheduling.json`, `app/roym.toml` | 2 | 6 | the details field; `roym.toml` comments only |
| `roym_catalog` src | 5 | 197 | no tests in the crate (section 2.2, point 7) |
| `roym_transaction` src / tests | 14 / 35 | 145 / 289 | |
| `roym_directory` src / tests | 8 / 2 | 162 / 24 | |
| `roym_federated_query` src / tests | 2 / 4 | 67 / 144 | |
| `roym_scheduling` src / tests | 4 / 3 | 29 / 22 | |
| `roym_profile` src | 1 | 3 | the report subject |
| `roym_conversation` | 0 | 0 | the forward type comes from `roym_core` |
| `roymctl` src / tests | 5 / 1 | 41 / 1 | flags and fields (2 more files use the word in its plain sense) |
| Hub `ui/src` `.ts` | 51 | 682 | Q2 (a): wire names only; about 35 files hold one |
| Hub `ui/src/style.css` | 1 | 6 lines | `.listing-*` classes; stay (Q2 (a)) |
| Hub `.ftl` | 2 | 380 | keys and words stay (intents doc Q2) |
| `roym_web/tests/method_shapes` | 21 | 29 | 14 files renamed |
| `roym_web/tests/method_contract` | 6 | 120 | |
| `roym_web/tests/dual_build_parity` | 22 | 614 | 283 `fn scenario_` in 43 files today |
| `substrate/tests` (Rust) | 11 | 228 | 10 `roym_*` binaries and `common/roym_flow.rs` (2 more files: a platform fixture and plain-sense comments) |
| `substrate/tests/e2e` (stories and specs) | 9 | 286 | `hub-helpers.ts`, `tests/roym-{hub,deal,trust}.spec.ts`, demo 30, 40, 50, 60 |
| WIT `signing.wit` | 1 | 1 | the comment changes |
| platform test fixtures | 8 | 19 | stay (D-D1-3) |
| the word in its plain English sense (platform comments, two `roymctl` helpers, `control-plane.wit`) | 18 | 37 | stay |
| Total outside `docs/` | 297 | | 269 in reach; about 253 change with Q2 (a) |

## 4. Behaviour-change audit

### 4.1 D1a

**Wire changes (between nodes).** Every wire name of the mapping table.
Nodes of different builds cannot talk about intents, which is accepted:
the product is not released (intents doc, "Not in scope"). A node calls
another node's `directory.publish` with an envelope of record type
`intent`; an older directory refuses it as an unknown record type.

**Local method changes.** The method names, the input and output field
names, the `listings` answer key, the error codes of the table, the
`roymctl` flags.

**Derived values.** Record ids, intent ids (`int_`), slot ids, the
scheduling `details` digest inputs. No stored value is migrated.

**Data stored before D1a.** There is no migration and no start check
(Q5). Only `catalog` really starts empty, because its collections get new
names. The other services keep their collections and read the old rows
with the new names, so an old row may fail to parse and an old index may
find nothing:

- `transaction`: enquiry, quote and as-listed rows; `DealTerms.listing_id`
  in signed quotes and their disclosures.
- `scheduling`: the `availability` index on `listing_id`
  ([app.rs:62](../../../../crates/roym_scheduling/src/app.rs#L62)).
- `profile`: reports with the subject `"listing"`.
- `directory`: publication rows and their index on `listing_id`.
- `conversation`: stored forwards of type `listing`, and stored cards
  whose data names `listing_id`.

A developer deletes the data folder of a development or demo node
(`$DEMO_HOME`) before starting it on the D1a build. The PR text and
`docs/demo/demo.md` say so (step A4). The e2e harness wipes `.e2e-data`,
so tests do not see old rows.

**Stays the same.** Every rule, every check, every refusal (with its new
code name), every message text except the ones that name a field, every
Hub screen and word, every Fluent key, every limit, the instant cap, the
driver, the wake, the signed bytes of everything except the names.

### 4.2 D1b

**Wire changes.**

- The intent payload: `kind` (required); `payment` is gone; `price` and
  `accepts` on an offering; `want` on a want; `shop_address` (optional, at
  most 256 bytes, Q7); `IntentTranslation` gains three optional lists. A
  verifier refuses a payload with a field its kind does not allow.
- `Answers::Want` holds `record_id: String` instead of `version: u32`.
  Nothing reads it; a quote that names it is still refused with
  `answers-kind-not-supported`.
- The intent id digest includes `kind`, so every intent id changes value
  again.
- New refusal codes in `error.data.code` (section 6.3).
- `directory.publish` refuses a want (`want-not-published`). Another node
  that calls it with a want gets this refusal.
- A searcher's node refuses a want hit (Q4).

**Local method changes.**

- `intent.set` takes `kind` (default `offer`), `price`, `accepts`, `want`,
  `shop_address`; `payment` is gone; `acceptance`, `not_limited` and
  `instant_cap` become `Option`.
- `intent.list` takes an optional `kind`; without it, it lists offerings
  only. Each item carries `kind`.
- `intent.get` answers `kind`.
- `directory.publish-to-source` refuses a want before it calls out.
- `conversation.forward-record` refuses a want, and a body whose
  `record_type` label differs from the envelope's own `record_type`.
- The `directory` backup import refuses a bundle that holds a want.
- A want's close time and window are checked only while it is `active`,
  so the owner can withdraw an expired want (D-D1-10).
- `quote.from-offering` and the as-listed `enquiry.set` refuse a want with
  `not-an-offering`.
- An empty payee now gives `no-currency-accepted`, not `price-not-fixed`.
- `payment-required` becomes `price-required`.

**Visible behaviour changes (Hub).** The editor's payment block becomes a
price block and an "accepts" section. The quote form takes the payee from
the `currency` entry. The tap screen reads the price and the payee from
the new fields. An offering with no `currency` entry shows "Ask" only.
A forwarded want draws as not shown.

**Stays the same.** The deal flow, the driver, the consent, build and
compare, every as-listed rule and limit, the publication limit for
offerings, the directory's search and filters, the slot path, the Hub's
words for existing screens.

## 5. Decisions this plan makes

Decisions recorded in change docs are followed, not asked again: the names
(intents Q1), the Hub words (Q2), complete terms (Q3), `not_limited` per
offering (Q4), `Answers::Want` with `record_id` (Q7), the want limits (Q8),
and the split if clean (intents Decisions 1).

### D-D1-1. D1a in two commits, as A1

Commit 1 changes Rust names, files and modules only. Each renamed field
that is on the wire gets a temporary `#[serde(rename = "listing_id")]`
(or `"listing"`, `"listings"`) so the JSON stays the same. `roymctl` uses
`clap` derive, where the Rust name is the flag or command name, so a serde
rename does not hold it. Commit 1 pins those names with temporary `clap`
attributes instead: `#[arg(long = "listing-id")]` on `QuoteArgs.intent_id`
([transaction.rs:61](../../../../apps/roymctl/src/commands/roym/transaction.rs#L61)),
`#[arg(long = "listing")]` on the enquiry's and `member suspend`'s
`intent` ([:84](../../../../apps/roymctl/src/commands/roym/transaction.rs#L84),
[directory.rs:173](../../../../apps/roymctl/src/commands/roym/directory.rs#L173)),
`#[command(name = "from-listing")]` on `FromOffering`
([:115](../../../../apps/roymctl/src/commands/roym/transaction.rs#L115)),
and `#[arg(value_name = "LISTING_ID")]` on `Publish { intent_id }`
([directory.rs:73](../../../../apps/roymctl/src/commands/roym/directory.rs#L73)).
Commit 2 removes every temporary rename and pin and changes the wire and
stored names. The
first commit proves that the Rust rename changes no behaviour; the second
is checked against the mapping table.

### D-D1-2. Rust names follow the developer terms

A Rust name says "intent" for the record of any kind and "offering" for
code that is about an offering (as the intents doc's Names table does
with `terms_from_offering` and `OfferingDealTerms`). Comments in Roym Rust
code use the same words. The Hub keeps its own names (Q2).

### D-D1-3. Platform fixtures stay

`signed_record`, `core`, `sandbox_wasm`, `app_host_native`, the
`conversation` store test and `substrate/tests/record_signing_e2e.rs` use
`"listing"` as an example of a record type string. Those crates know no Roym record. Changing them proves nothing and
adds noise. The guard scans only Roym code (D-D1-5).

### D-D1-4. The guard has three parts

- **Rust, structured** (`crates/roym_core/src/record/tests/old_record_word.rs`):
  every `RECORD_TYPES` entry, every `ROUTES` prefix (make `ROUTES`
  `pub(crate)`), every `RECORD_FORWARD_TYPES` value, every backup section
  constant, every fixed `NotComplete` code, and the JSON of full samples (an offering with every
  block, an enquiry with `as_listed`, `DealTerms` with a slot, `SearchHit`,
  a moderation decision with an intent scope, a record forward body) hold
  no key or value with "listing". It reuses `find_old_words` from
  `wire_words.rs`, made to take the word list as an argument. One more
  test, `quote_disclosure_claims_hold_no_old_word`, builds a quote with
  its selective disclosures, decodes each base64 disclosure and checks the
  claim names, because a JSON sample of the quote cannot see them
  ([deal/sd.rs:104](../../../../crates/roym_core/src/deal/sd.rs#L104)).
- **Rust, across services** (`crates/roym_web/tests/method_contract/old_record_word.rs`):
  every method name in the seven method tables; every file name, key and
  string value under `method_shapes/`; and every string literal in the
  production `.rs` files of `crates/roym_*/src` and `apps/roymctl/src`
  (not `tests` folders or files, not `bindings.rs`) and in
  `crates/roym_core/extensions/*.json` that is one
  lowercase token (`[a-z0-9_.:-]+`) holding "listing". The last part
  catches the error codes of every error enum, collection names, field
  names in `json!` and tag values, which have no central list.
- **Hub** (`crates/roym_web/ui/src/old_record_word.test.ts`): no `.ts`
  file under `src/` holds `listing_id`, `lst_`, a quoted `listing.` method
  string, the quoted value `"listing"`, or one of the five renamed error
  code values of the mapping table, quoted: `"slot-not-in-listing"`,
  `"listing-not-active"`, `"as-listed-needs-listing"`,
  `"as-listed-own-listing"` and `"listing-id-mismatch"`. The Hub reads
  codes as quoted `case` values
  ([deal_decline.ts:32](../../../../crates/roym_web/ui/src/cards/templates/deal_decline.ts#L32)).
  The quote before the code keeps the Fluent key
  `"decline-code-slot-not-in-listing"` (which stays, Q2 (a)) out of the
  match. The `.ftl` files are not read. One Hub test in
  `cards/templates/templates.test.ts`,
  `it("gives the slot sentence for slot-not-in-offering")`, checks that
  `declineCodeSentence("slot-not-in-offering")` gives the text of the key
  `decline-code-slot-not-in-listing`, not `undefined`. Without it, a
  missed `case` makes the card fall to the default text and every other
  test stays green. The e2e specs and demo stories
  (`crates/substrate/tests/e2e`) are outside the Hub's `npm test`, so a
  proof covers them (section 7.2, proof 4): a `git grep` of the same
  patterns over that folder prints nothing.

The guard files must hold the old words to look for them, and so does
`wire_words.rs`. Every "prints nothing" proof leaves these files out.

The word "listed" (as in `as_listed`) does not hold "listing", so no
exception is needed for it.

### D-D1-5. Comments are renamed too, in Roym code

A comment that names a wire name ("`listing_id`", "`listing.set`") is
wrong after D1a. Comments in Roym Rust code that say "listing" for the
record say "offering" or "intent" after D1a. The guard does not read
comments; review does.

### D-D1-6. Where D1b's core code goes

`roym_core/src/intent.rs` is 664 lines today (as `listing.rs`). New code
goes in new files under `src/intent/`:

- `intent/kind.rs`: `IntentKind`, the field table check (`field_not_for_kind`).
- `intent/price.rs`: `Price`, `AcceptEntry`, their validation.
- `intent/want.rs`: `WantTerms`, `GiveEntry`, `Budget`, their validation,
  the area and time rules.
- `intent/translation.rs`: `IntentTranslation` and its list rule (moved out
  of `intent.rs`).
- `intent/size.rs`: `signed_payload_bytes`.
- Tests: `intent/tests/kind.rs`, `intent/tests/price.rs`,
  `intent/tests/want.rs`, `intent/tests/translation.rs`,
  `intent/tests/size.rs` (with `intent/tests.rs` as the module entry).

### D-D1-7. The types

```rust
// roym_core/src/intent/kind.rs
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum IntentKind {
    #[default]
    Offer,
    Want,
}

// roym_core/src/intent/price.rs
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Price {
    pub currency: String,           // ISO 4217, known to money::currency_minor_exponent
    pub model: PaymentModel,        // as today
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount_minor: Option<i64>,  // absent only for quote-only
    pub tax_included: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fees_minor: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum AcceptEntry {
    Currency {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        methods: Vec<String>,       // 0..=16 codes, as today
        payee: String,              // 0..=256 bytes, as today
    },
    Eep,
    GoodsOrService { categories: Vec<String> }, // 1..=8 codes
}

// roym_core/src/intent/want.rs
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WantTerms {
    pub description: LocalText,                 // 1..=4096 bytes
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required_attributes: Vec<AttributeValue>, // 0..=16, shape only
    pub area: Area,
    pub window: TimeWindow,
    pub closes_at_secs: u64,
    pub gives: Vec<GiveEntry>,                  // 1..=3, one per kind
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<Budget>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum GiveEntry {
    Currency {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        methods: Vec<String>,
    },
    Eep,
    GoodsOrService { categories: Vec<String> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Budget {
    pub currency: String,
    pub max_minor: i64,             // > 0
}

/// One attribute value as the want states it. The shop change (SH-6)
/// defines the typed value in D3a; until then this holds a code and a
/// text, checked by shape only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttributeValue {
    pub code: String,               // [a-z0-9-], 1..=64
    pub value: String,              // 1..=128 bytes
}
```

None of these types refuses unknown fields, as `PaymentTerms` and the
payload do not today: a verifier reads the fields it knows.

`IntentPayload` gets `kind` (after `intent_id`), `shop_address:
Option<String>` (skipped when absent; not empty when present, as
`conversation_address`; at most `MAX_SHOP_ADDRESS_LEN = 256` bytes, Q7,
refused with a message and no code),
`price: Option<Price>`, `accepts: Vec<AcceptEntry>` (skipped when empty)
and `want: Option<WantTerms>`, and loses `payment`. `kind` has no serde
default: every intent states it. `AttributeValue` is a placeholder that
D3a replaces with the shop change's typed value (SH-6); the shape test
pins it, and D3a's plan changes it. A backlog row records this.

`IntentTranslation` gets `includes`, `excludes` and `prerequisites`, each
`Option<Vec<String>>`, skipped when `None`. `None` means "this
translation leaves the list out"; `Some(v)` must have the original's
number of items. When the original list is absent, it has 0 items, so
`Some(vec![])` passes and a non-empty `Some` is refused with
`service-list-translation`. Each translated item has the same limit as an
original item, 128 bytes (Q6), refused with today's
`ServiceListItemTooLong` (no code).

### D-D1-8. The id digest

`derive_intent_id(issuer, kind, slug)` is
`content_digest("int_", {"issuer", "kind", "slug"})`, with `kind` as its
wire word. `verify_envelope` derives it again from the payload's `kind`,
so a version cannot change the kind (IN-3). `intent.set` takes the kind
from its input.

### D-D1-9. IN-8 is proven by golden terms

D1a step A3 adds `crates/roym_core/src/as_listed/tests/golden.rs` and
`crates/roym_core/src/as_listed/tests/golden_terms.json`. The test builds
terms from four fixed offerings (one-shot with `after-work` timing,
`before-work` timing, a slot offering, an offering with fees, methods and
two translations), and compares them with the file.

**Placeholders from the start.** Before it compares, and before the file
is first written, the test replaces two derived ids in the built terms
with fixed text:

- the offering's intent id, in `DealTerms.intent_id` and in the slot
  commitment's `details.intent_id`, becomes `"<intent-id>"`;
- the slot id, in the slot commitment's `details.slot_id`
  (`scheduling/slot@1`), becomes `"<slot-id>"`.

The replacement is a string replace of the known id value over the JSON
of the terms (the test knows both ids, because it built the offering and
the slot). So the file holds no derived id, and D1b, which puts `kind` in
the id digest (D-D1-8), can match it without a change.

To write the file, print the four values once from the test and paste
them; there is no update flag. In D1b the fixtures are written with
`price` and `accepts`, and the same file must match. The D1b diff must not
change the JSON file.

**What each part proves.** D1a writes the file with D1a code, not with
the code on `main`. So the file does not prove that the rename kept the
terms; the existing as-listed tests staying green proves that (IN-2,
section 7.2). The file proves that D1b's new mapping builds exactly the
terms that D1a built (IN-8).

### D-D1-10. When the want's times are checked

`IntentPayload::validate()` has no clock, as today.
`IntentPayload::validate_times(issued_at_secs)` checks `closes_at_secs`
and `window` for a want whose `status` is `active`. It does nothing for
an offering, a `draft` want or a `withdrawn` want.
`verify_envelope` calls it with the envelope's `issued_at_secs`.
`intent.set` calls it with `now` before it signs, and again with the
signed envelope's `issued_at_secs` after it signs, before it stores
anything, so a one-second step of the clock cannot store a want that a
verifier refuses.

**Why only `active`.** Every want passes its close time, because the
close time is at most 90 days away. `intent.withdraw` signs a new version
with a later `issued_at_secs` through `write_version`
([listing_ops.rs:502](../../../../crates/roym_catalog/src/app/listing_ops.rs#L502),
which calls `write_version` at `:362`). If the rule ran on every version,
the owner could not withdraw an expired want, and a withdrawn version
signed after the close time would fail `verify_envelope`, so
`intent.history` and the backup import would refuse it. A `draft` stays on
the owner's node, and it is checked when the owner makes it `active`. An
expired `active` want is still refused: the owner sets a later close time
or withdraws it.

**No overflow.** A hostile signer may set `issued_at_secs` to `u64::MAX`
(the signer accepts every `u64`). Both "90 days after" sums use
`saturating_add`, so the check cannot panic in a debug build or wrap in a
release build or a WASM component.

### D-D1-11. `conversation` does not bump in D1b

A forward body holds the envelope as a string, and `conversation` never
parses the payload. Its stored shape does not change in D1b. An envelope
forwarded on a development node between D1a and D1b fails `intent.verify`
at draw time and draws as not verified. The product is not released, so
this is accepted.

### D-D1-12. `intent.list` and the `kind` index

The stored row of `intents` gets a `kind` field and the collection an
index on `kind`. `intent.list` sends `{"kind": "offer"}` (or the asked
kind) in the host filter with `status` when given, so the host sieves
both. The Hub's listing screen and the publish picker call `intent.list`
with no `kind` and see offerings only.

### D-D1-13. The record forward check reads one JSON field

`RecordForwardBody::new` already parses the envelope into a `Value` on
the send path ([record_forward.rs:93](../../../../crates/roym_core/src/record_forward.rs#L93)).
Today it never compares the caller's `record_type` label with the
envelope's own `record_type` field, so a want sent with the label
`"quote"` would pass. D1b adds two reads of that `Value`, on the send
path only:

1. The envelope's `record_type` must equal the label. A difference is
   refused with a new `RecordForwardError::TypeMismatch`, which
   `conversation`'s `code_for` maps to the existing
   `record-type-not-supported`.
2. When the envelope's `record_type` is `"intent"`, it reads
   `payload.kind` and refuses `"want"` with a new
   `RecordForwardError::WantNotPublished`, which `code_for` maps to
   `want-not-published`.

It does not verify the envelope; the receiver's Hub does, at draw time.
The kind is in the id digest, so an envelope whose kind was changed fails
that verification. The receive path (`parse`) is not changed: the
receiver's Hub draws a verified want as not shown (step B6).

## 6. Step-by-step changes

**Rule for every step:** the crates that the step names build, and the
tests named in the step pass at its end. In D1a every step builds the
whole workspace. In D1b the record type changes in `roym_core` first, so
the other crates build again one by one: each step says which crates
build at its end. The whole Rust workspace builds and every Rust test
passes from the end of step B5; `npm test` passes from the end of step
B7; Playwright passes from the end of step B9. Run `mise run build:roym`
before any parity run.

### 6.1 D1a — Names only

#### Step A0 — Start after PR #406 merges

- `git switch main && git pull && git switch -c feat/m08d-d1a-intent-names`.
- Check each line number of section 3.1 again; note any moved line in
  the PR text.
- Build the seven components once for `wasm32-wasip2` and record the
  "before" sizes (section 7.4). Compare them with M08C's C7b column.
- Count the proof baselines (section 7.2): `fn scenario_` (283), test
  counts per binary.

#### Step A1 — Rust names only, the wire unchanged

**Commit:** `refactor(roym): name the listing record intent in rust`.

- `git mv crates/roym_core/src/listing.rs crates/roym_core/src/intent.rs`
  and `git mv crates/roym_core/src/listing crates/roym_core/src/intent`;
  `pub mod intent;` in `lib.rs`.
- `git mv crates/roym_catalog/src/app/listing_ops.rs crates/roym_catalog/src/app/intent_ops.rs`.
- The Rust names of section 3.1 across every Roym crate, `roymctl`, the
  parity harness, `method_contract` and the substrate tests.
- Every renamed field that is on the wire keeps its JSON with a temporary
  `#[serde(rename = "…")]`.
- Every renamed `roymctl` field or variant keeps its flag, command or
  value name with a temporary `clap` pin (D-D1-1).
- Comments in Roym Rust code (D-D1-5).
- No JSON literal, no `.json`, `.ts`, `.ftl`, `.toml`, `.wit` file
  changes.
- Build: `mise run build:roym`, so a rename that breaks only the
  `wasm32-wasip2` build (code behind `cfg(target_arch = "wasm32")`) shows
  now, not at step A5.
- Tests: `cargo nextest run -p syneroym-roym-core -p syneroym-roym-catalog
  -p syneroym-roym-transaction -p syneroym-roym-directory
  -p syneroym-roym-scheduling -p syneroym-roym-profile
  -p syneroym-roym-federated-query -p syneroym-roym-web -p roymctl` and
  `-p syneroym-substrate -E 'binary(~roym)'`.

#### Step A2 — The wire and stored names

**Commit:** `refactor(roym)!: rename listing to intent on the wire`.

- Remove every temporary `serde(rename …)` and `clap` pin of step A1.
- Every wire name of the mapping table, in Rust, JSON, the Hub (Q2 (a)),
  `roymctl` (including `find.rs` and the hand-built moderation scope in
  `directory.rs`), `scheduling.json`, `signing.wit`, the method shapes
  (rename the 14 files and the case names), the parity harness,
  `method_contract`, the substrate tests, the e2e specs and the demo
  stories (30, 40, 50, 60, and `60-roym-step-quote.sh`).
- `roymctl` tests: `cli_args.rs:464` (asserts `--listing`) and
  `roym/tests.rs:115` (passes `--listing`).
- `SCHEMA_VERSION` bumps of section 3.3 (D1a column), with their comments.
- Messages that name a field change with it (for example "listing_id is
  empty" to "intent_id is empty").
- Hub: wire names only (Q2 (a)). The `decline-code-slot-not-in-listing`
  and `safety-kind-listing` keys stay; only the `case` values change.
- Tests: as step A1, plus `npm test` in `crates/roym_web/ui`, plus
  `mise run build:roym` and the parity binary, plus `mise run test:e2e`
  (the 9 e2e and demo files change here, so Playwright runs now, not
  only at step A5).

#### Step A3 — The guard and the golden terms

**Commit:** `test(roym): keep the old record word off the wire`.

- The three guard files of D-D1-4, the disclosure test, and the Hub test
  "gives the slot sentence for slot-not-in-offering" (D-D1-4).
- `find_old_words` in `wire_words.rs` takes the word list.
- `golden.rs` and `golden_terms.json` (D-D1-9).
- Make `router::ROUTES` `pub(crate)`.

#### Step A4 — Docs

**Commit:** `docs(roym): name the intent record in the docs`.

- Living docs: the wire names in `docs/developer-guide.md` (10 lines:
  `:1692`, `:1875`, `:1884`, `:1905`, `:1908`, `:1911` (the
  `slot-not-in-listing` row), `:2597`, `:2707`, `:2711`, and the
  `quote.from-listing` mention), `docs/system-architecture.md` (7
  lines: `:921`, `:929`, `:933`, `:1141`, `:1334`, `:1364`, `:1405` where
  they name the record type or a field),
  `docs/roym-integrated-experience-spec.md` (`:483`, `:769`, `:882`),
  `docs/system-requirements-spec.md` (`:726`, the type `ListingPayload`,
  and `:1440`), `docs/TERMINOLOGY.md:112` (the record forward entry).
  Words people read stay "listing".
- `docs/demo/demo.md`: the commands a person copies, `:1346`
  (`--listing-id <LISTING-ID>` becomes `--intent-id <INTENT-ID>`) and
  `:1380` (`directory publish <LISTING-ID>` becomes `<INTENT-ID>`); and one
  line that tells a developer to delete the demo data folder before the
  first start on this build (Q5).
- `docs/planning/traceability-matrix.md`: no change. Its three lines with
  the word (`[APP-ROY]`, `[APP-AGREE]`, `[P2P-DSC]`) use it for people,
  not as a wire name. The intents doc's close-out lists it for D5. ADRs
  stay as they are (`0030-signed-message-origins.md` names `listing`
  twice).
- `docs/planning/deferred-backlog.md`: file links that moved
  (`listing.rs`, `listing_ops.rs`, `listing/as_listed.rs`; 17 lines name a
  moved path or an old wire name in an open row). History text stays.
- The agreements doc `## Deviations`: `listing_id` is `intent_id`,
  `quote.from-listing` is `quote.from-offering`, `as_listed` keeps its
  name, and nothing moves between records (intents doc, "Differences",
  row 3). Row 4 (`Answers::Want` holds `record_id`) is written in D1b,
  step B10.
- The forwarding doc `## Deviations`: the record forward types are
  `intent`, `profile`, `quote`.
- The extensions doc `## Deviations`: the scheduling `details` hold
  `intent_id`, and every slot id changed value.
- The intents doc: tick D1a in Tasks; fill IN-1 and IN-2's Test cells.
- task.md section 1: the D1a size table. status.md: the D1 row.
- The PR text: one line that tells a developer to delete the data folder
  of a development or demo node (Q5, section 4.1).

#### Step A5 — Checks

- `mise run build:roym`; the sizes (section 7.4, D1a column).
- `cargo xtask check-duplication`: a rename can lower or raise the percent;
  record the new value if it drops (ratchet rule).
- `mise run verify` (background job, no `--skip`).

### 6.2 D1b — The intent record

#### Step B0 — Start after D1a merges

- `git switch main && git pull && git switch -c feat/m08d-d1b-intent-record`.
- Check the line numbers of this section again on the D1a tree.
- Record the "before" sizes (section 7.4).

#### Step B1 — Core record, validation and agree as listed (`roym_core`, one build unit)

**Commit:** `feat(roym-core): give the intent a kind and in-return terms`.

**Why one commit.** Removing `payment` and `PaymentTerms` breaks every
reader of them in `roym_core` at once: `ready` and `fixed_payment`
([listing/as_listed.rs:124](../../../../crates/roym_core/src/listing/as_listed.rs#L124)
to `:155`), and `terms_from_listing` and `counterparty_commitment`
([as_listed.rs:21](../../../../crates/roym_core/src/as_listed.rs#L21),
`:105`, `:212`). So the new types, the as-listed switch and the port of
the core's own fixtures are one commit. At its end `roym_core` builds and
`cargo nextest run -p syneroym-roym-core` passes. The crates that read
the record (`roym_catalog`, `roym_directory`, `roym_federated_query`,
`roym_transaction`, and the test crates) do not build until steps B2 to
B5 port them.

- The files and types of D-D1-6 and D-D1-7.
- `Answers::Want { intent_id, record_id: String }`
  ([deal.rs:198](../../../../crates/roym_core/src/deal.rs#L198)). Its
  readers in `roym_core` change here (`transaction.rs:322`,
  `deal/tests.rs:370` and `:405`); its readers in `roym_transaction`
  (`app/backup.rs:421`, `app/sync/cards.rs:129`) match `Want { .. }` and
  need no change. It is still refused with `answers-kind-not-supported`.
- `IntentPayload::validate()` stays a short list of calls, in this order,
  each its own method so no function nears 100 lines (the payment block
  alone is about 25 of today's 93 lines,
  [listing.rs:351](../../../../crates/roym_core/src/listing.rs#L351) to
  `:443`):
  1. `validate_common` (the common fields as today, plus the
     `shop_address` limit of Q7), in `intent.rs`;
  2. `validate_kind` (`want-required`, then the kind table with
     `field-not-for-kind` and the field name), in `intent/kind.rs`;
  3. for an offering, `validate_price` and `validate_accepts`, in
     `intent/price.rs`;
  4. for a want, `validate_want` (`want-categories` first, then the want
     rules), in `intent/want.rs`;
  5. `validate_translations` (with `service-list-translation`), in
     `intent/translation.rs`;
  6. `validate_as_listed` (unchanged rules, offerings only), in
     `intent/as_listed.rs`.

  A refusal names the first rule it breaks.
- The kind table, as one function over the payload:

  ```text
  fn field_not_for_kind(p) -> Option<&'static str>:
    match p.kind:
      Offer: if p.want.is_some() -> "want"
      Want:
        for (name, present) in [
          ("shop_address", p.shop_address.is_some()),
          ("price", p.price.is_some()), ("accepts", !p.accepts.is_empty()),
          ("extension", p.extension.is_some()), ("booking", p.booking.is_some()),
          ("product", …), ("service", …), ("location", …),
          ("relationship", …), ("service_record", …),
          ("acceptance", p.acceptance != Acceptance::default()),
          ("not_limited", p.not_limited),
          ("instant_cap", p.instant_cap != DEFAULT_INSTANT_CAP),
          ("deal_terms", p.deal_terms.is_some()),
        ]: if present -> return name
    None
  ```

  `want-required` comes before this table for a want with no `want` block.
- Price rules: the currency known; the model and amount rules of today;
  `price-required` when a `currency` entry or an extension has no price.
- `accepts` rules: `accepts-too-many` (more than 3), then
  `accepts-duplicate-kind`; `goods-or-service` categories 1 to 8 and the
  token shape (`accepts-categories`); the payee and method limits of
  today, with today's errors (no code).
- Want rules: `want-description` (empty or over 4,096 bytes, through
  `LocalText::validate`); `want-gives` (0, more than 3, or two of one
  kind); `accepts-categories` inside `gives`; `want-area`: a `Bbox`, a
  `Circle` with `radius_m < 1_000`, or `lat_e6` / `lon_e6` not a multiple
  of 10,000; a `Named` area passes `Area::validate` as today;
  `want-budget`: unknown currency or `max_minor <= 0`;
  `required_attributes` at most 16, codes by token shape.
- **Checks with no code.** The intents doc gives a code only to the rules
  of its table. The other checks keep today's convention: "only the
  refusals about the extension and the as-listed fields have one; the
  others are a message only"
  ([listing.rs:316](../../../../crates/roym_core/src/listing.rs#L316)).
  A well-behaved client never sends these, so a message is enough:
  - `required_attributes`: more than 16 (`TooManyAttributes`), a code
    that is not 1 to 64 characters of `[a-z0-9-]` (`AttributeCodeShape`),
    a value that is empty or over 128 bytes (`AttributeValueLength`);
  - an `Area::validate` error inside a want (latitude or longitude out of
    range, an empty or too long `Named` label): today's
    `IntentError::Area`, as for an offering's service area;
  - a `currency` give: more than 16 methods or a method of the wrong
    shape: today's `TooManyPaymentMethods` and `PaymentMethodShape`;
  - a translation error inside `want.description`: today's
    `IntentError::Translation`;
  - `shop_address` over 256 bytes (`ShopAddressTooLong`, Q7).

  The category shape inside a `goods-or-service` give has a code:
  `accepts-categories`, as in `accepts`.
- `validate_times(issued_at_secs)` (D-D1-10), for an `active` want only:
  `want-close-time` when `closes_at_secs < issued_at_secs` or more than
  90 days after it; `want-window` when
  `window.latest_secs < window.earliest_secs` or
  `window.latest_secs > closes_at_secs + 90 days`. Both sums use
  `saturating_add`.
- `IntentError::code()` gives a code for each new rule (section 6.3).
  `PaymentRequired` becomes `PriceRequired` (`price-required`).
  `IntentError` gets a `field()` method that answers the field name for
  `FieldNotForKind`, so the service puts it in `error.data.field`.
- `signed_payload_bytes(&IntentPayload) -> usize`: the length of
  `serde_json::to_vec(&canonicalize_json_value(&to_value(p)))`, the same
  measure as the signer ([envelope.rs:72](../../../../crates/signed_record/src/envelope.rs#L72)).
- `derive_intent_id(issuer, kind, slug)` (D-D1-8); `verify_envelope` calls
  `validate_times` and derives the id with the kind.
- Unit tests: section 7.1.

Agree as listed, in the same commit:

- `NotComplete` gets `NoCurrencyAccepted` (`no-currency-accepted`) and
  `NotAnOffering` (`not-an-offering`).
- `ready(offering) -> Result<(&Price, &str /*payee*/, &[String] /*methods*/, &OfferingDealTerms), NotComplete>`
  ([listing/as_listed.rs:124](../../../../crates/roym_core/src/listing/as_listed.rs#L124),
  now `intent/as_listed.rs`). Order: `NotAnOffering` (kind `want`);
  `OfferingNotActive`; `PriceNotFixed` (no price, model not fixed, no
  amount); `TaxNotIncluded`; `NoCurrencyAccepted` (no `currency` entry, or
  an empty payee); `AtReceiver`; `NoDealTerms`; `ExtensionUnknown`.
- `terms_from_offering` takes the mapping of the intents doc
  ("The mapping"): `currency`, the amounts and `fees_minor` from `price`;
  `payee` and `payment_methods` from the `currency` entry. Nothing else
  changes. `counterparty_commitment` takes the payee and methods as
  arguments instead of `&PaymentTerms`.
- The golden test passes with the new fixtures (D-D1-9).

The core's own fixtures, in the same commit. They build `PaymentTerms {`,
`ListingPayload {` or a JSON `"payment"` block today, and move to `price`
and `accepts`: `as_listed/tests.rs`, `listing/as_listed/tests.rs` (now
`intent/as_listed/tests.rs`), `listing/tests.rs` (now `intent/tests.rs`)
and `record/tests/wire_words.rs`.

#### Step B2 — `catalog`

**Commit:** `feat(roym-catalog): save offerings and wants`.

At its end `cargo build -p syneroym-roym-catalog` passes. `catalog` has
no tests in its own crate (section 2.2, point 7); its tests run from step
B5.

- `SetIntentInput`: `kind: IntentKind` (default `offer`), `price`,
  `accepts` (default empty), `want`, `shop_address`, and `acceptance`,
  `not_limited`, `instant_cap` as `Option`; `payment` removed. On a want,
  any `Some` of the three is refused with `field-not-for-kind` and the
  field before `build_payload` fills defaults. `deal_terms` on a want is
  caught by the table.
- `build_payload` copies `shop_address` from the input only (the profile
  half is D2).
- `write_version`: after `validate()`, `validate_times(now)`; then
  `signed_payload_bytes` and `intent-too-large` with
  `data: {code, bytes, max}`; after signing, `validate_times` with the
  envelope's `issued_at_secs` (D-D1-10). Every refusal puts `code` (and
  `field` when there is one) in `error.data`. These checks go in one
  helper in a new file `intent_ops/checks.rs`, which returns the
  `Response` of the first refusal, so `write_version` (about 50 lines
  today) gains only two calls. `validate_times` does nothing for a
  `withdrawn` version, so `intent.withdraw`, which signs through
  `write_version`, works on an expired want.
- `SetIntentInput`, the list types and the `kind` handling of
  `intent.list` go in a new file `intent_ops/input.rs` from the start,
  not later. `intent_ops.rs` is 610 lines today (as `listing_ops.rs`).
- The publication limit: `count_publication` is false for a want
  ([listing_ops.rs:391](../../../../crates/roym_catalog/src/app/listing_ops.rs#L391)).
- The stored row gets `kind`; `ensure_intents` adds the `kind` index;
  `intent.list` takes `kind` (D-D1-12); `IntentListItem` and
  `IntentGetOutput` get `kind`.
- The backup import check refuses a row whose `kind` differs from its
  verified payload.
- `SCHEMA_VERSION` 6 to 7.
- The module comment of `app.rs` no longer names availability (backlog
  row "A stale `catalog` module comment still names availability").

#### Step B3 — `directory` and the federated query library

**Commit:** `feat(roym-directory): keep wants off the directory`.

At its end both crates build, and
`cargo nextest run -p syneroym-roym-directory -p syneroym-roym-federated-query`
passes.

- One helper, `refuse_want(payload) -> Result<(), Response>`, answers
  `want-not-published` in `error.data.code` for `kind: want`. Two places
  call it:
  - `validate_publishable`, before any write
    ([publication_ops.rs:252](../../../../crates/roym_directory/src/app/publication_ops.rs#L252));
  - the backup import, right after it verifies each publication
    ([backup.rs:108](../../../../crates/roym_directory/src/app/backup.rs#L108)),
    so a hand-made bundle cannot put a want into the store. Today the
    import only verifies.
  `rebuild_search_index`
  ([search_ops.rs:543](../../../../crates/roym_directory/src/app/search_ops.rs#L543))
  indexes what the store holds. Every path that writes the store now
  refuses a want, so it needs no change.
- `publish_to_source` reads `kind` from `intent.get` and refuses a want
  before `host.call`
  ([client_sources.rs:274](../../../../crates/roym_directory/src/app/client_sources.rs#L274)).
- `DIRECTORY_SCHEMA_VERSION` 7 to 8.
- The federated query library: a verified hit of kind `want` goes to the
  refused list with the reason `not-an-offering` (Q4)
  ([verify.rs:131](../../../../crates/roym_federated_query/src/verify.rs#L131)).
- The fixtures of both crates move to `price` and `accepts`:
  `roym_directory/src/app/search_ops/tests.rs` and
  `roym_federated_query/src/tests/helpers.rs`.

#### Step B4 — `transaction`

**Commit:** `feat(roym-transaction): refuse a want as listed`.

At its end `cargo nextest run -p syneroym-roym-transaction` passes.

- The code builds with the new types.
  `not-an-offering` reaches the person through the existing paths:
  `enquiry.set`'s `as_listed_refusal` and the owner's answer, which
  already map every `NotComplete` code.
- `quote.from-offering` refuses a want with `not-an-offering`.
- The test fixture `as_listed_fixture.rs` builds `price` and `accepts`.
- `SCHEMA_VERSION` 10 to 11.

#### Step B5 — Port the cross-crate fixtures, and the scheduling bump

**Commit:** `test(roym): build offerings with a price in every fixture`.

`intent.set` refuses unknown fields (`SetIntentInput` has
`deny_unknown_fields`,
[listing_ops.rs:84](../../../../crates/roym_catalog/src/app/listing_ops.rs#L84)),
so every test that sends `payment` fails with `-32602` until it is
ported. This step ports them, and only them. At its end the whole Rust
workspace builds, and `cargo nextest run --workspace` passes (after
`mise run build:roym`). Sites on `main` (check them again on the D1a tree
with `git grep -l '"payment"' -- '*.rs'`; the hits in `roymctl`'s
`tests/backup.rs` and `tests/cli_args.rs` are payment commands, not this
block):

- Parity, 5 files: `dual_build_parity/as_listed.rs`, `catalog.rs`,
  `directory_extension.rs`, `fixtures.rs`, `transaction_validation.rs`.
- `method_contract/shapes.rs`.
- Method shapes: `intent_verify_good.json` (holds `payment`); the get,
  list and verify shapes gain `kind` (`intent_get_found.json`,
  `intent_list_with_rows.json`, `intent_verify_good.json`); and every
  `directory` shape that embeds an offering payload.
- Substrate, 10 files: `roym_app_e2e.rs`, `roym_booking_e2e.rs`,
  `roym_conversation_e2e.rs`, `roym_directory_e2e.rs`,
  `roym_driver_e2e.rs`, `roym_reservation_e2e.rs`, `roym_restore_e2e.rs`,
  `roym_step_e2e.rs`, `roym_transaction_e2e.rs`, `roym_trust_e2e.rs` (and
  `common/roym_flow.rs` if it builds an offering).

The `scheduling` `SCHEMA_VERSION` goes 2 to 3 in this commit (section
3.3). It has no code change of its own: every intent id and slot id
changed value in step B1.

#### Step B6 — Record forward

**Commit:** `feat(roym): keep a want out of a record forward`.

- `RecordForwardBody::new` (D-D1-13): the label check
  (`RecordForwardError::TypeMismatch`) and the want check
  (`RecordForwardError::WantNotPublished`); `code_for` in `conversation`
  maps them to `record-type-not-supported` and `want-not-published`.
- Hub `chat/record_forward.ts`: after `intent.verify` answers a verified
  payload with `kind: "want"`, draw the not-shown block with the reason
  `want-not-published` (a new message, section 7.5).

#### Step B7 — The Hub

**Commit:** `feat(roym-web): edit what an offering accepts`.

- `listings/accepts_section.ts` (new): three toggles, "Money" (methods
  checkboxes and the payee input, moved from the payment block), "EEPs"
  and "Goods or services" (a `categoryPicker`, as the editor's categories
  use). It returns `AcceptEntry[]` and its own input errors.
- `screens/listings.ts`: the payment block becomes a price block
  (currency, model, amount, tax, fees). The accepts section goes after it.
  The price block uses the classes `block-price`, `price-currency-input`,
  `price-model`, `price-amount-input`, `price-tax-included` and
  `price-fees-input`; the new section uses `accepts-*`. The e2e helper and
  specs change with them (step B9).
- `listings/editor.ts`: `buildSetListingParams` sends `price` and
  `accepts` instead of `payment`; an `accepts` entry of kind `currency`
  needs a price (the same rule as the node, so the person sees it before
  saving).
- `quote_form/defaults.ts`: `fillQuoteForm` reads `price.currency`,
  `price.amount_minor` and the payee of the `currency` entry, in the order
  of AG-48 (Q3 (a)).
- `screens/as_listed_tap.ts`: the check at
  [as_listed_tap.ts:114](../../../../crates/roym_web/ui/src/screens/as_listed_tap.ts#L114)
  reads `price` instead of `payment` (no price, model not fixed, or no
  amount shows `as-listed-tap-not-complete`, as today). **New code:** the
  tap screen today does not check the payee at all. It now also shows
  `as-listed-tap-not-complete` when the offering has no `currency` entry
  or the entry's payee is empty, so the person never reaches a node
  refusal of `no-currency-accepted`. If the node still answers
  `no-currency-accepted` (an offering changed between the read and the
  tap), the tap screen shows the same message for that code.
- The Hub's existing listing-payment fixtures move to `price` and
  `accepts`: `listings.ts`, `listings/editor.ts`, `quote_form/defaults.ts`,
  `as_listed_tap.ts` and their tests `listings.test.ts`,
  `listings/editor.test.ts`, `quote_form/quote_defaults.test.ts`,
  `quote_form/quote_form.test.ts`, `as_listed_tap.test.ts`. (Other Hub
  files that say `payment` are about deal terms and payment cards, not
  the offering's block, and do not change.) At the end of this step
  `npm test` passes.
- Messages in `en.ftl` and `hi.ftl` (section 7.5).
- Hub unit tests (section 7.1).

#### Step B8 — Service, parity and two-node tests

**Commit:** `test(roym): cover offerings, wants and their refusals`.

- `crates/roym_web/tests/method_contract/contract_intents.rs` (new): each
  `intent.set` refusal code from the node, in both builds; a want saved,
  read with `intent.get`, not listed by default, listed with `kind: want`;
  a want not counted against the publication limit.
- Method shapes, new: `intent_set_want.json`, `intent_list_wants.json`,
  `intent_get_want.json`. (The changed shapes of existing cases are
  ported in step B5.)
- Parity scenarios 293 to 297 (section 7.1).
- `crates/substrate/tests/roym_want_e2e.rs` (new, two nodes on the shared
  harness).

#### Step B9 — Stories and specs

**Commit:** `test(e2e): fill the quote form from what an offering accepts`.

- `hub-helpers.ts` `publishListing`: the price block and the accepts
  section (`asListed` ticks "Money" and types the payee).
- Story 50, first test: Bob's offering accepts money (UPI, payee "Bob")
  and goods ("grain"). A new step before `sendQuote`: "Bob's screen: the
  quote form shows 100 INR and the payee from his offering". It checks the
  amount input and the payee input, then `sendQuote` goes on as today.
- The old payment block selectors (`.block-payment .block-enabled`,
  `.payment-amount-input`, `.payment-payee-input`) become the price block
  and accepts section selectors, at: `hub-helpers.ts:159` to `:166`;
  `tests/roym-hub.spec.ts` (6 places: `:392`, `:520`, `:751`, `:805`,
  `:818`, `:1471`); `tests/roym-trust.spec.ts:84`.
- `tests/roym-deal.spec.ts:394` sends a JSON `payment` param to
  `intent.set`; it becomes `price` and `accepts`. It has no payment block
  selector.
- At the end of this step `mise run test:e2e` passes.

#### Step B10 — Docs

**Commit:** `docs(roym): describe offerings and wants`.

- The intents doc: Test cells of IN-3 to IN-10, IN-12, IN-13, IN-17,
  IN-18; Tasks; any new deviation found while building.
- The intent matching doc: IM-1 (the payee in an offering's currency
  entry), IM-2 and IM-3 (1 to 8 categories), IM-3 and IM-21 (no validity
  field), as the intents doc's "Differences" rows say; IM-1 and IM-2 Test
  cells say "Through IN-4, IN-5".
- The overview: VX-1 and VX-4 Test cells "Through IN-3", "Through IN-5
  (the record)"; "Resources and intents" (the price stays its own block).
- The agreements doc: AG-44, AG-45, AG-48 Test cells add the D1b tests;
  its `## Deviations` gets `Answers::Want` holds `record_id` (intents doc,
  "Differences", row 4).
- Living docs: `docs/system-requirements-spec.md:726` and `:729` (the
  record's blocks; the payment block is a price and in-return terms); `docs/TERMINOLOGY.md` (intent,
  offering, want, in-return terms, price); `docs/developer-guide.md` (the
  `intent.set` fields, the new codes, `want-not-published`).
- Deferred backlog (section 8).
- task.md section 1 (the D1b size table); status.md.

#### Step B11 — Checks

- `mise run build:roym`; the sizes (section 7.4, D1b column); the Hub
  script and Hindi catalog sizes (`gzip -9`, M08B rule).
- `mise run demo` for story 50.
- `mise run verify` (background job, no `--skip`).

### 6.3 Each refusal code and its tests

Unit tests are in `crates/roym_core/src/intent/tests/`, service tests in
`crates/roym_web/tests/method_contract/contract_intents.rs` (both
builds), unless the row says otherwise.

| Code | Unit test | Service or other test |
| --- | --- | --- |
| `field-not-for-kind` | `kind.rs`: `each_field_a_want_cannot_hold_is_refused_by_name`, `a_want_block_on_an_offering_is_refused` | `intent_set_answers_each_refusal_code` (row per field: `price`, `deal_terms`); `a_want_with_as_listed_input_is_refused_before_defaults` |
| `accepts-too-many` | `price.rs`: `four_accept_entries_are_too_many` | `intent_set_answers_each_refusal_code` |
| `accepts-duplicate-kind` | `price.rs`: `two_entries_of_one_kind_are_refused` | same |
| `price-required` | `price.rs`: `a_currency_entry_needs_a_price`, `an_extension_needs_a_price` (today `payment-required` has only core unit tests, [listing/tests.rs:257](../../../../crates/roym_core/src/listing/tests.rs#L257), `:262`) | same, and parity 295 (the refusal table); parity 258 has no row for it |
| `accepts-categories` | `price.rs`: `goods_entry_needs_one_to_eight_categories`; `want.rs`: `a_goods_give_needs_one_to_eight_categories` | same |
| `want-required` | `want.rs`: `a_want_without_its_block_is_refused` | same |
| `want-description` | `want.rs`: `an_empty_or_long_description_is_refused` | same |
| `want-categories` | `want.rs`: `a_want_needs_one_to_eight_categories` | same |
| `want-gives` | `want.rs`: `gives_needs_one_to_three_entries_of_distinct_kinds` | same |
| `want-area` | `want.rs`: `a_box_is_refused`, `a_small_circle_is_refused`, `an_unrounded_centre_is_refused`, `a_named_area_and_a_rounded_circle_pass` | same |
| `want-close-time` | `want.rs`: `close_time_before_issue_or_after_ninety_days_is_refused`, `a_withdrawn_want_verifies_after_its_close_time`, `a_draft_want_has_no_time_check`, `a_huge_issue_time_does_not_overflow` (`issued_at_secs = u64::MAX`: refused or passed by the rule, no panic) | `intent_set_answers_each_refusal_code` (a close time in the past); `an_expired_want_can_be_withdrawn` (both builds: save an `active` want, move the clock past its close time, `intent.withdraw` succeeds and `intent.history` verifies every version); `a_want_closing_after_ninety_days_is_refused_on_save` (90 days + 1 s) |
| `want-window` | `want.rs`: `a_window_backwards_or_too_late_is_refused` | same |
| `want-budget` | `want.rs`: `a_budget_needs_a_known_currency_and_a_positive_amount` | same |
| `service-list-translation` | `translation.rs`: `a_translated_list_must_have_the_same_number_of_items`, `a_left_out_list_passes`, `an_empty_list_passes_when_the_original_is_absent`, `a_list_is_refused_when_the_original_is_absent` | same |
| `intent-too-large` | `size.rs`: `the_measure_is_the_signers_measure` | `full_service_lists_in_five_languages_are_too_large` (checks `code`, `bytes`, `max`) |
| `want-not-published` | `record_forward/tests.rs`: `a_want_cannot_be_forwarded`, `an_offering_can_be_forwarded`, `a_want_under_another_label_is_refused` (a signed want sent with the label `quote` or `profile`: `TypeMismatch`) | `contract_intents.rs`: `directory_publish_refuses_a_want`, `publish_to_source_refuses_a_want_without_calling_out`, `directory_import_refuses_a_bundle_with_a_want` (a hand-made bundle; nothing is stored or indexed); parity 297 (`forward_record.rs`): `conversation.forward-record` refuses a want in both builds; `roym_want_e2e.rs`; Hub `record_forward.test.ts`: `a_verified_want_is_not_shown` |
| `not-an-offering` | `as_listed/tests.rs`: `a_want_is_not_an_offering`; `roym_federated_query` `tests/verify.rs`: `a_want_hit_is_refused` | `as_listed_enquiry.rs`: `an_as_listed_enquiry_for_a_want_is_refused`; `as_listed_owner.rs`: `quote_from_offering_refuses_a_want` |
| `no-currency-accepted` | `as_listed/tests.rs`: `each_refusal_has_its_code` (two new rows), `an_offering_with_empty_payee_refuses_no_currency_accepted` (replaces `a_listing_with_empty_payee_refuses_price_not_fixed`) | `roym_federated_query` `tests/verify.rs`: `an_offering_without_money_cannot_be_agreed_as_listed` |
| `offering-not-active` | `each_refusal_has_its_code` (renamed in D1a) | — |

`shop-address-required` (D2) and the three variant codes (D3a) are not in
D1.

**Checks with no code** (step B1). Each has a unit row that checks the
error variant and that `code()` is `None`:

| Check | Error | Unit test |
| --- | --- | --- |
| more than 16 `required_attributes` | `TooManyAttributes` | `want.rs`: `seventeen_attributes_are_too_many` |
| an attribute code of the wrong shape | `AttributeCodeShape` | `want.rs`: `an_attribute_code_needs_the_token_shape` |
| an attribute value empty or over 128 bytes | `AttributeValueLength` | `want.rs`: `an_attribute_value_needs_one_to_128_bytes` |
| an invalid area inside a want (latitude out of range, empty or long label) | `Area(AreaError)` | `want.rs`: `a_want_area_runs_the_area_checks` |
| a `currency` give with more than 16 methods, or a method of the wrong shape | `TooManyPaymentMethods`, `PaymentMethodShape` | `want.rs`: `a_currency_give_checks_its_methods` |
| a translation error in `want.description` | `Translation(…)` | `want.rs`: `a_description_translation_error_has_no_code` |
| `shop_address` over 256 bytes (Q7) | `ShopAddressTooLong` | `intent/tests.rs`: `a_long_shop_address_is_refused` |
| a translated service list item over 128 bytes (Q6) | `ServiceListItemTooLong` | `translation.rs`: `a_translated_item_has_the_same_byte_limit` |

## 7. Tests

### 7.1 New tests (D1b), by criterion

- **IN-3, VX-1.** `kind.rs`: `an_offering_and_a_want_with_one_slug_have_two_ids`,
  `a_version_cannot_change_the_kind` (verify a re-signed envelope with the
  other kind and the old id: refused). `contract_intents.rs`:
  `one_identity_saves_an_offering_and_a_want`.
- **IN-4, IM-1.** `price.rs`: the rows of section 6.3;
  `an_offering_with_a_price_and_no_accepts_is_valid`;
  `an_empty_payee_is_valid_in_the_record`.
- **IN-5, IM-2, VX-4.** `want.rs`: the rows of section 6.3;
  `a_want_has_no_address_field` (the payload JSON of a full want has no key
  `address` or `location`).
- **IN-6.** `contract_intents.rs`: `intent_list_lists_offerings_unless_asked`,
  `a_want_does_not_count_against_the_publication_limit` (21 wants with the
  limit at 20, then an offering saves). The places: section 6.3,
  `want-not-published` row (`conversation` has no tests in its crate; its
  forward tests are parity scenarios in `forward_record.rs`). `roym_want_e2e.rs`:
  `publish_to_source_refuses_a_want_with_no_network_call` and
  `a_directory_refuses_a_signed_want` (node A signs a want with
  `intent.set`, then calls node Z's `directory.publish` through its own
  `directory` as a hostile node would, using the harness's raw call, and
  gets `want-not-published`; Z's `directory.publications` is empty).
- **IN-7.** `as_listed/tests.rs` rows; `roym_federated_query`
  `an_offering_without_money_cannot_be_agreed_as_listed`.
- **IN-8.** `golden.rs`: `the_built_terms_equal_the_recorded_terms`. The
  existing `each_mapping_row_builds_its_field`,
  `a_changed_field_anywhere_in_the_terms_fails_the_check`
  (`as_listed_terms.rs`),
  `a_quote_with_the_listed_terms_is_accepted_with_no_person`
  (`as_listed_accept.rs`), parity 253 and 254, story 50 (second test).
- **IN-9, AG-45.** `kind.rs`: `as_listed_fields_on_a_want_are_refused`
  (non-default values refused, default values pass as absent);
  `contract_intents.rs`: `a_want_with_as_listed_input_is_refused_before_defaults`.
  The existing AG-45 tests stay.
- **IN-10.** Section 6.3, `not-an-offering` row.
- **IN-12, AG-48.** `quote_form/quote_defaults.test.ts`:
  `fills_currency_and_amount_from_the_price`,
  `fills_the_payee_from_the_currency_entry`,
  `falls_back_to_the_author_without_a_currency_entry`.
  `listings/accepts_section.test.ts` (new): `returns_one_entry_per_ticked_kind`,
  `money_needs_a_price`. `listings/editor.test.ts`: `sends_price_and_accepts`.
  `screens/as_listed_tap.test.ts`: `reads_the_price_and_the_payee`,
  `an_offering_with_no_currency_entry_is_not_complete`,
  `an_offering_with_an_empty_payee_is_not_complete`,
  `a_no_currency_accepted_refusal_shows_not_complete`.
  Story 50.
- **IN-13.** `translation.rs` rows; `contract_intents.rs`:
  `translated_service_lists_round_trip`.
- **IN-17.** The bumps of section 3.3; the existing older-bundle refusals
  (`catalog` `backup.rs:53` and its parity scenario 50) run with the new
  numbers.
- **IN-18.** Section 6.3.
- **Parity (both builds agree).** 293 `intent.set` and `intent.get` of a
  want; 294 `intent.list` with and without `kind`; 295 the
  `intent.set` refusal table (one call per code); 296 `quote.from-offering`
  of an offering with goods and EEPs in `accepts` (the terms hold only the
  currency commitment); 297 (in `forward_record.rs`) `conversation.forward-record`
  of a signed want is refused with `want-not-published`.

### 7.2 Runs and proofs

- After every step: `cargo clippy -q --workspace --all-targets --all-features`
  and the step's targeted `cargo nextest run`, redirected to a file
  (AGENTS.md, "Context Budget").
- **D1a proofs (IN-2).**
  1. Step A1 changes no JSON and no `roymctl` flag. This prints nothing
     but the lines of the temporary serde renames and `clap` pins:
     ```bash
     git diff HEAD~1 -- '*.rs' | grep -E '^[+-]' | grep -iE '"[^"]*listing[^"]*"' | grep -vE 'serde\(rename|arg\(long|command\(name|value_name'
     ```
  2. Step A2 is the mapping table: the number of assertions per test file
     is the same before and after (`grep -c 'assert'`), and no test edit is
     outside the table.
  3. The parity harness has the same shape: 43 module files and 283
     `fn scenario_`, and `helpers.rs` still compares the WASM and native
     answers exactly.
     ```bash
     grep -c "fn scenario_" crates/roym_web/tests/dual_build_parity/*.rs | awk -F: '{s+=$2} END {print s}'
     ```
  4. The guard passes. Outside the guard files and `wire_words.rs`, which
     must hold the old words to look for them, these print nothing:
     ```bash
     git grep -n 'lst_' -- crates apps ':!*old_record_word*' ':!*wire_words.rs'
     git grep -nE 'listing_id|"listing\.|listing\.(set|get|list|withdraw|history|verify|ping|limits|set-limits)|quote\.from-listing|"listing"|slot-not-in-listing|listing-not-active|as-listed-needs-listing|as-listed-own-listing|listing-id-mismatch' -- crates/substrate/tests/e2e
     ```
     The second line covers the e2e specs and demo stories, which the
     Hub's `npm test` does not read. The five code values have no quote in
     this pattern, because the e2e folder holds no Fluent key; on `main`
     it holds none of them.
  5. Story 50 and every other demo story pass in `mise run verify`.
- **What proves "same as before" in D1a.** The existing tests, unchanged
  except for the names of the mapping table (proof 2). The golden terms
  file is written with D1a code, so it proves nothing about D1a; it is the
  base for D1b (D-D1-9).
- **D1b.** The golden file is unchanged in the D1b diff
  (`git diff main -- crates/roym_core/src/as_listed/tests/golden_terms.json`
  prints nothing).

### 7.3 Size risks (files)

- `intent.rs` (664 lines as `listing.rs`): new code in `intent/*.rs`
  (D-D1-6); `intent.rs` should go down (the translation type moves out).
- `intent_ops.rs` (610 as `listing_ops.rs`): `SetIntentInput`, the list
  types and the `kind` handling of `intent.list` move to
  `intent_ops/input.rs`, and the checks of `write_version` go in
  `intent_ops/checks.rs`, from the start (step B2). `intent_ops.rs` should
  go down. `write_version` (about 50 lines) and `build_payload` (about 60)
  gain only calls.
- `IntentPayload::validate` (93 lines today): it becomes a list of calls
  to one method per rule group, each in its own file (step B1).
- `publication_ops.rs` (577): +8. `client_sources.rs` (325): +8.
- `as_listed_ops/answer.rs` (744): only renames; no new lines.
- `quote_ops.rs` (665), `roym_transaction/src/app.rs` (727): renames and
  the version comment only.
- Test files near the cap: `as_listed_owner.rs` (743),
  `as_listed_accept.rs` (625), `contract.rs` (694): new tests go in new
  files (`contract_intents.rs`, `old_record_word.rs`), not here.
  `dual_build_parity/catalog.rs` (462): the four new scenarios go in a new
  `dual_build_parity/intent.rs`.
- Oversized list (`xtask/oversized-test-files.txt`): `directory.rs` (981),
  `helpers.rs` (1,266) get renames only; their counts must not grow. If a
  rename shortens a line count, update the list (ratchet rule).
- Hub: `screens/listings.ts` (783) loses the payment block's methods and
  payee (about −25) and gains the price block's fees input (+8); the
  accepts section is a new file.

### 7.4 Component size

The M08B rule (task.md section 1). Release `wasm32-wasip2`, one `target/`
folder, before and after each PR. The start values are the "after" column
of M08C's C7b table ([M08C task.md](../M08C-deal-core-and-extensions/task.md),
"C7b sizes"). Each PR measures its own "before" on `main` and reports both.

| Component | Start (C7b after) | D1a limit | D1b limit |
| --- | --- | --- | --- |
| `conversation` | 1,068,527 | +40 KB | +40 KB (no new record code; the forward check reads one JSON field) |
| `profile` | 783,897 | +40 KB | +40 KB |
| `transaction` | 2,884,213 | +40 KB | +15% of its D1b "before" (about 432,600) |
| `catalog` | 960,811 | +40 KB | +15% (about 144,100) |
| `directory` | 1,504,735 | +40 KB | +15% (about 225,700) |
| `scheduling` | 716,840 | +40 KB | +40 KB |
| `web` | 311,299 | +40 KB | +40 KB |

In D1a no component has new record code, and the rename should change
each size by a few KB at most (shorter or longer string literals). In D1b
`catalog`, `directory` and `transaction` call the new record code (intents
doc, "Size of the components"). The Hub main script may grow by at most
5 KB (`gzip -9`) and the Hindi catalog by at most 1 KB in D1b. Over a
limit: stop and tell the owner.

### 7.5 Hindi text (D1b)

New messages, each in `en.ftl` and `hi.ftl`. The owner reviews the Hindi
before the merge. About 12 messages: `listing-block-price`,
`listing-accepts-heading`, `listing-accepts-money`,
`listing-accepts-eep`, `listing-accepts-goods`,
`listing-accepts-goods-categories`, `listing-accepts-money-needs-price`,
`listing-price-fees`, `record-forward-want-not-shown`, and the error lines
for `accepts-duplicate-kind`, `price-required`, `intent-too-large` (with
the size and the limit). The exact ids are fixed when the code is
written; `i18n/catalog.test.ts` checks both files. D1a adds no message.

### 7.6 How D1 avoids the kinds of findings in earlier reviews

- **Stale citations** (C3c P16, C8): steps A0 and B0 check every line
  again, and D1a moves many files, so D1b's line numbers are checked on
  the D1a tree.
- **Callers missed** (C2 P1: "about 20 test files build the signed
  payload types"): section 3.4 counts every area. The sites that build a
  payment block on `main` are: 12 `PaymentTerms {` sites in 9 Rust files;
  about 22 `ListingPayload {` literals; a JSON `"payment"` block in 19
  Rust test files; one shape file; 9 Hub `.ts` files; and 4 e2e files.
  Each has an owning step: the core's in step B1, the directory and query
  library's in B3, `transaction`'s in B4, the cross-crate ones in B5, the
  Hub's in B7 and the e2e ones in B9.
- **`method_contract` asserts a fixed shape** (C2 P5): the shapes that
  change are named (section 3.1, last row; steps B5 and B8).
- **A step that does not build** (D1 plan review P1): the D1b steps say
  which crates build at their end (section 6, rule).
- **Files near the cap** (C3c P4): section 7.3.
- **A statement about the code that is not true** (C3a, C3c P9): section
  2.2 records each place where a change doc says something the code does
  not do (points 2 to 4, 12).
- **Living docs left false** (C2 P7): steps A4 and B10 list the lines.
- **Unclear hand-off for another tool:** the types are written out
  (D-D1-7), and the pseudo-code for the kind table is in step B1.

## 8. Deferred backlog

D1a:

- Update file links in open rows that point at moved files (step A4).

D1b:

- **Resolve** "Listing service lists have no author translation" (§10):
  the record has them (IN-13). Move to "Recently resolved". The Hub's
  editor has no translation rows for the lists yet: add that to the
  existing row "The listing form's as-listed texts have no translation
  rows" (§12, target D5).
- **Resolve** "A stale `catalog` module comment still names availability"
  (§12).
- **New:** "The quote form has no payment methods field" (§10, target TBD;
  Q3 (a)): a hand-made quote never carries `payment_methods`.
- **New:** "A want's `required_attributes` hold a code and a text only"
  (§10, target D3a): D3a replaces `AttributeValue` with the typed value of
  SH-6.
- **New:** "`intent.set` reads the clock twice for a want" (§12, target
  TBD): it checks the times before signing and again with the signed
  envelope's time; a want whose close time is within one second of the
  90-day limit can be refused after signing (no record is stored).
- **New:** "Text limits count bytes, so non-Latin scripts get fewer
  characters" (§10, target TBD; Q6 (a)): a 128-byte service list item
  holds about 42 Devanagari characters; titles and other texts count bytes
  in the same way.
- **New:** "`conversation_address` has no length limit" (§11, target D2;
  Q7 (a)): only "not empty" is checked; D2 touches both addresses.
- The row "A want's `Named` area label is free text" (§11) stays as
  written.
- No new `TODO` marker is added.

## 9. Living docs and the change docs at close-out

- D1a: step A4. D1b: step B10.
- The intents doc stays `status: draft` until D5. Each PR fills the Test
  cells of its rows and ticks its task.
- The demo close-out: D1a `demo:` adds nothing (no new path a viewer can
  see; the ids look different). D1b extends story 50; the intents doc's
  `demo:` list already names it.
- The remaining close-out items of the intents doc (the integrated spec's
  Records table text and Phase 1, the architecture's `catalog` admit
  table) are D2 and D5, as that doc says.

## 10. Exit criteria

D1a (merged as `d634d16e`, PR #407):

- [x] Every row of the mapping table (section 3.1) is done; the guard's
      three parts pass. Proof: the guard tests pass (`roym_core`
      `old_record_word` 4, `method_contract old_record_word` 4, the Hub
      `old_record_word.test.ts` 1), and both `git grep` proofs of section
      7.2 print nothing outside the guard files and `wire_words.rs`.
- [x] The D1a proofs of section 7.2 hold (no JSON change in step A1; 283
      scenarios; same assertion counts). Proof: proof 1 over the
      names-only commit prints only the temporary serde and `clap` pins;
      the harness has 43 files and 283 `fn scenario_`; every changed test
      file has the same assertion count except the planned Hub test (+1).
- [x] Each `SCHEMA_VERSION` of the D1a column is bumped, with its comment.
      Proof: `catalog` 6, `directory` 7, `transaction` 10, `scheduling` 2,
      `profile` 3, `conversation` 6.
- [x] The golden terms file is committed and its test passes. Proof:
      `crates/roym_core/src/as_listed/tests/golden.rs` and
      `golden_terms.json`; CI passes the test.
- [x] Sizes recorded in task.md section 1; within limits. Proof: measured
      at the merge base `e2660901`: 0, −4, −134, −90, −196, −1 and 0
      bytes, every change within +40 KB.
- [x] Living docs (with `docs/demo/demo.md`), the agreements, forwarding
      and extensions Deviations, and the backlog links updated. The PR
      text says to delete a development node's data folder. Proof: the
      D1a diff of `e2660901..d634d16e` touches `TERMINOLOGY.md`,
      `demo.md` (with the data-folder line), `developer-guide.md`,
      `system-architecture.md`, `system-requirements-spec.md`,
      `roym-integrated-experience-spec.md`, the traceability matrix and
      the deferred backlog, and each change doc's `## Deviations`.
- [x] `mise run verify` passes with no `--skip`. Proof: PR #407 CI is
      green on `d634d16e` on every job, Playwright E2E included; CI runs
      the same gates (fmt, clippy, audit, licenses, the xtask checks,
      doctests, nextest and e2e) on the D1a merge commit.

D1b:

- [x] Each code of section 6.3 has its tests, and they pass in both builds.
      Proof: the unit tests of `intent/tests/{kind,price,want,translation,
      size}.rs`, `intent/as_listed/tests.rs` and `record_forward` exist and
      pass in CI; `contract_intents.rs` runs every service row through
      `post_rpc` on both builds. Close-out found one missing row (the
      `shop_address` 256-byte limit had no test); `a_long_shop_address_is_refused`
      was added in the close-out commit.
- [x] A want saves, is not listed by default, is not counted against the
      publication limit, and is refused by every place of IN-6 (with the
      record forward label check and the directory import). Proof:
      `contract_intents.rs` (`one_identity_saves_an_offering_and_a_want`,
      `intent_list_lists_offerings_unless_asked`,
      `a_want_does_not_count_against_the_publication_limit`,
      `directory_import_refuses_a_bundle_with_a_want`), `roym_want_e2e.rs`
      (`publish_to_source_refuses_a_want_with_no_network_call`,
      `a_directory_refuses_a_signed_want`), parity 297 and the Hub
      `record_forward.test.ts`.
- [x] An expired want can be withdrawn, and its history verifies. Proof:
      `contract_intents.rs` `an_expired_want_can_be_withdrawn` (both
      builds; every version in `intent.history` verifies) and the core
      test `a_withdrawn_want_verifies_after_its_close_time`.
- [x] The golden terms test passes, and the golden file is unchanged.
      Proof: `the_built_terms_equal_the_recorded_terms` passes, and
      `git diff d634d16e..HEAD -- crates/roym_core/src/as_listed/tests/golden_terms.json`
      prints nothing.
- [x] The Hub editor saves `price` and `accepts`; the quote form fills from
      them; story 50 shows the fill. Proof: `listings/accepts_section.ts`
      and `editor.ts` send them, `quote_form/defaults.ts` fills from them,
      `screens/as_listed_tap.ts` reads them, their unit tests pass, and
      story 50's step "Bob's screen: the quote form shows 100 INR and the
      payee from his offering" passes in `mise run demo`.
- [x] Each `SCHEMA_VERSION` of the D1b column is bumped. Proof: `catalog`
      7, `directory` 8, `transaction` 11, `scheduling` 3; `profile` and
      `conversation` keep 3 and 6 because they only refer to an intent.
- [x] Sizes (components, Hub script, Hindi catalog) recorded and within
      limits; the owner reviewed the Hindi. Proof: task.md section 1 shows
      every component within its limit; the Hub script went 85,822 ->
      86,624 bytes (+802, limit 5 KB) and the Hindi catalog 19,287 ->
      19,577 bytes (+290, limit 1 KB). The 12 new Hindi messages (and two
      renamed keys) are in `hi.ftl`; their owner review is the one item not
      recorded (see status.md).
- [x] Test cells, Deviations, the IM and overview updates, the living docs
      and the backlog rows of step B10 and section 8 are done. Proof: the
      intents doc has Test cells for IN-3 to IN-10, IN-12, IN-13, IN-16
      (the D1b part), IN-17 and IN-18, and the D1b `## Deviations` rows;
      the matching doc's IM-1 to IM-3 and IM-21 text, the overview's
      VX-1 and VX-4 cells and the agreements AG-44, AG-45 and AG-48 rows
      are updated; the living docs and the backlog rows are changed.
- [x] `mise run verify` passes with no `--skip`. Proof: the owner chose
      to let CI check instead of a local run. CI runs the same gates
      (fmt, clippy, audit, licenses, the xtask checks, doctests, nextest
      and Playwright); the close-out commit adds one `roym_core` unit
      test, and status.md records the run.

## 11. What D1 does not do

- Publish, show or match wants; a want editor in the Hub; a `roymctl`
  command for intents (M08F).
- Fill `shop_address` from the profile, or refuse an offering without it
  (D2). Any `shop.*` method or the `catalog` admit table (D2 to D4).
- Images, attribute values on offerings, variants, the storefront, record
  links, the browse query (D2 to D4).
- Agree as listed with EEPs or goods in return (intents Q3), per variant
  (D3a), or for more offering kinds (TBD).
- A payment methods field in the quote form (Q3 (a)).
- Translation rows for service lists in the Hub editor (D5).
- Migrate any stored data, or refuse to start on data from an older build
  (Q5 (a)). Talk to a node of an older build.
- Rename the Hub's own code names, file names, CSS classes, `data-*`
  attributes or Fluent keys (Q2 (a)).
