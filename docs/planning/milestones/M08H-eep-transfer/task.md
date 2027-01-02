# M08H: EEP transfer

*Reader: developers who build this sub-milestone, and the project owner.*

**Status: in progress. Refreshed on 2027-01-01 against `main` at `532e30b0`.** The design (H0) is merged. H1 is the next slice to plan. Progress is in [status.md](status.md). Milestone overview and order: [M08-overview.md](../M08-overview.md).

## Goal

A person can pass an EEP to another person. An **EEP** (earnest effort promise) is a signed promise of one person, the **issuer**, to accept a face value against their own offerings later.

- **Transfer:** the old holder agrees to give the EEP. The issuer's node signs the next version, with the new holder's name. This is the **reissue**. No person acts after the agreement. It also works when the issuer was offline.
- **Bundle:** one agreement passes several EEPs. Each one succeeds or is refused on its own.
- **Swap:** two people give each other an EEP. A swap is two transfers, one after the other.
- **Trade:** a person offers an EEP, or asks for one, in the shop and at an exchange. They can ask by issuer, or by trade and area: "an EEP of any plumber near here".
- **Judging:** before a person accepts an EEP, they can read what is known about its issuer. A new holder can publish a report about the issuer, also with no deal between them.

M08H comes after discovery (M08F) and reputation (M08G), so that strangers can find each other and judge an issuer. The order is about user value only. There is no legal gate (owner decision, 2026-10-26).

A **slice** is one part of this sub-milestone. The other terms are in the change docs below and in [TERMINOLOGY.md](../../../TERMINOLOGY.md).

**Demo:** three new stories in `crates/substrate/tests/e2e/demo/`. Each slice builds one.

| Story | Slice | What the viewer sees |
| --- | --- | --- |
| `82-roym-eep-transfer.spec.ts` | H1, PR 2 | A gives B an EEP of I while I is offline. B looks up I before it accepts. I comes online, and B's wallet shows the EEP. |
| `83-roym-eep-bundle.spec.ts` | H2 | One deal with two EEPs and one payment for each. Then a swap. |
| `84-roym-eep-trade.spec.ts` | H3 | Asha holds a teacher's EEP and needs a plumber. Binod holds a plumber's EEP and needs a teacher. They find each other by trade and area, and swap. Then each one redeems with the real plumber or teacher. The steps are in the obligations doc, "Story 84, step by step". |

## Change docs

Read them first. Each slice below names the change docs it builds part of.

| Change doc | Status | Built here |
| --- | --- | --- |
| [roym-obligations](../../changes/roym-obligations/change.md) | in-progress. Every owner question is decided ([review](../../changes/roym-obligations/review.md), 0 open items). | `OB-72` to `OB-126`, without `OB-106`. This is the module doc for M08H. Read its section "Transfer to another person (M08H)". |
| [roym-value-exchange](../../changes/roym-value-exchange/change.md) (overview) | draft | `VX-25` to `VX-29`; the part of `VX-24` that settles a fork; `VX-19` for transfers |
| [roym-agreements](../../changes/roym-agreements/change.md) | done (M08C) | The `eep-transfer` part of `AG-4`, and `AG-26` |
| [roym-reputation](../../changes/roym-reputation/change.md) | done (M08G) | No new `RP-*` criterion. H3 edits `RP-4` to `RP-6`, `RP-12`, `RP-32` and `RP-45`. |
| [roym-intents](../../changes/roym-intents/change.md) | done (M08D) | No new `IN-*` criterion. H3 adds the issuer and category lists, and the `eep` block. |
| [roym-intent-matching](../../changes/roym-intent-matching/change.md) | done (M08F) | No new `IM-*` criterion. H3 extends the matching of `eep` entries (`IM-3`, `IM-4`). |
| [service-mailbox](../../changes/service-mailbox/change.md) | done (M06D) | Nothing new. H1 uses the mailbox as it is. |

Where the design differs from the overview or from a sibling document, the `## Deviations` section of the obligations doc says so ("Added in H0"). The slice that builds a changed rule also edits the sibling document. The main differences:

- The issuer may refuse a transfer for four reasons, not three: `double-spend`, `eep-claimed`, `eep-expired` and `eep-not-transferable`.
- An EEP is passed one time before the issuer's reissue, not through several people.
- A swap has no record of its own.

## 1. Shared parts

