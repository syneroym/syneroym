# M08G slice G1c — Evidence in the Hub: implementation plan

**Reader:** the developer who builds this slice, and the reviewers of the plan and the code.

**Goal:** a person can publish the outcome of a deal from the Hub, answer the other party's record,
take their own record back, and read published records with labels that say who signed what. Before
they accept a deal, they see where opinions about it will be published and who runs that place.

Base: `main` at `15951cea`, which has G1a and G1b. The line numbers below are from that commit.
Branch: `feat/m08g-g1c-hub-evidence`. Written 2026-12-28 by Claude Opus 5.6.

## 0. Read first, and the rules

- `AGENTS.md`, all of it. The rules this slice touches most:
  - Functions have at most 100 lines. Match arms have about 10. Rust files have at most 800 lines.
    Section 7.4 lists the files that are close to a limit.
  - Imports: types by `use`, functions through their parent module. Search your added lines for long
    `::` paths before each commit.
  - Comments say why. They never name a plan, a slice, an `RP-` id, a question or a review finding.
    They never name a size rule. Run `python3 .github/scripts/check-planning-refs.py`.
  - No fixed port number in any test. E2E files read ports from the harness.
  - The ratchet, demo, living-docs and deferred-backlog rules.
- [session-strategy.md](../../session-strategy.md), [task.md](task.md),
  [ADR-0032](../../../decisions/0032-disclosure-of-deal-evidence.md),
  [ADR-0030](../../../decisions/0030-signed-message-origins.md) decision 10 (what a forward of a signed record carries).
- The reputation change doc, called **the RP doc** here:
  [roym-reputation/change.md](../../changes/roym-reputation/change.md). Read "Not received",
  "Evidence at the home exchange", "The local side" and "The reader's labels".
- The value exchange overview, called **the VX doc**:
  [roym-value-exchange/change.md](../../changes/roym-value-exchange/change.md). Rows VX-38, VX-39,
  VX-52, VX-53 and VX-55.
- The membership change doc, called **the EM doc**:
  [roym-exchange-membership/change.md](../../changes/roym-exchange-membership/change.md). Row EM-28.
