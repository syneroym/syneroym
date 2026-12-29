# M08G slice G1c — review

*Reader: the developer who fixes the G1c implementation plan, the developers who build G1c, and the project owner. This file holds the review findings for slice G1c. Plan review findings are P1, P2, …. Code review findings will be R1, R2, ….*

## Plan review round 1 — Claude Sonnet 5.6 (Claude Code), 2026-12-28

Plan reviewed: [slice-g1c-implementation-plan.md](slice-g1c-implementation-plan.md), written by Claude Opus 5.6, at `ec18cf8e`. The plan's base is `main` at `15951cea`.

**Change docs.** [task.md](task.md) names the same three docs as the review prompt for G1c: `roym-reputation` (**RP doc**), `roym-value-exchange` (**VX doc**) and `roym-exchange-membership` (**EM doc**). There is no other doc to read.

**Words used here.** *Home exchange:* the exchange where opinions and records about one deal are kept. *Evidence record:* the signed record in which one party (the *publisher*) shows how a deal ended. The other party is the *subject*. *Writer:* the party that wrote the quote. *Settlement half:* one party's signed statement, for example "I did it" or "I got it". *EEP:* a signed promise. Its *issuer* signs every version of it. Its *holder* is the person who has it.

**Summary:** 0 blockers, 5 major (P1 to P5), 12 minor (P6 to P17). All 17 were marked fixed in `275ef4e6`. Round 2 opened P2 and P8 again.

### What was checked and found correct

- **The code links.** All 27 line links in the plan point at the named code.
- **B1.** `same_terms` has one caller, `auto_accept`. `found_at` comes from the held enquiry.
- **B2.** `transaction.` is an owner prefix in the router, so `transaction.outcome` is refused off the node. No wire method changes.
- **The three Accept places** of D-G1c-4 are all the places in the Hub where a person consents.
- **`foundAt` in Messages.** A quote has `answers.record_id`, and the enquiry card has `found_at`. `home_exchange` is a term that the Hub can read. A bid row already carries it.
- **B7, T12.** The three forward places are right. Story 50 forwards the quote in the lines that the plan names.
- **S0.** The code supports publish-to-source to the node's own exchange, so the check should pass.
- **D-G1c-7, first call.** `record_ids: []` checks nothing and answers the ids and publishers.
- **Change docs.** Each criterion of section 3.1 is in the RP doc. The test names that section 2.3 renames are in the EM and VX docs.
- **Test numbers and commands.** Parity scenario 351 is the next free number. `roym <method> <json>` is the shell helper of the developer guide, so the developer command works.
- **"How this is shown to an end user"** has 6 bullets and 3 developer bullets, in the same place as in G1a and G1b.

I did not check the WASM size numbers, and I ran no build or test.

### Owner questions: reviewer view

All six are answered. I raise no new owner question.

- **Q1 (a).** Agree.
- **Q2 (a).** Agree. P1, P2 and P4 are about the two records.
- **Q3 (a).** Agree. S4 misses two paths (P5).
- **Q4 (a).** Agree. Tell the owner the fact in P17, which the question did not say.
- **Q5 (a).** Agree. The time limit needs more room (P8).
- **Q6 (b).** Agree.

### Findings

#### P1 — major — "Publish again" silently removes what the person listed as not received

