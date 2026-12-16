---
status: draft
living-docs-touched:
  - docs/system-architecture.md
  - docs/system-requirements-spec.md
  - docs/developer-guide.md
  - docs/TERMINOLOGY.md
  - docs/planning/traceability-matrix.md
  - docs/planning/deferred-backlog.md
demo:
  - crates/substrate/tests/e2e/demo/25-roym-chat-offline.spec.ts
---
# Conversation first contact with an offline receiver

*Reader: developers who build the Conversation capability and the deploy path, and the project owner, who answers the questions under [Open questions](#open-questions).*

Today a first message can reach a peer only when both nodes are online at the same time. After this change, a person can send the first message to a peer whose phone is asleep. The message waits at the peer's mailbox and arrives when the phone wakes. The sender's node does not need to be online then.

The owner chose the way on 2026-12-16: a **published prekey bundle**. A service that has a mailbox puts a signed prekey bundle, with no one-time key, in its service record. A sender that cannot reach the peer builds the session from that bundle and deposits the first message at the peer's mailbox. This document does not re-decide that choice. It gives the design and asks about the details the choice leaves open.

## Terms

- **Conversation:** the host capability for 1:1 and group messages between services (`syneroym:conversation`, `crates/conversation`). It encrypts with Olm (X3DH key agreement and the Double Ratchet) from the `vodozemac` crate ([ADR-0013](../../../decisions/0013-p2p-messaging-architecture.md) §6).
- **Session:** the encryption state that two services share for their 1:1 messages. The sender creates it from the receiver's prekey bundle.
- **Prekey bundle:** the public keys a sender needs to create a session with a service: its Conversation signing key (`sig_key`), its Olm identity key, one more Curve25519 key, and a signature over the three ([`crypto.rs:55`](../../../../crates/conversation/src/crypto.rs#L55)).
- **One-time key:** a Curve25519 key that the receiver uses for one session only. The receiver deletes its private half when the first message arrives.
- **Fallback key:** a Curve25519 key that many senders may use. In Olm it plays the role of the "signed prekey" of X3DH. The receiver keeps its private half until the key is rotated.
- **Published bundle:** a prekey bundle in the service record, with the fallback key in place of a one-time key. New in this change.
- **Pre-key message:** an Olm message that names the receiver's key it was built on. A sender sends only pre-key messages until the receiver has answered once.
- **Service record:** the signed record (`EndpointInfo`) that tells senders how to reach a service and which mailbox it uses. The member master key signs it at deploy. It must fit a BEP44 item: at most 1000 bytes.
- **Mailbox:** a service that holds sealed fire-and-forget calls for a receiver that sleeps. The receiver chooses it at deploy ([ADR-0026](../../../decisions/0026-receiver-chosen-mailbox.md)).
- **Member master:** the key that is the stable identity of one member of a service, and that signs its record and its instance certificates ([ADR-0020](../../../decisions/0020-stable-logical-service-identity.md)).

## Problem

A message on an existing session already falls back to the receiver's mailbox. The outbox calls `call_peer_deferrable` ([`transport.rs:145`](../../../../crates/conversation/src/transport.rs#L145)), which calls the proxy's `deliver_or_deposit` ([`transport.rs:153`](../../../../crates/conversation/src/transport.rs#L153)). When the peer cannot be reached, a sealed copy goes to its mailbox ([`transport.rs:300`](../../../../crates/conversation/src/transport.rs#L300)).

The first message cannot do this. Before it can encrypt, the sender needs a session. With no session, `sealed_envelope` calls `fetch_peer_bundle` ([`transport.rs:212`](../../../../crates/conversation/src/transport.rs#L212)), which is a live `prekey-bundle` call to the peer ([`transport.rs:158`](../../../../crates/conversation/src/transport.rs#L158), [`transport.rs:164`](../../../../crates/conversation/src/transport.rs#L164)). A sleeping peer does not answer, so the message stays in the sender's outbox. It is retried for up to 30 days, and it arrives only when both nodes are online at the same moment. A phone that sleeps most of the time, sending to another phone that sleeps most of the time, may never get there.

The live call is there because the bundle carries a one-time key ([`crypto.rs:55`](../../../../crates/conversation/src/crypto.rs#L55)). The receiver must hand out a fresh one for each new session, so the sender cannot read it from a stored copy.

The gap is known and tracked:

- The backlog row "Conversation first contact with an offline receiver" ([`deferred-backlog.md:415`](../../deferred-backlog.md)) names this option. It also says the option needs re-signing at each rotation and may not fit the record size. Its code link (`session_to_peer`) is stale: the code is now `sealed_envelope` and `fetch_peer_bundle`.
- ADR-0026 lists it as a consequence: "A service that first meets a peer through Conversation still needs one live exchange to fetch the prekey bundle." The [service mailbox change](../service-mailbox/change.md) put it out of scope.
- The [obligations change](../roym-obligations/change.md), open question 15 ([`change.md:1308`](../roym-obligations/change.md)): an EEP issuer's quote to an offline holder waits until the holder's node is online once ([`change.md:483`](../roym-obligations/change.md)). The owner decided that first contact is a Conversation feature and must not be solved inside one Roym service. Backlog row at [`deferred-backlog.md:370`](../../deferred-backlog.md).
- The [exchange and membership change](../roym-exchange-membership/change.md) (M08F), open question 7: a bid to a wanter whose node is offline waits in the bidder's outbox. The owner kept that for M08F and pointed at this change. (That document is on branch `docs/exchange-membership-change-doc` when this draft is written.)

## What a person sees after this change

- A person sends a first message, a quote or a bid to someone whose phone is asleep.
- The message shows "deposited", with the hint "The other side is offline. The message waits in their mailbox." This is the state a later message already shows today. Before this change, a first message stayed "pending".
- The person can close the app or turn the phone off. The message still arrives when the other phone wakes.
- The other person sees the message as usual. Nothing on their side changes.
- When the other person has no mailbox, nothing changes: the message waits until both phones are online, as today.

How a developer sees it work:

- `cargo nextest run -p syneroym-substrate --test conversation_first_contact_offline_e2e`: node A sends to node B while B is stopped, then A stops, then B starts. B receives the message.
- The demo story `25-roym-chat-offline.spec.ts` (`mise run demo`): the same steps in the Hub.

## Scope and non-goals

- In scope:
  - A `prekeys` field in the service record of a public service that has a mailbox: the published bundle, signed by the member master with the rest of the record.
  - The receiver's side: one stable fallback key for the published bundle, which a live `prekey-bundle` call no longer rotates. Rotation of that key, and removal of its private half.
  - The deploy path: the deployer reads the published bundle from the substrate and signs it into the record.
  - The sender's side: when the live `prekey-bundle` call fails because the peer cannot be reached, build the session from the published bundle and deposit the first message.
  - A named error for a first message that names a key the receiver no longer has, and one new attempt by the sender.
  - A check that stops an old pre-key message on the published key from replacing a session.
  - An amendment to ADR-0026.
- Not in scope:
  - **Knocks** (a later, separate mailbox mode for calls that return data). Not this change.
  - Any change in a Roym service. `transaction`, `obligation`, `exchange` and `inbox` send through Conversation or the host's queued call, so they get the new path with no code change.
  - First contact for a service with no mailbox. Without a mailbox there is nowhere to deposit, so the record carries no bundle.
  - Simultaneous first contact from both sides ([`deferred-backlog.md:271`](../../deferred-backlog.md)). This change does not make it worse or better. See [Security notes](#security-notes).
  - Continuing old conversations after a restore on a new machine ([`deferred-backlog.md:244`](../../deferred-backlog.md)).
  - Renewing a record's `not_after` without a redeploy ([`deferred-backlog.md:152`](../../deferred-backlog.md)). See [open question 3](#open-questions).
  - A faster registry lookup for a peer the sender has never seen ([`deferred-backlog.md:299`](../../deferred-backlog.md)). The first deposit to a new peer still waits for the full lookup.

## Acceptance criteria

| ID | Criterion | Test |
| --- | --- | --- |
| FC-1 | A sender's first message to a peer whose node is stopped, and whose record has a mailbox and a published bundle, is deposited at the mailbox. The receiver gets it when its node starts, also when the sender's node is stopped by then. It arrives once. | e2e `conversation_first_contact_offline_e2e.rs` (planned) |
| FC-2 | When the peer is reachable, the first message uses a one-time key from the live `prekey-bundle` call, as today. The published bundle is not used. | e2e, same file; unit test in `transport/tests` |
| FC-3 | When the peer's record has no published bundle (or no record can be found), the sender behaves as today: the message waits in the outbox until the live call succeeds. | unit test in `transport/tests` |
| FC-4 | A service record with a mailbox and a published bundle fits in 1000 bytes. The test uses DIDs of real length for `service_id`, `substrate_id` and the mailbox host, and a 64-character nickname. | `dht_registry/tests.rs` (planned) |
| FC-5 | A sender uses a published bundle only when the record's signature verifies under the peer's member master and the bundle's own signature verifies. A record whose `prekeys` field was changed does not verify. The bundle's `sig_key` is pinned like a live one. | `dht_registry/tests.rs`, `crypto/tests` (planned) |
| FC-6 | A live `prekey-bundle` call never rotates or removes the published fallback key. After any number of live calls, a first message built on the published bundle still opens. | `crypto/tests` (planned) |
| FC-7 | After the receiver's first answer arrives, the sender's next message is a normal Olm message, not a pre-key message. | `crypto/tests` (planned) |
| FC-8 | The published key is rotated only when a record is signed and the current key is older than the rotation period. A first message built on the key before the last rotation still opens. The private half of a replaced key is removed after the hold time. | `crypto/tests`, `sdk/deploy/tests` (planned) |
| FC-9 | A first message that names a key the receiver no longer has is refused on the direct path with the error `prekey-unknown`. The sender drops the session and the stored envelope, builds a new session from a fresh bundle, and sends the same message again, once. The message arrives once. | `transport/tests`, `outbox/tests` (planned) |
| FC-10 | A pre-key message on the published key whose session the receiver has already accepted does not create or replace a session. The same deposit delivered twice is run once. | `crypto/tests`; the existing fence tests (`call_dedup_dispatch.rs`) |
| FC-11 | Adding an offline member to a group (`add-member`) uses the member's published `sig_key` when the live call fails. | `group/tests` (planned); only if [open question 7](#open-questions) is accepted |
| FC-12 | The Hub shows a deposited first message as "deposited" (`messages-state-deposited`), the same state as a deposited later message. | demo story `25-roym-chat-offline.spec.ts` |

## Design

### Facts checked in the code

1. **Mailbox fallback exists only after a session exists.** `deliver_one` seals with `sealed_envelope`, then calls `call_peer_deferrable` ([`transport.rs:283`](../../../../crates/conversation/src/transport.rs#L283), [`transport.rs:295`](../../../../crates/conversation/src/transport.rs#L295)). `sealed_envelope` calls `fetch_peer_bundle` first when there is no session ([`transport.rs:212`](../../../../crates/conversation/src/transport.rs#L212)). An unreachable peer there returns `Unreachable`, and the outbox only defers the row ([`outbox.rs:259`](../../../../crates/conversation/src/outbox.rs#L259)).
2. **The envelope is sealed once.** `sealed_envelope` stores the encrypted envelope and every retry resends the same bytes ([`transport.rs:185`](../../../../crates/conversation/src/transport.rs#L185)). Each mailbox deposit seals those bytes again for the mailbox, with a new deposit id and send time (service mailbox `D-C2-9`).
3. **The bundle today.** `prekey_bundle` creates one one-time key when the pool is empty, and serves it ([`crypto.rs:266`](../../../../crates/conversation/src/crypto.rs#L266), [`crypto.rs:278`](../../../../crates/conversation/src/crypto.rs#L278)). The fallback key is served only when there is no one-time key, which does not happen.
4. **A live call rotates the fallback key today.** `prekey_bundle` calls `generate_fallback_key` when `fallback_key()` is empty ([`crypto.rs:281`](../../../../crates/conversation/src/crypto.rs#L281)). In `vodozemac` 0.11.2, `fallback_key()` returns only a key that is not yet published, and `mark_keys_as_published` ([`crypto.rs:295`](../../../../crates/conversation/src/crypto.rs#L295)) publishes it. So every live call makes a new fallback key. `vodozemac` keeps the private halves of only the current and the previous fallback key (`src/olm/account/fallback_keys.rs:75`). A published fallback key would stop working after two live calls. This change must stop that.
5. **An inbound session finds the key by its public half.** `create_inbound_session` looks in the one-time keys, then in the current and previous fallback key (`vodozemac` `src/olm/account/mod.rs:221`). It removes a one-time key after use. It does not remove a fallback key. So a published key can open many sessions, and the receiver needs no new code to open them ([`crypto.rs:394`](../../../../crates/conversation/src/crypto.rs#L394)).
6. **A pre-key message for another session replaces the current one.** `session_for_envelope` replaces a peer's session when a pre-key message from the pinned key names a different session id ([`crypto.rs:376`](../../../../crates/conversation/src/crypto.rs#L376)). This was added for a sender that lost its state.
7. **Who signs the record.** `member_registry_record` builds the record and signs it with the member master ([`certify.rs:157`](../../../../crates/sdk/src/deploy/certify.rs#L157), [`certify.rs:189`](../../../../crates/sdk/src/deploy/certify.rs#L189)). The substrate and the mailbox only republish the signed blob. No path re-signs a record without a redeploy ([`deferred-backlog.md:152`](../../deferred-backlog.md)). A record lives 30 days by default ([`types.rs:38`](../../../../crates/core/src/dht_registry/types.rs#L38)).
8. **Record size.** A record must fit a 1000-byte BEP44 item. The test `a_service_record_with_a_mailbox_fits_the_dht_size_limit` checks this ([`tests.rs:387`](../../../../crates/core/src/dht_registry/tests.rs#L387)), but its sample `substrate_id` is a short fake value (`did:key:zSubstrate`, [`tests.rs:12`](../../../../crates/core/src/dht_registry/tests.rs#L12)), so it measures about 40 bytes less than a real record.
9. **A sender already reads the peer's record.** The proxy's `resolve_peer` returns the signed record with the peer's mailbox ([`net_iroh.rs:180`](../../../../crates/router/src/net_iroh.rs#L180), [`net_iroh.rs:293`](../../../../crates/router/src/net_iroh.rs#L293)). The peer record store keeps records that have a mailbox (service mailbox `D-C3-8`).
10. **Replay is already bounded on the mailbox path.** The receiver refuses a mailbox message whose send time is older than the longest mailbox time-to-live plus 24 hours (service mailbox R-4). Its idempotency memory lasts at least that long (R-7). Conversation stores a message id once (`INSERT OR IGNORE`, [`message.rs:259`](../../../../crates/conversation/src/store/message.rs#L259)).
11. **Group `add-member` makes a live call too.** It fetches a member's bundle only to learn its `sig_key` ([`group.rs:230`](../../../../crates/conversation/src/group.rs#L230), [`lib.rs:388`](../../../../crates/conversation/src/lib.rs#L388)).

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

- The four values are the fields of today's `PrekeyBundle`, with the fallback key in place of the one-time key. `signature` is the bundle's own signature, made exactly as today ([`crypto.rs:209`](../../../../crates/conversation/src/crypto.rs#L209)). So the sender checks a published bundle with the same `begin_session` code as a live one ([`crypto.rs:305`](../../../../crates/conversation/src/crypto.rs#L305)).
- The text form is z-base-32, as for mailbox keys (service mailbox `D-C2-3`).
- The field is covered by the record's signature, like `mailbox`. So only the member master can set or change it.
- It is omitted when absent, so records without it do not change. The product is not released, so there is no version field and no migration.
- A record carries `prekeys` only when it also carries `mailbox`. The deploy refuses the other case. A reader ignores `prekeys` in a record with no `mailbox`.
- Only a service that uses Conversation gets the field. The deployer asks the substrate for the bundle, and the substrate answers "none" for a service that does not import `syneroym:conversation`.

**Size.** Estimated with a script that builds the JSON with DIDs of real length (56 characters) and adds the DNS packet overhead:

| Record | Estimated packet size |
| --- | --- |
| Service record with mailbox, no nickname (what `member_registry_record` builds today) | about 425 bytes |
| The same, with `prekeys` | about 760 bytes |
| With `prekeys` and a 64-character nickname (worst case) | about 840 bytes |

It fits, with about 160 bytes left in the worst case. FC-4 measures the real value. Dropping the bundle's own `signature` would save about 110 bytes ([open question 4](#open-questions)).

### Which key is published

The published key is the Olm account's fallback key. It must be a key inside the account, because `create_inbound_session` looks only there (fact 5). A key held outside the account would need a second key agreement, which this change does not add.

Changes on the receiver:

- `prekey_bundle` (the live verb) no longer calls `generate_fallback_key`. It serves one-time keys only, as it does in practice today. The live path keeps its full forward secrecy.
- A new `published_bundle(rotate_after)` creates the fallback key on first use, rotates it when it is older than `rotate_after`, and returns the bundle. The public half, the time it was created and the time the previous key was replaced are stored in `conversation.db`, because `vodozemac` stops returning a key's public half once it is published (fact 4).
- The previous key's private half is removed with `forget_fallback_key` when the hold time has passed (see [Rotation](#rotation-and-who-signs-the-record)).

### Sender path

`sealed_envelope` changes only in its "no session" branch:

1. Make the live `prekey-bundle` call, as today. When the peer's record has a published bundle, the call gets the same 5 s limit as a direct mailbox attempt (service mailbox `D-C5-12`), not 30 s.
2. If it succeeds, create the session as today (one-time key).
3. If it fails as `Unreachable`, ask the proxy for the peer's published bundle. This is a new proxy method, `peer_prekeys(service_id)`, that uses `resolve_peer` and its peer record store (fact 9). It returns the bundle only when the record verifies and has a mailbox.
4. If there is a bundle, create the session from it with `begin_session`, and seal and store the envelope as today. `deliver_one` then sends it through `call_peer_deferrable`, which makes one direct attempt and deposits.
5. If there is no bundle, return `Unreachable`, as today. The outbox defers the row (fact 1).

The live call comes first because a one-time key gives the first message full forward secrecy. The published bundle is only for a peer that cannot be reached.

The session keeps a flag "built on a published key". It is used for FC-9 and the replay check, and it is cleared when the peer first answers.

### Receiver path

The receiver's inbound path does not change, with two additions:

- **Unknown key.** When `create_inbound_session` fails with `MissingOneTimeKey`, the direct `deliver` answers a named error, `prekey-unknown`. Today this is a general `PermissionDenied`, which the sender treats as final. On the mailbox path the rejection stays unsigned (ADR-0026 A1), so the sender goes back to direct attempts and meets the same error when the receiver is online.
- **Sender recovery.** On `prekey-unknown`, for a session the peer never answered, the sender drops the session and the stored envelope, makes a new session from a fresh bundle (the live call, because the peer is now online), seals the same message again and sends it. It does this once per message. A second `prekey-unknown` fails the message as today. The message id does not change, so the receiver's fence and `INSERT OR IGNORE` keep it to one copy.

### Forward secrecy of the first message

**What is weaker.** On the live path, the receiver deletes a one-time key's private half when the first message arrives. A person who later copies the receiver's stored keys cannot read that first message. On the published path, the private half of the fallback key stays on the receiver until the key is replaced and the hold time ends. During that time, a person who has recorded the sealed first message and later copies the receiver's stored keys (the Olm identity key and the fallback key) can read it.

This covers every message the sender sends before the receiver's first answer. In Olm, all of them are pre-key messages on the same first chain. A bid followed by two corrections, all sent while the wanter sleeps, are all in this window.

The mailbox layer does not help here: the mailbox key is derived from the member master and does not rotate (ADR-0026 A2).

**How the session upgrades.** The receiver's first answer on the session carries a new ratchet key. When the sender reads it, the Double Ratchet makes a new Diffie-Hellman step with fresh keys. Every message after that is a normal message, and its keys do not depend on the published key. No new code is needed for this. FC-7 checks it. The window ends at the first answer of any kind that travels on the session: a person's reply, a card, or a refusal notice.

**How long the window can be.** At most the life of the published key plus the hold time. With the values in [open question 2](#open-questions), that is about 68 days in the worst case, and much less for most messages.

### Rotation and who signs the record

Only the holder of the member master can sign a record (fact 7): `roymctl` at deploy, or the app supervisor for the services it manages. So a key can be rotated only when one of them signs a new record. The substrate cannot do it alone.

- At every record signing, the deployer asks the substrate for the published bundle with `rotate_after`. The substrate returns the current key, or a new one if the current key is older than `rotate_after`.
- The deployer signs the record with that bundle and installs it.
- On a rotation, the substrate keeps the previous key's private half for a **hold time**, then removes it. The hold time covers a sender that read the old record just before it expired: the record's life plus the longest mailbox time-to-live plus the clock skew allowance (30 + 7 + 1 = 38 days with today's values).
- `vodozemac` keeps only one previous key. Because a new key is made at most once per `rotate_after`, and `rotate_after` is at least the record's life, the previous slot is free in time in every case that matters. A message older than that still recovers through `prekey-unknown`.

At the first deploy, the service's `conversation.db` does not exist before install, because it needs the service's storage key. So the record cannot carry the bundle when it is first signed. [Open question 1](#open-questions) chooses how the deployer gets it.

### Replay of a deposited first message

A fallback key is not removed after use (fact 5). So an old pre-key message on the published key can still open a session while the key lives. With a one-time key it could not.

- **Running a message twice** is already prevented. On the mailbox path a copy older than the mailbox time-to-live plus 24 hours is refused, and the idempotency memory lasts that long (fact 10). On every path, a message id is stored once.
- **Replacing a session** is the new risk. An old pre-key message whose session id differs from the peer's current session would replace that session (fact 6), and the conversation would break for later messages. Only a party with the exact old envelope could do this: the sender itself, or a mailbox that kept a sealed copy (it cannot read it, but can deliver it again within the R-4 window).
- **The check:** the receiver stores the session ids it has opened from a published key, with the key's public half, in `conversation.db`. A pre-key message on a published key whose session id is already in that table does not create or replace a session. It is refused like a message that does not open. The table rows go when the key's private half is removed, because after that the message cannot open at all.

### When the record has no bundle

The sender does what it does today: the live call fails, the outbox defers the row with backoff, and the message waits up to 30 days until both nodes are online at the same time (fact 1). This covers a peer with no mailbox, a service deployed before this change, a record that cannot be found, and a record that fails to verify. The Hub shows "pending", as today.

### Security notes

- **No new key exposure.** The keys in a published bundle are public keys. Anyone can get the same keys today with a live `prekey-bundle` call.
- **Stronger binding of the first key.** Today the sender pins the `sig_key` from a live answer, checked by the connection's certificate. A published `sig_key` is signed by the member master, which names the service.
- **Abuse.** A stranger can now reach a sleeping service's mailbox with a first message. The mailbox's per-sender limits and fair eviction apply (service mailbox M-4, M-8), and Conversation's own admission of a new peer applies when the message is delivered (`resolve_delivery_admission`, [`transport.rs:601`](../../../../crates/conversation/src/transport.rs#L601)).
- **Simultaneous first contact.** Two peers that both start a session from published bundles at the same time meet the same problem as two live first contacts ([`deferred-backlog.md:271`](../../deferred-backlog.md)). This change makes the case a little more likely, because both sides can now send while the other sleeps. The fix stays with that row.
- **Restore.** A service restored on a new machine gets a new Olm account. Its next record signing publishes the new keys, but peers that pinned the old `sig_key` still refuse it ([`deferred-backlog.md:244`](../../deferred-backlog.md)). No change.

### Who uses it

- **M08F:** a bid to a wanter on a sleeping phone ([exchange and membership](../roym-exchange-membership/change.md), open question 7). The bid that the exchange change leaves waiting "for the wanter's node" is deposited instead, when the wanter has a mailbox.
- **M08E:** an EEP issuer's quote to an offline holder ([obligations](../roym-obligations/change.md), open question 15).
- Neither service changes. Both send through Conversation.

### Rejected options

- **Sealing the first message to the mailbox key only, with no session.** Not the owner's choice, and it would need a second message format with no ratchet.
- **Knocks.** A separate, later tool for calls that return data. Not this change.
- **A demand that carries the holder's bundle.** Rejected by the obligations change (open question 15): it solves first contact inside one Roym service.

## Open questions

1. **How does the deployer get the bundle at the first deploy?** The service's `conversation.db` needs the service's storage key, which exists only after install.
   - (a) Two steps. The deployer installs with the record as today. Then it calls a new orchestrator verb, `conversation-prekeys(service_id, rotate_after)`, signs a second record (`generation` + 1) with the bundle, and installs it with a new narrow verb, `update-record`. Rotation and a later supervisor record refresh use the same two verbs.
   - (b) The substrate creates the service's Olm account before install, at `resolve-instance-identity`, and returns the bundle with the instance key.

   Recommendation: (a). `update-record` is needed for rotation anyway, and it is the verb that backlog rows 152 and 170 are missing. (b) ties identity resolution to one capability and needs the storage key before install.

2. **Rotation period and hold time.** Recommendation: `rotate_after` = 30 days (the record's default life), hold time = 38 days (record life + 7-day mailbox time-to-live + 24 hours of skew). Worst-case window of a first message: 30 + 38 = 68 days. A shorter `rotate_after` gives a shorter window but more `prekey-unknown` recoveries, because `vodozemac` keeps only one previous key.

3. **Unattended rotation.** No path re-signs a record without a redeploy today ([`deferred-backlog.md:152`](../../deferred-backlog.md)). So a service that is never redeployed keeps one published key until its record expires.
   Recommendation: do not build the supervisor's record refresh in this change. Rotation happens at each record signing. The record expires after 30 days anyway, so no new sender uses the key after that. Add to row 152 that its refresh must also call `conversation-prekeys`, so it rotates the key.

4. **Keep the bundle's own signature in the record?** It costs about 110 bytes. The member master's record signature already covers the keys.
   Recommendation: keep it. The record fits with about 160 bytes left (FC-4), and the sender uses the one `begin_session` check for both paths.

5. **Should the receiver send an automatic answer to upgrade the session at once?** It would end the weaker window as soon as the receiver's phone wakes, also when the person does not reply.
   Recommendation: no. It tells the sender when the phone woke, adds a message per new contact, and in Roym's flows (bids, quotes, demands) the receiver's node answers with a card soon anyway. Revisit if a flow with long one-way silences appears.

6. **Which services get a published bundle?** Recommendation: every public service with a mailbox that imports `syneroym:conversation`, with no opt-in. The deployer already chose a mailbox, which means "this service may sleep".

7. **Group `add-member` with an offline member.** It makes a live call only to learn the member's `sig_key` (fact 11). Recommendation: yes, read `sig_key` from the published bundle when the live call fails. It is the same lookup and a few lines. FC-11 covers it.

8. **ADR.** Recommendation: add amendment A3 to ADR-0026. It replaces the consequence "still needs one live exchange to fetch the prekey bundle" and records the weaker first-message forward secrecy as accepted.

## Tasks

- [ ] T0: this document reviewed; every open question decided.
- [ ] T1: ADR-0026 amendment A3.
- [ ] T2: `prekeys` field in `EndpointInfo`, its z-base-32 form, the "only with a mailbox" rule, and the size test with DIDs of real length (FC-4, FC-5).
- [ ] T3: receiver keys. `prekey_bundle` stops rotating the fallback key; `published_bundle(rotate_after)`; the stored public half and times; removal after the hold time; the table of session ids opened from a published key (FC-6, FC-8, FC-10).
- [ ] T4: deploy path. `conversation-prekeys` and `update-record` (or the choice of open question 1), in `roymctl` deploy and the app supervisor's deploy (FC-8).
- [ ] T5: sender path. `peer_prekeys` on the proxy; the "no session" branch of `sealed_envelope`; the 5 s live limit; `prekey-unknown` and the one re-seal (FC-1, FC-2, FC-3, FC-7, FC-9).
- [ ] T6: group `add-member` fallback, if open question 7 is accepted (FC-11).
- [ ] T7: e2e test `conversation_first_contact_offline_e2e.rs` with `common::mailbox_world`, and the demo story `25-roym-chat-offline.spec.ts` (FC-1, FC-12).
- [ ] T8: close-out (below).

## Decisions

## Deviations

## Close-out

Before merge, update the living docs so they describe the result. Then set `status: done` and fill in `living-docs-touched` and `demo`. Expected changes:

- `docs/system-architecture.md`: the Conversation and mailbox parts: a first message may go through the mailbox, and the record carries a published bundle.
- `docs/system-requirements-spec.md`: the messaging requirement on offline delivery.
- `docs/developer-guide.md`: the service record fields and the new deploy step.
- `docs/TERMINOLOGY.md`: published bundle, fallback key.
- `docs/planning/traceability-matrix.md`: the `FC-*` rows.
- `docs/planning/deferred-backlog.md`: move "Conversation first contact with an offline receiver" and the obligations row "A demand carries no prekey bundle" to "Recently resolved". Update row 152 as in open question 3.

Record anything postponed in [deferred-backlog.md](../../deferred-backlog.md).
