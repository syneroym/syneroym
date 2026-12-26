# M08F: Discovery and matching

*Reader: developers and the project owner, when they plan this sub-milestone.*

**Status: done (2026-12-26).** Every slice is merged. The result of each slice and the [close-out](#close-out-2026-12-26) are at the end of this file. Milestone overview and order: [M08-overview.md](../M08-overview.md).

## Goal

The directory splits into a membership authority and an exchange. Participants publish wants and receive bids. Exchanges match wants and offerings in both directions as they change, keep standing wants until their close time, notify the parties through the mailbox, and forward searches and wants to friend exchanges (searches: one hop at most in M08F; the hop count and time budget allow a later raise).

**Demo:** Two new stories. Story 90 (`90-roym-exchange.spec.ts`): a viewer sees a participant publish to an exchange and another participant find the listing by search. Story 91 (`91-roym-want-bid.spec.ts`): a want, two bids, a revised bid and an acceptance.

## Change docs

- [roym-value-exchange](../../changes/roym-value-exchange/change.md): Want-Bid, membership and exchange, federation (`VX-3` to `VX-6`, `VX-30` to `VX-36`, `VX-52`, `VX-56`).
- [roym-intent-matching](../../changes/roym-intent-matching/change.md) (`IM-3` to `IM-21`).
- [roym-exchange-membership](../../changes/roym-exchange-membership/change.md) (`EM-1` to `EM-42`): services, methods, storage and limits. Its Tasks section maps the work onto the slices below.
- [roym-intents](../../changes/roym-intents/change.md) (done): M08F removes refusals 1 to 3 of `IN-6` and adds `inbox_address` to the intent record. Recorded.
- [roym-agreements](../../changes/roym-agreements/change.md): M08F fills `answers.kind = "want"` and `home_exchange`, and adds `found_at` to the enquiry. Recorded.
- [roym-multilingual](../../changes/roym-multilingual/change.md) (done): the want part of `ML-26`.
- [roym-shop](../../changes/roym-shop/change.md) (done): the search across many exchanges, which `SH-13` left to M08F.

## Slices (first cut)

| Slice | Content | Needs |
| --- | --- | --- |
| F0 | Exchange and membership module change doc. Written, reviewed and merged; every owner question is decided. | — |
| F1a | Split `directory` into `membership`, `exchange` and `inbox` (a shell), with the same behaviour as today. One search method with the browse query. Client list of trusted authorities. Hub and `roymctl` renames. Built in two PRs: part 1 is one query and trusted authorities; part 2 is the `membership` split, the exchange's status cache and drive, policy admission, hides, split settings and backups, and the SynOrg screen and `roymctl membership` commands; part 3 renames `directory` to `exchange` and adds the `inbox` shell ([plan](slice-f1a-implementation-plan.md), Q1). EM-17 (`exchange.check-status`) and the own-authority publish-time read (EM-13, D-EM-2) are in F1a. | F0 |
| F1b | Publishing policy with authorities of other SynOrgs. Membership status by a changes feed, with a cache. EM-17 and the own-authority half of EM-13 are in F1a. | F1a |
| F2 | Wants and bids: publish a want, bid, compare bids, revise, accept, close a want. Hub Wants screen and Exchanges kind switch. | M08D intents, M08C agreements |
| F3 | Hard filters (`include_unpriced`, `include_remote`, `in_return`, `categories`; budget and area rules; status only for time, question 13) and FTS5 `bm25` relevance (`query-ranked`) at the exchange, with distance and freshness; per-caller wire slot; personal ranking on the node (Hub For you); **Find offerings** and the want attribute picker. | F1a, M08D browse |
| F4 | Standing wants, matching in both directions, the `inbox` service (`public`, one wire method `notify`) with the mailbox, the exchange allow-list, rate limits, `inbox.match` events, the default want-reach policy. | F3, M08A feed |
| F5 | Friend exchanges: forwarding of searches (hop count, time budget) and wants with the federated query library, the v1 merge rule. Close-out. | F4, M08A `call-all` |

## Open before planning

All decided by the owner on 2026-12-16. Each answer is in the [exchange and membership](../../changes/roym-exchange-membership/change.md) change doc, under the question named here.

- Bids on one want: does a want show the bid count, and can a wanter close a want without answering each bid (Value Exchange, open question). **Decided** (questions 5 and 6): no bid count. Closing a want is one action and declines every open bid.
- Friend timeout and cap per friend. **Decided** (questions 8 and 17): a time budget in each request in place of a fixed timeout, 10 results per friend, at most 4 friends.
- Opt-in default and rate limits for match notifications (matching change). **Decided** (questions 10 and 11): off by default, 20 a day for each exchange and receiver.
- Showcase and fuel. The purpose of the showcase is to make people aware of new developments and possibilities they may not know about. It is not to push buying. Seeing new work can also lead others to make new and better offerings. The design must not use urgency, scarcity or engagement tricks. May an exchange show a collage of offerings with links to provider shops, and let providers pay for slots with **fuel**? Fuel would be a balance held at one exchange, used only for that exchange's services. It could not be sent to another participant and could not pay for goods or services. Points to check before planning:
  **Decided** (question 15): not in M08F. These points stay as the rules of the backlog row.
  - Fuel buys showcase space and delivery (for example offerer notifications). It must never change match results or their order. Promoted slots are marked and kept in a block apart from matches.
  - How fuel is obtained. At first, the operator may grant it by hand, with no payment inside Roym.
  - Where the balance lives (likely the exchange's member record, with one ledger row per spend), and what happens to unused fuel on leave or removal.
  - Friend exchanges charge their own fuel, or none. Fuel is local.
  - Keep it separate from EEPs and currency, so it does not become a second currency by accident.
- **From M08E:** the EEP entry in `accepts` and `gives` stays data-free without issuer or limit fields (owner decision, [M08E task.md](../M08E-eeps/task.md) section 6, question 2). **Kept:** the new `in_return` query field uses the same data-free `eep` entry.

**F1a result (2026-12-17):** done in two PRs: parts 1 and 2 in [PR #439](https://github.com/syneroym/syneroym/pull/439) and [PR #440](https://github.com/syneroym/syneroym/pull/440), and part 3 in [PR #451](https://github.com/syneroym/syneroym/pull/451). `membership`, `exchange` and `inbox` replace `directory`; one browse query serves `exchange.search` and `exchange.find`; trusted authorities replace pinned issuers; the status cache and drive, publishing policy, hides, split backups, Hub and `roymctl` renames, story 90 and the EM-3 outbound-call checks are built. Code review closed with 0 open across all three parts. Evidence: [status.md](status.md) and the [F1a review](slice-f1a-review.md).

**F1b result (2026-12-19):** done in [PR #452](https://github.com/syneroym/syneroym/pull/452). The reader list, remote authorities in the publishing policy with issuer checks, the batched drive for remote authorities, the plain-call publish-time read, the stale-authority rule and views, bounded feed/status answers, adaptive page size, `exchange.authority-states`, `exchange.info` additions, Hub Readers and authority screens, `roymctl` authority and reader commands, story 92 and the living-doc updates are built. Code review closed with 0 open. Evidence: [status.md](status.md) and the [F1b review](slice-f1b-review.md).

**F2 result (2026-12-20):** done in [PR #453](https://github.com/syneroym/syneroym/pull/453). Wants are published to exchanges, found with `kind: want`, answered with bids, revised, accepted or declined, and closed with `transaction.close-want`; the exchange drive withdraws wants from `published_to`, quotes carry `home_exchange` and enquiries `found_at`, the want display hook point and Wants/Offerings Hub screens are built, and story 91 runs. Questions Q1 to Q7 followed the plan's recommendations (D-EM-13 to D-EM-19), confirmed by the owner on 2026-12-20. Code review closed with 0 open. Evidence: [status.md](status.md) and [slice-f2-review.md](slice-f2-review.md).

**F3 result (2026-12-21):** done in [PR #454](https://github.com/syneroym/syneroym/pull/454). Hard filters (`include_unpriced`, `include_remote`, `in_return`, `categories`; budget and area rules; status-only time check), the ranked text read `query-ranked` in the WIT, `data_db` and every host, exchange relevance (text, distance and freshness), the client `fails-query` check, `matching::pair` and `query_for_want`, the 600-hour shared wire slot, `exchange.find-for-want`, `transaction.counterparties`, `roymctl` find filters, the Hub filter controls, sort menu with **For you**, **Find offerings**, want attribute picker and story 93 are built. Questions Q1 to Q8 followed the plan's answers (D-EM-20 to D-EM-24); the EM, IM and IN deviations are recorded. Code review closed with 0 open. Evidence: [status.md](status.md) and [slice-f3-review.md](slice-f3-review.md).

**F4 result (2026-12-24):** done in [PR #455](https://github.com/syneroym/syneroym/pull/455). The `inbox` service (`inbox.notify`, allow-list, mutes, list/mark-seen, caps and `inbox.match` event), `inbox_address` and `notify` on `intent.set`, matching jobs for offerings and standing wants, the notification queue and drive order, the Hub Matches tab/badge, notify checkboxes and First matches, `roymctl roym inbox` and `--published-only` find, parity scenario 341, substrate tests T29/T30, story 94 and the living/change-doc and backlog close-out are built. Questions Q1 to Q6 followed the plan's answers and the EM/IM/IN deviations are recorded. Code review closed with 0 open across all rounds. Evidence: [status.md](status.md) and [slice-f4-review.md](slice-f4-review.md).

**F5 result (2026-12-25):** done in [PR #458](https://github.com/syneroym/syneroym/pull/458). An exchange owner names up to 4 friend exchanges. `exchange.search` with `hops: 1` asks them, one hop, and puts its own results first; a slow or absent friend is named. A published want with an `inbox_address` goes to each friend (`exchange.forward-want`), and the friend's matches come back (`exchange.forwarded-match`), are checked, and notify the wanter. The Hub and `roymctl` set friends and name both exchanges, and story 95 is built. Questions Q1 to Q4 followed the plan's recommendations (D-EM-31, D-EM-32 and two IM-12 rows). The owner accepted two results over the plan's stops: the size of the `exchange` WASM and the time of the offering job. The exchange and membership change doc and the intent matching change doc are `done`; the value exchange change doc stays `draft`, because M08G and M08H are open. Code review closed with 0 open. Evidence: [status.md](status.md) and [slice-f5-review.md](slice-f5-review.md).

## Close-out (2026-12-26)

Every slice (F0 to F5) is merged, and every review file has 0 open items. The audit read the code on `main` at `e1be19ea` and the test that each criterion names. It found no criterion unmet and no code gap. The audit did not run the test suite again: the tree of `e1be19ea` is the same as the last F5 commit, and that commit passed CI and a full `mise run verify` (see [status.md](status.md)).

| Change doc | Criteria that M08F owns | Result | Doc status |
| --- | --- | --- | --- |
| [roym-exchange-membership](../../changes/roym-exchange-membership/change.md) | `EM-1` to `EM-42` | all met | `done` |
| [roym-intent-matching](../../changes/roym-intent-matching/change.md) | `IM-1` to `IM-21` (`IM-1` and `IM-2` through the intent record of M08D) | all met | `done` |
| [roym-value-exchange](../../changes/roym-value-exchange/change.md) | `VX-3`, `VX-4`, `VX-6`, `VX-30` to `VX-36`, `VX-56`, and the record part of `VX-52` | all met | `draft`: M08G, M08H and analytics are open |
| [roym-intents](../../changes/roym-intents/change.md) | `IN-6` (refusals 1 to 3 removed) and `inbox_address` | met | `done` |
| [roym-agreements](../../changes/roym-agreements/change.md) | `AG-3` (Want-Bid end to end), `answers.kind = "want"`, `home_exchange`, `found_at` | met | `done` |
| [roym-multilingual](../../changes/roym-multilingual/change.md) | `ML-26`, want display | met | `done` |
| [roym-shop](../../changes/roym-shop/change.md) | `SH-13`, search across many exchanges | met | `done` |

`IM-19` and `IM-20` ask only for the place of a semantic score and for the call to the translation interface. Both are built. The score is empty and the interface answers `unavailable` until M9A.

The owner accepted two measured results over the limits of the F5 plan (2026-12-25): the `exchange` WASM is 2 813 438 bytes (limit 2 799 616), and a drive that runs one offering job over 500 local and 500 forwarded wants takes 2.0 s (limit 1 s).

The audit corrected stale text:

- **Living docs:** the number of Roym services, the wire method tables, the time limit of a search call, the `inbox` row of the service table, and the `EM-20` row of the traceability matrix.
- **Change docs:** test names and test locations in `SH-13`, `IN-17`, `EM-11`, `EM-30`, `IM-10` and `IM-15`.

Moved to later milestones, or open in [deferred-backlog.md](../../deferred-backlog.md):

- **M08G:** reads of evidence and opinions passed on one hop (`VX-51`), pairing both opinions at the home exchange (`VX-52`), a deal with no home exchange (`VX-53`), the opinion hook point (`ML-26`), and a stronger rule for a bid that names another home exchange.
- **M9A:** a semantic score and query translation at the exchange.
- **Before the first release:** old exchange index rows need `exchange.reindex`.
- **TBD:** a search of more than one hop, showcase and fuel, more want-reach policies, wants for a friend added later, telling friends about a hidden want, an area input on the Exchanges search, facets and a next page on a search across exchanges, a rate limit for `shop.*`, the `open_to` filter, a first message to an offline person, `roymctl` commands for `notify`, and `inbox` in the backup.
