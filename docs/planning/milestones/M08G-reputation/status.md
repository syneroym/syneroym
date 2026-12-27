# M08G status

*Reader: developers who build this sub-milestone.*

The plan and the slice order are in [task.md](task.md). This file records what is done, with evidence, and which tool did each step of each slice.

**Step** is one of: Not started, Plan written, Plan reviewed, Implemented, Code reviewed, Fixes done, Merged. "—" means the step has not happened yet.

G0 has no separate implementation plan. The [reputation change doc](../../changes/roym-reputation/change.md) and [ADR-0032](../../../decisions/0032-disclosure-of-deal-evidence.md) stand in for it. Their review is in the change doc's [review.md](../../changes/roym-reputation/review.md). G0 has no code, so it has no implementation or code review step.

| Slice | Step | Plan by | Plan review by | Implemented by | Code review by | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| G0 | Merged | Claude Opus 5.5 (Claude Code) | Claude Opus 5.6 (Claude Code), round 1; Claude Sonnet 5.6 (Claude Code), rounds 2 to 6 | — | — | ADR-0032 accepted. Every owner question of the change doc is decided. [Review](../../changes/roym-reputation/review.md): 6 rounds, 0 open. Merged in [PR #460](https://github.com/syneroym/syneroym/pull/460) (`cc28e5b0`), 2026-12-26 |
| G1a | Fixes done | Claude Opus 5.6 (Claude Code) | Claude Sonnet 5.6 (Claude Code), rounds 1 and 2 | Claude Sonnet 5.6 (Claude Code) | Claude Sonnet 5.6 (Claude Code), round 1; Claude Opus 5.6 (Claude Code), round 2 | [Plan](slice-g1a-implementation-plan.md) written 2026-12-26 on `feat/m08g-g1a-record-checks`, base `main` at `5408b5e4`. Three owner answers recorded 2026-12-26, each as recommended: Q1 (a), Q2 (a) (changes RP-12), Q3 (a). Plan review round 1: 0 blockers, 2 major, 1 minor; all 3 fixed in `bd518391`. Round 2 checked the 3 fixes: 0 blockers, 0 major, 2 new minor, both fixed in `ec7beafe` ([review](slice-g1a-review.md)). Implemented 2026-12-26, draft [PR #463](https://github.com/syneroym/syneroym/pull/463). `syneroym-roym-{core,transaction,obligation,web}`: 2200 passed, 1 skipped (an ignored timing measurement). `roym_eep_demand_e2e`: 4 passed. Hub: 1182 tests passed. `mise run demo`: 25 passed. Sizes against `ffe04009`, in bytes: `transaction` 3 464 510 (+100 685, +3.0%, stop 5%), `obligation` 2 080 264 (+4 044, stop 2%), `catalog` 1 632 285 (+73), the other seven components +0, Hub main script 104 655 gzip (+489, stop 112 640). `mise run verify` was not run here; CI runs the full suite. Code review round 1: 0 blockers, 0 major, 4 minor; all 4 fixed 2026-12-27 by Claude Sonnet 5.6 (Claude Code) ([review](slice-g1a-review.md)). After the fixes: the four Roym crates 2202 passed, 1 skipped; Hub 1183 passed. One earlier run failed in `scenario_188_trust_state_round_trips_through_a_signed_export_parity`, which these fixes do not touch: it compares signatures over digests of rows that hold wall-clock times. Code review round 2 at `584208a3`: the 4 fixes are correct; 0 blockers, 0 major, 3 new minor (R5 to R7), 3 open. CI on that commit is red: two tests that this slice does not touch failed (a time limit of 450 ms, and a test that reads the clock twice). All 3 fixed 2026-12-27 by Claude Sonnet 5.6 (Claude Code). After the fixes: the four Roym crates 2203 passed, 1 failed, 1 skipped; the failed test (`a_wire_publish_is_recorded_under_the_verified_caller`) passed when run alone. It compares `updated_at_secs` of the two builds, and the clock moved by one second between the two writes. Hub 1183 passed, main script 104 782 gzip. CI on `04071ca9` passed. |
| G1b | Not started | — | — | — | — | — |
| G1c | Not started | — | — | — | — | — |
| G2 | Not started | — | — | — | — | — |
| G3 | Not started | — | — | — | — | — |
| G4 | Not started | — | — | — | — | — |