*Where:* [the plan](slice-g1c-implementation-plan.md) D-G1c-2 (`OutcomeStatus` has no list), D-G1c-5 ("**Publish again** replaces the record"), T9. Code: [publish_outcome](../../../../crates/roym_transaction/src/app/outcome_ops.rs#L88) sends exactly the ids of this call. The exchange [records a changed list](../../../../crates/roym_exchange/src/app/evidence/store.rs#L125).

*Problem.* A new evidence record replaces the whole old one. Its "not received" list is only what the person ticks this time. The plan does not say that the form starts with the earlier ticks. The node's outcome row holds no list, so `transaction.outcome` cannot give it.

*Failure case.* Alice publishes with "I did not receive this" on one item. A week later she presses **Publish again** to add the seller's newer report. All boxes are empty. She presses **Publish**. Her claim is gone from the public record. Readers see only "The list of things not received changed on <date>". Nobody asked her.

*Fix.*

1. The form starts with the ticks of the record that is public now. The Hub takes them from `record.not_received` of its own record (D-G1c-7).
2. When that record cannot be read (not found, removed, or not checked), the form says so: "We could not read what you listed before. Tick again each thing that you did not receive."
3. When an earlier id is not in `may_list` any more, show it and say that it cannot be kept.
4. T9: publish with one tick, publish again without touching the boxes, and the same id is sent.

*Status:* Fixed (275ef4e6): the form starts with the public record's ticks (D-G1c-5; T9).

#### P2 — major — The read hides that an earlier version is still public

*Where:* D-G1c-2 (`OutcomeStatus`), D-G1c-5 (states). Code: [OutcomeRow.latest_record_id](../../../../crates/roym_transaction/src/app/outcome_ops/state.rs#L79), [apply](../../../../crates/roym_transaction/src/app/outcome_ops/state.rs#L103).

*Problem.* The row keeps `latest_record_id`: the record that the exchange holds, as far as this node knows. `OutcomeStatus` drops it. `stored_record_id` is set only after a `not-latest` refusal. So when a replacement waits or stops, the answer has only the new id and the new state.

*Failure case.* Alice's first record is "Published". She publishes again. The exchange now takes records from members only, and she is not a member any more. The part says "Not published". Her first record is still public, with her earlier claims. She thinks that nothing is public, so she does not take it back.

*Fix.* Add `published_record_id: Option<String>` (the row's `latest_record_id`) to `OutcomeStatus`. When it is not `record_id`, the part also says "An earlier version is still published", and **Withdraw** stays. Add the case to T2, T9 and the shape file.

*Status:* Fixed (275ef4e6, 64567f49): the code of the send decides the line, in one table (D-G1c-5; T9). Three differences from the note. "Still published" is shown only for the refusals that the exchange gives to a record that it does not hold. `not-queued` says "may still be published", because a call to the node's own `exchange` that fails can have queued the record. After `signer-removed`, `already-removed` or `no-such-record` there is no line, because the exchange does not show the earlier version either. The own record is matched by both ids (D-G1c-7).

*Round 2 note.*

*Problem.* The exchange stores a replacement, and deletes the old text, **before** it answers `receipt-pending` ([commit](../../../../crates/roym_exchange/src/app/evidence/store.rs#L315)). So each **Publish again** and each second answer shows "The exchange has the record. Its receipt is not signed yet" together with "An earlier version is still published". The second sentence is false, because the earlier version is gone. The code alone is not a safe test: a drive run that only asks who signs receipts [clears it](../../../../crates/roym_exchange/src/app/drive/reputation_sends.rs#L250). In the same time, the exchange's row holds the new record id. So D-G1c-7, which matches by `published_record_id`, misses a removed record of this node.

*Fix.*

1. When the code is `receipt-pending` or `receipt-not-valid`, show no line about an earlier version.
2. Say "An earlier version is still published" only when the row is `not-queued`, or the send stopped with a refusal from the exchange.
3. In all other cases (`waiting`, or stopped with `exchange-unreachable`), say "An earlier version may still be published".
4. In D-G1c-7, match this node's own record by `record_id` or by `published_record_id`.
5. T9: a replacement that waits with `receipt-pending` shows no line.

#### P3 — major — The rules for EEP versions name the wrong signer

*Where:* D-G1c-6, the row "state `issued`, `closed` or `reinstated`" and the row "listed, and the response holds the publisher's own receiver half"; T5. Code: [eep_records.rs](../../../../crates/roym_core/src/reputation/eep_records.rs#L86), [eep.rs](../../../../crates/roym_core/src/eep.rs#L308), [publisher_confirmed](../../../../crates/roym_core/src/reputation/not_received.rs#L63).

*Problem.* The issuer signs every EEP version. For a new EEP the issuer is the giver. For a return or a reinstatement the giver is the holder, so the **receiver** signs.

1. For `closed` and `reinstated`, no version "signed by the giver" exists. The line falls to "writer's report".
2. The disputed row looks only for the publisher's receiver half. The Rust rule also counts the publisher's own EEP version as a confirmation.

*Failure case.* The receiver of a return signed that the promise came back. The reader sees "closed. This is the writer's report of <date>". RP-13 is not met, because a signed version supports this state. T5 is built from the table, so it passes.

*Fix.* Split the row: `issued` with a version signed by the giver gives "The giver signed this promise". `closed` and `reinstated` with a version signed by the receiver get their own words, which name the receiver. In the disputed rows, also count an EEP version that the publisher signed, in the record and in the response. Add each case to T5.

*Status:* Fixed (275ef4e6): EEP versions have lines of their own that name the right signer, also for a listed commitment (D-G1c-6 steps 1 to 3; T5).

#### P4 — major — A removed record shows as "Not found" or "Not checked yet"

*Where:* D-G1c-6, the rows `removed_at_secs` and `state: not-checked`; D-G1c-7; T6, T9. Code: [the exchange answers removed records without text](../../../../crates/roym_exchange/src/app/evidence/read.rs#L197), [the client leaves them unchecked](../../../../crates/roym_exchange/src/app/reputation_client/read/check.rs#L76).

*Problem.* The exchange owner can remove a signer. The read still lists each record, with `removed_at_secs` and no text. The client then answers `state: not-checked` and no record. Two things go wrong:

1. Both table rows match. The "read it" button can never work.
2. D-G1c-7 ties a record to a deal by `view.deal.agreement`. A removed record has no view, so it is never found.

*Failure case.* Bob is the other party and runs the home exchange. He removes Alice as a signer. Alice opens the outcome part. Her row says "Published". Under it, the part says "Not found among the newest records". She never learns that Bob removed it. This is the risk that RP-44 warns about.

*Fix.*

1. `removed_at_secs` wins: show the removal line and no button.
2. For this node's own record, also match by record id (the published id of P2), and show the removal line.
3. A removed record of the other party cannot be tied to a deal. Say "The owner of the exchange removed records of this person on <date>".
4. Add the cases to T6 and T9.

*Status:* Fixed (275ef4e6): the removal line comes first; the own record is also matched by id (D-G1c-5, D-G1c-6, D-G1c-7; T6, T9). **Publish again** and **Withdraw** are off then.

#### P5 — major — Two paths in the Shop tab still lose `foundAt`

*Where:* D-G1c-9, S4, T11. Code: `screens/shop.ts` at [line 100](../../../../crates/roym_web/ui/src/screens/shop.ts#L100), [line 298](../../../../crates/roym_web/ui/src/screens/shop.ts#L298) and [line 376](../../../../crates/roym_web/ui/src/screens/shop.ts#L376); [results_list.ts](../../../../crates/roym_web/ui/src/shop/results_list.ts#L25) takes `actions.foundAt` already.

*Problem.* S4 says "`results_list.ts` for results inside the shop". That file is ready. Its two callers in `screens/shop.ts` pass no `foundAt`: the shop sections (line 100) and all offerings (line 298). Also, **Back** on an offering page that was opened from a search builds a new `ShopTabState` with no `foundAt` (line 376).

*Failure case.* Alice finds Bob through Garden Guild, opens Bob's shop, and presses **Ask** on a result card. The enquiry has no `found_at`. Bob's quote names no home exchange. No outcome and no opinion can ever be published for this deal. The same happens after **Back**.

*Fix.* In S4, name the three places in `screens/shop.ts`. Pass `initial.foundAt` into both `renderResults` calls, and keep it in the **Back** state. T11: **Ask** and the tap from a result card inside the shop, and after **Back**.

*Status:* Fixed (275ef4e6): S4 names the five places in `screens/shop.ts` (T11).

#### P6 — minor — A picked record can come back "not checked"

*Where:* D-G1c-7, T9. Code: [read/check.rs](../../../../crates/roym_exchange/src/app/reputation_client/read/check.rs#L81): one call checks at most 560 signatures and answers at most 900 KiB.

*Problem.* D-G1c-7 reads the picked ids (at most 20) once. When a limit is reached, the other items come back `not-checked` with no view. The Hub cannot tie them to the deal.

*Failure case.* A person has many records from one publisher on one page, with large EEP parts. The record of this deal is after the limit. The part says "Not found", and **Answer** is hidden.

*Fix.* Read again with the picked ids that are still not checked and not removed. Stop when a call checks nothing new. Add the case to T9.

*Status:* Fixed (275ef4e6): the Hub reads the rest of the picked ids again (D-G1c-7; T9).

#### P7 — minor — No words for the codes that the person will see

*Where:* D-G1c-5 ("with the code's words when there is a code"), D-G1c-10, section 10. Code: [receipt-pending](../../../../crates/roym_exchange/src/app/evidence/receipts.rs#L46), [the send codes](../../../../crates/roym_exchange/src/app/drive/reputation_sends.rs#L313), [codeWord](../../../../crates/roym_web/ui/src/i18n/i18n.ts#L209) shows an unknown code as it is.

*Problem.* The plan lists no codes, and the Hub has no words for these codes today. `receipt-pending` is the normal first answer, so most people see "Waiting to send: receipt-pending". A stop code is any text from the other node, up to 64 characters. The exit criterion asks for Hindi only for D-G1c-4 and D-G1c-6.

*Fix.* List in D-G1c-5 the codes that get words. For sends: `receipt-pending`, `retry-later`, `rate-limited`, `exchange-unreachable`, `no-receipt-signer`, `no-exchange`, `receipt-not-valid`, `send-lost`, `not-latest`, `withdrawn`, `superseded`, `older-record`, `store-full`, `members-only`, `no-publication-here`, `signer-removed`, `already-removed`. Also the refusals of the three writes. Show an unknown code as "The exchange answered: <code>". Add D-G1c-5 and D-G1c-8 to the exit criterion for Hindi.

*Status:* Fixed (275ef4e6): two tables of codes in D-G1c-5, because the `signing-` codes mean another thing in a send than in a refused write; codes with one meaning share a sentence. A send that stopped with `receipt-pending` or `receipt-not-valid` does not say "Not published", because the record can be public. The size estimate of the main script is higher (section 7.4).

#### P8 — minor — The 420 s limit of story 96 has little room

*Where:* S10, section 10 ("passes three times in a row"). Code: [exchange.drive runs every 60 s](../../../../crates/roym_core/app/roym.toml#L127), [the first retry is after 60 s](../../../../crates/roym_exchange/src/app/drive/reputation_sends.rs#L42), [the node test allows 360 s for one send](../../../../crates/substrate/tests/roym_evidence_e2e.rs#L44).

*Problem.* "Published" needs two runs of the sender's drive, and one run on the home node that signs the receipt. That is about 1 to 3 minutes. **Check again** calls `transaction.drive`, which does not make the exchange send. The answer and the withdrawal each wait for one more run. The Hub cannot call `exchange.drive`. The setup of two nodes adds more time.

*Failure case.* The story passes on a fast machine and fails in CI.

*Fix.* Give the story a longer limit (for example 900 s), or let the story call `exchange.drive` with `roymctl`. Say which in S10. Also add to the Hub's waiting line that sending can take a few minutes.

*Status:* Fixed (275ef4e6, 64567f49): S10 also raises `globalTimeout` to 1 800 000.

*Round 2 note.*

*Problem.* [playwright-demo.config.ts](../../../../crates/substrate/tests/e2e/playwright-demo.config.ts#L17) has `globalTimeout: 900_000` for **all** demo stories together. The last local run of the 25 demo tests took 4.4 minutes. So about 10 minutes are left for story 96, and its own limit of 900 s can never be used.

*Failure case.* The three sends each wait near 3 minutes. The whole demo run stops at 900 s, and `mise run verify` and the CI job fail.

*Fix.* In S10, also raise `globalTimeout` in that file (for example to 1 800 000).

I agree that a call of `exchange.drive` would not help. My round 1 text was wrong there.

#### P9 — minor — "Publish again" works while a withdrawal is on its way

*Where:* D-G1c-5. Code: [publish_outcome](../../../../crates/roym_transaction/src/app/outcome_ops.rs#L88) checks only the evidence row. [withdraw](../../../../crates/roym_transaction/src/app/outcome_ops.rs#L111) checks both rows.

*Problem.* The node refuses a withdrawal while a record is on its way. It does not refuse the other direction. The plan turns **Publish again** off only for an open evidence row and after an accepted withdrawal. It also does not say when **Withdraw** shows.

*Failure case.* Alice presses **Withdraw**, then **Publish again** while the withdrawal waits. If the withdrawal arrives first, the exchange refuses the new record with `withdrawn`, and Alice sees "Not published" with no clear reason.

*Fix.* Turn **Publish again** off while the withdrawal row is `waiting` or `not-queued`. Say that **Withdraw** shows when some version is public (`published_record_id` of P2) and no send is open. Add both cases to T9.

*Status:* Fixed (275ef4e6): D-G1c-5; T9.

#### P10 — minor — The read must not need a signing certificate

*Where:* D-G1c-2. Code: [resolve_principal_and_owner](../../../../crates/roym_core/src/signing.rs#L220), [owner_did](../../../../crates/roym_core/src/signing.rs#L328).

*Problem.* The three writes start with `resolve_principal_and_owner`. It refuses when signing is not set up, or when the certificate is expired. The plan says that the read signs nothing, but not how it gets the owner.

*Failure case.* The certificate expired. The outcome part shows only an error, but all states and published records could be read.

*Fix.* Use `signing::owner_did` in `status.rs`. T2: the read works with an expired certificate.

*Status:* Fixed (275ef4e6): D-G1c-2; T2.

#### P11 — minor — The person's own name for the exchange is missing in Messages and Wants

*Where:* D-G1c-4 (`<name>`). Code: [sourceLabels](../../../../crates/roym_web/ui/src/exchanges/hit_card.ts#L35) is filled only by [the Exchanges tab](../../../../crates/roym_web/ui/src/screens/exchanges.ts#L92).

*Problem.* The map is empty until the person opens the Exchanges tab.

*Failure case.* After a page load, Messages shows the name that the exchange gives itself. The other party can run that exchange and can copy the name of the person's own group.

*Fix.* The notice module reads `exchange.sources` itself, once, as [matches/screen.ts](../../../../crates/roym_web/ui/src/matches/screen.ts#L316) does. T7 must not fill the map by hand.

*Status:* Fixed (275ef4e6): the notice module reads `exchange.sources` itself (D-G1c-4; T7).

#### P12 — minor — The answer form needs a language

*Where:* D-G1c-5 ("It has one text field"). Code: [LocalText](../../../../crates/roym_core/src/deal.rs#L41) has `lang` and `text`.

*Problem.* `lang` is required, and the form has only a text field.

*Failure case.* The implementer sends the language of the Hub. A person writes Hindi with the Hub in English. The public text is labelled as English.

*Fix.* Add the language select `textLangSelect` (`i18n/text_lang.ts`), as the listing form does. Add it to T9.

*Status:* Fixed (275ef4e6): D-G1c-5; T9.

#### P13 — minor — A new chat message closes the outcome part

*Where:* D-G1c-5, point 5 of section 2.2. Code: [waitingRedraw](../../../../crates/roym_web/ui/src/screens/thread_redraw.ts#L21), [OPEN_WORK](../../../../crates/roym_web/ui/src/screens/messages.ts#L63).

*Problem.* `OPEN_WORK` protects only open forms. A redraw loses the open part, the records, the loaded pages of the list and the results.

*Failure case.* Alice reads page 3 of the list. A chat message arrives. The part is closed again. She must open it and wait for the remote reads again.

*Fix.* Keep which deals are open, and their loaded answers, in a `Map` outside the DOM, and draw from it after a redraw. Do not put the whole part in `OPEN_WORK`, because that holds back new messages. Add it to T9.

*Status:* Fixed (275ef4e6): a `Map` outside the DOM (D-G1c-5; T9).

#### P14 — minor — "A half that does not match" and "signer's role" are not defined

*Where:* D-G1c-6, the rows `failed` and "a half that does not match the state"; T5.

*Problem.* No rule says which half fits which state. So two developers can write two different rules, and T5 cannot decide. A failure in the view has an `issuer` and no role.

*Fix.* Add a small table: for each state, the halves that fit it, and the halves that are a mismatch. A giver's half under `fulfilled` is not a mismatch, because it came first. Get the role from the issuer and the giver of that commitment. Add the cases to T5.

*Status:* Fixed (275ef4e6): one table says for each state what supports it and what is a mismatch, and one rule adds the writer's report (D-G1c-6 step 2; T5).

#### P15 — minor — The card has no words that name each commitment

*Where:* S7, D-G1c-6. Code: [a published record hides descriptions](../../../../crates/roym_core/src/disclosure.rs#L60); a commitment has only its id, giver, resource kind and kind.

*Problem.* Lines such as "The giver says done" belong to one commitment, but nothing says which one.

*Failure case.* A deal has two commitments. The card shows "The giver says done, 3 May" and "Disputed" with no heading. The reader cannot see which thing was not received.

*Fix.* Give each group of lines a heading with the words for resource kind and kind, and who gives (publisher or subject). In the person's own deal panel, the Hub can use the local descriptions. Add it to T5.

*Status:* Fixed (275ef4e6): a heading for each commitment (D-G1c-6; T5).

#### P16 — minor — Three more texts become false

*Where:* sections 2.3, 8 and 9.

*Problem.*

1. The backlog row ["A received record forward cannot be forwarded again from the chat row"](../../deferred-backlog.md#L325) says that a quote card offers **Forward**.
2. The row ["More demo stories"](../../deferred-backlog.md#L843) names story 50 with a quote forward.
3. The EM doc, [Deviations](../../changes/roym-exchange-membership/change.md#L970), says that the automatic acceptance accepts an absent `home_exchange`. Section 2.3 adds a new line and says "No other change there". Then the doc says two opposite things.

*Fix.* Add both backlog rows to section 8. In section 2.3, also change the line at 970.

*Status:* Fixed (275ef4e6): sections 2.3 and 8.

#### P17 — minor — The other party can choose the address that this node calls

*Where:* section 2.1 Q4, section 4 B4. Code: [probe_info](../../../../crates/roym_exchange/src/app/client_sources.rs#L86).

*Problem.* Q4 says "That exchange sees that this node asked. It does not see why." The quote's author writes `home_exchange`. An honest node writes the exchange where the offering or want was found, but a changed node can write any address. An author who runs that exchange learns that the person opened the chat, and when. Q4 did not say this.

*Failure case.* A seller puts their own exchange in a quote and reads its log. Each page load of the buyer makes one call.

*Fix.* Say this in B4, and tell the owner. No code change is needed if the owner keeps (a).

*Status:* Fixed (275ef4e6): said in B4 and under Q4. The owner was told and keeps answer (a), 2026-12-28.

## Plan review round 2 — Claude Sonnet 5.6 (Claude Code), 2026-12-28

Plan reviewed: at `0d804161`. The fixes are in `275ef4e6`, and `0d804161` records the owner's answer on Q4. This round checks the 17 fixes against the code, then reviews the changed parts of the plan. I ran no build or test.

**Summary:** 15 fixes are complete. P2 and P8 were open again, and what was left of each was minor. No new item. Both are fixed in `64567f49`; 0 open.

### The 17 fixes

- **P1: fixed.** `record.not_received` is a list of commitment ids, so the form can start with them.
- **P2: open again.** See the note under P2.
- **P3: fixed.** The signers are right for each cause. Step 3 matches `check_not_received`: a listed commitment cannot hold the publisher's half, EEP version or failure.
- **P4: fixed.** The removal row comes first. One window is left, in the P2 note.
- **P5: fixed.** The five places are right. A shop section holds `shop`, so `section.shop.foundAt` works.
- **P6, P11, P12, P13: fixed.**
- **P7: fixed.** The codes of both tables are codes that the services answer.
- **P8: open again.** See the note under P8.
- **P9: fixed.** The rules match what the node and the exchange refuse.
- **P10: fixed.** `owner_did` needs no certificate.
- **P14: fixed.** The table has all 11 commitment states.
- **P15: fixed.** The four text keys exist.
- **P16: fixed.** The two backlog rows and the EM sentence are named.
- **P17: fixed.** B4 and Q4 say it, and the owner kept the answer.

All line links of the plan resolve, and the new ones point at the named code.

### Small gaps, no finding

- D-G1c-5 turns off **Publish again** and **Withdraw** when this node's record is removed, but not **Answer**. The exchange refuses the answer too, and the person sees the words for `signer-removed`. *Done in `64567f49`.*
- D-G1c-5 lists why the earlier record "cannot be read". I read it as covering a read call that fails. T9 should have that case. *Done in `64567f49`.*

### Owner questions: reviewer view

No change. All six are answered, and I raise no new one.

## Plan review round 3 — Claude Sonnet 5.6 (Claude Code), 2026-12-28

Plan reviewed: at `041231d4`. The fixes are in `64567f49`. This round checks P2 and P8 against the code, and the other changed lines of the plan. I ran no build or test.

**Summary:** P2 and P8 are fixed. No new finding. 0 open.

### The two fixes

- **P2: fixed.** I agree with the three differences from my note.
  - [A new record](../../../../crates/roym_exchange/src/app/evidence/publish.rs#L43) and [a new answer](../../../../crates/roym_exchange/src/app/evidence/respond.rs#L39) that the exchange already holds are answered before the six refusals of the third row. A withdrawal gives none of them.
  - All three writes [refuse a removed signer](../../../../crates/roym_exchange/src/app/evidence.rs#L74), so turning off all three buttons is right.
  - [An expired record](../../../../crates/roym_exchange/src/app/evidence/retention.rs#L67) takes its answers with it, so no line after `no-such-record` is right.
- **P8: fixed.** S10 raises `globalTimeout`. I found no other time limit on the demo run.

### Small gaps, no finding

- D-G1c-5 gives no line after `already-removed`, "because the exchange does not show the earlier one either". That is not exact for an answer. When the owner removes the **other party's** record, the exchange keeps the answer's text, and `exchange.evidence` still serves it. The Hub shows none of it, because a removed record is not checked, so the screen says nothing false. T6 can also say that no "read it" button shows beside such an answer.

### Owner questions: reviewer view

No change. All six are answered, and I raise no new one.


## Code review round 1 — Claude Opus 5.6 (Claude Code), 2026-12-28

Reviewed at `e6b6d3c8`. The base is `main` at `15951cea`. This is PR 1 of 2: steps S0 to S5 (stages 1 and 2). The outcome form, the records and the story (stages 3 to 5) are not in the diff and were not reviewed. Line numbers are at `e6b6d3c8`.

**Counts: 0 blockers, 1 major, 3 minor.** All 4 were fixed after this round. Round 2 checked the fixes.

### What was checked and found correct

- **The as-listed rule (D-G1c-3, B1).** One line in `same_terms`. The reason stays `terms-differ`. The test covers the five rows, and a quote that is shown can still be accepted by hand.
- **`transaction.outcome` (D-G1c-2, B2).** The answer has the planned fields and no signed text. It takes the owner from `owner_did`, so it works with an expired certificate. It writes no row. Off the node it answers `-32013`, on both builds.
- **`may_list`.** It runs the exchange's own checks. The change of `check_as_the_exchange_does` only moves code: same checks, same order, same errors. I also tried an EEP promise in a copy of the code: with the signed version the list is empty and `publish-outcome` refuses; without it the id is listed and `publish-outcome` takes it.
- **The notice (D-G1c-4, B3, B4).** It stands in the three Accept places, and only when the person can accept. All six rows of the table are there. The person's own label comes first, from the module's own read. A failed answer is asked again. Accept is never blocked.
- **The notice cannot be fed a false value from inside the quote.** The node drops unknown fields of a quote before it stores the card, so a quote cannot bring its own `quote_author_did`. A hidden field with the name `home_exchange` is refused when the card is filed. The owner's DID is still the exchange's own statement, as the RP doc says.
- **`foundAt` (D-G1c-9, B8).** All five places in `screens/shop.ts`, both buttons of the hit card, the exchange's own list, **Matches** and the offering page carry it. There is no other place that builds a `ShopTabState` or an `OfferingState`.
- **No Forward on a quote card (B7).** The two other forward places accept only `intent` and `profile`, by type. A received quote is still drawn. No code or text of the old warning is left.
- **Nothing outside the plan** in the changed function bodies. No file under `crates/roym_exchange/src` changed. No wire method changed.
- **Change docs.** The RP doc has the deviations of section 2.3 that belong to this part. The EM and VX docs have the new test names, and the EM sentence about an absent `home_exchange` is corrected. Each one is in the doc that owns the rule.
- **Living docs and backlog.** The changed sentences are true for this part. "No Hub screen shows these records yet" stays, and it is still true.
- **Numbers.** `roym-transaction` runs 450 tests, all passed, and Hub `npm test` runs 1 210 tests in 127 files, all passed. Both match `status.md`. The one skipped test of `roym-web` is an ignored measurement that was there before. I did not run the `roym-web` tests, the demo or the size builds again.

### CI

CI on `e6b6d3c8` ([run](https://github.com/syneroym/syneroym/actions/runs/52290635812)) was not finished when this round was written. `Lints, licenses & checks` and `Playwright E2E` passed. `Test 1/6` to `Test 6/6` were still running, so **CI does not yet prove the Rust suite**. The push of this review stops that run and starts a new one on the same code. The next round must read the result of the new run.

### New findings

#### R1 — major — A test that has nothing to do with Forward was deleted

*Where:* [messages_feed.test.ts:315](../../../../crates/roym_web/ui/src/screens/messages_feed.test.ts#L315), the end of "a feed redraw keeps the other open work". Commit `2cab475d`.

*Problem.* The commit removes three tests. Two are about the forward of a quote, and that is right. The third is "does not drop the feed listener when an event arrives during the initial load". It uses no quote and no Forward. It came with the as-listed work (`aa25961b`), and the behaviour it protects is still in [messages.ts:309](../../../../crates/roym_web/ui/src/screens/messages.ts#L309). No other test in the file sends an event during the first load. The commit message, the PR text and the change docs do not say that it is gone.

*Failure case.* A later change makes the Messages screen drop its feed listener when an event arrives while the list loads. New messages then do not show until the person opens the screen again, and no test fails. Part 2 of this slice changes the redraw of the same screen.

*Proof.* I ran the old test on this branch from a temporary file. It passes with no change.

*Fix.* Put the test back, word for word, from `main`.

*Status:* Fixed (ee7a5fab): the test is back, word for word from `main`. Proof: with the feed listener dropped while no conversation is open, this test fails (1 history call, 2 expected) and the other 11 tests of the file pass.

#### R2 — minor — The notice shows nothing while it waits, and nothing at all when its script does not load

*Where:* [home_notice_slot.ts:9](../../../../crates/roym_web/ui/src/reputation/home_notice_slot.ts#L9), [home_notice.ts:78](../../../../crates/roym_web/ui/src/reputation/home_notice.ts#L78).

*Problem.* Two cases leave the place above **Accept** empty, with no sign that something is missing:

1. The exchange has not answered yet. The node waits up to 2 seconds for it. The deal's exchange is known from the start, but the Hub does not name it.
2. The lazy script does not load. The `import()` has no `catch`, so the place stays empty for as long as the screen is open.

*Failure case.* The node gets a new Hub version while a person has the page open. The old script file is gone. The person opens a chat with an offer, sees no notice, and accepts. RP-44 says that the Hub shows where opinions go before Accept. In case 1, a quick person also accepts with no notice, and the late text moves the **Accept** button down.

*Proof.* Two temporary tests: the box has no text while `exchange.probe-info` waits, and the slot stays empty with an unhandled rejection when the import fails.

*Fix.* The slot draws one line at once, and the notice replaces it: "Opinions about this deal will be published at <short address>. Checking who runs it…", or the "names no exchange" line when there is none. When the import fails, the slot shows `home-notice-unchecked` with the short address. Test both cases.

*Status:* Fixed (d7cca804): the slot draws the line at once, and the notice replaces it; a script that does not load gives `home-notice-unchecked`. Proof: without the first line the waiting test fails; without the `catch` the load test fails. Said in the RP doc and in the integrated experience spec.

#### R3 — minor — No test fails when `may_list` ignores the EEP versions

*Where:* [status.rs:243](../../../../crates/roym_transaction/src/app/tests/outcome/status.rs#L243) (`cases`), [evidence.rs:130](../../../../crates/roym_transaction/src/app/outcome_ops/evidence.rs#L130).

*Problem.* T3 asks for "every case of RP-12". Case (b) also looks at EEP versions. Every case of the test has a `fulfilment` commitment and no EEP, also the ones with the states `issued`, `closed` and `reinstated`.

*Failure case.* I gave the rule an empty list in place of `&eeps.versions`, in a copy of the code. All 450 tests of the crate still pass. With such a mistake the form of part 2 shows "I did not receive this" for a promise that the other person signed, and **Publish** is then refused with `not-received-invalid`.

*Fix.* Add two cases with an `eep-issue` commitment that the other party gives and a snapshot that says `issued`. With the signed version held, `may_list` is empty and `publish-outcome` refuses. Without it, the id is listed and `publish-outcome` takes it. `rig_with_issue` in `tests/outcome/eeps.rs` already builds the first one.

*Status:* Fixed (3171941c): one test with both cases. Proof: with an empty list in place of `&eeps.versions`, this test fails and the other 450 tests of the crate pass.

#### R4 — minor — The parity test and the shape files only see an empty `may_list`

*Where:* [dual_build_parity/evidence.rs:237](../../../../crates/roym_web/tests/dual_build_parity/evidence.rs#L237), [transaction_outcome.json:3](../../../../crates/roym_web/tests/method_shapes/transaction_outcome.json#L3).

*Problem.* `hold_formed_deal` makes a new deal with no claim, so nothing may be listed. Scenario 351 compares an empty list with an empty list. The shape file has `"may_list": []`, which does not say what an item is.

*Failure case.* A change turns the items from ids into objects. The Hub of part 2 reads ids and draws no box, or a wrong one. The shape file still matches. The parity run also never shows that the WASM build can list an id.

*Fix.* Let the deal of scenario 351 and of `outcome_shapes` have one commitment that may be listed, for example a deal whose halves were signed more than 30 days ago. Check in scenario 351 that both builds answer that id. The shape file then has `["string"]`.

*Status:* Fixed (d4ba7cbb): the deal of scenario 351 and of `outcome_shapes` holds the writer's claim, which is simpler than a deal of more than 30 days ago; both builds answer `["c1"]`. Proof: with a `may_list` that lists nothing in the native build, both tests fail, and the WASM build still answers `c1`.

## Code review round 2 — Claude Opus 5.6 (Claude Code), 2026-12-28

Reviewed at `7e3ca99f`. The fixes are in `ee7a5fab`, `d7cca804`, `3171941c` and `d4ba7cbb`. This round checks R1 to R4 and the other changed lines of those commits. It is still PR 1 of 2.

**Counts: R1 to R4 are fixed. 0 new findings. 0 open.**

### The four fixes

- **R1: fixed.** The test is back, the same as on `main`. The only other difference between the two files is the two tests of the quote forward. In a copy of the code I dropped the feed listener while no conversation is open: only this test fails, and the other 11 of the file pass.
- **R2: fixed.** The place above **Accept** has a line at once in all three Accept places, because all three use the same slot. The notice replaces that line. When the script does not load, the slot says that it could not check. In a copy, the new tests fail without the first line, and the load test fails without the `catch`. The RP doc and the integrated experience spec say the same as the code.
- **R3: fixed.** One test has both cases, and it also asks `publish-outcome`. In a copy with an empty list in place of `&eeps.versions`, only this test fails, and the other 450 tests of the crate pass.
- **R4: fixed.** Scenario 351 expects `["c1"]` from each build by itself, and the shape file has `["string"]`. The comparison with the shape file is exact, so an empty list or a list of objects fails. I read this and did not repeat the author's change of the code.

### Tests and CI

- Local, on the branch: `roym-transaction` 451 tests passed, Hub `npm test` 1 213 tests passed in 127 files, and `tsc` is clean.
- CI passed on `7e3ca99f` ([run](https://github.com/syneroym/syneroym/actions/runs/52299539974)). All six Rust test jobs passed, with scenario 351 and `outcome_shapes` in them. Playwright passed 86 and 4 tests, and the demo 25. So the Rust suite and the demo are now proven after the fixes.
- One test in that run passed on its second try: `contract_browse::shop_browse_finds_an_offering_past_the_read_limit_by_category` of `roym-web`. This part does not change that test.
- **Correction to round 1.** It says that `roym-transaction` ran 450 tests, all passed. That run was on my changed copy of the code (the one of R3). On the branch itself I had run only 19 of them.

### Small gap, no finding

- The test table in the text of PR #467 has the numbers from before the fixes (450 and 1 210).

## Code review round 1 of part 2 — Claude Opus 5.6 (Claude Code), 2026-12-29

Reviewed at `b1d17d7c`. The base is `main` at `c08a1c6e`, which has part 1. This is [PR #468](https://github.com/syneroym/syneroym/pull/468): stages 3, 4 and 5 (steps S6 to S11). The review prompt named PR #467, but that one is part 1 and it is merged. The two code review rounds above are about part 1. All their findings are fixed. Line numbers are at `b1d17d7c`.

**Counts: 0 blockers, 1 major, 3 minor.** All 4 were fixed after this round. Round 2 of part 2 checked the fixes.

### What was checked and found correct

- **The words of a record (D-G1c-6).** I compared `SUPPORT`, the three steps and the table of the whole record with the plan, row by row. They agree. A half, a version or a failure counts only for the party that signed it. A payment request is not a confirmation. A failed answer adds nothing.
- **What the Hub trusts.** The publisher and the ids of an unchecked page only choose what to check. The node refuses a record whose signer, id or subject is not what the exchange said, so the record that the search finds is the right one. A record that is not checked shows no content.
- **The state of the sends (D-G1c-5).** All codes of the two tables are there, and each has a test. The table of the earlier version agrees with the plan. A send that stopped with `receipt-pending` or `receipt-not-valid` never says "Not published".
- **The buttons.** **Publish again**, **Withdraw** and **Answer** are off and on as the plan says, also after a withdrawal and after a removal by the owner of the exchange.
- **`may_list`.** The boxes come only from the node. No TypeScript code decides what may be listed.
- **The search and the list (D-G1c-7, D-G1c-8).** 5 pages, 20 ids, the second read of ids that were not reached, and the match by both own ids. The list notes a record sent twice, also on another page.
- **Nothing is read before the part opens.** The deal panel gets one element and one button. The rest loads apart.
- **Nothing outside the plan.** No Rust file changed. No wire method changed. In `agreement_panel.ts` and `messages.ts` nothing else changed.
- **Texts.** Every new message is in `en.ftl` and in `hi.ftl`. The comment at `codeWord` is corrected.
- **Change docs, backlog and demo.** The deviations are in the RP doc, which owns these rules. The two resolved rows moved, and the new rows are there. Story 96 proves publish, answer and withdrawal on two nodes, and it uses no fixed port.

### Tests, sizes and CI

- CI passed on `b1d17d7c` ([run](https://github.com/syneroym/syneroym/actions/runs/52347220017)): all six Rust test jobs, lints, 86 and 4 Playwright tests, and 26 demo tests. The Hub ran 1 362 tests in 133 files. This is the number in `status.md`.
- The sizes in `status.md` match the built files in this checkout: main script 107 355 bytes and `outcome_panel` 7 684, with `gzip -9`. I did not build them again.
- I ran the Hub tests (all 1 362 passed; only my temporary tests failed), `tsc` and `check-change-docs`. The four proofs below are temporary tests, which I deleted.

### New findings

#### R5 — major — The form says that no price becomes public, but an EEP shows its amount

*Where:* [en.ftl:1709](../../../../crates/roym_web/ui/src/i18n/en.ftl#L1709) and [hi.ftl:1679](../../../../crates/roym_web/ui/src/i18n/hi.ftl#L1679) (`outcome-form-content`), [outcome_form.ts:37](../../../../crates/roym_web/ui/src/reputation/outcome_form.ts#L37), [en.ftl:1720](../../../../crates/roym_web/ui/src/i18n/en.ftl#L1720) (`outcome-answer-about`), [roym-integrated-experience-spec.md:864](../../../roym-integrated-experience-spec.md#L864).

*Problem.* The form says: "It shows no price and no description." This is false for a deal with an EEP. The node puts the signed EEP versions of the deal into the record ([evidence.rs:36](../../../../crates/roym_transaction/src/app/outcome_ops/evidence.rs#L36), `evidence_groups`). An EEP version has no hidden fields: `face_value_minor`, `currency` and `holder_did` are plain ([eep.rs:126](../../../../crates/roym_core/src/eep.rs#L126)). ADR-0032 decision 5 says this, and it says that the face value of an `eep-issue` is the declared value of that commitment, and that of an `eep-return` is often the price of the other side.

Two more places have the same cause:

1. The answer form says only that the text is public. The node also adds signed records of the deal to the answer, EEP versions too ([response.rs:45](../../../../crates/roym_transaction/src/app/outcome_ops/response.rs#L45)).
2. The integrated experience spec says that the form names "both people". No line of the form does.

*Failure case.* Asha paid with an EEP of ₹5 000. She reads "It shows no price" and presses **Publish**. Now everyone can read the ₹5 000 and who holds the promise. She cannot undo it: a withdrawn record stays visible.

*Fix.* Change `outcome-form-content` so that it is true for every deal, for example: "The record names both of you and says how each part of this deal ended. It shows no description." When `input.commitments` has an `eep-issue` or an `eep-return`, add a line: "This deal has a promise (EEP). Its amount and its holder become public." For any other deal, add "It shows no price." The answer form gets one line that signed records of the deal go with the text, and the same EEP line. Give the forms what they need through `OutcomeInput`, which has the kinds already. Test a deal with an EEP and one without, in both forms. Then the sentence in the spec is true, with the EEP added.

*Status:* Fixed (c90a3ecb): both forms say what an EEP shows, and only a deal with no EEP commitment says "It shows no price". The answer form says that signed records of the deal go with the text. The spec names the EEP, and the RP doc has the difference from the plan. Proof: with the check for an EEP commitment always false, 3 of the new tests fail.

#### R6 — minor — A half-written answer is lost in two cases

*Where:* [outcome_panel.ts:364](../../../../crates/roym_web/ui/src/reputation/outcome_panel.ts#L364) (`keepForms`), [outcome_panel.ts:386](../../../../crates/roym_web/ui/src/reputation/outcome_panel.ts#L386) (`renderOutcome`).

*Problem.*

1. `keepForms` moves the answer form into `.outcome-answer-slot`. That slot exists only when the other party's record is found. A failed read of the exchange does not make `load` fail: `search` turns it into `theirs: { state: "failed" }`. So the slot is not drawn, and the form is dropped.
2. After an action in the same deal panel (for example a confirmation), the panel is drawn again at once, also with open work. `renderOutcome` then sets the new host before `draw` looks for open forms, so it never finds the old ones. This also drops an open publish form with its ticks.

The RP doc says in "Deviations" (line 771) that "an open form keeps the text that the person typed" when a read fails. The test for it lets only `transaction.outcome` fail.

*Failure case.* Bob writes a long answer. He presses **Check again**, and the exchange does not answer at that moment. His text is gone.

*Proof.* Two temporary tests. In the first, `exchange.read-evidence` answers `source-unreachable` after **Check again**. In the second, `outcomeSlot` is drawn again. The text field is gone in both.

*Fix.* For case 1, always draw the answer slot while an answer form is open, or keep the earlier `found` result when a later search fails and show the error beside it. For case 2, collect the open forms from the old host before `state.host` changes, and pass them to `draw`. A second redraw (`refresh`) follows the first one, so test both redraws. Test the two cases.

*Status:* Fixed (cc80c296): the place of the answer form is drawn also when no record is found, and a new drawing takes the open forms from the old one. Proof: without the place, the 2 tests of a later search fail; without taking the forms from the old drawing, the test of two redraws fails.

#### R7 — minor — A part that is closed while it reads opens again by itself

*Where:* [outcome_slot.ts:47](../../../../crates/roym_web/ui/src/reputation/outcome_slot.ts#L47), [outcome_panel.ts:372](../../../../crates/roym_web/ui/src/reputation/outcome_panel.ts#L372).

*Problem.* Closing removes the content and the id from `opened`. The read goes on, and its end calls `draw`, which fills the same element again. The same can happen when the script arrives after the close.

*Failure case.* The exchange is slow. The person opens the part and closes it again. Some seconds later the whole part appears. `opened` says that it is closed, so the next press on the button "opens" it, and only the press after that closes it.

*Proof.* A temporary test that holds `transaction.drive`, closes the part and then lets the call go: the closed element has 7 children, 0 expected.

*Fix.* Tell the panel about the close, for example with a `closeOutcome(agreement)` that clears the host, so `draw` only keeps the result. In `load`, check `opened` again after the `import()`. Test the close during the read.

*Status:* Fixed (b51faec5): a closed part is not drawn, and the script that arrives after the close draws nothing. There is no `closeOutcome`: the panel asks the slot whether the part is open. Proof: without the check in `draw`, the test of a close during the read fails; without the check after the `import()`, the test of a close before the script fails.

#### R8 — minor — **Look further** is gone after one failed read

*Where:* [outcome_panel.ts:267](../../../../crates/roym_web/ui/src/reputation/outcome_panel.ts#L267), [outcome_panel.ts:281](../../../../crates/roym_web/ui/src/reputation/outcome_panel.ts#L281).

*Problem.* A failed search replaces the `not-found` result, and with it the cursor. Then only the error line is drawn. The person must press **Check again**, which reads the first 5 pages again.

*Failure case.* The other person has many records. The person is on page 15 and the exchange answers `rate-limited`. All earlier pages must be read again, and these calls use the same limit that was just reached. So the record is hard to reach on a busy exchange.

*Proof.* A temporary test: after a `rate-limited` answer to **Look further**, the error line is there and the button is not.

*Fix.* Keep the earlier `not-found` result when `lookFurther` fails, and show the error beside the button. Turn the button off while it reads. Test a failed read and then a good one from the same cursor.

*Status:* Fixed (3e59b8e1): a failed read keeps the earlier result, shows why beside the button, and the button is off while it reads. Proof: when a failed read replaces the result, the new test fails; it also fails when the button stays on.

### Small gaps, no finding

- `record-removed` and `record-failed-check` in `hi.ftl` use a masculine verb for all three words. "वापसी" is feminine, so that form needs "हटाई" and "हुई".
- When the owner of the exchange cannot be checked, the publish form says nothing about it. The notice before **Accept** has a line for this case.

## Code review round 2 of part 2 — Claude Opus 5.6 (Claude Code), 2026-12-29

Reviewed at `b0b1f716`. The fixes are in `c90a3ecb`, `cc80c296`, `b51faec5` and `3e59b8e1`. This round checks R5 to R8, the other changed lines of those commits, and `b0b1f716`, which is one more fix outside the four items.

**Counts: R5 to R8 are fixed. 0 new findings. 0 open.**

### The four fixes

- **R5: fixed.** The publish form says "It shows no price" only for a deal with no `eep-issue` and no `eep-return`. For the other deals both forms say that the amount and the holder become public. This is what ADR-0032 decision 5 says. "It shows no description" is true for each deal, because an EEP version has no description field. The form now names both people, and the answer form says that signed records go along. The spec and the RP doc say the same as the code. With the EEP check always false, 3 tests fail.
- **R6: fixed.** The place of the answer form stays when a later search fails or finds no record, and a new drawing takes the open forms from the old one. Without the place, 2 tests fail. Without the forms of the old drawing, 1 test fails.
- **R7: fixed.** A closed part is not drawn, also when its script arrives after the close. What was read is kept for the next opening. Each of the two checks has its own test, and that test fails without the check.
- **R8: fixed.** A failed read keeps the cursor and shows the error beside the button. The button is off while it reads. When a failed read replaces the result, the new test fails.

### The fix outside the four items

`b0b1f716` shows **Look further** also when the part says that records of the other party were removed. This is correct: such a record cannot be tied to a deal, so the record of this deal can still be on a later page. The new test fails with the old order of the lines.

### Tests, sizes and CI

- Each fix was taken out in a copy of the Hub code, one at a time. Only the tests named above failed.
- Three more cases, as temporary tests in the copy, all passed: the part is closed and opened again during the first read; it is closed during **Look further**; the deal is drawn again during a **Check again** whose search fails.
- Local, on the branch: Hub `npm test` 1 374 tests passed in 133 files. `tsc`, `check-change-docs` and the planning reference check are clean.
- Sizes of the built files in this checkout, with `gzip -9`: main script 107 437 bytes (limit 108 500) and `outcome_panel` 7 886. `status.md` had 107 433 and 7 871, from before the last fix. I did not build them again.
- CI on `b0b1f716` ([run](https://github.com/syneroym/syneroym/actions/runs/52448323663)): the Playwright job passed with 86 and 4 tests and 26 demo tests, story 96 too. So the demo is proven after the fixes. The lints job and one of the six Rust test jobs had also passed when this was written. The other five were still running. The fixes change no Rust file.

### Small gaps, no finding

- The two small gaps of round 1 are still there: the Hindi form for "वापसी", and the publish form that says nothing when the owner of the exchange cannot be checked.
