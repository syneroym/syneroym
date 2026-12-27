# M08G slice G1a — Record checks for evidence: implementation plan

**Reader:** the developer who builds this slice, and the reviewers of the plan and the code.

**Goal:** give every node the same checks for the records that evidence and opinions will carry. Add
the two facts about a deal that evidence needs and that deals lack today: a visible category, and
the exchange of a deal that redeems a promise.

Base: `main` at `5408b5e4`. Branch: `feat/m08g-g1a-record-checks`. One pull request.
Written 2026-12-26 by Claude Opus 5.6. The line numbers below are from that commit.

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
  "Presentations that carry more records", "Not received", and "Times" and "The windows" under
  "Opinions".
- The agreements change doc, called **the AG doc**:
  [roym-agreements/change.md](../../changes/roym-agreements/change.md). Read the terms table, "What
  is hidden" and "Showing a deal to a third party".
- The obligations change doc, called **the OB doc**:
  [roym-obligations/change.md](../../changes/roym-obligations/change.md). Read the demand steps, the
  split rules and "Whose failure it is".

`task.md` names exactly these three change docs for G1a. There is no other.

### Terms used in this plan

| Term | Meaning |
| --- | --- |
| **EEP** | A signed promise with a face value, for example "worth ₹300 of my lessons". The *issuer* made it. The *holder* has it and can redeem it. |
| **Demand** | The holder's signed request to redeem an EEP. The issuer answers with a *demand quote*. |
| **Issuing agreement** | The deal in which an EEP was given for the first time. |
| **Home exchange** | The exchange a deal belongs to. It is `terms.home_exchange`, the routing id of an `exchange` service. |
| **Halves** | The two `agreement-receipt` records of a deal, one signed by each party. Together they prove that the deal formed. |
| **Snapshot** | An `agreement-progress` record: the *writer's* signed report of every commitment's state. The writer is always the quote author. |
| **Giver, receiver** | The two sides of one commitment. |
| **Presentation** | A set of signed records about one deal, shown to a third person. |
| **Subject, publisher** | In evidence, the party the record is about, and the party that signs it. |

## 1. What G1a does, in one paragraph

Quotes and agreements get a visible `category`. One function computes it, for every kind of quote. A
quote that answers a demand gets the home exchange of the issuing agreement, and the holder's node
checks it and shows the result. A presentation can carry `commitment-failure` and `step` records.
`roym_core` gets a new module, `reputation`, with pure functions: the proof checks, the "not
received" rule, whose failure it is, and the opinion windows. A test shows that evidence for a deal
with 16 commitments fits in one signed record. Nothing is published yet, and no exchange changes.

## How this is shown to an end user

- Bob holds a promise from Alice. He got it in a deal that came from his neighbourhood exchange.
- Bob asks Alice to redeem it. Alice answers with a quote, as today.
- Bob opens the quote. It has one new line about the exchange. Normally it says that the quote names
  the same exchange as the deal in which he got the promise.
- If Alice's quote names another exchange, or none, the line is a warning and it names the first
  exchange. If Bob's node does not have the first deal, the line says that it cannot check.
- When a bid on Bob's want carries another category than his want, the bid shows a notice.
- Nobody can publish an outcome or an opinion yet. G1c and G2 finish that story.

A developer can see it work:

- `roym deal.present '{"record_id":"<quote_record_id>","include":{"failures":true,"steps":true}}'`
  returns the new record types. `deal.verify-presentation` returns `snapshot`, `failures` and
  `steps`.
- `cargo nextest run -p syneroym-roym-core reputation` runs the rule tables.
- `mise run demo` shows the new line at the end of story 81.

## 2. Points for the owner

### 2.1 Questions

All three are answered. The owner accepted each recommendation on 2026-12-26.

**Q1. How much does the holder see now, and how much waits for G1c?**
RP-45 says the Hub shows the RP-44 notice. RP-44 is a G1c criterion, and its words are about
publishing opinions, which nobody can do yet.

- (a) G1a shows a line about the exchange only: same, different, none, or "cannot check". G1c adds
  the words about opinions, the "run by <owner>" part, and the general notice before Accept.
- (b) G1a stores the result and shows nothing. G1c shows everything.

Recommendation: **(a)**. RP-45 can then be tested as a whole in this slice, and the line is true on
the day it ships. The cost is one line of text that G1c edits.

**Decided 2026-12-26, owner:** (a).

**Q2. May a publisher say "not received" when its own signed confirmation is in the same record?**
RP-12 forbids this only in case (b) (`fulfilled`, `acknowledged`, `issued`). As written, cases (a),
(c) and (d) accept it. Example: the snapshot is old and says `claimed`, the record holds the
publisher's own "received" half, and the record also says "not received".

- (a) Refuse in every case, with the same code `not-received-invalid`.
- (b) Keep RP-12 as written. A reader sees both statements side by side (RP-13).

Recommendation: **(a)**. One signature cannot say both. The rule becomes shorter: "never against
your own confirmation". A person who confirmed by mistake can still write an opinion. This needs a
one-line change to RP-12.

**Decided 2026-12-26, owner:** (a). The RP-12 row and its deviation are already changed in the RP doc.

**Q3. The issuer's node cannot read its own catalog when it signs a quote. What happens?**
The category comes from the intent in the catalog. Terms are permanent once both sides sign.

- (a) Refuse the quote with `category-read-failed`. The person presses the button again.
- (b) Send the quote with no category and put a warning in the answer, as `home_exchange` does.

Recommendation: **(a)**. The Hub does not show the warnings of `quote.set`, so with (b) nobody would
know that this deal has no category for ever. The failure is rare, because the catalog is on the
same node. An intent that does not exist in the catalog is not a failure: the deal has no category,
as RP-3 says.

**Decided 2026-12-26, owner:** (a).

### 2.2 Points found while reading

