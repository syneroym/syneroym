# M08G status

*Reader: developers who build this sub-milestone.*

The plan and the slice order are in [task.md](task.md). This file records what is done, with evidence, and which tool did each step of each slice.

**Step** is one of: Not started, Plan written, Plan reviewed, Implemented, Code reviewed, Fixes done, Merged. "—" means the step has not happened yet.

G0 has no separate implementation plan. The [reputation change doc](../../changes/roym-reputation/change.md) and [ADR-0032](../../../decisions/0032-disclosure-of-deal-evidence.md) stand in for it. Their review is in the change doc's [review.md](../../changes/roym-reputation/review.md). G0 has no code, so it has no implementation or code review step.

| Slice | Step | Plan by | Plan review by | Implemented by | Code review by | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| G0 | Merged | Claude Opus 5.5 (Claude Code) | Claude Opus 5.6 (Claude Code), round 1; Claude Sonnet 5.6 (Claude Code), rounds 2 to 6 | — | — | ADR-0032 accepted. Every owner question of the change doc is decided. [Review](../../changes/roym-reputation/review.md): 6 rounds, 0 open. Merged in [PR #460](https://github.com/syneroym/syneroym/pull/460) (`cc28e5b0`), 2026-12-26 |
| G1a | Merged | Claude Opus 5.6 (Claude Code) | Claude Sonnet 5.6 (Claude Code), rounds 1 and 2 | Claude Sonnet 5.6 (Claude Code) | Claude Sonnet 5.6 (Claude Code), round 1; Claude Opus 5.6 (Claude Code), rounds 2 and 3 | [PR #463](https://github.com/syneroym/syneroym/pull/463). [Plan](slice-g1a-implementation-plan.md), base `main` at `5408b5e4`; its section 2.1 has the three owner answers. [Review](slice-g1a-review.md): plan P1 to P5 and code R1 to R7, 0 open. CI passed on `a7211d25` ([run](https://github.com/syneroym/syneroym/actions/runs/52058682548)), 2026-12-27: 6 977 Rust tests (one passed on its second try), 1 183 Hub tests, 86 and 4 Playwright tests, 25 demo tests. The `outbound-calls` gate, which CI does not run, passed locally. Sizes in bytes, `main` and the branch built in one folder: `transaction` 3 469 647 to 3 573 627 (+3.0%, stop 5%), `obligation` 2 134 383 to 2 138 527 (+0.2%, stop 2%), `catalog` +80, the other seven components +0; Hub main script 104 782 gzip (stop 112 640). The branch also fixes flaky tests that made CI red. |
| G1b | Merged | Claude Opus 5.6 (Claude Code) | Claude Sonnet 5.6 (Claude Code), round 1 | Claude Sonnet 5.6 (Claude Code) | Claude Opus 5.6 (Claude Code), rounds 1 and 2 | [PR #464](https://github.com/syneroym/syneroym/pull/464) (`c8b8ea47`) and [PR #465](https://github.com/syneroym/syneroym/pull/465) (`2865caab`), 2026-12-28. [Plan](slice-g1b-implementation-plan.md), base `main` at `d4a3a165`; section 2.1 has the six owner answers. [Review](slice-g1b-review.md): plan P1 to P18 and code R1 to R17, 0 open. CI passed on `a22653cb` ([run](https://github.com/syneroym/syneroym/actions/runs/52243100296)): 7 128 Rust tests (one passed on its second try), 86 and 4 Playwright tests, 25 demo tests; 1 183 Hub tests passed locally. The close-out changed four import lines after that run. Sizes are in section 7.4 of the plan: `exchange` 3 787 257 bytes, local build (stop 3 800 000, Linux not measured). The worst read, 7 records with 399 signatures, needs about 3.0 billion instructions, about 30% of the limit of one WASM call. |
| G1c | Plan reviewed | Claude Opus 5.6 (Claude Code) | Claude Sonnet 5.6 (Claude Code), rounds 1 and 2 | — | — | [Plan](slice-g1c-implementation-plan.md), base `main` at `15951cea`. Its section 2.1 has the six owner answers. [Review](slice-g1c-review.md): plan P1 to P17 after 2 rounds, all fixed, 0 open. |
| G2 | Not started | — | — | — | — | — |
| G3 | Not started | — | — | — | — | — |
| G4 | Not started | — | — | — | — | — |
