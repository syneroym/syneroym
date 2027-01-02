# Syneroym Terminology

Canonical names and phrasings for the project, extracted from the
[thesis](../THESIS.md). Use these consistently across docs and external
communication; when a fuller statement is needed, link to the thesis rather
than restating it.

## Names

| Term | Meaning |
|---|---|
| **Syneroym** | The project and ecosystem as a whole. |
| **Substrate** | The truly peer-to-peer foundation for group communication and trust. Generic — anyone can build their own mini-app on it. |
| **SynApp** (mini-app) | An independent application that plugs into the substrate. "Mini-app" is the informal synonym. |
| **Roym** | Our flagship combined experience: mini-apps sharing one identity, one contact list, one set of groups, one trust model. The proof the substrate works — not the only thing it is for. |
| **Professional Services Guild** | Roym's first vertical (home services first); built as a deep, real vertical. |
| **Local Producer-Distributor Mesh** | Roym's second vertical (food + small retail); built thinner, for demonstration. |
| **Bootstrap nodes / relays** | Small community-run nodes that help peers find each other and relay — end-to-end encrypted — the small fraction of connections that cannot be made directly. They store nothing and own nothing. |

## Component names (engineering)

The names above are positioning vocabulary, drawn from the thesis. This section
is the engineering counterpart: internal component names that are easy to
confuse with each other, written down because several near-synonyms are already
taken by different things. Use these exactly; if a design discussion needs a new
component name, add it here rather than picking a word from this table's
neighbourhood.