1. **The bug in task.md section 2 is fixed.** `transaction.counterparties` was corrected in
   [PR #461](https://github.com/syneroym/syneroym/pull/461). G1a does nothing about it.
2. **A plain enquiry has nothing to compare the category with.** The customer's node does not keep
   the offering. The enquiry does carry `categories`, but the customer can edit them in the form
   ([messages.ts](../../../../crates/roym_web/ui/src/screens/messages.ts#L610-L632)), so comparing
   with them would give false warnings. RP-3 asks only "a receiving node that holds the intent".
   That is true for an as-listed enquiry, a bid and a demand. Backlog row in section 8.
3. **No path accepts a demand quote automatically today.** `auto_accept` runs only for an enquiry
   with a waiting tap ([cards.rs](../../../../crates/roym_transaction/src/app/sync/cards.rs)). So
   that part of RP-45 already holds. G1a adds the test that keeps it true.
4. **A new offering version can cause a true but harmless warning.** The issuer computes the
   category from its current offering. The holder compares with the version it saw. If the first
   category changed in between, the line says so.
5. **A record that blames must be signed.** When a snapshot says `failed` but the record holds no
   `commitment-failure`, G1a names nobody. The snapshot is only the writer's word, and the writer
   could blame the other party (RP-32).
6. **"Settlement record signed by the publisher" cannot mean a payment request.** The code counts a
   `payment-request` as a settlement record, and its signer is the receiver. It asks for money, so
   it does not confirm that money came. D-G1a-9 leaves it out.
7. **The local WASM size of `exchange` differs from the size in `task.md`.** A build folder on macOS
   holds 2 833 975 bytes, from an unknown commit. The reference is 2 813 438, from a clean Linux
   build. Compare only builds from one folder (section 7.4).

### 2.3 Deviations the implementer writes

Write each one in the change doc that owns the rule, and only there.

| Doc | Deviation |
| --- | --- |
| RP | RP-12: "not received" is refused in every case when the record holds the publisher's own confirmation (Q2). Already written with the owner's answer. |
| RP | The proof checks look for a quote first, then for both halves, so that one record gets one code from every caller (D-G1a-7). |
| RP | A payment request signed by the publisher is not a confirmation (D-G1a-9). |
| RP | A plain enquiry quote's category is not compared (point 2.2-2). |
| RP | The size rule is a test in G1a. The code that builds the record comes in G1b. |
| AG | The terms table has a visible `category`. A presentation carries `commitment-failure` and `step`, and its view has `snapshot`, `failures` and `steps`. A snapshot that lists one commitment twice is refused. |
| AG | A quote for an enquiry takes `intent_id` from the enquiry when the input has none and the own catalog holds that offering (D-G1a-3). |
| OB | A demand quote carries the home exchange of the issuing agreement. An input `home_exchange` for a demand is refused. `demand.get` returns `issued_in`. |

## 3. What G1a meets

### 3.1 Criteria, per change doc

All criteria belong to the RP doc. The AG and OB docs get text changes and no new criteria.

| Criterion | What G1a does | Kinds asked | Tests |
| --- | --- | --- | --- |
| RP-3 | All of it | Unit, Service | T1 to T6 |
| RP-6 | The presentation part. `eep_records` is G1b. | Unit | T11 to T14 |
| RP-12 | The rule, as a pure function. The exchange's refusal is G1b (Service, Parity). | Unit | T17 |
| RP-14 | All of it. The rule changes nothing, and a test pins that. | Unit, Service | T18 |
| RP-32 | All of it | Unit | T19 |
| RP-45 | All of it, with the words of Q1 (a) | Unit, Service, Two-node | T7 to T10, T23, T24 |

G1a also builds shared parts W1 (proof checks) and W2 (window times) of `task.md`. They serve RP-1,
RP-17, RP-18 and RP-20, which G1b and G2 meet. Do not tick those rows.

### 3.2 Schema versions

No version changes. The product is not released, so there is no migration.

| What | Version | Why |
| --- | --- | --- |
| `quote`, `agreement-receipt` | stay | `category` is an optional field of the terms. |
| `commitment-failure`, `step` | stay 1 | Only their use in a presentation is new. |
| `Presentation` | stays 1 | The input has the same form. Only the output view grows. |
| `transaction` bundle, `SCHEMA_VERSION` 13 | stays | Two optional fields. `price_check` was added in the same way. |

## 4. Behaviour-change audit

Everything not in this table stays the same.

| # | What changes | Who can notice | Kind |
| --- | --- | --- | --- |
| B1 | Quotes and receipts carry a visible `terms.category` when the deal has an intent with a base-taxonomy code | the other node, a third person, every reader of `terms` | wire, signed |
| B2 | An input `category` is refused | a caller of `quote.set` or `quote.measure` | none: `deny_unknown_fields` refuses it already. A test pins it. |
| B3 | `quote.set` for an enquiry with an intent id (its own or the input's), or for a demand, reads `intent.get` from the catalog, and refuses with `category-read-failed` when the read fails | the quote author | new refusal, Q3 |
| B4 | `quote.set` for a demand sets `home_exchange` | the holder's node | wire, signed |
| B5 | `quote.set` for a demand refuses an input `home_exchange` with `home-exchange-set-by-node`. Today it is dropped in silence. | `roymctl` and API callers; the Hub sends it only for bids | new refusal |
| B6 | `demand.get` returns `issued_in` when it is known | `transaction`, the Hub's wallet (it ignores the field) | new output field |
| B7 | A quote card's `data` in `transaction.thread` can hold `checks` | the Hub | new local field |
| B8 | `transaction.bids` can return the notice `category-differs` | the Hub's Wants screen | new code |
| B9 | An as-listed quote with another category is not accepted automatically and shows `terms-differ` | the customer | follows from B1, because `same_terms` compares whole terms |
| B10 | `deal.present` takes `include.failures` and `include.steps`, both `false` by default | API callers | new input |
| B11 | `deal.verify-presentation` accepts the two record types. Its view gains `snapshot`, `failures`, `steps`. | API callers | wider input, new output fields |
| B12 | `deal.verify-presentation` refuses a snapshot that lists one commitment twice (`commitment-mismatch`) | API callers | stricter; honest nodes never sign one |
| B13 | A quote for an enquiry about an own offering carries the hidden `terms.intent_id` when the input has none. It can then also get a `home_exchange`. | the other node, both parties' views of the terms | wire, signed |
| B14 | The booking hook gets that id too. A slot of another offering is refused with `slot-not-in-offering`, unless the input names that offering in `terms.intent_id`. | API callers; the Hub's quote form sends no slot | stricter |
| B15 | In `transaction.thread`, `price_check` stands only on the card of the newest version | the Hub | fix: an old card showed the newest version's result |

No wire table, manifest edge, `WIRE_REACHABLE` row or event changes. `obligation` gets no new method.
`eep::resolve`, the commitment states and the snapshot builder are not touched (RP-14).

**Callers checked.** `deal.present` and `deal.verify-presentation` are called only by tests: the
`present.rs` tests in `transaction`, scenario 242 in
[disclosure.rs](../../../../crates/roym_web/tests/dual_build_parity/disclosure.rs), the contract
shapes, and `roym_disclosure_e2e.rs`. No Hub screen and no `roymctl` command calls them.
`demand.get` is called by
[quote_ops/demand.rs](../../../../crates/roym_transaction/src/app/quote_ops/demand.rs#L60) and
[sync/cards/demand.rs](../../../../crates/roym_transaction/src/app/sync/cards/demand.rs#L39), and by
the Hub's wallet.

## 5. Decisions this plan makes

**D-G1a-1. The category function.** It goes in
[category.rs](../../../../crates/roym_core/src/category.rs):

```rust
/// The visible category of a deal about an intent: the top-level code of its first category.
/// `None` when there is no category or this build does not know the code.
#[must_use]
pub fn deal_category(categories: &[String]) -> Option<String> {
    let taxonomy = taxonomy::base()?;
    let first = categories.first()?;
    if taxonomy.is_group(first) {
        return Some(first.clone());
    }
    taxonomy.group_of(first).map(str::to_string)
}
```

Only the first category counts. If it is unknown, the result is `None`, even if the second is known.

**D-G1a-2. Validation checks the form, not the code.** `DealTerms::validate` and
`SignedTerms::validate_visible` accept any code that `intent::valid_token(code, MAX_CATEGORY_LEN)`
accepts. A newer node may know a code that this build does not, and `IntentPayload::validate` has the
same rule. The error is `DealError::CategoryInvalid`, code `category-invalid`.

**D-G1a-3. Where the category comes from.**

| The quote answers | The intent | How it is read |
| --- | --- | --- |
| an enquiry | the one in the input terms; if there is none, the one in the enquiry | own catalog, `intent.get` |
| a demand | the one the demand names, not `terms.intent_id` | own catalog, `intent.get` |
| a want (a bid) | the want | the verified want payload, already in memory |
| an as-listed enquiry | the offering | the payload in `terms_from_offering` |

**The node takes the intent id from the enquiry.** The Hub sends no `terms.intent_id` for a plain
enquiry ([form.ts](../../../../crates/roym_web/ui/src/quote_form/form.ts#L316-L320)). Without an id
the quote gets no category, and also no home exchange
([home.rs](../../../../crates/roym_transaction/src/app/quote_ops/home.rs#L30)). So the node copies
the enquiry's `intent_id` into the terms, before `prepare_terms`. The category, the home exchange
and the booking hook then use one id. Three limits:

- An id in the input always wins. The author may quote another offering than the one asked about.
- The enquiry's id is copied only when the own catalog holds an *offering* with that id. The
  customer writes the enquiry, and `EnquiryPayload::validate` does not check the id. A wrong or very
  long id must not get into terms that the author signs. Without such an offering, the terms get no
  id, no category and no home exchange, and the quote is still sent.
- A bid and a demand do not change. A demand quote's `terms.intent_id` stays what the caller sent.

`terms.intent_id` is a hidden field, so a third person sees no more than before. But hidden fields
count in the size limits of a quote. So the Hub sends the id to `quote.measure`, or the size line
could say "fits" for a quote that is then refused. `quote.measure` itself does not add the category
or `home_exchange`: both are visible and small.

**D-G1a-4. The issuing agreement comes from `demand.get`, not from a new method.** `obligation` owns
the versions, and `transaction` already calls `demand.get` on both sides. So `DemandGetOutput` gets
one optional field. `obligation` finds version 1 and follows `split-part` causes to a version 1 with
an `issued` cause. It reads its own versions on the issuer's side and the held copies on the
holder's side.

**D-G1a-5. Which results the holder can see.**

| Holder's node has the issuing agreement | That deal's exchange | The quote's exchange | Result |
| --- | --- | --- | --- |
| no | – | any | `not-checked` |
| yes | none | none | `none` |
| yes | E | E | `same` |
| yes | E | another, or none | `differs`, with E |
| yes | none | F | `differs`, with no exchange |

The first column is "no" in each of these cases, so the result is `not-checked`: no `issued_in`; no
`AGREEMENTS` row; only one half in the row; no such commitment in its terms; the commitment is not an
`eep-issue`; its giver is not the EEP's issuer.

"Has the agreement" means all of these:

1. `issued_in` is present and the `AGREEMENTS` row exists.
2. The deal formed: `transaction::pair_state` of the row's two halves is `Complete`. Do not use
   `agreed_at_secs`: a quote author's half alone also sets it.
3. The row's terms hold the commitment `issued_in.commitment_id`, its kind is `eep-issue`, and its
   giver is the EEP's issuer. `eep_issue::issue_facts_for` answers the kind and the giver
   ([eep_issue.rs](../../../../crates/roym_transaction/src/app/eep_issue.rs#L477)).

Only the issuer signs `issued_in`. Without these checks, a version that names another deal of the
same two people would be compared with the wrong exchange, and the line could say "same". The code
that files an `eep` card makes the same checks today
([sync/eep.rs](../../../../crates/roym_transaction/src/app/sync/eep.rs#L126)), but
`obligation.receive` does not. A version 1 can also arrive without a card, in the answer to a
holdings request
([receive.rs](../../../../crates/roym_obligation/src/app/receive.rs#L332)), and nothing compares that
one with the deal. So this step does not depend on how the version arrived. One case stays open: the
version names another deal of the same two people in which the issuer also promised this holder an
EEP.

**D-G1a-6. The checks are stored as one field.** `RecordPointerRow` gets one field, `checks`. About
27 places build this row, so two fields would touch each of them twice. `price_check` stays as it is.

**D-G1a-7. The proof checks read a verified view.** `verify_presentation` stays the only function
that checks signatures. The new functions take its `PresentationView`. So the exchange and the
asker's node verify once and can apply every rule. The check for a quote comes first. The exchange's
own order in G1b also has the quote before the halves, so a record with both faults gets the same
code everywhere.

**D-G1a-8. A snapshot that lists a commitment twice is refused by the verifier**, not by the proof
checks. The view keeps one state for each commitment, so a second state would be lost without a sign.

**D-G1a-9. What counts as proof that the publisher received it.** There are two kinds:

- *The publisher's own signature*: a receiver's half of that commitment (a `fulfilment-receipt` or a
  `payment-acknowledgement`) signed by the publisher, or an EEP version that the publisher signed as
  the issuer. This refuses "not received" in every state (Q2).
- *An EEP version signed by the other party*, the issuer. This refuses it only for `fulfilled`,
  `acknowledged` and `issued`, as RP-12 (b) says.

An EEP version counts only when its cause names this agreement and this commitment. A
`payment-request` never counts.

**D-G1a-10. Who may sign a failure is one rule in `roym_core`.** The rule is in
[hooks.rs](../../../../crates/roym_transaction/src/app/hooks.rs#L47-L86) today. It moves to
`commitment_failure.rs`, and `hooks.rs` calls it. A third person may not know the extension. Then
the check accepts only `reservation-lost` signed by the giver, and adds a line to `not_checked`.

**D-G1a-11. A step's `data` stays hidden.** `deal.present` refuses a `show` path to it today, because
the record type is unknown there. That stays. A disclosure for it in a presentation is refused as
unused, as today.

**D-G1a-12. `include.steps` adds every step, and the limit stays 64 records.** A deal can have 64
steps, so a full deal can be over the limit. It is then refused with `record-count`, as a deal with
many settlement records is today. No feature uses `include.steps` in v1: an opinion carries its one
step outside the presentation.

**D-G1a-13. Windows are half open.** A write is inside the window when `start <= now < end`. An
opinion is revealed when `now >= reveal_at`. So at the last second there is never a write that is
accepted and also too late.

**D-G1a-14. Demo.** Extend story 81. Its last screen is the holder's quote card, where the new line
is.

## 6. Step-by-step changes

Each step builds, and its tests pass, before the next one starts. Commit after each step. While you
work, use `cargo nextest run -p <crate>`. Run `mise run build:roym` before any parity run.

### S0. Checks before code

1. Run `mise run build:roym`. Write the size of every Roym WASM component and of the Hub main script
   (`gzip -9`) into section 7.4.
2. See what `TestHost` answers for a sibling call with no stub. If it answers an error, B3 will
   refuse quotes in existing tests whose terms or enquiry have an `intent_id`. Then add one default
   `intent.get` stub that returns `null` to the shared fixture in
   [app/tests.rs](../../../../crates/roym_transaction/src/app/tests.rs). Do not edit each test.
3. Confirm that no code deletes `ver:` or `held:` rows of a closed or split EEP. If some code does,
   the walk of S6 can end early and give `not-checked`. Write it in section 2.2.
4. Find the highest scenario number in `crates/roym_web/tests/dual_build_parity` and use the next.

If a fact is not as this plan says, stop and write it down before you go on.

Checked at the start of the build (Claude Sonnet 5.6, 2026-12-26):

- Point 2: an unstubbed sibling call on `TestHost` does not answer an error. It
  panics. So the shared fixture gets a default `intent.get` stub.
- Point 3: nothing deletes a `ver:` or a `held:` version row. The only `held`
  rows that are deleted are queue rows (pending acknowledgements, `out:`,
  `sent:`), and the only `eeps` rows are demand, decline, split and holdings
  rows.
- Point 4: the highest parity scenario is 345, so the next one is 346.

### Stage 1: the category (S1 to S4)

**S1. The field and the function in `roym_core`.**

- [category.rs](../../../../crates/roym_core/src/category.rs): add `deal_category` (D-G1a-1).
- [deal.rs](../../../../crates/roym_core/src/deal.rs#L199): add to `DealTerms`, after `home_exchange`:
  `#[serde(default, skip_serializing_if = "Option::is_none")] pub category: Option<String>`. Add
  `DealError::CategoryInvalid` with its code, and the check beside the one for `home_exchange`
  ([line 378](../../../../crates/roym_core/src/deal.rs#L378)).
- [deal/sd.rs](../../../../crates/roym_core/src/deal/sd.rs#L29): the same field in `SignedTerms`, and
  the same check ([line 248](../../../../crates/roym_core/src/deal/sd.rs#L248)).
- [disclosure.rs](../../../../crates/roym_core/src/disclosure.rs#L59): add `"category"` to
  `TERMS_SET.visible`. Without it, `conceal_object` refuses the field.
- [as_listed.rs](../../../../crates/roym_core/src/as_listed.rs#L153): set
  `category: category::deal_category(&offering.categories)`.
- [quote_ops/input.rs](../../../../crates/roym_transaction/src/app/quote_ops/input.rs#L59):
  `category: None` in `into_deal_terms`. Do not add the field to `DealTermsInput`.
- Every other `DealTerms` or `SignedTerms` literal gets `category: None`. The compiler lists them:
  about 40 test files. `app/tests/eventlog.rs` has 799 lines, so it can take exactly one more.
- [as_listed_terms.rs](../../../../crates/roym_transaction/src/app/tests/as_listed_terms.rs#L103)
  changes each field of the terms in turn. Add a case for `category`, and set it in `full_terms`.

Tests: T1, T2, T3.

**S2. Make room in `quote_ops.rs`, with no behaviour change.** It has 787 lines, and `set_at` has
about 95.

- Move `store_received_quote`
  ([line 727](../../../../crates/roym_transaction/src/app/quote_ops.rs#L727)) to a new file
  `quote_ops/received.rs`. Export it again, so callers do not change.
- Move the `match &target.answers` block that sets `home_exchange`
  ([lines 216-234](../../../../crates/roym_transaction/src/app/quote_ops.rs#L216)) to a new file
  `quote_ops/node_terms.rs`:

```rust
/// Sets the fields of the terms that the node decides and the caller may not send.
pub(crate) async fn fill<H: AppHost>(
    host: &H,
    target: &QuoteTarget,
    terms: &mut DealTerms,
    warnings: &mut Vec<String>,
) -> Result<(), Response>
```

**S3. Set the intent and the category when a quote is signed.**

- [quote_ops/demand.rs](../../../../crates/roym_transaction/src/app/quote_ops/demand.rs#L24): give
  `QuoteTarget` a field `category_from: CategoryFrom`:

```rust
/// Which intent gives a quote its category.
pub(crate) enum CategoryFrom {
    /// The intent the input terms name, else the one the enquiry asked about.
    Enquiry { asked: Option<String> },
    /// This intent of the own catalog.
    Intent(String),
    /// Already computed from an intent this node verified.
    Known(Option<String>),
}
```

- Set it where the target is built: `Enquiry { asked: req_payload.intent_id }` for an enquiry,
  `Intent(out.intent_id)` for a demand, `Known(category::deal_category(&payload.categories))` for a
  want.
- Add to `quote_ops/node_terms.rs`:

```rust
/// Settles which intent the quote is about, and answers its category. Copies the enquiry's intent
/// id into the input when the caller named none and the own catalog holds that offering.
pub(crate) async fn settle_intent<H: AppHost>(
    host: &H,
    category_from: &CategoryFrom,
    input: &mut DealTermsInput,
) -> Result<Option<String>, Response>
```

  `set_at` calls it before `prepare_terms`, and gives the answer to `fill`, which gets one more
  parameter, `category: Option<String>`. So the catalog is read once. `set_at` moves `conversation`
  and `counterparty_did` out of the target today. Borrow them, so that `fill` can take `&target`.
- It reads the intent with `call_sibling(host, services::CATALOG, "intent.get", …)` into
  `Option<IntentGetOutput>`, as
  [cards/want.rs](../../../../crates/roym_transaction/src/app/sync/cards/want.rs#L110) does, and
  parses the envelope's payload as `IntentPayload`.
  - no intent id, or the catalog answers `None`: the category is `None`;
  - the id comes from the enquiry: copy it only when the row's `kind` is an offering. Else the
    terms get no id and the category is `None`;
  - the call fails, or the stored envelope does not parse: refuse with `invalid_params` and
    `data.code = "category-read-failed"` (Q3 (a)). The text says "try again".
- Hub, [form.ts](../../../../crates/roym_web/ui/src/quote_form/form.ts#L692): the size line adds
  `intent_id` to the terms it measures. Take it from `demand_intent_id`, else `terms.intent_id`, else
  `intent_id` when the card is an enquiry. Move the first two out of `submitQuote` into one helper.
  `submitQuote` does not send the enquiry's id: the node decides that.

Test: T4.

**S4. Compare the category of a bid.**

- [bids.rs](../../../../crates/roym_transaction/src/app/want_bids/bids.rs#L280): `bid_notices` gets
  the bid's category. It adds `category-differs` when `want.record_id == answers_record_id` and the
  bid's category is not `deal_category(&want.payload.categories)`. When the bid answers an earlier
  version, only `answers-earlier-version` shows: the category may have changed honestly.
- [wants/bids.ts](../../../../crates/roym_web/ui/src/wants/bids.ts#L42): a case in `bidNoticeWord`,
  with the string `want-bid-notice-category` in `en.ftl` and `hi.ftl`: "This bid names another
  category than your want."

Tests: T5, T6.

### Stage 2: the home exchange of a demand quote (S5 to S8)

**S5. Move the failure rule to `roym_core`, with no behaviour change** (D-G1a-10).

- [commitment_failure.rs](../../../../crates/roym_core/src/commitment_failure.rs): add
  `pub fn hold_owner(kind, giver, extension: Option<&ExtensionRef>) -> Option<DealRole>` and
  `pub fn failure_rule(kind, giver, extension) -> Option<(DealRole, FailureReason)>`. Move the bodies
  of `hold_owner_parts` and `failure_rule_parts`, with their comments.
- `hooks.rs` keeps `hold_owner(c)` and `failure_rule(c)` and calls the new functions. `backup/failure.rs`
  ([line 121](../../../../crates/roym_transaction/src/app/backup/failure.rs#L121)) calls
  `roym_core` directly. Delete the two `_parts` functions.

This step is here because it is small and separate. Stage 3 needs it.

**S6. `obligation` says which agreement issued an EEP.**

- [method/obligation.rs](../../../../crates/roym_core/src/method/obligation.rs#L547): add

```rust
/// The deal and the commitment that first issued an EEP.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssuedIn {
    pub agreement: String,
    pub commitment_id: String,
}
```

  and in `DemandGetOutput`: `#[serde(default, skip_serializing_if = "Option::is_none")] pub
  issued_in: Option<IssuedIn>`, with a comment: absent when this node does not hold the first version.
- New file `crates/roym_obligation/src/app/origin.rs`:

```rust
/// Each split makes parts of a smaller value, so an honest chain is short.
const MAX_SPLIT_STEPS: usize = 64;

pub(crate) enum Side { Issuer, Holder }

pub(crate) async fn issued_in<H: AppHost>(
    host: &H, side: Side, eep_id: &str,
) -> Result<Option<IssuedIn>, String> {
    // Repeat at most MAX_SPLIT_STEPS times, starting with `eep_id`:
    //   read version 1: Side::Issuer -> VersionRow in EEPS at version_key(id, 1)
    //                   Side::Holder -> HeldRow in HELD at held_key(id, 1)
    //   no row -> Ok(None)
    //   parse the envelope, then eep::parse_payload(&envelope.payload)
    //   Cause::Issued    -> Ok(Some(IssuedIn { agreement, commitment_id }))
    //   Cause::SplitPart -> id = parent; continue
    //   any other cause  -> Ok(None)
    // After the last step -> Ok(None)
}
```

  Both row types were verified when they were stored, so this function checks no signature. A storage
  error is an `Err`, and the callers answer `internal_error`.
- Fill the field in both `DemandGetOutput` literals:
  [demand.rs](../../../../crates/roym_obligation/src/app/demand.rs#L283) (holder) and
  [demand/issuer.rs](../../../../crates/roym_obligation/src/app/demand/issuer.rs#L239) (issuer).

Test: T7. The contract shape `demand_get.json` changes: run the contract test once with
`UPDATE_METHOD_SHAPES=1` and read the diff.

**S7. The issuer's node sets it.**

- `QuoteTarget` gets `issued_in: Option<IssuedIn>` and `eep_issuer_did: Option<String>`, filled in
  `load_verified_demand` and `None` elsewhere.
- New file `quote_ops/issuing_home.rs`, used by both sides:

```rust
pub(crate) enum IssuingHome {
    /// This node does not hold the deal that issued the EEP.
    NotHeld,
    Held(Option<String>),
}

pub(crate) async fn read<H: AppHost>(
    host: &H, issued_in: Option<&IssuedIn>, eep_issuer_did: &str,
) -> Result<IssuingHome, String>
```

  It reads `AGREEMENTS[agreement]` and makes the checks of D-G1a-5. If one fails, the answer is
  `NotHeld`. The row is read once.
- `node_terms::fill` for a demand: `Held(home)` gives `terms.home_exchange = home`. `NotHeld` gives
  `None` and the warning `the deal that issued this EEP is not held here`.
- `set_at`: the refusal `home-exchange-set-by-node` now also covers `Answers::Demand` (B5). Change
  its text to "this node sets home_exchange for this quote".

Test: T8.

**S8. The holder's node checks and shows it.**

- New file `quote_ops/checks.rs` with the types and two pure functions:

```rust
/// What this node found when it compared a received quote with records it holds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct QuoteChecks {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) home_exchange: Option<HomeExchangeCheck>,
    /// Present only when the category differs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) category: Option<CategoryDiffers>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub(crate) enum HomeExchangeCheck {
    Same { address: String },
    Differs {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        issuing: Option<String>,
    },
    None,
    NotChecked,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CategoryDiffers {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) expected: Option<String>,
}

pub(crate) fn home_exchange(issuing: &IssuingHome, quoted: Option<&str>) -> HomeExchangeCheck;
pub(crate) fn category(expected: Option<String>, quoted: Option<&str>) -> Option<CategoryDiffers>;
```

- [app.rs](../../../../crates/roym_transaction/src/app.rs#L160): `RecordPointerRow` gets
  `checks: Option<QuoteChecks>` as its last field, with `default` and `skip_serializing_if`. Every
  literal gets `checks: None`.
- `store_received_quote` keeps the old `checks` only when the row already names the same record id. A
  new version starts with `None`, so an old result never stands beside a new quote.
- [sync/cards/demand.rs](../../../../crates/roym_transaction/src/app/sync/cards/demand.rs#L115):
  after `persist_verified_quote`, and only when `demand.role == "holder"`, compute both checks. This
  function also runs on the issuer's node for its own sent card, and there it computes nothing. The
  expected category comes from `demand.intent_envelope`. If that is missing or does not parse, there
  is no category check. The function has 93 lines, so put this in a helper `holder_checks`.
  Write `price_check` and `checks` with one read and one write of the row. Write `checks` also when
  `demand.answered` was refused.
- [thread.rs](../../../../crates/roym_transaction/src/app/thread.rs#L138): insert `checks` into the
  card's data only when `ptr.record_id` is the card's own `record_id`. The pointer holds the results
  of the newest version, and the thread shows a card for each version. Put `price_check` under the
  same condition: today it stands on every card of the quote (B15).
- Hub: new file `cards/templates/quote_checks.ts`, called from
  [quote.ts](../../../../crates/roym_web/ui/src/cards/templates/quote.ts#L153) after the price lines.
  It draws one line, class `quote-exchange-check`, and one line, class `quote-category-check`, when
  the category differs. Category names come from `categoryLabel`.

| Check | String id | English text |
| --- | --- | --- |
| `same` | `quote-exchange-same` | Exchange: { $exchange }. You got this promise in a deal from the same exchange. |
| `differs`, with an exchange | `quote-exchange-differs` | Check before you accept: you got this promise in a deal from { $exchange }. This quote does not name that exchange. |
| `differs`, no exchange | `quote-exchange-added` | Check before you accept: this quote names an exchange. The deal in which you got this promise named none. |
| `none` | `quote-exchange-none` | This quote names no exchange, like the deal in which you got this promise. |
| `not-checked` | `quote-exchange-not-checked` | Roym cannot check the exchange of this quote. The deal in which this promise was made is not on your node. |
| category differs | `quote-category-differs` | Check before you accept: the category of this quote is not the category of the offering you chose. |

  Add the same ids to `hi.ftl`. The exchange name is the person's own label from `exchange.sources`,
  else `shortAddress` ([groups/words.ts](../../../../crates/roym_web/ui/src/groups/words.ts#L22)).
  Draw the short address first and replace it when the answer comes, as the want title in `quote.ts`
  does. Do not import `exchanges/hit_card.ts` only for its label map: that map is empty until the
  Exchanges screen has loaded.

Tests: T9, T10, T21, T23, T24.

### Stage 3: more records in a presentation (S9, S10)

**S9. The verifier.**

- [verify.rs](../../../../crates/roym_core/src/presentation/verify.rs#L234): first move the loop of
  `partition_and_check_deal` into `collect_records(records) -> Result<Collected, PresentationError>`.
  The function has 94 lines now. This part changes no behaviour.
- `VerifiedRecord` gets `Failure(RecordVerdict<CommitmentFailurePayload>, CommitmentFailurePayload)`
  and `Step(RecordVerdict<StepPayload>, StepPayload)`. `verify_envelope_record` gets two arms, with
  `verify_commitment_failure` and `verify_step`.
- `check_progress_record`: refuse a commitment id that appears twice, with `CommitmentMismatch`
  (D-G1a-8).
- New file `presentation/later.rs`. For each failure and step it checks, in this order:
  1. the agreement is the deal's (`multiple-deals`);
  2. the conversation is the one the quote, the snapshot, a settlement record or an earlier record of
     this kind names, if any (`multiple-deals`);
  3. the commitment is in the terms (`commitment-mismatch`);
  4. for a **failure**: at most one for each commitment (`duplicate-record`); the issuer is the party
     that `failure_rule` names (`party-mismatch`); the reason is the one it names
     (`commitment-mismatch`). When `failure_rule` gives `None` and the extension is known, or there is
     none: `commitment-mismatch`. When the extension is unknown: only `reservation-lost` by the giver,
     and `not_checked` gets `commitment_failure[<id>].extension_not_known`;
  5. for a **step**: the record id appears once (`duplicate-record`); both party DIDs are the deal's
     and the issuer is the party with that `role` in the commitment (`party-mismatch`); the extension
     is the commitment's (`commitment-mismatch`); a known extension declares the step type and lets
     this role sign it (`commitment-mismatch`). When the extension is unknown, `not_checked` gets
     `step[<record_id>].extension_not_known`.
- [step.rs](../../../../crates/roym_core/src/step.rs#L189): take the part of `check_step` that needs
  no `data` out as `check_step_type(registry, ext, step_type, role) -> Result<Option<&StepType>,
  StepError>`. `check_step` calls it. `later.rs` calls it too.
- [types.rs](../../../../crates/roym_core/src/presentation/types.rs#L107): `PresentationView` gets

```rust
pub snapshot: Option<SnapshotView>, // { record_id, seq, state: AgreementState, issued_at_secs }
pub failures: Vec<FailureView>,     // { record_id, issuer, commitment_id, reason, issued_at_secs }
pub steps: Vec<StepView>,           // { record_id, issuer, commitment_id, role, step_type, issued_at_secs }
```

- `calculate_max_disclosures` does not change (D-G1a-11).

Tests: T11, T12, T13.

**S10. `deal.present`.**

- [present_ops.rs](../../../../crates/roym_transaction/src/app/present_ops.rs#L47): `PresentInclude`
  gets `failures: bool` and `steps: bool`, default `false`.
- For failures, read the `LEDGER` row at `failure_id(agreement, commitment_id)` for each commitment
  of the terms. For steps, read the `STEPS` rows with the filter `{ "agreement": … }`. Put both in a
  new file `present_ops/later.rs`.
- Leave out a step whose state is `SendState::NotSent`: the other party never got it. Use the same
  order as `step.list`
  ([step_ops.rs](../../../../crates/roym_transaction/src/app/step_ops.rs#L373)).

Tests: T14, T20. The shapes `deal_present.json` and `deal_verify_presentation.json` can change.

### Stage 4: the rules (S11 to S13)

All of it is pure code in a new module `crates/roym_core/src/reputation.rs`. Nothing calls it before
G1b, except the tests.

**S11. `reputation/proof.rs`: proof of formation and fault.**

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ProofError {
    AgreementNotProved,  // "agreement-not-proved"
    QuoteNotAllowed,     // "quote-not-allowed"
    SnapshotNotWriter,   // "snapshot-not-writer"
    SnapshotIncomplete,  // "snapshot-incomplete"
    NotReceivedInvalid,  // "not-received-invalid"
}

/// Checks that a verified presentation proves that the deal formed.
pub fn check_proof(view: &PresentationView) -> Result<(), ProofError>;

/// The later of the two receipt halves' signing times. `None` without both halves.
pub fn formed_at_secs(view: &PresentationView) -> Option<u64>;

/// The signing time of the snapshot when the writer signed it and every commitment is final.
pub fn final_snapshot_at_secs(view: &PresentationView) -> Option<u64>;

/// The DID a failed commitment counts against: the signer of its failure record.
pub fn fault_of<'a>(view: &'a PresentationView, commitment_id: &str) -> Option<&'a str>;
```

`check_proof`, in this order:

1. `view.deal.quote_checked` is true: `QuoteNotAllowed`.
2. `view.records` does not hold two `agreement-receipt` records: `AgreementNotProved`. The verifier
   already refuses two halves of one role and two halves that disagree. So two halves are one from
   each party, over the same agreement and terms.
3. With a snapshot: `view.writer` is not `Checked`: `SnapshotNotWriter`. A commitment has no `state`:
   `SnapshotIncomplete`. The state is `NotFormed`: `AgreementNotProved`.

`fault_of` returns the issuer of the failure record. It returns `None` when there is no such record,
or when a snapshot gives that commitment a state other than `failed`. For a failed `eep-return` with
`eep-claimed`, the only allowed signer is the receiver, who is the EEP's issuer. So the second
sentence of RP-32 follows from the check in S9.

**S12. `reputation/not_received.rs`.**

```rust
pub struct NotReceivedInput<'a> {
    pub view: &'a PresentationView,
    /// Versions the caller has verified.
    pub eep_versions: &'a [EepPayload],
    pub publisher_did: &'a str,
    pub received_at_secs: u64,
}

pub fn check_not_received(
    input: &NotReceivedInput<'_>, commitment_id: &str,
) -> Result<(), ProofError>;
```

Refuse when the publisher is not a party, when the commitment is unknown, when the publisher gives
the commitment itself, or when the record holds the publisher's own signature that it received it
(D-G1a-9). Then the state decides:

| State in the snapshot | Accepted when |
| --- | --- |
| `claimed`, `ended-unconfirmed` | always |
| `fulfilled`, `acknowledged`, `issued` | the publisher is not the writer, and there is no EEP version of the commitment signed by the other party |
| `cancelled`, `failed` | the publisher is not the writer |
| `promised`, `payment-requested`, or no snapshot | the record holds the subject's giver half of the commitment, or `received_at_secs > formed_at + TRACK_WINDOW_SECS` |
| `closed`, `reinstated` | never |

Write the `match` over `Option<CommitmentState>` with no `_` arm, so a new state must be decided
here.

To tell a confirmation from a payment request, find the record type in `view.records` by record id.

**S13. `reputation/windows.rs`.**

```rust
pub const OPINION_WRITE_SECS: u64 = 14 * 24 * 60 * 60;
pub const OPINION_RESOLUTION_SECS: u64 = 7 * 24 * 60 * 60;
pub const OPINION_CAP_SECS: u64 = 365 * 24 * 60 * 60;

/// What the home exchange stored about one party of a deal. Receive times.
pub struct PartyTimes { pub first_opinion_at: Option<u64>, pub final_at: Option<u64> }

pub struct DealTimes {
    pub seen_at: u64,
    pub formed_at: u64,
    pub quote_author: PartyTimes,
    pub counterparty: PartyTimes,
}

impl DealTimes {
    pub fn cap(&self) -> u64;
    pub fn write_end(&self, role: DealRole) -> u64;
    pub fn may_write(&self, role: DealRole, now: u64) -> bool;
    pub fn reveal_at(&self) -> Option<u64>;
    pub fn resolution_end(&self) -> Option<u64>;
}

/// The extra rule for an author's first opinion.
pub fn first_opinion_in_time(
    other_party_wrote: bool, carried_final_signed_at: Option<u64>, now: u64,
) -> bool;
```

- `cap` = min(`seen_at`, `formed_at`) + 365 days.
- `write_end(X)` = min(`final_at(X)` + 14 days, `cap`), or `cap` with no `final_at(X)`.
- `may_write(X)` = `seen_at <= now < write_end(X)`.
- `reveal_at`: with no opinion, `None`. With both, the later of the two times. With only X's, the
  later of X's time and `write_end` of the other party.
- `resolution_end`: `None` with no reveal. With no `final_at` from either party, `cap` + 7 days. Else
  min(max(`reveal_at` + 7 days, first `final_at` + 7 days), `cap` + 7 days).
- `first_opinion_in_time` is false only when the other party wrote nothing, the carried snapshot is
  final, and `now` is more than 14 days after its signing time.

Use `saturating_add`. The names start with `OPINION_` because `transition::RESOLUTION_WINDOW_SECS` is
another window. The rule for the writer's `final_at` ("from anyone") is about which time to store,
so it belongs to G2. Say this in the comment of `final_at`.

Tests: T15 to T19, T22.

### Stage 5: show it and close (S14)

- Extend [81-roym-eep-demand.spec.ts](../../../../crates/substrate/tests/e2e/demo/81-roym-eep-demand.spec.ts#L198):
  Bob's last step also expects `.quote-exchange-check` to be visible, with the text of
  `quote-exchange-same`. Alice asked for the lesson through Bob's exchange, and Bob's node set the
  home exchange of that deal. Both nodes hold it.
- Add the two-node test (T23), the parity scenario (T20) and the documents (sections 8 and 9).
- Do the import pass, run `cargo dupes report` over the changed files, then run `mise run verify` as
  a background job, with no `--skip`.

## 7. Tests and checks

### 7.1 Tests

Put new unit tests in new files. `presentation/tests.rs` has 754 lines, `tests/eep/demand.rs` 732 and
`eep/tests.rs` 719.

| # | Test | Where | Proves |
| --- | --- | --- | --- |
| T1 | `deal_category`: a child code gives its group; a group gives itself; an unknown first code gives `None` even when the second is known; an empty list gives `None`; every code of the base taxonomy gives a group | `category/tests.rs` | RP-3 |
| T2 | `category` stays visible after `conceal` and comes back after `reveal`; a bad form is refused in `DealTerms` and in `SignedTerms`; a well-formed unknown code is accepted | `deal/sd/tests.rs` or a new file | RP-3 |
| T3 | `terms_from_offering` sets the category; `same_terms` is false when only the category differs | `as_listed/tests.rs`, `as_listed_terms.rs` | RP-3 |
| T4 | `quote.set` sets the category for an enquiry, a bid and a demand, and none with no intent or no catalog row; for a demand the demand's intent wins over `terms.intent_id`; a failed catalog read refuses with `category-read-failed` and signs nothing; an input `category` is refused. An enquiry with an intent id and an input with none: the quote has the id, the category and the home exchange. An input id wins over the enquiry's. An enquiry id that is unknown, or is a want, is not copied, and the quote is still sent. | new `app/tests/category.rs`; the Hub's size line in `quote_form` tests | RP-3 |
| T5 | `transaction.bids`: `category-differs` for the held version; no such notice when the bid answers an earlier version | `app/tests/want_bids.rs` | RP-3 |
| T6 | An as-listed quote with another category is not accepted and shows `terms-differ` | `app/tests/accept.rs` | RP-3 |
| T7 | `demand.get` returns `issued_in` on both sides for an issued EEP, a split part, and a part of a part; none when version 1 or a parent is missing; a cause loop ends | new `obligation/src/app/origin/tests.rs` | RP-45 |
| T8 | A demand quote carries the issuing deal's exchange; none when that deal had none; none and a warning when the deal is not held; an input `home_exchange` is refused | new `app/tests/eep/demand_home.rs` | RP-45 |
| T9 | Every row of the table in D-G1a-5, and each "no" case under it: no row, one half only, unknown commitment, a commitment that is not `eep-issue`, a giver who is not the EEP's issuer. Among them: an old formed deal of the same two people with no EEP in it gives `not-checked`, not `same`. | `quote_ops/checks/tests.rs` and `demand_home.rs` | RP-45 |
| T10 | The holder's row stores `checks` and the thread shows them; the issuer's own card has none; a new version replaces an old result; with two versions, only the newest card has `checks` and `price_check`; a quote that differs makes no agreement by itself | `demand_home.rs` | RP-45 |
| T11 | A presentation with a failure and two steps verifies, and the view lists them | `presentation/tests/later.rs` | RP-6 |
| T12 | Each refusal of S9: another deal, another conversation, unknown commitment, wrong signer, wrong reason, two failures for one commitment, the same step twice, wrong role, other extension, unknown step type | the same | RP-6 |
| T13 | An unknown extension adds a `not_checked` line; a disclosure of a step's `data` is refused; a snapshot with one commitment twice is refused | the same | RP-6 |
| T14 | `deal.present` with `failures` and `steps` returns the stored records and verifies; the default returns neither; a `show` path to step data is refused; 65 records give `record-count` | new `app/tests/present_later.rs` | RP-6 |
| T15 | `check_proof`: one case for each code, and the order when a record has two faults | `reputation/tests/proof.rs` | W1 |
| T16 | Windows, with the boundary second of each end: no final proof, one, both; both opinions, one, none; a deal first seen years later has no open window; a later `final_at` never moves `reveal_at` or `resolution_end` into the past | `reputation/tests/windows.rs` | W2 |
| T17 | `check_not_received`: a table of every state and no snapshot × publisher is the writer or not × with and without the giver's half × 30 days and 30 days plus 1 second; the publisher's own confirmation in each state; an EEP version signed by the other party blocks only `fulfilled`, `acknowledged` and `issued`; a payment request does not block | `reputation/tests/not_received.rs` | RP-12 |
| T18 | Unit: for an `eep-return` deal with a claimed, unconfirmed delivery, `check_not_received` accepts and `eep::resolve` still gives `Close`. Service: the same deal through `transaction` closes the EEP. First look for an existing test in `eep_return/tests.rs` that shows this. If there is one, name it in the RP-14 row. | `not_received.rs`, `eep_return/tests.rs` | RP-14 |
| T19 | `fault_of`: `reservation-lost` gives the giver; `eep-claimed` on an `eep-return` gives the EEP's issuer; a failed state with no record gives `None` | `reputation/tests/proof.rs` | RP-32 |
| T20 | Parity: `deal.present` with a failure and a step, then `deal.verify-presentation`, give the same answer in both builds | `dual_build_parity/disclosure.rs` | both builds |
| T21 | Hub: each line of the S8 table; the label replaces the short address; no line without `checks`; the bid notice | `quote_checks.test.ts`, `wants.test.ts` | RP-45, RP-3 |
| T22 | An evidence payload with 16 commitments, both halves, a complete snapshot and one receiver half for each commitment is signed and stays under `MAX_PAYLOAD_BYTES`; with 8 EEP versions it still fits. Use DIDs and delegation certificates of real size. Print the byte count and write it in the RP doc if it differs from the table there. | `reputation/tests/size.rs` | the size rule |
| T23 | Two nodes: a deal with a home exchange issues an EEP, the holder sends a demand, the issuer quotes; the quote names that exchange and the holder's thread says `same`. In the existing test, whose deal has no exchange, the holder's thread says `none`. | `roym_eep_demand_e2e.rs` | RP-45 |
| T24 | Story 81 shows the line | `demo/81-roym-eep-demand.spec.ts` | the visible path |

For T23, the fixture's deal has no exchange. Build a second one, on the issuer's node first:

1. `establish_synorg`, then `credential.issue` to the owner. The exchange admits only members, and
   the owner is not one without a credential. `set_up` in
   [roym_friend_exchanges_e2e.rs](../../../../crates/substrate/tests/roym_friend_exchanges_e2e.rs#L34)
   shows both calls.
2. [`publish_offering_to`](../../../../crates/substrate/tests/common/roym_match.rs#L75) with the
   issuer's own exchange, `node.dids["exchange"]`, and a category that the exchange lists. It calls
   `exchange.publish-to-source` and returns the intent id. Do not use `exchange.publish`: it writes
   no `published_to` row, and without that row the deal gets no home exchange.
3. An enquiry from the holder with that `intent_id`, and `found_at` set to the same exchange DID.
4. `issue_eep_to_holder` with that enquiry. It sends quote terms with no `intent_id`, as the Hub
   does, so this test also proves that the node takes the id from the enquiry. Do not add an
   `intent_id` to its terms, and do not copy the function.

For T22, the `evidence` record type does not exist yet. Build its payload as JSON with the fields of
"Records" in the RP doc, and sign it as a test record type.

### 7.2 Checks

- `mise run verify`: every gate passes, no `--skip`.
- `mise run build:roym` before the parity run. The run must report 0 skipped scenarios.
- `mise run demo` for story 81.
- `python3 .github/scripts/check-planning-refs.py` on the diff.

### 7.3 How this plan uses earlier reviews

M08G has no reviews yet. These findings are from M08F.

| Earlier finding | Here |
| --- | --- |
| Golden files forgotten (F4 R16) | S6, S9 and S10 name the shape files |
| A test that does not prove its claim (F4 R10) | read 7.1 again before you fill a Test cell in the RP doc |
| Lost comments that say why, when code moves (F3 R3) | S2, S5 and S9 move code. Keep each comment. |
| Long `::` paths in added code (F3 R7, R12) | the import pass in S14 |
| Files near 800 lines not seen in the plan (F3 P8, F4 P15) | section 7.4 |
| Size stops passed without asking (F4 R18) | section 7.4 |
| A true backlog row deleted (F3 R11) | section 8: add only; the row about "No Hub screen shows a deal" stays |
| A change doc set to `done` too early (F4 R11) | section 9 |

### 7.4 Size

| File | Lines now | Plan |
| --- | --- | --- |
| `roym_transaction/src/app/quote_ops.rs` | 787 | S2 moves about 75 lines out first |
| `roym_transaction/src/app.rs` | 738 | one field |
| `roym_obligation/src/app/store.rs` | 688 | nothing; the walk is in `origin.rs` |
| `roym_core/src/presentation/verify.rs` | 687 | two variants and two arms; the rest is in `later.rs` |
| `roym_core/src/method/obligation.rs` | 649 | one small struct and one field |
| `roym_transaction/src/app/tests/eventlog.rs` | 799 | one line, and no more |
| `roym_core/src/eventlog/tests.rs`, `statement/tests.rs` | 781, 780 | two lines, one line |
| `roym_web/tests/dual_build_parity/{helpers,profile,transaction}.rs` | capped | nothing added |
| functions `set_at`, `partition_and_check_deal`, `file_demand_quote` | 95, 94, 93 | S2, S9 and S8 take a helper out before they add code |

| Component | Baseline (S0) | Stop |
| --- | --- | --- |
| `exchange` WASM | 2 754 826 | no more than 2 682 bytes over the baseline. That is the room under the accepted limit of 2 816 120. |
| `transaction` WASM | 3 363 825 | baseline plus 5 % |
| `obligation` WASM | 2 076 220 | baseline plus 2 % |
| `web` WASM | 314 201 | baseline plus 1 % |
| `conversation` WASM | 1 055 878 | baseline plus 1 % |
| `profile` WASM | 774 084 | baseline plus 1 % |
| `catalog` WASM | 1 632 212 | baseline plus 1 % |
| `scheduling` WASM | 702 649 | baseline plus 1 % |
| `membership` WASM | 934 483 | baseline plus 1 % |
| `inbox` WASM | 802 376 | baseline plus 1 % |
| Hub main script, `gzip -9` | 104 166 (103 952 in M08F) | 112 640 |

The baseline is a `mise run build:roym` of `ffe04009` on macOS, before any
source change. The "after" sizes come from the same build folder.

`transaction` grows because it now contains the base taxonomy (a 6 666-byte file and its parser).
`exchange` should hardly change, because it does not call the new code. If a component passes its
stop, stop and ask the owner. Use one build folder for "before" and "after".

## 8. Deferred backlog

Add to [deferred-backlog.md](../../deferred-backlog.md):

| Row | Reason | Target |
| --- | --- | --- |
| **The category of a plain enquiry's quote is not checked** | The customer's node does not keep the offering, and the customer can edit the enquiry's categories. A changed node could sign another category. Source: `quote_ops/node_terms.rs`. | TBD |
| **The Hub does not show the warnings of `quote.set`** | When the issuer's node does not hold the deal that issued an EEP, the quote has no home exchange and only the API answer says why. The same is true today for a failed `exchange.published-to` read. | TBD |

Keep the rows "No Hub screen shows a deal to a third party" and "No grant to show a deal's hidden
fields". Both stay true. The notice for enquiries before Accept (RP-44) needs no row: G1c has it.

## 9. Living docs and change docs at close-out

| Document | Change |
| --- | --- |
| [system-architecture.md](../../../system-architecture.md#L1233) | the `quote` row and the `agreement-receipt` row: visible `home_exchange` and `category`; what a presentation can carry |
| [developer-guide.md](../../../developer-guide.md#L2980) | `deal.present` with `failures` and `steps`; the new view fields; `category` and its refusal; who sets `home_exchange` for a demand; `issued_in` in `demand.get`. In the text about [`quote.set` for an enquiry](../../../developer-guide.md#L2968): the node takes `intent_id` from the enquiry when the input has none and the own catalog holds that offering; so a slot of another offering needs that offering's id in `terms.intent_id`, else `slot-not-in-offering`; `category-read-failed` |
| [roym-integrated-experience-spec.md](../../../roym-integrated-experience-spec.md) | the exchange line on a quote that answers a demand; the bid notice |
| [system-requirements-spec.md](../../../system-requirements-spec.md) | only if a sentence about terms or demands is now incomplete; search for "home exchange" and "demand" |
| [TERMINOLOGY.md](../../../TERMINOLOGY.md) | "Deal category" and "Issuing agreement". "Not received", "writing window" and the other evidence words wait until a person can use them (G1b, G2). |

Living docs cite no change doc and no slice.

- **RP doc:** fill the Test cells of RP-3, RP-14, RP-32 and RP-45. For RP-6 and RP-12, name the unit
  tests and say that G1b does the rest. Tick the G1a task. Write the deviations of section 2.3. The
  status stays `draft`. Add story 81 to `demo:` and the touched living docs to `living-docs-touched`.
- **AG doc:** add the `category` row to the terms table, the word in "What is hidden", the two record
  types in "Showing a deal to a third party", and the deviations. The status stays `done`.
- **OB doc:** the demand quote's home exchange in the demand steps, and the deviations. The status
  stays `done`. Story 81 is already in its `demo:` list.
- **`status.md`:** the G1a row, with the measured sizes.

## 10. Exit criteria

- [ ] Every test of section 7.1 exists and passes, and each Test cell names a test that proves it.
- [ ] `mise run verify` passes with no `--skip`, after a fresh `mise run build:roym`.
- [ ] Every row of section 4 is true, and the diff has no other behaviour change.
- [ ] `eep/resolve.rs`, `deal/transition.rs` and `progress.rs` are not changed.
- [ ] The size table is filled, and no stop is passed without the owner's answer.
- [ ] The owner's answers are recorded in section 2.1, and in the RP doc where they change a rule.
- [ ] Sections 8 and 9 are done.

## 11. What G1a does not do

- No `evidence`, `opinion`, `response`, `withdrawal`, `final-proof` or `exchange-receipt` record, and
  no change to `RECORD_TYPES` or `CARD_TYPES` (G1b, G2, G3).
- No code in `exchange`, no wire method, no send queue, no stored receive times (G1b, G2).
- No `eep_records` checks, no `snapshot-missing`, and no code that builds an evidence record or drops
  EEP records that do not fit (G1b).
- No form to publish an outcome, no "opinions will be published at …" notice, no warning that the
  exchange's owner is the other party, and no change to an as-listed quote without a home exchange
  (RP-44, G1c).
- No change to what a dispute does to an EEP. A claimed delivery still closes it.
- No Hub screen for `deal.present`, and no `roymctl` command.
