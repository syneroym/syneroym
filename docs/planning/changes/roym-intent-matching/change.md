---
status: done
living-docs-touched:
  - docs/system-requirements-spec.md
  - docs/system-architecture.md
  - docs/roym-integrated-experience-spec.md
  - docs/developer-guide.md
  - docs/TERMINOLOGY.md
  - docs/demo/demo.md
  - docs/planning/deferred-backlog.md
  - docs/planning/traceability-matrix.md
  - AGENTS.md
demo:
  - crates/substrate/tests/e2e/demo/93-roym-find-filters.spec.ts
  - crates/substrate/tests/e2e/demo/94-roym-match-notify.spec.ts
  - crates/substrate/tests/e2e/demo/95-roym-friend-exchange.spec.ts
---
# Roym intent matching

*Reader: developers who plan and build Milestone 8, and the project owner.*

This change says how Roym finds offerings that fit a want, and wants that fit an offering. It covers both what matches and when the parties learn about a match. A text search alone cannot do this. A match must also fit the category, the area, the time and the price. It must also fit what each side can give in return: cash, goods, services or EEPs.

Terms used here:

- **Participant, offering, want, intent, exchange, EEP, resource, friend exchange:** see the [Value Exchange](../roym-value-exchange/change.md) change. An **intent** is an offering or a want.
- **Browse query:** the shared query shape defined in the [shop](../roym-shop/change.md) change.
- **Taxonomy, attribute:** category codes and typed attributes with labels per language (see the [multilingual](../roym-multilingual/change.md) and shop changes).
- **In-return terms:** what an intent can take or give in return. An offering lists what it **accepts**. A want lists what its author can **give**. Each entry is a resource kind: currency (with payment method codes), EEPs, or goods and services (by category code).
- **Hard filter:** a rule that a pair must pass to be a match at all.
- **Relevance score:** an exchange's own number for how well a pair fits. It is never a trust score.
- **Standing want:** a want that stays open at an exchange until its close time, so that new offerings are matched against it.
- **Match notification:** a message from an exchange to a participant's node that names a new match.
- **`inbox`:** a small Roym service on every participant node that receives match notifications from exchanges. It is the only part of matching that other nodes can call on a participant's node.

## Problem

The Value Exchange change adds wants and bids, and says an exchange "answers searches". It does not say:

- which offerings fit a want, beyond text and category;
- how the in-return terms of both sides are compared, for example a farmer who wants a carpenter and can pay in grain or EEPs;
- when a match is found. A want is raised once, but a good offering may appear a day later;
- who is told, and how, when the other party is offline.

Today's directory search keeps an ASCII-folded `text` field and filters with SQL `LIKE` (`crates/data_db/src/filter.rs:286`). It filters only by category, area, text, `open_to` and booking mode.

## Scope and non-goals

- In scope:
  - The intent fields that matching reads, including the in-return terms.
  - The hard filters, the relevance score, and the final ranking on the participant's node.
  - Matching in both directions at the exchange, driven by events: a new want against current offerings, and a new or changed offering against standing wants.
  - Standing wants at friend exchanges (one hop).
  - Match notifications, delivered through the mailbox when the receiver is offline, accepted only from the receiver's own exchanges.
  - A hook for semantic (embedding) scores and a hook for query translation. Both do nothing in M8.
- Not in scope:
  - Barter cycles of three or more parties. EEPs cover that need (see the Value Exchange change, netting).
  - Ranking by reputation at the exchange. The exchange finds. It never decides trust.
  - Timed re-runs of a search. Matching runs on events only.
  - Auctions, or automatic acceptance of a bid.
  - Embedding search itself. It waits for local inference (M9A).

## Acceptance criteria

