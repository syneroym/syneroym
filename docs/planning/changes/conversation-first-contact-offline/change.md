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
- **Published bundle:** a prekey bundle in the service record, with the fallback key in place of a one-time key. New in this change.
- **Service record:** the signed record (`EndpointInfo`) that tells senders how to reach a service and which mailbox it uses. The member master key signs it. It must fit in 1000 bytes (a BEP44 item).
- **Mailbox:** a service that holds sealed calls for a receiver that sleeps. The receiver chooses it at deploy ([ADR-0026](../../../decisions/0026-receiver-chosen-mailbox.md)).
- **Message request:** a first message from a sender the person has not yet allowed. It is held, not shown in the normal chat list, until the person allows or blocks the sender. New in this change.

## Problem

A message on an existing session already falls back to the receiver's mailbox. The outbox calls `call_peer_deferrable` ([`transport.rs:145`](../../../../crates/conversation/src/transport.rs#L145)), which calls the proxy's `deliver_or_deposit` ([`transport.rs:153`](../../../../crates/conversation/src/transport.rs#L153)). When the peer cannot be reached, a sealed copy goes to its mailbox ([`transport.rs:300`](../../../../crates/conversation/src/transport.rs#L300)).

The first message cannot do this. With no session, `sealed_envelope` first calls `fetch_peer_bundle` ([`transport.rs:212`](../../../../crates/conversation/src/transport.rs#L212)), which is a live `prekey-bundle` call to the peer ([`transport.rs:158`](../../../../crates/conversation/src/transport.rs#L158), [`transport.rs:164`](../../../../crates/conversation/src/transport.rs#L164)). The bundle carries a one-time key ([`crypto.rs:55`](../../../../crates/conversation/src/crypto.rs#L55)), so the sender cannot use a stored copy. A sleeping peer does not answer, so the message waits in the sender's outbox for up to 30 days, until both nodes are online at the same moment. Two phones that sleep most of the time may never get there.

Where this is tracked:

- Backlog row "Conversation first contact with an offline receiver" ([`deferred-backlog.md:415`](../../deferred-backlog.md)). Its code link (`session_to_peer`) is stale: the code is now `sealed_envelope` and `fetch_peer_bundle`.
- ADR-0026, Consequences: "A service that first meets a peer through Conversation still needs one live exchange to fetch the prekey bundle." The [service mailbox change](../service-mailbox/change.md) left it out.
- [Obligations change](../roym-obligations/change.md), open question 15 ([`change.md:1308`](../roym-obligations/change.md)): an EEP issuer's quote to an offline holder waits until the holder is online once ([`change.md:483`](../roym-obligations/change.md)). The owner decided it is a Conversation feature, not something to solve inside one Roym service. Backlog row at [`deferred-backlog.md:370`](../../deferred-backlog.md).
- [Exchange and membership change](../roym-exchange-membership/change.md) (M08F), open question 7: a bid to a wanter whose node is offline waits in the bidder's outbox, and the owner pointed at this change. (That document is on branch `docs/exchange-membership-change-doc` when this draft is written.)

## What a person sees after this change

- A person sends a first message, a quote or a bid to someone whose phone is asleep.
- The message shows "deposited", with the hint "The other side is offline. The message waits in their mailbox." Later messages already show this today. Before this change, a first message stayed "pending".
- The person can close the app or turn the phone off. The message still arrives when the other phone wakes.
- The receiver sees the message under **Requests**, with the sender's name and the message. Two buttons: **Allow** and **Block as spam**.
- **Allow** moves the conversation to the normal list. Later messages from that sender arrive normally.
- **Block as spam** adds the sender to the block list (the existing "Safety & Blocklist" screen). The request goes away, and the sender is not told.
- When the receiver has no mailbox, the first message waits until both phones are online, as today. It is still shown as a request.
- The receiver's answer goes to the first sender's mailbox when the first sender is asleep. So a first contact that works with neither phone ever online at the same time needs a mailbox on both sides.

How a developer sees it work:

- `cargo nextest run -p syneroym-substrate --test conversation_first_contact_offline_e2e`: node A sends to node B while B is stopped, then A stops, then B starts. B holds the message as a request. Allowing it delivers it to the chat list.
- The demo story `25-roym-chat-offline.spec.ts` (`mise run demo`): the same steps in the Hub, with the Allow button.

## Scope and non-goals

- In scope:
  - A `prekeys` field in the record of a public service that has a mailbox: the published bundle, signed by the member master with the rest of the record.
  - On the receiver: one stable fallback key for the published bundle. A live `prekey-bundle` call no longer replaces it.
  - On the deployer: read the bundle from the substrate and sign it into the record.
  - On the sender: when the live call fails because the peer cannot be reached, create the session from the published bundle and deposit the first message.
  - In Roym's `conversation` service and the Hub: message requests with Allow and Block as spam.
  - An amendment to ADR-0026.
- Not in scope:
  - **Knocks** (a later, separate mailbox mode for calls that return data). Not this change.
  - **One-time keys given out by the mailbox.** The receiver's node could upload a batch of signed one-time keys to its mailbox, and the mailbox would give each one out once, as WhatsApp's server does. The first message would then keep full forward secrecy. It needs a mailbox call that returns data, so it waits for knocks. A record cannot do it: every reader gets the same bytes. A backlog row is added at close-out.
  - Any change in `transaction`, `obligation`, `exchange` or `inbox`. They send through Conversation, so they get the new path with no change.
  - Reporting spam to anyone else (a SynOrg, a reputation system). "Block as spam" is local to the person.
  - Timed rotation of the published key. The key changes only when the record is signed again (see [The published key](#the-published-key)).
  - Simultaneous first contact from both sides ([`deferred-backlog.md:271`](../../deferred-backlog.md)), restore on a new machine ([`deferred-backlog.md:244`](../../deferred-backlog.md)), renewing a record without a redeploy ([`deferred-backlog.md:152`](../../deferred-backlog.md)), and the slow first registry lookup ([`deferred-backlog.md:299`](../../deferred-backlog.md)).

## Acceptance criteria

| ID | Criterion | Test |
| --- | --- | --- |
| FC-1 | A first message to a peer whose node is stopped, and whose record has a mailbox and a published bundle, is deposited at the mailbox. The receiver gets it when its node starts, also when the sender's node is stopped by then. It arrives once. | e2e `conversation_first_contact_offline_e2e.rs` (planned) |
| FC-2 | When the peer is reachable, the first message uses a one-time key from the live call, as today. | e2e, same file |
| FC-3 | When the peer's record has no published bundle, or no record is found, the sender behaves as today: the message waits in the outbox. | unit test in `transport/tests` |
| FC-4 | A service record with a mailbox and a published bundle fits in 1000 bytes, measured with DIDs of real length and a 64-character nickname. | `dht_registry/tests.rs` (planned) |
| FC-5 | A sender uses a published bundle only when the record's signature and the bundle's own signature both verify. A record whose `prekeys` field was changed does not verify. | `dht_registry/tests.rs`, `crypto/tests` (planned) |
| FC-6 | A live `prekey-bundle` call never replaces the published fallback key. After any number of live calls, a first message on the published bundle still opens. | `crypto/tests` (planned) |
| FC-7 | After the receiver's first answer arrives, the sender's next message is a normal Olm message, not a pre-key message. | `crypto/tests` (planned) |
| FC-8 | A first message from a sender with no accepted conversation is held as a request. It is not in the chat list. | `roym_conversation` tests, dual-build parity (planned) |
| FC-9 | Allow accepts the conversation and releases its held messages in order. Later messages from the sender arrive normally. | same, and the e2e |
| FC-10 | Block as spam adds the sender to the block list and drops the held messages. The sender gets no refusal notice. Later messages from the sender are dropped. | same |
| FC-11 | The existing per-sender first-contact limit and the block list apply the same way to a message that came from the mailbox and to one that came directly. | `roym_conversation` tests (planned) |
| FC-12 | The Hub shows a deposited first message as "deposited", and shows a request with Allow and Block as spam. | demo story `25-roym-chat-offline.spec.ts`, Hub unit tests |

## Design

### Facts checked in the code

1. **The envelope is sealed once.** `sealed_envelope` stores the encrypted envelope, and every retry and every deposit resends the same bytes ([`transport.rs:185`](../../../../crates/conversation/src/transport.rs#L185)).
2. **A live call replaces the fallback key today.** `prekey_bundle` calls `generate_fallback_key` whenever `fallback_key()` is empty ([`crypto.rs:281`](../../../../crates/conversation/src/crypto.rs#L281)). In `vodozemac` 0.11.2, `fallback_key()` returns only a key that is not yet published, and `mark_keys_as_published` ([`crypto.rs:295`](../../../../crates/conversation/src/crypto.rs#L295)) publishes it. So every live call makes a new fallback key. `vodozemac` keeps only the current and the previous one (`src/olm/account/fallback_keys.rs:75`). A published key would stop working after two live calls.
3. **The receiver needs no new code to open a session on a fallback key.** `create_inbound_session` looks in the one-time keys, then in the current and previous fallback key, and does not delete a fallback key after use (`vodozemac` `src/olm/account/mod.rs:221`; [`crypto.rs:394`](../../../../crates/conversation/src/crypto.rs#L394)).
4. **Only the member master signs the record.** `member_registry_record` builds it and signs it with the master at deploy ([`certify.rs:157`](../../../../crates/sdk/src/deploy/certify.rs#L157), [`certify.rs:189`](../../../../crates/sdk/src/deploy/certify.rs#L189)). The substrate and the mailbox only republish the signed blob.
5. **Record size.** The size test ([`tests.rs:387`](../../../../crates/core/src/dht_registry/tests.rs#L387)) uses a short fake `substrate_id` ([`tests.rs:12`](../../../../crates/core/src/dht_registry/tests.rs#L12)), so it measures about 40 bytes less than a real record.
6. **The sender already reads the peer's record.** `resolve_peer` returns the signed record and its mailbox ([`net_iroh.rs:180`](../../../../crates/router/src/net_iroh.rs#L180), [`net_iroh.rs:293`](../../../../crates/router/src/net_iroh.rs#L293)).
7. **Replay is already handled.** A mailbox message older than the longest mailbox time-to-live plus 24 hours is refused, and the receiver's idempotency memory lasts that long (service mailbox R-4, R-7). A message id is stored once ([`message.rs:259`](../../../../crates/conversation/src/store/message.rs#L259)).
8. **Roym already has spam controls, but no request step.** The receiving app decides each new message: accept, hold or drop (`on-message`, [`conversation.wit:324`](../../../../crates/wit_interfaces/wit/conversation/conversation.wit#L324)). Roym's `on_direct_message` checks the block list and a per-sender limit, then accepts the first message at once ([`inbox.rs:167`](../../../../crates/roym_conversation/src/app/inbox.rs#L167), [`inbox.rs:221`](../../../../crates/roym_conversation/src/app/inbox.rs#L221)). The limit is 3 first contacts per sender per 24 hours by default, and the receiver can change it (`ContactLimits`, [`safety.rs:27`](../../../../crates/roym_core/src/safety.rs#L27)). The block list has its own Hub screen. Conversation can release held messages later with `readmit` ([`conversation.wit:268`](../../../../crates/wit_interfaces/wit/conversation/conversation.wit#L268)), and drops a held message after 30 days (`max_held_age_secs`, [`store.rs:106`](../../../../crates/conversation/src/store.rs#L106)).

### The published bundle in the record

`EndpointInfo` gets one optional field, `prekeys`, beside `mailbox` ([`types.rs:109`](../../../../crates/core/src/dht_registry/types.rs#L109)):

```json
"prekeys": {
  "sig_key": "<z-base-32, 32 bytes>",
  "identity_key": "<z-base-32, 32 bytes>",
  "fallback_key": "<z-base-32, 32 bytes>",
  "signature": "<z-base-32, 64 bytes>"
}
```

- The values are today's `PrekeyBundle` fields, with the fallback key in place of the one-time key. The sender checks it with the same `begin_session` code as a live bundle ([`crypto.rs:305`](../../../../crates/conversation/src/crypto.rs#L305)).
- The record's signature covers it, so only the member master can set it.
- A record carries `prekeys` only when it also carries `mailbox`, and only for a service that imports `syneroym:conversation`.
- It is omitted when absent. The product is not released, so there is no migration.

**Size**, estimated with DIDs of real length: today's service record with a mailbox is about 425 bytes. With `prekeys` it is about 760 bytes, or about 840 bytes with a 64-character nickname. It fits in 1000 bytes. FC-4 measures it.

### The published key

The published key is the Olm account's fallback key. It must be inside the account, because the receiver opens sessions only from keys in the account (fact 3).

- The live `prekey-bundle` verb stops calling `generate_fallback_key`. It serves one-time keys, as it does in practice today (fact 2).
- A new `published_bundle()` creates the fallback key on first use and returns the bundle. Its public half is stored in `conversation.db`, because `vodozemac` stops returning it once it is published.
- **The key changes only when the record is signed again**: at each deploy or redeploy of the member, `published_bundle(rotate: true)` makes a new key. `vodozemac` keeps the previous key too, so a sender that read the old record can still reach the receiver. After a second redeploy, the oldest key is gone. A first message built on it is refused, as a message on an unknown key is today. This is rare, and it is accepted.
- No timer and no hold time.

### Deploy

At the first deploy the service's `conversation.db` does not exist yet, because it needs the service's storage key. So the record cannot carry the bundle when it is first signed. The deployer signs the record twice:

1. Install with the record as today.
2. Ask the substrate for the bundle with a new orchestrator verb, `conversation-prekeys(service_id)`.
3. Sign a new record (`generation` + 1) with the bundle and install it with a new narrow verb, `update-record`.

A redeploy does the same. [Open question 1](#open-questions) asks whether this is the right split.

### Sender path

Only the "no session" branch of `sealed_envelope` changes:

1. Make the live `prekey-bundle` call, as today. If it works, create the session with the one-time key.
2. If it fails because the peer cannot be reached, ask the proxy for the peer's published bundle with a new method, `peer_prekeys(service_id)`. It uses `resolve_peer` (fact 6) and returns the bundle only when the record verifies and has a mailbox.
3. If there is a bundle, create the session from it. Seal and store the envelope as today. `deliver_one` then deposits it through `call_peer_deferrable`.
4. If there is no bundle, return `Unreachable`, as today.

The live call comes first, because a one-time key gives the first message full forward secrecy.

### Message requests (Roym)

This is the WhatsApp-style spam control. It is in Roym's `conversation` service and the Hub. The Conversation capability already has everything it needs (fact 8).

- **Unknown sender:** a sender whose direct conversation is not yet accepted.
- In `on_direct_message`, a first message that passes the block list and the per-sender limit is no longer accepted at once. Roym marks the conversation `requested` and answers `hold("request")`. More messages from the same sender are also held while it is a request.
- **Allow** (`conversation.allow`, owner-only): mark the conversation `accepted` and call `readmit(conversation, ["request"])`. The held messages then pass and appear in order.
- **Block as spam** (`conversation.block`, owner-only): add the sender to the existing block list, then call `readmit`, which now drops the held messages (the block check fails). No refusal notice goes to the sender, as for a block today.
- A request that gets no answer is dropped after 30 days (`max_held_age_secs`).
- The Hub shows requests in their own list with the two buttons. The message request is shown with the sender's profile name when one is known.
- The existing per-sender limit stays. It refuses a fourth first message from one sender in 24 hours, so one stranger cannot fill the request list.

This works the same for a direct first message and a deposited one. It also gives the rest of the design its safety: anyone can reach a sleeping person's mailbox, but a stranger's message is only a request until the person allows it.

### Forward secrecy of the first message

**What is weaker.** On the live path, the receiver deletes the one-time key after the first message. A person who later copies the receiver's stored keys cannot read that message. On the published path, the fallback key stays until two redeploys later. During that time, a person who recorded the sealed first message and later copies the receiver's stored keys can read it. This covers every message the sender sends before the receiver's first answer.

**How the session upgrades.** The receiver's first answer carries a new ratchet key. When the sender reads it, the Double Ratchet makes a new key exchange with fresh keys, and every later message no longer depends on the published key. No new code is needed. FC-7 checks it. A blocked sender never gets an answer, but then the person has no conversation to protect.

The owner accepts this weaker window for the first messages in exchange for reaching a sleeping phone. ADR-0026 amendment A3 records it.

### When the record has no bundle

The sender does what it does today. The live call fails, the outbox defers the row, and the message waits up to 30 days until both nodes are online. This covers a peer with no mailbox, a service deployed before this change, and a record that cannot be found or does not verify.

### Who uses it

- **M08F:** a bid to a wanter on a sleeping phone ([exchange and membership](../roym-exchange-membership/change.md), open question 7).
- **M08E:** an EEP issuer's quote to an offline holder ([obligations](../roym-obligations/change.md), open question 15).
- Neither service changes. A bid or a quote from a new party reaches the receiver as a request (see [open question 2](#open-questions)).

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

   **Decided 2026-12-16, owner:** as recommended.

3. **Hold a stranger's message, or deliver it with Block beside it?** (New, from the review talk.)
   - (a) Hold it as a request until the person presses Allow (this document's design).
   - (b) Deliver it to the chat list at once, with Block and Report beside it, as WhatsApp does.

   Recommendation: (a). A stranger can now reach a sleeping person through the mailbox, so the person decides before the message joins the chat list. Question 2 assumes (a).

   **Decided 2026-12-16, owner:** as recommended.

## Tasks

- [ ] T0: this document reviewed; open questions decided.
- [ ] T1: ADR-0026 amendment A3: first contact through the mailbox, and the weaker first-message forward secrecy.
- [ ] T2: `prekeys` in `EndpointInfo`, and the size test with DIDs of real length (FC-4, FC-5).
- [ ] T3: receiver keys: the live verb stops replacing the fallback key; `published_bundle` (FC-6).
- [ ] T4: deploy: `conversation-prekeys` and `update-record` in `roymctl` and the app supervisor.
- [ ] T5: sender: `peer_prekeys` on the proxy and the "no session" branch of `sealed_envelope` (FC-1, FC-2, FC-3, FC-7).
- [ ] T6: Roym message requests: `hold("request")`, `conversation.allow`, `conversation.block`, the Hub requests list (FC-8 to FC-12).
- [ ] T7: e2e test with `common::mailbox_world`, and the demo story `25-roym-chat-offline.spec.ts`.
- [ ] T8: close-out (below).

## Decisions

## Deviations

## Close-out

Before merge, update the living docs so they describe the result. Then set `status: done` and fill in `living-docs-touched` and `demo`. Expected changes:

- `docs/system-architecture.md`: a first message may go through the mailbox; the record carries a published bundle.
- `docs/system-requirements-spec.md`: offline first contact and message requests.
- `docs/roym-integrated-experience-spec.md`: the Requests list, Allow and Block as spam.
- `docs/developer-guide.md`: the service record fields and the deploy step.
- `docs/TERMINOLOGY.md`: published bundle, message request.
- `docs/planning/traceability-matrix.md`: the `FC-*` rows.
- `docs/planning/deferred-backlog.md`: move "Conversation first contact with an offline receiver" and "A demand carries no prekey bundle" to "Recently resolved". Add rows for a first message on a key two redeploys old, and for one-time keys given out by the mailbox.

Record anything postponed in [deferred-backlog.md](../../deferred-backlog.md).
