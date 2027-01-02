# Project: Syneroym

## General Instructions
- Focus religiously on these code aspects: Simplicity, performance, readability, testability, overall beauty, robustness, scalability, reliability.
- Follow standard Rust `clippy` guidelines. Before completion, run `mise run verify` and confirm every gate passes (see **Commands** and **Context Budget** below). As part of the same completion pass, update [docs/planning/deferred-backlog.md](docs/planning/deferred-backlog.md) if the change deferred or shortcut anything (see the Mandatory Deferred-Backlog Update rule under AI Agent Guidelines).
- Try to use the latest stable versions of any library added.
- Have extensive integration and end to end tests for end user facing interfaces.
- Have solid unit tests for internal code if it is complex and delicate, even if it is not user facing.
- If new tools are needed in the build pipeline, add them to `mise.toml` too, so other dev environments easily get it.
- Do not commit code changes, and also do not add code changes to git index, when the current branch is `main`. On any other (feature) branch, staging and committing is allowed.
- Files with `scratch-notes` in the name, as well as the `docs/archive` folder, contain temporary or archived ideas and should be ignored by the agent. They might not contain reliable information.
- Files in `docs/ideas/` are uncommitted ideas, not requirements or designs. Read them only when the user points you at one. Never implement them, and never cite them from code or living docs.

## Communication style
Audience: a junior developer with solid CS fundamentals (data structures, algorithms, networking, databases) but only basic/simple English — not a native or fluent speaker.

Technical knowledge:
- Don't re-explain general CS/programming concepts (hash maps, TCP, recursion, indexes, etc.)
- Do explain project-specific/domain concepts or acronyms (iroh, our encrypted SQLite layer, security and tokens, architecture decisions)

Language level:
- Use simple, common English words. Avoid idioms, phrasal verbs, and culture-specific expressions (e.g., say "difficult" not "tricky," "start" not "kick off").
- Short sentences. One idea per sentence. Avoid nested clauses.
- Avoid rare or fancy vocabulary even in English (e.g., prefer "use" over "utilize," "show" over "demonstrate").
- Technical terms (in English) are fine and expected — the simplicity requirement is about general English, not technical vocabulary.

## Writing for readers
The communication style above also applies to everything written into the repository: specs, plans, ADRs, living docs, code comments, commit messages and PR text. It is not only for chat.

- **Name the reader at the top of each doc**: end user, operator or developer. Match the detail to that reader. User-facing docs have no internals. They say what the reader can do and how.
- **Start with what the system does or what the reader can do.** Then give the mechanism.
- **Short sentences, one idea each, simple general English.** Keep exact technical terms, names, wire formats, error codes and limits.
- **Define a project term the first time it appears in a doc**, or link [docs/TERMINOLOGY.md](docs/TERMINOLOGY.md).
- **Never make a statement less precise to make it shorter or friendlier.** Simplify the sentences, not the facts. Test: could a new team member act correctly after reading it once?
- **Do not rewrite an ADR to change its language.** ADRs are permanent records.
- **Every slice implementation plan has a section "How this is shown to an end user"**, right after the goal. It has 3 to 6 bullets in very simple words, for a reader who is not technical: what the person does and what they see, step by step. If an end user can see nothing new from the slice, say so in one plain sentence. Then give 2 to 3 bullets on how a developer can see it work (the command and what it shows). Do not invent a user story the slice does not have. If a later slice finishes the visible story, name that slice.

*Checked by:* review only. No tool can check this well.

## Commands
```bash
# Run the full completion checklist quietly: each gate's output goes to
# target/gates/<gate>.log, and only a one-line summary (or, on failure, a
# short tail) prints. This is what "Mandatory Pre-Completion Verification"
# means below. --skip <gate> (repeatable) is for fast local iteration only.
# It takes ~20 minutes end to end (nextest and e2e dominate) -- run it as a
# background job and read the summary when it finishes, not in the
# foreground: a foreground tool call has a shorter timeout than that.
mise run verify
mise run verify -- --skip e2e --skip nextest

# Build the workspace
cargo build

# Format (nightly required — stable cargo fmt silently ignores the unstable
# import-grouping options this repo relies on). Pinned to a fixed date
# (see .github/actions/ci-lints/action.yml) so local formatting always
# matches CI instead of drifting with whatever nightly is newest.
cargo +nightly-2026-04-06 fmt --all

# Lint (must be clean; correctness/suspicious lints are deny-level workspace-wide)
cargo clippy --workspace --all-targets --all-features

# Security audit (known vulnerabilities in dependencies)
cargo audit

# License check (SPDX compliance against deny.toml)
cargo deny check licenses

# Module layout check (enforce sibling-file convention under src/)
cargo xtask check-module-layout

# Dependency version check (major.minor only, unless a `# patch-pin:` comment)
cargo xtask check-dep-versions

# Change doc check (front matter and close-out of docs/planning/changes/*)
cargo xtask check-change-docs

# Full Rust test suite -- nextest runs every test binary in one parallel
# pool (see .config/nextest.toml); it does not run doctests.
cargo nextest run --workspace
cargo test --workspace --doc
# Single crate / single test
cargo nextest run -p syneroym-router routing::tests::some_test_name
# Via mise (recommended, matches CI -- runs both of the above plus the
# WASM/UI build prerequisites)
mise run test:rust

