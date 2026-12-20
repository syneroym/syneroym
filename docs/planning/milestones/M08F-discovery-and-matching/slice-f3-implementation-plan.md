# M08F slice F3 — Hard filters and relevance: implementation plan

*Reader: the developer (or AI) who carries out slice F3, the tool that reviews
this plan, and the project owner, who answers the questions in section 2.1. You
do not have the planning conversation. This plan is meant to stand alone.*

**Status: plan written 2026-12-20 by Claude Opus 5.5 (Claude Code). Eight
owner questions (Q1 to Q8) are open.**

**Base.** The code links were checked on `58881c92` (`main`, with F2 merged
as [PR #453](https://github.com/syneroym/syneroym/pull/453)). The branch is
`feat/m08f-f3-filters-relevance`. Code links are relative to this folder.
"EM doc:N" means line N of
[the exchange and membership change doc](../../changes/roym-exchange-membership/change.md),
"IM doc:N" line N of [the intent matching change doc](../../changes/roym-intent-matching/change.md),
"IN doc:N" line N of [the intents change doc](../../changes/roym-intents/change.md)
and "ML doc:N" line N of [the multilingual change doc](../../changes/roym-multilingual/change.md),
all on this base.

**Dependencies.** [task.md](task.md), "Slices": F3 needs "F1a, M08D browse".
[status.md](status.md) shows F1a "Merged" (also F1b and F2).
[M08D status](../M08D-intents-and-shop/status.md) shows the browse slices
"Merged". F3 also builds on F2 (wants in the index, `kind: want` search),
which is merged at `58881c92`.

**Change docs.** The prompt names two: roym-exchange-membership (EM doc) and
roym-intent-matching (IM doc). task.md names three more for M08F:
roym-value-exchange (VX doc), roym-intents (IN doc, done) and roym-agreements
(AG doc). F3 reads two of them:
- the VX doc, because VX-48 ("suggestions are computed on the participant's
  node") is the rule behind personal ranking, and its merge rule (VX
  doc:533-536) is IM-7's rule. F3 adds no VX row.
- the [multilingual doc](../../changes/roym-multilingual/change.md), because
  ML-26 already built the search-box hook point that IM-20 needs (ML
  doc:375). task.md does not name this doc for F3.
- the IN doc only for IN-4 (`accepts` is optional, IN doc:89).

The AG doc owns nothing F3 touches. Section 3.1 says which doc owns each
criterion.

**Size and PR.** About 70 files change (section 7.4). Q8 asks whether the
data-layer read (stage 1) goes in its own PR. The plan has four stages
(section 6) either way, so that each stage can be built and checked in its
own session.

**Extra points.** The prompt's field for extra points of this slice was "none".

## 0. Read first, and the rules

- `AGENTS.md`, all of it. The rules this slice touches most:
  - Function length (100 lines) and match arms (about 10 lines). `evaluate`
    ([eval.rs:70](../../../../crates/roym_core/src/browse/eval.rs#L70)) and
    `browse` ([browse_ops.rs:54](../../../../crates/roym_exchange/src/app/browse_ops.rs#L54))
    grow. Section 5 puts each new rule in its own function.
  - File size (800 lines). Section 7.4 lists the files near the limit:
    the Hub's `screens/exchanges.ts` (799), `service_store.rs` (749),
    `app_host_native/src/host.rs` (766), `roymctl` `roym/tests.rs` (781) and
    `transaction.rs` (952, already over; do not grow it), the capped
    `data_db/src/sqlite/tests.rs` (881) and parity `helpers.rs` (977).
  - Module layout: `<name>.rs` beside `<name>/`, never `mod.rs`.
  - Imports: types by `use`, functions through their parent module. Grep
    your added lines for `::` chains before each commit (a finding in the
    F1a, F1b and F2 reviews).
  - Comments explain why, never which plan, slice or review finding. Run
    `python3 .github/scripts/check-planning-refs.py` before each push.
  - Reuse the test harness: `TestHost`
    ([testing/data_layer.rs](../../../../crates/roym_core/src/testing/data_layer.rs)),
    the parity harness, `SubstrateTestContext`, `common/roym_flow.rs` and
    `common/roym_exchange.rs`.
  - Mandatory ratchet update (duplication percent, oversized list).
  - Mandatory demo close-out (section 9).
  - "Writing for readers" and the section "How this is shown to an end user".
- [session-strategy.md](../../session-strategy.md).
- [task.md](task.md): the F3 row.
- The EM doc. The parts F3 builds:
  - EM-20 (EM doc:141).
  - "One query" (EM doc:346-358): the three new fields, relevance, the
    per-caller limit.
  - Facts 8 and 17 (EM doc:183, :192).
  - "Wire-reachable methods" (EM doc:535-549): every wire method of
    `exchange` counts its verified caller in a slot.
  - Storage (EM doc:597): `wire_slots` in the exchange's server half.
  - Questions 12, 13 and 14 and their decisions (EM doc:778-793).
  - Decisions D-EM-4 (`open_to`, :864) and D-EM-18 (the want editor's
    attribute picker comes with F3, :887).
  - The Tasks row for F3 (EM doc:849) and the backlog rows it names (:853).
- The IM doc: IM-3 to IM-8 (IM doc:60-67), IM-19 to IM-21 (:61, :81-82),
  "Three steps" and "In-return check" (:86-110), "Hooks for later"
  (:133-136), Deviations (:163-179).
- The [roym-shop change doc](../../changes/roym-shop/change.md), its IM-3
  note (line 370): what `include_unpriced` and `include_remote` mean.
- [slice-f2-implementation-plan.md](slice-f2-implementation-plan.md): this
  plan copies its layout.
- [slice-f0-review.md](slice-f0-review.md) (P7: no relevance from a guest
  scan over 200 rows in id order),
  [slice-f1a-review.md](slice-f1a-review.md),
  [slice-f1b-review.md](slice-f1b-review.md) and
  [slice-f2-review.md](slice-f2-review.md): section 7.3 lists what F3 takes
  from each.

### Terms used in this plan

- **Intent:** one signed record in `catalog`, of kind `offer` (an
  **offering**) or `want`
  ([intent.rs](../../../../crates/roym_core/src/intent.rs)).
- **Browse query:** the one query shape (`BrowseQuery`,
  [browse.rs:103](../../../../crates/roym_core/src/browse.rs#L103)) that
  `shop.browse` (one shop) and `exchange.search` (one exchange) both answer.
- **Evaluator:** the pure function `evaluate`
  ([eval.rs:70](../../../../crates/roym_core/src/browse/eval.rs#L70)) that
  says whether one intent matches one browse query. The shop, the exchange
  and the client all call it, so they cannot disagree.
- **Browse columns:** the few fields stored next to each intent so the data
  layer can filter in SQL (`BrowseColumns`,
  [columns.rs:21](../../../../crates/roym_core/src/browse/columns.rs#L21)).
  The evaluator then checks the same rule on the full item.
- **Hard filter:** a rule a result must pass, whatever its text score
  (IM-5). Category, attributes, area, price, kind, status, in-return.
- **In-return check:** whether what one side gives in return fits what the
  other side accepts, by resource kind: `currency`, `eep` or
  `goods-or-service` with categories (IM doc:101-110).
- **Relevance:** the exchange's order for a search: text score plus distance
  plus freshness (IM-6). Each exchange has its own score. Scores from two
  exchanges are never compared (IM-7).
- **Ranked text read:** the new data-layer read that returns rows in the
  order of their FTS5 `bm25` text score, with the score (EM doc:357).
- **FTS5:** SQLite's full-text index. Each collection with text fields has a
  trigram index and a word index
  ([text_index.rs:138](../../../../crates/data_db/src/sqlite/text_index.rs#L138)).
  `bm25` is FTS5's built-in text score: lower (more negative) is better.
- **Personal ranking:** the person's own node orders the merged results again
  with data that never leaves the node: contacts, past deals, languages,
  distance (IM-8).
- **Client half:** the part of the `exchange` service on the person's own
  node: the list of exchanges, `exchange.find`, trust lists.
- **Slot:** one of 4096 counters an hour. A caller DID is mapped to a slot
  by HMAC with a secret node salt. A slot over its limit answers
  `rate-limited`
  ([limits.rs](../../../../crates/roym_obligation/src/app/limits.rs)).
- **WIT:** the interface files between a WASM guest and the host. Every
  Roym service is built twice: as a WASM component and natively (the
  dual build). Both must behave the same; the parity harness checks it.

## 1. What F3 does, in one paragraph

F3 makes a search at an exchange return only intents that can really trade,
in a useful order. The browse query gains three optional fields:
`include_unpriced` (an offering with no price passes a price filter),
`include_remote` (a remote offering passes an area filter) and `in_return`
(what the searcher can give, or accepts, checked against each intent's
`accepts` or `gives`). These run in SQL at the exchange and again in the
evaluator, so the shop, the exchange and the client apply one rule. One pure
function in `roym_core` builds the query for a want, so a person can find
offerings for their own want in one tap, and F4's matching reuses it. The
data layer gets a ranked text read (WIT and `data_db`), so `exchange.search`
with `sort: relevance` orders by text score, distance and freshness. The
client half checks every hit against the query again, and the Hub orders the
merged list once more on the person's node with contacts, past deals,
language and distance. Every verified wire call to an exchange counts in a
per-caller slot. The Hub's want editor gets the required-attributes picker.

## How this is shown to an end user

- A person opens one of their wants and taps **Find offerings**. The Hub
  searches every exchange they use. It shows only offerings in the right
  category, near enough (or remote), within the budget (or "price on
  request"), and that accept what the person can give.
- The person types words in the Exchanges search. The best text matches come
  first. Results from people they know, or have dealt with, or who write in
  their language, move up. The sort menu says **For you**.
- In the filter panel, the person picks **What I can give** (money, EEPs, or
  goods in a category). Offerings that cannot take it disappear.
- In the filter panel's price part, the person ticks **Include offerings
  without a price**.
- In the want editor, the person picks the attributes the want needs (for
  example size M), and the search uses them.

How a developer can see it work:

- `roymctl roym exchange find --text "cotton kurta" --sort relevance` prints
  hits in score order; `--in-return currency` or `--for-want <intent_id>`
  narrows them.
- `cargo nextest run -p syneroym-data-db ranked` runs the ranked-read tests;
  `cargo nextest run -p syneroym-roym-core matching` runs the pair rules.
- `mise run demo` runs story 93 (section 9).

## 2. Points for the owner

### 2.1 Questions

**Q1. The ranked text read: a new function, or a field on `query`?**
- (a) A new WIT function `query-ranked(collection, ranked-options) ->
  list<ranked-record>`. One call, no cursor, at most 1000 rows.
- (b) A new `order` field on `query-options` with a score in each record.

Recommendation: (a). It adds to the interface. Every existing guest and the
test components stay byte-for-byte the same. A ranked read has no stable
cursor (EM doc:357), so it should not pretend to have one; `query` keeps its
`id` cursor and its meaning. (b) changes a record that every guest of every
service uses.

**Q2. A want has 1 to 8 categories; the browse query has one.**
`query_for_want` (D-F3-6) must ask for any of the want's categories.
- (a) Add `categories: [code]` (1 to 8, any one matches, a group also
  matches its children) to the browse query. `check()` refuses a query with
  both `category` and `categories`. The category facet is not computed for
  `categories`.
- (b) Search with the first category only.
- (c) One search per category, merged on the client.

Recommendation: (a). It is the decided rule (question 14: one matching
category is enough, EM doc:790-793). (b) loses matches. (c) multiplies the calls
to every exchange by up to 8. It is a fourth query field beyond EM-20, so
the implementer writes it as an EM deviation.

**Q3. An offering with no `accepts` under an `in_return` filter.**
`accepts` is optional (IN-4). An offering that leaves it out states nothing
about what it takes.
- (a) It fails the filter.
- (b) It passes, as "open to talk".

Recommendation: (a). The filter is asked for only when the searcher cares
what they give. An offering that states nothing cannot show that a deal is
possible, which is the point of the check (IM doc:110). The Hub says why it
is hidden ("states nothing it accepts in return") in the filter's help
text.

**Q4. An offering priced in another currency than the want's budget.**
IM-3 says "within W's budget when both are stated in the same currency, or O
is quote-only". It does not say what happens with two currencies.
- (a) It does not match. The exchange counts it in `skipped_currency`, as
  the browse answer does today.
- (b) It matches, because the budget cannot be compared.

Recommendation: (a). It is today's browse rule (`OtherCurrency`,
[eval.rs:104](../../../../crates/roym_core/src/browse/eval.rs#L104)), so the
search and the pair rule stay one function. The Hub already shows the count
of other-currency results. The implementer writes it as an IM deviation.

**Q5. The per-caller slot at the exchange.**
- Limit: 600 calls an hour for one slot, counted for every wire method of
  `exchange` (`search`, `info`, `publish`), verified callers only. An
  anonymous caller has no slot (EM doc:358).
- The code: obligation's salt, slot and counter functions move into a new
  shared module `roym_core::wire_slot`, and both services call it.

Recommendation: yes to both. 600 an hour lets one node page through results
from one exchange (about 10 calls a minute) and still bounds a key farm to
4096 × 600 calls an hour in all. `obligation` keeps its 60. A copy of the
code would fail the duplication ratchet, and `inbox` (F4) needs it too.

**Q6. Where personal ranking runs, and is it the default?**
- (a) In the Hub (TypeScript), from `contacts.list`, a new local method
  `transaction.counterparties`, the Hub language and the hit's distance.
  "For you" is the default sort of the Exchanges search.
- (b) In the `exchange` client half (Rust). It cannot read past deals:
  `transaction` depends on `exchange`, so `exchange` cannot call
  `transaction` without a cycle
  ([roym.toml:86](../../../../crates/roym_core/app/roym.toml#L86)).

Recommendation: (a), default on. `roymctl` keeps the exchange's order. The
Hub runs on the person's own session with their node, so the data never
leaves it (IM-8). `transaction.counterparties` returns only DIDs, because
`agreement.list` returns full deal views
([agreement_ops.rs:78](../../../../crates/roym_transaction/src/app/agreement_ops.rs#L78)),
too heavy for every search.

**Q7. How much Hub.**
- (a) The filter panel gets "What I can give" and "Include offerings
  without a price"; the Exchanges search gets the sort menu (For you,
  Relevance, Newest); the Wants screen gets **Find offerings**; the want
  editor gets the attribute picker. No area input on the Exchanges search.
- (b) (a) plus an area input (point and radius) and "Include remote
  offerings" on the Exchanges search.

Recommendation: (a). The Hub has no map or place picker today, and **Find
offerings** carries the want's area, with `include_remote` on. An area
search stays in `roymctl --near`. A backlog row records (b).

**Q8. One PR or two.**
- (a) One branch and one PR, as F2 (D-EM-19).
- (b) Stage 1 (the ranked text read in the WIT and `data_db`) in its own PR,
  merged first; stages 2 to 4 in a second PR on the same branch name with
  `-2`.

Recommendation: (b). Stage 1 changes a platform interface that every
service links; it is small, it has its own tests, and a reviewer who knows
`data_db` can check it alone. The Roym stages read only its new function.

### 2.2 Points found while reading

1. **`exchange.find` does not check the query on a hit.** It checks the
   envelope and the kind only
   ([verify.rs:284](../../../../crates/roym_federated_query/src/verify.rs#L284)).
   An exchange that lies can return an offering that fails every hard
   filter, and the client shows it. IM-5 says such a pair "is never
   returned". `check_result`
   ([check.rs:19](../../../../crates/roym_core/src/browse/check.rs#L19))
   already runs the evaluator on the verified payload, but only
   `exchange.shop-browse` and `roymctl browse` call it. D-F3-9 makes
   `exchange.find` call the evaluator too.
2. **The want's description is not in the index text.**
   `index_text`
   ([search_ops.rs:88](../../../../crates/roym_exchange/src/app/search_ops.rs#L88))
   joins the shop name, title, summary, categories and translations. A want's
   `description` (a `LocalText`,
   [deal.rs:41](../../../../crates/roym_core/src/deal.rs#L41)) is not there.
   IM-6 names "title, summary and description". D-F3-8 adds it.
3. **A remote offering is lost in two places, not one.** The SQL bbox
   clauses fail a row with no bbox
   ([search_ops.rs:222](../../../../crates/roym_exchange/src/app/search_ops.rs#L222)),
   and `refine_by_offering` drops a row whose `area_match` is `None`
   ([search_ops.rs:306](../../../../crates/roym_exchange/src/app/search_ops.rs#L306)).
   The evaluator drops it a third time
   ([eval.rs:91](../../../../crates/roym_core/src/browse/eval.rs#L91)).
   D-F3-4 gives all three one function.
4. **Hard filters must be in SQL, not only in the guest.** The exchange reads
   at most 200 offerings (`EXCHANGE_READ_LIMIT`,
   [browse.rs:66](../../../../crates/roym_core/src/browse.rs#L66)). A filter
   checked only after the read lets 200 non-matching rows fill the read and
   hide real matches (the F0 P7 lesson, which is about relevance but holds
   for every filter). So `in_return` and `include_remote` each get a column
   (D-F3-3).
5. **The taxonomy has two levels.** A category is a group (no parent) or a
   child of a group
   ([taxonomy.rs:106](../../../../crates/roym_core/src/taxonomy.rs#L106)).
   So "in the subtree" (IM-3, IM-4) is "the code itself, or a child of the
   group code". `category_matches`
   ([eval.rs:201](../../../../crates/roym_core/src/browse/eval.rs#L201))
   already does this. If the taxonomy ever grows a third level, both change.
6. **IM-20 is already met.** ML-26 built the search-box translation in the
   Hub ([exchanges.ts:463](../../../../crates/roym_web/ui/src/screens/exchanges.ts#L463));
   its tests are
   [exchanges_translate.test.ts](../../../../crates/roym_web/ui/src/screens/exchanges_translate.test.ts).
   With no engine, the Hub draws no control and searches the original words.
   F3 fills the IM-20 Test cell only.
7. **IM-7 is already met.** The client merge is round robin, keeps each
   source's own order, and never compares scores (`build_order`,
   [merge.rs:139](../../../../crates/roym_federated_query/src/merge.rs#L139);
   tests in
   [tests/merge.rs](../../../../crates/roym_federated_query/src/tests/merge.rs)).
   A relevance page keeps its order through the merge. F3 adds one test with
   two relevance pages and fills the IM-7 Test cell.
8. **The EM doc's Hub section planned the filter panel for the Exchanges
   search** (EM doc:621). Today the panel serves only the one-exchange
   browse
   ([filter_panel.ts](../../../../crates/roym_web/ui/src/shop/filter_panel.ts),
   `shop/exchange_browse.ts`); the federated search has text, category and
   kind only
   ([exchanges.ts:419](../../../../crates/roym_web/ui/src/screens/exchanges.ts#L419)).
   F3 adds its new controls to the shared panel, and only the sort menu to
   the federated search (Q7). The facet panel cannot serve the federated
   search, because a merged page has no facets.
9. **`IM-21` is only a status check now.** Question 13 dropped the offering
   time rule (EM doc:782-788). `evaluate` already refuses a non-active intent
   and a want past its close time
   ([eval.rs:81-87](../../../../crates/roym_core/src/browse/eval.rs#L81)).
   F3 adds a test that names IM-21 and fills the cell. The want's `window`
   is not compared with anything at the exchange.
10. **No `open_to` filter.** D-EM-4 says F3 *can* add it. Question 12's
    decision is about matching (the exchange checks the wanter's cached
    membership), which is F4. F3 does not add it (D-F3-15); the backlog row
    (deferred-backlog.md:696) moves to F4.
11. **Shop relevance stays "newest".** A shop reads at most 50 rows
    (`SHOP_READ_LIMIT`) and tests text by substring. It has no FTS index.
    `shop.browse` with `sort: relevance` keeps today's newest order.
12. **A score is not a wire field.** `BrowseResult`
    ([output.rs:30](../../../../crates/roym_core/src/browse/output.rs#L30))
    gets no score: the order of the page is the answer, and the client must
    never compare scores (IM-7). The cursor carries the relevance key, as it
    carries the price for a price sort.

### 2.3 Deviations the implementer writes

Into the EM doc's `## Deviations` (each with its owner question):

- The browse query gains a fourth field, `categories` (Q2 (a)).
- The data-layer read is a new function `query-ranked`, not an order on
  `query` (Q1 (a)).
- `exchange.find` refuses a hit that fails the query, with reason
  `fails-query` (D-F3-9). It counts in the source's `refused`.
- A new local method `exchange.find-for-want` (D-F3-10).
- The wire slot is 600 an hour and its code is shared with `obligation`
  (Q5).
- `AreaMatch` gains `remote` (D-F3-4).
- Relevance weights are constants in `roym_core`; an exchange cannot tune
  them yet (D-F3-7; backlog row).

Into the IM doc's `## Deviations`:

- IM-3: an offering priced in another currency does not match a budget (Q4).
- IM-3 and IM-4: an offering with no `accepts` fails an in-return filter
  (Q3).
- IM-8: personal ranking runs in the Hub, not in a Rust service (Q6). It
  uses the hit's language and distance; a party's spoken languages are not
  a record field, so "languages each party speaks" is read from the
  languages the intent is written in.
- IM-21: only the status and the want's close time are checked (question
  13).

## 3. What F3 meets

### 3.1 Criteria, per change doc

**Exchange and membership doc** (EM doc:849).

| Id | What F3 builds | Step | Tests (section 7.1) |
| --- | --- | --- | --- |
| EM-20 | the three query fields, plus `categories` (Q2); an exchange or shop that does not know a field ignores it (the query already ignores unknown fields); the evaluator, the SQL reads and the client check apply them | S3 to S6, S8 | T5 to T14, T20, T21, T26 |

The per-caller slot is in "Wire-reachable methods" (EM doc:549) and has no
criterion id. T22 and T23 test it, and the EM doc's backlog row "the `shop.*`
methods and `exchange.search` have no per-caller rate limit" closes for
`exchange` (the `shop.*` half stays, D-F3-15).

**Intent matching doc:**

| Id | What F3 builds | Step | Tests |
| --- | --- | --- | --- |
| IM-3 | `matching::pair` and `query_for_want`; categories any-of, required attributes held by O or a variant, area overlap or remote, active, budget or quote-only, in-return kind shared | S4, S5 | T8 to T13, T27 |
| IM-4 | goods and services by category: the want's code is the offering's code or under it | S4 | T10 |
| IM-5 | the hard filters run in SQL and in the evaluator at the exchange, and again on the client (`fails-query`) | S6, S8 | T14, T20, T21 |
| IM-6 | relevance = text (`bm25`) + distance + freshness, no reputation; the want's description is indexed | S1, S2, S7 | T1 to T4, T15 to T19 |
| IM-7 | already met (point 2.2-7); one new test with two relevance pages | S8 | T24 |
| IM-8 | the Hub's "For you" order with contacts, past counterparties, language and distance | S10, S11 | T25, T30, T31 |
| IM-19 | the score has a `semantic` slot that is always empty and changes no order | S7 | T17 |
| IM-20 | already met by ML-26 (point 2.2-6); fill the Test cell | — | `exchanges_translate.test.ts` |
| IM-21 | status and close time only (question 13); a test names it | S4 | T12 |

**Value exchange doc:** no row. VX-48 holds by Q6 (a).

**Multilingual doc:** no row. ML-26 is unchanged.

**Intents doc:** no row. IN-4 is read, not changed.

### 3.2 Schema versions

- `exchange` `SCHEMA_VERSION` stays 12
  ([app.rs:48](../../../../crates/roym_exchange/src/app.rs#L48)). The index
  rows gain columns (D-F3-3), but the index is not exported and import
  rebuilds it (`rebuild_search_index`,
  [search_ops.rs:354](../../../../crates/roym_exchange/src/app/search_ops.rs#L354)).
  `wire_slots` holds counters and is not exported (EM doc:602). A running
  node's old index rows read the new columns as their defaults (no remote,
  no in-return kinds) until `exchange.reindex` runs. Pre-release rule: no
  migration. Section 9 says so in the operator docs.
- `catalog` `SCHEMA_VERSION` stays 11
  ([app.rs:34](../../../../crates/roym_catalog/src/app.rs#L34)) if its bundle
  holds no browse rows. S0 checks `backup.rs`; if it exports `BrowseRow`
  JSON, the version goes to 12.
- `obligation`: no change. The shared slot module keeps its collection and
  key names, so the stored rows are the same.
- `transaction`: no change. `transaction.counterparties` only reads.

## 4. Behaviour-change audit

Every wire or behaviour change. Everything not listed stays the same.

| # | Change | Who sees it |
| --- | --- | --- |
| B1 | WIT `syneroym:data-layer/store@0.1.0` gains `query-ranked`. Every host implements it. No existing function changes | every guest (none calls it but `exchange`) |
| B2 | The browse query gains `include_unpriced`, `include_remote`, `in_return` and `categories`. `check()` refuses: `in_return` with more than 3 entries or more than 8 category codes in all (`in-return`), `categories` with 0 or more than 8 codes, or with `category` (`categories`) | `shop.browse`, `exchange.search`, `exchange.find`, `exchange.browse-source`, `exchange.shop-browse` callers |
| B3 | `include_unpriced: true`: an intent with no amount (and no variants) passes a price filter, whatever its currency; its sort amount is none, so it comes last in a price sort | searchers |
| B4 | `include_remote: true`: an offering whose `location.where` is `remote` passes an area filter, with `area_match: { kind: "remote" }` when no stated area matches. Without the flag, nothing changes | searchers; any client that reads `area_match` |
| B5 | `in_return`: for `kind: offer`, an offering passes when one entry's kind is in its `accepts` (goods: the searcher's category is the accepted code or under it); for `kind: want`, a want passes when one of its `gives` fits one entry (goods: the want's code is the entry's code or under it). An intent with no `accepts` fails (Q3). Payment methods are not compared | searchers |
| B6 | `exchange.search` with `sort: relevance` and text: rows come from the ranked text read, ordered by the relevance key (D-F3-7); its cursor is `relevance.<key>.<intent_id>`. A new publication can move a result between pages (accepted, EM doc:357). With no text, the key is distance and freshness over the rows read | searchers |
| B7 | The exchange index text includes a want's description | want searchers |
| B8 | `exchange.find` runs the evaluator on each verified hit and refuses a hit that fails the query, reason `fails-query`. Each hit gains `area_match` and `distance_m` (metres from the query area's centre to the nearest stated area's centre, geometric queries only) | Hub; `roymctl` |
| B9 | New local method `exchange.find-for-want { intent_id }` → the `exchange.find` output. It reads the person's own want (`catalog` `intent.get`), refuses a want that is not active or is past its close time (`want-closed`), not a want (`not-a-want`) or not found (`want-unknown`), builds the query with `query_for_want` and runs the same find | Hub; `roymctl` |
| B10 | Every wire call to `exchange` from a verified caller counts in its slot before any work: 600 an hour, over it `-32602` with `data.code = "rate-limited"`. An anonymous `exchange.search` or `exchange.info` has no slot. Same-node calls (the local part of a find) do not count | other nodes |
| B11 | The exchange drive deletes counter rows of past hours, at most 200 a drive, inside its existing time budget | node |
| B12 | `obligation` uses the shared slot code; its limits, keys, codes and rows are the same | none |
| B13 | New local method `transaction.counterparties { limit? }` → `{ dids: [did] }`: the distinct counterparty DIDs of this node's agreements, newest first, at most 500 (default 200) | Hub |
| B14 | Hub: the filter panel gains "What I can give" and "Include offerings without a price"; the Exchanges search gains a sort menu (For you, Relevance, Newest; default For you); the Wants screen gains **Find offerings**; the want editor gains required attributes; a hit card shows "Remote" for a remote match | people |
| B15 | `roymctl roym exchange find` gains `--sort`, `--in-return`, `--include-unpriced`, `--include-remote`, `--price CUR[:MIN][:MAX]` and `--for-want <intent_id>`; it prints `area_match` and distance | operators, tests |

Not changed: the wire tables (`exchange.search`, `.info`, `.publish` keep
their rules; no new wire method); `shop.*` keep no per-caller slot; the
`relevance` order at a shop; the 768 KiB page cap; `EXCHANGE_READ_LIMIT`
(200) and `EXCHANGE_ROW_LIMIT` (800); the `newest` and price sorts and their
stable cursors; facets (computed as today; `categories` gives no category
facet); the status cache, the listed window and admission (F1a, F1b); the
publish flow, wants and bids (F2); the merge order and trust labels;
`directory`-era names; the data layer's `query`, `delete-many` and
`aggregate`.

## 5. Decisions this plan makes

### D-F3-1. The ranked text read

WIT, in `crates/wit_interfaces/wit/data-layer/data-layer.wit` beside `query`
([data-layer.wit:145](../../../../crates/wit_interfaces/wit/data-layer/data-layer.wit#L145)):

```wit
record ranked-options {
    /// The same filter language as `query`. It must hold exactly one
    /// `$search` term, at the top level or inside the top-level `$and`.
    filter: string,
    /// At most 1000; a larger value reads 1000.
    limit: option<u32>,
}

record ranked-record {
    record: record-read-value,
    /// Higher is better. Comparable only inside one answer.
    score: f64,
}

/// Records in text-score order (best first, then `id`), at most `limit`.
/// The score is `-bm25` of the trigram index when the search has a word of
/// three or more characters, otherwise of the word index. The other index
/// still filters. No cursor: a ranked order changes when the index changes.
query-ranked: func(collection: string, opts: ranked-options)
    -> result<list<ranked-record>, data-layer-error>;
```

`data_db`:
- `text_match::compile_search`
  ([text_match.rs:19](../../../../crates/data_db/src/text_match.rs#L19))
  gets a mode. In ranked mode it returns the rank table's match expression
  apart, and emits only the other table as a `rowid IN` filter.
- A new `sqlite/query_ranked.rs` builds
  `SELECT <cols>, -bm25(r) AS score FROM <coll> JOIN (SELECT rowid, … FROM
  _text_<coll>_<tri|word> WHERE … MATCH ?) r ON r.rowid = <coll>.rowid
  WHERE <sieve> AND <filter> ORDER BY score DESC, <coll>.id ASC LIMIT ?`.
  It reuses `merge_sieve`, the watchdog and the masked-field check of
  `do_query`
  ([query.rs:140](../../../../crates/data_db/src/sqlite/query.rs#L140)) by
  moving those three steps into one shared function, not by copying them.
- Refusals (`SchemaViolation`): no `$search`; two `$search` terms; `$search`
  under `$or` or `$not` (already refused by the filter compiler).
- `ServiceStore` gains `query_ranked`
  ([traits.rs:218](../../../../crates/data_db/src/traits.rs#L218)); both
  impls ([service_store.rs:400](../../../../crates/data_db/src/sqlite/service_store.rs#L400),
  [:672](../../../../crates/data_db/src/sqlite/service_store.rs#L672)).

The other hosts each pass it through, as for `query`:
`sandbox_wasm` ([capabilities_store.rs:250](../../../../crates/sandbox_wasm/src/host_capabilities/capabilities_store.rs#L250)),
`AppDataLayer` ([app_host lib.rs:267](../../../../crates/app_host/src/lib.rs#L267)),
the guest shim ([guest.rs:91](../../../../crates/app_host/src/guest.rs#L91)),
the native host ([app_host_native host.rs:142](../../../../crates/app_host_native/src/host.rs#L142),
with `convert/data_layer.rs`), and `TestHost`
([testing/data_layer.rs:65](../../../../crates/roym_core/src/testing/data_layer.rs#L65)),
which gets a queue `ranked_pages` like `query_pages` and records each call.
`control_plane`'s native `data.*` dispatch does not get it: no native system
service needs it.

### D-F3-2. The query fields

In `BrowseQuery` ([browse.rs:103](../../../../crates/roym_core/src/browse.rs#L103)),
all `#[serde(default)]`, all skipped when empty on output:

```rust
pub include_unpriced: bool,
pub include_remote: bool,
pub in_return: Vec<GiveEntry>,      // the want's GiveEntry shape
pub categories: Vec<String>,        // Q2 (a)
```

`in_return` reuses `GiveEntry`
([want.rs:50](../../../../crates/roym_core/src/intent/want.rs#L50)): the
fields are the same as EM doc:352 names, so no new type. "Absent" is the empty
list. `check()` ([browse.rs:269](../../../../crates/roym_core/src/browse.rs#L269))
gains the bounds in B2 and checks each code with the existing token rule. The
TypeScript `BrowseQuery`
([browse_client.ts:12](../../../../crates/roym_web/ui/src/shop/browse_client.ts#L12))
gains the same four fields.

### D-F3-3. Two new browse columns and two new item fields

`BrowseColumns` ([columns.rs:21](../../../../crates/roym_core/src/browse/columns.rs#L21)):
- `remote: bool`: an offering whose `location.where_` is `Remote`
  ([intent.rs:128](../../../../crates/roym_core/src/intent.rs#L128)); false
  for a want.
- `return_tokens: String`: `|currency|eep|goods-or-service|g:grain|g:wheat|`
  from an offering's `accepts`
  ([intent.rs:220](../../../../crates/roym_core/src/intent.rs#L220)) or a
  want's `gives`
  ([want.rs:41](../../../../crates/roym_core/src/intent/want.rs#L41)). Empty
  for an intent that states none.

`BrowseItem` ([item.rs:11](../../../../crates/roym_core/src/browse/item.rs#L11))
gains `remote: bool` and `returns: Vec<GiveEntry>` (an `AcceptEntry` maps to a
`GiveEntry` by dropping its payee; one `From` impl in `intent/price.rs`). Both
`serde(default)`. Both places that store browse rows, the catalog's
`BrowseRow` ([catalog browse_ops.rs:42](../../../../crates/roym_catalog/src/app/browse_ops.rs#L42))
and the exchange's `BrowseIndexRow`
([search_ops.rs:37](../../../../crates/roym_exchange/src/app/search_ops.rs#L37)),
flatten `BrowseColumns` and hold a `BrowseItem`, so they gain the fields with
no code of their own. The exchange's `search_index_indexes`
([app.rs:163](../../../../crates/roym_exchange/src/app.rs#L163)) does not
gain an index: both columns are tested only next to other clauses.

### D-F3-4. The evaluator's new rules

All in `browse/eval.rs`, each in its own function, called from `evaluate`:

- **Area** — a new `item_area_match(query, item, areas) -> Option<AreaMatch>`:
  `area_match(...)` as today, else `Some(AreaMatch::Remote)` when
  `query.include_remote && item.remote`. `evaluate`, `check_result` and the
  exchange's `refine_by_offering` all call it, so the three places in point
  2.2-3 become one. `AreaMatch` gains `Remote`
  ([browse.rs:78](../../../../crates/roym_core/src/browse.rs#L78)); its
  precedence in `area_match_precedence`
  ([search_ops.rs:203](../../../../crates/roym_exchange/src/app/search_ops.rs#L203))
  is after `Named` and before `NoAreaStated`.
- **Price** — `include_unpriced`: in `evaluate`'s currency step and in
  `evaluate_offering`, an item with no price, or no amount and no variants,
  passes with `sort_amount: None`. The currency of an unpriced item is not
  compared.
- **In-return** — a new pure `returns_fit(taxonomy, kind, asked, stated) ->
  bool`. For `kind: offer`, `asked` is what the searcher gives and `stated`
  the offering's accepts: currency fits currency, EEP fits EEP, goods fit when
  an asked code is a stated code or under it. For `kind: want`, `asked` is
  what the searcher accepts and `stated` the want's gives: goods fit when a
  stated code is an asked code or under it. Both directions use
  `category_matches`
  ([eval.rs:201](../../../../crates/roym_core/src/browse/eval.rs#L201)).
  An empty `stated` fails (Q3).
- **Categories** — `categories` is any-of: `category_matches` for each code.
- `Skip` ([eval.rs:40](../../../../crates/roym_core/src/browse/eval.rs#L40))
  needs no new variant: no facet is built for the new fields.

### D-F3-5. The SQL side of the same rules

`browse::reads` ([reads.rs:25](../../../../crates/roym_core/src/browse/reads.rs#L25)):
- `price_clauses` ([reads.rs:116](../../../../crates/roym_core/src/browse/reads.rs#L116))
  with `include_unpriced`: `{"$or": [{"$and": [currency, range…]},
  {"price_min_minor": null}]}`. The data layer compiles `null` equality to
  `IS NULL` ([filter.rs:355](../../../../crates/data_db/src/filter.rs#L355)).
  The other-currency read adds `price_min_minor $gte 0` already, so it never
  counts an unpriced row.
- A new `return_clause`: one `$or` of `return_tokens $regex` terms, built
  from the `in_return` entries with each goods code expanded (offer: the code
  and its group; want: the code and, for a group, its children).
- `categories`: one `$or` of today's `category_clause` per code.

The exchange's `area_and_text_clauses`
([search_ops.rs:222](../../../../crates/roym_exchange/src/app/search_ops.rs#L222))
takes the query, not only its area and text. With `include_remote`, the bbox
or label clauses become `{"$or": [{"$and": [bbox…]}, {"remote": true}]}`. The
`$search` term stays at the top level, because the filter compiler refuses it
under `$or`.

### D-F3-6. `roym_core::matching`

A new module `roym_core/src/matching.rs`, pure:

- `query_for_want(want: &IntentPayload) -> BrowseQuery`: `kind: offer`;
  `categories` = the want's categories; each required attribute as
  `AttributeFilter::Eq`; `area` = the want's area; `price` = `{ currency,
  max_minor: budget }` when there is a budget; `include_unpriced: true`;
  `include_remote: true`; `in_return` = the want's `gives`; `sort:
  relevance` with no text (so distance and freshness order it).
- `pair(taxonomy, want, offering, offering_issued_at, now) -> bool` =
  `evaluate(query_for_want(want), BrowseItem::from_payload(offering, …),
  offering.areas(), Skip::Nothing, now).is_match()`.

So IM-3 has one definition and it is the evaluator. F4's match jobs call
`pair` after their SQL pre-read. The reverse direction (wants for one
offering) is F4's: its category rule runs upward (D-F3-15).

### D-F3-7. Relevance at the exchange

A new pure module `roym_core/src/browse/relevance.rs`:

```rust
pub struct RelevanceInput {
    pub text_score: Option<f64>,   // this row's score; None with no text
    pub best_text_score: f64,      // the best score in this answer
    pub distance_m: Option<u64>,   // geometric query only
    pub radius_m: u64,             // the query area's radius (bbox: half the diagonal)
    pub age_secs: u64,
    pub semantic: Option<i64>,     // always None in M8 (IM-19)
}
pub fn relevance_key(input: &RelevanceInput) -> i64
```

- text: `1000 × score / best` (0 to 1000);
- distance: `300 × (1 − min(d, r) / r)`;
- freshness: `200 × (1 − min(age, 90 days) / 90 days)`;
- semantic: `semantic.unwrap_or(0)`.

Integer points keep the cursor an `i64` like the other sorts. No reputation
input exists.

`roym_core::area` gains `pub fn center_distance_m(a, b) -> Option<u64>`
built on the private `approx_distance_m`
([area.rs:190](../../../../crates/roym_core/src/area.rs#L190)); `None` for a
named area.

The exchange (`browse_ops.rs`): when `sort` is `relevance` and `text` is set,
`read_listed` uses one `query-ranked` call with the same filter and
`limit = EXCHANGE_ROW_LIMIT`, in place of `collect_search_candidates`. An
offering's best row (by area match, then score) is kept, as
`refine_by_offering` does today. `Matched`
([page.rs:16](../../../../crates/roym_core/src/browse/page.rs#L16)) gains
`relevance: Option<i64>`; `compare`, `cursor_key` and `is_after`
([page.rs:145-201](../../../../crates/roym_core/src/browse/page.rs#L145))
use it for `Relevance` and fall back to today's newest when it is `None` (the
shop). The cut at 200 offerings is the 200 best by text score, not the first
200 by id. With no text, the rows come as today and the key is distance and
freshness.

### D-F3-8. The index text

`index_text` ([search_ops.rs:88](../../../../crates/roym_exchange/src/app/search_ops.rs#L88))
adds a want's `description.text` and each of its translations' text. One
place, both index writers call it.

### D-F3-9. The client checks the query

In `roym_federated_query`, after `verify_candidate`
([verify.rs:284](../../../../crates/roym_federated_query/src/verify.rs#L284)),
`build_verified_hit` runs `browse::evaluate` (through `check_result`,
[check.rs:19](../../../../crates/roym_core/src/browse/check.rs#L19), so
there is one call) with the base taxonomy and the find's `now`. A failing hit
is refused with `fails-query`, and the next occurrence from another source
is tried, as for any refused copy. The hit gains `area_match` (from the
same check) and `distance_m` (D-F3-7's function). The TypeScript `MergedHit`
([search.ts:16](../../../../crates/roym_web/ui/src/exchanges/search.ts#L16))
gains both.

### D-F3-10. `exchange.find-for-want`

A local client-half method in a new file `app/client_find_for_want.rs`. It
calls `catalog intent.get` as a sibling (the manifest already allows it,
[roym.toml:119](../../../../crates/roym_core/app/roym.toml#L119)), applies
B9's refusals, builds `query_for_want`, and calls the same inner function as
`exchange.find` ([client_find.rs:31](../../../../crates/roym_exchange/src/app/client_find.rs#L31)).
`find` is split once so both share it. Its output is `FindOutput`.

### D-F3-11. The wire slot

- A new `roym_core::wire_slot` holds `salt`, `slot`, `bump`, `take_slot` and
  `delete_old_counters` from obligation's
  [limits.rs](../../../../crates/roym_obligation/src/app/limits.rs), with
  the collection names and the limit as arguments (one small `SlotStore {
  settings, salt_id, counters }` value). `hmac` moves to `roym_core`'s
  dependencies. Obligation's `limits.rs` keeps its constants and its own
  keys (`junk`, `holdings`, `send`, `day:decline`) and calls the shared
  functions.
- `exchange`'s `invoke` ([app.rs:190](../../../../crates/roym_exchange/src/app.rs#L190))
  does what obligation's does
  ([obligation app.rs:49](../../../../crates/roym_obligation/src/app.rs#L49)):
  after `admit`, for a wire method and `Caller::Verified`, take the slot. The
  salt row lives in `wire_slots` (key `salt`), counters in `wire_slots`
  (key `count:slot:<n>:<hour>`), so the exchange's other collections are not
  touched.
- `exchange.drive` ([drive.rs:32](../../../../crates/roym_exchange/src/app/drive.rs#L32))
  calls `delete_old_counters(…, 200)` first. Its time stays inside D-EM-5's
  3 s budget; the step is skipped when less than 1 s remains.

### D-F3-12. Personal ranking (Q6 (a))

- `transaction.counterparties` in a new file
  `roym_transaction/src/app/counterparties.rs`. It reads the rows
  `agreement.list` reads
  ([agreement_ops.rs:547](../../../../crates/roym_transaction/src/app/agreement_ops.rs#L547)),
  newest first, and returns distinct `counterparty_did`s. Not on the wire.
- `crates/roym_web/ui/src/exchanges/personal_rank.ts`, pure: `rank(hits,
  signals, language) -> hits`. Points: favourite contact 4, contact 2, past
  counterparty 3, the hit's `lang` or a translation in the Hub language
  ([i18n.ts:147](../../../../crates/roym_web/ui/src/i18n/i18n.ts#L147)) 1,
  `distance_m` ≤ 5 km 2, ≤ 25 km 1. A stable sort by points; ties keep the
  merge order. The signals are read once when the Exchanges screen opens
  (`contacts.list`, `transaction.counterparties`) and kept for the screen's
  life.

### D-F3-13. The Hub

New code goes in new files, because `screens/exchanges.ts` is at 799 lines:
- `shop/in_return_section.ts`: "What I can give" (money, EEPs, goods by the
  category picker) for the filter panel; `filter_panel.ts` calls it and adds
  the "Include offerings without a price" checkbox to its price part.
- `exchanges/sort_menu.ts`: For you, Relevance, Newest. `exchanges.ts`
  changes by about 5 lines to place it and pass `sort`.
- `wants/find_offerings.ts`: the **Find offerings** button on a want; it
  calls `exchange.find-for-want` and shows the hits with the Exchanges hit
  cards.
- `wants/editor.ts` (302 lines) reuses `attributesSection`
  ([attributes_section.ts:17](../../../../crates/roym_web/ui/src/listings/attributes_section.ts#L17)),
  redrawn when the want's categories change, as the offering editor does.
- A hit card with `area_match.kind == "remote"` shows "Remote".
- New strings in every Hub language file.

### D-F3-14. `roymctl`

`roym exchange find` ([exchange.rs:48](../../../../apps/roymctl/src/commands/roym/exchange.rs#L48))
gets the flags in B15. Parsing goes in a new `roym/find_filters.rs` with its
tests, because `roym/tests.rs` is at 781 lines. `--for-want` calls
`exchange.find-for-want` and refuses the other query flags.

### D-F3-15. What waits

- `open_to` filter: F4, with question 12 (point 2.2-10).
- Wants for one offering (the reverse match direction): F4.
- Two values of one attribute in a want: the backlog row stays
  (deferred-backlog.md:631). `query_for_want` sends one `Eq` per code.
- An exchange cannot tune its relevance weights: new backlog row.
- `shop.*` have no per-caller slot: the backlog row stays for `catalog`.
- An area input on the Exchanges search: new backlog row (Q7).
- Relevance at a shop: stays newest (point 2.2-11).

### D-F3-16. Where the new code goes

| New file | What |
| --- | --- |
| `data_db/src/sqlite/query_ranked.rs` (+ `query_ranked/tests.rs`) | D-F3-1 |
| `roym_core/src/browse/relevance.rs` | D-F3-7 |
| `roym_core/src/browse/in_return.rs` | `returns_fit`, the tokens, the clause |
| `roym_core/src/matching.rs` (+ `matching/tests.rs`) | D-F3-6 |
| `roym_core/src/wire_slot.rs` (+ `wire_slot/tests.rs`) | D-F3-11 |
| `roym_exchange/src/app/client_find_for_want.rs` | D-F3-10 |
| `roym_exchange/src/app/browse_ops/ranked.rs` | the ranked read path of D-F3-7 |
| `roym_transaction/src/app/counterparties.rs` | D-F3-12 |
| `roymctl/src/commands/roym/find_filters.rs` | D-F3-14 |
| Hub: `exchanges/personal_rank.ts`, `exchanges/sort_menu.ts`, `shop/in_return_section.ts`, `wants/find_offerings.ts`, each with a test | D-F3-12, D-F3-13 |

## 6. Step-by-step changes

Each step builds, and its tests pass, before the next. Run the targeted
tests for each step; run `mise run verify` at the end of each stage.

**S0. Checks before code** (no commit).
- `cargo nextest list -p syneroym-data-db` and `-p syneroym-roym-core`: note
  the counts, so new tests can be seen later.
- Read the catalog `backup.rs`: does the bundle carry browse rows (3.2)?
- Confirm the local part of `exchange.find` calls `browse` in process, not
  through `invoke` (so B10's "same-node calls do not count" holds).
- Run the ranked SQL by hand on a test database with 20 000 rows and one
  common word; note the time (stop value 7.4).

### Stage 1: the ranked text read (PR 1 with Q8 (b))

**S1. `data_db`.** The ranked mode of `compile_search`, `query_ranked.rs`,
the shared sieve step, `ServiceStore::query_ranked` in both impls. Tests
T1 to T4.

**S2. WIT and the hosts.** The WIT function, `sandbox_wasm`, `AppDataLayer`
and the guest shim, the native host and its conversion, `TestHost`. Rebuild
the Roym WASM components (`mise run build:roym`). Test T3 (both builds).

### Stage 2: the rules in `roym_core`

**S3. Query fields and columns.** D-F3-2, D-F3-3, the `From<&AcceptEntry>`
for `GiveEntry`. Unit tests for `check()` and for the columns. T5, T6.

**S4. The evaluator.** D-F3-4 (`item_area_match`, unpriced, `returns_fit`,
`categories`), `AreaMatch::Remote`, `check_result`. T7 to T12.

**S5. SQL clauses and matching.** D-F3-5 in `reads.rs`; D-F3-6
(`matching.rs`). T13, T27. The shop now applies the fields too (it uses
`reads` and `evaluate`).

**S6. Relevance and distance.** D-F3-7's `relevance.rs`,
`area::center_distance_m`, `Matched.relevance` and the page functions. T15
to T17.

**S7. The wire slot module.** D-F3-11's `roym_core::wire_slot`; obligation
moves to it. Obligation's existing slot tests and parity pass unchanged.
T22.

### Stage 3: services, `roymctl` and Rust tests

**S8. Exchange search.** `area_and_text_clauses` with the query,
`refine_by_offering` with `item_area_match`, the ranked path
(`browse_ops/ranked.rs`), the description in `index_text`. T14, T18, T19,
T20, parity T26.

**S9. Exchange client half and slot.** D-F3-9 in `roym_federated_query`
(`fails-query`, `area_match`, `distance_m`); D-F3-10; the slot in `invoke`
and the counter prune in the drive. T21, T23, T24, T28.

**S10. Transaction.** `transaction.counterparties`. T29.

**S11. `roymctl`.** D-F3-14. T32.

**S12. Substrate test.** Two nodes, one exchange: T33.

### Stage 4: the Hub, story 93 and docs

**S13. Hub.** D-F3-12 and D-F3-13. T25, T30, T31, T34.

**S14. Story 93** (section 9) and the close-out (sections 8 and 9).

## 7. Tests and checks

### 7.1 Tests

| # | Test | Where | Proves |
| --- | --- | --- | --- |
| T1 | ranked read orders by score, then id; the score is higher for a better match; a short-word search ranks by the word index | `data_db` `query_ranked/tests.rs` | D-F3-1, IM-6 |
| T2 | ranked read refuses no `$search`, two `$search`, `$search` under `$or` | same | D-F3-1 |
| T3 | ranked read applies the FDAE sieve and the masked-field check exactly as `query` | same, and one parity scenario 333 through the WASM and native hosts | D-F3-1, both builds |
| T4 | limit above 1000 reads 1000; an empty match returns an empty list | same | bounds |
| T5 | `check()` refuses the B2 cases with their codes | `roym_core` `browse/tests/check.rs` | B2 |
| T6 | `BrowseColumns` and `BrowseItem` from an offering (remote, accepts) and a want (gives) | `browse/tests/columns.rs` (new) | D-F3-3 |
| T7 | `include_unpriced`: an unpriced offering passes, sorts last in `price-asc`; off: it fails as today | `browse/tests/eval.rs` | B3, IM-3 |
| T8 | `include_remote`: a remote offering with no area passes as `remote`; a remote one with a matching area reports `geometric`; off: today | same | B4, IM-3 |
| T9 | `in_return` currency and EEP, both kinds; empty `accepts` fails | `browse/tests/in_return.rs` (new) | B5, Q3 |
| T10 | goods: `wheat` given fits `grain` accepted; `grain` given does not fit `wheat` accepted; want kind in the mirror | same | IM-4 |
| T11 | `categories` any-of, a group and a child | `browse/tests/eval.rs` | Q2, IM-3 |
| T12 | a paused offering and a want past its close time never match, whatever the query | same, named for IM-21 | IM-21 |
| T13 | `reads` builds the SQL clauses for each new field, and a TestHost store returns the same set as the evaluator for a 30-intent fixture | `browse/tests/reads.rs` | D-F3-5, IM-5 |
| T14 | `exchange.search` with each field over a real data layer: the SQL and the evaluator agree; a non-matching row never fills the 200 read | `roym_exchange` `browse_ops/tests.rs` and parity | IM-5, point 2.2-4 |
| T15 | `relevance_key`: each part alone, bounds, a better text score wins at equal distance and age | `browse/tests/relevance.rs` (new) | IM-6 |
| T16 | relevance cursor: page 2 follows page 1 with no repeat on a fixed index | `browse/tests/page.rs` | B6 |
| T17 | `semantic: None` and `Some(0)` give the same key and the same order | `browse/tests/relevance.rs` | IM-19 |
| T18 | `exchange.search` relevance: 500 offerings with a common word, the 200 read are the 200 best by score, not by id | `roym_exchange` tests with the real data layer | IM-6, F0 P7 |
| T19 | a want is found by a word in its description | parity scenario 334 | D-F3-8 |
| T20 | a remote offering is kept by SQL, `refine_by_offering` and the evaluator with `include_remote` | `search_ops/tests.rs` | point 2.2-3 |
| T21 | a source that returns a hit failing the query: the client refuses it with `fails-query` and keeps a good copy from another source | `roym_federated_query` `tests/verify.rs` | IM-5, D-F3-9 |
| T22 | `wire_slot`: slot is stable for a salt, bump over the limit refuses, old buckets are deleted, a racing salt write keeps one salt | `roym_core` `wire_slot/tests.rs` | D-F3-11 |
| T23 | the 601st verified call in an hour gets `rate-limited` before any work; an anonymous search is not counted; the drive prunes old counters | `roym_exchange` tests and parity scenario 335 | B10, B11 |
| T24 | two relevance pages from two sources merge round robin, each keeps its order | `roym_federated_query` `tests/merge.rs` | IM-7 |
| T25 | `personal_rank`: each signal, ties keep merge order, no signal keeps the list | `exchanges/personal_rank.test.ts` | IM-8 |
| T26 | parity: `exchange.search` with all four fields and `sort: relevance` gives the same page on both builds | parity scenario 336 | both builds |
| T27 | `pair` and `query_for_want`: each IM-3 condition fails alone; a full fit passes; other currency fails (Q4) | `matching/tests.rs` | IM-3, IM-4 |
| T28 | `exchange.find-for-want`: each refusal; a good want finds a fitting offering and not a non-fitting one | `roym_exchange` tests and parity scenario 337 | B9 |
| T29 | `transaction.counterparties`: distinct, newest first, limit | `roym_transaction` tests | B13 |
| T30 | the sort menu sends `relevance` for For you and re-ranks; Newest sends `newest` and does not re-rank | `exchanges/sort_menu.test.ts` | B14 |
| T31 | **Find offerings** calls `exchange.find-for-want` and draws the hits; the want editor sends `required_attributes` | `wants/find_offerings.test.ts`, `wants/wants.test.ts` | B14, D-EM-18 |
| T32 | `roymctl` flag parsing and `--for-want` refusing other flags | `find_filters.rs` tests | B15 |
| T33 | two nodes: B publishes three offerings (one remote, one unpriced, one accepting only EEPs); A's want finds exactly the ones that fit; a text search orders the better match first | `crates/substrate/tests/roym_find_filters_e2e.rs` (new), `SubstrateTestContext` | EM-20, IM-3, IM-6 across nodes |
| T34 | the filter panel's in-return section and unpriced checkbox change the query | `shop/in_return_section.test.ts`, `shop/filter_panel.test.ts` | B14 |
| T35 | story 93 | `demo/93-roym-find-filters.spec.ts` | demo |

### 7.2 Checks

- `mise run verify` with no `--skip` at the end of each stage.
- `cargo nextest list` shows every new test (S0 counts).
- `mise run build:roym` before parity, after every `roym_*` change.
- `python3 .github/scripts/check-planning-refs.py` before each push.
- `cargo dupes report` over the changed files (AGENTS.md recipe): the moved
  slot code must leave no copy in `obligation`.
- Wire shapes on two real nodes (T33), not only in the parity harness.

### 7.3 How F3 avoids the kinds of findings in earlier reviews

- **F0 P7** (no relevance from a guest scan): the ranked read sorts in SQL
  before the 200 cut (T18).
- **F0 and F2, kind isolation in reads**: the new clauses sit inside the
  existing `listed_clauses` (`kind` first), so wants and offerings never
  share a read (T14).
- **F1a, meter stranger-reachable paths**: every verified wire call counts
  before work (T23). The ranked read has a hard row limit; `in_return` and
  `categories` have hard size bounds in `check()`.
- **F1b, bound the drive's time**: the counter prune has a row cap and is
  skipped when the budget is short.
- **F2, count every refusal**: `fails-query` counts in the source's
  `refused`, and `rate-limited` is a named code.
- **Every review: a test for every ticked criterion**: section 3.1 names one
  for each row; the implementer fills the Test cells.
- **F2, CI tests bound to a local measurement**: the 20 000-row timing is a
  stop value for S0, not a CI assertion.
- **Imports and why-comments**: grep for `::` chains and planning ids before
  each push.

### 7.4 Size

Files near or over the limit that F3 touches:

| File | Lines | Plan |
| --- | --- | --- |
| `roym_web/ui/src/screens/exchanges.ts` | 799 | at most 5 lines; everything else in new files |
| `app_host_native/src/host.rs` | 766 | about 15 lines; if over 800, move the data-layer impl to `host/data_layer.rs` |
| `data_db/src/sqlite/service_store.rs` | 749 | about 20 lines; the work is in `query_ranked.rs` |
| `roymctl/src/commands/roym/tests.rs` | 781 | no new tests here |
| `data_db/src/sqlite/tests.rs` | 881 (capped) | no new tests here |
| parity `helpers.rs` | 977 (capped) | no change; new scenarios in a new `exchange_filters.rs` |
| `roym_core/src/browse.rs` | 440 | the fields only; rules in sibling files |
| `roym_obligation/src/app/limits.rs` | 209 | shrinks |

About 70 files change: about 12 in stage 1, 15 in stage 2, 25 in stage 3,
18 in stage 4.

**Stop values.** Stop and ask the owner when one trips:
- the ranked read for one common word over 20 000 rows takes more than
  300 ms natively (S0);
- `exchange.search` with `sort: relevance` takes more than 1 s on the WASM
  build in T18;
- a function needs `#[expect(clippy::too_many_lines)]` outside tests;
- the duplication percent rises.

## 8. Deferred backlog

Close (move to "Recently resolved"):
- "`$search` returns rows in `id` order" (deferred-backlog.md:84): the
  ranked read exists, and the exchange uses it.
- "The browse query has no `include_unpriced` or `include_remote` option"
  (:663).
- "The Hub's want editor has no required attributes" (:718).

Change:
- "The `shop.*` methods on `catalog` and `exchange.search` have no
  per-caller rate limit" (:698): `exchange` done; `shop.*` stays.
- "The browse query cannot filter by `open_to` or by extension" (:696):
  target F4 for `open_to`.

Add:
- An exchange cannot tune its relevance weights (TBD).
- The Exchanges search has no area input (Q7; TBD).
- Relevance at a shop is the newest order (TBD).
- Old exchange index rows need `exchange.reindex` after an upgrade
  (pre-release; until release).

Keep: "A want cannot ask for two values of one attribute" (:631).

## 9. Living docs and the change docs at close-out

- `docs/developer-guide.md`: the data-layer section (the ranked text read;
  EM doc:955 names it), the "Build a Roym client" search part (the four
  fields, `sort: relevance`, `fails-query`, `exchange.find-for-want`), and
  the operator note about `exchange.reindex`.
- `docs/system-architecture.md`: the search path (hard filters, relevance at
  the exchange, personal ranking on the node).
- `docs/system-requirements-spec.md` `[P2P-DSC]`, as the IM doc's close-out
  asks (IM doc:183).
- The user guide, if it has an Exchanges search section: "What I can give",
  "For you", **Find offerings**.
- AGENTS.md's architecture paragraph: `exchange` wire calls count in a
  slot; `exchange.find-for-want`; `transaction.counterparties`.
- The EM doc: the F3 Tasks row ticked; Deviations (2.3); the EM-20 Test
  cell; the close-out list.
- The IM doc: the Test cells of IM-3 to IM-8 and IM-19 to IM-21; the Tasks
  rows "Hard filters and FTS5 relevance", "The time filter", "Personal
  ranking", "Hooks" ticked; Deviations (2.3).
- Demo: a new story `crates/substrate/tests/e2e/demo/93-roym-find-filters.spec.ts`:
  a seller publishes three offerings (one remote, one without a price, one
  that takes only EEPs); a buyer writes a want for a size M kurta with a
  budget and "I give money", taps **Find offerings**, and sees the remote
  one and the unpriced one but not the EEP-only one; then types a word and
  sees the For you order. List it in the EM doc's `demo:` list.
- [status.md](status.md): the F3 row at each step.

## 10. Exit criteria

- Every row of section 3.1 has a test that passes and a filled Test cell.
- T1 to T35 exist and pass; `cargo nextest list` shows them.
- `mise run verify` passes with no `--skip`.
- `mise run demo` runs story 93.
- The ratchets are recorded (duplication, oversized list).
- The change docs have their Deviations and Test cells; the backlog is
  updated (section 8).
- No comment cites a plan, slice or review id.

## 11. What F3 does not do

- No matching on publish, no standing wants, no notifications, no `inbox`
  work (F4).
- No `open_to` filter and no wants-for-an-offering search (F4).
- No forwarded search and no friend exchanges (F5).
- No reputation in any score.
- No semantic score: the slot exists and is empty.
- No query translation at the exchange: the Hub translates the words before
  the search (ML-26).
- No relevance at a shop and no per-caller slot on `shop.*`.
- No area input on the Exchanges search (Q7).
- No per-exchange relevance weights.
- No change to the publish flow, wants, bids, the status cache or trust
  labels.
