# M08D slice D4 — Browse query: implementation plan

*Reader: the developer (or AI) who builds slice D4, and the project owner,
who answers the questions in section 2.1. You do not have the planning
conversation. This plan is meant to stand alone.*

**Status: plan written, 2026-12-04, by Claude Opus 5.5 (Claude Code).
Plan review round 1 (2026-12-04, Claude Sonnet 5.5) found 22 items, P1 to
P22, in [slice-d4-review.md](slice-d4-review.md). The owner answered
section 2.1 on 2026-12-04 (see "Owner answers" in section 2.1). Fix round 1
(2026-12-04, Claude Opus 5.5) changed this plan for the answers and for all
22 items. Plan review round 2 (confirm, 2026-12-04, Claude Sonnet 5.5)
confirmed 20, reopened P18 and P22, and found P23 to P27. Fix round 2
(2026-12-04, Claude Opus 5.5) fixed all 7. Plan review round 3 (confirm,
2026-12-04) reopened P25 and found P28; fix round 3 fixed both, and the
owner accepted the 800-row cap. The change docs record the
deviations (section 2.3).**

**Base.** Every link was checked on branch `feat/m08d-d3b2-storefront-hub`
at `f4fbf6c2` (2026-12-04). Its Rust code is the same as `main` at
`f6e5c459` (D3b1, PR #412); the branch adds only the Hub, story 70 and docs
(D3b2, PR #413). Links are relative to this folder. Step S0 checks the links
again when the code branch is cut.

**Dependencies.** [task.md](task.md), section 4: D4 comes after D3b, and
nothing runs beside it. D1, D2, D3a and D3b are "Merged" in
[status.md](status.md) (D3b2's PR #413 was still open on GitHub when this
plan was written). D4 needs no Hub code from D3b2, but the code branch is
cut from `main` after #413 merges (step S0), so the two slices never share a
branch.

**Size and PRs.** task.md sizes D4 as L. Checked against the code, it is
about 1,750 lines of production code (`roym_core` 760, `catalog` 210,
`directory` 480, `roymctl` 300) and about 2,000 lines of tests. That is
about the size of D3b (about 1,700 and 1,600). The owner chose two PRs
(Q8 (a)): **D4a** (the query, the shop side, `roymctl roym browse --shop`
and its story step, steps S1 to S6) and **D4b** (the directory side, the
thumbnail, `roymctl roym browse --directory` and the docs, steps S7 to
S12).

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
  - **Look for an existing helper before writing a new one.** D4 has four
    places where this matters:
    - the bounded outbound call (three copies today; D4 would add a fourth,
      so step S7 makes one helper first);
    - the area match (the directory has it per index row, the shop needs it
      per offering, so step S1 moves it to `roym_core`);
    - the SQL part of the query (both services build it with one function,
      `browse::reads`, over the same stored column names, D-D4-3);
    - the membership verdict (`directory.browse-source` uses the same
      `membership::evaluate` inputs as the federated query library's
      `membership_of`).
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
  task.md names only roym-shop for D4, but the intents change owns the
  bounds of every method in `catalog`'s admit table (IN-14, IN-15, "The
  admit table of `catalog`", which already has a `shop.browse` row), the
  names table, IN-6 (`kind: want` answers an empty page) and IN-17 (schema
  versions). Its Tasks list has "D4: `shop.browse` added to the table,
  inside IN-15's bounds". So the rows about those parts go there.
- The matching change:
  [roym-intent-matching](../../changes/roym-intent-matching/change.md),
  IM-3: its hard filters reuse this query shape in M08F. D4 does not build
  anything for it, but the query type must not block it (D-D4-1).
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
- **Browse columns:** a few fields that the data layer can filter on,
  stored next to each offering at both places: the category tokens
  (`|kurta|`), the attribute tokens (`|fabric=cotton|size=l|`), the price
  currency, and the lowest and highest amount. One function builds them
  from the signed payload.
- **Projection (browse item):** the part of an offering that the evaluator
  reads: id, issue time, categories, price, attributes, variants and the
  first thumbnail hash. One function builds it from the signed payload.
- **Evaluator:** the one pure function that says whether a projection
  matches a query, and which variants match.
- **Read:** one walk through stored rows with a data-layer filter, in id
  order, that stops at a limit. A browse call makes up to three reads: the
  **result read**, the **facet read** and the **currency count read**
  (D-D4-3).
- **Facet:** a count of the offerings that match, per value of one
  attribute, or per sub-category. A client shows facets as filter choices
  with numbers.
- **Truncated:** a read stopped at its limit, so the results or the facets
  cover only the offerings it read. Each answer says which.
- **Cursor:** an opaque text in an answer that the client sends back to get
  the next page.
- **Byte cut:** a page ends before the result that would make the answer
  pass 768 KiB of JSON.
- **Shop address:** the routing id of a person's `catalog` service (IN-16).
- **Source (directory source):** a directory that this node reads from, by
  its DID.

## 1. What D4 does, in one paragraph

After D4, any node can ask a person's shop, or a directory, "which
offerings match this filter?" with one query shape (W5). Both places store
a few browse columns next to each offering (categories, attribute tokens,
price), so the data layer narrows each read in SQL, and the same pure
evaluator does the exact test. On the owner's node, a new wire method on
`catalog`, `shop.browse`, answers a page of the owner's current active
offerings with facets. At a directory, a new wire method,
`directory.browse`, runs the same query over the offerings published to
it. A category group now finds its children, in `directory.browse` and in
`directory.search`. A directory now also stores one thumbnail per
offering, which the publisher sends with the offering, so a browse result
can carry the picture when the owner's node is offline. The buyer's node
reaches a shop with `directory.shop-call` (which now accepts
`shop.browse`) and a directory with a new local method,
`directory.browse-source`, which also checks each result on the buyer's
node. `roymctl roym browse` prints the same answers with no Hub code, and
checks each result itself. The Hub does not change: D5 builds the shop
page and the filter panel on this.

## How this is shown to an end user

An end user sees nothing new in the Hub in D4. D5 adds the shop page and
the filter panel that use this query. The one change a Hub user could
notice: a directory search for a category group (for example "Clothing")
now also finds offerings in its sub-categories (for example "Kurta"). But
the Hub today lets a person pick only a sub-category, so this shows only
through `roymctl` or a later Hub.

How a developer can see it work:

- `cargo nextest run -p syneroym-roym-core browse`: the query checks, the
  browse columns, the evaluator (category children, attributes, variant
  prices), facets, sort, cursor and byte cut.
- `cargo nextest run -p syneroym-substrate --test roym_browse_e2e`: node B
  browses node A's shop through its own node, then stops node A and browses
  the directory, which still answers with the thumbnail.
- `mise run demo`: story 70 runs `roymctl roym browse --shop
  "$BOB_SHOP_ADDR" --category clothing` and shows Bob's kurta and the
  facets in the terminal (Q7 (a)); D4b adds the same with `--directory`.

## 2. Points for the owner

### 2.1 Questions

Each question has options and a recommendation. A decision that a change
doc or task.md already records is not asked again (section 5 lists the ones
this plan follows).

#### Q1. A price filter and offerings in another currency (shop change, open question 1)

- (a) A price filter names one currency. An offering in another currency
  does not match. The answer says how many offerings matched every other
  filter but had a price in another currency. No conversion.
- (b) The same, with no count.
- (c) Convert with a rate table.
- **Recommendation: (a).** It is the change doc's own recommendation. The
  count lets a client say "3 more offerings in USD" instead of "no
  results". (c) needs a trusted rate source, which Roym does not have. An
  offering with no amount (price on request) never matches a price filter
  and is not counted.

#### Q2. Text at the owner's node

SH-12 says: "On the owner's node, `text` is a substring test over the title
and the summary". The directory uses the data layer's text index, which
folds case and script ("ram" finds "राम").

- (a) As SH-12 says: a lowercase substring test in the guest, over the
  title, the summary and each translation's title and summary. No text
  index in `catalog`.
- (b) Give `catalog`'s `intents` collection a text index with the same text
  the directory builds.
- **Recommendation: (a).** A shop is small. When the query also has a
  category, an `eq` or `in` attribute or a price, those narrow the read in
  SQL (D-D4-3), so the substring test runs over few rows. A text-only query
  at a shop with more offerings than the read limit sees only the first
  rows in id order (P24, section 8). (b) adds a write cost to every save for a small gain. The
  difference (a Latin search does not find a Devanagari title at the shop)
  goes to the backlog with the trigger "a person searches one shop in
  another script".

#### Q3. Sort and paging at a directory with many matches

The data layer has no sort: `query` returns rows in id order, and `$search`
gives no rank. So a read takes rows in id order up to a limit, and the
guest sorts what it read.

- (a) One path: the result read takes rows that pass the SQL part of the
  filter, up to 200 distinct offerings or 800 index rows, whichever comes
  first, then the guest filters, sorts and
  pages them. When the read stopped early, `truncated.results` is true.
  A backlog row moves a real sort to M08F.
- (b) Sort in SQL through the data layer's `aggregate` (`$sort`,
  `$limit`). It needs a `$group` stage, and its `$match` cannot use
  `$search`, so text queries would still need (a). Two code paths.
- **Recommendation: (a).** One path, with the same limit as
  `directory.search`. Every filter that has a column narrows the read in
  SQL (D-D4-3), so narrowing the query reaches more of the directory.
  "Newest first" over a directory with more than 200 matches is still
  "newest among what was read", and the answer says so.

#### Q4. Thumbnails in a browse answer

- (a) A query field `thumbnails: true` asks for the picture bytes inline.
  Both places honour it: the directory from its stored copy, the shop from
  its own image store. The bytes count in the 768 KiB cut. Without it, a
  result carries only `{ hash, source }`.
- (b) The directory always sends its stored thumbnail; the shop never does.
- (c) A separate read method for directory thumbnails.
- **Recommendation: (a).** One query shape at both places (SH-11). A client
  that shows only text pays nothing.

#### Q5. Facets: what does a count mean?

- (a) **Each facet ignores its own filter.** The count for `size = L` is
  the number of matching offerings if the person picked `L` instead of the
  size they picked. The other filters still apply.
- (b) Every facet counts within the current results.
- **Recommendation: (a).** With (b), a person must remove a filter to see
  the other choices. The cost is one more read when the query has an
  attribute filter or a sub-category (D-D4-3).

#### Q6. The first limits

| Limit | Value | Why |
| --- | --- | --- |
| page size | 1 to 50, default 20 | 50 is the intents doc's row for `shop.browse` |
| answer size | 768 KiB of JSON (786,432 bytes) | the change docs; fits the Hub's 1 MiB route |
| `shop-call` and `browse-source` cap | 800 KiB (819,200 bytes) | the cap is on the raw JSON-RPC answer, which adds a frame around the 768 KiB |
| shop read limit | set by the measurement of step S4 (start: 500 offerings, 50 rows per page) | the whole call must fit the buyer's 2-second call limit (P2) |
| directory read limit | 200 distinct offerings or 800 index rows, whichever comes first, read 100 rows per page; a read holds at most 800 rows (an offering has one row per area, up to 8) | `directory.search` uses the same 200 |
| facet read limit | the same as the result read at each place | facets need the rows the attribute filters drop |
| currency count read | at most 50 distinct offerings; above that the answer says "at least 50" | the count is a hint, not a total |
| attribute filters | at most 16; `in` at most 32 values | `MAX_ATTRIBUTES` (16) and `MAX_VARIANTS` (32) |
| text | at most 256 bytes | `MAX_QUERY_TEXT_LEN`, as `directory.search` |
| cursor | at most 160 bytes | a sort, a number and an intent id |
| price bounds | 0 to 10^15 | `MAX_DECLARED_VALUE_MINOR` |
| facets | at most 16 attributes × 32 values; at most 32 categories | so the facets stay a few KiB |
| stored thumbnail | at most 32,768 bytes, a JPEG that passes the thumbnail walk | `MAX_THUMB_BYTES` and the D2 rules |

- (a) As written.
- (b) Other values (say which).
- **Recommendation: (a).** Every value is an existing limit or follows from
  one, except the shop read limit, which the measurement sets.

#### Q7. Demo: does D4 add a story step?

- (a) One terminal step in story 70: after Bob's shop is set up, Alice's
  node runs `roymctl roym browse --shop "$BOB_SHOP_ADDR" --category
  clothing` and the story checks that the kurta and its facets print.
- (b) `- none: D5 shows browse in the Hub`, as task.md says.
- **Recommendation: (a).** It is one step in a story that already has the
  shop and the address, and it shows the command the slice adds.

#### Q8. One PR or two?

- (a) Two PRs, D4a (the shop side) and D4b (the directory side).
- (b) One PR.
- **Recommendation: (a).** D4a works alone: a shop can be browsed before a
  directory can.

### Owner answers (recorded 2026-12-04)

- **Q1, Q2, Q4, Q5: (a).** Review items P3 and P10 change Q1, Q2 and Q5,
  and P13 and P18 add to Q4. This plan has the changes:
  - Q1 and Q5 (P3): the price filter reads only the asked currency in SQL;
    the count of other currencies comes from its own capped read; the
    facets come from their own read, which leaves out the attribute filters
    (D-D4-3).
  - Q2 (P10): `index_text` stays in the directory; the shop's text test is
    its own small function, and the answer type says what it does.
  - Q4 (P13, P18): a missing `thumbnails` collection or an unreadable image
    gives a result with no `data`, never an error; the directory runs the
    D2 thumbnail walk on the bytes (D-D4-7).
- **Q3: (a), with the changes of P3.** The read limit is stated as it
  really works; every filter that has a column narrows the read in SQL.
- **Q6: (a), except the shop read limit** (P1, P2). Review round 2 found
  the directory row's "at most 299 rows" wrong (P27): an offering has up to
  8 index rows. Fix round 2 adds a cap of 800 rows per read; the 200
  offerings stay. This corrected a row the owner had accepted; **the owner
  accepted the 800-row cap on 2026-12-04.** The shop now has browse
  columns, so filters narrow its read too (P1), and step S4 measures the
  call on the WASM build before the limit is set (P2). The owner confirms
  the measured value in the D4a PR.
- **Q7: (a), with the step built in D4a, not D4b** (P16). D4b adds the
  `--directory` line to the same step.
- **Q8: (a), with the same step move.**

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
2. **The directory's wire verbs are also listed in a test constant.**
   `WIRE_REACHABLE_DIRECTORY_VERBS`
   ([trust_fixtures.rs:140](../../../../crates/roym_web/tests/dual_build_parity/trust_fixtures.rs#L140))
   lists four verbs. `every_directory_method_has_typed_input_and_output`
   ([contract.rs:104](../../../../crates/roym_web/tests/method_contract/contract.rs#L104))
   and scenario 118
   ([directory.rs:540](../../../../crates/roym_web/tests/dual_build_parity/directory.rs#L540),
   `scenario_118_exactly_four_directory_verbs_are_wire_reachable_parity`)
   compare the admit table with it. The comment at
   [api.rs:30](../../../../crates/roym_directory/src/api.rs#L30) says "The
   four methods". Step S10 adds `directory.browse` and renames them with no
   number (P11).
3. **The two-node probe lists methods by hand.**
   `a_stranger_reaches_only_the_shop_reads`
   ([roym_shop_e2e.rs:243](../../../../crates/substrate/tests/roym_shop_e2e.rs#L243))
   must also check `shop.browse`.
4. **The `shop-call` cap is on the raw answer.** `shop_call` compares
   `raw.len()` with the cap
   ([shop_call.rs:62](../../../../crates/roym_directory/src/app/shop_call.rs#L62)),
   and `raw` is the JSON-RPC answer with its frame. So the call cap for
   `shop.browse` is 800 KiB, and the page cut stays 768 KiB.
5. **The buyer's call has 2 seconds.** `shop_call` uses
   `DEFAULT_SOURCE_TIMEOUT_MS` (2,000 ms,
   [shop_call.rs:52](../../../../crates/roym_directory/src/app/shop_call.rs#L52)),
   as the shop change's deviation "SH-17: the time limit is 2 seconds"
   says. A stranger's `shop.browse` must fit in that, with the network
   time. Each `intents` row holds a signed envelope of up to 64 KiB, and the
   data layer returns whole rows, so a read of 500 rows can move 32 MB into
   the guest. Step S4 measures it (P2).
6. **The data layer has no sort and no rank.** `query` returns rows in id
   order; `$search` filters but does not rank
   ([text_match.rs:19](../../../../crates/data_db/src/text_match.rs#L19)).
   So `relevance` sorts as `newest` at the directory too, not only at the
   shop (a deviation, section 2.3), and the sort happens in the guest (Q3).
7. **A read stops only after a whole page.** `collect_search_candidates`
   ([search_ops.rs:338](../../../../crates/roym_directory/src/app/search_ops.rs#L338))
   checks the ceiling after each page of `PAGE_SIZE` (500) rows, and
   `directory.search`'s ceiling is 200
   ([search_ops.rs:227](../../../../crates/roym_directory/src/app/search_ops.rs#L227)).
   So it reads at least 500 rows when that many match. And the ceiling
   counts offerings, not rows: an offering has one index row per area (up
   to 8), so 200 offerings can be 1,600 rows. Browse reads 100 rows per
   page and also stops at 800 rows (Q6, P27).
8. **`$search` must not be inside `$or`, but may sit beside one.** The
   `$or` arm compiles its parts with `is_conjunct = false`
   ([filter.rs:162](../../../../crates/data_db/src/filter.rs#L162)), which
   refuses `$search` there. A category group becomes one `$or` of `$regex`
   clauses inside the top `$and`, next to the `$search` clause. `$regex`
   compiles to `LIKE '%…%'`
   ([filter.rs:335](../../../../crates/data_db/src/filter.rs#L335)); the
   stored `|code|` tokens keep the match exact
   ([directory.rs:239](../../../../crates/roym_core/src/directory.rs#L239)).
   A row with no `price_currency` gives `NULL` for `!=` and `=`, so the SQL
   part drops it whenever a price filter is asked.
9. **The taxonomy has no children helper in Rust.** `Taxonomy` has only
   `attribute(code)`
   ([taxonomy.rs:96](../../../../crates/roym_core/src/taxonomy.rs#L96)).
   The parent rule ("a child also has its group's attributes") is only in
   the Hub (`attributesFor`,
   [taxonomy.ts:104](../../../../crates/roym_web/ui/src/taxonomy/taxonomy.ts#L104)).
   The D3a deviation says "The Rust parent rule comes with D4's facets".
   The base taxonomy has 105 categories, 14 groups, at most 11 children in
   a group, and 6 attributes. Choice values are codes (`check_codes`). A
   `None` from `taxonomy::base()` is a build bug, and callers treat it as an
   internal error
   ([taxonomy.rs:24](../../../../crates/roym_core/src/taxonomy.rs#L24),
   [checks.rs:35](../../../../crates/roym_catalog/src/app/intent_ops/checks.rs#L35)).
10. **`IntentRow` has no browse fields.** It has `kind` and `status` but no
    category, price or attribute field
    ([intent_ops.rs:39](../../../../crates/roym_catalog/src/app/intent_ops.rs#L39)),
    and one literal builds it
    ([intent_ops.rs:157](../../../../crates/roym_catalog/src/app/intent_ops.rs#L157)).
    Without columns, a shop with more rows than the read limit could never
    show an offering past the limit, whatever the filter (P1).
11. **`Pages` always reads 500 rows.** `PAGE_SIZE = 500`
    ([paging.rs:17](../../../../crates/roym_core/src/paging.rs#L17)).
    `shop.browse` reads 50 rows per page and `directory.browse` 100, through
    a new `Pages::with_page_size`.
12. **The bounded outbound call has three copies.** `probe_info`
    ([client_sources.rs:85](../../../../crates/roym_directory/src/app/client_sources.rs#L85)),
    `publish_to_source`
    ([client_sources.rs:276](../../../../crates/roym_directory/src/app/client_sources.rs#L276))
    and `shop_call`
    ([shop_call.rs:29](../../../../crates/roym_directory/src/app/shop_call.rs#L29))
    each build the same `host.call(CallTarget::Service(..), interface,
    "invoke", [frame], CallOptions { .. })`. Their error handling differs,
    so the helper returns the raw `ProxyError` and each caller maps it.
13. **The publisher can read the thumbnail in one call.** `intent.image-get`
    ([image_ops.rs:403](../../../../crates/roym_catalog/src/app/image_ops.rs#L403))
    reads up to `READ_PART_BYTES` (262,144) per part, and a thumbnail is at
    most `MAX_THUMB_BYTES` (32,768)
    ([image.rs:22](../../../../crates/roym_core/src/image.rs#L22)). The
    thumbnail hash is not in `IntentGetOutput`
    ([method/catalog.rs:16](../../../../crates/roym_core/src/method/catalog.rs#L16)),
    so `publish_to_source` reads it from the payload it already holds. The
    D2 thumbnail walk is `image::scan_thumbnail`
    ([scan.rs:16](../../../../crates/roym_core/src/image/scan.rs#L16)).
14. **A publish can be replayed.** `publish` says "Any verified caller can
    replay the current envelope"
    ([publication_ops.rs:208](../../../../crates/roym_directory/src/app/publication_ops.rs#L208)).
    So a publish with no thumbnail must not delete a stored one for the same
    signed image (P4). The withdraw path returns early, before any
    thumbnail code
    ([publication_ops.rs:199](../../../../crates/roym_directory/src/app/publication_ops.rs#L199)).
15. **The area match is per index row today.** `refine_by_offering`
    ([search_ops.rs:378](../../../../crates/roym_directory/src/app/search_ops.rs#L378))
    computes `AreaMatch` for a row with one area. The shop needs the best
    match over an offering's list of areas. Step S1 moves the rule to
    `roym_core::browse::area_match(query, areas)`, and the directory calls
    it with one area.
16. **The buyer's node already checks a directory's claims for `find`.**
    The federated query library takes identity from the verified payload
    and computes the membership verdict on this node, "never the source's
    own claim" (`membership_of`,
    [merge.rs:276](../../../../crates/roym_federated_query/src/merge.rs#L276);
    `membership_words`,
    [find.rs:43](../../../../apps/roymctl/src/commands/roym/find.rs#L43)).
    A browse answer needs the same (P5).
17. **A search by a category group finds nothing today.** Backlog row
    ([deferred-backlog.md:610](../../deferred-backlog.md)): each category
    is matched exactly. Fixing it in `directory.search` changes that
    method's answers (section 4).
18. **One directory only.** The federated query library runs only
    `directory.search` ([deferred-backlog.md:632](../../deferred-backlog.md),
    M08F). SH-13 asks for one directory, so D4 adds a call to one named
    source, not a federated browse.
19. **A living doc is already wrong.**
    [system-architecture.md:1159](../../../system-architecture.md) says
    "`transaction` and `catalog` cannot be called by another node". That is
    false since D2 (`shop.image`). D4 fixes it with the other living-doc
    lines (section 9).
20. **Attribute values are typed.** `AttributeScalar` is untagged: a
    string, an integer or a boolean
    ([attributes.rs:25](../../../../crates/roym_core/src/intent/attributes.rs#L25)).
    A command line gives text, so `roymctl` needs the attribute's type
    (P14).

### 2.3 Deviations written now

The rows below differ from the change docs. Each is written now in the
`## Deviations` section of the doc that owns it, in a block "Written when
the D4 plan was written (2026-12-04)", with the owner's answers under it.

- [roym-shop](../../changes/roym-shop/change.md):
  - SH-11: the exact query type and its bounds (D-D4-1, Q6).
  - SH-12: the shop stores browse columns and its read is narrowed in SQL
    (P1); the text test (Q2 (a)); the read limit set by measurement (P2).
  - SH-13: `relevance` sorts as `newest` at the directory too; up to three
    reads per call (results, facets, currency count) and their limits (Q3,
    Q5, P3); attribute `range` filters and text-valued attributes are tested
    in the guest only; facets only for choice and yes-no attributes.
  - SH-14: a result is the signed envelope at both places (not a
    projection), plus `variant_ids` and `thumb { hash, source, data? }`; the
    membership evidence is sent once per issuer; the trust rule (D-D4-9):
    the client takes every field from the verified payload, runs the
    evaluator again, checks the thumbnail hash and computes the membership
    verdict itself; facet counts are the source's claim.
  - SH-4: the thumbnail in `PublishInput`; checked against the first
    image's `thumb_hash`, 32,768 bytes and the thumbnail walk; kept on a
    publish with no thumbnail when the signed hash is the same; not in the
    directory's backup.
  - SH-17: `shop.browse` cap 800 KiB.
  - New: `directory.browse-source`, the local method that calls one source
    and checks its answer.
  - New: a browse query tells the asked shop or directory the buyer's text
    and area (P20).
  - IM-3 note: M08F adds `include_unpriced` and `include_remote` (P19).
  - Open question 1 answered (Q1 (a)).
- [roym-intents](../../changes/roym-intents/change.md): IN-15 for
  `shop.browse` (the read limit; no `ensure_*`; a node with no `intents`
  collection answers an empty page; the second read checks the row again);
  IN-17's bumps (`catalog` 11, `directory` 10); the names table gains
  `directory.browse` and `directory.browse-source`.

## 3. What D4 meets

### 3.1 Criteria

| Criterion | Owner doc | Part | How D4 meets it |
| --- | --- | --- | --- |
| SH-4 | shop | all | `PublishInput.thumbnail`; the directory checks it and stores it in `thumbnails`; a browse result with `thumbnails: true` carries it. |
| SH-11 | shop | all | `roym_core::browse::BrowseQuery` and its checks (D-D4-1). |
| SH-12 | shop | all | `shop.browse` on `catalog`, with browse columns on `intents` (D-D4-5). |
| SH-13 | shop | one directory | `directory.browse` with browse columns, the evaluator and facets (D-D4-6). Many directories is M08F. |
| SH-14 | shop | all | `BrowseResult` carries the envelope, `variant_ids` and `thumb`; `directory.browse-source` and `roymctl` check each result (D-D4-9). |
| SH-15 | shop | `roymctl` | `roymctl roym browse` and its tests. The Hub part is D5. |
| SH-17 | shop | `shop.browse` | `SHOP_CALL_METHODS` gains `("shop.browse", 819_200)`. |
| IN-6 | intents | `shop.browse` | `kind: want` answers an empty page. |
| IN-14, IN-15 | intents | `shop.browse` | The admit row; the bounds of D-D4-5; the probe tests. |
| IN-17 | intents | D4's bumps | `catalog` 11, `directory` 10 (section 3.2). |

Not in D4: the shop page, the filter panel, the results list and the two
actions on a result (D5, SH-15 Hub part, SH-16); browse across many
directories (M08F); the matching change's use of the query (M08F).

### 3.2 `SCHEMA_VERSION` (IN-17)

The rule of the D1 plan, section 3.3: a service bumps when a stored row
that it writes changes its shape.

| Service | Today | D4 | Why |
| --- | --- | --- | --- |
| `catalog` | 10 ([app.rs:33](../../../../crates/roym_catalog/src/app.rs#L33)) | 11 | `IntentRow` gains the browse columns (P1). An older bundle is refused, as for every earlier bump. A row saved before the bump has no columns, so a filtered browse does not find it until the offering is saved again; the product is not released, so there is no migration. |
| `directory` | 9 ([directory.rs:24](../../../../crates/roym_core/src/directory.rs#L24)) | 10 | the index row gains the browse columns and the projection; a new collection `thumbnails`. `reindex` rebuilds the index rows from the stored envelopes. |
| `profile`, `transaction`, `scheduling`, `conversation`, `web` | — | — | nothing stored changes |

Tests compare with the constant, never a literal (D3a review R10, R14).

## 4. Behaviour-change audit

**Wire changes (between nodes).**

- `catalog`'s admit table gains `shop.browse` (`Open`). Input
  `BrowseQuery`; answer `BrowseOutput` (D-D4-1, D-D4-4). It reads only the
  owner's current active offerings and never a want (IN-15).
- `directory`'s admit table gains `directory.browse` (`Open`). Same input
  and answer. The answer also carries each issuer's membership evidence
  once, in `issuers`.
- `directory.search`: a category that is a taxonomy group now also matches
  its children (D-D4-7). A search by a child or by a code that is not in the
  taxonomy matches as before.
- `directory.publish`'s input gains an optional `thumbnail` (base64url of
  the first image's thumbnail). An older directory ignores it (the input
  type never refuses unknown fields,
  [method/directory.rs:14](../../../../crates/roym_core/src/method/directory.rs#L14)).
  A newer directory refuses a wrong one with `thumbnail-mismatch` and
  writes nothing: the whole publish is refused (D-D4-8).
- `directory.shop-call` accepts `shop.browse` (cap 819,200 bytes).
- A browse query sends the buyer's `text` and `area` to the shop or
  directory that is asked (P20).

**Local method changes.**

- New on `directory`, local and owner-only:
  `directory.browse-source { source, query }`. It calls
  `directory.browse` at one directory and returns the answer unchanged,
  plus one check per result made on this node (D-D4-9).
- `directory.publish-to-source` reads the first image's thumbnail with one
  more sibling call (`intent.image-get`) and sends it. An offering with no
  image sends none. A refused read sends none and the publish still runs.
- `intent.set`, `intent.withdraw` and `catalog.import` write the browse
  columns on every `intents` row.

**Visible behaviour changes.** None in the Hub. `roymctl roym browse` is a
new command.

**Stays the same.** `directory.search`'s input and answer shapes, and the
row type it reads (it ignores the new fields, P22); `directory.find`;
`shop.image` and `shop.resolve`; every existing refusal code; the
publication limit (a thumbnail does not count); the Hub; the signed
offering.

**Grows with no cap.** A directory now stores up to 32 KiB more per
offering. The backlog row "A directory's storage per member has no total
cap" ([deferred-backlog.md:667](../../deferred-backlog.md)) already records
this; step S12 adds the thumbnail to its text. Each index row also holds
the projection, and an offering has one row per area (at most 8). The
projection does not repeat the areas (the row has its own). Step S8
measures the largest row and puts the number in the PR (P22).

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
  (D3b review P1).
- `BrowseQuery::check(&self) -> Result<(), BrowseQueryError>` runs every
  bound of Q6 before any filter is built, in this order (the unit tests
  follow it): `kind`, `category` (a token, `valid_token`,
  [intent.rs:274](../../../../crates/roym_core/src/intent.rs#L274)),
  `attributes` (count, codes, `in` size, a `Range` needs `min` or `max`,
  `min <= max`), `price` (a currency code, bounds, `min <= max`), `area`
  (the checks of `validate_search_query`,
  [search_ops.rs:263](../../../../crates/roym_directory/src/app/search_ops.rs#L263),
  which move here so both services call them), `text` (length), `sort` (a
  price sort needs `price.currency`), `page.size`, `page.cursor` (parses,
  and names the same sort).
- One refusal code for every bound: `browse-query` (`-32602`), with
  `data.field` naming the field (`category`, `attributes`, `price`,
  `area`, `text`, `sort`, `page.size`, `page.cursor`).
- The doc comment of `text` says what each place does: a lowercase
  substring test over titles and summaries at a shop, the folded text
  search at a directory. A client then promises no more than that.
- **IM-3 (P19).** The matching change's hard filters differ in two rules: a
  quote-only offering passes a budget test, and a remote offering (no
  service area) passes an area test. D4 adds neither. M08F adds two
  optional fields, `include_unpriced` and `include_remote`, both false by
  default, so no wire change breaks and the evaluator stays one function.
  The shop change records this note.

### D-D4-2. Browse columns, the projection and the evaluator

```rust
/// Stored next to each offering at both places; the data layer filters on them.
pub struct BrowseColumns {
    pub categories: String,                // "|kurta|scarf|", as `category_tokens`
    pub attr_tokens: String,               // "|fabric=cotton|size=l|size=m|"
    pub price_currency: Option<String>,
    pub price_min_minor: Option<i64>,      // lowest amount, offering and variants
    pub price_max_minor: Option<i64>,      // highest amount
}
impl BrowseColumns { pub fn from_payload(payload: &IntentPayload) -> Self }

pub struct BrowseItem {
    pub intent_id: String,
    pub issued_at_secs: u64,
    pub categories: Vec<String>,
    pub price: Option<ItemPrice>,          // { currency, amount_minor: Option<i64> }
    pub attributes: Vec<AttributeValue>,
    pub variants: Vec<ItemVariant>,        // { variant_id, amount_minor, attributes }
    pub thumb_hash: Option<String>,        // images[0].thumb_hash
}
impl BrowseItem { pub fn from_payload(payload: &IntentPayload, issued_at_secs: u64) -> Self }
pub fn evaluate(query: &BrowseQuery, taxonomy: &Taxonomy, item: &BrowseItem, areas: &[Area], skip: Skip) -> Verdict
```

- **Attribute tokens.** One token `code=value` for each attribute value of
  the offering and of every variant, when the value's text form is a token:
  a number in decimal, a yes-no as `true` or `false`, a string only when it
  passes `valid_token` (choice values are codes, so they always do). A
  free-text value gets no token and is tested in the guest only. The tokens
  are a superset: a row passes the SQL part when some variant has the
  value, and the evaluator then applies the exact variant rule.
- **`Verdict`** is `NoMatch`, `OtherCurrency`, or `Match { variant_ids,
  sort_amount }`. `skip` names one filter to leave out (for facets).
- **Taxonomy (P9).** The evaluator takes `&Taxonomy`. Both services read
  `taxonomy::base()` and answer `internal_error` when it is `None`, as
  `catalog`'s save check does.
- **Category.** The item matches when one of its categories is the asked
  code, or the asked code is a group and the item's category is one of its
  children (`Taxonomy::children`).
- **Variants.** An offering with variants matches when at least one variant
  passes every variant-level test at once: each attribute filter (checked
  against the variant's own value for that code, else the offering's value)
  and the price range (the variant's amount). `variant_ids` lists every
  variant that passes. An offering with no variants is tested with its own
  attributes and `price.amount_minor`. This is the shop change's variant
  price rule ("Variants"), extended to attributes, so "size L, at most 500"
  never matches an offering whose L costs 900 and whose S costs 400.
- **Typed values.** `Eq`/`In` compare `AttributeScalar` values exactly;
  `Range` matches only a `Number`. A value of another type never matches
  (the D3a rule).
- **Price.** No price filter: everything matches. A price filter: an item
  with no amount never matches; an item in another currency gives
  `OtherCurrency` (Q1 (a)). `sort_amount` is the lowest matching amount.
- **Area.** `area_match(query, areas)` returns the best `AreaMatch` or
  `None`. It is the rule of `refine_by_offering`, moved here. The shop
  passes the payload's service areas; the directory passes the row's one
  area. The projection holds no areas (P22).
- **Text.** Not in the evaluator. At the shop it is a lowercase substring
  test (`browse::text_contains`) over the title, the summary and each
  translation's title and summary, before the evaluator. At the directory
  it is `$search` in SQL over the existing index text. `index_text` stays
  in the directory (P10): it adds the shop name and the category codes,
  which the shop test does not use.
- **Kind.** `kind: want` answers an empty page before any read (IN-6).

### D-D4-3. The reads (one plan for both places)

`browse::reads(query, taxonomy) -> Reads` builds the data-layer filters
from the browse columns. Both services run the same `Reads`, each over its
own collection and with its own limit. This is the fix of P1 and P3: every
filter that has a column narrows the read, so narrowing a query reaches
more offerings.

```rust
pub struct Reads {
    pub results: Value,              // every filter that has a column
    pub facets: Option<Value>,       // without attribute filters, category widened to its group
    pub other_currency: Option<Value>, // the result filter, with `price_currency != C` and no range
}
```

- **The result read.** Clauses: `status = active`, `kind = offer` (shop) or
  the listed window (directory, the base clauses of `build_search_filter`);
  the category (`$regex` on `categories`, a group as one `$or` of its own
  and its children's tokens, D-D4-7); each `eq` and `in` attribute filter
  whose values are tokens (`$regex` on `attr_tokens`, `in` as an `$or`);
  the price (`price_currency = C`, `price_max_minor >= MIN`,
  `price_min_minor <= MAX`); the area clauses (directory only); `$search`
  for text (directory only). A `range` filter, a non-token value and the
  shop's text stay in the guest.
- **The facet read** (Q5 (a)). It exists only when the query has an
  attribute filter or names a child category; otherwise the result read
  already holds the facet rows, and it is used again. It leaves out every
  attribute filter and widens a child category to its group, so it holds
  the rows each facet needs. In the guest, the count for each attribute
  facet evaluates every row with that attribute's filter skipped.
- **The currency count read** (Q1 (a)). It exists only when the query has a
  price filter. It counts distinct offerings up to 50 that match every
  other filter, have an amount, and are in another currency. The answer
  says `skipped_currency: { count, at_least }`, where `at_least` is true
  when the read stopped at 50.
- **Limits and truncation.** Each read stops after the page in which its
  distinct count reaches its limit (Q6). The answer says which read
  stopped: `truncated: { results, facets }`. The doc comment of each field
  says what it means for the client: "the results (or facets) cover only
  the offerings read. A narrower category, `eq` or `in` attribute or price
  reaches more; a narrower text or `range` does not at a shop, and a
  narrower `range` does not at a directory" (P24).
- **Limits per read.** At a shop: the measured read limit (D-D4-5). At a
  directory: 200 distinct offerings or 800 index rows, whichever comes
  first (Q6, P27).
- **The largest query (P26).** 16 attribute filters with 32 `in` values
  each is 512 `LIKE` terms and 1,024 bound parameters in one statement,
  in each of up to three reads. The nesting depth is 3, under the data
  layer's `MAX_FILTER_DEPTH` (10). The test
  `the_largest_query_compiles_and_answers` runs it at both places and the
  PR records its time. If it takes more than 200 ms, `BrowseQuery::check`
  also caps the total number of `in` values (for example 64), and the
  owner confirms the new bound in the PR.
- **Second read of a page row (P12).** After the page is chosen, each
  service reads the envelope of each result again by id, and keeps the
  result only when the row is still an active offering with the same
  `record_id` (shop) or still the same publication (directory). A row that
  changed is skipped, not the page.

### D-D4-4. The answer, facets, sort, cursor and byte cut

```rust
pub struct BrowseOutput {
    pub results: Vec<BrowseResult>,
    pub facets: Facets,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub issuers: BTreeMap<String, MembershipEvidence>, // directory only, once per issuer
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
    pub truncated: Truncated,              // { results, facets }
    pub skipped_currency: SkippedCurrency, // { count, at_least }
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
}
pub struct Facets { pub categories: Vec<FacetCount>, pub attributes: Vec<AttributeFacet> }
```

- **One `Page` builder** in `roym_core::browse::page` that both services
  call: give it the matched items with their verdicts, the query and the
  taxonomy; it sorts, finds the cursor position, and returns the ids of
  the page in order. The service then reads the envelopes (and
  thumbnails) for those ids only, and calls `fill_page`, which adds
  results until the next one would pass 768 KiB **with the facets, the
  `issuers` map and the frame counted**.
- **Membership once per issuer (P8).** A directory result carries no
  evidence. `issuers` maps each issuer DID on the page to its evidence (up
  to 4 credentials, the revocations and up to 8 decisions). The client
  looks up the evidence by the issuer of the verified envelope. The doc
  comment of `issuers` says that one issuer's evidence is sent once but is
  judged once per result, because the verdict depends on the offering
  (its categories and areas) (P25).
- **The cursor (P7).** The cursor is the position of the last result in the
  page: `"<sort>.<key>.<intent_id>"`, for example
  `newest.1764800000.3f2a…`. The next page starts strictly after it. A size
  cut and a byte cut use the same code. A new offering published between
  two calls can appear or move; the cursor stays valid.
- **A page always moves forward.** An envelope is at most 64 KiB, a
  thumbnail in base64 about 44 KiB, one issuer's evidence at most what
  `MembershipEvidence`'s caps allow, and the facets a few KiB, so the first
  result always fits. A unit test builds the largest of each and checks it.
  Step S8 measures one real result with typical evidence and writes the
  number in the PR.
- **Sort.** `newest` and `relevance`: `issued_at_secs` descending, then
  `intent_id`. `price-asc`/`price-desc`: `sort_amount`, then `intent_id`.
  The order is total, so a cursor is stable.
- **Facets (Q5 (a)).** The facet list: the attributes of the asked category
  in taxonomy order (with the group's attributes, the Rust parent rule),
  then any other choice or yes-no attribute the rows carry, up to 16
  attributes × 32 values. Number and text attributes have no facet. Each
  matching offering counts once per distinct value it has (offering-level
  or any matching variant). The category facet: with a group asked, the
  count per child; with no category, the count per group; with a child
  asked, the count per child of its group with the category filter
  skipped. The doc comment says facets cover only the rows of the facet
  read.
- **Thumbnails (Q4 (a)).** `thumb` is `{ hash, source: "shop" }` without
  `thumbnails: true`. With it, the shop adds `data` from its image store;
  the directory adds `data` and `source: "directory"` when it holds a copy,
  else `source: "shop"`. A thumbnail that cannot be read (no image row, no
  `thumbnails` collection) gives a result with no `data`, never an error
  (P13).

### D-D4-5. `shop.browse` on `catalog` (SH-12, IN-15)

New file `crates/roym_catalog/src/app/browse_ops.rs`:

1. `query.check()`; `kind: want` answers an empty page; the taxonomy, or
   `internal_error`.
2. No `ensure_*`: a node with no `intents` collection answers an empty
   page (`CollectionNotFound`), as `owner_row_serves` already does for
   images ([shop_ops.rs:138](../../../../crates/roym_catalog/src/app/shop_ops.rs#L138)).
3. `IntentRow` gains the `BrowseColumns` fields (flattened, each with
   `#[serde(default)]`, so a row saved before the bump still loads). Two
   places fill them, both from the verified payload with
   `BrowseColumns::from_payload`:
   - the one literal that builds the row
     ([intent_ops.rs:157](../../../../crates/roym_catalog/src/app/intent_ops.rs#L157)),
     used by `intent.set` and `intent.withdraw`;
   - `catalog.import`, which writes a bundle's row JSON as it is: a new
     `stamp_browse_fields`, next to `stamp_image_fields`
     ([backup.rs:152](../../../../crates/roym_catalog/src/app/backup.rs#L152)),
     overwrites the bundle's columns, so they never come from the bundle
     (P23).
   `catalog` bumps to 11.
4. The reads of D-D4-3 with `Pages::with_page_size(50)`. For each row:
   parse the envelope and its payload (no signature check: this node wrote
   and verified the row), apply the text test, build the `BrowseItem`, and
   drop the envelope.
5. The `Page` builder; then the second read of each page row (D-D4-3) and,
   when asked, one image-store read per thumbnail (the same `read_part` as
   `intent.image-get`,
   [image_ops.rs:419](../../../../crates/roym_catalog/src/app/image_ops.rs#L419)).
6. It writes nothing, calls no other service and returns no want, draft,
   withdrawn or older version (IN-15).

**The read limit is measured (P2).** Step S4 adds
`shop_browse_of_the_read_limit_of_large_offerings_answers_inside_the_call_limit`:
it stores as many offerings as the read limit, each as large as the save
limits allow (32 variants, 8 images, translations), and makes one
`shop.browse` with no filter through `directory.shop-call` on the WASM
build. The test asserts the call answers in at most 1 second (half of the
2-second call, which leaves room for the network). Start at 500. If it does
not fit, lower the limit until it does. If even 200 does not fit, store the
columns and the projection in their own small collection (`intent_browse`,
no envelope), written in the same write as the `intents` row, so a read no
longer moves the envelopes; that is a deviation of SH-12. The PR records
the time and the chosen limit, and the owner confirms it.

### D-D4-6. `directory.browse` (SH-13)

New file `crates/roym_directory/src/app/browse_ops.rs`. It reuses the
search pipeline, which becomes `pub(super)` where needed:

1. `query.check()`; `kind: want` answers an empty page; the taxonomy, or
   `internal_error`; `ensure_search_index` and the prune, as `search` does.
2. The reads of D-D4-3, with `collect_search_candidates` given a page size
   (100 for browse; `directory.search` keeps 500, so its behaviour does
   not change) and the limit 200; then `refine_by_offering`,
   `standing_by_issuer` and `listed` (a suspended or unlisted member's
   offering is never in an answer); then the evaluator on each row's
   `browse` item with the row's area.
3. The `Page` builder; then the second read of each page row (one `get` of
   `PublicationRow` per result, as `hits_with_envelopes` does,
   [search_ops.rs:507](../../../../crates/roym_directory/src/app/search_ops.rs#L507)),
   and the thumbnails when asked (one `get` per result; a missing
   `thumbnails` collection means no copy, with no schema write on this
   anonymous path).
4. **Index rows (P22).** The rows are written with a new type
   `BrowseIndexRow`, which holds the fields of `SearchIndexRow`, the
   `BrowseColumns` and `browse: BrowseItem` (no areas).
   `build_index_rows`
   ([search_ops.rs:112](../../../../crates/roym_directory/src/app/search_ops.rs#L112))
   builds it. `directory.search` keeps reading `SearchIndexRow`, which
   ignores the new fields, so its answers do not change. **Every writer
   uses the full type.** `rewrite_listed_windows`
   ([search_ops.rs:487 to 495](../../../../crates/roym_directory/src/app/search_ops.rs#L487)),
   which runs on every standing change
   ([standing.rs:212](../../../../crates/roym_directory/src/app/standing.rs#L212)),
   reads and writes `BrowseIndexRow`. With the slim type it would drop the
   attribute tokens, the price columns and the projection on the write
   (P22). Only the read paths of `directory.search` use `SearchIndexRow`.

### D-D4-7. A category group finds its children (backlog row :610)

`roym_core::taxonomy` gains:

```rust
impl Taxonomy {
    pub fn is_group(&self, code: &str) -> bool;
    pub fn children(&self, group: &str) -> impl Iterator<Item = &str>;
    pub fn group_of(&self, code: &str) -> Option<&str>;
    pub fn attributes_for(&self, category: &str) -> Vec<&AttributeDef>; // the parent rule
}
```

In `directory.search`, `directory.browse` and `shop.browse`, a category
that is a group becomes `{ "$or": [ {categories: {$regex: "|g|"}},
{categories: {$regex: "|c1|"}}, … ] }` (at most 12 terms with the base
taxonomy). The expansion happens at query time with this node's taxonomy,
so a taxonomy update needs no reindex. `directory.search` keeps its AND
across several categories: each category becomes its own clause, expanded
or not.

### D-D4-8. The thumbnail at the directory (SH-4)

- `PublishInput` gains `thumbnail: Option<String>` (base64url, no padding).
- **The check** runs in `publish` after the withdraw return
  ([publication_ops.rs:199](../../../../crates/roym_directory/src/app/publication_ops.rs#L199)),
  so a withdraw never reads a thumbnail, and before any write. The
  payload's `images[0].thumb_hash` exists; the decoded bytes are at most
  32,768; their SHA-256 equals the hash; `image::scan_thumbnail` accepts
  them (no metadata, the D2 rules); and the scan's `media_type` is
  `MediaType::Jpeg`, as `intent.image-put` requires
  ([image_ops.rs:216](../../../../crates/roym_catalog/src/app/image_ops.rs#L216)),
  because `scan_thumbnail` also accepts a PNG or a WebP (P18). A failure refuses the
  whole publish with `thumbnail-mismatch` (`-32602`, with `data.reason`:
  `no-image`, `too-large`, `hash`, `type`) and writes nothing (P6). The
  publisher reads the bytes from its own content-addressed store, so a
  mismatch is a caller error.
- New file `thumbnail_ops.rs` owns the collection `thumbnails`, keyed by
  `intent_id`: `{ record_id, hash, data, received_at_secs }`.
- **Keep or delete (P4).** A publish with a thumbnail stores it, also on
  the same-version free refresh (so a first publish from an older node,
  then a refresh from a newer one, gets the picture). A publish with no
  thumbnail keeps the stored row when the payload's `images[0].thumb_hash`
  equals the stored `hash`, and sets the row's `received_at_secs` to the
  publication's. It deletes the row only when the new version has no image
  or a different `thumb_hash`. So a replay of the current envelope with no
  thumbnail changes nothing.
- **Deletes (P13).** `delete_for(intent_id)` runs at `withdraw_publication`
  ([publication_ops.rs:380](../../../../crates/roym_directory/src/app/publication_ops.rs#L380))
  and `unpublish` (:600). The retention prune
  (`prune_expired_publications_now`, :567) deletes thumbnail rows by their
  own `received_at_secs`, with the same floor as the publications, because
  it deletes by time, not by id. `import` deletes every `thumbnails` row
  before it rebuilds the index.
- Not in the directory's backup: a restored directory has no thumbnails
  until each offering is published again, and its results say
  `source: "shop"` meanwhile. A backlog row records it.
- `publish_to_source` reads the thumbnail: it parses the payload of the
  envelope it already has, takes `images[0].thumb_hash`, and calls
  `intent.image-get { hash, offset: 0 }` on `catalog`. A refused or failed
  read sends no thumbnail and the publish runs.

### D-D4-9. Reaching a shop and a directory, and checking the answer (SH-14, SH-17)

- `SHOP_CALL_METHODS` gains `("shop.browse", 819_200)`
  ([method/shop.rs:99](../../../../crates/roym_core/src/method/shop.rs#L99)).
  `directory.shop-call` still returns the answer unchanged (SH-17).
- **One bounded outbound call.** New `remote_call.rs` in the directory's
  `app/`: `call_remote(host, target, service, frame, idempotent) ->
  Result<String, ProxyError>` with the 2-second limit. `probe_info`,
  `publish_to_source` and `shop_call` use it; so does the new method.
- **The trust rule (P5).** A browse answer has the signed envelope and
  fields the source adds (`intent_id`, `record_id`, `issued_at_secs`,
  `variant_ids`, `area_match`, `thumb`, the facets, `issuers`). A client
  trusts only the envelope. One pure function in `roym_core`,
  `browse::check_result(query, taxonomy, verified_payload, result) ->
  ResultCheck`, does the rest:
  - takes the id, the title, the price and the variants from the verified
    payload, never from the wrapper;
  - runs `evaluate` on `BrowseItem::from_payload` again and sets
    `matches_query`; a `variant_id` that is not in the payload, or does not
    match, is dropped;
  - checks that `thumb.data` hashes to the payload's
    `images[0].thumb_hash`; otherwise `thumb_ok: false` and no picture
    (the SH-3 rule).
  The facet counts are the source's claim. Every printout and doc labels
  them so.
- `directory.browse-source { source, query }` (local; `deny_unknown_fields`):
  the source must be a DID of at most `MAX_SHOP_ADDRESS_LEN` bytes; the
  query is checked with `query.check()` before the call; one `call_remote`
  to `directory.browse`; an answer over 819,200 bytes answers
  `source-answer-too-large`; a failed call answers `source-unreachable`
  (`-32603`, with `reason`, as `shop-unreachable` does). It then checks
  each result on this node, as `directory.find` does: the envelope's
  signature (the same check `publish` runs), `check_result`, and the
  membership verdict with `membership::evaluate` over the evidence in
  `issuers`, with the same inputs as `membership_of`
  ([merge.rs:276](../../../../crates/roym_federated_query/src/merge.rs#L276)).
  Its answer is `{ answer, checks }`: the source's answer unchanged, and
  one `ResultCheck` per result in the same order.
- **The cost of `browse-source` (P25).** It runs inside one guest call
  of 5 seconds: the outbound call (up to 2 seconds), then up to 50
  signature checks and 50 membership verdicts. `membership::evaluate`
  ([membership.rs:488](../../../../crates/roym_core/src/membership.rs#L488))
  is the only entry: one call verifies the issuer's credentials,
  revocations and decisions and judges the offering. So each result runs
  `evaluate` once, with its own offering: about 20 signature checks, so
  about 1 ms, and about 50 ms for a full page. D4 does not split
  `evaluate`. If the two-node test shows the page is too slow, the named
  fallback is a step that splits `evaluate` into a check part (once per
  issuer) and a judge part (once per result), recorded as a deviation. A
  `ResultCheck` is
  about 200 bytes, so 50 of them add about 10 KB to an answer of at most
  819,200 bytes, under the Hub route's 1,048,576. The two-node test
  measures both (section 7.1).
- For a shop, the buyer's client runs the same checks itself: `roymctl`
  verifies with `intent.verify` and calls `check_result` (D-D4-10). D5
  decides how the Hub does it for a shop.
- **Privacy (P20).** A browse query sends the buyer's `text` and `area` to
  the shop or directory that is asked. `roymctl` asks only when the person
  runs the command. For D5, the Hub calls only after a person's action, as
  "SH-14, early: on a tap" says for photos. The developer guide says so.
- No new route row: `directory.` already routes to `directory` as
  owner-only ([router.rs:60](../../../../crates/roym_core/src/router.rs#L60)).

### D-D4-10. `roymctl roym browse` (SH-15, `roymctl` part)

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
- **Typed values (P14).** For a code the taxonomy knows, `build_query`
  reads its type from `taxonomy::base()`: a number parses as an integer, a
  yes-no as `true` or `false`, a choice or text stays text. An unknown code
  sends text. A value that does not parse as its type is refused before any
  call.
- `--shop` calls `directory.shop-call { shop_address, method: "shop.browse",
  input }`, then verifies each result with `intent.verify` on the local
  `catalog` and runs `check_result`. `--directory` calls
  `directory.browse-source` and prints its `checks`.
- It prints one line per result from the verified payload (title, price or
  "from" price, matching variants, area match, thumbnail source), with
  "not verified", "does not match the query", "picture does not match" or
  the membership verdict (as `membership_words`) when a check fails. Then
  the facets, under the heading "counts as the source says", `truncated`,
  `skipped_currency` ("3 more in another currency", or "at least 50") and
  the next cursor. `--json` prints the answer unchanged, for scripts.

## 6. Step-by-step changes

Each step builds, and its tests pass, before the next starts. Run
`mise run build:roym` before any parity run. D4a is steps S0 to S6; D4b is
steps S7 to S12.

### 6.0 Step S0 — Start the branch

After #413 merges: `git switch main && git pull`, then
`git switch -c feat/m08d-d4a-browse`. Check that the links of this plan
still point at the right lines. Record the component sizes at that commit
with `mise run build:roym` (section 7.4); these are the "before" sizes
(D3a review R3).

### 6.1 Step S1 — `roym_core`: taxonomy helpers, moves and paging

- `Taxonomy::{is_group, children, group_of, attributes_for}` with unit
  tests (a group, a child, an unknown code, the parent rule).
- Move the area checks of `validate_search_query` to `BrowseQuery::check`'s
  helpers, and the per-row area rule of `refine_by_offering` to
  `browse::area_match`. The directory calls them. No behaviour change: the
  directory's tests pass unchanged. `index_text` does not move (P10).
- `Pages::with_page_size(n)`.

### 6.2 Step S2 — `roym_core`: the query, the columns, the projection and the evaluator

`browse.rs` (types, `check`), `browse/columns.rs` (`BrowseColumns`),
`browse/item.rs` (`BrowseItem::from_payload`, `text_contains`),
`browse/eval.rs` (`evaluate`, `area_match`), `browse/reads.rs` (`reads`).
Unit tests in `browse/tests/*.rs` (section 7.1).

### 6.3 Step S3 — `roym_core`: facets, sort, cursor, byte cut and the check

`browse/facets.rs`, `browse/page.rs` (`Page` builder, cursor,
`fill_page`), `browse/check.rs` (`check_result`). `SHOP_CALL_METHODS`
gains `shop.browse`, with a test that the cap is 819,200 and above the page
cut.

### 6.4 Step S4 — `catalog`: browse columns and `shop.browse`

`IntentRow` gains the columns; `catalog` 11. `browse_ops.rs` (D-D4-5); the
method table row; the admit row. Then the measurement of D-D4-5, which sets
the read limit. Contract tests in a new `contract_browse.rs`; the count
21 → 22; method shape snapshot `shop_browse.json`; parity scenarios 319 to
323 in a new `dual_build_parity/browse.rs`; `roym_shop_e2e.rs`'s probe adds
`shop.browse`; `roym_browse_e2e.rs` with its shop test.

### 6.5 Step S5 — `roymctl roym browse --shop`

`browse.rs` (D-D4-10) with the `--shop` path; canned-reply unit tests; a
`cli_args.rs` help test.

### 6.6 Step S6 — Story 70 and D4a close-out (Q7 (a), P16)

One step after Bob's shop is set up: Alice's node runs
`roymctl roym browse --shop "$BOB_SHOP_ADDR" --category clothing` through
`ctlOut`, and the story checks that the kurta's title and a `fabric` facet
line print. The step opens no screen, so its title says it is a terminal
step. The shop change's demo list names story 70 for D4. Then step S12's
docs for the D4a parts, `mise run verify`, and the D4a PR.

### 6.7 Step S7 — `directory`: one outbound call

Cut `feat/m08d-d4b-browse` from `main` after D4a merges. `remote_call.rs`;
`probe_info`, `publish_to_source` and `shop_call` use it. No behaviour
change: parity 298 to 303 and 317 pass unchanged.

### 6.8 Step S8 — `directory`: index rows, category groups, schema 10

`BrowseIndexRow`; `build_index_rows` fills it; `DIRECTORY_SCHEMA_VERSION`
10; the category expansion in `build_search_filter` (D-D4-7) with its
parity scenario. `rewrite_listed_windows` moves to `BrowseIndexRow`
(P22). Measure the largest index row and one result with typical
evidence, and write both numbers in the PR, with the largest row times
800 (the most rows one read holds, P27) (P8, P22).

### 6.9 Step S9 — `directory`: the thumbnail

`PublishInput.thumbnail`; the check in `publish`; `thumbnail_ops.rs`; the
keep rule; the deletes and the prune; `import`; `publish_to_source` sends
it.

### 6.10 Step S10 — `directory`: `directory.browse` and `directory.browse-source`

`browse_ops.rs` (D-D4-6); `browse-source` with its checks (D-D4-9); the
method table and admit rows; the count 36 → 38;
`WIRE_REACHABLE_DIRECTORY_VERBS` gains `directory.browse`, and the
constant's users, scenario 118's name and message, and the comment at
`api.rs:30` say "the wire-reachable directory verbs" with no number (P11);
shape snapshots; contract tests; parity; `roymctl roym browse
--directory`; the directory test of `roym_browse_e2e.rs`.

### 6.11 Step S11 — Story 70, `--directory`

The story step of S6 gains one line that runs the same query with
`--directory` against the story's directory, and checks the kurta prints.

### 6.12 Step S12 — Docs, sizes, backlog and checks

Section 8 (backlog), section 9 (living docs), the deviation rows (add any
new difference found while coding), the criteria cells, the component
sizes, the import pass, the ratchets, then `mise run verify` in the
background.

### 6.13 Each new refusal code and its tests

| Code | JSON-RPC | Where | Tests |
| --- | --- | --- | --- |
| `browse-query` | -32602 | `shop.browse`, `directory.browse`, `directory.browse-source` (before the call) | `browse/tests/check.rs` (one row per field, in the check order); `contract_browse.rs` `browse_refuses_each_bad_field`; parity 320 |
| `thumbnail-mismatch` | -32602 | `directory.publish` | `contract_browse.rs` `a_wrong_thumbnail_is_refused_before_any_write` (one row per `reason`); parity 326 |
| `source-unreachable` | -32603 | `directory.browse-source` | parity 328 (`foreign_wire_route` to a DID with no node) |
| `source-answer-too-large` | -32602 | `directory.browse-source` | a unit test on the cap check in `remote_call.rs` |
| `shop-answer-too-large` (existing) | -32602 | `directory.shop-call` with `shop.browse` | `method/shop.rs` `the_browse_cap_is_above_the_page_cut` |

## 7. Tests

### 7.1 New tests, by criterion

**SH-11 (`roym_core`, `browse/tests/check.rs`).** Every bound of Q6, one
test each, in the check order; an unknown input field is ignored; a cursor
for another sort is refused; a price sort with no currency is refused;
`Range` with neither bound is refused; the area checks moved from the
directory keep their old tests.

**Columns and reads (`browse/tests/reads.rs`).**
`attribute_tokens_cover_every_variant`, `a_free_text_value_gets_no_token`,
`price_columns_are_the_lowest_and_highest_amount`,
`a_group_category_reads_its_children`,
`the_facet_read_leaves_out_attribute_filters_and_widens_a_child`,
`no_facet_read_without_attribute_filters_or_a_child`,
`the_currency_read_asks_only_other_currencies`.

**Evaluator (`browse/tests/eval.rs`).**
`a_group_finds_its_children`, `a_child_does_not_find_its_group`,
`an_unknown_code_matches_exactly`, `a_variant_must_pass_every_test_at_once`
(L at 900 and S at 400 under "L, at most 500": no match),
`offering_level_attributes_apply_to_every_variant`,
`variant_ids_name_every_matching_variant`,
`a_wrongly_typed_value_never_matches`,
`another_currency_is_counted_not_matched`,
`an_offering_with_no_amount_never_matches_a_price_filter`,
`area_match_picks_the_best_of_several_areas`,
`text_contains_reads_translations_and_ignores_case`.

**Facets, sort, cursor, cut and check (`browse/tests/page.rs`,
`browse/tests/check_result.rs`).**
`a_facet_ignores_its_own_filter`,
`the_category_facet_counts_children_of_the_group`,
`facets_follow_the_taxonomy_order_with_the_parent_rule`,
`number_and_text_attributes_have_no_facet`, `facets_stop_at_their_caps`,
`newest_then_id_is_a_total_order`,
`price_sort_uses_the_lowest_matching_amount`,
`walking_every_page_with_a_byte_cut_shows_each_id_once` (P7),
`a_page_ends_before_the_result_that_passes_the_cap`,
`the_largest_result_always_fits_one_page` (a 64 KiB envelope, a full
thumbnail, the largest evidence and full facets, P8),
`check_result_takes_fields_from_the_payload`,
`check_result_flags_a_result_that_does_not_match`,
`check_result_drops_an_unknown_variant_id`,
`check_result_flags_a_thumbnail_that_does_not_hash`.

**SH-12, IN-6, IN-15 (`contract_browse.rs`, `catalog`).**
`shop_browse_lists_only_current_active_offerings` (a draft, a withdrawn
offering, an older version and a want are absent),
`shop_browse_with_kind_want_answers_an_empty_page`,
`shop_browse_on_a_node_with_no_offerings_answers_an_empty_page` (no
collection; checks nothing was created),
`shop_browse_text_is_a_substring_of_title_or_summary` (with a
translation), `shop_browse_finds_an_offering_past_the_read_limit_by_category`
(the read limit plus one offerings, the wanted one last in id order, P1),
`shop_browse_without_a_filter_stops_at_the_read_limit_and_says_so`,
`shop_browse_ignores_unknown_input_fields`,
`shop_browse_with_thumbnails_carries_the_bytes`,
`shop_browse_with_an_unreadable_thumbnail_answers_without_data` (P13),
`shop_browse_filters_by_area` (an offering with two areas),
`export_and_import_rebuild_the_browse_columns` (a bundle row whose columns
are wrong comes back with the columns of its signed payload, P23),
`a_row_saved_before_the_browse_columns_still_loads` (`intent.get` reads an
`intents` row with no columns, P23),
`the_largest_query_compiles_and_answers` (16 filters × 32 `in` values, P26),
`shop_browse_of_the_read_limit_of_large_offerings_answers_inside_the_call_limit`
(P2, WASM build, in `crates/substrate/tests/roym_browse_e2e.rs`, because
it needs the real call path).

**A row that changes between the reads (P12).** In `catalog`'s
`browse_ops/tests.rs`: `a_row_withdrawn_between_the_scan_and_the_read_is_not_returned`
(a host that changes the row after the first read).

**SH-13, SH-4 (`contract_browse.rs`, `directory`).**
`directory_browse_filters_by_price_and_counts_other_currencies`,
`directory_browse_facets_count_without_their_own_filter`,
`directory_browse_sends_each_issuers_evidence_once`,
`directory_browse_leaves_out_a_suspended_member`,
`directory_browse_with_kind_want_answers_an_empty_page`,
`directory_browse_ignores_unknown_input_fields`,
`directory_browse_stops_at_the_read_limit_and_says_so`,
`directory_browse_filters_by_area` (one offering published with two
areas appears once),
`directory_browse_with_thumbnails_on_a_fresh_directory_answers` (no
`thumbnails` collection, P13),
`directory_search_finds_children_of_a_group`,
`a_stored_thumbnail_is_served_and_deleted_with_its_publication` (withdraw,
unpublish, prune by time, import),
`a_replay_with_no_thumbnail_keeps_the_stored_one` (P4),
`a_new_version_with_another_image_deletes_the_stored_thumbnail` (P4),
`a_wrong_thumbnail_is_refused_before_any_write` (each `reason`, and a PNG
thumbnail whose hash matches, refused with `type`, P18),
`a_standing_change_keeps_the_browse_columns` (publish, change the member's
standing, then browse by an attribute and a price, P22),
`directory_browse_stops_at_the_row_limit_with_multi_area_offerings` (8
areas per offering; `truncated.results` is true after 800 rows, P27),
`the_largest_query_compiles_and_answers` at the directory (P26),
`a_withdraw_with_a_wrong_thumbnail_still_withdraws` (P6),
`a_refresh_from_a_newer_node_adds_the_thumbnail`,
`reindex_fills_the_new_columns`.

**`directory.browse-source` (`contract_browse.rs` and parity).**
`browse_source_checks_each_result` with a lying canned source: a variant id
that is not in the payload, a thumbnail whose bytes do not hash, a result
that does not match the query, and evidence of a lapsed member; each shows
in its `ResultCheck` (P5).

**Method shapes (`shapes_catalog.rs`, `shapes_directory.rs`; D3b review
P10).** `shop_browse.json`, `directory_browse.json`,
`directory_browse_source.json`, `directory_shop_call_browse.json`,
`directory_publish_with_thumbnail.json`.

**Parity, both builds (`dual_build_parity/browse.rs`).** D4a: 319 shop
browse with a category group, an attribute and a price; 320 a refused
query; 321 `kind: want`; 322 shop browse through `directory.shop-call`
(`anon_wire_caller`); 323 facets at the shop. D4b: 324 `directory.search`
with a group; 325 directory browse with facets and `issuers`; 326 a wrong
thumbnail; 327 `directory.browse-source` to a second directory (the
pattern of scenario 317); 328 an unreachable source. Fixtures reuse
`full_offering_params`, `variant_offering_params`, `offering_with_images`
and `publish_offering_to_primary`.

**Two nodes (`crates/substrate/tests/roym_browse_e2e.rs`, new).** D4a:
`node_b_browses_node_a_shop_and_the_answer_fits_the_hub_route` (a full page
of large offerings is under `HUB_ROUTE_LIMIT`) and the measurement test of
D-D4-5. D4b:
`the_directory_answers_with_the_thumbnail_while_the_owner_is_stopped`
(`RoymNode::stop`, then `directory.browse-source` with `thumbnails: true`;
the hash of the bytes equals the signed `thumb_hash`, and the check says
so) and `a_full_browse_source_page_from_many_issuers_fits_the_time_and_the_hub_route`
(50 offerings from 50 issuers, each with full evidence; the call answers
in under 4 seconds and its body is under `HUB_ROUTE_LIMIT`, P25). Uses
`boot_pair` from the shared harness.

**SH-15 (`roymctl`).** `browse.rs` unit tests: `build_query` for each flag;
`typed_attribute_values` (a number, a yes-no, a choice and an unknown
code, P14); `a_value_that_does_not_parse_is_refused`;
`print_browse_reply` with canned answers (results, variants, facets under
their heading, `truncated`, `skipped_currency` with `at_least`, an error
answer exits non-zero); a lying canned shop answer for each check of P5
(a wrong variant id, a thumbnail that does not hash, a result that does
not match, a result that does not verify). `cli_args.rs`:
`roym_browse_help_lists_the_filters`. The story step runs the command
against real nodes.

**SH-17.** `method/shop.rs` `the_browse_cap_is_above_the_page_cut`.

### 7.2 Runs and proofs

- For each new test file, one run that fails before the code it tests
  exists (or with the code broken on purpose), recorded in the PR text
  (D3a review R5, D3b review R18).
- Parity after `mise run build:roym`, never before.
- The measurement test of D-D4-5 runs on the WASM build; its time goes in
  the D4a PR.
- `cargo nextest run -p syneroym-substrate --test roym_shop_e2e` and
  `--test roym_browse_e2e`, then `mise run test:e2e` for story 70.
- `mise run verify` with no `--skip`, as the last run of each PR.

### 7.3 Size risks (files)

| File | Today | Risk | What to do |
| --- | --- | --- | --- |
| `roym_directory/src/app/search_ops.rs` | 580 | the area moves take out about 50 lines; the category clause and the page-size argument add 20 | stays under 800 |
| `roym_directory/src/app/publication_ops.rs` | 664 | the thumbnail check, keep rule and delete calls, about 30 | the logic lives in `thumbnail_ops.rs` |
| `roym_directory/src/app/client_sources.rs` | 351 | `call_remote` takes out about 40 | none |
| `roym_catalog/src/app/intent_ops.rs` | 589 | the columns on `IntentRow`, about 10 | none |
| `roym_core/src/browse.rs` + `browse/*.rs` | new | about 760 in all | split by part (S2, S3), each under 300 |
| `method_contract/contract_storefront.rs` | 796 | must not grow | new `contract_browse.rs`; split into `contract_browse_shop.rs` and `contract_browse_directory.rs` if it nears 800 |
| `dual_build_parity/directory.rs` | 981 (on the list) | must not grow; scenario 118's rename changes lines but not their count | new `browse.rs` |
| `roymctl/src/commands/roym/tests.rs` | 672 | the browse tests | in `browse.rs`'s own test module |
| `roymctl/tests/cli_args.rs` | 771 | one help test, about 15 lines | stays under 800 |
| `substrate/tests/roym_shop_e2e.rs` | 400 | two lines in the probe | none |

### 7.4 Component size

task.md section 1: a component may grow by at most 40 KB in a slice, or
15% with new record code. D4 adds no record type, so 40 KB holds. The
`browse` module links into `catalog` and `directory`; its serde types, the
evaluator and, in `directory`, the thumbnail walk (P18) are the risk.
Measure after step S4 (catalog) and S10 (directory) against the S0 sizes,
built at the same commit (D3a review R3). If a component passes 40 KB,
first check for a second copy of a serde type, then ask the owner before
going on.

### 7.5 Hindi text

D4 adds no Hub text, so no Fluent keys. `roymctl` output is English, as
every `roymctl` command is today.

### 7.6 How D4 avoids the kinds of findings in earlier reviews

- **Typed inputs and outputs** (D3b P1): every new method names its types in
  the method table; the local input `BrowseSourceInput` refuses unknown
  fields; the wire inputs ignore them, as IN-15 says, with a test at both
  places.
- **A save-time check that blocks a withdraw** (D3a P1): D4 adds no save
  check. The thumbnail check runs after the withdraw return, with a test.
- **Schema versions as literals** (D3a R10, R14): tests compare with
  `SCHEMA_VERSION` and `DIRECTORY_SCHEMA_VERSION`.
- **Struct literals missed** (D1 P1): `IntentRow` has one literal,
  `SearchIndexRow` two (`search_ops.rs:136`, `:167`) and `PublishInput`
  none outside its definition; steps S4, S8 and S9 run `cargo build
  --workspace --all-targets` and search for each.
- **Check order** (D3a): the order of D-D4-1's checks is the order of the
  unit tests; a change to it is a deviation row.
- **Tests that prove a library, not product code** (D2 R7): the byte-cut
  test builds a real `BrowseOutput` with `fill_page`, not a JSON size of a
  hand-made value.
- **Planned tests not written** (D1 R13): section 10 lists each test file,
  and the criteria cells name each test.
- **Living docs that name one method when there are more** (D2 R5):
  section 9 lists every line that counts methods, and the test constant of
  point 2.
- **Blank lines in tables** (D1 R22, D3a R2): every new table in a doc is
  checked in the rendered PR view.
- **Unbounded answers** (D3a P6): every answer has the 768 KiB cut or a
  call cap; facets have caps; evidence is sent once per issuer.
- **Duplicate private structs** (D3b R9): one `BrowseQuery`, one
  `BrowseColumns`, one `BrowseItem`, one `reads`, one `call_remote`, one
  area rule, one `check_result`.
- **An `Open` method with no rate limit:** `shop.browse` and
  `directory.browse` join the backlog row
  ([deferred-backlog.md:666](../../deferred-backlog.md)), which names
  `shop.browse` already; step S12 adds `directory.browse` to it.
- **A free replay path** (D3b R1): a replay with no thumbnail keeps the
  stored one for the same signed hash (P4), and a replayed old envelope
  goes through the existing freshness check before any thumbnail write.
- **Comments about order of writes** (D3b R8): `publish` checks the
  thumbnail before any write; the comment says only that.
- **Demo steps that do not open their screen:** the story step is a
  terminal step and says so (step S6).
- **A claimed time limit with no measurement** (P2): the read limit comes
  from a test on the WASM build.

## 8. Deferred backlog

New rows in [deferred-backlog.md](../../deferred-backlog.md), section 11:

| Item | Why | Target |
| --- | --- | --- |
| A directory browse reads at most 200 matching offerings or 800 index rows, whichever comes first, then sorts | the data layer has no sort and no rank (Q3); every filter with a column narrows the read, but "newest first" is among what was read | M08F |
| `relevance` sorts as `newest` at the directory | `$search` gives no rank | M08F |
| Attribute `range` filters and free-text attribute values do not narrow a read | they have no column; they are tested in the guest after the read | M08F |
| Text at one shop is a substring test, not the folded search of the directory, and a text-only query reads only the first rows | Q2 (a); text has no column at a shop, so a narrower text does not reach past the read limit (P24); trigger: a person searches one shop in another script, or a shop passes the read limit | TBD |
| A directory's thumbnails are not in its backup | a restored directory has none until each offering is published again | TBD |
| `intents` rows saved before `catalog` 11 have no browse columns | no migration before release; a filtered browse misses them until the offering is saved again | TBD (none needed if no node holds such rows at release) |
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
  read-only methods"); :1159 (the count of `directory` methods, and the
  false sentence of point 19); the mermaid edge at :1201; the directory
  section on stored data (the thumbnail).
- [developer-guide.md](../../../developer-guide.md): the shop methods
  (about :1843 to :1855) gain `shop.browse`; the codes table (about :1968 to
  :1972) gains `browse-query`, `thumbnail-mismatch`, `source-unreachable`,
  `source-answer-too-large` and the `shop.browse` cap; a short
  `roymctl roym browse` section next to `directory.find` (about :2716),
  with the trust rule and the privacy sentence of D-D4-9.
- [system-requirements-spec.md](../../../system-requirements-spec.md):711:
  the `WireRule::Open` list and its count.
- [roym-integrated-experience-spec.md](../../../roym-integrated-experience-spec.md):
  the table at about :244 (what a searcher can do with photos) gains the
  browse query and the directory's stored thumbnail.
- [TERMINOLOGY.md](../../../TERMINOLOGY.md): `browse query`, `facet`.
- [demo.md](../../../demo/demo.md): story 70's terminal step.
- Traceability matrix: SH-4, SH-11 to SH-15 rows, if the matrix lists the
  shop criteria.
- The shop change: the Test cells of SH-4, SH-11, SH-12, SH-13, SH-14 and
  SH-15 (`roymctl` part), the SH-17 cell for `shop.browse`; any new
  deviation found while coding; Tasks D4 ticked; story 70 in the demo list.
- The intents change: the IN-15 cell for `shop.browse`; the IN-17 bumps;
  Tasks "D4" ticked.
- [status.md](status.md): the D4 row.

## 10. Exit criteria

- `mise run verify` passes with no `--skip`, for each PR.
- The new test files exist: `roym_core/src/browse/tests/{check,reads,eval,page,check_result}.rs`,
  `method_contract/contract_browse.rs`, `catalog`'s
  `browse_ops/tests.rs`, `dual_build_parity/browse.rs`,
  `substrate/tests/roym_browse_e2e.rs`, the five shape snapshots, the
  `roymctl` tests.
- The read limit of `shop.browse` comes from the measurement test, and the
  D4a PR records the time and the owner's confirmation.
- The contract table counts are 22 (`catalog`) and 38 (`directory`);
  `WIRE_REACHABLE_DIRECTORY_VERBS` has `directory.browse`; the off-node
  probe passes with the new rows.
- `roym_shop_e2e.rs`'s probe checks `shop.browse`.
- Component sizes are recorded against the S0 sizes and are inside the
  limit (section 7.4), or the owner accepted the excess.
- `the_largest_query_compiles_and_answers` passes at both places, and its
  time is in the PR (P26).
- The largest index row and one typical result are measured, and the
  numbers are in the D4b PR.
- The change docs' criteria cells name their tests; the backlog and living
  docs are updated (sections 8 and 9).
- Story 70 runs the browse step with `--shop` (D4a) and `--directory`
  (D4b).
- No planning id in code, comments, test names or data files.

## 11. What D4 does not do

- No Hub change: the shop page, the filter panel, the results list and the
  two actions are D5. D5 also decides how the Hub checks a shop's browse
  answer (D-D4-9).
- No browse across many directories, and no new hit type in the federated
  library (M08F).
- No sort in SQL and no rank for text (Q3, backlog).
- No currency conversion (Q1).
- No text index in `catalog` (Q2 (a)).
- No `include_unpriced` or `include_remote` (M08F, D-D4-1).
- No per-caller rate limit for the `Open` methods (backlog row :666).
- No per-member storage cap at a directory (task.md section 6, question 3).
- No new record type, and no change to the signed offering.
- No change to `directory.find`.