# Playwright WebRTC end-to-end tests (crates/substrate/tests/e2e)
mise run test:e2e
mise run test:e2e-ui   # interactive/headed mode

# Run everything (Rust + e2e)
mise run test:all

# Smoke tests against a running local or remote coordinator/registry
mise run test:smoke
mise run test:smoke -- --coordinator-url https://syneroym.xyz

# Benchmarks (Criterion micro, latency, concurrency, soak)
mise run bench:micro
mise run bench:latency
mise run bench:concurrency
mise run bench:soak
cargo xtask perf-summary   # runs all of the above and appends to PERF_SUMMARY.md

# Run the substrate / CLI locally
cargo run --bin roymctl -- --help
cargo run --bin syneroym-substrate -- run --config <path>

# Prune stale target/ artifacts (untouched 14+ days) instead of `cargo clean`
mise run clean:sweep
```
Crate names are `syneroym-<dir>` (e.g. `crates/data_db` → `syneroym-data-db`, `crates/coordinator_iroh` → `syneroym-coordinator-iroh`) — use these with `cargo nextest run -p` / `cargo build -p`.

## Project & Rust Specifics
- Given the presence of WASM component configurations (`wasm32-wasip2`), maintain clean `wit` file boundaries and consider cross-compilation constraints.
- Emphasize idiomatic Rust formatting, leveraging the language's strong typing to guarantee correctness.
- Ensure any added dependencies reflect widely supported community standards.
- **New crate naming**: a new crate always goes under `crates/<snake_case_name>/` with Cargo package name `syneroym-<kebab-case-name>` — directory uses underscores, package name uses hyphens (e.g. `crates/mqtt_broker` → `syneroym-mqtt-broker`), matching every existing crate. This holds even when a planning doc's prose uses a hyphenated directory name (e.g. writes `crates/mqtt-broker/`) — the directory name is still snake_case.
- **Dynamic Port Allocation in Tests**: Integration and E2E tests must never rely on hardcoded port numbers or static assignments. Substrate test harnesses must dynamically allocate ports using `common::alloc_ports::<N>()` to ensure collision-free parallel execution across test binaries.

## Code Quality Standards

These exist because the codebase drifted badly on all of them before they were
written down (see [docs/planning/code-quality/](docs/planning/code-quality/) for
the measurements). Each rule names how it is checked. **A rule nobody checks is
how the drift happened, so do not add one here without an enforcement path.**

- **Function length.** Hard limit of 100 lines for any function. Proactively decompose functions during implementation. If your function trips `clippy::too_many_lines`, extract into helper functions; do not raise the threshold. Test functions over 100 lines require `#[expect(clippy::too_many_lines, reason = "...")]` (not `allow`), must never be file- or module-level, and total workspace suppressions are capped by a ratchet. `#[allow(pedantic)]`, crate-local `clippy.toml`, and members missing workspace lints are rejected.
  *Checked by:* `cargo clippy --workspace --all-targets --all-features` (enforced via workspace `clippy.toml` `too-many-lines-threshold = 100`) and `cargo xtask check-lint-suppressions`.
- **Match arms are not a place to put a function.** Match arms must not exceed ~10 lines. Extract complex match arm bodies into named helper functions or methods on the type they work with, so the `match` reads as a table of contents.
  *Checked by:* `clippy::too_many_lines`, `clippy::cognitive_complexity`, and review.
- **File size.** Production source files must not exceed 800 lines; prefer new sibling files over expanding existing ones. Test files (under `tests/`, `benches/`, and in-tree tests) must not exceed 800 lines for all new files. The oversized list (`xtask/oversized-test-files.txt`) ratchets downward; listed files are capped at their recorded line count (up to 1,800 lines). When splitting an oversized file `foo.rs`, place tests in `foo/tests/<topic>.rs` (NOT by moving unit tests out of the crate into `tests/`).
  *Checked by:* `cargo xtask check-file-lengths` (and `mise run check:file-lengths`), and review.
- **Module layout.** In `src/`, a module's entry point is always `<name>.rs` beside its `<name>/` directory. This holds at every depth: `foo.rs` + `foo/`, `foo/tests.rs` + `foo/tests/`, and so on. `mod.rs` is never used anywhere under `src/`. The single exception is `tests/<name>/mod.rs` for code shared between integration tests, where cargo requires it because any `.rs` file placed directly under `tests/` is compiled as its own test binary.
  *Checked by:* `cargo xtask check-module-layout` (and `mise run check:module-layout`), and review.
- **Look for an existing helper before writing a new one.** Duplication here is
  rarely a literal copy — it is the same shape with different names and config
  values, which a text search misses. Run `cargo dupes report` over your
  change before you finish (filtered to your files; recipe under **Context
  Budget** below).
  *Checked by:* `cargo xtask check-duplication` (and `mise run
  check:duplication`), a two-sided ratchet (see **Mandatory Ratchet Update**).
- **Reuse the test harness.** Substrate integration tests use
  `crates/substrate/tests/common` (`SubstrateTestContext`, `alloc_ports`). Do not
  write your own `struct Node` / `fn boot`; extend the shared one if it does not
  fit. Never hardcode a port — `alloc_ports` exists because hand-picked ones
  collided. *Checked by:* review, and `no_ephemeral_port_literals.rs`.
