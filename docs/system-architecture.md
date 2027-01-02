# Syneroym Ecosystem — Architecture Document

> **Status legend.** Text with no marker is implemented. A block that starts with `> **Envisioned.** Not built yet.` marks text that describes something we want and have not built. Anything that is not built must carry that marker.

> **Migration Note:** The architectural designs and roadmap changed a lot after the first version of this document. The Layer 1 to 4 sections are the canonical definition of the layers. The [Target Designs (Addendum)](#target-designs-addendum) at the end of this document adds design detail for features, grouped by phase.

> [!WARNING]
> **Implementation Note:** The **wRPC protocol layers/surface** (the native component protocol) is not implemented. JSON-RPC 2.0 is the only RPC wire protocol today, between components and on the external API surface. The router reserves the `wrpc://` scheme and answers it with an unsupported-protocol error. Raw byte streams (`raw://`) and TCP proxies carry bytes with no RPC framing. A guest calls its host through typed WIT imports, not JSON-RPC.

---

## Table of Contents

- [Executive Summary](#executive-summary)
- [Architecture Goals & Constraints](#architecture-goals--constraints)
  - [Guiding Principles](#guiding-principles)
  - [Key Hardware Constraints](#key-hardware-constraints)
- [System Layers Overview](#system-layers-overview)
  - [Conceptual Entity Model](#conceptual-entity-model)
- [Layer 1 — Infrastructure](#layer-1--infrastructure)
  - [P2P Networking: Iroh](#p2p-networking-iroh)
  - [Relay Node Architecture](#relay-node-architecture)
  - [Multi-Hop Relay (Federated Coordinator)](#multi-hop-relay-federated-coordinator)
  - [Browser Path (WebRTC and WebSocket Tunnel)](#browser-path-webrtc-and-websocket-tunnel)
  - [Relay and Registry Configuration](#relay-and-registry-configuration)
  - [Bootstrap Server & DHT Fallback](#bootstrap-server--dht-fallback)
- [Layer 2 — Substrate Runtime](#layer-2--substrate-runtime)
  - [Substrate Internal Architecture](#substrate-internal-architecture)
  - [SynApp Packaging & API Pipeline](#synapp-packaging--api-pipeline)
  - [Storage & Write Arbitration](#storage--write-arbitration)
  - [Multi-Device Sync and Sharded Deployment](#multi-device-sync-and-sharded-deployment)
  - [Substrate API Surfaces](#substrate-api-surfaces)
  - [Client Gateway and Auth Service](#client-gateway-and-auth-service)
  - [Failure and Shutdown](#failure-and-shutdown)
  - [Upgrade and Versioning](#upgrade-and-versioning)
  - [Limits and Budgets](#limits-and-budgets)
  - [Deployment Profiles](#deployment-profiles)
- [Layer 3 — Shared Substrate Utilities](#layer-3--shared-substrate-utilities)
  - [Identity](#identity)
  - [Discovery & Matching](#discovery--matching)
  - [Messaging](#messaging)
  - [Trust & Reputation](#trust--reputation)
  - [Payments](#payments)
- [Layer 4 — SynApp Specifications](#layer-4--synapp-specifications)
  - [SynApp 1: Roym](#synapp-1-roym)
  - [Local Producer-Distributor Mesh](#local-producer-distributor-mesh)
- [Federation Architecture](#federation-architecture)
  - [Cross-Substrate Discovery Flow](#cross-substrate-discovery-flow)
  - [Minimum Federation Contract](#minimum-federation-contract)
- [Participant Experience Architecture](#participant-experience-architecture)
  - [Participant App Architecture](#participant-app-architecture)
- [Observability Architecture](#observability-architecture)
  - [Design Philosophy](#design-philosophy)
  - [Instrumentation Layer](#instrumentation-layer)
  - [Control-Plane Health and Alerts](#control-plane-health-and-alerts)
  - [Owner-Facing Observability](#owner-facing-observability)
  - [Simulation Testing and Replay Validation](#simulation-testing-and-replay-validation)
- [Security Architecture](#security-architecture)
  - [Encryption at Every Layer](#encryption-at-every-layer)
  - [Keys: Location, Use, Loss](#keys-location-use-loss)
  - [Substrate Integrity & Remote Attestation](#substrate-integrity--remote-attestation)
  - [Isolation Guarantees](#isolation-guarantees)
- [Resolved Architecture TBD Items](#resolved-architecture-tbd-items)
- [Appendix: Multi-Hop Relay Walkthrough](#appendix-multi-hop-relay-walkthrough)
- [Consolidated Technology Stack](#consolidated-technology-stack)
  - [Core Infrastructure & Substrate](#core-infrastructure--substrate)
  - [SynApp & Crypto Libraries](#synapp--crypto-libraries)
  - [Participant Frontend](#participant-frontend)
  - [Developer Toolchain](#developer-toolchain)
- [Connectivity Substrate In Heterogeneous networks](#connectivity-substrate-in-heterogeneous-networks)
  - [Overview](#overview)
  - [Identity Model](#identity-model)
  - [Discovery](#discovery)
  - [Node Runtime](#node-runtime)
  - [Application Interface](#application-interface)
  - [Transport Layer](#transport-layer)
  - [Path Construction](#path-construction)
  - [Gateway Nodes](#gateway-nodes)
  - [Connection Establishment](#connection-establishment)
  - [Protocol Negotiation](#protocol-negotiation)
  - [Protocol Adaptation](#protocol-adaptation)
  - [Connection Handling Logic](#connection-handling-logic)
  - [Routing Model](#routing-model)
  - [Minimal Initial Implementation](#minimal-initial-implementation)
- [Target Designs (Addendum)](#target-designs-addendum)
  - [Syneroym: Substrate Feature Implementation Design](#syneroym-substrate-feature-implementation-design)
- [Phase 0: Core Architecture Implementation](#phase-0-core-architecture-implementation)
  - [[TOP-PRM] Core Primitives (`SynSvc`) vs. Control Plane Overlay (`SynApp`)](#top-prm-core-primitives-synsvc-vs-control-plane-overlay-synapp)
  - [[TOP-ADR] Service Addressing and Resolution Topology](#top-adr-service-addressing-and-resolution-topology)
  - [[TOP-REG] Types of Registries in the Ecosystem](#top-reg-types-of-registries-in-the-ecosystem)
  - [[TOP-DSC] Discovery Mechanisms and Inventory](#top-dsc-discovery-mechanisms-and-inventory)
  - [[TOP-ROB] Network & Connection Robustness](#top-rob-network--connection-robustness)
- [Phase 1: Foundation & Core Infrastructure](#phase-1-foundation--core-infrastructure)
  - [[FND-SEC] Substrate Security](#fnd-sec-substrate-security)
  - [[FND-CFG] Service Configuration](#fnd-cfg-service-configuration)
  - [[FND-IAM] Access Control](#fnd-iam-access-control)
- [Phase 2: Core Platform Capabilities](#phase-2-core-platform-capabilities)
  - [[PLT-DAT] Data Layer](#plt-dat-data-layer)
  - [[PLT-ASY] Asynchronous Operations & Scheduling](#plt-asy-asynchronous-operations--scheduling)
  - [[PLT-RED] Service Redundancy](#plt-red-service-redundancy)
- [Phase 3: Substrate & Application Lifecycle](#phase-3-substrate--application-lifecycle)
  - [[LFC-MGT] SynApp Lifecycle Management Design](#lfc-mgt-synapp-lifecycle-management-design)
  - [[LFC-VER] Versioning & Migration Flow](#lfc-ver-versioning--migration-flow)
- [Phase 4: Advanced Services & Tooling](#phase-4-advanced-services--tooling)
  - [[ADV-OBS] Observability enhancements](#adv-obs-observability-enhancements)
  - [[ADV-AI] Advanced AI & Agentic Workflows](#adv-ai-advanced-ai--agentic-workflows)
  - [[ADV-DEV] SynApp Developer Tooling & SDKs](#adv-dev-synapp-developer-tooling--sdks)
- [Phase 5: Peer-to-Peer Community Primitives](#phase-5-peer-to-peer-community-primitives)
  - [[P2P-DSC] Tag-Routed Discovery Routing Mechanics](#p2p-dsc-tag-routed-discovery-routing-mechanics)
  - [[P2P-REP] Satisfaction Signal Mechanics](#p2p-rep-satisfaction-signal-mechanics)
- [Phase 6: High-Level Applications (SynApps)](#phase-6-high-level-applications-synapps)
  - [0. Core Client Architecture (The Syneroym Hub)](#0-core-client-architecture-the-syneroym-hub)
  - [1. Service Bundling & Sub-Workflow Composition](#1-service-bundling--sub-workflow-composition)
  - [2. Action Card Architecture](#2-action-card-architecture)
  - [3. Flexible Payment Integration](#3-flexible-payment-integration)
  - [4. Portable Data & Reputation Envelopes](#4-portable-data--reputation-envelopes)
  - [5. Staked Messaging & Spam Deterrence (Digital Stamps)](#5-staked-messaging--spam-deterrence-digital-stamps)
  - [6. Decentralized Escrow & Dispute Resolution](#6-decentralized-escrow--dispute-resolution)
  - [7. Aggregator Fuel Quotas](#7-aggregator-fuel-quotas)
- [Phase 7: Edge Expansion](#phase-7-edge-expansion)
  - [1. Mobile Operation Limitations (EDG-MOB)](#1-mobile-operation-limitations-edg-mob)
- [Open Questions & Recommendations](#open-questions--recommendations)
- [Glossary](#glossary)

---

## Executive Summary

Syneroym is a truly peer-to-peer, locality-first ecosystem for autonomous mini-applications (**SynApps**). These mini-apps run on ordinary hardware that participants control. Clusters work together through federation. Federation here means that independently owned peer clusters cooperate over shared protocols. It is not server federation. A direct connection between two participants needs no server in the data path. An Iroh relay helps two peers connect. The relay carries their traffic until a direct path is found, or for as long as no direct path exists. A coordinator forwards traffic only in two cases. One case is when a caller names it as the entry point. The other case is when a browser falls back to the tunnel. Registries store signed endpoint records and answer lookups. The [thesis](../THESIS.md) states the core bet. The system aims to give the benefits of large participant platforms. These benefits are discovery, reputation, standard transaction flows and institutional trust. The system also aims to avoid their drawbacks. These drawbacks are vendor lock-in, loss of data ownership, unequal governance and opaque algorithms.

**Reputation.** A party to a deal can publish signed evidence about it, and an opinion about the other party, at one exchange. The Hub shows one view of a person with three sources: what that person shows, what the reader's contacts show, and what exchanges list. Roym computes no score. See [Trust & Reputation](#trust--reputation).

This document defines the architecture, technology stack, and component design for:

- **The Syneroym Substrate** — the common technology layer that all SynApps run on
- **SynApp 1: Roym** — our main product, which combines business, professional and retail services. It is the one SynApp built so far.

> **Envisioned.** Not built yet. The two planned verticals of Roym: the Professional Services Guild (home services first) and the Local Producer-Distributor Mesh (food and small retail). Today Roym is one generic app, and a local group is a SynOrg. See [Local Producer-Distributor Mesh](#local-producer-distributor-mesh).

---

## Architecture Goals & Constraints

### Guiding Principles

| Principle | Implication |
|---|---|
| **Locality-first** | The design serves nearby participants first; global scale is secondary |
| **Progressive decentralization** | A single device is fully useful; federation is additive |
| **Data sovereignty** | All participant data lives on infrastructure the participant chooses |
| **Transparency over opacity** | Ranking, discovery, and reputation algorithms are open-source or can be audited |
| **Interoperability by convention** | SynApps cooperate through shared primitives; no central coordinator is needed |
| **Offline-first** | The system keeps working in a reduced way during network partitions; delivery between nodes is queued and asynchronous |

### Key Hardware Constraints

The RAM figures are sizing hints, not tested requirements.

| Hardware tier | Hardware | Typical Use |
|---|---|---|
| Tier 1 — Minimal | Raspberry Pi 4 (2 GB RAM) | Single participant self-host, light load |
| Tier 2 — Standard | Old PC / mini PC (4–8 GB RAM, SSD) | Participant or small aggregator |
| Tier 3 — Distributed | Multiple VMs, PCs, Servers (8–32 GB RAM) | Infrastructure provider, large aggregator |

The release workflow builds the substrate for Linux (x86_64 and aarch64), Windows, and macOS.

> **Envisioned.** Not built yet. A substrate on an Android phone. No Android target exists in the release workflow, the build tools, or the Cargo files.

---

## System Layers Overview

The architecture has four layers. Each layer builds on the one below it. The layers are a conceptual model, not crate boundaries.

```mermaid
block-beta
  columns 1
  block:L4["Layer 4 — SynApp Layer"]
    block:ROYM["SynApp 1: Roym"]
      R1["Discovery (exchange)"]
      R2["Trust (credentials, evidence, opinions)"]
      R3["Transactions and payment records"]
    end
    C["Future SynApps..."]
  end
  block:L3["Layer 3 — Shared Substrate Utilities"]
    D["Identity"]
    F["Messaging"]
  end
  block:L2["Layer 2 — Substrate Runtime"]
    I["WASM Runtime (Wasmtime)"]
    J["OCI Runtime (Podman)"]
    RT["Connection Router"]
    K["Key Stores (KEK and DEK, supervisor key vault)"]
    L["Access Control"]
    M["Storage (SQLite)"]
  end
  block:L1["Layer 1 — Infrastructure"]
    N["P2P / Relay (Iroh / QUIC)"]
    W["Browser Path (WebRTC)"]
    O["Community Registry and DHT"]
    Q["Hardware (PC, Raspberry Pi)"]
  end
```

Layer 3 holds two substrate utilities: identity and messaging. Discovery and matching, trust and reputation, and payments are Roym features. They are not substrate components, so the diagram shows them in Roym. The [Layer 3](#layer-3--shared-substrate-utilities) section describes them too.

> **Envisioned.** Not built yet. Replication of service databases, a bootstrap server, and a substrate on an Android phone. Today the built data backup is the Roym archive. Keys have their own backups: `roymctl identity export` and `roymctl supervisor export-master`. A relay is a URL in the substrate config, or an entry in the coordinator list of its registry. Trust comes from the signed membership credentials of a SynOrg, and from signed evidence and opinions that a reader checks. The replication design is open: see [PLT-RED](#plt-red-service-redundancy).

### Conceptual Entity Model

```mermaid
---
title: Syneroym Conceptual Model
config:
    layout: elk
---
erDiagram
    NODE-OWNER ||--o{ SUBSTRATE : owns
    SUBSTRATE ||--|| NODE : runs-on
    SUBSTRATE ||--o{ SERVICE : manages-and-proxies
    SUBSTRATE }o--o| RELAY : uses
    SYN-APP ||--|{ SERVICE : comprises-of
    SYN-APP }o--|{ SUBSTRATE : placed-on
    SERVICE }o--o| SVC-SANDBOX : runs-in
    NODE ||--o{ SVC-SANDBOX : hosts
    SERVICE-ARTIFACT |o--o{ SERVICE : instantiates
    PERSON ||--o{ SYN-APP : accesses

    NODE { string id }
    SUBSTRATE { string public_key }
    SERVICE { string id string status }
    SYN-APP { string id string manifest_version }
    SERVICE-ARTIFACT { string source }
    SVC-SANDBOX { string type capabilities resources }
    RELAY { string url }
    PERSON { string master_did }
```

A SynApp can be placed on several substrates, because each service can name its own substrate. A substrate has at most one home relay. The substrate does not register at the relay. It publishes the URL in its signed record. A WASM service and a container service run in a sandbox. A TCP service and a native-host service run without one. The process of a TCP service runs outside the substrate. A native-host service cannot be named in a deployment plan. A WASM or container service is built from an artifact. The artifact is a WASM component or an OCI image. The `source` field of the service spec names it. For a container, `image` in `custom_config` replaces `source` when it is set.

The quote author and the counterparty are not substrate entities. They are the two roles of a person in one Roym deal. An aggregator is an `exchange` service of a SynOrg (Syneroym Organization). It collects the listings of the listing owners who publish to it. See [Federation Architecture](#federation-architecture).

> **Envisioned.** Not built yet. Federation between aggregators beyond one hop. Today an exchange answers from its own listings, and it can pass a search on to the at most 4 friend exchanges that its owner named. A friend does not pass that search on.

---

## Layer 1 — Infrastructure

*Reader: a developer or operator who works on how substrates, browsers and relays reach each other.*

### P2P Networking: Iroh

*Note: connectivity works over IP networks: Iroh QUIC between nodes, and WebRTC for browsers. No BLE or LoRa transport exists. See the [Connectivity Substrate](#connectivity-substrate-in-heterogeneous-networks) section.*

A caller dials a node over Iroh QUIC (UDP). Iroh makes first contact through the relay and moves to a direct path when hole punching finds one. An Iroh endpoint starts with an empty relay map and no hardcoded preset servers. The home relay is `parent_coordinator.iroh.url`. When that is not set and `substrate.registry_url` is, the node picks a relay from the coordinator list of that registry, in the background (see [Relay and Registry Configuration](#relay-and-registry-configuration)). The node adds the relay to the map and waits for Iroh to confirm it via net-report probes. Once confirmed, it publishes the relay URL in its signed record so callers know which relay to use. Without a home relay, the node starts in degraded mode: it can dial peers through their relays, but peers cannot reach it through a relay, and its endpoint record is not published until a home relay is confirmed. A node that has a `substrate.registry_url` keeps asking for a relay in the background.

```mermaid
flowchart TD
    A([Participant substrate])
    B([Caller: SDK client or substrate])
    R([Iroh relay on a coordinator])
    REG([Community registry])
    DHT([BEP 0044 DHT])

    A -->|"1. Publish record: Iroh id and confirmed relay URL"| REG
    A -.->|"1. Same record, when the DHT is enabled"| DHT
    B -->|"2. Look up the record: registry first, DHT second"| REG

    B <-->|"3a. Direct QUIC UDP (once a path is found)"| A
    B <-->|"3b. Hole punch, helped by the relay"| A
    A <-->|"3c. Relay (first contact, and while no direct path exists)"| R
    R <-->|"3c. Relay (first contact, and while no direct path exists)"| B
```

**Technology:** `iroh` 1.4 (Rust crate) provides QUIC transport, NAT hole punching and relay. Peer discovery is the community registry and the `pkarr` records on the BEP 0044 DHT, not the address lookup of Iroh. See [Discovery](#discovery) and [Registry first, DHT second](#registry-first-dht-second). `webrtc-rs` serves browser clients through WebRTC data channels. See [Browser Path](#browser-path-webrtc-and-websocket-tunnel).

### Relay Node Architecture

A coordinator runs an Iroh relay server when `[roles.coordinator.iroh]` sets `enable_relay = true`. The relay is the `iroh-relay` crate with its `server` feature. It helps two peers hole punch and carries their traffic when no direct path exists. Relay access is controlled by `[roles.coordinator] access`:
- `"everyone"` (default): open to any Iroh endpoint.
- `[ "<endpoint_id>", ... ]`: admits only explicitly listed Iroh endpoint IDs.
- `"passport"`: requires an operator passport lease.
- `{ list = [ "<endpoint_id>", ... ], passport = true }`: admits listed endpoint IDs or valid passport leases.

The passport forms require `[tls]` (the coordinator stops at startup without it). When passport access is enabled, running leases are stored in SQLite at `storage.db_dir/relay_passports.db`. Under every restricted access form (list, passport, or both), the coordinator's own endpoint and the host substrate node are always admitted.

Any other string or shape is a config error and stops startup.

A passport relay is a closed-group relay: only leased, listed, or always-admitted endpoints can reach each other through it. The Iroh relay checks access for every connecting client; when a peer sends traffic through another node's home relay, it connects to that relay as a visitor client. The relay access function checks the endpoint ID and does not distinguish visitors from home clients. Other substrates, `roymctl`, and clients reach a leased node only through a direct path, or if they hold a lease on the relay too. A child coordinator generates a fresh, random Iroh key at each startup, so it cannot be listed in advance and cannot hold a lease; a list-access or passport-access parent relay always refuses it, so only an open relay (`access = "everyone"`) can serve as a parent relay.

With `[roles.coordinator.tls]` set, the relay uses that certificate and key, and it also runs QUIC address discovery on `quic_bind_address`. Without that setting it does not run QUIC address discovery. The code gives the HTTPS listener of the relay and its plain HTTP probe listener the same `http_bind_address`. The relay library says these need different ports, so a fixed port may fail with address in use. No test covers relay TLS.

**A relay that is down.** A node sends all its relay datagrams through one queue, and one task hands them to the task of each relay. A node that keeps dialing a peer whose relay is down (for example an offline peer that hosts its own relay) can fill the queue of that relay. The task of a down relay does not read its queue while it waits to reconnect. This wait can last about 30 seconds. While that queue is full, `iroh` holds back every other relay datagram of the node (seen in 0.97; the same code is in 1.4). Calls on other connections that use a relay path then stall, for up to about a minute, and the round-trip estimates of those paths grow. Connections on a direct path were not affected in our tests. The substrate has no mitigation yet. An operator should not let a node that is often offline be the only relay of its peers. Shutdown does not depend on this: see [Failure and Shutdown](#failure-and-shutdown).

The relay carries QUIC traffic that is already encrypted between the two peers. It does not read it. It still sees which endpoints talk, and the size and timing of the traffic.

A coordinator with `[roles.coordinator.iroh]` always runs the Syneroym endpoint that forwards streams ([Multi-Hop Relay](#multi-hop-relay-federated-coordinator)) and the HTTP `/v1/info` endpoint. The relay server and the Syneroym endpoint are separate parts. The relay server also runs, but only when `enable_relay = true`.

> **Envisioned.** Not built yet. Today a relay is a URL that an operator writes into the config of a substrate, or an entry in the coordinator list of its registry. No code gives a relay a `*.syneroym.net` name. Nothing runs a TURN server, nothing registers relays at a bootstrap server, and no substrate caches relay names. The design below is the target.

```mermaid
flowchart LR
    subgraph Relay["Relay Node (*.syneroym.net)"]
        HP[UDP Hole Punch Coordinator]
        DR[Iroh relay, encrypted, over TCP]
        TR[TURN Server for WebRTC]
    end

    BS[Bootstrap Server] -->|"register + refresh"| Relay
    BS -->|"Redirect to relay: <relaynodeid>.syneroym.net"| DR
    Peer1 <-->|"hole punch"| HP
    Peer2 <-->|"hole punch"| HP
    Peer1 <-->|"relay fallback"| DR
    Browser <-->|"WebRTC TURN"| TR
```

**Local DNS (Envisioned):** Each substrate caches relay hostname resolutions. This stops the Bootstrap server from getting too many lookups. There are many relay nodes, and their names change often.

### Multi-Hop Relay (Federated Coordinator)

The connection router (`crates/router`) handles next-hop forwarding in the function `relay_to_next_hop` in `route_handler/io.rs`. It is enabled only when the router runs in coordinator mode (`RouteHandlerInner::forwards` is true). In coordinator mode the handler has no local services, an empty mock endpoint registry, no sandbox, a freshly generated identity and its own embedded MQTT broker. When a substrate node does not host a requested service, it does not forward the stream. Instead, it refuses the stream with JSON-RPC error code `-32096` (`NotHostedHere`). The caller (an SDK client or a client gateway) catches this refusal, clears its cached route, queries the registry for the current host, and reconnects to retry the request. Coordinators are the only forwarders.

A substrate on a private network sets `parent_coordinator.iroh.url` to the relay of a coordinator on that network. Its Iroh endpoint uses that relay, and it publishes the Iroh id and the relay URL in its signed record. A caller that looks the record up in the registry dials the substrate through that relay. An Iroh relay exists so that callers can still reach a peer that accepts no inbound connection. No test in this repository blocks inbound traffic. A substrate that sets no `url` and has a `registry_url` picks an open relay from the coordinator list of its registry instead.

A coordinator is the entry point only when an SDK call names it, or when a caller dials the record of the coordinator itself. The coordinator reads the route preamble, resolves the target service in the registry and dials the next hop. The next hop is the target substrate, not another coordinator. The coordinator then copies bytes in both directions. A coordinator that has a parent uses the relay of that parent as its own relay. No code dials the parent on demand. The coordinator still accepts inbound streams, and it opens a new connection to each target substrate.

> **Envisioned.** Not built yet. A record that names a coordinator as the entry point of a private substrate, so that the registry sends callers there on its own. A record has no entry-point field today.

A stream is end-to-end encrypted between the caller and the serving substrate when the preamble asks for `enc=ecdh-p256`. The ephemeral public key for this handshake travels in the `epk` parameter, separate from the caller identity key in `pubkey`. The browser page asks for it on every WebSocket tunnel stream. On a WebRTC data channel the page removes the option, because DTLS protects that channel. The page trusts the coordinator that serves it: that coordinator also runs signalling and is the tunnel's first hop. The page does not check that the SDP answer comes from the target substrate, so a malicious coordinator could end DTLS itself, or change the page's code, and read the session. The end-to-end channel protects the page only against forwarders after that first coordinator. The Rust client (`SyneroymClient`) asks for it whenever dialing through a forwarder or coordinator. On indirect streams, identity fields (`pubkey`, `sig`, `ts`, `delegation`, `on_behalf`, `ucan`) are removed from the clear preamble and sent as one encrypted line inside the AES-256-GCM channel after the ECDH handshake completes and the host's signature is verified. A forwarding coordinator reads only the clear preamble to route the stream. It sees the target service id, interface, and `epk`. It does not see the caller's identity key, signature, or certificates. A relay or coordinator also sees that two endpoints exchanged traffic, and the size and timing of it.

The entities and the step-by-step message flow are in [Appendix: Multi-Hop Relay Walkthrough](#appendix-multi-hop-relay-walkthrough). The handshake is in [Appendix > 5. Data Transfer Characteristics](#5-data-transfer-characteristics).

### Browser Path (WebRTC and WebSocket Tunnel)

A browser cannot open an Iroh connection. The WebRTC coordinator (`crates/coordinator_webrtc`) gives it two paths to a service. The tunnel dials the substrate with the Iroh stream and endpoint code of the router. The data channel path ends in the router of the substrate. The code of the WebRTC coordinator never calls `relay_to_next_hop`, the forwarding function above. A substrate refuses a stream for a service it does not host with error code `-32096` (`NotHostedHere`).

```mermaid
flowchart LR
    BR([Browser page: bootstrap page, service worker, peer-proxy.js])
    CW([WebRTC coordinator])
    S([Substrate that hosts the service])
    REG([Community registry])

    BR <-->|"1. Signalling over WebSocket"| CW
    CW <-->|"1. Signalling over WebSocket"| S
    BR <-->|"2. WebRTC data channel, DTLS (preferred)"| S
    BR <-->|"3. WebSocket blind tunnel (fallback)"| CW
    CW -->|"3. Look up the service"| REG
    CW <-->|"3. Iroh stream"| S
```

- **Bootstrap page.** The coordinator serves a bootstrap page, a service worker (`sw.js`) and `peer-proxy.js` on its bootstrap port (`bootstrap_page_bind_address`). The service worker sends the page's requests to `peer-proxy.js`, which sends them to the service as streams.
- **WebRTC data channel (preferred).** `peer-proxy.js` registers at the signalling server (`/ws`, `signalling_bind_address`) and sends an SDP offer to the target substrate. The substrate registers there under its own id when `parent_coordinator.webrtc` is set. The signalling server only passes each message to the peer named in its `target` field; the page does not check who answers (see the trust note above). ICE uses STUN. Each request then gets its own data channel, which DTLS protects. On this path the page removes the `enc=ecdh-p256` option from the preamble.
- **WebSocket blind tunnel (fallback).** When no WebRTC connection is up or a data channel cannot be made, the page opens a WebSocket to `/__syneroym/tunnel` on the coordinator. The page then sends the preamble. The coordinator looks the service up in the registry, dials the hosting substrate over Iroh with its own endpoint, forwards the preamble and copies bytes in both directions. It does not parse them. The tunnel needs a configured registry: without `substrate.registry_url` it closes. On this path the page runs the `enc=ecdh-p256` handshake, so the coordinator cannot read the payload.

> **Envisioned.** Not built yet. A TURN relay for WebRTC. Only STUN is built. A default STUN server is set (see [Relay and Registry Configuration](#relay-and-registry-configuration)). The blind tunnel is the fallback when a direct WebRTC connection fails.

### Relay and Registry Configuration

A substrate gets its home relay from a fixed setting, or picks one from the coordinator list of its registry.

| Setting | Default | What it does |
|---|---|---|
| `[parent_coordinator.iroh] url` | `None` | The home relay URL of this substrate. Optional. When omitted and `substrate.registry_url` is set, the substrate picks a relay from that registry's coordinator list. When both are omitted, the substrate runs in degraded mode without a home relay. A value that is not an `http`/`https` URL with a host stops startup. `run --iroh-relay-url` sets it. |
| `[substrate] registry_url` | `None` | The community registry of this substrate. A substrate with no `parent_coordinator.iroh.url` and `iroh` in `communication_interfaces` also reads its coordinator list from it. A value that is not a valid `http`/`https` URL stops startup in that case. |
| `[roles.coordinator] access` | `"everyone"` | Access control for the relay: `"everyone"`, a list of Iroh endpoint IDs `[ "<id>", ... ]`, or passport forms (`"passport"`, table form `{ list = [...], passport = true }`). Passport forms require `[tls]`. Any other value stops startup. |
| `[parent_coordinator.webrtc] signaling_url` | `ws://localhost:7963/ws` | The signalling server where the substrate registers. |
| `[parent_coordinator.webrtc] stun_servers` | `["stun:stun.l.google.com:19302"]` | The STUN servers for WebRTC. The browser page has the same server written in `peer-proxy.js`. |
| `[substrate] communication_interfaces` | `["iroh", "webrtc"]` | The transports the router starts. |
| `[substrate] registry_url` | None. | The community registry of this node. |
| `[substrate] enable_bep0044_dht` | On | Also publish to and look up the Mainline DHT. |
| `[roles.coordinator.iroh] enable_relay` | `false` | Run an Iroh relay server. |
| `[roles.coordinator.iroh] http_bind_address` | `0.0.0.0:7964` | The relay address. |
| `[roles.coordinator.iroh] quic_bind_address` | `0.0.0.0:7965` | QUIC address discovery. It runs only when relay TLS is set. |
| `[roles.coordinator.iroh] info_http_bind_address` | None. The port of `http_bind_address` plus 10. | The `/v1/info` endpoint. |
| `[roles.coordinator.iroh] max_connections` | None (no cap) | A new Syneroym connection above the cap gets `ServiceUnavailable` and is closed. |
| `[roles.coordinator.iroh] max_relay_clients` | None (no cap) | Relay connections at which `/v1/info` reports `at_capacity`. Reported only; the relay still admits more clients. `0` stops startup. Setting `1` when using a restricted access form (or `access = "everyone"`) with no parent relay warns because the coordinator's own endpoint occupies that slot and keeps it at capacity. |
| `[roles.coordinator.iroh] community_registry_url`, `share_in_registry` | None, `false` | When both are set, the coordinator registers itself in that registry at startup, and again every hour (every minute after a failure), so its record does not expire. |
| `[roles.coordinator.webrtc] signalling_bind_address` | `0.0.0.0:7963` | The signalling server. |
| `[roles.coordinator.webrtc] bootstrap_page_bind_address` | `0.0.0.0:7962` | The bootstrap page and the blind tunnel. |
| `[roles.coordinator] tls` | none | The certificate and key of the relay. |
| `[roles.community_registry] http_bind_address` | `0.0.0.0:7961` | The HTTP community registry. |
| `[roles.community_registry] list_max_age_secs` | `86400` | How long clients may cache curated lists. |
| `[[roles.community_registry.coordinators]]` | None | Curated open coordinators (`transport`, `url`, `info_url`, `operator`). Checked at startup. Operators list only relays with `access = "everyone"`. |
| `[[roles.community_registry.mailboxes]]` | None | Curated open mailboxes (`service_id`, `operator`) for `mailbox = "auto"`. Checked at startup. Operators list only a node that runs `[roles.mailbox]` and whose `substrate.registry_url` is this registry. Never forwarded to the parent registry. |

The defaults in the table are the defaults of the config types. With no `--config`, `run` starts a development setup instead. In it, the dev profile sets `parent_coordinator.iroh.url = "http://localhost:7964"` explicitly, `parent_coordinator.webrtc` is present, and `registry_url` is `http://localhost:7961`. The Iroh and WebRTC coordinator roles are on, with `enable_relay = true`.

`GET /v1/info` on a coordinator returns its Iroh address and id, its relay URL and parent URL, and its `status`. The `status` is `at_capacity` when the relay has at least `max_relay_clients` open connections, and `healthy` otherwise. A coordinator with no relay server reports `healthy`. The field `relay.clients` reports the open relay connections. An endpoint that connects again counts twice until its old connection closes. The count includes the coordinator's own endpoint whenever that endpoint uses this relay (with no parent relay), as the coordinator's own endpoint is always admitted under every access form. The cap is reported, not enforced. The field `connections` reports the Syneroym connection count and its cap `max_connections`. When the coordinator registers itself, `registry` gives the DID it registers under and whether the last registration was accepted. This does not show records lost if the registry restarted in the meantime (resolvers must not use this field as a live presence check). The field `identity` reports `{ "did": "<host_did>", "controller_status": "verified" | "unverified" | "none" }` for the host substrate. It also returns the days until its TLS certificate expires, and whether its relay is on. That TLS information is about `[tls]`. The relay certificate is the separate setting `[roles.coordinator.tls]`. The port plan is in the [developer guide](developer-guide.md#3-port-reference-normalized-796x).

**Home relay registration endpoints.** The HTTP info server always registers two passport endpoints (`POST /v1/home-relay/challenge` and `POST /v1/home-relay/register`). When the coordinator accepts passports and runs on TLS (`[tls]`), they issue challenges and grant leases:
- `POST /v1/home-relay/challenge`: issues a random challenge for proof of possession. Challenges are kept in memory for 60 seconds (at most 1,000 active challenges).
- `POST /v1/home-relay/register`: accepts a child token and challenge signature, checks offline validity, verifies against revocation, and grants a lease in `relay_passports.db`. Revocation checking queries the host node's registry over HTTP first and falls back to Mainline DHT; if the lookup fails or times out within 15 seconds, the token is treated as not revoked. Bodies are limited to 16 KiB (`request_too_large` / HTTP 413).

Both endpoints share a rate limiter of 10 requests per minute per IP address (`rate_limited` / HTTP 429). Refusal responses return a JSON object with error code and description: `malformed`, `unknown_challenge`, `challenge_expired` (HTTP 400); `bad_signature`, `not_bound`, `untrusted_root`, `broken_chain`, `wrong_capability`, `expired`, `invalid_chain`, `denied`, `revoked`, `limit_reached`, `not_accepted` (HTTP 403); `internal` (HTTP 500). When the relay does not accept passports, when relay is disabled, or when TLS is not configured, both endpoints answer `not_accepted` (HTTP 403).

**Default relay.** There is no n0 preset fallback at run time. For a substrate, the endpoint always starts with an empty relay map, and the relay is added later. Only coordinators start with their relay in the map. The substrate sets its home relay at run time and publishes no record of its own until a relay is confirmed. It publishes again whenever its home relay changes. Boot does not wait for the endpoint to come online. The SDK client uses the relay URL from the record it dials, if that URL parses. With no relay URL in the record, it sets no relay.

**Substrate home relay passport.** When a substrate uses a fixed relay (`parent_coordinator.iroh.url`), it can authenticate with a restricted relay using an operator passport:
- **State storage:** Stored passports live on disk at `<storage.db_dir>/home_relay_passport.json`. The file holds the presented child token, the coordinator info URL, the target relay URL, and optional CA certificate PEM data. Registration status is kept in memory.
- **Register-before-connect order:** At startup, before the substrate inserts the home relay URL into its Iroh endpoint map or attempts to connect, the home relay passport agent completes registration over HTTPS with the coordinator's info server (`POST /v1/home-relay/challenge` and `POST /v1/home-relay/register`). This avoids Iroh reconnect backoff delays caused by connecting before admission is granted.
- **Renewal loop:** The agent runs in the background. It renews the lease when one third of the lease duration remains, retrying temporary failures with exponential backoff. If 7 days or less remain before passport expiry, it logs a warning. When access ends, the agent resets the gauge `substrate.home_relay.access_ends_at_secs` to 0.
- **Control plane methods:** The substrate exposes two methods on the `security` interface:
  - `security.home-relay-set`: validates the child token against the node key and host DID, verifies the chain, saves state to disk, and registers with the coordinator. Only the substrate owner may call this method. It is only supported when `parent_coordinator.iroh.url` is configured.
  - `security.home-relay-status`: reports the active status, URLs, passport ID, owner DID, expiry timestamps, last attempt time, and last error.

**Operator passport verbs.** Four more methods on the `security` interface act on the lease stores of the services that accept passports: `security.relay-passport-deny` and `security.relay-passport-leases` for the relay, and `security.mailbox-passport-deny` and `security.mailbox-passport-leases` for the mailbox. `deny` takes a passport id, ends its running leases and refuses it from now on, and answers how many leases ended. `leases` lists the running leases (`passport_id`, `owner_did`, `subject`, `lease_ends_at`, `registered_at`). They need `substrate/admin` and run in the process that owns the store. A node without that service answers `MethodNotFound`. The second use of the passport is `mailbox/use` on `substrate:<mailbox node did>/mailbox` (see "Service Mailbox"). Its child token names the member master DID, and the mailbox checks it at `register` with the transport's verified instance DID as the proof and the verified instance certificate as the signer binding.

**Home relay from the registry.** A substrate resolves its home relay from the coordinator list when it has no `parent_coordinator.iroh.url`, has `iroh` in `communication_interfaces`, and has a `substrate.registry_url`. A task does this in the background. Boot never waits for it. The task tries these steps in order:

1. The saved choice, when the saved list still lists it and its `info_url` answers `GET /v1/info` with an online relay and the status `healthy` or `at_capacity`.
2. The saved list, when it is not empty and not older than its `max_age_secs`. The task asks no registry.
3. The registry: `GET /coordinators?transport=iroh-relay`. A refused connection is tried up to 3 times (1 s and 2 s apart) until the registry has answered once, because the registry of the same node binds its port after the task starts. Other errors are not tried again.
4. The saved list at any age, when the registry does not answer.

To pick a new relay, the task ranks the entries with the substrate DID. It skips an entry whose `/v1/info` does not answer, has no online relay, or reports `at_capacity` or an unknown status. It uses the first relay that Iroh confirms. If a fresh list gives no working relay, the task asks the registry anyway. An empty list is saved but is never used.

The list and the choice are saved in `coordinators.json` in `storage.db_dir`, with the registry URL they came from. A file from another registry is ignored. The task keeps its choice while it works, also when a new list ranks another entry first. It probes `/v1/info` of the chosen coordinator every 60 seconds. The probe does not follow redirects and reads at most 64 KiB. When a new list has other details for the same relay (for example a new `info_url`), the task uses the new details. It picks again after 3 failed probes within 5 minutes, or when a refreshed list no longer has the relay. The health of the relay is read from `/v1/info`. Iroh 1.4 reports the state of the relay connection (`Endpoint::home_relay_status`), but the task does not use it yet. A listed relay that refuses this node (an `access` other than `"everyone"`) is confirmed and answers probes, so the node never leaves it. Operators must list only relays with `access = "everyone"`.

When no other relay works, the node stays on the relay it has and tries again after 5 seconds, with a delay that doubles up to 10 minutes. It does not make a new connection to a relay that its registry does not list, and it does not try a relay that failed to confirm again for one hour while the current relay works. With no relay at all, the node is in degraded mode: the relay map is empty, the log has a warning (at most one every 5 minutes), and the task asks again with the same growing delay. A list refresh is at least 10 seconds after the last one, also when a registry sends `max_age_secs = 0`.

> **Envisioned.** Not built yet. These settings are parsed and no code reads them: `parent_coordinator.webrtc.bootstrap_url`, `enable_signalling` (Iroh and WebRTC), the WebRTC `enable_relay`, `[roles.coordinator.transport_bridge]`, and `parent_coordinator.ble` and `parent_coordinator.lora`. The WebRTC signalling server and the bootstrap page start when `[roles.coordinator.webrtc]` exists, regardless of the value of `enable_signalling`.

The discovery side of this configuration is in [Registry first, DHT second](#registry-first-dht-second) and [Record freshness](#record-freshness).

### Bootstrap Server & DHT Fallback

Today a substrate finds its relay in its config or in the coordinator list of its registry, and a caller finds a node through the community registry first and the DHT second. A node publishes one `pkarr` signed packet under its own key, with its signed endpoint record: its Iroh id and its relay URL. A record with `is_private` set is not published to the DHT. A lookup asks the HTTP registry first. It asks the DHT when the registry has no answer, and then writes the DHT answer back to the registry. A registry answer that fails verification ends the lookup with no DHT fallback. A DHT lookup needs the full DID. The records are republished every hour. See [Registry first, DHT second](#registry-first-dht-second).

> **Envisioned.** Not built yet. The design below has no code. Today no bootstrap server assigns a relay. A registry serves a list of open coordinators and a substrate caches it, but no `syneroym-relays` record exists, and no community governance key exists.

**Decentralized Bootstrap Fallback**

The bootstrap server is an operational dependency. The design keeps the system working when the bootstrap server is unavailable:

1. The bootstrap server **mirrors its relay registry** as `pkarr` signed packets published to the BitTorrent DHT under a well-known namespace key (`syneroym-relays.<version>`)
2. Substrates **cache** the last-known relay list locally (TTL: 24 hours)
3. When the bootstrap server is unavailable, substrates use the cached list, then fall back to DHT lookup via `pkarr`
4. A community governance key signs the DHT namespace. Any sufficiently trusted community member can republish in an emergency

At startup a substrate registers at the bootstrap server. The server assigns it a home relay and a relay list. This replaces the fixed `parent_coordinator.iroh.url` setting.

```mermaid
flowchart TD
    BS[Bootstrap Server]
    DHT[BitTorrent DHT pkarr namespace]
    CACHE[Local Substrate Cache 24hr TTL]
    SUB[New Substrate]

    BS -->|"mirror relay registry every 15 min"| DHT
    BS -->|"normal response"| SUB
    SUB -->|"store locally"| CACHE

    BS -. unavailable .-> X[ ]
    CACHE -->|"fallback 1: cached list"| SUB
    DHT -->|"fallback 2: DHT lookup"| SUB

    style X fill:none,stroke:none
    style BS fill:#1F4E79,color:#fff
    style DHT fill:#2E75B6,color:#fff
    style CACHE fill:#548235,color:#fff
```

---

## Layer 2 — Substrate Runtime

*Reader: a developer who works on the substrate, or who deploys an app to it.*

Layer 2 is the program that runs on each node. It accepts connections and checks who the caller is. It runs the services the caller asks for, and it stores their data. This layer has ten parts: the internal architecture, packaging and backup, storage and write rules, and multi-host deployment. The other parts are the API surface, the client gateway and the auth service, failure and shutdown, upgrade and versioning, limits and budgets, and deployment profiles.

Terms used here: a **service** is the unit a caller addresses. It is a native Rust service, a WASM component, or a TCP service. A **guest** is a WASM component that runs in the sandbox. A **SynApp** is a set of services that are deployed together from one manifest. See [TERMINOLOGY.md](TERMINOLOGY.md) for the other project terms.

### Substrate Internal Architecture

The substrate is one binary, `syneroym-substrate` (crate `crates/substrate`). It runs on Tokio. The node config (`SubstrateConfig`) turns each **role** on or off. Cargo features decide which roles are compiled in. A node can run any subset of the roles.

```mermaid
flowchart TD
    subgraph SUBSTRATE["SYN-SUBSTRATE (Rust / Tokio)"]
        direction TB

        subgraph INGRESS["Ingress"]
            QUIC_EP[Iroh QUIC Endpoint]
            WRT[WebRTC Data Channel]
            GW[Client Gateway HTTP proxy]
        end

        subgraph ROUTING["Connection Router"]
            IDENT[Stream identity check]
            PIPE[Route pipeline: encryption, transport, adaptation, service]
        end

        subgraph CORE["Core Services"]
            KM[Keys: identity + delegation, KEK/DEK key store, supervisor key vault]
            ORCH[Control Plane: deploy and lifecycle]
            SUP[App Supervisor: desired state and reconcile]
            PROXY[Universal Proxy: service-to-service calls]
            MQTT[Embedded MQTT broker]
        end

        subgraph SANDBOX["Sandbox Environments"]
            WASM[Wasmtime WASM Component Runtime]
            OCI[Podman OCI Container Runtime]
        end

        subgraph STORAGE["Storage Layer"]
            SQLITE[Encrypted SQLite per service, one writer]
            QUEUE[Durable outbox SQLite]
            BLOB[Content-addressed Blob Store]
        end
    end

    QUIC_EP --> IDENT
    WRT --> IDENT
    IDENT --> PIPE
    PIPE -->|"native service"| CORE
    PIPE -->|"JSON-RPC to WASM"| WASM
    PIPE -->|"TCP proxy"| OCI
    CORE --> STORAGE
    WASM -->|"host capabilities, row-level policy (FDAE)"| STORAGE
    PROXY --> QUEUE

    style SUBSTRATE fill:#f0f4f8,stroke:#1F4E79
    style INGRESS fill:#D6E4F0,stroke:#2E75B6
    style ROUTING fill:#D6E4F0,stroke:#2E75B6
    style CORE fill:#D6E4F0,stroke:#2E75B6
    style SANDBOX fill:#E2EFDA,stroke:#548235
    style STORAGE fill:#FFF2CC,stroke:#BF9000
```

**Roles.** Set them in `SubstrateConfig.roles`.

| Role | What it does |
|---|---|
| `app_sandbox` | Runs WASM components with Wasmtime (crate `syneroym-sandbox-wasm`). |
| `podman_sandbox` | Runs OCI containers by calling the host's `podman` command (crate `syneroym-sandbox-podman`). |
| `client_gateway` | An HTTP proxy. It maps the `Host:` header to a service. It forwards the request to the node of that service as a stream. |
| `community_registry` | Service discovery. It stores signed endpoint records. |
| `coordinator` | Helps two peers find a channel to each other. It relays data when no direct path exists. It has an Iroh part and a WebRTC part. |
| `auth` | Login and session tokens for the client gateway. |
| `observability` | Metrics, health, logging and tracing. |
| `supervisor` | The App Supervisor. It holds the desired state and the master keys of the app instances it manages. It reconciles those instances against their desired state. |
| `roym` | Links the Roym services into the binary (Cargo feature `roym`). |
| `mailbox` | Holds sealed messages for sleeping or offline receivers (crate `syneroym-mailbox`). |

Three more parts run inside the substrate. The embedded MQTT broker (`rumqttd`, ADR-0010) backs the `syneroym:messaging` interface. The conversation host (crate `syneroym-conversation`) backs `syneroym:conversation`. The event bus (`syneroym_core::event_bus`, ADR-0027) holds an in-memory ring buffer of change events scoped strictly by app instance. The translation host backs `syneroym:translation` (ADR-0029). It has no engine in this version: it lists no target language and answers `unavailable` to every call. A later engine plugs in here.

**Ingress.** A node accepts streams on two transports: Iroh QUIC (ALPN `syneroym/0.1`) and WebRTC data channels. Each transport hands every stream it accepts to the connection router. A caller connects to a node. A WASM service never accepts connections itself, because the router dispatches each stream to it. Iroh is the peer-to-peer networking library from Layer 1. HTTP/1.1 requests travel inside these streams. The client gateway takes a local HTTP request and sends it to the target node as a stream. Browsers and the CLI send JSON-RPC 2.0 requests this way. The router also answers `GET /_syneroym/events` directly as a Server-Sent Events (SSE) feed for the authenticated owner of the app instance (ADR-0027).

WebSocket is an option for one app. The guest declares an HTTP route with `target = "websocket"`. The router upgrades the connection and hands each frame to the guest. The app defines the frames. They are not JSON-RPC.

**Routing.** Every stream starts with a route preamble: `<scheme>://<interface>|<service_id>[?enc=...]`. The router reads the preamble. On plain streams, it checks caller identity immediately. On encrypted streams (`enc=ecdh-p256`), it checks the requested interface before the handshake; then, after establishing the encrypted channel, it reads and validates the caller's identity line inside the decrypted stream. Then it plans a pipeline of four stages: encryption, transport, adaptation, and service. The service stage is one of three things: a native Rust service, a WASM component, or a TCP proxy to a container or another TCP service. The preamble grammar is in `crates/router/src/preamble.rs`.

**Access control.** There are three layers. No single component holds all of them.

1. **Stream identity.** The router builds the caller identity from the route preamble when the stream opens. A caller proves possession of its key by signing the destination, interface, and timestamp (`ts`) with its private key in the `sig` field. The router checks that the timestamp is within 15 minutes of the node clock, and verifies the signature against the key in `pubkey`. If `pubkey` is present and the signature is invalid or missing, or the timestamp is outside the window, the router immediately refuses the stream with JSON-RPC error code `-32097` (`Unauthenticated`). A caller can send a delegation certificate. The caller's master DID (the stable identity of a person or a service member) signs a certificate for a temporary key. When the preamble has a certificate, the router checks the signature, the validity window and the scope (`routing` or `service-instance`) of the certificate. It checks that the temporary key of the certificate is the key named in `pubkey`. It checks that the master has not revoked that temporary key. When the preamble has a key and no certificate, the router accepts that key as the caller's own master key after verifying the signature. When it has neither, the caller is anonymous. When a service forwards a call on behalf of a user, it carries an `on_behalf` proof with the user's signature. The destination uses that proof only to answer `resolve-relation` about the user. The service still reads and writes rows as itself (ADR-0016 Amendment 3). A caller can add a signed chain of capability tokens (ADR-0015) to gain more rights.
2. **Per-service admission.** A native service rejects a caller without a verified identity. A service can also admit or refuse each method. A WASM guest may admit anonymous callers. The ten Roym services use this to be local-only by default. Each of them answers the error code `-32013` on `invoke` to a caller that did not arrive through a local dispatch path. A local dispatch path is a call from another service of this node or from the node's own machinery. A guest learns this with the `caller` function of the `syneroym:invocation` interface, which answers `internal`, `verified` or `anonymous`. `status` stays open on every service, for the health probe. The `obligation` service has one table of five methods that a remote node may call, and every entry needs a verified caller: `obligation.demand`, `.split`, `.acknowledge`, `.holdings` and `.deliver`. None of them routes from `web`. The `exchange` service has one table of five methods that a remote node may call: `exchange.search` and `exchange.info` admit any caller, `exchange.publish` admits a caller with a verified identity, and `exchange.forward-want` and `exchange.forwarded-match` admit only a verified caller that is on the exchange's friend list. The `membership` service has `membership.info` and `membership.status` open to any caller and `membership.changes` listed `VerifiedOnly`: it admits a caller on the same node, or a verified caller whose DID is on the authority's reader list (the exchange's routing id), and answers `-32013` to any other caller. The `inbox` service has one wire method, `inbox.notify` (`VerifiedOnly` and mailbox-eligible), which admits only a verified caller on the node's allow-list or an internal sibling exchange. All other `exchange`, `membership` and `inbox` methods are local-only, including `credential.*`, `revocation.*`, `member.suspend`, `member.lift`, `exchange.shop-browse`, `exchange.browse-source`, `inbox.address` and `inbox.set-allowed`.
3. **Row-level policy.** FDAE (Federated Data-Aware Authorization Engine, ADR-0017) compiles a policy into the data-layer query. A caller sees only the rows and fields it may see.

**Node ownership.** A node has one owner, called the controller. The node and the controller both sign a `ControllerAgreement` that names the two DIDs. `roymctl substrate claim --controller <name>` makes it. It must run on the host of the node, because it reads the private key of the node. The controller must be a different identity from the node. By default the agreement is the file `agreement.json` in the data directory of the node, and the substrate reads it at start. The substrate checks the agreement only at start, including its optional expiry. Only an agreement with two valid signatures makes the controller the owner. The router then grants `substrate/admin` to the caller whose verified DID is the controller. This covers every node-wide ability, including deploy, undeploy and status, and the `security` interface (KEK injection). `[iam].admin_ucan_root` is only a fallback for a node with no verified agreement. A node with neither a verified agreement nor `admin_ucan_root` runs unowned: no caller holds a node-wide capability, so nobody can deploy to it. The setting `[iam].grant_resolve_to_node_did` (off by default) gives a caller whose DID is the node's own the ability `supervisor/resolve`, and nothing else. A client gateway or a coordinator on the same node uses it to resolve logical service names.

**Keys.** Three parts hold keys. There is no single key manager.

- `syneroym-identity` holds Ed25519 identities and delegation certificates.
- `syneroym-data-keystore` holds the key encryption key (KEK) of the node and the data encryption key (DEK) of each service.
- `syneroym-text-lang` holds the language tag type and the search key; used by `roym_core`, `conversation`, and `data_db` (for text fields). The search key is NFC, lower case, a Latin transliteration of Devanagari and Tamil letters (a fixed table per script), and a fixed set of Latin fold rules. Its `fts` module holds the FTS5 tokenizer options, the joined key and the match-expression builder that `data_db` and the chat store share.
- The App Supervisor key vault holds the master key of each managed app instance. The operator must back each key up with `export-master`. A supervisor that is rebuilt without these backups creates new master keys. The `supervisor` interface has 17 verbs. See [LFC-MGT](#lfc-mgt-synapp-lifecycle-management-design).

**Deploy and lifecycle.** Three parts share this work.

- The client side (`roymctl`, the SDK) compiles an app manifest into a deployment plan.
- The Control Plane service on each node deploys and removes services.
- The App Supervisor (ADR-0021) reconciles each managed app against its desired state.

**Sandboxes.**

- **Wasmtime** runs WASM components. Limits cover memory, fuel (CPU work) and wall-clock time. The fuel quota schema is in ADR-0005.
- **Podman** runs containers. The substrate calls the host's `podman` command (`podman run -d --network bridge`). Syneroym prefers rootless Podman, but the substrate does not check this. A container is rootless only when Podman on the host is set up that way. Run Podman rootless. See the [developer guide](developer-guide.md#developing-podman-services-locally).

**Not substrate components.** Discovery and matching, reputation and payments are app features. They are not parts of the substrate runtime. See [Layer 3](#layer-3--shared-substrate-utilities). Today Roym provides discovery (the `exchange` service) and payment records and signed receipts (the `transaction` service).

### SynApp Packaging & API Pipeline

A developer writes a WIT interface (WebAssembly Interface Types), generates Rust bindings, and builds a WASM component. A manifest names the components. `roymctl app deploy` sends the manifest to the substrate.

**Packaging**

```mermaid
flowchart LR
    WIT[WIT Interface Definition]
    WB[wit-bindgen Code Generator]
    RS[Rust SynApp Source]
    WASM_C[WASM Component .wasm]
    APP_SPEC[App Spec .toml manifest]
    SUB[Substrate Control Plane]
    JRPC[JSON-RPC 2.0 External API]

    WIT -->|generates bindings| WB
    WB --> RS
    RS -->|"cargo component build (wasm32-wasip2)"| WASM_C
    WASM_C --> APP_SPEC
    APP_SPEC -->|"roymctl app deploy"| SUB
    SUB -->|derives automatically| JRPC

    style WIT fill:#1F4E79,color:#fff
    style JRPC fill:#2E75B6,color:#fff
```

The substrate converts between JSON and WIT values at the component boundary. The conversion follows the WIT type of the target function. A developer does not write an API layer by hand.

**What a deploy call carries.** A deploy call can carry all that a service needs, so a client can deploy to a substrate that has nothing staged on its disk. The WASM bytes travel in the call. So do `custom_config`, the config `schema`, the FDAE policy and the files of a container volume. A document (`schema`, FDAE policy) is a `document-source`. It is either `inline` text in the call, or a `path` on the substrate host. In a manifest, a bare path is read by the client and sent inline. `{ remote_path = "..." }` names a file that the substrate host already holds. A container volume file must be `inline`. The Podman engine refuses a host `path` there, because the container could then read any file that the substrate can read. The engine mounts a volume that has files read-only ([ADR-0019](decisions/0019-deploy-time-artifact-delivery.md)).

**Backup and Restore**

Roym has an archive format. `roymctl roym backup create` writes one file. The file holds:

- The master identity of the person, encrypted.
- The data of eight Roym services: `profile`, `catalog`, `conversation`, `transaction`, `scheduling`, `exchange`, `obligation` and `membership`. Each service exports its own documents through its own interface. The archive does not hold the data of `inbox`: the stored match notifications and the mutes are lost in a restore.
- The evidence records that the person's exchange holds. They do not fit one export answer, so they are saved in signed parts of at most 512 KiB.

The command encrypts the data with AES-GCM under a random 32-byte recovery key. It shows the key once and never stores it. The archive header (version, subject DID, time) is authenticated. Each service bundle has a manifest that the person signs. Restore checks the signature.

Restore has two commands. `restore-identity` writes the master key file. `restore-data` replays the bundles into the running Roym services through the gateway. It is safe to run again after an interrupted restore. Restore accepts only archive version 1.

After a restore, the node has new addresses. The person can read old conversations, but they cannot continue. The test `a_quote_author_transaction_survives_an_encrypted_backup_and_restore` in `crates/substrate/tests/roym_restore_e2e.rs` covers backup and restore of a quote author's transaction.

`roymctl identity export` and `roymctl identity import` move one local identity as an encrypted file. For the full steps, see [Moving a Substrate to a New Machine](developer-guide.md#moving-a-substrate-to-a-new-machine).

> **Envisioned.** Not built yet. Only Roym has an archive format today. There is no `syneroym` binary and no generic app export.
>
> - **Generic app export.** One command exports any SynApp as a signed archive. The archive holds an SQLite snapshot, the blob store, the App Spec, and optionally the identity keypair. Import checks the signature and replays into a fresh SQLite instance. The archive moves to any substrate with a compatible version.
> - **Replicated backups.** A live copy of a service database, and periodic backups to an S3-compatible store, have no final design. [PLT-RED](#plt-red-service-redundancy) proposes shipping WAL frames over Iroh and promoting a secondary by hand. Litestream is another option.

### Storage & Write Arbitration

Structured data lives in one SQLite database per service (`state.db`). The database uses `rusqlite` with SQLCipher (ADR-0006). Encryption is on by default. Set `storage.encryption` to turn it off. Each service has its own data encryption key. The node's KEK wraps it. The KEK must be injected before an encrypted database can open.

Each database has one writer task. It takes every write from a queue and applies the writes one at a time. Reads use a pool of reader connections. One task does all writes, so the storage layer has nothing to merge.

The blob store is content-addressed. The key of a blob is the SHA-256 hash of its plaintext, so the same bytes are stored once. Blobs are encrypted at rest with AES-256-GCM in 256 KiB segments. A key derived from the service key encrypts them. An S3-compatible backend is an optional Cargo feature (`aws`, ADR-0009).

**Durable outbox.** A guest can queue a call to another service. The substrate saves the call in an SQLite outbox that belongs to the calling service. The outbox is a file next to the encrypted database of that service. A worker on the node retries the call with backoff. A call that can never succeed goes to a dead-letter table (ADR-0023). The receiver can fence a call that carries an idempotency key. The call then runs once, even if it is delivered more than once. The receiver refuses a call that has a key but no verified caller. If a callee answers `-32089` ("retry later", allowed only when it made no lasting change), the receiver's dedup fence keeps no outcome record and the outbox retries the call.

**Tracked calls.** A guest can queue a call with `syneroym:proxy/queued`'s `enqueue-tracked` and read its state, its receiver's mailbox and its deposit proofs with `queued-status`. The state is `pending`, `deposited`, `delivered`, `rejected` (with the code and whether the receipt is signed) or `given-up`. Two options change the send path: "deposit first" deposits at the receiver's mailbox without a direct attempt when its record names one, for the call's first deposit only; "retry until" keeps retrying a receiver that cannot be reached past the attempt budget, at the backoff ceiling, until a given time. The host keeps the status rows until 14 days after the call ends, at most 20,000 rows per service, and at most 16 deposit proofs per call. A plain `enqueue` keeps no status row.

**Node-local wake.** A service manifest can declare a `[services.<name>.wake]` block naming an interface, method, and trigger events or interval. The substrate's wake worker evaluates declared wakes once per second. Matching bus events or interval expiry invoke the declared guest method (ADR-0031).

**Removing a service.** Undeploy stops the service. It removes the component file, the endpoints, the messaging subscriptions, the asset blobs, the certificate file and the deploy records of the service. No code deletes the service database (`state.db`), its `dek_store` row or its `async.db` outbox. These stay on disk.

**Write rules.** The data layer does not decide who wins a race. It only puts the writes in order. It gives a service two ways to write. `put` replaces the whole payload of a record, so the last write wins. `create` writes rows only if none of their ids exists yet. It is the one write that is not last-write-wins, so a service uses it as a fence when two concurrent calls must not both succeed.

The rules that decide a winner belong to the services. The Roym services keep their rules in Layer 4: see [Booking State Machine](#booking-state-machine) for the agreement decision and the booking slot, and the paragraph "Listing and message rules" below it. The access control policy (FDAE) is a substrate rule. The policy is saved as one document per service. A new policy replaces the old one at once. A tighter policy must take effect immediately (ADR-0017).

> **Envisioned.** Not built yet. Today there is one database per service and no replica role.
>
> The replication design is open. The [PLT-RED](#plt-red-service-redundancy) proposal says a replica of a service database stays read-only until an operator promotes it. Then there is exactly one writer per service at a time. Litestream stays an option. WAL shipping needs the `state.db` of a service in WAL mode, and the data layer sets no WAL pragma on `state.db` today. A disconnected client (secondary device, mobile app, offline peer) is not a second writer. Its requests queue locally. They replay against the single writer on reconnect, guarded by idempotency keys. See [Multi-Device Sync](#multi-device-sync-and-sharded-deployment).

### Multi-Device Sync and Sharded Deployment

This section covers two needs. The first is apps that work across the devices of a participant. The second is one app that runs on several hosts.

**A) Multi-device sync (primary + secondary participant devices)**

> **Envisioned.** Not built yet. No secondary-device feature exists. The SDK client does not set an idempotency key on its requests. The durable outbox runs on the node, not on a device.
>
> - A secondary participant device is a client of the primary service. It is not a second writer to the database.
> - Requests made offline queue in the local outbox of the device ([PLT-ASY](#plt-asy-asynchronous-operations--scheduling)). Each request has an idempotency key.
> - On reconnection, the queued requests replay against the single writer.
> - Operational ownership stays deterministic because there is one writer. A merge step is not needed.

**B) One app on several hosts**

The operator keeps a **substrate inventory**: a list of substrates, each with an alias. A manifest names a substrate with `[placement]`. A manifest can set a default, and each service can override it. A deploy resolves every alias and connects to each substrate. Then it sends one deploy call for each service and substrate. The steps are in [Deploying a Multi-Substrate App](developer-guide.md#deploying-a-multi-substrate-app-roymctl-app-deploy).

`replicas = N` on a service makes the compiler produce N members. The topology mode becomes `Redundant`. A call without a routing key goes to the members in turn. A call with a routing key goes to one member, chosen by rendezvous hashing. Each member is a separate service with its own `service_id`, and so with its own database. The members do not share data. Because of this, the manifest check refuses `replicas` above 1 for a service that declares a config `schema`. This is the JSON Schema for the `custom_config` of the service. The check cannot see a service that uses the data layer without declaring a `schema`. Use `replicas` for stateless services.

Calls between services on different substrates use Iroh QUIC with JSON-RPC. The receiving node checks the identity of the caller when the stream opens. A call to a service that is down fails after the retry policy. A guest can queue a call in the durable outbox, so the substrate retries it later. Other services keep working.

Example placement: the Roym services (`crates/roym_core/app/roym.toml`) are `web`, `profile`, `conversation`, `catalog`, `transaction`, `scheduling`, `exchange`, `obligation`, `membership` and `inbox`. Each one can name a substrate.

> **Envisioned.** Not built yet. Today the operator chooses each placement by name. Nothing schedules services.
>
> - **Resource-class scheduling.** The orchestrator places each service by the resource class it declares (`cpu`, `memory`, `gpu`, locality tags). Today the only attribute in the inventory is the list of service types that a substrate can run.
> - **Sharded mode.** The resolver can choose a member by routing key (`Sharded`, with hash or entity-tag sub-strategies). A service spec has a `sharding_strategy` field, and the compiler copies it into the plan. But the compiler never produces `Sharded`, so the field does not turn sharding on.
> - **Queued dependents.** A dependent workflow moves to queued and retry mode by itself while a dependency is down. Today a guest queues a call by choice.

### Substrate API Surfaces

The substrate has one API surface: **JSON-RPC 2.0**. It serves WASM components (through the Universal Proxy), peer substrates (over Iroh QUIC), the CLI, browsers and third-party integrations. The substrate derives the surface from the WIT definitions. It converts each JSON value to the WIT type of the target function.

> **Envisioned.** Not built yet. Today every call converts between JSON and WIT values. The router reserves the `wrpc://` scheme and answers it with a typed *unsupported protocol* error.
>
> - **wRPC surface.** WASM components, peer substrates (over Iroh QUIC) and the CLI use wRPC, derived from the same WIT definitions. WIT types are kept end to end, with no JSON conversion.
> - **OpenRPC schema.** The JSON-RPC surface is documented as an OpenRPC schema.

### Client Gateway and Auth Service

The client gateway (role `client_gateway`) is the HTTP entry for browsers and tools. It opens a stream to the node of the target service and copies the bytes both ways. The gateway signs the destination, interface, and timestamp with its node key in the route preamble of every stream. When the target node does not host the service, it refuses the stream with `-32096` (`NotHostedHere`). The gateway catches this refusal, re-resolves the service endpoint from the registry, reconnects to the new node, and retries replayable requests. The gateway binds `127.0.0.1` on `http_port` and drops, at accept, any TCP peer that is not a loopback address, so only programs on the same machine can connect. A node owner can allow clients on other machines with the table `[roles.client_gateway.remote_access]`. It has one field, `bind_address`, an IP address (the port stays `http_port`). When the table is present the gateway binds that address, the `local` login below is off, and a client uses `delegated-key`. The gateway serves plain HTTP, so a remote Hub needs a TLS proxy in front of it (ADR-0028). Any program that forwards connections to the gateway, such as a TLS proxy or an SSH tunnel, needs remote access on, even with `bind_address = "127.0.0.1"`. Remote access cannot be used with `identity_mode = "fixed"`: startup fails. The identity mode below and the checks at the target node decide what a caller may do.

`identity_mode` under `[roles.client_gateway]` sets who the target node sees as the caller:

| Mode | Caller at the target node |
|---|---|
| `open` (default) | The node DID of the gateway. No certificate is attached. |
| `login` | The same as `open`. When `connection_auth_gate` is on, the gateway also answers `401` to a request that has no valid session, unless the request is for the auth service. |
| `fixed` | The master DID in the delegation certificate named by `fixed_delegation`. The gateway attaches that certificate to every stream. The gateway answers `GET /_syneroym/session/whoami` itself, with `fixed_identity_did`. A `local` login through the gateway is refused in this mode. Remote access cannot be combined with this mode. |

With remote access on, a request that has no session reaches its target with this node's DID as caller. This happens in `open` mode, and in `login` mode without `connection_auth_gate`. That DID has no owner rights: node administration needs the controller's DID, and Roym owner checks need the owner person. The effect is on other nodes: calls that the gateway sends to them use this node's identity and its per-caller quota, and a service that trusts the node DID accepts them. Startup logs a warning. A Hub node needs this setup, because a visitor without a login must be able to load the page and use the open methods. `login` with `connection_auth_gate = true` answers `401` to every request that has no session, including the Hub's page and script files, so it suits a node that serves only API clients (`roymctl`, scripts).

The auth service (role `auth`, ADR-0024) turns a login into a session token. It answers six paths under `/_syneroym/session/`: `challenge`, `login`, `methods`, `whoami`, `logout` and `refresh`. The `delegated-key` login works like this:

1. The client asks for a challenge and names its master DID. The service returns a one-time nonce and a text that names the node, the nonce and that master DID. The nonce lives for `nonce_ttl_secs`, by default 60 seconds. A client that does not name a master DID gets the nonce and the node DID only.
2. The client signs that text with its temporary key, or with its master key. It posts the signature, the nonce and a delegation certificate with the scope `session-auth`.
3. The service checks that the nonce is unused and not expired. It checks the certificate and its expiry. It resolves the master anchor and refuses a temporary key that the master has revoked. It checks the signature.
4. The service creates a session token. This is a short-lived capability token (UCAN), signed by the key of the auth service. Its lifetime is the shorter of `session_ttl_secs` (default 8 hours) and the remaining life of the certificate. Every token carries a random 128-bit `session_nonce` fact, so each login and each refresh gives a different token string, even in the same second. The service sets the cookie `syneroym_session` (`HttpOnly`, `SameSite=Lax`, and `Secure` when `secure_cookies` is on).

A second method, `local`, creates a token for a person key file that is in `person_identities_dir` on the node. The method is off when that setting is not set, and it is off when the gateway has remote access. It has no proof step: the service creates a token for any key file name in that directory. So it answers only a program on this machine: the gateway binds loopback, the service answers only a stream whose verified caller is the node's own DID (a stream from another node over Iroh is refused), and it refuses a request that carries an `Origin` header or one of `Forwarded`, `X-Forwarded-For`, `X-Real-IP` and `Via`. A header never allows a login. Every refusal because the request is not local (the five gate checks) names `delegated-key`. Use it only on a host you trust. `logout` puts the token on a list that the auth service keeps. The list is in memory only, so a restart clears it. The list holds at most 10,000 tokens, and when the list is full, a new logout is not recorded. The Roym Hub uses the `delegated-key` login with a key that it keeps in the browser.

The auth service allows cross-origin calls (CORS) from `localhost`, `127.0.0.1`, every `*.localhost` origin, and each entry in `allowed_origins`. An entry is an exact origin, or the form `<scheme>://*.<domain>[:<port>]`, which allows every host under that domain with the same scheme and port. A Hub host name carries hashes, so a remote node usually lists one pattern. The pattern lets any page that the gateway serves under that domain call the auth service, including other people's services. This is safe only while no client logs in with credentials (ADR-0028). A Hub on another domain also needs HTTPS and `secure_cookies = true`.

In the `open` and `login` modes the gateway passes the session cookie unchanged. The target router replaces the caller with the person in the token. The router does this only for an HTTP request whose stream comes from the node's own key, is signed by that key, and has no delegation certificate. Such a stream comes from the gateway of the same node. The router refuses a token that the auth service has logged out. It refuses every token when the node has no auth service.

### Failure and Shutdown

`RuntimeServices` runs all components at the same time in one `tokio::select!`. The components are the connection router, the community registry, the coordinator and the client gateway. They also include the health and metrics servers, the supervisor loop and the supervisor queue worker. The last ones are the proxy outbox worker, the conversation outbox worker, the wake worker, and the loop that warns about instance certificates near expiry. When any one of them finishes, with success or with an error, the whole substrate shuts down. A component that is not configured never finishes. The health and metrics servers log a bind error and then wait forever, so a failed bind does not stop the substrate.

The shutdown signal is Ctrl-C. The code installs no handler for SIGTERM.

Shutdown runs in this order:

1. The supervisor stops, and shutdown waits for its loop to end.
2. The queue worker, the proxy outbox worker, the conversation outbox worker and the wake worker are canceled, and their handles are dropped on purpose. Shutdown does not wait for them, because a delivery to an offline peer could block it forever. An item that was in flight comes back after the visibility timeout of its queue (ADR-0023).
3. The client gateway, the coordinator and the community registry shut down.
4. Observability data is flushed, and the connection router shuts down.

**Closing Iroh endpoints.** The coordinator, the connection router, the WebRTC bootstrap and every SDK client close their Iroh endpoint and wait at most 3 seconds for it (`ENDPOINT_CLOSE_LIMIT` in `crates/router/src/net_iroh/close.rs`). `Endpoint::close` alone returns only when every connection has ended its closing period. That period is three times the largest probe timeout of any path of the connection, and the timeout grows with the round-trip estimate of the path. A path with a bad estimate (the relay path of a busy host, a mobile link) makes the wait tens of seconds. On one host under load the wait was 14 s and 39 s. The peer already knows about the close, so the wait only serves to repeat the close message if it was lost. When the 3 seconds are over, the close goes on in a background task and the shutdown continues. The client gateway and the supervisor close their clients one after the other, so a node with many clients can wait up to 3 seconds for each.

### Upgrade and Versioning

A deploy of a WASM service calls the guest's `init()` when the service has no database yet. It calls `migrate()` when the service already has one. A hook runs only if the guest exports it, and a hook that fails makes the deploy fail. A deploy that is identical to the installed, running service (same caller) does nothing, so no hook runs. This holds only after the node has run a full deploy of that service since it started. The substrate takes no snapshot and does not roll back after a failed `migrate()`. A connection uses one fixed protocol identifier, the ALPN `syneroym/0.1`. Stored and signed formats carry their own version, and each refuses a version it does not know. These formats are the signed record envelope (`ENVELOPE_VERSION`), the identity backup (`IDENTITY_BACKUP_VERSION`), the Master Anchor payload (`master_anchor_v1`), and the Roym archive. The Envisioned snapshot, rollback and protocol negotiation are in [LFC-VER](#lfc-ver-versioning--migration-flow).

### Limits and Budgets

| Limit | Default | Where it is set |
|---|---|---|
| Open streams per service | 8 | `[streaming] max_concurrent_streams_per_service` |
| Time to read a route preamble, before the caller is checked | 5 seconds | Fixed in the router |
| Size of the route preamble line | 256 KiB | Fixed in the router |
| Time to resolve the master anchor of a caller | 5 seconds | Fixed in the router |
| Service-to-service call | 30 seconds | Default of the proxy. A request can set its own time. |
| Size of a call queued in the durable outbox | 256 KiB | Fixed in the router |
| Deposit proofs kept per tracked call | 16 | Fixed in the router |
| Status rows kept per service | 20,000 | Fixed in the router |
| Status rows of a tracked call kept after it ends | 14 days | Fixed in the router |
| One guest call, own time (time waiting in `call-all` is not counted, up to a cap) | 5 seconds | `[roles.app_sandbox] dispatch_epoch_timeout_secs` |
| Batched proxy calls per batch | 16 | `[roles.app_sandbox] call_all_max_calls` |
| Batched proxy call concurrency | 8 | `[roles.app_sandbox] call_all_max_concurrency` |
| Batched proxy default per-call time limit | 5000 ms (5 s) | `[roles.app_sandbox] call_all_default_call_timeout_ms` |
| Batched proxy maximum per-call time limit | 10000 ms (10 s) | `[roles.app_sandbox] call_all_max_call_timeout_ms` |
| Batched proxy total batch time limit | 15000 ms (15 s) | `[roles.app_sandbox] call_all_total_timeout_ms` |
| Batched proxy concurrent node waiters | 4 | `[roles.app_sandbox] call_all_max_waiting_guests` |
| Wait for peers to confirm the close of an Iroh endpoint at shutdown | 3 seconds | Fixed in the router (`ENDPOINT_CLOSE_LIMIT`) |
| One `init()` or `migrate()` hook | 30 seconds | `[roles.app_sandbox] lifecycle_hook_epoch_timeout_secs` |
| Replicas of one service | 16 | Checked when the manifest is validated |
| Scheduled services in one manifest | 16 | Checked when the manifest is validated |
| One scheduled run | 10 seconds. At most 30 seconds. | The `timeout_ms` of the schedule (in milliseconds) |
| SDK connect to one mechanism | 10 seconds | `SyneroymClient::with_connect_timeout` |

A schedule is a cron expression with five fields. The parser also accepts a leading seconds field and a trailing year field. The App Supervisor evaluates it in UTC. The benchmarks and the test report are in [performance-and-robustness-spec.md](performance-and-robustness-spec.md).

### Deployment Profiles

- **Cargo features.** The default build of `syneroym-substrate` has `community_registry`, `coordinator_all` (the Iroh and WebRTC coordinators), `client_gateway`, `auth`, `supervisor` and `mailbox`. The `minimal` feature set has `client_gateway` and `auth` only. Other features are `coordinator_iroh` and `coordinator_webrtc`. Each of these turns on the base feature `coordinator`. The feature `aws` is the S3-compatible blob backend. The feature `roym` links the Roym services in. `dual_build_fixture` is for tests and must not be in a release build. The router, the sandboxes, the data layer, the MQTT broker, the conversation host and observability are always compiled in. A role also needs its `[roles.*]` section in the config.
- **Profile name.** `profile` (and `run --profile`) is a name that the substrate writes to its log. The `profiles` table in the config is parsed and nothing reads it.
- **Docker image.** One image, built from the `Dockerfile` on `debian:bookworm-slim`, holds `syneroym-substrate` and `roymctl` (ADR-0004). The entry point is `syneroym-substrate` and the default command is `run`. The image exposes the ports 7964, 7965 (UDP), 7961 and 7960. A gateway bound to `127.0.0.1` cannot be reached through a container port mapping, so a container needs a config that sets `[roles.client_gateway.remote_access]`; `deploy/config.community.example.toml` is a complete example for the community node. `run` with no config is a development setup. The port plan is in the [developer guide](developer-guide.md#3-port-reference-normalized-796x).
- **TLS reload.** When `[tls]` has `reload_on_sigusr1 = true`, the HTTPS info server of the Iroh coordinator loads its certificate and key files again when it gets SIGUSR1. This works on Unix only.

---

## Layer 3 — Shared Substrate Utilities

Identity is a substrate utility. Discovery & Matching, Trust & Reputation, and Payments describe Roym features built on substrate primitives. Messaging combines the two: the substrate owns the conversation history and its delivery, and Roym decides which messages to accept.

### Identity

The system separates a persistent root identity from the short-lived keys that act every day. Two kinds of key are built:

1. **Master Key (DID):** A persistent `did:key` (Ed25519). It is the identity of a person or of a member service. A person's master key is a key file. The App Supervisor keeps the master keys of the members it manages in its encrypted service vault. An exported identity is encrypted under a recovery key. [Keys: Location, Use, Loss](#keys-location-use-loss) has the details. The master key signs delegation certificates, its master anchor, the endpoint records of its member services, and the capability tokens (UCAN) that it grants.
2. **Temporary Key (DID):** A short-lived `did:key` (Ed25519) that a master authorizes with a delegation certificate. The issuer chooses the lifetime. The default is 24 hours for `roymctl session delegate` and `roymctl identity certify-instance`, and 4 hours for an instance certificate that the App Supervisor mints. A temporary key is not the routing index in the DHT and publishes no DHT record. The record of a substrate is signed by the node key, which is also its Iroh key. The record of a member service is signed by the member's master key.

```mermaid
flowchart TD
    subgraph TIER_MASTER["Master Identity"]
        direction LR
        MASTER["Master Key (did:key)"]
        ANCHOR["Master Anchor (revoked_keys deny list)"]
        MASTER -->|Signs| ANCHOR
    end

    subgraph TIER_TEMP["Temporary Identity"]
        direction LR
        TEMP["Temporary Key (did:key)"]
        DEL_CERT["Delegation Certificate (scope + validity window)"]
        MASTER -->|Issues| DEL_CERT
        DEL_CERT -.->|Authorizes| TEMP
    end
```

> **Envisioned.** Not built yet. The master key is a plain key file or a vault entry. No code stores a key in an OS enclave, and no code handles a government identity or a zero-knowledge proof. See Method B below.

#### Cryptographic Delegation (Method A)
For standard operations, the Master Key issues a "Delegation Certificate" to a generated Temporary Key. The certificate holds the master DID, the temporary DID, an issue time, an expiry time, and one scope. The master signs these five fields (Ed25519, over canonical JSON). The scope says what the temporary key may do as the master:

- `routing`: route a stream under the master's identity, for example a device key.
- `service-instance`: a key that a substrate derives for a service instance. The member master certifies it, so the instance speaks as that member.
- `session-auth`: log in at the node auth service. The router does not accept it on a stream.
- `record-signing`: sign records under the master's DID (see [Signed Records](#signed-records)). The router does not accept it on a stream.

A verifier names the scopes that it accepts, so a certificate made for one purpose cannot be replayed for another.

When a stream opens, the router (`HandshakeVerifier::verify_preamble`) validates this chain:
1. Did the caller sign the request? The router verifies that the preamble carries a signature (`sig`) by the key in `pubkey` over the destination `service_id`, `interface`, and a timestamp (`ts`) within ±15 minutes of the node clock.
2. Did the Master Key authorize this Temporary Key? When the preamble carries a delegation certificate, the router checks the signature, the validity window, and the scope (`routing` or `service-instance`) of the certificate. It also checks that the temporary DID in the certificate is the DID of the key in the preamble.
3. Has the Master Key revoked this Temporary Key? The router resolves the master anchor (see below). It refuses the stream if the key is on the `revoked_keys` list, or if the anchor cannot be resolved within 5 seconds.

On plain streams, the router performs this check directly on the preamble. On encrypted streams (`enc=ecdh-p256`), unknown interface is checked and answered in plain text before the handshake (`SERVICE_NOT_FOUND_RPC_CODE`, `-32601`). After the end-to-end handshake completes, the router decrypts the identity line inside the channel and runs the same chain. When the preamble or identity line carries no certificate, the router accepts the key as the caller's own master key after verifying the signature. See [Encryption at Every Layer](#encryption-at-every-layer).

> **Envisioned.** Not built yet.
> - **Assurance credential.** The handshake optionally checks that the Master Key is bound to a verified government identity (Method B).

#### Zero-Knowledge Architecture (Method B)

> **Envisioned.** Not built yet. No code handles a government identity, a uniqueness anchor or a zero-knowledge proof.

A person may later attach an optional assurance credential to a master key, for example a government identity. No such credential is required, and none is the root of trust (`[FND-IDT]` in the [requirements](system-requirements-spec.md)). To prove the binding without revealing the DID or the uniqueness anchor, the substrate would use an **Optional ZK Runtime Plugin** (WASM-based). The plugin is an extension point and not a release requirement.
- It would accept the ID file, root signature, Master Key, and Temporary Key (as Public Input) into a proving scheme (for example, `anon-aadhaar`).
- Verifiers would check the output proof string against public parameters.

#### Signed Records
A signed record is a statement that one identity makes and that any node can check without asking the issuer. The substrate defines one envelope. It holds `envelope_version`, `version`, `record_type`, `issuer`, `subject`, `issued_at_secs`, an optional `expires_at_secs`, an optional `supersedes`, the `payload` (a JSON object), an optional `delegation` (a certificate, as JSON) and the `signature`. The record id is `rec_` followed by the z-base-32 SHA-256 digest of the canonical signed envelope. A correction is a new record that names the id of the record it corrects in `supersedes`. Nothing is edited.

Limits on a record: the `payload` is at most 64 KiB when canonicalized, nests at most 32 deep, and holds integers only (a price is in minor units). The `record_type` is 1 to 64 bytes of lowercase ASCII letters, digits, and `-`. The `subject` is at most 256 bytes. The substrate checks the shape of the record type and not its vocabulary. Roym fixes a table of the record types that it produces.

**Signing.** A guest component calls `sign-record` of the `syneroym:signing` interface with a draft. The host builds the envelope and signs it. The component cannot state its own issuer or its own times. No function of the interface returns key material, and no function signs bytes that the caller supplies. The key is the signing key that the node derives for the service. The component picks one of two principals:

- `service`: the issuer is the `did:key` of the signing key.
- `delegated`: the issuer is a master DID. The component supplies a `record-signing` certificate that this master made over the signing key of the service. The host checks the certificate on every call: it must certify the exact key about to sign, carry the scope `record-signing` and be valid now. When the caller arrived as a verified identity, the master of the certificate must be that caller. The envelope then carries the certificate.

An instance that may not sign, such as a read-only after-step instance, gets `permission-denied`.

**Verifying.** The host and the guest run the same code (`syneroym-signed-record`, which also builds for `wasm32-wasip2`). A guest can verify a record. It cannot sign with a key that the node holds. The verifier checks that the envelope version is understood and that the record follows the rules above. It checks that the issuer is the expected one, when the caller names one. It checks that the issue time is not more than 300 seconds ahead of the clock, that the record has not expired, and that the signature is valid. When the record carries a certificate, the verifier also checks three things. The master of the certificate must be the issuer. The scope of the certificate must be accepted (`record-signing` by default). The issue time of the record must lie inside the validity window of the certificate. It then checks the revocation source that the caller passes. The source names the master, so a key listed in another master's anchor has no effect on this record. (Live-key checks refuse a listed key at once; see Passive Revocation.) A record's signing key gets the time rule: a `retired` key counts for a record signed before its effective time, and a `compromised` key counts only with a countersign by another identity dated before that time. The result carries a revocation status. It is `Good` when the master's anchor lists the key and the record passed the rule, or when an anchor at most 24 hours old does not list it; `Unknown` when no anchor was read, or a stale anchor does not list it. `obligation` passes a revocation source for the issuer's and holder's master anchors; every other Roym service passes none, so its records show `Unknown`.

#### Identity Resolution & Revocation (The Master Anchor)
The **Master Key acts as the persistent anchor**. It publishes one signed record, the master anchor, as a standard `pkarr` record, so the BEP 44 signature mechanics stay unchanged. The anchor is a **deny list**: it names the temporary keys that the master has revoked. It does not list the active keys of the master. Records that give a route to a node or a service are separate endpoint records (see [Service Record](#service-record) and [Node Record](#node-record)). The key that a record's `service_id` names signs it: the node key for a substrate, and the member's master key for a member service.

**Master Anchor Payload Schema:**
The Master Key payload is stored in the `pkarr` TXT record as a JSON-encoded string:
```json
{
  "schema": "master_anchor_v1",
  "revoked_keys": [
    ["did:key:h...", 1765000000, 1765000000, "retired"],
    ["did:key:h...", 1765000000, 1760000000, "compromised"]
  ],
  "timestamp": 1690000000000000
}
```
Each `revoked_keys` entry is a 4-item array: the key, `revoked_at_secs` (when the master wrote the entry), `effective_from_secs` (the time the revocation starts counting, at or before `revoked_at_secs`) and the reason, `retired` or `compromised`. A reader takes the smaller of the two times, so an entry from another tool never makes a revocation start later than it was written.

The anchor is one small DNS packet. It holds at most 7 entries in the longest form (a `compromised` entry with 10-digit times and a 64-character hex key), with or without a 45-character `revoke_list_registry` link. A longer link reduces the count. Past that, `sign` refuses the anchor with a clear "no room" error before it publishes. A record verifier uses the entries of an anchor of any signed age, because a published revocation stays true. It treats "not listed" as known only for an anchor at most 24 hours old; an older anchor gives `Unknown` for a key it does not list, because a replay could hide a newer entry.

The `timestamp` is the time of the signed `pkarr` packet in microseconds. The payload may also carry an optional `revoke_list_registry` string. The code carries it forward on each republish and does not read it. The community registry keeps the anchor with the newest timestamp for each master. It refuses an older anchor.

**Secure Resolution Flow:**
1. **Registry Lookup:** A client asks the community registry first, and the DHT second, for a signed endpoint record by DID (see [Registry first, DHT second](#registry-first-dht-second)). An alias works only at the registry, because the DHT needs the full DID. A service record names the substrate in `substrate_id`. A logical service name inside an app is resolved by the App Supervisor, not by the registry.
2. **Routing Lookup:** The client looks up the substrate record of that `substrate_id`. The record holds the mechanisms for reaching the node: an Iroh address and relay URL, or a WebRTC peer.
3. **Revocation Check (at the receiver):** The node that receives a stream with a certificate resolves the anchor of the certificate's master. It asks the registry first and the DHT second. An anchor that the registry returns must carry the master's signature and be less than 24 hours old.

**Passive Revocation:**
The master adds a `RevokedKey` entry (key, time and reason) to `revoked_keys` and publishes a new anchor. A person does this with `roymctl identity revoke-key --master <name> --key <did:key> --reason <retired|compromised> --registry-url <url> [--effective-from <time>]`. The reason is required. A `compromised` key needs an explicit `--effective-from`: the earliest time it may have been misused. For a `retired` key the time defaults to now. The App Supervisor writes a `retired` entry, effective now, for the instance key of a member service that it manages (`roymctl supervisor revoke-instance`). `roymctl identity publish-anchor` reads the current anchor and keeps every entry.
- A key once listed stays in the list. A repeat `retired` with no explicit time is a no-op. A stricter repeat replaces the entry: `retired` to `compromised`, or the same reason with an earlier time. A weaker repeat is refused.
- The live-key readers (the router handshake, the auth service, the mailbox caller and pull, the mailbox poll, and the UCAN edge check) refuse a listed key at once, whatever its time and reason. The compromised key's certificate stays valid until it expires, but a receiver refuses it as soon as that receiver sees the new anchor.
- Only a record verifier uses the time and the reason. A record signed before the effective time stays valid. After a `compromised` entry, it stays valid only with a countersign by another identity, dated before that time.
- The check runs when a stream opens. Each new stream resolves the anchor again at the receiver.

**The anchor is a duty.** An anchor from the HTTP registry stops verifying 24 hours after it was signed. A master must republish it before then. The DHT fallback does not check the age of an anchor today. When a registry URL is configured and the vault is unlocked, the App Supervisor republishes the anchor of each master it manages. The default interval is 12 hours. A person's anchor is published with `roymctl identity publish-anchor`. The community registry keeps anchors in memory only, so after a registry restart it holds no anchor until the master publishes again. The router refuses a stream that carries a certificate of that master in two cases. In the first case, the registry returns an anchor that fails verification. In the second case, neither the registry nor the DHT returns an anchor. See [Keys: Location, Use, Loss](#keys-location-use-loss).

**Capability tokens.** A caller can also present a chain of UCAN capability tokens in the preamble ([ADR-0015](decisions/0015-ucan-capability-model.md)). The router verifies the chain, and for each edge it checks the anchor of the issuer for the audience key. An anchor that cannot be resolved counts as not revoked on this path.

**Master Key Compromise:**

> **Envisioned.** Not built yet. Today a master key is restored from an encrypted identity backup, and the registry compares only the timestamps of the anchors of one master. No flow replaces a compromised master key.

If the Master Key itself is compromised, the user would recover as `[FND-IDT]` describes: rotate the compromised delegates, publish a revocation and keep an auditable chain from the old master to the new one.
- A user who holds an optional assurance credential (Method B) could bind a *new* Master Key to the same credential with a modern timestamp/epoch. Because an attacker holds the digital `did:key` and not the physical identity, the attacker cannot produce a fresh proof.
- The Community Registry and network would then trust the Master Key that provides the most recent valid proof.
- **Orphaned DHT Records:** The attacker's compromised Master Key would still maintain its `pkarr` DHT record. This record becomes orphaned and irrelevant for this reason: the higher-level routing layers (for example, the Community Registry and peer contact lists) update their internal pointers. They then resolve the Logical Service/Identity to the *new* Master Key. The old DHT entry does not need to be deleted.

```mermaid
flowchart TD
    subgraph RESOLUTION["Secure Connection Resolution"]
        direction TB
        REG["Registry, then DHT: lookup by DID (an alias only at the registry)"]
        SVC_REC["Service record: names substrate_id"]
        SUB_REC["Substrate record: Iroh address and relay URL, or WebRTC peer"]

        REG --> SVC_REC --> SUB_REC
    end

    subgraph REVOCATION["Passive Revocation"]
        direction TB
        COMP{TempKey Compromised?}
        COMP -->|Yes| UPD["Master adds a RevokedKey entry (time and reason) and publishes a new anchor"]
        UPD --> FAIL[Receiver resolves the anchor and refuses the next stream with that TempKey]
    end

    subgraph DELEGATION["Capability Delegation"]
        ROOT["Root identity: substrate owner, service owner or person"] -->|"issue UCAN"| APP[Scoped capability token]
        AUTH["Node auth service"] -->|"issue after a delegated-key login"| CONSUMER_TOK[Short-lived session token]
        APP --> INVOKE[Invoke substrate APIs within granted scope]
        CONSUMER_TOK --> INVOKE
    end
```

### Discovery & Matching

**Relay Discovery:** BEP 0044 Mainline DHT (via `pkarr`) resolves endpoint records and master anchors. These are identity-to-route lookups and not catalog search. A lookup asks the HTTP community registry first, when one is configured. It falls back to the DHT when the registry has no answer, and then writes the answer back to the registry.

**Catalog Search (a Roym feature).** Matching offerings and wants is not a substrate component. It is the `exchange` service of Roym. A listing owner or wanter signs an `intent` record and publishes it to a SynOrg exchange that the owner chose. A SynOrg (Syneroym Organization) is a local group that runs an `exchange` service; see [Trust & Reputation](#trust--reputation). The exchange holds the listings published to it. It answers queries by category, area, text, and hard filters, and orders a text search by relevance (text score, distance, freshness). Its answer is a list of candidates and is never a verified answer. Today a listing owner publishes only the `intent` record to an exchange. An exchange can name up to 4 friend exchanges; it passes a search on to them and passes a want on to them (one hop, never further). An exchange keeps no storefront: it keeps the verified shop name that travels with each publish and adds that name to the offering's search text. A listing carries a required `lang` tag and optional author `translations` (up to 4).

**A catalogue is served by its owner's node.** `catalog` answers three read-only methods to other nodes, `shop.image`, `shop.resolve` and `shop.browse`, through a named admit table (`WIRE_REACHABLE`, with `admit::admit`); every other `catalog` method answers `-32013` off the node. The owner signs one `storefront` record: a shop name in any script, an about text, images, named collections of the owner's offerings, and up to 8 featured offerings. `shop.resolve` reads the current version of one active offering, or the current storefront, by a **record link** of the form `roym:<owner-did>/<record-type>/<record-id>`. `shop.browse` answers one page of the owner's current active offerings for a shared browse query: a category or 1 to 8 categories any-of with sub-categories, typed attribute filters, a price range in one currency (with an option to include unpriced offerings), an area (with an option to include remote offerings), stated-return terms (`in_return`), text, a sort and a cursor. The query may also name at most 32 offering ids (`intent_ids`), so one call reads one collection or the featured list. A shop stores browse columns (category tokens, attribute tokens and the price range) so the data layer narrows the read; an exchange stores the same columns on its search index, stores the thumbnail that `exchange.publish` brings (a JPEG of at most 32,768 bytes that hashes to `images[0].thumb_hash`) in `thumbnails`, and `exchange.search` serves it when asked. One pure evaluator makes the exact decision. A buyer's node checks one shop's page with the local `exchange.shop-browse` method, which calls that shop's `shop.browse` and runs the same evaluator over every result. The Hub draws the shop page, the offering page, the filter panel and the results list from those answers. The answer carries the signed offering, facets and a cursor, and is at most 768 KiB of JSON. An offering may link to another offering with a relation code (`related`, `accessory`, `alternative`, `part-of`) and, for another person, that person's `shop_address` as a hint. Every answer is checked by the caller: the signature, the issuer and the id. An offering's pictures live in the owner's blob store, which is content-addressed by the SHA-256 of the plaintext and encrypted at rest, and the signed record names each picture by hash, media type, width, height, size and thumbnail hash. A picture is stored only when it is a JPEG, PNG or WebP whose header walk finds no metadata outside a short allowed list (an EXIF or XMP block is refused, so a phone photo cannot publish a position). Every offering and the profile sign the routing id of the owner's `catalog`, its `shop_address`, so a buyer's node can read a shop with no exchange. A buyer's Hub reads another person's picture through its own node (`exchange.shop-call`), in parts, and shows it only when the joined bytes match the signed hash.

**Base Taxonomy and Structured Codes.** Roym ships a base taxonomy in `crates/roym_core/taxonomy/base.json`, checked by a test in `roym_core::taxonomy`. It defines standard category codes in two levels (groups and child categories), product units, payment methods, and category attributes. A listing or request record may carry any well-formed token of `[a-z0-9-]` (so groups can use own codes before they are merged into the base file). The same holds for `product.unit`, `payment.methods`, quote `terms.payment_methods`, payment acknowledgement `method`, and SynOrg settings `categories`. The type of an attribute value is checked at save only: `intent.set` on the owner's node checks each value of a known attribute against this build's taxonomy before it signs (`attribute-value`). Every verifier (an exchange, a searcher, `transaction`) checks the value's shape only, so a node still accepts an attribute or a choice that a newer taxonomy adds. A value of an unknown attribute is kept as it is.

The searcher's node asks each exchange that the person chose. It then checks every hit itself: the signature, the issue time, the expiry and the delegation window. Each hit also carries a revocation status. Today this status is always `unknown`, because no revocation source is given to the check. A hit that fails the check is kept apart from the others. A withdrawn membership is judged apart, by the membership status check (see [Trust & Reputation](#trust--reputation)). Each node that runs the `exchange` service keeps its own list of exchanges and chooses which of them to query. [Cross-Substrate Discovery Flow](#cross-substrate-discovery-flow) gives the full flow and the limits.

> **Envisioned.** Not built yet. A real revocation check on each listing hit. The verifier accepts a revocation source, but the node gives it none, so no hit is checked against a revocation list today.

**Matching and ranking today:** `exchange.search` and `shop.browse` apply the same hard filters in SQL and in the evaluator: category or categories any-of, typed attributes, price range (or quote-only), area overlap or remote, and what each side states it gives or accepts (`in_return`). An offering with a price and no `accepts` counts as taking currency; one with neither fails `in_return`. With `sort: relevance` and words, the exchange reads rows through the data layer's `query-ranked` read in FTS5 `bm25` order (best text score first), then adds distance and freshness: text 1000, distance 300, freshness 200 in whole days, with no reputation. The cursor is a position in that ranked set. With no words it keeps the first-200-by-id read, reports `truncated.results`, and the Hub and `roymctl` say more results exist. The searcher's node checks every hit against the query again (a hit that fails is refused with reason `fails-query`), merges the answers of exchanges round robin without comparing scores across them, so no one exchange fills the page. In the Hub, **For you** then orders only that one merged page on the person's own node with contacts, past counterparties, the Hub language and distance; the data stays on the node. `exchange.find-for-want` builds a browse query from one of the person's wants in one call, and `transaction.counterparties` supplies the past-counterparty DIDs. Every verified wire call to `exchange` counts in a per-caller slot of 600 an hour, shared with `obligation`'s slot code; over it the exchange answers `rate-limited`.

> **Envisioned.** Not built yet. Today a searcher asks the exchanges that it was given. No routing schema places a listing, no index has shards, and no hit carries a score or an ad boost. The design below is one option for later. It is not the plan. Tag-routed discovery ([P2P-DSC](#p2p-dsc-tag-routed-discovery-routing-mechanics)) is another option.

**Distributed matching (one option):** listing owners publish signed Publications (listings, intents, capabilities). Today only the `intent` record exists. Indexes are caches and are never the source of truth. Clients verify every result before trusting it. They check the signature, the timestamp and the expiry.

```mermaid
flowchart TD
    subgraph PUB["Publish"]
        P[Listing owner signs a Publication] --> PLACE[Rendezvous-hash onto routing descriptor]
    end

    subgraph LEAF["Leaf Index Shards"]
        L1[Shard: spatial cell + category]
    end

    subgraph MATCH["Query"]
        Q[Searcher match expression] --> RESOLVE[Resolve routing descriptor]
        RESOLVE --> L1
        L1 --> RANK[Rank: keyword + geo + ad-boost + recency]
        RANK --> VERIFY[Client verifies signature/expiry]
        VERIFY --> RESP[Response]
    end

    PLACE --> L1
```

**Placement:** a protocol-defined Routing Schema (spatial cell, category, ...) plus rendezvous hashing maps each Publication deterministically onto leaf index shards. Listing owners compute their own placement, so no coordinator is needed.

**Ranking:** transparent weighted formula (keyword relevance, geo proximity, ad-boost, recency). The weights are published open source. The ad-boost has a cap, and row 15 of the [Resolved Architecture TBD Items](#resolved-architecture-tbd-items) gives its value. There is no auction at first (row 17). This formula orders the answer to one query. Suggesting items with no query is a separate design: see [Recommendation Algorithm](#recommendation-algorithm).

**Reputation in ranking:** reputation is not a signal in this formula. We can evaluate it later, but ranking by reputation has downsides:

- **Starvation.** A new listing owner has no deals, so search shows them low. Then they get few or no deals, and they cannot build a reputation.
- **Concentration.** Listing owners at the top get more deals, so more reputation, so they stay at the top.
- **A central judge.** An exchange that ranks by reputation decides whom a searcher trusts. Today each reader decides that (see [Trust & Reputation](#trust--reputation)).
- **Fake deals.** A higher position is a reason to make deals between identities of one person.

An evaluation must show how it handles each of these.

**Smallest version of this option:** Publications, one or two routing dimensions (spatial + category), flat leaf-shard lookup, and client-side verification. This is enough for cross-cluster federation.

**Additive, later:** a hierarchical synopsis tree and query planner, composite routing descriptors, cross-shard ranking, and adaptive fan-out. The tree and the planner make sense only once the leaf-shard count makes fan-out expensive. None of these require reworking the Publication format or placement contract once the smallest version exists.

### Messaging

Messaging is a substrate capability (`syneroym:conversation`, host crate `syneroym-conversation`). The host owns the history of each conversation: the encrypted log, the outbox, delivery, ordering, search, deletion, and export ([ADR-0025](decisions/0025-conversation-capability-owns-history.md)). For each incoming message, the host asks the Roym `conversation` service to accept, hold or drop it. Each message carries its language tags inside the signed 1:1 payload or the sealed group entry, and the host checks them on send and on receipt.

```mermaid
flowchart TD
    subgraph MSG_TYPES["Message Types"]
        direction LR
        M1[1-to-1 Chat Olm: 3DH + Double Ratchet]
        M2[Group Chat owner-distributed epoch key]
        M3["Cards: signed records, e.g. a booking request"]
        M4["Collaborative editing (Envisioned)"]
    end

    subgraph E2E["1-to-1 E2E Encryption"]
        direction LR
        S[Sender] -->|"1. fetch receiver prekey bundle"| PEERSVC[Peer's conversation service]
        PEERSVC -->|"2. 3DH key agreement"| KA[Shared Secret]
        KA -->|"3. init Double Ratchet"| DR[Ratchet State]
        DR -->|"4. encrypt message"| ENV[Signed Envelope]
        ENV -->|"5. route via Iroh"| R_NODE[Relay / Direct]
        R_NODE -->|"6. deliver + decrypt"| REC[Receiver]
    end

    subgraph STORAGE_MSG["Message Storage"]
        CR["SQLite store: group entries append-only"]
        CR -->|"offline: outbox queue locally"| Q2[Durable outbox on the sender's node]
        Q2 -->|"on reconnect: replay & retry"| PEER[Peer substrate]
    end
```

> **Envisioned.** Not built yet. Message threads and collaborative editing (box M4). The conversation code has neither.

**Libraries:** `vodozemac` for the Olm protocol (a triple Diffie-Hellman key exchange, 3DH, and a Double Ratchet) in 1-to-1 chat. Group chat uses one AES-256-GCM key for each epoch, which the group owner makes and distributes, and Ed25519 signatures on every entry. No `libsignal-protocol-rust` and no `openmls` is used. ADR-0013 Amendment 1 replaced MLS with the owner-distributed key ([ADR-0013](decisions/0013-p2p-messaging-architecture.md)). The key agreement sits behind one interface, so the DAG, the ordering and the storage do not depend on it.

The sender gets the prekey bundle of the receiver with the `prekey-bundle` call to the conversation service of the peer. The peer limits each caller; the default is 20 requests per hour for one peer. A message that cannot be delivered stays in the outbox of the sender and shows `pending` while the peer is not reachable. It becomes `failed` when delivery is refused for good. An example is a peer that refuses it, or a sending service that has no valid instance certificate. The same happens when the delivery attempts run out, or after 30 days (`conversation_max_pending_age_secs`). If the peer has a mailbox, an unreachable peer does not leave the message `pending`: the sender deposits a sealed copy at the mailbox and the message shows `deposited` (see [Service Mailbox](#service-mailbox)). For a group message, `deposited` is a state of one member's copy. The group message stays `pending` until every member has settled. Delivery has four states: `pending`, `deposited`, `delivered`, and `failed`. Only `delivered` is a final success.

**Group chat controls:**
- Only the owner of a group changes its members, and it can hold at most 256 members by default.
- Each join and each removal starts a new epoch with a new random key. The owner sends the key to each member in a message of content type `application/vnd.syneroym.group-key+json`, inside the 1-to-1 encrypted session.
- A membership change is also a signed entry of kind `membership` in the group log. It carries the new epoch and a hash of the member list, so every member sees it.
- The owner also rekeys on a schedule. The default interval is 604 800 seconds (7 days), set by `conversation_group_rekey_secs`.
- The owner makes the key, so the owner can read the group. A removed member cannot read entries of later epochs.

**Safety rules (for messages):**
- First contact is answered per message. The Roym `conversation` service asks the `profile` service, which applies the limit of the recipient on first contacts from one sender. The default is 3 in 24 hours. The recipient can change the window (60 seconds to 30 days) and the count (0 to 1000), and 0 means no first contact at all.
- A message that is over the limit is dropped, and so is a message from a blocked sender. A message of a group that the person has not shown is held.
- The block list and the reports are kept by the `profile` service.
- The limit on listings that one publisher may send to an exchange has the same form. The default is 20 in 24 hours.

**Data lifecycle:**
- Deleting a message empties its body, keeps the row with a deletion time and removes it from the search index. The store sets `secure_delete`, and a later scrub step removes the deleted text from the database files.
- Deleting asks the other side to delete too. The request is a message of content type `application/vnd.roym.deletion-request+json`. A receiving store deletes its copy only when the request comes from the author of that message, in the same conversation. This is not cryptographic erasure. In a group, every member already holds the epoch key.
- A group keeps its encrypted log entries and its keys on the node.
- Search is full-text (SQLite FTS5) over accepted text messages that are not deleted. Two FTS5 tables hold the search keys of the message bodies: a trigram table (the key with spaces removed) for query words of 3 or more characters, and a word table with a prefix index for words of 1 or 2 characters. There is no `LIKE` scan. A Latin query finds a Devanagari or Tamil message, and the other way. The store rebuilds both tables when it opens a database whose key version differs from the current one.
- The history is exported and imported in pages, and the Roym backup archive carries it (see Backup and Restore in [Layer 2](#layer-2--substrate-runtime)).

### Trust & Reputation

**Principles.** The reputation design is not frozen. It will be frozen later. Only these principles are fixed today. Reputation is decentralized, reliable, and transparent. The owner controls what is shared. Reputation is a Roym feature, not a substrate component.

**Built today.** Roym computes no score or vouch. A rating exists only as one number that a party writes in its own opinion. These parts exist:

- **Signed receipts.** A booking has two receipts, the agreement receipt and the fulfilment receipt. Each party signs its own copy, and the two copies are separate records. [P2P-REP](#p2p-rep-satisfaction-signal-mechanics) says more.
- **SynOrg membership status.** The owner of a SynOrg signs three kinds of record about a member: a `membership-credential`, a `revocation` that withdraws a credential, and a `moderation-decision` (`member.suspend` and `member.lift`). The credential names the categories and the areas that it covers. It lasts at most two years. These are Roym records, not W3C Verifiable Credentials. An exchange returns a listing only when its publisher has a valid membership. A searcher's node judges the same evidence itself, against the authorities in its own trusted authorities list; a trusted authority is added by its issuer DID, and a second address for an issuer already trusted is refused until the old row is removed. A decision of the group reaches copies that other people hold only when they next check, and the Hub says so. The verbs that issue a credential or a revocation, or suspend or lift a member, are local only on `membership`. `membership.status` answers any caller, `membership.changes` is a feed for an exchange on the same node or on the authority's reader list, and `exchange.search` carries each page member's `memberships` pairs. The exchange keeps its own `status_cache` and `authority_state`, refreshed by `exchange.drive` (every 60 s and on the `membership.status`, `transaction.want-closed` and exchange.job events, after it sends want withdrawals and with time reserved for pending match jobs or notification sends) under a 3 s budget. The drive reads the own authority first, alone, then every authority on another node in one batch of at most 8 calls. A publish reads a missing or expired row with plain calls, never with that batch, so a dead authority cannot hold a publish past the guest's time limit. An authority that gave no good answer for a day is stale and admits nobody; `membership.import` records one bulk `membership.status` event with subject `"*"`.
- **Evidence and opinions at the home exchange.** See below.
- **Rate limits.** The limits on first contact and on publication are described in [Messaging](#messaging).
- **Block list.** A person keeps a local block list in the `profile` service.
- **Moving history.** The nearest to portable history is the Roym backup archive, with a signed manifest.

**Evidence at the home exchange.** A deal can name one exchange as its home exchange. After the deal formed, each party can publish an **evidence record** there about the other party. It holds both receipt halves and what the deal shows about each commitment, with no hidden field. The publisher can list the commitments that they did not receive. The subject can add a signed **response**, which it can replace but not withdraw. The publisher can add a **withdrawal** to its evidence record; the withdrawal stays visible.

The exchange checks each record before it stores it: the signatures, that it is the deal's home exchange, that the two people are the two parties, and that one of them has, or had in the last 5 years, a publication there. For each record it accepts, the exchange owner signs an **exchange receipt**, so the writer can show a record that later does not appear. The receipt is not part of the first answer: a node does not sign in its owner's name while it answers another person. The exchange stores the record, signs the receipt in its own timed work, and returns it when the writer sends the same record again. It stores one record for each deal and publisher, keeps a replaced version's id so that it cannot come back, and removes records after its retention time. The owner of the exchange can remove all records of one signer; the read then shows that they were removed.

**Sending.** The `transaction` service builds each record from the deal, with the same checks as the exchange, and names every record that it leaves out. The `exchange` service of the same node sends it to the home exchange and tries again while that exchange is busy or off. A send is accepted only with a checked receipt. The signed text of a record is kept only while it may still have to be sent, so no backup holds it.

**Opinions at the home exchange.** An **opinion** is a signed text of one party about the other, with a rating of 0, 1 or 2, or no rating. It carries both receipt halves. The exchange keeps it **sealed** until both parties wrote or the time of the party who did not write ended: none of its methods shows it to anyone. It is not encrypted, so the owner of the exchange can still read it in their own store. Then it is **revealed** to the two parties for 7 days or more, and after that it is **published**: `exchange.evidence` lists it to anyone. The subject can answer it with text, and the writer can take it back. A writer can change an opinion until publication, but cannot lower the rating after the reveal.

The time to write ends 365 days after the deal formed or reached the exchange. A **final proof**, a signed record that shows the complete progress report, makes it 14 days from the day the exchange received it. So that one party cannot keep the other from learning that the work ended, the node of a party watches its ended deals: it asks the home exchange where each deal stands (`exchange.opinion-state`, with a signed request), and signs a final proof when the other party wrote and its own party's time has no end yet. A deal with no home exchange keeps its opinion on the writer's node.

**Reading.** A node reads another exchange through its own `exchange` service (`exchange.read-evidence`). It checks every signed part itself and shows each one as checked, failed or not checked. What the exchange only states, such as totals and counterparty sets, is shown as its statement.

A first page can also ask the friend exchanges of that exchange, one hop. The read takes `hops: 1`; the exchange then asks its friends in one batch and adds one part for each friend, with the friend's address, the outcome, and what the friend itself holds. A friend keeps its part small (96 KiB) and marks it when it left something out. The reader's node checks each part against that friend, and all parts share the checks and the size of one read. A part has no next page: the person reads the friend directly. A forwarded search and a forwarded read share one permit, so at most 2 forwarded calls wait at once on a node. A read that asks another exchange makes one try, so a slow exchange gives `source-unreachable` and not an internal error.

Anyone can read the records about one person (`exchange.evidence`). The exchange gives no score and does not say that a record is true: a reader checks every signed part.

**In the Hub.** Before a person accepts a deal, the Hub says where opinions about it will be published and who runs that exchange. After the deal formed, the deal panel publishes how it ended, answers the other party's record and withdraws the person's own record. It shows where each send stands, the record of each party for that deal, and, page by page, every record that the home exchange holds about the other party. The exchange has no read by deal, so the Hub reads pages and checks them until it finds the record. Nothing is read before the person opens that part of the panel. Each line about a commitment names who signed it; the writer's progress report is shown as a report, and only where no signed record says the same. The same part writes, changes, takes back and answers opinions, shows where they stand (closed, open to the two parties, or published) and, on request, lists the published opinions about the other party. Before anything is signed it says who will read it. A closed deal says when the other party wrote, from the watch of that deal, so no exchange is asked.

**Asking contacts.** A person can ask their own contacts about another person, one level. The question is a signed card in the direct chat with each contact, and each contact gets its own question. It names the person only by a salted hash. The contact's node compares the hash with the other parties of its own formed deals, and nothing goes back unless the owner of that node chooses it. A contact can show a deal of their own with that person, and their own opinion about them. An opinion goes only when the home exchange published it, or when the deal has no home exchange. The asker's node checks every record before it shows it. It never passes on records of other people, and it computes no score.

**Showing your own record, and the view of a person.** A person can send a signed **shown deal** or **standing card** as a card in a direct chat. A shown deal holds both receipt halves and the newest progress record, and no quote and no disclosure. A standing card holds counts of the person's own formed deals and what they owe in earnest effort promises. The sender alone states these numbers. Both records name the chat, so a card from another chat is refused. That does not show that the sender is the signer. The receiver's `transaction` service checks each one, refuses a signer whom its contacts or an enquiry or quote of that chat show to be another person, and keeps a private copy for 90 days. The node compares when the card arrives, so the Hub compares again when it draws the chat, and says that another person signed the card when a later enquiry or quote has another signer. For every other sender the Hub names the signer and says that it cannot check the sender. The Hub's view of a person puts these, the answers of the reader's contacts and the records that exchanges hold in three columns, and computes its warnings and labels on the reader's node. No number covers more than one source. An exchange that the view reads can see that the reader looked up that person, so the view reads first only an exchange that the reader chose. That exchange also asks its friend exchanges, which can see that somebody looked up that person.

Who learns what: each contact learns that the person asked, and the contact who has a deal learns who it is about. A contact who sends an answer cannot take it back, and the asker can show it to others. The hash is weak protection, because a contact with changed software can test it against every DID that they know. Methods, limits and codes are in the [developer guide](developer-guide.md#contact-questions).

> **Envisioned.** Not built yet. No vouch, `ReputationRecord` or score exists. The design below is a candidate. The independent halves and the moving average in [P2P-REP](#p2p-rep-satisfaction-signal-mechanics) are another candidate. Neither is final. Of the five layers below, only layer 1 is built, and layers 3 and 5 are built in part (see SynOrg membership status above).

**Reputation:** Replaces global average ratings with network-gated trust signals and transactional proofs.

- **Network-Gated Ratings:** A listing owner's rating is only visible to searchers sharing a trust path in the vouch graph. This prevents rating inflation and fake reviews from strangers, reflecting real-world community trust. (Note: May present a cold-start challenge for searchers with small networks).
- **Transactional Proof:** Displays verified transaction counts and repeat counterparty rates instead of subjective ratings. Both parties must sign the transaction record, providing a strong, verifiable signal.

**Trust, vouching, credentials, reputation portability, and anti-gaming**

```mermaid
flowchart TD
    subgraph TRUST_LAYERS["Trust Layers"]
        L1["Layer 1: Cryptographic Identity
        Ed25519 signatures on all messages.
        Proves authenticity, not trustworthiness."]

        L2["Layer 2: Vouching
        Entities issue signed VouchRecord to others.
        Vouch weight decays with graph distance.
        Max effective depth: 3 hops."]

        L3["Layer 3: Verifiable Credentials
        W3C VC Data Model 2.0.
        Listing owner attaches signed VC to profile.
        Searcher configures trusted VC issuers."]

        L4["Layer 4: Transaction Reputation
        ReputationRecord signed by both parties.
        Anchored in DHT. Portable via identity key."]

        L5["Layer 5: Community Moderation
        Aggregators publish signed block/trust lists.
        Propagated to federation with decay weight."]

        L1 --> L2 --> L3 --> L4 --> L5
    end
```

**Vouching mechanics:**

```mermaid
flowchart LR
    A[Searcher A trusted anchor] -->|"vouch weight: 1.0"| B[Listing owner B]
    A -->|"vouch weight: 1.0"| C[Listing owner C]
    C -->|"vouch weight: 0.5 (1 hop decay)"| D[Listing owner D]
    D -->|"vouch weight: 0.25 (2 hop decay)"| E[Listing owner E]
    E -. "3 hop limit not propagated" .-> F[Listing owner F]

    style A fill:#1F4E79,color:#fff
    style F fill:#CCCCCC
```

**Vouch weight formula:** `effective_weight = base_weight × decay_factor^hop_count`  
Default `decay_factor = 0.5`. Max effective depth: 3 hops (weight < 0.125 beyond this is ignored).

**Sybil resistance mechanisms:**
1. **Stake requirement:** To issue a vouch with weight > 0.5, the issuer must have ≥ 5 completed transactions with positive reputation in their own history
2. **Rate limiting:** Max 10 new vouches issued per 30-day window per identity
3. **Reputation anchoring:** Reputation records require both-party signatures — a listing owner cannot self-generate fake transaction history
4. **Community moderation override:** Aggregator block lists can zero out reputation from known Sybil clusters

**Anti-gaming (discovery ranking):**
- Ad boost is capped, so organic signals always dominate (row 15 of the [Resolved Architecture TBD Items](#resolved-architecture-tbd-items) gives the cap)
- Keyword stuffing is reduced by TF-IDF scoring on index entries (raw keyword count is not used)
- Review bombing detection: reputation score uses a Bayesian average with a prior of 3.5/5.0 and minimum 5 reviews before score is published

**Reputation portability:** A listing owner migrating substrates republishes their `ReputationRecord` collection (each record is independently signed by both parties) to the DHT under their existing identity key. No loss of history.

### Payments

Payment handling is a Roym feature, not a substrate component. See [Flexible Payment Integration](#3-flexible-payment-integration) in Phase 6.

**Built today.** Payment is out of band by design. Roym does not process a payment or hold money. It does not check that money moved. It records what each side says. It checks only that a payment record uses the agreed amount, currency, and method, and it refuses a record that does not. The listing owner signs a `payment-request` record. Either party signs a `payment-acknowledgement` record that says a payment happened. The acknowledgement is the word of its issuer, and Roym does not see the money move. The Hub shows a notice that says so. The payee text of a card is a link only when it uses `http` or `https`. Any other scheme, such as a UPI link, shows as plain text. For obligations issued between participants, earnest effort promises (`[APP-ESC]`) are built and replace native system coins and bilateral mutual credit.

> **Envisioned.** Not built yet. No external payment gateway, `PaymentIntent` interface, or escrow code exists. The direction of the design below is to redirect to external payment flows (for example UPI deep links) and later to add integrated external gateways. No blockchain token, cryptocurrency, native ledger coin, or mutual credit ledger is planned.

**Payment rails direction**

```mermaid
flowchart TD
    subgraph PAY_ABSTRACT["Payment Abstraction Layer"]
        API["PaymentIntent API
        createIntent(amount, currency, method)
        confirmIntent(intent_id)
        refund(intent_id, amount)"]
    end

    subgraph ADAPTERS["Payment Adapters (pluggable)"]
        STRIPE[Stripe Connect Adapter]
        UPI[UPI Deep Link Adapter]
    end

    PAY_ABSTRACT --> ADAPTERS
```

Escrow and dispute-mediated fund custody are deferred; see [Decentralized Escrow & Dispute Resolution](#6-decentralized-escrow--dispute-resolution). Earnest effort promises handle bilateral credit-like obligations directly through signed records (`obligation` service) without a shared coin ledger or legal review gate.

---

## Layer 4 — SynApp Specifications

### SynApp 1: Roym
Roym is the SynApp built so far. A deal between two people is a chain of signed records that they exchange as cards over their conversation. The chain has three records: `enquiry` (the counterparty asks), `quote` (the quote author offers) and `agreement-receipt` (each side signs one half). A listing that carries deal terms can also be agreed as listed. The enquiry then carries a consent to one signed version of the offering, and either node builds the same quote terms from that version: the owner's node answers with a quote, or, for an `instant` offering, the counterparty's node accepts the matching quote with no person at the screen. It does so only when the quote names the exchange where the counterparty found the offering, if the enquiry recorded one. After that, an agreement exists on the quote author's node. Its status travels as `agreement-progress` cards. Payment and fulfilment add three more records: `payment-request`, `payment-acknowledgement`, and `fulfilment-receipt`. An extension adds `step` records, one for each work step that its manifest declares. If a giver's node cannot keep a reservation, the giver signs a `commitment-failure` record; an EEP issue or return sends an `eep` card in the same conversation. A question to a contact about a person, and each part of its answer, are `reputation-question` and `reputation-answer` cards in the direct chat with that contact (see [Trust & Reputation](#trust--reputation)). Chat also supports interactive widgets (such as polls) and widget answers; these travel as chat messages of dedicated content types (`application/vnd.roym.widget+json` and `application/vnd.roym.widget-answer+json`), not deal cards. A chat message carries a forward mode, and a `signed` message carries a checked `message-origin` that a receiver can verify; a person can forward a checked message into another chat, and a signed `intent`, `profile` or `quote` can be forwarded as the record itself, checked by the service that owns that record. Signed records (`profile`, `intent`, `enquiry`, `quote`) carry a required canonical `lang` tag and up to 4 author `translations`; `profile` carries `languages` (up to 8 preferred tags). The [Roym spec](roym-integrated-experience-spec.md) describes the product. [Phase 6](#phase-6-high-level-applications-synapps) lists the card types and what is not built.

#### Component Architecture

The manifest of Roym declares ten services: `web`, `profile`, `conversation`, `catalog`, `transaction`, `scheduling`, `exchange`, `obligation`, `membership`, and `inbox`. `membership` is the SynOrg's membership authority (settings, roster, credentials, revocations and membership-wide moderation decisions); it depends on no service and makes no outbound call. `catalog` depends on `profile` and `inbox`. `exchange` is the exchange side (settings with the required publishing policy, publications, browse/find, hides, trusted authorities, the client source list, match jobs, the notification queue and inbox allow-list pushes) and depends on `catalog`, `membership` and `inbox`. `inbox` is the notification inbox (allow-list, mutes, stored match notifications and the `inbox.match` event); it depends on no service and is deployed `public` with an optional mailbox, like `obligation`. `obligation` is deployed `public` with an optional mailbox, and it wakes every 60 seconds to send queued EEP records, release lapsed claims, sign pending reissues and refusals, and clean its limit counters. It also holds EEP transfer records: `eep-endorsement`, `eep-reissue-request` and `eep-reissue-refusal`, the holder-side transfer lock, the issuer-side reissue and refusal rows, the double-spend proof check, and the fork check for demand, split and acknowledgement calls. A public service that lists `mailbox_methods` with no mailbox is still accepted; `roymctl app deploy` warns, and the list has no effect without a mailbox.

| Service | What it does | Declared dependencies |
|---|---|---|
| `web` | Serves the Hub UI and `POST /rpc`. It forwards each method to the service that owns the method prefix. Every method that it forwards, except `profile.policy`, needs a session of the node owner. It answers `session.whoami`, `translation.targets` and `translation.translate` itself. `session.whoami` is answered without a session. The two translation methods need the node owner. | `conversation`, `profile`, `catalog`, `transaction`, `scheduling`, `exchange`, `obligation`, `membership`, `inbox` |
| `profile` | The person's own profile, contacts, block list, and reports. | none |
| `conversation` | One-to-one messages and private groups. It uses the conversation interface of the substrate for encryption, the outbox and delivery. | `profile` |
| `catalog` | The listing owner's listings. | `profile` |
| `transaction` | Enquiries, quotes, agreements (including `eep-issue`, `eep-return` and `eep-transfer` commitments; the transfer records themselves are held by `obligation`), progress, payments, fulfilments, event log derivation and statement exports. Agreement logic, settlement records, saved deal terms, and closing routines are code inside this service. A quote that names a slot, and each reservation of a slot, goes through the reserve hooks of the extension that the commitment names. For the scheduling extension that is the `scheduling` service; for an `eep-return` it is the `obligation` claim. An issue pass signs version 1 of an `eep-issue`; a resolve pass signs the close or reinstatement of an `eep-return`. A transfer pass runs around the tick: it takes the new holder's endorsement, sends the endorsement as the old holder, follows the issuer's answer into `endorsed`, `reissued` or `refused`, unlocks a dead lock and sends the answer card. A quote's transfer checks run on both sides, and `QuoteChecks` carries the receiver's `eep-transfer` check and its warnings. `statement.export` calls `obligation.statement-part` to fill the statement's EEP positions and events. Local `transaction.counterparties` lists distinct past counterparty DIDs for personal ranking and for contact questions. It also asks contacts about a person and answers their questions, and it sends, checks and keeps shown deals and standing cards; for the totals of a standing card it asks `obligation`. | `conversation`, `scheduling`, `obligation`, `catalog`, `exchange`, `profile` |
| `scheduling` | The scheduling extension's service. It holds the availability slots and the seat reservations. A reservation is a unique insert on the resource owner's own node, and no row of a seat is ever deleted. An unconfirmed reservation lapses after 15 minutes, when another booking needs its seat. It holds a signed backup bundle of its own. | none |
| `exchange` | The exchange side of a SynOrg: publishing policy and settings, published offerings and wants, search index, hard filters and relevance, hides, withdrawal marks, the membership status cache and drive, match jobs and the notification queue, the per-caller `wire_slots` counters, and on every installation that node's own list of exchanges, trusted authorities, `published_to` rows, search runs and held memberships. It sends withdrawn want versions from `published_to` before its feed reads, pushes the inbox allow-list, matches new offerings and wants from its job queue, sends queued `inbox.notify` calls, and supports `transaction`'s sibling read of `exchange.published-to` for `home_exchange`. It reads its own membership authority through sibling calls to `membership.status` and `membership.changes`, and an authority on another node through calls to that node. Local `exchange.find-for-want` reads one of the person's wants and runs the shared find. | `catalog`, `membership`, `inbox` |
| `inbox` | The notification inbox. It receives `inbox.notify` from an exchange on the node's allow-list or an internal sibling, verifies the owner issuer and matched intent, applies expiry, mutes and the daily limit, stores at most 500 notifications for 30 days, records one `inbox.match` event, and answers `inbox.list`, `.mark-seen`, `.mute`, `.unmute` and `.mutes` to the owner. `inbox.address` and `.set-allowed` are sibling only. It holds no keys and calls no service. | none |
| `membership` | The SynOrg's membership authority: authority settings, roster, signed credentials, revocations and membership-wide suspension/lift decisions, `membership.info`/`.status`/`.changes`, and its own backup bundle. It depends on no service and makes no outbound call. | none |
| `obligation` | Keeps issued and held earnest effort promises (`eep` and `eep-acknowledgement` records), verifies against revocations, handles a wire demand (the holder's signed request to redeem one version against the issuer's offering), a wire split, a wire holdings request, wire acknowledgements and deliveries, and answers coded declines for a known holder. It splits one live version into 2 to 16 parts inside the policy limits, sends them back through `obligation.deliver`, and lets a holder ask again for the latest live versions it holds. After a known restore it catches an issuer up from a newer version a holder carries, and it records a fork when two issuer-signed versions share one `(eep_id, version)`. It keeps the holder's demand rows and the issuer's received-demand rows, signs a decline and a split into its own outbox, and runs `evidence.verify` so a third party can check a kept deposit proof. It maintains per-issuer holding limits (`limit.*`), computes the issuer's stated outstanding totals (`obligation.outstanding`), keeps the derived `eep_log` (`eeplog.*`), and serves `obligation.statement-part` to `transaction`. Its local reads and actions are `demand.send`, `.get`, `.list`, `.decline`, `.answered`, `split.request`, `holdings.request`, `limit.set`, `.list`, `.check`, `obligation.outstanding`, `eeplog.list`, `.rebuild`, `eep.get`, `.list`, `.verify`, `.fork-proof`, `.double-spend-proof`, `evidence.verify`, `.export`, `.import`, `obligation.transfer-check`, `.transfer-lock`, `.transfer-unlock`, `.endorse`, `.take`, `.transfer-state`, and `transfer.ask-again`. The wire method `obligation.reissue` verifies a request and stores its facts; the drive signs the next version or a refusal. The holder keeps the endorsement in `held` rows `lock:`, `lockuse:`, `lockfree:`, `lockanswer:`, `take:` and `ask:`; the issuer keeps `pendreissue:`, `refusal:`, `refsig:`, `late:`, `done:` and `answer:` rows in `eeps`. It owns the claim rounds of a returned version (local `claim`, `claim-confirm`, `claim-release`, `held-check` and `resolve-return`), and runs a 60-second drive that also releases lapsed claims, signs pending wire answers, and cleans up finished outbox pairs and aged demand, coded-decline, and holdings-request rows. Deployed `public` with an optional mailbox. | `catalog` |

A call to the `invoke` export of a service that does not come from inside the installation is answered with error `-32013`, except for thirteen `exchange` methods, three `membership` methods, three `catalog` methods, six `obligation` methods, and `inbox.notify`. `inbox.notify` admits only a verified caller on the node's allow-list (or a same-node internal call). `exchange.search`, `exchange.info` and `exchange.evidence` accept any caller. `exchange.publish`, `.publish-evidence`, `.write-opinion`, `.report-final`, `.opinion-state`, `.respond`, `.withdraw` and `.counterparty-sets` accept a caller whose identity the router verified. `exchange.forward-want` and `exchange.forwarded-match` accept only a verified caller that is on the exchange's friend list, and a refusal of them is an error, so the sender's queue reads it as rejected. `membership.info` and `membership.status` accept any caller; `membership.changes` is listed `VerifiedOnly` and admits a same-node caller (`Caller::Internal`) or a verified caller on the authority's reader list, and refuses any other caller with `-32013` before parsing its params. These wire methods ignore unknown fields, so a newer node can call an older one. `catalog` answers only its three `shop.*` reads to another node (`shop.image`, `shop.resolve` and `shop.browse`); every other `catalog` method answers `-32013` off the node. `obligation` admits `obligation.demand`, `.split`, `.acknowledge`, `.holdings`, `.deliver` and `.reissue` from verified callers only (`-32013` otherwise). `inbox` admits `inbox.notify` from a verified allow-listed exchange or a same-node sibling (`-32013` otherwise). So `transaction` cannot be called by another node. The `status` export stays open on every service, so health checks work. Two nodes talk through the conversation transport of the substrate (which carries deal cards), the thirteen `exchange` methods, `membership`'s public status/info reads, the three `shop.*` reads, `obligation`'s six wire methods, and `inbox.notify` (directly or through a mailbox). Inside the installation, `web` checks the session before it forwards a call. Every verified wire call to `exchange` takes a per-caller slot of 600 an hour before any work, except a passed-on search and a passed-on read of evidence. Each of these two has its own limit of 60 a minute for one caller. An over-limit call is `-32602` with message `rate-limited` and no `data`. Anonymous and same-node calls take no slot. `exchange.find-for-want` and `transaction.counterparties` are local methods, not wire methods.

`transaction` keeps its state in `enquiries`, `enquiry_history`, `quotes`, `quote_history`, `eep_history`, `agreements`, `cards`, `card_claims`, `sync_state`, `ledger`, `agreement_progress`, `payments`, `fulfilments`, `steps`, `disclosures`, `event_log`, `event_log_state`, `deal_defaults`, `drive_state`, `drive_pending` and `as_listed`. The `eep_history` rows hold the envelope of every `eep` card the node filed, which an import uses to verify the card. Agreement events live in its `event_log`; `statement.export` reads it.

For an EEP transfer, the old holder signs an `eep-endorsement`, the new holder signs an `eep-reissue-request` and sends it to the issuer's `obligation` service (directly or through its mailbox); the issuer's drive signs the next version or a refusal, and the answer goes to both reply addresses. A partial transfer closes the old version and signs two parts. The issuer keeps the request in a `pendreissue:` row, one answer per endorsement in `answer:`, a version refusal in `refusal:` and its signed record in `refsig:`. A fork seen in a demand, split request or acknowledgement is recorded; a demand or split gets a signed `version-unknown` decline and a reissue request gets a `version-unknown` refusal. After a restore, a holder asks its issuers for the live versions stored before the backup, one open request per issuer, at most one an hour, 64 versions at a time.

A deal carries a transfer as an `eep-transfer` commitment. The quote names the whole version the old holder has, its issuer, its face value and any refusals the old holder knows. The old holder's node locks the version when it signs and endorses after any commitment named in `after` settles; the new holder's node takes the endorsement and asks the issuer. The writer moves the commitment to `endorsed` when the endorsement counts, then to `reissued` on the issuer's new version or to `refused` on a signed refusal with an allowed reason. A transfer can end `cancelled` with `awaited-not-settled` or `transfer-not-done`, and `ended-unconfirmed` with `not-endorsed` or `no-answer-seen`. A confirm of a transfer makes no call, so a transfer never makes a `commitment-failure`. Its track end is 37 days after the agreement or after the latest named `after` end. The ledger keeps `eep-transfer:`, `transfer-card:` and `transfer-late:` rows, and a backup validates them. An `eep-endorsement` or `eep-reissue-refusal` card imported from a backup is marked `verified: false` with `transfer-card-from-backup`. The Hub has the `eep-transfer` line in the quote form, the quote card check before Accept, the issuer view, the wallet's Give to someone entry, the state lines and the `transfer.ask-again` button in its own lazy chunk.

Every Roym service has a method table in its `api.rs`; `web` lists its own three methods (`session.whoami`, `translation.targets`, `translation.translate`) and forwards every other method, with its `params` unchanged, to the service that owns it. Each method table maps RPC method names to typed input and output structs in Rust. Admission and caller permission checks run first, before the method input is parsed. If the caller is not admitted, the service refuses the call immediately (for example with `-32013` for off-node callers). Once admitted, the parameters are parsed against the method's input struct. A missing field, an invalid type, or an unknown field (on local-only methods) answers with JSON-RPC error code `-32602` and points to the offending field in `data.field`.

```mermaid
flowchart TD
    subgraph BROWSER["Browser"]
        HUB[Hub web UI]
    end

    subgraph OWN_NODE["Person's own substrate: the Roym SynApp"]
        GW[Client gateway]
        WEB[web]
        PROFILE[profile]
        CONV[conversation]
        CATALOG[catalog]
        TXN[transaction]
        SCHED[scheduling]
        DIR[exchange]
        OBLIGATION[obligation]
        MEMBERSHIP[membership]
        INBOX[inbox]

        subgraph SUBSTRATE["Substrate"]
            MSG[Conversation host: encryption, outbox, delivery]
            AC[Access control]
            STORE[SQLite database per service]
        end
    end

    PEER["Other person's substrate: the same ten services"]
    SYNORG["SynOrg's substrate: exchange and membership services"]

    HUB -->|"JSON-RPC 2.0, HTTP POST /rpc"| GW
    GW --> WEB
    WEB -->|"forwards by method prefix"| PROFILE & CONV & CATALOG & TXN & SCHED & DIR & OBLIGATION & MEMBERSHIP & INBOX
    CONV -->|"depends on"| PROFILE
    CATALOG -->|"depends on"| PROFILE & INBOX
    TXN -->|"depends on"| CONV
    TXN -->|"reserve hooks"| SCHED
    TXN -->|"depends on"| OBLIGATION & CATALOG & DIR & PROFILE
    OBLIGATION -->|"depends on"| CATALOG
    DIR -->|"depends on"| CATALOG & INBOX
    DIR -->|"sibling status/changes"| MEMBERSHIP
    CONV --> MSG
    MSG -->|"end-to-end encrypted messages that carry cards"| PEER
    OBLIGATION <-->|"verified wire methods (mailbox optional)"| PEER
    DIR -->|"exchange.search, .info, .publish, .evidence, .counterparty-sets, .publish-evidence, .write-opinion, .report-final, .opinion-state, .respond, .withdraw; membership.info, .status, .changes"| SYNORG
    DIR <-->|"friend exchanges: .search, .evidence, .forward-want, .forwarded-match"| SYNORG
    DIR -->|"inbox.notify (mailbox optional)"| PEER

    style BROWSER fill:#D6E4F0,stroke:#2E75B6
    style OWN_NODE fill:#E2EFDA,stroke:#548235
```

The Hub calls its own node only. It never calls the quote author's node.

> **Envisioned.** Not built yet. A DRM content server (an OCI service for protected media), push notifications, and payment adapters for external gateways. Roym declares no OCI service. Today a card reaches the other person as a message in the conversation, and Roym has no push code and no payment gateway code. Also Envisioned: wRPC and WebSocket links from the Hub, which uses HTTP today. See [Payments](#payments) and [Trust & Reputation](#trust--reputation).

#### Cards

A card is a signed record sent as a message with content type `application/vnd.roym.card+json`. A card carries the signed envelope and, for quotes and settlement records, the RFC 9901 disclosures of its hidden fields. The receiving node verifies the envelope and the disclosures, and stores the plain form in the card row. Cards are filed by the node's background wake driver (`transaction.drive`, ADR-0031) or when the Hub calls `transaction.sync` on opening a conversation.

| Card | Signed by | Meaning |
|---|---|---|
| `enquiry` | the counterparty | The counterparty asks for a service. It carries a description, a required `lang` tag, optional author `translations`, and may name a listing, category codes (from the base taxonomy or custom codes), an area, and a time window. |
| `quote` | the quote author | An offer. It carries visible currency, expiry, home exchange and category (the top-level taxonomy code of the offering or want of the deal, set by the node), and commitments with their id, giver, kinds, extension (checked against the registry, or marked not checked when this node does not know it), and dependencies (`after`), alongside digests (`_sd`) concealing listing id, scope, cancellation and refund terms, dispute path, and commitment description, values, details, location, window, payee, methods, tax, fees, and `eep` (issue or return terms for EEP commitments, otherwise null). It may name one slot of the listing. The card carries the disclosures revealing the concealed values. It has an expiry. |
| `agreement-receipt` | each party signs one half | Each side signs the quote's wire terms (including the visible home exchange and category, and the `_sd` digests) and says which text it read: `viewed_lang` (a language tag) and `viewed_via_mt` (true when that text was a machine translation). These two fields are outside the terms, so the two halves may differ in them. A deal exists when both halves exist. |
| `agreement-progress` | the quote author's service | A snapshot of the agreement and its commitments. The counterparty's node accepts it only when the signer is the one that signed the quote. |
| `payment-request` | the quote author | The quote author asks to be paid. It names the agreement and commitment, with an optional note concealed under `_sd` and revealed via card disclosures. |
| `payment-acknowledgement` | either party | A statement about a payment made outside Roym, with method, reference and optional settlement note concealed under `_sd` and revealed via card disclosures. |
| `fulfilment-receipt` | either party | A statement that the work is done, with an optional settlement note concealed under `_sd` and revealed via card disclosures. |
| `step` | either party, as the manifest allows | One work step of an extension for one commitment of a formed agreement, for example that the giver started the work. It names the agreement, the commitment, the extension and the step type. Its `data` is concealed under `_sd` and revealed via card disclosures. It changes no deal state. A node that does not know the extension files it as not checked. |
| `deal-decline` | the party who declines | The counterparty declines a quote or withdraws its own enquiry; the quote author declines an enquiry. It carries an optional decline note and ends the deal or enquiry. |
| `commitment-failure` | the hold owner | The giver of a seat reservation or the receiver (issuer) of an `eep-return` records that a hold could not be kept (`reservation-lost` or `eep-claimed`), moving the commitment to `failed`. |
| `eep` | the EEP issuer | One signed version of an earnest effort promise (`issued` for an `eep-issue`, `returned` or `reinstated` for an `eep-return`, `transferred` or `split` for a reissue). Every version names `home_exchange`, copied along a chain. |
| `eep-endorsement` | the old holder | The holder's statement that one version is now held by another person for an agreement and commitment, with an end time and the refusals of earlier endorsements. The issuer alone changes the holder by a reissue. |
| `eep-reissue-request` | the new holder, or the old holder after 7 days | A request to the issuer naming one version, one endorsement and the reply address for the answer. |
| `eep-reissue-refusal` | the EEP issuer | A signed refusal of a reissue, with the reason and, for `double-spend` or `eep-claimed`, the endorsement or version that answered it. |

A party can show a deal to a third person as a presentation: the quote or the receipt halves, and optionally the progress snapshot, settlement records, `commitment-failure` records and `step` records, with the hidden fields it chooses to reveal. The checker ties each record to the deal and to the party that may sign it. The data of a `step` stays hidden.

The expiry of a quote is set by the quote author. It must be from 5 minutes to 90 days. An enquiry has no expiry. A counterparty can decline a quote or withdraw its enquiry with `deal.decline`; a quote author can decline an enquiry.

A card sent to an offline peer via the conversation layer must fit within the sealed mailbox limit (64 KiB sealed, bounded by `MAILBOX_CARD_BODY_BYTES = 13 KiB`). Cards larger than this wait in the sender's outbox and deliver directly when both nodes are online.

#### Agreement State Machine

Roym has no single order record. A deal is the record chain above, and the agreement that follows it. The quote author's node is the only writer of the agreement progress. Every other node reads the signed snapshots of that writer. Each snapshot has a number `seq` that counts up from 1. A snapshot is written with the create fence of the data layer, so two writers of the same `seq` cannot both win. The writer retries a lost write up to three times.

The agreement opens on the quote author's node once the counterparty has accepted. When the counterparty's `agreement-receipt` card is filed there and the quote has not expired, the node does three things on its own. It claims a seat or a decision. It countersigns the agreement. It publishes the first snapshot. This happens automatically when the background wake driver runs on the quote author's node (ADR-0031), or when `transaction.sync` runs, for example when the quote author opens the conversation in the Hub. The quote author can also accept by hand with `agreement.accept`. A quote that names a slot is agreed by the acceptance of the counterparty. The quote author cannot accept such a quote before the counterparty.

```mermaid
stateDiagram-v2
    state "agreed" as Agreed

    [*] --> Agreed : seat and decision claimed
    [*] --> not_formed : quote expired or no seat free

    Agreed --> closed : every commitment final
    Agreed --> cancelled : quote author cancels, all commitments open

    closed --> [*]
    cancelled --> [*]
    not_formed --> [*]
```

The four agreement states are `agreed`, `closed`, `cancelled`, and `not-formed`. The last three are final. An agreement opens as `agreed`, or as `not-formed` when no seat is free or the quote expired. The deal itself also reports `quoted`, `accepted`, `declined` and `expired` before or instead of those, as `transaction.thread`'s `deal_state` does.

**Roym extensions.** A commitment may name a Roym extension, and then carries `details`: a block of typed data that the extension defines. Each extension is one JSON manifest in `crates/roym_core/extensions/`. The manifest lists the commitment kinds that may name the extension, its hooks, its `details` schemas and its step types. The manifests that ship with a build form a fixed registry. The registry is compiled into `roym_core`, and the Hub imports the same files, so a node and its Hub agree on which extensions are known. There is no run-time install. One set of checks reads the registry for every commitment: the deal terms, the check of a quote with hidden fields, and the presentation checker. A node that knows the extension checks `details` against its schema. A node that does not know it still checks the shape, and marks the commitment as not checked. The node that writes a quote refuses an extension it does not know. A node that receives such a quote files it. A receiver may accept it. The giver of that part may not accept it, because its node must run the extension's steps. A listing names its extension by id and version, or none for the plain enquiry flow. A party records a step of the extension with `step.add`. The step is a signed `step` card, kept once for each commitment, step type and role, and it never changes a deal state.

**Commitment tracks.** Each agreed quote binds bilateral commitments (`Commitment`). Each commitment progresses through its own state machine: `promised`, `payment-requested`, `claimed`, `fulfilled`, `acknowledged`, `issued`, `closed`, `reinstated`, `endorsed`, `reissued`, `refused`, `ended-unconfirmed`, `failed`, and `cancelled`. The final states are `acknowledged`, `fulfilled`, `issued`, `closed`, `reinstated`, `reissued`, `refused`, `ended-unconfirmed`, `failed`, and `cancelled`.

| Commitment kind | Who claims | Who confirms |
|---|---|---|
| Currency | The giver says they paid (`payment-acknowledgement`), reaching `claimed`. | The receiver confirms they received the payment (`payment-acknowledgement`), reaching `acknowledged`. |
| Goods / Service | The giver says the work is done (`fulfilment-receipt`), reaching `claimed`. | The receiver confirms the work is done (`fulfilment-receipt`), reaching `fulfilled`. |
| `eep-issue` | The giver, the EEP issuer, makes version 1 in its own obligation service. The version moves the track to `issued`. | The holder receives the `eep` card. |
| `eep-return` | The giver returns an EEP version. The receiver, the EEP issuer, holds it with a claim. | The receiver (the issuer) signs the closing or reinstated version, reaching `closed` or `reinstated`. |
| `eep-transfer` | The old holder endorses the version after its `after` commitments settle. The old holder's node makes no call for a confirm, so it never signs a `commitment-failure`. | The new holder takes the endorsement and asks the issuer. The issuer's reissue moves the track to `reissued`; a signed refusal with an allowed reason moves it to `refused`. |

Money moves outside Roym. Roym records what each side says and cannot confirm that a payment happened. The quote says whether payment is due before or after the work. That term only decides what the Hub suggests next. It never blocks a step.

The rules of the agreement:

- **Against interest.** A statement that goes against the interest of the person who signs it moves the track to final (`acknowledged` or `fulfilled`) at once: the quote author's payment half, and the counterparty's fulfilment half. A statement in favor of the signer only makes the track `claimed`. A track that is final does not change again. A repeated statement changes nothing.
- **Closed.** The agreement reaches `closed` once every commitment reaches a final state (`acknowledged`, `fulfilled`, `issued`, `closed`, `reinstated`, `ended-unconfirmed`, `failed`, or `cancelled`). `agreement.close` signs one settlement half per listed commitment; it skips the EEP kinds, which settle through `obligation`.
- **Track window.** Each track stays open for 30 days after the later of the commitment's schedule window and the agreement time. With no schedule window, it is 30 days after the agreement opens. After that, a track that is `promised`, `payment-requested`, or `claimed` becomes `ended-unconfirmed` (recording `claimed: true` if the giver claimed, `claimed: false` otherwise). An `eep-return` waits for the issuer's other given commitments, then for a 7-day resolution window; the issuer's own tick adds 7 more days when the writer stops.
- **Cancel.** Only the quote author can cancel, with `agreement.cancel` and a reason. It is possible only while all commitments are open (`promised` or `payment-requested`). A counterparty asks in the conversation. A cancel frees claimed seats and holds. It is refused with `eep-return-to-counterparty` when the counterparty receives an `eep-return` and gives no commitment other than `eep-return` commitments, because it would close the EEP at once. It is refused with `eep-transfer-started` when the counterparty gives an `eep-transfer` whose `after` is empty or settled. A payment that waits in `after` for an ended transfer is cancelled with `transfer-not-done`; a transfer whose `after` ended not settled is cancelled with `awaited-not-settled`.

**Holds and claims.** A hold is a reservation or a claim. Slots live in the `scheduling` service, not in `catalog`. Each giver's `transaction` reserves through the reserve hook of its own extension service, on its own node, when it signs. The writer confirms its own reservation inside its decision. When every seat is taken, the writer's decision ends `not-formed` with `slot-taken`. When the slot no longer exists or has no seats, the reason is `slot-unavailable`. A refused confirm gives a signed `commitment-failure`, and the writer marks that commitment `failed`. The signed `agreement-progress` snapshot writes the reason if not formed. For an `eep-return`, the receiver (the EEP issuer) owns the hold: it calls `obligation.claim` when it signs, `.claim-confirm` on a formed agreement, and `.claim-release` when the deal ends. The claim rounds live in the `obligation` service, in the same `eeps` collection as the versions, under their own unique rows; an `open_claims` index collection tracks unconfirmed claims so `obligation.drive` does not scan `eeps`. A resolve pass in `transaction`, after the issue pass, signs v+1 through `obligation.resolve-return` when every commitment the issuer gives is final, sends it as an `eep` card and writes `eep-resolved:` last.

**Listing and message rules.** The catalog saves the whole listing with `put`, so the last write wins for the listing. Each version is also kept in a history collection. The listing owner owns the catalog. A message log is append-only. An entry that is already stored is ignored. Messages are immutable once sent.

> **Envisioned.** Not built yet. A dispute workflow, a refund and a cancel by the counterparty. Today the cancellation terms, the refund terms, and the dispute path are text in the agreed terms, and the Roym `exchange` settings carry a dispute path as text. A rule that the quote author wins a cancel from the counterparty at the same instant needs a counterparty cancel first. That rule would say: a quote author action beats a same-instant counterparty action, and otherwise the first request wins, because the quote author has operational authority over their service. Today the nearest rule is the agreement decision.

#### Counterparty Transaction Flow

The searcher's node does the search. It talks to the SynOrg exchanges that the person chose, and to the listing owner's node only through the conversation, which carries the cards.

```mermaid
sequenceDiagram
    actor Counterparty
    participant CN as Counterparty's node
    participant DIR as SynOrg exchange
    participant PN as Quote author's node
    actor QuoteAuthor as Quote author

    Counterparty->>CN: search for a service
    CN->>DIR: exchange.search
    DIR-->>CN: hits with signed listings
    CN->>CN: verify each listing, merge hits
    CN-->>Counterparty: verified hits, each with its signed listing

    Counterparty->>CN: enquiry.set
    CN->>PN: enquiry card over the conversation
    QuoteAuthor->>PN: quote.set with terms, expiry and optional slot
    PN->>CN: quote card
    Counterparty->>CN: agreement.accept
    CN->>PN: agreement-receipt card, counterparty half
    PN->>PN: claim seat or decision, form agreement
    PN->>CN: agreement-progress card, agreed
    PN->>PN: countersign
    PN->>CN: agreement-receipt card, quote author half

    Note over CN,PN: Payment happens outside Roym
    QuoteAuthor->>PN: payment.request, optional
    PN->>CN: payment-request card
    Counterparty->>CN: payment.acknowledge, the giver's claim
    CN->>PN: payment-acknowledgement card
    QuoteAuthor->>PN: payment.acknowledge, receipt confirmed
    PN->>CN: payment-acknowledgement card and agreement-progress card

    QuoteAuthor->>PN: fulfilment.sign, the giver's claim
    PN->>CN: fulfilment-receipt card
    Counterparty->>CN: fulfilment.sign, work confirmed
    CN->>PN: fulfilment-receipt card
    PN->>CN: agreement-progress card, closed
```

Notes on the flow:

- **Search.** The hit carries the signed listing, so the searcher needs no call to the listing owner's catalog. `catalog` refuses a caller from another node. The searcher's node verifies the listing itself. See [Cross-Substrate Discovery Flow](#cross-substrate-discovery-flow).
- **Enquiry and quote.** `enquiry.set` signs the enquiry and sends it in one step. The quote author's node files the card when it runs `transaction.sync`, and the quote author answers with `quote.set`.
- **Agreement.** The counterparty accepts the quote with `agreement.accept`, which takes what the person read (`viewed_lang`, `viewed_via_mt`; without them the original is meant). The quote author's node decides the agreement and countersigns, and its automatic countersignature says the original was read. If the slot is full, it does not countersign, and the agreement is `not-formed`.
- **Notices.** Each node shows the card in the conversation. No push notification is sent.
- **Payment.** The quote author may send a `payment-request`. The counterparty pays outside Roym. Either party then records a `payment-acknowledgement`. The Hub shows a notice that Roym does not see the money move.
- **Fulfilment.** The commitment is complete when the claim and confirmation halves are both filed. The counterparty's confirmation closes the fulfilment commitment at once, even if the quote author has not claimed the work. It takes effect on the quote author's node when the card is filed there.
- **Closing and Statements.** Either party can close open commitments with `agreement.close`. Final commitments derive entries in the local event log (`eventlog.list`), which powers exportable statements (`statement.export`).

> **Envisioned.** Not built yet. A payment through an external gateway: a Stripe `PaymentIntent`, a client secret, a card confirmed with the Stripe SDK and a webhook that marks the booking as paid. Roym has no gateway code. See [Payments](#payments) and [Flexible Payment Integration](#3-flexible-payment-integration).

#### Recommendation Algorithm

**Built today.** Roym has no recommendation feature. It has search. A search sends its query to each exchange that the person chose. The query can hold text, categories, an area, and filters. Each exchange sorts its matching listings by the `issued_at_secs` of the signed record, newest first. Ties go by `intent_id`. The searcher's node then takes candidates from the exchanges in turn, in each exchange's own order. It verifies only what enters the page: at most 50 shown and 20 refused, with at most 70 envelope checks. No score is computed. A search run is working state. The node deletes runs older than one hour when the next search starts. Beyond those runs, the searcher's node keeps no query history and no list of viewed items. Search ranking is the ordering of the answer to one query. A recommendation would suggest items with no query.

> **Envisioned.** Not built yet. No recommendation, scoring or collaborative-signal code exists. This is the design.
>
> Catalog recommendations are **client-side only**. The recommender sends no searcher query data to third parties. A search still sends its query to the exchanges that the person chose.
>
> ```
> score(item, searcher_context) =
>     0.4 × collaborative_signal     // items frequently co-viewed/co-ordered by similar searchers (local cluster only)
>   + 0.3 × semantic_similarity      // embedding distance between item description and searcher's session query history
>   + 0.2 × listing_owner_reputation      // normalized reputation score of the listing owner
>   + 0.1 × recency                  // freshness of catalog entry
> ```
>
> Searcher session context (query history, viewed items) is kept **only in local app storage**, never transmitted. Collaborative signals are computed from **aggregate anonymized counts** published by the listing owner substrate. No individual searcher data leaves their device. The `listing_owner_reputation` term is not decided. We can evaluate it, but it has downsides such as starvation of new listing owners: see **Reputation in ranking** under [Discovery & Matching](#discovery--matching). The reputation design is not frozen, see [Trust & Reputation](#trust--reputation).

### Local Producer-Distributor Mesh

> **Envisioned.** Not built yet. This is the second Roym vertical, for food and small retail. Roym has no delivery component, no tracking component, and no delivery state today.
>
> The design differs from the Professional Services Guild in two ways:
> - It adds `delivery-engine` and `tracking-service` components.
> - The `in-progress` state of the booking has sub-states `PREPARING`, `OUT_FOR_DELIVERY`, and `DELIVERED`.

---

## Federation Architecture

### Cross-Substrate Discovery Flow

**Built today.** A SynOrg runs two Roym roles: a `membership` authority and an `exchange` service. The authority holds the member list (roster) and signs membership credentials, revocations and membership-wide moderation decisions; it answers `membership.info` and `membership.status` to any caller and serves its changes feed to a same-node exchange and to the exchanges on its reader list (its owner adds them). The exchange holds its publishing policy, the offerings and wants published to it, a search index (with category-group expansion, browse columns, `kind` and `closes_at_secs`), its own hides, withdrawal marks, and stored 32 KB thumbnails (`thumbnails` collection); it answers `exchange.search` from those, with each page member's `memberships` pair list. A listing owner or wanter signs an `intent` record and publishes it to a SynOrg exchange it chose (`exchange.publish`, or `exchange.publish-to-source` from its own node). The client half keeps `published_to`, one row per exchange for each intent, and for each live want row the drive sends a withdrawn version to that exchange until it takes it or 5 tries stop it. `transaction` reads `exchange.published-to` as a sibling call to fill an enquiry quote's `home_exchange`, and depends on `exchange`. A quote that answers an EEP demand takes the home exchange of the deal that issued the EEP. `transaction.close-want` withdraws a want, queues `want-closed` declines and records `transaction.want-closed`. Each substrate decides for itself what it asks and whom it asks. The membership authority forwards nothing. The exchange owner may name up to 4 friend exchanges. An exchange passes a search on to them for a caller that asks (`hops` 1), at most one start in each 2 seconds and 10 a minute for one caller, and never for a passed-on search. It merges their answers after its own results, checks only their size and that they parse, and leaves out what it hides; the person's node verifies every result envelope before it uses it. A published want that asks to be told of new offerings is sent to each friend, which matches it against its listed offerings and sends matches back; the wanter's exchange checks each one before it notifies. The exchange keeps friends' wants in `forwarded_wants` and the calls it owes friends in `friend_sends`, with at most one open call for each friend, so a friend that is off cannot fill the node's call queue. `exchange.search` accepts any caller, including a stranger. `exchange.publish` accepts only a caller whose identity the router has verified and, in `members` policy mode, a valid membership from a listed authority. The exchange keeps `status_cache` and `authority_state` and refreshes them through `membership.changes` on `exchange.drive` (every 60 s and on `membership.status`, `transaction.want-closed` and exchange.job) under a 3 s budget, sending want withdrawals before its feed reads, reserving time when match jobs or queued notifications wait, and reading every listed authority: its own first, then those on other nodes in one batch. A publish of a new active version writes a `match_jobs` row and records exchange.job; the drive works the jobs against the same `matching::query_for_want` and `browse::evaluate` rules as search, queues at most 50 notifications per version and 20 a day per receiver in `notify_queue`, and sends them as queued `inbox.notify` calls. The `inbox` service on the receiver checks the allow-list, owner issuer, shared size limit, idempotency key, expiry, mutes, matched signature and daily slot, then stores the notification and raises `inbox.match`. The Hub's lazy Matches tab lists them with mark-seen, mute and unmute, and the Wants screen shows First matches after a publish.

A searcher's own node runs the search. It keeps a list of up to 8 exchanges that the person added. The client (the Hub or `roymctl`) makes one call to `exchange.find` on its own node. The `exchange` service uses the federated query library (`syneroym-roym-federated-query`) to query every added exchange in parallel via `proxy.call-all`, up to `call_all_max_concurrency` (default 8). There is no client-side loop or retry. The node verifies the signed envelope of every listing itself; an exchange's own answer never counts as verification. It merges candidates round robin across sources, then verifies only what enters the page: at most 50 shown and 20 refused, with at most 70 envelope checks per find. Each hit is labelled against the person's trusted authorities. The node keeps hits that fail verification apart from the others in a separate refused list. The node keeps page envelopes in working state and deletes runs older than one hour when the next search starts. It keeps no index cache.

Categories in exchange queries and published listings are codes. The base taxonomy (`crates/roym_core/taxonomy/base.json`) defines shared categories, product units, and payment methods. While exchange validation accepts any well-formed token of `[a-z0-9-]`, the Hub provides pickers. It shows the label of each code in the reader's language, or the code itself when the taxonomy has no label for it.

```mermaid
flowchart TD
    subgraph REGION_A["Region A (e.g. Mumbai)"]
        SA1[Listing owner substrate A1]
        SA2[Listing owner substrate A2]
    end

    subgraph REGION_B["Region B (e.g. Pune)"]
        SB1[Listing owner substrate B1]
    end

    DIR_A[SynOrg exchange chosen by A1 and A2]
    DIR_B[SynOrg exchange chosen by B1]
    SEARCHER_NODE[Searcher's own node]

    SA1 -->|"publish signed listing"| DIR_A
    SA2 -->|"publish signed listing"| DIR_A
    SB1 -->|"publish signed listing"| DIR_B

    SEARCHER_NODE -->|"exchange.search"| DIR_A
    SEARCHER_NODE -->|"exchange.search"| DIR_B
    DIR_A -->|"signed listings"| SEARCHER_NODE
    DIR_B -->|"signed listings"| SEARCHER_NODE
    SEARCHER_NODE --> VERIFY[Verify each listing, then merge]
```

An aggregator is a SynOrg `exchange` service that gathers the listings of many listing owners. The `exchange` service has a client half on every installation. So any node keeps its own list of exchanges and chooses which of them to query. This holds for a searcher's node and for a SynOrg's node.

> **Envisioned.** Not built yet. Today an exchange queries only the at most 4 friend exchanges that its owner named, one hop. Envisioned: federation between aggregators beyond that one hop. Also Envisioned, as options and not the plan, are leaf index shards and tag-routed discovery ([P2P-DSC](#p2p-dsc-tag-routed-discovery-routing-mechanics)). In leaf index shards, a protocol Routing Schema and rendezvous hashing place each signed Publication. The searcher keeps a local index cache (see [Discovery & Matching](#discovery--matching)).

### Minimum Federation Contract

A third-party SynApp is federation-compatible if it implements:

1. **Identity:** Ed25519 keypair and a `did:key` identity. Roym persons are `did:key` identities with Ed25519 keys. The DHT holds a signed endpoint record for each hosted service and the Master Anchor revocation record.
2. **Discovery:** Publishes signed records that conform to a shared schema. Roym publishes the signed `intent` record, which has a version and a fixed record-type table.
3. **Messaging:** Exchanges structured messages with its peers. Roym peers exchange end-to-end encrypted conversation messages over JSON-RPC, after a `prekey-bundle` handshake. Structured payloads are signed records sent as cards with content type `application/vnd.roym.card+json`. WIT interfaces are the boundary between a guest and its host, not between peers.
4. **Reputation:** Generates a `ReputationRecord` that conforms to a shared schema on transaction completion. See the Envisioned note below.
5. **Portability:** Exports data as a Roym archive.

> **Envisioned.** Not built yet. Today Roym has no `ReputationRecord` (the [evidence record](#trust--reputation) of one party is not one), and the reputation design is not frozen: see [P2P-REP](#p2p-rep-satisfaction-signal-mechanics). Also Envisioned: an identity document in the DHT, a generic archive format for third-party SynApps, and one check of every record against `RECORD_TYPES` before the verifiers run. Also Envisioned: a shared Routing Schema that places each signed record (see the Envisioned note above).

No central coordinator is required. These contracts are based on convention, and schema validation enforces them. Each Roym verifier that accepts a record from another party checks that the record has the type and version it expects, and refuses any other. Code that re-reads a record this node signed itself does not check the type again. The table `RECORD_TYPES` lists the thirty-four record types and their versions. The code does not read this table when it verifies. The `agreement-progress` record is signed by the quote author's service and is not in the table.


---

## Participant Experience Architecture

### Participant App Architecture

**Built today.** The participant app is the Roym Hub, a web UI written in TypeScript and built with Vite. The `web` service serves it from the person's own substrate, so the person opens it in a browser. Each participant runs their own substrate ("Option A" below). The Hub has no native shell, no Tauri project, and no mobile project.

The Hub holds little state. It keeps the session token in `sessionStorage` and a delegated key in IndexedDB, as a non-extractable WebCrypto key. It has no local database. All data is in the person's own node, in its SQLite databases. The node encrypts them when encryption is enabled. The master key never enters the browser. The Hub logs in with a delegated key: it signs a challenge from the node's auth service, which has its own origin ([ADR-0024](decisions/0024-client-gateway-identity-and-auth-service.md)). A short-lived delegation certificate for that key comes from `roymctl session delegate`.

The Hub also keeps the person's UI language in `localStorage` (the key `roym-hub-language`). This is a setting of this browser. It is not part of the profile. The Hub text comes from Fluent string catalogs, one file per language (`en` and `hi` today), with English as the fallback for a missing message. Taxonomy labels are kept in matching per-language files (`src/i18n/taxonomy/<tag>.ftl`) and loaded alongside the string catalogs. The Hub formats money, numbers, dates and times with the browser's `Intl` for the UI language, with region India and Latin digits, so `₹1,00,000.50` shows with Indian digit grouping in every language. Every screen draws its text from these catalogs. The Hub build fails when a source file sets visible text that does not come from a catalog.

For record text (listing, request and quote text; the agreement receipt signs digests of the terms while each party's local node retains its plain terms), the Hub selects the best version for the reader based on the active UI language and the reader's preferred browser languages (`navigator.languages`). When the record has multiple versions, it displays a translation note (showing whether the reader is seeing an author translation or the original) and allows switching between them. When the node has a translation engine, the Hub can also add one machine version of a record, always made from the original and labelled with its engine. The machine version is never signed or stored. The v1 node has no engine, so no translate action is drawn ([ADR-0029](decisions/0029-machine-translation-host-interface.md)). Every block of listing, request, and quote text sets the HTML `lang` attribute to its language tag.

The Hub does no message crypto. Message encryption and the key ratchet run in the `conversation` service of the substrate, with `vodozemac` ([ADR-0013](decisions/0013-p2p-messaging-architecture.md)). There is no `libsignal`.

The Hub talks to its own node only. It sends JSON-RPC 2.0 over HTTP `POST /rpc` with the session token as a Bearer header. The node talks to the other participant's node with the route preamble on an Iroh stream. Node-to-node calls do not use WebRTC today. Separately, a browser can reach a node through the WebRTC bootstrap page. That page registers a service worker and carries the page's HTTP requests over a WebRTC data channel. This path is tested with a sample web app, not with the Hub.

```mermaid
flowchart TD
    subgraph BROWSER["Browser: Roym Hub (web UI)"]
        UI[Roym screens in one TypeScript bundle]
        SESSION[Session token in sessionStorage and delegated key in IndexedDB]
    end

    subgraph OWN_NODE["Person's own substrate (Option A)"]
        GW[Client gateway]
        WEB[web service: serves the UI and POST /rpc]
        SERVICES[profile, conversation, catalog, transaction, exchange]
        CRYPTO[Message crypto in conversation: vodozemac]
        DATA[SQLite database per service]
    end

    AUTH[Node auth service, own origin]
    PARTICIPANT_NODE[Participant's substrate]

    UI -->|"JSON-RPC 2.0, HTTP POST /rpc, Bearer token"| GW
    UI -->|"login: signed challenge"| AUTH
    GW --> WEB --> SERVICES
    SERVICES --> CRYPTO
    SERVICES --> DATA
    SERVICES -->|"route preamble over Iroh"| PARTICIPANT_NODE

    style BROWSER fill:#D6E4F0,stroke:#2E75B6
    style OWN_NODE fill:#E2EFDA,stroke:#548235
```

**Participant identity options.** Option A is built. Options B and C are Envisioned.

- **Option A: self-hosted substrate on the person's own machine.** Every Roym participant runs a substrate. The participant's own node holds the participant's data and runs the search.

Today a substrate can hold a delegated instance key for a member it hosts, and Roym has export and import. Every Hub method that `web` forwards, except `profile.policy`, needs an owner session. `session.whoami` is answered without a session.

> **Envisioned.** Not built yet. Option B: a trusted aggregator hosts the participant, and the participant can migrate. Option C: a guest can browse with no account and no history. A substrate on a phone is also Envisioned.

> **Envisioned.** Not built yet. The Hub runs in a browser today. Envisioned: a Tauri desktop app and a native mobile app. Also Envisioned: a native shell with a WebView that loads the UIs of other SynApps, and native crypto bindings. Also Envisioned: an FFI connection manager, a client-side SQLite or CoreData store, and a WebSocket link from the client. Today the Hub is Roym's own fixed screens. The `web` service declares a `/ws` route, but its handlers do nothing. The mobile case is in [Phase 7](#phase-7-edge-expansion).

---

## Observability Architecture

**Built today.** The substrate gives operators and developers these signals: structured log events, a plain-text health endpoint, a JSON snapshot of in-memory metrics, and health polling with alerts for apps that the control plane manages. The owner-facing part is not built: the plain-language status page, the `health-narrator` component, and the tiered stack. Each block of that design is marked Envisioned. Text without a marker is built.

### Design Philosophy

Observability in Syneroym is meant for two audiences: **non-technical owners** (business health) and **support staff/developers** (technical diagnostics). Today only the second audience has signals. The owner-facing design is in [Owner-Facing Observability](#owner-facing-observability).

The substrate provides **instrumentation primitives, not bundled observability stacks**. It writes logs as JSON when configured to, and serves metrics as a JSON snapshot on a pull endpoint. No external observability service is required to operate a substrate. Routing signals to Prometheus, VictoriaMetrics or an OTLP collector is Envisioned.

### Instrumentation Layer

All instrumentation is in-process and based on open facades:

- **Tracing:** `tracing` crate (Rust). Structured events (`info!`, `warn!`, `error!`, `debug!`) in the components. The code defines no span.
- **Metrics:** `metrics` crate facade. The substrate emits these metric families:
    - `substrate.request.total`, `substrate.request.errors`, and `substrate.request.duration_ms` for requests the router dispatches.
    - `substrate.connections.active` for open connections.
    - `substrate.proxy.*` for Universal Proxy calls, retries, call de-duplication, the outbox and sagas.
    - `substrate.wasm.*` for active instances, component cache size, instantiation, and execution time.
    - `substrate.fdae.*` for row-level authorization (`abac_ms`, `abac_rows_denied`).
    - `substrate.conversation.outbox.dead_lettered` for messages the conversation outbox gave up on.
    - `substrate.conversation.admission.stuck` for a message that is still undecided after many re-asks (every 20th failed re-ask).
    - `substrate.home_relay.access_ends_at_secs` for home-relay passport access expiry timestamp (gauge set to 0 when no active passport is present).
    - `substrate.system.rss_bytes`, `substrate.system.cpu_percent`, `substrate.system.open_fds`, and `substrate.tokio.active_tasks`. A sampler task updates these once a second.

  Backend: an in-memory recorder (`MemoryRecorder`). A counter or gauge keeps one value. A histogram keeps every sample in a list that is never trimmed, so memory grows with the number of samples. A snapshot lists the counters, the gauges, and, for each histogram, its count, sum, minimum, maximum, p50, p95, and p99.
- **Logs:** `tracing-subscriber`. The format is JSON or pretty (default pretty). The target is stdout or a file (default stdout). The file target rolls daily, in files whose names start with `syneroym.log` in the app log directory. No external sink exists.
- **Endpoints:** The `[roles.observability]` config has `health`, `metrics`, and `tracing` sub-tables. `health` and `metrics` each have `enabled`, `bind_address`, and `endpoint`. Each enabled one runs on its own listener. The health endpoint answers the plain text `OK` and does not inspect substrate state. The metrics endpoint answers the JSON snapshot. When no config file is given, the substrate runs in dev mode and enables both: health on `0.0.0.0:7966` at `/health`, metrics on `0.0.0.0:7967` at `/metrics`. The `tracing` sub-table (`enabled`, `service_name`, `otlp`, `sampling`) is parsed and nothing reads it, so no OTLP export exists.

### Control-Plane Health and Alerts

This is the built way to see that a managed app has failed. `roymctl app health <instance-id>` polls every substrate that hosts a service of the app instance and asks each one for the status of those services. It polls once, or repeats every N seconds with `--watch`. It records alerts unless `--no-record` is passed. It exits non-zero when a service reports a fault. A service the substrate could not decide about is not fatal unless `--strict` is passed. `roymctl app alerts <instance-id>` shows the alerts, and `--all` includes the cleared ones.

Alerts live in an alert store, the SQLite table `alerts`. `roymctl` keeps it in `alerts.db` beside the deployment journal by default. The App Supervisor keeps the same store in its own database (`supervisor.db` by default). It runs the same health check in its resident loop. It serves the alerts through its `alerts` verb. It also publishes each newly opened alert, unretained, to the topic `<alert_topic>/<app_instance_id>` (`supervisor/alerts` by default) of its messaging broker. The broker keeps the topic as `svc/supervisor/<alert_topic>/<app_instance_id>`. A subscriber to the `supervisor` service gives the short form. A subscriber from any other service must give the full name that starts with `svc/`. The store holds one active row for each instance, service, substrate, and kind. A repeated signal refreshes the row. A cleared signal that comes back opens a new row.

The alert kinds are `SubstrateUnreachable`, `InstanceNotRunning`, `ProbeFailing`, `CertificateNearExpiry`, `CertificateExpired`, `SupervisorSuperseded`, `RemediationExhausted`, `BindingConflict`, `PlacementChangeRefused`, `OrphanedService`, `VaultLocked`, `InstanceRevoked`, `RotationRestartPending`, `DeliveryExhausted`, `ScheduledRunFailed`, and `AppIdentityMismatch`. See [LFC-MGT](#lfc-mgt-synapp-lifecycle-management-design).

### Owner-Facing Observability

> **Envisioned.** Not built yet. Today there is no `health-narrator`, no status page, no `HealthState`, no diagnostic bundle, no ring buffer, no notification dispatcher and no `syneroym observability enable` command. The signals above are what exists.

The Phase 4 design [`[ADV-OBS]`](#adv-obs-observability-enhancements) is a second unbuilt design for metrics. It keeps them in a SQLite file, `metrics.db`. This design keeps recent spans and metric snapshots in memory. The two disagree on where metrics are kept. Today metrics live only in the in-memory recorder.

#### Instrumentation Not Built Yet

- **Spans:** structured spans at every component boundary, substrate hop, and async I/O point.
- **Trace id:** the client app generates a correlation `trace_id`. This id flows through every JSON-RPC call, queue entry, and cross-substrate message. This makes it possible to rebuild any user action across nodes.
- **Signals:** order state transitions, queue depth and age, relay connection stability, merge conflict rate, component restart count.
- **External backends:** operators attach Prometheus or VictoriaMetrics by configuration. Today `/metrics` answers a JSON snapshot, not the Prometheus text format.
- **In-process ring buffer:** keeps the last N spans and metric snapshots in memory. It can be queried through the substrate health API without any external tool. The primary observability interface for Tier 1 nodes.

#### The `health-narrator` Component

The translation layer between raw instrumentation and what the owner sees. It is a lightweight WASM component deployed as part of the substrate core. It does these things:

- Subscribes to the substrate event stream
- Keeps a rolling 7-day **plain-language event timeline** in SQLite. These are human-readable records that it makes from structured log events with templates (e.g. *"Order #47 confirmed"*, *"Connection to relay lost"*)
- Evaluates a small set of health rules and produces a simple `HealthState`: Connection / Payments / Sync. Each one is Good, Degraded, or Offline, with a plain-language explanation
- Sends proactive alerts via the notification dispatcher when health degrades
- Generates **diagnostic bundles** on demand: a signed, sanitized snapshot of recent timeline events, metric snapshots, substrate version, and configuration. It is formatted to pass to support staff

#### Owner-Facing Status UI

Built into the substrate's own HTTP server as a static HTML page (assets bundled into the binary, no external process). Reached at the `/admin` path. Shows:

- A single honest top-level status: *Your shop is open and reachable*
- Last booking time and today's order counts — business-level signals, not technical ones
- Three plain-language health indicators: Connection / Payments / Sync
- Proactive alert banners with plain-language explanations and suggested actions
- A **Get Help** button that generates and sends a diagnostic bundle to the owner's support contact through the substrate messaging layer. It needs one tap and no technical knowledge

```mermaid
flowchart TD
    subgraph SUBSTRATE["Substrate (single process)"]
        INSTR["Instrumentation Layer
        tracing + metrics facades
        in-process ring buffer"]

        HN["health-narrator WASM component
        Plain-language event timeline
        Health rule evaluation
        Diagnostic bundle generation"]

        HTTP["Built-in HTTP Server
        /admin  → Owner status UI
        /health → Structured JSON API
        /metrics → JSON metrics snapshot"]
    end

    subgraph OWNER_UI["Owner Experience"]
        UI["Status Screen
        Shop open or closed
        Connection · Payments · Sync
        Plain-language alerts"]
        HELP["Get Help button
        sends diagnostic bundle
        via substrate messaging"]
    end

    subgraph SUPPORT["Support Staff"]
        AGG["Aggregator console
        or Syneroym support team"]
    end

    INSTR -->|event stream| HN
    HN -->|HealthState + timeline| HTTP
    HTTP --> UI
    HELP -->|diagnostic bundle over substrate messaging| AGG

    style SUBSTRATE fill:#f0f4f8,stroke:#1F4E79
    style OWNER_UI fill:#E2EFDA,stroke:#548235
    style SUPPORT fill:#FCE4D6,stroke:#C55A11
```

The diagram shows the target design. Today `/health` and `/metrics` are two separate listeners, and there is no `/admin` route.

#### Tiered Observability Stack

Today there is one level: the instrumentation, endpoints, and logs in [Instrumentation Layer](#instrumentation-layer). The substrate does not choose a level by hardware.

| Tier | What Ships | Notes |
|---|---|---|
| **Tier 1** — Mobile / RPi | In-process instrumentation + ring buffer + health-narrator + built-in HTML status UI | No external process; zero additional footprint |
| **Tier 2** — Standard node | All of Tier 1 + optional bundled OCI stack | One-command enable; auto-profile selection based on hardware tier |
| **Tier 3** — Distributed / Aggregator | All of Tier 2 + Tempo traces + support console + managed-node aggregation | Full stack; primary interface for support staff |

**Bundled OCI stack (Tier 2+, disabled by default):** Grafana OSS + VictoriaMetrics + Loki + Promtail. All single binaries, self-hosted, low-resource. Enabled via `syneroym observability enable`. Pre-built Syneroym dashboard JSON for core substrate and SynApp metrics is set up automatically on enable.

**Aggregator as support console:** The aggregator's Grafana instance is the primary diagnostic tool for support staff. Diagnostic bundles from managed owners arrive via substrate messaging as structured reports. Deeper diagnostics can be pulled from any managed node with owner consent, enforced by access-control policy.

**Tier 1 under aggregator:** A mobile or RPi node operating under an aggregator forwards its metrics scrape endpoint and log stream to the aggregator's bundled stack. The owner gets full dashboard visibility via the aggregator without running any stack locally.

### Simulation Testing and Replay Validation

> **Envisioned.** Not built yet. The code has no multi-node simulation harness and no property-based tests. Multi-node behavior is tested today with substrate integration and end-to-end tests.

The substrate gets a **multi-node simulation harness** for development and CI:

- Runs N substrate instances in a single test binary with a controllable fake network
- Induces partitions, delays, and node restarts deterministically
- Each Roym write rule in [Booking State Machine](#booking-state-machine) gets a scenario that checks the outcome. No such simulation scenario exists today. Ordinary tests check some write rules, for example the booking slot conflict in `crates/roym_web/tests/dual_build_parity/booking.rs`.
- Property-based tests (`proptest`) verify outbox replay is idempotent for arbitrary request orderings and retries
- Simulation output carries the same `trace_id` correlation used in production, so failures are immediately diagnosable from the trace

The harness is the primary validation tool for offline and reconnect behavior before it reaches a real owner's device.

## Security Architecture

### Encryption at Every Layer

```mermaid
flowchart TD
    subgraph TRANSPORT["Transport Encryption"]
        T1[Node-to-node: QUIC TLS 1.3 via Iroh]
        T2[Optional end-to-end stream layer: enc=ecdh-p256, ECDH-P256 + AES-256-GCM, any transport]
        T3[Browser-to-service: WebRTC data channel, DTLS. Signaling over WebSocket]
    end

    subgraph MESSAGING_ENC["Messaging Encryption"]
        M1["1-to-1 chat: Olm (3DH + Double Ratchet) via vodozemac"]
        M2[Group chat: owner-distributed AES-256-GCM epoch key]
        M3[Messages carried by the conversation service: signed with Ed25519, then encrypted]
    end

    subgraph AT_REST["Data at Rest"]
        R1[Service database: SQLCipher under a per-service key when storage.encryption is on. Secrets: AES-256-GCM vault rows]
        R2[Replicated backups: encrypted with owner key before upload. Envisioned]
        R3[Blob store: content-addressed optionally encrypted]
    end
```

> **Envisioned.** Not built yet. Box R2 (replicated backups) only: no replication or backup of service databases exists today, and the design is open: Litestream and Iroh WAL shipping ([PLT-RED](#plt-red-service-redundancy)) are both options. The built backup is the Roym archive, which is encrypted with AES-256-GCM under a random recovery key.

**Messaging encryption (boxes M1 to M3).** The conversation service holds the keys for each service. See [Layer 3 > Messaging](#messaging) for the feature.

- **1-to-1 chat** uses the Olm protocol: a Double Ratchet with a triple Diffie-Hellman (3DH) key exchange. The `vodozemac` crate implements it. A service has a `vodozemac` account for the ratchet and a separate Ed25519 key for signing.
- **Group chat** uses one AES-256-GCM key for each epoch. The group owner makes the key, distributes it, and starts a rekey on a schedule. Each group entry is signed by its author. Its body is encrypted with the epoch key. The owner is a single point of trust for key distribution ([ADR-0013](decisions/0013-p2p-messaging-architecture.md), Amendment 1).
- **Signed messages.** A 1-to-1 message is a `DeliveryPayload`. The sender signs it with its Ed25519 conversation key, and then the ratchet session encrypts it.
- The code uses neither `libsignal` nor MLS (`openmls`). ADR-0013 Amendment 1 replaced MLS with the owner-distributed key.

**Optional end-to-end stream layer (box T2).** A caller turns it on with `enc=ecdh-p256` in the route preamble. The router then runs the handshake on any transport. The handshake is described in [Appendix > 5. Data Transfer Characteristics](#5-data-transfer-characteristics).

- **Who uses it.** The Rust client (`SyneroymClient`), the client gateway passthrough and the Universal Proxy (`IrohHop`) set it on every indirect stream, and send plain streams on a direct connection. The browser bootstrap page (`peer-proxy.js`) sets it on every WebSocket tunnel stream and removes it on every WebRTC data channel.
- **Node authentication before caller identity.** The node signs the tag `syneroym-e2e-handshake-v1` followed by both ephemeral keys with its permanent Ed25519 identity key. The tag keeps this signature from matching any other format the node key signs. The caller verifies this signature against the expected host key before transmitting any identity parameters. Caller identity is transmitted inside the encrypted stream, so forwarders cannot observe it.
- **Key derivation step (HKDF-SHA256).** Key derivation uses salt `"syneroym-e2e-v1"` and info tags `"c2s"` and `"s2c"` with both ephemeral public keys to derive two directional 32-byte AES-256-GCM keys (`client_to_server` and `server_to_client`), preventing reflection attacks.
- **Dedicated encryption key field (`epk`).** The preamble field `epk` carries the caller's 65-byte uncompressed P-256 key for this handshake. On indirect streams, caller identity fields (`pubkey`, `sig`, `delegation`, `ucan`, `ts`, `on_behalf`) are omitted from the route preamble line and transmitted in the first encrypted line after the handshake.

> **Envisioned.** Not built yet. Today the host signs the ephemeral keys and the caller proves its identity inside the encrypted channel. Mutual signing of ephemeral keys during the handshake itself is not built.

### Keys: Location, Use, Loss

This table lists each key, where it lives, what it is for, and what happens when it is lost. Three parts hold keys (see Layer 2 [Substrate Internal Architecture](#substrate-internal-architecture)).

| Key | Where it lives | What it does | If it is lost |
| --- | --- | --- | --- |
| Node identity key (Ed25519) | The file `substrate.key` in the app data directory, or the path in `[identity].key`. | Gives the node its `did:key`. Signs the node's side of the `enc=ecdh-p256` handshake. | The substrate makes a new key at the next start. The node then has a new DID. |
| Person master key (Ed25519) | The file `identities/<name>.key` in the `roymctl` directory. | Is the identity of a person. Signs delegation certificates and the master anchor. | Restore it from an identity backup with `roymctl identity import` and the recovery key. |
| Temporary key and delegation certificate | Made by the caller. `roymctl session delegate` makes a key pair and a `session-auth` certificate for the Hub login. `roymctl identity delegate --scope routing` makes a `routing` certificate for a temporary DID that the caller already has. The Hub keeps its private key in the browser as a non-extractable WebCrypto key in IndexedDB. | Lets a device or a session act under the master's identity until the certificate expires. The router accepts only a `routing` or `service-instance` certificate on a stream. A `session-auth` certificate is for the login of the auth service. | Make a new pair with the master key. The router rejects a key that the master lists in `revoked_keys` of its master anchor. A person can revoke a temporary key with `roymctl identity revoke-key --master <name> --key <did:key> --reason <retired|compromised> --registry-url <url> [--effective-from <time>]`. `roymctl identity publish-anchor` preserves revoked keys. The App Supervisor can revoke the instance keys it manages. A stolen session key stops working when its certificate expires (24 hours by default for `roymctl session delegate`). |
| Node key encryption key (KEK, 32 bytes) | In node memory only. The node owner injects it with `roymctl kek inject`. | Is the root of the data keys. `roymctl kek rotate` re-wraps every DEK under a new KEK. | After a restart, no encrypted service database opens until the owner injects the KEK again. If the owner no longer has the KEK value, the wrapped DEKs cannot be opened. |
| Per-instance KEK | Not stored. The node derives it when needed: HKDF-SHA256 of the node KEK with the info `syneroym:kek:v1:<service_id>`. | Wraps the DEK of one service. | Derived again from the node KEK. |
| Per-service data encryption key (DEK, 32 bytes) | The table `dek_store` in `substrate.db`, wrapped with AES-256-GCM under the per-instance KEK. Never in plaintext on disk. | Is the SQLCipher key of the service database. Encrypts the `_vault` rows of the service. When `storage.encryption` is off, no SQLCipher key is set and the vault rows are sealed with an all-zero key, so secrets are not protected. The node derives the keys for the service's blobs from it with HKDF-SHA256. | Without its `dek_store` row, or without the KEK that wraps it, the service data cannot be opened. |
| Master keys of managed app instances | The App Supervisor's own encrypted service vault. The entries are named `member-<app_instance_id>#<service_name>-<index>` and `app-<app_instance_id>`. | Are the master of each member service and of the app instance. No key leaves the supervisor in a response. | Restore them with `import-master` from the `export-master` backup. Import a member key before the first `submit`, and the app instance key before `adopt`. Without the backup, a new supervisor mints new master keys. |
| Recovery key (32 bytes) | Shown to the person once. Syneroym never keeps a copy. The option `--recovery-key-out` of `roymctl identity export` and `roymctl roym backup create` writes it to a file that the person chooses. | Encrypts the identity backup and the Roym archive (HKDF-SHA256, then AES-256-GCM). | The backup cannot be opened. |

**Certificate scopes.** A delegation certificate has one scope: `routing`, `session-auth`, `service-instance`, or `record-signing`. The router accepts only `routing` and `service-instance` on a stream. A `record-signing` certificate is never accepted as a connection identity.

**The master anchor is a duty.** A master anchor is a signed record. It lists the temporary keys that the master revoked. A client that gets an anchor from the HTTP registry rejects it when it is older than 24 hours after its signing time. An anchor that comes from the DHT fallback is not checked for age today. The router rejects a stream that carries a delegation certificate when it cannot resolve a valid anchor of the master. When a registry URL is configured and the vault is unlocked, the App Supervisor republishes the anchor of each master it manages. The default interval is 12 hours. A person's master anchor is published with `roymctl identity publish-anchor`.

**What the router checks about a caller.** When the preamble carries `pubkey`, the router checks the caller's signature (`sig`) over the destination, interface, and timestamp (`ts`) within ±15 minutes, verifying proof of possession of the key. When the preamble also carries a delegation certificate, it checks the signature, validity window, and scope of the certificate. It checks that the temporary key of the certificate is the key in `pubkey`. It also checks that the master has not revoked that key. [FND-IAM](#fnd-iam-access-control) has the details.

### Substrate Integrity & Remote Attestation

> **Envisioned.** Not built yet. Today the node owner injects the key encryption key by hand with `roymctl kek inject`, and the substrate makes no hardware check.

The word "attestation" in this subsection means hardware proof that a substrate runs the expected binary. It does not mean the signed attestation records of Roym, where each party signs the terms it accepted (see the [Roym spec](roym-integrated-experience-spec.md)).

In the "uncontrolled cloud" model, **Remote Attestation** shows that a substrate runs the expected, uncompromised binary. The ecosystem has different hardware tiers. The substrate hides the differences behind one native RPC endpoint.

#### The Universal Attestation Endpoint
The Substrate exposes a core native endpoint over its JSON-RPC interface, for example `substrate.attest(nonce)`. It returns an **Attestation Quote**. The type of the quote depends on the physical hardware:
- **`Tpm20`**: For Linux/Windows PCs and Raspberry Pis that have a TPM 2.0 module. Contains a quote of the OS Measurement Log (for example, Linux IMA), signed by the hardware.
- **`AndroidKeyAttestation`**: For Android phones. Uses ARM TrustZone or Titan M chips to provide a Google-signed certificate chain that includes the hardware-verified hash of the Syneroym APK.
- **`AppleAppAttest`**: For iOS/Mac devices. Uses the Secure Enclave to cryptographically prove it is a genuine Apple device running an unchanged version of the Syneroym App.

#### Verification Flow
1. **The Challenge**: The Service Deployer (or Service Owner) sends a cryptographically secure random `nonce` to the `substrate.attest` endpoint. They do this when they deploy a service, or when they are asked to unlock the database after a node restart.
2. **The Quote**: The substrate determines its hardware type, asks the local security chip to sign the `nonce` and the current software state, and returns the appropriate Quote type.
3. **Verification & Key Release**: The deployer receives the Quote and checks its type. Then it runs the matching verification: it verifies the TPM PCRs, or the Google/Apple certificate chains. The deployer releases the encryption key over the network only if the hardware mathematically proves that the correct, unmodified Syneroym binary is running.
4. **Periodic Auditing**: The deployer can repeat the challenge with a new `nonce` at regular times. This checks that nobody has changed the node while it runs.

### Isolation Guarantees

```mermaid
flowchart TD
    subgraph NODE2["NODE (physical machine)"]
        subgraph APP1["SynApp 1 (WASM sandbox)"]
            W1[WASM Component WASI capability-limited]
            DB1[(SQLite: one database per service)]
        end

        subgraph APP2["SynApp 2 (Podman container)"]
            P1[OCI Container run by the host's Podman. The substrate can keep its state.db outside the container]
        end

        subgraph APP3["SynApp 3 (WASM sandbox)"]
            W2[WASM Component WASI capability-limited]
            DB2[(SQLite: one database per service)]
        end

        subgraph SUBSTRATE_CORE["Substrate Core"]
            AC3[Access control in three layers: stream identity, per-service admission, row policy]
            MSG4[Proxy router: refuses a guest call to another service's native capabilities]
        end
    end

    APP1 <-->|"cross-app calls through the substrate proxy, subject to access control"| APP3
    APP1 <-->|"explicit substrate-mediated API calls only"| SUBSTRATE_CORE
    APP2 <-->|"deployed and managed by the substrate, isolation is Podman's"| SUBSTRATE_CORE
    APP1 -. "no direct access" .-> APP2
    APP2 -. "no direct access" .-> APP1

    style APP1 fill:#E2EFDA,stroke:#548235
    style APP2 fill:#FCE4D6,stroke:#C55A11
    style APP3 fill:#E2EFDA,stroke:#548235
    style SUBSTRATE_CORE fill:#D6E4F0,stroke:#2E75B6
```

**How a service is confined today.**

- **WASM guest.**
    - Instances come from a Wasmtime pooling allocator, and the store caps the memory of one guest.
    - A guest runs under an epoch deadline (wall-clock time). Time spent waiting inside a batched outbound call (`call-all`) is credited toward the deadline up to the configured batch limit, so guest wait time does not exhaust its own computation budget. It also runs under a fuel limit when the service has an instruction quota.
    - The guest's `WasiCtx` is empty: no preopened directories, no environment variables, and no sockets.
    - The linker holds only WASI and the Syneroym host interfaces. A guest reaches the world through these. One of them is `syneroym:translation` (ADR-0029). It has no engine in this version, so it answers `unavailable`. `syneroym:signing/revocations` lets a guest read a master's revoked keys. It is read-only and has no proxy path. `syneroym:signing/deposit-proofs` checks one deposit proof against the receiver's signed service record and the receiver's open check; `obligation` uses it for `evidence.verify`. It reads at most two anchors and has no proxy path.
- **Calls between services.** A guest's outbound call goes through the Universal Proxy.
    - A guest may call a declared interface of another service via single `call` or batched `call-all`. The host runs calls in a batch concurrently up to the configured concurrency cap, returning answers in input order. Each call in a batch is subject to the same target and capability checks as a single call, and every limit is host-configured. The callee decides whether to admit the caller (see Layer 2 [access control](#substrate-internal-architecture)).
    - A guest may call a native capability (`data-layer`, `vault`, `app-config`, `blob-store`, `messaging`, `http-native`, `conversation`, `signing`) only on its own service. The proxy refuses the same call on another service.
    - A guest may never reach the node-level interfaces `orchestrator` and `security` through the proxy.
- **Row policy.** FDAE filters the rows a caller may see, and can remove fields and run a per-row check. See [FND-IAM](#fnd-iam-access-control).
- **Databases.** Each service has its own database, never one shared with another service.
- **Container.** A container service still gets the native endpoints `data-layer`, `vault`, `app-config`, and `blob-store`. The substrate keeps its `state.db` outside the container, and the `podman run` arguments carry no database path. The substrate calls the host's `podman` command with the bridge network and the volumes and ports of the manifest. The substrate does not check whether Podman is rootless. Run the substrate as a non-root user so that Podman is rootless (operator advice).
- **Operator passport registration security.** Home relay registration endpoints run exclusively over TLS (`[tls]`). The coordinator checks registration requests in strict order: size and body shape checks come before any cryptographic signature verification. If shape checks pass, the coordinator verifies the caller's proof of possession signature and child token chain against the accepted operator root. Before granting a lease, it checks whether any token in the chain has been revoked by looking up issuer anchors on the DHT via the host's community registry. Only after all checks pass does it write a lease row and admit the endpoint.

---

## Resolved Architecture TBD Items

This section lists the design decisions for the open items of the architecture, one row each. The Status column follows the status legend at the top of this document. **Built** means implemented. **Envisioned** means not built yet. A row that is built in part says which part is Envisioned.

| # | Item | Resolution | Section | Status |
|---|---|---|---|---|
| 1 | Migration protocol | Roym archive: encrypted under a recovery key, with person-signed service manifests (`roymctl roym backup`). A generic SynApp export (SQLite snapshot, blob store, App Spec) is Envisioned. | [SynApp Packaging & API Pipeline](#synapp-packaging--api-pipeline) | Built. The generic export is Envisioned. |
| 2 | Backup mechanism | Roym archive on demand. Continuous replication and S3-compatible backups are Envisioned: [PLT-RED](#plt-red-service-redundancy) | [SynApp Packaging & API Pipeline](#synapp-packaging--api-pipeline) | Built. Replication and S3-compatible backups are Envisioned. |
| 3 | Storage conflict model | Single writer task per service database (SQLite); write rules per record type in the Roym services, not CRDT merge | [Storage & Write Arbitration](#storage--write-arbitration) | Built |
| 4 | Conflict resolution rules per entity type | Write rules per record type (agreement decision, booking slot, listing, message, policy). The order-state rule that favors quote author authority is Envisioned. | [Booking State Machine](#booking-state-machine) (Roym rules) and [Storage & Write Arbitration](#storage--write-arbitration) (substrate primitives and the policy rule) | Built. The order-state rule is Envisioned. |
| 5 | Vouching mechanics and weighting | Candidate design, not final: signed VouchRecord; weight = `base × 0.5^hops`; max depth 3; stake requirement for high-weight vouches. The reputation design is not frozen: see [P2P-REP](#p2p-rep-satisfaction-signal-mechanics). | [Trust & Reputation](#trust--reputation) | Envisioned |
| 6 | Credential format and verification | Built: a SynOrg issues a signed Roym `membership-credential` record and withdraws it with a signed revocation. Envisioned: W3C VC Data Model 2.0; the `ssi` library for issuance/verification; searcher configures trusted issuers. | [Trust & Reputation](#trust--reputation) | Built in part. W3C VC Data Model 2.0 with `ssi` is Envisioned. |
| 7 | Reputation portability mechanism | Candidate design, not final: both-party signed `ReputationRecord` anchored in DHT; portable by republishing under same identity key. The reputation design is not frozen: see [P2P-REP](#p2p-rep-satisfaction-signal-mechanics). | [Trust & Reputation](#trust--reputation) | Envisioned |
| 8 | Propagation protocol (community moderation) | Built: a SynOrg signs `member.suspend` and `member.lift` decisions about its own members. Envisioned: signed block/trust lists; propagated via DHT with decay weight; aggregators are authoritative for their cluster. | [Trust & Reputation](#trust--reputation) | Built in part. Propagation by DHT is Envisioned. |
| 9 | Anti-gaming mechanisms | Bayesian reputation average; ad boost cap (see row 15); TF-IDF keyword scoring; review bomb detection | [Trust & Reputation](#trust--reputation) | Envisioned |
| 10 | Sybil resistance | Built: rate limits on first contact (default 3 in 24 hours for one sender) and on publication to an exchange (default 20 in 24 hours). Envisioned: stake requirement for vouching; rate limiting of vouches; both-party signature on reputation records. | [Trust & Reputation](#trust--reputation) | Built in part. Stake, vouch limits, and reputation signatures are Envisioned. |
| 11 | Payment rails and escrow | Built: out-of-band settlement. Roym records a payment that happens outside the system, with signed `payment-request` and `payment-acknowledgement` records, and does not process it. Envisioned: UPI redirection; pluggable adapter pattern extends it without rework; escrow. | [Payments](#payments) | Built in part. UPI redirection, adapters, and escrow are Envisioned. |
| 12 | Bilateral obligations and credit replacement | Earnest effort promises (`eep` records via the `obligation` service) replace bilateral IOU mutual credit and any internal Syneroym coin; no native ledger token and no coin legal review gate | [Payments](#payments) | Built |
| 13 | Recommendation algorithm | Client-side scoring formula; no participant data transmitted; collaborative signals from anonymized aggregates. It suggests items without a query, and is separate from search ranking (row 15). | [Recommendation Algorithm](#recommendation-algorithm) | Envisioned |
| 14 | Discovery partitioning and consistency model | Built: the searcher's node asks the exchanges that the person chose, merges the answers, and verifies every listing itself. Envisioned, as one option and not the plan: publications placed via protocol routing schema + rendezvous hashing onto leaf index shards; cache-only indexes. | [Discovery & Matching](#discovery--matching) | Built in part. Leaf index shards are Envisioned. |
| 15 | Discovery ranking algorithm | Transparent weighted formula (4 signals); ad boost capped at 0.3; formula published open-source. Reputation is not a signal. It can be evaluated later, with its downsides such as starvation. Today a search with words orders hits by text score, then distance and freshness, with fixed weights and no reputation. | [Discovery & Matching](#discovery--matching) | Envisioned |
| 16 | Decentralized bootstrap fallback | Built: `pkarr` signed packets carry the signed endpoint record of each node to the BitTorrent DHT (BEP 0044), and the community registry is asked first. Envisioned: the bootstrap server mirrors its relay list as `pkarr` signed packets on the BitTorrent DHT; 24h local cache; community governance key. | [Bootstrap Server & DHT Fallback](#bootstrap-server--dht-fallback) | Built in part. The relay list mirror is Envisioned. |
| 17 | Ad auction mechanics and placement limits | Ad boost is a float on the Publication, from 0.0 up to the cap in row 15; no auction at first; elevated placement within local cluster only | [Discovery & Matching](#discovery--matching) | Envisioned |

---

## Appendix: Multi-Hop Relay Walkthrough

Full detail behind [Multi-Hop Relay (Federated Coordinator)](#multi-hop-relay-federated-coordinator), kept here for implementers working on the coordinator; the summary there is enough for everyone else.

Next-hop forwarding is the function `relay_to_next_hop` in `crates/router/src/route_handler/io.rs`. A coordinator runs it with no local services. A substrate runs the same code. It forwards a stream when the stream names a service that the substrate does not host and the registry resolves that service. This needs an Iroh endpoint. A substrate with none returns the error "No Iroh endpoint configured for relay forwarding".

#### Scenario Entities

*   **Public Infrastructure (Internet)**
    *   **C**: Global Coordinator (an Iroh relay server, and next-hop forwarding in the connection router).
    *   **R**: Global Registry (community registry). A node also publishes its public records to the BEP 0044 DHT when `enable_bep0044_dht` is on. When a registry is configured, the DHT publish runs only after the registry accepted the record.
*   **Public/External Edge**
    *   **Sx**: Substrate with outbound internet access.
    *   **Ax**: Synapp deployed on **Sx**.
*   **Private Subnetwork Infrastructure**
    *   **Cp**: Private Coordinator (local relay). Runs next-hop forwarding for callers that dial it.
    *   **Rp**: Private Registry (community registry). Connects outbound to **R** to forward the public records it accepts.
    *   **Sz**: Hidden Substrate. Lives only in the private network. It has no external internet access.
    *   **Az**: Synapp deployed on **Sz**.

#### 1. Startup and Configuration

1.  **Public Infrastructure Starts**: Coordinator **C** and Registry **R** are brought online on the public internet.
2.  **Private Infrastructure Starts**: 
    *   Coordinator **Cp** and Registry **Rp** are brought online within the private subnetwork.
    *   **Cp** exposes a small HTTP discovery endpoint, for example `/v1/info`. The endpoint serves its Iroh Node ID and relay configuration.
    *   **Cp** makes no call to its parent coordinator. When it has a parent (`parent_coordinator.iroh.url`), its Iroh endpoint uses the parent's relay as its home relay. Boot does not wait for the endpoint to come online; a background task logs when the endpoint reaches its relay. The code builds the endpoint at startup, not on demand.
    *   **Rp** is configured with **R** as its parent registry (`parent_registry_url`) so it can forward the public records it accepts upward.
3.  **External Substrate (Sx) Starts**: 
    *   **Sx** uses Coordinator **C** as its Iroh relay (`parent_coordinator.iroh.url`) and registers its own record in Registry **R** (`substrate.registry_url`). 
4.  **Hidden Substrate (Sz) Starts**: 
    *   **Sz** starts in the private network and connects to its local Registry (**Rp**, set by `substrate.registry_url`).
    *   Its Iroh endpoint uses the relay named by its `parent_coordinator.iroh.url` setting, or a relay that it picks from the coordinator list of **Rp**. A substrate has an Iroh endpoint, and so can forward a stream, whenever `communication_interfaces` has `iroh`.

*   The community registry **Rp** serves its configured list of open coordinators (`GET /coordinators?transport=iroh-relay`). If its own list is empty, **Rp** forwards the request to its parent registry **R**. When `parent_coordinator.iroh.url` is not set, **Sz** asks **Rp** for the list in the background, ranks it with its own DID, and uses the first relay that works. It keeps the list and its choice on disk.

#### 2. Registry Entries at Deployment

1.  **Ax Deployment**: 
    *   Synapp **Ax** is deployed on **Sx**. 
    *   The deployer of **Ax** (using `SyneroymClient::deploy_svc_wasm_with_options`, with a public `Publication` in the options) signs a service record and passes it to **Sx** in the deploy call. **Sx** stores the record and publishes it to its configured registry (**R** in this scenario), at deploy time and every hour (see Record freshness).
2.  **Az and Sz Deployment**: 
    *   Synapp **Az** is deployed on the hidden substrate **Sz**.
    *   The substrate **Sz** registers itself with the local Registry **Rp**. It also sends again the stored record of each service that was deployed with a record (**Az**). A service deployed without a record is not registered.
3.  **Cp Registration**: 
    *   The private Coordinator **Cp** registers its Iroh key and connection details (like relay endpoints) in the global Registry (**R**). It does this when its configuration switch (`share_in_registry`) is set and a `community_registry_url` is given. **Cp** registers at startup, with retries if the call fails, and registers again every hour (every minute after a failure). The registry deletes an entry that is not refreshed within 2 hours, so the hourly refresh keeps **Cp**'s record.
4.  **Upward Forwarding**: 
    *   **Rp** forwards the registration of each public record it accepts, here both **Az** and **Sz**, upward to the global Registry **R**. One HTTP request goes to its single parent registry for each record. Records deployed as `Internal` (private) stay on **Rp**.
5.  **Global Record State**: 
    *   The global Registry **R** now holds public records for **Az** and **Sz**. 
    *   The record of **Az** names **Sz** as its hosting substrate (`substrate_id`). The record of **Sz** is its own signed endpoint record. It carries **Sz**'s Iroh endpoint id and the relay URL **Sz** is bound to. A caller dials **Sz** through that relay.

> **Envisioned.** Not built yet. Today the record of **Cp** is an ordinary substrate-type record with the nickname `coordinator-<first 8 characters of its node id>`. A record has no entry-point field and no topology data.

*   A coordinator registration that lets a substrate that uses registry lookups discover the Iroh endpoint of **Cp** at run time.
*   A record that states that a caller must route to the entry point **Cp** to reach **Sz**. The record also copies the private topology. This allows **Cp** to use a registry lookup to find the connection details for **Sz** when it transfers data.

#### 3. Communication Flow: Ax connecting to Az (Inbound to Private)

1.  **Packet Transmission**: Synapp **Ax** calls **Az** through the Universal Proxy on **Sx**. A caller outside a substrate uses the `SyneroymClient`. The caller connects to the next hop.
2.  **Global Resolution**: The caller queries its configured registry for **Az**. In this scenario that is the global Registry **R**.
3.  **Discovery**: Registry **R** responds with the record of **Az**. It names **Sz** as the hosting substrate. The lookup follows it to the record of **Sz**, which gives the Iroh endpoint id of **Sz** and the relay URL **Sz** is bound to.
4.  **Connection to Sz**: 
    *   The caller dials **Sz** through that relay. The Iroh SDK does this in the background.
    *   The caller opens a stream and sends a connection preamble directly to **Sz**. The preamble contains the target service id (**Az**) and the caller's public key (`pubkey`). The preamble may also carry a delegation certificate (`delegation`) or a capability token (`ucan`).
5.  **Target Dispatch (Sz)**: 
    *   **Sz** receives the stream and reads the preamble to see that the target is its local Synapp **Az**.
    *   If the preamble asks for `enc=ecdh-p256`, **Sz** and the caller complete an End-to-End Diffie-Hellman handshake inside the stream (see [5. Data Transfer Characteristics](#5-data-transfer-characteristics)).
    *   **Sz** dispatches the application payload to **Az**.

A caller that is given the address of a coordinator (for example **C** or **Cp**) dials that coordinator instead of **Sz**. It sends the same preamble. Then:

6.  **Routing (coordinator to Sz)**: 
    *   The coordinator receives the stream and reads the preamble.
    *   Its own endpoint registry holds no local services, so the local lookup finds nothing. The coordinator then makes a registry lookup to find the connection details for the target service (no in-memory routing table caches are used).
    *   The next hop is the target substrate **Sz**, not another coordinator. The coordinator opens an Iroh connection to **Sz** (with retries), forwards the preamble, and copies bytes both ways (`relay_to_next_hop`).
    *   **Sz** then handles the stream as in step 5.

> **Envisioned.** Not built yet. Today a caller reaches a coordinator only when it is given the coordinator's address. The record of a service has no entry-point field.

*   Registry **R** answers with the routing information. The target entry point is **Cp**, and **R** also gives the public connection details of **Cp**. The client then connects to **Cp** first.

#### 4. Communication Flow: Az connecting to Ax (Outbound to Public)

1.  **Packet Transmission**: Synapp **Az** asks its host substrate **Sz** to send a packet to **Ax**.
2.  **Resolution**: The client on **Sz** queries the local Registry **Rp**. **Rp** answers from its own records. It returns a not-found answer for a service it has no record of. It does not ask its parent, the global Registry **R**.
3.  **Outbound Call**: When the lookup returns a record for **Ax**, **Sz** dials the Iroh address in that record with its own Iroh endpoint (the Universal Proxy). It does not send the stream to a coordinator first. If the lookup finds no record in the registry or in the DHT, the call fails with a service-not-found error. The DHT is asked only when `enable_bep0044_dht` is on, which is the default.
4.  **Forwarding by a Coordinator**: A client in the private network that is given the address of **Cp** sends the preamble for **Ax** (with `enc=ecdh-p256` and its ephemeral key `epk`, omitting caller identity keys) to **Cp**. **Cp** reads the preamble, resolves the target through the registry, and connects outbound to deliver the stream to **Sx** (possibly through relay **C**). Because **Cp** opens a new *outbound* Iroh connection for each forwarded stream, it avoids the inbound reachability limits (NATs and firewalls) that constrain the Ax -> Az flow.

> **Envisioned.** Not built yet. Today a substrate dials its target itself, and nothing sends a substrate's own outbound call through a coordinator. A registry does not forward a lookup to its parent.

*   **Rp** does not have a local record for **Ax**, so it queries its parent, the global Registry **R**. **R** returns **Ax**'s location (reachable directly via **Sx** on the public internet).
*   Because **Sz** has no outbound internet access, it cannot connect to **Sx** directly. It uses the Iroh connection details of **Cp** that it got at startup. It got them by HTTP discovery or by the **Rp** -> **R** registry lookup. Then it routes the connection request through **Cp**.
*   **Sz** connects to **Cp** and sends the preamble for **Ax** (with `enc=ecdh-p256` and `epk`, omitting caller identity keys). **Cp** reads the preamble, sees that the target is on the public network, and connects outbound to deliver the stream to **Sx** (possibly through relay **C**).

#### 5. Data Transfer Characteristics

1.  **End-to-End (E2E) Encryption Handshake**:
    *   Each Iroh leg is protected by the transport (QUIC, ALPN `syneroym/0.1`). A coordinator reads the preamble in plain text to route the stream.
    *   The handshake runs when the caller asks for it with `enc=ecdh-p256` in the preamble. The Rust client (`SyneroymClient`) sets it when dialing an indirect or forwarded peer. The browser page sets it on the WebSocket tunnel path (`crates/coordinator_webrtc/templates/peer-proxy.js`). On a WebRTC data channel the page removes it before it sends the preamble, because DTLS already protects that channel.
    *   When it is set, the endpoint that serves the service (**Sz**) and the caller perform an ECDH P-256 key exchange inside the established stream. The caller sends its ephemeral P-256 key in the preamble field `epk`. **Sz** replies with its own ephemeral key and an Ed25519 signature over the tag `syneroym-e2e-handshake-v1` and both ephemeral keys. **Sz** makes the signature with its permanent identity key. The caller checks that signature against the expected host key. Both sides then use AES-256-GCM. The server side is in `crates/router/src/route_handler/encryption.rs` and `crates/router/src/e2e_channel.rs`. The browser side is `verifyAndDeriveSharedSecret` in `peer-proxy.js`.
    *   On indirect streams, the caller sends its identity line (`pubkey`, `sig`, `ts`, delegation certificate, `on_behalf` proof) as the first line inside the encrypted channel. Intermediate coordinators do not see the caller identity.
    *   The server is authenticated by the handshake signature. The caller is authenticated inside the encrypted channel.
2.  **Opaque Forwarding**: 
    *   When the handshake ran, the application payload is encrypted at the caller and decrypted only at **Sz** (or in the other direction). For a JSON-RPC route the payload is JSON-RPC 2.0 frames. wRPC is not implemented.
    *   The Coordinator **Cp** copies the bytes back and forth between streams (`copy_bidirectional`) and does not parse them after the preamble. It cannot read an encrypted payload. When the caller did not ask for `enc=ecdh-p256`, only the Iroh legs are encrypted, and **Cp** has the bytes in plain text.
3.  **Teardown**: 
    *   Once the communication finishes, either endpoint closes the stream. 
    *   Each hop independently closes its respective stream segment.

> **Envisioned.** Not built yet. Today only the server signs its ephemeral key. The planned behavior is mutual authentication: both endpoints sign their ephemeral keys with their permanent Ed25519 identity keys, so the handshake itself authenticates both ends.

---

## Consolidated Technology Stack

### Core Infrastructure & Substrate

| Layer / Concern | Technology | Notes |
|---|---|---|
| Substrate language | **Rust** (2024 edition, stable) | Memory safety; WASM compilation target; strong async ecosystem |
| Async runtime | **Tokio** 1.x | Industry standard; required by Iroh |
| P2P / relay | **Iroh** 1.4 (`iroh`, `iroh-base`, `iroh-relay`) | QUIC, NAT hole punching, Iroh relay |
| WebRTC (browser) | **webrtc-rs** (`webrtc` 0.21) | Browser-to-service via Data Channels |
| WASM runtime | **Wasmtime** 48.x LTS (WASI 0.2) | Bytecode Alliance; component model support |
| Container runtime | **Podman** (the host's `podman` command) | No daemon; Docker-compatible CLI. Rootless use is operator advice: the engine checks neither the Podman version nor the rootless mode |
| API IDL | **WIT** (Component Model, WASI 0.2) | Single source for the host and guest component interfaces. The wire surface is separate: the route preamble and the Roym JSON envelope |
| External API | **JSON-RPC 2.0** over HTTP/1.1 and framed Iroh/WebRTC streams, and an **SSE event feed** (`/_syneroym/events`, ADR-0027) | Types come from WIT. Method dispatch is written by hand. WebSocket is an optional route for one app |
| Inter-component calls | **JSON-RPC 2.0** through the Universal Proxy | Local, or over Iroh QUIC to another node |
| Local storage | **SQLite** (`rusqlite` + `sqlcipher`) | Single writer per service; see Storage & Write Arbitration |
| DHT / registry | **pkarr** 8.1 + BEP 0044 DHT | Community registry first, DHT second. The bootstrap server is Envisioned: see Layer 1 |
| Observability | **`tracing`** (logs), **`metrics`** (in-process `MemoryRecorder`) | The recorder is served as a JSON snapshot on a configured endpoint |
| Configuration | **TOML** (`toml` 1.0) | Parsed into typed Rust structs and checked at startup |

> **Envisioned.** Not built yet. Calls between components use JSON-RPC 2.0 today. The goal is **wRPC**, for high-performance streaming between components.

> **Envisioned.** Not built yet. Export of traces, metrics, and logs with **OpenTelemetry** (OTLP), and Grafana/Prometheus exporters. Today the configuration has `OtlpConfig` types, and the observability engine sets up logging, the recorder, and a sampler.

> **Envisioned.** Not built yet. Backup and replication of service databases do not exist today. The design is open. Option 1 is **Litestream**: WAL streaming to an S3-compatible store or a peer. Option 2 is Iroh WAL shipping ([PLT-RED](#plt-red-service-redundancy)).

### SynApp & Crypto Libraries

| Concern | Technology | Notes |
|---|---|---|
| SynApp component language | **Rust → WASM** (wit-bindgen 0.57) | Primary path. The Roym services are built with `cargo component build --target wasm32-wasip2` |
| OCI services | **Any OCI image** | For services that can't target WASM. The Podman engine runs the image that the manifest names |
| 1-to-1 messaging crypto | **vodozemac** 0.10 | Olm: 3DH key exchange + Double Ratchet |
| Group messaging crypto | Owner-distributed **AES-256-GCM** group key, one key per epoch | The group owner distributes the key. There is no MLS ([ADR-0013](decisions/0013-p2p-messaging-architecture.md), Amendment 1) |
| Signed records | **Signed Roym records** (`signed_record` envelope) | Built: for example the membership credentials that a SynOrg issues |
| Payment records | **Signed Roym payment records** | Built: `payment-request` and `payment-acknowledgement`. Roym records a payment that happens outside the system and does not process it |
| Verifiable Credentials | **ssi** (Rust) | **Envisioned.** W3C VC Data Model 2.0. Not built yet |
| DRM video | **Shaka Player** | **Envisioned.** Digital content delivery. Not built yet |
| Payment processing | **Stripe Connect SDK** + UPI deep links | **Envisioned.** Pluggable adapter. Not built yet |

> **Envisioned.** Not built yet. The rows marked Envisioned name libraries that are in no `Cargo.toml` or `package.json` today.

### Participant Frontend

| Concern | Technology |
|---|---|
| Hub UI | **HTML/CSS/TypeScript web app** (Vite), served by the `web` service from its asset bundle and opened in a browser |
| Shell / Core | **Envisioned.** **Native (SwiftUI / Jetpack Compose / Tauri)** — embedding the substrate for robust background execution |
| Mini-App UI | **HTML/CSS/JS (Web App)**. **Envisioned.** Loaded dynamically inside a native **WebView** |
| Client-side crypto | Built: browser WebCrypto (P-256 ECDH, Ed25519 verify) for the end-to-end handshake on the WebSocket tunnel path. A WebRTC data channel does not run it. **Envisioned.** Native bindings (mobile) / WASM bindings (desktop) |

> **Envisioned.** Not built yet. The native shell and the WebView host do not exist. `apps/` has only `roymctl`. The Hub is a web app that the browser opens today. Messaging crypto runs on the substrate.

### Developer Toolchain

| Tool | Purpose |
|---|---|
| Rust `stable` and `nightly-2026-04-06` | `stable` builds and tests. The pinned nightly runs `rustfmt` |
| `cargo` + `cargo-component` 0.21 | Build Rust → WASM components |
| `wit-bindgen` crate (0.57) | The macro generates host/guest bindings from WIT at build time. No `wit-bindgen` CLI is installed. Most `test-components` guests pin 0.55.0. `dual-build-fixture` uses the workspace version |
| `wasm-tools` | Installed by `mise`. No task calls it. It is available for inspecting components by hand |
| `deploy/docker-compose.community.yml` | Deploys the substrate image for a community node. It is not a local multi-service development stack |
| `cargo-nextest` | Test runner for the workspace suite |
| `cargo-audit`, `cargo-deny` | Known-vulnerability and license checks |
| `cargo-llvm-cov` | Coverage |
| `cargo-dupes` 0.2.1 | Duplicate-code detector behind the duplication check |
| `cargo-sweep` | Prune stale `target/` artifacts |
| Node 20 | Builds and tests the Hub UI and the end-to-end tests |
| Playwright 1.60.0 (TypeScript 5.9.3) | WebRTC end-to-end tests in `crates/substrate/tests/e2e` |
| Vite, Vitest | Build and test the Hub UI (`crates/roym_web/ui`) |
| `mise run verify` (`cargo xtask verify`) | The completion gate: fmt, clippy, and six xtask checks. The checks are file lengths, lint suppressions, module layout, change docs, duplication, and Roym service crate dependencies. It also runs the Python planning-refs script, nextest, doctests, audit, license check, and the end-to-end tests. When only docs change, it skips nextest, doctests, and the end-to-end tests |
| `roymctl` CLI | Deploy and manage apps (`app`), services (`svc`), local identities, the KEK, secrets, the App Supervisor, registry entries, sessions, aliases and short hashes, and the substrate (`substrate`, alias `node`). Also the Roym product commands (`roym`: record-signing enrollment and status, the service address, `exchange`, `membership`, `trust`, `transaction`, `group`, and backups) |

> **Envisioned.** Not built yet. `otelcol`, a local OpenTelemetry collector for a local observability stack. No tool list or collector configuration names it today.

> **Envisioned.** Not built yet. If the replication design uses Litestream, the toolchain adds the `litestream` CLI for backup and restore testing.

---




## Connectivity Substrate In Heterogeneous networks

**Built today.** Connectivity works over IP networks. A caller finds a service in the community registry first and in the Mainline DHT second. The SDK client needs a registry URL for this, or the mechanisms of a record that it was given. It then dials the hosting node over Iroh, which does direct QUIC, hole punching, and relay. Each stream starts with a route preamble that names the protocol. The node's router accepts inbound streams from Iroh and from WebRTC and hands them to the service. The rest of this section is a general design that is not built. It includes attachment points, BLE and LoRa gateways, ranked connection strategies, trying the next mechanism after a failed dial, protocol negotiation, and the wRPC adapter. Each of these is in a block marked Envisioned. Text without a marker is built.

---

### Overview

The system provides a **connectivity substrate** that lets application services talk to each other across IP networks as if they were directly connected. The substrate hides network complexity such as NAT traversal and relays.

A caller uses the SDK client (`SyneroymClient`) to connect to a service. The client does discovery and dials the node. The node's router accepts the stream, and the node handles transport establishment and protocol adaptation. See [Application Interface](#application-interface).

The design intentionally has no global overlay routing protocol. If a node receives a stream for a service it does not host, the node looks up the service in the registry. Then it forwards the stream over Iroh. See [Multi-Hop Relay (Federated Coordinator)](#multi-hop-relay-federated-coordinator).

> **Envisioned.** Not built yet. A record lists `mechanisms` (Iroh or WebRTC) and not attachment points. No BLE or LoRa transport exists. The config types `parent_coordinator.ble`, `parent_coordinator.lora`, and `[roles.coordinator.transport_bridge]` are parsed, and no code reads them.
>
> - **Attachment points.** Nodes expose attachment points. These show how a node can be reached.
> - **Constrained networks.** Gateway nodes handle routing inside constrained networks (for example BLE or LoRa meshes). Each gateway node is responsible for its own network domain.
> - **Transport differences.** The substrate hides the differences between these transports from the application.

---

### Identity Model

Two decentralized identifiers (DIDs) are used. Both are `did:key` identifiers: `did:key:h` followed by the z-base-32 encoding of the two bytes `0xed 0x01` and then the 32 bytes of an Ed25519 public key.

#### Node DID

Represents a **node runtime instance** responsible for networking and connectivity.

Example:

```

did:key:h<z-base-32 public key>

```

Node responsibilities include:

- discovery participation
- connection establishment
- transport management
- protocol adaptation
- hosting services

Nodes may also expose **management endpoints** for runtime operations.

---

#### Service DID

Represents a **service endpoint** running behind a node.

Example:

```

did:key:h<z-base-32 public key>

```

Applications connect to services using their service DID. A caller may also give a short alias (the nickname and a short hash of the service DID). The community registry resolves an alias. The DHT cannot, because a DHT lookup needs the full DID.

Service resolution maps a service DID to the node hosting that service. The record names the node in `substrate_id`.

```

Service DID → Node DID

```

The node's router routes incoming connections to the correct service.

---

### Discovery

Discovery uses a community registry and **BEP-0044 mutable records** stored in a distributed hash table (DHT). A caller asks the registry first and the DHT second.

BEP-0044 records have a **1000-byte value limit**, so records contain only minimal reachability information. The `pkarr` library rejects a signed packet that is larger. A record is one JSON text record inside a `pkarr` signed packet. To stay under the limit, the node publishes only its own node id in the Iroh address. It leaves out its direct addresses.

There is one record format, `EndpointInfo`. Its `endpoint_type` field gives two record types:

- Service records (`service`)
- Node records (`substrate`)

---

#### Service Record

Key: the Ed25519 public key that `service_id` names (the `pkarr` key). The DHT hashes it itself.

Value example:

```json
{
  "service_id": "did:key:h<service key>",
  "substrate_id": "did:key:h<node key>",
  "endpoint_type": "service",
  "mechanisms": [],
  "is_private": false,
  "not_after": 1790000000,
  "generation": 0
}
```

Purpose:

* identify which node hosts a service (`substrate_id`)

The record of a deployed service has an empty `mechanisms` list. A lookup that follows the service to its node copies the `mechanisms` from the node record. See [Connection Establishment](#connection-establishment).

A service record may carry an optional `mailbox` field: `{ "service_id": "<node DID of the mailbox host>", "key": "<mailbox public key, z-base-32>" }`. The deployer sets it at deploy time and signs it with the record, so only the holder of the member master can set or change it. It is left out of the signed JSON when the service has no mailbox, so those records are unchanged. Only a `public` service can have one. The mailbox key is derived from the member master ([ADR-0026](decisions/0026-receiver-chosen-mailbox.md)). The deploy call also carries the private half (`mailbox` in the deploy manifest). The substrate checks that it matches the record, and keeps it in the service's vault under the name `syneroym.mailbox-secret`. A sender reads the field with `resolve_peer` (`crates/router/src/net_iroh.rs`). `resolve_peer` does not need the substrate record of a peer that has a mailbox, because a receiver that sleeps has none. The substrate lookup for such a peer is limited to 3 seconds. Each node keeps the last signed record of every peer with a mailbox that it called, in `<storage.db_dir>/peer_records.db`, until the `not_after` of that record. The file is plaintext. When the registry cannot be reached, a stored record answers the lookup, and its `substrate_id` can still route a direct call.

> **Envisioned.** Not built yet. `EndpointInfo` has no `protocols` field. The caller names the protocol in the route preamble, and the router checks it against a fixed table.
>
> - A service record advertises the application protocols the service supports (for example `"protocols": ["jsonrpc"]`).

##### Service Mailbox

A node with the `mailbox` role (`[roles.mailbox]` in `SubstrateConfig`) runs the mailbox native service. It exposes the `mailbox` interface under the node DID. The service holds deferred, end-to-end encrypted messages for services that sleep or go offline.

**Sender side.** A call from a durable outbox row (a guest `enqueue`, a Conversation `deliver` or a `group-push`) to a receiver whose signed record names a mailbox makes one direct attempt that lasts at most 5 s. If the receiver cannot be reached, or it refuses the stream before it runs anything, the sender seals the call and deposits it at that mailbox. A call that carries a caller's proof for another person, or has no idempotency key, or comes from a service without a valid instance certificate, is never deposited. `receiver_mailbox` keeps the last value that is not `unknown`, so a failed lookup never erases an earlier fact. For a tracked call the sender seals from a kept seed, reads the mailbox's signed `stored` receipt from the `deposit` answer, and keeps a deposit proof for each deposit (at most 16). "Deposit first" skips the direct attempt on the call's first deposit only, so a receiver that is online gets the call at its next pull, up to about 65 seconds later than a direct call; a later attempt after a receipt it cannot trust is direct first. The outbox row is then parked as `deposited`: it sends no more direct attempts and uses no attempt of its budget. The sender asks the mailbox for the receipt once a minute, in one `status` call for all rows of one mailbox. Only a receipt that the receiver signed ends the row: `delivered` completes it, and a signed `rejected` fails it. Any other answer (expired, unknown, unsigned, a signature that does not verify, a revoked receiver key) sends the row back to direct attempts, and the next attempt deposits again with a new deposit id. A proxy-outbox row that waits this way is dead-lettered after 30 days. A service with a mailbox keeps its receiver idempotency memory for 31 days (100,000 records for each caller, 200,000 in all). Once the service holds 200,000 live records, new calls get only the node's default window until records expire, so a call that lands both directly and from the mailbox runs once only while the long window is open. The counter `substrate.proxy.dedup.long_window_closed` and a warning in the log show that the window is closed. `roymctl svc proxy-outbox` shows a `deposited` state for these rows.

**Receiver side.** Every substrate runs one mailbox receiver (the puller). It looks at each hosted service that has a recorded mailbox, a mailbox key in its vault, a stored deploy record that names a mailbox, and a valid instance certificate. It runs at start, every 60 seconds, after a certificate renewal, a KEK injection or a deploy with a mailbox, and when the node owner calls `security.mailbox-pull-now` (which waits for one full pass and answers counts). The pull always follows the stored deploy record, because it is the only record whose mailbox matches the key the substrate holds. For each service it registers the queue (the first time, when the record changes, when a claim finds no queue, and once an hour), then claims up to 32 messages, up to 8 times in a pass. A round stays inside the mailbox's visibility time, measured on the receiver's own clock only. For each message it opens the message with the service's mailbox key and checks the sender: the certificate must have been valid at the sealed send time, the send time must be neither too old nor in the future, and the sender's instance key must not be revoked now. It then checks that the method is eligible. A method is eligible when the service lists it in `mailbox_methods` (`<interface>#<method>`, set in the app manifest or with `roymctl svc deploy --mailbox-method`), or when it is Conversation `deliver` or `group-push`, which are always eligible. The call then goes through `RouteHandler::dispatch_deferred`: the same idempotency fence and dispatch as a call from the wire. The caller is the sender's master, with the sender's instance key and certificate as an unsigned proof and no capabilities, so a receiving service cannot pass the proof on. The caller also carries the mailbox DID and the stored time of the message, which a guest reads with `invocation.delivery()`; every other call answers none. The receiver acknowledges by `(sender, deposit id)`: a signed `delivered` when the service answered with a result (also a replay of an earlier result), a signed `rejected` for a failure the sender caused (`not_eligible`, `revoked`, `from_future`), an unsigned `rejected` for any other failure (a message it cannot open, and an error answer of the service as `call_failed`), and no ack when nothing ran (the fence refused the call, the call is still running, the local delivery timed out, or the service answered `-32089` / `CALL_RETRY_LATER_RPC_CODE` so the next pull delivers it again), so the message comes back after the visibility time. A local timeout only stops the wait: the call itself is never cut off halfway. It finishes and the fence records its answer, so the next claim gets that answer. After an error answer the sender goes back to direct attempts, where the receiver fence gives the same answer. The receiver writes the queue's real `max_ttl_secs` into the hosted-mailbox fact, which the receiver fence uses. It cuts the value to the open limit (7 days), because a mailbox may answer any number. The write changes only the lifetime, and only while the fact still names that mailbox, so a deploy or undeploy at the same time is never undone. A service is skipped, with a warning and a metric once an hour (`substrate.mailbox_receiver.blocked{reason}`), when it has no valid certificate, when the mailbox refused its certificate, when its key cannot be read (for example the vault is locked), or when it has no stored record. After a restart, a service is registered but not claimed until it is deployed again in this process, because its routes are registered only then; until that deploy its messages wait at the mailbox. Messages are counted in `substrate.mailbox_receiver.messages{result}`. When a service is undeployed, or its record moves to another mailbox or to none, the control plane first changes the recorded mailbox, then asks the puller to remove the old queue with `unregister` (best effort, at most 30 seconds), and removes the owner and the instance certificate last. A redeploy with no new instance certificate removes the old queue before the old certificate goes.

**Methods.** The service exposes seven JSON-RPC 2.0 methods on interface `mailbox`:

| Method | Who may call | What it does and answers |
|---|---|---|
| `info` | Any caller (anonymous or verified). | Answers open limits and version: `version`, `mailbox` node DID, `limits` (`max_bytes`, `max_messages`, `max_ttl_secs`), `max_sealed_bytes`, `receipt_keep_secs`, `visibility_secs`, `queue_lifetime_secs`, and `max_claims`. |
| `register` | Destination service instance with a verified instance certificate for that service. | Creates or refreshes the queue. Takes the service's current signed record and, optionally, the owner's child token (`child_token`). Answers `RegisterAnswer` with the limits of the queue now and the queue lifetime deadline. A refused child token refuses the whole call with `passport_refused` (`-32051`). |
| `unregister` | Destination service instance with a verified instance certificate for that service. | Removes the queue and expires its stored messages. Answers `UnregisterAnswer` (`removed: bool`). |
| `deposit` | A service instance with a verified instance certificate. | Deposits a sealed message into the destination queue. Runs fair eviction if full, evicting unclaimed messages before in-flight claimed ones. Answers `Receipt::Stored`, signed by the mailbox's node key over the mailbox DID, destination, sender, deposit id, SHA-256 of the sealed bytes, time-to-live and time. An identical repeated deposit answers the stored receipt again. |
| `claim` | The destination service instance with the newest certificate seen for that queue. | Claims up to N messages (bounded by 32, default 32). Hides claimed messages for the visibility time. Answers `ClaimAnswer` with a list of `ClaimedMessage` and `visible_again_at_secs`. |
| `ack` | The destination service instance with the newest certificate seen for that queue. | Acknowledges claimed messages as `delivered` (carrying the receiver's signature) or `rejected`. Removes the message body and retains the receipt. Answers `AckAnswer`. |
| `status` | The original depositor of each requested deposit id (service instance). | Returns receipts for requested deposit ids (`Receipt::Unknown` for requested ids not deposited by this sender). Answers `StatusAnswer`. |

**Signed `stored` receipt.** The mailbox signs every `stored` receipt with its node key. The signature covers a statement with the domain tag `syneroym-mailbox-stored-v1`, the mailbox DID, the destination, the sender, the deposit id, the SHA-256 of the sealed bytes, the time-to-live and the time. The mailbox DID is the `did:key` of the node key, so the receipt carries no certificate and a verifier checks the signature against the mailbox DID that the receiver's signed service record names. A sender that reads a `stored` receipt with a missing or bad signature handles it as before, as not delivered. A seeded seal takes its HPKE ephemeral key from a random 32-byte seal seed, so the seed, the plaintext and the mailbox key rebuild the exact sealed bytes. A sender can later show the receipt together with the seed and the plaintext of a seeded seal, so that anyone can check which message the mailbox stored (`DepositProof` in `mailbox_format`). A tracked call's sender reads the `deposit` answer, checks that receipt and keeps a proof; a plain `enqueue` still ignores it.

**Store.** The mailbox stores its state in `<storage.db_dir>/mailbox.db`, an SQLite database in WAL mode. The store is plaintext. It tracks:
- `queues`: destination DID, limits, queue lifetime deadline, newest instance certificate seen, signed endpoint record, and next republish deadline.
- `messages`: seq, destination DID, sender DID, deposit id, size, sealed ciphertext body, deposit time, expiry time, visibility timeout, and claim count.
- `receipts`: sender DID, deposit id, destination DID, content hash, deposit time, TTL, receipt JSON, expiry time, and a `settled` flag. A receipt is settled when its message body is gone (delivered, rejected, expired or evicted).

A queue row holds no limits. The limits of a queue are worked out at each call (see "Dedicated mailboxes and passports"). The passport leases are in a second file, `<storage.db_dir>/mailbox_passports.db`.

**Limits and defaults.** Open mailbox settings in `[roles.mailbox]`:
- `db_name`: SQLite file name under `storage.db_dir` (default: `"mailbox.db"`).
- `max_queue_bytes`: maximum total bytes per queue (default: 5,242,880 bytes / 5 MiB).
- `max_queue_messages`: maximum messages per queue (default: 500).
- `max_ttl_secs`: maximum message time-to-live (default: 604,800 seconds / 7 days).
- `receipt_keep_secs`: how long receipts are kept after message completion or expiry (default: 1,209,600 seconds / 14 days).
- `max_settled_receipts`: maximum receipts kept for messages the node no longer holds (default: 100,000). See "Receipts and claims limit".
- `visibility_secs`: duration a claimed message remains hidden after claim (default: 300 seconds / 5 minutes).
- `queue_lifetime_secs`: idle time without a registration or claim before a queue and its messages are swept (default: 2,592,000 seconds / 30 days).
- `max_total_bytes`: total storage cap across all queues on the node (default: 1,073,741,824 bytes / 1 GiB).
- `max_queues`: maximum number of queues on this node (default: 10,000).
- `deposits_per_minute_per_sender`: maximum deposits per sender DID per minute (default: 60).
- `deposits_per_minute_total`: maximum deposits across all senders per minute (default: 6,000).
- `register_per_minute_per_master`: maximum registrations per minute from one master DID (default: 10).
- `register_per_minute_total`: maximum registrations per minute across all masters on this node (default: 120).
- `receiver_calls_per_minute_per_master`: maximum receiver calls (`claim`, `ack`, `unregister`) per minute from one master DID (default: 120).
- `receiver_calls_per_minute_total`: maximum receiver calls per minute across all masters on this node (default: 24,000, enforced to be at least 2 × `max_queues`).
- `sweep_interval_secs`: interval between background sweeps, in seconds (default: 60).
- `republish_interval_secs`: interval between republishing stored service records, in seconds (default: 3,600).

**Fair eviction and mailbox cap.** When a queue exceeds its message or byte limits, the mailbox evicts messages from the sender that currently holds the most bytes in that queue. Unclaimed messages are evicted first before claimed in-flight messages. An evicted message is marked as an unsigned `Receipt::Expired`. If the depositor itself holds the most bytes, the new deposit is refused with `queue_full` (`-32042`). When the node-wide `max_total_bytes` cap is reached, new deposits are refused with `mailbox_full` (`-32044`) without cross-queue eviction.

**Newest-certificate rule.** The mailbox accepts `claim` and `ack` only from the instance holding the newest valid certificate seen for that queue (highest `issued_at_secs`). If two instances have identical `issued_at_secs`, the one whose `temporary_did` matches the recorded newest certificate is accepted; if neither matches, the first to arrive wins. If an instance certificate is revoked in the master anchor, requests are refused with `not_an_instance` (`-32045`). Positive revocation checks are cached for up to 15 seconds to bound lookup load during claim/ack loops. If a caller presents a certificate older than the newest seen, requests are refused with `stale_instance` (`-32046`).

**Receipts and claims limit.** When a message is acknowledged as delivered or rejected, the message body is deleted, and the receipt is retained for 14 days, or for less time when the node holds more than `max_settled_receipts` settled receipts. In that case the senders that hold the most settled receipts lose their oldest receipts first, so one sender cannot push the receipts of others out. A pass drops a little more than the excess (1% of the cap, at most 1,000 receipts), and a cap that was lowered is worked off at start and in each sweep. A deposit is never refused because of this cap. The receipt of a message the node still holds is not counted: the message limits already bound it. A receipt is at most 4 KiB, so the settled receipts need at most about 450 MB of disk, and a typical row is near 1 KB. This budget is separate from `max_total_bytes`. A sender that asks about a dropped receipt reads `unknown` and goes back to direct attempts. An identical retry with the same deposit id after the drop is stored as a new message, because the idempotency of a deposit lasts as long as its receipt. The gauge `substrate.mailbox.settled_receipts` shows the count. If a message is claimed 5 times without an acknowledgement, the mailbox closes it automatically with an unsigned `Receipt::Rejected` (reason `too_many_claims`) after its 5th visibility window ends.

**Dedicated mailboxes and passports.** The owner of a mailbox host can raise the limits of the queues of one service owner. The host issues a passport (`roymctl mailbox passport issue`): ability `mailbox/use` on `substrate:<mailbox node did>/mailbox`, audience the service owner's DID, signed by the host's passport root (its verified controller, or its node DID when it has none; no other key counts). The facts `max_bytes`, `max_messages` and `max_ttl_secs` raise the limits of each queue, and `max_services` is the most distinct member masters that may hold a queue under the passport. The service owner deploys with `--mailbox-passport <file>`. The owner's key signs one child token for each member master whose service uses that mailbox, with the passport as its one proof, and the deploy call carries it (`child-token` in `mailbox-credentials`). The substrate checks the token offline at deploy (it must be for the service and for the mailbox that the record names), keeps it in the service vault under the reserved name `syneroym.mailbox-passport`, and the receiver sends it in `register` (`child_token`). The mailbox takes the instance certificate from the verified caller proof, never from the request body. It runs the offline passport checks, then the revocation lookup of every chain edge (at most 4 s; a lookup that fails or times out counts as not revoked), and writes a lease keyed on `(passport id, member master)`. The lease ends at the earliest of the passport expiry, the child token expiry and 30 days after the last `register`. The limits of a queue are `max(open limit, fact)` for each of the three limits, from the running lease of its master, and are read at each `register` answer and each `deposit`. A fact below the open limit is ignored, and `max_ttl_secs` is cut to 30 days. A master with a running lease is not refused by `max_queues`. When the lease ends or the passport is denied, the queue falls back to the open limits at the next call, and fair eviction may then remove several messages at once. A refusal that holds for the passport itself (`revoked`, `untrusted_root`, `wrong_capability`) also ends the existing lease of that master under that passport. A denied passport is refused before the revocation lookup. If the mailbox refuses the child token, or cannot check it (an internal error marked `data.kind = "passport_unavailable"`, or no answer in time), the receiver logs a note (`passport_refused` or `passport_unavailable`) and registers again without it, so the queue keeps the open limits and the owner's service keeps its deferred delivery. A sender still asks for a time-to-live of at most 7 days, so a longer `max_ttl_secs` has no effect yet.

**Choosing a mailbox with `auto`.** A service can name its mailbox host by node DID, or write `mailbox = "auto"` in the manifest, `--mailbox auto` in `roymctl svc deploy`, or `--mailbox <service>=auto` in `roymctl app deploy`. The deployer then reads the open mailbox list of one registry (`GET /mailboxes`: `--registry-url` for roymctl, `substrate.registry_url` for the supervisor) and takes the first entry of the rendezvous ranking. The ranking key is the logical service ref text (`<app_instance_id>/<service_name>`) for a service of a plan, or the service id for a single service deployed with `svc deploy`. So all members of one service get one mailbox host. The choice is pinned: roymctl writes the node DID into the plan before the journal records it, and the supervisor writes it into the stored plan at `submit`. A stored plan never holds `auto`. A later deploy keeps the earlier mailbox, in this order: the stored plan of the instance, then the mailbox in the current record of a member (supervisor and `svc deploy`), then the list. A kept mailbox stays even when it has left the list, because a different mailbox means a new signed record and the messages that wait at the old mailbox would be lost. An explicit node DID always wins. The deployer does not check that the chosen mailbox answers. `auto` works only when the list registry, the registry of the mailbox node and the registry the hosting node publishes to are one registry. `roymctl` compares the list registry with the registry of the hosting node when it can read the node facts, and refuses a known difference. The supervisor cannot check this before it stores the plan. `roymctl supervisor status` shows the mailbox of each member.

**Hourly republish.** While a queue is alive, the mailbox background worker republishes the receiver's signed service record to the host node's own community registry once every hour (and to the Mainline DHT when `enable_bep0044_dht` is on). The registry rejects records with older timestamps with HTTP 409 Conflict. On conflict, the mailbox retries republishing at the normal republish interval (a registry conflict skips DHT publish for that attempt until the conflict resolves).

**Error codes.** Mailbox JSON-RPC 2.0 error codes:

| Code | Name | Meaning |
|---|---|---|
| `-32040` | `unknown_destination` | The destination queue does not exist. |
| `-32041` | `too_large` | The sealed message exceeds 64 KiB (`MAX_SEALED_BYTES`). |
| `-32042` | `queue_full` | The queue is full after fair eviction. |
| `-32043` | `rate_limited` | Sender, receiver, or node deposit, register, or receiver call rate limit exceeded. |
| `-32044` | `mailbox_full` | Total mailbox storage cap (`max_total_bytes`) reached. |
| `-32045` | `not_an_instance` | Caller did not present a valid, unrevoked service instance certificate. |
| `-32046` | `stale_instance` | A newer service instance certificate already holds the queue. |
| `-32047` | `bad_record` | The service record is malformed, names another service, names another mailbox, is private, or has expired. |
| `-32048` | `duplicate_deposit` | Deposit ID was already used with different destination, content, or TTL. |
| `-32049` | `unauthenticated` | Caller context lacks required authentication level. |
| `-32050` | `ttl_too_long` | Message TTL exceeds the queue's `max_ttl_secs`. |
| `-32051` | `passport_refused` | The child token of `register` was refused. `data.code` says why (`expired`, `denied`, `not_bound`, `untrusted_root`, `wrong_capability`, `revoked`, `limit_reached`, `malformed`, ...). Nothing was written. |

---

#### Node Record

Key: the Ed25519 public key that the node's `service_id` names. For a node record, `substrate_id` is the same as `service_id`.

Node records advertise the **mechanisms** that can be used to reach the node.

Example:

```json
{
  "service_id": "did:key:h<node key>",
  "substrate_id": "did:key:h<node key>",
  "endpoint_type": "substrate",
  "mechanisms": [
    { "iroh": { "endpoint_addr_bytes": "<hex>", "relay_url": "https://relay.example.net" } }
  ],
  "is_private": false,
  "not_after": 1790000000,
  "generation": 0
}
```

Mechanism types (`EndpointMechanism`):

| Variant  | Meaning                                                                                  |
| -------- | ---------------------------------------------------------------------------------------- |
| `Iroh`   | Reachable over Iroh. It holds the Iroh address of the node and an optional relay URL.    |
| `WebRtc` | Reachable over a WebRTC peer (`peer_id`). The Rust SDK client does not dial this mechanism. |

No node publishes a `WebRtc` mechanism today. The variant is only defined.

Direct QUIC is part of the `Iroh` mechanism. The record keeps only the node id and the optional relay URL. It does not keep direct addresses. Iroh finds a direct path itself.

> **Envisioned.** Not built yet. Records have no typed attachment points and no gateway mechanism.
>
> Node records advertise **attachment points** where the node can be reached.
>
> ```
> nodeA
> attachments:
>   i:abc123
>   g:gw1:ble
> ```
>
> | Prefix | Meaning                              |
> | ------ | ------------------------------------ |
> | `i`    | Iroh relay/home node                 |
> | `g`    | gateway node responsible for routing |
>
> Example interpretation:
>
> * reachable via Iroh relay
> * reachable via BLE gateway `gw1`
>
> Gateway nodes publish their own node records.

---

#### Registry first, DHT second

A node publishes its record to its community registry (`POST /register`). When the DHT is enabled (`enable_bep0044_dht`), it also publishes the same signed packet to the Mainline DHT in the background. If a registry is configured and refuses the record, the publish fails.

A lookup asks the registry first (`GET /lookup/<id>`). It asks the DHT only if the registry gave no record or no registry is configured. A record that came from the DHT is then written back to the registry, so the next lookup finds it there.

A lookup checks every record it gets:

- The record must be signed by the key that its `service_id` names, and its `not_after` must not have passed.
- If the caller asked for a full DID, the registry's answer must be the record for that DID.
- A registry answer that fails these checks ends the lookup. The lookup does not fall back to the DHT.

The community registry may have a parent registry (`parent_registry_url`). A registry passes each public record on to its parent.

A registry also serves curated lists from its config, such as `GET /coordinators?transport=iroh-relay`. The response contains `max_age_secs` and an array of coordinator entries (`transport`, `url`, `info_url`, `operator`). At startup the registry normalises URLs (lowercasing scheme and host, removing default ports and trailing slashes) and rejects invalid URLs or duplicates. The registry also checks `parent_registry_url` at startup and refuses to start if it is not a valid `http` or `https` URL, or has a query, a trailing dot in the host, or consecutive slashes in the path. When its own list is empty and `parent_registry_url` is set, the registry forwards the request to its parent. Forwarding stops after 3 hops. If the parent fails, returns an invalid body, or cannot be reached, the registry returns `502 Bad Gateway`. Entries are ranked with a deterministic SHA-256 rendezvous key over the chooser DID and the normalised URL. A list request carries the number of forwards made so far, and a request with `h` forwards may take `10 s × (4 − h)`: a client waits 40 s, the first forward 30 s, then 20 s and 10 s. So an inner registry answers `502` before the outer one stops waiting. A substrate with no `parent_coordinator.iroh.url` uses the list to find its home relay (see [Relay and Registry Configuration](#relay-and-registry-configuration)).

The registry serves a second list, `GET /mailboxes`, from `[[roles.community_registry.mailboxes]]`. An entry has `service_id` (the node DID of the mailbox host) and `operator`. The registry checks each `service_id` as a node DID at startup and refuses to start on a bad one or a duplicate. The route takes no filter. It is **not** forwarded to the parent registry, even when the own list is empty: a mailbox keeps the record of a sleeping receiver alive only in the registry of its own node, and a registry lookup never asks the parent, so a mailbox from a parent list would leave senders on this registry without the record once it expires. For the same reason an operator lists only mailboxes whose node publishes to this registry. Entries are ranked with the same SHA-256 rendezvous key as the coordinator list (see [Choosing a mailbox with `auto`](#service-mailbox)).

A coordinator that sets `share_in_registry` and `community_registry_url` registers itself at startup, with retries, and again every hour (every minute after a failure). `/v1/info` shows the DID it registers under and whether the last registration was accepted (`registry`). This does not reflect records lost if the community registry restarted between refreshes. The record lets a caller that knows only the DID of the coordinator find its Iroh address and relay URL, and then dial it as the entry point. Set `share_in_registry` on a coordinator that callers dial this way. Leave it off on a coordinator that only serves as the home relay of substrates, because those substrates take its URL from `parent_coordinator.iroh.url`. No other routing step reads this record: a stream reaches a target through the record of the target substrate. The record uses the key of the coordinator. It is separate from the record of any substrate that runs on the same node. It is also separate from the curated `/coordinators` list, which the registry operator writes by hand.

---

#### Record freshness

- **Republish.** A substrate republishes its own record and the stored record of every service it hosts every hour. It sends the stored records again as they are, because it holds no key that could sign them again. An operator can force a republish.
- **Registry expiry.** The registry removes an entry after the record's `ttl`, or after 2 hours when the record has none. A sweep runs every 15 minutes.
- **Record lifetime.** The `not_after` field is a Unix time. A node record is signed with a `not_after` 30 days ahead. A reader treats a record whose `not_after` has passed as absent. A substrate warns when a stored service record is within 7 days of its `not_after`.
- **Last writer wins.** A newer record from the same signer replaces an older one. The registry compares the `pkarr` timestamp of the signed packet. It refuses an older record. It accepts a record with the same timestamp only if the bytes are identical. It then treats that record as a refresh. The DHT applies its own sequence-number rule.
- **Generation.** The `generation` field is a counter that a reader uses to tell one record of a service from another. The registry does not enforce it.

---

#### Record visibility

A service is deployed with one of three visibility values (`Private`, `Internal`, `Public`). The visibility value decides who can learn that the service exists. `Private` is the default.

| Visibility | Record                                                  | Where it goes                                                               |
| ---------- | ------------------------------------------------------- | --------------------------------------------------------------------------- |
| `Private`  | None in a registry. `roymctl svc deploy --record-out` can write a signed record file with `is_private` set to `true`. | Nowhere. The deployer gives the record file to the callers. |
| `Internal` | `is_private` is `true`.                                 | The local registry only. It is not sent to a parent registry or to the DHT. |
| `Public`   | `is_private` is `false`.                                | The local registry, then the parent registry, and the DHT.                   |

A caller reaches a `Private` service through a signed record file that the deployer gives to the callers. `SyneroymClient::new_with_record` checks the record. If the record has no `mechanisms`, `connect()` looks up the hosting node under `substrate_id`. This works because a node publishes its own record to its registry. When the DHT is on, the node also publishes its record to the DHT. See [ADR-0018](decisions/0018-service-record-visibility.md).

---

### Node Runtime

Every host runs a substrate. A client that is not a host needs no substrate. It uses the SDK client, which builds its own Iroh endpoint.

Responsibilities of a substrate include:

* discovery: the registry client (`RegistryClient`) publishes records and looks them up
* endpoint/service registry: a local `EndpointRegistry` of the services it hosts, and, in the community registry role, the HTTP registry
* transport management: the `ConnectionRouter` accepts inbound streams
* connection establishment: it dials the next hop over Iroh, with retries, when it forwards a stream
* protocol adaptation: the router picks a fixed adaptation stage for each route

Nodes may host multiple services.

---

### Application Interface

Callers connect with the SDK client. `SyneroymClient::connect` looks the service up and dials the hosting node. `request` sends a JSON-RPC call built from a method name and parameters. `request_raw` sends a JSON-RPC request that the caller built and returns the JSON-RPC response. `passthrough` copies bytes both ways between a local TCP stream and a stream to the service.

A WASM service has no listen or accept call. The node accepts inbound streams on each transport (Iroh QUIC and WebRTC) and hands every stream to the router. The router reads the route preamble and passes the stream to the service. A TCP or container service runs its own TCP listener, and the `TcpProxy` stage connects to it. A server-side `listen` and `accept` interface is not part of the design.

Connections are byte streams. `IrohStream` and `WebRTCStream` implement `AsyncRead` and `AsyncWrite`.

On a `raw://` stream to a TCP service, the node copies bytes both ways and does not interpret or modify them. On a `raw://` stream to a WASM component, the node reads one framed first message and the `dir` parameter. Then it hands the stream to the guest. The node parses a `json-rpc://` route as JSON-RPC, and the route gets the adaptation stage of its target. The node parses an `http://` route to a WASM or native service as HTTP. It serves blobs, assets, and declared routes, and treats the rest as JSON-RPC. An `http://` route to a TCP service is copied as bytes.

---

### Transport Layer

Transport adapters provide network connectivity. Two are built:

* Iroh: QUIC with NAT hole punching and relay
* WebRTC data channels, used on the browser path

TCP is not a transport here. `TcpProxy` is a service stage that forwards a stream to a TCP host and port, for container services.

Each transport accepts inbound streams and hands them to the router. A caller connects out. A WASM service never accepts connections itself. A TCP or container service runs its own TCP listener, and the `TcpProxy` stage connects to it.

The SDK client goes through the `mechanisms` of a record in order. It dials only `Iroh` mechanisms. It skips a `WebRtc` mechanism.

> **Envisioned.** Not built yet. The SDK client has no choice logic beyond the record order, and no third transport exists.
>
> - Transports are chosen at run time from information about how a node can be reached.
> - Additional transports (for example BLE and LoRa) are added with no change to the core.

---

### Path Construction

Today the SDK client does not build connection strategies. It takes the `mechanisms` of the record and dials the first `Iroh` one. The SDK builds its Iroh endpoint with no relay and no address lookup. It uses a relay only when the record carries a `relay_url`. The record holds the node id and that relay URL, so without a `relay_url` the SDK has no address to dial. Iroh itself chooses between a direct path and the relay.

> **Envisioned.** Not built yet. No code builds or ranks strategies.
>
> The **caller node runtime** builds connection strategies after discovery.
>
> Inputs:
>
> * local node capabilities
> * remote node attachments
> * available transport adapters
>
> Output:
>
> * candidate connection strategies
>
> Example strategies:
>
> Iroh Connectivity:
>
> ```
> strategy: iroh_connect
> iroh_node: abc123
> ```
>
> Gateway Route:
>
> ```
> strategy: gateway
> gateway_node: gw1
> target_node: nodeA
> ```
>
> Strategies are ranked by preference:
>
> ```
> direct > hole punching > relay > gateway
> ```
>
> Today Iroh orders the first three inside its library. A path is a **connection strategy**, not a full list of hops.

---

### Gateway Nodes

> **Envisioned.** Not built yet. Today a node that does not host a service forwards the stream over Iroh to the next hop (`relay_to_next_hop`). It does not bridge to BLE or LoRa.
>
> Gateway nodes bridge constrained networks such as BLE or LoRa.
>
> Example topology:
>
> ```
> Client Node
>    │
> Internet
>    │
> Gateway
>    │
> BLE Mesh
>    │
> Target Node
> ```
>
> Gateway responsibilities include:
>
> * transport bridging
> * local network routing
> * connection forwarding
>
> Caller nodes connect to a gateway and request forwarding to a target node.
>
> Example gateway request:
>
> ```
> CONNECT nodeA service svc123
> ```
>
> The gateway handles all routing inside the constrained network.

---

### Connection Establishment

Connection establishment proceeds as follows. The SDK client (`SyneroymClient::connect`) runs these steps. The router uses the same lookup when it forwards a stream. The client needs a registry URL or a list of mechanisms that it was given. With neither, `connect` fails immediately. The lookup asks the registry first. It asks the DHT only when the registry gives no record, or when no registry URL is set. It asks the DHT only if the DHT is on.

Resolve service:

```
service_record = lookup(service_id)    // registry first, DHT second
```

This returns the service record. It names the node that hosts the service in `substrate_id`.

Resolve node:

```
node_record = lookup(service_record.substrate_id)
```

The client asks for this second lookup (`resolve = true`). The lookup runs only when the first record is a service record (`endpoint_type` `Service`). It copies the `mechanisms` of the node record into the result. A call to a node DID makes one lookup.

Attempt connection. The client goes through `mechanisms` in order:

- For an `Iroh` mechanism, it dials with `endpoint.connect(addr, "syneroym/0.1")`. The dial has a timeout (10 seconds by default).
- It skips a `WebRtc` mechanism.
- If the Iroh dial fails or times out, the client returns that error. It does not try another mechanism.
- If no mechanism can be dialed, the client returns "No supported communication mechanism found".

> **Envisioned.** Not built yet. The SDK client returns the first failed Iroh dial error and skips the other mechanisms.
>
> - **Try each path until one connects.** The client builds candidate paths and tries them in order until one succeeds.
>
>   ```
>   1 iroh_connect
>   2 gateway_route
>   ```
>
>   ```
>   for path in paths:
>       conn = try_connect(path)
>       if success:
>           break
>   ```

---

### Protocol Negotiation

The first line of every stream is the route preamble:

```
<scheme>://<interface>|<service_id>[?enc=...]
```

The scheme names the protocol: `json-rpc://`, `http://`, and `raw://`. The scheme `wrpc://` is reserved. The node's router checks the scheme against a fixed table. It answers an unsupported protocol with a typed error.

The router picks an adaptation stage from the scheme and the kind of target service. See [Protocol Adaptation](#protocol-adaptation).

> **Envisioned.** Not built yet. No handshake exchanges protocol lists. A planned design is in [LFC-VER](#lfc-ver-versioning--migration-flow).
>
> - **Negotiation.** The client declares the intended protocol. The server checks whether the service supports it. If the protocols differ, a compatible **protocol adapter** may be selected.

---

### Protocol Adaptation

Protocol adapters let different application protocols work together. The router has three adaptation stages (`AdaptationStage`):

- `None`: the payload already matches what the service expects.
- `JsonRpcToWasm`: the stage turns JSON-RPC into a typed call to a function of a WASM component. The result goes back as JSON-RPC.
- `JsonRpcToWrpc`: reserved for wRPC. The router never picks it today. A `wrpc://` stream to a WASM or native service gets the unsupported-protocol error (`-32091`).

Connection pipeline:

```
Client Application
   │
JSON-RPC
   │
Transport
   │
Server Node Runtime
   │
JSON-RPC → WASM Adapter
   │
WASM component function
```

Adapters operate at the application protocol level and do not interact with transport logic.

Adapters are deployed on the **server side** to keep clients simple.

> **Envisioned.** Not built yet. The wRPC protocol is not implemented. JSON-RPC is the only RPC wire protocol.
>
> - **JSON-RPC to wRPC adapter.** A JSON-RPC client calls a wRPC service.
>
>   ```
>   Client Application
>      │
>   JSON-RPC
>      │
>   Transport
>      │
>   Server Node Runtime
>      │
>   JSONRPC → wRPC Adapter
>      │
>   wRPC
>      │
>   Service
>   ```

---

### Connection Handling Logic

Runtime flow of a call from the SDK client:

```
look up the service record (registry first, DHT second)
look up the node record named by substrate_id, take its mechanisms
dial the first Iroh mechanism
send the route preamble
the node's router plans the pipeline (transport, encryption, adaptation, service stage)
return the stream or the response to the application
```

The router also checks the caller's identity, ends the end-to-end encryption when the preamble asks for it, and dispatches to the service.

> **Envisioned.** Not built yet. No code builds candidate paths or attaches an adapter on a protocol mismatch.
>
> ```
> resolve service DID
> resolve node DID
> build candidate paths
> establish transport connection
>
> if client_protocol != server_protocol:
>     attach protocol adapter
>
> return connection to application
> ```

---

### Routing Model

The architecture avoids global routing.

Responsibilities are separated as follows:

| Component    | Responsibility                                 |
| ------------ | ---------------------------------------------- |
| Caller node  | pick a mechanism from the record (the first `Iroh` one) |
| Transport    | carry bytes                                    |

Discovery only exposes **network entry points**, not complete network paths.

> **Envisioned.** Not built yet. No node role routes inside a BLE or LoRa network. (The `client_gateway` role is a different thing: an HTTP proxy.)
>
> | Component    | Responsibility                |
> | ------------ | ----------------------------- |
> | Gateway node | perform local network routing |

---

### Minimal Initial Implementation

The implementation includes:

Discovery:

* community registry first, BEP-0044 DHT second

Transports:

* direct QUIC, through Iroh
* Iroh NAT traversal
* Iroh relay, WebRTC data channels with STUN, and the WebSocket tunnel

Protocol adaptation:

* JSON-RPC → WASM component call

Application API (SDK client):

```
connect
request / request_raw / passthrough
```

Additional transports, gateways, and protocol adapters can be added later without changing the core architecture.

---

## Target Designs (Addendum)

### Syneroym: Substrate Feature Implementation Design

This part gives design details for the features in the [Feature Specification](system-requirements-spec.md#target-specifications). The Layer 1 to 4 sections above give the official definitions of the layers. Each Phase section below adds details for one group of topics.

> **Note:** Only sections with complex architectural questions are expanded here. Simple mappings are omitted.
>
> **The phases are targets.** A phase is a planned group of work, not a record that the work is done. Each Phase section has built parts and Envisioned parts. Text with no marker is built. Text under the Envisioned marker is not built. The [traceability matrix](planning/traceability-matrix.md) gives the status of each requirement.

---

## Phase 0: Core Architecture Implementation

### [TOP-PRM] Core Primitives (`SynSvc`) vs. Control Plane Overlay (`SynApp`)

*   **Manifest Compiler & Orchestrator Boundary:**
    *   **Design:** `SynApp` is an immutable `DeploymentPlan` generated from a versioned `SynAppManifest`. The `app_orchestration` crate (`crates/app_orchestration`) acts as the compiler. It parses TOML/JSON manifests, resolves topological constraints, and checks for cycles. It does not deploy. `roymctl` runs the compiler, the Control Plane service on each node deploys the plan, and the App Supervisor reconciles it (see [Layer 2](#layer-2--substrate-runtime), Deploy and lifecycle).
    *   **Domain Models:** Strongly typed definitions specify `AppBlueprintId`, `AppInstanceId`, `LogicalServiceName`, `ServiceId` (the explicit physical ID, a `did:key:...` string), `LogicalServiceRef`, and `InterfaceName` to keep roles separate from execution instances. Three more types serve the resolver: `AppDid` (the app instance's own master DID), `AppScope` (`Local(AppInstanceId)` or `Foreign(AppDid)`), and `TopologyKey` (an `AppScope` plus a `LogicalServiceName`).
    *   **Dependency Resolution (ManifestCatalog):** Dependency resolution uses a `ManifestCatalog` trait. This avoids network and filesystem I/O during the pure planning phase. `SynApp` dependencies use explicit `Spawn` (inline instantiation) or `Bind` (reference an existing `AppInstanceId`) modes.

### [TOP-ADR] Service Addressing and Resolution Topology

*   **Logical Resolution Integration (Above the Router):**
    *   **Design:** Logical resolution sits strictly *above* the physical network router. The router still uses explicit `ServiceId`s (DID-keys). The resolver translates a `LogicalServiceRef` to an explicit `ServiceId` via the App Registry.
    *   **Selection Topology:** The Resolver/Selector has three modes:
        *   **Singleton:** Returns the sole eligible member.
        *   **Redundant:** Uses round-robin selection for unkeyed calls. Uses rendezvous selection for keyed calls.
        *   **Sharded:** Selects a member by routing key. The compiler never emits it today: see the Envisioned note below this list.
    *   **Rendezvous Determinism:** Keyed `Redundant` calls, and the hash and entity-tag strategies of `Sharded`, use strict deterministic rendezvous hashing (the consistent-hashing strategy) with BLAKE3. The input is strictly length-prefixed to prevent collisions between different inputs: `hash(len(domain_separator)||domain_separator || len(service_name)||service_name || len(routing_key)||routing_key || len(service_id)||service_id)`, where lengths are encoded as `u64` big-endian. The `domain_separator` is the `AppInstanceId` for a `Local` app and the `AppDid` for a `Foreign` app. The engine compares the 32-byte digests as unsigned values in lexicographic order. The highest digest wins. If two digests collide, the tie-breaker is the canonical `ServiceId` bytes: a lexical sort selects the highest value.
    *   **Scatter-Gather (Execution Pattern):** The routing layer does not support global, cross-entity multi-range queries natively. Suppose a service requires a global range query that spans multiple chunks. Then the Substrate Resolver provides a `resolve_all()` method that returns `{ topology_epoch, members: [ServiceId] }`. This gives the calling application an epoch-consistent snapshot. The caller must broadcast the query, gather the results, handle partial failures, manage timeouts, and order and paginate the combined results.
    *   **Caching and Invalidation:** The resolver caches the `ResolvedTopology` (the full member set and epoch, not the selected member), keyed by `TopologyKey`. An entry is dropped in three cases. First, its `cache_ttl` has passed. Second, its `not_after` time has passed. The entry then fails to resolve and is not served stale. Third, a caller calls `register` or `invalidate`. A cache hit does not compare epochs against the registry. There is no second, route-level cache: the proxy resolves again on each call.
    *   **Callers Outside the App:** A caller that is not part of the app instance names the app by its `AppDid`. The resolver then uses `AppScope::Foreign`. The entry comes from a verified, signed topology document. It is not an entry that the supervisor pushed. The two lookups are in [Logical Discovery for Callers Outside the App](#4-logical-discovery-for-callers-outside-the-app) ([ADR-0022](decisions/0022-two-tier-logical-service-discovery.md)).

> **Envisioned.** Not built yet. The resolver can already select a member in `Sharded` mode, but the compiler never emits `Sharded`, so nothing chooses it.
>
> - **Sharded:** Supports dynamic sub-strategies declared in the manifest. Today a manifest can declare a `sharding_strategy` and the compiler copies it into the plan, but nothing reads it to choose `Sharded`. **Important Disclaimer:** The routing layer is stateless. It determines the *target ServiceId* but does not manage data placement. Stateful sharded applications must use underlying replication, migration or both, coordinated by ownership epochs. This ensures that the selected target actually holds the requested state.
> - **Hash Sharding (Pure Hash):** Uses deterministic rendezvous hashing over the entire `routing_key`. This provides a statistically uniform key distribution. The request load is not necessarily even, because the data can be skewed. **Use Case:** Compute-oriented workloads or strictly point-lookup KV stores.
> - **Entity-Tag Sharding (Data Locality):** The routing key is a strict typed contract: `{ partition_key: byte[], item_key: byte[] }`. Today the routing key is plain bytes. The resolver treats the bytes before the first `0x00` as the `partition_key` (e.g., a tenant ID). It applies rendezvous hashing *only* to those bytes. This guarantees that requests for a specific logical entity consistently *resolve* to the same eligible `ServiceId` within a given epoch. **Use Case:** Multi-tenant SaaS or entity-bound time-series. **Caveat (Tenant Skew):** A very large entity can create a severe hotspot. If an entity exceeds the capacity of a single instance, apps must implement sub-sharding with a composite partition structure (e.g., `{ tenant_id: byte[], shard_id: byte[] }`).
> - **Range Sharding (Ordered Key Space):** Maps contiguous, non-overlapping ranges of the routing key space to specific `ServiceId`s. The resolver validates the range table each time it selects a member: the chunks must be contiguous and completely cover the key space from `-inf` to `+inf` (no gaps or overlaps are allowed). It then looks up the incoming routing key in the sorted table using byte-lexicographical ordering. A manifest cannot declare `range_sharding`, because the manifest cannot name members that do not exist yet. The plan is to configure the key space partitioning dynamically with a range routing table. That table is not built. **Use Case:** Stateful services (databases/KV stores) requiring ordered scan support.
> - **Weighted rendezvous hashing:** Future revisions may add weighted rendezvous hashing, to allow for service instances with unequal capacity.

### [TOP-REG] Types of Registries in the Ecosystem

*   **Contextual App Registry & Topology Resolver:**
    *   **Design:** A registry abstraction (`AppRegistry` trait) lives outside the router and manages topology state. A separate Selector routes requests. This keeps mutable state out of the resolution path.
    *   **Persistence:** The registry holds one record for each `TopologyKey`. A record has the topology mode, the member `ServiceId`s, an optional sharding strategy, the `topology_epoch`, the `cache_ttl` and an optional `not_after` time. A record has no health, eligibility or lease field. The only implementation, `StaticInventory`, keeps the records in memory. When the substrate starts, it rebuilds them from the `service_bindings` table of `endpoints.db`.
    *   **How the registry is populated:** `StaticInventory` is the only mode. Resolved bindings are put directly into the service config. `roymctl` does this in standalone mode. The App Supervisor does this on every membership change, once an app instance is supervised. There is deliberately **no live registry backend that services query at runtime**; see [ADR-0021](decisions/0021-binding-propagation-and-app-supervisor.md). Selection (round-robin, rendezvous hashing, sharding) stays local to the caller, because the pushed value is the full member list. For this reason, `Redundant` and `Sharded` topologies work unchanged under push.

### [TOP-DSC] Discovery Mechanisms and Inventory

*   **Journaled Standalone Orchestration (`roymctl`):**
    *   **Design:** `roymctl` manages static inventory deployments with a Crash Consistency Deployment Journal. A deployment record has one of these states: `PLANNED`, `APPLYING`, `ACTIVE`, `DEGRADED`, `ROLLING_BACK` and `ROLLED_BACK`. A deployment writes `PLANNED`, then `APPLYING`, and then `ACTIVE`. It writes `DEGRADED` when some services were not applied.
    *   **Crash Consistency:** If a deployment fails midway, the journal record stays `APPLYING` or `DEGRADED`. `roymctl app reconcile` computes and prints the actions that are still to be done. When the app is `ACTIVE` and the caller gives a manifest, it prints the difference between the manifest and the active deployment. Running `roymctl app deploy` again with the same plan resumes the record and retries only the services that are not yet applied. Nothing rolls a deployment back, because rolling back a stateful service is itself destructive ([ADR-0021](decisions/0021-binding-propagation-and-app-supervisor.md) §5). No code writes `ROLLING_BACK` or `ROLLED_BACK`. The manifest check refuses `replicas > 1` on a service that declares a config `schema`. It treats that field as a sign of a service that holds state, because each member has its own database and the data would split. It cannot see a service that uses the data layer without a `schema`. The check also refuses a `sharding_strategy` on a service with one member, and `range_sharding`.
*   **Master Anchor Resolution:**
    *   **Design:** The router tells the Master Key from the Temporary Key. When a connection carries a delegation certificate, the router resolves the Master Anchor of the certificate's master. The Master Anchor is a signed record. It lists the temporary keys that the master has revoked (`revoked_keys`). The router asks the community registry first and the Mainline DHT second. The router refuses the connection if the temporary key is on that list. It also refuses the connection if the anchor lookup fails or takes more than 5 seconds. The Master Anchor is a deny list, not a list of allowed keys. An anchor that the registry returns must carry the master's signature and be less than 24 hours old. See [Identity Resolution & Revocation](#identity-resolution--revocation-the-master-anchor).
*   **Finding Listing Owners and Listings:**
    *   **Design:** Discovery is what the Roym `exchange` service does today. A node keeps its own list of exchanges (at most 8) and queries those. See [P2P-DSC](#p2p-dsc-tag-routed-discovery-routing-mechanics) for what is built and what is not.

### [TOP-ROB] Network & Connection Robustness

*   **Connection Handling:**
    *   **Design:** The Iroh coordinator crate keeps no connection cache of its own. A node that dials another node over Iroh calls `endpoint.connect()` and opens a new QUIC connection for each call. This holds for a proxied call (`IrohHop`) and for the router forwarding a stream to the next hop. The WebRTC bootstrap keeps a `connection_cache` of Iroh connections to peers, behind a lock, because concurrent `connect()` calls to the same peer failed without it. The client gateway and the SDK client also keep a connection between calls (see Reactive Eviction below).
*   **Retry Logic Integration:** 
    *   **Design:** Connection establishment can be wrapped in a standard asynchronous retry loop. If `endpoint.connect()` fails, it enters a backoff loop. One node-wide `retry` policy sets the limits: `max_attempts` (default 3), a first backoff of 100 ms, a multiplier of 2, a maximum backoff of 30 s, and a jitter of 10% either way. The router uses this loop when it forwards a stream to the next hop, and the coordinator uses it when it registers itself in the registry. The Universal Proxy works differently. It allows one connect attempt for each try and retries the whole call. It retries only when the call is idempotent or carries an idempotency key. The WebRTC bootstrap tunnel connects once and does not retry. This handles cases where the Iroh relay or the direct peer is unreachable for a short time.
*   **Reactive Eviction & Fault Tolerance:**
    *   **Design:** Connections are not proactively monitored. Two components keep connections between requests. The WebRTC bootstrap keeps a `connection_cache`. It drops a cached connection that has a close reason before it reuses it, and removes the entry when `open_bi()` fails. The client gateway keeps one SDK client for each service and reuses its connection. It does not check that connection and does not evict it. A failed proxied call is retried only when the call is idempotent or carries an idempotency key. A stream-level error (like an abruptly closed stream) will fail only that specific stream. It will not tear down the underlying Iroh `Connection`, so later multiplexed streams can succeed.
    *   **Rationale (Discarded Alternative):** We deliberately *do not* implement application-level ping/pong heartbeats to validate connection health. Standard transport-level timeouts (QUIC idle timeouts, WebRTC SCTP timeouts) are sufficient. Reactive eviction means that a connection is evicted when an error shows that it is bad. This saves bandwidth, reduces battery drain on mobile devices, and avoids the complexity of managing parallel heartbeat tasks.

> **Envisioned.** Not built yet. Today a node opens a new QUIC connection for each proxied call and each forwarded stream. The WebRTC bootstrap and the client gateway reuse connections. The SDK client keeps one connection and opens a new stream for each call.
>
> - **Connection reuse for outbound calls:** A node reuses an open connection to a peer, so a call does not pay for a new handshake. How to do this is not decided.

---

## Phase 1: Foundation & Core Infrastructure

### [FND-SEC] Substrate Security
The Substrate uses cryptographic and operating-system techniques to provide a zero-trust environment.

*   **Data at Rest & Envelope Encryption:** 
    *   **Design:** Per-service SQLite database files and blob objects are encrypted using Data Encryption Keys (DEKs). The node owner injects a Master Key (KEK) into RAM after the substrate starts (`roymctl kek inject`) to unlock the DEKs. This allows instant key rotation without re-encrypting all the data.
    *   **The "Unlock" Model:** DEKs are scoped to individual services. The KEK is substrate-global ([ADR-0006](decisions/0006-sqlite-encryption-sqlcipher.md)). A per-SynApp-Instance KEK is *derived* from the injected master (HKDF-SHA256, scoped by `service_id`) and wraps that service's DEK. A leaked derived key exposes neither the master key nor the key of a sibling instance. But the master key still derives the key of every instance. So this is defense-in-depth, not tenant isolation. Keys are *never* stored on the substrate's disk in plaintext: each DEK is stored encrypted (AES-256-GCM) in the `dek_store` table of `substrate.db`, and the KEK lives only in RAM. After a node restart, no encrypted service database opens until the node owner injects the KEK again.
    *   **Secret Vault:** Service secrets are stored as encrypted vault rows in the `_vault` table of the service's own database (`state.db`), encrypted with the service's DEK. The `reveal` host function returns the value to the calling guest. Names that start with `syneroym.` are reserved for the substrate (the mailbox secret key is one). `reveal` answers `not-found` for them on both the WASM and the native interface, and the operator call `security/set-secret` refuses to write them. Guest SQL (`execute-ddl` and `query-raw`) cannot read or change the `_vault` table: an SQLite authorizer refuses every statement that touches it, and no collection may carry that name. Guest DDL cannot create a trigger, because SQLite checks a trigger body only when a later statement fires it, and that statement is a host write. The name of an entry is the associated data of its AES-256-GCM encryption, so a ciphertext copied to another name does not decrypt there. The native `vault` interface also answers `reveal`, but only for the service itself and for the owner recorded for that service. The vault never writes secret values to files or environment variables.
*   **Memory Protection & RAM Dumping Mitigations:** 
    *   **Design:** Without hardware enclaves, it is impossible to secure a key in RAM against an attacker with root access. The substrate still raises the protection a lot. On Unix systems, the Substrate uses memory locking (`mlock`) to prevent swapping to disk. On Linux, it uses `madvise(MADV_DONTDUMP)` to exclude the key from core dumps. This covers identity signing keys and the KEK. If a call fails, the substrate logs a warning and continues.

> **Envisioned.** Not built yet. Today one master KEK, injected by the node owner, unlocks every service by derivation. The Podman engine passes configuration values only, and the KEK is held in memory as one value.
>
> - **IAM-gated per-instance provisioning:** Each instance would have a distinct, separately-injected KEK (the eventual target is one KEK for each service). One instance's KEK would then grant no access to another instance. The derived KEK is a step toward this target. Per [ADR-0006](decisions/0006-sqlite-encryption-sqlcipher.md)'s Amendments, production multi-tenant-at-rest security depends on it. Once that provisioning channel ships, a service will stay locked after a node restart. It will stay locked until its owner provisions its own KEK into RAM. The owner does this through an authenticated management channel, optionally after attestation. No attestation code exists today.
> - **Podman secret injection:** A legacy Podman compatibility mode. The orchestrator injects a secret through an environment variable or an ephemeral `tmpfs` file. It does this only when the manifest explicitly allows this degraded path.
> - **Key splitting:** Keys can be obfuscated or split in the `zeroize` memory vault when no query is running. This makes naive RAM scraping harder. This is a mitigation, not a formal boundary against a compromised kernel or root-level attacker.

### [FND-CFG] Service Configuration

*   **Versioned Configuration Store:** On each deploy that changes something, the orchestrator saves a new configuration generation in the `config_generations` table of `substrate.db`. To make it, the orchestrator flattens the `custom_config` of the `SynSvc` into a map of text keys and values. Nested names are joined with `.`, and array items get `[i]`. If the manifest declares a JSON `schema` and sets `custom_config`, the deploy first checks `custom_config` against the schema. The deploy fails on a violation. A deploy that is identical to the installed, running service (same caller) is a no-op and saves no new generation. This holds once the node has run a full deploy of that service since it started. Running invocations keep the generation they started with. New WASM invocations read the newest generation.
*   **Dual-Target Configuration Delivery:** Configuration defined in the SynApp/Endpoint manifest is delivered differently for each execution environment:
    *   **WASM:** The path is the typed host function `syneroym:app-config`. `get` returns the value of one key and `get-section` returns every key-value pair whose key starts with a prefix. It returns non-secret configuration on demand.
    *   **Podman:** The orchestrator flattens non-secret configuration into environment variables (`-e KEY=value`). An `env` entry in the manifest overrides the same key. A volume that carries manifest-supplied files is mounted read-only.
*   **Secret Delivery:** Secrets are resolved from the Vault when a service asks for them.
    *   **WASM:** Services call `syneroym:vault/reveal` and receive the value in the calling guest. The secret is never written to the filesystem or environment.
*   **Cold Restarts & State:** WASM component instances are disposable, but service state lives in host-managed storage. The `SessionContext` (containing UCAN capabilities and claims) is tied to the incoming request and held securely within the Wasmtime host's `Store`. Applying a new configuration generation is safe for new invocations.

> **Envisioned.** Not built yet. The WASI context of a guest is empty today, and the Podman engine passes configuration values only.
>
> - **WASM compatibility shims:** WASI `environment` variables or pre-opened read-only files, as compatibility shims only for non-secret values.
> - **Podman secret delivery:** See the Podman secret injection item under [FND-SEC](#fnd-sec-substrate-security).
> - **Long-running tasks:** Long-running tasks follow the `[PLT-ASY]` restart or compensation rules when a new configuration generation is applied. No long-running task registry exists today.

### [FND-IAM] Access Control
The Access Control architecture relies on the Federated Data-Aware Authorization Engine (FDAE, [ADR-0017](decisions/0017-fdae-policy-schema-and-compilation.md)) to combine cryptographic capabilities with large-scale relational data filtering.

*   **SynSvc Access (Host Function):**
    *   **Design:** WASM applications do not query databases directly. The WASM linker exposes the data-layer as a strictly typed WIT import (`import syneroym:data-layer/store;`).
    *   **Identity Injection:** The host function takes the caller identity from the call context that the router built. A guest cannot set it: a write carries no creator field. A write is attributed (`creator_id`) to the caller's anchor DID, or to the caller's subject DID when there is no anchor. A call that the substrate makes itself (a system, elevated or read-only local call) is attributed to the service id. The string `synapp:<app_instance_id>:svc:<service_id>` is the resource that a capability names, not the caller identity.
    *   **Execution:** The FDAE engine compiles the FDAE ReBAC policies into the SQL query at run time, before the query runs. It also scopes all operations to the service's own database.
*   **Caller Identity at the Router:** The router builds the caller identity from the route preamble. It verifies that the caller signed the destination, interface, and timestamp with its private key. It checks that the timestamp is within 15 minutes of the node clock. When the preamble carries a delegation certificate, the router makes three additional checks. It checks the certificate's signature, validity window and scope (`routing` or `service-instance`). It checks that the certificate's temporary key is the key named in `pubkey`. It checks that the master has not revoked that temporary key. When the preamble carries no certificate, the key in the preamble is accepted as the caller's own master key after verifying the signature. If a service calls on behalf of an earlier caller, it passes an `on_behalf` proof carrying that caller's signature and certificate. The destination uses that proof only for `resolve-relation` about that caller, never for row access (ADR-0016 Amendment 3).
*   **Comprehensive Schema Specification (Structured Policy Model):**
    *   **Design:** The policy language is written as a JSON document (version `fdae/v1`), so the Wasm host framework needs no runtime string lexers. An embedded JSON Schema checks the document. Deserializing it produces a typed policy model for the query planner.
    *   **Registry:** Maps each object type under `definitions` to one `table` of the service's own SQLite database. Data held by another service is reached through a relation that names that `service`, not through a host extension.
    *   **Hierarchies:** Maps graph paths (e.g., `management_chain`) with a `recursive` relation (`from_key`, `to_key`). A path has at most 32 hops, and a recursive self-join has a depth limit of 64.
    *   **Definitions:** Defines objects, data joins (`relations`), and boolean permission paths (e.g., a `union` of direct ownership vs transitive manager chain checks). A permission combines its `paths` with `union`, `intersection` or `exclusion`, and can add `conditions` that compare a caller claim with a row column.
    *   **Column Masks and Caveats:** A permission can list `fields.deny`: top-level payload keys that are removed from every row a read returns. A capability can add its own `caveats.fields.deny` and a `caveats.where` filter. The `where` filter is added with AND to the compiled row filter. A policy that declares `fields.allow`, or a dotted (nested) name in `fields.deny`, is refused when it is parsed.
    *   **Stage-4 ABAC After-Step:** A permission can set `authorize_rows` ([ADR-0017](decisions/0017-fdae-policy-schema-and-compilation.md) §7). The host passes a read that this permission admits to the service's exported `authorize-rows` function. For each candidate row, the function answers allow, deny or redact (a list of fields). The function can only remove or redact rows that the SQL filter already admitted. The read is refused and returns no rows in these cases: the service has no such export; the function fails; the function answers in a wrong shape; or the function gets a batch above the size limit.
*   **Engine Evaluation Steps & The Pushdown Sieve:**
    *   **SQL Generation (The Pushdown):** The engine compiles each permission path with local relations into a correlated `EXISTS` subquery, nested for a chain of local relations. A path with no relation becomes a direct column comparison. When the last relation of a path is remote, the path ends in an `IN (...)` check against the fetched ids. When the last relation of a path is recursive, the engine merges the last two hops into one cycle-protected `EXISTS (WITH RECURSIVE ...)` block. A `union` becomes SQL `OR`.
    *   **Cross-Service Parameter Fetch:** If a path crosses a boundary (a relation that names a `service`), the engine does not run the SQL at once. It returns the pending query and a list of remote fetches. For each fetch, the caller asks the other service over the Universal Proxy for a signed `RelationshipProof` (timeout 15 s). The caller checks that the proof is signed by the `expected_asserter_did` of the relation. The engine then puts the returned ids into the query, and the SQL runs once. A fetch that fails or a proof that does not verify gives a permission-denied error.
*   **Dual-Mode Capability:**
    *   **Mode A (Point-In-Time Evaluation):** When verifying a specific resource handle ("Can Alice view document 12?"), the engine appends an absolute constraint (`WHERE documents.id = ?`).
    *   **Mode B (Relational Data Filtering):** For a dashboard index request ("Show me all documents I can see"), the engine wraps the user's base command in the compiled `WHERE EXISTS` security block as a global subquery. This forces SQLite to prune rows at the index level before the data ever reaches the Wasm guest.
*   **Performance Safeguards & Security:**
    *   **Strict Parameter Isolation:** The query compiler strictly uses native parameterized binding (`?` or `:name`) to prevent SQL injection.
    *   **Deterministic Cycle Protections:** Every recursive configuration block carries a path string (`seen`). The string lists the ids already visited. The block skips an id that is already in it. This stops a loop if the user data contains a cycle. A depth limit of 64 is a second bound.
    *   **Instruction Watchdogs:** Generated queries run with an active instruction watchdog (`sqlite3_progress_handler`). If execution exceeds a fixed budget of 50,000,000 SQLite virtual-machine instructions, the statement is interrupted and the call fails with an error. The budget is a constant in the code, not a policy or node setting.

> **Envisioned.** Not built yet. Today the watchdog budget is a fixed instruction count, and the engine runs no lookahead pass.
>
> - **Policy-configurable time budget:** The watchdog budget is a time budget that the policy sets. The default must be conservative but not hard-coded into the architecture.
> - **Lookahead Optimization:** The engine reviews the permission block. If nodes share the same physical SQLite storage driver, it flags them for "Join Tree Collapse".
> - **Global Logic Short-Circuiting:** If a path evaluates to a true state (e.g., under a `union` operator), the engine returns an Allowed state at once and skips further external checks.

---

## Phase 2: Core Platform Capabilities

### [PLT-DAT] Data Layer

The Data Layer provides a foundation for distributed application state and communication. Applications access it securely through typed host functions.

#### 1. Structured Data Service (Document API)
A platform-managed persistent store that `SynSvcs` use through typed host functions or RPC APIs.

*   **Unified Storage, Tailored Query ([PLT-DAT]):** The underlying physical data layer is *always* SQLite. This avoids data consistency and stale-data problems. We provide build profiles (`syneroym-oltp` vs `syneroym-olap`), but currently both use only standard SQLite for their queries. The two Cargo features exist and gate no code yet.
*   **Database Isolation (One DB per Service):** Each service gets its own independent SQLite `.db` file (`state.db`), rather than sharing a combined database. The substrate also maintains its own separate database (`substrate.db`).
    *   *Benefits:* Each service database has its own writer task, so writes to different services do not wait for each other. This keeps a failure inside one service. It would also let one service be replicated on its own (see [PLT-RED](#plt-red-service-redundancy)).
*   **Concurrency Architecture (Actor/Pool Model):** The platform uses **`rusqlite`** with **`deadpool-sqlite`** to handle high concurrency inside one service's database. This avoids `SQLITE_BUSY` contention in Tokio:
    *   *Why `rusqlite`:* The data layer requires raw access to the SQLite C API for dynamic query generation and progress handlers. A progress handler stops a query that runs more than 50,000,000 SQLite instructions. It does this for a query under an access policy, for `aggregate` and for `query-raw`. These use cases make the compile-time query macros of `sqlx` less useful. Extension loading (e.g. `sqlite-vec`), WAL inspection hooks and explicit checkpoint control are further reasons, but nothing uses them yet.
    *   *Reader Pool:* Read queries (e.g., `GET`, `LIST`) run across a `deadpool-sqlite` connection pool. The pool allows parallel, non-blocking reads. It also connects synchronous `rusqlite` calls to the Tokio runtime through `spawn_blocking`.
    *   *Single Writer Thread:* All mutations (`PUT`, `DELETE`) go through an `mpsc` channel to a single, dedicated background task. That task holds an exclusive `rusqlite` write connection. This follows SQLite's single-writer model and removes write-lock contention inside the service. A guest groups writes with `batch-mutate`, which runs in one SQLite transaction.
*   **Resource Model:**  
    *   **Collection:** A named set of records within one service database, declared with a lightweight schema. The schema is the name of the collection plus a list of indexes and a list of text fields. Each index names a JSON field and a declared type (`string`, `numeric` or `boolean`).
    *   **Record:** One JSON object identified by a caller-supplied string `id`.
    *   **`creator_id`:** A first-class field on every record, set automatically by the service at write time (spoof-proof).
    *   **Schema & Indexing:** Declares indexed fields explicitly. The host does not use the declared type today. Every index is a SQLite expression index, `json_extract(payload, '$.field')`. A write is checked only to be valid UTF-8 JSON: unknown fields are accepted and field types are not checked, except for declared text fields, which must be strings. *Constraint:* In SQLite, `CREATE INDEX` and text index rebuilds require an exclusive write lock. For very large collections, background schema evolution and text index rebuilds will temporarily block the single writer thread for that specific service. The read pools are not affected.
*   **CRUD & Batch Operations:** Operations include `create-collection`, `drop-collection`, `put` (upsert), `patch` (merge), `get`, `query` (list), `aggregate`, `delete` and `delete-many`. `create` inserts rows only when none of their ids exists yet, so it is a fence for two calls that must not both succeed. `batch-mutate` performs atomic, multi-record mutations within a single SQLite transaction. `check-access` asks whether the policy allows an operation on a record. `execute-ddl` and `query-raw` are privileged and are described below.
*   **Query & Aggregation Model:** Queries use a MongoDB-style JSON filter document (e.g., `{"age": {"$gt": 18}}`), not raw SQL text or a typed WIT variant. See [ADR-0007](decisions/0007-data-layer-wit-interface.md). The host compiles the filter to parameterized SQLite internally, with cursor-based pagination. The engine is always SQLite. "MongoDB-style" describes only the JSON wire syntax and operator vocabulary. This syntax was chosen because it is also a common REST filter convention. It also gives the platform a mature, versioned spec to grow aggregation expressivity into. `aggregate` takes a JSON aggregation document with the stages `$match`, `$group`, `$having`, `$project`, `$sort`, `$limit` and `$skip`. It maps them onto SQL constructs (`GROUP BY`, `HAVING`) and does not invent a parallel syntax. It targets physical collections only. `aggregate` is refused with permission-denied when the policy masks fields or has a stage-4 ABAC after-step. A sum or an average could leak a masked or denied value. A trusted service that needs more than the JSON filter DSL (arbitrary joins, window functions, CTEs) uses a separate privileged raw-SQL escape hatch. It is gated to the same trust boundary as DDL. See [ADR-0011](decisions/0011-privileged-raw-sql-query.md).
    *   **Text Search:** Collections declaring text fields maintain two FTS5 virtual tables: `_text_<c>_tri` (trigram tokenizer) and `_text_<c>_word` (`unicode61` tokenizer with `prefix='1 2'`). Queries use the `$search` operator (`{"<field>": {"$search": "<text>"}}`). Search keys are made by `syneroym-text-lang`: NFC, lower case, a Latin transliteration of Devanagari and Tamil letters, then the Latin fold. So a Latin word finds the same word written in Devanagari or Tamil, and common Latin spellings meet (`nal wala`, `naal waala`, `nalwala`). Any character that is not a letter, a digit or a mark breaks a word. The trigram table holds the key with the spaces removed, so a term of 3 or more characters can match across a word break. Terms of 1 or 2 characters match whole words or prefixes in the word table. A query with no word, or with more than 16 words, is refused with `schema-violation`. Every word must match (AND semantics). Ordinary `query` results return in `id` order using `+c.id` ordering to avoid full collection table scans (guaranteed on collections without `ANALYZE`, and on collections of more than ~100 rows after `ANALYZE`). A new read, `query-ranked`, takes one filter with exactly one `$search` term and a limit of at most 1000, and returns rows in FTS5 `bm25` order (best first, then `id`) with a higher-is-better score comparable only inside one answer; it has no cursor, runs the same ABAC after-step and field masking as `query`, and the trigram index ranks words of 3 or more characters while the other index still filters. The text index is kept in sync inside the same SQLite transaction as mutations. `$search` is valid only as an AND conjunct and is refused in `aggregate` and policy caveats.
*   **Schema Initialization (DDL Lifecycle Hooks):**
    *   *Design:* Each stateful `SynSvc` exports `init()` (invoked on first deploy, fresh DB) and `migrate()` (invoked on re-deploy, existing DB) lifecycle hooks. Within these hooks the guest runs standard SQLite DDL (`CREATE TABLE`, `CREATE VIEW`, `CREATE INDEX`, `ALTER TABLE`) through the `execute-ddl` host function, which needs the `data-layer/admin` capability on the service's own resource. The lifecycle `init` and `migrate` calls carry it. A normal invocation does not, and is rejected — see [ADR-0007](decisions/0007-data-layer-wit-interface.md).
    *   *Safety:* Plain SQL is safe to start with because each service has its own fully isolated `.db` file. A buggy or malicious DDL statement can only affect the service's own database, which is already gated by IAM access control.
    *   *Views in Init:* `CREATE VIEW` statements in the init DDL are instantaneous (zero write-lock penalty). `aggregate` does not accept a view yet.
*   **Logical Names and Public Aliases:** 
    *   **Problem:** Service IDs are DIDs. Manifests and policies need human-readable role names.
    *   **Design:** The app-context registry maps logical names (for example, `org-service`) to explicit service IDs inside a `SynApp Instance`. Resolution order is: `manifest pin → app-context registry/cache`. For an app known only by its DID, the signed topology document of [ADR-0022](decisions/0022-two-tier-logical-service-discovery.md) is also used (see [LFC-MGT](#lfc-mgt-synapp-lifecycle-management-design)). The app-context step involves **no remote query**: its entries are pushed into the service's own configuration and resolved in process ([ADR-0021](decisions/0021-binding-propagation-and-app-supervisor.md)). The community registry also derives a short alias, `<nickname>-<short hash of the DID>`, from the nickname in the signed endpoint record of a service. That alias is a discovery hint, not a replacement for manifest-pinned dependency resolution.
*   **Object Service (Blob Store):** 
    *   **Design:** Blob content is addressed by SHA-256 hash. The node sets one blob quota in its `storage.blob_store` configuration and applies it to each service: a size limit per blob (default 100 MiB) and an optional total per service. Individual services store blob hashes as ordinary fields in structured records.
    *   **Durability:** The durable backend is configurable: a local directory, or S3-compatible object storage (the optional `aws` Cargo feature). With an S3-compatible backend the owner is responsible for redundancy. Blob durability is never guaranteed by SQLite WAL replication, which would only cover structured record state.

> **Envisioned.** Not built yet. Today a service has one state database (`state.db`) on one node. The data layer sets no WAL pragma on `state.db`, so SQLite's default journal mode is in use. Only the per-service queue file `async.db` runs in WAL mode.
>
> - **Logical Data Services ([PLT-DAP-01]):** The data service acts as a logical router. The `SynApp` defines a dataset that can be physically sharded across multiple Substrate nodes, and the sharding is transparent. The dataset is not tightly coupled to a single physical SQLite database. *(Design TBD: How the Orchestrator discovers which node holds which shard, and how data routing tables are maintained).*
> - **DuckDB:** Using **DuckDB** in the `olap` profile via its SQLite-scanner extension is explicitly deferred to Future Product Phases.
> - **WAL mode and tuning:** Running the `state.db` of a service in WAL mode, with WAL inspection hooks, explicit checkpoint control, extension loading (e.g. `sqlite-vec`) and other SQLite tuning. Replication by WAL shipping would also need WAL mode (see [PLT-RED](#plt-red-service-redundancy)).
> - **Aggregation over views:** `aggregate` over the logical views that init DDL defines. Today it targets physical collections only.
> - **Structured data model:** A structured `data-model` alternative to raw SQL is reserved for the time when the platform is opened to untrusted third-party developers. These developers should not be permitted to run arbitrary DDL. At that point, raw-SQL DDL can be restricted through IAM policy.
> - **Peer-to-peer blob replication:** In a pure peer-to-peer deployment with no S3-compatible backend configured, Syneroym's own peer-to-peer blob replication across Substrate nodes (see [PLT-RED](#plt-red-service-redundancy)). Content-addressing makes this simpler than WAL/log replication: no ordering or sequence invariants, just ensuring a verified copy of each hash exists on the configured number of peer nodes.

#### 2. Messaging: Pub/Sub and Bidirectional Streaming ([PLT-DAP-04], [PLT-DAP-06])
The Substrate exposes pub/sub and generic point-to-point streaming under a single `syneroym:messaging` WIT package. This gives decoupled event routing and streaming without relying on heavy external infrastructure. The package follows an Inversion-of-Control (IoC) pattern. The guest is purely synchronous business logic. The host owns every Tokio task, QUIC stream, and MQTT route. The guest registers intent (subscribe to a topic, register a stream protocol), and the host *pushes* events into the guest. Where the guest must produce a large output (a stream of bytes), it hands the host a stateful resource. The host *pulls* from that resource in a loop. The guest does not return an async stream itself, because WASI async streams are not yet stable across runtimes — see [ADR-0010](decisions/0010-mqtt-broker-rumqttd.md).

*   **Embedded Broker (Pub/Sub):** The Substrate runs one in-process `rumqttd` MQTT broker ([ADR-0010](decisions/0010-mqtt-broker-rumqttd.md)). It is *not* a classical centralized TCP broker: it binds no network listener, and the only way in or out is an in-process link. It provides the semantic decoupling of MQTT, optimized for UI updates and IoT telemetry. The guest interface exposes `publish`, `subscribe` and `unsubscribe` with a topic and a payload. QoS settings and retained messages are not part of it.
*   **Topic Namespace:** Every topic is prefixed with `svc/<service_id>/`, using the service id of the caller. A subscribe that names a full `svc/<other_service>/...` topic is used as written, which is an explicit cross-service opt-in. A publish always gets the caller's own prefix, even when the topic already starts with `svc/`, so a caller cannot publish into the namespace of another service.
*   **Protocol Bridge Design:** The Syneroym Rust host embeds the messaging capability natively, as its own crate (`syneroym-mqtt-broker`). The router of the broker runs on its own OS thread, and the forwarding tasks are Tokio tasks. External clients (via JSON-RPC or the HTTP bridge below), internal host tasks, and WASM components can all trigger publish, subscribe, or stream-protocol registration.
*   **The WASM Boundary (WIT):** WASM applications use the messaging system through a lightweight host boundary. The boundary has three parts: host-imported triggers, a guest-exported push surface, and a pair of stateful, **guest-implemented** resources. The two resources are a pull-direction iterator for guest-produced streams and a push-direction sink for guest-consumed streams. The guest world exports `stream-types`. It does not import it. The reason is that the host calls methods *on* an instance that the guest returns. This is the reverse of the host-implemented `blob-writer`/`blob-reader` of `blob-store`. See [ADR-0014](decisions/0014-quic-stream-protocol-routing.md) "Resource Mechanics":
    ```wit
    interface host-api {
        variant messaging-error { permission-denied, internal(string) }
        publish: func(topic: string, payload: list<u8>) -> result<_, messaging-error>;
        subscribe: func(topic: string) -> result<_, messaging-error>;
        unsubscribe: func(topic: string) -> result<_, messaging-error>;
        register-stream-protocol: func(protocol: string) -> result<_, messaging-error>;
    }
    interface stream-types {
        resource stream-cursor {
            // Ok(Some(chunk)) per chunk, Ok(None) on clean EOF, Err aborts.
            next-chunk: func() -> result<option<list<u8>>, string>;
        }
        resource stream-sink {
            push-chunk: func(data: list<u8>) -> result<_, string>;
            finalize: func() -> result<_, string>;
        }
    }
    interface guest-api {
        use stream-types.{stream-cursor, stream-sink};
        handle-message: func(topic: string, payload: list<u8>) -> result<_, string>;
        // `protocol` disambiguates which of this service's (possibly several)
        // registered protocols the request is for — ADR-0014 deviation 1.
        handle-stream-request: func(protocol: string, peer-id: string, request-data: list<u8>) -> result<stream-cursor, string>;
        accept-stream-upload: func(protocol: string, peer-id: string, metadata: string) -> result<stream-sink, string>;
    }
    world messaging-guest {
        import host-api;
        export stream-types;
        export guest-api;
    }
    ```
*   **Pub/Sub Execution Flow:** When a caller (such as a WASM component calling `host-api::publish`) triggers a publish event, the host routes it to the broker. The broker is a local in-process `rumqttd` task ([ADR-0010](decisions/0010-mqtt-broker-rumqttd.md)), owned by whichever node hosts the target service. A caller on a different physical node reaches the broker the same way it reaches any other cross-node host-function call: through the standard RPC/native-dispatch routing (JSON-RPC 2.0). A cross-node `data-layer` call is routed in the same way, to wherever that service's SQLite file lives. There is nothing pub/sub-specific about this. The host persists the subscriptions of a WASM service (the `messaging_subscriptions` table in `substrate.db`) and replays them on startup. The subscriptions of a natively linked app are not persisted and do not survive a restart. To deliver a message to a WASM component, the host invokes the guest-exported `guest-api::handle-message` through the normal Wasmtime invocation path. If a component does not export it, its subscription is registered but messages are discarded, with only a debug log. A native (non-WASM) subscriber gets push delivery over its own live connection instead — see `SyneroymClient::subscribe` / `MessageStream`.
*   **Streaming Out Execution Flow — Guest as Source:** A guest calls `host-api::register-stream-protocol` to declare interest in direct, 1-to-1 streams on a protocol namespace (persisted via the existing `EndpointRegistry`, not a separate table — ADR-0014 deviation 2). When a remote peer opens a QUIC stream against that namespace and requests data, the host routes the request to `guest-api::handle-stream-request(protocol, peer-id, request-data)`. If the guest wants to fulfill it, it allocates its own internal cursor state (e.g. a file offset) and returns a `stream-cursor` resource. The host then loops `next-chunk()` in an async Tokio task. The host sends each chunk over the Iroh QUIC stream until the guest returns `Ok(None)` (EOF) or `Err` (abort). At that point the host drops the handle and closes the stream. This direction mirrors the `blob-writer`/`blob-reader` resource pair from the blob-store WIT, but the guest implements it, not the host.
*   **Streaming In Execution Flow — Guest as Sink:** The reverse direction, for a remote peer *sending* a large upload (e.g. an HTTP `PUT` bridged onto messaging, or a peer-to-peer file push). The host accepts the inbound QUIC stream and calls `guest-api::accept-stream-upload(protocol, peer-id, metadata)` to ask the guest whether it wants the data. If yes, the guest allocates its own sink state (e.g. an open file handle or a `data-layer`/`blob-store` write session) and returns a `stream-sink` resource. The host then runs an async Tokio loop that reads from the QUIC stream. For each chunk that arrives, it synchronously calls `stream-sink::push-chunk(data)`. When the QUIC stream closes, it calls `stream-sink::finalize()` so the guest can commit and release its state. A guest that declines (`Err` from `accept-stream-upload`) causes the host to close the incoming stream without ever creating a sink. If `push-chunk` returns `Err` mid-upload, the upload aborts without ever calling `finalize`.
*   **HTTP Passthrough:** The target node's own hyper server bridges conventional HTTP verbs onto the same native-dispatch surface used above. The server is `RouteHandler::handle_http_stream` in `crates/router/src/route_handler/http.rs`. It is not `client_gateway`, which is a byte tunnel that only sniffs the `Host:` header. A per-service `http_routes` table, declared in `ServiceConfig.custom_config`, sets the routes. `GET`/`POST`/`PUT`/`PATCH` map onto `data-layer` and `messaging::publish`. `GET /blobs/{hash}?svc=&exp=&sig=` resolves the signed-URL scheme of `blob-store` over a live streaming response body. A `GET` with `Accept: text/event-stream` on a topic-mapped route subscribes through `MqttBroker::subscribe`, the same call that the native push-delivery path above uses. Each message is re-emitted as an SSE frame. A chunked `PUT` drives the stream-protocol machinery from the previous bullet (`accept-stream-upload`/`stream-sink`) directly. There is no separate blob-writer upload path. A `guest` target hands the request to the `syneroym:http/incoming-handler#handle-request` export of the deployed component. The host reaches the component by calling the sandbox engine directly. An `http-native` connection always resolves to a `NativeService` pipeline, so it can never reach a guest through the JSON-RPC bridge. A `websocket` target upgrades the connection and hands each frame to the guest. The app defines the frames. All bodies share one streaming-response-body type (`UnsyncBoxBody<Bytes, Infallible>`), so SSE, large blob `GET`s, and chunked uploads reuse the same infrastructure.
*   **Caller Identity on the Bridge:** The `data-layer` targets and `messaging` `publish` require a verified caller identity before dispatch. `HandshakeVerifier::verify_preamble` is mandatory. An anonymous caller is rejected before the native service is invoked (bridged routes return HTTP 401). `creator_id` is the caller's DID, not the callee service. The `messaging` `subscribe-sse` operation and the `stream` target do not go through that check. `subscribe-sse` subscribes to the broker with no caller gate. `stream` reaches guest code directly (a known gap, tracked in `deferred-backlog.md`). The `guest` and `websocket` targets are authenticated by default. They reach guest code with no verified caller only when the route explicitly sets `public: true`. `public` gates only a direct anonymous connection (WebRTC, or raw QUIC presenting no usable pubkey and no delegation). Nothing reached through the local client gateway or any `SyneroymClient` is anonymous, because both always self-assert a pubkey. So `caller` is `Some` there and the 401 never fires. `public: false` therefore separates "no identity at all" from "some self-asserted identity", and is not itself authentication.

> **Envisioned.** Not built yet. The broker has no replication. Its topic log would be synchronized to peer nodes by pull-based log replication. The replication would run over Iroh QUIC streams, not raw TCP. Then the state of the broker would survive the loss of its hosting node. The broker would share this replication primitive with the database replication proposal in [PLT-RED](#plt-red-service-redundancy). The feature is for redundancy and failover. It is not a prerequisite for cross-node pub/sub to function.

#### 3. Universal Proxy (Inter-Component RPC)
The Substrate provides strictly typed networking between services. Static composition can be zero-overhead; dynamic proxying adds host and transport overhead by design.

A component calls another service, local or remote, through an **explicit** guest-facing WIT interface, `syneroym:proxy/proxy::call(target, interface, method, params, options)` (`crates/wit_interfaces/wit/proxy/proxy.wit`). The target is a DID or a declared dependency name. The host resolves a dependency name against the component's own app instance **per call**. It does not bake the route in at instantiation ([ADR-0021](decisions/0021-binding-propagation-and-app-supervisor.md) §2). A rebinding pushed by the App Supervisor therefore takes effect on the next call without re-creating the component. A guest never holds a target DID of its own, so it has no DID that can go stale. Routing is over **JSON-RPC 2.0**, the one call surface of the substrate. A call to the native capabilities (`data-layer`, `vault`, ...) of *another* service is refused with `permission-denied`. A component reaches its own through its host imports. Idempotent and keyed calls are retried with exponential backoff (`ProxyRouter::invoke_remote_at`, `crates/router/src/proxy/router.rs`). Each try makes one connect attempt (`crates/router/src/proxy/hop.rs`). A keyed call from a guest that fails is dead-lettered in the cases listed in [PLT-ASY](#plt-asy-asynchronous-operations--scheduling). When the substrate itself makes the call (a native origin), the signed identity proof of the caller is forwarded across a cross-node hop. It is re-verified at the destination (ADR-0016 §6). A call made by a guest never forwards the proof of its caller. It presents the instance certificate of the guest service, when the service holds a valid one and has a recorded owner. Otherwise the target sees an anonymous caller. Capabilities themselves never cross the wire.

> **Envisioned.** Not built yet. The design below intercepts generic WIT imports and uses wRPC as the wire. Today the call is explicit and the wire is JSON-RPC 2.0. Static composition is not built either.

*   **Protocol Translation Architecture:**
    *   **WIT Interception and Late Binding:** Dependencies are declared as generic WIT imports (e.g., `import acme:booking/service;`). At instantiation, the Substrate satisfies these imports by injecting dynamically generated proxy host functions. When the WASM component invokes the import, execution traps to the host proxy. The developer codes against generic contracts. The Substrate handles the routing to the right instance.
    *   **Design:** After the trap, if the target is another native WASM component, the target design serializes the call into **wRPC** (a highly efficient binary streaming protocol). It sends the call over encrypted **Iroh QUIC** streams to the correct instance. Until the wRPC surface is implemented, this path remains an explicit future target. JSON-RPC remains the available bridge.
    *   **Native Host Service Proxying:** If the target is a native host service (e.g., the `syneroym:data-layer/store` WIT import) mapped to a remote instance, the Substrate behaves identically. It proxies the call via wRPC to the remote Substrate. The remote Substrate receives the call and executes its *own* native host service implementation (e.g., executing against its local SQLite file).
    *   **Static Composition Bypass:** If the component and its dependency are statically composed into a single `.wasm` binary before deployment (e.g., via `wasm-tools compose`), the import is satisfied internally. The Substrate never sees the import, no proxy is injected, and the call executes entirely within the WebAssembly sandbox with zero-overhead.

#### 4. Data Pipeline Streams (`syneroym:data/stream`) ([PLT-DAP-05])
> **Envisioned.** Not built yet. The code has no `syneroym:data/stream` interface and no Arrow dependency.

> **Not the same as `syneroym:messaging`'s bidirectional streaming ([PLT-DAP-06], §2 above).** This interface is Arrow/Substrait-specific and reserved for the DataFusion pushdown pipeline; it is not a general-purpose byte stream and guests never register or handle it directly the way they do `syneroym:messaging`.
*   **Design:** This transport is different from the decoupled MQTT API. It is only the I/O channel for structured, direct, point-to-point data shuffling between network nodes (e.g., during map-reduce or federated query execution). It passes structured record batches (like Apache Arrow). Note that relational operators (like `filter`, `project`, `sort`) are not part of this stream interface. The embedded DataFusion engine runs them when it processes the Substrait plan (via `syneroym:data/transform`). The engine then pushes its final outputs into this transport stream.
    *   *WIT Sketch:* `interface stream { pull-batch: func(handle: stream-handle) -> result<record-batch, error>; push-batch: func(handle: stream-handle, batch: record-batch) -> result<_, error>; }`
*   **Flow Control:** It uses structured, multiplexed Iroh QUIC streams with strict credit-based flow control (backpressure). If a downstream node is overwhelmed, the flow control pauses the upstream sender automatically. This allows processing massive datasets (e.g., Parquet partitions) safely.

#### 5. Federated Query Execution & Active Storage Pushdown ([PLT-DAP-02])
> **Envisioned.** Not built yet. The code has no DataFusion or Substrait dependency and no `syneroym:data/transform` interface.

*   **Operator Graph (ELT vs ETL):** The system supports both ELT (pushing logic near data) and ETL (pulling streams centrally).
*   **The Planner:** The Orchestrator `SynApp` uses the Apache DataFusion logical planner, using custom `TableProvider`s to map logical SQL tables to Syneroym Data Services.
*   **The Optimizer & Distributor:** The optimizer decides which operations (e.g., `WHERE` clauses, aggregations) can be pushed to the edge. It serializes these plan fragments using the **Substrait** specification and distributes them over the network.
*   **Active Storage Pushdown:** Edge nodes receive the Substrait plan and execute their slice of the graph using WASM drop-in functions via the `syneroym:data/transform` WIT interfaces. Filtered results are streamed back using `syneroym:data/stream` to the Orchestrator for final merge/sort.
    *   *WIT Sketch:* `interface transform { execute: func(plan: list<u8>) -> result<stream-handle, error>; }`

### [PLT-ASY] Asynchronous Operations & Scheduling

The Substrate handles offline behavior, long-running execution, and periodic scheduling in one uniform way. It leaves explicit workflow management to the business logic. It does not try to build complex infrastructure-level "durable execution". See [ADR-0023](decisions/0023-durable-async-primitives.md) for the decisions behind this section.

*   **Resilient RPC & Dead Letter Queues (DLQ):**
    *   **Design:** The Universal Proxy retries a call to another service only when the failure is in the transport, and a timeout counts as one. A reply from the callee, even an error, is final and is never retried. A call is retried only when the caller sets `idempotent` or supplies an `idempotency-key`. Every other call makes one attempt. Retries use exponential backoff with jitter.
    *   **Configuration:** The retry limits are one node-wide `retry` policy (`max_attempts`, default 3; first backoff 100 ms, doubled each time, at most 30 s). Per call, a guest sets `idempotent`, `idempotency-key` and `timeout-ms` (default 30 s). A call has no retry limit of its own. The outbox does not use this `retry` policy. It has its own attempt budget in `roles.app_sandbox`: `queue_max_attempts` (default 54) and a backoff ceiling `queue_max_backoff_secs` (default 900 s).
    *   **DLQ:** When the call fails, it fails to the caller directly. If a guest service made the call and the call carried an idempotency key, the proxy also writes a dead letter. The dead letter goes to a local SQLite-backed DLQ for later analysis or replay. This happens when the target was reached or should have been reached: a transport failure after the retries, a timeout, a target that is not found, or an error answer from the callee. A refusal made before the call (permission denied, unsupported target or protocol, internal error) writes none. The dedup codes `-32094` and `-32095` write none either. A call with no key is never dead-lettered, because a replay of it could run the target twice. A dead letter is a row in the `dead_letters` table of the calling service's own `async.db` file. An outbox item that fails permanently, or uses up its attempt budget, also becomes a dead letter.
*   **The Outbox & Fire-and-Forget Semantics:**
    *   **Design:** Offline-capable calls are strictly opt-in. A guest calls `syneroym:proxy/proxy::enqueue`. The call is tried at once, and the first try has a 2 s limit. If the target cannot be reached for now, the call goes into the outbox of the calling service. That means a transport failure, a timeout, a target that is not found, an internal error, or the answer `-32094` (the target still runs the same call). Any other error from the target goes back to the caller, and nothing is queued. The answer `-32095` counts as delivered. The outbox is an SQLite file (`async.db`) beside the service's own database, under the same encryption key. A worker on the node retries the call with backoff until its attempt budget is used. When the guest names a declared dependency, the outbox stores that name, not a resolved address, and resolves it again on every attempt. When the guest names a DID, the outbox stores the DID. `enqueue` requires an `idempotency-key`. A queued call (the whole stored record, parameters included) is at most 256 KiB, and a service can have at most 10,000 calls waiting. Success means "accepted for delivery", not "delivered": the caller never sees the result.
    *   **Client IDs:** The Data Layer's CRUD operations support client-generated UUIDs, not only database-generated serial IDs. This supports stateless offline creation. The caller chooses the record `id`, and `create` refuses an id that already exists.
*   **Receiver-Side Idempotency (`call_dedup`):**
    *   **Design:** A target node remembers every call that carries an idempotency key, per caller and key, in the target service's own `async.db` file. While a record lives, a duplicate is answered from the stored outcome, and the target does not run again. While the first call is still running, a duplicate is refused with the reserved JSON-RPC code `-32094`, and a queued sender retries on that code. If the result of the first call was too large to keep, a duplicate gets `-32095`, and the target still does not run again. If the target answers `-32089` (`CALL_RETRY_LATER_RPC_CODE`, allowed only when it made no lasting change), the fence releases the key without storing a record, a queued outbox caller retries (`Disposition::Retry`), and a mailbox puller leaves the message unacknowledged (`wasm_guest_error_code` forwards only `-32089`, keeping other guest errors as `-32603`). A record expires after a time derived from the sender's retry window. Each caller has a row cap (10,000 records by default) in the store of each service. Delivery is at least once. A call can run again in two cases. In the first case, the call is still running when its claim window (twice the call budget) ends. In the second case, the record of the call has expired or been pruned.
    *   **Fail closed:** If the dedup store cannot be opened, the node refuses the keyed call instead of running it with no fence. A node that holds no key yet (no KEK injected after a start) answers `-32099` (`NODE_LOCKED_RPC_CODE`) instead of a permission error, and a durable outbox tries the call again later. A call from a service on this node and a call that arrives over the wire use the same guard.
*   **Periodic & Scheduled Tasks (App Supervisor Scheduler):**
    *   **Design:** A manifest declares a `schedule` on a logical service. The schedule has a cron expression evaluated in UTC, the interface and method to call, optional JSON params and a time budget (default 10 s, at most 30 s). The standard cron form has five fields. The parser also accepts a leading seconds field and a trailing year field. A manifest may declare at most 16 scheduled services. The App Supervisor evaluates the schedules on its own reconcile pass. No lease and no Registry take part.
    *   **Execution:** For each due tick the supervisor calls the method on one healthy member of the service, taking the members in turn. A tick with no healthy member is skipped. A schedule does not fire for a time before the supervisor first saw it. The supervisor waits for the run inside the reconcile pass. That pass holds the lock of the app instance, so two runs for one app instance do not overlap.
*   **Saga Compensations (`saga-undo-<operation>` endpoints):**
    *   **Design:** A guest service that drives a multi-service workflow opens a saga with `syneroym:proxy/saga` (`begin`, `step`, `commit`, `compensate` and `status`) and takes each forward step through `step`. The intent of a step is written to the service's durable log before the forward call, and the outcome after it. Services that take part expose `saga-undo-<operation>` functions in their WIT boundary. The prefix `saga-undo-` is reserved, so the platform can tell a compensation from a business function such as `undo-last-update`.
    *   **Execution:** The substrate walks the recorded steps backwards in two cases: when the guest calls `compensate`, and when the deadline of the saga expires (a node default, bounded by a node ceiling). For each step it calls `saga-undo-<operation>` on the target of that step, under an idempotency key it makes itself. The undo receives the parameters of the forward call and, when there was one, the result of the forward call as a trailing `forward-result`. Because the intent is logged first, an undo may be called for an operation that never happened, so a `saga-undo-<operation>` must tolerate that. `compensate` returns when the saga is marked, not when it is undone: poll `status`.

> **Envisioned.** Not built yet. Two items in this section are not in the code.
>
> - **Client-held outbox.** A client uses its own outbox queue and sends a fire-and-forget message, marking the operation as optimistically successful in its local UI. Today a service on a node has an outbox, and so does the App Supervisor (for its binding writes). A client has none, and the SDK client sets no idempotency key.
> - **Long-running tasks (in-memory execution).** Long-running workflows run as native asynchronous Tokio tasks executing WASM guest functions. The platform guarantees the *intent* to run is recorded durably, but the active WASM memory state is ephemeral. If the substrate crashes, the task is aborted. On recovery the task restarts only when it is declared idempotent/restartable. Otherwise it fails and triggers compensations. This avoids the large engineering overhead of building event-sourced deterministic memory snapshotting.

### [PLT-RED] Service Redundancy

Today a service has one database on one node. There is no replica role, no database replication and no failover. A manifest can ask for several `replicas` of a stateless service. The compiler then gives the service the `Redundant` topology mode, and the caller picks a member itself (see `[TOP-ADR]`). The manifest check refuses more than one replica when the service declares a config `schema`. The code treats that field as the marker of a service that holds state. The check cannot see a service that uses the data layer without a `schema`.

*   **Control Plane vs Data Plane Isolation:** If the App Supervisor fails, the Control Plane freezes (no new deployments and no binding changes). The data plane is unaffected. Services hold their bindings in their own configuration and resolve endpoints through the community registry. Neither involves the supervisor ([ADR-0021](decisions/0021-binding-propagation-and-app-supervisor.md)). Requests to failed routes still fail normally. No new topology decision is made, and no binding change propagates, until the supervisor returns.

> **Envisioned.** Not built yet. The redundancy design below is one proposal and is not frozen. Litestream is another option for database replication. Today the manifest has no primary or replica role: the topology modes are `Singleton`, `Redundant` and `Sharded`.

*   **Declarative Replication Topology ([PLT-DAP-03]):** The `DeploymentPlan` declaratively controls replication topologies (e.g., Primary, Read-Replica, Cold Backup). The orchestrator enforces this topology dynamically.
*   **Database Replication Mechanism (proposal: Iroh WAL Shipping):** The data layer uses this configurable topology for SQLite state. One proposal is to use the native Iroh transport for low-latency replication, instead of Litestream or FUSE-dependent LiteFS for the live node-to-node path. The proposal would keep SQLite file invariants intact. The proposal is not frozen, and Litestream stays an option. WAL shipping needs the `state.db` of a service in WAL mode. `state.db` does not use WAL mode today.
    *   **The Shipper (Primary):** A background Rust task receives committed WAL/frame notifications from SQLite. The task derives the frame size from the database page size and validates ordering/checksums. It then streams ordered frame batches over a persistent **Iroh multiplexed stream**. The stream format carries a database identity, epoch, frame sequence, page size, salts, checksums, and checkpoint markers. With these, the secondary can reject torn or stale data.
    *   **The Applier (Secondary):** The Secondary receives ordered frame batches and applies them through a SQLite-safe applier path. It must not directly mutate a live SQLite connection's `-wal` or `-shm` files. Acceptable approaches include these. One is to apply frames while the database is closed to readers. Another is to publish read-only snapshots after a verified checkpoint. A third is to use a well-tested SQLite extension/API path that preserves WAL-index invariants. Readers observe a new state only after the applier publishes a consistent snapshot.
*   **Disaster Recovery:** If live, low-latency replication uses Iroh (the proposal above), periodic full backups and WAL segments are still pushed asynchronously to an external S3-compatible object store. This is done with a library like `wal-backup`. The backups serve cold starts and disaster recovery.
*   **Pub/Sub Log Replication ([PLT-DAP-04]):** The topic log of the in-process `rumqttd` broker is synchronized to peer nodes. It uses the same Iroh multiplexed-stream, ordered and checksummed frame-shipping primitive as the Database Replication Mechanism above. The payload is MQTT topic-log entries instead of SQLite WAL frames. The transport, ordering, and pull/ack model are shared. This is a redundancy and failover feature for the state of the broker itself. It is exactly parallel to WAL replication for the database of a service. It is **not** what enables cross-node pub/sub access. That already works through the standard RPC/native-dispatch routing to whichever node hosts the target service, the same way cross-node `data-layer` calls do. See [§2 Messaging](#2-messaging-pubsub-and-bidirectional-streaming-plt-dap-04-plt-dap-06).
*   **Blob Replication:** For deployments with a configured S3-compatible backend, the owner is responsible for blob redundancy — Syneroym does not re-replicate. For pure peer-to-peer deployments (no S3-compatible backend), Syneroym replicates blobs across Substrate nodes under the same `DeploymentPlan` topology. Syneroym verifies that each blob's SHA-256 hash has a valid copy on the configured number of peer nodes. Content-addressing means this needs no ordering or sequence invariants, unlike WAL or pub/sub log replication.
*   **Registry & Coordination Model:** The App Supervisor, not a separate registry service, would act as the authoritative control plane for membership and topology.
    *   **Node States:** Nodes progress through strict states: `ACTIVE` → `SUSPECT` (communication issues) → `QUARANTINED` (no data-plane work/traffic, but management allowed) → `RETIRED`. Quarantine is an App Supervisor decision for a topology epoch, not a local node guess.
    *   **Routing-Level Fencing:** Split-brain mitigation is handled purely at the network/routing layer. When a primary is deposed due to failure, the App Supervisor marks it `QUARANTINED` and propagates this topology update to all clients and routers.
        *   *Ingress Protection:* Clients and upstream services clear their caches and stop routing writes to the deposed primary.
        *   *Egress Protection:* Even if the deposed primary is network-partitioned but still alive, other services reject any outbound request or I/O that it attempts. They do this because its Node ID is verified against the cluster-wide denylist.
    *   **Failure Philosophy (CP > AP):** Syneroym strictly prioritizes Consistency over Availability. There is no automatic failover. The promotion workflow requires an operator to quarantine the failed node manually in the App Supervisor. The operator then waits for the topology update to propagate across the cluster. Next, the operator manually promotes an existing Secondary to `ACTIVE` Primary. Finally, the operator provisions a replacement node to restore the desired redundancy level defined in the manifest.

## Phase 3: Substrate & Application Lifecycle

### [LFC-MGT] SynApp Lifecycle Management Design
This section describes how the dual-mode Orchestration and Lifecycle Management system works inside.

#### 1. Control Plane Architecture & Bootstrapping
Syneroym supports both a decentralized CLI workflow and an optional stateful App Supervisor for a specific owner or cluster.
*   **CLI Standalone (`roymctl`)**: Acts as a thick client. For deployment commands, it parses the SynApp manifest and connects directly to target substrates over Iroh using the substrate's JSON-RPC control plane service. Most of its `roym` and `session` commands call the client gateway over HTTP. `roym address` reads the service list from the node over Iroh. `session delegate` works on local files and the registry. `registry` calls the community registry over HTTP.
*   **App Supervisor (Active Control Plane)**: A long-running component that holds the desired state of an app across substrates and keeps the real state equal to it. It does this with deploy-time checks and retries, health monitoring, bounded remediation, alerting, and pushing dependency bindings into the constituent services. It exposes one interface, `supervisor`, which `roymctl` uses. The interface includes an operator-facing read surface for status, alerts, and binding convergence. The client gateway and the WebRTC coordinator call only its `resolve` verb, and cache the answer (see 4 below). It does **not** have a service-facing directory interface: no constituent service resolves anything by calling it, and no call between the services of an app goes through it ([ADR-0021](decisions/0021-binding-propagation-and-app-supervisor.md)). Its one `resolve` verb answers callers outside the app with a signed topology document (see 4 below). It runs as a substrate role and not as a WASM `SynApp`. The reasons: it must hold delegated deploy capabilities for *other* substrates, it must reach them directly, and it must own durable storage. The coordinator and community-registry components are substrate roles for the same reasons.
*   **Supervisor verbs**: The `supervisor` interface has 17 verbs.
    *   Take and give up management of an app instance: `submit` (new or changed desired state), `adopt` (claim management at the next generation), `release` (hand the instance back to manual operation; it does not undeploy) and `retire` (stop managing; deliberately not a teardown).
    *   Control the resident loop: `pause`, `resume` and `force-reconcile`.
    *   Keys: `export-master`, `import-master` and `revoke-instance` (revoke the derived key of one placed member).
    *   Read and repair: `status`, `alerts`, `outbox` and `dead-letters` (the supervisor's own queue of binding writes), `replay` (put a dead letter back in the queue) and `schedules`.
    *   `resolve`: see 4 below.
*   **Generations**: Each managed app instance has a generation number. `adopt` reads the generation that each target substrate holds and writes the next one. A substrate refuses a lower generation. It also refuses a second writer at the same generation. These checks apply to deploy, binding writes, undeploy, restart, scheduled runs, certificate renewal, and the claim and release of an app instance. When two supervisors claim one app instance, the one with the lower generation loses ([ADR-0021](decisions/0021-binding-propagation-and-app-supervisor.md)).
*   **Key custody**: The supervisor mints the master key of each member service and of the app instance itself, and keeps them in its own encrypted vault. No key leaves the supervisor in a response. `export-master` writes a key to the operator-declared backup directory on the supervisor's host, and the operator must take this backup. `import-master` adopts a key from that directory.
*   **Bootstrapping**: The supervisor runs on a substrate the operator controls when the `[roles.supervisor]` section is set and the substrate is built with the `supervisor` Cargo feature (on by default; the `minimal` feature set leaves it out). The user then points `roymctl` at it rather than pushing to substrates directly. Direct `roymctl`-to-substrate deployment is **permanent**, not a transitional mode: it is the unmanaged path, and the recovery path when a supervisor is unavailable.

#### 2. State Management (SQLite)
Both modes use the same core orchestration libraries and use SQLite to track state, but with different meanings:
*   **Local Installation Trace (`roymctl`)**: In CLI mode, the local SQLite database acts as an installation trace. It records what was deployed, where, and when. This allows subsequent `roymctl app reconcile` commands to compute the difference between the manifest and the known deployments. There is no background monitoring. `roymctl app health` polls the substrates once (or repeats in the foreground with `--watch`) and records alerts in a local alert store, which `roymctl app alerts` shows.
*   **Authoritative Ledger (App Supervisor)**: The supervisor's SQLite database stores the Desired State: the compiled plan and the substrate inventory of each managed instance. It also stores the binding epoch last written to each dependent, the restart counters for bounded remediation, the deployment journal, the alerts and the outbox of binding writes. The supervisor reads the current health of each service from the substrates on each pass of its continuous background reconciliation loop. It does not store this health. It does store the alerts raised from that health. The database is designed to be **rebuildable** from the manifests the operator holds. It is not assumed to be durable, because replication is not built (see [PLT-RED](#plt-red-service-redundancy)). Until then, losing the supervisor's node costs a rebuild, not the app. A rebuild is manual: the operator runs `submit` again for each manifest, then `adopt`, which reads the generation that each target substrate holds. A rebuild needs the master-key backups made with `export-master`. A new supervisor runs `import-master` for each member key before the first `submit`, because `submit` mints any member key it does not find. It runs `import-master` for the app instance key before `adopt`. Without the backups, the supervisor mints new master keys.

> **Envisioned.** Not built yet. A sweep of the target substrates that rebuilds the desired state on its own. Today `adopt` reads only the generation of each substrate.

#### 3. Service Discovery & Logical Routing Resolution
An important task of Lifecycle Management is to turn the Explicit Bindings in the manifest into physical, routable identities (for example, Iroh Pubkeys or DIDs) for communication between services.
Resolution happens in two independent steps. Treating them as one step previously made this look harder than it is:

*   **Logical service name → master DID** — application-scoped, and **pushed**. `roymctl` (standalone) or the App Supervisor (supervised) writes the current member set into each dependent's configuration. A service's master DID is stable across relocation and restart ([ADR-0020](decisions/0020-stable-logical-service-identity.md)). So this mapping changes only when the membership really changes: scale out or in, replacement, or a topology-mode change. It does not change every time a service moves.
*   **Master DID → endpoint** — network-scoped, already live, and already resolved **per call** through the community registry. Relocating a service changes only this mapping, so it needs no application-level propagation at all.

So there is no runtime registry query on the data path, and no dynamic-pull mode. The cost is push failure. Suppose a dependent is unreachable when its dependency changes. It then holds a stale binding until the supervisor's retry reaches it. A pull model would have healed itself on the next fetch. Binding writes are guarded by a per-dependent binding epoch, so an out-of-order retry cannot roll a mapping back. Delivery is tracked ([ADR-0021](decisions/0021-binding-propagation-and-app-supervisor.md)). The substrate compares the incoming epoch with the one it holds. It gives one of four answers. A higher epoch is applied. The same epoch with the same membership is a no-op. The same epoch with a different membership is a conflict, because two writers disagree. A lower epoch is stale, and the mapping does not change. Dynamic load balancing and auto-discovery of newly scaled instances still work, because the pushed value is the full member set and the caller selects a member locally. None of this implies automatic primary failover for stateful services. `[PLT-RED]` still requires manual promotion.

#### 4. Logical Discovery for Callers Outside the App
A service inside an app instance reads its pushed bindings (step 3). A caller outside the app instance finds a logical service through two lookups, and then the registry lookup of step 3 ([ADR-0022](decisions/0022-two-tier-logical-service-discovery.md)). The resolver tells the two cases apart by scope: `AppScope::Local` for an app instance's own services, `AppScope::Foreign` for an app known only by its DID.
*   **First lookup: app DID → supervisor.** The app instance has its own master DID, minted at `adopt`. The key delegates nothing. It signs a community registry record that maps the app DID to the substrate that runs the supervisor.
*   **Second lookup: topology document.** The caller asks that supervisor to `resolve` an app DID and a logical service name. The supervisor answers with a topology document signed by the app instance's master key. The document holds the service name and the mode (`singleton`, `redundant` or `sharded`). It also holds the member master DIDs (never addresses), the epoch, the generation, a validity time and a suggested cache time. A reader checks the signature against the app DID, not against the connection it arrived on, so any party may relay the document. The supervisor answers with the full member set or refuses. It never returns a part of the set. An unknown app, a retired instance and a caller without the `supervisor/resolve` grant on the app get the same refusal, so a caller cannot probe which apps exist. A service that the app declares with `topology_visibility = "open"` needs no grant. The Roym `exchange` service is declared this way. A paused instance still answers. A retired one is refused.
*   **Master DID → endpoint.** This is the per-call registry lookup described in step 3. It is unchanged.

`roymctl app resolve <app-did> <service-name>` runs both lookups, verifies the document against the app DID, and prints the members.

### [LFC-VER] Versioning & Migration Flow

#### 1. WASM Component Database Migration Lifecycle
To handle data schema evolution securely, the system uses a lifecycle hook within the WASM component, executed with elevated capabilities.

When a WASM service is deployed, the substrate calls a hook that the guest exports. It calls `init()` when the service has no database yet (a first deploy) and `migrate()` when the service already has one (a re-deploy). A deploy that is identical to the installed, running service (same caller) does nothing, so no hook runs. This holds only after the node has run a full deploy of that service since it started. A component that does not export the hook is skipped. If the hook returns an error, the deploy fails with that error.

*   **Elevated Init Execution**: The Substrate loads the new version of the WASM binary and calls its exported `init()` or `migrate()` lifecycle hook. Importantly, the Substrate adds an elevated capability (`data-layer/admin` on the service's own resource) to this execution context.
*   **DDL and Transformation**: In the hook, the WASM code uses generic data-layer host functions (for example, `execute-ddl`) to change the schema (DDL) and to transform data where needed. The elevated capability allows DDL. Standard REST/RPC calls are sandboxed to restricted CRUD operations.

> **Envisioned.** Not built yet. The substrate does not pause traffic, take a snapshot, restore one or record a replication epoch. After a failed `migrate()`, the database is left as the hook left it.

*   **Pause & Snapshot** (before the hook): When an upgrade starts, the Substrate pauses traffic to the specific `SynSvc` endpoint. The internal router temporarily buffers requests or returns a `503 Service Unavailable`. The Substrate takes a filesystem-level snapshot of the component's underlying SQLite database.
    *   For replicated services, the primary first records a replication epoch. Then the primary waits for the configured secondaries to acknowledge the latest safe frame. Or the operator explicitly accepts an upgrade with degraded redundancy. This depends on `[PLT-RED]`, which is not built.
*   **Commit or Rollback** (after the hook):
    *   If the hook returns `Ok`, the Substrate considers the upgrade successful, drops the old database snapshot, and resumes routing traffic to the new component.
    *   If the hook returns `Err` (or panics), the Substrate aborts the upgrade. It unloads the new WASM module, restores the SQLite database from the snapshot, and resumes routing traffic to the previous WASM binary.

#### 2. Network Protocol Handshake & Capability Matrix
Today a connection uses one fixed protocol identifier, `syneroym/0.1`. The route preamble names the application protocol of each stream. A callee that does not speak the named protocol answers with a typed `unsupported-protocol` error. No list of protocols is exchanged. Some persisted and signed formats carry their own version and refuse a version they do not know: the signed record envelope (`ENVELOPE_VERSION`), the identity backup (`IDENTITY_BACKUP_VERSION`) and the Master Anchor payload (`master_anchor_v1`).

> **Envisioned.** Not built yet. No node exchanges protocol profiles or picks a shared protocol.

To avoid rigid (and brittle) version matching across a decentralized network, Substrates negotiate network capabilities dynamically.

*   **1. Handshake Negotiation**: During the initial connection phase over Iroh, node A and node B exchange a list of their supported protocol profiles (e.g., `["syneroym/rpc/v1", "syneroym/rpc/v2"]`).
*   **2. Capability Resolution**: The routing layer inspects the shared protocols and establishes communication using the most capable, mutually understood protocol. If the intersection is empty, the connection is cleanly rejected.
*   **3. Case-by-Case Deprecation**: The core team does not use an automatic sliding-window (N-x) deprecation policy. It removes older protocol handlers from the Substrate binary case by case, as the network matures.

## Phase 4: Advanced Services & Tooling

### [ADV-OBS] Observability enhancements

**Built today.** Components count requests and errors through the `metrics` facade. A lock-based in-memory recorder holds the counters, gauges, and histograms. The substrate can serve a JSON snapshot of the recorder over HTTP when the metrics endpoint is enabled. The `ObservabilityEngine` sets up logging, installs the recorder, and samples system use once a second. See [Observability Architecture](#observability-architecture) for the signals that exist and for the listing owner-facing design.

> **Envisioned.** Not built yet. No `metrics.db`, no channel pipeline, no byte counters per stream and no metrics RPC exist. This design keeps metrics in a SQLite file. The Envisioned design in [Owner-Facing Observability](#owner-facing-observability) keeps recent spans and metric snapshots in memory. The two disagree on where metrics are kept. Neither is built. Today metrics live only in the in-memory recorder. The design below calls its background task the `Metrics Pipeline` so the name does not conflict with the built `ObservabilityEngine`.

#### 1. Observability Pipeline & Non-Blocking Emission
To keep observability from adding latency to the hot paths (WASM execution and Iroh/WebRTC network routing), the metrics pipeline is asynchronous and decoupled:
*   **Event Emitters**: The core components (Router, WASM runtime, and Gateway) emit raw metrics as lightweight data structs. Today the Router and the WASM runtime emit counters and gauges through the `metrics` facade, and the Gateway emits none.
*   **MPSC Channels**: These structs are sent over non-blocking `tokio::sync::mpsc` channels to a dedicated, low-priority `Metrics Pipeline` background task running within the Substrate.
*   **Buffering**: The channel buffers absorb sudden bursts of high throughput. So the hot paths are not delayed, even under heavy load.

#### 2. Dedicated Time-Series Storage (metrics.db)
Observability data is high-volume and append-heavy. To stop these operations from competing with the critical operational state of the node (the per-service `state.db` files and `substrate.db`), metrics go to a dedicated embedded database:
*   **File Isolation**: A separate `metrics.db` SQLite database is maintained.
*   **Rollup Engine (Cron Task)**: A background Tokio cron task wakes up periodically (for example, every 5 minutes) to aggregate data. It selects raw events older than a set threshold and aggregates them into 1-hour buckets. It inserts the buckets into a `metrics_1h` table and deletes the raw events to free space.
*   **Extensible Schema**: The tables (`metrics_raw`, `metrics_1h`) have an extensible JSON or BLOB column (`metadata`). It holds new attributes such as AI/LLM token usage, GPU execution metrics, and future billing parameters ("agreed rates"). No strict schema migration is needed to add them.

#### 3. Metering & Relays
For multi-hop scenarios and standard data routing, measuring data transfer is important:
*   **Stream Counting**: The routing proxy layer maintains byte counters (`bytes_tx`, `bytes_rx`) for every active stream.
*   **Identity Tagging**: These counters are tied to the authenticated Peer IDs (DIDs) of the connection.
*   **Periodic Flush**: Counts are flushed to the `Metrics Pipeline` when a stream closes or at set intervals for long-lived streams. This phase leaves out cryptographic receipts on purpose, to keep it simple. Logging the attested counts gives enough baseline trust for standard metering.

#### 4. Authorized Access
The unified authorization engine (FDAE, [ADR-0017](decisions/0017-fdae-policy-schema-and-compilation.md)) controls access to `metrics.db` through standard RPC endpoints:
*   **Root Capabilities**: The Substrate owner uses an administrative UCAN. Queries then run against `metrics.db` without restrictions.
*   **Scoped Capabilities**: SynApp/SynSvc owners who call the metrics RPC present a UCAN bound to their identity. The engine automatically adds a `WHERE service_owner_did = ?` clause to the SQL query.
*   **Data Consumption**: The Metrics Pipeline does not host its own visualizations. Standalone SynApps or dedicated BI tools, acting as external clients, use the metric data. The small owner status page in [Owner-Facing Observability](#owner-facing-observability) is a separate design. It reads the `health-narrator` state, not `metrics.db`.

### [ADV-AI] Advanced AI & Agentic Workflows

> **Envisioned.** Not built yet. No inference wrapper, agent service, `rig-core` dependency or vector store exists. The Universal Proxy that the design relies on does exist ([Universal Proxy](#3-universal-proxy-inter-component-rpc)). The Roym product has no AI assistant.

*   **Local Inference Engine Wrapper (Ollama / Candle):**
    *   **Design:** The substrate provides a lightweight wrapper service that controls the underlying AI engine (for example, **Ollama** as a managed process). The wrapper tells the AI engine to download and install base models. A node-operator-defined allow-list strictly gates this, to prevent bandwidth and storage exhaustion. The wrapper also proxies inference calls from agents to the correct model combination, and the agents do not see this. Alternatively, for tighter integration without external daemons, HuggingFace's **Candle** framework could be embedded directly in a Rust host extension for in-process inference of GGUF models.
    *   **Hardware Capability Gating & Decoupled Architecture:** Automatic hardware capability checks gate the ability to download, install, and serve models locally (for example, detecting GPU/NPU presence and system RAM capacity). The owner can also set explicit configuration override flags at substrate startup. If the hardware lacks the required capabilities, or the feature is manually disabled, the local inference wrapper is deactivated. The Agent logic (WASM) and LLM Inference (GPU) are fully decoupled. So a node can still run local Concierge Agents and send their raw inference requests through the Universal Proxy to designated remote LLM listing owners. Alternatively, a node can outsource the entire agent-and-LLM stack remotely. Importantly, these remote fallback endpoints are set explicitly in the proxy agent service configuration. This keeps the core substrate from depending on application-layer discovery mechanisms.
*   **The Concierge Agent Architecture:**
    *   **Design:** A native WASM `SynSvc` built using **`rig-core`**. Importantly, `rig-core` remains the base for *all* agentic workflows. It provides the core abstractions for communicating with LLMs, generating embeddings, and defining MCP tools in Rust. The different "Architectures" below are simply routing logic built *on top* of `rig-core`'s completion API.
    *   **WASM Component Compilation:** Host socket networking (like `reqwest`) is not allowed. To compile `rig-core` to `wasm32-wasip2` without it, Syneroym implements a custom `SyneroymModel` struct that fulfills `rig-core`'s `CompletionModel` and `EmbeddingModel` traits. This custom implementation routes all LLM requests through the **Universal Proxy's WIT interface** and not over standard HTTP. This keeps the WASM sandbox rules and keeps the full convenience of `rig-core`.
        *   **Implementation Pointers for WASM Targeting:**
            1.  **Disable Default Features:** When you import `rig-core` in `Cargo.toml`, always use `default-features = false`. This avoids pulling in `reqwest`, `tokio` multi-threading, or platform-specific TLS libraries. These will fail to compile or link under `wasm32-wasip2`.
            2.  **Custom Trait Implementation:** The custom `SyneroymModel` must implement `rig::completion::CompletionModel`. Inside the `completion()` async function, construct a WIT RPC payload using the generated bindings (e.g., `syneroym::rpc::invoke(...)`) targeting the local LLM inference `SynSvc`.
            3.  **JSON Serialization:** Use `serde_json` to turn `rig-core`'s `Prompt` structs into byte arrays before you send them over the WIT boundary. Use it also to deserialize the raw proxy response back into `rig-core`'s `CompletionResponse`.
            4.  **Async Execution Limits:** `wasm32-wasip2` components execute asynchronously via WASI event loops. Ensure internal agent loops yield correctly. Do not rely on heavy multi-threaded runtimes (like `tokio::spawn` with work-stealing), because they are incompatible with the single-threaded WASM component model.
            5.  **Adapter Crate (`syneroym-rig-adapter`):** To hide this complexity from SynApp developers, the platform will provide a lightweight `syneroym-rig-adapter` crate. This crate will pre-configure `rig-core` with the correct WASM-compatible flags and automatically add the `SyneroymModel` proxy bridge. Developers can then write agent logic without working around the WASM compilation toolchain.
    *   **Workflow Architectures (Hybrid Approach):**
        *   **1. Plan-and-Solve (Generic Fallback):** For open-ended queries, the agent uses `rig-core` to generate a sequential plan, then executes a generic loop against that plan.
        *   **2. Finite State Machines (FSM):** For critical workflows (e.g., "Checkout Process"), developers define explicit stages. The Concierge Agent uses `rig-core` to execute the specific prompt and tool bindings for the active stage, guaranteeing safe recovery points.
        *   **3. Multi-Agent Delegation:** For highly compartmentalized tasks, the Concierge Agent uses `rig-core` to start and coordinate specialized sub-agents.
        *   **4. Orchestrated Loopcraft & Nested Sub-Agents:** To move beyond brittle single-agent loops, the architecture uses "Loopcraft." Using `rig-core`, developers define primitives (specialized sub-agents and tool loops). Importantly, these specialized loops are packaged as standard WASM `SynSvc` components and expose their entry points through WIT interfaces. During execution, the Concierge Agent acts as a stateful orchestrator, conditionally routing work to these nested WASM components via the Universal Proxy. If it drafts an Action Card, it yields to a strict "Verification Loop" component to check FDAE constraints. Because each loop is a distinct WASM component, it natively inherits Syneroym's zero-trust isolation, access controls, and observability metrics.
*   **Retrieval Augmented Tool Discovery:**
    *   **Execution:** The agent provides a `search_tools` function. When called, it searches `sqlite-vec`, dynamically appends matching MCP definitions to the LLM's context array, and prompts the LLM to continue.
*   **Human-in-the-Loop & Execution Validation:**
    *   **Design:** HITL and observability are strictly configuration-driven. If a tool schema or capability policy explicitly defines `requires_consent=true`, the agent suspends its Tokio task and pushes a consent request. Progress events expose tool traces, requested capabilities, and validation outcomes rather than raw private model reasoning.
*   **Agent-to-Agent Delegation Protocol:**
    *   **Design:** Agents use the Universal Proxy and Community Identity/Endpoint Registry to establish encrypted Iroh streams and exchange structured negotiation intents.
*   **Vector Database & Long-Term Memory (sqlite-vec):**
    *   **Design:** The Ecosystem Vector Directory and Long-Term Memory are backed by **`sqlite-vec`**, which works with the existing SQLite infrastructure.

### [ADV-DEV] SynApp Developer Tooling & SDKs

*   **Transparent Developer Experience Design:**
    *   **Architecture:** Do not add custom opaque CLI wrappers for compilation. Instead, the ecosystem relies on `cargo-component` to compile `wasm32-wasip2` targets. This design guarantees that `rust-analyzer` and AI IDEs continue to work perfectly, as they understand standard `Cargo.toml` dependencies and macros.
*   **Local Substrate Integration:**
    *   **Architecture:** The design uses the actual Syneroym Substrate node for local development and end-to-end testing. It does not build a redundant "Dev Host" environment. SynApps are decoupled from the Substrate through WASM WIT imports, so the WASM build needs no compile-time host integration. Developers simply deploy their compiled `.wasm` to a local substrate with `roymctl app deploy`. WASM is the general path. Roym also has a second, native build: the same source tree links into the substrate behind the `roym` Cargo feature, through the `syneroym-app-host` traits and the in-process `syneroym-app-host-native` implementation.
*   **Saga Primitive for Guests:**
    *   **Architecture:** A guest service that drives a workflow across several services can record each step as a saga step. When the guest gives up, or the deadline of the saga passes, the substrate walks the steps backwards and calls the matching compensation ([ADR-0023](decisions/0023-durable-async-primitives.md)).

> **Envisioned.** Not built yet. No `cargo generate` template repository and no `syneroym-dev-sdk` crate exist. Today the `test-components/` folder holds minimal example guests, and tests start the real substrate.

*   **Project Template:**
    *   **Architecture:** We provide boilerplate generators like `cargo generate --git syneroym/synapp-template`.
*   **Pure Unit Testing Mocks (`syneroym-dev-sdk`):**
    *   **Architecture:** For fast, isolated unit testing, we provide a lightweight mock SDK. This library contains pure, in-memory implementations of the WIT interfaces (e.g., a `HashMap`-backed key-value store instead of real SQLite). It does not embed any complex host execution logic. Developers link these mocks in their test configuration, so they can verify their core WASM application logic instantly, without starting a node.

## Phase 5: Peer-to-Peer Community Primitives

### [P2P-DSC] Tag-Routed Discovery Routing Mechanics

**Built today.** Discovery is what the Roym `exchange` service does beside the `membership` authority. A SynOrg runs both services. Listing owners publish listings to the exchange. Any caller can ask it to search by category, area, text, and filters, because `exchange.search` is open on the wire. A searcher's node keeps a list of up to 8 exchanges that the person chose. The client makes one call to `exchange.find` on its own node, which queries every added exchange in parallel via `proxy.call-all`, up to `call_all_max_concurrency` (default 8). Each call has a time limit of 1.7 s, or 2.4 s when the exchanges may also ask their friends (the default). The node verifies the signed envelope of every listing itself and does not trust the exchange's word. It merges candidates round robin across sources, then verifies only what enters the page: at most 50 shown and 20 refused, at most 70 envelope checks, each hit labelled against the person's trusted authorities. Each client chooses which exchanges it queries. A node forwards no query for another node, except that an exchange passes a search on to its friend exchanges; a passed-on call waits at most 1.7 s and uses at most 2 of the 4 slots for parallel calls. The Hub's **For you** order re-sorts only the merged page on the person's node with local signals. Every verified wire call to an exchange counts in a per-caller slot of 600 an hour. See [Search](roym-integrated-experience-spec.md#search) in the Roym spec.

> **Envisioned.** Not built yet. No query carries tags or a hop limit (TTL), and no node forwards a query beyond one hop to a friend exchange. An exchange queries only the friends its owner named, so wider federation between aggregators does not exist. The tag routing below is one option for later. It is not the plan. The leaf index shards in [Discovery & Matching](#discovery--matching) are another option.

**Design Approach (one option):**
*   **Routing Execution:** Discovery intents are formatted as standard RPC messages containing a payload and a set of `Hierarchical Tags` (e.g., `["community", "tech", "rust-devs"]`). When a node receives an intent, it checks its local registries. If a match is found, it returns the explicit ID.
*   **Query Forwarding & Hop-Limits:** If no local match exists, the node checks its active connections for peers that match the requested hierarchical tags. It forwards the intent to those peers. To prevent infinite loops and network flooding, every intent includes a strict `Time-To-Live (TTL)` counter that decrements on each hop.
*   **Aggregator Integration:** If a node configures a known Aggregator as a "super-peer", it maps a broad hierarchical tag (like `["global"]`) to that Aggregator's explicit ID. Unmatched queries then go to the heavy index, and the substrate needs no custom logic.

### [P2P-REP] Satisfaction Signal Mechanics

**Principles.** The reputation design is not frozen. It will be frozen later. Only these principles are fixed today. Reputation is decentralized, reliable, and transparent. The owner controls what is shared.

**Built today.** Roym computes no score. A party can write a rating of `0`, `1` or `2` in its opinion about a deal (see [Trust & Reputation](#trust--reputation)). Roym also keeps two kinds of signed receipt for a booking: the agreement receipt and the fulfilment receipt. Each party signs its own copy. Neither copy refers to the other, and no signature depends on the other one. A receipt is complete when a copy from each party exists. The record id of each receipt is a content digest.

> **Envisioned.** Not built yet. No score, moving average, summary or reputation log exists. The design below is a candidate. The one record signed by both parties, with vouching, in [Trust & Reputation](#trust--reputation) is another candidate. Neither is final.

**Design Approach (candidate, not final):**
*   **Signal Payload Structure:** A valid satisfaction signal consists of:
    *   `interaction_receipt`: A cryptographic hash pointing to a receipt that both parties signed, each in its own copy (see Independent, Owned Attestation below).
    *   `score`: An integer strictly bounded to `0`, `1`, or `2`.
    *   `note`: An optional, short text description.
*   **Time-Decay Algorithm:** The app maintains a rolling Exponential Moving Average (EMA). The formula anchors to `1.0`. As signals age past defined thresholds (e.g., 30 days, 90 days), their weight in the EMA computation approaches 0. This pulls the participant's overall score back to `1.0`.
*   **Incremental Rolling Summaries:** Instead of recalculating summaries from scratch, the app triggers a background task when it receives a new signal. It updates simple counters (e.g., `total_ratings`, `moving_average`) and maintains 3 small text fields (e.g., `summary_last_30_days`, `summary_all_time`). This bounded approach guarantees O(1) performance for reputation queries.
*   **Independent, Owned Attestation:** Each party signs and stores its own copy of the `interaction_receipt` in its own single-writer ledger. The receipt is never a jointly-written shared record. Each signature stands alone. A record is complete when both signatures exist. Validity is a check at read time. The check confirms that both independently created, matching signatures exist. It is not a live signing ceremony or a merge.
*   **Participant-Hosted Presentation:** When Participant A evaluates Participant B, B's app serves its own single-writer reputation log directly to A. This log is an append-only log of received signals, the same as any other append-only entity. Participant A's app mathematically verifies the `interaction_receipt` signatures against the network. If valid, Participant A's local AI (`[ADV-AI]`) reads the pre-computed rolling summaries and presents them to the user.

## Phase 6: High-Level Applications (SynApps)

Roym is the one SynApp built so far. It has ten services: `web`, `profile`, `conversation`, `catalog`, `transaction`, `scheduling`, `exchange`, `obligation`, `membership`, and `inbox`. The product is described in the [Roym spec](roym-integrated-experience-spec.md). Each item below says what is built today and marks the rest as Envisioned.

### 0. Core Client Architecture (The Syneroym Hub)
*Addresses the architecture of the universal UI shell.*

**Built today.** The Hub is a thin web UI, written in TypeScript with standard web technologies. The `web` service of Roym serves it, so deploying Roym gives the UI. The master key never enters the browser: the Hub logs in with a delegated key ([ADR-0024](decisions/0024-client-gateway-identity-and-auth-service.md)). The Hub does not own authoritative database state. It reads and writes state through JSON-RPC 2.0 over HTTP (`POST /rpc`) and sends a session token as a Bearer header. See the [Client contract](roym-integrated-experience-spec.md#client-contract).

> **Envisioned.** Not built yet. The Hub runs in a browser. No desktop shell, mobile shell or local agent exists.

**Design Approach:**
To achieve the "Hybrid Headless Substrate" vision, the Syneroym Hub is designed as a "dumb" cross-platform frontend using standard web technologies (HTML/CSS/JS). Because the UI is a thin client that renders signed records as cards, this stack ensures rapid, unified development across all multi-surface views.
- **Desktop (Tauri):** We use Tauri because its native Rust backend can embed the substrate runtime library or supervise a local substrate daemon. Tauri also uses the OS's native webview, which gives a very small footprint. `roymctl` remains the CLI/control surface. It is not the long-running daemon itself.
- **Mobile (Native WebView Wrapper):** We use a thin native shell (Swift/Kotlin or Capacitor) wrapping a WebView. This allows HTML/CSS/JS to handle the dynamic UI, while the native layer handles heavy background tasks like P2P networking, cryptography, and SQLite replication.
- **Data Isolation:** The UI shell may cache presentation data and outbox state for responsiveness.
- **Surface Rendering & Intent Translation:** When a user interacts with a Trusted Room or the Agentic Concierge, the UI just renders the Action Cards or relays raw text/audio to the Substrate's local Rig-core agent. That agent translates the input into API calls.

### 1. Service Bundling & Sub-Workflow Composition
*Addresses the Participant activity of combining multiple services (e.g., Food + Delivery).*

> **Envisioned.** Not built yet. No Roym service composes services of several participants. The building block exists: a guest service can open a saga, and the substrate walks the compensations backwards when the guest gives up or the deadline of the saga passes ([ADR-0023](decisions/0023-durable-async-primitives.md)).

**Design Approach:** 
Syneroym has no central coordinator. To execute distributed sagas across independent participants, we use a loosely coupled "State-Channel" approach. The participant's local node acts as the orchestrator. It holds a composite intent state machine. When sub-task A (Food prep) signals completion through the messaging layer, the participant's local node automatically triggers the next state transition, issuing an event to Participant B (Delivery). If a sub-task fails, the participant's node executes compensating logic (e.g., requesting a refund via Escrow).

### 2. Action Card Architecture
*Addresses the interactive widgets (Quotes, Payment Requests, Receipts) dropped into Trusted Rooms.*

**Design Approach:** 
Action Cards are typed JSON documents, rather than arbitrary portable WASM components. This prevents malicious UI execution on the client device. A card carries a signed record and nothing derived from it. The client template for the card type and version decides the layout and the buttons. When a user taps a button, the Hub calls a Roym JSON-RPC method, for example `agreement.accept` on a quote.

Roym has fifteen card types: `enquiry`, `quote`, `agreement-receipt`, `agreement-progress`, `payment-request`, `payment-acknowledgement`, `fulfilment-receipt`, `deal-decline`, `step`, `commitment-failure`, `eep`, `reputation-question`, `reputation-answer`, `shown-deal`, and `standing-card`. The list is fixed. A card of an unlisted type or version shows as a neutral "unknown" block. See [Cards](roym-integrated-experience-spec.md#cards). (Chat widgets and widget answers are chat messages of content types `application/vnd.roym.widget+json` and `application/vnd.roym.widget-answer+json`, not deal cards, and do not change the card types.)

### 3. Flexible Payment Integration
*Addresses integrating external gateways (Stripe/UPI) alongside out-of-band settlement and earnest effort promises.*

**Built today.** Roym does not process payments or hold money. It does not check that money moved. It records what each side says. It checks only that a payment record uses the agreed amount, currency and method, and it refuses a record that does not. The agreed terms in a quote list the accepted payment methods, the amount, and the currency. The listing owner sends a `payment-request` card (currency, amount, and an optional note). Either party can send a `payment-acknowledgement` card that says a payment happened, with an optional method and a reference as text. The Hub shows a notice that Roym does not see the money move. For earnest effort promises, `ResourceKind::Eep`, `CommitmentKind::EepIssue` and `CommitmentKind::EepReturn` let participants issue and redeem EEPs inside an agreement: for an issue, the issuer's `obligation` service signs version 1, `transaction` sends it as an `eep` card, and the holder acknowledges it; for a return, the holder checks `held-check`, the issuer claims the version at signing and signs a closing or reinstated version once its other commitments are final.

> **Envisioned.** Not built yet. No `PaymentIntent` interface and no external payment gateway code exists. Earnest effort promises (`[APP-ESC]`) replace the earlier mutual credit ledger option.

**Design Approach:** 
The substrate defines an abstract `PaymentIntent` interface for Invoice Cards. An Invoice Card payload contains an array of acceptable settlement methods.
- **External Gateway:** Payload contains a standard Web2 webhook/checkout URL (e.g., a Stripe session ID or UPI deep link). After the external payment completes, the client submits the resulting receipt token back into the chat as proof. The listing owner's node verifies the receipt against the external API before updating local state.

### 4. Portable Data & Reputation Envelopes
*Addresses taking service history and reputation across hosting platforms.*

**Built today.** The Roym backup archive moves a person and their Roym data to a new node (see Backup and Restore in [Layer 2](#layer-2--substrate-runtime)). A signed Roym record carries its issuer and its signature. If a delegated key signed it, the record also carries the delegation certificate. Any node verifies it with the same code, without contacting the issuer.

> **Envisioned.** Not built yet. No Verifiable Credential, JSON-LD or IPFS code exists. The import of a service history into a new data homebase, and the proof of reputation to a new Aggregator, are not built.

**Design Approach:**
Data portability uses standardized Export/Import Envelopes. A listing owner compiles a user's service history into an archive of Verifiable Credentials (signed JSON-LD) or pkarr-signed IPFS blobs. The user imports this envelope into their new data homebase. When the user interacts with a new Aggregator, the user cryptographically proves their past reputation by submitting these pre-signed blobs. The new node verifies the blobs against the original listing owner's public key. It does not need to contact the original listing owner.

### 5. Staked Messaging & Spam Deterrence (Digital Stamps)
*Addresses the activity of a listing owner paying a refundable stamp to send promotional offers.*

**Built today.** The spam control is a limit on first contact. A recipient sets how many first-contact attempts one sender may make in a time window. The default is 3 in 24 hours. A recipient can also block a sender. See [Safety and operations](roym-integrated-experience-spec.md#safety-and-operations).

> **Envisioned.** Not built yet. No stamp, lock or slash code exists.

**Design Approach:**
Without a public blockchain, staking relies on the mutual-credit DLN. A listing owner starts a "locked" multi-sig transaction representing the micro-credit stamp. This intent is attached to the cold-message payload. 
- If the recipient accepts the message, they counter-sign the intent, claiming the credit.
- If the recipient reports it as spam, the recipient signs a "slash" transaction. This destroys the locked credit and creates a signed negative reputation signal. The signal is stored in the relevant participant-hosted reputation log and can be shared with aggregators or peers. It is not written to a global public DHT.

### 6. Decentralized Escrow & Dispute Resolution
*Addresses the Facilitator activity of holding funds or arbitrating.*

> **Envisioned.** Not built yet. Roym holds no money and runs no escrow. It has no dispute workflow. The agreed terms of a quote carry a dispute path as free text only.

**Design Approach:**
The designated Facilitator's own single-writer ledger service is the custodian that holds the pending funds/credits. It is not a jointly-written shared ledger. A 2-of-3 Multi-Signature scheme gates release: an Invoice Intent requires signatures from any two of the three parties (Counterparty, Quote author, Facilitator) before the custodian's single writer executes the release.
- **Happy Path:** Counterparty and Quote author both sign the completion state; the custodian releases funds on receiving both.
- **Dispute Path:** If they disagree, the Arbitrator reviews the case off-chain or through chat logs. The Arbitrator signs a final settling transaction together with the winning party. The custodian applies it as an ordinary single-writer state transition. No merge is involved.

### 7. Aggregator Fuel Quotas
*Addresses how Aggregators prevent spam when indexing catalogs.*

**Built today.** An aggregator is a SynOrg (Syneroym Organization) `exchange` service. It aggregates listing owner data. The `exchange` service limits how often one publisher can call `exchange.publish`. The default is 20 in 24 hours, and the limit is a setting of the exchange.

> **Envisioned.** Not built yet. No fuel quota table exists. Federation between aggregators and the proxying of queries to other aggregators are not built.

**Design Approach:**
In the design, an aggregator is a SynOrg `exchange` service. It can federate with other aggregators and proxy queries to them. It uses the same internal SQLite ledger to track API consumption. A listing owner establishes a DID-based session with the Aggregator. The Aggregator maintains an internal table mapping the DID to an integer "fuel quota". Middleware processes every incoming `exchange.publish` or `exchange.search` API request. It atomically decrements the fuel quota in the local SQLite DB. It rejects requests when the balance reaches zero. Listing owners add fuel through standard Flexible Payment integrations.

## Phase 7: Edge Expansion

### 1. Mobile Operation Limitations (EDG-MOB)
*Addresses how to maintain true P2P functionality under strict mobile OS resource constraints.*

> **Envisioned.** Not built yet. There is no mobile build, no push wake-up and no OS key-store bridge. Two parts exist on the node: the durable outbox with retries ([PLT-ASY](#plt-asy-asynchronous-operations--scheduling)), and the `syneroym:signing` interface, which signs records and returns no key material.

**Design Approach:**
- **Network Throttling Strategies**: 
  - Avoid persistent background services (aggressively killed by iOS).
  - Use `[PLT-ASY]` outbox and retry semantics as the default mechanism for reaching offline mobile nodes.
  - Use APN/FCM push notifications as an optional trigger to wake a mobile node for urgent incoming requests.
  - **Deferred Responses**: When woken by a push notification, the mobile app processes the request locally but defers transmitting the network response until its next OS-scheduled background window. The sender fetches this response through continuous `[PLT-ASY]` retries.
- **Hardware Enclave Abstraction**:
  - The Substrate exposes a platform-agnostic `SecureStorage` and `KeyManagement` WIT interface.
  - The native Rust host bridges this to the specific OS API (Android StrongBox Keystore, iOS Secure Enclave, Linux TPM 2.0).
  - This allows a single SynApp (WASM) binary to perform secure cryptographic operations across all platforms natively.

## Open Questions & Recommendations

> **Envisioned.** Not built yet. This table lists open questions and the direction we prefer for each. Where a row says "Built today", that part exists in the code. OQ-1 is settled.

| # | Question | Priority | Recommendation / Direction |
|---|---|---|---|
| OQ-1 | **DHT implementation choice:** libp2p Kademlia vs BEP 0044. | High | **Resolved: `pkarr` over BEP 0044.** The DHT records are signed `pkarr` packets published to the mainline DHT. There is no libp2p dependency. Iroh stays the peer transport and relay. |
| OQ-2 | **Participant identity for non-self-hosters:** SLA and migration. | High | **Delegated device key.** Built today: the person's master key never enters the browser. `roymctl session delegate` makes a temporary key pair and a delegation certificate. The Hub imports them once and keeps the private key in IndexedDB as a non-extractable WebCrypto key ([ADR-0024](decisions/0024-client-gateway-identity-and-auth-service.md)). Envisioned: encrypted state and keys for multi-device sync, stored as opaque blobs on Syneroym/Aggregator storage. |
| OQ-3 | **Bootstrap governance:** operations and funding. | High | **Consortium Model.** Major aggregators (e.g., Guilds, Meshes) form a non-profit consortium to share the hosting costs of distributed bootstrap nodes. The DHT fallback ensures the network survives. |
| OQ-4 | **Minimum federation contract:** WIT versioning. | Medium | **RFC Process for WIT Interfaces.** Establish `syneroym/core-interfaces`. Use Wasmtime adapter components to translate between versions (e.g., `v1` to `v2`) during deprecation periods. |
| OQ-5 | **Aggregator accountability:** legal and operational obligations. | Medium | **Layer 3/4 Trust Mechanisms.** An aggregator is a SynOrg (Syneroym Organization) `exchange` service. Built today: a SynOrg issues signed membership credentials and withdraws them with signed revocation and moderation records. These are Roym records, not W3C Verifiable Credentials. Envisioned: if a SynOrg is malicious, listing owners move with the Roym archive, drop the bad credential, and get a new one from a trusted SynOrg. |
| OQ-6 | **Infrastructure Provider SLA:** formal guarantees. | Medium | **Substrate Uptime Proofs.** Substrates broadcast encrypted heartbeats to Participant Apps. If SLA drops (e.g., < 99%), UI prompts participant to move to another node using the Roym archive. Built today: a substrate republishes its endpoint records every hour. This is not an uptime proof. |
| OQ-7 | **Participant UX ownership:** Participant App governance. | Medium | **Reference Open-Source Apps.** Built today: the Hub, a web UI, is the one reference client. Envisioned: Syneroym builds and open-sources native mobile and Tauri desktop reference apps. Aggregators fork and brand them. They hardcode their bootstrap nodes and tune local discovery weights. |
| OQ-8 | **Payment rail expansion:** cross-border, smart-contract escrow. | Low | This follows core payments. Evaluate based on initial adoption metrics. |
| OQ-9 | **Regulatory review (superseded):** mutual credit and Syneroym coin. | Low | **Replaced by EEPs (`[APP-ESC]`).** Bilateral EEPs replace native coins and mutual credit, so no internal coin or mutual credit legal review gate remains. |
| OQ-10 | **AI-assisted workflow synthesis:** scope, integration, privacy. | Low | This follows the core platform. Workflows stay manual until then. |

---

## Glossary

| Term | Definition |
|---|---|
| **SynApp** | A composed set of services that together implement a business application |
| **SYN-SUBSTRATE** | The core runtime layer on a NODE. It manages deployment, messaging, discovery, and access control |
| **NODE** | A physical or virtual machine running one SUBSTRATE instance |
| **WIT** | WebAssembly Interface Types — the IDL used for all component interfaces |
| **ABAC** | Attribute-Based Access Control — stage 4 of the data-access pipeline: a guest-exported `authorize-rows` function that checks candidate rows (see [ADR-0017](decisions/0017-fdae-policy-schema-and-compilation.md) §7) |
| **pkarr** | Public-Key Addressable Resource Records — DHT records signed by an Ed25519 key |
| **UCAN** | User Controlled Authorization Networks — capability token standard used for delegation |

> **Envisioned.** Not built yet. The router reserves the `wrpc://` scheme and answers it with a typed *unsupported protocol* error. JSON-RPC 2.0 is the only RPC wire protocol today.
>
> - **wRPC.** WIT-native RPC for streaming calls between WASM components, and between peer substrates over Iroh QUIC.

---
