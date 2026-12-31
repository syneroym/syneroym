# M08G slice G3 — review

*Reader: the developer who fixes the G3 implementation plan, the developers who build G3, and the project owner. This file holds the review findings for slice G3. Plan review findings are P1, P2, …. Code review findings will be R1, R2, ….*

## Plan review round 1 — Claude Sonnet 5.6 (Claude Code), 2026-12-30

Plan reviewed: [slice-g3-implementation-plan.md](slice-g3-implementation-plan.md), written by Claude Opus 5.6, on `main` at `fb02f83e`. The plan's base is `a74a755d`. Between the two, only the plan file and one status row changed. So I checked the line numbers on `main`.

**Change docs.** [task.md](task.md) names the same two docs as the review prompt: [roym-reputation](../../changes/roym-reputation/change.md) (**RP doc**) and [roym-value-exchange](../../changes/roym-value-exchange/change.md) (**VX doc**). There is no other doc to read.

**Words used here.** *Home exchange:* the exchange that a deal names, where its opinions are published. *Kept opinion:* an opinion about a deal with no home exchange. It stays on its author's node. *Card:* a signed record that travels as a chat message. *Sync:* `transaction` reads new messages of a chat and files their cards. *Drive:* the background job that the node wakes. *Asker*, *contact* and *subject* have the meaning of the plan.

**Summary:** 0 blocker, 4 major (P1 to P4), 11 minor (P5 to P15). All 15 are fixed in the plan (`9807729f`, Claude Opus 5.6). Round 2 confirmed them.

### What was checked and found correct