| ID | Criterion | Test |
| --- | --- | --- |
| **Intent fields** | | |
| IM-1 | An offering carries in-return terms (`accepts`): currency with payment method codes and a payee, EEPs (yes or no), and goods or services by category code. A want carries `gives` with the same shape but no payee, and an optional budget in one currency. | Through IN-4 (D1b). |
| IM-2 | A want carries 1 to 8 categories, optional required attribute values, an approximate area, a time window and a close time. | Through IN-5 (D1b). |
| **Hard filters** | | |
| IM-3 | A want W and an offering O match only when all of these hold: one of O's categories is one of W's 1 to 8 categories or under it; O, or one of its variants, has every attribute value W requires; O's service area overlaps W's area, or O is remote; O is active and not withdrawn (question 13 of the exchange and membership change dropped the offering side of the time rule); O's price is within W's budget when both are stated in the same currency, or O is quote-only; and W's `gives` and O's `accepts` share at least one resource kind. | Unit: `crates/roym_core/src/matching/tests.rs`, `browse/tests/eval.rs`, `browse/tests/in_return.rs`, `browse/tests/columns.rs`, `browse/tests/reads.rs`; Parity: `crates/roym_web/tests/dual_build_parity/exchange_filters.rs` (scenarios 333, 336); Substrate: `crates/substrate/tests/roym_find_filters_e2e.rs`. |
| IM-21 | The time filter checks only what the exchange holds: the offering's status against the want's window. The intent record has no validity or expiry field; only `deal_terms` has a validity, and it belongs to a quote built from the offering. M08F adds no field: the offering side of the validity rule is dropped (Decided by the owner on 2026-12-16 ([exchange and membership](../roym-exchange-membership/change.md), question 13)). Whether a slot is free in that window is checked by the offerer's node when it writes a bid or a quote (the scheduling extension). The exchange never claims a slot is free. | Unit: `crates/roym_core/src/browse/tests/eval.rs` (`im_21_status_and_close_time_only`). |
| IM-4 | For goods and services in return, the kinds are shared when a category in W's `gives` is the same as, or under, a category in O's `accepts`. | Unit: `crates/roym_core/src/browse/tests/in_return.rs`, `matching/tests.rs`; Parity: `exchange_filters.rs` scenario 333. |
| IM-5 | A pair that fails a hard filter is never returned, whatever its text score. | Unit: `crates/roym_core/src/browse/tests/reads.rs`, `crates/roym_federated_query/src/tests/verify.rs`; Parity: `exchange_filters.rs` scenarios 333 and 336 (real SQLite SQL-vs-evaluator over the shared fixture); Substrate: `roym_find_filters_e2e.rs`. |
| **Ranking** | | |
| IM-6 | The exchange orders matches by its relevance score: text relevance over title, summary and description in any script, plus distance and freshness. Reputation is not part of the score. | Unit: `crates/data_db/src/sqlite/query_ranked/tests.rs`, `crates/roym_core/src/browse/tests/relevance.rs`, `crates/roym_exchange/src/app/search_ops/tests.rs`; Parity: `exchange_filters.rs` scenarios 334 and 336; Substrate: `roym_find_filters_e2e.rs`. |
| IM-7 | Results from several exchanges are merged by the rule in the Value Exchange change. Scores from different exchanges are never compared. | Unit: `crates/roym_federated_query/src/tests/merge.rs` (`two_relevance_pages_merge_round_robin_and_keep_each_order`). |
| IM-8 | The participant's node ranks the merged list again with its own data: contacts, past deals with each party, the languages each party speaks, and distance. This ranking never leaves the node. | Unit: `crates/roym_web/ui/src/exchanges/personal_rank.test.ts`, `sort_menu.test.ts`, `query_builder.test.ts`, `crates/roym_transaction/src/app/counterparties/tests.rs`; Contract: `method_contract` transaction counterparties; Demo: `93-roym-find-filters.spec.ts`. |
| **When a match is found** | | |
| IM-9 | When a want is published, the exchange matches it once against current offerings and returns the first page to the wanter. | Unit: `crates/roym_exchange/src/app/matching_jobs/tests.rs` (`want_job_queues_only_opted_in_matching_offerings_as_offerer`, `after_publish_replay_does_nothing_and_new_versions_clean_stale_rows`), `client_find_for_want/tests.rs` (`published_only_limits_sources_refuses_when_none_and_skips_own_offers`, `published_only_asks_the_eight_newest_exchanges`); Parity: `crates/roym_web/tests/dual_build_parity/exchange_matching.rs` (scenario 341); Hub: `crates/roym_web/ui/src/wants/publish.test.ts`; Story: `94-roym-match-notify.spec.ts`. |
| IM-10 | Until its close time, a want is a standing want. When an offering is published or changed, the exchange matches it against standing wants and notifies each matching wanter once per offering version. | Unit: `crates/roym_exchange/src/app/matching_jobs/tests.rs` (`offering_job_queues_only_matching_notified_wants`, `offering_job_pairs_equal_matching_pair_for_a_fixture`, `offering_job_cuts_at_five_hundred_wants_and_fifty_notifications`, `open_to_members_passes_without_a_row_and_checks_a_cached_one`), `reach/tests.rs` (`default_reach_notifies_the_other_side_and_forwards_wants`), `crates/roym_exchange/src/app/open_to/tests.rs`; Parity: `crates/roym_web/tests/dual_build_parity/exchange_matching.rs` (scenario 341); Substrate: `crates/substrate/tests/roym_match_notify_e2e.rs`; Story: `94-roym-match-notify.spec.ts`. |
| IM-11 | When a want is published, the exchange also notifies the owners of matching offerings who opted in for that offering. | Unit: `crates/roym_exchange/src/app/matching_jobs/tests.rs` (`want_job_queues_only_opted_in_matching_offerings_as_offerer`), `reach/tests.rs` (`default_reach_notifies_the_other_side_and_forwards_wants`); Parity: `crates/roym_web/tests/dual_build_parity/exchange_matching.rs` (scenario 341); Substrate: `crates/substrate/tests/roym_match_notify_e2e.rs`. |
| IM-12 | An exchange forwards a want once to its friend exchanges. A friend keeps it as a standing want until its close time, and sends matches back to the forwarding exchange, which notifies the wanter. A friend never forwards it on. | Unit: `crates/roym_exchange/src/app/friends/tests.rs`, `friends/tests/matches.rs`, `drive/friend_sends/tests.rs`; Parity: `crates/roym_web/tests/dual_build_parity/exchange_forward_wants.rs` (`scenario_343_a_want_goes_to_a_friend_and_its_match_comes_back_parity`, `scenario_344_every_refusal_of_the_two_friend_methods_parity`); Substrate: `crates/substrate/tests/roym_friend_exchanges_e2e.rs` (`a_want_passed_to_a_friend_is_matched_and_a_closed_one_is_not`); Hub: `crates/roym_web/ui/src/wants/publish.test.ts`, `matches/screen.test.ts`; demo story 95. |
| IM-13 | Closing a want, or its close time passing, ends all matching for it at every exchange that holds it. | F4 half: Unit: `crates/roym_exchange/src/app/matching_jobs/tests.rs` (`withdrawal_forgets_job_and_rows_on_both_sides`, `offering_job_queues_only_matching_notified_wants`), `drive/notify_queue/tests.rs` (`hidden_matched_offer_is_dropped_at_send`, `same_node_refusal_records_a_stop_and_stays_stopped`); Substrate: `crates/substrate/tests/roym_match_notify_e2e.rs`; Hub: `crates/roym_web/ui/src/matches/screen.test.ts` (hides a closed or withdrawn own want). Friend half: Unit: `crates/roym_exchange/src/app/friends/tests.rs` (`a_withdrawn_or_paused_version_removes_jobs_and_waiting_matches`, `a_want_past_its_close_time_is_pruned`), `drive/friend_sends/tests.rs` (`an_end_goes_only_to_the_friends_that_were_sent_the_want`); Substrate: `crates/substrate/tests/roym_friend_exchanges_e2e.rs` (`a_want_passed_to_a_friend_is_matched_and_a_closed_one_is_not`). |
| **Notifications** | | |
| IM-14 | A match notification is a call to a wire-reachable `notify` method on the receiver's `inbox` service, a small Roym service that does nothing else. It carries the matched intent's signed record and an idempotency key (want id, offering id, offering version). A repeated notification has no new effect. | Unit: `crates/roym_inbox/src/app/notify/tests.rs` (`a_repeat_answers_ok_and_stores_nothing_new`, `an_inbox_match_event_is_recorded_per_stored_row`), `crates/roym_exchange/src/app/drive/notify_queue/tests.rs` (`remote_send_builds_the_expected_queued_call`, `delivered_row_blocks_a_repeat_until_its_keep_until`), `matching_jobs/tests.rs` (`after_publish_replay_does_nothing_and_new_versions_clean_stale_rows`); Parity: `crates/roym_web/tests/dual_build_parity/inbox.rs` (`scenario_338_inbox_notify_list_and_mute_parity`); Substrate: `crates/substrate/tests/roym_match_notify_e2e.rs`. |
| IM-15 | When the receiver is offline, the notification waits in the receiver's mailbox and is delivered when it wakes. Its time-to-live is the shorter of the want's remaining time and the mailbox's maximum. | Unit: `crates/roym_exchange/src/app/drive/notify_queue/tests.rs` (`remote_send_builds_the_expected_queued_call`), `crates/roym_inbox/src/app/notify/tests.rs` (`bad_inputs_get_their_order_refusals`), `app/list/tests.rs` (`pruning_drops_old_expired_and_excess_rows_oldest_first`); Substrate: `crates/substrate/tests/roym_match_notify_e2e.rs` (`offline_buyer_pulls_a_valid_notification_and_an_expired_one_is_refused`). |
| IM-16 | The receiver accepts a notification only from an exchange on its own list. Others are refused. | Unit: `crates/roym_inbox/src/app/notify/tests.rs` (`an_allowed_caller_is_stored_and_an_unlisted_caller_is_refused`, `a_wrong_owner_issuer_is_refused_before_any_slot_or_write`), `app/allowed/tests.rs` (`set_allowed_replaces_the_list_sorted_and_deduped`, `set_allowed_refuses_more_than_the_cap`), `crates/roym_exchange/src/app/drive/allow_list/tests.rs` (`build_list_puts_sources_first_then_live_published_and_caps`, `publish_to_source_pushes_the_new_target_before_the_remote_call`); Parity: `crates/roym_web/tests/dual_build_parity/inbox.rs` (`scenario_339_inbox_notify_refusals_parity`); Substrate: `crates/substrate/tests/roym_match_notify_e2e.rs`. |
| IM-17 | Each exchange is rate-limited per receiver. A receiver can turn off offerer notifications for each offering. | Unit: `crates/roym_inbox/src/app/notify/tests.rs` (`the_day_limit_holds_across_a_counter_prune_and_per_caller`, `a_muted_intent_is_refused_until_unmuted`), `app/mutes/tests.rs` (`mute_is_idempotent_and_mutes_lists_sorted_intent_ids`, `unmute_removes_a_mute_and_ignores_an_unknown_id`), `crates/roym_exchange/src/app/drive/notify_queue/tests.rs` (`twenty_sends_a_day_persist_across_a_prune_and_block_the_twenty_first`, `two_receivers_do_not_block_each_other_and_daily_limited_counts_per_row`); Hub: `crates/roym_web/ui/src/matches/screen.test.ts`, `wants/wants.test.ts`, `listings/editor.test.ts`; Story: `94-roym-match-notify.spec.ts`. |
| IM-18 | The receiver's node turns each accepted notification into a `match` event on its event feed (see [Roym open foundation](../roym-open-foundation/change.md)). | Unit: `crates/roym_inbox/src/app/notify/tests.rs` (`an_inbox_match_event_is_recorded_per_stored_row`), `app/list/tests.rs` (`list_is_newest_first_reports_unseen_and_marks_seen`); Parity: `crates/roym_web/tests/dual_build_parity/inbox.rs` (`inbox.match` event); Hub: `crates/roym_web/ui/src/matches/badge.test.ts`, `screen.test.ts`. |
| **Hooks** | | |
| IM-19 | The exchange's scoring has a slot for a semantic score. In M8 the slot is empty and changes no order. | Unit: `crates/roym_core/src/browse/tests/relevance.rs` (`semantic_none_and_zero_are_the_same`). |
| IM-20 | Search calls the translation interface for the query text (see the multilingual change). In M8 it answers `unavailable`, and search uses the original text. | Hub: `crates/roym_web/ui/src/screens/exchanges_translate.test.ts`. |

