# M08G: Reputation

*Reader: developers and the project owner, when they plan this sub-milestone.*

**Status: outline (2026-10-26).** This is a first outline. The full plan is written when M08F is near its end. Milestone overview and order: [M08-overview.md](../M08-overview.md).

## Goal

A participant can judge another party before a deal, from evidence (signed facts) and opinions (signed views), shown side by side and never merged into one number. Both parties to a deal can write an opinion. Opinions of one deal are sealed, revealed to each other, given a resolution window, then published at the deal's home exchange. Feedback can point at one extension step.

**Demo:** TBD at planning. The three-source view in the Hub is visible, but the plan for the first stories does not cover it yet.

## Change docs

- [roym-value-exchange](../../changes/roym-value-exchange/change.md): reputation, evidence and opinions (`VX-37` to `VX-44`, `VX-51` to `VX-53`).
- [roym-extensions](../../changes/roym-extensions/change.md): feedback on a step (`EX-9`).
- **To write first:** an ADR for the disclosure rule (outcomes need no consent; amounts do), then the reputation module change doc.

## Slices (first cut)

| Slice | Content | Needs |
| --- | --- | --- |
| G0 | Disclosure ADR. Reputation module change doc. Done (2026-12-26): [ADR-0032](../../../decisions/0032-disclosure-of-deal-evidence.md) is accepted, and the [reputation change doc](../../changes/roym-reputation/change.md) is written and reviewed, with every owner question decided and 0 open review items ([review](../../changes/roym-reputation/review.md)). | — |
| G1a | Record checks in `roym_core`: the deal `category`, presentations with failures and steps, the proof of formation, the "not received" rule, the size rule. | G0, M08C disclosure |
| G1b | Evidence records on the exchange: publish with an agreement, credential labels, responses, withdrawals, exchange receipts, the send queue, limits and retention. | G1a, M08F exchange |
| G1c | The Hub: publish the outcome, responses, withdrawals, labels on records, the notice before Accept. | G1b |
| G2 | Opinions from both parties: sealed writing, reveal, resolution window, publish at the home exchange (sent directly, no relay). | G1b |
| G3 | Contact queries over Conversation, one level. | G1a, G2, and the `counterparties` code fix |
| G4 | The three-source view in the Hub. Forwarded reads to friend exchanges. Close-out. | G1 to G3 |

## Open before planning

- How far source 1 (records the participant shows) goes in v1 (Value Exchange, open question).
- How an asker hides which party it asks its contacts about.
- The evidence size cap, measured on a real record.

**From M08E:**

- A failure counts against the signer of its `commitment-failure`, so a `failed` `eep-return` with reason `eep-claimed` counts against the issuer, not the holder ([roym-obligations](../../changes/roym-obligations/change.md#close-out)).
- How a reader weighs the `"no answer"` demand evidence levels ([roym-obligations](../../changes/roym-obligations/change.md#no-answer), OB-23 and OB-49; [M08E task.md](../M08E-eeps/task.md) §5).
- A standing card for the issuer's stated outstanding EEP total ([roym-obligations](../../changes/roym-obligations/change.md#per-issuer-limit-and-the-stated-total), OB-27; [M08E task.md](../M08E-eeps/task.md) §5).
- Option C for contesting an unconfirmed redemption delivery claim (`VX-17`), decided together with the agreements doc's open question 15 ([roym-obligations](../../changes/roym-obligations/change.md#open-questions), open question 3).

**From M08F:**

- Reads of evidence and opinions passed on one hop to friend exchanges (`VX-51`). M08F passes on only searches and wants. The hop count, the time budget and the limits for one friend exist in `roym_core::exchange`.
- Both opinions of a deal are paired at its `home_exchange` (`VX-52`). M08F records the field on the quote. A quote may have none, and then no opinion is published (`VX-53`).
- A bid that names another home exchange shows a notice today and is not refused. Decide whether paired opinions need a stronger rule ([deferred-backlog.md](../../deferred-backlog.md), section 11).
- The opinion hook point for translation (`ML-26`, [roym-multilingual](../../changes/roym-multilingual/change.md)).
- The `exchange` WASM is 2 813 438 bytes, over its F5 limit, accepted by the owner. Set a new limit before evidence and opinions add code to `exchange`.
