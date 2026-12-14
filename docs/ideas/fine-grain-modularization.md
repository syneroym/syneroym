---
status: exploring
---

# Finer-grained modularization of the substrate

**Reader:** developer.

## The idea in short

A person who builds the substrate chooses what goes into the binary. Every
part that is not needed by all nodes becomes a Cargo feature. This includes
the sandboxes, the data layer, the MQTT broker, the conversation host and the
WebRTC transport. A built-in app (a SynApp linked natively into the substrate,
like Roym) is also chosen at build time. The builder can add any such app
crate, or leave Roym out, without editing the substrate source. The config
then turns the compiled-in parts on or off at run time.

## Why

- **Small footprint on mobile phones.** The main measure is binary size and
  memory. On a phone the substrate runs as a library inside an app: iOS does
  not allow a background executable, and on Android a library is the normal
  way.
- **Many kinds of nodes.** We do not know the real users yet. We hope for many
  kinds: a participant on a phone or a Raspberry Pi, a coordinator or relay
  operator, a node that runs only third-party SynApps. Each needs a different
  set of parts.
- **Built-in apps chosen at build time.** Roym is linked in today through the
  `roym` feature and hand-written setup code. Any app should plug in the same
  way, and Roym should be able to leave.

## Terms

- **Part:** a piece of the substrate that a Cargo feature can leave out (for
  example the WASM sandbox, or the coordinator).
- **Role:** a part that has a `[roles.*]` section in the node config
  (`crates/core/src/config/roles.rs`).
- **Built-in app:** a SynApp whose services are compiled into the substrate
  binary and run natively, not in a sandbox.
- **Host engines:** the substrate code that serves the host interfaces to app
  services: data layer, blob store, keys, messaging, conversation.
- **Profile:** a named set of Cargo features that CI builds and tests.

## Current state (December 2026)

- **Always compiled in:** the router, both sandboxes (Wasmtime and Podman),
  the data layer, the MQTT broker, the conversation host, the control plane,
  the passport, orchestration and observability.
- **Optional today:** `community_registry`, `coordinator_iroh`,
  `coordinator_webrtc`, `client_gateway`, `auth`, `supervisor`, `mailbox`,
  `aws` and `roym` (`crates/substrate/Cargo.toml`).
- **The release binary** is about 30 MB, built with `opt-level = "s"` and LTO.
- **Switches that remove nothing:**
  - `syneroym-router` depends directly on `syneroym-sandbox-wasm` and on
    `webrtc`.
  - `syneroym-control-plane` has the features `app_sandbox` and
    `podman_sandbox`, with a dummy fallback. The router and the substrate
    depend on both sandboxes directly, so turning these features off changes
    nothing.
  - The `syneroym-oltp` and `syneroym-olap` features of `data_db` are empty,
    and no code reads them.
- **Wasmtime is in every build, through three paths:**
  - `syneroym-wit-interfaces` makes the host-side types with
    `wasmtime::component::bindgen!` (`crates/wit_interfaces/src/host.rs`).
    `data_db`, `router`, `control_plane` and the Roym crates use these types.
  - The host engine state (`HostState`) is in
    `crates/sandbox_wasm/src/host_capabilities.rs`.
  - `syneroym-app-host-native` depends on `syneroym-sandbox-wasm` and on
    `wasmtime`, so a native Roym build still contains Wasmtime.
- **The workspace turns on all of Wasmtime's default features** for every
  crate. These include the Cranelift compiler, the `wat` parser, GC and
  profiling.
- **Builds with fewer features are not tested.** `--no-default-features` and
  `--features minimal` compile, but give 6 and 4 dead-code and unused-import
  warnings. No CI job builds them.
- **Roym is wired in by hand.** `crates/substrate/src/runtime/roym.rs` has
  8 `init_roym_*` functions of the same shape. `RoymRole` is in the core
  config. This was a known shortcut. A third-party app has no place to plug
  in.

## Agreed rules

1. **The build decides which code is present.**
   - Always present: core, identity and key store, RPC, the router core, the
     control plane, the passport, orchestration and observability. The node
     needs them for its own logical interface.
   - Optional: the WASM sandbox, the Podman sandbox, the data layer (database
     and blob store), the MQTT broker, the conversation host, the WebRTC
     transport, every role that is optional today, and each built-in app.
   - A dependency exists only when the build needs it. A crate must not link
     a part only because a neighbour might use it.
2. **The config turns compiled-in parts on or off at run time.**
   - Roles keep today's rule: a `[roles.*]` section means on, no section means
     off. The coordinator, relay and registry stay off unless the config asks.
   - A built-in app starts at boot. `enabled = false` in its config turns it
     off.
   - Startup stops with a clear error when the config turns on a part that is
     not compiled in. The error names the missing feature. The same check
     covers a part that needs another part that is turned off (for example
     Roym with the data layer off).
3. **No run-time loading of native code** (no `.so` or `dlopen`). Rust has no
   stable ABI, iOS forbids loading new native code, and a loaded library can
   fail on its own, in a combination nobody tested. A static build ships the
   combination that was tested. WASM stays the only way to load app code at
   run time.
4. **`#[cfg(feature)]` only at the edges:** in the substrate composition root
   (`runtime.rs`) and at crate entry points, not in business logic.
5. **A dummy fallback is allowed** when it makes the code simpler. It lives in
   the crate that needs it.
6. **Host engines never depend on a sandbox.** The sandbox uses the engines.
   A built-in app also uses the engines directly, with no sandbox compiled in.
