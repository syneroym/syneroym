# M08F slice F3 — Hard filters and relevance: implementation plan

*Reader: the developer (or AI) who carries out slice F3, the tool that reviews
this plan, and the project owner, who answers the questions in section 2.1. You
do not have the planning conversation. This plan is meant to stand alone.*

**Status: plan written 2026-12-20 by Claude Opus 5.5 (Claude Code). Plan
review round 1 folded in and all eight owner answers (Q1 to Q8) recorded by
DeepSeek v4.1 Flash (OpenCode), 2026-12-20.**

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
  ML-26 already built the search-box hook point that IM-20 needs (criterion
  ML-26 at ML doc:135; decision text at ML doc:375). task.md does not name
  this doc for F3.
- the IN doc only for IN-4 (`accepts` is optional, IN doc:90) and its notes
  that `gives` has the shape of `accepts` and is compared entry by entry
  (IN doc:282) and that the budget is compared only with a price in the same
  currency (IN doc:283).

The AG doc owns nothing F3 touches. Section 3.1 says which doc owns each
criterion.

**Size and PR.** About 70 files change (section 7.4). Q8 is answered (a):
one branch and one PR. The plan has four stages (section 6), so that each
stage can be built and checked in its own session, and `mise run verify`
runs at the end of each stage. P6 is fixed with (a): only the test component
`data-layer-test` changes, so stage 1 can test the new function on both
hosts.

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
    attribute picker comes with F3, :887), and the F3 owner decisions
    D-EM-20 to D-EM-24 (:893-897).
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
in a useful order. The browse query gains four optional fields:
`include_unpriced` (an offering with no price passes a price filter),
`include_remote` (a remote offering passes an area filter), `in_return`
(what the searcher can give, or accepts, checked against each intent's
`accepts` or `gives`) and `categories` (1 to 8 categories, any one matches,
no category facet when it is set). An offering with a price and no `accepts`
counts as taking currency; one with neither fails an in-return filter. These
run in SQL at the exchange and again in the evaluator, so the shop, the
exchange and the client apply one rule. One pure function in `roym_core`
builds the query for a want, so a person can find offerings for their own
want in one tap, and F4's matching reuses it. The data layer gets a ranked
text read (WIT and `data_db`), so `exchange.search` with `sort: relevance`
orders by text score, distance and freshness. The client half checks every
hit against the query again, and the Hub orders the merged page once more on
the person's node with contacts, past deals, language and distance. Every
verified wire call to an exchange counts in a per-caller slot. The Hub's
want editor gets the required-attributes picker and **Find offerings** shows
a notice about what it sends to exchanges.

## How this is shown to an end user

- A person opens one of their wants and taps **Find offerings**. The Hub
  shows a notice that this sends the want's category, area, budget and what
  they give to every exchange they use. It searches every exchange they use
  and shows only offerings in the right category, near enough (or remote),
  within the budget (or "price on request"), and that accept what the person
  can give.
- The person types words in the Exchanges search. The best text matches come
  first. Within the merged page, results from people they know, or have
  dealt with, or who write in their language, move up. The sort menu says
  **For you**.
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

Recommendation: (a). It adds to the interface. Every existing guest stays
byte-for-byte the same; only the test component `data-layer-test` changes to
call the new function (P6). A ranked read has no stable cursor (EM doc:357),
so it should not pretend to have one; `query` keeps its `id` cursor and its
meaning. (b) changes a record that every guest of every service uses.

Owner answer: (a), 2026-12-20, with P3 and P6 fixed. Every host runs the
same ABAC after-step and field masking as `query`; stage 1 tests the function
through `data_db`, the sandbox host with `data-layer-test` and the native
host.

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
the implementer writes it as an EM deviation. When `categories` is set, no
category facet is computed (P7).

Owner answer: (a), 2026-12-20. The category facet is empty when `categories`
is set, and `Skip::Category` skips `categories` too (P7). Recorded as
D-EM-21.

**Q3. An offering with no `accepts` under an `in_return` filter.**
`accepts` is optional (IN-4). An offering that leaves it out states nothing
about what it takes. `validate_price` makes the rule one way only: a
`currency` entry needs a price, but a price does not need a `currency`
entry. A priced offering saved in the Hub with no ticked box therefore has
an empty `accepts`.
- (a) It fails the filter.
- (b) It passes, as "open to talk".
- (c) An offering with a price and an empty `accepts` counts as taking
  `currency` (the price names the currency; the methods and payee stay
  unstated). An offering with neither a price nor `accepts` fails.

Recommendation: (c) (P1). It matches what a price says in money, keeps most
priced offerings visible to **Find offerings**, and still refuses an
offering that states no terms at all. Under (a), the Hub would have to say
on **Find offerings** and in the filter help that offerings which do not
say what they accept are hidden.

Owner answer: (c), 2026-12-20. One helper builds the stated returns for
both the SQL column and the evaluator, so a priced offering with no
`accepts` writes the `|currency|` token. Recorded in IM-3 and IM-4
deviations and as an IN-4 note.

**Q4. An offering priced in another currency than the want's budget.**
IM-3 says "within W's budget when both are stated in the same currency, or O
is quote-only". It does not say what happens with two currencies.
- (a) It does not match. The exchange counts it in `skipped_currency`, as
  the browse answer does today.
- (b) It matches, because the budget cannot be compared.

Recommendation: (a). It is today's browse rule (`OtherCurrency`,
[eval.rs:104](../../../../crates/roym_core/src/browse/eval.rs#L104)), so the
search and the pair rule stay one function. The IN doc states the same rule
(IN doc:283). The Hub already shows the count of other-currency results. The
implementer writes it as an IM deviation.

Owner answer: (a), 2026-12-20. The deviation cites IN doc:283.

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
600 an hour is not enough for a forwarding friend exchange in F5, which
calls with one DID for all its users; F5 must count forwarded calls apart
from its own caller slots.

Owner answer: yes to both, 2026-12-20, with P15 and P16. A refusal is
`-32602` with message `rate-limited` and no `data`, shared with
`obligation`; the Hub and `roymctl` show that the exchange is busy.
`delete_old_counters` reads in bounded pages and stops at the cap. Recorded
as D-EM-22.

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
too heavy for every search. This only reorders the one merged page that
`exchange.find` returns (P20); it does not search deeper.

Owner answer: (a), 2026-12-20. The IM-8 deviation says it orders only the
merged page.

**Q7. How much Hub.**
- (a) The filter panel gets "What I can give" and "Include offerings
  without a price"; the Exchanges search gets the sort menu (For you,
  Relevance, Newest); the Wants screen gets **Find offerings**; the want
  editor gets the attribute picker. No area input on the Exchanges search.
- (b) (a) plus an area input (point and radius) and "Include remote
  offerings" on the Exchanges search.

Recommendation: (a). The Hub has no map or place picker today, and **Find
offerings** carries the want's area, with `include_remote` on. An area
search stays in `roymctl --near`. A backlog row records (b). **Find
offerings** sends the want's category, area, budget and gives to every
exchange the person uses, so the Hub shows a notice that says so (P11), and
the demo and user guide include it.

Owner answer: (a), 2026-12-20, with P11. Recorded as D-EM-23.