## Design

### Three steps

```text
  at the exchange                          on the participant's node
  ┌──────────────────┐   ┌──────────────┐   ┌─────────────────────────┐
  │ 1. hard filters  │──▶│ 2. relevance │──▶│ 3. personal ranking      │
  │ (browse query +  │   │ (text, area, │   │ (contacts, past deals,   │
  │  in-return fit)  │   │  freshness)  │   │  languages, distance)    │
  └──────────────────┘   └──────────────┘   └─────────────────────────┘
```

1. **Hard filters** reuse the shop change's browse query, plus the in-return check. They run in SQL at the exchange.
2. **Relevance** uses SQLite FTS5 (the multilingual change replaces today's `LIKE` search), plus distance and freshness. Each exchange tunes its own score. Query words shorter than 3 characters follow the multilingual change's short-word rule (ML-29), because the trigram index cannot match them.
3. **Personal ranking** runs on the participant's node, after the federated merge (see the Value Exchange change, principle "the exchange finds, it never decides trust", and VX-48).

### In-return check

Both sides are written as resource kinds:

```text
offering.accepts: [ currency{methods:[upi, cash]}, eep, goods{categories:[grain]} ]
want.gives:       [ eep, goods{categories:[wheat]} ]
```

`wheat` is under `grain` in the taxonomy, so this pair shares `goods` and also `eep`. The check says only that a deal is possible. The amounts and the exact issuer of an EEP are agreed in the quote.

### Event-driven matching

The exchange already stores the published offerings and wants. It runs matching when one of them changes. It does not run it on a timer.

| Event at the exchange | Matching | Who is notified |
| --- | --- | --- |
| Want published | the want against current offerings | the wanter (the answer to publish); offerers who opted in |
| Offering published or changed | the offering against standing wants | each matching wanter |
| Want forwarded from a friend | as "want published", at the friend | the forwarding exchange, which notifies the wanter |
| Want closed or past its close time | none; the want is removed | nobody |

The cost is bounded: an offering change is matched against the standing wants in its category subtree and area, with an index on both.

### Notification delivery

- The receiving method is `notify` on a new, small Roym service, **`inbox`**. It is wire-reachable, mailbox-eligible (listed in the service's `mailbox_methods`) and returns no data. `inbox` is deployed `public`, because only a public service has a mailbox (mailbox change, `D-C3-4`).
- **Why not `catalog`.** `catalog` is deployed `public`, and since D2 it answers one read-only method off the node through a named admit table; it holds no mailbox, and no method of it is mailbox-eligible (a delayed read is useless). A notification writes, so a mailbox on `catalog` would put a wire write path on the network next to the participant's own offering data. `inbox` holds only received notifications. Its one wire method checks the caller and stores the notification. It reads nothing else.
- **Security notes.** `inbox` adds one network-facing service to every participant node. Its exposure is bounded by: the caller allow-list (the participant's own exchanges, IM-16), a rate limit per exchange (IM-17), the mailbox's own quotas, and a size cap per notification. It holds no keys and calls no other service except to raise the `match` event.
- The caller's DID comes from the transport, as for every wire call. The receiver checks it against its own list of exchanges.
- The notification carries the matched intent's signed record, so the receiver can verify it and show it even if the exchange is offline later.

### Hooks for later

- **Semantic score.** A field in the exchange's score, filled by an embedding model when local inference exists (M9A). Empty in M8.
- **Query translation.** Search passes the query text to the translation interface. With no engine, it answers `unavailable`, and search uses the original text.

## Rejected options

- **Text or vector search alone.** It ignores category, area, time, price and the in-return fit, so it returns pairs that cannot trade.
- **Timed re-runs of each want** by the wanter's node. It costs a search per want per period, often finds nothing new, and misses offerings between runs.
- **Matching on the wanter's node only.** The node does not see new offerings at an exchange until it asks.
- **Ranking by reputation at the exchange.** It would make the exchange a trust authority. Each reader judges trust on their own node.
- **Searching for barter cycles.** Rare in practice, costly, and needs one solver that sees everyone's intents. EEPs remove the need.

## Open questions

- **Opt-in default for offerer notifications.** Recommendation: off by default, turned on per offering. Decided by the owner on 2026-12-16 ([exchange and membership](../roym-exchange-membership/change.md), question 10): off. An offering opts in by carrying a signed `inbox_address`.
- **Rate limits.** A first value: 20 match notifications per exchange per receiver per day. Decided by the owner on 2026-12-16 ([exchange and membership](../roym-exchange-membership/change.md), question 11): 20 a day, counted at the receiver's `inbox` and at the sending exchange.
- **Eligibility.** An offering open only to members of a group (`open_to = members`) cannot be checked at the exchange unless the wanter's credential is known there. Recommendation: the exchange checks it when the wanter is its own member, and otherwise the wanter's node checks it before a bid or enquiry. Decided by the owner on 2026-12-16 ([exchange and membership](../roym-exchange-membership/change.md), question 12): as recommended, for now. Reaching non-members later goes through the exchange's want-reach policy.

## Tasks

- [x] Write the slice plans (in M08F, together with wants and bids from the Value Exchange change).
- [x] In-return terms on offerings and wants (built in M08D with the intent record; IM-1 and IM-2 through IN-4 and IN-5).
- [x] Hard filters and FTS5 relevance at the exchange.
- [x] Standing wants, both match directions, forwarding to friends. F4 built standing wants (as the want rows of the search index) and both match directions at the publishing exchange; F5 built forwarding to friend exchanges.
- [x] The `inbox` service with its `notify` method, mailbox path, exchange allow-list, rate limits, size cap, `match` events.
- [x] The time filter (IM-3, IM-21).
- [x] Personal ranking on the participant's node.
- [x] Hooks for semantic score and query translation.

## Deviations

Written when M08D closed out (2026-12-06). M08D built the intent fields through the [intents](../roym-intents/change.md) change; the rows below are its differences from this document.

- **IM-1: an offering's `currency` entry also carries the payee.** The payee was on the old `PaymentTerms` and moved there. A want's `currency` entry has no payee.
- **IM-2 and IM-3: a want carries 1 to 8 categories**, the common field of every intent, not one category. M08F decides whether one matching category is enough for IM-3. Decided by the owner on 2026-12-16 ([exchange and membership](../roym-exchange-membership/change.md), question 14): one category is enough.
- **IM-2 is met for the record only.** The want record and its refusals are built (IN-5). A want stays on its owner's node (IN-6). Publishing wants and matching are M08F.
- **IM-3 and IM-21: the intent record has no validity or expiry field.** Only `deal_terms` has a validity, and it is the validity of a quote built from the offering. M08F adds a field or drops the time rule on the offering side. Decided by the owner on 2026-12-16 ([exchange and membership](../roym-exchange-membership/change.md), question 13): the rule is dropped on the offering side.
- **IM-3: the shared browse query has no `include_unpriced` or `include_remote` option.** The browse evaluator drops an offering with no price from a price filter, and a remote offering from an area filter. IM-3 needs a quote-only offering to pass a budget test and a remote offering to pass an area test, so M08F adds these two optional query fields (shop change, IM-3 note; backlog row).
- **"Why not `catalog`": `catalog` is already deployed `public`.** The gate is the admit check (`roym_core::admit::admit`), and no `catalog` method is mailbox-eligible. M08D opens three read-only methods (`shop.image`, `shop.resolve`, `shop.browse`) and no mailbox path. The reason for a separate `inbox` service stays: `notify` writes, and these methods only read.
- **The browse query is the base of the hard filters.** `roym_core::browse` (category with sub-categories, attribute filters, price range, area, text, kind, sort, cursor) runs at one shop and at one directory. M08F reuses it at the exchange.

Added when the [exchange and membership](../roym-exchange-membership/change.md) change was decided (2026-12-16):

- **IM-18: the event kind is `inbox.match`**, because every event kind has its service's prefix.
- **IM-16: the exchange list is built by the node.** It holds every exchange that the person searches or published to. The person manages nothing.
- **IM-11 and IM-12: one want-reach policy** at the exchange decides which friends get a want and which offerers are notified. M08F ships only the default policy, which does what IM-11 and IM-12 say. The friend half of it sends each want once to each friend.

Added for F3 from the owner's answers to the F3 plan's questions on 2026-12-20 ([slice-f3-implementation-plan.md](../../milestones/M08F-discovery-and-matching/slice-f3-implementation-plan.md), section 2.1, Q3, Q4 and Q6) and the plan review:

- **IM-3: an offering priced in another currency does not match a budget (Q4 (a)).** The budget is compared only with a price in the same currency, as the intents change says (IN doc:283). An exchange counts the other-currency offerings in `skipped_currency`, as the browse answer does.
- **IM-3 and IM-4: an offering with a price and no `accepts` takes currency (Q3 (c)).** That offering counts as taking `currency` for an in-return filter. An offering with neither a price nor `accepts` fails the filter. Currencies are compared by kind only; payment methods are not compared. This is a difference from the optional `accepts` of IN-4: the record rule does not change.
- **IM-8: personal ranking runs in the Hub, on by default, and only orders the merged page (Q6 (a)).** The person's node supplies contacts, past counterparties, the Hub language and the hit's distance. It does not search deeper: only the page that `exchange.find` returned is reordered, so a hit an exchange left off the page cannot move up. A party's spoken languages are not a record field, so the languages are read from the hit's own `lang` and translations. A deeper personal search is a backlog row.

- **IM-3: `query_for_want` uses the browse query's `categories` any-of field (EM deviation for Q2).** A want's 1 to 8 categories become `categories`, not one `category`; `pair` is the same `evaluate` call over `query_for_want`, so the matching rule and the browse filters cannot disagree. The want itself must be a want, active and before its close time (`pair` returns false otherwise).
- **IM-21: only the intent's status and the want's close time are checked.** The exchange never compares a service area or slot against a want window; the offering side of the time rule stays dropped. `browse::evaluate` refuses a non-active intent and a want at or past `closes_at_secs`; no other time field is read.

Added for F4 from the owner's answers to the F4 plan's questions on 2026-12-21 ([slice-f4-implementation-plan.md](../../milestones/M08F-discovery-and-matching/slice-f4-implementation-plan.md), section 2.1, Q1, Q2 and Q4) and the plan review (P2, P3, P5, P8, P10):

- **IM-9: the first page is a client search right after the publish (Q1 (a)).** `exchange.publish` keeps its answer. The Hub calls `exchange.find-for-want { intent_id, published_only: true }` after a successful publish, limited to the want's live `published_to` exchanges; none gives `not-published`. **First matches** skips the person's own issuer. A same-version publish replay queues no job (P5), and a delivered row stays `done` for the inbox's memory time (`keep_until_secs`: 30 days after queueing or the want's close time, whichever is earlier), or until the intent is withdrawn or its `inbox_address` changes.
- **IM-10: pairs with the same issuer are skipped (P10).** Both match jobs and First matches skip an offering whose issuer is the want's issuer, so a person is not notified of their own offering. Each new offering version still notifies a matching wanter up to the daily limit; dedupe per `(want_id, offering_id)` for a week is a backlog row.
- **IM-13: F4 builds the half at the publishing exchange; F5 the friend half.** A withdrawn version and a closed want stop matching at the exchange that holds the want. F5 sends the withdrawn version to friends.
- **IM-15: the time to live is enforced by `valid_until_secs` checked in the inbox (P3).** The mailbox deposit lives up to 7 days whatever `retry_until_secs` says, because `max_wait_secs` comes from the row's age limit. The notification therefore carries `valid_until_secs` (the earlier of the want's close time and 7 days); the inbox refuses `expired` after it and hides it from the list, and `retry_until_secs` still stops needless sends.
- **IM-17: turning off offerer notifications is a mute or a new version without `inbox_address`.** A muted intent is refused with `muted`; the exchange stops for that receiver and intent version for 24 hours on any final refusal (Q2 (a), P8). Both daily limits are 20 and use `day:` keys; a repeat is checked before the day slot.
- **IM-14: a new version of a want does not send an old match again (P20, P24).** `done` and stopped `sent` rows keep their key across a new version of the want; they stay until `keep_until_secs` (the want's close time or 30 days after queueing, whichever is earlier, same as the inbox's memory) or are cleared on withdrawal or an `inbox_address` change. `retry_until_secs` bounds sending only. Only a truly new offering is queued, counted apart from an oversized drop (`notifications_oversize`, P23). Pending rows alone count toward the 5 000-row cap; finished memory rows have a 50 000-row cap (P25).

**Written while building M08F F4 (2026-12-21 to 2026-12-22).**

- **`open_to: members` is checked in matching.** `open_to_admits` admits an offering open to members only when the cached membership of the wanter is valid for the listed authority; the search filter still has no `open_to` field.
- **The default reach policy is one function.** `reach::default_reach` answers the targets for both job kinds: wanters always, only opted-in offerers, and, since F5, each friend for a want. A later policy replaces this one function.
- **`after_publish` failure leaves the publish answer unchanged.** A failure while writing the job or queue row is not reported to the publisher, because the publish answer had no warnings field; it is recorded in the exchange's durable warning log (`node_state`) and the next drive reports it. A same-version replay does not repair it; only a new version is matched.
- **The inbox ignores unknown input fields on `inbox.notify`**, as wire methods do; its local methods refuse them.

Added for F5 from the owner's answers to the F5 plan's questions on 2026-12-24 ([slice-f5-implementation-plan.md](../../milestones/M08F-discovery-and-matching/slice-f5-implementation-plan.md), section 2.1, Q2 and Q3):

- **IM-12: only a want with an `inbox_address` goes to friend exchanges (Q2 (a)).** A match can only lead to a notification, and only a want with an `inbox_address` can be notified (EM-42). A want has one by default, because its **notify me** box is ticked. The Hub's publish screen names the friends of each exchange, so the person knows before they publish.
- **IM-12: a new friend gets only want versions published after it was added (Q3 (a)).** Saving the friend list sends no existing want. The Hub says so next to the friends list, and F5 adds a backlog row for it.

**Written while building M08F F5 (2026-12-24).**

- **IM-13: a hide, an unpublish or a suspension of a want cannot be told to friends.** These give the exchange nothing signed to send. The friend keeps the want until it closes, and this exchange refuses the matches it sends back.
- **IM-12: two exchanges on one node cannot forward wants to each other**, because a call inside one node carries no sender identity.

## Close-out

Before merge, update the living docs (requirements `[P2P-DSC]`, integrated spec search section, architecture, terminology) so they describe the result. Then set `status: done` and fill in `living-docs-touched`. Record anything you postponed in [deferred-backlog.md](../../deferred-backlog.md).
