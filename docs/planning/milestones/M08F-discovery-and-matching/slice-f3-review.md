# M08F slice F3 — review

*Reader: the developer who fixes the F3 implementation plan, the developers who build F3, and the project owner. This file holds the review findings for slice F3. Plan review findings are P1, P2, …. Code review findings are R1, R2, …. Ids are never renumbered. Every item has a status: `Open`, `Fixed (<sha>)`, `Rejected: <reason>` or `Deferred: <backlog link>`.*

## Plan review round 1 — Claude Sonnet 5.5 (Claude Code), 2026-12-20

Plan reviewed: [slice-f3-implementation-plan.md](slice-f3-implementation-plan.md) (written by Claude Opus 5.5, 1 062 lines). The code facts are checked on the branch `feat/m08f-f3-filters-relevance`. Its only commit past `main` (`58881c92`) is the plan itself, so the code is the code of `main`.
This is round 1, so there are no earlier items to re-check.

**Change docs.** The prompt lists two: `roym-exchange-membership` (the "EM doc") and `roym-intent-matching` (the "IM doc"). [task.md](task.md) names five for M08F: the two above, `roym-value-exchange` (VX), `roym-intents` (IN) and `roym-agreements` (AG). The plan reads VX, IN and `roym-multilingual` (ML) as well and says why (plan lines 26 to 39), so no doc is missing. I read the VX rows the plan cites and the IN rows IN-4 to IN-6. AG has nothing for F3. Each criterion in plan section 3.1 sits in the doc that defines it (EM-20 in the EM doc, IM-3 to IM-8 and IM-19 to IM-21 in the IM doc). VX-48 and ML-26 need no new row, which is right. P19 lists small link errors.

**Summary:** 0 blockers, 6 major, 14 minor (P1 to P20). 20 open.

### What was checked and found correct

