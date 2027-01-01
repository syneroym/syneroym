# M08G: Reputation

*Reader: developers who build this sub-milestone, and the project owner.*

**Status: done (2027-01-01). Refreshed on 2026-12-26 against `main` at `cc28e5b0`. Every slice, G0 to G4, is merged.** The result is in section 8, [Close-out](#8-close-out). Progress is in [status.md](status.md). Milestone overview and order: [M08-overview.md](../M08-overview.md).

## Goal

A participant can judge another party before a deal. They use two kinds of information:

- **Evidence:** signed facts about a past deal. It shows what was done, not done or not confirmed. It does not show amounts or payment details. EEP records are the exception: they show face values.
- **Opinions:** signed views of one party about the other. Both parties can write one.

The Hub shows evidence and opinions side by side and never merges them into one number.

An opinion stays **sealed** (nobody else can read it) until both parties have written, or the writing window ends. Then each party sees both, and has 7 days to talk. An author can raise a rating in this time, but cannot lower it. Then the deal's **home exchange** publishes the opinions. The home exchange is the exchange where the deal's offering or want was found. The deal records it. A deal with no home exchange publishes no evidence and no opinions.

The reader sees three **sources** in three columns: records that the other party shows, answers from the reader's own contacts, and records published at an exchange.

A **slice** is one part of this sub-milestone, built and merged on its own. **EEP**, **exchange** and **authority** are defined in the change docs below and in [TERMINOLOGY.md](../../../TERMINOLOGY.md).

**Demo:** story 96, `crates/substrate/tests/e2e/demo/96-roym-evidence.spec.ts`. G1c built it for publishing an outcome. Later slices extend it with opinions and the three-source view.

## Change docs

Read them first. Each slice below names the change docs it builds part of.

| Change doc | Status | Built here |
| --- | --- | --- |
| [roym-reputation](../../changes/roym-reputation/change.md) | done (M08G). Every owner question is decided ([review](../../changes/roym-reputation/review.md), 0 open items). | `RP-1` to `RP-46`. This is the module doc for M08G. |
| [roym-value-exchange](../../changes/roym-value-exchange/change.md) (overview) | draft | `VX-37` to `VX-44`, `VX-51`, the opinion part of `VX-52`, `VX-53`; the reader's view for `VX-12` and `VX-55` |
| [roym-agreements](../../changes/roym-agreements/change.md) | done (M08C) | No new `AG-*` criterion. M08G extends its presentations and terms (open questions 6, 11, 14 and 15). |
| [roym-obligations](../../changes/roym-obligations/change.md) | done (M08E) | No new `OB-*` criterion. M08G shows EEP evidence: the `OB-23` and `OB-49` "no answer" levels and the `OB-27` total on a standing card. |
| [roym-exchange-membership](../../changes/roym-exchange-membership/change.md) | done (M08F) | No new `EM-*` criterion. M08G uses the home exchange, membership status and the forwarding rules. |
| [roym-extensions](../../changes/roym-extensions/change.md) | done (M08C) | `EX-9`: an opinion can point at one step record |
| [roym-multilingual](../../changes/roym-multilingual/change.md) | done (M08B) | `ML-26`: the opinion translation hook point |

[ADR-0032](../../../decisions/0032-disclosure-of-deal-evidence.md) (accepted) says what a party may show about a deal without the other party's consent.

Where the reputation change doc differs from the overview, its `## Deviations` section says so. The main differences:

- v1 has no consent step to show hidden fields.
- Evidence and opinions are separate records.
- Each party sends its opinion to the home exchange directly. No other exchange passes it on.
- "Not received" is a field of the evidence record. It does not reopen an EEP (obligations option C is rejected).

## 1. Shared parts

| # | Shared part | Used by | Built in |
| --- | --- | --- | --- |
| W1 | **Proof checks** in `roym_core`: pure functions for the proof of formation (both receipt halves), the writer's complete snapshot, the `not_received` rule and "no quote". | G1b, G2, G3 | G1a |
| W2 | **Window times** as a pure function: the opinion writing window and the resolution window, from stored receive times. | G2 | G1a |
| W3 | **Store at the home exchange:** records, exchange receipts, limits, retention, removal markers, credential labels. | G1c, G2, G4 | G1b |
| W4 | **Send queue** in the client half of `exchange`, with retries. | G2 | G1b |
| W5 | **Counterparty list** of a node: the other party of each formed agreement. | G3, and the standing card in G4 | The fix in section 4, then `formed_only` in G3 |
| W6 | **Forwarding code for more than one method.** Today it knows only `exchange.search`. | Forwarded reads | G4 |

**Component size limits.** Each slice that changes a `roym_*` crate reports the size of every Roym component for `wasm32-wasip2`, before and after, from one build folder. Each slice plan states its size stops.

- `exchange` is 2 813 438 bytes. The accepted limit was 2 816 120 bytes. On 2026-12-27 the owner set one new limit for G1b and G2: 3 800 000 bytes on the Linux build after G2, with a stop at 3 560 000 bytes after G1b (reputation doc, open question 6). On 2026-12-28 the owner raised both: 4 200 000 bytes after G2, with a stop at 3 800 000 bytes after G1b.
- The Hub main script stop is 112 640 bytes (`gzip -9`). The last value in M08F was 103 952.

**Parity runs need a fresh WASM build.** Every slice that changes a `roym_*` crate runs `mise run build:roym` before it trusts a parity run.

## 2. Facts checked in the code

Checked on `main` at `cc28e5b0`. The reputation doc checked its own facts at `1cb8ffe2`. Only documents changed after that commit, so those facts still hold. The ones that matter for the slices:

- There is no reputation code yet: no evidence or opinion records, and no wire methods for them.
- `deal.present` and `deal.verify-presentation` exist in `transaction`. No Hub screen calls them. `deal.present` adds any hidden field that the caller names.
- `transaction` does not depend on `profile` (`crates/roym_core/app/roym.toml`). G3 adds this edge.
- **Bug:** `transaction.counterparties` returns the owner's own DID for deals where the owner was the customer (`crates/roym_transaction/src/app/counterparties.rs`). It reads the `counterparty_did` field. It should use `owner_role_and_counterparty`. The "For you" ranking of M08F already uses this method (`crates/roym_web/ui/src/exchanges/personal_rank.ts`).
- `transaction.counterparties` also counts deals that never formed. It has no `formed_only` input.
- `MAX_HOPS` is 1 (`crates/roym_core/src/exchange.rs`). Forwarded searches take one shared permit (`take_forward_permit`, `crates/roym_exchange/src/app/forward_search.rs`).

## 3. Slices

Every slice is one PR that passes `mise run verify`, unless its text says two PRs. Sizes are S, M and L, as in M08A to M08E. They are first estimates, and each slice plan checks them.

### G0: Disclosure ADR and reputation change doc (docs only, M)

- ADR-0032 and the reputation module change doc.
- Demo: none (docs only).

Change docs: roym-reputation, roym-value-exchange.

**G0 result (2026-12-26):** done in [PR #460](https://github.com/syneroym/syneroym/pull/460), merged as `cc28e5b0`. ADR-0032 is accepted. Every owner question of the change doc is decided, and its review closed with 0 open items after 6 rounds.

### G1a: Record checks in `roym_core` (M)

- The visible `category` of a deal. One function computes it, and every path that builds terms calls it: enquiry quote, bid, demand quote, as-listed quote.
- A demand quote carries the home exchange of the deal that issued the EEP.
- Presentations can carry `commitment-failure` and `step` records.
- The proof checks (W1), the "not received" rule, the rule for who a failure counts against, the window times (W2), and a size test with 16 commitments.
- Criteria: `RP-3`; `RP-6` (presentation part); `RP-12`, `RP-14`, `RP-32`, `RP-45`.
- Needs: G0.
- Demo: the plan decides. `RP-45` adds a notice on the holder's screen.

Change docs: roym-reputation, roym-agreements, roym-obligations.

**G1a result (2026-12-27):** done in [PR #463](https://github.com/syneroym/syneroym/pull/463). `roym_core` has the proof checks, the "not received" rule, the failure rule and the window times. A deal carries a visible category. A demand quote carries the home exchange of the deal that issued the EEP, and the holder sees one line about it. A presentation carries failures and steps. `RP-3`, `RP-14`, `RP-32` and `RP-45` are met, and `RP-6` and `RP-12` in part. Nothing is published yet. Demo: story 81 shows the new line. The counterparty bug of section 2 was fixed before this slice, in [PR #461](https://github.com/syneroym/syneroym/pull/461).

### G1b: Evidence at the home exchange (L)

- The `evidence`, `response`, `withdrawal` and `exchange-receipt` records.
- The five wire methods and their checks. The exchange takes a record only when one party has, or had, a publication there.
- The limits, retention, `exchange.remove-signer` and removal markers (W3).
- Credential labels on records.
- The local methods, the client read methods with their check limit, and the send queue (W4).
- The `exchange` size stays under the limits of section 1.
- Two PRs: the server half, then the client half with `transaction`.
- Criteria: `RP-1`, `RP-4`, `RP-5`; `RP-6` (EEP records part); `RP-7` (service part); `RP-8` to `RP-11`, `RP-40` to `RP-42`.
- Needs: G1a.
- Demo: none expected. G1c shows it.

Change docs: roym-reputation, roym-value-exchange, roym-exchange-membership, roym-obligations.

**G1b result (2026-12-28):** done in [PR #464](https://github.com/syneroym/syneroym/pull/464) and [PR #465](https://github.com/syneroym/syneroym/pull/465). A party can publish, answer and withdraw evidence about a deal at its home exchange, and a reader's node checks it. No Hub screen shows it yet. `RP-6`, `RP-9`, `RP-11` and `RP-12` are met. `RP-4` and `RP-8` are met except the label words, which the Hub writes. `RP-1`, `RP-5`, `RP-10` and `RP-40` to `RP-42` are met for evidence; their opinion and Hub parts come later. `RP-7` is met in its service part. Demo: none, because there is no screen yet.

### G1c: Evidence in the Hub (M)

- The "Publish the outcome" form, with "I did not receive this" checkboxes.
- Responses and withdrawals, and labels on records.
- The notice before Accept about the home exchange. It names the exchange where opinions will be paired and who runs it.
- Forward actions to a third person send no hidden fields and no quote.
- The plan decides the demo story.
- Criteria: `RP-2`, `RP-7` (Hub part), `RP-13`, `RP-44`.
- Needs: G1b.

Change docs: roym-reputation, roym-value-exchange, roym-exchange-membership.

**G1c result (2026-12-29):** done in [PR #467](https://github.com/syneroym/syneroym/pull/467) and [PR #468](https://github.com/syneroym/syneroym/pull/468). Before a person accepts a deal, the Hub says where opinions about it will be published and who runs that exchange. A deal agreed as listed needs the exchange where the offering was found. From the deal, a person publishes how it ended, answers the other party's record and takes their own record back. They see where each send stands, and every record that the home exchange holds about the other party. Each line about a commitment names who signed it. `RP-13` is met. `RP-4` and `RP-8` are now met with their label words. `RP-7` and `RP-10` are met for evidence. `RP-44` is met except the warning before writing an opinion (G2). `RP-2` is met for the forward actions; the screen that shows a deal to a third person is not built (G4). Demo: story 96.

### G2: Opinions (L)

- The `opinion`, `final-proof` and `opinion-state-request` records.
- `exchange.write-opinion`, `.report-final` and `.opinion-state`, the automatic final proof, the windows and the state table.
- The Hub screens to write, reveal and revise, and the opinion translation hook point.
- An opinion can point at one step record.
- Criteria: `RP-15` to `RP-22`, `RP-35`, `RP-37` to `RP-39`, `RP-43`, `RP-46`. The task line for G2 in the change doc does not list `RP-46`. It belongs here, with `report-final`.
- Needs: G1b.
- Demo: extend the G1c story.

Change docs: roym-reputation, roym-value-exchange, roym-extensions, roym-multilingual.

**G2 result (2026-12-30):** done in two PRs, [PR #469](https://github.com/syneroym/syneroym/pull/469) (node) and [PR #470](https://github.com/syneroym/syneroym/pull/470) (Hub and story). Both parties of a deal can write an opinion at its home exchange. The exchange keeps it closed, opens it to the two parties, and then publishes it. `RP-15` to `RP-20`, `RP-22`, `RP-35`, `RP-37` to `RP-39`, `RP-43`, `RP-46` and `EX-9` are met, and so are the opinion parts of the earlier rows and the opinion hook point of `ML-26`. `RP-21` is met except showing a kept opinion (G3). The Hub cannot name a work step in an opinion. Demo: story 96. It stops after a change in the open time, because publication needs 7 real days; tests with a given time show it.

### G3: Contact questions (M)

- A person asks their contacts about a party, one level, over Conversation. The question names the party only by a salted hash.
- The question and answer cards, the `transaction` to `profile` edge, `counterparties { formed_only }`, the limits and the `answer_contacts` setting.
- The "Ask my contacts" button is part of the view that G4 builds. The G3 plan decides where the Hub asks and shows answers until then.
- Criteria: `RP-23` to `RP-25`, `RP-36`.
- Needs: G1a, G2, and the counterparty fix merged.

Change docs: roym-reputation, roym-value-exchange.

**G3 result (2026-12-31):** a person asks their contacts about the other party of an offer, and each contact chooses what to show: deals of their own, and their own opinions that are public or belong to a deal with no home exchange. The asker's node checks every record. `RP-23`, `RP-24`, `RP-25` and `RP-36` are met. So are `RP-21`, `VX-42` and `VX-53`, because a kept opinion can now be shown. Done in [PR #471](https://github.com/syneroym/syneroym/pull/471). The limit of `transaction` went to 4 400 000 bytes (owner). Nobody can ask before they send an offer; that is for G4. Demo: story 97.

### G4: Three-source view, forwarded reads and close-out (L, one PR)

The owner chose one PR on 2026-12-31. Part 1 gets a code review and its fixes on the branch before part 2 starts, and part 2 is built in a new session.

Part 1:

- The standing card.
- A person sends their own records and standing card in the direct chat. A reader can check what they receive.
- The three-source view and the reader's labels (closed group, fake identities, weak signals).

Part 2:

- Forwarded reads of evidence and opinions to friend exchanges. Each friend's part gives its own totals (W6).
- Close-out: every `RP-*` row names its test, the demo story, the living docs, the traceability matrix, AGENTS.md and the rewrite of the reputation design note.

Criteria: `RP-26` to `RP-31`, `RP-33`, `RP-34`. Needs: G1a to G3.

Change docs: roym-reputation, roym-value-exchange, roym-obligations, roym-agreements, roym-exchange-membership.

**G4 result (2027-01-01):** a person shows a deal of their own or a card of numbers in a direct chat, and opens one view of another person: what that person showed, what contacts showed and what exchanges list, with labels and no score. Each exchange that the view reads also asks its friend exchanges, one hop, and the reader's node checks each friend's records against that friend. Both parts are in [PR #476](https://github.com/syneroym/syneroym/pull/476). `RP-26` to `RP-31`, `RP-33` and `RP-34` are met. So are `RP-2`, `VX-41` and `VX-51`. The limits went to 4 500 000 bytes for `transaction` and 4 400 000 for `exchange` (owner). The reputation change doc is done. What moved later is in the [deferred backlog](../../deferred-backlog.md). Demo: stories 96 and 97.

## 4. Order and parallel work

```text
G0 ─▶ G1a ─▶ G1b ─▶ G1c ─▶ G2 ─▶ G3 ─▶ G4
                        counterparty fix ─▶ G3
```

- Slices run one at a time, in this order. G1c and G2 both change `transaction`, `exchange` and the Hub.
- **The counterparty fix** is a small code change of its own, not a slice. It fixes the bug in section 2. It can merge at any time before G3. The reputation doc asks for it.
- M08H (EEP transfer) comes after this sub-milestone, because a stranger must be able to judge an issuer.

## 5. Questions for the owner

None of them blocks the G1a plan.

1. **Who makes the counterparty fix, and when?** Recommendation: its own small PR now. The bug also affects the "For you" ranking today, not only G3.
2. **The backlog row on failure and cancel times** targets M08G. It waits for a screen that compares failure times. The reputation design compares none. Recommendation: G4's close-out moves the row to TBD.

## 6. Deferred-backlog rows for M08G

| Row | What M08G does |
| --- | --- |
| The wanter's node does not refuse a bid that names another home exchange; it shows a notice | G1c. The owner decided to keep the notice, with no stronger rule. The notice names the exchange and its owner (`RP-44`). |
| Translation hook point for opinions | G2. |
| No Hub screen shows a deal to a third party | G4 part 1. |
| `docs/reputation-design-note.md` still says provider and consumer | G4 close-out rewrites the note. |
| Times of failure and cancel events can differ between the two nodes | Not planned. The row moved to TBD at the G4 close-out. |
| More demo stories | Story 96, built in G1c. |

## 7. Not in this plan

Each of these has a backlog row or is a stated non-goal of the reputation doc:

- A grant to show hidden fields.
- Proof that a participant shows its whole history.
- Inverse-frequency weighting of counterparties, sampling, and context-scoped reviewer keys.
- SynOrg advisories from evidence bundles.
- Contact questions beyond one level.
- The issuer's price history around redemptions.
- Mailbox receipts and deposit proofs in evidence.
- Publishing evidence without a deal, for an EEP holder that got the EEP by a split (M08H).
- Checking key revocations at the exchange.
- Rules for the content of opinions.
- Reinstating an EEP because of a disputed delivery.
- EEP transfer (M08H).

Never: one merged score.

## 8. Close-out

*Audit of 2027-01-01, on `main` at `60b4d1ef`.*

Every slice (G0 to G4) is merged, and every review file has 0 open items. The audit found no criterion unmet and no code gap. It checked that every test file and test name in the `RP-*` table exists. It read the code that decides the main rules: the record checks, the time windows, "not received", the limits, opinions, final proofs, passed-on reads and the reader's labels. It did not read the code behind every row; for the others it relied on the named tests. It ran the tests of `roym-core`, `roym-exchange`, `roym-transaction`, `roym-obligation` and `roym-federated-query` (2 245 passed) and of the Hub (1 693 passed). It did not run the parity, two-node and browser tests again; for those it relies on CI (see [status.md](status.md)).

| Change doc | Criteria that M08G owns | Result | Doc status |
| --- | --- | --- | --- |
| [roym-reputation](../../changes/roym-reputation/change.md) | `RP-1` to `RP-46` | all met | `done` |
| [roym-value-exchange](../../changes/roym-value-exchange/change.md) | `VX-37` to `VX-44`, `VX-51`, the opinion part of `VX-52`, `VX-53`; the reader's view for `VX-12` and `VX-55` | all met | `draft`: M08H and analytics are open |
| [roym-obligations](../../changes/roym-obligations/change.md) | none new; the reader's view for `OB-23`, `OB-27` and `OB-49` | shown (`RP-26`, `RP-33`) | `done` |
| [roym-agreements](../../changes/roym-agreements/change.md) | none new; open questions 6, 11, 14 and 15 | all four answered | `done` |
| [roym-exchange-membership](../../changes/roym-exchange-membership/change.md) | none new | its M08G deviations are recorded | `done` |
| [roym-extensions](../../changes/roym-extensions/change.md) | `EX-9` | met through `RP-16` | `done` |
| [roym-multilingual](../../changes/roym-multilingual/change.md) | `ML-26`, opinion display | met | `done` |

The audit corrected stale text:

- **Living docs:** the number and names of the `exchange` wire methods, the calls that take no hourly slot, the limit of 50 000 opinions, the words of the ratings, the home exchange of a demand quote, the service table of the integrated spec, and two statements about the order of search results.
- **Change docs:** option C of `VX-17` is rejected, and the open questions that waited for M08G have their answers.

Moved to later milestones, or open in [deferred-backlog.md](../../deferred-backlog.md):

- **M08H:** evidence from an EEP holder who has no deal with the issuer.
- **TBD:** the other items of section 7.

These commits came after the last code review, so no reviewer has seen them: `348e851d`, `1daf34cd` and `dcc7c9c6` of G3, and `0dc17a2e` of G4, which changes imports in four source files.
