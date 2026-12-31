# M08G slice G4 — Three-source view, forwarded reads and close-out: implementation plan

**Reader:** the developer who builds this slice, and the reviewers of the plan and the code.

**Goal:** a person who meets somebody new can see, on one screen, what that person shows, what their
own contacts know, and what exchanges have published. Each part names its source. No number merges
them. Then M08G is closed.

Base: `main` at `7ebf4156`, which has G1a to G3. The line numbers below are from that commit.
Branch: `feat/m08g-g4-three-source`. Written 2026-12-31 by Claude Opus 5.6.

## 0. Read first, and the rules

- `AGENTS.md`, all of it. The rules this slice touches most:
  - Functions have at most 100 lines. Match arms have about 10. Rust files have at most 800 lines.
    Section 7.4 lists the files that are close to a limit.
  - Imports: types by `use`, functions through their parent module.
  - Comments say why. They never name a plan, a slice, an `RP-` id, a question, a review finding or
    a size rule. Run `python3 .github/scripts/check-planning-refs.py`.
  - No fixed port number in any test.
  - The ratchet, demo, living-docs and deferred-backlog rules.
- [session-strategy.md](../../session-strategy.md), [task.md](task.md) (section G4),
  [ADR-0032](../../../decisions/0032-disclosure-of-deal-evidence.md).
- **The RP doc**: [roym-reputation/change.md](../../changes/roym-reputation/change.md). Read "Source 1
  and the standing card", "The reader's labels" and "The three-source view" completely. This plan
  does not repeat every rule of them.
- The other four change docs that `task.md` names for G4:
  [VX](../../changes/roym-value-exchange/change.md),
  [OB](../../changes/roym-obligations/change.md),
  [AG](../../changes/roym-agreements/change.md) and
  [EM](../../changes/roym-exchange-membership/change.md). There is no other.

### Terms used in this plan

| Term | Meaning |
| --- | --- |
| **Reader** | The person who wants to know about somebody. |
| **Subject** | The person that the reader wants to know about. |
| **Source 1, 2, 3** | What the subject shows; what the reader's contacts answered (G3); what an exchange published (G1b, G2). |
| **Shown deal** | A signed card in which the subject shows one of its own deals to the reader. |
| **Standing card** | A signed card in which the subject states numbers about itself. |
| **View** | The Hub screen part with the three sources. |
| **Friend part** | What a friend exchange gives when an exchange passes a read on to it. |
| **Permit** | The one row that lets an exchange start one forwarded call in each 2-second step. |
| **Formed deal** | A deal for which this node holds the receipt halves of both parties. |
| **Sibling** | Another service of the same Roym installation. A sibling call never leaves the node. |

## 1. What G4 does, in one paragraph

**Part 1** adds source 1 and the view. The subject's `transaction` signs a `shown-deal` card or a
`standing-card` card and sends it in a direct chat. The reader's `transaction` checks it and keeps
what it proves. The Hub gets one view with three labelled columns, opinions below them, and labels
that the reader's own Hub computes. **Part 2** lets `exchange.evidence` ask friend exchanges, one
hop, with the machinery that forwarded search already has. The reader's node checks every record
against the exchange it came from. Then the slice closes M08G: the living docs, the change docs and
the reputation design note.

## How this is shown to an end user

- You look at an offer, a shop offering or a contact. Press **What is known about this person**.
- You see three parts side by side: **What they show**, **Your contacts** and **Published at** the
  exchange where you met them. Opinions stand below, apart from the deals.
- Each part says where it comes from. For example: "Chosen by this person", or "From your contact
  Bob". There is no score.
- The Hub tells you when something is weak. For example: "Nothing here comes from somebody you
  trust", or "6 of 7 reviewers mostly trade with each other".
- To show your own record, open a chat and press **Show my record**. Choose some of your deals, or a
  card with your numbers, and press **Send**.
- When an exchange has friend exchanges, you also see what those know, each with its own name and its
  own count.

For a developer:

- `cargo nextest run -p syneroym-roym-transaction show_ops` runs each rule of the two cards.
- `cargo nextest run -p syneroym-roym-exchange forward` runs the rules of the forwarded read.
- `cargo nextest run -p syneroym-substrate --test roym_shown_records_e2e --test roym_friend_exchanges_e2e`
  shows real nodes: one shows a deal to another, and one exchange passes a read to its friend.

## 2. Points for the owner

### 2.1 Questions

None is answered yet. The rest of this plan follows the recommendations.

**Q1. How many pull requests?**

- **(a) Two, as `task.md` says (recommended).** Part 1 is `transaction` and the Hub. Part 2 is
  `exchange`, the forwarding code that search also uses, and the close-out. They share almost no
  file. An error in part 2 can break search, so it deserves its own review.
- (b) One. You review once, but the text is about twice as long as G3.

**Q2. New size limits.** `transaction` has 154 912 bytes left of 4 400 000. `exchange` has 46 020
left of 4 200 000 (local builds; the Linux build is not measured). My first estimates are + 60 to
150 KB for `transaction` and + 60 to 150 KB for `exchange`. Such estimates were too low before: G3
planned + 50 to 90 KB for `transaction` and it grew by 352 764 bytes.

- **(a) Set `transaction` to 4 500 000 and `exchange` to 4 400 000 now (recommended).** `exchange`
  passes its limit in part 2 with any estimate. If a build passes the new number, stop and ask.
- (b) Raise only `exchange`, and ask again when `transaction` passes.
- (c) Keep both. Then part 2 cannot be built without removing code.

**Q3. Where does the view open, and where does the ask form go?** Today **Ask my contacts** is at
three places: a quote, an as-listed offer and a bid.

