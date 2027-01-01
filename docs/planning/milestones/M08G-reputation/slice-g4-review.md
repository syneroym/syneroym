# M08G slice G4 — review

*Reader: the developer who fixes the G4 implementation plan, the developers who build G4, and the project owner. This file holds the review findings for slice G4. Plan review findings are P1, P2, …. Code review findings will be R1, R2, ….*

## Plan review round 1 — Claude Opus 5.6 (Claude Code), 2026-12-31

Plan reviewed: [slice-g4-implementation-plan.md](slice-g4-implementation-plan.md), written by Claude Opus 5.6, base `main` at `7ebf4156`. The branch differs from that commit only by the plan and one status row, so I checked the code of `main`.

**The reviewer and the author are the same tool.** The review prompt names Claude Sonnet 5.6 as the reviewer. This session ran on Claude Opus 5.6, so this file names Claude Opus 5.6. The rule in [session-strategy.md](../../session-strategy.md) asks for a different tool. The owner decides if another tool must repeat this round.

**Change docs.** [task.md](task.md) names the same five docs as the review prompt: [roym-reputation](../../changes/roym-reputation/change.md) (**RP doc**), [roym-value-exchange](../../changes/roym-value-exchange/change.md) (**VX doc**), [roym-obligations](../../changes/roym-obligations/change.md) (**OB doc**), [roym-agreements](../../changes/roym-agreements/change.md) (**AG doc**) and [roym-exchange-membership](../../changes/roym-exchange-membership/change.md) (**EM doc**). There is no other doc to read. I read the RP doc almost completely. In the other four I read the parts that the plan names.

**Words used here.** *Reader*, *subject*, *view*, *shown deal*, *standing card*, *friend part* and *permit* have the meaning of the plan. *Source 1, 2 and 3:* what the subject shows, what the reader's contacts answered, and what an exchange published. *Home exchange:* the exchange that a deal names. *Guest:* the WASM build of a service. The host stops a guest call after 5 seconds.

**Summary:** 0 blocker, 4 major (P1 to P4), 15 minor (P5 to P19). 19 open.

### What was checked and found correct

