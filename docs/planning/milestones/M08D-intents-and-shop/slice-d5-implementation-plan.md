# M08D slice D5 — Hub shop pages and close-out: implementation plan

*Reader: the developer (or AI) who builds slice D5, and the project owner,
who answers the questions in section 2.1. You do not have the planning
conversation. This plan is meant to stand alone.*

**Status: plan written, 2026-12-05, by Claude Opus 5.5 (Claude Code). Plan
review round 1 (P1 to P18) and round 2 (P19, P20) folded, 2026-12-05.
The owner answered section 2.1 on 2026-12-05: every recommendation, Q1
to Q9 (a) (see "Owner answers" in section 2.1). The change docs record
the deviations this plan proposes (section 2.3), marked as "written with
the D5 plan".**

**Base.** Every link was checked on branch
`feat/m08d-d4b-browse-query-directory-side` at `b3619ba6` (2026-12-05).
PR #415 merged into `main` at `03cc5a10`. Links are relative to this
folder. Step S0 checks `git merge-base --is-ancestor` for #415 in `main`
and checks the links again when the code branch is cut.

**Dependencies.** [task.md](task.md), section 4: D5 comes after D4, and
nothing runs beside it. D5 is the last slice of M08D. It closes `roym-shop`
and `roym-intents`.

**Size and PRs.** task.md sizes D5 as L. Checked against the code, it is
about 2,300 lines of production code and about 2,200 lines of tests:

| Part | Production | Tests |
| --- | --- | --- |
| `roym_core` (`intent_ids`, two `ResultCheck` fields) | 70 | 150 |
| `directory` (`directory.shop-browse`, one shared page check) | 110 | 250 |
| `roym_federated_query` (price and unit on a hit, Q6) | 30 | 60 |
| Hub, buyer side (shop chunk, offering page, actions, Directory tab) | 1,450 | 1,200 |
| Hub, owner side (editor loads an offering, translation rows, link) | 600 | 500 |
| Story 70 | 90 | — |

The owner chose two PRs (Q1 (a)): **D5a** (the node additions, every buyer
screen, both actions, the hook points, the unit, and the end of story 70,
steps S1 to S7) and **D5b** (the owner's editor rows and the close-out of
every change doc and living doc, steps S8 to S11).

## 0. Read first, and the rules

