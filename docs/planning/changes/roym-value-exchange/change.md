---
status: draft
living-docs-touched:
  - docs/system-requirements-spec.md
  - docs/roym-integrated-experience-spec.md
  - docs/developer-guide.md
  - docs/system-architecture.md
  - docs/planning/traceability-matrix.md
  - docs/TERMINOLOGY.md
  - docs/planning/deferred-backlog.md
  - docs/demo/demo.md
  - AGENTS.md
  - docs/reputation-design-note.md
demo:
  - crates/substrate/tests/e2e/demo/50-roym-deal.spec.ts
  - crates/substrate/tests/e2e/demo/70-roym-shop.spec.ts
  - crates/substrate/tests/e2e/demo/80-roym-eeps.spec.ts
  - crates/substrate/tests/e2e/demo/81-roym-eep-demand.spec.ts
  - crates/substrate/tests/e2e/demo/91-roym-want-bid.spec.ts
  - crates/substrate/tests/e2e/demo/92-roym-cross-synorg.spec.ts
  - crates/substrate/tests/e2e/demo/95-roym-friend-exchange.spec.ts
  - crates/substrate/tests/e2e/demo/96-roym-evidence.spec.ts
  - crates/substrate/tests/e2e/demo/97-roym-contacts.spec.ts
  - none: the revocation change adds a new option on `roymctl identity revoke-key`; no screen or demo story changes.
  - none: no screen, command or working path a viewer can see changes (the mailbox signs a receipt that no screen shows).
---
# Roym Value Exchange

*Reader: developers and the project owner, when they plan Milestone 8 (the Roym value exchange).*