- **Code links.** Every file link of the plan exists, and every line link points at the named code.
- **Living docs.** The line numbers of section 9 point at the named text. P19 names two docs that are missing there.
- **Numbers.** The line counts of section 7.4, both schema versions, the time budget of 2 400 ms, and the caps (96, 352 and 768 KiB, 560 signatures, 900 KiB) are the ones in the code.
- **Change docs.** Each criterion and deviation is in the doc that the plan names. P9 names one deviation that is missing.
- **A shown deal cannot be passed on.** The id of a direct chat is computed from the two addresses ([ids.rs:15](../../../../crates/conversation/src/ids.rs#L15)). So the `conversation` field ties the card to one pair of people. The sync files no card of a group chat.
- **Who may call.** The three new methods are local, and the router sends the prefix `transaction.` for the owner only. No friend and no stranger makes a node sign.
- **Repeats and stops.** A message that has a card row is not filed again. The record row is written before the card row, so a stop between them is repaired.
- **The closed-group rule** is the rule of the RP doc, and T10 tests its borders.
- **Both builds.** The scenarios 361 to 363 are free. The plan has two tests with real nodes, which parity needs.
- **The forwarding code may move.** The check of outbound calls allows `roym_exchange` and `roym_federated_query`.
- **Step order.** Each step uses only what an earlier step added. The size rules can be kept.
- **"How this is shown to an end user"** has 6 bullets and 3 developer bullets, after the goal. P2 says where it is not yet true.

I ran no build of the project and no test, and I did not measure a component. I measured the size of signed records with a small program outside the repository. It uses the test fixtures of `roym_core` (P5).

### Owner questions: reviewer view

No question of section 2.1 is answered yet. This is my view, not an answer.

- **Q1 (one or two PRs).** Agree with (a), two. The owner asked for a closer look, so the reasons have their own section below.
- **Q2 (size limits).** Agree with (a). Tell the owner that the new number for `transaction` can also be too low. It leaves 254 912 bytes. G3 planned 50 to 90 KB and used 352 764 bytes, and G4 plans 60 to 150 KB with the same kind of estimate. Measure after S3 and after S13, not only at the end of each part.
- **Q3 (one button in place of the ask button).** Agree with (a). It does not yet close the gap that it names: see P2.
- **Q4 (a form in the chat).** Agree with (a). The receiver is fixed, so a wrong send is not possible. P16 is about the list in the form.
- **Q5 (an item that is too large).** Agree with (a), with two changes: P5 and P6.
- **Q6 (a third person is named).** Agree with (a). The text before sending can say more. The reader also sees the day, the category and how each commitment ended.
- **Q7 (the demo).** Agree with (a). P18 says what story 96 needs so that a friend part can appear.
- **Q8 (`RP-2`).** Agree with (a). One function that builds the shown deal is better than two.

**One new point needs an owner answer:** what an exchange does with a friend's record when its own owner removed that signer (P9).

### One PR or two (Q1)

**Recommendation: two PRs, as `task.md` says.** The reasons are about quality:

1. **Part 2 changes how search works inside.** S13 moves the forwarding code and makes the call generic. Every forwarded search uses that code. The best proof is "the code moved, and each test of search passes unchanged". A reviewer can see that in a small PR. It is hard to see between the new cards and the new screen.
2. **Part 2 can be taken back alone.** If forwarded reads cause a fault in search, one revert removes them, and the view stays.
3. **Part 1 is useful without part 2.** The view reads up to 4 exchanges directly with the method that exists today.
4. **The Rust code is separate.** Part 1 is in `roym_transaction` and the card code of `roym_core`. Part 2 is in `roym_exchange`, `roym_federated_query` and the exchange types of `roym_core`.

**What two PRs cost.** One more full verify run, one more CI run and one more review by hand. The view, the texts, story 96, the backlog and the RP doc change in both.

**What earlier slices show.**

| Slice | PRs | Files | Added lines | Code review rounds |
| --- | --- | --- | --- | --- |
| G1b | 2 | 107 and 62 | 9 151 and 5 674 | 2 |
| G1c | 2 | 61 and 39 | 3 031 and 4 113 | 2 and 2 |
| G2 | 2 | 144 and 51 | 12 023 and 4 534 | 2 and 4 |
| G3 | 1 | 145 | 9 819 | 2 |

G3 shows that one PR can work. But G3 changed no code that another feature uses, and G4 does. The plan also says that one PR is "about twice as long as G3". Nothing in the plan shows this number, so I did not use it.

**If the owner wants one PR:** keep S13 as its own commits with no new behaviour, and review the code twice, after S12 and after S19.

### Findings

#### P1 — major — A slow exchange stops the whole read, because the router tries the call three times

*Where:* D-G4-14; T22. Code: [reputation_client.rs:59](../../../../crates/roym_exchange/src/app/reputation_client.rs#L59), [router.rs:462](../../../../crates/router/src/proxy/router.rs#L462), [epoch_budget.rs:54](../../../../crates/sandbox_wasm/src/engine/epoch_budget.rs#L54).

*Problem.* The plan says that 2 300 ms are left after a call of 2 400 ms. But `ask` marks its call as idempotent. The router then tries a call that timed out up to 3 times, and each try gets the full time. The waits between them are about 100 and 200 ms. So a slow exchange costs 3 × 2 400 + 300 = 7 500 ms. The waiting time of a single `call` counts in the 5 seconds of the guest. Only `call-all` gets its waiting time back.

*Failure case.* The exchange of a seller is slow or hangs. Alice opens the view. The host stops the guest after 5 seconds. The Hub gets an internal error and not `source-unreachable`, so it cannot say what happened. Each try can also use one of the 10 forwarded reads a minute, and one permit. The same is true today with 2 000 ms (6 300 ms), and the view makes such reads much more often.

*Fix.* Make no second try for a read of evidence: `idempotent: false`, with and without `hops`. The Hub already has a retry button for the person. Do the same for `exchange.read-counterparty-sets`, which uses the same `ask`. The RP doc already has this rule for sends ("Each try of a send is one attempt"). Correct the sentence in D-G4-14. Add a test with an exchange that never answers: the reader gets `source-unreachable` in less than 5 seconds. Parity does not show this alone, because the native build has no such limit. T22 only prints the time of the check. Say which time is too long, and what happens then.

*Status:* Fixed (04735aa7). One try for every question that uses `ask`, so also for `exchange.read-opinion-state`. The check of the largest answer may take 2 000 ms.

#### P2 — major — The view does not open where people need it before an offer, or where the shown card arrives

*Where:* D-G4-6 (the five places); Q3; T13; section 8, row "Nobody can ask their contacts before they send an offer".

*Problem.* The five places are a quote, an as-listed offer, a bid, an offering page and a contact. Three moments are missing:

- **Before a quote.** A provider gets an enquiry from a stranger. The card has only the button to write a quote ([messages.ts:1003](../../../../crates/roym_web/ui/src/screens/messages.ts#L1003)).
- **Before a bid.** A bidder looks at the want of a stranger, in the search results or in Matches.
- **In the chat itself.** A shown deal and a standing card arrive in a direct chat. The card row holds only its kind, so the card shows no deal. The only place that shows it is the view, and the chat has no button for the view.

In all three, the stranger is not a contact, so the Contacts screen does not help.

*Failure case.* Ravi wants to buy from Asha. He opens the chat and presses **Show my record**. Asha sees "shown deal" in the chat and cannot open it. To see it, she must add Ravi as a contact first. The plan then marks the backlog row as resolved, but a provider still cannot ask before the quote.

*Fix.* Add the button to a verified incoming enquiry, to a want that a person can bid on, and to each incoming shown-deal and standing card. The subject is the signer of that record. Then the row in the backlog is really resolved. The RP doc also names "a deal" as a place. Add the button to the deal panel, or write the deviation. Extend T13 to all places. In story 97, let Alice open the view from the card that Carol sent.

*Status:* Fixed (04735aa7). All three moments and the deal panel have the button. D-G4-6 lists every place.

#### P3 — major — The trust warning is false when a contact showed only an opinion

*Where:* D-G4-7, first bullet; T11 ("a contact's opinion with no deal does not stop it").

*Problem.* There is no opinion with no deal. An opinion card holds a presentation with both receipt halves, and the reader's node checks that the contact and the subject are the two parties ([contact.rs:187](../../../../crates/roym_core/src/reputation/check/contact.rs#L187), [opinion.rs:55](../../../../crates/roym_core/src/reputation/check/opinion.rs#L55)). So it proves a deal between them, as a deal card does. `RP-29` stops the warning when source 2 has an answer that holds a deal with the subject. This answer holds one.

*Failure case.* Bob is a contact of Alice. He answers her question about Carol with his opinion only. The view shows Bob's words in the second column, and above them "Nothing here comes from somebody you trust". The text is false, and T11 would keep it that way.

*Fix.* Each checked answer of a contact, a deal or an opinion, stops the warning. Change the bullet and T11. Test an opinion alone. Test also that an answer that could not be read gives the words "could not be checked completely".

*Status:* Fixed (04735aa7)

#### P4 — major — Strangers can fill the store of shown deals, and then nobody can show a deal

*Where:* D-G4-4, rule 4; D-G4-5; T7.

*Problem.* The node keeps at most 50 deals of one signer and 2 000 in all, for 90 days. Over the limit it refuses a card. Any person who knows the address can open a direct chat. The node limits first contact to 3 new chats a day, but it counts each sender alone ([contacts.rs:256](../../../../crates/roym_profile/src/app/contacts.rs#L256)), and an open chat has no limit. A deal between two own keys has two good receipt halves, so it passes every check. A refused card also gets a card row, so the node never files it again. For standing cards the plan has no limit at all.

*Failure case.* Somebody makes 40 identities with 50 deals each and sends 2 000 cards to a shop. Each identity opens one chat, so the first-contact limit does not stop it. For up to 90 days, every honest customer who presses **Show my record** is refused with `too-many-shown`. Their node says that the card went, so they do not learn it. When there is space again, their card stays refused.

*Fix.* A full store must not refuse a new person. When 2 000 is reached, remove the oldest rows of the signer who holds the most rows, and then file the new card. For the 51st deal of one signer, remove the oldest of that signer, or keep the refusal. Give standing cards a limit in all too, and remove the oldest. (An exchange never removes old records to make room, by `RP-40`. This store is a private copy on the reader's node, so that rule does not fit here.) Change T7: 40 signers fill the store, and the deal of a new signer is still filed.

*Status:* Fixed (04735aa7). The 51st deal of one signer removes that signer's oldest. No card is refused for a full store.

#### P5 — minor — In a friend part, opinions can push out the newest record, and a large opinion never fits

*Where:* D-G4-12, table; Q5; T16; exit criterion 6. Code: [read.rs:99](../../../../crates/roym_exchange/src/app/evidence/read.rs#L99).

*Problem.* Opinions go in first and may fill half of the 96 KiB. The RP doc says that a friend always keeps its first record. I measured the size of items as they are in the answer, with no membership data and no withdrawal:

| Commitments | Record with confirmations | The same with up to 8 EEP versions | Opinion with 2 000 characters | The same opinion with its first version |
| --- | --- | --- | --- | --- |
| 1 | 9 202 | 10 837 | 9 803 | 19 520 |
| 4 | 17 782 | 24 325 | 14 015 | 27 944 |
| 8 | 29 222 | 42 309 | 19 631 | 39 176 |
| 16 | 52 130 | 65 217 | 30 884 | 61 682 |

The part has 98 304 bytes, and half is 49 152. So after 48 KiB of opinions, the two largest records of the last row do not fit, although each fits alone. And an opinion with its first version does not fit in its half from 12 commitments on (50 426). The steps of Q5 cannot make it smaller, because they do not name `first`.

*Failure case.* The newest record about a subject says "not received" for a deal with 16 commitments. A few people wrote opinions about the subject. The friend part skips the record and shows older, good ones. Only the totals and `truncated` show that something is missing.

*Fix.* In a friend part, put the newest record in first, then the opinions up to their half, then the other records. For an opinion, leave out the first version before the opinion is skipped, and set `truncated`. Add both to T16 with the sizes above.

*Status:* Fixed (04735aa7). An opinion loses only the text of its first version. The entry stays, or the label "revised" would go too.

#### P6 — minor — The subject can remove a publisher's trust label with a long response

*Where:* Q5 (a), the order of the two steps; T16.

*Problem.* The plan leaves out the membership data first, and the text of the response second. The subject writes the response and controls its size. The membership data belongs to the publisher.

*Failure case.* The subject answers a bad record with a response of almost 64 KiB. The friend leaves out the membership data. It still does not fit, so it also leaves out the response text. Now the record stands there with no label, so a record of a trusted member looks like one of an unknown person.

*Fix.* Leave out the text of the response first. Leave out the membership data only when the item still does not fit. Test it with a response of the largest size: the label stays.

*Status:* Fixed (04735aa7)

#### P7 — minor — The plan does not say when an exchange answers in the form of a friend part

*Where:* D-G4-11, D-G4-12, D-G4-13.

*Problem.* For search, the small form is used when `visited` is not empty and `hops` is 0 or absent ([forward_search.rs](../../../../crates/roym_exchange/src/app/forward_search.rs)). The counting rule is stricter: the last entry of `visited` must also be the caller. The plan names the cap of a friend part, but not the rule that chooses it. It also does not say what a cursor together with `visited` does.

*Failure case.* The builder uses the rule of the counter for the form. Then a call that only looks forwarded gets the full page of 768 KiB. The asking exchange drops it as unreadable.

*Fix.* Write the rule in D-G4-12: the same one as for search. A call with `visited` and a cursor gets an ordinary page and counts as an ordinary call, or is refused. Choose one, and add it to T18 or T20.

*Status:* Fixed (04735aa7). A cursor together with `visited` is refused.

#### P8 — minor — A friend that did not answer has totals of zero

*Where:* D-G4-12, the fields of a part; D-G4-15.

*Problem.* A part always has `totals` and `opinion_totals`. For a friend that timed out, both would be 0. That is a statement about the subject that nobody made.

*Failure case.* The friend is off. The box says "0 records, 0 not received", beside the line that it did not answer. A reader takes the zero for a clean record.

*Fix.* Leave out both totals when the outcome is not `ok`. The Hub draws no count then. Add this to T17 and T23.

*Status:* Fixed (04735aa7)

#### P9 — minor — A removed signer comes back through a friend, and the owner was not asked

*Where:* D-G4-12, last paragraph; section 2.3; section 11.

*Problem.* The asking exchange does not apply its own removed signers to a friend's part. For intents the rule is the other way: "The exchange's hide also covers what its friends send" (EM-15). `RP-40` says that the marker of a removed signer is visible "in every read". The plan has a reason, but it is in no question and in no deviation.

*Failure case.* The owner of an exchange removes 100 fake signers. The next answer of the same exchange shows new records of the same signers, passed on from a friend.

*Fix.* Ask the owner: (a) pass the part on as it came, and write the deviation from EM-15 in the EM doc and from `RP-40` in the RP doc; or (b) remove the text of the exchange's removed signers from each part, with the marker, as in its own records. My view is (a). The part names its source, the source keeps its own list, and the totals of the friend would no longer fit its records with (b).

*Status:* Fixed (04735aa7). Owner: (a). The rows are in the RP doc and the EM doc.

#### P10 — minor — One label counts deals over all sources, and another rule forbids it

*Where:* D-G4-6 ("no number covers more than one source"), D-G4-8 ("over all sources of the view. The line says how many"); T11; T13; exit criterion 2.

*Problem.* The label "many deals in one day" counts over all sources and shows the number. T13 checks that no text has a number over two sources. Both tests cannot pass.

*Failure case.* A deal from a contact and five from an exchange give a line with "6". That is a merged number, which `RP-28` forbids.

*Fix.* Keep the count over all sources, because the rule needs it, and show no number: "More than 5 of the deals here were made with the same person on one day." Correct D-G4-8 and T11. Count a deal that appears twice only once.

*Status:* Fixed (04735aa7)

#### P11 — minor — The second column needs changes that the plan excludes

*Where:* D-G4-6, "Your contacts" and "Opinions"; T13.

*Problem.* Two things do not fit:

- `renderAskPanel` moves "with no change of its own". It keeps the answers inside itself ([ask_panel.ts](../../../../crates/roym_web/ui/src/contacts/ask_panel.ts)). But the trust warning and the label "many deals in one day" need these answers, and must know when the read ended or failed.
- An opinion of a contact stays in the second column, among the deals. T13 says that opinions are outside the columns, and `RP-28` says that they are apart from evidence.

*Failure case.* The builder reads the answers a second time for the warning. The two reads can differ, and the warning does not fit what the column shows.

*Fix.* Let the panel give its answers and its state to the view, with a callback. Inside one contact, show the opinions under their own small heading, after the deals. Write in T13 and in the deviations of the RP doc that a contact's opinions stay with the contact.

*Status:* Fixed (04735aa7)

#### P12 — minor — A deal with no progress report does not say how it formed

*Where:* D-G4-8, first bullet; T11.

*Problem.* `formed_as` comes from the progress report and is optional ([types.rs:48](../../../../crates/roym_core/src/presentation/types.rs#L48)). A record from the other party can have no report. `RP-31` wants the line on each deal.

*Failure case.* A deal agreed as listed has no report. The Hub shows no line, so the reader misses the weak signal and does not know that something is missing.

*Fix.* Add a line for this case: "This record does not say how the deal was made." Add it to T11.

*Status:* Fixed (04735aa7)

#### P13 — minor — The plan does not say which exchange each place passes as `foundAt`

*Where:* D-G4-6, "Published at …".

*Problem.* `foundAt` is read first, under "the exchange where you met them". The quote has it from the enquiry, and the as-listed offer from the search. A bid has only `home_exchange` ([bids.ts:155](../../../../crates/roym_web/ui/src/wants/bids.ts#L155)), and the bidder chose it. A contact has none.

*Failure case.* The builder passes `home_exchange` of the bid. The bidder runs that exchange. The view then shows its records first, as the place where the reader met them.

*Fix.* Add a small table to D-G4-6: each place, and where its `foundAt` comes from. For a bid, pass none, or show the exchange under the words "named by the bidder". Never use a value that the subject chose as the place of meeting.

*Status:* Fixed (04735aa7). A bid and an enquiry pass none, because the other party chose the value.

#### P14 — minor — "This record shows no answer" can stand beside an answer that was not checked

*Where:* D-G4-8, last bullet; D-G4-12.

*Problem.* The line about an open demand shows when no *checked* response has a decline. A response can be there and be unchecked: the 560 signatures were used up, or a friend left out its text (Q5).

*Failure case.* The issuer declined the demand and published it in the response. A friend part leaves the text out. The Hub says "This record shows no answer", and below it "There is an answer. Read it at …".

*Fix.* When a response is there and is not checked, show another line: "A demand was signed. The answer beside this record was not checked." Show the first line only when there is no response, or a checked one with no decline. Add it to T11 and T23.

*Status:* Fixed (04735aa7). One line covers a response that was not checked, failed or was removed.

#### P15 — minor — A person with more than 16 currencies cannot sign a standing card

*Where:* D-G4-1, D-G4-3.

*Problem.* The record allows at most 16 currencies. `obligation.outstanding` has no such limit ([statement_part.rs:33](../../../../crates/roym_obligation/src/app/statement_part.rs#L33)). The plan says nothing about the sender's side.

*Failure case.* The node signs the first 16, and the total is wrong without a word. Or it signs all 17, and each receiver refuses the card.

*Fix.* Refuse with a code of its own, for example `too-many-currencies`, and sign nothing. Never cut the list. Add it to T4, and add the words for the Hub.

*Status:* Fixed (04735aa7)

#### P16 — minor — The list in "Show my record" is too large for a busy person

*Where:* Q4 (a); S10.

*Problem.* `agreement.list` gives 200 deals by default. Each has its full terms and both signed receipt halves ([agreement_ops.rs:78](../../../../crates/roym_transaction/src/app/agreement_ops.rs#L78)). The router refuses an answer over 1 MiB. The two halves and a report have 6 147 bytes for one commitment and 27 168 for sixteen (RP doc, "Size").

*Failure case.* A shop with some hundred deals opens the form. The call fails, so the busiest people cannot show a record. I found this by reading and did not run it.

*Fix.* Give the form a small answer: a local method that lists agreement, other party, day and state of each formed deal, with a limit and a cursor. G3 has such a type for the contact question (`OfferedDeal`). Or call `agreement.list` with a small limit and pages, and say which limit. Add a test with 200 deals.

*Status:* Fixed (04735aa7). A small local method, `transaction.showable-deals`.

#### P17 — minor — The same friend can appear under two exchanges

*Where:* D-G4-9, D-G4-15.

*Problem.* The rule covers a friend that the view also reads directly. It does not cover a friend of two of the reader's exchanges. Also, exchanges load one after another, so a friend box can appear before the direct read of the same exchange starts.

*Failure case.* Alice uses two exchanges, and both have the same friend. The view shows the friend twice, with its totals twice.

*Fix.* One box for each friend exchange in the whole view: the first part with the outcome `ok`. The box names the exchanges that asked it. Leave out a friend that is in the list of exchanges to read, from the start. Add both cases to T23.

*Status:* Fixed (04735aa7)

#### P18 — minor — Story 96 cannot show a friend part as it is

*Where:* Q7 (a); S18.

*Problem.* In story 96, Alice finds the offering at Bob's exchange, and that is where the record is. So the view reads that exchange directly, and D-G4-9 leaves out its friend box. Alice's own exchange with Bob's as its friend is set up in story 95, not in 96.

*Failure case.* The builder finds at S18 that the box never appears, and adds a node or a long wait to a story that once took 10.4 of its 15 minutes in CI.

*Fix.* Write the scene in the plan. In story 96, Alice opens the view of Bob from **Contacts**, where there is no `foundAt`, and her only exchange is her own, with Bob's as a friend. Or put the scene in story 95. Say which story sets up the friend, so that the story also runs alone.

*Status:* Fixed (04735aa7). The scene is in story 96, before Alice takes her record back.

#### P19 — minor — Small corrections in the text

*Where:* section 9; D-G4-2; T5.

*Problem and fix.*

- The close-out misses two docs. [roadmap.md](../../roadmap.md) line 69 still says "planning, Outline" for M08G. The "Progress" paragraph of [M08-overview.md](../M08-overview.md) has one part for each finished sub-milestone and none for M08G. Add both to section 9.
- D-G4-2 refuses a deal that is not formed with `item-not-allowed`. The function that it uses answers `deal-not-formed` ([collect.rs:58](../../../../crates/roym_transaction/src/app/outcome_ops/collect.rs#L58)). Choose one code, because T13 checks that each code has words in the Hub.

*Status:* Fixed (04735aa7). The code is `deal-not-formed`.

### Notes, no item

- **The text of the first-contact limit.** The Safety screen says "How many strangers may start a conversation with you". The code counts the chats of each sender alone. This is on `main` and is not part of G4.

## Plan review round 2 — Claude Sonnet 5.6 (Claude Code), 2026-12-31

The same plan version as round 1 (`13ae7352`). Round 1 ran on the same tool as the plan author. This round runs on a different tool, so the rule in [session-strategy.md](../../session-strategy.md) is now met.

**Counts:** 0 blocker, 1 major (P20), 7 minor (P21 to P27) new. The 19 items of round 1 hold. **27 open** (0 blocker, 5 major, 22 minor).

### Check of round 1

I tested each item again against the plan and the code. All of them hold. Three details to add:

- **P1** is also true for `exchange.read-counterparty-sets`, as its fix already says.
- **P18:** story 95 makes each exchange a friend of the other. So story 96 can show an empty box for Alice's exchange. It still cannot show a friend's record, so the finding stands.
- Round 1 said that only one deviation (P9) and two living docs (P19) are missing. There is one more of each: P26 and P25.

### What was checked and found correct (new in this round)

- **A shown card is filed without opening the chat.** Each incoming message makes an event, and the drive syncs that chat ([drive.rs:149](../../../../crates/roym_transaction/src/app/drive.rs#L149)).
- **`transaction.shown-records` stays under 1 MiB.** A checked view of a deal with 16 commitments is 10 942 bytes, so 50 are about 550 KB. I measured this with the test fixtures.
- **The trust warning uses the right label.** A membership label has the state `valid` only when an authority that the reader trusts gave it.
- **The Hub has the times** for the "final within 10 minutes" signal: each record of a view carries `issued_at_secs`.
- **The behaviour-change audit** (plan section 4) holds. `roymctl` calls none of the changed methods, and shown cards cannot fill the chat's limit of 2 000 cards in normal use.
- **S2 builds before S3.** Until S3 adds its branch, `file_own_card` files an own shown card with a plain view of its payload ([app.rs:557](../../../../crates/roym_transaction/src/app.rs#L557)).

### Owner questions: reviewer view

No change from round 1.

### Findings

#### P20 — major — The lines about how a deal formed reach only one of the four places that show a deal

*Where:* D-G4-6, D-G4-8, B5, S6, T11. Code: [answer_card.ts:25](../../../../crates/roym_web/ui/src/contacts/answer_card.ts#L25), [opinion_card.ts:136](../../../../crates/roym_web/ui/src/reputation/opinion_card.ts#L136).

*Problem.* D-G4-8 adds the lines ("how the deal formed", "final soon after forming", "a demand was signed") to the record card. The view shows deals in four places:

- **What they show:** D-G4-6 draws the shown deals with `commitmentEl`, not with the record card.
- **Your contacts:** `renderAskPanel` moves "with no change of its own". It draws the contact's deals with `answerCard`, which shows the date and the commitments, and a line when there is no progress report.
- **Published at:** the record card. This is the only place with the lines.
- **Opinions:** `opinionCard` shows the membership label, the dates, the rating and the text. It shows no line about the deal.

`RP-31` says that **each** deal in the view shows its `formed_as` and the weak signals.

*Failure case.* A farm of fake identities writes five-star opinions about its own as-listed-instant deals and publishes no evidence record. The view shows the ratings and no weak signal. Or a contact's deal that was formed as listed shows no line in the second column.

*Fix.* Write one function in `record_words.ts` that gives these lines from a checked view. Use it in the record card, the shown deals, `answerCard` and `opinionCard`. Change "moved here with no change of its own". The count of "many deals in one day" takes the deals of opinions too, and counts each agreement once. T11 and T13 test each of the four places.

*Status:* Fixed (04735aa7)

#### P21 — minor — A read tells each exchange whom the reader looks up, and nothing says so

*Where:* D-G4-6, D-G4-11, D-G4-14, D-G4-15; "How this is shown to an end user".

*Problem.* The reader's node sends the subject's DID to each exchange that the view reads. The exchange knows who calls, because it forwards only for a verified caller. With `hops: 1`, each friend learns the subject too; it sees the asking exchange as the caller. The view reads up to 4 exchanges when the person opens it. For a bid, `foundAt` can be the exchange that the bidder chose (P13), so the bidder learns who looks at them. **Read there** calls any DID that an exchange names as a friend. Neither [ADR-0032](../../../decisions/0032-disclosure-of-deal-evidence.md) nor the RP doc says what a read shows. The Hub does warn before a contact question ("Each contact sees that you asked").

*Failure case.* A person opens the view to check somebody before they trust them. That person runs the exchange in the bid, and sees the lookup.

*Fix.* Add one line in the view: "Each exchange read here can see that you looked up this person." Read an exchange that the subject chose only after a tap. Add the fact to the known limits of the RP doc.

*Status:* Fixed (04735aa7). No place passes an exchange that the subject chose, so none is read by itself.

#### P22 — minor — The sender cannot see what they showed, and cannot take it back

*Where:* D-G4-4, D-G4-5, T6, S10; Q4, Q6.

*Problem.* The sender's node keeps no row. The card row of an own card holds only its summary, so the chat says that a deal was shown and not which one. A shown deal names a third person (Q6), and the sender cannot check later whom they named. Deleting the message does not remove the record on the other side: the row there goes only after 90 days. Nothing says this.

*Failure case.* Asha shows two deals to two people. Later she cannot tell which one she sent to whom. She deletes a card in a chat and believes that the other person no longer has it.

*Fix.* Keep in the card summary of an own card the agreement id (for a deal) or the numbers (for a standing card), and draw them. Add to the text before sending: "They keep this for 90 days. Deleting the message does not remove it." Test the summary and the text.

*Status:* Fixed (04735aa7). The form also says that the other person can keep a copy.

#### P23 — minor — A friend part has no closed-group check, and does not say so

*Where:* D-G4-7, D-G4-15.

*Problem.* The label is computed for the exchanges that are read directly. A friend part gets no `read-counterparty-sets` call. D-G4-7 says that a missing label must not be read as a good sign, but the friend box has no line for this.

*Failure case.* A closed group publishes its records at a friend exchange. They appear with no label, which looks clean.

*Fix.* In each friend box, say: "These records were not checked for a closed group." Or make the call at the friend, and count it in the limits. I recommend the line. Add it to T23.

*Status:* Fixed (04735aa7). The line, as recommended.

#### P24 — minor — The cap of the own page and T17 cannot both hold

*Where:* D-G4-12, table; T17. Code: [read.rs:111](../../../../crates/roym_exchange/src/app/evidence/read.rs#L111), [:136](../../../../crates/roym_exchange/src/app/evidence/read.rs#L136).

*Problem.* The table gives the own page before friends 352 KiB, and says that the first item of each list always goes in. One opinion item can hold the opinion, its first version and the response, each a signed record with a payload of up to 64 KiB, and membership data of up to 96 KiB. So the two first items can pass 352 KiB. T17 asks that the own page keeps its cap also with a large first item of each list.

*Failure case.* The builder writes T17 with the largest items, and it fails. The builder then changes the test, or skips a first item and breaks "a reader can always go on".

*Fix.* Say which rule wins. By the limits, the two first items can reach about 500 KiB (computed, not measured). With 4 parts of 96 KiB the answer stays under 1 MiB, but with little room. Write that bound in the table, and let T17 test the whole answer with the largest items, escaping included.

*Status:* Fixed (04735aa7). The first item wins over the cap.

#### P25 — minor — One more living doc line becomes false

*Where:* section 9. Doc: [roym-integrated-experience-spec.md:927](../../../roym-integrated-experience-spec.md#L927).

*Problem.* The section "Asking your contacts about a person" says that the button is **Ask my contacts about this person**, under the line about opinions. D-G4-6 replaces it with the view. Section 9 lists other lines of this file (506, 839, 1000, 540), but not this one.

*Fix.* Add lines 927 to 930 to section 9.

*Status:* Fixed (04735aa7)

#### P26 — minor — The missing cursor is a deviation that the plan does not list

*Where:* section 2.3; D-G4-12. Doc: [change.md:504](../../changes/roym-reputation/change.md#L504).

*Problem.* The design of the RP doc says that the Hub offers a direct read at the friend "with a cursor". D-G4-12 gives no cursor: a direct read starts at the first page. The plan has a backlog row for this, but 2.3 has no deviation.

*Fix.* Add the row to 2.3, and write it in "Deviations" of the RP doc.

*Status:* Fixed (04735aa7)

#### P27 — minor — The claim about VX-12 is wider than what two of the columns can show

*Where:* section 3.1, row `VX-12, VX-55`; D-G4-4, rule 2. Code: [proof.rs:93](../../../../crates/roym_core/src/reputation/proof.rs#L93).

*Problem.* The plan says that the view shows which party failed each commitment. A shown deal and a contact's deal carry no `commitment-failure` record (D-G4-4, rule 2, and the G3 check). The code says that a progress report alone names nobody, because it is only the writer's word. So the first two columns can show "failed" under the giver, as the report says it, and no signed proof of who failed. Only published evidence has that. No test is named for the claim.

*Fix.* In the VX close-out, say that signed attribution is shown for published evidence only, and that the other two columns show the progress report. Name the test.

*Status:* Fixed (04735aa7)

### Notes, no item

- **T9 and the file size.** `contract.rs` in `method_contract` has 775 of 800 lines. Put the new shapes in another file.
- **The count in the third column.** `RP-27` counts distinct counterparties for each source. D-G4-6 names the number only for "What they show". Say what the third column counts, over which loaded pages.

## Owner answers — 2026-12-31

The plan fix applied these in `04735aa7`.

- **Q1, one or two PRs.** The owner's rule: two PRs only if one PR would risk code that drifts from the plan, or less robust code. Reverting part 2 alone is not a requirement. Reviewer: that risk comes from one long build session and one late review, and one branch can handle both. So: **one PR**, with three conditions.
  1. Part 2 is built in a new session.
  2. Part 1 gets a code review and its fixes on the branch, before part 2 starts.
  3. S13 keeps its own commits, with no new behaviour. Every test of search passes unchanged.

  A draft PR after part 1 gives a full CI run for part 1. The plan fix changes Q1, the two "Pull request" headings of section 6, S12, section 7.2 and exit criterion 10. [task.md](task.md) says "L, two PRs" for G4, so it changes too.
- **Q2 to Q8.** The owner agrees with the reviewer. Each one is option (a):
  - Q2: the limit of `transaction` is 4 500 000 bytes and of `exchange` 4 400 000. Measure early, after S3 and after S13. If a build passes a new number, stop and ask.
  - Q3: one button opens the view. Add the missing places (P2).
  - Q4: the form is in the chat. P16 and P22 apply to it.
  - Q5: make a large item smaller, then skip it. Leave out the text of the response first (P6), and give a large opinion a smaller form (P5).
  - Q6: allow it, and say so before sending.
  - Q7: extend stories 96 and 97. Story 96 changes so that a friend's record can appear (P18).
  - Q8: use the G3 function, and change the words of `RP-2`.
- **P9.** The owner agrees with option (a): a friend's part is passed on as it came. The plan fix writes the difference from `EM-15` in the EM doc and from `RP-40` in the RP doc, and adds both rows to section 2.3.
- **The reader's own record** (asked after the plan fix, applied in `2aabe88a`). A checked record or opinion by the reader also stops the trust warning (`RP-29`, D-G4-7).

## Plan review round 3 — Claude Sonnet 5.6 (Claude Code), 2026-12-31

Plan reviewed: the version of `04735aa7`, the fix of rounds 1 and 2.

**Summary:** P1 to P27 are confirmed fixed. 2 new items: 0 blocker, 0 major, 2 minor (P28, P29). **0 open.**

### Check of rounds 1 and 2

I read the fixed plan against each item. Where a fix depends on the code, I checked the code of `main`. I ran no test.

| Id | Result |
| --- | --- |
| P1 | Confirmed: `ask` makes one try. The new test `T25` has a fault of its own, see P28. |
| P2 | Confirmed. D-G4-6 lists every place, with the chat, the enquiry, the want and the deal panel. |
| P3 | Confirmed. A contact's opinion stops the warning, and T11 tests it. |
| P4 | Confirmed. No card is refused for a full store. See the notes. |
| P5 | Confirmed. The newest record goes in first, and an opinion can lose the text of its first version. |
| P6 | Confirmed. The response goes first and the membership data last. |
| P7 | Confirmed. The rule of search, and `visited` with a cursor is refused. |
| P8 | Confirmed. No totals when the outcome is not `ok`. |
| P9 | Confirmed. The owner's answer is in the plan, the RP doc and the EM doc. |
| P10 | Confirmed. The line has no number. |
| P11 | Confirmed. A callback, and the contact's opinions stay with the contact. |
| P12 | Confirmed. |
| P13 | Confirmed. In the Hub, each `foundAt` of the table comes from the reader's own search or enquiry. |
| P14 | Confirmed. |
| P15 | Confirmed. `too-many-currencies`. |
| P16 | Confirmed. `transaction.showable-deals`. |
| P17 | Confirmed. One box for each friend. |
| P18 | Confirmed. The two helpers that S18 moves are in story 95. |
| P19 | Confirmed. |
| P20 | Confirmed. One function for four cards. A checked opinion already has the deal's view, so no node change is needed. |
| P21 | Confirmed. |
| P22 | Confirmed. |
| P23 | Confirmed. |
| P24 | Confirmed. The first item wins over the cap, and T17 fits this. |
| P25 | Confirmed. |
| P26 | Confirmed. |
| P27 | Confirmed. The named test exists. |

### What else was checked in the new text

- Every file and line link of the plan exists, and every line link points at the named code. The living-doc lines of section 9 point at the named text.
- `max_hops` is at most 1 (`MAX_HOPS`), so a friend cannot pass an evidence read further.
- `obligation.outstanding` is not a wire method, so the sibling call of `transaction` is not a new admission rule. T15 runs it on a real node.
- Demo stories 96 and 97 share their nodes and run one after the other. The new exchange list of Alice does not break a later step: none of them searches.

### Findings

#### P28 — minor — T25 cannot work as it is written

*Where:* T25; D-G4-14; exit criterion 11. Code: [test_proxies.rs:111](../../../../crates/roym_web/tests/dual_build_parity/test_proxies.rs#L111), [capabilities_proxy.rs:148](../../../../crates/sandbox_wasm/src/host_capabilities/capabilities_proxy.rs#L148), [router.rs:462](../../../../crates/router/src/proxy/router.rs#L462).

*Problem.* The parity tests do not use the router. Their two test proxies answer the slow friend themselves. They do not read the timeout of the request, and they never try again. For a single call, the host only puts the timeout into the request. It does not enforce it, as it does for `call-all`. So the call waits 30 seconds, and there is no retry policy to run with.

*Failure case.* The builder writes T25 as said. The answer does not come in 5 seconds. The builder removes the test, and exit criterion 11 has no proof.

*Fix.* Make both test proxies stop at `request.timeout` and answer `ProxyError::Timeout`. Then the test shows that one wait of 2 400 ms ends in `source-unreachable`. "One try" is proved by the check of the call options, because the router tries again only for a call that is idempotent or has a key. Remove the words "with the router's default retry policy".

*Status:* Fixed (2aabe88a)

#### P29 — minor — The plan does not say which time budget the reader sends

*Where:* D-G4-14. Code: [gather.rs:33](../../../../crates/roym_federated_query/src/gather.rs#L33), [forward_search.rs:108](../../../../crates/roym_exchange/src/app/forward_search.rs#L108).

*Problem.* The plan sets the timeout of `ask` to 2 400 ms. It does not say that `read-evidence` puts `budget_ms` into the call. Without it, the asked exchange uses `BASE_MS`, 1 700 ms. Its friends then get at most 1 000 ms. Search sends `budget_ms = find_budget_ms(hops)`, and the EM doc has this as the rule for the client.

*Failure case.* A friend that needs 1 200 ms is `timed-out` in every view, although the reader waits long enough for it. No test of the plan shows this.

*Fix.* In D-G4-14: with `hops: 1`, `read-evidence` sends `budget_ms: 2400`. Add it to the check of the call in T25.

*Status:* Fixed (2aabe88a)

### Notes, no item

- **A full store, the cost.** Rule 4 of D-G4-4 needs a count for each signer. The plan does not say how to get it. `aggregate` of the data layer can count by signer. A read of all 2 000 rows with their views can be about 22 MB (computed, not measured).
- **A full store, what stays.** About 2 000 false identities with one deal each still hurt an honest person: with a second shown deal, that person is the signer with the most, so their first one goes. This needs many more identities than the case of P4.
- **D-G4-15 wording.** It says that "the two warnings" read the friend parts. Only the trust warning does. The next sentences say so for the closed group.

## Plan review round 4 — Claude Sonnet 5.6 (Claude Code), 2026-12-31

Plan reviewed: the version of `2aabe88a`.

**Summary:** P28 and P29 are confirmed fixed. 1 new item: 0 blocker, 0 major, 1 minor (P30). **0 open.**

### Check of round 3

| Item | Result | How I checked it |
| --- | --- | --- |
| P28 | Confirmed | T25 and step S16 now give both test proxies the stop at `request.timeout`. A call that sets no timeout has `None` there, so the new stop changes only calls that set one. The native host passes a call to `HostState`, so both builds put the timeout into the request. |
| P29 | Confirmed | D-G4-14 now sends `budget_ms: 2400`. With it, friends get 2 400 − 700 = 1 700 ms, and without it 1 000 ms ([forward_search.rs:128](../../../../crates/roym_exchange/src/app/forward_search.rs#L128)). Search sends the same value. |

**The new owner decision** (the reader's own record stops the trust warning): D-G4-7, D-G4-15, T11, S11, section 2.3 and the RP doc say the same. The Hub already knows the person's own DID. No item.

### New item

#### P30 — minor — The plan states a full store's limit as smaller than it is

*Where:* D-G4-4, rule 4, the last sentence.

*Problem.* It says that about 2 000 false identities "can still push out the older deal of a person who showed two". They can push out every deal of that person, also a single one. When every signer holds one deal, the oldest deal goes, and that is the honest one. The wrong sentence comes from my own note of round 3.

*Failure case.* A person shows one or two deals. Then 2 000 false identities show one deal each. The reader's store holds no deal of that person. I ran the rule as a script: after 1 999 false identities the person keeps one deal, after 2 000 none.

*Fix.* Replace the sentence: "One limit stays: about 2 000 false identities with one deal each, shown after a person's deals, push out all of them, also a single one. The person can show a deal again."

*Status:* Fixed (eb01be1d)

### Notes, no item

- **Parity calls with a timeout.** After the fix of P28, such a call can fail when a local call in a debug build is slower than its timeout. Before, only a call to many targets enforced it. If an old parity test starts to fail only sometimes, look here first.
- **The exchange design says more.** "Known limit: fake identities" in [roym-value-exchange](../../changes/roym-value-exchange/change.md) says that the UI shows when a party is supported only by sources 1 and 3 with no trusted credential. The new own-record rule is an exception. Write it into that doc at the close-out.

## Plan review round 5 — Claude Sonnet 5.6 (Claude Code), 2026-12-31

Plan reviewed: the version of `eb01be1d`.

**Summary:** P30 is confirmed fixed. No new item. **0 open.**

| Item | Result | How I checked it |
| --- | --- | --- |
| P30 | Confirmed | D-G4-4 rule 4 now has the proposed sentence. No other line of the plan states the old limit. T7 agrees with the rule. |

The exchange doc's own-record exception is now in the close-out list of the plan. This round checked only the change of `eb01be1d`.

## Code review round 1 — Claude Sonnet 5.6 (Claude Code), 2026-12-31

Reviewed at `f95665cf`, part 1 of the slice. The base is `main`. This is [PR #476](https://github.com/syneroym/syneroym/pull/476). Line numbers are at `f95665cf`. Part 2 (forwarded reads) is not built, so this round does not cover it.

**The reviewer and the author are the same tool.** The review prompt names Claude Opus 5.6 as the reviewer. This session ran on Claude Sonnet 5.6, and the code was written by Claude Sonnet 5.6. The rule in [session-strategy.md](../../session-strategy.md) asks for a different tool. The owner decides if another tool must repeat this round.

**Counts: 0 blockers, 1 major, 6 minor. 7 open.**

"A temporary test showed" means: a small test was run and then deleted. No code changed.

### What was checked and found correct

- **Receive (D-G4-4).** The steps run in the order of the plan. The signed text of a received card is not kept. The record row is written before the card row. The newer signed record stays.
- **Send (D-G4-3).** A group chat, an unformed deal and a large card are refused. A shown deal has no quote and no disclosure. A failed send answers `sent: false`. When `obligation` fails, nothing is signed.
- **Store limits.** The limits use `aggregate` of the data layer. A run of the same SQL on SQLite shows that it works. The 90-day upkeep removes at most 20 rows a run.
- **Backup.** No bundle holds a shown record. An imported card is marked as not checked, with words in the Hub.
- **Changed old code.** `check_contacts_deal` runs the same checks in the same order as before. The signing of a contact's deal moved to `show_ops` and does the same.
- **Wire.** Four new methods, all local. Two new card types. No new wire method. All of it is in the plan or in the Deviations of the RP doc.
- **`foundAt`.** I traced each value. Each comes from the reader's own choice. For a quote, the enquiry that gives `foundAt` must be signed by the reader, so the other party cannot choose it.
- **The split of `evidence_list.ts`.** The order of the parts is the same as on `main`.
- **Living docs, change docs and backlog.** I found no claim that is more than the code does. The test names in the rows `RP-2`, `RP-26` to `RP-31` and `RP-33` exist. The rows of section 8 of the plan are in the backlog.
- **Comments.** The planning reference check is clean.

### Tests and CI

- CI on `f95665cf`: "Lints, licenses & checks" and the CLA check passed. The six test jobs and Playwright were still running when this round was written.
- The local branch also has `f5c6de36` ("cargo update", `Cargo.lock` only). CI has not run on it. It is pushed together with this review.
- Run here: `syneroym-roym-transaction` and `syneroym-roym-core`, 1643 passed. Hub tests, 1635 passed in 145 files. Both counts are the ones in `status.md`.
- Not run here: `method_contract`, parity, the two-node tests and the demo stories.

### R1 — major — a shown card is not tied to the chat partner, and nothing names who signed it

*Where:* [accept.rs:24](../../../../crates/roym_transaction/src/app/show_ops/accept.rs#L24), [sync.rs:498](../../../../crates/roym_transaction/src/app/sync.rs#L498), [messages.ts:1202](../../../../crates/roym_web/ui/src/screens/messages.ts#L1202), [view_panel.ts:64](../../../../crates/roym_web/ui/src/reputation/view_panel.ts#L64), [shown_deal.ts:17](../../../../crates/roym_web/ui/src/cards/templates/shown_deal.ts#L17), [standing_card.ts:18](../../../../crates/roym_web/ui/src/cards/templates/standing_card.ts#L18).

*Problem.* The receiver's node takes a shown card from any signer who wrote the id of this chat into it (and, for a deal, who is one of its two parties). It does not compare the signer with the sender of the message. `Arrived` does not even have the sender. The received card shows only a title. The button under it opens the view of the signer. The view names nobody.

*Failure case.* Alice is about to accept a quote of Bob. Bob uses changed software. He sends in this chat a standing card and shown deals that D signed. D is a second identity of Bob, or a friend with a good history. Alice presses **What is known about this person** under the card. She reads D's numbers, D's records at the exchanges and the opinions about D, and believes that they are Bob's. The `conversation` field only stops a card that was moved from another chat.

A temporary test showed that the text of the view has neither the DID nor the name of the subject. The test [`a_shown_deal_is_checked_and_kept_without_its_signed_text`](../../../../crates/roym_transaction/src/app/tests/show_accept.rs#L83) already shows that a card from the sender `address`, signed by an unrelated new identity, is accepted.

The code does what D-G4-4 says. The gap is in the decision.

*Fix.*

1. Name the signer on the received card and at the top of the view: the contact name, or else the short DID.
2. Refuse the card when the signer is a saved contact whose `conversation_address` is not the sender, or when the sender is a saved contact with another DID. This is the rule of `is_contact_at` ([receive.rs:155](../../../../crates/roym_transaction/src/app/contact_ops/receive.rs#L155)).
3. When the chat already has a checked enquiry or quote from the other side, and the card has another signer, refuse it, or say this on the card and in the view.
4. For a stranger with no such record, say that the Hub cannot check that the sender is this person.

Points 2 and 3 change D-G4-4. Write the change into the plan and into the Deviations of the RP doc. The owner may choose between refusing and warning.

*Decision (owner, 2026-12-31):* refuse. The node refuses a shown card when it is clear that the signer is not the chat partner. That is one of these cases:

- The signer is a saved contact, and the sender's address is not the address that is kept for them.
- The sender's address is the one of a saved contact with another DID.
- The chat already has a checked enquiry or quote from the other side, signed by another DID.

A refused card says why, because an honest contact who moved to a new address is refused too. In every other case the node takes the card. The card and the view name the signer, and they say that the Hub cannot check that the sender is this person. This changes D-G4-4: the fix updates the plan and the Deviations of the RP doc.

*Status:* Fixed (ad63ba7b, 432c0a78, 70ff545d). The node refuses with `signer-not-sender` in the three cases of the decision, taken literally: a signer at their own kept address is still refused when a second contact has that address. The card and the view name the signer. Both texts that said too much are corrected. Proof: with the node check off, 3 tests of `show_accept` fail; without the card words, and without the note in the view, its Hub test fails.

### R2 — minor — the closed group is not asked after a retry

*Where:* [published_part.ts:92](../../../../crates/roym_web/ui/src/reputation/published_part.ts#L92), [evidence_list.ts:188](../../../../crates/roym_web/ui/src/reputation/evidence_list.ts#L188).

*Problem.* `askGroup` is called only in `loadAll`, once, after the first read. The retry button and **Show more** only load records.

*Failure case.* The first read of an exchange fails. The person presses the retry button. Five or more publishers show. The exchange is never asked who they trade with. No label shows, and no line says that this could not be checked. The reader takes the missing label as a good sign. D-G4-7 says that this must not happen. The same happens when the first page has fewer than 5 publishers and **Show more** brings it to 5.

A temporary test showed it: after the retry there were 5 records, 0 calls of `exchange.read-counterparty-sets` and no line.

*Fix.* When a list stops loading and its source was not asked yet, call `askGroup` and draw again. `askGroup` sets `asked` before it waits, so it cannot run twice. Add a test.

*Status:* Fixed (432c0a78). Also both cases of round 2: the answer is told to the open view, and a failed question has a retry. Proof: asking only in the first read fails 4 tests, not telling the answer fails 6, and keeping `asked` after a failure fails 1.

### R3 — minor — the contacts column has no retry

*Where:* [ask_panel.ts:194](../../../../crates/roym_web/ui/src/contacts/ask_panel.ts#L194), [ask_panel.ts:315](../../../../crates/roym_web/ui/src/contacts/ask_panel.ts#L315).

*Problem.* D-G4-6 says: "A failed read shows its error and a retry in its own part." This part shows only the error.

*Failure case.* `contacts.list` fails once. The column shows the error text and a disabled **Ask** button. The person must close the view and open it again. A temporary test showed it.

*Fix.* Put a retry button beside the error. It reads the contacts and the answers again. Add a test.

*Status:* Fixed (8ea36a83). Proof: with the retry button not wired, 2 tests of `ask_panel` fail.

### R4 — minor — what the exchanges listed is kept until the page is loaded again

*Where:* [published_part.ts:47](../../../../crates/roym_web/ui/src/reputation/published_part.ts#L47), [view_slot.ts:51](../../../../crates/roym_web/ui/src/reputation/view_slot.ts#L51).

*Problem.* `kept` holds the pages of each person, and nothing ever removes them. D-G4-6 asks only that a redraw keeps what is open.

*Failure case.* The reader opens the view in the morning. Later, a new record or a response arrives at the exchange. The reader closes the view and opens it again. The third column has the old records, totals and warnings. The other two columns are read again. Only loading the whole page again helps.

A temporary test showed it: after close and open, `exchange.read-evidence` was called once in total, and `transaction.shown-records` twice.

*Fix.* When the person closes the view with the button, remove the kept entry of that subject. A redraw still keeps it.

*Status:* Fixed (432c0a78). Proof: without dropping the kept entry, 1 test fails.

### R5 — minor — the flood limit is only in the plan

*Where:* [plan, line 403](slice-g4-implementation-plan.md), [RP doc, line 109](../../changes/roym-reputation/change.md), [store.rs:241](../../../../crates/roym_transaction/src/app/show_ops/store.rs#L241).

*Problem.* D-G4-4 names a limit that stays: about 2 000 false identities with one deal each push out all shown deals. Standing cards are removed oldest first, so the same number removes all of them. Neither the known limits of the RP doc nor [deferred-backlog.md](../../deferred-backlog.md) says this.

*Failure case.* One peer in one chat sends a few thousand cards. All records that other people showed are gone. A reader of the living docs or of the backlog does not know that this is possible.

*Fix.* Add one known limit to the RP doc and one row to the backlog.

*Status:* Fixed (70ff545d). A known limit in the RP doc and a row in the backlog. No test: it is text.

### R6 — minor — parts of T13 and T11 have no test

*Where:* [view_panel.test.ts](../../../../crates/roym_web/ui/src/reputation/view_panel.test.ts), plan T11 and T13.

*Problem.* These cases of the plan have no test:

- The view opens at each place of D-G4-6, with the `foundAt` of the table. Only `viewSlot` alone is tested.
- A bid and an enquiry never cause a read of the exchange that the other party named. This is a privacy rule.
- A sender's own card shows what was sent.
- Many deals in one day, counted with the deal of an opinion.

*Failure case.* A later change gives `foundAt` to the view of a bid. The view then reads the exchange that the bidder chose, and all tests pass.

*Fix.* Add one test for each place, which presses the button and checks the calls of `exchange.read-evidence`. Add tests of the two card templates with data, and one warning test with an opinion.

*Status:* Fixed (8ea36a83, 432c0a78). Tests for each place, both card templates and the count with an opinion's deal. Proof: a `foundAt` for a bid or for an enquiry fails its test, a quote without `foundAt` fails its test, and leaving out the opinions fails the count test.

### R7 — minor — `task.md` says that G4 has not started

*Where:* [task.md, line 5](task.md).

*Problem.* The status line says "G4 has not started". Part 1 is built.

*Failure case.* A new session reads the status line and plans the slice as not started.

*Fix.* Say that part 1 of G4 is built and part 2 is not.

*Status:* Fixed (70ff545d)

## Code review round 2 — Claude Opus 5.6 (Claude Code), 2026-12-31

Reviewed at `a4fdf280`, part 1 of the slice. The code is the same as in round 1. Only `Cargo.lock` and planning docs changed after `f95665cf`, so the line numbers of round 1 are still right. Part 2 is not built, so this round does not cover it.

**Why there is a second round.** Round 1 ran on the tool that wrote the code. The owner asked for this round on Claude Opus 5.6. The author is Claude Sonnet 5.6, so the reviewer is now a different one. Claude Opus 5.6 also wrote the plan of G4.

**New in this round: 0 blockers, 0 major, 3 minor (R8 to R10).** With R1 to R7: 0 blockers, 1 major, 9 minor. **10 open.**

### The findings of round 1

No fix is made yet, so there is no fix commit to check. I read the code again for each finding.

| Finding | Result | Note |
| --- | --- | --- |
| R1 | Confirmed, major | Two texts also say too much, and the fix must correct them. The comment of `check_sent_here` says that a card cannot be passed on as somebody else's. [system-architecture.md](../../../system-architecture.md) says that the records name the chat, "so they cannot be passed on". Both are true only for a card from another chat. |
| R2 | Confirmed, wider | There are two more cases. See below. |
| R3 | Confirmed | |
| R4 | Confirmed | |
| R5 | Confirmed | |
| R6 | Confirmed | |
| R7 | Confirmed | |

**R2, two more cases.**

1. *A redraw while the exchange is asked.* The chat is drawn again before `exchange.read-counterparty-sets` answers. The answer is then kept, but only the old, removed view hears of it. The open view shows no label and no "could not be checked" line until something draws it again. A temporary test showed it: no line after the answer came, and the label after the next redraw.
2. *A failed question is never asked again.* `asked` is set before the call and stays set ([published_part.ts:80](../../../../crates/roym_web/ui/src/reputation/published_part.ts#L80)). The line "could not be checked" has no retry and stays until the page is loaded again.

The fix of R2 must also tell the watchers of the list when the answer comes, and clear `asked` after a failure, with a retry.

### What was checked and found correct

- **Repeated cards.** `claim_card_record` marks a card that arrives twice as a repeat. The kept row does not change.
- **Groups.** A sync of a group files no shown card.
- **Store.** The count for each signer and the removal of the oldest row follow rule 4 of D-G4-4.
- **Moved code.** `sign_card`, `shown_deal` and the check of what a proof may hold do the same as before, in the same order.
- **Subjects of the view.** At each place the subject is the signer of the record there, and in a deal panel the other party. The offering page compares its person with the checked signer.
- **`foundAt`.** No place passes an exchange that the other party chose.
- **Lists.** `renderList` clears its old watchers, so a redraw of the deal panel does not draw twice.
- **Labels.** The two warnings, the closed group, the 10-minute line and the count for one day follow D-G4-7 and D-G4-8.
- **Hindi.** The new texts have the same meaning as the English ones.
- **Parity 361 and 362, and the two-node test.** I read them. They check what `status.md` says. I did not run them.

### Tests and CI

- CI on `a4fdf280`, when this was written: lints, Tests 1, 2, 5 and 6, Playwright and the CLA check passed. Tests 3 and 4 had not started.
- The run on `f95665cf` was cancelled by the push of round 1, so it never gave a full result. The push of this round starts a new run. **Check that this run is green. No commit of part 1 has a full green run yet.**
- Temporary Hub tests proved R8, R9, R10 and the first new case of R2. They were deleted. No code changed.

### R8 — minor — the open state belongs to a person, but the button belongs to a place

*Where:* [view_slot.ts:19](../../../../crates/roym_web/ui/src/reputation/view_slot.ts#L19), [view_slot.ts:51](../../../../crates/roym_web/ui/src/reputation/view_slot.ts#L51), [deferred-backlog.md:614](../../deferred-backlog.md).

*Problem.* `opened` holds only the DID of the person. One chat now has many buttons for the same person: the enquiry, the quote, each shown card and the deal panel. Two things go wrong.

1. The second button does nothing on the first press. That press only removes the person from `opened`.
2. After a redraw, the view opens at every place of that person. Each view reads `transaction.shown-records` and `contacts.list` again, and follows new cards by itself.

The backlog has a row for the second point. It says that this "costs space and not more reads". That is true only for the exchanges.

*Failure case.* Alice opens the view under Bob's quote. Then she presses the button under his shown deal, and nothing happens. The next message arrives, and the view under the quote closes by itself. Or she opens one view, a message arrives, and all of Bob's cards in the chat show a full view.

A temporary test with three places showed both. The first press on the second place opened nothing. After a redraw, 3 of 3 views were open, and `transaction.shown-records` went from 1 call to 4.

*Fix.* Keep the open state for a place: the person and an id of the place, such as the message id, "contact" or the intent id. A redraw then opens only what the person opened. Remove the backlog row. Add a test with two places of one person.

*Status:* Fixed (432c0a78). The backlog row is removed (70ff545d). Proof: with the open state kept for the person again, the test with two places fails.

### R9 — minor — a closed view goes on asking exchanges about the person

*Where:* [published_part.ts:92](../../../../crates/roym_web/ui/src/reputation/published_part.ts#L92).

*Problem.* `loadAll` reads up to 4 exchanges, one after another. It never checks if the view is still open. Each exchange that is read learns whom the reader looks up. The view says so itself.

*Failure case.* The reader opens the view, reads the note about the exchanges, and closes the view at once. The Hub still sends the DID of that person to the other exchanges. A temporary test showed it: the view was closed during the first of three reads, and all three exchanges were asked.

*Fix.* Before each exchange, and before `askGroup`, stop when the column has left the page. A view that a redraw made reads the rest by itself. Add a test.

*Status:* Fixed (432c0a78, bb2afca6). A view is drawn only in a column that is on the page. The Hub waits one task before it looks, because a redraw adds its content a moment after it builds it. Proof: without the check, the test where the person leaves fails; without the wait, the test with a redraw fails.

### R10 — minor — the form "Show my record" does not say clearly which deal is shown, and handles a failed read badly

*Where:* [show_form.ts:67](../../../../crates/roym_web/ui/src/reputation/show_form.ts#L67), [show_form.ts:75](../../../../crates/roym_web/ui/src/reputation/show_form.ts#L75), [show_form.ts:97](../../../../crates/roym_web/ui/src/reputation/show_form.ts#L97).

*Problem.*

1. A deal is named only by the short DID of the other party and the day. The name of a saved contact is not used. The form warns that the reader will see who the deal was with, but the sender cannot tell who that is.
2. The error of a failed list stays on the screen after a later read works.
3. When the numbers cannot be read, the form has no retry for them.
4. **Older deals** counts from the start of the list. When a new deal forms while the form is open, one deal is listed twice.

*Failure case.* Bob did two jobs on one day, for Chitra and for Dev. Both are his contacts. The form shows two lines that differ only in some letters of a DID. He chooses the wrong one, and Alice learns of a deal that he did not want to show. Deleting the message does not take it back.

A temporary test showed points 2, 3 and 4.

*Fix.* Use the contact's name with the short DID after it, in the form and on the sender's own card. Clear the error when a read starts. Add a retry beside the refused numbers. Skip a deal that is already listed. Add tests.

*Status:* Fixed (8ea36a83). All four points. Proof: each of the four tests fails when its fix is taken out.

### After the fixes of rounds 1 and 2

The fix session is Claude Sonnet 5.6. It did not review its own fixes. **0 open.** Run on the fixed branch: 2307 tests of `roym_web`, `roym_transaction` and `roym_core` (1 ignored measurement skipped; parity 361 and 362 ran), the two-node test `roym_shown_records_e2e`, 1666 Hub tests in 147 files, demo stories 20, 96 and 97 once, clippy with `-D warnings` for the three crates, the format check, and the checks for file lengths, duplication, change docs and outbound calls. The full `mise run verify` was not run.

## Code review round 3 — Claude Opus 5.6 (Claude Code), 2026-12-31

Reviewed at `88513424`, part 1 of the slice. This round checks the fixes of R1 to R10 (`ad63ba7b`, `8ea36a83`, `432c0a78`, `70ff545d`) and looks for new problems in them. Line numbers are at `88513424`. Part 2 is not built.

**New in this round: 0 blockers, 0 major, 2 minor (R11, R12).** R9 goes back to Open. **3 open, all minor.**

### The fixes of rounds 1 and 2

| Finding | Result | Note |
| --- | --- | --- |
| R1 | Confirmed | The three cases of the decision are in [partner.rs](../../../../crates/roym_transaction/src/app/show_ops/partner.rs), and each has a test. A contact at their own address, a stranger and an unchecked card are taken. The refusal comes before anything is kept. The advice in the refused card is right: saving a contact again replaces the address. The two texts that said too much are corrected. R11 is about the order of the messages. |
| R2 | Confirmed | All four cases have a test. A failed question cannot start a loop, because only the button clears `groupFailed`. |
| R3 | Confirmed | |
| R4 | Confirmed | |
| R5 | Confirmed | |
| R6 | Confirmed | The tests go through the real screens and check which exchanges were read. |
| R7 | Confirmed | |
| R8 | Confirmed | Each place has its own key. A chat draws one deal panel for each deal, so the key of the deal panel is used once. |
| R9 | **Open again** | One case is left. See below. |
| R10 | Confirmed | |

### R9, the case that is left

*Where:* [published_part.ts:213](../../../../crates/roym_web/ui/src/reputation/published_part.ts#L213), [view_slot.ts:37](../../../../crates/roym_web/ui/src/reputation/view_slot.ts#L37).

The stop works only for a column that was on the page once (`seen`). The person presses the button and leaves the screen while the code of the view still loads. The view is then drawn in a removed element. It was never on the page, so `left()` stays false and all exchanges are asked. A temporary test showed it: 3 of 3 exchanges were asked. The time for this is short, so it is rare.

*Fix.* In `load`, draw the view only when `host.isConnected`. Add a test.

### What else was checked and found correct

- **Order of the checks.** The new check runs after the signature and chat checks and before the card row changes. It runs only for an incoming card.
- **A failed read of the contacts.** The sync stops with an error and tries again later. No card is taken without the check.
- **Cost on the node.** One chat holds at most 2 000 cards, so the read of the chat's cards has a limit.
- **Docs.** The plan, the Deviations and the known limits of the RP doc, the backlog and the living docs say the same three cases.
- **Several views of one person.** Two open places share one read of each exchange, and closing one does not break the other.

### Tests and CI

- **CI on `88513424` passed in full**: lints, Tests 1 to 6, Playwright and the CLA check. This is the first full green run of part 1.
- Run here: `syneroym-roym-transaction` and `syneroym-roym-core`, 1647 passed. Hub tests, 1666 passed in 147 files. The Hub count is the one in `status.md`.
- Temporary tests proved R9, R11 and R12. They were deleted. No code changed.
- Not run here: `method_contract`, parity, the two-node tests and the demo stories. CI ran them.

### R11 — minor — a card that comes before the quote is not compared with it

*Where:* [partner.rs:64](../../../../crates/roym_transaction/src/app/show_ops/partner.rs#L64), [signer_line.ts:9](../../../../crates/roym_web/ui/src/reputation/signer_line.ts#L9), [change.md, known limits](../../changes/roym-reputation/change.md).

*Problem.* The third case of the decision looks only at enquiries and quotes that are already in the chat. Nothing looks again when a quote comes later. The code does what the decision says, but the sender chooses the order.

*Failure case.* This is the case of R1. Bob, a stranger, first sends the card that D signed, and then his quote. The card is taken and stays. The same card after the quote is refused. A temporary test showed both. The Hub now holds a quote of Bob and a card of D in one chat, and it says only that it "cannot check" the sender. The known limit names only "a stranger with no enquiry or quote in the chat".

It is minor, because the card and the view name the signer and warn.

*Fix.* Let the Hub compare when it draws. The thread already has all cards. When a checked enquiry or quote from the other side has another signer, put a clear line in the place of "cannot check": another person signed this card than the one who sent the enquiry or quote. Say it on the card and in the view. No change on the node is needed. Add a test with the card before the quote, and add the order to the known limit.

*Status:* Fixed (e1660ff5, 55518966). The card and the view warn when a checked enquiry or quote from the other side has another signer. The order is in the known limit. Proof: with no comparison 2 tests fail, with no line in the view 2 fail, and counting an outgoing or an unchecked quote fails 1 test each.

### R12 — minor — each shown card reads the whole contact list on each redraw

*Where:* [signer_line.ts:15](../../../../crates/roym_web/ui/src/reputation/signer_line.ts#L15), [shown_deal.ts:33](../../../../crates/roym_web/ui/src/cards/templates/shown_deal.ts#L33), [names.ts:10](../../../../crates/roym_web/ui/src/contacts/names.ts#L10).

*Problem.* The fix of R1 and R10 reads `contacts.list` once for each shown card, each time the chat is drawn. The answer is the whole list, with no limit.

*Failure case.* A peer sends many standing cards. The chat draws up to 200 messages, so each new message causes up to 200 reads of all contacts. A temporary test with 40 cards showed 40 calls for one draw and 80 after the second.

*Fix.* Share one read for all cards that are drawn together. For example, `namesByDid` keeps the running promise and drops it when it ends. A later draw then reads again, so a new name still shows. Add a test that counts the calls.

*Status:* Fixed (c88ec781). Cards that are drawn together share one read. Proof: with a read for each card 1 test fails, and with the read kept for good 1 test fails.

### After the fixes of round 3

The fix session is Claude Sonnet 5.6. It did not review its own fixes. **0 open.** No Rust code changed. Run on the fixed branch: 1674 Hub tests in 147 files, the Hub build, demo stories 20, 96 and 97 once, and the checks for file lengths, duplication and change docs. The full `mise run verify` was not run.

## Code review round 4 — Claude Opus 5.6 (Claude Code), 2026-12-31

Reviewed at `c88ec781`, part 1 of the slice. This round checks the fixes of R9, R11 and R12 (`bb2afca6`, `e1660ff5`, `55518966`, `c88ec781`) and looks for new problems in them. Line numbers are at `c88ec781`. `d51a61cd` closed the round in the docs and has no code. Part 2 is not built.

**New in this round: 0 blockers, 0 major, 1 minor (R13). R9, R11 and R12 are confirmed. 1 open.**

### The fixes of round 3

| Finding | Result | Note |
|---|---|---|
| R9 | Confirmed | A person who leaves while the view loads causes no question to an exchange. The new check for this breaks the Matches screen: see R13. |
| R11 | Confirmed | The card and the view warn, whichever came first. An outgoing quote and a quote that is not checked do not count. |
| R12 | Confirmed | Cards that are drawn together share one read. The next draw reads again. |

### What else was checked and found correct

- **The tests prove the fixes.** Each fix was removed in a copy of the Hub. Without the page check 1 test fails, without the wait 1, without the shared read 1, and without the comparison 2.
- **Other places with a view.** In the chat, the offering page, "Agree as listed", bids, contacts, search results and the deal panel, nothing waits for the node between the view and the page. Only Matches does.
- **Docs.** The known limits, the backlog, the experience spec, the requirements, the architecture and the developer guide say the same about the order of the messages.

### Tests and CI

- Run here at `c88ec781`: Hub tests, 1674 passed in 147 files, and the type check. The checks for file lengths, duplication, module layout, lint suppressions, Roym dependencies and change docs pass.
- **CI has not finished on these fixes.** The last full green run is on `46a35afb`, before them. The fixes were pushed during this round.
- A temporary test proved R13. It ran in copies outside the repository, before and after the fix. No code changed.
- Not run here: Rust tests (no Rust code changed) and the demo stories.

### R13 — minor — an open view is blank after Matches is drawn again

*Where:* [view_slot.ts:48](../../../../crates/roym_web/ui/src/reputation/view_slot.ts#L48), [screen.ts:382](../../../../crates/roym_web/ui/src/matches/screen.ts#L382).

*Problem.* The fix of R9 waits one task and then draws the view only when its place is on the page. The comment says that a redraw puts its content on the page before the next task. That is not true for Matches. `appendPage` builds the card of the first match and then asks the node (`intent.get`) for the next one. The list goes on the page only after the last answer. The check has then already said no, and nothing draws the view later.

*Failure case.* A person has two or more matches for their offerings and opens "What is known about this person" on the first. A new match arrives, or the person goes to another tab and comes back. The view is now empty, but the Hub still counts it as open. The first press on the button shows nothing, because it closes the view. The second press opens it. A temporary test showed this with 2 and 5 matches. With 1 match the view opens again. Before `bb2afca6` it opened again with 1, 2 and 5.

It is minor, because nothing wrong is shown and a second press helps.

*Fix.* In `appendPage`, first read `own` for all items and mark the hidden ones as seen, and then build the cards. No call to the node is then left between a card and the page. This was tried in a copy: the temporary test and the 21 tests of Matches pass. Add a test with two matches that draws the screen twice, with a node that answers after some milliseconds. A node that answers at once does not show the problem. Say in the comment of `nextTask` that a screen must not wait for the node after it has built a view.

*Status:* Fixed (5b522e75). Matches asks the node everything before it builds the first card, also the mark for hidden matches. The comment of `nextTask` says the rule for screens. Proof: with the old order the new test with a redraw fails, and marking the hidden matches after the cards fails it too.

### After the fix of round 4

The fix session is Claude Sonnet 5.6. It did not review its own fix. **0 open.** No Rust code changed. Run on the fixed branch: 1675 Hub tests in 148 files, the Hub build, demo stories 94 and 95 once, and the checks for file lengths, duplication and change docs. The full `mise run verify` was not run.

## Code review round 5 — Claude Opus 5.6 (Claude Code), 2026-12-31

Reviewed at `5b522e75`, part 1 of the slice. This round checks the fix of R13 and the merge of `main` (`8ced8311`), and looks for new problems in them. Part 2 is not built.

**New in this round: 0 blockers, 0 major, 0 minor. R13 is confirmed. 0 open.**

### The fix of round 4

| Finding | Result | Note |
|---|---|---|
| R13 | Confirmed | Matches reads every own intent and marks the hidden matches as seen before it builds the first card. The temporary test of round 4 now passes with 1, 2 and 5 matches. |

### What else was checked and found correct

- **The new test proves both parts of the fix.** With the old order it fails. With only the mark for hidden matches moved back after the cards it fails too.
- **Nothing else changed in Matches.** The order of the cards, the hidden matches, the next page and "Show more" work as before. The hidden matches are now marked as seen a moment before the cards show, not after.
- **The merge of `main`** brought [PR #477](https://github.com/syneroym/syneroym/pull/477). It is the same as the automatic merge, with no change by hand. The comparison of R11 also works with its new card read: when a read fails, the chat keeps the cards of the last good read. The code of that PR was not reviewed here.

### Tests and CI

- Run here at `5b522e75`: Hub tests, 1681 passed in 148 files (6 of them came with the merge), and the type check. The checks for file lengths, duplication and change docs pass.
- **CI has not finished on this code.** The run on `8ced8311` had passed the lints when this was written, and its tests were still running. `5b522e75` was not pushed yet.
- Temporary tests ran in copies outside the repository. No code changed.
- Not run here: Rust tests and the demo stories.

## Code review round 6 — Claude Opus 5.6 (Claude Code), 2027-01-01

Reviewed at `16eca2e5`: part 2 of the slice, `b551e7cd..16eca2e5` (steps S13 to S19). Part 1 was reviewed in rounds 1 to 5 and has nothing open.

**New in this round: 0 blockers, 2 major, 3 minor (R14 to R18). 5 open.**

### R14 — major — the burst test fails in CI, and it proves little when it passes

*Where:* [exchange_forward.rs:137](../../../../crates/roym_web/tests/dual_build_parity/exchange_forward.rs#L137).

*Problem.* The job "Test 1/6" of [the CI run on `16eca2e5`](https://github.com/syneroym/syneroym/actions/runs/53064050807) failed three times out of three in `a_burst_of_searches_and_reads_waits_for_a_slow_friend_in_at_most_two_batches`, with "an evidence read was passed on". It is the only failed test. So the pull request cannot merge.

*Cause.* It is in the test, not in the product code. One caller may ask friends 10 times a minute for each kind of read. The 20 callers of the burst keep the same name and call again every 50 ms, also when another call has the one start of the 2 seconds. Measured in a copy: every caller had made 12 calls after 0.7 to 1.7 seconds. After that each answer is `rate-limited`, and nothing is passed on until the next minute of the clock. So a whole run passed on only 2 calls, often both of one kind. The longer burst of 20 seconds does not help.

It is not only slow in CI. On a Mac the same test failed in 6 of 8 runs, in both directions ("an evidence read" or "a search"). One run that passed was timed: it ended just after a new minute began.

With 2 calls in all, "at most 2 calls waited at once" can never fail. So exit criterion 7 is not proved.

*Fix.* Three parts:

1. Give the callers new names during the burst, so that the limit of one caller does not stop it.
2. Do not leave it to chance which kind gets a start. New names alone are not enough: in 5 runs in a copy, 4 passed, and one passed on 11 searches and no evidence read.
3. Keep a proof that both kinds **share** the start. When all callers make the same kind of call at the same time, the burst also passes with one start for each kind, which could let 4 calls wait. A unit test with no clock race is best: a search takes the start of a step, and an evidence read in the same step gets `rate-limited` for each friend, and the other way round. No test does this today.

Run the burst at least five times, also away from a change of the minute.

*Status:* Fixed (39168a52). The callers of the burst have new names in each step of the permit, and all make one kind of call for two steps. A unit test proves that a search and an evidence read share one start (`a_search_and_an_evidence_read_share_the_one_start_of_a_step`). Proof: with a permit that always succeeds, the burst fails (4 calls waited) and the unit test fails. The burst passed 8 times in a row on a Mac.

### R15 — major — a failed **Read there** hides the records that the friend's part already gave

*Where:* [friend_boxes.ts:152](../../../../crates/roym_web/ui/src/reputation/friend_boxes.ts#L152) (`friendBoxEl`), [friend_boxes.ts:67](../../../../crates/roym_web/ui/src/reputation/friend_boxes.ts#L67) (`boxRead`).

*Problem.* **Read there** opens the direct list at once, and an open list replaces the part. While the read runs, the box shows only "reading". When the read fails, the box shows only the error and **Retry**, and the checked records and opinions of the part are gone. `boxRead` still counts them as shown, so the next exchange that holds the same record says "This is already shown above". Nothing is shown above.

*Failure case.* The part of a friend was cut and has one record. A second exchange lists the same record. The person presses **Read there**, and the friend cannot be reached. A temporary test counted the record cards on the page: 1 before, 0 after. The line "This is already shown above" stays under the second exchange. Until the view is opened again with a new read, the person sees this record nowhere.

*Fix.* Show the direct list only after it has given something (`loaded`). Until then keep the part, and add `statusPart(list)` below it when the list is open. This was tried in a copy: the temporary test and the 428 tests of `src/reputation` pass. Add a test with a failed direct read.

*Status:* Fixed (2898f83d). The part stays until the direct read has given something, with the state of the read below it. Proof: with the old box code the new test with a failed direct read fails.

### R16 — minor — a friend that was read only with **Read there** has no line about the closed group

*Where:* [friend_boxes.ts:147](../../../../crates/roym_web/ui/src/reputation/friend_boxes.ts#L147).

*Problem.* The box says "These records were not checked for a closed group" only when the part is `ok`. After a friend did not answer, **Read there** can bring its records. The box then shows them without the line. The RP doc and the pull request say that the box keeps the line. A temporary test showed this.

*Fix.* Show the line when the part is `ok` or the direct list has given something. Tried in the same copy. Add the check to the test "are read directly after no answer".

*Status:* Fixed (2898f83d). The line shows when the part is `ok` or the direct read has given something. Proof: with the line for an `ok` part only, the test "are read directly after no answer" fails.

### R17 — minor — the view does not say that friend exchanges learn who is looked up

*Where:* `view-lookup-note` in [en.ftl:345](../../../../crates/roym_web/ui/src/i18n/reputation/en.ftl#L345) and `hi.ftl`; the RP doc, line 132.

*Problem.* The RP doc says: "A friend exchange learns the subject too, and sees the asking exchange as the caller. The view says so." The view says only: "Each exchange read here can see that you looked up this person." Since part 2, opening the view also sends the person's DID to up to 4 friends of each exchange, and the note says nothing about them. For a person who asks through their own exchange, the friend can guess who asks. The comment of `readThere` is also wrong: the friend knows already who is looked up. With a direct read it learns who is asking.

*Fix.* Add one sentence to the note, in both languages, for example: "Their friend exchanges can see that somebody looked up this person." Correct the comment. Make the spec say the same.

*Status:* Fixed (36b5a6cf). One more sentence in the note, in both languages. The comment of `readThere` is corrected. The RP doc, the experience spec and the architecture doc say the same. No test: it is text, and the test of the note compares it by its key.

### R18 — minor — four rules of the forwarded read have no failing test

*Where:* [part.rs](../../../../crates/roym_exchange/src/app/evidence/tests/part.rs), [parts.rs](../../../../crates/roym_exchange/src/app/reputation_client/read/tests/parts.rs).

*Problem.* The pull request says that each rule was broken by hand and a test failed each time. I broke 13 rules in a copy, one at a time, and ran the 184 tests of evidence, forwarding and reading. Nine made a test fail. These four did not:

| Rule that was broken | Why it matters |
|---|---|
| The newest record goes into the part before the opinions | Exit criterion 6 and T16. `large_opinions_do_not_push_out_the_newest_record_and_keep_their_label` passes also when the opinions go first, so its opinions do not take the room of the record. It also checks no label. |
| `memberships_left_out` of a part reaches the reader | Without it, a publisher whose membership was left out to save space is shown as a person with no credential. |
| `truncated` is set when the membership data of an author was too large to be given at all | The box then does not offer **Read there**. |
| A part with more than 50 records or 50 opinions is refused by the reader | The RP doc names this rule. |

*Fix.* Add one check for each. For the first, use opinions that fill their half of the part, and a newest record that does not fit beside them. First see the test fail with the order changed.

*Status:* Fixed (745a8872). One check for each rule. For the first, a small opinion stands beside the large ones, so that opinions that go in first push out the record; the test also checks the label. Proof: each of the four rules was broken alone, and each time one test failed.

### What else was checked and found correct

- **The move of the forwarding code (S13) changes nothing for search.** The function bodies are the same, and the tests of search did not change. The generic call reads the frame once.
- **The conditions for asking friends, the limits and the shared start** follow D-G4-11 and D-G4-13. The counters for evidence and for searches are apart.
- **The three sizes, the smaller item and the order of the cuts** follow D-G4-12. A friend that did not answer has no totals.
- **The reader checks each part against its own source,** with its own membership data, and all parts share one budget. Breaking each of these makes a test fail.
- **One try for each question,** with 2 400 ms when friends are asked, also in the two other methods.
- **The Hub** gives no box to an exchange that is read directly, adds no totals, asks no friend directly before the person presses the button, and stops when the view has left the page.
- **Docs:** every `RP-*` row names a test and has a row in the matrix, and each test name given in the RP doc exists. The design note is rewritten.

### Tests and CI

- Run here at `16eca2e5`: Hub tests, 1692 passed in 149 files, and the type check; the checks for file lengths, duplication (6.17%), module layout, lint suppressions and change docs.
- CI on `16eca2e5`: all jobs pass but "Test 1/6" (R14). **Story 96 took 10.1 of its 15 minutes in CI.** The pull request and the status row say that this time is not known.
- Temporary tests and changes ran in copies outside the repository. No code changed.
- Not run here: the full suite, the demo stories and the two-node tests. CI ran them.

## Code review round 7 — Claude Opus 5.6 (Claude Code), 2027-01-01

Reviewed at `0ff799bb`: the fixes of R14 to R18, `2965dc4a..0ff799bb`. The fixes change no Rust product code. They change Rust tests, one Hub file, one text in two languages, and docs.

**R14 to R18 are fixed. No new finding. 0 open.**

| Finding | How it was checked |
|---|---|
| R14 | The burst test passed 15 times out of 15 in a copy, started at each of the 8 seconds of its cycle, and also across a change of the minute. Each run passed on 3 or 4 calls, with both kinds among them. With a permit that always succeeds, the new unit test `a_search_and_an_evidence_read_share_the_one_start_of_a_step` fails. |
| R15 | The temporary test of round 6 passes on the new code. With the old `friend_boxes.ts`, the new test "keep the records of a part when the direct read fails" fails. |
| R16 | The temporary test of round 6 passes. With the old file, "are read directly after no answer" fails. |
| R17 | The note has the new sentence in English and Hindi. The comment of `readThere`, the RP doc, the experience spec and the architecture doc agree with it. |
| R18 | Each of the four rules was broken again in a copy. Each time exactly one test failed, and it was the test for that rule. |

### Tests and CI

- Run here at `0ff799bb`: Hub tests, 1693 passed in 149 files, and the type check; the checks for file lengths, duplication, lint suppressions and change docs. In a copy: the 189 tests of evidence, forwarding and reading.
- CI on `0ff799bb`: lints and checks passed. The six test jobs and the Playwright job had not started when this was written. **They must pass before the merge.**
- Not run here: the full suite, the demo stories and the two-node tests.
- The pull request text still says that R15 to R18 are open.