| Term | Meaning | Not to be confused with |
|---|---|---|
| **Community Registry** | Service discovery: signed `EndpointInfo` records mapping a **DID → endpoint** (how to reach it on the network). A live service, resolved per call. `crates/community_registry`. | App Registry — different mapping, different scope. |
| **App Registry** | The **logical service name → member master DIDs** mapping within an app instance (a member set, not a single DID). A *trait* (`AppRegistry`) plus its topology state, not a deployed service. `crates/app_orchestration/src/resolver.rs`. | Community Registry; and note there is deliberately no live "app registry service" — see [ADR-0021](decisions/0021-binding-propagation-and-app-supervisor.md). |
| **Control Plane** | The per-substrate RPC surface for `deploy` / `undeploy` / `list` and secret management. `crates/control_plane`. | The App Supervisor, which is a *client* of this. |
| **Controller** | The owning entity (person or organization) that controls a substrate, established by a `ControllerAgreement`. A principal, never a process. | The App Supervisor. Do **not** call the supervisor a controller. |
| **Orchestrator** | The native service on each substrate that manages that substrate's deployed-app catalog and runs its services. `crates/app_orchestration` + `crates/sandbox_wasm`. | The App Supervisor, which spans substrates and drives orchestrators. |
| **App Supervisor** | The component that holds an app's desired state across substrates and keeps it true: deploy-time checks and retries, health monitoring, bounded remediation, alerting, and pushing dependency bindings into services. Exposes one interface, `supervisor`, consumed by `roymctl` and by callers that resolve a logical service. | Everything above. Do **not** call the supervisor a "controller" or "stateful controller". It has an operator-facing read surface (status, alerts, convergence). It also has one `resolve` verb. `resolve` answers a caller that holds the grant (or any caller, if the service is open) with a signed topology document: the member master DIDs of one logical service. It is a signed read of the supervisor's state, not a live discovery service. The SDK calls it from the client side. The supervisor pushes dependency bindings into services, so they do not call it to find each other. See [ADR-0022](decisions/0022-two-tier-logical-service-discovery.md). |
| **App Inventory** | What is deployed for an app instance: services, placement, current bindings, health. Held by the App Supervisor. | Substrate Inventory. |
| **Substrate Inventory** | The operator's list of *target* substrates — reachability, capabilities, and the deploy capability held on each. Held by the App Supervisor. | App Inventory. |
| **Master DID (member)** | The stable identity of **one member** of a logical service — one per member, not one per service, so that round-robin and sharding have distinct principals to select over (a three-member redundant service has three). What FDAE policy, stored row attribution, and capability audiences all key on. Survives that member being relocated, restarted, or crash-recovered. See [ADR-0020](decisions/0020-stable-logical-service-identity.md). | Instance DID; and a single identity for the whole logical service, which is the granularity ADR-0020 §1 rejects. |
| **Master DID (person/organization)** | The stable identity of a human or organizational principal, delegating to temporary device keys. The original sense of the term, unchanged. | Master DID (member). |
| **Instance DID** | The transport-level identity of one physical service instance, delegated from its master DID. Appears in the route preamble and the hosting substrate's keystore, never in the application model. See [ADR-0020](decisions/0020-stable-logical-service-identity.md). | Master DID. |
| **Home relay** | The one Iroh relay that a substrate endpoint stays connected to, providing fallback connectivity when direct peer-to-peer connections fail. Its URL is advertised in the node's signed endpoint record. It comes from `parent_coordinator.iroh.url`, or the substrate picks it from the coordinator list of its registry. Confirmation by net-report probe means Iroh selected the relay, but does not prove the relay admits this node. | The relay server running locally on a coordinator. |
| **Degraded mode** | Operating mode where a substrate runs with an empty relay map and no home relay. It happens when `parent_coordinator.iroh.url` is not set and the coordinator list of the registry gives no usable relay (or `substrate.registry_url` is not set). A node with a `registry_url` keeps asking for a relay in the background. It can dial peers through their relays, but peers cannot reach it through a relay, and it defers publishing its endpoint record until a home relay is confirmed. | Normal operating mode with a confirmed home relay. |
| **Curated list** | A hand-written list in the registry config that the registry serves over HTTP; the coordinator list and the open mailbox list are two. | Dynamic or self-registered registry entries. |
| **Passport** | A signed, time-limited UCAN token issued by an infrastructure service operator to a user or organization DID, granting an ability (such as `relay/home` or `mailbox/use`) with optional signed use limits (such as `max_nodes` for a relay, or `max_services` and `max_messages` for a mailbox). | A session token or delegation certificate. |
| **Child token** | A UCAN token signed by a passport holder that re-delegates the passport's ability to a specific subject (such as a substrate node DID for a relay, or a member master DID for a mailbox). Presented during registration with proof of possession. | The parent passport token. |
| **Lease** | A time-bounded grant recorded in a service's local database after successful registration, permitting the subject (a node for a relay, a member master for a mailbox) to use the restricted service until expiry. A mailbox lease also holds the signed limits of the passport. | A registry registration or permanent admission. |
| **Info URL** | The base HTTP/HTTPS URL of a coordinator's info server (serving `/v1/info` and registration endpoints). | The Iroh relay URL (`parent_coordinator.iroh.url`). |
| **Mailbox key** | The decrypt-only X25519 key pair of one service member. It is derived from the member master (HKDF-SHA256), so every deploy of the member gets the same key. The public half is in the signed service record, and senders seal messages to it. The private half is in the service's vault under a name only the substrate can read. See [ADR-0026](decisions/0026-receiver-chosen-mailbox.md). | The member master key, which signs the record and never reaches a hosting substrate. |
| **Reserved vault name** | A vault entry name that starts with `syneroym.`. The substrate keeps these for itself. A guest cannot read them: the vault interface answers `not-found`. | A guest's own secrets. |
| **Mailbox** | A substrate role running a native store-and-forward service (`mailbox`) that holds sealed messages for sleeping or offline receivers. The mailbox cannot read or tamper with message contents. See [ADR-0026](decisions/0026-receiver-chosen-mailbox.md). | An ordinary message broker or MQTT queue. |
| **Mailbox-eligible method** | A guest method that a service lists for delivery from its mailbox (`mailbox_methods`, text form `<interface>#<method>`), or Conversation `deliver` or `group-push`, which are always eligible. A message for any other method is rejected with a signed `not_eligible` receipt. See [ADR-0026](decisions/0026-receiver-chosen-mailbox.md). | A method that a caller may call directly. |
| **Queue lifetime** | The duration a destination queue stays active at a mailbox without a receiver registration or claim. Past this duration, the queue and its stored messages are swept. | Visibility timeout or message time-to-live. |
| **Sealed message** | An authenticated, HPKE-encrypted message envelope sealed to the receiver member's mailbox public key with the sender's instance certificate and signature inside. | Transport-level stream encryption or plaintext RPC payloads. |
| **Event feed** | The Server-Sent Events stream (`GET /_syneroym/events`) exposed by the HTTP router on each service hostname, streaming real-time data change notifications to the app's owner. See [ADR-0027](decisions/0027-host-event-feed.md). | An MQTT broker or WebSocket stream. |
| **Cursor** | A monotonic string identifier of the form `<run_id>-<seq>` carried by event feed frames, allowing readers to resume missed events after disconnections. | An offset or timestamp. |
| **Remote access (client gateway)** | The setting `[roles.client_gateway.remote_access]` with the field `bind_address`. When it is present, the client gateway accepts clients from other machines and the `local` login method is off. When it is absent, the gateway binds `127.0.0.1` and drops any peer that is not a loopback address. See [ADR-0028](decisions/0028-remote-client-access.md). | A TLS setting. The gateway serves plain HTTP. |
| **Route preamble** | The initial header line framing every transport stream (`<scheme>://<interface>\|<service_id>?<params>`). Declares wire transport, application protocol, target service and interface, caller public key, proof-of-possession signature and timestamp, and optional delegations. See [ADR-0002](decisions/0002-handshake-authorization-point.md). | An HTTP request line. |
| **On-behalf proof** | A cryptographic proof carried in a route preamble showing that an intermediate service calls a downstream service on behalf of an originating user, verified against that user's anchor. See [ADR-0016](decisions/0016-native-dispatch-identity-threading.md). | A UCAN delegation token. |
| **Forwarder** | A coordinator node that accepts a transport stream for a service hosted on another substrate and relays it to the host destination (`relay_to_next_hop`) without inspecting caller credentials. See [ADR-0002](decisions/0002-handshake-authorization-point.md). | A destination host or proxy client. |
| **Direct connection** | A stream connection where the client dials the node hosting the target service directly. Identity parameters travel in the route preamble line. | Indirect connection. |
| **Indirect connection** | A stream connection routed through a forwarder coordinator to reach the target service. Caller identity parameters are sent inside an end-to-end encrypted channel after the host verifies itself. | Direct connection. |
| **Identity line** | The first encrypted line sent after the end-to-end handshake on an indirect or encrypted stream (`params.join("&") + "\n"`). Carries caller proof (`pubkey`, `sig`, `ts`, `delegation`, `ucan`, `on_behalf`) hidden from forwarders. | Route preamble line. |
| **Participant** | Any person or business that takes part in Roym. Roym has no fixed seller and buyer roles. What a participant does in one place is named by the role there: listing owner, searcher, quote author or counterparty. | A seller, buyer, "provider" or "consumer". Roym does not use those words for people. |
| **Quote author** | The participant who writes and signs the quote of a deal. The quote author is the only writer of the agreement progress. | Counterparty. |
| **Counterparty** | The other party of a deal: the participant who sent the enquiry and to whom the quote is addressed. | Quote author; and a "customer", which Roym does not use as a role. |
| **Enquiry** | A signed record where a participant describes a need or asks for an offer in a conversation. | A quote, or an informal chat message. |
| **Commitment** | One bilateral promise within an agreement terms record (`Commitment`), defining what one party (the giver) promises to provide to the other party (the receiver): a service, goods, currency, or other resource. | A whole deal or agreement. |
| **Deal category** | The one visible category of a deal: the top-level code of the base taxonomy for the first category of the offering or want. Both parties sign it, and a third person can read it. | The categories of an offering or want, which can be several and more detailed. |
| **Issuing agreement** | The agreement in which an EEP was issued, named by version 1 of the EEP. For a split part, it is the one of the first EEP of the chain. | The agreement that redeems the EEP. |
| **Declared value** | The economic value attached to a commitment (`declared_value_minor`), expressed as a required non-negative integer in minor units of the agreement's single currency. | A separate price or payment demand. |
| **Hidden field** | A field of a signed record that is omitted from the canonical signed payload and replaced by a digest in `_sd`. | A visible field. |
| **Salt** | A 16-byte cryptographically secure random value generated by the host (`fresh-salts`) to blind a hidden field. | An encryption key. |
| **Disclosure** | A base64url-encoded JSON array `[salt, name, value]` (RFC 9901) that reveals a hidden field. | A plaintext message body. |
| **Digest** | A 43-character base64url-encoded SHA-256 hash of a disclosure string, listed in an object's `_sd` array. | A content hash of an envelope. |
| **Presentation** | A collection of signed deal records and selected disclosures allowing a party to prove agreed deal facts to a third party with selected fields hidden. | A full bilateral agreement receipt. |
| **Progress snapshot** | A signed record published by the writer reporting the state of an agreement and each of its constituent commitments (`AgreementProgressPayload`). | An agreement receipt or settlement card. |
| **Giver / receiver (of a resource)** | The parties to a specific commitment in a deal. In each commitment, the giver promises the resource and the receiver receives it. The commitment model and settlement records name the giver and receiver explicitly. | The receiver of a mailbox message (see **Mailbox** and **Queue lifetime**), which is a service member, not a participant. |
| **Listing owner** | The participant who publishes a listing. A listing exists before any deal, so this is not a deal role. | Quote author (usually the same person, but a different idea). |
| **Intent** | The signed record that holds either an **offering** or a **want**. Its `kind` is `offer` or `want`, and the kind is part of its `intent_id`, so one person can hold both under one identity. | A listing, a quote or a deal. |
| **Offering** | An intent of kind `offer`: what a participant gives, its `price`, and what it `accepts` in return. The Hub calls it a **listing** for people. | A quote, which is one answer to an enquiry. |
| **Want** | An intent of kind `want`: what a participant needs, its approximate `area`, time `window`, close time, what its author `gives` and an optional `budget`. A wanter can publish it to exchanges; it leaves their search at its close time or when withdrawn. | An offering, or a public request. |
| **In-return terms** | What an intent takes or gives back. An offering lists what it **accepts**; a want lists what its author **gives**. Each entry names one resource kind: currency (with methods and, on an offering, a payee), an EEP, or goods and services by category. | The price, which is the value of what an offering gives. |
| **Price** | The value of what an offering gives, in one currency as the unit of account: a model, an optional amount, whether tax is included, and optional fees. It is separate from "accepts currency". | A commitment's declared value, which is one side of a deal. |
| **Agree as listed** | A person's consent to one signed version of a listing's own deal terms, carried in an enquiry. Both nodes build the quote terms from that version. An `instant` listing accepts the matching quote on the counterparty's node with no person at the screen (unless the quote does not name the exchange where the counterparty found the listing); `confirm-first` waits for the listing owner. | A hand-written quote, which starts from a request, not from a listing. |
| **Searcher** | The participant who searches exchanges and reads the results. Not a deal role. | Counterparty. |
| **String catalog (Hub)** | The file of all Hub text for one language, in `crates/roym_web/ui/src/i18n/` (`en.ftl`, `hi.ftl`). A message in it has an id, and the Hub looks up its text by that id. | The `catalog` Roym service (listings). |
| **Taxonomy (Roym)** | The base lists of category, unit, payment-method and attribute codes in `base.json`; their labels are in the Hub's taxonomy label files. | Free-text categories. |
| **Attribute value** | One `{ code, value }` pair on an offering or a variant. The value is a string (a choice code or a text), an integer (a number) or a boolean (a yes-or-no). A want states its required values the same way. | A variant's label, which is text and part of the deal's scope. |
| **Variant** | One buyable version of an offering, with an id, a signed label, up to 8 attribute values, an amount in the offering's currency and an optional SKU. The offering's `price.amount_minor` is the lowest variant amount. | A separate offering, which has its own id and publication. |
| **Language tag** | A BCP 47 language code in canonical syntax form (e.g. `hi`, `en`, `hi-Latn`), parsed and verified by `syneroym-text-lang`. A chat message carries up to 3 language tags, main language first. | Free-form locale strings or non-canonical casing. |
| **Search key** | The form of a text that search compares, produced by `syneroym-text-lang`. Four steps: Unicode NFC, lower case, a Latin transliteration of Devanagari and Tamil letters, then the Latin fold. | Raw unnormalized text. |
| **Transliteration table** | A fixed table in `syneroym-text-lang` that turns the letters of one script (Devanagari or Tamil) into Latin letters, by sound. It is lossy on purpose: two spellings of one word must meet, nothing more. | ISO 15919 output (our tables start from it but differ). |
| **Latin fold** | A fixed, ordered list of rewrite rules over Latin letters (for example `w` becomes `v`, a doubled letter becomes one). It runs on typed Latin text and on the output of a transliteration table. | A language-specific spelling rule. |
| **Machine translation (MT)** | Text translated by software, not by its author. It is for display only and is never signed. A client names the engine next to every machine translation, and the original text always binds. The node has no engine in this version. | An author translation, which is signed by the author. |
| **Translation hook point** | A place in a Roym flow where the translation interface is called: the search box, record text, a chat message and a quote before acceptance. A translate action is drawn there only when the node can translate. | A place that always shows a translate button. |
| **Roym extension** | A package that adds typed `details` and work steps to a deal, or interactive widgets to a chat. Manifest kinds are `workflow`, `insight`, and `chat`. Extensions that ship with Roym include `scheduling`, `one-shot`, and `poll`. | A SynApp or a SynSvc, which are deployed units. It is not a plugin loaded into the substrate. |
| **Extension manifest** | The JSON file `crates/roym_core/extensions/<id>.json` that names one extension, its kind (`workflow`, `insight`, or `chat`), commitment kinds, `details` schemas, step types, hooks, or chat widgets. | The SynApp manifest (`roym.toml`). |
| **Widget** | A declarative interactive element sent as a chat message with content type `application/vnd.roym.widget+json` (for example a poll). It carries a widget type, semantic tag, author prompt, and typed fields. It is data, never executable code. | An Action Card or deal card, which are bound to deals and transactions. |
| **Widget answer** | A response to a chat widget sent as a chat message with content type `application/vnd.roym.widget-answer+json`. It carries the target widget message ID and field answers. It is authenticated by the chat message signature inside the chat. | A signed deal record (e.g. step record) or person-signed credential. |
| **Reserve hook** | A local call that the deal core makes on the service of an extension, to hold the resource of one commitment: `prepare` (before the quote is signed), `reserve`, `confirm` and `release`. The extension manifest names the service and the hooks. Only the node of the party that gives the resource calls them, and no other node can. | A webhook, or a call from another node. |
| **Reservation** | A hold on one resource, here one seat of one slot, taken by the giver's own node for one agreement and one commitment. It is made by a unique insert. A repeat of the same call finds the same reservation, and a release frees the seat without deleting any row. A reservation that is not confirmed in 15 minutes can be taken over by another booking that needs its seat. | A signed record. A reservation is local state and nobody signs it. |
| **Step record** | A signed record of one work step of an extension, for one commitment of a formed agreement. Its card type is `step`. The extension's manifest declares which step types exist and which party may record each. A step changes no deal state. | The agreement progress snapshot, which is derived state and is not a signed statement by either person. |
| **Extension registry** | The fixed list of extension manifests that ship with a build. It is compiled into `roym_core`, and the Hub imports the same files. | The Community Registry and the App Registry. |
| **Author translation** | An alternative translation signed by the author inside the record envelope (up to 4 translations per record). The original text always binds. | Machine translation (MT), which is unsigned software output. |
| **Event log** | An append-only local log derived on each participant node recording lifecycle milestones of deals and commitments (`agreement-formed`, `commitment-settled`, `commitment-failed`, etc.). Derived purely from held signed records and progress snapshots; nothing on the deal path reads from it. | An accounting ledger or database audit table. |
| **Statement** | An exportable financial summary of settled commitments over a date range (`statement.export`), grouping declared values into totals by currency, direction (given vs. received), and resource kind. | An invoice or payment receipt. |
| **Saved deal terms** | Default deal terms configured by a participant on their node (`cancellation_terms`, `refund_terms`, `dispute_path`, `quote_valid_secs`) that pre-fill new quote terms. | An agreement template or contractual agreement. |
| **Offer** | The user-facing word used in the Hub for a quote. While records, protocols, method names, and error codes retain "quote", user interfaces present it as an offer, and accepting it as agreeing. | A listing or enquiry. |