7. **Roym is not split into one feature per service.** Its services depend on
   each other, and `web` depends on all of them.

## Target structure

- **Host engines in their own crate.** `HostState` and the engine code move
  out of `sandbox_wasm`. `sandbox_wasm` becomes a thin Wasmtime adapter over
  the engines. `app_host_native` depends on the engines, not on the sandbox.
- **A smaller Wasmtime for the types.** The workspace dependency uses
  `default-features = false` with `runtime`, `component-model`, `async` and
  `std`. Only `sandbox_wasm` turns on `cranelift` (and `wat`, `cache`). Cargo
  joins the features of one build, so the compiler comes in exactly when the
  sandbox does.
- **A router that knows only traits.** The router sends each call to a
  registered service runner: native, WASM or Podman. It no longer owns the key
  store, the storage provider, the MQTT broker or the WASM engine. WebRTC is a
  feature of the router.
- **A control plane without hard links** to the sandboxes, the data layer or
  MQTT. It reaches them through the same registered runners.
- **Feature implications in Cargo.** For example `conversation` turns on
  `data`, `roym` turns on `data` and `conversation`, and `sandbox-wasm` turns
  on `data`.
- **One way to plug in an app.** A `NativeSynApp` trait and a
  `SubstrateBuilder` (`SubstrateBuilder::new().with_app(...)`). Roym uses the
  same trait as any other app. `runtime/roym.rs` becomes one generic loop, and
  `RoymRole` leaves the core config.
- **Built-in apps are deployed like other apps.** A built-in app gets a deploy
  record, with the artifact "built-in". Orchestration starts and stops it the
  same way as a WASM app. This also removes today's rule that a node must not
  deploy the WASM build of Roym next to the native one.
- **A build tool.** For example
  `cargo xtask build-node --profile participant --app <path-to-app-crate>`.
  Cargo cannot take a crate path from a flag, so the tool writes a tiny crate
  (a `Cargo.toml` and a `main.rs` that calls the builder) under `target/` and
  builds it. The tool names the binary after the profile, for example
  `syneroym-node-participant`.
- **The binary says what is inside.** `--version` and `/health` list the
  compiled features and the built-in apps, because a file name can be
  changed.

## Named profiles

We do not know the real users, so the profiles test the structure, not a
market guess. If these build and pass a smoke test, other combinations very
likely work too.

| Profile | Contains | Leaves out |
|---|---|---|
| `full` | Everything | Nothing |
| `participant` | Roym (native), data layer, conversation host, client gateway, auth, mailbox | Sandboxes, coordinator, registry |
| `coordinator` | Coordinator (Iroh, WebRTC), registry, relay | Data layer, sandboxes, apps |
| `platform` | WASM sandbox, data layer, MQTT, client gateway, auth | Roym |

CI builds and smoke-tests each profile. A cheaper job compiles each single
feature on its own (for example with `cargo hack --each-feature`).

## Order of work

1. **Measure.** Run `cargo bloat --crates` on today's release binary, and
   measure the idle memory (RSS) of a running node. LTO already removes code
   that is never called, so the size gain may be smaller than the dependency
   graph suggests. The numbers set the budgets.
2. **Smaller Wasmtime** in the workspace dependency, with the compiler only in
   `sandbox_wasm`.
3. **Host engines out of `sandbox_wasm`.**
4. **Router and control plane over traits.** Make the sandboxes, the data
   layer, MQTT, the conversation host and WebRTC optional.
5. **Profiles in CI.** Fix the warnings in the reduced builds.
6. **`NativeSynApp`, the builder and the build tool.** Move Roym onto them.
7. **The substrate as a library inside a mobile app** (see open points).

## Evidence

- **The type bindings build without the compiler.** A scratch crate ran our
  real `host.rs` `bindgen!` with Wasmtime 48.0.11, `default-features = false`
  and only `runtime`, `component-model`, `async` and `std`. It built.
  `cranelift-codegen`, `cranelift-frontend` and `wasmtime-internal-cranelift`
  were gone. Only three small Cranelift data-structure crates stayed
  (`cranelift-bforest`, `-bitset`, `-entity`). The dependency count fell from
  293 to 213 crates (both counts include the 150 crates of `data_blob`). The
  runtime brings the Pulley interpreter, which runs WASM with no JIT.
- **The reduced builds decay.** `--no-default-features` gives 6 warnings and
  `--features minimal` gives 4: unused fields and methods of the runtime
  handles (`key_store`, `storage_provider`, `native_dispatch`,
  `client_identity`, `messaging_broker`) and unused imports.

## Open points

- **The substrate as a library inside a mobile app.** This is a goal of this
  idea. The details need their own idea: the start and stop API, the data
  folder, the limits that phones put on background work, and the Android and
  iOS build targets.
- **WASM apps on phones.** On iOS only the Pulley interpreter can run WASM. Do
  we support WASM apps on phones at all, or only built-in apps?
- **Budgets.** Binary size and memory targets for each profile, after the
  first measurement.
- **The default feature set** and the final profile names.
- **The deploy record of a built-in app:** who creates it (at boot?), and what
  its config section looks like.
- **Names of custom builds** that are not a named profile.
- **A Wasmtime-free types crate.** It is needed only if we later want a native
  build with no Wasmtime at all. The types would have no Wasmtime dependency,
  with the Wasmtime derives behind a feature.
- **The empty `syneroym-oltp` and `syneroym-olap` features.** Nobody remembers
  why they exist (maybe a SQLite or DuckDB choice). Delete them as a separate
  small cleanup.
