# M08D status

*Reader: developers who build this sub-milestone.*

The plan and the slice order are in [task.md](task.md). This file records what is done, with evidence, and which tool did each step of each slice.

**Step** is one of: Not started, Plan written, Plan reviewed, Implemented, Code reviewed, Fixes done, Merged. "—" means the step has not happened yet.

| Slice | Step | Plan by | Plan review by | Implemented by | Code review by | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| D0 | Fixes done | no plan (docs only) | no plan (docs only) | Claude Opus 5.5 | Claude Sonnet 5.5 | [roym-intents change doc](../../changes/roym-intents/change.md) written; owner answered its 8 questions (2026-11-30). Review round 1 (2026-11-30): [intents review](../../changes/roym-intents/review.md) has 17 open (1 blocker, 7 major, 9 minor); [shop review](../../changes/roym-shop/review.md) has 8 open (0 blocker, 5 major, 3 minor). Fix round 1 (2026-11-30, Claude Opus 5.5, `7001cd33`): all 25 fixed, 6 with a push-back on part of the fix; 0 open. The owner answered the shop doc's question 4 (2026-11-30): `directory` makes the outbound shop call. Confirm round 1 (2026-11-30, Claude Sonnet 5.5): P1 to P25 confirmed fixed, 6 push-backs accepted; 2 new open: [P26](../../changes/roym-intents/review.md) (major) and [P27](../../changes/roym-shop/review.md) (minor). Fix round 2 (2026-11-30, Claude Opus 5.5, `72f63ed6`): P26 fixed, P27 fixed with a push-back, and P28 (major, found in the fix: the Hub's 1 MiB route cap) fixed. 0 open. Confirm round 2 (2026-11-30, Claude Sonnet 5.5): P26 to P28 confirmed fixed; 1 new open: [P29](../../changes/roym-shop/review.md) (minor, the directory browse answer has no cap under the Hub route's 1 MiB). Intents review: 0 open. Shop review: 1 open. Fix round 3 (2026-11-30, Claude Sonnet 5.5): P29 fixed in the shop doc (768 KiB cap on a directory browse answer). 0 open. Next: a confirm round of P29 by a different tool, then the D1 plan. |
| D1 | Fixes done | Claude Opus 5.5 (Claude Code) | Claude Sonnet 5.5 | DeepSeek V4.1 Flash (D1a) | Claude Opus 5.5 (Claude Code, D1a) | D1a on `feat/m08d-d1a-intent-names` ([PR #407](https://github.com/syneroym/syneroym/pull/407), draft): two commits (Rust names with the wire held still, then the wire and stored names); the guard and the golden terms. Tests: 1,619 Roym + `roymctl` Rust tests, 175 substrate Roym tests, 809 Hub tests, Playwright 83 + 4 multihop + 11 demo. Sizes in [task.md](task.md) section 1. Code review round 1 of D1a (2026-12-01, Claude Opus 5.5, at `eaed4242`): [slice-d1-review.md](slice-d1-review.md) had **10 open** (0 blocker, 2 major, 8 minor). Fix round 1 (2026-12-01, DeepSeek V4.1 Flash, `d29d46eb` to `af96a8ea`): all 10 fixed, 0 open. The platform files are back to `main`; the core guard reads typed samples; the wire scanner skips char and raw strings; the Hub guard covers `from-listing` and `.listings`. Tests after the fix: 1,278 Rust tests in `roym_core`, `roym_catalog`, `roym_transaction` and `roym_web`, 175 substrate Roym tests, 809 Hub tests. Sizes from the merge base: 0, −4, −134, −90, −196, −1 and 0 bytes. D1b is not started. |
| D2 | Not started | — | — | — | — | — |
| D3a | Not started | — | — | — | — | — |
| D3b | Not started | — | — | — | — | — |
| D4 | Not started | — | — | — | — | — |
| D5 | Not started | — | — | — | — | — |

**Milestone start (2026-11-30, Claude Opus 5.5):** `task.md` refreshed against `main` at `b953571e`, and this file created. The owner answered the six questions of [task.md](task.md), section 6, on 2026-11-30 (all recommendations accepted).
