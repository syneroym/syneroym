# M08G slice G1b — Evidence at the home exchange: implementation plan

**Reader:** the developer who builds this slice, and the reviewers of the plan and the code.

**Goal:** a party of a deal can publish a signed record of how the deal ended, at the exchange the
deal belongs to. The other party can answer it, the author can withdraw it, and anyone can read it
and check every signature on their own node.

Base: `main` at `d4a3a165`, which has G1a. The line numbers below are from that commit. Branch:
`feat/m08g-g1b-evidence-records` (section 5, D-G1b-1). Written 2026-12-27 by Claude Opus 5.6.

## 0. Read first, and the rules

- `AGENTS.md`, all of it. The rules this slice touches most:
  - Functions have at most 100 lines. Match arms have about 10. Files have at most 800 lines.
    Section 7.4 lists the files that are close to a limit.
  - Module layout: `<name>.rs` beside `<name>/`, never `mod.rs` under `src/`.
  - Imports: types by `use`, functions through their parent module. Search your added lines for long
    `::` paths before each commit.
  - Comments say why. They never name a plan, a slice, an `RP-` id, a question or a review finding.
    They never name a size rule. Run `python3 .github/scripts/check-planning-refs.py`.
  - Look for an existing helper before you write one. Section 6 names them.
  - The ratchet, demo, living-docs and deferred-backlog rules.
- [session-strategy.md](../../session-strategy.md), [task.md](task.md),
  [ADR-0032](../../../decisions/0032-disclosure-of-deal-evidence.md).
- The reputation change doc, called **the RP doc** here:
  [roym-reputation/change.md](../../changes/roym-reputation/change.md). Read "Records", "Size",
  "Presentations that carry more records", "Not received", "Evidence at the home exchange", "The
  local side", "First values" and "Storage, backup and schema".
- The value exchange overview, called **the VX doc**:
  [roym-value-exchange/change.md](../../changes/roym-value-exchange/change.md). Rows VX-37 to VX-41.
- The membership change doc, called **the EM doc**:
  [roym-exchange-membership/change.md](../../changes/roym-exchange-membership/change.md). Rows EM-16
  and EM-19, and "What the client checks".
- The obligations change doc, called **the OB doc**:
  [roym-obligations/change.md](../../changes/roym-obligations/change.md). Read "Whose failure it is"
  and open question 3.

`task.md` names exactly these four change docs for G1b. There is no other.

### Terms used in this plan

| Term | Meaning |
| --- | --- |
| **Home exchange** | The exchange a deal belongs to. It is `terms.home_exchange`, the routing id of an `exchange` service. |
| **Evidence record** | A signed record in which one party (the *publisher*) shows how a deal with the other party (the *subject*) ended. |
| **Response** | The subject's signed answer to an evidence record. |
| **Withdrawal** | The publisher's signed statement that it takes its evidence record back. The record stays visible with a label. |
| **Exchange receipt** | The home exchange's signed statement that it accepted one record, and when. |
| **Halves** | The two `agreement-receipt` records of a deal, one signed by each party. Together they prove that the deal formed. |
| **Snapshot** | An `agreement-progress` record: the *writer's* signed report of every commitment's state. The writer is the quote author. |
| **Presentation** | A set of signed records about one deal, shown to a third person. |
| **EEP** | A signed promise with a face value. It has *versions*. A holder redeems it with a *demand*; the issuer can *decline*. |
| **Server half, client half** | The `exchange` service has two halves. The server half runs an exchange. The client half calls other people's exchanges for this node's owner. |
| **Wire slot** | The counter of calls from one caller: 600 an hour. |

## 1. What G1b does, in one paragraph

Four record types are added: `evidence`, `response`, `withdrawal` and `exchange-receipt`. The
`exchange` service gets five wire methods. Three of them take a record, check it and return a signed
receipt. Two of them read: all evidence about one person, and with whom a person made deals. The
exchange limits what it takes, removes old records, and lets its owner remove a flood. On the
author's node, `transaction` builds and signs the records from the deal it already holds, and
`exchange` sends them and tries again when the home exchange is off. A reader's node fetches the
evidence of any exchange and checks the signatures itself.

## How this is shown to an end user

An end user can see nothing new about evidence from this slice. The screens come in G1c: the "Publish
the outcome" form, responses, withdrawals and the labels. The Backup screen gets one new line for a
person who runs an exchange: this file does not hold the evidence records.

A developer can see it work:

- `roym transaction.publish-outcome '{"agreement":"<record_id>"}'` signs the record.
  `roym exchange.reputation-sends '{}'` shows it as `waiting`, and then as `accepted` with the
  exchange's receipt.
- `roym exchange.read-evidence '{"exchange":"<address>","subject_did":"<did>"}'` on another node
  shows the record, its label and the checked state of every commitment.
- `cargo nextest run -p syneroym-substrate --test roym_evidence_e2e` runs the whole path on two
  nodes, also with the home exchange off at first.

## 2. Points for the owner

### 2.1 Questions

All six are answered. The owner accepted the recommendations of Q1 to Q5 on 2026-12-27. Q6 came from the
plan review and was answered the same day.

**Q1. What is the new size limit of the `exchange` WASM for G1b and G2 together?**

I built a rough version of this slice in a copy of the repository, outside the checkout, and compared
builds from one folder on macOS. It compiles, but it was never run. It has no tests and it is not
used further.

| Build | Bytes | Growth |
| --- | --- | --- |
| `exchange` with G1a, before this slice | 2 833 975 | |
| + the record checks only | 3 240 935 | +406 960 |
| + the whole server half | 3 366 694 | +532 719 |
| + the client half | 3 475 106 | +641 131 |

The rough version has no backup, no receipt check on the client, no labels in `read-evidence` and
simpler rules for responses. I add about 100 KB for these. So I estimate **G1b at +640 to +740 KB**.
**G2 is an estimate without a build: +150 to +250 KB**, because its records use the same checks.

