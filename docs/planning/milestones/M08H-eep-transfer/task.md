# M08H: EEP transfer

*Reader: developers and the project owner, when they plan this sub-milestone.*

**Status: outline (2026-10-26).** This is a first outline. The full plan is written when M08G is near its end. Milestone overview and order: [M08-overview.md](../M08-overview.md).

## Goal

A holder can pass an EEP to someone else, and the issuer reissues it to the new holder. A participant can give several EEPs in one agreement (a bundle), swap EEPs with another participant, and list EEPs for trade. This comes after discovery (M08F) and reputation (M08G), so that strangers can find each other and a receiver can judge an issuer from published evidence before taking its EEPs. The order is about user value only. There is no legal gate (owner decision, 2026-10-26).

**Demo:** TBD at planning. Passing an EEP to another person is visible, but the plan for the first stories does not cover it yet.

## Change docs

- [roym-value-exchange](../../changes/roym-value-exchange/change.md): transfer and reissue, bundles, netting (`VX-25` to `VX-29`).
- The obligations module change doc written for M08E, extended with endorsements, reissue requests, refusals and swaps.

## Slices (first cut)

| Slice | Content | Needs |
| --- | --- | --- |
| H0 | Extend the obligations module change doc. | M08E |
| H1 | Transfer: endorsement, reissue request through the mailbox, refusals, idempotency, double-spend proof. Also the fix for a gap in the built code: a holdings request does not bring back a split part. | H0 |
| H2 | Bundles and two-party swaps. | H1 |
| H3 | EEPs listed for trade (an EEP as a resource in an offering or a want). Close-out. | H2, M08F |

## Open before planning

- A refused EEP in a bundle: one payment commitment per EEP, or one payment with a refund rule (Value Exchange, open question).
- Making a non-transferable EEP transferable: the holder asks, and the issuer may agree by signing a new version with `transferable: true`. Until the issuer agrees, it may refuse a transfer of that EEP. An EEP never goes from transferable back to non-transferable. M08E adds the `transferable` field to every EEP version; the request, its cause and the refusal code are H0's (obligations module, open question 23).

**From M08E:**

- Settling an issuer fork ([roym-value-exchange](../../changes/roym-value-exchange/change.md) `VX-24`; [M08E task.md](../M08E-eeps/task.md) §5).
- `AG-26`: `eep-transfer` refusal reasons (`VX-27`) and the writer `refused` rule ([roym-agreements](../../changes/roym-agreements/change.md)).
- [roym-obligations](../../changes/roym-obligations/change.md) moves from `done` back to `in-progress` when H0 starts.

**From M08G:**

- **A holder who has no deal with the issuer cannot publish evidence.** Evidence needs an agreement between the publisher and the subject. Transfer makes this case common, because the new holder never traded with the issuer. H0 decides what such a holder can publish about a refused demand, and at which exchange ([deferred backlog](../../deferred-backlog.md); [roym-reputation](../../changes/roym-reputation/change.md), known limits).
- **The home exchange after a transfer.** A demand quote takes the home exchange of the deal that issued the EEP (RP-45). A new holder does not hold that deal, so its Hub says that it cannot check the exchange. H0 says whether a reissue changes this.
- **What a receiver can use to judge an issuer is built:** evidence, opinions, the standing card with the stated EEP total, and answers from contacts, in one view with no score. H0 says where the transfer screens open this view.
- **What counts against whom.** A failure counts against the signer of its `commitment-failure` (RP-32). H0 says who signs when an issuer refuses a transfer.
