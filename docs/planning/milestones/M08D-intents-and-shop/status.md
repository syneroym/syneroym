# M08D status

*Reader: developers who build this sub-milestone.*

The plan and the slice order are in [task.md](task.md). This file records what is done, with evidence, and which tool did each step of each slice.

**Step** is one of: Not started, Plan written, Plan reviewed, Implemented, Code reviewed, Fixes done, Merged. "—" means the step has not happened yet.

| Slice | Step | Plan by | Plan review by | Implemented by | Code review by | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| D0 | Fixes done | no plan (docs only) | no plan (docs only) | Claude Opus 5.5 | Claude Sonnet 5.5 | [roym-intents change doc](../../changes/roym-intents/change.md) written; owner answered its 8 questions (2026-11-30). Review round 1 (2026-11-30): [intents review](../../changes/roym-intents/review.md) has 17 open (1 blocker, 7 major, 9 minor); [shop review](../../changes/roym-shop/review.md) has 8 open (0 blocker, 5 major, 3 minor). Fix round 1 (2026-11-30, Claude Opus 5.5, `7001cd33`): all 25 fixed, 6 with a push-back on part of the fix; 0 open. The owner answered the shop doc's question 4 (2026-11-30): `directory` makes the outbound shop call. Confirm round 1 (2026-11-30, Claude Sonnet 5.5): P1 to P25 confirmed fixed, 6 push-backs accepted; 2 new open: [P26](../../changes/roym-intents/review.md) (major) and [P27](../../changes/roym-shop/review.md) (minor). Fix round 2 (2026-11-30, Claude Opus 5.5, `72f63ed6`): P26 fixed, P27 fixed with a push-back, and P28 (major, found in the fix: the Hub's 1 MiB route cap) fixed. 0 open. Confirm round 2 (2026-11-30, Claude Sonnet 5.5): P26 to P28 confirmed fixed; 1 new open: [P29](../../changes/roym-shop/review.md) (minor, the directory browse answer has no cap under the Hub route's 1 MiB). Intents review: 0 open. Shop review: 1 open. Fix round 3 (2026-11-30, Claude Sonnet 5.5): P29 fixed in the shop doc (768 KiB cap on a directory browse answer). 0 open. Next: a confirm round of P29 by a different tool, then the D1 plan. |
| D1 | Plan reviewed | Claude Opus 5.5 (Claude Code) | Claude Sonnet 5.5 | — | — | [slice-d1-implementation-plan.md](slice-d1-implementation-plan.md) written 2026-11-30 on the D0 branch (PR #406). It proposes two PRs: D1a (names only, branch `feat/m08d-d1a-intent-names`) and D1b (the record, branch `feat/m08d-d1b-intent-record`). Four owner questions are open (section 2.1). Five deviations written in the [intents doc](../../changes/roym-intents/change.md#deviations). Plan review round 1 (2026-11-30, Claude Sonnet 5.5): [slice-d1-review.md](slice-d1-review.md) has 19 open (0 blocker, 3 major, 16 minor). The 3 majors: P1 (B1 and B2 do not build apart), P2 (no step ports the `payment` fixtures; wrong e2e files in B9), P3 (an expired want cannot be withdrawn). Fix round 1 (2026-11-30, Claude Opus 5.5): all 19 fixed in the plan; 0 open. The D1b steps are re-cut (B1 is one `roym_core` build unit; new B5 ports the cross-crate fixtures). P6, P13 and P17 became owner questions Q5 to Q7, so seven owner questions are open. Four more deviations written in the [intents doc](../../changes/roym-intents/change.md#deviations). Next: a confirm round by a different tool, and the owner's answers to Q1 to Q7. |
| D2 | Not started | — | — | — | — | — |
| D3a | Not started | — | — | — | — | — |
| D3b | Not started | — | — | — | — | — |
| D4 | Not started | — | — | — | — | — |
| D5 | Not started | — | — | — | — | — |

**Milestone start (2026-11-30, Claude Opus 5.5):** `task.md` refreshed against `main` at `b953571e`, and this file created. The owner answered the six questions of [task.md](task.md), section 6, on 2026-11-30 (all recommendations accepted).