- **Base code.** `git log` shows one commit past `main`: the plan. No code differs from `main`.
- **The code links.** I printed the target line of each distinct `#L` link in the plan (about 70). Each one points at the named code, or within a line or two. The facts behind them hold: `evaluate` ([eval.rs:70](../../../../crates/roym_core/src/browse/eval.rs#L70)) drops a no-price row at the currency step and again in `evaluate_offering`; the SQL bbox clauses, `refine_by_offering` and the evaluator each drop a row with no area (point 2.2-3); `index_text` has no want description; `exchange.find` checks only the envelope and the kind ([verify.rs:284](../../../../crates/roym_federated_query/src/verify.rs#L284)).
- **The doc line links.** EM doc:141, :183, :192, :346-358, :535-549, :597, :621, :778-793, :849, :864, :887, the IM doc rows and the backlog rows (84, 631, 663, 696, 698, 718) all say what the plan says. P19 is the exception (IN doc:89).
- **The host list for the new WIT function.** `fn query_raw` (the next function in the interface) has exactly these implementors: `data_db` traits and both impls, `sandbox_wasm` `capabilities_store.rs`, `app_host` `lib.rs` and `guest.rs`, `app_host_native` `host.rs`, and `TestHost`. The plan's list in D-F3-1 is complete. Generated `bindings.rs` files are git-ignored, so no checked-in binding needs a change.
- **Adding a function to a WIT interface does not break old guests.** A component links only the functions it imports, so Q1 (a) is safe for every existing guest.
- **No cycle from Q6 (b)'s argument.** `transaction` depends on `exchange` ([roym.toml:86](../../../../crates/roym_core/app/roym.toml#L86)), so `exchange` cannot call `transaction`. (a) is the only way.
- **Same-node calls are `Internal`.** `admit` ([admit.rs:104](../../../../crates/roym_core/src/admit.rs#L104)) returns `Caller::Internal` first, and the Hub's `exchange.search` is `MethodAuth::Owner`, so the Hub never counts in a slot. P10 is about the one path that may differ.
- **`null` equality compiles to `IS NULL`** ([filter.rs:355](../../../../crates/data_db/src/filter.rs#L355)), and `BrowseColumns` writes `price_min_minor` as `null` for a quote-only offering, so the unpriced clause in D-F3-5 works in SQL.
- **The catalog bundle holds no browse rows.** [backup.rs:98](../../../../crates/roym_catalog/src/app/backup.rs#L98) says `intent_browse` is derived and never imported. The S0 question in section 3.2 can be closed now: `catalog` `SCHEMA_VERSION` stays 11. P17 is about stale rows on a running node.
- **File sizes in section 7.4.** `host.rs` 766, `service_store.rs` 749, `exchanges.ts` 799, `editor.ts` 302, `browse.rs` 440 are right (P8 is about `exchanges.ts`).
- **Free numbers.** Parity scenarios stop at 332 and the demo stories at 92, so 333 to 337 and 93 are free.
- **`transaction.counterparties` routes.** The `transaction.` prefix row exists ([router.rs:53](../../../../crates/roym_core/src/router.rs#L53)). P9 is about the methods that need an exact row.

### Owner questions: reviewer view

All eight are open. I give a view on each. I raise no new owner question, but P1 asks the owner to look at Q3 again with a third option.

- **Q1, a new `query-ranked` function (a).** Agree. A `query` with an order and a score would change a record every guest uses. Do P3 and P6 with it.
- **Q2, a `categories` field (a).** Agree. It is the decided rule (question 14) and (c) multiplies the calls to every exchange. The plan must also say what the category facet does when `categories` is set (P7).
- **Q3, an offering with no `accepts`.** Do not decide this between (a) and (b) only. See P1: a priced offering with no `accepts` is valid and is the usual case, so (a) hides most offerings from **Find offerings**. My view: (c), an offering with a price and no `accepts` counts as taking `currency`; an offering with neither a price nor `accepts` fails. If the owner keeps (a), the Hub must say so where the person sees the results.
- **Q4, another currency does not match (a).** Agree. It is the literal reading of IM-3 ("within W's budget when both are stated in the same currency, or O is quote-only"). The IN doc says the same: the budget is compared only with a price in the same currency (IN doc:283). Cite that line in the deviation.
- **Q5, 600 an hour and a shared module.** Agree with both, with the changes in P15 and P16. The shared module is the only way to pass the duplication gate. 600 is enough for one person. It is not enough for a forwarding friend exchange in F5, so say that F5 needs its own limit.
- **Q6, personal ranking in the Hub, on by default (a).** Agree. (b) is not possible. Note that it only reorders the one merged page the find returned (P20), so say so in the IM-8 deviation.
- **Q7, no area input on the Exchanges search (a).** Agree. **Find offerings** carries the want's area. See P11 for what that sends.
- **Q8, stage 1 in its own PR (b).** Agree, but P6 must be fixed first: as written, PR 1 contains a test (T3) that cannot run on the WASM build.

### Findings

#### P1 — major — Q3 (a) and `query_for_want` hide almost every offering that has a price but no `accepts`

*Where:* Q3 ([plan:216-226](slice-f3-implementation-plan.md#L216)), B5, D-F3-4 "In-return", D-F3-6 (`in_return` = the want's `gives`); [price.rs:88](../../../../crates/roym_core/src/intent/price.rs#L88) (`validate_price`); [accepts_section.ts:17-60](../../../../crates/roym_web/ui/src/listings/accepts_section.ts#L17); [as_listed.rs:176](../../../../crates/roym_core/src/intent/as_listed.rs#L176).

*Problem.* The plan says an offering that leaves out `accepts` "states nothing", and that it should fail the filter. But `validate_price` makes the rule one way only: a `currency` entry needs a `price`. A price does not need a `currency` entry. The Hub's "What you accept in return" section starts with every box unchecked, so an offering saved in the Hub with a price and no ticked box has an empty `accepts`. Its price already says what it asks in money. `query_for_want` always copies the want's `gives` into `in_return`, and nearly every want says "I give money". So **Find offerings** would drop every offering whose owner did not tick "money".

*Failure case.* Bob saves a fixed-price kurta offering in the Hub and ticks nothing in "What you accept in return". Asha writes a want with `gives = [currency]` and taps **Find offerings**. The SQL has `return_tokens $regex |currency|`; Bob's row has an empty `return_tokens`; his kurta is never returned. Story 93 passes only if its fixtures tick "money" by hand, so the demo hides the problem. The same problem is in the shop's own `in_return` filter.

*Fix.* Give Q3 a third option and recommend it: **(c)** an offering with a `price` and an empty `accepts` counts as taking `currency` (the price names the currency; the methods and payee stay unstated). An offering with no price and no `accepts` fails. Put the rule in one function (the column builder and `returns_fit` both call it), so the SQL token `|currency|` is written for such a row. Record it as an IN doc deviation (IN-4: `accepts` optional). If the owner keeps (a), add a Hub line in the filter's help text and on **Find offerings** ("offerings that do not say what they accept are hidden"), and make story 93 use an offering with a price and no `accepts` on purpose, so the viewer sees the effect.

*Status:* Fixed (381cd40c)

#### P2 — major — T13, T14 and T20 cannot prove that the SQL and the evaluator agree: `TestHost` ignores `$regex`

*Where:* T13 ([plan:905](slice-f3-implementation-plan.md#L905)), T14, T20; [testing/data_layer.rs:246-308](../../../../crates/roym_core/src/testing/data_layer.rs#L246) (`matches_value`).

*Problem.* T13 says "a TestHost store returns the same set as the evaluator for a 30-intent fixture". `TestHost::query` filters with `matches_value`. That function knows `$and`, `$or`, `$in`, `$ne`, `$gt`, `$gte`, `$lt`, `$lte`. For any other operator (`$regex`, `$search`) it does not refuse: the loop ends and the row passes. Every `categories`, `attr_tokens` and the new `return_tokens` clause is a `$regex`, so `TestHost` lets every row through. It also treats a missing key and `null` as different, which SQL does not (`json_extract … IS NULL` is true for both). The agreement test would pass whatever the clauses say. `T14`/`T20` in `roym_exchange` unit tests use the same host.

*Failure case.* A typo in `return_clause` (wrong token prefix) passes T13, because `TestHost` ignores the `$regex`. The error shows only on a real node, as an empty result.

*Fix.* Say which harness runs each of these three tests. The SQL-versus-evaluator test needs the real SQLite data layer: put it in the parity harness (it loads the real store on both builds) or in a `substrate` test with `SubstrateTestContext`. Keep the pure clause-shape asserts in `reads/tests` (they test the JSON, not the result). Do not extend `matches_value` to imitate SQL; a second filter engine is a second place to be wrong. Also move the 30-intent fixture to a shared fixture file so the parity scenario 336 can reuse it.

*Status:* Fixed (381cd40c)

#### P3 — major — A `query_ranked` that "passes through" skips the host's ABAC after-step and field masking

*Where:* D-F3-1, "The other hosts each pass it through, as for `query`" ([plan:537](slice-f3-implementation-plan.md#L537)); T3; [capabilities_store.rs:250-322](../../../../crates/sandbox_wasm/src/host_capabilities/capabilities_store.rs#L250).

*Problem.* In `sandbox_wasm`, `query` does more than call the store. It resolves the caller's query auth, reads the page, runs `apply_stage4` (the ABAC `authorizer` after-step, which can deny or redact rows) and then `strip_record` for each row (masked fields). The native host does not repeat this: it calls the same `HostStore::query` ([host.rs:142](../../../../crates/app_host_native/src/host.rs#L142)). The plan says only the `data_db` function reuses the sieve and the masked-field check (inside `do_query`). A `query_ranked` written beside `query` in `capabilities_store.rs` as a thin call to `store.query_ranked` returns rows the after-step would deny and masked values the caller must not see. The data layer's own doc says a post-hoc denial can shorten a page, and a ranked read has no cursor to continue with.

*Failure case.* A service with an ABAC policy on its collection reads it with `query-ranked`. The policy's after-step denies a row for this caller. `query` hides the row; `query-ranked` returns it with its score. Exchange does not use such a policy today, but the function is public to every guest.

*Fix.* In S2, say that `capabilities_store.rs` moves the body of `query` after `store.query(...)` into one shared function (auth, `apply_stage4`, `strip_record`) that `query` and `query_ranked` both call. Add a `sandbox_wasm` test with an ABAC policy and a masked field that runs `query` and `query-ranked` over the same rows and compares the rows. Say what a short ranked page means: no cursor, so the caller sees fewer rows. Write that in the WIT comment.

*Status:* Fixed (381cd40c)

#### P4 — major — The ranked read path leaves out how the score, the order and the 200-offering cut travel

*Where:* D-F3-7 ([plan:692-703](slice-f3-implementation-plan.md#L692)); [browse_ops.rs:149](../../../../crates/roym_exchange/src/app/browse_ops.rs#L149) (`read_listed`), [:197](../../../../crates/roym_exchange/src/app/browse_ops.rs#L197) (`scan_matches`); [search_ops.rs:306](../../../../crates/roym_exchange/src/app/search_ops.rs#L306) (`refine_by_offering`).

*Problem.* The plan swaps `collect_search_candidates` for one `query-ranked` call "in place of" it. The code around it does not allow that as written:
1. `read_listed` returns `(BrowseIndexRow, AreaMatch)`. The score has no place in it, and `scan_matches` builds `Matched` from it. The plan adds `Matched.relevance` but not the field that carries the score from the read to `Matched`.
2. `refine_by_offering` returns a `BTreeMap` keyed by `intent_id`. The order of the ranked read is lost at that point, and its choice among one offering's rows is by area only. The plan says "best row by area match, then score" but gives no change to the function (it is generic over `IndexRow`).
3. The read ceiling is 200 distinct offerings (`EXCHANGE_READ_LIMIT`). `limit = EXCHANGE_ROW_LIMIT` (800 rows) can hold up to 800 different offerings, so the cut "to the 200 best" has to be made in score order after the grouping. The plan does not say where.
4. `collect_search_candidates` sets `truncated` from the page cursor. A ranked read has no cursor, so `truncated.results` needs a rule (for example: it returned `limit` rows, or more than 200 offerings were left out).
5. `read_listed` serves three reads: results, facets and the other-currency count. The ranked call is for the results read only. The plan does not say that the other two keep today's path.
6. `status_cache::listed` drops rows **after** the read. That is the same order of work as today, but T18 says "the 200 read are the 200 best by score". With rows dropped by `listed`, fewer than 200 remain.

*Failure case.* An implementer follows the plan, replaces the call, and finds that `BTreeMap` puts the results in id order, so `relevance` order is lost. Or the `truncated` flag stays false for a ranked read that cut 600 rows.

*Fix.* Add to D-F3-7: the score is a field of the candidate (a small `Ranked<R>` or a `score: Option<f64>` next to the row) that `refine_by_offering` keeps for the winning row (best area precedence, then best score); the function returns a `Vec` in first-seen order (or sorts by score) instead of a map; the cut at 200 offerings is made after grouping, in score order; `truncated.results` is true when the read returned `limit` rows or when more than 200 offerings were left out; only the results read uses the ranked path. State in T18 that `listed` may leave fewer than 200.

*Status:* Fixed (381cd40c)

#### P5 — major — D-F3-9 puts the `fails-query` check in the wrong function, so "try the next copy" does not happen

*Where:* D-F3-9 ([plan:711-722](slice-f3-implementation-plan.md#L711)); [verify.rs:220](../../../../crates/roym_federated_query/src/verify.rs#L220) (`try_group`), [:284](../../../../crates/roym_federated_query/src/verify.rs#L284) (`verify_candidate`), [:305](../../../../crates/roym_federated_query/src/verify.rs#L305) (`build_verified_hit`); [lib.rs:85-98](../../../../crates/roym_federated_query/src/lib.rs#L85).

*Problem.* The plan says `build_verified_hit` runs the evaluator, a failing hit "is refused with `fails-query`, and the next occurrence from another source is tried". But `build_verified_hit` runs after `try_group` has chosen the winner and called the labeler. The refusal and the next-copy logic are in `try_group` (through `verify_candidate`, which today takes only `query_kind`). So a refusal in `build_verified_hit` has no next copy to try, and the hit's sources would already be labelled. The check also needs the query, the taxonomy and `now` in `verify_outcomes`, which carries only `query.kind()` ([lib.rs:98](../../../../crates/roym_federated_query/src/lib.rs#L98)).

*Failure case.* Source A returns a version of an offering that fails the query (a stale version). Source B returns a newer version that passes. With the check in `build_verified_hit`, A wins `try_group`, the hit fails, and it is refused. B's good copy is dropped for the whole find.

*Fix.* Move the evaluator call into `verify_candidate` (next to the kind check), pass a small `QueryCheck { query, taxonomy }` from `find` through `verify_outcomes` and `try_group`, and refuse with reason `fails-query` there. The same-envelope branch needs no second check (same payload, same verdict). T21 must have two sources with two versions of one intent: the failing copy first, the passing copy second. Add `area_match` and `distance_m` from the result of the same call in `build_verified_hit`.

*Status:* Fixed (381cd40c)

#### P6 — major — With Q8 (b), PR 1 holds a both-builds test (T3) that no guest can run

*Where:* Q8 ([plan:280-288](slice-f3-implementation-plan.md#L280)), S2, T3 ([plan:895](slice-f3-implementation-plan.md#L895)), the Q1 argument "the test components stay byte-for-byte the same".

*Problem.* Stage 1 is the WIT function, the hosts and `data_db`. No Roym service calls `query-ranked` before S8 (stage 3). T3 says "one parity scenario 333 through the WASM and native hosts", but a parity scenario calls a Roym method, and no Roym method uses the new function in PR 1. The only fixture that calls the data layer from a guest is `test-components/data-layer-test`, which the plan wants unchanged.

*Failure case.* PR 1 is reviewed with a T3 that was never run on the WASM side. The WASM host's `query_ranked` and the guest shim (`app_host/guest.rs`) first run in PR 2, with the whole of stage 3 on top.

*Fix.* Either (a) extend `test-components/data-layer-test` with one call to `query-ranked` and a `sandbox_wasm` test that runs it (and fix the Q1 sentence: only `data-layer-test` changes), or (b) say that T3's both-builds half runs in stage 3 (scenario 333 after S8) and that PR 1 is tested through `data_db` and `TestHost` only. I prefer (a): it keeps PR 1 whole.

*Status:* Fixed (381cd40c)

#### P7 — minor — The plan does not say which of the three reads gets each new clause, and what the category facet does with `categories`

*Where:* D-F3-5; [reads.rs:25-56](../../../../crates/roym_core/src/browse/reads.rs#L25).

*Problem.* `reads` builds three filters. The result filter holds every column clause. The facet filter holds only `intent_ids`, category and price. The other-currency filter holds `intent_ids`, category, attributes and the other-currency clauses. D-F3-5 says where `include_unpriced` goes (`price_clauses`, which both the result and facet reads use) but not for `in_return`, `categories` and `remote`. A facet read or other-currency read without `in_return` is filled with up to 200 (or 50) rows that the evaluator then drops, which is the point 2.2-4 problem again, now for the counts. The `categories` field has no `Skip` handling: `evaluate(…, Skip::Category)` skips only `query.category`.

*Failure case.* A person sends `in_return = [eep]` with a price filter in USD. The other-currency read takes the first 50 offerings in INR, none of which accepts EEPs. `skipped_currency` says 0 although more exist. Or a category facet is built from rows already cut to `categories`.

*Fix.* Add a table to D-F3-5: for each of the three reads, which new clauses it holds (result: all; facets: `include_unpriced` and `categories` widened as the category is today; other-currency: `categories`, `in_return`, `remote`). Say that `Skip::Category` also skips `categories`, or that no category facet is built when `categories` is set and the facet code returns an empty category facet. Add a test row for each read.

*Status:* Fixed (381cd40c)

#### P8 — minor — `screens/exchanges.ts` is at 799 lines; "at most 5 lines" takes it over 800

*Where:* D-F3-13, section 7.4 ([plan:966](slice-f3-implementation-plan.md#L966)); [exchanges.ts](../../../../crates/roym_web/ui/src/screens/exchanges.ts) (799 lines).

*Problem.* AGENTS.md sets 800 lines for a production file. The file is 799; five more lines make 804. The xtask gate covers only `*.rs`, so no tool will catch it ([file_lengths.rs](../../../../xtask/src/file_lengths.rs)).

*Fix.* Say that the change in `exchanges.ts` is net zero or negative: move the query-building block at [:419](../../../../crates/roym_web/ui/src/screens/exchanges.ts#L419) into a new file (for example `exchanges/query_builder.ts`, which also takes the `sort` value) and call it with one line. Add the check to the step: `wc -l` on the file before the commit.

*Status:* Fixed (381cd40c)

#### P9 — minor — The new methods need rows the plan does not list

*Where:* B9, B13, S9, S10; [router.rs:99](../../../../crates/roym_core/src/router.rs#L99) (`exchange.find` row); [api.rs:77](../../../../crates/roym_exchange/src/api.rs#L77); [shapes_exchange.rs:542-553](../../../../crates/roym_web/tests/method_contract/shapes_exchange.rs#L542).

*Problem.* `exchange.find-for-want` is a local method. It needs an exact `("exchange.find-for-want", EXCHANGE, MethodAuth::Owner)` row in `ROUTES` (the `exchange.` methods are listed one by one; there is no prefix row), a row in the `exchange` method table in `api.rs`, a shape and a contract test (both builds) in `method_contract`, and the method list in the developer guide. `transaction.counterparties` routes by the `transaction.` prefix but needs its `api.rs` row, a shape and a contract test. The plan names parity scenarios and unit tests, but not these.

*Failure case.* The method works in a unit test and answers `-32601` (method not found) from the Hub, or `method_contract` fails on a missing shape.

*Fix.* Add the four places to S9 and S10 and a test row for each (T28 and T29 add "method_contract shape on both builds").

*Status:* Fixed (381cd40c)

#### P10 — minor — B10's "the local part of a find" does not exist; a source that is the own exchange goes through `call_all`

*Where:* B10 ([plan:470](slice-f3-implementation-plan.md#L470)), S0 third bullet; [client_find.rs:54](../../../../crates/roym_exchange/src/app/client_find.rs#L54), [gather.rs:27](../../../../crates/roym_federated_query/src/gather.rs#L27).

*Problem.* `exchange.find` calls `federated_query::find(host, None, …)`, so there is no in-process local part. Every source, including this node's own exchange when it is in `sources`, is called with `CallTarget::Service(address)`. The plan's S0 bullet asks "confirm the local part calls `browse` in process"; the answer is that it does not. What the own exchange sees as the caller (`Internal`, or `Verified` with this node's own DID) is not shown in the plan. If it is `Verified`, the node counts itself in a slot and, at 600 an hour, locks itself out.

*Fix.* Replace the S0 bullet with a test in T23: this node's own exchange is a source of its own `find`; assert the origin and that no slot row is written. If the origin is `Verified(own DID)`, skip the slot when the caller DID is this node's own DID. Fix B10's wording.

*Status:* Fixed (381cd40c)

#### P11 — minor — **Find offerings** sends a private want's area, budget and `gives` to every exchange the person uses

*Where:* D-F3-6, D-F3-10, B9; the "How this is shown" bullet 1 ([plan:164-167](slice-f3-implementation-plan.md#L164)).

*Problem.* `query_for_want` copies the want's categories, required attributes, area, budget and `gives` into a query that `exchange.find` sends to every source. A want that was never published, or was published to one exchange only, then reaches all of them. The budget is the maximum the person will pay, and a circle area holds a centre point. A seller's exchange can read both. A person who taps one button does not choose these fields. The Exchanges search already sends a typed price and area, so the exposure is the same kind, but the person sees each field there.

*Fix.* Before the first use (or in the button's help text) the Hub shows "This sends the want's category, area, budget and what you give to the exchanges you use." Consider limiting the first version to the exchanges the want was published to (`exchange.published-to`), with a switch for all. Add a line to the demo and to the user guide.

*Status:* Fixed (381cd40c)

#### P12 — minor — `matching::pair` does not check the want itself

*Where:* D-F3-6 ([plan:655-657](slice-f3-implementation-plan.md#L655)), T27; [eval.rs:81-87](../../../../crates/roym_core/src/browse/eval.rs#L81).

*Problem.* `pair` is `evaluate(query_for_want(want), offering…)`. `evaluate` checks that the *item* is active and, for a want item, that its close time has not passed. In `pair` the item is the offering, so a want that is withdrawn or past its close time still gives `true`. The plan says F4 calls `pair` after its SQL pre-read; F4's own read may use a stale standing-want row. IM-3 does not list the want's status, but IM-13 and IM-21 say a closed want ends all matching.

*Fix.* `pair` first checks the want: `payload.kind == Want`, `status == Active`, `closes_at_secs > now`. T27 gets those three rows.

*Status:* Fixed (381cd40c)

#### P13 — minor — The relevance formula has edge cases and the cursor can drift on its own

*Where:* D-F3-7 ([plan:663-690](slice-f3-implementation-plan.md#L663)), T15, T16; [page.rs:145-208](../../../../crates/roym_core/src/browse/page.rs#L145).

*Problem.*
1. `1000 × score / best` divides by `best`. FTS5 can return a score that is `0`, and the host's score is `-bm25`. State the rule for `best <= 0` (text points 0 for every row) and for a negative score.
2. The relevance cursor holds the key of the last row. The key includes freshness in whole points: 200 points over 90 days is one point every 10.8 hours. Two requests made a few seconds apart can compute a row's key on both sides of a rounding step, so a row repeats or is skipped at the page edge, even on a fixed index. The EM doc accepts drift from index changes (EM doc:357), not from the clock.
3. `radius_m` is "half the diagonal" for a bbox; for a named area or no area, say the distance part is 0 (not `300`).
4. `semantic: Some(n)` can be negative or large; say it is clamped, or that the type holds 0 to 1000.

*Fix.* Add the four rules to D-F3-7 and T15. For (2) compute freshness in whole days of age (`age_secs / 86_400`), so a key changes once a day, and say the cursor can still repeat or miss a row near midnight of a day step.

*Status:* Fixed (381cd40c)

#### P14 — minor — Relevance with no text still orders only the first 200 rows by id, and "For you" is the default

*Where:* D-F3-7 last sentence ("With no text, the rows come as today"), B6; [search_ops.rs:257](../../../../crates/roym_exchange/src/app/search_ops.rs#L257).

*Problem.* The ranked read needs `$search`. Without text, `read_listed` reads the first 200 offerings in `id` order and then sorts them by distance and freshness. That is the F0 P7 problem (the best rows may never be read) for the case the plan itself builds: **Find offerings** has no text, and "For you" is the default sort. At an exchange with more than 200 matches the nearest, freshest offering can be left out and the person sees a cut list in a "relevance" order.

*Fix.* Say it in the plan, and either (a) accept it for F3 and show `truncated.results` in the Hub and `roymctl` ("more results exist; narrow the search"), with a backlog row, or (b) let `query-ranked` take a numeric order field when there is no `$search`. I prefer (a): the hard filters already narrow the read, and the problem is the same as `newest` today. T18 must not claim more than the text case.

*Status:* Fixed (381cd40c)

#### P15 — minor — The slot's refusal shape differs between B10 and B12, and the client side of `rate-limited` is not planned

*Where:* B10, B12, D-F3-11, T23; [obligation limits.rs:150](../../../../crates/roym_obligation/src/app/limits.rs#L150) (`is_rate_limited` compares the message); [obligation app.rs `refused`](../../../../crates/roym_obligation/src/app.rs#L66).

*Problem.*
1. B10 says exchange answers `-32602` "with `data.code = "rate-limited"`". Obligation's `refused` is `Response::invalid_params(code)` with no `data`, and `is_rate_limited` tests `message == "rate-limited"`. B12 says obligation's "codes and rows are the same". A shared function returns one shape; either exchange has no `data` or obligation gains it. Pick one and say so.
2. The client side is not planned. A source that answers `rate-limited` becomes `SourceError::Refused { code: -32602, message: "rate-limited" }` ([gather.rs:85](../../../../crates/roym_federated_query/src/gather.rs#L85)). The Hub shows a generic error. Say what the Hub and `roymctl` show ("this exchange is busy, try later").
3. The one slot counts `search`, `info` and `publish` together. A shop that republishes more than 600 offerings an hour (a price change for a large catalogue) is refused for the rest of the hour. Say whether that is accepted, and what the publisher sees.
4. A friend exchange that forwards searches (F5) calls with one DID for all its users, so all of them share 600 an hour. Add a line that F5 must count forwarded calls apart (EM-35's forwarding limits).
5. `delete_old_counters` reads every counter id with no filter before it deletes 200. With many slots this is a full scan each drive. Filter by bucket, or stop reading at the cap.

*Fix.* Decide (1), add the client text for (2), and write (3) to (5) as one sentence each in D-F3-11 and the backlog.

*Status:* Fixed (381cd40c)

#### P16 — minor — The shared `wire_slot` module needs row helpers that exist only in `obligation`

*Where:* D-F3-11 ([plan:735-742](slice-f3-implementation-plan.md#L735)); [limits.rs:6-12](../../../../crates/roym_obligation/src/app/limits.rs#L6) (`store::{get_row, put_row, create_rows, ensure_counters, counter_key, SaltRow, CounterRow}`).

*Problem.* `salt`, `bump` and `delete_old_counters` call functions that live in obligation's `store` module and use its constants `SETTINGS`, `SALT_ID`, `COUNTERS`. The plan's `SlotStore { settings, salt_id, counters }` carries the names, but not those helpers. The exchange has its own `put_json`/`ensure_coll`. Copying them fails the duplication ratchet; moving them needs a place. The salt race (`create_rows` returns a clash) needs the batch `create` of the data layer.

*Fix.* List in D-F3-11 what moves to `roym_core::wire_slot` (the two row types, `counter_key`, the get/put/create helpers over `AppDataLayer`, `ensure_counters`) and what obligation keeps. T22 must run obligation's existing slot tests against the moved code unchanged.

*Status:* Fixed (381cd40c)

#### P17 — minor — Stale browse rows on a running node: the catalog has no rebuild, and the backlog row names only the exchange

*Where:* section 3.2, section 8 ("Old exchange index rows need `exchange.reindex`"); [catalog backup.rs:98](../../../../crates/roym_catalog/src/app/backup.rs#L98).

*Problem.* The catalog's `intent_browse` rows gain `remote` and `return_tokens` too, and `catalog` has no reindex method. A saved offering gets the new columns only when it is saved again. A `shop.browse` with `in_return` or `include_remote` on an old row returns nothing. The pre-release rule allows this, but the backlog row and the operator note name only the exchange.

*Fix.* Close the S0 question now: `catalog` `SCHEMA_VERSION` stays 11 (the bundle holds no browse rows). Add the catalog to the backlog row and the developer-guide note: "save the offering again, or import a bundle".

*Status:* Fixed (381cd40c)

#### P18 — minor — The SQL sketch in D-F3-1 calls `bm25` where SQLite does not allow it, and omits the planner hint

*Where:* D-F3-1 ([plan:522-526](slice-f3-implementation-plan.md#L522)); [query.rs:92-115](../../../../crates/data_db/src/sqlite/query.rs#L92).

*Problem.* The sketch selects `-bm25(r) AS score` in the outer query, where `r` is a subquery alias. FTS5's `bm25()` works only on the FTS table inside the query that holds the `MATCH`. It must be computed in the subquery (`SELECT rowid, bm25(_text_x_tri) AS s FROM _text_x_tri WHERE … MATCH ?`) and read as `r.s` outside. Also, the existing text query orders by `+{collection}.id` and filters by `+{collection}.id > ?` so that SQLite does not choose the `id` index over the text index; a ranked query needs the same care or it can scan the table for a common word (the S0 timing test is the right guard).

*Fix.* Correct the sketch (bm25 in the subquery, `-s AS score` outside) and say that the ORDER BY and any id test use the `+` form. Add the plan of the query (`EXPLAIN QUERY PLAN`) to the S0 check.

*Status:* Fixed (381cd40c)

#### P19 — minor — Link and doc errors

*Where:* plan line 16 and D-F3 text "IN doc:89"; section 9; section 2.2 point 9.

*Problem.*
1. IN-4 is at IN doc:90 ([change.md:90](../../changes/roym-intents/change.md)); line 89 is IN-3. The plan cites 89 twice (header and the "IN doc only for IN-4" bullet).
2. The IN doc also states two rules F3 builds on: `gives` has the shape of `accepts` and is compared entry by entry (IN doc:282), and the budget is compared only with a price in the same currency (IN doc:283). The plan cites neither. Q4 should cite 283.
3. [task.md](task.md) names the F3 row "Hard filters (browse query, time window, in-return check)". The plan drops the time window (question 13). Add the task.md row to the close-out list so the row says what was built.
4. The ML doc link `ML doc:375` is the decision text; the criterion is ML-26 at line 135. Cite both.

*Fix.* Correct the four places.

*Status:* Fixed (381cd40c)

#### P20 — minor — "For you" can reorder only the merged page that `exchange.find` returns

*Where:* D-F3-12, Q6, IM-8 deviation ([plan:394-397](slice-f3-implementation-plan.md#L394)); [lib.rs:85](../../../../crates/roym_federated_query/src/lib.rs#L85) (a find has no cursor; page size at most `MAX_SEARCH_RESULTS`).

*Problem.* `exchange.find` takes no cursor and returns one page from each source in that source's own relevance order. Personal ranking then orders that page. A contact's offering that is 40th at an exchange is not on the page and cannot move up. The plan's user text says "results from people they know move up", which holds only inside the page.

*Fix.* Add to the IM-8 deviation: "personal ranking orders the merged page that the find returned; it does not search deeper". Change the "How this is shown" bullet 2 to match. A deeper personal search (more results per source) is a backlog row.

*Status:* Fixed (381cd40c)


## Code review round 1 — Gemini 3.8 Flash, 2026-12-21

Branch reviewed: `feat/m08f-f3-filters-relevance` at `492f8c90` (PR [#454](https://github.com/syneroym/syneroym/pull/454), written by DeepSeek v4.1 Flash). Diff reviewed: `git diff origin/main...HEAD` (134 files changed).
This is the first code review round. Plan review items P1 to P20 were marked fixed in `381cd40c` before implementation.

**CI proof (`gh pr checks 454`):** all checks pass (0 cancelled, 0 failing, 10 successful, 2 skipped, 0 pending): `CI Pipeline`, `Enforce CLA Checkbox`, `Lints, licenses & checks`, `Playwright E2E`, and `Test 1/6` to `Test 6/6`. `Benchmarks` and `Code Coverage` were skipped. No full local suite or `mise run verify` was run.

**Summary:** 0 blockers, 1 major, 7 minor (R1 to R8). 8 open.

### What was checked and found correct

- **Data layer and ranked read (`D-F3-1`).** `data-layer.wit` adds `query-ranked`, `ranked-options` and `ranked-record` (`%record` in WIT, `record` in Rust) without changing `query`. `query_ranked.rs` puts `bm25` inside the FTS subquery, orders by `score DESC, +{collection}.id ASC`, caps `limit` at `MAX_QUERY_PAGE_SIZE` (1000), and binds `rank.expr`, sieve params, filter params and limit in the exact SQL placeholder order. `run_prepared_read` enforces identifier check, CLS-masked-field refusal, sieve merge and watchdog equally for `query` and `query_ranked`. `filter.rs` / `text_match.rs` refuse missing, multiple, `$or`-nested and `$not`-nested `$search` terms. `sandbox_wasm`, `app_host`, `app_host_native`, `TestHost` and `data-layer-test` all implement it.
- **Query fields, columns and evaluator (`D-F3-2` to `D-F3-5`).** `BrowseQuery` adds `include_unpriced`, `include_remote`, `in_return` and `categories: Option<Vec<String>>`; `check()` refuses `categories` with `category`, empty `categories`, more than 8 codes, and invalid/over-bound `in_return`. `stated_returns` applies Q3 (c) in one helper shared by `BrowseColumns` and `BrowseItem`. `eval.rs`'s `unpriced` check matches `BrowseColumns::from_payload` because `variant.amount_minor` is non-optional. `reads.rs` and `facets.rs` apply the new clauses across results, facets and other-currency reads, keep `$search` at top level, and return an empty category facet when `categories` is set. `data_db`'s `$regex` compiles to SQL `LIKE '%pattern%'`, so `|` tokens are literal delimiters, not regex alternation.
- **Matching and relevance (`D-F3-6` to `D-F3-8`).** `matching::pair` checks `want.kind == Want`, `status == Active`, and `closes_at_secs > now` before calling `evaluate` on `query_for_want`. `relevance.rs` matches the D-F3-7 weights and P13 edge cases (`best <= 0`, negative score, zero radius / no area, whole-day freshness, clamped semantic slot). `area::radius_m` and `area::center_distance_m` handle circle, bbox and named areas. `search_ops::index_text` includes want description and translations. `browse_ops/ranked.rs` preserves candidate scores through `refine_by_offering`, sorts descending by score then `intent_id`, keeps `sources` indices aligned through `finalize_matched`, and sets `truncated` when the ranked read hits `EXCHANGE_ROW_LIMIT` or more than 200 offerings match before `listed`.
- **Client check, `exchange.find-for-want` and `transaction.counterparties` (`D-F3-9`, `D-F3-10`, `D-F3-12`).** `roym_federated_query` runs `browse::check_result` inside `verify_candidate`, refuses failing copies with `fails-query`, tries the next source's copy, checks non-identical later copies, and sets `area_match` and `distance_m`. `exchange.find-for-want` is routed in `router.rs` as `MethodAuth::Owner`, registered in `api.rs`, checks `want-unknown`, `not-a-want` and `want-closed`, and shares `client_find::run_find`. `transaction.counterparties` is registered in `api.rs`, returns distinct counterparty DIDs newest first, default 200 and capped at 500. Both are covered by `method_contract` (table counts 38 and 58).
- **Wire slot wiring (`D-F3-11`).** `roym_exchange/src/app.rs` meters verified wire calls after `admit`, skips `Caller::Internal` and the exchange's own DID, uses limit 600, and returns `-32602` with message `rate-limited` and no `data`. `roym_obligation/src/app/limits.rs` reuses `roym_core::wire_slot` with its 60-per-hour limit and existing keys.
- **Hub UI, `roymctl`, substrate E2E and demo story 93 (`D-F3-13`, `D-F3-14`).** `exchanges.ts` is 789 lines (down from 799), `host.rs` is 778, `service_store.rs` is 783, `roymctl/tests.rs` is 781, `editor.ts` is 316. `contacts.list` returns an array matching `personal_rank.ts`. `sourceErrorWords` and `roymctl`'s `source_note` both match `SourceError::Refused` with `message == "rate-limited"` (confirmed in `gather.rs:111,132`). `exchanges-truncated` and `exchanges-hit-remote` are wired in `en.ftl` and `hi.ftl`. `roym_find_filters_e2e.rs` and story `93-roym-find-filters.spec.ts` cover the new end-to-end flows.
- **Change docs and planning-ref gate.** `python3 .github/scripts/check-planning-refs.py` passed with no citations. EM doc `D-EM-20` to `D-EM-24` and Deviations, IM doc Deviations, and IN doc IN-4 deviation match the plan's owner decisions and section 2.3. Named tests in IM-3 to IM-8 and IM-19 to IM-21 exist. `catalog` (11) and `exchange` (12) schema versions are unchanged.

### Findings

#### R1 — major — `wire_slot::delete_old_counters` does not bound examined rows

*Where:* [wire_slot.rs:212-249](../../../../crates/roym_core/src/wire_slot.rs#L212)

*Problem.* The doc comment says `delete_old_counters` deletes old rows "at most `max` rows examined and deleted per run", and `exchange.drive` calls it with `max = 200` inside the first second of its 3 s budget ([drive.rs:45-49](../../../../crates/roym_exchange/src/app/drive.rs#L45)). The loop checks only `if deleted as usize >= max` (line 230). It never counts examined rows, so it pages through the entire collection when rows are current-bucket counters or non-counter rows (such as `salt` in `wire_slots`).

*Failure case.* An exchange with 4,096 current-hour slot rows and 0 old rows in `wire_slots` reads all 4,097 rows (21 sequential pages) on every `exchange.drive`, spending its drive budget on rows it cannot delete. `obligation`'s counter collection has the same problem under the shared helper.

*Fix.* Track an `examined` counter alongside `deleted`, increment it for every row inspected (including skipped current-bucket rows and `salt`), and return early when `examined >= max` (or accept a separate `max_examined` cap). Expand [wire_slot/tests.rs:59-77](../../../../crates/roym_core/src/wire_slot/tests.rs#L59) with more than `max` current-hour rows to prove the loop stops at `max`.

*Status:* Fixed (8d78fd13); proof: restoring the deleted-only cap made `delete_stops_after_examining_max_rows` fail (`one page examines at most max rows`), then reverted.

#### R2 — minor — Duplicate test function in `sandbox_wasm`

*Where:* [abac_integration.rs:67-125](../../../../crates/sandbox_wasm/tests/abac_integration.rs#L67) and [abac_ranked_integration.rs:18-76](../../../../crates/sandbox_wasm/tests/abac_ranked_integration.rs#L18)

*Problem.* `stage4_and_cls_apply_equally_to_query_and_query_ranked` is duplicated verbatim in both integration test files.

*Failure case.* Maintenance drift: fixing or extending the test in one file leaves the duplicate stale in the other.

*Fix.* Remove one copy (keep `abac_ranked_integration.rs` and delete the duplicate from `abac_integration.rs`, along with the now-unused `RankedOptions` import if unused).

*Status:* Fixed (f5116408)

#### R3 — minor — Lost "why" comments when extracting `project_query_rows`

*Where:* [capabilities_store.rs:108-137](../../../../crates/sandbox_wasm/src/host_capabilities/capabilities_store.rs#L108)

*Problem.* Moving the post-store logic of `query` into `project_query_rows` dropped two comments that were on `main`: why surviving records are rebuilt from `candidates` instead of re-aligning against `rows`, and why an `apply_stage4` error must fail closed via `map_abac_error` instead of returning an empty page (`next_cursor: None` would falsely mean "no more pages").

*Failure case.* A later change could turn the after-step error branch into a silent empty result, hiding denied-vs-broken failures in both `query` and `query_ranked`.

*Fix.* Restore both comments in `project_query_rows`, noting that for `query_ranked` a silent empty list would also look like zero matches.

*Status:* Fixed (f5116408)

#### R4 — minor — Contract test name claims an off-node check it does not run

*Where:* [contract_exchange.rs:341-349](../../../../crates/roym_web/tests/method_contract/contract_exchange.rs#L341)

*Problem.* `exchange_find_for_want_is_refused_off_node_and_parity_on_both_builds` only calls `both_rpc` locally and asserts `want-unknown`. It never invokes `exchange.find-for-want` over the wire (that is only covered generically by `every_method_answers_off_the_node_as_its_wire_rule_says`).

*Failure case.* A reader relying on the test name thinks this test directly proves the `-32013` wire refusal for `exchange.find-for-want`.

*Fix.* Either add an explicit wire call expecting `-32013`, or rename the test to `exchange_find_for_want_unknown_parity_on_both_builds`.

*Status:* Fixed (ecc789db)

#### R5 — minor — `wire_slot` tests skip the salt race-loser branch

*Where:* [wire_slot/tests.rs:80-94](../../../../crates/roym_core/src/wire_slot/tests.rs#L80)

*Problem.* `a_racing_salt_write_keeps_one_salt` calls `wire_slot::salt` once and then calls `create_rows` directly to check that a second create clashes. It never exercises the clash-and-reread path inside `wire_slot::salt` ([wire_slot.rs:146-150](../../../../crates/roym_core/src/wire_slot.rs#L146)).

*Failure case.* A bug in `wire_slot::salt`'s race-loser branch would pass this test.

*Fix.* Make a test that exercises `wire_slot::salt` losing the `create_rows` race (e.g., via a test host fault/interleaving hook or splitting the helper) and assert it returns the winner's salt.

*Status:* Fixed (8d78fd13); proof: making `resolve_salt_create` return the candidate on a clash made `a_lost_salt_create_race_returns_the_winner_salt` fail, then reverted.

#### R6 — minor — **Find offerings** sends the query before the user can read the notice

*Where:* [find_offerings.ts:27-32](../../../../crates/roym_web/ui/src/wants/find_offerings.ts#L27)

*Problem.* Clicking **Find offerings** sets `notice.hidden = false` and immediately calls `exchange.find-for-want` in the same click handler. The notice is hidden until after the click starts sending the want's category, area, budget and `gives` to every exchange the person uses.

*Failure case.* A first-time user cannot read what will be sent before the data leaves their node. Plan P11 asked to show the notice before the first use or in the button's help text.

*Fix.* Keep the notice visible next to the button before clicking (as help text), or make the first click show the notice with a confirm button before sending. Update `find_offerings.test.ts` and story 93 to match.

*Status:* Fixed (dbb68797); proof: setting the notice hidden again made `find_offerings.test.ts` fail (`expected true to be false`), then reverted.

#### R7 — minor — Multi-segment `::` paths in added Rust code

*Where:* [verify.rs:314-321](../../../../crates/roym_federated_query/src/verify.rs#L314), [app.rs:194-195,210-211](../../../../crates/roym_exchange/src/app.rs#L194), [drive.rs:45](../../../../crates/roym_exchange/src/app/drive.rs#L45)

*Problem.* Added lines use inline multi-segment paths instead of importing types/parent modules: `syneroym_roym_core::intent::IntentKind::Want` / `Offer` (even though `IntentKind` is already imported at line 11 of `verify.rs`), `syneroym_roym_core::wire_slot::SlotStore` / `take_slot` / `delete_old_counters`, `syneroym_roym_core::clock::now_secs`, and `crate::app::WIRE_SLOT_STORE`.

*Failure case.* Style drift against `AGENTS.md`'s import rule (types via `use`, functions qualified by parent module).

*Fix.* Use the already-imported `IntentKind` in `verify.rs`, and add `use` imports for `clock`, `wire_slot`, `SlotStore` and `WIRE_SLOT_STORE` in `roym_exchange/src/app.rs` and `drive.rs`.

*Status:* Fixed (019a2de1)

#### R8 — minor — Minor doc/comment inaccuracies

*Where:* [deferred-backlog.md:830](../../../deferred-backlog.md#L830), [roym-exchange-membership/change.md:142](../../changes/roym-exchange-membership/change.md#L142), [exchange_filters.rs:177](../../../../crates/roym_web/tests/dual_build_parity/exchange_filters.rs#L177)

*Problem.* Three small inaccuracies:
1. `deferred-backlog.md:830` cites `crates/app_host_native/tests` for the native host ranked-read test; that directory holds only `dual_build_parity`. The ranked-read test is `native_host_ranked_read_orders_by_score_and_refuses_bad_filter` in `crates/app_host_native/src/factory.rs:541`.
2. `roym-exchange-membership/change.md:142` cites `exchange_filters::scenario_337`; the test function name is `scenario_337_find_for_want_refusals_and_fitting_result_parity`.
3. `exchange_filters.rs:177` says the node's own exchange as a find source "runs in process"; it goes through `CallTarget::Service` and skips the slot row because the caller is `Internal` or matches `own_did` (plan P10).

*Failure case.* Readers looking up the cited test or tracing the call path are sent to the wrong place.

*Fix.* Fix the three references to match the real paths, names and call path.

*Status:* Fixed (9a7399d1)


## Code review round 2 — Gemini 3.8 Flash, 2026-12-21

Branch reviewed: `feat/m08f-f3-filters-relevance` at `9e2ebeaa` (fix commits `8d78fd13`, `f5116408`, `019a2de1`, `ecc789db`, `dbb68797`, `9a7399d1`).

**CI proof (`gh pr checks 454`):** on `9e2ebeaa`, `Enforce CLA Checkbox` passed, `Benchmarks` and `Code Coverage` skipped, and `Lints, licenses & checks`, `Playwright E2E`, and `Test 1/6` to `Test 6/6` were still pending when checked (wait for green before merging). `python3 .github/scripts/check-planning-refs.py` passed locally.

**Summary:** 0 blockers, 0 major, 0 minor. 0 open.

### Round 1 items checked

- **R1 — confirmed fixed (`8d78fd13`).** `wire_slot::delete_old_counters` now tracks `examined` alongside `deleted`, increments it for every inspected row (including skipped current-bucket and non-counter rows), and returns early inside and after the page loop when `examined >= max`. `delete_stops_after_examining_max_rows` seeds 10 current-hour rows with `max = 3` and asserts `deleted == 0`, one query, and `limit == Some(3)`.
- **R2 — confirmed fixed (`f5116408`).** The duplicate `stage4_and_cls_apply_equally_to_query_and_query_ranked` copy and its unused imports (`json`, `RankedOptions`) were removed from `crates/sandbox_wasm/tests/abac_integration.rs`.
- **R3 — confirmed fixed (`f5116408`).** Both "why" comments are restored in `project_query_rows` in `crates/sandbox_wasm/src/host_capabilities/capabilities_store.rs`, explaining both `query` and `query_ranked`.
- **R4 — confirmed fixed (`ecc789db`).** Renamed to `exchange_find_for_want_unknown_parity_on_both_builds` in `crates/roym_web/tests/method_contract/contract_exchange.rs`.
- **R5 — confirmed fixed (`8d78fd13`).** Extracted `resolve_salt_create` and added `a_lost_salt_create_race_returns_the_winner_salt`, covering both the clash-and-reread branch and the fresh branch.
- **R6 — confirmed fixed (`dbb68797`).** Removed `notice.hidden` toggling in `crates/roym_web/ui/src/wants/find_offerings.ts` so the privacy notice is visible before clicking; updated `find_offerings.test.ts` and demo story `93-roym-find-filters.spec.ts` to assert visibility before clicking.
- **R7 — confirmed fixed (`019a2de1`).** Replaced inline multi-segment paths in `crates/roym_exchange/src/app.rs`, `crates/roym_exchange/src/app/drive.rs`, and `crates/roym_federated_query/src/verify.rs` with `use` imports.
- **R8 — confirmed fixed (`9a7399d1`).** Fixed the native host test path in `docs/planning/deferred-backlog.md:830` (`native_host_ranked_read_orders_by_score_and_refuses_bad_filter` in `crates/app_host_native/src/factory.rs:541`), the full test name in `docs/planning/changes/roym-exchange-membership/change.md:142` (`scenario_337_find_for_want_refusals_and_fitting_result_parity`), and the own-exchange comment in `crates/roym_web/tests/dual_build_parity/exchange_filters.rs:177`.

No new findings were introduced by the fix commits.


## Code review round 3 — Claude Opus 5.5 (Claude Code), 2026-12-21

Branch reviewed: `feat/m08f-f3-filters-relevance` at `b99b5d6f` (PR [#454](https://github.com/syneroym/syneroym/pull/454), written by DeepSeek v4.1 Flash). Diff reviewed: `git diff origin/main...HEAD` (135 files). This round checks the commits after round 2 (`f8eeb8c2`, `b99b5d6f`) and is also a full independent review of the whole diff against the plan and `AGENTS.md`.

**Round 2 items.** Round 2 has no item marked Fixed or Rejected, so there is nothing to re-check from it. The two commits after round 2 change only an `obligation` test (`f8eeb8c2`) and `status.md` (`b99b5d6f`). The `obligation` test change is a symptom of R9 below.

**CI proof (`gh pr checks 454`) on `b99b5d6f`: not green.** `Lints, licenses & checks`, `Test 1/6` to `Test 6/6` and `Check CLA Agreement` pass. `Benchmarks` and `Code Coverage` are skipped. `Playwright E2E` fails (so `CI Pipeline` fails): demo story `81-roym-eep-demand.spec.ts` timed out after 60 s while it waited for the received demand on Alice's screen (22 passed, 1 failed). The same Rust and Hub code passed `Playwright E2E` on `67920f83`, and `b99b5d6f` changes only a test file and docs, so this looks like a flaky test, not an F3 bug. See R10. No full local suite or `mise run verify` was run.

**Local proofs run in this round.** `cargo nextest run -p syneroym-roym-obligation`: 127 passed (matches `status.md`). `cargo nextest run -p syneroym-roym-core wire_slot`: 7 passed (matches `status.md`). A temporary probe test for R9 failed as predicted and was then removed (`git checkout`). `python3 .github/scripts/check-planning-refs.py` passed.

**Summary:** 0 blockers, 1 major, 4 minor (R9 to R13). 5 open.

### What was checked and found correct

- **Ranked read (`D-F3-1`).** In `query_ranked.rs`, the parameter order matches the SQL placeholders: rank expression, sieve parameters, filter parameters, then limit. `bm25` is inside the FTS subquery. The order is `score DESC, +{collection}.id ASC`. The limit caps at 1000. In ranked mode, `compile_search` ranks by the trigram index when there is a word of three or more characters, and filters by the word index. It refuses a second `$search`. The filter compiler still refuses `$search` under `$or` and `$not`, and the `$not` branch restores `is_conjunct` before it returns the error. `run_prepared_read` keeps the identifier check, the masked-field refusal, the sieve merge and the watchdog for both `query` and `query_ranked`. The native host calls the same `store::Host` impl as the WASM host, so both builds run one `project_query_rows` (ABAC after-step and masking). The two "why" comments from `main` are kept.
- **Query fields and the evaluator (`D-F3-2` to `D-F3-4`).** `check()` bounds match B2. A want's `gives` (at most 3 entries, one per kind, at most 8 goods codes) and its required attributes (at most 16) always fit these bounds, so `query_for_want` never builds a query that `check()` refuses. `stated_returns` is the only place that applies Q3 (c); both `BrowseColumns` and `BrowseItem` call it. `returns_fit` and `return_clause` agree in both directions. Offer: an asked `wheat` gets the tokens `g:wheat` and `g:grain`. Want: an asked `grain` gets `g:grain` and its children. `category_matches` is used in the same direction. `evaluate` does not test `text`, so the new client check cannot refuse a hit that the exchange found by FTS (for example a word in a want's description). One small change from `main`: a quote-only offering in another currency was `OtherCurrency` and is now `NoMatch` when `include_unpriced` is false. This matches the SQL: the other-currency read already needs `price_min_minor >= 0`.
- **Exchange search (`D-F3-5`, `D-F3-7`, `D-F3-8`).** `area_and_text_clauses` keeps `$search` at the top level and puts only the area part under the `include_remote` `$or`. `refine_by_offering` returns first-seen order. It keeps the better area precedence first and then the better score. `scan_ranked_matches` evaluates each row, then runs `status_cache::listed`, then makes the 200 cut. It sets `truncated` by the plan's rule. In `finalize_matched`, `sources` indices stay aligned. Scenario 336 proves score order over id order: the `int_zz_high_*` ids sort after the `int_aa_low_*` ids, but they come first. `index_text` adds the want description and its translations.
- **Client half (`D-F3-9`, `D-F3-10`, `D-F3-12`).** `verify_candidate` runs `check_result` once per checked copy. It refuses `fails-query` and keeps the `ResultCheck` for the winner. `distance_m` is computed only for circle and bbox queries. `exchange.find-for-want` has an exact `MethodAuth::Owner` route row, an `api.rs` row, and its refusals in the B9 order. `transaction.counterparties` is reached through the owner-only `transaction.` prefix route.
- **Wire slot (`D-F3-11`), apart from R9.** `invoke` takes the slot after `admit`, only for wire methods and only for `Caller::Verified`. It skips the exchange's own DID. The refusal has the same shape as `obligation`'s old `refused("rate-limited")` (`-32602`, no `data`). Obligation's keys, collections and limit of 60 did not change.
- **Hub and `roymctl`.** `exchanges.ts` has 789 lines. **Find offerings** shows the notice before any click. The cut message and the busy message are wired in the Hub and in `roymctl`. `--for-want` refuses the other query flags both in clap and in `find`.
- **Docs.** The decisions D-EM-20 to D-EM-24 and the EM, IM and IN deviations match the plan's section 2.3 and Q1 to Q8 (same numbers and the same meaning), and each sits in the doc that owns its design. The living docs describe the result without over-claims, with one gap (R11).

### Findings

#### R9 — major — The bounded counter prune never reaches old rows that sort after `max` current rows

*Where:* [wire_slot.rs:224-263](../../../../crates/roym_core/src/wire_slot.rs#L224) at `b99b5d6f`. Callers: [exchange drive.rs:47](../../../../crates/roym_exchange/src/app/drive.rs#L47) (`max = 200`) and [obligation drive.rs:90](../../../../crates/roym_obligation/src/app/drive.rs#L90) (`MAX_DELETED = 500`). This comes from the R1 fix (`8d78fd13`).

*Problem.* Every run of `delete_old_counters` starts reading at the first row in id order. It stops after `max` rows have been *examined*. Current-bucket rows are examined but cannot be deleted, so they stay at the front of the collection. When at least `max` current-bucket rows sort before an old row, every run examines only those current rows and stops. The old row is never reached. Row ids are `count:<key>:<bucket>`, so the order mixes keys and buckets (`count:slot:0:…`, `count:slot:1:…`, `count:slot:10:…`, …). This happens on any exchange that sees more than about 200 distinct verified callers in an hour. On `main`, obligation's prune read every id and stopped only after `max` *deletes*. So it always reached old rows. B12 ("obligation: … rows are the same", "who sees it: none") is no longer true: `f8eeb8c2` had to change obligation's test from 500 deleted to 499.

*Failure case.* An exchange gets verified calls from 1,000 caller DIDs every hour, which use about 900 slots. In each hour, the current-hour rows of the first 200 slots in id order fill the 200-row window. The old rows of the other ~700 slots are never examined, so `wire_slots` grows by about 700 rows an hour without limit. I proved this with a temporary probe test in `wire_slot/tests.rs`: 3 current rows (`count:slot:a0..a2:<now>`) and 1 old row (`count:slot:b0:<now-5h>`). Ten runs of `delete_old_counters(…, max = 3)` left the old row in place (`old row was never pruned`). The probe was then removed.

*Fix.* Keep the examined-row cap, but continue where the last run stopped:
1. Store the last examined id in a resume row in `store.settings` (for example id `prune_after`).
2. Start the next run's read after that id. `paging::Pages` needs a way to start from a cursor, for example `with_start_cursor`.
3. When the read reaches the end of the collection, delete the resume row, so the next run starts again from the first row.

Every row is then examined once in at most `ceil(rows / max)` runs. Add a test with the probe's shape: more than `max` current rows sort before an old row, and the old row is deleted within two or three runs. Do this for both services. Check that obligation's `the_drive_deletes_old_counter_rows_and_stops_at_five_hundred` still holds. Update B11, the EM deviation "F3: wire slot" and D-EM-22's prune sentence to say "at most N rows examined per drive, continuing from the last run".

*Status:* Fixed (3e650310); proof: ignoring the saved prune cursor made `prune_resumes_after_the_last_examined_row`, `the_drive_continues_pruning_from_the_last_examined_row` and `the_drive_reaches_old_rows_past_more_than_five_hundred_current_rows` fail, then reverted.

#### R10 — minor — CI is red on the head commit (Playwright story 81)

*Where:* CI run [50725461009](https://github.com/syneroym/syneroym/actions/runs/50725461009), job `Playwright E2E`. The test is `crates/substrate/tests/e2e/demo/81-roym-eep-demand.spec.ts:185`.

*Problem.* `Playwright E2E` fails on `b99b5d6f`. Story 81 waits 60 s (`DELIVERY_WAIT_MS`) for `.wallet-demand-received .wallet-demand`, and the wait times out. The same code passed this job on `67920f83`, so this is most likely a flaky test. However, story 81 runs `obligation.demand`, which now takes its slot through the shared `wire_slot` code. So the failure cannot be ignored without a second run.

*Failure case.* The PR cannot merge on a red `CI Pipeline`. The slice row cannot claim a green CI.

*Fix.* Re-run the failed job. If it passes, record the run in `status.md` as a flake. If it fails again, read the node logs in the run's `e2e-logs` artifact for the demand delivery. Check whether the `obligation.demand` wire call was refused (`rate-limited`) or failed while the salt was created.

*Status:* Fixed (8aa1f750); rerun of run 50725461009 passed its Playwright E2E job and is recorded as a flake in `status.md`.

#### R11 — minor — A backlog row that is still true was deleted instead of narrowed

*Where:* [deferred-backlog.md](../../deferred-backlog.md). The row "**An exchange browse reads at most 200 distinct offerings or 800 index rows, whichever comes first, then sorts**" (line 706 on `main`) was deleted. It is not in "Recently resolved".

*Problem.* F3 fixes this only for `sort: relevance` with text. For `newest`, `price-asc` and `price-desc`, `exchange.search` still reads the first 200 offerings in id order and then sorts them ([browse_ops.rs](../../../../crates/roym_exchange/src/app/browse_ops.rs), `scan_matches`). So the newest or cheapest offering past that read can be left out. The new row "Relevance with no text orders only the first two hundred rows in id order" covers only relevance without text. `AGENTS.md` says that a deferral stays recorded until it is resolved.

*Failure case.* A reader of the backlog thinks that `sort: newest` and the price sorts at an exchange are exact. A later slice then does not plan the fix.

*Fix.* Put the row back, narrowed: "With `sort: newest`, `price-asc` or `price-desc`, an exchange browse reads at most 200 distinct offerings or 800 index rows in id order, then sorts them. The ranked read fixes this only for relevance with text." Target `TBD`. Link `browse_ops.rs` `scan_matches`.

*Status:* Fixed (5ff136ce)

#### R12 — minor — Inline multi-segment paths remain in added code

*Where:* [find.rs:85,106,177](../../../../apps/roymctl/src/commands/roym/find.rs#L85) and [exchange.rs:346,353,362](../../../../apps/roymctl/src/commands/roym/exchange.rs#L346) (`super::find_filters::FindFilters`, `super::find_filters::apply_filters`, `super::find::FindArgs`, `super::find::find`). New test files: `roym_core/src/browse/tests/columns.rs` (9 lines), `browse/tests/eval.rs` (8), `browse/tests/in_return.rs` (5), `browse/tests/check.rs` (2), `roym_exchange/src/app/search_ops/tests.rs` (6), `roym_web/tests/dual_build_parity/fixtures_filters.rs` (6), `client_find_for_want/tests.rs` (3). Examples: `crate::intent::WantTerms { … }`, `crate::intent::ServiceLocation::Remote`, `crate::browse::item_area_match(…)`.

*Problem.* `AGENTS.md`'s import rule says: import types with `use`, and call functions through their parent module. Lines with two or more `::` must be removed. The R7 fix covered only `verify.rs`, `app.rs` and `drive.rs`.

*Failure case.* Style drift against a mandatory rule. The same finding was raised in the F1a, F1b and F2 reviews.

*Fix.* In `find.rs` and `exchange.rs`, `use super::find_filters::{self, FindFilters};` and `use super::find::{self, FindArgs};`. Then write `FindFilters`, `find_filters::apply_filters`, `FindArgs` and `find::find`. In the test files, import the types (`WantTerms`, `LocationTerms`, `ServiceLocation`, `AddressDisclosure`, `Price`, `PaymentModel`, `IntentKind`, `IntentStatus`, `GiveEntry`, `LocalText`, `LangTag`, `Area`, `TimeWindow`, `BrowseItem`, `IntentPayload`). Call functions through their parent module (`browse::item_area_match`). Then grep the added lines again for `::` chains.

*Status:* Fixed (fa022a42)

#### R13 — minor — No real-SQLite check of `in_return` for `kind: want`

*Where:* [exchange_filters.rs:29-93](../../../../crates/roym_web/tests/dual_build_parity/exchange_filters.rs#L29) (scenario 333) and [fixtures_filters.rs](../../../../crates/roym_web/tests/dual_build_parity/fixtures_filters.rs). The only want-direction test is the pure clause-shape test `want_in_return_expands_a_group_to_its_children` ([tests/reads.rs:162](../../../../crates/roym_core/src/browse/tests/reads.rs#L162)).

*Problem.* T13 and IM-5's Test cell say that the real SQLite store returns the same set as the evaluator "for each new field". The shared fixture holds only offerings, so every scenario 333 query is `kind: offer`. The want direction of `return_clause` is a different code path: a group expands to its children, and the tokens come from `gives`. That path is never run against `$regex` on real SQLite, so a mismatch there would not be seen. `TestHost` ignores `$regex` (plan point 2.2-15), so the pure tests cannot catch it.

*Failure case.* A change to the want-direction expansion (for example, expanding to the group instead of the children) drops matching wants from `exchange.search { kind: want, in_return: [goods grain] }`. Every test still passes.

*Fix.* Add three wants to the fixture. Their `gives` are `goods-or-service: [wheat]`, `goods-or-service: [grain]` and `[eep]`. Then add `kind: want` queries to scenario 333, with `in_return` set to `goods grain`, `goods wheat`, `eep` and `currency`. Compare the result ids with `evaluate_fixture`, as the offer queries do.

*Status:* Fixed (d7617ce2); proof: changing the want in-return token to `g:wrong-...` made parity scenario 333 fail (`results differ from the evaluator`), then it passed on revert.

## Code review round 4 — Claude Opus 5.5 (Claude Code), 2026-12-21

Branch reviewed: `feat/m08f-f3-filters-relevance` at `3d25087b`. This round checks the round 3 fixes: `3e650310`, `fa022a42`, `d7617ce2`, `5ff136ce`, `8aa1f750` and `3d25087b`.

**CI proof (`gh pr checks 454`) on `3d25087b`: not finished.** `Lints, licenses & checks`, `Playwright E2E` and `Check CLA Agreement` pass. `Test 1/6` to `Test 6/6` are still pending in run 50759732925. Run 50725461009 (on `b99b5d6f`) passed on its second attempt. No full local suite or `mise run verify` was run.

**Local proofs run in this round.** `cargo nextest run -p syneroym-roym-core -p syneroym-roym-obligation -p syneroym-roym-exchange`: 1,196 passed, 0 skipped. A temporary probe test for R14 failed as predicted and was then removed (`git checkout`).

**Summary:** R9 to R13 confirmed fixed. 1 new finding: 0 blockers, 0 major, 1 minor (R14). 1 open.

### Round 3 items

- **R9 — confirmed fixed (`3e650310`).** `delete_old_counters` reads the saved `prune_after` row and starts after that id (`Pages::with_start_cursor`). It saves the last examined id when it stops at the cap, or when the host still has a next page. It deletes the row when the read reaches the end. The SQLite cursor is the last row id of the page (`run_query_page`), so starting after a saved row id is valid, also when that row was deleted. Ids with no number after the last `:` (`salt`, `prune_after`) are skipped, so the resume row is never deleted as a counter in `exchange`, where the settings and counters collection is the same `wire_slots`. The new tests cover the core function and both drives. B11, the EM deviation and D-EM-22 now say "rows examined, continuing from the last examined row". One side effect in `obligation` is new: see R14.
- **R10 — confirmed fixed (`8aa1f750`).** Run 50725461009 attempt 2 on `b99b5d6f` passed. `Playwright E2E` also passed on `3d25087b`.
- **R11 — confirmed fixed (`5ff136ce`).** The backlog row is back, narrowed to `newest`, `price-asc` and `price-desc`, and links `scan_matches`.
- **R12 — confirmed fixed (`fa022a42`).** A grep of the added lines in the listed files finds no chain of two or more `::` outside `use` lines, apart from `paging::Pages::new` (a type's constructor through its module, which the rule allows).
- **R13 — confirmed fixed (`d7617ce2`).** The fixture adds three wants whose `gives` are `wheat`, `grain` and `eep`. Scenario 333 compares four `kind: want` queries (`grain`, `wheat`, `eep`, `currency`) with the evaluator on real SQLite.

### Findings

#### R14 — minor — The `obligation` prune resume row is exported in the backup bundle

*Where:* [wire_slot.rs](../../../../crates/roym_core/src/wire_slot.rs) (`PRUNE_AFTER_ID`, stored in `store.settings`) and [obligation backup.rs:66-73](../../../../crates/roym_obligation/src/app/backup.rs#L66). The plan's row B12 says that obligation's rows are the same.

*Problem.* The R9 fix keeps the resume row in `store.settings`. For `obligation` that is the general `settings` collection, which `obligation.export` copies into the signed backup bundle. The export skips only `SALT_ID` and `RESTORE_LATEST_ID`. So after a drive stops at the 500-row cap, the bundle holds a node-local prune cursor, and `obligation.import` writes it on the restored node. The test `export_then_import_restores_the_rows_and_records_the_restore` says "The salt never leaves the node", so node-local slot state is meant to stay out of the bundle. B12 ("rows are the same", "who sees it: none") is also no longer exact: there is a new row in `settings`, and the 500 cap now counts examined rows, not deleted rows (the test expects 499).

*Failure case.* A node has more than 500 counter rows of the current hour. The drive saves `prune_after`. The person exports. The bundle's `settings` section holds `{"id": "prune_after", "payload": {"after_id": "count:slot:a0499:499400"}}`. I proved this with a temporary probe test in `backup/tests.rs`: 501 current counter rows, one `drive_at`, then `export`. The section was not empty. The probe was then removed.

*Fix.* Keep the resume row with the counters, not with the settings: store it in `store.counters`. The counters collection is node-local in both services and is never exported, and the prune already skips an id with no number after the last `:`. (The other choice is to add the id to the export's skip list. That needs a service-specific rule for a row that `roym_core` owns, so I prefer the move.) Add a test: after a drive that stops at the cap, `obligation.export` has an empty `settings` section. Update B12 to say that the 500 cap counts examined rows and continues from the last examined row.

*Status:* Fixed (33b0664d); proof: storing the resume row in `settings` again made `export_after_a_pruned_drive_keeps_the_resume_row_out_of_the_bundle` fail, then reverted.

## Code review round 5 — Claude Opus 5.5 (Claude Code), 2026-12-21

Branch reviewed: `feat/m08f-f3-filters-relevance` at `b70247fe`. This round checks the R14 fix: `33b0664d` and `b70247fe`.

**CI proof (`gh pr checks 454`) on `b70247fe`: not finished.** `Check CLA Agreement` passes. `Lints, licenses & checks`, `Playwright E2E` and `Test 1/6` to `Test 6/6` are pending in run 50766712012. The run on `3d25087b` (50759732925) was cancelled by the newer push after `Lints`, `Playwright E2E`, `Test 1/6` and `Test 4/6` passed. No full local suite or `mise run verify` was run.

**Local proofs run in this round.** `cargo nextest run -p syneroym-roym-core -p syneroym-roym-obligation -p syneroym-roym-exchange`: 1,197 passed, 0 skipped.

**Summary:** R14 confirmed fixed. No new findings. 0 blockers, 0 major, 0 minor. 0 open.

### Round 4 items

- **R14 — confirmed fixed (`33b0664d`).** `delete_old_counters` reads, writes and deletes `prune_after` in `store.counters`. It creates that collection first (`ensure(host, store.counters)`), so the read does not fail on a node that has no counters yet. `obligation.export` never reads `counters`, and the new test `export_after_a_pruned_drive_keeps_the_resume_row_out_of_the_bundle` checks that the `settings` section stays empty after a capped drive. The prune skips the `prune_after` id because it has no number after a `:`, so the row is never deleted as a counter. It sorts after every `count:` id, so it does not hide old rows. For `exchange`, nothing changes, because its settings and counters are the same `wire_slots` collection. B12 now says that the 500 cap counts examined rows and continues from the last examined row.
