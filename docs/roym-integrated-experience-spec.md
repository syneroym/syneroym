---
title: "Roym: Integrated Experience"
status: Draft
last_review: 2026-08-13
companion_documents:
  - "[VISION.md](VISION.md)"
  - "[system-requirements-spec.md](system-requirements-spec.md)"
  - "[TERMINOLOGY.md](TERMINOLOGY.md)"
  - "[meta-implementation-plan.md](planning/meta-implementation-plan.md)"
  - "[ADR-0013](decisions/0013-p2p-messaging-architecture.md)"
  - "[ADR-0015](decisions/0015-ucan-capability-model.md)"
  - "[ADR-0016](decisions/0016-native-dispatch-identity-threading.md)"
  - "[ADR-0018](decisions/0018-service-record-visibility.md)"
  - "[ADR-0022](decisions/0022-two-tier-logical-service-discovery.md)"
  - "[ADR-0023](decisions/0023-durable-async-primitives.md)"
  - "[ADR-0029](decisions/0029-machine-translation-host-interface.md)"
---

# Roym: Integrated Experience

## What Roym is

Roym is one place to talk with people, find local help or goods, and arrange
work or purchases. It should feel as simple as a chat app, while letting small
businesses and local groups serve people directly.

It starts with two kinds of local offerings:

- **Home services:** people can find and work with local professionals, such as
  plumbers, cleaners, or electricians.
- **Food and small shops:** people can find local producers and sellers, ask
  questions, and arrange an order or delivery.

Roym does not make people choose one role forever. The same person can chat
with friends, buy something, offer a service, or help run a local group.

## People who use Roym

- **Searcher:** Finds people or shops, asks questions, agrees on work or a
  purchase, and keeps the conversation and record in one place.
- **Listing owner:** A service business or seller. Shows what they offer, speaks
  with the people who ask them for work, manages bookings or orders, and keeps
  those relationships.
- **SynOrg Owner:** Runs a local group (guild, union, cooperative). Approves
  member listing owners, runs an exchange, sets group rules, and handles
  complaints inside the group.

Every person is a participant. Roym has no fixed seller and buyer roles. The
two parties of one deal are the **quote author** (who writes and signs the
quote) and the **counterparty** (the other party).

**Terminology:** This document uses both "local group" (plain English) and
"SynOrg" (Syneroym Organization). They mean the same thing: an independent
administrative domain.

One person can hold more than one role. A SynOrg owner may also be a listing
owner. A searcher may later become a listing owner. The journey below orders roles by
what depends on what, not by who people are.

---

## Decisions of record

