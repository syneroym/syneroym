# M08G slice G2 — Opinions from both parties: implementation plan

**Reader:** the developer who builds this slice, and the reviewers of the plan and the code.

**Goal:** after a deal, each party can write one opinion about the other. The deal's home exchange
keeps both opinions hidden until both are in, or until the time to write ends. Then the two parties
see them, have 7 days to talk and to correct, and after that everyone can read them.

Base: `main` at `1d2557f8`, which has G1a, G1b and G1c. The line numbers below are from that commit.
Branch: `feat/m08g-g2-opinions`. Written 2026-12-29 by Claude Opus 5.6.

## 0. Read first, and the rules

- `AGENTS.md`, all of it. The rules this slice touches most:
  - Functions have at most 100 lines. Match arms have about 10. Rust files have at most 800 lines.
    Section 7.4 lists the files that are close to a limit.
  - Imports: types by `use`, functions through their parent module.
  - Comments say why. They never name a plan, a slice, an `RP-` id, a question, a review finding or
    a size rule. Run `python3 .github/scripts/check-planning-refs.py`.
  - No fixed port number in any test.
  - The ratchet, demo, living-docs and deferred-backlog rules.
- [session-strategy.md](../../session-strategy.md), [task.md](task.md),
  [ADR-0032](../../../decisions/0032-disclosure-of-deal-evidence.md).
- **The RP doc**: [roym-reputation/change.md](../../changes/roym-reputation/change.md). Read
  "Records", "The local side" and "Opinions (G2)" completely. This plan does not repeat every rule
  of them.
- **The VX doc**: [roym-value-exchange/change.md](../../changes/roym-value-exchange/change.md).
  **The EX doc**: [roym-extensions/change.md](../../changes/roym-extensions/change.md), row EX-9.
  **The ML doc**: [roym-multilingual/change.md](../../changes/roym-multilingual/change.md), row
  ML-26.
