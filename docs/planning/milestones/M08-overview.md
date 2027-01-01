# M08: The Roym value exchange — overview

*Reader: developers and the project owner, when they plan or build any part of Milestone 8.*

Milestone 8 turns Roym into an open product. Any client can use it. People can trade in many languages, in shops with images and filters, with deal flows that extensions can extend, with EEPs, with matching of wants to offerings, and with reputation. It is too large for one milestone, so it is split into eight sub-milestones, M08A to M08H. They are built in the order below. Each has its own folder with a `task.md` (the plan) and, once it starts, a `status.md` (progress).

This file gives the order and the reasons for it. It holds no design. The design is in the change docs.

## Change docs

| Change doc | Criteria IDs | Built in |
| --- | --- | --- |
| [roym-open-foundation](../changes/roym-open-foundation/change.md) | `OF-*` | M08A |
| [roym-multilingual](../changes/roym-multilingual/change.md) | `ML-*` | M08B |
| [roym-extensions](../changes/roym-extensions/change.md) | `EX-*` | M08C |
| [roym-message-forwarding](../changes/roym-message-forwarding/change.md) | `FW-*` | M08C |
| [roym-value-exchange](../changes/roym-value-exchange/change.md) (overview) | `VX-*` | M08C to M08H |
| [roym-intents](../changes/roym-intents/change.md) | `IN-*` | M08D |
| [roym-shop](../changes/roym-shop/change.md) | `SH-*` | M08D |
| [roym-intent-matching](../changes/roym-intent-matching/change.md) | `IM-*` | M08D (intent fields), M08F |
| [roym-exchange-membership](../changes/roym-exchange-membership/change.md) | `EM-*` | M08F |
| [roym-agreements](../changes/roym-agreements/change.md) | `AG-*` | M08C |
| [roym-obligations](../changes/roym-obligations/change.md) | `OB-*` | M08E |
| [roym-reputation](../changes/roym-reputation/change.md) | `RP-*` | M08G |

The Value Exchange document is an overview. Before each of M08C, M08E, M08F and M08G starts, its module change doc is written (agreements, obligations, exchange and membership, reputation). M08H extends the obligations doc. Each module doc follows the overview's rules or records a deviation.

## Order

| # | Sub-milestone | Folder | Main content |
| --- | --- | --- | --- |
| 1 | M08A Open foundation | [M08A](M08A-open-foundation/task.md) | Participant rename, typed methods, batched outbound call, federated query library, event feed, remote clients |
| 2 | M08B Language and structure | [M08B](M08B-language-and-structure/task.md) | Hub string catalog and formats, taxonomy with attributes, language tags, search keys and FTS5, translation hook points |
| 3 | M08C Deal core and extensions | [M08C](M08C-deal-core-and-extensions/task.md) | Commitments with details, reserve hooks, selective disclosure, mixed exchanges, event log, statement, extensions (scheduling, one-shot), widgets, forwarding |
| 4 | M08D Intents and shop | [M08D](M08D-intents-and-shop/task.md) | Offerings and wants as one intent record with in-return terms; images, attributes, variants, storefront, browse query |
| 5 | M08E EEPs between two parties | [M08E](M08E-eeps/task.md) | Revocation `effective_from`, signed mailbox `stored` receipt, the `obligation` service: issue, redemption, decline, set-off, split |
| 6 | M08F Discovery and matching | [M08F](M08F-discovery-and-matching/task.md) | Directory split into membership and exchange, wants and bids, matching, standing wants, notifications, friend exchanges |
| 7 | M08G Reputation | [M08G](M08G-reputation/task.md) | Disclosure ADR, evidence, two-sided opinions, contact queries, the three-source view |
| 8 | M08H EEP transfer | [M08H](M08H-eep-transfer/task.md) | Endorsement and reissue, bundles, two-party swaps, EEPs listed for trade |
| later | Analytics and insight extensions | — | Exchange aggregates, suggestions on the node, insight extensions. Backlog rows. |