## Roym messaging terms

| Term | Meaning |
|---|---|
| **Forward mode** | The sender's choice for one message: `signed` or `not-forwardable`. The default is a setting of the person, not of a conversation. |
| **Chat body** | The JSON body of a message that names a forward mode, content type `application/vnd.roym.message+json`. It holds the text, the mode, and, for a signed message, its origin. |
| **Origin** | The `message-origin` record of a `signed` message. It names the author's master DID, the send time and a hash of the text. Anyone can check it. |
| **Checked origin** | An origin whose envelope verifies, that is signed as a person, and whose content hash matches the message. Only a checked origin lets a receiver name the author. |
| **Forward** | A message that carries another author's checked text and origin. It is covered by the forwarder's own message signature, and signs nothing itself. |
| **Forward count** | How many times the content was forwarded. Each forwarder adds one, except when a person forwards their own forward. It is a hint, not proof; the origin is the proof. |
| **Record forward** | A message that carries a signed Roym record (an `intent`, a `profile` or a `quote`) as itself, in content type `application/vnd.roym.record-forward+json`. The receiver checks it with the service that owns the record. It ignores the sender's forward mode and carries no `message-origin`. |

## Key phrasings

- **One-liner:** "A truly peer-to-peer foundation for group communication and
  trust, on which independent mini-apps — chat, marketplace, social, AI — plug
  in and work together as one experience, with no central server in the middle."
