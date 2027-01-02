# M08H status

*Reader: developers who build this sub-milestone.*

The plan and the slice order are in [task.md](task.md). This file records what is done, with evidence, and which tool did each step of each slice.

**Step** is one of: Not started, Plan written, Plan reviewed, Implemented, Code reviewed, Fixes done, Merged. "—" means the step has not happened yet.

H0 has no separate implementation plan. The section "Transfer to another person (M08H)" of the [obligations change doc](../../changes/roym-obligations/change.md) stands in for it. Its review is in the change doc's [review.md](../../changes/roym-obligations/review.md), rounds 10 to 13. H0 has no code, so it has no implementation or code review step.

| Slice | Step | Plan by | Plan review by | Implemented by | Code review by | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| H0 | Merged | Claude Opus 5.6 (Claude Code) | Claude Sonnet 5.6 (Claude Code), rounds 10 to 13 | — | — | The owner decided open questions 24 to 37. [Review](../../changes/roym-obligations/review.md): P49 to P81, 0 open. Merged in [PR #479](https://github.com/syneroym/syneroym/pull/479) (`532e30b0`), 2027-01-01 |
| H1 | Code reviewed | Claude Opus 5.6 (Claude Code) | Claude Sonnet 5.6 (Claude Code), rounds 1 to 4 | DeepSeek V4.1 Flash, 2027-01-01 | Claude Opus 5.6 (Claude Code), rounds 1 and 2 | [Plan](slice-h1-implementation-plan.md), for both pull requests. Owner decided Q1 to Q5 on 2027-01-01 (section 2.1; no new answers). [Review](slice-h1-review.md) round 4: P1 to P9, 0 open, all confirmed. PR 1: [PR #481](https://github.com/syneroym/syneroym/pull/481) — code, parity `crates/roym_web/tests/dual_build_parity/reissue.rs`, real node `crates/substrate/tests/roym_eep_reissue_e2e.rs`, ADR-0033. `obligation` is 2 910 737 bytes, over the 2 600 000 stop; the owner must decide the limit before merge.  Code review round 1 (2027-01-02, `c8d620fc`): 27 open (2 blockers, 12 major, 13 minor), R1 to R27. Fixes done in `5e606b53` and docs `81dea2fe`: the author marked 26 fixed and R3 rejected (round 2 found R3 fixed too); R13 measured `obligation` at 2 875 612 bytes (still over the 2 600 000 stop, owner decision pending). Tests: roym-core 1114 passed, roym-obligation 180 passed, parity reissue and obligation passed, real-node reissue e2e passed; clippy, fmt, file-lengths, duplication and change-docs pass. Code review round 2 (2027-01-02, `5c969dae`): **7 open** (0 blockers, 3 major, 4 minor): R13 (owner decision on the size, 2 954 883 bytes in the main checkout), R22, R28 to R32. CI for `5c969dae` was not finished at the time of the review. |
| H2 | Not started | — | — | — | — | — |
| H3 | Not started | — | — | — | — | — |

H1 is one slice with two pull requests. Its row names both when they exist.
