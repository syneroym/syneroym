---
status: draft
living-docs-touched:
  - docs/system-architecture.md
  - docs/system-requirements-spec.md
  - docs/roym-integrated-experience-spec.md
  - docs/developer-guide.md
  - docs/TERMINOLOGY.md
  - docs/planning/traceability-matrix.md
  - docs/planning/deferred-backlog.md
demo:
  - crates/substrate/tests/e2e/demo/25-roym-chat-offline.spec.ts
---
# Conversation first contact with an offline receiver

*Reader: developers who build the Conversation capability, the deploy path and Roym's `conversation` service, and the project owner, who answers the questions under [Open questions](#open-questions).*

Today a first message reaches a peer only when both nodes are online at the same time. After this change, a person can send the first message to a peer whose phone is asleep. The message waits at the peer's mailbox and arrives when the phone wakes. The receiver sees a first message from a stranger as a **message request**, and chooses **Allow** or **Block as spam**, as in WhatsApp.

The owner chose the way on 2026-12-16: a **published prekey bundle** in the service record. The owner also asked for a simple design: spam control by allow or block is enough, with no extra machinery in the crypto layer.

## Terms

- **Conversation:** the host capability for 1:1 and group messages between services (`syneroym:conversation`, `crates/conversation`). It encrypts with Olm (X3DH key agreement and the Double Ratchet) from the `vodozemac` crate ([ADR-0013](../../../decisions/0013-p2p-messaging-architecture.md)).
- **Session:** the encryption state two services share for their 1:1 messages. The sender creates it from the receiver's prekey bundle.
- **Prekey bundle:** the public keys a sender needs to create a session: the receiver's Conversation signing key (`sig_key`), its Olm identity key, one more Curve25519 key, and a signature over the three ([`crypto.rs:55`](../../../../crates/conversation/src/crypto.rs#L55)).
- **One-time key:** a key the receiver uses for one session only, and deletes after the first message.
- **Fallback key:** a key that many senders may use. The receiver keeps it until it is replaced.
- **Pre-key message:** an Olm message that also carries what the receiver needs to create the session: the sender's keys and the name of the receiver's key it used. A sender sends pre-key messages until it reads the receiver's first answer. After that it sends normal Olm messages.
- **Published bundle:** a prekey bundle in the service record, with the fallback key in place of a one-time key. New in this change.
- **Published key:** the fallback key inside the published bundle.
- **Service record:** the signed record (`EndpointInfo`) that tells senders how to reach a service and which mailbox it uses. The member master key signs it. It must fit in 1000 bytes (a BEP44 item). It is valid for 30 days after signing (`DEFAULT_ENDPOINT_NOT_AFTER_SECS`, [`types.rs:38`](../../../../crates/core/src/dht_registry/types.rs#L38)). This document calls that time the **record lifetime**.
- **Mailbox:** a service that holds sealed calls for a receiver that sleeps. The receiver chooses it at deploy ([ADR-0026](../../../decisions/0026-receiver-chosen-mailbox.md)). Two rules of the [service mailbox change](../service-mailbox/change.md#acceptance-criteria) matter here. **R-4:** the receiver refuses a mailbox message whose send time is older than the longest mailbox time-to-live plus 24 hours. **R-7:** for that same time, the receiver remembers the idempotency key of every call it ran (its **idempotency memory**), so a call that arrives twice runs once.
- **Message request:** a first message from a sender the person has not yet allowed. It is held, not shown in the normal chat list, until the person allows or blocks the sender. New in this change.
- **EEP:** an earnest effort promise, the promise that Roym's `obligation` service writes and keeps. Its holder sends a **demand** to the issuer, and the issuer answers with a quote card.

## Problem

A message on an existing session already falls back to the receiver's mailbox. The outbox calls `call_peer_deferrable` ([`transport.rs:145`](../../../../crates/conversation/src/transport.rs#L145)), which calls the proxy's `deliver_or_deposit` ([`transport.rs:153`](../../../../crates/conversation/src/transport.rs#L153)). When the peer cannot be reached, a sealed copy goes to its mailbox ([`transport.rs:300`](../../../../crates/conversation/src/transport.rs#L300)).

The first message cannot do this. With no session, `sealed_envelope` first calls `fetch_peer_bundle` ([`transport.rs:212`](../../../../crates/conversation/src/transport.rs#L212)), which is a live `prekey-bundle` call to the peer ([`transport.rs:158`](../../../../crates/conversation/src/transport.rs#L158), [`transport.rs:164`](../../../../crates/conversation/src/transport.rs#L164)). The bundle carries a one-time key ([`crypto.rs:55`](../../../../crates/conversation/src/crypto.rs#L55)), so the sender cannot use a stored copy. A sleeping peer does not answer, so the message waits in the sender's outbox for up to 30 days, until both nodes are online at the same moment. Two phones that sleep most of the time may never get there.

Where this is tracked:

- Backlog row "Conversation first contact with an offline receiver" ([`deferred-backlog.md:416`](../../deferred-backlog.md)). Its code link (`session_to_peer`) is stale: the code is now `sealed_envelope` and `fetch_peer_bundle`.
- ADR-0026, Consequences: "A service that first meets a peer through Conversation still needs one live exchange to fetch the prekey bundle." The [service mailbox change](../service-mailbox/change.md) left it out.
- [Obligations change](../roym-obligations/change.md), open question 15 ([`change.md:1308`](../roym-obligations/change.md)): an EEP issuer's quote to an offline holder waits until the holder is online once ([`change.md:483`](../roym-obligations/change.md)). The owner decided it is a Conversation feature, not something to solve inside one Roym service. Backlog row at [`deferred-backlog.md:371`](../../deferred-backlog.md).
- [Exchange and membership change](../roym-exchange-membership/change.md) (M08F), open question 7: a bid to a wanter whose node is offline waits in the bidder's outbox, and the owner pointed at this change. (That document is on branch `docs/exchange-membership-change-doc` when this draft is written.)

## What a person sees after this change

- A person sends a first message, a quote or a bid to someone whose phone is asleep. The message shows "deposited", with the hint "The other side is offline. The message waits in their mailbox." Before this change, a first message stayed "pending".
- The person can close the app or turn the phone off. The message still arrives when the other phone wakes.
- The receiver sees the message under **Requests**: the sender's name, a short preview of the message or card, and two buttons, **Allow** and **Block as spam**.
- **Allow** moves the conversation to the normal list, with the held messages in order. Replying to the sender also counts as Allow.
- **Block as spam** adds the sender to the block list (the existing "Safety & Blocklist" screen). The request goes away, and the sender is not told.
- A fully offline first contact needs a mailbox on both sides: the receiver's for the first message, and the first sender's for the answer. When the receiver has no mailbox, the first message waits until both phones are online, as today. It is still shown as a request.

How a developer sees it work:

- `cargo nextest run -p syneroym-substrate --test conversation_first_contact_offline_e2e`: node A sends to node B while B is stopped, then A stops, then B starts. B holds the message as a request. Allowing it delivers it to the chat list.
- The demo story `25-roym-chat-offline.spec.ts` (`mise run demo`): the same steps in the Hub, with the Requests list and the Allow button. No demo story uses a mailbox or stops a node today, so this story needs new setup steps (see T8).

## Scope and non-goals

- In scope:
  - A `prekeys` field in the record of a public service that has a mailbox: the published bundle, signed by the member master with the rest of the record. `EndpointInfo` validation enforces "prekeys only with a mailbox".
  - On the receiver: one published key per service, which changes only when it is older than the record lifetime. A live `prekey-bundle` call no longer replaces it.
  - On the deployer: read the bundle with a new orchestrator verb, `conversation-prekeys`, and sign it into the record. Install a re-signed record with a new narrow verb, `update-record`. Both run once, in `certify_placed_members`, which `roymctl` and the app supervisor share.
  - On the sender: when the peer cannot be reached, create the session from the published bundle and deposit the first message. `peer_prekeys` is a new method on the `ServiceProxy` trait ([`proxy.rs:427`](../../../../crates/rpc/src/proxy.rs#L427)) and its mocks.
  - In Conversation: a `conversation.held` feed event when a message is held, so the Hub learns that a request arrived.
  - In Roym's `conversation` service and the Hub: message requests with Allow and Block as spam. The typed contracts for `conversation.allow`, `conversation.block` and `conversation.requests` go in `roym_core`, with `roym_web` contract tests and dual-build parity tests.
  - In Roym's `obligation` service: the holder opens the direct conversation with the issuer when it sends a demand, so the quote arrives as a reply, not as a request.
  - Updates to existing e2e, demo and parity tests that expect a stranger's first message to be accepted at once.
  - An amendment to ADR-0026.
- Not in scope:
  - **Knocks**: a possible later mailbox mode for a call that must return data to the sender, such as a prekey. Not this change.
  - **One-time keys given out by the mailbox.** The receiver's node could upload a batch of signed one-time keys to its mailbox, and the mailbox would give each one out once, as WhatsApp's server does. The first message would then keep full forward secrecy. It needs a mailbox call that returns data, so it waits for knocks. A record cannot do it: every reader gets the same bytes. A backlog row is added at close-out.
  - Any change in `transaction`, `exchange` or `inbox`. They send through Conversation, so they get the new path with no change. `obligation` changes only as described above.
  - Reporting spam to anyone else (a SynOrg, a reputation system). "Block as spam" is local to the person.
  - A timer for key rotation. The rotation check runs when the deployer asks for the bundle (see [The published key](#the-published-key)).
  - The limits listed under [Known limits](#known-limits), which go to the backlog. Also: restore on a new machine ([`deferred-backlog.md:244`](../../deferred-backlog.md)) and the slow first registry lookup ([`deferred-backlog.md:300`](../../deferred-backlog.md)).

## Acceptance criteria

| ID | Criterion | Test |
| --- | --- | --- |
| FC-1 | A first message to a peer whose node is stopped, and whose record has a mailbox and a published bundle, is deposited at the mailbox. The receiver gets it when its node starts, also when the sender's node is stopped by then. It arrives once. | e2e `conversation_first_contact_offline_e2e.rs` (planned) |
| FC-2 | When the peer is reachable, the first message uses a one-time key from the live call, as today. | e2e, same file |
| FC-3 | When the peer's record has no published bundle, or no record is found, the sender behaves as today: the message waits in the outbox. | unit test in `transport/tests` |
| FC-4 | A service record with a mailbox and a published bundle is at most 900 bytes, measured with DIDs of real length and a 64-character nickname. The BEP44 limit is 1000 bytes. | `dht_registry/tests.rs` (planned) |
| FC-5 | A sender uses a published bundle only when the record's signature and the bundle's own signature both verify. A record whose `prekeys` field was changed does not verify. | `dht_registry/tests.rs`, `crypto/tests` (planned) |
| FC-6 | `EndpointInfo` validation refuses a record that has `prekeys` and no `mailbox`. The registry, the peer record store and `peer_prekeys` all refuse it, because all of them call `verify`. `member_registry_record` never builds one. | `dht_registry/tests.rs`, `sdk/src/deploy/tests.rs` (planned) |
| FC-7 | A live `prekey-bundle` call never replaces the published key. Two `conversation-prekeys` calls in a row return the same bundle. A call when the published key is older than the record lifetime returns a new key. | `crypto/tests` (planned) |
| FC-8 | After one rotation, a first message on the previous published key still opens. After a second rotation, a first message on the key that is now two rotations old is refused. | `crypto/tests` (planned) |
| FC-9 | The first deploy of a service with a mailbox ends with a record that carries the published bundle. A redeploy signs once and installs a record with the bundle, with no window in which the installed record has none. The mailbox holds the new record right after `update-record`. | e2e, same file as FC-1; `control_plane` tests (planned) |
| FC-10 | `update-record` refuses a record for another service, with another mailbox, with a signing time not newer than the installed record, with `prekeys` for a service that does not import `syneroym:conversation`, or with a published key that is neither the account's current nor its previous key. | `control_plane` tests (planned) |
| FC-11 | After the receiver's first answer arrives, the sender's next message is a normal Olm message, not a pre-key message. | `crypto/tests` (planned) |
| FC-12 | A first message replayed through the mailbox or sent again directly is stored once and shown once. | e2e, same file as FC-1 |
| FC-13 | A first message from a sender with no accepted conversation is held as a request. It is not in the chat list. `conversation.requests` lists it with a preview. The Hub gets a `conversation.held` feed event. | `roym_conversation` tests, dual-build parity (planned) |
| FC-14 | Only the message that creates a request is charged against the per-sender first-contact limit. Later messages in the same request are held without a charge, up to 20. The 21st is dropped with a refusal. | `roym_conversation` tests (planned) |
| FC-15 | Allow accepts the conversation and releases its held messages in the order they arrived. Later messages from the sender arrive normally. `conversation.open` to a sender with a pending request has the same effect. | same, and the e2e |
| FC-16 | Block as spam adds the sender to the block list and drops the held messages. The conversation does not become accepted. The sender gets no refusal notice. Later messages from the sender are dropped. | same |
| FC-17 | The per-sender limit and the block list apply the same way to a message that came from the mailbox and to one that came directly. | `roym_conversation` tests (planned) |
| FC-18 | A request with no answer for 30 days is gone: its held messages, its preview and its request row. | `roym_conversation` tests (planned) |
| FC-19 | Group messages are not affected: a group message from a member is admitted as today, never held as a request. | `roym_conversation` tests (planned) |
| FC-20 | An EEP issuer's quote to a holder that sent a demand is not held as a request. It is recorded as the answer to the demand, also when the holder's node was asleep when it was sent. | `roym_obligation` tests, e2e `roym_eep_demand_mailbox_e2e.rs` (extended) |
| FC-21 | A card held as a request flows to its service after Allow, as if it had arrived then. | `roym_conversation` tests, the e2e |
| FC-22 | The Hub shows a deposited first message as "deposited", and shows a request with its preview, Allow and Block as spam. | demo story `25-roym-chat-offline.spec.ts`, Hub unit tests |

## Design

### Facts checked in the code

1. **The envelope is sealed once.** `sealed_envelope` stores the encrypted envelope, and every retry and every deposit resends the same bytes ([`transport.rs:185`](../../../../crates/conversation/src/transport.rs#L185)).
2. **A live call replaces the fallback key today.**
   - `prekey_bundle` calls `generate_fallback_key` whenever `fallback_key()` is empty ([`crypto.rs:281`](../../../../crates/conversation/src/crypto.rs#L281)).
   - In `vodozemac` 0.11.2, `fallback_key()` returns only a key that is not yet published.
   - `mark_keys_as_published` ([`crypto.rs:295`](../../../../crates/conversation/src/crypto.rs#L295)) publishes it. So the next live call makes a new fallback key.
   - `vodozemac` keeps only the current and the previous fallback key (`src/olm/account/fallback_keys.rs:75`). A published key would stop working after two live calls.
3. **The receiver needs no new code to open a session on a fallback key.** `create_inbound_session` looks in the one-time keys, then in the current and previous fallback key, and does not delete a fallback key after use (`vodozemac` `src/olm/account/mod.rs:221`; [`crypto.rs:394`](../../../../crates/conversation/src/crypto.rs#L394)).
4. **Only the member master signs the record.** `member_registry_record` builds it and signs it with the master at deploy ([`certify.rs:157`](../../../../crates/sdk/src/deploy/certify.rs#L157), [`certify.rs:189`](../../../../crates/sdk/src/deploy/certify.rs#L189)). The substrate and the mailbox only republish the signed blob.
5. **The newer signing time wins.** The peer record store replaces a record only with one signed later ([`peer_records.rs:209`](../../../../crates/router/src/peer_records.rs#L209)), and so does the registry. `EndpointInfo.generation` decides nothing: `member_registry_record` always sets it to 0 ([`certify.rs:186`](../../../../crates/sdk/src/deploy/certify.rs#L186)), and only the deploy dedup hash reads it ([`types.rs:41`](../../../../crates/control_plane/src/service/orchestration/types.rs#L41)).
6. **The Conversation store needs the service's storage key.** `store_for` loads the service data encryption key before it opens `conversation.db` ([`lib.rs:349`](../../../../crates/conversation/src/lib.rs#L349)). That key exists only after install.
7. **The mailbox republishes the record it was given.** The receiver registers again when its installed record changes ([`service.rs:76`](../../../../crates/router/src/mailbox_pull/service.rs#L76)), but only on its next pass.
8. **Two different rules say "not reachable".** The outbox's `classify` returns `Unreachable` only for `Transport`, `Timeout` and `ServiceNotFound`, and `Retry` for the rest ([`transport.rs:656`](../../../../crates/conversation/src/transport.rs#L656)). The proxy's `worth_a_deposit` also deposits on `HostMismatch` and three callee codes ([`mailbox.rs:108`](../../../../crates/router/src/proxy/mailbox.rs#L108)).
9. **The sender already reads the peer's record.** `record_of` returns the signed record from the registry or the peer record store ([`net_iroh.rs:217`](../../../../crates/router/src/net_iroh.rs#L217)). `resolve_peer` calls it and also looks up the hosting substrate ([`net_iroh.rs:293`](../../../../crates/router/src/net_iroh.rs#L293)).
10. **Replay is already handled.** R-4 bounds the age of a mailbox message, and R-7 makes the receiver run a repeated call once. A message id is stored once ([`message.rs:259`](../../../../crates/conversation/src/store/message.rs#L259)).
11. **Roym decides each new message, but has no request step.**
    - The receiving app answers each new message with accept, hold or drop (`on-message`, [`conversation.wit:324`](../../../../crates/wit_interfaces/wit/conversation/conversation.wit#L324)).
    - Roym's `on_direct_message` charges every message of a conversation that is not yet accepted against the per-sender limit, and drops it with a refusal when the limit is reached ([`inbox.rs:188`](../../../../crates/roym_conversation/src/app/inbox.rs#L188)). The limit is 3 per sender per 24 hours by default, and the receiver can change it (`ContactLimits`, [`safety.rs:27`](../../../../crates/roym_core/src/safety.rs#L27)).
    - It marks the conversation accepted before it checks the block result ([`inbox.rs:221`](../../../../crates/roym_conversation/src/app/inbox.rs#L221)).
    - `conversation.open` marks a conversation accepted and does not release held messages ([`messages.rs:186`](../../../../crates/roym_conversation/src/app/messages.rs#L186)).
12. **Held messages are hidden and silent.** `get-message`, `changes` and `search` skip incoming messages that are not accepted ([`conversation.wit:255`](../../../../crates/wit_interfaces/wit/conversation/conversation.wit#L255), [`conversation.wit:278`](../../../../crates/wit_interfaces/wit/conversation/conversation.wit#L278)), and no verb lists held ones. The guest sees the body only inside `on_message`. Conversation announces a message only when it becomes visible ([`lib.rs:241`](../../../../crates/conversation/src/lib.rs#L241)).
13. **Held messages can be released and expire.** `readmit` sets held messages back to undecided, and the next pass calls `on_message` again ([`conversation.wit:268`](../../../../crates/wit_interfaces/wit/conversation/conversation.wit#L268)). That pass reads undecided messages ordered by `next_notify_at` only, with no tie-break ([`message.rs:576`](../../../../crates/conversation/src/store/message.rs#L576)). A held message is dropped after 30 days (`max_held_age_secs`, [`store.rs:106`](../../../../crates/conversation/src/store.rs#L106)).
14. **An EEP holder has the issuer's conversation address.** The offering that a demand names carries the issuer's `conversation_address` under the issuer's signature ([`intent.rs:204`](../../../../crates/roym_core/src/intent.rs#L204)). A direct conversation id comes from the two addresses ([`host_impl.rs:35`](../../../../crates/conversation/src/host_impl.rs#L35)). Today the holder never opens that conversation ([`demand.rs:45`](../../../../crates/roym_obligation/src/app/demand.rs#L45)), but the issuer does when it quotes ([`demand.rs:85`](../../../../crates/roym_transaction/src/app/quote_ops/demand.rs#L85)). `demand.answered` dates the answer at the time it is filed ([`demand.rs:338`](../../../../crates/roym_obligation/src/app/demand.rs#L338)), and the holder's view calls a later answer `answered-late` ([`requests.rs:468`](../../../../crates/roym_core/src/eep/requests.rs#L468)).

### The published bundle in the record

`EndpointInfo` gets one optional field, `prekeys`, beside `mailbox` ([`types.rs:109`](../../../../crates/core/src/dht_registry/types.rs#L109)). Its type is a new shared `PublishedPrekeys` in `syneroym-core`:

```json
"prekeys": {
  "sig_key": "<z-base-32, 32 bytes>",
  "identity_key": "<z-base-32, 32 bytes>",
  "fallback_key": "<z-base-32, 32 bytes>",
  "signature": "<z-base-32, 64 bytes>"
}
```

- It holds the same keys as Conversation's `PrekeyBundle`, with the fallback key in place of the one-time key. The encoding is different: `PrekeyBundle` serializes each key as a JSON array of numbers, and the record uses z-base-32 text. The size estimate below holds only for z-base-32. Conversation converts `PublishedPrekeys` to a `PrekeyBundle` and checks it with the same `begin_session` code as a live bundle ([`crypto.rs:305`](../../../../crates/conversation/src/crypto.rs#L305)).
- The record's signature covers it, so only the member master can set it.
- **Prekeys only with a mailbox.** `EndpointInfo` validation, which `verify` runs ([`types.rs:150`](../../../../crates/core/src/dht_registry/types.rs#L150)), refuses a record with `prekeys` and no `mailbox`. So the registry, the peer record store and `peer_prekeys` agree on it. `member_registry_record` also never builds one. `update-record` checks that the service imports `syneroym:conversation` (see [Deploy](#deploy)).
- It is omitted when absent. The product is not released, so there is no migration.

**Size**, estimated with DIDs of real length: today's service record with a mailbox is about 425 bytes. With `prekeys` it is about 760 bytes, or about 840 bytes with a 64-character nickname. That leaves about 160 bytes below the 1000-byte limit. FC-4 asserts at most 900 bytes, so a later field that eats the margin fails a test.

### The published key

The published key is the Olm account's fallback key. It must be inside the account, because the receiver opens sessions only from keys in the account (fact 3).

- The live `prekey-bundle` verb stops calling `generate_fallback_key`. It serves one-time keys only.
- The public half of the published key and its **creation time** are stored in `conversation.db`, because `vodozemac` stops returning the key once it is published.
- **`conversation-prekeys(service_id)`** is a new orchestrator verb. It has the same access check as `deploy`: only a caller allowed to deploy the service may call it. It returns the published bundle, and it is idempotent: two calls return the same bundle. It creates the key on the first call.
- **Rotation happens only at call time, and only when the published key is older than the record lifetime (30 days).** Then the call makes a new key and returns it. No timer runs on the node.
- `vodozemac` keeps the previous key, so a sender that read an older record can still reach the receiver (FC-8).
- **What this guarantees.** A key is current for at least 30 days. It stays as the previous key until the next rotation, which is at least 30 days later. So a key stays in the account until it is at least 60 days old. Every record that names a key was signed while the key was current, so it expires before the key is dropped. A retry, a half-failed deploy or an app supervisor re-apply no longer rotates the key, because the verb is idempotent.

### Deploy

The deployer gets the bundle from the substrate and signs it into the record. The work is done once, in `certify_placed_members` ([`certify.rs:231`](../../../../crates/sdk/src/deploy/certify.rs#L231)). `roymctl` and the app supervisor ([`bindings.rs:216`](../../../../crates/app_supervisor/src/service/bindings.rs#L216)) both call it.

- **First deploy: two steps.** `conversation.db` cannot be opened before install (fact 6), so the first record cannot carry the bundle.
  1. Install with the record as today, without `prekeys`.
  2. Call `conversation-prekeys`, sign a new record with the bundle, and install it with a new narrow verb, `update-record`.
- **Redeploy: one step.** The service is already installed, so the deployer calls `conversation-prekeys` first and signs one record with the bundle. No installed record is ever without the bundle.
- **`update-record` checks** that the record:
  - names the installed service and the installed mailbox;
  - verifies (signature and `prekeys`-with-`mailbox` rule);
  - is signed later than the installed record;
  - carries `prekeys` only for a service that imports `syneroym:conversation`;
  - names a published key that is the account's current or previous key.
- **The newer signing time wins** everywhere (fact 5). The plan does not use `generation`. A deployer whose clock runs behind signs a record that loses to the installed one. `update-record` refuses it with a clear error, and a test covers this case.
- `prekeys` joins `stable_registry_certificate_for_hash` ([`types.rs:41`](../../../../crates/control_plane/src/service/orchestration/types.rs#L41)), so a redeploy with a new key is not skipped as a no-op. Because `conversation-prekeys` is idempotent, a re-apply with the same key still hashes the same and stays a no-op.
- After `update-record`, the substrate registers the service at its mailbox again at once (fact 7), so the mailbox republishes the record with the bundle. The e2e checks that the mailbox's record has `prekeys`.

### Sender path

Only the "no session" branch of `sealed_envelope` changes:

1. Read the peer's published bundle with a new proxy method, `peer_prekeys(service_id)`. It uses `record_of` (fact 9), not `resolve_peer`, because this path does not need the substrate lookup. It returns the bundle only when the record verifies.
2. Make the live `prekey-bundle` call, as today. When a published bundle exists, the call waits at most 5 seconds. Without one it keeps today's timeout, because there is no other way to reach the peer.
3. If the live call works, create the session with the one-time key, as today.
4. If it fails with an error that means "not reachable", and there is a published bundle, create the session from the published bundle. Seal and store the envelope as today. `deliver_one` then deposits it through `call_peer_deferrable`.
5. Otherwise return the live call's disposition, as today.

"Not reachable" is one shared predicate: the proxy's `worth_a_deposit` ([`mailbox.rs:108`](../../../../crates/router/src/proxy/mailbox.rs#L108)). The outbox's `classify` uses it too (fact 8), so a peer that the proxy would deposit for is also a peer this path builds a session for.

The live call comes first, because a one-time key gives the first message full forward secrecy.

### Message requests (Roym)

This is the WhatsApp-style spam control, in Roym's `conversation` service and the Hub.

- **Unknown sender:** a sender whose direct conversation is not yet accepted.
- **A new request.** In `on_direct_message`, the first message from an unknown sender first passes the block check. Then it is charged once against the per-sender limit. If the limit allows it, Roym writes a request row and answers `hold("request")`. The conversation is not marked accepted (fact 11 shows today's order, which this change fixes).
- **The preview.** At hold time, Roym stores a short preview in the request row: the sender's address and profile name when known, the content type, and the first 200 characters of the text or a one-line card summary. The Hub cannot read a held message any other way (fact 12).
- **Later messages in a request** are held with no charge, up to 20 per request. The 21st and later are dropped with a refusal. On the direct path the sender gets that refusal. On the mailbox path the sender learns nothing, as for every refusal there.
- **The Hub learns of a request** through a new `conversation.held` feed event. Conversation announces it when a message becomes held, with the conversation id and no content. The messages screen already reloads on any `conversation.*` event.
- **`conversation.requests`** (owner-only) lists the request rows with their previews.
- **Allow** (`conversation.allow`, owner-only): mark the conversation accepted, delete the preview, and call `readmit(conversation, ["request"])`. The held messages pass `on_message` again and appear. `conversation.open` to a sender with a pending request does the same, so the person's own reply counts as Allow.
- **Order.** The readmit pass orders undecided messages by `next_notify_at`, then by `rowid`, so held messages appear in the order they arrived (fact 13).
- **Block as spam** (`conversation.block`, owner-only): add the sender to the existing block list, delete the request row and its preview, and call `readmit`. The block check now drops the held messages, before any other step, so the conversation is never marked accepted. No refusal notice goes to the sender, as for a block today.
- **Expiry.** Conversation drops held messages after 30 days. Roym deletes a request row whose newest held message is older than that when `conversation.requests` runs, so no timer is needed.
- **Cards.** A card held as a request (a bid, a quote) reaches its service after Allow, through the normal card path, as if it had arrived then.
- **Groups** are not affected. `on_group_message` keeps its own rules.

This works the same for a direct first message and a deposited one. It also gives the rest of the design its safety: anyone can reach a sleeping person's mailbox, but a stranger's message is only a request until the person allows it.

### Quotes that answer a demand

An EEP holder asks for a quote when it sends a demand. Without a change, the issuer's quote would be a first contact and would wait as a request. The holder's view would then show the demand as `answered-late` or `unanswered`, because `demand.answered` dates the answer when it is filed (fact 14).

- **The fix:** `demand.send` calls `conversation.open` with the `conversation_address` of the offering the demand names. The holder has it under the issuer's signature (fact 14). The issuer quotes from the same address, so the quote arrives in an accepted conversation and is not held. The issuer's side already opens the conversation when it quotes.
- **T7 checks first** that the address in the offering is the one the issuer's quote comes from, in every deployment shape a test covers.
- **Fallback, only if that check fails:** `demand.answered` dates the answer by the time Conversation received the card. That time comes from the holder's own clock, so the sender cannot forge it.

### Forward secrecy of the first message

**What is weaker.** On the live path, the receiver deletes the one-time key after the first message. A person who later copies the receiver's stored keys cannot read that message. On the published path, the published key stays in the account for at least 60 days. During that time, a person who recorded the sealed first message and later copies the receiver's stored keys can read it. This covers every message the sender seals before it **receives** the receiver's first answer, not before the receiver sends it.

**Who can force it.** An attacker who makes the live call fail, for example by blocking the network for a few seconds, can force the sender onto the published path. The sealed envelope is kept for every retry (fact 1), so a retry never goes back to a one-time key.

**How the session upgrades.** The receiver's first answer carries a new ratchet key. When the sender reads it, the Double Ratchet makes a new key exchange with fresh keys, and every later message no longer depends on the published key. No new code is needed. FC-11 checks it. A blocked sender never gets an answer, but then the person has no conversation to protect.

The owner accepts this weaker window for the first messages in exchange for reaching a sleeping phone. ADR-0026 amendment A3 records it.

### When the record has no bundle

The sender does what it does today. The live call fails, the outbox defers the row, and the message waits up to 30 days until both nodes are online. This covers a peer with no mailbox, a service deployed before this change, and a record that cannot be found or does not verify.

### Known limits

These go to the backlog with this change:

- **Simultaneous first contact.** If A and B each send a first message to the other before either reads the other's, both replace their outbound session with the inbound one, and neither can read the other afterwards. Today the window is one round trip. With the mailbox it is a whole offline period. A test shows the failure. A later fix: both sides keep the session with the lower session id. (Updates [`deferred-backlog.md:271`](../../deferred-backlog.md).)
- **No global cap on pending requests.** The per-sender limit does not bound a flood from many fresh identities.
- **A quote that expires while it waits for Allow** shows as expired.
- **No cross-check of a card's signed time against the time it was received.**
- **A key two rotations old.** A first message sealed on a record late in its life, and opened only after the key has been replaced twice, cannot be opened. Through the mailbox the sender gets no refusal, and its session never gets an answer.

### Who uses it

- **M08F:** a bid to a wanter on a sleeping phone ([exchange and membership](../roym-exchange-membership/change.md), open question 7).
- **M08E:** an EEP issuer's quote to an offline holder ([obligations](../roym-obligations/change.md), open question 15).
- A bid from a new party reaches the wanter as a request (see [open question 2](#open-questions)). A quote that answers a demand does not (see [Quotes that answer a demand](#quotes-that-answer-a-demand)).

## Open questions

1. **How does the deployer get the bundle at the first deploy?**
   - (a) Two steps: install, then `conversation-prekeys` and `update-record` (as described in [Deploy](#deploy)).
   - (b) The substrate creates the service's Olm account before install, at `resolve-instance-identity`, and returns the bundle with the instance key. One signing, but identity resolution then depends on one capability, and the storage key must exist before install.

   Recommendation: (a). `update-record` is also the verb that backlog rows 152 and 170 are missing.

   **Decided 2026-12-16, owner:** as recommended.

2. **Is a bid or a quote card from a new party also a request?** The wanter published the want and asked for bids. The holder sent the demand and asked for a quote.
   - (a) Yes. Every first message from an unknown sender is a request. The request shows the card, so the person sees the bid and can allow it. Simplest.
   - (b) No. A card that answers something the person published or sent (a want, a demand) is accepted at once. Plain chat from a stranger is still a request.

   Recommendation: (a) for this change, because it is one rule. If wanters find many bids tiring to allow one by one, (b) can follow as a Roym change.

   **Decided 2026-12-16, owner:** as recommended. A quote that answers a demand is not a first message after this change, because the holder opens the conversation when it sends the demand.

3. **Hold a stranger's message, or deliver it with Block beside it?**
   - (a) Hold it as a request until the person presses Allow (this document's design).
   - (b) Deliver it to the chat list at once, with Block and Report beside it, as WhatsApp does.

   Recommendation: (a). A stranger can now reach a sleeping person through the mailbox, so the person decides before the message joins the chat list. Question 2 assumes (a).

   **Decided 2026-12-16, owner:** as recommended.

## Tasks

- [ ] T0: this document reviewed; open questions decided.
- [ ] T1: ADR-0026 amendment A3: first contact through the mailbox, and the weaker first-message forward secrecy.
- [ ] T2: `PublishedPrekeys` and `prekeys` in `EndpointInfo`, the "prekeys only with a mailbox" check in validation, and the size test with DIDs of real length (FC-4, FC-5, FC-6).
- [ ] T3: receiver keys: the live verb stops replacing the fallback key; the published key with its creation time; `conversation-prekeys` with the rotation rule (FC-7, FC-8).
- [ ] T4: deploy: `update-record` with its checks, both steps in `certify_placed_members`, `prekeys` in the dedup hash, the mailbox re-register after `update-record`, and a test for a deployer clock that runs behind (FC-9, FC-10).
- [ ] T5: sender: `peer_prekeys` on the `ServiceProxy` trait, its implementation over `record_of`, and its mocks; the shared "not reachable" predicate; the 5-second live call; the "no session" branch of `sealed_envelope` (FC-1, FC-2, FC-3, FC-11, FC-12).
- [ ] T6: message requests: the `conversation.held` event in Conversation; the `rowid` tie-break; in Roym, `hold("request")`, the charge once per request, the per-request cap, the preview, `conversation.requests`, `conversation.allow`, `conversation.block`, `conversation.open` as Allow, expiry cleanup, and the typed contracts in `roym_core` with `roym_web` contract and parity tests; the Hub Requests list (FC-13 to FC-19, FC-21, FC-22).
- [ ] T7: quotes: check that the offering's `conversation_address` is the one the quote comes from; `demand.send` opens the conversation; the fallback only if the check fails (FC-20).
- [ ] T8: tests: the e2e with `common::mailbox_world`, a test that shows the simultaneous first contact failure, updates to existing e2e, demo and parity tests that expect a stranger's first message to be accepted at once, and the demo story `25-roym-chat-offline.spec.ts` with new setup steps for a mailbox node and a stopped node.
- [ ] T9: close-out (below).

## Decisions

- **D-FC-1 (2026-12-16, owner):** `conversation-prekeys` is read-only and idempotent. It rotates the key only when the key is older than the record lifetime, at call time. `update-record` accepts only the current or previous key.
- **D-FC-2 (2026-12-16, owner):** only the message that creates a request is charged against the per-sender limit. Later messages are held with no charge, up to 20 per request.
- **D-FC-3 (2026-12-16, owner):** the person's own message to a sender with a pending request counts as Allow.
- **D-FC-4 (2026-12-16, owner):** the holder opens the conversation when it sends a demand, so the quote is a reply. Dating the answer by the received time is the fallback.
- **D-FC-5 (2026-12-16, owner):** simultaneous first contact, a global cap on pending requests, a quote that expires while it waits for Allow, and a time cross-check of cards go to the backlog.

## Deviations

## Close-out

Before merge, update the living docs so they describe the result. Then set `status: done` and fill in `living-docs-touched` and `demo`. Expected changes:

- `docs/system-architecture.md`: a first message may go through the mailbox; the record carries a published bundle; `update-record`.
- `docs/system-requirements-spec.md`: offline first contact and message requests.
- `docs/roym-integrated-experience-spec.md`: the Requests list, Allow and Block as spam.
- `docs/developer-guide.md`: the service record fields and the deploy steps.
- `docs/TERMINOLOGY.md`: published bundle, published key, message request.
- `docs/planning/traceability-matrix.md`: the `FC-*` rows.
- `docs/planning/deferred-backlog.md`:
  - Move "Conversation first contact with an offline receiver" to "Recently resolved".
  - Update row 152 (`not_after` renewal) and row 170 (visibility change): `update-record` now installs a re-signed record without a reinstall. Say what is still missing.
  - Update row 371 ("A demand carries no prekey bundle") with what this change did, but do not close it yet.
  - Add rows for one-time keys given out by the mailbox, and for a first message on a key two rotations old.
  - Check that the rows for the [known limits](#known-limits) still match the result.
- [Obligations change](../roym-obligations/change.md): answer open question 15 with a link to this change.

Record anything postponed in [deferred-backlog.md](../../deferred-backlog.md).