- `AGENTS.md`. The rules this slice touches most:
  - `mise run verify` before you finish (background job, about 20 minutes,
    no `--skip` in the final run).
  - No planning ids in code, comments, test names, or `.ftl`, `.json`,
    `.toml` files: no "M08D", "D5", "SH-16", "IN-11", "Q3", "D-D5-2" or
    review ids. ADR numbers are allowed.
  - Comments never cite size rules.
  - **File size.** Rust production files at most 800 lines; new test `.rs`
    files at most 800 lines; files on `xtask/oversized-test-files.txt` may
    not grow. The file-length gate checks `.rs` files only, but the Hub
    keeps the same 800-line habit by review. Today
    [`screens/listings.ts`](../../../../crates/roym_web/ui/src/screens/listings.ts)
    is 771 lines and
    [`screens/messages.ts`](../../../../crates/roym_web/ui/src/screens/messages.ts)
    is 1,253 lines (already over). D5 puts its code in new files and adds
    at most a few lines to those two (section 7.3).
  - **Function size.** `clippy::too_many_lines` at 100. Add no
    suppression. The Hub has no such gate; keep each new TS function short
    by the same habit.
  - **Module layout.** `foo.rs` beside `foo/`, never `mod.rs` in `src/`.
  - **Ports.** Two-node tests use the shared harness
    (`crates/substrate/tests/common`), never a port literal. Playwright
    specs read ports from `readE2EPorts()`.
  - **Look for an existing helper before writing a new one.** D5 has six
    places where this matters (section 7.6):
    - the page check of a browse answer: `directory.browse-source` already
      calls, caps, counts and checks
      ([`browse_ops.rs:325`](../../../../crates/roym_directory/src/app/browse_ops.rs#L325));
      `directory.shop-browse` shares that code (D-D5-2);
    - the completeness test for "Agree as listed": Rust has one,
      `as_listed_ready`
      ([`intent/as_listed.rs:135`](../../../../crates/roym_core/src/intent/as_listed.rs#L135));
      the Hub does not get a TS copy (D-D5-4);
    - the evaluator: the Hub does not get a TS copy either; the node runs
      `browse::check_result`
      ([`browse/check.rs:19`](../../../../crates/roym_core/src/browse/check.rs#L19));
    - the "Agree as listed" panel: one panel,
      [`as_listed_tap.ts:79`](../../../../crates/roym_web/ui/src/screens/as_listed_tap.ts#L79),
      used from a hit, a result and the offering page (D-D5-9);
    - record text with its translate action: `recordText`
      ([`records/record_text.ts`](../../../../crates/roym_web/ui/src/records/record_text.ts));
    - reading a picture and resolving a link: `readImage`/`shopPart`
      ([`images/read.ts`](../../../../crates/roym_web/ui/src/images/read.ts))
      and `resolveIntentLink`/`resolveStorefront`
      ([`records/resolve.ts:71`](../../../../crates/roym_web/ui/src/records/resolve.ts#L71)).
  - The import clean-up pass, the deferred backlog, the living-docs
    close-out, the demo close-out and the ratchet updates.
  - Every `roym_*` crate change needs `mise run build:roym` before you
    trust a parity run.
  - Keep the shell's working folder at the repository root. A `cd` into
    `crates/` makes a stray `crates/.claude` folder that breaks `cargo`.
  - Do not commit on `main`.
- [task.md](task.md): section 3 (D5), section 1 (component and Hub size
  limits), section 5 (criteria a later sub-milestone finishes), section 6
  (owner answers: no slot choice, no new as-listed kinds), section 7
  (backlog rows).
- The six change docs. Each row this plan writes goes only into the doc
  that owns the criterion:
  - [roym-shop](../../changes/roym-shop/change.md): SH-1 to SH-18. D5
    finishes SH-15 (the Hub part) and SH-16, and closes the doc.
  - [roym-intents](../../changes/roym-intents/change.md): IN-1 to IN-18,
    the names table, and the ownership table at line 119 ("the actions on
    the offering page: SH-16 (D5)"). D5 closes the doc.
  - [roym-agreements](../../changes/roym-agreements/change.md)
    (`status: done`): AG-44. Its deviation at line 1555 says the Hub says
    "Ask" on a variant offering until D5.
  - [roym-value-exchange](../../changes/roym-value-exchange/change.md)
    (the overview, stays `draft`): VX-54, and the M08D task at line 731.
  - [roym-multilingual](../../changes/roym-multilingual/change.md)
    (`status: done`): ML-9 (line 111) and ML-26 (line 135).
  - [roym-intent-matching](../../changes/roym-intent-matching/change.md)
    (stays `draft`): IM-3 reuses the browse query in M08F. D5 adds nothing
    for it, but `intent_ids` (D-D5-3) must not block it.
- The D4 plan ([slice-d4-implementation-plan.md](slice-d4-implementation-plan.md))
  for the layout and the browse methods, and the D4 review file.

### Terms used in this plan

- **Hub:** the web app in `crates/roym_web/ui` that a person uses in the
  browser. It calls its own node over one HTTP route, which caps each
  request and each answer at 1 MiB.
- **Offering, want, intent:** see the intents change. An offering is what a
  person offers; a want is what a person needs. A want never leaves its
  owner's node in M08D (IN-6).
- **Shop:** one person's set of active offerings, served by their node's
  `catalog` service. **Shop address:** the routing id of that `catalog`
  (IN-16).
- **Storefront:** the one signed record that describes a shop: name,
  about text, images, collections and featured offerings.
- **Collection:** a named section of a shop, with up to 32 offering ids
  (`MAX_COLLECTION_INTENTS`,
  [`storefront.rs:28`](../../../../crates/roym_core/src/storefront.rs#L28)).
  **Featured:** up to 8 offering ids (`MAX_FEATURED`, line 29).
- **Browse query:** the one query shape from D4 (`BrowseQuery`,
  [`browse.rs:76`](../../../../crates/roym_core/src/browse.rs#L76)).
- **Check:** a `ResultCheck`
  ([`browse/output.rs:80`](../../../../crates/roym_core/src/browse/output.rs#L80)),
  the node's verdict on one browse result: signature, the fields shown,
  "matches the query", variant ids and the thumbnail hash.
- **Find hit:** one merged result of `directory.find`, the search the
  Directory tab runs today (`MergedHit`,
  [`merge.rs:22`](../../../../crates/roym_federated_query/src/merge.rs#L22)).
- **Agree as listed:** one tap that sends an enquiry with `as_listed`, so
  the owner's node can form the deal on the listed terms (AG-44, VX-54).
  **Ask:** opens the conversation with the owner, with the enquiry form
  filled in.
- **Hook point:** a place where the Hub may call the translation interface
  for a text (ML-26). With today's engine every call answers `unavailable`
  and the Hub shows the original.
- **Lazy chunk:** a part of the Hub script that the browser loads only the
  first time a screen needs it (`import()`; Vite builds it as its own file).

## 1. What D5 does, in one paragraph

After D5, a buyer can open another person's shop in the Hub: its name,
about text and pictures, its collections and featured offerings, and all
its offerings with a filter side panel (category, attributes with counts,
price). The buyer can also browse one directory with the same panel. Each
offering opens an offering page with its pictures, attributes, variants,
unit and links. On the offering page and on each result, "Agree as listed"
lets the buyer choose a variant (size M, for example) and agree in one tap,
and "Ask" opens the conversation with the enquiry form filled in. The Hub
runs no copy of the browse evaluator: a new local method,
`directory.shop-browse`, checks a shop's answer on the buyer's node, as
`directory.browse-source` already does for a directory. A shop's
collections and featured list come in one call through a new query field,
`intent_ids`. On the owner's side, D5b lets the listing form load a saved
offering, so variant ids and links survive an edit, and adds translation
rows for the as-listed texts, the service lists, the variant labels and
the storefront texts. Then D5 closes the shop and intents change docs.

## How this is shown to an end user

- Alice searches the directory and finds Bob's kurta. Under it she now sees
  **Open shop** and **Open**.
- She taps **Open shop**. She sees Bob's shop name, his "Summer" section,
  and a list of his offerings with small pictures.
- On the left she ticks **Size: M**. The list shows only the offerings that
  come in size M, with the number of matches next to each choice.
- She opens the kurta. She sees its pictures, its fabric and sizes, and the
  price per piece.
- She chooses **M** and taps **Agree as listed**. She reads every term,
  taps **Send**, and the deal forms at 1,200 rupees. Or she taps **Ask**,
  and the message form already names the kurta and "size M".
- Bob, on his own screen, can now edit a saved listing without losing its
  sizes or links, and can add a Hindi version of his deal texts.

How a developer can see it work:

- `mise run test:roym-ui`: the shop page, filter panel, offering page and
  both actions, with mocked node answers (vitest).
- `cargo nextest run -p syneroym-substrate --test roym_browse_e2e
  shop_browse_reads_a_collection_with_intent_ids`: node B browses node A's
  shop through `directory.shop-browse`, with `intent_ids` for a
  collection, and each check carries the issuer and "can agree as listed".
- `mise run demo`: story 70 ends with Alice opening Bob's shop, filtering
  by size M and agreeing as listed on size M at 1,200.

## 2. Points for the owner

### 2.1 Questions

Each question has options and a recommendation. A decision that a change
doc already settles is not asked again. Two points are not questions,
because an earlier answer settles them: the picture rule (D-D5-12) and the
end of story 70 (D-D5-13).

#### Q1. One PR or two?

- (a) Two PRs. **D5a**: node additions, buyer screens, actions, hook
  points, unit, story 70 (S1 to S7). **D5b**: owner-side editor rows and
  the close-out of every change doc and living doc (S8 to S11).
- (b) One PR.
- **Recommendation: (a).** About 4,500 lines in one PR is too much to
  review well. D5a is one story a buyer can see. D5b touches the editor,
  which is a different screen with its own risks. The close-out goes last
  because it must name the tests of both halves.

Owner answer: (a), 2026-12-05.

#### Q2. How does the Hub check a shop's browse answer?

SH-14 says the client trusts only the envelope, runs the evaluator again,
and drops a variant id that is not in the payload. `roymctl` does this in
Rust. The Hub has no evaluator.

- (a) A new local, owner-only method on `directory`:
  `directory.shop-browse { shop_address, query }`. It makes the same call
  as `directory.shop-call` with `shop.browse`, then counts the results and
  runs `browse::check_result` on each, and answers `{ answer, checks }`,
  the same shape as `directory.browse-source` without membership.
- (b) The Hub calls `directory.shop-call`, then `intent.verify` for each
  result (up to 50 local calls per page), and does not test "matches the
  query".
- (c) A TS copy of the evaluator.
- **Recommendation: (a).** One evaluator, in Rust, tested once. The code
  is mostly shared with `browse-source` (D-D5-2), so `directory` grows by
  a few KB. (b) skips a check that SH-14 asks for and makes many calls.
  (c) is a second evaluator that will drift from the first.

Owner answer: (a), 2026-12-05.

#### Q3. How does the shop page get a collection or the featured list?

A storefront names up to 16 collections of up to 32 offering ids each, and
up to 8 featured ids.

- (a) A new browse query field, `intent_ids` (at most 32 ids). The shop
  reads only those ids, in one call, with thumbnails and facets.
- (b) One `shop.resolve` call per id: up to 32 remote calls for one
  collection, and no thumbnails.
- **Recommendation: (a).** One call per section, with thumbnails, inside
  the 2-second call limit. `MAX_IN_VALUES` is already 32
  ([`browse.rs:48`](../../../../crates/roym_core/src/browse.rs#L48)), the
  same number as `MAX_COLLECTION_INTENTS`, and the data layer supports
  `$in`
  ([`filter.rs:284`](../../../../crates/data_db/src/filter.rs#L284)). An
  id that the shop does not answer (a withdrawn offering, backlog row
  :600) is just absent, and the page says how many were not found.

Owner answer: (a), 2026-12-05.

#### Q4. Where does directory browse go in the Hub?

Today the Directory tab runs `directory.find` over every directory the
person added. `directory.browse-source` reads one directory, with facets.

- (a) The Directory tab gets a "Search in" choice: "All my directories"
  (today's search, no filter panel) or one directory by name (browse, with
  the filter panel).
- (b) A separate "Browse" tab.
- (c) No directory browse in the Hub in M08D.
- **Recommendation: (a).** One place to search. The filter panel is the
  same code as the shop page's. (c) would leave half of SH-15's Hub part
  undone; browse across many directories is M08F (task.md section 5).

Owner answer: (a), 2026-12-05.

#### Q5. How does "Ask" name the chosen variant?

The enquiry has no variant field (`EnquiryPayload` holds `intent_id`,
`categories`, `description`, `as_listed`, `area`, `window` and
`data_use_notice`). SH-16 says the form "already names the offering (and
the variant) and its category".

- (a) The form fills the description with a line such as "About: Kurta,
  size M". The person can change it before sending. No record change.
- (b) A new signed field `variant` on a plain enquiry.
- **Recommendation: (a).** The form names the variant, as SH-16 asks, and
  the owner reads it in the conversation. (b) changes a signed record, its
  schema and both nodes, for a value nobody needs to check by code: the
  quote decides the deal.

Owner answer: (a), 2026-12-05.

#### Q6. Does a find hit show the price and unit?

The backlog row :574 asks that "directory hits and the offering page" show
the product unit. A find hit has no price and no unit today
([`merge.rs:22`](../../../../crates/roym_federated_query/src/merge.rs#L22); its source row is `Row` at line 60).

- (a) The merged hit gains `price` and `unit`, read from the verified
  payload, as `shop_address` and `thumb_hash` were added in D2. The hit
  card shows "₹1,200 per piece".
- (b) Only the offering page and browse results show them; a find hit
  shows none.
- **Recommendation: (a).** The row says hits. A buyer compares prices on
  the hit list. The change is the same shape as D2's two fields.

Owner answer: (a), 2026-12-05.

#### Q7. The want display hook point

task.md says D5 builds the hook point for "offering, want and storefront
display". But a want never leaves its owner's node in M08D (IN-6), and a
forwarded want shows only "want not shown"
([`record_forward.ts:238`](../../../../crates/roym_web/ui/src/chat/record_forward.ts#L238)).
No reader sees another person's want until M08F.

- (a) D5 builds the offering and storefront hook points. The want hook
  point moves to M08F, when wants are published. A multilingual deviation
  and the backlog row :588 say so.
- (b) D5 draws a want with `recordText` on the owner's own list, which
  needs no translation.
- **Recommendation: (a).** A hook point with no reader cannot be tested as
  a reader would use it.

Owner answer: (a), 2026-12-05.

#### Q8. The owner-side editor rows in D5b

Four backlog rows target D5 but are not in task.md's D5 bullets (later
slices added them): the form does not load a saved offering (:597), "Link
from my listing" (:601), storefront translation rows (:602), and the
service-list and variant-label rows of row :710 (task.md lists only its
as-listed texts).

- (a) D5b does all four, in this order: load a saved offering (the others
  need it), the translation rows (as-listed texts, service lists, variant
  labels, storefront texts), then "Link from my listing".
- (b) D5b does :597 and the as-listed rows of :710 only. The others move to
  TBD.
- **Recommendation: (a).** Each is small once the form loads a saved
  offering, and each was planned for D5 by an owner answer of an earlier
  slice. Without :597, the story 70 owner cannot edit his kurta without
  losing the variant ids that a deal names.

Owner answer: (a), 2026-12-05.

#### Q9. Hub size

The limits are +5 KB for the main script and +1 KB for the Hindi catalog,
both `gzip -9`, per slice. The main script is 95,358 bytes after D3b2
(task.md section 1). The buyer screens alone are about 1,450 lines of TS.

- (a) The shop page, offering page and filter panel go into one lazy
  chunk, loaded the first time a person opens a shop or a directory
  browse. The chunk gets its own limit of 12 KB (`gzip -9`). The main
  script keeps +5 KB for the whole of D5. The Hindi catalog keeps +1 KB per
  PR (D5a and D5b each). Where each part lands:
  - Main script: `en.ftl` (`i18n.ts:2` bundles it directly), the tap
    panel, the Directory "Search in" select and buttons, the `shop` tab
    renderer entry, and the `RequestPreFill` change.
  - Lazy shop chunk: `screens/shop.ts` and `shop/*` (shop page, offering
    page, filter panel, results list, browse client, payload reader).
  - Lazy language file: `hi.ftl` and other non-English `.ftl` files.
- (b) Everything in the main script, with a raised limit.
- **Recommendation: (a).** A person who never opens a shop downloads
  nothing more. Vite already splits a dynamic `import()`
  ([`vite.config.ts`](../../../../crates/roym_web/ui/vite.config.ts) sets
  no option that stops it), and the Hindi catalog is already lazy
  ([`i18n.ts:28`](../../../../crates/roym_web/ui/src/i18n/i18n.ts#L28)).
  Measure the main script and Hindi catalog after S4 and after S6 (not
  only at S7), and record the numbers in the PR. If the English messages
  for the chunk alone are over about 2 KB, tell the owner at S4, not at
  S7. If any measurement passes a limit, stop and tell the owner.

Owner answer: (a), 2026-12-05.

### Owner answers (recorded 2026-12-05)

The owner accepted every recommendation:

- Q1 (a): two PRs, D5a (steps S1 to S7) and D5b (steps S8 to S11).
- Q2 (a): `directory.shop-browse` checks a shop's page on the buyer's node.
- Q3 (a): the query field `intent_ids`, at most 32 ids.
- Q4 (a): a "Search in" choice on the Directory tab.
- Q5 (a): "Ask" names the variant in the enquiry's description.
- Q6 (a): a find hit gains `price` and `unit`.
- Q7 (a): the want display hook point moves to M08F.
- Q8 (a): D5b does all four editor rows (:597, :601, :602, :710).
- Q9 (a): the shop screens are one lazy chunk with a 12 KB (`gzip -9`)
  limit; the main script keeps +5 KB for D5, and the Hindi catalog +1 KB
  per PR.

The decisions in section 5 follow these answers. The deviations in
section 2.3 hold as written.

### 2.2 Points found while reading

- **N1. The fill-in named M08A.** The plan request named milestone M08A
  and folder `M08A-open-foundation`. D5 "Hub shop pages and close-out" is
  M08D's slice ([task.md:298](task.md)). This plan is in the M08D folder.
- **N2. A check has no issuer.** `ResultCheck` carries the shop address
  but not who signed the offering. The Hub needs it to show "Offered by"
  on a directory result and to check that a shop's result is the shop
  owner's (a shop can send another person's signed offering). D-D5-4 adds
  it.
- **N3. Only a find hit knows "can agree as listed".**
  `can_agree_as_listed` is computed in the federated query library
  ([`verify.rs:140`](../../../../crates/roym_federated_query/src/verify.rs#L140))
  with `as_listed_ready`. A browse result has no such field. D-D5-4 adds
  it to the check, from the same function.
- **N4. An older shop ignores `intent_ids`.** D4 ignores an unknown input
  field (SH-11 row). A D5 Hub asking a D4 shop for a collection gets an
  unfiltered page. The check covers it: `check_result` runs the evaluator
  with the query, so a result outside `intent_ids` has
  `matches_query: false`, and the Hub hides it (D-D5-3).
- **N5. `SHOP_READ_LIMIT` is 50, with no cursor past it.** `shop.browse`
  reads at most 50 rows in id order for every query. The data layer
  narrows by category, choice/yes-no/number tokens and price only; text,
  area, range and free-text attribute checks run after the read, so
  `truncated.results` and `truncated.facets` can be true on a text
  search too (shop deviation, D4b). Whenever `truncated.results` is true,
  the list shows "Only part of this shop was read. Choose a category or a
  price to narrow it." (D-D5-6).
- **N6. Story 70's offering cannot be agreed as listed.** Test 2 writes the
  kurta with sizes M (1200) and L (1300) and a photo
  ([70-roym-shop.spec.ts:69](../../../../crates/substrate/tests/e2e/demo/70-roym-shop.spec.ts#L69)),
  but no acceptance mode, accepted payment or deal texts. D-D5-13 adds
  them, as story 50 does
  ([50-roym-deal.spec.ts:263](../../../../crates/substrate/tests/e2e/demo/50-roym-deal.spec.ts#L263)).
- **N7. The tap panel refuses a variant offering.**
  [`as_listed_tap.ts:119`](../../../../crates/roym_web/ui/src/screens/as_listed_tap.ts#L119)
  answers `as-listed-variant-offering`. The node accepts a variant since
  D3a (IN-11). D5 removes the refusal and the message.
- **N8. `RequestPreFill` has no description.**
  [`navigation.ts:1`](../../../../crates/roym_web/ui/src/navigation.ts#L1)
  holds `listingId` and `categories`;
  [`messages.ts:588`](../../../../crates/roym_web/ui/src/screens/messages.ts#L588)
  fills `listingInput` (`descInput` is at line 573). D5 adds `description`
  (a few lines in `messages.ts`).
- **N9. A wrongly typed attribute value.** Backlog row :669: a hand-signed
  record can carry a known attribute with a value of the wrong type. D4's
  evaluator treats it as unknown. The offering page must show it as an
  unknown value (raw code and text), never as a label (D-D5-7).
- **N10. The `directory` component is already over its limit.** D4b grew
  it by 324,336 bytes; the owner accepted it (task.md section 1). D5 must
  not add another large piece. `directory.shop-browse` reuses code it
  already links (`check_result`, `remote_call`), so the growth should be a
  few KB.
- **N11. The integrated spec still excludes the shop page.** Rows at
  [roym-integrated-experience-spec.md:244](../../../roym-integrated-experience-spec.md)
  to 246 list "a shop page", "a shop page and filter panel in the Hub",
  "the sections and related listings shown to a buyer" and "translated
  storefront texts" under "Excluded". D5b updates them.
- **N12. The agreements doc says "none until D5".** Its demo list (line 17)
  and its deviation at line 1555 name D5. D5b adds story 70 to that demo
  list and a short deviation that the variant tap now has a Hub screen.
- **N13. The overview's M08D task has stale words.** The intents doc
  "Differences" row (line 456) says the overview's M08D task should lose
  "The instant or confirm-first mode moves into the intent record" at D5.
  D5b fixes it when it ticks the task (line 731).

### 2.3 Deviations written now

Written with this plan; the owner's answers (above) keep each row. Each goes into the doc
that owns its criterion:

- roym-shop:
  - **SH-14, SH-17: `directory.shop-browse` checks a shop's page on the
    buyer's node** (Q2 (a)).
  - **SH-11: `intent_ids`** (Q3 (a)).
  - **SH-14: a check carries `issuer` and `can_agree_as_listed`.**
  - **SH-15: the Hub part** (the lazy chunk, the "shop" tab, "Search in",
    Q4 (a), Q9 (a)).
  - **SH-16: "Ask" names the variant in the description** (Q5 (a)).
  - **SH-6: a wrongly typed value shows as unknown.**
- roym-intents: **Names: one new `directory` method,
  `directory.shop-browse`** (local, owner-only).
- roym-multilingual: **ML-26: the want display hook point moves to M08F**
  (Q7 (a)); **ML-9: a reader's view of the unit** (Q6 (a)).

Each change doc records, below its rows, that the owner accepted the
recommendations on 2026-12-05.

## 3. What D5 meets

### 3.1 Criteria, per change doc

| Doc | Criterion | What D5 does | Done in |
| --- | --- | --- | --- |
| roym-shop | SH-15 (Hub) | The shop page, offering page, filter panel and results list render the JSON answer. | D5a |
| roym-shop | SH-16 | Both actions on the offering page, each browse result and each find hit; variant in `as_listed.variant`; "Ask" fills the form. | D5a |
| roym-shop | SH-6 | Labels from the taxonomy; an unknown or wrongly typed value as raw code and text. | D5a |
| roym-shop | SH-7 | The editor loads the saved variant ids. | D5b |
| roym-shop | SH-9 | "Link from my listing" on another person's offering page. | D5b |
| roym-shop | SH-1 to SH-18 | Each row names its tests on `main`; `status: done`. | D5b |
| roym-intents | IN-1 to IN-18 | Each row names its tests; `status: done`. The ownership table row for AG-44 says "Through SH-16". | D5b |
| roym-agreements | AG-44 (M08D part) | The Hub agrees as listed on a variant offering. | D5a |
| roym-value-exchange | VX-54 (M08D part) | Same as AG-44; on a slot offering the offering page shows "Ask" alone (task.md section 5). | D5a |
| roym-multilingual | ML-26 (the rest) | Offering and storefront display call `recordText`. Want: Q7. | D5a |
| roym-multilingual | ML-9 (reader's view) | The unit's label on hits, results and the offering page. | D5a |
| roym-intent-matching | — | Nothing. Stays `draft`. | — |

Not met in D5, by an earlier owner answer (task.md section 6): choosing a
slot before the tap, and new as-listed kinds (per hour, per unit, by quote,
before tax, at the receiver's address).

### 3.2 Schema versions (IN-17)

D5 stores nothing new. `catalog` stays at 11 and `directory` at 10. The
`intent_ids` filter reads the existing `intent_id` field of the
`intent_browse` rows and the directory's index rows.

## 4. Behaviour-change audit

| Change | Who sees it | Old behaviour | New behaviour | Safe because |
| --- | --- | --- | --- | --- |
| `ResultCheck` gains `issuer` and `can_agree_as_listed` | `directory.browse-source`, `roymctl --directory --json` | not present | two more fields | Added fields; readers ignore unknown fields. `directory_browse_source.json` method shape updated. |
| `BrowseQuery` gains `intent_ids` | `shop.browse` and `directory.browse` callers | an unknown field, ignored | filters by `intent_id` alone (not `(issuer, intent_id)`); a bad id or more than 32 answers `browse-query` with `data.field = "intent_ids"` | Absent means no filter. An older node ignores it and the check hides extra results (N4). |
| New `directory.shop-browse` | the owner's Hub | — | local method | Not in `WIRE_REACHABLE` ([`api.rs:37`](../../../../crates/roym_directory/src/api.rs#L37)), so `-32013` off the node. |
| `MergedHit` gains `price` and `unit` (Q6) | Hub, `roymctl roym find --json` | not present | two optional fields | From the verified payload only. `directory_find_with_hits.json` method shape updated; `roymctl roym find --json` prints the two new hit fields. |
| The tap panel accepts a variant offering | Hub | says "Ask" | shows a variant choice, sends `variant` | The node has accepted `variant` since D3a (IN-11). |
| "Ask" fills the description | Hub | empty description | "About: <title>, <variant>" | The person can edit it. |
| Find hit card gains "Open shop" and "Open" | Hub | — | two buttons on a verified hit with a shop address | Both act only on a tap. |
| The editor loads a saved offering (D5b) | Hub owner | every save rebuilt variant ids | ids and links kept | A new id only for a new variant. |
| Storefront translations editable (D5b) | Hub owner | a text change dropped them | rows shown and kept | The node already stores them. |

No wire-reachable method changes its answer except by an added field. No
signed record changes.

## 5. Decisions this plan makes

### D-D5-1. The shop screens are one lazy chunk and one tab

- A new tab key `shop` in `TabStateMap`
  ([`navigation.ts:11`](../../../../crates/roym_web/ui/src/navigation.ts#L11)):
  `{ ownerDid, shopAddress, intentId?, envelope? }`. With `intentId`, the
  tab opens on that offering page (passing `envelope` from a list result
  skips re-fetching, D-D5-7). The tab has no button in the tab bar
  ([`main.ts:202`](../../../../crates/roym_web/ui/src/main.ts#L202)) and
  sets no highlighted tab; a person reaches it from a hit or a result. A
  tab switch loses the shop's filter state, as the Directory tab does
  today.
- `tabRenderers` ([`main.ts:172`](../../../../crates/roym_web/ui/src/main.ts#L172))
  gets `shop: (host, initial) => import("./screens/shop").then((m) =>
  m.renderShop(host, initial))`.
- New files, all in the chunk:
  - `screens/shop.ts`: the tab: storefront, sections, "All offerings".
  - `shop/browse_client.ts`: `shopBrowse(shopAddress, query)` and
    `sourceBrowse(source, query)`, each answering `{ answer, checks }`;
    `shownResults(answer, checks, expect)` enforces:
    - keeps only results whose check is `verified` and `matches_query`,
      whose `issuer` is the expected owner (shop only) and whose
      `shop_address` is the shop asked (shop only); it counts the rest;
    - uses `check.intent_id` (from the verified payload, never the
      wrapper's `result.intent_id`) as the result's identity, and drops
      and counts any repeated `intent_id`;
    - draws a picture only when `check.thumb_ok` is true and
      `thumb.data` is present; when `check.thumb_ok` is false, the result
      is still listed, with no picture and with no "Show photo" button
      for that hash;
    - always formats the picture's data URL with media type
      `image/jpeg`, never taking a type from the answer.
  - `shop/filter_panel.ts`: category, attribute facets, price, sort.
  - `shop/results_list.ts`: result cards, "More", truncated and
    other-currency lines.
  - `shop/offering_page.ts`: one offering, with a "Back to the list"
    button that redraws the shop page with the same query (kept in the
    tab's state, not in the URL).
  - `shop/payload.ts`: reads display fields from an envelope whose check
    or `intent.verify` said verified (D-D5-5).
- `screens/as_listed_tap.ts` stays in the main script, because a find hit
  uses it.

### D-D5-2. `directory.shop-browse` (Q2 (a))

- Input `{ shop_address, query }`. Answer `{ answer, checks }`, the
  existing `BrowseSourceOutput` type (renamed `CheckedBrowse` if the name
  reads wrong; one type for both).
- Steps, in order:
  1. `shop_address` empty or over `MAX_SHOP_ADDRESS_LEN`:
     `invalid_params`, as `shop_call` does
     ([`shop_call.rs:34`](../../../../crates/roym_directory/src/app/shop_call.rs#L34)).
  2. `query.check()`.
  3. One `remote_call::call_remote` to `catalog` with `shop.browse`.
     Unreachable: `shop-unreachable` (the `shop_call` helper `unreachable`).
  4. `check_answer_cap` at `BROWSE_CALL_CAP_BYTES`:
     `shop-answer-too-large`.
  5. More results than `query.page_size()`: `shop-answer-too-large` with
     `data.reason = "results"`.
  6. Each result: `verify_envelope`, then `check_result`. No membership.
- One shared helper does steps 4 to 6 for both methods:
  `checked_page(raw, query, code, per_result)`, in a new
  `app/checked_page.rs`. `browse_source` passes its membership step as
  `per_result`. `browse_ops.rs` (429 lines) gets shorter.
- Method table row in [`api.rs`](../../../../crates/roym_directory/src/api.rs)
  next to `directory.browse-source`; not in `WIRE_REACHABLE`.
- `method_contract/contract.rs:101` asserts 38 `directory` methods; it
  becomes 39.

### D-D5-3. `BrowseQuery.intent_ids` (Q3 (a))

- `#[serde(default, skip_serializing_if = "Vec::is_empty")] pub intent_ids:
  Vec<String>`. Its doc comment notes that `intent_ids` filters by
  `intent_id` alone, not `(issuer, intent_id)` (both `shop.browse` and
  `directory.browse` share this field).
- `check()` tests it first: at most `MAX_IN_VALUES` (32), each a valid
  intent id (the existing id check), no duplicates. Error field
  `intent_ids`. The check order in the SH-11 row gains it at the front.
- `browse::reads` ([`reads.rs:25`](../../../../crates/roym_core/src/browse/reads.rs#L25))
  adds `{"intent_id": {"$in": ids}}` to the result read, the facet read and
  the currency-count read, so facets count only the section.
- `evaluate` ([`eval.rs:71`](../../../../crates/roym_core/src/browse/eval.rs#L71))
  answers no match when the list is not empty and the item's id is not in
  it. So `check_result` flags a result outside the list (N4).
- Results keep the query's sort, not the storefront's order. The shop page
  sorts each section by the storefront's order in the Hub (32 items at
  most).

### D-D5-4. A check gains `issuer` and `can_agree_as_listed`

- `ResultCheck.issuer: Option<String>`, from the verified envelope.
  `None` when not verified.
- `ResultCheck.can_agree_as_listed: bool`, `as_listed_ready(&payload)
  .is_ok()`, the same function a find hit uses.
- `check_result` gains an `issuer` parameter. Its three production
  callers (`browse_source`, `shop_browse`, `roymctl`'s `browse` command)
  pass it, and the unit test calls in
  `crates/roym_core/src/browse/tests/check_result.rs` and the
  `ResultCheck` literal in
  `apps/roymctl/src/commands/roym/browse/tests.rs:116` are updated.
  `roymctl` prints nothing new.

### D-D5-5. The Hub reads display fields from a verified envelope only

- A check holds the title, price, area match and shop address, but not the
  translations, images, attributes, variants or unit. Putting the whole
  payload in the check would double the answer past the 1 MiB route.
- So the Hub parses the same envelope string with `JSON.parse` and reads
  `payload`, but only when its check says `verified` and
  `matches_query`. The parsed text is the text the node verified. A
  result whose check fails shows one line: "Not shown: <reason>".
- The offering page gets its envelope as D-D5-7 says (loaded via
  `resolveIntentLink`, or passed from a list result and checked with
  `intent.verify { envelope }`, as
  [`as_listed_tap.ts:104`](../../../../crates/roym_web/ui/src/screens/as_listed_tap.ts#L104)
  does) and uses its `payload`.

### D-D5-6. The shop page

- On open: two calls, in parallel:
  - `resolveStorefront(ownerDid, shopAddress)`
    ([`resolve.ts:96`](../../../../crates/roym_web/ui/src/records/resolve.ts#L96)).
    No storefront (`not-found`): the page shows the owner's DID and only
    "All offerings".
  - `shopBrowse(shopAddress, { thumbnails: true, page: { size: 20 } })`
    for "All offerings" (page size 20).
- With a storefront: the name, the about text through `recordText`
  (the storefront hook point), the first image on a tap ("Show photo",
  D-D5-12), then one section per featured list (a section with at most 8
  ids) and collection (at most 32 ids). Each section call is one
  `shopBrowse` call with `intent_ids` and `page.size` set to the number
  of ids in that section (at most 32, under `MAX_PAGE_SIZE` 50), made
  when the person opens the section (sections start closed, the featured
  one open).
- If a section answer has `next_cursor` (for example from the 768 KiB
  byte cut), the section shows "More" and sends the same query with the
  cursor. The Hub counts "1 offering in this section is no longer
  offered." (or N offerings) only when the last page of that section has
  no `next_cursor`: ids not seen in any page of that section (backlog row
  :600).
- "All offerings": the results list with the filter panel, using
  `page.size` 20. Whenever `truncated.results` is true, the list shows
  "Only part of this shop was read. Choose a category or a price to
  narrow it." under the results, and shows that line instead of "No
  offerings match." when the list is empty (N5). Whenever
  `truncated.facets` is true, the filter panel marks each facet count as
  "at least".

### D-D5-7. The offering page

- Opened from a result, a find hit ("Open") or a link. The offering page
  always loads the current version from the owner's shop with
  `resolveIntentLink` (it checks the signature, the issuer, the id and
  the active state), except when opened from a list result, which passes
  its already verified `envelope` in tab state (`{ ownerDid, shopAddress,
  intentId, envelope }`) to skip that call. A find hit and a link pass
  no `envelope`. If the offering was withdrawn (or not found), the page
  says so. The page shows the version it loaded, and "Agree as listed"
  and "Ask" use that version. It shows:
  - title and summary through `recordText` (the offering hook point);
  - pictures: the thumbnail if the answer carried it, each full image on
    a tap through `readImage(shopPart(shopAddress, hash))`;
  - price, with the unit's label (`unitLabel`) for a product (ML-9). On
    a result card, an offering with variants says "from ₹X" (lowest
    variant amount); when `check.variant_ids` is not empty, the Hub
    reads those variants' amounts from the verified payload and shows
    the lowest of them, with "from" only if more than one matches. A
    quote-only or other non-fixed model shows the model's word, not an
    amount;
  - attributes by their labels (`attributeLabel`, `choiceLabel`); an
    unknown code, or a value whose type does not match the taxonomy, shows
    as "code: value" (SH-6, row :669);
  - variants: label, own attributes and amount; the variant choice of the
    tap panel;
  - links: relation code and a "Show" button that resolves the link on a
    tap (`resolveIntentLink`);
  - the deal terms through the tap panel;
  - "Agree as listed" (when `can_agree_as_listed` and the offering has no
    reserve hook) and "Ask". On a slot offering, "Ask" alone (task.md
    section 5).
- D5b adds "Link from my listing" here (D-D5-14).

### D-D5-8. Directory browse in the Directory tab (Q4 (a))

- A select above the search: "All my directories" (today's
  `directory.find`) or one source by its name.
- With one source: the search box becomes the `text` of a browse query,
  the filter panel appears, and the results list calls
  `sourceBrowse(source, query)` with `thumbnails: true`. A text search
  runs on the "Search" button or Enter only (no call on a key press); a
  filter tick or sort change runs one call per action (D-D5-12).
- A result shows the membership verdict with the existing
  `membershipLine` ([`directory.ts:58`](../../../../crates/roym_web/ui/src/screens/directory.ts#L58)),
  and "Open shop" and "Open".
- The filter panel and results list are the chunk's; the select is in
  the main script and loads the chunk on first use.

### D-D5-9. The two actions (SH-16)

- `renderAsListedTap` changes its input from `(hit, runId)` to
  `{ loadEnvelope, conversationAddress }`. The find hit passes
  `() => runEnvelope(runId, hit.record_id)`; a result or offering page
  passes the envelope it holds, with `payload.conversation_address` read
  from the verified payload (D-D5-5), never `shop_address`.
- The refusal at line 119 goes. With variants:
  - the panel draws one radio button per variant (label and amount),
    none chosen; each radio uses the variant's label in the reader's
    language when the offering has an author translation for it, else
    the original;
  - "Send" stays off until one is chosen; the price line shows the
    chosen variant's amount;
  - once a variant is chosen, the panel shows the scope as two lines:
    the offering title and the chosen label, never a joined string (so
    the Hub does not copy `VARIANT_JOIN`). Each line is in `shownLang`
    when the offering has an author translation for it; otherwise it is
    the original, with the same "machine version / original binds" note
    (`viaMt` / `as-listed-mt-warning`) the deal texts get;
  - `enquiry.set` sends `as_listed.variant`.
- The completeness checks of lines 129 to 138 move into one exported
  function, `tapTerms(payload)`, tested on its own.
- "Ask": `conversation.open` with `payload.conversation_address`, then
  `openTab("messages", { conversationId, preFill: { listingId,
  categories, description } })`. For a browse result or the offering
  page, both `conversationAddress` (`payload.conversation_address`) and
  `listingId` (`check.intent_id` / `payload.intent_id`) come from the
  verified payload (D-D5-5), never `shop_address`. The description is
  `t("ask-about", { title, variant })` in the reader's language. The
  find hit's existing "engage" button
  ([`directory.ts:457`](../../../../crates/roym_web/ui/src/screens/directory.ts#L457))
  calls the same helper.

### D-D5-10. Price and unit on a find hit (Q6 (a))

- `Row` and `MergedHit` gain `price: Option<HitPrice>` (`currency`,
  `model`, `amount_minor?`) and `unit: Option<String>`, from the verified
  payload, next to `shop_address`.
- The hit card shows "₹1,200 per piece" (the unit only for a product).

### D-D5-11. Hook points (ML-26, Q7 (a))

- Offering display: the offering page and each result card, through
  `recordText` with a card key `offering:<intent_id>`.
- Storefront display: the shop name stays as written (a name is not
  translated); the about text and section names go through `recordText`.
- Want display: not built (Q7 (a)).
- Tests follow the existing four-case shape (no engine, exact params,
  `unavailable`, Hindi labels) in `shop/hook_points.test.ts`.

### D-D5-12. The picture and contact rule (decision, not a question)

The shop doc's row "SH-14, early: on a tap" and the privacy row say the
Hub contacts another person's node only after a person's action. D5
follows it:

- Opening a shop is that action. The page then calls the owner's node
  (storefront and one browse page with `thumbnails: true`). Opening a
  section is another action.
- A directory browse asks the directory, not the owners, for thumbnails.
  A result whose thumbnail source is `shop` shows "Show photo" only when
  `thumb.data` is absent, `shop_address` and the payload's first image
  exist, and `check.thumb_ok` is true.
- On the shop page and single-directory browse, a text search runs on
  the "Search" button or Enter only, and a filter tick or sort change
  runs one call per action; never call on a key press.
- Full images and links load on a tap only.

### D-D5-13. The end of story 70 (decision, not a question)

task.md section 6, question 4, fixed the story: "Alice opens the shop,
filters by size, and taps 'Agree as listed' on size M". For that, test 2's
kurta must be complete. It gets: fixed price model (`fixed`), `tax
included`, payment method and currency payee, acceptance `instant`, "not
limited", instant cap 5, quote valid 1 hour, payment after the work, and
the three deal texts, as story 50 does. Extract story 50's as-listed
block steps in `hub-helpers.ts` into one shared helper used by both
stories, so story 70 does not copy story 50. Instant means no step for
Bob; the deal forms when Bob's node answers.

New test 5 (after test 4): Alice finds the kurta, taps "Open shop", sees
"Summer", ticks size M (the facet shows "M (1)"), opens the kurta, chooses
M, taps "Agree as listed", then "Send", and the thread shows the deal at
₹1,200. It reuses the waiting helper of story 50 for the cross-node
answer.

### D-D5-14. The owner's editor (D5b, Q8 (a))

- **Load a saved offering.** A row's "Edit" button calls `intent.get`,
  and `buildEditor` fills every field (`params.*`), the variant ids, the
  links, and the translations from the stored payload. A loaded variant
  row's code is fixed (locked on load); only a newly added row gets a
  derived code from its first label. Save sends the same ids. New file
  `listings/load.ts`; `listings.ts` grows by a few lines only.
- **Translation rows.** For each translation language of the offering,
  the editor shows one row each for the three deal texts, each service
  list item and each variant label. The refusal at
  [`editor.ts:420`](../../../../crates/roym_web/ui/src/listings/editor.ts#L420)
  (`listing-error-variants-translations`) goes. New file
  `listings/translation_rows.ts`.
- **Storefront translations.** The "Your shop" panel shows one row per
  translation for the about text and each section name, and keeps them on
  save (row :602).
- **"Link from my listing".** On another person's offering page: the
  button opens a small panel (choose one of my offerings, relation code,
  then "Save link"). It shows the relation and the target offering's
  title before it saves. It refuses an offering that already has
  `MAX_LINKS` (16) links with the node's own code (`links-too-many`). As a
  Hub rule (not a node rule), the list offers only the owner's draft and
  active offerings (`withdrawn` offerings are not offered); `links-too-many`
  is the one node refusal code. The Hub loads the
  chosen offering (as above), adds the link with the other person's shop
  address as hint, and saves. After the save, it says "Publish again to
  update directories" when the offering has a publication.

### D-D5-15. Close-out (D5b)

- roym-shop and roym-intents: every row names its tests on `main`; the
  Tasks line ticked; `status: done`; `living-docs-touched` filled.
- roym-agreements, roym-multilingual (`done` docs): one deviation each
  saying what D5 finished; story 70 added to the agreements demo list.
- roym-value-exchange: tick the M08D task and fix its words (N13); add
  story 70 to its demo list. Stays `draft`.
- roym-intent-matching: no change.
- The backlog rows of section 8.

## 6. Step-by-step changes

Each step builds, and its tests pass, before the next starts.

### 6.0 Step S0 — Start the branch

- Confirm `git merge-base --is-ancestor` shows #415 in `main` (merged at
  `03cc5a10`), and cut `feat/m08d-d5a-hub-shop` from `main`. Check every
  link of this plan; fix the line numbers that moved.
- Measure the "before" sizes: components and the Hub main script and
  Hindi catalog (`gzip -9`), from one `target/` folder.

### 6.1 Step S1 — `roym_core`: `intent_ids` and the two check fields

- D-D5-3 (including the `intent_ids` doc comment), D-D5-4. Update all
  test calls of `check_result` in
  `crates/roym_core/src/browse/tests/check_result.rs` and the
  `ResultCheck` literal in
  `apps/roymctl/src/commands/roym/browse/tests.rs:116`.
- Tests in `browse/tests/check.rs` and `browse/tests/check_result.rs`,
  plus a new `browse/tests/intent_ids.rs` (including the directory
  case).

### 6.2 Step S2 — `directory`: `directory.shop-browse`

- D-D5-2: `checked_page.rs`, the method, the table row, update
  `directory_browse_source.json`, add `directory_shop_browse.json`,
  contract count 39, parity 329 to 332 (`329` `intent_ids`, `330` one
  page, `331` more results than asked, `332` unreachable shop).
- `mise run build:roym`, then parity.

### 6.3 Step S3 — `roym_federated_query`: price and unit on a hit (Q6)

- D-D5-10, update `directory_find_with_hits.json` (and `roymctl roym
  find --json`), and tests in `merge.rs` tests.

### 6.4 Step S4 — Hub: the tap panel, "Ask" and the hit card

- D-D5-9, D-D5-10 on the hit card, "Open shop" and "Open" buttons (they
  open the `shop` tab; until S5 the tab shows a placeholder only in
  tests). `RequestPreFill.description`.
- Measure the Hub main script and Hindi catalog (`gzip -9`) after S4 and
  record the numbers in the PR. If the English messages for the chunk
  alone are over about 2 KB, tell the owner now (review P11).

### 6.5 Step S5 — Hub: the shop chunk

- D-D5-1, D-D5-5, D-D5-6, D-D5-7, D-D5-11, D-D5-12.

### 6.6 Step S6 — Hub: directory browse

- D-D5-8.
- Measure the Hub main script, shop chunk and Hindi catalog (`gzip -9`)
  after S6 and record the numbers in the PR.

### 6.7 Step S7 — Story 70, sizes, D5a docs

- D-D5-13. `mise run demo`. Measure sizes (section 7.4) and record the
  S4, S6 and S7 numbers in the PR. Update the shop and intents rows for
  D5a's tests. Open D5a's PR.

### 6.8 Step S8 — D5b: load a saved offering

- Branch `feat/m08d-d5b-editor-close-out` from `main` after D5a merges.
  D-D5-14, first part. A story 70 step: Bob edits the kurta's summary and
  the variant ids stay the same.

### 6.9 Step S9 — D5b: translation rows

- D-D5-14, the rows. Hindi texts.

### 6.10 Step S10 — D5b: "Link from my listing"

- D-D5-14, last part.

### 6.11 Step S11 — D5b: close-out

- D-D5-15, section 9, the backlog, sizes, `mise run verify`.

### 6.12 Each new refusal code and its tests

| Code | Where | Test |
| --- | --- | --- |
| `browse-query` with `field = "intent_ids"` | `check()` | `intent_ids.rs` `too_many_ids_are_refused`, `a_bad_id_is_refused`, `a_repeated_id_is_refused` |
| `shop-answer-too-large`, `reason = "results"` | `directory.shop-browse` | parity 331; `contract_shop_browse.rs` `more_results_than_asked_are_refused` |

`shop-unreachable` and `shop-answer-too-large` (bytes) are existing codes.

## 7. Tests

### 7.1 New tests, by criterion

- **SH-11** (`intent_ids`): `browse/tests/intent_ids.rs`:
  `only_the_listed_ids_are_read`, `facets_count_only_the_listed_ids`,
  `an_id_outside_the_list_does_not_match`,
  `a_directory_browse_reads_only_the_listed_ids`, the three refusals above.
  Parity 329 (`intent_ids` at shop and directory, the same answer in both
  builds).
- **SH-14** (check fields): `check_result.rs`
  `the_check_names_the_issuer`, `can_agree_as_listed_follows_the_payload`.
- **SH-14, SH-17** (`directory.shop-browse`): new
  `crates/roym_web/tests/method_contract/contract_shop_browse.rs` (not
  `contract_storefront.rs`, which is 796 lines):
  `checks_each_result_of_a_shop_page`,
  `a_result_from_another_owner_is_named_by_its_issuer`,
  `more_results_than_asked_are_refused`,
  `an_unreachable_shop_answers_shop_unreachable`. Parity 330 to 332 (`330`
  one page, `331` more results than asked, `332` unreachable shop). Two
  nodes: `roym_browse_e2e.rs`
  `shop_browse_reads_a_collection_with_intent_ids` (the answer fits the
  Hub route).
- **SH-15 (Hub)**: vitest, new files:
  - `shop/browse_client.test.ts`: `shownResults` hides a failed check, a
    non-matching result, another issuer and another shop, and counts them;
    with `thumb_ok` false, lists the result with no picture and no "Show
    photo" button; uses `check.intent_id` as identity and drops and counts
    a repeated id; always uses `image/jpeg` for the inline data URL.
  - `screens/shop.test.ts`: storefront with sections; no storefront;
    `a_section_longer_than_one_page_asks_for_more`;
    `an_id_on_the_next_page_is_not_counted_as_missing`; a missing id line;
    `an_empty_truncated_answer_does_not_say_no_match`; a section opens on
    a tap only; `a_size_filter_shows_the_matching_variant_price`;
    `typing_in_the_search_box_makes_no_call_until_search_is_pressed`.
  - `shop/filter_panel.test.ts`: facets drawn with counts;
    `a_truncated_facet_count_is_marked`; a tick builds the right
    `attributes` filter; price needs a currency; "More" sends the cursor;
    `typing_in_the_search_box_makes_no_call_until_search_is_pressed`.
  - `shop/offering_page.test.ts`:
    `a_page_opened_with_an_id_loads_the_current_version`,
    `a_page_opened_with_an_envelope_makes_no_resolve_call`,
    `a_withdrawn_offering_says_so`, labels, unknown code, wrongly typed
    value (row :669), unit label, variants, images on a tap, links on a
    tap.
  - `screens/directory_browse.test.ts`: the "Search in" select, a source
    browse with membership lines,
    `typing_in_the_search_box_makes_no_call_until_search_is_pressed`.
- **SH-16**: `as_listed_tap.test.ts` (extend):
  `a_variant_offering_needs_a_choice_before_send`,
  `the_tap_names_the_chosen_variant`, `the_price_line_follows_the_choice`,
  `a_hindi_reader_of_an_english_variant_offering_sees_the_original_label_with_the_note`,
  `an_authored_hindi_label_is_shown_in_hindi_and_is_not_marked_machine`;
  `tapTerms` cases; `shop/actions.test.ts`:
  `ask_fills_the_description_with_title_and_variant`, a result's "Ask"
  opens `payload.conversation_address` rather than `shop_address`,
  `a_slot_offering_shows_ask_alone`. `messages.test.ts`: the description
  prefill (one case).
- **AG-44, VX-54 (M08D parts)**: the SH-16 tests, and story 70 test 5.
- **ML-26**: `shop/hook_points.test.ts` (four cases for each of the two
  hook points); `hindi-screens.test.ts` ("the shop page, in Hindi").
- **ML-9**: `offering_page.test.ts` and `directory.test.ts`
  (`a_hit_shows_price_and_unit`).
- **D5b**: `listings/load.test.ts` (`an_edit_keeps_the_variant_ids`,
  `an_edit_keeps_the_links`, `an_unchanged_load_and_save_signs_the_same_payload`,
  `editing_a_loaded_variant_label_keeps_its_id`);
  `listings/translation_rows.test.ts` (one row per language for each
  text; the node's `deal-terms-languages` refusal no longer happens with
  the form's output); storefront editor test (rows shown, kept on save);
  `offering_page.test.ts`
  `link_from_my_listing_saves_the_link_with_the_hint`, plus tests for the
  confirmation panel (relation and target title), `MAX_LINKS` (16)
  refusal (`links-too-many`), `offers_only_draft_and_active_own_offerings`,
  and "Publish again to update directories" notice.

### 7.2 Runs and proofs

- `cargo nextest run -p syneroym-roym-core browse`,
  `-p syneroym-roym-directory`, `-p syneroym-roym-federated-query`.
- `mise run build:roym`, then the parity binary.
- `mise run test:roym-ui` (954 tests in 92 files before D5).
- `mise run demo` (story 70), then `mise run verify` in the background.

### 7.3 Size risks (files)

| File | Lines now | Plan |
| --- | --- | --- |
| `screens/listings.ts` | 771 | D5b code goes to `listings/load.ts` and `listings/translation_rows.ts`; `listings.ts` gets the "Edit" button only. |
| `screens/messages.ts` | 1,253 | Only the description prefill, about 3 lines. |
| `screens/directory.ts` | 569 | The "Search in" select and two buttons, about 60 lines; the browse view is in the chunk. |
| `listings/editor.ts` | 509 | The refusal goes; rows live in a new file. |
| `screens/as_listed_tap.ts` | 253 | Grows to about 320 with the variant choice. |
| `browse_ops.rs` (directory) | 429 | Shrinks: the page check moves to `checked_page.rs`. |
| `contract_storefront.rs` | 796 | Not touched. |
| `directory.test.ts` | 566 | New tests go to `directory_browse.test.ts`. |
| `messages.test.ts` | 1,201 | One case only. |

### 7.4 Component and Hub size

- Components: `roym_core` change touches `catalog`, `directory` and
  `roymctl`; `roym_federated_query` touches `directory`. No new record
  code, so the limit is +40 KB each. Expected: a few KB.
- Hub: main script +5 KB for D5 in total; the shop chunk at most 12 KB
  (Q9); Hindi catalog +1 KB per PR. Measure main script and Hindi catalog
  after S4 (tell the owner then if chunk English messages alone exceed
  about 2 KB) and after S6, as well as S7, and record all numbers in the
  PR and the final table in task.md section 1.

### 7.5 Hindi text

About 45 new message ids in D5a and 15 in D5b, each in `en.ftl` and
`hi.ftl`. The as-listed messages that carry legal weight do not change;
only "Choose a kind first" is new near them. The owner reads the new
Hindi lines before D5a merges, as in earlier slices.

### 7.6 How D5 avoids the kinds of findings in earlier reviews

- **A second copy of a rule.** No TS evaluator, no TS completeness test:
  both come from Rust through the check (D-D5-2, D-D5-4).
- **A field trusted from a wrapper.** The Hub reads display fields only
  from a verified envelope (D-D5-5), and compares the issuer and the shop
  address (D-D5-1).
- **An unbounded call.** Each section is one call with at most 32 ids;
  each page at most 20 results; the answer is capped at 800 KiB on the
  node.
- **A screen that calls a stranger by itself.** D-D5-12.
- **A test that passes by accident.** Each `shownResults` case uses an
  answer where only the tested field is wrong.

## 8. Deferred backlog

D5 closes, and moves to "Recently resolved":

| Row | What closes it |
| --- | --- |
| :574 The Hub shows no other person's product unit | D-D5-7, D-D5-10 |
| :588 Hook points (offering and storefront parts) | D-D5-11; the row keeps opinions (M08G) and, with Q7 (a), wants (M08F) |
| :596 A Hub user cannot agree as listed to a variant offering | D-D5-9 |
| :597 The listing form does not load a saved offering | D-D5-14 |
| :600 A collection can name a withdrawn offering | D-D5-6 (the page skips and counts it); the record still keeps the id, which is by design |
| :601 A Hub user cannot link to another person's offering | D-D5-14 |
| :602 The shop panel cannot show translations | D-D5-14 |
| :669 A wrongly typed attribute value | D-D5-7 |
| :710 As-listed texts, service lists and variant labels have no translation rows | D-D5-14 |

D5 changes but keeps:

- :711 (the pickup trigger stays, as task.md section 7 says).
- :739 More demo stories: story 70 is finished; the row lists the rest.

D5 adds:

- A shop page shows at most 50 offerings with no filter, and a text
  search (plus area, range and free-text attribute filters) in a shop of
  more than 50 offerings reads 50 rows only (N5), if the owner wants a
  cursor past `SHOP_READ_LIMIT` later. Target TBD.
- A tab switch loses the shop's filter state, as the Directory tab does
  today, if the owner wants filter state kept across tab switches later.
  Target TBD.
- With Q7 (a): the want display hook point, M08F (inside row :588).

Not touched: :587 and :715 (TBD by the owner's answers), :673
(`directory.search` byte cap, TBD).

## 9. Living docs and the change docs at close-out

- `docs/roym-integrated-experience-spec.md`: rows 244 to 246 (N11): the
  shop page, filter panel, sections and related listings, and translated
  storefront texts move from "Excluded" to the scenario and acceptance
  columns; the intents doc's close-out items.
- `docs/system-requirements-spec.md`: the browse and shop requirements
  are met in the Hub; the Open list (line 711) unchanged unless a row
  there names the shop page.
- `docs/system-architecture.md`: line 923 (the catalogue paragraph) adds
  the `intent_ids` field and `directory.shop-browse`; the intents doc's
  close-out items.
- `docs/developer-guide.md`: lines 1845 to 1847 gain `intent_ids`,
  `directory.shop-browse` and the two check fields; the error table rows
  at 1976 and 1980; the Hub's shop chunk in the Hub section.
- `docs/TERMINOLOGY.md`: shop page, offering page, collection (if not
  there), and the intents doc's items.
- `docs/demo/demo.md`: story 70's new steps.
- `docs/planning/traceability-matrix.md`: the change-doc rows.
- `docs/planning/roadmap.md`: row `M08D` (line 66) moves from `planning` to
  `done` (or in the milestone close-out slice).
- `docs/planning/milestones/M08-overview.md`: the `Progress` line (line
  38) marks M08D done (or in the milestone close-out slice).
- `AGENTS.md`: the `catalog`/`directory` summary names
  `directory.shop-browse` as a local method.
- task.md: the D5 result paragraph and the size tables.

## 10. Exit criteria

- Every criterion in section 3.1 names a test that passes on `main`.
- Story 70 runs to the deal at ₹1,200 on size M, in `mise run demo` and in
  `npm test` of the e2e suite.
- `mise run verify` passes with no `--skip`.
- Component sizes within +40 KB; Hub sizes within Q9's limits, or the
  owner accepted the excess.
- roym-shop and roym-intents are `status: done` and pass
  `cargo xtask check-change-docs`.
- The backlog matches section 8.
- The owner read the new Hindi lines.

## 11. What D5 does not do

- Choose a slot before "Agree as listed" (task.md section 6, question 1).
- New as-listed kinds: per hour, per unit, by quote, before tax, at the
  receiver's address (question 2).
- Browse across many directories at once (M08F).
- Publish wants, or show a want to another person (M08F).
- A cursor past the shop's read limit of 50.
- A shop page for a visitor who has no node; video; stock counts; carts.
- A byte cap on `directory.search` (backlog row :673).
- Ranking by reputation (M08G).