**Progress:** M08A is done (2026-11-05). M08B is done (2026-11-15): every slice is merged and every criterion `ML-1` to `ML-29` is met, four in part (see [M08B task.md](M08B-language-and-structure/task.md), section 9). M08C is done (2026-11-28): every slice is merged, every built criterion names its tests, and the living docs describe the deal core (see [M08C task.md](M08C-deal-core-and-extensions/task.md), [M08C status.md](M08C-deal-core-and-extensions/status.md)). What M08C left to later sub-milestones is in its task.md section 5: EEP kinds (M08E, M08H), the Want-Bid test (M08F), reputation (M08G), EX-9, EX-15, EX-16 and fetch by hash. M08D is done (2026-12-06): every slice is merged, every `IN-*` and `SH-*` criterion is met and names its tests, the Hub draws the shop and offering pages, and the living docs describe the result (see [M08D task.md](M08D-intents-and-shop/task.md), section 9, and [M08D status.md](M08D-intents-and-shop/status.md)). What M08D left to later sub-milestones: publishing wants, the want display hook point, browse across many directories, the browse options `include_unpriced` and `include_remote`, and the hard filters (M08F); the opinion hook point (M08G); choosing a slot before agreeing as listed and more as-listed offering kinds (TBD). Wants stay unpublished until M08F, and the browse query is reused there as the hard filter. M08E is done (2026-12-15): slices E0 to E5 are merged (E5 close-out merged as `ea4e1576`), E5 close-out audits every `OB-1` to `OB-71`, `VX-*` EEP, and `AG-*` EEP criterion in [slice-e5-audit.md](M08E-eeps/slice-e5-audit.md), sets [roym-obligations](../changes/roym-obligations/change.md) to `done`, and updates the living docs (see [M08E task.md](M08E-eeps/task.md), section 9, and [M08E status.md](M08E-eeps/status.md)). What M08E left to later sub-milestones: `VX-17` option C, weighing `"no answer"` demand levels, and a standing card for stated totals (M08G); EEP transfers, `AG-26`, and fork settlement (M08H); and the M08E backlog rows (TBD). M08F is done (2026-12-26): slices F0 to F5 are merged, every `EM-*` and `IM-*` criterion and every `VX-*` criterion that M08F owns is met, and the living docs describe the result (see [M08F task.md](M08F-discovery-and-matching/task.md), section "Close-out", and [M08F status.md](M08F-discovery-and-matching/status.md)). What M08F left to later sub-milestones: reads of evidence and opinions passed on to friends (`VX-51`), pairing opinions at the home exchange (`VX-52`), a deal with no home exchange (`VX-53`) and the opinion hook point (M08G); a semantic score and query translation (M9A); and a search of more than one hop, showcase and fuel, and the other M08F backlog rows (TBD). M08G is done (2027-01-01): slices G0 to G4 are merged, every `RP-*` criterion and every `VX-*` criterion that M08G owns is met and names its tests, and the living docs describe the result (see [M08G task.md](M08G-reputation/task.md), section "Close-out", and [M08G status.md](M08G-reputation/status.md)). What M08G left to later: evidence from a holder who has no deal with the issuer (M08H); and a grant to show hidden fields, a proof of the whole history, weighting of counterparties, reviewer keys for each context, SynOrg advisories, contacts of contacts and content rules for opinions (TBD, in the [deferred backlog](../deferred-backlog.md)). M08H has started (2027-01-01): its design, H0, is merged, and H1 is the next slice (see [M08H task.md](M08H-eep-transfer/task.md) and [M08H status.md](M08H-eep-transfer/status.md)).

## Why this order

Each arrow means "must exist before".

```text
M08A rename + typed methods ──▶ every later wire change (renamed once, typed once)
M08A spike (epoch deadline) ──▶ call-all, or the two-step fallback
M08A call-all + federated query ──▶ M08F exchange forwarding to friends
M08A event feed ──▶ M08C extension services, M08F match events
M08B taxonomy + attributes ──▶ M08D shop attributes and facets ──▶ M08F hard filters
M08B search keys + FTS5 ──▶ M08D browse query ──▶ M08F relevance
M08B language tags ──▶ M08C step records, widgets, forwarding origin
M08C commitments + details ──▶ M08E EEP commitments, M08G evidence per commitment
M08C selective disclosure ──▶ M08G published evidence (amounts hidden)
M08C reserve hooks ──▶ scheduling moved out once, before M08D reshapes listings
M08D intent record ──▶ M08F wants and bids
M08F exchange ──▶ M08G evidence and opinions published to the home exchange
M08F discovery + M08G reputation ──▶ M08H EEP transfer between strangers
```

Four choices in the order deserve a note:

- **The rename and typed methods come first.** Every later sub-milestone adds fields to the same methods. Doing the rename later means renaming everything that M8 added too. The rename (A1) is merged alone, before any other M08A PR opens, because it touches almost every Roym file.
- **The epoch-deadline spike runs first, and has a fallback.** The order call-all, then the federated query library, then M08F forwarding depends on a guest waiting in one host call without hitting its deadline. If the spike fails, M08A builds a two-step search instead (see the open-foundation change). The order of sub-milestones stays the same, but the fallback is not free: a client search becomes a start call, an event and a results call, and in M08F the participant-to-exchange search gains a job id and a second round trip.
- **Scheduling moves out of the core in M08C, not M08D.** The commitment model rewrites the booking flow anyway. Moving slots to an extension at the same time means the booking code is rewritten once.
- **Two-party EEPs (M08E) come before discovery (M08F). EEP transfer (M08H) comes after reputation (M08G).** Two-party EEPs need only agreements, and they help people who already trade. Transfer is useful only when strangers can find each other and judge an issuer from published evidence. The order is about user value only. It does not reopen the legal decision (no legal gate, owner decision 2026-10-26).

## What can run in parallel

- Inside M08A, the S0 spike runs while the rename (A1) is built. After A1 merges, the remote-client work and the batched call can run beside the typed-method work. See its `task.md`.
- M08B's Hub string catalog touches only the Hub. It can start while M08A's last slices run.
- Message forwarding (in M08C) depends only on M08B's language tags. It can be built at any time after M08B.

## Rules for every sub-milestone

- Each slice is one PR that passes `mise run verify`.
- Slice implementation plans are written just before the slice, in the sub-milestone folder, as in M06C and M06D.
- Code-vs-plan differences go in the change doc's `## Deviations` section at the moment they are found.
- Living docs (requirements, architecture, integrated spec, developer guide, terminology) are updated at each change doc's close-out.
