# M08G slice G1a — review

*Reader: the developer who fixes the G1a implementation plan, the developers who build G1a, and the project owner. This file holds the review findings for slice G1a. Plan review findings are P1, P2, …. Code review findings will be R1, R2, ….*

## Plan review round 1 — Claude Sonnet 5.6 (Claude Code), 2026-12-26

Plan reviewed: [slice-g1a-implementation-plan.md](slice-g1a-implementation-plan.md), written by Claude Opus 5.6. The branch `feat/m08g-g1a-record-checks` adds only planning docs to `main` (base `5408b5e4`).

**Change docs.** [task.md](task.md) names the same three docs as the review prompt: `roym-reputation` (RP doc), `roym-agreements` (AG doc) and `roym-obligations` (OB doc). There is no other doc to read.

**Words used here.** *EEP:* a signed promise with a face value. The holder gives it back to its issuer to get goods or services. *Issuing deal:* the deal in which the issuer gave the EEP. *Home exchange:* the exchange where the outcome and the opinions of one deal are published. *Hub:* Roym's web screen.

**Summary:** 0 blockers, 2 major (P1, P2), 1 minor (P3).

### What was checked and found correct

- **The code links.** All 36 line links in the plan point at the named code. No linked file is missing.
- **Section 2.2, points 1, 3 and 6.** `transaction.counterparties` was fixed before this branch. Only an enquiry quote can be accepted automatically. The signer of a `payment-request` is not the giver.
- **Proof of formation (S11).** `verify_agreement_receipt` requires that the issuer of each half is the party of its role. So two halves in a verified view are one from each party.
- **Failure and step signers (S9).** Both are signed with the person's DID, so the party check in S9 can work.
- **The walk (S6).** No code deletes stored EEP versions. A holder stores a new version only when it already holds the one before it.
- **Callers.** `DemandGetOutput` is built in two places, and the plan names both. The Hub form builds fresh terms. It sends no `category`, and no `home_exchange` for a demand quote, so B2 and B5 break no Hub path.
- **B2.** `DealTermsInput` has `deny_unknown_fields`.
- **Window times (S13)** match rules 1 to 3 of the RP doc and RP-17 and RP-20. A later `final_at` does not move a time into the past.
- **"Not received" (S12 with D-G1a-9)** matches RP-12, including the owner's answer to Q2.
- **Both builds.** T20 covers the changed present and verify paths. No WIT file, manifest edge or wire table changes.
- **Size and order.** `quote_ops.rs` has 787 lines, and S1 and S2 move code out before the slice adds to it. The stages build in order.
- **Backlog.** The two new rows are needed. The two rows that the plan keeps are in the backlog.
- **Change docs for decisions.** Each deviation in section 2.3 is in the doc that owns the rule.
- **"How this is shown to an end user"** has 6 user bullets and 3 developer bullets. See P2 for its first bullet.

I did not check the WASM size numbers, and I ran no build or test.

### Owner questions: reviewer view

All three are answered. I raise no new question.

- **Q1 (a).** Agree. The line is true on the day it ships, and RP-45 can be tested as a whole.
- **Q2 (a).** Agree. A record that holds "I received it" and "I did not receive it" from one signer helps no reader.
- **Q3 (a).** Agree. Terms cannot change after both sides sign, and the Hub does not show the warnings. With the fix of P2, plain enquiry quotes also read the catalog. The answer is still right for them.

### Findings

#### P1 — major — The holder trusts the issuer's own claim about the issuing deal