- **The hard problem:** quote verbatim from
  [the thesis](../THESIS.md#the-hard-problem-we-are-solving) or link to it; in
  short: rich group activity at real scale, with no central server, where no
  participant's device needs to fully trust any other.
- **Federation:** cooperation between independently owned peer clusters over
  shared protocols. It is *not* server federation — no server sits between
  participants. Use "federation" only for cluster-to-cluster interop, never as
  a description of Syneroym itself.
- **The exit rule:** "You can always leave, taking your data, history, and
  reputation with you."
- **Posture toward platforms:** an alternative for people who want one —
  chosen, not imposed. Not a replacement for existing platforms.

## Say / don't say

| Instead of | Say |
|---|---|
| "federated ecosystem" (as self-description) | "truly peer-to-peer"; "peer clusters cooperating through federation" |
| "platform monopolies", anti-platform rhetoric | the benefits/drawbacks framing in [VISION.md](VISION.md#background) |
| "Provider Space" (retired name) | **Roym** |
| "Federated Professional Services Guild" (retired name) | **Professional Services Guild**, a Roym vertical |
| anything implying blockchain or crypto | "no blockchains or cryptocurrency" |
| "controller" or "stateful controller" (for the supervisor process) | **App Supervisor** |
| "provider", "consumer" or "customer" (as people or deal roles in Roym) | **participant**, or the role: **listing owner**, **searcher**, **quote author**, **counterparty**. Keep "infrastructure provider", "identity provider" and "storage provider", which mean something else. |

## Which document owns what

- [THESIS.md](../THESIS.md) — positioning: the bet, the hard problem, what
  this is not. Stated once; everything else links to it.
- [VISION.md](VISION.md) — what we will pursue and build; platform
  benefits/drawbacks background.
- [system-requirements-spec.md](system-requirements-spec.md) — canonical
  product and ecosystem requirements.
- [system-architecture.md](system-architecture.md) — architecture, technology
  stack, and component design.

## Shop terms

- **Shop address (`shop_address`):** the routing id of a person's own
  `catalog` service. The profile carries it, and every offering copies it
  under the owner's signature, so another node can read the shop with no
  exchange. The person pastes it from `roymctl roym address`.
- **Image reference (`ImageRef`):** the signed description of one picture on
  an offering: the SHA-256 of the stored bytes, the media type, the width,
  the height, the size, the thumbnail's hash, and optional alt text with its
  language tag.
- **Thumbnail:** a small JPEG copy of an offering's picture, at most 32,768
  bytes. Its hash is signed in the image reference, and the Hub always shows
  it as `image/jpeg`.
- **Storefront:** one signed record that describes a person's shop as a
  whole: a name in any script, an about text, images, collections and
  featured offerings. A person has at most one current storefront, and it
  has no status: it is served until the person saves another.
- **Collection:** a named section of one shop, such as "Summer" or "Kids":
  a name and an ordered list of the owner's own offering ids.
- **Featured offerings:** up to 8 offering ids that a storefront names as the
  first thing a visitor sees. The Hub draws them as an open section.
- **Shop page:** the Hub screen for one shop: its name, about text, pictures,
  featured offerings, collections and all its offerings, with a filter panel.
  The page reads the owner's storefront and one browse page.
- **Offering page:** the Hub screen for one offering: its pictures,
  attributes, variants, unit, price and links, with "Agree as listed" and
  "Ask". It always loads the current version from the owner's shop.
- **Find hit:** one merged result of `exchange.find`, the search across every
  exchange a person added. A hit is not a shop page; it opens one.
- **Trusted authorities:** the person's own list of membership authorities
  whose credentials count as positive (at most 16, keyed by issuer DID),
  kept apart from the list of exchange sources. A result's **membership
  label** is the trusted authority's verdict, `unknown-authority` when the
  page carries only an untrusted issuer, or `no-credential` when it carries
  none. Neither of the last two is ever positive.
- **Exchange:** the SynOrg role that holds published offerings and wants and answers searches. Its server half is the index; its client half is a person's own list of exchanges, trusted authorities and `published_to` rows. Its owner may name friend exchanges. It runs as the `exchange` service on the node. It sends want withdrawals from `published_to` on its drive and reads its own membership authority through sibling calls, and an authority on another node through calls to that node. A SynOrg can run an authority, an exchange, or both. One owner runs each.
- **Friend exchange:** another exchange that an exchange owner named (at most 4). A search and a read of evidence can be passed on to it, one hop, and a published want is passed on to it, so it can send matches back. A friendship gives no membership and no right to publish.
- **Friend part:** what one friend exchange holds about a person, inside the answer of the exchange that passed the read on. It names the friend, has the friend's own totals, and the reader checks its records against that friend.
- **Membership authority:** the SynOrg role that signs credentials, revocations and membership-wide moderation decisions for its members. It runs as the `membership` service on the node and depends on no other service. A SynOrg can run an authority, an exchange, or both. One owner runs each.
- **Membership status:** the signed evidence a membership authority holds about one member (credentials, revocations and moderation decisions), and the verdict a node computes from it for one intent or for the member alone. The verdict is `valid`, `expired`, `out-of-scope`, `revoked`, `suspended`, `refused`, `unknown` or `none`; it is not reputation. The `membership.status` method answers it, and a search hit carries its label against the reader's trusted authorities.
- **Status cache:** the exchange's copy of each member's membership status from each authority in its publishing policy, stored with the time it was read (`status_cache`, keyed `<issuer_did>|<member_did>`). The exchange refreshes it on its drive through each authority's `membership.changes` feed and with a full read; it never calls an authority during a search. A publish may read one missing row with a plain call.
- **Publishing policy:** the exchange setting that decides who may publish there: mode `open` (any verified caller within the publication limits) or mode `members` (a valid membership from at least one listed authority covering the listing). Each authority entry names its routing address, issuer DID and label; the policy has no default.
- **Reader list:** the exchanges a membership authority lets read its changes feed (`membership.readers`, at most 32). An entry is the exchange's address. The authority's own node's exchange needs no entry. An exchange that is not on the list gets `not-a-reader`.
- **Stale authority:** a listed authority the exchange has had no good answer from for `max(24 hours, 2 x status_cache_secs)`, counted from the last good answer, or from the first try if there never was one. A stale authority admits no one and its members are not listed.
- **Trusted authority:** one membership authority a person chose to trust, kept in a list apart from the list of exchanges and keyed by issuer DID. A result whose evidence comes from an authority not on the list shows `unknown-authority`.
- **Record link:** a text that names one signed record:
  `roym:<owner-did>/<record-type>/<record-id>`. It names no host and no
  address, so it stays valid when the owner moves to another node. The record
  id is the stable id: an `intent_id`, or `main` for a storefront.
- **Browse query:** the one query shape that lists offerings at a shop or an
  exchange: a category or 1 to 8 categories any-of with sub-categories, typed
  attribute filters, a price range in one currency, `include_unpriced`,
  `include_remote`, `in_return` (what the searcher gives or accepts),
  `categories`, an area, text, at most 32 named offering ids (`intent_ids`), a
  kind, a sort, a page size and a cursor. Both `shop.browse` and
  `exchange.search` answer it, and matching builds the same query for a want.
  A buyer's node checks one shop's answer with the local `exchange.shop-browse`
  method.
- **Ranked text read (`query-ranked`):** the data-layer read that returns rows
  in FTS5 `bm25` order with a higher-is-better score, at most 1000 rows and no
  cursor. `exchange.search` uses it for `sort: relevance` with text.
- **Relevance score:** an exchange's own order for a text search: text score,
  distance and freshness, with no reputation. Scores are comparable only
  inside one exchange's answer. In the Hub, **For you** is a separate local
  order over the merged page, from contacts, past counterparties, language and
  distance.
- **Wire slot:** one of 4096 per-hour counters that a service keeps for
  verified wire callers, keyed by HMAC of the caller DID with a secret node
  salt. `exchange` gives each verified caller 600 calls an hour across all its
  wire methods; over it the answer is `-32602` with message `rate-limited` and
  no `data`. Anonymous and same-node calls take no slot. A search or a read of
  evidence that another exchange passes on takes no slot either: each of the
  two has its own limit of 60 a minute for one caller.
  `obligation` uses the shared code with a limit of 60.
- **Find offerings:** the action on a want that calls
  `exchange.find-for-want` to search every exchange source for fitting
  offerings, after a notice saying it sends the want's category, area, budget
  and gives to every exchange the person uses. After a publish, **First
  matches** runs this search with `published_only: true` on the exchanges the
  want was published to.
- **Standing want:** a published want that stays open at an exchange until its
  `closes_at_secs`, so new or changed offerings are matched against it.
- **Match notification:** one message from an exchange to a person's `inbox`
  service saying that a published offering and want match. It carries the
  matched signed intent, the receiver's own intent id, the role (`wanter` or
  `offerer`), the sender exchange and a `valid_until_secs`. The receiver checks
  who sent it, the owner issuer, size, idempotency key, expiry, mutes, the
  matched signature and a daily limit, then stores it and records an
  `inbox.match` event. A repeated notification has no new effect. The Hub's
  **Matches** tab lists them.
- **Allow-list (inbox):** the exchange routing ids a person's node searches or
  published to, which the node pushes to its `inbox` service. `inbox.notify`
  admits a verified caller on this list, or an internal exchange on the same
  node; any other caller gets `not-my-exchange`. At most 256 entries.
- **Bid:** a quote whose `answers` is `{ kind: "want", intent_id, record_id }`
  that answers a published want. The wanter's node takes it only for its own
  active want before its close time; otherwise it declines it automatically
  with `deal-decline` code `want-closed` or `want-unknown`. `transaction.bids`
  lists one row per deal (quote id).
- **Home exchange (`home_exchange`):** the exchange where the two opinions of
  a deal are paired. For a bid it is the want's source exchange. For a quote
  answering an enquiry it is the enquiry's `found_at` exchange, and only when
  the quote author's node published that offering there. For a quote answering
  an EEP demand it is the home exchange of the deal that issued the EEP. In
  every other case the field is absent. It must be a `did:key`.
- **Proof of formation:** the two receipt halves of a deal, one signed by each
  party. They show that the deal formed.
- **Evidence record:** a signed record that one party of a deal publishes at the
  deal's home exchange about the other party. It holds the proof of formation and
  what the deal shows about each commitment, with no hidden field.
- **Not received:** the list in an evidence record of commitments that the other
  party owed and the publisher says they did not get. It changes no deal state.
- **Opinion:** a signed text of one party of a deal about the other, with a
  rating of 0, 1 or 2, or no rating. It goes to the deal's home exchange. It is
  **sealed** (the exchange's methods show it to nobody; the owner of the
  exchange can still read it in their store) until both parties could write,
  then **revealed** to the two parties, then **published** for anyone.
- **Final proof:** a signed record by which a party shows its home exchange that
  the work of a deal ended. It starts the last 14 days to write an opinion.
- **Writing window:** the time in which a party of a deal may send its opinion to
  the home exchange.
- **Resolution window:** the time, 7 days or more, after both opinions are shown
  to the two parties and before the exchange publishes them. The writer can
  still change or take back an opinion in this time.
- **Deal watch:** what a node keeps about one of its deals to ask the home
  exchange where the two opinions stand.
- **Response:** the signed answer of the person an evidence record or an opinion
  is about. It is shown with that record.
- **Withdrawal:** a signed record by which a writer takes back an evidence
  record or an opinion. The record and the withdrawal both stay visible.
- **Exchange receipt:** the record that an exchange signs for each evidence
  record, opinion, final proof, response or withdrawal that it accepts. It says
  when the exchange received it. The writer gets it by sending the same record
  again, after the exchange has signed it.
- **Contact question:** a signed card by which a person asks one contact, in
  their direct chat, about another person. It names that person only by the
  subject hash. It is open for 3 days.
- **Contact answer:** a signed card by which the contact shows one deal of their
  own with that person, or their own opinion about them. The contact chooses
  each one.
- **Subject hash:** the SHA-256 of 16 random bytes and the DID of the person a
  contact question is about. It hides the name from normal programs, and not
  from a contact who tests it against known DIDs.
- **Shown deal:** a signed card by which a person shows one formed deal of their
  own to the other person of a direct chat. It has both receipt halves, and no
  amount and no quote.
- **Standing card:** a signed card with numbers that a person states about their
  own deals. Nobody else signed them.
- **Three sources:** what a person shows themself, what the reader's contacts
  show, and what exchanges list. The Roym Hub puts them side by side and does not
  add them up.
- **`published_to`:** the client-half record of each exchange an intent was
  published to: one row per exchange with the published record id, publish
  time, whether it was withdrawn, and any pending or stopped withdrawal
  (`record_id`, `tries`, `stopped`). A want withdrawal is sent by the
  exchange drive up to 5 tries; offering rows stay for the home exchange and
  are never deleted.
- **Facet:** a count of the matching offerings for each value of one
  attribute or each sub-category. A browse answer carries facets so a client
  can show filter choices with numbers. Each facet ignores its own filter, so
  a person sees the other choices without removing the one they picked. The
  counts are the source's claim; the client checks the offerings themselves.

## EEP terms

- **Earnest effort promise (EEP):** a signed record from one participant promising an earnest effort to accept its face value (in minor units of one currency) against the issuer's active offerings before its expiry. Not to confuse with a payment, a crypto token, or an investment.
- **Issuer:** the participant whose `obligation` service signs and issues EEP versions and answers demands, claims, and splits. Not to confuse with a central bank or a custodian.
- **Holder:** the participant named by the latest issuer-signed version of an EEP as holding that promise. Only the issuer can change the holder by a reissue. Not to confuse with a bearer of an unsigned token.
- **Version (and live, closing version):** one signed record in an EEP's history, numbered from 1 upward and chained to its prior record; version 1 or a live version holds open value until a closing version ends it (returned, split, or expired past life). Not to confuse with a quote revision.
- **Redemption:** an agreement where a holder returns a live EEP (`eep-return`) against goods, services, or a change EEP offered by the issuer. Not to confuse with a refund.
- **Claim (and claim round):** an issuer-side fence lock (`obligation.claim`) taken on `(eep_id, version)` with a monotonic round number when quoting or accepting an `eep-return`, stopping concurrent deals from spending the same EEP twice. Not to confuse with a scheduling slot reservation.
- **Set-off:** one bilateral agreement where two parties who hold each other's live EEPs in the same currency return them together. Not to confuse with multi-party clearing.
- **Reinstatement:** an issuer-signed new version giving value back to the holder when a redemption's delivery ended unconfirmed and the issuer made no delivery claim. Not to confuse with a brand-new `eep-issue` agreement.
- **Change EEP:** a new smaller EEP issued in the same agreement when the redeemed EEP's face value is greater than the price of the goods or services bought. Not to confuse with a split requested outside a deal.
- **Split:** a holder-requested issuer step that writes a closing version on one live EEP and issues 2 to 16 smaller parts adding up to the same face value in one atomic step. Not to confuse with an unacknowledged partial copy.
- **Endorsement:** a holder-signed record (`eep-endorsement`) that names one EEP version and a new holder, with an agreement, a commitment, a part value for a partial transfer, an end time and the refusals of earlier endorsements. It alone moves nothing; the issuer must reissue.
- **Reissue:** the issuer-signed next version of an EEP with a new holder and cause `transferred`, or a closing `split` with two parts for a partial transfer. The issuer signs at most one reissue per version.
- **Refusal (reissue):** a signed `eep-reissue-refusal` with one allowed reason (`double-spend`, `eep-claimed`, `eep-expired`, `eep-not-transferable`), or `version-unknown` or `endorsement-ended`. The holder's node uses it to pass the EEP again.
- **Transfer lock:** the holder-side rows `lock:`/`lockuse:`/`lockfree:`/`lockanswer:` for one version and round. They stop the node from endorsing, returning, demanding, splitting or asking to make transferable while a transfer is waiting, and they keep the signed endorsement after the deal ends.
- **Transfer commitment (`eep-transfer`):** a deal commitment in which the old holder gives an EEP version to the new holder. The old holder locks and endorses it; the issuer reissues it or refuses. Its states are `promised`, `endorsed`, `reissued` or `refused`, with `cancelled` and `ended-unconfirmed` ends. `awaited-not-settled` and `transfer-not-done` are the cancel reasons; `not-endorsed` and `no-answer-seen` are the unconfirmed reasons.
- **Double spend:** two different endorsements of one EEP version by one holder. It is a proof against the holder when the two were in force at one time, or when the issuer used one, and neither names a refusal of the other.
- **Countersign for an endorsement:** another person's reissue request, a mailbox's stored time or the issuer's version or refusal that names the endorsement. It keeps the endorsement valid after its signing key is marked compromised.
- **Demand:** a signed request sent by a holder over the wire to the issuer's obligation address asking to redeem an EEP against an active offering, waiting in the issuer's mailbox if offline. Not to confuse with a legal demand notice or an enquiry inside an open chat.
- **Decline (person vs coded):** an answer refusing a demand (`eep-decline`); a person writes an optional free-text reason, while the issuer's node sends a fixed error code (`eep-expired`, `eep-closed`, `eep-claimed`, etc.) for automatic refusals. Not to confuse with an agreement `deal-decline`.
- **Redemption notice:** the fixed 7-day window (`answer_by_secs`) from a demand's signing time during which the issuer should quote or decline it. Not to confuse with a quote expiry.
- **Obligation address:** the service DID (`did:key`) of a participant's deployed `obligation` service, published so holders can reach it over the wire without a conversation. Not to confuse with a person's master DID or shop address.
- **Deposit proof:** a bundle containing the mailbox's signed `stored` receipt, the message seed, the plaintext, and the receiver's signed service record so a third party can verify what was deposited and when. Not to confuse with a receiver's `delivered` receipt.
- **Known restore and catch-up:** a backup timestamp recorded at `obligation.import` (`restore:`), letting a restored issuer accept a holder's genuine post-backup version while refusing pre-backup or forked records. Not to confuse with a snapshot replay on `transaction`.
- **Fork:** two different issuer-signed records carrying the same `(eep_id, version)`; the node records both and warns without dropping either claim. Not to confuse with a `quote-superseded` revision.
- **Outstanding and stated total:** the sum of live EEP face values in each currency at a point in time, shown on the issuer's wallet as "stated by you" and included in statement exports. Not to confuse with a bank balance or settled money total.
- **Per-issuer limit:** a private maximum face-value total a holder sets per issuer and currency in the Hub; a quote that crosses it warns before acceptance without blocking. Not to confuse with a hard credit limit on the issuer's node.
- **Revocation effective time (`retired` and `compromised`):** the timestamp on a master anchor's `RevokedKey` entry saying when revocation begins (`retired` trusts prior self-signed times; `compromised` rejects prior signer times without a third-party countersign). Not to confuse with when the key was originally issued.
- **Countersign:** a third-party time attestation (such as another party's `eep-acknowledgement` or a mailbox's signed `stored` receipt inside a deposit proof) dated before a key's `compromised` effective time so earlier records still count. Not to confuse with both parties signing a quote receipt half.
