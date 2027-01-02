---
status: done
living-docs-touched:
  - docs/system-requirements-spec.md
  - docs/system-architecture.md
  - docs/roym-integrated-experience-spec.md
  - docs/developer-guide.md
  - docs/TERMINOLOGY.md
  - docs/demo/demo.md
  - docs/planning/traceability-matrix.md
  - docs/planning/deferred-backlog.md
  - AGENTS.md
  - docs/reputation-design-note.md
demo:
  - crates/substrate/tests/e2e/demo/50-roym-deal.spec.ts
  - crates/substrate/tests/e2e/demo/81-roym-eep-demand.spec.ts
  - crates/substrate/tests/e2e/demo/96-roym-evidence.spec.ts
  - crates/substrate/tests/e2e/demo/97-roym-contacts.spec.ts
---
# Roym reputation

*Reader: developers who plan and build M08G (reputation), and the project owner, who makes the product decisions listed under [Open questions](#open-questions).*

This is the **reputation module** change document of the [Roym Value Exchange](../roym-value-exchange/change.md) (the overview). The overview gives the rules for evidence, opinions and the three sources. This document gives the exact records, methods, windows, labels and checks. Where it refines or differs from the overview, the difference is listed in [Deviations](#deviations).

The disclosure rule (what a party may show about a deal without the other party's consent) is decided in [ADR-0032](../../../decisions/0032-disclosure-of-deal-evidence.md). This document follows it.

Related documents:

- [Roym agreements](../roym-agreements/change.md): deal records, selective disclosure, presentations, the progress snapshot and `formed_as`. This document answers its open questions 11 (with ADR-0032) and 15.
- [Roym obligations](../roym-obligations/change.md): EEPs, the "no answer" levels, the stated outstanding total. This document keeps option A of its open question 3 and adds "not received" as evidence only.
- [Roym exchange and membership](../roym-exchange-membership/change.md): the exchange, membership labels, the home exchange and friend exchanges. M08F slice F5 built friend exchanges and forwarded search. This document uses them as built and does not design them again.
- [Roym extensions](../roym-extensions/change.md): `EX-9`, an opinion that points at one step.
- [reputation-design-note.md](../../../reputation-design-note.md): background ideas (sampling, context keys, graph reputation). Most of them are not in v1. See [Scope and non-goals](#scope-and-non-goals).
- [TERMINOLOGY.md](../../../TERMINOLOGY.md): DID, routing id, sibling call, on-behalf proof.

## Terms

Terms from the overview (participant, commitment, EEP, issuer, holder, home exchange, evidence, opinion, standing card) and from the agreements document (deal, hidden field, disclosure, presentation, progress snapshot, `formed_as`, Hub) keep their meaning. New terms here:

- **Subject:** the party that evidence or an opinion is about.
- **Publisher:** the party that sends an evidence record to an exchange. It is always the other party of the same deal.
- **Reader:** the person who looks at evidence and opinions about a subject, before a deal.
- **Outcome-only presentation:** a presentation with no disclosures. It shows only the visible fields (ADR-0032, decision 1).
- **Evidence record:** a signed record that a publisher sends to the deal's home exchange. It holds an outcome-only presentation of the deal and, where they matter, EEP records.
- **Response:** the subject's signed answer to one evidence record or opinion.
- **Withdrawal:** the publisher's or author's signed record that it takes back an evidence record or an opinion. It stays visible, with a label.
- **Writing window:** the time in which a party may send an opinion of a deal to the home exchange.
- **Sealed:** the home exchange holds an opinion and shows it to nobody yet. It is not encrypted.
- **Resolution window:** the 7 days after both opinions are revealed to the two parties, before the exchange publishes them.
- **Source 1, 2 and 3:** the three places a reader gets evidence from. Source 1: records the subject shows. Source 2: records from the reader's own contacts. Source 3: records published at an exchange.
- **Contact:** a person the reader added by hand in the Hub's Contacts screen.
- **Closed-group label:** a label the reader's node shows when most of a subject's reviewers mostly trade with each other.
- **Writer:** the quote author's node. It is the only node that signs progress snapshots.
- **Proof of formation:** both halves of the agreement receipt, one signed by each party, over the same terms.
- **Exchange receipt:** a record that the home exchange signs when it accepts a write. The author keeps it as proof that the exchange got the record.
- **Not received:** the publisher's signed statement, inside its evidence record, that it did not get a commitment the subject claimed or let run out. It changes nothing in the deal or in any EEP.

## Problem

M08C made deals signed and showable. M08E added EEPs. M08F added the exchange and the home exchange. But a person who meets a stranger still has no way to judge that stranger:

1. **Nothing can be published.** The exchange stores offerings and wants, and passes searches and wants on to friend exchanges ([api.rs:48](../../../../crates/roym_exchange/src/api.rs#L48)). It has no evidence and no opinions.
2. **The disclosure rule has no grant.** `deal.present` adds a disclosure for any path the caller names ([present_ops.rs:70](../../../../crates/roym_transaction/src/app/present_ops.rs#L70)). ADR-0032 now fixes what may be shown.
3. **A presentation cannot carry most evidence.** It holds the quote, the receipt, the progress snapshot, payment records and fulfilment receipts ([verify.rs:27](../../../../crates/roym_core/src/presentation/verify.rs#L27)). It cannot carry a `commitment-failure`, a `step`, or any EEP record, so most rows of the overview's EEP evidence table cannot be shown.
4. **A receiver cannot say "not received".** A giver can claim a commitment. The receiver can only confirm or stay silent. With closing optional (VX-55), an issuer that claims a delivery it did not make gets the EEP closed (obligations, option A).
5. **No opinion record exists**, and no Hub screen shows a deal to a third party (backlog, "No Hub screen shows a deal to a third party").

## What a participant can do after this change

- After a deal, each party can write an opinion of the other: a short text and a rating of 0, 1, 2 or none. Neither party sees the other's opinion before writing its own. Then both see both, and have 7 days to talk and to raise a rating. Then the exchange publishes both.
- A party can publish the outcome of a deal to the deal's home exchange: which commitments were done, unconfirmed or failed. The price and the details stay hidden.
- The subject can answer any published evidence or opinion with a signed response.
- A receiver who did not get what was promised can say "not received" when it publishes the outcome. Readers see the giver's claim and the receiver's statement side by side. The deal and any EEP do not change.
- Before a deal, a person opens a stranger's reputation view and sees three labelled columns: what the stranger shows, what the person's own contacts say, and what was published at the exchange. Opinions are apart from evidence. There is no single score.
- Nothing about a deal goes to the home exchange unless a party acts: publishes the outcome, writes an opinion, or answers. Two exceptions. The person's software asks the exchange whether the other party wrote about the deal: once a day for the first 14 days after the deal ends, then once a week. The exchange sees that this person asked, but not about which deal. And when the other party already wrote there, the software tells the exchange that the deal ended, so that the opinions can open. The Hub says when it does this.
- The first opinion about a deal must be written within 14 days after the work ended. Once one party has written, the other has 14 days after its software tells the exchange that the deal ended.
- A person can ask its contacts "did you deal with this party?". The contacts' own software cannot see whom it asks about, unless the contact dealt with that party.

## Scope and non-goals

**In scope (v1):**

- The visible `category` of a deal (ADR-0032 decision 6), and presentations that carry `commitment-failure` and `step` (ADR-0032 decision 1) (G1a).
- The evidence record, the response, the withdrawal, exchange receipts and the send queue at the home exchange (G1b).
- "Not received" as a field of the evidence record, for every commitment kind (G1b).
- The Hub's publish form, the labels on records, and the notice before Accept (G1c).
- Opinions: sealed writing, reveal, the resolution window, and publishing at the home exchange (G2).
- Contact queries over Conversation, one level (G3).
- The standing card (G4).
- The three-source view in the Hub, with the labels below (G4).
- Forwarded reads of evidence and opinions to friend exchanges (G4), by the rules M08F built for forwarded search.

**Not in v1** (each has a backlog row):

- **A grant** to show hidden fields (ADR-0032, decision 4).
- **Proof that a participant shows its whole history** (design note: signed record count, receipt sequence numbers, sampling against a signed root). Source 1 is labelled "chosen by the participant" instead.
- **Inverse-frequency weighting** of counterparties in the reader's view (overview, source 1).
- **Context-scoped reviewer keys** linked to the master key by a delegation certificate. The overview already lists them as a non-goal. In v1 a presentation shows both master DIDs anyway, so a context key would hide nothing.
- **SynOrg advisories** (signed public warnings based on evidence bundles). `member.suspend` covers serious cases today.
- **Contacts of contacts** (levels 2 and 3 in source 2).
- **The issuer's price history around redemptions** (overview, notes for reputation). See [open question 2](#open-questions).
- **Mailbox receipts and deposit proofs in evidence.** The "no answer" levels that need them are not shown from an exchange.
- **Publishing without a deal**, for an EEP holder that got its EEP by a split.
- **Checking key revocations** at the exchange.
- **Rules for the content of opinions** (moderation of text). The overview leaves them for later.

**Never:** a single merged score (VX-41); TEEs or notaries on the provider's node; zero-knowledge proofs; a legal gate on EEPs; anything that presents EEPs as investments. The `on_behalf` trust rule is not narrowed: any verified immediate caller may present an on-behalf proof.

**Known limits, stated to readers:**

- **A one-time farm of fake identities is not stopped.** Each fake identity makes one fake deal with another, and each publishes good evidence. The defences are labels, contacts and distinct counterparties ([The reader's labels](#the-readers-labels)).
- **A cheap deal looks like a big one** (ADR-0032). A cartel can make many tiny deals.
- **Hiding a few bad deals cannot be found.** A subject that leaves out a few bad deals from source 1 cannot be caught in v1. Random sampling would not find small-scale hiding either.
- **A real village co-op looks like a cartel.** The closed-group label is a label, never a penalty.
- **A party can run the home exchange.** Anyone can run an exchange and list on it. Then that party can read the other's sealed opinion early, and write its own after it. If it drops an accepted opinion, the author holds an exchange receipt (RP-41), but the receipt convinces only a person who trusts that the key that signed it belongs to that exchange (see [Exchange receipts](#evidence-at-the-home-exchange-g1b)). The Hub warns before Accept and before writing when the home exchange reports the other party as its owner (RP-44). A party can also run an exchange under a second identity, and then no warning shows.
- **A first opinion can come late if the work end is hidden.** The 14 days for the first opinion count from the signing time of the final snapshot it carries (RP-17). A changed writer can sign a new final snapshot later, and a party can send no snapshot. Then the opinion is accepted, and readers see "written before the work ended" until a final proof shows the end, and then "written <N> days after the work ended".
- **The times of the asks can suggest a pair.** The exchange cannot pair the two parties' asks by their content. But both start within one day of the same deal end. On an exchange with few asks, two new series that start on the same day suggest that the two people had a deal.
- **A changed node can delay the reveal.** A party's writing window ends only by its own final proof, or at the cap. An honest node sends its final proof by itself once the other party has written about the deal (see [Automatic final proof](#the-local-side-g1b-g2)). A changed node that never sends one, or a writer that never sends a final snapshot, keeps the other party's sealed opinion until the cap ([open question 8](#open-questions)), and then 7 days more.
- **A flood can fill a day.** Many fresh identities that each deal with one member can use the exchange-wide 2 000 records of one day. Honest sends get `rate-limited` and are tried again the next day. At 2 000 a day, a flood fills the store of 50 000 records in about 25 days. The owner can remove the records of up to 100 signers in one call, and a removed signer can write nothing more there (RP-40).
- **"Not received" can come before the work is due.** After 30 days, a receiver may list a commitment that is still `promised` (RP-12 (c)), also when the work is due months later. The view then shows the deal date and "the work may not be due yet" (RP-13).
- **An opinion sent in the last hours can be lost.** If the home exchange is offline until the window ends, the queued send is refused. The Hub warns when less than 2 days are left.
- **Public evidence can hint at a sealed opinion.** A `not_received` list is public at once, so the other party can guess what the sealed opinion says. The Hub offers to write the opinion first.
- **A revealed opinion can be copied.** After the reveal, each party holds the other's signed opinion. The Hub offers no action to forward it, but a changed client can. Readers should check the home exchange for a withdrawal.
- **A contact question is signed.** Cards carry signed envelopes, so a contact can show anyone who asked about which hash, and test the hash later.
- **An EEP holder with no deal cannot publish.** A holder who got an EEP by a split has no agreement with the issuer, so it has no evidence record to publish a refused demand in.
- **A decline with a reason cannot be shown.** An `eep-decline` with a free text is carried in no record (ADR-0032, decision 5). An honest publisher's node then leaves the demand out too. A changed node can show the demand alone, and the subject can answer only in words. So a view may say "this record shows no answer". It must not say "the issuer did not answer".
- **Evidence does not follow an exchange to a new node.** Every record names the routing id of the deal's home exchange, and a new node has a new id. After a restore from the Roym archive onto a new node, the exchange still holds the records, but readers refuse them (`not-home-exchange`). Moving the whole node keeps the id.
- **A stolen key is not handled.** `exchange` does not check key revocations. A thief with a party's old key can withdraw that party's records.
- **The sender of a shown card may not be its signer.** A second identity, or a friend with a good record, can sign a card for a chat that another person sends it in. The receiver's node refuses the cases that it can see (see [Deviations](#deviations)). For a stranger with no enquiry or quote in the chat it cannot tell. The card and the view name the signer and say this. The node also compares only with what the chat holds when the card arrives. A sender who sends the card first and the quote after it gets the card taken. The Hub then compares again when it draws the chat, and the card and the view say that another person signed the card. The node still keeps the record, and the view still shows it.
- **A flood can empty the store of shown records.** The store is full at 2 000 deals and 2 000 standing cards. About 2 000 false identities with one deal each, shown after a person's deals, push out all of them, also a single one, and as many standing cards remove all older ones. One peer in one chat can send them. The person can send again.
- **A shown deal names a third person.** Its proof needs both receipt halves, so the reader sees the DID of the other party, who did not agree to it. It shows no amount and no quote. The form says so before the person sends it (owner, 2026-12-31).
- **An exchange sees whom a reader looks up.** The reader's node sends the subject's DID to each exchange that the view reads, and the exchange knows the caller. A friend exchange learns the subject too, and sees the asking exchange as the caller. With **Read there** the friend also learns who is asking. The view says that each exchange can see that the reader looked up this person, and that their friend exchanges can see that somebody did. It never reads by itself an exchange that the subject chose.
- **A false claim of delivery still closes an EEP.** The holder's "not received" shows the dispute, but does not give the EEP back ([D-RP-7](#decisions)).

## Acceptance criteria

Each row refines an overview criterion (`VX-*`) or an extensions criterion (`EX-*`), or adds a rule this document needs. The overview owns `VX-*` rows. This document owns the `RP-*` rows, and the overview's row is met through them. "Test" names the kind of test that proves it. File names are filled in when the tests are written.

Kinds of test, as in the obligations document: **Unit** (a pure function in `roym_core`), **Service** (one service against a test host with a controllable clock), **Two-node** (a substrate test with `SubstrateTestContext`), **Hub** (the Hub's UI code), **Parity** (`crates/roym_web/tests/dual_build_parity`, both builds).

| ID | Criterion | Refines | Test |
| --- | --- | --- | --- |
| **Disclosure** | | | |
| RP-1 | An exchange refuses an evidence record, opinion or response that carries any disclosure (`disclosure-not-allowed`) or a quote (`quote-not-allowed`). Every refusal in this document is `-32602` with the named `data.code`. EEP records are not disclosures and are accepted. | VX-38, ADR-0032 | Unit: `crates/roym_core/src/reputation/tests/evidence.rs`, `crates/roym_core/src/reputation/tests/proof.rs`, `crates/roym_core/src/reputation/tests/responses.rs`. Service: `crates/roym_exchange/src/app/evidence/tests/publish.rs` (`a_refused_record_stores_nothing_and_uses_no_budget`). Opinions: unit `crates/roym_core/src/reputation/tests/opinion.rs` (`only_the_halves_and_the_report_go_in`). |
| RP-2 | The Hub's presentation and forward actions to a third person send no disclosures and no quote. | VX-38, ADR-0032 | Hub: `crates/roym_web/ui/src/screens/messages_forward.test.ts` (no forward action on a quote card; a forwarded quote is still shown), `crates/roym_web/ui/src/chat/record_forward.test.ts` (the two forward places send an offering or a profile). An answer to a contact question shows a deal to a third person with no quote and no disclosures: `crates/roym_transaction/src/app/tests/contact_send.rs` (`a_shown_deal_has_both_halves_and_nothing_of_the_quote`). A person shows a deal in a direct chat the same way: `crates/roym_transaction/src/app/tests/show_send.rs` (`a_shown_deal_has_both_halves_and_no_quote`, `only_a_direct_chat_and_a_formed_deal_can_be_shown`), `crates/roym_web/ui/src/reputation/show_form.test.ts`. Two-node: `crates/substrate/tests/roym_shown_records_e2e.rs`. |
| RP-3 | A quote and an agreement carry a visible `category`: the top-level base-taxonomy code of the intent's first category. One `roym_core` function computes it, and every path that builds terms calls it: an enquiry quote, a bid, a demand quote and an as-listed quote. An input `category` is refused. A deal with no intent, or with no base-taxonomy code, has none. A receiving node that holds the intent compares the value and shows a warning when it differs. | ADR-0032 decision 6 | Unit: `crates/roym_core/src/category/tests.rs` (`every_code_of_the_base_taxonomy_gives_a_group`, `only_the_first_category_counts`), `crates/roym_core/src/deal/sd/tests.rs` (`a_category_stays_visible_through_conceal_and_reveal`, `a_category_of_the_wrong_form_is_refused_in_both_forms`). Service: `crates/roym_transaction/src/app/tests/category.rs`, `as_listed_terms.rs` (`a_changed_field_anywhere_in_the_terms_fails_the_check`), `as_listed_accept.rs` (`a_quote_in_another_category_than_listed_is_shown`), `want_bids.rs` (`a_bid_in_another_category_than_the_want_it_answers_gets_a_notice`, `the_card_of_a_bid_in_another_category_carries_the_warning`). Hub: `crates/roym_web/ui/src/cards/templates/quote_checks.test.ts`. |
| **Evidence at the home exchange** | | | |
| RP-4 | An exchange accepts an evidence record only when every check of [the publish checks](#evidence-at-the-home-exchange-g1b) passes: the proof of formation, the writer's complete snapshot when one is present, this exchange as the deal's `home_exchange`, the envelope's issuer as one party and the subject as the other, and one party with a publication here. A presentation with only a quote, or only one receipt half, is refused (`agreement-not-proved`). A publisher that is the writer must include its snapshot. A record from the other party with no snapshot is accepted and labelled "the writer sent no progress report". | VX-37 | Unit: `crates/roym_core/src/reputation/tests/evidence.rs`, `crates/roym_core/src/reputation/tests/proof.rs`. Service: `crates/roym_exchange/src/app/evidence/tests/publish.rs`, `crates/roym_exchange/src/app/evidence/tests/limits.rs` (`with_members_only_a_member_publishes_and_a_stranger_does_not`). Parity: `crates/roym_web/tests/dual_build_parity/evidence.rs` (`scenario_347_evidence_is_published_again_refused_and_replaced_parity`). Two-node: `crates/substrate/tests/roym_evidence_e2e.rs` (a stranger publishes and gets the receipt). A reader gets such a record with no progress report (`crates/roym_core/src/reputation/tests/evidence.rs`, `a_good_record_passes_from_either_party`), and `exchange.read-evidence` answers `writer: no-snapshot` for it. The Hub writes the words of the label: `crates/roym_web/ui/src/reputation/record_words.test.ts` (`says that the writer sent no report`). The writer's node checks the same rules before it signs: `crates/roym_transaction/src/app/tests/outcome.rs` (`a_publication_is_refused_before_it_is_signed`). Two-node: `crates/substrate/tests/roym_evidence_e2e.rs` (`a_customer_and_a_seller_publish_answer_withdraw_and_read`). |
| RP-5 | An exchange keeps at most one evidence record per publisher per agreement. The same envelope again is a no-op that returns the stored exchange receipt, and it uses no daily budget. A replacement must name the stored record id in `supersedes` (`not-latest`). A replaced record id is refused for ever (`superseded`). A record whose snapshot has a lower `seq` than the stored one is refused (`older-record`). When the `not_received` list changed, readers see "changed on <date>". After a withdrawal, a replacement is refused (`withdrawn`). The same rules hold for responses, withdrawals and opinions. A Service test sends an older envelope again and checks that nothing changes. | VX-37, VX-40 | Service: `crates/roym_exchange/src/app/evidence/tests/replace.rs` (`the_same_envelope_gets_the_same_receipt_and_changes_nothing`, `what_a_replacement_may_not_do`, `a_replacement_without_the_report_is_older`), `crates/roym_exchange/src/app/evidence/tests/respond.rs` (`a_withdrawal_is_stored_once`), `crates/roym_exchange/src/app/evidence/tests/limits.rs` (`of_two_replacements_at_once_one_wins`). The Hub shows when a `not_received` list changed: `crates/roym_web/ui/src/reputation/record_words.test.ts` (`says when the list of things not received changed`). Opinions: `crates/roym_exchange/src/app/evidence/tests/opinions/write.rs` (`sending_the_same_envelope_again_uses_no_daily_count`, `a_second_opinion_names_the_stored_one`). |
| RP-6 | A presentation can carry `commitment-failure` and `step` records, each checked against the deal. The evidence record's `eep_records` can carry EEP versions, and `eep-demand` and `eep-decline` records with no `note` or `reason`, each checked against the deal or an EEP it names (`eep-record-unrelated`, `eep-record-has-text`). Mailbox `stored` receipts and deposit proofs are not carried in v1. | VX-38 | Unit: `crates/roym_core/src/presentation/tests/later.rs`. Service: `crates/roym_transaction/src/app/tests/present_later.rs`. Parity: `dual_build_parity/disclosure.rs` (`scenario_346_a_presentation_with_a_failure_and_a_step_parity`). These cover the presentation. The checks of `eep_records`: `crates/roym_core/src/reputation/tests/eep_records.rs`. |
| RP-7 | Every evidence record and opinion that a reader fetches carries the publisher's `memberships` from the exchange's listed authorities. The Hub labels it against the reader's trusted authorities: trusted, unknown authority, or no credential. | VX-39 | Service: `crates/roym_exchange/src/app/evidence/tests/read.rs` (`a_record_comes_with_its_response_its_withdrawal_and_the_membership`). Parity: `crates/roym_web/tests/dual_build_parity/evidence_ceiling.rs`. The reader's node labels each publisher: `crates/roym_exchange/src/app/reputation_client/read/tests.rs` (`a_good_record_shows_its_deal_and_the_readers_own_label`). The Hub shows the label on each record: `crates/roym_web/ui/src/reputation/record_words.test.ts` (`says the publisher's membership`). Opinions: `crates/roym_exchange/src/app/evidence/tests/opinions/read.rs` (`an_author_with_a_credential_and_no_evidence_record_has_a_label`), `crates/roym_exchange/src/app/reputation_client/read/tests/opinions.rs`. The Hub shows the label of an opinion's author: `crates/roym_web/ui/src/reputation/opinion_card.test.ts` (`names the author's membership, the rating and the words`). |
| RP-8 | The subject can attach one signed response to each evidence record, kept by agreement and publisher. A response may carry the subject's own settlement records of that agreement, the signed `commitment-failure` records of that agreement (at most one for each commitment), the EEP versions of the subject's commitments of that agreement, and the subject's own `eep-decline` with no `reason`, together with the demand it answers, with no disclosures. A new response replaces the old one. When the evidence record is replaced, the response stays, labelled "written for an earlier version". The `older-record` rule of RP-5 does not apply to a new response when the evidence record has a report whose `seq` is at least the one of the stored response: the record then shows that report, so the new response can leave it out. | VX-40 | Unit: `crates/roym_core/src/reputation/tests/responses.rs`. Service: `crates/roym_exchange/src/app/evidence/tests/respond.rs`. Parity: `crates/roym_web/tests/dual_build_parity/evidence.rs` (`scenario_348_a_response_a_withdrawal_and_a_removed_signer_parity`). The "written for an earlier version" label: `crates/roym_web/ui/src/reputation/record_words.test.ts` (`says that the answer is for an earlier version`). Answering from the Hub: `crates/roym_web/ui/src/reputation/outcome_panel.test.ts`. What the subject's node puts in: `crates/roym_transaction/src/app/tests/outcome.rs` (`a_response_shows_failures_then_what_the_publisher_confirmed_then_its_own`), `tests/outcome/eeps.rs` (`a_response_shows_the_decline_that_the_person_chose`). Two-node: `crates/substrate/tests/roym_evidence_e2e.rs`. |
| RP-9 | The publisher can withdraw its evidence record only with a signed withdrawal with one label: `settled-otherwise`, `forgiven` or `complaint-withdrawn`. The withdrawn record stays visible with its label. | VX-40 | Unit: `crates/roym_core/src/reputation/tests/closing.rs`. Service: `crates/roym_exchange/src/app/evidence/tests/respond.rs` (`a_withdrawal_is_stored_once`, `only_the_publisher_withdraws`). Parity: `crates/roym_web/tests/dual_build_parity/evidence.rs` (`scenario_348_a_response_a_withdrawal_and_a_removed_signer_parity`). Client: `crates/roym_transaction/src/app/tests/outcome.rs` (`a_withdrawal_names_the_subject_and_waits_like_the_others`). Two-node: `crates/substrate/tests/roym_evidence_e2e.rs`. Hub: `crates/roym_web/ui/src/reputation/outcome_panel.test.ts` (`sends the chosen label with a withdrawal`). Opinions: `crates/roym_exchange/src/app/evidence/tests/opinions/closing.rs`, `crates/roym_web/tests/dual_build_parity/evidence_opinions.rs`. |
| RP-10 | `exchange.evidence` returns, for one subject, the evidence records with their responses and withdrawals, newest first, 20 a page by default and at most 50, within 768 KiB. Every answer also gives the totals for that subject: evidence records, how many are withdrawn, how many list `not_received`, and published opinions by rating. The Hub shows these numbers, and can show disputed records first and low ratings first. | VX-41 | Service: `crates/roym_exchange/src/app/evidence/tests/read.rs`. Parity: `crates/roym_web/tests/dual_build_parity/evidence.rs`, and `evidence_ceiling.rs` for the largest page. The Hub shows the totals and puts disputed records first: `crates/roym_web/ui/src/reputation/evidence_list.test.ts`. Totals and pages of opinions: `crates/roym_exchange/src/app/evidence/tests/opinions/read.rs`. The Hub shows both kinds, their totals and low ratings first: `crates/roym_web/ui/src/reputation/evidence_list.test.ts` (`are listed beside the records, with the exchange's counts`, `put the low ratings first on request, and those with none last`). The reader's check of a page: `crates/roym_exchange/src/app/reputation_client/read/tests.rs`, and `dual_build_parity/read_evidence_ceiling.rs`. |
| RP-11 | `exchange.counterparty-sets` (`VerifiedOnly`) returns, for at most 20 DIDs, the distinct counterparties that the exchange's evidence records name for each: at most 100 for one DID, with the total count and `truncated`. | Cartel label | Service: `crates/roym_exchange/src/app/evidence/tests/sets.rs`. Client: `crates/roym_exchange/src/app/reputation_client/read/tests.rs` (`counterparty_sets_are_the_exchanges_word_about_the_dids_asked`). Parity: `dual_build_parity/evidence.rs` (`scenario_349_a_checked_read_and_the_sends_parity`). |
| RP-40 | An exchange accepts at most 20 records a day signed by one person, and at most 2 000 a day in all (`rate-limited`). It holds at most 50 000 evidence records and 50 000 opinions (`store-full`). A full store refuses new records; it never removes old records to make room. The exchange's owner can remove every record of up to 100 signers in one call with `exchange.remove-signer`; this leaves a visible marker "removed by the exchange's owner" in every read, and the marker refuses every later write of that signer at this exchange (`signer-removed`). | VX-37 | Service: `crates/roym_exchange/src/app/evidence/tests/limits.rs` (`the_writes_of_one_day_are_limited`, `a_full_store_takes_a_replacement_and_no_new_record`), `crates/roym_exchange/src/app/evidence/tests/remove.rs`. Parity: `crates/roym_web/tests/dual_build_parity/evidence.rs` (`scenario_348_a_response_a_withdrawal_and_a_removed_signer_parity`). Opinions: `crates/roym_exchange/src/app/evidence/tests/opinions/write.rs` (`a_full_store_of_opinions_takes_a_replacement_and_no_new_one`). |
| RP-41 | For every write it accepts (evidence, response, withdrawal, opinion), the exchange returns a signed exchange receipt: the record id, the subject, the receive time and the exchange. | VX-43 | Unit: `crates/roym_core/src/reputation/tests/closing.rs` (`a_receipt_proves_only_what_it_names`). Service: `crates/roym_exchange/src/app/evidence/tests/receipts.rs`, `crates/roym_exchange/src/app/evidence/tests/publish.rs`. Two-node: `crates/substrate/tests/roym_evidence_e2e.rs`. The receipt comes on a later send (see Deviations). Opinions: `crates/roym_exchange/src/app/evidence/tests/opinions/write.rs` (`an_opinion_is_stored_with_its_receipt_and_a_latest_publication_date`). The sender takes only a checked receipt: `crates/roym_exchange/src/app/drive/reputation_sends/tests.rs`, `crates/roym_transaction/src/app/tests/outcome/sends.rs`. Two-node, with a home exchange that is off at first: `crates/substrate/tests/roym_evidence_e2e.rs` (`a_record_waits_for_a_home_exchange_that_is_off`). |
| RP-42 | Retention removes an evidence record `retention_secs` after its first acceptance, and a published opinion `retention_secs` after its publication. A response or a withdrawal does not extend it. A sealed or revealed opinion is never removed by retention. After a removal, a small marker refuses the same agreement and publisher again (`already-removed`). `exchange.info` shows `retention_secs`. | VX-37 | Service: `crates/roym_exchange/src/app/evidence/tests/remove.rs` (`retention_removes_a_record_with_all_that_was_added_to_it`, `markers_and_publishers_are_forgotten_after_the_longest_retention`). Opinions: `crates/roym_exchange/src/app/evidence/tests/opinions/remove.rs` (`a_published_opinion_goes_after_the_retention_time_and_stays_refused`). |
| **"Not received"** | | | |
| RP-12 | An evidence record may list commitment ids in `not_received`. The exchange accepts an id only when the subject gives that commitment and one of these holds: (a) its state in the snapshot is `claimed` or `ended-unconfirmed`; (b) the state is `fulfilled`, `acknowledged`, `issued` or `reissued`, the publisher is not the writer, and the record holds no settlement record or EEP version of that commitment signed by the publisher or the issuer; (c) the state is `promised`, `payment-requested` or `endorsed`, or there is no snapshot, and either the record holds the subject's giver half of that commitment, or the later receipt half was signed more than 30 days before the receive time (no track ends earlier, `TRACK_WINDOW_SECS`); (d) the state is `cancelled`, `failed` or `refused` and the publisher is not the writer. Every other case is refused (`not-received-invalid`). In every case, an id is also refused when the record holds the publisher's own signed confirmation of that commitment, or the publisher's own signed `commitment-failure` of it (only the receiver of an `eep-return` can sign one for a commitment it did not give). The check covers only what the record holds. A publisher can leave its failure record out, and then the subject's response must show it. An `eep-transfer` follows the same rule; the writer has no special rule (H1 Q5). | AG OQ15 | Unit: `crates/roym_core/src/reputation/tests/not_received.rs` (`each_state_has_its_rule_for_both_publishers`, the rule as a pure function). Service: `crates/roym_exchange/src/app/evidence/tests/publish.rs` (`each_state_of_a_commitment_that_was_not_received`). Parity: `crates/roym_web/tests/dual_build_parity/evidence.rs`. The publisher's node: `crates/roym_transaction/src/app/tests/outcome/choice.rs` (`a_not_received_commitment_goes_in_with_the_givers_claim`). The Hub offers a box only for what the node lists: `crates/roym_web/ui/src/reputation/outcome_panel.test.ts` (`shows a box for each commitment that may be listed and sends the ticked ids`). |
| RP-13 | Every commitment state in evidence is shown as "the writer's report of <date>", unless a signed settlement half or EEP version supports it, in the record or in the subject's response. A listed commitment that rests only on the 30 days of RP-12 (c) is shown with the deal date and "the work may not be due yet". A listed commitment is shown as disputed: "the giver says done" only when the giver's signed half is in the record or in the subject's response, the writer's report otherwise, and beside it "the receiver says not received". When the subject's response carries the publisher's own signed confirmation, the view shows "the receiver confirmed on <date>". When it carries a later writer snapshot, the view shows both reports. | VX-55 | Hub: `crates/roym_web/ui/src/reputation/record_words.test.ts` (`the writer's report beside the signed things`, `a commitment that the publisher did not receive`), `crates/roym_web/ui/src/reputation/record_card.test.ts`. |
| RP-14 | "Not received" changes no commitment state and no EEP. An `eep-return` whose issuer claimed the delivery still closes the EEP (obligations, option A). | VX-17, OB OQ3 | Unit: `crates/roym_core/src/reputation/tests/not_received.rs` (`a_claimed_unconfirmed_delivery_can_be_listed_and_still_closes_the_eep`). Service: `crates/roym_transaction/src/app/eep_return/tests/resolve.rs` (`resolve_closes_after_a_claimed_unconfirmed_delivery`). |
| **Before Accept** | | | |
| RP-44 | Before Accept, the customer's Hub compares the quote's `home_exchange` with its own `found_at`. It shows "opinions about this deal cannot be published" when there is none, or "opinions will be published at <name>, run by <owner>" when it names another exchange. Whenever the owner that the home exchange reports (`exchange.info.issuer_did`) is the other party, also when the home exchange equals `found_at`, the Hub warns, both before Accept and before writing an opinion or publishing evidence. An as-listed deal whose `found_at` is set and whose quote has no home exchange is not accepted automatically. | VX-52, VX-53 | Service: `crates/roym_transaction/src/app/tests/home_exchange.rs` (`as_listed_auto_accept_needs_the_found_at_exchange_when_there_is_one`), `crates/roym_transaction/src/app/tests/as_listed_terms.rs` (`home_exchange_passes_only_when_it_is_the_enquirys_found_at`). Hub: `crates/roym_web/ui/src/reputation/home_notice.test.ts`, `crates/roym_web/ui/src/screens/home_notice_places.test.ts`, `crates/roym_web/ui/src/screens/found_at.test.ts`. The warning before publishing evidence: `crates/roym_web/ui/src/reputation/outcome_panel.test.ts` (`warns when the other person runs the exchange of the deal`). The warning before writing an opinion: `crates/roym_web/ui/src/reputation/opinion_form.test.ts` (`says who can read a closed opinion when %s`). |
| RP-45 | A quote that answers an EEP demand carries the home exchange of the agreement that issued the EEP. The issuer's node finds it from version 1's cause, following split parts back to the version it holds. The holder's node compares it with the issuing agreement when it holds that agreement, and shows the RP-44 notice. When the two differ, the Hub warns and names the exchange of the issuing agreement, and the demand is not accepted automatically. When the holder does not hold the issuing agreement (a split part or an EEP it received from someone else), the Hub says that it cannot check the exchange. When the issuing agreement had no home exchange, the demand quote has none, and the notice says so (open question 9, decided). | VX-17, VX-52 | Unit: `crates/roym_obligation/src/app/origin/tests.rs`, `crates/roym_transaction/src/app/quote_ops/checks/tests.rs`. Service: `crates/roym_transaction/src/app/tests/eep/demand_home.rs`. Two-node: `crates/substrate/tests/roym_eep_demand_e2e.rs` (`a_demand_quote_names_the_exchange_of_the_issuing_deal`). Hub: `crates/roym_web/ui/src/cards/templates/quote_checks.test.ts`. The notice before Accept: `crates/roym_web/ui/src/screens/home_notice_places.test.ts`. |
| RP-46 | A node sends a `final-proof` only when `opinion-state` shows that the home exchange already holds a write about the agreement from the other party, and the Hub shows that it did. `exchange.report-final` refuses an agreement it holds nothing about (`agreement-unknown`). It runs publish checks 1 to 6 and needs the complete final snapshot (`snapshot-incomplete`). It stores only `final_at` of the sender and the signing time of its final snapshot under the agreement's key, never the presentation, so a second one changes nothing. It counts in no daily record limit, and the times go with the agreement's other records (RP-42). A Service test sends a final proof for an unknown agreement and checks that nothing is stored. | VX-43, ADR-0032 | Service: `crates/roym_exchange/src/app/evidence/tests/report_final.rs`, `crates/roym_exchange/src/app/drive/watches/tests.rs`, `crates/roym_transaction/src/app/tests/outcome/final_proof.rs`. Parity: `crates/roym_web/tests/dual_build_parity/evidence_opinions.rs`. Two-node: `crates/substrate/tests/roym_opinions_e2e.rs` (`a_final_proof_gives_the_party_who_has_not_written_more_time`). The Hub says that the exchange was told: `crates/roym_web/ui/src/reputation/opinion_part.test.ts` (`says that the exchange was told when the other party wrote`). |
| **Opinions** | | | |
| RP-15 | Each party of an agreement can sign one opinion of the other: a text of at most 2 000 bytes and a rating `0`, `1`, `2` or none. It names the agreement and the subject. | VX-42 | Unit: `crates/roym_core/src/reputation/tests/opinion.rs` (`a_rating_is_0_1_2_or_none`, `the_text_limit_counts_bytes`, `the_envelope_subject_is_the_subject_of_the_opinion`). Client: `crates/roym_transaction/src/app/tests/outcome/opinion.rs`. |
| RP-43 | An exchange accepts an opinion only with the checks of RP-4 (with the snapshot optional) and the limits of RP-40. | VX-37, VX-42 | Unit: `crates/roym_core/src/reputation/tests/opinion.rs` (`an_opinion_needs_only_the_two_halves`). Service: `crates/roym_exchange/src/app/evidence/tests/opinions/write.rs` (`the_refusals_come_in_their_order`, `the_members_rule_applies_to_opinions`). Parity: `crates/roym_web/tests/dual_build_parity/evidence_opinions.rs`. |
| RP-16 | An opinion may name one `step` record of the same agreement. The exchange checks that the step names the same agreement. The step's `data` stays hidden. | EX-9 | Unit: `crates/roym_core/src/reputation/tests/opinion.rs` (`a_step_of_the_same_deal_may_be_named`, `a_step_may_not_show_its_data`). Service: `crates/roym_exchange/src/app/evidence/tests/opinions/write.rs` (`an_opinion_of_the_writer_needs_no_report_and_may_name_a_step`). Client: `crates/roym_transaction/src/app/tests/outcome/opinion.rs` (`one_work_step_of_the_deal_can_go_with_an_opinion`). |
| RP-17 | An opinion is accepted only inside its author's writing window, computed from the exchange's receive times by [The windows](#opinions-g2): from the first proof of formation to the end rules there (14 days after that party's own final proof, never after the cap). When the exchange holds no write about the agreement from the other party, an author's first opinion whose carried snapshot is final and was signed more than 14 days before the receive time is refused (`window-closed`). A test sets each time and checks each end exactly, including a deal first uploaded long after it ended, and a first opinion 15 days after the final snapshot. | VX-43 | Unit: `crates/roym_core/src/reputation/tests/windows.rs`. Service: `crates/roym_exchange/src/app/evidence/tests/opinions/windows.rs`. |
| RP-18 | A sealed opinion is shown to nobody. When both opinions are in, or the writing window of the party without one ends, each party can read the other's with a signed `opinion-state` request. The public cannot. All state for one agreement is keyed by the agreement id and the two party DIDs, and an opinion pairs only with the opinion whose author is its subject and whose subject is its author. A Service test signs two receipt halves with the same agreement id between two new keys and checks that no seal opens. `opinion-state` also returns the end of the caller's writing window and what set it. | VX-43 | Service: `crates/roym_exchange/src/app/evidence/tests/opinions/sealed.rs`, `crates/roym_exchange/src/app/evidence/tests/opinions/reveal.rs`, `crates/roym_exchange/src/app/evidence/tests/opinion_state.rs`. Two-node: `crates/substrate/tests/roym_opinions_e2e.rs` (`two_parties_write_read_each_other_and_the_exchange_keeps_it_in_a_backup`). Parity: `crates/roym_web/tests/dual_build_parity/evidence_opinions.rs`. |
| RP-19 | After the reveal, an author can withdraw its opinion or revise it. Every write after the author's first one is a revision and must name the stored record id in `supersedes` (`not-latest`). After a withdrawal, every new write by that author for that agreement is refused (`withdrawn`). A revision may raise a rating or keep it. A lower rating is refused (`rating-lowered`), and none may change only to `2`. The exchange publishes the first version beside the current one, and a revised one carries the label "revised during resolution". | VX-44 | Unit: `crates/roym_core/src/reputation/tests/opinion.rs` (`a_rating_only_goes_up_and_no_rating_only_becomes_the_best`). Service: `crates/roym_exchange/src/app/evidence/tests/opinions/write.rs` (`after_the_reveal_a_rating_is_not_lowered`, `a_published_opinion_takes_no_revision`), `crates/roym_exchange/src/app/evidence/tests/opinions/closing.rs`. Reader: `crates/roym_exchange/src/app/reputation_client/read/tests/opinions.rs` (`a_revision_that_lowered_the_rating_fails`). |
| RP-20 | The resolution window ends 7 days after the reveal, and never earlier than 7 days after `final_at`, the first time the exchange received a complete final snapshot from either party, unless the cap ends it. A test covers a deal where only one party ever sends final proof. From then on every read shows the opinions as published. The state is computed from stored receive times at each read and write, not by the drive. An opinion first received before any final proof carries the label "written before the work ended". When a final proof arrives later and its snapshot was signed before that opinion was received, the label becomes "written <N> days after the work ended", where N counts from that signing time. | VX-44 | Unit: `crates/roym_core/src/reputation/tests/windows.rs`. Service: `crates/roym_exchange/src/app/evidence/tests/opinions/reveal.rs`, `crates/roym_exchange/src/app/evidence/tests/opinions/sealed.rs` (`a_final_proof_moves_the_publication_earlier`). |
| RP-37 | The subject can attach one response to each opinion from the reveal on, kept by agreement and author. It stays after a revision, labelled "written for an earlier version". | VX-40, VX-44 | Service: `crates/roym_exchange/src/app/evidence/tests/opinions/closing.rs` (`an_answer_waits_for_the_reveal`, `an_answer_carries_words_only`). Parity: `crates/roym_web/tests/dual_build_parity/evidence_opinions.rs`. Hub label: `crates/roym_web/ui/src/reputation/opinion_card.test.ts` (`shows the answer and says when it was written for an earlier version`). |
| RP-38 | `exchange.evidence` also returns published opinions, with their first and current versions, responses and withdrawals. It never returns a sealed or revealed opinion. | VX-41, VX-43 | Service: `crates/roym_exchange/src/app/evidence/tests/opinions/read.rs`, `crates/roym_exchange/src/app/evidence/tests/opinions/sealed.rs` (`a_sealed_opinion_is_nowhere_in_what_others_read`). Parity: `crates/roym_web/tests/dual_build_parity/evidence_opinions.rs`. |
| RP-39 | `exchange.counterparty-sets` also counts the parties of published opinions. | Cartel label | Service: `crates/roym_exchange/src/app/evidence/tests/opinions/sealed.rs` (`a_sealed_opinion_is_nowhere_in_what_others_read`), `crates/roym_exchange/src/app/evidence/tests/opinions/remove.rs`. |
| RP-21 | A deal with no home exchange publishes no opinions. Each author keeps its opinion and can show it on request. | VX-53 | Client: `crates/roym_transaction/src/app/tests/outcome/opinion.rs` (`a_deal_with_no_exchange_keeps_the_opinion_until_it_is_deleted`). Showing it on request: `crates/roym_transaction/src/app/tests/contact_send.rs` (`only_a_formed_deal_with_the_person_and_its_opinion_can_go`, `a_kept_opinion_is_signed_again_after_a_restore`); Three nodes: `crates/substrate/tests/roym_contact_questions_e2e.rs`; E2E demo: `crates/substrate/tests/e2e/demo/97-roym-contacts.spec.ts`. |
| RP-22 | Nobody can block an opinion about a real agreement: the subject has no method that removes or hides it at the exchange. | VX-42 | Service: `crates/roym_exchange/src/app/evidence/tests/opinions/sealed.rs` (`a_sealed_opinion_is_nowhere_in_what_others_read`: the other party cannot answer or take back). |
| RP-35 | Both opinions of a deal are paired at the home exchange. Each party sends its own opinion there directly; no exchange relays an opinion ([open question 7](#open-questions)). | VX-52 | Two-node: `crates/substrate/tests/roym_opinions_e2e.rs`. |
| **Contacts (source 2)** | | | |
| RP-23 | A person can ask its contacts about a subject. Each contact gets its own question with a fresh 16-byte salt. The question names the subject only by the hash in [Contact questions](#contact-questions-g3). The subject is never asked about itself. | Source 2 | Unit: `crates/roym_core/src/reputation/tests/contact.rs` (`the_hash_is_the_published_one`, `a_question_needs_the_exact_form_of_each_field`, `the_payloads_use_no_old_role_word`, `a_question_signed_more_than_a_day_ahead_is_refused`). Service: `crates/roym_transaction/src/app/tests/contact_ask.rs` (`a_question_is_stored_sent_and_names_nobody`, `the_owner_the_subject_and_a_stranger_cannot_be_asked`, `one_question_to_a_contact_about_a_person_and_twenty_contacts`); Parity `dual_build_parity/contact_questions.rs` (`scenario_357_a_question_is_asked_and_one_is_filed_parity`). |
| RP-24 | A contact's node answers only a question that came in the conversation it names, signed by the contact on the other side of that conversation, once for each `question_id`. It answers only about the other party of its own formed agreements (never its own DID), and never when the hash matches the asker's own DID. It answers with its own deals and its own opinions only: an opinion only when the home exchange has published it, or when the deal has no home exchange. It never sends others' records. | Source 2, VX-43 | Service: `crates/roym_transaction/src/app/tests/contact_file.rs` (`a_question_of_a_contact_about_a_past_party_waits`, `a_question_is_matched_to_the_person_that_it_asks_about`, `a_card_that_breaks_the_first_two_rules_is_refused`, `a_question_about_the_asker_themself_is_marked`, `a_card_that_comes_again_changes_no_row`), `crates/roym_transaction/src/app/tests/contact_send.rs` (`only_a_formed_deal_with_the_person_and_its_opinion_can_go`, `an_opinion_of_the_exchange_is_offered_and_goes_when_published`, `a_shown_deal_has_both_halves_and_nothing_of_the_quote`, `a_repeat_of_a_sent_item_sends_no_second_card`); Three nodes: `crates/substrate/tests/roym_contact_questions_e2e.rs`; Parity `dual_build_parity/contact_questions.rs` (scenarios 357 to 359); E2E demo: `crates/substrate/tests/e2e/demo/97-roym-contacts.spec.ts`. |
| RP-36 | An answer carries no disclosures and no quote, one deal or one opinion in each card. The asker's node accepts a card only when the contact that got the question signed it, its `question_id` matches, the deal's two parties are that contact and the subject (checked with the proof of formation of RP-4), and an opinion's issuer is that contact. A test covers each rule. | VX-38 | Unit: `crates/roym_core/src/reputation/tests/contact.rs` (`a_shown_deal_is_between_the_contact_and_the_person`, `a_shown_deal_has_no_quote_and_no_other_records`, `a_shown_opinion_is_the_contacts_own_about_the_person`, `a_card_holds_one_thing_and_a_number_that_fits`). Service: `crates/roym_transaction/src/app/tests/contact_accept.rs` (`an_answer_is_checked_stored_and_read_back`, `an_answer_from_somebody_else_or_to_another_question_is_refused`, `an_answer_in_another_chat_than_the_question_is_refused`, `a_deal_of_two_other_people_is_refused`, `a_deal_with_a_failure_record_is_refused`, `a_second_card_for_a_part_or_a_deal_is_kept_and_changes_nothing`, `the_number_of_cards_cannot_change`). |
| RP-25 | A contact's node takes at most 10 questions a day from one asker. No answer is not shown as negative. | Source 2 | Service: `crates/roym_transaction/src/app/tests/contact_ask.rs` (`ten_questions_to_one_contact_a_day`), `crates/roym_transaction/src/app/tests/contact_file.rs` (`one_asker_gets_ten_rows_a_day`). Hub: `crates/roym_web/ui/src/contacts/ask_panel.test.ts` (no answer says nothing about the person). |
| **Source 1 and the view** | | | |
| RP-26 | A participant can send a signed standing card: first agreement time, number of agreements, number of distinct counterparties, and the stated outstanding EEP total per currency. The Hub labels it "stated by the participant" and the total "stated by the issuer, not checked". | OB-27 | Unit: `crates/roym_core/src/reputation/tests/show.rs` (`an_unknown_field_is_refused_in_both_card_payloads`, `the_totals_of_a_standing_card_have_one_form`). Service: `crates/roym_transaction/src/app/tests/show_send.rs` (`a_standing_card_counts_the_formed_deals_on_both_sides`, `a_node_that_cannot_read_its_eeps_states_nothing`, `sixteen_currencies_are_signed_and_seventeen_are_refused`, `with_no_formed_deal_there_is_nothing_to_show`). Two-node: `crates/substrate/tests/roym_shown_records_e2e.rs`. Hub: `crates/roym_web/ui/src/reputation/view_panel.test.ts` (`says who stated the numbers and who chose the deals`). |
| RP-27 | Records a subject shows itself are labelled "chosen by the participant". The reader counts distinct counterparties, and a mutual pair (A reviewed B, B reviewed A) once. | VX-41 | Hub: `crates/roym_web/ui/src/reputation/view_panel.test.ts` (`says who stated the numbers and who chose the deals`, `counts the people of shown deals once, and a publisher of two things once`), `crates/roym_web/ui/src/reputation/reader_labels.test.ts` (`counts two deals with one person once`, `counts a publisher of a record and an opinion once, and not the subject`). |
| RP-28 | The Hub shows the three sources in three labelled columns and opinions apart from evidence. It shows no number that merges them. | VX-41 | Hub: `crates/roym_web/ui/src/reputation/view_panel.test.ts` (`has the three sources under their own headings, and the opinions below`, `keeps the opinion of a contact with that contact, after the deals`, `shows a failed read in its own part only`, `reads at most four exchanges, the one the person was found at first`, `shows a record that two exchanges list once`). Demo: `crates/substrate/tests/e2e/demo/97-roym-contacts.spec.ts`. |
| RP-29 | The Hub shows a warning when source 2 has no answer that holds a deal with the subject, no publisher in source 3 holds a credential from a trusted authority, and source 3 has no checked record or opinion by the reader. | Overview, fake identities | Unit: `crates/roym_web/ui/src/reputation/reader_labels.test.ts` (`shows when nothing was read that the reader trusts`, `is stopped by one answer of a contact`, `is stopped by a publisher with a credential that holds`, `is not stopped by a record that was not checked, even the reader's own`, `waits for every read to end`). Hub: `crates/roym_web/ui/src/reputation/view_panel.test.ts` (`warns when nobody whom the reader trusts stands behind what was read`, `does not warn when a contact showed a deal`), `crates/roym_web/ui/src/reputation/friend_boxes.test.ts` (`count for the trust warning when the reader's own opinion is there`). |
| RP-30 | The Hub shows the closed-group label by the rule in [The reader's labels](#the-readers-labels): at least 5 counted reviewers, and at least 70% of them with most of their other counterparties inside the group. A new shop with five first-time customers shows no label. It is a label only. | Cartel label | Unit: `crates/roym_web/ui/src/reputation/reader_labels.test.ts` (`does not show for five first-time customers`, `does not take exactly half of the others as inside`, `leaves the subject and the reviewer out of every count`, `counts a cut set with the names that it got`). Hub: `crates/roym_web/ui/src/reputation/view_panel.test.ts` (`says that the exchange's list makes a closed group`, `says when the closed group could not be checked`). |
| RP-31 | Each deal in the view shows its `formed_as`; `as-listed-instant` is labelled as a weak signal. So are a deal that became final within 10 minutes of forming, and more than 5 deals with the same counterparty in one day. | AG OQ14 | Unit: `crates/roym_web/ui/src/reputation/deal_lines.test.ts` (how each deal formed, the 10-minute signal, and the same lines on a record, a contact's deal and an opinion), `crates/roym_web/ui/src/reputation/reader_labels.test.ts` (`counts a deal that appears twice once`, `does not add the deals of two days`). Hub: `crates/roym_web/ui/src/reputation/view_panel.test.ts` (`says that many deals were made with one person on one day, over two sources`). |
| RP-32 | A failure counts against the signer of its `commitment-failure`. A `failed` `eep-return` with reason `eep-claimed` counts against the issuer. | OB close-out | Unit: `crates/roym_core/src/reputation/tests/proof.rs` (`a_failure_counts_against_the_signer_of_its_record`, `a_failure_names_nobody_without_a_record_or_against_the_snapshot`), `crates/roym_core/src/presentation/tests/later.rs` (`a_failure_that_does_not_fit_the_deal_is_refused`, and for the `eep-return` sentence `the_receiver_of_an_eep_return_signs_its_failure`). |
| RP-33 | The "no answer" levels of an EEP demand are shown in words, with the level's name and no weight. Levels that need a mailbox receipt are not shown from an exchange in v1. | OB-23, OB-49 | Unit: `crates/roym_web/ui/src/reputation/deal_lines.test.ts` (`is said only once the time to answer had passed`, `is not said when the record or a checked answer holds the decline`). |
| RP-34 | A read of evidence about a subject is forwarded one hop to friend exchanges, and each answer keeps its source exchange and its signatures. Each friend's part gives its total number of records, how many are withdrawn or list `not_received`, and `truncated: true` when it was cut. The Hub then offers a direct read at that exchange. Forwarded searches and forwarded evidence reads share one permit, so at most 2 forwarded calls are open at once. | VX-51 | Unit, what a friend answers: `crates/roym_exchange/src/app/evidence/tests/forward.rs` (`no_friend_is_asked_unless_every_condition_holds`, `friends_get_a_smaller_read_and_their_answers_become_parts`, `a_part_of_too_much_is_unreadable`, `a_cursor_of_either_kind_with_a_visited_list_is_refused`), `crates/roym_exchange/src/app/evidence/tests/part.rs` (`the_totals_count_all_and_more_records_set_the_mark`, `large_opinions_do_not_push_out_the_newest_record_and_keep_their_label`, `a_record_that_is_too_large_alone_is_skipped_and_the_next_one_is_there`), `crates/roym_exchange/src/app/evidence/tests/forward/limits.rs` (`a_search_and_an_evidence_read_share_the_one_start_of_a_step`), `crates/roym_exchange/src/app/evidence/tests/forward/size.rs`. Unit, the reader: `crates/roym_exchange/src/app/reputation_client/read/tests/parts.rs` (`a_part_is_checked_against_its_own_source`, `the_parts_share_the_checks_of_one_call`, `a_question_is_asked_once_and_waits_longer_when_friends_are_asked`). Parity: `crates/roym_web/tests/dual_build_parity/read_evidence_friends.rs` (`scenario_363_an_evidence_read_passed_on_to_a_friend_parity`, `the_largest_page_with_four_full_parts_is_checked_within_the_limits`), `crates/roym_web/tests/dual_build_parity/exchange_forward.rs` (`a_burst_of_searches_and_reads_waits_for_a_slow_friend_in_at_most_two_batches`). Two-node: `crates/substrate/tests/roym_friend_exchanges_e2e.rs` (`a_record_at_a_friend_reaches_the_reader_with_its_source`). Hub: `crates/roym_web/ui/src/reputation/friend_boxes.test.ts`. Demo: `crates/substrate/tests/e2e/demo/96-roym-evidence.spec.ts`. |

## Design

### Facts checked in the code

Checked on `main` at `1cb8ffe2` (after M08F slice F5 merged).

1. **Visible and hidden fields.** Fixed per record in [disclosure.rs:59-125](../../../../crates/roym_core/src/disclosure.rs#L59). ADR-0032 lists them.
2. **Presentations.** `Presentation { presentation_version: 1, records, disclosures }`, at most 64 records of at most 128 KiB each ([presentation/types.rs:16-28](../../../../crates/roym_core/src/presentation/types.rs#L16)). The verified view shows the parties, the currency, `formed_as`, each record's signer and signing time, and each commitment's state, reason and `claimed` ([types.rs:33-80](../../../../crates/roym_core/src/presentation/types.rs#L33)).
3. **What a presentation can hold.** Quote, agreement receipt, progress snapshot, payment request, payment acknowledgement and fulfilment receipt ([verify.rs:27](../../../../crates/roym_core/src/presentation/verify.rs#L27), [present_ops.rs:128](../../../../crates/roym_transaction/src/app/present_ops.rs#L128)). Not `commitment-failure`, `step` or EEP records.
4. **`deal.present`** takes `show` paths and adds their disclosures with no grant check ([present_ops.rs:70](../../../../crates/roym_transaction/src/app/present_ops.rs#L70)). Transaction methods are local only. No Hub screen calls it.
5. **Commitment states.** `promised`, `payment-requested`, `claimed`, `fulfilled`, `acknowledged`, `issued`, `closed`, `reinstated`, `ended-unconfirmed`, `failed`, `cancelled` ([transition.rs:20](../../../../crates/roym_core/src/deal/transition.rs#L20)); the final ones in [transition.rs:68](../../../../crates/roym_core/src/deal/transition.rs#L68). A progress row holds `state`, `reason`, `claimed` and `halves` ([progress.rs:68](../../../../crates/roym_core/src/progress.rs#L68)).
6. **Settlement records.** A `fulfilment-receipt` has a `role`, giver (a claim) or receiver (a confirmation) ([fulfilment.rs:58](../../../../crates/roym_core/src/fulfilment.rs#L58)). No record lets a receiver say "not received".
7. **`commitment-failure`** has the reasons `reservation-lost` and `eep-claimed` ([commitment_failure.rs:38](../../../../crates/roym_core/src/commitment_failure.rs#L38)).
8. **EEP resolution.** `resolve` reinstates when an issuer-given commitment ended unconfirmed and not claimed, and closes otherwise ([eep/resolve.rs:33](../../../../crates/roym_core/src/eep/resolve.rs#L33)). This is option A of the obligations document.
9. **EEP records** are plain: `face_value_minor`, `holder_did`, `cause` and the rest are visible ([eep.rs:126](../../../../crates/roym_core/src/eep.rs#L126)).
10. **The home exchange.** `DealTerms.home_exchange` is visible and must be a `did:key` ([deal.rs:203](../../../../crates/roym_core/src/deal.rs#L203), [deal.rs:378](../../../../crates/roym_core/src/deal.rs#L378)). It is the routing id of the exchange's `exchange` service. For an enquiry, the node copies `found_at` only when `exchange.published-to` shows the offering published there ([quote_ops/home.rs:30](../../../../crates/roym_transaction/src/app/quote_ops/home.rs#L30)). For a bid, the bidder's input is kept. For a demand, it is `None` ([quote_ops.rs:219-233](../../../../crates/roym_transaction/src/app/quote_ops.rs#L219)). For an as-listed deal, `same_terms` accepts a quote with no home exchange without a word ([accept.rs:145](../../../../crates/roym_transaction/src/app/as_listed_ops/accept.rs#L145)).
11. **The exchange's wire table** is `exchange.search` and `exchange.info` (`Open`), and `exchange.publish`, `exchange.forward-want` and `exchange.forwarded-match` (`VerifiedOnly`; the last two answer only a friend) ([api.rs:48](../../../../crates/roym_exchange/src/api.rs#L48)). Every verified wire call takes a slot, 600 an hour for each caller ([app.rs:214](../../../../crates/roym_exchange/src/app.rs#L214)). A search that a friend passes on is counted apart, by the minute ([api.rs:41](../../../../crates/roym_exchange/src/api.rs#L41)).
12. **Counterparties.** `transaction.counterparties { limit? }` returns distinct counterparty DIDs, newest first, 200 by default and at most 500, including deals that never formed ([counterparties.rs:11](../../../../crates/roym_transaction/src/app/counterparties.rs#L11)).
13. **Contacts** are added by hand: `ContactUpsertInput { person_did, profile_envelope, display_name, conversation_address, favourite }` ([contacts.rs:29](../../../../crates/roym_profile/src/app/contacts.rs#L29)).
14. **The step record** names the agreement, the commitment, the extension and `step_type`. Its `data` is hidden ([step.rs:96](../../../../crates/roym_core/src/step.rs#L96)).
15. **Service edges.** `transaction` depends on `conversation`, `scheduling`, `catalog`, `obligation` and `exchange` ([roym.toml:87](../../../../crates/roym_core/app/roym.toml#L87)). `profile` depends on nothing. `transaction.drive` wakes on new conversation messages and reads them with `conversation.list` ([drive.rs:179](../../../../crates/roym_transaction/src/app/drive.rs#L179)).
16. **No standing card** exists. `obligation.outstanding` gives the owner its outstanding totals ([router.rs:135](../../../../crates/roym_core/src/router.rs#L135)).
17. **No category in the terms.** `DealTerms` has none ([deal.rs:199](../../../../crates/roym_core/src/deal.rs#L199)). Intents carry up to 8 codes; the base taxonomy has 14 top-level codes with children ([intent.rs:195-200](../../../../crates/roym_core/src/intent.rs#L195), [taxonomy/base.json](../../../../crates/roym_core/taxonomy/base.json)).
18. **The verified caller is a service.** `VerifiedOnly` admits a caller whose DID "names the calling service's node, never a person" ([admit.rs:56](../../../../crates/roym_core/src/admit.rs#L56)). A guest cannot read an on-behalf proof (ADR-0016, Amendment 3).
19. **Presentation checks today.** A quote alone, or the quote author's receipt half alone, verifies ([verify.rs:429-452](../../../../crates/roym_core/src/presentation/verify.rs#L429)). A snapshot signed by the counterparty verifies, marked `WriterCheck::NotChecked` ([verify.rs:620](../../../../crates/roym_core/src/presentation/verify.rs#L620)). A snapshot may leave commitments out ([verify.rs:526](../../../../crates/roym_core/src/presentation/verify.rs#L526)). A signing time in the past is not refused.
20. **Sizes.** An envelope payload is at most 64 KiB ([envelope.rs:7](../../../../crates/signed_record/src/envelope.rs#L7)). A card body is at most 160 KiB, and a card over 13 KiB goes by pending direct delivery, not through a mailbox ([card.rs:41](../../../../crates/roym_core/src/card.rs#L41)). A deal has at most 16 commitments.
21. **Retention.** An exchange's `retention_secs` is between 3 600 seconds and 5 years ([exchange.rs:20](../../../../crates/roym_core/src/exchange.rs#L20)). Anonymous calls take no wire slot ([forward_search.rs:221](../../../../crates/roym_exchange/src/app/forward_search.rs#L221)).

### Where it runs

| Part | Service | Why there |
| --- | --- | --- |
| Building presentations, evidence records, opinions, responses, withdrawals and the standing card (signing) | `transaction` | It holds the deal records and already signs them. |
| Sending them to the home exchange, with a queue and retries | `exchange`, client half | It already calls other nodes' exchanges (`CallTarget::Service`). `transaction` calls it as a sibling and passes the signed envelope and the home exchange, because `exchange` cannot read deals: `transaction` depends on `exchange`, so the reverse edge would make a cycle. |
| Storing evidence, opinions, responses, withdrawals; the windows; exchange receipts | `exchange`, server half, at the home exchange | Only one place can pair both opinions (overview). |
| The record checks (proof of formation, the writer's snapshot, `not_received`, EEP records, the windows from stored times) | `roym_core`, pure functions | `transaction`, `exchange` and the asker's node share them, in both builds. |
| Contact questions and answers | `transaction`, over `conversation` cards | Its drive already reads new conversation messages. It gains a `depends_on` edge to `profile`, to check that an asker is a contact. `profile` depends on nothing, so no cycle forms. |
| The three-source view, the labels | the Hub (`crates/roym_web/ui`) | The reader's own node judges (overview, principle 3). |

### Records

All are signed through the `signing` host interface with the person's delegated key, as deal records are, except the exchange receipt, which the exchange signs. Each new type is added to `RECORD_TYPES` at version 1 ([record.rs:19](../../../../crates/roym_core/src/record.rs#L19)).

```text
evidence {                          // signed by the publisher
  agreement:      string            // rec_…
  subject_did:    did:key
  home_exchange:  did:key           // must equal the deal's
  presentation:   Presentation      // both receipt halves, the snapshot, at most one
                                    // settlement record and one commitment-failure per
                                    // commitment; no step, no quote, no disclosures
  eep_records:    [envelope]        // 0..=8; EEP versions, and demands and declines with no text
  not_received:   [commitment_id]   // 0..=16; the subject's commitments the publisher did not get
  supersedes:     record_id?        // a replacement names the stored record
}
opinion {                           // signed by its author, one of the two parties
  agreement, subject_did, home_exchange?
  rating:         0 | 1 | 2 | null
  text:           LocalText         // ≤ 2 000 bytes
  step:           envelope?         // one `step` record of the same agreement
  supersedes:     record_id?        // a revision names the version it replaces
  presentation:   Presentation      // both receipt halves and, if the author has one, the latest snapshot
}
response {                          // signed by the subject
  agreement:      string
  target:         "evidence" | "opinion"
  author_did:     did:key           // the publisher or the opinion's author
  text:           LocalText         // ≤ 2 000 bytes
  records:        [envelope]        // 0..=16; the subject's own settlement records of this agreement,
                                    // or the author's signed confirmation, or a later writer
                                    // snapshot, or a commitment-failure (one per commitment);
                                    // no step, no disclosures
  supersedes:     record_id?        // a replacement names the stored response
  eep_records:    [envelope]        // 0..=8; the subject's EEP versions of this agreement, and the
                                    // subject's declines with no text, each with its demand
}
final-proof {                       // signed by a party; sent only when the exchange already knows the deal (RP-46)
  agreement, home_exchange:  did:key
  presentation:   Presentation      // both receipt halves and the complete final snapshot
}
withdrawal {                        // signed by the publisher or the author
  agreement:      string
  target:         "evidence" | "opinion"
  label:          "settled-otherwise" | "forgiven" | "complaint-withdrawn"
}
opinion-state-request {             // signed by one party; read only
  agreement_key:  hex               // lower-hex sha256(UTF-8 agreement id ‖ UTF-8 asker DID)
  exchange:       did:key
  caller:         did:key           // the routing id of the service that sends the request
  issued_at_secs: u64               // refused 5 minutes later
}
exchange-receipt {                  // signed by the home exchange
  record_id, subject_did, agreement, received_at_secs, exchange: did:key
}
reputation-question {               // a card, signed by the asker
  question_id, conversation, salt, subject_hash, expires_at_secs
}
reputation-answer {                 // a card, signed by the contact; one deal or one opinion per card
  question_id, part: u32, of: u32
  presentation:   Presentation?     // both receipt halves and the snapshot
  opinion:        envelope?         // a published opinion, or one of a deal with no home exchange
}
standing-card {                     // signed by the participant
  first_agreement_at_secs, agreements, distinct_counterparties
  outstanding:    [{ currency, total_minor }]   // stated by the issuer
}
```

- **The person is the envelope's issuer.** On the wire, a verified caller is the routing id of the calling service, "never a person" ([admit.rs:56](../../../../crates/roym_core/src/admit.rs#L56)). So every write names its person by the envelope's issuer, as `exchange.publish` does. The verified caller only pays the wire slot. An on-behalf proof plays no part: a guest cannot read it (ADR-0016, Amendment 3). This does not narrow the `on_behalf` trust rule, which is about who may present such a proof, not about this check. Because any caller can send an old envelope again, these rules hold for every write (evidence, response, withdrawal, opinion): the same envelope is a no-op that uses no daily budget; a replacement must name the stored record id in `supersedes` (`not-latest`); a replaced record id is refused for ever (`superseded`); a second withdrawal is a no-op.
- **Responses and withdrawals point at an agreement and an author**, not at a record id. So they survive a replacement or a revision.
- **The key of all state for one agreement** is the agreement id and the two party DIDs. The agreement id is the quote's record id, and the quote is left out, so nothing else ties an id to its two signers: any two keys can sign receipt halves with any id. An opinion pairs only with the opinion whose author is its subject and whose subject is its author. `seen_at` is kept under the same key and never removed by retention.
- **`category`** is added to the visible part of `DealTerms` and `SignedTerms`, and to `TERMS_SET.visible` ([disclosure.rs:59](../../../../crates/roym_core/src/disclosure.rs#L59)) (ADR-0032, decision 6). One function in `roym_core` gives the category of an intent: it reads the intent's first category, walks up the base taxonomy to the top-level code, and gives `None` if the code is not in the base taxonomy. Every path that builds terms calls it: `quote_ops` for an enquiry and a bid, the demand path (the demand names its intent), and `as_listed::terms_from_offering`. The customer's node builds the same as-listed terms and compares them with `same_terms`, so both sides must call the same function. A receiving node that holds the intent compares the value and shows a warning when it differs (RP-3).
- **Card types.** `reputation-question` and `reputation-answer` join `CARD_TYPES` at version 1 ([card.rs:11](../../../../crates/roym_core/src/card.rs#L11)).
- **Why the evidence record holds no opinion.** The overview's evidence record "holds an optional opinion". An opinion is sealed and evidence is not, so one record cannot hold both. They are separate records (see [Deviations](#deviations)).

### Size

The cap is the envelope payload limit, 64 KiB ([envelope.rs:7](../../../../crates/signed_record/src/envelope.rs#L7); [open question 1](#open-questions)). The review measured real signed records (bytes of the payload):

| Commitments | Two receipt halves + snapshot | + quote | + two settlement halves for each commitment | + 2 EEP versions |
| --- | --- | --- | --- | --- |
| 1 | 6 147 | 8 290 | 10 777 | 13 638 |
| 4 | 10 347 | 14 311 | 24 259 | 27 120 |
| 8 | 15 947 | 22 339 | 42 235 | 45 096 |
| 16 | 27 168 | 38 423 | 78 229, refused | 81 090, refused |

So the node builds the smallest record that proves the outcome: both receipt halves, the snapshot, and **at most one settlement record for each commitment**. It picks the receiver's confirmation when there is one, else the giver's claim. A settlement half is about 1 250 bytes, so a 16-commitment deal needs about 47 KB, and up to 8 EEP records fit beside it. If a record is still over the limit, the node leaves out EEP records and the Hub says which. An opinion carries only the two halves and the snapshot (27 168 bytes at 16 commitments). A unit test (`crates/roym_core/src/reputation/tests/size.rs`) signs a 16-commitment evidence payload with one confirmation for each commitment and checks that it fits. It measures 47 094 bytes, 58 845 bytes with 8 EEP versions, and 61 245 bytes with 16 failures, which leaves about 4 300 bytes under the limit.

### Presentations that carry more records

G1a extends `roym_core::presentation` and `deal.present`:

- `commitment-failure`, checked against a commitment of the deal. Its signer is the party a failure counts against (RP-32).
- `step`, checked against the deal; its `data` stays hidden.
- EEP records travel in the evidence record's `eep_records`, not in the presentation, because they are about an EEP, not about a deal. The exchange checks each one with the existing pure checks of the obligations module. It ties a version to the deal by the version's `cause`: `issued`, `returned` and `reinstated` name the agreement and the commitment. The signer of the version writes the `cause`, so the parties are compared too: the version's issuer and holder are the two parties of the deal, in the roles of that commitment (an `eep-issue` is given by the issuer, an `eep-return` by the holder). The commitment's `eep` field is hidden, so it is not used. A demand is accepted only when such a version in the same record gives its `eep_id`, the version's holder signed it, and it names the version's issuer. A decline is accepted only when it answers a demand in the same record and that demand's issuer signed it. Demands and declines are accepted only with no `note` or `reason`, because those are free texts the other party wrote (ADR-0032, decision 5).
- **Mailbox `stored` receipts are not carried in v1.** Proof that a stored receipt covers a demand is a `DepositProof` ([proof.rs](../../../../crates/mailbox_format/src/proof.rs)), not an envelope. It holds the message's plaintext, and it is checked by the host interface `syneroym:signing/deposit-proofs`, which only `obligation` imports. So a third person sees only the levels it can check from signed records (RP-33). This is a backlog row.
- `deal.present` keeps its `show` input, but the Hub never passes it. The exchange and the contact answer refuse disclosures anyway (RP-1, RP-36).

**The proof checks** are one pure function in `roym_core`, used by the exchange and by the asker's node. Today a presentation with only a quote verifies, and so does one with only the quote author's receipt half ([verify.rs:429-452](../../../../crates/roym_core/src/presentation/verify.rs#L429)). A snapshot signed by the counterparty is accepted and marked only `WriterCheck::NotChecked` ([verify.rs:620](../../../../crates/roym_core/src/presentation/verify.rs#L620)). A snapshot that leaves commitments out verifies, because only extra ones are refused ([verify.rs:526](../../../../crates/roym_core/src/presentation/verify.rs#L526)). The new checks, on top of `verify`:

1. Both receipt halves are present, one signed by each party, over the same agreement and the same terms (`agreement-not-proved`).
2. No quote (`quote-not-allowed`).
3. When a snapshot is present: its writer check is `Checked` (`snapshot-not-writer`), it lists every commitment of the terms (`snapshot-incomplete`), and its state is not `not-formed` (`agreement-not-proved`).

A commitment state in the snapshot is the writer's report at the snapshot's signing time. It is a fact only where a signed settlement half or EEP version supports it. The view says so for every state (RP-13).

### "Not received" as evidence

This answers agreements open question 15 and obligations open question 3. Option A of the obligations document stays: a delivery the issuer claimed closes the EEP, even if the holder never confirms it. Option C (reinstate on a signed "not received") is rejected (see [Rejected options](#rejected-options)).

- **Where it lives.** "Not received" is the `not_received` field of the publisher's evidence record. There is no separate record and no separate action. The Hub's "Publish the outcome" form shows a checkbox "I did not receive this" beside each of the subject's commitments that RP-12 allows.
- **Who.** The publisher is always the other party of the deal. So for each commitment that the subject gives, the publisher is the receiver.
- **How far the writer can block it.** The writer signs the snapshot. A giver who is also the writer could write `fulfilled` with no receiver half, leave the state at `promised`, never send a snapshot, or mark its own commitment `cancelled`. RP-12's cases (b) to (d) let the receiver say "not received" in each case. For a commitment that is still `promised`, or with no snapshot, the receiver must wait 30 days after the deal formed, because no track ends earlier; the reader then sees "the writer's report says promised" beside it. A receiver who is the writer could leave the giver's claim out of the snapshot. The giver then answers with a response that carries its signed claim (RP-8, RP-13).
- **No state change.** The deal's commitment states, the progress snapshot and `eep::resolve` do not change. M08C and M08E code is not touched.
- **What a reader sees.** The commitment is shown as disputed, with each side's statement and whether it is signed (RP-13). A dispute is not a failure of either party.
- **The weak point.** An issuer that claims a delivery it did not make still gets the EEP closed. The holder loses the EEP's value, and its only remedy is the visible dispute. An issuer gives EEPs to many people and its EEPs are worth something only while people trust it, so a visible dispute costs it more than the EEP is worth to it. Reinstating on a dispute is a backlog row.

### Evidence at the home exchange (G1b)

**Wire methods** added to `exchange`. Every write names its person by the envelope's issuer ([Records](#records)).

| Method | Rule | What it does |
| --- | --- | --- |
| `exchange.publish-evidence { envelope }` | `VerifiedOnly` | stores an evidence record; returns an exchange receipt (RP-1, RP-4 to RP-6, RP-40, RP-41) |
| `exchange.respond { envelope }` | `VerifiedOnly`; the issuer is the subject | stores or replaces a response (RP-8, RP-37) |
| `exchange.withdraw { envelope }` | `VerifiedOnly`; the issuer is the publisher or the author | stores a withdrawal (RP-9) |
| `exchange.evidence { subject_did, cursor?, limit?, hops?, budget_ms?, visited? }` | `Open` | the evidence read: 20 a page by default, at most 50, within 768 KiB (RP-10, RP-38). Anonymous callers take no slot, as for search. |
| `exchange.counterparty-sets { dids }` | `VerifiedOnly` | at most 20 DIDs, at most 100 counterparties for each (RP-11). Not `Open`: ADR-0032 decision 3 accepts that one deal shows a DID, not that anyone reads the whole trade graph anonymously. |

**Checks on `publish-evidence`**, in this order, each with `-32602` and a `data.code`:

1. The envelope verifies. The same envelope already stored is a no-op that returns the stored exchange receipt.
2. The presentation carries no disclosure (`disclosure-not-allowed`) and no quote (`quote-not-allowed`).
3. The proof checks above pass (`agreement-not-proved`, `snapshot-not-writer`, `snapshot-incomplete`). A publisher that is the writer must include its snapshot (`snapshot-missing`).
4. The deal's `home_exchange` is this exchange's routing id (`not-home-exchange`).
5. The issuer is one party of the deal and `subject_did` is the other (`not-a-party`).
6. One of the two parties holds, or held within the last `MAX_RETENTION_SECS` (5 years), a publication at this exchange (`no-publication-here`). The exchange keeps a small `publishers` collection (issuer DID, last publication time) for this, for that time, so an EEP redeemed long after its issuer stopped listing still passes. `publication_log` cannot serve, because it is keyed by the calling service and is pruned.
7. At most one settlement record and one `commitment-failure` for each commitment (`too-many-records`), no `step` (`record-not-allowed`), and `eep_records` each verify and relate to the deal (`eep-record-unrelated`, `eep-record-has-text`).
8. Each `not_received` id meets RP-12 (`not-received-invalid`).
9. The replacement rules of RP-5 (`not-latest`, `superseded`, `older-record`, `withdrawn`) and the removal marker of RP-42 (`already-removed`).
10. The limits of RP-40 (`rate-limited`, `store-full`).
11. If the exchange's `evidence_members_only` setting is on, the publisher must be a member of a listed authority (`members-only`). The default is off: a customer need not be a member to review a member (overview).

**The home exchange rule.** The overview says "the subject must be listed on that exchange". This document replaces it with "the exchange is the deal's home exchange, and one party has a publication there" (check 6). In a Want-Bid deal, the bidder is often not listed at the wanter's exchange, but the wanter published its want there, so the deal passes. Check 6 is also a gate against spam: any `did:key` can be named as a home exchange, and that exchange never agreed to it. Without the gate, two free identities could fill any exchange. The home exchange is set when the deal forms, so neither party can choose a friendlier exchange later. A party can choose one before, by listing on an exchange it runs (known limits).

**Exchange receipts.** For every write it accepts, the exchange signs an `exchange-receipt` and returns it (RP-41). It signs as its other records are signed, with the exchange owner's delegated key (the `signing` host interface), not with the routing id. The author's node stores the `issuer_did` that `exchange.info` gave just before the write, and keeps both with the record's id. An author whose record does not appear can show the receipt. It convinces a person who trusts that `exchange.info` link; the exchange reports it about itself.

**Retention** (RP-42). An evidence record is removed `retention_secs` after its first acceptance, a published opinion `retention_secs` after its publication. A response or a withdrawal does not extend it. `retention_secs` may be as low as 3 600 seconds ([exchange.rs:20](../../../../crates/roym_core/src/exchange.rs#L20)), so sealed and revealed opinions are never removed by retention. A removed record leaves a marker (agreement, publisher or author) that refuses the same record again, kept for `MAX_RETENTION_SECS`.

**Removing a flood.** `exchange.remove-signer { signer_dids }` is a local owner method. It removes every record that each listed signer (up to 100) wrote at this exchange, and leaves a marker "removed by the exchange's owner", with the time, that every read shows. The marker refuses every later write of that signer here, so the same records cannot come back (`signer-removed`). An owner who removes a real reviewer is then seen doing so (RP-40). There is no removal of all records about one subject: it would also remove the subject's honest reviewers with one call. The owner finds the flooding signers in that subject's `exchange.evidence`.

**Credential labels.** The exchange attaches the publisher's `memberships` pairs from its status cache, by the same code that `exchange.search` uses. A publisher with no row gets an empty list. The Hub labels each record against the reader's own trusted authorities (RP-7). A publisher with a credential from an authority this exchange does not list shows as "no credential" here. This is a known limit.

### The local side (G1b, G2)

Local methods, each with a row in the router's `exchange.*` or `transaction.*` table ([router.rs](../../../../crates/roym_core/src/router.rs)):

| Method | Service, caller | What it does |
| --- | --- | --- |
| `transaction.publish-outcome { agreement, not_received? }` | `transaction`, owner | builds and signs the evidence record, then queues it |
| `transaction.write-opinion { agreement, rating, text, step? }` | `transaction`, owner | signs an opinion or a revision, then queues it |
| `transaction.respond { agreement, target, author_did, text, records?, declines? }` | `transaction`, owner | signs a response, then queues it |
| `transaction.withdraw { agreement, target, label }` | `transaction`, owner | signs a withdrawal, then queues it |
| `transaction.opinion-state { agreement }` | `transaction`, owner | signs an `opinion-state-request` and reads the state through `exchange.read-opinion-state` |
| `exchange.send-reputation { envelope, home_exchange }` | `exchange` client half, sibling only (`Caller::Internal`) | adds the envelope to a `reputation_sends` queue |
| `exchange.read-opinion-state { request, home_exchange }` | `exchange` client half, sibling only | calls the home exchange's `exchange.opinion-state` |
| `exchange.read-evidence { exchange, subject_did, cursor?, hops?, record_ids? }` | `exchange` client half, owner | calls `exchange.evidence` at another exchange, like `exchange.shop-call`, and checks the envelopes (below) |
| `exchange.read-counterparty-sets { exchange, dids }` | `exchange` client half, owner | calls `exchange.counterparty-sets` at another exchange |
| `exchange.reputation-sends` | `exchange`, owner | the queued and stopped sends, for the Hub |
| `exchange.remove-signer { signer_dids }` | `exchange`, owner | removes the records of up to 100 signers at this exchange, with a visible marker that refuses their later writes |

**Automatic final proof.** When a deal with a home exchange becomes final (every commitment final), the party's node asks `opinion-state`. **The one schedule:** the first ask comes after a random delay of up to one day, so that the two parties' asks do not start at the same moment. On an exchange with few asks, the times can still suggest a pair; this is a known limit. Then it asks once a day for 14 days, then once a week until the cap. After its own final proof, it asks once a day until its window ends. The request does not carry the agreement id. It carries `agreement_key`, a hash of the agreement id and the asker's DID. For every agreement it stores, the exchange keeps this value for both parties, so it can answer. The two parties' requests about one deal carry different values, so the exchange cannot pair them by their content without already holding the deal. When the answer shows that the exchange already holds a write about the deal from the other party, the node signs a `final-proof` with the complete final snapshot and queues it, and the Hub says: "<name> wrote about this deal at <exchange>. Roym told the exchange that the deal ended. Your window to write ends on <date>." The exchange then already holds the two DIDs and the category from that write; the final proof adds only the final states. When the exchange holds nothing, the node sends nothing, so a deal nobody writes about never reaches the exchange (RP-46). A changed exchange can log the requests: it then learns that a DID asks about some deal, and how many. This is stated.

**The send queue.** `reputation_sends` keeps each signed envelope until the exchange accepts or refuses it. `exchange.drive` sends it with one direct call to the home exchange, at most 2 calls in one drive. Every write answers the same envelope with its stored exchange receipt, or with its refusal code, so the call can be repeated safely. No write is in `QUEUED_WIRE`, and `exchange.report-final` goes the same way. A failed call and the refusals `rate-limited` and `retry-later` are tried again, after 1 minute and then with growing pauses up to 6 hours, for 30 days. Every other code stops the send, and `window-closed` stops it at once. The drive stores the receipt or the `data.code`, and `transaction` reads it with a sibling call to `exchange.reputation-sends`. When the home exchange is this node, the write is applied in the process. The Hub shows "waiting to send" for a waiting record and the refusal code for a stopped one.

**Checking what is read.** One `exchange.read-evidence` call checks at most 560 signed records, membership records included. This is about the work of the 70 results that one `exchange.find` checks (EM-19). The G1b build measures it, and lowers the number if a full page uses more than 70% of the instruction limit of one WASM call. Records past that show as "not checked yet". Opening one calls `exchange.read-evidence` again with its `record_ids`, which checks those records. A worst-case test on the WASM build reads a full page of 16-commitment records, as EM-19 has. Measured on 2026-12-28: the largest page that an exchange serves (7 records, 399 signatures) needs about 3.0 billion instructions, of the 10 billion that one WASM call has. A page of about 500 signatures needed between 3.0 and 3.5 billion, so 560 use about 40%.

### Opinions (G2)

**Wire methods** added to `exchange`:

| Method | Rule | What it does |
| --- | --- | --- |
| `exchange.write-opinion { envelope }` | `VerifiedOnly`; the issuer is the author | stores a sealed opinion or a revision; returns an exchange receipt (RP-15 to RP-19, RP-43) |
| `exchange.report-final { envelope }` | `VerifiedOnly`; the issuer is a party | stores a `final-proof`; returns an exchange receipt. It needs no opinion. |
| `exchange.opinion-state { request }` | `VerifiedOnly` | `unknown` when the exchange holds nothing about the agreement; else `sealed`, `revealed` with the other's opinion, or `published`, whether the other party wrote, and the end of the caller's writing window with what set it (its own final proof or the cap), also while sealed. The request is an `opinion-state-request` signed by a party. Its `caller` must equal the verified caller, and it is refused 5 minutes after `issued_at_secs` (`request-expired`). The model is `eep-holdings-request`. |

The answer says that the other party wrote, not what it wrote. The node asks on the one schedule of [Automatic final proof](#the-local-side-g1b-g2), so the Hub can show "less than 2 days left" (RP-18).

**Times.** All times are the home exchange's receive times, never signing times, with two exceptions: the deal date (`formed_at`, below), and the signing time of a final snapshot, which the first-opinion rule and the "written <N> days after" label use. A signing time can be in the past by any amount: the verifier refuses only a future one. All are kept under the agreement's key (the agreement id and the two party DIDs).

- `seen_at`: the first time the exchange received a proof of formation of the agreement, in any write.
- `formed_at`: the later of the two receipt halves' signing times. A party cannot move it earlier than its own half, so neither party can shorten the other's window with it. Each opinion is shown with this date.
- `final_at(X)`, for party X: the first time the exchange received from X a complete snapshot, signed by the writer, in which every commitment is final (in a `final-proof`, an opinion or an evidence record). For the writer, it is also the first time the exchange received such a snapshot from anyone, because the writer signed it.
- `final_at`: the first time the exchange received a complete final snapshot from either party.
- The cap: the earlier of `seen_at` and `formed_at`, plus 365 days ([open question 8](#open-questions)). So a deal first uploaded years after it formed has no open window.

**The windows:**

1. **Writing window of party X.** From `seen_at` to the earlier of `final_at(X)` + 14 days and the cap (RP-17). A send after it is refused (`window-closed`). Only X's own final proof, or the writer's own snapshot for the writer, ends it before the cap. So a writer that signs a false final snapshot cannot end the other party's window: that party's node is not final, sends no final proof, and can still write when the work fails. **The first opinion** has one more rule: when the exchange holds no write from the other party, it refuses an author's first opinion whose carried snapshot is final and was signed more than 14 days earlier. A later revision is never refused for this. The Hub offers the first write only for 14 days after the signing time of its final snapshot, the same time the exchange counts from, so a node that was offline sees the true end. So when nobody writes in time, nobody can write a year later.
2. **Reveal.** When both opinions are in, or when the writing window of the party with no opinion ends, with at least one opinion in. Then each party can read the other's with `opinion-state`. The public sees nothing (RP-18).
3. **Resolution window.** It ends 7 days after the reveal, and never earlier than `final_at` + 7 days, unless the cap + 7 days ends it first (RP-20). With no final proof at all, it ends at the cap + 7 days. An author can withdraw, or send a revision with `supersedes`. A revision may raise a rating or keep it. A lower rating is refused (`rating-lowered`), and none may change only to `2`: a change from none to `0` or `1` after reading the other opinion would be a revenge rating (RP-19). The subject can write a response (RP-37).
4. **Published.** From the end of the resolution window, every read shows the current version, the first version, and their responses. A revised one carries the label "revised during resolution". An opinion first received before any final proof carries "written before the work ended", which becomes "written <N> days after the work ended" by the rule of RP-20. After that, a revision is refused (`opinion-published`). A response and a withdrawal stay possible.

**The longest delay.** With honest nodes, a sealed opinion waits until the other party's node sees it (at most 7 days after the write, or after that party's deal is final, whichever is later), then 14 days, then 7. With a changed node that sends no final proof, or a writer that sends no final snapshot, it waits until the cap and then 7 days more. This is stated in the known limits.

**State, not a timer.** The state of an opinion is computed from the stored receive times at each read and write. The drive only cleans up and records events: it has a 5-second timeout and a 3-second work budget, and it can be late.

| State | Revision (must name the stored id) | Response by the subject | Withdrawal by the author | Who can read it |
| --- | --- | --- | --- | --- |
| sealed | a replacement, with no rating rule; nobody has read it | refused | the opinion is removed; nothing is published | nobody |
| revealed | by the rating rules | accepted | accepted; shown with its label after publication | the two parties |
| published | refused (`opinion-published`) | accepted | accepted; stays visible with its label | anyone |
| withdrawn | refused, and so is every new opinion by that author for that agreement (`withdrawn`) | accepted; it stays | a no-op | as before the withdrawal, with its label |

14 and 7 days are first values to tune, as in the overview.

**Through a friend.** The overview lets a party send its opinion to its own exchange, which forwards it one hop if it is a friend of the home exchange. F5 built friends, but this design adds no relay: every opinion goes to the home exchange directly ([open question 7](#open-questions)), through the send queue.

**Showing an opinion elsewhere.** The Hub offers no action to forward the other party's opinion, and it warns an author who shows its own opinion in chat before it is published.

**Translation.** The opinion text gets the opinion hook point for machine translation (backlog, "Translation hook point for opinions").

### Contact questions (G3)

**The question.** The Hub's view has "Ask my contacts". The asker's `transaction` sends a `reputation-question` card to each contact that has a conversation address, at most 20 contacts, never to the subject itself. Each contact gets its own `question_id` and its own fresh salt, so two contacts cannot tell that they got the same question. The question names the conversation it is sent in, as other cards do.

- `salt`: 16 random bytes, written as 32 lower-case hex characters.
- `subject_hash`: SHA-256 of the 16 salt bytes followed by the UTF-8 bytes of the subject's DID string, written as lower-case hex. The DID is the `did:key:h…` form (z-base-32), exactly as in the records; it is the only form this product makes ([substrate.rs:146](../../../../crates/identity/src/substrate.rs#L146)).
- Test vector: salt `000102030405060708090a0b0c0d0e0f` and DID `did:key:h7wyoyyenycnykbo8byrownacbw8y6rytnejtefesnhcb1go5doqth8a` (the multicodec prefix `ed01` and the bytes 0 to 31) give `9ea5e954d1f513e081274570d7785e5af55beb6ea810d379eec42be8ccca2b4d`.
- It expires 3 days after sending.

**The answer, on the contact's node.** The drive sees the card and then:

1. checks that the card came in the conversation it names, that its signer is the contact whose conversation address is the other side of this conversation (with a sibling call to `profile`), and that it has not seen this `question_id` before. So nobody can pass a question on to another person;
2. checks the per-asker limit, 10 questions a day;
3. hashes the asker's own DID with the salt, and sends nothing when it matches: a subject must not ask about itself, or it could read an unpublished opinion;
4. hashes each DID from `transaction.counterparties { limit: 500, formed_only: true }` with the salt and looks for a match. `counterparties` returns 200 by default and at most 500 ([counterparties.rs:11](../../../../crates/roym_transaction/src/app/counterparties.rs#L11)), and today it also counts deals that never formed, so it gains `formed_only`. It must give the other party of each agreement, by `owner_role_and_counterparty`: today it reads the `counterparty_did` field, which is the owner itself when the owner was the customer. A separate code change fixes this, and G3 needs it merged first. A node never matches its own DID. A counterparty beyond the 500 newest is not found. This is stated;
5. with no match, sends nothing;
6. with a match, acts on the person's setting `answer_contacts`: `ask` (the default) puts a notice in the Hub, and the person chooses which deals and opinions to send; `off` sends nothing ([open question 3](#open-questions)).

**The answer cards.** Each `reputation-answer` card holds one deal (both receipt halves and the snapshot, no quote, no disclosures) or one opinion. An opinion is sent only when the home exchange has published it, or when the deal has no home exchange, so an answer never breaks a seal. The first card's `of` gives the count, so the asker knows how many to expect. A card over 13 KiB cannot go through a mailbox, so the conversation sends it by its pending direct delivery when both nodes are online ([card.rs:41](../../../../crates/roym_core/src/card.rs#L41)). Cards not sent before the question expires are dropped. The answer never holds another person's records (overview: first-hand only).

**On the asker's node** a card is accepted only when the contact that got the question signed it, its `question_id` matches, the deal's two parties are that contact and the subject (checked with the proof checks above), and an opinion's issuer is that contact (RP-36). It is shown in the source 2 column as "from your contact <name>". Distinct contacts count, and each contact's answer counts once, however many deals it shows. No answer is not shown as negative.

**The weak points of the hash.** An honest contact's node only checks the hash against its own counterparties. A modified client can test the hash against every DID listed on the exchanges it can read, and so learn whom the asker asks about. The salt stops a table built in advance, not this test. The question is also a signed card, so a contact can show anyone who asked. The doc for users says so.

### Source 1 and the standing card (G4)

- The subject sends records itself, in chat, from the Hub's deal list: outcome-only presentations and, if it chooses, the standing card. The reader's Hub labels them "chosen by the participant" (RP-27).
- `transaction.standing-card` computes the card from the node's own agreements and `obligation.outstanding`, and signs it. The Hub labels it "stated by the participant", and its outstanding total "stated by the issuer, not checked" (OB-27).

### The reader's labels

Computed on the reader's node, in the Hub. None of them is a penalty or a number.

- **Distinct counterparties.** Each source counts distinct counterparties. A mutual pair counts once.
- **Credential labels** (RP-7).
- **Fake-identity warning** (RP-29): source 2 has no answer that holds a deal with the subject, no publisher in source 3 holds a credential from a trusted authority, and source 3 has no checked record or opinion by the reader.
- **Closed-group label** (RP-30). The Hub takes at most 20 reviewer DIDs of the subject from the evidence read, and calls `exchange.counterparty-sets` once for them. The subject is left out of every count. A reviewer is **counted** when it has at least 2 counterparties other than the subject. A counted reviewer is **inside** when more than half of its other counterparties are other counted reviewers. The label shows when at least 5 reviewers are counted and at least 70% of them are inside: "N of M reviewers mostly trade with each other". A new shop whose five customers each have only the shop as a counterparty counts no reviewer and shows no label. A reviewer whose set is `truncated` counts with the 100 it got. The thresholds are first values to tune. The label sees one exchange only.
- **`formed_as` and weak signals** (RP-31): `as-listed-instant`, a deal that became final within 10 minutes of forming, and more than 5 deals with the same counterparty in one day. Labels only.
- **EEP events**, by the overview's table. A failure counts against the signer of its `commitment-failure` (RP-32). The "no answer" levels are named in words (RP-33).

### The three-source view (G4)

The Hub gets a reputation view, opened from a profile, an offering page and a deal. It has three columns: "What they show", "Your contacts", "Published at <exchange name>". Opinions sit apart, below, with their rating, text, labels, first version and response. Withdrawals show with their label. Responses show under their record. The view shows no merged number.

**Which exchange "Published at" reads.** First the exchange where the reader met the subject (`found_at`), then the reader's own exchanges, in its list order, up to 4. A reader with none sees only sources 1 and 2.

**Forwarded reads (VX-51).** `exchange.evidence` gets `hops`, `budget_ms` and `visited`, and forwards one hop to friends in one batched `call-all`, by the rules M08F built for forwarded search (EM-33 to EM-36). It forwards only for a verified caller whose request has `hops` of 1 or more, never past `max_hops`, and never to an exchange in `visited`.

- **Parts.** The answer holds the exchange's own records first, then one part for each friend, with its source exchange, its outcome and the original signatures. A friend cuts its part to 96 KiB by whole records, newest first, and always keeps its first record (`keep_first: true`; search skips a too-large first result, [page.rs:125](../../../../crates/roym_core/src/browse/page.rs#L125)). A record is at most 64 KiB, so one always fits. Each part also gives its total number of records, how many are withdrawn or list `not_received`, and `truncated: true` when it was cut. The Hub then offers a direct read at that exchange, with a cursor (RP-34). So a subject cannot hide one bad record behind three large good ones.
- **Limits.** Today only `exchange.search` is counted apart (`COUNTED_APART`, [api.rs:41](../../../../crates/roym_exchange/src/api.rs#L41)), and the forwarding code knows only search. G4 makes the counted-apart rule a list of methods and generalises the forward code. A friend takes at most 60 forwarded evidence reads a minute from one forwarding exchange. An exchange forwards at most 10 evidence reads a minute for one verified caller. Forwarded searches and forwarded evidence reads share the one exchange-wide permit row of EM-37: one forwarded call of either kind started in each 2-second step ([forward_search.rs:254](../../../../crates/roym_exchange/src/app/forward_search.rs#L254)). A forwarded call holds a `call-all` slot for at most 1.75 s (D-EM-31), and two starts can fall a few milliseconds apart across a step border, so at most 2 forwarded calls are open at once, and 2 of the node's 4 slots stay free for the drive and other apps. Two separate permits could line up at a shared border and take all 4. The two kinds compete for the permit. An evidence read without one answers with its own records and marks each friend `rate-limited`, and the per-caller limits keep one reader from taking every step. A test like the EM-37 test sends a burst of both kinds.
- The reader's node verifies every record it shows, within the check limit of `exchange.read-evidence`.

### First values

| Value | First value |
| --- | --- |
| Writing window | 14 days after that party's final proof; never after the earlier of `seen_at` and `formed_at` + 365 days ([open question 8](#open-questions)) |
| Resolution window | 7 days after the reveal, never earlier than 7 days after final |
| Opinion and response text | ≤ 2 000 bytes |
| Records in one evidence record | both receipt halves, the snapshot, ≤ 1 settlement record and ≤ 1 `commitment-failure` per commitment, ≤ 8 EEP records |
| Records in one response | ≤ 16, and ≤ 8 EEP records |
| Evidence record size | the envelope payload limit, 64 KiB ([open question 1](#open-questions)) |
| Records accepted | ≤ 20 a day from one person; ≤ 2 000 a day in all |
| Store | ≤ 50 000 evidence records and ≤ 50 000 opinions |
| Evidence read page | 20 by default, ≤ 50, ≤ 768 KiB |
| DIDs in one `counterparty-sets` call | ≤ 20, ≤ 100 counterparties each |
| `opinion-state-request` life | 5 minutes |
| Send queue | ≤ 2 calls in one drive; tries for 30 days, with pauses from 1 minute to 6 hours |
| Forwarded evidence reads | ≤ 60 a minute from one forwarding exchange; ≤ 10 a minute for one verified caller; one permit shared with forwarded search |
| Signed records checked by one `read-evidence` | ≤ 560, membership records included |
| Contacts asked by one question | ≤ 20 |
| Questions from one asker | ≤ 10 a day |
| Counterparties searched by a contact | the 500 newest formed agreements |
| Closed-group label | ≥ 5 counted reviewers and ≥ 70% inside |
| Weak-signal labels | final within 10 minutes of forming; more than 5 deals with one counterparty in one day |

### Storage, backup and schema

- The exchange gets collections for evidence, opinions, responses, withdrawals, final proofs, replaced record ids, removal markers and `publishers`, indexed by subject and by the agreement's key, and the client half gets `reputation_sends`. The small collections (`publishers`, removed signers) are in `exchange.export` and `exchange.import`. `reputation_sends` is in no export: `transaction` queues a lost send again. The records with their keys are not in `exchange.export`, because the router refuses an answer over 1 MiB. They have their own export in signed parts of at most 512 KiB: `exchange.export-evidence { cursor? }` and `exchange.import-evidence { bundle }`, both for the owner only. `roymctl roym backup` calls both. The Hub's Backup screen does not, and says so.
- `transaction` keeps the ids, the states and the exchange receipts of the records its owner wrote, and the questions it sent, in its own export. It keeps the signed text of a record only until the exchange accepts or refuses it, and the export never holds this text, because about 20 large records would pass the router's limit of 1 MiB. A record that was still waiting when the backup was made shows as stopped after a restore, and the owner publishes it again.
- The product is unreleased: the new terms field, the new record types and the new collections change in place, with no migration.

### Rejected options

- **A grant in v1** (ADR-0032).
- **Evidence and opinions at any exchange.** Rejected in the overview: only one place can pair the two opinions.
- **"The subject must be listed on that exchange."** Rejected here: it refuses Want-Bid deals. Check 6 keeps its spam gate in a form that accepts them.
- **The writing window opens only after closing.** Closing is optional (VX-55), so a deal that nobody closes might never open the window.
- **Signing times for the windows.** Rejected: a party can date a record in the past, and end the other's window.
- **The exchange computes reputation numbers.** Rejected: principle 6 and VX-41.
- **The closed-group label computed at the exchange.** It would work, but it moves judgment off the reader's node, and the overview puts exchange aggregates later.
- **Option C: reinstate an EEP on a signed "not received".** Rejected: it changes the commitment state machine and `eep::resolve`, and it lets a holder take a service and then get the EEP back. An issuer running modified software could skip the reinstatement anyway (D-RP-7).
- **Sealing by the parties.** Each party could first send the other a hash of its opinion over the deal's conversation, then the opinion. Rejected for v1: it needs a new conversation protocol and proofs at the exchange. Its gain is against a home exchange that reads opinions early. With exchange receipts, an exchange that drops an opinion can be caught. One that reads early cannot, and the Hub warns when the other party runs the exchange (known limits). The home exchange also publishes on time when one party stays quiet.
- **Mailbox receipts in evidence.** Rejected for v1: they need a host import in `exchange` and make the message's plaintext public.
- **Answering a contact question automatically by default.** Rejected: the overview says a contact chooses whether to answer and how much to show.

## Open questions

Each has a recommendation and a reason. The questions agreed with the owner on 2026-12-25 are recorded under [Decisions](#decisions). The owner answered questions 1 to 5 on 2026-12-26. Question 5 changed one agreed decision (D-RP-6). M08F slice F5 merged after those answers. Question 1 was reopened, and questions 6 and 7 were added; the owner answered all three the same day. Question 8 came from doc review round 1, and was decided the same day. Question 9 came from doc review round 2, and the owner chose option (a) the same day. Question 10 came from doc review round 3, and the owner chose option (a) the same day. Question 11 came from doc review round 4, and the owner chose option (b) the same day.

1. **The evidence record size cap.**
   Recommendation: G1 measures a real evidence record (a deal with 4 commitments, the receipt, the progress snapshot, the settlement records and 2 EEP versions) and sets the cap at twice that size, rounded up to a power of two, and never above 64 KiB.
   Reason: the task asks for a measured value. Twice the measured size leaves room for larger deals. A friend cuts its part of a forwarded read to 96 KiB by whole records, so a larger record could never be read through a friend.
   **Decided 2026-12-26, owner:** as recommended, with an upper bound of 128 KiB. **Reopened 2026-12-26:** M08F slice F5 merged after that answer. Its 96 KiB part per friend needs the upper bound lowered to 64 KiB. **Decided 2026-12-26, owner:** at most 64 KiB.
   Note from doc review round 1: the review measured a 4-commitment record with the quote and all settlement records at 27 120 bytes, so the formula gives exactly 64 KiB, the envelope payload limit. The cap is therefore that limit, and the record holds at most one settlement record per commitment so that a 16-commitment deal fits ([Size](#size)).

2. **The issuer's price history around redemptions.**
   Recommendation: not in v1; a backlog row.
   Reason: catalog keeps only the current offering version for others. A history needs a new record of past prices, and it is not needed to judge most deals.
   **Decided 2026-12-26, owner:** as recommended.

3. **The default for answering contact questions.**
   Options: `ask` (the person chooses each time), `auto` (the node sends every matching deal), `off`.
   Recommendation: `ask` by default, with `off` available. No `auto` in v1.
   Reason: the overview says the contact chooses. `auto` would send deal records without a person's look.
   **Decided 2026-12-26, owner:** as recommended.

4. **A bid that names a home exchange where the want is not published.**
   Today the wanter's node keeps such a bid and shows a notice (backlog). With opinions paired at the home exchange, a bidder could name an exchange it controls.
   Options: (a) keep the notice; (b) refuse the bid at Accept.
   Recommendation: (a), with the notice naming the exchange where opinions will be paired.
   Reason: the wanter sees the name and decides. Refusing would also refuse a want found through a friend exchange, where the source is not in `published_to`.
   **Decided 2026-12-26, owner:** as recommended.

5. **The end of the writing window.** (Found while writing this document. It changes D-RP-6.)
   D-RP-6, as agreed, ends the window 14 days after the agreement is final or 14 days after its last settlement record, whichever comes first. That has a flaw. Example: Ravi pays on day 1 (a settlement record), and Asha's service is due on day 20. The window then ends on day 15, before the service happens, so Ravi cannot review the service.
   A second gap: the exchange cannot compute a commitment's track end, because the window is a hidden field. If neither party ever sends a final snapshot, the window never ends.
   Options:
   - **(a)** 14 days after the agreement became final, with a cap of 180 days after formation.
   - **(b)** 14 days after the latest settlement record, whichever party sent it, with the same cap.
   - **(c)** D-RP-6 as agreed.
   Recommendation: (a).
   Reason: "final" is when both sides' work has ended, so neither party loses its chance to write. The cap ends the window for a deal that nobody reports, and 180 days covers a long service. (b) still ends the window early when one side settles first.
   **Decided 2026-12-26, owner:** option (a).
   Note from doc review round 1: "final" and "formation" are now the home exchange's receive times, per party ([The windows](#opinions-g2)). The length of the cap is [open question 8](#open-questions).

6. **Where evidence and opinion code lives, and the `exchange` WASM size limit.** (New, from the M08F close-out.)
   The `exchange` WASM is 2 813 438 bytes. That is over its last accepted stop (2 799 616 bytes), and the owner accepted it. M08F asks for a new limit before evidence and opinions add code to `exchange`.
   Options: (a) keep evidence and opinions in `exchange`; G1's plan measures the growth and the owner sets the new limit then; (b) a new eleventh service beside `exchange`.
   Recommendation: (a). Put the record checks in `roym_core`, so `transaction` and `exchange` share them.
   Reason: the home exchange is the `exchange` service's routing id, and forwarded reads use `exchange`'s friends and `call-all`. A separate service would need its own address, its own friend list and its own limits, which is much more code than it saves.
   **Decided 2026-12-26, owner:** as recommended.
   **The limit, decided 2026-12-27, owner:** 3 800 000 bytes on the Linux build after G2, with a stop at 3 560 000 bytes after G1b. A rough build of G1b added 641 131 bytes.
   **The limit, raised 2026-12-28, owner:** 4 200 000 bytes on the Linux build after G2, with a stop at 3 800 000 bytes after G1b. The server half of G1b alone made a local build of 3 588 478 bytes. The estimate is about 3.74 MB after G1b, and 3.9 to 4.1 MB after G2.

7. **The opinion relay through a friend exchange.** (New, because F5 merged.)
   The overview (VX-52) lets a party send its opinion to its own exchange, which forwards it to the home exchange if the two are friends.
   Options: (a) no relay: each party sends its opinion to the home exchange directly; (b) build the relay as a new friend-only wire method, like `exchange.forward-want`.
   Recommendation: (a).
   Reason: any node can call the home exchange directly with `CallTarget::Service`, because the deal names its routing id. A relay adds a wire method and a relaying exchange that both parties must trust, and no case needs it. The pairing at the home exchange (the point of VX-52) holds either way.
   **Decided 2026-12-26, owner:** as recommended.

8. **The length of the writing window's cap.** (New, from doc review round 1.)
   Question 5 set a cap of 180 days, now counted from `seen_at`, the first time the home exchange sees the agreement. Two effects: a deal whose work is more than about 6 months after formation (a wedding photographer booked 8 months ahead) loses its window before the work. And when the writer never sends a final snapshot, a sealed opinion waits until the cap, then 7 days more.
   Options:
   - **(a)** 180 days, and state that work later than that cannot be reviewed.
   - **(b)** 365 days.
   - **(c)** 180 days, and a party whose deal is not final may extend it once, to 365 days, with a signed request.
   Recommendation: (b).
   Reason: honest deals become final, and then the window ends 14 days later, so the cap only acts on deals that never report an end. A longer cap costs only a longer wait in that rare case. (c) gives the same reach with one more record and one more rule.
   **Decided 2026-12-26:** option (b). The owner asked the author to choose.
   **Corrected 2026-12-26, doc review rounds 2 and 3:** the first reason was not true. Under the round 1 rules, a sealed opinion also waited for the cap when the other party simply sent nothing. Now an honest node sends its final proof by itself once the other party has written (RP-46). A 60-day end added in round 2 was removed in round 3, because it let a writer close the other party's window with a false final snapshot. So the cap now acts only on a deal where a changed node sends no final proof (honest tracks end within their window plus 30 days), and on work booked more than a year ahead. The cap also counts from `formed_at` when that is earlier, so a deal first uploaded years later has no window. With these rules, 365 days stays the choice: it covers long bookings, and its cost falls only on deals with a changed writer.

9. **The home exchange of a redemption deal.** (New, from doc review round 2.)
   A quote that answers an EEP demand gets no home exchange today ([quote_ops.rs:219-233](../../../../crates/roym_transaction/src/app/quote_ops.rs#L219)). So the holder of an EEP whose issuer claims a delivery it did not make can publish nothing at any exchange. D-RP-7 keeps option A because the holder still has a visible dispute, so this matters.
   Options: (a) the demand quote carries the home exchange of the agreement that issued the EEP; (b) the holder names an exchange in its demand; (c) no home exchange, and state that a redemption dispute shows only in sources 1 and 2.
   Recommendation: (a), as RP-45 describes.
   Reason: the issuing agreement is where the holder and the issuer first met, its exchange already knows the issuer (check 6 passes by its `publishers` row), and neither party can choose a friendlier exchange later. (b) lets a holder pick an exchange it runs. (c) leaves the weak point of option A with no visible dispute. An EEP issued in a deal with no home exchange still has none, and the holder's notice says so.
   **Decided 2026-12-26, owner:** option (a).

10. **What the software sends by itself.** (New, from doc review round 3.)
   For a sealed opinion to open, the silent party's window must end, and only that party's own final proof ends it early. Options:
   - **(a)** The node asks `opinion-state` after the deal ends, and sends a final proof only when the other party already wrote there (RP-46). The Hub says so.
   - **(b)** The node sends a final proof for every finished deal with a home exchange.
   - **(c)** The node sends nothing by itself; the person sends it by hand, or the opinion waits for the cap.
   Recommendation: (a).
   Reason: (b) tells the exchange's owner about every deal, also one nobody reviews (a therapy session on a village exchange). (c) lets a subject delay a bad opinion for a year by doing nothing. With (a), the exchange learns a deal only from a person who chose to write about it, and the final proof adds only the final states. Its cost is the asks: one request per finished deal each week until the cap, which names an agreement id and the asker. ADR-0032 decision 1 records the rule.
   **Decided 2026-12-26, owner:** option (a).
   **Corrected 2026-12-26, doc review round 4:** the reason said the exchange learns a deal only from a person who wrote. With the agreement id in clear, the exchange could pair the two parties' asks and learn who dealt with whom. Now the request carries a hash of the agreement id and the asker's DID, and the first ask has a random delay, so the asks of one deal cannot be paired by their content (with few asks, their times can still suggest a pair). The exchange still sees that a person asks, and how often; ADR-0032 decision 1 says so. **Confirmed 2026-12-26, owner:** option (a) stays, with this correction.

11. **How late the first opinion may come.** (New, from doc review round 4.)
   With question 10, no window ends early when nobody writes, so the first writer could write on any day of the cap year.
   Options: (a) keep it, and change D-RP-6; (b) the first opinion must come within 14 days after the final snapshot it carries (RP-17).
   Recommendation: (b).
   Reason: VX-43 and D-RP-6 promise 14 days, and an opinion about work from ten months ago, written in anger about something else, helps no reader. The weak point: a changed writer can sign a new final snapshot, and a party can send none. Then the label "written before the work ended" shows until a final proof shows the end. This is stated in the known limits.
   **Decided 2026-12-26, owner:** option (b).

## Tasks

- [x] G0: ADR-0032 and this document; every open question decided.
- [x] G1a: the record checks in `roym_core`. The `category` field and its one function on all four term paths; the demand quote's home exchange (RP-45); the presentation extensions (`commitment-failure`, `step`); the proof checks (both halves, the writer's complete snapshot, no quote); the "not received" rule; the window times as a pure function; the size rule with the 16-commitment test (RP-3, RP-6 presentation part, RP-12, RP-14, RP-32, RP-45).
- [x] G1b: evidence at the home exchange. Its plan first estimates the `exchange` WASM growth of G1b and G2 together, and the owner sets one new size limit for both ([open question 6](#open-questions)). The `evidence`, `response`, `withdrawal` and `exchange-receipt` records; the five wire methods and their checks; the `publishers` gate, the limits, `exchange.remove-signer`, retention and removal markers; credential labels; the local methods, the client read methods with their check limit, and the send queue (RP-1, RP-4 to RP-11, RP-40 to RP-42).
- [x] G1c: the Hub. The "Publish the outcome" form with its "I did not receive this" checkboxes, responses and withdrawals, the labels on records, and the notice before Accept (RP-2, RP-7 Hub part, RP-13, RP-44).
- [x] G2: opinions. The `opinion`, `final-proof` and `opinion-state-request` records, `exchange.write-opinion`, `.report-final` and `.opinion-state`, the automatic final proof, the times and windows, the state table, the Hub's write, reveal and revise screens, the translation hook point (RP-15 to RP-22, RP-35, RP-37 to RP-39, RP-43, RP-46). Needs G1b.
- [x] G3 (needs the `counterparties` fix merged): contact questions over Conversation, one level. The question and answer cards, the `transaction` to `profile` edge, `counterparties { formed_only }`, the limits and the `answer_contacts` setting (RP-23 to RP-25, RP-36). Needs G1a and G2, because an answer carries deals and published opinions.
- [x] G4: the standing card, the three-source view, the labels, and the forwarded reads with the counted-apart list and the generalised forward code; close-out (RP-26 to RP-31, RP-33, RP-34).

[M08G task.md](../../milestones/M08G-reputation/task.md) is the source for the order of the slices.

## Decisions

The owner agreed these on 2026-12-25, in the discussion before this document was written.

- **D-RP-1. What an outcome is.** An outcome is exactly today's visible set. Every hidden field needs the other party's consent. Counterparty DIDs stay visible without consent. (ADR-0032, decisions 1 to 3.)
- **D-RP-2. No grant in v1.** The exchange refuses evidence with any disclosure. Presentations and forwards to a third person carry none. A grant inside the terms is the first design to try later. (ADR-0032, decision 4.)
- **D-RP-3. EEP records are shown whole**, and the `eep-issue` leak is stated. (ADR-0032, decision 5.)
- **D-RP-4. One visible top-level category per deal**, set by the node from the intent. (ADR-0032, decision 6.)
- **D-RP-5. Evidence and opinions only at the deal's home exchange**, one evidence record per party per agreement. "The exchange is the deal's home exchange" replaces "the subject must be listed on that exchange". The publisher need not be a member. A deal with no home exchange shows only in sources 1 and 2. (Doc review round 1 added a gate: one party has, or had, a publication at that exchange.)
- **D-RP-6. The writing window** opens at formation and ends 14 days after the agreement became final, and never later than 365 days after the home exchange first sees the agreement or after `formed_at`, whichever is earlier. (Doc review round 1: the times are the home exchange's receive times, per party; review round 2 added an automatic final proof and a 60-day end; review round 3 removed the 60-day end and sends the final proof only when the other party already wrote, [open question 10](#open-questions); review round 4 keeps 14 days for the first opinion, [open question 11](#open-questions). The cap was 180 days after formation, and became 365 days by [open question 8](#open-questions).) The rest follows the overview. Each party sends its opinion to the home exchange directly ([open question 7](#open-questions)). (Changed 2026-12-26 by [open question 5](#open-questions). The first agreed end, "14 days after final or after the last settlement record, whichever comes first", could close the window before the work was done.)
- **D-RP-7. "Not received" is evidence only:** a `not_received` field of the publisher's evidence record, for every commitment kind, on a commitment that RP-12 allows. A redemption deal takes the home exchange of the deal that issued the EEP, so its holder can publish it when that deal had one (RP-45, [open question 9](#open-questions)). It changes no deal state and no EEP. Obligations option A stays. (Changed 2026-12-26, owner. The first agreed form was a separate signed record that marked the commitment contested and, for `eep-return`, led to reinstatement (option C). It changed the M08C state machine and `eep::resolve`, and it let a holder take a service and get the EEP back.)
- **D-RP-8. Source 1 in v1** is the standing card and records chosen by the participant, each labelled. Distinct counterparties, mutual pairs once. Sampling, inverse frequency, context keys and SynOrg advisories go to the backlog. The limits are stated.
- **D-RP-9. Cartels.** The closed-group label on the reader's node, from one batched read of at most 20 reviewer DIDs, plus mutual pairs once. A label, never a penalty. The co-op and single-exchange limits are stated.
- **D-RP-10. Contact questions.** Contacts are those added by hand. The subject is hidden as `sha256(salt ‖ subject_did)`, with a salt for each contact; an honest contact checks it only against its own counterparties. First-hand records only, a cap per source, a rate limit, no answer is not a penalty. The brute-force weak point is stated.
- **D-RP-11. EEP evidence rules from M08E** are kept: a failure counts against the signer of `commitment-failure`; "no answer" levels in words with no weights; a signed standing card; the stated total labelled "stated by the issuer, not checked".
- **D-RP-12. EX-9.** An opinion may name one `step` record of the same agreement; its data stays hidden.
- **D-RP-13. The view.** Three labelled columns, opinions apart, no single number, the fake-identity warning, `formed_as`, responses under records, visible withdrawals. Forwarded reads use the forwarded-search rules M08F built.

## Deviations

Each row is a rule of the overview or a sibling document that this design changes. Code-vs-plan differences found while building are added here too.

- **Overview, source 3: "The subject must be listed on that exchange."** Replaced by "the exchange is the deal's home exchange" (D-RP-5).
- **Overview, source 3: the evidence record holds "an optional opinion".** Opinions are separate records, because an opinion is sealed and evidence is not.
- **Overview, opinions: the writing window starts "after the agreement closes".** It starts at formation (D-RP-6). Closing is optional.
- **Overview, source 1: "gives less weight to a counterparty that appears in many places in the reader's own view (inverse frequency)".** Not in v1 (D-RP-8).
- **Overview, VX-38: "It shows amounts and payment details only with the subject's grant."** v1 has no grant, so deal evidence never shows them. EEP evidence shows face values (ADR-0032).
- **Obligations, open question 3: "Option C is decided in M08G".** Option C is rejected. Option A stays, and "not received" is a field of the evidence record (D-RP-7).
- **Overview, opinions and VX-52: "A party may send its opinion to its own exchange", which forwards it.** No relay: each party sends to the home exchange directly ([open question 7](#open-questions)).
- **Agreements, open question 6: "add a visible taxonomy code then".** Added as one top-level code per deal, not per commitment.
- **Overview, EEP evidence table: the "stored, never collected" levels.** Not shown from an exchange in v1, because a third person cannot check a mailbox receipt there. They stay visible in sources 1 and 2.
- **Overview, VX-44: a revision only raises a rating.** Also, none may change only to `2`, and the first version is published beside the current one.
- **Overview, opinions: the writing window ends 14 days "after the agreement closes".** It is counted per party from the exchange's receive time of that party's final proof.
- **RP-12: "not received" beside the publisher's own confirmation.** The first text refused this only in case (b). It is now refused in every case, because one person cannot sign both statements (owner, 2026-12-26).
- **RP-12: "not received" beside the publisher's own failure.** Also refused. A failure counts against its signer (RP-32), so an issuer that refused a return could else list the holder as not delivering it (code review, 2026-12-27).
- **RP-45: the holder sees one line about the exchange, not yet the RP-44 notice.** The line says that the quote names the same exchange, another one or none, or that the node cannot check. The words about opinions, the owner of the exchange and the general notice before Accept come with RP-44 (owner, 2026-12-26). They are built now, and stand under that line.
- **The send queue uses direct calls.** The first text used the host's tracked queue and one more call for the reply. `exchange` has no mailbox, and the send row already keeps the envelope, so the queue added a second delivery and no gain (owner, 2026-12-27).
- **`exchange.read-evidence` checks 560 signed records, not 70 envelopes.** One record of a deal with 16 commitments holds up to 28 signed records, so 70 covered two deals (owner, 2026-12-27).
- **Evidence records have their own export.** The first text put them in `exchange.export`, which would then pass the router's limit of 1 MiB (owner, 2026-12-27).
- **The signed text of a record that the owner wrote is in no export.** The first text put `reputation_sends` in `exchange.export` and the records in the export of `transaction`. One record can be 60 KB, so some tens of them would stop both exports, and with them the whole backup (plan review, 2026-12-27).
- **RP-8: a response may carry the subject's own `eep-decline`.** The first text allowed only EEP versions. A changed node could publish a demand without its decline, and the subject could answer only in words. The response also carries the demand, so the decline can be checked when the publisher later replaces its record (owner, 2026-12-27).
- **RP-6: an EEP record is related only when the right party signed it.** The first text tied a version to the deal by its `cause` alone, and a demand or a decline by the `eep_id` alone. The signer chooses both, so one party could show a "decline" that the other party never signed (plan review, 2026-12-27).
- **Evidence and responses may carry `commitment-failure`, and no `step`.** RP-12 says that the subject's response must show a failure that the publisher left out, but the record lists did not allow it (owner, 2026-12-27).
- **RP-2: the Hub offers no forward action on a quote card** (owner, 2026-12-28). A forwarded quote shows a third person the quote, and its `answers` field can lead to a public want. The node method and the drawing of a received quote forward stay, as ADR-0030 allows. No Hub screen calls `deal.present` yet, so the `include.quote = false` half of RP-2 is for the screen that shows a deal to a third person.
- **RP-44: the notice before Accept names the exchange in every case,** also when it is the one where the person found the offering. The text asked for the name only when the two differ. The Hub asks the exchange who runs it by itself, once for each exchange while the page is open (owner, 2026-12-28). The writer of a quote chooses that address, so a changed node can learn that the chat was opened.
- **RP-44: the notice shows a line at once.** It names the exchange by its short address and says that it is checking who runs it. When the notice's code does not load, it says that it could not check. Before, the place above **Accept** stayed empty in both cases (code review, 2026-12-28).
- **RP-44: the exchange where a person found an offering goes through the Shop tab** to **Ask** and **Agree as listed** (owner, 2026-12-28). Before, a deal made from an offering page named no home exchange.
- **RP-10: the Hub shows the records about a person before the three-source view exists** (owner, 2026-12-28). A button in the deal panel lists every record that the deal's home exchange holds about the other party, with the totals. The person can put the disputed records first. The three-source view uses the same list later.
- **The local side has one more method, `transaction.outcome`.** It reads where the node's own records of one deal stand, and which commitments a record made now may list as not received. It signs nothing.
- **The state request is signed and sent by `exchange`** (owner, 2026-12-29). The first text let `transaction` sign it. The request names its `caller`, and only `exchange` knows its own id. So `transaction.opinion-state` does not exist. The new local methods are `exchange.read-opinion-state`, `.deal-watches` and `.watch-deals`.
- **An answer to an opinion holds text only** (owner, 2026-12-29).
- **The "first version" of a revised opinion is the version that stood when both parties could first read it** (owner, 2026-12-29).
- **A removed signer may still send a final proof** (owner, 2026-12-29). The proof shows nothing, and it helps only the other party.
- **A sealed opinion that was withdrawn, or that the exchange's owner removed, counts as written** (owner, 2026-12-29). A removed one shows no marker to the public.
- **The times of a deal are removed** only when no record of the deal is left and the 365-day limit plus 7 days passed.
- **`evidence_members_only` also applies to opinions.**
- **`exchange.evidence` has one more cursor and one more total,** `opinions_cursor` and `opinion_totals`.
- **The new size limit of `transaction` is 3 900 000 bytes** (owner, 2026-12-29).

### Changed while planning G4

- **RP-2: the words changed** (owner, 2026-12-31). The first text said that the Hub passes `include.quote = false` to `deal.present`. The Hub sends a shown deal with the function that builds a contact's answer, which takes no quote and no disclosure. `deal.present` stays a tool for developers.
- **Source 1: the records are sent from the direct chat, not from a deal list** (owner, 2026-12-31). The Hub has no deal list. In the chat the receiver is already fixed.
- **A shown card is refused when its signer is clearly not the chat partner** (owner, 2026-12-31). The design has no rule about the sender of the card. The node refuses it when the signer is a saved contact who did not write from their address, when the message comes from the address of a saved contact with another DID, or when the chat has a checked enquiry or quote from the other side with another signer. An honest contact who moved to a new address is refused too, and the card says why. In every other case the card is taken, and the card and the view say that the Hub cannot check that the sender is that person. When an enquiry or quote with another signer arrived after the card, the Hub says instead that another person signed it.
- **Both new records name the conversation they are sent in.** Without it a person could pass on another person's shown deal, and "chosen by the participant" would be false. The record list above has no such field for the standing card.
- **`transaction.standing-card` signs nothing.** It answers the numbers, so that the person reads them first. `transaction.show` computes them again and signs them.
- **RP-28: the view opens at more places than the design names** (owner, 2026-12-31): a quote, an as-listed offer, a bid, an offering page, a contact, an enquiry, a want, a shown card and a formed deal. At each place the Hub reads first only an exchange that the reader chose.
- **RP-28: an opinion that a contact showed stays under that contact's name,** in the second column and after the contact's deals. The opinions of exchanges stand below the columns.
- **RP-29: the reader's own record counts** (owner, 2026-12-31). The first text did not say what happens when the only published record about the subject is by the reader. A checked record or opinion by the reader now stops the warning, because the reader knows that deal.
- **The new size limits are 4 500 000 bytes for `transaction` and 4 400 000 for `exchange`** (owner, 2026-12-31).

- **RP-34: a friend part can leave out its first record** (owner, 2026-12-31). The design says that a record is at most 64 KiB and so always fits. A whole item also holds the response and the membership data. The newest record goes in first, then the opinions up to half of the part, then the other records. An item that does not fit loses the text of its response, then the text of an opinion's first version, then the membership data. If it still does not fit, it is skipped. The totals count every record, and `truncated` is set.
- **RP-34: a friend part has no cursor.** The Hub reads the friend directly from its first page.
- **RP-40: a removed signer can come back through a friend's part** (owner, 2026-12-31). The exchange that asked passes the part on as it came. The part names its source, and that source has its own list of removed signers. With some records taken out, the friend's totals would not fit any more.

### Different from the plan

- **A restore marks a shown card as not checked,** as it does for a contact's answer. The plan gave the backup nothing to do, but no chat history holds these cards.
- **The Hub asks an exchange about a closed group only when its list has at least 5 reviewers.** Fewer can never make the label, and each question tells the exchange more about the reader.
- **Three Hub files have names that the plan did not give:** the third column (`published_part.ts`), the reading of the lists (`evidence_pages.ts`) and the **Show my record** button (`show_slot.ts`).
- **Demo story 96 opens the view from the deal panel,** not from the quote. A quote has its button only while it is open, and this deal is formed.
- **The `transaction` component grew more than the plan estimated.** A local build is 4 446 987 bytes, 201 899 more than before (estimate 60 000 to 150 000), and 53 013 under its limit.
- **The proof checks look for a quote first, and then for both receipt halves.** So one record gets one code from every caller.
- **A payment request signed by the publisher is not a confirmation.** It asks for money. It does not say that the thing came.
- **The category of a quote for a plain enquiry is not compared** by the receiving node. That node does not keep the offering.
- **The quote card of a bid warns about another category too.** The plan asked only for the notice in the bid list. A person can also accept the bid on its card in Messages, so the card has the same check.
- **The two-node test lists an offering priced in EUR.** The plan's helper lists a price in INR, and the deals of this test are in EUR, so the issuer could not issue the EEP.
- **An exchange receipt comes on a later send** (owner, 2026-12-27). The plan signed the receipt while the write was answered. A node signs in its owner's name only for the owner or for itself, so every write from another node was refused. The exchange now stores the record, answers `retry-later` with `data.code` `receipt-pending`, and signs in `exchange.drive`, at most 20 receipts in one run. The same envelope sent again gets the receipt. So a sender must send again until it has the receipt. An exchange with no usable certificate still stores nothing. The parity tests did not show the problem, because their caller is the owner; the two-node test uses a stranger.
- **The refusal for "neither party is published here" is `no-publication-here`** (owner, 2026-12-27). The plan and its review call it `no-listing-here`. A repository test forbids the old word in method names and codes.
- **The first list row of a record is written with `create`, not `put`.** A repair that runs at the same time is then not overwritten.
- **`exchange.evidence` on a node with no exchange settings answers `no-exchange`,** as the writes do.
- **`exchange.export-evidence` needs no exchange settings,** so `roym backup` also works on a node that is no exchange.
- **`exchange.import-evidence` stores no text signed by a removed signer.** It counts each one in `skipped`. A row of that signer that the part brings back and that is not yet cleared is cleared by the drive. The plan did not say what an import does with such a signer.
- **The sections of an evidence export have the names of their collections.**
- **Retention has 500 ms of each drive, and so does the signing of receipts.**
- **`too-many-dids` also refuses more than 100 signers in `exchange.remove-signer`.**
- **A withdrawal has a `subject_did`, and `supersedes` is the envelope's own field** in evidence, response and withdrawal.
- **The daily limits are counted last,** after `members-only`, so a refused record uses no budget.
- **New refusal codes** that the text above does not name: `record-refused`, `record-not-allowed`, `no-such-record`, `not-the-subject`, `too-many-dids`, `receipt-pending`, and the codes of a presentation that does not verify. All are listed in the developer guide.
- **`exchange.evidence` got its `hops`, `budget_ms` and `visited` fields and its totals of opinions in later slices.** G1b built it without them, because a wire input ignores a field that it does not know. G2 added the opinions and their totals. G4 added the three fields and `parts`.
- **The `exchange` component is over its size stop.** A local build is 3 586 340 bytes, 752 365 over the base of 2 833 975. The stop for this part was 620 000 over the base. The owner accepted it and set the new total limit before the client half is added ([open question 6](#open-questions)). With the client half, a local build is 3 787 257 bytes, under the new stop of 3 800 000. The Linux build is not measured.
- **The dependency check of Roym crates has one exception** (owner, 2026-12-27). The plan puts the
  test signer in `roym_core`'s test host, and a signer needs `syneroym-identity` and `z32`.
  `cargo xtask check-roym-deps` now allows a dependency of `roym_core` that only the feature
  `test-host` turns on. It fails when a manifest turns that feature on outside
  `[dev-dependencies]`, so no build that ships gets those libraries.
- **The `transaction` component has a new size limit of 3 850 000 bytes** (owner, 2026-12-28).
  The plan stopped it at its base plus 5 %. A local build is 3 780 240 bytes, 206 613 over the
  base of 3 573 627. The cause is the code that builds, checks and keeps the three records. Without
  the checks before signing it would be only 9 KB smaller.
- **`exchange.reputation-sends` answers at most 200 sends,** with `truncated`, and takes at most
  100 ids. The plan gave the list no limit.
- **Send codes that the text above does not name:** `no-receipt-signer` and `exchange-unreachable`
  are tried again, and `no-exchange` stops the send. A send that is given up after 30 days keeps
  its last code.
- **`roym_core` has `check_response_with_eeps`,** so that the builder of a response checks the EEP
  records as the exchange does. The federated query library has `label_member`: it labels the
  publisher of a record, whose label has no category or area.
- **The reader takes a receive time in the future as now.** The exchange chooses that time.
- **The reader shows one record of a deal and publisher as checked.** An exchange can list one
  record twice, or two versions of it, each with a good signature. Every later item is `failed` with
  `repeated-record`. This covers one answer. A caller who reads more answers does the same over them.
- **A receipt must also name the record's agreement and subject, and be at most 4 KiB.** This is for
  all three kinds of record. The person keeps each receipt, and `transaction.export` takes it, so a
  home exchange must not choose its size.
- **The builder reads commitment failures from the ledger rows,** because it needs the record ids.
- **The rule "one open record for a deal and kind" also holds for responses and withdrawals.**
- **Each try of a send is one attempt.** The plan asked for an idempotent call to the home
  exchange. The router repeats an idempotent call, and the repeats to an exchange that is off can
  last longer than a drive may. Then nothing records the try. The send has its own pauses.
- **A withdrawal also waits for the evidence record of its deal.** While that record is
  `not-queued` or `waiting`, `transaction.withdraw` answers `outcome-in-progress`. Without this, a
  withdrawal could reach the home exchange first. It would be refused for good, and the record that
  arrived later would be public without it. So a person cannot take back a record that is still on
  its way, and cannot withdraw an accepted one while its replacement is on its way.
- **A `-32602` answer of `exchange.send-reputation` stops the record.** Any other failure leaves it
  `not-queued`, and `transaction.drive` queues it again.
- **An EEP record that does not pass its own check is left out** and named in `left_out`. It does
  not refuse the whole record.
- **The size rules of the builder are tested on the function that fits a record.** A real deal
  with 16 commitments stays under 64 KiB, so no such deal reaches them.
- **The second two-node test stops the home exchange after the deal formed** and starts it again.
  The two nodes must both run for the deal to form.
- **Demo story 50 also checks the notice before Accept.** The plan put every new story step in the second part of the Hub work. A person can see the notice now, so the story that accepts a quote shows it now.
- **The outcome part calls `transaction.drive` when it opens,** and not only on **Check again**. Without it the first view can show a record as waiting when its receipt already came.
- **A newer report in the answer is shown beside the record's own report,** also when a signed record shows one of the two states. A reader then sees that the two differ. The line "the writer sent no progress report" is left out when the answer brings a report.
- **The part has a line for a search that read everything and found no record.** The plan named a line only for a search that stopped at its page limit.
- **The records that a write left out are named after each write,** and not only after an answer.
- **The publish form says "It shows no price" only for a deal with no EEP commitment.** The plan
  said it for every deal. An EEP version has no hidden fields (ADR-0032, decision 5), so for a deal
  with `eep-issue` or `eep-return` both forms say that the amount and the holder become public. The
  forms go by the commitments of the deal, not by the records that go. So they can warn of more than
  one send shows, for example in an answer from the person who receives the promise.
- **The line about removed records of the other party does not hide Look further.** Such a record
  cannot be tied to a deal. So when pages are left to read, the part shows both lines and the button.
- **A read that fails after an earlier one keeps what was read.** So an open form keeps the text that the person typed. When only the search of the exchange fails, or finds no record, the card of the other party goes, but an open answer form stays. Open forms also stay when the deal panel is drawn again.
- **`exchange.respond` and `exchange.withdraw` take both targets.** A record check for evidence refuses an opinion target with `record-not-allowed`.
- **The opinion check has two parts,** `check_opinion` and `check_opinion_contents`, so the exchange can ask between them whether a party is published there.
- **A state request of the wrong caller is `record-refused`, and one for another exchange is `not-home-exchange`.** A request that is signed more than 5 minutes ahead of now is refused too.
- **The test data layer groups number fields as SQLite does,** and supports `$min` and `$sort`.
- **Totals and counterparty sets of a removed signer can lag** until the removal reaches the opinion's row.
- **A final-proof watch with nothing to sign stays as a row,** in the state `watching` with the code `watch-ended`, so it is not made again. `transaction.outcome` does not list `watching` rows.
- **The node part changes the Hub in one place:** the titles and words for the new kinds of record. Without them the outcome part would show a raw code.
- **An opinion version with a work step costs 8 signatures, not 5.** The reader verifies the deal a second time with the step in it, and it now counts both. With a first version, an answer and a withdrawal one opinion costs at most 18, not 12. Twenty cost 360, still inside the 560 of one read.
- **Each opinion in an evidence export brings the times of its deal.** The plan exported the times before the keys. An opinion of a new deal that arrived during an export then came back without its times (code review, 2026-12-29).
- **`transaction` keeps the words of the version that the exchange holds apart from the words of a version on its way.** A refused correction so does not replace the words that readers see (code review, 2026-12-29).
- **Sizes after the node part** (local build, the Linux build is not measured): `transaction` is 3 888 484 bytes, 11 516 under its limit. `exchange` is 4 151 833 bytes, 48 167 under its limit. After the fixes of the first code review, `transaction` is 3 892 324 bytes (7 676 under) and `exchange` is 4 153 226 bytes (46 774 under).
- **A record or opinion that the exchange keeps closed does not say "Published".** An accepted opinion says "The exchange has your opinion", and an answer to an opinion says the same about the answer.
- **The words of the new codes are in `outcome_words.ts`,** beside the words of the codes that were there. `opinion_words.ts` has the words of a rating, a label and the state of a deal.
- **The button of a deal with an exchange keeps the name "Publish the outcome",** and it now also opens the opinions. A deal with no home exchange keeps the line that nothing can be published, and has a button "Your opinion".
- **A change and a take-back are offered only after the home exchange was read,** because what they do depends on who has read the opinion. When the exchange does not answer and nothing was read before, the Hub shows the words that the node keeps and no button for them. A first opinion is still offered.
- **The Hub asks the home exchange again when a person opens the form for a change or a take-back.** An open panel can be days old. If the exchange does not answer, the form does not open. The other opinion can also arrive before the change does, so the form for a closed opinion says both results. A form that is already open when a new read means that it can send nothing keeps the text, says why and hides its send button (code review, 2026-12-30).
- **The Hub says that the exchange "shows" a closed opinion to nobody, not that nobody can read it.** The opinion is not encrypted, so the owner of the exchange can read it. The notice before Accept and the opinion form now say this when the other party owns the exchange, or when the owner is not known (code review, 2026-12-30).
- **When the exchange has an accepted opinion no more, the Hub says so and offers no change.** The exchange does not say why, so the Hub does not either (code review, 2026-12-30).
- **When the exchange does not answer, the time to write comes from the deal watch.** With no watch that saw the other party write, the Hub says that the time may have ended (code review, 2026-12-30).
- **The Hub cannot name a work step in an opinion.** A step that was written before is kept when the opinion changes.
- **The Hub main script is 109 507 bytes** with `gzip -9` (107 437 before the Hub part, stop 110 500).
- **A local call sends one question, and one answer card** (contact questions). The Hub makes one call for each contact and for each thing that the person shows. So one refusal stops no other one.
- **A question with the result `no-match` is checked again while it is open.** A question can arrive before the message that completes the deal it is about.
- **The asker's own node also keeps the limit of 10 questions a day to one contact.** Without it, the receiver would drop the eleventh in silence.
- **An answer has at most 8 cards.**
- **An answer that was signed before the question expired is accepted when it arrives later.** A contact can be offline for days.
- **The checked view of an answer is in no backup.** The signed card is in `conversation.export`. A few large answers can make that export pass 1 MiB, and then the full backup fails (owner, 2026-12-30). Two answer cards added 137 KB to it.
- **`exchange.read-opinion-state` can return the signed text of the own opinion,** so that it can be shown to a contact.
- **The new size limit of `transaction` is 4 400 000 bytes** (owner, 2026-12-30). The owner first set 4 000 000. The finished part did not fit under it: 4 244 898 bytes in a local build.
- **The texts of the reputation screens are loaded when a screen needs them,** from `i18n/reputation/`. The main script draws none of them. The Hub main script is 106 952 bytes with `gzip -9` (109 507 before).
- **The Hub lists every contact that can be asked, and lets a person tick 20.** The plan's text could also mean a list of 20.
- **`transaction` reads the answer of `exchange.read-opinion-state` with its own small type.** The shared type made the component much larger.
- **Story 97 uses a deal with no exchange,** so it needs no exchange setup, and the kept opinion is the one that goes. It sets the contact names with one call, because the Contacts screen has no name field.
- **The Hub asks from under the line about opinions,** at the three places where a person can agree to a deal (a quote, an as-listed offer and a bid). The three-source view does not exist yet (owner, 2026-12-30). So a person cannot ask before they send an offer.
- **A card whose send failed with no clear answer has no message id,** so the node cannot take it back when the question expires. It can still arrive later. The asker's node goes by the time of signing.
- **A read with friends has two new local refusal codes.** `hops-not-allowed` refuses `hops` other than 0 or 1, and 1 with a cursor or with `record_ids`. `evidence-parts-refused` refuses an answer with a part of a source that is no `did:key`, a source twice, or the answering exchange itself. An answer with more than 4 parts, or a part with more than 50 records or 50 opinions, gives `evidence-answer-too-large`.
- **A friend's opinions stand in the box of the friend,** under its records, and not below the columns with the opinions of the exchanges that are read directly. So one box holds all that one friend said.
- **A friend that is read with Read there has no closed-group label.** The box keeps the line that its records were not checked for a closed group.
- **The friend boxes are in their own Hub file,** `friend_boxes.ts`.
- **The largest answer with 4 full parts stays under 1 MiB,** so the sizes of the design did not change. The unit test measured 852 634 bytes. The check of a read with 4 full parts took 163 ms on the release WASM build, under the 2 000 ms limit, so the shared budget of one call did not change. The parity test prints the time and fails only above the 5 000 ms limit of a guest call, because the tests run at the same time as each other.
- **The sizes after the forwarded reads** (local build, the Linux build is not measured): `exchange` is 4 190 606 bytes, 209 394 under its limit. `transaction` is 4 458 276 bytes and did not change.

**Written while building H1 part 2 (2027-01-02).**

- **RP-12 new states.** `endorsed` follows rule (c) like `promised`, `reissued` follows rule (b) like `fulfilled`, and `refused` follows rule (d) like `cancelled`. `ended-unconfirmed` stays allowed with every reason. The writer gets no special rule (H1 Q5). The publisher's node leaves out only a transfer whose new EEP version its own rows show it holds.

## Close-out

- [x] Every RP row has a test named in its row.
- [x] Living docs updated, and listed in `living-docs-touched`: the integrated spec rule "Payment evidence is not a public listing field" (ADR-0032, decision 9), the requirements, the architecture, the developer guide, TERMINOLOGY (evidence record, opinion, writing window, resolution window, not received, proof of formation, exchange receipt), the traceability matrix, AGENTS.md (the `exchange` wire table and the `transaction` edge to `profile`).
- [x] ADR-0032 set to Accepted at G0.
- [x] The design note rewritten (backlog, "`docs/reputation-design-note.md` still says provider and consumer").
- [x] `demo:` filled: a story for publishing an outcome and the three-source view, decided at G1c planning. Stories 96 and 97.