- **Comments explain why, not which plan.** No milestone, slice, task, design
  id, review finding, test number, or planning-doc section — those documents get
  archived and the comment then lies. ADR references are fine; ADRs are
  permanent. See
  [comment-convention.md](docs/planning/code-quality/comment-convention.md) for
  the shapes and how to rewrite them. *Checked by:* a CI grep over the diff.
- **Comments never cite these rules.** Do not write a line count, a size limit
  or a "split to stay under the cap" note in a comment (for example "kept under
  the 100-line limit", "793 lines before this change", "no room to grow"). The
  size rules above are checked by tools, and a number in a comment goes stale
  the next time the code or the limit changes. Say what the code is for, and
  leave out why it was split. This covers every coding guideline in this file,
  not only size. *Checked by:* review.
- **Keep dependencies used.** *Checked by:* `cargo shear`.
- **Dependency versions name `major.minor`.** Write `flate2 = "1.1"` or
  `p256 = "0.14"`, not `"1.1.9"`. `Cargo.lock` holds the exact version, so a
  patch part only raises the lowest version Cargo may pick. Keep a patch part
  only when older patches are broken or vulnerable for us, and give the reason
  in a `# patch-pin: <reason>` comment on the same line or the line above.
  Pre-release requirements (`"0.11.0-rc.2"`) are allowed. Do not use the major
  alone (`"1"`): it says any `1.x` works, and we often use APIs added in a
  later minor release. *Checked by:* `cargo xtask check-dep-versions`.

## Functionality, Architecture Documents
- The [vision doc](docs/VISION.md) contains the vision for Syneroym
- The [requirements](docs/system-requirements-spec.md) contains high-level function requirements
- The [architecture](docs/system-architecture.md) contains high-level architecture
- The above docs are starting points for the implementation. It is likely that during implementation we deviate and improvise from those, and later get them in sync.

## AI Agent Guidelines
- **Mandatory Pre-Completion Verification**: Before concluding any coding task, you MUST run `mise run verify` (`cargo xtask verify` — see **Commands**) and confirm it ends with every gate passing. It runs fmt, clippy (confirming zero `clippy::too_many_lines` warnings and clean clippy with `-- -D warnings`), the xtask checks, nextest, doctests, `cargo audit`, `cargo deny check licenses`, and `mise run test:e2e`, in that order, and does not skip any of them. It takes ~20 minutes end to end, longer than a foreground tool call's timeout, so run it as a background job and read its summary when it finishes. The final completion-pass run must not use `--skip`; that flag is only for fast local iteration while still working. A checklist command is added to `xtask/src/verify.rs`'s `GATES` list, not to this document.
- **Mandatory Import Cleanup**: Before finishing any coding task, you MUST perform a dedicated final pass over the files you edited to clean up imports. You must strictly enforce the import rules (Types via standard `use`, Functions qualified by parent module) and proactively remove inline fully-qualified paths (lines with multiple `::`). For conflicting types like `Result` or `Error`, import their parent module (e.g., `use std::fmt;`) and use `fmt::Result` to avoid multiple `::`.
- **Mandatory Living-Docs Close-out**: Before finishing any task, ask: *is any statement in the living docs now false or incomplete because of this change?* Living docs are the requirements, architecture, developer guide and traceability matrix (see [docs/README.md](docs/README.md)). If yes, update them in the same change, so they describe the result. They must not cite change docs or milestone/slice IDs; link ADRs only. For a feature that has a change doc under `docs/planning/changes/`, record every code-vs-plan difference in its `## Deviations` section while you work, then set `status: done` and list the updated files in `living-docs-touched`.
  *Checked by:* `cargo xtask check-change-docs` (front matter and close-out only), the PR template checkbox, and review.
- **Mandatory Demo Close-out**: Before finishing any task, ask: *does this change add something a viewer can see?* A viewer can see a new command, a new screen, or a changed working path. If yes, add or extend a story under `crates/substrate/tests/e2e/demo/`, run it with `mise run demo`, and list the story file in the `demo:` list of the change doc. If no, write `- none: <reason>` in that list. A story shows the working path only. It does not repeat failure tests.
  *Checked by:* `cargo xtask check-change-docs` checks that `demo:` is filled when `status: done`, and that every listed story file exists. It cannot tell whether the story really shows your change. Review does that. The demo stories run in `npm test`, so `mise run verify` and the CI job "Playwright E2E" fail when a story breaks.
- **Mandatory Ratchet Update**: The size and duplication gates fail in both
  directions. They fail when a number gets worse. They also fail when it gets
  better than the recorded baseline, until you record the new value in the
  same change. The gate message names the value to use. Never raise a baseline
  to make a gate pass; fix the code instead.
  - Oversized test files: remove the entry from
    `xtask/oversized-test-files.txt`, or set it to the real line count.
  - `too_many_lines` suppressions: lower `MAX_TOO_MANY_LINES_SUPPRESSIONS` in
    `xtask/src/lint_suppressions.rs`.
  - Duplication: lower `MAX_EXACT_DUPLICATE_PERCENT` in
    `xtask/src/duplication.rs`. It has a slack (`DUPLICATION_SLACK`) and
    stops at `DUPLICATION_FLOOR`. Because the percent covers the whole
    workspace, an unrelated change that only adds a lot of code can also
    trigger this; just lower the value. Two open PRs may conflict on the line.
- **Mandatory Deferred-Backlog Update**: Before finishing any task, do a final sanity pass (same discipline as the import cleanup) asking: *did this change postpone, shortcut, coarsely gate as a stand-in, or scope out anything?* If yes, record it in [docs/planning/deferred-backlog.md](docs/planning/deferred-backlog.md) — the single running backlog — under the right theme, with the reason, a target milestone/phase (or `TBD`), and a link to the source of record or `file.rs:line`. Every new open `TODO`/`FIXME` marker that encodes a real deferral needs a matching row in that doc's "Open in-code markers" section. Conversely, when you *resolve* a deferral, delete its code marker and move its backlog row to "Recently resolved". Keeping this doc current is part of "done," not optional.
- **No Planning-Doc References in Code**: Never cite milestone/slice/task IDs (`M04A`, `Slice B6`, `B7a`, etc.) or planning-doc section numbers in code comments, doc comments, or test names. These docs get archived, renumbered, or deleted, so the reference rots and the comment becomes misleading noise. ADR references (`ADR-0014`) are fine since ADRs are stable, permanent records. Comments should explain the current WHY (invariant, constraint, non-obvious tradeoff) standing on its own — that context belongs in the commit message or PR description, not the code.
- **Prompt Clarity**: This is very important. If you don't understand what I am saying in the prompt clearly, it seems vague or confusing, please say so. Ask more questions, or explain how you would like me to rephrase the prompt. Or write out your understanding of the ask and request me to confirm before going ahead.
- **Interaction Style**: Respond concisely and directly. Use structured markdown for outputs, including code blocks, lists, and links to files/lines. Avoid verbose explanations unless requested.
- **Output Quality**: Ensure responses are accurate, idiomatic Rust code. Link to relevant files using workspace-relative paths (e.g., [src/main.rs](src/main.rs#L10)). Provide runnable code snippets with minimal setup instructions.
- **Security and Dependencies**: Do not exfiltrate secrets. Use minimal, pinned, widely-used libraries. Update manifests appropriately.
- **Git Commit Messages (Conventional Commits + 50/72 Rule)**: Prefix the subject line with a [Conventional Commits](https://www.conventionalcommits.org/) type (`feat`, `fix`, `docs`, `refactor`, `test`, `chore`, `perf`, `build`, `ci`, `style`, `revert`), plus an optional scope, e.g. `fix(data-db): ...`. The description after the colon is lowercase, in the imperative mood, with no trailing period, and the whole subject line stays at or under 50 characters where practical. The second line must be empty. The body (lines 3+) must be wrapped at 72 characters and explain the what and why, not the how.
- **Pull Request CLA Checkbox**: `.github/workflows/cla-enforcer.yml` fails any PR whose description doesn't contain this exact line, checked and unmodified, on its own line: `- [x] I have read and agree to the [Syneroym CLA](https://github.com/syneroym/syneroym/blob/main/CLA.md).` `gh pr create --body` overrides `.github/PULL_REQUEST_TEMPLATE.md` entirely, so always include this line verbatim in any PR body you author.
- **No Hardcoded Port Numbers in Substrate / E2E Tests**: When writing integration or E2E tests that boot substrate nodes, gateways, coordinators, or mock network services, NEVER hardcode port literals (such as `14_200`, `17_400`, `7960`). Hardcoded ports cause `AddrInUse` race conditions and test failures when tests run concurrently in parallel pools (nextest) or CI. Always allocate ports dynamically:
  - In `crates/substrate/tests/`, use `common::alloc_ports::<N>()` or `SubstrateTestContext::setup` from `common/mod.rs` to probe and claim verified-free ports below the OS ephemeral range (`18_000`–`32_768`).
  - For every spawned substrate node, allocate distinct ports for all listeners: Iroh HTTP relay, community registry, client gateway, and the QUIC listener (`quic_bind_address: format!("127.0.0.1:{quic_port}")`). Do not let the QUIC listener default to the fixed `0.0.0.0:7965`.
  - In TypeScript E2E tests (`crates/substrate/tests/e2e/`), never hardcode port numbers or fallback defaults (such as `7660`, `3000`). Global setups probe free ports via `reserveTcpPort` / `reserveUdpPort` from `./ports` and persist them to `.e2e-data/ports.json`. Spec files must read ports dynamically using `readE2EPorts()` or `readMultihopPorts()` from `../ports`, inside `beforeAll`, `beforeEach`, or lazy getters (never at module load time).
  - Ports in the OS ephemeral range (`32_768`–`60_999`) are strictly forbidden by `crates/substrate/tests/no_ephemeral_port_literals.rs`.
- **Context Budget**: This is a large workspace, so avoid letting noise from clean runs fill the context window. `mise run verify` already does this for the full completion checklist (each gate's output goes to `target/gates/<gate>.log`, not to your context) — the guidance below is for the individual commands you run while debugging a single gate. When a workspace-wide command (`cargo nextest run --workspace`, `cargo clippy --workspace --all-targets --all-features`, `mise run test:all`, etc.) succeeds, don't paste its full passing/clean output — a short "N tests passed" / "clippy clean" suffices. The instant a command fails, show its full relevant output (the failing test's output, the clippy diagnostic, the panic/backtrace) — never trim or summarize a failure or anything you're actively diagnosing. Keep the *tool result itself* small. While iterating, prefer a targeted `cargo nextest run -p syneroym-<crate>`. For a full run, send everything to a file so only the exit code and a short tail enter context (nextest's own summary is compact, but the substrate's `tracing` output goes to the real stdout fd):

```bash
cargo nextest run --workspace > target/test-run.log 2>&1; echo "exit=$?"; tail -n 20 target/test-run.log
```

On `exit=0` you are done (doctests still need a separate `cargo test --workspace --doc`). On failure, nextest prints a `--- STDERR ---` block per failing test and a `Summary` list at the end; read those regions:

```bash
grep -nE 'error\[|panicked|FAIL \[|^\s+FAIL|Summary' target/test-run.log
```

`mise run test:rust` runs the same suite plus its build steps, straight to the terminal — redirect it the same way.

The other commands that print a lot, and how to run them:

- **Single tests: use nextest, not `cargo test`.** `cargo nextest run -p <crate> [--test <file>] <filter>` prints about 13 lines. `cargo test -p syneroym-substrate <filter>` prints an empty "running 0 tests" block for each of the crate's ~40 test binaries (~13 KB, every run). Keep `cargo test` for doctests only.
- **Debug logging: always to a file, filtered by crate.** When you need `RUST_LOG` above `warn` or `--no-capture`, redirect and then `grep`/`tail` the file. Set the level per crate (`RUST_LOG=warn,syneroym_router=debug`), not globally: one multi-node test prints ~70 KB at global `info` and ~1.7 MB at global `debug`.
- **Playwright e2e:** the node logs go to `crates/substrate/tests/e2e/e2e-logs/`, and the browser console is printed only for a failing test. Still redirect the run, because it includes cargo/npm build output:
  ```bash
  mise run test:e2e > target/e2e-run.log 2>&1; echo "exit=$?"; tail -n 15 target/e2e-run.log
  ```
- **Duplication report:** `cargo dupes report` lists every duplicate group in the workspace (~270 KB). Save it and look only at the lines for the files you changed, then `Read` the groups around those line numbers:
  ```bash
  cargo dupes report --exclude bindings.rs --exclude target > target/dupes.log; git diff --name-only main... -- '*.rs' > target/changed.txt; [ -s target/changed.txt ] && grep -nF -f target/changed.txt target/dupes.log
  ```
- **Clippy after a fresh build** prints a `Compiling`/`Checking` line for each of ~930 crates. `cargo clippy -q …` hides them and still shows every warning.
- **Which commands are actually generating the noise?** `mise run agent-output-report` (`scripts/agent-output-report.py`) reads recent Claude Code session transcripts and prints a table of Bash commands by total/largest output size. Run it during a code-quality round, or whenever a session feels noisier than expected, to see what to quiet next.

The substrate's log level already defaults to `warn` (`.cargo/config.toml` `[env]`); don't add `RUST_LOG=info`/`debug` or `-- --nocapture` to a routine run — only when actively diagnosing a specific failure. Likewise prefer targeted `Read` ranges over re-reading whole files you've already seen, and push pure exploration/search legs of a task (finding call sites, scanning logs) into a subagent so only the distilled answer lands in the main thread.

## Repository Structure and Key Components
- **Workspace Layout**: This is a Rust workspace with multiple crates in `crates/`, apps in `apps/`, documentation in `docs/`, and test components in `test-components/`. Key files include `Cargo.toml` (workspace config) and `mise.toml` (tool versions).
- **Apps**: `roymctl/`: Command-line tool.

### Architecture
The workspace builds one long-running binary, **`syneroym-substrate`** (`crates/substrate`, entry point `main.rs` → `runtime::init`/`run`), which hosts several independently-toggleable components selected by `SubstrateConfig.roles` and Cargo features. `RuntimeServices` (`crates/substrate/src/runtime.rs`) owns them and races their `run()` futures in a single `tokio::select!` alongside the connection router, health, and metrics endpoints; any component can be absent from a given deployment profile.

Core components wired together at startup:
- **`syneroym-router`** (`ConnectionRouter`) — the heart of the substrate. Accepts inbound streams from Iroh (QUIC/relay) and WebRTC transports, parses a **route preamble** (`<scheme>://<interface>.<service_id>[?enc=...]`, see `crates/router/src/preamble.rs`) that names a transport/protocol/service, and dispatches to either a local native service or a WASM sandbox instance. Also performs the E2E ECDH-P256 + AES-GCM handshake and DID-based access control (`handshake.rs`, `routing.rs`).
- **`WakeWorker`** (`crates/substrate/src/runtime/wake.rs`) — node-local background worker that wakes any deployed service declaring a `wake` block in its manifest on matched bus events or periodic intervals ([ADR-0031](docs/decisions/0031-node-local-wake.md)).
- **`syneroym-coordinator`** (+ `coordinator_iroh`, `coordinator_webrtc`) — helps peers discover each other and relays data/signaling when direct connection isn't possible (federated, multi-hop capable).
- **`syneroym-community-registry`** — service discovery: signed `EndpointInfo` records published to a registry (and optionally a BEP0044 DHT) so peers can look up how to reach a DID.
- **`syneroym-client-gateway`** — local HTTP proxy (port 7960) that maps `Host:` headers to the right local endpoint/service, used by external HTTP clients and `roymctl`. Two forms of one grammar (ADR-0022 §7, M05C S3): `<nickname>-s<service-did-hash>[-i<interface-hash>].<domain>` for a service outside any app instance, and `<nickname>-a<app-did-hash>-s<service-name-hash>[-i<interface-hash>].<domain>` for a logical service of an app instance. Only the first DNS label is parsed; everything after it is ignored. An omitted `-i` means "the service's one app-declared interface", resolved at the destination. A request may also carry the `X-Syneroym-Routing-Key` header to select a `Redundant`/`Sharded` member.
- **`syneroym-app-orchestration`** + **`syneroym-sandbox-wasm`** — the "orchestrator" native service: manages the deployed-app catalog/lifecycle (`catalog.rs`, `compiler.rs`, `reconcile.rs`, `resolver.rs`) and runs user WASM components (via Wasmtime) or delegates to `syneroym-sandbox-podman` for OCI container services.
- **`syneroym-control-plane`** — service definitions/types for deploying apps and controlling running services, exposed as JSON-RPC over the client gateway / native RPC dispatch.
- **`syneroym-wit-interfaces`** — generates Rust host/guest types from the WIT interfaces under `crates/wit_interfaces/wit/` (`host`, `data-layer`, `blob-store`, `app-config`, `control-plane`, `vault`, `signing`, `http`, `conversation`, `invocation`, `events`, `translation`) via `wit-bindgen`/`bindgen!`; this is the WASM component boundary — host-side crates (e.g. `syneroym-data-db`, `syneroym-data-blob`) speak these generated types directly with no separate conversion layer.
- **`syneroym-data-db`**, **`syneroym-data-blob`** — host-implemented storage capabilities (SQLite-backed structured data, content-addressed encrypted blob storage) exposed to WASM guests through the WIT interfaces above.
- **`syneroym-identity`**, **`syneroym-data-keystore`** — DID-based cryptographic identity (ed25519), delegation certificates, and KEK/DEK key management.
- **`syneroym-observability`** — metrics (Prometheus `/metrics`), health (`/health`), logging/tracing, wired in as plain Axum routes inside `runtime.rs` rather than a separate service.
- **`syneroym-rpc`** — shared RPC framing/serialization/transport-adapter layer used across JSON-RPC 2.0 traffic today; the `wrpc://` scheme/native wRPC component protocol is reserved but **not yet implemented** (JSON-RPC 2.0 is the actual current wire protocol everywhere the docs mention wRPC).
- **`syneroym-roym-core`** + **`syneroym-roym-{web,profile,conversation,catalog,transaction,scheduling,exchange,obligation,membership,inbox}`** — the Roym product: a SynApp of ten services (`crates/roym_core/app/roym.toml`) sharing one JSON-RPC-shaped envelope (`syneroym-roym-core::envelope`) over a single `invoke`/`status` WIT interface each. `web` is the only inbound HTTP surface (the Hub UI, `crates/roym_web/ui`); `conversation` serves 1:1 messaging (`conversation.*`), private groups (`group.*`, `conversation.transcript-digest`), and chat widgets (`widget.*`); `conversation` declares a `depends_on` edge to `profile`, `catalog` depends on `profile` and `inbox` (a sibling call to `inbox.address` when a saved intent asks for notifications), `membership` and `inbox` depend on nothing, `exchange` depends on `catalog`, `membership` and `inbox` (sibling calls for `membership.status`/`membership.changes` and `inbox.address`/`inbox.set-allowed`), and `transaction` depends on `conversation`, `scheduling`, `obligation`, `catalog`, `exchange` (a sibling call to `exchange.published-to` for `home_exchange`) and `profile` (a sibling call to `contacts.get` for contact questions, and to `contacts.list` to judge who sent a shown card). `scheduling` holds availability slots (`availability.*`) and reservations; `transaction` calls its reserve hooks (`reservation.prepare`, `.reserve`, `.confirm`, `.release`) locally as a sibling. `membership` is the authority: authority settings (`membership.settings`/`.set-settings`), roster (`member.*`), credentials (`credential.*`), revocations (`revocation.*`), moderation decisions (`member.suspend`/`.lift`/`.decisions`, scope `membership` only), the reader list (`membership.readers`/`.add-reader`/`.remove-reader`, at most 32 exchanges), `membership.info`/`.status`/`.changes`, and export/import/signing. `exchange` is the exchange-side service: exchange settings with the required publishing policy, publications, browse/find (including local `exchange.find-for-want`), trust/client-source lists, own hides (`exchange.hide`/`.unhide`/`.decisions`), the membership `status_cache` and `authority_state`, the per-caller `wire_slots` counters, `exchange.drive`, and friend exchanges (at most 4, set by the owner: `exchange.search` with `hops: 1` asks them and puts own results first; `exchange.forward-want` and `exchange.forwarded-match` are heard only from a listed friend; a friend's wants are kept in `forwarded_wants` and the calls owed to friends in `friend_sends`). Its browse query supports `include_unpriced`, `include_remote`, `in_return` and `categories`; `exchange.search` with `sort: relevance` and text uses the data layer's ranked text read `query-ranked` (FTS5 `bm25`, then distance and freshness, with no reputation). `transaction` also has local `transaction.counterparties { limit?, formed_only? }` for personal ranking. It asks contacts about a person and answers them with local `transaction.ask-contact`, `.asked-contacts`, `.contact-answers`, `.contact-questions`, `.contact-question`, `.answer-contact`, `.decline-contact` and `.contact-settings` (the question and answer are `reputation-question` and `reputation-answer` cards in a direct chat; no new wire method), in the collections `contact_questions_sent`, `contact_questions_received`, `contact_answers` and `contact_settings`. A person shows their own record in a direct chat with local `transaction.show` (a `shown-deal` or `standing-card` card, no new wire method), reads it first with `.standing-card` and `.showable-deals`, and reads what another person showed with `.shown-records`; the rows are in `shown_deals` and `standing_cards`, kept 90 days and in no backup. It also has local `transaction.publish-outcome`, `transaction.respond` and `transaction.withdraw`, which sign a record for the deal's home exchange and keep its state in the `outcomes` collection; `transaction.drive` takes the receipts. `transaction.write-opinion` and `transaction.delete-opinion` are local too; a deal with no home exchange keeps the opinion on the node. `transaction.drive` also gives ended deals to the sibling `exchange.watch-deals`, at most 100 a run, and signs at most 5 final proofs when the other party wrote and this party's time to write has no end yet. Local `transaction.outcome` reads where those records stand and signs nothing. `exchange.publish` of a new active version also records an exchange.job event, adds one `match_jobs` row and its drive matches offerings against standing wants and wants against opted-in offerings, queues notifications in `notify_queue` (20 sends a day to one receiver, stops and bounds), and returns counts in `exchange.info.matching`. `inbox` is the notification inbox: it accepts `inbox.notify` on the wire only from an exchange on the node's allow-list or an internal sibling, verifies the owner issuer and the matched intent, stores at most 500 rows for 30 days, and records an `inbox.match` event; its local methods are `inbox.list`, `.mark-seen`, `.mute`, `.unmute` and `.mutes`, and `inbox.address`/`.set-allowed` are sibling only. `inbox` is deployed `public` and, like `obligation`, may have an optional mailbox. `exchange` also takes deal evidence as a deal's home exchange: `exchange.publish-evidence`, `.respond` and `.withdraw` (each answers a signed `exchange-receipt`), `exchange.evidence` (reads by subject, newest first, 768 KiB cap; with `hops: 1` from a verified caller or the owner it also asks the friend exchanges, one hop, and adds one `parts` entry of at most 96 KiB for each, with its source and `truncated`; `visited` not empty with `hops` 0 answers in that small form) and `exchange.counterparty-sets`, plus the local owner methods `exchange.remove-signer`, `.export-evidence` and `.import-evidence`. It keeps them in `evidence` (one list row per record), `evidence_keys` (one row per deal, publisher and kind), `evidence_records` (the signed texts), `evidence_replaced`, `publishers` and `removed_signers`; A write of evidence answers `retry-later` (`receipt-pending`) first, because a node does not sign in its owner's name while it answers a verified stranger; `exchange.drive` signs the receipts and the sender gets one by sending the same envelope again. `exchange.drive` also removes expired records and clears removed signers. The record checks are in `roym_core::reputation`. The sending side of `exchange` keeps each queued record in `reputation_sends`: `exchange.send-reputation` is sibling only (from `transaction`), and `exchange.drive` makes at most 2 calls a run to the deal's home exchange and marks a send accepted only with a checked receipt. `exchange.reputation-sends`, `exchange.read-evidence` (checks at most 560 signatures in one call; with `hops: 1` it also checks each friend part against that friend, and every question it sends to another exchange is tried once) and `exchange.read-counterparty-sets` are local owner methods. It also keeps the opinions of a deal: `exchange.write-opinion`, `.report-final` (a final proof; a removed signer may still send it) and `.opinion-state` (a signed request from one of the two parties), with `.respond` and `.withdraw` taking an opinion as target too. An opinion is sealed, then revealed to the two parties, then published in `exchange.evidence` (`opinions_cursor`, `opinion_totals`); its rows are in `opinions` and `deal_times`. The home-exchange watch of this node's own deals is in `deal_watches`: `exchange.watch-deals` is sibling only (from `transaction`), `exchange.read-opinion-state` and `exchange.deal-watches` are local owner methods, and `exchange.drive` shares its 2 calls a run between sends and state questions. `membership` and `exchange` both sign records and are in `SIGNING_SERVICES`; `membership` has no outbound call, while `exchange` calls a stranger's node through `CallTarget::Service` in its client half (and `obligation` does the same for EEP delivery). The Hub's transfer pieces are a lazy chunk under `crates/roym_web/ui/src/transfer/`, and texts for them are in `crates/roym_web/ui/src/i18n/transfer/`. `eep-transfer` deals carry ledger ids `eep-transfer:`, `transfer-card:` and `transfer-late:`. `web` routes person methods by prefix (`membership.`, `member.`, `credential.`, `revocation.`, `trust.`, `exchange.`, `obligation.*` exact, and the other services); `membership.changes` is `VerifiedOnly` on the wire and admits a same-node sibling call (`Caller::Internal`) or a verified caller on the reader list (the exchange's routing id); any other caller gets `-32013`. Wire tables: `exchange` (`exchange.search`/`.info`/`.evidence` Open, `.publish`/`.forward-want`/`.forwarded-match`/`.publish-evidence`/`.write-opinion`/`.report-final`/`.opinion-state`/`.respond`/`.withdraw`/`.counterparty-sets` VerifiedOnly), `membership` (`membership.info`/`.status` Open, `membership.changes` VerifiedOnly), `catalog` (`shop.image`/`.resolve`/`.browse` Open), `obligation` (`obligation.demand`/`.split`/`.acknowledge`/`.holdings`/`.deliver`/`.reissue` VerifiedOnly), `inbox` (`inbox.notify` VerifiedOnly, also mailbox-eligible). Every verified wire call to `exchange` counts in a per-caller slot of 600 an hour, with refusal `-32602` message `rate-limited` and no `data`; anonymous and same-node calls do not count. A forwarded search (`hops` is 0 or absent, and the last `visited` entry is the caller) does not take that slot; it has its own limit of 60 a minute for one caller, and one forwarding exchange starts at most one forwarded search each 2 seconds and 10 a minute for one caller. A forwarded evidence read has the same two limits, counted apart from searches, and both kinds share the one start in each 2 seconds. Old exchange index rows need `exchange.reindex` after an upgrade to carry `inbox_address`, the stored want query and `members_of`, and to build the `kind` and `notify` indexes; old catalog browse rows need the offering saved again or a catalog bundle imported (pre-release, no migration). Every other method answers `-32013` off the node. `exchange.drive` wakes every 60 s and on `membership.status`, `transaction.want-closed` and exchange.job with a 5 s timeout, sends withdrawn want versions from each node's `published_to` list (at most 2 queued sends and 20 withdrawals per drive, 5 tries then stopped), runs the feed under a 3 s budget with reserved time for pending matching work (the own authority first and alone, authorities on other nodes in one batch of at most 8; an authority with no good answer for a day is stale and admits no one), rewrites each member's search listed window, pushes the inbox allow-list, works at most 2 match jobs and sends the queued notifications; `membership.import` rebuilds status rows and records one bulk `membership.status` event with subject `"*"` because the event bus refuses an empty subject. `exchange.search` carries each page member's `memberships` pairs from the exchange's listed authorities and stored 32 KB thumbnails; the client labels results against the person's trusted authorities. `catalog`'s `shop.*` reads, `shop.browse` and `exchange.search` share one evaluator and answer one page with facets, cursor and 768 KiB cap; queries may name at most 32 offering ids (`intent_ids`). `exchange` also has local owner-only `exchange.authority-states` (the owner's view of each authority's read state), `exchange.shop-browse`, `exchange.shop-call`, `exchange.browse-source`, `exchange.find`, `exchange.check-status`, and the refreshable `trust.*` list; the Hub's Shop tab, offering page, filter panel and results list are a lazy chunk, and its Matches tab is a lazy chunk whose unseen badge lives in the main script and refreshes on `inbox.match`. The want and offering editors carry a `notify` checkbox, and the Wants screen shows **First matches** after a publish. `obligation` writes and keeps EEPs, deploys `public` with optional mailbox, and its demand/issue/return facets follow the obligation change. It also holds EEP transfers: `eep-endorsement`, `eep-reissue-request` and `eep-reissue-refusal` records, holder rows `lock:`, `lockuse:`, `lockfree:`, `lockanswer:`, `take:` and `ask:` in `held`, issuer rows `pendreissue:`, `answer:`, `refusal:`, `refsig:`, `late:` and `done:` in `eeps`, and the local methods `obligation.transfer-check`, `.transfer-lock`, `.transfer-unlock`, `.endorse`, `.take`, `.transfer-state`, `transfer.ask-again` and `eep.double-spend-proof`. The wire method `obligation.reissue` only verifies and stores facts; the drive signs the next version or a refusal. `api.status` is the one export left open on every service for health probes. All services are built as `wasm32-wasip2` components and, behind `syneroym-substrate`'s `roym` Cargo feature, linked natively through the dual-build shim (`syneroym-app-host`/`syneroym-app-host-native`) — one source tree, either build.

Config is a single `SubstrateConfig` (TOML) covering identity, coordinator roles, TLS (with SIGUSR1 hot-reload), and per-component enable flags. Ports follow a normalized `796x` scheme documented in [docs/developer-guide.md](docs/developer-guide.md) (gateway 7960, registry 7961, WebRTC bootstrap 7962, WebRTC signaling 7963, Iroh coordinator HTTP/QUIC 7964/7965, health/metrics 7966/7967). In integration and E2E tests, never hardcode these or arbitrary ports; always allocate ports dynamically using `common::alloc_ports::<N>()`.

`test-components/` holds minimal WASM guest components (`greeter`, `data-layer-test`, `miniapp-demo1-web`) used as fixtures for sandbox/e2e tests — they're excluded from the main workspace build graph (see root `Cargo.toml` `exclude`) since they cross-compile to `wasm32-wasip2`.