*Where:* [D-G1a-5](slice-g1a-implementation-plan.md), S7 and S8. Criterion RP-45 (RP doc). Code: [receive.rs](../../../../crates/roym_obligation/src/app/receive.rs#L144) (`store_held_and_ack`), [eep_issue.rs](../../../../crates/roym_transaction/src/app/eep_issue.rs#L486) (the issuer of an EEP is the giver of its commitment).

*Problem.* The "issuing deal" is the deal that version 1's `cause` names. The issuer signs that cause. The holder's node stores it and does not compare it with the deal. D-G1a-5 then asks only two things: the `AGREEMENTS` row exists, and the EEP's issuer is a party of it. Every deal between these two people passes, also a deal with no EEP in it.

*Failure case.* Asha and Bala have an old deal A. It has no EEP, and its home exchange is Bala's own exchange. Later they make deal B on exchange E, and Bala gives Asha an EEP in it. Bala's changed node signs version 1 with a cause that names deal A. When Asha asks to redeem, the quote carries Bala's exchange. Asha's node compares it with deal A and shows "same". RP-45 wants a warning here, and open question 9 says that no party may choose a friendlier exchange later. A split part of this EEP gives the same wrong result.

*Fix.* In `issuing_home::read`, answer `Held` only when all of these are true. Else answer `NotHeld`.

1. The row is a formed deal (`agreed_at_secs` is set).
2. Its terms hold the commitment `issued_in.commitment_id`.
3. The kind of that commitment is `eep-issue`.
4. The DID of its giver is the EEP's issuer.

Add these cases to the table of D-G1a-5 and to T9. The row is already read, so this needs no new read. One narrow case stays open: the same issuer owes this holder another `eep-issue` commitment that has no EEP yet. No change is needed for it.

*Status:* Open

#### P2 — major — A plain enquiry quote made in the Hub gets no category and no home exchange

*Where:* D-G1a-3, S3, the audit in section 4, and the first bullet of "How this is shown to an end user". Criteria RP-3, RP-21 and RP-45 (RP doc). Code: [form.ts](../../../../crates/roym_web/ui/src/quote_form/form.ts#L316-L320), [quote_terms.ts](../../../../crates/roym_web/ui/src/screens/quote_terms.ts#L244) (`buildDealTerms`), [quote_ops.rs](../../../../crates/roym_transaction/src/app/quote_ops.rs#L221), [home.rs](../../../../crates/roym_transaction/src/app/quote_ops/home.rs#L37).

*Problem.* For a quote that answers an enquiry, the plan takes the category from `terms.intent_id`. The Hub does not send `terms.intent_id` for a plain enquiry. The form reads `data.demand_intent_id` and `data.terms.intent_id`. An enquiry card has neither. Its offering is in `data.intent_id`. The node also does not take it from the enquiry. So these quotes get no category. They also get no home exchange, because `home_exchange_for` answers `None` when there is no intent id. The home exchange part is already true on `main`.

*Failure case.* Asha finds an offering on exchange E and sends an enquiry. Bala presses "Quote" in Messages. The signed quote has no `category` and no `home_exchange`. Both sign. RP-3 is not met, and no opinion about this deal can ever be published (RP-21). The tests can still pass, because a test that calls `quote.set` can set `terms.intent_id` by hand. As-listed quotes and bids are not affected.

*Fix.* In S3: when a quote answers an enquiry and the input has no `intent_id`, use the `intent_id` of the verified enquiry. Put it into the terms input before `prepare_terms`. Then the home exchange, the category and the booking hook all use one id. The booking hook already needs it to equal the commitment's `data.intent_id`, and the Hub takes that from the same enquiry. `intent_id` is a hidden term, so no third person sees more. An id that is not in the catalog is not an error: the quote gets no category and no home exchange. Add a T4 case: an enquiry with an intent id and a `quote.set` with none, and check both fields. Add a row to section 4.

*Status:* Open

#### P3 — minor — An old quote version's card shows the checks of the newest version

*Where:* S8, the `thread.rs` bullet. Code: [thread.rs](../../../../crates/roym_transaction/src/app/thread.rs#L130-L145) (`enrich_quote_row`).

*Problem.* The thread view finds the record pointer by `quote_id`. It puts the pointer's `price_check` on every card of that quote. S8 says to add `checks` "in the same way". The pointer holds only the newest version's checks.

*Failure case.* Version 1 of a demand quote names no exchange, so its line is a warning. Version 2 names the right exchange. The holder's thread then shows "same exchange" on the card of version 1. The rule "an old result never stands beside a new quote" covers storage only.

*Fix.* Insert `checks` only when `ptr.record_id` is the card's `record_id`. Do the same for `price_check`, which has this fault today. Add the case to T10.

*Status:* Open