**Q8. One PR or two.**
- (a) One branch and one PR, as F2 (D-EM-19).
- (b) Stage 1 (the ranked text read in the WIT and `data_db`) in its own PR,
  merged first; stages 2 to 4 in a second PR on the same branch name with
  `-2`.

Recommendation: (a). F2 and F1b were larger and went in one PR. The WIT
change does not break any existing guest. The shape of the ranked read
(score, limit, `truncated` with no cursor) is settled by the exchange that
uses it, so one PR lets it change until the end. (b) costs a second
`verify` run, review round and WASM rebuild, and merges a WIT function with
no user.

Owner answer: (a), 2026-12-20: one PR. `test-components/data-layer-test`
calls `query-ranked` and a sandbox_wasm test runs it in stage 1 (P6).
Recorded as D-EM-24.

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
6. **IM-20 is already met.** ML-26 (ML doc:135) built the search-box
   translation in the Hub
   ([exchanges.ts:463](../../../../crates/roym_web/ui/src/screens/exchanges.ts#L463);
   decision text at ML doc:375); its tests are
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
13. **A priced offering may have no `accepts`.** `validate_price`
    ([price.rs:88](../../../../crates/roym_core/src/intent/price.rs#L88))
    requires a price for a `currency` entry, not the reverse, and the Hub's
    "What you accept in return" boxes start unchecked
    ([accepts_section.ts:17](../../../../crates/roym_web/ui/src/listings/accepts_section.ts#L17)).
    Q3 (c) makes a priced offering with empty `accepts` count as taking
    `currency`, in one helper shared by the column builder and the evaluator.
14. **Relevance without text reads the first 200 rows in id order (P14).**
    `query-ranked` needs a `$search`; with no text, `read_listed` keeps its
    id-order read and then orders by distance and freshness. **Find
    offerings** has no text and "For you" is the default, so this can leave
    out the nearest or freshest offering when more than 200 match. F3
    accepts this for now, reports `truncated.results` so the Hub and
    `roymctl` say more results exist, and records a backlog row.
15. **The test host ignores `$regex` and treats missing as not `null` (P2).**
    `matches_value`
    ([testing/data_layer.rs:246](../../../../crates/roym_core/src/testing/data_layer.rs#L246))
    lets any row through for `$regex` and `$search`, so it cannot prove that
    SQL and the evaluator agree. Those checks run on the real SQLite store
    through the parity harness, with one shared 30-intent fixture.
16. **The catalog bundle holds no browse rows (P17).**
    [backup.rs:98](../../../../crates/roym_catalog/src/app/backup.rs#L98) says
    `intent_browse` is derived and never imported, so `catalog`
    `SCHEMA_VERSION` stays 11. A running node's old catalog browse rows gain
    the new columns only when the offering is saved again or a bundle is
    imported; the operator note and backlog name both services.

### 2.3 Deviations the implementer writes

Into the EM doc's `## Deviations` (each with its owner question):

- The browse query gains a fourth field, `categories` (Q2 (a)). No category
  facet is computed when `categories` is set, and `Skip::Category` skips
  `categories` too (P7).
- The data-layer read is a new function `query-ranked`, not an order on
  `query` (Q1 (a)). It runs the same ABAC after-step and field masking as
  `query`; a short ranked page has no cursor (P3).
- `exchange.find` refuses a hit that fails the query, with reason
  `fails-query` (D-F3-9). It counts in the source's `refused`.
- A new local method `exchange.find-for-want` (D-F3-10).
- The wire slot is 600 an hour and its code is shared with `obligation`
  (Q5). Its refusal is `-32602` with message `rate-limited` and no `data`
  (P15).
- `AreaMatch` gains `remote` (D-F3-4).
- Relevance weights are constants in `roym_core`; an exchange cannot tune
  them yet (D-F3-7; backlog row). With no text, relevance keeps today's
  first-200-by-id read and reports `truncated.results` (P14).
- Old exchange index rows need `exchange.reindex`; old catalog browse rows
  need the offering saved again or a bundle imported (P17).

Into the IM doc's `## Deviations`:

- IM-3: an offering priced in another currency does not match a budget (Q4;
  cite IN doc:283).
- IM-3 and IM-4: an offering with a price and no `accepts` counts as taking
  `currency`; one with neither a price nor `accepts` fails an in-return
  filter (Q3 (c)).
- IM-8: personal ranking runs in the Hub, not in a Rust service (Q6). It
  orders only the merged page that the find returned; it does not search
  deeper (P20). It uses the hit's language, translations and distance; a
  party's spoken languages are not a record field, so "languages each party
  speaks" is read from the languages the intent is written in.
- IM-21: only the status and the want's close time are checked (question
  13).

Into the IN doc's `## Deviations`:

- IN-4: `accepts` stays optional. The matching rule (IM-3 and IM-4) treats
  a priced offering with no `accepts` as taking `currency` (Q3 (c)).

## 3. What F3 meets

### 3.1 Criteria, per change doc

**Exchange and membership doc** (EM doc:849).

| Id | What F3 builds | Step | Tests (section 7.1) |
| --- | --- | --- | --- |
| EM-20 | the three query fields, plus `categories` (Q2); no category facet when `categories` is set (P7); an exchange or shop that does not know a field ignores it (the query already ignores unknown fields); the evaluator, the SQL reads and the client check apply them | S3 to S6, S8 | T5 to T14, T20, T21, T26, T33 |

The per-caller slot is in "Wire-reachable methods" (EM doc:549) and has no
criterion id. T22 and T23 test it, and the EM doc's backlog row "the `shop.*`
methods and `exchange.search` have no per-caller rate limit" closes for
`exchange` (the `shop.*` half stays, D-F3-15).

**Intent matching doc:**

| Id | What F3 builds | Step | Tests |
| --- | --- | --- | --- |
| IM-3 | `matching::pair` and `query_for_want`; categories any-of, required attributes held by O or a variant, area overlap or remote, active, budget or quote-only (other currency fails, Q4), in-return kind shared (priced no `accepts` takes currency, neither fails, Q3 (c)); `pair` checks the want's kind, status and close time | S4, S5 | T8 to T13, T27 |
| IM-4 | goods and services by category: the want's code is the offering's code or under it | S4 | T10 |
| IM-5 | the hard filters run in SQL and in the evaluator at the exchange, tested on the real SQLite store, and again on the client (`fails-query`) | S6, S8 | T13, T14, T20, T21 |
| IM-6 | relevance = text (`bm25`) + distance + freshness, no reputation; the want's description is indexed | S1, S2, S7 | T1 to T4, T15 to T19 |
| IM-7 | already met (point 2.2-7); one new test with two relevance pages | S8 | T24 |
| IM-8 | the Hub's "For you" order with contacts, past counterparties, language and distance; only the merged page is reordered | S10, S11 | T25, T30, T31 |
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
  `wire_slots` holds the salt and counters and is not exported (EM
  doc:602). A running node's old index rows read the new columns as their
  defaults (no remote, no in-return kinds) until `exchange.reindex` runs;
  old catalog browse rows read the same defaults until the offering is
  saved again or a bundle is imported (P17). Pre-release rule: no
  migration. Section 9 says so in the operator docs.
- `catalog` `SCHEMA_VERSION` stays 11
  ([app.rs:34](../../../../crates/roym_catalog/src/app.rs#L34)): its bundle
  holds no browse rows (`backup.rs:98` says `intent_browse` is derived and
  never imported). A running node's old catalog browse rows gain the new
  columns only when the offering is saved again or a bundle is imported
  (P17).
- `obligation`: no change. The shared slot module keeps its collection and
  key names, so the stored rows are the same.
- `transaction`: no change. `transaction.counterparties` only reads.

## 4. Behaviour-change audit

Every wire or behaviour change. Everything not listed stays the same.

| # | Change | Who sees it |
| --- | --- | --- |
| B1 | WIT `syneroym:data-layer/store@0.1.0` gains `query-ranked` (one `$search`, limit at most 1 000, higher-is-better score, no cursor). Every host implements it with the same ABAC after-step and field masking as `query`; a short page means fewer rows. No existing function changes | every guest (only `exchange` and `data-layer-test` call it) |
| B2 | The browse query gains `include_unpriced`, `include_remote`, `in_return` and `categories`. `check()` refuses: `in_return` with more than 3 entries or more than 8 category codes in all (`in-return`), `categories` with 0 or more than 8 codes, or with `category` (`categories`). No category facet is computed when `categories` is set; `Skip::Category` skips `categories` too | `shop.browse`, `exchange.search`, `exchange.find`, `exchange.browse-source`, `exchange.shop-browse` callers |
| B3 | `include_unpriced: true`: an intent with no amount (and no variants) passes a price filter, whatever its currency; its sort amount is none, so it comes last in a price sort | searchers |
| B4 | `include_remote: true`: an offering whose `location.where` is `remote` passes an area filter, with `area_match: { kind: "remote" }` when no stated area matches. Without the flag, nothing changes | searchers; any client that reads `area_match` |
| B5 | `in_return`: for `kind: offer`, an offering passes when one entry's kind is in its stated returns (its `accepts`, or `currency` when it has a price and no `accepts`; goods: the searcher's category is the accepted code or under it); for `kind: want`, a want passes when one of its `gives` fits one entry (goods: the want's code is the entry's code or under it). An offering with neither a price nor `accepts` fails (Q3 (c)). Payment methods are not compared | searchers |
| B6 | `exchange.search` with `sort: relevance` and text: rows come from the ranked text read, ordered by the relevance key (D-F3-7); its cursor is `relevance.<key>.<intent_id>`. A new publication can move a result between pages (accepted, EM doc:357). With no text, rows come from today's first-200-by-id read and the key is distance and freshness; `truncated.results` is true when that read was cut (P14) | searchers |
| B7 | The exchange index text includes a want's description | want searchers |
| B8 | `exchange.find` runs the evaluator on each verified hit inside the candidate check and refuses a hit that fails the query, reason `fails-query`; a later copy from another source is still tried. Each hit gains `area_match` and `distance_m` (metres from the query area's centre to the nearest stated area's centre, geometric queries only) | Hub; `roymctl` |
| B9 | New local method `exchange.find-for-want { intent_id }` → the `exchange.find` output. It reads the person's own want (`catalog` `intent.get`), refuses a want that is not active or is past its close time (`want-closed`), not a want (`not-a-want`) or not found (`want-unknown`), builds the query with `query_for_want` and runs the same find | Hub; `roymctl` |
| B10 | Every wire call to `exchange` from a verified caller counts in its slot before any work: 600 an hour, over it `-32602` with message `rate-limited` and no `data`. An anonymous `exchange.search` or `exchange.info` has no slot. Same-node calls (`Caller::Internal`) do not count; when this node's own exchange is a source of its own find, it arrives `Internal` and writes no slot row (T23). If it ever arrives as `Verified` with this node's own DID, the slot is skipped for that DID | other nodes |
| B11 | The exchange drive deletes counter rows of past hours, at most 200 rows examined per drive, continuing from the last examined row, inside its existing time budget | node |
| B12 | `obligation` uses the shared slot code; its limits, keys and refusal shape (message `rate-limited`, no `data`) are the same. Its 500-row prune cap counts examined rows and continues from the last examined row, with the resume row kept in the node-local counters collection | none |
| B13 | New local method `transaction.counterparties { limit? }` → `{ dids: [did] }`: the distinct counterparty DIDs of this node's agreements, newest first, at most 500 (default 200) | Hub |
| B14 | Hub: the filter panel gains "What I can give" and "Include offerings without a price"; the Exchanges search gains a sort menu (For you, Relevance, Newest; default For you) and says when results were cut ("more results exist; narrow the search"); the Wants screen gains **Find offerings**, which shows a notice that it sends the want's category, area, budget and gives to every exchange the person uses, and the same cut message; the want editor gains required attributes; a hit card shows "Remote" for a remote match; a source that answers `rate-limited` shows "This exchange is busy. Try again later." | people |
| B15 | `roymctl roym exchange find` gains `--sort`, `--in-return`, `--include-unpriced`, `--include-remote`, `--price CUR[:MIN][:MAX]` and `--for-want <intent_id>`; it prints `area_match` and distance, says when results were cut, and says the exchange is busy on `rate-limited` | operators, tests |

Not changed: the wire tables (`exchange.search`, `.info`, `.publish` keep
their rules; no new wire method); `shop.*` keep no per-caller slot; the
`relevance` order at a shop (newest until F3's ranked read is used by the
shop); the 768 KiB page cap; `EXCHANGE_READ_LIMIT` (200) and
`EXCHANGE_ROW_LIMIT` (800); the `newest` and price sorts and their stable
cursors; facets except for the new fields (no category facet when
`categories` is set); the status cache, the listed window and admission
(F1a, F1b); the publish flow, wants and bids (F2); the merge order and
trust labels; `directory`-era names; the data layer's `query`,
`delete-many` and `aggregate`.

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
/// A host's ABAC after-step can drop rows, so a short page means fewer rows;
/// there is no cursor to continue with.
query-ranked: func(collection: string, opts: ranked-options)
    -> result<list<ranked-record>, data-layer-error>;
```

`data_db`:
- `text_match::compile_search`
  ([text_match.rs:19](../../../../crates/data_db/src/text_match.rs#L19))
  gets a mode. In ranked mode it returns the rank table's match expression
  apart, and emits only the other table as a `rowid IN` filter.
- A new `sqlite/query_ranked.rs` builds, with `bm25` in the subquery where
  SQLite allows it (P18):

  ```sql
  SELECT <cols>, -r.s AS score
  FROM <coll> JOIN (
      SELECT rowid, bm25(_text_<coll>_<tri|word>) AS s
      FROM _text_<coll>_<tri|word>
      WHERE _text_<coll>_<tri|word> MATCH ?
  ) r ON r.rowid = <coll>.rowid
  WHERE <sieve> AND <filter>
  ORDER BY score DESC, +<coll>.id ASC LIMIT ?
  ```

  The `ORDER BY` and any id test use `+{collection}.id`, as the text query
  does ([query.rs:92-115](../../../../crates/data_db/src/sqlite/query.rs#L92)),
  so SQLite does not choose the `id` index over the text index. It reuses
  `merge_sieve`, the watchdog and the masked-field check of `do_query`
  ([query.rs:140](../../../../crates/data_db/src/sqlite/query.rs#L140)) by
  moving those three steps into one shared function, not by copying them.
- Refusals (`SchemaViolation`): no `$search`; two `$search` terms; `$search`
  under `$or` or `$not` (already refused by the filter compiler).
- `ServiceStore` gains `query_ranked`
  ([traits.rs:218](../../../../crates/data_db/src/traits.rs#L218)); both
  impls ([service_store.rs:400](../../../../crates/data_db/src/sqlite/service_store.rs#L400),
  [:672](../../../../crates/data_db/src/sqlite/service_store.rs#L672)).

The other hosts each implement it:
- `sandbox_wasm`
  ([capabilities_store.rs:250](../../../../crates/sandbox_wasm/src/host_capabilities/capabilities_store.rs#L250)):
  the post-store work of `query` (`apply_stage4` and `strip_record` with the
  masked fields) moves into one shared helper that `query` and `query_ranked`
  both call, with the same query auth. It must not be a thin pass-through
  (P3). A `sandbox_wasm` test with an ABAC after-step policy and a masked
  field runs `query` and `query_ranked` over the same rows and compares the
  rows; a dropped row leaves a short ranked page with no cursor.
- `AppDataLayer`
  ([app_host lib.rs:267](../../../../crates/app_host/src/lib.rs#L267)), the
  guest shim ([guest.rs:91](../../../../crates/app_host/src/guest.rs#L91)),
  the native host
  ([app_host_native host.rs:142](../../../../crates/app_host_native/src/host.rs#L142),
  with `convert/data_layer.rs`), and `TestHost`
  ([testing/data_layer.rs:65](../../../../crates/roym_core/src/testing/data_layer.rs#L65)),
  which gets a queue `ranked_pages` like `query_pages` and records each call.
- `test-components/data-layer-test` changes by one call to `query-ranked`
  (P6). Stage 1 tests it through `data_db`, a `sandbox_wasm` test that runs the
  component on the WASM build, and a native host test in `app_host_native`
  over the same filter. No other existing guest changes.
- `control_plane`'s native `data.*` dispatch does not get it: no native system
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
gains the bounds in B2 and checks each code with the existing token rule.
When `categories` is set, no category facet is computed (the category facet
is empty), and `Skip::Category` skips `categories` as well as `category`
(P7). The TypeScript `BrowseQuery`
([browse_client.ts:12](../../../../crates/roym_web/ui/src/shop/browse_client.ts#L12))
gains the same four fields.

### D-F3-3. Two new browse columns and two new item fields

One helper, `stated_returns(payload: &IntentPayload) -> Vec<GiveEntry>` in
`intent/price.rs`, is the only place that applies Q3 (c):
- for an offering: map each `accepts` entry to `GiveEntry`; when `accepts` is
  empty and `payload.price` is `Some`, return `[GiveEntry::Currency {
  methods: vec![] }]`; when neither is present, return empty;
- for a want: return its `gives`.

The column builder and the evaluator both call it, so the SQL token and the
pair rule cannot disagree. One `From<&AcceptEntry>` for `GiveEntry` in
`intent/price.rs` drops the payee.

`BrowseColumns` ([columns.rs:21](../../../../crates/roym_core/src/browse/columns.rs#L21)):
- `remote: bool`: an offering whose `location.where_` is `Remote`
  ([intent.rs:128](../../../../crates/roym_core/src/intent.rs#L128)); false
  for a want.
- `return_tokens: String`: `|currency|eep|goods-or-service|g:grain|g:wheat|`
  from `stated_returns(payload)`, with each goods code prefixed `g:`. A
  priced offering with no `accepts` has `|currency|`; an offering with
  neither a price nor `accepts` has an empty string.

`BrowseItem` ([item.rs:11](../../../../crates/roym_core/src/browse/item.rs#L11))
gains `remote: bool` and `returns: Vec<GiveEntry>` from the same helper.
Both `serde(default)`. Both places that store browse rows, the catalog's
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
  the offering's `stated_returns`: currency fits currency, EEP fits EEP,
  goods fit when an asked code is a stated code or under it. For `kind:
  want`, `asked` is what the searcher accepts and `stated` the want's gives:
  goods fit when a stated code is an asked code or under it. Both directions
  use `category_matches`
  ([eval.rs:201](../../../../crates/roym_core/src/browse/eval.rs#L201)).
  An empty `stated` fails: an offering with neither a price nor `accepts`
  fails (Q3 (c)); a priced offering with no `accepts` already has the
  `currency` entry from `stated_returns`. Currencies are compared by kind
  only; payment methods are not compared.
- **Categories** — `categories` is any-of: `category_matches` for each code.
- `Skip` ([eval.rs:40](../../../../crates/roym_core/src/browse/eval.rs#L40))
  needs no new variant: `Skip::Category` also skips `categories`, and no
  category facet is built when `categories` is set.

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
  and its group; want: the code and, for a group, its children). It uses the
  same token helper as `return_tokens`.
- `categories`: one `$or` of today's `category_clause` per code.

The three reads hold these new clauses as follows (P7):

| Read | `categories` | `in_return` | `include_unpriced` | `include_remote` |
| --- | --- | --- | --- | --- |
| results | any-of `$or` | `return_clause` | `price_clauses` | exchange area rule `$or` with `remote: true`; evaluator |
| facets | unchanged filter for the other facets; `category` widens as today; no category facet when `categories` is set | `return_clause` | `price_clauses` | exchange area rule; evaluator |
| other-currency | any-of `$or` | `return_clause` | not added: the other-currency read already requires `price_min_minor >= 0` | exchange area rule; evaluator |

The facets filter still holds `in_return`, as it already holds price: none is
a facet dimension, so leaving it out would fill the 200-row facet read with
rows the evaluator drops. With `categories` set, `category_facet` returns an
empty list and `Skip::Category` skips `categories` for the other facets.

The exchange's `area_and_text_clauses`
([search_ops.rs:222](../../../../crates/roym_exchange/src/app/search_ops.rs#L222))
takes the query, not only its area and text. With `include_remote`, the bbox
or label clauses become `{"$or": [{"$and": [bbox…]}, {"remote": true}]}`.
The `$search` term stays at the top level, because the filter compiler refuses it
under `$or`. The exchange wraps every read with these clauses; the shop
evaluates area and text in the guest. Add one test per read (T13).

### D-F3-6. `roym_core::matching`

A new module `roym_core/src/matching.rs`, pure:

- `query_for_want(want: &IntentPayload) -> BrowseQuery`: `kind: offer`;
  `categories` = the want's categories; each required attribute as
  `AttributeFilter::Eq`; `area` = the want's area; `price` = `{ currency,
  max_minor: budget }` when there is a budget; `include_unpriced: true`;
  `include_remote: true`; `in_return` = the want's `gives`; `sort:
  relevance` with no text (so distance and freshness order it).
- `pair(taxonomy, want, offering, offering_issued_at, now) -> bool`: first
  refuse the want itself unless `payload.kind == Want`,
  `payload.status == Active` and `payload.want.closes_at_secs > now` (P12).
  Then it is `evaluate(query_for_want(want), BrowseItem::from_payload(offering,
  …), offering.areas(), Skip::Nothing, now).is_match()`.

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

- text: `1000 × score / best`, clamped to 0 to 1000, rounded to whole points.
  When `best_text_score <= 0`, or the row has no score or its score is
  negative, text points are 0 for every row (P13).
- distance: `300 × (1 − min(d, r) / r)`. When `distance_m` is `None` or
  `radius_m == 0` (named area or no area), distance points are 0, not 300
  (P13).
- freshness: measured in whole days of age: `age_days = age_secs / 86_400`,
  then `200 × (1 − min(age_days, 90) / 90)` in whole points. The key changes
  once a day, so two requests a few seconds apart do not move a row across a
  point step. A cursor can still repeat or miss a row near midnight of a day
  step (P13).
- semantic: `semantic.unwrap_or(0).clamp(0, 1000)` (P13).

Integer points keep the cursor an `i64` like the other sorts. No reputation
input exists.

`roym_core::area` gains `pub fn center_distance_m(a, b) -> Option<u64>`
built on the private `approx_distance_m`
([area.rs:190](../../../../crates/roym_core/src/area.rs#L190)); `None` for a
named area.

The exchange's ranked results path (`browse_ops/ranked.rs`, D-F3-7; P4):
- When `sort` is `relevance` and `text` is set, only the results read calls
  one `query-ranked` with the same filter and `limit = EXCHANGE_ROW_LIMIT`,
  in place of `collect_search_candidates`. The facets read and the
  other-currency read keep today's path.
- The candidate carries its score from the read to `Matched`: a small
  `Ranked<R> { row: R, score: Option<f64> }` (or `score: Option<f64>` beside
  the row). `refine_by_offering` returns a `Vec` in first-seen order instead
  of a `BTreeMap`, picks for each offering the row with the best area
  precedence and then the better score, and keeps the winning score.
- The cut at `EXCHANGE_READ_LIMIT` (200 distinct offerings) is made after
  grouping, evaluation and `status_cache::listed`, in text-score order.
  `status_cache::listed` drops rows after the read, so fewer than 200 may
  remain. `truncated.results` is true when the ranked read returned `limit`
  rows, or when more than 200 offerings remained before the `listed` drop.
- `Matched` ([page.rs:16](../../../../crates/roym_core/src/browse/page.rs#L16))
  gains `relevance: Option<i64>`; `compare`, `cursor_key` and `is_after`
  ([page.rs:145-208](../../../../crates/roym_core/src/browse/page.rs#L145))
  use it for `Relevance` and fall back to today's newest when it is `None`
  (the shop).
- With no text, the rows come from today's first-200-by-id read and the key
  is distance and freshness. That is accepted for F3 (P14): `truncated.results`
  reports when that read was cut, the Hub and `roymctl` show "more results
  exist; narrow the search", and a backlog row records it. T18 claims only
  the text case for "the 200 best by score".

### D-F3-8. The index text

`index_text` ([search_ops.rs:88](../../../../crates/roym_exchange/src/app/search_ops.rs#L88))
adds a want's `description.text` and each of its translations' text. One
place, both index writers call it.

### D-F3-9. The client checks the query

In `roym_federated_query`, the evaluator check runs inside `verify_candidate`
([verify.rs:284](../../../../crates/roym_federated_query/src/verify.rs#L284)),
next to the kind check (P5). A small `QueryCheck { query, taxonomy }` is
passed from `find` ([lib.rs:85-98](../../../../crates/roym_federated_query/src/lib.rs#L85))
through `verify_outcomes` and `try_group`. `verify_candidate` calls
`browse::check_result`
([check.rs:19](../../../../crates/roym_core/src/browse/check.rs#L19)) once,
so there is one call; when `!check.matches_query` the verdict is refused with
reason `fails-query`, and `try_group` tries the next occurrence from another
source as for any refused copy. The same-envelope branch needs no second
check (same payload, same verdict). `GroupWinner` keeps the `ResultCheck`
from that call; `build_verified_hit` takes `area_match` from it and computes
`distance_m` with `area::center_distance_m` (geometric queries only, `None`
otherwise). The hit gains `area_match` and `distance_m`, and the TypeScript
`MergedHit`
([search.ts:16](../../../../crates/roym_web/ui/src/exchanges/search.ts#L16))
gains both (serde defaults).

### D-F3-10. `exchange.find-for-want`

A local client-half method in a new file `app/client_find_for_want.rs`. It
calls `catalog intent.get` as a sibling (the manifest already allows it,
[roym.toml:119](../../../../crates/roym_core/app/roym.toml#L119)), applies
B9's refusals, builds `query_for_want`, and calls the same inner function as
`exchange.find` ([client_find.rs:31](../../../../crates/roym_exchange/src/app/client_find.rs#L31)).
`find` is split once so both share it. Its output is `FindOutput`. It also
needs an exact `("exchange.find-for-want", EXCHANGE, MethodAuth::Owner)` row
in `ROUTES` ([router.rs:99](../../../../crates/roym_core/src/router.rs#L99)),
a row in the `exchange` method table
([api.rs:77](../../../../crates/roym_exchange/src/api.rs#L77)), a shape and
contract test on both builds in `method_contract`, and the method list in
the developer guide (P9).

### D-F3-11. The wire slot

Shared module `roym_core::wire_slot` (Q5, P15, P16):
- From obligation's [limits.rs](../../../../crates/roym_obligation/src/app/limits.rs)
  and [store.rs](../../../../crates/roym_obligation/src/app/store.rs) move:
  `SaltRow`, `CounterRow`, `counter_key`, the row helpers `get_row`,
  `put_row`, `create_rows` and `row_bytes` over `AppDataLayer`,
  `ensure_counters` (and the salt collection ensure), and the functions
  `salt`, `slot`, `bump`, `take_slot`, `delete_old_counters`. A small
  `SlotStore { settings, salt_id, counters }` value carries the collection
  and salt names. `hmac` moves to `roym_core`'s dependencies. Obligation's
  `limits.rs` keeps its constants and its own keys (`junk`, `holdings`,
  `send`, `day:decline`) and calls the shared functions with its limit of 60.
- `exchange`'s `invoke` ([app.rs:190](../../../../crates/roym_exchange/src/app.rs#L190))
  does what obligation's does
  ([obligation app.rs:49](../../../../crates/roym_obligation/src/app.rs#L49)):
  after `admit`, for a wire method and `Caller::Verified`, take the slot
  (limit 600 an hour). The salt row lives in `wire_slots` (key `salt`) and
  counters in `wire_slots` (key `count:slot:<n>:<hour>`), so the exchange's
  other collections are not touched. Same-node calls (`Caller::Internal`) do
  not count; if a call arrives `Verified` with this node's own DID, skip the
  slot for that DID (P10).
- The one refusal shape, shared with obligation, is `-32602` with message
  `rate-limited` and no `data` (P15.1). The Hub turns a source that answers
  `rate-limited` into "This exchange is busy. Try again later." and
  `roymctl` says the exchange is busy (P15.2). `search`, `info` and `publish`
  share the one slot; a large catalogue that republishes more than 600
  offerings an hour is refused for the rest of the hour with the same busy
  message, which is accepted for M08F (P15.3). A forwarding friend exchange
  in F5 calls with one DID for all its users, so F5 must count forwarded
  calls apart from its own caller slots (P15.4; EM-35).
- `delete_old_counters` reads counter rows in bounded pages and stops at
  `max` rows instead of reading every id first (P15.5). `exchange.drive`
  ([drive.rs:32](../../../../crates/roym_exchange/src/app/drive.rs#L32))
  calls `delete_old_counters(…, 200)` first. Its time stays inside D-EM-5's
  3 s budget; the step is skipped when less than 1 s remains.

### D-F3-12. Personal ranking (Q6 (a))

- `transaction.counterparties` in a new file
  `roym_transaction/src/app/counterparties.rs`. It reads the rows
  `agreement.list` reads
  ([agreement_ops.rs:547](../../../../crates/roym_transaction/src/app/agreement_ops.rs#L547)),
  newest first, and returns distinct `counterparty_did`s. Not on the wire.
  It routes by the `transaction.` prefix but needs a row in the
  `transaction` method table (`api.rs`), a shape and contract test on both
  builds in `method_contract`, and the developer guide method list (P9).
- `crates/roym_web/ui/src/exchanges/personal_rank.ts`, pure: `rank(hits,
  signals, language) -> hits`. Points: favourite contact 4, contact 2, past
  counterparty 3, the hit's `lang` or a translation in the Hub language
  ([i18n.ts:147](../../../../crates/roym_web/ui/src/i18n/i18n.ts#L147)) 1,
  `distance_m` ≤ 5 km 2, ≤ 25 km 1. A stable sort by points; ties keep the
  merge order. It orders only the merged page that `exchange.find` returned
  and does not search deeper (P20); a deeper personal search is a backlog
  row. The signals are read once when the Exchanges screen opens
  (`contacts.list`, `transaction.counterparties`) and kept for the screen's
  life.

### D-F3-13. The Hub

New code goes in new files, because `screens/exchanges.ts` is at 799 lines
and must stay at or below it (P8):
- `exchanges/query_builder.ts` moves the query-building block at
  [exchanges.ts:419](../../../../crates/roym_web/ui/src/screens/exchanges.ts#L419)
  and takes the `sort` value; `exchanges.ts` calls it with one line, so the
  change in `exchanges.ts` is net zero or negative. Check `wc -l` before the
  commit.
- `shop/in_return_section.ts`: "What I can give" (money, EEPs, goods by the
  category picker) for the filter panel; `filter_panel.ts` calls it and adds
  the "Include offerings without a price" checkbox to its price part.
- `exchanges/sort_menu.ts`: For you, Relevance, Newest. `exchanges.ts`
  changes by about one line to place it and pass `sort`. A relevance search
  cut at the read limit shows "more results exist; narrow the search" (P14).
- `wants/find_offerings.ts`: the **Find offerings** button on a want; it
  shows the notice that the search sends the want's category, area, budget
  and gives to every exchange the person uses (P11), calls
  `exchange.find-for-want`, and shows the hits with the Exchanges hit cards
  and the cut message when `truncated.results` is true (P14).
- `wants/editor.ts` (302 lines) reuses `attributesSection`
  ([attributes_section.ts:17](../../../../crates/roym_web/ui/src/listings/attributes_section.ts#L17)),
  redrawn when the want's categories change, as the offering editor does.
- A hit card with `area_match.kind == "remote"` shows "Remote".
- A source that answers `rate-limited` shows "This exchange is busy. Try
  again later." (P15.2).
- New strings in every Hub language file.

### D-F3-14. `roymctl`

`roym exchange find` ([exchange.rs:48](../../../../apps/roymctl/src/commands/roym/exchange.rs#L48))
gets the flags in B15. Parsing goes in a new `roym/find_filters.rs` with its
tests, because `roym/tests.rs` is at 781 lines. `--for-want` calls
`exchange.find-for-want` and refuses the other query flags. It prints a cut
message when `truncated.results` is true and says the exchange is busy on
`rate-limited` (P14, P15).

### D-F3-15. What waits

- `open_to` filter: F4, with question 12 (point 2.2-10).
- Wants for one offering (the reverse match direction): F4.
- Two values of one attribute in a want: the backlog row stays
  (deferred-backlog.md:631). `query_for_want` sends one `Eq` per code.
- An exchange cannot tune its relevance weights: new backlog row.
- `shop.*` have no per-caller slot: the backlog row stays for `catalog`.
- An area input on the Exchanges search: new backlog row (Q7).
- Relevance at a shop: stays newest (point 2.2-11).
- Relevance with no text still reads only the first 200 rows by id (P14):
  new backlog row; F3 shows the cut message.
- A deeper personal search than the merged page (P20): new backlog row.
- Limiting **Find offerings** to the exchanges the want was published to:
  new backlog row (P11).
- Forwarded searches need their own per-forwarder limit apart from the
  caller slot (F5; P15.4).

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
| `roym_web/tests/dual_build_parity/fixtures_filters.rs` | the shared 30-intent fixture for T13, T14, T20, T26 (P2) |
| Hub: `exchanges/personal_rank.ts`, `exchanges/sort_menu.ts`, `exchanges/query_builder.ts`, `shop/in_return_section.ts`, `wants/find_offerings.ts`, each with a test | D-F3-12, D-F3-13 |

`test-components/data-layer-test` changes by one call to `query-ranked`
(D-F3-1, P6).

## 6. Step-by-step changes

Each step builds, and its tests pass, before the next. Run the targeted
tests for each step; run `mise run verify` at the end of each stage.

**S0. Checks before code** (no commit).
- `cargo nextest list -p syneroym-data-db` and `-p syneroym-roym-core`: note
  the counts, so new tests can be seen later.
- Run the ranked SQL by hand on a test database with 20 000 rows and one
  common word; note the time (stop value 7.4) and print `EXPLAIN QUERY PLAN`
  to confirm it uses the text index, not the `id` index (P18).
- No check of the catalog bundle is needed: `backup.rs:98` already shows it
  holds no browse rows, so `catalog` `SCHEMA_VERSION` stays 11 (P17).

### Stage 1: the ranked text read

**S1. `data_db`.** The ranked mode of `compile_search`, `query_ranked.rs`
with `bm25` in the subquery and `+{collection}.id` ordering, the shared
sieve step, `ServiceStore::query_ranked` in both impls. Tests T1 to T4.

**S2. WIT and the hosts.** The WIT function, `sandbox_wasm` with the shared
ABAC after-step and masking (P3), `AppDataLayer` and the guest shim, the
native host and its conversion, `TestHost`, and one `query-ranked` call in
`test-components/data-layer-test` (P6). Add the `sandbox_wasm` ABAC/masked
test and a native host test. Test T3 (both hosts); no parity scenario runs
in stage 1. Rebuild the Roym WASM components (`mise run build:roym`).

### Stage 2: the rules in `roym_core`

**S3. Query fields and columns.** D-F3-2, D-F3-3, `stated_returns` and the
`From<&AcceptEntry>` for `GiveEntry`. Unit tests for `check()` (including
`categories`) and for the columns and item fields. T5, T6.

**S4. The evaluator.** D-F3-4 (`item_area_match`, unpriced, `returns_fit`,
`categories`, `Skip::Category` skipping `categories`), `AreaMatch::Remote`,
`check_result`. T7 to T12.

**S5. SQL clauses and matching.** D-F3-5 in `reads.rs` (the table for all
three reads and the category facet rule, P7); D-F3-6 (`matching.rs`, with
`pair` checking the want itself, P12). T13 clause-shape asserts, T27. The
shop now applies the fields too (it uses `reads` and `evaluate`).

**S6. Relevance and distance.** D-F3-7's `relevance.rs` with the P13 edge
rules, `area::center_distance_m`, `Matched.relevance` and the page functions.
T15 to T17.

**S7. The wire slot module.** D-F3-11's `roym_core::wire_slot`; obligation
moves to it and keeps its constants and keys. Obligation's existing slot
tests and parity pass unchanged (T22).

### Stage 3: services, `roymctl` and Rust tests

**S8. Exchange search.** `area_and_text_clauses` with the query,
`refine_by_offering` returning a `Vec` with the winning score,
`item_area_match`, the ranked path (`browse_ops/ranked.rs`) with the 200
cut, `truncated.results` rule and no-text cut message, and the description in
`index_text`. T14, T18, T19, T20, parity T26 (scenario 336), and parity
scenario 333 for the real-SQLite SQL-versus-evaluator checks over the shared
30-intent fixture (T13, T14, T20, P2).

**S9. Exchange client half and slot.** D-F3-9 in `roym_federated_query`
(`verify_candidate` check, `QueryCheck`, `fails-query`, `area_match`,
`distance_m`, P5); D-F3-10 with its exact route row, `api.rs` row,
`method_contract` shape and contract tests on both builds and the developer
guide list (P9); the slot in `invoke` with the shared refusal shape, the own
exchange source check (P10) and the bounded counter prune in the drive.
T21, T23 (including this node's own exchange as a source of its own find),
T24, T28 (parity scenario 337 and `method_contract`).

**S10. Transaction.** `transaction.counterparties` with its `api.rs` row,
`method_contract` shape and contract tests on both builds (P9). T29.

**S11. `roymctl`.** D-F3-14, including the cut and busy messages. T32.

**S12. Substrate test.** Two nodes, one exchange: T33.

### Stage 4: the Hub, story 93 and docs

**S13. Hub.** D-F3-12 and D-F3-13, including `query_builder.ts` to keep
`exchanges.ts` at or below 799 lines (check with `wc -l`), the **Find
offerings** notice (P11), and the busy and cut messages. T25, T30, T31, T34.

**S14. Story 93** (section 9) and the close-out (sections 8 and 9).

## 7. Tests and checks

### 7.1 Tests

| # | Test | Where | Proves |
| --- | --- | --- | --- |
| T1 | ranked read orders by score, then id; the score is higher for a better match; a short-word search ranks by the word index | `data_db` `query_ranked/tests.rs` | D-F3-1, IM-6 |
| T2 | ranked read refuses no `$search`, two `$search`, `$search` under `$or` | same | D-F3-1 |
| T3 | ranked read applies the FDAE sieve and the masked-field check exactly as `query`; the ABAC after-step drops rows in both; a short page has no cursor | `data_db` test, plus `sandbox_wasm` test with `data-layer-test` and a native host test in `app_host_native` | D-F3-1, both hosts (P3, P6) |
| T4 | limit above 1000 reads 1000; an empty match returns an empty list | `data_db` `query_ranked/tests.rs` | bounds |
| T5 | `check()` refuses the B2 cases with their codes, including `categories` with `category`, empty and over 8 codes | `roym_core` `browse/tests/check.rs` | B2 |
| T6 | `BrowseColumns` and `BrowseItem` from an offering (remote, accepts, priced with empty `accepts` giving `currency`, neither empty) and a want (gives), using `stated_returns` | `browse/tests/columns.rs` (new) | D-F3-3, Q3 |
| T7 | `include_unpriced`: an unpriced offering passes, sorts last in `price-asc`; off: it fails as today | `browse/tests/eval.rs` | B3, IM-3 |
| T8 | `include_remote`: a remote offering with no area passes as `remote`; a remote one with a matching area reports `geometric`; off: today | same | B4, IM-3 |
| T9 | `in_return` currency and EEP, both kinds; a priced offering with empty `accepts` takes currency; an offering with neither price nor `accepts` fails | `browse/tests/in_return.rs` (new) | B5, Q3 (c) |
| T10 | goods: `wheat` given fits `grain` accepted; `grain` given does not fit `wheat` accepted; want kind in the mirror | same | IM-4 |
| T11 | `categories` any-of, a group and a child; no category facet when `categories` is set; `Skip::Category` skips `categories` | `browse/tests/eval.rs` and `facets.rs` | Q2, P7, IM-3 |
| T12 | a paused offering and a want past its close time never match, whatever the query | `browse/tests/eval.rs`, named for IM-21 | IM-21 |
| T13 | `reads` builds the clause shape for each new field and each of the three reads (results, facets, other-currency); a real SQLite store returns the same set as the evaluator for the shared 30-intent fixture | pure asserts in `browse/tests/reads.rs`; same-set check in parity scenario 333 (both builds, shared `fixtures_filters.rs`) | D-F3-5, IM-5 (P2, P7) |
| T14 | `exchange.search` with each field over the real data layer: the SQL and the evaluator agree; a non-matching row never fills the 200 read | parity scenario 333 with the shared fixture; pure `browse_ops` tests where no SQL result is needed | IM-5, point 2.2-4 (P2) |
| T15 | `relevance_key`: each part alone, bounds, a better text score wins at equal distance and age; `best <= 0` or a negative score gives 0 text points; zero radius or no area gives 0 distance points; day-granular freshness; semantic clamped to 0 to 1000 | `browse/tests/relevance.rs` (new) | IM-6 (P13) |
| T16 | relevance cursor: page 2 follows page 1 with no repeat on a fixed index; freshness changes only once a day | `browse/tests/page.rs` and `relevance.rs` | B6 (P13) |
| T17 | `semantic: None` and `Some(0)` give the same key and the same order | `browse/tests/relevance.rs` | IM-19 |
| T18 | `exchange.search` with text and relevance: 500 offerings with a common word, the 200 read are the 200 best by score, not by id; `listed` may leave fewer than 200; with no text, the first-200-by-id read sets `truncated.results` when cut | `roym_exchange` tests and parity scenario 336 | IM-6, F0 P7, P4, P14 |
| T19 | a want is found by a word in its description | parity scenario 334 | D-F3-8 |
| T20 | a remote offering is kept by SQL, `refine_by_offering` and the evaluator with `include_remote`; the winning row keeps the better score | pure `search_ops/tests.rs` for refinement; parity scenario 333 for SQL plus evaluator | point 2.2-3 (P2, P4) |
| T21 | two sources return two versions of one intent, the failing copy first and the passing copy second: the client refuses the first with `fails-query` and keeps the good copy; `area_match` and `distance_m` are set | `roym_federated_query` `tests/verify.rs` | IM-5, D-F3-9 (P5) |
| T22 | `wire_slot`: slot is stable for a salt, bump over the limit refuses with `-32602` message `rate-limited` and no `data`, old buckets are deleted in bounded pages, a racing salt write keeps one salt; obligation's existing slot tests pass unchanged | `roym_core` `wire_slot/tests.rs` and obligation's existing tests | D-F3-11 (P15, P16) |
| T23 | the 601st verified call in an hour gets `rate-limited` before any work; an anonymous search is not counted; this node's own exchange as a source of its own find is `Internal` and writes no slot row; the drive prunes old counters | `roym_exchange` tests and parity scenario 335 | B10, B11 (P10, P15) |
| T24 | two relevance pages from two sources merge round robin, each keeps its order | `roym_federated_query` `tests/merge.rs` | IM-7 |
| T25 | `personal_rank`: each signal, ties keep merge order, no signal keeps the list, only the given page is reordered | `exchanges/personal_rank.test.ts` | IM-8 (P20) |
| T26 | parity: `exchange.search` with all four fields and `sort: relevance` gives the same page on both builds, reusing the shared 30-intent fixture | parity scenario 336 | both builds (P2) |
| T27 | `pair` and `query_for_want`: each IM-3 condition fails alone; a full fit passes; a withdrawn want, a want past its close time and a non-want fail; other currency fails (Q4); priced no `accepts` fits money and neither fails (Q3 (c)) | `matching/tests.rs` | IM-3, IM-4 (P12) |
| T28 | `exchange.find-for-want`: each refusal; a good want finds a fitting offering and not a non-fitting one; `method_contract` shape on both builds | `roym_exchange` tests, parity scenario 337 and `method_contract` | B9 (P9) |
| T29 | `transaction.counterparties`: distinct, newest first, limit; `method_contract` shape on both builds | `roym_transaction` tests and `method_contract` | B13 (P9) |
| T30 | the sort menu sends `relevance` for For you and re-ranks; Newest sends `newest` and does not re-rank; a cut relevance search shows the cut message | `exchanges/sort_menu.test.ts`, `exchanges/query_builder.test.ts` | B14 (P8, P14) |
| T31 | **Find offerings** shows the notice, calls `exchange.find-for-want`, draws the hits and the cut message; the want editor sends `required_attributes` | `wants/find_offerings.test.ts`, `wants/wants.test.ts` | B14, D-EM-18 (P11, P14) |
| T32 | `roymctl` flag parsing, `--for-want` refusing other flags, busy and cut messages | `find_filters.rs` tests | B15 (P14, P15) |
| T33 | two nodes: B publishes three offerings (one remote with a price and no `accepts`, one unpriced accepting EEPs, one taking only goods); A's want gives money and EEPs, finds the first two and not the goods-only one; a text search orders the better match first | `crates/substrate/tests/roym_find_filters_e2e.rs` (new), `SubstrateTestContext` | EM-20, IM-3, IM-6 across nodes (Q3 (c)) |
| T34 | the filter panel's in-return section and unpriced checkbox change the query | `shop/in_return_section.test.ts`, `shop/filter_panel.test.ts` | B14 |
| T35 | story 93 | `demo/93-roym-find-filters.spec.ts` | demo (Q3 (c), P11) |

### 7.2 Checks

- `mise run verify` with no `--skip` at the end of each stage.
- `cargo nextest list` shows every new test (S0 counts).
- `mise run build:roym` before parity, after every `roym_*` change.
- `python3 .github/scripts/check-planning-refs.py` before each push.
- `cargo dupes report` over the changed files (AGENTS.md recipe): the moved
  slot code must leave no copy in `obligation`.
- `wc -l crates/roym_web/ui/src/screens/exchanges.ts` before the Hub commit:
  at most 799 (P8).
- Wire shapes on two real nodes (T33), not only in the parity harness.

### 7.3 How F3 avoids the kinds of findings in earlier reviews

- **F0 P7** (no relevance from a guest scan): the ranked read sorts in SQL
  before the 200 cut (T18); the no-text case is accepted and reported (P14).
- **F0 and F2, kind isolation in reads**: the new clauses sit inside the
  existing `listed_clauses` (`kind` first), so wants and offerings never
  share a read (T14).
- **F1a, meter stranger-reachable paths**: every verified wire call counts
  before work (T23). The ranked read has a hard row limit; `in_return` and
  `categories` have hard size bounds in `check()`.
- **F1b, bound the drive's time**: the counter prune has a row cap, reads in
  bounded pages and is skipped when the budget is short.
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
| `roym_web/ui/src/screens/exchanges.ts` | 799 | net zero or negative: move the query block to `exchanges/query_builder.ts` (P8) |
| `app_host_native/src/host.rs` | 766 | about 15 lines; if over 800, move the data-layer impl to `host/data_layer.rs` |
| `data_db/src/sqlite/service_store.rs` | 749 | about 20 lines; the work is in `query_ranked.rs` |
| `roymctl/src/commands/roym/tests.rs` | 781 | no new tests here |
| `data_db/src/sqlite/tests.rs` | 881 (capped) | no new tests here |
| parity `helpers.rs` | 977 (capped) | no change; new scenarios in `exchange_filters.rs`, shared fixture in `fixtures_filters.rs` |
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
- Old exchange index rows need `exchange.reindex` after an upgrade, and old
  catalog browse rows need the offering saved again or a bundle imported
  (pre-release; until release; P17).
- Relevance with no text orders only the first 200 rows in id order (TBD;
  P14).
- A deeper personal search than the merged page (TBD; P20).
- **Find offerings** sends to every exchange; limiting it to the exchanges
  the want was published to (TBD; P11).
- Forwarded searches need their own per-forwarder limit apart from the
  caller slot (F5; P15).

Keep: "A want cannot ask for two values of one attribute" (:631).

## 9. Living docs and the change docs at close-out

- `docs/developer-guide.md`: the data-layer section (the ranked text read;
  EM doc:964 names it), the "Build a Roym client" search part (the four
  fields, `sort: relevance`, `fails-query`, `exchange.find-for-want`,
  `rate-limited` and the cut message), and the operator note about
  `exchange.reindex` and resaving catalog offerings or importing a bundle.
- `docs/system-architecture.md`: the search path (hard filters, relevance at
  the exchange, personal ranking on the node).
- `docs/system-requirements-spec.md` `[P2P-DSC]`, as the IM doc's close-out
  asks (IM doc:187).
- The user guide, if it has an Exchanges search section: "What I can give",
  "For you", **Find offerings**, and the notice that **Find offerings**
  sends the want's category, area, budget and gives to every exchange the
  person uses.
- AGENTS.md's architecture paragraph: `exchange` wire calls count in a
  slot; `exchange.find-for-want`; `transaction.counterparties`; the catalog
  browse rows need saving again after an upgrade.
- The EM doc: the F3 Tasks row ticked; Deviations (2.3); the EM-20 Test
  cell; the close-out list.
- The IM doc: the Test cells of IM-3 to IM-8 and IM-19 to IM-21; the Tasks
  rows "Hard filters and FTS5 relevance", "The time filter", "Personal
  ranking", "Hooks" ticked; Deviations (2.3).
- [task.md](task.md): update the F3 row to say what was built (the four
  fields, in-return, budget and area, ranked read, relevance, personal
  ranking, slot; no time window, question 13) (P19).
- Demo: a new story `crates/substrate/tests/e2e/demo/93-roym-find-filters.spec.ts`:
  a seller publishes three offerings (one remote with a price and no
  `accepts`, one without a price that accepts EEPs, one that takes only
  goods); a buyer writes a want for a size M kurta with a budget and "I give
  money and EEPs", taps **Find offerings**, sees the notice, and sees the
  remote one and the unpriced one but not the goods-only one; then types a
  word and sees the For you order. List it in the EM doc's `demo:` list.
- [status.md](status.md): the F3 row at each step.

## 10. Exit criteria

- Every row of section 3.1 has a test that passes and a filled Test cell.
- T1 to T35 exist and pass; `cargo nextest list` shows them; the SQL vs
  evaluator checks run on the real SQLite store in parity scenario 333 and
  336 (P2).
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
- No deeper personal search than the one merged page (P20).
- No change to the publish flow, wants, bids, the status cache or trust
  labels.
