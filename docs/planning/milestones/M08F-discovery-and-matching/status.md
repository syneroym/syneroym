# M08F status

*Reader: developers who build this sub-milestone.*

The plan and the slice order are in [task.md](task.md). This file records what is done, with evidence, and which tool did each step of each slice.

**Step** is one of: Not started, Plan written, Plan reviewed, Implemented, Code reviewed, Fixes done, Merged. "—" means the step has not happened yet.

F0 has no separate implementation plan. The [exchange and membership change doc](../../changes/roym-exchange-membership/change.md) stands in for it, and its review goes into [slice-f0-review.md](slice-f0-review.md).

| Slice | Step | Plan by | Plan review by | Implemented by | Code review by | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| F0 | Merged | Claude Opus 5.5 (Claude Code) | Claude Opus 5.5 (Claude Code) | — | — | [Change doc](../../changes/roym-exchange-membership/change.md) written 2026-12-16 on `docs/exchange-membership-change-doc`. The owner decided all 19 open questions on 2026-12-16. [Review](slice-f0-review.md) round 1, 2026-12-16: 1 blocker, 10 major, 11 minor; all 22 fixed in `f8b965ac` (P6, P14, P15 with small changes to the fix). The owner changed question 17 to `MAX_HOPS` 1. Merged in [PR #437](https://github.com/syneroym/syneroym/pull/437) (`263142aa`), with the review fixes; the owner confirmed the row on 2026-12-16. |
| F1a | Code reviewed | Claude Opus 5.5 (Claude Code) | Claude Sonnet 5.5 (Claude Code) | DeepSeek v4.1 Flash (OpenCode) | Claude Opus 5.5 (Claude Code) | [Plan](slice-f1a-implementation-plan.md) written 2026-12-16 on `feat/m08f-f1a-split-directory`, base `263142aa`. Five owner questions (Q1 to Q5), answered by the owner on 2026-12-16: Q2 to Q5 as recommended (D-EM-1 to D-EM-4 in the change doc); Q1 two PRs: parts 1 and 2 in PR 439, part 3 in a second PR. [Review](slice-f1a-review.md) round 1, 2026-12-16: 0 blockers, 7 major, 7 minor; 14 open. All 14 fixed in `8c06511e` by Claude Opus 5.5 (Claude Code), 2026-12-16; P1, P2 and P4 add D-EM-5 to D-EM-7 to the change doc. Round 2, 2026-12-16 (Claude Sonnet 5.5): all 14 confirmed fixed; 2 new minor (P15, P16); 2 open.  Both fixed in `b6b43231` by Claude Opus 5.5 (Claude Code), 2026-12-16. Part 1 (S0 to S6: one query, trusted authorities) implemented by DeepSeek v4.1 Flash (OpenCode) on 2026-12-16 in commits `7f86349d..ce2fcf6f`. Evidence: `method_contract` 187 passed; `dual_build_parity` 365 passed (1 skipped measurement) in a 552-test web run; `syneroym-roym-core`/`federated-query`/`directory`/`roymctl` 1230 passed; substrate `roym_trust_e2e`, `roym_directory_e2e`, `roym_browse_e2e` 7 passed; Hub UI 1074 passed; clippy clean, fmt clean, file-length/module-layout/lint-suppression/duplication (6.55%)/planning-ref gates pass. Draft PR: [#439](https://github.com/syneroym/syneroym/pull/439). [Code review](slice-f1a-review.md) round 1 of part 1 at `4743cf31`, 2026-12-16 (Claude Opus 5.5): CI green; 0 blockers, 3 major, 9 minor (R1 to R12); 12 open. Round-1 fixes by DeepSeek v4.1 Flash (OpenCode), 2026-12-16: all 12 fixed in `f1ada8eb`, `bf9c94cb`, `841d0fed`, `71a251f0`, `9894cbfa`; proofs recorded in each item. Evidence: `roym-core`/`federated-query`/`directory`/`roymctl` 1234 passed; `method_contract` 187 passed; `dual_build_parity` 366 passed (1 skipped measurement); Hub UI 1083 passed; substrate `roym_trust_e2e` 1 passed and `roym_directory_e2e`/`roym_browse_e2e` 6 passed; Playwright `roym-trust.spec.ts` 7 passed; clippy `-D warnings`, nightly fmt, file-length, module-layout, lint-suppression, duplication (6.54%) and planning-ref gates pass. Step: Fixes done. |
| F1b | Not started | — | — | — | — | — |
| F2 | Not started | — | — | — | — | — |
| F3 | Not started | — | — | — | — | — |
| F4 | Not started | — | — | — | — | — |
| F5 | Not started | — | — | — | — | — |