Most of the growth is the checks. `exchange` never read a deal before. `transaction` already has this
code, but `exchange` cannot ask `transaction`: `transaction` depends on `exchange`, so this would be a
circle ([roym.toml](../../../../crates/roym_core/app/roym.toml#L87)).

- (a) One limit of **3 800 000 bytes** at the end of G2, on the Linux build. The stop for G1b is
  3 560 000. That is as large as `transaction` is today (3 573 627).
- (b) A tighter limit, for example 3 600 000. Then G2 must first find about 200 KB to remove.
- (c) A separate service for evidence. RP open question 6 rejected it, and the checks would be built
  into that service instead.

Recommendation: **(a)**. No code has a hard size limit. The cost is a longer first compile at start
and more memory. S0 measures both before the code starts.

**Decided 2026-12-27, owner:** (a).

**Q2. How does a signed record travel to the home exchange?**

The RP doc uses the host's tracked queue: queue the call, wait for `delivered` or `rejected`, then
call once more directly, only to get the reply. The queue gives no reply body. It helps a sleeping
receiver only through a mailbox, and `exchange` has no mailbox.

- (a) As the RP doc says. Two deliveries for each record, two sets of tries, and the three writes in
  `QUEUED_WIRE`.
- (b) One direct call from `exchange.drive`. The `reputation_sends` row already keeps the signed
  record, and the same record again is a no-op at the exchange. So one call can be repeated safely,
  and its answer is the receipt or the refusal code.

Recommendation: **(b)**. It gives the same result with less code and one state. It also keeps every
refusal as `-32602` with its `data.code`: for a queued method, the wire layer changes the code of
`rate-limited` and `retry-later` to `-32089`
([dual_build.rs](../../../../crates/roym_core/src/dual_build.rs#L45)). It
tries for 30 days with growing pauses, in place of 5 tries, so an exchange that is off for a weekend
still gets the record.

**Decided 2026-12-27, owner:** (b).

**Q3. How much does one `exchange.read-evidence` call check?**

The RP doc says 70 envelopes, "as one `exchange.find` does". For `find`, one result is one listing
and its membership records. One evidence record is much more: a deal with 16 commitments has the
outer record, 2 halves, the snapshot, 16 settlement records and up to 8 EEP records, so **28
signed records**. With 70, a reader sees 2 checked deals and then "not checked yet".

- (a) 70 signed records, as written.
- (b) **560 signed records**, membership records included. This is about the work of 70 results of
  `find` with full membership evidence.
- (c) 70 evidence records, however large. This is more than one WASM call can do.

Recommendation: **(b)**, confirmed by a measurement in S0. One page is at most 768 KiB, and a signed
record is about 1 250 bytes, so a page holds at most about 600 of them. So almost every page is
checked whole. My estimate is about half of the WASM call limit of 10 billion instructions. It comes
from the F1a numbers (80 results used 7.3 billion), not from a run of this code. If S0 measures more
than 70 % of the limit, lower the number and tell the owner.

**Decided 2026-12-27, owner:** (b).

**Q4. How are evidence records backed up?**

The RP doc puts them in `exchange.export`. That is one answer for everything. The router refuses an
answer over 1 MiB
([http.rs](../../../../crates/router/src/route_handler/http.rs#L125)), and an
import over 1 MiB. One evidence record is 10 to 60 KB. After about 20 to 70 records, the owner could
no longer export its settings and its listings either.

- (a) As the RP doc says. The export of an active exchange stops working.
- (b) A separate export in parts: `exchange.export-evidence { cursor? }` and
  `exchange.import-evidence { bundle }`. Each part is a signed bundle of at most 512 KiB. The small
  collections (publishers, removal markers, sends) stay in `exchange.export`.
- (c) Leave the records out and write a backlog row. An owner who restores a node loses all evidence
  its members earned.

Recommendation: **(b)**. It reuses the signed bundle code. It is two more owner methods and about 150
lines.

**Decided 2026-12-27, owner:** (b).

**Q5. Which deal records may an evidence record and a response carry?**

RP-12 says: when a publisher leaves its own failure record out, "the subject's response must show
it". But the list for `response.records` has no failure record. The evidence list has none either,
and RP-32 can only blame somebody when a signed failure record is there.

- (a) Allow `commitment-failure` in both: at most one for each commitment. Refuse `step` records in
  both, with a new code `record-not-allowed`. Steps belong to opinions (RP-16).
- (b) Keep the lists as written. Then RP-12's last sentence is not possible, and a failed deal shows
  only the writer's word.

Recommendation: **(a)**.

**Decided 2026-12-27, owner:** (a).

**Q6. May a response carry the subject's own EEP decline?** (New, from plan review item P17.)

An honest node never publishes a demand without its decline. A changed node can. Readers then think
that the subject did not answer.

- (a) Yes: the subject can show its `eep-decline`, when it has no `reason`.
- (b) No: state it as a known limit. The subject can answer only in words.

**Owner answer: (a), 2026-12-27.**

The response also carries the demand that the decline answers. So a reader can check the decline from
the response alone. If the check needed the demand in the evidence record, the publisher could replace
its record without the demand, and the honest response would then fail (D-G1b-11, S3).

### 2.2 Points found while reading

1. **G1a is on `main`.** [PR #463](https://github.com/syneroym/syneroym/pull/463) was merged on
   2026-12-27 as `d4a3a165`, so nothing blocks this slice.
2. **A withdrawal cannot be matched as designed.** It names the agreement and, by its signer, the
   publisher. The state key also needs the subject. The RP doc itself says that two free keys can
   sign halves with any agreement id, so one publisher can have two records with one id. The
   withdrawal gets a `subject_did` field.
3. **`supersedes` exists already.** Every envelope has this field
   ([envelope.rs](../../../../crates/signed_record/src/envelope.rs#L23)), and intents
   and storefronts use it. A second one in the payload could disagree with it. The new records use the
   envelope's field.
4. **`exchange` cannot give the receipt back to `transaction` with a sibling call.** `exchange` does
   not depend on `transaction`, and that edge would make a circle. So `transaction.drive` asks. The
   owner method `exchange.reputation-sends`, which the RP doc already plans, answers it.
5. **A record that expires would trap readers.** An envelope may have an end time. Evidence with one
   would verify at the exchange and fail at every reader later. The exchange refuses it.
6. **Two kinds of `rate-limited` exist.** The wire slot answers it with no `data`. The daily limits
   answer it with `data.code`. The sender must know both. RP-1's "every refusal has a named
   `data.code`" stays true for the refusals of the new methods, not for the older wire slot.
7. **The `publishers` list is empty on a node that already has listings.** `exchange.reindex` fills
   it. No migration is needed before release.
8. **100 free identities can use up the 2 000 records of a day.** Honest writers then get
   `rate-limited` and their nodes try again. One listing is enough to open the gate, because only one
   party needs one. The owner's tool is `exchange.remove-signer`. The RP doc accepts this limit.
9. **A hidden listing or a suspended member does not stop evidence.** `exchange.hide` is about one
   listing. A suspended member can still publish, unless `evidence_members_only` is on.
10. **A retired or stolen signing key is not noticed here.** The checks use no revocation list, as
    for listings today. The view says `Unknown`.

### 2.3 Deviations the implementer writes

All in the RP doc, "Deviations", because that doc defines each rule:

- `withdrawal` has `subject_did`. `supersedes` is the envelope's own field in all three records.
- `transaction` asks for the receipt; `exchange` does not send it.
- Already in the RP doc, do not write them again: the owner's answers to Q1 to Q6 (in its text, in
  open question 6 and in its deviations); the stronger rule for EEP records (D-G1b-15); where the
  signed text of a send is kept (D-G1b-3); the limits of a response and of a restored exchange.
- The daily limits are counted last, after `members-only`. A refused record then uses no budget.
- New codes: `record-refused`, `record-not-allowed`, `no-such-record`, `not-the-subject`,
  `too-many-dids`, `outcome-too-large`, `send-lost`, and the codes of `PresentationError` that the
  record checks pass on (S3).
- `exchange.evidence` has no `hops`, `budget_ms` or `visited` yet. A wire input ignores a field it
  does not know, so G4 can add them. The opinion totals of RP-10 come with G2.

The EM doc gets one line under EM-19: `read-evidence` has its own limit (Q3). The VX and OB docs get
no deviation: the RP doc already lists where it differs from them.

## 3. What G1b meets

### 3.1 Criteria, per change doc

**RP doc** — this doc defines all of these.

| Criterion | What G1b does | Tests |
| --- | --- | --- |
| RP-1 | refuses disclosures and quotes in evidence; a response has no field for them, and a quote in it is refused. Opinions: G2. | T1, T8, T20 |
| RP-4 | every publish check | T1, T8, T20, T22 |
| RP-5 | one record for each publisher and agreement; replacement rules. Opinions: G2. | T9, T10, T24 |
| RP-6 | the checks of `eep_records` | T2, T8 |
| RP-7 | the exchange attaches memberships; the client half computes the label. The Hub: G1c. | T13, T18, T21 |
| RP-8 | responses to evidence | T3, T11 |
| RP-9 | withdrawals | T4, T12 |
| RP-10 | the read with its totals; opinion totals in G2; the Hub in G1c | T13, T21 |
| RP-11 | counterparty sets | T14 |
| RP-12 | the Service and Parity tests with the exchange that G1a left | T8, T20 |
| RP-40 | limits, full store, remove signer. The opinion store: G2. | T10, T15 |
| RP-41 | receipts for the three writes | T5, T8, T17 |
| RP-42 | retention of evidence. Opinions: G2. `exchange.info` shows `retention_secs` already ([method/exchange.rs](../../../../crates/roym_core/src/method/exchange.rs#L51)). | T16, T24 |

**VX doc.** The evidence parts of VX-37, VX-38, VX-39, VX-40 and VX-41 are met through the RP rows.
G2 and G4 finish them. The VX doc's M08G row stays open.

**EM doc.** EM-16 (labels from the reader's own trusted authorities) and EM-19 (a bound on client
checks) are done. G1b applies the first to evidence and gives `read-evidence` its own bound.

**OB doc.** Nothing new. "A failure counts against its signer" is in `roym_core` since G1a, and
option A of its question 3 stays.

### 3.2 Schema versions

`exchange` ([app.rs](../../../../crates/roym_exchange/src/app.rs#L57)) and `transaction`
([app.rs](../../../../crates/roym_transaction/src/app.rs#L74)) go from 13 to 14. Old bundles
are refused, as before. No migration.

## 4. Behaviour-change audit

Everything not in this table stays the same.

| # | Today | After G1b | Who notices |
| --- | --- | --- | --- |
| B1 | `exchange` answers 5 methods on the wire ([api.rs](../../../../crates/roym_exchange/src/api.rs#L48)) | 10. `exchange.evidence` is `Open`; the other four are `VerifiedOnly`. | other nodes; the contract test; AGENTS.md |
| B2 | — | The verified calls to the five new methods take the caller's shared wire slot, by the existing rule ([forward_search.rs](../../../../crates/roym_exchange/src/app/forward_search.rs#L216)). Anonymous calls take none. | a caller that searches a lot can use up its slot for writes |
| B3 | 23 record types | plus `evidence`, `response`, `withdrawal`, `exchange-receipt`, version 1 ([record.rs](../../../../crates/roym_core/src/record.rs#L19)) | nothing else reads the list for these types; they are not card types |
| B4 | `ExchangeSettings` has 12 fields | plus `evidence_members_only`, default off. Absent in `exchange.set-settings` keeps the stored value, as `max_hops` does ([synorg.rs](../../../../crates/roym_exchange/src/app/synorg.rs#L37)). `exchange.info` shows it. | `roymctl roym exchange serve` and the Hub's settings form do not send it, so they keep it |
| B5 | A publish writes its rows | plus one row in `publishers` | nobody; one more write |
| B6 | `exchange.reindex` rebuilds the search index | plus the `publishers` rows | the owner after an upgrade; the count in the answer does not change |
| B7 | `exchange.drive` does its periodic work ([drive.rs](../../../../crates/roym_exchange/src/app/drive.rs#L65)) | plus retention of evidence, and the reputation sends as the last part | a drive can take up to 2 s longer when a home exchange is off, inside its 3 s budget |
| B8 | `transaction.drive` | asks `exchange.reputation-sends` when a record is open | nobody |
| B9 | `exchange.export` has 9 sections | plus `publishers` and `removed_signers`. `reputation_sends` is not in it (D-G1b-3). | an import refuses a section it does not know, so both ends need this version |
| B10 | `transaction.export` | plus `outcomes`, without the signed text (D-G1b-3) | the same |
| B11 | `roymctl roym backup create` and `restore-data` call `<service>.export` and `.import` of eight services ([backup.rs](../../../../apps/roymctl/src/commands/roym/backup.rs#L37)) | plus `exchange.export-evidence` in parts, and `exchange.import-evidence` for each part | an exchange owner; the archive gets larger |
| B12 | The Hub's Backup screen exports one file for each service ([backup.ts](../../../../crates/roym_web/ui/src/screens/backup.ts#L8)) | one more line under the exchange bundle: the file does not hold the evidence records, and `roymctl roym backup create` does | an exchange owner |

**Callers checked.** Today the Hub (`crates/roym_web/ui`), `roymctl`, the other services, the parity
scenarios, the two-node tests and the demo stories call none of the new methods. Two callers use
`exchange.export` and `.import`: `roymctl roym backup` and the Hub's Backup screen. Without a change,
their backups would lose all evidence with no message, so B11 and B12 change them. The Hub's
settings form lists its fields one by one
([synorg_exchange.ts](../../../../crates/roym_web/ui/src/screens/synorg_exchange.ts#L208)), so
it leaves the new field out and the stored value stays.
`deal.present` and `deal.verify-presentation` do not change.

## 5. Decisions this plan makes

**D-G1b-1. Two pull requests.** The checks and the server half are one change that can be reviewed
alone. The client half and `transaction` are the second.

- **PR 1**, branch `feat/m08g-g1b-evidence-records`: this plan, and stages 1 to 3.
- **PR 2**, a new branch from `main` after PR 1 is merged: stages 4 to 6.

**D-G1b-2. One place checks, and three use it.** `roym_core::reputation` gets the pure checks. The
exchange uses them on a write, the reader's node on a read, and the author's node before it signs. So
an author sees a refusal at once, not after a call. One part is different for a response: the
subject's node does not hold the evidence record it answers, and it does not read it first. It builds
the view from its own two halves and runs every check that does not need the evidence record
(`check_response_records`, S3). The exchange runs the rest. A refusal then shows as a `stopped` send
with its code, for example `no-such-record`.

**D-G1b-3. Records and rows are apart.** An evidence record is up to 64 KiB. A list or a count must
not read it. So the exchange keeps small rows for lists and the signed text beside them:

| Collection | Row id | Holds |
| --- | --- | --- |
| `evidence_keys` | `<deal key>:<publisher DID>` for the record; the same with `:response` or `:withdrawal` at the end for the other two kinds | the current record id of that kind, and `key` (the id without the ending). The record's row also holds the row id in `evidence` and `removed_at_secs?`. The row is the fence for the first write. The record's row is also the removal marker of RP-42. |
| `evidence` | `<20 digits: u64::MAX − first receive time>:<first 32 hex of the deal key>:<16 hex of the publisher's hash>` | subject, publisher, agreement, `key`, record ids and receive times of the current record, the response and the withdrawal, the snapshot's `seq`, `not_received_changed_at_secs?`, three numbers 0 or 1 for the totals, and `removed` (0, or 1 after `remove-signer`) |
| `evidence_records` | the record id | the signed text, its receipt, the `key` it belongs to |
| `evidence_replaced` | the replaced record id | `key`, and `by`: the id of the record that replaces it. The row is the fence for a replacement, and it refuses the old id for ever. |
| `publishers` | the issuer's DID | the last publication time |
| `removed_signers` | the signer's DID | when the owner removed it |
| `reputation_sends` (client half) | the record id | the target, the state, the code, `stored_record_id?`, `issuer_did`, the receipt, and the signed text **only while the state is `waiting`** |

The **deal key** is the lower-hex SHA-256 of the JSON array `[agreement, did, did]` with the two party
DIDs sorted. G2 pairs two opinions by it.
`query` returns rows in the order of their ids. So the inverted time gives "newest first" with the
normal cursor and no sort. The time is the *first* receive time: a replacement does not move a record
to the top.

**Where the author's node keeps the signed text.** One record is 10 to 60 KB, and an export is one
answer of at most 1 MiB. So no export holds the signed text:

- `transaction` keeps the text in its `outcomes` row while the record is `not-queued` or `waiting`. It
  removes the text when the record is `accepted` or `stopped`. It keeps the ids, the state, the code,
  the receipt and the exchange's `issuer_did`.
- `transaction.export` leaves the text out of every `outcomes` row. The import changes a row that was
  `not-queued` or `waiting` to `stopped` with the code `send-lost`. The owner then publishes, answers
  or withdraws again. When the exchange already has the first record, the new one gets `not-latest`,
  and D-G1b-13 recovers.
- `reputation_sends` is in no export. `transaction` queues a send again when `exchange` does not know
  it (S18).

**D-G1b-4. The order of writes.** One function writes all three kinds. **The key row decides which
record counts.** A text that no key row names is an orphan: no read shows it, and it gives no receipt.

The first record of a kind:

1. Sign the receipt.
2. `create` the text with its receipt in `evidence_records`. When this id is already there, keep the
   stored row and use its receipt. So one record has one receipt.
3. `create` the row in `evidence_keys`.
4. Write the row in `evidence`: a `put` for an evidence record, and a `patch` with only its own fields
   for a response or a withdrawal. So a write never removes what another call just wrote.

A replacement, of an evidence record or of a response:

1. and 2. as above.
3. `create` the row of the replaced id in `evidence_replaced`, with `by` = the new id.
4. `patch` the row in `evidence`, only the fields of this write.
5. `patch` the key row with the new id.
6. Delete the old text. This is last.

`create` refuses a second row with the same id, so only one of two calls at the same moment passes
step 3. The loser reads the row that won. When it names the loser's own record id, the call goes on
as a repeat. Else the loser deletes its own text and answers `retry-later`. Its next try gets
`not-latest` with the winner's id from check 9. It never gets a receipt.

**Repair.** After a crash, all that is needed to finish is stored. So every write first repairs its
key: follow `evidence_replaced` from the id in the key row to the last id, then write that id to the
`evidence` row and to the key row when they differ, and delete the older texts. Write the `evidence`
row from the text when it is missing. When the crash came before step 3, no row
names the text. The author has no receipt and sends again, and all checks run again.

**D-G1b-5. No receipt, no record.** The receipt needs the exchange owner's signing certificate. When
it is missing or expired, the write answers `retry-later` and stores nothing. S7 changes **every**
error of `sign_synorg_record` to `retry-later` with a `data.code`: today a missing certificate has no
`data.code`, and an expired one is an internal error. The drive warning says why, through
[warning_log.rs](../../../../crates/roym_exchange/src/app/warning_log.rs#L10).

**D-G1b-6. The order of the publish checks.** The numbers are the RP doc's.

1. The envelope verifies, is an `evidence` record at version 1 and has no end time
   (`record-refused`). Then: the signer is not removed (`signer-removed`). Then: repair the key
   (D-G1b-4). When the key row names this record id and has no `removed_at_secs`, return the stored
   receipt. A stored text alone is not enough. The signer check comes first; else a removed signer
   would still get its receipt.
2. to 8. The pure checks, in the RP order.
9. The key row (`already-removed`) and `evidence_replaced` (`superseded`). A replacement with a lower
   `seq`, or with no snapshot when the stored record has one, is `older-record`. `not-latest` carries
   the stored id in `data.record_id`.
11. `members-only`, from the cached membership rows
   ([status_cache.rs](../../../../crates/roym_exchange/src/app/status_cache.rs#L517)). A
   write asks no authority over the network.
10. `store-full`, then the two daily counters.

Check 6 (`no-listing-here`) needs the store. It runs between the pure checks: the pure function is in
two parts, before and after it (S3).

**D-G1b-7. Limits.** The daily counters use `wire_slot::bump`
([wire_slot.rs](../../../../crates/roym_core/src/wire_slot.rs#L215)) with `Window::Day` and the keys
`day:evidence:<signer DID>` and `day:evidence-all`. The key has the DID itself, because the hashed
slots of the wire counter can be shared by two callers. The drive already removes old counters. A
wrapper adds `data.code`. The three writes count together. The 50 000 limit is a count with
`aggregate`, only for a first record.

**D-G1b-8. Totals and counterparties come from `aggregate`.** It counts and sums in the database
([data-layer.wit](../../../../crates/wit_interfaces/wit/data-layer/data-layer.wit#L183)) and needs no
capability. No Roym service uses it yet, and the test host has `unimplemented!()` there
([testing/data_layer.rs](../../../../crates/roym_core/src/testing/data_layer.rs#L152)), so S5 adds
the small part that is used. A counter row would be faster, but it can drift from the truth.
Counterparty sets read at most 1 000 groups in each direction for each DID. When there are more,
`total` is 1 000 or more and `truncated` is true.

**D-G1b-9. `exchange.remove-signer` works at once and cleans up later.** It writes the markers first.
Every read of records then hides that signer's text and shows `removed_at_secs`. The call then clears
up to 200 rows and answers `{ marked, cleared, more }`. The drive clears the rest. To clear a row
means: delete the signer's texts and set `removed` to 1 in the `evidence` row. The row and its key row
stay, so readers see the marker. When the signer wrote only the response, delete only its text, keep
the response fields, and set `response_removed` to 1 in the row, so that reads show the marker and the
drive does not find the row again. **A removed record counts in no total and in no counterparty set**: both reads
match `removed` = 0. `aggregate` cannot see the markers, so these numbers are late until `more` is
false and the drive has ended the work. The developer guide says so. There is no undo in v1 (backlog).

**D-G1b-10. Retention.** The drive takes at most 100 rows whose first receive time is older than
`retention_secs`. For each: set `removed_at_secs` in the record's key row. Then delete, by `key`, the
texts, the `evidence_replaced` rows and the key rows of the response and the withdrawal. Delete the
`evidence` row last. The removal marker then refuses every id of that key. A crash in the middle is
repaired by the next drive. Key rows and `publishers` rows older than `MAX_RETENTION_SECS` go with
`delete-many`.

**D-G1b-11. What the node puts in a record, and what it leaves out.** Every record that is left out is
named in `left_out`.

*An evidence record* holds both halves; the newest snapshot the node holds; for each commitment the
receiver's confirmation, else the giver's claim; the signed failure when there is one (Q5); then EEP
records. When a listed "not received" commitment has only the giver's claim, the claim stays in: it
supports case (c) of RP-12.

EEP records go in as **groups, one group for one EEP**: its versions whose cause names this deal, and
its demands with their declines. The versions are already in `transaction` (`eep_history`,
[app.rs](../../../../crates/roym_transaction/src/app.rs#L80)). Demands come from `obligation` with the
sibling calls `demand.list` and `demand.get`; this edge exists. A demand must never look unanswered
when it was answered:

- A demand and its decline go in together, and only when neither has a free text. When one has a text,
  both stay out. The versions still go in.
- A demand with no decline goes in only when the publisher is its holder and `obligation` gives its
  state as `unanswered`. A demand that is still open, that got a quote or that was not delivered stays
  out.

When the record has more than 8 EEP records or is over 64 KiB, leave out in this order:

1. Whole EEP groups. The groups are in the order of the deal's commitments; the last group goes first.
2. The giver's claims of commitments that are not in `not_received`, the last commitment first. The
   snapshot still shows their state.

Never leave out a confirmation or a failure: the record would then say something else. When the record
is still over 64 KiB, answer `outcome-too-large` and sign nothing.

*A response* with no `records` input takes the signed failures first, then the publisher's
confirmations, then the subject's own claims, each in the order of the commitments, and stops at 16
records. Then it takes EEP records, at most 8: first the groups of the declines that the person chose
to show, then the EEP versions of the subject's commitments. Over 64 KiB, leave out from the end: first
the EEP versions, then the claims, then the confirmations. Failures come first, because RP-12
says that the response must show one that the publisher left out. When the input names more than 16 records, answer `too-many-records`.

*A decline in a response* (Q6) goes in as one group: the demand, the subject's decline, and the version
of this deal with the same `eep_id`. The node adds one only when the person names the demand in
`declines`, because the response is public and the publisher may not have shown this demand. A named
decline that cannot go in is refused before signing, and never left out in silence: `no-such-record`
when this node holds no such demand or no decline of it, `eep-record-has-text` when the demand has a
`note` or the decline has a `reason`, `too-many-records` when the groups need more than 8 EEP records,
and `outcome-too-large` when they do not fit in 64 KiB.

**D-G1b-12. The send states.** `waiting`, `accepted`, `stopped`. One step of a send is one call:

1. `exchange.info` at the home exchange. Keep its `issuer_did` in the row. A send that waited for a
   retry starts at this step again, so the `issuer_did` is always fresh.
2. The write. On success, check the receipt: its signature, its type, the record id, the exchange and
   that its issuer is that `issuer_did`. A bad receipt stops the send with `receipt-not-valid`.

The two steps can run in two different drives.

`rate-limited` (with or without `data`), `retry-later`, an internal error of the exchange (`-32603`,
for example a short database error) and a failed call are tried again, after 1 minute, then twice as
long each time up to 6 hours, for 30 days. Every other code stops the send. When
the home exchange is this node, both steps run in the process. A second withdrawal gets the receipt of
the first one, so its record id differs; the row then says `accepted` with `already_withdrawn: true`.

**D-G1b-13. One open send for each deal and kind.** While one evidence record of a deal is `waiting`,
`publish-outcome` answers `outcome-in-progress`. So `supersedes` always names an accepted record. On
`not-latest`, the exchange gives the id it holds in `data.record_id`. The drive stores it in the send
row as `stored_record_id`, `exchange.reputation-sends` returns it, and `transaction` stores it in
`outcomes`. The next try names it in `supersedes`. So a node restored from an old backup can replace
its record.

**D-G1b-14. What `read-evidence` returns.** The checked view, not the signed text. The page is up to
768 KiB, and the Hub's answer limit is 1 MiB, so both together do not fit. Records are checked in
order until the next one does not fit the limit of Q3. The record, its response and its withdrawal
each have their own state: `checked`, `failed` with a `code`, or `not-checked`. A `failed` withdrawal
or response changes nothing in the view of the record. `record_ids` (at most 20) checks only those.
The answer's own size is bounded too: when it passes 900 KiB, the rest is `not-checked`.

*What counts in the 560:* one for each signature that the reader checks, each time it is checked. That
is the outer record, every record in the presentation, every EEP record, the response, its records and
its EEP versions, the two halves that are checked again for the response, the withdrawal, and every
membership record. One evidence record with 16 commitments, a full response and a withdrawal can count
56, without failures and memberships.

**D-G1b-15. An EEP record is related only when the right party signed it.** The signer of a version
writes its `cause`, so the cause alone proves nothing about the other party. The checks of
`roym_core::eep` compare the parties only inside one record. So the EEP check also compares with the
deal:

- *A version:* its `issuer_did` and `holder_did` are the two parties of the deal. For `issued`, the
  commitment is an `eep-issue` and its giver is the issuer. For `returned` and `reinstated`, it is an
  `eep-return` and its giver is the holder. These are the roles of
  [owner_is_holder_for](../../../../crates/roym_transaction/src/app/eep_issue.rs#L552).
- *A demand:* a version in the same list has its `eep_id`; the demand's signer is that version's holder
  and its `issuer_did` is that version's issuer.
- *A decline:* it `answers` a demand in the same list with the same `eep_id`; its signer is that demand's
  `issuer_did` and its `holder_did` is that demand's signer.

Everything else is `eep-record-unrelated`.

## 6. Step-by-step changes

Each step builds and its tests pass. Run `cargo nextest run -p <crate>` after each step.

### S0. Checks before code

1. If `main` moved after `d4a3a165`, rebase and check the line numbers of this plan again.
2. Read the owner's answers in section 2.1.
3. `mise run build:roym` on the base. Write the sizes of all components in section 7.4. Also write the
   time of the first call to a fresh `exchange` instance.
4. Write the worst-case page of T19 first, as a fixture: a full 768 KiB page of 16-commitment records.
   The records also carry EEP records, responses and withdrawals. Measure how many records fit, and
   the instructions of checking them in the WASM build. S0 has only `verify_presentation` and the
   existing EEP checks, so this is a first number for Q3. S4a measures the whole check path.

### Stage 1: the records and their checks (`roym_core`)

**S1. Types.** New file `reputation/records.rs`. Add the four names and constants to `record.rs`.

```rust
pub const MAX_EEP_RECORDS: usize = 8;
pub const MAX_NOT_RECEIVED: usize = 16;
pub const MAX_RESPONSE_RECORDS: usize = 16;
pub const MAX_REPUTATION_TEXT_BYTES: usize = 2_000;

pub struct EvidencePayload {
    pub agreement: String,
    pub subject_did: String,
    pub home_exchange: String,
    pub presentation: Presentation,
    #[serde(default)]
    pub eep_records: Vec<String>,
    #[serde(default)]
    pub not_received: Vec<String>,
}

pub enum Target { Evidence, Opinion } // kebab-case

pub struct ResponsePayload {
    pub agreement: String,
    pub target: Target,
    pub author_did: String,
    pub text: LocalText,
    #[serde(default)]
    pub records: Vec<String>,
    #[serde(default)]
    pub eep_records: Vec<String>,
}

pub enum WithdrawalLabel { SettledOtherwise, Forgiven, ComplaintWithdrawn } // kebab-case

pub struct WithdrawalPayload {
    pub agreement: String,
    pub subject_did: String,
    pub target: Target,
    pub label: WithdrawalLabel,
}

pub struct ExchangeReceiptPayload {
    pub record_id: String,
    pub subject_did: String,
    pub agreement: String,
    pub received_at_secs: u64,
    pub exchange: String,
}
```

All have `deny_unknown_fields`, as other signed payloads do. `target: "opinion"` parses, and the
exchange refuses it with `record-not-allowed` until G2. The envelope's `subject` is the subject's DID
in all four. Also here: `deal_key(agreement, a, b)`.

**S2. EEP records.** New file `reputation/eep_records.rs`:
`check_eep_records(records, view, now) -> Result<Vec<EepPayload>, CheckError>`. The view gives the two
party DIDs and the kind and giver of each commitment. Verify each envelope
with `VerifyOptions::allowing_expired`, then reuse
[parse_payload](../../../../crates/roym_core/src/eep.rs#L277),
[check_payload](../../../../crates/roym_core/src/eep.rs#L289),
[check_demand](../../../../crates/roym_core/src/eep/requests.rs#L120) and
[check_decline](../../../../crates/roym_core/src/eep/requests.rs#L162). A version is related when
its cause is `issued`, `returned` or `reinstated`, names this agreement and one of its commitments,
and the parties and the commitment kind are those of D-G1b-15. A demand and a decline are related only
by the rules of D-G1b-15. The order in the list does not matter: read the versions first, then the
demands, then the declines. The private `names` function in
[not_received.rs](../../../../crates/roym_core/src/reputation/not_received.rs#L26) already
compares a cause with a commitment; make it `pub(super)` and use it.

**S3. The record checks.** New file `reputation/check.rs`.

```rust
/// Everything about an evidence record that needs no store.
pub fn open_evidence(envelope: &str, now: u64) -> Result<OpenedEvidence, CheckError>;
/// Checks 2 to 5: what the record shows, for which exchange, about whom.
pub fn check_deal(opened: &OpenedEvidence, exchange: &str, now: u64)
    -> Result<PresentationView, CheckError>;
/// Checks 7 and 8.
pub fn check_contents(opened: &OpenedEvidence, view: &PresentationView, received_at: u64, now: u64)
    -> Result<(), CheckError>;
pub fn open_response(envelope: &str, now: u64) -> Result<OpenedResponse, CheckError>;
/// Everything about a response that needs only the two halves of the deal.
pub fn check_response_records(opened: &OpenedResponse, halves: &[String; 2], now: u64)
    -> Result<PresentationView, CheckError>;
/// A response, against the evidence record it answers. The exchange and the
/// reader both call it.
pub fn check_response(opened: &OpenedResponse, evidence: &OpenedEvidence, now: u64)
    -> Result<PresentationView, CheckError>;
pub fn open_withdrawal(envelope: &str, now: u64) -> Result<OpenedWithdrawal, CheckError>;
/// A withdrawal, against the evidence record it takes back. The exchange and
/// the reader both call it.
pub fn check_withdrawal(opened: &OpenedWithdrawal, evidence: &OpenedEvidence)
    -> Result<(), CheckError>;
pub fn check_receipt(envelope: &str, expect: &ExpectedReceipt<'_>, now: u64)
    -> Result<ExchangeReceiptPayload, CheckError>;
```

- `CheckError` has `code()`. It wraps `ProofError` and
  [PresentationError](../../../../crates/roym_core/src/presentation/types.rs#L161) and keeps their
  codes. So a record that `verify_presentation` refuses also has a named `data.code`, for example
  `halves-disagree` or `commitment-mismatch`.
- `check_deal` runs [verify_presentation](../../../../crates/roym_core/src/presentation/verify.rs#L81)
  once, then [check_proof](../../../../crates/roym_core/src/reputation/proof.rs#L42). Refuse
  disclosures *before* the verification, so the code is `disclosure-not-allowed`. Then compare the
  signer of the outer record with the writer, `view.deal.quote_author_did`: when they are the same and
  the view has no snapshot, answer `snapshot-missing`. `check_proof` cannot do this, because it does
  not know the publisher.
- `check_contents`: at most one settlement record and one failure for each commitment
  (`too-many-records`); no `step` (`record-not-allowed`); S2; then
  [check_not_received](../../../../crates/roym_core/src/reputation/not_received.rs#L26) for
  each id. Refuse an id that is listed twice.
- `check_response_records`: build a presentation from the two halves and the response's records, run
  `verify_presentation`, then `check_proof` on the view. So each record is checked against the same
  terms, and `check_proof` refuses a quote, a snapshot that the writer did not sign and a snapshot that
  leaves a commitment out. The signer and `author_did` are the two parties of the deal
  (`not-a-party`). Allowed: the subject's own settlement records; a confirmation signed by the
  publisher; one writer snapshot; one failure for each commitment (Q5). The EEP records pass S2, and
  the commitments that the versions name are given by the subject. A demand and a decline are allowed
  only as a pair (Q6): the subject signed the decline, and the decline answers that demand. A demand
  with no decline, or a decline that the publisher signed, is `record-not-allowed`. S2 checks the pair
  inside the response, so neither the exchange nor the reader needs the demand in the evidence record.
- `check_response`: the signer is the evidence's subject (`not-the-subject`); the agreement is the
  record's, the target is `evidence` and `author_did` is the publisher (`no-such-record`). Then
  `check_response_records` with the evidence's two halves.
- **The `seq` rule is only for a write.** The exchange compares a snapshot in a new response with the
  one in the evidence, if there is one: its `seq` must be higher (`older-record`). A reader does not
  check this. The publisher may replace its record with a newer snapshot later, and an honest response
  to the earlier version would then fail.
- `check_withdrawal`: the signer is the publisher; the agreement and `subject_did` are the record's;
  the target is `evidence` (`no-such-record`).
- The reader passes the receive time that the exchange reports.

**S4. Wire and method types.** New file `method/exchange/reputation.rs`, beside `friends.rs`: the
inputs and outputs of all new `exchange` methods. Wire inputs do not deny unknown fields. Owner inputs
do. Add `evidence_members_only` to `ExchangeSettings`
([method/exchange.rs](../../../../crates/roym_core/src/method/exchange.rs#L236)) and to
`ExchangeInfoOutput`, both with `#[serde(default)]`.

**S4a. Measure again.** Repeat the measurement of S0 with the finished checks: the outer record, S2,
S3, the response, the withdrawal and the memberships, on the same page. This number decides the limit
of Q3. If a full page is over 70 % of the instructions, lower the number now, and tell the owner.

### Stage 2: the exchange takes records (`roym_exchange`, server half)

**S5. The store.** New `app/evidence.rs` with `app/evidence/{store,publishers,limits}.rs`: the
collections and indexes of D-G1b-3 (`evidence` on `subject_did`, `publisher_did`,
`first_received_at_secs`; `evidence_records` and `evidence_replaced` on `key`), the row types, and one
write function and one repair function for the three kinds, as D-G1b-4 says.
Add `aggregate` to the test host for `$match` with `$group` and `$sum`, with a test that compares it
with the real data layer for the queries used here.

**S6. The gate.** `publishers::note(host, issuer, now)`: one call in
[finish_publish](../../../../crates/roym_exchange/src/app/publication_ops.rs#L276). This file
has 788 lines, so add nothing else to it. Fill the rows in
[rebuild_search_index](../../../../crates/roym_exchange/src/app/search_ops.rs#L439) from
the listings it already walks. A withdrawal of a listing also updates the time: the listing was held
until then.

**S7. The three writes.** `app/evidence/{publish,respond,withdraw}.rs`, in the order of D-G1b-6. Each
has one entry that takes the envelope, so the wire handler and the in-process send call the same
function. Sign the receipt with
[sign_synorg_record](../../../../crates/roym_core/src/signing.rs#L258), as `exchange.hide`
does, and change every signing error to `retry-later` (D-G1b-5). Without settings, answer
[no_exchange](../../../../crates/roym_exchange/src/app.rs#L210).

- A response needs a stored record (`no-such-record`), or `already-removed` when the key says so. It
  is allowed after a withdrawal. It is stored with `for_record_id`, so a reader sees "written for an
  earlier version". It runs `check_response` and the `seq` rule.
- A withdrawal runs `check_withdrawal`. It answers a stored withdrawal with the first receipt.

Add the rows to `service_methods!` and `WIRE_REACHABLE`. Add nothing to `QUEUED_WIRE` (Q2).

### Stage 3: the exchange answers reads, and cleans up

**S8. `exchange.evidence`.** `app/evidence/read.rs`. Default 20, at most 50, and at most
[MAX_ANSWER_BYTES](../../../../crates/roym_core/src/browse/page.rs#L35) of the answer's JSON
with whole items. One item is an evidence record and a response, each up to 64 KiB before the JSON
quotes are escaped, so at least one always fits. Attach memberships with
`load_views` and `valid_pairs_for`, as [browse_ops.rs](../../../../crates/roym_exchange/src/app/browse_ops.rs#L412)
does, once for each publisher.

```rust
pub struct EvidenceOutput {
    pub records: Vec<EvidenceItem>,
    pub totals: EvidenceTotals,       // records, withdrawn, with_not_received
    pub memberships: Vec<MembershipPair>,
    pub next_cursor: Option<String>,
}
pub struct EvidenceItem {
    pub record_id: String,
    pub publisher_did: String,
    pub envelope: Option<String>,     // None after remove-signer
    pub received_at_secs: u64,        // of this version
    pub first_received_at_secs: u64,
    pub not_received_changed_at_secs: Option<u64>,
    pub removed_at_secs: Option<u64>,
    pub response: Option<AttachedItem>,
    pub withdrawal: Option<AttachedItem>,
}
pub struct AttachedItem {
    pub record_id: String,
    pub envelope: Option<String>,     // None after remove-signer
    pub received_at_secs: u64,
    pub for_record_id: String,        // the version it was written for
    pub removed_at_secs: Option<u64>,
}
```

These are the exchange's words. The checked state of each part is only in the answer of
`exchange.read-evidence` (D-G1b-14).

**S9. `exchange.counterparty-sets`** in `app/evidence/sets.rs` (D-G1b-8). It counts records that are
stored and not removed. A withdrawn record still counts: the deal happened.

**S10. `exchange.remove-signer`** in `app/evidence/remove.rs`, and retention in
`app/evidence/retention.rs`. Call retention from `drive_until` after the settings are loaded.

**S11. Backup.** Two sections, `publishers` and `removed_signers`, in
[backup.rs](../../../../crates/roym_exchange/src/app/backup.rs#L47), and
`app/evidence/backup.rs` with the two methods of Q4.

*Export.* Walk `evidence_keys` in the order of its ids, not `evidence`: a key that retention removed
has no `evidence` row. For each deal and publisher, take the key rows, the `evidence` row when there is
one, and by `key` every row of `evidence_records` and `evidence_replaced`. A part ends before the key
that would pass 512 KiB, and holds at least one key. A key with too many replaced ids goes on in the
next part: that part repeats the key row and holds the next `evidence_replaced` rows. So the cursor is
the key and, when needed, the last replaced id.

*Import.* It checks the signed manifest, the row ids and that each text has the record id of its row.
It does not verify every inner signature: the bundle is the owner's own, and a reader checks all of
them anyway. When this node already has the key with another record id, or with `removed_at_secs`, skip
the rows of this key and count them in `skipped`. So an import never brings back a removed record. Else
`create` each row that is missing, the key row last, and never change a row that exists. So an import
that stopped in the middle can run again.

*The callers* (B11, B12). `roym backup create` calls `exchange.export-evidence` until there is no
cursor, after the eight exports, and stores the parts as `evidence_parts` beside `bundles` in the
encrypted payload. `restore-data` imports each part after `exchange.import`. An archive without
`evidence_parts` restores as before. The Hub's Backup screen gets the one line of B12, in both
languages, and a backlog row.

**S12. Close PR 1.** Router rows for `exchange.evidence`, `exchange.remove-signer` and the two
backup methods. The three writes and `exchange.counterparty-sets` get none, because the owner reaches
them through the client half. List them as unrouted in
[contract_exchange.rs](../../../../crates/roym_web/tests/method_contract/contract_exchange.rs#L330).
Shape files. Living docs of section 9 for PR 1. The import pass.

### Stage 4: send (`roym_exchange`, client half)

**S13. The queue.** `app/reputation_client/sends.rs`: `exchange.send-reputation { envelope,
home_exchange }`, only for `Caller::Internal` and with no router row. It takes the method from the
record type. It stores the row and records an `exchange.job` event, as
[matching_jobs.rs](../../../../crates/roym_exchange/src/app/matching_jobs.rs#L148) does, so the drive
wakes at once. The same record again answers the stored row.
`exchange.reputation-sends { record_ids? }` returns the rows without the signed text, with
`stored_record_id?`. When a row ends, remove its signed text. Rows that ended are kept 30 days.

**S14. The drive.** `app/drive/reputation_sends.rs`, D-G1b-12. Use
[call_remote](../../../../crates/roym_exchange/src/app/remote_call.rs#L17) with `idempotent: true` and
[remote_reply](../../../../crates/roym_exchange/src/app/client_sources.rs#L71), which keeps the remote
`data.code`. Start a call only when 2 100 ms are left; at most 2 calls in one drive. Run it **last**: a
node that is off must not take time from the rest.

*A busy drive must not stop the sends.* A call waits up to 2 000 ms for its reply, and a drive has
3 000 ms. The feed keeps time only for matching (`MATCH_RESERVE_MS`), so a drive with much other work
may never have 2 100 ms at its end. Keeping that time in every drive would stop the feed. So they take
turns. When a send was due and got no time, write a `reputation-owed` row in `node_state`. The next
drive that finds this row and a due send makes **one** call first, after `prune_wire_slot_counters`,
and removes the row. So the sends get at most every second drive from the front, and the other work
gets all the rest. The growing pauses keep an exchange that is off from being due often.

Run it also when this node has no exchange settings: most authors run no exchange. That is a second call,
in the early return of `drive_until`.

### Stage 5: read (`roym_exchange`, client half)

**S15. `exchange.read-evidence`** in `app/reputation_client/read.rs`, D-G1b-14. Pattern:
[shop_call.rs](../../../../crates/roym_exchange/src/app/shop_call.rs#L24). Check the answer's size
with `check_answer_cap`. Count the envelopes of a record before checking it (parse only). The label
comes from [Labeler](../../../../crates/roym_federated_query/src/trust.rs#L94) with the reader's trusted
authorities. An item whose publisher or subject in the envelope differs from what the exchange says is
`failed`. The reader runs `check_response` and `check_withdrawal` on the attached items against the
checked record. An exchange can attach any signed record, also one of another deal; such an item is
`failed` and gives no label. When the record itself is `failed`, its attached items are too. When the
record has no text (after `remove-signer`), its attached items are `not-checked`. When the exchange
is this node, read in the process.
`exchange.read-counterparty-sets` is the same without checks: the answer is the exchange's word, and
the field `source` says so.

### Stage 6: build and sign (`roym_transaction`), and close

**S16. Make room.** `app/backup.rs` has 798 lines. Move the history sections to
`app/backup/history.rs` with their comments, in a commit of its own.

**S17. The builder.** `app/outcome_ops.rs` with `app/outcome_ops/{collect,state,backup}.rs`.

- `transaction.publish-outcome { agreement, not_received? }` → `{ record_id, left_out, state }`.
  Refusals before signing: `deal-not-formed`, `no-home-exchange`, `outcome-in-progress`,
  `outcome-too-large`, and every code of the pure checks (D-G1b-2).
- `transaction.respond { agreement, target, author_did, text, records?, declines? }` →
  `{ record_id, left_out, state }`. `records` are record ids. When absent, the node takes the signed
  failures and, for each commitment, the publisher's confirmation, else its own claim, in the order of
  D-G1b-11. `declines` are the record ids of demands whose decline the person wants to show. The demand
  and the decline come from `obligation` with `demand.get`, and the version from `eep_history`. It runs
  `check_response_records` before it signs.
- `transaction.withdraw { agreement, target, label }`.
- Sign with [resolve_principal_and_owner](../../../../crates/roym_core/src/signing.rs#L220)
  and `sign_record`, as the other deal records are. Then `exchange.send-reputation`. When the sibling
  call fails, the row stays `not-queued` and the drive sends it again: the same record is a no-op there.
- [collect_settlement_records](../../../../crates/roym_transaction/src/app/present_ops.rs#L186)
  takes every half. Do not change it; `collect.rs` picks one for each commitment from the same rows.
  Reuse `later::collect_failures`.
- An `outcomes` row holds the signed text only while it is `not-queued` or `waiting` (D-G1b-3).

**S18. The receipts.** After the other parts of `transaction.drive`
([drive.rs](../../../../crates/roym_transaction/src/app/drive.rs#L67)): when an `outcomes` row
is open, ask `exchange.reputation-sends` for those ids and store the state, the receipt, the
`issuer_did`, the code and `stored_record_id`. When the answer does not know an id, queue the signed
text again with `exchange.send-reputation`: the same record is a no-op at the home exchange. When the
row has no signed text, set it to `stopped` with the code `send-lost`. So no row stays `waiting` for
ever, and the owner can publish again. `transaction.` is a prefix route, so the router needs no new
row. The new collection is in the export, without the signed text (D-G1b-3).

**S19. Close.** Shape files, living docs, AGENTS.md, change docs, `status.md`, backlog, the import pass,
`mise run verify`.

## 7. Tests and checks

### 7.1 Tests

The Unit tests are in `crates/roym_core/src/reputation/tests/`. The Service tests of the server half
are in `crates/roym_exchange/src/app/evidence/tests/`, one file for each topic. The fixtures build
real signed deals; take the `Party` signer out of
[tests/size.rs](../../../../crates/roym_core/src/reputation/tests/size.rs#L43) into `testing/` and use it in
both crates.

| # | Test | Kind | Criteria |
| --- | --- | --- | --- |
| T1 | each refusal of `open_evidence`, `check_deal` and `check_contents`, one case for each code, also `snapshot-missing` and the code of a presentation that does not verify; the first failing check gives the code | Unit | RP-1, RP-4 |
| T2 | EEP records: each cause; a demand with and without its version; a note; a reason; 9 records; the order in the list. One case for each line of D-G1b-15: a version with another holder or issuer; the wrong commitment kind; the wrong giver; a demand signed by a person who is not the holder; a decline signed by a second key; a decline that answers a demand that is not in the list | Unit | RP-6 |
| T3 | responses: each allowed and refused record; a claim signed by the wrong party; a snapshot that the writer did not sign; an incomplete snapshot; a quote; another agreement, target or author; a demand with the subject's decline is accepted, also when the evidence record does not hold the demand; a demand alone, a decline alone, a decline by the publisher and a decline with a reason are refused; the `seq` rule on a write and not on a read | Unit | RP-8 |
| T4 | withdrawal: three labels; an unknown label; a wrong subject, signer, agreement and target | Unit | RP-9 |
| T5 | receipt: wrong record id, exchange, issuer, type and signature | Unit | RP-41 |
| T6 | the size test of G1a, now with the real payload type, and with 1, 4 and 16 failures beside the 16 confirmations; write the sizes in section 7.4 | Unit | RP-4 |
| T7 | `deal_key` is the same for both orders of the DIDs and different for another agreement | Unit | RP-5 |
| T8 | `publish-evidence` accepts a good record from the writer and from the other party with no snapshot; every refusal stores nothing and uses no budget; RP-12's four cases; with no signing certificate and with an expired one the answer is `retry-later` and nothing is stored | Service | RP-1, RP-4, RP-6, RP-12, RP-41 |
| T9 | same envelope; replacement; old envelope again; lower `seq`; snapshot missing in the replacement; after a withdrawal; the date of a changed `not_received`; a crash after each write of D-G1b-4, for a first record and for a replacement: the next write repairs the key, and the deal has one listing | Service | RP-5 |
| T10 | the 21st record of a signer; the 2 001st of all; the full store refuses a new record and takes a replacement; two first writes at once give one record, and the loser never gets a receipt, also when it is sent again; the same for two replacements of one record | Service | RP-5, RP-40 |
| T11 | response: replaced; two at once; a response and a withdrawal at once both stay; kept after a replaced record with `for_record_id`, allowed after a withdrawal, from a stranger | Service | RP-8 |
| T12 | withdrawal: visible with its label; a second one is a no-op; `target: opinion` refused | Service | RP-9 |
| T13 | read: newest first over 3 pages; 768 KiB; totals; a replacement does not move; memberships; a publisher with none; no settings | Service | RP-7, RP-10 |
| T14 | sets: both directions; mutual pair once; 101 counterparties; 21 DIDs; an anonymous caller | Service | RP-11 |
| T15 | remove signer: hidden at once; later writes refused; the same old envelope refused; its response hidden; more than 200 rows end over drives; when the work is done, the totals and the counterparty sets do not count the removed records | Service | RP-40 |
| T16 | retention at the exact second; a response does not extend it; `already-removed`; the marker ends after 5 years; the gate after 5 years | Service | RP-42 |
| T17 | sends: accepted; each retry code, also `rate-limited` with no `data`; the pauses; stop after 30 days; a bad receipt; own exchange; a node with no exchange settings; an internal error is tried again; a drive with matching work every time still sends; `stored_record_id` is in the answer; an ended row has no signed text | Service | RP-41 |
| T18 | read on the client: the label from the reader's own authorities; a changed record is `failed`; a withdrawal and a response moved from another deal are `failed` and give no label; an honest response to an earlier version is `checked`; `record_ids`; the limit in the middle of a page | Service | RP-7 |
| T19 | the worst page (16-commitment records with responses, withdrawals, EEP records and memberships) on the WASM build with the default sandbox limits ends without a trap and under 70 % of the instructions; the answer is under 1 MiB | Parity | RP-10, EM-19 |
| T20 | scenario 347: publish, publish again, refusals, "not received" | Parity | RP-1, RP-4, RP-12 |
| T21 | scenario 348: response, withdrawal, `exchange.evidence`, `counterparty-sets`, `remove-signer`; scenario 349: `read-evidence` and `reputation-sends` | Parity | RP-7, RP-10, RP-11 |
| T22 | two nodes: a customer on node B buys from node A, whose exchange is the home exchange; publishes; node A answers; B withdraws; B reads and checks. In a second test, A's node starts after the first try. | Two-node | RP-4, RP-41 |
| T23 | `transaction`: the record chosen for each commitment; what is left out: a decline with a reason takes its demand out too, a demand that is open or got a quote stays out, 9 EEP records, the size with failures, `outcome-too-large`; a response with 17 records; a response with a chosen decline, and each refusal of `declines`; each refusal before signing; the receipt arrives by the drive; `not-latest` recovers; a send that `exchange` does not know is queued again, and is `send-lost` with no text | Service | RP-4, RP-5 |
| T24 | the export in parts: 3 parts, import, the same read; a damaged part; the same part twice; a key over two parts; after the import, a removed key and a replaced id are still refused. With 100 sends of 16-commitment records, half of them `waiting`: `exchange.export` holds no send, and the `outcomes` section holds no signed text and is under 300 KiB. An imported `waiting` row is `send-lost`. | Service | RP-5, RP-42, RP doc, "Storage" |
| T25 | the settings: absent `evidence_members_only` keeps the value; on: a member passes, a stranger does not, a stale authority admits nobody | Service | RP-4 |
| T26 | `roym backup create` on a node whose exchange holds evidence, then `restore-data` on a clean node of the same owner: `exchange.evidence` there gives the same records. An archive without `evidence_parts` restores too. | Two-node | RP doc, "Storage" |

T26 is in `roym_evidence_e2e.rs`, because `roym_restore_e2e.rs` has 791 lines. It runs the functions of
`roymctl`, not a copy of their loop. T19 is a new file beside `trust_ceiling.rs`. T20 and T21 are in a new
`dual_build_parity/evidence.rs`. T22 is `crates/substrate/tests/roym_evidence_e2e.rs`, with
`common::roym::RoymNode` and `common::roym_match::publish_offering_to`; ports come from `alloc_ports`.
Use a controllable clock
in Service tests. Do not sleep.

### 7.2 Checks

- `mise run verify`: every gate passes, no `--skip`. Once for each PR.
- `mise run build:roym` before the parity run. The run must report 0 skipped scenarios.
- `python3 .github/scripts/check-planning-refs.py` on the diff.
- Demo: `- none: the screens come with the next slice` for G1b. `demo:` of the RP doc already lists
  story 81, and it stays.

### 7.3 How this plan uses earlier reviews

| Earlier finding | Here |
| --- | --- |
| G1a P1: a signer's own claim was trusted | the exchange takes nothing from `subject_did`, `home_exchange` or the envelope's subject without comparing it with the deal; the reader compares again (S3, S15) |
| G1a code review: a publisher can leave its failure out | Q5: the response can show it |
| Golden files forgotten (F4 R16) | S12 and S19 |
| A test that does not prove its claim (F4 R10) | read 7.1 again before you fill a Test cell in the RP doc |
| Lost comments when code moves (F3 R3) | S16 moves code in its own commit |
| Long `::` paths in added code (F3 R7, R12) | the import pass in S12 and S19 |
| Files near 800 lines not seen in the plan (F3 P8, F4 P15) | section 7.4 |
| Size stops passed without asking (F4 R18) | Q1 and section 7.4 |
| The client's checks can use up the WASM limit (F1a review) | Q3, S0 and T19 |

### 7.4 Size

| File | Lines now | Plan |
| --- | --- | --- |
| `roym_exchange/src/app/publication_ops.rs` | 788 | one call |
| `roym_exchange/src/app/status_cache.rs` | 650 | nothing |
| `roym_exchange/src/app/browse_ops.rs` | 566 | nothing; `evidence/read.rs` calls the same helpers |
| `roym_exchange/src/app/{backup,drive,api}.rs` | 191, 102, 116 | small |
| `roym_core/src/eep.rs` | 700 | nothing |
| `roym_core/src/router.rs` | 495 | about 8 rows |
| `roym_transaction/src/app/backup.rs` | 798 | S16 moves code out first |
| `roym_transaction/src/app.rs` | 741 | one constant and one `ensure_coll` |
| `roym_web/tests/method_contract/shapes_exchange.rs` | 606 | a new sibling `shapes_evidence.rs` |
| the capped parity helper files | capped | nothing added |
| `roymctl/src/commands/roym/backup.rs` | 348 | the evidence parts |
| `substrate/tests/roym_restore_e2e.rs` | 791 | nothing; T26 is in the new file |

| Component | Before (S0) | After G1b | Stop |
| --- | --- | --- | --- |
| `exchange` WASM, Linux | 2 813 438 | not measured | 3 800 000 after G1b (raised by the owner on 2026-12-28; Q1 had 3 560 000) |
| `exchange` WASM, local | 2 833 975 | 3 787 257 | PR 1: baseline + 620 000. PR 1 was at 3 586 340, over it, and the owner accepted that. |
| `transaction` WASM | 3 573 627 | 3 780 523 | 3 850 000 (raised by the owner on 2026-12-28 from the base plus 5 %) |
| `obligation` | 2 138 527 | 2 138 511 | baseline plus 1 % |
| `web` | 319 818 | 320 178 | baseline plus 1 % |
| `conversation` | 1 084 455 | 1 084 455 | baseline plus 1 % |
| `profile` | 791 632 | 791 632 | baseline plus 1 % |
| `catalog` | 1 679 223 | 1 679 223 | baseline plus 1 % |
| `scheduling` | 720 588 | 720 588 | baseline plus 1 % |
| `membership` | 959 363 | 959 363 | baseline plus 1 % |
| `inbox` | 819 841 | 819 841 | baseline plus 1 % |
| Hub main script, `gzip -9` | 104 782 | 104 836 | baseline + 300: one text line on the Backup screen |

Compare only builds from one folder. If a component passes its stop, stop and ask the owner.

The WASM sizes were measured at the close of the slice, on macOS: `main` at `d4a3a165` and the branch,
built one after the other in one folder. The time of the first call to a fresh `exchange` instance
was not measured.

## 8. Deferred backlog

Add to [deferred-backlog.md](../../deferred-backlog.md):

| Row | Reason | Target |
| --- | --- | --- |
| **`exchange.export` and `transaction.export` are one answer of at most 1 MiB** | The router refuses a larger body in both directions. An exchange with some hundred listings, or a person with many deals, cannot export. G1b avoids it only for evidence. | TBD |
| **`exchange.remove-signer` has no undo** | An owner who removes a signer by mistake cannot take the marker back. | TBD |
| **Many free identities can use up an exchange's daily records** | 100 signers with 20 records each fill the 2 000 of a day. Honest writers wait and try again. A share for members first would help. | TBD |
| **The Hub's Backup screen does not hold evidence records** | The Hub saves one file for each service. Evidence has many parts. The screen says so and names `roymctl roym backup create`. | TBD |
| **Evidence restored on a new node names the old exchange** | Every record holds the routing id of the deal's home exchange. A new node has a new one, so readers show the restored records as `failed` (`not-home-exchange`), and open deals can publish nothing. Moving the whole node keeps the id. | TBD |
| **Evidence is not checked against retired or stolen signing keys** | The checks use no revocation list, as for listings. | TBD |

Keep the rows about grants, mailbox receipts, split EEPs and "No Hub screen shows a deal to a third
party". All stay true.

## 9. Living docs and change docs at close-out

| Document | Change |
| --- | --- |
| [system-architecture.md](../../../system-architecture.md#L1165) | the count of `exchange` wire methods; the record table; a short part "Evidence at the home exchange": what is stored, the checks, the receipt, retention; the list of what the Roym archive holds. The text ["Envisioned"](../../../system-architecture.md#L1433) says that Roym has no reputation record; correct it. |
| [developer-guide.md](../../../developer-guide.md#L2007) | the new methods with inputs, outputs, limits and every refusal code, also those of a presentation that does not verify; `evidence_members_only`; the totals that are late after `exchange.remove-signer`; the export in parts, and what `roym backup` and the Hub's files hold; the send states |
| [system-requirements-spec.md](../../../system-requirements-spec.md#L712) | the list of `Open` methods |
| [roym-integrated-experience-spec.md](../../../roym-integrated-experience-spec.md#L534) | only if the rule is now false; the RP close-out plans its change, and a person sees evidence from G1c on |
| [TERMINOLOGY.md](../../../TERMINOLOGY.md) | "Evidence record", "Response", "Withdrawal", "Exchange receipt", "Not received", "Proof of formation" |
| `AGENTS.md` | the wire table of `exchange`, the new local methods, the collections, the drive |
| [traceability-matrix.md](../../traceability-matrix.md#L68) | the evidence for `[P2P-REP]` and `[PRD-TRU]` |

Living docs cite no change doc and no slice.

- **RP doc:** the Test cells of section 3.1; for a criterion that G1c or G2 finishes, say what is left.
  Tick the G1b task after PR 2. The deviations of section 2.3. If S4a lowers Q3's number, change it in
  "First values". The status stays `draft`.
- **EM doc:** the line under EM-19. The status does not change.
- **VX and OB docs:** no change.
- **`status.md`:** the G1b row, with both PRs and the measured sizes.

## 10. Exit criteria

- [x] Every test of section 7.1 exists and passes, and each Test cell names a test that proves it.
      Proof: T1 to T26 are in the files that section 7.1 names; CI passed on `a22653cb`
      ([run](https://github.com/syneroym/syneroym/actions/runs/52243100296)); code review rounds 1
      and 2 checked the Test cells.
- [ ] `mise run verify` passes with no `--skip`, after a fresh `mise run build:roym`, for each PR.
      Not met as written: neither PR 1 nor PR 2 recorded a full local run. The CI of both passed.
- [x] Every row of section 4 is true, and the diff has no other behaviour change. Proof: code review
      rounds 1 and 2; the differences from this plan are listed in the RP doc.
- [x] `deal/transition.rs`, `progress.rs` and `eep/resolve.rs` are not changed. Proof:
      `git diff d4a3a165..` lists none of them.
- [x] Every refusal of the new methods has a `data.code`, and the developer guide lists it. Proof:
      review finding R9, fixed, and a comparison of the codes in the code with the guide.
- [ ] S4a was measured before stage 2 started. The worst-case read (T19) is under 70 % of the
      instruction limit, and the number is recorded. Met except the order: no record shows that
      the measurement came before stage 2. The worst read is about 30 % of the limit
      ([status.md](status.md)).
- [x] The size table is filled, and no stop is passed without the owner's answer. Proof: section
      7.4. The Linux size of `exchange` is not measured.
- [x] The owner's answers are recorded in section 2.1, and in the RP doc where they change a rule.
- [x] Sections 8 and 9 are done. Proof: the rows are in the deferred backlog; the living docs and
      change docs are updated.

## 11. What G1b does not do

- No new Hub screen, no form and no notice before Accept (RP-2, RP-13, RP-44, and the Hub part of RP-7 and
  RP-10: G1c).
- No opinion, no writing window, no `final-proof`, no `opinion-state` and no stored `seen_at` or
  `final_at` (G2). G2 adds these times with its own rows under the same deal key. Before release no
  migration is needed, so evidence accepted before G2 has no `seen_at`. G2's plan must say what it uses
  for such a deal.
- No contact questions (G3). No forwarded evidence reads, no standing card and no closed-group label
  (G4).
- No number, score or rank computed by the exchange.
- No change to a deal's state or to an EEP. "Not received" is only shown.
- No new `roymctl` command; only `roym backup` changes. `roym <method> '<json>'` reaches every owner
  method.
- No mailbox for `exchange`.
