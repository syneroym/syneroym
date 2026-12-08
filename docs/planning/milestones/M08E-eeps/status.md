# M08E status

*Reader: developers who build this sub-milestone.*

The plan and the slice order are in [task.md](task.md). This file records what is done, with evidence, and which tool did each step of each slice.

**Step** is one of: Not started, Plan written, Plan reviewed, Implemented, Code reviewed, Fixes done, Merged. "—" means the step has not happened yet.

| Slice | Step | Plan by | Plan review by | Implemented by | Code review by | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| E0 | Merged | Claude Opus 5.5 (Claude Code) | Claude Sonnet 5.5 (Claude Code) | DeepSeek V4.1 Flash | Claude Opus 5.5 (Claude Code) | [Plan](slice-e0-implementation-plan.md) written 2026-12-07 on `docs/m08e-e0-obligations-refresh`; the owner accepted every recommendation (Q1 to Q3 (a)) on 2026-12-07. [Plan review round 1](slice-e0-review.md) (2026-12-07): 0 blocker, 2 major, 10 minor; all 12 closed in the plan by Claude Opus 5.5 on 2026-12-07. [Round 2](slice-e0-review.md) (2026-12-07): the 12 fixes verified; 3 minor new (P13 to P15), all closed in the plan on 2026-12-07. Docs, plus one `Cargo.lock` commit (`serde_json` for RUSTSEC-2026-0649). The [obligations change doc](../../changes/roym-obligations/change.md) draft exists from before this milestone: written by Claude Opus 5.5 and reviewed by Claude Sonnet 5.5 in 8 rounds, P1 to P48 closed ([review.md](../../changes/roym-obligations/review.md)), merged in [PR #385](https://github.com/syneroym/syneroym/pull/385). E0 is its refresh: the names M08D changed and the open questions in [task.md](task.md), section 6. Implemented by DeepSeek V4.1 Flash in 9 commits, `9ae9c6d4` to `e9473bea` (one per step). The plan's checks pass: the renamed-code grep and the bare-slice grep print nothing, `grep listing` prints only OQ 9's history sentence and the IN-1 fact row, all 22 open questions have a decision line, and the Tasks list names the same OB rows as [task.md](task.md) section 3. `mise run verify`: all 16 gates pass; nextest 5973 tests run, 5973 passed (6 skipped); doctests 3 passed; Playwright 17 passed. [PR #421](https://github.com/syneroym/syneroym/pull/421). The E0 map is the last section of the change doc's [review.md](../../changes/roym-obligations/review.md). [Code review round 1](slice-e0-review.md) (Claude Opus 5.5, 2026-12-07, at `76a1e2dc`, CI green): 0 blocker, 1 major, 6 minor (R1 to R7); all 7 fixed by DeepSeek V4.1 Flash on 2026-12-08, in `02cf1f0` (the lock keeps `main`'s `syn` 3.0.10 and changes only `serde_json`), `6812232` (the demand text, the `eep` heading, the envelope bound and the Hub label quotes) and `dad8ea5` (the confirm-round record). Checks: `cargo xtask check-change-docs`, `check-file-lengths` and `check-duplication`, nightly `fmt --check`, `cargo audit`, `cargo metadata --locked` and `cargo check -p syneroym-coordinator-iroh` pass. Proof for the broken link: the anchor script fails on the old bold paragraph (exit 1) and passes on the new heading (52 anchors, exit 0). [Fixes confirmed](slice-e0-review.md) by Claude Opus 5.5 on 2026-12-08 at `0fbddb15`: R1 to R7 fixed as written, no new item; **0 open**. The confirm record is `5c89e2fa` (2026-12-08). Merged in [PR #421](https://github.com/syneroym/syneroym/pull/421) as `5f652a78` on 2026-12-08. Main CI for the merge commit: [run 47969208430](https://github.com/syneroym/syneroym/actions/runs/47969208430). Main test counts: nextest 5973 run, 5973 passed (6 skipped); doctests 3 passed; Playwright 17 passed. |
| E1 | Not started | — | — | — | — | — |
| E2a | Not started | — | — | — | — | — |
| E2b | Not started | — | — | — | — | — |
| E3 | Not started | — | — | — | — | — |
| E4a | Not started | — | — | — | — | — |
| E4b | Not started | — | — | — | — | — |
| E4c | Not started | — | — | — | — | — |
| E5 | Not started | — | — | — | — | — |

**Milestone start (2026-12-07, Claude Opus 5.5):** `task.md` refreshed against `main` at `02b2f449`, and this file created. The owner answered the four questions of [task.md](task.md), section 6, on 2026-12-07 (all recommendations accepted).