- **(a) One button, "What is known about this person", replaces the ask button at the three places
  (recommended).** The ask form moves into the column "Your contacts". The same button is new on an
  offering page and on a contact. This also closes the gap that nobody can ask before they send an
  offer.
- (b) Keep the ask button and add the view beside it. Two buttons then lead to the same answers.

**Q4. Where does a person send their own records?** The RP doc says "from the Hub's deal list". The
Hub has no such list. `agreement.list` exists
([agreement_ops.rs:142](../../../../crates/roym_transaction/src/app/agreement_ops.rs#L142)), but no
screen calls it.

- **(a) A form "Show my record" in the direct chat (recommended).** It lists the person's formed
  deals from `agreement.list`. The receiver is already fixed, so nobody sends to the wrong person.
- (b) A new screen "My deals", where the person then picks a chat. It is useful for other things too,
  but it is a feature of its own.

**Q5. What does a friend part do with an item that is too large?** The RP doc says that a part is 96
KiB, that a record is at most 64 KiB, and that the first record therefore always fits. That is not
true for a whole *item*. An item also carries the subject's response (up to 64 KiB) and the
publisher's membership data (up to 96 KiB,
[opinions.rs:24](../../../../crates/roym_core/src/method/exchange/opinions.rs#L24)). The asking
exchange drops a part over its limit as unreadable. So a subject could answer a bad record with a
very large response and hide the whole part.

- **(a) Make the item smaller, then skip it (recommended).** First leave out the membership data and
  name the person in `memberships_left_out`. Then leave out the text of the response. If the item
  still does not fit, skip it. Each of these sets `truncated: true`, and the totals always count
  every record. The Hub then offers to read it at the friend itself.
- (b) Keep the rule "the first one always goes in". The part can then pass 96 KiB and be lost.
- (c) Raise the cap. Four parts of 256 KiB and an own page do not fit in one answer of 1 MiB.

**Q6. A shown deal names a third person.** The proof needs both receipt halves, so the reader sees
the DID of the other party of the deal. That person did not agree to it. It shows no amount and no
quote. G3 did not have this: there, the asker already knew the subject.

- **(a) Allow it, and say so in the form before sending (recommended).** The text: "They will see who
  you made this deal with." Evidence at an exchange shows the same thing to everybody.
- (b) Allow only deals that name a home exchange. Then a person with only private deals can show
  nothing.
- (c) Ask the other party first. It needs a new exchange of cards.

**Q7. The demo.**

- **(a) Extend stories 96 and 97 (recommended).** In 97 the third person sends a shown deal and a
  standing card to Alice, and Alice opens the view with Bob's answer in it. In 96 the published
  record stands in the third column, and in part 2 also in a friend part. No new node and no new
  waiting. The CI demo run took 12.6 minutes of the 30 allowed.
- (b) A new story 98. It must build the same deals again, which costs some minutes.

**Q8. `RP-2` and `deal.present`.** `RP-2` says that the Hub passes `include.quote = false` to
`deal.present`. No screen calls that method, and the shown deal does not need it: G3 already builds a
presentation with no quote and no disclosure
([answer.rs:188](../../../../crates/roym_transaction/src/app/contact_ops/answer.rs#L188)).

- **(a) Use the G3 function, and change the words of `RP-2` to "sends no quote and no disclosures"
  (recommended).** `deal.present` stays a tool for developers.
- (b) Send through `deal.present`. Then two functions build the same thing, and the Hub handles
  signed records itself.

### 2.2 Points found while reading

1. **Nothing in the RP doc stops a person from passing on another person's shown deal.** The record is
   signed by the subject, but "chosen by the participant" is then false. The G3 question solves the
   same problem: its payload names the conversation it is sent in, and the receiver compares it.
   Both new payloads get a `conversation` field (D-G4-1). The RP doc's record list for the standing
   card has no such field, so this is a deviation to write.
2. **A signed standing card must not state a total that the node could not read.**
   `obligation.outstanding` can fail, also with `statement-total-overflow`
   ([statement_part.rs:33](../../../../crates/roym_obligation/src/app/statement_part.rs#L33)). Then
   nothing is signed (D-G4-3).
3. **The Hub already gets `formed_as`, and does not declare it.** It is in `DealHeader`
   ([types.rs:48](../../../../crates/roym_core/src/presentation/types.rs#L48)) and missing in
   [types.ts](../../../../crates/roym_web/ui/src/reputation/types.ts). The same file declares only the
   versions of an EEP and not its demands and declines
   ([eep_records.rs:39](../../../../crates/roym_core/src/reputation/eep_records.rs#L39)). No node
   change is needed for `RP-31` and `RP-33`.
4. **Only one "no answer" level can be shown from an exchange.** The levels are computed from the
   holder's own send state and deposit proofs
   ([requests.rs:450](../../../../crates/roym_core/src/eep/requests.rs#L450)). A record at an exchange
   carries neither. So the only level that is left is `no-proof`. Its words exist
   ([en.ftl:1426](../../../../crates/roym_web/ui/src/i18n/en.ftl#L1426)). Also, an issuer can answer
   a demand with a quote, which no evidence record carries. So the Hub says "this record shows no
   answer". It must never say "the issuer did not answer".
5. **`exchange.read-evidence` waits at most 2 000 ms for the other exchange**
   ([remote_call.rs:32](../../../../crates/roym_exchange/src/app/remote_call.rs#L32)). A forwarded
   read may take 2 400 ms (`find_budget_ms(1)`). The time must become a parameter (D-G4-14).
6. **The counted-apart rule is also in a text check.** The check allows the exact line
   `req.method == api::COUNTED_APART`
   ([check.rs:228](../../../../crates/roym_core/src/method/check.rs#L228)). It changes with the list.
7. **A deal's record is only at its home exchange**, because the check compares the two
   ([check.rs:120](../../../../crates/roym_core/src/reputation/check.rs#L120)). So two exchanges never
   show the same record. The same record comes twice only when the reader reads an exchange directly
   and also gets it as a friend part (D-G4-9).

### 2.3 Deviations the implementer writes

Each goes into "Deviations" of the doc that owns the design.

| Doc | Deviation |
| --- | --- |
| RP | `conversation` in both payloads (2.2 point 1). |
| RP | The records are sent from the chat and not from a deal list (Q4). |
| RP | What a friend part does with an item that is too large (Q5). |
| RP | The words of `RP-2` (Q8), and that `transaction.standing-card` answers numbers and signs nothing (D-G4-3). |
| RP | The time of the weak signal "final within 10 minutes" is the signing time of the newest report (D-G4-8). |
| EM | The permit and the per-caller limits now also serve evidence reads. The rules of EM-33 to EM-37 for search do not change. |

## 3. What G4 meets

### 3.1 Criteria, per change doc

| Doc | Criterion | Part | How |
| --- | --- | --- | --- |
| RP | `RP-2` | 1 | The open half: a shown deal has no quote and no disclosures (Q8). |
| RP | `RP-26` | 1 | D-G4-1 to D-G4-4, T1 to T6 |
| RP | `RP-27` | 1 | D-G4-4, D-G4-6, T7, T12 |
| RP | `RP-28` | 1 | D-G4-6, T13 |
| RP | `RP-29` | 1, friend parts in 2 | D-G4-7, T11 |
| RP | `RP-30` | 1 | D-G4-7, T10 |
| RP | `RP-31` | 1 | D-G4-8, T11 |
| RP | `RP-33` | 1 | D-G4-8, T11 |
| RP | `RP-34` | 2 | D-G4-10 to D-G4-15, T16 to T24 |
| VX | `VX-41` | 1 | through `RP-27` and `RP-28` |
| VX | `VX-51` | 2 | through `RP-34` |
| VX | `VX-38` | 1 | the open note about a screen for `deal.present` (Q8) |
| VX | `VX-12`, `VX-55` | 1 | The view shows each commitment and which party failed it, with the card of G1c. Only the test name is added. |
| OB | `OB-23`, `OB-27`, `OB-49` | 1 | No new criterion. The RP rows `RP-26` and `RP-33` name them. |
| AG | open question 14 | 1 | `RP-31` shows how a deal formed. Questions 6, 11 and 15 need nothing new. |
| EM | `EM-37` | 2 | The burst test runs with both kinds. The criterion for search does not change. |

The VX doc stays `draft`: M08H and the analytics are left. The RP doc becomes `done`.

### 3.2 Schema and record versions

- Two new record types and card types: `shown-deal` 1 and `standing-card` 1.
- `transaction` gets two collections, `shown_deals` and `standing_cards`. No backup section changes,
  so `SCHEMA_VERSION` stays 16 ([app.rs:80](../../../../crates/roym_transaction/src/app.rs#L80)).
- `exchange` gets no collection. `SCHEMA_VERSION` stays 15.

## 4. Behaviour-change audit

| # | Part | What changes | Who notices |
| --- | --- | --- | --- |
| B1 | 1 | Two new card types. An older node shows them as an unknown card. | every node that gets one. The product is not released. |
| B2 | 1 | Three new local methods of `transaction` (section 5). The router sends the prefix `transaction.` there, for the owner only ([router.rs:53](../../../../crates/roym_core/src/router.rs#L53)). | the Hub |
| B3 | 1 | `transaction.drive` also removes shown records older than 90 days. | the reader, who then sees less in column 1 |
| B4 | 1 | The ask button of the three Accept places becomes the button of the view (Q3). | the person; the tests and story 97 that press `.ask-open` |
| B5 | 1 | A record card in the Hub also says how the deal formed, its weak signals, and an open EEP demand. The deal panel uses the same card. | the person |
| B6 | 2 | **Wire.** `exchange.evidence` takes `hops`, `budget_ms` and `visited`, all optional. Its answer can have `parts` and `truncated`. | Nobody without the fields: the answer is then the same bytes. Inputs over the wire already accept unknown fields, so an older friend ignores them and answers a full page. When that is over the cap of a part, the friend is named `unreadable`. |
| B7 | 2 | **Wire.** An evidence read that a friend exchange passed on counts 60 a minute, and not in the 600 an hour. | a friend exchange |
| B8 | 2 | A forwarded search and a forwarded evidence read compete for one permit. | a search can be `rate-limited` for friends more often |
| B9 | 2 | `exchange.read-evidence` takes `hops` (default 0) and can answer `parts`. | nobody without the field |
| B10 | 2 | `COUNTED_APART` is a list, and the text check of the method tables follows it. | nobody |

**What stays.** Every other wire method and its input. The answer of `exchange.evidence` with no new
field. The order, the limits and the answers of `exchange.search`. `exchange.counterparty-sets`. The
question and answer cards of G3. The rules for writing evidence and opinions. `deal.present`. The
backup of both services. `agreement.list`, which `roymctl` also calls. No `roymctl` command calls a
changed method (`apps/roymctl/src/commands/roym/`).

## 5. Decisions this plan makes

### Part 1: source 1

New Rust code goes into `crates/roym_transaction/src/app/show_ops.rs` and
`show_ops/{send,accept,read,store}.rs`, and into `crates/roym_core/src/reputation/show.rs` and
`reputation/check/show.rs`.

| Method (owner only) | Input | Output |
| --- | --- | --- |
| `transaction.standing-card` | `{}` | the numbers as they would be signed now. It signs nothing. |
| `transaction.show` | `{ conversation, item }`; `item` is `{ kind: "deal", agreement }` or `{ kind: "standing-card" }` | `{ sent, record_id }`; `sent: false` when the card did not go |
| `transaction.shown-records` | `{ subject_did }` | `{ deals, standing_card? }`: the checked records that this person showed, newest first, at most 50 |

Every input has `deny_unknown_fields`.

**D-G4-1. The records.** Both payloads have `deny_unknown_fields`.

- `shown-deal { conversation, presentation }`. The presentation has both receipt halves and the
  newest progress report, and nothing else.
- `standing-card { conversation, first_agreement_at_secs, agreements, distinct_counterparties,
  outstanding: [{ currency, total_minor }] }`, as in the RP doc, with `conversation` added.
  `outstanding` has at most 16 currencies, each once, sorted, each total from 0 to the largest safe
  integer.

The envelope subject is the signer. The records do not name the receiver, because the conversation
already does.

**D-G4-2. Sending a deal.** The node refuses, in this order: `not-a-direct-chat` when
`conversation_peer`
([as_listed.rs:199](../../../../crates/roym_transaction/src/app/enquiry_ops/as_listed.rs#L199)) finds
no other party; `item-not-allowed` when the deal is not formed; `answer-too-large` as in G3. It uses
`shown_deal` ([answer.rs:188](../../../../crates/roym_transaction/src/app/contact_ops/answer.rs#L188))
and `send_card_and_file`
([app.rs:618](../../../../crates/roym_transaction/src/app.rs#L618)). `shown_deal` and the size check
move out of `contact_ops`, so that both callers use one copy. The state of the deal does not matter:
the report in the presentation says it. An opinion cannot be sent this way. The subject's opinions
are about other people, and the opinions about the subject belong to their authors.

**D-G4-3. The standing card.** It counts formed deals only, on either side
(`is_formed`, `owner_role_and_counterparty`,
[app.rs:243](../../../../crates/roym_transaction/src/app.rs#L243)). `first_agreement_at_secs` is the
earliest time at which the second half of a deal was signed. The total is a sibling call to
`obligation.outstanding`. `transaction` already depends on `obligation`. When the call fails for any
reason, the node refuses with `outstanding-unknown` and signs nothing. It must never sign an empty
list instead. With no formed deal it refuses with `nothing-to-show`. The Hub shows the numbers of
`transaction.standing-card` before the person presses **Send**. `transaction.show` computes them
again, so the signed numbers can be newer.

**D-G4-4. Receiving.** `file_incoming_card`
([sync.rs:495](../../../../crates/roym_transaction/src/app/sync.rs#L495)) and `file_own_card`
([app.rs:557](../../../../crates/roym_transaction/src/app.rs#L557)) get one more branch,
`show_ops::is_shown_card`. Filing sends nothing and signs nothing. For an incoming card, in order:

1. The signature and the form are good, and `conversation` is this conversation. If not, the card is
   refused with the code.
2. For a deal: the presentation passes the checks of G3 (`proved_view`, no settlement, no failure, no
   step), and **the signer is one of the two parties**. `check_shown_deal`
   ([contact.rs:158](../../../../crates/roym_core/src/reputation/check/contact.rs#L158)) splits: one
   function checks what may be shown, and each caller checks the parties.
3. The same deal by the same signer: the record that was signed later stays. The same record again is
   a repeat.
4. More than 50 deals of one signer, or more than 2 000 in all: the card is refused with
   `too-many-shown`.

The row holds the checked view and no signed text. The card row holds only its kind, as in G3
([contact_ops.rs:52](../../../../crates/roym_transaction/src/app/contact_ops.rs#L52)). The record
row is written before the card row, so a stop in between is repaired by the next sync. A standing
card has one row for each signer, and the newest wins.

**D-G4-5. Keeping and backup.** `upkeep.rs` removes a row 90 days after it arrived, at most 20 a run,
with the mark that G3 uses. The rows are in no backup. After a restore the column says "They showed
nothing that is still here". The person can ask the subject to send again.

### Part 1: the view and its labels

New Hub code goes into `reputation/view_slot.ts`, `view_panel.ts`, `shown_part.ts`,
`reader_labels.ts` and `show_form.ts`. All but `view_slot.ts` load on demand. The texts go into
`i18n/reputation/{en,hi}.ftl`. Only the button's text is in the main file.

**D-G4-6. The view.** `viewSlot({ subject, foundAt? })` replaces `askSlot` at the three places:
[messages.ts:1051](../../../../crates/roym_web/ui/src/screens/messages.ts#L1051),
[as_listed_tap.ts:350](../../../../crates/roym_web/ui/src/screens/as_listed_tap.ts#L350),
[bids.ts:155](../../../../crates/roym_web/ui/src/wants/bids.ts#L155). It is new at
[offering_page.ts:297](../../../../crates/roym_web/ui/src/shop/offering_page.ts#L297), with the
`foundAt` that the page already has, and in
[contacts.ts:7](../../../../crates/roym_web/ui/src/screens/contacts.ts#L7). It never opens for the
person themself. It keeps what is open over a redraw, as `ask_slot.ts` does.

- **What they show**: the standing card with its date, "stated by the participant", its total "stated
  by the issuer, not checked"; then the shown deals, each drawn with `commitmentEl`, under "chosen by
  the participant"; then the number of distinct counterparties.
- **Your contacts**: `renderAskPanel`, moved here with no change of its own.
- **Published at …**: one part for each exchange. First `foundAt`, then the reader's own exchanges in
  the order of `exchange.sources`, each once, at most 4. They load one after another, and each is
  drawn when it arrives. `evidence_list.ts` already reads the pages, the totals, the repeats and the
  sorting. It splits into its state and its drawing, because evidence stands in the column and
  opinions stand below. With no exchange, the column says so.
- **Opinions** stand below all three columns, grouped by exchange, with the card of G2. What a contact
  showed as an opinion stays under that contact's name.

A failed read shows its error and a retry in its own part. It never empties another part. No text and
no number covers more than one source. A mutual pair counts once, because each source counts distinct
DIDs and not records.

**D-G4-7. The two warnings.** Both are pure functions in `reader_labels.ts`.

- **Nobody the reader trusts** (`RP-29`). It shows when no contact's answer holds a deal with the
  subject, and no publisher of a *checked* record or opinion has a membership label with the state
  `valid`. It waits until every read of the view has ended. When a read failed, or a label is unknown,
  the Hub says "could not be checked completely" and not the warning. The words speak of "the records
  read here", because more pages may exist.
- **Closed group** (`RP-30`), by the exact rule of the RP doc, for each exchange alone. The Hub takes
  the first 20 distinct publishers and authors of checked records of that exchange, and makes one
  `exchange.read-counterparty-sets` call. The rule, with `S` the subject and `C(r)` the set of
  reviewer `r` without `S` and `r`:
  - `r` is counted when `|C(r)| ≥ 2`;
  - a counted `r` is inside when more than half of `C(r)` are other counted reviewers;
  - the label shows when at least 5 are counted and at least 70% of them are inside.

  When the call fails, one line says that this could not be checked, so that a missing label is not
  read as a good sign. The sets carry no signature, so the words are "The exchange's list says that …".

**D-G4-8. The lines on a deal** (in [record_words.ts](../../../../crates/roym_web/ui/src/reputation/record_words.ts)
and `types.ts`; the deal panel shows them too).

- How the deal formed, from `formed_as`. `as-listed-instant` says that it is a weak signal.
- **Final soon after forming**: the writer's report is checked, every commitment is final, and the
  report was signed less than 10 minutes after the second half. The node has the same two times in
  [proof.rs:69](../../../../crates/roym_core/src/reputation/proof.rs#L69) and `:83`. A newer report
  can be signed long after the deal became final, so the signal can be missing. It is never wrong the
  other way.
- **Many deals in one day**: more than 5 different agreements with the same counterparty that formed
  on one UTC day, over all sources of the view. The line says how many of the loaded ones. This one
  is only in the view.
- **An EEP demand with no answer in this record**: `answer_by_secs` is earlier than the time at which
  the exchange received the record, and neither the record nor a checked response has a decline for
  it. The words: "A demand was signed. This record shows no answer. No proof of delivery." The other
  levels are never shown (2.2 point 4).

**D-G4-9. The same record twice.** The view keys a record by agreement and publisher, and an opinion
by agreement and author, over all its lists. Today each list does this alone
([evidence_list.ts](../../../../crates/roym_web/ui/src/reputation/evidence_list.ts), `repeated`). An
exchange that is read directly is not shown again as a friend part.

### Part 2: forwarded reads

**D-G4-10. One forwarding rule for both methods.** `forward_search.rs` splits:

- `forwarding.rs` holds what both use: `Asking`, `asking`, the time left, `take_caller_forward`,
  `take_forward_permit`, `wire_limits`, and `check_visited` for any list. It takes the hops, the
  budget and the visited list, and not a `SearchInput`.
- `forward_search.rs` keeps the merge of search results. `evidence/forward.rs` is the evidence half.

First move the code with no change, and see the tests of search pass unchanged. Then add evidence.

**D-G4-11. When an exchange asks its friends for evidence.** The same rule as search
([forward_search.rs:79](../../../../crates/roym_exchange/src/app/forward_search.rs#L79)): `hops ≥ 1`,
no cursor of either kind, a verified caller or the owner, `max_hops ≥ 1`, never an exchange in
`visited`, never the caller, never itself. The friend gets `hops` one lower, the time that is left,
and `visited` with this exchange added.

**D-G4-12. The answer and its sizes.** `EvidenceOutput` gets `parts` and `truncated`, both left out
when empty or false. A part is `{ source, outcome, records, totals, memberships,
memberships_left_out, opinions, opinion_totals, truncated }`. It has no cursor: a direct read starts
at the first page.

| Answer | Cap | Opinions | An item that is too large |
| --- | --- | --- | --- |
| ordinary | 768 KiB, as today | half | the first of each list always goes in, as today |
| own page before friends | 352 KiB (`OWN_PAGE_FORWARD_BYTES`) | half | the same |
| friend part | 96 KiB (`FRIEND_PART_BYTES`) | half | made smaller, then skipped (Q5) |

`Answer` in [read.rs](../../../../crates/roym_exchange/src/app/evidence/read.rs) takes a small struct
with these three values, in place of its two constants. A response without its text is an
`AttachedItem` with no envelope and no removal time. The type allows it today, and `read-evidence`
already gives it as `not-checked`. The Hub needs one new line for it: "There is an answer. Read it at
…". `truncated` is true when there is a next page of either list, or when anything was left out.

The exchange that asked passes the part on as it came. It checks only the size, at most 50 of each
list, and that the part has no parts of its own. It does not apply its own removed signers to a
friend's part: the part names its source, and that source decides what it keeps.

**D-G4-13. Limits.** `COUNTED_APART` becomes `&[&str]` with `exchange.search` and
`exchange.evidence`. `invoke` in
[app.rs:229](../../../../crates/roym_exchange/src/app.rs#L229) looks the method up once and gives the
name and the params to `wire_limits`. The allowed line in the text check changes with it. A test
shows that any other use of `req.method` is still refused.

- From one forwarding exchange: 60 evidence reads a minute, key `min:fwd-ev:`, apart from the 60
  searches.
- For one caller: 10 a minute, key `min:out-ev:`. Both keys start with `min:`, so they count by the
  minute ([wire_slot.rs:66](../../../../crates/roym_core/src/wire_slot.rs#L66)).
- The permit row is the same row for both kinds. Two rows could let 4 calls wait at once.

Over the caller limit the answer is the full own page, with each friend `rate-limited`, as for
search.

**D-G4-14. The reader's side.** `exchange.read-evidence` takes `hops`, 0 or 1, refused with a cursor
or with `record_ids`. `ask` and `call_remote` get the time as a parameter; the other callers keep
2 000 ms. With `hops: 1` it is `find_budget_ms(1)`, 2 400 ms. The host stops a call after 5 000 ms,
so 2 300 ms are left to check the answer, as for `exchange.find`. A test compares this with the real
default of the sandbox, beside
[exchange_publish.rs:248](../../../../crates/roym_web/tests/dual_build_parity/exchange_publish.rs#L248).

- The answer is refused when it has more than 4 parts, a source twice, a source that is not a
  `did:key`, or a part that names the answering exchange.
- **Each part is checked against its own source**: `Wanted.exchange` is the part's source, and the
  membership labels are for that source. A record whose deal names another home exchange fails.
- All parts share one budget of 560 signatures and 900 KiB. The own page comes first, then the
  parts in their order. What does not fit is `not-checked`.

**D-G4-15. The Hub.** The view reads with `hops: 1`. Under the records of an exchange stands one box
for each friend part: "Through its friend <name>", the friend's own totals, its records and opinions.
When the part is `truncated`, has something not checked, or did not answer, the box says so and has a
button **Read there**. It opens a direct list of that exchange with `newList`. The words for the
outcomes exist in `friend_parts.ts` and `source_errors.ts`. The total of a friend is never added to
another total. The two warnings of D-G4-7 also read the friend parts for `RP-29`. The closed group
stays with one exchange.

**D-G4-16. The generic call.** In `roym_federated_query`, `forward` and `execute_and_parse` take the
method name, the input and the answer type. A small trait on the answer says whether it breaks the
limits of a friend. Decode the frame once and only the last step by type, so that the component does
not hold the whole parser twice. Measure the size after this step alone.

## 6. Step-by-step changes

Each step builds, and its tests pass. Commit after each step.

**Pull request 1**

- **S1. Core.** `reputation/show.rs`, `check/show.rs`, the split of `check_shown_deal`, the rows in
  `RECORD_TYPES` and `CARD_TYPES`. A Rust test compares the card list with the Hub, so
  `cards/registry.ts`, `render.ts`, `samples.json` and two templates are in this step. T1 to T3.
- **S2. Sending.** Move `shown_deal` and the size check. `standing-card` and `show`. T4, T5.
- **S3. Receiving.** The two branches, the rules of D-G4-4, the two collections. T6, T7.
- **S4. Reading and upkeep.** `shown-records`, the 90 days. T8.
- **S5. Contract, parity and two nodes.** T9, T14, T15.
- **S6. The lines on a deal.** `types.ts`, `record_words.ts`. T11.
- **S7. The labels** as pure functions. T10, T11.
- **S8. The view.** Split `evidence_list.ts` first, with its tests unchanged. Then the slot and the
  panel. T12, T13.
- **S9. The places.** Replace `askSlot`, add the two new places, and remove `ask_slot.ts`. T13.
- **S10. Show my record** in the direct chat, with the words of Q6. Its class goes into `OPEN_WORK`
  ([messages.ts:65](../../../../crates/roym_web/ui/src/screens/messages.ts#L65)). T13.
- **S11. Stories 96 and 97** (Q7).
- **S12. Close part 1**: sizes, the change docs for what part 1 meets, the backlog rows of part 1, the
  import pass, `cargo dupes`, `mise run verify`.

**Pull request 2**

- **S13. Move the forwarding code** (D-G4-10) and make the call generic (D-G4-16), with no new
  behaviour. Every test of search passes unchanged. Measure the size.
- **S14. The friend part**: the three caps, the smaller item, `truncated`. T16, T17.
- **S15. Asking friends** and the limits. T18 to T20.
- **S16. `read-evidence` with parts.** T21, T22.
- **S17. The Hub part.** T23.
- **S18. Real nodes, the burst, the ceiling, and story 96.** T19, T22, T24.
- **S19. Close-out of M08G**: sections 8 and 9, the import pass, `cargo dupes`, `mise run verify`.

## 7. Tests and checks

### 7.1 Tests

| # | Kind | What it shows |
| --- | --- | --- |
| T1 | Unit, core | an unknown field is refused in both payloads; a standing card with a currency twice, a negative total or 17 currencies is refused |
| T2 | Unit, core | a shown deal: a signer who is no party, a quote, a disclosure, a settlement record, a missing half and another conversation are each refused; the checks of a contact's answer still pass unchanged |
| T3 | Unit, core and Hub | the card lists agree; a deal with 16 commitments fits in one card, with the printed size |
| T4 | Service | the standing card counts deals on both sides, one counterparty with two deals once, and no deal with one half; `obligation` fails, and nothing is signed; no formed deal |
| T5 | Service | a group chat is refused; an unformed deal is refused; the shown deal has no quote and no disclosures; a send that fails answers `sent: false` |
| T6 | Service | each rule of D-G4-4 in its order; a card passed on to another chat is refused; a stop between the two rows; the owner's own card gets only its summary |
| T7 | Service | an older record does not replace a newer one; the 51st deal of one signer; the 2 001st in all; the newest standing card wins also when it arrives first |
| T8 | Service | `shown-records` gives only this person's; 50 large rows stay under 1 MiB, with the printed size; the drive removes at 90 days, 20 a run, and goes on in the next |
| T9 | Contract | the shape of each new method; a stranger gets `-32013` for each |
| T10 | Hub, unit | closed group: 5 first-time customers give no label; 4 of 5 counted inside is 80% and shows it; 7 of 10 shows it, and 6 of 10 does not; exactly half inside is not inside; the subject and the reviewer are in no count; a truncated set |
| T11 | Hub, unit | the trust warning: a contact's opinion with no deal does not stop it, an unchecked record does not stop it, a failed read shows the other words; the 10-minute border; 5 and 6 deals in one day, over two sources; a demand before and after its time, with a decline in the record and with one in the response; no text says that the issuer did not answer |
| T12 | Hub | two shown deals with one counterparty count one; one publisher with a record and an opinion counts once |
| T13 | Hub | the three headings and their labels; opinions are outside the columns; no text has a number over two sources; at most 4 exchanges, `foundAt` first and only once; a redraw keeps the view, the ticks and the open form; a failed read touches only its own part; a new card redraws column 1; the view opens at each of the five places and never for the person themself; every refusal code has words in English and Hindi |
| T14 | Parity | 361 show a deal; 362 the standing card. Check that the numbers are still free. |
| T15 | Two-node | new `roym_shown_records_e2e.rs`: real signatures and addresses; Bob shows Alice a deal and the standing card; Alice reads both; Bob's own node makes a real sibling call for the total |
| T16 | Unit | a friend part: a large response is left out and `truncated` is set; large membership data is named; a record too large alone is skipped, and the next one is there; the totals always count all; a part never passes 96 KiB |
| T17 | Unit | without the new fields the answer is the same as before; the own page before friends keeps its cap also with a large first item of each list, with the printed size of the whole answer with 4 full parts (it must stay under 1 MiB) |
| T18 | Unit | each condition of D-G4-11 alone: no hops, a cursor of each kind, an anonymous caller, `max_hops` 0, a friend in `visited`, the caller as friend, no time left |
| T19 | Parity | the burst of [exchange_forward.rs:111](../../../../crates/roym_web/tests/dual_build_parity/exchange_forward.rs#L111) with searches and evidence reads mixed: at most 2 calls wait at once, and both kinds got a permit at least once |
| T20 | Unit | 60 and 61 forwarded reads a minute; they do not use up the searches or the 600 an hour; a call that only looks like a forwarded one counts as an ordinary one; 10 and 11 for one caller |
| T21 | Unit | `read-evidence`: a part with a record of another home exchange fails that record and no other; 5 parts, a source twice, a part of the answering exchange; labels are for the part's source; the budget runs out in the third part, and the rest is `not-checked` |
| T22 | Parity | 363 a forwarded read in both builds; the largest own page with 4 full parts is checked within 7 000 000 000 instructions, as in [read_evidence_ceiling.rs](../../../../crates/roym_web/tests/dual_build_parity/read_evidence_ceiling.rs). Print the time too. |
| T23 | Hub | a friend box with its own totals; **Read there** after a cut, after an error and after `not-checked`; an exchange that is read directly has no second box; an answer without its text has its line |
| T24 | Two-node | [roym_friend_exchanges_e2e.rs](../../../../crates/substrate/tests/roym_friend_exchanges_e2e.rs): a published record at the friend reaches the reader with its source; the friend is off, and the own records still come |

T15 and T24 are needed. Parity uses one owner for all services, so it hides a wrong signer or a wrong
address.

### 7.2 Checks

`mise run verify` as a background job, with no `--skip`, for each pull request.
`cargo xtask check-change-docs`. Break each rule of D-G4-4, D-G4-7, D-G4-11 and D-G4-14 once by hand,
and see that a test fails. Run the changed stories five times in a row.

### 7.3 How this plan uses earlier reviews

| Finding in an earlier review | Here |
| --- | --- |
| An owner cannot sign while it answers a stranger, and parity hides it | only an owner call signs (D-G4-2, D-G4-3); a friend signs nothing; T15, T24 |
| A failed sibling call decided a state | D-G4-3; T4 |
| A record signed by any key, or passed on | D-G4-1, D-G4-4; T2, T6 |
| A crash between two rows | D-G4-4; T6 |
| A new store was forgotten in the backup | D-G4-5 says it is in no backup, and what the person sees |
| Answer limits forgot the membership data | Q5, D-G4-12; T16, T17 |
| The cost of signatures was counted too low; repeated records over several reads | D-G4-9, D-G4-14; T21, T22 |
| A cursor was not passed on | friend parts have none, on purpose (D-G4-12) |
| The Hub said more than it knows | D-G4-7, D-G4-8; T11 |
| An open form was lost in a redraw | D-G4-6, S10; T13 |
| A code with no words in the Hub | T13 |
| Rules with no failing test | 7.2: break each rule once |
| A living doc still said the old thing | section 9 names each place |

### 7.4 Size

| File | Lines now | What this slice may add |
| --- | --- | --- |
| `roym_transaction/src/app.rs` | 758 | constants and one branch: at most 20 lines. The rest goes into `show_ops`. |
| `roym_transaction/src/app/sync.rs` | 672 | one branch |
| `roym_transaction/src/app/backup.rs` | 719 | nothing |
| `roym_exchange/src/app/evidence/read.rs` | 285 | the caps and the smaller item: about 80 lines |
| `roym_exchange/src/app/reputation_client/read/check.rs` | 357 | the shared budget: about 60 lines. The parts go into a new `parts.rs`. |
| `roym_web/ui/src/screens/messages.ts` | 1 284 | one slot replaced, one button |

| Component | Now (local build) | Estimate | Stop |
| --- | --- | --- | --- |
| `transaction` WASM | 4 245 088 | + 60 to 150 KB, part 1 | 4 500 000 (Q2) |
| `exchange` WASM | 4 153 980 | + 60 to 150 KB, part 2 | 4 400 000 (Q2) |
| Hub main script, `gzip -9` | 106 952 | + 300 to 1 000: one slot and two card templates | 112 640 |

The estimates are not measured. When a component passes its stop, stop and ask the owner.

## 8. Deferred backlog

Change in [deferred-backlog.md](../../deferred-backlog.md):

| Row | Part | Change |
| --- | --- | --- |
| "No Hub screen shows a deal to a third party" | 1 | resolved |
| "Nobody can ask their contacts before they send an offer" | 1 | resolved |
| "`docs/reputation-design-note.md` still says provider and consumer" | 2 | resolved |
| "`transaction` and `exchange` are close to their size limits" | both | the new limits and what is left |
| "Times of failure and cancel events can differ between the two nodes" | 2 | target TBD: no screen compares these times (`task.md`, section 5, question 2) |
| "More demo stories" | both | the new text of stories 96 and 97 |

Add:

| Row | Reason | Target |
| --- | --- | --- |
| **Shown records are in no backup** | After a restore the reader sees nothing in column 1. The signed cards are in `conversation.export`, but nothing files them again. | TBD |
| **The closed-group label sees one exchange only** | The exchange gives sets for its own records. A group that spreads over two exchanges is not seen. | TBD |
| **The thresholds of the labels are first values** | 70%, 5 reviewers, 10 minutes and 5 deals a day need real data. | TBD |
| **The Hub has no list of a person's deals** | Q4: the form in the chat lists them for one purpose only. | TBD |
| **A friend part has no next page** | The person reads the friend directly. | TBD |

## 9. Living docs and change docs at close-out

| Doc | What changes |
| --- | --- |
| [system-requirements-spec.md](../../../system-requirements-spec.md) | `[P2P-REP]` (line 1335) and its rows at 1528 to 1530: the three sources, shown records, the labels; the Envisioned note at 1548; friend exchanges at 392 also pass on evidence reads |
| [system-architecture.md](../../../system-architecture.md) | lines 1058 to 1060 (reading), 1182 (`transaction`), 1239 (the friend arrow also has `.evidence`), 1445 (Envisioned), 3182 (thirteen card types become fifteen) |
| [developer-guide.md](../../../developer-guide.md) | line 1837 (friends), 2039 and 2061 (`exchange.evidence`), 2139 (`read-evidence`), 2211 (the new payloads), 2217 (the new methods), 3202 (the card list), 3218 (`deal.present` is for developers) |
| [roym-integrated-experience-spec.md](../../../roym-integrated-experience-spec.md) | lines 506 and 839 (cards), 1000 (friends), and line 540, "Payment evidence is not a public listing field": ADR-0032 changed what is true. It must say what an evidence record shows and that amounts stay hidden. |
| [TERMINOLOGY.md](../../../TERMINOLOGY.md) | shown deal, standing card, three sources, friend part |
| [traceability-matrix.md](../../traceability-matrix.md) | row `[P2P-REP]` (line 68), and a row for each `RP-*` criterion that has none |
| [demo.md](../../../demo/demo.md) | stories 96 and 97 |
| `AGENTS.md` | the `roym` paragraph: the new `transaction` methods and collections, the new fields of `exchange.evidence` and `.read-evidence`, the shared permit |
| [reputation-design-note.md](../../../reputation-design-note.md) | Rewrite it (791 lines). Say what is built, link the living docs, keep only the ideas that are still open, and mark them as ideas. Use quote author and counterparty, not provider and consumer. |

Change docs, each fact only in the doc that owns it:

- **RP**: the test names of `RP-2`, `RP-26` to `RP-31`, `RP-33` and `RP-34`; the deviations of 2.3;
  the task box of G4; the Close-out checklist; `status: done`. No `RP-*` row may have an empty test
  cell.
- **VX**: `VX-12`, `VX-38`, `VX-41`, `VX-51`, `VX-55`. It stays `draft`.
- **EM**: the deviation about the shared permit.
- **OB** and **AG**: no text changes, unless a statement there is now false. Check `OB-27` and open
  question 14.

Then [task.md](task.md): the status line and a "G4 result" paragraph. [status.md](status.md): the row
of G4, and that M08G is complete.

## 10. Exit criteria

1. A person sends a deal and a standing card, and the other person's Hub shows both with their labels
   (T15, story 97).
2. The view shows three labelled sources, with opinions apart, and no number merges them (T13).
3. Each label follows its rule at its border values (T10, T11).
4. A shop with five first-time customers has no closed-group label (T10).
5. A forwarded read brings a friend's records with their source, and each is checked against that
   source (T21, T24).
6. A large response cannot hide a record: the totals and `truncated` say that more exists (T16).
7. At most 2 forwarded calls wait at once, with both kinds mixed (T19).
8. Search works exactly as before (every existing test of it, unchanged in S13).
9. Every `RP-*` row names its test, and the RP doc is `done`.
10. `mise run verify` passes for each pull request, and the sizes are under their stops.

## 11. What G4 does not do

- One merged score, or a rank that uses reputation. Never.
- Send opinions as source 1, or a deal's amounts, quote or hidden fields.
- Prove that a person shows all their deals. The view says "chosen by the participant".
- Ask contacts of contacts, or friends of friends.
- Carry mailbox receipts, or show the "no answer" levels that need one.
- Pass on the *writing* of evidence or opinions through a friend.
- Hide a friend's record because this exchange removed its signer.
- Rate, weigh or sample counterparties.
- Add a screen that lists all of a person's deals.
- EEP transfer, and evidence without a deal (M08H).