These decisions are settled for the first release. The rest of this document
assumes them. Nothing is open. The reasoning behind the one decision that
overturned an ADR is kept at the end, under
[Decisions taken during review](#decisions-taken-during-review).

| # | Decision | Why |
|---|---|---|
| D1 | **Search in the first release is one SynOrg exchange service.** No distributed shard index, no rendezvous hashing, no signed publications. | The Distributed Matching Fabric (`[P2P-DSC]`) is M8 work. It is not needed to show search working across independent installations — see [Scope R3](#r3--cross-installation-trust). |
| D2 | **Roym has one source tree with two build targets.** It compiles to `wasm32-wasip2` and runs in the sandbox, or it compiles into the `syneroym-substrate` binary. Both builds call only host interfaces. | Keeps one codebase and one security boundary. See [Packaging](#packaging-one-source-two-builds). |
| D3 | **The native build must not touch host crates directly.** It goes through the same host interfaces as the WASM build, via an in-process shim. Existing native services (such as the control plane) call `syneroym-data-db` directly; Roym must not. | If the native build could take shortcuts, the two builds would drift and the WASM build would quietly become second-class. |
| D4 | **A message waits in the sender's own outbox, and at the receiver's mailbox when the receiver names one.** A message waits in the sender's own outbox until one of the recipient's substrates is reachable. A receiver that names a mailbox ([ADR-0026](decisions/0026-receiver-chosen-mailbox.md)) can also receive it there while it sleeps. The mailbox sees only metadata. | This is [ADR-0013](decisions/0013-p2p-messaging-architecture.md) §3, already decided. Mailboxes would need their own ADR covering encryption, retention, abuse, deletion, and operator-visible metadata. That is not first-release work. |
| D5 | **Group chat uses an owner-distributed group key over a Gossip DAG, ordered by raw sender timestamps.** The group owner generates one symmetric key per epoch and sends it to each member over the existing 1:1 channel, then generates a new one on every join, every removal, and on a schedule. Not MLS. | **Revised 2026-08-13**, amending [ADR-0013](decisions/0013-p2p-messaging-architecture.md) §6. MLS assumes a Delivery Service that gives every member the same order of Commits. We have no server, and a DAG sort does not supply that: a member can apply the only Commit it has seen, advance its epoch, then receive one that sorts earlier — and MLS epochs are forward-only. The ordering rule from §5 is unchanged and still correct. See [O1](#resolved-o1--group-key-management) for the full reasoning. |
| D6 | **Clients talk to Roym as JSON-RPC through the client gateway.** The HTML UI is one such client, served by a thin Web entrypoint service that is also the single API origin. The API is the product boundary, not the UI. | Any other client — a different UI, a script, a CLI — can be written against the same API. **Revised 2026-08-18:** the entrypoint originally existed for two reasons, and only one survives. Five services would still mean five browser origins, so a single API origin is still worth a service. But "a WASM component cannot serve HTTP" stopped being true when [M06A](planning/milestones/M06A-app-platform-surface/task.md) completed (2026-08-17), so **the entrypoint is now an ordinary WASM component and is no longer exempt from D2 and D3** (M06B `D-06B-1`). See [Client contract](#client-contract). |
| D7 | **The substrate signs on the person's behalf under delegation.** The user's Master DID delegates to the Substrate Node DID; Roym signs with the delegated key. Private user keys do not go into browser storage. | [ADR-0013](decisions/0013-p2p-messaging-architecture.md) §1 already defines this delegation. It also means the gateway must learn which person is asking — see [gap G3](#substrate-work-required). |
| D8 | **Every participant installs a substrate, including searchers.** There is no browser-only searcher path in the first release. | The client gateway binds `127.0.0.1` by default. A node owner can turn on remote access, and a remote client then logs in with `delegated-key`; a remote Hub needs HTTPS ([ADR-0028](decisions/0028-remote-client-access.md)). A hosted gateway serving browser searchers who have no node of their own is still not built — see [gap G3](#substrate-work-required). The lightweight device identity from the requirements still applies; the person just runs it on their own machine. **How the browser proves who it is** — a login against a node auth service, not a gateway-owned session — is settled by [ADR-0024](decisions/0024-client-gateway-identity-and-auth-service.md) and built in M06C slice C1.1. ADR-0024 assumes that the browser and the gateway are on the same machine. [ADR-0028](decisions/0028-remote-client-access.md) adds remote access as a setting the node owner turns on: the gateway then accepts clients from other machines, and `local` login is off. |
| D9 | **The Transaction service runs on the quote author's substrate.** | It makes the quote author the single writer for a transaction, which the requirements demand. Putting it on the SynOrg would make the group a required intermediary and would break quote authors who belong to no group. |
| D10 | **Group chat is core, not a stretch.** Attachments and multi-device sync are not. | Group chat is a flagship demonstration and shares the Gossip DAG with nothing else in the release, so it cannot be added cheaply later. Attachments and multi-device sync are separate systems that no other core goal depends on. |

> **Note on the plan text.** The meta plan's M6 item 3 says "relative-clock
> deterministic ordering". [ADR-0013](decisions/0013-p2p-messaging-architecture.md)
> §5 explicitly rejects relative-clock negotiation and chooses raw sender
> timestamps. The plan wording is stale and should be corrected to match D5.

---

## What Roym is made of

Roym is a SynApp: one deployment and management unit that groups several
services. Each service has its own API, its own data, and its own access
rules. They talk to each other through declared `Bind` dependencies, never
through shared database access.

| Service | Runs on | Owns | Main API |
|---|---|---|---|
| **Web entrypoint** | Every participant's substrate | The UI bundle; nothing else | serves static assets; forwards JSON-RPC to the nine other services |
| **Conversation** | Every participant's substrate | Conversations, messages, delivery state, outbox, group keys, message bodies, and the search index over them. Changes appear on the host event feed (`/_syneroym/events`, ADR-0027) | `open`, `send`, `history`, `conversations`, `delivery-status`, `outbox`, `retry`, `search`, `delete-message`, `transcript-digest`, `group.*`, `export`/`import` |
| **Profile & Contacts** | Every participant's substrate | Own profile, contact list, favourites, block list, reports | `profile.get/set`, `contacts.*`, `block.*`, `report.*` |
| **Catalog** | Listing owner's substrate | Offerings and wants, their prices, areas and text | `intent.*` (incl. `verify`, `limits`/`set-limits`), `export`/`import` |
| **Obligation** | Every participant's substrate | The EEPs this person issued and holds: the signed versions, the acknowledgements, and the queued records that carry them. The only writer of an EEP. | `obligation.issue`, `.receive`, `.can-issue`, `.held-check`, `.claim`, `.claim-confirm`, `.claim-release`, `.resolve-return`, `.drive`, `demand.send`, `.get`, `.list`, `.decline`, `.answered`, `split.request`, `holdings.request`, `eep.get`, `.list`, `.verify`, `.fork-proof`, `evidence.verify`, `limit.set`, `.list`, `.check`, `obligation.outstanding`, `eeplog.list`, `.rebuild`, `obligation.statement-part` (`transaction` only), `.export`, `.import`; five wire methods from another node (`demand`, `split`, `acknowledge`, `holdings`, `deliver`) |
| **Scheduling** | The substrate of the party that gives a slot | Availability slots and the seat reservations on them. Only `transaction` calls the reservation hooks, and no other node can | `availability.*`, `export`/`import` (the hooks `reservation.prepare`, `.reserve`, `.confirm` and `.release` are local calls with no route from the Hub) |
| **Transaction** | Quote author's substrate | Enquiries, bids and quotes, agreements, commitments, settlements, event log, statements. A wanter's node also receives bids on its wants and closes a want. It also keeps the state of the evidence and opinions that this person wrote, the questions to and answers from contacts, and the deals and standing cards that people showed in a chat. Changes appear on the host event feed (`/_syneroym/events`, ADR-0027) | `enquiry.*`, `quote.*`, `bids`, `close-want`, `agreement.*`, `payment.*`, `fulfilment.*`, `step.*`, `eventlog.*`, `statement.*`, `deal.*`, `publish-outcome`, `write-opinion`, `respond`, `withdraw`, `ask-contact`, `answer-contact`, `show`, `shown-records` |
| **Membership** | SynOrg's substrate, on every installation (deployed everywhere the SynApp is) | Member list, signed membership credentials, revocations and membership-wide moderation decisions, and the authority's changes feed | Authority half: `membership.info`, `membership.status`, `membership.changes` (same-node, or an exchange on the reader list), `membership.readers`/`add-reader`/`remove-reader` (the reader list; the Hub's Readers panel), `member.*`, `credential.*`, `revocation.*`. Local authority settings: `membership.settings`/`set-settings`; `export`/`import` |
| **Exchange** | SynOrg's substrate, on every installation (deployed everywhere the SynApp is; the column names where the server half *matters*, not where the component lives) — and, on a searcher's own node, that person's list of exchanges and trusted authorities | Publishing policy and exchange settings, published offerings and wants, search index (with `kind` and `closes_at_secs`), withdrawal marks, stored 32 KB thumbnails, own hides, membership status cache, friend exchanges and the wants they passed on, match jobs and the notification queue, the evidence records and opinions of deals whose home exchange it is, trusted authorities, client sources, `published_to` rows and held memberships | Server half: `exchange.search`, `exchange.info`, `exchange.publish`, `exchange.forward-want` and `exchange.forwarded-match` (from a listed friend only), `exchange.evidence`, `exchange.counterparty-sets`, `exchange.publish-evidence`, `exchange.write-opinion`, `exchange.report-final`, `exchange.opinion-state`, `exchange.respond`, `exchange.withdraw`, `exchange.remove-signer` (local, the owner only), `exchange.unpublish`, `exchange.hide`/`unhide`/`decisions`, `exchange.drive` (sends want withdrawals, then reads the own authority and, in one batch, authorities on other nodes), `exchange.authority-states` (local; the Hub's authority list with its last-read time, stale and problem marks). Client half (local-only, one node's own list of exchanges, trusted authorities, `published_to` and search runs): `exchange.add-source`/`remove-source`/`sources`, `exchange.publish-to-source`, `exchange.published-to`, `trust.list`/`add`/`remove`, `exchange.find`, `exchange.find-for-want`, `exchange.browse-source`, `exchange.run-envelope`, `exchange.check-status`, `exchange.read-evidence`, `exchange.read-opinion-state`, `exchange.reputation-sends` |
| **Inbox** | Every participant's substrate | Match notifications from exchanges, the list of exchanges that may send them, and the intents that the person muted. Not in the Roym backup | `inbox.notify` (from an exchange on the list, or the exchange on the same node), `inbox.list`, `.mark-seen`, `.mute`, `.unmute`, `.mutes`; `inbox.address` and `.set-allowed` are local calls from `catalog` and `exchange` |

Four rules follow from this split:

1. **The Transaction service is the single writer for a transaction.** It lives
   on the quote author's substrate, because the quote author owns the offer. The
   counterparty's actions reach it as requests, not as direct writes. This is what
   the requirements mean by "a single writer per service resolves this".
2. **The exchange is optional.** A searcher can reach a listing owner by direct
   link or referral with no exchange involved. A listing owner can be live and
   sell without joining any SynOrg. The exchange adds reach and trust
   evidence; it is not a required step in any protocol.
3. **The Conversation service is symmetric.** Every participant, including a SynOrg
   owner, runs the same one. There is no "customer support" variant.
4. **The Web entrypoint holds no business logic.** It serves files and forwards
   calls. Anything it decided would exist only in the native build, which would
   make the WASM build quietly incomplete and break D2. See
   [Client contract](#client-contract) for why it exists at all.

## Client contract

```
  HTML UI ─────HTTP────▶ client gateway (7960) ──▶ Web entrypoint ──▶ Conversation
  any other client ────▶          "                (one origin)    ├─▶ Profile & Contacts
                                                                    ├─▶ Catalog
                                                                    └─▶ Transaction
```

The UI is served with the app, from the Web entrypoint. Deploying the Roym
SynApp gives you its UI; there is no separate install and no version skew
between the UI and the API it speaks to.

**Why a separate service rather than the Conversation service serving it.** This
originally rested on two independent reasons. **Only the second survives**
(revised 2026-08-18):

1. ~~**A WASM component cannot serve HTTP.**~~ **No longer true.**
   [M06A](planning/milestones/M06A-app-platform-surface/task.md) closed this on
   2026-08-17: a component now serves static assets straight from blob storage
   without being instantiated (A1), handles an inbound HTTP request in guest
   code (A2), and answers a WebSocket upgrade (A3) — proven end to end from a
   real browser against `test-components/miniapp-demo1-wasm` (A4, A5). The
   native `miniapp-demo1-web` pattern this bullet pointed at is now one of two
   options, not the only one.
2. **One browser origin.** The gateway routes by `Host:`, so each service is a
   different hostname and therefore a different origin. A UI served from one
   hostname that called the other four directly would need CORS headers on
   every service and a preflight on every call. Routing through one entrypoint
   removes that entirely. This reason is untouched by M06A and still holds, so
   the entrypoint stays — as a WASM component.

The entrypoint reaches the other nine services by declared dependency, which is
intra-app and works today.

- Every Roym capability the UI uses is a public JSON-RPC method. If the UI
  needs something the API cannot do, the API is wrong, not the UI. The developer guide's "Build a Roym client" section shows a client that uses this API with `curl`.
- The UI holds no user private key and no business logic it cannot recompute
  from the API.
- ~~The entrypoint is the **only** part of Roym exempt from D2 and D3.~~
  **Exemption retired 2026-08-18** (M06B `D-06B-1`). It existed only because a
  component could not serve HTTP; M06A removed that, so **no part of Roym is
  exempt from D2 and D3**. The original caveat still applies in spirit: the
  entrypoint holds no business logic, and if logic moves into it the WASM build
  stops being a complete Roym.
- **Shipped differently than planned here** (M06C slice C2): the UI bundle is a
  packed asset bundle (`crates/roym_web/ui/bundle.tar.gz`, `mise run
  build:roym-ui`) deployed alongside `web`'s manifest entry
  (`assets.archive`), not compiled into the entrypoint binary. It still
  versions with the app automatically, since a redeploy of `web` is how a UI
  update ships — the outcome this bullet asked for, through the same
  asset-bundle mechanism the other services already use.

**The gateway binds `127.0.0.1` by default (a node owner can turn on remote
access, ADR-0028), and in `login` mode the person's identity
reaches every Roym service.** [ADR-0024](decisions/0024-client-gateway-identity-and-auth-service.md)
(slice C1.1) made the gateway a dumb proxy with an `identity_mode`; in
`login` mode the node auth service mints a `syneroym_session` cookie that
the connection router verifies, so a Roym service sees the person's DID as
its `HttpRequest.caller` (`web`) — not the node's. The browser still runs on
the same machine as the substrate for the first release (spec D8).

---

## Packaging: one source, two builds

Roym is written once against the host interfaces. It is then built two ways.

| | WASM build | Native build |
|---|---|---|
| Target | `wasm32-wasip2`, run by Wasmtime in the sandbox | linked into `syneroym-substrate`, behind a Cargo feature |
| Host calls | `wit-bindgen` guest bindings | in-process shim implementing the same interfaces |
| Data access | host interfaces only | host interfaces only (D3) |
| Use | untrusted or separately-deployed installs | installs that want Roym built in, and lower call overhead |

In Rust terms: define one trait per host interface, implement each trait twice
(guest bindings, native shim), and make Roym generic over them. The same
integration tests run against both builds. A test that passes on one and fails
on the other is a bug in the shim.

**This is the constraint that sets M6's real size.** Roym cannot use any
capability that does not exist as a host interface. Two capabilities it needs
do not exist yet — see [G1 and G2](#substrate-work-required).

---

## First release scope

This table is the only normative scope statement in this document. The journey
and technical sections that follow explain it; they do not extend it.

Work is grouped into four releases. Each release must pass its acceptance
tests before the next begins.

> **Scheduled 2026-08-24.** All four releases are
> [M06C](planning/milestones/M06C-roym-product/task.md), which exists to
> build exactly this table. Owners:
>
> | Release | Slices |
> |---|---|
> | R1 — a usable local guild | **Passed (2026-09-08)**. **C4** (identity, profile, contacts, safety), **C5** (catalog, conversation), **C6** (exchange search), **C7** (request → quote → agreement, cards). R1's gate closed at the end of C7 |
> | R2 — the transaction vertical | **Passed (2026-09-24). C8** |
> | R3 — cross-installation trust | **Passed (2026-09-29). C9** |
> | R4 — private group chat | **Passed (2026-09-30). C10** |
>
> Three earlier slices carry no release because they are groundwork the whole
> table sits on: **C1** completes the dual-build shim, **C2** builds the
> SynApp skeleton and the Hub shell, and **C3** builds the signing interface
> and the signed-record envelope every row below depends on.
>
> **The exchange service deliberately spans two releases** — its search half
> is R1 and its trust half is R3, and R2 has none of it (M06C `D-06C-6`).
> That split is what keeps "the exchange is optional" enforceable rather
> than aspirational.

### R1 — A usable local guild (**Passed 2026-09-08**)

| Goal | Required contract | User scenario | Excluded | Acceptance test |
|---|---|---|---|---|
| A person can be a participant without running a full install of their own | Device-bound participant key with encrypted backup and import (`[FND-IDT]` Lightweight Participant Identity) | A participant sets up, backs up, then restores on a clean machine | Recovery by an operator; social recovery | **Passed (C4, C5).** Restore on a clean node reproduces identity and history; no operator can impersonate |
| A listing owner can publish what they offer | Versioned listing schema covering booking, payment, product, service, location, relationship, service-record, and the agree-as-listed terms (acceptance, instant limit, cancellation, refund and dispute texts, quote lifetime) | Listing owner publishes a listing and edits it | Media galleries; stock counting | **Passed (C5).** Listing round-trips through export/import with schema version preserved; the agree-as-listed fields are optional, so a listing that names none signs the same bytes as before |
| A listing owner can show photos, and a searcher can see them | Up to 8 images on an offering, stored in the owner's encrypted blob store, each named in the signed record by hash, type, size, sides and thumbnail hash; the node refuses a picture that carries metadata, and a reader shows one only when its bytes match the signed hash | Listing owner adds a photo to a listing; a searcher taps "Show photo" on a search result and sees the pictures on the shop and offering pages | Video; a picture from a seller whose node is offline | **Passed 2026-12-02.** A phone photo with a GPS block is redrawn in the browser before the upload, and the stored bytes hold no metadata; an active listing's photo is read from its owner's node through the buyer's own node; a changed byte is never shown. An `active` listing, and its images, can be read by anyone who has the owner's `shop_address`. A search result loads a photo from the seller's node only when the person taps "Show photo"; that node then learns that this node looked. **Passed 2026-12-06:** the shop page and the offering page draw their pictures, each on a tap |
| A searcher can browse one shop or one exchange with a filter | One shared browse query: a category or categories any-of with sub-categories, typed attribute filters, a price range in one currency (or unpriced), an area (or remote), in-return terms, text, a kind, a relevance/newest/price sort, a page size and a cursor. A page is at most 768 KiB of JSON, ends before the result that would pass the cap, and carries facets, stored 32 KB thumbnails (at an exchange even when the owner's node is offline), and a cursor | A searcher filters a shop or exchange by category, fabric and price, and sees verified results, thumbnails and standing | Browsing many exchanges at once | **Passed 2026-12-05.** `shop.browse` (through `exchange.shop-call`) and `exchange.search` (through `exchange.browse-source`) answer the query; exchanges store validated JPEG thumbnails from `exchange.publish`; `roymctl roym browse` checks every result, thumbnail hash and membership verdict. **Passed 2026-12-06:** the Hub draws a shop page, an offering page, a filter side panel and a results list from that JSON; the Exchanges tab can browse one source with the same panel |
| A listing owner can describe their shop | One signed `storefront` record per person: a name in any script, an about text, a language tag, up to 8 images, up to 16 named collections of the owner's active offerings, up to 8 featured offerings, and `shop_address`; the shop name travels with each publish so an exchange search finds the offering in any script | Listing owner names the shop and adds a section; a searcher finds the offering by the shop name | A shop page for a visitor who has no node; video | **Passed 2026-12-04.** The Hub's "Your shop" panel saves the record; the listing editor links to the owner's own offerings; `shop.resolve` serves the storefront or an active offering by record link; the exchange indexes the verified name, so `bob ke kurte` finds the kurta. **Passed 2026-12-06:** a buyer opens the shop page, sees its sections and featured offerings, and the shop's about text and section names have author translation rows in the panel |
| Two people can talk | 1:1 text with X3DH + Double Ratchet; durable outbox with `pending`/`delivered`/`failed` visible to the user | Searcher messages an offline listing owner; listing owner comes online and sees it | Attachments; voice; video; group chat | **Passed (C5).** Message survives a process restart on both sides and is never shown as delivered while pending |
| A need becomes an offer | Versioned enquiry → quote → agreement records, each signed | Counterparty describes a need, quote author quotes, counterparty accepts | Negotiation history rendering; templates | **Passed (C7).** Accepting a quote produces a signed agreement receipt containing every field listed in [Records](#records-and-what-each-one-proves) |
| A person can find a listing owner through a group | Exchange search by category, area, and filters, returning source and freshness; a hit says whether it can be agreed as listed | Searcher searches, sees results with trust evidence, and taps "Agree as listed" or "Ask" | Ranking; paid placement; free-text intent parsing | **Passed (C6).** Results state their source and age; missing evidence shows as unknown, never as positive. A hit whose terms are complete shows both actions; one that books a slot shows "Ask" alone |
| People are safe from unwanted contact | Block, report, per-sender contact rate limits, listing publication limits | Searcher blocks a listing owner and reports a listing | Automated moderation; appeals workflow | **Passed (C4, C5).** A blocked sender's messages never reach the recipient's inbox; the recipient keeps its transaction records |

### R2 — The transaction vertical (**Passed 2026-09-24**)

| Goal | Required contract | User scenario | Excluded | Acceptance test |
|---|---|---|---|---|
| An agreement becomes scheduled work | Transaction state machine with named writer, permitted transitions, expiry, idempotency key, conflict rule | Counterparty books a slot; a second counterparty tries the same slot | Recurring bookings; multi-part jobs | **Passed (C8).** Two concurrent bookings of one slot produce one confirmation and one named conflict, never two confirmations |
| Payment can be recorded honestly | `payment-acknowledgement` record, separate from settlement; payment instruction bound into the signed agreement | Quote author requests payment, counterparty pays outside Roym, both acknowledge | Settlement verified by a payment provider; escrow; refunds | **Passed (C8).** The UI never labels an acknowledgement as verified payment; the payee shown matches the agreement |
| Completion is recorded | Mutually signed `fulfilment-receipt` | Both sides sign off completed work | Ratings; feedback scores | **Passed (C8).** Neither party can alter a signed receipt; corrections appear as separate records |
| A person can leave with their data | Versioned, integrity-checked export of conversations, agreements, and receipts | Searcher exports everything, imports on a new install | Selective export; redaction | **Passed (C8).** A same-version export/import round-trip passes; import reproduces verification status. **Reworded 2026-08-24** (M06C `D-06C-2`): this read *"Cross-version fixture test passes"*, which G5 going out of scope makes unmeetable — see [G5](#g5--public-contract-versioning). R1's listing row is unaffected and stands as written, since a same-version round-trip that preserves the version field is not cross-version work |
| A person can recover from device loss | Encrypted backup with a tested restore path | Participant loses their machine and restores | Automatic cloud backup | **Passed (C8).** Restore on a clean node passes the durability suite with no acknowledged transaction lost |

### R3 — Cross-installation trust (**Passed 2026-09-29**)

| Goal | Required contract | User scenario | Excluded | Acceptance test |
|---|---|---|---|---|
| A searcher can transact with a listing owner on a different install | Endpoint resolution through the discovery overlay ([ADR-0022](decisions/0022-two-tier-logical-service-discovery.md)) | Searcher on install X hires a listing owner on install Z | Automatic discovery between SynOrgs | Full R1+R2 flow passes end to end with the three parties on three separate installs. **Passed (C9).** One test walks X from Z's exchange address alone, through the registry, to a finished signed booking with Y on a third installation |
| Group membership means something checkable | Signed membership credential with issuer, scope, and expiry; signed revocation list | Searcher checks a listing owner's guild membership | Trade licences; third-party credentials | The searcher's own node verifies signature, issuer, scope, and expiry — never the exchange that served the result. **Passed (C9).** The verdict is computed on the searcher's node from the group's signed evidence. An exchange serving a forged, expired, out-of-scope or wrong-group credential does not win; the searcher keeps its own trusted authorities list, keyed by issuer DID, and a trust add confirms the displayed DID and refuses an issuer already trusted at another address until its old row is removed |
| A group can enforce its rules | Signed, scoped moderation decision with source and timestamp | SynOrg suspends a member | Cross-group propagation; global blocklists | A suspended member vanishes from that exchange's results; already-cached copies show the revocation on next check, and the document does not claim instant removal. **Passed (C9).** A suspended member's listings leave that exchange's search at once; a held copy reads as it did until the searcher checks again, and the Hub says so in the same words on the Memberships screen and beside the group owner's suspend and revoke controls |

### R4 — Private group chat (**Passed 2026-09-30**)

Core, not a stretch. Built last of the core set, because it needs R1's 1:1
messaging underneath it.

| Goal | Required contract | User scenario | Excluded | Acceptance test |
|---|---|---|---|---|
| A group can talk with no central chat server | Gossip DAG: messages spread directly between members, each linking to earlier ones | A member posts; every other member receives it without any server in the path other than registry/relay | Message search; pinned messages | **Passed (C10).** With registry and relay reachable and holding no message, members exchange and order messages directly. (WASM build across installations; both builds in parity, D-C10-17) |
| Every member sees the same order | Total order by `(sender_timestamp, author, id)`, per [ADR-0013](decisions/0013-p2p-messaging-architecture.md) §5 | Two members post at the same moment from skewed clocks | Correcting displayed times | **Passed (C10).** Every member's transcript is byte-identical after sync among members present for those messages, whatever order messages arrived in |
| Only members can read the group | Owner-distributed per-epoch group key; rekey on every join, every removal, and on a schedule (D5) | A member joins, then another is removed | Rejoining and reading the gap; leaderless groups | **Passed (C10).** A joiner cannot read messages from before the join; a removed member cannot read messages after the removal; a scheduled rekey with stable membership still changes the key |
| Membership is visible to the group | Join and removal are ordinary DAG events, ordered by the same rule as messages | The owner adds a member | Approval votes; member-initiated invites | **Passed (C10).** Every member's membership history is identical after sync; no key reaches a party absent from that history |
| An offline member catches up | Members hold and serve the DAG to each other; no external store | A member is offline for a day, then returns | Unbounded history retention | **Passed (C10).** The returning member pulls the gap from any online peer and converges to the same transcript |

### Beyond the first release

Real systems in their own right, sequenced after the core set:

- **Attachments:** images, files, video
- **Multi-device sync:** primary-substrate reconciliation per [ADR-0013](decisions/0013-p2p-messaging-architecture.md) §2
- **Chat polish:** threads, polls, reminders, read receipts, typing indicators, broadcasts

### Not in the first release

- Roym does not process payments, hold money, or run escrow. It opens an
  external payment page and records what both sides say happened.
- No public ratings or scores computed from past work.
- No AI assistant that searches, recommends, or acts for people. Search is by
  category, area, and filters — not free-text intent parsing.
- No automatic discovery between independently run SynOrgs. Groups can record
  peer relationships now; the protocol comes later.
- No automated dispute workflow. A participant can forward complaint details to a
  SynOrg owner by hand.
- No distributed shard index (D1).

---

## Participant journey

This traces who does what, and when. Services and protocols are black boxes
here.

### Phase 1 — Listing owner sets up

```
P1.  Listing owner installs a Syneroym substrate with the Roym SynApp
P2.  Listing owner creates their profile
P3.  Listing owner creates a catalog of services or products
       — the listing is signed, which proves who published it
       — signing does not prove the listing is honest; trust evidence
         comes separately, from membership credentials and receipts
       — an offering states its attribute values (for example fabric and
         size) and up to 32 kinds, each with its own label, amount and values
P4.  Listing owner sets availability (appointment slots or supply schedule)
P5.  Listing owner is live and can be reached by direct link or referral
       — being listed in a SynOrg exchange is optional and comes next
```

### Phase 2 — SynOrg owner sets up a local group

```
S1.  SynOrg Owner installs a Syneroym substrate with the Roym SynApp
S2.  SynOrg Owner creates the SynOrg: name, rules, area, categories,
       support contact, dispute path, exchange policy, retention policy
S3.  SynOrg owner runs the exchange service on their own node
S4.  Listing owner applies to join
S5.  SynOrg Owner reviews the listing owner against group rules
S6.  SynOrg Owner approves and issues a signed membership credential
       — scoped, with an expiry date
S7.  Listing owner chooses to publish listings to that exchange
       — publishing is the listing owner's action, not the SynOrg's
S8.  Listing owner receives SynOrg announcements and updates
```

Everyday work for the SynOrg owner:

```
S9.   Reviews newly published listings for rule compliance
S10.  Shares announcements, guides, and local information
S11.  Contacts a member about a listing that breaks the rules;
        if unresolved, publishes a signed suspension decision
S12.  Receives a complaint forwarded from a conversation, reviews it
        with both sides, and acts under group rules
S13.  Removes a repeat offender: revokes the membership credential and
        publishes the revocation
        — the member disappears from this exchange's results
        — copies already cached elsewhere show the revocation when
          they are next checked; nobody can promise instant removal
```

### Phase 3 — Searcher arrives

```
C1.  Searcher installs Roym and creates a device-bound identity
C2.  Searcher is prompted to back it up, after seeing some value first
C3.  Searcher creates a profile
C4.  Searcher adds one or more SynOrg exchanges to search
```

> **How does a searcher find a SynOrg?** Out of band: word of mouth, a shared
> link, a referral, or a well-known list. Which SynOrg to trust is the
> searcher's own decision.

Finding a listing owner:

```
C5.  Searcher searches by category, area, and filters
C6.  The search goes to each exchange the searcher has added
       — directly, from the searcher's node
       — an exchange is a query target, not a required hub
C7.  Each exchange returns matching listings with their source and age
C8.  Searcher's own node combines and verifies results
       — checks each listing signature
       — checks each membership credential: signature, issuer, scope,
         expiry, revocation
       — missing evidence shows as unknown, never as a positive default
C9.  Searcher sees results, and can see why each one appeared
```

Engaging a listing owner — the listing owner may be on any installation; the flow is the
same:

```
C10.  Searcher starts a conversation from a listing
        — subject to the listing owner's contact rate limits
C11.  Listing owner replies in the same conversation
        — if either side is offline, the message waits in the sender's
          own outbox, or at the receiver's mailbox, and shows as `pending`
          or `deposited` until it is delivered (D4)
C12.  Counterparty sends a structured request: category, description,
        approximate area, preferred window, attachments, data-use notice
        — or agrees as listed: one signed version of the offering, the
          close, refund and dispute texts it shows, and the language read
        — the exact address is disclosed only when it is needed
C13.  Quote author sends a versioned quote card: scope, price, taxes and
        fees, schedule, location, payment method and payee,
        cancellation and refund terms, expiry, dispute path
C14.  Counterparty accepts, rejects, or asks for changes
        — acceptance by both sides produces a signed agreement receipt
        — an `instant` offering accepts the matching quote with no person
          at the screen; any different term shows the quote first. So does
          a quote that does not name the exchange where the counterparty
          found the offering
        — before the counterparty accepts, the Hub says where opinions
          about the deal will be published (see below)
        — a material change produces a new version, not an edit
        — the progress snapshot records how the agreement formed: from a
          quote, as listed with no owner action, or as listed after the
          owner confirmed
```

Booking, payment, completion:

```
C15.  Counterparty books a slot, or places an order
        — the quote author's Transaction service is the single writer and
          decides; a losing concurrent booking gets a named conflict
C16.  Both sides see the same progress card, driven by the transaction
        state machine
C17.  Quote author requests payment (not in the Hub); the payment instruction was already
        fixed in the signed agreement, so the payee cannot be swapped
        in a later chat message
        — in the Hub, quote and accept are presented as "offer" and "agree"
        — each party can settle their given and received commitments through
          the agreement panel (`fulfilment.sign`, `payment.acknowledge`),
          or close all open commitments in one action (`agreement.close`)
C18.  Counterparty pays through the external service or provides agreed goods/services
C19.  Each side records a payment acknowledgement or fulfilment signature with whatever proof they have
        — this proves both sides said the same thing
        — it does not prove the money moved; the UI must say so
C20.  Commitments reach settled state; either party can export financial statements
        grouped by currency, direction, and resource kind (`statement.export`)
C21.  Searcher may recommend the listing owner to a contact, in a private
        conversation
```

### Later: discovery volunteers

Not first-release work. As a network grows, volunteers can run exchange
capacity for a SynOrg instead of the SynOrg running it all itself. The
mechanism for associating a volunteer node with a SynOrg is undesigned, and is
sequenced with the Matching Fabric in M8.

### Interaction map

```
  ┌──────────────────┐   membership credential,   ┌──────────────────┐
  │      SynOrg      │   announcements            │  Listing owner   │
  │                  │◀──────────────────────────▶│                  │
  │  • members       │   owner publishes          │  • catalog       │
  │  • exchange     │   listings by choice       │  • availability  │
  │  • rules         │                            │  • transactions  │
  │  • revocations   │                            │                  │
  └────────┬─────────┘                            └────────▲─────────┘
           │                                               │
           │ search query,                                 │ conversation,
           │ verified results                              │ quote, booking,
           │                                               │ payment, receipt
           │                                               │ (direct, E2E)
           │              ┌──────────────────┐             │
           └─────────────▶│     Searcher     │◀────────────┘
                          │                  │
                          │  • verifies all  │
                          │    evidence      │
                          │    locally       │
                          └──────────────────┘
```

The searcher queries exchanges directly and verifies every result on its own
node. An exchange can be skipped entirely when the searcher already has a link
or a referral.

---

## Records and what each one proves

Each record is signed, versioned, and append-only. Nothing in this list can be
rewritten after the fact; corrections are new records that reference the old
one.

| Record | Signed by | Proves | Does **not** prove |
|---|---|---|---|
| `profile` | The person | Who published this person's card, and the Conversation address they claim | That the person is who they say they are outside this network |
| `intent` | Listing owner or wanter | Who published this offering or want, its terms, and for a want its approximate area and close time. A published want leaves its owner's node for the chosen exchanges until its close time or withdrawal | That the offer is honest or the owner is competent; a stated payee is not agreed terms until an `agreement-receipt` binds it |
| `membership-credential` | SynOrg | This SynOrg approved this listing owner, within a scope, until an expiry date | That the SynOrg vetted them well, or that any other group agrees |
| `revocation` | SynOrg | This SynOrg withdrew a credential at a stated time. A revocation is permanent; a suspension is a `moderation-decision`, and the searcher's check shows either | That every cached copy is gone |
| `enquiry` | Counterparty | What the counterparty asked for | — |
| `quote` | Quote author | The exact terms offered, at a version | — |
| `agreement-receipt` | Both | Both parties accepted these exact terms (signing their digests via selective disclosure), including payee, expiry, cancellation and refund terms, and dispute path. Each party also states which language it read and whether that text was a machine translation | That either side will perform, or that the two parties read the same language |
| `payment-acknowledgement` | Each side, separately | Each party stated what they observed about a payment | **That money moved.** Only a supported payment provider's own attestation could show that, and none is integrated |
| `fulfilment-receipt` | Both | Both parties agreed the work was done | Quality, or that no dispute follows |
| `commitment-failure` | The hold owner (the giver of a seat commitment, or the receiver of an `eep-return`) | This node could not keep the reservation or EEP claim it took for one commitment (`reservation-lost` or `eep-claimed`) | That the signer is at fault, or that the resource was given to anyone in particular |
| `eep` | The issuer's Obligation service | One EEP version with its face value, currency, expiry, holder and transferable flag | That the issuer will perform, or that its offering can cover the face value |
| `reputation-question` | The person who asks | This person asked this contact, in this conversation, about somebody named only by a salted hash, until a stated time | Who the question is about, to a reader who cannot match the hash, or that the two ever had a deal |
| `reputation-answer` | The contact who answers | The contact chose to show one deal, or one opinion, for this question. The deal inside is proved by the receipts of both parties | That the contact showed every deal, or that an exchange published the opinion. Only the contact's own node checks that |
| `shown-deal` | The person who shows it, one of the two parties of the deal | The deal formed, as both receipt halves prove, and the newest progress report says how it went | That the sender showed every deal, or chose a typical one, or that the person who sent the card is the one who signed it |
| `standing-card` | The person it is about | This person stated these numbers about themself at this time | That the numbers are true. The other parties of the deals did not sign them. That the person who sent the card is the one who signed it |
| `eep-acknowledgement` | The holder | The holder saw a named EEP version, decline or acknowledgement at a stated time | That the holder intends to redeem it |
| `eep-demand` | The holder | The holder asked an issuer to redeem a named live version against a named offering version, with a redemption notice | That the issuer will answer or redeem it |
| `eep-decline` | The issuer's Obligation service or the person | The issuer declined a named demand, with a coded reason or an optional person reason | Why the issuer declined beyond what it wrote |
| `eep-split-request` | The holder | The holder asked the issuer to split a live version into 2 to 16 parts that add up to the face value | That the issuer will accept the split |
| `eep-holdings-request` | The holder | The holder asked the issuer to send back the latest live versions held | That the holder owns any other EEP |
| `deal-decline` | The decliner | This party declined this quote or enquiry, or withdrew its own enquiry, at this time | Why it declined; the reason text and code are its own words, not proof |
| `step` | The party the extension's manifest allows | This party recorded this step for this commitment, at this time | That the work happened |
| `moderation-decision` | SynOrg | This group applied this rule to this member at this time | Global truth; another group is free to disagree |
| `bundle-manifest` | The person | This person exported these sections with these content hashes | That the export is complete, or that any section's content is honest |
| `message-origin` | The message author, as a person | The holder of this master DID wrote this text, with these language tags, at this time | That the author is a person the reader knows; that the message was sent to any one chat; or that a later copy was not changed. The reader's own contacts decide the name shown |

**What "Signed by: Both" means** — recorded 2026-09-04 (M06C `D-06C-12`).
Every envelope carries one issuer and one signature. A record signed by both
parties is therefore a **pair of independent attestations** of the same record
type, one from each party, each referencing the same subject record. Neither
half is nested inside the other, and neither carries a condition of its own.
The pair is complete when both halves exist, from the two named parties,
inside their validity windows.

For `payment-acknowledgement` and `fulfilment-receipt` the first release also
treats the half made **against its own issuer's interest** — the payee
confirming receipt, the counterparty confirming completion — as enough to finish
that step on its own, because the matching self-serving half adds nothing a
reader should weigh. The missing half is never invented: this list always
says only what was actually signed.

Two card types are still not in the list above. `payment-request` belongs in
it, as a quote author attestation, but it has no row yet. `agreement-progress`
deliberately does not: it is state written by the quote author's Transaction
service, not a statement by a party, and it is never evidence of anything.

Two rules that follow:

- **Evidence shows the outcome of a deal, not its hidden fields.** Amounts,
  payment details, the description, the window, the location and the terms texts
  belong to the two parties, and nothing shows them to a third person: Roym has
  no grant for this yet. What one party can show is who the two parties are, one
  top-level category, which records were signed, such as a payment
  acknowledgement, and how each commitment ended
  ([ADR-0032](decisions/0032-disclosure-of-deal-evidence.md)). An EEP record is
  different: it is shown whole, with its face value. Trust signals are not pushed
  into one global public store, and search results carry no evidence: a reader
  asks for it about one person.
- **Deleting a message does not delete the other party's record.** A person can
  remove their own local copy and ask the other side to do the same. The
  request travels as a message of the reserved content type
  `application/vnd.roym.deletion-request+json`; a client honours it only for a
  message the requester themselves authored, and whether it honours it at all
  is the other client's choice. The product says so in the UI: *"The local
  copy is removed and a deletion record kept. A request to delete it was sent
  to the other side; whether their client honours it is theirs to decide, and
  this cannot check. This installation's own message store still holds what it
  received."* Agreements and receipts survive that, because both parties signed
  them.

---

## Transaction state

Every transaction is an entity with one named writer: the **Transaction
service on the quote author's substrate**. The counterparty's client sends requests;
the Transaction service decides.

```
  enquiry ──▶ quoted ──▶ accepted ──▶ agreed ──▶ closed
      │          │  │         │           │
      ▼          ▼  ▼         ▼           ▼
  declined   declined expired  not-formed  cancelled
```

- **Writer:** the quote author's Transaction service, always. There is no
  multi-master merge for transactions.
- **Commitments:** each agreed quote binds one or more bilateral commitments
  (`Commitment`). Each commitment progresses from `promised` through
  `payment-requested`, `claimed`, `fulfilled`, `acknowledged`, `ended-unconfirmed`,
  `failed`, or `cancelled`. The deal itself also reports `accepted` and
  `declined` before or instead of `agreed`, as `transaction.thread`'s
  `deal_state` does. The agreement closes once every commitment is final.
- **A quote that names an availability slot reserves it when each giver
  signs.** The giver's node takes the reservation through the `scheduling`
  extension on its own node. The writer confirms its own reservation inside
  its decision; a refused confirm ends that commitment in a
  `commitment-failure` record.
- **Idempotency:** every state-changing request carries an idempotency key.
  A retry after a lost connection reaches the same final state; it never
  creates a second agreement. Content-derived identities ensure a second call
  for the same state change answers with the record already made, never a duplicate.
- **Expiry:** a quote has an explicit expiry. An unaccepted quote expires
  rather than sitting open forever.
- **Cancellation:** permitted states and actors are explicit and are part of
  the agreed terms. Only the quote author cancels, and only while every commitment is
  `promised` or `payment-requested`; a counterparty asks in the
  conversation. The UI shows when cancellation is no longer guaranteed.
- **Tracks end:** each commitment has a track end (the later of its scheduled
  window end plus 30 days, or agreement plus 30 days), holding whatever claim
  exists rather than sitting open forever. An unsettled commitment reaches
  `ended-unconfirmed`.
- **Audit:** transitions are append-only. Corrections never rewrite a
  previously signed fact.

**CRDTs are not used for transactions.** They are appropriate for merging one
person's own device state and chat metadata, and nothing else in Roym.

---

## What is encrypted, and who can see what

"End-to-end encrypted" needs a precise statement, so users are not misled.

| Party | Can read message content? | Can see metadata? |
|---|---|---|
| The two people in a 1:1 conversation | Yes | Yes |
| Group members (current epoch) | Yes, for that epoch | Yes |
| **The group owner** | Yes — they generate and distribute the key (D5) | Yes, plus the full membership history |
| A removed group member | No, from the next epoch onward | Sees nothing new |
| Relay / coordinator node | **No** | Sees that two endpoints exchanged traffic, sizes, and timing |
| Exchange service | **No** — it never carries conversations | Sees search queries and which listings were returned |
| The host operator of a listing owner's substrate | **Yes**, if the listing owner does not run their own machine. A compromised host can read plaintext in use | Everything on that node |
| Backup destination | No, if backups are encrypted before they leave | Sizes and timing |
| The device itself | Yes | Yes |

Three consequences to state plainly in the product:

1. **A managed-guild listing owner trusts its host.** If a SynOrg hosts a listing owner's
   substrate, that operator can read that listing owner's conversations. This must be
   disclosed before the listing owner chooses the managed path.
2. **Transport encryption is not end-to-end privacy.** Relay and coordinator
   links are encrypted, but that is a separate, weaker thing, and the UI must
   never present it as message privacy.
3. **A group owner can read their group.** They hold the key they distribute.
   This is the same power a group admin has in any common chat app, with one
   difference worth naming: the owner is also the key distributor. Membership
   changes are visible DAG events precisely so the owner cannot add a reader
   without the group seeing it. The group's UI should say who the owner is.
4. **A `signed` message gives up deniability, on purpose.** Its origin is
   signed as the author: by the `conversation` service key, with the person's
   delegation certificate, so it names the person's master DID. It travels in
   the body, so any member can show that record to anyone, even if their
   client hides the forward action. The origin proves who wrote the text and
   when. It does not prove who received it, and it does not cover a copy that
   someone changed. A `not-forwardable` message carries no origin and keeps
   today's deniability. The sender chooses per message; there is no group
   rule.

**Recovering from a compromise.** If a member's device is compromised, the owner
rekeys and the attacker loses access from the next epoch. That recovery depends
on somebody *noticing*. Scheduled rekeying is what covers the case nobody
notices: it bounds how long stolen key material stays useful, instead of leaving
it useful forever.

**Where signing happens:** in the substrate, using a key delegated from the
person's Master DID (D7). The HTML UI does not hold a signing key. This means
the substrate signs whatever an authenticated local client asks it to sign —
which is exactly why the gateway needs to authenticate that client (G3).

---

## Safety and operations

These are requirements, not polish, and they are in R1.

- **Block:** a blocked sender's messages never reach the recipient's inbox.
  Blocking does not delete the recipient's transaction records with that party.
- **Report:** a person can report impersonation, fraud, harassment, unsafe
  service, or illegal content to the relevant SynOrg. A report has a status.
  An unverified allegation is never published as fact.
- **Contact rate limits:** unsolicited first contact is rate-limited per
  sender and controllable by the recipient.
- **Publication limits:** a listing owner cannot flood an exchange with listings.
- **Policy disclosure:** a SynOrg's rules, retention policy, dispute path, and
  support contact are visible before a listing owner joins or a searcher searches
  through it.
- **Retention and deletion:** every durable record has a stated owner, retention
  policy, and deletion or tombstone behaviour. Export and account deletion are
  separate actions. The product does not promise deletion it cannot enforce.
  Delete and drop remove the readable body on this machine, and a group's
  encrypted log entry and key remain. Search index data is also removed on delete.
  `profile.policy` states this in plain words.
- **Backup and recovery:** encrypted backup with a restore path that is tested
  on a clean node before release.
- **One person per installation, and that person deploys it.** For the first
  release a Roym installation belongs to exactly one person: the DID that
  deployed it. The substrate derives each service's signing key under that
  DID, so only its master key can authorise records to be signed as the
  person. A hosted arrangement where a SynOrg runs a listing owner's substrate is
  therefore out of scope for the first release.

---

## Technical design

Written for engineers who know web, distributed systems, and security, but not
Syneroym.

### Terms

- **Syneroym node / substrate:** one running Syneroym installation.
- **Service:** an independently run part of an application with its own API.
- **SynApp:** an application definition grouping several services. It is the
  deployment and management unit. Roym is one SynApp.
- **Capability token:** a signed, limited permission — who may do what, on
  which resource. It can be passed on with fewer permissions, never more. In
  Syneroym these use the UCAN format ([ADR-0015](decisions/0015-ucan-capability-model.md)).
- **Gossip DAG:** a graph of group messages shared directly between members.
  Each message links to earlier ones, which lets clients order late-arriving
  messages the same way.
- **CRDT:** a data structure that merges compatible changes from several
  devices without a central lock. Used only for one person's own device state.

### Service boundaries and permissions

- Roym both offers and consumes services. It exposes its APIs to other SynApps
  and calls other apps through their APIs.
- Roym calls services two ways, and the difference matters for what has to be
  built. A **declared dependency** (`Bind`) is fixed at deploy time and resolved
  against Roym's own app instance — right for Roym's own services calling each
  other. A **direct service call** names a DID at runtime — the only shape that
  fits an exchange the *user* chose after deployment, since a deploy-time
  binding cannot express "the exchanges this person added last week".
- Roym therefore needs no cross-app `Bind`. Its own services are one app
  instance, and everything outside it is user-chosen at runtime. What it does
  need is for a remote service to be *resolvable* by a caller its operator never
  met — see [gap G4](#g4--declared-service-visibility).
- Every call carries the caller's identity and a capability token. The
  receiving service checks both ([ADR-0016](decisions/0016-native-dispatch-identity-threading.md)).
- A plugin gets a token for one conversation or one action. It cannot read
  unrelated conversations.

### Messaging

- **1:1:** X3DH plus Double Ratchet, through `vodozemac` (`D-B4-7`).
- **Group:** one symmetric group key per epoch, generated by the group owner and
  sent to each member over the 1:1 channel above. Messages spread as a Gossip
  DAG between members. Relays forward but cannot read (D5).
- **Rekey:** the owner generates a new group key on every join, on every
  removal, and on a schedule. Scheduled rekeying is what bounds the damage from
  a compromise nobody noticed — without it, a stolen key stays useful forever.
- **Membership changes are DAG events.** Adding or removing a member is an
  ordinary entry in the group's DAG, so every member sees it. The owner cannot
  add a reader silently.
- **Keying is one module behind one interface.** Nothing in the DAG, the
  ordering rule, the history sync, or the storage depends on which key
  agreement is in use, so this can be replaced without touching them (D5).
- **Ordering:** each message carries a signed timestamp from its own sender,
  taken at face value. The sequence is sorted by `(sender_timestamp, sender_did)`.
  Every peer sorts the same immutable values, so ordering is identical
  everywhere. Clock skew can make the *displayed* time wrong; it can never make
  two peers disagree about order ([ADR-0013](decisions/0013-p2p-messaging-architecture.md) §5).
- **Delivery:** before sending, Roym writes the message to a durable local
  outbox. If no substrate of the recipient is reachable, it retries. When the
  recipient names a mailbox, the message can also wait there (D4,
  [ADR-0026](decisions/0026-receiver-chosen-mailbox.md)), and the two sides do
  not need to be online together; it shows as `deposited`. Without a mailbox
  there is no third-party buffer. The consequence is honest and must be shown:
  if the two sides never overlap online, the message is not delivered, and it
  stays `pending`.
- **Ephemeral signals:** typing indicators and read receipts use the
  `syneroym:messaging` publish/subscribe channel. They are best-effort and are
  never part of durable delivery.

**Forwarding a message.** Every message the Hub sends carries a **forward mode**
in its body: `signed` or `not-forwardable`. A `signed` message also carries a
`message-origin` record, signed as the author: by the `conversation` service
key, with the person's delegation certificate, so it names the person's master
DID. It names the author, the send time and a hash of the text, not the text
itself. Any node can check it without any key material. A `not-forwardable`
message carries no origin. A message from another client with no mode is
treated as `not-forwardable`.

A person sets a default mode. The composer shows the mode in use and lets the
person change it for one message; the default stays. In a group, a `signed`
message is held by every member with its origin, so the composer says that any
member can show it to anyone.

A forward copies the checked text, its origin and its mode, and adds one to the
forward count. The forwarder's own message signature covers the whole forward,
so the receiver knows who passed it on. The forward itself signs nothing, so a
person with no signing certificate can forward. A forward of a message the
person wrote says "First written by you". A message whose origin does not check
is shown as the sender's own words, with a note; its author is never named.
Deleting a message removes the local copy and asks the other side to do the
same. It cannot take back an origin or a copy that someone already forwarded.

**Forwarding a signed record.** An offering, a profile or a quote can be
forwarded as itself, in a message of its own content type. The Hub offers
this for an offering and a profile. It has no forward action on a quote card,
because a quote names both people of a deal. A node still accepts a forwarded
quote and shows it. The record is never sent as a deal card, so the receiver's
transaction service never files it as a deal. It keeps the signature of its
author and checks as it does today: the client asks the service that owns the
record (`intent.verify`, `profile.verify-envelope`, or `quote.verify`) and
draws the record only when that answer says it checks. A forwarded quote
carries no disclosures. The receiver sees both people of the deal, the
currency, the expiry and each commitment's identity, but no scope, no
description and no value; the Hub says so on the record. A record forward
ignores the sender's forward mode, because the record is already signed by its
author.

**Message deletion.** Deleting writes a durable deletion record (the row stays,
its body is dropped) and removes the local copy. It does **not** revoke a key:
in a group, every member already holds the epoch key and may already hold the
ciphertext. A key cannot be taken back. The request to the other side travels
as a message of the reserved content type
`application/vnd.roym.deletion-request+json`, and a client honours it only for
a message the requester themselves authored in that conversation. Whether it
honours it at all is that client's choice. The Hub says exactly this before it
acts: *"The local copy is removed and a deletion record kept. A request to
delete it was sent to the other side; whether their client honours it is theirs
to decide, and this cannot check. This installation's own message store still
holds what it received."* The product must not imply cryptographic erasure.

### Cards

A card in a conversation is versioned, typed JSON. The client uses the type and
version to render a quote, booking, or progress view. A client that meets an
unknown card type renders it safely and never executes sender-supplied code.

**Settled 2026-08-24** (M06C `D-06C-3`), because the producer (the Transaction
service) and the participant (the Hub) are built in different slices, and a rule
decided inside either one gets decided twice, differently.

The first release has **seventeen card types**, and no others:

| Type | Signed by | Appears at |
|---|---|---|
| `enquiry` | Counterparty | C12 — the counterparty describes a need |
| `quote` | Quote author | C13 — the quote author's exact terms |
| `agreement-receipt` | Both | C14 — both sides accepted those terms |
| `agreement-progress` | Quote author's Transaction service | C16 — the shared progress view, driven by the state machine |
| `payment-request` | Quote author | C17 — payee comes from the signed agreement, never from a later message |
| `payment-acknowledgement` | Each side, separately | C19 — what each party observed |
| `fulfilment-receipt` | Both | C20 — both agreed the work was done |
| `deal-decline` | Decliner | Counterparty declines a quote or withdraws its own enquiry; quote author declines an enquiry |
| `step` | The party the extension's manifest allows | One work step of an extension for one commitment of a formed agreement, for example that the giver started the work |
| `commitment-failure` | The hold owner (giver for a seat, receiver for an `eep-return`) | The hold owner's node could not keep the reservation or claim it took for that commitment, so that part of the deal cannot go ahead. The writer marks the commitment failed and cancels the open ones |
| `eep` | The issuer's Obligation service | One earnest effort promise version, sent in the conversation of the agreement that made it: the standard sentence, the face value, the expiry, the version and the cause |
| `reputation-question` | The person who asks | A question to one contact about another person, in their direct chat. It names that person only by a salted hash |
| `reputation-answer` | The contact who answers | One part of an answer, in the same chat: one deal, or one opinion, that the contact chose to show. The thread shows only which part it is |
| `shown-deal` | The person who shows it | One formed deal of the sender, in a direct chat. The receiver reads it in the view of that person; the card says nothing about the deal |
| `standing-card` | The person it is about | Numbers about the sender's own deals, stated by the sender |
| `eep-endorsement` | The old holder | This holder states that one EEP version is now held by another person for an agreement and commitment, with an end time and the refusals of earlier endorsements. Only the issuer changes the holder, by a reissue |
| `eep-reissue-refusal` | The EEP issuer | The issuer will not reissue this version for this endorsement, with one allowed reason and, for `double-spend` or `eep-claimed`, the endorsement or version that answered it |

### Where opinions about a deal go

A deal can name one exchange as its home exchange. Evidence records and
opinions about the deal go there, and the owner of that exchange can remove
them. So
before the counterparty accepts, the Hub says this on the quote card, on a bid
and on the "Agree as listed" panel:

- the exchange where opinions will be published, and who runs it. Until the
  exchange answers, the Hub shows its short address and says that it is
  checking. When the Hub cannot reach the exchange, it says that it could not
  check who runs it;
- that nothing can be published, when the deal names no exchange;
- that this is not the exchange where the person found the offering, when that
  is so;
- a warning, when the other person in the deal runs the exchange.

The notice never stops the person from accepting. The Hub keeps the exchange
where a person found an offering from the search result, through the shop, to
the enquiry and the "Agree as listed" panel. On that panel it is the exchange
that the deal will name.

### Publishing how a deal ended

A party of a formed deal opens **Publish the outcome** on the deal. The part is
closed until then, so a thread with many deals asks no exchange. A deal that
names no exchange says that nothing can be published.

- **Publish.** The form says what becomes public: both people, what each agreed
  to give, what was signed about it and the progress report. For a deal with an
  EEP it also says that the amount and the holder of the promise become public.
  For any other deal it says that no price is shown. It warns when the other
  person runs the exchange. The person can tick what they did not receive.
  Publishing again replaces the whole record, and starts with the ticks of the
  record that is public now.
- **Answer.** The person the record is about can add a text of at most 2 000
  bytes, in a language they choose. They can replace it, and cannot take it back.
  The form says that signed records of the deal go with the text, and gives the
  same line about an EEP.
- **Take back.** The writer says why: settled another way, forgiven, or the
  complaint is withdrawn. The record stays visible with that label.
- **Where it stands.** Each send shows as waiting, published or not published,
  with the reason, and says whether an earlier version is still public. A send
  takes some minutes; **Check again** reads the state.
- **Read.** The part shows the record of each party for this deal, and on
  request every record and published opinion that the exchange holds about the
  other party. A line says who signed what. A record that this node did not
  check says so. The person can put disputed records first, and low ratings
  first.

The words of a record name the signer of each fact. Where no signed record shows
a state, the Hub says that it is the writer's report, with its date.

### Writing an opinion about a deal

The same part of the deal has the opinions. A person gives a text and, if they
want, a rating: Bad, Fair, Good, or no rating.

- **Before sending,** the form says who will read the opinion and when, and asks
  the person not to show it in a chat before it is published. It warns when the
  other person runs the exchange, or when that could not be checked.
- **Kept closed.** Until both people wrote, or the time of the one who did not
  write ended, the exchange shows the opinion to nobody. The Hub says so. The
  owner of the exchange can still read it in their own store. When the owner is
  the other person in the deal, the form says that they can read the opinion
  before they write theirs.
- **The other person wrote.** The deal says by when this person can still write,
  and warns when less than two days are left. A closed deal shows one line
  about it.
- **Open to both.** Each person reads the other's opinion, answers it, and can
  change their own or take it back. A rating can be raised and not lowered. The
  Hub says from when everyone can read the opinions.
- **Before a change or a take-back,** the Hub asks the exchange again who can
  read the opinion, and then says what the change or the take-back does.
- **Gone.** When the exchange does not have the opinion any more, the Hub says
  so and offers no change.
- **Published.** Anyone can read them. A changed opinion shows the first version
  too.
- **A deal that names no exchange** keeps the opinion on the writer's node. The
  writer can change it or delete it. Nobody else sees it, unless the writer
  shows it to a contact who asks about the other person.

A form that the person is typing in stays open when the thread is drawn again.
When a new read means that an opinion form can send nothing any more, the form
keeps the text, says why, and has no send button.

### What is known about a person

At each place where a person meets another, the Hub has **What is known about
this person**: on a quote, an "Agree as listed" panel, a bid, an offering page, a
contact, an enquiry, a want, a shown card and a formed deal. The view names the
person at its top. A shown card names its signer. The card and the view opened
from it say that the Hub cannot check that the sender is this person. When the
chat has an enquiry or a quote from the other side with another signer, also one
that arrived after the card, they say instead that another person signed this
card. The view has
three columns, and opinions stand below them:

- **What they show:** the standing card and the deals that the person sent to the
  reader. They are labelled "stated by the participant" and "chosen by the
  participant".
- **Your contacts:** what the reader's contacts showed, and the button to ask
  them.
- **Published:** one part for each exchange that the reader uses, at most four.
  The view says that each exchange can see that the reader looked up this person,
  and that their friend exchanges can see that somebody did. Each of them also
  asks its friend exchanges. Under its records stands one box for each friend,
  "Through its friend", with the friend's own count, records and opinions. The
  box says that they were not checked for a closed group. A friend that did not
  answer has no count. When something of a friend was cut, not checked or did
  not arrive, **Read there** reads that friend directly, and that friend then
  learns who is asking.

No number covers more than one source. Above the columns the view can warn: that
nobody whom the reader trusts stands behind what was read, and that many deals
were made with one person on one day. At an exchange it can say that the people
who wrote about the person mostly trade with each other. Each deal says how it
was made. None of these is a score.

### Showing your own record

In a chat with one person, **Show my record** sends one formed deal or a card of
numbers. Before it sends, the Hub says: "They will see who you made this deal
with, the day, the category and how each part ended. Their Hub shows this for up
to 90 days, and they can keep a copy. Deleting the message does not take it
back."

### Asking your contacts about a person

The view of a person has a column for the reader's contacts.

- **Asking.** The person ticks up to 20 contacts and presses Ask. Each contact
  gets its own question in the direct chat. Before that the Hub says: "Each
  contact sees that you asked. The question does not name the person, but
  somebody with changed software can guess the name."
- **No answer.** The Hub says "No answer yet. This says nothing about the
  person.", and after 3 days "No answer. This says nothing about the person."
  It looks the same when the contact has no deal, switched answers off, chose to
  send nothing, or does not have the asker in their own contacts.
- **The contact.** When the contact's own node finds a deal with that person, a
  notice at the top of **Messages** says who asks and about whom. Nothing is
  sent by itself. The contact chooses deals, and their own opinions, or sends
  nothing. Before sending, the form says what the asker will see and that they
  can keep it and show it to others. A card that was sent cannot be taken back.
- **What a contact can show.** A deal of their own with that person, with no
  price and no description. Their own opinion, when the home exchange has
  published it or the deal has no exchange. Never records or opinions of other
  people.
- **The answer.** Under the question, the asker sees "From your contact ..."
  with each deal and opinion, and how many contacts answered. The asker's node
  checks each record first. There is no score.
- **Turning it off.** In **Safety**, one setting says whether to offer an answer
  when a contact asks.

**Weak points.** The question hides the name only from a normal program. A
contact who changed their software can guess it. A contact learns that the
person asked, even when the contact does not answer. After a restore from a
backup, the answers that were read before cannot be shown again.

### Earnest effort promises in the Hub

- **The quote form and card limit notice.** When an offering accepts EEPs from its buyers, or a want offers to pay with EEPs, the form offers an extra line "EEP from the buyer" with a face value (the declared value), a life in months (12 by default) and a "transferable" box (ticked by default). When this node holds a live transferable EEP in the quote's currency, the form also offers "Give an EEP I hold" (`eep-transfer`), which names the whole version, its issuer and its face value; the form says who gives first when an EEP is paid with money. The receiving quote card shows the version, the issuer, the standard sentence, whether the signature and keys were checked, the warnings (issuer with no mailbox, no home exchange, expiry soon, revocation not good, earlier refusal, issuer not a contact), a "Check again" button while unchecked, and **What is known about the issuer**. When either side holds a live EEP from the other person in the quote's currency, the form also offers "EEP back" (`eep-return`) with that EEP's face value; if the lines this node gives cost less than a returned EEP from the other person, it offers one tap to add a change EEP for the difference. The quote card shows the life and "not transferable" when the box was cleared, and the receiving node shows "offering rule not checked". For an `eep-issue` whose receiver is this node, the quote card also shows what holding limit would result (netting any `eep-return` in the same quote), warns if it goes over, and lets the holder set or change that limit without blocking acceptance.
- **The card.** An `eep` card shows the standard earnest-effort sentence of record version 1, the face value and currency, the expiry, the version and the cause ("issued in this deal", "returned to the issuer", "given back to you", "closed by a split", or "made by a split"). A version this Hub cannot read shows "unknown EEP version" and no sentence.
- **The wallet and statement.** A Wallet tab lists "EEPs I hold" and "EEPs I issued", plus the issuer's stated outstanding totals per currency ("Promises outstanding, stated by you") and per-issuer holding limits (add, change, remove). Each row shows the sentence, the face value, the expiry, the state (`live`, `claimed` when in an open redemption, `expired`, `closed`), the cause ("returned in a deal", "given back to you", "given back", "closed by a split" or "made by a split"), "not transferable" when it applies, and "revocation not checked" for a status other than `good`. A promise the issuer signed twice at one version shows "two versions of this promise exist". Opening one EEP checks its revocation again and shows a revocation with its reason. A held EEP whose issuer has no mailbox shows a warning: a demand reaches that issuer only while both people are online, and others cannot check when the EEP was acknowledged. A held EEP also carries the hint "To redeem, open one of this issuer's offerings", and a live one offers "Ask to split": a form with one amount per part, starting at two equal parts, that refuses parts which do not add up to the face value. The wallet offers "Ask for my promises again", one choice per issuer it holds a promise from, so a person whose node lost promises can have the latest live versions sent again. A live transferable promise also offers "Give to someone", which opens the chat to choose whom to pass it to; the quote form then carries the `eep-transfer` line. The wallet lists "My requests" (the demands this node sent, with the offering, the face value, the state, the answer date, the no-answer level after the notice, the decline reason or code, the no-mailbox warning and a proof check) and "Requests to answer" (the demands this node received, with "Answer with a quote" and "Decline"). An offering page shows "Redeem with this issuer's promise" when the node holds a live promise from the offering's owner. Its form picks the promise, an optional kind and a note. A quote card says when it answers a request and shows the list-price check before the person accepts. It also shows one line about the exchange: that the quote names the same exchange as the deal in which the person got the promise, or a warning when it names another or none, or that the node cannot check because it does not hold that deal. It warns too when the quote's category is not the category of the offering the person asked for. The Statement tab lists the promises outstanding at the start and at the end of the period and the EEP events of the period.

Each renders through a **fixed template chosen by `(type, version)`**. The Hub
ships fifteen templates plus one fallback; it is not a general interpreter.
For quotes and settlement cards, the card wrapper carries RFC 9901 `disclosures`
that reveal concealed fields to the filing node. The card row stores and draws
the verified plain form. One `payment-request` and one `payment-acknowledgement`
belong to each `currency` commitment.

"Renders it safely and never executes sender-supplied code" means, precisely:

- No sender-supplied HTML, script, style, or markup is inserted into the page.
  Card values are text to be displayed, never markup to be parsed.
- No URL a card carries is fetched, prefetched, resolved, or navigated to
  automatically. The one payment link is shown in full and followed only on an
  explicit human click.
- An unknown type — or a known type at an unknown version — renders as a
  neutral block naming the type and saying this client does not understand it.
  Never as an empty card, and never as a guess at what it might have meant.

### Interactive widgets

A conversation may contain interactive widgets such as single-choice polls (`poll@1`) or generic declarative widgets. Widgets and answers travel as chat messages with content types `application/vnd.roym.widget+json` and `application/vnd.roym.widget-answer+json`, not as deal cards or signed records:

- **Polls:** The Hub provides a poll composer to create single-choice polls with 2 to 12 options. In 1:1 and group threads, the poll card renders the prompt, choices, aggregated vote counts, and the viewer's own choice. Tapping a different choice records an updated vote via `widget.answer`.
- **Generic widgets:** Non-poll widgets render through a generic card layout displaying declared fields and recent answers with translation hook points for free text.
- **Answer aggregation:** The latest valid answer per author counts toward vote totals. Individual answer messages are summarized in the parent widget card and hidden from the thread list.

### Search

For the first release (D1):

- The exchange service holds the listings its members published to it, and
  answers queries by category, area, and filters.
- A searcher's node queries each exchange it has been given, in parallel,
  and merges the answers.
- **Friend exchanges.** An exchange owner may name up to 4 friend exchanges.
  A search and a read of evidence about a person can be passed on to them, one
  hop, never further. A friend's
  results come after the exchange's own results, and each names both
  exchanges. A friend that does not answer in time is named. A published want
  that asks to be told of new offerings also goes to each friend, and a match
  from a friend notifies the wanter after their exchange has checked it.
- Text search works in every script and across scripts. A word in Latin
  letters finds the same word written in Devanagari or Tamil, and common
  Latin spellings meet. Every word of the query must match. Chat search and
  the contact list search work the same way.
- Results carry their source and their age. The searcher's node verifies every
  signature, credential, expiry, and revocation before showing anything as
  trusted evidence.
- **Finding is separate from trusting.** The exchange helps find candidates.
  It never declares them trustworthy, and the searcher's node never takes the
  exchange's word for a verification result.
- **Trusted authorities are the person's own list.** A searcher keeps a list
  of membership authorities they trust, apart from the list of exchanges. A
  result's membership label is the trusted authority's verdict when one
  vouches for it, `unknown-authority` when only an untrusted authority does,
  and `no-credential` when none does. Neither last label is ever positive.
  A source has no pinned issuer.
- **One browse query and one panel.** The person searches across their
  exchanges with a text box and one category; the merged page has no facets,
  no sort across sources and no next page. Browsing one exchange on its own
  keeps the full filter panel with facets, sort and paging. The shared query
  adds `include_unpriced`, `include_remote`, `in_return` and `categories`
  (1 to 8 any-of), applied in SQL and in the evaluator at the shop, the
  exchange and the client check. The filter panel gains **What I can give**
  (money, EEPs, goods categories) and **Include offerings without a price**.
- **Relevance and For you.** A text search at an exchange orders by text
  score, distance and freshness; scores from different exchanges are never
  compared. The Exchanges search has a sort menu: **For you** (default),
  **Relevance** and **Newest**. **For you** orders only the merged page on the
  person's own node with contacts, past counterparties, language and distance.
  A cut relevance search says more results exist and to narrow the search; a
  source answering `rate-limited` shows that the exchange is busy. An
  exchange counts every verified wire call from one caller in a slot of 600
  an hour.
- **Find offerings.** On a want, **Find offerings** shows a notice that the
  search sends the want's category, area, budget and gives to every exchange
  the person uses, then shows fitting offerings (with "Remote" for a remote
  match) and the cut message when more exist. The want editor has the
  required-attribute picker and can state money, EEPs and goods or service
  together.
- **Matches and notifications.** A want asks to be told about new offerings
  (ticked by default) and an offering asks to be told about matching wants
  (unticked by default). After a want is published the Hub shows **First
  matches** from the exchanges it was published to. When an exchange later
  matches an offering or want it queues a notification to the person's
  `inbox` service, directly or through the person's mailbox, at most 20 a day
  from one exchange and 50 for one version. The **Matches** tab shows the
  unseen count, each match with its role, own and matched titles, price or
  budget and exchange label, and offers Open, Mark seen, Stop matches for this
  and Turn matches back on; it hides matches for a withdrawn or past-close
  want. A repeated notification has no new effect.

The M8 Matching Fabric replaces the "which exchanges do I ask" step with
deterministic placement and shard lookup. It does not change the verification
rule above, which is why building the exchange first does not create rework.

### Wants and bids

A person who needs something writes a **want** on the **Wants** tab: a title, a
summary, a description, 1 to 8 categories, optional required attributes, an approximate area (a named place,
or a circle of at least 1 km), a time window, a close time, what they give in
return (money, EEPs, or goods or service, more than one allowed) and an optional budget. The row's **Find offerings** action searches every exchange source for offerings that fit the want. The editor warns not to type a street address.
The person publishes the want to ticked exchange sources, and the row shows
each publication, whether it was withdrawn, and a stopped withdrawal after five
tries. Closing a want asks for confirmation once, then shows how many bids still
have to be answered.

The **Exchanges** tab has an **Offerings / Wants** switch. A want hit shows its
fields through the want display hook point, its source and its issuer, and a
**Bid** button opens the quote form with the want's title and source exchange.
The bid list for one want shows each bid (one row per deal, the latest version)
with the commitments, totals, difference, state and notices; the wanter can
accept, decline or open the chat to ask for changes. A declined bid, including
one declined automatically when the want is closed or unknown, shows its coded
sentence in the chat. A quote card that answers a want says "Your bid on a want"
to the bidder and "Answers your want: <title>" to the wanter, and shows the
`home_exchange` notice when the named exchange is not one the want was published
to. A bid whose category is not the category of the want says so.

### Languages

*Reader: developers and the project owner.*

- The Hub speaks English and Hindi. The person picks the language in the
  session bar, and the choice stays on that device. It is not signed and no
  other node sees it. Dates, numbers and money follow the Hub language.
- Categories, units and payment methods are codes. Each reader sees the label
  of a code in their own language. A code that has no label in that language
  shows its English label, and a code outside the base taxonomy shows as the
  code. So two people who speak different languages search with the same code
  and get the same results.
- Each signed record with free text (`profile`, `intent`, `enquiry`,
  `quote`) says the language of its text. The author may add up to 4 signed
  translations. The Hub shows the version that best matches the reader and
  always lets the reader open the original. The original is what binds.
- A chat message may name up to 3 languages, main language first.
- There is no translation engine yet. The substrate has the interface for
  one ([ADR-0029](decisions/0029-machine-translation-host-interface.md)),
  and it answers "unavailable". So the Hub shows no translate action.

### Data ownership and recovery

- Each installation keeps its conversations, contacts, listings, and
  transactions in its own encrypted SQLite databases.
- A person's identity is separate from a node's network identity. Replacing a
  node does not change who signed a message.
- Important state changes are recorded so an interrupted update recovers after
  a crash. Durable outboxes keep retrying after a network outage.
- Roym must never write unencrypted user data to the filesystem. Keys stay
  separate from the files they protect.

---

## Substrate work required

These do not exist today. Implementation planning must schedule them before,
or alongside, the Roym services themselves.

> **Scheduled 2026-08-18.** All four are
> [M06B](planning/milestones/M06B-roym-substrate-foundations/task.md), which
> exists to close exactly this section. Owners:
>
> | Gap | Slice |
> |---|---|
> | G1 — durable messaging host interface | **B4** (interface + 1:1 delivery), **B5** (group DAG, ordering, group key) |
> | G2 — guest-reachable outbox | **B4** — folded into G1's interface rather than given its own, per this section's own reasoning (M06B `D-06B-2`) |
> | G3 — person identity at the client gateway | **B1** |
> | G4 — declared service visibility | **B2**, both layers: publication ([ADR-0018](decisions/0018-service-record-visibility.md), Accepted 2026-08-18) and resolution ([ADR-0022](decisions/0022-two-tier-logical-service-discovery.md) §5). The resolution half was previously M05C S4; it moved (M06B `D-06B-4`) |
>
> M06B adds a fifth item this section does not number: the **dual-build shim**
> that D2 and D3 require, as slice **B3**. It ships before B4 so the largest new
> interface is designed against both builds from the start.

### G1 — A durable messaging host interface

`syneroym:messaging` today is `publish` / `subscribe` / `unsubscribe` plus raw
stream registration. It cannot carry chat, and
[ADR-0013](decisions/0013-p2p-messaging-architecture.md) §6 says by name that
durable message content must never depend on it.

Needed: a host interface for conversations, direct delivery, delivery state,
history, and group key handling — plus the Layer 3 machinery underneath it
(direct exchange, DAG sync, group key distribution). **This is the largest single item
in M6.** Under D2 and D3 there is no way around it: the native build cannot
skip the interface and call internal crates.

### G2 — A guest-reachable outbox

The durable queue and dead-letter queue exist as a Rust library
(`crates/async_queue`, per [ADR-0023](decisions/0023-durable-async-primitives.md))
with no WIT surface. Roym needs `pending` / `delivered` / `failed` state and
retry from both builds. Either give the queue a host interface, or fold outbox
state into G1's interface — G1 is the better home, since message delivery state
is what users actually see.

### G3 — Person identity at the client gateway

The gateway binds `127.0.0.1` by default (remote access is a setting the node
owner turns on, ADR-0028) and presents the **node's** identity as the
caller ([gateway.rs:36](../crates/client_gateway/src/gateway.rs#L36)). It does
not authenticate the HTTP client. So today any local process could ask the
substrate to sign as the user, and the substrate cannot tell which person is
asking on a shared node.

Needed: a local session model that binds an authenticated client to a person's
identity, so D7's delegated signing is safe.

**Closed by M06B slice B1 (2026-08-18), mechanism reshaped 2026-08-27.** B1
bound a client to a person with a gateway-owned session that minted a
delegation onto the route preamble.
[ADR-0024](decisions/0024-client-gateway-identity-and-auth-service.md) keeps
what this gap asked for and changes how: a node **auth service** is the
identity provider, and the session is a short-lived signed token each service
verifies. Built in M06C slice C1.1. **No scope change to this spec** — the
login mechanism is a *how*, and D6's client contract, D7's delegated signing,
and D8's same-machine assumption all stand as written.

### G4 — Declared service visibility

Two separate visibility gaps sit at two layers, and Roym needs both.

**Can a caller resolve this service at all?** Today, no — not across
installations. The client gateway warns at startup that without a
pre-installed `resolve_ucan` token, app-scoped hostnames "will be refused by any
supervisor they reach"; with only the same-node gate they resolve "only for apps
supervised by this node"
([gateway.rs](../crates/client_gateway/src/gateway.rs#L128)). So a searcher
reaching a listing owner's Roym app, or querying a SynOrg's exchange on another
node, is cleanly refused unless an operator installed a token in advance. The
fix is [ADR-0022](decisions/0022-two-tier-logical-service-discovery.md) §5's
per-logical-service "open to all" declaration. **Rescheduled 2026-08-18** from
M05C slice S4 to **M06B slice B2**, so that one slice owns both layers of this
question; S4 keeps cross-app `Bind` only. **This blocks R1's exchange search
and all of R3.**

**Does this service's record get published?** [ADR-0018](decisions/0018-service-record-visibility.md),
**Accepted 2026-08-18**. It records that publication is a side effect of whether
a certificate flag was passed, so "deployed but deliberately private" and
"undiscoverable by accident" are the same state from outside. Roym needs this
for a listing owner being live but unlisted (P5) and for publishing to a chosen
exchange (S7). Its three-valued `visibility` enum already exists on both sides
of the WIT boundary — M06A slice A1 defined it for asset readability, a
different question — so **B2 owes the `service-config` field and the
publication path that honours it**, not the enum.

These are adjacent but not the same: one governs *resolution by a caller*, the
other *publication of a record*. Whether they should stay two mechanisms or
become one is a question for the implementation plan, not for this document.

> **A note on M05C S4's gate.** S4 is gated on "a first real cross-app
> dependency exists". Roym does not supply one — its own services share an app
> instance, and everything outside is addressed by DID at runtime. So S4's
> *visibility* half now has a consumer and is M6-blocking, while its *cross-app
> `Bind`* half still has none. The two should be split rather than shipped
> together on a gate only one of them clears.

### G5 — Public contract versioning

Publications, search results, credentials, revocations, conversations,
agreements, receipts, and export bundles all cross installation boundaries and
all need explicit schema versions with cross-version fixtures, per the
Interoperability and Portability baselines.

> **Out of scope for the first release, deliberately. Scheduled 2026-08-24**
> (M06C `D-06C-1`).
>
> **What is deferred:** cross-installation schema *versioning* as a discipline
> — migration paths, compatibility shims, and cross-version fixtures. The
> product is pre-release. There is no installed base to stay compatible with,
> so a version ladder would be built against a population that does not exist
> and would be wrong by the time one does.
>
> **What still ships:** an explicit `version` field on every signed record,
> from its first byte. This is not a compatibility shim — it is the one part
> that is cheap now and expensive later, because adding a field to a signed
> structure afterwards changes its canonical bytes and invalidates every
> signature already produced.
>
> **This makes one acceptance test above unmeetable as written**, and it is
> reworded rather than left to fail: R2's export row now reads *"A same-version
> export/import round-trip passes"*. R1's listing row is unaffected — a
> same-version round-trip preserving the version field is not cross-version
> work.
>
> **Pickup trigger: revisit before the first external release**, meaning
> before any installation Syneroym does not control holds Roym data. G5 is the
> one gap in this section with no milestone owner, so it is tracked in
> [deferred-backlog.md](planning/deferred-backlog.md) §10 rather than resting
> on this paragraph alone.

---

## Decisions taken during review

Nothing is open. All five questions raised during the 2026-08-13 review were
settled and folded into the decisions of record. The reasoning for the one that
changed an ADR is kept below, because the choice gives up a real security
property and that should not be silently buried in a table.

<a id="resolved-o1--group-key-management"></a>

### Resolved: O1 — group key management

**Taken: owner-distributed group key. Not MLS.** This amends
[ADR-0013](decisions/0013-p2p-messaging-architecture.md) §6, which chose MLS via
`openmls`. See D5.

What the two options share, and therefore what was never at stake: the Gossip
DAG, message ordering, history sync, membership events, storage, and the UI.
Those are the larger half of group chat and are identical either way. Only the
keying module differs, which is why this was a cheap decision to get right.

**The deciding argument is that MLS assumes a server we do not have.** MLS's
architecture relies on a Delivery Service to give every member the same order of
Commits. That is not incidental — the ratchet tree advances as a linear chain of
epochs, so members must agree on which Commit won. A DAG total sort does not
supply this. A member can apply the only Commit it has seen, advance its epoch,
and then receive a Commit that sorts earlier. MLS epochs are forward-only and
`openmls` offers no un-commit, so that member must either buffer Commits behind
a confidence rule we have not designed, or diverge and re-sync group state.
[ADR-0013](decisions/0013-p2p-messaging-architecture.md) §5 handles the case
where a member learns of the conflict *before* applying, and not this one. This
is why decentralised group key agreement remains a research topic rather than a
drop-in library choice.

| | MLS via `openmls` | Owner-distributed key (**taken**) |
|---|---|---|
| Fit with no Delivery Service | Needs a consistent Commit order we would have to invent; late-arriving earlier Commits have no clean handling | No commits, no epochs to converge |
| Integration work | Storage provider, crypto provider, group-state persistence across restarts, KeyPackage publication so members can be added while offline, Welcome flow | Generate a key, send it over channels R1 already built |
| Concurrent membership changes | Two members committing at once race | Cannot happen — only the owner rekeys |
| Recovering from a known compromise | Rekey; attacker locked out | Rekey; attacker locked out |
| Recovering from an *unnoticed* compromise | Automatic — routine joins and leaves refresh key material | Only on the next scheduled rekey, which is why D5 requires one |
| Who can read the group | Current members | Current members **and the owner** |
| Owner offline | Any member can propose | Nobody can join or leave until the owner returns |
| Scaling | `O(log N)` rekey | `O(N)` rekey — fine for groups of hundreds, wrong for tens of thousands |

**Two costs were narrower than first assessed, and both are mitigated:**

- *Post-compromise security.* The first assessment said there was none. That was
  too strong: an owner who learns of a compromise rekeys, and the attacker is
  out. The real gap is narrower — MLS recovers *without anyone noticing*, since
  ordinary membership traffic refreshes keys. D5's scheduled rekey bounds the
  unnoticed case instead of leaving it open forever.
- *Group types.* The first assessment proposed restricting core group chat to
  owner-led groups, on the argument that a family or neighbourhood group has no
  natural owner. **Dropped.** Every group in every common chat app has a creator
  who can add and remove people; "family group" is a name, not a different
  structure. Making membership changes visible DAG events removes the one power
  our owner would otherwise have beyond a normal admin — adding a reader
  silently.

**What remains given up, accepted knowingly:** the owner can read the group, the
owner must be online for joins and leaves, and rekey cost grows linearly with
group size. None binds at the scale this product targets.

**Reversibility.** D5 requires the keying to sit behind one interface that the
DAG, ordering, sync, and storage do not depend on. If MLS is ever wanted — for
large groups, or to interoperate with other MLS clients — it replaces that one
module. Recorded in [deferred-backlog.md](planning/deferred-backlog.md) §5.

---

## Appendix: Conceptual Architecture — Federated Query Graphs & Universal Search

This section compares the **Federated Query Orchestrator** (`[PLT-DAP-02]`, Operator Graph) and the **Universal Search / Distributed Matching Fabric** (`[P2P-DSC]`, Search Node).

At a high level, both systems solve the same core problem: **executing a query across partitioned, decentralized data nodes without centralizing raw datasets.**

```mermaid
flowchart TD
    subgraph Orchestrator / Searcher Node
        Q[User Query / Search Request] --> P[Query Planner / Shard Locator]
        P --> S1[Plan Fragment 1 / Filter 1]
        P --> S2[Plan Fragment 2 / Filter 2]
        P --> SN[Plan Fragment N / Filter N]
        
        G[Gather & Merge Engine] --> V[Verify Evidence / Final Aggregation]
        V --> R[Final Result Set]
    end

    subgraph Remote Node A
        S1 -->|Pushdown via QUIC| E1[Edge Transform / Exchange Index]
        E1 -->|Stream Records / Listings| G
    end

    subgraph Remote Node B
        S2 -->|Pushdown via QUIC| E2[Edge Transform / Exchange Index]
        E2 -->|Stream Records / Listings| G
    end

    subgraph Remote Node N
        SN -->|Pushdown via QUIC| EN[Edge Transform / Exchange Index]
        EN -->|Stream Records / Listings| G
    end
```

### 1. Common Conceptual Abstractions

The two subsystems share a unified four-stage execution pipeline:

| Pipeline Stage | Federated Query Orchestrator (`[PLT-DAP-02]`) | Universal Search / Matching Node (`[P2P-DSC]`) | Common Abstraction |
|---|---|---|---|
| **1. Planning & Placement** | DataFusion generates a logical plan, identifies physical partitions across DIDs, and splits the query into Substrait plan fragments. | Searcher node resolves search tags (category, spatial geohash) against known exchanges or rendezvous-hashed shard holders. | **Scatter Planner:** Maps a logical intent to a set of physical node targets and builds per-node query payloads. |
| **2. Edge Pushdown (ELT)** | Edge node executes `syneroym:data/transform` inside a sandboxed WASM guest directly against local SQLite storage. | Exchange/index node runs structured query filtering over local member listings and published intents. | **Edge Evaluation:** Pushes filtering logic to where data lives instead of pulling raw databases over the wire. |
| **3. Streamed Exchange** | Edge nodes stream Arrow record batches back over multiplexed Iroh QUIC streams (`syneroym:data/stream`) with backpressure. | Target nodes stream matching listing records over multiplexed QUIC streams with response paging. | **Framed Data Stream:** Point-to-point, backpressured transport of typed record batches over QUIC. |
| **4. Ingestion & Merging** | Orchestrator merges streams, executes remaining non-pushable operations (cross-node joins, global sorting, top-$k$). | Searcher node merges parallel results, ranks listings by trust/relevance, and presents them to the UI. | **Gather & Reduction:** Merging, ranking, and deduplication of parallel result streams. |

---

### 2. Deep Differences Not Easily Reconciled

While their pipeline shapes match, the two systems serve fundamentally different operational models that resist a naive single-implementation unification:

#### A. Zero-Trust Verification vs. Relational Correctness
* **Federated SQL (`[PLT-DAP-02]`):** Operates in a **closed or semi-trusted administrative domain** (e.g. across nodes belonging to one SynApp deployment). The engine assumes that an edge node's returned numbers and aggregations are mathematically honest if the DID transport is authorized.
* **Universal Search (`[P2P-DSC]`):** Operates in an **open, adversarial zero-trust network**. The search node **cannot trust** the exchange's assertions. Every individual listing must carry independent cryptographic proofs (ed25519 author signatures, verifiable credentials, unexpired timestamps, non-revocation proofs). The gather stage is fundamentally a *cryptographic verification engine* first, and a *record merger* second.

#### B. Complete Sets vs. Best-Effort Top-$k$ Ranking
* **Federated SQL:** Relational queries demand **exact completeness and sound semantics**. If one partition fails or times out during a `SUM()` or `JOIN`, the entire query fails or returns an explicit error.
* **Universal Search:** Search operates under **best-effort, loss-tolerant semantics**. If 3 out of 10 exchanges are offline or slow, the search yields partial results from the remaining 7, ranking candidates by text match, distance and freshness, with no reputation, without failing the user request.

#### C. Schema Uniformity vs. Heterogeneous Extensible Schemas
* **Federated SQL:** Relies on strict, compile-time relational schemas (Arrow schemas, SQL table column types) known to the DataFusion planner.
* **Universal Search:** Operates over semi-structured, evolving entity schemas (e.g., extensible JSON Action Cards, arbitrary service tags, localized taxonomies) where unknown attributes must degrade gracefully in the client UI.

#### D. State Pushdown vs. Index Synchronization
* **Federated SQL:** Pushdown is ephemeral: send a query fragment, evaluate against hot tables, discard execution context.
* **Universal Search:** Nodes maintain persistent inverted indices, rendezvous cache shards, and spatial cell buckets requiring background TTL management, gossip synchronization, and cache eviction.

---

### 3. Engine Footprint & The Impedance Mismatch of External Engines

Syneroym nodes are designed to be **extremely lightweight and resource-frugal** (running on edge devices, home servers, and mobile webviews) while preserving **strict per-app encryption and single-file isolation**.

Beyond binary size and memory footprint, there is a fundamental **architectural impedance mismatch** between off-the-shelf analytical query engines (Apache DataFusion, Arrow, Substrait, Tantivy) and Syneroym's execution model:

#### A. The Impedance Mismatches

1. **Storage & Transport Layer Mismatch:**
   - *Standard Engines:* Assume unencrypted columnar files (Parquet/Arrow IPC), accessible via standard filesystem paths or object stores (S3/HDFS), read by memory-mapped file handles or multi-threaded scanning threads.
   - *Syneroym Reality:* All persistent state is encapsulated inside **DEK-encrypted single-file SQLite databases** and content-addressed encrypted blobs behind WASM WIT host boundaries (`data-layer`, `blob-store`). Raw files cannot be memory-mapped or scanned directly by external C/Rust engines without bypassing the per-app encryption and capability fences.
   - *P2P Networking:* Data exchange across nodes flows over **Iroh QUIC streams** with authenticated DIDs, session tokens, and route preambles—not raw Arrow Flight / gRPC endpoints.

2. **Metadata & Topology Awareness:**
   - *Standard Engines:* Rely on traditional catalog metadata (table schemas, partition keys, static table providers).
   - *Syneroym Reality:* The planner optimizes across a **dynamic P2P mesh**:
     - Service discovery and placement topology (Registry records, DIDs, shard/replica mappings).
     - Network topology: direct vs. relay hops, latency estimates, and online/offline reachability.
   - Injecting this dynamic mesh topology into an off-the-shelf engine like DataFusion requires rewriting its catalog, `TableProvider`, and physical optimization layers from scratch.

3. **Adversarial Verification vs. Closed Federation:**
   - Standard distributed execution assumes trusted compute workers that return sound, honest intermediate record batches.
   - In cross-installation search (`[P2P-DSC]`), data is inherently untrusted. The gather stage must perform **cryptographic signature verification, credential expiration checks, and revocation evaluations** on returned listings. DataFusion physical operators have no concept of zero-trust record verification.

| Capability | Heavy External Engine | SQLite-for-All Alternative | Trade-offs & Architectural Assessment |
|---|---|---|---|
| **Text Search** | **Tantivy** (Lucene-style inverted index files) | **SQLite FTS5** (built-in full-text index) | Tantivy writes separate index files, breaking SQLite DEK encryption and WAL replication (`[PLT-RED]`). FTS5 indexes live **inside the encrypted database** and replicate automatically. BM25 ranking is built-in. |
| **Vector / Embeddings** | Standalone vector daemon | **`sqlite-vec`** (C extension) | Integrates vector search and agent memory directly inside the app's encrypted SQLite instance with zero extra process or network overhead. |
| **Relational / Analytical Query** | **Apache DataFusion + Substrait** | **Parameterized SQL Pushdown + `AggregationPipeline`** | DataFusion + Arrow + Substrait add tens of megabytes to the binary and heavy memory allocation during query planning. For edge workloads, simple parameterized SQL pushdown with in-memory top-$k$ merging eliminates this overhead completely. |

#### Why "SQLite for All" Fits Syneroym:
1. **Zero Index Leakage & Single Security Perimeter:** When full-text search (FTS5) and vector embeddings (`sqlite-vec`) reside inside SQLite, the host's DEK encryption and access-control guarantees apply universally. No plaintext index data or secondary index files ever escape to the filesystem.
2. **Unified Durability and Replication (`[PLT-RED]`):** Milestone 7 replicates state via SQLite WAL streaming over QUIC. With SQLite-for-all, search indexes and relational tables are replicated and snapshotted simultaneously with zero extra replication machinery.
3. **Scatter-Gather over Shards:** Real-world cross-installation queries in Roym are almost exclusively **fan-out filters with top-$k$ ranking** (e.g. matching listings by area and category). An orchestrator node simply issues parallel parameterized queries over `data-layer` proxies and performs an in-memory heap merge of the results, making a heavy distributed query compiler unnecessary for typical node scales.

---

### 4. Beyond Cross-Node SQL: Two-Tier Intent & Document Aggregation

SQL is a relational abstraction designed for a single, uniform tabular database with fixed schemas. In a decentralized, multi-installation mesh, data is inherently **heterogeneous and multi-modal**:
- **Document / JSON Collections:** Semi-structured, evolving entity schemas (Action Cards, listings, custom service configurations) with nested JSON attributes (`data-layer`).
- **Lexical & Full-Text Data:** Text descriptions, guild posts, service catalogs indexed via **SQLite FTS5**.
- **Vector Embeddings:** Episodic memory, skill vectors, and semantic discovery representations indexed via **`sqlite-vec`**.
- **Cryptographic Attestations:** UCAN delegation chains, verifiable credentials, and signed interaction receipts.

Because node schemas evolve independently across installations, **raw SQL is not the cross-node wire protocol.** Instead, the architecture establishes a **Two-Tier Model**:

```mermaid
flowchart TD
    subgraph Tier 1: P2P Intent & Document Pipeline (Across Nodes)
        Intent[User / App Intent Filter]
        Planner[Lightweight Rule Planner]
        Merger[Reduction & Cryptographic Evidence Verifier]
        
        Intent --> Planner
        Planner -->|Structured Intent Payload| NodeA[Node A: Exchange]
        Planner -->|Vector Cosine Spec| NodeB[Node B: Vector Index]
        Planner -->|JSON Filter / Match Doc| NodeC[Node C: Service Store]
        
        NodeA -->|Signed Publications| Merger
        NodeB -->|Top-k Vector Matches| Merger
        NodeC -->|JSON Documents| Merger
    end

    subgraph Tier 2: Local Node Pushdown (Inside SQLite)
        NodeA --> PushA[Translate to SQLite FTS5 / SQL]
        NodeB --> PushB[Translate to sqlite-vec Distance]
        NodeC --> PushC[Translate to AggregationPipeline / SQL]
    end
```

#### The Two Tiers Defined:
1. **Tier 1 — The P2P Wire Protocol (Structured Intent & Document Pipelines):**
   - Cross-node requests express queries as **Intent Filters and Document Aggregation stages** (e.g., `$match`, `$project`, `$spatial_near`, `$text_search`, `$vector_near`, `$required_credentials`).
   - This format is self-describing, schema-flexible, and natively carries cryptographic proofs and JSON Action Cards over Iroh QUIC streams.
2. **Tier 2 — Local Node Storage & Execution (SQLite Engine Compilation):**
   - SQL is an **internal storage execution detail** of an individual node's SQLite database.
   - When a node receives a structured intent, its local host engine compiles it into whichever SQLite capability best executes it:
     - Document filters $\rightarrow$ Parameterized SQL + SQLite JSON operators.
     - Text keywords $\rightarrow$ SQLite **FTS5** (BM25 search).
     - Semantic embeddings $\rightarrow$ **`sqlite-vec`** (cosine/L2 distance).
     - Relational transformations $\rightarrow$ `AggregationPipeline` (`GROUP BY`, views).

---

### 5. Planning Architecture: Taking Lessons from Calcite / Cascades

Rather than embedding a monolithic analytical framework or writing naive ad-hoc scatter-gather scripts, Syneroym adopts the **proven conceptual patterns of extensible query planners (like Apache Calcite and the Volcano/Cascades framework)** stripped of heavy runtime baggage:

1. **Logical Plan Representation (Intent & Relational AST):**
   - Queries (whether document filters, relational aggregations, spatial bounds, or semantic searches) are represented as a lightweight, clean AST (Project, Filter, Aggregate, SpatialScan, TextMatch, VectorScan).
2. **Uniform Node Baseline & Topology-Aware Rules:**
   - Every Syneroym Substrate node provides the **identical uniform baseline** (SQLite SQL, FTS5 full-text, `sqlite-vec`, and WASM sandbox execution). There is no need for per-node operator capability negotiation.
   - Transformation rules operate directly over **App Supervisor & Registry metadata**:
     - *Uniform Pushdown Rule:* Translate logical AST nodes into local SQLite parameterized queries (SQL, FTS5 match, `sqlite-vec` KNN) executed directly at the target node.
     - *Placement & Routing Rule:* Use shard/rendezvous routing tables to partition the scan into physical DIDs.
     - *Topology & Latency Rule:* Select nearest healthy read-replicas (`[PLT-RED]`) or direct-connection paths over high-latency multi-hop relays.
3. **Execution as Streams over Iroh:**
   - The physical plan executes as an asynchronous operator graph. Remote scan operators open multiplexed Iroh QUIC streams to target DIDs, receiving typed JSON/Arrow-lite frames.
4. **Unified In-Memory Reducer:**
   - The orchestrator executes the top of the physical tree: streaming hash-aggregates, in-memory heap-based top-$k$ merges, and cryptographic evidence verification pipelines.

---

### 6. Unified Architectural Summary

| Scope | Language / Wire Format | Execution Engine |
|---|---|---|
| **Local Service Storage (Within 1 Node)** | Parameterized SQL, Raw SQL (privileged DDL), SQLite JSON | `rusqlite` + SQLCipher (single-file encrypted DB) |
| **Cross-Node Service Dispatch** | Structured JSON Aggregation / Intent Documents (`data-layer`, `[P2P-DSC]`) | Multiplexed Iroh QUIC streams |
| **Cross-Node Reducer & Verification** | Streaming In-Memory Aggregator (Merge Sort, Top-$k$, Evidence Verification) | Substrate In-Memory Reducer |

1. **Unified Storage & Security Boundary:** All local state (relational data, FTS5 text indexes, `sqlite-vec` embeddings, and exchange listings) is hosted in single-file, DEK-encrypted SQLite databases.
2. **Shared Transport Foundation:** All cross-node scatter-gather queries use the same underlying Iroh QUIC multiplexed streams (`[PLT-DAP-05]`), connection pooling, and token-based DID authentication.
3. **Lightweight Topology-Aware Planner:** A bespoke, lightweight rule-based planner inspired by Volcano/Calcite that translates queries into structured intent pushdowns and maps them to target DIDs based on live Registry state.
4. **Decoupled Application Logic:**
   - **Internal SynApp Queries:** Use structured document filters / `AggregationPipeline` pushdown over the `data-layer` interface.
   - **Cross-Installation Discovery (`[P2P-DSC]`):** Uses the **Signed Publication & Matching Fabric** pattern, where FTS5/tag-filtered candidate listings are streamed back and client-verified for signatures, credentials, and revocations during the reduction step.

