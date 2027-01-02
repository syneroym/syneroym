---
status: done
living-docs-touched:
  - docs/system-requirements-spec.md
  - docs/roym-integrated-experience-spec.md
  - docs/developer-guide.md
  - docs/system-architecture.md
  - docs/planning/traceability-matrix.md
  - docs/TERMINOLOGY.md
  - docs/demo/demo.md
  - AGENTS.md
  - docs/decisions/0031-node-local-wake.md
  - docs/planning/deferred-backlog.md
demo:
  - crates/substrate/tests/e2e/demo/50-roym-deal.spec.ts
  - none: background driver has no new user-visible screens or commands; covered by two-node e2e tests (C3c1)
  - crates/substrate/tests/e2e/demo/70-roym-shop.spec.ts
  - crates/substrate/tests/e2e/demo/80-roym-eeps.spec.ts
  - crates/substrate/tests/e2e/demo/81-roym-eep-demand.spec.ts
  - crates/substrate/tests/e2e/demo/91-roym-want-bid.spec.ts
---
# Roym agreements

*Reader: developers who plan and build M08C (deal core and extensions), and the project owner, who makes the product decisions listed under [Open questions](#open-questions).*

This is the **agreements module** change document of the [Roym Value Exchange](../roym-value-exchange/change.md) (the overview). The overview gives the rules. This document gives the exact formats: the records, their fields and limits, the states, the disclosure encoding, the event log, the statement and the methods. It follows the overview's rules. Where it refines or differs from the overview or a sibling change, the difference is listed in [Differences from the overview and sibling changes](#differences-from-the-overview-and-sibling-changes), with the document that is updated at close-out.

Related documents:

- [Roym extensions](../roym-extensions/change.md): the `details` block, step records, and the reserve, confirm and release hooks. This document defines only the points where they connect to agreements.
- [Roym message forwarding](../roym-message-forwarding/change.md): forwarding a quote as itself (FW-7).
- [Roym multilingual foundation](../roym-multilingual/change.md): language tags, author translations, and the two "what I viewed" fields of an acceptance (ML-18).
- [Integrated experience spec](../../../roym-integrated-experience-spec.md): today's transaction rules. Terms such as **quote author** and **counterparty** are defined in [TERMINOLOGY.md](../../../TERMINOLOGY.md).

## Terms

Terms from the overview (participant, resource, resource kind, commitment, commitment kind, declared value, unit of account, enquiry, bid, quote author, agreement, economic event, event log, statement, EEP) keep their meaning. This document does not use the overview's term "barter". Every agreement has one shape, with any mix of resources on each side, and an agreement without money follows no special rule. New terms here:

- **Hub:** the Roym app screens a participant uses. Each participant's own node serves them, from its `web` service (`crates/roym_web/ui`). The Hub is not a shared server or meeting place. When this document says "the Hub shows", it means the participant's own app computes and shows it.
- **Deal:** one quote id (`quo_…`) with all its versions, the enquiry it answers, and the agreement if one forms. The quote id stays the same across versions. One enquiry can lead to several deals, for example two different offers, and each deal can form its own agreement. See [Deal rules](#deal-rules).
- **Agreement id:** the `record_id` (`rec_…`) of the quote version that both parties accepted. Today's code already uses this value as the agreement id (`payment.agreement`, `fulfilment.agreement`).
- **Writer:** the quote author's `transaction` service. It is the only node that writes the agreement's state.
- **Progress snapshot:** a signed record, written only by the writer, that states the agreement's state and each commitment's state at one moment. It replaces today's `booking-progress`.
- **Half:** one party's signed record of a two-party fact, for example one side of the agreement receipt. "Signed by both" means one half from each party, as today.
- **Hidden field:** a field of a quote whose value is not in the signed record. The record holds only a hash of it.
- **Salt:** a random value mixed into a hidden field's hash, so the value cannot be guessed from the hash.
- **Disclosure:** the salt, the field name and the value of one hidden field, encoded as one string. Whoever holds a disclosure can show that field to someone else. The format is SD-JWT's (see [Selective disclosure](#selective-disclosure)).
- **Digest:** the hash of one disclosure. The signed record holds the digests.
- **Presentation:** what a party gives a third party to show a deal: signed records plus the disclosures it chooses.
- **Reservation:** a short hold on a resource (for example a seat in a slot), taken by the node of the party that gives the resource (see [Who reserves](#who-reserves)). See [Roym extensions](../roym-extensions/change.md).

## Problem

Today a Roym deal has one shape. The counterparty pays money. The quote author does the work. The quote holds one `AgreedTerms` block with one amount, one scope and one optional slot (`crates/roym_core/src/transaction.rs:153`). Both halves of the `agreement-receipt` carry a plain copy of that block (`transaction.rs:234`). So does each `fulfilment-receipt` half (`crates/roym_core/src/fulfilment.rs:36`), and each `payment-acknowledgement` carries the amount, the method and the payment reference in plain form (`crates/roym_core/src/payment.rs:94`).

This has four results:

- **One deal cannot hold several things on each side.** A teacher cannot trade a lesson for a sack of wheat plus ₹100. The only shape is money for work.
- **A party cannot show how a deal went without showing what it cost.** Any receipt it shows carries the whole price. Reputation (M08G) needs outcomes without amounts.
- **There is no record of what a participant gave and received over time.** A participant who needs a statement for tax has to collect it by hand.
- **The deal core knows about slots.** The booking track, seat claims and slot ids are inside `transaction`. The [Roym extensions](../roym-extensions/change.md) change moves them out. The deal core then needs a generic shape that an extension can attach data to.

## What a participant can do after this change

- Make one agreement with several commitments on each side: a service, money, goods, and later EEPs.
- Exchange any mix of services, goods, money and later EEPs, on either side. Money is not required. Each commitment has a declared value in the agreement's one currency, so the two sides can be compared. Before signing, each party sees what it gives, what it receives, and the difference.
- See the state of each commitment, not only of the whole deal. When something fails, see which commitment failed and whose step is missing.
- Show a deal to someone else with chosen fields hidden, for example the price. The signatures still verify.
- Export a statement for a period: every commitment given and received, with its declared value.
- Agree to an offering with complete terms as listed, in one action (see [Agree as listed](#agree-as-listed)).
- Close its own side of a deal in one action: everything it gave, or everything it received.
- See, before agreeing, one combined summary of what changed from a quote's first version to its latest.
- Write a quote with most fields already filled from the offering and the author's own saved terms.

## Scope and non-goals

- In scope:
  - The record shapes of enquiry, quote (and bid), agreement receipt, progress snapshot, deal decline, commitment failure, and the per-commitment settlement records.
  - Resource kinds, commitment kinds, declared values, and one currency per agreement.
  - The `details` block's place inside a commitment.
  - States and transitions for the deal, the agreement and each commitment kind, with their failure ends.
  - The single-writer rule, and how the counterparty's copy stays in step.
  - The agreement side of reserve, confirm and release.
  - Selective disclosure on the quote, the agreement receipt and the settlement records.
  - Mixed exchanges: who writes the declared values, and how the Hub shows a difference between the two sides.
  - The event log and the statement export, with a defined section for EEPs that M08E fills.
  - Every new or changed `transaction` method, and whether it is wire-reachable.
  - What replaces today's quote, receipt and booking records, in place.
- Not in scope:
  - Extension manifests, step records, widgets, extension services and deal grants. They are in [Roym extensions](../roym-extensions/change.md). This document only names where they connect.
  - Message forwarding and signed message origins. They are in [Roym message forwarding](../roym-message-forwarding/change.md).
  - EEPs: their records, issue, redemption, decline, split, transfer and the `obligation` service. They are in the obligations change document (M08E, extended in M08H). This document reserves the three EEP commitment kinds and the statement's EEP section.
  - Wants, bids on wants, and the exchange (M08D, M08F). This document reserves the quote field that names a want.
  - Evidence, opinions, and the grant that lets a third party see amounts (M08G and its disclosure ADR).
  - The two C0 ADRs (deal grants; signed message origins and the forward mode). See [What the C0 ADRs must decide](#what-the-c0-adrs-must-decide).
  - Moving money, checking that a payment happened, or computing tax. Unchanged from today and from the overview.
  - More than one currency in one agreement.
  - Data migration. The product is not released. Records change in place.

## Acceptance criteria

Each row refines an overview criterion (`VX-*`), an extensions criterion (`EX-*`) or a multilingual criterion (`ML-*`), or adds a rule this document needs. "Test" names the kind of test that proves it. File names are filled in when the tests are written.

Kinds of test:

- **Unit:** a test of a pure function in `roym_core` (no host).
- **Service:** a test of one `transaction` service against a test host, with a controllable clock.
- **Two-node:** a substrate integration test with two nodes (`crates/substrate/tests`, using `SubstrateTestContext`).
- **E2E:** a Playwright test of the Hub.
- **One node only:** the rule can only be checked on one party's own node, because only that node holds the facts. A test on another node can only check that the rule is shown as "not checked".
- **Reference code only:** the rule is about what a node chooses not to do. Another node cannot observe it. The test runs against Roym's own code.

| ID | Criterion | Test |
| --- | --- | --- |
| **Participants and resources** | | |
| AG-1 | One identity is the quote author of one deal and the counterparty of another, on the same node, at the same time, with no role setting (VX-1). | Two-node: `crates/substrate/tests/roym_deal_e2e.rs` (`each_party_quotes_the_other_and_both_deals_agree`). |
| AG-2 | Each built resource kind can be given by either party: for every pair (giver, resource kind) the quote validator accepts the commitment (VX-2). M08C builds `service-in-slot`, `goods-or-service` and `currency`. M08E adds `eep` to the same table. | Unit: `crates/roym_core/src/deal/tests.rs` (`every_giver_can_give_every_built_resource_kind`), `crates/roym_core/src/deal/tests/eep.rs` (`either_party_can_give_each_eep_kind`); Two-node: `crates/substrate/tests/roym_deal_e2e.rs` (`service_for_service_and_goods_deals_close`), `crates/substrate/tests/roym_eep_issue_e2e.rs` (`the_writer_issuer_issues_to_the_counterparty`, `the_counterparty_issuer_issues_to_the_writer`). |
| AG-3 | A quote that answers a want and a quote that answers an enquiry produce the same agreement receipt and the same progress snapshot. The receipt does not carry the `answers` field (VX-6). M08C builds only enquiries. M08F adds the Want-Bid end-to-end test. | Unit: `crates/roym_core/src/deal/tests.rs` (`quote_for_an_enquiry_and_for_a_want_give_equal_receipts`). Built in M08F: `crates/roym_web/tests/dual_build_parity/want_bid.rs` (`scenario_want_bid_accept_and_withdraw_declines_a_second_bid_parity`) and `crates/substrate/tests/roym_want_bid_e2e.rs` (`want_publish_find_bid_revise_and_accept_parity`). |
| **Agreements and commitments** | | |
| AG-4 | One agreement holds 1 to 16 commitments. Each names its giver, its resource kind, its commitment kind and its declared value. All declared values are in the agreement's one currency (VX-7). | Unit: `crates/roym_core/src/deal/tests.rs` (`commitment_count_table`, `missing_or_wrong_commitment_fields_are_refused`), `crates/roym_core/src/deal/tests/eep.rs` (face-value cases), `crates/roym_core/src/eep/tests.rs` (`an_unknown_currency_and_a_face_value_out_of_range_are_refused`); Two-node: `crates/substrate/tests/roym_statement_e2e.rs` (`both_sides_close_a_three_commitment_deal`), `crates/substrate/tests/roym_eep_issue_e2e.rs`. Built in M08H part 1 for the records and service and part 2 for the deal table, track ends, pass and Hub: `crates/roym_core/src/deal/transition/tests/transfer.rs` (`eep_transfer_table_covers_every_state_and_event`), `crates/roym_core/src/deal/transition/tests/track_end.rs` (`transfer_and_after_chain_ends_follow_the_table`, `settle_waiting_cascades_a_chain_of_three`). |
| AG-37 | The service assigns commitment ids `c1` to `c16`, by position in the list. `quote.set` and `verify_quote` refuse any other id. The quote author never chooses one. | Unit: `crates/roym_core/src/deal/tests.rs` (`commitment_ids_must_follow_their_position`); Service: `crates/roym_transaction/src/app/quote_ops/tests.rs` (`deal_terms_input_assigns_commitment_ids_and_expiry`). |
| AG-5 | No commitment carries its own currency. A quote with a currency that `money::currency_minor_exponent` does not know is refused (one currency per agreement). | Unit: `crates/roym_core/src/deal/tests.rs` (`unknown_currency_is_refused`). |
| AG-6 | Each commitment moves only through the states of its kind, and every kind has a failure end. The agreement closes only when every commitment is final (VX-8). | Unit: `crates/roym_core/src/deal/transition/tests.rs` (`fulfilment_table_covers_every_state_and_event`, `currency_table_covers_every_state_and_event`, `eep_issue_table_covers_every_state_and_event`, `eep_return_table_covers_every_state_and_event`, `progress_apply_closes_only_when_every_commitment_is_final`). |
| AG-7 | A commitment that has not settled when its track window ends becomes `ended-unconfirmed`. The progress snapshot says whether the giver's half exists (`claimed`) (VX-8, VX-12). | Service: `crates/roym_transaction/src/app/tests/time.rs` (`unsettled_commitment_ends_unconfirmed_after_its_track_end`, `tick_before_the_end_changes_nothing`). |
| AG-8 | Each final failure state says what is known with no disclosures: `ended-unconfirmed` carries `claimed`, and `failed` and `cancelled` carry a reason code. The Hub words the two `ended-unconfirmed` cases differently: "the giver says it delivered; the receiver did not confirm" (`claimed: true`) and "nobody recorded anything" (`claimed: false`) (VX-12). | Unit: `crates/roym_core/src/deal/transition/tests.rs` (`ended_unconfirmed_says_whether_the_giver_claimed`), `crates/roym_core/src/presentation/tests.rs` (`outcomes_show_with_no_disclosures`); Hub: `crates/roym_web/ui/src/deals/agreement_panel.test.ts` ("renders ended-unconfirmed with two sentences"). |
| AG-9 | Only the quote author cancels, and only while every commitment is `promised` or `payment-requested`. Any other cancel is refused with `commitment-moved`. A cancelled agreement ends `cancelled`, not `closed`. | Service: `crates/roym_transaction/src/app/tests/cancel.rs` (`cancel_is_refused_once_a_commitment_moved`, `cancel_releases_writer_seat_holds`, `cancel_by_the_counterparty_is_refused`); Unit: `crates/roym_core/src/deal/transition/tests.rs` (`cancel_needs_every_commitment_open`). |
| AG-10 | Either party can decline with a signed `deal-decline` record: the counterparty declines a quote or withdraws its own enquiry, and the quote author declines an enquiry. Each node moves the deal (or the enquiry) to `declined` when it files the signed decline. A decline of any version ends the whole quote id. A repeated decline returns the same record. | Two-node: `crates/substrate/tests/roym_deal_e2e.rs` (`decline_reaches_the_other_node`, `enquiry_decline_and_withdrawal_reach_the_other_node`); Service: `crates/roym_transaction/src/app/tests/decline.rs` (`counterparty_can_decline_quote_v2_after_v1_refused`). |
| **Single writer** | | |
| AG-11 | Only the writer writes the agreement state. The counterparty's node files a progress snapshot only when the writer signed it, and only when its `seq` is higher than the one it holds (VX-9). | Unit: `crates/roym_core/src/progress/tests.rs` (`snapshot_from_another_signer_is_not_filed`); Parity: `crates/roym_web/tests/dual_build_parity/booking.rs` scenario 157. |
| AG-12 | A second, conflicting change gets a named conflict, never a merge. `agreement.accept` of a version that is not the latest one the counterparty holds answers `quote-superseded`. When the writer refuses an acceptance it files, it sends a snapshot with `seq` 1, state `not-formed` and a code from [Reason codes](#reason-codes), once: a later sync sends no second refusal for the same half. Two snapshots with the same `seq` and different content → `progress-fork`, and the first one is kept (VX-9). | Service: `crates/roym_transaction/src/app/tests/refuse/version.rs` (`accepting_a_superseded_version_is_refused`), `crates/roym_transaction/src/app/tests/refuse/writer.rs` (`two_syncs_send_one_refusal`), `crates/roym_transaction/src/app/sync/tests.rs` (`test_progress_fork_detection`); Two-node: `crates/substrate/tests/roym_deal_e2e.rs` (`refused_superseded_acceptance_shows_on_that_version`). |
| AG-35 | Every end of a deal ends its quote id. After `declined`, `expired`, `not-formed`, `cancelled` or `closed`, `quote.set` refuses a new version of that quote id with `quote-ended`. A new offer is a new quote id. Two quote ids that answer one enquiry may both form agreements. | Service: `crates/roym_transaction/src/app/tests/refuse/version.rs` (`revision_after_an_end_is_refused`, `revision_after_a_deal_end_is_refused_with_its_real_code`), `crates/roym_transaction/src/app/tests/decide.rs` (`two_quote_ids_for_one_enquiry_both_form`). Narrowed: see Deviations, "AG-35: after an accepted deal ends, `quote.set` is refused with `quote-already-accepted`." |
| AG-43 | `quoted → expired` and `accepted → expired` are computed on each node from `quote_expires_at_secs`. The writer refuses to countersign after the expiry by its own clock (`not-formed`, `quote-expired`). A countersigned half whose `issued_at_secs` is before the expiry moves the deal to `agreed`, even when it arrives after the expiry. | Service: `crates/roym_transaction/src/app/tests/refuse/writer.rs` (`two_syncs_send_one_refusal`, `a_countersigned_half_before_expiry_still_forms_the_agreement`); `crates/roym_transaction/src/app/tests/accept.rs` (`counterparty_files_author_countersigned_half_delivered_after_expiry`). |
| AG-41 | `agreement.accept` on the quote author's own node is refused with `writer-countersigns`. The counterparty always signs first. The writer countersigns only in `transaction.sync`. | Service: `crates/roym_transaction/src/app/tests/accept.rs` (`authors_own_accept_is_refused`); `crates/roym_transaction/src/app/tests/decide.rs` (`writer_countersigns_in_sync_and_sends_snapshot_one`). |
| AG-13 | Every state-changing call is idempotent. A repeated `agreement.accept`, `fulfilment.sign`, `payment.acknowledge` or `deal.decline` returns the record already made (today's `D-C8-6`). | Service: `crates/roym_transaction/src/app/tests/accept.rs` (`repeated_accept_returns_the_same_half`), `crates/roym_transaction/src/app/tests/settle.rs` (`repeated_sign_and_ack_return_the_same_record`), `crates/roym_transaction/src/app/tests/decline.rs` (`repeated_decline_returns_the_same_record`). |
| AG-42 | After a restore from an old backup, the writer's next snapshot has a `seq` higher than any of its own snapshots in the conversation. A restored writer whose decision row is `deciding` reuses the countersigned half and snapshot it already sent, and signs no second one. | Service: `crates/roym_transaction/src/app/tests/restore.rs` (`restored_writer_continues_seq_from_its_cards`, `restored_writer_reuses_its_sent_countersign`, `restored_writer_paginates_to_find_countersign_after_sync_window`). |
| **Reserve, confirm, release (agreement side)** | | |
| AG-14 | When the writer gives a resource that needs a reservation, it takes the fence and reserves in the order of [The writer's decision](#the-writers-decision). Two counterparties who accept quotes for the last seat: one agreement reaches `agreed`, the other ends `not-formed` with reason `slot-taken` (VX-10, EX-6). A crash after any step ends, after the next sync, in the same state as no crash, with two exceptions: a recovery after the quote's expiry ends `not-formed` with `quote-expired` and countersigns nothing, and a recovery whose `confirm` is refused ends `not-formed` with the extension's reason. After a refused `confirm`, every other reservation of the agreement is released, also a confirmed one. | Two-node: `crates/substrate/tests/roym_booking_e2e.rs` (`a_losing_concurrent_booking_is_arbitrated_and_the_winner_completes`); Service: `crates/roym_transaction/src/app/tests/decide.rs` (`losing_the_last_seat_ends_not_formed`), `crates/roym_transaction/src/app/tests/recover.rs` (`a_refused_second_confirm_releases_the_confirmed_first`, and the crash and recovery tests of that file). |
| AG-15 | When the counterparty gives a resource that needs a reservation (for example a service in a booked slot), its node reserves it before it signs its acceptance. If the reserve fails, it signs nothing, and `agreement.accept` answers `reserve-failed` with the extension's reason (VX-10, EX-5). | Service: `crates/roym_transaction/src/app/tests/accept.rs` (`counterparty_holds_its_own_seat_before_signing`, `taken_seat_answers_reserve_failed_and_signs_nothing`). |
| AG-16 | If the counterparty's confirm is refused after its reservation expired and the resource was given away, its node sends a signed `commitment-failure`. The writer marks that commitment `failed` with reason `reservation-lost` (EX-22). | Two-node: `crates/substrate/tests/roym_reservation_e2e.rs` (`the_writer_marks_a_failed_slot_and_the_giver_releases_it`); Service: `crates/roym_transaction/src/app/tests/commitment_failure.rs` (`a_refused_confirm_signs_one_failure_and_sends_it`), `crates/roym_transaction/src/app/tests/commitment_failure_writer.rs`; Parity: `crates/roym_web/tests/dual_build_parity/commitment_failure.rs` scenario 251. Narrowed: see Deviations, "AG-16: the test is in three parts, not one two-node test with a clock." |
| AG-36 | When a commitment ends `failed`, the writer ends every other commitment of the agreement that is still `promised` or `payment-requested` as `cancelled`, with reason `other-commitment-failed`, in the same snapshot. A commitment that already has a half keeps its own path. The giver's node releases the reservation of each commitment that ends `failed` or `cancelled`. | Unit: `crates/roym_core/src/deal/transition/tests.rs` (`a_failed_commitment_cancels_the_open_ones`); Service: `crates/roym_core/src/progress/tests.rs` (`failure_cascades_to_unsettled_commitments`), `crates/roym_transaction/src/app/tests/commitment_failure_writer.rs` (`a_commitment_with_a_half_keeps_its_path`, `each_giver_releases_the_reservations_of_ended_commitments`). |
| **Selective disclosure** | | |
| AG-17 | The quote, the agreement receipt, the settlement records and the progress snapshot carry no hidden value in plain form, and no value derived from one (for example the track end date, which is derived from `window`). A test serialises each signed payload and checks that no hidden value appears in it (VX-11). | Unit: `crates/roym_core/src/deal/sd/tests.rs` (`no_signed_payload_holds_a_hidden_value`). |
| AG-18 | A party shows its agreement to a third party with the price hidden and the scope shown. The third party's node verifies both receipt halves and the shown field (VX-11). | Unit: `crates/roym_core/src/presentation/tests.rs` (`agreement_with_price_hidden_and_scope_shown_verifies`); Two-node: `crates/substrate/tests/roym_disclosure_e2e.rs` (`a_third_node_verifies_an_agreement_with_the_price_hidden`). |
| AG-34 | A party shows a quote, before any agreement, with the price hidden and the scope shown. The third party's node verifies the quote and the shown field. When a presentation holds a quote and a receipt half, the verifier checks that their `terms` are equal (VX-11). | Unit: `crates/roym_core/src/presentation/tests.rs` (`quote_alone_with_price_hidden_verifies`, `quote_and_half_with_different_terms_are_refused`); Two-node: `crates/substrate/tests/roym_disclosure_e2e.rs` (`a_third_node_verifies_a_quote_before_any_agreement`). |
| AG-38 | A presentation verifier accepts a progress snapshot as the writer's only when its issuer equals the `signer_did` of the quote author's receipt half, or of the quote, in the same presentation. Otherwise it shows the snapshot as "writer not checked". | Unit: `crates/roym_core/src/presentation/tests.rs` (`snapshot_bound_to_the_quote_authors_half_is_the_writers`, `snapshot_from_another_key_is_writer_not_checked`). |
| AG-19 | The digest and the verifier follow RFC 9901. (1) Our digest function gives `X9yH0Ajrdm1Oij4tWso9UzzKJvPoDxwmuEcO3XAdRC0` for the RFC's disclosure string `WyJfMjZiYzRMVC1hYzZxMktJNmNCVzVlcyIsICJmYW1pbHlfbmFtZSIsICJNw7ZiaXVzIl0` (RFC 9901, section 4.2.3). (2) Our disclosure decoder accepts that string as written, with its spaces. The 16-byte salt rule (AG-21) is a Roym record rule, not a decoder rule, because the RFC's example salt is not 16 bytes. (3) Our encoder's output for a fixed salt is pinned by our own vector. (4) The verifier refuses a disclosure whose digest is not in the record, a digest that appears twice, a name that is not a hidden field of that object, a name that equals a visible field, and a value with a non-integer number. | Unit: `crates/signed_record/src/disclosure/tests.rs` (`rfc9901_digest_vector`, `rfc9901_disclosure_with_spaces_decodes`, `our_encoder_output_is_pinned`); `crates/roym_core/src/disclosure/tests.rs` (`a_disclosure_whose_digest_is_not_in_the_record_is_refused`). |
| AG-20 | Both receipt halves carry a `terms` object that is byte-identical, after canonicalisation, to the quote's `terms`. A half whose `terms` differ is refused when it is filed. | Unit: `crates/roym_core/src/deal/sd/tests.rs` (`both_halves_copy_the_quote_terms_byte_for_byte`); Service: `crates/roym_transaction/src/app/tests/refuse/terms.rs` (`a_half_whose_terms_differ_is_not_filed`); Service: `crates/roym_transaction/src/app/backup/tests/disclosures.rs` (`import_refuses_agreement_terms_that_differ_from_the_quote`). |
| AG-21 | Every quote version uses fresh salts. Each salt is 16 bytes (a Roym rule on top of RFC 9901). The counterparty's node refuses a quote with a salt of another length, or a salt used twice inside one record. Reuse across versions is the author's duty and is not checked. | Unit: `crates/roym_core/src/disclosure/tests.rs` (`a_salt_of_another_length_is_refused`, `a_salt_used_twice_in_one_record_is_refused`); Service: `crates/roym_transaction/src/app/tests/disclosure/cards.rs` (`each_quote_version_gets_fresh_salts`). |
| AG-40 | The `details` disclosure of one commitment is at most 8 KiB, encoded. All disclosures of one record are at most 96 KiB, encoded. `quote.set` refuses a larger quote with `quote-too-large`, and the Hub's quote form shows the size against the limit before the person signs. | Unit: `crates/roym_core/src/deal/sd/tests.rs` (`details_over_8_kib_is_refused`, `disclosures_over_96_kib_are_refused`); Service: `crates/roym_transaction/src/app/tests/disclosure/cards.rs` (`quote_set_refuses_quote_too_large`); Hub: `crates/roym_web/ui/src/screens/quote_size.test.ts`; E2E: `crates/substrate/tests/e2e/hub-helpers.ts` (the size line in `sendQuote`, used by stories 40 and 50). |
| **Mixed exchanges and declared values** | | |
| AG-22 | An agreement with no currency commitment forms and closes through the same code path as one with money. It still names a currency, and every commitment still has a declared value. No validator, state or card checks whether a currency commitment exists. | Unit: `crates/roym_core/src/deal/tests.rs` (`a_quote_with_and_without_money_validate_the_same_way`); Two-node: `crates/substrate/tests/roym_deal_e2e.rs` (`service_for_service_and_goods_deals_close`). |
| AG-23 | A declared value is an integer from 0 to 10^15 minor units. A `currency` commitment's value is at least 1. Before a party signs, the Hub shows the declared value of every commitment, the total that party gives, the total it receives, and the difference when they are not equal. A difference never blocks signing. No record stores the difference. | Unit: `crates/roym_core/src/deal/tests.rs` (`declared_value_range`). Hub: `crates/roym_web/ui/src/deals/deal_totals.test.ts`, `crates/roym_web/ui/src/cards/templates/quote_totals.test.ts`, `crates/roym_web/ui/src/deals/agreement_panel.test.ts`. E2E: `crates/substrate/tests/e2e/tests/roym-deal.spec.ts` (case 1, totals differ). |
| AG-33 | The receiver can settle a commitment with a `settlement_note` that says how it was really handed over. The commitment settles as usual, its declared value does not change, and `statement.export` shows the note on that commitment's row. The note is hidden like every other free text (AG-17). | Unit: `crates/roym_core/src/statement/tests.rs` (`settlement_note_is_present_on_row`); Service: `crates/roym_transaction/src/app/tests/statement.rs` (`statement_export_with_and_without_money`). |
| **EEP rules checked on the agreement side (built in M08E and M08H)** | | |
| AG-24 | **One node only.** The issuer's node refuses to sign a quote or an acceptance that makes it the giver of an `eep-issue` commitment while it has no active offering (VX-13; [roym-obligations](../roym-obligations/change.md) OB-12). The receiving node cannot know the issuer's full offering list. It shows "not checked" unless it found an active offering of the issuer that is valid now. | Built in M08E. Issuer-side service test: `crates/roym_obligation/src/app/issue/tests.rs` (`can_issue_refuses_no_offering_then_another_currency_then_allows`); the signing path: `crates/roym_transaction/src/app/tests/eep/filing.rs` (`quote_set_refuses_with_the_issue_code_and_signs_nothing`). The receiving node's label: `crates/roym_web/ui/src/cards/templates/templates.test.ts` (`a quote with an eep-issue commitment`). |
| AG-25 | **One node only.** The issuer's node refuses an `eep-issue` commitment whose face-value currency does not appear in its own active offerings, or whose face value is not an integer in minor units (VX-14; [roym-obligations](../roym-obligations/change.md) OB-13). The receiving node checks only the integer rule, and shows the currency rule as "not checked". | Built in M08E. Issuer-side service test: `crates/roym_obligation/src/app/issue/tests.rs` (`can_issue_refuses_no_offering_then_another_currency_then_allows`, `an_offering_with_no_price_offers_no_currency`); the integer rule: `crates/roym_core/src/deal/tests/eep.rs` (`the_face_value_is_one_to_ten_to_the_fifteen`). |
| AG-26 | (a) **Reference code only.** The refusal reason type of Roym's reissue code has the four allowed reasons of VX-27 (`double-spend`, `eep-claimed`, `eep-expired`, `eep-not-transferable`) and two values that are no allowed reason (`version-unknown`, `endorsement-ended`). The reissue handler returns a reissued EEP, a signed refusal with an allowed reason, or an internal error. The rule that any issuer refuses only for these reasons cannot be checked from another node. (b) On the writer's node, an `eep-transfer` commitment ends `refused` only when the writer holds the issuer's signed refusal with one of the four allowed reasons. An unsigned refusal, or one with an unknown reason, leaves the commitment `endorsed`. | Unit: `crates/roym_core/src/eep/transfer/tests.rs` (`refusal_reasons_split_into_allowed_and_not`, `refusal_answers_naming_and_version_rules`); service: `crates/roym_obligation/src/app/reissue/tests.rs` (`the_reissue_table_has_one_rule_per_row`). The commitment part uses `crates/roym_core/src/deal/transition/tests/transfer.rs`; the writer-node service cases are deferred. |
| **Event log and statement** | | |
| AG-27 | Every agreement event this node takes part in is appended to its event log exactly once. Each final state of a commitment has its own event: `commitment-settled`, `commitment-failed`, `commitment-ended-unconfirmed` and `commitment-cancelled`. Running `transaction.sync` again, or `eventlog.rebuild`, adds no duplicate (VX-45). | Unit: `crates/roym_core/src/eventlog/tests.rs`; Service: `crates/roym_transaction/src/app/tests/eventlog.rs`; Parity: `crates/roym_web/tests/dual_build_parity/statement.rs` (scenarios 267, 268, 269); Substrate: `crates/substrate/tests/roym_statement_e2e.rs` (`the_driver_logs_with_no_hub`). |
| AG-28 | Nothing on the deal path reads the event log. A full deal runs under a test host that records every data-layer read, and no read touches the `event_log` collection (VX-45). | Service: `crates/roym_transaction/src/app/tests/eventlog_reads.rs` (`full_deal_path_never_reads_event_log_until_list_called`). |
| AG-29 | `statement.export` for a period lists every commitment settled in that period, by the signed time of its settling half (`occurred_at_secs`), so both parties put it in the same period. It lists commitments given and received, with resource kind, commitment kind, counterparty, currency and declared value, and totals per currency. Commitments of agreements with and without money appear the same way (VX-46). | Unit: `crates/roym_core/src/statement/tests.rs`; Service: `crates/roym_transaction/src/app/tests/statement.rs`; Parity: `crates/roym_web/tests/dual_build_parity/statement.rs` (scenario 270); Substrate: `crates/substrate/tests/roym_statement_e2e.rs` (`both_sides_close_a_three_commitment_deal`). |
| AG-30 | The statement has an `eeps` section. Before the `obligation` service exists, it says `not-available`. With an `obligation` sibling, it lists the EEPs outstanding (issued and held) at the start and at the end of the period. If the sibling call fails, it says `unavailable` with the reason. It is never left out and never empty in place of an error. | Unit: `crates/roym_core/src/statement/tests.rs` (`eep_section_serializes_to_agreements_doc_json`); Service: `crates/roym_transaction/src/app/tests/statement.rs` (`statement_export_takes_the_part_or_says_why_not`), `crates/roym_obligation/src/app/statement_part/tests.rs` (`statement_part_lists_positions_and_events`); Parity: `crates/roym_web/tests/dual_build_parity/statement.rs` (scenario 270), `crates/roym_web/tests/dual_build_parity/eep_log.rs`; Substrate: `crates/substrate/tests/roym_eep_issue_e2e.rs`. |
| **Low-ceremony paths** (owner decision 2026-11-20, open question 13) | | |
| AG-44 | "Agree as listed" on an offering with complete terms sends one enquiry with `as_listed`. The quote author's node answers it with `quote.from-offering`: with no action by the owner in `instant` mode, or after the owner's one confirm in `confirm-first` mode. The counterparty's node signs its acceptance half with no further action only when `terms_from_offering` on its stored version equals the quote's disclosed terms as one value, with `quote_expires_at_secs` checked by range. Any difference, or a missing disclosure, shows the quote as a normal quote, and the person decides (VX-54). Before the tap, the screen with the action shows every term of the deal and the consent time ("What the person sees before the tap"). | Unit: `crates/roym_core/src/as_listed/tests.rs` (`each_mapping_row_builds_its_field`, `each_refusal_has_its_code`); Service: `crates/roym_transaction/src/app/tests/as_listed_terms.rs` (`a_changed_field_anywhere_in_the_terms_fails_the_check`), `crates/roym_transaction/src/app/tests/as_listed_accept.rs` (`a_quote_with_the_listed_terms_is_accepted_with_no_person`, `a_quote_that_differs_in_any_field_is_shown`, `a_quote_with_a_missing_disclosure_is_shown`); Hub: `crates/roym_web/ui/src/screens/as_listed_tap.test.ts`; Parity: `crates/roym_web/tests/dual_build_parity/as_listed.rs` scenarios 253, 254 and `dual_build_parity/intent.rs` scenario 296; Unit: `crates/roym_core/src/as_listed/tests/golden.rs` (`the_built_terms_equal_the_recorded_terms`); Demo: `crates/substrate/tests/e2e/demo/50-roym-deal.spec.ts`. D3a variants: `crates/roym_core/src/as_listed/tests/variant.rs` (the three reasons, the variant amount, the joined scope, the largest terms); `crates/roym_transaction/src/app/tests/as_listed_variant.rs` (the tap's row, the owner's answer and wait, the automatic acceptance, the status read); `crates/roym_web/tests/dual_build_parity/variants.rs` scenarios 307 and 308; `crates/substrate/tests/roym_as_listed_e2e.rs`; Hub `crates/roym_web/ui/src/screens/as_listed_tap.test.ts` ("needs a choice before Send and names the chosen kind", "follows the choice in the price line", "shows an English label to a Hindi reader with a note that it is original", "shows an authored Hindi label in Hindi and does not call it original") and `crates/roym_web/ui/src/shop/actions.test.ts`; Demo `crates/substrate/tests/e2e/demo/70-roym-shop.spec.ts` ("Roym shop story: Alice filters by size and agrees on size M"). |
| AG-45 | `intent.set` accepts `acceptance: instant` only when `open_to` is `anyone` and the offering is a slot offering or `not_limited`; otherwise it refuses with `instant-not-allowed` and the reason. The Hub's intent editor offers `instant` only while `transaction.signing-status` says signing is installed. When it answers, the owner's node treats an instant offering as confirm first while it holds `instant_cap` open instant agreements (open as defined in "Instant has limits"), while the counterparty holds one for that offering, or while signing fails; the owner's Hub says which. The owner can cancel every unconfirmed instant agreement of an offering in one action. A full slot ends `not-formed` with `slot-taken`, with no fallback. Until the agreement forms, the counterparty's Hub shows the deal as waiting, never as agreed (VX-54, principle 13). | Unit: `crates/roym_core/src/intent/as_listed/tests.rs` (`instant_needs_an_offering_open_to_anyone`, `instant_needs_a_slot_offering_or_not_limited`, `instant_is_allowed_on_a_slot_offering_that_is_not_limited`); Service: `crates/roym_transaction/src/app/tests/as_listed_owner.rs` (`many_taps_before_any_acceptance_make_only_cap_quotes`, `one_counterparty_tapping_twice_gets_one_instant_quote`, `an_agreement_with_a_filed_half_no_longer_counts`, `a_declined_instant_quote_frees_its_place`, `the_cap_makes_an_instant_offering_wait`, `a_failing_certificate_makes_the_offering_wait`, `the_answer_quotes_a_slot_without_reserving_it`), `crates/roym_transaction/src/app/tests/as_listed_cancel.rs` (`cancel_of_unconfirmed_instant_agreements_frees_their_places`), `crates/roym_transaction/src/app/tests/decide.rs` (`losing_the_last_seat_ends_not_formed`, the full-slot end); Hub: `crates/roym_web/ui/src/listings/as_listed_section.test.ts`, `crates/roym_web/ui/src/listings/editor.test.ts`, `crates/roym_web/ui/src/screens/messages_as_listed.test.ts`, `crates/roym_web/ui/src/screens/listings.test.ts`. |
| AG-49 | The consent and the version. The owner's node declines an enquiry whose `valid_until_secs` has passed (`consent-expired`) and one whose listing is withdrawn (`offering-withdrawn`). It answers from the current version, so a changed offering gives a normal quote. The counterparty's node signs only when the quote's `issued_at_secs` is not later than `valid_until_secs` and it holds no decline or withdrawal of the enquiry, checked immediately before it signs. | Service: `crates/roym_transaction/src/app/tests/as_listed_owner.rs` (`a_withdrawn_offering_is_declined_with_offering_withdrawn`, `a_missing_offering_is_declined_with_offering_withdrawn`, `an_expired_consent_is_declined_with_consent_expired`, `a_changed_offering_answers_from_the_current_version`, `a_resumed_answer_whose_consent_passed_ends_without_a_card`), `crates/roym_transaction/src/app/tests/as_listed_accept.rs` (`a_quote_issued_after_the_consent_time_is_shown`, `a_declined_or_withdrawn_enquiry_is_never_accepted_with_no_person`, `a_tap_with_no_enquiry_envelope_is_shown`). |
| AG-51 | Every progress snapshot carries `formed_as`. It is `as-listed-instant` when the writer answered an as-listed enquiry in instant mode, `as-listed-confirmed` when the owner confirmed it, and `quote` otherwise. It is the same in every snapshot of one agreement (open question 14). | Service: `crates/roym_core/src/progress/tests.rs` (`formed_as_is_kept_by_every_apply`), `crates/roym_core/src/presentation/tests.rs` (`a_presentation_with_only_the_latest_snapshot_shows_formed_as`), `crates/roym_transaction/src/app/tests/accept.rs` (`a_snapshot_whose_formed_as_changed_is_refused`), `crates/roym_transaction/src/app/tests/as_listed_owner.rs` (the two `formed_as` assertions). |
| AG-50 | The driver. On each node, a deal card that arrives in a conversation leads to a `transaction.sync` of that conversation with no session and no Hub, within a bounded time. The driver adds no call from `conversation` to `transaction`. | Two-node: `crates/substrate/tests/roym_driver_e2e.rs` (`two_nodes_reach_agreement_through_driver_without_manual_sync`, `stopped_quote_author_restarts_and_countersigns`); Service: `crates/roym_transaction/src/app/tests/drive.rs` (15 tests, for example `drive_syncs_at_most_eight_conversations_and_keeps_the_rest`); Substrate unit: `crates/substrate/src/runtime/wake/tests.rs` (28 tests); Unit: `crates/roym_core/src/services/tests.rs` (`conversation_declares_no_dependency_on_transaction`). |
| AG-46 | One Hub action ("I gave everything" or "I received everything") first lists what it will sign: each commitment and its value. It leaves out a commitment whose `window` has not started, unless the person picks it in the list. On the person's confirm, `agreement.close` signs one half per listed commitment: a claim for each commitment the person gives, a settling half for each it receives. Each half still names one commitment. A commitment already settled or final is skipped. A `payment-request` is never required: a payer claims and a payee settles straight from `promised` (VX-55). | Service: `crates/roym_transaction/src/app/tests/close.rs`; Parity: `crates/roym_web/tests/dual_build_parity/statement.rs` (scenarios 271, 272, 273); Substrate: `crates/substrate/tests/roym_statement_e2e.rs` (`both_sides_close_a_three_commitment_deal`). Hub: `crates/roym_web/ui/src/deals/close_list.test.ts`. E2E: `crates/substrate/tests/e2e/tests/roym-deal.spec.ts` (case 2). |
| AG-47 | For a quote id with more than one version, the Hub shows each party one combined summary: for each side, the commitments added, removed or changed between the first version and the latest, and the change in that side's total. Commitments are matched by their disclosed description, as the version comparison does today. The summary is computed on the person's node from disclosures it holds. No record stores it (VX-56). | Unit: `crates/roym_web/ui/src/deals/version_summary.test.ts`. E2E: `crates/substrate/tests/e2e/tests/roym-deal.spec.ts` (case 3, three versions). |
| AG-52 | A quote card for the counterparty has "Suggest changes". It starts a message in the same conversation that names that quote version. The author answers with a new version, as today. No record changes (VX-5). | Hub: `crates/roym_web/ui/src/screens/suggest_changes.test.ts`. E2E: `crates/substrate/tests/e2e/tests/roym-deal.spec.ts` (case 3: the message names the version, and the author's new version supersedes it). |
| AG-48 | The Hub's quote form fills each field from, in order: the offering (`price.currency`, `price.amount_minor`, the `currency` entry's payee, payment timing, location, and its `deal_terms`), the author's saved deal terms (cancellation, refund, dispute path, how long a quote stays valid), then built-in text. With no payee on the offering, the payee is the author's own identity. When nothing names a currency, the default is `INR`. Fields that already have a value are shown in a section "More terms", which is closed at first. The listing editor fills `deal_terms` from the same saved terms. Saved deal terms never reach the as-listed path directly: that path reads only the signed offering. The quote card still shows every term to the counterparty. | Unit: `crates/roym_web/ui/src/quote_form/quote_defaults.test.ts` ("fills the currency and the amount from the price", "fills the payee from the currency entry", "falls back to the author without a currency entry"); Demo: `crates/substrate/tests/e2e/demo/50-roym-deal.spec.ts` (the quote form shows the offering's amount and payee). Service: `crates/roym_transaction/src/app/tests/defaults.rs`; Parity: `crates/roym_web/tests/dual_build_parity/statement.rs` (scenarios 275, 276). E2E: `crates/substrate/tests/e2e/tests/roym-deal.spec.ts` (case 4: a quote sent from a listing with only the scope typed). |
| **Methods and language** | | |
| AG-31 | Every `transaction` method answers `-32013` when called from another node. | Service: `crates/roym_web/tests/method_contract/contract.rs` (`every_method_answers_off_the_node_as_its_wire_rule_says`, over `transaction_api::method_table()`, both builds); Parity: `crates/roym_web/tests/dual_build_parity/transaction_validation.rs` scenario 144. |
| AG-32 | Each acceptance half carries `viewed_lang` and `viewed_via_mt` outside `terms`. The two halves of one agreement may differ only in `role`, `viewed_lang` and `viewed_via_mt` (ML-18, kept). | Unit: `crates/roym_core/src/transaction/tests.rs` (`halves_differ_only_in_role_and_what_was_read`), `crates/roym_core/src/transaction/tests/viewed.rs` (the `viewed_lang` and `viewed_via_mt` cases). |
| AG-39 | Every `LocalText` in one record has the same set of translation languages. `quote.set` and the verifier refuse a record that breaks this. | Unit: `crates/roym_core/src/deal/tests.rs` (`every_text_shares_one_language_and_one_translation_set`). `quote.set` calls `DealTerms::validate`, and `reveal_terms_strict` calls it on the disclosed fields; a verifier without disclosures checks only the visible structure. |

## Design

### Facts checked in the code

The design builds on these facts about today's code. They were first checked on 2026-11-10 on `main` at `4830bdf7`, and checked again on 2026-11-15 at `502aac45`. Each row names the function, so that the row stays useful when lines move. Line numbers are from the second check.

| Fact | Where |
| --- | --- |
| A quote's id is `content_digest("quo_", {conversation, issuer, sequence})`, so it stays the same across versions. A version supersedes the previous one. | `derive_quote_id` (`crates/roym_core/src/transaction.rs:532`); `resolve_quote_sequence` (`crates/roym_transaction/src/app/quote_ops.rs:285`) |
| The agreement is two `agreement-receipt` halves over the quote's `record_id`. For a quote with a slot, the counterparty signs first, and the quote author's node countersigns during `transaction.sync`, after it decides the booking. The quote author may also call `agreement.accept` first: `accept` then takes the author's booking path. | `accept` (`crates/roym_transaction/src/app/agreement_ops.rs:113`), `prepare_author_booking` (`:415`), `maybe_countersign` (`:451`) |
| The writer's fence is a unique insert: `AppDataLayer::create` writes `decision:<agreement>` and `step:<agreement>:1`, plus `seat:<slot>:<n>` for a slot quote, together or not at all, and names the first row that already exists. All these rows are in `transaction`'s one `ledger` collection. A `create` or `batch-mutate` call works on one collection of one service. | `decision_id`, `claim_decision`, `claim_seat` (`crates/roym_transaction/src/app/ledger.rs:52`, `:70`, `:134`); `create` and `batch-mutate` (`crates/wit_interfaces/wit/data-layer/data-layer.wit:200`, `:184`) |
| `booking-progress` is signed by the node's service key (`Principal::Service`), not by the person. The reader binds it to the quote's signer. | `crates/roym_transaction/src/app/progress.rs:32`; `verify_booking_progress` (`crates/roym_core/src/booking.rs:330`); `file_progress_card` (`crates/roym_transaction/src/app/sync/receipts.rs:43`) |
| A track settles when the party that receives the resource signs its half ("against interest"). The giver's half alone is a claim. | `apply_half` (`crates/roym_core/src/booking.rs:260`) |
| Declining a quote is local and unsigned. The quote author is never told. | `decline` (`crates/roym_transaction/src/app/quote_ops.rs:508`) |
| Two versions of one quote can both become agreements, by two paths (from reading the code, not run; confirmed in review). (1) `quote.set` lets the author revise a quote that was already accepted, and the decision row is keyed by the version's `record_id`, not by the quote id. (2) `agreement.accept` loads any held version by its `record_id` and does not check that it is the latest, and the Hub shows "Accept" on every version's card. | `resolve_quote_sequence`; `decision_id`; `load_verified_quote_and_role` (`agreement_ops.rs:214`); the `agreement.accept` call in `crates/roym_web/ui/src/screens/messages.ts:687` |
| A new quote version clears a decline. One enquiry can get several quote ids. | `store_received_quote` (`quote_ops.rs:586`, the version check near `:605`); `resolve_quote_sequence` |
| A payment acknowledgement can be corrected with `supersedes`. | `append_ack_half` (`crates/roym_transaction/src/app/sync/receipts.rs:452`) |
| The track window ends at `window.latest_secs` (or the scheduling time when there is no window) plus `TRACK_WINDOW_SECS` (30 days). | `track_window_end` (`crates/roym_core/src/booking.rs:189`) |
| A signed payload is canonical key-sorted `serde_json` (`canonicalize_json_value`), not full RFC 8785. Ids are z-base-32 SHA-256. A payload is at most 64 KiB. A card body is at most 160 KiB. | `crates/signed_record/src/envelope.rs:195` (canonical bytes), `MAX_PAYLOAD_BYTES` (`:7`), `content_digest` (`:225`); `MAX_CARD_BODY_BYTES` (`crates/roym_core/src/card.rs:63`) |
| Every `transaction` method is local-only (`admit::require_internal`). | `crates/roym_transaction/src/app.rs:279` |
| The Hub has seven card types. | `CARD_TYPES` (`crates/roym_core/src/card.rs:9`) |
| A record may carry at most 4 author translations. | `MAX_TRANSLATIONS` (`crates/roym_core/src/lang.rs:7`) |
| Each acceptance half (`ReceiptHalf`) signs `viewed_lang` and `viewed_via_mt` outside `terms` (ML-18), and `agreement.accept` takes both as optional inputs. | `AgreementReceiptPayload` (`crates/roym_core/src/transaction.rs:234`, `viewed_lang` at `:245`) |

### The flow

```text
 Counterparty node                               Quote author node (writer)
 ─────────────────                               ──────────────────────────
 enquiry.set ── enquiry card ─────────────────▶  files it                     deal: requested
                                                 quote.set (salts, digests)
             ◀──────────────── quote card + all disclosures ──                deal: quoted
 verifies quote and disclosures
 agreement.accept
   reserve own resources (if any)
   sign acceptance half ── receipt half card ──▶ sync files the half          deal: accepted
                                                   fence decision:<quote_id> (deciding)
                                                   reserve own resources (idempotent)
                                                   ok:   countersign          agreement: agreed
                                                   fail: release, snapshot    deal: not-formed
             ◀───── countersigned half + progress snapshot seq 1 ──
 confirm own reservations
   refused? ── commitment-failure card ────────▶ marks commitment failed
 settlement halves per commitment ◀──────────▶  writer applies each half,
                                                 sends a new snapshot          agreement: closed
                                                                               when all final
```

All traffic between the two parties is Conversation cards, as today. No step needs a wire-reachable method.

### Agree as listed

A short path through the flow above for the most common deal: an offering taken as listed. The overview gives the rules ([Agree as listed](../roym-value-exchange/change.md#agree-as-listed)). The records are the ones above. Nothing new is signed.

```text
 Counterparty node                               Quote author node (writer)
 ─────────────────                               ──────────────────────────
 one action: "Agree as listed"
   stores the verified offering version,
   viewed_lang, viewed_via_mt
 enquiry.set { as_listed } ───────────────────▶  files it (driver, no Hub needed)
                                                 instant: quote.from-listing
                                                 confirm-first: owner confirms, then quote.from-listing
             ◀──────────────── quote card + all disclosures ──
 driver, no Hub needed:
 terms_from_listing(stored version) == disclosed terms,
 and the consent still holds?
   yes: agreement.accept
   no:  show as a normal quote
             ── receipt half card ─────────────▶  as in the flow above (driver)
```

**The driver.** Today nothing runs `transaction.sync` on its own. The only caller is the Hub, when it draws a thread (`messages.ts:424`). Multi-node tests call it by hand. So without a change, an instant offering would answer only when the owner opens the Hub. C3c adds a driver on each node: when a deal card arrives in a conversation, or at a short bounded interval, the node runs `transaction.sync` for that conversation with no session. The C3c plan picks the mechanism. One limit: `conversation` cannot call `transaction`, because `transaction` already depends on `conversation`, so a call in that direction would make a cycle. A bounded sweep over conversations that hold an open `as_listed` enquiry or an `accepted` row needs no new service edge. It also gives `tick` and the writer's recovery (AG-14) a trigger when no Hub is open. If C3c cannot build a driver, the plan stops and asks the owner. The fallback is confirm first only, with the Hub as the trigger.

**Complete terms: one function.** `roym_core` holds one pure function that both nodes use:

```text
terms_from_listing(version: ListingEnvelope, as_listed: AsListed, now_secs)
    -> Result<DealTerms, NotComplete(reason)>
```

- In v1 it builds one commitment from the owner (the offering's service or goods; `service-in-slot` when `as_listed.slot_id` is set) and one `currency` commitment from the counterparty, with the listing's fixed `amount_minor` as its declared value.
- The payee is the listing's `PaymentTerms.payee`. On this path the agreement receipt binds it, so it becomes agreed terms only then, as the comment on that field asks.
- Cancellation, refund and dispute path come from the listing's `deal_terms` block (below), as `LocalText` with their translations. Location comes from the listing.
- `quote_expires_at_secs` is `now_secs + deal_terms.quote_valid_secs`, at most 7 days on this path.
- Refusal reasons: `price-not-fixed` (`per-hour`, `per-unit`, `quote-only`, or no `payment`), `tax-not-included` (the listing's price is before tax, so the full price is not known), `at-receiver` (the address would have to be disclosed first), `slot-required` (the listing names the scheduling extension and `as_listed.slot_id` is absent), `slot-not-offered` (`as_listed.slot_id` is set and the listing does not name the scheduling extension), `no-deal-terms`, `listing-not-active`, `quote-too-large` (the built terms fail AG-40's size limits).
- Last, it runs `DealTerms::validate` and the size check of AG-40 on the result, so it never returns terms that `quote.set` refuses. The size check cannot fail within today's limits: at most 5 languages, each with a title of 160 bytes, a summary of 2048 bytes and three `deal_terms` texts of 2048 bytes, is about 41 KB before encoding, far below 96 KiB. A unit test builds terms from the largest listing these limits allow and checks that they pass. If a later limit change breaks this, the test fails, and the function refuses with `quote-too-large` instead of building a quote that `quote.set` refuses.

The mapping is part of the contract, because both nodes must build the same value. `c1` is the owner's commitment and `c2` the counterparty's, in that order.

| Field | Value |
| --- | --- |
| `currency` | `payment.currency` |
| `listing_id` | `listing_id` |
| `scope` | `LocalText` from `title` and `lang`; each `ListingTranslation.title` becomes a translation |
| `cancellation_terms`, `refund_terms`, `dispute_path` | the same fields of `deal_terms` |
| `quote_expires_at_secs` | `now_secs + deal_terms.quote_valid_secs`, at most 7 days |
| `home_exchange` | absent (M08F fills it) |
| `c1.giver` | the quote author |
| `c1.resource_kind`, `c1.kind` | `service-in-slot` when `slot_id` is set, else `goods-or-service`; kind `fulfilment` |
| `c1.extension`, `c1.details`, `c1.window` | `c1.extension` is the extension the listing names (`id` and `version`; a listing names one from C3a, open question 3), or absent when it names none. For the scheduling extension: the scheduling `details` with `listing_id` and `slot_id`, and the slot's window. For any other extension, or none: no `details` and no `window`. The function never chooses an extension that the listing does not name. |
| `c1.description` | `LocalText` from `summary`, or from `title` when `summary` is empty; each `ListingTranslation` becomes a translation by the same rule, from its own `summary` or `title`. A listing may leave the summary empty, and a `LocalText` text must not be empty. |
| `c1.declared_value_minor`, `c2.declared_value_minor` | `payment.amount_minor` |
| `c1.location` | `location.where` (`at-giver` or `remote`) with no area and no address; absent when the listing has no `location` |
| `c2.giver`, `c2.resource_kind`, `c2.kind` | the counterparty; `currency`; `currency` |
| `c2.description` | the text `"<currency> <amount>"`, with `.` as the decimal sign, and the same text for each translation language, so the record keeps one set of languages (AG-39) |
| `c2.payee`, `c2.payment_methods`, `c2.fees_minor` | `payment.payee`, `payment.methods` (absent when empty), `payment.fees_minor` |
| `c2.tax_minor` | absent: the listing says only that tax is included, not how much |
| `after` | from `deal_terms.payment_timing`: `before-work` gives `c1.after = [c2]`, `after-work` gives `c2.after = [c1]`, absent gives no order |
| every other field (`eep`, and the fields of `c2` not named here) | absent |

If two builds or two versions of the function map a field differently, the check fails and the person sees a normal quote. This is safe, and it is not an error.

**The check is build and compare.** The counterparty's node calls the same function on the version it stored at the tap, with its own `as_listed`. It compares the result with the quote's disclosed terms as one whole value (`PartialEq` on `DealTerms`). A field added to `DealTerms` or `Commitment` later then fails the check until the function fills it. The only field compared differently is `quote_expires_at_secs`: it must lie after now and at most 7 days after the quote's `issued_at_secs`. Salts make the digests differ, so the node compares plain values, after it verifies every disclosure against its digest. A missing or unverified disclosure shows the quote as a normal quote. Commitment ids are assigned by position (`c1`, `c2`), and translations are copied from the listing, so both compare equal with no exception.

**`as_listed`** is an optional field of the enquiry:

```text
AsListed {
  record_id:        "rec_…"     // the offering version the person agreed to
  slot_id:          string?     // for a slot offering
  variant:          string?     // the chosen variant id (SH-7, IN-11)
  valid_until_secs: u64         // the consent holds until then
}
```

**The listing's new fields** (today's `catalog` listing; M08D moves them into the intent record):

| Field | Values | Default | Rule |
| --- | --- | --- | --- |
| `acceptance` | `instant`, `confirm-first` | `confirm-first` | `listing.set` refuses `instant` with `instant-not-allowed` and a reason unless `open_to` is `anyone`, and the offering is a slot offering of the scheduling extension or `not_limited` is true. `catalog` cannot check `transaction`'s signing (see below) |
| `not_limited` | bool | false | the owner says the offering never runs out |
| `instant_cap` | 1 to 500 | 20 | open instant agreements this offering may hold at one time (see "Instant has limits") |
| `deal_terms` | `cancellation_terms`, `refund_terms`, `dispute_path` (`LocalText`), `quote_valid_secs`, `payment_timing` (`before-work`, `after-work`, or absent) | absent | required for agree as listed; the listing editor fills it from the author's saved deal terms (AG-48). `listing.set` refuses texts whose translation languages differ from the listing's `translations`, so a quote built from it keeps one set of languages (AG-39) |

**Signing is checked by the Hub and at answer time, not at save.** `listing.set` is a `catalog` method, and `catalog` cannot call `transaction`, because `transaction` depends on `catalog` (`roym.toml`). Each service also has its own certificate: `catalog.signing-status` says nothing about the one `transaction` signs with. So the Hub's listing form reads `transaction.signing-status` and does not offer `instant` while signing is not installed. The guard that holds is the answer-time fallback below.

The directory's listing projection carries `can_agree_as_listed`, so the Hub shows the action only where `terms_from_offering` can succeed. A slot offering also needs the person to pick a slot.

**Rules on the owner's node, when it answers:**

- **The current version wins.** It answers only from the current active version. If `as_listed.record_id` is not the current version, it answers with a quote from the current version. That quote fails the counterparty's check, so it shows as a normal quote, with the change summary (AG-47). If the listing is withdrawn, it sends a `deal-decline` of the enquiry with `offering-withdrawn`. The mode is read from the current version.
- **The consent must still hold.** It declines an enquiry whose `valid_until_secs` has passed, with `consent-expired`.
- **Instant has limits.** It answers as instant only while the offering holds fewer than `instant_cap` open instant agreements, and while this counterparty holds none for this offering. An instant agreement is **open** for these limits when it is not final, no half of any commitment (a giver's claim or a receiver's settlement) is filed yet, and it formed in the last 7 days. So a deal that one side has started to settle, or that nobody touched for a week, no longer counts. Past either limit, the enquiry waits for the owner's confirm, and the owner's Hub says why: "This offering is waiting for you: it reached its limit of N open instant agreements." The owner's Hub can cancel every unconfirmed instant agreement of an offering in one action (each through `agreement.cancel`, AG-9).
- **A full slot is not a reason to wait.** If the reserve fails, the writer's decision ends the deal `not-formed` with `slot-taken` (AG-14). There is no fallback to confirm first.
- **Signing must work.** If `signing` refuses (`NotEnrolled`, `Expired` or `Stale` from `person_principal`), the node treats the offering as confirm first, and the owner's Hub says why.

**What the person sees before the tap.** The consent rests on the person having seen every term. So the screen with the "Agree as listed" action shows, in the viewed language: the price, the payee as "will be paid to …", the cancellation, refund and dispute texts, the payment timing, how long the owner's quote stays valid, and how long the tap holds. The payee is shown as a term of this deal, not as agreed terms: it becomes agreed only in the receipt, as the comment on `PaymentTerms.payee` asks. A hit that cannot show these fields opens the offering first.

**Rules on the counterparty's node, before it signs:** the quote's `issued_at_secs` is not later than `valid_until_secs`; the node holds no decline or withdrawal of the enquiry; the check above passes. It checks all three immediately before it signs. After `valid_until_secs`, the Hub says "no answer, the request ended" and offers a new tap. When the conversation reports a refused first contact (`rate-limited`, `blocked`), the Hub shows that, not "waiting". The Hub's default consent time is 1 hour for `instant` and 48 hours for `confirm-first`.

- **Signing with no person present.** The owner's node signs the quote, and the counterparty's node signs its acceptance half, when the driver runs. Neither person is at the screen then. Both sign through the `signing` interface with the person's delegation (`principal::delegated`). An internal call needs no session. The writer's countersign already signs this way today (`sign_author_receipt_half`, `decide.rs:695`, through `signing::person_principal`). It works only while the stored certificate is installed and valid. The person's one action is the consent: the owner's when it chose instant for that offering, the counterparty's when it tapped "Agree as listed" for that version, until `valid_until_secs`.
- **Language.** The tap stores `viewed_lang` and `viewed_via_mt` with the enquiry row on the counterparty's node, and the automatic half uses them (ML-18). When the hit is shown in a machine translation, the Hub shows the existing warning before the one action, and the person confirms it. The quote's texts are the listing's originals, with their original `lang`.

### Common rules for every record

- **Integers only.** A signed payload holds no non-integer number, as today. Money is minor units with a currency. This holds inside disclosures too.
- **Text fields are language-tagged.** A free-text field is a `LocalText` object:

  ```text
  LocalText {
    lang:          LangTag            // the original's language, canonical BCP 47
    text:          string             // the original; this text binds
    translations:  [ { lang: LangTag, text: string } ]   // 0 to 4, author translations
  }
  ```

  The language and translation rules are M08B's (`check_text`, `check_translation_langs`). This replaces today's quote-level `lang` and `translations` list, because each text field can now be hidden on its own, and a translation must be hidden with its original. The byte limit applies to `text` and to each translation separately.

  **One set of translation languages per record.** Every `LocalText` in one record has the same set of translation languages. So the Hub's `bestVersion` (ML-12) still picks one version for the whole record, and one `viewed_lang` per acceptance half (ML-18) still says which text the person read.
- **Ids.** `quote_id` and `enquiry_id` are derived as today. A `commitment_id` is assigned by the service: `c1` to `c16`, by the commitment's position in the list. `quote.set` and `verify_quote` refuse any other id. The quote author never chooses it, because a visible free id (for example `inr-5000`) could carry a price. The Hub shows what changed between versions by comparing the disclosed descriptions, not the ids.
- **DIDs.** Every party DID is a `did:key` master DID (`person::is_did_key`).
- **Signer.** Every record is signed by a person through the `signing` host interface, except the progress snapshot, which is signed by the writer's service key, as `booking-progress` is today.

### Enquiry

Today's `request` record, renamed `enquiry`, version 1, signed by the counterparty. The fields are today's (`RequestPayload`, `transaction.rs:181`), with these changes:

| Field | Type | Limit | Change |
| --- | --- | --- | --- |
| `enquiry_id` | string | | renamed from `request_id`, prefix `enq_` |
| `description` | `LocalText` or absent | 4096 bytes | replaces `description` + `lang` + `translations`. Required, except in an enquiry with `as_listed`, where it is optional |
| `as_listed` | `AsListed` or absent | | new: see [Agree as listed](#agree-as-listed). When it is set, `listing_id` must name the same listing |
| everything else | | | unchanged: `conversation`, `sequence`, `listing_id`, `categories`, `area`, `window`, `data_use_notice` |

The offering version, `viewed_lang` and `viewed_via_mt` that the tap stores are local to the counterparty's node. They are not fields of the signed enquiry.

An enquiry has no hidden fields. It holds an approximate area only, never an address, as today. A new version of the enquiry is a change request, as today.

### Quote

Record type `quote`, version 1 (the shape changes in place). Signed by the quote author. It has an envelope expiry equal to `terms.quote_expires_at_secs`, from 5 minutes to 90 days after signing, as today.

```text
QuotePayload {
  quote_id:          string        // content_digest("quo_", {conversation, issuer, sequence})
  conversation:      string
  sequence:          u32           // from 1
  answers:           Answers       // what this quote answers
  counterparty_did:  string        // did:key
  terms:             DealTerms     // copied byte for byte into both receipt halves
}

Answers =
  | { kind: "enquiry", record_id: string }                   // List-Search; built in M08C
  | { kind: "want", intent_id: string, record_id: string }   // Want-Bid: a bid; Want-Bid end-to-end test in M08F
  | { kind: "demand", record_id: string }                    // a quote that answers an EEP demand; built in M08E
```

`DealTerms` holds the terms both parties sign. Some of its fields are visible. The others are hidden: only their digests are in `_sd`.

| Field | Type | Limit | Visible or hidden |
| --- | --- | --- | --- |
| `currency` | string | ISO 4217, a code `money::currency_minor_exponent` knows | visible |
| `quote_expires_at_secs` | u64 | must equal the envelope expiry | visible |
| `home_exchange` | string or absent | a DID; set by M08F, absent in M08C | visible |
| `category` | string or absent | the top-level base-taxonomy code of the intent's first category; the node sets it, and an input value is refused | visible |
| `commitments` | list of `Commitment` | 1 to 16 | visible structure; see below |
| `_sd` | list of strings | sorted ascending | the digests of the five hidden fields below |
| `listing_id` | string or null | as today | hidden |
| `scope` | `LocalText` | 4096 bytes | hidden |
| `cancellation_terms` | `LocalText` | 2048 bytes | hidden |
| `refund_terms` | `LocalText` | 2048 bytes | hidden |
| `dispute_path` | `LocalText` | 2048 bytes | hidden |

### Commitment

One commitment is one party giving one resource to the other.

| Field | Type | Limit | Visible or hidden |
| --- | --- | --- | --- |
| `commitment_id` | string | `c1` to `c16`, by position; assigned by the service | visible |
| `giver` | `"quote-author"` or `"counterparty"` | | visible. The receiver is the other party. |
| `resource_kind` | see the kind table | | visible |
| `kind` | see the kind table | | visible |
| `extension` | `{ id: string, version: u32 }` or absent | id `[a-z0-9-]{1,32}` | visible |
| `after` | list of `commitment_id` | 0 to 15, each in this quote, no cycles | visible. A hint for the Hub ("pay after the work") for other kinds. For `eep-transfer` it is a gate: A endorses after the named commitments settle, and a commitment is cancelled when all transfers it names ended without `reissued` (part 2). Replaces `payment_timing`. |
| `_sd` | list of strings | exactly 10, sorted ascending | the digests of the ten hidden fields below |
| `description` | `LocalText` | 2048 bytes | hidden. What is given. |
| `declared_value_minor` | i64 | 0 to 10^15; at least 1 for `currency` | hidden |
| `details` | `Details` or null | its disclosure at most 8 KiB, encoded | hidden |
| `window` | `TimeWindow` or null | `latest_secs >= earliest_secs` | hidden. When the work or delivery happens. |
| `location` | `QuoteLocation` or null | address 512 bytes | hidden. Today's `QuoteLocation`; an `address` only when the work is at the receiver's place. |
| `payee` | string or null | 256 bytes; currency only | hidden |
| `payment_methods` | list or null | 16 codes of `[a-z0-9-]{1,32}`; currency only | hidden |
| `tax_minor` | i64 or null | currency only; `tax + fees <= declared value` | hidden. A breakdown, never an addition. |
| `fees_minor` | i64 or null | currency only | hidden |
| `eep` | object or null | M08E fixes the shape | hidden. For the three EEP kinds only. |

**Every commitment has all ten hidden fields,** with `null` for the ones its kind does not use. So the number of digests says nothing about which fields are used. The validator refuses a currency-only field that is not `null` on a non-currency commitment, and an `eep` field that is not `null` on a non-EEP commitment.

**For a `currency` commitment, the declared value is the amount.** It is at least 1. There is no separate amount field. `payee` must not be empty. This keeps today's rule that the agreement binds the payee.

**Deposits and part payments** become two currency commitments, for example "₹200 before" and "₹800 after". Each settles with its own acknowledgement. Today's rule of one payment per quote (`ONE_PAYMENT_NOTICE`) becomes one payment per currency commitment.

#### Resource kinds and commitment kinds

| `resource_kind` | `kind` | Settled by | Extension | Built in |
| --- | --- | --- | --- | --- |
| `service-in-slot` | `fulfilment` | `fulfilment-receipt` halves | required, and it must have a reserve hook (today: `scheduling`) | M08C |
| `goods-or-service` | `fulfilment` | `fulfilment-receipt` halves | optional (`one-shot`, or none for the plain enquiry flow) | M08C |
| `currency` | `currency` | `payment-acknowledgement` halves | none | M08C |
| `eep` | `eep-issue` | the issued EEP, version 1 | none | M08E |
| `eep` | `eep-transfer` | endorsement, then the issuer's reissue | none | M08H |
| `eep` | `eep-return` | endorsement back to the issuer, then the issuer's closing record | none | M08E |

Until a kind is built, `quote.set` and `verify_quote` refuse it with `commitment-kind-not-supported`. The list is fixed in code, as the overview requires.

#### The `details` block

The shape is the extensions change's (EX-1, EX-3):

```text
Details {
  extension:  string                   // equals the commitment's extension.id
  schema:     string                   // "<extension>/<name>@<version>", e.g. "scheduling/slot@1"
  data:       object                   // checked against the schema, integers only
  extra:      [ { label: string, value: string } ]   // 0 to 16; label 64 bytes, value 512 bytes
}
```

- `details` is one hidden field. It is shown or hidden as a whole. Hiding single fields inside `data` is not in v1.
- A commitment with an `extension` must have `details` whose `extension` matches. A commitment with no `extension` has `details: null`.
- Today's `slot_id` moves into the scheduling extension's `data`. The scheduling extension checks that the slot's start and end equal the commitment's `window`.
- Who checks the schema, and which check binds, is EX-2.

### Agreement receipt

Record type `agreement-receipt`, version 1 (in place). One half is signed by each party. The envelope's `subject` is the quote's `record_id`, and the half has no expiry, as today.

```text
AgreementReceiptPayload {
  quote_record_id:   "rec_…"      // the agreement id; also the envelope subject
  quote_author_did:  string
  counterparty_did:  string
  role:              "quote-author" | "counterparty"
  viewed_lang:       LangTag      // ML-18: the language of the text this party viewed
  viewed_via_mt:     bool         // ML-18: true if that text was a machine translation
  terms:             DealTerms    // byte-identical to the quote's terms, digests included
}
```

- **Both halves sign the same list of digests,** because both copy `terms` from the quote unchanged. The quote author chose the salts when it signed the quote. Neither half holds a plain value of a hidden field.
- A pair is complete when it has one half per role and the halves agree. `halves_agree` compares `quote_record_id`, the two DIDs and `terms`, and requires different roles. `viewed_lang` and `viewed_via_mt` may differ.
- The receipt does not carry `answers`. So a bid and a quote that answers an enquiry give the same receipt (AG-3).

### Deal decline

New record type `deal-decline`, version 1. Signed by the party that declines.

```text
DealDeclinePayload {
  declines:  "rec_…"            // the record_id of the enquiry or quote version declined
  deal:      string             // the quote_id, or the enquiry_id when no quote exists
  conversation: string
  code:      string or absent   // a reason code from "Reason codes", e.g. "consent-expired"
  reason:    LocalText or null  // 512 bytes
}
```

`code` lets the reader's Hub show the reason in the reader's own language, and lets a test tell the cases apart. A decline by a person usually has no code. The owner's node sets one when it declines an as-listed enquiry on its own.

- The counterparty declines a quote, or withdraws its own enquiry. The quote author declines an enquiry.
- Neither party can decline once the counterparty has signed its acceptance. From `accepted` the deal waits for the writer, and the quote's expiry bounds the wait. After the agreement forms, only the quote author cancels.
- A decline of any version ends the whole quote id (see [Deal rules](#deal-rules)). Asking for changes is a message or a new enquiry version, not a decline.
- It replaces today's local, unsigned `quote.decline`. The other party now learns of it, and the deal ends `declined` on both nodes.

### Progress snapshot

Record type `agreement-progress`, version 1. It replaces `booking-progress`. Signed by the writer's service key. It holds no hidden value and no free text, so it can be shown to anyone.

**Binding to the writer.** The issuer of a snapshot is the service key's `did:key`, not the person. The counterparty's node accepts a snapshot only when its issuer equals the `signer_did` of the quote, as `booking-progress` is bound today (`file_progress_card` in `receipts.rs`). A third party may have no quote. Its verifier requires that the issuer equals the `signer_did` of the quote author's receipt half, or of the quote, in the same presentation. When the writer's node changes key (for example after a restore to a new device), the binding fails, and the verifier shows the snapshot as "writer not checked".

```text
AgreementProgressPayload {
  agreement:          "rec_…"
  conversation:       string
  quote_author_did:   string
  counterparty_did:   string
  seq:                u32                 // from 1, raised by each change
  state:              AgreementState      // see States
  state_reason:       string or absent    // a reason code, e.g. "slot-taken"
  cancel_reason:      CancelReason or absent   // a code, never free text
  formed_as:          FormedAs            // how the agreement formed; the same in every snapshot
  commitments: [ {
    commitment_id:        string
    state:                CommitmentState
    reason:               string or absent   // a reason code for "failed" or "cancelled"
    claimed:              bool or absent     // for "ended-unconfirmed": whether the giver's half exists
    halves:               [ "rec_…" ]        // the settlement records the writer holds
  } ]
}
```

The snapshot has no track end date. The date is `max(window.latest_secs, agreed_at_secs) + TRACK_WINDOW_SECS` (see [Commitments](#commitments)), and `window` is a hidden field. A signed date would show the hidden window end to anyone who sees the snapshot. Each party computes the date on its own node, from the `window` disclosure it holds.

`FormedAs` is one of `quote` (a person accepted a quote), `as-listed-instant` (the owner's node answered an as-listed enquiry with no action by the owner) and `as-listed-confirmed` (the owner confirmed it). The writer sets it when it forms the agreement, and every later snapshot repeats it, so the latest snapshot alone shows it. It is the writer's own statement. It is visible and carries no hidden value. A reader, for example the reputation view in M08G, may give an instant deal less weight, because a script can make one cheaply. It is a weak signal: a script can also confirm (open question 14).

`CancelReason` is one of `cannot-deliver`, `schedule-conflict`, `counterparty-asked`, `other`. The author's own words, if any, go in the conversation as an ordinary message. They are not part of a signed record that may be shown to strangers.

### Commitment failure

New record type `commitment-failure`, version 1. Signed by the giver of one commitment, who also owns its reservation (see [Who reserves](#who-reserves)). In v1 its only use is EX-22: the counterparty, as giver, could not confirm its reservation. The writer confirms its own reservations before it countersigns, so it never needs one: a refused confirm ends the deal `not-formed` instead (see [The writer's decision](#the-writers-decision)).

```text
CommitmentFailurePayload {
  agreement:      "rec_…"
  conversation:   string
  commitment_id:  string
  reason:         "reservation-lost"     // the only code in v1
}
```

The writer accepts it only from that commitment's giver, and only while no settlement half for that commitment exists.

### Settlement records

Each settlement record now names one commitment. None carries a hidden value in plain form. This is needed because today a `fulfilment-receipt` carries the whole `AgreedTerms` and a `payment-acknowledgement` carries the amount, the method and the reference. Showing either one would show the price.

```text
PaymentRequestPayload {            // signed by the receiver of a currency commitment
  agreement:         "rec_…"
  conversation:      string
  commitment_id:     string
  quote_author_did:  string
  counterparty_did:  string
  _sd:               [ 1 digest ]  // hidden: note (LocalText or null, 512 bytes)
}

PaymentAcknowledgementPayload {    // signed by the payer (a claim) or the payee (settles)
  agreement, conversation, commitment_id, quote_author_did, counterparty_did
  role:              "giver" | "receiver"
  observed_at_secs:  u64
  supersedes:        "rec_…" or absent   // corrects this signer's earlier half, as today
  _sd:               [ 3 digests ] // hidden: method (code or null),
                                   //   reference (string or null, 512 bytes), settlement_note
}

FulfilmentReceiptPayload {         // signed by the giver (a claim) or the receiver (settles)
  agreement, conversation, commitment_id, quote_author_did, counterparty_did
  role:              "giver" | "receiver"
  _sd:               [ 1 digest ]  // hidden: settlement_note
}
```

- `_sd` sits at the top level of each payload. Every hidden field is always present in its disclosure, with `null` when it is not used, as for commitments.
- `role` is the signer's role for this one commitment: `giver` or `receiver`. It replaces today's `DealRole`, because either party can be the payer of one commitment and the payee of another.
- The two DIDs stay, as today (`payment.rs:94`, `fulfilment.rs:36`). They are visible in the receipt anyway, and they let a reader see who signed what from one record.
- `supersedes` keeps today's correction rule for acknowledgements (`receipts.rs:452`), per commitment: only the same signer, only for the same commitment.
- The amount of a payment is the commitment's declared value. It is not repeated.
- **`settlement_note`** (`LocalText` or null, 1024 bytes, hidden) says how the resource was really handed over, when that differs from the agreement. Example: the agreement says ₹1,000, and the payee accepts ₹600 and a sack of rice. Either half may carry one. The note on the receiver's half is the one that counts, because that half settles the commitment. By signing it, the receiver says "I accept this as full settlement". The declared value does not change. See [Mixed exchanges and declared values](#mixed-exchanges-and-declared-values).
- The hidden fields of a settlement record use the same encoding as the quote. The signer of that record picks its salts and sends the disclosures with the card.
- A settlement record does not repeat the terms. To read what was delivered, a reader needs the receipt and the disclosures. This is the price of hiding.
- Today's rule stays: the receiver's half settles a commitment, and the giver's half alone is a claim.
- **Closing in one action** (AG-46, `agreement.close`). The Hub offers "I gave everything" and "I received everything" on an agreement. Each action first lists what it will sign, and leaves out a commitment whose window has not started, because a settled commitment is final and has no way back. On the person's confirm it signs one half per commitment, so every record still names one commitment. Per-commitment actions stay available for a partial or corrected settlement. Closing is optional: a commitment nobody settles ends `ended-unconfirmed` (AG-7), and the Hub shows that as a normal end, not as an error.

### Who signs what

| Record | Quote author | Counterparty | Writer's service key |
| --- | --- | --- | --- |
| `enquiry` | | signs | |
| `quote` | signs | | |
| `agreement-receipt` | one half | one half | |
| `deal-decline` | declines an enquiry | declines a quote, or withdraws its own enquiry | |
| `agreement-progress` | | | signs |
| `commitment-failure` | | as giver of the commitment (v1) | |
| `payment-request`, `payment-acknowledgement`, `fulfilment-receipt` | its own half, as giver or receiver | its own half, as giver or receiver | |

### States and transitions

#### Deal and agreement

```text
 requested ──▶ quoted ──▶ accepted ──▶ agreed ──▶ closed
     │           │           │            │
     ▼           ▼           ▼            ▼
  declined    declined    not-formed   cancelled
              expired     expired
```

| State | Means | Entered when | Written by |
| --- | --- | --- | --- |
| `requested` | an enquiry exists, and no quote answers it yet. This is the enquiry's state; each quote id that answers it is its own deal from `quoted` on. | the enquiry is filed | each node, locally |
| `quoted` | a quote version is open | the quote is filed | each node, locally |
| `accepted` | the counterparty signed its half, the writer has not countersigned. The counterparty cannot withdraw or decline from here. | the counterparty's half is filed | each node, locally |
| `agreed` | both halves exist | the writer countersigns | writer |
| `closed` | every commitment is final | the agreement is `agreed` and its last commitment becomes final, other than by `agreement.cancel` | writer |
| `declined` | ended by a `deal-decline` (also an enquiry the counterparty withdrew) | the decline is filed | each node, from the signed decline |
| `expired` | the quote expired before the writer countersigned | the node's clock passes `quote_expires_at_secs`, and it holds no countersigned half signed before that time | each node, computed |
| `not-formed` | the writer refused the acceptance with `quote-expired` or an extension's reason, in `state_reason`. A refusal with `quote-superseded` or `quote-already-agreed` is not this state: it ends only that acceptance (see [Deal rules](#deal-rules)). | the writer files an acceptance it cannot take (see [Reason codes](#reason-codes)) | writer, in a snapshot with `seq` 1 |
| `cancelled` | the quote author cancelled, with a `cancel_reason` code. Every commitment is then `cancelled`, and the agreement is `cancelled`, not `closed`. | `agreement.cancel` | writer |

- The states before `agreed` come from signed records each node holds, and from each node's clock for `expired`, so each node can show them on its own. From `agreed` on, the writer's snapshot is the state.
- **One way out of an end state.** A countersigned half whose `issued_at_secs` is before `quote_expires_at_secs` moves the deal from `expired` to `agreed`, even when it arrives later. The writer never countersigns after the expiry by its own clock. It sends `not-formed` with `quote-expired` instead. A counterparty that released its reservations at the expiry and then gets a late countersigned half tries to confirm as usual. A confirm never takes a seat again, so after a release it is always refused with `reservation-lost`, also when the seat is free. The counterparty then signs a `commitment-failure`, and the commitment ends `failed`.
- The overview lists `requested → quoted → agreed → closed, or expired, or cancelled`. This document adds `accepted`, `declined` and `not-formed` (today's `conflict`), because each is a real end or wait that a person sees.
- Today's `scheduled` and `in-progress` are not deal-core states. They become step records of the scheduling extension (rule 1 of the extensions change).

#### Reason codes

Every code a deal can end with or a method can refuse with, in one place.

| Code | Meaning | Carried in |
| --- | --- | --- |
| `quote-superseded` | the accepted version is not the latest one held | `agreement.accept` error on the counterparty's node; a `not-formed` snapshot for that version only, when the writer finds it. The deal keeps its state. |
| `quote-already-agreed` | another version of this quote id already formed an agreement. The version check and "no revision after acceptance" leave only a bug or a restored backup as a cause. | `not-formed` snapshot for that version only. The deal stays `agreed`. |
| `quote-expired` | the writer filed the acceptance after the quote's expiry | `not-formed` snapshot |
| the extension's reason, for example `slot-taken` | the writer's own reserve failed | `not-formed` snapshot, as `state_reason` |
| `reserve-failed` | the counterparty's own reserve failed; the extension's reason comes with it | `agreement.accept` error |
| `reservation-lost` | a confirm was refused after the reservation expired | `commitment-failure`, then the commitment's `reason` |
| `other-commitment-failed` | another commitment of the agreement failed | the commitment's `reason` (state `cancelled`) |
| `quote-already-accepted` | the author tried to revise a quote that has an acceptance | `quote.set` error |
| `quote-ended` | the author tried to revise a quote id whose deal has ended | `quote.set` error |
| `writer-countersigns` | the quote author called `agreement.accept` on its own quote | `agreement.accept` error |
| `commitment-moved` | a commitment is no longer `promised` or `payment-requested` | `agreement.cancel` error |
| `commitment-kind-not-supported`, `quote-too-large` | see [Commitment](#commitment) and [Where disclosures travel](#where-disclosures-travel) | `quote.set` error |
| `progress-fork` | two snapshots with the same `seq` and different content | a local warning on the counterparty's node |
| `consent-expired` | an as-listed enquiry arrived, or was answered, after its `valid_until_secs` | `deal-decline` `code`, from the owner's node |
| `offering-withdrawn` | the listing named by an as-listed enquiry is withdrawn | `deal-decline` `code`, from the owner's node |
| `instant-not-allowed` | `acceptance: instant` on a listing that is not open to anyone, or is neither a slot offering nor `not_limited`; the error names which | `listing.set` error |
| `as-listed-not-complete` | `terms_from_offering` refused the listing; the error carries its reason (`price-not-fixed`, `tax-not-included`, `at-receiver`, `slot-required`, `slot-not-offered`, `no-deal-terms`, `offering-not-active`, `no-currency-accepted`, `not-an-offering`, `quote-too-large`) | `enquiry.set` error |
| `eep-unknown`, `version-unknown`, `version-superseded`, `not-holder`, `eep-closed`, `eep-expired`, `eep-claimed`, `eep-terms-mismatch`, `eep-not-held`, `demand-late`, `demand-open`, `split-limit`, `cause-not-supported`, `eep-return-to-counterparty`, `no-active-offering`, `currency-not-offered` (plus `offering-withdrawn` on a demand decline) | EEP rules, obligation wire refusals, and deal EEP gates | defined in [roym-obligations](../roym-obligations/change.md) |

#### Deal rules

- A deal is one quote id. One enquiry can lead to several deals. Each may form its own agreement, for example when the author offers two options and the counterparty takes both.
- **Every end of a deal ends its quote id:** `declined`, `expired`, `not-formed`, `cancelled` and `closed`. Only `quote-expired` and an extension's reserve or confirm reason make a deal `not-formed`. `quote.set` refuses a new version of that quote id with `quote-ended`. A new offer is a new quote id in the same conversation. The Hub's "send a new quote" action fills it from the old one, so for the person this is one click.
- **A refused acceptance is not an end.** When the writer refuses an acceptance with `quote-superseded` or `quote-already-agreed`, its snapshot names the refused version's `record_id` as `agreement`, and it ends only that acceptance. The counterparty's node releases the reservations it took for that version. The Hub shows the refusal on that version's card. The deal keeps its state: `quoted` when no version has formed an agreement, so the latest version can still be accepted, or `agreed` when one has.
- So the fence row `decision:<quote_id>` is written once and never reused.
- This differs from today, where a new version clears a decline (`quote_ops.rs:610`) and a `conflict` quote can be revised. One rule for every end is simpler, and it keeps the fence a single unique insert.

#### Commitments

Every commitment starts `promised` when the agreement forms. "Final" states are marked **(final)**.

| Kind | Path to success | Failure ends |
| --- | --- | --- |
| `fulfilment` | `promised` → `claimed` (giver's half) → `fulfilled` **(final)** (receiver's half) | `ended-unconfirmed` **(final)** at the track end; `failed` **(final)** with a reason; `cancelled` **(final)** |
| `currency` | `promised` → `payment-requested` (optional `payment-request`) → `claimed` (payer's half) → `acknowledged` **(final)** (payee's half) | `ended-unconfirmed` **(final)**; `cancelled` **(final)** |
| `eep-issue` | `promised` → `issued` **(final)** | `ended-unconfirmed`, `cancelled` (M08E may add more) |
| `eep-transfer` | `promised` → `endorsed` → `reissued` **(final)** | `refused` **(final)** with one of the VX-27 reasons; `cancelled` with `awaited-not-settled` or `transfer-not-done`; `ended-unconfirmed` with `not-endorsed` or `no-answer-seen` |
| `eep-return` | `promised` → `returned` → `closed` **(final)** | `ended-unconfirmed`, `cancelled` |

A `currency` commitment has no `failed` end, because its only reason, `reservation-lost`, cannot happen to it.

**Events.** The transition function takes one commitment's state and one event:

- `giver-half`: the giver's settlement half is filed.
- `receiver-half`: the receiver's settlement half is filed.
- `payment-request`: the receiver of a currency commitment files a `payment-request`.
- `tick`: the writer's sync runs after the commitment's track end (see **Track window** below).
- `cancel`: `agreement.cancel`. It is allowed only when every commitment of the agreement is `promised` or `payment-requested`. Otherwise `agreement.cancel` is refused with `commitment-moved`, and no commitment changes.
- `failure`: a `commitment-failure` for this commitment, from its giver. Only for a commitment whose extension has a reserve hook.
- `other-failed`: another commitment of the same agreement became `failed`.

"No change" in a final state means: the record is kept as evidence, and the state stays. "Refused" means the call or the filing is refused. An event a kind does not list (for example `payment-request` on a `fulfilment`) is refused.

`fulfilment`:

| State | `giver-half` | `receiver-half` | `tick` | `cancel` | `failure` | `other-failed` |
| --- | --- | --- | --- | --- | --- | --- |
| `promised` | `claimed` | `fulfilled` | `ended-unconfirmed`, `claimed: false` | `cancelled` | `failed`, `reservation-lost` | `cancelled`, `other-commitment-failed` |
| `claimed` | no change | `fulfilled` | `ended-unconfirmed`, `claimed: true` | refused | refused | no change |
| any final | no change | no change | no change | refused | refused | no change |

`currency`:

| State | `payment-request` | `giver-half` | `receiver-half` | `tick` | `cancel` | `other-failed` |
| --- | --- | --- | --- | --- | --- | --- |
| `promised` | `payment-requested` | `claimed` | `acknowledged` | `ended-unconfirmed`, `claimed: false` | `cancelled` | `cancelled`, `other-commitment-failed` |
| `payment-requested` | no change | `claimed` | `acknowledged` | `ended-unconfirmed`, `claimed: false` | `cancelled` | `cancelled`, `other-commitment-failed` |
| `claimed` | no change | no change (a `supersedes` correction replaces the held half) | `acknowledged` | `ended-unconfirmed`, `claimed: true` | refused | no change |
| any final | no change | no change | no change | no change | refused | no change |

- The receiver's half settles a commitment even with no giver's half, as today. A payee can acknowledge a payment the payer never claimed.
- `cancelled` comes from `agreement.cancel` or from `other-failed`. Neither undoes a half.
- `failed` has one reason code in v1: `reservation-lost`.
- **When one commitment fails,** the writer cancels every other commitment that is still `promised` or `payment-requested`, with `other-commitment-failed`, in the same snapshot. Without this rule, a payment for a service that could not be given would end `ended-unconfirmed` after 30 days, and evidence would point at the payer. A commitment that already has a half keeps its own path: a payment already claimed may still be acknowledged. Refunds are outside Roym, as today.
- **Track window.** A commitment's track ends at `max(window.latest_secs, agreed_at_secs) + TRACK_WINDOW_SECS`. The 30 days is today's value. The `max` is a change: today the end is `window.latest_secs`, or the scheduling time when there is no window, plus 30 days (`track_window_end` in `booking.rs`). With no window, the new rule uses `agreed_at_secs`. A deal recorded after the work (a window that ended before the agreement) still gets 30 days. `agreed_at_secs` is the `issued_at_secs` of the writer's countersigned half, so both parties have the same value. The writer applies a `tick` on each sync, as today. The date is not in the snapshot, because `window` is hidden (see [Progress snapshot](#progress-snapshot)). Each party computes it from the `window` disclosure it holds, and the Hub shows it.
- The EEP rows give the names from the overview. The obligations document fixes their records and may add failure ends.

### Single writer and keeping the counterparty's copy in step

- **The writer is the quote author's `transaction` service, always.** It writes the agreement row, every commitment state and every progress snapshot. This keeps today's rule. In Want-Bid the writer is the bidder, because the bidder writes the quote.
- **The counterparty writes only its own signed records:** its enquiry, its acceptance half, its declines, its settlement halves and its commitment failures. It sends each as a card.
- **The fence.** The writer takes one row, `decision:<quote_id>`, with a unique insert. The key is the quote id, not the version's `record_id`, so at most one version of a quote becomes an agreement. The full order of steps, with crash recovery, is in [The writer's decision](#the-writers-decision).
- **The version check.** `agreement.accept` on the counterparty's node refuses a version that is not the latest one it holds (`quote-superseded`). The Hub shows "Accept" only on the card of the latest version of a quote id. The writer repeats the check when it files the half, because a card can arrive late. Together with the fence and the rule below, this closes both paths of the gap in today's code (see [Facts checked in the code](#facts-checked-in-the-code)).
- **The writer never signs first.** `agreement.accept` on the quote author's own node is refused with `writer-countersigns`. The writer countersigns only in `transaction.sync`, after its decision. Today the author of a quote with no slot may accept first (`accept` and `prepare_author_booking` in `agreement_ops.rs`). This is removed, so every deal has one order.
- **No revision after acceptance.** `quote.set` refuses to revise a quote id once the writer holds an acceptance of any version of it (`quote-already-accepted`).
- **How the counterparty's node files the writer's records** (in `transaction.sync`, which reads the conversation, as today):
  - A quote, a countersigned half or a snapshot is filed only when the writer signed it.
  - A snapshot replaces the held one only when its `seq` is higher.
  - Two snapshots with the same `seq` and different content are a `progress-fork`. The node keeps the first, keeps the second as evidence, and shows a warning. The writer's own code never makes a fork. A fork means a bug or a restored backup.
  - A missing `seq` (a lost card) is not an error. The next snapshot carries the whole state.
- **The writer's `seq` after a restore.** During sync, the writer reads its own snapshot cards in the conversation and continues from the highest `seq` it finds there or holds. So a writer restored from an old backup does not reuse a `seq` the counterparty already holds.
- **The writer's records after a restore.** Before the writer signs a countersigned half, or a snapshot with a given `seq`, and finds no stored row for it, it looks in the conversation for its own card with that record: its countersigned half over the same quote version, or its snapshot with the same `agreement` and `seq`. If it finds one, it stores that record under the usual row and uses it. So a restored writer never signs a second, different countersigned half or snapshot for the same place.
- **How the writer files the counterparty's records:** only from the counterparty DID the quote names, and only with the role that fits (for example, a payee half of a currency commitment only from that commitment's receiver).
- **What each node shows.** From `agreed` on, both nodes show the writer's snapshot. Each node also holds every signed half, so a person can always open the signed facts behind a state.

### The writer's decision

When the writer's `transaction.sync` files an acceptance half, it runs these steps in this order.

**Two rules hold for every step:**

- **A signed record is made once.** The writer stores each record it signs here with a unique insert, before it sends it: the countersigned half under `countersign:<agreement>` in `ledger`, and each snapshot under `snapshot:<agreement>:<seq>` in `agreement_progress`. If the row already exists, the writer uses the stored record and does not sign again. If the row is missing, for example after a restore from an old backup, the writer first looks in the conversation for a record it already sent (see **The writer's records after a restore** in [Single writer](#single-writer-and-keeping-the-counterpartys-copy-in-step)).
- **The row that ends a step is written last,** after the cards are sent. A crash before that write makes the next sync run the step again. It then sends the same stored records again. The counterparty's node files a repeat as a repeat: the same `seq` with the same bytes is not a `progress-fork`.

**Steps:**

1. **Checks.** The half is signed by the counterparty the quote names. The accepted version is the latest one the writer holds; otherwise the code is `quote-superseded` (see [Deal rules](#deal-rules)). The writer's clock is before the quote's expiry; otherwise the code is `quote-expired`.
   **A refusal** in this step writes no fence row. The writer signs and stores a snapshot with `seq` 1, state `not-formed`, the code in `state_reason`, and the refused version's `record_id` as `agreement`. It sends that snapshot. Last, it creates the row `refused:<half record_id>` = `{ quote_id, code, at_secs }` in `ledger`. A later sync that finds this row skips the half, so two syncs send one refusal.
2. **Fence.** `create` the row `decision:<quote_id>` = `{ state: "deciding", agreement: <version record_id>, at_secs }` in the `ledger` collection. If the row exists with the same agreement, this is a repeat: a repeat of a `deciding` row runs Recovery's three checks. If it exists with another agreement: refuse this acceptance with `quote-already-agreed`, in the same way as a refusal in step 1. The decision row does not change.
3. **Reserve.** For each commitment the writer gives whose extension has a reserve hook, call the extension's local `reserve`, keyed by (agreement id, commitment id). Reserve is idempotent (EX-21). This is not one write with step 2: the reservation is in the extension service's own data, and a data-layer write covers one collection of one service.
4. **Finish.**
   - **If every reserve succeeded,** `confirm` each reservation.
     - If every confirm succeeded: store the countersigned half (`countersign:<agreement>`), and store a snapshot with `seq` 1 and state `agreed`. Send both. Last, put the decision row to `agreed`.
     - If a confirm is refused (the reservation expired and was given away, EX-20, EX-22): first store a snapshot with `seq` 1, state `not-formed` and the extension's reason. This stored snapshot is the decision. Then `release` every other reservation of this agreement, also the ones already confirmed, and send the snapshot. Last, put the decision row to `not-formed` with that reason. No agreement has formed, because `confirm` comes before the countersign, so no `commitment-failure` is needed.
   - **If one reserve failed:** first store a snapshot with `seq` 1, state `not-formed` and the reason. Then `release` the others and send the snapshot. Last, put the decision row to `not-formed` with the reason.

**Release after confirm.** Step 4 can release a reservation that is already confirmed. So `release` must free a reservation in any state, confirmed too, as long as no settlement half exists for its commitment. This is a rule for every extension with a reserve hook (see [Differences from the overview and sibling changes](#differences-from-the-overview-and-sibling-changes)).

**Recovery.** On every sync, the writer finishes each decision row that is still `deciding`, in this order:

1. If a stored `snapshot:<agreement>:1` has state `not-formed`, the decision is already made. The writer does not reserve or confirm again. It releases every reservation of the agreement, sends the stored snapshot, and puts the row to `not-formed` with the stored reason.
2. Else, if no `countersign:<agreement>` row exists yet, it checks the expiry again by its own clock. Past the expiry, it stores a snapshot with state `not-formed` and `quote-expired`, releases every reservation of the agreement, sends the snapshot, and puts the row to `not-formed`.
3. Else it runs steps 3 and 4 again.

 This is safe, because reserve, confirm and release are idempotent, every signed record is reused from storage, and a stored `not-formed` snapshot is never undone by a later reserve or confirm that succeeds. Two syncs at the same time are safe for the same reasons: the second one finds the row in step 2 and repeats. A reservation left by a crash that is never finished expires on its owner's node (EX-20). Only the writer writes the decision row, so the later `put` in step 4 needs no fence.

**What `quote.set` reads.** `quote.set` refuses a new version with `quote-ended` when the deal has ended. It finds an end in any of these: a decision row in state `not-formed`; a latest snapshot in state `cancelled` or `closed`; a `refused:` row with this `quote_id` and code `quote-expired`; a held `deal-decline`; or the quote's expiry by the writer's own clock. A deal that is `accepted` or `agreed` is refused earlier, with `quote-already-accepted`.

### Reserve, confirm and release: the agreement side

The hooks themselves (their idempotency, expiry and the owner's clean-up) are the extensions change's (EX-5, EX-6, EX-20 to EX-22). This section says when the deal core calls them.

#### Who reserves

**The giver of a commitment owns its reservation**, when the commitment's extension has a reserve hook. The giver's node reserves, confirms and releases. No record field names the owner, because this rule needs none. A case where the receiver owns the reservation (for example a wanter that books its own venue) is not in v1. If M08F needs it, it adds a visible `reserved_by` field.

**Each owner reserves on its own node, at the moment it signs.** There is no reserve call between nodes.

1. **The counterparty gives a resource that needs a reservation** (for example a service in a booked slot). `agreement.accept` calls the extension's local `reserve` for each such commitment, before it signs. If one fails, it calls `release` on the ones that succeeded, signs nothing, and answers `reserve-failed` with the extension's reason.
2. **The writer gives such a resource** (the usual List-Search case, today's slot booking). The writer reserves in step 3 of [The writer's decision](#the-writers-decision). If one reserve fails, it releases the others, signs no half, and sends a snapshot with state `not-formed` and the reason. The counterparty's node then releases its own reservations. The writer forms the agreement on its own node, so it confirms its own reservations at once. They never wait for an expiry.
3. **Confirm.** When the counterparty's node files the countersigned half, it calls `confirm` for its own reservations. If a confirm is refused (EX-22: expired, and the resource was given to someone else), it sends a `commitment-failure` with `reservation-lost`, and the writer marks that commitment `failed`.
4. **Release** also happens when the deal ends `expired`, `not-formed`, `declined` or `cancelled`. It also happens for one commitment, while the agreement goes on, when that commitment ends `failed` or `cancelled` (also by `other-commitment-failed`): the giver's node releases its reservation when it writes or files the snapshot that shows that state. A release that fails is tried again by the next sync of that node, until it works.

This differs from the extensions change's text, which says the writer "calls reserve … on the resource owner's node". Calling another node would need a new wire-reachable method. Reserving at signing time gives the same result with none. The owner agreed to this (open question 5). The extensions change's text is updated at its close-out.

### Selective disclosure

#### What is hidden

The hidden fields are fixed in code, per object, as listed in the field tables above. The quote author cannot choose to make a price visible. This matches the overview's rule: outcomes are visible, amounts and payment details are hidden.

Visible always: ids, the two parties, the currency, the expiry, the home exchange, the category, and for each commitment its id, giver, resource kind, commitment kind, extension and `after` list. Hidden always: the free text, the offering, every declared value, details, window, location and every payment detail.

A signed record also holds no value computed from a hidden field. For this reason the progress snapshot carries no track end date. One small leak is accepted: when a commitment ends `ended-unconfirmed`, the snapshot that shows it is signed soon after its track end, so its `issued_at_secs` shows that date roughly (to within the time between two syncs). It is accepted, because it shows only the end of the time to settle, only roughly, and only for a commitment that nobody settled.

#### The encoding

The format is SD-JWT's disclosure and digest format, from RFC 9901, "Selective Disclosure for JSON Web Tokens" (November 2025). We take its disclosure, digest and `_sd` rules exactly, and leave out its JWT wrapper. Our own rules on top of RFC 9901 are marked "Roym rule".

For each hidden field of an object:

1. **Salt.** 16 bytes from the host's secure random source, encoded base64url with no padding (22 characters). A fresh salt for every field of every version. Never derived from data. (Roym rule. RFC 9901, section 4.2.1, requires only a string, and recommends 128 bits.)
2. **Disclosure.** The JSON array `[salt, name, value]`, serialised as compact UTF-8 JSON (no spaces), then encoded base64url with no padding. `name` is the field name, for example `"declared_value_minor"`. `value` is the field's value, or `null`.
3. **Digest.** SHA-256 over the US-ASCII bytes of the disclosure string (the base64url text, not the decoded JSON), encoded base64url with no padding (43 characters).
4. **Place.** The field is left out of the object. Its digest goes into that object's `_sd` list. RFC 9901 allows an `_sd` list at any level (section 4.2.4.1). The list is sorted ascending by byte value, so its order says nothing about the order of the fields. (Roym rule: sorted. RFC 9901 allows sorting or shuffling. We sort, so the canonical bytes are stable.)
5. **Algorithm.** No record carries `_sd_alg`. RFC 9901, section 4.1.1, allows it only at the top level, and an absent `_sd_alg` means SHA-256. Our verifier uses SHA-256 only.

The digest is over the disclosure string as sent. So our canonicaliser (key-sorted `serde_json`, not RFC 8785) never has to reproduce the JSON inside a disclosure.

What we leave out of SD-JWT, and why:

| SD-JWT part | Here | Why |
| --- | --- | --- |
| JWS signature and the `~` combined format | our signed envelope; disclosures travel in the card | Roym records are already signed envelopes with delegation certificates. |
| Key binding JWT | not used | The presenter does not have to prove it holds a key. Any holder may present. This is not a goal here. |
| Decoy digests | not used | Every object always has the same hidden field names (with `null` values), so the number of digests already says nothing. |
| Array element disclosures (`{"...": digest}`) | not used | No list element is hidden on its own. `payment_methods` is hidden as a whole. |
| Nested disclosures | not used in v1 | `details` is hidden as a whole. |
| `_sd_alg` | not carried | An absent `_sd_alg` means SHA-256 (RFC 9901, section 4.1.1), the only algorithm we use. |

#### Where disclosures travel

- The card wrapper (`crates/roym_core/src/card.rs:37`) gains one optional field: `disclosures`, a list of strings, empty by default. The card rule "nothing derived from the envelope" still holds. A disclosure is not derived from the envelope. The receiver checks each one against a digest.
- The quote card carries every disclosure of the quote. The counterparty's node checks them and stores them with the quote.
- A receipt half card carries none. Both parties already hold the quote's disclosures.
- A settlement card carries the disclosures of its own hidden fields.
- **Size limits.** All disclosures of one record together are at most 96 KiB, encoded. The `details` disclosure of one commitment is at most 8 KiB, so one large `details` cannot use the whole limit. `quote.set` refuses a larger quote with `quote-too-large`. The Hub's quote form shows the size against the limit before the person signs. The payload holds only digests, so it stays at a few KiB, and 96 KiB leaves room for it and the envelope in the 160 KiB card body. C2's plan checks this number against the real envelope size.
- Both parties keep all disclosures in their backup bundle. Without them, a party cannot show its own deal.

#### Verifying

Given an envelope and some disclosures, the verifier:

1. verifies the envelope as today;
2. for each disclosure: decodes it, checks it is a 3-element array whose salt is a string, computes its digest, and finds that digest in exactly one `_sd` list;
3. refuses if a digest appears twice anywhere in the payload, if the name is not a hidden field of that object, if the name equals a visible field, or if the value fails the field's type and limits (a non-integer number fails);
4. returns the payload with the disclosed fields put back, and every other hidden field marked "hidden".

The counterparty's node also checks, before it accepts a quote, that it received a disclosure for every digest, that every salt is 16 bytes (Roym rule), and that no salt repeats inside the record. It cannot check that a salt is random. An author who wants to leak a price can do so anyway, by telling someone.

#### Showing a deal to a third party

```text
Presentation {
  presentation_version: 1
  records:      [ envelope ]   // a quote version, and/or one or both receipt halves;
                               // optionally the progress snapshot, settlement,
                               // commitment-failure and step records of the same deal
  disclosures:  [ string ]     // the ones the presenter chooses
}
```

- The verifier checks that every record names the same deal. A quote and receipt halves must have equal `terms`. Receipt halves, the snapshot and settlement records must name the same agreement.
- A quote alone can be shown, before any agreement, for example to ask a contact "is this a fair price?" (VX-11, AG-34).
- A progress snapshot counts as the writer's only when it is bound as in [Progress snapshot](#progress-snapshot). Otherwise the verifier shows it as "writer not checked".
- **Field paths** name what to show: `terms.<field>` for a field of `terms`, `terms.commitments[<commitment_id>].<field>` for a commitment's field, and `<record_id>.<field>` for a hidden field of a settlement record. Examples: `terms.scope`, `terms.commitments[c2].declared_value_minor`.
- A `commitment-failure` must be signed by the party that the failure counts against, with that party's reason. A commitment has at most one. A `step` must be a step that the commitment's extension declares, signed by the party whose role may record it. Its `data` stays hidden. A failure or step of an extension that the verifier does not know is accepted, and the view lists it under `not_checked`.
- The verified view gives the snapshot (`snapshot`: its record id, `seq`, state and signing time), the failures (`failures`) and the steps (`steps`) beside the records. A snapshot that lists one commitment twice is refused.
- A presentation with no disclosures still shows each commitment's kind, giver and outcome. That is what reputation needs without consent (overview principle 9).
- **What cryptography cannot stop.** Both parties hold every disclosure. Either can show any hidden field. The overview's rule that amounts need the other party's grant is kept by honest clients and judged by reputation. It is not enforced by the format. The M08G disclosure ADR defines the grant.
- M08G evidence records will embed a presentation. This document fixes only its format.

### Mixed exchanges and declared values

Every agreement is an exchange of resources for resources. It holds 1 to 16 commitments, and each commitment gives one resource from one party to the other. Either side may hold any mix: services, goods, money, and EEPs from M08E. No rule depends on whether money is in the agreement.

- **One unit of account.** `terms.currency` is always required. Every declared value is stated in it, so the two sides can be compared and reported. The Hub fills it from the offering's currency.
- **One writer for the values.** The quote author writes every declared value, including the values of what the counterparty gives, because it is the single writer of the quote. The counterparty agrees to each value by signing its half. So both parties always report the same value for one commitment.
- **Ranges.** A declared value is 0 to 10^15 minor units. 0 means "given for free". A `currency` commitment's value is its amount, so it is at least 1. A free service is an agreement with no currency commitment (see open question 9), not a currency commitment of 0.
- **The two sides' totals need not be equal.** An uneven agreement can be a gift, a discount, or a fair trade that the declared values do not capture well. Before a party signs, and on the agreement screen after, the Hub shows that party:
  - the total it gives and the total it receives, in the unit of account;
  - when they differ, the difference and which way it goes, for example "You give ₹100 more than you receive".
  The difference is shown whenever the totals differ. There is no threshold. It never blocks signing.
- **The difference is computed, never stored.** It is a sum of values both parties already signed. A stored copy could disagree with them. An author who wants to explain a difference writes it in `scope`, or in the conversation.
- **What the counterparty may give.** An offering says what its owner accepts in return. The offering states a `price` and an `accepts` list (currency with payment methods and a payee, goods or services, EEPs yes or no; `crates/roym_core/src/intent/price.rs`). The Hub pre-fills one currency commitment from the counterparty, from the `price` and the `currency` entry (AG-48). Either way this is only a starting point. No node checks a quote against the offering: the quote author owns both, and may agree to something its offering does not list.
- **Quote form defaults.** The author types only what the offering cannot say, usually the scope. AG-48 gives the fill order. The author's saved deal terms are local settings of the author's own node, not a record. Defaults save typing for the author only: the counterparty still sees every term on the quote card, because what binds is what was signed.
- **What changed between versions.** Before agreeing, the Hub shows one combined summary for each side (AG-47). It shows facts only: what each side gives, what changed, and the totals. Roym does not judge whether a deal is fair.
- **Settled in another form.** At handover, the parties may agree to a different form than the agreement says, for example part cash and part goods. The receiver settles the commitment as usual and writes the real form in `settlement_note`. Because each resource has a value in the unit of account, the declared value usually stays right, and only the form differs. If the receiver accepts less than the declared value, the note says so. The statement still shows the declared value, next to the note, and the participant corrects it by hand if needed. Roym does not record a second value per commitment.
- An agreement with a booked slot on each side uses both reserve paths (writer and counterparty) from the section above.
- The statement lists each commitment with its declared value. Its totals per currency and direction show what the participant gave and received over the period.

### Event log and statement

#### Where the event log lives

**Decision: the event log of agreements lives inside `transaction`, and so does the statement export. The `obligation` service (M08E) keeps its own log of EEP events. The statement reads it through one local call.**

This confirms the overview's "inside `transaction`" for agreements and the statement. It rejects one shared log written by two services, for these reasons:

- **One writer per record.** If `obligation` appended to a log that `transaction` owns, the log would have two writers.
- **Complete by derivation.** A log entry is not written in the same call as the state change, because every data-layer write covers one collection. Instead, every `transaction.sync` runs the same derive step as `eventlog.rebuild`: it derives the entries from the records and snapshots the node holds, and creates the missing ones. A crash between a state change and its entry is repaired on the next sync. A log in another service could only be repaired by calling it on every sync.
- **No new dependency on the deal path.** `obligation` would otherwise call `transaction` on every EEP event. Now only the statement export, which is a read, calls `obligation`.

#### The log entry

Collection `event_log` in `transaction`. Entries are only ever created, never changed or deleted. Each entry's row id is derived from the event, so creating it twice is refused by the data layer, and a repeat is a no-op.

```text
EventLogEntry {
  id:               "<agreement>:<commitment_id or '-'>:<event>"   // row id; unique
  occurred_at_secs: u64           // the issued_at_secs of the signed record behind the event;
                                  // the same on both nodes (see below)
  recorded_at_secs: u64           // indexed; when this node created the entry; the list cursor
  event:            "agreement-formed" | "agreement-closed" | "agreement-cancelled"
                  | "agreement-not-formed" | "commitment-settled" | "commitment-failed"
                  | "commitment-ended-unconfirmed" | "commitment-cancelled"
  agreement:        "rec_…"
  conversation:     string
  counterparty_did: string        // the other party, seen from this node
  commitment_id:    string or absent
  direction:        "given" | "received" | absent   // for commitment events
  resource_kind:    string or absent
  commitment_kind:  string or absent
  final_state:      CommitmentState or absent        // the state the commitment event ends in
  currency:         string
  declared_value_minor: i64 or absent
  settlement_note:  LocalText or absent              // from the receiver's settling half
  records:          [ "rec_…" ]   // the signed records behind the event
}
```

- The entry is local data, not a signed record. The signed records it points at are the proof.
- The entry holds the declared value in plain form. It never leaves the node, except in the participant's own statement and backup.
- **Two times.** `occurred_at_secs` is the `issued_at_secs` of the signed record behind the event: the receiver's settling half for `commitment-settled`, the countersigned half for `agreement-formed`, and the writer's snapshot for the other events. So both parties give one event the same time. Statement periods and dates use it. `recorded_at_secs` is local, and only orders `eventlog.list` (and `eeplog.list`), so an old event that is appended late is not skipped by the cursor. This guarantee holds across whole seconds: `recorded_at_secs` has one-second resolution, so if page 1 ends at `(T, id_k)` and another derive in that same second `T` writes a new entry whose `id` sorts before `id_k`, `after: (T, id_k)` skips that entry and a reader must list from the start (owner kept rule, 2026-12-15).
- **Who appends.** Each node appends for its own deals: the writer when it changes a state, the counterparty when it files a snapshot. The counterparty derives the events by comparing the new snapshot with the one it held, so a lost snapshot loses no event.
- **Nothing on the deal path reads the log** (AG-28). Readers are `eventlog.list`, `statement.export` and, later, policy hooks.
- **Rebuild.** Every entry can be derived from the records and snapshots a node holds. `eventlog.rebuild` derives them again and creates only the missing ones. It helps after a restore from an old backup.

#### The statement

`statement.export { from_secs, to_secs }` returns:

```text
Statement {
  statement_version:  1
  owner_did:          string
  from_secs, to_secs: u64          // [from, to)
  generated_at_secs:  u64
  rows: [ {
    agreement, commitment_id
    agreed_at_secs, settled_at_secs     // occurred_at_secs of agreement-formed, commitment-settled
    direction:            "given" | "received"
    counterparty_did:     string
    counterparty_name:    string or absent    // from the owner's contacts; not signed
    resource_kind, commitment_kind
    description:          LocalText           // the original text binds
    currency:             string
    declared_value_minor: i64
    settlement_note:      LocalText or absent // from the receiver's settling half
    records:              [ "rec_…" ]
  } ]
  open_at_end: [ … same row shape, without settled_at_secs … ]   // agreed, not final at to_secs
  totals: [ { currency, direction, resource_kind, sum_minor: i64 } ]
  eeps: EepSection
}
```

- A row is a commitment whose `commitment-settled` event has its `occurred_at_secs` in the period. Because this time comes from a signed record, both parties put one commitment in the same period and show the same dates. The receiver writes it, as the signer of the settling half, so it is that party's statement of when it received the resource.
- Failed and cancelled commitments are not given or received, so they are not rows. (The owner agreed to this. See open question 10.) An `ended-unconfirmed` commitment is not a row either, because it did not settle. It is not in `open_at_end` either, because it is final. The event log still holds an entry for each of these three ends, so a participant can find them.
- Totals are per currency. Roym never converts between currencies.
- The Hub offers the statement as a CSV download with one line per row, plus a JSON download of the whole object.

#### The EEP hook

```text
EepSection =
  | { status: "not-available" }                       // no obligation service on this node
  | { status: "unavailable", reason: string }         // the call failed
  | { status: "available",
      outstanding_at_start: [ EepPosition ],
      outstanding_at_end:   [ EepPosition ],
      events:               [ EepEvent ] }             // shape fixed by the obligations doc

EepPosition {
  eep_id, version: u32
  role:              "issuer" | "holder"
  issuer_did, holder_did
  currency, face_value_minor: i64
  expires_at_secs
  record_id
}
```

- `statement.export` gets the section from one local call to the `obligation` service: `obligation.statement-part { from_secs, to_secs }`, which returns the `available` form. The obligations document owns that method. This document fixes only its output shape and the three states.
- Until M08E, there is no `obligation` service, so the section is `not-available`. The statement never shows an empty list in place of "not available" or "unavailable".
- An EEP commitment inside an agreement (for example `eep-issue`) is a row like any other commitment. The EEP section adds positions; it does not repeat those rows.

### Methods

Every method below is **local-only**: it answers only calls from the same node (`admit::require_internal`), as every `transaction` method does today. **This change adds no wire-reachable method.** All traffic between the two parties is Conversation cards, which the overview's channel table already names for deals. The reserve hooks are local calls on each owner's node (see above), so they need none either.

| Method | Status | What it does |
| --- | --- | --- |
| `enquiry.set`, `.get`, `.list`, `.history`, `.verify` | renamed from `request.*` | as today, with the new `description` shape. `enquiry.set` also takes `as_listed`, with the verified offering envelope, `viewed_lang` and `viewed_via_mt` to store locally. It refuses `as-listed-not-complete` with the reason from `terms_from_offering`. |
| `quote.from-offering` | new | quote author only. Input: an `as_listed` enquiry. Builds the terms with `terms_from_offering` from the current version and calls the `quote.set` path. Applies the rules of [Agree as listed](#agree-as-listed): declines `offering-withdrawn` or `consent-expired`. The driver calls it for `instant`; the owner's confirm calls it for `confirm-first`. |
| `agreement.close` | new | input: an agreement, `as: giver \| receiver`, and the list of commitment ids the person confirmed. Signs one half per listed commitment, as `payment.acknowledge` or `fulfilment.sign` would. Skips a commitment already settled or final. Returns the records made. |
| `quote.set` | changed | input: `answers`, `counterparty_did`, `terms` with plain values. The service picks salts, builds digests, signs, and sends the card with all disclosures. The service assigns the commitment ids. Refuses `quote-already-accepted`, `quote-ended`, `commitment-kind-not-supported`, `quote-too-large`. |
| `quote.get`, `.list`, `.history` | changed | the view holds the plain values for the two parties, from the stored disclosures |
| `quote.verify` | changed | input: an envelope and optional disclosures. Returns the verdict and the disclosed fields. |
| `quote.decline` | removed | replaced by `deal.decline` |
| `deal.decline` | new | signs and sends a `deal-decline` for a quote version, an enquiry, or one's own enquiry (a withdrawal) |
| `agreement.accept` | changed | counterparty only: refuses on the quote author's node (`writer-countersigns`) and for a version that is not the latest held (`quote-superseded`). Reserves this node's own resources, then signs and sends this party's half. Input adds `viewed_lang`, `viewed_via_mt`. |
| `agreement.get`, `.list` | changed | the view holds every commitment with its state, from the latest snapshot |
| `agreement.verify` | changed | input: an envelope and optional disclosures |
| `agreement.cancel` | new (from `booking.cancel`) | quote author only, with a `CancelReason` code, while every commitment is `promised` or `payment-requested` |
| `agreement.progress` | new (from `booking.get` and `booking.history`) | the snapshots of one agreement, latest first |
| `deal.present` | new | input: a quote version record_id, the records to include, and the [field paths](#showing-a-deal-to-a-third-party) to show. Returns a `Presentation`. |
| `deal.verify-presentation` | new | verifies a `Presentation` from someone else and returns what it shows |
| `payment.request` | changed | input adds `commitment_id` |
| `payment.acknowledge` | changed | input adds `commitment_id`; `method` and `reference` become hidden fields |
| `payment.get`, `.verify` | changed | per commitment; `verify` accepts optional `disclosures` |
| `fulfilment.sign` | changed | input adds `commitment_id` |
| `fulfilment.get`, `.verify` | changed | per commitment; `verify` accepts optional `disclosures` |
| `booking.*` | removed | the booking track moves to the scheduling extension; the deal parts move to `agreement.*` |
| `eventlog.list` | new | input: `after` (a `{recorded_at_secs, id}` cursor, or absent) and `limit`. Pages the log in `(recorded_at_secs, id)` order. |
| `eventlog.rebuild` | new | creates missing log entries from held records; returns the count made |
| `statement.export` | new | see [The statement](#the-statement) |
| `transaction.sync`, `.thread`, `.export`, `.import`, `.signing-status`, `.install-signing-certificate` | changed inside | sync files the new cards; export and import carry disclosures and the event log |
| the `*.ping` methods | `booking.ping` removed; `deal.ping`, `eventlog.ping`, `statement.ping` added | as today |

The reserve, confirm and release methods are the extension's, not `transaction`'s. They are local-only too. Their names and inputs are set with the extension manifest (extensions change).

### Card types

| Card | Change |
| --- | --- |
| `enquiry` | renamed from `request` |
| `quote` | new shape; the card carries disclosures |
| `agreement-receipt` | new shape |
| `agreement-progress` | renamed from `booking-progress`, new shape |
| `payment-request`, `payment-acknowledgement`, `fulfilment-receipt` | new shapes, per commitment |
| `deal-decline` | new |
| `commitment-failure` | new |

The fixed card table grows from seven types to ten, with `deal-decline` and `commitment-failure`. M08E adds `eep`, so the fixed card table has eleven entries (`CARD_TYPES` in `crates/roym_core/src/card.rs`). A `step` is a card of the extensions change. Widgets and widget answers are chat messages with their own content types, not cards.

### Where other changes connect

- **Extensions.** A commitment names its extension and carries its `details`. A `step` record names an `agreement` and a `commitment_id` from this document. Reserve and confirm are called at the points above.
- **Message forwarding (FW-7).** A forwarded quote travels as its signed envelope. Its hidden fields stay hidden unless the forward carries disclosures. In M08C, the forward action carries none. Whether a private forward may show the price is the M08G disclosure ADR's question.
- **EEPs (M08E, M08H).** The three EEP kinds, the `eep` hidden field, AG-24 to AG-26 and the statement's EEP section are reserved here. The obligations document fixes the `eep` field's shape and the settlement records. One open point for it: whether an EEP's face-value currency must equal the agreement's currency. The rule "one currency per agreement" suggests it must.
- **Intents and wants (M08D, M08F).** `answers.kind = "want"` and `home_exchange` are filled by M08F and built there (**built in F2, 2026-12-19**; see Deviations for `quote.set { want }`, `home_exchange`, `found_at` and the revision guard). M08D renamed `listing_id` to `intent_id` in place; `as_listed` keeps its name, and `acceptance` and `not_limited` stay on the record, which became the intent record (see Deviations, D1a). The product is not released, so the rename needed no migration.
- **Reputation (M08G).** Evidence embeds a `Presentation`. The progress snapshot and the receipt halves show outcomes with no disclosure.
- **Multilingual (M08B).** `LocalText` uses M08B's tags and limits. `viewed_lang` and `viewed_via_mt` (ML-18) sit in each acceptance half.

### What replaces today's records

The product is not released. Every shape changes in place, `SCHEMA_VERSION` of `transaction` goes from 4 to 5, and stored data from version 4 is not read. Development nodes start empty. No migration and no compatibility code is written.

| Today | After |
| --- | --- |
| `request` record, `request.*` methods | `enquiry` record, `enquiry.*` methods |
| `AgreedTerms` (one amount, one scope, one slot) | `DealTerms` with 1 to 16 commitments and hidden fields |
| quote `lang` + `translations` list | a `LocalText` per text field |
| `PaymentTiming` (`before-work`, `after-work`) | `after` on each commitment |
| `QuoteLocation`, `schedule` on the quote | `location`, `window` on each commitment |
| `slot_id` on the quote | the scheduling extension's `details.data` |
| `payee`, `payment_methods`, `tax_minor`, `fees_minor` on the quote | hidden fields of each currency commitment |
| `agreement-receipt` with plain `terms` | `agreement-receipt` with the digest-only `terms`, plus `viewed_lang`, `viewed_via_mt` |
| `booking-progress`, `BookingState`, `TrackState` | `agreement-progress`, `AgreementState`, `CommitmentState`; `scheduled`/`in-progress` become scheduling steps |
| `payment-*`, `fulfilment-receipt` per agreement, with plain terms | per commitment, no plain terms |
| local `quote.decline` | signed `deal-decline` |
| ledger rows `decision:<agreement>`, `seat:…`, `step:…` | `decision:<quote_id>` in `transaction`; seat and step rows move to the scheduling extension |
| collections `bookings`, `progress` | `agreement_progress`; new `event_log` |
| `ONE_PAYMENT_NOTICE` (one payment per quote) | one payment per currency commitment |

The Hub's quote, agreement and booking screens, `roymctl roym transaction`, the parity harness and the backup bundle sections change with these shapes.

### Differences from the overview and sibling changes

Each row is a rule from another document that this document changes. The last column names the document that is updated at close-out, so it describes the result.

| Rule there | This document | Why | Updated at close-out |
| --- | --- | --- | --- |
| VX-45 and the overview's "event log": one log holds every agreement and EEP event | Agreement events are in `transaction`'s log. EEP events are in `obligation`'s own log. The statement joins both through `obligation.statement-part`. | One writer per log, and each log is repaired by its own derive step. | The overview's VX-45. The obligations document owns VX-45 for EEP events and needs its own test row for it. Done (C8): a Deviation bullet records the split. |
| Overview: "each field of the quote is hashed with its own random salt"; amounts are "hidden fields by default" | A fixed set of hidden fields per object. Ids, parties, kinds and structure stay visible. The author cannot change the set. | Reputation needs outcomes with no disclosure. A choice by the author could make the price visible. | Overview, selective-disclosure paragraph. Done (C8). |
| Overview agreement life: `requested → quoted → agreed → closed, or expired, or cancelled` | Adds `accepted`, `declined`, `not-formed`. Every end ends the quote id. | Each is a real wait or end that a person sees. One rule for every end. | Overview; integrated spec. Done (C8). |
| Overview term "declared value": "what the giver would charge" | The quote author writes every value, and the other party agrees by signing (open question 1a). | One writer for the quote. | Overview Terms. Done (C8). |
| Overview term "barter" | Not used. Every agreement has one shape (open question 1). | Owner decision. | Overview Terms and text. Done (C8): the term is gone and the text says "mixed exchange". |
| Extensions EX-5 ("the deal core calls the reserve hook of each extension"), and its text that the writer reserves on the owner's node | Each giver reserves on its own node when it signs. The writer reserves inside its decision (open question 5). | No wire-reachable method. | Extensions change. Done (C8). |
| Extensions change: the card table grows to 10 types | It grows to ten, with `deal-decline` and `commitment-failure`. Widgets and widget answers are chat messages, not cards. | Two new records. | Extensions change. Done (C8). |
| Extensions EX-21: release of an unknown or already released reservation succeeds | `release` also frees a reservation that is already confirmed, while no settlement half exists for its commitment. | The writer's step 4 confirms its own reservations one by one. When one confirm is refused, the confirmed ones must be freed, or a slot stays taken by a deal that never formed. | Extensions change, EX-21. Done (C8). |
| FW-7: a forwarded quote "verifies as it does today" | It verifies, but shows only visible fields: no scope, no description, no value (open question 11). | Amounts need the other party's grant. | Forwarding change, FW-7. Done (C8). |
| Multilingual change: one `translations` list per record | A `LocalText` per field, with one set of translation languages per record. | Each field can be hidden on its own. One set keeps `bestVersion` and `viewed_lang` working. | Multilingual change. Done (C8). |
| M08C `task.md`: demo "request, quote and agreement"; slice C6 "Barter"; the content of slices C1 to C3 | "enquiry" (open question 8); "mixed exchanges"; the slice cut in [Tasks](#tasks) (open question 12). | | M08C `task.md`. Done (C8). |
| Overview line reference `transaction.rs:192` for `AgreementReceiptPayload` | It is now `AgreementReceiptPayload` in `crates/roym_core/src/transaction.rs`. | The code moved. | Overview. Done (C8): the type is named, with no line number. |
| Integrated spec, step C12: a request always has a description | An enquiry with `as_listed` may leave out `description` (Enquiry table). | The offering already says what is wanted. | Integrated spec. Done (C8). |
| Integrated spec, step C14: the counterparty accepts | On the as-listed path the counterparty's node signs the acceptance half, with no person at the screen, on the person's earlier tap (Agree as listed). | One action for the most common deal (open question 13). | Integrated spec. |

### Rejected options

- **Our own disclosure format.** SD-JWT's is reviewed and used elsewhere. The overview also rules this out.
- **Letting the quote author choose which fields are hidden.** An author could make the price visible, and every receipt the counterparty shows would carry it. The hidden set is fixed in code.
- **Salting only the receipt.** The receipt points at the quote. Showing the quote would show everything. (Also rejected in the overview.)
- **Leaving settlement records as they are.** A fulfilment receipt carries the whole terms today. Showing it would show the price.
- **One digest over all hidden fields.** Then a party could show all or nothing. Reputation needs to show the scope without the price.
- **A remote reserve call from the writer to the other owner.** It needs a new wire-reachable method and a call to a node that may be asleep. Reserving at signing time needs neither.
- **The giver declares its own commitment's value.** Two writers for one quote. The single writer writes, and the other party accepts by signing.
- **A separate barter mode, record or flag.** Every rule would then need two versions. An agreement without money is the same shape with no `currency` commitment.
- **Requiring the two sides' totals to be equal.** It forbids gifts and discounts, and it would force parties to adjust declared values to pass a check. The values would then report less truth, not more.
- **Storing the difference between the two sides in the agreement.** It is computed from signed values, and a stored copy could disagree with them.
- **Checking a quote against the offering's in-return terms.** The quote author owns both and may agree to more. The overview also says acceptance rules are never published in detail, so another node could not check it fully. The check of agree as listed is a different one: it compares a quote with terms the counterparty's own node built from one signed offering version, and only to decide whether it may sign with no person present. A quote that fails it is still valid. It is shown to the person.
- **One shared event log for `transaction` and `obligation`.** Two writers, and the derive step on each sync could not repair it without a call to the other service. See [Where the event log lives](#where-the-event-log-lives).
- **A statement built from a scan of all records at export time, with no log.** Possible, but every later reader (policy hooks, insight extensions) would repeat the scan, and the overview asks for a log.
- **Linking the scheduling extension into `transaction` as a library, so the decision and the seat rows are one write.** It puts slot code back into `transaction`, against EX-17. The ordered steps with recovery give the same safety.
- **Reusing a quote id after `not-formed` or `declined`.** The fence row would need a second state machine for reuse. A new quote id costs the person nothing.
- **A free `commitment_id` chosen by the author.** A visible free id could carry a price.
- **A per-commitment currency.** It breaks "one currency per agreement", and totals would need a conversion rule.

## Open questions

Each has a recommendation. The owner decides. Questions 1 and 3 to 15 are decided. Question 2 belongs to a C0 ADR.

1. **Declared values in a mixed exchange.**
   Owner direction: there is no barter special case. An exchange is any mix of goods, services, EEPs and money. The offering says what its owner accepts in return. Each resource has a value in the unit of account. The totals need not match, and the Hub shows the difference.
   - **a. Who writes the value of what the counterparty gives?** The quote author writes every value, and the counterparty agrees by signing. Each commitment has one value, which both parties report. Rejected: a second, private value per party, because both parties normally agree on the value.
   - **b. Where does the difference appear?** Only on the Hub's screens, computed from the declared values. No record stores it. Rejected: a stored field (it could disagree with the values) and a separate free-text reason (`scope` and the conversation already hold such text).
   - **c. A handover in another form than agreed.** The receiver's settlement record carries an optional hidden `settlement_note`, and the declared value does not change. Rejected: a "value actually received" field (a second value per commitment, with its own signing rules; add it only if participants need exact statements), and changing the agreement after it formed (it undoes the rule that an agreed quote is fixed).
   Owner decision (2026-11-10): agreed, a, b and c as above.

2. **The forward mode default: `signed` or `not-forwardable`.**
   Decided by [ADR-0030](../../../decisions/0030-signed-message-origins.md): the shipped default is `not-forwardable`, and each person can change it in settings.

3. **The extension manifest format, and where installed extensions are recorded.**
   Recommendation: a TOML manifest per extension, in the extension's crate, read at build time. The registry is a fixed list in `roym_core` of the extensions that ship with Roym. There is no runtime record of installed extensions in M8. An offering names its extension by `id` and `version`.
   Reason: M8 runs only extensions that ship with Roym, so a runtime registry would have no writer and nothing to install. A runtime record is added when third-party extensions are allowed.
   Owner decision (2026-11-10): agreed.

4. **Is a 15-minute reservation expiry (EX-20) acceptable when a phone sleeps right after it reserves?**
   Recommendation: yes, keep 15 minutes as the scheduling extension's value.
   Reason: with "each owner reserves when it signs", the common case (List-Search, the writer owns the slot) confirms on the same node at once and never waits for an expiry. The risk exists only when the counterparty owns a reserved resource and the writer does not countersign within 15 minutes. That case ends with a named `reservation-lost` failure, not a silent one. If it proves common, raise the value per extension. Do not tie it to the quote expiry (up to 90 days), which would block a slot for too long.
   Owner decision (2026-11-10): agreed.

5. **Reserve at signing time, or the extensions change's remote reserve call?** (New.)
   Recommendation: reserve at signing time, as this document designs, and update the extensions change's text at its close-out.
   Reason: no new wire-reachable method, and no call to a node that may be asleep. EX-5, EX-6 and EX-20 to EX-22 all still hold.
   Owner decision (2026-11-10): agreed.

6. **Which fields stay visible?** (New.)
   Recommendation: the list in [What is hidden](#what-is-hidden). In particular, keep `extension` visible and hide `listing_id`.
   Reason: a reader of evidence needs the commitment kind and outcome. The extension id ("scheduling") says little, and every node needs it to know who must reserve. The offering says exactly what was bought, which the subject may not want a stranger to see. If reputation later needs a category per commitment, add a visible taxonomy code then.
   Owner decision (2026-11-10): agreed.

7. **A signed `deal-decline` in place of today's local decline.** (New.)
   Recommendation: yes.
   Reason: VX-3 and VX-5 say each side "accepts or rejects". Today the quote author never learns of a decline, and its deal stays open until the quote expires.
   Owner decision (2026-11-10): agreed.

8. **Rename the `request` record to `enquiry`.** (New.)
   Recommendation: yes, in C1, together with the other shape changes.
   Reason: the overview's term is "enquiry". C1 changes the record's shape anyway, so the rename costs nothing extra now and more later.
   Owner decision (2026-11-10): agreed.

9. **May a deal have commitments on one side only?** (New.)
   Recommendation: yes. A quote needs at least one commitment in total, not one per side.
   Reason: today a quote with `amount_minor = 0` is valid (a free service). Requiring a commitment on each side would force a fake zero-value commitment.
   Owner decision (2026-11-10): agreed.

10. **Which commitments does a statement period contain?** (New.)
    Recommendation: a commitment is in the period when it settled in the period. Commitments agreed but not final at the end are listed apart (`open_at_end`). Failed and cancelled ones are not listed as rows.
    Reason: they were not given or received. The settlement time is the `issued_at_secs` of the receiver's settling half, so both parties use the same time (refined in review round 1). Accountants who need the agreement date have `agreed_at_secs` on every row.
    Owner decision (2026-11-10): agreed.
    Refined in review rounds 4 and 5: an `ended-unconfirmed` commitment is not a row either, because it did not settle, and it is not in `open_at_end`, because it is final. The event log still holds it, with failed and cancelled ones.
    Owner decision (2026-11-15): agreed.

11. **Private forwards of a quote with the price shown.** (New.)
    Recommendation: in M08C, a forwarded quote carries no disclosures. The M08G disclosure ADR decides whether a private forward to a contact may show amounts.
    Reason: the overview's rule is that a third party sees amounts only with the other party's grant. A forward is the first place this rule is felt. It is better decided once, in the ADR, than quietly in the forward action.
    Owner decision (2026-11-10): agreed.

12. **How to cut slices C1 to C3.** (New, review round 1.)
    The M08C `task.md` puts the commitment model in C1, disclosure in C2, and the move of slots to the scheduling extension in C3. C1's shapes have hidden fields, but the encoder is in C2. C1 removes the booking track, but the extension that replaces it is in C3.
    Recommendation: C1 ships the commitment model with plain `DealTerms` (no `_sd` yet) and keeps today's slot path inside `transaction`, behind the new shapes, so booking keeps working. C2 adds `_sd`, the encoder, the hidden fields of every record and `deal.present`. C3 moves slots to the scheduling extension and adds `commitment-failure`.
    Reason: each slice ends with a working system and stays a size one review can cover. The cost is that C2 changes C1's canonical bytes once. The product is not released, so only test fixtures change. The other option is to merge C1 and C2 into one larger slice.
    Owner decision (2026-11-10): merge C1 and C2 if the merged slice stays manageable; otherwise keep them apart.
    Applied: keep them apart. C1 alone already carries about 25 acceptance rows (AG-1 to AG-15, AG-22, AG-23, AG-31 to AG-33, AG-35 to AG-37, AG-39, AG-41 to AG-43): every record shape, the state tables, the writer's decision and settlement. C2 adds 8 more (AG-17 to AG-21, AG-34, AG-38, AG-40) and a second hard area, the RFC 9901 encoding and its test vectors. One review should not have to check the state machine and the byte encoding at the same time.
    Check again when the C1 slice plan is written: if C1's plan turns out small (for example, if the settlement records or `deal-decline` move to a later slice), fold C2 into it.

13. **How much ceremony does a common deal need?** (New, 2026-11-20, from a review of the Hub's deal screens.)
    Today every deal needs an enquiry, a quote and an acceptance, even for an item at a fixed price. Writing a quote means filling about fifteen fields. Closing needs a separate step for each commitment.
    Owner direction: the common case must take very little ceremony, and negotiation must still be possible. The quote author stays the only writer of terms. The other side asks for changes in the conversation, and the author answers with a new version. Letting either party write the next version was considered and is not needed.
    Recommendation: agree as listed, with `instant` and `confirm-first` modes chosen per offering (AG-44, AG-45); closing in one action for each side, with closing optional (AG-46); a combined summary of changes across versions (AG-47); quote form defaults with `INR` as the last fallback currency (AG-48).
    Reason: a deal that is easy to record gets recorded, and reputation counts only recorded deals. Each item reuses the records above. None adds a writer or a wire-reachable method.
    Owner decision (2026-11-20): agreed. Agree as listed is built in M08C slice C3c. AG-46 to AG-48 are built in C6.
    Refined in review (PR #372, findings P39 to P54): the node-side driver (AG-50), `terms_from_listing` with build-and-compare, `deal_terms` on the offering, the consent time and the version rules (AG-49), and the limits on instant (AG-45).

14. **Should a record show that an agreement formed as listed?** (New, PR #372 review, P45.)
    Agree as listed and closing in one action make a fake deal cheap for a script. A reader could give such a deal less weight if it can see how the agreement formed.
    Recommendation: yes. The writer's progress snapshot carries a visible field `formed_as: quote | as-listed-instant | as-listed-confirmed`. It carries no hidden value. It is a weak signal: a script can also run confirm first. The real defences stay on the reader's side (the overview's "Known limit: fake identities").
    Reason: one visible field costs little, and M08G can use it or not.
    Owner decision (2026-11-20): agreed. Every snapshot repeats the field, so the latest one alone shows it (AG-51, [Progress snapshot](#progress-snapshot)). Built in C3c.

15. **Should a receiver be able to record "not received" in one action?** (New, PR #372 review, P50.)
    Today a deal that goes wrong is shown by what does not happen: the commitment ends `ended-unconfirmed`. The only signed failure is `reservation-lost`.
    Recommendation: not in M08C. Decide it with M08G, because the value of a signed "not received" claim depends on how reputation reads it. Until then the receiver writes an opinion.
    Reason: a new failure record touches the state tables of every kind, and it is only useful once evidence exists.
    Owner decision (2026-11-20): agreed.

## What the C0 ADRs must decide

This document does not write the two ADRs. They must decide:

**Deal grants** (counterparty access to an extension service):

- What the token is (the extensions change proposes a UCAN-style capability from `crates/ucan`) and who signs it: the person or the node's service key.
- What it names: the agreement id from this document, the counterparty DID, the methods, an expiry.
- When it is issued (when the writer countersigns, or when the agreement forms on each owner's node) and when it ends (when the agreement reaches `closed`, `cancelled` or `not-formed`), and whether the owner can extend it.
- How a call with a grant is admitted on the owner's node, given that every Roym method is local-only today. This is the first wire-reachable path into an extension service.
- Whether a grant can name a conversation with no agreement (the extensions change recommends not in M8).

**Signed message origins and the forward mode:**

- The shipped default mode: `signed` or `not-forwardable` (the forwarding change recommends `not-forwardable`).
- Whether a forwarded Roym record (a quote) follows the message's forward mode, or always travels as itself (FW-7), and what a forward of a quote shows given its hidden fields.
- The size of a `message-origin` with its certificate, and whether the certificate is carried once per conversation.

## Tasks

- [x] Owner review of this draft and the open questions.
- [x] The C0 ADR for signed message origins was written ([ADR-0030](../../../decisions/0030-signed-message-origins.md)); the deal-grants ADR moved out of M08C with C5.
- [x] C1: commitment model with plain `DealTerms`, records, states and transition tables, the writer's decision, the version check, `deal-decline`, per-commitment settlement records. Today's slot path stays inside `transaction` behind the new shapes. Replace today's shapes in place. (Slice cut: open question 12; kept apart from C2.)
- [x] C2: `_sd` and the hidden fields of every record, the disclosure encoder and verifier, `deal.present`; disclosures in the card wrapper and the backup bundle.
- [x] C3 (with the extensions change): move slots to the scheduling extension; the reserve, confirm and release calls at the points above; `commitment-failure`.
- [x] C3c: agree as listed: the driver, `terms_from_listing`, the enquiry's `as_listed`, the listing's `acceptance`, `not_limited`, `instant_cap` and `deal_terms`, `quote.from-listing`, the automatic acceptance, the Hub's "Agree as listed", the owner's confirm and the waiting line, and `formed_as` in the progress snapshot (AG-44, AG-45, AG-49 to AG-51).
- [x] C6: mixed exchanges in the Hub (totals and difference), the event log, `eventlog.*`, `statement.export` with the EEP section, the Hub's statement screen. Closing in one action, the combined summary of changes, the quote form defaults, and "Suggest changes" (AG-46 to AG-48, AG-52).
- [x] Demo story 50 for enquiry, quote and agreement, as the M08C `task.md` asks.

## Deviations

Written when the M08C C1 slice was planned (2026-11-15,
[slice-c1-implementation-plan.md](../../milestones/M08C-deal-core-and-extensions/slice-c1-implementation-plan.md)).
The owner answered that plan's questions Q1 to Q6 on 2026-11-16; the rows
under "Owner decisions while planning C1" record them.

**Criteria finished later.**

- **AG-2, AG-4, AG-6:** M08C builds the kinds `service-in-slot`,
  `goods-or-service` and `currency`. The EEP kinds and their transition
  tables come in M08E (`eep-issue`, `eep-return`) and M08H
  (`eep-transfer`).
- **AG-3:** M08C builds only quotes that answer an enquiry, and the unit
  test that compares both `answers` forms. `quote.set` and the verifier
  refuse `answers.kind = "want"` with `answers-kind-not-supported` until
  M08F, which adds the Want-Bid end-to-end test.
- **AG-8:** C1 proves the snapshot's words. Verifying them inside a
  presentation comes with C2.
- **AG-14, AG-15:** until C3b, the reservation is a seat hold in
  `transaction`'s own `ledger` (rows `hold:<agreement>:<commitment_id>` and
  `seat:<slot>:<n>`), behind the same reserve, confirm and release steps.
  A seat hold has no expiry, so `confirm` never fails before C3b. C3b moves
  both criteria to the scheduling extension.
- **AG-23:** C1 checks the value range. The Hub's totals and difference
  come in C6.
- **AG-33:** C1 proves that a `settlement_note` settles and keeps the
  value. The check that the note is hidden comes in C2, and the statement
  row in C6.
- **AG-36:** C1 proves the cascade in the transition tables. The snapshot
  and the release come in C3b, because no commitment can end `failed`
  before `commitment-failure` exists.

**Facts corrected while planning C1.**

- **Tick.** "Track window" says the writer applies a `tick` on each sync
  "as today". Today the writer ticks only in `booking.get`
  (`crates/roym_transaction/src/app/booking_ops.rs`, `get`). C1 ticks on
  every `transaction.sync` of the conversation, and in `agreement.get` and
  `agreement.progress` on the writer's node.
- **AG-12's test.** The two-node test uses a hand-signed acceptance half
  for the superseded version, delivered as a card, in place of "a test
  hook that skips the method check". No production code path exists only
  for tests.
- **`supersedes` of a payment acknowledgement** stays the envelope's
  `supersedes` field, as today (`payment_ops.rs`, `acknowledge`). The
  sketch in "Settlement records" shows it inside the payload; the rule is
  unchanged.
- **`quote-already-agreed`.** "Reason codes" says only a bug or a restored
  backup can cause it. A `quote.set` that runs at the same time as the
  writer's sync can also sign a new version after an older one was
  countersigned. The fence refuses that version's acceptance, so the
  outcome is the same.

**Owner decisions while planning C1 (2026-11-16).**

- **Slice cut (C1 plan, Q1).** C1 is built as two PRs. C1a gives every
  record its new shape and moves every caller to it; the writer's decision
  runs in its final step order, with no crash recovery yet. C1b adds the
  version checks, the refusal snapshots, the recovery of `deciding` rows,
  the restore rules and the signed `deal-decline`. This refines open
  question 12's cut.
- **AG-39, one original language (Q4).** Every `LocalText` in one record
  has the same `lang`, as well as the same set of translation languages.
  The same check enforces both. So "the original's language", which the
  `viewed_via_mt` rule and the Hub's `bestVersion` use, is one language
  per record.
- **AG-42, the limit of the restore rules (Q5).** "The writer's `seq` after
  a restore" and "The writer's records after a restore" find the writer's
  own cards in the conversation. The conversation history is in the same
  backup set (`conversation.export`), and a 1:1 conversation does not fetch
  old messages again from the peer. So the rules work when `transaction` is
  restored alone, or when the conversation data is newer than the
  `transaction` data. After a full restore from an old backup, the writer
  can sign a second countersigned half or reuse a `seq`. The counterparty's
  node keeps the first countersigned half it filed silently; for snapshots
  with the same `seq` and different bytes it shows `progress-fork` (AG-12).
  AG-42's tests cover the case the rules handle. A deferred-backlog row
  records the full-restore case (C1b).
- **Deal rules and version check (P11).** Only unrefused counterparty halves
  count against the version check (`quote-already-accepted`) and the decline
  rule. A half that the writer refused with `quote-superseded` is not an
  acceptance of that quote id; the deal stays `quoted` and can still be revised
  or declined. Refuse `agreement.accept` on an ended deal (`declined`,
  `expired`, `not-formed`) with `quote-ended`.
- **`booking.start` (Q6).** C1a removes `booking.start` with no stand-in.
  From C1a until the scheduling steps of C3a and C3b, nobody can mark work
  as started. A commitment settles from `promised` directly, so no rule
  depends on it. A deferred-backlog row (target C3b) records the gap.
- **The slot in C1 (Q3).** C1a adds a commitment's `extension` and
  `details` in their final shape, with one case checked in code:
  extension `scheduling` version 1, schema `scheduling/slot@1`, data
  `{ listing_id, slot_id }`. Any other extension is refused with
  `commitment-kind-not-supported` until C3a. The roym-extensions change
  doc records the EX-1 and EX-3 part.

**Rules added in the C1a code review (2026-11-16 to 2026-11-17,
[slice-c1-review.md](../../milestones/M08C-deal-core-and-extensions/slice-c1-review.md)).**
The plan did not state these rules. The code follows them now.

- **A final decision only resends cards.** When `decision:<quote_id>` is
  `agreed` or `not-formed`, a repeat sync sends again only the stored
  countersign and snapshot cards that have no message id. It does not write
  the agreement row. So a cancel made after the decision stays.
- **A moved agreement is kept.** When the writer marks the decision
  `agreed` and the stored agreement row already has a `seq` above 1 (a
  cancel ran while the decision was still `deciding`), the writer keeps
  that row's state, `seq` and commitments. It fills only `quote_author` and
  `agreed_at_secs` when they are empty, and then writes the decision row.
- **The import checks every ledger row.** `transaction.import` refuses a
  `ledger` row of an unknown kind. It checks `hold:`, `decision:`,
  `payreq:`, `ack:` and `fulfil:` rows against a quote in the same backup
  and its commitments. For `ack:` and `fulfil:` it also checks that the
  issuer matches the commitment's giver and the half's role.

**Rules and differences in C1b (2026-11-17 to 2026-11-18).**

- **Enquiry decline sets counterparty_did.** When the enquirer's node files an
  incoming decline card for an enquiry with an empty `counterparty_did`, it
  stores the first non-issuer signer of the card as the enquiry's
  `counterparty_did`.
- **`deal.decline` takes `lang`.** `deal.decline` accepts an optional `lang`
  parameter to set the language tag of the decline note, defaulting to the
  current Hub language.
- **`repeat` is set on every card type.** When filing an incoming card whose
  record id matches an already filed card, `row.repeat` is set to `true` for
  every card type, not only receipts.
- **DecisionState enum in decide.rs.** Replaces plain string comparisons
  ("agreed", "not-formed", "deciding", refusal reasons) in `decide.rs`.
- **Crash point and write order in recover.rs.** `recover.rs` follows C1a's
  write order (agreement row written before decision row) and adds a crash
  point between them. Every crash-point test verifies the injected error was
  returned before asserting recovery on next sync.
- **Superseded version does not end active deal.** An older quote version
  refused with `quote-superseded` marks that version not formed, but does
  not mark the active quote id as ended, allowing newer versions to be
  revised or accepted.
- **Delivery synchronization in multi-node tests.** In multi-node test
  flows (`wait_and_verify_winner_scheduled`), the recipient waits with
  `wait_until` while polling `transaction.sync` until `agreement.get`'s
  state reaches `agreed`, ensuring both the countersigned receipt card
  and the agreement-progress snapshot 1 card have arrived across the network.

**Written when the M08C C2 slice was planned (2026-11-18,
[slice-c2-implementation-plan.md](../../milestones/M08C-deal-core-and-extensions/slice-c2-implementation-plan.md)).**
The owner accepted the plan's recommendation for each of its questions, Q1
to Q8, on 2026-11-18. The rows that come from those answers are marked
with the question.

- **The 96 KiB limit against the card body (checked).** "Where disclosures
  travel" asks C2's plan to check 96 KiB against a real envelope. Worst
  case on the M08C shapes (16 commitments with the longest visible fields,
  a delegation certificate, disclosures of exactly 96 KiB): the card body
  is 113,583 bytes of the 163,840-byte `MAX_CARD_BODY_BYTES`. A test that
  signs a real envelope pins it.
- **The card body is not the only limit (plan review P1).** A
  conversation message writes its body as a JSON number array, then
  encrypts and base64-encodes it: about ×4.5 in a measured sample. A
  message deposited at an offline receiver's mailbox may be at most
  64 KiB sealed, so a card reaches a mailbox only when its body is about
  13 KiB or less. A larger card stays in the sender's outbox and is
  delivered directly once both nodes are online. Measured in C2a:
  `MAILBOX_CARD_BODY_BYTES` is set to 13 KiB (13,312 bytes). A typical
  two-commitment quote card body is 4,960 bytes (~5 KiB) and easily fits
  a mailbox (`mailbox_fits: true`). A card body of 13 KiB deposits
  successfully; one 2 KiB larger (15 KiB) fails deposit, waits in the
  outbox as `pending`, and delivers directly once the peer reconnects.
- **The 96 KiB limit stays (Q8).** The mailbox is a delivery shortcut,
  not a limit on what a quote may be. A quote whose card is too large for
  a mailbox reaches an offline peer only when both nodes are online, and
  the Hub's quote form says so under the size line. A backlog row asks
  `conversation` for a compact message body encoding.
- **`quote.measure` (Q4).** A new local-only method that the method table
  does not list. It runs the same preparation and encoding as `quote.set`
  and answers the disclosure size, the limits, an upper bound of the card
  body and whether that body fits a mailbox. The Hub's size line uses it.
- **Salts come from a new host function (Q2).** `syneroym:signing` gains
  `fresh-salts(count)`, served by the node's record signer from the
  system's secure random source. Tests and the parity harnesses seed it,
  so both builds make the same salts. This does not change "16 bytes from
  the host's secure random source"; it names the host interface.
- **Rules that read a hidden field run where the plain terms are held
  (Q5).** ML-18's `viewed_via_mt` rule and AG-39's one-language rule run
  in full on the parties' own nodes (accept, filing, import, `quote.set`).
  A third party's verifier runs each only over the fields that are shown,
  and reports the rest as not checked.
- **The decline note stays visible (Q7).** "Hidden always: the free text"
  does not cover `deal-decline`: the field tables hide nothing there, a
  decline is never part of a presentation, and its only reader is the
  other party.
- **The 96 KiB limit binds before the 8 KiB one.** Texts at their maximum
  in five languages give about 218 KiB of disclosures, so `quote-too-large`
  can come from long texts, not only from large `details`.
- **Every hidden field is disclosed, also when unused.** "Every
  commitment has all ten hidden fields" also holds for the terms (5) and
  each settlement record (1, 3, 1): an unused field is disclosed with the
  value `null`.
- **Cards that must not carry disclosures.** A receipt, snapshot, enquiry
  or decline card that carries disclosures is refused when filed.
- **Size limits on both sides.** The filing node also refuses a received
  record whose disclosures break the 96 KiB or 8 KiB limit. It also
  refuses a list longer than the record's number of hidden fields before
  it decodes any disclosure.
- **A stored set of disclosures is never replaced.** A repeat with the
  same set, or with none, is filed as a repeat. A repeat whose set fails
  the strict reveal is refused. The stored set is never replaced. Only
  one set can pass the strict reveal for a record, because each digest is
  the SHA-256 of exactly one disclosure and no disclosure may be left
  over.
- **The backup import rebuilds plain values.** The import checks each
  disclosures row against its record, and builds the agreement's plain
  terms and each card's shown data from the signed records and the
  disclosures, not from the bundle's own copy.
- **AG-8.** The presentation part that C1 left comes in C2's second part
  (C2b).
- **Presentation verifier check order.** Agreement match across all records
  (`MultipleDeals`) is checked before comparing receipt halves
  (`HalvesDisagree`), so records from different deals are refused with
  `multiple-deals` rather than `halves-disagree` or `terms-mismatch`.
- **Presentation show paths.** `deal.present` accepts `show` paths for fields
  that are hidden by default; requesting a path that is not hidden by default
  or unincluded returns `-32602`.
- **Payment and fulfilment verify accept disclosures.** `payment.verify` and
  `fulfilment.verify` accept an optional `disclosures` parameter (D-C2-9) to
  reveal hidden settlement fields.
- **Payment verify response format.** `payment.verify` answers `{kind, verdict,
  shown, hidden, disclosure_refused}` (as `PaymentVerdict`) rather than a
  flattened `DisclosedVerdict`.
- **Deal present accepts record_id only.** `deal.present` takes `record_id`
  (a quote version's content hash) only, rather than a deal id, agreement
  id, or quote id.
- **Snapshot writer check accepts quote or receipt issuer (AG-38).** `check_writer_binding`
  returns `Checked` when the snapshot's envelope issuer equals either the
  `signer_did` or the envelope `issuer` of the author half or quote record.
  Because agreement progress snapshots on the writer node are signed with the
  host's service key, the snapshot's issuer matches the deal signer's service
  key (`issuer` or `signer_did`) rather than the author's person key.

**Rules and differences in C3a1 (2026-11-20).**

- **Open question 3: the manifest is JSON in `roym_core` (owner decision, 2026-11-20).** The recommendation was a TOML manifest in each extension's crate, read at build time. The manifests are JSON files in `crates/roym_core/extensions/`, read with `include_str!` and `serde_json`. The Hub imports the same files. `roym_core` cannot depend on an extension crate, one-shot has no crate, and `toml` is not linked into the Roym components. The registry is still a fixed list in `roym_core`, and a listing still names its extension by `id` and `version`. The manifest keys are in [roym-extensions](../roym-extensions/change.md).


**Rules and differences in C3b1 (2026-11-21).**

- **AG-14 and AG-15 now run through the scheduling extension.** The reserve, confirm and release steps of the writer, and the counterparty's reserve before it signs, call the reserve hooks of the commitment's extension. They no longer write seat rows in `transaction`'s ledger. This closes the C1 note on AG-14 and AG-15 above. The step order and the refusal reasons (`slot-taken`, `slot-unavailable`, `reserve-failed`) are unchanged.
- **`transaction.import` takes the seats of restored agreements again.** The agreements and the seats are now in two bundles. After it writes its rows, the import reserves again each open commitment that this node gives, and confirms it when the agreement holds the writer's countersigned half. A refusal or an error is listed in the import's `reservations_failed` and does not fail the import. Export `transaction` first and `scheduling` second. Import `scheduling` first.
- **A late countersigned half after the counterparty's expiry release.** `confirm` never takes a seat, so such a confirm will always be refused with `reservation-lost`. The text of "One way out of an end state" says the counterparty "confirms as usual". The counterparty's confirm and the text of "One way out of an end state" are corrected in the next part of the slice (see the C3b2 notes below).
- **The `released:<agreement>` ledger row.** The counterparty's release at the quote's expiry runs in `agreement.get` and in the sync tick, on every call after the expiry. After every release worked, a local row `released:<agreement>` stops the later calls. An import accepts the row for an agreement it holds. The transaction backup version is 7.

**Rules and differences in C3b2 (2026-11-21).**

- **AG-16: the test is in three parts, not one two-node test with a clock (owner decision, 2026-11-21).** A substrate node reads the wall clock and no test can move it by 15 minutes. The scheduling service's tests run the lapse with a set clock. A `transaction` service test runs a refused confirm to the signed failure and sends it. A two-node test (`roym_reservation_e2e.rs`) sends a failure that the test signs with the counterparty's person key, from the counterparty's node to the writer's node. The writer's snapshot, the cancel of the other commitments, and the giver's release are real across two nodes, and the freed seat is booked again. The writer's release of its own ended commitment is proved in a service test (`each_giver_releases_the_reservations_of_ended_commitments`), because the two-node deal gives the writer no reserved resource. Backlog row: "A reservation's expiry cannot be tested across two nodes".
- **`CommitmentFailurePayload` has a `conversation` field.** Every other deal record carries it, and `transaction.sync` files a card by its conversation. The sketch under "Commitment failure" now shows it.
- **Every refused confirm that is not `reservation-unknown` is signed as `reservation-lost`.** The record has one reason. A `reservation-unknown` answer means the extension holds no reservation for the key, which a restore of `transaction` before `scheduling` also causes. So the node takes the reservation again, as the import does, and confirms that. Only a refused new reserve or confirm is signed as `reservation-lost`. Backlog row: "A commitment failure has one reason".
- **A late countersigned half after the counterparty's expiry release ends in `reservation-lost`.** The text of "One way out of an end state" said the counterparty "confirms as usual". It is corrected: a confirm never takes a seat, so after a release it is refused also when the seat is free, and the commitment ends `failed`.
- **A failure that cannot be signed is reported, not dropped.** `NotEnrolled`, an expired or a stale certificate leave no row and no card. `transaction.sync` answers `unsent_failures`, and the next sync tries again. A failure that is signed but not sent keeps its row, and the next sync sends the same record.
- **The writer files a failure only while the agreement is `agreed`.** A repeat of a filed card (a resend, for example) is found by its `failure:` row and is also filed after the agreement has closed. A second record for the same commitment is refused. The `failure:` row is created before the snapshot, so a stop in between leaves a row that the next filing finds, and the transition runs again if the snapshot does not show the commitment `failed`. A card whose transition is refused leaves no row.
- **AG-36 is built: the snapshot and the release.** The cascade is in the same snapshot as the `failed` commitment, and the agreement is `closed` when every commitment is final. Each giver releases the reservations of its `failed` and `cancelled` commitments. This closes the C1 note on AG-36 above. Proved by `tests/commitment_failure_writer.rs` and `roym_reservation_e2e`.
- **`release_ended` reads the agreement row as well as the snapshot.** The sync pass that retries a release has only the row. A commitment whose snapshot entry lists a settlement half is never released.
- **A failed release is repeated for ended commitments only.** A reservation left by a refused accept is never confirmed, and no agreement row exists for it, so no retry reaches it. It lapses when another booking needs its seat (EX-20).
- **Release of an ended commitment is retried.** The plan asks that every release site calls `release_ended` or the hook client. A release error is not logged, because no Roym service can log. So a release at a snapshot (`failed`, `cancelled`, `not-formed`) writes a `released:<agreement>:<commitment>` row when it works, and the next `transaction.sync` of both nodes releases again whatever the snapshot shows ended and has no such row. The earlier note, "the other release sites drop the error", no longer holds for these sites. An import accepts these rows, the `confirmed:` rows and the `failure:` rows only when they name a held agreement and commitment, and a `failure:` row only when its record verifies and its issuer is the giver of that commitment.
- **`transaction.sync` answers `unsent_failures`.** It is an added field. The confirm pass never fails the sync: a storage error stops only the commitment it happened on, and the next sync tries it again.

**Written when the M08C C3c slice was planned (2026-11-23, [slice-c3c-implementation-plan.md](../../milestones/M08C-deal-core-and-extensions/slice-c3c-implementation-plan.md)).**
The owner answered that plan's questions Q1 to Q8 on 2026-11-23; the rows below record them and the deviations found during planning and review.

- **The driver is the wake (Q2, Q3).** A node-local wake declared in the manifest and run by the hosting substrate on events and interval, documented in ADR-0031.
- **`as_listed.slot` with its window, not `slot_id` alone (D-C3c-5).** The counterparty must build `c1.window` from the slot's earliest/latest times, and the person must see the time before tapping.
- **`terms_from_listing` takes the verified `ListingPayload` (D-C3c-6).** There is no `ListingEnvelope` type.
- **`NotComplete::Invalid` mapping error variant (D-C3c-6).** Returns `DealError` code if a mapping bug causes `DealTerms::validate` to fail.
- **Decline with hook code for removed slot (Q8).** When the prepare hook refuses on the owner's node (`no-such-slot` or `slot-not-in-listing`), the owner's node declines the enquiry with that code (P16).
- **Decline note visible with no salt (D-C3c-9).** `deal-decline` fields are visible, and `code` is an optional visible field.
- **`formed_as` in progress snapshot (D-C3c-10).** Visible `formed_as: quote | as-listed-instant | as-listed-confirmed` in every `AgreementProgressPayload`.
- **`deal.as-listed-status` (D-C3c-13).** New local-only method for the owner's Hub to inspect waiting enquiries and instant cap status.
- **"Open" for instant limits counts in-flight quotes (P12).** In addition to open formed agreements, `in_flight_instant(listing)` counts answered quotes whose quote has no `decision:` fence yet and has not ended (not expired, not declined, not `not-formed`; P19), bounding instant agreements to `instant_cap` and one per counterparty. The remaining race between two syncs at the exact same instant passing the cap by at most one is accepted (Q6).
- **Slot offerings show "Ask" alone on the Hub (Q4).** Records and services support slots, but cross-node slot query is deferred (target TBD; M08D left it out, and its offering page also shows "Ask" alone on a slot offering).
- **C3c1 driver stop rule time measurement.** 8 conversations on a node with 200 agreements: 69.8 ms (limit < 2.0 s).
- **WIT typed `wake-spec` and SDK mapper (C3c1).** Added `wake-spec` record and optional `wake` field to `service-config` in `control-plane.wit`, with mapping in `crates/sdk/src/mapper.rs` (`map_wake`), bridging `app_orchestration::WakeSpec` and `commit.rs` deploy facts.
- **Substrate-side deploy validation of wake (C3c1).** Substrate validates `WakeSpec::validate` against the service's declared interfaces during deploy validation, ensuring invalid wake targets are rejected even for remote submissions.
- **Linked Roym wake deploy facts service type (C3c1, R6).** Linked Roym service wake registration in the native build uses service type `nativehost`, matching substrate orchestrator expectations and ensuring `restart` rejects it cleanly with "native-host service has no restart path" rather than unrecognized service type errors.
- **A known non-scheduling extension gets its `details` block (C3c2).** `DealTerms::validate` refuses any commitment that names a known extension with no `details`, so `terms_from_listing` fills the first schema of the extension's manifest with empty data (the `one-shot` case). The mapping table says only the scheduling extension gets a block; a listing that names another known extension otherwise builds a quote that `quote.set` refuses.
- **`NotComplete::ExtensionUnknown` (C3c2).** `as_listed_ready` refuses a listing whose extension this build does not know, so a directory never offers an action that cannot succeed. The plan's refusal list did not name this case.
- **The presentation header carries `formed_as` (C3c2).** `DealHeader` gets an optional `formed_as`, so a presentation with only the latest snapshot can show how its deal formed. The plan named only the agreement views.
- **Parity scenarios are numbered 256 to 259 (C3c2).** Scenario 252 is C3c1's own driver scenario, and earlier slices use 253 for their own cases. C3c2 builds 253 (the driver's answer), 254 (`quote.from-listing`), 256 (`enquiry.set`'s `as-listed-not-complete`), 257 (the listing fields), 258 (the listing refusals) and 259 (`deal.as-listed-status`). Scenario 255 (the automatic acceptance) does need a second node. The two-node `roym_as_listed_e2e.rs`, parity 255, the substrate native `listing.get` test and the Playwright cases beyond story 50 are not built. Story 50 shows the visible path: a directory hit is tapped as listed and both Hubs show the agreement. The rest is one row in [deferred-backlog.md](../../deferred-backlog.md), section 12.
- **The tap's thread lines and the listing form's translation rows are not built (C3c2).** `enquiry.get`, `enquiry.list` and `transaction.thread` do not carry the counterparty's local as-listed state, so the thread shows no later line. The form sends the three texts in the listing's own language only, so a translated listing is refused with `deal-terms-languages`. Both are in the deferred backlog.
- **The `answer:` row keeps the quote sequence (C3c2).** The plan's row held the state, the quote id and `formed_as`. A retry after a crash must sign the same quote, and the id is derived from the sequence, so the row also stores it. The `answering` state is resumed with the stored id, sequence and `formed_as`, and no second term evaluation.
- **Two Hub reasons are added (C3c2).** `answer-in-progress` says another answer holds the fence, instead of the wrong `confirm-first`. `accept-failed` is the stable code for a refusal with no code, so the row never stores an English message. The cap sentence now names the limit (`{ $cap }`).
- **The listing form refuses `instant` with no deal texts (C3c2).** Such an offering could never be agreed as listed. The form answers the same "fill the three texts or leave all empty" message. The Hub also shows each tap text in the language it shows, and signs only that language and whether it was a machine translation.

**Rules and differences in C6a (2026-11-26).**

- **Saved deal terms in `transaction` backup bundle (Q4 a).** Saved deal terms are stored in a `transaction` collection (`deal_defaults`) and exported in the backup bundle section `deal_defaults`, rather than a separate preferences file or service.
- **Event log is not in backup bundle; restored node rebuilds it (Q5 a).** The backup bundle does not carry `event_log` rows; on restore, `rebuild_at` re-derives event log entries from stored snapshots and receipts. As a result, `recorded_at_secs` on a restored node reflects the import time for every row.
- **`counterparty_name` looked up by Hub (Q6 a).** The `transaction` service never stores or resolves `counterparty_name`; the Hub looks up the display name from `contacts` when presenting statement rows.
- **Marker and derive holdback (D-C6-3).** `derive_agreement` skips re-deriving an agreement when its marker in `event_log_state` is complete; missing facts (such as unheld receipts or disclosures) defer entry creation with `complete: false`. On the counterparty node, settled entries wait for the author's snapshot and the countersigned half so `agreement-formed` is derived before or alongside settled entries.
- **Event times of non-settle events may differ; `open_at_end` uses formed and settled (D-C6-4).** Times of failure, cancel, and unconfirmed events come from the lowest-sequence snapshot held and may differ between nodes if snapshots were dropped. `statement.export`'s `open_at_end` uses only `agreement-formed` and `commitment-settled` entries (excluding commitments with any held final entry) so both parties agree on open commitments.
- **`agreement.close` signature and idempotency (D-C6-6).** `agreement.close` accepts `as` ("giver" | "receiver") and an array of commitment IDs. It validates all IDs before signing (`bad-commitment-list`, `no-such-commitment`, `not-your-side`, `agreement-not-open`). When all listed commitments are already settled or final, a repeated call as receiver returns empty `records: []` and lists all commitment IDs in `skipped` with reason `"final"`; repeated claim as giver returns stored claim records.
- **`statement.export` rules and guards (D-C6-7).** The `eeps` section always returns `not-available` in M08C (pending `obligation` service in M08E). `from_secs >= to_secs` refuses `bad-period`. Minor sums above 2^53 - 1 refuse `statement-total-overflow` for JavaScript integer safety. `statement.export` runs the derive step before query.
- **Methods `deal.defaults-get` and `deal.defaults-set`.** Added to `transaction` to retrieve and update saved deal terms; not originally in the change document's method table.
- **CLI `--close-as` on `roym transaction agreement close`.** The CLI uses `--close-as` (with `--as-role` alias) instead of `--as` because `--as` is a global flag on `roymctl` (`run_as`), while the RPC parameter remains `"as": "giver" | "receiver"`.

**Rules and differences in C6b (2026-11-27).**

- **Version comparison written in the Hub (D-C6-11).** AG-47 stated commitments "are matched by their disclosed description, as the version comparison does today", but no version comparison existed in the Hub. C6b implemented pure `versionSummary` matching commitments by giver, resource kind, and description text; unmatched commitments are added/removed, and differences in value, window, location, payee, tax or fees are changed.
- **Counterparty name in statement export (Q6 (a)).** The statement export from the node includes `counterparty_did`, and the Hub resolves `counterparty_name` via `contacts.list` before display and export.
- **Hub terminology (D-C6-15).** In the Hub UI, user-facing texts present quote and accept as "offer" and "agree", while records, wire protocols, and developer APIs retain "quote".
- **Quote form listing and default fill.** When opened from an enquiry with a `listing_id`, `openQuoteForm` asynchronously fetches and verifies the listing via `listing.get` / `listing.verify`, fetches saved deal defaults via `deal.defaults-get`, and sets payee fallback to the signed-in user's DID (`myDid`). Fields are pre-filled only while empty, so user typing is preserved.
- **Playwright component test isolation.** Playwright deal specs D1 to D5 test the Hub UI components in isolation with mocked RPC routes (`page.route`) and pre-built state objects to ensure deterministic, fast UI validation without requiring multiple background substrate nodes. Full multi-node WebRTC integration and real-node agreement lifecycle are verified end-to-end in demo story 50 (`crates/substrate/tests/e2e/demo/50-roym-deal.spec.ts`).
- **Hub test hooks.** A `window.RoymDeals` object is exposed on `window` in `main.ts` alongside `RoymRegistry` and `RoymMessages` to allow E2E and component test suites to mount the agreement panel and quote form in isolated test harnesses.
- **Story 50 mixed exchange values and steps.** Story 50 Case 3 uses mixed values of ₹600 (lesson), ₹400 (wheat), and ₹100 (money) so the live difference line ("You receive ₹100 more") is proven end-to-end. Alice confirms receipt of the lesson in the agreement panel, Bob closes his receiver side with "I received everything", both nodes assert agreement closed with 3 settled commitments, and Alice downloads and verifies the statement CSV and JSON files.
- **Closing list confirmation message.** The closing list (`close_list.ts`) renders the interactive commitment checklist and "Sign selected" action directly within the agreement panel without a separate intermediate modal prompt.

**Written when the M08C C8 slice closed out (2026-11-28).**

- **AG-9: a cancel by anyone but the quote author is refused with `quote-author-only`.** The row says every other cancel gets `commitment-moved`. That code belongs to the quote author's cancel after a commitment moved (`crates/roym_transaction/src/app/progress_ops.rs`, `cancel_at`). A cancel from the counterparty's node stops at `quote-author-only`. The test is `cancel_by_the_counterparty_is_refused` in `crates/roym_transaction/src/app/tests/cancel.rs`.
- **AG-35: after an accepted deal ends, `quote.set` is refused with `quote-already-accepted`.** The row says `quote-ended`. `quote.set` checks a filed, unrefused counterparty half first (`decline_ops::has_unrefused_counterparty_half`) and the deal end second (`app::is_deal_ended`). A deal that reached `cancelled` or `closed`, and a `not-formed` deal with a deal-level reason that writes no refused row (`slot-taken`, an extension reason), has such a half, so a new version is refused with `quote-already-accepted`. A `not-formed` deal whose half the writer refused (`quote-expired`, `quote-superseded`, `quote-already-agreed`) writes a `refused:` row, so the end check answers `quote-ended`. The new version is refused either way; the code names the stronger fact first. The test is `revision_after_a_deal_end_is_refused_with_its_real_code` in `crates/roym_transaction/src/app/tests/refuse/version.rs`.

**Different from the C8 plan.**

- **`two_quote_ids_for_one_enquiry_both_form` lives in `crates/roym_transaction/src/app/tests/decide.rs`, not `refuse/version.rs`.** The writer's countersign helpers are in `decide.rs`, and the test drives two real countersigns. A copy in `version.rs` would need a second copy of those helpers.
- **`revision_after_a_deal_end_is_refused_with_its_real_code` drives `cancelled`, `slot-taken` and `quote-expired` through the real code, and seeds only `closed`.** The criterion is what `quote.set` answers after an end, and that answer depends on the rows the end writes. A seeded row leaves out the writer's `refused:` row, which is exactly what makes `quote-expired` answer `quote-ended`. So the test agrees a deal, cancels it, or runs the writer's decision with and without a lost seat, then asks `quote.set`. Only `closed` stays seeded, because driving it runs two settlement paths that `settle.rs` already covers.
- **C8 changes `auto_accept` for a tap with no held enquiry.** When the held enquiry envelope is missing or does not verify, the counterparty's node shows the quote as `not-complete` and never signs it. Before, it looked up a decline under the enquiry record id, a key no decline store uses, and could sign with no person at the screen. The fix also moves `held_enquiry` to `crates/roym_transaction/src/app/as_listed_ops.rs`, used by `status.rs` and `accept.rs`. The test is `a_tap_with_no_enquiry_envelope_is_shown` in `crates/roym_transaction/src/app/tests/as_listed_accept.rs`.

**The intent rename (M08D D1a, 2026-11-30).**

- **`as_listed` keeps its name.** The record's id field is `intent_id` (was `listing_id`), and `quote.from-listing` is now `quote.from-offering`. Nothing moves between records: `acceptance`, `not_limited`, `instant_cap` and `deal_terms` stay on the record in place. The act "agree as listed", its methods and the Hub's words keep the name.

**Written while building D1b (2026-12-01).**

- **`Answers::Want` holds `record_id`.** It is `{ intent_id, record_id }` instead of `{ intent_id, version }`, because an intent has no version counter; its versions are envelopes with their own record ids, as `AsListed.record_id` already uses. **M08F F2 (2026-12-19):** `quote.set` now reads the `want` variant and no longer refuses it with `answers-kind-not-supported`; a bid answers a want with this shape.

**Written when the M08D D3a plan was written (2026-12-02, [slice-d3a-implementation-plan.md](../../milestones/M08D-intents-and-shop/slice-d3a-implementation-plan.md)).** A row that depends on an owner answer names the plan's question; the owner had not answered when it was written.

- **AG-44: `AsListed.variant` names the chosen variant.** It is no longer refused. With a variant, the mapping takes both declared values and the counterparty's description from the variant's `amount_minor`, and the scope is the offering title joined with the variant's label in each language (the intents doc's IN-11 rows). An offering without variants builds the same terms as before, and the golden terms file does not change. `transaction` stores the chosen variant in its as-listed row, and the owner's answer, the owner's status read and the automatic acceptance build with it.
- **AG-44: the Hub's "Agree as listed" panel says "Ask" on an offering with variants until D5 (D3a plan Q5 (a)).** It sends no tap, as for a slot offering. A variant tap is possible through `enquiry.set` and `roymctl roym transaction enquiry --as-listed <file> --variant <id>`. D5 adds the choice of a variant in the Hub.
- **AG-45: no change for variants.** `not_limited` and `instant_cap` stay one value for the whole offering.

The owner's answers to the D3a plan's questions (recorded 2026-12-02): Q1 (a), Q2 (a), Q3 (a), Q4 (a), Q5 (a), Q6 (a), each the plan's recommendation. The rows above that name a question hold as written.

**Written while building M08D D5 (2026-12-06).**

- **AG-44: the variant tap has a Hub screen.** The offering page and each browse result now choose a kind, show the offering title and the chosen label as two scope lines, and send `as_listed.variant`. Story 70 agrees on size M at 1,200. The row above that said the Hub says "Ask" on a variant offering until D5 no longer holds.

**Written while building M08E E4a (redemption inside an agreement).**

- **Who reserves: the receiver owns an `eep-return` hold.** [Who reserves](#who-reserves) says a receiver-owned reservation is not in v1. For an `eep-return` the receiver (the EEP issuer) owns the claim. The commitment kind fixes the owner, so no `reserved_by` field is added.
- **Commitment failure: an `eep-return` failure is signed by its receiver.** The record's signer must be the commitment's hold owner, so an `eep-return` failure is signed by its receiver with reason `eep-claimed`. Every other failure keeps the giver and `reservation-lost`. The writer and the backup import check the signer and the reason by kind.
- **`agreement.cancel` also refuses `eep-return-to-counterparty`.** It refuses when the counterparty receives an `eep-return` and gives no commitment other than `eep-return` commitments. A two-way set-off is included. When the counterparty gives another kind, the cancel is allowed while every commitment is `promised`, and the claim is released.
- **The hold calls carry the deal's terms and parties.** `Reservations::reserve`, `.confirm` and `.release` take a small `HoldDeal` value instead of the agreement id, because `agreement.accept` may not have stored the row yet. A release also carries `ReleaseWhy` (`deal-ended` or `commitment-cancelled`), which the seat path ignores.
- **The signing gates run before the holds in `agreement.accept`.** `can-issue` and `held-check` run before the counterparty's holds, so a refused gate never leaves a seat or a claim behind. `quote.set` uses the same order.

**Written while building M08E E4c (limits, totals, event log and statement).**

- **`statement.export` never answers `not-available` in the Roym app.** `transaction` depends on `obligation` and calls `obligation.statement-part` during `statement.export`. A failed or refused sibling call answers `unavailable` with the error text as `reason`.
- **`EepPosition.eep_id` is a string, and `EepSection.events` is typed.** `EepPosition.eep_id` holds `"eep_…"` (`String`, not `u32`), and `events` holds typed `EepEvent` items.

**Written when M08E closed out (2026-12-15).**

- **`Answers` has three variants** (`enquiry`, `want`, `demand`), and `want` carries `record_id: string` (built in `deal.rs`; M08F's Want-Bid end-to-end flow writes it, proved by `roym_want_bid_e2e.rs` and `dual_build_parity/want_bid.rs`).
- **The fixed card table now has eleven entries** after adding `eep` (`CARD_TYPES` in `crates/roym_core/src/card.rs`).
- **Reason codes link the sixteen EEP codes** (plus `offering-withdrawn` on a demand decline) defined in [roym-obligations](../roym-obligations/change.md).
- **AG-24 and AG-25 use `active` offerings** (`intent.status = active`), matching `obligation.can-issue` (OB-12 and OB-13), rather than `published`.

**Written while building M08F F2 (2026-12-19).**

- **`quote.set` takes `want: { envelope }` (AG deviation 11).** The bidder's node verifies the want, requires an active want before `closes_at_secs`, refuses its own want (`own-want`), opens the conversation with the wanter before signing, and signs `answers: { kind: "want", intent_id, record_id }`. The optional `terms.home_exchange` is copied for a want bid (or filled from input) and must be a `did:key` (`home-exchange-invalid`). A revision that changes answer kind or request is refused on both the sender and the receiver; for a want the same `intent_id` is kept, and a newer want record is allowed. The as-listed check allows `home_exchange` absent or equal to `found_at`.
- **`home_exchange` and `found_at` (AG deviation 12).** `EnquiryPayload` gains optional `found_at`, checked as a `did:key`. A quote answering an enquiry fills `home_exchange` from `found_at` only when the quote author's node has a non-withdrawn row in `exchange.published-to` for that exchange; an input `home_exchange` is refused with `home-exchange-set-by-node`, and a `published-to` read error warns without setting it. Every exchange address here is the exchange routing id from `exchange.info.address`. A want bid's `home_exchange` is the source exchange's routing id; the wanter's `transaction.bids` adds the notice `home-exchange-not-published` instead of refusing a missing or unpublished value.
- **The as-listed check and `DECLINE_CODES` (AG deviations 13 and 14).** The as-listed automatic acceptance passes when `home_exchange` is absent or equal to the enquiry's `found_at` and fails for any other value. `DECLINE_CODES` gains `want-closed` and `want-unknown`.

**Written while building M08G G1a (record checks for evidence).**

- **`DealTerms` has a visible `category`.** The node sets it from the offering or want of the deal, so two builds of one as-listed quote are still equal.
- **A presentation carries `commitment-failure` and `step`**, and its view has `snapshot`, `failures` and `steps`. A snapshot that lists one commitment twice is refused.
- **A quote for an enquiry takes `intent_id` from the enquiry** when the input has none and the author's own catalog holds that offering. So the quote can also get a `home_exchange` and a category. A slot of another offering then needs that offering's id in `terms.intent_id`, else `slot-not-in-offering`.

**How the open questions that waited for M08G ended (2027-01-01).** The decisions are in the [reputation change](../roym-reputation/change.md).

- **Open question 6:** a deal has one visible category for the whole deal, not one for each commitment.
- **Open question 11:** there is no grant in v1. Evidence, opinions and forwards to a third person carry no disclosures, so a private forward does not show the price ([ADR-0032](../../../decisions/0032-disclosure-of-deal-evidence.md), decision 4).
- **Open question 14:** the reader's view shows `formed_as` for each deal, and labels `as-listed-instant` as a weak signal (RP-31).
- **Open question 15:** "not received" is a field of the evidence record, not a new failure record (D-RP-7). It changes no deal state.

**Written while building H1 part 2 (2027-01-02).**

- **`after` is a gate for `eep-transfer`.** The visible `after` list waits for named commitments to settle before A endorses, and a commitment is cancelled when all transfers it names ended without `reissued`. The `eep-transfer` track ends at the agreement time plus 37 days (empty `after`) or the latest named end plus 37 days; a commitment whose chain reaches a transfer waits seven days past its latest named end.
- **New state table rows and reasons.** `eep-transfer` moves `promised -> endorsed -> reissued` (final) or `refused` (final), and can end `cancelled` with `awaited-not-settled` or `transfer-not-done`, or `ended-unconfirmed` with `not-endorsed` or `no-answer-seen`. `transfers-ended` cancels another party's payment with `transfer-not-done`; `awaited-ended` cancels a transfer with `awaited-not-settled`.
- **`eep-issue` and `eep-return` cannot name a transfer in `after`.** Refused with `after-not-supported`. A party of an `eep-transfer` cannot be its issuer (`eep-transfer-party`).
- **Confirm of an `eep-transfer` lock makes no call.** It answers `Confirmed`, so a confirm never signs a `commitment-failure` for a transfer.
- **Cancel rule.** `agreement.cancel` answers `eep-transfer-started` when the counterparty gives an `eep-transfer` whose `after` is empty or settled.

## Close-out

Before merge, update the living docs (requirements, architecture, integrated spec, developer guide, terminology) so they describe the result. Then set `status: done` and fill in `living-docs-touched` and `demo`. Record anything you postponed in [deferred-backlog.md](../../deferred-backlog.md).

Expected living-doc changes:

- `docs/roym-integrated-experience-spec.md`: the Records table, the transaction state diagram, the cancellation and booking rules (`D-C8-2`, `D-C8-14`), and the payment rule (one payment per currency commitment).
- `docs/TERMINOLOGY.md`: enquiry, commitment, declared value, disclosure, presentation, progress snapshot, event log, statement.
- `docs/system-architecture.md`: the `transaction` service's collections and the event log.
- `docs/developer-guide.md`: the client guide's card section (new card types and the `disclosures` field).
