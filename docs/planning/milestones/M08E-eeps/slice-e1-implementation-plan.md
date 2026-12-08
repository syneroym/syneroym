# M08E slice E1 — Revocations with a time and a reason: implementation plan

*Reader: the developer (or AI) who carries out slice E1, the tool that reviews
this plan, and the project owner, who answers the questions in section 2.1. You
do not have the planning conversation. This plan is meant to stand alone.*

**Status: plan written, 2026-12-08, by Claude Opus 5.5 (Claude Code). Plan
review round 1 folded, 2026-12-08 (P1 to P14). The owner answered Q1 to Q6 on
2026-12-08 (section 2.1).**

**Base.** Every link was checked on `main` at `a762e06f` (2026-12-08, "close
M08E slice E0"). Links are relative to this folder. "change.md:N" means line N
of [the obligations change doc](../../changes/roym-obligations/change.md) at
that commit.

**Dependencies.** [task.md](task.md), section 4: E1 needs E0, which is
`Merged` ([status.md](status.md)). E1 and E2a could run side by side only when
both plans show no shared file. E1 changes `crates/mailbox/src/caller.rs`,
`crates/mailbox/src/test_support.rs` and the router's mailbox poll and pull, so
E2a waits for E1 unless the E2a plan shows otherwise. E2b and E3 need E1.

**Size and PRs.** task.md sizes E1 as L. It touches about 25 production files
in 12 crates, but most changes are a few lines each (one helper call in place
of `contains`). The new code is in `signed_record` (the rule), `core` (the entry
type, the write rules, the anchor reader) and one new WIT interface with its
host code. One PR, on `feat/m08e-e1-revocation-time-reason`.

## 0. Read first, and the rules

- `AGENTS.md`, all of it. The rules this slice touches most:
  - Function length (100 lines): `verify` in
    [verify.rs:158](../../../../crates/signed_record/src/verify.rs#L158) is
    already about 100 lines long. The new key rule goes into a helper.
  - File size (800 lines): see section 7.4. Three files are near the limit.
  - Module layout: `<name>.rs` beside `<name>/`, never `mod.rs`.
  - Imports: types by `use`, functions through their parent module.
  - Comments: no slice, milestone or review ids in code.
  - Tests: never hard-code a port; reuse `SubstrateTestContext` and
    `common::alloc_ports`.
  - `mise run verify` at the end, as a background job, with no `--skip`.
  - Keep the shell's working folder at the repository root. A `cd` into
    `crates/` makes a stray `crates/.claude` folder that breaks `cargo`.
- [task.md](task.md): sections 1 (W1, W2), 2, 3 (E1), 4, 7.
- [status.md](status.md): the E1 row.
- [session-strategy.md](../../session-strategy.md): "The review file".
- The change docs of this slice:
  - [roym-obligations](../../changes/roym-obligations/change.md)
    (`status: draft`): OB-1 to OB-4, OB-50, OB-61 (change.md:108-112, :169,
    :181); "Revocations that take effect from a time" (change.md:724-766);
    "Countersigns for every record" (change.md:768-782); open questions 11, 12
    and 21 (change.md:1257-1265, :1314-1318); Deviations (change.md:1344).
  - [roym-value-exchange](../../changes/roym-value-exchange/change.md)
    (`status: draft`): VX-22 (line 174) and "Signatures that outlive keys"
    (line 489).
- The E0 plan and its review, [slice-e0-review.md](slice-e0-review.md). E0 was
  docs only, so most of its findings were about text. Section 7.3 lists the
  kinds of findings this plan guards against.

task.md names exactly these two change docs for E1. No other change doc is
named for E1, and E1 edits no other change doc.

### Terms used in this plan

- **Master DID, delegated key.** A person or a service has one long-lived
  master key (its DID is the master DID). It signs a *delegation certificate*
  for a short-lived key, the delegated key (`temporary_did` in
  [`DelegationCertificate`](../../../../crates/identity/src/delegation.rs#L62)).
  Roym records are signed by the delegated key, and name the master as
  `issuer`.
- **Master anchor.** A small record that each master publishes, signed by the
  master key, as a pkarr DNS packet: `MasterAnchorPayload`
  ([master_anchor.rs:24](../../../../crates/core/src/dht_registry/master_anchor.rs#L24)).
  Its `revoked_keys` list names the delegated keys that the master has revoked.
  The community registry serves it; the Mainline DHT is a fallback.
- **Live-key reader.** Code that checks a key that is in use *now*: a
  connection handshake, a login, a mailbox call. For these a listed key is
  refused at once.
- **Record verifier.** `signed_record::verify`: it checks a signed record,
  which may be years old. Only the record verifier uses the new time and reason.
- **Revocation source.** What a caller of `verify` passes so that `verify` can
  ask "is this key revoked?" (`RevocationSource`,
  [verify.rs:13](../../../../crates/signed_record/src/verify.rs#L13)). Every
  caller today passes `EmptyRevocations`, which always answers "unknown".
- **Countersign.** A record by another identity that names record R and
  carries a time (change.md:768). In E1 only the generic rule is built; the
  record types that act as countersigns come in E2a and E3.
- **Dual build.** Each Roym service builds as a `wasm32-wasip2` component and,
  linked natively, through the shim (`syneroym-app-host` and
  `syneroym-app-host-native`). A host function must work in both.

## 1. What E1 does, in one paragraph

Today a master anchor lists revoked keys as plain strings, with no time and no
reason. E1 turns each entry into `RevokedKey { key, revoked_at_secs,
effective_from_secs, reason }`, with reason `retired` or `compromised`. Every
code that reads or writes the list changes in place. The live-key readers keep
today's rule: a listed key is refused at once. The record verifier gets the new
rule: a record signed with a `retired` key counts when it was signed before
`effective_from_secs`; a record signed with a `compromised` key counts only
with a countersign from another identity dated before that time. The check now
names the master, so an entry in one master's anchor never affects another
master's records. `roymctl identity revoke-key` and `RegistryClient::revoke_key`
take the reason and the time, and require the time for `compromised`. A new
host function lets a guest read a master's revoked keys, through both builds
and the shared `TestHost`, so that the `obligation` service (built in E3) can
build a revocation source. No Roym service passes a revocation source yet, so no
Roym record changes how it verifies in E1.

## How this is shown to an end user

- An end user of the Hub sees nothing new from E1. No screen changes.
- A person who manages keys from the command line sees one change: when they
  revoke a key with `roymctl identity revoke-key`, they now also say *why*
  (`retired`: the key was taken out of use; `compromised`: someone else may have
  it), and, for a compromised key, from what time it may have been misused.
- The first thing a Hub user can see in M08E comes in E3: Alice pays part of a
  price with an EEP she issues, and both Hubs show it in a wallet (demo story
  80). E1 is what lets that EEP stay valid after Alice later retires the key
  that signed it.

How a developer can see it work:

- `cargo run --bin roymctl -- identity revoke-key --help` lists `--reason` and
  `--effective-from`. Without `--effective-from`, `--reason compromised` stops
  with an error before any network call.
- `cargo nextest run -p syneroym-signed-record revocation` runs the time and
  countersign tables (OB-2, OB-3) and prints them passing.
- `cargo nextest run -p syneroym-substrate --test revoke_key_e2e`: a key revoked
  as `compromised` is refused at the handshake at once, and the anchor read back
  holds the entry with its reason and times.

## 2. Points for the owner

### 2.1 Questions

**Owner answers (2026-12-08).** Q1 (a), Q2 (a), Q3 (b), Q4 (a), Q5 (a),
Q6 (a). For Q1, the owner proposed a smaller anchor: it keeps only the entries
that readers still need, and an API serves the full list. That design goes to a
later slice, together with the Hub screen that revokes a key (backlog rows 1
and 2, section 8). The reason is under Q1. Q1's limit detail changes in P2.
Q3's consequence is that a person's anchor is refreshed only by hand; backlog
row 3 gets a target when E3 is planned. Q5 (a) is right for an explicit time;
the implicit "now" of `retired` is not weaker, as P1 fixes.

#### Q1. The master anchor holds far fewer entries in the new form

**The fact.** The master anchor is one DNS TXT record inside a pkarr packet.
pkarr refuses an encoded DNS packet over 1,000 bytes
(`SignedPacket::new`, `encoded_packet.len() > 1000`, in the cached
`pkarr-8.1.0/src/types/signed_packet.rs:272`). The packet holds a 12-byte
header, the name `syneroym.<52-character public key>`, 10 bytes of record
fields, the JSON payload, and one length byte per 255 bytes of text. A script
that copies this layout gives, for an ed25519 `did:key` (56 characters) and
10-digit times:

| Entry form | Bytes per entry | Entries that fit |
| --- | --- | --- |
| Today: a string `"did:key:…"` | 59 | 14 |
| Change doc: an object `{"key":…,"revoked_at_secs":…,"effective_from_secs":…,"reason":"compromised"}` | 152 | **5** |
| An array `["did:key:…",1765000000,1765000000,"compromised"]` | about 92 | **8** |

These are estimates from the layout. Test T7 signs a real anchor and measures
the exact number, with and without `revoke_list_registry`. Past the limit,
`MasterAnchorPayload::sign` fails with `RevokeError::Full`; it maps pkarr's
packet-too-large error to that same error, so the person sees the cause and the
revocation is not silently lost.

The `revoke_list_registry` field exists for this case, but no code reads it
([client.rs:569-583](../../../../crates/core/src/dht_registry/client.rs#L569)
only carries it forward; `docs/system-architecture.md:862` says the same).

**Options.**

- **(a) The array form, a hard limit, and a clear error.** The entry is stored
  as a 4-item JSON array. The Rust type keeps named fields. `revoke_key` refuses
  a new entry past the measured limit (about 8) with "this master anchor is
  full", before it signs. A backlog row records the overflow list (target TBD).
- **(b) The object form of the change doc, the same limit and error.** About 5
  entries. Easier to read in raw JSON.
- **(c) (a) plus an overflow list now.** The anchor names a second signed list
  by its hash, kept at the registry under `revoke_list_registry`. No limit, but
  a new registry endpoint, a second read in six readers, and a new failure mode
  (the anchor is readable and the list is not). This would grow E1 well past L.

**Recommendation: (a).** About 8 entries per master (T7 measures the exact
number) covers a person who replaces a device now and then for years. Instance
keys of a member service are listed in that member's own master anchor, not the
person's ([anchors.rs:73](../../../../crates/app_supervisor/src/anchors.rs#L73)),
so they do not use up the person's entries. The object form halves the room for
readability that only a developer reading raw JSON gains. The overflow list is
real work with its own design questions, and nothing in M08E needs more than 8
entries.

**The measured limit is not only a count (P2).** The estimates in the table use
no `revoke_list_registry` and a 56-character `did:key`. The signed JSON also
carries `revoke_list_registry`, and another tool may write a 64-character hex
key. Each of those makes the packet longer, so the real limit is 8 or fewer.
The plan therefore does both:
- `sign` refuses a packet that pkarr sizes over 1,000 bytes with the same
  `RevokeError::Full` as the count check. The message says the anchor has no
  room, not that a fixed count was reached, so a person sees the real cause.
- T7 measures the constant twice: with no link, and with a 45-character
  `revoke_list_registry` and a 64-character hex entry. `MAX_REVOKED_KEYS` is
  the smaller measured number. If that is 7 rather than 8, 7 is the answer.
  The test asserts that form signs and that one more entry is `Full`.

So Q1's answer is "at most 8, fewer with a registry link or a longer key form".
The early count check stays, because it is cheap and gives the same error.


**The cost of (a) that the owner should know.** Once a master reaches the
measured limit (8 entries, or 7 with a registry link and a long key form), it
cannot revoke a 9th key, even a compromised one, until the smaller anchor
below exists (backlog row 2). The error tells the person so. Q5 still lets them make an existing
entry stricter.

**The smaller anchor, and why it is a later slice.** The capacity numbers
above count possible entries, not keys revoked today. The owner asked whether
the anchor can hold only the entries still needed, with an API for the rest.
Who needs which entry:

| Entry | Live-key readers (router, auth, mailbox) | Record verifier |
| --- | --- | --- |
| The key still has an unexpired certificate | needed | needed |
| `retired`, every certificate expired | not needed: an expired certificate is refused anyway | not needed in practice: nobody else holds the key, so nobody signs after the cutoff |
| `compromised`, every certificate expired | not needed | needed forever: a record counts when its signer-written time is inside the certificate's period ([verify.rs:204](../../../../crates/signed_record/src/verify.rs#L204)), so a thief can sign today and write an old time |

So the smallest anchor holds the entries of keys with a live certificate, and
every `compromised` entry. A full list, signed by the master and named by its
hash in the anchor, holds every entry. Only the record verifier reads it, so
the six live-key readers do not change.

Dropping an entry is safe only if the master never certifies that key again.
That is not true today. A node's record-signing key is derived from the node
identity and the (owner, service) pair
([record_signer.rs:105](../../../../crates/core/src/record_signer.rs#L105)),
and each `roymctl roym enrol-signing` gives the same key a new certificate
([signing.rs:105](../../../../apps/roymctl/src/commands/roym/signing.rs#L105)).
If the anchor dropped that key's entry, a later enrolment would make the revoked
key work again, with no warning. So the smaller anchor needs three parts
together:

1. Drop an entry from the anchor only after its last certificate expires.
2. The signed full list, and a registry endpoint for it.
3. `roymctl identity delegate`, `roymctl session delegate` and
   `roymctl roym enrol-signing` refuse a key that is in the master's full list.

The entries that would leave the anchor are mostly Hub and `roymctl` session
keys, which are random and live 24 hours. Nobody revokes them today, because
no screen does it. The Hub "revoke a key" screen is what would fill an anchor,
so the three parts go into the slice that builds that screen. In M08E only EEP
issuers revoke keys, mostly a compromised record-signing key, which is rare.
Before the release no anchor needs a migration, so the format can change then.

Owner answer: (a), 2026-12-08. The limit's detail changes in P2: at most 8
entries, fewer with a registry link or a longer key form.

#### Q2. Where the anchor read goes in the WIT

The host function is new. Three places are possible:

- **(a) A new interface `revocations` inside the existing file
  `wit/signing/signing.wit`**, in package `syneroym:signing`, imported by the
  world `signing-import`. Each Roym crate links
  `wit/deps/signing/signing.wit` as a symbolic link to that one file
  (for example `crates/roym_catalog/wit/deps/signing/signing.wit`), so no new
  link is needed. Only a world that wants the read imports it: in E1 the
  dual-build fixture, in E3 `obligation`. The seven Roym worlds do not change.
- **(b) A new function in the `signing` interface itself.** The fewest lines,
  but every Roym world imports `signing`, so every Roym `bindings.rs` changes,
  and an interface whose doc says "signing a product record" gains a reader for
  checking one. `AppSigning` mirrors `signing` "function for function"
  ([lib.rs:119](../../../../crates/app_host/src/lib.rs#L119)), so it would also
  gain a function that has nothing to do with signing.
- **(c) A new package `syneroym:identity`.** The cleanest name, and the most
  wiring: a new Cargo feature in `syneroym-wit-interfaces`, new symbolic links
  in every crate that imports it, and two new `bindgen!` modules. The
  `translation` package, the newest one, touched about 40 files.

**Recommendation: (a).** It keeps one interface per job, as AGENTS.md asks for
WIT boundaries, and it costs one `add_to_linker` line, one trait and three trait
implementations. A component that only verifies records can import it without
`signing`.

Owner answer: (a), 2026-12-08.

#### Q3. A master anchor older than 24 hours

**The fact.** An anchor from the HTTP registry stops verifying 24 hours after
it was signed
([master_anchor.rs:150-163](../../../../crates/core/src/dht_registry/master_anchor.rs#L150)).
The App Supervisor republishes the anchor of each *member service* master
every 12 hours. A *person's* anchor is republished only when the person runs
`roymctl identity publish-anchor` (`docs/system-architecture.md:880`). The
person's substrate cannot do it: the person's master key is a file in the
`roymctl` folder (`identities/<name>.key`, `docs/system-architecture.md:1673`),
not on the node. The node holds only a key that the master delegated to. The
registry also keeps anchors in memory only, so a registry restart removes
them until the next publish. An EEP's
issuer and holder are persons. So, as the code is today, a person's anchor is
often more than 24 hours old, and a read through `resolve_master_anchor` fails.
Every EEP record would then verify with revocation status `unknown`.

A stale anchor is still signed by the master. Every entry it holds is true. It
can only miss entries that were added after it was signed. The master's own
republish already reads its anchor at any age, on purpose
(`fetch_own_master_anchor`,
[client.rs:451](../../../../crates/core/src/dht_registry/client.rs#L451)).

**Options.**

- **(a) Fresh anchors only.** The host function returns an anchor only when
  `verify()` passes (24 hours). Older → "unreadable" → status `unknown`.
- **(b) Any authentic anchor, with its age.** The host function returns the
  entries of any anchor whose signature verifies, with the anchor's signed
  time. The record verifier then uses a listed entry from an anchor of any age,
  and treats "not listed" as known (`Good`) only when the anchor is at most 24
  hours old. Otherwise "not listed" is `unknown`.

(b) does not mean that the reader keeps an old copy. The reader still reads the
anchor from the registry, with the cache of D-E1-10. It only changes what the
reader does with an anchor older than 24 hours. Today it throws the whole anchor
away. Under (b) it keeps the listed entries, but it does not conclude "this key
is not revoked". The 24-hour rule exists because someone could replay an older
signed anchor to hide a newer revocation. Only the "not revoked" conclusion can
be wrong in that case.

**Recommendation: (b).** A revocation that the master published is never
hidden because the master was late to republish, and an old anchor never claims
that a key is clean. The live-key readers do not change: they still call
`resolve_master_anchor`, which keeps the 24-hour rule. A backlog row records
that a person's anchor is refreshed only by hand (section 8).

Owner answer: (b), 2026-12-08. A person's anchor is refreshed only by hand, so
most people's anchors will be old and most records will show "revocation not
checked". Backlog row 3 gets a target when E3 is planned.

#### Q4. Is `--reason` required on `roymctl identity revoke-key`?

- **(a) Required, no default.**
- **(b) Default `retired`.**

**Recommendation: (a).** `retired` trusts the time that the signer wrote in a
record. If a stolen key is marked `retired` by mistake, the thief can sign a new
record, write a time before `effective_from`, and the record counts.
`compromised` does not trust that time; it needs a countersign. A default of
`retired` would make the unsafe choice the easy one. A person who revokes a key
should say which case it is. The supervisor's `revoke-instance` always writes
`retired` (change.md:753), so no script that revokes instance keys changes.

Owner answer: (a), 2026-12-08.

#### Q5. Revoking a key that is already listed

Today a second revoke of the same key republishes the same list
([client.rs:575](../../../../crates/core/src/dht_registry/client.rs#L575)).
With a reason and a time, a second revoke can say something new: for example,
a key retired last month turns out to have been stolen.

- **(a) A stricter entry replaces the old one; the same entry is a no-op; a
  weaker one is refused.** Stricter means: `retired` → `compromised`, or the
  same reason with an earlier `effective_from_secs`. Weaker is the reverse:
  `compromised` → `retired`, or the same reason with a later
  `effective_from_secs`. A weaker entry makes more old records count again.
- **(b) The first entry always stays.** A second revoke is a no-op.
- **(c) The last entry always wins.**

**Recommendation: (a).** (b) leaves no way to report a theft that is found
later. (c) lets a mistake, or a person under pressure, quietly weaken a
compromise to `retired`, which would make every record dated before the new
time count again. The change doc says `revoke_key` "keeps every earlier entry
unchanged" (change.md:752); (a) keeps every *other* entry unchanged, and the
implementer writes this in the Deviations (section 2.3).

One case is not "weaker": a request with no explicit time. `retired` with no
`--effective-from` means "now". A plain repeat would look like the same reason
with a later time and fail, so the repeat must be a successful no-op when the
key is already listed, whatever the stored reason and time. The same holds for
the supervisor's `revoke-instance`, which always writes `retired` with no
explicit time: its second step, the local exclusion, must still run after a
repeated verb. `Weaker` stays for an explicit later time, and for `compromised`
→ `retired`.

Owner answer: (a), 2026-12-08. This is right for an explicit time. The implicit
"now" of `retired` is not weaker, per P1.

#### Q6. A countersign whose own key was not checked

OB-3 says a countersign counts when it "verifies on its own" and "its own key
needs no countersign". When the verifier could not read the countersigner's
anchor, it cannot tell whether that key needs a countersign.

- **(a) It does not count.** The countersign record must verify with
  revocation status `Good`.
- **(b) It counts.** Status `unknown` is enough.

**Recommendation: (a).** A countersign is only used after the signer's key was
revoked as `compromised`, so this path is about evidence under attack, and it
should fail closed. The cost: `obligation` (E3) must read the holder's anchor
as well as the issuer's, which OB-4 already asks for. When the holder's anchor
cannot be read, the EEP record shows "signed with a key revoked as compromised"
until a later read succeeds.

Owner answer: (a), 2026-12-08.

### 2.2 Points found while reading

1. **The anchor holds 5 entries in the change doc's form, not 14** (Q1).
2. **Three live-key readers are missing from the change doc's table**
   (change.md:747-754). Besides the auth service, the mailbox caller check and
   the UCAN edge check, these read `revoked_keys` too:
   - the router handshake, for every inbound stream and every on-behalf proof
     ([handshake.rs:141](../../../../crates/router/src/handshake.rs#L141), in
     `verify_presented`);
   - the sender's mailbox poll, which ignores a `delivered` or `rejected`
     receipt signed by a revoked receiver key
     ([poll.rs:145](../../../../crates/router/src/proxy/mailbox/poll.rs#L145),
     `revoked_keys` at :151);
   - the receiver's mailbox pull, which rejects a message from a revoked sender
     instance ([message.rs:151](../../../../crates/router/src/mailbox_pull/message.rs#L151)).
   All three check a live key, so all three keep "refused at once". E1 changes
   them, OB-50's tests cover them, and the implementer records the longer list
   in the Deviations (section 2.3).
3. **`RevocationSet` never answers `Good`.** Its `check_did` and
   `check_record` answer `Revoked` or `Unknown`
   ([verify.rs:36-51](../../../../crates/signed_record/src/verify.rs#L36)), and
   `verify` marks the status `Unknown` when any of the three checks is
   `Unknown` (:236-244). So with today's rule, a source built from anchors would
   still give `unknown` for every record. D-E1-4 changes the status rule.
4. **A person's anchor is refreshed only by hand** (Q3).
5. **The architecture doc contradicts itself.** `docs/system-architecture.md:872`
   says "No `roymctl` command revokes the delegated key of a person", and the
   "Envisioned" note under it says the same, but
   `docs/system-architecture.md:1674` and `docs/developer-guide.md:2258`
   describe `roymctl identity revoke-key`, which exists
   ([identity.rs:61](../../../../apps/roymctl/src/commands/identity.rs#L61)).
   E1 rewrites that paragraph anyway (section 9).
6. **An anchor in today's string form will not parse after E1.** The product is
   not released, so the format changes in place, with no migration (owner rule).
   What happens to an old anchor: `resolve_master_anchor` fails, so live-key
   readers fail closed, as for a missing anchor; `republish_with` stops with an
   error and never publishes an empty list over it
   ([client.rs:443-449](../../../../crates/core/src/dht_registry/client.rs#L443)).
   The community registry keeps anchors in memory only, so a registry restart
   clears old anchors; then each master publishes again. The developer guide
   gets one sentence about this (section 9).
7. **`AnchorWriter::revoke_instance` takes no reason**
   ([anchors.rs:32](../../../../crates/app_supervisor/src/anchors.rs#L32)).
   D-E1-8 passes the entry in, so the supervisor's own unit test can check that
   it is `retired` with no network.
8. **No Roym guest reads an anchor today, and the native capability path is
   separate.** Container services reach `signing` through native JSON-RPC
   dispatch (`crates/control_plane/src/synsvc_native.rs:247`). E1 does not add
   the anchor read there (section 11).
9. **Only one delegation level.** A certificate is master → one key
   ([delegation.rs:62-75](../../../../crates/identity/src/delegation.rs#L62)),
   so "the signing key" is always `cert.temporary_did`, and there is no middle
   key to check.

### 2.3 Deviations the implementer writes

E1 changes the design in [roym-obligations](../../changes/roym-obligations/change.md),
which owns the revocation design (change.md:724-782). The implementer adds these
rows to its `## Deviations`, under a new heading "Different from the design
(E1)", in step S7, after the owner has answered section 2.1:

- The entry's JSON form (Q1), the measured limit (at most 8, fewer with a
  registry link or a longer key form), and the `Full` error that covers both
  the count and pkarr's packet-size failure (P2).
- Three more live-key readers (point 2), all "refused at once".
- The anchor read is the interface `revocations` in `syneroym:signing` (Q2).
- An anchor of any age gives its listed entries; "not listed" is known only for
  an anchor at most 24 hours old (Q3).
- A second revoke of a listed key (Q5): "keeps every earlier entry unchanged"
  becomes "keeps every other entry unchanged". A repeated `retired` with no
  explicit time is a successful no-op, whatever the stored entry (P1).
- The revocation status says whether the signing key was checked; the issuer
  and record lists only refuse (D-E1-4).
- A reader takes `min(effective_from_secs, revoked_at_secs)`, so a bad entry
  written by another tool never makes a revocation start later (D-E1-2). A
  republish repairs such a carried entry to the smaller time, so it can always
  refresh (P5).
- A countersign must itself verify with status `Good` (Q6).

[roym-value-exchange](../../changes/roym-value-exchange/change.md) gets no row:
VX-22's rule is built as the overview states it, and the obligations doc
already records that only `obligation` passes a source in M08E (OQ 12,
change.md:1356).

## 3. What E1 meets

### 3.1 Criteria, per change doc

**roym-obligations**

| Row | What E1 builds | Test (section 7) |
| --- | --- | --- |
| OB-1 | `RevokedKey` with the four fields and two reasons. `effective_from_secs > revoked_at_secs` is refused when the entry is built and when the anchor is signed. | T1, T7 |
| OB-2 | The `retired` rule in `verify`. | T3 |
| OB-3 | The `compromised` rule and `Countersign`, with every refusal case of the row. | T4 |
| OB-4, host function part | The `revocations` host function, both builds, `TestHost`, and `roym_core::revocations::load`. The service test through `obligation` is E3. | T10 to T13 |
| OB-50 | Six live-key readers keep "refused at once", in both key forms where they accept both; an entry in another master's anchor has no effect on a record. | T5, T6, T8 |
| OB-61 | `RegistryClient::revoke_key` and `roymctl identity revoke-key` require `effective_from_secs` for `compromised`. | T7, T9 |

E1 also builds what OB-28, OB-49 and OB-56 rest on (the countersign rule), but
those rows need the EEP and receipt records and are tested in E2a and E4b.

**roym-value-exchange:** VX-22, the rule only (T3, T4). No Roym service passes
a revocation source until E3.

### 3.2 Schema versions

- `master_anchor_v1` keeps its name. Its `revoked_keys` entries change form in
  place (point 6). No version bump: the product is not released, and a version
  ladder is not wanted (owner rule).
- No Roym record type, card or stored row changes. `RECORD_TYPES` is unchanged.
- One new WIT interface, `syneroym:signing/revocations@0.1.0`. The package
  version stays `0.1.0`: the product is not released, and no existing
  function changes.

## 4. Behaviour-change audit

Everything not in this table stays as it is.

| Change | Where | Who sees it |
| --- | --- | --- |
| A master anchor's `revoked_keys` entries are `RevokedKey`, not strings, in the JSON form of Q1 | [master_anchor.rs:27](../../../../crates/core/src/dht_registry/master_anchor.rs#L27) | Every anchor reader and writer; the registry stores the new form as is |
| An anchor in the string form no longer parses | same | Point 6 |
| `MasterAnchorPayload::sign` refuses an entry with `effective_from_secs > revoked_at_secs`, an anchor past the measured entry limit, and a packet that pkarr sizes over 1,000 bytes (the same `Full` error) | [master_anchor.rs:45](../../../../crates/core/src/dht_registry/master_anchor.rs#L45) | Writers |
| `RegistryClient::revoke_key` takes a `Revocation` (reason and optional time); `compromised` without a time, or a time in the future, is refused; a listed key follows Q5, and a `retired` with no explicit time is a no-op; a full anchor is refused | [client.rs:553](../../../../crates/core/src/dht_registry/client.rs#L553) | `roymctl`, the supervisor |
| `RegistryClient::republish_with` repairs a carried entry whose `effective_from_secs` is after `revoked_at_secs` to the smaller time | [client.rs:562](../../../../crates/core/src/dht_registry/client.rs#L562) | Internal; a stored bad entry never blocks a refresh (P5) |
| `RegistryClient::publish_master_anchor` takes `Vec<RevokedKey>` | [client.rs:391](../../../../crates/core/src/dht_registry/client.rs#L391) | Internal; tests |
| `roymctl identity revoke-key` gains `--reason <retired\|compromised>` (required, Q4) and `--effective-from <TIME>` | [identity.rs:61](../../../../apps/roymctl/src/commands/identity.rs#L61) | A person at the command line |
| The supervisor's `revoke-instance` writes `retired`, `effective_from_secs` = now | [revoke.rs:177](../../../../crates/app_supervisor/src/service/verbs/revoke.rs#L177) | Operators: no visible change |
| `RevocationSource` gains `check_key(master, key)`; `RevocationSet` holds anchors per master | [verify.rs:13](../../../../crates/signed_record/src/verify.rs#L13) | Code only; no production caller builds a source today |
| `verify` applies the time and countersign rule to the signing key. New errors `KeyRetired` and `KeyCompromised` | [verify.rs:158](../../../../crates/signed_record/src/verify.rs#L158) | Only a caller that passes a source. Every Roym caller passes `EmptyRevocations`, so **no Roym record verifies differently in E1** |
| `verify` checks the signature before the anchor key rule. A record whose anchor entry is `retired` or `compromised` *and* has a bad signature now fails with `BadSignature`, not `KeyRetired`/`KeyCompromised`. The old `check_did(signer)` refusal stays (P9), so a key listed in `revoked_dids` still fails before the signature | same | Error text only; no result changes |
| `revocation_status` comes from the signing-key check alone (D-E1-4); a record signed by a service key with no anchor is `Unknown` | same | With `EmptyRevocations` it is still `Unknown`, as today |
| `VerifyOptions` gains `countersigns` (empty by default); `VerifiedRecord` gains `countersigned_by` | [verify.rs:55](../../../../crates/signed_record/src/verify.rs#L55), :123 | Code only |
| New interface `syneroym:signing/revocations` with `revoked-keys(master)` | `crates/wit_interfaces/wit/signing/signing.wit` | Components that import it (the fixture in E1) |
| `MasterAnchorResolver` gains `resolve_master_anchor_any_age`; both read methods share one private body with a freshness choice | [client.rs:591](../../../../crates/core/src/dht_registry/client.rs#L591) | Code only; every test double keeps compiling |
| The live-key readers call `MasterAnchorPayload::lists_key` | auth, mailbox caller, UCAN edge, handshake, mailbox poll and pull | **No change in result**: a listed key is refused at once, whatever its time and reason |

What does **not** change: the 24-hour rule for live-key readers; the 5-second
handshake timeout; the mailbox caller's 15-second cache; the UCAN edge rule
that an unreadable anchor counts as not revoked; the issuer check and the
record-id check in `verify` (they still refuse a listed issuer or record);
every Roym service's verify calls; every wire method, record and card; the Hub.

## 5. Decisions this plan makes

### D-E1-1. Where the types live

`RevokedKey`, `RevocationReason` and `AnchorRevocations` live in
`syneroym-signed-record`, in a new module `src/revocation.rs`. `syneroym-core`
already depends on it (`crates/core/Cargo.toml:26`), so the anchor payload
uses the same type, and a guest gets it through `roym_core::record` with no new
dependency. The existing `RevocationCheck`, `RevocationSource`,
`EmptyRevocations` and `RevocationSet` move there too, and `lib.rs` keeps
re-exporting every name it exports today
([lib.rs:33](../../../../crates/signed_record/src/lib.rs#L33)), plus the new
ones.

```rust
// crates/signed_record/src/revocation.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RevocationReason { Retired, Compromised }

/// One entry of a master anchor's revoked-key list.
/// JSON form: ["did:key:…", revoked_at_secs, effective_from_secs, "retired"|"compromised"]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevokedKey {
    pub key: String,
    pub revoked_at_secs: u64,
    pub effective_from_secs: u64,
    pub reason: RevocationReason,
}
// Serialize/Deserialize by hand as a 4-tuple (serde's tuple form of
// (String, u64, u64, RevocationReason)). Deserialize does NOT check the time
// rule.

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RevokedKeyError {
    #[error("effective_from_secs {effective_from_secs} is after revoked_at_secs {revoked_at_secs}")]
    EffectiveAfterRevoked { effective_from_secs: u64, revoked_at_secs: u64 },
}

impl RevokedKey {
    /// The writer's constructor. Refuses effective_from_secs > revoked_at_secs.
    pub fn new(key: String, revoked_at_secs: u64, effective_from_secs: u64,
               reason: RevocationReason) -> Result<Self, RevokedKeyError>;
    /// The check `new` runs, for an entry built another way.
    pub fn check(&self) -> Result<(), RevokedKeyError>;
    /// The time the record verifier uses: min(effective_from_secs, revoked_at_secs).
    pub fn effective_from(&self) -> u64;
}

/// What a reader learned from one master's anchor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnchorRevocations {
    pub entries: Vec<RevokedKey>,
    /// The anchor's own signed time, in seconds (the pkarr timestamp is in
    /// microseconds; the reader divides).
    pub signed_at_secs: u64,
}

/// How old an anchor may be for "not listed" to count as known.
pub const ANCHOR_FRESH_SECS: u64 = 24 * 60 * 60;
```

The JSON form is the 4-item array of Q1 (a); the Rust type keeps named fields.
The comments above name plan ids for the reader. Write each comment again as a
plain "why", with no id, section or line number. Where a comment states a real
rule (the array form, the 24-hour meaning), keep that text and drop only the id.

The public surface of the anchor payload is re-exported from
`syneroym_core::dht_registry`: `RevokedKey` and `RevocationReason` (from
`syneroym-signed-record`) and `Revocation` and `RevokeError` (from
`master_anchor.rs`). The six crates whose tests name an entry (`auth`, `mailbox`,
`router`, `coordinator-iroh`, `community-registry`, `app-supervisor`) already
depend on `syneroym-core`, so no Cargo dependency is added. They build an entry
with `RevokedKey::new(did.to_string(), 0, 0, RevocationReason::Retired)`, so
there is no per-crate test helper to duplicate (P7).

### D-E1-2. Write strictly, read leniently

- A **writer** refuses a bad entry: `RevokedKey::new`, and
  `MasterAnchorPayload::sign`, which calls `check` on every entry before it
  builds the packet. So no code of ours can publish one.
- A **reader** parses an entry with no time check, and uses
  `effective_from()`, the smaller of the two times. A bad entry from another
  tool therefore never makes a revocation start *later* than it was written.
- **A republish repairs a carried entry.** `republish_with` writes each carried
  entry back with `effective_from_secs = effective_from()` before `sign`. An
  entry from another tool that breaks the time rule is fixed, instead of
  blocking every refresh of that master (P5). The entry being added still goes
  through `Revocation::entry`, so it is strict.
- An unknown `reason` string makes the whole anchor fail to parse. Only the
  master can sign its anchor, so this happens only through the master's own
  bug, and live-key readers then fail closed, as for a missing anchor.

### D-E1-3. The source names the master

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyCheck {
    /// The master's anchor was read and does not list the key, and the
    /// anchor is at most ANCHOR_FRESH_SECS old.
    NotListed,
    /// The master's anchor (of any age) lists the key.
    Listed(RevokedKey),
    /// No anchor for this master, or a stale anchor that does not list the key.
    Unknown,
}

pub trait RevocationSource {
    /// The entry of `master`'s own anchor that names `key`. An entry in any
    /// other master's anchor is never returned.
    fn check_key(&self, master: &str, key: &str) -> KeyCheck;
    /// Unchanged: a revoked issuer DID.
    fn check_did(&self, did: &str) -> RevocationCheck;
    /// Unchanged: a revoked record id.
    fn check_record(&self, record_id: &str) -> RevocationCheck;
}

impl RevocationSource for EmptyRevocations { /* check_key → Unknown; the rest as today */ }

#[derive(Debug, Clone)]
pub struct RevocationSet {
    now_secs: u64,
    anchors: BTreeMap<String, AnchorRevocations>,
    revoked_dids: BTreeSet<String>,     // kept, same meaning
    revoked_records: BTreeSet<String>,  // kept, same meaning
}
impl RevocationSet {
    /// The only constructor: the staleness rule needs a real "now". There is
    /// no `Default`, because a zero clock would make every anchor look fresh.
    pub fn new(now_secs: u64) -> Self;
    pub fn with_revoked_did(self, did: impl Into<String>) -> Self;
    pub fn with_revoked_record(self, record_id: impl Into<String>) -> Self;
    /// Replaces any anchor already held for `master`.
    pub fn add_anchor(&mut self, master: &str, anchor: AnchorRevocations);
}
// check_key: anchor missing → Unknown. Otherwise take every entry whose key
// matches. If there is none: fresh → NotListed, stale → Unknown. If there are
// some: Listed(strictest), where compromised wins over retired, and the
// smaller effective_from() wins inside one reason.
```

This follows Q3 (b). Under Q3 (a), `check_key` answers `NotListed` for every
anchor it holds, because the reader only returns fresh ones.

`check_did` keeps its name. The doc's "the check on the issuer DID itself keeps
today's meaning" (change.md:764) holds: `verify` still calls
`check_did(issuer)` and refuses `Revoked`.

The strictest matching entry (P4) means a duplicated key in an anchor signed by
another tool cannot weaken a revocation: a `compromised` entry wins over
`retired`, and an earlier time wins over a later one. `RevocationSet` has no
`Default` and its two sets are private (P3), so a caller cannot build one with a
zero clock and make a 30-day-old anchor look fresh. The tests that build one
use `new(now)` and the `with_*` methods.

### D-E1-4. The revocation status reflects the signing key

`VerifiedRecord.revocation_status` is `Good` when `check_key` answered
`NotListed`, or `Listed` and the record passed the rule. It is `Unknown` when
`check_key` answered `Unknown`. `check_did` and `check_record` still fail the
record on `Revoked`, but their `Unknown` no longer makes the status `Unknown`,
because no code anywhere fills those two lists (point 3). With
`EmptyRevocations` the status stays `Unknown`, as today, so the one caller that
reads the status ([intent.rs:549](../../../../crates/roym_core/src/intent.rs#L549))
sees no change.

A record with no delegation (the master signed it itself) checks
`check_key(issuer, issuer)`. A master never lists itself (`roymctl` refuses it,
[identity.rs:320](../../../../apps/roymctl/src/commands/identity.rs#L320)), so
with a fresh anchor this is `Good`.

A record signed with `principal::service` also has no delegation, but its
issuer is the service's own derived `did:key`, which publishes no anchor. So
`check_key(issuer, issuer)` finds no anchor and the status is `Unknown` in every
case. That is not a bug: `roym_core::revocations::load` must not be asked for
such a master, because its read can only fail and would be cached as a failure
(P14).

### D-E1-5. The rule in `verify`

`verify` keeps its steps up to the signature. Then it computes `record_id`, and
calls one new helper in `revocation.rs`:

```rust
/// Applies the master's entry for `signer` to the record.
/// Ok(status, countersigned_by).
pub(crate) fn check_signing_key(
    source: &dyn RevocationSource,
    countersigns: &[Countersign],
    issuer: &str,
    signer: &str,
    record_id: &str,
    issued_at_secs: u64,
) -> Result<(RevocationStatus, Option<String>), VerifyError>
```

Pseudo-code:

```text
match source.check_key(issuer, signer):
  NotListed -> Ok((Good, None))
  Unknown   -> Ok((Unknown, None))
  Listed(e) ->
    t0 = e.effective_from()
    match e.reason:
      Retired ->
        if issued_at_secs < t0 { Ok((Good, None)) }
        else { Err(KeyRetired { key: signer, effective_from_secs: t0 }) }
      Compromised ->
        for c in countersigns:
          if c.names_record_id == record_id
             && c.issuer != issuer          // another master
             && c.at_secs < t0              // dated before
          { return Ok((Good, Some(c.record_id))) }
        Err(KeyCompromised { key: signer, effective_from_secs: t0 })
```

Then `verify` runs today's `check_did(issuer)` and `check_record(record_id)`
refusals. New `VerifyError` variants:

```rust
#[error("signing key '{key}' was retired from {effective_from_secs}")]
KeyRetired { key: String, effective_from_secs: u64 },
#[error("signing key '{key}' was revoked as compromised from {effective_from_secs}, and no countersign dated before that was given")]
KeyCompromised { key: String, effective_from_secs: u64 },
```

The existing `check_did(&signer_did)` call stays where it is, with its
`Revoked` refusal (P9). Only the anchor rule is new. So `revoked_dids` keeps
exactly today's meaning for a delegated key, and a later caller that fills it
still gets the refusal it expects.

`RevokedKey(String)` stays, for a revoked issuer. Nothing outside
`signed_record` matches `VerifyError` exhaustively (checked: no `match` on its
variants outside the crate), so the new variants break no caller.

### D-E1-6. Countersigns cannot chain

```rust
/// A record by another identity that names a record and carries a time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Countersign {
    names_record_id: String,
    issuer: String,
    at_secs: u64,
    record_id: String,
}

impl Countersign {
    /// From a record that verified on its own. `names_record_id` is the record
    /// id that `countersign`'s payload names; the caller reads it, because only
    /// the caller knows the payload's type.
    /// None when `countersign` was itself saved by a countersign
    /// (`countersigned_by.is_some()`), or its status is not Good.
    pub fn from_verified(countersign: &VerifiedRecord, names_record_id: &str) -> Option<Self>;
}
```

The fields are private, so a `Countersign` can only come from a
`VerifiedRecord`. A countersign whose own key is `compromised` either failed to
verify (no countersign given for it) or was saved by one (`countersigned_by`
set), so `from_verified` gives `None` in both cases: the rule never chains. A
countersign also needs status `Good`, not `Unknown` (Q6). E2a adds a second
constructor for a mailbox `stored` receipt, which is not an envelope.

`VerifyOptions` gains `pub countersigns: &'a [Countersign]` (empty in `new`)
and `with_countersigns(&'a [Countersign])`. `VerifiedRecord` gains
`pub countersigned_by: Option<String>`. No code outside `signed_record` builds
either struct with a struct literal (checked by `grep`), so adding fields breaks
nothing.

### D-E1-7. The anchor entry, the write rules and the limit, in `core`

In [master_anchor.rs](../../../../crates/core/src/dht_registry/master_anchor.rs):

```rust
pub revoked_keys: Vec<RevokedKey>,   // was Vec<String>

/// The largest entry count that still fits the pkarr packet. The capacity
/// test measures it with a registry link and a long key form; the value
/// below is the estimate.
pub const MAX_REVOKED_KEYS: usize = 8;

impl MasterAnchorPayload {
    /// The live-key rule: any entry names `key`, whatever its time and reason.
    pub fn lists_key(&self, key: &str) -> bool;
    /// Adds or replaces the entry for `key` by the rule of Q5, and checks the
    /// limit. Every other entry stays as it is. A request with no explicit
    /// time is never weaker.
    pub fn with_revocation(
        self,
        key: &str,
        revocation: &Revocation,
        now_secs: u64,
    ) -> Result<Self, RevokeError>;
}

/// What a person asks for. `effective_from_secs: None` means "now"; it is
/// refused for Compromised.
pub struct Revocation { pub reason: RevocationReason, pub effective_from_secs: Option<u64> }
impl Revocation {
    pub fn retired_now() -> Self;
    /// Builds the entry. Refuses a time after `now_secs` and a missing time
    /// for Compromised.
    pub fn entry(&self, key: &str, now_secs: u64) -> Result<RevokedKey, RevokeError>;
}

#[derive(Debug, thiserror::Error)]
pub enum RevokeError {
    #[error("a compromised key needs --effective-from: the earliest time it may have been misused")]
    CompromisedNeedsTime,
    #[error("the effective time {0} is in the future")]
    EffectiveInFuture(u64),
    #[error("key {key} is already revoked as {reason} from {effective_from_secs}; a weaker revocation is not allowed")]
    Weaker { key: String, reason: RevocationReason, effective_from_secs: u64 },
    #[error("this master anchor has no room for another revoked key (the encoded anchor is at most 1,000 bytes)")]
    Full,
    #[error(transparent)]
    Entry(#[from] RevokedKeyError),
}
```

`sign` calls `check()` on every entry and refuses more than `MAX_REVOKED_KEYS`
entries before it builds the packet. It also matches
`SignedPacketBuildError::PacketTooLarge` to `Full`, so a packet over pkarr's
1,000-byte cap gives the same clear error as the count check (P2).

Rule of Q5 (a) inside `with_revocation`:
- Build `new` with `revocation.entry(key, now_secs)`.
- If the key is new, `Full` when the list already has `MAX_REVOKED_KEYS`
  entries; otherwise push it.
- If the key is already listed as `old`, a request with no explicit time and
  reason `retired` returns `Ok(self)` unchanged, whatever `old` says. This is
  the implicit "now", and a repeated `retired` or `revoke-instance` must
  succeed (P1).
- Otherwise `new` replaces `old` when it is stricter: `old` is `retired` and
  `new` is `compromised`, or the same reason and
  `new.effective_from() < old.effective_from()`.
- It is a no-op when the reason and `effective_from()` are equal. Otherwise
  `Weaker`.
Replacing does not change the count, so a full anchor can still make an entry
stricter.

`RegistryClient::revoke_key(master, key_did, revocation: &Revocation,
sync_dht)` passes the request to `republish_with`, which fetches the stored
payload, repairs each carried entry to `effective_from()` (D-E1-2), applies
`with_revocation(key, revocation, now)` and publishes. `now` is read once, at
the start. `publish_master_anchor` takes `Vec<RevokedKey>`.

Putting the rules in `master_anchor.rs` (167 lines today) makes them pure, so
the tests of OB-61's rules need no registry, and `client.rs` (606 lines) grows
only by the changed signatures.

### D-E1-8. The writers

- **`roymctl identity revoke-key`** gains:
  - `--reason <retired|compromised>`: required (Q4), a `clap::ValueEnum`.
  - `--effective-from <TIME>`: RFC 3339 (`2026-12-01T09:00:00Z`) or Unix
    seconds. Required for `compromised`. For `retired` it defaults to now.
    `chrono` is already a dependency of `roymctl` (`apps/roymctl/Cargo.toml:36`).
  - A pure helper `revocation_from_args(reason, effective_from: Option<&str>)
    -> anyhow::Result<Revocation>` that parses the time and refuses
    `compromised` without one, **before** any key file or network is touched.
    `identity::revoke_key` (public, used by the e2e test) takes the
    `Revocation`.
- **The supervisor.** `AnchorWriter::revoke_instance(master, instance_did)`
  ([anchors.rs:32](../../../../crates/app_supervisor/src/anchors.rs#L32))
  gains a third argument, `revocation: &Revocation`. `record_revocation`
  ([revoke.rs:177](../../../../crates/app_supervisor/src/service/verbs/revoke.rs#L177))
  passes `Revocation::retired_now()`. The test double `RecordingAnchorWriter`
  records it, so the existing test
  [rotation.rs:676](../../../../crates/app_supervisor/src/service/tests/rotation.rs#L676)
  can assert `retired` with no network. Add a test that runs
  `record_revocation` twice with a writer that stores entries: both calls
  succeed, so a repeated `revoke-instance` still reaches its local exclusion
  (P1).
- **`mailbox/test_support.rs`** `Anchors::revoke`
  ([test_support.rs:141](../../../../crates/mailbox/src/test_support.rs#L141))
  pushes a `RevokedKey` (`retired`, times 0) when the key is not listed yet.

### D-E1-9. The live-key readers

Each reader replaces its `contains` or `iter().any` with
`anchor.lists_key(...)` (or, for the poll's cached slice, an `iter().any(|e|
e.key == ...)` over `&[RevokedKey]`):

| Reader | Today | After |
| --- | --- | --- |
| auth service, [service.rs:292-296](../../../../crates/auth/src/service.rs#L292) | `contains(temp_did) \|\| contains(hex)` | `lists_key(temp_did) \|\| lists_key(hex)`, both key forms (OB-50) |
| mailbox caller check, [caller.rs:105](../../../../crates/mailbox/src/caller.rs#L105) | `contains(instance_did)` | `lists_key(instance_did)` |
| UCAN edge check, [revocation.rs:25](../../../../crates/core/src/dht_registry/revocation.rs#L25) | `iter().any(\|k\| k == audience)` | `lists_key(audience)` |
| router handshake, [handshake.rs:141](../../../../crates/router/src/handshake.rs#L141) | `contains(temporary_did)` | `lists_key(temporary_did)` |
| mailbox poll, [poll.rs:145-165](../../../../crates/router/src/proxy/mailbox/poll.rs#L145) | caches `Vec<String>`; `contains` | caches `Vec<RevokedKey>`; `iter().any(\|e\| e.key == …)` |
| mailbox pull, [message.rs:151](../../../../crates/router/src/mailbox_pull/message.rs#L151) | `iter().any(\|k\| k == sender)` | `iter().any(\|e\| e.key == sender)` |

The hex form stays matched only by the auth service, as today. No writer of ours
writes a hex entry (`revoke_key` requires a `did:key`), and the readers do not
check the key form, so an entry written in hex by another tool still works for
the auth service.

### D-E1-10. The anchor reader on the host

A new file `crates/core/src/dht_registry/revocation_reader.rs`:

```rust
pub struct RevocationReader {
    resolver: Arc<dyn MasterAnchorResolver>,
    cache: Mutex<HashMap<String, Cached>>,   // std Mutex; held only for a lookup or an insert
}
struct Cached { at: Instant, result: Result<AnchorRevocations, ReadError> }

pub enum ReadError { InvalidMaster(String), Unreadable(String) }

const READ_TIMEOUT: Duration = Duration::from_secs(5);   // as the handshake
const FOUND_TTL: Duration = Duration::from_secs(300);
const FAILED_TTL: Duration = Duration::from_secs(60);
const MAX_CACHED: usize = 1024;                          // evict expired, then oldest

impl RevocationReader {
    pub fn new(resolver: Arc<dyn MasterAnchorResolver>) -> Self;
    /// `master` must be a did:key (checked with substrate::resolve_did_key).
    pub async fn read(&self, master: &str) -> Result<AnchorRevocations, ReadError>;
}
```

`read` calls `resolver.resolve_master_anchor_any_age(master)` under the
timeout, converts `timestamp` (microseconds) to seconds, and caches both
answers. When the cache is full it evicts expired entries first, then the
oldest, so one caller that names many masters cannot flush every other entry
(P12). Two concurrent reads of one master are not joined; that is left out.
A new trait method, with a default:

```rust
#[async_trait::async_trait]
pub trait MasterAnchorResolver: fmt::Debug + Send + Sync {
    async fn resolve_master_anchor(&self, master_id: &str) -> Result<MasterAnchorPayload, anyhow::Error>;
    /// For record verification only: an anchor whose signature verifies,
    /// whatever its age. Live-key checks must use `resolve_master_anchor`.
    async fn resolve_master_anchor_any_age(&self, master_id: &str) -> Result<MasterAnchorPayload, anyhow::Error> {
        self.resolve_master_anchor(master_id).await
    }
}
```

`RegistryClient` overrides it: the HTTP registry with `verify_signature` (the
path `fetch_own_master_anchor` already takes), then the DHT, which today does
not check the age anyway (backlog row at `deferred-backlog.md:198`). Both public
methods call one private body with a `Freshness` argument (`Fresh24h` keeps
`verify()`, `AnySignedAge` uses `verify_signature()`), so the 70-line HTTP-then-DHT
body exists once and `cargo dupes` does not count a copy (P12). The existing
test doubles keep the default. Under Q3 (a) this method is not added, and
`read` calls `resolve_master_anchor`.

**Where it lives on the host.** `NodeRecordSigner`
([record_signer.rs:71](../../../../crates/core/src/record_signer.rs#L71))
gains `revocations: OnceLock<Arc<RevocationReader>>`,
`set_revocation_reader(&self, Arc<RevocationReader>)` and
`revocation_reader(&self) -> Option<&Arc<RevocationReader>>`. The signer
already reaches every `HostState` and both builds
([router.rs:442](../../../../crates/substrate/src/runtime/router.rs#L442),
[roym.rs:118](../../../../crates/substrate/src/runtime/roym.rs#L118),
[dual_build_fixture.rs:70](../../../../crates/substrate/src/runtime/dual_build_fixture.rs#L70)),
so no new field has to be threaded through the engine, the factory and the
runtime. In `router.rs`, build one `Arc<RegistryClient>` before the publisher
(around line 211), give it to the publisher and to the reader, and do not build
a second client: with the DHT on, another client is another pkarr socket, which
the supervisor's own comment warns about (P12). This follows the one-client
pattern of `auth.rs:43`. With no registry URL and no DHT, no reader is set, and
the host function answers `unavailable`.

### D-E1-11. The WIT interface (Q2 (a))

Added to `crates/wit_interfaces/wit/signing/signing.wit`:

```wit
/// The key revocations a master DID has published in its master anchor, so
/// a component can check a signed record against them. Read-only. Anchors
/// are public, so no permission is needed.
interface revocations {
    enum revocation-reason { retired, compromised }

    record revoked-key {
        /// The revoked key, as the anchor holds it (normally a `did:key`).
        key: string,
        revoked-at-secs: u64,
        effective-from-secs: u64,
        reason: revocation-reason,
    }

    record anchor-revocations {
        entries: list<revoked-key>,
        /// When the master signed this anchor, in Unix seconds. May be more
        /// than 24 hours ago; the caller decides what that means.
        signed-at-secs: u64,
    }

    variant read-error {
        /// `master` is not a `did:key`.
        invalid-master(string),
        /// No anchor was found, it did not verify, or the read timed out.
        unreadable(string),
        /// This node has no registry and no DHT to read from.
        unavailable,
    }

    /// Answers from a short host cache (about 5 minutes for an anchor, 1
    /// minute for a failure).
    revoked-keys: func(master: string) -> result<anchor-revocations, read-error>;
}

world signing-import {
    import signing;
    import revocations;
}
```

Wiring, by analogy with `signing` and `translation`:

| Place | Change |
| --- | --- |
| `crates/wit_interfaces/src/signing.rs`, `signing_host.rs` | none: both `bindgen!` the world `signing-import`, which now imports both interfaces |
| `crates/sandbox_wasm/src/engine.rs:58` | add `signing_host::syneroym::signing::revocations` to the linker, next to `signing` |
| `crates/sandbox_wasm/src/host_capabilities/capabilities_revocations.rs` (new) | `impl revocations::Host for HostState`: no signer or no reader → `unavailable`; else `reader.read(master)` mapped to WIT types |
| `crates/app_host/src/lib.rs` | `pub trait AppRevocations { fn revoked_keys(&self, master: String) -> impl Future<Output = Result<AnchorRevocations, RevocationReadError>> + Send; }`, added to the `AppHost` bound and its blanket impl |
| `crates/app_host/src/types.rs` | `pub mod revocations { pub use …::revocations::{AnchorRevocations, ReadError as RevocationReadError, RevocationReason, RevokedKey}; }` |
| `crates/app_host/src/guest.rs` | `impl AppRevocations for GuestHost` calling the guest binding |
| `crates/app_host_native/src/host/revocations.rs` (new), `convert/revocations.rs` (new) | `impl AppRevocations for NativeAppHost`, delegating to the `HostState` impl as `host.rs:684` does for `fresh_salts`; as `host/translation.rs` and `convert/translation.rs` are laid out |
| `crates/roym_core/src/testing.rs` | `impl AppRevocations for TestHost`; setter `set_anchor(master, Result<AnchorRevocations, RevocationReadError>)`; a master with nothing set answers `unavailable` |
| `crates/roym_core/src/revocations.rs` (new) | `pub async fn load<H: AppRevocations>(host: &H, masters: &[&str], now_secs: u64) -> RevocationSet`: one read per distinct master; a failed read leaves the master out (so `Unknown`); WIT types mapped to `signed_record` types with no time check (D-E1-2) |
| `test-components/dual-build-fixture` | `wit/world.wit` imports `syneroym:signing/revocations@0.1.0`; `src/guest.rs` adds its `with` entry; `src/app.rs` adds `Op::RevokedKeys { master }` that returns the answer as JSON |

The seven Roym worlds do not import the interface in E1, so their
`bindings.rs` files and their components do not change from the WIT (section
7.4 measures this).

## 6. Step-by-step changes

Each step ends with the workspace building and the named tests passing. Run
`cargo +nightly-2026-04-06 fmt --all` and `cargo clippy -q --workspace
--all-targets --all-features -- -D warnings` at the end of each step. Commit
after each step (the branch is not `main`), with a Conventional Commits subject.

### 6.0 Step S0 — Start

- On `feat/m08e-e1-revocation-time-reason`. `git fetch` and check that `main`
  has no new commit touching the files of section 4; if it has, re-check the
  links of this plan before going on.
- Record the "before" sizes of the seven Roym components (section 7.4), built
  at the branch's merge base, in one `target/` folder.

### 6.1 Step S1 — Split `verify.rs` (no behaviour change)

- Move the `#[cfg(test)] mod tests` body of
  [verify.rs](../../../../crates/signed_record/src/verify.rs) (lines 266 to
  667) to `crates/signed_record/src/verify/tests.rs`, unchanged; `verify.rs`
  ends with `#[cfg(test)] mod tests;`.
- Move `RevocationCheck`, `RevocationSource`, `EmptyRevocations` and
  `RevocationSet` (lines 6 to 51) to `crates/signed_record/src/revocation.rs`.
  `lib.rs` re-exports the same names.
- `cargo nextest run -p syneroym-signed-record`: every test passes, the same
  count as before.

### 6.2 Step S2 — The entry, the source and the rule (OB-1, OB-2, OB-3)

- Add D-E1-1, D-E1-3, D-E1-5 and D-E1-6 to `revocation.rs`. `verify` calls
  `check_signing_key` after the signature check, and sets the status and
  `countersigned_by` from it (D-E1-4).
- `crates/roym_core/src/record.rs:4-8`: also re-export `AnchorRevocations`,
  `Countersign`, `KeyCheck`, `RevocationReason`, `RevokedKey`,
  `ANCHOR_FRESH_SECS`.
- Update the tests in `verify/tests.rs` that build a custom source or a
  `RevocationSet`: `a_known_clean_did_and_record…` (the custom source gains
  `check_key`), and `a_revoked_signing_key…`, `a_revoked_issuer_did…` and
  `a_revoked_record_id…` (they use `RevocationSet::new(now)` and the
  `with_revoked_*` methods).
- Add tests T1 to T4 in `crates/signed_record/src/revocation/tests.rs` (and
  `revocation/tests/` sub-files if one grows past 400 lines).
- `cargo nextest run -p syneroym-signed-record -p syneroym-roym-core`.

`syneroym-core` does not compile against the new `RevokedKey` yet, because it
still uses strings; it is untouched in S2, so the workspace builds.

### 6.3 Step S3 — The anchor entry and the live-key readers (OB-1, OB-50)

This step changes one type, so every user changes in the same commit.

- `master_anchor.rs`: D-E1-7 (`Vec<RevokedKey>`, `MAX_REVOKED_KEYS`,
  `lists_key`, `with_revocation`, `Revocation`, `RevokeError`, the checks in
  `sign`).
- The six readers of D-E1-9.
- Every test double and fixture that builds `revoked_keys`. The list comes from
  two greps, not one, because a changed signature is not a `revoked_keys` use:
  - `grep -rn "revoked_keys" --include=*.rs crates apps test-components`:
    `crates/core/src/dht_registry/tests.rs` (:240, :269, :274, :285),
    `revocation/tests.rs:34`, `crates/auth/tests/common/mod.rs:35`,
    `crates/mailbox/src/test_support.rs:136-148`,
    `crates/router/src/route_handler/io/tests.rs:31`,
    `crates/router/src/test_support/mailbox.rs:50`,
    `crates/router/src/handshake/tests.rs:126`, `:243`,
    `crates/router/src/handshake/tests/on_behalf.rs:60`,
    `crates/coordinator_iroh/src/passport/tests.rs:25`,
    `crates/community_registry/src/registry/tests.rs` (:76, :93, :369, :386,
    :395), `crates/substrate/tests/revoke_key_e2e.rs:96`.
  - `grep -rnE "revoke_key\(|publish_master_anchor\(|revoke_instance\("
    --include=*.rs crates apps`: `apps/roymctl/src/commands/identity/tests.rs:94`
    and `:116`; `crates/substrate/tests/cert_renewal_e2e.rs:322` and `:341`;
    `crates/app_supervisor/src/service/tests/helpers.rs:574` (the
    `RecordingAnchorWriter` and its `revoked` field);
    `crates/router/src/route_handler/io/tests.rs:22` (the `MockResolver` field
    and every test that fills it); `crates/community_registry/src/registry/tests.rs:356`.
    A `publish_master_anchor(..., vec![], ...)` call needs no edit: the empty
    vector infers the new element type.
  Where a test pushed a string, it pushes
  `RevokedKey::new(did.to_string(), 0, 0, RevocationReason::Retired)` (P7).
  Do not add a helper per crate; `cargo dupes report` must not grow.
- `client.rs`: `publish_master_anchor` takes `Vec<RevokedKey>`;
  `republish_with` uses `with_revocation`; `revoke_key` takes `&Revocation`.
- The supervisor (D-E1-8): `AnchorWriter::revoke_instance` gains `&Revocation`;
  `RegistryAnchorWriter` passes it on; `record_revocation` passes
  `Revocation::retired_now()`; `RecordingAnchorWriter` records it.
- `roymctl`: the two new options and `revocation_from_args` (D-E1-8);
  `identity::revoke_key` takes `&Revocation`.
- Tests T5 to T9.
- `cargo nextest run -p syneroym-core -p syneroym-auth -p syneroym-mailbox
  -p syneroym-router -p syneroym-coordinator-iroh -p syneroym-community-registry
  -p syneroym-app-supervisor -p roymctl`, then the substrate tests
  `cargo nextest run -p syneroym-substrate --test revoke_key_e2e --test
  cert_renewal_e2e` (sandbox off; see the memory note on sandboxed substrate
  tests).

S3 is the largest step. If it does not converge, split it in two commits: first
the type with `lists_key` and every reader (writers still append
`retired`-now entries), then the writer rules and `roymctl`. Both commits build.

### 6.4 Step S4 — The anchor reader (OB-4, host part)

- `revocation_reader.rs` and `resolve_master_anchor_any_age` (D-E1-10), with
  the `RegistryClient` override built on the one private body.
- `NodeRecordSigner`: the reader field, setter and getter.
- `crates/substrate/src/runtime/router.rs`: build one `Arc<RegistryClient>`
  before the publisher (around line 211), hand it to the publisher, then set a
  reader over the same client after `NodeRecordSigner::new` (line 442). Do not
  build a second client.
- Test T10.
- `cargo nextest run -p syneroym-core`.

### 6.5 Step S5 — The WIT interface and both builds (OB-4, host part)

- D-E1-11, row by row.
- Tests T11 to T13.
- `mise run build:test-components` (rebuilds the fixture) and `mise run
  build:roym`, then `cargo nextest run -p syneroym-sandbox-wasm -p
  syneroym-app-host-native -p syneroym-roym-core`. The parity tests load
  pre-built components, so they are only trusted after the rebuild.

### 6.6 Step S6 — Sizes

- Build the seven Roym components in the same `target/` folder as S0 and fill
  in the table of section 7.4. Write the table into [status.md](status.md),
  under the E1 row, as M08D's D5a did in its task.md.

### 6.7 Step S7 — Docs

- The living docs of section 9.
- The obligations doc: the Deviations of section 2.3; tick E1 in its `## Tasks`
  list; the revoke table (change.md:747-754) gains the three readers of point
  2. The design text already carries the owner answers of section 2.1; add a
  note there only where the code differs from it. The doc stays `status:
  draft`.
- The backlog rows of section 8.
- [task.md](task.md): an "E1 result" paragraph under E1, as E0 has.
- [status.md](status.md): the E1 row with the evidence.

### 6.8 Step S8 — Verify

- The import cleanup pass over every edited `.rs` file (AGENTS.md).
- `cargo dupes report` for the changed files (recipe in AGENTS.md).
- `mise run verify` in the background, with no `--skip`. Record the gate
  summary and the test counts in status.md.

## 7. Tests and checks

### 7.1 Tests

| Id | Test | File | Criterion |
| --- | --- | --- | --- |
| T1 | `RevokedKey::new` refuses `effective_from > revoked_at` and accepts equal; serde round trip of both reasons in the chosen JSON form; a parsed entry with `effective_from > revoked_at` is accepted and `effective_from()` returns `revoked_at`; an unknown reason fails to parse | `crates/signed_record/src/revocation/tests.rs` | OB-1 |
| T2 | `RevocationSet::check_key`: listed in a fresh anchor; listed in a 30-day-old anchor (still `Listed`); not listed in a fresh anchor (`NotListed`); not listed in an anchor of `ANCHOR_FRESH_SECS + 1` seconds (`Unknown`); no anchor (`Unknown`); the key listed only in **another** master's anchor (`NotListed` for this master); the key listed twice in one anchor returns the strictest entry (`compromised` over `retired`, then the smallest `effective_from()`) | same | D-E1-3, P4, OB-50 last sentence |
| T3 | A table for `retired`, `effective_from` = 1,000: a record dated 999 verifies `Good`; 1,000 and 1,001 fail `KeyRetired`; a countersign does not save a record dated 1,000 | same | OB-2 |
| T4 | A table for `compromised`, `effective_from` = 1,000, one row per case of OB-3: a countersign by another master dated 999 saves the record (`countersigned_by` set); dated 1,000 refused; dated 1,001 refused; by the **same** master refused; naming another `record_id` refused; no countersign refused; `Countersign::from_verified` gives `None` for a record with `countersigned_by` set, and for a record with status `Unknown` (Q6); a countersign whose own key is `compromised` with no countersign of its own fails to verify, so it cannot be built | same | OB-3 |
| T5 | `lists_key` and `with_revocation`: add; no-op on the same entry; `retired` → `compromised` replaces; an earlier time replaces; a later explicit time or `compromised` → `retired` gives `Weaker`; a second `retired_now` a day later is a successful no-op; a `retired_now` over a stored `compromised` is a successful no-op; the `MAX_REVOKED_KEYS + 1`-th key gives `Full`; making an entry stricter on a full anchor works; other entries are unchanged in every case | `crates/core/src/dht_registry/tests.rs` (or a new `tests/revocations.rs` sibling if that file passes 800 lines) | Q5, P1, Q1 |
| T6 | Each live-key reader refuses a listed key whose entry has `effective_from` far in the future and reason `retired`: the reason and time are ignored. Auth: both the `did:key` and the hex form. A key listed only in another master's anchor is not refused | `crates/auth/tests/auth_service_tests.rs`; `crates/mailbox` caller tests; `crates/core/src/dht_registry/revocation/tests.rs`; `crates/router/src/handshake/tests.rs`; the poll and pull tests next to `crates/router/src/proxy/mailbox/poll.rs` and `mailbox_pull/message.rs` (extend the existing revoked-key cases) | OB-50 |
| T7 | Capacity and the packet-size error: an anchor with `MAX_REVOKED_KEYS` entries of the longest form (`compromised`, 10-digit times, a 56-character `did:key`) signs with no `revoke_list_registry`; the same with a 45-character `revoke_list_registry` and a 64-character hex entry also signs; one more entry is refused by `sign` with `Full`; a 500-character `revoke_list_registry` with `MAX_REVOKED_KEYS` entries is refused by `sign` with `Full` (the `PacketTooLarge` mapping), while `SignedPacket::new` gives `PacketTooLarge`. Set `MAX_REVOKED_KEYS` to the largest number for which both sign cases hold. If the two cases give different numbers (for example 8 without a link and 7 with a link and a hex entry), set the smaller; the `PacketTooLarge` mapping covers a longer form that the count would let through. `sign` refuses an entry with `effective_from > revoked_at`. A stored anchor with an entry whose `effective_from_secs > revoked_at_secs` refreshes, and the entry comes out with `effective_from_secs == revoked_at_secs` (P5) | `crates/core/src/dht_registry/tests.rs`; `crates/community_registry/src/registry/tests.rs` for the refresh | OB-1, Q1, P2, P5 |
| T8 | `Revocation::entry`: `compromised` with no time gives `CompromisedNeedsTime`; a time after now gives `EffectiveInFuture`; `retired` with no time uses now. The supervisor test at `rotation.rs:676` also asserts `RevocationReason::Retired` and `effective_from_secs == revoked_at_secs`; `record_revocation` run twice with a writer that stores entries succeeds both times (P1) | `crates/core/src/dht_registry/tests.rs`; `crates/app_supervisor/src/service/tests/rotation.rs` | OB-61, D-E1-8, P1 |
| T9 | `roymctl`: `revoke-key --help` lists `--reason` and `--effective-from`; `--reason compromised` with no `--effective-from` exits non-zero with the error text, and with a missing key file, which proves it stops before reading keys or the network; `revocation_from_args` parses RFC 3339 and Unix seconds. The e2e `revoke_key_e2e.rs` revokes as `compromised` with a time one hour back, then checks the handshake refusal as today and that the anchor read back holds one entry with that reason and both times | new `apps/roymctl/tests/identity_revoke_key.rs` (not `cli_args.rs`, which is 797 lines); `crates/substrate/tests/revoke_key_e2e.rs` | OB-61 |
| T10 | `RevocationReader`: a fake resolver's anchor comes back with `signed_at_secs` in seconds; the second read within 300 s does not call the resolver (count calls); a failure is cached and retried after 60 s (inject the clock or make the TTLs fields); a resolver that never answers gives `Unreadable` after the timeout (use a short timeout field in the test); `did:web:x` gives `InvalidMaster`; at `MAX_CACHED` an expired entry is evicted first, then the oldest, and the map is not cleared | `crates/core/src/dht_registry/revocation_reader/tests.rs` | OB-4 (host), P12 |
| T11 | Host function: no signer → `unavailable`; a signer with no reader → `unavailable`; a reader over a fake resolver → the entries | `crates/sandbox_wasm/src/host_capabilities/tests/tests_revocations.rs` | OB-4 (host) |
| T12 | `roym_core::revocations::load` through `TestHost`: one master set, one failing, one not set; the set answers `Listed`/`NotListed` for the first and `Unknown` for the others; then `verify` with that set gives `Good` for a clean record and `KeyRetired` for a record dated after a `retired` entry | `crates/roym_core/src/revocations/tests.rs` | OB-4 (host) |
| T13 | Parity: both builds answer the fixture's `revoked-keys` op the same, for a master with an anchor (the harness builds the reader and sets it on its `NodeRecordSigner` in the new sibling file, not in `helpers.rs`) and for one without | new `crates/app_host_native/tests/dual_build_parity/revocations.rs` | OB-4 (host), P8 |

No e2e Playwright test and no demo story: nothing a viewer can see changes
(section 9).

### 7.2 Checks

- `grep -rn "revoked_keys.contains\|revoked_keys.iter().any" --include=*.rs
  crates apps` prints nothing outside `master_anchor.rs`.
- `grep -rn "check_did(&signer" crates/signed_record` still prints the kept
  call at `verify.rs:215`; that is intended (P9). The new anchor rule is the
  only thing that goes through `check_key`.
- `grep -rnE "\bM08|\bE1\b|slice|OB-[0-9]" ` over the changed `.rs` and `.wit`
  files prints nothing (comment rule).

### 7.3 How E1 avoids the kinds of findings in earlier reviews

- **A stale or wrong line link.** Every link was checked at `a762e06f`; S0
  re-checks when `main` moved.
- **A reader or writer missed.** Section 4 and D-E1-9 come from a `grep` of
  every `revoked_keys` use, which found three readers the change doc missed.
  S3's file list comes from two greps: `revoked_keys` and the changed
  signatures (P6), because a `revoke_key` caller does not mention
  `revoked_keys`.
- **One build forgotten.** The host function has a parity test (T13), and S5
  rebuilds the WASM before trusting it.
- **A design change not written down.** Section 2.3 lists every change to the
  obligations doc's design; S7 writes them, and the design text already carries
  the owner answers.
- **A file or function over its limit.** Section 7.4, including the capped test
  files (P8).

### 7.4 Size

**Files near a limit.**

| File | Lines now | Plan |
| --- | --- | --- |
| `crates/signed_record/src/verify.rs` | 667 | S1 moves its tests out (about 260 lines left); the rule goes to `revocation.rs` |
| `verify` (function) | about 100 | the key rule is one call to `check_signing_key` |
| `crates/app_host_native/src/host.rs` | 745 | the new impl goes in `host/revocations.rs`; `host.rs` gains one `mod` line |
| `apps/roymctl/tests/cli_args.rs` | 797 | untouched; new tests in `identity_revoke_key.rs` |
| `crates/app_supervisor/src/service/tests/rotation.rs` | 780 | at most a few assert lines; if it would pass 800, move the revoke tests to a sibling file |
| `crates/auth/src/service.rs` | 680 | changes 2 lines |
| `crates/sandbox_wasm/src/engine.rs` | 683 | one import line |
| `crates/router/src/route_handler/io/tests.rs` | 1,115, capped | the `MockResolver` field and its fills change in place. If the file shrinks, lower its line in `xtask/oversized-test-files.txt` in the same commit (P8) |
| `crates/app_supervisor/src/service/tests/helpers.rs` | 1,100, capped | `RecordingAnchorWriter` records the `Revocation`. Keep the edit to the same lines; if it would grow, move the writer to a new sibling file. Never raise the cap (P8) |
| `crates/app_host_native/tests/dual_build_parity/helpers.rs` | 824, capped | unchanged: T13's reader setup lives in the new sibling `dual_build_parity/revocations.rs` (P8) |

**Components.** The seven Roym components link `signed_record`, so each grows by
the new rule. None gains a new record type, so the limit is +40 KB each (task.md
section 1). No Roym world imports the new interface in E1, so no component
gains an import. Expected growth: a few KB each. Fill in this table in S6:

| Component | Before (bytes) | After (bytes) | Change | Limit |
| --- | --- | --- | --- | --- |
| `conversation` | | | | +40 KB |
| `profile` | | | | +40 KB |
| `transaction` | | | | +40 KB |
| `catalog` | | | | +40 KB |
| `directory` | | | | +40 KB |
| `scheduling` | | | | +40 KB |
| `web` | | | | +40 KB |

Over a limit: stop and tell the owner.

**Hub.** No Hub change, so the Hub limits do not apply.

## 8. Deferred backlog

New rows in [deferred-backlog.md](../../deferred-backlog.md), section 3
("Access control, identity & security"):

1. **The Hub has no screen to revoke a key.** A person revokes a key only with
   `roymctl identity revoke-key`. Target TBD. Source: obligations doc, OQ 21
   (change.md:1314); task.md section 6, question 4.
2. **A master anchor lists at most `MAX_REVOKED_KEYS` keys** (Q1). Past that,
   `revoke_key` refuses, even for a compromised key. The fix is the smaller
   anchor of Q1: drop an entry after its key's last certificate expires, keep
   every entry in a master-signed full list served by the registry, and make
   `roymctl` refuse to certify a key that list holds. It is built with row 1.
   Target TBD. Source: `crates/core/src/dht_registry/master_anchor.rs`
   (`MAX_REVOKED_KEYS`); this plan, Q1.
3. **A person's master anchor is refreshed only by hand** (Q3). After 24 hours,
   the record verifier can still use the entries it lists, but cannot tell that
   a key is clean, so EEP records show "revocation not checked" until the
   person runs `roymctl identity publish-anchor`. Target TBD; set it when E3 is
   planned, because E3 first depends on it and most people's anchors will be
   old. Source: `docs/system-architecture.md`, "The anchor is a duty".
4. **A node cannot replace a record-signing key after it is revoked as
   `retired` or `compromised`.** The key is derived from the node identity and
   the (owner, service) pair. After the person revokes it, that node cannot sign
   Roym records for that owner and service again, unless the node gets a new
   identity. A routine "retired" rotation stops the node from signing, not only
   a compromise. Target TBD. Source: `crates/core/src/record_signer.rs`
   (`derive_service_identity`).

Not new: "revocation checks in the other Roym services" is E5's, from the
obligations doc's Close-out (change.md:1437). The existing rows "Issuer-key
revocation is not checked on any membership record" (task.md section 7) stay
open; E5 points them at the new rule.

No `TODO` or `FIXME` marker is added.

## 9. Living docs and the change docs at close-out

- **`docs/system-architecture.md`**
  - "Verifying" (line 847): the revocation source now names the master; the
    `retired` and `compromised` rules; the countersign; the status rule. Keep
    "No Roym service passes a revocation source today".
  - "Master Anchor Payload Schema" (lines 852-862): the new entry form in the
    JSON example, the limit, and what a reader does with a stale anchor.
  - "Passive Revocation" (lines 871-876): rewrite. A person revokes with
    `roymctl identity revoke-key --reason … [--effective-from …]`; the
    supervisor writes `retired`; live-key readers refuse a listed key at once;
    the record verifier uses the time and the reason. Remove the false sentence
    "No `roymctl` command revokes the delegated key of a person" and the
    "Envisioned" note that repeats it (point 5). Also remove the false sentence
    "`roymctl identity publish-anchor` writes an anchor with an empty list, so
    it removes earlier entries": it is a read-modify-write
    ([identity.rs:284](../../../../apps/roymctl/src/commands/identity.rs#L284)),
    and the developer guide already says it keeps entries. Replace "revoking a
    key twice does not add a second entry" with the new rule: a repeat is a
    no-op, and a stricter repeat replaces the entry (P11).
  - The key table row (line 1674): the two new options.
  - The diagram label at line 905: "adds the key to `revoked_keys`" becomes
    "adds a `RevokedKey` entry (time and reason)" (P11).
  - The list of host interfaces: name `syneroym:signing/revocations` where the
    linker's interfaces are described (line 1750).
- **`docs/system-requirements-spec.md`** (lines 864-865): `revoked_keys` is a
  list of entries with a reason and a time, and the passive revocation text
  names both reasons.
- **`docs/developer-guide.md`**: the `revoke-key` example (line 2258) with
  `--reason` and `--effective-from`, and what each reason means; the
  `revoke-instance` paragraph (line 995) says the entry is `retired`; one
  sentence that an anchor in the old string form no longer parses, and that a
  registry restart clears it (point 6); one sentence that revoking a node's
  record-signing key as `retired` or `compromised` stops that node from signing
  for that owner and service until it gets a new identity (P13).
- **`AGENTS.md`**: no change. Its WIT list names packages, and the new
  interface is inside `signing`.
- **`docs/TERMINOLOGY.md`**: no change in E1. "Master anchor" is defined in the
  architecture doc; the obligations doc's Close-out adds its terms in E5.
- **Traceability matrix**: no change; E5 audits the OB rows.
- **The obligations change doc** stays `status: draft`, with the edits of S7.
  Its `living-docs-touched` and `demo` lists are filled at E5.
- **Demo close-out:** none. The only change a person can see is two
  `roymctl` options; no screen or working path changes, so no story. task.md
  says the same ("Demo: none").

## 10. Exit criteria

1. The owner's answers to Q1 to Q6 are recorded in this plan, in section 2.1,
   and the code follows them.
2. Every row of section 4 is built, and nothing outside it changes behaviour.
3. Tests T1 to T13 exist and pass; the checks of section 7.2 hold.
4. The component table of section 7.4 is filled in status.md, and every
   component is within its limit.
5. The living docs of section 9, the obligations doc edits of S7, and the four
   backlog rows of section 8 are in the PR.
6. status.md and task.md are updated (S7).
7. `mise run verify` passes with no `--skip`, and status.md records its
   summary.

## 11. What E1 does not do

- No Roym service passes a revocation source or builds a countersign. That is
  `obligation`, in E3 (OQ 12).
- No new Roym record type, card, wire method, or Hub screen. No Hub key revoke
  screen (OQ 21; backlog row 1).
- No smaller anchor and no full revocation list (Q1; backlog row 2).
- No change to how often a person's anchor is republished (backlog row 3).
- No mailbox receipt as a countersign: E2a adds that constructor.
- No anchor read for container services over native JSON-RPC (point 8).
- No change to the live-key readers' results, timeouts or caches.
- No recovery after the compromise of a master key (obligations doc, Scope).
- No data migration of old anchors (point 6).