| # | Shared part | Used by | Built in |
| --- | --- | --- | --- |
| T1 | **The new records and their checks** in `roym_core`: endorsement, reissue request, refusal, and the chain step that changes the holder. | H1 PR 2, H2, H3 | H1 PR 1 |
| T2 | **The double-spend check** as a pure function. It needs no data from the issuer. | H1 PR 2 (Hub), H3 (the exchange runs it on a published report) | H1 PR 1 |
| T3 | **`home_exchange` in every EEP version.** | The Hub warning (H1 PR 2), reports with no deal (H3) | H1 PR 1 |
| T4 | **The commitment kind `eep-transfer`**, its state table, and the rule that a transfer can wait for another commitment (`after`). | H2 (bundles, swaps), H3 | H1 PR 2 |
| T5 | **The three-source view of an issuer.** It is the M08G view, opened at new places. | H3 (an offering of an EEP) | H1 PR 2 |

**Component size limits.** Each slice that changes a `roym_*` crate reports the size of every Roym component for `wasm32-wasip2`, before and after, from one build folder. Each slice plan states its size stops. The sizes below are from a local build on a Mac (Linux not measured).

| Part | Size (bytes) | Limit | Left |
| --- | --- | --- | --- |
| `obligation` | 2 139 300 | 3 200 000 for H1 (owner, 2027-01-02, after the code review; it was 2 600 000, [H1 plan](slice-h1-implementation-plan.md), Q2). After H1, one slice adds at most 15% without the owner's yes (obligations doc, open question 34). The last accepted size is 2 115 018. | 1 060 700 for H1 |
| `transaction` | 4 458 276 | 4 750 000, with a stop at 4 700 000 (owner, 2027-01-01, [H1 plan](slice-h1-implementation-plan.md), Q1). Before: 4 500 000. | 241 724 to the stop |
| `exchange` | 4 190 606 | 4 400 000 (owner, M08G G4) | 209 394 |
| Hub main script, `gzip -9` | 108 998 | 112 640 | 3 642 |

`transaction` has very little room, and H1 PR 2 adds code there. See question 1 in section 5.