- The developer guide, [the evidence methods](../../../developer-guide.md#L2027): inputs, answers and
  every refusal code.

`task.md` names exactly these three change docs for G1c. There is no other.

### Terms used in this plan

| Term | Meaning |
| --- | --- |
| **Home exchange** | The exchange a deal belongs to: `terms.home_exchange`, the routing id of an `exchange` service. |
| **Evidence record** | A signed record in which one party (the *publisher*) shows how a deal with the other party (the *subject*) ended. |
| **Response** | The subject's signed answer to an evidence record. It can be replaced, not withdrawn. |
| **Withdrawal** | The publisher's signed statement that it takes its evidence record back. The record stays visible with a label. |
| **Snapshot** | The *writer's* signed report of every commitment's state. The writer is the quote author. |
| **Half** | One party's signature on one commitment. The giver's half is a claim ("done"). The receiver's half is a confirmation ("I got it"). |
| **EEP** | A signed promise with a face value. It has *versions*. |
| **`found_at`** | A field of an enquiry: the exchange where the asker found the offering. |
| **As listed** | The buyer agrees to the offering's own terms in advance. The buyer's node then accepts a matching quote by itself. |
| **Lazy chunk** | A script file of the Hub that the browser loads only when a screen needs it. |

## 1. What G1c does, in one paragraph

G1b built the store and the node methods for evidence. G1c builds the screens. The deal panel in
**Messages** gets a "Publish the outcome" part: a form with one "I did not receive this" checkbox for
each commitment the rule allows, the state of the sent records, a way to answer the other party's
record, and a way to withdraw. A new list shows the records published about a person at one exchange.
Every line in it says who signed it. Before **Accept**, a notice names the exchange where opinions
will be published and the owner of that exchange. The node changes little: one new local read method
in `transaction`, and one stricter rule for as-listed deals. The `exchange` service does not change.

## How this is shown to an end user

- You get an offer in **Messages**. Above **Accept**, a line says: "Opinions about this deal will be
  published at Garden Guild, run by …". If the other person runs that place, the line warns you.
- After the deal is made, press **Publish the outcome**. You see each thing the other person had to
  give. Tick "I did not receive this" where it is true. Then press **Publish**.
- The screen first says "Waiting to send", and later "Published".
- The other person sees your record under the same deal. They can write an answer. It stands next to
  your record.
- You can take your record back and choose a reason. It stays visible, marked as taken back.
- Press **Records about this person** to see what others published there. Each line says who signed it,
  for example "The giver says done" beside "The receiver says not received".

Opinions with a rating come in G2. The full view from three sources comes in G4.

A developer can see it work:

- `mise run demo` runs the new story 96: publish, answer and withdraw between two nodes.
- `roym transaction.outcome '{"agreement":"<record_id>"}'` shows the state of this node's records about
  a deal, and which commitments may be listed as not received.
- `cd crates/roym_web/ui && npm test` runs the tests of every sentence in section 5, D-G1c-6.

## 2. Points for the owner

### 2.1 Questions

All six are answered. The owner accepted the recommendations of Q1 to Q5 on 2026-12-28, and answered Q6
the same day.

**Q1. What happens to the Forward button on a quote card?**

RP-2 says: the forward actions to a third person send "no disclosures and no quote". Today the quote
card has a Forward button ([messages.ts](../../../../crates/roym_web/ui/src/screens/messages.ts#L747)).
It sends the signed quote with every hidden field still hidden. It shows a warning first. So the "no
disclosures" part is true today, and the "no quote" part is false. ADR-0032 says a quote is not part
of evidence, because its `answers` field can lead a reader to the public want. It also says that
ADR-0030 decision 10, which allows the quote forward, stays as it is.

- (a) Remove the button from the quote card. Keep the node method and keep drawing a quote that
  somebody forwards to you. The ADR stays true: the wire format still allows it.
- (b) Keep the button with its warning, and read RP-2 as "`deal.present` only". Then RP-2's text must
  change.

Recommendation: **(a)**. The receiver of such a forward sees two DIDs, a currency and "the amounts are
hidden". That helps nobody, and it can lead to the want with its place and budget. It costs a part of
demo story 50, which must be cut.

**Decided 2026-12-28, owner:** (a).

**Q2. Where does a person read evidence before G4 builds the full view?**

The task line asks for "labels on records". Labels need a place where records are drawn.

- (a) The deal panel shows the two records of this deal. A button under it opens a list with every
  record about the other person at this deal's home exchange: totals, disputed first, pages.
- (b) The deal panel only. A reader who is not a party sees nothing until G4.

Recommendation: **(a)**. The list uses the same card, so it costs about 150 lines. It also finishes the
Hub part of RP-10 and closes the backlog row about repeated records. G4 puts the same list into its
third column.

**Decided 2026-12-28, owner:** (a).

**Q3. An offering opened as a page loses the exchange where it was found. Fix it here?**

I found this while reading. In a search result, **Open** and **Open shop** go to the Shop tab without
the exchange ([hit_card.ts](../../../../crates/roym_web/ui/src/exchanges/hit_card.ts#L138),
[exchange_browse.ts](../../../../crates/roym_web/ui/src/shop/exchange_browse.ts#L41)). **Ask** and
**Agree as listed** on that page then send no `found_at`. So the deal has no home exchange, and nobody
can ever publish anything about it. The same offering works when the buyer presses **Ask** in the
result itself.

- (a) Fix it in G1c: carry `foundAt` through the Shop tab. About 40 lines.
- (b) A backlog row. Then most deals from the offering page show "opinions about this deal cannot be
  published".

Recommendation: **(a)**. Without it the new notice says the wrong thing for the normal way to buy.

**Decided 2026-12-28, owner:** (a).

**Q4. When does the Hub ask who runs the home exchange?**

The name and the owner come from `exchange.probe-info`, a live call to that exchange. That exchange
sees that this node asked. It does not see why.

- (a) By itself, when a card with an open **Accept** is drawn, once for each exchange while the page is
  open.
- (b) Only when the person presses "Who runs this exchange?".

Recommendation: **(a)**. RP-44 says the Hub warns before Accept. A warning behind a button is one that
most people never see. Accept is never blocked: when the exchange does not answer, the line says
"we could not check who runs it".

**Decided 2026-12-28, owner:** (a).

**Q5. The demo story.**

- (a) A new story 96 on two nodes: Alice buys from Bob through Bob's exchange, publishes "I did not
  receive this", Bob answers, Alice withdraws. G2 adds opinions to it and G4 adds the view.
- (b) Extend story 50, which has the deal already.

Recommendation: **(a)**. Story 50 is long, and the sends wait for a timer that runs each minute. The
new story needs about 3 to 5 minutes.

**Decided 2026-12-28, owner:** (a).

**Q6. One PR or two?**

- (a) One PR, in the stages of section 6.
- (b) Two: first the notice before Accept with the node rule (stages 1 and 2), then the form, the
  records and the story (stages 3 to 5).

Recommendation: **(b)**. Each part works alone and is about half of the work.

**Decided 2026-12-28, owner:** one PR is a suggestion, not a rule; use two when that is more reliable. This
plan uses **(b), two PRs**, for three reasons:

- PR 1 changes when a deal forms by itself (B1, B8). A mistake there is easier to find, and to take back,
  without the new screens in the same diff.
- PR 2 is mostly wording that must be exactly right (D-G1c-6). It gets a review of its own.
- The implementer can start PR 2 in a fresh session, from `main` with PR 1 merged.

The cost is a second `mise run verify` and a second review.

### 2.2 Points found while reading

1. **No Hub code calls `deal.present`.** Its callers are tests and the developer guide. So the half of
   RP-2 about `include.quote = false` has nothing to change until G4 part 1 builds the screen that
   shows a deal to a third person. G1c writes this in the RP doc, and RP-2 stays open for that half.
2. **A person cannot see the state of what they published.** `transaction.publish-outcome` answers the
   state once. After that, no owner method gives the rows of a deal: `exchange.reputation-sends` does
   not know the deal. So G1c adds the read `transaction.outcome` (D-G1c-2).
3. **The buyer publishes the seller's report too.** The newest snapshot of the writer goes into the
   record of either party ([evidence.rs](../../../../crates/roym_transaction/src/app/outcome_ops/evidence.rs#L67)).
   It becomes public. The form must say so.
4. **There is no search by deal.** `exchange.evidence` answers by subject only. To find the other
   party's record about me, the Hub reads the pages about me and looks for the publisher. D-G1c-7
   sets the limit.
5. **A redraw of the chat removes open forms.** A new event draws the thread again, unless an element
   from `OPEN_WORK` is open ([messages.ts](../../../../crates/roym_web/ui/src/screens/messages.ts#L63)).
   The new forms must be in that list, or half-written text is lost.
6. **No event tells the Hub that a send was accepted.** The states change in `transaction.drive`. The
   bids screen calls the drive before it reads
   ([bids.ts](../../../../crates/roym_web/ui/src/wants/bids.ts#L90)). The outcome part does the same.
7. **An as-listed deal can now stop where it went on before.** When the buyer found the offering at an
   exchange and the seller's quote names none, the buyer must press Accept. This also happens when the
   seller's node could not read its own list of publications
   ([home.rs](../../../../crates/roym_transaction/src/app/quote_ops/home.rs)). RP-44 asks for this.
8. **The name and the owner of an exchange are its own statement.** The Hub shows the person's own
   label first when there is one, and shows the owner's DID beside the name.
9. **`deal-not-formed` needs only the two halves.** A person can publish before the work is done. The
   30-day rule of RP-12 (c) protects the other party, and the label says "may not be due yet".

### 2.3 Deviations the implementer writes

All in the RP doc, "Deviations":

- `transaction.outcome` is a new local method. "The local side" does not list it.
- RP-2: `deal.present` has no Hub caller yet (point 1), and the owner's answer to Q1.
- RP-44: the notice names the exchange in every case, also when it is the one the person found the
  offering at. The text asks for it only when the two differ.
- RP-10: the Hub part comes in G1c for evidence.
- The owner's answers to Q1 to Q6.

The EM doc gets one line in "Deviations" under EM-28: an as-listed quote with no home exchange is no
longer accepted by itself when the enquiry has `found_at`. EM-28's Test cell names two tests that S1
renames. The VX doc has the same test name in row VX-52. Change both names. No other change there.

## 3. What G1c meets

### 3.1 Criteria, per change doc

**RP doc** — this doc defines all of these.

| Criterion | What G1c does | Tests |
| --- | --- | --- |
| RP-2 | no quote and no disclosures in any forward action of the Hub. `deal.present`: G4 part 1. | T12 |
| RP-4 | the label "the writer sent no progress report" | T6 |
| RP-5 | the label "changed on <date>". Opinions: G2. | T6 |
| RP-7 | the Hub label: trusted, unknown authority, no credential. Opinions: G2. | T6 |
| RP-8 | the label "written for an earlier version", and the form to answer | T6, T9 |
| RP-10 | the totals, and disputed first (Q2). Opinions by rating: G2. | T10 |
| RP-13 | the words for each commitment | T5 |
| RP-44 | the notice, the warning about the owner, and the as-listed rule. "Before writing an opinion": G2. | T1, T7, T8, T9 |
| RP-45 | the notice before Accept on a demand quote. The rest is met since G1a. | T7 |

**VX doc.** VX-38, VX-39, VX-52, VX-53 and VX-55 are refined by the RP rows above. G2 and G4 finish
them. The VX doc's M08G row stays open.

**EM doc.** No new criterion. EM-28 stays true: which quotes name a home exchange does not change.

### 3.2 Schema versions

No change. No new collection and no new stored field.

## 4. Behaviour-change audit

Everything not in this table stays the same.

| # | Change | Who notices | Callers checked |
| --- | --- | --- | --- |
| B1 | An as-listed quote with no home exchange is not accepted by itself when the enquiry has `found_at`. It is `Shown` with the reason `terms-differ`, as for another exchange. | buyers; the Messages screen shows Accept | `same_terms` has one caller, [accept.rs](../../../../crates/roym_transaction/src/app/as_listed_ops/accept.rs#L111). Tests: `home_exchange.rs:199`, `as_listed_terms.rs:384`. Not affected: `roym_as_listed_e2e.rs` and parity `as_listed.rs` send no `found_at`. Demo stories 50 and 70: see S0. |
| B2 | New local method `transaction.outcome`. Refused with `-32013` off the node, like every `transaction` method. | the Hub, `roymctl` | the router's `transaction.` prefix row already covers it |
| B3 | A notice stands above **Accept** in Messages, in the bid list and in the as-listed panel. | everyone who accepts | e2e files that click `.accept-quote-button`, `.want-bid-accept` and `.as-listed-send` find them as before: no class changes |
| B4 | The Hub calls `exchange.probe-info` when it draws that notice (Q4). | the home exchange sees one call for each page load | today's callers: `synorg_friends.ts:100`, `wants/friends_line.ts:35`, `exchanges.ts:190`. It is an owner method; no wire method is new. |
| B5 | The line of the bid list for `home-exchange-not-published` stays, and the notice of B3 stands under it. The bid is still kept. | wanters | [bids.ts](../../../../crates/roym_web/ui/src/wants/bids.ts), `wants.test.ts`, story 91 |
| B6 | The line of a demand quote (`.quote-exchange-check`) stays word for word, and the notice of B3 stands under it. | EEP holders | story 81 checks its text |
| B7 | The quote card has no Forward button (Q1). | everyone | `messages.ts:747`; story 50 lines 129 to 155; `record_forward.test.ts`. Received quote forwards are still drawn. `conversation.forward-record` does not change. |
| B8 | An enquiry from the offering page or the shop carries `found_at` (Q3). So the seller's node can set the home exchange. | sellers and buyers | `openTab("shop", …)`: hit_card.ts:146 and :153, exchange_browse.ts:51, matches/screen.ts:265. A shop opened by hand still sends none. |
| B9 | The deal panel has a part "Publish the outcome". | both parties | e2e helpers use `.agreement-panel` and `.agreement-commitments-list`; both stay |

B1 and B8 meet: after B8 more as-listed taps carry `found_at`. The seller's node then sets the home
exchange when it has a live publication there. When it has none, B1 stops the automatic accept. That
is the wanted result, but it is the change most likely to surprise.

## 5. Decisions this plan makes

**D-G1c-1. The `exchange` service does not change.** Its WASM is 12 743 bytes under its stop. Every
read this slice needs exists: `exchange.probe-info`, `exchange.read-evidence`, `exchange.sources`.

**D-G1c-2. `transaction.outcome { agreement }` is one local read.** It answers:

```rust
pub struct OutcomeStatusOutput {
    pub home_exchange: String,
    /// The other party of the deal.
    pub other_did: String,
    /// At most one row for each kind. No signed text.
    pub records: Vec<OutcomeStatus>,
    /// The commitments that a record made now may list as not received.
    pub may_list: Vec<String>,
    /// Why a record made now would be refused.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
}

pub struct OutcomeStatus {
    pub kind: OutcomeKind,
    pub state: OutcomeState,
    pub record_id: String,
    pub code: Option<String>,
    /// The version that the exchange holds, when it is not `record_id`.
    pub stored_record_id: Option<String>,
    pub already_withdrawn: bool,
    pub updated_at_secs: u64,
}
```

- It writes nothing and signs nothing. It uses `load_deal`, so it answers `deal-not-formed` and
  `no-home-exchange` as the three writes do.
- **`may_list` comes from the Rust rule.** The Hub never decides it. Take the commitments that the other
  party gives. Build the payload once with all of them in `not_received`, so that every claim is in it.
  Run `check::check_deal` and `eep_records::check_eep_records`. Then call
  `not_received::check_not_received` for each id, and keep the ids that pass.
- When `check_deal` refuses (for example `snapshot-missing`), `may_list` is empty and `refused` has the
  code. The read itself does not fail, because the person must still see the states of old records.
- An agreement whose evidence was withdrawn takes no new record. The Hub sees this from an `accepted`
  `withdrawal` row.

**D-G1c-3. The as-listed rule is one line in `same_terms`.** `None => found_at.is_none()`. The reason
stays `terms-differ`. The Hub shows the buyer no reason today: the quote stands there with **Accept**. The
notice of D-G1c-4 stands above it and gives the cause: the deal names no exchange.

**D-G1c-4. One module draws the notice, in three places.**
`crates/roym_web/ui/src/reputation/home_notice.ts`, in a lazy chunk. Its input is
`{ homeExchange?, foundAt?, otherDid }`. Its lines:

| Case | Line |
| --- | --- |
| no home exchange | "Opinions about this deal cannot be published, because it names no exchange." |
| one, equal to `foundAt`, or `foundAt` not known | "Opinions about this deal will be published at <name>, run by <owner>." |
| one, and it is not `foundAt` | the line above, and "This is not the exchange where you found this." |
| the exchange does not answer, or answers `null` | "Opinions about this deal will be published at <name>. We could not check who runs it." |
| no `issuer_did` in the answer | "… The exchange does not say who runs it." |
| `issuer_did` equals `otherDid` | a warning: "The other person in this deal runs this exchange. They can remove records there." |

- `<name>` is the person's own label for the exchange when there is one, else the name in the answer
  with the short address, else the short address. Reuse `exchangeName`
  ([hit_card.ts](../../../../crates/roym_web/ui/src/exchanges/hit_card.ts#L57)); move it and its label
  map to a small module if the import would pull the exchange screen into the chunk.
- `<owner>` is the short form of `issuer_did`, with the full DID in the `title`.
- The answers are kept in a `Map` while the page is open. A failed answer is not kept.
- Accept works at any time. The notice never disables it.
- It is drawn only when the person can accept: `deal_state` is open and the person is the counterparty.
- Places: `renderCounterpartyQuoteActions`
  ([messages.ts](../../../../crates/roym_web/ui/src/screens/messages.ts#L1039)), `bidCard`
  ([bids.ts](../../../../crates/roym_web/ui/src/wants/bids.ts#L116)) and `renderAsListedTap`
  ([as_listed_tap.ts](../../../../crates/roym_web/ui/src/screens/as_listed_tap.ts)). In the as-listed
  panel there is no quote yet. The deal will name `foundAt` or nothing, and a quote with nothing is not
  accepted by itself (B1). So the notice uses `foundAt` as the home exchange. The tap is a consent, so the
  warning must stand here too.
- `foundAt` for a quote in Messages: the enquiry card of the same thread whose `record_id` is the
  quote's `answers.record_id`. The thread is read oldest first, so an enquiry is there whenever its quote
  is. For a want or a demand quote there is no `foundAt`; the existing lines of B5 and B6 compare those.

**D-G1c-5. Where the outcome part stands.** In the deal panel, under the commitments, when `agreement.get`
shows both halves (`pair`). The panel only adds a host element and one button, and loads the rest with
`import()`, as [exchanges.ts](../../../../crates/roym_web/ui/src/screens/exchanges.ts#L283) does. The
part starts closed: a thread with ten deals must not make ten network reads.

- With no home exchange it is one sentence and no button.
- States: `not-queued` and `waiting` → "Waiting to send", with the code's words when there is a code;
  `accepted` → "Published" for evidence, "Answer published", "Taken back"; `stopped` → "Not published:
  <words of the code>". A code with no words is shown as it came (`codeWord`,
  [i18n.ts](../../../../crates/roym_web/ui/src/i18n/i18n.ts#L209)).
- While a record is on its way, its buttons are off and one line says why (`outcome-in-progress`). A
  **Check again** button calls `transaction.drive` and reads again. There is no timer in the Hub.
- The form says before **Publish**: what is in the record; that everyone can read it; that it holds the
  seller's latest report also when you are the buyer; that a ticked box is public at once; and the owner
  warning of D-G1c-4 again.
- **Publish again** replaces the record. It is off after an accepted withdrawal.
- **Withdraw** has a choice of the three labels and a confirmation. It says that the record stays visible.
- **Answer** shows only when the other party's record is found and checked. It has one text field, of at
  most 2 000 bytes of UTF-8, not characters. The records are the node's own choice (`records` is left
  out). `left_out` in the answer is shown as a count, with the ids in a closed list.
- The class of every form is added to `OPEN_WORK`.

**D-G1c-6. The words for a record are one pure function.**
`crates/roym_web/ui/src/reputation/record_words.ts` takes one `ReadEvidenceItem`, and gives lines with
`{ kind, text }`. It draws nothing and calls nothing, so each rule gets a table test. G4 uses it again.

*Which half counts.* A giver's half is a `settlement` entry with role `giver`, signed by the giver. A
receiver's half has role `receiver`, signed by the receiver, and its record type is not
`payment-request`: a payment request asks for money and confirms nothing. Look in the record, and in the
response when the response is `checked`. Take the date from `view.records[].issued_at_secs` by record id.

| Commitment | Lines |
| --- | --- |
| state `claimed`, with the giver's half | "The giver says done, <date>" |
| state `fulfilled` or `acknowledged`, with the receiver's half | "The receiver confirmed on <date>" |
| state `issued`, `closed` or `reinstated`, with an EEP version signed by the giver that names this commitment | "The giver signed this promise" |
| state `failed`, with a failure | "<signer's role> signed that it failed: <reason>, <date>" |
| any other state with a snapshot | "<state>. This is the writer's report of <date>" |
| no snapshot | the signed halves only, or "Nobody signed anything about this" |
| a half that does not match the state | both lines: the signed half, and the writer's report |
| listed in `not_received` | "Disputed". Then "The giver says done, <date>" when the giver's half is there, else the writer's report. Then "The receiver says not received". |
| listed, no giver's half, and the state is `promised`, `payment-requested` or absent | also "The deal was made on <date>. The work may not be due yet." |
| listed, and the response holds the publisher's own receiver half | also "The receiver confirmed on <date>" |

*Lines for the whole record:*

| Case | Line |
| --- | --- |
| `writer: no-snapshot` | "The writer sent no progress report" |
| the response has a snapshot with a higher `seq` | both reports, each with its date |
| `not_received_changed_at_secs` | "The list of things not received changed on <date>" |
| `response.for_record_id` is not `record_id` | "Written for an earlier version of this record" |
| membership label | the words of `labelWords` ([membership.ts](../../../../crates/roym_web/ui/src/exchanges/membership.ts)) |
| no answer | "This record shows no answer". Never "the other person did not answer". |
| withdrawn | "Taken back: <label>, <date>" |
| `removed_at_secs` | "The owner of the exchange removed this record on <date>" |
| `state: failed` | "This record did not pass our check: <code>". No content. |
| `state: not-checked` | "Not checked yet", and a button that reads it with `record_ids` |

A failed response or withdrawal gets its own line and changes nothing else. "The date the deal was made"
is the later signing time of the two halves, as `proof::formed_at_secs` has it.

**D-G1c-7. Finding the records of one deal.** The Hub calls `exchange.read-evidence` for the subject with
`record_ids: []`. This gives a page with ids and publishers and checks nothing. It picks the rows of the
wanted publisher (at most 20) and reads that page again with those ids. It then keeps the record whose
`view.deal.agreement` is this deal. It looks at most at 5 pages. After that it says "Not found among the
newest records" and offers **Look further**. The publisher and the ids in an unchecked page are only the
exchange's word, so they choose what to check. They are never shown as a result.

**D-G1c-8. The list (Q2).** `reputation/evidence_list.ts`. The totals are shown as "The exchange says: …".
**Disputed first** sorts the records that are loaded, and says so. Pages come by a button. The list keeps
a set of `agreement + publisher` that already have a `checked` record; a later one is marked "The exchange
sent this record twice" and not counted. `rate-limited` and `source-unreachable` get their own sentences.

**D-G1c-9. `foundAt` goes through the Shop tab (Q3).** `ShopTabState` and `OfferingState` get
`foundAt?: string`. The value is the first source of the result, as in the hit card today
([hit_card.ts](../../../../crates/roym_web/ui/src/exchanges/hit_card.ts#L283)). For a friend's result that
is the friend exchange that lists it, not the one that was asked. From **Matches** it is
`item.source_exchange`, but only when the matched record is what is opened, not the person's own.

**D-G1c-10. Texts.** Every new text goes in `en.ftl` and `hi.ftl`. `en.ftl` is part of the main script, so
each text costs there even when its screen is lazy. Use one message with a variable, not two near copies.

## 6. Step-by-step changes

Each step builds, and its tests pass. Commit after each step. Stages 1 and 2 are PR 1. Stages 3 to 5 are
PR 2 (Q6).

**End of PR 1.** `transaction.outcome` (S2) is in PR 1 with no Hub caller yet; stage 4 is the first. PR 1
updates the living docs for what it changes: the as-listed rule, the notice before Accept, the quote forward
and `transaction.outcome`. In `status.md`, write which steps are done and the sizes. The RP doc's G1c task
stays open until PR 2.

### S0. Checks before code

- Run `mise run build:roym` on the base. Write the sizes in section 7.4.
- The Hub publishes an offering with `exchange.publish-to-source`
  ([listings.ts](../../../../crates/roym_web/ui/src/screens/listings.ts#L258)). Check on a running node
  that this leaves a live row in `exchange.published-to`, also when the exchange is the seller's own.
  The seller's node needs that row to name the home exchange. If it does not, B1 stops every such deal:
  stop and tell the owner. Then run stories 50 and 70, which agree as listed, right after S1.

### Stage 1: the node (`roym_transaction`)

**S1. The as-listed rule.** D-G1c-3, in
[accept.rs](../../../../crates/roym_transaction/src/app/as_listed_ops/accept.rs#L165). In
`home_exchange.rs`, the row `(Some(found), None, true)` becomes `false`, and there is a new row
`(None, None, true)`. Rename that test to
`as_listed_auto_accept_needs_the_found_at_exchange_when_there_is_one`, and the one in
`as_listed_terms.rs:384` to `home_exchange_passes_only_when_it_is_the_enquirys_found_at`. Change the names
in the EM and VX docs in the same commit.

**S2. `transaction.outcome`.** D-G1c-2. New file `outcome_ops/status.rs` for the read and its types.
`evidence.rs` gets `pub(super) async fn may_list(host, deal, now)`, beside the rule it uses. `state.rs`
gets a small function that reads the three rows with `row_id`. The row in
[api.rs](../../../../crates/roym_transaction/src/api.rs#L97) stands before `transaction.publish-outcome`.
Add the shape files `transaction_outcome.json` (with one accepted and one waiting row) and the
refused case, in `shapes_evidence.rs`. Parity scenario **351**. Rebuild with `mise run build:roym` first.

### Stage 2: the notice before Accept (Hub)

**S3. The notice.** D-G1c-4: `reputation/home_notice.ts` with its test. Then the three places. In
`messages.ts` pass `allCards` to `renderCounterpartyQuoteActions`, or only the found `foundAt`.

**S4. `foundAt` through the Shop tab.** D-G1c-9: `navigation.ts`, `hit_card.ts`, `exchange_browse.ts`,
`matches/screen.ts`, `screens/shop.ts` (both places that build an `OfferingState`), `offering_page.ts`
(**Ask** and the tap), and `results_list.ts` for results inside the shop. Search for every `OfferingState`
and `ShopTabState` value; TypeScript does not report a missing optional field.

**S5. No Forward on the quote card.** Remove the call in `messages.ts` and `quoteEnvelope`, and the
warning branch and its texts when nothing else uses them. Keep `renderQuote` and `recordForwardBlock`
([record_forward.ts](../../../../crates/roym_web/ui/src/chat/record_forward.ts#L134)), which draw a received quote. Cut the
two forward steps out of story 50, and keep a unit test that draws a received quote forward.

### Stage 3: words and cards (Hub)

**S6. Types and words.** `reputation/types.ts` copies the answer types of
[reputation.rs](../../../../crates/roym_core/src/method/exchange/reputation.rs#L200). `record_words.ts` is
D-G1c-6. Reuse `COMMITMENT_STATE_WORDS` and `COMMITMENT_REASON_WORDS`
([agreement_progress.ts](../../../../crates/roym_web/ui/src/cards/templates/agreement_progress.ts#L59)).

**S7. The card.** `reputation/record_card.ts` draws the lines. New classes start with `evidence-record-`.
`evidence-membership` and `evidence-membership-row` are in use on the hit card; do not use them again.
The text of a response is shown as user text with its language, as other user texts are.

### Stage 4: the outcome part and the list (Hub)

**S8. The outcome part.** D-G1c-5 and D-G1c-7: `reputation/outcome_panel.ts` (states, buttons, the two
records), `outcome_form.ts` (publish and withdraw), `response_form.ts`, `find_record.ts`.
`agreement_panel.ts` gets the host element and the button only. Add the forms to `OPEN_WORK`.

**S9. The list.** D-G1c-8, opened by a button in the outcome part.

### Stage 5: the story and close-out

**S10. Story 96.** `crates/substrate/tests/e2e/demo/96-roym-evidence.spec.ts`, with
`20-roym-setup.sh`, two nodes and the helpers of story 95. Steps: Bob publishes an offering at his
exchange; Alice finds it, opens its page and asks (this proves S4); Bob quotes; Alice sees the notice with
the owner warning and accepts; Alice publishes with one box ticked; she sees "Published"; Bob sees the
record and answers; Alice sees the answer; she withdraws, and Bob sees "Taken back". Wait with **Check
again** inside `expect(...).toPass`, not with a fixed sleep. Give the test a limit of 420 s, as story 95 has.
Alice can tick the box on the day of the deal only when Bob claimed the commitment, so Bob first presses
"I gave everything".

**S11. Close-out.** Sections 8, 9 and 10.

## 7. Tests and checks

### 7.1 Tests

| # | Test | Kind | Criteria |
| --- | --- | --- | --- |
| T1 | the five rows of S1 for `auto_accept`, and the same for `same_terms`; a quote that is shown can still be accepted by hand and the deal forms | Service | RP-44 |
| T2 | `transaction.outcome`: no row; each state; a stopped row with its code; a withdrawal; no signed text in the answer; `deal-not-formed`; `no-home-exchange`; the call changes no row | Service | RP doc, "The local side" |
| T3 | `may_list`: for every case of RP-12 the ids are the same as those that `publish-outcome` takes one by one, for the writer and for the other party; own commitments are never in it; at 30 days and one second later; `snapshot-missing` gives `refused` | Service | RP-12, RP-44 |
| T4 | scenario 351: `transaction.outcome` before and after `publish-outcome`, and off the node | Parity | |
| T5 | every row of the commitment table of D-G1c-6, and: a payment request is not a confirmation; a half signed by the wrong party is not used; the response is `failed`, so its halves are not used; a half that does not match the state shows both lines | Unit (Hub) | RP-13 |
| T6 | every row of the record table; the three membership labels | Unit (Hub) | RP-4, RP-5, RP-7, RP-8 |
| T7 | every row of the notice table; own label first; a late answer; one call for two cards; a failed call is tried again; Accept works before the answer comes; a want quote and a demand quote show it too | Hub | RP-44, RP-45 |
| T8 | the as-listed panel shows the notice and the warning, and with no `foundAt` the "cannot be published" line | Hub | RP-44 |
| T9 | the outcome part: closed at start with no call; boxes only for `may_list`; the ids that are sent; each state; buttons off while waiting; publish off after a withdrawal; the owner warning in the form; 2 000 bytes of Hindi text; the form stays open when an event arrives; the find limit of 5 pages | Hub | RP-8, RP-44 |
| T10 | the list: totals; disputed first; a page; the same deal and publisher on two pages; a not-checked record is read by its button | Hub | RP-10 |
| T11 | `foundAt` from each of the four `openTab("shop")` places reaches `enquiry.set`, from **Ask** and from the tap; a shop opened by hand sends none | Hub | EM-28 |
| T12 | a quote card has no Forward button; the other two forward places still send only `intent` and `profile`; a received quote forward is still drawn | Hub | RP-2 |
| T13 | story 96 | Demo | RP-13, RP-44 |

Put T2 and T3 in a new `crates/roym_transaction/src/app/tests/outcome/status.rs`, with the `Rig` of
`tests/outcome.rs`. Put the Hub tests beside their modules, with `stub-rpc.ts`. The Hub fixtures for
`ReadEvidenceItem` start from the golden file `exchange_read_evidence.json`, so a change of the wire shape
is seen. Every Hub test that checks a sentence reads it from `en.ftl`. Do not sleep in any test.

### 7.2 Checks

- `mise run verify`: every gate passes, no `--skip`. Once for each PR. Write the result in `status.md`.
- `mise run build:roym` before the parity run. The run must report 0 skipped scenarios.
- `npm run build` in `crates/roym_web/ui`: it runs eslint, the type check and the visible-text test.
- `python3 .github/scripts/check-planning-refs.py` on the diff.
- `mise run demo` for stories 50, 70, 81, 91 and 96.
- Read story 96 once with your own eyes in the Hub, in English and in Hindi, at phone width.

### 7.3 How this plan uses earlier reviews

| Earlier finding | Here |
| --- | --- |
| G1b review: the buyer was told that the seller's report is not in the record | point 3 of 2.2, and the text of the form |
| G1a P1: a signer's or an exchange's own claim was trusted | D-G1c-7 and D-G1c-8; the owner of an exchange is shown as its statement |
| G1b: a withdrawal waits for the evidence record | buttons are off while a record is on its way |
| Golden files forgotten (F4 R16) | S2 |
| A test that does not prove its claim (F4 R10) | each row of D-G1c-6 has its own case in T5 or T6 |
| Only one of two Accept places changed | D-G1c-4 names three |
| A new class matched an old e2e locator | S7 |
| A slice closed without a full local `verify` (G1b, section 10) | 7.2 asks for the result in `status.md` |
| Size stops passed without asking (F4 R18) | section 7.4 |

### 7.4 Size

| File | Lines now | Plan |
| --- | --- | --- |
| `roym_transaction/src/app.rs` | 745 | nothing |
| `roym_transaction/src/app/as_listed_ops/accept.rs` | 335 | one line |
| `roym_transaction/src/app/outcome_ops.rs` | 146 | one `mod` and one export |
| `roym_transaction/src/app/tests/as_listed_accept.rs` | 705 | nothing; new cases go in `home_exchange.rs` (241) |
| `roym_transaction/src/app/tests/outcome.rs` | 445 | one `mod` |
| `roym_web/tests/method_contract/contract.rs` | 775 | nothing |
| `roym_web/tests/method_contract/shapes_evidence.rs` | 59 | two shapes |
| `roym_web/ui/src/screens/messages.ts` | 1 270 | small; no tool checks `.ts` files, but put new code in `reputation/` |
| `roym_web/ui/src/deals/agreement_panel.ts` | 563 | a host element and a button |

| Component | Before (G1b, local) | Estimate | Stop |
| --- | --- | --- | --- |
| `transaction` WASM | 3 780 523 | + 15 to 30 KB: the checks are in it already | 3 850 000 |
| `exchange` WASM | 3 787 257 | 0 | 3 800 000 |
| `web` WASM | 320 178 | small | baseline plus 1 % |
| every other component | see the G1b plan | 0 | baseline plus 1 % |
| Hub main script, `gzip -9` | 104 836 | + 2 000 to 3 000, almost all texts | 108 500 in this slice; 112 640 for the Hub |

The estimates are not measured. Compare only builds from one folder. If a component passes its stop,
stop and ask the owner. G2 also adds to `transaction`, so tell the owner how many bytes are left.

## 8. Deferred backlog

Change in [deferred-backlog.md](../../deferred-backlog.md):

| Row | Change |
| --- | --- |
| "A reader marks a repeated record within one answer only" (section 10) | resolved by D-G1c-8 |
| "The wanter's node does not refuse a bid that names another home exchange" (section 11) | resolved: the notice names the exchange and its owner, and the owner kept "no stronger rule" |
| "The forward action offers only three Roym record types" (section 5) | two types from now on |
| "No Hub screen shows a deal to a third party" | stays, target M08G G4. Add: that screen must pass `include.quote = false`. |
| "More demo stories" | add story 96 |

Add:

| Row | Reason | Target |
| --- | --- | --- |
| **The evidence read has no filter by deal** | To find one deal's record, the Hub reads up to 5 pages about a person. A person with many records may need **Look further**. A filter changes the wire method and the size of `exchange`. | TBD |
| **No event says that a published record was accepted** | The person presses **Check again**. An event from `transaction.drive` would update the screen by itself. | TBD |
| **The person cannot choose which records an answer holds** | `transaction.respond` takes `records` and `declines`. The Hub sends neither, and the node's own choice is used. So an EEP decline can be shown only with `roymctl`. | TBD |

## 9. Living docs and change docs at close-out

| Document | Change |
| --- | --- |
| [system-architecture.md](../../../system-architecture.md#L1048) | "Evidence at the home exchange": the sentence "No Hub screen shows these records yet" (line 1056) is false now. Say what the Hub shows. |
| [developer-guide.md](../../../developer-guide.md#L2068) | `transaction.outcome` in the table of outcome methods; the as-listed rule; the two forward types of the Hub ([line 2957](../../../developer-guide.md#L2957) describes the method and stays) |
| [roym-integrated-experience-spec.md](../../../roym-integrated-experience-spec.md#L534) | the outcome part, the notice before Accept (line 951 describes only the bid notice), and the forward of a quote (line 785). "Payment evidence is not a public listing field" is still true for amounts; its full rewrite is a close-out item of the RP doc and stays there. |
| [TERMINOLOGY.md](../../../TERMINOLOGY.md#L85) | "Agree as listed" and "Home exchange": when the node does not accept by itself |
| [system-requirements-spec.md](../../../system-requirements-spec.md#L357) | the sentence about agreeing as listed, if it is now incomplete |
| [traceability-matrix.md](../../traceability-matrix.md) | the evidence for `[P2P-REP]`: the Hub part |
| [demo.md](../../../demo/demo.md#L1514) | story 96; story 50 without the quote forward |
| `AGENTS.md` | `transaction.outcome` in the list of local methods |

Living docs cite no change doc and no slice.

- **RP doc:** the Test cells of section 3.1; for a criterion that G2 or G4 finishes, say what is left. Tick
  the G1c task. The deviations of section 2.3. In `demo:`, replace the `none:` line with story 96. The
  status stays `draft`.
- **EM and VX docs:** section 2.3.
- **`task.md`:** a "G1c result" line. **`status.md`:** the G1c row, both PRs, the sizes, the `verify` result.

## 10. Exit criteria

- [ ] The owner's answers of section 2.1 are in the RP doc where they change a rule.
- [ ] Every test of section 7.1 exists and passes, and each Test cell names a test that proves it.
- [ ] `mise run verify` passes with no `--skip`, after a fresh `mise run build:roym`, for each PR, and
      `status.md` says when and on which commit.
- [ ] Every row of section 4 is true, and the diff has no other behaviour change.
- [ ] No file under `crates/roym_exchange/src` is changed.
- [ ] No TypeScript code decides which commitment may be listed as not received.
- [ ] Every sentence of D-G1c-4 and D-G1c-6 is in English and in Hindi.
- [ ] The size table is filled, and no stop is passed without the owner's answer.
- [ ] Story 96 passes three times in a row.
- [ ] Sections 8 and 9 are done.

## 11. What G1c does not do

- No opinion, rating, reveal or final proof (G2). The warning "before writing an opinion" comes with it.
- No question to contacts (G3).
- No three-source view, no standing card, no records sent in chat, no reads forwarded to friend
  exchanges, no fake-identity or closed-group label (G4).
- No screen that shows a deal to a third person with `deal.present` (G4 part 1).
- No change of a wire method, of a stored record or of the checks at the exchange.
- No stronger rule for a bid that names another exchange: the owner decided on the notice.
- No way to cancel a record that is on its way, and no choice of records in an answer.
