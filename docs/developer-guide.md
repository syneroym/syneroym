# Syneroym Developer Guide

Welcome to the Syneroym developer guide! This document consolidates all essential development procedures, repository layouts, testing workflows, and API interaction examples into a single, unified reference.

---

## 1. Development Workflows & Setup

### Prerequisites

We recommend using [mise](https://mise.jdx.dev/) to automatically manage project tool versions (Rust stable, wasm-tools, Node.js 20, etc.).

```bash
# Automatically install tools configured in mise.toml
mise install
```

Alternatively, you can manually install:
- **Rust**: The latest stable compiler via [rustup](https://rustup.rs/)
- **Node.js**: Version 20+ via [nodejs.org](https://nodejs.org/)

### Building the Project

Ensure all dependencies are installed and build the Rust workspace:

```bash
# Install frontend / E2E dependencies
pnpm install

# Build all workspace crates and applications
cargo build
```

### Formatting the Project

The project has strict import rules. Imports are grouped and separated by module, crate, and external library. Use the nightly formatting command to apply them. Standard stable `cargo fmt` ignores these unstable features. Using it can lead to disjointed newlines.

```bash
# Aggressively format all Rust code, merging and strictly grouping imports.
# Pinned to a fixed date (see .github/actions/ci-lints/action.yml) so this
# matches CI instead of drifting with whatever nightly is newest.
cargo +nightly-2026-04-06 fmt --all
```

### Security & License Audits

Verify dependencies for known security vulnerabilities and license compliance:

```bash
# Check dependencies for known security advisories
cargo audit

# Check license compliance against deny.toml
cargo deny check licenses
```

### Run Commands

To run local CLI and substrate nodes:

```bash
# Show CLI options for roymctl
cargo run --bin roymctl -- --help
```

---

## 2. Testing & Benchmarking Reference

Syneroym has a tiered testing and benchmarking strategy across three different suites:

### Automated Performance Summary
One xtask command runs all benchmarking suites in sequence: Criterion, Latency, Concurrency, and Soak. It then appends a summary report to `PERF_SUMMARY.md`. The report includes your machine hardware specifications.

* **Run via Cargo:**
  ```bash
  cargo xtask perf-summary
  ```

### Suite 1: Rust Unit & Integration Tests (SUT)
These verify code correctness in isolation. Unit tests cover individual helper modules, and integration tests cover complex multi-system flows (e.g. substrate lifecycles).

The runner is [`cargo-nextest`](https://nexte.st/). It runs every test binary
in one parallel pool instead of `cargo test`'s one-binary-at-a-time, which is
most of the wall-clock on a workspace this size. `.config/nextest.toml`
controls concurrency for tests that boot a full substrate node:
- Local runs use `test-groups.substrate-e2e` (default: 4 concurrent tests, giving a ~4x speedup over serial execution).
- CI runs use `test-groups.substrate-e2e-ci` (default: 2 concurrent tests per shard).

nextest does not run doctests, so `test:rust` runs a `cargo test --doc` pass after it.

* **Run via Mise (Recommended):**
  ```bash
  mise run test:rust
  ```
* **Run via Cargo:**
  ```bash
  cargo nextest run --workspace   # unit + integration
  cargo test --workspace --doc    # doctests
  ```
  Plain `cargo test --workspace` still works if nextest is not installed; it
  is just much slower.
* **One crate / one test:**
  ```bash
  cargo nextest run -p syneroym-router routing
  ```

### Suite 2: Playwright WebRTC End-to-End Tests
These verify fully integrated WebRTC signaling and client gateway browser scenarios.

> **"E2E ports already in use".** If a run is force-killed before
> `global-teardown`, its substrate and `miniapp-demo1-web` stay bound to the
> fixed ports. `global-setup` pre-flights those ports and fails naming the
> one that is held -- clear it with `lsof -ti tcp:<port> | xargs kill -9` and
> re-run.

* **Run via Mise (Recommended):**
  ```bash
  mise run test:e2e
  ```
* **Run Interactive UI Mode:**
  ```bash
  mise run test:e2e-ui
  ```
* **Run via npm:**
  ```bash
  cd crates/substrate/tests/e2e
  npm install
  npm test
  ```

* **Run Everything Together**
To execute all Rust and E2E suites sequentially:
```bash
mise run test:all
```

### Demo Stories
*Reader: a developer who runs a demo or writes a new story.*

A demo story is a short test that shows one working path with captions. It uses the real `syneroym-substrate` and `roymctl` binaries and, for Roym, the real Hub. The stories live in `crates/substrate/tests/e2e/demo/`. They run in `npm test`, so `mise run verify` and the CI job "Playwright E2E" fail when a story breaks.

Two local nodes run every story. S1 also runs the registry and the coordinator. S2 uses them. The names follow [docs/demo/demo.md](demo/demo.md): `rc1` and `rc2` run `roymctl` against S1 and S2. In the Roym story, Alice is the person on S1 and Bob is the person on S2. Ports are allocated at run time.

* **Run all stories** (boots both nodes, runs the stories in file-name order, stops the nodes). It runs `npm run test:demo` in `crates/substrate/tests/e2e`:
  ```bash
  mise run demo
  ```
* **Leave the nodes running** (for a live talk, or to run one script by hand). This writes `crates/substrate/tests/e2e/.e2e-data-demo/demo.env`. Load it with `source`. Stop the nodes with `demo:down`:
  ```bash
  mise run demo:up
  mise run demo:down
  ```
* **Switches** (environment variables):

  | Variable | Effect |
  | --- | --- |
  | `DEMO_MODE=present` | Headed browser, slow motion and a pause after each step. `DEMO_PACE_MS` sets the pause (default 600 ms). |
  | `DEMO_VIDEO=1` | Records every browser page, and a trace, to `crates/substrate/tests/e2e/demo-output/`. The folder is git-ignored. A step with two sessions gives two videos. Shell steps are not recorded. |
  | `DEMO_ATTACH=1` | Uses the nodes that `demo:up` started and leaves them running. The story specs do not run their shell scripts, because you ran those by hand. If a node does not answer, the run stops and names `mise run demo:up`. |
  | `DEMO_STEP=1` | A shell script waits for Enter after each caption. It needs a terminal, so run the script directly, not through Playwright. |

  Live talk, in short: `mise run demo:up`, run the scripts with `DEMO_STEP=1`, then run the browser parts with `DEMO_MODE=present DEMO_ATTACH=1 npm run test:demo` (run it in `crates/substrate/tests/e2e`), then `mise run demo:down`.

**Write a new story.** A story shows the working path only. Failure cases belong in the normal tests.

1. Pick a number prefix. Files run in name order, and stories are cumulative: the Roym story starts after the main story has run. `demo:up` gives two empty nodes.
2. For terminal work, write `demo/NN-name.sh`. Start it with `source "$(dirname "$0")/lib.sh"`. `lib.sh` loads the env file and gives you `caption` (print a step title), `run` (print a command, then run it), `rpc` (a JSON-RPC call through a gateway, which fails if there is no result), `rc1`, `rc2`, `did_of` and `host_of`.
3. When a script learns a value that a later step needs, store it with `demo_set KEY value`. It appends to the env file. The specs read the same file.
4. For browser work, write `demo/NN-name.spec.ts`. Import `runScript`, `requireEnv`, `caption`, `step` and `newSession` from `demo/steps.ts`. Use `readDemoEnv()` from `demo-nodes.ts` to read the env file.
   * The spec runs its own script first, as its own test, in serial mode. `runScript` skips the script when `DEMO_ATTACH=1`.
   * Wrap each step in `step(page, 'title', ...)`. The title is shown as a caption and in the report. In a Roym story, say whose screen it is.
   * Use `newSession` for a second browser session. Playwright records video only for the built-in `page`.
   * Use the shared Hub steps in `hub-helpers.ts`, and add new Hub steps there. They are the one place that knows the Hub's button names and class names, and the main suite uses them too. Prefer a class name to visible text when the Hub has one.
5. Do not hard-code ports. Read them from the env file.
6. Run `mise run demo`. Then list the story file in the `demo:` list of the change doc (see the change-doc template).

The code that boots nodes is shared with the other Playwright suites in `node-boot.ts`: `buildArtifacts` builds the UI bundles, the WASM components and the binaries, and `bootNode` starts one node. Add an option there instead of copying boot code.

### Suite 3: Criterion Micro-Benchmarks
These capture performance baselines for hotpaths under CPU stress in isolation, including preamble parsing, crypto (ECDH and AES-GCM), length-prefixed framing, and WASM sandbox store creation and instantiation.

* **Run via Mise (Recommended):**
  ```bash
  mise run bench:micro
  ```
* **Run via Cargo:**
  ```bash
  cargo bench --workspace
  ```

### Suite 4: Latency Overhead Tests
These tests spin up a local substrate process, load applications onto it, and benchmark the latency difference between direct execution and execution routed via the substrate framework.

* **Run via Mise (Recommended):**
  ```bash
  mise run bench:latency
  ```
* **Run via Cargo:**
  ```bash
  cargo run -p syneroym-perf -- latency
  ```

### Suite 5: Concurrency & Resource Profiling Tests
These tests flooding the substrate under high-concurrency, sudden spike load, pool exhaustion, and long-term client connections to verify resource boundaries.

* **Run via Mise (Recommended):**
  ```bash
  mise run bench:concurrency
  ```
* **Run via Cargo:**
  ```bash
  cargo run -p syneroym-perf -- concurrency
  ```

### Suite 6: Soak / Endurance Tests
These run long-duration endurance scenarios to detect slow memory/FD/task/cache leaks under concurrent sustained workloads.

* **Run via Mise (Recommended):**
  ```bash
  mise run bench:soak
  ```
* **Run via Cargo:**
  ```bash
  cargo run -p syneroym-perf -- soak --duration 1800
  ```

> [!NOTE]
> For a full design, layout of the metrics, leak detection heuristics, and results gating, refer to the comprehensive [Performance & Robustness Testing Report](performance-and-robustness-spec.md).


---

## 3. Port Reference (Normalized 796x)

- **7960**: Client Gateway (HTTP Proxy). Binds `127.0.0.1` unless `[roles.client_gateway.remote_access]` names an address (see [Remote access](#remote-access-to-the-client-gateway)).
- **7961**: Community Registry (HTTP)
- **7962**: WebRTC Bootstrap Page (HTTP)
- **7963**: WebRTC Signaling Server (WebSocket)
- **7964**: Iroh Coordinator (HTTP Signaling)
- **7965**: Iroh Coordinator (QUIC Data)

---

## 4. API & Interaction Examples

This section details how to interact with the local substrate gateway and registries using the CLI (`roymctl`) and standard tools like `curl`.

### Identifying your Substrate

To interact with services, you need your Substrate's **Short Hash**. You can compute it from your DID using this command:

```bash
roymctl shorthash "<DID>"
```

### Claiming a Substrate

A freshly initialized substrate is **unowned**, and an unowned substrate now
fails closed: no caller can deploy, undeploy, check status, or reach the
`security` interface (KEK injection/rotation, vault secrets) until someone
claims it. Claiming binds the node's own DID to a **controller** identity
you hold, with a mutually-signed `ControllerAgreement` — from then on, only
that controller (or a caller it delegates to) holds any node-wide
capability.

```bash
# 1. Initialize the node (writes <dir>/substrate.key)
roymctl substrate init --dir <DIR>

# 2. Create the identity that will become the controller
roymctl --dir <DIR> identity create --name owner

# 3. Claim the substrate -- must run on the substrate host, since it signs
#    with the node's own private key, which never leaves that filesystem
roymctl --dir <DIR> substrate claim --controller owner

# 4. Start (or restart) the substrate -- it reads the agreement once, at
#    boot. If it uses <DIR> as its app_data_dir (e.g. via a [identity].key
#    setting in a --config file that points there), <DIR>/agreement.json is
#    discovered automatically with no further flag. Otherwise, point it at
#    the files directly:
syneroym-substrate run --key <DIR>/substrate.key --agreement <DIR>/agreement.json
```

From then on, control it with `roymctl --dir <DIR> --as owner ...` (or
`--ucan <token>` for a narrower, delegated grant — see §5.1 below). There is
no remote claim: the tool needs the node's own key file, so provisioning a
fleet of substrates means running `claim` on each host (or shipping
`agreement.json` out of band).

### Managing Identities

Before registering a service, you need to create a local identity (private key) that will be used to sign the registration.

```bash
# Create a new identity named 'my-service'
roymctl identity create --name my-service
```

### Moving a Substrate to a New Machine

A move keeps every peer's view unchanged only if the **whole state** moves and the old node is **stopped first**. Two nodes must never run with the same keys at the same time.

Copy these items. Paths in the table are the defaults. If your config sets different paths (`app_data_dir`, `app_local_data_dir`, `[storage]`, `[identity]`, TLS or supervisor settings), copy the files from the paths in your config instead. Relative paths in the config resolve against `app_data_dir` or `app_local_data_dir`, so keep the same relative layout.

| What | Default location | Why it is needed |
|---|---|---|
| Node key | `<app_data_dir>/substrate.key` | The node DID. Service record-signing keys are derived from it, so a new key breaks old signatures and agreements. |
| Controller agreement | `<app_data_dir>/agreement.json` | Ownership of the node. Without it the node is unowned and refuses all control calls. |
| Identities | `<app_data_dir>/identities/` | Includes the owner identity and the member master keys (`member-<app-instance>#<service>-0.key`). A member master is a service's address. Losing it cannot be undone. |
| Database directory | `<app_local_data_dir>/db/` (`storage.db_dir`) | `substrate.db` (catalog and wrapped data keys), `coordinators.json` (the saved coordinator list and relay choice; a cache, safe to delete), `peer_records.db` (the last signed record of each peer with a mailbox that this node called; a cache, safe to delete, plaintext), `mailbox.db` (deferred message queues and receipts when running the mailbox role; plaintext, not a cache — deleting it loses queued messages and receipts), and `services/<service-id>/state.db` and `conversation.db` for every service. Copy it as a whole. The wrapped data keys live inside `substrate.db`, so a partial copy cannot be opened. |
| Blobs | `<app_local_data_dir>/blobs/` and `blob_objects/` | Blob data, if the node uses it. |
| Hosted app certificates | `<app_local_data_dir>/hosted_apps/` | Instance certificates. |
| Config file | your `--config` path | Ports, roles, TLS and storage settings. |
| TLS files | `[roles.coordinator.tls]` paths | Only if TLS is enabled. |
| Supervisor files | `supervisor.db` (default name) and `master-backups/` | Only if the node runs the app supervisor. |
| **The master KEK** | *not stored on disk by the node* | The key that unlocks all data keys. Encryption is on by default. Keep the same KEK from your own records and inject it again after start (`roymctl kek inject`). |

Steps:

1. Stop the old node. Wait until the process has exited.
2. Copy the items above with the same relative layout. Keep file permissions.
3. On the new machine, start the node with the same config, then inject the KEK.
4. Check that `roymctl` shows the same node DID and that old conversations still send.
5. Keep the old machine off. Delete its copy of the keys when you are sure.

Limits:

- The node's network addresses may change. Peers find you by DID through the registry, so the record refreshes after start.
- A **lost machine** (no access to the old files) is not supported. The messaging keys are random and peers pin them, so old conversations cannot continue. See the backlog row "Conversations cannot continue after a substrate moves to a new machine".
- `roymctl roym backup` covers the person's identity and app data only. It does not replace the steps above.

### Registering a Service in the Community Registry

Once you have an identity, you can register it against a substrate DID. This links your service DID to the substrate that hosts it.

```bash
# Register 'my-service' against a substrate DID with an optional nickname
roymctl registry register \
  --identity my-service \
  --substrate "did:key:h..." \
  --nickname "alice"
```

You can verify the registration using the lookup command:

```bash
# Look up by DID or alias (nickname + shorthash)
roymctl registry lookup "alice-<SERVICE_DID_SHORTHASH>"
```

### Discovering Services

Lookup a specific service by its DID:
```bash
# Returns signed endpoint info
curl http://localhost:7961/lookup/did:key:z6MkhaXn...

# Returns curated coordinators
curl 'http://localhost:7961/coordinators?transport=iroh-relay'

# Returns the curated open mailboxes (used by `mailbox = "auto"`)
curl 'http://localhost:7961/mailboxes'
```

### Managing Applications (Orchestrator)

The Orchestrator is a native service running inside the substrate. You can interact with it via the Client Gateway (Port 7960).

> **The `curl`-via-gateway examples below require a claimed substrate and an
> active controller person session, or direct `roymctl` invocation.** Without an
> active person session token, the client gateway presents the *node's own* DID as caller,
> never the controller's (which fails closed for management requests). When a controller
> logs in via `roymctl session login --as <owner>`, requests carrying the session cookie or
> bearer token present the delegated person identity through the gateway. Direct `roymctl`
> commands (e.g. `roymctl --dir <DIR> --as owner svc deploy ...`) sign requests directly.

#### List Deployed Services
```bash
# Replace <NICKNAME> and <SUBSTRATE_DID_SHORTHASH>. `-iorchestrator` names
# the interface literally, not by hash -- the parser accepts either.
curl -X POST http://localhost:7960/ \
  -H "Host: <NICKNAME>-s<SUBSTRATE_DID_SHORTHASH>-iorchestrator.localhost" \
  -H "Content-Type: application/json" \
  -d '{
    "jsonrpc": "2.0",
    "method": "list",
    "params": {},
    "id": 1
  }'
```

> [!NOTE]
> **"Interface" means two different things depending on the service type.**
> For a WASM component, an interface is a WIT-exported namespace of
> functions — part of the component itself, in the WASM component-model
> sense. For a TCP or container service, there is no component to export
> anything: "interface" here just names one of possibly several endpoints
> the substrate registers for the same backing `(host, port)` or process —
> closer to "a named auxiliary port" (e.g. a metrics or readiness port
> alongside the main one) than to a WASM interface. Both senses share the
> same `--interfaces` flag and the same hostname `-i<hash>` segment because
> the mechanism that registers and resolves them (`EndpointRegistry`) does
> not need to know which sense applies — but a reader should not assume a
> TCP/container "interface" means the same thing a WASM one does.
>
> When a service declares exactly one interface -- including via
> `--interfaces` left blank, which `roymctl svc deploy` (any of `--wasm`,
> `--tcp`, `--image`) treats as "one interface, name it for me" -- the
> destination resolves it automatically; a hostname can omit `-i` too, and
> gets the same answer. That single, unnamed interface is always called
> `default`, not `""` or `main` -- both other spellings existed briefly, in
> different code paths, before being unified.

#### Deploy a WASM Component
Only `roymctl` can sign as the claimed substrate's controller (see the note
above) -- the client gateway has no way to present that identity, so this is
not a `curl` example:
```bash
roymctl --dir <DIR> --as owner svc deploy \
  --svc-id did:key:my-app-did \
  --interfaces my-interface:v1 \
  --wasm ./app.wasm
```

##### Declaring Publication Visibility (ADR-0018)

`svc deploy` publishes nothing by default. Whether the service's endpoint
record reaches the community registry, and how far, is a declaration, not a
side effect of which flags happened to be passed:

```bash
roymctl --dir <DIR> --as owner svc deploy \
  --svc-id did:key:my-app-did \
  --interfaces my-interface:v1 \
  --wasm ./app.wasm \
  --identity my-service-key \
  --visibility internal
```

`--visibility` is one of `public` (registered and propagated to parent
registries), `internal` (registered with this substrate's community
registry only — the value a multi-substrate app's own members need to
resolve each other, not `public`), or `private` (never registered; the
default when neither `--identity` nor `--master` is given). `public`/`internal`
require `--identity` or `--master`, since only the service's own
key can sign a record the registry will admit; a mismatched
`--identity`/`--svc-id` pair is refused before anything is built. **Once
`--identity` or `--master` is given, `--visibility` has no default and must
be stated explicitly** — a deploy that could sign a record but was not told
whether to publish it is refused rather than silently deploying unpublished.
`--record-out <path>` writes the signed record to a file instead of (or as
well as) handing it to the substrate, for sharing a `private` service's
record out of band with `SyneroymClient::new_with_record`.

**A mailbox.** `--mailbox <node-did>` names a mailbox for the service
([ADR-0026](decisions/0026-receiver-chosen-mailbox.md)): the node DID of the
mailbox host, which serves it on interface `mailbox`. The record then
carries the mailbox and a mailbox key derived from the service master, and
the deploy call carries the private half to the substrate. It needs
`--visibility public`, and `--master` (or `--identity` together with
`--instance-certificate`). `--mailbox auto` keeps the mailbox that the
current record of the service names, or else picks one of the open mailboxes
that `--registry-url` lists (`GET /mailboxes`). That registry must be the one
this substrate publishes to, and roymctl refuses a known difference. The
service receives
a message that waited at its mailbox only for the methods it lists:
`--mailbox-method <interface>#<method>` (repeat it for more; it needs
`--mailbox`). Conversation `deliver` and `group-push` are always accepted. An
entry may not name a node or platform interface (`orchestrator`, `security`,
`supervisor`, `mailbox`, or one of the native capabilities such as
`data-layer`). A method that is not listed gets a signed `not_eligible`
receipt, so a call that a guest queued to it with `enqueue` is dead-lettered
as soon as it is deposited, instead of being retried directly for about ten
hours. When a service is undeployed, or redeployed with another mailbox or
with none, the substrate removes the old queue on a best-effort basis (a
mailbox that cannot be reached keeps it until its queue lifetime ends).
`--mailbox-passport <file>` gives the mailbox host's passport for this
service's owner (see section 5.6). The child token is signed with `--as`,
which must be the passport's owner, and it needs `--mailbox`. A deploy without
the flag removes a child token stored by an earlier deploy.
`--cert-expires-hours
<N>` (1 to 720, default 24) sets the lifetime of the instance certificate
`--master` issues; use a long one for a substrate that sleeps. It cannot be
combined with `--instance-certificate`. `roymctl registry register` signs a
record without a mailbox, so it refuses a service whose current record in the
registry names one: redeploy the service to change its record.
`roymctl identity certify-instance --expires-hours` accepts 1 to 720 too.

An app deployed through a `SynAppManifest` declares the same thing per
service, in TOML (`ServiceSpec`'s `config` is flattened, so `visibility`
sits directly under the service, like `fdae` above):
```toml
[services.my-svc]
visibility = "internal"
```
Omitting it means `private` — a member with no declaration is deployed but
never published, and a cross-node call to it fails to resolve. A logical
service's `topology_visibility = "open"` (ADR-0022 §5, below) still needs a
registered `visibility` for an outside caller to actually reach any of its
members.

Two more per-service settings sit next to `visibility` and apply to every
member of the service. `mailbox` is a node DID or `auto` (one of the open
mailboxes of `--registry-url`, pinned in the plan at the first deploy and kept
by every later deploy of the instance), and only a `public` service may set
it. `instance_cert_expires_hours`
is the lifetime of each instance certificate, from 1 to 720. Both need
`app deploy --mint-masters` (or the supervisor): nothing else signs the record
or issues the certificate, so `app deploy` refuses a manifest that sets them
without it. `app deploy --mailbox <service>=<node-did>` (or `<service>=auto`)
sets or overrides the mailbox of one service from the command line. A
supervisor pins `auto` itself at `submit`, from its own node's
`substrate.registry_url`, and `roymctl supervisor status` shows the mailbox of
each member. `mailbox_methods =
["<interface>#<method>", ...]` lists the guest methods that accept delivery
from the mailbox (at most 64; `app deploy` accepts the list with no
`mailbox` and warns, `svc deploy --mailbox-method` needs `--mailbox`; see
above). In the Roym manifest, `obligation` and `inbox` each list
`mailbox_methods` for their `invoke` interface; both are public and may be
deployed with a mailbox.

##### Declaring an FDAE Policy (Row/Column-Level Security)

Any deployed service (WASM, TCP, or container) may declare a `config.fdae`
block naming a declarative ReBAC policy document, validated at deploy:
```toml
[services.my-svc.fdae]
policy = "fdae-policy.json"
```
A bare path is read **client-side** and the document travels inside the
deploy call — the same treatment a bare `source` already gets for a Wasm
component. That is what lets a deploy against a remote substrate work
with nothing pre-staged on it.

Like `source`, a relative path resolves against **your shell's working
directory**, not the manifest's location — so run `roymctl` from the
directory the paths are written relative to (usually the app's root).

To point at a document the substrate already holds instead — a large or
shared asset, or an operator-managed policy directory — say so explicitly
under the same key:
```toml
[services.my-svc.fdae]
policy = { remote_path = "/etc/syneroym/policies/guild.json" }
```
That path is resolved on the substrate's side, relative to its working
directory, under a path-traversal guard. `config.schema` (the JSON Schema
validating `custom_config`) takes exactly the same two forms.

In a raw `deploy` JSON-RPC call's `config`, the two arms are tagged:
```json
"config": { "env": [], "args": [], "custom_config": null,
            "fdae_policy": { "inline": "{\"version\":\"fdae/v1\", ...}" } }
```
```json
"config": { "env": [], "args": [], "custom_config": null,
            "fdae_policy": { "path": "/etc/syneroym/policies/guild.json" } }
```
Either way the document itself
must be **JSON** (ADR-0017's own examples are YAML for readability only; the
compiler is `serde_json::from_str`). A malformed or schema-invalid policy is
a hard deploy failure, so an author finds out at deploy time, not the first
time a caller is unexpectedly denied. A service with **no** `fdae` block is
unfiltered — every row and column reachable exactly as before FDAE existed
(ADR-0017 §2.1's default-absent). See
[ADR-0017](decisions/0017-fdae-policy-schema-and-compilation.md) for the
policy schema itself.

#### Translating Text from a Roym Service (`syneroym:translation`)
A component can ask the host to translate a text through the `syneroym:translation` WIT import (`crates/wit_interfaces/wit/translation/translation.wit`). In Rust, an app written against `syneroym-app-host` calls the `AppTranslation` trait on its host handle: `supported_targets()`, `detect_language(text)` and `translate(text, source_lang, target_lang)`. The WASM build and the native build call the same host functions, so they answer the same. The node has no engine in this version: `supported_targets()` is empty, and the other two calls fail with `unavailable`. A translation is for display only. Never put one into a record that is signed. See [ADR-0029](decisions/0029-machine-translation-host-interface.md).

Every Roym component imports the interface, and a component that imports it needs a substrate that provides it. A new component copies the pattern of the existing six: the `import` in its `world.wit`, a link `wit/deps/translation/translation.wit` to the shared file, the `translation` feature of `syneroym-wit-interfaces`, and the `with:` entry in its `generate!`.

#### Calling Another Service from a WASM Component (Universal Proxy)
A deployed WASM component reaches another service — local or on another node —
through the `syneroym:proxy/proxy` WIT import, without knowing where the target
actually lives:
```wit
import syneroym:proxy/proxy@0.1.0;
// call: func(target: call-target, interface: string, method: string, params: string, options: option<call-options>) -> result<string, proxy-error>;
// call-all: func(calls: list<call-request>) -> result<list<result<string, proxy-error>>, proxy-error>;
```
`target` is `call-target::service(did)` or `call-target::dependency(name)`,
`interface` is a WIT interface name the target registered at deploy time, and
`params`/the success value are JSON text — the callee binds them against its real
WIT signature, so the call is typed at the dispatch boundary even though the wire
is JSON-RPC. Set `options.idempotent = true` only for calls safe to retry on
transport failure; a callee-returned error is never retried. A component cannot
use this import to reach *another* service's native capabilities (`data-layer`,
`vault`, `app-config`, `blob-store`, `messaging`) — that's refused with
`permission-denied` — only its own, via its regular host imports.

##### Batched Outbound Calls (`call-all`)
When a component must fan out to multiple services (for example, querying several
exchanges during federated search), calling `proxy.call` sequentially can hit
the guest's 5s epoch deadline, because a plain `call` counts all elapsed
wall-clock wait time against the budget. The `exchange` service performs federated
search this way through the `syneroym-roym-federated-query` library, and node
operators should keep `call_all_max_concurrency >= 8` while users may add up to
8 exchanges.

`proxy.call-all` accepts a list of `call-request` records and dispatches them
concurrently on the host:
```rust
let requests = vec![
    CallRequest {
        target: CallTarget::Service("did:key:exchange-a".to_string()),
        interface: "syneroym-roym:exchange/api@0.1.0".to_string(),
        method: "invoke".to_string(),
        params: json!([json!({ "method": "exchange.search", "params": { "query": query_json } }).to_string()]).to_string(),
        options: Some(CallOptions {
            protocol: None,
            idempotent: false,
            timeout_ms: Some(3000),
            routing_key: None,
            idempotency_key: None,
        }),
    },
    CallRequest {
        target: CallTarget::Service("did:key:exchange-b".to_string()),
        interface: "syneroym-roym:exchange/api@0.1.0".to_string(),
        method: "invoke".to_string(),
        params: json!([json!({ "method": "exchange.search", "params": { "query": query_json } }).to_string()]).to_string(),
        options: Some(CallOptions {
            protocol: None,
            idempotent: false,
            timeout_ms: Some(3000),
            routing_key: None,
            idempotency_key: None,
        }),
    },
];

let outcomes = proxy::call_all(&requests)?;
for (idx, outcome) in outcomes.into_iter().enumerate() {
    match outcome {
        Ok(reply_json) => { /* process reply */ }
        Err(err) => { /* individual call timed out or failed */ }
    }
}
```

Key semantics:
- **Input order preserved:** Outcomes are returned in the exact order of the input list.
- **Bounded limits:** The host caps batches (defaults: at most 16 calls per batch, at most 8 calls in flight concurrently, per-call timeout defaults to 5s and is capped at 10s, total batch timeout capped at 15s). A batch exceeding 16 calls is refused immediately with `proxy-error::unsupported-target`.
- **Node-wide waiter limit:** At most 4 guest instances across the entire node may wait in `call-all` simultaneously. If the node waiter limit is reached, `call-all` refuses immediately with `call-all busy`.
- **Epoch deadline credit:** Time spent waiting inside `call-all` is credited toward the guest's epoch deadline (up to one total batch timeout allowance per guest call). A slow batch does not exhaust the guest's 5s execution budget. By contrast, a plain `call` still counts all elapsed wall time against the budget.

#### Caller Identity, Tracked Outbox Calls, and Retriable Errors

- **`syneroym:invocation` (`crates/wit_interfaces/wit/invocation/invocation.wit`):**
  - `caller() -> caller-origin`: tells the guest whether the current call arrived via `internal` local dispatch, over the network as `verified(string)` (caller master `did:key`), or `anonymous`.
  - `delivery() -> option<delivery-info>`: returns `{ mailbox, stored-at-secs }` when a call came through a receiver mailbox, and `none` for direct or internal calls.
  - `service-id() -> string`: returns this guest's own member master DID as owned by the host and router.
- **`syneroym:proxy/queued` (`crates/wit_interfaces/wit/proxy/proxy.wit`):**
  - `enqueue-tracked(target, interface, method, params, key, options)` queues an offline-capable call with `queue-options` (`deposit-first` skips the initial direct attempt when the receiver has a mailbox; `retry-until-secs` keeps retrying an unreachable receiver past the attempt budget until that time) and keeps status rows.
  - `queued-status(key)` reads the current `queued-state` (`pending`, `deposited`, `delivered`, `rejected`, `given-up`), `receiver-mailbox` (`mailbox(did)`, `no-mailbox`, `unknown`), and up to 16 deposit proofs. Limits and retention (16 proofs, 20,000 status rows per service, 14-day retention after completion) are documented in [Limits and Budgets](system-architecture.md#limits-and-budgets).
- **Retrying later (`-32089`, `CALL_RETRY_LATER_RPC_CODE`):** A guest may answer JSON-RPC error code `-32089` only when it has made no lasting state change. `wasm_guest_error_code` in `crates/rpc/src/proxy.rs` forwards `-32089` (every other guest error becomes `-32603`), the router's `call_dedup` fence releases the key without saving a record, the outbox retries (`Disposition::Retry`), and the mailbox puller leaves the message unacknowledged (`Handled::NoAck`) so the next pull runs it again.

#### Deploy a TCP Service (Passthrough)
```bash
roymctl --dir <DIR> --as owner svc deploy \
  --svc-id did:key:my-tcp-service \
  --interfaces default \
  --tcp localhost:8080
```

#### Deploy a Container Service (Podman)
```bash
roymctl --dir <DIR> --as owner svc deploy \
  --svc-id did:key:my-container-service \
  --interfaces default \
  --image docker.io/library/nginx:alpine \
  --port default:80:8080 \
  --volume html:/usr/share/nginx/html
```
`--port` is repeatable: `interface:container_port[:host_port][:protocol]` —
leaving `host_port` empty (e.g. `default:80`) lets Podman pick one
dynamically. `protocol` is `tcp` (default) or `udp`, but only `tcp` mappings
are reachable through the substrate's own routing today; a `udp` one is
still published by Podman on the host, it just isn't reachable through
`roymctl`/the client gateway. Each interface name must also appear in
`--interfaces`.
`--volume` is repeatable: `host_path:container_path` — Docker-style mount
options like a trailing `:ro` are not supported. In-volume file
materialization (see below) has no CLI flag yet; use a `SynApp` manifest's
`files` list instead (below).

##### Mounting Configuration Files into a Container

Many off-the-shelf images read their configuration from a file rather than
from environment variables (which is all `custom_config` gives them — it is
flattened into `-e KEY=VALUE`). Such a service is deployed by giving the
volume a `files` list; the substrate writes each entry into the volume
before the container starts:

```json
"volumes": [
  {
    "host_path": "conf",
    "container_path": "/etc/nginx/conf.d",
    "files": [
      {
        "relative_path": "default.conf",
        "content": { "inline": "server { listen 80; }" }
      }
    ]
  }
]
```

`content` takes the same two arms as `fdae_policy` above — `inline` for a
document carried in the deploy call, `path` for one the substrate already
holds. In a `SynApp` manifest the client resolves a bare path for you:

```toml
files = [ { relative_path = "default.conf", content = "./nginx.conf" } ]
```

Three behaviors worth knowing:
- A volume with a non-empty `files` list is mounted **read-only** — it is
  configuration the substrate owns, not scratch space.
- Such a volume is materialized fresh on every deploy, so a file dropped
  from the manifest disappears from the mount.
- A volume with an empty `files` list is left alone entirely — an empty,
  writable directory on first deploy, and untouched on later ones, so a
  container's own data survives a redeploy. The one edge this leaves: if a
  volume *had* files and a later deploy drops the list, the old files stay
  on disk and the mount reverts to writable. Use a different `host_path`,
  or undeploy first, when converting a config volume back to scratch.

#### Developing Podman Services Locally
When developing a Podman container service for Syneroym:
1. **Rootless:** Syneroym prefers rootless Podman, so make sure the container can run rootless. The substrate calls the host's `podman` command and does not check the mode.
2. **Build:** Build your image locally (`podman build -t my-app:latest .`).
3. **Reference:** During the orchestrator `deploy` call, reference `localhost/my-app:latest` or `docker.io/library/nginx:alpine` in the `image` field.
4. **Debug:** Use standard tools (`podman ps`, `podman logs <container-id>`) on your host to inspect the container if it fails to bind or start via the orchestrator.

#### Deploying a Multi-Substrate App (`roymctl app deploy`)

The deploy warns for each public service that lists `mailbox_methods` and is deployed with no mailbox: "`<service>` has no mailbox; callers reach it only while it is online". The deploy still succeeds. Only a public service can have a mailbox, and without one the list has no effect.

A `SynApp` manifest's services can each declare which substrate they run
on, so one app can span more than one operator-controlled node (M05A Slice
A3). A manifest with no `[placement]` at all keeps working exactly as
before — every service goes to the substrate the deploy was aimed at.

Placement names an **alias**, never a bare DID — the alias is what lets the
same manifest deploy against different operators' fleets. The alias is
resolved against a **substrate inventory** file, `<roymctl --dir>/substrates.toml`
by default (override with `--inventory`):

```toml
# substrates.toml
#
# Precondition: every substrate listed here must publish and resolve
# endpoint records through the SAME registry namespace -- one shared HTTP
# registry, or BEP0044 DHT enabled on all of them. A substrate publishes
# through its own configured registry, not through the api_url below, and
# nothing on the wire reports which one that is, so roymctl cannot check
# this before deploying -- it only warns afterward if a member doesn't
# resolve.
[substrates.edge-1]
did = "did:key:z6MkExampleNodeA"
# How roymctl reaches this substrate; overrides the global --api-url.
# NOT the registry this substrate publishes into, and unrelated to
# --registry-url (below), which is where member master anchors go.
api_url = "http://localhost:7961"
# Local identity to act as against this substrate; overrides --as.
identity = "operator"
# Signed CapabilityToken JSON (see `identity issue-grant`); overrides
# --ucan. Requires `identity` above. The grant needs orchestrator/deploy,
# orchestrator/undeploy, AND orchestrator/status together: a failed
# deploy's own rollback path calls undeploy with the same caller, and
# --mint-masters calls resolve-instance-identity (status-gated) before
# every deploy.
ucan = "grants/edge-1.json"
# Optional. Service types this substrate can run. Absent = unconstrained
# (nothing reports this over the wire, so it is operator-declared).
capabilities = ["wasm", "tcp"]

[substrates.edge-2]
did = "did:key:z6MkExampleNodeB"
identity = "operator"
capabilities = ["wasm", "container"]
```

A manifest names these aliases with `[placement]`, at the manifest level
(the default) or per service (the override):

```toml
id = "syneroym:guild-app"
version = "0.1.0"

[placement]
substrate = "edge-1"

[services.frontend]
service_type = "wasm"
source = "frontend.wasm"

[services.backend]
service_type = "wasm"
source = "backend.wasm"

[services.backend.placement]
substrate = "edge-2"
```

Deploying resolves every alias, connects to each substrate (failing clean,
before any deploy call, if one is unreachable or the inventory doesn't
define it), and applies one deploy call per (service, substrate):

```bash
roymctl --dir <DIR> --as owner app deploy guild-instance-1 guild-app.toml \
  --mint-masters --registry-url http://localhost:7961 \
  --inventory substrates.toml
```

What's different from a single-substrate deploy:
- **Partial failure does not roll back.** If some services deploy and
  others fail (a substrate goes down mid-run, say), the app is left
  `DEGRADED` and the command exits non-zero, naming exactly which services
  failed and where. Re-running the same command **resumes** — it skips
  whatever already landed and only retries the failures.
- **Moving a service to a different substrate is refused**, not silently
  relocated: undeploy it from the old substrate first (the error names both
  substrates and the service id to remove), *then* clear the placement
  record with `roymctl app forget <instance> --service <name>` — the error
  names this step too. `svc remove` only stops the instance; it has no
  concept of an app instance or a journal, so it can't clear the
  bookkeeping the refusal reads, and skipping `app forget` leaves the next
  deploy hitting the identical refusal. Once both steps are done, redeploy.
  Otherwise the old instance would keep running and keep republishing its
  endpoint record — a live conflict with the new one.
- **A fully-placed app needs no `--substrate`/`substrate.key`** — the
  default substrate is only touched by a service with no placement.
- **Every substrate in the fleet must share one registry namespace** (or
  all run the BEP0044 DHT). This can't be checked before deploying — a
  substrate publishes only through its own configured registry, which
  nothing on the wire reports — so after a multi-substrate deploy,
  `roymctl` probes every member through every `api_url` it was given and
  **warns** (does not fail) if one doesn't resolve there. Fix by pointing
  every substrate's `[substrate] registry_url` at the same registry.
- **Deleting `deployments.db` may be needed after upgrading**: the journal
  schema changed in place (pre-release, no migration ladder) — an older
  database's `deployment_actions` table is missing the columns this slice
  added.

#### Operating an App with a Supervisor (`roymctl supervisor`)

The **App Supervisor** (M05A Slices A5b/A5c,
[ADR-0021](decisions/0021-binding-propagation-and-app-supervisor.md) §8) is a
substrate role that holds desired state for the app instances it manages and
**reconciles it on a resident loop**, on top of answering direct RPC calls
over its own `supervisor` interface. Two postures exist for who deploys and
renews certificates: manual (`roymctl app deploy`, described above) or
supervised (`roymctl supervisor …`, below). Pick one per app instance; a
supervisor's `submit` and a plain `app deploy` are not meant to alternate
against the same instance.

##### Enabling the role

```toml
# substrate.toml
[roles.supervisor]
poll_interval_secs = 30       # the resident loop's tick period
db_name = "supervisor.db"     # desired state, journal, alerts, and remediation -- one file
max_restart_attempts = 3      # bounded restart-in-place ceiling per service (see "Remediation" below)
restart_backoff_secs = 30     # minimum wait between two restart attempts for one service --
                               # equal to poll_interval_secs by default, so at defaults a
                               # service is restarted at most once per pass, deliberately
alert_topic = "supervisor/alerts"  # MQTT topic prefix; see "Alerts over MQTT" below
master_backup_dir = "master-backups"  # relative to app_data_dir; see below
renewed_cert_expires_hours = 4        # default lifetime of the instance certificates this supervisor
                                      # mints -- the first one and every renewal -- for a service
                                      # without its own `instance_cert_expires_hours`; see below
max_renewals_per_pass = 5             # ceiling on renewals attempted in one pass
master_anchor_refresh_interval_secs = 43200   # 12h; anchors stop verifying after 24h
topology_document_not_after_secs = 3600       # 1h; how long a signed Tier-2 topology
                                               # document stays usable after signing --
                                               # see "Resolving an app's logical service
                                               # from outside it" below
topology_document_cache_ttl_secs = 300        # 5m; advisory re-ask interval carried
                                               # inside the signed document
```

##### The resident loop

Every `poll_interval_secs`, the loop sweeps every non-paused, non-retired
instance: a health poll, then a **filtered** redeploy of only the services
that changed since the last fully-landed plan or that never landed at all
(never a full redeploy of everything on every pass), then one bounded
restart attempt for any landed service the sweep found not running. A pass
that outruns the interval drops the tick it overran rather than queuing a
burst.

**Remediation is restart-in-place only, and only for a landed service found
not running.** A declared readiness probe failing (`ProbeFailing`) is
alert-only — there is no way today to tell "still starting" from "genuinely
broken" (`HealthCheck` has no initial-delay or failure-threshold field), so
restarting on it would burn the attempt budget on a service that was never
actually broken. A substrate that does not answer at all
(`SubstrateUnreachable`) never triggers a restart either — restarting cannot
fix a substrate the loop cannot reach. After `max_restart_attempts`, a
service goes **terminal**: the loop stops restarting it, an alert
(`RemediationExhausted`) names the way out, and only `supervisor
force-reconcile` or `supervisor adopt` clears the terminal flag (both start
fresh) — an out-of-band recovery (an operator
restarting the container themselves) still clears it the ordinary way too,
through the next healthy sweep.

**A resubmit that would move an already-landed service to a different
substrate is refused, permanently — the loop never retries it.**
Relocating a running member safely needs an `undeploy` on the old substrate,
an ordering rule between that and the new deploy, and durable retry across
both — none of which exist yet, so the supervisor refuses rather than risk
two live copies of one member. The manual path today: `svc remove` on the
old substrate, `roymctl app forget` to clear the stale placement record,
then resubmit.

**A service the resubmitted plan no longer names is never undeployed.** The
loop raises `OrphanedService` and leaves it running — undeploying a stateful
service because a manifest was edited is destructive, and `retire` is
deliberately not a teardown either. Remove it by hand (`svc remove`) if
that is what you actually want.

##### Unattended certificate renewal

The same pass also **renews instance certificates**. Each pass, any member
whose installed certificate is inside the last 25% of its lifetime is
reissued: the supervisor mints a fresh certificate from that member's master
in its own vault, installs it with the `renew-cert` verb — a
certificate-only write, no reinstall, no artifact over the wire — and then,
only if that member's `rotation_policy` is `restart-on-rotation`, restarts
it. A failure at any step skips the remaining steps for that member and is
retried on the next pass; it never fails the rest of the instance.

**A restart-on-rotation failure gets its own alert.** If the mint and
install both land but the restart itself fails, the certificate is not
stalled — the health poll sees a fresh window on the very next pass, which
would otherwise clear a `CertificateNearExpiry`/`CertificateExpired` alert
right out from under the real problem. This case raises
`RotationRestartPending` instead, backed by a persisted marker independent
of the certificate window, and it is retried every pass (regardless of
whether the member is due for renewal again) until the restart actually
succeeds.

At most `max_renewals_per_pass` members are renewed in one pass. Renewal is
the one loop task whose work always arrives all at once. Every member of an
instance is minted in the same call, at the same lifetime. So they all reach
their near-expiry window in the same pass, every cycle. The remainder rolls
to the next pass. The near-expiry window is hours wide against a 30-second
tick, so there is a lot of room.

**Two different certificate lifetimes, for two different purposes.**
`renewed_cert_expires_hours` (4 hours) is what the *supervisor* mints by
default, for its first certificate and every renewal alike, so a managed
member has one lifetime for its whole life. A service can set its own with
`instance_cert_expires_hours` in the manifest (1 to 720); the supervisor then
uses that value for the first certificate and every renewal of its members. Short is affordable precisely because renewal
is automated, and it bounds what a leaked instance key is worth. Separately,
every substrate enforces a **30-day ceiling** on any instance certificate
offered to it, on `deploy` and `renew-cert` alike. That is a backstop
against an unbounded mint, not a policy: `roymctl svc deploy
--expires-hours`'s own attended-posture default (24h), and any reasonable
manual cadence, are nowhere near it.

> **The restart trade, stated plainly.** The supervisor's vault is locked
> after every restart — the KEK arrives by `roymctl kek inject` and does not
> survive one — and nothing renews while it is locked. With
> `renewed_cert_expires_hours = 4`, the window to re-inject the KEK before
> managed members start failing handshakes closed is **between roughly 1 and
> 4 hours**, not the 24 it used to be: a member expires 4 hours after *its
> own last renewal*, not 4 hours after the restart, so a restart landing at
> the start of a member's near-expiry window leaves about an hour. The
> `VaultLocked` alert fires on the first pass that finds a member due for
> renewal with the vault shut, once per affected member, and its text names
> the KEK injection step. Treat it as page-worthy, not informational.

##### Master anchors are refreshed on the same tick

A master anchor stops verifying at every consumer 24 hours after it was
signed, and every certificate that master issues is unusable on the wire
without one. The loop republishes each managed master's anchor when
`master_anchor_refresh_interval_secs` (12 hours, 2× margin) has elapsed
since the last successful publication — evaluated on the ordinary pass tick
against a persisted fact, not on a timer of its own. It needs
`substrate.registry_url` configured on the supervisor's node; without one
the supervisor holds no anchor writer at all, since an anchor published
nowhere is worse than none.

The read-modify-write this performs has no compare-and-set behind it. It
does not need one under the topology this tree supports: mint-in-place means
exactly one vault ever holds a given master, and `export-master`/
`import-master` move a *file*, not concurrent live access — so there is
structurally one writer. Running two supervisors over one imported master
would break that assumption; it is not supported today.

##### Revoking one member's instance key

```bash
roymctl --substrate <supervisor-node-did> supervisor revoke-instance \
  guild-instance-1 guild-instance-1/frontend
```

Two writes in one action, because either alone is not a revocation. First
the member master's anchor gains that member's derived instance DID as a
`retired` entry, effective now, so every handshake presenting that key fails
from then on. Second, the placement is recorded revoked locally, so **nothing
re-certifies it on any write path — the resident loop's renewal, `submit`,
and `force-reconcile` alike**. Without the second half, the very next
ordinary resubmit would silently mint a fresh certificate and reinstate the
key you just revoked.

Scoped to one member, not the whole instance: everything else keeps
reconciling, and an `InstanceRevoked` alert names the skip on every pass
that would otherwise have touched it. Deliberately not a teardown either —
the member's process keeps running until you issue `svc remove` (or
`supervisor retire`) separately.

There is no un-revoke verb. Bringing a revoked member back under management
needs a decided semantics for removing a DID from an anchor's revoked list,
which this milestone does not settle.

##### Custody: the supervisor mints its own member masters

Unlike `roymctl app deploy --mint-masters`, which mints into files under the
*operator's* `--dir`, the supervisor mints each member master **directly
into its own encrypted vault** and never receives one over the wire — there
is no `--upload-masters` flag and no unmastered submit path. This is why:
no client in this tree can produce the end-to-end encrypted transport
(`?enc=`) a key would need to cross the wire safely, so the design keeps the
key off the wire entirely rather than sending it plaintext. See
[ADR-0020](decisions/0020-stable-logical-service-identity.md)'s 2026-08-01
amendment for the full reasoning.

**The vault is locked until you inject a KEK, and the KEK does not survive a
restart.** Boot order matters:

```bash
# 1. Boot the substrate (the supervisor role starts, but its vault is locked --
#    a startup warning names the fix).
# 2. Inject the KEK -- required before the FIRST submit, and again after
#    every restart:
roymctl --substrate <supervisor-node-did> --as <owner> kek inject <64-hex-chars>
# 3. Now `supervisor submit` can mint.
```

A member master minted this way is **not backed up automatically**. The
moment `submit` mints one, it prints the DID and the export command:

```bash
roymctl --substrate <supervisor-node-did> supervisor export-master member-guild-instance-1#frontend-0
# -> Wrote master 'member-guild-instance-1#frontend-0' to <supervisor's app_data_dir>/master-backups/member-guild-instance-1#frontend-0.key
```

> **The vault-key name changed shape in M05A Slice A5e.** Before A5e, a
> member master's computable name was `member-<app-instance-id>-<service-
> name>-<index>`; A5e changed the `app-instance-id`/`service-name` boundary
> to `#` (`member-<app-instance-id>#<service-name>-<index>`) to close a
> collision between two different (instance, service) pairs that could
> otherwise stem to the identical name. `get_or_mint` finds nothing under
> the new name for an instance deployed before this change, so its **next
> submit re-identifies every member with a fresh master DID** rather than
> failing — the old master, its anchor, and its `revoke-instance` rows are
> left behind, orphaned. Pre-release policy accepts this the same way it
> accepts every other in-place schema change (no migration, no compat
> shim); if you have a real deployment predating A5e, back up and
> re-`import-master` each member under its new name (or just accept the
> re-identification) before its next submit.

That path is on the **supervisor's own host** — collecting the file from
there (a mounted volume, a backup agent, `scp`) is the operator's own
arrangement, the same "operator duty this milestone documents rather than
automates" `app deploy`'s masters already are. `import-master` is the
reverse: place an A0-A4 deployment's `<dir>/identities/member-*.key` into
that same `master_backup_dir`, then ask the supervisor to adopt it by name.
Neither verb ever carries key bytes in its request or response — only a
name (in) or a path (out).

##### Custody: the app instance also has a master of its own (M05A A7)

Beside every member master, the vault also holds one key per **app
instance** — its own master DID, distinct from any member's and from the
supervisor node's own identity. It is minted (or, on every later `adopt`,
resolved) the moment you `adopt` the instance, under the computable name
`app-<app-instance-id>`:

```bash
roymctl --substrate <supervisor-node-did> supervisor adopt guild-instance-1
# -> Adopted 'guild-instance-1' at generation 1.
#   app master: did:key:... -- back it up with `roymctl supervisor export-master app-guild-instance-1`
```

`roymctl supervisor status` reports it too, once adopted:

```bash
roymctl --substrate <supervisor-node-did> supervisor status guild-instance-1
# -> { ..., "app_master_did": "did:key:...", ... }
```

**It is not backed up automatically, exactly like a member master.**
`export-master`/`import-master` move it by the same name `adopt` printed —
neither verb changed shape for this: they already took a bare name, and
`app-<app-instance-id>` is simply one more name they accept.

> **An instance adopted before this slice gets its app master at its
> *next* `adopt`, and nowhere else** — not on `submit`, `force-reconcile`,
> a loop pass, or `status`. Until then, `status` reports `app_master_did`
> absent, the same way `member_master_name`'s A5e boundary change reads on
> an instance that predates it: pre-release, no migration, and the visible
> cost is one generation bump, which is what `adopt` already means.

**Handover order: `import-master` before `adopt`.** Moving an app instance
to a new supervisor follows the same sequence as any other handover
(`submit`, `import-master`, `adopt`), but for the app master the order
matters. Running `adopt` *before* `import-master` mints a **second**
app identity under the same name — the generation fence does not catch
this, since it fences two writers over *one* record, and a wrong-order
adopt produces two records that never meet. Re-running `adopt` after the
correct `import-master` repairs it: `adopt` always resolves-and-records
from whatever the vault currently holds, so the row ends up agreeing with
the vault either way — just later than necessary if the order was wrong.

**What this DID is for.** The Logical Service Discovery Overlay
(ADR-0022) resolves it in two tiers: Tier 1 (the app DID → the supervisor
holding it) is the resident loop's own periodic publish to
`substrate.registry_url`, once this instance is adopted; Tier 2 (one
logical service → its current member set) is the `supervisor resolve`
verb documented below, and `roymctl app resolve` is the outside caller's
own path into it. Tier 3 (a member DID → an address) is the ordinary
registry lookup every other DID in this system already goes through.
`status`'s `app_record_expires_at` field reports how long the Tier-1
record has left before it needs another refresh.

##### The grant a supervisor needs on every substrate it manages

The supervisor's own credential against each managed substrate travels
inside `submit`'s `inventory-json` (an alias's resolved `CapabilityToken`,
not a local file path — meaningless once it crosses the wire). Nothing
issues this grant automatically; an operator mints it once per managed
substrate, audienced to the **supervisor node's own DID** (the identity it
presents when it connects out, per ADR-0021 §8 — it is a client of
substrates, not a server to services):

```bash
roymctl --dir <DIR> --as <managed-substrate-owner> identity issue-grant \
  --from <managed-substrate-owner> \
  --to did:key:<supervisor-node-did> \
  --with "substrate:did:key:<managed-substrate-did>" \
  --can orchestrator/deploy \
  --expires-days 30 > grants/supervisor-deploy-on-edge-1.json
# Repeat with `--can orchestrator/status` for a second token.
```

`issue-grant` writes the signed token to standard output (redirect it, as
above) and takes **one** `--can` per token. The supervisor needs both
abilities on every managed node (see below), but the inventory carries one
token per node alias, so a single token with both abilities cannot be made
from the command line yet. This is tracked in
[deferred-backlog.md](planning/deferred-backlog.md).

**Both abilities, node-wide, not app-scoped.** `claim-app-instance`/
`release-app-instance` need `orchestrator/deploy`; `resolve-instance-identity`
(certification, on the path of every deploy the supervisor performs) and
`app-instance-management-of` (`adopt`'s read half, before any claim exists
to match ownership against) need `orchestrator/status` instead — the two
abilities are deliberately flat, so holding one does not cover the other.
An app-scoped selector is not enough either: claiming or releasing an app
instance is a node-scoped act, because the instance spans services.

> **A node-wide-granted supervisor that is not a member's recorded owner
> re-keys it on the first renewal.** `renew-cert` verifies the submitted
> certificate against the *renewing caller's* own derived identity, the
> same rule `deploy` uses — so a supervisor admitted only through the
> node-wide `orchestrator/deploy` grant above, on a member it did not
> itself deploy (adopted but not yet redeployed under its own identity,
> say), installs a certificate for *its own* derived key on that member's
> very next unattended renewal. The previous owner's key is not revoked by
> this; it simply stops being current, silently. Grant node-wide
> `orchestrator/deploy` only to the supervisor that actually owns — or
> will immediately redeploy, and so take ownership of — every member
> on that substrate.

##### Resolving an app's logical service from outside it (ADR-0022 §3)

A caller that is not part of an app instance — a different app, an
operator's own tooling — can still find out who currently answers for one
of that app's logical services, without ever talking to that app's own
supervisor node directly first. `roymctl app resolve` walks all three
tiers:

```bash
roymctl --api-url http://<registry> --as <caller-identity> --ucan <grant.json> \
  app resolve did:key:<app-instance-master-did> backend
# -> app: did:key:...  service: backend
#    mode: Redundant  epoch: 2
#    members:
#      did:key:...
#      did:key:...
```

It looks the app DID up in the registry (Tier 1) to find the supervising
node, fetches that supervisor's signed topology document over `supervisor
resolve` (Tier 2), and verifies the document's signature against the app
DID it resolved in Tier 1 — never against whatever the document itself
claims, and never trusting the connection it arrived over. Turning a
printed member DID into an address is Tier 3, an ordinary registry lookup
unaffected by any of this.

**The document is signed once per `(service, epoch)` and cached in the
supervisor's own memory, not once per request** — a burst of callers
resolving the same service costs one signature, not one per caller. A
caller that has already fetched and verified a document keeps routing
from its own cache — no further network call to the supervisor — until
`topology_document_not_after_secs` after it was signed; a supervisor that
is down does not stop an already-resolved caller from continuing to
route, only from resolving something for the first time.

**`resolve` is gated by a capability, not by `substrate/admin`.** An
operator who owns the supervisor's node already has it (a bare
`substrate/admin` grant covers everything on that node), but any other
caller needs `supervisor/resolve` on `synapp:<app-did>` specifically:

```bash
roymctl --dir <DIR> --as <supervisor-node-owner> identity issue-grant \
  --from <supervisor-node-owner> \
  --to did:key:<caller-did> \
  --with "synapp:did:key:<app-instance-master-did>" \
  --can supervisor/resolve \
  --expires-days 30 > grants/resolve-guild-instance-1.json
```

An unknown app DID and a caller holding no grant for a real one are
refused identically — the error names neither the app's members nor
whether it exists, so a caller with no grant cannot use `resolve` to
probe which apps this supervisor manages.

##### Submitting, adopting, and reading status

```bash
# Compile a manifest and hand it to the supervisor as desired state. The
# supervisor resolves-or-mints its own masters and substitutes them; the
# plan this sends still carries the compiler's fabricated ids.
roymctl --substrate <supervisor-node-did> supervisor submit \
  guild-instance-1 guild-app.toml --inventory substrates.toml

# Claim management: reads the held generation from every substrate the
# instance is placed on and writes held + 1 (ADR-0021 §4). The only minter
# -- a supervisor never self-increments.
roymctl --substrate <supervisor-node-did> supervisor adopt guild-instance-1

# Health, per-service signals, and a delivery note (best-effort synchronous
# push, not a durability guarantee):
roymctl --substrate <supervisor-node-did> supervisor status guild-instance-1

# Active alerts (add --all for the full history including cleared ones):
roymctl --substrate <supervisor-node-did> supervisor alerts guild-instance-1
```

`pause`/`resume` mark an instance in the supervisor's own store without
touching anything on the substrates it manages — `pause` stops the resident
loop from touching this instance automatically, and nothing else; every
other verb stays allowed while paused.

> **Pausing stops renewal too, not just redeploys.** `all_active` (the
> resident loop's own work list) excludes a paused instance entirely, so a
> paused instance gets no health poll, no certificate renewal, and no
> master-anchor refresh — the same "and nothing else" above covers those.
> With `renewed_cert_expires_hours = 4`, every member of a paused instance
> fails its handshake closed within about 4 hours, and its master anchors
> stop verifying within 24 — both silently, since the alert passes that
> would otherwise name it never run either. This did not matter at A5c's
> 24-hour certificates, where a paused instance's operator had a full day
> to notice and reissue by hand; at A5d's default it is a short, real
> clock. Resume before it, or renew by hand with `roymctl identity
> certify-instance` if the pause needs to outlast it.

`release` hands an instance back to
manual operation by clearing the management stamp on every placed substrate
(does **not** undeploy); `retire` does the same and additionally makes the
supervisor's own desired-state row terminal, refusing a later `submit`
until the instance is adopted again. `force-reconcile` re-runs the
mint/certify/apply pipeline against whatever is currently stored — the same
work the resident loop itself does when the instance's plan changes since
the last landed one, run immediately rather than waiting for the next tick.

##### Scaling a service (`replicas`)

```toml
[services.backend]
service_type = "wasm"
source = "backend.wasm"
replicas = 2
```

`replicas` (default `1`) tells the compiler to emit N members of that
service instead of one, each with its own master DID minted through the
same custody path as an unscaled service. Above `1`, the compiled topology
mode becomes `Redundant`: an unkeyed call from another service round-robins
across the members, and a keyed call (a WASM guest passing a routing key)
uses rendezvous hashing so the same key keeps landing on the same member.
`Sharded` mode is not reachable from a manifest yet — it needs a
`ShardingStrategy` surface a later slice adds.

A member is a full peer for every other supervisor mechanic: its own
placement, its own certificate lifecycle, its own restart budget, and its
own row on `supervisor status` (`<app-instance-id>/<service-name>#<index>` —
the `#<index>` suffix is what distinguishes member 1 from member 0 on every
read surface, including the argument `supervisor revoke-instance` takes).
Scaling a service that other services depend on is a **binding push, not a
redeploy**: a resubmit that only changes which member DIDs a dependency
resolves to reaches every dependent member through the same
`write-bindings` path A5c built, with no reinstall and no artifact
re-sent — `roymctl supervisor status`'s `bindings` array shows written vs.
observed epoch converging per dependent member.

**What `replicas` does not do.** All N members of a scaled service still
share one placement (`ServiceSpec.placement` is a single selector), so a
scale-out does not survive losing the node it is placed on — that needs a
placement-selector design a later slice will add, tracked in the deferred
backlog. And **each member is its own `service_id` and therefore its own
database** (`syneroym-data-db` opens one SQLite file per `service_id`):
`replicas` is for **stateless members only**, until M7's state replication
lands. The compiler refuses `replicas > 1` on a service that also declares
a `schema` (the manifest's own marker for "this service uses the structured
data layer"), naming M7 as the reason the refusal will relax. It cannot see
a service that uses the data layer without declaring a `schema` — that
residual case is on the operator to avoid; declaring it whenever a service
does use structured data is what makes the refusal actually catch this.
Above the cap of 16 members, `replicas` is refused outright at manifest
validation, before anything is deployed.

**Convergence, measured.** Two different numbers answer "how long until a
scale-out is actually being called":

- A `submit`-driven membership change applies in-call: the clock starts
  when the RPC is received, and stops when every reachable dependent
  member's `write-bindings` call has returned `Applied`/`NoOp`. Measured
  against a fake substrate answering immediately, this lands in
  microseconds — the write itself, not a poll.
- A change the resident loop discovers on its own (nothing resubmitted)
  waits up to one `poll_interval_secs` (default 30s) before the first push
  is even attempted, since that is when the loop's own diff next runs.

Both are inside ADR-0021 §6's 5-second budget for the first clause
(reachable dependents); the second clause — an unreachable dependent
converging within one poll interval of coming back — is bounded by
`poll_interval_secs` and, until A6 ships durable delivery, by the absence
of an outbox to hold the push in until then. Neither miss implicates the
push model itself, so §6's redesign trigger has not fired; see ADR-0021's
own §6 amendment and ADR-0022 §11, which already draws this line for
callers outside the app instance.

`roymctl supervisor status`'s own `bindings` array is a **third**, slower
number: it reflects what the last health poll observed, so it lags a real
push by up to `poll_interval_secs` even after that push has already landed
-- the operator-facing confirmation, not the write's own latency.

##### Scheduling a service (`schedule`)

```toml
[services.reports]
service_type = "wasm"
source = "reports.wasm"
interfaces = ["scheduled-driver"]

[services.reports.schedule]
cron = "0 3 * * *"
interface = "scheduled-driver"
method = "generate-nightly-report"
# params = "[\"optional\", \"json\", \"args\"]"   # absent sends []
# timeout_ms = 10000                              # default; ceiling is 30000
```

`schedule` tells the supervisor to fire `method` on `interface` on exactly
one member of that logical service, on `cron`'s own cadence — there is no
lease and no cluster scheduler anywhere in this design (ADR-0023 §6); the
supervisor that already owns the instance is the one that decides "when"
and dispatches locally on the substrate that hosts the picked member.
`cron` is a standard five-field crontab expression (`min hour dom mon dow`),
**evaluated in UTC** — there is no per-schedule or per-manifest time zone
setting, so a nightly job written as `"0 3 * * *"` fires at 03:00 UTC
regardless of where the substrate or the operator sits. `interface` must be
one the service's own `interfaces` list already declares; `method` is not
otherwise checked against the deployed component, since the manifest names
an artifact, not a parsed WIT world. At run time the hosting substrate
refuses a tick whose `(service, interface)` pair it has no local endpoint
for, so a schedule naming an interface the component does not actually
export fails fast on that substrate and shows up in `last-error`, instead
of being resolved as if the service lived on some other node. Up to 16
services may declare a schedule per app instance, the same shape and the
same reason as `replicas`'s own cap.

Absent `params` sends an empty positional array to `method`, not `null` —
the same shape the substrate's own `rpc` readiness probe sends a
no-argument guest method. `timeout_ms` (default 10s) is this run's own
budget, and must be between 1ms and the 30s ceiling — a manifest asking
for anything outside that range is refused at validation, rather than
silently clamped. The ceiling exists because the call is awaited inline
inside a reconcile pass that runs app instances one at a time — every
second here is a second every *other* instance this supervisor manages
waits its turn. A budget above the guest's own execution limit (5s,
`dispatch_epoch_timeout_secs`) buys no extra work, only a longer wait on a
substrate that is not answering.

**A missed tick is skipped, never run late.** If this supervisor was down,
paused, or its substrate was unreachable when a tick was due, that
occurrence is gone — the next tick is the retry, not a burst of catch-up
runs on the pass after recovery. A tick still fires if the pass that would
have caught it lands late by no more than the *grace window*: two poll
intervals, or the real gap between this supervisor's last two sweeps if
that is longer. The second half matters in practice — a sweep reconnects
to every managed substrate and routinely takes longer than its nominal
interval, and a window sized only from the configured interval would drop
ticks while the supervisor was awake the whole time. The gap is measured
inside one process, so a restart resets it and downtime never widens the
window. A schedule finer than `poll_interval_secs` (default 30s) collapses
to at most one run per pass, silently — a `cron` firing every 10 seconds
still runs at most once every 30.

**A scheduled run is never queued and never dead-letters.** Unlike a
binding push, a failed or timed-out run does not go through the durable
outbox (ADR-0023 §3): a tick for 03:00 delivered late at 06:00 is work
whose window has already passed, and the next night's tick is a better
retry than a delayed delivery. A failure instead raises a standing
`SCHEDULED_RUN_FAILED` alert (one row per logical service, regardless of
which member's substrate actually ran the failing tick), cleared by the
next successful run.

```bash
roymctl --substrate this-node supervisor schedules guild-instance-1
```

lists every schedule this instance declares, alongside `evaluated-at` (this
pass's own watermark), `last-run-at` and `last-member-index` (the most
recent actual run — both absent until one has happened), and `last-error`.
`last-run-at` that has stopped advancing while `evaluated-at` keeps moving
is the visible form of a substrate this supervisor cannot reach — the
honest cost of running with no lease (ADR-0023 §6), rather than something
worked around.

`roymctl app deploy` has no supervisor behind it, and the supervisor is the
one thing that runs a schedule — deploying a manifest that declares one
this way **warns and still deploys**, the same posture already taken for a
registry that cannot resolve every member: the deploy itself is valid, one
declared behavior just never happens. Use `roymctl supervisor submit` for
any manifest that carries a schedule you actually want to fire.

##### Node-local wake

A service that needs to run periodic or event-triggered work against its own local state declares a `[services.<name>.wake]` block in its manifest:

```toml
[services.transaction.wake]
interface = "syneroym-roym:transaction/api@0.1.0"
method = "invoke"
params = '[ "{\"method\":\"transaction.drive\",\"params\":{}}" ]'
on_events = ["conversation.message"]
every_secs = 30
timeout_ms = 10000
```

- **Node-local only:** Every deployed member of the service runs its wake on its own local substrate. Wakes are never routed across the network or through the community registry.
- **Evaluation:** Evaluated once per second by the substrate `WakeWorker` (`crates/substrate/src/runtime/wake.rs`).
- **Triggers:** A wake fires when any event matching `on_events` arrives on the local event bus since the last run, or when `every_secs` has elapsed since the last run.
- **Limits:** `every_secs` must be between 5 and 86,400 seconds. `on_events` holds at most 8 event kinds. `timeout_ms` must be between 1 and 30,000 milliseconds.
- **Reply contract:** The guest returns a JSON object or string envelope (`{"result":...}`). If `result.again` is `true`, the worker schedules another call on the next tick without waiting for the interval or events. Any `result.warnings` string list is logged by the substrate. An error reply (`{"error":...}`) is logged and waits for the interval.
- **One call at a time:** Sequential per service. A wake is never concurrent with another wake of the same service.
- **Fire-and-forget:** A wake call is an ordinary guest call, bounded by `timeout_ms`. It is never queued and never dead-letters; the next wake is the retry.
- See [ADR-0031](decisions/0031-node-local-wake.md).

##### Compensating a workflow (sagas)

A service that drives a multi-service workflow records each step as it
takes it, so a failure -- or this substrate dying mid-workflow -- can walk
the record backwards, undoing what already ran. The platform never chooses
the forward path and never decides a workflow failed on its own; it only
orders the backward walk, delivers each undo under a fence it mints itself,
retries on a backoff, and shows an operator what it could not undo
([ADR-0023](decisions/0023-durable-async-primitives.md) §7, as amended
2026-08-07).

```wit
// The forward operation, on whatever interface the service already exports.
reserve: func(item: string) -> result<string, string>;

// Its compensation: same parameters, plus one optional trailing member
// carrying the forward call's own return value.
saga-undo-reserve: func(item: string, forward-result: option<string>)
    -> result<_, string>;
```

`saga-undo-<method>` is the whole convention. **Nothing is declared in the
manifest** -- a service with no compensation is the ordinary case (an
idempotent or read-only operation has nothing to undo), not an author who
forgot, so absence already means "takes no part in any saga". The deploy
path checks the compiled component's own exports instead: every
`saga-undo-<x>` it exports must have an `<x>` beside it on the same
interface, or the deploy is refused. `saga-` is a reserved prefix precisely
so this check is sound -- a bare `undo-` would be an ordinary business verb
(`undo-last-update` is a legal, unrelated export) and could not be checked
this way without either refusing legal names or letting the walk call a
business function by mistake.

The driving side calls a second WIT interface to record steps as it takes
them:

```wit
let saga = saga::begin("checkout", /* deadline-secs */ some(3600))?;
let result = saga::step(saga, target, "reserve", "reserve", params, none)?;
// ... more steps ...
saga::commit(saga)?;      // the workflow reached its goal
// or, on failure:
saga::compensate(saga)?;  // give up -- the walk starts on the next tick
```

`step` is `call` plus a durable write: the intent is recorded *before* the
call is dispatched, and the outcome after. **This means a `saga-undo-<op>`
may be called for an operation that never happened** -- if the substrate
died between the call leaving and its answer arriving, the step is still
compensated, because the host cannot tell "never ran" from "ran but the
answer never came back". Write every undo as "ensure this is not in
effect" rather than "reverse this". Then it handles both cases with no
extra work.

`compensate` returns as soon as the saga is marked -- **not** once the walk
finishes. A workflow of N steps is N remote undos, comfortably longer than
a guest's own dispatch budget, so nothing waits for it inline. Poll
`status`, or the operator verb below, for the outcome. The walk itself
undoes the newest step first, one at a time, on the async worker's own
tick -- the same worker that drains the guest outbox.

**The other way a saga starts compensating: its own deadline.** `begin`'s
`deadline-secs` (absent takes the node's default; the node also enforces a
ceiling) is the *only* way a workflow interrupted by a crash is ever
unwound, because a WASM component does not exist between calls -- nothing
else can notice it died mid-workflow. A service whose instance certificate
is not being renewed cannot compensate past that certificate's own expiry;
`begin` warns when the requested deadline outlives the caller's current
certificate, but does not refuse the call.

```bash
roymctl svc sagas --svc-id <SERVICE-DID>
```

lists every saga the service's own log holds: state (`open` /
`compensating` / `compensated` / `failed`), how many of its steps are
compensated so far, and its last error. A saga that reaches `failed` --
its undo attempt budget exhausted, or a step's target answered in a way
that settles the question rather than one worth retrying -- keeps its
step history and stays visible here; nothing is silently dropped.

```bash
roymctl svc saga-compensate --svc-id <SERVICE-DID> --saga-id <SAGA-ID>
```

re-arms a `failed` saga: it returns to `compensating` with its current
step's attempt count reset, and the worker picks it up on its next tick.
Like `proxy-replay`, this never walks inline -- it only re-queues the
attempt.

**A substrate whose vault is locked compensates nothing**, and says so: the
sweep logs a warning per service per tick rather than silently skipping,
distinguishing a locked node from one that is merely idle. Every saga is
intact on disk and resumes exactly where it left off once an operator
injects the KEK.

**A queued (`enqueue`d) call can never be a saga step.** `enqueue` returns
"accepted for delivery", never "delivered". The caller can never know its
own outcome, so it cannot be recorded as a completed or failed step. A saga step is always a synchronous `saga::step` call.

##### Alerts over MQTT

Every alert a pass newly opens is published as it happens, in addition to
being queryable through `supervisor alerts`. Subscribe over the supervisor
node's own `messaging` capability, targeting the supervisor node's own DID:

```bash
# The topic an operator subscribes to is unnamespaced -- `<alert_topic>/
# <app-instance-id>`, matching `[roles.supervisor] alert_topic` above.
# A SyneroymClient (or any messaging/subscribe caller) targeting the
# supervisor node's own DID:
client.subscribe("messaging", "supervisor/alerts/guild-instance-1")
```

Each message is the alert's `app_instance_id`, `kind`, and `label` as JSON.
**Messages are not retained** — a subscriber connecting after an alert
opened does not receive it; `supervisor alerts` (or `--all` for the full
history including cleared ones) is the durable, replayable read. Any
verified (non-anonymous) caller may subscribe; there is no capability gate
on this yet (tracked in `deferred-backlog.md`).

### Interacting with Applications

#### The gateway hostname scheme (ADR-0022 §7)

One grammar, two forms. Everything after the first label is ignored (it
doesn't have to be `localhost` -- any domain works unchanged):

```text
<nickname>-s<service-did-hash>[-i<interface-hash>].<domain>          # a service outside any app instance
<nickname>-a<app-did-hash>-s<service-name-hash>[-i<interface-hash>].<domain>  # a logical service of an app instance
```

`-s` is the only required segment. `-a`'s presence decides whether `-s`
carries a hash of a concrete service DID (reversed by the registry's alias
index) or a hash of a logical service name inside an app (reversed by the
app's own supervisor). Omitting `-i` means "the service's one
app-declared interface" and is resolved at the destination — it fails
loudly if the service declares zero or more than one.

`roymctl alias <SERVICE_ID> --nickname <NICKNAME> [--interface <NAME>]`
builds the unscoped form; adding `--service <LOGICAL_SERVICE_NAME>` (which
also requires `--nickname`, since it must be the app's own
`AppInstanceId`) builds the app-scoped form against the app's own master
DID.

An app-scoped hostname carries a routing key, when the caller has one, as
the `X-Syneroym-Routing-Key` request header rather than a hostname
segment — the gateway forwards it unmodified. A `Redundant` service picks
the same member for the same key; a `Sharded` service requires one.

The member is selected once, from the first HTTP request on a TCP
connection, and every later request on that same connection (an HTTP
keep-alive reusing the socket) rides the same tunnel — the header on a
second request on a reused connection has no effect. A client that needs
per-request routing-key accuracy must open a fresh connection per request
(most HTTP clients do this by default when the `Host` changes; a client
pooling connections to one gateway across different keys does not).
Tracked in `deferred-backlog.md`.

Resolving an app-scoped host needs the gateway (or WebRTC coordinator) to
be authorized for `supervisor/resolve` on the target app. Two config
keys, in `[iam]` and `[roles.client_gateway]` (or `[roles.coordinator]`)
respectively:

```toml
[iam]
# Grants this node's own DID `supervisor/resolve`, node-wide -- covers
# every app supervised on this node with no credential file. Off by
# default.
grant_resolve_to_node_did = true

[roles.client_gateway]
# A CapabilityToken file granting `supervisor/resolve` on apps supervised
# by *other* nodes -- the same file `roymctl app resolve --ucan` takes.
resolve_ucan = "/path/to/resolve-token.json"
```

With neither set, every app-scoped hostname is refused by the supervisor
it reaches (a startup warning names both keys); unscoped (`-s` only)
hostnames are unaffected either way. A third way in needs neither
key: an app that declares a logical service `topology_visibility = "open"`
(ADR-0022 §5) answers any verified caller with no capability at all, so a
gateway with no credential for that app still resolves it. `[iam]
grant_resolve_to_node_did` stays the *operator*-side answer for a node's
own apps' `restricted` services — the two are independent, not
alternatives for the same case.

#### The Roym Hub

Deploying the Roym product (`crates/roym_core/app/roym.toml`, ten services:
`web`, `profile`, `conversation`, `catalog`, `transaction`, `scheduling`,
`exchange`, `obligation`, `membership`, `inbox`)
reaches the Hub UI through the gateway hostname scheme above, in either
form:

```bash
# Bare service form (roymctl svc deploy web standalone):
roymctl alias <WEB_SERVICE_DID> --nickname roym --interface http-native
# -> roym-s<web-did-hash>-ihttp-native.localhost

# App-instance form (roymctl app deploy roym crates/roym_core/app/roym.toml):
roymctl alias <APP_MASTER_DID> --nickname roym --service web --interface http-native
# -> roym-a<app-did-hash>-sweb-ihttp-native.localhost
```

The Hub logs a person in through the node **auth service** (see "Reserved
Endpoints (`/_syneroym/session/*`)" above): the login screen reads
`GET /_syneroym/session/methods` and offers `delegated-key` — a temporary
key delegated from the person's master by `roymctl session delegate`,
imported once and held in the browser's IndexedDB. Run the gateway in
`login` mode so the router verifies the `syneroym_session` cookie and each
Roym service sees the person's DID:

```toml
[roles.client_gateway]
identity_mode = "login"

[roles.roym]
# The packed Hub UI bundle (mise run build:roym-ui produces
# crates/roym_web/ui/bundle.tar.gz).
ui_bundle_path = "/path/to/bundle.tar.gz"
```

`roles.roym` also needs the `roym` Cargo feature enabled at build time
(`crates/substrate/Cargo.toml`); it links the ten services in natively
rather than deploying them as separate WASM components. Never enable it
alongside a WASM deploy of the same app on the same node — the router warns
if it sees both.

##### Enrolling record signing and finding your address

Before a person can sign a `profile` or an `intent` record, each Roym
service that signs must hold a `record-signing` delegation certificate.
One command enrols every service that signs — `profile`, `catalog`,
`conversation`, `transaction`, `scheduling`, `exchange`, `obligation`, and
`membership` — minting one certificate per service against that
service's own signing key, under the deployer's master key on the host:

```bash
roymctl --dir <DIR> --as owner roym enrol-signing --gateway-url http://localhost:7960
roymctl --dir <DIR> --as owner roym signing-status   # one line per service
```

The host signing interface (`syneroym:signing`) provides `sign-record` for signing record drafts, `revocations` for reading a master's revoked keys, and `deposit-proofs` for checking a kept mailbox deposit proof against the receiver's signed record.
and `fresh-salts(count)` for generating 16-byte secure random salts for selective disclosure.

`roym enrol-signing` exits non-zero if any service fails, and reports the
rest. A browser-only person cannot run it today — it needs the master key
on a shell (deferred-backlog §3).

So others can message this installation, a person pastes their own Roym
Conversation service id into `profile.set` as `conversation_address`.
`roym address` prints it, then the `catalog` service id (the `shop_address` a
profile and every offering carry), plus the Hub's gateway host, by reading
`svc list` — no deploy log needed:

```bash
roymctl --dir <DIR> roym address
# conversation service id: did:key:z...   (paste into profile.set)
# Hub gateway host:        s<web-did-hash>.localhost
```

A Hub that was registered with a nickname is at `<nickname>-s<web-did-hash>.localhost`.

##### The SynOrg, membership authority and exchange: finding listing owners

A SynOrg runs a `membership` authority (settings, roster, signed credentials,
revocations and membership-wide moderation decisions) and an `exchange` side
(settings with its publishing policy, publications, hides, the membership
status cache and the drive). No service signs credentials or hides without an
enrolled signing certificate, which `roymctl roym enrol-signing` installs for
`membership` and `exchange` along with the other signing services. `exchange`
reads its own membership authority through sibling calls to `membership.status`
and `membership.changes`, and an authority on another node through calls to
that node (see "Accept members of an authority on another node" below).
`membership` calls no service.

Create a SynOrg — journey step S2 — by setting up the membership authority and
the exchange (the exchange accepts the authority's own members unless
`--open` is passed to make its policy open):

```bash
roymctl --dir <DIR> --as owner roym membership serve \
  --name "Bengaluru Trades Guild" --rules-file ./rules.txt \
  --category plumbing --category gardening \
  --support support@example.org --dispute "Contact the owner."
roymctl --dir <DIR> --as owner roym exchange serve \
  --name "Bengaluru Trades Guild" --rules-file ./rules.txt \
  --category plumbing --category gardening \
  --support support@example.org --dispute "Contact the owner." \
  --retention-days 30
roymctl --dir <DIR> --as owner roym membership member add did:key:z...
roymctl --dir <DIR> --as owner roym membership member list
roymctl --dir <DIR> --as owner roym membership credential issue --member did:key:z... --category plumbing
roymctl --dir <DIR> --as owner roym membership revocation issue --credential rec_... --reason "left"
roymctl --dir <DIR> --as owner roym exchange hide --intent-id int_... --rule conduct --reason "breaks a rule"
```

A `--category` is a code from the base taxonomy, or a group's own code of `[a-z0-9-]`.
`roymctl roym exchange hide` and `unhide` sign one listing's moderation
decision; `membership member suspend` suspends a whole membership only and no
longer takes `--intent`. `roymctl roym membership status --member <did>` reads a
member's signed evidence from this node's authority.

**Accept members of an authority on another node.** An exchange may list
membership authorities that run on other nodes, next to its own. A person
whose credential comes from any listed authority can publish to it.

- *List the authority.* In the Hub, open SynOrg, then the Exchange part. Type
  the authority's address and press the check button. The Hub asks the
  authority for its name and issuer DID, shows both (the whole DID), and adds
  the authority only after you confirm. With `roymctl`, pass
  `--authority <address>=<issuer_did>` to `roym exchange serve` (repeat it for
  more). The node's own authority, when it has settings, stays first. With no
  own settings, the listed authorities alone make a `members` policy. With
  `--open`, the policy is `open` and still lists them. A policy holds at most 8
  authorities. `exchange.set-settings` asks each new remote authority for its
  `membership.info` and refuses the save when the answer is missing
  (`authority-unreachable`) or names another issuer (`issuer-mismatch`). A
  duplicate issuer is refused as `duplicate-authority`.
- *Own or remote.* The issuer DID decides. An authority whose issuer is this
  node's owner is the own authority: it must run on this node and is read with
  sibling calls. Every other authority is remote and is read with calls to its
  address. An authority of the same owner identity on another node is refused as
  `not-own-authority`.
- *The authority lets the exchange read.* A remote authority answers
  `membership.changes` only to exchanges on its **reader list**. Its owner adds
  the exchange's address with `roym membership reader add --address <address>`
  (list and remove work the same way), or in the Hub under Readers. The address
  is the one `exchange.info` and the Hub's Exchange part show. At most 32
  exchanges can be readers. Until the exchange is on the list, its read fails
  with the code `not-a-reader`. `membership.status` and `membership.info` stay
  open to anyone.
- *How it is read.* The drive reads the own authority first, alone, then all
  remote authorities in one batch of at most 8 calls, under its 3 s budget.
  One authority that fails does not stop the others. A feed page asks for 100
  changes. The page size halves after a timeout (down to 10) and grows back.
  An answer that names another issuer, is too large (768 KiB), or breaks a
  bound is refused and stored nowhere.
- *Stale authorities.* An authority is stale when the exchange has not had a
  good answer for `max(24 hours, 2 x status_cache_secs)`. The clock starts at
  the last good answer, or at the first try if there never was one. A stale
  authority admits no one and its members are not listed, so a revocation the
  exchange could not read does not keep an offering alive. When the authority
  answers again, the flag clears. An authority that removes an exchange from its
  reader list leaves that exchange blind to new revocations, and the authority
  turns stale within a day.
- *Publishing.* A publish checks the cache first. A missing or expired row
  causes plain calls to `membership.status`, own authority first, then in
  policy order. A call is tried once. No call starts with less than 2 s left of
  4 s. An authority that cannot be read (or is stale) gives the verdict
  `Unknown` with reason `authority-unreadable` (`authority-stale`). A publish
  never writes the read state.
- *See it.* `exchange.authority-states` (owner only) shows each authority's
  `last_ok_secs`, `last_full_secs`, `first_seen_secs`, `last_error` (one code
  word such as `not-a-reader`, `issuer-mismatch`, `timed-out` or `unreachable`),
  `stale` and `reading`. `roymctl roym exchange authorities` prints it. The
  public `exchange.info` shows `address` and each authority with `last_ok_secs`
  and `stale`, and never `last_error`.

**Friend exchanges.** An exchange owner can name up to 4 friend exchanges, in
the Hub (SynOrg, then the Exchange part) or with `roym exchange serve`:

- `--friend <address>[=<label>]` (repeat for more) sets the friends.
  `--no-friends` removes them all. Without either option the stored friends
  stay.
- `--max-hops 0` stops passing searches on. `1` (the default) passes them on.
  Wants still go to friends at `0`.

A search passed on finds offerings on the friends' exchanges, and a read of
evidence passed on finds what they hold about a person. A friend gives no
membership and no right to publish. A published want that asks to be told of
new offerings also goes to each friend, and a friend's match notifies the
wanter after this exchange has checked it. Two exchanges on one node can search
each other but cannot forward wants to each other, because a call inside one
node carries no sender identity.

A person adds an exchange by its exchange service DID (found out of band —
word of mouth, a shared link, a referral), then searches every exchange they
hold at once:

```bash
roymctl --dir <DIR> --as owner roym exchange add did:key:z... --label "Neighbour Guild"
roymctl --dir <DIR> --as owner roym exchange sources
roymctl --dir <DIR> --as owner roym exchange find --category plumbing --near 12.97,77.59,10000
```

`find`'s output columns: the listing id and title, the issuer, the age
computed on this node's own clock (never an exchange's claim), and the
two honestly-unknown verdicts — `revocation: unknown`, `membership: not
checked` — since C6 checks no revocation or credential source. `find` also
takes `--sort relevance|newest|price-asc|price-desc`, `--in-return currency|eep|goods-or-service:CATEGORY` (repeatable, up to 3 entries),
`--include-unpriced`, `--include-remote`, `--price CUR[:MIN][:MAX]` and
`--for-want <intent_id>` (which calls `exchange.find-for-want` and refuses
other query flags). `--published-only` goes with `--for-want` and limits the
find to the exchanges that want was published to (`published_only: true`).
`--hops 1` asks each exchange to pass the search on to its friends, and `0`
asks no friend. A result found through a friend names both exchanges. It prints the area match and distance, says when the
exchange cut results, and says the exchange is busy when it answers
`rate-limited`. Any per-source problems (an exchange that timed out, was refused, was not
found, or that this node was too busy to call) print first, one line
each, before the `N result(s):` header. Refused evidence (a forged or
unparseable listing an exchange served) prints in its own block after
the results. Neither is ever mixed into the result list. A listing owner
publishes their own listing to an exchange they chose:

```bash
roymctl --dir <DIR> --as owner roym exchange publish <intent-id> --to did:key:z...
roymctl --dir <DIR> --as owner roym exchange info did:key:z...
```

The person's inbox has its own command group: `roymctl roym inbox list
[--after <next_after>] [--limit <n>]`, `inbox mute <intent-id>`, `inbox unmute
<intent-id>`, `inbox mutes`, and `inbox mark-seen <id>...` call `inbox.list`,
`inbox.mute`, `inbox.unmute`, `inbox.mutes` and `inbox.mark-seen` and print
the JSON answer. For `--after`, pass the `next_after` value from the previous
answer.

No exchange needs to be deployed anywhere for the rest of Roym's flow to
work — a searcher reaching a listing owner by direct link completes the whole
find-and-engage path with `roym exchange sources` returning nothing.

The Hub has an **Exchanges** tab (add an exchange, search all sources, or
browse one source with the same filter panel) and a **SynOrg** tab (settings
and roster) that drive the same JSON-RPC API. This command group and the
browser Hub are two clients of one service; both call `exchange.find` to
perform federated fan-out across sources in parallel. The Exchanges search
has a sort menu: **For you** (the default, personal rank over the merged
page from contacts, past counterparties, the Hub language and distance; it
never leaves the node and never searches deeper), **Relevance** (the
exchange's text-score order) and **Newest**. The filter panel adds **What I
can give** (money, EEPs, goods categories) and **Include offerings without a
price**; a cut relevance search says `More results exist; narrow the search.`
and a source answering `rate-limited` says `This exchange is busy. Try again
later.` The Wants row has **Find offerings**, which shows the notice that it
sends the want's category, area, budget and gives to every exchange the
person uses, calls `exchange.find-for-want`, and draws the hits and cut
message. The want editor has the required-attribute picker and gives
checkboxes for money, EEPs and goods or service, and a **Tell me about new
offerings** box (ticked by default). The offering editor has **Tell me about
matching wants** (unticked by default). After a successful publish from a
want, the Hub shows **First matches** from
`exchange.find-for-want { intent_id, published_only: true }`. The **Matches**
tab is a lazy chunk: it lists `inbox.list` newest first, resolves the own
intent with `intent.get` (hiding matches for a withdrawn or past-close want),
and offers Open for a wanter match, Bid for an offerer match (with the want
details and the notification's source exchange as `home_exchange`), Mark seen,
Stop matches for this (`inbox.mute`), and Turn matches back on
(`inbox.unmute`). A refresh keeps an open bid form and pages loaded with
Show more, and shows a New matches button instead of replacing the list. Its unseen badge lives in the main script
and refreshes on the `inbox.match` event and after Mark seen.

The **Shop** tab opens one shop. Its page, offering page, filter panel and
results list are one lazy chunk under `crates/roym_web/ui/src/shop/` and
`screens/shop.ts`, loaded the first time a person opens a shop or a
exchange browse. The chunk calls the local `exchange.shop-browse` for a
shop and `exchange.browse-source` for an exchange, so the node checks
every result and the Hub keeps no copy of the evaluator. A section call
names at most 32 offering ids (`intent_ids`). Opening a shop is the person's
action: the page then calls the owner's node, a text search runs only on
"Search" or Enter, and a picture or a link loads only on a tap.

##### Add a code to the base taxonomy

To add a category, unit, payment method, or attribute to the base taxonomy:

1. Edit `crates/roym_core/taxonomy/base.json` to include the new code (and its `parent` if it is a child category).
2. Add the corresponding label to both `crates/roym_web/ui/src/i18n/taxonomy/en.ftl` and `hi.ftl`.
3. Run `cargo nextest run -p syneroym-roym-core taxonomy` and `mise run test:roym-ui` to verify.

A choice or an attribute that a newer build adds is checked at save on that build (`attribute-value`). An older build checks only the shape, so it still accepts and verifies the record. The offering page shows a value whose type it does not know, or whose type does not match the taxonomy, as its raw code and value.

##### Hub text and languages

*Reader: a developer who changes the Hub UI (`crates/roym_web/ui`).*

All visible Hub text lives in **string catalogs**: one file per language in `crates/roym_web/ui/src/i18n/`, named by the language tag (`en.ftl`, `hi.ftl`). (This is not the `catalog` Roym service.) The files use [Fluent](https://projectfluent.org/): a line `tab-profile = Profile` is a message with the id `tab-profile`. English is the fallback. A message that another language does not have is shown in English, never as an id.

**Taxonomy labels.** Category, unit, payment method, and attribute labels are kept in separate label files under `crates/roym_web/ui/src/i18n/taxonomy/` (`en.ftl`, `hi.ftl`); the English file is in the main script; another language's file loads with its string catalog. Message ids follow fixed patterns: `taxonomy-category-<code>`, `taxonomy-unit-<code>`, `taxonomy-method-<code>`, `taxonomy-attribute-<code>`, and `taxonomy-choice-<attribute>_<choice>`. The module `src/taxonomy/taxonomy.ts` is the one place that reads these labels via `categoryLabel`, `unitLabel`, `methodLabel`, `attributeLabel`, and `choiceLabel`. A new language adds a matching taxonomy label file alongside its string catalog.

To add a message:

1. Add `id = text` to `en.ftl`, and the same id to `hi.ftl`. Use lower case words joined by `-`, starting with the area (`tab-`, `error-`, `terms-`).
2. Call `t("id")` where the Hub draws the text. The id must be a string literal, so the catalog test can find it. Never call `t()` when a module loads, only when the Hub draws. Otherwise the text stays in English after a language switch.
3. Pass values as variables: `t("terms-total", { amount })` with `terms-total = Total: { $amount }`. Pass error codes, ids and years as strings. A number argument is shown with digit grouping (`-32,602`).
4. Fluent removes spaces at the start and end of a message. For a label that is followed by another element, use `labelled(parent, t("…-label"), …nodes)` from `dom.ts`, which adds the space. For a separator that keeps its spaces, write `{ " - " }`.
5. An id that is chosen by data (for example a state that comes from another node) goes in a `Map` of `messageId("…")` values. Read it with `codeWord(table, key)` for a code shown as a word (an unknown key is shown as it came), or with `lookupText(table, key)`, which returns `undefined` for an unknown key. Use a `Map`, not an object, so a value such as `constructor` is not found as an inherited property.

Errors: `errText(err)` in `dom.ts` picks the message by error code. The service's own English text is the `$detail` variable. In a Hindi message it comes last, after `विवरण:`. An error that the Hub makes itself is a `HubError` (`src/hub-error.ts`) with text from `t()`. `errText` shows its message as it is. Any other error, such as a `SyntaxError` from the browser, is shown as the `$detail` of `error-unexpected`.

Times and numbers: use `i18n/format.ts` (`formatDateTime`, `formatAge`, `formatNumber`, …) and `formatMinor` in `money.ts`. They use the Hub language with region India (unless the catalog tag names a region) and Latin digits. On a card, a time that ends a row is a `<time>` element (`timeElement`). A time inside a sentence is a `$date` variable of the message, so a translator can move it.

**The build check.** `npm run build` runs `src/i18n/visible-text.test.ts` before `vite build`. It parses every source file (not the tests, `src/testing/`, `i18n.ts` or `scan.ts`) with `findVisibleText` in `src/i18n/scan.ts`. It fails the build for a string literal that reaches a place where text is shown: `textContent`, `placeholder`, `title`, `setAttribute("aria-label", …)`, an argument of `append`, the Hub helpers `text`, `field`, `labelled`, `input` and `checkbox`, `new Option`, a `new …Error`, or a `label:` or `text:` key. It also fails for any literal that reads like a sentence (two words), except a class list, a selector and a log line. There is no comment that turns the check off. A command or a product name inside a sentence is still a message, with the same text in each file. Data that looks like text, such as the sample cards, goes in a `.json` file. A code that is shown as a word (a state, a status, a category) goes in a `Map` of message ids, as in step 5 above. The check cannot see a single word that is kept in a variable and drawn later, so `src/i18n/hindi-screens.test.ts` also draws every screen in Hindi with a fake `/rpc` (`src/testing/stub-rpc.ts`) and fails when an English word is left. A value that a person types or another node sends holds the marker `Zq` in the fixtures. A Latin word that may stay is listed in `src/testing/latin-words.ts`. To put a new screen under the sweep, add a test that renders it with fixtures.

To add a language, add `src/i18n/<tag>.ftl` and `src/i18n/taxonomy/<tag>.ftl`. The file name must be the canonical language tag (`ta`, `pt-BR`). No code change is needed: the language list and the loading find the file. Each language is its own script file that loads only when chosen.

The Hub picks its language from the saved choice (`localStorage` key `roym-hub-language`), then from `navigator.languages`, then English. `mise run test:roym-ui` runs the checks on the catalogs: every id the code uses is in `en.ftl`, `hi.ftl` has the same ids and a Devanagari letter in each message, and no message is unused. It also runs the build check and the Hindi sweep. `mise run verify` runs it as the `hub-ui` gate.

**Record languages.** Record text (listing, request and quote text; the agreement receipt signs digests of the terms while each party's local node retains its plain terms) is shown using `recordText(host, versions, draw)` from `src/records/record_text.ts`. It picks the best version for the reader based on the active language and the browser's preferred languages. When the record has multiple versions, it displays a translation note (showing whether the reader is seeing an author translation or the original) and a button to toggle between them. Every place in the Hub that draws listing, request, and quote text sets the HTML `lang` attribute via `langAttr` (`src/i18n/text_lang.ts`). Form controls that choose a record's language use `textLangSelect(className, current)` with options drawn from `RECORD_LANGUAGES`.

**Chat languages.** Chat messages carry 0 to 3 language tags, main language first. The language list in each chat box is drawn using `languageList` (`src/i18n/language_list.ts`). Chat message text is drawn using `messageText(body, languages, tag = "span")` from `src/chat/message_text.ts`, which returns the nodes to append. It sets the HTML `lang` attribute to the main language, or `lang=""` and a note when the message has no tags. Every new place that draws a chat message uses `messageText`.

**Translation.** `src/translation/translation.ts` asks the node once after sign-in which languages it can translate into (`translation.targets`, with a 3-second limit that gives an empty list). The Hub draws a translate action only when `targetFor(languages)` finds a language in that list that the reader reads and the text is not already in. `recordText(host, versions, draw, texts)` and `messageText(body, languages, tag, { translatable: true })` offer the action. A record has at most one machine version, and its element says what is on screen in `data-shown-lang` and `data-shown-via` (`original`, `author` or `machine`), so the Accept button of a quote can sign what the person read. The machine version is always made from the original text and its language, and the switch button visits every version in order. `translateTexts` keeps each result in page memory by source, target and texts (`keptTranslation`), so a thread drawn again uses it with no second call; a reload starts empty. Whether the machine version is on screen is kept per card: a caller of `recordText` passes a card key (`quote:<id>`, `request:<id>`, `hit:<intent id>`) as the last argument, and a card with no key or another key opens in its best version. `translationFailure(err)` gives the text for a refusal, by `data.kind`. A machine translation is labelled with its engine and is never signed. A node with no engine draws none of this. Unit tests use a fake engine from `src/testing/translation.ts`.

##### Add a Roym method

Every Roym service has a method table in its `api.rs`. `web` lists its own `session.whoami`, `translation.targets` and `translation.translate`, and forwards every other method, with its `params` unchanged, to the service that owns it. Methods use typed input and output structs in Rust:

1. **Write input and output structs.** Derive `serde::Deserialize` with `#[serde(deny_unknown_fields)]` on the input struct on a local-only method; leave it off on a wire-reachable method, and list that method in the check's wire list (a nested input struct needs `deny_unknown_fields` too; the check sees only the outer type). A local method that shares a wire method's input type follows that type's rule: the check allows the one type, and the local method does not add `deny_unknown_fields`. A wire-reachable method's input and output types go in `roym_core::method::exchange` (or the module of their service there), because the other node reads them. A wire method with no params uses `WireNoParams`, not `NoParams`. An output that another node reads never has `deny_unknown_fields`. A record type inside an input (for example an intent's `price` block) has no `deny_unknown_fields`, because it also parses signed records from other nodes; an unknown key inside it is ignored and not signed. Derive `serde::Serialize` on the output struct. If a local method takes no parameters, use `NoParams`.
2. **Add a row to the method table.** In the service's `api.rs`, add an entry to the `service_methods!` macro:
   ```rust
   "service.method-name": handler_fn [InputStruct => OutputStruct],
   ```
   The wire list is the service's `WIRE_REACHABLE` constant, which `admit::admit` also reads.
3. **Write the handler.** The handler takes `(&H, InputStruct)` and returns `Reply<OutputStruct>` (`Result<OutputStruct, Response>`). Return `Err(Response::invalid_params("..."))` on bad input.
4. **Test the method contract.** Run `cargo nextest run -p syneroym-roym-web --test method_contract`. The contract test verifies that every method in the service table is typed, dispatched, and checked.

##### EEP transfer and reissue

`obligation` signs and checks three transfer records: `eep-endorsement`, `eep-reissue-request` and `eep-reissue-refusal`. Wire methods: `obligation.reissue` (VerifiedOnly, `{ request, version, endorsement, refusals[], first_deposit? }`), plus the existing demand, split, holdings, acknowledge and deliver. Local methods on the holder's side: `obligation.transfer-check` (`side: giver | receiver`), `.transfer-lock`, `.transfer-unlock`, `.endorse`, `.take`, `.transfer-state`, `transfer.ask-again`; `eep.double-spend-proof` checks two endorsements with their refusals and optional used version.

The wire handler only stores facts. `obligation.drive` signs pending reissues and refusals, in `drive/transfer/` (`reissue.rs`, `refusals.rs`, `sends.rs`, `holdings_loop.rs`). New holder rows are `lock:<id>:<v>:<n>`, `lockuse:<id>:<v>:<n>`, `lockfree:<id>:<v>:<n>`, `lockanswer:<id>:<v>:<n>`, `take:<endorsement>` and `ask:<request>` in `held`. New issuer rows are `pendreissue:<endorsement>`, `answer:<endorsement>`, `refusal:<id>:<v>`, `refsig:<row id>`, `late:<endorsement>`, `refusalwait:<eep_id>:<version>:<request>` and `done:<endorsement>` in `eeps`; `obligation.drive` deletes them 30 days after the later of the version expiry and the endorsement end. Answer send rows carry `kind: anssend` and their creation time for the same cleanup. Answer rows and their send rows are keyed by request id, send time, address number (0 for the request's `reply_to`, 1 for a different endorsement `reply_to`) and chunk. A version has at most one next version and one refusal, and an endorsement has at most one answer.

New error codes: `eep-not-transferable`, `eep-being-passed`, `eep-in-use`, `ask-issuer-first`, `quote-misses-refusal`, `version-superseded` (coded decline), `retry-later` (used for a busy or unreadable anchor), and refusal reasons `double-spend`, `eep-claimed`, `eep-expired`, `eep-not-transferable`, `version-unknown`, `endorsement-ended`. Limits: 5 reissues a day for one EEP; one open holdings request per issuer, at most one an hour, 64 versions each; an answer or stored refusal to one address at most once an hour. Tests are in `crates/roym_core/src/eep/transfer/tests.rs`, `crates/roym_core/src/eep/double_spend/tests.rs`, `crates/roym_obligation/src/app/reissue/tests.rs`, `crates/roym_obligation/src/app/transfer/tests.rs` with children under `transfer/tests/`, parity in `crates/roym_web/tests/dual_build_parity/reissue.rs`, and the real-node test in `crates/substrate/tests/roym_eep_reissue_e2e.rs`.

The issuer's `eep.list` and `eep.get` answer `state: "passing"` while an open transfer round holds the latest version (and its stored status is not `closed`). The wallet shows it before `claimed`, `expired` and `live`; the Hub has a word for it in each language (`eep-state-passing`).

In a deal, `transaction` carries an EEP transfer as an `eep-transfer` commitment. The quote names the whole version the giver holds (`terms.commitment.eep` with `version`, `eep_record`, `issuer_did`, `face_value_minor`, `version_envelope` and `refusals`). `quote.set` and `agreement.accept` call `obligation.transfer-check`; a quote stores `transfers: [{ commitment_id, result, warnings }]` in `QuoteChecks`, and Check again calls `transaction.sync`, which re-runs checks that are not `good`. Before the tick, the transfer pass takes the new holder's endorsement and sends the old holder's endorsement; after the tick it unlocks a dead lock and sends the issuer's answer card to the new holder. `agreement.get` and `agreement.progress` do not tick while an `eep-transfer` is open, so the pass reads the issuer's answer first. The writer moves the commitment through `promised` to `endorsed`, then to `reissued` or `refused`; a transfer can end `cancelled` (`awaited-not-settled`, `transfer-not-done`) or `ended-unconfirmed` (`not-endorsed`, `no-answer-seen`). The ledger ids are `eep-transfer:<agreement>:<commitment>`, `transfer-card:<agreement>:<commitment>` and `transfer-late:<agreement>:<commitment>`; the backup validates all three. A restored `eep-endorsement` or `eep-reissue-refusal` card has `verified: false` and reason `transfer-card-from-backup`. The new cancellation refusals are `eep-transfer-started` (by the author's cancel) and reasons `awaited-not-settled`, `transfer-not-done`, `not-endorsed`, `no-answer-seen`. The Hub pieces live in `crates/roym_web/ui/src/transfer/` with their texts in `src/i18n/transfer/`; the card templates are `eep_endorsement.ts`, `eep_reissue_refusal.ts` and the quote slot in `quote.ts`. Tests for the deal and transfer pass are in `crates/roym_core/src/deal/transition/tests/transfer.rs` and `track_end.rs`, `crates/roym_transaction/src/app/eep_transfer.rs` and `crates/substrate/tests/roym_eep_transfer_e2e.rs`; the demo story is `82-roym-eep-transfer.spec.ts`.

##### The image methods

An offering owner uploads pictures with `intent.image-part` and `intent.image-put`, and reads its own pictures, drafts included, with `intent.image-get`. One upload part is at most 512 KiB (`IMAGE_PART_BYTES`), one image is at most 2,000,000 bytes, and an image is joined from at most 4 parts. A read answers at most 256 KiB (`READ_PART_BYTES`), so the client asks again until `done` and checks the hash of the joined bytes. Another node reads a picture through its own `exchange.shop-call`, which names only a shop read, has a 2-second limit (`DEFAULT_SOURCE_TIMEOUT_MS`) and accepts an answer of at most that method's cap (`SHOP_CALL_METHODS`). `shop.image`, `shop.resolve` and `shop.browse` are the three `catalog` methods that a stranger may call. `shop.image` serves a hash only while an active offering names it: a draft, a withdrawn offering, or a restored record that drops the image answers `image-not-found`. The owner's Hub re-encodes every picture in the browser before the upload, so the node's header walk and the browser's output together keep metadata out.

##### The shop methods

The owner saves one storefront with `storefront.set`, reads it with `storefront.get` and checks any storefront with `storefront.verify`. The record holds the shop name (stored as written, in any script), a language tag, an optional about text, up to 8 images, up to 16 named collections of the owner's offerings, and up to 8 featured offerings. A collection names at most 32 offering ids, and every id must be one of the owner's active offerings. `storefront.get` answers `null` when the node has no storefront. A storefront has no status: once saved it is served until the person saves another.

`shop.resolve` is a wire read on `catalog`. Its input is `{ link }` and its answer is `{ envelope }`, the current version of one active offering or of the current storefront. A text that is not a record link answers `link-shape`. Every other case — a missing record, a draft, a withdrawn offering, a want, another owner, another record type, another storefront id, or a node with no recorded owner — answers the same `record-not-found`, so a caller cannot learn that a draft exists. `shop.resolve` serves an active offering to any caller, whatever its `relationship.open_to` says: `open_to` is a stated rule, not a gate.

`shop.browse` is the wire read that lists offerings. Its input is a browse query: `kind` (an offering by default; `want` answers an empty page), `category` (a taxonomy code; a group also finds its children), `categories` (1 to 8 codes any-of, refused with `category` or an empty list), `attributes` (up to 16 `eq`, `in` or `range` filters), `price` (one currency, optional lower and upper bounds), `include_unpriced` (an offering with no price passes a price filter), `include_remote` (a remote offering passes an area filter), `in_return` (what the searcher gives or accepts, checked against stated returns), `area`, `text`, `intent_ids` (up to 32 offering ids, which also narrows the facets), `sort` (`newest`, `relevance`, `price-asc` or `price-desc`), `page` (`size` 1 to 50, and a cursor) and `thumbnails`. A bad bound answers `browse-query` with `data.field`; in particular `in_return` refuses more than 3 entries or more than 8 goods category codes in all (`in-return`). The answer has `results`, `facets`, `next_cursor`, `truncated`, `skipped_currency` and `answered_at_secs`; each result carries the signed offering, its matching variant ids, its area match and a thumbnail hash and source. On the owner's node, `text` is a lowercase substring test over the title, the summary and each translation, and `relevance` sorts as `newest`. A price filter names one currency; offerings in another currency are counted in `skipped_currency` instead of converted. The page ends before the result that would pass 768 KiB, and the cursor names the last result in the page. A client still checks each result against the verified envelope; see "Browse a shop from the terminal".

**Ranked text read.** The data layer's `query-ranked` (WIT `syneroym:data-layer/store@0.1.0`, `ranked-options { filter, limit? }` → `list<ranked-record { %record, score }>`) returns one filter's rows in FTS5 `bm25` order, best first then `id`, with a higher-is-better score comparable only inside one answer. The filter holds exactly one `$search` at the top level or inside the top-level `$and`; no `$search`, two `$search` terms and `$search` under `$or` or `$not` are refused. `limit` defaults to the query page size and caps at 1000. There is no cursor: a ranked order moves when the index changes, and an ABAC after-step or masked field can leave a short page. Every host (`data_db`, the WASM sandbox, `app_host`, the native host and `TestHost`) applies the same ABAC after-step and field masking as `query`; only `test-components/data-layer-test` calls it besides `exchange`.

`exchange.search` is the matching wire read on `exchange`. It takes `{ query, hops?, budget_ms?, visited? }`, where `query` is the browse query, and ignores unknown fields. With `hops: 1` from a verified or same-node caller, the exchange also asks its friends (at most one start in each 2 seconds, 10 a minute for one caller, and one hop only), waits at most 1.7 s for them, and answers its own results first, then one part for each friend with the friend's outcome. A passed-on search has its own limit of 60 a minute for one caller. It answers up to 200 distinct offerings or 800 index rows per read, expands category groups, indexes text with `$search`, sends each member's evidence from each authority once in `memberships` (a list of `{ member_did, issuer_did, evidence }`), and serves stored 32 KB JPEG thumbnails when `thumbnails` is true. The four optional fields (`include_unpriced`, `include_remote`, `in_return`, `categories`) run in SQL and again in the evaluator; a priced offering with no `accepts` counts as taking `currency`, and an offering with neither a price nor `accepts` fails `in_return`. With `sort: relevance` and text, rows come from `query-ranked` in text-score order and the relevance key adds distance and freshness (text 1000, distance 300, freshness 200 in whole days; semantic 0, no reputation); the cursor has the form `relevance.<key>.<intent_id>`. With no text, relevance keeps the first-200-by-id read and reports `truncated.results` when cut. An index text includes a want's description and its translations; a want's budget answers the price filter. Every verified wire call to `exchange` (`search`, `info`, `publish`, `forward-want`, `forwarded-match`), except a passed-on search, counts in a per-caller slot of 600 an hour, shared with `obligation`'s slot code but with its own collection (`wire_slots`) and limit; over the limit the answer is `-32602` with message `rate-limited` and no `data`. Anonymous calls have no slot, and same-node calls do not count. `exchange.browse-source` (`{ source, query }`) is the local owner-only method that calls `exchange.search` on one exchange (800 KiB answer cap) and returns `{ answer, checks }` with one verified `ResultCheck` and `MembershipLabel` per result. A label is the trusted authority's verdict, `unknown-authority` when the page carries only untrusted authorities, or `no-credential` when it carries none. `exchange.shop-browse` (`{ shop_address, query }`) is the local owner-only method for one shop: it calls that shop's `shop.browse` through the same wait and cap, refuses an answer with more results than `query.page.size`, and returns `{ answer, checks }` with one `ResultCheck` per result. A check names the verified issuer, the membership label from the trusted authorities list, and whether the offering can be agreed as listed, as a find hit does.

`exchange.find-for-want { intent_id, published_only? }` is the local owner-only method on the client half. It reads the person's own want with `catalog intent.get`, refuses a missing intent (`want-unknown`), a non-want (`not-a-want`) and a withdrawn or past-close want (`want-closed`), builds the query with `matching::query_for_want` (offer kind, the want's categories any-of, required `Eq` attributes, area, budget with `include_unpriced`, the want's gives as `in_return`, and `sort: relevance` with no text), and runs the same find as `exchange.find`. With `published_only: true` the sources are the want's live `published_to` exchanges only, at most the 8 with the newest `published_at_secs`; none answers `not-published`, and a hit whose issuer is this node's owner is skipped. `transaction.counterparties { limit? }` returns `{ dids }`: the distinct counterparty DIDs of this node's agreements, newest first, default 200 and at most 500. The client check inside `exchange.find` runs the evaluator on every verified hit and refuses a hit failing the query with reason `fails-query`, counting it in that source's `refused`; each hit and each `exchange.find` result carries `area_match` and `distance_m` for a geometric query.

**Operator note after an upgrade.** The `exchange` index rows gained `remote`, `return_tokens`, `inbox_address`, `notify`, `want_query` and `members_of`, plus `kind` and `notify` indexes, and want-description text; `catalog` browse rows gained the new columns. Existing exchange rows keep their old values (so matching, notifications or a filter may miss them) until the owner runs `exchange.reindex` on both builds (`roym exchange.reindex`) or republishes; existing catalog browse rows gain the columns only when the offering is saved again or a catalog bundle is imported. The schema version is 13 for `exchange` and 11 for `catalog`. `exchange.import` refuses a bundle with another schema version, so export a new `exchange` bundle after the upgrade. Friend exchanges need no upgrade step: with no saved values the friend list is empty and `max_hops` is 1.

`exchange.publish` takes an optional `storefront` next to the offering and an optional JPEG `thumbnail` (at most 32 KiB, matching `images[0].thumb_hash`), and `exchange.publish-to-source` fills both from the owner's node. An exchange keeps only the verified name (`shop_name`) and its signed clock (`storefront_issued_at_secs`), and adds the name to the offering's search text. A publish with no storefront keeps the stored name, an older storefront never replaces a newer one, and a storefront this build cannot verify is ignored. A same-version republish refreshes the name without spending the publish budget only when it brings a newer storefront; every other publish spends one unit. A free refresh still restarts the retention clock, and it happens at most once for each storefront version the owner signs.

`exchange.publish` also takes a want (`kind: "want"`). The exchange refuses a want past its `closes_at_secs` with `data.code = "want-closed"` and a want whose area is not approximate with the verifier's code (for example `want-area`). A want's index row holds its one area, its budget as price columns, `kind` and `closes_at_secs`; the search filter narrows by `kind` in SQL and excludes a want at or past its close time. A withdrawn want leaves the index at once. An exchange writes one `withdrawals` mark per intent only when it already held a publication for that intent, and keeps it until `retention_secs` expires; `check_not_stale` refuses an older active version after a withdrawal. `exchange.import` accepts a want.

`intent.set` takes optional `notify` (bool). A new want defaults it on and a new offering defaults it off; an update without it keeps the prior version's state (true when the prior version had `inbox_address`). When the effective value is on, `catalog` calls its sibling `inbox.address` and puts that routing id in the payload as `inbox_address` (optional, both kinds, signed under the owner); a failed sibling call refuses with `inbox-unavailable`. Only an intent with `inbox_address` is notified, and the receiver's `inbox` accepts it only when the exchange's verified `own_issuer` equals its own owner DID (`not-yours`).

**Notifications and matching.** `exchange.publish` of a new active version writes one `match_jobs` row and records an exchange.job event (a same-version replay queues nothing). The exchange drive works at most 2 jobs per drive with the shared `matching::query_for_want` and `browse::evaluate` rules: an offering job reads at most 500 standing wants and a want job at most 500 opted-in offerings, and each version queues at most 50 notifications, with at most 20 sends a day to one receiver. `exchange.info.matching` reports `wants_cut`, `offerings_cut`, `notifications_cut`, `notifications_oversize`, `notifications_evicted`, `dropped_stale`, `daily_limited`, `jobs_dropped` and `notifications_stopped`. A notification calls `inbox.notify { key, role, own_intent_id, own_issuer, matched, source_exchange, valid_until_secs }` on the receiver's `inbox` service, either directly or through a mailbox (the queued call uses `deposit_first: true`; a same-node receiver is a sibling call with `Caller::Internal`). The inbox accepts only a caller on the node's allow-list or an internal exchange, checks the owner issuer (`not-yours`), the shared 48 KiB `MAX_NOTIFY_FRAME_BYTES` (`too-large`), a stored repeat key (answers `{}` before any slot), expiry (`expired` after `valid_until_secs`), mutes (`muted`), the matched intent's signature and key (`not-verified`, `bad-key`), then the 20-a-day slot (`rate-limited`, retried later). It stores at most 500 rows for 30 days, answers `inbox.list` at most 100 rows and 768 KiB with `next_after`, and records one `inbox.match` event (subject `own_intent_id`, item notification id). The local methods are `inbox.list { after?, limit? }`, `inbox.mark-seen { ids }`, `inbox.mute { intent_id }`, `inbox.unmute { intent_id }` and `inbox.mutes`; `inbox.address` and `inbox.set-allowed` are sibling-only. The exchange's allow-list is the node's sources plus live `published_to` exchanges, capped at 256, pushed before a new publish call and on change. `inbox` is `public` and its manifest entry lists `mailbox_methods` for its `invoke` interface; without a mailbox an offline node receives notifications when both nodes are online.

The client half stores each successful publish in `published_to`: one row per intent and exchange, at most 16 rows per intent. A 17th new address is refused with `published-to-limit` before any remote call. A row holds the exchange routing id, `record_id`, `published_at_secs`, `kind`, optional `closes_at_secs`, `checked_at_secs`, `withdrawn`, `done` and any `withdrawal { record_id, tries, stopped }`. `exchange.published-to { intent_id }` lists `rows` (address, record_id, published_at_secs, withdrawn, optional withdrawal) to the owner. Offering rows are never deleted; a withdrawn want row is pruned 30 days after its last publish. `exchange.drive` sends withdrawn want versions from live `published_to` want rows before its feed reads and also when the node has no exchange settings: it reads indexed live rows (never `catalog intent.list`), one `catalog intent.get` per intent id per drive, rotates rows by `checked_at_secs` oldest first, examines at most 100 rows and 1 s per drive, sends at most 20 withdrawals and starts at most 2 queued sends while 2.5 s of the 5 s wake remain. The `withdrawal` state is stored before the enqueue; an enqueue refusal, in-process error, `Rejected`, `GivenUp` or a missing status requeued with the same key counts a try. After 5 tries the row is marked `stopped`, shown by `exchange.published-to` and skipped; a row past its close time is marked `done`. The own exchange applies the withdrawal in process only on success. Keys are short digests of address, record id and try count. `exchange.drive` wakes every 60 s and on `membership.status`, `transaction.want-closed` and exchange.job. When match jobs or due notification rows wait, the feed stops `MATCH_RESERVE_MS` (1 700 ms, or one feed-call timeout on a short drive) before the deadline; feed-step errors become warnings; the drive then pushes the inbox allow-list, works match jobs, and sends and polls the notification queue. The queue sends at most 20 rows a drive, polls the oldest-polled 50 `sent` rows, stops a pair for 24 hours after any final refusal, and rechecks both index rows, the publication, the listed window, `inbox_address` and `notify` before sending (a stale row drops and counts `dropped_stale`).

A **record link** is `roym:<owner-did>/<record-type>/<record-id>`, at most 256 bytes. The record id is the stable id: an `intent_id`, or `main` for a person's one storefront. It is not the id of one signed version. The grammar lives in `roym_core::link`, and one vectors file (`crates/roym_core/src/link/vectors.json`) drives the Rust parser and the Hub's parser. A client resolves a link at the owner's `catalog`, through its own `exchange.shop-call` with the method `shop.resolve`, then verifies the answer and checks its issuer and id. In the Hub, `records/link.ts` parses and formats the link from the same vectors file, `records/resolve.ts` resolves and checks one, the "Your shop" panel saves a storefront with `storefront.set`, and the listing editor's "Related listings" part links to the owner's own offerings.

##### Evidence at the home exchange

A deal can name one exchange as its **home exchange** (`terms.home_exchange`, the routing id of an `exchange` service). After the deal formed, each party can publish there what the deal shows about the other party. This published record is an **evidence record**. The other party can add a **response** to it, and the publisher can withdraw its evidence record with a **withdrawal**. A response cannot be withdrawn, only replaced. All are signed records of the person, and the exchange owner signs an **exchange receipt** for each one the exchange accepts. See [TERMINOLOGY.md](TERMINOLOGY.md).

**Methods of the home exchange.** The Hub's `/rpc` route reaches the owner of the node for `exchange.evidence`, `exchange.remove-signer`, `exchange.export-evidence` and `exchange.import-evidence`. The other methods are calls from another node.

| Method | Who may call | Input | Answer |
| --- | --- | --- | --- |
| `exchange.publish-evidence` | a verified caller | `{ envelope }`, an evidence record | `{ receipt }` |
| `exchange.respond` | a verified caller | `{ envelope }`, a response signed by the subject | `{ receipt }` |
| `exchange.withdraw` | a verified caller | `{ envelope }`, a withdrawal signed by the publisher | `{ receipt }` |
| `exchange.write-opinion` | a verified caller | `{ envelope }`, an opinion | `{ receipt }` |
| `exchange.report-final` | a verified caller | `{ envelope }`, a final proof signed by one party | `{ receipt }` |
| `exchange.opinion-state` | a verified caller | `{ request }`, a signed `opinion-state-request` | where the opinions of one deal stand |
| `exchange.evidence` | any caller | `{ subject_did, cursor?, limit?, opinions_cursor?, hops?, budget_ms?, visited? }` | `{ records, totals, next_cursor?, opinions, opinion_totals, next_opinions_cursor?, memberships, memberships_left_out?, parts?, truncated? }` |
| `exchange.counterparty-sets` | a verified caller | `{ dids }` | `{ sets: [{ did, counterparties, total, truncated }] }` |
| `exchange.remove-signer` | the owner | `{ signer_dids }` | `{ marked, cleared, more }` |
| `exchange.export-evidence` | the owner | `{ cursor? }` | `{ bundle, next_cursor? }` |
| `exchange.import-evidence` | the owner | `{ bundle }` | `{ imported, skipped }` |

**The receipt comes on a later send.** The exchange stores a new record at once, and readers can see it. The first answer is still the refusal `retry-later` with `data.code` `receipt-pending`, because a node does not sign in its owner's name while it answers another person. The exchange's timed work (`exchange.drive`) signs the receipt, normally within seconds and at most 20 in one run. Send the same envelope again to get it.

The person named by a write is the issuer of the envelope, not the caller. Sending the same envelope again changes nothing and returns the stored receipt, so a write is safe to repeat. A new version of a record names the stored one in the envelope's `supersedes`.

**What an evidence record needs.**

- It proves the deal with both receipt halves. It shows no hidden field (no disclosure) and no quote.
- This exchange is the deal's home exchange, and the two people named are the two parties.
- One of the two parties holds, or held in the last 5 years, a publication at this exchange.
- The person who wrote the deal's quote includes their progress report.
- It holds at most one settlement record and one `commitment-failure` for each commitment, and no `step`. EEP records in `eep_records` must belong to the deal and hold no free text.
- Each commitment id in `not_received` must be one that the publisher can truthfully say they did not receive.
- With the exchange setting `evidence_members_only` on (default off), the publisher must be a member of one of the exchange's authorities. `exchange.set-settings` keeps the stored value when the field is left out.

`exchange.respond` and `exchange.withdraw` also take a response to an opinion and a withdrawal of one (`target` is `opinion`). An answer to an opinion holds text only, and the exchange takes it from the reveal on.

**Reading.** `exchange.evidence` answers 20 records by default and at most 50, newest first by the time the exchange first received each record, and at most 768 KiB. A new version of a record does not move it. Each item has the record, its response and its withdrawal. `totals` counts the subject's records, the withdrawn ones and the ones with a `not_received` entry. `memberships` has the publishers' membership status from the exchange's authorities; a reader judges it against its own trusted authorities. The exchange does not say that a record is true: a reader checks every signed part. `exchange.counterparty-sets` takes at most 20 DIDs and answers at most 100 counterparties for each.

**Friends.** With `hops: 1` from a verified or same-node caller, and with no cursor, the exchange also asks its friend exchanges, by the rules of a passed-on search (`exchange.search`): one hop, never a friend in `visited`, never past `max_hops`, at most 10 a minute for one caller, and at most one start in each 2 seconds. The searches and the reads share that start. The answer has the exchange's own page first, at most 352 KiB, then `parts`, one for each friend: `{ source, outcome, records, totals, memberships, memberships_left_out?, opinions, opinion_totals, truncated? }`. A part has at most 96 KiB and no cursor, and no totals when `outcome` is not `ok`. A friend puts its newest record in first, then opinions up to half of the part, then the other records. An item that does not fit loses the text of its response, then the text of an opinion's first version, then its membership data (named in `memberships_left_out`), and is skipped if it still does not fit. `truncated` is set when a list has a next page or something was left out. A response can then come with no text; `read-evidence` shows it as `not-checked`. A call with a `visited` list and `hops` 0 or absent is answered as a part for the exchange that asked, and a cursor with `visited` is refused. A passed-on read has its own limit of 60 a minute for one forwarding exchange, apart from the searches.

**Limits.** One signer can write 20 records a day, and an exchange takes 2 000 a day in all. It holds at most 50 000 evidence records and 50 000 opinions. A full store refuses new records and removes none. A final proof counts in no daily limit. An evidence record is removed `retention_secs` after the exchange first received it, together with its response and withdrawal; the same deal and publisher cannot publish there again. Every verified call from another node also counts in the caller's limit of 600 an hour, except a passed-on search or read, which has its own limit.

**Removing a flood.** `exchange.remove-signer` takes at most 100 DIDs. It removes every record that each signer wrote at this exchange, and that signer cannot write there again. The read still shows the place of each removed record and response, with `removed_at_secs` and no text, so a reader sees that the owner removed it. One call clears at most 200 records and starts no record after 2 seconds; while `more` is true, the exchange's timed work (`exchange.drive`) clears the rest. `totals` can count a removed record until it is cleared. There is no undo.

`opinions` are the published opinions about the subject, with their own cursor and totals. When one of the two cursors is given, only that list goes on. A person whose membership records are over 96 KiB is named in `memberships_left_out` and gets none.

**Backup.** Evidence records and opinions are not part of `exchange.export`. `exchange.export-evidence` answers signed parts of at most 512 KiB; call it again with `cursor` set to `next_cursor` until there is none. `exchange.import-evidence` takes one part, and skips records whose deal and publisher this node already holds in another state. It also skips the text of each record, response and withdrawal signed by a signer whom the owner removed with `exchange.remove-signer`, so an older part does not bring back a deleted text. `roymctl roym backup create` and `restore-data` do both. The Hub's Backup screen does not hold evidence records or opinions. Records restored on a new node still name the old home exchange, so a reader does not accept them as belonging to the new one.

**Opinions.** An opinion is what one party of a deal thinks of the other: a text, and a rating of `0`, `1` or `2` (higher is better) or no rating. It can name one work step of the deal. It needs both receipt halves, and it can carry the progress report.

An opinion has three states at the home exchange:

| State | Who can read it | It ends |
| --- | --- | --- |
| `sealed` | no method shows it (the exchange's owner can read it in their store, because it is not encrypted) | when both parties wrote, or when the time of the party who did not write ends |
| `revealed` | the two parties | 7 days after the reveal, or after the first final proof when that is later |
| `published` | anyone, with `exchange.evidence` | when retention removes it |

The exchange takes a party's first opinion until the writing time of that party ends. It ends 14 days after the time starts, and never later than 365 days after the deal formed or reached the exchange, whichever is earlier. The time starts when the exchange receives a complete progress report, in a final proof or in another record that carries one:

- for the party that wrote the quote, the first such report that the exchange receives from either party. This party signs every progress report;
- for the other party, only a report that this party sent itself.

A first opinion is also refused when it carries a complete report signed more than 14 days ago and the other party wrote nothing about the deal (a final proof does not count). A new version is taken until publication. From the reveal on, a new version cannot lower the rating, and readers also see the version that stood at the reveal. A **final proof** is a signed record that shows the complete progress report of a deal. The exchange keeps only its times.

`exchange.opinion-state` answers one party of the deal. The request is signed by that party, names the exchange and the caller, and is valid for 5 minutes. Before the reveal the answer says that the other party wrote, and not what. A person who is not a party gets `unknown`, as for a deal that the exchange does not hold.

**The opinions of this node.** These are methods for the owner of the node, except where the table says otherwise.

| Method | Input | What it does |
| --- | --- | --- |
| `transaction.write-opinion` | `{ agreement, rating?, text, step? }` | signs an opinion, or a new version of it, and queues it. `step` is the record id of a work step. For a deal with no home exchange the node keeps it, in the state `kept` |
| `transaction.delete-opinion` | `{ agreement }` | deletes a `kept` opinion |
| `exchange.read-opinion-state` | `{ agreement, home_exchange }` | asks the home exchange, checks each opinion, and keeps the answer in the watch of the deal |
| `exchange.deal-watches` | `{ agreements }`, at most 100 | what this node knows about the watched deals |
| `exchange.watch-deals` | `{ deals }`, at most 100 | only `transaction` of the same node calls it: watches ended deals |

`transaction.respond` and `transaction.withdraw` take `target` `opinion`. A withdrawal waits while the opinion is on its way.

**Final proofs.** `transaction.drive` watches every ended deal that has a home exchange, at most 100 in one run, in turns. `exchange.drive` asks the home exchange about each watched deal: first within a day, then daily while a final proof set the window or for the first 14 days, and then weekly, until the time to write ends. When the other party wrote and this node's own time has no end yet, `transaction` signs a final proof, at most 5 in one run. So the other party learns that the work ended. `exchange.drive` makes at most 2 calls in one run for sends and questions together, which is about 2 880 a day. A watched deal that nobody writes about takes about 65 questions: daily for 14 days, then weekly until the 365-day limit. So about 44 new ended deals a day fill that schedule. More than that makes the questions late, but a person who opens the deal asks at once.

**Publishing from a deal.** These are methods of `transaction`, for the owner of the node. Each one signs a record for the deal's home exchange and queues it. `agreement` is the id of the quote record.

| Method | Input | What it signs |
| --- | --- | --- |
| `transaction.publish-outcome` | `{ agreement, not_received? }` | an evidence record about the other party |
| `transaction.respond` | `{ agreement, target, author_did, text, records?, declines? }` | a response to what `author_did` published about this deal |
| `transaction.withdraw` | `{ agreement, target, label }` | a withdrawal of what this node published about this deal |

`target` is `evidence` or `opinion`. For `opinion`, `records` and `declines` are refused. `label` is `settled-otherwise`, `forgiven` or `complaint-withdrawn`. Each answers `{ record_id, left_out, state }`. `state` is `not-queued`, `waiting`, `accepted` or `stopped`. One record of each kind for one deal can be open (`not-queued` or `waiting`) at a time. `transaction.withdraw` also waits for the evidence record of the deal: while that one is open it answers `outcome-in-progress`, because a withdrawal that reached the exchange first would be refused for good.

**Reading where the records stand.** `transaction.outcome { agreement }` is a read for the owner of the node. It signs nothing, so it also works when the node can no longer sign. It answers:

- `home_exchange`, and `other_did`, the other party of the deal;
- `records`: at most one row for each kind (`evidence`, `response`, `withdrawal`, `opinion`, `opinion-response`, `opinion-withdrawal`, `final-proof`), with `kind`, `state`, `record_id`, `code`, `published_record_id`, `already_withdrawn` and `updated_at_secs`, and no signed text. `published_record_id` is the version that the exchange holds, as far as this node knows. It can be older than `record_id`;
- `may_list`: the commitments that an evidence record made now may list as not received;
- `refused`: why a record made now would be refused, when it would be;
- `opinion`: `words` (the rating, text and step of the version that the exchange holds; while it holds none, of the version on its way), `first_write_until_secs` (14 days after the report that the work ended, when the node holds one) and `refused`. A deal with no home exchange has `words` only.

It refuses with `deal-not-formed`. For a deal with no home exchange it leaves `home_exchange` out, and `refused` is `no-home-exchange`. The other outcome methods of an evidence record refuse such a deal.

The node chooses the records that go in. For each commitment this is the receiver's confirmation, or else the giver's claim, and the signed failure when there is one. `publish-outcome` adds the newest progress report that this node holds. The party that wrote the quote must have one. It also adds the EEP versions of the deal, with each demand and its decline. A demand with no decline goes in only for the EEP holder, and only while it is unanswered. `respond` takes `records` (at most 16 record ids) in place of the node's own choice, and `declines` names demands whose decline goes in. `left_out` names every record that did not go in. When a record would be too large (64 KiB) or hold more than 8 EEP records, EEP records leave first, then claims, then confirmations. The node runs the same checks as the exchange before it signs.

**Sending.** `transaction` gives each record to its own node's `exchange`, which sends it to the home exchange. `exchange.drive` makes at most 2 calls in one run. It asks the home exchange who signs its receipts, sends the record, and checks the receipt. A send is `accepted` only with a receipt that passes these checks: it is signed by that signer, it names the record, the agreement, the subject and the exchange, and it is at most 4 KiB. When the exchange is busy or cannot be reached, the send stays `waiting` and is tried again, after 1 minute and then with pauses up to 6 hours, for 30 days. Any other refusal stops it. Ended sends are kept for 30 days. `transaction.drive` takes the results into the deal. After `not-latest`, the next record of the same kind names the record that the exchange holds.

| Method | Who may call | Input | Answer |
| --- | --- | --- | --- |
| `exchange.send-reputation` | `transaction` of the same node | `{ envelope, home_exchange }` | one send |
| `exchange.reputation-sends` | the owner | `{ record_ids? }`, at most 100 | `{ sends: [{ record_id, home_exchange, state, code?, stored_record_id?, issuer_did?, receipt?, already_withdrawn? }], truncated? }`, at most 200 |

`code` says why a send waits or stopped: a code from the home exchange, or `exchange-unreachable`, `no-receipt-signer` (the exchange has no signer for receipts yet), `no-exchange` (this node's `exchange` cannot send), `receipt-not-valid` or `send-lost` (the signed text is gone, so make the record again).

**Reading another exchange.** The node reads and then checks every signature itself. It never takes the exchange's word that a record is true.

| Method | Who may call | Input | Answer |
| --- | --- | --- | --- |
| `exchange.read-evidence` | the owner | `{ exchange, subject_did, cursor?, record_ids?, hops? }`, `record_ids` at most 20 | `{ records, totals, next_cursor?, parts? }` |
| `exchange.read-counterparty-sets` | the owner | `{ exchange, dids }` | `{ source: "exchange-statement", sets }` |

Each record, response and withdrawal of an answer has a `state`: `checked`, `failed` (with `code`) or `not-checked`. Only a checked part shows content, and a failed response or withdrawal changes nothing in the record beside it. Membership is labelled against the reader's own trusted authorities. One call checks at most 560 signed records and answers at most about 900 KiB; ask again with `record_ids` for the rest. `totals`, the record ids and the times are the exchange's own statement, and so are the counterparty sets.

An exchange can list one record twice, or two versions of one record. Of the items of one deal and publisher, only the first that passes is `checked`. The others are `failed` with `repeated-record`. The node compares the items of one answer only, so a caller who reads more pages, or who asks again with `record_ids`, must do the same over all the answers.

With `hops: 1` the exchange also asks its friends, for a first page only. The answer then has `parts`, one for each friend: `{ source, outcome, records, totals?, opinions, opinion_totals?, truncated? }`. The node checks each part against that friend, not against the exchange that passed it on, and takes its membership data from the part. All parts share the 560 checks and the 900 KiB of the call, the exchange's own page first. The question is tried once and waits 2.4 s; without `hops` it waits 2 s. `exchange.read-counterparty-sets` and `exchange.read-opinion-state` are tried once too.

The read can be refused with `source-unreachable` (`-32603`), `evidence-answer-too-large`, `too-many-records`, `hops-not-allowed` (`hops` with a cursor or with `record_ids`, or above 1) or `evidence-parts-refused` (a part of no `did:key`, a source twice, or the answering exchange itself), and with any refusal of the other exchange.

The outcome methods can be refused with these codes, with a `-32602` error, and also with the codes of the exchange's checks above.

| `data.code` | Meaning |
| --- | --- |
| `deal-not-formed` | both halves of the agreement are not here |
| `no-home-exchange` | the deal names no home exchange |
| `outcome-in-progress` | a record of this kind for this deal is still on its way; for `transaction.withdraw`, also while the evidence record is |
| `outcome-too-large` | too large, also with everything left out that can be left out |
| `too-many-records` | more named records than a response holds |
| `record-not-allowed` | an answer to an opinion that names records or declines, or `delete-opinion` for an opinion that is not `kept` |
| `not-a-party` | `author_did` is not the other party of the deal |
| `no-such-record` | a named record or decline that this node does not hold |

The export of `transaction` has an `outcomes` section, which holds no signed text. After an import, a record that was still waiting is `stopped` with `send-lost`. A final proof that was waiting is watched again, and a `kept` opinion stays.

**Refusals.** A refusal is JSON-RPC error `-32602` with `data.code`.

| `data.code` | Meaning |
| --- | --- |
| `no-exchange` | this node has no exchange settings |
| `record-refused` | the envelope does not verify, or a record in it does not |
| `disclosure-not-allowed`, `quote-not-allowed` | the record shows a hidden field or a quote |
| `agreement-not-proved` | the receipt halves do not prove the deal |
| `snapshot-missing`, `snapshot-not-writer`, `snapshot-incomplete` | the progress report is missing, is not the writer's, or does not cover every commitment |
| `unsupported-version`, `unsupported-record-type`, `record-count`, `multiple-deals`, `duplicate-record`, `halves-disagree`, `terms-mismatch`, `party-mismatch`, `commitment-mismatch`, `missing-terms`, `field-invalid` | the records do not make one consistent deal |
| `not-home-exchange` | the deal names another exchange |
| `not-a-party` | the two people named are not the two parties |
| `no-publication-here` | neither party has a publication at this exchange |
| `too-many-records`, `record-not-allowed` | more settlement or failure records than allowed, or a record type that is not allowed here |
| `eep-record-unrelated`, `eep-record-has-text` | an EEP record does not belong to the deal, or holds free text |
| `not-received-invalid` | a `not_received` id that the publisher cannot claim |
| `no-such-record` | a response or withdrawal with no evidence record to be about |
| `not-the-subject` | a response that is not from the subject of the record |
| `not-latest` | a new version that does not name the stored one; `data.record_id` is the stored one |
| `superseded` | a version that was already replaced |
| `older-record` | the progress report is older than the stored one. A response can leave out a report that the evidence record already shows |
| `withdrawn` | a new version of a withdrawn record |
| `already-removed` | the record was removed, by retention or by the owner |
| `signer-removed` | the owner removed this signer |
| `members-only` | `evidence_members_only` is on and the publisher is not a member |
| `rate-limited`, `store-full` | a daily limit, or the 50 000 evidence records or 50 000 opinions, is reached |
| `too-many-dids` | more than 20 DIDs in `counterparty-sets`, or more than 100 in `remove-signer` |
| `subject-required` | `evidence` with an empty `subject_did` |
| `empty-did` | `remove-signer` with an empty DID |
| `bad-cursor` | `export-evidence` with a `cursor` that this exchange did not give |
| `bundle-refused` | `import-evidence` with a part that is damaged, belongs to another owner, or does not hold evidence rows that fit together |
| `bundle-version` | `import-evidence` with a part of another schema version |
| `window-closed` | the time to write the first opinion ended |
| `rating-lowered` | a new version of a revealed opinion with a lower rating |
| `opinion-published` | a new version of a published opinion |
| `agreement-unknown` | a final proof of a deal that this exchange has nothing about |
| `request-expired` | an `opinion-state-request` that is older than 5 minutes |
| `receipt-pending` | the record is stored and its receipt is not signed yet; send the same envelope again |
| `signing-not-enrolled`, `signing-certificate-expired`, `signing-certificate-stale`, `receipt-not-signed` | the exchange cannot sign a receipt, so it stored nothing; send again later |
| `retry-later` | another write got in between; send the same envelope again |

##### Contact questions

A person can ask their contacts what they know about another person, one level. There is no new wire method. The question and the answer are signed records that travel as cards in the direct chat of the two nodes. `transaction` signs, files, checks and stores them. All methods are for the owner of the node only.

| Card type (version 1) | Payload |
| --- | --- |
| `reputation-question` | `{ question_id, conversation, salt, subject_hash, expires_at_secs }` |
| `reputation-answer` | `{ question_id, part, of }` and exactly one of `presentation` or `opinion` |

`question_id` and `salt` are 32 lower-case hex characters. `subject_hash` is the hex SHA-256 of the 16 salt bytes followed by the DID of the person asked about. So the question does not name the person, but a contact with changed software can test the hash against every DID they know. A question lives 3 days. A `presentation` holds one deal: both receipt halves and the newest progress record, with no quote and no disclosures. An `opinion` holds one opinion of the contact about the person, with the deal that proves it.

| Method | Input | Output |
| --- | --- | --- |
| `transaction.ask-contact` | `{ subject_did, contact_did }` | `{ question_id, state, expires_at_secs }`; `state` is `sent` or `not-sent` |
| `transaction.asked-contacts` | `{ subject_did }` | `questions`, newest first, at most 40, each with `question_id`, `contact_did`, `asked_at_secs`, `expires_at_secs`, `state`, `of?` and `arrived` (the number of parts) |
| `transaction.contact-answers` | `{ question_id }` | `contact_did` and `answers`, at most 8, each with `part`, `received_at_secs` and `content`. `content.kind` is `deal` (with `view`) or `opinion` (with `rating`, `text`, `home_exchange?`, `written_at_secs` and `view`) |
| `transaction.contact-questions` | `{}` | the received questions that are `waiting` or `begun` and not expired, at most 100, each with the number of cards `sent` |
| `transaction.contact-question` | `{ asker_did, question_id }` | the 20 newest formed deals with the person, each with its opinion if there is one (`opinion.at` is `kept` or `at-exchange`), and `of` and `items` for what was chosen already |
| `transaction.answer-contact` | `{ asker_did, question_id, item: { kind, agreement }, of }` | `{ part, of, sent }`. `kind` is `deal` or `opinion`, and `of` is the number of cards that the person chose, 1 to 8. `sent: false` means that the card did not go; the same call sends it again |
| `transaction.decline-contact` | `{ asker_did, question_id }` | `{}`. Also ends an answer that has begun |
| `transaction.contact-settings` | `{ answer_contacts? }` | `{ answer_contacts }`, `ask` (the default) or `off`. It writes when the field is given |

A refusal is `-32602`, and `data.code` names it.

| Code | When |
| --- | --- |
| `subject-is-owner`, `contact-is-subject` | the person asked about is the owner, or is the contact itself |
| `not-a-contact` | the contact list has no row with a conversation address for this contact |
| `already-asked` | an open question to this contact about this person exists |
| `too-many-contacts` | 20 open questions about this person exist |
| `too-many-questions` | 10 questions to this contact in the last 24 hours |
| `question-unknown`, `question-expired`, `question-closed` | there is no such received question, it expired, or it takes no more answers |
| `item-not-allowed` | the item is not a formed deal with the person, or there is no such opinion |
| `bad-count` | `of` is not 1 to 8, or differs from the first card, or no part is free |
| `opinion-not-published`, `opinion-withdrawn`, `home-exchange-silent` | the opinion is at an exchange, and it is not public, was taken back, or the exchange does not answer |
| `answer-too-large` | the card does not fit in one signed record |

**What the contact's node does.** It files a question only from a message of a contact, signed by that contact, and at most 10 from one asker in 24 hours. It compares the hash with the other parties of its own formed deals (`transaction.counterparties { limit: 500, formed_only: true }`). Nothing goes back to the asker unless the owner sends it. The asker sees the same words for "no deal", "off", "declined" and "not a contact". A question card in `transaction.thread` has `data.subject_did` for the person who may know it, and a received one has `data.standing`: `waiting`, `no-match`, `begun`, `answered`, `declined` or `about-the-asker`, or, with no row, `off`, `expired`, `not-a-contact` or `too-many`.

**What the asker's node checks.** An answer is taken only when its signer is the contact that got the question, its `question_id` matches, it was signed before the question expired, the two parties of the deal are that contact and the person asked about, and an opinion was written by that contact. It can arrive after the expiry. A card that fails is refused, and the reason names the check.

**Upkeep and backup.** `transaction.drive` takes back an unsent card of an expired question (at most 20 cards a run), and removes a question and its answers 90 days after it expired. `transaction.export` holds the questions that the owner sent (the newest 100) and received (at most 100 unexpired) and the setting. It holds no checked view of an answer. The signed cards are in `conversation.export`. An imported card cannot be checked again and shows the reason `contact-card-from-backup`.

`exchange.read-opinion-state` takes an optional `with_signed_text`. The answer then has `mine_signed_text`, so that the owner can show a published opinion to a contact.

##### Shown records

A person can show the other person of a direct chat one of their formed deals, or numbers about all of them. There is no new wire method. Each is a signed record that travels as a card in the chat. `transaction` signs, files, checks and stores them. All methods are for the owner of the node only.

| Card type (version 1) | Payload |
| --- | --- |
| `shown-deal` | `{ conversation, presentation }`: both receipt halves and the newest progress record, with no quote and no disclosures |
| `standing-card` | `{ conversation, first_agreement_at_secs, agreements, distinct_counterparties, outstanding: [{ currency, total_minor }] }`. At most 16 currencies, each once, in order |

The signer is the person the record is about. For a deal the signer is one of its two parties.

| Method | Input | Output |
| --- | --- | --- |
| `transaction.standing-card` | `{}` | the numbers as they would be signed now. It signs nothing |
| `transaction.showable-deals` | `{ limit?, offset? }`, 50 by default and at most | `{ deals: [{ agreement, other_did, formed_at_secs, state? }], more }`: the formed deals, newest first |
| `transaction.show` | `{ conversation, item }`; `item` is `{ kind: "deal", agreement }` or `{ kind: "standing-card" }` | `{ sent, record_id }`. `sent: false` means that the card did not go; calling again signs a new one |
| `transaction.shown-records` | `{ subject_did }` | `{ deals, standing_card? }`: what this person showed, newest first, at most 50 deals |

| Code | When |
| --- | --- |
| `not-a-direct-chat` | the chat is a group, or has no other party |
| `deal-not-formed` | both parties have not signed the deal |
| `nothing-to-show` | there is no formed deal to count |
| `outstanding-unknown` | `obligation.outstanding` failed. Nothing is signed, so a card never states a total that was not read |
| `too-many-currencies` | the totals are in more than 16 currencies. The list is never cut |
| `answer-too-large` | the card does not fit in one signed record |

**What the receiver's node does.** It takes a card only when the signature is good, the record names this chat, and, for a deal, the signer is one of its two parties. It also refuses a card when the signer is clearly not the sender: the signer is a saved contact who did not write from their address, the message comes from the address of a saved contact with another DID, or the chat has a checked enquiry or quote from the other side with another signer. The card row then has the reason `signer-not-sender`. The node compares when the card arrives and does not look again, so a card that arrives before the quote is taken. The Hub compares the signer again with the checked enquiries and quotes from the other side each time it draws the chat, and says when another person signed the card. It keeps the checked view and no signed text. For one person it keeps the newest standing card and at most 50 deals, and in all at most 2 000 of each. When the store of deals is full, the person with the most deals loses their oldest one, so a new person can always show a deal. When the store of standing cards is full, the oldest card goes. The sender's own copy of the card keeps what was shown.

**Upkeep and backup.** `transaction.drive` removes a shown record 90 days after it arrived, at most 20 a run. No backup holds them. An imported card cannot be checked again and shows the reason `contact-card-from-backup`.

**The view in the Hub.** It reads `transaction.shown-records`, the contact methods above, `exchange.sources`, `exchange.read-evidence` for at most 4 exchanges, and `exchange.read-counterparty-sets` once for each exchange that lists at least 5 other publishers, and again when the person asks after a failure. The warnings and labels are computed in the Hub.

##### Bad input and parameter validation

When a client sends invalid parameters to a Roym method:

- **Error code `-32602`.** The service answers with JSON-RPC error code `-32602` ("Invalid params").
- **Error data.** The error object includes `data: { "field": "<field_name>" }` pointing to the first invalid, missing, or unknown field. When no field can be named, for example when `params` is not a JSON object, `data` is absent.
- **Unknown fields.** Local-only methods refuse unknown fields with `-32602`. Wire-reachable methods ignore unknown fields so that a newer node can call an older one; a renamed or removed field still breaks the call. Record types inside an input (for example `BrowseQuery` inside `exchange.find`'s `query`) ignore unknown keys, so a misspelled nested key is dropped, not refused. A remote reply is read with `method::read_reply` (or `call_sibling`), never by parsing it as `Response`, because a `null` result would be lost.
- **Nested blocks.** A wrong type inside a nested block is refused with `-32602`; `data.field` names the deepest field it can, which for a tagged block such as `area` is the block itself.
- **Group alias key.** Group methods accept the group identifier under either the `conversation` key or the `group` alias key. Sending both keys in the same request is refused as a duplicate field with `-32602` (`data.field = "conversation"`).
- **Profile envelope format.** When calling `contacts.upsert`, pass `profile_envelope` as a serialized JSON string, not a JSON object.
- **Verify envelope format.** Send a signed envelope to a `*.verify` method as text, not as a JSON object.

##### Roym extensions

*Reader: a developer who adds or changes a Roym extension.*

A Roym extension adds typed `details` to a commitment, and work steps to a deal. It never changes the deal's states. Each extension is one JSON manifest in `crates/roym_core/extensions/<id>.json`. The manifests that ship with a build are listed in `MANIFESTS` in `crates/roym_core/src/extension.rs`. They form a fixed registry. There is no run-time install.

The Hub imports the same files in `crates/roym_web/ui/src/extensions/registry.ts`. A test in `roym_core` checks that both lists name the same files in the same order.

A manifest has these keys. Any other key stops the manifest from loading.

- `id`: `[a-z0-9-]`, 1 to 32 characters. `version`: a number, at least 1.
- `kind`: `workflow` or `insight`. An `insight` has only `reads` (a list of codes) and no other key below. No insight ships. A commitment or a listing cannot name one.
- `resource_kinds`: the commitment kinds that may name this extension, for example `service-in-slot` or `goods-or-service`.
- `hooks`: `reserve`, `confirm` and `release`, all three or none. A `service-in-slot` extension needs all three. `prepare` is optional, and only with them.
- `service`: the name of the Roym service that answers the hooks, for example `scheduling`. It is required when there are hooks, and not allowed otherwise. It must name a service of `roym.toml` other than `web`.
- `details`: a list of schemas. Each has a `schema` name `<id>/<name>@<version>`, a list of `fields`, and optional `checks`. `slot-matches-window` is the one built-in check: it ties `slot_id` to the commitment's window.
- `steps`: a list of step types. Each has a `type` name `<id>/<name>`, who may record it (`by`: `giver`, `receiver` or `either`), and its `fields`.

A field has a `name` (`[a-z0-9_]`, up to 32 characters), a `type`, and `required`. The eight types are `text`, `long-text`, `code`, `number`, `money`, `date-time`, `duration` and `choice`. `text`, `long-text` and `code` need `max_len` (at most 512, 2048 and 128 bytes). `number` may have `min` and `max`. `choice` needs `choices`, a list of codes. Every number is an integer. A `code` is an identifier with no language, for example a listing id. `Registry::parse` checks every limit when the manifest loads.

**Labels.** A manifest names no message id. The ids are derived from the codes, by the same rules in Rust (`extension/ids.rs`) and in the Hub (`registry.ts`):

- A field label: `ext-<extension>-<schema name>-<field>`, for example `ext-scheduling-slot-intent-id`.
- A choice: the field label, then `-<choice>`.
- A step name: `ext-<extension>-step-<step name>`.
- In every part, `_` becomes `-`. The schema version is not part of an id. A new schema version that changes what a field means needs a new field name.

Add every derived id to the `## Extensions` section of `en.ftl` and `hi.ftl`. A Hub test checks that both files have exactly these ids.

**Reserve hooks.** An extension that holds a resource, such as a seat in a slot, has a service that answers four local methods. `transaction` calls them as a sibling, on the node of the party that gives the resource. It finds the service from the manifest, so the deal core names no extension. No route sends these methods from the Hub, and no other node can call them.

- `reservation.prepare` takes the commitment's `details`, its `window` and the quote's `intent_id`. `quote.set` and `quote.measure` call it for each commitment the author gives. It answers the window to sign, or a refusal.
- `reservation.reserve` takes `{agreement, commitment_id, details}`. It holds the resource, or refuses. The call is idempotent by (agreement, commitment): a repeat finds the same reservation.
- `reservation.confirm` takes `{agreement, commitment_id}`. It makes the reservation firm. It never takes a resource: it confirms the reservation that exists, or it is refused `reservation-lost` (after a release, or after another booking took the seat) or `reservation-unknown`.
- `reservation.release` takes `{agreement, commitment_id}`. It frees the resource. A key that is unknown or already released answers `released: false`, and that is not an error.

A refusal is `invalid_params` with a reason in `data.code`. The deal core accepts only a code of the form `[a-z0-9-]` up to 64 bytes, because it signs the code into a snapshot. Any other answer is an error and not a refusal, and the call is tried again later.

The `scheduling` service keeps a seat as rows in its `reservations` collection. A seat is taken by one unique insert (`rsv:` row first, then its `seat:` row) so of two calls that race only one wins. No seat row is deleted or overwritten. A release adds a `free:` row, and the next booking takes the seat in the next round. A reservation that is not confirmed within 15 minutes can be taken over, but only when another booking needs its seat: nothing runs on a timer. That booking ends the old reservation with one unique insert of a `decided:` row (`lapsed`) and a `free:` row, and takes the seat. A confirm that comes after the 15 minutes still works while nobody took the seat. A confirmed reservation never lapses. A restore keeps the agreements and the seats in step: import the `scheduling` bundle, then the `transaction` bundle. The `transaction` import takes the seat of each restored agreement again, and lists the ones it could not (`reservations_failed`). In that case, import the `scheduling` bundle and then the `transaction` bundle again.

**Availability.** The `scheduling` service answers four local-only methods, and the Hub's listing form calls them. `availability.set` takes `{intent_id, slots}` where each slot is `{start_secs, end_secs, capacity}`, and answers `{intent_id, slot_ids}`. `availability.get` and `availability.remove` take `{slot_id}`; the first answers the slot or `null`, the second answers `{removed}`. `availability.list` takes `{intent_id, from_secs?, to_secs?}` and answers `{slots}`. A slot row is `{slot_id, intent_id, start_secs, end_secs, capacity}`. `slot_id` is derived from the listing and the window, so `catalog` and `transaction` derive the same id.

**Commitment failure.** The writer of an agreement confirms its own reservations at once. The counterparty's node confirms its own when it files the writer's countersigned half. If the confirm is refused, the node signs one `commitment-failure` record (`{agreement, conversation, commitment_id, reason}`), stores it, and sends it as a card with no disclosures. The reason and signer depend on the commitment: a seat or other giver-owned hold fails with `reservation-lost` signed by the commitment's giver, and an `eep-return` claim fails with `eep-claimed` signed by the receiver (the EEP issuer). A send that fails is repeated with the same record. The writer files the card only from the commitment's hold owner, only while the agreement is `agreed`, and only when no settlement half exists for it. The next snapshot shows the commitment `failed` with its reason, and every commitment that is still `promised` or `payment-requested` shows `cancelled` with `other-commitment-failed`. The agreement is then `closed` if every commitment is final. After each snapshot, every node releases the reservations of its own commitments that show `failed` or `cancelled`. It writes a `released:<agreement>:<commitment>` ledger row when a release works, and the next `transaction.sync` repeats a release that failed. `transaction.sync` answers `unsent_failures`: the number of failure records that this sync could not sign or send, which the next sync tries again.

**Steps.** A step record is one signed work step of an extension, for one commitment of a formed agreement. The manifest declares the step types. A step does not change any deal state. Its `data` is hidden like a commitment's `details`: the record holds one `_sd` digest, and the card carries the disclosure. `data` is a JSON object of at most 8 KiB. For a known extension it must also fit the step's `fields`.

- `step.add` takes `{agreement, commitment_id, step_type, data?}`. It signs the record, stores it, and sends the card to the other party. A party records one step of a type once for each commitment. A repeat answers with the stored record and `state: "already-recorded"`. If the first send failed, the repeat sends the card again.
- `step.list` takes `{agreement}`. It lists the steps of the agreement, oldest first, each with its plain `data`, `verified`, `checked` and its signed `envelope`. `checked` is false when this node does not know the extension.
- `step.verify` takes `{envelope, disclosures?}` and answers like `fulfilment.verify`.
- `roymctl roym step add --agreement <rec_…> --commitment <id> --type <extension>/<name> [--data <json>]` and `roymctl roym step list --agreement <rec_…>` call these methods.

An agreement holds at most 64 step rows, of both parties together. A receiving node checks the card against the agreement: parties, conversation, issuer and role, and the commitment's extension. For a known extension it checks the step against the manifest's rules (step type, role, data schema); for an unknown extension it files the step marked not checked. It also checks the size limit and step count, and does not look at whether the agreement or commitment is closed. A backup carries the steps in the `steps` section, and an import checks every row again. A step's own fields have no derived label yet. A step type with fields needs that rule first.

**Checks.** One set of functions in `crates/roym_core/src/extension/check.rs` decides whether a commitment's extension is valid. `DealTerms::validate`, the check of a quote with hidden fields and the presentation checker all call it. A node that does not know the extension checks only the shape of `details` (the `extra` limits, the id and schema names). It marks the commitment as not checked.

**Extension manifests and chat widgets.** Extension manifests are JSON files under `crates/roym_core/extensions/`. Manifests come in three kinds: `workflow` (e.g. `scheduling.json`, `one-shot.json`), `insight`, and `chat` (e.g. `poll.json`). A `chat` manifest declares `widgets`: widget types, semantic tag, typed fields, and choice field rules (`min_choices`, `max_choices`). Widget labels derive into catalog string IDs: `ext-<ext>-widget-<type>` for the widget type and `ext-<ext>-widget-<type>-<field>` for each field label.

**Refusals.**

| Code | Meaning |
|---|---|
| `extension-unknown` | `quote.set`, `intent.set`, `step.add` or `widget.send` names an extension this node does not know. `agreement.accept` refuses it when this node gives that part of the deal. |
| `details-invalid` | A field of `details.data` or step `data` does not fit its schema, or step `data` is not an object. |
| `details-mismatch` | `details` and the extension do not match, or the schema is not one of the manifest's. |
| `extension-shape` | The id, the schema name or `details.extra` has a wrong shape or is too large. `intent.set` sends it for a bad extension id or version. |
| `slot-details` | `slot_id` does not match the commitment's window. |
| `no-such-slot` | `quote.set` or `quote.measure` names a slot that this node does not hold. |
| `slot-not-in-offering` | The slot belongs to another listing than the quote's. |
| `schedule-differs-from-slot` | The commitment's window is not the slot's window. |
| `slot-unavailable` | The slot is gone, or it has no seats. It is the reason of a `reserve-failed` answer or a `not-formed` agreement. |
| `slot-taken` | Every seat of the slot is held. It is the reason of a `reserve-failed` answer or a `not-formed` agreement. |
| `step-type-unknown` | `step.add` names a step type that the commitment's extension does not declare. |
| `not-your-step` | The manifest does not let this party of the commitment record that step type. |
| `step-data-too-large` | A step's `data` is more than 8 KiB. |
| `too-many-steps` | The agreement already holds 64 steps. |
| `booking-required` | A listing names `scheduling` and has no `booking` block. |
| `price-required` | An intent names a `currency` entry in `accepts`, or an extension, and has no `price`. |
| `field-not-for-kind` | `intent.set` or a verifier reads a field the intent's `kind` does not allow; `data.field` names it. |
| `accepts-too-many`, `accepts-duplicate-kind`, `accepts-categories` | An `accepts` list has more than 3 entries, two entries of one kind, or a goods-or-service entry with 0 or more than 8 category codes. |
| `want-required`, `want-description`, `want-categories`, `want-gives`, `want-area`, `want-close-time`, `want-window`, `want-budget` | A want is missing its block, its description or categories, its gives list, or has an area, close time, window or budget outside the limits. |
| `service-list-translation` | A translated `includes`, `excludes` or `prerequisites` list does not have the original's number of items. |
| `intent-too-large` | The signed intent payload would pass 64 KiB. `data` carries `bytes` and `max`. |
| `not-an-offering`, `no-currency-accepted` | Reasons (`data.reason`), not codes: an as-listed path (`enquiry.set`, the owner's answer, `quote.from-offering`) was given a want, or the offering accepts no currency. The code is `as-listed-not-complete` or `as-listed-waiting`. |
| `not-a-want`, `want-not-verified`, `own-want`, `want-closed` | `quote.set` with `want` names an offering (`not-a-want`), a want envelope that does not verify (`want-not-verified`), the caller's own want (`own-want`), or a want past its close time (`want-closed`). `want-closed` and `want-unknown` are also `deal-decline` codes and join `DECLINE_CODES`. |
| `want-unknown` | `transaction.close-want` named an offering or unknown intent; also the automatic bid decline code for a want the node does not hold. |
| `home-exchange-invalid`, `home-exchange-set-by-node` | A quote terms `home_exchange` is not a `did:key`, or `quote.set` supplied `home_exchange` for a quote answering an enquiry (the node fills it from `found_at`) or a demand (the node takes it from the deal that issued the EEP). |
| `category-invalid` | A `category` in quote terms does not have the form of a category code. |
| `category-read-failed` | `quote.set` could not read the offering or want that gives the category. Nothing was signed; try again. |
| `published-to-limit` | A client publish would add a 17th exchange address for one intent in `published_to`; the call is refused before any remote publish call. |
| `widget-version` | A widget definition has an unsupported version. |
| `widget-json` | A widget definition or answer is not valid JSON. |
| `widget-rules` | A widget definition breaks extension rules for a known type. |
| `widget-refused` | `widget.answer` was called on a widget whose definition was refused. |
| `widget-too-large` | A widget definition is larger than 8 KiB. |
| `widget-shape` | A widget definition violates shape rules (e.g. missing prompt, invalid field types, duplicate choice codes). |
| `not-a-widget` | `widget.answer` was called on a message that is not a widget. |
| `image-type` | `intent.image-put` finds bytes that are not a readable JPEG, PNG or WebP, or a thumbnail that is not a JPEG. `data.image` is `full` or `thumb`. |
| `image-too-large` | An upload part is over 512 KiB, an image over 2,000,000 bytes or a side over 4,096, or a thumbnail over 32,768 bytes or a side over 512. `data.image` is `part`, `full` or `thumb`. |
| `image-metadata` | A picture carries a segment or chunk that is not on the node's allowed list, or bytes after its end marker (`data.segment` is `trailing`). `data.segment` names the segment. |
| `image-part-unknown` | `intent.image-put` names 0 or more than 4 parts, or a part whose row is gone: the client uploads it again. |
| `image-unknown` | `intent.set` names an image reference the node did not store, or one that differs from the stored image. `data.hash` names it. |
| `images-too-many` | An offering names more than 8 images. |
| `attribute-duplicate`, `attribute-value` | An offering or a variant names one attribute code twice, or a value of a known attribute does not have the type the taxonomy gives it (`attribute-value`, `data.attribute`). The type check runs in `intent.set` only. |
| `variants-too-many`, `variant-id`, `variant-label`, `variant-label-languages`, `variant-price` | An offering has more than 32 variants, a variant id is not 1 to 32 characters of `[a-z0-9-]` or appears twice, a label is empty or too long, a label does not use the offering's languages, or a variant amount is out of range or not the lowest. `data.variant` names the variant. |
| `variant-required`, `variant-unknown`, `variant-not-offered` | Reasons (`data.reason`), not codes: an as-listed path needs a variant the offering has, names one it does not hold, or names one on an offering that offers none. The code is `as-listed-not-complete` or `as-listed-waiting`. A malformed `as_listed.variant` is refused by `enquiry.set` with `data.reason` `variant-unknown` under `as-listed-not-complete`. |
| `image-not-found` | `shop.image` or `intent.image-get` has no image for the hash, or `shop.image` finds no current active offering or current storefront that names it. |
| `storefront-name`, `storefront-about`, `collections-too-many`, `collection-shape`, `featured-shape` | A storefront's name is empty or over 128 bytes, its about text is invalid, it has more than 16 collections, a collection's name or ids break the shape, or its featured list breaks the shape. |
| `storefront-too-large` | A storefront is over the 64 KiB signed limit. |
| `storefront-intent-unknown` | `storefront.set` names an offering that is not one of the owner's active offerings. `data.intent_id` names it. |
| `storefront-mismatch` | `exchange.publish` carried a storefront that verifies and belongs to another person. A storefront this build cannot verify is ignored and does not block the publish. |
| `link-shape`, `links-too-many` | An offering's link is not a record link, has an unbounded hint, repeats a relation and link, or there are more than 16. `data.link` names the link. |
| `link-relation`, `link-target`, `link-hint-required`, `link-unknown` | `intent.set` refused a link at save: an unknown relation code, a target that is not another offering or is the offering itself, another person's link with no `shop_address`, or an own offering that is not active when the saved version is active. `data.relation`, `data.link` or `data.intent_id` names it. |
| `record-not-found` | `shop.resolve` found no current active offering or current storefront for the link. Every hidden case gives this one answer. |
| `storage-full` | The owner's blob store is full (`quota-exceeded`). |
| `shop-address-required` | `intent.set` saved an offering with no `shop_address` in its input or its profile. |
| `shop-method-not-allowed` | `exchange.shop-call` named a `shop.*` method this build does not allow. No call is made. `data.method` names it. |
| `shop-answer-too-large` | A shop's answer is over the method's cap: 768 KiB for `shop.image`, 256 KiB for `shop.resolve`, and 800 KiB for `shop.browse`, also when `exchange.shop-browse` reads one page. |
| `thumbnail-mismatch` | `exchange.publish` received a `thumbnail` on an offering with no image (`no-image`), over 32,768 bytes (`too-large`), with a non-JPEG payload (`type`), or whose SHA-256 differs from `images[0].thumb_hash` (`hash`). `data.reason` names it. |
| `browse-query` | A browse query breaks a bound: a category or attribute code is not a token, too many attribute filters or `in` values, a range has no bound or is reversed, a price currency or bound is bad, an area is out of range, text is too long, a price sort has no price filter, more than 32 `intent_ids`, a repeated or malformed id, or the page size or cursor is bad. `data.field` names the field. |
| `shop-unreachable`, `source-unreachable` | The shop's or exchange's node did not answer, or answered an error at the connection level. `data.reason` is `timed-out`, `not-found`, `refused`, `not-started` or `unreadable`. |
| `source-answer-too-large` | An exchange's answer to `exchange.browse-source` exceeded the 800 KiB raw-JSON cap (`data.bytes`, `data.cap`) or returned more results than `query.page.size` (`data.reason = "results"`, `data.count`, `data.limit`). |
| `widget-not-found` | The widget id named in `widget.answer` was not found in the conversation. |
| `widget-deleted` | The widget named in `widget.answer` was deleted. |
| `answer-too-large` | A widget answer body is larger than 8 KiB. |
| `answer-invalid` | A widget answer violates field rules (e.g. choice code not among declared options, missing required field). |

#### Call a JSON-RPC method on a WASM app via HTTP Proxy

> [!TIP]
> You can use `roymctl alias <APP_DID> --nickname <NICKNAME> --interface <INTERFACE_NAME>` to get the full Host header.

```bash
# Host header format: <NICKNAME>-s<APP_DID_HASH>[-i<INTERFACE_HASH>].localhost
curl -X POST http://localhost:7960/ \
  -H "Host: $(roymctl alias <APP_DID> --nickname <NICKNAME> --interface <INTERFACE_NAME>)" \
  -H "Content-Type: application/json" \
  -d '{
    "jsonrpc": "2.0",
    "method": "greet",
    "params": ["Syneroym User"],
    "id": 1
  }'
```

#### Call a TCP service via HTTP Proxy
```bash
# Simple GET request
curl http://localhost:7960/api/data \
  -H "Host: my-tcp-service-s<APP_DID_HASH>-i<INTERFACE_HASH>.localhost"
```

#### Person Sessions at the Client Gateway (ADR-0016 §0.5)

By default, unauthenticated requests arriving at the client gateway are proxied presenting the **node's own DID** as caller, which downstream handlers and WASM guests see as `self-asserted`.

To act as a verified person identity, a client opens a session with the gateway:

1. **Delegate a Session Key with `roymctl`**:
   ```bash
   roymctl session delegate --as alice --out session-key.json --registry-url http://localhost:7961
   ```
   Generates a fresh temporary key pair and mints a `DelegationCertificate` signed by Alice's master identity (with `session_auth` scope), publishing Alice's master anchor.

2. **Login with `roymctl`**:
   ```bash
   roymctl session login --as alice --gateway-url http://localhost:7960 --registry-url http://localhost:7961
   # Or using a pre-minted session key file:
   roymctl session login --session-key-file session-key.json --gateway-url http://localhost:7960
   ```
   Requests a cryptographic challenge from the node auth service, signs the session assertion, submits the login request, and stores the session token in `<config-dir>/sessions/<sanitized-gateway-url>.json` (mode 0600 on Unix).

3. **Inspect Session Status**:
   ```bash
   roymctl session status --gateway-url http://localhost:7960
   ```

4. **Use Session with `curl`**:
   Present the session token via either the `syneroym_session` cookie or `Authorization: Bearer` (Cookie takes priority when both are present. If the cookie is not a valid session token, for example it is expired or revoked, the gateway tries the `Bearer` value next. A `Bearer` value that is not a session token, such as an app's own token, is ignored for sessions):
   ```bash
   # Via Cookie
   curl http://localhost:7960/echo \
     -H "Host: $(roymctl alias <SERVICE_DID>)" \
     -H "Cookie: syneroym_session=$(roymctl session token --gateway-url http://localhost:7960)"

   # Or via Authorization Bearer
   curl http://localhost:7960/echo \
     -H "Host: $(roymctl alias <SERVICE_DID>)" \
     -H "Authorization: Bearer $(roymctl session token --gateway-url http://localhost:7960)"
   ```
   The gateway forwards the session credentials in the HTTP stream untouched. The downstream router validates the session token signature and revocation against the auth service, resolving the caller context to the person DID with `auth = delegated-key` or `local`.

5. **Logout**:
   ```bash
   roymctl session logout --gateway-url http://localhost:7960
   ```

##### Auth Service Endpoints (`/_syneroym/session/*`)

The node auth service is addressed by `Host: auth.<domain>` (or `Host: auth-<auth-did-hash>.<domain>`), or via the standard path prefix `/_syneroym/session/*` on the client gateway port (7960):
- `POST /_syneroym/session/challenge`: Returns a cryptographic nonce, the node DID, and challenge expiry.
- `POST /_syneroym/session/login`: Validates the signed challenge assertion and delegation certificate (`delegated-key`) or local identity (`local`, answered only on a connection from this node's own gateway, never with remote access on; see [Remote access](#remote-access-to-the-client-gateway)), returning a signed UCAN session token and setting `Set-Cookie: syneroym_session=...; HttpOnly; SameSite=Lax; Path=/`.
- `GET /_syneroym/session/methods`: Returns the list of enabled login methods on this node. `local` is listed only when `person_identities_dir` is set and remote access is off.
- `GET /_syneroym/session/whoami`: Returns the active session's person DID, auth method, and expiration.
- `POST /_syneroym/session/refresh`: Re-issues a session token bounded by the original delegation lifetime.
- `POST /_syneroym/session/logout`: Revokes the session token and clears the cookie (`Max-Age=0`).

##### Event Feed (`/_syneroym/events`)

The router exposes an event feed at `GET /_syneroym/events` on each service hostname behind the gateway:
- **Request**: `GET /_syneroym/events` with header `Accept: text/event-stream`.
- **Identity Mode & Authorization**: Requires the client gateway to run in `login` identity mode. In `open` and `fixed` mode, every request receives `401 Unauthorized`. The session must belong to the recorded owner of the service's app instance (`403 Forbidden` if not owner).
- **Error Status Codes & Order of Checks**:
  1. `404 Not Found`: No event bus on this substrate (coordinator node).
  2. `401 Unauthorized`: No valid gateway session cookie or bearer token.
  3. `403 Forbidden`: Caller is not the registered owner of this service.
  4. `404 Not Found`: The service does not belong to a deployed app instance.
  5. `406 Not Acceptable`: Missing `Accept: text/event-stream` header.
  6. `503 Service Unavailable` with `Retry-After: 1`: Concurrency limit reached (at most 16 concurrent feeds per app instance).
- **Frames**:
  - `event: ready\nid: <head>\ndata: {"cursor":"<head>"}\n\n` (sent on initial connection without a cursor).
  - `event: change\nid: <cursor>\ndata: {"cursor":"...","kind":"...","service":"...","subject":"...","item":...,"at_ms":...}\n\n` (emitted on data changes).
  - `event: reload\nid: <now>\ndata: {"cursor":"<now>"}\n\n` (sent when the requested cursor is evicted, ahead of head, or invalid).
  - `: keep-alive\n\n` (emitted every 25 seconds of inactivity).
- **Catch-up via Cursors**: Clients resume missed events by providing the last cursor via the `Last-Event-ID` header, or via the `?after=<cursor>` query parameter when reconnecting with a fresh `EventSource`.
- **Browser Connection Limits**: The client gateway speaks HTTP/1.1 only. Web browsers enforce a per-host connection limit of approximately 6 concurrent connections across all tabs. Each open feed holds one connection slot indefinitely. Browser clients must pause or close the feed when their tab is hidden (`document.visibilityState === 'hidden'`) and resume with `?after=<last cursor>` when shown again. Reconnection on error should use exponential backoff with jitter.

##### Configuration

```toml
[roles.client_gateway]
http_port = 7960
# Identity mode: "open" (default), "login", or "fixed"
identity_mode = "open"

# Optional. Present means clients on other machines may connect. Absent (the
# default) means the gateway binds 127.0.0.1. bind_address is an IP address
# only; the port is http_port. A misspelled table name is ignored, which
# leaves remote access off.
# [roles.client_gateway.remote_access]
# bind_address = "0.0.0.0"

[roles.auth]
# Session lifetime in seconds (defaults to 28800 = 8 hours)
session_ttl_secs = 28800
# Challenge nonce lifetime in seconds (defaults to 60 = 1 minute)
nonce_ttl_secs = 60
# Extra origins that may call the auth service from a browser. An entry is an
# exact origin, or "<scheme>://*.<domain>[:<port>]" for every host under a domain.
# allowed_origins = ["https://*.example.com"]

[roles.mailbox]
# SQLite file name under storage.db_dir (default: "mailbox.db")
db_name = "mailbox.db"
# Maximum bytes held across all messages in one queue (default: 5242880 = 5 MiB)
max_queue_bytes = 5242880
# Maximum number of stored messages per destination queue (default: 500)
max_queue_messages = 500
# Maximum time-to-live for a message in seconds (default: 604800 = 7 days)
max_ttl_secs = 604800
# How long receipts are kept after message completion or expiry in seconds (default: 1209600 = 14 days)
receipt_keep_secs = 1209600
# Maximum receipts kept for messages this node no longer holds; the senders that hold the most lose their oldest first (default: 100000)
max_settled_receipts = 100000
# How long a claimed message is hidden from other claims in seconds (default: 300 = 5 minutes)
visibility_secs = 300
# Idle time in seconds before an unclaimed queue is swept (default: 2592000 = 30 days)
queue_lifetime_secs = 2592000
# Node-wide storage cap across all queues in bytes (default: 1073741824 = 1 GiB)
max_total_bytes = 1073741824
# Maximum number of queues on this node (default: 10000)
max_queues = 10000
# Maximum deposits per minute from one sender DID (default: 60)
deposits_per_minute_per_sender = 60
# Maximum deposits per minute across all senders on this node (default: 6000)
deposits_per_minute_total = 6000
# Maximum registrations per minute from one master DID (default: 10)
register_per_minute_per_master = 10
# Maximum registrations per minute across all masters on this node (default: 120)
register_per_minute_total = 120
# Maximum receiver calls (claim, ack, unregister) per minute from one master DID (default: 120)
receiver_calls_per_minute_per_master = 120
# Maximum receiver calls per minute across all masters on this node (default: 24000)
receiver_calls_per_minute_total = 24000
# Interval between background sweeps in seconds (default: 60)
sweep_interval_secs = 60
# Interval between republishing stored service records in seconds (default: 3600)
republish_interval_secs = 3600
```


##### Remote access to the client gateway

By default the gateway binds `127.0.0.1` and drops any peer that is not a loopback address. Only programs on the same machine can connect. To let clients on other machines connect, add the table `[roles.client_gateway.remote_access]` with `bind_address` (see Configuration above). The decision and its reasons are in [ADR-0028](decisions/0028-remote-client-access.md).

With remote access on:
- The `local` login method is off. `GET /_syneroym/session/methods` lists only `delegated-key`, and a `local` login answers `403` with a text that names `delegated-key`. Remote clients, including the Hub, use `delegated-key`. `roymctl session login --as <name>` uses it by default.
- A `local` login is also refused when the request did not come on a stream from this node's own gateway (for example over Iroh from another node), when it carries an `Origin` header, or when it carries `Forwarded`, `X-Forwarded-For`, `X-Real-IP` or `Via`. A header never allows a login.
- `identity_mode = "fixed"` stops startup.
- Any program that forwards connections to the gateway (a TLS proxy, an SSH tunnel, a port forwarder) needs remote access on, even with `bind_address = "127.0.0.1"`. Otherwise every request reaches the gateway from loopback and looks local. The proxy-header check catches some proxies only, so do not rely on it.
- In `open` mode, and in `login` mode without `connection_auth_gate`, a request with no session reaches its target with this node's DID as caller. That DID has no owner or admin rights. The effect is on other nodes: calls to them use this node's identity and quota. The node logs a warning at startup. A node that serves the Hub runs this way, so a visitor can load the page without a login. `identity_mode = "login"` with `connection_auth_gate = true` answers `401` to every request with no session, including the Hub's page and script files, so use it only on a node that serves API clients (`roymctl`, scripts).

The gateway serves plain HTTP. A non-loopback `bind_address` logs a warning. A remote Hub needs HTTPS: a browser offers `crypto.subtle`, which the Hub needs to sign in, only on an HTTPS page or on `localhost`. To open the Hub from another machine:
1. Put a TLS proxy (for example Caddy) in front of the gateway. It needs a certificate for `*.<domain>` (every app has its own host name) and `auth.<domain>`. A wildcard certificate needs a DNS challenge (in Caddy, a DNS provider module).
2. Add the Hub's address to `[roles.auth] allowed_origins`, for example `"https://*.example.com"`. The pattern lets any page that the gateway serves under that domain call the auth service, including other people's services.
3. Set `secure_cookies = true` under `[roles.auth]`.
4. Open the Hub and sign in with a session key file.

A node that ran before with its own config and no `remote_access` table becomes local-only after this change. The startup log line "client gateway listening" says whether remote access is on.

### Health and Metrics

#### Health Check
```bash
curl http://localhost:7966/health
```

#### Prometheus Metrics
```bash
curl http://localhost:7967/metrics
```

The router exposes:
- `substrate.router.refused`: Counter of refused inbound streams labeled by refusal `kind` (`unauthenticated`, `not_hosted_here`, `unknown_interface`).

Every substrate runs a mailbox receiver for its hosted services that have a mailbox (this does not need the mailbox role). It exposes:
- `substrate.mailbox_receiver.messages`: Counter of messages handled, labeled by `result` (`delivered`, `rejected`, `not_acked`, `not_found`). A message counts as `delivered` or `rejected` only when the mailbox stored its receipt. `not_found` means the mailbox no longer held it.
- `substrate.mailbox_receiver.blocked`: Counter of the warnings of the puller about a service (most mean it is not pulled; `record_expired`, `record_and_fact_differ`, `served_record_differs` and the `passport_*` reasons do not stop the pass), labeled by `reason` (`no_certificate`, `instance_refused`, `stale_instance`, `no_key`, `key_unreadable`, `no_record`, `record_and_fact_differ`, `record_expired`, `mailbox_full`, `served_record_differs`, `not_started`, `passport_refused`, `passport_unavailable`, `passport_unreadable`). `passport_refused` means the mailbox refused the owner's passport, and `passport_unavailable` that it could not check it in time; in both the queue is registered without the passport. `passport_unreadable` means the vault could not be read for the passport. `not_started` means the node restarted and the service is not deployed again yet in this process; its messages wait at the mailbox until the next deploy. The same warning is written to the log at most once an hour for each service.

The node owner can run one pull pass at once with `security.mailbox-pull-now` (through `SyneroymClient::mailbox_pull_now`). The call waits for the pass that is running and then for its own full pass, and it has no time limit: the client's request timeout ends the wait, and the pass still finishes. It answers the counts of the pass (`services`, `blocked`, `registered`, `delivered`, `rejected`, `not_acked`). `blocked` counts the services skipped or stopped in the pass. `registered` counts the services whose queue the mailbox accepted at the last register. A mobile shell calls it when the app returns to the foreground.

When the mailbox role is active, the endpoint exposes these Prometheus metrics:
- `substrate.mailbox.queues`: Gauge of active destination queues.
- `substrate.mailbox.messages`: Gauge of current stored messages across all queues.
- `substrate.mailbox.bytes`: Gauge of total message bytes stored across all queues.
- `substrate.mailbox.settled_receipts`: Gauge of receipts kept for messages the mailbox no longer holds (capped by `max_settled_receipts`).
- `substrate.mailbox.deposits`: Counter of successfully stored deposits.
- `substrate.mailbox.deposits_refused`: Counter of refused deposits labeled by refusal `kind` (`mailbox_full`, `queue_full`, `rate_limited`, `ttl_too_long`, `too_large`, `duplicate_deposit`).
- `substrate.mailbox.register_refused`: Counter of refused registrations labeled by refusal `kind` (`rate_limited`, `passport_refused`, `passport_unavailable`, `internal`).
- `substrate.mailbox.passport_granted`: Counter of granted mailbox passport leases.
- `substrate.mailbox.receiver_refused`: Counter of refused receiver calls (`claim`, `ack`, `unregister`) labeled by refusal `kind` (`rate_limited`).
- `substrate.mailbox.evictions`: Counter of messages evicted due to queue limits.
- `substrate.mailbox.expired`: Counter of expired messages swept.
- `substrate.mailbox.closed_unacked`: Counter of messages closed after reaching the maximum claim count (5) without an acknowledgment.
- `substrate.mailbox.republish_failures`: Counter of failed attempts to republish service records to the registry.
- `substrate.mailbox.republish_conflicts`: Counter of republish attempts refused by the registry due to newer records (409 Conflict).

---

## 5. Milestone 2 Operational Runbook

This runbook outlines the operational procedures for managing cryptographic identities, hot-reloading TLS certificates, and verifying deployments using smoke tests.

### 5.1. Cryptographic Identity Delegation

To generate a Master Identity and delegate access to a Temporary Identity:

1. **Create the Master Identity**:
   ```bash
   roymctl identity create --name master-key
   ```
   Note the generated DID (e.g. `did:key:z6Mkha...`).

2. **Create the Temporary Identity**:
   ```bash
   roymctl identity create --name temp-key
   ```
   Note the generated Temporary DID.

3. **Issue a Delegation Certificate**:
   ```bash
   roymctl identity delegate \
     --master master-key \
     --temp-did <TEMP_DID> \
     --expires-days 90 \
     --scope routing
   ```
   This will output the JSON-encoded `DelegationCertificate`.

4. **Publish Master Anchor**:
   ```bash
   roymctl identity publish-anchor \
     --master master-key \
     --registry-url http://localhost:7961
   ```
   Publishes the master anchor to the registry. When an anchor already exists in the registry, `publish-anchor` preserves any previously revoked keys via read-modify-write.

5. **Revoke a Temporary Key**:
   ```bash
   roymctl identity revoke-key \
     --master master-key \
     --key <TEMP_DID> \
     --reason compromised \
     --effective-from 2026-12-01T09:00:00Z \
     --registry-url http://localhost:7961
   ```
   `--reason` is required. Use `retired` when the key was taken out of use, for example when a device was replaced, and `compromised` when someone else may have it. A `compromised` key needs `--effective-from`: the earliest time it may have been misused, as RFC 3339 or Unix seconds. For `retired`, the time defaults to now. The command adds the entry to the master anchor in the registry and publishes the updated anchor to the DHT (`sync_dht: true`). Inbound streams signed by this key are refused with error `-32097` (`Unauthenticated`) at once. A record that the key signed before the effective time keeps verifying for a `retired` entry. For a `compromised` entry, a record verifies only with a countersign by another identity dated before that time.

   Revoking a node's record-signing key as `retired` or `compromised` stops that node from signing Roym records for that owner and service. The key is derived from the node identity and the (owner, service) pair, so the node needs a new identity before it can sign again.

   An anchor in the old string form does not parse after this change. A live-key reader then fails closed, as for a missing anchor, and `roymctl identity publish-anchor` stops instead of overwriting it with an empty list. The community registry keeps anchors in memory only, so a registry restart clears the old form; each master then publishes again.

> **A member master's instance certificate is a separate flow:**
> `roymctl identity certify-instance --master <name> --substrate <did>`
> (ADR-0020 §1) queries the target substrate over
> `orchestrator/resolve-instance-identity`, which is gated the same as every
> other `orchestrator/*` method (M05A Slice P0) — pass `--as <controller>`
> (or a `--ucan <token>` covering this app) once the substrate is claimed.
> It is denied outright on an unowned substrate.

### 5.2. TLS Setup & Zero-Downtime Reload

Milestone 2 supports hot-reloading TLS configurations (such as Let's Encrypt certificates generated by certbot) without restarting the substrate process.

1. **Configure TLS in `syneroym.toml`**:
   ```toml
   [tls]
   cert_path = "/etc/letsencrypt/live/example.com/fullchain.pem"
   key_path  = "/etc/letsencrypt/live/example.com/privkey.pem"
   reload_on_sigusr1 = true
   ```

2. **Hot-Reloading via SIGUSR1**:
   When certbot renews the certificate on disk, trigger a hot-reload by sending `SIGUSR1` to the substrate process:
   ```bash
   kill -USR1 $(pgrep syneroym-substrate)
   ```
   Check the substrate logs to verify the reload was successful:
   ```text
   Received SIGUSR1. Reloading TLS certificates from ...
   Successfully reloaded TLS certificates
   ```

### 5.3. Running Smoke Tests

Smoke tests can be run to verify the end-to-end functionality of the transport, registry, and sandbox layers.

1. **Run against a local deployment**:
   ```bash
   mise run test:smoke
   ```

2. **Run against a remote coordinator (e.g., staging/production)**:
   ```bash
   mise run test:smoke -- --coordinator-url https://syneroym.xyz
   ```

### 5.4. Operating a Restricted Relay with Passports

An operator can restrict an Iroh relay to authorized nodes holding a valid passport lease.

1. **Configure the coordinator:**
   Set `access = "passport"` (or the table form `{ list = [...], passport = true }`) under `[roles.coordinator]`. Restricted passport access requires `[tls]` to be configured (the coordinator stops at startup without it):
   ```toml
   [tls]
   cert_path = "/etc/ssl/certs/fullchain.pem"
   key_path = "/etc/ssl/private/privkey.pem"

   [roles.coordinator]
   access = "passport"

   [roles.coordinator.iroh]
   enable_relay = true
   ```

2. **Issue a passport:**
   Issue a passport token to a user or organization DID. Passports are signed by the substrate's verified controller (via `--from`), or by the node key (via `--node-key`) on a host that has no controller:
   ```bash
   roymctl coordinator passport issue \
       --from my-controller \
       --to did:key:z6Mku... \
       --expires-days 30 \
       --max-nodes 5 \
       --out passport.json
   ```

3. **Manage active leases and denials:**
   Deny a passport or inspect running leases through the running substrate control plane (requires `--as <owner>`):
   ```bash
   # Deny a passport by its token ID
   roymctl coordinator passport deny <passport-id> --as my-controller

   # List running leases
   roymctl coordinator passport leases --as my-controller
   ```

> **Closed-group rule:** A passport relay is for a group whose members all hold leases; a peer outside the group cannot reach a member through it. Because the relay access check applies to all incoming client connections and does not distinguish visitors from home clients, only endpoints with a running lease, explicitly listed endpoints, or the coordinator's own and host endpoints can communicate through the relay. Callers outside the group reach leased nodes through direct network paths, or must hold a lease on the relay as well.

### 5.5. Use a Passport on Your Substrate

A substrate node can use a restricted relay as its home relay. The node holder receives a passport file from the relay operator and applies it with `roymctl`.

#### 1. The bootstrap order

A substrate on a restricted relay cannot receive commands from `roymctl` through that relay until it has a lease. To set up a new node:

1. Start the node with an open relay or local connectivity.
2. Hand the passport to the running node with `roymctl substrate home-relay set`. Use `--relay-url` to name the future passport relay.
3. Restart the node with `parent_coordinator.iroh.url` set to the passport relay.

On startup, the node registers its passport before it connects to the relay.

#### 2. Set the passport

The substrate owner runs `home-relay set`. This command signs a child token for the node's public key with the owner key and sends it to the substrate over the control plane:

```bash
roymctl substrate home-relay set \
    --info-url https://relay.example.com:7974 \
    --passport /path/to/passport.json \
    --as owner
```

Options:
- `--info-url`: The coordinator info server URL (`https://...`).
- `--passport`: Path to the passport JSON file.
- `--relay-url`: The target relay URL if different from the currently configured relay.
- `--ca-cert`: Path to an extra PEM root certificate file if the coordinator info server uses a private or self-signed TLS certificate.
- `--as`: The owner identity name that holds the passport.

The substrate saves the token in `<storage.db_dir>/home_relay_passport.json`.

#### 3. Inspect status

Check the current lease and passport status:

```bash
roymctl substrate home-relay status --as owner
```

The output shows:
- Active state (`active: true` when the configured relay matches the passport relay).
- Relay URL and Info URL.
- Passport ID and owner DID.
- Access expiry and running lease expiry.
- Last registration attempt time and any error code from the relay.

#### 4. Automatic renewal and warning

The substrate automatically renews its lease when one third of the lease duration remains. If registration fails with a temporary error or network issue, the node retries with exponential backoff.

If fewer than 7 days remain before the passport itself expires, the node logs a warning:
`the home-relay passport ends soon; ask the relay operator for a new one and run roymctl substrate home-relay set`.

The substrate exports the metric gauge:
`substrate.home_relay.access_ends_at_secs`
This gauge holds the Unix timestamp when access ends. The value is absent or `0` when no active passport is present or access has ended.

#### 5. Operational constraints

- **Relay TLS certificates:** The coordinator info server can use custom certificates through `--ca-cert`. But the Iroh relay endpoint itself must use plain HTTP or a certificate signed by a public WebPKI certificate authority. Iroh node endpoints do not trust private certificate authorities.
- **Coordinator role on leased nodes:** A node that uses a restricted relay as its home relay should not run an Iroh coordinator role that shares that same relay as its parent relay. The coordinator role generates a random node key at startup, which is not covered by the node's passport and will be refused by the relay.

### 5.6. Raising Mailbox Limits with a Passport

*Reader: the operator of a mailbox host, and the owner of a service that uses it.*

A mailbox gives every queue the open limits of `[roles.mailbox]`. An operator can give one service owner higher limits. This uses a passport, the same kind of token as in section 5.4, for ability `mailbox/use`.

**Operator: issue, deny and list.**

1. Issue a passport. The host's verified controller signs it (`--from`). A host with no controller uses its node key (`--node-key`). Every limit is optional. A limit below the mailbox's own limit is ignored, and a limit of 0 is refused. Without `--max-services` the command warns: the owner may then keep a queue for any number of services, and `max_queues` does not refuse a queue of a passport holder. `--max-services` is the most distinct services (member masters) of the owner that may hold a queue. `--max-ttl-days` is 1 to 30:
   ```bash
   roymctl mailbox passport issue \
       --from my-controller \
       --to did:key:h... \
       --expires-days 30 \
       --max-services 5 \
       --max-messages 5000 \
       --max-bytes 52428800 \
       --max-ttl-days 30 \
       --out mailbox-passport.json
   ```
   The command prints the passport id. Keep it: you need it to deny the passport. Give the file to the service owner.
2. Deny a passport or list the running leases through the running substrate (needs `--as <owner>`; an unowned host, with no controller and no `[iam].admin_ucan_root`, refuses both):
   ```bash
   roymctl mailbox passport deny <passport-id> --as my-controller
   roymctl mailbox passport leases --as my-controller
   ```
   A denied passport ends its leases at once. Its queues stay, with the open limits. A lease also ends when its passport or child token expires, or 30 days after the last `register`.

**Service owner: deploy with the passport.** Pass the file to the deploy and sign with the owner identity the passport names:
```bash
roymctl svc deploy ... --mailbox did:key:h... --mailbox-passport mailbox-passport.json --as my-owner
roymctl app deploy inst-1 app.toml --mint-masters --mailbox-passport mailbox-passport.json --as my-owner
```
`roymctl` signs one child token for each service that uses that mailbox. Name the mailbox by node DID: `--mailbox auto` with a passport is refused, because the open list never holds a dedicated mailbox. A new passport arrives by an ordinary deploy. The supervisor does not support passports: a service it deploys keeps the open limits when its lease ends.

**Files.** The leases of a mailbox are in `<storage.db_dir>/mailbox_passports.db`. A queue no longer stores its limits in `mailbox.db`. The product is not released and has no migration, so delete an old `mailbox.db` before you start the new binary.

**Limits of this version.** A sender asks for a message time-to-live of at most 7 days, so a larger `--max-ttl-days` has no effect yet. A leased master is not refused by `max_queues`, but `max_total_bytes` and the node-wide rate limits are shared with open queues.

### 5.7. Run a node in Docker

The image runs `syneroym-substrate`. With no config (`run` alone) it starts a development setup whose gateway binds `127.0.0.1` inside the container, which no port mapping can reach. Run a real node with a config:

1. Copy `deploy/config.community.example.toml` to `deploy/config/config.toml`, next to `deploy/docker-compose.community.yml`. The example keeps the node key, the stores and the logs in the mounted `./data` volume, so the node keeps its identity after `docker compose down && up` and after an image update. It runs the registry, the Iroh relay and the client gateway, and turns remote access on.
2. Start it: `docker compose -f deploy/docker-compose.community.yml up -d`.
3. The compose file publishes `7964`, `7961` and `7960` as TCP and `7965/udp`. The Iroh QUIC port is UDP; Docker publishes TCP unless told. For a private node, change the gateway mapping to `127.0.0.1:7960:7960`.
4. Put a TLS proxy in front of the gateway for browser clients (see Remote access above). For QUIC address discovery, set `[roles.coordinator.tls]` to certificate files under the mounted `/etc/letsencrypt`.

If you run a node in Docker with your own config and no `remote_access` table, its gateway is local-only after upgrading to this version. Add the table to restore access from other machines.

## 6. Build a Roym client

*Reader: a developer who writes a program that uses Roym for one person: a phone app, a bot, a script, or another web UI.*

A client can sign in, call every Roym method, list conversations, send a message, follow changes as they happen, run a search and show cards. This section does it with `curl` and `jq`, so you see every request. It uses only the public HTTP API of the node. It does not need any Hub code. The Hub (the Roym web UI) is one client of the same API.

Some code blocks below have a name in their first line, for example `bash roym-client=login`. A demo story runs these blocks against two real nodes, so a command that stops working fails a test. Your Markdown viewer shows them as normal code blocks.

### 6.1. What you need

Words used here:

- **Master key:** the long-term key of the person. It stays on the machine where the person runs `roymctl`.
- **Delegation certificate:** a short statement that the master key signed. It says that a temporary key may act for the person until a given time.
- **Session key file:** the file `roymctl session delegate` writes (`session-key.json`). It holds the temporary key and the delegation certificate. The Hub uses the same file.
- **Session token:** the token the node returns after a login. A client sends it as `Authorization: Bearer <token>`.
- **App instance:** one deployed copy of the Roym app on a node. One node can run one or more instances. Each instance has one owner.
- **Hub host:** the gateway host name of the Roym `web` service. Every Roym method is called as `POST /rpc` on this host. `web` passes the call to the service that owns the method.
- **SSE (Server-Sent Events):** a long HTTP answer that sends small text frames, one after the other.

You need these things:

1. **Roym deployed on the node, and the gateway in `identity_mode = "login"`.** See "The Roym Hub" above. Without login mode every call is anonymous and gets `-32010`. The Hub must be in the registry, so that the gateway can find its host. Run this once: `roymctl --dir <DIR> --api-url <registry URL> registry register --identity member-roym#web-0 --substrate <node DID> [--nickname <name>]`. `<node DID>` is the `--substrate` value that you pass to `roymctl` (see "Identifying your Substrate"). A service has one registry alias, so a second run replaces the nickname of the first. If you gave the Hub a nickname (`--nickname <name>`), set `HUB_NICKNAME=<name>` before the `address` block below.
2. **Record signing enrolled once.** The owner runs `roymctl roym enrol-signing` (see "Enrolling record signing and finding your address" above). Without it, a service that must sign a record refuses.
3. **A session key file for the owner of the installation.** Every Roym method needs the owner, except `profile.policy`. A session of any other person gets `-32011`. One installation has one person; there is no second user.
4. **A key file that has not expired.** The file lasts `--expires-hours` (24 hours by default). After that, `login` answers `401` with "delegation certificate has expired". Make a new file with `roymctl session delegate`.
5. **A key file that you keep secret.** `roymctl` writes it with mode `0600`. Whoever holds it can sign in as the person until it expires.
6. **The address of the other person.** `PEER_ADDR` below is the other person's Roym conversation service id. They get it from `roymctl roym address` ("conversation service id"). A client can also read `conversation_address` from their `profile.get` answer.

The tools are `curl` 7.76 or later (for `--fail-with-body`), `jq` 1.6 or later, and Node.js 20 or later (for one small signing script in 6.2). `mise install` installs `jq` and `node` for this repository. `curl` comes with your system.

Set these variables once in your shell:

```bash
AUTH_URL=http://auth.localhost:7960             # the node's auth service
HUB_URL=http://s<web-did-hash>.localhost:7960   # the Hub host; the next block finds it
HUB_NICKNAME=                                    # the nickname the Hub was registered with, if any
SESSION_KEY=./session-key.json                  # from `roymctl session delegate`
PEER_ADDR=did:key:z...                          # the other person's conversation service id
EXCHANGE_DID=did:key:z...                       # an exchange you trust (6.6)
```

The next block finds the Hub host. `roymctl roym address` runs as the node owner, so it belongs on the machine of the node owner. A client on another machine gets the Hub host from the node owner (see 6.10). Add `--dir <DIR>` and the other `roymctl` flags that your node needs.

```bash roym-client=address
GATEWAY_PORT=${GATEWAY_PORT:-7960}       # the node's gateway port
HUB_HOST=$(roymctl roym address | sed -n 's/^Hub gateway host: *//p')
[ -n "$HUB_HOST" ] || { echo "roymctl roym address printed no Hub host" >&2; false; }
HUB_HOST=${HUB_NICKNAME:+$HUB_NICKNAME-}$HUB_HOST   # a nickname goes in front of the host
HUB_URL=http://$HUB_HOST:$GATEWAY_PORT
AUTH_URL=http://auth.localhost:$GATEWAY_PORT
```

Notes for the commands in this section:

- A block that sets a value ends with a check that fails with a message. Blocks that use a pipe start with `set -o pipefail`. Without it, your shell reports only the last command of a pipe, so a failed `curl` can look like success. The setting stays on in your shell.
- The URLs use host names (`auth.localhost`, `s<hash>.localhost`), as a browser does. Many systems send `*.localhost` to `127.0.0.1`. If `curl` says "could not resolve host", add `--connect-to ::127.0.0.1:` to each `curl` command, or put the line `connect-to = "::127.0.0.1:"` in your `~/.curlrc`.
- Use `http://` only for `localhost`. Any other host must use `https://`. Otherwise the signature, the token and every message cross the network in clear text.

### 6.2. Sign in

A client signs in with the `delegated-key` method. The node proves it is fresh with a challenge. The client signs the challenge with the temporary key from the session key file. The node checks the signature and the delegation certificate, then returns a session token.

1. `POST /_syneroym/session/challenge` with your master DID. The answer has a `nonce`, the node DID and an `assertion`. The `assertion` is a text. The nonce lives 60 seconds and works once.
2. Sign the `assertion` text exactly as the node sent it. Never build it yourself. `curl` cannot sign, so this guide uses a small Node.js script. It reads the temporary key from the session key file and prints an Ed25519 signature, in z-base-32. This is the encoding Syneroym uses for signatures. Any language with Ed25519 can do the same.
3. `POST /_syneroym/session/login` with the method, the certificate, the nonce and the signature.

Save the script as `sign-challenge.mjs`:

```js roym-client=sign-challenge.mjs
// Signs a Syneroym login challenge with the temporary key of a session key file.
// Usage: node sign-challenge.mjs <session-key.json> <assertion>
import { createPrivateKey, sign } from "node:crypto";
import { readFileSync } from "node:fs";

const [keyFile, assertion] = process.argv.slice(2);
const bundle = JSON.parse(readFileSync(keyFile, "utf8"));
// A raw 32-byte Ed25519 seed inside the fixed PKCS#8 framing (RFC 8410).
const pkcs8 = Buffer.concat([
  Buffer.from("302e020100300506032b657004220420", "hex"),
  Buffer.from(bundle.temp_secret_key_hex, "hex"),
]);
const key = createPrivateKey({ key: pkcs8, format: "der", type: "pkcs8" });
const signature = sign(null, Buffer.from(assertion, "utf8"), key);

// z-base-32, the encoding Syneroym uses for signatures.
const alphabet = "ybndrfg8ejkmcpqxot1uwisza345h769";
let value = 0, bits = 0, out = "";
for (const byte of signature) {
  value = (value << 8) | byte;
  bits += 8;
  while (bits >= 5) {
    out += alphabet[(value >>> (bits - 5)) & 31];
    bits -= 5;
  }
}
if (bits > 0) out += alphabet[(value << (5 - bits)) & 31];
process.stdout.write(out);
```

Then sign in:

```bash roym-client=login
set -o pipefail
MASTER_DID=$(jq -r .certificate.master_did "$SESSION_KEY")
CHALLENGE=$(curl -sS --fail-with-body -X POST "$AUTH_URL/_syneroym/session/challenge" \
  -H 'Content-Type: application/json' -d "{\"master_did\":\"$MASTER_DID\"}")
SIGNATURE=$(node sign-challenge.mjs "$SESSION_KEY" "$(jq -r .assertion <<<"$CHALLENGE")")
TOKEN=$(jq -n --slurpfile key "$SESSION_KEY" --argjson ch "$CHALLENGE" --arg sig "$SIGNATURE" \
    '{method: "delegated-key", temp_did: $key[0].temp_did, delegation: $key[0].certificate,
      nonce: $ch.nonce, signature: $sig}' \
  | curl -sS --fail-with-body -X POST "$AUTH_URL/_syneroym/session/login" \
      -H 'Content-Type: application/json' -d @- \
  | jq -r .token)
[ -n "$TOKEN" ] && [ "$TOKEN" != null ] || { echo "login failed" >&2; false; }
```

The login answer is `{token, person_did, expires_at_secs}`. The node also sets a `syneroym_session` cookie. A program that is not a browser can ignore the cookie and send the token in a header.

If the login fails, the error body is `{"error": "<text>"}`:

| Status | Meaning |
| --- | --- |
| 400 | The request body or the login method is wrong. |
| 401 | The nonce is unknown, used already or expired (ask for a new challenge), or the signature or the delegation certificate is wrong. "delegation certificate has expired" means the key file is too old (6.1, item 4). |
| 409 | The node cannot find the master anchor of this person in the registry. Run `roymctl session delegate` with `--registry-url`, which publishes it. |

The session lasts at most `session_ttl_secs` (8 hours by default). It never lasts longer than the delegation certificate.

Keep the token and the key file secret. Do not write them to logs and do not put them in a URL. On a machine that other users share, `ps` shows command line arguments, so pass the header from a file (`curl -H @headers.txt`) or from a `--config` file instead of `-H "Authorization: …"`. The blocks in this section use `-H "Authorization: Bearer $TOKEN"` to stay short, for a one-person machine. A token cannot be limited to fewer methods. It can do everything the person can do on this installation.

### 6.3. Call a method

Every Roym method is a JSON-RPC 2.0 call: `POST /rpc` on the Hub host, with the token in the `Authorization` header. The answer is the whole JSON-RPC answer, with `result` or `error`. This function sends a call and prints the answer:

```bash roym-client=rpc
roym() {
  local params=${2:-'{}'}
  curl -sS --fail-with-body -X POST "$HUB_URL/rpc" \
    -H "Authorization: Bearer $TOKEN" -H 'Content-Type: application/json' \
    -d "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"$1\",\"params\":$params}"
}
roym session.whoami | jq .result
```

`session.whoami` is answered by `web` itself. It returns `{did, auth, app_instance}`. `did` is the person. `auth` is `delegated` for a signed-in session and `anonymous` when the token is missing or not valid. A call to any other method with no valid token answers `-32010`.

`web` answers two more methods itself, and both need a signed-in owner. `translation.targets` takes no params and returns `{"targets": [...]}`, the languages the node can translate into. This node has no translation engine, so the list is empty:

```bash
roym translation.targets | jq .result
```

`translation.translate` takes `{texts, source_lang?, target_lang}`: 1 to 8 texts, each at most 8,192 bytes and 32,768 bytes in all, and canonical language tags. It answers error `-32020` with `data.kind` set to `unavailable`, `unsupported-pair`, `too-long` or `engine-failed`. With no engine, every call answers `unavailable`. There is no `roymctl` command for these two methods.

### 6.4. Conversations

List the conversations of the person:

```bash roym-client=list
roym conversation.list | jq '.result.conversations[] | {id, kind, peer_address, message_count}'
```

`kind` is `direct` or `group`. An empty list prints nothing. To see only some, pass `{"kind":"direct"}`. The other fields are `peer_person_did`, `opened_at_secs`, `last_activity_ms`, `name`, `restored` and `group`.

Open a conversation with the other person and send a message:

```bash roym-client=open-send
set -o pipefail
CONV=$(roym conversation.open "{\"address\":\"$PEER_ADDR\"}" | jq -r .result.conversation_id)
MESSAGE_ID=$(roym conversation.send "{\"conversation\":\"$CONV\",\"body\":\"Hello from curl\",\"languages\":[\"en\"]}" \
  | jq -r .result.message_id)
[ -n "$CONV" ] && [ "$CONV" != null ] && [ -n "$MESSAGE_ID" ] && [ "$MESSAGE_ID" != null ] \
  || { echo "open or send failed" >&2; false; }
```

`conversation.open` returns `{conversation_id, peer_address}`. If you open the same address again, you get the same conversation. `conversation.send` takes an optional `languages` list (0 to 3 tags in canonical form, main language first) and returns `{message_id, state, sender_timestamp_ms}`. The `state` starts as `pending`. It becomes `deposited` when the message waits at the other node, and `delivered` when the other node has it. `failed` means it could not be sent. `conversation.send` refuses the two widget content types (`application/vnd.roym.widget+json` and `application/vnd.roym.widget-answer+json`) with "this content type is reserved". `conversation.delivery-status` with `{"message_id": "…"}` reads the state again.

**Forward mode, origin and forward.** A send may name `"forward_mode": "signed"` or `"forward_mode": "not-forwardable"`. The message then gets the chat content type `application/vnd.roym.message+json`. A `signed` message also carries a `message-origin` record, signed with the sender's identity; the node needs an installed record-signing certificate for `conversation`, or it refuses with `-32602` and `data.code` `signing-not-enrolled`, `signing-certificate-expired`, `signing-certificate-stale` or `signing-no-owner`. A send with no `forward_mode` stays plain `text/plain`, exactly as before, and counts as not forwardable. With a mode, `content_type` must be absent or `text/plain`.

```bash roym-client=forward
SIGNED_ID=$(roym conversation.send "{\"conversation\":\"$CONV\",\"body\":\"Market opens at 9\",\"languages\":[\"en\"],\"forward_mode\":\"signed\"}" \
  | jq -r .result.message_id)
[ -n "$SIGNED_ID" ] && [ "$SIGNED_ID" != null ] || { echo "signed send failed" >&2; false; }
roym conversation.settings '{}' | jq -e '.result.default_mode and (.result.asked | type == "boolean")' > /dev/null \
  || { echo "settings failed" >&2; false; }
roym conversation.forward "{\"message_id\":\"$SIGNED_ID\",\"conversation\":\"$CONV\"}" \
  | jq -e '.result.message_id != null' > /dev/null || { echo "forward failed" >&2; false; }
```

`conversation.forward` copies a checked, signed message into the named conversation and adds one to the forward count. It refuses a missing, deleted, plain, widget or not-forwardable message, and a body whose origin does not check, with `data.code` `message-not-found`, `message-deleted`, `not-forwardable` or `origin-not-checked`. A forward signs nothing, so the forwarder needs no certificate.

`conversation.settings` reads the person's default forward mode and whether the Hub asked the first-message question: `{"default_mode":"signed"|"not-forwardable","asked":bool}`. With no field it only reads. With `default_mode` or `asked: true` it merges and writes. `asked: false` is refused: the question is asked once. With no row, the answer is `{"default_mode":"not-forwardable","asked":false}`.

A signed Roym record can also be forwarded as itself. `conversation.forward-record` takes `{conversation, record_type, envelope}`, where `record_type` is `intent`, `profile` or `quote` and `envelope` is the signed record, at most 160 KiB. It stores a message of content type `application/vnd.roym.record-forward+json` whose body is `{"record_forward_version":1,"record_type":…,"envelope":…}`. The node does not check the record. A client asks the owning service first: `intent.verify`, `profile.verify-envelope`, or `quote.verify` with an empty disclosure list, and draws the record only when that answer says it checks. The method refuses another record type (`record-type-not-supported`), an envelope over the limit (`record-too-large`) and an envelope that is not a JSON object (`record-not-readable`) with `data.code`. The record is never a card, so the transaction service never files it as a deal, and a message search never indexes its body.

```bash roym-client=forward-record
ENVELOPE=$(roym profile.get '{}' | jq -r .result.envelope)
[ -n "$ENVELOPE" ] && [ "$ENVELOPE" != null ] || { echo "no profile to forward" >&2; false; }
roym profile.verify-envelope "$(jq -n --arg e "$ENVELOPE" '{envelope:$e}')" \
  | jq -e '.result.verified == true' > /dev/null || { echo "profile did not check" >&2; false; }
roym conversation.forward-record "$(jq -n --arg c "$CONV" --arg e "$ENVELOPE" \
  '{conversation:$c, record_type:"profile", envelope:$e}')" \
  | jq -e '.result.message_id != null' > /dev/null || { echo "record forward failed" >&2; false; }
```

In `conversation.history`, `conversation.changes` and `conversation.search`, a chat body's `body` is the inner text, and the row has a `forward` object: `mode`, `forwardable`, `origin` (`author_did`, `written_at_secs`, `record_id`, `is_you`) when checked, `origin_error` when not, `forward_count`, `many_forwards` and `forwarded`. The author's name is never taken from the message; a client shows a name only from its own contacts, and "you" when `is_you` is true.

**Widgets.** Chat messages also support interactive widgets (content type `application/vnd.roym.widget+json`) and widget answers (`application/vnd.roym.widget-answer+json`) in 1:1 chats and groups:

- `widget.send` takes `{conversation, widget, languages?}`. `widget` is a `WidgetDefinition` (`extension`, `type`, `semantic`, `prompt`, `fields`). The definition must be up to 8 KiB (`MAX_WIDGET_BODY_BYTES`). The type must be known to this node (`extension-unknown` if unknown), and its schema and field rules are verified. Returns `{message_id, state, sender_timestamp_ms}`.
- `widget.answer` takes `{conversation, widget_id, data, languages?}`. `data` is an object of field answers. It validates the answer against the widget definition and sends a `widget-answer` chat message. Returns `{message_id, state, sender_timestamp_ms}`.
- `widget.list` takes `{conversation, widget_ids?}`. It scans history forward from the oldest asked widget (up to 1,000 messages) and tallies the newest valid answer per author. It returns `{widgets, complete}`. Each widget view has `widget_id`, `state`, `checked`, `refused`, `definition`, `counts`, `answers` and more.
- `roymctl roym widget poll`, `roymctl roym widget answer`, and `roymctl roym widget list` provide CLI access.

To read messages, call `conversation.history` (`{conversation, limit?, cursor?}`, with a `next_cursor` for the next page), or `conversation.changes` (`{conversation, after_seq?, limit?}`) to get only what is new after a `visible_seq` you already know. Each message has `id`, `direction`, `state`, `visible_seq`, `content_type`, `body_encoding`, `body` and `languages`.

### 6.5. Follow the event feed

A client should not ask again and again whether something changed. The node tells it. `GET /_syneroym/events` on the Hub host is an SSE stream. It sends one small frame each time a message, a delivery state, a card or a booking changes. Open it in a second terminal. In that terminal, first set `HUB_URL` and `TOKEN` to the same values (print them in the first terminal with `echo "$HUB_URL" "$TOKEN"`). Then send a message in the first terminal:

```bash roym-client=feed
curl -sS --fail-with-body -N "$HUB_URL/_syneroym/events" \
  -H 'Accept: text/event-stream' -H "Authorization: Bearer $TOKEN"
```

The frames:

- `ready`: the stream is open. Its `id:` is the current position; keep it like any other `id:`. Load your state with the normal methods.
- `change`: one event. Its `data` is JSON: `cursor`, `kind`, `service`, `subject`, `item` and `at_ms`. The `id:` line has the same cursor.
- `reload`: your cursor is too old, or from another run of the node. Load your state with the normal methods again.
- `: keep-alive`: a comment every 25 seconds, so you can see that the stream is alive.

An event carries no content. It says what changed, and you fetch the content with the normal methods:

| `kind` | `subject` | `item` | What to call |
| --- | --- | --- | --- |
| `conversation.message` | conversation id | message id | `conversation.changes` with `after_seq`. If the message is a card, see 6.7. |
| `conversation.delivery` | conversation id | message id | `conversation.delivery-status` with the `message_id` |
| `transaction.card` | conversation id | message id of the card | `transaction.thread` |
| `transaction.agreement` | conversation id | agreement id | `agreement.get` with `{"agreement": "…"}` |

A card from the other person arrives first as a `conversation.message` event. The `transaction.card` event comes after the node's background wake driver files it (6.7) or after your client calls `transaction.sync`.

Keep the last `id:` you saw. If the stream ends, set `CURSOR` to that value and open the feed again with it in the `Last-Event-ID` header (a browser `EventSource` does this by itself):

```bash roym-client=catch-up
curl -sS --fail-with-body -N "$HUB_URL/_syneroym/events" \
  -H 'Accept: text/event-stream' -H "Authorization: Bearer $TOKEN" \
  -H "Last-Event-ID: $CURSOR"
```

You get every event after the cursor, or a `reload` frame. The node keeps the newest 10 000 events of an app instance, or 24 hours of them, whichever is smaller. It keeps them in memory, so a restart of the node loses them. A cursor from before a restart gets `reload`. You can also pass the cursor as `?after=<cursor>`.

More things to know:

- The node closes the feed, with no frame, when the session token that opened it expires or is logged out. It checks on every change and on each 25-second keep-alive. This is normal. Get a token that is valid, then connect again with `Last-Event-ID: <last id>`. If the answer is `reload`, load your state again.
- A feed fails before it starts with these statuses: `401` (no valid session), `403` (the person is not the owner), `404` (no event feed on this node, or the service is not part of an app instance), `406` (no `Accept: text/event-stream` header), `503` with `Retry-After: 1` (there are already 16 open feeds for this app instance).
- A browser keeps one connection for each open feed, and allows about six connections to one host. A web client should close the feed when its page is hidden, and open it again with the last cursor when the page is shown.
- See "Event Feed" above for the reference text.

### 6.6. Search

A person searches the exchanges they trust. An exchange is a Roym service of a group (a SynOrg) that holds published listings and answers searches. Add an exchange by its service DID. You find the DID outside Roym: word of mouth, a link, a referral.

```bash roym-client=search
roym exchange.add-source "{\"did\":\"$EXCHANGE_DID\",\"label\":\"My guild\"}" | jq .result.source
PROBE=$(roym exchange.probe-info "{\"did\":\"$EXCHANGE_DID\"}")
AUTHORITY_ADDRESS=$(printf '%s' "$PROBE" | jq -r '.result.policy.authorities[0].address')
AUTHORITY_ISSUER=$(printf '%s' "$PROBE" | jq -r '.result.policy.authorities[0].issuer_did')
roym trust.add "{\"address\":\"$AUTHORITY_ADDRESS\",\"issuer_did\":\"$AUTHORITY_ISSUER\"}" | jq .result.authority
roym exchange.find '{"query":{"text":"plumber"}}' | jq '.result | {outcomes, hits}'
```

`exchange.add-source` asks the exchange for its public information first, and returns the saved `source` and the `probe` answer. The answer carries `policy.authorities[]`, with each membership authority's `address`, `issuer_did` and `label`; a source row has no pinned issuer any more. `trust.add` takes `{ address, issuer_did }`: it asks the authority's `membership.info` and refuses an answer that names another issuer DID (`issuer-mismatch`), and it stores `{ issuer_did, address, name }`, keyed by issuer DID (at most 16). An issuer already trusted at another address is refused (`issuer-already-trusted`) until its old row is removed. `trust.list` and `trust.remove` manage that list; the Hub does not offer an authority already on it. `exchange.find` asks every saved source at the same time, checks every answer on this node, and returns one merged page:

- `outcomes`: one entry for each source: `source`, `verified` (how many listings passed the checks), `refused` (how many did not), `truncated`, and `error`. `error` is `null` when the source answered. Otherwise it names why: `not-found` (the node of the source could not be reached or has no such service), `timed-out`, `not-started` (this node could not start the search), `refused` (the source refused the call), or `unreadable` (the answer was too large or not valid).
- `hits`: the listings that passed the checks, from all sources, without duplicates. Show these to the person. Each hit has `lang` and `translations`; show the version that fits the reader and say when it is the author's translation. Each `sources[]` entry names its `source` exchange and carries this node's `membership` label. `hits_truncated` says that more existed than the page holds.
- `refused`: evidence that failed a check, for example a listing with a wrong signature. Show it apart from `hits`; never mix the two. `refused_truncated` is the same flag for this list.
- `run_id`: the id of this search.

`exchange.find` also takes `hops`: `1` (the default) lets each exchange pass the search on to its friend exchanges, and `0` searches only the saved sources. A larger number is refused (`-32602`, `data.code` is `hops`). Each entry of `outcomes` then has two more lists:

- `parts`: one entry for each friend that the exchange asked: `source`, `outcome`, `verified`, `refused`, `truncated` and `next_cursor`. `outcome` is `ok`, `timed-out`, `not-found`, `rate-limited`, `unreadable`, `not-started` or `refused`.
- `friends`: the friends of that exchange, each with `address` and `label`. It is there also when no friend was asked. To search one friend directly, call `exchange.browse-source` with its address.

A source with no listings that match gives `error: null` and adds no hit. The query is the shared browse query: `text`, `category` (one category, and its sub-categories), `area`, `page` (`size` up to 50; a find clamps it to 50 and refuses a cursor with `cursor-not-supported`), `sort` and the other browse fields. A find across sources merges round robin, and each exchange's own results come before those of its friends; it has no facets, no sort across sources and no next page. Browsing one source keeps the full filter panel. With `kind: "want"`, `exchange.find` returns wants, each with `kind: "want"` and a `want` block; a want hit opens a bid form, and `quote.set` takes `want: { envelope }` instead of `enquiry_record_id`.

`text` must have every word in the title, the summary, the categories or an author translation, in any order. It works in every script. A word in Latin letters also finds the same word written in Devanagari or Tamil, and common Latin spellings meet (`nal wala` finds `naal waala` and `नल वाला`). A word matches anywhere inside the text. Punctuation breaks a word, so a number matches as a substring (`50%` finds `500`). A `text` with no word (only punctuation), or with more than 16 words, is `-32602`.

An exchange that held listings before this search existed keeps their old text and old browse columns (no remote flag, no stated-return tokens) until the node owner rebuilds it. Run this once on that node, signed in as the owner:

```bash
roym exchange.reindex | jq .result     # {"rebuilt": <rows>}
```

After a `catalog` upgrade, save each existing offering again or import a catalog bundle so its browse row gains the new columns; the catalog bundle holds no browse rows.

A result's membership label is judged only from authorities on the person's trust list. A pair from another authority shows `unknown-authority` and is not verified; a result with no pair shows `no-credential`.

**Browse one shop or exchange.** A person can browse one shop directly (`--shop`) or one exchange (`--exchange`) without opening the Hub. Each command sends the shared browse query through this node:

```bash
roymctl roym browse --shop "$BOB_SHOP_ADDR" --category clothing \
  --gateway-url "http://127.0.0.1:$S1_GW" --host "$HUB_HOST"

roymctl roym browse --exchange "$BOB_EXCHANGE_DID" --category clothing --thumbnails \
  --gateway-url "http://127.0.0.1:$S1_GW" --host "$HUB_HOST"
```

`--shop` names the routing id of a shop's `catalog` service (`exchange.shop-call` with `shop.browse`); `--exchange` names the routing id of an exchange service (`exchange.browse-source`). The filters are `--category`, `--attr CODE=VALUE`, `--attr-in CODE=V1,V2`, `--attr-range CODE=MIN..MAX`, `--currency` with `--min` and `--max`, `--near lat,lon,radius_m`, `--text`, `--sort newest|relevance|price-asc|price-desc`, `--size`, `--cursor` and `--thumbnails`. The node checks the signature of every result and runs the same evaluator again, and `--exchange` also verifies and prints each issuer's `membership` verdict, so it prints "not verified", "does not match the query" or "picture does not match" when a source claim fails. It prints the facet counts under "counts as the source says", because a facet count is the source's claim. `--json` prints the answer unchanged for scripts.

The query tells the asked shop or exchange the buyer's `text` and `area`, so a client asks only after a person's action.

### 6.7. Show cards

A card is a message with the content type `application/vnd.roym.card+json`. Deals between two people are cards: an enquiry, a quote and so on. A conversation holds them together with the normal messages.

To get the cards of a conversation, first ask `transaction` to read the new messages and file the cards it finds (or let the node's background wake driver file them automatically without client action). Then read the cards:

```bash roym-client=cards
roym transaction.sync "{\"conversation\":\"$CONV\"}"
roym transaction.thread "{\"conversation\":\"$CONV\"}" | jq .result.cards
```

`transaction.sync` takes `{conversation, full?}` and returns `{scanned, filed, refused, unknown, countersigned, deferred, unsent_failures, last_seq, more}`. `more` is `true` only when this sync read a full window (500 messages) and `last_seq` grew; more unread messages may remain, and the next sync continues from the stored `last_seq`. `transaction.drive` takes `{}` and returns `{synced, pending, rescanning, again, warnings?}`. It runs in the background via the node-local wake worker (or can be called directly) to synchronize conversations and advance deal lifecycles across the node.

`agreement.accept` takes `{quote_record_id, viewed_lang?, viewed_via_mt?}`. The two optional fields say what the person read, and the node signs them into the acceptance. Without them the node signs the quote's own language and `false`. `viewed_lang` must be a canonical tag. When `viewed_via_mt` is `false`, it must be the quote's `terms.lang` or the tag of one of its author translations. When `viewed_via_mt` is `true`, it can be any language except `terms.lang`. A value that breaks this rule answers `-32602` with `data.field` set to `viewed_lang` or `viewed_via_mt`.

**Wants and bids.** `quote.set` takes `want: { envelope }` to answer a want. The bidder's node verifies the want, refuses a want that is not active, is past its close time (`want-closed`), is the caller's own (`own-want`), does not verify (`want-not-verified`) or is not a want (`not-a-want`), opens the conversation with the want's `conversation_address`, and signs `answers: { kind: "want", intent_id, record_id }`. The optional `terms.home_exchange` must be a `did:key` (`home-exchange-invalid`). A revision must keep its answer kind and request: a want revision answers the same `intent_id` (a newer want record is allowed), while an enquiry or demand revision answers the same request `record_id`; any other answer kind or request is refused on the sender and by the receiver. A Hub bid revision fetches the want envelope with `exchange.find { kind: "want", intent_ids: [intent_id] }` and `exchange.run-envelope` before `quote.set { want }` with the same `quote_id`.

`transaction.bids { intent_id }` answers `{ intent_id, latest_record_id, bids, truncated }` for the wanter's own want. Each bid is one deal (quote id), latest version, with `conversation`, `bidder_did`, `quote_id`, `quote_record_id`, `sequence`, `version_count`, `state`, optional `decline_code`, `answers_record_id`, `gives`, `receives`, `totals`, optional `difference_minor`, `quote_expires_at_secs`, optional `home_exchange` and `notices`. A state is `open`, `accepting` (one unrefused counterparty half with no author half), `accepted` (both receipt halves), `declined`, `expired` or `not-formed` (a refused half or a writer refusal). Notices are `kind-not-in-gives`, `answers-earlier-version`, `home-exchange-not-published` (no `home_exchange` or one not in `published_to`), `category-differs` (the bid answers the held version of the want and names another category) and `totals-overflow`. Open rows sort first before the 200-row cap. The wanter's node files a bid only for its own active want before its close time; otherwise its drive declines it with `deal-decline` `want-unknown` or `want-closed`, with no person action. Bids older than the current want version are filed with `answers-earlier-version`; a declined bid is queued and its card carries the decline code. At most 3 open bids from one bidder DID on a want and 100 open bids on a want are stored; over a cap the node sends no reply and stores no quote. Automatic declines for both codes share a cap of 5 per sender DID per UTC day, and counter rows older than 2 days are pruned. `transaction.close-want { intent_id }` withdraws the wanter's want, declines every open bid with `want-closed` (at most 10 inline, the rest in `pending_declines`), returns `{ withdrawn_record_id, declined, pending_declines, already_closed }`, and records one `transaction.want-closed` event with the intent id. It refuses an offering or unknown id with `want-unknown`. `DECLINE_CODES` includes `want-closed` and `want-unknown`. `enquiry.found_at` is a `did:key`; a quote that answers an enquiry gets `home_exchange` from it when `exchange.published-to` shows a non-withdrawn publication there, and input `home_exchange` is refused with `home-exchange-set-by-node`. The as-listed automatic acceptance accepts `home_exchange` equal to `found_at`. It accepts an absent `home_exchange` only when the enquiry has no `found_at`. It refuses any other value, and the person then reads the quote and accepts it by hand.

**What the node sets in a quote.** A quote for an enquiry takes `terms.intent_id` from the enquiry when the input has none and the node's own catalog holds that offering. So a slot of another offering needs that offering's id in `terms.intent_id`, else `slot-not-in-offering`. The node also sets `terms.category`: the top-level base-taxonomy code of the first category of the offering or want of the deal. It is absent when there is no such offering or want, or no base code. An input `category` is refused. When the catalog cannot be read, the quote is refused with `category-read-failed` and nothing is signed.

A quote that answers an EEP demand takes `home_exchange` from the deal that issued the EEP; an input value is refused with `home-exchange-set-by-node`. When this node does not hold that deal, the quote has none, and the answer of `quote.set` carries a warning. `demand.get` returns `issued_in` (`agreement`, `commitment_id`): the deal that issued the EEP, also for a split part.

A node that receives a quote for its own demand compares it with records it holds. The newest version's card in `transaction.thread` then has `data.checks`: `home_exchange` (`kind` is `same` with `address`, `differs` with the `issuing` exchange if that deal had one, `none`, or `not-checked` when this node does not hold the issuing deal), and `category`, with the `expected` value, only when the quote's category is not the one of the demanded offering. A bid on this node's want has only the `category` check on its card, with the `expected` value of the want, and only when the bid answers the held version of the want. `transaction.bids` gives the notice `category-differs` under the same rule. The category of a quote for a plain enquiry is not compared. `data.price_check` is also only on the newest version's card. A check changes nothing and accepts nothing.

`transaction.thread` takes `{conversation, limit?, cursor?}`. Each card has `message_id`, `direction`, `card_type`, `version`, `known`, `verified`, `expired`, `deal_state`, `reason` and `data`. `deal_state` reports the deal lifecycle state: `quoted`, `accepted`, `agreed`, `declined`, `expired`, `not-formed`, `cancelled`, or `closed`. Card `data` holds the revealed plain form of the record, reconstructed from the signed envelope and its disclosures; it never exposes raw digests or unrevealed hashes. The card wrapper puts a `disclosures` list next to the signed `envelope`; a node stores and draws only the plain fields those disclosures reveal, and the record keeps the digests. An `agreement-progress` snapshot carries `seq`, `state`, `state_reason`, `cancel_reason` and `formed_as` (`quote`, `as-listed-instant` or `as-listed-confirmed`) next to its commitments. A `reputation-question` card also has `subject_did` and `standing`; see [Contact questions](#contact-questions). Show a card only when `known` and `verified` are true. The card types of the first version, all with `version` 1, are `enquiry`, `quote`, `agreement-receipt`, `agreement-progress`, `payment-request`, `payment-acknowledgement`, `fulfilment-receipt`, `deal-decline`, `step`, `commitment-failure`, `eep`, `reputation-question`, `reputation-answer`, `shown-deal` and `standing-card`. For any other type or version, and for a card that is not verified, show a plain notice with the `reason`, and do not guess what the `data` means.

**Agree as listed.** A listing can let a person agree to its terms without a hand-written quote. `intent.set` takes four optional fields for this: `acceptance` (`confirm-first`, the default, or `instant`), `not_limited` (default `false`), `instant_cap` (1 to 500, default 20), and `deal_terms` with `cancellation_terms`, `refund_terms`, `dispute_path`, `quote_valid_secs` and an optional `payment_timing` (`before-work` or `after-work`). The four as-listed fields are optional, and an offering that leaves them out signs the same as-listed bytes as before. `instant` needs a listing open to anyone and either a slot extension or `not_limited`; the three texts must use the listing's language and translation set, and `quote_valid_secs` must lie between one hour and seven days. A refusal carries `{code, reason}` in the error's `data`.

An intent also states its `kind` (`offer`, the default, or `want`). An offering takes `price` and `accepts`; a want takes `want`. The as-listed fields are refused on a want.

`enquiry.set` takes an optional `as_listed` block: the offering `envelope` the person tapped, an optional `slot`, an optional `variant` (a `variant_id` the offering holds), `valid_for_secs` (60 seconds to seven days), `viewed_lang`, and `viewed_via_mt`. With it, `description` is optional: the enquiry carries the consent, not a written request. The node verifies the offering, builds the same terms the owner's node will build, and refuses with `as-listed-not-complete` and a reason code when the offering cannot be agreed as listed (`variant-required`, `variant-unknown` or `variant-not-offered` when the variant is the reason). It also refuses a listing of this node's own owner (`as-listed-own-offering`) and one whose conversation address is not this conversation's peer (`as-listed-wrong-conversation`). The tap's local row is kept in the `as_listed` collection.

On the owner's node, `quote.from-offering` takes `{enquiry_record_id}` and answers one tap with a quote; it is local-only. `deal.as-listed-status` takes `{intent_id}` and returns `{acceptance, instant_cap, open_instant, in_flight_instant, signing_ready, waiting}`, where each waiting entry is `{enquiry_record_id, conversation, reason}`. Both are local-only and the Hub calls them. The answer and the automatic acceptance each keep one fence in the `ledger`: `answer:<enquiry_record_id>` and `autoaccept:<enquiry_record_id>`. The backup has `as_listed`, `deal_defaults`, `eep_history`, `contact_questions_sent`, `contact_questions_received` and `contact_settings` sections, and the bundle schema version is 16; an import checks that an `answer:` row names a held enquiry (and, when answered, the held quote that answers it) and that an `autoaccept:` row names a held enquiry and the held quote that answers it.

`quote.get`, `quote.list` and `quote.history` return the plain `terms` alongside the envelope. `quote.measure` takes `{terms}` and computes the total disclosure bytes, limits, estimated card body bytes, and `mailbox_fits` (whether the card fits within the 13 KiB sealed mailbox threshold). Verification verbs (`quote.verify`, `agreement.verify`, `payment.verify`, `fulfilment.verify`, `step.verify`) return the signed wire form holding `_sd` digests in place of hidden fields. When passed `disclosures`, they verify the disclosures against the record's digests and reveal matching fields under `shown`, with remaining concealed paths under `hidden` and any invalid disclosure listed under `disclosure_refused`.

### 6.8. Presenting a deal to a third party

A party to a deal can present signed records to a third party with selected fields hidden (such as hiding prices or payee details). The Hub does not use this method: a person shows a deal there with [`transaction.show`](#shown-records), which takes no field to reveal.

To build a presentation, call `deal.present`:

```bash
roym deal.present '{"record_id":"<quote_record_id>","show":["terms.scope"]}'
```

`include` selects which records to bundle:
- `quote` (boolean, defaults to `true`)
- `receipt` (boolean, defaults to `true`)
- `progress` (boolean, defaults to `false`)
- `settlement` (boolean, defaults to `false`)
- `failures` (boolean, defaults to `false`): the `commitment-failure` record of each commitment that has one
- `steps` (boolean, defaults to `false`): the `step` records of the agreement, without those whose card never left this node

A presentation holds at most 64 records (`record-count`). The data of a step is always hidden: `show` cannot name it.

`show` lists the dotted field paths to reveal (for example `terms.scope`, `terms.commitments[c1].declared_value_minor`, or a settlement record's note: `<record_id>.note`). Only fields that are concealed by default can be named in `show`. Naming a visible field, naming a field of a record not included in `include`, or passing unknown keys in `include` is refused with error code `-32602` (invalid params) naming the offending path in `data.field`.

Example presenting settlement records with a revealed note:

```bash
roym deal.present '{"record_id":"<quote_record_id>","include":{"settlement":true},"show":["<payment_request_record_id>.note"]}'
```

A third party verifies the presentation using `deal.verify-presentation`:

```bash
roym deal.verify-presentation '<presentation_json>' | jq '{verified: (.records | all(.verified)), hidden: .hidden}'
```

This checks all cryptographic signatures, ensures all records belong to the same deal, validates that author and counterparty halves agree, verifies the selective disclosure digests, and checks writer state without leaking any unrevealed values. The response reports verified records, shown terms, hidden field paths, commitment outcomes, settlement views, and writer checks. It also gives `snapshot` (`record_id`, `seq`, `state`, `issued_at_secs`; absent when the presentation has none), `failures` (`record_id`, `issuer`, `commitment_id`, `reason`, `issued_at_secs`) and `steps` (`record_id`, `issuer`, `commitment_id`, `role`, `step_type`, `issued_at_secs`). A failure must be signed by the party it counts against, and a commitment has at most one (`party-mismatch`, `commitment-mismatch`, `duplicate-record`). A step must be one that the commitment's extension declares, signed by the party whose role may record it. A failure or step of an extension that this node does not know is accepted and listed in `not_checked`. A snapshot that lists a commitment twice is refused with `commitment-mismatch`. In `records`, each item reports `record_id`, `verified`, and its `revocation_status`. The `deal` header reports `quote_checked` and `quote_expired`. Each entry in `settlement` reports `record_id`, `issuer`, `commitment_id`, `role`, `supersedes`, `observed_at_secs`, `shown`, and `hidden`.

Every receipt half, payment record, fulfilment receipt and progress snapshot must name the same two parties as the deal. If one does not, the call fails with `party-mismatch`. Every payment or fulfilment record must point to a commitment of the right kind in the terms. If one does not, the call fails with `commitment-mismatch`. A payment request may only come from the receiver of the commitment. A payment acknowledgement or fulfilment receipt must match the signer's deal role (giver or receiver). If a settlement role does not match its signer, the call fails with `party-mismatch`. A presentation with only the counterparty half and no quote is refused with `missing-terms`. All records that carry a conversation identifier must agree on that conversation, or the call fails with `multiple-deals`. Records and disclosures must also respect size limits: each record string must be 128 KiB or less (`record-refused`), and the total disclosure bytes must fit the combined disclosure budget (`quote-too-large`). When the presentation includes the quote, the parties come from the quote's signer and its `counterparty_did`, and `deal.quote_checked` is `true`. When it has no quote, the parties are only what the agreement halves claim, and `deal.quote_checked` is `false`.

### 6.9. Event log, statements and deal defaults

Each participant node keeps a derived append-only `event_log` recording significant milestones in agreement lifecycles (`agreement-formed`, `commitment-settled`, `commitment-failed`, `commitment-ended-unconfirmed`, `commitment-cancelled`, `agreement-closed`, `agreement-cancelled`, `agreement-not-formed`). The log is derived purely from signed records and progress snapshots, and nothing on the deal path reads from it. The service keeps the log rows in the `event_log` collection, one derive marker per agreement in `event_log_state`, and the saved deal terms in the `deal_defaults` collection.

- `eventlog.list`: Scans the event log with optional pagination `{after?: {recorded_at_secs, id}, limit?}` and `deny_unknown_fields`. Returns `{entries, next?}`, where `next` names the cursor for the next page.
- `eventlog.rebuild`: Re-derives the complete event log across all held agreements, ignoring the per-agreement markers and creating only missing rows.
- `statement.export`: Exports a financial statement across settled commitments, grouping declared values into totals by currency, direction (given vs. received), and resource kind (`currency`, `goods-or-service`, `service-in-slot`). Takes `{from_secs, to_secs}` with `deny_unknown_fields` (no currency filter). Also calls `obligation.statement-part` to fill the EEPs section (`outstanding_at_start`, `outstanding_at_end`, `events`), or marks it `unavailable` with the error reason if the sibling call fails.
- `agreement.close`: Signs and records closing halves for open commitments on an agreement. Takes `{agreement, as: "giver" | "receiver", commitments: [...]}`. Repeated calls for a receiver close return `records: []` and all ids `skipped` with reason `final`, while claims return stored records.
- `deal.defaults-get` / `deal.defaults-set`: Stores and retrieves node-wide saved deal terms (`cancellation_terms`, `refund_terms`, `dispute_path`, `quote_valid_secs`).

### 6.10. Errors and unknown fields

`POST /rpc` answers HTTP 200 with a JSON-RPC `error` object for most wrong calls. These are the codes a client meets:

| Code | Meaning | What to do |
| --- | --- | --- |
| `-32700` | The body is not valid JSON. | Fix the request. |
| `-32600` | The call has no `method`. | Fix the request. |
| `-32601` | The method prefix is unknown. | Check the method name. |
| `-32602` | A parameter is wrong. `data.field` names the first wrong field. | See below. |
| `-32010` | Not signed in. | Sign in again (6.2). |
| `-32011` | This installation belongs to another person. | Use the key file of the owner. |
| `-32012` | This installation has no recorded owner. | The node owner must finish the set-up. |
| `-32001` | The service is not available. | Try again later. |
| `-32002` | The service did not answer in time. | Try again later. |
| `-32603` | Another error inside the service. | Read the message. |

An HTTP `503` means the node has too many calls at the moment. Wait and try again. An HTTP `500` with the text "Native service not found" is described below, under "After a node restart".

**Unknown fields.** A method that works only on the person's own node refuses a field it does not list. It answers `-32602` with `data.field` set to that field. So send only the fields that the method lists. Every method that signs a `profile`, `intent`, `request` or quote takes a required `lang` in canonical form, and a non-canonical tag answers `-32602` with the form to send. This rule assumes that a client and its node have the same version. A client for a newer node can fail on an older node. When that happens, read `data.field` and tell the person to update the node. A nested record, for example `query` in `exchange.find`, ignores a key it does not know. See "Bad input and parameter validation" above for more.

**After a node restart.** The event feed starts empty, so an old cursor gets `reload` (6.5). A node that was only restarted, with no new deploy, may answer every `POST /rpc` with HTTP `500` and `{"error":{"code":-32603,"message":"Native service not found for did:key:…"},"id":null,"jsonrpc":"2.0"}`. The sign-in still works. The Roym services are not running on the node yet. Ask the node owner to deploy the Roym app again (`roymctl app deploy`, or `roymctl app reconcile` on a supervised app), then call again.

### 6.9. End the session

`refresh` returns a new token. It does not go past the end of the delegation certificate. The old token stays valid until it expires, so log it out too if you want it to stop working. A feed opened with the old token ends when the old token ends, so open the next feed with the new token. `logout` ends a token at once.

```bash roym-client=refresh-logout
set -o pipefail
NEW_TOKEN=$(curl -sS --fail-with-body -X POST "$AUTH_URL/_syneroym/session/refresh" \
  -H "Authorization: Bearer $TOKEN" | jq -r .token)
[ -n "$NEW_TOKEN" ] && [ "$NEW_TOKEN" != null ] || { echo "refresh failed" >&2; false; }
curl -sS --fail-with-body -X POST "$AUTH_URL/_syneroym/session/logout" \
  -H "Authorization: Bearer $NEW_TOKEN"
curl -sS --fail-with-body -X POST "$AUTH_URL/_syneroym/session/logout" \
  -H "Authorization: Bearer $TOKEN"
```

Each `logout` answers `{"status":"ended"}`. After both, every call with either token answers `-32010`.

### 6.10. A client on another machine

A node serves clients on other machines only when its owner turns on remote access (see "Remote access to the client gateway" above and ADR-0028). Then the client uses `https://auth.<domain>` and `https://<hub host>` in place of the `http://…localhost` URLs, and the owner gives the client the Hub host, because `roymctl roym address` runs as the node owner. The `local` login is off in this case, so the `delegated-key` login of 6.2 is the one to use. Keep `https://`: the signature, the token and every message would cross the network in clear text with `http://`. This section does not test a client over TLS.
