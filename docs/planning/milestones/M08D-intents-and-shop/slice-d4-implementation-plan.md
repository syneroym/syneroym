# M08D slice D4 — Browse query: implementation plan

*Reader: the developer (or AI) who builds slice D4, and the project owner,
who answers the questions in section 2.1. You do not have the planning
conversation. This plan is meant to stand alone.*

**Status: plan written, 2026-12-04, by Claude Opus 5.5 (Claude Code). The
owner has not answered section 2.1 yet.**

**Base.** Every link was checked on branch `feat/m08d-d3b2-storefront-hub`
at `3ff13916` (2026-12-04). Its Rust code is the same as `main` at
`f6e5c459` (D3b1, PR #412); the branch adds only the Hub, story 70 and docs
(D3b2, PR #413). Links are relative to this folder. Step S0 checks the links
again when the code branch is cut.

**Dependencies.** [task.md](task.md), section 4: D4 comes after D3b, and
nothing runs beside it. D1, D2 and D3a are "Merged". D3b1 (#412) is merged.
D3b2 (#413) is open and in review when this plan is written. D4 needs no
Hub code from D3b2, but the code branch is cut from `main` after #413 merges
(step S0), so the two slices never share a branch. The owner asked for this
plan to be written on the D3b2 branch.

**Size and PRs.** task.md sizes D4 as L. Checked against the code, it is
about 1,450 lines of production code (`roym_core` 620, `catalog` 150,
`directory` 420, `roymctl` 260) and about 1,700 lines of tests. That is a
little less than D3b (about 1,700 and 1,600). Q8 asks whether to split it
in two PRs as D3b was.

## 0. Read first, and the rules

- `AGENTS.md`. The rules this slice touches most:
  - `mise run verify` before you finish (background job, about 20 minutes,
    no `--skip` in the final run).
  - No planning ids in code, comments, test names or `.wit`, `.toml`,
    `.json`, `.ftl` files: no "M08D", "D4", "SH-13", "IN-15", "Q3",
    "D-D4-2" or review ids. ADR numbers are allowed.
  - Comments never cite size rules.
  - **File size.** Production files at most 800 lines. New test `.rs` files
    at most 800 lines. Files on `xtask/oversized-test-files.txt` may not
    grow. `contract_storefront.rs` is 796 lines and the parity
    `directory.rs` is on the list at 981, so D4's tests go to new files
    (section 7.3).
  - **Function size.** `clippy::too_many_lines` at 100. Add no suppression.
  - **Module layout.** `foo.rs` beside `foo/`, never `mod.rs` in `src/`.
  - **Ports.** Two-node tests use the shared harness
    (`crates/substrate/tests/common`), never a port literal.
  - **Look for an existing helper before writing a new one.** D4 has three
    places where this matters: the bounded outbound call (three copies
    today, D4 would add a fourth, step S6 makes one), the area match (the
    directory has it per index row, the shop needs it per offering, step S1
    moves it to `roym_core`), and `index_text` (step S1 moves it to
    `roym_core`, so both services build the same text).
  - The import clean-up pass, the deferred backlog, the living-docs
    close-out, the demo close-out and the ratchet updates.
  - Every `roym_*` crate change needs `mise run build:roym` before you
    trust a parity run ([task.md](task.md), section 1).
  - Keep the shell's working folder at the repository root. A `cd` into
    `crates/` makes a stray `crates/.claude` folder that breaks `cargo`.
  - Do not commit on `main`.
- [task.md](task.md): section 3 (D4), section 1 (component size limit,
  the shared part W5), section 4 (order), section 5 (the matching change
  reuses this query), section 7 (backlog rows).
- The shop change: [roym-shop](../../changes/roym-shop/change.md). It owns
  SH-4, SH-11 to SH-15 and SH-17, "Browse query", "Variants" (the price rule
  for variants) and "Directory storage". Its `## Deviations` section wins
  over its main text.
- The intents change: [roym-intents](../../changes/roym-intents/change.md).
  **task.md names only roym-shop for D4, but the intents change owns the
  bounds of every method in `catalog`'s admit table** (IN-14, IN-15, "The
  admit table of `catalog`", which already has a `shop.browse` row), the
  names table, IN-6 (`kind: want` answers an empty page) and IN-17 (schema
  versions). Its Tasks list has "D4: `shop.browse` added to the table,
  inside IN-15's bounds". So the rows about those parts go there.
- The matching change:
  [roym-intent-matching](../../changes/roym-intent-matching/change.md),
  IM-3: its hard filters reuse this query shape in M08F. D4 does not build
  anything for it, but the query type must not block it (section 5,
  D-D4-1).
- The D3b plan ([slice-d3b-implementation-plan.md](slice-d3b-implementation-plan.md))
  for the layout, and all review files. Section 7.6 says how this plan
  avoids the kinds of findings they hold.

### Terms used in this plan

- **Browse query:** one query shape for listing offerings: a category (and
  its sub-categories), attribute filters, a price range in one currency, an
  area, a text, the kind, a sort order, a page size and a cursor.
- **Category group:** a category with no parent in the taxonomy, such as
  `clothing`. Its **children** are the categories whose parent it is, such
  as `kurta`. The taxonomy has two levels only.
- **Projection (browse item):** the small part of an offering that the
  browse filters read: id, issue time, categories, price, attributes,
  variants, areas and the first thumbnail hash. Both services build it from
  the signed payload with one function.
- **Evaluator:** the one pure function that says whether a projection
  matches a query, and which variants match.
- **Facet:** a count of the offerings that match, per value of one
  attribute, or per sub-category. A client shows facets as filter choices
  with numbers.
- **Scan limit:** the most offerings one call reads before it stops. When a
  call stops early, its answer says `truncated: true`, and the results and
  facets cover only what it read.
- **Cursor:** an opaque text in an answer that the client sends back to get
  the next page.
- **Byte cut:** a page ends before the result that would make the answer
  pass 768 KiB of JSON. The cursor then points at that result.
- **Shop address:** the routing id of a person's `catalog` service (IN-16).
- **Source (directory source):** a directory that this node reads from, by
  its DID.

## 1. What D4 does, in one paragraph

After D4, any node can ask a person's shop, or a directory, "which
offerings match this filter?" with one query shape (W5). On the owner's
node, a new wire method on `catalog`, `shop.browse`, scans the owner's
current active offerings (at most 500 per call), filters them with one
evaluator, sorts them, and answers a page of signed offerings with facets.
At a directory, a new wire method, `directory.browse`, runs the same query
over the offerings published to it: price columns in the search index
narrow the scan in SQL, and the same evaluator does the rest. A category
group now finds its children, in `directory.browse` and in
`directory.search`. A directory now also stores one thumbnail per
offering, which the publisher sends with the offering, so a browse result
can carry the picture when the owner's node is offline. The buyer's node
reaches a shop with `directory.shop-call` (which now accepts
`shop.browse`) and a directory with a new local method,
`directory.browse-source`. `roymctl roym browse` prints the same answers
with no Hub code. The Hub does not change: D5 builds the shop page and the
filter panel on this.

## How this is shown to an end user

An end user sees nothing new in the Hub in D4. D5 adds the shop page and
the filter panel that use this query. The one change a Hub user can notice:
a directory search for a category group (for example "Clothing") now also
finds offerings in its sub-categories (for example "Kurta"), but the Hub
today lets a person pick only a sub-category, so this shows only through
`roymctl` or a later Hub.

How a developer can see it work:

- `cargo nextest run -p syneroym-roym-core browse`: the query checks, the
  evaluator (category children, attributes, variant prices), facets, sort,
  cursor and byte cut.
- `cargo nextest run -p syneroym-substrate --test roym_browse_e2e`: node B
  browses node A's shop through its own node, then stops node A and browses
  the directory, which still answers with the thumbnail.
- `roymctl roym browse --shop <shop-address> --category clothing --attr
  fabric=cotton --currency INR --max 50000 --sort price-asc` prints the
  results, the matching variants, the facets and the next cursor. With Q7
  (a), story 70 runs this command (`mise run demo`).

## 2. Points for the owner

### 2.1 Questions

Each question has options and a recommendation. A decision that a change
doc or task.md already records is not asked again (section 5 lists the ones
this plan follows).

#### Q1. A price filter and offerings in another currency (shop change, open question 1)

The shop change's open question 1 has a recommendation but no owner
answer.

- (a) A price filter names one currency. An offering in another currency
  does not match. The answer has `skipped_currency`: how many offerings
  matched every other filter but had a price in another currency. No
  conversion.
- (b) The same, with no count.
- (c) Convert with a rate table.
- **Recommendation: (a).** It is the change doc's own recommendation. The
  count lets a client say "3 more offerings in USD" instead of "no
  results". (c) needs a trusted rate source, which Roym does not have. An
  offering with no amount (price on request) never matches a price filter
  and is not counted as skipped.

#### Q2. Text at the owner's node

SH-12 says: "On the owner's node, `text` is a substring test over the title
and the summary". The directory uses the data layer's text index, which
folds case and script ("ram" finds "राम").

- (a) As SH-12 says: a lowercase substring test in the guest, over the
  title, the summary and each translation's title and summary. No schema
  change in `catalog`.
- (b) Give `catalog`'s `intents` collection a text index (`text_fields`)
  with the same text the directory builds. The same query then finds the
  same offerings at both places. `catalog` bumps to 11, every `intent.set`
  writes one more index row, and rows saved before the bump have no text
  until they are saved again.
- **Recommendation: (a).** A shop has few offerings, and the scan reads
  them anyway, so the substring test costs nothing more. (b) adds a schema
  bump and a write cost to every save for a small gain. The difference
  (a Latin search does not find a Devanagari title at the shop) goes to the
  backlog with the trigger "a person searches one shop in another script".

#### Q3. Sort and paging at a directory with many matches

The data layer has no sort: `query` returns rows in id order, and `$search`
gives no rank. So the directory reads candidates in id order up to a limit,
then sorts them in the guest. `directory.search` does this today with a
limit of 200 distinct offerings
([search_ops.rs:225](../../../../crates/roym_directory/src/app/search_ops.rs#L225)).

- (a) The same: read at most 200 distinct offerings that pass the SQL part
  of the filter, then filter, sort and page in the guest. When the read
  stopped early, `truncated: true`, and the client asks the person to
  narrow the filter. A backlog row to M08F (the exchange needs a sorted
  index anyway).
- (b) Sort in SQL through the data layer's `aggregate` (`$sort`,
  `$limit`). It needs a `$group` stage, and its `$match` cannot use
  `$search`, so text queries would still need (a). Two code paths.
- **Recommendation: (a).** One path, the same limit and memory as
  `directory.search` today. Price filters in SQL (D-D4-5) keep the 200
  focused. "Newest first" over a directory with more than 200 matches is
  then "newest among 200 in id order". That is the main limit of D4 and the
  answer says so.

#### Q4. Thumbnails in a browse answer

SH-4: a directory stores one thumbnail per offering. SH-14: a result
carries "its thumbnail hash and source".

- (a) A query field `thumbnails: true` asks for the picture bytes inline.
  Both places honour it: the directory from its stored copy, the shop from
  its own image store. The bytes count in the 768 KiB cut. Without it, a
  result carries only `{ hash, source }`, and the client reads the picture
  later (from the shop with `shop.image`, or inline in a later call).
- (b) The directory always sends its stored thumbnail; the shop never does.
- (c) A separate read method for directory thumbnails.
- **Recommendation: (a).** One query shape at both places (SH-11). A
  client that shows only text pays nothing. (b) makes every page bigger and
  makes the two places differ. (c) adds a fourth wire method on the
  directory.

#### Q5. Facets: what does a count mean?

SH-13 says "counts per attribute value and per sub-category for the
current filters".

- (a) **Each facet ignores its own filter.** The count for `size = L` is
  the number of matching offerings if the person picked `L` instead of the
  size they picked. Filters on other attributes, price, area, text and
  category still apply. This is how most shops show filters: a person who
  picked `M` still sees how many `L` there are.
- (b) Every facet counts within the current results. After picking `M`,
  the size facet shows only `M`.
- **Recommendation: (a).** With (b), a person must remove a filter to see
  the other choices. The cost is small: attribute filters run in the guest
  over the read set anyway (D-D4-5). The sub-category facet follows the
  same rule: it ignores a sub-category the person picked and counts the
  children of the group.

#### Q6. The first limits

| Limit | Value | Why |
| --- | --- | --- |
| page size | 1 to 50, default 20 | 50 is the intents doc's row for `shop.browse` |
| answer size | 768 KiB of JSON (786,432 bytes) | the change docs; fits the Hub's 1 MiB route |
| `shop-call` cap for `shop.browse` | 800 KiB (819,200 bytes) | the cap is on the raw JSON-RPC answer, which adds a frame around the 768 KiB |
| shop scan limit | 500 offerings, read 50 rows per page | a shop has no offering limit; 500 payloads parse in well under the 5 s call limit |
| directory read limit | 200 distinct offerings | the same as `directory.search` (Q3) |
| attribute filters | at most 16; `in` at most 32 values | the same as `MAX_ATTRIBUTES` (16) and `MAX_VARIANTS` (32) |
| text | at most 256 bytes | `MAX_QUERY_TEXT_LEN`, as `directory.search` |
| cursor | at most 160 bytes | a sort, a number and an intent id |
| price bounds | 0 to 10^15 | `MAX_DECLARED_VALUE_MINOR` |
| facets | at most 16 attributes × 32 values; at most 32 categories | so the facets stay a few KiB |
| stored thumbnail | at most 32,768 bytes | `MAX_THUMB_BYTES` |

- (a) As written.
- (b) Other values (say which).
- **Recommendation: (a).** Every value is an existing limit or follows from
  one.

#### Q7. Demo: does D4 add a story step?

task.md says "Demo: none (D5 shows it in the Hub)". AGENTS.md's demo rule
says a new command is something a viewer can see.

- (a) One terminal step in story 70: after Bob's shop is set up, Alice's
  node runs `roymctl roym browse --shop "$BOB_SHOP_ADDR" --category
  clothing` and the story checks that the kurta and its facets print. D5
  then adds the Hub steps.
- (b) `- none: D5 shows browse in the Hub`, as task.md says.
- **Recommendation: (a).** It is one step in a story that already has the
  shop and the address, and it shows the command the slice adds. (b) leaves
  `roymctl roym browse` with no demo for one slice.

#### Q8. One PR or two?

- (a) Two PRs. **D4a**: the query, the evaluator, `shop.browse`,
  `directory.shop-call` for it, and `roymctl roym browse --shop` (steps S1
  to S5). **D4b**: the directory side, the thumbnail, `directory.browse`,
  `directory.browse-source`, `roymctl roym browse --directory`, story 70
  and the docs (steps S6 to S11).
- (b) One PR.
- **Recommendation: (a).** The owner chose two PRs for D3b, which was a
  little larger, because review is easier. D4a works alone: a shop can be
  browsed before the directory can.

### 2.2 Points found while reading

1. **`catalog` has two admit rows today.** `WIRE_REACHABLE` holds
   `shop.image` and `shop.resolve`
   ([api.rs:34](../../../../crates/roym_catalog/src/api.rs#L34)). Adding
   `shop.browse` is one row. The off-node probe reads the table itself
   ([contract.rs:197](../../../../crates/roym_web/tests/method_contract/contract.rs#L197)),
   so it covers the new row. The count asserts `table.len() == 21`
   ([contract.rs:53](../../../../crates/roym_web/tests/method_contract/contract.rs#L53))
   becomes 22, and `table.len() == 36`
   ([contract.rs:100](../../../../crates/roym_web/tests/method_contract/contract.rs#L100))
   becomes 38 (`directory.browse`, `directory.browse-source`).
2. **The two-node probe lists methods by hand.**
   `a_stranger_reaches_only_the_shop_reads`
   ([roym_shop_e2e.rs:243](../../../../crates/substrate/tests/roym_shop_e2e.rs#L243))
   must also check `shop.browse`.
3. **The `shop-call` cap is on the raw answer.** `shop_call` compares
   `raw.len()` with the cap
   ([shop_call.rs:62](../../../../crates/roym_directory/src/app/shop_call.rs#L62)),
   and `raw` is the JSON-RPC answer with its frame. A page cut at exactly
   768 KiB of output would then be refused. So the call cap for
   `shop.browse` is 800 KiB (Q6), and the page cut stays 768 KiB as the
   docs say.
4. **The data layer has no sort and no rank.** `query` returns rows in id
   order; `$search` filters but does not rank
   ([text_match.rs:19](../../../../crates/data_db/src/text_match.rs#L19)).
   So `relevance` sorts as `newest` at the directory too, not only at the
   shop (a deviation, section 2.3), and the sort happens in the guest (Q3).
5. **`$search` must not be inside `$or`, but may sit beside one.** `$or`
   compiles its parts with `is_conjunct = false`
   ([filter.rs:163](../../../../crates/data_db/src/filter.rs#L163)), which
   refuses `$search` there. A category group becomes one `$or` of
   `$regex` clauses inside the top `$and`, next to the `$search` clause.
   `$regex` compiles to `LIKE '%…%'`
   ([filter.rs:335](../../../../crates/data_db/src/filter.rs#L335)); the
   stored `|code|` tokens keep the match exact
   ([directory.rs:239](../../../../crates/roym_core/src/directory.rs#L239)).
6. **The taxonomy has no children helper in Rust.** `Taxonomy` has only
   `attribute(code)`
   ([taxonomy.rs:96](../../../../crates/roym_core/src/taxonomy.rs#L96)).
   The parent rule ("a child also has its group's attributes") is only in
   the Hub (`attributesFor`,
   [taxonomy.ts:104](../../../../crates/roym_web/ui/src/taxonomy/taxonomy.ts#L104)).
   The D3a deviation says "The Rust parent rule comes with D4's facets".
   The base taxonomy has 105 categories, 14 groups, at most 11 children in
   a group, and 6 attributes.
7. **`Pages` always reads 500 rows.** `PAGE_SIZE = 500`
   ([paging.rs:17](../../../../crates/roym_core/src/paging.rs#L17)). A page
   of 500 intent rows with envelopes of up to 64 KiB can hold 32 MB in
   guest memory. `shop.browse` reads 50 rows per page, through a new
   `Pages::with_page_size`.
8. **The bounded outbound call has three copies.** `probe_info`
   ([client_sources.rs:85](../../../../crates/roym_directory/src/app/client_sources.rs#L85)),
   `publish_to_source`
   ([client_sources.rs:275](../../../../crates/roym_directory/src/app/client_sources.rs#L275))
   and `shop_call`
   ([shop_call.rs:29](../../../../crates/roym_directory/src/app/shop_call.rs#L29))
   each build the same `host.call(CallTarget::Service(..), interface,
   "invoke", [frame], CallOptions { .. })`. `directory.browse-source` would
   be the fourth. Step S6 makes one helper first.
9. **The publisher can read the thumbnail in one call.** `intent.image-get`
   ([image_ops.rs:403](../../../../crates/roym_catalog/src/app/image_ops.rs#L403))
   reads up to `READ_PART_BYTES` (262,144) per part, and a thumbnail is at
   most `MAX_THUMB_BYTES` (32,768)
   ([image.rs:22](../../../../crates/roym_core/src/image.rs#L22)). The
   thumbnail hash is not in `IntentGetOutput`
   ([method/catalog.rs:16](../../../../crates/roym_core/src/method/catalog.rs#L16)),
   so `publish_to_source` reads it from the payload it already holds.
10. **The area match is per index row today.** `refine_by_offering`
    ([search_ops.rs:378](../../../../crates/roym_directory/src/app/search_ops.rs#L378))
    computes `AreaMatch` for a row with one area. The shop needs the best
    match over an offering's list of areas. Step S1 moves the rule to
    `roym_core::browse::area_match(query, areas)`, and the directory calls
    it with one area.
11. **A search by a category group finds nothing today.** Backlog row
    ([deferred-backlog.md:610](../../deferred-backlog.md)): each category
    is matched exactly. Fixing it in `directory.search` changes that
    method's answers (section 4).
12. **One directory only.** The federated query library runs only
    `directory.search` ([deferred-backlog.md:632](../../deferred-backlog.md),
    M08F). SH-13 asks for one directory, so D4 adds a call to one named
    source, not a federated browse.
13. **A living doc is already wrong.**
    [system-architecture.md:1159](../../../system-architecture.md) says
    "`transaction` and `catalog` cannot be called by another node". That is
    false since D2 (`shop.image`). D4 fixes it with the other living-doc
    lines (section 9).
14. **`shop_call`'s refusal of an unknown method answers `-32602`**
    ([shop_call.rs:31](../../../../crates/roym_directory/src/app/shop_call.rs#L31)).
    No change; the new entry in `SHOP_CALL_METHODS` is the whole buyer-side
    change for `shop.browse`.

### 2.3 Deviations written at close-out

The rows below differ from the change docs. Each is written in the
`## Deviations` section of the doc that owns it, in a block "Written when
the D4 plan was written (2026-12-04)", **when the owner has answered
section 2.1** (the answers change some rows). This plan does not write them
now, because the shop and intents change docs hold uncommitted edits of the
owner's at the time of writing.

- [roym-shop](../../changes/roym-shop/change.md):
  - SH-11: the exact query type and its bounds (D-D4-1, Q6).
  - SH-12: the text test (Q2); the scan limit 500.
  - SH-13: `relevance` sorts as `newest` at the directory too (point 4);
    attributes are tested in the guest, not in SQL columns, because facets
    of kind (a) need the rows an attribute filter drops (Q5, D-D4-5); the
    read limit of 200 and `truncated` (Q3); facets only for choice and
    yes-no attributes.
  - SH-14: a result is the signed envelope at both places (not a
    projection), plus `variant_ids` and `thumb { hash, source, data? }`
    (Q4).
  - SH-4: the thumbnail in `PublishInput`; checked against the first
    image's `thumb_hash` and 32,768 bytes; not in the directory's backup.
  - SH-17: `shop.browse` cap 800 KiB (point 3).
  - New: `directory.browse-source`, the local method that calls one source.
  - Open question 1 answered (Q1).
- [roym-intents](../../changes/roym-intents/change.md): IN-15 for
  `shop.browse` (the scan limit; no `ensure_*`; a node with no `intents`
  collection answers an empty page); IN-17's bump (`directory` 10); the
  names table gains `directory.browse` and `directory.browse-source`.

## 3. What D4 meets

### 3.1 Criteria

| Criterion | Owner doc | Part | How D4 meets it |
| --- | --- | --- | --- |
| SH-4 | shop | all | `PublishInput.thumbnail`; the directory checks it and stores it in `thumbnails`; a browse result with `thumbnails: true` carries it. |
| SH-11 | shop | all | `roym_core::browse::BrowseQuery` and its checks (D-D4-1). |
| SH-12 | shop | all | `shop.browse` on `catalog` (D-D4-4). |
| SH-13 | shop | one directory | `directory.browse` with price columns, the evaluator and facets (D-D4-5). Many directories is M08F. |
| SH-14 | shop | all | `BrowseResult` carries the envelope, `variant_ids` and `thumb`; `roymctl` verifies each envelope. |
| SH-15 | shop | `roymctl` | `roymctl roym browse` and its tests. The Hub part is D5. |
| SH-17 | shop | `shop.browse` | `SHOP_CALL_METHODS` gains `("shop.browse", 819_200)`. |
| IN-6 | intents | `shop.browse` | `kind: want` answers an empty page. |
| IN-14, IN-15 | intents | `shop.browse` | The admit row; the bounds of D-D4-4; the probe tests. |
| IN-17 | intents | D4's bump | `directory` 10 (section 3.2). |

Not in D4: the shop page, the filter panel, the results list and the two
actions on a result (D5, SH-15 Hub part, SH-16); browse across many
directories (M08F); the matching change's use of the query (M08F).

### 3.2 `SCHEMA_VERSION` (IN-17)

The rule of the D1 plan, section 3.3: a service bumps when a stored row
that it writes changes its shape.

| Service | Today | D4 | Why |
| --- | --- | --- | --- |
| `directory` | 9 ([directory.rs:24](../../../../crates/roym_core/src/directory.rs#L24)) | 10 | `SearchIndexRow` gains `browse`, `price_currency`, `price_min_minor`, `price_max_minor`; a new collection `thumbnails`. `reindex` rebuilds the index rows from the stored envelopes. |
| `catalog` | 10 ([app.rs:33](../../../../crates/roym_catalog/src/app.rs#L33)) | 10 | nothing stored changes with Q2 (a). With Q2 (b), 11. |
| `profile`, `transaction`, `scheduling`, `conversation`, `web` | — | — | nothing stored changes |

Tests compare with the constant, never a literal (D3a review R10, R14).

## 4. Behaviour-change audit

**Wire changes (between nodes).**

- `catalog`'s admit table gains `shop.browse` (`Open`). Input
  `BrowseQuery`; answer `BrowseOutput` (D-D4-1, D-D4-3). It reads only the
  owner's current active offerings and never a want (IN-15).
- `directory`'s admit table gains `directory.browse` (`Open`). Same input
  and answer. Each result also carries the membership evidence, as a search
  hit does.
- `directory.search`: a category that is a taxonomy group now also matches
  its children (D-D4-6). A search by a child or by a code that is not in the
  taxonomy matches as before.
- `directory.publish`'s input gains an optional `thumbnail` (base64url of
  the first image's thumbnail). An older directory ignores it (the input
  type never refuses unknown fields,
  [method/directory.rs:14](../../../../crates/roym_core/src/method/directory.rs#L14)).
  A newer directory refuses a wrong one with `thumbnail-mismatch` and
  stores nothing, but it keeps the publication: the offering is valid
  without a picture (D-D4-7).
- `directory.shop-call` accepts `shop.browse` (cap 819,200 bytes).

**Local method changes.**

- New on `directory`, local and owner-only:
  `directory.browse-source { source, query }`. It calls
  `directory.browse` at one directory and returns the answer unchanged.
- `directory.publish-to-source` reads the first image's thumbnail with one
  more sibling call (`intent.image-get`) and sends it. An offering with no
  image sends none. A refused read sends none and the publish still runs.

**Visible behaviour changes.** None in the Hub. `roymctl roym browse` is a
new command.

**Stays the same.** `directory.search`'s input and answer shapes;
`directory.find`; `shop.image` and `shop.resolve`; every existing refusal
code; the publication limit (a thumbnail does not count); the Hub; the
stored rows of `catalog`.

**Grows with no cap.** A directory now stores up to 32 KiB more per
offering. The backlog row "A directory's storage per member has no total
cap" ([deferred-backlog.md:667](../../deferred-backlog.md)) already records
this; step S11 adds the thumbnail to its text. The index rows hold the
projection once per area (at most 8 per offering), as they already hold the
text.

## 5. Decisions this plan makes

Decisions recorded in change docs or task.md are followed, not asked again:
`directory` makes every outbound call (shop open question 4); a browse
answer is at most 768 KiB and the page ends before the result that would
pass it (SH-13, intents admit table); `shop.browse` is `Open` (intents admit
table); `kind: want` answers an empty page (IN-6); one thumbnail per
offering with no per-member cap (task.md section 6, question 3); a wrongly
typed attribute value is treated as an unknown value (D3a deviation); a
directory never calls the publisher (SH-4).

### D-D4-1. The query type (W5, SH-11)

A new module `roym_core::browse` (`browse.rs` beside `browse/`). It is pure:
no host calls, so every rule has unit tests.

```rust
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowseQuery {
    #[serde(default)]
    pub kind: Option<IntentKind>,            // default offer
    #[serde(default)]
    pub category: Option<String>,            // a group finds its children
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attributes: Vec<AttributeFilter>,    // all must hold
    #[serde(default)]
    pub price: Option<PriceFilter>,
    #[serde(default)]
    pub area: Option<Area>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub sort: BrowseSort,                    // default newest
    #[serde(default)]
    pub page: PageRequest,                   // { size: Option<u32>, cursor: Option<String> }
    #[serde(default)]
    pub thumbnails: bool,                    // Q4 (a)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "kebab-case")]
pub enum AttributeFilter {
    Eq { code: String, value: AttributeScalar },
    In { code: String, values: Vec<AttributeScalar> },
    Range { code: String, #[serde(default)] min: Option<i64>, #[serde(default)] max: Option<i64> },
}

pub struct PriceFilter { pub currency: String, pub min_minor: Option<i64>, pub max_minor: Option<i64> }
pub enum BrowseSort { Relevance, #[default] Newest, PriceAsc, PriceDesc }  // kebab-case
```

- **Wire input, so no `deny_unknown_fields`** (IN-15: each method ignores
  unknown input fields). The local input `BrowseSourceInput` does use it
  (D3b review P1 asked every local input to refuse unknown fields).
- `BrowseQuery::check(&self) -> Result<(), BrowseQueryError>` runs every
  bound of Q6 before any filter is built: category and attribute codes are
  tokens (`valid_token`,
  [intent.rs:273](../../../../crates/roym_core/src/intent.rs#L273)); the
  area passes the same checks as `validate_search_query`
  ([search_ops.rs:263](../../../../crates/roym_directory/src/app/search_ops.rs#L263),
  which moves here so both services call it); `min <= max`; a price sort
  needs `price.currency`; a cursor parses and names the same sort; a
  `Range` needs `min` or `max`.
- One refusal code for every bound: `browse-query` (`-32602`), with
  `data.field` naming the field (`category`, `attributes`, `price`,
  `area`, `text`, `sort`, `page.size`, `page.cursor`). A client shows one
  message and marks the field.
- The query type is what IM-3's hard filters reuse in M08F; nothing in it
  is shop-only.

### D-D4-2. The projection and the evaluator

```rust
pub struct BrowseItem {
    pub intent_id: String,
    pub issued_at_secs: u64,
    pub categories: Vec<String>,
    pub price: Option<ItemPrice>,          // { currency, amount_minor: Option<i64> }
    pub attributes: Vec<AttributeValue>,
    pub variants: Vec<ItemVariant>,        // { variant_id, amount_minor, attributes }
    pub areas: Vec<Area>,
    pub thumb_hash: Option<String>,        // images[0].thumb_hash
}
impl BrowseItem { pub fn from_payload(payload: &IntentPayload, issued_at_secs: u64) -> Self }
pub fn evaluate(query: &BrowseQuery, taxonomy: Option<&Taxonomy>, item: &BrowseItem, skip: Skip) -> Verdict
```

- `Verdict` is `NoMatch`, `OtherCurrency`, or `Match { variant_ids,
  sort_amount }`. `skip` names one filter to leave out (for facets, D-D4-3).
- **Category.** The item matches when one of its categories is the asked
  code, or the asked code is a group and the item's category is one of its
  children (`Taxonomy::children`). With no taxonomy, exact match only.
- **Variants.** An offering with variants matches when at least one variant
  passes every variant-level test at once: each attribute filter (checked
  against the variant's own value for that code, else the offering's value)
  and the price range (the variant's amount). `variant_ids` lists every
  variant that passes. An offering with no variants is tested with its own
  attributes and `price.amount_minor`. This is the shop change's variant
  price rule ("Variants"), extended to attributes so that "size L under
  500" never matches an offering whose L costs 900 and whose S costs 400.
- **Typed values.** `Eq`/`In` compare `AttributeScalar` values exactly;
  `Range` matches only a `Number`. A value of another type never matches
  (the D3a rule).
- **Price.** No price filter: everything matches. A price filter: an item
  with no amount never matches; an item in another currency gives
  `OtherCurrency` (Q1 (a)). `sort_amount` is the lowest matching amount.
- **Area.** `area_match(query, &item.areas)` returns the best `AreaMatch`
  or `None`. It is the rule of `refine_by_offering`, moved here (point 10).
- **Text.** Not in the evaluator. At the shop it is a substring test before
  the evaluator (Q2 (a)); at the directory it is `$search` in SQL.
- **Kind.** `kind: want` answers an empty page before any read (IN-6).

### D-D4-3. The answer, facets, sort, cursor and byte cut

```rust
pub struct BrowseOutput {
    pub results: Vec<BrowseResult>,
    pub facets: Facets,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
    pub truncated: bool,
    pub skipped_currency: u32,
    pub answered_at_secs: u64,
}
pub struct BrowseResult {
    pub intent_id: String,
    pub record_id: String,
    pub envelope: String,                  // the signed offering, unchanged
    pub issued_at_secs: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variant_ids: Vec<String>,
    pub area_match: AreaMatch,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumb: Option<ResultThumb>,        // { hash, source: shop | directory, data: Option<String> }
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub membership: Option<MembershipEvidence>,  // directory only
}
pub struct Facets { pub categories: Vec<FacetCount>, pub attributes: Vec<AttributeFacet> }
```

- **One `Page` builder** in `roym_core::browse::page` that both services
  call: give it the matched items with their verdicts, the query and the
  taxonomy; it computes facets, sorts, finds the cursor position, and
  returns the ids of the page in order. The service then loads the envelopes
  (and thumbnails) for those ids only, and calls `fill_page`, which adds
  results until the next one would pass 768 KiB **with the facets and the
  frame counted**, and sets `next_cursor` to the first result left out.
- **A page always moves forward.** An envelope is at most 64 KiB, a
  thumbnail in base64 about 44 KiB and the facets a few KiB, so the first
  result always fits. A unit test builds the largest result and checks it.
- **Sort.** `newest` and `relevance`: `issued_at_secs` descending, then
  `intent_id`. `price-asc`/`price-desc`: `sort_amount`, then `intent_id`.
  The order is total, so a cursor is stable.
- **Cursor.** `"<sort>.<key>.<intent_id>"`, for example
  `newest.1764800000.3f2a…`. The next page starts after that position in
  the same order. A new offering published between two calls can appear or
  move; that is normal for keyset paging and the cursor stays valid.
- **Facets (Q5 (a)).** For each attribute in the facet list, every item is
  evaluated with that attribute's filter skipped; each matching item counts
  once per distinct value it has (offering-level or any matching variant).
  The facet list: the attributes of the asked category in taxonomy order
  (with the group's attributes, the Rust parent rule), then any other
  choice or yes-no attribute the items carry, up to 16 attributes × 32
  values. Number and text attributes have no facet. The category facet:
  with a group asked, the count per child; with no category, the count per
  group; with a child asked, the count per child of its group with the
  category filter skipped.
- **Thumbnails (Q4 (a)).** `thumb` is `{ hash, source: "shop" }` without
  `thumbnails: true`. With it, the shop adds `data` from its image store;
  the directory adds `data` and `source: "directory"` when it holds a copy,
  else `source: "shop"`.

### D-D4-4. `shop.browse` on `catalog` (SH-12, IN-15)

New file `crates/roym_catalog/src/app/browse_ops.rs`:

1. `query.check()`; `kind: want` answers an empty page.
2. No `ensure_*`: a node with no `intents` collection answers an empty
   page (`CollectionNotFound`), as `owner_row_serves` already does for
   images ([shop_ops.rs:138](../../../../crates/roym_catalog/src/app/shop_ops.rs#L138)).
3. `Pages::new(host, INTENTS, filter).with_page_size(50)` with the filter
   `{ kind: "offer", status: "active" }`; for each `IntentRow`, parse the
   envelope with `Envelope::from_json` and its payload (no signature check:
   this node wrote and verified the row), apply the text test, build the
   `BrowseItem`, and drop the envelope. Stop after 500 rows:
   `truncated: true`.
4. The `Page` builder; then one `get` per id on the page for the envelope,
   and, when asked, one image-store read per thumbnail (the same
   `read_part` as `intent.image-get`,
   [image_ops.rs:419](../../../../crates/roym_catalog/src/app/image_ops.rs#L419)).
5. It writes nothing, calls no other service and returns no want, draft,
   withdrawn or older version (IN-15). A taxonomy that does not load
   (`taxonomy::base()` is `None`) means exact category match and no
   attribute order; the call still answers.

### D-D4-5. `directory.browse` (SH-13)

New file `crates/roym_directory/src/app/browse_ops.rs`. It reuses the
search pipeline, which becomes `pub(super)` where needed:

1. `query.check()`; `kind: want` answers an empty page; `ensure_search_index`
   and the prune, as `search` does.
2. **SQL part** (`build_browse_filter`): the base clauses of
   `build_search_filter` (status, listed window), the category clause
   (D-D4-6), `$search` for text, the area clauses, and the price clauses:
   ```text
   { "$or": [ { "price_currency": { "$ne": C } },
              { "$and": [ { "price_currency": C },
                          { "price_max_minor": { "$gte": MIN } },
                          { "price_min_minor": { "$lte": MAX } } ] } ] }
   ```
   Rows in another currency stay, so the evaluator can count them for
   `skipped_currency` (Q1 (a)). `price_min_minor`/`price_max_minor` are the
   lowest and highest amount over the offering and its variants.
   **Attributes are not in SQL**: facets of kind (a) need the rows an
   attribute filter drops.
3. `collect_search_candidates` with the limit 200; `refine_by_offering`;
   `standing_by_issuer`; `listed`. Then the evaluator on each row's
   `browse` item.
4. The `Page` builder; then the envelopes for the page only (one `get` of
   `PublicationRow` per result, as `hits_with_envelopes` does,
   [search_ops.rs:507](../../../../crates/roym_directory/src/app/search_ops.rs#L507)),
   and the thumbnails when asked (one `get` per result).
5. `build_index_rows`
   ([search_ops.rs:112](../../../../crates/roym_directory/src/app/search_ops.rs#L112))
   fills the four new fields from the payload with `BrowseItem::from_payload`.

### D-D4-6. A category group finds its children (backlog row :610)

`roym_core::taxonomy` gains:

```rust
impl Taxonomy {
    pub fn is_group(&self, code: &str) -> bool;
    pub fn children(&self, group: &str) -> impl Iterator<Item = &str>;
    pub fn group_of(&self, code: &str) -> Option<&str>;
    pub fn attributes_for(&self, category: &str) -> Vec<&AttributeDef>; // the parent rule
}
```

In `directory.search` and `directory.browse`, a category that is a group
becomes `{ "$or": [ {categories: {$regex: "|g|"}}, {categories: {$regex:
"|c1|"}}, … ] }` (at most 12 terms with the base taxonomy). The expansion
happens at query time with this node's taxonomy, so a taxonomy update needs
no reindex. `directory.search` keeps its AND across several categories:
each category becomes its own clause, expanded or not.

### D-D4-7. The thumbnail at the directory (SH-4)

- `PublishInput` gains `thumbnail: Option<String>` (base64url, no padding).
- `publish` checks it after the envelope verifies: the payload's
  `images[0].thumb_hash` exists, the decoded bytes are at most 32,768, and
  their SHA-256 equals the hash. A failure answers `thumbnail-mismatch`
  (`-32602`) **before** any write, so the publish has no half state. A
  publish with no thumbnail stores none, and deletes an older one of this
  offering.
- New file `thumbnail_ops.rs` owns the collection `thumbnails`, keyed by
  `intent_id`: `{ record_id, hash, data, received_at_secs }`. `put` on
  every stored publication, also on the same-version free refresh (so a
  first publish from an older node, then a refresh from a newer one, gets
  the picture). `delete_for(intent_id)` at the four places that delete a
  publication: `withdraw_publication`
  ([publication_ops.rs:380](../../../../crates/roym_directory/src/app/publication_ops.rs#L380)),
  `store_publication_and_index` when a new version has no image (:489),
  `prune_expired_publications_now` (:567) and `unpublish` (:600).
- Not in the directory's backup: a restored directory has no thumbnails
  until each offering is published again, and its results say
  `source: "shop"` meanwhile. A backlog row records it.
- `publish_to_source` reads the thumbnail: it parses the payload of the
  envelope it already has, takes `images[0].thumb_hash`, and calls
  `intent.image-get { hash, offset: 0 }` on `catalog`. A refused or failed
  read sends no thumbnail and the publish runs.

### D-D4-8. Reaching a shop and a directory from the buyer's node

- `SHOP_CALL_METHODS` gains `("shop.browse", 819_200)`
  ([method/shop.rs:99](../../../../crates/roym_core/src/method/shop.rs#L99)).
- **One bounded outbound call.** New `remote_call.rs` in the directory's
  `app/`: `call_remote(host, target, service, frame, idempotent) ->
  Result<String, ProxyError>` with the 2 s limit. `probe_info`,
  `publish_to_source` and `shop_call` use it; so does the new method.
- `directory.browse-source { source, query }` (local; `deny_unknown_fields`):
  the source must be a DID of at most `MAX_SHOP_ADDRESS_LEN` bytes; the
  query is checked with `query.check()` before the call, so this node never
  sends a query the far end must refuse; one `call_remote` to
  `directory.browse`; an answer over 819,200 bytes answers
  `source-answer-too-large`; a failed call answers `source-unreachable`
  (`-32603`, with `reason`, as `shop-unreachable` does). The answer is
  returned unchanged.
- No new route row: `directory.` already routes to `directory` as
  owner-only ([router.rs:60](../../../../crates/roym_core/src/router.rs#L60)).
  There is no `shop.` route row: a local client reaches a shop through
  `directory.shop-call`, as today.

### D-D4-9. `roymctl roym browse` (SH-15, `roymctl` part)

```text
roymctl roym browse (--shop <shop-address> | --directory <did>)
    [--category <code>] [--attr <code>=<value>]... [--attr-in <code>=<v1>,<v2>]...
    [--attr-range <code>=<min>..<max>]... [--currency <code> [--min <amount>] [--max <amount>]]
    [--near <lat,lon,radius-m>] [--text <words>] [--sort newest|price-asc|price-desc|relevance]
    [--size <n>] [--cursor <text>] [--thumbnails] [--json]
```

- New file `apps/roymctl/src/commands/roym/browse.rs`, with `build_query`
  (pure), `print_browse_reply` (pure) and `browse` (the calls), in the shape
  of `find.rs`. `--near` reuses `parse_near`
  ([roym.rs:119](../../../../apps/roymctl/src/commands/roym.rs#L119));
  amounts reuse `parse_minor_units`.
- `--shop` calls `directory.shop-call { shop_address, method: "shop.browse",
  input }`; `--directory` calls `directory.browse-source`.
- It verifies every result with `intent.verify` on the local `catalog`
  (SH-14: "The client verifies it as it does today") and prints a result
  that does not verify as "not verified" with the reason, never as a
  normal line.
- It prints: one line per result (title, price or "from" price, matching
  variants, area match, thumbnail source), the facets, `truncated`,
  `skipped_currency` ("3 more in another currency") and the next cursor.
  `--json` prints the answer unchanged, for scripts.

## 6. Step-by-step changes

Each step builds, and its tests pass, before the next starts. Run
`mise run build:roym` before any parity run.

### 6.0 Step S0 — Start the branch

After #413 merges: `git switch main && git pull`, then
`git switch -c feat/m08d-d4-browse` (or `feat/m08d-d4a-browse` with Q8
(a)). Check that the links of this plan still point at the right lines.
Record the component sizes at that commit with `mise run build:roym`
(section 7.4); these are the "before" sizes (D3a review R3).

### 6.1 Step S1 — `roym_core`: taxonomy helpers and moves

- `Taxonomy::{is_group, children, group_of, attributes_for}` with unit
  tests (a group, a child, an unknown code, the parent rule).
- Move `index_text` from `search_ops.rs:78` to `roym_core::browse::text`,
  the area checks of `validate_search_query` to `BrowseQuery::check`'s
  helpers, and the per-row area rule of `refine_by_offering` to
  `browse::area_match`. The directory calls them. No behaviour change: the
  directory's tests pass unchanged.
- `Pages::with_page_size(n)`.

### 6.2 Step S2 — `roym_core`: the query, the projection and the evaluator

`browse.rs` (types, `check`), `browse/item.rs` (`BrowseItem::from_payload`),
`browse/eval.rs` (`evaluate`). Unit tests in `browse/tests/*.rs` (section
7.1).

### 6.3 Step S3 — `roym_core`: facets, sort, cursor and byte cut

`browse/facets.rs`, `browse/page.rs` (`Page` builder, cursor,
`fill_page`). `SHOP_CALL_METHODS` gains `shop.browse`, with a test that the
cap is 819,200 and above the page cut.

### 6.4 Step S4 — `catalog`: `shop.browse`

`browse_ops.rs` (D-D4-4); the method table row; the admit row. Contract
tests in a new `contract_browse.rs`; the count 21 → 22; method shape
snapshot `shop_browse.json`; parity scenarios 319 to 322 in a new
`dual_build_parity/browse.rs`; `roym_shop_e2e.rs`'s probe adds
`shop.browse`.

### 6.5 Step S5 — `roymctl roym browse --shop`

`browse.rs` (D-D4-9) with the `--shop` path; canned-reply unit tests; a
`cli_args.rs` help test. With Q8 (a), D4a ends here: steps S10 and S11 for
the parts done, `mise run verify`, PR.

### 6.6 Step S6 — `directory`: one outbound call

`remote_call.rs`; `probe_info`, `publish_to_source` and `shop_call` use
it. No behaviour change: parity 298 to 303 and 317 pass unchanged.

### 6.7 Step S7 — `directory`: index columns, category groups, schema 10

`SearchIndexRow` gains the four fields; `build_index_rows` fills them;
`DIRECTORY_SCHEMA_VERSION` 10; the category expansion in
`build_search_filter` (D-D4-6) with its parity scenario.

### 6.8 Step S8 — `directory`: the thumbnail

`PublishInput.thumbnail`; the check in `publish`; `thumbnail_ops.rs`; the
four delete sites; `publish_to_source` sends it.

### 6.9 Step S9 — `directory`: `directory.browse` and `directory.browse-source`

`browse_ops.rs` (D-D4-5); `browse-source` (D-D4-8); the method table and
admit rows; the count 36 → 38; shape snapshots; contract tests; parity;
`roymctl roym browse --directory`; the two-node test `roym_browse_e2e.rs`.

### 6.10 Step S10 — Story 70 (Q7 (a))

One step after Bob's shop is set up: Alice's node runs
`roymctl roym browse --shop "$BOB_SHOP_ADDR" --category clothing` through
`ctlOut`, and the story checks that the kurta's title and a `fabric` facet
line print. The step opens no screen, so it says in its title that it is a
terminal step.

### 6.11 Step S11 — Docs, sizes, backlog and checks

Section 8 (backlog), section 9 (living docs), the deviation rows (section
2.3), the criteria cells, the component sizes, the import pass, the ratchets,
then `mise run verify` in the background.

### 6.12 Each new refusal code and its tests

| Code | JSON-RPC | Where | Tests |
| --- | --- | --- | --- |
| `browse-query` | -32602 | `shop.browse`, `directory.browse`, `directory.browse-source` (before the call) | `browse/tests/check.rs` (one row per field); `contract_browse.rs` `browse_refuses_each_bad_field`; parity 320 |
| `thumbnail-mismatch` | -32602 | `directory.publish` | `contract_browse.rs` `a_wrong_thumbnail_is_refused_before_any_write` (wrong hash, too large, no image in the payload); parity 325 |
| `source-unreachable` | -32603 | `directory.browse-source` | parity 327 (`foreign_wire_route` to a DID with no node) |
| `source-answer-too-large` | -32602 | `directory.browse-source` | a unit test on the cap check in `remote_call.rs` |
| `shop-answer-too-large` (existing) | -32602 | `directory.shop-call` with `shop.browse` | `method/shop.rs` `the_browse_cap_is_above_the_page_cut` |

## 7. Tests

### 7.1 New tests, by criterion

**SH-11 (`roym_core`, `browse/tests/check.rs`).** Every bound of Q6, one
test each; an unknown input field is ignored; a cursor for another sort is
refused; a price sort with no currency is refused; `Range` with neither
bound is refused; the area checks moved from the directory keep their old
tests.

**Evaluator (`browse/tests/eval.rs`).**
`a_group_finds_its_children`, `a_child_does_not_find_its_group`,
`an_unknown_code_matches_exactly`, `a_variant_must_pass_every_test_at_once`
(L at 900 and S at 400 under "L, at most 500": no match),
`offering_level_attributes_apply_to_every_variant`,
`variant_ids_name_every_matching_variant`,
`a_wrongly_typed_value_never_matches`,
`another_currency_is_counted_not_matched`,
`an_offering_with_no_amount_never_matches_a_price_filter`,
`area_match_picks_the_best_of_several_areas`.

**Facets, sort, cursor and cut (`browse/tests/page.rs`).**
`a_facet_ignores_its_own_filter`, `the_category_facet_counts_children_of_the_group`,
`facets_follow_the_taxonomy_order_with_the_parent_rule`,
`number_and_text_attributes_have_no_facet`, `facets_stop_at_their_caps`,
`newest_then_id_is_a_total_order`, `price_sort_uses_the_lowest_matching_amount`,
`the_cursor_continues_after_the_last_result`,
`a_page_ends_before_the_result_that_passes_the_cap`,
`the_largest_result_always_fits_one_page` (a 64 KiB envelope, a full
thumbnail and full facets).

**SH-12, IN-6, IN-15 (`contract_browse.rs`, `catalog`).**
`shop_browse_lists_only_current_active_offerings` (a draft, a withdrawn
offering, an older version and a want are absent),
`shop_browse_with_kind_want_answers_an_empty_page`,
`shop_browse_on_a_node_with_no_offerings_answers_an_empty_page` (no
collection; checks nothing was created),
`shop_browse_text_is_a_substring_of_title_or_summary` (with a translation),
`shop_browse_stops_at_the_scan_limit_and_says_so` (501 offerings,
`truncated: true`), `shop_browse_ignores_unknown_input_fields`,
`shop_browse_with_thumbnails_carries_the_bytes`.

**SH-13, SH-4 (`contract_browse.rs`, `directory`).**
`directory_browse_filters_by_price_and_counts_other_currencies`,
`directory_browse_facets_count_without_their_own_filter`,
`directory_browse_carries_membership_evidence`,
`directory_search_finds_children_of_a_group`,
`a_stored_thumbnail_is_served_and_deleted_with_its_publication` (each of the
four delete sites), `a_wrong_thumbnail_is_refused_before_any_write`,
`a_refresh_from_a_newer_node_adds_the_thumbnail`,
`reindex_fills_the_new_columns`.

**Method shapes (`shapes_catalog.rs`, `shapes_directory.rs`; D3b review
P10).** `shop_browse.json`, `directory_browse.json`,
`directory_browse_source.json`, `directory_shop_call_browse.json`,
`directory_publish_with_thumbnail.json`.

**Parity, both builds (`dual_build_parity/browse.rs`).**
319 shop browse with a category group, an attribute and a price; 320 a
refused query; 321 `kind: want`; 322 shop browse through
`directory.shop-call` (`anon_wire_caller`); 323 `directory.search` with a
group; 324 directory browse with facets; 325 a wrong thumbnail; 326
`directory.browse-source` to a second directory (the pattern of scenario
317); 327 an unreachable source. Fixtures reuse `full_offering_params`,
`variant_offering_params`, `offering_with_images` and
`publish_offering_to_primary`.

**Two nodes (`crates/substrate/tests/roym_browse_e2e.rs`, new).**
`node_b_browses_node_a_shop_and_the_answer_fits_the_hub_route` (the answer
of a full page of large offerings is under `HUB_ROUTE_LIMIT`);
`the_directory_answers_with_the_thumbnail_while_the_owner_is_stopped`
(`RoymNode::stop`, then `directory.browse-source` with `thumbnails: true`,
then the hash of the bytes equals the signed `thumb_hash`). Uses
`boot_pair` from the shared harness.

**SH-15 (`roymctl`).** `browse.rs` unit tests: `build_query` for each flag;
`print_browse_reply` with canned answers (results, variants, facets,
`truncated`, `skipped_currency`, a result that does not verify, an error
answer exits non-zero). `cli_args.rs`: `roym_browse_help_lists_the_filters`.
The story step of Q7 (a) runs the command against real nodes.

**SH-17.** `method/shop.rs` `the_browse_cap_is_above_the_page_cut`.

### 7.2 Runs and proofs

- For each new test file, one run that fails before the code it tests
  exists (or with the code broken on purpose), recorded in the PR text
  (D3a review R5, D3b review R18).
- Parity after `mise run build:roym`, never before.
- `cargo nextest run -p syneroym-substrate --test roym_shop_e2e` and
  `--test roym_browse_e2e`, then `mise run test:e2e` for story 70.
- `mise run verify` with no `--skip`, as the last run.

### 7.3 Size risks (files)

| File | Today | Risk | What to do |
| --- | --- | --- | --- |
| `roym_directory/src/app/search_ops.rs` | 580 | the moves take out about 70 lines; the category clause adds 15 | stays under 800 |
| `roym_directory/src/app/publication_ops.rs` | 664 | the thumbnail check and four delete calls, about 30 | the check lives in `thumbnail_ops.rs` |
| `roym_directory/src/app/client_sources.rs` | 351 | `call_remote` takes out about 40 | none |
| `roym_core/src/browse.rs` + `browse/*.rs` | new | about 620 in all | split by part (S2, S3), each under 300 |
| `method_contract/contract_storefront.rs` | 796 | must not grow | new `contract_browse.rs` |
| `dual_build_parity/directory.rs` | 981 (on the list) | must not grow | new `browse.rs` |
| `roymctl/src/commands/roym/tests.rs` | 672 | the browse tests | in `browse.rs`'s own test module |
| `roymctl/tests/cli_args.rs` | 771 | one help test, about 15 lines | stays under 800 |
| `substrate/tests/roym_shop_e2e.rs` | 400 | two lines in the probe | none |

### 7.4 Component size

task.md section 1: a component may grow by at most 40 KB in a slice, or
15% with new record code. D4 adds no record type, so 40 KB holds. The
`browse` module links into `catalog` and `directory`; its serde types and
the evaluator are the risk. Measure after step S4 (catalog) and S9
(directory) against the S0 sizes, built at the same commit (D3a review R3).
If a component passes 40 KB, first check for a second copy of a serde type,
then ask the owner before going on.

### 7.5 Hindi text

D4 adds no Hub text, so no Fluent keys. `roymctl` output is English, as
every `roymctl` command is today.

### 7.6 How D4 avoids the kinds of findings in earlier reviews

- **Typed inputs and outputs** (D3b P1): every new method names its types in
  the method table; the local input `BrowseSourceInput` refuses unknown
  fields; the wire inputs ignore them, as IN-15 says, with a test.
- **A save-time check that blocks a withdraw** (D3a P1): D4 adds no save
  check. The thumbnail check runs in `publish` only for a publication with a
  thumbnail, and a withdraw path never reads the thumbnail.
- **Schema versions as literals** (D3a R10, R14): tests compare with
  `DIRECTORY_SCHEMA_VERSION`.
- **Struct literals missed** (D1 P1): `PublishInput` and `SearchIndexRow`
  gain fields; step S7 and S8 run `cargo build --workspace --all-targets`
  and search for every `PublishInput {` and `SearchIndexRow {`.
- **Check order** (D3a): the order of D-D4-1's checks is the order of the
  unit tests; a change to it is a deviation row.
- **Tests that prove a library, not product code** (D2 R7): the byte-cut
  test builds a real `BrowseOutput` with `fill_page`, not a JSON size of a
  hand-made value.
- **Planned tests not written** (D1 R13): section 10 lists each test file,
  and the criteria cells name each test.
- **Living docs that name one method when there are more** (D2 R5):
  section 9 lists every line that counts methods.
- **Blank lines in tables** (D1 R22, D3a R2): every new table in a doc is
  checked in the rendered PR view.
- **Unbounded answers** (D3a P6): every answer has the 768 KiB cut or a
  call cap; facets have caps.
- **Duplicate private structs** (D3b R9): one `BrowseQuery`, one
  `BrowseItem`, one `call_remote`, one area rule.
- **An `Open` method with no rate limit:** `shop.browse` and
  `directory.browse` join the backlog row
  ([deferred-backlog.md:666](../../deferred-backlog.md)), which names
  `shop.browse` already; step S11 adds `directory.browse` to it.
- **A free replay path** (D3b R1): a thumbnail is bound to the signed
  `thumb_hash`, and a replayed old envelope goes through the existing
  freshness check before any thumbnail write.
- **Comments about order of writes** (D3b R8): `publish` checks the
  thumbnail before any write; the comment says only that.
- **Demo steps that do not open their screen:** the story step is a
  terminal step and says so (step S10).

## 8. Deferred backlog

New rows in [deferred-backlog.md](../../deferred-backlog.md), section 11:

| Item | Why | Target |
| --- | --- | --- |
| A directory browse reads at most 200 matching offerings, then sorts | the data layer has no sort and no rank (Q3) | M08F |
| `relevance` sorts as `newest` at the directory | `$search` gives no rank | M08F |
| Text at one shop is a substring test, not the folded search of the directory | Q2 (a); trigger: a person searches one shop in another script | TBD |
| A directory's thumbnails are not in its backup | a restored directory has none until each offering is published again | TBD |
| Browse across many directories | the federated library runs only `directory.search` (row :632) | M08F |

Rows changed:

- "A search by a category group does not find its children" (:610):
  moved to "Recently resolved".
- "`SearchQuery` filters on category, area, free text, `open_to` and
  `extension` only" (:628): moved to "Recently resolved", with the note
  that the filters are in `directory.browse`, and `directory.search` keeps
  its shape for `directory.find`.
- "The `shop.*` methods on `catalog` have no per-caller rate limit" (:666):
  adds `directory.browse`.
- "A directory's storage per member has no total cap" (:667): adds the
  32 KiB thumbnail per offering.

## 9. Living docs and the change docs at close-out

- `AGENTS.md`:264: "`catalog`'s makes two read-only methods reachable" →
  three, adding `shop.browse`; `directory`'s table: add `directory.browse`.
- [system-architecture.md](../../../system-architecture.md): :923 ("two
  read-only methods"); :1159 (the four `directory` methods, and the false
  sentence of point 13); the mermaid edge at :1201; the directory section on
  stored data (the thumbnail).
- [developer-guide.md](../../../developer-guide.md): the shop methods
  (about :1843 to :1855) gain `shop.browse`; the codes table (about :1968 to
  :1972) gains `browse-query`, `thumbnail-mismatch`, `source-unreachable`,
  `source-answer-too-large` and the `shop.browse` cap; a short
  `roymctl roym browse` section next to `directory.find` (about :2716).
- [system-requirements-spec.md](../../../system-requirements-spec.md):711:
  the `WireRule::Open` list.
- Traceability matrix: SH-4, SH-11 to SH-15 rows, if the matrix lists the
  shop criteria.
- The shop change: the Test cells of SH-4, SH-11, SH-12, SH-13, SH-14 and
  SH-15 (`roymctl` part), the SH-17 cell for `shop.browse`; the deviation
  rows of section 2.3; open question 1 marked answered; Tasks D4 ticked.
- The intents change: the IN-15 cell for `shop.browse`; the deviation rows;
  Tasks "D4" ticked.
- The demo list of the shop change: story 70 (Q7 (a)) or the `none` line.
- [status.md](status.md): the D4 row.

## 10. Exit criteria

- `mise run verify` passes with no `--skip`.
- The new test files exist: `roym_core/src/browse/tests/{check,eval,page}.rs`,
  `method_contract/contract_browse.rs`, `dual_build_parity/browse.rs`,
  `substrate/tests/roym_browse_e2e.rs`, the five shape snapshots, the
  `roymctl` tests.
- The contract table counts are 22 (`catalog`) and 38 (`directory`), and the
  off-node probe passes with the new rows.
- `roym_shop_e2e.rs`'s probe checks `shop.browse`.
- Component sizes are recorded against the S0 sizes and are inside the
  limit (section 7.4), or the owner accepted the excess.
- The change docs' criteria cells name their tests; the deviation rows are
  written; the backlog and living docs are updated (sections 8 and 9).
- Story 70 runs the browse step (Q7 (a)), or the change doc says
  `- none: …`.
- No planning id in code, comments, test names or data files.

## 11. What D4 does not do

- No Hub change: the shop page, the filter panel, the results list and the
  two actions are D5.
- No browse across many directories, and no new hit type in the federated
  library (M08F).
- No sort in SQL and no rank for text (Q3, backlog).
- No currency conversion (Q1).
- No text index in `catalog` (Q2 (a)).
- No per-caller rate limit for the `Open` methods (backlog row :666).
- No per-member storage cap at a directory (task.md section 6, question 3).
- No new record type, and no change to the signed offering.
- No change to `directory.find`.