- **Code links.** I opened the code links of the plan. One is not exact: [drive.rs#L86](../../../../crates/roym_transaction/src/app/drive.rs#L86) is `drive_at`. The call of `final_proof::watch` is at line 111. The links to the living docs point at the named text, and "eleven card types" is there today.
- **One old sentence.** The header says that PR 470 is not merged. It is merged, so the first part of S0 is done.
- **Change docs.** Each row of section 3.1 is in the doc that the plan names.
- **Direct chats only.** The sync stops for a group chat before it files anything. So no question or answer can come from a group.
- **Sibling calls work.** `conversation`, `profile.contacts.get` and `exchange.read-opinion-state` admit a call from a service of the same node.
- **Deals with no home exchange.** `load_deal` asks only for both receipt halves, and `check_opinion` accepts no exchange. So a kept opinion can be built and checked.
- **`formed_only`.** The fix of the other party's DID is merged. Both receipt halves are on the agreement row, so the new check is cheap. The new field changes nothing for old callers.
- **Manifest and router.** The `transaction.` prefix already goes to `transaction`, for the owner only. The edge to `profile` is not there yet, as S3 says.
- **Parity.** The highest scenario is 356, so 357 to 360 are free.
- **Cards.** An answer card cannot be forwarded in the Hub, because `transaction` sends cards with no forward mode.
- **Step order.** Each step uses only what an earlier step added.
- **"How this is shown to an end user"** has 6 bullets and 3 developer bullets, after the goal.

I ran no build and no test, and I measured no size.

### Owner questions: reviewer view

All six questions of section 2.1 were answered on 2026-12-30. None is open. My view, for the record:

- **Q1 (one PR).** Agree.
- **Q2 (ask the home exchange when sending).** Agree. P2 must be fixed, or "always the published version, also after a restore" is not true.
- **Q3 (ask under the home exchange notice, three places).** Agree. Tell the owner: a provider who wants to ask about a customer before sending a quote has no place to ask until G4.
- **Q4 (4 000 000 bytes).** Agree. The estimate is not measured. Tell the owner what is left for G4.
- **Q5 (texts in a lazy file).** Agree. See P14.
- **Q6 (story 97 starts a third node).** Agree. See P15.

**One new point needed an owner answer:** what the full backup does with answer cards (P4). The owner answered on 2026-12-30: accept the limit and record it.

### Findings

#### P1 — major — A card that is noted before it is sent is never sent after a failure

*Where:* D-G3-6, last bullet; T10.

*Problem.* The node notes the item on the row before it sends. A repeat "answers with the old part and sends nothing". But a send can fail: [`send_card_and_file`](../../../../crates/roym_transaction/src/app.rs#L638) then gives `not-sent` and no message id, and nothing tries again. The node can also stop between the note and the send.

*Failure case.* Bob chooses a deal and an opinion. The deal card fails. Bob presses **Send** again. The node answers "part 1" and sends nothing. The opinion goes as part 2. Alice sees "1 of 2 parts arrived" for ever. So the sentence "a second press after a failure goes on where the first one stopped" is not true. The second press jumps over the lost card.

*Fix.* Note the item as not sent. Mark it sent, with the message id, only after `conversation.send` returned a message id. A repeat of an item that was not sent sends it again, with the same part. The asker keeps the first card of a part, so a second send does no harm. When the send fails, answer `sent: false`, so that the Hub can say it. Add to T10: "the send fails, and the second press sends the card".

*Status:* Fixed (9807729f). A clear refusal removes the note. After any other failure the item keeps its part, because the card may already be in the outbox. A second card for a part is hidden, not shown as refused.

#### P2 — major — A published opinion is hidden after a change that was stopped

*Where:* D-G3-5, "A stopped or withdrawn opinion is not listed"; Q2.

*Problem.* `transaction` has one opinion row for a deal. When the person changes an opinion, the row holds the new try. When that try is stopped, the row says `stopped`, but the home exchange still holds the earlier version. The row even keeps the record id and the words of that version ([`hold`](../../../../crates/roym_transaction/src/app/outcome_ops/state.rs#L170)). A try is stopped in at least three ways:

- the exchange refuses the change, with `opinion-published` or `rating-lowered` ([write_opinion.rs#L150](../../../../crates/roym_exchange/src/app/evidence/write_opinion.rs#L150));
- the send fails for 30 days ([reputation_sends.rs#L226](../../../../crates/roym_exchange/src/app/drive/reputation_sends.rs#L226));
- a restore stops each open send with `send-lost` ([backup.rs#L36](../../../../crates/roym_transaction/src/app/outcome_ops/backup.rs#L36)).

*Failure case.* Bob changes an opinion while the home exchange is away. The change waits, and the publication time passes. The exchange refuses the change. The old opinion is public, but D-G3-5 does not list it, so Bob can never send it. After a restore, the same happens to a first opinion that was on its way: the exchange may have it, and the row says `stopped`.

*Fix.* Do not decide from the row state. For a deal with a home exchange and an opinion row, list the opinion as `at-exchange`, unless its withdrawal was accepted. `read-opinion-state` then says if a published own opinion exists. Add a test: a published opinion, a refused change, and the opinion is still offered and sent.

*Status:* Fixed (9807729f)

#### P3 — major — Nothing redraws the ask panel or the notice when a card arrives

*Where:* D-G3-11; section 11; T18 to T22; S14 and S15.

*Problem.* The plan names no trigger to read again. **Messages** redraws the chat only for an event of the open chat, and the list only for `conversation.` events ([messages.ts#L310](../../../../crates/roym_web/ui/src/screens/messages.ts#L310)). An answer arrives in the chat with the contact, not in the chat with the seller. The bid and shop screens do not listen to these events. Also, the drive files a card after the message event.

*Failure case.* Alice asks Bob under Chitra's offer and waits. Bob answers. The panel keeps "No answer yet" until Alice leaves the screen and opens it again. Bob has **Messages** open when the question arrives, and may not see the notice. Story 97 can fail at times for the same reason.

*Fix.* Use the event that exists. `transaction.card` is recorded for each new card ([cards.rs#L58](../../../../crates/roym_transaction/src/app/cards.rs#L58)). `ask_panel` and `question_slot` listen with `onFeed`, as [the matches badge](../../../../crates/roym_web/ui/src/matches/badge.ts#L34) does. They look at `kind` and `kinds`, because events of one chat are joined. No new event is needed. Add to T18 and T22: a card that arrives changes the panel, and shows the notice.

*Status:* Fixed (9807729f)

#### P4 — major — Answer cards are in the full backup, and a few can make it fail

*Where:* D-G3-8; D-G3-10; 2.3 "Answers are in no backup"; section 8, row "Answers of contacts are in no backup"; exit criterion 5.

*Problem.* The plan looks only at `transaction.export`. But a card is a chat message. `conversation.export` holds the body of each message ([backup.rs#L52](../../../../crates/roym_conversation/src/app/backup.rs#L52)). So the signed deal and the signed opinion are in the backup. And that export is one answer of at most 1 MiB ([http.rs#L125](../../../../crates/router/src/route_handler/http.rs#L125)). A body is written as a list of numbers and then as hex, about 7 times its size. So about 140 KiB of message bodies fills it. One card may have 160 KiB.

*Failure case.* Alice asks 10 contacts, and each sends a deal of 15 KiB. Now `roymctl roym backup` fails. It fails for all services, because one failed export fails the whole backup. The same happens to a contact who answers often. I found this by reading the code; I did not run it. The limit is old, and a long chat also reaches it. G3 reaches it much sooner.

Two other things follow. "No signed text in the export" is true only for `transaction.export`. And after a restore the asker has the card messages but no checked view, so the Hub says "No answer" for a question that had one.

*Fix.* Ask the owner to pick one:

- (a) remove the local body of an answer card with `conversation.delete-message`, `ask_peer: false`, after it was checked (asker) or delivered (contact). Then answers are really in no backup. Check what the chat shows after it;
- (b) `conversation.export` leaves out the bodies of these two card types;
- (c) accept it. Add `conversation.export` to the backlog row about the 1 MiB limit, and correct the four places of the plan.

In each case, T13 fills a node with 20 large answers and runs the full export. Also keep the number of parts that arrived in the sent row. Then, after a restore, the Hub can say "the answer is not in the backup".

*Owner answer, 2026-12-30:* (c), accept and record. The export stays as it is. The [backlog row](../../deferred-backlog.md) about the 1 MiB limit now names `conversation.export`. The plan fix still has to do this:

- D-G3-10 and exit criterion 5: "no signed text" is true only for `transaction.export`. The answer cards are in `conversation.export`. So the words for `contact-card-not-in-backup` must say that the card cannot be checked after a restore, not that it is not in the backup.
- Section 2.3 and the new row of section 8: only the checked view of an answer is in no backup. Say that a few answers can make the full backup fail.
- The sent row keeps the number of parts that arrived. So after a restore the Hub does not say "No answer" for a question that had one.
- T13 does not expect a full export with 20 large answers to work, because with (c) it can fail. It measures the size of one large answer in `conversation.export` instead.

*Status:* Fixed (9807729f)

#### P5 — minor — The words of a kept opinion are in the backup

*Where:* D-G3-10, last sentence; D-G3-6, `opinion-lost`.

*Problem.* The plan says that the text of a kept opinion is in no backup. That is not correct. The export removes only the signed envelope ([backup.rs#L18](../../../../crates/roym_transaction/src/app/outcome_ops/backup.rs#L18)). The rating, the text and the step are exported, and the row stays `kept`.

*Failure case.* After a restore Bob cannot send any kept opinion, although the node has its words.

*Fix.* When the envelope is gone, `answer-contact` signs the opinion again from the words of the row. This is a local call of the owner, so the node may sign. Then `opinion-lost` is not needed. If the owner does not want this, keep the code, correct the reason, and let the Hub say "save your opinion again".

*Status:* Fixed (9807729f)

#### P6 — minor — The plan does not say what a second filing of the same record does

*Where:* D-G3-3, rule 5; D-G3-7, point 4.

*Problem.* Rule 5 lets the same record pass, and then rules 6 to 9 set the state again. So a new message with the same signed card can set a declined or answered question back to `waiting`, and lose the noted items. For answers there is no rule for a crash at all.

*Failure case.* Alice's changed software sends the same card again. Bob's declined question comes back, each time. On the asker side: the node stops after the answer row and before the card row. The next sync refuses the card as a second card for this part.

*Fix.* When a row with the same record id exists, keep it as it is, and write only the card row. Do the same for an answer. Add both cases to T7 and T11.

*Status:* Fixed (9807729f)

#### P7 — minor — The filing rules must run only for incoming cards

*Where:* D-G3-3; D-G3-7; 2.2 point 5.

*Problem.* [`file_incoming_card`](../../../../crates/roym_transaction/src/app/sync.rs#L461) also files outgoing messages; it reads the `direction` of the message. It sees an own card when that card has no row yet, for example after `file_own_card` failed or the node stopped.

*Failure case.* Alice's own question is filed as a received question, with `not-a-contact`. Bob's own answer is checked by D-G3-7 and shows as refused.

*Fix.* Say that the new branch runs the rules only for an incoming message. For an outgoing one it stores only the summary row. Add a test.

*Status:* Fixed (9807729f)

#### P8 — minor — A failed call to another service must not decide the state

*Where:* D-G3-3, rules 4 and 9.

*Problem.* The plan does not say what happens when `contacts.get` fails. A card row is written only once.

*Failure case.* The call to `profile` fails one time. The question is filed as `not-a-contact` for ever. Bob is told to add a person who is already a contact.

*Fix.* A failed call is an error of the sync, and no row is written. The drive then tries again. Add it to T7.

*Status:* Fixed (9807729f). The drive tries a chat 5 times and then waits for the next message or for the person to open the chat. The plan says so.

#### P9 — minor — The formats of the question fields are not checked

*Where:* D-G3-1; D-G3-3, rule 1.

*Problem.* The RP doc says: the salt is 32 lower-case hex characters, and the subject hash is 64. The plan checks only for unknown fields. It gives no limit for `question_id`.

*Failure case.* A question with a salt of 60 KB makes the contact's node hash it up to 500 times, inside one call that also syncs. A very long `question_id` becomes a row id.

*Fix.* A check in `roym_core`: salt 32 hex, hash 64 hex, `question_id` 32 hex. Anything else refuses the card. Add the cases to T3.

*Status:* Fixed (9807729f)

#### P10 — minor — Rows from strangers have no limit

*Where:* D-G3-3, rules 3, 4 and 7; D-G3-8.

*Problem.* Rules 3 and 4 match before the daily limit of rule 7. So cards from a stranger, and cards while the setting is `off`, are never limited, and each makes a row. The export takes at most 100 unexpired rows, and the plan does not say which.

*Failure case.* A stranger sends 100 question cards. They fill the export, and Bob's waiting question is not in it. After a restore, that question is `question-unknown`.

*Fix.* Export the `waiting` rows first. Also count the daily limit before rules 3 and 4, and write no question row above it.

*Status:* Fixed (9807729f). Different from the proposal: `off`, `expired`, `not-a-contact` and `too-many` write no question row at all; the summary in the card row keeps the state. So strangers create no rows, and the limit counts only contacts. The export takes `waiting` rows first.

#### P11 — minor — `of` is fixed before the node knows that each item can go

*Where:* D-G3-6; D-G3-5; Q2, "The deal can still be sent".

*Problem.* The first call fixes `of`. An opinion can fail later, with `home-exchange-silent`, `opinion-not-published` or `opinion-withdrawn`. Also, the plan does not say when the Hub calls `read-opinion-state`. For 20 deals, that is up to 20 signed calls to home exchanges when the form opens.

*Failure case.* Bob chooses a deal and an opinion. The deal goes. The opinion cannot go. Alice sees "1 of 2 parts arrived", and Bob cannot change the number.

*Fix.* Fix `of` only when the first card was really sent (with P1), and let the Hub send the opinions first. Then, when the first opinion fails, the person can still send only the deal. The Hub reads the state of an opinion when the person ticks it, not for all deals at once.

*Status:* Fixed (9807729f). `of` is fixed when the first item is noted, after its payload was built. An opinion that fails before that fixes nothing.

#### P12 — minor — The limit of the upkeep counts rows, not calls

*Where:* D-G3-9; S9.

*Problem.* 20 rows with up to 8 cards each are up to 160 status calls and 160 deletes. They run in one drive, which also syncs chats and watches final proofs, and a guest call has 5 s. The plan also gives no index for the mark.

*Failure case.* A node answered many questions and was off for some days. The drive can run out of time, and then its own state at the end is not saved. I did not measure the time.

*Fix.* Limit by cards, for example 20 cards a run. Read only rows without the mark, through an index.

*Status:* Fixed (9807729f)

#### P13 — minor — `no-match` is decided only once

*Where:* D-G3-3, rule 9.

*Problem.* The row is never checked again.

*Failure case.* Bob's node was off. When it starts, the drive can file Alice's question before it syncs the message that completes Bob's deal with Chitra. The row says `no-match` for good, and Bob is never asked. A deal that forms in the 3 days is also not found.

*Fix.* `transaction.contact-questions` checks the unexpired `no-match` rows again.

*Status:* Fixed (9807729f)

#### P14 — minor — No check finds a moved text that the main script uses

*Where:* D-G3-13; T17; S13.

*Problem.* D-G3-13 says that texts of the main script stay in `en.ftl`. T17 checks only the lazy parts.

*Failure case.* A main-script module uses a moved text. The screen shows the text id until a lazy part loaded the file. Tests that load all texts pass.

*Fix.* A Hub test that follows the static imports from the entry script, and fails when one of these modules uses an id of `reputation/en.ftl`. Also name [old_service_word.test.ts](../../../../crates/roym_web/ui/src/old_service_word.test.ts#L11) in S13. It reads only `./i18n/*.ftl`, so it skips the new folder and still passes.

*Status:* Fixed (9807729f)

#### P15 — minor — Story 97 can leave its third node running

*Where:* Q6; S16.

*Problem.* The demo code knows only two nodes, `S1` and `S2`, when it checks for running nodes and when it stops them ([demo-nodes.ts#L145](../../../../crates/substrate/tests/e2e/demo-nodes.ts#L145), [#L207](../../../../crates/substrate/tests/e2e/demo-nodes.ts#L207)). A story test may take 180 s ([playwright-demo.config.ts#L19](../../../../crates/substrate/tests/e2e/playwright-demo.config.ts#L19)).

*Failure case.* Story 97 fails. The third node keeps running. `mise run demo:down` does not find it, and its log is not copied to `e2e-logs/`.

*Fix.* Stop the node in `afterAll`. Write its pid to the demo env file, and let both functions read it. Keep its folder under the demo folder and copy its log. Give this story a longer time limit if a run needs it.

*Status:* Fixed (9807729f)

## Plan review round 2 — Claude Sonnet 5.6 (Claude Code), 2026-12-30

Plan reviewed: [slice-g3-implementation-plan.md](slice-g3-implementation-plan.md) at `9807729f`, changed by Claude Opus 5.6.

**Summary:** P1 to P15 are confirmed fixed. 5 new items: 0 blocker, 0 major, 5 minor (P16 to P20). All 5 are fixed in the plan (`6f69e712`, Claude Opus 5.6). Round 3 confirmed them.

### Check of round 1

All 15 items stay `Fixed`. Three of them need a fact from the code, and the code agrees:

- **P1.** The plan removes a note only when a send is clearly refused. That is safe: storing and queuing the message is the last step of the host send that can fail ([lib.rs#L542](../../../../crates/conversation/src/lib.rs#L542)). So an error answer means that nothing was queued.
- **P3.** `transaction.card` reaches the Hub. A Hub test of the event feed already uses it.
- **P5.** A kept opinion can be signed again after a restore. `write_opinion` has no time rule for a deal with no home exchange.

P10 was fixed in a different way from my proposal, and it is the better way. P4 follows the owner's answer in all the places that round 1 listed.

The links that round 1 called wrong are corrected. I ran no build and no test.

### Owner questions: reviewer view

No new owner question. My views of round 1 do not change.

### Findings

#### P16 — minor — The answer form cannot learn what was already noted or sent

*Where:* section 5, the row of `transaction.contact-question`; D-G3-5; D-G3-6.

*Problem.* The node keeps `of` and the noted items, each sent or not sent. The plan does not say that any method returns them. It also does not say if a question with an unfinished answer stays in `transaction.contact-questions`, which lists "the received questions that wait".

*Failure case.* Bob chooses 3 items. One goes, and Bob loads the page again. The form does not know that `of` is 3, or which item went. Another number is refused. After a failed send, the form cannot offer **Send again** for the right item, and another item gives `answer-in-progress`.

*Fix.* `contact-question` returns `of`, and for each noted item its `kind`, `agreement`, `part` and `sent`. A question with an unfinished answer stays in the list until it expires or the person ends it. Add to T20: open the form again after one part.

*Status:* Fixed (6f69e712)

#### P17 — minor — One card that cannot be built blocks all the other items

*Where:* D-G3-6, the row `answer-in-progress`.

*Problem.* While one item is noted and not sent, each other item is refused. To send the noted item again, the node must build it again. For an opinion at an exchange, that can fail.

*Failure case.* The send of an opinion fails, and the note stays. Then the home exchange does not answer, or Bob takes the opinion back. Bob cannot send the deal. The only way is **Send nothing more**, which ends the answer. Q2 says "The deal can still be sent".

*Fix.* Remove `answer-in-progress`. A new item takes the lowest part number that no noted item uses. The noted item keeps its part and can go later.

*Status:* Fixed (6f69e712). Also corrected: a note is removed after a clear refusal only when the same call made it. An older note keeps its part, because the card of an earlier try may still arrive.

#### P18 — minor — The answer to a `not-sent` question can be refused

*Where:* D-G3-2, the last paragraph; D-G3-7, point 1.

*Problem.* D-G3-6 knows that a card can be in the outbox after a failure. D-G3-2 does not use the same rule for the question. The row is stored before the send. After a crash, or a failure that is not a clear refusal, it can say `not-sent` although the card goes. Point 1 of D-G3-7 asks for a question that "was sent".

*Failure case.* The question reaches Bob, and Bob answers. Alice's node refuses the answer. Bob's Hub says that it was sent.

*Fix.* D-G3-7 accepts an answer for each own question row, also `not-sent`, and then marks the row as sent. The answer proves that the contact got the question. Add the case to T11.

*Status:* Fixed (6f69e712)

#### P19 — minor — "You can ask again" is refused after a restore

*Where:* D-G3-10, last paragraph; D-G3-2, `already-asked`; section 8, the row about the checked view.

*Problem.* After a restore the Hub says "Bob answered. The answer cannot be shown after a restore. You can ask again." The sent row is restored too, and it has not expired. So `already-asked` refuses the new question for up to 3 days.

*Failure case.* Alice restores one day after the answer came. She presses **Ask** for Bob and gets `already-asked`.

*Fix.* `already-asked` and `too-many-contacts` do not count a question with parts that arrived and no stored answer. Add the case to T6.

*Status:* Fixed (6f69e712). The plan calls this a lost answer: more parts arrived than answers are stored. The daily limit still counts the old question, because the receiver counts it too.

#### P20 — minor — Three places still follow the old rules for a question with no row

*Where:* D-G3-8; T16; section 7.3.

*Problem.* D-G3-3 now says that `off`, `expired`, `not-a-contact` and `too-many` write no question row, and that the summary in the card row keeps the state.

- D-G3-8 lists the fields of that summary, and the state is not one of them.
- T16 says "Bob's row says `not-a-contact`". There is no such row now.
- Section 7.3 names "D-G3-3 rule 5" for a crash between two rows. It is rule 3 now.

*Failure case.* A developer builds the summary from the list of D-G3-8. Then the Hub cannot tell Bob why a question cannot be answered.

*Fix.* Add `standing` to the fields of the summary. In T16 write "Bob's card says `not-a-contact`". In 7.3 write rule 3.

*Status:* Fixed (6f69e712). When there is no question row, `transaction.thread` gives no `subject_did`.

## Plan review round 3 — Claude Sonnet 5.6 (Claude Code), 2026-12-30

Plan reviewed: [slice-g3-implementation-plan.md](slice-g3-implementation-plan.md) at `6f69e712`, changed by Claude Opus 5.6.

**Summary:** P16 to P20 are confirmed fixed. 1 new item: 0 blocker, 0 major, 1 minor (P21). It is fixed in the plan (`c11db059`, Claude Opus 5.6). The plan is ready to build. I confirmed that fix: 0 open, and the plan review is closed.

### Check of round 2

All five stay `Fixed`.

- **P16.** `contact-question` returns what the form needs after a reload. A question with a begun answer stays in the list, in the notice and in the export.
- **P17.** `answer-in-progress` is gone, also from the list of codes. One edge stays: when a person chose only one item and that card cannot go, another item gets `bad-count`. It needs two rare failures, so I do not file it.
- **P18.** An answer to a `not-sent` question is accepted. D-G3-2 opens the chat before it stores the row, so D-G3-7 has what it checks.
- **P19.** A question with a lost answer does not block a new one. The answer row is written before the sent row, so a crash cannot look like a lost answer.
- **P20.** The summary has `standing`, and T16 and section 7.3 follow the new rules.

The fix also added one rule: after a clear refusal, an older note keeps its part. That is right, because the card of an earlier try can still arrive.

I ran no build and no test. The changes state no new fact about the code, so I did not open the code again.

### Owner questions: reviewer view

No new owner question.

### Findings

#### P21 — minor — A repeat of the last card can be refused as `question-closed`

*Where:* D-G3-6: step 4, the table row "the item is sent already", and the code `question-closed`.

*Problem.* When all cards are sent, the question is `answered`. `question-closed` means "neither waiting nor begun". So the two rules give different results for a repeat of a card that went.

*Failure case.* The last card goes, but the reply to the Hub is lost. Bob presses **Send** again and reads that the question is closed, although the card went.

*Fix.* Check "the item is sent already" before the state of the question. Add the case to T10. This is small: the developer can do it while building, without another plan round.

*Status:* Fixed (c11db059). The check comes before the expiry too, because `question-expired` had the same problem.

## Code review round 1 — Claude Opus 5.6 (Claude Code), 2026-12-30

Reviewed at `e7ed5ea3`. The base is `main` at `fb02f83e`. This is [PR #471](https://github.com/syneroym/syneroym/pull/471). Line numbers are at `e7ed5ea3`.

**Counts: 0 blockers, 1 major, 5 minor. 0 open.** All 6 are fixed (Claude Sonnet 5.6), and [round 2](#code-review-round-2--claude-opus-56-claude-code-2026-12-31) confirmed them.

"A temporary test showed" means: a small test was run and then deleted. No code changed.

### What was checked and found correct

- **The plan and the change docs.** The plan has not changed since its review closed. The changes from section 2.3 of the plan are in the Deviations of the RP doc, which owns this design. So are the later ones: the new size limit of `transaction`, the smaller Hub list and the story without an exchange.
- **Ask (D-G3-2).** The checks run in the order of the plan. The row is stored before the send. The card holds the salt and the hash, and not the DID of the subject.
- **Receive (D-G3-3).** Rules 1 to 9 run in order, and only for a card that came in. A question that is off, expired, not from a contact or over the limit gets no row. When `profile` does not answer, nothing is decided.
- **Send (D-G3-6).** An item that went already is answered before the state and the expiry are checked. The note is stored before the send. A clear refusal removes only a note of the same call.
- **Accept (D-G3-7).** The signer, the chat, the signing time, the part and the count are checked. The first card of a part stays. A stop between two rows is repaired.
- **The seal.** The node sends an opinion of an exchange only when it is published, checked, not withdrawn and not removed. `read-opinion-state` gives the signed text only for the owner's own opinion, and only on request.
- **Privacy.** The summary of a card holds no salt, no hash, no deal and no opinion. A deal goes with no quote and no disclosure.
- **Access.** All new methods are local. Parity proves the refusal `-32013` off the node for `transaction.ask-contact`.
- **Upkeep and backup.** The upkeep runs after the drive has stored its state. A run looks at no more than 20 cards. An export holds at most 100 rows of each kind, and a question that can still be answered comes first.
- **Both builds.** Parity scenarios 357 to 360 run on both. The three-node test uses real nodes.
- **Changed old code.** `formed_only` is off by default, so `transaction.counterparties` answers as before. `open_record` keeps its clock rule; only a question may be signed up to one day ahead.
- **The texts that moved.** English and Hindi have the same ids in the new files, and no id is in two files. Each lazy part waits for the texts.

### Tests, sizes and CI

- CI passed on `e7ed5ea3` ([run](https://github.com/syneroym/syneroym/actions/runs/52755699455)): 7 348 Rust tests in six jobs, 1 566 Hub tests in 141 files, 86 and 4 Playwright tests, 28 demo tests, lints and licences. The Hub count is the one in `status.md`. The benchmark and coverage jobs do not run on this PR.
- The export shape file that failed in the local run of `status.md` passed in CI.
- Run here: the contact tests of `transaction` (49 passed), the contact tests of the Hub (34 passed), `check-change-docs` and the planning reference check. All are clean.
- The size of `transaction` in `status.md` was not measured again.

### New findings

#### R1 — major — When the chat refuses a card, the Hub says nothing

*Where:* [question_form.ts:125](../../../../crates/roym_web/ui/src/contacts/question_form.ts#L125) (`sendItem`), [:168](../../../../crates/roym_web/ui/src/contacts/question_form.ts#L168) (`send`); the node side is [answer.rs:322](../../../../crates/roym_transaction/src/app/contact_ops/answer.rs#L322).

*Problem.* `transaction.answer-contact` can answer `sent: false` with no error. `sendItem` does not read the output. It removes the tick and returns `true`.

- After an unclear failure this is fine: the node keeps the note, and the form shows **Send again**.
- After a clear refusal the node removes the note. So the form has nothing to show. The item is an empty checkbox again, with no words.

`send` also takes the refused card as noted. So it goes on, and sends the next item with the old `of`.

*Failure case.* Alice's node is off, and the chat already has the most pending messages that it may hold (`PendingQuotaExceeded`, [message.rs:122](../../../../crates/conversation/src/store/message.rs#L122)). Bob ticks a deal and presses **Send**. The form looks as it did before the tick, and Bob does not know if the card went. With two items, when only the first card is refused, Alice reads that 1 of 2 parts arrived, and the other part never comes unless Bob sees the empty box.

*Proof.* A temporary test with the answer `{ part: 1, of: 1, sent: false }` and an unchanged question showed: the text of the form is the same as before the press, it has no error line, and the box is not ticked. The stub of the present tests answers `sent: true` every time ([question_panel.test.ts:69](../../../../crates/roym_web/ui/src/contacts/question_panel.test.ts#L69)).

*Fix.*

1. Read the output in `sendItem`. On `sent: false`, keep the tick.
2. After the question is read again, look whether the item is noted. If it is not, show words at the item, for example "This did not go. You can try again."
3. In `send`, a card counts as noted only when the node kept it. When the first card was refused and `of` is not fixed, stop, as for an error.
4. Test one refused item, and two items of which the first is refused.

*Status:* Fixed (4ade5049). The box stays ticked, and the form says "This did not go. You can try again." when the node did not keep the card. A card that the node kept gets **Send again**, as before, and its tick is removed, so that it is not counted twice. Proof: with the old form, the tests for one refused item and for the first of two refused items fail.

#### R2 — minor — Two errors of the form are removed before anybody can read them

*Where:* [question_form.ts:147](../../../../crates/roym_web/ui/src/contacts/question_form.ts#L147) (`reread`), [:178](../../../../crates/roym_web/ui/src/contacts/question_form.ts#L178) (`decline`), [:157](../../../../crates/roym_web/ui/src/contacts/question_form.ts#L157) (`working`).

*Problem.* Both functions add an error line to `form.root`. Then `working` calls `draw`, and `draw` replaces all children of `form.root`. So the line is gone at once. I found this by reading.

*Failure case.* Bob presses **Send nothing**, and the call fails. The form comes back with no words. The question still waits, and Bob does not know why.

*Fix.* Keep the error in a field of `Form`, and let `draw` show it. Clear it when the next work starts. Test a failed `transaction.decline-contact` and a failed second read.

*Status:* Fixed (4ade5049). Proof: with the old form, the tests for a failed `transaction.decline-contact` and for a failed second read fail.

#### R3 — minor — Rules that protect a withdrawn opinion have no test

*Where:* [answer.rs:255](../../../../crates/roym_transaction/src/app/contact_ops/answer.rs#L255) (`opinion-withdrawn`), [answer.rs:138](../../../../crates/roym_transaction/src/app/contact_ops/answer.rs#L138) and [:152](../../../../crates/roym_transaction/src/app/contact_ops/answer.rs#L152) (`answer-too-large`), [choose.rs:273](../../../../crates/roym_transaction/src/app/contact_ops/choose.rs#L273) (`opinion_of`); the fixture is [contact_send_fixture.rs:225](../../../../crates/roym_transaction/src/app/tests/contact_send_fixture.rs#L225).

*Problem.* The fixture of the exchange always has `withdrawal: None`, `removed_at_secs: None` and `theirs: None`. No test in the node reaches these rules:

- an opinion that was withdrawn, or that the exchange removed, does not go;
- a deal whose withdrawal the exchange accepted offers no opinion;
- the other party's opinion is never sent. T9 of the plan names this one;
- a card that is too large is refused. The Hub tests only the words for this code.

*Failure case.* Somebody removes the check at line 255. All tests of the node stay green. Then a contact gets the signed text of an opinion that its writer took back.

*Fix.* Let `exchange_says` take the withdrawal, the removal time and the opinion of the other party. Add one test for each line above. For the withdrawal row, store an accepted `OpinionWithdrawal` and check that `contact-question` offers no opinion. For each test, remove the rule once and see the test fail.

*Status:* Fixed (20cc87ac). Four new node tests. Proof: each rule was removed once (withdrawn or removed; accepted withdrawal; only a checked own opinion; payload size), and each time one new test failed. The second size check, on the card body, has no test: a payload under the payload limit cannot make a card over 160 KiB. For the other party's opinion, the fake exchange sends a signed text with no own opinion, which a correct exchange does not do.

#### R4 — minor — The developer guide still names eleven card types

*Where:* [developer-guide.md:3202](../../../developer-guide.md#L3202).

*Problem.* The paragraph now speaks of the `reputation-question` card. Its list of "the card types of the first version" still has the eleven old types. Then it says to show a plain notice for any other type.

*Failure case.* A developer who writes another client follows the list. The client shows a plain notice for each question and each answer, and nobody can answer in it.

*Fix.* Add `reputation-question` and `reputation-answer` to the list.

*Status:* Fixed (865273e4)

#### R5 — minor — An import takes a question row with a bad salt, and then no question can be listed

*Where:* [backup.rs:99](../../../../crates/roym_transaction/src/app/contact_ops/backup.rs#L99) (`received_row`), [choose.rs:141](../../../../crates/roym_transaction/src/app/contact_ops/choose.rs#L141) (`look_again`).

*Problem.* D-G3-10 says that the import checks each row strictly. `received_row` does not check the form of `salt` and `subject_hash`. It also takes two items with the same part, an item with a part above `of`, and a `waiting` row with no `subject_did`. For a `no-match` row, `look_again` decodes the salt and stops with an error when it is not hex. I found this by reading.

*Failure case.* The owner signs each bundle, so a stranger cannot make this one. But a fault in the build that exported it can write one `no-match` row with a bad salt. The import succeeds. After that, `transaction.contact-questions` answers an internal error, so the owner sees none of the waiting questions until that row expires.

*Fix.* In `received_row`, check that the salt is 16 bytes of hex and the hash 32 bytes of hex, that each part is there once and is at most `of`, and that the state fits the other fields. Also let `look_again` skip a row that it cannot read. Add the bad rows to `a_bad_row_refuses_the_whole_import`, which today has no bad received row.

*Status:* Fixed (f31e1e84). The import also refuses a number of cards with no items, and an `answered` row with a card that did not go. Proof: each of the three new checks (question form, parts, state) was removed once, and `a_bad_row_refuses_the_whole_import` failed. With the old line in `look_again`, the new list test fails.

#### R6 — minor — After a failed save, the Safety setting shows a value that the node does not have

*Where:* [safety.ts:192](../../../../crates/roym_web/ui/src/screens/safety.ts#L192) (`buildContactAnswerSetting`).

*Problem.* When the save fails, the box keeps the new value and stays disabled. The node still has the old value. The error line does not say which value counts, and the person cannot press again without opening the screen again.

*Failure case.* Bob turns the setting off, and the call fails. The box is empty, so Bob thinks that no question comes in. The node still takes questions.

*Fix.* Keep the last value that the node gave. After a failed save, show that value and enable the box. Keep it disabled only when the first read failed. Test both.

*Status:* Fixed (8f2d639e). Proof: with the old screen, the test for a failed save fails. Without the guard for a failed first read, the other new test fails.

### Notes, no item

- **Expired questions with no card.** The upkeep marks each of them with one write, and these writes do not count in the limit of 20. The plan limits only the cards, and the number of questions a day is limited too.
- **A card with no message id.** After an unclear failure the node has no id, so the upkeep cannot take that card back. If it arrives after the question expired, the asker's node goes by the signing time, as D-G3-7 says.
- **The clock of an answer.** An answer that was signed more than 5 minutes ahead of the asker's clock is refused. The plan gives the tolerance of one day only to questions.

## Code review round 2 — Claude Opus 5.6 (Claude Code), 2026-12-31

Reviewed at `dc4e9475`: the fixes of round 1 (`4ade5049` to `dc4e9475`). The base is still `main` at `fb02f83e`. This is still [PR #471](https://github.com/syneroym/syneroym/pull/471).

**Counts: 0 blockers, 0 major, 0 minor new. R1 to R6 confirmed. 0 open.**

### The items of round 1

"Undone" means: one rule of the fix was undone in a copy outside the repository, and the tests ran there. No code of the branch changed.

| Item | Result |
|---|---|
| R1 | Confirmed. The form reads `sent`, reads the question again, and shows the words at an item that the node did not keep. A refused first card stops the others while the number of cards is free. Undone in five ways (`sent` not read, no words, the next card still goes, every card taken as refused, no second read): each time a test fails. A temporary test refused the second of two cards after the first one went: the first shows as sent, and the second keeps its tick and has the words. |
| R2 | Confirmed. `draw` shows the error of the last work. With either of the two errors dropped, a test fails. |
| R3 | Confirmed. Undone one at a time: the withdrawn check, the removed check, the accepted withdrawal, the check of the owner's own opinion, and the payload limit. Each time exactly one of the four new tests fails. The second size check, on the card body, has no test. The reason in the status line of R3 is accepted. |
| R4 | Confirmed. The list has the two new types, with the names that the code uses. |
| R5 | Confirmed. With the question form, the parts or the state not checked, `a_bad_row_refuses_the_whole_import` fails. With the old stop in `look_again`, the new list test fails. By reading: each row that `receive.rs`, `answer.rs` and `choose.rs` can store passes the stricter import. |
| R6 | Confirmed. With the old screen, the test for a failed save fails. Without the guard, the test for a failed first read fails. |

### Tests and CI

- CI passed on `dc4e9475` ([run](https://github.com/syneroym/syneroym/actions/runs/52812053819)): 7 353 Rust tests in six jobs, none on a second try, 1 573 Hub tests in 141 files, 86 and 4 Playwright tests, 28 demo tests, lints and licences. The benchmark and coverage jobs do not run on this PR.
- Run here: the contact tests of `transaction` (54 passed), the contact and Safety tests of the Hub (46 passed), `tsc`, `check-file-lengths`, `check-lint-suppressions` and `check-change-docs`. All are clean.
- The size of `transaction` in `status.md` was not measured again.

### Notes, no item

- **The test that failed once in the author's local run.** It is `exchange_wire_unknown_fields_and_parameters` ([contract_exchange.rs:132](../../../../crates/roym_web/tests/method_contract/contract_exchange.rs#L132)). It compares two answers with their `answered_at_secs`, so it fails when the second changes between the two calls. The test is on `main` and this slice did not change it. It can fail again on any branch.
- **Clearing the error of the form.** `working` clears the last error before new work starts. No test fails without that line. The only effect would be an old error line that stays too long.
- **A read that fails once.** When the node kept a card but the first read after it fails, the form shows **Send again** and also "This did not go. You can try again." Both are true. A temporary test showed that **Send again** then sends the card and removes both lines.