This is an **overview** change document. It gives the features, the terms, the main design rules and the architecture of the Value Exchange. When Milestone 8 is planned, each module below gets its own change document with exact formats, methods and tests. Those documents must follow the rules here, or record a deviation. Detail that is correct to leave to them is listed in [Notes for the module documents](#notes-for-the-module-documents).

Read first: [roym-integrated-experience-spec.md](../../../roym-integrated-experience-spec.md) (Roym today), [reputation-design-note.md](../../../reputation-design-note.md) (reputation ideas), and the [service mailbox](../service-mailbox/change.md) change (store-and-forward delivery, which EEPs depend on).

Related Milestone 8 changes, which this document relies on:

- [Roym open foundation](../roym-open-foundation/change.md): the participant rename, the federated query library (fan-out, merge, verification), the event feed, remote clients.
- [Roym extensions](../roym-extensions/change.md): the split between the deal core and extensions, commitment details, step records, reserve and release hooks.
- [Roym shop](../roym-shop/change.md): images, attributes, variants, storefront, and the browse query.
- [Roym intent matching](../roym-intent-matching/change.md): in-return terms, hard filters, ranking, standing wants and match notifications.
- [Roym message forwarding](../roym-message-forwarding/change.md) and [Roym multilingual foundation](../roym-multilingual/change.md).

**Owner decision (2026-10-26): no legal gate.** Roym builds EEP transfer, bundles and listing EEPs for trade. They come in M08H, after discovery and reputation, for user value only (see [Tasks](#tasks)). Legal and tax questions about EEPs belong to the participants and operators. Roym's job is to keep faithful, complete, signed records with the details a statement needs. Features that present EEPs as investments are still left out, as a product choice (see [EEPs and investment](#eeps-and-investment)).

**Owner decision (2026-11-20): the common case has the least ceremony.** Most deals take an offering as it is listed. Such a deal takes one action to agree and one action for each side to close. See principle 13, [Agree as listed](#agree-as-listed), and VX-54 to VX-56. The quote author stays the only writer of terms. The other side asks for changes in the conversation, as today. The exchange holds no deal data.

## Problem

Today Roym has two fixed roles. A **provider** lists offerings. A **consumer** searches a SynOrg directory, agrees terms and pays. Payment is always in a currency, outside Roym. Roym only records what both sides say about it (`payment-acknowledgement`).

This leaves three groups of people out:

- **People with skills or goods but little money.** A teacher and a farmer who could serve each other cannot trade if neither has cash now. Roym has no way to pay with a promise of future goods or work.
- **People who want something but cannot find it by search.** A consumer can search offerings. They cannot post a need and let providers come to them.
- **People outside one group.** Search goes to the directories a consumer added by hand. Directories do not know about each other. There is no reputation beyond membership credentials and the receipts each person holds.

The requirements already promise parts of this: mutual credit (`[APP-ESC]`), a matching fabric (`[P2P-DSC]`) and peer reputation (`[P2P-REP]`). They are not built, and their current text does not fit together.

This change merges them into one design: the **Roym Value Exchange**.

## What the reader can do after this change

- Anyone is a **participant**. There is no separate consumer or provider role. In every deal, each side gives something of value to the other.
- Everything that changes hands is a **resource**: a service, goods, currency, or an EEP. A deal is resources for resources. Paying in currency and a mixed exchange are the same kind of deal.
- A participant starts an exchange in one of **two ways**:
  - **Want-Bid:** publish a **want** (what they need). Others answer with **bids**. The participant compares bids, asks for changes, and accepts or rejects.
  - **List-Search:** publish an **offering** (what they can give). Others find it by search. When the offering states complete terms, another participant can **agree to it as listed**, in one action. Otherwise they send an **enquiry**, and the two sides change the terms until one accepts or rejects.
- Both ways end in the same **agreement**. One agreement can hold several resources on each side.
- A participant can issue an **earnest effort promise (EEP)**: a signed commitment, with a face value, to make an earnest effort to accept it against the issuer's own offerings. EEPs can change hands, one at a time or as a bundle. Roym tracks them as first-class records.
- Before a deal, a participant can judge the other party from **evidence** (signed facts) and **opinions** (signed views). Both parties to a deal can write an opinion of the other.
- An exchange can forward a search to its **friend exchanges** and return its own and its friends' results together.
- A participant can export a **statement** of every resource they gave and received, with a declared value. This is the raw data for tax. Roym computes no tax.

## Terms

- **Participant:** a person or business with a Roym identity (a master DID). Replaces "consumer" and "provider" as roles. In one deal, "giver" and "receiver" are said about one resource, not about a person.
- **SynOrg:** an independent group (guild, cooperative, community) that runs services for its members. See [TERMINOLOGY.md](../../../TERMINOLOGY.md).
- **Membership authority:** a SynOrg role. It issues membership credentials, revocations and moderation decisions about members. This exists today as the trust half of the Directory.
- **Exchange:** a SynOrg role. It holds published offerings and wants, answers searches (its own and forwarded ones), stores published evidence and opinions, computes aggregates and lists friend exchanges. It replaces the search half of the Directory. It holds no balances and no money.
- **Resource:** anything of value that one party gives to another in a deal. There are four **resource kinds**: a service in a time slot, goods or a service without a slot, currency, and an EEP. (From Valueflows, an open vocabulary for economic networks, which calls it an "economic resource". In this document "resource" never means compute or storage.)
- **Unit of account:** the currency used to state values: prices, declared values and EEP face values. A currency can also be a resource that changes hands. The two roles are separate: an EEP of "₹300" uses rupees as its unit, but nobody owes rupees.
- **Offering:** an intent to give a resource, on stated terms (today's `listing`).
- **Want:** an intent to receive a resource, published so others can find it and bid.
- **Intent:** the common word for an offering or a want. (From Valueflows.)
- **Enquiry:** a request that answers an offering (today's `request`).
- **Bid:** a quote that answers a want.
- **Quote author:** the participant who writes the quote. In Want-Bid it is the bidder. In List-Search it is the owner of the offering.
- **Mixed exchange:** a deal in which no currency changes hands. It is not a separate mechanism or record. It is an agreement whose resources are all goods, services or EEPs.
- **Agreement:** the signed terms both parties accepted. It is made of commitments.
- **Commitment:** one item inside an agreement: one party gives one resource to the other. It may carry signed **details** defined by a Roym extension (see [Roym extensions](../roym-extensions/change.md)), such as the chosen slot. Examples: "P delivers the service", "C pays ₹500", "C issues an EEP of ₹300". Each commitment has a **kind**, set by the resource kind, and is settled by its own record.
- **Economic event:** the signed record that settles a commitment: a fulfilment receipt, a payment acknowledgement, an issued EEP.
- **Declared value:** the value of a commitment's resource in the unit of account, in minor units. The quote author writes every value, and the other party agrees by signing.
- **Event log:** an append-only log on each participant's node of the events it took part in. Agreement events are in `transaction`'s log; EEP events will be in `obligation`'s own log. The statement is read from both.
- **Earnest effort promise (EEP):** a signed commitment by its **issuer** to make an earnest effort to accept it against what the issuer offers when it is redeemed (see [What an EEP promises](#what-an-eep-promises)). It names its current **holder**, a face value and an expiry. The holder can redeem it, or pass it on. Each change of holder is a new version of the signed EEP record. "EEP" is used in the product as well as in this document.
- **Home exchange:** the exchange that holds the intent a deal came from. It pairs and publishes the two parties' opinions of that deal.
- **Reissue:** the issuer signs a new version of an EEP that names a new holder. A transfer is final only when the issuer reissues.
- **Bundle:** several EEPs, from one or many issuers, given in one agreement.
- **Evidence:** signed facts about how a party behaved: receipts, declines, refusals, and published evidence records.
- **Opinion:** one party's signed, subjective view of a deal and of the other party. It is labelled as an opinion and is never mixed with evidence.
- **Standing card:** a signed summary a participant chooses to show a counterparty: time active, number of distinct counterparties, outstanding EEPs (stated by the issuer), and similar facts.
- **Friend exchange:** another exchange that an exchange chooses to forward searches to and to point its users to.
- **Wire-reachable method:** a service method that another node can call. Every other method answers only local calls (`roym_core::admit::require_internal`), as today.

## Principles

These hold for every module.

1. **Facts are hard, trust is soft.** A signature, a version or a record either verifies or it does not. Whether to accept a party, a resource or an EEP is always the participant's own choice. Roym ships no default acceptance policy and no score.
2. **No shared ledger.** No blockchain, no global balance, no clearing house. Each record has one writer.
3. **The exchange finds. It never decides trust.** The participant's own node verifies every signature, credential and record, also for results that came through a friend exchange. This is today's rule for directories, unchanged.
4. **Every deal is between two parties.** An EEP transfer also needs the issuer's reissue, which is a separate step by the issuer. Effects across many parties, such as netting, come only from bilateral steps.
5. **Both sides give.** Roym treats both sides of a deal the same way. Currency, goods, services and EEPs are all resources, recorded as commitments of the same shape.
6. **Evidence and opinions, not scores.** Exchanges may compute aggregates. They are labelled as one party's calculation, never as truth. Opinions are shown as their authors wrote them. Roym computes no number from them.
7. **No evidence is not good evidence.** A new identity with no history shows as "no evidence", never as neutral or positive.
8. **Published evidence carries its publisher's standing.** Every published evidence record and opinion is labelled with whether its publisher holds a credential from an authority the reader trusts. One without such a credential shows as "no trusted credential", never as equal.
9. **A party may tell others how a deal went, not what it cost.** Either party may disclose the outcome of each commitment without the other's consent. Amounts and payment details stay hidden unless the other party grants their disclosure. See [Disclosure of deal evidence](#disclosure-of-deal-evidence).
10. **EEPs and mixed exchanges are enforced by reputation, not by Roym.** An EEP is a commitment to make an earnest effort, not a debt. Roym records how each one was honoured and makes the pattern visible. It makes no claim about legal enforceability.
11. **Credit grows only as far as people believe each issuer can deliver.** No interest, no issuance granted by the system, no pooled risk. Any participant with an offering can issue. Holders decide whose EEPs to accept.
12. **Language-neutral structure, language-tagged text.** Participants speak many languages. Structured fields (categories, units, areas, commitment kinds) are codes with a label per language, so people can find and trade with each other across languages with no translation. Every free-text field (a description, a want, a quote's scope, an opinion) carries a language tag. A machine translation is shown on the reader's own node, labelled, and never signed. The signed original always wins. The rules are in the multilingual foundation change document.
13. **The common case has the least ceremony.** Agreeing to an offering as listed is one action. Closing a deal is one action for each side, and it is optional. A deal that goes wrong needs no extra step: a commitment that nobody confirms ends `ended-unconfirmed`, with the giver's claim if there is one, and the reason belongs in an opinion. Signatures and records stay out of sight. The Hub shows them on request. When the other party's node has not answered yet, the Hub says the deal is waiting. It never shows a deal as agreed or done before the records exist. A deal that is easy to record gets recorded. Reputation counts only recorded deals (VX-37).

## Scope and non-goals

- In scope:
  - The participant role, resources, offerings and wants.
  - Both ways to start an exchange: Want-Bid and List-Search, with one shared negotiation and agreement flow.
  - Agreements made of commitments with any resource on either side, with declared values, in one currency per agreement.
  - Selective disclosure of quote and agreement fields.
  - EEPs between two parties: issue, redemption, decline, split, set-off, expiry.
  - EEP transfer and reissue, and bundles.
  - Revocations that take effect from a stated time, so honest old records stay valid.
  - Splitting the Directory into a membership authority and an exchange.
  - Friend exchanges: one-hop forwarding of searches, and a simple merge of own and friends' results.
  - Evidence from three sources, and opinions from both parties to a deal.
  - The event log and the statement export.
  - Exchange aggregates and suggestions computed on the participant's node.
  - A signed `stored` receipt from the mailbox.
- Not in scope:
  - Moving money, escrow, or verifying a currency payment. Currency and goods move outside Roym. Roym records what both sides say.
  - More than one currency in one agreement.
  - Policy hooks and policy packages (for example a tax package). The event log is built so hooks can read it later. Roym computes no tax.
  - A native token, a global credit balance, or a mutual-credit ledger. This replaces the "native ledger token" in `[APP-ESC]`.
  - Forwarding a search more than one hop (a friend of a friend). M08F builds the hop count, the list of passed exchanges and the time budget, with `MAX_HOPS` 1. Raising it is later work.
  - Index sharding and deterministic placement across many exchange nodes (`[P2P-DSC]` leaf shards). Moved to Milestone 7.
  - Multi-party atomic swaps, and atomic bundles (see [Bundles](#bundles)).
  - A shared EEP pool that holds EEPs from many people and swaps them automatically (as in Sarafu commitment pools). See [Rejected options](#rejected-options).
  - Features that present EEPs as investments: yield, expected return, price history. See [EEPs and investment](#eeps-and-investment).
  - Pseudonymous reviewers and context keys. A person can make any number of keys, so a pseudonym would break the distinct-reviewer count. This waits until an authority can attest "one key per member per context".
  - Witness committees, notaries, trusted execution environments and zero-knowledge proofs.

## Acceptance criteria

These are overview criteria. Each module change document refines them into tests.

| ID | Criterion | Test |
| --- | --- | --- |
| **Participants and resources** | | |
| VX-1 | One identity can publish an offering, publish a want, and give and receive resources in deals, with no role switch. | Through IN-3. |
| VX-2 | Any resource kind can be on either side of an agreement: a service for currency, a service for a service, goods for an EEP, an EEP for an EEP. | Through AG-2. Unit: `crates/roym_core/src/deal/tests.rs` (`every_giver_can_give_every_built_resource_kind`). Hub: `crates/roym_web/ui/src/quote_form/quote_form.test.ts` (`builds DealTerms with after dependencies for rows on either side`). E2E: `crates/substrate/tests/e2e/tests/roym-deal.spec.ts` (case 1). |
| **Want-Bid** | | |
| VX-3 | A want is published to an exchange and found by search. Another participant answers it with a bid. The wanter sees all bids side by side, can ask a bidder for a revised bid, and can accept or reject each one. | Parity: `crates/roym_web/tests/dual_build_parity/want_bid.rs` (`scenario_want_bid_accept_and_withdraw_declines_a_second_bid_parity`, `scenario_want_bids_totals_and_kind_not_in_gives_parity`, `scenario_revised_want_bid_replaces_the_old_row_parity`, `scenario_close_want_leaves_an_accepted_bid_and_is_idempotent_parity`, `scenario_bid_home_exchange_notice_uses_the_published_address_parity`); Substrate: `crates/substrate/tests/roym_want_bid_e2e.rs` (`want_publish_find_bid_revise_and_accept_parity`, `three_nodes_show_two_bids_in_the_wanters_bid_list`, `closing_a_want_withdrawn_on_the_nodes_own_exchange_in_process`, `a_want_published_to_two_remote_exchanges_leaves_both_even_after_one_restarts`), `crates/substrate/tests/roym_want_e2e.rs`; Hub: `crates/roym_web/ui/src/wants/wants.test.ts`; Playwright: `crates/substrate/tests/e2e/tests/roym-want.spec.ts`; demo story 91 (`crates/substrate/tests/e2e/demo/91-roym-want-bid.spec.ts`). |
| VX-4 | A public want shows only an approximate area. The exact address is shared only inside a conversation, as today. | Through IN-5 (the record). M08F: Unit `crates/roym_core/src/intent/tests/want.rs` (`a_box_is_refused`, `a_small_circle_is_refused`, `an_unrounded_centre_is_refused`, `a_named_area_and_a_rounded_circle_pass`), Parity `dual_build_parity/exchange_publish.rs` (`a_want_with_a_box_area_is_refused_with_want_area_parity`), Hub `crates/roym_web/ui/src/wants/wants.test.ts` (editor warnings and the 1 km circle refusal). `Named` labels remain free text (backlog). |
| **List-Search** | | |
| VX-5 | An offering found by search gets an enquiry, or is agreed as listed (VX-54). The owner answers an enquiry with a quote. The other side can ask for changes, and the owner answers each with a new version, until one side accepts or rejects. | Through AG-52. |
| VX-54 | A participant agrees to an offering with complete terms in one action. The owner chooses for each offering: **instant** (the owner's node forms the agreement with no action by the owner) or **confirm first** (the owner confirms in one action). Instant is possible only for an offering open to anyone whose availability the owner's node can check (a slot), or that the owner marked as not limited. The owner's node limits how many open instant agreements it holds. The result is the same agreement record as any other deal. | Through AG-44, AG-45, AG-49. Service: `crates/roym_transaction/src/app/tests/as_listed_owner.rs`, `tests/as_listed_accept.rs`; Hub: `as_listed_tap.test.ts`; E2E demo: `crates/substrate/tests/e2e/demo/50-roym-deal.spec.ts`. |
| VX-6 | Want-Bid and List-Search end in the same agreement record and the same commitment states. | Through AG-3. Unit: `crates/roym_core/src/deal/tests.rs` (`quote_for_an_enquiry_and_for_a_want_give_equal_receipts`); Parity: `dual_build_parity/want_bid.rs` (`scenario_want_bid_accept_and_withdraw_declines_a_second_bid_parity`); Substrate: `roym_want_bid_e2e.rs` (`want_publish_find_bid_revise_and_accept_parity`). |
| VX-56 | Before agreeing, each party sees what it gives, what it receives and the difference: on the quote, or, on the as-listed path, on the offering. When a quote has more than one version, each party also sees one combined summary of what changed from the first version to the latest, for each side. | Through AG-23, AG-47. Hub: `crates/roym_web/ui/src/deals/deal_totals.test.ts`, `crates/roym_web/ui/src/cards/templates/quote_totals.test.ts`, `crates/roym_web/ui/src/deals/version_summary.test.ts`, `crates/roym_web/ui/src/wants/wants.test.ts` (bid totals and difference side by side, revised bid row). E2E: `crates/substrate/tests/e2e/tests/roym-deal.spec.ts` (cases 1 and 3), demo story 91. |
| **Agreements** | | |
| VX-7 | One agreement can hold several commitments, for example a service, ₹300 in currency and ₹200 as a new EEP. Each commitment carries its kind, its two parties and its declared value in the agreement's one currency. | Through AG-4. Unit: `crates/roym_core/src/deal/tests.rs` (`commitment_count_table`). Hub: `crates/roym_web/ui/src/quote_form/quote_form.test.ts` (`supports adding and removing rows up to 16 rows`). Demo: `crates/substrate/tests/e2e/demo/50-roym-deal.spec.ts`. |
| VX-8 | Each commitment moves only through the states of its kind, and every kind has a failure end (see the table under Design). An agreement closes when every commitment has reached a final state. | Through AG-6, AG-7. |
| VX-9 | The quote author is the single writer of the agreement. A second, conflicting change gets a named conflict, never a merge. | Through AG-11, AG-12. |
| VX-10 | A booking reserves its slot under the slot owner's single-writer fence, through the scheduling extension's reserve hook, also when the slot owner is not the quote author. If the reserve fails, the agreement is not formed. | Through AG-14, AG-15. |
| VX-11 | A party can show a quote or an agreement with chosen fields hidden (for example the price), and the signatures still verify. Neither record carries the hidden terms in plain form. | Through AG-17, AG-18, AG-34. |
| VX-12 | Reputation shows which party failed which commitment, not only that a deal failed. | Through AG-7, AG-8. A signed failure is shown for published evidence only (through RP-32). A deal that a person or a contact shows carries the writer's progress report, which names nobody. |
| VX-55 | Each party can settle, in one action, every commitment of an agreement that it gives (a claim) or receives (a confirmation). Closing is optional. A commitment that nobody confirms ends `ended-unconfirmed` at the end of its track, and the agreement still counts as a recorded deal. Evidence shows that commitment as unconfirmed, not as failed. | Through AG-46. Service: `crates/roym_transaction/src/app/tests/close.rs`; Parity: `crates/roym_web/tests/dual_build_parity/statement.rs` (scenarios 271-273); Substrate: `crates/substrate/tests/roym_statement_e2e.rs`. What evidence shows: through RP-13. |
| **EEPs between two parties** | | |
| VX-13 | A participant with no published offering cannot issue an EEP. | Service, on the issuer's node: `crates/roym_obligation/src/app/issue/tests.rs` (`can_issue_refuses_no_offering_then_another_currency_then_allows`); the signing refusal: `crates/roym_transaction/src/app/tests/eep/filing.rs` (`quote_set_refuses_with_the_issue_code_and_signs_nothing`). |
| VX-14 | An EEP's face value is in a currency that appears in the issuer's own offerings, in integer minor units. | Service: `crates/roym_obligation/src/app/issue/tests.rs` (`an_offering_with_no_price_offers_no_currency`); unit: `crates/roym_core/src/deal/tests/eep.rs` (`the_face_value_is_one_to_ten_to_the_fifteen`). |
| VX-15 | A holder who never talked to the issuer can send it a redemption demand through the obligation service, also when the issuer is offline and the demand waits in its mailbox. | `crates/substrate/tests/roym_eep_demand_mailbox_e2e.rs` (the issuer is offline; its mailbox stores the demand; it is handled) and `crates/substrate/tests/roym_eep_demand_e2e.rs` (an issuer with no mailbox). |
| VX-16 | A holder redeems an EEP at no more than the issuer's signed list price at that moment. A decline is recorded with the issuer's optional reason. | `crates/roym_core/src/eep/requests/tests.rs` (`price_check_covers_models_variants_currency_and_commitments`), `crates/substrate/tests/roym_eep_demand_e2e.rs` (a person's decline with a reason, and a quote above the listed price), `crates/roym_web/ui/src/cards/templates/templates.test.ts` (the price line). |
| VX-17 | An EEP returned for redemption cannot be spent elsewhere. If the delivery then ends unconfirmed, the issuer reissues the EEP to the holder. | Service: `crates/roym_obligation/src/app/claim/tests.rs` (`repeat_release_and_reclaim_rounds_behave_as_specified`) and `crates/roym_core/src/eep/resolve/tests.rs` (the resolution table); two-node: `crates/substrate/tests/roym_eep_return_e2e.rs` (`two_nodes_race_two_deals_for_one_eep`, `two_nodes_redeem_and_close_the_eep`). |
| VX-18 | The issuer signs every split. The parts' face values add up exactly to the original. | `crates/roym_core/src/eep/requests/tests.rs` (`check_split_against_validates_sum_count_and_minimum_part`), `crates/roym_obligation/src/app/split/tests.rs` (`split_one_write_repeat_non_holder_and_expired_behave_as_specified`, `split_of_16_parts_delivers_two_batches_and_holder_acknowledges_every_part`), `crates/substrate/tests/roym_eep_split_e2e.rs` (`two_nodes_split_round_trip`). |
| VX-19 | A participant can set a private limit per issuer. A quote that would go over it shows a warning. It does not block. | Through OB-26. Unit/Service: `crates/roym_obligation/src/app/holding_limit/tests.rs` (`limit_set_list_check_and_remove`); Hub: `crates/roym_web/ui/src/deals/eep_limit.test.ts`; two-node: `crates/substrate/tests/roym_eep_issue_e2e.rs` (`both_nodes_state_the_same_position_after_an_issue`); transfer part: `crates/roym_obligation/src/app/transfer/tests/extra.rs` (`limit_check_counts_an_eep_that_is_on_its_way_in`). |
| VX-20 | Two parties who hold each other's EEPs in the same currency can cancel them against each other in one bilateral step. | Two-node: `crates/substrate/tests/roym_eep_return_e2e.rs` (`two_nodes_set_off_two_eeps_in_one_step`); the Hub form: `crates/roym_web/ui/src/quote_form/quote_form.test.ts` (the EEP back line). |
| VX-21 | An EEP still verifies after the delegated key that signed it has expired. | Unit: `crates/roym_core/src/eep/tests.rs` (`a_version_signed_inside_an_expired_certificate_still_verifies`); the Hub shows the version: `crates/roym_web/ui/src/cards/templates/templates.test.ts` (`renderEep`). |
| VX-22 | A record signed before a revocation's effective time stays valid. After a key compromise, it stays valid only when another party countersigned or acknowledged it before that time. | Rule built and unit-tested in `crates/signed_record/src/revocation/tests.rs` (a `retired` key keeps what it signed before its effective time; a `compromised` key needs a countersign by another identity dated before it). Only `obligation` passes a revocation source ([roym-obligations](../roym-obligations/change.md) OB-4, OB-28 and OB-49); other Roym services keep empty revocations until wired later. |
| VX-23 | After a known restore, a holder's version that the issuer signed after the backup time brings the issuer up to date. A version dated before the backup time is not accepted this way. | `crates/roym_obligation/src/app/catch_up/tests.rs` (`catch_up_rules_one_to_five_and_unknown_anchor_retry_later`), `crates/substrate/tests/roym_eep_split_e2e.rs` (`two_nodes_catch_up_restores_issued_eep_when_issuer_imports_older_bundle`). |
| VX-24 | If an issuer reissues from stale state, the two issuer-signed EEPs with the same id and version are proof against the issuer, and both holders keep a valid claim. | `crates/roym_obligation/src/app/fork/tests.rs` (`issuer_records_fork_on_mismatch_and_fork_proof_verifies_pairs`), `crates/roym_obligation/src/app/receive/tests.rs` (`receiving_conflicting_v2_records_a_fork_without_replacing_held`). Settling a fork is M08H. |
| VX-50 | Every EEP shows the standard earnest-effort sentence of its record version. No EEP carries a text of its own that changes the promise. | Unit: `crates/roym_core/src/eep/tests.rs` (`a_version_with_an_unknown_field_does_not_parse`); Hub: `crates/roym_web/ui/src/cards/templates/templates.test.ts` (`renderEep`, `a quote with an eep-issue commitment`); the sentence line in the catalog: `crates/roym_core/src/eep.rs` (`EEP_SENTENCE_V1_ID`). |
| **EEP transfer** | | |
| VX-25 | A holder passes an EEP to a new holder. The issuer reissues it to the new holder, also when the issuer was offline and the request waited in its mailbox. | Service: `crates/roym_obligation/src/app/transfer/tests.rs` (`whole_transfer_reissues_and_both_accept`, `partial_transfer_closes_and_signs_two_parts`, `a_not_transferable_version_is_refused_for_the_version`), `crates/roym_obligation/src/app/transfer/tests/extra.rs` (`restore_asks_issuer_first_and_holdings_answers_with_the_new_version`, `partial_transfer_gives_a_its_closing_and_part_and_the_logs_record_the_events`, `the_sixth_reissue_of_one_eep_in_a_day_gets_retry_later`); parity: `crates/roym_web/tests/dual_build_parity/reissue.rs`; real node: `crates/substrate/tests/roym_eep_reissue_e2e.rs`; three nodes: `crates/substrate/tests/roym_eep_transfer_e2e.rs` (`three_nodes_pass_an_eep_and_the_new_holder_holds_it`). Multi-node partial transfer, refusal and mailbox runs are in the H1 part 2 deferred list. |
| VX-26 | If one EEP version is passed to two people, the issuer reissues only the first valid request it processes. The other receives a signed refusal plus the two signed endorsements as proof against the double spender. The proof follows the rule of the obligations document (OB-80): both endorsements differ, neither names a refusal of the other, and the issuer used one or both were in force at one time. | Unit: `crates/roym_core/src/eep/double_spend/tests.rs` (`a_pair_in_force_at_one_time_is_a_proof`, `same_record_twice_is_refused`, `different_versions_and_signers_are_refused`, `a_non_endorsement_is_refused`, `two_months_apart_without_a_used_is_not_at_one_time`, `a_used_version_has_no_time_rule`, `a_named_refusal_must_be_supplied_and_must_not_answer_the_other`, `a_pair_where_one_names_a_refusal_of_the_other_is_refused`); service: `crates/roym_obligation/src/app/transfer/tests.rs` (`a_double_spend_gets_one_signed_refusal_for_both_requests`), `crates/roym_obligation/src/app/transfer/tests/countersign.rs` (`an_endorsement_saved_by_a_request_a_mailbox_or_a_version_counts_after_key_compromise`). |
| VX-27 | The issuer refuses a reissue only for a double spend, an expired EEP, a version already claimed by a redemption, or a version that is not transferable; `version-unknown` and `endorsement-ended` are signed values that are no allowed reason to refuse a good request. Every refusal is signed. | Unit: `crates/roym_core/src/eep/transfer/tests.rs` (`refusal_reasons_split_into_allowed_and_not`, `refusal_answers_naming_and_version_rules`); service: `crates/roym_obligation/src/app/reissue/tests.rs` (`the_reissue_table_has_one_rule_per_row`), `crates/roym_obligation/src/app/transfer/tests.rs` (`a_not_transferable_version_is_refused_for_the_version`). |
| VX-28 | A repeated reissue request returns the same reissued EEP. It never creates a second version. | Service: `crates/roym_obligation/src/app/transfer/tests/extra.rs` (`a_repeat_answer_is_sent_again_and_ask_again_starts_at_call_one`), `crates/roym_obligation/src/app/transfer/tests/crash.rs` (`a_whole_reissue_survives_a_stop_after_any_write`, `a_partial_reissue_survives_a_stop_after_any_write`, `a_version_refusal_survives_a_stop_after_any_write`). |
| VX-29 | One agreement can transfer a bundle of EEPs from several issuers. Each EEP settles or is refused on its own, and a refused EEP does not undo the others. | |
| **Membership and exchange** | | |
| VX-30 | A SynOrg can run a membership authority without an exchange, and an exchange without a membership authority. | Through EM-2 and EM-10: parity `crates/roym_web/tests/dual_build_parity/exchange_status.rs` (`authority_settings_only_info_answers_and_publish_answers_no_exchange_parity`, `exchange_settings_only_info_answers_null_and_credential_issue_answers_no_authority_parity`, `set_settings_without_policy_is_refused_parity`). Across nodes: substrate `roym_membership_remote_e2e.rs` (`a_member_of_an_authority_on_another_node_publishes_and_is_removed_on_revocation`: node A has only an authority, node B has only an exchange), and `roymctl` `apps/roymctl/src/commands/roym/tests/authorities.rs` (`listed_authorities_alone_make_a_members_policy_when_there_are_no_own_settings`). |
| VX-31 | An exchange can accept credentials from another SynOrg's authority. A revocation there removes the member's offerings from search within the stated cache time. The client's own check shows the revocation at its next look. | Through EM-11, EM-12 and EM-17. Other-node authority: parity `crates/roym_web/tests/dual_build_parity/exchange_status_remote.rs` (`a_revocation_at_a_remote_authority_removes_the_offering_and_a_regrant_restores_it_parity`), substrate `roym_membership_remote_e2e.rs` (`a_member_of_an_authority_on_another_node_publishes_and_is_removed_on_revocation`). Same node: parity `exchange_status.rs` (`revocation_and_regrant_show_after_drive_parity`), substrate `roym_trust_e2e.rs` (`revocation_removes_the_offering_from_search_within_five_seconds`). |
| VX-32 | A credential from an authority the client has not added shows as "unknown authority", never as positive. | Through EM-16 and EM-17: parity `crates/roym_web/tests/dual_build_parity/trust_sources.rs`, `crates/roym_web/tests/dual_build_parity/trust.rs`; substrate `crates/substrate/tests/roym_trust_e2e.rs`; Hub `crates/substrate/tests/e2e/tests/roym-trust.spec.ts`; unit `crates/roym_federated_query/src/tests/trust.rs`. |
| **Federation** | | |
| VX-33 | An exchange forwards a search to its friend exchanges and returns its own and its friends' results in one answer. Each result names its source exchange and keeps its original signature, and the client verifies it. | Through EM-33. Unit: `crates/roym_federated_query/src/tests/friends.rs` (`a_result_names_the_exchange_that_answered_before_its_friend`); Parity: `crates/roym_web/tests/dual_build_parity/exchange_forward.rs` (`scenario_342_a_search_passed_on_to_a_friend_matches_the_native_and_wasm_builds`); Substrate: `crates/substrate/tests/roym_friend_exchanges_e2e.rs` (`a_search_reaches_a_friend_and_still_answers_when_it_is_off`); demo story 95. |
| VX-34 | A search carries a hop count that the client chooses and each exchange caps (default 1, at most 1 in M08F: `MAX_HOPS` is 1, so a later change raises one constant). An exchange that receives a count of 0 answers from its own index only, and no exchange forwards to one that the request has passed. | Through EM-34. Unit: `crates/roym_core/src/method/tests/exchange.rs` (`max_hops_is_zero_or_one_and_is_one_when_absent`, `a_search_takes_at_most_eight_visited_addresses`), `crates/roym_exchange/src/app/forward_search/tests/asking.rs` (`some_searches_ask_no_friend_and_still_name_them`). |
| VX-35 | A friend that does not answer in time is left out, and the answer names it. | Through EM-35. Unit: `crates/roym_exchange/src/app/forward_search/tests/asking.rs` (`a_slow_a_refusing_and_an_absent_friend_are_named_beside_the_others`); Parity: `crates/roym_web/tests/dual_build_parity/exchange_forward.rs` (`a_burst_of_searches_waits_for_a_slow_friend_in_at_most_two_batches`); Substrate: `crates/substrate/tests/roym_friend_exchanges_e2e.rs` (`a_search_reaches_a_friend_and_still_answers_when_it_is_off`). |
| VX-36 | The client can also search a friend exchange directly. | Through EM-36. Hub: `crates/roym_web/ui/src/exchanges/friend_parts.test.ts`, `search.test.ts`; `roymctl`: `apps/roymctl/src/commands/roym/tests/friends.rs`. |
| VX-51 | A read of evidence and opinions about a party is forwarded one hop to friend exchanges, and each answer keeps its source exchange and original signatures. |Through RP-34. Parity: `crates/roym_web/tests/dual_build_parity/exchange_forward.rs`, `read_evidence_friends.rs`; Substrate: `crates/substrate/tests/roym_friend_exchanges_e2e.rs`. |
| **Reputation, evidence and opinions** | | |
| VX-37 | A counterparty can publish evidence or an opinion about a participant to an exchange only with an agreement that names both of them. | Evidence part: through RP-4, RP-5, RP-40 and RP-42. Opinion part: through RP-43 and RP-40. |
| VX-38 | Published evidence shows the outcome of each commitment. It shows amounts and payment details only with the subject's grant. | Evidence part: through RP-1, RP-6 and RP-13. The first version has no grant, so no deal evidence shows an amount; an EEP record shows its face value (ADR-0032). A contact's answer to a question shows a deal to a third person, with no amount and no quote (through RP-36). A person also shows a deal of their own in a direct chat, with no amount and no quote (through RP-2). `deal.present` has no screen; it is a tool for developers. |
| VX-39 | Every published evidence record and opinion shows whether its publisher holds a credential from an authority the reader trusts. | Evidence part: through RP-7. Opinion part: through RP-7. |
| VX-40 | The subject can attach a signed response. A withdrawal by the publisher stays visible as a withdrawal. | Evidence part: through RP-5, RP-8 and RP-9; E2E demo: `crates/substrate/tests/e2e/demo/96-roym-evidence.spec.ts`. Opinion part: through RP-9 and RP-37. |
| VX-41 | The reader sees evidence from the three sources side by side, with each source labelled, and opinions apart from evidence. They are never merged into one number. | Through RP-27 to RP-29. Hub: `crates/roym_web/ui/src/reputation/view_panel.test.ts`. A read through a friend exchange is VX-51. |
| VX-42 | Both parties to an agreement can sign an opinion of the other. A held opinion is shown to a third party only when its author agrees. The subject cannot block it. | Through RP-15, RP-21 and RP-22. Showing a held opinion with its author's consent: through RP-21 and RP-24. |
| VX-43 | An opinion sent to the home exchange stays hidden from everyone until the other party has also written one, or the writing window ends. Then each party sees the other's opinion, and the public does not. | Through RP-18 and RP-20. |
| VX-44 | During the resolution window an author can withdraw or revise its opinion, and a revision cannot lower the rating. When the window ends, the exchange publishes the current versions, and a revised one carries its label. | Through RP-19 and RP-20. |
| VX-52 | An agreement records its home exchange: the source exchange of the intent, not a relaying one. Both opinions of the deal are paired there, also when one party sends its opinion through a friend exchange. | Record part: Unit `crates/roym_transaction/src/app/tests/home_exchange.rs` (`an_enquiry_found_at_in_published_to_sets_home_exchange`, `an_input_home_exchange_for_an_enquiry_is_refused`, `a_published_to_error_gives_no_home_exchange_and_a_warning`, `as_listed_auto_accept_needs_the_found_at_exchange_when_there_is_one`), `crates/roym_core/src/deal/tests.rs` (`home_exchange_must_be_a_did_key`), Parity `dual_build_parity/want_bid.rs` (`scenario_bid_home_exchange_notice_uses_the_published_address_parity`), Hub `crates/roym_web/ui/src/wants/wants.test.ts` (bid form and notice). Opinion part: through RP-35. |
| VX-53 | A deal with no home exchange publishes no opinions. Each author can still show its own opinion on request. | Both sentences: through RP-21. |
| **Event log, statement, analytics** | | |
| VX-45 | Every agreement and EEP event a participant takes part in is appended to its event log. Nothing in the log can block a deal. | Through AG-27, AG-28 and OB-34. Unit: `crates/roym_core/src/eventlog/tests.rs`, `crates/roym_core/src/eep/log/tests.rs`; Service: `crates/roym_transaction/src/app/tests/eventlog.rs`, `crates/roym_transaction/src/app/tests/eventlog_reads.rs`, `crates/roym_obligation/src/app/eeplog/tests.rs`, `crates/roym_obligation/src/app/resolve/tests.rs`; Parity: `crates/roym_web/tests/dual_build_parity/statement.rs` (scenarios 267-269), `crates/roym_web/tests/dual_build_parity/eep_log.rs`. |
| VX-46 | A participant exports a statement for a period from the event log: every commitment given and received, its resource kind and its declared value. | Through AG-29, AG-30 and OB-35. Unit: `crates/roym_core/src/statement/tests.rs`; Service: `crates/roym_transaction/src/app/tests/statement.rs`, `crates/roym_obligation/src/app/statement_part/tests.rs`; Parity: `crates/roym_web/tests/dual_build_parity/statement.rs` (scenario 270), `crates/roym_web/tests/dual_build_parity/eep_log.rs`; Substrate: `crates/substrate/tests/roym_statement_e2e.rs`, `crates/substrate/tests/roym_eep_issue_e2e.rs`. |
| VX-47 | An exchange shares an aggregate only when it covers at least a minimum number of participants. | |
| VX-48 | Suggestions for one participant are computed on that participant's node, never on the exchange. | |
| **Mailbox** | | |
| VX-49 | The mailbox signs its `stored` receipt, so a holder can prove that a message was deposited for the issuer at a given time. | Unit: `crates/mailbox_format/src/stored/tests.rs`; proof: `crates/mailbox_format/src/proof/tests.rs`; service: `crates/mailbox/src/service/tests/stored.rs`; substrate: `crates/substrate/tests/mailbox_service_e2e.rs`. |

## Design

### Architecture

Eight modules. They are separate in data and API, and they work closely together. "Where it runs" says which node holds the data.

| Module | Where it runs | Owns | Built as |
| --- | --- | --- | --- |
| **Intents** | every participant | offerings and wants, as one intent record of kind offer or want; prices; what each intent accepts or gives in return | `catalog`, extended |
| **Agreements** | every participant keeps a copy; the quote author is the writer | enquiries, bids, quotes, agreements, commitments and their states; the participant's own opinions | `transaction`, extended |
| **Event log and statement** | every participant | the append-only event log; the statement export | inside `transaction` (the module document confirms) |
| **Obligations** | every participant | EEPs it issued (as the single writer), EEPs it holds, endorsements, refusals, demands, declines | new `obligation` service |
| **Search client** | every participant | the participant's lists of exchanges and trusted authorities; fan-out, merge and verification of results | the federated query library from [Roym open foundation](../roym-open-foundation/change.md) owns fan-out, merging and duplicate removal; the client half keeps only the lists and calls the library. Decided by the owner on 2026-12-16 ([exchange and membership](../roym-exchange-membership/change.md), question 1): the client half is part of `exchange`, and the client and the exchange use the same search code |
| **Reputation** | every participant | the reader's view: gathers evidence and opinions and shows them | client library, new |
| **Exchange** | a SynOrg that enables it | published intents, search index, forwarded search, published evidence and opinions, aggregates, friend list | new `exchange` service, from the search half of `directory` |
| **Membership** | a SynOrg that enables it | members, credentials, revocations, member-level moderation | new `membership` service, from the trust half of `directory` |

Analytics is not a module of its own. The exchange computes aggregates over what it holds. The participant's node computes suggestions from those aggregates and its own records. There is no policy service in v1.

```text
            ┌──────────── SynOrg ────────────┐  search  ┌──── friend SynOrg ────┐
            │  Membership        Exchange    │ ───────▶ │  Exchange             │
            │  credentials ──▶   intents     │  (1 hop) │  intents, evidence    │
            │  revocations       evidence    │ ◀─────── │  (never forwards on)  │
            │                    aggregates  │  results └───────────────────────┘
            └───────▲───────────────▲────────┘
       publish /    │               │ search (own + friends' results),
       standing     │               │ evidence, opinions, aggregates
            ┌───────┴───────────────┴────────┐
            │      Participant A node         │   Conversation: enquiry or
            │  Intents  Agreements  Event log │◀─ bid, quote, agreement ──▶ Participant B node
            │  Obligations                    │
            │  Search client  Reputation      │◀─ obligation methods ─────▶ Issuer node
            └─────────────────────────────────┘   (mailbox when offline)    (may never have met A)
```

All modules stay inside the Roym SynApp. The requirements rule out separate ledger or marketplace SynApps.

### Channels between nodes

Each kind of traffic has a named channel:

| Traffic | Channel | EEPs |
| --- | --- | --- |
| Enquiry, bid, quote, agreement, receipts between the two parties of a deal | Conversation cards, as today | First contact with an offline party still needs one live `prekey-bundle` call. The mailbox change leaves that out of scope, so first contact needs both parties online. |
| Reissue request, redemption demand, decline, reissued EEP, between a holder and an issuer who may never have talked | wire-reachable methods of the `obligation` service | Verified callers only: the caller's DID comes from the transport. Every such method is mailbox-eligible: it carries an idempotency key and returns no data. The answer comes back as a call to the other side's `obligation` service. |
| Publish, search, evidence, opinions, aggregates | wire-reachable methods of the `exchange` service | Like the four `directory` methods today (`crates/roym_directory/src/app.rs:73`). |
| Forwarded search, forwarded reads of evidence and opinions, forwarded opinions to a home exchange | `exchange` to `exchange` | One hop. See [Federation](#federation). |
| Member standing | wire-reachable method of the `membership` service | Moves from `directory.standing`. |
| Questions to contacts | Conversation | No new wire method. One level in v1. |

Rules:

- **Each new or split service lists its wire-reachable methods in its module document.** Every other method stays local-only, as today.
- **The `obligation` service is deployed `public`.** Only a public service can have a mailbox (mailbox change, `D-C3-4`), and holders and issuers are often offline. Its record shows that the participant takes part in EEPs. It shows no EEPs.
- `obligation` and `exchange` hold `CallTarget::Service`, because each talks to a stranger's node. Today `directory` is the only Roym service that does.

### Resources and intents

- Every participant runs the same services. "Provider" and "consumer" now mean only "the side that gives this resource" and "the side that receives it".
- A **resource** has a kind: a service in a time slot, goods or a service without a slot, currency, or an EEP. The kind decides how a commitment to give it is settled (see [Agreements made of commitments](#agreements-made-of-commitments)).
- **Currency has two roles.** As a resource, it is money that one side pays. As the unit of account, it is how every price, declared value and EEP face value is stated. A mixed exchange has no currency resource, but it still has a unit of account, so each side's resources can be compared and reported.
- **One currency per agreement in v1.** Every declared value in an agreement uses the same unit of account.
- An **offering** (called a `listing` before M08D) is what the participant gives, its price in the unit of account, and what it **accepts in return**. Its `PaymentTerms` becomes a `Price` block (the unit of account) and an `accepts` list of resource kinds: currency methods and a payee, goods or services (a mixed exchange), EEPs (`crates/roym_core/src/intent/price.rs`). "Accepts EEPs" means EEPs at face value. Which issuer and how much are negotiated in the quote and fixed in the agreement. Acceptance rules are never published in detail.
- A **want** is the mirror of an offering: what the participant needs (categories, description), an approximate area, a time window, a close time, and what it can **give in return** (currency, its own goods or services, EEPs). Offerings and wants are one intent record in `catalog`, with a kind field.
- An EEP is a resource like any other. Once transfer is enabled, a holder can list an EEP in an offering, and a participant can publish a want for EEPs of named issuers, or of a trade in an area.

### Two ways to start an exchange

An exchange starts when one participant publishes an intent and another responds to it. There are two ways. They differ only in **discovery**: who publishes, who searches and who writes the first quote. From the first quote on, both use one negotiation flow and one agreement record. There are not two protocols.

| | Want-Bid | List-Search |
| --- | --- | --- |
| Published intent | a want, by the participant who will receive | an offering, by the participant who will give |
| Who searches | givers search wants | receivers search offerings |
| First response | a **bid** (a quote) from a giver | an **enquiry** (a request) from a receiver |
| Quote author (single writer) | the bidder | the offering's owner |
| Replies per intent | many bids, compared side by side | one enquiry per interested party |
| Fits best | one-off or custom needs, where the wanter wants to compare | repeatable goods and services with a set price |
| Ends when | the wanter accepts a bid and closes the want, or the close time passes | never; the offering stays until its owner removes it |

**Shared negotiation.** In both ways:

1. The quote author sends a quote. A quote lists the commitments of both sides, with declared values.
2. The other side accepts it, rejects it, or asks for changes. A change request is a new version of the enquiry, or a message in the conversation, as today. The Hub's "Suggest changes" on a quote starts that message.
3. The quote author answers a change request with a new quote version. Each version supersedes the previous one. Only the quote author writes quotes, so there is one writer and no merge.
4. Acceptance produces the signed agreement. A quote that is not accepted before its expiry lapses.

A wanter can accept more than one bid for the same want, for example two farmers who each deliver half. Each accepted bid is its own agreement.

**Why one flow.** Two separate protocols would double the states, the records and the tests, and reputation could not compare deals made in different ways. Want-Bid adds only a new kind of published intent (the want) and a new name for a quote that answers it (the bid). Everything after the first quote is shared.

### Agree as listed

Most deals take an offering as it is listed: this item, at this price. Such a deal should take one action, not an enquiry, a quote and an acceptance. Agree as listed is a short path through the same negotiation flow. It adds no new record kind and no second writer.

1. The participant taps "Agree as listed" on an offering. Their node sends an enquiry that names the offering version, says "as listed", and states until when the consent holds.
2. The owner's node writes a quote from the current version of the offering. In **instant** mode it does this with no action by the owner. In **confirm first** mode it does this when the owner confirms, in one action.
3. The participant's node accepts the quote with no further action, but only when the quote's terms are exactly the terms it builds itself from the version the participant agreed to. Any difference shows the quote as a normal quote, and the participant decides.
4. The owner's node forms the agreement as for any quote: it reserves, countersigns and sends the first snapshot.

Rules:

- **Each node drives its own steps.** Today a node moves a deal only when its person's Hub draws the conversation. Agree as listed adds a driver on each node, so that steps 2 to 4 run when the cards arrive, with no Hub open. Without it, "instant" would wait until a person opens the Hub.
- **The owner chooses the mode for each offering.** Instant is possible only for an offering open to anyone, and only when the owner's node can check availability at that moment (a slot, through the scheduling extension) or the owner marked the offering as not limited. Otherwise the offering is confirm first. Roym still ships no default acceptance policy (principle 1): instant is the owner's own choice, offering by offering.
- **Instant has limits.** The owner's node holds only a set number of open instant agreements for each offering, and one for each counterparty. Past the limit, the offering behaves as confirm first. The owner can cancel unconfirmed instant agreements in one action.
- **Complete terms** means the offering itself states everything a quote needs: a fixed price in one currency, and the texts for cancellation, refund and dispute path, and how long a quote stays valid. The participant must have seen every term it agrees to, so these come from the signed offering, never from the owner's private settings. Offerings with a price per hour or per unit, with no price, with a price before tax, or with work at the participant's address cannot be agreed as listed yet. Before the tap, the participant sees every one of these terms and how long the tap holds.
- **The consent has a time limit.** The enquiry states until when the tap holds. After that, or after the participant withdraws, no node signs for it.
- **The current version wins.** If the owner changed the offering since the tap, the owner's node answers from the current version. The quote then differs, so the participant decides. If the offering was withdrawn, the owner's node declines the enquiry.
- **Waiting is shown as waiting.** The owner's node may be offline. The enquiry then waits in a mailbox, and the participant's Hub shows "sent, waiting for the owner's node", never "agreed". When the consent time ends with no answer, the Hub says so. When the owner's node refused the first contact, the Hub says that.
- **The quote author stays the only writer.** The owner's node writes the quote and the agreement state, as for every other deal.

The agreements change document gives the exact fields and the signing path.

### Agreements made of commitments

An agreement is a set of commitments. Each commitment names who gives, who receives, the resource kind, the commitment kind and the declared value.

| Resource | Commitment kind | Settled by | States |
| --- | --- | --- | --- |
| Goods or a service, with or without a slot | fulfilment | `fulfilment-receipt` | promised → fulfilled; or ended unconfirmed |
| Currency | currency | `payment-acknowledgement` | requested → acknowledged; or ended unconfirmed |
| New EEP | eep-issue | the issued EEP, version 1 | promised → issued; or ended unconfirmed |
| EEP the giver holds | eep-transfer | endorsement, then the issuer's reissue | promised → endorsed → reissued; or refused |
| EEP returned to its issuer (redemption or set-off) | eep-return | endorsement back to the issuer, then the issuer's closing record | promised → returned → closed; or ended unconfirmed |

The agreement itself has a short life: enquiry → quoted → accepted → agreed → closed, with the ends `declined`, `expired`, `not-formed` and `cancelled`. Every end ends the quote id. It closes when every commitment is final.

**Work steps belong to extensions, not to commitment states** (owner decision, 2026-10-26). A booked slot, "started", "documents received" or "driver arrived" is a step record of a Roym extension (see [Roym extensions](../roym-extensions/change.md)). The first two extensions are **scheduling** (a service in a time slot, today's booking) and **one-shot** (pay and deliver, today's order). Both use the same `fulfilment` kind. Reputation reads only whether a commitment settled. An opinion can still point at one step.

Rules:

- **The list of kinds is fixed in code.** An offering names the extension that runs its work steps (for example scheduling or one-shot), not a kind of its own. Strangers can then compare "delivered" across all participants, and reputation and the statement can read every state. A configurable workflow engine is rejected (see [Rejected options](#rejected-options)). A new kind is added in code when a real need appears.
- **One writer per record.** The quote author's node writes the agreement and the commitment states. Both parties keep a copy. This generalises today's rule that the provider's Transaction service is the single writer. The issuer writes each EEP. One deal can therefore involve two writers, each for its own record.
- **The resource owner reserves its own resource.** Today a slot is claimed under the slot owner's single-writer fence when it files the acceptance (integrated spec, `D-C8-2`). This becomes the generic reserve hook of [Roym extensions](../roym-extensions/change.md) (EX-5, EX-6). In List-Search the quote author owns the slot, as today. In a bid, or a mixed exchange with a booking on each side, the quote author may not own every slot. Then each owner reserves its own resource as a separate step when the agreement is accepted, and the agreement writer records the result. If a reserve fails, the agreement is not formed, and the other reserves are released.
- **How an agreement and an EEP point to each other.** For `eep-issue`, the agreement names the issuer, the currency and the face value. The EEP does not exist yet, so the agreement cannot name it. The EEP's version 1 names the agreement's content hash, and the settlement record names the EEP id. For `eep-transfer` and `eep-return`, the EEP already exists, so the agreement names its id and version. The agreement writer marks an EEP commitment settled when it holds the issuer's signed EEP that names the right holder.
- **The agreement records its home exchange.** It is the exchange that holds the intent the deal came from: the source exchange named in the search result, not an exchange that relayed it. A deal that began from a direct link has no home unless the two parties name one in the agreement. See [Publishing an opinion](#reputation-evidence-and-opinions).
- **Cancellation:** only the quote author, and only while no commitment has moved. This generalises today's rule.
- **Every commitment carries a declared value** in the agreement's unit of account, in minor units. The statement export uses it.
- **Selective disclosure covers the quote and the agreement**, including each commitment's details block. Today `AgreementReceiptPayload` in `crates/roym_core/src/transaction.rs` carries a plain copy of `terms`, and `quote_record_id`, a hash of the whole quote. Salting only the receipt would hide nothing, because showing the quote shows everything. So: a fixed set of hidden fields per object is hashed with its own random salt, and the quote's signature covers the list of hashes. Ids, parties, kinds and structure stay visible, and the author cannot change the set. The receipt carries the same list of hashes and no plain terms. To show a deal to a third party, a party reveals the fields it chooses, with their salts. The others stay hidden, and both signatures still verify. This changes the canonical bytes of the quote and of `agreement-receipt`, so it is done in the first phase, before any EEP or evidence record depends on them. The product is not released, so the records change in place, with no migration.

### Disclosure of deal evidence

Today's rule (integrated spec, "Payment evidence is not a public listing field"): a `payment-acknowledgement` belongs to the two parties, and it is disclosed to a third party only by an explicit, scoped, expiring grant.

This change keeps that rule for amounts and changes it for outcomes:

- **Outcomes need no consent.** Either party may disclose, to a contact or to an exchange, the outcome of each commitment of a deal it was part of: done, delivered, acknowledged, ended unconfirmed, refused. Reputation is not possible without this. A rule that needs the other party's consent would let every party hide every bad outcome.
- **Amounts and payment details keep today's rule.** Price, declared values and payment method are hidden fields by default (selective disclosure). They are shown to a third party only with the other party's explicit, scoped, expiring grant.
- **Search results carry no evidence.** A reader fetches evidence about a party only when it asks for it, as today's rule requires.

This reverses part of a rule of record, so it gets its own ADR before the reputation phase. The integrated spec rule is updated at close-out.

### Earnest effort promises (EEPs)

#### What an EEP promises

Every EEP carries the same promise, in these words:

> *"I will make an earnest effort to accept this promise against what I offer when it is redeemed, at my listed prices, as far as my circumstances then allow."*

- **An earnest effort** means a sincere attempt within the issuer's real limits. It promises the effort, not the acceptance. An honest decline is an earnest effort, for example: "my wife fell ill, I sold most of my stock, and I need what is left for food". A false reason is not, for example "no stock" while selling the same stock to buyers who pay cash, and neither is charging an EEP holder more than the listed price.
- **What I offer when it is redeemed** means the issuer's offerings at that time, not at issue time. The EEP names no goods.
- **At my listed prices** gives the face value its meaning: "₹300" buys what ₹300 buys at the issuer's list prices.
- **As far as my circumstances then allow** says that capacity, health, stock and season can change.

The sentence belongs to the version of the EEP record type. EEP version 1 means this sentence. An EEP needs no extra field, and an issuer cannot add a weaker or stronger text of its own. If the wording ever changes, it becomes a new record version, and old EEPs keep their meaning. The Hub shows the sentence next to every EEP.

What follows from it:

- **A decline is normal, not a breach.** Readers see each decline with its optional reason, and judge the **pattern** of an issuer's redemptions, not one decline.
- **Giving a reason stays optional.** An earnest effort asks only that a reason given is true.
- **There is no personal message from the issuer.** Thanks between the first two people belong in an **opinion** of their deal. After a transfer, a personal message would mean nothing to a stranger.
- **The duty to reissue stays hard** (see [Transfer and reissue](#transfer-and-reissue)). Reissue only records who holds the EEP. It asks the issuer to deliver nothing.

#### The EEP record

An EEP is a signed record. Each version is a new record that supersedes the previous one.

```text
id          hash of version 1
issuer      master DID of the issuer
holder      master DID of the current holder
version     1, 2, 3 …   raised by each reissue
currency    ISO 4217 code, one that appears in the issuer's own offerings
face_value  integer, minor units
expiry      the issuer's duty ends at this time
agreement   content hash of the agreement that created this version
```

The fields are provisional. The obligation change document fixes them.

- **Unit and thumb rule.** The currency is used **only as the unit of account**. The issuer does not owe money. "₹300 from X" means "what ₹300 buys at X's list prices when I redeem". The issuer sets the face value at what the same goods cost in that currency at its list price today.
- **The issuer must have an offering.** A participant with no published offering cannot issue. A promise must point to something the issuer offers.
- **Capabilities are indicators only.** "Wheat" or "carpentry" is what the issuer's offerings say, proven over time by redemptions. They are not part of the promise.
- **Every EEP can be transferred,** once transfer is enabled. There is no non-transferable flag.
- **No interest.** An EEP promises its face value. Any time value appears only as a discount that two parties choose when they trade an EEP.
- **The holder acknowledges each version.** The holder's node signs a short acknowledgement of each EEP version it receives and keeps it with the EEP. This lets the EEP survive a later compromise of the issuer's key (see [Signatures that outlive keys](#signatures-that-outlive-keys)).

#### Issue

The issuer gives a new EEP as a resource. It signs version 1, naming the receiver as holder, and sends it as the settlement of a `eep-issue` commitment.

#### Redemption, decline and set-off

- **List price is a maximum.** The holder redeems at no more than the issuer's signed list price that is current when the holder asks. The issuer may give a better deal. A refusal to go below the list price is normal and is not evidence against the issuer.
- **The issuer chooses which offerings to accept EEPs for, at that time.** For example, ten offerings may accept EEPs today and five next week. Fewer offerings is a **decline**, recorded with the issuer's optional reason. The reader decides whether it was good, bad or acceptable.
- **Who carries the risk.** A redemption is one agreement with a `eep-return` commitment from the holder and a `fulfilment` commitment from the issuer. When the agreement is signed, the holder signs the return endorsement, and the issuer records that version as claimed by this redemption. From then on the EEP cannot be spent elsewhere, so the issuer carries no double-spend risk. The issuer closes the EEP only when its own delivery is done. If the delivery ends unconfirmed, the issuer must reissue the EEP to the holder. So the holder carries only the risk that the issuer fails to deliver, and that failure leaves signed evidence: the return endorsement, the agreement, and the unconfirmed delivery.
- **No answer.** A demand the issuer never collected from its mailbox, with a delivery window that has ended, is weaker negative evidence than a signed decline. The mailbox's signed `stored` receipt proves that a message was deposited for the issuer at a given time. Proving that this message was the demand needs extra work, because the mailbox signs a hash of ciphertext it cannot read. The obligation change document designs it. The `delivered` receipt, signed by the receiver, proves the issuer's node received the message.
- **Set-off.** A holder who owes the issuer can return the issuer's EEP in payment. This is a `eep-return` commitment, the same as a redemption.
- **Split.** The issuer signs every split. A holder asks the issuer to split an EEP. The parts are new EEPs whose face values add up exactly to the original, in integer minor units, and the original version is closed. Only the issuer writes EEPs, so a split by the holder alone is not valid.
- **Expiry.** After expiry the issuer's duty ends, and it may delete its records of that EEP. A demand made inside the window and not met stays as evidence with the holder.

#### Transfer and reissue

Transfer is built in M08H, after discovery (M08F) and reputation (M08G). Before then, strangers cannot find each other, and a receiver has no published evidence to judge a stranger's EEP, so transfer would have little use. The order does not reopen the legal decision.

1. The holder signs an **endorsement**: "EEP N, version v, now held by H2". It is the settlement step of a `eep-transfer` commitment.
2. H2's node sends a **reissue request** to the issuer's `obligation` service: directly, or through the issuer's mailbox when the issuer is offline.
3. The issuer checks the chain from the last version it signed, and signs version v+1 naming H2. It sends the EEP back to H2's `obligation` service, through H2's mailbox if needed.

Rules for the issuer:

- **Duty to reissue.** The issuer must reissue the first valid request it processes for each version. It may refuse only when the version was already reissued (a double spend), the version is claimed by a redemption, the EEP has expired, or the version is not transferable (`eep-not-transferable`). `version-unknown` and `endorsement-ended` are signed values that are no allowed reason to refuse a good request. Every refusal is a signed record. A refusal for any other reason counts against the issuer as evidence.
- **First processed wins.** The mailbox gives no order between different senders, so "first" means the issuer's own processing order. That is enough, because the issuer is the only record of its EEPs. The losing holder receives the signed refusal that names the winning endorsement and I's version that answered it; the two endorsements make the proof under OB-80 (OB-125).
- **Idempotent.** The key is `(EEP id, version, endorsement hash)`. A repeated request returns the same reissued EEP.
- **Claim one EEP version, never all of the issuer's records.**
- **One transfer at a time.** B cannot pass the EEP on before the reissue (OQ 24). An endorsement always names a version that I signed, and A is the holder that version names.

Rules for the receiver:

- **Accept now or wait.** The receiver chooses. It can deliver its own side at once and carry the risk until the reissue arrives. Or it can deliver after the reissue. Roym fulfilment usually comes after payment, so waiting fits most deals. The booking card shows "payment pending issuer confirmation".
- **Per-issuer limit.** A participant can set a private limit for each issuer, for example "at most ₹2,000 of X's EEPs". A quote that would go over it shows a warning. It never blocks. (This also applies to newly issued EEPs, before transfer exists.)

#### Restore from an old backup

An issuer that restored an old backup may not know about versions it signed later. Two rules:

- **Catch up only after a known restore.** The issuer's node records each restore with the backup's time. After a known restore, when a holder shows a version that is newer than the issuer's record, the issuer accepts it only when its own signature verifies, the version was signed after the backup time, and no revocation's effective time is earlier than the signing time. It then catches up. Without a known restore, an unknown newer version is not accepted. This stops a person with a leaked, expired delegated key from back-dating a forged "newer version": the verifier trusts the signer-written `issued_at_secs` (`crates/signed_record/src/verify.rs:204`), so the signing time alone proves nothing.
- **A stale reissue is visible, not prevented.** Until a holder shows the newer version, a restored issuer cannot know it is stale. So it may reissue a version it already reissued. The two issuer-signed EEPs with the same `(id, version)` and different holders are signed proof against the issuer. Both holders keep a valid claim on the issuer, because the issuer signed both.

#### Bundles

A participant can give several EEPs in one agreement, from one issuer or from many. Examples: a buyer collects EEPs from many holders and sells them on as one lot; a buyer buys a lot from one seller. Bundles need transfer, so they come with it.

- Each EEP in a bundle is its **own `eep-transfer` commitment**, with its own declared value, its own endorsement and its own reissue by its own issuer.
- A bundle is **not atomic**. Each issuer acts alone, so one EEP can be refused (for example a double spend) while the others are reissued. A refused EEP does not undo the others. Making a bundle atomic would need every issuer to act together, which principle 4 rules out.
- The agreement says what a refused EEP does to the other side's commitments. The simple choice is one payment commitment per EEP, which lapses when its EEP is refused. The obligation change document decides (see [Open questions](#open-questions)).
- The receiver can wait for every reissue before it delivers its own side, as for a single EEP.
- A seller who collected EEPs from many issuers carries the risk of each of them until the reissue. Readers judge the seller like any other party.

#### Netting

Netting comes from bilateral steps only. Example: A owes B, B owes C, C owes A.

1. B pays C with A's EEP, and C returns B's EEP. B is now even.
2. C now holds A's EEP, and A holds C's EEP. They set off against each other.

Step 1 needs transfer. Step 2 is a set-off between two parties and works without it. Each step is a fair trade on its own, so a chain that stops half-way leaves nobody worse off. No multi-party atomic swap is needed. Only a two-party swap is atomic: one swap record holds both endorsements and is valid only with both signatures. Netting works only between EEPs in the same currency. Across currencies, the two parties agree a rate for that step. The participant's node may suggest a step ("you hold X's EEP, and you owe X"). No node sees the whole graph.

#### Over-issuance

An issuer may knowingly issue more than it can redeem at once, as an airline overbooks. Roym does not prevent it. It makes it visible in two ways:

- **Redemption behaviour.** Each delivery, decline, refusal and unanswered demand is signed evidence from holders. This is the faithful signal.
- **A stated total.** The issuer's standing card can show the total face value of its outstanding EEPs. The issuer's node holds every EEP, so this costs nothing. The card labels the total "stated by the issuer, not checked".

A published Merkle commitment that holders check was considered and dropped (see [Rejected options](#rejected-options)).

#### EEPs and investment

An EEP is a claim on the issuer's future output. That is true of every EEP, so there is no separate "investment" record and no rule that can tell an investment from a normal EEP. A holder who buys an EEP at a discount and redeems it later at face value has, in effect, invested. Roym does not prevent this.

- **Transfer, bundles and listing EEPs for trade** are built. Legal and tax compliance is the participants' and operators' concern. Roym keeps faithful, signed records and the statement export (owner decision, 2026-10-26).
- **Features that present EEPs as investments** (an expected return or yield, a price history or chart for an EEP, ranking issuers by how much an EEP may gain) are not built. This is a product choice: they help nobody trade, and they invite speculation.

#### Signatures that outlive keys

EEPs can live for years, but the substrate signs with delegated keys that expire (spec D7). An EEP carries its delegation certificate. The verifier checks that the EEP was signed **inside the certificate's window**, not that the certificate is valid now. Today's verifier already does this: `crates/signed_record/src/verify.rs:204` compares the record's `issued_at_secs` with the certificate window. `verify_chain_at` (`crates/identity/src/delegation.rs:203`) uses the current time only to reject a certificate issued in the future.

**Revocations take effect from a stated time.** Today a revoked signing key fails every record it ever signed, including honest EEPs signed before the revocation (`crates/signed_record/src/verify.rs`, the `check_did` calls). This change adds an `effective_from` time and a reason to revocations:

- A record signed before `effective_from` stays valid.
- When the reason is a key compromise, the signer-written time cannot be trusted. A record signed with that key stays valid only when another party countersigned or acknowledged it, in a record of its own, before `effective_from`. For EEPs, that is the holder's acknowledgement of each version.
- This is a prerequisite. It is built before EEPs.

#### What the issuer sees

EEPs are not blind. The issuer sees every holder that asks it to redeem or reissue. Holders also see the earlier holders in a chain that has not yet been reissued. This is the price of accountability: every double spend produces signed proof against a named person. The UI says so.

### Membership and exchange

Today one node is both the membership authority and the directory. Search keeps only offerings whose member is in good standing with the directory's own issuer (`crates/roym_directory/src/app/search_ops.rs:210`). `directory.standing` serves a member's credential, revocations and suspensions (`crates/roym_directory/src/app.rs:78`). Splitting the roles gives these rules:

| Point | Rule |
| --- | --- |
| Joining rules | Belong to the SynOrg. The exchange has a **publishing policy** that may require membership of one or more authorities, for example "members of guild G may publish; anyone may search". The same policy covers offerings and wants. |
| Standing | The exchange gets a member's standing by calling the authority's open standing method remotely, and caches it for a stated time. The method moves from the directory to the membership service. From M08F, standing is named **membership status** (Decided by the owner on 2026-12-16 ([exchange and membership](../roym-exchange-membership/change.md), question 19). |
| Removal time | One SynOrg running both roles removes a suspended member at once, as today. Across SynOrgs, removal takes up to the cache time. The client's own check still shows the revocation at its next look. |
| Moderation | The exchange signs decisions about an intent or an opinion on that exchange (spam, its own content rules). The authority signs decisions about a member. Both use `moderation-decision`, with a different signer and scope. |
| Scope | The publishing policy checks that the credential's scope covers the intent's category. |
| Client trust | The client keeps its own list of trusted authorities, separate from its list of exchanges. A credential from an authority not on the list shows as "unknown authority". This replaces pinning "which group a directory speaks for". |
| Open exchanges | Allowed. Their results show "no credential". |
| Dependencies | The exchange calls authorities and friend exchanges at runtime by DID, as clients call directories today. An authority depends on nothing. A forwarded request carries the list of exchanges it has passed, so friends cannot form a loop. |

### Federation

- A participant can add many exchanges. The search client fans out to each one, as today.
- An exchange keeps a list of **friend exchanges**. It forwards each search, for offerings or for wants, to the friends it chooses, and answers with its own and its friends' results together.
- **Hop count.** A search carries a hop count and the list of exchanges it has passed. The client chooses the count, default 1. Each exchange lowers it to its own limit, at most `MAX_HOPS`, and never forwards to an exchange already on the list. A friend that gets a count of 0 answers from its own index only. `MAX_HOPS` is 1 in M08F, so a search goes one hop at most; the count, the list and the time budget let a later change raise it. Decided by the owner on 2026-12-16 ([exchange and membership](../roym-exchange-membership/change.md), question 17, changed after the plan review). It replaces the first rule, "one hop only".
- **The friend sees the forwarding exchange, not the client.** This also hides who searched from the friend. The friend applies its own rate limit per forwarding exchange.
- **Time budget.** Each request carries the time that its caller waits. An exchange gives its friends its own budget minus a fixed time for its own work, and answers with what it has when that time ends. A friend that does not answer in time is left out, and the answer names it, so the client can search that friend directly ([exchange and membership](../roym-exchange-membership/change.md), questions 8 and 17).
- **Merge rule for v1.** Relevance scores from different exchanges cannot be compared, because each exchange ranks by its own rules. So the merge does not compare them:
  1. The exchange's own results first, in its own order.
  2. Then the friends' results, taken one from each friend in turn (round robin), each friend in its own order, up to a cap per friend (10).
  3. The same intent (same id and version) from several sources is shown once, with every source listed.
- **Every result keeps its source and its original signature.** The forwarding exchange can leave a friend's result out, but it cannot change one without breaking the publisher's signature. The search client verifies every record itself, and credentials from unknown authorities show as unknown, as for any result.
- **Reads of evidence and opinions are forwarded the same way.** A reader asks its own exchange about a party. That exchange answers from its own store and forwards the question one hop to its friends, with the same hop count, time budget and merge rule. Every answer keeps its source exchange and its original signatures, and the client verifies them.
- The client can also search a friend exchange directly. An exchange may show its friend list for this, mainly when a search finds nothing.
- One exchange is one index. Sharding one exchange's index across many nodes moves to Milestone 7.

### Reputation, evidence and opinions

Roym keeps two kinds of input apart:

- **Evidence** is signed fact: a receipt, a decline, a refusal, an unanswered demand. It either verifies or it does not.
- **Opinion** is a party's signed, subjective view. It verifies as "this author said this", never as "this is true".

The reader's node gathers evidence from three sources and opinions from the parties to each deal. It shows them **side by side, labelled, never merged into one number**. What each source may show follows [Disclosure of deal evidence](#disclosure-of-deal-evidence).

**1. Records the participant shows.**
- Signed receipts, EEPs and declines that the participant holds, plus its standing card.
- The reader counts **distinct counterparties**, gives less weight to a counterparty that appears in many places in the reader's own view (inverse frequency), and counts mutual pairs (A rates B, B rates A) only once.
- How a reader can check that a participant shows its whole history, and not only the good part, is set out in [reputation-design-note.md](../../../reputation-design-note.md). That covers a signed count, receipt sequence numbers and random sampling. The reputation module document decides how much of it v1 needs.

**2. Evidence from the reader's contacts.**
- The reader's node asks its direct contacts over Conversation. v1 asks one level. Asking the contacts of contacts, up to three levels, is later work.
- Answers are **first-hand signed records only**: evidence from the contact's own deals, and opinions the contact wrote itself. A contact never passes on someone else's opinion as its own.
- Distinct sources count, not distinct paths, and each source has a cap.
- No answer is not a penalty.
- A contact chooses whether to answer and how much to show. Questions are rate-limited.

**3. Evidence published to an exchange.**
- **Only recorded deals count.** A deal made in chat with no agreement leaves no evidence. An agreement that nobody closed still counts, and its open commitments show as unconfirmed (VX-55). This is why agreeing and closing must each cost one action (principle 13).
- **No agreement, no publish.** The publisher must be a party to an agreement that names the subject. The subject must be listed on that exchange. The publisher need not be a member. The exchange's publishing policy may require membership for evidence too.
- **Labelled by the publisher's standing.** Each record shows whether its publisher holds a credential from an authority the reader trusts (principle 8).
- The evidence record holds: the subject's signed agreement, with only the fields the publisher chooses to show and with amounts hidden unless the subject granted them; the outcome of each commitment; an optional opinion; and pointers to attachments.
- The exchange stores this **small signed record**, up to a size cap (to be measured). Large attachments stay with the publisher, behind a pointer.
- The subject can attach a **signed response**. This turns the evidence into a dispute.
- The publisher can **withdraw** only with a signed withdrawal, which stays visible with its label: settled otherwise, forgiven, or complaint withdrawn.
- The exchange never turns evidence into a verdict. Retention follows the exchange's stated policy.

**Opinions from both parties.** Each side of a deal has a view of the other, so both can record it.

- After an agreement, **each party may sign an opinion** of the deal and of the other party: a short text, and optionally a coarse rating (0, 1, 2 or none). The opinion names the agreement. The party that delivered can review the party that paid, in the same way. The rating lives only in the opinion. The fulfilment receipt stays a pure fact, as `[P2P-REP]` describes satisfaction as a separate signal that points to a receipt.
- **The author decides who sees it.** An opinion the author holds is shown to a third party only when that party asks and the author agrees.
- **Nobody can block an opinion about a real agreement.** If the subject had to agree, every bad opinion would be hidden, and the good ones would mean nothing. The subject is protected in other ways: the opinion must name a real agreement between the two, and the subject can attach a signed response, or show its own opinion of the same deal next to it.
- Opinions follow the same rules as other published evidence: one per party per agreement, a credential label, a signed response, a visible withdrawal.

**Publishing an opinion to an exchange.** Both opinions of one agreement go to its **home exchange**, because only one place can pair them and reveal them together.

- A party may send its opinion to **its own exchange**. If that exchange is a friend of the home exchange, it forwards the opinion there, one hop. Otherwise the party's node sends it to the home exchange directly.
- A deal with no home exchange has no published opinions. Each author keeps its opinion and shows it on request.

Three steps, in order:

1. **Write, sealed.** Each party sends its opinion inside a **writing window** after the agreement closes (14 days is a first value to tune). The home exchange shows it to nobody yet. "Sealed" means the exchange holds it back. It is not encrypted, so the exchange itself can read it, and the parties trust the home exchange for this.
2. **Reveal to each other.** When both parties have written, or the writing window ends, the exchange shows each party the other's opinion. The public still sees nothing. Neither party could read the other's opinion before writing its own, so neither can answer it with revenge.
3. **Resolve, then publish.** A **resolution window** follows (7 days is a first value to tune). The parties can talk, fix the problem, or agree a refund. In this window:
   - An author can withdraw its opinion, or replace it with a revised one. The published opinion is labelled "revised during resolution".
   - A revision can raise the coarse rating, never lower it. A party that read a bad opinion therefore cannot make its own worse in return. Text changes cannot be checked this way, so the label is the only signal for them.
   - The subject can write its signed response.

   When the window ends, the exchange publishes the current versions with their responses. After that, the normal rules apply: a response at any time, and a withdrawal stays visible with its label.

**Content rules (later).** An exchange may later enforce stated content rules on published opinions, for example no abusive language and no personal data such as a phone number. It hides an opinion that breaks a rule with a signed `moderation-decision` that names the rule. It may never hide an opinion because it is negative. A hidden opinion stays with its author, who can still show it on request. v1 has no content rules.

**What evidence says about EEPs.** Each event points at one named party:

| Event | Evidence | About |
| --- | --- | --- |
| Redeemed | the holder's receipt | issuer, positive |
| Declined, with or without a reason | the issuer's signed decline | issuer; the reader judges |
| Unanswered past the window | mailbox `stored` receipt and the demand | issuer, weaker negative |
| Returned, delivery ended unconfirmed, EEP not reissued | the return endorsement, the agreement and the unconfirmed delivery | issuer, negative |
| Refused reissue | the issuer's signed refusal | the double spender if the reason holds; otherwise the issuer |
| One version endorsed twice | the two endorsements | the endorser |
| Two issuer-signed EEPs with the same `(id, version)` and different holders | the two EEPs | issuer, negative |
| Released by the holder | a signed release with its label | issuer; the event stays, labelled, and fades over time |

**Known limit: fake identities.** A farm of one-time fake identities, each with one fake deal, can create good-looking evidence and opinions in source 1. It can also publish them to an exchange in source 3, because a publisher need not be a member and the farm's fake identities are each other's counterparties. The defences are:

- **Credential labels.** Evidence from publishers with no credential from an authority the reader trusts is labelled as such (principle 8). A farm must get its identities admitted by a real authority to look equal.
- **Contacts.** Source 2 is the strongest defence: a farm has no real links into the reader's network.
- **Distinct counterparties** and inverse frequency in the reader's own view.
- The UI shows when a party is supported only by sources 1 and 3 with no trusted credential. A record or opinion that the reader published about that party also stops this warning, because the reader knows that deal.

Agree as listed and closing in one action make a fake deal cheaper: a script can agree and close in three calls. The defences above are on the reader's side, and they do not depend on how many steps a deal took. One more rule protects an owner from strangers who agree and never close: an unconfirmed commitment with no claim by its giver is not, on its own, negative evidence about that giver. A complaint about such a deal belongs in an opinion. Each agreement's progress record also states how it formed: from a quote, as listed with no action by the owner, or as listed after the owner confirmed. A reader may give the second kind less weight. This is a weak signal, because a script can also confirm.

### Event log and statement

- **The event log** is append-only, on the participant's node. It records: agreement signed; commitment settled or failed; EEP issued, redeemed, declined, split, set off, transferred, reissued, refused, expired. Each entry points at the signed record behind it. One writer keeps one log: agreement events are in `transaction`'s log, and EEP events will be in `obligation`'s own log. The statement joins both.
- Nothing reads the log in a way that can block, change or delay a deal.
- **Statement export (built in):** for a chosen period, every commitment given and received, with its resource kind, counterparty, unit of account and declared value. A mixed exchange appears like any other deal: each side's resources with their declared values.
- **Policy hooks are later work.** A policy package (for example from an accountant or a public body) would read the event log as an observer, on the participant's node, after the participant installs it. A hook that can block a deal before signing is added only when a real policy needs it.
- **Tax is not an acceptance rule.** Acceptance happens before a deal. A person decides it at quote time, or by the tap on an offering agreed as listed (VX-54). Tax is computed after a commitment settles.

### Analytics

- An exchange computes aggregates only over what it holds: published intents, published evidence and opinions, and counts of searches (its own and forwarded ones). Examples: the median review rate per category, supply and demand gaps per category and area (offerings against wants), flagged clusters of fake reviewers, and redemption statistics per issuer from published evidence.
- An aggregate is shared, with users or with friend exchanges, only when it covers at least a minimum number of participants (10 is a first value to tune).
- **Suggestions for one participant are computed on that participant's node**, from the exchange's aggregates and the participant's own records. The exchange does not profile individuals.
- Aggregates are labelled as the exchange's calculation.

### Mailbox change

EEP redemption demands and reissue requests use the [service mailbox](../service-mailbox/change.md). One addition is needed. Today the mailbox answers `deposit` with `stored`, and the change document does not say that this receipt is signed (unverified against the code). This change asks the mailbox to **sign** its `stored` receipt: deposit id, destination, message hash and time. The mailbox is a third party, so its signature proves that a message was deposited for the destination at that time. It does not prove what the message said, because the message is sealed. M06D did not add it. It is built at the start of M08E, before EEPs.

### Lessons from existing systems

| System | What we take | What we avoid |
| --- | --- | --- |
| Community Exchange System (CES) | Each community runs itself; a trade between exchanges should feel like a local one | A central bridge and a central exchange-rate setter; unsettled imbalances between exchanges. Our exchanges hold no balances, so neither applies. |
| Credit Commons Protocol | A tiny, fixed set of states; rounding rules decided before code | A workflow that every node on a path must share; an admin who undoes completed deals |
| Circles | Each holder decides whom to accept, with a limit | Free value for every account, which made fake accounts pay off |
| XRP Ledger issued currencies | A holder limit per issuer; issuer powers that are visible | "Rippling", where balances moved through accounts not taking part in the payment. Only our issuer reissues, so this cannot happen. |
| Holochain mutual credit and Valueflows | The words resource, intent, commitment, economic event; both sides of a deal as the same shape | Countersigning, which does not stop double spends; importing the whole Valueflows model |
| Cashu and Fedimint | Reissue = invalidate the old EEP and issue the new one in one step; a final expiry ends the issuer's duty | Undefined half-finished swaps, and bugs in backup and restore. Hence the idempotency and restore rules above. |
| Multilateral trade credit set-off (MTCS), Cycles | Loops of debt can be cancelled with consent | One solver that sees everyone's debts |
| Sarafu commitment pools | EEPs from many local issuers can be swapped for each other | A shared pool that holds everyone's EEPs, with a steward who sets its rules. Bundles sold by one participant cover the same need without shared custody. |
| Two-sided reviews (Airbnb, eBay) | Both sides review each other; reviews revealed together | Retaliation: eBay stopped sellers giving buyers negative feedback in 2008 because of revenge reviews. Reveal-together rules address this without silencing one side. |
| SD-JWT (selective disclosure for signed tokens) | One salt per field and a signed list of hashes | Inventing our own disclosure format |

### Rejected options

- **Separate words for what is offered and how it is paid** ("offering" against "medium"). It made one side of every deal look like the seller and the other like the payer, and a mixed exchange did not fit either word. Every side now gives resources. The words **asset** (suggests ownership and finance, and a service is not owned), **good** (excludes services in plain English) and **consideration** (a legal term, hard for many readers) were also considered for "resource".
- **Two separate protocols for Want-Bid and List-Search.** Double the states and records, and deals made in different ways could not be compared. One flow after the first quote.
- **Other names for the EEP.** Each one says more, or something else, than an earnest effort:
  - **IOU** stands for "I owe you" and reads as a debt.
  - **Voucher** reads as a prepaid entitlement that a shop must honour, like a gift voucher. In EU VAT rules a voucher is something there is an obligation to accept (from memory, not checked).
  - **Token** reads as a crypto token. In India, a cryptographic token with value that can be transferred may fall under the tax law's "virtual digital asset" category (from memory, not checked).
  - **Note** first means a currency note in India and in British English.
  - **Endeavour** is close in meaning, but in UK-style contract law "best endeavours" is a strong duty to take all reasonable steps.
  - **Good faith** is a legal term with a low bar: honesty, not effort.
  - **Coupon, chit, pledge, hundi, bond** each already name an entitlement or a regulated thing.
- **A strong promise to redeem** ("I will redeem this EEP"). It is worth more to a holder, but it looks like a debt and draws in more law and regulation. It would also make every honest hardship decline a breach. The earnest-effort sentence keeps the face value meaningful without that.
- **A personal text from the issuer on each EEP.** It would let issuers weaken or strengthen the standard promise, and readers could no longer compare EEPs. Thanks between the first two people belong in an opinion.
- **Opinions sent to any exchange.** The two opinions of one deal could land on different exchanges, and the sealed reveal could not pair them. They go to the home exchange, through a friend exchange if needed.
- **One global credit balance per identity (mutual credit).** It loses who owes whom. A balance can prove "gave at least X" but not "has X left", because nothing stops showing an old history.
- **Circles or a clearing service per group.** It needs groups and an operator. Acceptance is the peer's own choice.
- **A shared EEP pool** (as in Sarafu commitment pools). Many people deposit EEPs into one common reserve, and it swaps any EEP for another at set rates, with no person on the other side of each swap. It needs one shared record of the pool and someone who controls it: a shared ledger and a custodian, which principles 2 and 11 rule out. A participant who collects EEPs and sells them as a bundle gives most of the same use, and is supported once transfer is enabled.
- **Atomic bundles.** Every issuer in the bundle would have to act together. Each EEP settles on its own instead.
- **Accepting any newer EEP version whose issuer signature verifies.** A leaked, expired delegated key could sign a back-dated forgery. Catch-up is allowed only after a known restore and only for versions dated after the backup.
- **Salting only the agreement receipt.** The receipt points at the whole quote, so showing the quote would show every hidden field. Disclosure covers both records.
- **Requiring the other party's consent to disclose any deal evidence.** Every bad outcome would be hidden. Outcomes need no consent. Amounts still do.
- **Reviewer pseudonyms with free context keys.** A person can make any number of keys, so the distinct-reviewer count would break. Deferred until an authority can attest one key per member per context.
- **Policy hooks in v1.** No policy package exists yet, so hooks would have no users. The event log, which the statement needs anyway, is built instead, and hooks can read it later.
- **Witness committees for EEPs.** Waiting for the issuer's reissue already stops a double transfer. Witnesses cannot stop over-issuance, which is not a fork. They would also bring an unsolved problem: who chooses the witnesses.
- **A published Merkle sum-tree commitment of outstanding EEPs.** It is real work, and it proves only a lower bound. The outstanding total cannot separate "can deliver" from "holders went dormant". Redemption evidence is the faithful signal. Recorded as a later option.
- **A configurable state-machine engine per offering.** Strangers could not compare states, and evidence would lose meaning.
- **An independent unit of account.** The rule "redeem at list price" has no meaning unless EEPs and offerings use the same unit, and offerings are priced in a currency.
- **A non-transferable flag on EEPs.** Not needed. Transfer is always confirmed by the issuer.
- **A separate record for investment claims.** Every EEP is already a claim on future output. A second record would add nothing that an EEP does not have.
- **Multi-party atomic swaps.** Bilateral steps give the same netting, and each step is safe alone.
- **Forwarding searches more than one hop in M08F.** Later. M08F builds the hop count, the loop list and the time budget, with `MAX_HOPS` 1. A raise needs a bound on the results the client checks, room in the dispatch time limit, and a per-part result cap (backlog row "Forward searches more than one hop"). One hop gives most of the reach.
- **Merging results by relevance score across exchanges.** Each exchange ranks by its own rules, so the scores mean different things. Own results first, then friends' in turn.
- **The subject's consent before an opinion is shown.** Every bad opinion would be hidden. The subject gets a response and its own opinion instead.
- **Opinions only from the party that received a service.** Both sides take a risk in a deal, so both can review.
- **Publishing opinions as soon as both are revealed.** The parties would have no time to fix a problem before it is public. The resolution window gives them that time.
- **Free revision during the resolution window.** A party could read a bad opinion and then lower its own rating in return. Revisions can only raise the rating.
- **A rating inside the fulfilment receipt.** It would put pressure on the receiver at signing time, give only one side a rating, and mix a fact with an opinion.
- **Pointer-only evidence on the exchange.** Evidence would vanish when the publisher is offline, often a phone. A subject could also press the publisher to delete it quietly.
- **A provider-side trusted execution environment or a notary to vouch for reviews.** The owner controls the hardware, and a notary learns who reviewed whom.
- **Tax as an acceptance rule.** It would give tax the power to block deals, which v1 does not need.

## Open questions

- **Legal review.** Closed by the owner on 2026-10-26: Roym builds transfer and keeps faithful records. Whether EEPs count as payment instruments or as "virtual digital assets" for tax in a country is for participants and operators to judge, not a gate on the build.
- **How far source 1 goes in v1.** Recommendation: distinct counterparties, time active, and counts labelled "stated by the participant". Signed counts, receipt sequence numbers and random sampling (from the reputation design note) later. The reputation module document decides.
- **Asking contacts.** How the asker hides which party it is interested in. Answered by the [reputation change](../roym-reputation/change.md) (D-RP-10): the question holds a salted hash of the party, with a new salt for each contact. This protects against an honest contact's node only, not against changed software.
- **A refused EEP in a bundle.** One payment commitment per EEP, which lapses when its EEP is refused, or one payment for the bundle with a rule for refunds. The obligation change document decides.
- **Bids on one want.** Whether a want shows bidders how many bids it has, and whether a wanter can close a want without answering each bid. Decided by the owner on 2026-12-16 ([exchange and membership](../roym-exchange-membership/change.md), questions 5 and 6): a want shows no bid count, and closing a want is one action that declines every open bid with `want-closed`.
- **First values to tune.** Starting points: standing cache 15 minutes; default EEP expiry 12 months; redemption notice at most 7 days (the mailbox's longest time-to-live); aggregates over at least 10 participants; opinion writing window 14 days and resolution window 7 days. The friend timeout is replaced by a time budget in each request, and the cap per friend is 10. Decided by the owner on 2026-12-16 ([exchange and membership](../roym-exchange-membership/change.md), questions 8 and 17). The evidence size cap is measured, not guessed (see [Notes for the module documents](#notes-for-the-module-documents)).
- **Showcase and fuel.** Whether an exchange may show a collage of offerings and let providers pay for slots with fuel (a balance held at one exchange, for that exchange's services only). The purpose is to make people aware of new developments and to encourage new offerings, not to push buying. Fuel must never change match results or their order. The exchange and membership module document must answer it before M08F starts. The checklist is in the M08F `task.md`, under "Open before planning". Decided by the owner on 2026-12-16 ([exchange and membership](../roym-exchange-membership/change.md), question 15): not in M08F. The backlog row keeps the checklist.

## Notes for the module documents

These are correct to leave out of the overview. They are listed so the module authors see them.

**Agreements**
- Use the SD-JWT disclosure format instead of inventing one. Both receipt halves sign the same list of hashes, and the quote author picks the salts.
- Mixed-exchange declared value: answered by the [agreements change](../roym-agreements/change.md), open question 1: the quote author writes every value, and the other party agrees by signing.
- VX-13, VX-14 and VX-27 can be checked only on one party's node, or only against the reference code. Word their tests that way.

**Obligations**
- Partial transfer: the issuer reissues two EEPs in one step. This covers "pay ₹200 with a ₹300 EEP".
- Use a unique insert on `(EEP id, version)`, like the seat claim, not a lock.
- EEP expiry and the envelope's `expires_at_secs`: checking an expired EEP as evidence needs `allow_expired`.
- New record and card types: EEP, acknowledgement, endorsement, refusal, demand, decline, swap. The Hub has seven fixed card templates today.
- The proof that a `stored` receipt covers a given demand (for example, re-sealing with a seed the holder reveals).

**Exchange and membership**
- Standing during search: use one batched "changes since" feed per authority, not one call per member. Answered: `membership.changes`.
- Make the same-SynOrg case the same code path, with a cache time of 0. Answered with the same feed path, woken on the same node by an event. A cache time of 0 would put an authority call on every anonymous search.

**Reputation**
- Show the issuer's price history around redemptions, because an issuer can lower the value of its EEPs by raising prices.
- The evidence size cap: measure a real record with two receipt halves and their delegation certificates. 2 KB is probably too small.

**Event log and statement**
- The statement also lists the EEPs outstanding (issued and held) at the start and end of the period, not only the flows.

## Tasks

Milestone 8 is split into sub-milestones, in dependency order. Each has a folder under `docs/planning/milestones/` and a row in [roadmap.md](../../roadmap.md). Each module below gets its own change document before its sub-milestone starts.

- [x] **M08A, open foundation.** [Roym open foundation](../roym-open-foundation/change.md): the participant rename, the federated query library, the event feed, remote clients, typed methods.
- [x] **M08B, language and structure.** [Roym multilingual foundation](../roym-multilingual/change.md): string catalog, local formats, taxonomy with attributes, language tags, search keys and FTS5, translation hook points.
- [x] **M08C, deal core and extensions.** Resource kinds. Commitments with kinds, states (each with a failure end), details and declared values, in one currency. Quote author as the single writer. Reserve and release hooks. Selective disclosure on the quote and the receipt. Agree as listed (instant or confirm first) and closing in one action. The event log and the statement export. [Roym extensions](../roym-extensions/change.md), with scheduling and one-shot. [Message forwarding](../roym-message-forwarding/change.md).
- [x] **M08D, intents and shop.** Offerings and wants as one intent record in `catalog`, with in-return terms. The accept-at-once or confirm-first mode stays on the offering record, as M08C put it there; D1 records that nothing moved. [Roym intents](../roym-intents/change.md), [Roym shop](../roym-shop/change.md).
- [x] **M08E, EEPs between two parties.** First: revocations gain `effective_from` and a reason, with the countersign rule after a key compromise, and the mailbox signs its `stored` receipt. Then the `obligation` service, deployed `public`, with its wire-reachable methods and mailbox paths: issue, redemption with the claim rule, decline, set-off, split signed by the issuer, expiry, holder acknowledgements, the restore rule, the per-issuer limit, the stated outstanding total. Work items: a wallet screen in the Hub and card types for EEP records.
- [x] **M08F, discovery and matching.** Wants and bids (Want-Bid) next to offerings and enquiries (List-Search), with one negotiation flow. [Roym intent matching](../roym-intent-matching/change.md). Split the directory into `membership` and `exchange`. Friend exchanges with one-hop forwarding and the v1 merge rule.
- [x] **M08G, reputation, evidence and opinions.** An ADR for the disclosure rule first. Evidence records, responses and withdrawals on the exchange, with credential labels. Opinions from both parties: sealed writing, reveal to each other, resolution window, then publish. Feedback that points at an extension step. Contact queries over Conversation, one level. The three-source view.
- [ ] **M08H, EEP transfer.** Endorsement, reissue, refusals, idempotency, bundles, two-party swaps, listing EEPs for trade. After M08G, so that a receiver can find an issuer's published evidence first.
- [ ] **Later: analytics and insight extensions.** Exchange aggregates with the minimum group size. Suggestions on the participant's node. Insight extensions (see [Roym extensions](../roym-extensions/change.md)).

**On approval**
- [x] (2026-12-26) Add rows to [deferred-backlog.md](../../deferred-backlog.md) for each non-goal that is postponed: multi-hop forwarding, contact queries beyond one level, index sharding to Milestone 7, the Merkle commitment option, shared EEP pools, investment features for EEPs, policy hooks and the pre-sign hook, reviewer pseudonyms and context keys, more than one currency per agreement, and exchange content rules for opinions.
- [x] Replace the Milestone 8 row in [roadmap.md](../../roadmap.md) with M08A to M08H (2026-10-26).

## Deviations

Written when the M08C C1 slice was planned (2026-11-15). The agreements
change doc refines each row below through its `AG-*` rows.

- **VX-10 is met through the scheduling extension's hook (M08C C3b1).** The
  giver's node reserves its own slot through `reservation.reserve` of the
  scheduling extension, also when the giver is not the quote author. There
  is no text change. Proved by `roym_booking_e2e` and the accept tests in
  `roym_transaction` (`tests/accept.rs`).
- **VX-2:** M08C builds the resource kinds `service-in-slot`,
  `goods-or-service` and `currency` on either side. EEPs on either side
  come in M08E and M08H.
- **VX-6:** M08C builds only List-Search (a quote that answers an
  enquiry), and a unit test that compares both quote forms (AG-3). The
  Want-Bid end-to-end test comes in M08F.
- **VX-12:** M08C makes each progress snapshot name every failed
  commitment, and the agreement names its giver. In C1, commitments end
  `ended-unconfirmed`; `failed` requires `commitment-failure` in C3b.
  Reputation shows it in M08G.
- **VX-54:** the owner can answer a tap as listed and an `instant` offering
  can form from one tap. A slot offering cannot yet show its free slots
  before the tap, because a searcher's node does not hold the owner's
  availability. The Hub shows "Ask" alone on such a hit. Choosing a slot
  before agreeing is in the deferred backlog (target TBD: M08D left it
  out, and its offering page shows "Ask" alone on a slot offering). The instant cap is checked again by the writer under its fence, so
  the one-place race named in the plan remains possible and is also in the
  backlog.

- **VX-45, VX-46, VX-55 (M08C C6a):** C6a implements the node-side event log derive step, event log query, statement export, and agreement closing on the node. VX-45's "agreement signed" event is named `agreement-formed`; EEP events are deferred to M08E. VX-46 is satisfied through the statement export rules defined in AG-29. Hub screens for mixed quote builder, agreement actions, and statement export land in C6b.

- **VX-2, VX-7, VX-55, VX-56 (M08C C6b):** C6b adds the Hub screens: the quote builder for mixed commitments on either side, live totals and difference (AG-23), the combined change summary (AG-47), the one-action close list and settlement dialogs (AG-46), and the statement downloads (AG-29). The test columns of VX-2, VX-7, VX-45, VX-46, VX-55 and VX-56 name the files that prove them.

**Written when the M08C C8 slice closed out (2026-11-28).**

- **VX-45: one event log per writer, and the statement joins them.** Agreement events are in `transaction`'s log. EEP events will be in `obligation`'s own log. The statement joins both. One writer per log, and each log is repaired by its own derive step. The VX-45 criterion text stays as written.
- **The overview now describes what M08C built.** The agreement life, the declared value, selective disclosure and the card count follow the agreements change. The term "barter" is gone; the text says "mixed exchange".

**Written when M08D closed out (2026-12-06).**

- **VX-1 is met through IN-3.** One identity saves an offering and a want on one node with no role switch.
- **VX-4:** the M08D part was the record only (IN-5: no address field; one `Named` area or one `Circle` of at least 1,000 m with its centre rounded to 0.01 degree). M08F F2 adds publishing wants, exchange refusal of a non-approximate area with `want-area`, and the Hub's address warning. A `Named` label is still free text (backlog).
- **VX-54, the M08D part.** The offering page and each browse result offer "Agree as listed" (with the chosen variant) and "Ask" (SH-16, through AG-44). Choosing a slot before the tap is not built: the offering page shows "Ask" alone on a slot offering, as a directory hit does. Target TBD (M08D task.md, section 6, question 1).
- **More offering kinds for agree as listed are not built.** Per hour, per unit, by quote, before tax, at the receiver's address, and an offering that accepts no currency stay refused. Target TBD (M08D task.md, section 6, question 2; backlog row "Agree as listed refuses some offerings").
- **The price is its own block.** `PaymentTerms` did not become the `accepts` list as a whole: the price stays a `Price` block, and only the payment methods and the payee moved into the `currency` entry (intents change, "Differences from the overview and sibling changes").

**Written when M08E closed out (2026-12-15).**

- **VX-13 to VX-24, VX-49 and VX-50** are met through the OB rows [roym-obligations](../roym-obligations/change.md) names in each Test cell.
- **VX-15:** met for an issuer whose record names a mailbox (`roym_eep_demand_mailbox_e2e.rs`); for an issuer with no mailbox, the demand waits in the holder's outbox and arrives only when both nodes are online ([roym-obligations](../roym-obligations/change.md), "An issuer or holder with no mailbox").
- **VX-16:** met as a visible warning, not a block. The holder's node never accepts a quote that answers a demand on its own, and shows both values (`"above the listed price"`) before the person signs (OB-19).
- **VX-17:** met for option A (reinstate when the issuer made no claim of delivery); option C was rejected in M08G (D-RP-7 of the [reputation change](../roym-reputation/change.md)), so option A is the final rule.
- **VX-18:** the issuer's node signs every split with no person action, inside fixed limits, and declines above them with `split-limit`.
- **VX-24:** a fork is detected and proved; settling one is M08H.
- **VX-45 and VX-46:** EEP events live in `obligation`'s own log, and the statement takes its EEP section from `obligation.statement-part`.
- **Close-out items done in living docs:** `[APP-ESC]` in [system-requirements-spec.md](../../../system-requirements-spec.md) describes EEPs, and [system-architecture.md](../../../system-architecture.md) removes the legal review gate for mutual credit.

**Written when F2 built Want-Bid (2026-12-19).**

- **VX-3, VX-4, VX-6, VX-52 and VX-56** are met as the Test cells name; the offline two-exchange close is tested by `a_want_published_to_two_remote_exchanges_leaves_both_even_after_one_restarts`, and `home_exchange` opinions themselves arrive in M08G.
- **Close-out items done in living docs:** `[P2P-DSC]`, `[DIR-SYN]`, the integrated experience spec, developer guide and terminology now describe wants, bids, `published_to` and `home_exchange`.

**Written when M08F closed out its build (2026-12-24).**

- **VX-33 to VX-36** are met through the EM rows named in each Test cell. Federation is one hop: the client chooses 0 or 1, and `MAX_HOPS` stays 1.
- **Close-out items done in living docs:** the requirements, the architecture, the integrated experience spec, the developer guide and the terminology describe friend exchanges.

**Written at the M08F close-out audit (2026-12-26).** Every row that M08F owns is met: VX-3, VX-4, VX-6, VX-30 to VX-36, VX-56 and the record part of VX-52. This change stays `draft`. What is left:

- **M08G:** VX-37 to VX-44, VX-51, the opinions part of VX-52, and VX-53.
- **M08H:** VX-25 to VX-29.
- **Later (analytics):** VX-47 and VX-48.

**Written when M08G closed out (2027-01-01).** Every criterion that M08G owns
is met through the `RP-*` rows named in its Test cell: VX-37 to VX-44, VX-51,
the opinions part of VX-52, VX-53, and what a reader sees for VX-12 and VX-55.
This change stays `draft`: VX-25 to VX-29 (M08H), VX-47 and VX-48 (later) are
left. The differences from this overview are listed in the
[reputation change](../roym-reputation/change.md), "Deviations". The ones that
narrow what this document says:

- **VX-17:** option C (reinstate an EEP on a signed "not received") is
  rejected. "Not received" is a field of the evidence record. It changes no
  deal and no EEP.
- **VX-12:** a signed failure is shown for published evidence only. A deal that
  a person or a contact shows carries the writer's progress report, which names
  nobody.
- **VX-38:** there is no grant, so deal evidence never shows amounts or payment
  details.
- **VX-52:** no exchange relays an opinion. Each party sends its own opinion to
  the home exchange directly, so the case "through a friend exchange" does not
  exist.
- **Inverse-frequency weighting of counterparties** ("Reputation, evidence and
  opinions" and "Known limit: fake identities") is not built.

**Written while building H1 part 2 (2027-01-02).**

- **VX-26 proof wording.** The overview says "two signed endorsements as proof". The obligations document adds the refusal and time rules; the criterion row names them.
- **VX-27 reasons.** The fourth allowed reason is `eep-not-transferable`; `version-unknown` and `endorsement-ended` are signed values but no allowed reason. The "Transfer and reissue" section already states this.
- **"Chain length".** A transfer does not pass through several holders before the reissue (owner, open question 24). One transfer at a time.
- **The deal and Hub part is built.** `eep-transfer` is a commitment kind with the state table of the agreements document. The old rule "a chain has not yet been reissued" does not apply.

## Close-out

Before merge, update the living docs so they describe the result, then set `status: done` and fill in `living-docs-touched`. Expected changes:

- `docs/system-requirements-spec.md`: replace the native ledger token in `[APP-ESC]` with EEPs; replace the EMA score in `[P2P-REP]` with the three-source evidence view and two-sided opinions; move the leaf shards of `[P2P-DSC]` to Milestone 7; add the participant role, resources, wants, the two ways to start an exchange, commitments, one-hop forwarding and the event log.
- `docs/roym-integrated-experience-spec.md`: roles, the Records table, the transaction state, search (D1), the "Not in the first release" list, and the rule "Payment evidence is not a public listing field", which this change narrows to amounts and payment details (see [Disclosure of deal evidence](#disclosure-of-deal-evidence) and its ADR).
- `docs/system-architecture.md`: the new and split services. Remove the legal review gate for mutual credit, by the owner decision above.
- `docs/TERMINOLOGY.md`: the terms in this document.
- `docs/reputation-design-note.md`: align it with the reputation rules here.
- `docs/planning/roadmap.md`: the M08A to M08H rows.

Record anything postponed in [deferred-backlog.md](../../deferred-backlog.md).