**H1 PR 1 result (2027-01-01).** The transfer records, `home_exchange`, the chain rule, the holder lock and endorsement, the issuer reissue and refusals, partial transfer, the double-spend proof, the fork check in the wire admission step, the holdings request version list and split-part recovery, the log, the backup and the countersigns are built, with parity and a real-node issuer test. After the code review fixes the local component sizes are: `obligation` 2 987 588 bytes (built in the main checkout; the limit of the owner is 3 200 000), `transaction` 4 471 650, `exchange` 4 198 532, `web` 320 327, `catalog` 1 679 767, `conversation` 1 084 489, `membership` 959 778, `inbox` 820 026, `profile` 791 607 and `scheduling` 720 970. Pull request: [PR #481](https://github.com/syneroym/syneroym/pull/481) (draft). On `main` at `532e30b0`: `exchange` 4 190 606, `transaction` 4 458 276, `obligation` 2 139 300 (and the other components as listed in the H1 plan).

**H1 PR 2 result (2027-01-02).** The `eep-transfer` commitment kind, its state table, track ends, transfer pass, quote checks, backup validation, Hub form/cards/wallet/panel, one three-node happy-path end-to-end test (`roym_eep_transfer_e2e.rs`) and demo story 82 are built. Local component sizes from `mise run build:roym`: `obligation` 2 909 122 bytes, `transaction` 4 549 252 (under the 4 700 000 stop), `exchange` 4 075 284, `web` 315 058, `catalog` 1 633 400, `conversation` 1 056 325, `membership` 934 655, `inbox` 802 595, `profile` 774 055 and `scheduling` 702 713. The Hub main script is 111 328 bytes gzip `-9`, under its 112 640 limit. Pull request: [PR #482](https://github.com/syneroym/syneroym/pull/482) (draft); demo story 82 passed. The service tests of T20 to T22, the UI cases of T23, the other three-node runs of T24 and T25 and the deal parity test of T26 are deferred in [deferred-backlog.md](../../deferred-backlog.md).

**Parity runs need a fresh WASM build.** Every slice that changes a `roym_*` crate runs `mise run build:roym` before it trusts a parity run.

## 2. Facts checked in the code

Checked on `main` at `532e30b0`. H0 checked its own code links at `756fd038`. Only documents changed after that commit. The facts that matter for the slices:

- There is no transfer code yet. `eep-transfer` is not a commitment kind, and a test checks that it is refused (`crates/roym_core/src/deal/tests/eep.rs`). The cause `transferred` is refused as `cause-not-supported` (`crates/roym_core/src/eep.rs`).
- Every EEP version already has the field `transferable`. No version has `home_exchange`.
- The issuer's node offers five methods to other nodes (`crates/roym_obligation/src/api.rs`). H1 adds `obligation.reissue` and H2 adds `obligation.make-transferable`.
- **Gap 1 (`OB-95`):** a version inside a demand or a split request is not checked for a fork. The caller gets only the error `eep-invalid` (`crates/roym_obligation/src/app/wire_request.rs`). H1 PR 1 fixes it.
- **Gap 2 (`OB-124`):** a holdings request does not bring back a split part (`crates/roym_obligation/src/app/receive.rs`). H1 PR 1 fixes it.
- An offering or a want says only yes or no about EEPs (`crates/roym_core/src/intent/price.rs`, `want.rs`). It cannot name an issuer.
- An exchange takes a report about an EEP only when the publisher and the issuer have a deal (`crates/roym_core/src/reputation/eep_records.rs`).
- The next free ADR number is 0033.

## 3. Slices

Every pull request passes `mise run verify`. Sizes are S, M and L, as in M08A to M08G. They are first estimates, and each slice plan checks them. The `OB-*` lists are the same as in the "Tasks" section of the obligations doc.

### H0: The design of EEP transfer (docs only, M)

- The section "Transfer to another person (M08H)" of the obligations doc, with its criteria, open questions and tasks.
- Demo: none (docs only).

Change docs: roym-obligations.

**H0 result (2027-01-01):** done in [PR #479](https://github.com/syneroym/syneroym/pull/479), merged as `532e30b0`. The owner decided open questions 24 to 37, all as recommended. The review closed with 0 open items after 4 rounds (rounds 10 to 13 of the review file).

### H1: Transfer (L, two PRs)

**Why two PRs:** a mistake in PR 1 can lose an EEP or make two from one. So PR 1 gets its own careful review of the write order, with no Hub code beside it. It can be tested alone with service tests.

**PR 1: records and the `obligation` service (L)**

- The records for an endorsement, a reissue request and a refusal. The chain rule for a new holder.
- `home_exchange` in every version, and its check in version 1 on the first holder's node and on the writer's node.
- The **transfer lock**: the old holder's node does not use an EEP again while it is on its way.
- The reissue on the issuer's node, the refusals, the repeat of an answer, and the recovery after a stop.
- Partial transfer: the issuer closes one EEP and signs two.
- The double-spend proof, and the limit of 5 reissues a day for one EEP.
- The fixes for gap 1 and gap 2, and the holdings request with a list of versions.
- The event log, the statement positions and the backup.
- A new ADR (0033): the issuer reissues, and what the records show to whom.
- Criteria: `OB-74` to `OB-81`; `OB-83` to `OB-88`; `OB-94`; `OB-95`; `OB-97`; `OB-98`; `OB-115` to `OB-119`; `OB-121`; `OB-124`; `OB-125`; the record and service parts of `OB-93` and `OB-96`. They prove the service part of `VX-26` to `VX-28`.
- Needs: H0.
- Demo: none. There is no screen yet.

**PR 2: the deal, the Hub and the story (L)**

- The commitment kind `eep-transfer`, its state table, its end dates and its cancel rule.
- The work of `transaction` that starts and follows a transfer.
- A transfer that waits for another commitment, for example a payment.
- The card, the wallet, the quote form and the agreement panel. The view of the issuer before Accept, and the warnings.
- Tests with three nodes, with and without a mailbox. Demo story 82.
- Criteria: `OB-72`; `OB-73`; `OB-82`; `OB-89` to `OB-92`; `OB-99` to `OB-101`; `OB-120`; the one-transfer parts of `OB-103` and `OB-104`. Parts of PR 1's rows: the multi-node runs of `OB-79`, `OB-93` and `OB-116`, the warnings of `OB-96` and `OB-119`, and the release of the lock by the deal in `OB-115`. With these, `VX-25` to `VX-28`, `AG-26` and the `eep-transfer` part of `AG-4` are met, and `VX-19` for one transfer.
- Needs: H1 PR 1.

Change docs: roym-obligations, roym-value-exchange, roym-agreements, roym-reputation, service-mailbox. H1 edits `VX-26` and `VX-27`, and `AG-4` and `AG-26`. It reads roym-reputation and service-mailbox, and changes no rule there.

### H2: Bundles, swaps and later changes of an EEP (L, one PR)

- **Bundles and the payment rule (M).** When every transfer that a payment names has ended and none succeeded, the payment is cancelled. The Hub builds one payment for each EEP. Criteria: `OB-102`, the bundle part of `OB-103` and of `OB-104`. H1 PR 2 builds the rule of `OB-104` for one transfer.
- **Swap as two transfers (S).** The second person's node signs only after the first transfer succeeded. Criterion: `OB-105`.
- **Showing a held EEP (S).** A holder shows an EEP to one person in a direct chat, so that this person can write the quote. A swap needs it: the writer holds only its own EEP. Criterion: `OB-126`.
- **Making an EEP transferable (S).** The holder asks, and the issuer's person answers yes or no. Criterion: `OB-107`.
- **Settling a fork (S).** A **fork** is two versions with one id and number, both signed by the issuer. The issuer gives one of the two holders a new EEP. Criterion: `OB-108`.
- Demo story 83.
- With this slice, `VX-29` and the open part of `VX-24` are met, and `VX-19` for bundles.
- Needs: H1.

Change docs: roym-obligations, roym-value-exchange, roym-agreements. H2 edits the overview's "Netting" text and tests the event `transfers-ended` with bundles. H1 PR 2 adds this event and the reason `transfer-not-done` to `AG-4`.

### H3: EEPs listed for trade, reports and close-out (L, one PR)

- **Listings and matching (M).** An offering or a want can name issuers and categories (what the issuers offer), and can be about an EEP. The area of the intent says where the issuer works. Browse, search and matching use one rule. The category and the area are the seller's word, and the Hub says so (owner, 2027-01-02, open question 33). The taxonomy gets the group `promises` with the category `eep`. The exchange stores the EEP's trade, issuer, currency, face value and expiry beside each row, so that a busy exchange loses no match. The Hub shows no yield, gain, price history or ranking of issuers. Criteria: `OB-109` to `OB-111`, `OB-114`.
- **Reports (M).** A holder with no deal with the issuer can publish a refused demand at the exchange that the EEP names. A person who got an EEP that was given twice can publish it about the giver. The reputation view has a line for each end of a transfer. Criteria: `OB-112`, `OB-113`, `OB-122`, `OB-123`, the evidence part of `OB-125`.
- **Close-out (S).** Every `OB-*`, `VX-*` and `AG-*` row of M08H names its test. The living docs, the sibling documents, the traceability matrix, AGENTS.md and the backlog. The list is in the obligations doc, "Close-out of M08H".
- Demo story 84. It needs four nodes. The plan measures the cost of the fourth one.
- Needs: H1. The close-out and demo story 84 also need H2.

If the plan finds more than about 3,000 changed lines without tests, the reports become a PR of their own. A public report about a person needs its own privacy review.

Change docs: roym-obligations, roym-reputation, roym-intents, roym-intent-matching, roym-value-exchange. The plan also checks [roym-shop](../../changes/roym-shop/change.md) (the browse filter `in_return`) and [roym-multilingual](../../changes/roym-multilingual/change.md) (the labels of the new category).

## 4. Order and parallel work

```text
H0 (done) ─▶ H1 PR 1 ─▶ H1 PR 2 ─▶ H2 ─▶ H3
```

- This is 4 pull requests with code.
- The slices run one at a time. H2 and H3 could run side by side after H1, except for the close-out. But both change the quote form, the wallet, the text files of the Hub and the same documents. So H2 goes first.
- All of the M08F and M08G parts that M08H needs are on `main`.

## 5. Questions for the owner

No question is open. On 2027-01-02 the owner changed open question 33 of the obligations doc: EEPs also match by category and area. [Review](../../changes/roym-obligations/review.md) round 14 checked the change, and its 13 findings are fixed. H2 got one new part from it (`OB-126`).

1. **How much may `transaction` grow?** It has 41 724 bytes left under its limit of 4 500 000. H1 PR 2 adds a new commitment kind and new steps there. Part 1 of M08G's slice G4 alone added 201 899 bytes to this component, so the room is probably too small. Open question 34 of the obligations doc covers only `obligation`.
   **Decided 2027-01-01, owner:** the new limit is set with the H1 plan, not before. The H1 plan gives the size measured on `main`, an estimate for each PR, and a proposed limit with a stop. It also says what makes the component large, and whether some code can move or shrink. This does not block H1 PR 1.
   **Done 2027-01-01, owner:** the limit is 4 750 000, with a stop at 4 700 000 ([H1 plan](slice-h1-implementation-plan.md), Q1).

## 6. Deferred-backlog rows for M08H

| Row | What M08H does |
| --- | --- |
| A holdings request does not bring back a split part | H1 PR 1 (`OB-124`). |
| A fork is detected and proved, never settled | H2 (`OB-108`). |
| An EEP holder with no deal with the issuer cannot publish evidence | H3 (`OB-112`). |
| More demo stories (the M08H part) | Stories 82 (H1), 83 (H2) and 84 (H3). |

## 7. Not in this plan

Each of these has a row in the [deferred backlog](../../deferred-backlog.md) or is a stated non-goal of the obligations doc:

- Passing an EEP on before the issuer's reissue.
- A swap between two currencies in one agreement, and one record for a swap.
- A bundle or a swap that succeeds or fails as a whole, and a swap of more than two people.
- A public report when an issuer gives no answer to a new holder.
- A proof against an old holder who passed an EEP and also used it (`eep-claimed`).

Never: screens that show EEPs as an investment.
