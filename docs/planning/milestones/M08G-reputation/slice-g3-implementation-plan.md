# M08G slice G3 — Contact questions: implementation plan

**Reader:** the developer who builds this slice, and the reviewers of the plan and the code.

**Goal:** before a person agrees to a deal with somebody, they can ask their own contacts "did you
have a deal with this person?". A contact who had one sees the question, and chooses what to show:
a deal, their own opinion, or nothing.

Base: `main` at `fb02f83e`, which has G1a, G1b, G1c and both parts of G2. The line numbers below are
from that commit. Branch: `feat/m08g-g3-contact-questions`. Written 2026-12-30 by Claude Opus 5.6,
and changed the same day after [plan review rounds 1 to 3](slice-g3-review.md).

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
  "Contact questions (G3)" completely. This plan does not repeat every rule of it.
- **The VX doc**: [roym-value-exchange/change.md](../../changes/roym-value-exchange/change.md), the
  rules of source 2 ("Evidence from the reader's contacts").

`task.md` names exactly these two change docs for G3. There is no other.

### Terms used in this plan

| Term | Meaning |
| --- | --- |
| **Asker** | The person who asks. |
| **Contact** | The person who is asked. The asker added them by hand. |
| **Subject** | The person that the question is about. |
| **Question** | A signed `reputation-question` card from the asker to one contact. |
| **Answer** | One to eight signed `reputation-answer` cards from the contact. Each holds one deal or one opinion. |
| **Subject hash** | SHA-256 of 16 random bytes (the *salt*) and the subject's DID. The question holds this and not the DID. |
| **Formed deal** | A deal for which this node holds the receipt halves of both parties. |
| **Kept opinion** | An opinion about a deal with no home exchange. It stays on its author's node. |
| **Home exchange** | The exchange that a deal names, where its opinions are published. |
| **Drive** | The work that `transaction` does when the node wakes it: every 30 s, and on each message. |
| **Sibling** | Another service of the same Roym installation. A sibling call never leaves the node. |

## 1. What G3 does, in one paragraph

G3 adds no wire method. Both cards travel as normal messages of a direct conversation. The
asker's `transaction` signs one question for each contact. The contact's `transaction` files it,
checks who sent it, and compares the hash with the other parties of its own formed deals. When one
matches, the Hub of the contact shows the question, and the person chooses what to send. The
asker's `transaction` checks each answer and keeps what it proves. The Hub shows the ask form and
the answers at the three places where a person is about to agree to a deal. A person who makes the
offer has no such place before they send it. They get one with the view of G4.

## How this is shown to an end user

- You get an offer from somebody you do not know. Under it is **Ask my contacts about this
  person**. Press it, choose some contacts, and press **Ask**.
- Each contact gets a message from you. If they never had a deal with this person, their Hub says so
  to them, and nothing is sent back to you.
- If they had one, their Hub asks them what to show you. They tick a deal, or their own opinion, and
  press **Send**. They can also send nothing.
- You see the answer under the same offer: "From your contact Bob", with the deal and Bob's words.
- If nobody answers, the Hub says that this says nothing bad about the person.
- In **Safety** you can choose that your Hub never offers to answer such questions.

For a developer:

- `cargo nextest run -p syneroym-roym-transaction contact_ops` runs each rule for the question and
  the answer.
- `cargo nextest run -p syneroym-substrate --test roym_contact_questions_e2e` shows three real
  nodes: one asks, one answers with a kept opinion, and the third is the subject.
- `mise run demo` shows the same on screens (story 97).

## 2. Points for the owner

### 2.1 Questions

All six are answered. On 2026-12-30 the owner accepted every recommendation. The rest of this
plan follows these answers.

**Q1. How many pull requests?**

- **(a) One (recommended).** G3 is a medium slice. No old wire method changes, and the Hub part is
  one form, one list and one setting. You review one text and one CI run.
- (b) Two, the node and then the Hub, as in G2. Each is easier to read, but you review twice.

**Decided 2026-12-30, owner:** (a), one pull request.