- The developer guide, [the evidence methods](../../../developer-guide.md#L2027).

`task.md` names exactly these four change docs for G2. There is no other.

### Terms used in this plan

| Term | Meaning |
| --- | --- |
| **Home exchange** | The exchange a deal belongs to: `terms.home_exchange`, the routing id of an `exchange` service. |
| **Opinion** | A signed text and a rating (`0`, `1`, `2` or none) by one party (the *author*) about the other (the *subject*). |
| **Sealed** | The home exchange holds the opinion and shows it to nobody. |
| **Reveal** | The moment from which each party can read the other's opinion. The public cannot yet. |
| **Resolution window** | The time after the reveal, at least 7 days, in which an author can correct or withdraw. |
| **Published** | Anyone can read the opinion. It can no longer be changed. |
| **Writer** | The quote author. Only the writer signs *snapshots*. |
| **Snapshot** | The writer's signed report of every commitment's state. It is *final* when every commitment has ended. |
| **Final proof** | A signed record in which a party shows the final snapshot to the home exchange. It ends that party's own time to write. |
| **The cap** | 365 days after the earlier of two times: when the exchange first saw the deal, and when the deal formed. |
| **Deal key** | SHA-256 of the agreement id and both DIDs ([records.rs:89](../../../../crates/roym_core/src/reputation/records.rs#L89)). All state of one deal hangs on it. |
| **Drive** | The work that a service does when the node wakes it: `exchange` every 60 s, `transaction` every 30 s. |
| **Sibling** | Another service of the same Roym installation. A sibling call never leaves the node. |

## 1. What G2 does, in one paragraph

G1a wrote the time rules as pure functions
([windows.rs](../../../../crates/roym_core/src/reputation/windows.rs)). G1b built the store, the
receipts and the send queue. G1c built the screens. G2 adds the opinion to all three. `roym_core`
gets three new record types and their checks. The home exchange gets three wire methods:
`exchange.write-opinion`, `exchange.report-final` and `exchange.opinion-state`. It keeps the times
of each deal, and computes from them who may read what. The party's own node signs opinions, sends
them with the G1b queue, asks the home exchange on a slow schedule whether the other party wrote,
and sends a final proof when it did. The Hub gets an opinion part in the deal panel, and shows
published opinions in the list of records about a person.

## How this is shown to an end user

- After a deal, open it in **Messages** and press **Write an opinion**. Choose bad, fair, good or no
  rating, and write some words. A line says who will be able to read it, and when.
- The screen says that your opinion is kept closed. The other person can see that you wrote, but not
  what.
- When the other person has written too, or their time is over, you both see both opinions.
- Now you have at least 7 days. You can make your rating better, change your words, take your
  opinion back, or answer the opinion about you. You cannot make your rating worse.
- After that, everyone can read both opinions. If you changed yours, people also see the first one.
- If the other person wrote and you did not, the deal says so, and says until which date you can
  write.

For a developer:

- `cargo nextest run -p syneroym-roym-exchange opinion` runs each window to its exact second, with
  the time given by the test.
- `cargo nextest run -p syneroym-substrate --test roym_opinions_e2e` shows two real nodes. In one
  deal both write and the seal opens. In a second deal only the provider writes, and the other node
  sends its final proof with no button. The test opens that deal once, so that it does not wait a
  day for the first question.
- `mise run demo` shows story 96: both people write, both opinions open, and one rating goes up. The
  last step, publication, needs 7 real days. No demo can show it, and the tests of the first bullet
  do.

## 2. Points for the owner

### 2.1 Questions

All eight are answered. On 2026-12-29 the owner accepted the recommendations of Q2 to Q8, and chose
two pull requests in Q1. The rest of this plan follows these answers.

**Q1. How many pull requests?** G2 is the largest slice of M08G.

- (a) One PR.
- (b) Two: the node, then the Hub.
- **(c) Three (recommended):** PR 1 is `roym_core` and the home exchange. PR 2 is the party's own
  node. PR 3 is the Hub, the story and the close-out. Each one builds, passes all gates and leaves
  nothing half visible, because no screen calls a new method before PR 3. G1b and G1c each had two
  PRs, and review still needed two rounds. PR 469 is then the first of three.

**Decided 2026-12-29, owner:** (b). PR 1 is all the node work, S1 to S14. PR 2 is the Hub, the
story and the close-out, S15 to S20. One PR would mix the sealing and backup rules with screen code,
in the largest slice of M08G. PR 469 is the first of the two.

**Q2. The size limit of `transaction`.** The limit is 3 850 000 bytes, and 57 471 bytes are left
([G1c plan, 7.4](slice-g1c-implementation-plan.md#74-size)). G2 must sign opinions, withdrawals,
responses and final proofs there, because only `transaction` holds the deal records.

- (a) Keep 3 850 000. Stop when it is passed.
- **(b) Set 3 900 000 now (recommended).** The estimate for G2 is 35 to 70 KB with Q3 (b). That can
  pass the old limit. G3 also adds to `transaction`, so tell the owner how many bytes are left at
  the end of the node work.
- (c) Move the outcome code to a new service. This is a large change, and a new service costs about
  as much again in shared code.

**Decided 2026-12-29, owner:** (b), 3 900 000 bytes.

**Q3. Which service asks the home exchange for the state?** The RP doc lets `transaction` sign the
request and `exchange` send it. But the request must name its `caller`, the routing id of the
service that sends it. That is the `exchange` service, and only it knows its own id
([admit.rs:97](../../../../crates/roym_core/src/admit.rs#L97)).

- (a) As the RP doc says. `transaction` first asks `exchange` for its id, then signs, then calls
  `exchange` again.
- **(b) `exchange` signs and sends the request, and keeps the schedule (recommended).** `exchange`
  already holds a signing certificate on every node that is set up. It has 412 KB of room and the
  queue with retries. `transaction` only says which deals ended, and signs the final proof when
  `exchange` says that one is needed. The wire format does not change. The local methods do:
  `transaction.opinion-state` is not built, and the input of `exchange.read-opinion-state` changes
  (D-G2-13).

**Decided 2026-12-29, owner:** (b). `exchange` signs and sends.

**Q4. What may an answer to an opinion hold?** The `response` record has room for up to 16 deal
records and 8 EEP records.

- (a) The same as an answer to an evidence record.
- **(b) Text only (recommended).** An opinion is a judgement, not a claim about a commitment. Facts
  belong in an evidence record, which a person can publish beside the opinion. Text only also needs
  no new proof checks, shows nothing more of the deal, and is small. An exchange refuses records
  with `record-not-allowed`. It can be opened later without a format change.
- (c) No answer to opinions in v1. RP-37 asks for one, so this would be a cut.

**Decided 2026-12-29, owner:** (b), text only.

**Q5. Which version is "the first version" beside a revised opinion?** The state table says that a
sealed opinion can be replaced with no rating rule, because nobody has read it. RP-19 says that the
first version is published beside the current one.

- (a) The very first text, also when it was replaced while sealed.
- **(b) The version that stood at the reveal (recommended).** It is the first version that the other
  party read. The label "revised during resolution" is then exactly true. With (a), a typing mistake
  that was fixed before anyone read it becomes public for years, and the free replacement in the
  state table is useless.

**Decided 2026-12-29, owner:** (b), the version that stood when both parties could first read it.

**Q6. May a removed signer still send a final proof?** The owner of an exchange can remove a signer.
RP-40 says that every later write of that signer is refused.

- (a) No, refuse it too. Then the other party's sealed opinion waits up to a year, because the
  removed person's time to write never ends early.
- **(b) Accept only `exchange.report-final` from a removed signer (recommended).** It stores two
  times and shows nothing, so it cannot be used to publish. It helps only the honest other party.

**Decided 2026-12-29, owner:** (b). D-G2-8 has the certificate check of `report-final`. D-G2-7 says
what happens to a sealed opinion when the owner removes its author.

**Q7. What happens when an author withdraws a sealed opinion?** The state table says: removed,
nothing published. It does not say what the other party sees, or whether the seal opens.

- (a) As if the author never wrote. Then the author could withdraw, wait, and learn from the state
  whether the other wrote. The author's time to write would also have to stay open, although a new
  opinion is refused.
- **(b) The author's part is done (recommended).** It counts as "wrote" for the reveal. The other
  party's opinion opens when it arrives, or at once if it is there. The other party is told "They
  took their opinion back before anyone read it", and never the text. The public sees nothing about
  it.

**Decided 2026-12-29, owner:** (b). It counts as written.

**Q8. An opinion about a deal with no home exchange.** RP-21 says that the author keeps it and can
show it on request. The showing is a contact answer, which is G3.

- **(a) G2 signs it, keeps it, and shows it only to its author. G3 shows it to a contact
  (recommended).** The Hub says so in one line. The author can replace or delete it, because nobody
  else has it.
- (b) Build nothing for such deals until G3.

**Decided 2026-12-29, owner:** (a). G2 keeps it, and G3 shows it to contacts.

### 2.2 Points found while reading

1. **`transaction` cannot ask for the state alone.** See Q3.
2. **No handler can be told the time.** `clock::now_secs()` cannot be set by a test
   ([clock.rs](../../../../crates/roym_core/src/clock.rs)), and `store::commit` reads it itself
   ([store.rs:315](../../../../crates/roym_exchange/src/app/evidence/store.rs#L315)). RP-17 asks for
   a test at each exact end. So each new handler has an inner function that takes `now`, and
   `commit` takes `now` too (D-G2-4).
3. **Two sentences of the RP doc disagree about the times.** "Records" says that `seen_at` is never
   removed by retention. RP-46 says that the times go with the agreement's other records. D-G2-7
   gives one rule that keeps what both want.
4. **Three places refuse `target: opinion` today:** `open_response`
   ([response.rs:35](../../../../crates/roym_core/src/reputation/check/response.rs#L35)),
   `open_withdrawal`
   ([closing.rs:27](../../../../crates/roym_core/src/reputation/check/closing.rs#L27)) and
   `withdraw`/`respond` in `transaction`
   ([outcome_ops.rs:132](../../../../crates/roym_transaction/src/app/outcome_ops.rs#L132)). All of
   them must change, and each in the step that needs it.
5. **`load_deal` refuses a deal with no home exchange** (`no-home-exchange`,
   [collect.rs:41](../../../../crates/roym_transaction/src/app/outcome_ops/collect.rs#L41)). A kept
   opinion needs the deal without it.
6. **RP-46 is missing in the G2 line of the RP doc's task list.** `task.md` names it. Fix the line
   at close-out.
7. **Existing evidence has no times row.** The product is not released, so there is no migration. An
   old test node must be set up again. The PR text says so.
8. **No doc gives words for the ratings.** The docs say only `0`, `1`, `2` or none, and that a
   higher one is better. The Hub shows "Bad", "Fair", "Good" and "No rating". The number is what is
   signed, so the words can change later.
9. **Two opinions with no final proof stay closed to the public for up to a year.** The resolution
   window then ends at the cap plus 7 days. This is the design (RP-20). So from the reveal on the
   Hub shows the date of publication, and says "at the latest" while a final proof can still make
   it earlier (D-G2-9).

### 2.3 Deviations the implementer writes

Write each one in the `## Deviations` section of the **RP doc**. All of them are about its design.

- The request is signed by `exchange`; `transaction.opinion-state` does not exist; the new local
  methods (Q3).
- An answer to an opinion is text only (Q4).
- "First version" means the version at the reveal (Q5).
- A removed signer can send a final proof (Q6), and a withdrawn sealed opinion counts as written
  (Q7). A sealed opinion that the owner of the exchange removed counts as written too, and shows no
  marker (D-G2-7).
- When the times of a deal are removed (D-G2-7).
- `evidence_members_only` also applies to opinions (D-G2-6).
- `exchange.evidence` has one more cursor and one more total (D-G2-10).
- The new size limit of `transaction`, 3 900 000 bytes (Q2).

## 3. What G2 meets

### 3.1 Criteria, per change doc

Write the test names into the Test cell of the doc that defines the row, and only there.

| Doc | Rows | What G2 adds |
| --- | --- | --- |
| RP doc | RP-15, RP-43 | the record, its checks and limits |
| RP doc | RP-16 | the step record |
| RP doc | RP-17, RP-18, RP-19, RP-20 | the windows, the seal, the reveal, revision, labels |
| RP doc | RP-21 | kept opinions. The part "can show it on request" is finished by G3. |
| RP doc | RP-22 | no method hides an opinion |
| RP doc | RP-35 | both opinions paired at the home exchange |
| RP doc | RP-7 | the membership pairs of each opinion author, and the reader's label on each opinion |
| RP doc | RP-37, RP-38, RP-39 | the answer, the public read, the counterparty sets |
| RP doc | RP-46 | the final proof and the schedule |
| RP doc | RP-9, RP-10, RP-40, RP-41, RP-42, RP-44 | only the parts that say "Opinions: not built yet" |
| VX doc | VX-37, VX-39, VX-40, VX-42, VX-43, VX-44, VX-52 | the opinion parts. Point to the RP rows. |
| VX doc | VX-53 | "publishes no opinions" is met. "Can show it on request" is G3, so the row stays open. |
| VX doc | VX-41 | not met. G4 builds the view. |
| EX doc | EX-9 | met |
| ML doc | ML-26 | the opinion hook point |

### 3.2 Schema and record versions

- Three rows in `RECORD_TYPES` ([record.rs:19](../../../../crates/roym_core/src/record.rs#L19)), all
  version 1: `opinion`, `final-proof`, `opinion-state-request`.
- `SCHEMA_VERSION` of `exchange` and of `transaction` both go from 14 to 15. The row forms change,
  and an old bundle must be refused, not read wrongly. There is no migration.
- `response` and `withdrawal` stay at version 1. Their `target` already has the value `opinion`.

## 4. Behaviour-change audit

Everything that is not in this table stays the same. PR 1 is the node, and PR 2 is the Hub (Q1).

| # | PR | What changes | Who notices |
| --- | --- | --- | --- |
| B1 | 1 | New wire method `exchange.write-opinion { envelope }`, `VerifiedOnly`, answers `{ receipt }` | other nodes |
| B2 | 1 | New wire method `exchange.report-final { envelope }`, `VerifiedOnly`, answers `{ receipt }` | other nodes |
| B3 | 1 | New wire method `exchange.opinion-state { request }`, `VerifiedOnly`. From the reveal on it also carries the membership pairs of the two authors. | other nodes |
| B4 | 1 | `exchange.respond` and `exchange.withdraw` accept `target: opinion`. Until now: `record-not-allowed`. | other nodes |
| B5 | 1 | `exchange.evidence` takes `opinions_cursor`, and answers `opinions`, `opinion_totals` and `next_opinions_cursor`. `memberships` also lists the authors of opinions. A person whose pairs are over 96 KiB is in `memberships_left_out` and has none, also a publisher of evidence. An older reader ignores the new fields. | other nodes, `exchange.read-evidence` |
| B6 | 1 | `exchange.counterparty-sets` also counts the parties of published opinions | other nodes |
| B7 | 1 | `exchange.publish-evidence`, `.respond` and `.withdraw` also write the times row. Their answers do not change. | nobody |
| B8 | 1 | The daily limit of 20 records per signer and 2 000 per exchange now also counts opinions. The numbers stay. | writers |
| B9 | 1 | `exchange.remove-signer` also clears opinions and answers to opinions. Retention also removes published opinions and old times. | the owner of an exchange |
| B10 | 1 | `exchange.export-evidence` and `.import-evidence` carry two new sections. The archive format of `roymctl roym backup` does not change ([backup.rs:255](../../../../apps/roymctl/src/commands/roym/backup.rs#L255)). | the owner of an exchange |
| B11 | 1 | `exchange.send-reputation` accepts `opinion` and `final-proof` | `transaction` |
| B12 | 1 | New local owner methods `exchange.read-opinion-state` and `exchange.deal-watches`; new sibling-only method `exchange.watch-deals` | the Hub, `transaction` |
| B13 | 1 | `exchange.read-evidence` takes `opinions_cursor`, and also answers checked opinions, their totals and their next cursor | the Hub |
| B14 | 1 | `exchange.drive` asks state questions with the calls that the sends do not use, within the 2 calls that the queue has today | nobody |
| B15 | 1 | `transaction.write-opinion` and `transaction.delete-opinion` are new. `transaction.respond` and `.withdraw` accept `target: opinion`. | the Hub |
| B16 | 1 | `transaction.outcome` also answers for a deal with no home exchange. Until now: `no-home-exchange`. Its `home_exchange` becomes optional, and it gets an `opinion` part. | the Hub |
| B17 | 1 | `transaction.drive` tells `exchange` about ended deals, and signs a final proof when asked. **A node now sends a record that the person did not press a button for.** The Hub says so. | both parties |
| B18 | 2 | The deal panel has an opinion part. It also shows for a deal with no home exchange, which today has only one line of text. | the person |
| B19 | 2 | The list of records about a person also shows opinions | the person |
| B20 | 2 | The publish form says when the owner of the exchange could not be checked. Two Hindi lines are corrected. | the person |
| B21 | 1 | A backup of `exchange` or `transaction` that was made before G2 is refused, because its schema version is 14. `exchange.import-evidence` answers `bundle-version`. The other two imports answer a message that names both versions. The PR text says so. | the owner of a node |

What stays: the wire form of `evidence`, `response`, `withdrawal` and `exchange-receipt`; the first
answer to a new record (`retry-later`, `receipt-pending`); the `600` calls an hour for one caller,
which also counts the three new methods; the wake times of both drives; and
`transaction.publish-outcome`.

Callers that were checked for each changed method: the Hub, `roymctl`, the sibling services, other
nodes, the parity scenarios 347 to 351, the shape files, `roym_evidence_e2e.rs` and story 96.

## 5. Decisions this plan makes

**D-G2-1. The checks of the deal are shared, not copied.** `check_deal`
([check.rs:85](../../../../crates/roym_core/src/reputation/check.rs#L85)) becomes a thin function
over a new inner one that takes the presentation, the agreement, the exchange and the two people.
The rule `snapshot-missing` stays only in the evidence path, because an opinion can come without a
snapshot (RP-43). New sibling files:

- `check/opinion.rs`: `open_opinion`, `check_opinion`, and `check_revision(previous, new)` for the
  rating rule.
- `check/final_proof.rs`: `open_final_proof`, `check_final_proof`, and `check_state_request`.

An opinion's presentation holds only the two halves and the snapshot. Any settlement record, failure
or step in it is `record-not-allowed`. A step has its own field, `step`. It is checked by adding it
to a copy of the presentation and running the normal check, which already ties a step to its deal.
Its hidden `data` stays hidden.

**D-G2-2. Opinions have their own list collection.** `exchange` gets `opinions`, beside `evidence`.
No query on the public evidence rows can then find a sealed opinion by mistake. The other
collections are shared: `evidence_keys`, `evidence_records` (the signed texts) and
`evidence_replaced`. `DealRecord`
([rows.rs:48](../../../../crates/roym_exchange/src/app/evidence/rows.rs#L48)) gets a `target`. For
an opinion its `key()` is `{deal}:opinion:{publisher}`. So the removal of an evidence record never
removes the opinion of the same deal.

The word `opinion` must be before the publisher, not after it. The export walks the key rows in the
order of their ids, and goes on after the last key of a part
([backup.rs:112](../../../../crates/roym_exchange/src/app/evidence/backup.rs#L112)). So the rows of
one key must be next to each other, and never between the rows of another key. Every publisher is a
DID that starts with `did:`, so all opinion keys of a deal sort after all its evidence keys. With
`:opinion` at the end, the two kinds would mix, and an export of more than one part could lose an
opinion with no error.

The export and the import get a section for `opinions`. `key_rows` and `parse_part` read and check
the list row in the collection of its key: `opinions` for an opinion key, and `evidence` for the
others.

`Kind::Evidence` is renamed to `Kind::Record`, because it now means "the record itself". `claim` is
used as it is. `commit`, `repair` and `receipts` need the changes of D-G2-21 and D-G2-8.

**D-G2-3. One row holds the times of a deal.** Collection `deal_times`, row id = deal key.

| Field | Set by |
| --- | --- |
| `agreement`, `quote_author_did`, `counterparty_did` | the first accepted write |
| `quote_author_key`, `counterparty_key` | the same. Each is the `agreement_key` that this party's request carries. Both have an index. |
| `seen_at_secs`, `formed_at_secs` | the first accepted write, and never again |
| `remove_after_secs` | the cap plus 7 days, set with the two times above. The removal pass can move it later (D-G2-7). It has an index. |
| `quote_author_final_at_secs`, `counterparty_final_at_secs` | the first complete final snapshot from that party. For the quote author, from anyone. |
| `final_signed_at_secs` | the smallest signing time of the final snapshots seen |
| `quote_author_wrote_at_secs`, `counterparty_wrote_at_secs` | the first write of any kind by that party, not a final proof |
| `quote_author_final_proof`, `counterparty_final_proof` | the first final proof of that party: `record_id`, `received_at_secs` and the signed `receipt`, empty until the drive signed it (D-G2-8) |
| `quote_author_unsigned`, `counterparty_unsigned` | 1 while that receipt is empty. Both have an index. |

The time of an opinion is **not** here. It is read from the opinion's own row, so it is stored in
one place only. An opinion that was withdrawn while sealed keeps its list row, with no text and no
publication time, so its time still counts. So does a sealed opinion that the owner of the exchange
removed (D-G2-7). A function `times::load` builds the `DealTimes` of G1a from this row and the two
opinion rows, also the rows marked `removed`. The rules of `windows.rs` are not written a second
time.

**D-G2-4. The order of a write, and what a crash leaves.** `write_opinion` runs in this order:

1. open, signer not removed, `repair`, the no-op for the same envelope;
2. all checks, the window, the standing, the limits;
3. the times row;
4. `commit` (text, claim, list row, key);
5. `settle`: compute the publication time and store it on both opinion rows of the deal;
6. the answer.

**Every write that can change the times row calls `settle`:** `write-opinion`, `report-final`,
`publish-evidence`, `respond` and `withdraw`. A final proof, or a final snapshot in an evidence
record, sets `final_at`, and that makes the resolution window end earlier. Without `settle` the
stored time would stay at the cap, and the opinions would stay closed to the public for up to a
year. `settle` writes on every opinion row of the deal, also one that shows only the "removed"
marker. It skips a row that was taken away while sealed (D-G2-7).

`settle` also runs on the no-op path of all five writes. A sender always sends the same envelope at
least twice, because the first answer is `receipt-pending`. So a crash between 4 and 5 is healed by
the next send. When both opinions arrive at the same moment, each `settle` runs after its own row is written,
so the later one sees both. All steps take one `now`, read once by the handler.

**D-G2-5. The state is computed; one time is stored for the public queries.** `publish_at_secs` on
an opinion row is the result of `resolution_end()`
([windows.rs:71](../../../../crates/roym_core/src/reputation/windows.rs#L71)). Counts, pages and
sets match `publish_at_secs <= now` in the database. Counts and sets also match `removed = 0`. Pages
do not. So a published opinion that the owner removed keeps its place on the page, with the marker
and no text, and counts in nothing, as a removed evidence record does (RP-40,
[read.rs:183](../../../../crates/roym_exchange/src/app/evidence/read.rs#L183)). A row with no value
never matches. No timer is needed. Later writes can only move this time earlier, and never into the past,
because every new time that enters the formula is "now". A property test checks this over random
orders of writes.

There are two locks for the records. Before the public read puts an opinion into an answer, it also
computes the state from the times row, and leaves the opinion out when the state is not
`published`. A wrong stored value then hides an opinion. It never shows its text or its rating.

The counts have only one lock. `opinion_totals` and `counterparty-sets` are database counts over the
stored `publish_at_secs`. A stored value that is too early would count a sealed opinion, with its
rating. So they depend on `settle` being right, and T4, T7 and T12 check it. The public read has an
inner function that takes `now`, as the new handlers do (2.2, point 2), so that a test can read at a
given time.

**D-G2-6. The checks of `write-opinion`, in order.** The codes that exist are reused.

| Check | Code |
| --- | --- |
| the envelope, its form, the text of at most 2 000 bytes, the rating | `record-refused` |
| the signer is not removed | `signer-removed` |
| the proof, the exchange, the parties, a publication here | the codes of `publish-evidence` |
| the contents | `record-not-allowed` |
| removed by retention before | `already-removed` |
| the author withdrew | `withdrawn` |
| a second write must name the stored id | `not-latest`, `superseded` |
| the opinion is published | `opinion-published` |
| the first opinion is inside the window, with the extra rule of `first_opinion_in_time` | `window-closed` |
| after the reveal, the rating rule | `rating-lowered` |
| members only, the full store, the day | `members-only`, `store-full`, `rate-limited` |

The writing window counts for the first opinion only. After it, a replacement is allowed while the
opinion is sealed, and a revision until publication. The rating is compared with the version that
stands now, so a rating that went up cannot come down again. `rating-lowered` is also the code for
"none" to `0` or `1`, and for a number to "none". `evidence_members_only` applies to opinions as it
does to evidence. It does not apply to a final proof. The store limit is 50 000 opinions, counted
apart from evidence.

**D-G2-7. When times and opinions are removed.**

- A published opinion is removed `retention_secs` after `publish_at_secs`. Its key row stays as the
  marker that refuses a new one, as for evidence. A sealed or revealed opinion is never removed.
- The times row is removed when two things are true: the cap plus 7 days has passed, and no evidence
  row and no opinion row of the deal is left. After that time every window is closed for ever. A new
  upload of the same old deal cannot open one, because the cap counts from `formed_at`, which is in
  the signed halves.
- The row of an opinion that was withdrawn while sealed has no publication time. It is removed when
  the cap plus 7 days has passed. Its key row stays as the marker.
- **A withdrawal of a sealed opinion empties the text and keeps the receipt.** It sets the
  `envelope` of the opinion's text row to empty, and does not delete the row. Anyone can send an old
  envelope again, and the same envelope must still get its receipt
  ([store.rs:203](../../../../crates/roym_exchange/src/app/evidence/store.rs#L203)). With the row
  deleted, the exchange would answer an internal error, and a sender would try for 30 days.
  `kept_text` answers nothing for an empty text. `withdraw` empties it on its no-op path too, so a
  crash is healed. The import takes a text row with an empty envelope under an opinion key, and
  does not check its id or its signer: there is no signed text to check.
- `exchange.remove-signer` deletes the text of every opinion of that signer. What stays depends on
  the state of the opinion at the time of the removal marker, not at the time when the drive gets to
  the row.
  - **Revealed or published:** the row is marked `removed` and keeps its publication time. From that
    time the public page shows the marker "removed by the exchange's owner", with no text and no
    rating (D-G2-5). The other party sees the marker at once.
  - **Sealed:** the row is marked `removed`, and its publication time is cleared. As for a withdrawn
    one (Q7), **it counts as written**. So the other party's opinion opens when it arrives, or at
    once if it is there. It does not wait for the cap for a person who can no longer write. The
    other party is told that the opinion is not there any more (D-G2-9). The public sees nothing
    about it, also no marker. The row is removed as the row of a withdrawn one.
  - Until the drive gets to a row, the public read makes the same test with the signer's marker.
- A row that was **taken away while sealed**, by its author or by the owner, is marked so. It has no
  publication time, and `settle` leaves it as it is. When the cap plus 7 days removes it, its text
  row goes too, and the key row stays with `removed_at_secs`.
- **How the pass finds them.** A times row, and a row that was taken away while sealed, has
  `remove_after_secs`, with an index. It starts as the cap plus 7 days. The pass reads the rows with
  a value up to now. A row that is due and must stay, for example a times row whose deal still has
  an evidence record, gets now plus one day. Without this, rows that must stay would fill every
  batch: the pass of today reads the first rows that match, with no cursor
  ([remove.rs:130](../../../../crates/roym_exchange/src/app/evidence/remove.rs#L130)).
- So the times do go with the other records (RP-46), and `seen_at` is never removed while it can
  still matter.

**D-G2-8. The final proof stores times and a receipt, never the presentation.** Both are in the
times row (D-G2-3). There is no row in `evidence_records`, no key row and no list row. So the
receipt is in the export with the times row, and is removed only with that row. Retention of an
evidence record cannot remove it.

- `report-final` runs publish checks 1 to 6, needs a complete final snapshot
  (`snapshot-incomplete`), and answers `agreement-unknown` when there is no times row. It takes no
  daily count.
- The daily count is where the other writes check that the exchange can sign
  ([limits.rs:54](../../../../crates/roym_exchange/src/app/evidence/limits.rs#L54)). So
  `report-final` calls `require_signing` itself, before it stores. An exchange with no usable
  certificate then stores nothing.
- The first answer is `receipt-pending`. `receipts::sign_pending` also signs the receipts that wait
  in the times rows. It asks for each of the two `unsigned` flags. There is one flag for each
  party, so that signing one receipt cannot clear the flag of a proof that arrives at the same
  moment.
- The `subject_did` of this receipt is the **signer** of the final proof, as for a response.
- A second final proof of the same party gets the receipt of the first one. The sender accepts it,
  as it does for a second withdrawal
  ([reputation_sends.rs:331](../../../../crates/roym_exchange/src/app/drive/reputation_sends.rs#L331)),
  but `already_withdrawn` stays false.
- The receipt cannot be missing while the times row is there. When the row is gone, all windows of
  the deal are closed (D-G2-7), and `agreement-unknown` is the right answer.

**D-G2-9. `exchange.opinion-state`.** The request is an `opinion-state-request` signed by a party.
Checks: the envelope; `exchange` is this exchange; `caller` is the verified caller, or this service
itself for a call inside the node; at most 5 minutes old (`request-expired`). The row is found by
`agreement_key`. The signer must be the party that the key belongs to. The answer:

- `state`: `unknown`, `sealed`, `revealed` or `published`. For `unknown` there is no other field. A
  person who is not a party also gets `unknown`, so the answer does not say that the deal is here.
- `other_wrote`, and from the reveal on `other_withdrew_sealed` and `other_removed_sealed`.
- `window_ends_at_secs`, and `window_set_by`: `final-proof` or `cap`. Also `reveal_at_secs`, when it
  is in the past or can no longer change.
- From the reveal on, always `publish_at_secs`: the latest possible date of publication. With it
  `publish_may_move_earlier`, true while the exchange has no final snapshot from either party.
  Later writes can only move the date earlier (D-G2-5). Before the reveal there is no date.
- `memberships`, only from the reveal on: the pairs of the authors of `mine` and `theirs`, made by
  the helper that the public read uses (D-G2-10).
- `mine` and `theirs`, only from the reveal on. Each is an `OpinionItem`: the current version, the
  first version when it was revised, the response, the withdrawal and the times. For an opinion that
  the owner removed it has `removed_at_secs` and no text. One that was removed while sealed is not
  in the answer.

While sealed, the answer never says that `theirs` is an *opinion*. `other_wrote` is also true for an
evidence record.

One answer is at most `MAX_STATE_ANSWER_BYTES`, 768 KiB, a constant in `roym_core`. It holds at most
four signed versions of 64 KiB each, with their answers, and JSON escaping makes them longer. It
also holds the membership pairs of two authors, at most `MAX_AUTHOR_PAIRS_BYTES` for each (D-G2-10).
The reader on the party's node and the drive use this limit, not the 256 KiB of the other calls of
the drive
([reputation_sends.rs:53](../../../../crates/roym_exchange/src/app/drive/reputation_sends.rs#L53)).
A test at the exchange builds the largest records, and pairs at the limit, and checks that the
answer stays under it.

**D-G2-10. The public read is one method with two lists.** `exchange.evidence` with no cursor
answers the first page of both lists. With `cursor` it answers only evidence, with `opinions_cursor`
only opinions. Opinions may fill at most 384 KiB of the 768 KiB, and evidence fills the rest. One
method keeps G4 simple: a forwarded read is then one call and one permit. `opinion_totals` is
`{ opinions, withdrawn, rated_0, rated_1, rated_2, unrated }`. The totals are in the first page and in
every later one, as today. An opinion withdrawn after the reveal still counts, and also counts in
`withdrawn`.

**Membership labels (RP-7).** The public read adds to `memberships` the pairs of each opinion
author, as it does for a publisher of evidence
([read.rs:112](../../../../crates/roym_exchange/src/app/evidence/read.rs#L112)). It uses the same
`Memberships` helper, so one person is listed once, also with both kinds or on a page with only
opinions. The bytes count in the 768 KiB. For an opinion author they also count in the 384 KiB.
Opinions are filled first, so a person with both kinds counts there. As for evidence, the first
opinion of a page always goes in. A sealed or revealed opinion adds no pairs.

**The limit for one author.** The pairs of one person are at most `MAX_AUTHOR_PAIRS_BYTES`, 96 KiB
of JSON, a constant in `roym_core`. Without it, one pair can be as large as the whole state answer
([exchange.rs:124](../../../../crates/roym_core/src/exchange.rs#L124) allows 16 records of up to 160
KiB). When the pairs of a person are larger, the answer has none of them, and names the person in
`memberships_left_out`. The reader gives that person no label, so the card says that the membership
is unknown, and not "no credential". The `Memberships` helper does this, so it holds in the public
read, for evidence publishers too, and in `opinion-state`. A record or an opinion is never refused
because of its author's pairs.

`limit` applies to each list by itself. One page holds at most `limit` evidence records and at most
`limit` opinions: 20 by default, at most 50 (RP-10). The byte budget can cut a page earlier.

The Hub does not call the wire method. It calls `exchange.read-evidence`, whose input refuses
unknown fields. So that method gets `opinions_cursor` in its input, and `opinions`, `opinion_totals`
and `next_opinions_cursor` in its answer. It passes them to the exchange and back. It refuses a page
with more than 50 opinions (`evidence-answer-too-large`), as it does for evidence. The Hub keeps two
cursors, and a read by `record_ids` sends the cursor of the list that holds the record.

**D-G2-11. The labels are computed by the reader.** The exchange gives the raw times: when the first
version arrived, `final_at` and the signing time of the final snapshot. A pure function in
`windows.rs` gives one of three results: no label, "written before the work ended", or "written N
days after the work ended". The Hub and G4 then cannot disagree. "Revised during resolution" is
shown when a first version is present. An answer shows "written for an earlier version" as it does
for evidence.

**D-G2-12. The text of the version at the reveal is kept.** Today a replacement deletes the old text
at the end of `commit` and in `repair`. For an opinion, the old text stays when it arrived before
the reveal and the new one after it. The row then names it in `first_record_id`. One function
decides, from the stored receive times and the reveal time. Both places call it, so a crash and a
repair give the same result.

**D-G2-13. The local side: a watch at `exchange`** (Q3). New collection `deal_watches`, one row for
each ended deal with a home exchange: the agreement, the home exchange, the next time to ask, the
last answer without texts, and `final_proof_wanted`. The row id is the agreement id. The next time
is `next_ask_at_secs`, with an index. A watch that ended has no value. It has `ended_at_secs`,
with an index, as a send has. So the removal after 30 days can find it.

- `exchange.watch-deals { deals: [{ agreement, home_exchange, formed_at_secs }] }`, sibling only, at
  most 100. It creates missing rows and answers the rows as they are. The same call again changes
  nothing.
- `exchange.deal-watches { agreements }`, owner. It reads the same rows for the Hub, with no network
  call.
- `exchange.read-opinion-state { agreement, home_exchange }`, owner. It signs a request, asks now,
  checks both opinions, labels their authors with the reader's trusted authorities, updates the
  watch if there is one, and answers. When the home exchange is this node, it calls the handler in
  the process, as other reads do
  ([reputation_client.rs:12](../../../../crates/roym_exchange/src/app/reputation_client.rs#L12)).

**Which watches, and how many.** The drive asks due watches with every call of `CALLS_PER_DRIVE`
that the sends did not use, so up to two in a run. It does this in both paths of `drive_until`, also
on a node that runs no exchange
([drive.rs:94](../../../../crates/roym_exchange/src/app/drive.rs#L94)).

**The early call.** The end of a run can have no time for a call, because a call needs 2 100 ms of
the 3 000 ms. So one call can be made at the start of a run. Two things can wait for it: an owed
send, and a watch that is more than a day late. If only one waits, it takes the call. If both wait,
they take it in turn. A value in the node state says which one had it last. At most one watch in a
run uses the early call.

For this, a send is **owed** when a run ends with a due send and no *send* got a call in it. The
call of a watch does not count. Today's code counts every call
([reputation_sends.rs:153](../../../../crates/roym_exchange/src/app/drive/reputation_sends.rs#L153)),
so a watch at the start would stop the send from being marked. Thus late watches cannot stop all
sends, and sends that are due in every run cannot stop all questions.

The oldest due time goes first. A query of the data layer cannot order rows by a field
([data-layer.wit:39](../../../../crates/wit_interfaces/wit/data-layer/data-layer.wit#L39)). So the
drive uses `aggregate`: match `next_ask_at_secs` up to now, group by `agreement` with the `$min` of
`next_ask_at_secs`, sort by it, and limit to the number of calls that are left. Watches do not set
`again` in the answer of the drive. The call uses the answer limit of D-G2-9.

**The limit that is left.** The timer gives 1 440 runs a day, so at most 2 880 questions. One ended
deal that nobody writes about takes about 65 questions until the cap. So about 44 new ended deals a
day fill the schedule, and fewer when sends use the calls or an answer is slow. Above that,
questions are late, but the oldest goes first, so none is left out. A person who opens a deal asks
at once. Write this limit in the developer guide and in the backlog (section 8).

The schedule is the one of the RP doc: first after 0 to 24 hours, then
daily for 14 days, then weekly until the cap. After the own final proof: daily until the own window
ends. The first delay comes from a hash of the agreement id and the owner's DID. The guest has no
random source here, and the two parties get different delays. A failed call moves the next time by
one hour, at most to the next normal time. A watch ends at the end of the own window or at the cap,
and its row is deleted 30 days later.

A watch is not in any backup. After a restore, `transaction` names its open deals again and the rows
come back.

**D-G2-14. The final proof is signed by `transaction`.** A new `OutcomeKind::FinalProof` uses the
`outcomes` collection. Its first state is a new `OutcomeState::Watching`. On each drive:

1. The drive already loads all agreements in `collect_candidates`
   ([drive.rs:204](../../../../crates/roym_transaction/src/app/drive.rs#L204)), but it keeps only
   the conversations of the deals that are not ended. Change it so that it also gives the loaded
   rows to this step. There is no second scan.
2. Each run takes at most 100 ended deals with a home exchange, from a new cursor in `DriveState`,
   as `timed_cursor` does for conversations. The next run takes the next 100. So 1 000 ended deals
   cost one sibling call in a run, and each deal gets its turn every ten runs.
3. For each of them with no `FinalProof` row, create one. Ended means that the final snapshot is
   complete, not only that the state is terminal: a deal that never formed has nothing to report.
4. Send the `Watching` rows of these 100 to `exchange.watch-deals`, in one call.
5. For each answer with `final_proof_wanted`, sign the final proof and queue it with
   `sign_and_queue`. At most 5 in one run.
6. When a watch ended with nothing wanted, close the row, so it is not asked again.

A restore keeps a `Watching` row. It sets a final proof that was on its way back to `Watching`, not
to `send-lost`: no person would sign a new one.

`final_proof_wanted` is true when the home exchange says that the other party wrote and that the own
window is still set by the cap. A read by the Hub also sets it. So a person who opens the deal does
not wait for the daily question.

**D-G2-15. The author's own words stay on the author's node.** The opinion row in `outcomes` keeps
the rating, the text, its language and the step id. The Hub shows them while the opinion is sealed,
and fills the form for a correction from them. They are in the backup of `transaction`: about 2.5 KB
for one opinion. The signed text is not in the backup, for the reason that the module already gives
([backup.rs](../../../../crates/roym_transaction/src/app/outcome_ops/backup.rs)).

A kept opinion (Q8) has the new state `Kept`, `home_exchange` = none, and keeps its signed text on
the node. After a restore the signed text is missing. The Hub then shows the words, and G3 signs
them again before it shows them to a contact. `transaction.delete-opinion` deletes a kept opinion
and refuses every other state (`record-not-allowed`).

**D-G2-16. A withdrawal and an answer wait for the opinion**, as they do for evidence today: a
withdrawal that arrives before its opinion is refused for good. There is one row for each kind. The
new kinds are `Opinion`, `OpinionResponse`, `OpinionWithdrawal` and `FinalProof`. Every place that
lists the kinds changes together: `row_id`, `rows`, the backup check and the Hub's `ROW_TITLES`.

**D-G2-17. The answer to an opinion** is accepted from the reveal on. Before that the exchange
answers `no-such-record`, the same code as for no opinion and for a withdrawn sealed one. A code of
its own would tell the subject that a sealed *opinion* exists. It holds only text (Q4). It carries
no proof of the deal. The stored opinion ties the signer to it: the signer must be its subject, and
the agreement must match.

**D-G2-18. Reading costs.** One opinion version has at most 5 signatures: its own, two halves, the
snapshot and a step. With a first version, an answer and a withdrawal it is 12. Twenty such opinions
are 240, inside the 560 that one read checks
([check.rs:28](../../../../crates/roym_exchange/src/app/reputation_client/read/check.rs#L28)). The
signed records of the membership pairs count too, for the authors of opinions as for the publishers
of evidence: once for each person in a read, with one shared list of the persons already counted.
Evidence is checked first, then opinions. What does not fit shows as "not checked yet", and
`record_ids` reads it, as today. `record_ids` may name both kinds.

**D-G2-19. The Hub.** New files in `ui/src/reputation/`, so that `outcome_panel.ts` (418 lines) does
not grow into one large file:

- `opinion_part.ts`: the part of the deal panel, drawn from the state.
- `opinion_form.ts`: write and revise. The rating is four radio buttons with words. After the
  reveal, only allowed ratings are offered.
- `opinion_card.ts`: one opinion with its author, the label of the author's membership, rating,
  words, labels, first version, answer and withdrawal, or the marker that the owner removed it. It
  is used by the deal panel and by the list, and G3 and G4 use it again.
- `opinion_words.ts`: the words of the states and codes.

`outcome_slot.ts` stays small, because it is in the main script. The forms have the class
`outcome-form`, so a redraw keeps them open (`OPEN_WORK`,
[messages.ts:62](../../../../crates/roym_web/ui/src/screens/messages.ts#L62)). The text goes through
`recordText` with the key `opinion:<record_id>`, which is the translation hook point.

What the texts must say:

- Before the first send: who will read it and when; that both see it when both wrote; the warning
  when the other party runs the exchange, or that this could not be checked.
- That a person should not show the opinion in a chat before it is published. The Hub has no action
  that forwards the other's opinion.
- In the publish form, when the person ticks "I did not receive this" and has written no opinion:
  "You can write your opinion first. The other person can read this list at once, and can then write
  about you." An evidence record is public at once, and an opinion is not.
- When the other party wrote, and the exchange accepted this node's final proof: the sentence of the
  RP doc, with the date. When the other party wrote and no final proof of this node was accepted:
  "<name> wrote about this deal at <exchange>. Your window to write ends on <date>." No final proof
  is sent when the person's window already ends by a final snapshot, so the first sentence would not
  be true then. When fewer than 2 days are left: a warning.
- From the reveal on: the date of publication, with "at the latest" while
  `publish_may_move_earlier` is true.
- When the owner of the exchange removed the other's sealed opinion: "The exchange's owner removed
  their opinion before anyone read it."
- When the first write is no longer possible: the reason. The Hub offers it for 14 days after the
  signing time of the final snapshot, or longer when the other party wrote. `transaction.outcome`
  gives this time.

The closed part of a deal shows one line when a watch says that the other party wrote. The screen
reads `exchange.deal-watches` once for a thread, for all its ended deals. This is a local call.

**D-G2-20. Sealed means sealed everywhere.** A test walks this list with a sealed opinion and finds
nothing: `exchange.evidence` (records, totals, both cursors, memberships),
`exchange.counterparty-sets`, `exchange.info`, `exchange.search`, `exchange.opinion-state` for the
subject, a stranger and a wrong caller, the refusals of `respond` and `withdraw`, and the "removed
by the owner" marker. Known and stated: the subject learns that the author wrote *something*, and
the owner of the exchange can read their own database.

**D-G2-21. How the store takes the target.** The store code is written for the evidence collection
only: `write_row` reads and writes `ROWS` and takes a first row from `Fields::first_row`, `row`
returns an `EvidenceRow`, and `repair` checks a stored record and its answer as evidence
([store.rs:296](../../../../crates/roym_exchange/src/app/evidence/store.rs#L296)). There is one
`commit` and one `repair` for both targets. No second copy.

- The `target` of `DealRecord` chooses the list collection (`ROWS` or `OPINIONS`) and the key form.
- `write_row` and `repair` read a listed row through a small type that has only the columns both
  collections share: `removed`, `record_id`, `response_record_id` and `withdrawal_record_id`. It
  also has `not_received`, empty for an opinion, because `Fields::patch` reads it for an evidence
  record.
  `current_id` moves to it. `store::row` stays for the readers of evidence.
- `Fields` gets the variant `Opinion`. `first_row` answers a JSON value, so `write_row` does not
  need the row type.
- An opinion row uses the same column names for its answer and its withdrawal. So
  `Fields::Response` and `Fields::Withdrawal` patch both collections as they are.
- What a repair builds again, and how it checks a stored text:

| Stored record | Checks in `stored_fields` |
| --- | --- |
| opinion | `open_opinion` and the check of its presentation, then D-G2-12 for `first_record_id` |
| answer to an opinion | `open_response` only. It carries no proof of the deal (D-G2-17). |
| withdrawal of an opinion | `open_withdrawal` |
| the three evidence kinds | as today |

- The other places that read only `evidence` today:

| Place | What it does for opinions |
| --- | --- |
| `stored_evidence` | stays as it is. A new `stored_opinion` serves `respond` and `withdraw`, with D-G2-17. |
| the retention pass | the evidence pass stays. A second pass removes opinions and times (D-G2-7). |
| `clear_signer` | also clears the signer's opinions and their answers to opinions (D-G2-7) |
| `require_room` | evidence stays. Opinions are counted apart, in `OPINIONS` (D-G2-6). |
| the export and the import | a section of their own (D-G2-2) |

`store.rs` has 423 lines. Put the parts that only opinions need in `store/opinion.rs`. If `store.rs`
passes 600 lines, move `repair` and `follow` to `store/repair.rs`.

## 6. Step-by-step changes

Each step builds, and its tests pass. Commit after each one.

### S0. Checks before code

- Read this plan's review and the owner's answers in 2.1.
- Build all WASM components in one folder and write down the sizes. Compare only builds from this
  folder.
- Run `mise run build:roym` before every parity run.

### PR 1: the node (S1 to S14)

No screen calls a new method in this PR. S8 is a checkpoint between its two parts.

#### Part 1: `roym_core` and the home exchange

**S1. Records and pure checks.** `records.rs`: `OpinionPayload`, `FinalProofPayload`,
`OpinionStateRequestPayload`, `agreement_key`, versions. `record.rs`: the types. `check/opinion.rs`,
`check/final_proof.rs`, the shared inner function of `check_deal`, `open_response` and
`open_withdrawal` with `target`. `error.rs`: `rating-lowered`, `request-expired`. `windows.rs`:
`OpinionState`, the state function and the label function. `testing/deal/reputation.rs`: builders
for the new records. Tests T1 to T4.

**S2. Method types.** New file `crates/roym_core/src/method/exchange/opinions.rs`: `OpinionItem`
(with `removed_at_secs`, D-G2-9), `OpinionTotals`, `OpinionStateInput`, `OpinionStateOutput`.
`EvidenceInput` and `EvidenceOutput` get the new fields with `serde(default)`. `ReadEvidenceInput`
gets `opinions_cursor`, and `ReadEvidenceOutput` gets `opinions`, `opinion_totals` and
`next_opinions_cursor` (D-G2-10). `opinions.rs` also has the type of one checked opinion, with
`membership`, and `MAX_STATE_ANSWER_BYTES`. `OpinionStateOutput` has `memberships`. It and
`EvidenceOutput` get `memberships_left_out`, with `MAX_AUTHOR_PAIRS_BYTES` beside them (D-G2-10).

**S3. Rows and times.** `evidence/rows.rs`: `target`, `Kind::Record`, `OPINIONS`, `DEAL_TIMES`. New
`evidence/opinion_rows.rs` and `evidence/times.rs`. The three existing writes call `times::note`.
`commit` takes `now`. `SCHEMA_VERSION` 15. All G1b tests still pass with no change in what they
expect.

**S4. Writing.** New `evidence/write_opinion.rs`, with D-G2-4 to D-G2-6 and D-G2-12. `store.rs` and
`store/opinion.rs`: D-G2-21, and the rule for the kept text. The three existing writes call `settle`
after `times::note`, also on their no-op paths (D-G2-4). The public read gets its inner function
that takes `now`. The table in `api.rs`, `WIRE_REACHABLE`. Tests T5 to T8, but not the `withdrawn`
case of T5 (S6), its `already-removed` case, and the cases of T7 that need a final proof or the
public read (S7).

**S5. Final proof and state.** New `evidence/report_final.rs` and `evidence/opinion_state.rs`.
`receipts.rs` also signs the receipts in the times rows (D-G2-8). Tests T9, T10.

**S6. Answer and withdrawal.** `respond.rs` and `withdraw.rs` go by `target`. Keep the evidence path
as it is, and put the opinion path in its own function. A withdrawal of a sealed opinion empties its
text (D-G2-7). Test T11, and the `withdrawn` case of T5.

**S7. Public read, sets, removal, retention, backup.** `read.rs`, `sets.rs`, `limits.rs`,
`remove.rs`, `retention.rs`, `backup.rs` (401 lines: put the new sections in `backup/times.rs`). The
new sections are `deal_times` and `opinions` (D-G2-2). `read.rs` adds the pairs of opinion authors,
with the limit for one author (D-G2-10), and `opinion_state.rs` adds them to its answer. The
retention pass uses `remove_after_secs` (D-G2-7). The export writes the times first, then the keys.
If an import stops in the middle, an opinion without times is hidden, not shown. Tests T12 to T15,
and the cases of T5 and T7 that S4 left.

**S8. Checkpoint: parity and shapes for part 1**, the developer guide for the wire methods,
the architecture text for the exchange, the RP rows that are fully met. Then `mise run verify`.

#### Part 2: the party's own node

**S9. Sending.** `reputation_client/sends.rs`: `SendKind::Opinion` and `SendKind::FinalProof` in
`method()` and `open()`. The `subject_did` that `open()` expects for a final proof is its signer.
`drive/reputation_sends.rs`: `write_here`, and `checked_receipt` accepts the earlier receipt for a
second final proof and leaves `already_withdrawn` false (D-G2-8). Test T16.

**S10. State and watch.** New `reputation_client/opinion_state.rs`, `reputation_client/watches.rs`,
`drive/watches.rs`. The early call and the rule for an owed send are in `drive.rs` and
`drive/reputation_sends.rs` (D-G2-13). The rows in `api.rs`, and the two owner methods in the router
([router.rs:102](../../../../crates/roym_core/src/router.rs#L102)). Tests T17, T18.

**S11. Reading opinions.** `reputation_client/read/check.rs` is 285 lines: put the opinion part in
`read/opinions.rs`. It also checks that a revised rating is not lower than the first one. `page_of`
in `read.rs` passes `opinions_cursor` to the exchange, gives the totals and the next cursor back,
and checks the size of the opinion page (D-G2-10). Each checked opinion gets the label of its
author, and the records of the pairs count in the 560 (D-G2-18). A person in `memberships_left_out`
gets no label. Test T19.

**S12. Writing in `transaction`.** New `outcome_ops/opinion.rs` and `outcome_ops/final_proof.rs`.
`state.rs` (327 lines): the new kinds and states. `collect.rs`: `load_deal` gives an optional home
exchange, and the evidence path refuses a missing one with the same code as today. `status.rs`: the
opinion part. `backup.rs`. `api.rs`. `app.rs` has 745 lines: add nothing there but the version.
**Measure the WASM after this step.** Tests T20 to T22.

**S13. The drive of `transaction`** with D-G2-14. Put it in `outcome_ops/final_proof.rs`. In
`drive.rs`: `collect_candidates` gives its loaded agreements to it, and `DriveState` gets the new
cursor. Test T23.

**S14. Two real nodes.** New `crates/substrate/tests/roym_opinions_e2e.rs`. Move the shared helpers
of `roym_evidence_e2e.rs` to `tests/common`, do not copy them. Test T24. Then parity, shapes, docs,
`mise run verify`. Tell the owner the sizes.

### PR 2: the Hub, the story and the close-out (S15 to S20)

**S15. Words and card.** `opinion_words.ts`, `opinion_card.ts` with the membership label, the types,
English and Hindi texts, the hook-point test. Test T25.

**S16. The deal panel.** `opinion_part.ts`, `opinion_form.ts`, `outcome_slot.ts`,
`agreement_panel.ts`, the line on a closed deal. Tests T26, T27.

**S17. The list** `evidence_list.ts` shows both kinds, and "low ratings first" beside "disputed
first". It keeps one cursor for each list (D-G2-10). Test T28.

**S18. Two gaps from G1c.** The publish form uses the "could not be checked" line of
`home_notice.ts`. The Hindi lines `record-removed` and `record-failed-check` agree with a feminine
noun.

**S19. Measure the Hub main script.** See 7.4.

**S20. Story 96**, below. Then sections 8 and 9, and `mise run verify` without `--skip`.

**The story.** Extend `crates/substrate/tests/e2e/demo/96-roym-evidence.spec.ts`. After the last
step of today, on the same deal:

1. Alice writes an opinion with the rating "fair", and Bob writes one with "good", before anyone
   waits. So both wait at the same time.
2. Alice sees "kept closed" while her opinion is alone, if the timers allow it. This check must not
   be able to fail when Bob's arrives first.
3. Both open. Alice reads Bob's words, and Bob reads Alice's.
4. Alice raises her rating to "good". Bob sees the new version, the first one and the label.

Each send waits for two timers, about 1 to 2 minutes. This adds two waits. The test has 900 s today,
and all stories together 1 800 s. Run it five times and write the times into the PR. Raise the
test's own limit only as far as the measured time needs. If all stories need more than 1 500 s, ask
the owner before you raise the total.

## 7. Tests and checks

### 7.1 Tests

For each rule, remove the rule once and see the test fail. The reviews of G1b and G1c found several
tests that passed without their rule.

| # | Where | What it shows |
| --- | --- | --- |
| T1 | `roym_core` `reputation/tests/opinion.rs` | the form, the text limit in bytes, ratings 0, 1, 2, none and 3; the allowed records; a step of another deal; a step with shown `data` |
| T2 | same | the rating rule as a full table of old and new values |
| T3 | `reputation/tests/windows.rs` | each end at one second before, at, and after; the state function; the three labels |
| T4 | same | the property of D-G2-5: over random orders of writes, the publication time never moves later and never into the past |
| T5 | `roym_exchange` `evidence/tests/opinions/write.rs` | every code of D-G2-6, in that order; the same envelope uses no daily count |
| T6 | `opinions/windows.rs` | RP-17 with given times: a deal first uploaded after years; a first opinion 15 days after the final snapshot, with and without a write of the other party |
| T7 | `opinions/reveal.rs` | both write; one writes and the other's window ends; only one party ever sends a final proof; two new keys with the same agreement id open no seal. Both write with no final snapshot, then one final proof arrives: a read with `exchange.evidence` at a given time shows both opinions 7 days after `final_at`, not one second before. |
| T8 | `opinions/crash.rs` | stop after each store call of a write, send again, and get the same rows as without the stop; the kept first version too |
| T9 | `evidence/tests/report_final.rs` | an unknown agreement stores nothing; no presentation is stored; the second one gets the first receipt; an exchange with no usable certificate stores nothing; a removed signer is accepted; a proof from the counterparty also starts the 14 days of the quote author, and a proof from the quote author does not start those of the counterparty |
| T10 | `evidence/tests/opinion_state.rs` | a wrong caller, a wrong exchange, 5 minutes and one second, a stranger, each state |
| T11 | `opinions/closing.rs` | an answer before and after the reveal, with records; a withdrawal in each state; every new opinion after it is refused. After a withdrawal of a sealed opinion, the same opinion envelope sent again gets the first receipt, and no text is stored. The same after a crash between the withdrawal and the emptying. |
| T12 | `opinions/sealed.rs` | the walk of D-G2-20. Also, for the records of `exchange.evidence` only, with a wrong `publish_at_secs` in the row (D-G2-5). |
| T13 | `opinions/read.rs` | two cursors, the byte budget with the largest records, totals, the first version; an opinion author with a credential and no evidence record has pairs on the page; pairs over `MAX_AUTHOR_PAIRS_BYTES` are left out and the person is named, and the opinion is still on the page |
| T14 | `opinions/remove.rs` | removal and retention; an evidence record that expires does not touch a sealed opinion or its times; a removed signer's sealed opinion counts as written, the other party's opinion opens, `opinion-state` says `other_removed_sealed`, and the public sees nothing about it, also before the drive got to the row. More times rows that must stay than one batch, with one row behind them that can go: it goes in a later run. A removed signer's published opinion stays on the page with the marker, with no text and no rating, and is in no total and no counterparty set. One removed after the reveal shows the marker from its publication time. |
| T15 | `evidence/tests/backup.rs` | export and import with a sealed, a revealed, a withdrawn (also while sealed, with its empty text row) and a published opinion; an import that stops in the middle. An export of more than one part, where the part ends between the evidence record and the opinion of one publisher: the rows before the export and after the import are counted and equal. Export, import, send the same final proof again, and get its receipt. |
| T16 | `drive/reputation_sends/tests.rs` | both new kinds are sent; the receipt of a final proof names the signer; the receipt of a second final proof is accepted, and `already_withdrawn` stays false |
| T17 | `reputation_client/opinion_state/tests.rs` | a changed exchange: an opinion of another deal, a wrong author, a lower rating than the first one, an answer over `MAX_STATE_ANSWER_BYTES`. The largest answer of a real exchange, with pairs at the limit, is read and each author is labelled. With pairs over the limit, the opinions are read and that author has no label. |
| T18 | `drive/watches/tests.rs` | the schedule; two parties get different first delays; a failed call; the end of a watch; with two sends due in each run, a watch that is more than a day late is still asked; with no sends, two watches are asked in one run; with more due watches than one run takes, the oldest go first and each one gets its turn; with no time left at the end of each run, one due send and one late watch both get a call within two runs |
| T19 | `read/tests.rs` | opinions are checked; more than 560 signatures, membership records included; an opinion author with a credential and no evidence record is labelled; a person in `memberships_left_out` gets no label |
| T20 | `roym_transaction` `tests/outcome/opinion.rs` | write, revise, a step, an opinion on its way, the kept opinion, delete |
| T21 | `tests/outcome/status.rs` | the opinion part, also when the node can no longer sign, and with no home exchange |
| T22 | `tests/outcome/sends.rs` | the backup and the restore of each state |
| T23 | `tests/outcome/final_proof.rs` | one row for each ended deal; no row for a deal that never formed or has no home exchange; at most 5 signatures in a run; with more than 100 ended deals, a run takes at most 100, and later runs reach all of them |
| T24 | `roym_opinions_e2e.rs`, two nodes | Deal 1: both write after the work ended, the seal opens, and each reads the other's opinion. No final proof is needed here. Deal 2: only the quote author writes. The other node's `transaction.drive` creates the watch, the test calls `exchange.read-opinion-state` there (what a person who opens the deal does), the next `transaction.drive` signs the final proof, and the test waits for "accepted". Also a backup of the exchange. **Owner signing works only on real nodes; the parity tests hide a fault here.** |
| T25 | Hub `opinion_card.test.ts`, `shop/hook_points.test.ts` | the card, also with the membership label and the removal marker; the four hook-point cases that the other texts have |
| T26 | Hub `opinion_part.test.ts` | each state; a form stays open after a redraw and after a failed read; the date of publication with and without "at the latest"; both sentences for "the other party wrote"; the removed sealed opinion |
| T27 | Hub `opinion_form.test.ts` | bytes, language, the offered ratings, the warnings |
| T28 | Hub `evidence_list.test.ts` | both kinds, "low ratings first", an opinion listed twice; two pages of opinions, and a read by id on the second page |
| T29 | Parity, scenarios 352 to 356 | write and state; revise and answer; the public read of seeded published rows; `transaction.write-opinion` and the kept opinion; a stored watch that is already due, so that `exchange.drive` asks and sets `final_proof_wanted` |
| T30 | `method_contract/shapes_opinions.rs` (new) | the shape of every new answer. `contract.rs` has 775 lines: add nothing there. |
| T31 | the WASM ceiling test beside `read_evidence_ceiling.rs` | the largest page with both lists stays under 70 % of the instruction limit |

The parity and two-node tests cannot move the clock. They show publication only with seeded rows.
The exact times are shown by T3 to T7.

### 7.2 Checks

`mise run verify` in the background, with no `--skip`, for each PR. Also `cargo xtask
check-roym-deps`, `cargo dupes report` filtered to the changed files, and `python3
.github/scripts/check-planning-refs.py`.

### 7.3 How this plan uses earlier reviews

| Finding in an earlier review | Here |
| --- | --- |
| An owner cannot sign while it answers a stranger | every receipt is signed in the drive; T24 |
| A withdrawal can pass the record that it withdraws | D-G2-16 |
| A record signed by any key | D-G2-9, D-G2-17: the signer is tied to the stored deal |
| A crash between two rows | D-G2-4, T8 |
| A backup command forgot the new store | B10, T15, T24 |
| An export over 1 MiB | D-G2-15: no signed text in `transaction.export` |
| A code with no words in the Hub | S15 writes words for every code of D-G2-6 and D-G2-9 |
| An open form was lost in a redraw | D-G2-19, T26 |
| One of several places was changed | D-G2-16 lists the places |
| A read needed a signing certificate | `transaction.outcome` still signs nothing. `read-opinion-state` must sign. Without a certificate it says so, and the rest of the panel still draws. |
| A new class name matched an old test | every new class starts with `opinion-` |

### 7.4 Size

| File | Lines now | What this slice may add |
| --- | --- | --- |
| `roym_transaction/src/app.rs` | 745 | the version only |
| `roym_transaction/src/app/backup.rs` | 693 | nothing |
| `roym_web/tests/method_contract/contract.rs` | 775 | nothing |
| `roym_exchange/src/app/evidence/store.rs` | 423 | the target of D-G2-21; the opinion parts go in `store/opinion.rs`; move `repair` and `follow` to `store/repair.rs` if it passes 600 |
| `roym_exchange/src/app/evidence/backup.rs` | 401 | a sibling file |
| `roym_core/src/method/exchange/reputation.rs` | 334 | the new fields; the rest in `opinions.rs` |
| `roym_web/ui/src/reputation/outcome_panel.ts` | 418 | one call to `opinion_part.ts` |

| Component | Now (local build) | Estimate | Stop |
| --- | --- | --- | --- |
| `exchange` WASM | 3 787 257 | + 150 to 320 KB | 4 200 000 on the Linux build (owner, 2026-12-28) |
| `transaction` WASM | 3 792 529 | + 35 to 70 KB | 3 900 000 (owner, 2026-12-29) |
| `web` WASM | 320 178 | small | baseline plus 1 % |
| Hub main script, `gzip -9` | 107 437 | + 2 000 to 3 000, almost all texts | **110 500 in this slice**; 112 640 for the Hub |

The estimates are not measured. When a component passes its stop, stop and ask the owner. The Hub
needs its own stop, because G3 and G4 also add texts and `en.ftl` is in the main script. If S19
passes 110 500, the recommended way is to move the texts of `reputation/` out of `en.ftl` into a
file that loads with the lazy part. Ask the owner before you do it, because it changes how texts
load.

## 8. Deferred backlog

Change in [deferred-backlog.md](../../deferred-backlog.md):

| Row | Change |
| --- | --- |
| "Translation hook point for opinions" | resolved |
| "Two small gaps in the outcome part of the Hub" | resolved by S18 |
| "A record that is still on its way cannot be cancelled" | stays. Add: an opinion also waits, and its withdrawal waits for it. |
| "The evidence read has no filter by deal" | stays. Add: an opinion of the own deal does not need it, because `opinion-state` answers by deal. |
| "No event says that a published record was accepted" | stays. Add: the reveal has no event either. |
| "More demo stories" | the text of story 96 |

Add:

| Row | Reason | Target |
| --- | --- | --- |
| **An answer to an opinion holds only text** | Q4. The record form already has room for records. | TBD |
| **The state questions of one node have a limit** | At most 2 questions in a run of `exchange.drive`. About 44 new ended deals a day fill the schedule (D-G2-13). | TBD |
| **A kept opinion cannot be shown to anyone yet** | G2 has no way to show it. | M08G G3 |
| **Nothing tells a person outside the deal that an opinion opened** | The person sees it when they open the thread. There is no notification. | TBD |

## 9. Living docs and change docs at close-out

Living docs describe the result, and name no slice and no `RP-` id.

- [system-architecture.md](../../../system-architecture.md#L1048), "Trust & Reputation": opinions,
  the seal, the windows, the final proof, who can read what.
- [developer-guide.md](../../../developer-guide.md#L2027): the new wire methods, their codes, the
  local methods, the state table, the schedule and its limit. Each method also in the PR that adds
  it.
- [roym-integrated-experience-spec.md](../../../roym-integrated-experience-spec.md#L534): the
  opinion part of the deal.
- [TERMINOLOGY.md](../../../TERMINOLOGY.md#L85): opinion, sealed, reveal, resolution window, final
  proof.
- [system-requirements-spec.md](../../../system-requirements-spec.md#L357) and the row `[P2P-REP]`
  of the traceability matrix.
- `docs/demo/demo.md`: story 96.
- `AGENTS.md`: the methods, the collections, and that a removed signer can still send a final proof.

Change docs: section 3.1 for the Test cells, 2.3 for the deviations. In the RP doc, tick the G2 task
and add RP-46 to its line. All four docs stay `draft`, because each has rows that later work meets.
`task.md` gets a "G2 result" line, and `status.md` its row.

## 10. Exit criteria

1. Every row of 3.1 that says "met" has a test name in its Test cell.
2. T12 passes: no public answer shows anything about a sealed or revealed opinion.
3. T4 passes: publication never moves into the past.
4. T24 passes on two real nodes: the seal opens when both write. After only one party wrote, the
   other node sends its final proof without a button.
5. An exchange with opinions in every state survives `roymctl roym backup` and a restore on a clean
   node.
6. Every refusal code of the three new methods has words in English and Hindi.
7. Every component is under its stop, and the owner knows how much is left for G3 and G4.
8. Story 96 runs five times in a row, with the times in the PR.
9. Sections 8 and 9 are done. Each deviation of 2.3 is written in the RP doc.
10. `mise run verify` passes for each PR with no `--skip`.

## 11. What G2 does not do

- It does not show opinions beside evidence from three sources, and computes no diversity or cartel
  label. G4 does.
- It does not ask contacts for opinions, and does not show a kept opinion to anyone. G3 does.
- It does not read opinions through a friend exchange. G4 does. No exchange ever relays an opinion.
- It gives no average, no score and no order by rating at the exchange.
- It has no rules about the content of an opinion. That is a backlog row.
- It adds no notification, no event for the reveal, and no `roymctl` command.
- It does not change the time rules of G1a, the wake times, or the daily limits.
- It does not migrate an existing store.