**Q2. Where does the signed text of a published opinion come from?** An answer must hold the signed
opinion. But `transaction` deletes that text when the home exchange accepts it
([state.rs:197](../../../../crates/roym_transaction/src/app/outcome_ops/state.rs#L197)). It also
does not know when the opinion was published. The rule is "send it only when the home exchange
published it".

- (a) Keep the text in `transaction` for ever, and read the last known state from
  `exchange.deal-watches`. This needs no network call. But the watch can stop before publication
  ([watches.rs:68](../../../../crates/roym_exchange/src/app/reputation_client/watches.rs#L68)), so
  some published opinions could never be sent. A restored node has no text. It also changes the
  storage rule of the RP doc.
- **(b) Ask the home exchange at the moment of sending (recommended).**
  `exchange.read-opinion-state` already gets the own opinion with its signed text, and drops the
  text. It can return it on request. The answer is then always the published version, also after a
  restore. When the home exchange does not answer, the opinion cannot be sent, and the Hub says so.
  The deal can still be sent.

**Decided 2026-12-30, owner:** (b), ask the home exchange at the moment of sending.

**Q3. Where does the Hub ask, until G4 builds the three-source view?**

- **(a) Under the home exchange notice, at the three places where a person can agree
  (recommended):** a quote, an as-listed offer and a bid. These places already know the other
  party's DID. G4 moves the same part into its view.
- (b) On the contact's own page. The person then has to paste the DID of the subject.
- (c) No screen before G4. Then nobody can see G3.

**Decided 2026-12-30, owner:** (a), under the home exchange notice at the three places.

**Q4. The size limit of `transaction`.** The limit is 3 900 000 bytes, and 7 676 are left. G3 must
add code there, because only `transaction` holds the deals.

- **(a) Set 4 000 000 now (recommended).** The estimate for G3 is 50 to 90 KB. It is not measured.
  G4 also adds code there (the standing card), so tell the owner how much is left at the end.
- (b) Set 4 100 000 now, so that G4 does not have to ask again.
- (c) Put the code in another service. It would have to read every deal through sibling calls.

**Decided 2026-12-30, owner:** (a), 4 000 000 bytes.

**Q5. The texts of the Hub.** English texts are part of the main script. It has 109 507 bytes
(`gzip -9`), and the stop is 112 640. So 3 133 bytes are left for G3 and G4 together. G3 needs about
40 texts, which is roughly 1 500 to 2 500 bytes.

- (a) Add the texts to `en.ftl` as before. G4 then very likely passes the stop.
- **(b) Move the reputation texts to a file that loads with the lazy parts (recommended).** Today
  they are about 4 000 bytes of the main script (measured with `gzip` on the text file, with and
  without them). A few must stay, because the main script draws them. The G2 plan already named
  this way. It changes how texts load, so it needs your yes.
- (c) Raise the stop.

**Decided 2026-12-30, owner:** (b), move the reputation texts to a file that loads with the lazy
parts.

**Q6. The demo story.** The demo has two nodes, Alice and Bob. This story needs three people, each
with their own signed records.

- **(a) Story 97 starts a third node for itself and stops it at the end (recommended).** `bootNode`
  can do it. The other stories do not change. The cost is some minutes more (not measured) in a run
  that must stay under 30 minutes.
- (b) A story with two nodes that ends at "no answer". It does not show the feature.
- (c) No story, only the three-node test. AGENTS.md asks for a story when a viewer can see
  something new.

**Decided 2026-12-30, owner:** (a), story 97 starts a third node for itself.

### 2.2 Points found while reading

1. **The sender of a question can be checked with what exists.** The author of a direct message is
   the verified address of the other node, and the conversation id is computed from both addresses
   ([transport.rs:399](../../../../crates/conversation/src/transport.rs#L399),
   [:416](../../../../crates/conversation/src/transport.rs#L416)). The contact row holds the address
   of each person ([profile.rs:17](../../../../crates/roym_core/src/method/profile.rs#L17)). So
   "the signer is the contact on the other side" needs no new wire rule.
2. **Both people must have each other as a contact.** The contact's node finds the asker in its own
   contact list. A person who did not add the asker cannot answer. The Hub tells that person why,
   and does not tell the asker. This is what the RP doc asks for.
3. **`counterparties` counts deals that never formed**
   ([counterparties.rs:27](../../../../crates/roym_transaction/src/app/counterparties.rs#L27)).
   `formed_only` is new. The fix of the other party's DID is merged (PR 461).
4. **A waiting message can be taken back.** It is tried for 30 days, but
   `conversation.delete-message` stops further tries
   ([host_impl.rs:318](../../../../crates/conversation/src/host_impl.rs#L318)). So the rule "cards
   not sent before the question expires are dropped" can be built (D-G3-9).
5. **`file_incoming_card` does not pass on the author of the message**
   ([sync.rs:461](../../../../crates/roym_transaction/src/app/sync.rs#L461)). `CardRow` has no field
   for it. The two new card types are filed there, before the dispatch, where the message is at
   hand.
6. **`cards` rows are in the export, and an own card is stored with its full payload**
   ([app.rs:536](../../../../crates/roym_transaction/src/app.rs#L536)). An answer would put the
   whole deal there a second time. D-G3-8 stores a short summary instead.
7. **One guest call has 5 s**
   ([sandbox.rs:68](../../../../crates/core/src/config/sandbox.rs#L68)). Asking 20 contacts in one
   call can pass it, and a failure in the middle is hard to explain. So one call asks one contact,
   and one call sends one answer card (D-G3-2, D-G3-6).
8. **RP-2 and VX-38 say that no screen shows a deal to a third person.** The answer form of G3 is
   the first one. It sends no quote and no disclosures. `deal.present` still has no caller in the
   Hub.
9. **A large answer needs both nodes online at the same time.** A mailbox takes a card of at most
   13 KiB ([card.rs:41](../../../../crates/roym_core/src/card.rs#L41)). A deal has three signed
   records, so many answers are larger. They wait on the contact's node and go when both nodes are
   up, until the question expires. T4 prints the sizes. Tell the owner if a deal with one
   commitment does not fit in 13 KiB.

### 2.3 Deviations the implementer writes

Write each one in `## Deviations` of the **RP doc**. All of them are about its design.

- One question and one answer card per local call (D-G3-2, D-G3-6).
- A `no-match` is checked again while the question is open (D-G3-3).
- The asker's own node also keeps the limit of 10 questions a day to one contact (D-G3-2).
- An answer has at most 8 cards (D-G3-6).
- An answer that was signed in time is accepted when it arrives late (D-G3-7).
- The checked view of an answer is in no backup. The signed card is in `conversation.export`, and a
  few large answers can make the full backup fail (D-G3-10; owner, 2026-12-30).
- `exchange.read-opinion-state` can return the signed text of the own opinion (Q2).
- The new size limit of `transaction` (Q4), and where the texts are (Q5).

## 3. What G3 meets

### 3.1 Criteria, per change doc

Write the test names into the Test cell of the doc that defines the row, and only there.

| Doc | Rows | What G3 adds |
| --- | --- | --- |
| RP doc | RP-23 | the question, its salt and hash, one for each contact |
| RP doc | RP-24 | who gets an answer, about whom, and what an answer may hold |
| RP doc | RP-25 | the daily limit, and the words for "no answer" |
| RP doc | RP-36 | the checks of the asker's node |
| RP doc | RP-21 | the open part: a kept opinion can be shown on request |
| RP doc | RP-2 | the first screen that shows a deal to a third person. The `deal.present` half stays open. |
| VX doc | VX-42 | the open part: a held opinion is shown when its author agrees. Point to RP-21 and RP-24. |
| VX doc | VX-53 | the second sentence. Point to RP-21. |
| VX doc | VX-38 | the note about the missing screen. Point to RP-36. |
| VX doc | VX-41 | not met. G4 builds the view with three sources. |

VX-43 stays as it is: G3 only makes sure that an answer does not break the seal (T9).

### 3.2 Schema and record versions

- Two rows in `RECORD_TYPES` ([record.rs:19](../../../../crates/roym_core/src/record.rs#L19)) and in
  `CARD_TYPES` ([card.rs:11](../../../../crates/roym_core/src/card.rs#L11)), both version 1:
  `reputation-question` and `reputation-answer`.
- `SCHEMA_VERSION` of `transaction` goes from 15 to 16
  ([app.rs:77](../../../../crates/roym_transaction/src/app.rs#L77)). There is no migration.
- `exchange` keeps version 15. No row of it changes.

## 4. Behaviour-change audit

| # | What changes | Who notices |
| --- | --- | --- |
| B1 | Two new card types. An older node shows them as an unknown card. | every node that gets one. The product is not released. |
| B2 | `transaction.counterparties` takes `formed_only`, default `false`. | nobody. Its callers send no such field: [personal_rank.ts:20](../../../../crates/roym_web/ui/src/exchanges/personal_rank.ts#L20), [shapes_transaction.rs:494](../../../../crates/roym_web/tests/method_contract/shapes_transaction.rs#L494), and its own tests. |
| B3 | `transaction` depends on `profile`. | the manifest, `ROYM_BINDINGS`, and the test that compares them |
| B4 | `exchange.read-opinion-state` takes `with_signed_text`, default `false`, and can answer `mine_signed_text`. | nobody without the flag. Its only caller today is [outcome_panel.ts:131](../../../../crates/roym_web/ui/src/reputation/outcome_panel.ts#L131). |
| B5 | Eight new local methods of `transaction` (section 5). The router sends the prefix `transaction.` there, for the owner only ([router.rs:53](../../../../crates/roym_core/src/router.rs#L53)). | the Hub |
| B6 | `transaction.drive` also takes back expired cards and removes old rows, at most 20 a run. | nobody |
| B7 | `transaction.export` has three new sections and version 16. A bundle of version 15 is refused. | a person with an old bundle. The PR text says so. |
| B8 | `transaction.thread` adds `standing` to the data of a question card. | the Hub |
| B9 | The reputation texts load with the lazy parts (Q5). | nobody, if every screen that uses them waits for the file |

**What stays.** Every wire method and its input. The time rules of opinions. The record types of G1
and G2. The first-contact rule and blocking: a question is a normal message. The order of search
results. `deal.present`. No `roymctl` command calls a changed method
(`apps/roymctl/src/commands/roym/`).

## 5. Decisions this plan makes

New Rust code goes into `crates/roym_transaction/src/app/contact_ops.rs` and
`contact_ops/{ask,receive,choose,answer,accept,store,backup,upkeep}.rs`.

| Method (owner only) | Input | Output |
| --- | --- | --- |
| `transaction.ask-contact` | `{ subject_did, contact_did }` | `{ question_id, state, expires_at_secs }` |
| `transaction.asked-contacts` | `{ subject_did }` | the questions about the subject, newest first, at most 40, each with the number of parts that arrived |
| `transaction.contact-answers` | `{ question_id }` | the checked answers to one question, at most 8 |
| `transaction.contact-questions` | `{}` | the unexpired received questions that are `waiting` or `begun`, at most 100. It checks `no-match` questions again first. |
| `transaction.contact-question` | `{ asker_did, question_id }` | what this person may send, and what they sent already: `of`, and for each noted item its `kind`, `agreement`, `part` and `sent` |
| `transaction.answer-contact` | `{ asker_did, question_id, item, of }` | `{ part, of, sent }`; `sent: false` when the card did not go |
| `transaction.decline-contact` | `{ asker_did, question_id }` | `{}` |
| `transaction.contact-settings` | `{ answer_contacts? }` | `{ answer_contacts }`; writes when the field is given |

Every input has `deny_unknown_fields`.

**D-G3-1. The records.** The two payloads are in the RP doc, under "Records". Both have
`deny_unknown_fields`. The expiry is only in the payload of the question, never in the envelope. The
envelope subject is the contact for a question and the asker for an answer. The person of the
question is never the envelope subject, because the question must not name them. A check in
`roym_core` fixes the formats: `question_id` and `salt` are 32 lower-case hex characters, and
`subject_hash` is 64. A card with anything else is refused before any hash is made.

**D-G3-2. Ask one contact.** The node refuses, in this order:

| Code | When |
| --- | --- |
| `subject-is-owner` | the subject is the owner |
| `contact-is-subject` | the contact is the subject |
| `not-a-contact` | `contacts.get` has no row, or the row has no address |
| `already-asked` | an unexpired question to this contact about this subject exists, and its answer is not lost (below) |
| `too-many-contacts` | 20 unexpired questions about this subject exist, without those with a lost answer |
| `too-many-questions` | 10 questions to this contact in the last 24 hours |

Then it opens the conversation by `person_did`, takes 32 random bytes from `fresh_salts` (16 for the
salt, 16 for `question_id`), and signs. It stores the row before it sends, so a crash cannot leave a
sent question that nobody knows. A row has the state `not-sent` until the send gave a message id.
The card can still arrive, when the node stopped in between or the failure was not clear. So an
answer to such a question is accepted (D-G3-7). A `not-sent` question does not count for the limits,
and the person can ask again. The last limit equals the limit of the receiver. Without it, the
receiver would drop the question in silence.

**A lost answer** is a question where more parts arrived than answers are stored. This happens after
a restore (D-G3-10). The person can ask that contact again at once. The daily limit still counts the
old question, because the receiver counts it too.

**D-G3-3. File a question.** These rules run only for an incoming message.
[`file_incoming_card`](../../../../crates/roym_transaction/src/app/sync.rs#L461) also sees an own
card when its card row is missing, for example after a crash. For an outgoing card of the two types
it stores only the summary row of D-G3-8. The contact's node checks an incoming question in this
order. The first rule that matches decides.

| # | Rule | Result | Question row |
| --- | --- | --- | --- |
| 1 | the record and its formats are valid, and `conversation` is the one it came in | else the card is refused | no |
| 2 | it expires at most 3 days after it was signed, and it was not signed in the future (1 day tolerance) | else the card is refused | no |
| 3 | this asker has no row with this `question_id` | a row with the same record id stays exactly as it is, and only the card row is written. A row with another record id: the card is refused. | kept |
| 4 | the setting is `ask` | else `off` | no |
| 5 | it is not expired | else `expired` | no |
| 6 | the signer is a contact, and that contact's address is the author of the message | else `not-a-contact` | no |
| 7 | fewer than 10 question rows of this asker in the last 24 hours, by the time received | else `too-many` | no |
| 8 | the hash does not match the asker's own DID | else `about-the-asker` | yes |
| 9 | the hash matches a DID of `counterparties { limit: 500, formed_only: true }` | `waiting`, else `no-match` | yes |

- The row's id is `<asker_did>|<question_id>`, so one asker cannot use up the ids of another.
- Only a contact can create a row, and at most 10 a day. So strangers cannot fill the store or the
  export. For a result with no row, the summary in the card row keeps the state.
- Rule 3 covers a crash between the question row and the card row. It also covers a card that is
  sent again: a declined or answered question does not come back, and the noted items stay.
- When `contacts.get` fails, nothing is decided. The sync returns an error and writes no row. The
  drive tries a chat 5 times
  ([drive.rs:26](../../../../crates/roym_transaction/src/app/drive.rs#L26)). The next message, or
  opening the chat, tries again, because the place in the chat did not move. An expired question
  never gets to this call.
- `no-match` can be wrong for a moment: the drive can file the question before the message that
  completes the deal. So `transaction.contact-questions` checks the unexpired `no-match` rows again,
  at most 100, with one read of the deals, and sets `waiting` where one matches now. While the
  setting is `off` it checks nothing and returns an empty list.

Filing sends nothing and signs nothing. So the rule that a node does not sign for its owner while it
answers a stranger is not touched.

**D-G3-4. Nobody but the contact learns the result.** No state of D-G3-3 goes out. The asker's Hub
shows the same words for "no deal", "off", "declined" and "not a contact".

**D-G3-5. What a person may send.** `transaction.contact-question` lists the 20 newest formed deals
with the subject. Each has the date, the state, and the opinion if there is one:

- `kept`, for a deal with no home exchange;
- `at-exchange` with the name of the exchange, for each deal with a home exchange and an own opinion
  row, unless the withdrawal of that opinion was accepted. The state of the row does not matter. A
  `stopped` row can mean that only a change was refused, and the exchange still shows the version
  before it. After a restore it can mean that this node does not know.

The answer also has `of` and the noted items of D-G3-6. So the form can open again after a reload:
it shows what went, offers **Send again** for an item that did not go, and keeps the number of
cards.

The Hub calls `exchange.read-opinion-state` when the person ticks such an opinion, not for every
deal when the form opens. It keeps the tick only when the opinion is published, and else says why
not. The node checks this again when it sends.

**D-G3-6. Send one card.** `item` is `{ kind: "deal" | "opinion", agreement }`, and `of` is the
number of cards the person chose, 1 to 8.

First the node looks for the item on the question row. If it was sent already, the node gives the old
`part` and `of` with `sent: true`, and does nothing else. This check comes before the state and the
expiry of the question. So a repeat of the last card, after its reply was lost, never gives
`question-closed` or `question-expired`.

Else the node does this in order:

1. It builds the payload. For an opinion at an exchange it asks the exchange here. A failure in this
   step notes nothing.
2. It notes the item on the row as **not sent**, with its `part`, and stores the row. `part` is the
   lowest number from 1 to `of` that no noted item has. When no number is free, the code is
   `bad-count`. The first noted item fixes `of`, and the question is now `begun`.
3. It signs the card and sends it.
4. It marks the item **sent**, with the message id, only when `conversation.send` gave one. When all
   `of` items are sent, the question is `answered`.

| What happens | Then |
| --- | --- |
| the item is sent already | the old `part` and `of`, and `sent: true`; no second card, also when the question is answered, ended or expired |
| the item is noted and not sent | the card is made and sent again, with the same `part` and `of` |
| the send was clearly refused (`SendCardError::Refused`), and this same call made the note | the note is removed. When no other item is noted, `of` is free again and the question is `waiting`. `sent: false` |
| the send of an older note was clearly refused | the note stays, because the card of an earlier try may be in the outbox; `sent: false` |
| the send failed in another way, or the node stopped | the note stays, because the card may be in the outbox. The answer is `sent: false`, and the Hub offers **Send again**. |
| another item comes while one is noted and not sent | it is sent, with its own part. The noted item keeps its part and can go later. |

The asker keeps the first card of a part, so a second card for the same part does no harm.

A noted card can become impossible to send, for example when the opinion was withdrawn meanwhile. It
does not stop the other items. `transaction.decline-contact` also ends an answer that has begun:
**Send nothing more**. The cards that went stay with the asker.

The Hub sends the opinions first, and the deals after them. So when the first opinion cannot go,
`of` is not fixed yet, and the person can still send only the deal. When a later opinion fails, the
asker sees "1 of 3 parts arrived". The Hub read each state when the person ticked it, so this is
rare.

What a card holds:

- A deal goes as both halves and the newest progress record, with no quote and no disclosures. Reuse
  `load_deal` and `snapshot`
  ([collect.rs:49](../../../../crates/roym_transaction/src/app/outcome_ops/collect.rs#L49)). They
  are `pub(super)` today and become visible to the app.
- A kept opinion goes with the signed text from its row. After a restore the row has the words, but
  no signed text
  ([backup.rs:18](../../../../crates/roym_transaction/src/app/outcome_ops/backup.rs#L18)). Then the
  node signs the same words again, through `write_opinion`
  ([opinion.rs:59](../../../../crates/roym_transaction/src/app/outcome_ops/opinion.rs#L59)), and
  stores the result. The owner makes this call, so the node may sign. The new record has a new
  signing date.
- An opinion at an exchange goes with the text from `exchange.read-opinion-state` (Q2). The state
  must be `published`, the opinion must be checked, and it must not be withdrawn or removed.

Codes: `question-unknown`, `question-expired`, `question-closed` (neither waiting nor begun),
`item-not-allowed` (not a formed deal with the subject, or no such opinion), `bad-count`,
`opinion-not-published`, `opinion-withdrawn`, `home-exchange-silent`, `answer-too-large`.

**D-G3-7. Accept an answer.** For an incoming message only (D-G3-3), the asker's node checks:

1. an own question row with this `question_id` exists, for this conversation, and the signer is the
   contact it was made for. The state may be `not-sent`: the answer proves that the question
   arrived, and the row then becomes sent;
2. the answer was signed before the question expired. It may arrive later, because a contact can be
   offline for days;
3. exactly one of `presentation` and `opinion` is there, `part` is 1 to `of`, and `of` is at most 8
   and the same in every card of the question;
4. this part, and this deal with this kind, was not stored before. The first one stays. The second
   card gets a summary row with `repeat: true`, changes nothing, and the Hub hides it, because an
   honest contact can send a card twice (D-G3-6). When the stored answer has the same record id, the
   node writes only what is missing, because it stopped between the rows;
5. a deal: `proved_view` and the two parties are the contact and the subject
   ([check.rs:114](../../../../crates/roym_core/src/reputation/check.rs#L114),
   [:156](../../../../crates/roym_core/src/reputation/check.rs#L156)); no settlement, failure or
   step records;
6. an opinion: `open_opinion`, then `check_opinion` with the exchange that the opinion names, then
   `check_opinion_contents`
   ([opinion.rs:30](../../../../crates/roym_core/src/reputation/check/opinion.rs#L30)). The author
   is the contact, and the subject is the subject.

The two pure checks go to `roym_core/src/reputation/check/contact.rs`, so that they have unit tests
without a node. A card that fails is refused, with the code as the reason. The node writes the
answer row, then the sent row, then the card row. The sent row keeps `of` and the parts that
arrived, as a list, so that a part never counts twice. The asker's node cannot prove that a home
exchange published the opinion. The contact's node checks it. The Hub does not say "published" for
such an opinion.

**D-G3-8. What is stored.**

| Collection | One row for | In the export |
| --- | --- | --- |
| `contact_questions_sent` | a question that the owner sent | yes, the newest 100 |
| `contact_questions_received` | a question that the owner got | yes, at most 100 unexpired rows: `waiting` and `begun` first, then the newest of the others |
| `contact_answers` | one accepted answer, as a checked view with no signed text | no |
| `contact_settings` | one row with `answer_contacts` | yes |

`ensure_collections` makes them, with indexes on `subject_did`, `asker_did`, `expires_at_secs` and
the mark of D-G3-9. A received row keeps the salt and the hash, for the second look at `no-match`.
The `cards` row of both card types holds a summary: `question_id`, `expires_at_secs`, `part`, `of`
and `kind`. When a received question got no question row, it also has `standing`: `off`, `expired`,
`not-a-contact` or `too-many` (D-G3-3). It holds no salt, no hash, no deal and no opinion. This is
true for an own card too, in `file_own_card` and when a sync files an own card. `transaction.thread`
adds `standing` and, for the person who may know it, `subject_did`. It reads them from the question
row, as it does for quotes
([thread.rs:117](../../../../crates/roym_transaction/src/app/thread.rs#L117)). When there is no
question row, `standing` comes from the summary, and there is no `subject_did`.

**D-G3-9. Upkeep.** `transaction.drive` does this, oldest first:

- after a question expired: it asks for the delivery status of the own cards of that question (the
  row keeps their message ids), and deletes those that still wait, with `ask_peer: false`. A card
  that was delivered stays. When all cards of the row are done, the row gets a mark. The drive reads
  only rows without the mark, through an index. **The limit is 20 cards a run**, not 20 rows. A row
  with more cards than are left goes on in the next run, so each card has its own mark in the row;
- 90 days after a question expired: it removes the question row and its answers, at most 20 rows a
  run.

A failure is a warning of the drive and stops nothing else. The next run tries again. The upkeep
runs after the drive has stored its own state, so a run that is out of time loses no state.

**D-G3-10. Backup.** Two exports hold something of a question:

- `transaction.export` has the three sections of D-G3-8, and no signed text of an answer.
  `contact_ops/backup.rs` checks each row strictly.
- `conversation.export` has the body of every chat message
  ([backup.rs:52](../../../../crates/roym_conversation/src/app/backup.rs#L52)). So the signed
  question and answer cards are in it, with the deal and the opinion. It writes a body at about 7
  times its size, and it is one answer of at most 1 MiB. So a few large answers can fill it, and
  then the whole `roymctl roym backup` fails. The owner accepted this limit on 2026-12-30. The
  [backlog](../../deferred-backlog.md) row about the 1 MiB limit names it.

After an import, a card of the two types cannot be checked again. `write_imported_cards`
([backup.rs:638](../../../../crates/roym_transaction/src/app/backup.rs#L638)) gives it the reason
`contact-card-from-backup`, and the Hub says "This card came from a backup, and it cannot be checked
again". The asker's checked view is gone, but the sent row still says how many parts arrived. So the
Hub says "Bob answered. The answer cannot be shown after a restore. You can ask again.", and not "No
answer". Asking again is allowed at once (D-G3-2). A waiting question can still be answered, because
its row is there.

**D-G3-11. The Hub.** All of it is lazy, except the small slots.

- `contacts/ask_slot.ts`: a closed line under the home exchange notice, at
  [messages.ts:1044](../../../../crates/roym_web/ui/src/screens/messages.ts#L1044),
  [as_listed_tap.ts:344](../../../../crates/roym_web/ui/src/screens/as_listed_tap.ts#L344) and
  [bids.ts:152](../../../../crates/roym_web/ui/src/wants/bids.ts#L152). It follows
  [outcome_slot.ts](../../../../crates/roym_web/ui/src/reputation/outcome_slot.ts#L27): what is open
  stays open after a redraw.
- `contacts/ask_panel.ts`: the list of contacts, favourites first, without the subject; at most 20;
  one call after another, with the result beside each name. Below it are the answers.
- `contacts/answer_card.ts`: a deal or an opinion of a contact. It reuses `signedText`,
  `recordWords` and the rating words. It does not use the exchange cards, because they speak of
  membership and of the day the exchange received a record.
- `contacts/question_slot.ts` and `question_panel.ts`: a notice at the top of **Messages** when
  questions wait, and the form that chooses what to send. A question with an answer that has begun
  stays in the notice: "You sent 1 of 3." The same form opens from the card in the thread.
- **What draws them again.** No new event is needed. `transaction` records `transaction.card` for
  each new card ([cards.rs:58](../../../../crates/roym_transaction/src/app/cards.rs#L58)), after the
  question row or the answer row is written. The open ask panel and the notice listen with `onFeed`,
  as the badge of Matches does
  ([badge.ts:34](../../../../crates/roym_web/ui/src/matches/badge.ts#L34)). They look at `kind` and
  at `kinds`, because the events of one chat are joined, and they read again after `reload`. They
  stop when their element leaves the page. A new read does not touch a form that the person has
  begun.
- The two forms are added to `OPEN_WORK`
  ([messages.ts:63](../../../../crates/roym_web/ui/src/screens/messages.ts#L63)), so a redraw does
  not throw away a choice.
- **Safety** gets one checkbox, below the first-contact limit
  ([safety.ts:187](../../../../crates/roym_web/ui/src/screens/safety.ts#L187)).

**D-G3-12. Words that must be exact.** In English and in Hindi:

- Before asking: "Each contact sees that you asked. The question does not name the person, but
  somebody with changed software can guess the name." The first sentence is also true for a contact
  who never answers.
- No answer: "No answer yet. This says nothing about the person." After 3 days: "No answer. This
  says nothing about the person." Never "no deal" and never "declined".
- An answer that is not complete: "1 of 2 parts arrived."
- An opinion that cannot be ticked: "Others cannot read this opinion yet", "You took this opinion
  back", or "The exchange does not answer now".
- Before sending: the person's name from the contact list, what they will see, and "They can keep it
  and show it to others."
- Count contacts, never cards: "2 of 5 contacts answered."

**D-G3-13. Texts.** The texts go to `i18n/reputation/en.ftl` and `i18n/reputation/hi.ftl`. The
folder is needed, because every `.ftl` file directly in `i18n/` counts as a language
([i18n.ts:26](../../../../crates/roym_web/ui/src/i18n/i18n.ts#L26)). `taxonomy/` already works this
way. A function `loadReputationTexts()` adds the English file to the bundles, and every lazy part of
`reputation/` and `contacts/` waits for it before it draws. The Hindi file loads with Hindi, as the
taxonomy does. The tests of the texts read all folders. Texts that the main script draws stay in
`en.ftl`, and a test keeps it so (T17).

## 6. Step-by-step changes

Each step builds, and its tests pass. Run `cargo nextest run -p <crate>` after each one.

- **S0. Checks first.** Measure both WASM files and the Hub main script, and write the numbers in
  section 7.4. Run `mise run build:roym` before any parity test, or the WASM side runs old code.
- **S1. Records and pure checks** in `roym_core`: the payloads, the constants, `subject_hash`,
  `check/contact.rs`, the rows in `RECORD_TYPES` and `CARD_TYPES`. A Rust test compares `CARD_TYPES`
  with the Hub's list, so [registry.ts](../../../../crates/roym_web/ui/src/cards/registry.ts),
  `render.ts`, `samples.json` and two small templates change here too. Until S5 the dispatch refuses
  the new types. T1 to T4.
- **S2. `formed_only`** in `counterparties`. Both halves are there. T5.
- **S3. The edge to `profile`**: [roym.toml:87](../../../../crates/roym_core/app/roym.toml#L87) and
  its comment, and [roym.rs:342](../../../../crates/substrate/src/runtime/roym.rs#L342).
- **S4. Storage**: the collections, the setting, `SCHEMA_VERSION` 16,
  `transaction.contact-settings`.
- **S5. Ask and file a question** (D-G3-2, D-G3-3): `ask.rs`, `receive.rs`, the branch in
  `file_incoming_card`, the summary in `file_own_card`, `standing` in `thread`. T6, T7.
- **S6. The signed text from `exchange`** (Q2): the flag and the field. Only when the state is
  `published` and the own opinion was checked. T8.
- **S7. Choose and send** (D-G3-5, D-G3-6). T9, T10.
- **S8. Accept an answer** (D-G3-7), `asked-contacts` and `contact-answers`. T11.
- **S9. Upkeep** (D-G3-9) in the drive. On the heap, as `final_proof::watch` is
  ([drive.rs:111](../../../../crates/roym_transaction/src/app/drive.rs#L111)). T12.
- **S10. Backup** (D-G3-10). T13.
- **S11. Method shapes and parity**, scenarios 357 to 360. T14, T15.
- **S12. The three-node test.** T16. Stop here and measure `transaction`.
- **S13. Move the texts** (D-G3-13), with no new text. All Hub tests pass and the main script gets
  smaller. Two tests read only the old folders, and would skip the new one and still pass:
  [old_service_word.test.ts:11](../../../../crates/roym_web/ui/src/old_service_word.test.ts#L11) and
  [catalog.test.ts:7](../../../../crates/roym_web/ui/src/i18n/catalog.test.ts#L7). Both must read
  it. T17.
- **S14. The Hub, asking side**: slot, panel, answer card. T18, T19.
- **S15. The Hub, answering side**: notice, form, setting, the thread cards. T20 to T22.
- **S16. Story 97** (Q6). Move `roym_node` from `20-roym-setup.sh` to `lib.sh`, so that the story
  can use it for the third node. The story must never leave that node running:
  - its folder is `s3` under the demo folder, and the story removes an old one before it starts;
  - its pid goes to the demo env file as `S3_PID`, at once after the start. `refuseIfNodesRunning`
    ([demo-nodes.ts:145](../../../../crates/substrate/tests/e2e/demo-nodes.ts#L145)) and
    `stopDemoNodes` ([:207](../../../../crates/substrate/tests/e2e/demo-nodes.ts#L207)) read it
    there, when it is set. So `demo:down` and the teardown stop it too, and copy its log to
    `e2e-logs/`;
  - `afterAll` stops it, copies its log, and removes the pid;
  - the story sets its own time limit, because the default is 180 s. Measure it first.
- **S17. Close-out**: sections 8 and 9, the import pass, `cargo dupes`, `mise run verify`.

## 7. Tests and checks

### 7.1 Tests

| # | Kind | What it shows |
| --- | --- | --- |
| T1 | Unit, core | the hash equals the test vector of the RP doc; two salts give two hashes |
| T2 | Unit, core | `check/contact.rs`: one failing case for each rule of D-G3-7, points 3, 5 and 6 |
| T3 | Unit, core | an unknown field in either payload is refused; the wire words hold no old role word; a salt, hash or id of a wrong length, with capital letters or not hex is refused |
| T4 | Unit, core | size: a deal with 16 commitments, and an opinion with 16 commitments and 2 000 bytes of text in a script that needs escapes, each in a signed answer in a card. Print the sizes. They must fit in 64 KiB and 160 KiB, or the case gets `answer-too-large`. |
| T5 | Service | `formed_only` leaves out a deal with one half, on both sides of a deal; without the field the answer is the old one |
| T6 | Service | each refusal of D-G3-2, at the limit and one below; two contacts get different ids, salts and hashes; a crash after the row and before the card; after a restore, a question with a lost answer does not stop a new one, and the daily limit still counts it. An own card with no card row gets only its summary (D-G3-3). |
| T7 | Service | each row of D-G3-3, in its order; the same card twice; the same record after a crash between the two rows; a question passed on by another person; a question about the asker, made by hand, because the own node of an asker refuses it; a day later the limit is free again; the same record in a new message does not change a declined or an answered row; `contacts.get` fails once, no row is written, and the next sync files the question; `off`, a stranger and the 11th question write no question row; the deal forms after the question, and the next read says `waiting` |
| T8 | Service, `exchange` | the text is there only for a published, checked, not withdrawn opinion, and never without the flag |
| T9 | Service | a published opinion with a refused change, and one that a restore stopped, are both offered and sent; a sealed and a revealed opinion are refused; a published and a kept one go; a silent home exchange; the other party's opinion is never sent |
| T10 | Service | a deal answer has no quote and no disclosure; a repeated item sends no second card, also the last card of an answered question, and after the question expired; the send fails and the second press sends that card with the same part; a crash after the note; a refused send frees `of`; a noted opinion that cannot go does not stop the deal, which takes the next free part; an unclear failure and then a refusal keeps the part; the output of `contact-question` after one part; "Send nothing more" ends an answer that has begun; a first opinion that fails fixes no `of`; a kept opinion is signed again after a restore; `of` cannot change; nothing goes after expiry or after "send nothing" |
| T11 | Service | each rule of D-G3-7: a wrong signer, a wrong question, a deal of two other people, a second card for one part (kept quiet, not shown as refused), an answer that was signed too late, and one that only arrives late; an answer to a `not-sent` question, which marks it as sent; a crash between the answer row and the card row; an own answer card with no card row is not checked as an incoming one |
| T12 | Service | an expired waiting card is taken back and a delivered one is not; old rows go after 90 days; a run handles 20 cards, stops inside a row, and the next run goes on there |
| T13 | Service | export and import: no signed text in `transaction.export`; bounds of D-G3-8, and a waiting question stays in with 150 other rows; the number of arrived parts is still there; the size of one large answer in `conversation.export`, printed, with no claim that 20 of them fit; a waiting question can be answered after the import, `off` stays `off`, a bad row is refused |
| T14 | Contract | the shape of each new method, and that a stranger gets `-32013` for each |
| T15 | Parity | 357 ask and file; 358 answer with a deal; 359 answer with a kept opinion; 360 the setting and the backup |
| T16 | Three-node | real signatures and addresses. Alice asks Bob about Chitra; Bob sends the deal and a kept opinion; Alice reads both. Chitra, who is not in Bob's contact list, asks Bob about Alice: Bob's card says `not-a-contact`, he has no question row, and Chitra gets nothing. |
| T17 | Hub | every text id has English and Hindi in the right file; a lazy part never draws an id instead of a text, also when it is the first one to load. A test follows the static imports from the entry script, and fails when one of these modules uses an id of `reputation/en.ftl` (`findMessageIds` finds the ids). |
| T18 | Hub | the subject is not in the list; 20 at most; one failed contact does not stop the others; what is open stays open after a redraw; a `transaction.card` event, also one inside `kinds`, shows a new answer |
| T19 | Hub | "2 of 5 contacts" with three cards from one of them; the words for no answer; no word says that a person had no deal; after a restore the Hub does not say "No answer" for a question that had one |
| T20 | Hub | the state is read on the tick and not when the form opens; an unpublished opinion cannot be ticked; opinions go first; **Send again** sends the card that failed; the form opens again after one part and shows `of`, what went and what did not; the form survives a redraw |
| T21 | Hub | each refusal code of section 5 has words in English and Hindi |
| T22 | Hub | the notice shows a waiting question, also one with an answer that has begun; it comes with a `transaction.card` event, and goes away after the last card or after **Send nothing more** |

T16 is needed. Parity uses one owner for all services, so it hides a wrong signer or a wrong
address. Pattern for the third node:
[roym_want_bid_e2e.rs:53](../../../../crates/substrate/tests/roym_want_bid_e2e.rs#L53). A deal with
no home exchange needs no waiting for publication.

### 7.2 Checks

`mise run verify` as a background job, with no `--skip`. `cargo xtask check-change-docs`. Break each
rule of D-G3-3 and D-G3-7 once by hand, and see that a test fails. Story 97 five times in a row.

### 7.3 How this plan uses earlier reviews

| Finding in an earlier review | Here |
| --- | --- |
| An owner cannot sign while it answers a stranger, and parity hides it | filing signs nothing (D-G3-3); T16 |
| A record signed by any key | the signer is tied to the contact's address and to the deal (D-G3-3, D-G3-7) |
| A crash between two rows | D-G3-2, D-G3-3 rule 3, D-G3-6, D-G3-7; T6, T7 |
| An export over 1 MiB, or with signed texts | D-G3-8, D-G3-10; T13 |
| A backup forgot the new store | S10 is a step of its own; T13, T15 |
| Drive work with no bound, or that stops making progress | D-G3-9: 20 cards, oldest first, with a mark; T12 |
| A code with no words in the Hub | T21 |
| An open form was lost in a redraw | D-G3-11; T18, T20 |
| The Hub said more than it knows | D-G3-4, D-G3-12; T19 |
| Rules with no failing test | 7.2: break each rule once |
| A living doc still said the old thing | section 9 names each line |

### 7.4 Size

| File | Lines now | What this slice may add |
| --- | --- | --- |
| `roym_transaction/src/app.rs` | 746 | constants, one call to `contact_ops` for the collections, a branch in `file_own_card`: about 15 lines |
| `roym_transaction/src/app/backup.rs` | 693 | three sections and one branch: about 15 lines |
| `roym_transaction/src/app/sync.rs` | 666 | one branch |
| `roym_transaction/src/app/drive.rs` | 319 | one call |
| `roym_web/ui/src/screens/messages.ts` | 1 278 | two calls and two class names |

| Component | Now (local build) | Estimate | Stop |
| --- | --- | --- | --- |
| `transaction` WASM | 3 892 324 | + 50 to 90 KB | 4 000 000 on the Linux build (owner, 2026-12-30) |
| `exchange` WASM | 4 153 226 | + 1 to 3 KB | 4 200 000 |
| Hub main script, `gzip -9` | 109 507 | about − 3 000 from S13, then + 600 to 1 000 for the slots and the two card templates | 112 640; tell the owner what is left for G4 |

The estimates are not measured. When a component passes its stop, stop and ask the owner.

## 8. Deferred backlog

Change in [deferred-backlog.md](../../deferred-backlog.md):

| Row | Change |
| --- | --- |
| "A kept opinion cannot be shown to anyone" | resolved |
| "`transaction` and `exchange` are close to their size limits" | the new limit and what is left |
| "No Hub screen shows a deal to a third party" | stays. Add: the answer to a contact shows a deal, without `deal.present`. |
| "Contact questions go one level only" and "Contact queries beyond one level" | stay |
| "More demo stories" | the text of story 97 |

The row about the 1 MiB limit of the three exports already names `conversation.export`. After T13,
add the measured size of one large answer to it.

Add:

| Row | Reason | Target |
| --- | --- | --- |
| **A contact who did not add the asker cannot answer** | The node knows the asker only from its own contact list. The person sees why, and can add them. | TBD |
| **A deal beyond the 500 newest other parties is not found** | The limit of `counterparties`. | TBD |
| **The checked view of a contact's answer is in no backup** | After a restore the asker sees that an answer came, and cannot read it. The signed card is in `conversation.export`, but nothing files it again. The person can ask again. | TBD |
| **Nobody can ask their contacts before they send an offer** | The ask form is only where a person agrees to a deal. | M08G G4 |
| **The subject hash can be guessed** | Somebody with changed software can test it against every DID they know. A better way needs a private set protocol. | TBD |
| **No notification outside the Hub for a waiting question** | The person sees it in Messages. It expires after 3 days. | TBD |

## 9. Living docs and change docs at close-out

Living docs describe the result, and name no slice and no `RP-` id.

- [system-architecture.md](../../../system-architecture.md#L1048), "Trust & Reputation": questions
  to contacts, who learns what, and the weak points of the hash. Also [line
  1166](../../../system-architecture.md#L1166) and [line
  3178](../../../system-architecture.md#L3178) (thirteen card types), and the edges of
  `transaction`.
- [developer-guide.md](../../../developer-guide.md#L2090): the eight methods, their codes and
  limits, the two cards, `formed_only`, `with_signed_text`, and `standing` in
  [`transaction.thread`](../../../developer-guide.md#L3157).
- [roym-integrated-experience-spec.md](../../../roym-integrated-experience-spec.md#L821): the card
  table ("eleven card types"), and what a person sees when they ask and answer. The RP doc wants the
  weak points in a doc for users. There is no user guide yet, so they go here and in the ask form.
- [TERMINOLOGY.md](../../../TERMINOLOGY.md#L272): contact question, contact answer, subject hash.
- [system-requirements-spec.md](../../../system-requirements-spec.md#L1335) and the row `[P2P-REP]`
  of the [traceability matrix](../../traceability-matrix.md#L68).
- `docs/demo/demo.md`: story 97 and its third node.
- `AGENTS.md`: the methods and collections of `transaction`, and its edge to `profile`.

Change docs: section 3.1 for the Test cells, 2.3 for the deviations. In the RP doc, tick the G3
task, and add story 97 to `demo:`. Both docs stay `draft`, because G4 meets more rows. `task.md`
gets a "G3 result" line, and `status.md` its row.

## 10. Exit criteria

1. RP-23, RP-24, RP-25 and RP-36 have test names in their Test cells, and the open parts of RP-21,
   VX-42 and VX-53 are closed.
2. T16 passes on three real nodes.
3. T9 passes: no answer holds an opinion that the public cannot read, except a kept one.
4. No state of a received question leaves the contact's node.
5. `transaction.export` holds no signed text of an answer. A restore keeps `off`, and never says "No
   answer" for a question that had one.
6. Every refusal code has words in English and Hindi.
7. Every component is under its stop, and the owner knows what is left for G4.
8. Story 97 runs five times in a row, and all stories together stay under 30 minutes. A story that
   fails leaves no node running.
9. Sections 8 and 9 are done. Each deviation of 2.3 is written in the RP doc.
10. `mise run verify` passes with no `--skip`.

## 11. What G3 does not do

- It does not build the view with three sources, and gives no warning when nobody answers. G4 does.
- It does not ask contacts of contacts.
- It never answers by itself. A person sends each answer.
- It does not pass on records or opinions of other people, and shows no price and no hidden field.
- It adds no score and no order by answers, and answers do not change a search result.
- It adds no wire method, no `roymctl` command and no event.
- It does not hide who asks. The question is signed, and the contact can show it to others.
- It does not change the first-contact rule: only existing contacts are asked.
