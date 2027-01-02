---
status: in-progress
living-docs-touched:
  - docs/system-architecture.md
  - docs/system-requirements-spec.md
  - docs/developer-guide.md
  - docs/demo/demo.md
  - docs/roym-integrated-experience-spec.md
  - docs/planning/traceability-matrix.md
  - docs/planning/deferred-backlog.md
  - docs/TERMINOLOGY.md
  - AGENTS.md
demo:
  - crates/substrate/tests/e2e/demo/80-roym-eeps.spec.ts
  - crates/substrate/tests/e2e/demo/81-roym-eep-demand.spec.ts
  - crates/substrate/tests/e2e/demo/82-roym-eep-transfer.spec.ts
---
# Roym obligations

*Reader: developers who plan and build M08E (EEPs between two parties, built) and M08H (EEP transfer, not built yet), and the project owner, who makes the product decisions listed under [Open questions](#open-questions).*

This is the **obligations module** change document of the [Roym Value Exchange](../roym-value-exchange/change.md) (the overview). The overview gives the rules. This document gives the exact formats for earnest effort promises (EEPs) between two parties: the records, their fields and limits, the states, the write order, the methods and the checks. It follows the overview's rules. Where it refines or differs from the overview, the difference is listed in [Deviations](#deviations).

**What an EEP is.** An EEP is a signed promise by its **issuer** to make an earnest effort to accept it against the issuer's own offerings, at a face value. The person who holds it is the **holder**. The holder can return it to the issuer for goods or services (a **redemption**), or use it to pay a debt to the issuer (a **set-off**).

Related documents:

- [Roym agreements](../roym-agreements/change.md): the commitment model, the single-writer rule for agreements, selective disclosure and the event log. An EEP is given or returned inside an agreement, as a commitment of resource kind `eep`. This document uses that model. It does not define it again.
- [Service mailbox](../service-mailbox/change.md): store-and-forward delivery to an offline service, the `stored` and `delivered` receipts, and the time-to-live of a message.
- [TERMINOLOGY.md](../../../TERMINOLOGY.md): mailbox, mailbox key, master DID, instance DID, on-behalf proof.

**Two parts.** M08E built EEPs between two parties. Transfer of an EEP to another person is M08H. Its design is in [Transfer to another person (M08H)](#transfer-to-another-person-m08h), added in H0 (2027-01-01). None of it is built yet. Where M08H changes a rule of M08E, the rule has a note "(Changed by M08H)".

## Terms

Terms from the overview (participant, resource, commitment, declared value, unit of account, EEP, issuer, holder, reissue, set-off) and from the agreements document (deal, agreement id, writer, half, hidden field, disclosure, progress snapshot, Hub) keep their meaning. New terms here:

- **Version:** one signed record of one EEP. Version 1 creates the EEP. Each later change (closing, reinstatement, and in M08H a transfer) is a new version, signed by the issuer. Each version names the one before it.
- **Version chain:** all versions of one EEP, from version 1 to the latest.
- **Live version:** the latest version of an EEP whose `status` is `live`. Only a live version can be returned or split.
- **Closing version:** a version with `status: closed`. It ends the EEP. Nothing follows it.
- **Claim:** the issuer's lock on one live version, taken when an agreement that returns it is signed, or when a split is made. While a claim holds, nothing else can use that version.
- **Claim round:** one attempt to claim a version. A released claim is never deleted. The next claim of the same version is a new round.
- **Fence:** a unique insert (`AppDataLayer::create`) that only one of two racing writers can win, as in the agreements document.
- **Derive step:** the step that rebuilds missing event-log entries from the records a node holds, as in the agreements document.
- **Catch-up:** the issuer accepting a newer version that a holder shows, after the issuer restored an old backup.
- **Outstanding:** an EEP is outstanding while its latest version is `live` and it has not expired.
- **Reinstatement:** a new live version with the same holder, signed by the issuer after a redemption that did not work out. It gives the EEP back to the holder.
- **Demand:** a holder's signed request to redeem an EEP, sent to the issuer through the `obligation` service, also when the two have never talked.
- **Decline:** the issuer's signed answer that it does not redeem now, with an optional reason.
- **Redemption notice:** the time the issuer has to answer a demand: 7 days (see [Open questions](#open-questions)).
- **Obligation address:** the service id (member master DID) of a participant's `obligation` service. Other nodes call this address.
- **Deposit proof:** what a holder keeps when its demand waits in the issuer's mailbox, so it can later prove which message the mailbox stored.
- **Known restore:** a restore from a backup that the node itself recorded, with the backup's time.
- **Fork:** two different versions of one EEP with the same id and the same version number, both signed by the issuer.

Terms for M08H:

- **Transfer:** passing an EEP from the **old holder** to a **new holder**. The issuer confirms it with a new version.
- **Endorsement:** the old holder's signed record "this version is now held by this person".
- **Reissue request:** the new holder's signed request to the issuer to sign the next version in its name.
- **Refusal:** the issuer's signed answer that it does not reissue, with one reason.
- **Double spend:** one holder endorsed the same version twice, and no answer of the issuer had ended the first endorsement.
- **Transfer lock:** a row on the old holder's own node. It stops that node from using one version twice.
- **Partial transfer:** passing a part of the face value. The rest stays with the old holder as a new EEP.
- **Bundle:** one agreement that gives two or more EEPs, of one issuer or of many.
- **Swap:** one agreement in which each party gives the other an EEP of a third person.
- **Basis (of evidence):** what ties an evidence record to its subject: a deal, or a held version.

## Problem

Today Roym has no EEPs. A participant with skills or goods but little money cannot pay with a promise of future goods or work. The overview designs EEPs at the level of rules. Before M08E can be built, it needs exact formats.

Three facts in today's code also make the overview's plan harder than it reads:

- **Roym checks no key revocation.** Every Roym record is verified with no revocation source (`VerifyOptions::new(now)`, which uses `EmptyRevocations`). A person's revoked keys are a plain list of DIDs in the person's master anchor (`MasterAnchorPayload.revoked_keys`), with no time and no reason. So a revocation would either be ignored, or, if it were checked, it would fail every record the key ever signed.
- **The mailbox signs no `stored` receipt.** `Receipt::Stored` holds only a time. The mailbox sees only sealed bytes. It cannot know which message it stored, so a holder cannot prove that a waiting message was its demand.
- **There is no `obligation` service, and no Roym guest can read a master anchor.** Every new piece needs a home and a path.

## What a participant can do after this change

- Give an EEP as part of a deal: "a lesson for ₹300 in money and ₹200 as an EEP".
- See every EEP it issued and every EEP it holds on a wallet screen, with the standard earnest-effort sentence, the face value, the expiry and the state.
- Ask an issuer to redeem an EEP, also when the issuer is offline, and also with no earlier conversation. Get a quote back, or a signed decline with an optional reason.
- Redeem part of an EEP: return a ₹300 EEP for goods worth ₹200, and get a new ₹100 EEP back in the same deal.
- Cancel two EEPs against each other with another participant (set-off).
- Ask the issuer to split an EEP into smaller EEPs.
- Set a private limit per issuer, and see a warning when a deal would go over it.
- As an issuer, see the total face value of its outstanding EEPs.
- Keep proof of what happened: signed EEP versions, the holder's acknowledgements, declines, and, when the issuer has a mailbox, the mailbox's signed receipt when the issuer did not answer.

After M08H, a participant can also:

- Give an EEP it holds to another person, as payment or as a gift, whole or in part. The issuer's node confirms it, also when the issuer comes online later.
- See what is known about the issuer before it accepts such an EEP.
- Give several EEPs in one deal, or swap EEPs.
- Get signed proof when somebody gave the same EEP to two people.
- Ask an issuer to make an EEP transferable.
- Offer an EEP it holds, or look for EEPs of a person it trusts.

## Scope and non-goals

- In scope:
  - **Prerequisites, built first:** key revocations gain `effective_from` and a reason, with the countersign rule after a key compromise; the mailbox signs its `stored` receipt; the deposit proof.
  - The EEP record and its full version chain, including the fields transfer will need: the holder, the version, the link to the prior version, and the issuer as the single writer.
  - The acknowledgement, demand, decline, split request and holdings request records.
  - The `eep-issue` and `eep-return` commitment kinds: their hidden `eep` field, their transition tables and how each settles.
  - Issue, redemption with the claim rule, decline, "no answer", set-off, split, expiry, reinstatement.
  - Catch-up after a known restore, and fork detection.
  - The per-issuer limit and the stated outstanding total.
  - The new `obligation` service: its data, its methods, which of them are wire-reachable, and how the `transaction` service calls it.
  - The EEP part of the event log and the statement's EEP section.
  - The `eep` card, and the wallet screen.
  - **For M08H:** endorsement, reissue, refusal and double-spend proof; partial transfer; bundles; two-party swaps; making an EEP transferable; settling a fork; EEPs listed for trade; and evidence by a holder that has no deal with the issuer. See [Transfer to another person (M08H)](#transfer-to-another-person-m08h). (Changed by M08H: this was out of scope for M08E.)
- Not in scope:
  - Passing an EEP on before the issuer confirmed the last transfer (open question 24), swaps of more than two parties, and bundles where all reissues succeed or none does.
  - **Features that present EEPs as investments:** an expected return or yield, a price history or chart for an EEP, ranking issuers by how much an EEP may gain. They are a product choice of the overview, not a legal gate.
  - A legal gate. There is none (owner decision, 2026-10-26).
  - Reputation views of EEP evidence (M08G). This document fixes the evidence records. M08G decides how a reader shows them.
  - A standing card that shows the outstanding total to strangers (M08G). This document gives the total to the issuer's own Hub.
  - Settling a fork. A fork is detected and proved here. A fork needs a stale reissue to another holder, which only transfer makes possible, so settling one is M08H's: see [Settling a fork](#settling-a-fork).
  - Key revocation checks for records of other Roym services. Only `obligation` reads revocations in M08E (see [Open questions](#open-questions)).
  - Recovery after the compromise of a person's master key. This document handles the compromise of a delegated signing key only.
  - Data migration. The product is not released. Formats change in place.

## Acceptance criteria

Each row refines an overview criterion (`VX-*`) or an agreements criterion (`AG-*`), or adds a rule this document needs. "Test" names the kind of test that proves it. File names are filled in when the tests are written.

In the rows for M08H (OB-72 to OB-126), **A** is the old holder, **B** is the new holder, **C** is another person who got the same EEP, and **I** is the issuer. "v" is the version that A holds.

Kinds of test, as in the agreements document:

- **Unit:** a test of a pure function in `roym_core`, `signed_record` or `mailbox_format` (no host).
- **Service:** a test of one service against a test host, with a controllable clock.
- **Two-node:** a substrate integration test with two nodes (`crates/substrate/tests`, using `SubstrateTestContext`). "Three-node" adds a node that runs the mailbox role.
- **Hub:** a test of the Hub's UI code (`crates/roym_web/ui`).
- **One node only:** the rule can only be checked on one party's own node, because only that node holds the facts. A test on another node can only check that the rule is shown as "not checked".
- **Reference code only:** the rule is about what a node chooses not to do. Another node cannot observe it. The test runs against Roym's own code.

| ID | Criterion | Test |
| --- | --- | --- |
| **Prerequisite: revocations (slice E1)** | | |
| OB-1 | A key revocation entry names the key, `effective_from_secs`, `revoked_at_secs` and a reason (`retired` or `compromised`). An entry with `effective_from_secs` later than `revoked_at_secs` is refused when the anchor is written (VX-22). | Unit: `crates/signed_record/src/revocation/tests.rs` (`a_revoked_key_entry_refuses_a_time_after_it_was_written`, `a_revoked_key_entry_round_trips_in_its_array_form`); `crates/core/src/dht_registry/tests.rs` (`a_full_anchor_signs_at_the_limit_and_a_longer_one_is_refused`, `sign_refuses_an_entry_whose_effective_time_is_after_it_was_written`). |
| OB-2 | A record signed with a `retired` key verifies when its `issued_at_secs` is before `effective_from_secs`, and fails from that time on (VX-22). | Unit: `crates/signed_record/src/revocation/tests.rs` (`a_retired_key_checks_the_signer_written_time_against_the_effective_time`), a table over signed before, at and after the effective time. |
| OB-3 | A record signed with a `compromised` key verifies only with a countersign: a record by another identity that names the record's `record_id`, that verifies on its own, whose own key needs no countersign, and whose `issued_at_secs` is before `effective_from_secs`. A countersign by the same master, a countersign dated at or after `effective_from_secs`, and a countersign that itself needs a countersign are each refused (VX-22). | Unit: `crates/signed_record/src/revocation/tests.rs` (`a_compromised_key_needs_a_countersign_dated_before_the_effective_time`, `a_countersign_cannot_be_built_from_a_saved_or_unchecked_record`, `a_countersign_whose_own_key_is_compromised_does_not_verify`), one row per case. |
| OB-4 | `obligation` verifies every EEP record against the issuer's and the holder's current revocations, read from their master anchors. If an anchor cannot be read, the record verifies with revocation status `unknown`, as today, and the Hub shows "revocation not checked". | Service, with a fake anchor reader. Host-function part built: `crates/sandbox_wasm/src/host_capabilities/tests/tests_revocations.rs`, `crates/roym_core/src/revocations/tests.rs`, `crates/app_host_native/tests/dual_build_parity/revocations.rs`, `crates/core/src/dht_registry/revocation_reader/tests.rs`. Files: `crates/roym_obligation/src/app/views/tests.rs` (`the_revocation_status_is_the_one_the_admission_stored`, `eep_get_reads_the_anchor_again_while_the_list_keeps_the_stored_status`, `eep_get_shows_a_revoked_version_instead_of_failing`); Hub: `crates/roym_web/ui/src/screens/wallet.test.ts` (`renderWallet`). |
| **Prerequisite: the signed `stored` receipt (slice E2a)** | | |
| OB-5 | The mailbox signs every `stored` receipt: domain, mailbox DID, destination, sender, deposit id, the SHA-256 of the sealed bytes, the time-to-live and the time. A repeated deposit returns the same signed receipt. `Receipt::verify_stored` refuses a receipt for other sealed bytes, another destination, another sender or another mailbox (VX-49). | Unit: `crates/mailbox_format/src/stored/tests.rs` (`a_signed_stored_receipt_verifies_with_the_same_facts`, `every_changed_fact_gives_bad_signature`, `an_unsigned_stored_receipt_and_other_states_are_refused`); service: `crates/mailbox/src/service/tests/stored.rs` (`a_deposit_answers_a_receipt_signed_by_the_node_key`); end to end: `crates/substrate/tests/mailbox_service_e2e.rs` (`a_deposit_reaches_the_receiver_and_its_delivery_receipt_reaches_the_sender`, `refusals_have_their_own_codes`). |
| OB-6 | A deposit proof shows that a given demand was the stored message: the verifier re-seals the kept plaintext with the kept seed and the mailbox key in the issuer's signed service record, compares the hash, and runs the receiver's whole open check (signature and sender) at the stored time. It refuses a proof whose plaintext, seed, destination, sender, record, version or demand differs in any byte, and a well-formed message the issuer's router would refuse: a sender certificate that does not verify at the send time (`BadCertificate`), a send time too old or too new for the stored time (`TooOld`, `FromFuture`), another interface or method, or a demand signed more than 24 hours before the stored time. A `delivered` receipt in the proof is checked against the rebuilt statement. | Unit: `crates/mailbox_format/src/proof/tests.rs` (`a_valid_proof_passes_with_an_unknown_sender_status`, `one_changed_fact_gives_not_stored`, `the_stored_receipt_must_be_a_signed_stored`, `another_call_or_another_sender_is_refused`, `an_unsupported_version_and_an_unknown_json_field_are_refused`, `a_proof_with_the_largest_plaintext_verifies`, `a_final_receipt_is_reported_and_a_bad_one_is_ignored`), `proof/tests/stored_time.rs` (`the_open_check_runs_at_the_stored_time`, `a_stored_time_outside_the_bounds_is_refused`, `an_old_or_future_send_time_is_refused_at_the_stored_time`) and `proof/tests/revocation.rs` for the final receipt's key. The record, binding, version and 24-hour parts are E4b's. Three-node (E4b): a demand to an offline issuer, then the proof verifies on a fourth identity's verifier. E4b: `crates/roym_core/src/eep/evidence/tests.rs`, `crates/roym_obligation/src/app/evidence/tests.rs`, `crates/roym_web/tests/dual_build_parity/demand.rs`, `crates/substrate/tests/roym_eep_demand_mailbox_e2e.rs` (a demand waits in the mailbox; a fourth identity checks the proof). |
| **The EEP record** | | |
| OB-7 | Every EEP version has exactly the fields of [The EEP record](#the-eep-record). It has no free-text field. A version with an unknown field is refused. The Hub shows the standard earnest-effort sentence of the record version next to every EEP, from the string catalog, in the reader's language (VX-50). | Unit; Hub. Files: `crates/roym_core/src/eep/tests.rs` (`a_version_with_an_unknown_field_does_not_parse`); Hub: `crates/roym_web/ui/src/cards/templates/templates.test.ts` (`renderEep`). |
| OB-8 | The EEP id is derived from the issuer and the cause of version 1. Issuing twice for the same commitment returns the same stored version 1 and signs nothing new. | Unit for the derivation; service for the repeat. Files: `crates/roym_core/src/eep/tests.rs` (`the_derived_id_is_stable_and_differs_per_origin`); `crates/roym_obligation/src/app/issue/tests.rs` (`issuing_twice_signs_once_and_returns_the_stored_version`). |
| OB-9 | The issuer writes each version with a unique insert on `(eep_id, version)`. Of two different writes for the same pair, exactly one is stored, and the other signed record is never sent. | Service: a test host that runs two writes for one pair. Files: `crates/roym_obligation/src/app/issue/tests.rs` (`a_fence_loser_returns_the_stored_version_and_keeps_one_row`). |
| OB-10 | An EEP version still verifies after the delegated key that signed it has expired, when it was signed inside the certificate's window (VX-21). | Unit. Files: `crates/roym_core/src/eep/tests.rs` (`a_version_signed_inside_an_expired_certificate_still_verifies`). |
| OB-11 | An EEP whose `expires_at_secs` has passed still verifies as a record, and shows `expired`. The issuer's node refuses a claim or a split of it, and declines a demand that reached it after the expiry with code `eep-expired`. A demand that reached it (or its mailbox) before the expiry must still be answered by its `answer_by_secs`. A claim taken before the expiry still resolves after it. | Service with a controllable clock. Files: `crates/roym_obligation/src/app/views/tests.rs` (`an_expired_eep_shows_expired`); the claim part is `crates/roym_obligation/src/app/claim/tests.rs` (`claim_refuses_in_order`, `repeat_release_and_reclaim_rounds_behave_as_specified`); the resolve part is `crates/roym_obligation/src/app/resolve/tests.rs` (`resolve_return_uses_the_later_expiry_for_a_close_and_a_reinstatement`); Hub: `crates/roym_web/ui/src/screens/wallet.test.ts` (`renderWallet`); `crates/roym_obligation/src/app/demand/tests/issuer.rs` (`stored_mailbox_time_accepts_demand_collected_after_expiry_or_answer_by`). |
| **Issue** | | |
| OB-12 | **One node only.** The issuer's node refuses to sign a quote or an acceptance that makes it the giver of an `eep-issue` commitment while it has no active offering (VX-13, AG-24). (Changed in E0: intent names.) | Service, on the issuer's node. Files: `crates/roym_obligation/src/app/issue/tests.rs` (`can_issue_refuses_no_offering_then_another_currency_then_allows`). |
| OB-13 | **One node only.** The issuer's node refuses an `eep-issue` commitment whose currency does not appear in one of its active offerings (VX-14, AG-25). The integer and value rules are OB-37, and what the receiving node shows is OB-38. (Changed in E0: intent names.) | Service, on the issuer's node. Files: `crates/roym_obligation/src/app/issue/tests.rs` (`can_issue_refuses_no_offering_then_another_currency_then_allows`, `an_offering_with_no_price_offers_no_currency`); `crates/roym_catalog/src/app/intent_ops/tests.rs`. |
| OB-14 | When an agreement with an `eep-issue` commitment forms, the issuer's node signs version 1 with no action by the person, and sends it as an `eep` card. The node that files the card first calls `obligation.receive`, and moves the commitment only when `obligation` accepts the version. The writer moves the commitment to `issued` only when it holds a version 1 whose id, issuer, holder, currency, face value and life (`expires_at_secs` minus `issued_at_secs`) match the commitment. A version that does not match is kept as evidence, and the commitment does not move. A card that `obligation.issue` is given after a restore is checked the same way before it is stored. | Two-node; service for the mismatch cases. Files: the service part is `crates/roym_obligation/src/app/issue/tests.rs` and `crates/roym_obligation/src/app/receive/tests.rs`; the deal part is `crates/roym_transaction/src/app/tests/eep.rs` (`the_issuer_writer_issues_once_sends_one_card_and_marks_the_commitment`, `a_holder_writer_receives_the_card_and_moves_the_commitment`); two-node: `crates/substrate/tests/roym_eep_issue_e2e.rs` (`the_writer_issuer_issues_to_the_counterparty`). |
| OB-15 | The holder's node signs an acknowledgement of each version that names it as holder, once, and sends it to the issuer's obligation address. The issuer stores it. A repeat is a no-op. | Two-node. Files: `crates/roym_obligation/src/app/receive/tests.rs` (`a_received_version_is_stored_and_acknowledged_once`, `a_version_whose_acknowledgement_already_exists_is_not_acknowledged_twice`); two-node: `crates/substrate/tests/roym_eep_issue_e2e.rs` (`the_counterparty_issuer_issues_to_the_writer`). |
| OB-16 | The transition tables of `eep-issue` and `eep-return` in [Commitments](#commitments) hold for every (state, event) pair (AG-6 for the EEP kinds). | Unit: `crates/roym_core/src/deal/transition/tests.rs` (`eep_issue_table_covers_every_state_and_event`, `eep_return_table_covers_every_state_and_event`, `the_old_tables_refuse_an_eep_version`, `progress_applies_an_eep_version_and_closes_when_every_commitment_is_final`). |
| **Redemption, decline, no answer** | | |
| OB-17 | A holder sends a demand to the issuer's obligation address while the issuer is offline and its record names a mailbox. The demand waits in the issuer's mailbox and is handled when the issuer comes back. The holder needs no conversation with the issuer for this (VX-15). An issuer with no mailbox is OB-68. (Changed by the owner's decision on open question 13, 2026-11-26.) | Three-node: the holder's node has no conversation thread with the issuer. E4b: `crates/substrate/tests/roym_eep_demand_mailbox_e2e.rs` (the demand waits and is handled). |
| OB-18 | The issuer answers a demand with a quote that names the demand (`answers.kind = "demand"`), or with a signed decline. A decline by the person has an optional reason and no code. The node itself declines with a code, at once, a demand for an EEP that is unknown, expired, closed, claimed, or held at another version, or one signed by someone who is not the holder (VX-16). | Service for each code; two-node for a decline by the person. E4b: `crates/roym_obligation/src/app/demand/tests/issuer.rs`, `crates/roym_transaction/src/app/tests/eep/demand.rs`, `crates/substrate/tests/roym_eep_demand_e2e.rs`. |
| OB-19 | The holder's node never accepts a quote that answers a demand on its own. The Hub compares the price only when the quote's hidden `terms.intent_id` is the demanded `intent_id`, the issuer gives exactly one `fulfilment` commitment, and the demanded offering version (`intent_record`) has the `fixed` model with an amount in the agreement's currency. The list price is the amount of the demand's `variant_id` in that version, or the version's `price.amount_minor` when the demand names no variant and the version has no variants. A demand with no `variant_id` for a version that has variants is not checked. The holder's `obligation` runs the check when `transaction` calls `demand.answered`. When the fulfilment's declared value is higher, the Hub shows "above the listed price", with both values, before the person signs. It does not block. In every other case the Hub shows "price not checked" (VX-16). (Changed in E0: intents and variants, OQ 22.) | Service: one case per price model, one for another currency, one for a variant price above the "from" price, one with no `variant_id` on a version with variants, one with two fulfilments, one where `terms.intent_id` names another offering; Hub: the quote form for a demand sets `terms.intent_id`. E4b: `crates/roym_core/src/eep/requests/tests.rs` (`price_check_covers_models_variants_currency_and_commitments`), `crates/roym_transaction/src/app/tests/eep/demand.rs`, `crates/roym_web/ui/src/screens/wallet.test.ts`, `crates/roym_web/ui/src/cards/templates/templates.test.ts`. |
| OB-20 | A version claimed by one agreement cannot be used again. Of two agreements that return the same version, exactly one forms, and the other ends `not-formed` with `eep-claimed` (writer side) or `reserve-failed` with `eep-claimed` (counterparty side). A split of a claimed version is declined with `eep-claimed`. A claim for the same (agreement, commitment) after its round was released takes a new round when the version is free, and answers `eep-claimed` when another agreement has taken it since (VX-17). | Service; two-node for the writer case. Files: `crates/roym_obligation/src/app/claim/tests.rs` (`repeat_release_and_reclaim_rounds_behave_as_specified`); `crates/roym_transaction/src/app/tests/eep/claim.rs` (`writer_issuer_claims_confirms_and_races_second_deal`, `counterparty_accept_claims_and_second_quote_gets_reserve_failed`); two-node: `crates/substrate/tests/roym_eep_return_e2e.rs` (`two_nodes_race_two_deals_for_one_eep`). |
| OB-21 | When every commitment the issuer gives in a redemption, other than `eep-return` commitments, is final, the issuer's node closes or reinstates the returned version by the function in [Resolving a return](#resolving-a-return). The `eep-return` commitment then reads `closed` or `reinstated`, not `ended-unconfirmed`. A cancelled or unformed agreement releases the claim, and the holder's version stays live (VX-17). | Unit: a table over every combination of states of up to three issuer-given commitments, checking both the EEP's result and the commitment's state. Service with a controllable clock. Files: `crates/roym_core/src/eep/resolve/tests.rs`; `crates/roym_transaction/src/app/eep_return/tests/resolve.rs` (`resolve_closes_after_the_fulfilment_and_writes_the_ledger_last`, `resolve_reinstates_an_unconfirmed_unclaimed_commitment`); two-node: `crates/substrate/tests/roym_eep_return_e2e.rs` (`two_nodes_redeem_and_close_the_eep`). |
| OB-22 | A restored issuer signs no second, different version 1, closing version or reinstatement for a place it already filled. It takes the record from its own `eep` card in the conversation first. | Service: restore an old backup, then sync. Files: `crates/roym_obligation/src/app/issue/tests.rs` (`a_matching_found_card_is_stored_and_nothing_is_signed`); the transaction side is `crates/roym_transaction/src/app/tests/eep.rs` (`after_a_restore_the_pass_takes_the_stored_card_and_signs_nothing`, `a_version_the_writer_already_holds_writes_sent_and_sends_nothing`); the return side is `crates/roym_obligation/src/app/resolve/tests.rs` (`resolve_return_stores_a_found_card_and_signs_nothing`) and `crates/roym_transaction/src/app/eep_return/tests/resolve.rs` (`the_pass_takes_the_issuers_own_card_after_a_restore`). |
| OB-23 | After the redemption notice ends with no answer, the holder's Hub shows the demand as "no answer", with the evidence the holder holds, in the words of its level in [No answer](#no-answer): "received, not answered" (a signed `delivered` receipt), "stored, never collected" (a `stored` receipt and a deposit proof, and no `rejected(call_failed)`), "stored, the issuer's service answered with an error" (a `rejected(call_failed)`), "received by the issuer's node, no proof" (a direct delivery to an issuer with no mailbox), "could not reach the issuer" (a call that never got through; not the issuer's fault), or "no proof of delivery". It labels each as weaker than a signed decline. (Two levels added by the owner's decision on open question 13, 2026-11-26.) A late answer changes the state to `answered-late`. (Changed in E0: the deposit status read is built before demands.) | Service with a controllable clock, one case per level; Hub. E4b: `crates/roym_core/src/eep/requests/tests.rs` (the levels), `crates/roym_obligation/src/app/demand/tests/send.rs` (the states), `crates/roym_web/ui/src/screens/wallet.test.ts`. |
| **Set-off and split** | | |
| OB-24 | Two parties who hold each other's EEPs in the same currency return them in one agreement. Both versions are closed when the agreement forms, with no other step (VX-20). | Two-node. Files: `crates/substrate/tests/roym_eep_return_e2e.rs` (`two_nodes_set_off_two_eeps_in_one_step`). |
| OB-25 | Only the issuer splits. A split has 2 to 16 parts, each at least 1 minor unit, and their face values add up exactly to the original. These are the validator's rules; the policy limits are OB-44. The closing version and every part are stored in one write. A repeated split request returns the same parts. A split request signed by anyone but the holder of that version is declined with `not-holder` (VX-18). | Unit for the validator; service for the write; two-node for the round trip. E4b: `crates/roym_core/src/eep/requests/tests.rs` (`check_split_against_validates_sum_count_and_minimum_part`), `crates/roym_obligation/src/app/split/tests.rs` (`split_one_write_repeat_non_holder_and_expired_behave_as_specified`, `split_race_with_claim_allows_only_one_winner_and_cleans_pending`, `split_of_16_parts_delivers_two_batches_and_holder_acknowledges_every_part`), `crates/substrate/tests/roym_eep_split_e2e.rs` (`two_nodes_split_round_trip`). |
| **Limits and totals** | | |
| OB-26 | A participant sets a private limit per (issuer, currency). A quote that would make the EEPs it holds from that issuer exceed the limit shows a warning. It never blocks (VX-19). | Service; Hub. E4c: `crates/roym_obligation/src/app/holding_limit/tests.rs` (`limit_set_list_check_and_remove`); Hub: `crates/roym_web/ui/src/deals/eep_limit.test.ts`; two-node: `crates/substrate/tests/roym_eep_issue_e2e.rs` (`both_nodes_state_the_same_position_after_an_issue`). |
| OB-27 | The issuer's Hub shows the total face value of its live EEPs per currency, labelled "stated by you". The total counts both versions of a fork. | Service. E4c: `crates/roym_obligation/src/app/statement_part/tests.rs` (`outstanding_counts_live_versions_and_both_fork_versions`); Hub: `crates/roym_web/ui/src/screens/wallet.test.ts`; two-node: `crates/substrate/tests/roym_eep_issue_e2e.rs` (`both_nodes_state_the_same_position_after_an_issue`). |
| **Keys and restore** | | |
| OB-28 | An EEP version signed with a key revoked as `compromised` verifies when the holder's acknowledgement of that version is dated before `effective_from_secs` (VX-22). | Unit; service. E4b: `crates/roym_obligation/src/app/receive/tests.rs`, `crates/roym_obligation/src/app/records.rs` (the countersign pass), `crates/signed_record/src/revocation/tests.rs`. |
| OB-29 | After a known restore with backup time B, the issuer accepts a holder's newer version only when the rules in [Restore](#restore-from-an-old-backup) hold. It refuses a version dated at or before B with `version-unknown`. It refuses a version dated after the restore time, with no allowance. When the issuer's anchor cannot be read, it signs nothing and tries again later. Without a known restore, it refuses every unknown newer version (VX-23). | Service: one case per rule. E4b: `crates/roym_obligation/src/app/catch_up/tests.rs` (`catch_up_rules_one_to_five_and_unknown_anchor_retry_later`, `no_restore_row_reads_only_settings_with_zero_eeps_scans_and_zero_anchors`, `backup_import_writes_restore_latest_in_settings`), `crates/substrate/tests/roym_eep_split_e2e.rs` (`two_nodes_catch_up_restores_issued_eep_when_issuer_imports_older_bundle`). |
| OB-30 | Two versions with the same `(eep_id, version)`, both signed by the issuer and with different `record_id`, are a fork. `eep.fork-proof` verifies such a pair. The issuer's node records a fork when it sees one. Both holders' versions stay valid claims (VX-24). | Unit; service. E4b: `crates/roym_obligation/src/app/fork/tests.rs` (`issuer_records_fork_on_mismatch_and_fork_proof_verifies_pairs`), `crates/roym_obligation/src/app/receive/tests.rs` (`receiving_conflicting_v2_records_a_fork_without_replacing_held`), `crates/roym_obligation/src/app/catch_up/tests.rs` (a catch-up that meets a newer own version records a fork). |
| **Methods** | | |
| OB-31 | Exactly the five methods marked wire-reachable in [Methods](#methods) admit a call from another node, and only from a verified caller. Every other `obligation` method answers `-32013` from another node. An anonymous caller gets `-32013` on every method. | Service: extend the admission test table. Files: `crates/roym_obligation/src/app/wire/tests.rs` (`only_a_verified_caller_reaches_a_wire_method`, `the_other_local_methods_are_refused_off_the_node`); `crates/roym_web/tests/dual_build_parity/obligation.rs`. |
| OB-32 | The issuer accepts a demand from any verified caller when the demand's own signature is the holder's. It sends the answer to the demand's `reply_to`, never to the caller. | Service. E4b: `crates/roym_obligation/src/app/demand/tests/issuer.rs` (`reply_to`). |
| OB-33 | A holder whose node lost its EEPs (for example after a restore) sends a holdings request. The issuer sends back the latest version of every live EEP that names that holder. | Two-node. E4b: `crates/roym_obligation/src/app/holdings/tests.rs` (`holdings_returns_only_latest_live_versions_in_batches_and_enforces_hourly_and_holder_rules`), `crates/substrate/tests/roym_eep_split_e2e.rs` (`two_nodes_holdings_restores_held_eeps_after_holder_wipe`), `crates/roym_web/tests/dual_build_parity/split.rs`. |
| **Event log and statement** | | |
| OB-34 | Every EEP event this node takes part in is appended to `obligation`'s own log exactly once. A repeated call or `eeplog.rebuild` adds no duplicate. Nothing on the deal path reads the log (VX-45 for EEP events). | Service. E4c: `crates/roym_core/src/eep/log/tests.rs`; `crates/roym_obligation/src/app/eeplog/tests.rs` (`a_second_list_and_a_rebuild_add_no_entry`, `every_eep_event_is_logged_once`, `only_the_log_readers_name_the_log`); conflict: `crates/roym_obligation/src/app/resolve/tests.rs` (`a_superseded_return_logs_one_conflict`); backup: `crates/roym_obligation/src/app/backup/tests.rs` (`the_bundle_carries_the_log_and_rebuilds_gc_entries`). |
| OB-35 | `obligation.statement-part` returns the `available` form of the statement's EEP section: the EEPs outstanding at the start and at the end of the period, by signed times, and the EEP events of the period (AG-30, VX-46). | Service; service of `transaction` with a real `obligation` sibling. E4c: `crates/roym_obligation/src/app/statement_part/tests.rs` (`statement_part_lists_positions_and_events`); `crates/roym_transaction/src/app/tests/statement.rs` (`statement_export_takes_the_part_or_says_why_not`); parity: `crates/roym_web/tests/dual_build_parity/eep_log.rs` (`holder_eep_log_and_statement_eeps_match_across_builds`); Hub: `crates/roym_web/ui/src/screens/statement.test.ts`; two-node: `crates/substrate/tests/roym_eep_issue_e2e.rs` (`both_nodes_state_the_same_position_after_an_issue`). |
| **Cards** | | |
| OB-36 | The card table has the `eep` card. The Hub renders it in the conversation with the sentence, the face value and the version. | Unit: `crates/roym_core/src/card.rs` (`the_ui_card_registry_matches_this_crate`); Hub: `crates/roym_web/ui/src/cards/templates/templates.test.ts` (`renderEep`). |
| **Added in review round 1** | | |
| OB-37 | Every node refuses an `eep` commitment whose face value is not an integer from 1 to 10^15, differs from its declared value, or whose EEP currency differs from `terms.currency`, and an `eep-issue` whose `expires_in_secs` is not from 7 days to 5 years. | Unit: `crates/roym_core/src/deal/tests/eep.rs` (the face value, life, forbidden-field and presentation cases). A commitment's `eep` field carries no currency; the currency clause is checked on the signed version against the commitment in `crates/roym_core/src/eep/tests.rs` (`check_issued_version_refuses_each_wrong_fact`) and by the OB-14 tests. Met in part: see Deviations, "Found at the M08E close-out". |
| OB-38 | The receiving node shows the offering rule of OB-12 and OB-13 as "not checked" unless it found an active offering of the issuer, in that currency, that is valid now. (Changed in E0: intent names.) | Hub, on the receiving node: `crates/roym_web/ui/src/cards/templates/templates.test.ts` (`a quote with an eep-issue commitment`). No node checks the issuer's offerings yet, so the label is always shown on the receiving side ([deferred-backlog.md](../../deferred-backlog.md#L350)). |
| OB-39 | When the issuer is the counterparty and the writer's countersigned half reaches it after the quote's expiry, `claim-confirm` keeps the version locked: it confirms the claim, or takes a new round when the old one was freed and no other claim took the version. When another claim took it, the issuer's node sends a `commitment-failure` with `eep-claimed`, and the writer marks the `eep-return` `failed`. | Service with a controllable clock: accept, move past the quote expiry, file the countersign, confirm; and the same with a second claim in between. Files: `crates/roym_obligation/src/app/claim/tests.rs` (`claim_confirm_confirms_or_takes_new_round_after_free`); `crates/roym_transaction/src/app/tests/eep/claim.rs` (`counterparty_late_countersign_confirms_or_sends_eep_claimed_failure`); `crates/roym_transaction/src/app/tests/commitment_failure_writer.rs` (`writer_files_eep_return_failure_only_from_receiver_with_eep_claimed`). |
| OB-40 | When the writer's snapshots stop, the issuer's node still resolves a confirmed claim: at the issuer's own computed track end of the `eep-return` plus `ISSUER_TICK_GRACE_SECS`, it resolves from its own view of the commitments it gives. | Service with a controllable clock: the writer stops after `agreed`. Files: `crates/roym_transaction/src/app/eep_return/tests/resolve.rs` (`a_counterparty_issuer_resolves_at_its_own_tick`). |
| OB-41 | `agreement.cancel` is refused with `eep-return-to-counterparty` when the counterparty receives an `eep-return` and gives no commitment other than `eep-return` commitments (open question 18, decided 2026-11-26). This covers a two-way set-off, where the counterparty also gives an `eep-return`. When the counterparty also gives another kind of commitment, cancel is allowed while every commitment is `promised`, and the claim is released. | Unit and service, all three cases (one-way set-off, two-way set-off, a non-empty G); two-node race of a one-way set-off and a cancel. Files: `crates/roym_core/src/deal/tests.rs` (`counterparty_closes_at_once_covers_the_cancel_cases`); `crates/roym_transaction/src/app/tests/cancel.rs` (`cancel_refuses_setoff_eep_return_and_allows_mixed_or_writer_issuer`); two-node: `crates/substrate/tests/roym_eep_return_e2e.rs` (`two_nodes_refuse_a_cancel_of_a_one_way_set_off`). |
| OB-42 | A wire call that names an EEP the receiver does not know, or that is signed by someone who is not the holder of the version it names, makes the receiver sign no record and store no row, except one counter per hour. It answers an error in the direct reply only. The node refuses more than 100 such calls an hour in total, whatever the caller. | Service. E4b: `crates/roym_obligation/src/app/demand/tests/issuer.rs` (junk before reads, the 101st call), `crates/roym_core/src/eep/evidence/tests.rs`. |
| OB-43 | On the holder's node, `obligation.deliver` stores a record only when it answers a request this node sent (a demand, a split request, a holdings request) or extends a version this node already holds. Every other record is dropped and not acknowledged. | Service. Files: `crates/roym_obligation/src/app/wire/tests.rs` (`deliver_stores_an_extension_of_a_held_chain`, `deliver_drops_a_record_with_no_held_chain_without_reading_an_anchor`). |
| OB-44 | A split request over the split limits is declined with `split-limit` (open question 16, decided 2026-11-26): a part smaller than one major unit of the currency (10^exponent minor units), a face value less than twice that, or more than 64 live EEPs of one issuer for the holder. | Service, one case per limit and one per currency exponent (0, 2, 3). E4b: `crates/roym_core/src/eep/requests/tests.rs` (`check_split_limits_covers_exponents_and_64_eep_cap`), `crates/roym_obligation/src/app/split/tests.rs` (`split_decline_over_limit_names_the_limit`). |
| OB-45 | A partial redemption (return of a ₹300 EEP, goods for ₹200, a new ₹100 EEP to the holder) forms as one agreement. The returned version is closed, and the new EEP is issued, by the same rules as alone. | Two-node. The change EEP and the return in one agreement: `crates/roym_transaction/src/app/eep_return/tests/resolve.rs` (`partial_redemption_issues_the_change_and_closes_the_return`); the Hub suggestion is `crates/roym_web/ui/src/quote_form/quote_form.test.ts`. |
| OB-46 | The holder's node refuses to sign a quote or an acceptance in which it gives an `eep-return` of a version it does not hold as live, with `eep-not-held`. | Service. Files: `crates/roym_transaction/src/app/tests/eep/claim.rs` (`holder_refuses_to_sign_without_live_eep_and_reserves_nothing`); `crates/roym_obligation/src/app/receive/tests.rs` (`held_check_verifies_latest_live_version_record_and_issuer`). |
| OB-47 | A demand's `answer_by_secs` equals its `issued_at_secs` plus 7 days, or it is refused when it is made and when it is filed. `demand.send` is refused with `demand-open` while a demand for the same version is open. | Unit; service. E4b: `crates/roym_core/src/eep/requests/tests.rs`, `crates/roym_obligation/src/app/demand/tests/send.rs`. |
| OB-48 | No wire call's request string, as sent (escaped, as the one argument of `invoke`), is larger than 48 KiB. A larger set of records is sent as several calls, each with its own idempotency key. | Service: `crates/roym_obligation/src/app/wire/tests.rs` (`one_version_and_one_full_acknowledge_call_fit_under_the_limit`). Files: `crates/roym_obligation/src/app/wire/tests.rs` (`one_version_and_one_full_acknowledge_call_fit_under_the_limit`, `a_request_over_the_limit_is_refused_and_the_boundary_is_exact`). |
| OB-49 | A demand, a decline and an acknowledgement still count after a `compromised` revocation of their signer's key when they carry a countersign of [Countersigns for every record](#countersigns-for-every-record). Without one, the Hub shows them as "signed with a key revoked as compromised". | Unit; service. Files: `crates/roym_obligation/src/app/evidence/tests.rs` (`evidence_verify_accepts_a_compromised_sender_only_before_the_effective_time`), `crates/roym_obligation/src/app/demand/tests/issuer.rs` (`a_decline_signed_by_a_later_compromised_key_counts_with_the_holders_ack`), `crates/roym_obligation/src/app/receive/tests.rs` (`a_compromised_version_counts_only_with_an_acknowledgement_before_the_revocation`), `crates/signed_record/src/revocation/tests.rs`. Met in part: see Deviations, "Found at the M08E close-out". |
| OB-50 | After E1, every reader of `revoked_keys` outside the record verifier (the auth service, the mailbox caller check, the UCAN edge check, the router handshake, the mailbox poll and the mailbox pull) still refuses a listed key at once, whatever its time and reason, in both key forms it accepts today. A key listed in another master's anchor has no effect on a record of this master. | Unit and service in each crate: `crates/auth/tests/auth_service_tests.rs`, `crates/mailbox/src/caller/tests.rs`, `crates/core/src/dht_registry/revocation/tests.rs`, `crates/router/src/handshake/tests.rs`, `crates/router/src/handshake/tests/on_behalf.rs`, `crates/router/src/proxy/tests/mailbox.rs`, `crates/router/src/mailbox_pull/tests/messages.rs`. `crates/signed_record/src/revocation/tests.rs` covers the other master's anchor. |
| OB-51 | `obligation` reads, for each queued call, its delivery state and, for a deposit, its deposit proof, through the deposit status read of [The send path](#the-send-path). It copies the proof into its own data on the first read. (Changed in E0: slice names.) | E2b: `crates/router/src/proxy_outbox/queued_status/tests.rs`, `crates/router/src/proxy/tests/tracked.rs` (`a_kept_proof_checks_with_the_receiver_record_facts`, `a_delivered_receipt_is_added_to_the_kept_proof`), `crates/router/src/proxy/tests/tracked_retry.rs`, `crates/sandbox_wasm/src/host_capabilities/tests/tests_queued.rs` (`queued_status_passes_the_component_and_the_key_and_maps_every_state`), `crates/app_host_native/tests/dual_build_parity/queued.rs` (`both_builds_queue_and_read_the_same_status`), `crates/substrate/tests/mailbox_tracked_e2e.rs` (`a_tracked_call_is_deposited_with_a_proof_and_then_delivered`). E3: service test of `obligation` with a fake proxy. Files: `crates/roym_obligation/src/app/drive/tests.rs` (`a_delivered_status_copies_its_proofs_and_the_no_mailbox_fact`). |
| **Added in review round 2** | | |
| OB-52 | A confirmed claim of a deal that ends `not-formed` (for example a later confirm of another reservation is refused) is released, and the version can be claimed again. | Service: confirm a claim, fail the next confirm, claim again. Files: `crates/roym_transaction/src/app/tests/eep/claim.rs` (`refused_confirm_of_another_hold_releases_claim_with_deal_ended`). |
| OB-53 | After a known restore, a demand or split request for an EEP that was created after the backup, or for a newer version, is caught up from the version the call carries, before `eep-unknown` or `not-holder` is checked. | Service, one case each. E4b: `crates/roym_obligation/src/app/catch_up/tests.rs` (`acknowledge_catches_up_before_eep_unknown`, `demand_catches_up_before_not_holder_and_retries_unknown_anchor`). `split` shares `wire_request::admit_request` with `demand`, so it runs the same catch-up before its own checks. |
| OB-54 | A demand that the issuer's mailbox stored before the EEP's expiry, and that the issuer collects after it, is not declined with `eep-expired`. The same holds for `demand-late` and `answer_by_secs`. | Service with a controllable clock and a fake mailbox caller context. E4b: `crates/roym_obligation/src/app/demand/tests/issuer.rs`. |
| OB-55 | One deposit proof check works for every record type of [Countersigns for every record](#countersigns-for-every-record), with the destination and method of its row of the table. | Unit: one valid and one changed proof per record type. E4b: `crates/roym_core/src/eep/evidence/tests.rs`, `crates/roym_obligation/src/app/evidence/tests.rs`. |
| OB-56 | A deposit proof whose sender instance key was revoked as `retired` after the send time still verifies. One revoked as `compromised` verifies only when the `stored` time is before `effective_from_secs`. | Unit: `crates/mailbox_format/src/proof/tests/revocation.rs` (`a_retired_sender_key_counts_before_its_effective_time`, `a_compromised_sender_key_needs_a_stored_time_before_it`, `another_masters_anchor_has_no_effect_and_a_stale_one_is_unknown`). |
| OB-57 | Each caller may make at most 60 wire calls an hour, counted in its slot. Two callers in the same slot share the 60. (Changed in review round 6, P45.) | Service, with a test salt that puts two callers in one slot. Files: `crates/roym_obligation/src/app/limits/tests.rs` (`a_caller_is_refused_after_sixty_calls_in_its_slot`, `two_callers_in_one_slot_share_the_sixty`). |
| OB-58 | An issuer answers at most one holdings request per holder per hour. | Service. E4b: `crates/roym_obligation/src/app/holdings/tests.rs` (`holdings_returns_only_latest_live_versions_in_batches_and_enforces_hourly_and_holder_rules`). |
| OB-59 | Every demand that hits a coded decline gets its own signed decline, whose `answers` names that demand. At most 5 coded declines are signed per (EEP, version) per day. Past that, the demand gets an error in the direct reply and nothing is signed. (Changed in review round 3, P39.) | Service with a controllable clock: a second demand gets a decline naming it; the sixth in one day bucket gets an error only; after the bucket edge (`floor(now / 86400)` changes), the next demand is signed again. E4b: `crates/roym_obligation/src/app/demand/tests/issuer.rs`, `crates/roym_obligation/src/app/limits/tests.rs`. |
| OB-60 | Until E4b, `obligation.demand`, `obligation.split` and `obligation.holdings` are in the wire table and answer `not-built`. (Changed in E0: slice names.) | Met in E3a, then replaced: E4b built all three methods (OB-17, OB-25, OB-33), and the `not-built` answer and its test are gone. |
| OB-61 | `RegistryClient::revoke_key` and `roymctl identity revoke-key` require an `effective_from_secs` when the reason is `compromised`. The Hub has no key revoke action in M08E (OQ 21). (Changed in E0, owner decision 2026-12-07.) | Unit: `crates/core/src/dht_registry/tests.rs` (`a_revocation_entry_needs_a_time_for_a_compromise_and_no_future_time`, `adding_and_replacing_a_revocation_follows_the_stricter_rule`). `roymctl` command test: `apps/roymctl/tests/identity_revoke_key.rs`. End to end: `crates/substrate/tests/revoke_key_e2e.rs` reads the entry back with its reason and both times. |
| **Added in review round 3** | | |
| OB-62 | When the issuer is the counterparty and the deal reads `expired` on its node, its claim is not released before the quote's expiry plus 30 days. A countersigned half signed before the expiry and filed after it keeps the version locked, also when another agreement tries to claim the same version in between (that agreement gets `eep-claimed`). A `not-formed` snapshot from the writer releases at once. | Service with a controllable clock: accept, move past the expiry, try a competing claim, file the late countersign. Files: `crates/roym_obligation/src/app/drive/tests.rs` (`drive_frees_unconfirmed_claims_after_quote_expiry_plus_thirty_days`); `crates/roym_transaction/src/app/tests/eep/claim.rs` (`counterparty_late_countersign_confirms_or_sends_eep_claimed_failure`, `release_after_quote_expiry_splits_seats_and_claims_and_late_confirm_clears_marker`). |
| OB-63 | `invocation.delivery()` answers the mailbox and the stored time for a call delivered from a mailbox, and none for every other call. | E2b: `crates/router/src/mailbox_pull/tests/messages.rs` (`a_message_is_delivered_as_its_sender_and_acked_delivered` checks the mailbox DID and the claimed stored time), `crates/sandbox_wasm/src/host_capabilities/tests/tests_services.rs` (`invocation_delivery_answers_only_for_a_wire_call`), `crates/app_host_native/tests/dual_build_parity/delivery.rs` (`both_builds_answer_delivery_the_same`), `crates/roym_core/src/testing/tests.rs` (`the_test_host_reports_the_delivery_it_was_given`). |
| **Added in review round 5** | | |
| OB-64 | `obligation.drive` deletes every counter row of a bucket older than the current one, at most 500 rows per run. A row from an old bucket is gone after the next drive. | Service with a controllable clock. Files: `crates/roym_obligation/src/app/drive/tests.rs` (`the_drive_deletes_old_counter_rows_and_stops_at_five_hundred`). |
| OB-65 | Inside one hour bucket, at most 4,096 per-caller counter rows exist, one per slot, whatever the number of caller DIDs. After calls from 10,000 different callers in one bucket, a call from a new caller whose slot is under 60 is still accepted. (Changed in review round 6, P45.) | Service. Files: `crates/roym_obligation/src/app/limits/tests.rs` (`ten_thousand_callers_keep_at_most_one_slot_row_each_and_a_new_one_is_accepted`, `two_callers_in_one_slot_share_the_sixty`). |
| OB-66 | `obligation.drive` deletes an `out:`/`sent:` pair 1 day after `sent:` exists, an issuer-side demand row 30 days after its final state, and a coded decline row 30 days after its demand's `answer_by_secs`. A person's decline, an EEP version and a fence row are never deleted. A coded decline makes no `eep_log` entry. | Service with a controllable clock. E4c: `crates/roym_obligation/src/app/drive/tests/cleanup.rs` (`holder_pairs_go_a_day_after_their_send_is_final`, `issuer_pairs_go_through_gc_entries`, `issuer_demand_rows_go_thirty_days_after_their_end`, `coded_declines_go_and_records_stay`, `the_cleanup_stops_at_its_bound_and_a_failure_asks_for_no_rerun`); backup rebuild: `crates/roym_obligation/src/app/backup/tests.rs` (`the_bundle_carries_the_log_and_rebuilds_gc_entries`). |
| **Added by the owner's decisions, 2026-11-26** | | |
| OB-67 | Deploying `obligation` with no mailbox succeeds. The manifest compiler and the supervisor's plan check accept a service that lists `mailbox_methods` and has no mailbox. `roymctl app deploy` prints one warning for each such public service. A service with a mailbox gets no warning. An explicit `auto` that finds no mailbox still fails. `roymctl svc deploy --mailbox-method` without `--mailbox` is still refused. (Changed in review round 6, P44.) | Compiler unit test: such an app compiles (the test that expects the refusal is changed); supervisor plan check test; `roymctl app deploy` test with and without a mailbox. Files: `crates/app_orchestration/src/compiler/tests/member_settings.rs` (`mailbox_methods_without_a_mailbox_compile`); `crates/app_supervisor/src/service/tests/member_settings.rs` (`submit_accepts_mailbox_methods_without_a_mailbox`); `apps/roymctl/src/commands/app/tests/settings.rs` (`a_public_service_with_mailbox_methods_and_no_mailbox_warns_once`). |
| OB-68 | A demand to an issuer whose record names no mailbox is retried by the holder's outbox until its `answer_by_secs`, past the attempt budget, and is handled when it gets through. One that never gets through ends `unanswered` with the level "could not reach the issuer". (Changed in E0: slice names.) | E2b: `crates/router/src/proxy/tests/tracked_retry.rs` (`retry_until_defers_past_the_budget_then_delivers`, `without_retry_until_the_attempt_budget_ends_the_call`, `a_retry_time_already_passed_ends_the_call_without_an_attempt`, `a_parked_row_keeps_waiting_for_its_receipt_past_the_time`). E4b: two-node, with the issuer offline longer than the attempt budget and back before `answer_by_secs`, and once not back. E4b: `crates/substrate/tests/roym_eep_demand_e2e.rs` (both cases), `crates/roym_core/src/eep/requests/tests.rs` (the level). |
| OB-69 | When the last call to an issuer that read a record got `receiver_mailbox` = `none`, the holder's Hub shows the no-mailbox warning on that issuer's EEPs and on the demand screen. A later call with `unknown` leaves the shown state as it was; with only `unknown` values, no warning shows. The state is the row `mailbox_of:<issuer>`, so the warning stays when the holder has made no call to the issuer for longer than the router keeps its status rows. (Changed in review round 6, P47, and round 7, P48; slice names in E0.) | Service with a fake deposit status read, one case per value, one for `none` then `unknown`, and one where the status rows are gone and the warning stays; Hub. E2b: `crates/router/src/proxy/tests/tracked.rs` (`the_resolved_record_decides_the_receiver_mailbox_value`, `a_failed_lookup_and_a_same_node_receiver_read_unknown`) and `crates/router/src/net_iroh/tests.rs` (`a_peer_without_a_mailbox_and_no_substrate_record_learns_no_mailbox`). Files: `crates/roym_obligation/src/app/drive/tests.rs` (`a_delivered_status_copies_its_proofs_and_the_no_mailbox_fact`, `an_unknown_mailbox_writes_nothing_and_keeps_the_older_fact`, `a_missing_status_after_a_non_final_state_re_enqueues_the_same_call`); the Hub warning: `crates/roym_web/ui/src/screens/wallet.test.ts` (`renderWallet`). E4b: `crates/router/src/proxy/tests/tracked.rs` (the probe records the mailbox it resolved), `crates/roym_web/ui/src/screens/wallet.test.ts` (the demand warning), `crates/substrate/tests/roym_eep_demand_mailbox_e2e.rs`. |
| OB-70 | After the issuer redeploys without its mailbox, a deposit proof made while its record named the mailbox still verifies, and the next call to the issuer goes direct. A demand that was waiting in the dropped mailbox gets an `expired` receipt, is retried directly until `answer_by_secs`, and when it gets through reads "received by the issuer's node, no proof". When it does not, it reads "stored, never collected". (Changed in review round 6, P46.) | Unit for the proof and for the order of levels; three-node: deposit, drop the mailbox, bring both nodes online, check the level; and once with the issuer kept offline. E4b: `crates/roym_obligation/src/app/evidence/tests.rs`, `crates/roym_obligation/src/app/demand/tests/send.rs` (the levels), `crates/substrate/tests/roym_eep_demand_mailbox_e2e.rs`. |
| OB-71 | An EEP's version 1 carries `transferable` from its `eep-issue` commitment. The Hub's quote form sets it to `true` unless the issuer clears it. A split part copies its parent's value, and every other version keeps it: in M08E a version with another value than its prior is refused. The quote card and the wallet show "not transferable" when it is `false`. (New, open question 23.) | Unit (`quote.set` and `verify_quote` with and without the field; the version rule); service test of issue and split; Hub. Files: `crates/roym_core/src/eep/tests.rs` (`a_chain_step_holds_the_link_and_the_unchanged_facts`); `crates/roym_obligation/src/app/issue/tests.rs` (`the_issue_carries_the_derived_id_and_the_cause`); the commitment part is `crates/roym_core/src/deal/tests/eep.rs`; the Hub parts are `crates/roym_web/ui/src/cards/templates/templates.test.ts` (`a quote with an eep-issue commitment`) and `crates/roym_web/ui/src/screens/quote_terms.test.ts` (`buildDealTerms with an EEP line`). |
| **Added in H0 for M08H: transfer (H1)** | | |
| OB-72 | A passes an EEP to B in an agreement, with all three nodes online. I's node reissues it. B holds version v+1. The commitment reads `reissued` on A's and B's nodes. Nobody acts after the agreement forms. (VX-25) | Three-node. |
| OB-73 | The same with I offline: the request waits in I's mailbox, and B holds v+1 after I comes back. When I has no mailbox, the request waits in B's outbox. (VX-25) | Three-node with a mailbox; three-node without one. |
| OB-74 | I's node accepts a reissue request only when: I signed the version; the version's holder signed the endorsement; the endorsement's `to_did` or `from_did` signed the request; all name one version; the end date is at most 30 days after the endorsement's signing time; the request carries every refusal that the endorsement names, each signed by I for another endorsement of this version; and both keys are good at the signing time. Any other request gets an error only: no record, no row, the junk counter grows. If an anchor cannot be read, the answer is `retry-later` and nothing is stored. (VX-25. Changed in review rounds 10, P51, and 11, P68 and P69.) | Unit: one case per rule, with a random refusal id, a missing refusal, and a refusal by another signer or for another version. Service: no row after each refused call. `eep::transfer::tests::check_endorsement_accepts_a_good_record_and_refuses_each_bad_field`, `transfer::tests::admission::admission_refusals_store_no_row_and_grow_the_junk_counter`. |
| OB-75 | A reissued version keeps the EEP id, issuer, currency, face value, `transferable` and `home_exchange`. Its expiry is the same, or later by the days that the request waited, at most 30. Its holder is B, and its cause names the endorsement. A chain step with another change is refused. `transferred` with the same holder is refused. (VX-25. Changed in review round 10, P54.) | Unit: `eep.rs` table. `eep::transfer::tests::a_chain_step_follows_its_cause`, `a_closed_version_cannot_be_endorsed_or_extended_except_by_reinstatement`; `transfer::tests::whole_transfer_reissues_and_both_accept`. |
| OB-76 | B's node accepts v+1 only when it names an endorsement in one of its `take:` rows. It does not need earlier versions. B acknowledges v+1. A stores v+1 and does not acknowledge it. (VX-25. Changed in review round 10, P51.) | Service on B's node and on A's node. `transfer::tests::whole_transfer_reissues_and_both_accept`; `transfer::tests::security::a_version_for_another_holder_is_not_taken_by_a_take_or_a_lock`. |
| OB-77 | After the reissue, A's node does not treat the EEP as held: not in the live list, limit, demand, split, return, or statement position. When B passes it back, A holds v+2. (VX-25) | Service, one case for each reader; unit for the positions. `transfer::tests::extra::restore_asks_issuer_first_and_holdings_answers_with_the_new_version`, `partial_transfer_gives_a_its_closing_and_part_and_the_logs_record_the_events`; `HeldRow::is_mine` tests. |
| OB-78 | A's node signs a second endorsement of a version only when it holds I's signed refusal of each earlier one, also after an endorsement has ended by its date. The new endorsement names them all. While the lock holds, the node refuses another endorsement, a return, a demand, a split and a request to make it transferable, with `eep-being-passed`. The lock is refused while a demand, a split request, a request to make it transferable or a return is open. (VX-26. Changed in review rounds 10, P49, and 11, P67.) | Service on A's node. `transfer::tests::unlock_and_endorse_race_and_the_lock_ends_after_its_date`, `a_returning_row_blocks_a_lock_until_the_deal_unlocks`; `transfer::tests::recovery::a_refusal_after_the_end_date_is_stored_and_a_new_lock_names_it`; `transfer::tests::security::a_split_with_no_answer_stops_blocking_after_seven_days`. |
| OB-79 | Two people hold endorsements of one version. I's node reissues only the first valid request it processes. The other gets a signed refusal `double-spend` that holds A's other endorsement and I's version that answered it. (VX-26. Changed in review round 10, P53.) | Service: both orders, and two requests at the same time. Three or more nodes: one run with two receivers. `transfer::tests::a_double_spend_gets_one_signed_refusal_for_both_requests`; `transfer::tests::security::a_missing_winner_answer_falls_back_to_eep_claimed_with_the_next_version`. |
| OB-80 | `eep.double-spend-proof` accepts only two different `eep-endorsement` records of one holder for one version. It works on any node, with no data from I. When I used one of them, the other one is a double spend at any later time. When I used none, both must have been in force at one time. It refuses: different versions; different signers; the same record twice; an endorsement with an acknowledgement, a demand or a split request; and a pair where one names I's refusal of the other. A named refusal that the caller does not send gives the error `refusal-missing`. (VX-26. Changed in review rounds 10, P49, and 11, P67 and P69.) | Unit: one case per rule, with a second endorsement two months after the used one. Service. `eep::double_spend::tests::a_pair_in_force_at_one_time_is_a_proof`, `same_record_twice_is_refused`, `different_versions_and_signers_are_refused`, `a_non_endorsement_is_refused`, `two_months_apart_without_a_used_is_not_at_one_time`, `a_used_version_has_no_time_rule`, `a_named_refusal_must_be_supplied_and_must_not_answer_the_other`, `a_pair_where_one_names_a_refusal_of_the_other_is_refused`, `endorsements_signed_by_another_key_are_not_endorsements`, `a_named_refusal_must_be_signed_by_the_issuer_and_name_the_version`, `a_used_version_must_be_signed_by_the_issuer_and_follow_the_endorsement`. |
| OB-81 | **Reference code only.** The refusal reason type has exactly the four allowed values `double-spend`, `eep-claimed`, `eep-expired`, `eep-not-transferable`, and two values that are no allowed reasons: `version-unknown`, which always counts against I, and `endorsement-ended`, which counts against nobody. The reissue code returns a reissue, a signed refusal, `retry-later`, or an error. It never refuses because of who B is or how many EEPs B holds. (VX-27, AG-26 (a). Changed in review rounds 10, P56, and 12, P79.) | Unit: the type and the table of the design. Service: B with 64 live EEPs of I still gets a reissue. `eep::transfer::tests::refusal_reasons_split_into_allowed_and_not`, `refusal_answers_naming_and_version_rules`; `reissue::tests::the_reissue_table_has_one_rule_per_row`; `transfer::tests::security::a_repeated_partial_answer_sends_b_only_its_part_and_b_takes_only_that_part`. The 64-live-EEP service case is a backlog row. |
| OB-82 | On the writer's node, an `eep-transfer` ends `refused` only with I's signed refusal that answers this endorsement and has a known reason. An unsigned refusal, an unknown reason, a refusal of another version, a refusal that names another endorsement, or a refusal of an endorsement that does not count (OB-91) changes nothing. (AG-26 (b). Changed in review rounds 10, P49, and 11, P68 and P70.) | Unit: `crates/roym_core/src/deal/transition/tests/transfer.rs` (`eep_transfer_table_covers_every_state_and_event`). Service on the writer's node is in the deferred part 2 service list. |
| OB-83 | The arrival of the request decides the expiry: the mailbox's stored time, the time of the direct call, or the stored time of a good `first_deposit`. A request that arrived before the expiry is reissued also when I signs later, and the waiting days are added to the expiry. A request that arrived after the expiry gets `eep-expired`, signed 7 days later. When a second request for the same endorsement was in time, it is reissued, also when I read the late one first. A reissue after `valid_until_secs` never happens. (OQ 36, as OB-54. Changed in review rounds 10, P54, and 11, P71 and P72.) | Service with a moved clock: waited one hour; waited 10 days, with a real mailbox that drops the first deposit on day 7; a changed deposit proof; two requests, the late one read first; once with no mailbox. `eep::transfer::tests::reissued_expiry_adds_a_long_wait_or_an_overdue_request`; `transfer::tests::security::a_proof_for_another_destination_or_before_the_endorsement_is_ignored`; `transfer::tests::extra::a_late_request_waits_seven_days_then_gets_eep_expired`, `next_calls_follow_the_waiting_times_and_keep_the_first_deposit`. |
| OB-84 | The same request, or a new request of A or B for the same endorsement, gets the same answer, and I signs nothing new. I signs one refusal of a used version and sends the same record to every later loser. A refusal of one endorsement never answers another endorsement: after an open claim is released, a new endorsement is reissued, also when it leaves the old refusal out. (VX-28. Changed in review rounds 10, P53 and P58, and 11, P70.) | Service. `transfer::tests::extra::a_repeat_answer_is_sent_again_and_ask_again_starts_at_call_one`; `transfer::tests::security::a_repeat_of_a_pending_answer_is_retry_later_and_queues_nothing`, `a_repeated_partial_answer_sends_b_only_its_part_and_b_takes_only_that_part`; `transfer::tests::recovery::a_version_refusal_answers_every_waiting_take_and_every_lock_round`. |
| OB-85 | I's node stops after each write of a reissue, of a partial transfer and of a refusal. After a restart there is one answer, and both A and B receive it. The same for a stop on A's node (after signing, after storing) and on B's node. (VX-28. Changed in review round 10, P50 and P58.) | Service with a fault after each write; one test for each row of the restart table. `transfer::tests::crash::a_whole_reissue_survives_a_stop_after_any_write`, `a_partial_reissue_survives_a_stop_after_any_write`, `a_version_refusal_survives_a_stop_after_any_write`, `an_answer_refusal_survives_a_stop_after_any_write`; `transfer::tests::admission::two_drives_at_one_time_leave_one_answer_and_one_version`; `transfer::tests::admission::deleting_an_outbox_index_keeps_the_row_that_has_its_out_row`. |
| OB-86 | A transfer and a redemption claim of one version race. Exactly one wins, in both orders. When the claim wins, B gets `eep-claimed`. When the transfer wins, the claim is refused. The same for a split. No order leaves a request with no answer. (VX-26, VX-27) | Service: both orders for each pair. `transfer::tests::security::a_missing_winner_answer_falls_back_to_eep_claimed_with_the_next_version`; `reissue::tests::the_reissue_table_has_one_rule_per_row`. |
| OB-87 | An open demand of A for a version that is reissued gets the coded decline `version-superseded`. It never reads "no answer". (OB-18) | Service. `transfer::tests::recovery::a_decline_cap_leaves_the_demand_open_and_it_is_declined_the_next_day`. |
| OB-88 | An endorsement counts only for the version that it names. When a later version exists (for example after a reinstatement), the answer is `eep-claimed` with the id of that version, and A can pass the later version in a new deal. (VX-27. Changed in review round 10, P53: before, an endorsement of v could count for a later version.) | Service. `transfer::tests::security::a_missing_winner_answer_falls_back_to_eep_claimed_with_the_next_version`; `reissue::tests::the_reissue_table_has_one_rule_per_row`. |
| OB-89 | The states of `eep-transfer` follow the table: events in any order, `awaited-ended`, and the two `tick` reasons. (AG-4. Changed in review round 10, P55.) | Unit: `deal/transition.rs` table. |
| OB-90 | `agreement.cancel` is refused with `eep-transfer-started` when the counterparty may already have endorsed. A transfer with an unsettled `after` list does not stop a cancel. (AG-4; as open question 18) | Service. |
| OB-91 | A's node endorses at once when `after` is empty. Otherwise it waits until each named commitment is settled. It signs no endorsement for a commitment that is final. An endorsement counts only with the end date of the rule. With another end date, or when it comes too late to a running node, the commitment stays `promised` and ends `not-endorsed`. The late mark needs 24 hours of running time of B's node, counted after the endorsement is 7 days late. So when B's node was off and the card comes soon after its start, A is not blamed. (OQ 25, OQ 27. Changed in review rounds 10, P51, 11, P68, and 12, P81.) | Unit: the end date on both nodes, with a 60-second difference. Service: an end date one second after the signature; a card held back until day 29, with B's node always on and with it on for 8 hours a day; a card sent on day 0 with B's node off until day 26; once with A and once with B as the writer. |
| OB-92 | B's node checks the version in the quote (I's signature, keys, holder = A, amount, currency, expiry, `transferable`) and the earlier refusals before it signs. Later it checks that the endorsement matches the quote, with its end date and its refusals. A's node refuses to quote a version that is not held live, not transferable, in use, or that waits for I's answer. It refuses a quote that does not hold every refusal that A has for this version, also when the refusal came after the quote was made. Then no deal is formed. Neither party is I. (VX-25. Changed in review rounds 10, P49, 11, P68, and 12, P80.) | Service on each node, one case per check, and an old quote once with A as its author and once with B; Hub: Accept is off until the check is done. |
| OB-93 | A passes ₹200 of a ₹300 EEP. I closes v and signs two EEPs, ₹200 for B and ₹100 for A, in one write. The sum is equal. Each part keeps `transferable` and `home_exchange`. Afterwards, also after "Ask again", B holds its part, and A holds its part and the closed version. A part under one major unit is refused before signing. (VX-25, OB-25. Changed in review round 10, P50.) | Unit; service on all three nodes; one multi-node run; story 82. `transfer::tests::partial_transfer_closes_and_signs_two_parts`; `transfer::tests::extra::partial_transfer_gives_a_its_closing_and_part_and_the_logs_record_the_events`; `transfer::tests::security::a_repeated_partial_answer_sends_b_only_its_part_and_b_takes_only_that_part`. |
| OB-94 | A makes 20 endorsements of one version to 20 keys, and all ask before the real loser. The loser still gets the signed refusal on its first try. I signed one refusal. (VX-26. Changed in review round 10, P53: the old row tested a limit of 5 refusals a day, which is gone.) | Service. `transfer::tests::a_double_spend_gets_one_signed_refusal_for_both_requests`. The 20-loser service case is a backlog row. |
| OB-95 | After a known restore, I's node reissues v again to C. It records a fork when B shows its v+1 in any call: an acknowledgement, a demand or a split request. A demand or a split request gets a signed decline `version-unknown`. An acknowledgement gets no signed answer. Both versions are valid claims and both count in the total. (VX-24. Changed in review round 10, P56.) | Service. `transfer::tests::extra::a_forks_reissue_request_gets_version_unknown_and_records_the_fork`. |
| OB-96 | Every version carries `home_exchange`, set in version 1 from the issuing deal and copied by every later version and part. B's node compares a demand quote with it. When the two differ, the Hub warns as RP-45 says. (RP-45, OQ 30) | Unit; service; Hub. `eep::tests::check_issued_version_refuses_each_wrong_fact`; `eep::transfer::tests::a_chain_step_follows_its_cause`. |
| OB-97 | The records of a transfer show only what the privacy table says. Of the deal between A and B, I's node receives the two ids and the part that B gets, and no other term. (OQ 35. Changed in review round 10, P65.) | Service: the exact fields of each call. The exact-field service case is a backlog row. |
| OB-98 | Before A's node signs an endorsement, it uses its own card from the conversation when one exists. An imported lock still holds. (As OB-22) | Service with an old backup. `transfer::tests::unlock_and_endorse_race_and_the_lock_ends_after_its_date`; the card lookup is part 2. |
| OB-99 | The Hub shows each state of the wallet and the agreement panel, the refusal reasons in plain words, and "Ask again" for A and for B. (AG-26, VX-27. Changed in review round 10, P51.) | Hub. |
| OB-100 | The three-source view opens for the **issuer** from the quote card, the agreement panel and a held EEP. `home_exchange` is never used as the place where the reader found the person. (New; it uses the view of [roym-reputation](../roym-reputation/change.md)) | Hub: `view_places.test.ts`. |
| OB-101 | The event log and the statement show a transfer on all three nodes. At the end of a period the positions name B and not A. (OB-34, OB-35) | Service; unit. `transfer::tests::extra::partial_transfer_gives_a_its_closing_and_part_and_the_logs_record_the_events`; period positions are a backlog row. |
| **Added in H0 for M08H: bundles, swaps, later changes (H2)** | | |
| OB-102 | One agreement gives three EEPs of two issuers. One is refused as a double spend. The other two are reissued, and the deal shows each result. (VX-29) | Service for the states; multi-node with two issuers. |
| OB-103 | `limit.check` warns for the issuer of one transfer (H1) and for each issuer in a bundle (H2). It counts EEPs on their way in. It never blocks. (VX-19. Changed in review round 10, P64.) | Service; Hub. `transfer::tests::extra::limit_check_counts_an_eep_that_is_on_its_way_in`. |
| OB-104 | When every `eep-transfer` that a commitment of the other party names in `after` is final and none is `reissued`, that commitment becomes `cancelled`, `transfer-not-done`. This holds for `refused`, `cancelled` and `ended-unconfirmed` in any mix. It does not hold when one is `reissued`, when the commitment was already claimed as paid, or when its giver is the same person. (VX-29, OQ 25. Changed in review round 10, P63.) | Unit: transition table. Service. |
| OB-105 | A swap is two transfers, and the second names the first in `after`. The second holder's node endorses only after the first transfer is `reissued`. When the first ends in another way, the second is `cancelled` and its giver keeps its EEP. (OQ 32 option B; the overview's "Netting". Changed in review round 10, P52.) | Unit; service; multi-node with two issuers, and once with one issuer for both EEPs. |
| OB-106 | **Not built.** The owner chose OQ 32 option B (2027-01-01), so there is no swap record. OB-105 covers swaps. The row stays, so that no number is used twice. (Changed in review rounds 10 and 11, P78.) | None. |
| OB-107 | The holder asks to make an EEP transferable. Yes: a new version with the same holder and `transferable: true`. No: a signed decline. No answer changes nothing. The value never goes from `true` to `false`. (OQ 23, OQ 28) | Unit; service; Hub. |
| OB-108 | I settles a fork: the holder of the version in the fork row gets one new EEP, a repeat makes no second one, and I's total does not change. When that holder's address is not known, the new EEP goes out with its next request. The fork stays visible. (VX-24. Changed in review round 10, P61.) | Service, once with a fork found from an acknowledgement; Hub. |
| **Added in H0 for M08H: trade listings and evidence (H3)** | | |
| OB-109 | An `eep` entry can name up to 8 issuers and up to 8 categories. Two entries fit when one of them names neither, or they share an issuer, or their categories fit. Browse, search and want matching agree, for the entry and for the `eep` block. The SQL filter never leaves out a row that the evaluator accepts. An issuer that is not a strict `did:key` is refused. (OQ 33, changed 2027-01-02; review round 14, P83, P86 to P88) | Unit: one table used by all three, with the SQL filter compared to the evaluator. It has cases with empty lists, with only issuers, with only categories, with both, and with a group and its child. |
| OB-110 | An offering of an EEP and a want for EEPs match by issuer or category, and by area, currency, face value range and expiry. An offering of an expired EEP is in no answer. The category `eep` and the `eep` block are only valid together, so a want for a service never matches an offering of an EEP. A busy exchange loses no match because of EEPs of other trades. The Hub shows the category and the area as the seller's word. (OQ 33, changed 2027-01-02; review round 14, P82, P83, P89 to P92) | Unit; service on the exchange, with more EEP offerings and more EEP wants of other trades than the read limits; Hub; demo story 84. |
| OB-111 | A published offering of an EEP holds no EEP id, version or record id. "Agree as listed" is off for it. (OQ 33) | Unit; Hub. |
| OB-112 | B, with no deal with I, publishes a signed decline of its demand at the exchange that the version names. It is refused at another exchange, when the version names none, and when neither I nor B has a publication there. A demand with no answer and an opinion are refused. (RP-4 to RP-6) | Unit: the checks. Service on the exchange. Multi-node. |
| OB-113 | B publishes a double spend by A in the deal of A and B. The exchange runs the check of OB-80 and shows it about A, also when A's first endorsement had ended long before. When the check fails, the record is refused. A refusal whose reason does not hold goes into a record about I, with the held version as its basis. (RP-6, RP-32. Changed in review rounds 10, P49, and 11, P67.) | Unit; service. |
| OB-114 | No screen or field for an EEP in trade shows a yield, a gain, a price history or a ranking of issuers. (The overview's non-goals) | Review; a Hub test of the strings. |
| **Added in review round 10 (the slice is named in each row)** | | |
| OB-115 | A's lock ends in each of these cases: B never pays, so A never endorses; B's node never asks; A never gets I's answer; I answers `version-unknown`. After the end, A can demand, return or split the EEP. A can pass it again only with I's answer about the earlier endorsement, for example `endorsement-ended`. After an endorsement, the lock never ends before `valid_until_secs` plus one day, unless a refusal answers the endorsement. (H1. VX-26; P51, P67) | Service with a moved clock, one case each; and once where I did reissue and its answer was lost. `transfer::tests::unlock_and_endorse_race_and_the_lock_ends_after_its_date`; `transfer::tests::recovery::a_refusal_after_the_end_date_is_stored_and_a_new_lock_names_it`. |
| OB-116 | When A has no answer 7 days after its endorsement, A's node asks I for the same endorsement. I reissues to B. A sends the version to B as a card, and B's node accepts it. (H1. VX-25; P51) | Service; multi-node with B offline. `transfer::tests::extra::a_holders_own_request_starts_seven_days_after_the_endorsement`. |
| OB-117 | I decides `eep-claimed`, and the claim is released before the drive signs. The refusal is still signed and sent. A second request for the same endorsement at the same time gets no reissue. When a reissue is stopped by the end of the endorsement, its claim round is released. (H1. VX-28; P58) | Service, both orders. `transfer::tests::crash::a_version_refusal_survives_a_stop_after_any_write`; `transfer::tests::recovery::a_version_refusal_answers_every_waiting_take_and_every_lock_round`; `reissue::tests::the_reissue_table_has_one_rule_per_row`. |
| OB-118 | A restores a backup from before a transfer. A's node refuses to endorse the version with `ask-issuer-first`. It asks I with the list of its versions, gets v+1 that names B, and no longer shows the EEP as held. After a partial transfer it also gets its own part. A version that A still holds can be passed after I's answer. For a listed version that I does not know, A gets a signed `version-unknown`, and then A can pass it. A requester that I does not know gets no signed record. (H1. VX-26; P57, P73) | Service with an old backup of A, and once of I. `transfer::tests::extra::restore_asks_issuer_first_and_holdings_answers_with_the_new_version`, `a_holder_who_lost_its_rows_gets_a_part_back_with_a_holdings_request`; `transfer::tests::recovery::a_holdings_answer_marks_each_entry_on_its_own`, `sixty_five_live_versions_take_two_holdings_requests_one_hour_apart`. |
| OB-119 | The first holder's node and the writer refuse a version 1 whose `home_exchange` is not the deal's, also when one of the two is `null`. Before B accepts an EEP with `null`, the Hub says that B cannot publish a report about this issuer. (H1. RP-45; P59) | Unit; service on the holder's node and on the writer's node; Hub. `eep::tests::check_issued_version_refuses_each_wrong_fact`. |
| OB-120 | The track ends follow the table. When I is silent, B's payment that names the transfer does not end before the transfer. When B never pays, A's transfer that waits for the payment ends `cancelled`, `awaited-not-settled`. In the chain "EEP, then payment, then lesson", each one ends at least 7 days after the one before. (H1. AG-4; P55, P75) | Unit: a table with chains of `after`. Service with a moved clock. |
| OB-121 | I signs at most 5 reissues a day for one EEP. The sixth request gets `retry-later`, and is reissued on a later day. A part starts with the count of its parent on that day. An EEP that was cut off on an earlier day is not delayed. (H1. OQ 37; P62) | Service with a moved clock. `transfer::tests::extra::the_sixth_reissue_of_one_eep_in_a_day_gets_retry_later`. |
| OB-122 | For each end of a transfer, the reputation view shows the line of the table, about the person that the table names. `eep-claimed`, `endorsement-ended`, `no-answer-seen`, `cancelled`, and a `double-spend` that holds with no proof count against nobody. (H3. RP-32; P55, P76) | Unit: one table. Hub. |
| OB-123 | With the basis "held version", the exchange refuses a decline with another code than the table allows (`decline-not-evidence`). So a former holder cannot publish `version-superseded` as a complaint. Before a double spend is published, the Hub tells the publisher that the report names another person. (H3. RP-6; P60) | Unit; service on the exchange; Hub. |
| **Added after review round 11** | | |
| OB-124 | A holder whose node lost its held rows after a split gets every live part back with a holdings request, also after a partial transfer. A part that answers no request of this node is still dropped. (H1. OB-33; P73) | Service on the holder's node: one split and one partial transfer. Two-node: the holdings recovery test with a split. `transfer::tests::extra::a_holder_who_lost_its_rows_gets_a_part_back_with_a_holdings_request`; `transfer::tests::recovery::a_holdings_answer_marks_each_entry_on_its_own`, `a_holdings_decline_acknowledgement_uses_the_issuer_address`. |
| OB-125 | A signs two endorsements with a key, and then revokes this key as compromised from a time before the signatures. The double-spend proof still counts, because B's reissue request, or the mailbox's stored time, is a countersign for B's endorsement, and I's version is one for the other. Without any countersign the proof fails. A's own request is no countersign. (H1; the evidence part in H3. VX-26, OB-49; P74) | Unit; service on the exchange. `eep::double_spend::tests::a_pair_where_one_names_a_refusal_of_the_other_is_refused`, `a_used_version_has_no_time_rule`, `endorsements_signed_by_another_key_are_not_endorsements`; `transfer::tests::countersign::an_endorsement_saved_by_a_request_a_mailbox_or_a_version_counts_after_key_compromise`, `a_proof_of_another_call_does_not_save_a_compromised_endorsement`, `a_proof_with_another_destination_or_before_the_endorsement_is_not_a_countersign`. |
| OB-126 | A holder shows a held EEP to one person in a direct chat. The other person's node checks it, and its quote form offers it as an EEP that the sender gives. So one person can write the quote of a swap. Showing an EEP passes nothing and locks nothing. (H2. Review round 14, P84) | Unit; service, with one case for each check; two-node; Hub; demo stories 83 and 84. |

## Design

### Facts checked in the code

These facts were checked on `main` at `c0aac765` (2026-12-07); first checked at `933fb399` (2026-11-26). Each row names the function or constant, so that it stays useful when lines move.

| Fact | Where |
| --- | --- |
| Roym records are verified with no revocation source, so revocation status is always `unknown`. | `VerifyOptions::new` uses `EmptyRevocations` (`crates/signed_record/src/verify.rs`); every Roym caller, for example `crates/roym_core/src/transaction.rs`, `payment.rs`, `verdict.rs` |
| If a revocation source is given, a revoked signing key or issuer fails every record, with no time. | `verify` (`check_did` on the signer and on the issuer) in `crates/signed_record/src/verify.rs` |
| The verifier checks that the record's signer-written `issued_at_secs` is inside the delegation certificate's own window. `verify_chain_at` uses the current time only to refuse a certificate issued in the future. | `verify` in `crates/signed_record/src/verify.rs`; `verify_chain_at` in `crates/identity/src/delegation.rs` |
| A person's revoked keys are a list of DIDs in the master anchor, a pkarr record signed by the master. There is no time and no reason per entry. | `MasterAnchorPayload.revoked_keys` (`crates/core/src/dht_registry/master_anchor.rs`); `RegistryClient::revoke_key` (`client.rs`) |
| No WIT interface lets a guest read a master anchor. | `crates/wit_interfaces/wit/` (no anchor or revocation function) |
| The mailbox signs a `stored` receipt with its node key, whose `did:key` is the mailbox DID. A `delivered` receipt, and a `rejected` one for a sender fault, is signed by the receiver's instance key. | `Receipt`, `sign`, `StoredFacts` and `Receipt::sign_stored` (`crates/mailbox_format/src/receipt.rs`, `stored.rs`) |
| The message hash a receipt names is computed from the plaintext message statement by the sender and the receiver. The mailbox sees only the sealed bytes. | `message_hash`, `seal_unchecked`, `check_signature` (`crates/mailbox_format/src/message.rs`); `Deposit` (`deposit.rs`) |
| Sealing uses HPKE (X25519, HKDF-SHA256, AES-256-GCM) with a fresh random ephemeral key. For a deposit proof, a seeded seal derives the ephemeral key from a random 32-byte seal seed through HKDF-SHA256. `hpke` 0.15.2 (in `Cargo.lock`) has `single_shot_seal_with_rng`, which takes the random source as an argument. Its `danger` module has only streaming encryption. | `seal_to` and `seal_to_seeded` (`crates/mailbox_format/src/crypto.rs`); `SeedRng` (`seed.rs`); the cached `hpke-0.15.2/src/single_shot.rs` |
| A sealed message is at most 64 KiB. An open mailbox keeps a message at most 7 days; a dedicated one at most 30 days. | `MAX_SEALED_BYTES`, `OPEN_MAX_TTL_SECS`, `DEDICATED_MAX_TTL_SECS` (`crates/mailbox_format/src/lib.rs`) |
| A message delivered from a mailbox reaches the service with the sender's member master as a verified caller, and no on-behalf proof. | Service mailbox change, `D-C6-6` |
| Mailbox eligibility is per WIT method (`<interface>#<method>`). Every Roym service exports one `invoke` method that carries the JSON method name inside. So eligibility covers all of a Roym service's JSON methods at once, and the admission table is the real gate (from reading, not run). | `mailbox_methods` (service mailbox change, `D-C6-5`); `crates/roym_transaction/wit/world.wit` |
| `admit::admit` takes a table of wire-reachable methods (`Open` or `VerifiedOnly`). A verified caller's DID names the calling service, never a person. | `crates/roym_core/src/admit.rs`; the tables today are `WIRE_REACHABLE` in `crates/roym_directory/src/api.rs` and in `crates/roym_catalog/src/api.rs` |
| The Roym app has seven services. `transaction` depends on `conversation`, `scheduling` and `catalog`, and has a wake every 30 seconds. | `services::ALL` (`crates/roym_core/src/services.rs`); `crates/roym_core/app/roym.toml` |
| The commitment model has no EEP kinds yet. A commitment's `eep` field exists, and the validator refuses any value but `null`. A quote answers an `Enquiry` or a `Want`. | `ResourceKind`, `CommitmentKind`, `Commitment.eep`, `DealError::EepField`, `Answers` (`crates/roym_core/src/deal.rs`) |
| The card table has ten types. Widgets and widget answers are chat messages, not cards. | `CARD_TYPES` (`crates/roym_core/src/card.rs`); agreements change |
| A unique insert is `AppDataLayer::create`: all rows or none, on one collection of one service, at most 200 rows. | `create` (`crates/wit_interfaces/wit/data-layer/data-layer.wit`); `MAX_BATCH_SIZE` (`crates/data_db/src/sqlite.rs`) |
| The scheduling extension's seat claim never deletes a row. Each state change is a unique insert, and a freed seat is taken again in a new round (`seat:<slot>:<seat>:<round>`). | `crates/roym_scheduling/src/app/reservation.rs`, `reservation/rows.rs` |
| A backup bundle's manifest is signed by the person as a `bundle-manifest` record. | `Bundle.manifest_signature` (`crates/roym_core/src/backup.rs`) |
| A profile and an offering each carry the owner's `conversation_address`, signed. | `ProfilePayload` (`crates/roym_core/src/person.rs`); `IntentPayload` (`crates/roym_core/src/intent.rs`) |
| *Added in review round 1:* | |
| The receiver's open check has two parts: `check_signature` (the key the certificate names signed the message) and `check_sender` (the certificate at the send time, and the send time against the receiver's clock, the time-to-live and the skew). `BadCertificate` and `TooOld` are not sender faults, so no signed receipt says the message was refused. | `check_signature`, `check_sender` (`crates/mailbox_format/src/message.rs`); `RejectCode::is_sender_fault` (`receipt.rs`) |
| Only a queued call can be deposited: `proxy.enqueue`, or a Conversation `deliver`. A synchronous `call` never deposits. The guest that enqueues never sees the result. The router keeps only the mailbox and the `SentDeposit` of a deposit, no sealed bytes, and its poll returns only a state. Each new deposit is sealed again, with a new deposit id. (Changed in E2b: a tracked call does see the result, through `proxy.queued-status`; the router keeps a deposit proof for each of its deposits and reads the mailbox's signed `stored` receipt; the poll returns that receipt too.) | Service mailbox change, open question on eligibility; `enqueue` (`crates/wit_interfaces/wit/proxy/proxy.wit`); `DepositContext` (`crates/router/src/proxy/mailbox.rs`); the poll states (`mailbox/poll.rs`); `seal` (`message.rs`) |
| `revoked_keys` is read as a list of strings by the auth service (the `did:key` form and the hex public key), the mailbox caller check and the UCAN edge check, and is written by `RegistryClient::revoke_key` and the supervisor's `revoke-instance`. `RevocationSource::check_did` takes no master DID, and `RevocationSet` is one flat set of DIDs. | `crates/auth/src/service.rs`; `crates/mailbox/src/caller.rs`; `crates/core/src/dht_registry/revocation.rs`, `client.rs`; `revoke-instance` (`crates/wit_interfaces/wit/supervisor/supervisor.wit`); `crates/signed_record/src/verify.rs` |
| An offering's price (`Price`) has one of four models, `fixed`, `per-hour`, `per-unit`, `quote-only`, and its amount is optional. An offering with variants gives each variant its own amount, and its `price.amount_minor` is the lowest one. | `PaymentModel` (`crates/roym_core/src/intent.rs`); `Price` (`intent/price.rs`); `Variant` and the "from" price rule (`intent/variants.rs`) |
| `hpke` 0.15.2 takes a random source of `rand_core` 0.10 (0.10.1 is in `Cargo.lock`). The workspace's `rand` 0.9 uses `rand_core` 0.9. | `single_shot_seal_with_rng` (cached `hpke-0.15.2`); workspace `Cargo.toml` |
| A queued call to a receiver with no mailbox ends after the outbox's attempt budget: 54 attempts, with a backoff that grows from 100 ms to at most 15 minutes, so about 10 hours. Only a call to a receiver with a mailbox can wait up to the outbox's 30-day row age. The receiver's call dedup window is derived from the attempt budget. (Changed in E2b: a tracked call with "retry until" keeps retrying at the backoff ceiling until that time, so it too can wait up to the 30-day row age.) | `default_supervisor_queue_max_attempts`, `default_supervisor_queue_max_backoff_secs` (`crates/core/src/config/roles.rs`); `settle_pending` (`crates/router/src/proxy/outbox_forwarding.rs`); `MAX_ROW_AGE_MS` (`crates/router/src/proxy_outbox.rs`); `DedupConfig::derive` in `build_proxy` (`crates/router/src/route_handler.rs`) |
| A public service may be deployed with no mailbox. An explicit `auto` that finds no entry in the open list is an error. A redeploy can drop the mailbox, and the control plane then removes the queue. | Service mailbox change, K-3, `D-C7-6`, `D-C5-2`, `D-C6-10` |
| But a service that lists `mailbox_methods` and has no mailbox is refused: "'<name>' lists mailbox_methods but has no mailbox". The check runs in `validate_plan_member_settings`, which both `compile` and the supervisor's `submit` call. `roymctl app deploy` applies its `--mailbox` options to the manifest before `compile`, so a mailbox given at deploy passes. `roymctl svc deploy` has its own refusal, "--mailbox-method needs --mailbox". Nothing else depends on the refusal: the plan's methods reach the substrate only inside the mailbox credentials, which exist only with a mailbox key, and no Roym manifest lists `mailbox_methods` today. | `check_mailbox_methods` (`crates/app_orchestration/src/compiler.rs`), its test in `compiler/tests/member_settings.rs`; `submit` (`crates/app_supervisor/src/service/verbs/submit.rs`); `apply_mailbox_overrides` before `compile` (`apps/roymctl/src/commands/app/deploy.rs`); `apps/roymctl/src/commands/svc/deploy.rs`; the `MailboxCredentials` mapping (`crates/sdk/src/mapper.rs`); service mailbox change, `D-C6-5` |
| *Refreshed in E0:* | |
| A deal names one offering, for the whole deal, in the hidden field `terms.intent_id`. A commitment names no offering. | `DealTerms.intent_id`, `Commitment` (`crates/roym_core/src/deal.rs`); the hidden fields (`deal/sd.rs`) |
| An offering's `accepts` list and a want's `gives` list can hold an `eep` entry with no data. "Agree as listed" never builds an EEP commitment. | `AcceptEntry::Eep` (`intent/price.rs`); `GiveEntry::Eep` (`intent/want.rs`); `eep: None` in `crates/roym_core/src/as_listed.rs` |
| No record type, method, wire field or error code may name the record "listing". A test lists the names and fails on the old word. | roym-intents change, IN-1; `crates/roym_core/src/record/tests/old_record_word.rs` |
| `catalog`'s local `intent.list` filters by kind and status, and its items carry no price. | `IntentListInput`, `IntentListItem` (`crates/roym_catalog/src/app/intent_ops/input.rs`) |
| The Hub has no action that revokes a key. Its "revoke" screens withdraw membership credentials. | `crates/roym_web/ui/src/directory/membership.ts`, `screens/synorg_members.ts` |
| *Added in H0 (`main` at `756fd038`):* | |
| The causes `transferred` and `made-transferable` are refused. A chain step refuses a new holder and a new `transferable` value. A split part refuses another holder. | `parse_payload` ([eep.rs:277](../../../../crates/roym_core/src/eep.rs#L277)), `check_chain_step` ([eep.rs:608](../../../../crates/roym_core/src/eep.rs#L608)), `check_split_parts` ([eep.rs:345](../../../../crates/roym_core/src/eep.rs#L345)) |
| Every request over the wire must be signed by the version's holder. A reissue request is signed by the new holder, so it needs its own rule. | `verify_pure` ([wire_request.rs:169](../../../../crates/roym_obligation/src/app/wire_request.rs#L169)) |
| A request that names a stored version number with another issuer-signed record gets the error `eep-invalid`. No fork is recorded. Only an acknowledgement call records it. | [wire_request.rs:209](../../../../crates/roym_obligation/src/app/wire_request.rs#L209), [wire.rs:124](../../../../crates/roym_obligation/src/app/wire.rs#L124) |
| `latest_held_live` checks the status and the expiry, not the holder. | [receive.rs:41](../../../../crates/roym_obligation/src/app/receive.rs#L41) |
| A claim round and a pending row in `eeps`, written in one `create`, with the signature made later in the drive, is a built pattern. | `queue_pending_split` ([split.rs:269](../../../../crates/roym_obligation/src/app/split.rs#L269)) |
| The call error `-32089` (`retry-later`) makes both the outbox and the mailbox try again. | [proxy_outbox.rs:132](../../../../crates/router/src/proxy_outbox.rs#L132), [message.rs:239](../../../../crates/router/src/mailbox_pull/message.rs#L239) |
| `after` is checked for unknown ids and cycles, at most 15 entries. No transition reads it. | [deal.rs:502](../../../../crates/roym_core/src/deal.rs#L502), [deal.rs:28](../../../../crates/roym_core/src/deal.rs#L28) |
| An evidence record ties an EEP version to a commitment of its deal. It refuses split versions. | [eep_records.rs:86](../../../../crates/roym_core/src/reputation/eep_records.rs#L86) |

### Where it runs

- **A new service, `obligation`**, in the Roym SynApp, on every participant's node. It is deployed `public`, because only a public service can have a mailbox (service mailbox change, `D-C3-4`). The operator chooses its mailbox at deploy, as for any public service (service mailbox change, K-3). A mailbox is not required (open question 13, reversed by the owner on 2026-11-26): a deploy without one succeeds with a warning (see [An issuer or holder with no mailbox](#an-issuer-or-holder-with-no-mailbox)).
- `obligation` holds `CallTarget::Service`, because it calls the `obligation` service of a node it may never have met. Today `directory` is the only Roym service that does.
- `obligation` depends on `catalog` (to check that the issuer has an active offering). `transaction` and `web` gain a dependency on `obligation`. `obligation` never calls `transaction`, so there is no cycle. This matches the agreements document: only `transaction` calls `obligation`, never the other way.
- `obligation` has a wake every 60 seconds (`obligation.drive`) to send queued records and to release lapsed claims. It uses the same wake mechanism as `transaction.drive` ([ADR-0031](../../../decisions/0031-node-local-wake.md)).

**Two channels, one writer.**

| Traffic | Channel | Why |
| --- | --- | --- |
| EEP versions made inside an agreement (version 1 of an issued EEP, a closing version, a reinstatement) | `eep` cards in the agreement's conversation. `transaction` sends and files them, and hands each one to the local `obligation` service. | The deal already has a conversation, and the writer of the agreement needs the version to move the commitment. No address is needed. |
| Demands, declines, split requests and their parts, holdings requests, acknowledgements | Wire-reachable methods of `obligation`, called with `proxy.enqueue`, through the receiver's mailbox when it has one, else direct when both nodes are online (see [The send path](#the-send-path)). | The holder may have no conversation with the issuer (VX-15). |

`obligation` is the only writer and keeper of EEP records on each node. `transaction` only carries `eep` cards. It never signs an EEP record.

### Who signs what

Every record here is signed by a person (the issuer or the holder) through the `signing` host interface, with the person's delegated key. Some are signed by the node with no person present, as the as-listed path already does for quotes. "Auto" in the table means the node signs on its own, because the record only states a fact the person already agreed to.

| Record | Signer | Auto or person |
| --- | --- | --- |
| `eep`, version 1 of an issued EEP | issuer | auto, when the agreement forms |
| `eep`, closing version after a return, or a reinstatement | issuer | auto, by [Resolving a return](#resolving-a-return) |
| `eep`, closing version and parts of a split | issuer | auto, on a valid split request |
| `eep-acknowledgement` | the receiver of the record acknowledged: the holder for an EEP version or a decline | auto, for each such record it receives |
| `eep-demand` | holder | person |
| `eep-decline` without `code` | issuer | person |
| `eep-decline` with `code` | issuer | auto |
| `eep-split-request` | holder | person |
| `commitment-failure` for an `eep-return`, reason `eep-claimed` | issuer (the receiver, which owns the claim) | auto |
| `eep-holdings-request` | holder | person |
| *M08H:* `eep-endorsement` | old holder | auto, when the agreement forms or when the named commitments are settled |
| *M08H:* `eep-reissue-request` | new holder, or the old holder for its own endorsement | auto; "Ask again" is a person's action |
| *M08H:* `eep`, a reissue or the parts of a partial transfer; `eep-reissue-refusal` | issuer | auto |
| *M08H:* `eep-transferable-request` | holder | person |
| *M08H:* `eep`, `made-transferable` or `fork-settled` | issuer | person |

### Common rules for every record

- The rules of the agreements document hold: integers only, `LocalText` for free text, every party DID is a `did:key` master DID, canonical key-sorted JSON, payload at most 64 KiB.
- **Envelope expiry.** A record with an expiry also sets the envelope's `expires_at_secs` to it, as the quote does. So every verifier of EEP evidence uses `allow_expired` (`VerifyOptions::allowing_expired`) and then applies the EEP's own rule. An expired EEP is still a valid record. It only shows that the issuer's duty ended.
- **Revocations.** Every EEP record is verified with the time rule in [Revocations that take effect from a time](#revocations-that-take-effect-from-a-time).
- **No hidden fields.** EEP records carry no `_sd` list. They are private between the issuer and the holder, and they show amounts by nature: an EEP is its face value. A party shows them to a third party only on purpose. A version names its agreement in `cause`, but the agreement's own hidden fields stay hidden. Inside an agreement, the `eep` commitment field stays hidden, as the agreements document says. This differs from the overview's rule that deal amounts are hidden by default (see [Deviations](#deviations)).
- **Record types.** `eep`, `eep-acknowledgement`, `eep-demand`, `eep-decline`, `eep-split-request` and `eep-holdings-request` join `RECORD_TYPES`, each at version 1.

### The EEP record

Record type `eep`, version 1. Signed by the issuer. One record is one version.

```text
EepPayload {
  eep_id:            string         // "eep_…"; see "The EEP id"
  version:           u32            // 1, 2, 3 …
  prior:             "rec_…" | null // record_id of the version before; null only for version 1
  status:            "live" | "closed"
  issuer_did:        string         // did:key; must equal the envelope issuer
  holder_did:        string         // did:key; the holder. In a closing version, the last holder.
  issuer_address:    string         // the issuer's obligation address, where holders call
  currency:          string         // ISO 4217, a code money::currency_minor_exponent knows
  face_value_minor:  i64            // 1 to 10^15
  expires_at_secs:   u64            // the issuer's duty ends at this time
  transferable:      bool           // whether the issuer accepts a transfer to another holder
  cause:             Cause          // why this version exists
}

Cause =
  | { kind: "issued",     agreement: "rec_…", commitment_id: string }  // version 1, from eep-issue
  | { kind: "split-part", parent: "eep_…", parent_version: u32,
                          part: u32, parts: u32 }                     // version 1 of one part
  | { kind: "returned",   agreement: "rec_…", commitment_id: string }  // closing, after eep-return
  | { kind: "reinstated", agreement: "rec_…", commitment_id: string }  // live, same holder, after a failed return
  | { kind: "split",      request: "rec_…",
                          parts: [ { eep_id, face_value_minor, holder_did } ] }  // closing
  | { kind: "transferred", endorsement: "rec_…" }      // reserved for M08H; refused in M08E
```

An M08E node refuses a version whose `cause.kind` it does not build (`transferred`, or an unknown kind) with `cause-not-supported`, as `quote.set` refuses an unbuilt commitment kind. (Changed by M08H: `transferred` is built as written here. The new causes and the new field `home_exchange` are added to version 1 in place, because the product is not released. See [New records](#new-records).)

Field rules:

| Field | Rule |
| --- | --- |
| `version`, `prior` | Version 1 has `prior: null`. Every later version has `version` one higher than the version `prior` names. |
| `status` | `live` for `issued`, `split-part` and `reinstated`. `closed` for `returned` and `split`. Nothing follows a closing version. |
| `holder_did` | Must differ from `issuer_did`. An issuer cannot hold its own EEP: a returned EEP is closed, not held. |
| `issuer_address` | The issuer's current obligation address. Every version repeats it, so the latest version a holder has always says where to call. |
| `currency`, `face_value_minor` | The same in every version of one EEP. A split makes new EEPs; it never changes a face value. |
| `expires_at_secs` | Version 1's `issued_at_secs` plus the life the agreement names (`expires_in_secs`, from 7 days to 5 years; the Hub's default is 12 months, open question 1). A split part copies its parent's. The same in every version, except that a reinstatement may move it later (see [Resolving a return](#resolving-a-return)). (Changed by M08H: a reissue may move it later too, by the days that the request waited.) The envelope expiry equals it. |
| `transferable` | Version 1 copies it from the `eep-issue` commitment (`EepIssueTerms.transferable`). A split part copies its parent's. In M08E every version of one EEP has the same value, and a version that changes it is refused. From M08H it may change only from `false` to `true`, in a new version the issuer signs after the holder asks ([Making an EEP transferable](#making-an-eep-transferable)). It never changes from `true` to `false`. M08E builds no transfer, so the field has no effect yet; the Hub shows "not transferable" when it is `false` (open question 23). |
| `cause` | Version 1 has `issued` or `split-part`. A later version has `returned`, `reinstated` or `split`. (Changed by M08H: also `transferred` and `made-transferable` for a later version, and `fork-settled` for version 1.) |
| `split.parts` | 2 to 16 entries. Each `face_value_minor` is at least 1. The sum equals the closing version's `face_value_minor`. In M08E every `holder_did` equals the closing version's `holder_did`. Each `eep_id` is the derived id of that part. (Changed by M08H: in a [partial transfer](#partial-transfer), one part names the new holder.) |

**No free text, no promise text.** The record has no field for a message or a promise. The promise is the standard sentence of the record version: record type `eep` at version 1 means the overview's sentence, word for word. The Hub shows it from its string catalog, in the reader's language, next to every EEP. If the wording ever changes, it becomes record version 2, and every version-1 EEP keeps its meaning (VX-50).

**The EEP id.** The id is derived, not random:

```text
eep_id = content_digest("eep_", { issuer_did, origin })
  origin for "issued":     { agreement, commitment_id }
  origin for "split-part": { parent, parent_version, part }
```

A derived id means a crash, a repeat or a restore can never make two EEPs for one commitment: the same inputs give the same id, and the unique insert on `(eep_id, 1)` refuses a second version 1. It also means the agreement does not have to name an id that does not exist yet. The overview's "id = hash of version 1" is replaced by this (see [Deviations](#deviations)).

**Size.** A version is a few hundred bytes of payload plus the envelope and its delegation certificate. It fits in a card and in a sealed message with room to spare. The E3 plan measures it.

### The `eep` commitment field

The agreements document reserves a hidden `eep` field on every commitment. This document fixes it.

```text
for eep-issue:   EepIssueTerms  { face_value_minor: i64, expires_in_secs: u64,     // a life, not a date
                                  transferable: bool }
for eep-return:  EepReturnTerms { eep_id: "eep_…", version: u32, eep_record: "rec_…",
                                  face_value_minor: i64 }
for eep-transfer: reserved for M08H; see "The eep-transfer commitment"
```

Validator rules, on every node (`quote.set`, `verify_quote`):

- `resource_kind` is `eep`, and `kind` is `eep-issue` or `eep-return`. `eep-transfer` stays `commitment-kind-not-supported` until M08H's slice H1 ([The eep-transfer commitment](#the-eep-transfer-commitment)).
- `face_value_minor` equals the commitment's `declared_value_minor`. An EEP's value in the unit of account is its face value. A discount shows in the other side's values, not in a second value here.
- The EEP's currency is the agreement's `terms.currency`. So "one currency per agreement" holds, and the open point of the agreements document is closed (open question 4).
- `window`, `location`, `details`, `extension` and every currency-only field are `null`.
- For `eep-issue`: `transferable` is present. The Hub's quote form sets it to `true` unless the issuer clears it, and the quote card shows "not transferable" when it is `false`, so the holder sees it before accepting.
- For `eep-issue`: `expires_in_secs` is from 7 days to 5 years. It is a life, counted from version 1's signing time, not a date. A quote can live up to 90 days, so a date written in the quote could already be near or past when the agreement forms.
- For `eep-return`: the giver is the holder and the receiver is the issuer. The validator cannot check this from the quote alone. The issuer's node checks it when it claims (see [Redemption](#redemption)), and the holder's node checks it holds that live version before it signs.

### Commitments

The agreements document gives the overview's names for the EEP kinds and says this document fixes their tables. Every commitment starts `promised` when the agreement forms. "Final" states are marked **(final)**.

| Kind | Path to success | Failure ends |
| --- | --- | --- |
| `eep-issue` | `promised` → `issued` **(final)** | `ended-unconfirmed` **(final)**; `cancelled` **(final)** |
| `eep-return` | `promised` → `closed` **(final)** | `reinstated` **(final)**; `ended-unconfirmed` **(final)**; `failed` **(final)**, reason `eep-claimed`; `cancelled` **(final)** |
| `eep-transfer` (M08H) | `promised` → `endorsed` → `reissued` **(final)** | `refused` **(final)**; `ended-unconfirmed` **(final)**; `cancelled` **(final)**. See [The eep-transfer commitment](#the-eep-transfer-commitment). |

The overview's `returned` state is dropped. The claim, taken when the agreement is signed, already makes the version unusable elsewhere, and the holder's signed agreement half already says "I return this version". A separate return endorsement would add a record and a step that change nothing (see [Deviations](#deviations) and open question 5).

**Events** (added to the agreements document's list):

- `eep-version`: the writer holds an EEP version signed by the issuer that matches this commitment, as below.
- `tick`, `cancel`, `other-failed`: as in the agreements document.
- `failure`: a `commitment-failure` with reason `eep-claimed` for an `eep-return`, signed by its **receiver** (the issuer, who owns the claim). See [The claim](#the-claim). Refused for `eep-issue`.
- `giver-half`, `receiver-half` and `payment-request` are refused for the EEP kinds.

**What "matches" means.**

- For `eep-issue`: a version 1 whose `eep_id` is the derived id for (agreement, commitment), `issuer_did` is the giver, `holder_did` is the receiver, `status` is `live`, `currency` and `face_value_minor` equal the commitment's, and `expires_at_secs` minus the version's `issued_at_secs` is `expires_in_secs` with an allowance of 60 seconds shorter, never longer, because the host stamps the signing time from its own clock and the issuer writes the expiry from the guest's (changed in E3). (Changed by M08H: `home_exchange` also equals the deal's `terms.home_exchange`, and both may be `null`.)
- **Who checks first.** The node that files an `eep` card hands it to `obligation.receive` (on the holder's node) or checks it with `eep.verify` (on any other node) before it applies `eep-version`. `obligation` runs the revocation rule and returns the verdict. The commitment moves only on success. So a commitment never reads `issued` while no valid held EEP exists.
- For `eep-return`: a version whose `prior` is the commitment's `eep_record`, whose `cause` names this agreement and commitment, and whose `issuer_did` is the receiver. `status: closed` with `cause.kind = "returned"` is a close. `status: live` with `cause.kind = "reinstated"` and `holder_did` equal to the giver is a reinstatement.

`eep-issue`:

| State | `eep-version` | `tick` | `cancel` | `other-failed` |
| --- | --- | --- | --- | --- |
| `promised` | `issued` | `ended-unconfirmed` | `cancelled` | `cancelled`, `other-commitment-failed` |
| any final | no change | no change | refused | no change |

`eep-return`:

| State | `eep-version` (close) | `eep-version` (reinstatement) | `tick` | `cancel` | `failure` | `other-failed` |
| --- | --- | --- | --- | --- | --- | --- |
| `promised` | `closed` | `reinstated` | `ended-unconfirmed` | `cancelled` | `failed`, `eep-claimed` | `cancelled`, `other-commitment-failed` |
| any final | no change | no change | no change | refused | refused | no change |

- `claimed` is absent on the EEP kinds in the progress snapshot. They have no giver's half.
- "No change" in a final state keeps the version as evidence. A close that arrives after the commitment ended `ended-unconfirmed` still ends the EEP on both nodes. Only the commitment's state stays.
- **Track end.** `eep-issue` ends at `agreed_at_secs + TRACK_WINDOW_SECS`. `eep-return` ends at the latest track end of the other commitments the issuer gives in the agreement, or at `agreed_at_secs + TRACK_WINDOW_SECS` when there are none, **plus `RESOLUTION_WINDOW_SECS` (7 days)**. Those other commitments become final by `tick` at their own track ends, and only then can the issuer resolve. Without the window, the `eep-return` would tick to `ended-unconfirmed` in the same sync, and the issuer's close or reinstatement would always arrive too late to move it. Each party computes the date from the disclosures it holds, as the agreements document says.
- **`tick` on `eep-return`** moves it only when the writer holds no matching version. So it ends `ended-unconfirmed` only when the issuer did not resolve within the window, which is evidence against the issuer.
- The progress snapshot's `halves` lists the EEP version record behind each settled EEP commitment.

### Issue

1. **At signing.** When this node will be the giver of an `eep-issue` commitment, it calls `obligation.can-issue { currency }` before it signs the quote (as quote author) or its acceptance (as counterparty). `can-issue` answers `no-active-offering` when the person has no active offering in its own `catalog`, and `currency-not-offered` when no active offering is priced in that currency. The signing is then refused with that code (OB-12, OB-13). An offering with no `price` offers no currency.
   "Active offering" means an intent of kind `offer` with status `active` in the issuer's own catalog. It need not be published to a directory: a stranger may reach it by a direct link, and the node cannot know what other nodes found (open question 9).
2. **At formation.** When the issuer's node sees the agreement formed (the writer after its countersign, the counterparty when it files the countersigned half), its `transaction` calls `obligation.issue`. `obligation` signs version 1 and stores it (see [Write order](#write-order-and-crash-recovery)). No person acts: the person already agreed to the EEP when it signed the agreement (open question 8).
3. `transaction` sends the version as an `eep` card in the conversation.
4. The holder's `transaction` files the card and calls `obligation.receive`. `obligation` verifies it, stores it as held, signs an acknowledgement, and queues the acknowledgement for the issuer's obligation address.
5. The writer moves the commitment to `issued` when it holds a matching version 1: the issuer's own when the issuer is the writer, the filed card when the holder is the writer.

The holder learns the issuer's obligation address from the version itself (`issuer_address`). The issuer needs no address of the holder for an issue.

#### The `eep` entry of an offering or a want

An offering's `accepts` list and a want's `gives` list may hold an `eep` entry with no data. On an offering it says "I accept EEPs from my buyers": a buyer may give an `eep-issue` in a deal for it. On a want it says "I can pay with EEPs I issue". In M08E it is about issue only. It has nothing to do with redemption: an issuer's duty covers all its own active offerings, whatever their entries say. No node rule ties the entry to an EEP commitment, because the seller signs the quote anyway and can leave out what it does not accept. The Hub's quote form offers an `eep-issue` line from the buyer when the offering's `accepts` has the entry, or the want's `gives` has it. "Agree as listed" never builds an EEP commitment.

From M08H slice H3, the entry also covers an EEP that the buyer **holds** and passes on, and it can name issuers and categories (OQ 20, OQ 33; see [EEPs listed for trade](#eeps-listed-for-trade)). When the entry is there, the quote form offers two lines from the person who pays:

- an `eep-issue` line: an EEP that this person issues;
- an `eep-transfer` line: an EEP of another issuer that this person holds.

The lists are a hint and never take a line away. When the entry names issuers or categories, the form shows them beside the line. When it names only issuers, and the issuer of the line is not one of them, the form also says so.

### Redemption

A redemption is an ordinary agreement. The holder gives an `eep-return` of the issuer's EEP. The issuer gives what the holder asked for, usually a `fulfilment`. There are two ways to start one:

- **The two already talk.** The holder asks in the conversation, as for any deal, and the issuer writes a quote with an `eep-return` commitment.
- **A demand.** The holder sends a signed demand to the issuer's obligation address (VX-15). This works when the two have never talked. It works when the issuer is offline if the issuer has a mailbox; without one, only when both nodes are online at the same time before the notice ends.

#### The demand

1. The holder picks a live EEP it holds and one active offering of the issuer that it saw, and, for an offering with variants, the variant. `demand.send` signs an `eep-demand` and stores it.
2. `obligation` calls `obligation.demand` on the issuer's obligation address. When the issuer is offline and has a mailbox, the call waits in the issuer's mailbox (service mailbox change, S-2), and the holder's node keeps the deposit proof (see [The mailbox side](#the-mailbox-side)). When the issuer has no mailbox, the call waits in the holder's own outbox until `answer_by_secs` (see [An issuer or holder with no mailbox](#an-issuer-or-holder-with-no-mailbox)).
3. The issuer's `obligation.demand` verifies the demand and runs the automatic checks below. If one fails, the node signs a decline with that code at once and sends it to the demand's `reply_to`. Otherwise it stores the demand, and the issuer's Hub shows it.
4. The issuer's person answers in one of two ways:
   - **A quote.** The Hub opens a conversation with the holder at the demand's `conversation_address` and fills a quote: an `eep-return` from the holder, and one `fulfilment` from the issuer at the current amount of the demanded offering (the demanded variant's amount when the demand names one), with the hidden `terms.intent_id` set to the demand's `intent_id`. The issuer's node sets `terms.home_exchange` to the home exchange of the deal that issued the EEP (an input value is refused with `home-exchange-set-by-node`). When the node does not hold that deal, the quote names no exchange and `quote.set` warns. The quote's `answers` is `{ kind: "demand", record_id }`. `transaction` calls `demand.answered` on its own node. The holder's `transaction` does the same when it files the quote, and keeps the list price answer (see [List price is a maximum](#list-price-is-a-maximum)). From here it is a normal deal.
   - **A decline**, with an optional reason (`demand.decline`). The issuer's node sends it to `reply_to`.
5. If neither happens before `answer_by_secs`, the demand ends `unanswered` on both nodes (see [No answer](#no-answer)).

A demand call carries the demand and the latest issuer-signed version the holder holds (`obligation.demand { demand, version }`). The node first verifies both together: the version is the one the demand names (`eep_id`, `version`, `eep_record`), it is signed by this node's person, the demand's signer is its `holder_did`, and the demand's `intent_id` and `variant_id` have the shapes given in [Records](#records). A demand that fails this verification gets an error in the direct reply only, before catch-up: no signed record and no stored demand row, as for `eep-unknown`. Then, **with a known restore**, an EEP the node has no record of, or a version newer than its latest, goes to catch-up first (see [Restore](#restore-from-an-old-backup)). After a restore, an EEP made after the backup is wholly unknown, and that is the common loss, so catch-up must run before `eep-unknown`.

Then the automatic checks, in this order. The first two make the node **sign no record and store no row**, except one counter per hour: it answers an error in the direct reply only (see [Methods](#methods)). Signing a decline for them would let any verified caller, with a fresh key, make the node sign, store and send to an address the caller picks. A real holder of an unknown EEP still keeps its issuer-signed version as evidence.

| Code | When | Answer |
| --- | --- | --- |
| `eep-unknown` | the issuer has no record of this EEP id, and catch-up did not accept it | error only, no record |
| `not-holder` | the demand's signer is not the holder of the version it names, by the issuer's records or by the version the call carries | error only, no record |
| `version-unknown` | the demand names a version newer than the issuer's latest, and the catch-up rules of [Restore](#restore-from-an-old-backup) do not accept it | signed decline |
| `version-superseded` | the demand names a version older than the issuer's latest | signed decline |
| `eep-closed` | the version is closed | signed decline |
| `eep-expired` | the demand reached the issuer after the EEP's `expires_at_secs`. "Reached" is the mailbox's stored time when the demand came from the issuer's mailbox, else the time of the call (see below). | signed decline |
| `eep-claimed` | a claim on the version holds | signed decline |
| `demand-late` | the demand reached the issuer after its own `answer_by_secs` | signed decline |
| `offering-withdrawn` | the `intent_id` the demand names is not an active offering (kind `offer`, status `active`) in this node's `catalog` | signed decline |

A demand that reached the issuer, or its mailbox, before the EEP expired is under the issuer's duty until `answer_by_secs`, also when that is after the expiry.

**How the issuer's service learns the stored time.** A guest sees only `invocation.caller()`, which says nothing about a mailbox. The mailbox's `claim` answer already gives the puller each message's `deposited_at_secs` (`ClaimedMessage`, `crates/core/src/mailbox.rs`, built in `crates/mailbox/src/store/claim.rs`). E2b passes it on through a new function of the `invocation` interface, so no existing guest changes:

```text
record delivery-info {
    mailbox:        string,   // the mailbox node DID the message came from
    stored-at-secs: u64,      // deposited_at_secs from the mailbox's claim answer
}
/// none for a call that did not come from a mailbox
delivery: func() -> option<delivery-info>;
```

The guest reads it with `roym_core::admit::delivery(host)`, beside `admit::caller`. The time is the issuer's own mailbox's word, which is enough for the issuer's own decision (OB-54). The demand's signed `issued_at_secs` is not used instead. The open check bounds the sealed message's send time, not the demand's own time, so a holder can sign a demand and send it days later. The only bound on the demand's time is its own `answer_by_secs`: after it, the node answers `demand-late`. So a holder could back-date a demand by up to about 7 days and cut the issuer's notice to almost nothing. The 24-hour rule of the deposit proof binds only a third party's check.

**Repeated declines.** Every demand that hits a coded decline gets its own signed decline, whose `answers` names that demand and whose time is the time of this answer. A stored decline is never sent for another demand: its `answers` would name the wrong demand, the holder's node could not match it, and the demand would end `unanswered` against an issuer that did answer. To bound the work, at most 5 coded declines are signed per (EEP, version) per day (a first value to tune). Past that, the demand gets an error in the direct reply only, and nothing is signed (OB-59). An honest holder that hits the cap holds its demand and, on the direct path, the issuer's error. The cap is per (EEP, version), whatever the holder. (Changed by M08H: a refused reissue has its own cap of 5 a day, and the next request gets `retry-later`, not an error, because the new holder needs the signed proof. See [Limits, privacy and security](#limits-privacy-and-security).) The 60-call limit per caller still applies.

A second demand for a version that already has an open demand on the issuer's node is not stored again. The node answers it from the stored one.

A first contact in Conversation with an offline party still needs one live `prekey-bundle` call (service mailbox change). So the quote of step 4 reaches the holder only when the holder's node is online once. The conversation outbox retries for 30 days. The demand itself does not have this limit.

#### List price is a maximum

The demand names the offering version the holder saw (`intent_record`), and the variant it wants (`variant_id`) when there is one. When the holder's node files a quote that answers a demand, it runs the check only when the quote's hidden `terms.intent_id` is the demanded `intent_id`, the issuer gives exactly one `fulfilment` commitment, and the demanded version has the `fixed` model with an amount in the agreement's currency. The list price is the amount of the demanded variant in that version, or the version's `price.amount_minor` when the demand names no variant and the version has no variants. A demand with no variant for a version that has variants is not checked. When the `fulfilment`'s declared value is higher, the Hub shows "above the listed price", with both values, before the person signs. It never blocks: the holder may accept. In every other case (`per-hour`, `per-unit`, `quote-only`, no amount, another currency, another offering, two fulfilments) the Hub shows "price not checked". The holder's node never accepts a quote that answers a demand on its own (OB-19).

The holder's node keeps the offering version it saw (the `intent_record` envelope, verified by `demand.send`) on its demand row, so the check reads no other node. The holder's `transaction` calls `demand.answered` when it files a quote that answers a demand. Its input is `{ demand, intent_id, currency, issuer_given }`: `demand` is the `record_id` from the quote's `answers`; `intent_id` is the quote's hidden `terms.intent_id` (one per deal, or null); `currency` is `terms.currency`; and `issuer_given` lists each commitment whose `giver` is the issuer's role, as `{ kind, declared_value_minor }`. `transaction` builds this from the quote; it reads nothing else. `obligation` runs the check against the kept envelope, and answers `{ above: { listed_minor, declared_minor } }`, `within`, or `not-checked`. `transaction` keeps that answer with the quote, and the Hub shows it before the person signs. The version never leaves `obligation`. The issuer's node keeps no envelope, so its `demand.answered` always answers `not-checked`. "Exactly one `fulfilment`" is the shape that "agree as listed" builds. A quote with more lines reads "price not checked" rather than a false warning. A commitment has no quantity: a `fixed` price is the price of the whole offering, so a quote for more than one item is read as above it. The warning never blocks, and the person may accept. A change EEP is an `eep-issue`, not a `fulfilment`, so a partial redemption is still checked.

The quote and the demand are both signed, so a price above the list price is visible evidence. A refusal to go below the list price is normal.

#### The claim

The claim is the issuer's lock on the returned version. It is taken at signing time, on the issuer's own node, as the agreements document's reservations are:

- **The issuer is the writer** (the usual redemption: the issuer owns the offering and writes the quote). The claim is part of step 3 of the writer's decision: the writer reserves its own resources, and it also claims each `eep-return` it receives.
- **The issuer is the counterparty** (for example in a set-off where the other party wrote the quote). `agreement.accept` claims each `eep-return` this node receives before it signs, in the same place as its own reservations.

So for `eep-return` the **receiver** owns the hold, not the giver. The rule is fixed by the commitment kind, so no record field names the owner. This is the case the agreements document left out ("a case where the receiver owns the reservation is not in v1"). See [Deviations](#deviations).

`obligation` answers three local methods with the same meaning as an extension's reserve hooks:

| Method | Meaning |
| --- | --- |
| `obligation.claim` | Takes the claim for (agreement, commitment). Checks, in order: the EEP is this node's own (`eep-unknown`); the version is the latest (`version-superseded`) and `live` (`eep-closed`); `holder_did` is the commitment's giver (`not-holder`); `face_value_minor` and the currency match (`eep-terms-mismatch`); the EEP has not expired (`eep-expired`); no other claim holds (`eep-claimed`). A repeat for the same (agreement, commitment) answers success only while its current round holds. When that round was freed, it takes a new round if the version is free, and answers `eep-claimed` if another claim took it since. |
| `obligation.claim-confirm` | Marks the claim as part of a formed agreement. For a round that holds, it confirms it. For a round that was freed (see the safety net below), it takes a new round when the version is free, and answers `eep-claimed` when another claim took it. |
| `obligation.claim-release` | Frees the claim's current round, while the version is still the one claimed. Input `why`: `deal-ended` (the deal ended `not-formed`, `declined` or `cancelled`, or reads `expired` and the quote's expiry plus 30 days has passed; also after a confirm, as the agreements document's "release after confirm" requires) or `commitment-cancelled` (the `eep-return` ended `cancelled`). Idempotent. A confirmed claim of a formed agreement ends otherwise only by [Resolving a return](#resolving-a-return). |

**Rows.** As the scheduling extension does, the key row of one (agreement, commitment) has a generation: `key:<agreement>:<commitment_id>:<generation>`, from 1. Each new round for the same pair creates the next generation, and the newest generation names the round in force. So a claim after a release is defined, and a repeat never answers success for a freed round.

The writer's decision and recovery from the agreements document are unchanged, with "reservation" read as "reservation or claim". A failed claim ends the deal `not-formed` with the code as `state_reason` on the writer's side, or answers `reserve-failed` with the code on the counterparty's side.

**Release** happens when `transaction` sees the deal end `not-formed`, `declined` or `cancelled`, and when the `eep-return` commitment ends `cancelled` (also by `other-commitment-failed`). These are certain ends. `expired` is not: each node computes it from its own clock, and a countersigned half signed before the expiry can still move the deal to `agreed` (agreements document, AG-43). So for a claim this node took as the counterparty (in `agreement.accept`), `expired` releases only once the quote's expiry plus 30 days has passed, the card retry time and the same bound as the drive's safety net. In practice a release comes sooner: when the writer files the acceptance after the expiry, it sends a `not-formed` snapshot with `quote-expired`, which is a certain end. The holder's version stays live and needs no new signature.

**A late countersign.** When the issuer is the counterparty, it confirms only when it files the writer's countersigned half. A half signed before the quote's expiry may arrive later, for example from a phone that was offline (agreements document, AG-43). The quote's expiry is a deadline for the writer's decision, not for the issuer to see the result. So nothing releases an unconfirmed claim at the quote's expiry. `transaction` releases it at a certain end, or 30 days after the expiry, as above (OB-62).

**The safety net.** `obligation.drive` releases an unconfirmed claim only when the quote's expiry plus 30 days has passed, which is how long the conversation outbox retries a card. A claim stores the quote's expiry. This covers a `transaction` that lost its row. If a countersigned half still arrives after that, `claim-confirm` takes the version back when it is free. When another claim took it, the issuer's node signs a `commitment-failure` for the `eep-return` with reason `eep-claimed`, and the writer marks it `failed`. The other commitments that are still `promised` are cancelled by `other-commitment-failed`, as for any failure (OB-39).

The agreements document limits `commitment-failure` to the giver of a commitment whose extension has a reserve hook. For `eep-return`, the claim owner is the receiver, so the receiver signs it (see [Deviations](#deviations)).

**Whose failure it is.** The giver of an `eep-return` is the holder, and a reader may take a `failed` commitment as its giver's. Here the cause is on the issuer's side. So a failure is attributed to the signer of its `commitment-failure`, not to the commitment's giver: the record names its signer, and reason `eep-claimed` is only ever signed by the receiver. M08G's reputation view must read it that way. The close-out passes this rule to the M08G reputation change document.

#### Resolving a return

When the issuer's node writes or files a snapshot in which every commitment the issuer gives, other than `eep-return` commitments, is final, it resolves each claimed `eep-return` of that agreement. Let G be those issuer-given commitments. The result is a function, applied in this order:

```text
resolve(G):
  1. if any c in G is failed or cancelled:
       not reached -- other-commitment-failed has already cancelled the
       eep-return, and the claim is released
  2. if any c in G is ended-unconfirmed and "not claimed":
       reinstate
  3. otherwise:
       close        // includes G empty: a pure set-off

"not claimed" means:
  - fulfilment or currency: ended-unconfirmed with claimed: false
  - eep-issue (for example the change EEP): ended-unconfirmed, always
    (the issuer never issued it)
  - with option B of open question 3 (not chosen):
    also ended-unconfirmed with claimed: true
```

So a mix decides by the worst case: one commitment the issuer never delivered or never claimed makes a reinstatement, even when others were fulfilled. A fulfilled commitment and a claimed-but-unconfirmed one close. This is tested by a table over every combination (OB-21).

**The issuer's own tick, as a last resort.** When the issuer is the counterparty, G becomes final on its node only through the writer's snapshots. If the writer stops (a lost phone), the claim would stay for ever. So at the `eep-return`'s own track end (see [Commitments](#commitments), which already includes `RESOLUTION_WINDOW_SECS`) plus `ISSUER_TICK_GRACE_SECS` (7 more days), if it still holds a confirmed claim, the issuer's node resolves from its own view: a commitment of G that its snapshots do not show as final counts as `ended-unconfirmed`, and `claimed` is whether the issuer itself signed a giver's half for it, which it always knows (OB-40). It sends the version as usual. The writer, if it ever returns, files it as "no change" when the commitment is already final.

**A pure set-off and `agreement.cancel`.** When G is empty, the issuer closes at the first snapshot. If the issuer is the counterparty, the writer (the holder) could still cancel before the closing card arrives, because every commitment still reads `promised`. The holder would then lose the EEP in a cancelled deal. So the writer refuses `agreement.cancel` with `eep-return-to-counterparty` when the counterparty receives an `eep-return` and gives no commitment other than `eep-return` commitments, so that its G is empty (open question 18, decided 2026-11-26). This includes a two-way set-off. When the counterparty issuer also gives something else, it closes only after the writer's snapshot shows that commitment final, which means a commitment has moved and cancel is already refused (`commitment-moved`). Before that, a cancel only releases the claim, which is safe. A writer that is itself the issuer of a returned EEP can still cancel for the same reason.

- **Close**: `obligation.resolve-return` signs version v+1 with `status: closed`, `cause: returned`, and the agreement and commitment. `transaction` sends it as an `eep` card.
- **Reinstate**: version v+1 with `status: live`, the same holder, `cause: reinstated`. Its `expires_at_secs` is the later of the original and 30 days after signing, so a holder whose redemption failed near the end still has time to try again. `transaction` sends it as an `eep` card. The holder's node acknowledges it.
- `eep-return` commitments are left out of the rule, because they cannot fail once claimed. Without this, two returns in one set-off would each wait for the other forever.
- The overview says "if the delivery ends unconfirmed, the issuer reissues the EEP to the holder". This design narrows that to the case where the issuer never claimed delivery (option A of open question 3, decided by the owner on 2026-11-26). Closing is optional for the receiver (VX-55, a later owner decision), so the overview's rule would give a holder who never confirms both the goods and the EEP back. Option A leaves the holder no way to say "not received". A signed "not received" half (option C) is decided in M08G, together with the agreements document's open question 15.

### Partial redemption

"Pay ₹200 with a ₹300 EEP" between the holder and the issuer needs no split and no new mechanism. One agreement holds three commitments:

- the holder gives `eep-return` of the ₹300 EEP;
- the issuer gives the goods, declared ₹200;
- the issuer gives `eep-issue` of a new ₹100 EEP to the holder, as change.

The issuer is the writer, so the agreement forms in one decision, and both EEP records follow by the rules above. The Hub's redemption form offers this when the chosen goods cost less than the face value. The statement shows each commitment with its value, and the two sides balance.

### Set-off

Two parties who hold each other's EEPs in the same currency return them in one agreement: A gives `eep-return` of B's EEP, and B gives `eep-return` of A's EEP (VX-20). Each issuer claims its own EEP on its own node when it signs: the writer in its decision, the counterparty in `agreement.accept`. Neither issuer gives anything else, so each closes its EEP when the agreement forms (step 3 of the rule, with G empty). The writer cannot cancel such an agreement, because the counterparty receives an `eep-return` (see [Resolving a return](#resolving-a-return)).

When the face values differ, the party with the larger debt adds an `eep-issue` of the difference, or either party splits first. This is the same as partial redemption.

### Split

Only the issuer splits (VX-18).

1. The holder's `split.request` signs an `eep-split-request` and sends it to `obligation.split` on the issuer's obligation address.
2. The issuer's node checks: the request is signed by the holder of that version; the version is the latest and `live`; it has not expired; no claim holds; the parts follow the rules of [The EEP record](#the-eep-record); the split limits below hold. A failure answers a signed decline with the code, sent to `reply_to`, except `eep-unknown` and `not-holder`, which get an error only, as for a demand.
3. The node signs the closing version (`cause: split`) and one version 1 for each part (`cause: split-part`), with the same currency, holder and expiry. It stores them all, together with a claim of the version by the split, in one unique insert (see [Write order](#write-order-and-crash-recovery)).
4. It delivers the closing version and the parts to `reply_to` with `obligation.deliver`. The holder's node stores them and acknowledges each part.

A split is mechanical, like a reissue. It changes nothing the issuer owes in total. So the node does it with no person action inside the limits below. The overview says only that the issuer signs every split. Whether an issuer may refuse a split, and for which reasons, is a product rule. The owner decided it on 2026-11-26 (open question 16): the node splits inside the limits below and declines above them.

**Split limits** (open question 16; first values to tune):

- each part is at least one major unit of the currency: 10^exponent minor units, where the exponent is `money::currency_minor_exponent` (₹1 = 100 paise, ¥1, 1 dinar = 1000 fils). An EEP whose face value is less than twice that cannot be split;
- a holder may hold at most 64 live EEPs of one issuer;
- one split per version, which the claim already makes true.

A request over a limit is declined with `split-limit`, which names the limit. Without limits, a holder could split a ₹300 EEP into 16 parts and split each part again, and each split costs the issuer 17 signatures and about 20 rows.

### Expiry

- After `expires_at_secs`, the issuer's duty ends. The node refuses claims and splits, and declines demands with `eep-expired`.
- A claim taken before the expiry still resolves after it, by [Resolving a return](#resolving-a-return).
- A demand signed before the expiry and not answered in its notice stays as evidence with the holder, also after the expiry.
- Neither node deletes EEP versions, or the fence rows of an EEP, in M08E (other rows have a cleanup: see [Rows that grow, and their cleanup](#rows-that-grow-and-their-cleanup)). The overview allows the issuer to delete them after expiry. Keeping them is cheaper than a pruning rule, and the statement reads them. Pruning is a backlog item.
- `obligation.drive` appends an `eep-expired` log entry once for each EEP whose expiry has passed with no live claim.

### Per-issuer limit and the stated total

- **Limit.** `limit.set { issuer_did, currency, max_minor }` stores a private limit on the holder's own node. When the Hub shows a quote in which this party receives an `eep-issue` from that issuer, it calls `limit.check { issuer_did, currency, add_minor }`. The answer says whether live EEPs held from that issuer plus the new face value exceed the limit. The Hub then shows a warning. It never blocks (VX-19). In M08H the same check covers `eep-transfer`, for each issuer in the deal (OB-103).
- **Stated total.** `obligation.outstanding` returns, per currency, the count and total face value of the live versions this node issued, counting both versions of a fork. The issuer's wallet screen shows it, labelled "stated by you". In M08G the standing card shows it to others as "stated by the issuer, not checked". This document adds no signed record for it.

### The send path

Every call between two `obligation` services is a queued call: `proxy.enqueue`, with an idempotency key. Only a queued call can wait in a mailbox. A synchronous `call` never deposits (service mailbox change, open question on eligibility). Today the guest that enqueues never sees the result, and the router keeps no sealed bytes. So M08E needs one new host feature, and slice E2b builds it first:

- **Deposit first.** An `enqueue` option that deposits at once when the receiver has a mailbox, even when a direct attempt would work (open question 7). The `obligation` service sets it for every demand, decline and acknowledgement, so that each has a third-party time. For a receiver with no mailbox it has no effect. The cost is time: a receiver that is online gets the call at its next mailbox pull, not at once. The puller runs every 60 seconds (`PULL_INTERVAL`, `crates/router/src/mailbox_pull.rs`), and the sender's outbox makes its first attempt at its next tick (5 seconds by default), so the call arrives up to about 65 seconds later than a direct call would.
- **Retry until.** An `enqueue` option that keeps retrying a receiver with no mailbox until a given time, at most the outbox's 30-day row age, at the backoff ceiling (15 minutes), instead of ending after the attempt budget (about 10 hours). `obligation` sets it on every call: `answer_by_secs` for a demand, and 30 days after signing for every other record (the conversation outbox's retry time). Without it, a demand to an issuer with no mailbox that is offline for more than about 10 hours is lost. A retry past the receiver's call dedup window may run twice. That is harmless, because every wire method of `obligation` is idempotent by its own key ([Methods](#methods)).
- **Seal from a seed.** For a call with "deposit first", the router seals from a kept seed (see [Which demand the receipt covers](#which-demand-the-receipt-covers)).
- **The deposit status read.** A new host function, for example `proxy.queued-status(idempotency-key)`, returns for one queued call: its state (`pending`, `deposited`, `delivered`, `rejected` with the code and whether it is signed, `given-up`), what the router has learned about the receiver's mailbox (`receiver_mailbox`: the last value an attempt learned that is not `unknown` — the mailbox DID; `none`, when a valid record names no mailbox; or `unknown`, when no attempt has learned anything yet, for example because every lookup so far failed), and for each deposit the router made for it, the deposit proof. A retry after an `expired` receipt is a new seal with a new deposit id (`seal` makes a new one each time), so the router keeps every deposit's proof, not only the last. The router keeps these rows for as long as it keeps the outbox row, plus 14 days (the mailbox's receipt keep time).
- **Who keeps the proof.** `obligation.drive` reads the status of each queued call it sent, and copies each new proof and receipt into its own data on the first read (OB-51). So the proof rides in `obligation`'s backup. A restore of the substrate alone loses only proofs that `obligation` had not copied yet. A holder whose router lost a proof keeps the demand, and its evidence falls to the last row of [No answer](#no-answer).

**Who owns retries.** The proxy outbox does, as for every queued call. `obligation`'s `out:` rows only cover the gap between storing a record and handing it to `enqueue`: `obligation.drive` enqueues each `out:` row that has no `sent:` row, and creates `sent:` as soon as `enqueue` accepts it. The demand's states (`deposited`, `delivered`, `undeliverable`) come from the deposit status read.

### The mailbox side

#### The signed `stored` receipt

The overview asks the mailbox to sign its `stored` receipt (VX-49). The mailbox only ever sees sealed bytes, so it signs what it sees:

```text
StoredStatement {
  domain:       "syneroym-mailbox-stored-v1"
  mailbox:      string     // the mailbox node DID that the receiver's service record names
  destination:  string     // the receiver's member master DID
  sender:       string     // the depositor's member master DID, as the mailbox checked it
  deposit_id:   string     // 32 lowercase hex characters
  sealed_hash:  string     // lowercase hex SHA-256 of the sealed bytes, exactly as deposited
  ttl_secs:     u64
  at_secs:      u64        // when the mailbox stored it
}

Receipt::Stored { at_secs, proof: MailboxProof }    // proof is new
MailboxProof { signature: string }
```

- `sender` is the depositor whose identity the mailbox checks at `deposit` (service mailbox change, `D-C4-20`), as the `delivered` receipt names the sender. So one depositor's receipt cannot be shown as another's.
- The signature chains to the mailbox DID that the receiver's signed service record names. The mailbox signs with its node key directly, and that key's `did:key` is the mailbox DID, so the receipt carries no certificate. The verifier checks the signature against the mailbox DID in the receiver's record.
- A repeated deposit with the same deposit id returns the stored receipt, with the same signature (`D-C4-20`).
- `delivered` and `rejected` receipts stay as they are: signed by the receiver.
- A sender that reads a `stored` receipt with a missing or bad signature handles it as today: as not delivered. Only the EEP evidence needs the signature.
- **Time-to-live of a demand's deposit:** the smaller of the mailbox's limit and `answer_by_secs` minus the send time. A demand that the issuer has not collected by `answer_by_secs` is no longer useful to it, and its `expired` receipt then lines up with the end of the notice.

#### Which demand the receipt covers

The receipt proves "these sealed bytes were stored for this destination at this time". To prove that the bytes were a given demand, the holder must be able to rebuild them. Today the sealed bytes depend on a random ephemeral key that nobody keeps. So:

1. **Seal from a seed.** For a call with "deposit first", the router draws a random 32-byte `seal_seed` and seals with `hpke::single_shot_seal_with_rng`. `hpke` 0.15.2 needs a random source of `rand_core` 0.10, and the workspace's `rand` 0.9 uses `rand_core` 0.9, so there is no ready seeded generator. E2a writes a small one in `mailbox_format`: it implements the `rand_core` 0.10 traits and expands the seed with HKDF-SHA256 (the same KDF that `hpke` already uses), so no new generator crate is needed. The generator implements `rand_core` 0.10's `TryRng` (with `Error = Infallible`) and `TryCryptoRng`; the `Rng` and `CryptoRng` traits that `hpke` asks for follow from `rand_core`'s blanket implementations. `mailbox_format` names these traits through `hpke`'s own re-export, `hpke::rand_core`, so the crate's `Cargo.toml` gains no `rand_core` line. The re-export is the exact crate version that `hpke` takes its random source from, so the traits match by construction. HPKE then gives the same bytes for the same seed, key and plaintext. No public `hpke` API takes an ephemeral key: `Kem` has only `encap` and `encap_with_rng`, and the deterministic encapsulation exists only in its test code. So a seeded random source is the only public route. A known-answer test pins it: the same seed, key and plaintext give the same sealed bytes, and a different seed gives different bytes that open to the same plaintext.
2. **Keep the proof.** The router keeps a deposit proof per deposit, and `obligation` reads it (see [The send path](#the-send-path)).

```text
DepositProof {
  proof_version:     1
  receiver_record:   string     // the issuer's signed service record the sender used (SignedEndpointInfo)
  binding:           string     // the signed record that names destination (see the table
                                // below): an issuer-signed version, or the holder's request
  destination:       string
  sender:            string     // the depositor's member master DID
  deposit_id:        string
  ttl_secs:          u64
  seal_seed:         string     // base64url, 32 bytes
  plaintext:         string     // base64url of the exact sealed plaintext (the SealedContent JSON)
  stored_receipt:    Receipt    // Stored, with its proof
  final_receipt:     Receipt or absent   // delivered (signed), or rejected (signed or not), when it came
}
```

**The check.** It is written for any record R that travels through a mailbox with "deposit first", because the deposit proof is also the countersign of [Countersigns for every record](#countersigns-for-every-record). Given R and a deposit proof P, a verifier on any node accepts "a mailbox stored a message that carries R, for destination X, at `T = P.stored_receipt.at_secs`" only when every step passes:

1. `P.receiver_record` verifies as a signed service record, and was inside its validity at T. Its service id equals `P.destination`. `P.binding` verifies and names `P.destination` as the row of the table below says. This ties X to a person by a record that person signed. The record names a mailbox M and a mailbox key K.
2. `P.stored_receipt` verifies as a `StoredStatement` signed for M, with `destination`, `sender`, `deposit_id` and `ttl_secs` equal to P's.
3. Sealing `P.plaintext` to K with `P.seal_seed` gives bytes whose SHA-256 equals `sealed_hash`.
4. `P.plaintext` passes the receiver's **whole** open check, run with T as "now" and the open time-to-live limit: `check_signature` (with `P.destination` and `P.deposit_id`) and `check_sender` (the sender's certificate at the send time, and the send time not older than T minus the time-to-live and the skew, and not later than T plus the skew). `mailbox_format` exports both as one pure function, `verify_message(plaintext, destination, deposit_id, at_secs)`. The sender master it names equals `P.sender`. So the message is one the receiver's router would open and accept, as far as anything but a later revocation can tell.
5. Its interface is `obligation`'s, its method is `invoke`, and the JSON request inside is the method of R's row below, with R byte-identical at the place that row names.
6. R verifies, and its signer is the party of R's row. `R.issued_at_secs` is not more than 24 hours before T. For a demand, T is also not later than `R.answer_by_secs`. A record signed long before it was deposited would not show its own time, and a demand signed long before would leave the issuer less than the full notice, so neither counts.

| R | Signer | Destination X, and what binds it (`P.binding`) | Method, and where R sits |
| --- | --- | --- | --- |
| `eep-demand` | the holder of the version R names | the issuer's obligation address: the `issuer_address` of an issuer-signed version of the EEP | `obligation.demand`, `demand` |
| `eep-split-request` | the holder of the version R names | as for a demand | `obligation.split`, `request` |
| `eep-holdings-request` | the holder | as for a demand, with any issuer-signed version that names the holder | `obligation.holdings`, `request` |
| `eep-acknowledgement` | the holder | as for a demand | `obligation.acknowledge`, one of `acknowledgements` |
| `eep-decline` | the issuer | the holder's obligation address: the `reply_to` of the holder-signed request that R answers | `obligation.deliver`, one of `records` |
| *M08H:* `eep-reissue-request` | the new holder, or the old holder | as for a demand | `obligation.reissue`, `request` |
| *M08H:* `eep-endorsement` | the old holder | as for a demand | `obligation.reissue`, `endorsement`. The 24-hour rule of step 6 does not apply: the stored time only shows that the endorsement existed then |

7. If `P.final_receipt` is a `delivered` receipt, it is checked as the sender checks one today (`Receipt::verify_signed`): its certificate's master equals `P.destination`, the signature is over the statement rebuilt from `P.deposit_id`, `P.sender`, the message hash of `P.plaintext`, the state and its time, and the time is not before the send time minus the skew. A receipt that fails this is ignored.

What this shows a third party: the record's content, which is the point. The seed opens this one message only. It reveals nothing about the mailbox key. A sealed message is 64 KiB at most, so the proof is small.

What it does not show: that the issuer's node ever collected the message. Only the `delivered` receipt, signed by the issuer's instance, shows that. Nor can it show that the sender's instance key was not revoked when the issuer opened the message. A verifier checks the sender master's anchor at the time it verifies, with the same time rule as for records: an instance key revoked as `retired` is valid for a message whose send time is before `effective_from_secs`, and one revoked as `compromised` is valid only when the `stored` time T, a third party's time, is before `effective_from_secs` (OB-56). A routine `revoke-instance` after a redeploy writes `retired`, so it never throws away earlier proofs.

**Framing.** Step 3 rebuilds the exact bytes, so garbage does not verify. Step 4 refuses a well-formed message that the issuer's router must refuse (`BadCertificate`, `TooOld`, `FromFuture`), which the mailbox cannot see. The remaining trust is in the issuer's signed service record: if the issuer named a mailbox, it is responsible for it while the record is valid.

#### No answer

A demand's `answer_by_secs` is its signing time plus the redemption notice (7 days). When it passes with no decline and no quote that answers it, the demand is `unanswered` on both nodes. The evidence the holder holds decides how strong it is:

| Evidence the holder holds | What it shows | Strength |
| --- | --- | --- |
| a signed decline, with or without a reason | the issuer answered "not now" | the reader judges; normal |
| the issuer's signed `delivered` receipt, and no answer | the issuer's node received the demand and did not answer | negative |
| a `stored` receipt and a deposit proof, and an unsigned `rejected(call_failed)` | the issuer's node collected the demand, and its service answered with an error | not counted against the issuer: the error may be the host's, not the issuer's (service mailbox change, `D-C6-3`) |
| a `stored` receipt and a deposit proof, and no final receipt, or an `expired` one, and no later direct delivery | the demand waited for the issuer, who never collected it | weaker negative |
| a direct delivery that succeeded (the issuer had no mailbox, or dropped it), and no answer | to the holder: the issuer's node received the demand. To a third party: nothing it can check | none |
| a call that never got through before `answer_by_secs` (the issuer had no mailbox) | the two nodes were never online at the same time; the holder may have been the one offline | none, and not counted against the issuer |
| the demand only (a lost proof) | nothing a third party can check | none |

When a demand has evidence for more than one row, the first row that applies, from the top, sets the level. So a direct delivery that came after an `expired` receipt reads "received by the issuer's node, no proof", not "stored, never collected". A third party sees only what the holder shows it: a holder who shows the deposit proof and hides the later direct delivery gets the weaker negative level. Nothing the issuer holds can correct that, which is a limit of the evidence.

The Hub shows each level with its own words (OB-23). It never shows "no answer" as a decline, never says "never collected" for a `rejected(call_failed)`, and never shows "could not reach the issuer" as the issuer's fault. The overview's rule "no answer is weaker negative evidence than a signed decline" is the fourth row.

### An issuer or holder with no mailbox

`obligation` may run without a mailbox (open question 13, reversed by the owner on 2026-11-26). A mailbox gives limited protection anyway: the issuer can drop it later, and a mailbox operator can drop the receiver. So the deploy does not fail. It warns.

**What changes when the issuer's record names no mailbox.**

- **Every call goes direct.** There is no deposit, so no `stored` receipt and no deposit proof. "Deposit first" has no effect.
- **A demand waits in the holder's own outbox.** The proxy outbox retries it until `answer_by_secs` ("retry until" in [The send path](#the-send-path)). It arrives only when both nodes are online at the same time. Two phones that sleep may never be. Then the demand ends `unanswered` with the level "could not reach the issuer", which is not counted against the issuer, because the holder may have been the one offline.
- **The "no answer" evidence is weaker.** A third party can check nothing about delivery: the rows of [No answer](#no-answer) for a direct delivery all have strength "none". The holder's own node still knows whether a direct call got through, and its Hub says so.
- **Acknowledgements have no third-party time.** By open question 17, a third party shows every acknowledgement of this issuer's EEPs as "acknowledged, time not checked". The issuer's own node is not affected: it checks against its store.
- **Demands and requests have no countersign.** After a `compromised` revocation of the holder's key, a demand that went direct stops counting as evidence (OB-49).
- **What still works:** issue, acknowledgements, redemption inside a conversation, set-off, split, expiry, holdings requests, and every rule on the issuer's own node. A quote already travels through the conversation outbox, which retries for 30 days.

**A holder with no mailbox.** The same holds in the other direction. The issuer's declines and delivered records wait in the issuer's outbox (retry until 30 days after signing) and arrive when both nodes are online. A decline then has no third-party time. The holder's acknowledgement of it still counts as its countersign ([Countersigns for every record](#countersigns-for-every-record)).

**When the issuer drops its mailbox later.** A deposit proof made while the issuer's record named the mailbox still verifies, because step 1 of [the check](#which-demand-the-receipt-covers) uses the record that was valid at the stored time. New calls go direct. A demand still waiting in the dropped mailbox is not lost: the control plane's `unregister` turns every message of the queue into an `Expired` receipt, the holder's router does not accept that receipt as final (`judge` answers "retry"), and the outbox goes back to direct attempts. The issuer's new record names no mailbox, so "retry until" keeps the call alive to `answer_by_secs`. When both nodes are online in time, the demand is delivered directly, and the level reads "received by the issuer's node, no proof" (see the order in [No answer](#no-answer)). When they are not, the holder keeps its `stored` receipt and deposit proof, and the level reads "stored, never collected". That is right: the issuer named the mailbox and dropped it with the demand inside. A mailbox operator that drops the issuer's queue gives the same reading, and a reader cannot tell the two apart. This follows the rule of [Framing](#which-demand-the-receipt-covers): the issuer is responsible for the mailbox its record names.

**Where the warning appears** (recommendation):

- **At deploy, for the operator.** Today the manifest compiler refuses a service that lists `mailbox_methods` and has no mailbox (`D-C6-5`), and `obligation`'s manifest lists them, so a deploy without a mailbox would fail at compile. E3 removes that refusal from `validate_plan_member_settings` (the compiler and the supervisor's plan check). A listed method with no mailbox has no effect, because the methods reach the substrate only inside the mailbox credentials. `roymctl app deploy` then prints a warning for every public service that lists `mailbox_methods` and is deployed with no mailbox: "`<service>` has no mailbox; callers reach it only while it is online". The rule is generic, not Roym's. The deploy still succeeds. `roymctl svc deploy` keeps its refusal of `--mailbox-method` without `--mailbox`: there the operator types the methods for one service, so the pair is a usage error, and Roym is not deployed that way. An explicit `auto` that finds no mailbox still fails as today (`D-C7-6`), because the operator asked for one.
- **In the holder's Hub.** The EEP in the wallet, and the demand screen, show "this issuer has no mailbox: a demand reaches it only while you are both online, and others cannot check when you acknowledged this EEP". The holder's node learns it from `receiver_mailbox` in the deposit status read. Each time a status read gives a value other than `unknown`, `obligation.drive` writes it to the row `mailbox_of:<issuer>` (the mailbox DID or `none`, and the time of the read). The Hub reads that row, and shows the warning only when it says `none`. A value of `unknown` writes nothing, so a failed lookup never shows a false warning, and the row outlives the router's status rows. The acknowledgement of version 1 is always the first such call, so the warning can show before any demand. A probe that delivers the acknowledgement directly learns nothing about the mailbox, so the warning appears only after a status read that resolved the issuer's record and found no mailbox (E3b Deviations).
- **Not in M08E:** a warning on the issuer's own wallet screen, and one before a holder accepts an `eep-issue`. Both need a guest to read a service record's mailbox before any call is sent, and no host function does that today (unverified: the E3 plan checks). A backlog row.

The operator can fix the cause, and the holder carries the risk, so both get the warning.

### Revocations that take effect from a time

Built in slice E1, before EEPs.

**The entry.** Each entry of `MasterAnchorPayload.revoked_keys` changes from a string to:

```text
RevokedKey {
  key:                 string   // the revoked key, in the form today's list holds it (a did:key)
  revoked_at_secs:     u64      // when the master wrote this entry
  effective_from_secs: u64      // at or before revoked_at_secs
  reason:              "retired" | "compromised"
}
```

The wire form is a 4-item JSON array, not an object; the Deviations give the item order.

- `retired`: the key was taken out of use, for example a device was replaced. Its owner still trusts what it signed before.
- `compromised`: someone else may have the key. Signer-written times from it cannot be trusted.
- A lost device with no sign of misuse is `compromised`. Two reasons give two behaviours. More reasons would add none (open question 11).
- `effective_from_secs` cannot be after `revoked_at_secs`. A revocation into the future would let a key keep signing.
- The master anchor is a pkarr DNS record, which is small. Each entry holds
  about 90 bytes in its array form. The measured limit is 7 entries in the
  longest form (a `compromised` entry with 10-digit times and a 64-character
  hex key), with or without a 45-character `revoke_list_registry` link; a
  longer link reduces the count. `revoke_key` refuses
  a new key past the limit with a clear error. A smaller anchor and a full list
  behind an API come with the Hub key-revoke screen (backlog).

**Every reader and writer of `revoked_keys` changes in E1.** The product is not released, so the format changes in place.

| Code | Today | After E1 |
| --- | --- | --- |
| auth service (`crates/auth/src/service.rs`) | refuses a delegated key whose `did:key` or hex public key is in the list | the same, matching `RevokedKey.key` in both forms. A listed key is refused at once, whatever its time and reason. |
| mailbox caller check (`crates/mailbox/src/caller.rs`) | refuses a listed instance DID | the same, at once |
| UCAN edge check (`crates/core/src/dht_registry/revocation.rs`) | refuses a listed audience | the same, at once |
| router handshake (`crates/router/src/handshake.rs`) | refuses a listed temporary key | the same, at once |
| mailbox poll (`crates/router/src/proxy/mailbox/poll.rs`) | ignores a receipt signed by a listed receiver key | the same, at once |
| mailbox pull (`crates/router/src/mailbox_pull/message.rs`) | rejects a message from a listed sender key | the same, at once |
| `RegistryClient::revoke_key` (`client.rs`), and `roymctl` through it | appends a DID | takes a required reason and an optional `effective_from_secs`. For `compromised` the time is required and has no default: `roymctl` asks for the earliest time the person suspects, because every record dated between the real compromise and `effective_from_secs` still counts with a countersign. For `retired` it defaults to now. A repeat for a key already listed is a no-op when it asks for `retired` with no explicit time; an explicit stricter entry (`retired` → `compromised`, or an earlier time) replaces that key's entry; a weaker one is refused. Keeps every other entry unchanged (OB-61). |
| the supervisor's `revoke-instance` | appends the derived instance DID | appends it as `retired`, `effective_from_secs` = now. An instance key signs no person's records, so the reason only matters for the record verifier. |
| `mailbox/test_support.rs` | builds a list | builds entries |

These readers check live keys, so for them a revoked key stays refused at once. Only the record verifier uses the time (OB-50).

**The rule.** For a record R with signing key K (the certificate's `temporary_did`), issuer master M and signer-written time t = `R.issued_at_secs`:

1. If no entry of **M's** anchor names K, R is checked as today. An entry in any other master's anchor has no effect on R.
2. If the entry is `retired`: R is valid only when t < `effective_from_secs`.
3. If the entry is `compromised`: R is valid only when the verifier holds a countersign C of [Countersigns for every record](#countersigns-for-every-record), and C's time is before `effective_from_secs`. A countersign that itself needs a countersign does not count, so the check never chains. A countersign also counts only when its own signing key verified with status `good`: an anchor that cannot be read for the countersigner makes the countersign not count.

`RevocationSource` changes so that a check names the master: `check_key(master, key)` returns the entry of `master`'s anchor that names `key`, or none. The flat `RevocationSet` is replaced by a map from master to entries. Without this, a holder could list the issuer's delegated key in its own anchor and make the issuer's records fail. `verify` applies steps 2 and 3 to the signing key. The check on the issuer DID itself keeps today's meaning. Steps 1 to 3 are in `signed_record`, so every caller gets them. In M08E only `obligation` passes a revocation source and countersigns (open question 12).

**Reading the anchor.** A guest cannot read a master anchor today. E1 adds one host function that returns the revoked-key entries of a master DID, with a short cache, so that `obligation` can build a `RevocationSource`. An anchor that cannot be read gives revocation status `unknown`, as today (OB-4). Catch-up is the exception: it needs a known answer (see [Restore](#restore-from-an-old-backup)).

An anchor older than 24 hours still gives the entries it lists, because a published revocation stays true. But "not listed" counts as known only for an anchor at most 24 hours old; for an older anchor the status is `unknown`. A replay of an old anchor can hide a newer revocation, and only the "not revoked" conclusion can be wrong.

#### Countersigns for every record

A countersign is a record, made by another identity than R's signer, that names R and carries a time. These count:

| Countersign | Counts for | Its time |
| --- | --- | --- |
| an `eep-acknowledgement` by the other party, naming R's `record_id` | EEP versions and declines (signed by the issuer, acknowledged by the holder) | the acknowledgement's `issued_at_secs`, written by the acknowledging party |
| a mailbox `stored` receipt with a deposit proof whose plaintext carries R, checked by [the deposit proof check](#which-demand-the-receipt-covers) with R's row of its table | any record the signer sent through a mailbox with "deposit first": demands, split and holdings requests, declines, acknowledgements | the mailbox's `at_secs`, written by a third party |
| the receiver's signed `delivered` receipt with that deposit proof | the same | the receiver's `at_secs` |
| *M08H:* an `eep-reissue-request` by the new holder, naming R | an `eep-endorsement` | the request's `issued_at_secs`, written by the new holder |
| *M08H:* an `eep` version or an `eep-reissue-refusal` that names R | an `eep-endorsement` | the record's `issued_at_secs`, written by the issuer |

So every record of this document can survive a later `compromised` revocation of its signer's key: an EEP version and a decline by the holder's acknowledgement, and a demand or request by its deposit proof. A record with no countersign stops counting as evidence after such a revocation, and the Hub shows it as "signed with a key revoked as compromised" (OB-49).

**What this protects, and what it does not.** An honest holder's EEP survives a later compromise of the issuer's key, because the holder acknowledged each version when it got it. But the acknowledgement's time is written by the acknowledging party. A forger with the stolen key can make a second identity of its own act as "holder" and sign a back-dated acknowledgement of a forged version. The issuer's own node stops this: the issuer is the single writer, so it declines a demand for an EEP it never wrote. A third party (an M08G reader, an M08H receiver) cannot see the issuer's store. For it, an acknowledgement by an identity it has no other reason to trust is weak. The one time a forger cannot write is a mailbox's `stored` time, and acknowledgements go "deposit first", so an honest acknowledgement usually has one. Even that time protects only as far as `effective_from_secs` is right: a forger can deposit a forged acknowledgement at any time between the real compromise and `effective_from_secs`. So, by the owner's decision on open question 17 (2026-11-26), a third party counts an acknowledgement at full strength only when it comes with such a third-party time: the `stored` receipt of the acknowledgement's own deposit, with its deposit proof. Without one, the third party's Hub shows "acknowledged, time not checked". The issuer's own node keeps the overview's rule, backed by its store. An issuer with no mailbox gives its holders no such time (see [An issuer or holder with no mailbox](#an-issuer-or-holder-with-no-mailbox)).

When both the issuer's and the holder's keys are compromised before the acknowledgement's time, nothing a node holds can save the version. That is a limit too.

### Restore from an old backup

**Recording a restore.** `obligation.export` writes, inside its own section of the bundle, the time the export started (`export_started_at_secs`). The section is covered by the manifest's digest, which the person signs, so the time is signed too. The manifest's own `issued_at_secs` is not used: it is signed at the end of the export, and a version signed during the export would be in neither the bundle nor after that time. `obligation.import` restores a backup bundle. It then creates a row `restore:<n>` with `backup_at_secs` (= `export_started_at_secs`) and `restored_at_secs` (now). Only these rows make a restore "known". A node with no such row has never restored.

**Catch-up.** A holder shows the issuer a version w that is newer than the issuer's latest stored version of that EEP, or a version of an EEP the issuer has no record of at all (an EEP made after the backup): in the `version` of a demand or a split request, or in the `versions` of an acknowledgement call. Catch-up runs before the `eep-unknown` and `not-holder` checks (OB-53). The issuer accepts w as its new latest version only when all of these hold, against the latest known restore:

1. w verifies, with `issuer_did` equal to this node's person. For an EEP with no record at all, w's chain needs no earlier version: w alone says who holds it now.
2. `w.issued_at_secs` > `backup_at_secs`. A version from before the backup should be in the backup, so an unknown one is a forgery or a bug.
3. `w.issued_at_secs` < `restored_at_secs`, with no allowance. A version after the restore would be in the node's own new state. Both times come from this node's own clock, so no skew applies.
4. The issuer's own anchor was read now, and no revoked-key entry of it has `effective_from_secs` ≤ `w.issued_at_secs` for the key that signed w, whatever its reason. When the anchor cannot be read, the node signs nothing, keeps the request, and runs the check again on the next `obligation.drive`. Catch-up is never allowed on an `unknown` revocation status.
5. The issuer has signed no version of this EEP since the restore. If it has, w and the issuer's newer version both continue from stale state: this is a fork (see below), not a catch-up.

When all hold, the node stores w as the latest version, marked `caught-up`, and appends an `eep-caught-up` log entry. The versions between the issuer's old latest and w stay missing. The node does not need them: w alone is the issuer's signed statement of who holds the EEP now. When a rule fails, the node declines with `version-unknown`, and the holder keeps the issuer-signed newer version as proof that the issuer's records are behind.

Without a known restore, every unknown newer version is declined with `version-unknown`. This is the overview's rule. It stops a person with a leaked, expired delegated key from writing a back-dated "newer version", because the verifier trusts the signer-written time (OB-29).

**Known limit.** A key that leaked and is not revoked, whose certificate window ends after the backup time, can still sign a version dated between the backup and the end of that window. The window is short (a delegated key's certificate), and it is open only right after a restore. Revoking such a key as `compromised` closes it.

**Claims are lost too.** A restore from an old backup also loses claim rows taken after the backup. Until the holder shows a newer version, a second agreement could claim a version that an earlier agreement already returned. This is the same kind of stale state as a stale reissue: visible, not prevented. The holder's node knows the version was returned and refuses to sign it again (OB-46), so in M08E only a holder that also lost its data can meet it. It is in the deferred backlog. (Changed by M08H: a reissue can be lost in the same way. Then two holders can each have a version v+1. See [Settling a fork](#settling-a-fork).)

**In-agreement records after a restore.** Before `transaction` asks `obligation` to sign version 1, a closing version or a reinstatement, it looks in the conversation for its own `eep` card with the same `(eep_id, version)`. If it finds one, `obligation` stores that record and signs nothing (OB-22). This is the agreements document's rule "the writer's records after a restore", applied to EEP versions.

**The holder's restore.** A holder that lost its held versions sends `obligation.holdings` with a signed `eep-holdings-request`. The issuer answers with `obligation.deliver`: the latest version of every live EEP whose holder is the request's signer (OB-33).

#### Forks

A fork is two versions with the same `(eep_id, version)`, both signed by the issuer, with different `record_id` (VX-24).

- `eep.fork-proof { a, b }` verifies such a pair, on any node, and returns the proof.
- The issuer's node checks for a fork whenever it receives a version of its own EEP: in a card, in a holder's message, or in catch-up rule 5. It stores the other version as a fork row and appends an `eep-forked` log entry. Its Hub shows a warning.
- Both versions stay valid claims on the issuer, because the issuer signed both. The outstanding total counts both.
- In M08E a fork can only come from a bug or a restore, because only one holder ever holds an EEP. M08H settles one: see [Settling a fork](#settling-a-fork).
- **Found in H0:** the code does not check for a fork when the version comes in a demand or a split request. H1 adds this check (OB-95).

### Single writer and uniqueness

- **The issuer's `obligation` service is the only writer of the issuer's EEPs.** It writes every version and every claim. No other service and no other node writes them. The holder's node only stores copies, and signs acknowledgements.
- **The fence is a unique insert on `(eep_id, version)`**: row `ver:<eep_id>:<version>` in the collection `eeps`. Every new version, of every cause, is created with this row. Of two writes for one version (for example a close and a reinstatement after a bug, or a split and a close), exactly one succeeds (OB-9).
- **Claims are claim rounds**, as the scheduling extension's seats are. Row `claim:<eep_id>:<version>:<round>` holds the claim, with its owner (an agreement and commitment, or a split request), its quote expiry and its state. Row `free:<eep_id>:<version>:<round>` releases it. No row is ever deleted. To claim, the node reads the highest round. If that round has a `free` row, or no round exists, it creates the next round. Of two claims that race, the unique insert lets only one succeed. Row `key:<agreement>:<commitment_id>:<generation>` names the round for one commitment. The newest generation is in force, and each new round for the same pair adds a generation, as the scheduling extension's `Key` rows do. So a repeated claim finds its round, and a claim after a release takes a new one.
- **All the issuer's rows are in one collection, `eeps`, except the unconfirmed-claim index.** A `create` covers one collection of one service, so keeping versions and claim fences in `eeps` lets a split store its claim, its closing version and its parts in one write. An `open_claims` index collection tracks only unconfirmed claims so `obligation.drive` does not scan `eeps`.

### Rows that grow, and their cleanup

Every row type of `obligation` is listed here, with what bounds it or what removes it. A row whose number a stranger can raise for free must have a cleanup. A fence row (a version, a claim round, a key generation) is never deleted while its EEP lives, because deleting it would reopen the race it closes. Pruning EEPs that ended is a backlog item (see [Expiry](#expiry)).

| Rows | Collection | Who can make one | Bound or cleanup |
| --- | --- | --- | --- |
| `count:<key>:<bucket>` (the limits) | `counters`, its own collection | any verified caller (key = its slot, `slot:<n>`); the node itself (key `junk`); holders of known EEP versions (keys `decline:<eep_id>:<version>`, `holdings:<holder>`) | `obligation.drive` deletes every counter row whose bucket is older than the current bucket of its kind, at most 500 rows per run, as `transaction.drive` bounds its work (OB-64). The per-caller limit does not keep one row per caller DID: it counts in a fixed table of 4,096 slots per hour bucket (keys `slot:<n>`), so at most 4,096 such rows exist per bucket, and a new caller is never refused for being new (OB-65). A holdings request from a signer that holds no live EEP of this issuer gets an error only and makes no row. |
| `ver:`, `fork:` | `eeps` | only the issuer's own signatures | bounded by the EEPs the issuer issued and split, and splits are limited (64 live EEPs of one issuer per holder). Kept: they are the records. |
| `claim:`, `free:`, `confirmed:`, `key:…:<generation>` | `eeps` | only `transaction` on this node, for agreements this node signs | bounded by the agreements the issuer itself signs that return the version. Kept while the EEP lives: they are the fence. |
| `claim:<eep_id>:<v>:<r>` (open-claim index) | `open_claims` | only `obligation.claim` on this node | at most one row per currently unconfirmed claim round; written before the `eeps` fence and deleted when `claim-confirm` confirms it, `claim-release` frees it, or `obligation.drive` frees it (or drops an overdue entry whose `claim:` row is absent). Rebuilt from `eeps` on `obligation.import`. |
| `req:`, `reqsend:` (split requests) | `eeps` | the holder of a live version, once per version (the split's claim makes a second split of that version fail) | bounded by the versions. Kept with the EEP. |
| `holdreq:`, `holdingsend:` (holdings requests) | `eeps` | the holder of an issued EEP, capped at once per holder per hour (OB-58) | `obligation.drive` deletes the `holdingsend:` chunk rows and then `holdreq:` 30 days after `created_at_secs` once every chunk's send is final and read. |
| transfer `answer:`, `refusal:`, `refsig:`, `done:`, `late:`, `refusalwait:`, `anssend:` | `eeps` | a transfer request or a refusal | `obligation.drive` deletes them 30 days after the later of the EEP version's expiry and the endorsement's end (or creation when no version row exists), at most 200 rows a run. `anssend:` carries its creation time for this. |
| issuer-side demand rows | `eeps` | the holder of a known EEP version that passes the automatic checks | at most one open per (EEP, version). `obligation.drive` deletes a demand row 30 days after it reaches a final state (or 30 days after `answer_by_secs` for `received`), after deriving its `eep_log` entries. The holder keeps the signed evidence; the issuer keeps its log entry. |
| `decline:` | `eeps` | a person's decline, or a coded decline for the holder of a known EEP version | coded declines are capped at 5 per (EEP, version) per day bucket (OB-59). `obligation.drive` deletes a coded decline row and its `declrec:` row `max(answer_by_secs, decline envelope issued_at_secs) + 30 days` after signing: the holder holds the signed decline, which is the evidence. A person's decline row is kept: one per demand the person answered. |
| `out:`, `sent:`, `gc:` | `eeps`, `held`, `outbox` | only this node, one per record it signs to send | `obligation.drive` deletes a holder `out:`/`sent:` pair 1 day after `sent:` exists once no send row using that key is still open, and deletes an issuer `out:`/`sent:` pair and its `outbox` `gc:` entry 1 day after `sent_at_secs` once the send is final and read. The proxy outbox owns retries from then on. |
| `restore:` | `eeps` | the owner's own restore | one per restore. Kept. |
| `held:`, `ack:` | `held` | an issuer's `deliver` or an `eep` card, only when it answers a request this node sent or extends a chain it holds (OB-43); junk is dropped and makes no row | bounded by the EEPs this node really holds. Kept. |
| holder-side demand rows and their deposit proofs | `held` | only this node's person | at most one open demand per (EEP, version) (OB-47). One proof per deposit, and the proxy outbox makes few deposits per call (its retry schedule). Each demand also holds one offering envelope: a payload of at most 64 KiB, plus its signature and delegation certificate, kept with the demand as evidence. So these rows grow by about one envelope (a little over 64 KiB at most) for every demand ever made, not per open demand. Only this node's person makes a demand, at most one open per (EEP, version) (OB-47), so the growth is the person's own action. Kept, because the signed envelope is the evidence of the price the holder saw. |
| junk wire calls (unknown EEP, non-holder) | none | anyone | no row, only the counters above (OB-42). |
| limit settings | `settings` | only this node's person | owner action. Kept. |
| `mailbox_of:<issuer>` | `held` | only this node, from its own status reads | one row per issuer of an EEP version this node holds; it is overwritten, never added again. Kept, as the versions it is about are kept. |
| `eep_log` entries | `eep_log` | derived from the rows above | only ever created, as the agreements document decided for its log. Bounded by the number of demands ever received plus EEP, version and fork events: ended demand rows are deleted 30 days after they end while their log entries stay; coded declines make no log entry (see [The event log](#the-event-log)). |
| deposit status rows in the router | the router's outbox store | this node's own queued calls | kept for the life of the outbox row plus 14 days (see [The send path](#the-send-path)). |

### Write order and crash recovery

Two rules from the agreements document hold for every step here:

- **A signed record is made once.** The node signs, then stores the record with a unique insert before it sends it. If the row already exists, it uses the stored record and signs nothing new.
- **The row that ends a step is written last.** Sending is driven by stored `out:` rows, which are created in the same write as the record. `obligation.drive` hands each `out:` row that has no `sent:` row to `proxy.enqueue`, and creates `sent:` as soon as `enqueue` accepts it. From then on the proxy outbox owns the retries (see [The send path](#the-send-path)). A crash before `sent:` makes the next drive enqueue again with the same idempotency key, and the receiver answers a repeat from its fence.

Where a step spans more than one service, the order is:

| Operation | Steps, in order | Crash recovery |
| --- | --- | --- |
| **Issue** (issuer node) | 1. `transaction`, on the formed agreement, looks for its own `eep` card of version 1 in the conversation. 2. It calls `obligation.issue`, with the found card if any. 3. `obligation`, if `ver:<id>:1` exists, returns it. Else it uses the found card, or signs version 1, and creates `ver:<id>:1`. 4. `transaction` sends the `eep` card (`conversation.send` is idempotent per record). | A crash before step 3's create signs nothing that was sent. A crash after it reruns step 2 on the next sync, which returns the stored version. A crash after the send, then a restore from an old backup, finds the card in step 1. |
| **Claim** (issuer node, inside the writer's decision or `agreement.accept`) | 1. `transaction` calls `obligation.claim`. 2. `obligation` creates `claim:<id>:<v>:<r>` and `key:<agreement>:<commitment>:<g>` in one write. 3. `transaction` continues with the agreements document's steps (other reservations, then confirm, then countersign). 4. `obligation.claim-confirm` marks the claim with a new row `confirmed:<id>:<v>:<r>`, or takes a new round for a freed one (see [The claim](#the-claim)). | The agreements document's recovery reruns the decision. `claim` is idempotent while the round of the newest `key:` generation holds; `claim-confirm` is idempotent on `confirmed:`. An unconfirmed claim is released by `obligation.drive` only after the quote's expiry plus 30 days. |
| **Release** | `obligation.claim-release { why }` creates `free:<id>:<v>:<r>`, only when the round is the one the newest `key:` generation names and no `ver:<id>:<v+1>` exists. A confirmed round is freed too, because `transaction` calls release only for a deal that ended or a cancelled `eep-return`. The drive's safety net frees only an unconfirmed round. | Idempotent. A release that fails is tried again by the next sync of `transaction`, as for reservations. |
| **Resolve a return** (issuer node) | 1. `transaction` sees the rule of [Resolving a return](#resolving-a-return) satisfied, and looks in the conversation for its own `eep` card of version v+1 of that EEP. 2. It calls `obligation.resolve-return { agreement, commitment_id, outcome }`, with the found card if any. 3. `obligation` checks that the claim round of the newest `key:` generation holds, then creates `ver:<id>:<v+1>`. No `out:` row is needed: the version goes as a card. 4. `transaction` sends the `eep` card. | As for issue. If `ver:<id>:<v+1>` exists with another cause, the node records a conflict in its log and keeps the stored version. Its own code never makes one: the claim is the only path to v+1. |
| **Split** (issuer node, on `obligation.split`) | 1. Verify the request and run the checks. 2. If `req:<request record_id>` exists, re-queue its stored results and stop. 3. Sign the closing version and every part. 4. `create` in `eeps`, in one call: `claim:<id>:<v>:<r>` (owned by the request), `ver:<id>:<v+1>`, `ver:<part>:1` for each part, `req:<request>`, and one `out:` row naming all the records for `reply_to`. At most 20 rows (1 claim, 1 closing version, 16 parts, 1 `req:`, 1 `out:`). 5. `obligation.drive` delivers. | If step 4 fails because a row exists (a claim or a version won the race), the signed records were never stored or sent, and are dropped. The node answers the request with a decline (`eep-claimed` or `version-superseded`). After step 4, a repeat request finds `req:` in step 2. |
| **Decline** (issuer node) | 1. Sign the decline. 2. `create` `decline:<demand record_id>` and its `out:` row. 3. Drive sends. | A repeat finds `decline:` and signs nothing new. |
| **Receive a version** (holder node) | 1. `transaction` files the `eep` card, or `obligation.deliver` receives a record. 2. `obligation` verifies it and creates `held:<id>:<version>` in collection `held`. 3. It signs an acknowledgement and creates `ack:<record_id>` with its `out:` row in the same collection. | A repeat finds `held:` and `ack:`, and signs nothing new. |
| **Demand** (holder node) | 1. `demand.send` signs the demand and creates `demand:<record_id>` and its `out:` row in `held`. 2. Drive enqueues it, deposit first. 3. Drive reads the deposit status, and stores each new proof and receipt on the demand row. | A crash before the send makes the next drive send. The receiver dedups by the idempotency key (the demand's `record_id`). |

### States

#### The EEP, on the issuer's node

```text
              claim                         close (v+1, closed)
   live ──────────────▶ claimed ───────────────────────────────▶ closed (final)
    ▲  │                   │  │
    │  │ expires_at passes │  │ reinstate (v+1, live, same holder)
    │  ▼                   │  └──────────────────────────────▶ live (version v+1)
    │ expired (final for   │
    │  the issuer's duty)  │ release (no new version)
    └──────────────────────┘
   live ── split (claim and closing version in one write) ──▶ closed (final);
                                                              each part starts live
```

| State | Means | Ways out |
| --- | --- | --- |
| `live` | the latest version is `live`, no claim holds, the expiry has not passed | claim → `claimed`; split → `closed`; the expiry passes → `expired` |
| `claimed` | a claim round holds for this version | release → `live` (same version); close → `closed`; reinstate → `live` (v+1). A claim always ends. An unconfirmed one ends by release at a certain end of the deal, by release 30 days after the quote's expiry when the deal only reads `expired`, or by the drive's safety net at the same time. A confirmed one ends by [Resolving a return](#resolving-a-return) when the issuer's other commitments are final, by a release with `why: deal-ended` (the deal did not form after the confirm) or `why: commitment-cancelled` (the `eep-return` ended `cancelled`), or, when the writer's snapshots stop, by the issuer's own tick at the `eep-return`'s track end (which holds `RESOLUTION_WINDOW_SECS`) plus `ISSUER_TICK_GRACE_SECS`. |
| `closed` | the latest version is `closed` | none: final |
| `expired` | `expires_at_secs` has passed with no claim | none: final. A claim taken before the expiry stays in `claimed` and resolves as usual. |

A fork is a flag on the EEP, not a state. Both versions keep their own state.

On the holder's node, the same states are shown from the versions the holder holds. The holder does not see the issuer's claim rows. It sees "returned in agreement X" from its own agreement.

#### The demand

```text
 sent ──▶ deposited ──▶ delivered ──▶ quoted     (final)
   │          │    │        │   └──▶ declined    (final)
   │          │    │        └──────▶ unanswered ──▶ answered-late (final)
   │          │    └─▶ call-failed ─▶ quoted | declined | unanswered
   │          └────────────────────▶ unanswered
   └───────────────────────────────▶ unanswered
 any state before an answer ──▶ undeliverable (final)   // a signed rejected receipt
```

| State | Means | Ways out |
| --- | --- | --- |
| `sent` | the holder's node signed and queued it | deposited, delivered, quoted, declined, unanswered at `answer_by_secs`, undeliverable |
| `deposited` | the issuer's mailbox signed a `stored` receipt | delivered, quoted, declined, unanswered at `answer_by_secs`, undeliverable |
| `delivered` | the issuer's signed `delivered` receipt came, or a direct call succeeded | quoted, declined, unanswered at `answer_by_secs` |
| `call-failed` | an unsigned `rejected(call_failed)` came: the issuer's node collected it, and its service answered with an error | quoted, declined, unanswered at `answer_by_secs` |
| `quoted` | a quote that answers it was filed | none: final. The deal goes on as a deal. |
| `declined` | a signed decline was filed | none: final |
| `unanswered` | `answer_by_secs` passed with no answer | a late quote or decline → `answered-late` |
| `answered-late` | an answer came after `answer_by_secs` | none: final. The answer is kept and shown with its date. |
| `undeliverable` | a signed `rejected` receipt came (for example the issuer's key was revoked, or the method is not eligible) | none: final |

`deposited`, `delivered`, `call-failed` and `undeliverable` come from the deposit status read of [The send path](#the-send-path).

A demand to an issuer with no mailbox never reaches `deposited` or `call-failed`. Its `delivered` means that a direct call got through. One that never got through ends `unanswered` at `answer_by_secs` (see [An issuer or holder with no mailbox](#an-issuer-or-holder-with-no-mailbox)).

The issuer's node keeps the states that apply to it: `received`, then `quoted`, `declined`, `unanswered` (its Hub shows "you did not answer"), or `answered-late`.

### Records

All records are version 1. Limits follow the agreements document where a field is the same.

**`eep`.** See [The EEP record](#the-eep-record).

**`eep-acknowledgement`.** Signed by the holder, for each EEP version that names it as holder and for each decline it receives. The envelope's `subject` is the acknowledged record's `record_id`. No expiry. It is the countersign of [Countersigns for every record](#countersigns-for-every-record).

```text
EepAcknowledgementPayload {
  acknowledges:  "rec_…"           // the record acknowledged; equals the envelope subject
  record_type:   "eep" | "eep-decline"
  eep_id:        "eep_…"
  version:       u32
  issuer_did:    string
  holder_did:    string            // equals the envelope issuer; for a version, its holder_did
}
```

**`eep-demand`.** Signed by the holder of the version it names. Envelope expiry equals `answer_by_secs`.

```text
EepDemandPayload {
  eep_id:               "eep_…"
  version:              u32
  eep_record:           "rec_…"
  issuer_did:           string
  intent_id:            string           // the issuer's offering the holder wants
  intent_record:        "rec_…"          // the offering version the holder saw
  variant_id:           string | null    // the variant the holder wants; null when none
  note:                 LocalText | null // 512 bytes; for example "2 kg, after Monday"
  conversation_address: string           // where the issuer may open a conversation to quote
  reply_to:             string           // the holder's obligation address
  answer_by_secs:       u64              // issued_at_secs + REDEMPTION_NOTICE_SECS
}
```

- **Shape.** Both nodes' demand validators check `intent_id` with the intent id shape (the `int_` prefix and the record-id rules, `is_intent_id` in `crates/roym_core/src/intent.rs`) and `variant_id`, when present, with the as-listed token rule: 1 to 32 characters of `[a-z0-9-]` (`MAX_VARIANT_ID_LEN`, `crates/roym_core/src/intent/variants.rs`). A demand that fails is refused when it is made and when it is filed.
- **The offering envelope.** `demand.send` takes `{ eep_id, version, intent_envelope, variant_id }`; the Hub passes the offering envelope it showed the person. Before it signs, `obligation` verifies the envelope: its signature, its signer is the issuer of the EEP version, and its record is an intent of kind `offer`. It then takes the demand's `intent_id` from the envelope's `payload.intent_id` and `intent_record` from its `record_id`, so the two cannot disagree with the kept envelope. It refuses an envelope that fails with `offering-invalid`, and a `variant_id` that the version does not hold with `variant-unknown`, the code the as-listed path already uses ([as_listed.rs:120](../../../../crates/roym_core/src/intent/as_listed.rs#L120)). It keeps the verified envelope on the demand row. The issuer's node does not check `variant_id`: the person may quote any variant.
- `note` is not hidden. A demand may become evidence, so the Hub tells the holder that the note may be shown to others.
- One open demand per (EEP, version) on the holder's node. A second `demand.send` for the same version while one is open is refused with `demand-open`.

**`eep-decline`.** Signed by the issuer.

```text
EepDeclinePayload {
  answers:     "rec_…"          // the demand or split request declined
  eep_id:      "eep_…"
  version:     u32
  holder_did:  string           // the signer of the declined request
  code:        string | absent  // from the automatic decline codes; absent for a person's decline
  reason:      LocalText | null // 512 bytes; a person's optional reason
}
```

A decline with a `code` states a fact the node checked. A decline without one is the issuer's choice, which a reader judges by the earnest-effort rule.

**`eep-split-request`.** Signed by the holder.

```text
EepSplitRequestPayload {
  eep_id, version, eep_record, issuer_did
  parts:       [ { face_value_minor: i64, holder_did: string | null } ]
                         // 2 to 16 parts; sum = the version's face value
                         // holder_did null means "the same holder"; M08E refuses any other value
  endorsement: null      // reserved for M08H: the old holder's endorsement of a part to a new holder
  reply_to:    string
}
```

The two reserved fields mean that M08H's partial transfer uses this record as it is, with no second version. (Changed by M08H: a partial transfer uses `eep-reissue-request`, and H1 removes the two fields. See [Partial transfer](#partial-transfer).)

**`eep-holdings-request`.** Signed by the holder.

```text
EepHoldingsRequestPayload {
  issuer_did:  string
  reply_to:    string
}
```

The issuer answers at most once per hour per holder, to bound the work a request can cause. (Changed by M08H: a new field `versions` lists what the holder believes it holds. See [Event log, statement and backup](#event-log-statement-and-backup).)

### Methods

All methods are on the new `obligation` service, reached through `invoke` like every Roym method. Admission uses `roym_core::admit::admit` with a table, as `directory` does today:

```text
pub const WIRE_REACHABLE: &[(&str, WireRule)] = &[
    ("obligation.demand",      WireRule::VerifiedOnly),
    ("obligation.split",       WireRule::VerifiedOnly),
    ("obligation.acknowledge", WireRule::VerifiedOnly),
    ("obligation.holdings",    WireRule::VerifiedOnly),
    ("obligation.deliver",     WireRule::VerifiedOnly),
];
```

Every other method is local-only (`-32013` from another node). M08H adds two wire methods (see [New methods](#new-methods)).

**How wire calls are admitted.**

- **Verified only, never open.** Each of these methods stores something on the receiving node. A verified caller lets the node limit the rate per caller and refuse a caller it blocks. A message from a mailbox always arrives with a verified caller (service mailbox change, `D-C6-6`), so this costs the offline path nothing.
- **The caller is not the principal.** The verified DID names the calling service, never a person (`admit.rs`). The principal is the signer of the record inside the call: the holder for a demand, a split request, a holdings request or an acknowledgement, the issuer for a delivered record. The receiving node checks that signature against the EEP. It does not compare the caller's DID with anything. This follows the standing rule: any verified immediate caller may present a principal's proof, and the receiver is responsible for checking that proof.
- **Answers go to the signed `reply_to`,** never to the caller. A replayed request only sends the answer back to the holder's own service.
- **Mailbox eligibility.** The manifest lists `syneroym-roym:obligation/api@0.1.0#invoke` in `mailbox_methods`. Eligibility cannot be narrower than `invoke`, so the admission table is the real gate. A deferred call to a local-only method is refused with `-32013`, and the mailbox closes it with an unsigned `rejected(call_failed)`.
- **Every wire method is idempotent and returns `{}`.** The idempotency key names one logical answer, not one set of bytes. For `demand`, `split` and `holdings`, it is the `record_id` of the request. For `acknowledge`, a hash of the sorted `record_id`s it acknowledges. For `deliver`, the `record_id` of the request it answers (a demand, a split request or a holdings request) plus the part number when the answer is sent as several calls, or, for an `eep` version sent on its own, that version's `record_id`. So a second holdings request after a second data loss gets a second answer, even when the records are the same. The answer, if any, comes back as a call to the other side's `obligation.deliver`.
- **Limits** (first values to tune):
  - **How limits count.** Every "per hour" and "per day" limit in this document (OB-42, OB-57, OB-58, OB-59) uses a fixed bucket, `floor(now / 3600)` or `floor(now / 86400)`, counted on the receiving node's own clock, with one counter row per key and bucket (for example `count:<key>:<bucket>`, in the collection `counters`). `obligation.drive` deletes rows of old buckets (see [Rows that grow, and their cleanup](#rows-that-grow-and-their-cleanup)). It is not a rolling window, which would need a list of times per key. At a bucket edge, up to twice the limit can pass in a short time; this is accepted, because the limits bound work, not exact rates.
  - A call's request is at most 48 KiB, measured as the request string as sent: the one string argument of `invoke`, with every quote of the envelopes inside it escaped, not the size of the records. The escaping adds about 10 to 20 percent to the records, and the sealed message adds the sender certificate, the signature and the 48 bytes of HPKE, so 48 KiB leaves a small margin under 64 KiB.  A larger set of records (for example a split's 17 versions) goes as several calls. Measured in E3a: one `eep` version with its certificate is 1,279 bytes, one acknowledge call with one acknowledgement and one version is 2,680 bytes, and a call with 16 of each is 41,680 bytes, all under the limit.
  - Each caller may make at most 60 wire calls an hour. The count is kept per slot, not per caller DID: the slot is the first 2 bytes of HMAC-SHA256(node salt, caller DID) modulo 4,096, where the node salt is 32 random bytes that `obligation` makes once and keeps in its data. A caller DID costs nothing, so a row per DID would let fake callers fill any cap and lock out every new caller. With slots, two callers may share a slot and so share the 60, which makes the limit a little stricter for them. The salt is secret, so a caller cannot choose another caller's slot: to block one honest caller, an attacker must fill every slot, about 245,000 calls an hour, which is a flood that no per-caller limit stops. 4,096 is a first value to tune. Over the limit, the call is refused with a rate-limit error, and the sender retries later.
  - Calls that name an unknown EEP or are signed by a non-holder are answered with an error only, sign nothing, store nothing, and count against a limit of 100 an hour for the whole node, whatever the caller (OB-42). A fresh caller DID or a fresh signing key costs an attacker nothing, so only a node-wide limit bounds this.
  - An issuer stores at most one open demand per (EEP, version), and answers at most one holdings request per holder per hour.
- **What `deliver` accepts.** On the holder's node, `obligation.deliver` stores a record only when it answers a request this node sent (it names that request, or it is a version of an EEP named in that request), or it is a version that extends a chain this node already holds. Every other record is dropped, not stored and not acknowledged (OB-43). So a stranger cannot fill a wallet with records. (Changed by M08H: three more cases are accepted: the answers to a reissue on both sides, and a new EEP that settles a fork. See [New methods](#new-methods).)

| Method | Wire | Caller | What it does |
| --- | --- | --- | --- |
| `obligation.demand` | **yes** | a holder's node | Input `{ demand, version }`: the demand and the latest issuer-signed version the holder holds. Verifies both, runs catch-up and then the automatic checks, stores the demand. **Why wire:** a holder who never talked to the issuer, or whose issuer is offline, must reach it (VX-15). |
| `obligation.split` | **yes** | a holder's node | Input `{ request, version }`, as for `demand`. See [Split](#split). **Why wire:** splitting needs the issuer, who may be offline. In M08H the holder may be a stranger, so the conversation is not a path. |
| `obligation.acknowledge` | **yes** | a holder's node | Input `{ acknowledgements: [envelope], versions: [envelope] }`. Stores each acknowledgement of a version or a decline this node wrote. A version the node does not know goes to catch-up. **Why wire:** the acknowledgement must reach the issuer for VX-22, and it may arrive while the issuer is offline. |
| `obligation.holdings` | **yes** | a holder's node | Input `{ request }`. Queues the latest live versions for that holder. **Why wire:** a holder who lost its data may have no conversation left. |
| `obligation.deliver` | **yes** | an issuer's node | Input `{ answers: "rec_…" \| null, records: [envelope] }`: EEP versions, declines. Applies the acceptance rule above, verifies each record against the EEP and its issuer, stores it, and acknowledges new versions and declines. **Why wire:** this is how answers to the four methods above come back. |
| `obligation.can-issue` | no | `transaction` | Input `{ currency }`. Answers `ok`, `no-active-offering` or `currency-not-offered`. |
| `obligation.issue` | no | `transaction` | Input: agreement, commitment id, holder, currency, face value, expiry, optional found card. Returns version 1. |
| `obligation.claim`, `.claim-confirm`, `.claim-release` | no | `transaction` | See [The claim](#the-claim). |
| `obligation.resolve-return` | no | `transaction` | Input: agreement, commitment id, `outcome: close \| reinstate`, optional found card. Returns version v+1. |
| `obligation.receive` | no | `transaction` | Input: an `eep` card's envelope from a conversation. Stores it as held, acknowledges it. |
| `obligation.held-check` | no | `transaction` | Input: an EEP id and version. Answers whether this node holds it as a live version. The holder's node calls it before it signs an `eep-return`. |
| `eep.get`, `eep.list` | no | Hub | The EEPs this node issued or holds, with their versions, state, acknowledgements and demands. |
| `eep.verify` | no | Hub | Verifies an EEP version from anyone, with the revocation rule, and returns the verdict. |
| `eep.fork-proof` | no | Hub | Verifies two versions as a fork. |
| `demand.send`, `.get`, `.list` | no | Hub | The holder's demands, with their state and evidence. `demand.send` takes `{ eep_id, version, intent_envelope, variant_id }`, and keeps the verified offering envelope on the demand row. |
| `evidence.verify` | no | Hub | Input `{ row, record, proof, binding }`. Verifies a deposit proof against the keeper's record, checking the mailbox's `stored` time and current revocations. |
| `demand.decline` | no | Hub | The issuer's person declines, with an optional reason. |
| `demand.answered` | no | `transaction` | Input `{ demand, intent_id, currency, issuer_given }`. Marks a demand `quoted`. On the holder's node it also runs the list price check and answers `{ above: … }`, `within` or `not-checked`; on the issuer's node it always answers `not-checked`. |
| `split.request` | no | Hub | The holder asks for a split. |
| `holdings.request` | no | Hub | The holder asks an issuer for its current versions. |
| `limit.set`, `.list`, `.check` | no | Hub | The per-issuer limit. |
| `obligation.outstanding` | no | Hub | The stated total per currency. |
| `obligation.statement-part` | no | `transaction` | See [The statement hook](#the-statement-hook). |
| `eeplog.list`, `eeplog.rebuild` | no | Hub | As `eventlog.*` in `transaction`. |
| `obligation.drive` | no | the wake | Sends `out:` rows, releases lapsed claims, appends expiry entries. Bounded per run, as `transaction.drive` is. |
| `obligation.export`, `.import`, `.signing-status`, `.install-signing-certificate`, `obligation.ping` | no | Hub, `roymctl` | As in every Roym service. `import` records the restore. |

`transaction` changes, all local-only (AG-31 still holds):

- `quote.set` and `verify_quote` accept the two EEP kinds and the `eep` field, by [The `eep` commitment field](#the-eep-commitment-field). `Answers` gains `{ kind: "demand", record_id }`.
- `quote.set` and `agreement.accept` call `obligation.can-issue` for an `eep-issue` this node gives, `obligation.held-check` for an `eep-return` this node gives, and `obligation.claim` for an `eep-return` this node receives.
- `transaction.sync` sends and files `eep` cards, calls `obligation.issue`, `.receive` and `.resolve-return`, and applies the `eep-version` event only after `obligation` accepted the version.
- `transaction.sync` files a `commitment-failure` for an `eep-return` from its receiver, with reason `eep-claimed`.
- `agreement.cancel` is refused with `eep-return-to-counterparty` when the counterparty receives an `eep-return` and gives no commitment other than `eep-return` commitments (open question 18, decided 2026-11-26). When the counterparty gives another kind too, a cancel is allowed while every commitment is `promised`.

### Card types

| Card | Change |
| --- | --- |
| `eep` | new. One EEP version, sent by `transaction` in the conversation of the agreement that made it. The Hub shows the earnest-effort sentence, the face value and currency, the expiry, the version, and the cause ("issued in this deal", "returned", "given back to you"). |

Demands, declines, split requests, acknowledgements and holdings requests are not cards. They travel on the obligation channel, and the Hub shows them on the wallet screen. A quote that answers a demand is an ordinary `quote` card.

The agreements document's card table has ten types, in `CARD_TYPES`. Widgets and widget answers are chat messages, not cards. With `eep` it has eleven.

**The wallet screen** is a new Hub screen with two lists: "EEPs I hold" and "EEPs I issued". Each row shows the issuer or holder, the face value, the expiry, the state and the sentence. A held EEP offers "Ask to redeem", "Ask to split" and "Request my EEPs again". An issued EEP shows its demands and acknowledgements. The screen also holds the per-issuer limits, the stated total, and the open demands to answer. It shows no yield, no price history and no ranking of issuers.

### The event log

`obligation` keeps its own log, as the agreements document decided ("The `obligation` service keeps its own log of EEP events").

Collection `eep_log`. Entries are only ever created. A coded decline, and a demand that gets one, make no entry: they are capped but repeat, and the holder holds the signed record. `demand-received` is logged only for a demand the issuer stored, and `demand-declined` only for a person's decline. Each entry's row id is derived from the event, so creating it twice is refused, and a repeat is a no-op. Every call that writes a record runs the same derive step as `eeplog.rebuild`, so a crash between a write and its entry is repaired on the next call.

```text
EepLogEntry {
  id:               "<eep_id>:<version>:<event>" | "<demand record_id>:<event>"
  occurred_at_secs: u64        // issued_at_secs of the signed record behind the event
  recorded_at_secs: u64        // indexed; when this node created the entry; the list cursor
  event:            "eep-issued" | "eep-received" | "eep-returned" | "eep-reinstated"
                  | "eep-split" | "eep-split-part" | "eep-expired" | "eep-caught-up"
                  | "eep-forked" | "eep-conflict" | "demand-sent" | "demand-received"
                  | "demand-declined" | "demand-quoted" | "demand-unanswered"
  role:             "issuer" | "holder"
  eep_id:           string
  version:          u32
  counterparty_did: string     // the holder, seen from the issuer; the issuer, seen from the holder
  currency:         string
  face_value_minor: i64
  agreement:        "rec_…" | absent
  records:          [ "rec_…" ]
}
```

- `eep-expired` and `demand-unanswered` have no signed record behind them. Their `occurred_at_secs` is `expires_at_secs` or `answer_by_secs`, so both parties still give the event the same time.
- Nothing on the deal path reads the log (OB-34).
- The log holds face values in plain form. It never leaves the node, except in the participant's own statement and backup.

### The statement hook

The agreements document fixes the statement's `eeps` section and its three states, and leaves the format of `events` and the method to this document. `transaction`'s `statement.export` calls `obligation.statement-part { from_secs, to_secs }` once, and puts the answer in `eeps` with `status: "available"`.

```text
StatementPart {
  outstanding_at_start: [ EepPosition ]   // at from_secs
  outstanding_at_end:   [ EepPosition ]   // at to_secs
  events:               [ EepEvent ]      // occurred_at_secs in [from_secs, to_secs)
}

EepPosition {                             // as fixed by the agreements document
  eep_id, version: u32
  role:             "issuer" | "holder"
  issuer_did, holder_did
  currency, face_value_minor: i64
  expires_at_secs
  record_id                               // the version current at that time
}

EepEvent {
  occurred_at_secs: u64
  event:            one of the EepLogEntry events, except "eep-received" and the demand events
  role, eep_id, version, counterparty_did, currency, face_value_minor
  agreement:        "rec_…" | absent
  records:          [ "rec_…" ]
}
```

**Outstanding at a time T.** An EEP is outstanding at T, from this node's view, when:

1. it has a version with `issued_at_secs` < T (it existed);
2. the latest such version is `live` (it was not closed before T);
3. `expires_at_secs` > T (it had not expired);
4. this node was its issuer, or the holder named in that version.

The position is that latest version. Times are the signed `issued_at_secs` of the versions, so the issuer and the holder list the same EEPs for the same period. A fork gives two positions.

- The events list only the EEP events. An EEP given or returned inside an agreement is already a commitment row of the statement. The section does not repeat it, and adds the positions and the events that have no agreement (a split, an expiry).
- Demands are not in the statement. Nothing changed hands.
- If `obligation` is missing, the section stays `not-available`. If the call fails, `unavailable` with the reason, as the agreements document says.

### Left for M08H

M08E left hooks for transfer here. H0 covers every one of them in [Transfer to another person (M08H)](#transfer-to-another-person-m08h). Nothing else is left over from this list.

| Hook of M08E | Designed in |
| --- | --- |
| A new holder; the transfer cause | [New records](#new-records) |
| First processed wins; the double-spend proof | [Double spend](#double-spend), [Races](#races) |
| The reasons for a refusal; an EEP that is not transferable yet | [Refusals: reasons, signers and blame](#refusals-reasons-signers-and-blame) |
| The idempotent reissue | [Repeats, lost answers and restarts](#repeats-lost-answers-and-restarts) |
| Partial transfer | [Partial transfer](#partial-transfer) |
| Requests from strangers, and an offline issuer | [The reissue on the issuer's node](#the-reissue-on-the-issuers-node), [Limits, privacy and security](#limits-privacy-and-security) |
| The `eep-transfer` commitment and its field | [The eep-transfer commitment](#the-eep-transfer-commitment) |
| A refused EEP in a bundle | [Bundles](#bundles) |
| Making an EEP transferable | [Making an EEP transferable](#making-an-eep-transferable) |

### Transfer to another person (M08H)

*Added in H0. This part designs M08H. The parts above describe what M08E built. Where M08H changes an earlier rule, the rule has a note "(Changed by M08H)". Every code link is to `main` at `756fd038`.*

A rule that rests on an owner decision names its question ("OQ 24" means open question 24). The owner decided OQ 24 to 37 on 2027-01-01, all as recommended.

#### Overview of a transfer

Three people take part. **A** is the old holder, **B** is the new holder, **I** is the issuer.

1. A and B make an agreement. In it, A gives an EEP of I. This is one commitment of kind `eep-transfer`.
2. When the agreement is formed, A's node signs an **endorsement**: "this version of this EEP is now held by B". It sends the endorsement to B as a card in their conversation.
3. B's node checks the endorsement. It signs a **reissue request** and sends it to I's `obligation` service, directly or through I's mailbox. If no answer comes, A's node can ask too.
4. I's node checks the request. It signs the next version of the EEP, with B as the holder. This is the **reissue**. Or it signs a **refusal** with one reason.
5. I's node sends the answer to both B and A.
6. The writer of the agreement moves the commitment to `reissued` or `refused`.

No person acts after step 1. A agreed to give the EEP, B agreed to take it, and I has a duty to reissue (VX-27).

I is never a party of this agreement. When I receives its own EEP, the kind is `eep-return`. When I gives its own EEP, the kind is `eep-issue`.

#### Rules for a transfer

- **Only I can change who holds an EEP.** The endorsement alone moves nothing. Until I signs the reissue, I's records name A. This keeps the rule of [Single writer and uniqueness](#single-writer-and-uniqueness).
- **One transfer at a time (OQ 24).** B cannot pass the EEP on before the reissue. So an endorsement always names a version that I signed, and A is the holder that this version names.
- **The EEP stays the same EEP.** A whole transfer keeps `eep_id`, `issuer_did`, `currency`, `face_value_minor`, `transferable` and `home_exchange`. Only `version`, `prior`, `holder_did` and `cause` change, `issuer_address` when I moved its service, and `expires_at_secs` when the request waited (OQ 36).
- **Every endorsement has an end.** I signs no reissue after it. So A can use its EEP again when nothing happened.
- **No new duty for I.** The reissue replaces the old version. I's stated total stays the same.

#### New records

Every record follows [Common rules for every record](#common-rules-for-every-record). Each new type joins `RECORD_TYPES` ([record.rs:19](../../../../crates/roym_core/src/record.rs#L19)) at version 1, and refuses unknown fields.

```text
eep-endorsement            signed by A. Envelope expiry = the EEP's expiry, or valid_until_secs if later.
{
  eep_id, version, eep_record,     // the version that I signed and that names A
  issuer_did,
  from_did,                        // = the envelope's issuer = the version's holder_did
  to_did,                          // B. Differs from from_did and issuer_did
  part_minor:       i64 | null,    // null = the whole EEP; else the part that B gets
  agreement:        "rec_…",       // the agreement of A and B
  commitment_id:    string,
  valid_until_secs: u64,           // I signs no reissue after this time; a fixed rule gives the value, see below
  after_refusals:   ["rec_…"],     // 0..=8: I's refusals of A's earlier endorsements of this version
  reply_to:         string,        // A's obligation address; I sends its answer there too
}

eep-reissue-request        signed by B, or by A for its own endorsement
{
  eep_id, version, eep_record,
  endorsement:    "rec_…",         // the record id of the endorsement
  reply_to:       string,          // the signer's obligation address
}

eep-reissue-refusal        signed by I. For one version, or for one endorsement
{
  eep_id, version, eep_record,
  issuer_did, holder_did,          // holder_did = the holder that the version names (A)
  endorsement: "rec_…" | null,     // null = this refusal is for the version; else for this endorsement only
  reason:  "double-spend" | "eep-claimed" | "eep-expired" | "eep-not-transferable"
         | "endorsement-ended" | "version-unknown",   // these two are not reasons of VX-27
  used_by: null
    | { kind: "endorsement", envelope, refusals: [envelope], reissue: envelope }
                                            // double-spend: the winner, the refusals it names, and I's answer to it
    | { kind: "agreement",    agreement: "rec_…" }          // eep-claimed: an open claim of a return
    | { kind: "next-version", version: "rec_…" }            // eep-claimed: I already signed the next version
}
```

- **`valid_until_secs`** is not A's choice. It is the earlier of two times: 30 days after the signing time of the endorsement, and 7 days before the transfer's track end. Every party of the agreement can compute both. The track end rests on the agreement time, which is the signing time of the writer's half on both nodes ([sync.rs:638](../../../../crates/roym_transaction/src/app/sync.rs#L638)). An allowance of 60 seconds is for the difference between the host's clock and the guest's, as for `expires_at_secs`. I cannot compute the track end, so I checks only the 30 days. I's node signs no reissue after this time, by its own clock. So every endorsement has a certain end, and no EEP can move after the deal has ended.
- **`after_refusals`** makes an honest second try visible. Some reasons can go away again: an open claim can be released, I can find a lost version, or the endorsement can end with no answer. Then A may endorse the same version again. The new endorsement must name I's refusal of each earlier endorsement. The quote carries the refusals themselves (see [The eep-transfer commitment](#the-eep-transfer-commitment)), and the reissue request carries them to I. B's node and I's node both refuse when one is missing or does not verify.
- **What a refusal is for.** Two kinds exist:
  - **For the version** (`endorsement: null`): `double-spend`, `eep-not-transferable`, and `eep-claimed` when I already signed the next version. The state behind it never goes back. It answers every endorsement of this version, except the one in `used_by`. I signs it once.
  - **For one endorsement**: `endorsement-ended`, `version-unknown`, `eep-expired`, and `eep-claimed` for an open claim. It answers only the endorsement that it names. A later endorsement is judged by the state at that time. Only these refusals can stand in `after_refusals`.

**Changes in the `eep` record** (in place, version 1; the product is not released):

- The cause `transferred` is built: `{ kind: "transferred", endorsement: "rec_…" }`. Its `status` is `live`. Today `parse_payload` refuses it ([eep.rs:277](../../../../crates/roym_core/src/eep.rs#L277)).
- The cause `split` gets the field `endorsement: "rec_…" | null`. It is set when the split is a partial transfer.
- A new field `home_exchange: string | null` on every version (OQ 30). See [The home exchange after a transfer](#the-home-exchange-after-a-transfer).
- In a `split` closing version that names an endorsement, one part names the new holder. Today `check_split_parts` refuses this ([eep.rs:357](../../../../crates/roym_core/src/eep.rs#L357)).
- H2 adds the cause `made-transferable` and the version-1 cause `fork-settled`.

**Checks on a chain.** `check_chain_step` refuses a new `holder_did` and a new `transferable` value today ([eep.rs:608](../../../../crates/roym_core/src/eep.rs#L608)). M08H lets the cause decide:

- `transferred` must change the holder. It may move the expiry later (OQ 36), by at most 30 days and a 60-second allowance. It changes nothing else.
- `split` with an endorsement may move the expiry in the same way. Each part copies the closing version's expiry.
- `made-transferable` must change `transferable` from `false` to `true`, and nothing else.
- Every other cause keeps both.

**Times and key revocations.** I's node checks the keys of the endorsement's signer and the request's signer with the time rule of [Revocations that take effect from a time](#revocations-that-take-effect-from-a-time). If it cannot read an anchor, it answers `retry-later` and stores nothing. This is the answer that catch-up gives today ([wire_request.rs:266](../../../../crates/roym_obligation/src/app/wire_request.rs#L266)). The sender's outbox and the mailbox both retry after this code ([message.rs:239](../../../../crates/router/src/mailbox_pull/message.rs#L239)).

**Countersigns.** Three records of other people can carry a time for an endorsement (see [Countersigns for every record](#countersigns-for-every-record)):

- the reissue request of B, which names it. So the loser of a double spend always has one. A's own request does not count, because A signed both.
- the mailbox's `stored` receipt of that request, because the same call carries the endorsement. This is a third party's time, so it is stronger.
- I's version or refusal that names it.

B's acknowledgement countersigns the reissue, as for every version. Without the first rule, A could sign an endorsement with a key, revoke that key as compromised, and so remove the proof.

#### What each person's node stores

| Node | Rows | Collection |
| --- | --- | --- |
| A | `held:<id>:<v>` stays. A **transfer lock** `lock:<id>:<v>:<n>` names the agreement and the commitment, and later holds the endorsement and I's answer. `lockfree:<id>:<v>:<n>` releases it. After a reissue, `held:<id>:<v+1>` holds the version that names B. | `held` |
| B | `take:<endorsement>` holds the endorsement, A's version, the signed request, the deposit proofs and I's answer. After a reissue, `held:<id>:<v+1>` and `ack:<record>` as for every version it holds. | `held` |
| I, for a reissue | `answer:<endorsement>` (the fence for repeats), the claim round `claim:` / `confirmed:`, and the new version `ver:<id>:<v+1>`. Until the signature: `pendreissue:<endorsement>`, with its index in `outbox`, as the pending split has today ([split.rs:269](../../../../crates/roym_obligation/src/app/split.rs#L269)). | `eeps` |
| I, for a refusal | For the version: `refusal:<id>:<v>`. For one endorsement: `answer:<endorsement>`, and before it `late:<endorsement>` for a late request. Each row holds the facts first and the signed record later. | `eeps` |

**A keeps the version that names B.** It is A's proof that the transfer is done. But A no longer holds the EEP. A does not acknowledge this version; B does. Today no reader checks the holder of a held row, because every held row names this node's person: `latest_held_live` checks only the status and the expiry ([receive.rs:41](../../../../crates/roym_obligation/src/app/receive.rs#L41)), and `HeldRow` has no holder field ([store.rs:87](../../../../crates/roym_obligation/src/app/store.rs#L87)). So H1 adds `holder_did` to `HeldRow`. Every reader of held rows must then skip a version that names another holder: the wallet list, the limit check, the demand, the split, the held check, the holder event log and the statement. The function that builds the statement's positions checks the holder already ([log.rs:446](../../../../crates/roym_core/src/eep/log.rs#L446)).

**The transfer lock.** A's node takes the lock when A signs its acceptance (A is the counterparty), or in the writer's decision (A is the writer). It uses rounds, as a claim does. While a lock holds:

- A's node signs no other endorsement, return, demand, split request or request to make the EEP transferable for this version. It refuses with `eep-being-passed`.
- The wallet shows "on its way to B".

The lock protects an honest A from a double spend by mistake. It does not protect B: a changed node can skip it. I's claim round is the only real fence. (M08E rejected a lock on the holder's node. See [Deviations](#deviations).)

**Every lock has an end.** A's node releases it on the first of these events:

| Event | Note |
| --- | --- |
| The deal certainly does not form | As for a claim today. |
| The commitment is final, and A signed no endorsement | Any final state counts, also `ended-unconfirmed`. Today the release code frees only `failed` and `cancelled` ([hooks.rs:472](../../../../crates/roym_transaction/src/app/hooks.rs#L472)). A's node checks that the commitment is not final before it signs. When A is not the writer and gets no snapshots, A's node computes the track end itself. |
| A refusal of I answers the endorsement | It can come to A directly, or from B as a card. A keeps it, because the next endorsement must name it. |
| `valid_until_secs` has passed by one day, and A holds no answer | The day covers a clock difference. I can no longer reissue. A can demand, return or split the EEP again. **Passing it again needs I's answer first:** A's node asks I about the ended endorsement. It gets the version that names B, or the refusal `endorsement-ended`. Until then `transfer-check` refuses with `ask-issuer-first`. This costs A nothing: with a silent I, no new transfer could work. |

**A can ask the issuer itself.** A's node does not depend on B. When it has no answer 7 days after it signed the endorsement, it sends its own `eep-reissue-request` for that endorsement. The Hub also offers "Ask again". I handles it as B's request: it reissues to B, or sends the refusal. A then sends the version or the refusal to B as a card in the conversation. So the transfer also works when B's request was lost.

**A cannot lock a version that is already in use.** The lock is refused while A has an open demand, an open split request, an open request to make it transferable, or an unfinished `eep-return` for the version. The check for the unfinished return is new: today A's node checks only that it holds the version live (OB-46), and I's claim stops a second return.

#### The reissue on the issuer's node

The wire method is `obligation.reissue { request, version, endorsement, refusals, first_deposit }`. `refusals` holds the envelopes that the endorsement names in `after_refusals`. `first_deposit` is a deposit proof or null (see "Days spent waiting" below). The idempotency key of the call is the request's record id. The call goes "deposit first", with "retry until" the endorsement's `valid_until_secs`. After an answer got lost, the Hub offers "Ask again", which sends a new request for the same endorsement.

The order of checks follows `admit_request` ([wire_request.rs:220](../../../../crates/roym_obligation/src/app/wire_request.rs#L220)).

1. **Shape and signatures.** All of these must hold:
   - I signed the version. The version's holder signed the endorsement. The endorsement's `to_did` or `from_did` signed the request. All three name the same version. Today the shared check requires that the version's holder signs the request ([wire_request.rs:169](../../../../crates/roym_obligation/src/app/wire_request.rs#L169)), so the reissue needs its own rule here.
   - `valid_until_secs` is at most 30 days after the endorsement's signing time.
   - `refusals` holds exactly the records that `after_refusals` names. I signed each of them, each is for this version, and each names another endorsement. So nobody can name a made-up refusal.

   A request that fails gets an error in the direct reply only. Nothing is signed or stored, and the junk counter grows (OB-42).
2. **Repeat.** If `answer:<endorsement>` exists, send the stored answer again.
3. **Known EEP or catch-up, and revocations,** as for a demand.
4. **The arrival of this request.** I takes the earliest time that it can check: the mailbox's stored time, the time of the direct call, or the stored time in `first_deposit`.
5. **The answer.** I reads its latest version of the EEP. The first row of this table that fits gives the answer. Each request is judged by what is true now, never by an older refusal of another endorsement.

| What I finds | Answer | For |
| --- | --- | --- |
| I knows no version of this EEP, and catch-up does not accept v | error `eep-unknown` only, as for a demand | – |
| The latest version is older than v, and catch-up does not accept v | `version-unknown` | this endorsement |
| The version after v names *this* endorsement, and the `answer:` row is gone (after a restore or catch-up) | send the version after v again | this endorsement |
| The version after v names another endorsement (cause `transferred`, or `split` with an endorsement) | `double-spend`, with that endorsement and that version | the version |
| The version after v has another cause (`returned`, `reinstated`, `split` with no endorsement, `made-transferable`) | `eep-claimed`, with the id of that version | the version |
| v is not transferable | `eep-not-transferable` | the version |
| `valid_until_secs` has passed | `endorsement-ended` | this endorsement |
| A claim round of an `eep-return` holds (confirmed or not) | `eep-claimed`, with the agreement id | this endorsement |
| A claim round of another reissue, of a split, or of a change to transferable holds and is not signed yet | `retry-later`; the next try finds the signed version | – |
| The request arrived after the EEP's expiry | `eep-expired`, signed 7 days later | this endorsement |
| None of these | reissue | – |

After a restore, when the version after v names another endorsement and I no longer holds the winner's endorsement, I answers `eep-claimed` with the id of that version instead of `double-spend`.

The fourth row covers a version that A used with I in another way: a return, a split, or a change to transferable. A's lock stops an honest A from doing both. If A still holds the newer version, A can pass that version in a new deal.

**Steps of a reissue:**

1. One `create` in the wire handler: the next claim round, `answer:<endorsement>` and `pendreissue:<endorsement>`. If a row exists already, another request or a redemption won. The node reads again and answers from the table.
2. `obligation.drive` checks `valid_until_secs` again. If it has passed, the drive releases the claim round with a `free:` row, and the answer becomes `endorsement-ended`. It changes the row `answer:` and deletes `pendreissue:` last. Nothing else was signed or sent.
3. The drive signs the new version. A wire handler cannot sign in the owner's name while it answers a stranger. M08E found this for splits and declines (see [Deviations](#deviations)).
4. One `create`: `ver:<id>:<v+1>`, `confirmed:` and the `out:` rows, one for the request's `reply_to` and one for the endorsement's `reply_to`. Then `pendreissue:` is deleted.

**Steps of a refusal:**

1. One `create` in the wire handler, with the reason and the facts it rests on. For a refusal of the version, the row is `refusal:<id>:<v>`. For a refusal of one endorsement, the row is `answer:<endorsement>`, so a reissue of the same endorsement cannot win later. An `out:` row for each address waits for the signature.
2. The drive signs the refusal once and stores it in the row. It does not decide again: the row records what was true when it was written. So a claim that is released one second later changes nothing for this endorsement.
3. The drive sends the stored record. A refusal of the version goes to every later loser. I signs nothing more for it.

**A late request cannot block one that was in time.** B's request can arrive before the expiry, and A's own request for the same endorsement after it. I may read A's first. So for a late request, I stores only a row `late:<endorsement>`. The drive signs `eep-expired` 7 days later, with one `create` of `answer:<endorsement>`. A mailbox keeps a message for at most 7 days, so by then I has every request that a mailbox stored in time. When a request that was in time comes first, it is reissued and the `late:` row is deleted.

**Days spent waiting (OQ 36).** I's node can be offline for days while a request waits in its mailbox. So the arrival decides, as for a demand (OB-54): a request that arrived before the expiry is not refused with `eep-expired`. When it waited more than one day, or the EEP expired while it waited, the new version's expiry is the old one plus the waiting time (the signing time minus the arrival time). The wait is never more than 30 days, because the endorsement ends by then.

- **A mailbox keeps a message for at most 7 days** ([mailbox.rs:336](../../../../crates/router/src/proxy/mailbox.rs#L336)). After that the request is gone, and a new deposit has a new time. So B's node keeps the deposit proof of its first deposit in its `take:` row. When that deposit has ended with no answer, B's node sends the same request again in a new call, with that proof in `first_deposit`. I runs [the deposit proof check](#which-demand-the-receipt-covers) on it. The mailbox must be the one that I's own service record named at that time. A proof that fails is ignored.
- Example: an EEP with 5 days left. B's request is stored today. I comes back after 10 days. The first deposit ended on day 7, but the proof shows the day of the first deposit. After the reissue B has 5 days left.
- **An issuer with no mailbox** has no stored time. Then the arrival is the first direct call that reached it, and the days before it are lost. The quote card says so: "This issuer has no mailbox".
- A holder gains nothing by passing an EEP many times, because only I's own delay is given back.

**Known limits.**
- A lock can hold for 30 days when the writer is silent: A accepted B's offer and B's node never answers, so the lock stays until 30 days after the offer's end. A shorter time is not safe because B's half can still arrive. The wallet shows the last day.
- The daily reissue limit can cost days when I has no mailbox: the sixth reissue of one EEP in a day gets `retry-later` and stores nothing. Without a mailbox the time of the first try is lost, so an EEP that ends that day can end `eep-expired`. This is rare.

**An open demand of A.** When I signs a reissue, an open demand of A for version v is answered with a coded decline `version-superseded`. So it cannot end as "no answer" against I. A's own node allows this case only after a restore, because of the lock.

#### Refusals: reasons, signers and blame

I signs every refusal. No `commitment-failure` is signed for an `eep-transfer`. Today `failure_rule` names no signer for a kind it does not know ([commitment_failure.rs:86](../../../../crates/roym_core/src/commitment_failure.rs#L86)), and that stays true for this kind.

| Reason | The reason holds when | Who it counts against, when it holds |
| --- | --- | --- |
| `double-spend` | `used_by` holds another endorsement of this version by A, and I's version that answers it | **A**, but only when the two endorsements are a [double-spend proof](#double-spend). Otherwise nobody |
| `eep-claimed` | I says so. The refusal names only an agreement id or a version id | nobody from this record alone. Readers see "the issuer says the old holder already used it" (OQ 26) |
| `eep-expired` | the version has expired, and no deposit proof shows that the request arrived before the expiry | nobody |
| `eep-not-transferable` | the named version has `transferable: false` | nobody. B saw this before it accepted |
| `endorsement-ended` | I signed the refusal after the endorsement's `valid_until_secs` | nobody. It says only: "I did not use this endorsement, and I never will" |
| `version-unknown` | never: I signed the version, and its own records do not have it | **I**, always |

**When the reason does not hold, the refusal counts against I.** Example: `eep-not-transferable` for a version with `transferable: true`, or `double-spend` with no other endorsement inside. This answers the RP-32 question of [M08H task.md](../../milestones/M08H-eep-transfer/task.md): I signs, and the refusal itself is the evidence. An I that lost the winner's endorsement in a restore cannot sign a valid `double-spend`. It answers `version-unknown` or `eep-claimed` from what it still has.

**The names of the reasons.** VX-27 and AG-26 name three reasons. The fourth is `eep-not-transferable` (open questions 23 and 26). The record has two more values. They are not allowed reasons to refuse a good request:

- `version-unknown` says that I's records are behind. Without it, B would wait for an answer that never comes.
- `endorsement-ended` says that the request is no longer good. It is signed, because A needs it to pass the EEP again (see [Double spend](#double-spend)).

**What I may not use as a reason:** who B is, or how many EEPs B holds (the limit of 64 live EEPs for a holder binds splits only). A limit may only delay an answer.

#### Double spend

A double spend means: A endorsed one version twice, and no answer of I had ended the first endorsement.

- **First processed wins.** Only one `create` for a claim round succeeds. The mailbox gives no order between senders. So "first" means the order on I's node, not the order in time.
- **The loser gets proof.** B already has A's endorsement to B. The refusal carries A's other endorsement, and the refusals that it names.
- **The winner is not told.** Its EEP is good.

**What the proof is.** `eep.double-spend-proof { a, b, refusals, used }` checks a pair on any node, as `eep.fork-proof` checks a fork ([fork.rs:25](../../../../crates/roym_obligation/src/app/fork.rs#L25)). `used` is I's version that answered one of the two, or null. The pair is a proof only when all of these hold:

1. Both are `eep-endorsement` records. No other record type counts. An honest holder also signs acknowledgements, demands and split requests for the version, and these give nothing away.
2. One person signed both, they name the same `eep_record`, and their record ids differ.
3. Neither one names, in `after_refusals`, a refusal of the other one. When a named refusal is not in `refusals`, the answer is the error `refusal-missing`: the caller must send it. A made-up id cannot stop a proof, because I answers no request that has one.
4. When `used` is given, there is no rule about time. An endorsement that I used is used for ever. When `used` is null, both endorsements must have been in force at one time: the later one was signed before the earlier one's `valid_until_secs` plus one day.

**How an honest A stays safe.** A's node signs a second endorsement of a version only when it holds I's signed refusal of each earlier one, and it names them all. This is also true after an endorsement has ended by its date. Then A's node asks I first. I answers with the version that names B, when it used the endorsement. Or it signs `endorsement-ended`. So A never endorses a version that I has already passed on, and I cannot later say that A did.

**What a dishonest A cannot do.** Example: A passes v to a second key of its own, and I reissues. Two months later A offers v to B, who pays. I refuses B with `double-spend` and shows A's first endorsement with the version that answered it. The pair is a proof, because the second endorsement names no refusal of the first. A cannot have one: I never signed it.

#### Repeats, lost answers and restarts

The fence for a reissue is the row `answer:<endorsement>`, where `<endorsement>` is the record id of the endorsement. This is the overview's key `(EEP id, version, endorsement hash)`: a record id is the hash of the record, and the endorsement names the EEP and the version. The fence for a refusal of the version is its `refusal:` row.

| Case | What happens |
| --- | --- |
| The same request again | The same answer is sent again. Nothing is signed. |
| A new request of A or B for the same endorsement | The same. The answer goes to the new request's `reply_to`, so a person can move its service. An answer is sent again at most once in an hour for one endorsement and address. |
| The direct reply is lost | The reply is only `{}`. The sender's outbox sends again with the same idempotency key. |
| The answer is lost | `out:` rows are retried for 30 days, as for a split. After that, A or B asks again. |
| I stops before the first `create` | Nothing is stored. The call is retried. |
| I stops after the first `create` of a reissue | `pendreissue:` is in the same collection as the fence. The next drive signs. A record that was signed but not stored was never sent. |
| I stops after the version is stored | The `out:` rows exist. The next drive sends them. |
| I stops after the first `create` of a refusal | The row holds the reason. The next drive signs it. The reason does not change, also when the claim was released. |
| I stops after the refusal is stored | The `out:` rows exist. The next drive sends them. |
| A stops after it signed the endorsement and before it stored it | The record was not sent. The next pass signs one again. |
| A stops after it stored it | The next pass finds it on the lock and sends the same record. |
| A restores an old backup | Two rules. In the same conversation, `transaction` finds its own `eep-endorsement` card and uses that record (the rule of OB-22). For every other use, A's node first asks the issuer: see [Event log, statement and backup](#event-log-statement-and-backup). |
| B stops before it stored the request | The card is in the conversation. The next pass signs the request. |

A and B match an answer by the endorsement or by the version, not by the request. So an answer to an older request is good too.

#### Races

All of these use the same fence: the claim round of version v, and then the unique row `ver:<id>:<v+1>`.

| Race | Result |
| --- | --- |
| Two transfers | The first `create` wins. The other gets `double-spend`. |
| Transfer and redemption | If the claim is first, B gets `eep-claimed`. I does not wait to see whether the deal forms. If the transfer is first, the return fails: `obligation.claim` finds the round taken, and the writer declines or the commitment ends `failed` with `eep-claimed`, as today. |
| A claim is released while a refusal is being written | The `create` of the refusal holds `answer:<endorsement>`. A second request for the same endorsement finds this row, so it cannot get a reissue. |
| Transfer and a demand of A | A demand takes no claim. A's lock stops a new demand. I answers an open one with `version-superseded`. |
| Transfer and a close or reinstatement | Both need a confirmed claim of the return, so the transfer gets `eep-claimed`. After a reinstatement A can pass the new version in a new deal. |
| Transfer and a split | If the split is first, B gets `eep-claimed` with the closing version. If the transfer is first, the split gets the coded decline `version-superseded`. The split's known gap, "a clash with another completed round leaves the request unanswered" (see [Deviations](#deviations)), must not exist for a reissue: after a clash the node always reads again and answers. |
| Transfer and expiry | The arrival decides. See "Days spent waiting" above. The Hub warns B before it accepts an EEP with less than 30 days left. |
| Transfer and the end of the endorsement | I checks `valid_until_secs` when it reads the request and again when it signs. A waits one more day before it uses the EEP with I again, and needs I's answer before it passes the EEP again. |
| A late request and one that was in time, for one endorsement | The one in time wins. I signs `eep-expired` only 7 days after the late one. |
| An old refusal and a new endorsement | The new one is judged by the state at that time. Only a refusal of the version answers it. |
| Transfer and a restore of I | I's node may not know v+1 and may reissue v again. This makes a fork. See [Settling a fork](#settling-a-fork). I may also forget a refusal. An honest node of A or B never asks again after a refusal, so this changes nothing between honest nodes. |
| Transfer and a cancel | See [The eep-transfer commitment](#the-eep-transfer-commitment). |

#### The eep-transfer commitment

The `eep` field of the commitment, hidden as today:

```text
EepTransferTerms {
  eep_id, version, eep_record,
  issuer_did,
  face_value_minor: i64,       // what B gets; equals declared_value_minor
  version_envelope: string,    // the version that A holds, as I signed it
  refusals: [string],          // 0..=8 envelopes: I's refusals of A's earlier endorsements (after_refusals)
}
```

- **Why the whole version is in the quote.** B must see who the issuer is, the face value, the expiry and the `transferable` flag before it accepts, and B's node must check I's signature and keys first. One version is 1,279 bytes (measured in E3a). 16 of them fit in the 96 KiB limit for hidden fields of one record ([disclosure.rs:20](../../../../crates/roym_core/src/disclosure.rs#L20)). Refusals are rare; the quote is refused when the limit is passed.
- `face_value_minor` is the version's face value (a whole transfer) or less (a partial transfer).
- The EEP's currency is the agreement's currency, as for the other EEP kinds (open question 4). A lower price shows in the other side's values: "a ₹300 EEP for ₹280 in money".
- Neither the giver nor the receiver is `issuer_did`. Refused with `eep-transfer-party`.
- **Before A signs** the quote or its acceptance, `obligation.transfer-check` must pass: A holds the version, it is live, transferable, not expired, and not in use. The quote must also hold every refusal that A has for an earlier endorsement of this version. The lock step checks the same again. Example: A makes a quote for B2. Before B2 accepts, A's transfer to B1 is refused. Now the quote is old, so A's node refuses to go on with it (`quote-misses-refusal`), and the deal is not formed. The person makes a new quote. After the lock is taken, no refusal can be added: every earlier endorsement has its answer by then.
- **Before B signs**, B's `obligation` verifies the version, the refusals, the keys and the amounts. The Accept button is off until this is done. If the check fails, `agreement.accept` is refused with the code.

New names in the deal core: the kind `eep-transfer` ([deal.rs:104](../../../../crates/roym_core/src/deal.rs#L104)), the states `endorsed`, `reissued` and `refused` ([transition.rs:20](../../../../crates/roym_core/src/deal/transition.rs#L20)), and the pair `eep` + `eep-transfer` ([check.rs:43](../../../../crates/roym_core/src/extension/check.rs#L43)).

**States.** The path is that of the agreements document (`promised` → `endorsed` → `reissued`), with one more end.

| State | `endorsement` | `eep-version` (reissue) | `refusal` | `awaited-ended` | `tick` | `cancel` | `other-failed` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `promised` | `endorsed` | `reissued` | `refused`, with the reason | `cancelled`, `awaited-not-settled` | `ended-unconfirmed`, `not-endorsed` | `cancelled` | `cancelled`, `other-commitment-failed` |
| `endorsed` | no change | `reissued` | `refused`, with the reason | no change | `ended-unconfirmed`, `no-answer-seen` | refused | no change |
| `reissued`, `refused`, `cancelled`, `ended-unconfirmed` (all **final**) | no change | no change | no change | no change | no change | refused | no change |

- **Settled** means `reissued`. The writer must hold I's version whose cause names the endorsement of this commitment, and whose holder is B. For a partial transfer it must hold the closing version that names the endorsement, and B's part.
- **Which endorsement counts.** B's node and the writer's node treat an endorsement as given only when all of these hold. Otherwise the commitment stays `promised`, and it ends `not-endorsed`, which is about A:
  - its fields match the commitment, and its `after_refusals` are the refusals in the quote;
  - its `valid_until_secs` is the value that the rule in [New records](#new-records) gives, and it was not signed before the agreement time;
  - it did not come too late. The endorsement is **due** when the agreement is formed, or when the last commitment in `after` is settled. When it is not there 7 days after that, B's node starts to count its own running time, and marks the commitment `overdue` when it has run for 24 hours in total with no card. An endorsement is too late when the commitment is `overdue` and fewer than 7 days are left until `valid_until_secs`.
    - **Why the mark:** it protects an honest A. When B's node was off, the card of A may be waiting. After the start, A's retries or B's mailbox bring it within these 24 hours, so there is no mark and A is not blamed.
    - **How the time is counted:** each drive of `transaction` adds the time since its last run, but at most 5 minutes. So time when the node was off does not count. The drive runs every 30 seconds today. The total is kept in a row for this commitment, so a restart does not lose it.
    - **Why in total, and not in one stretch:** a node that runs only some hours each day would never reach 24 hours in one stretch. Then A could hold the card back with no mark against it.

  B's node sends the request in any case, because I may still reissue. If I does, the commitment is `reissued`: A kept its promise. A refusal of an endorsement that does not count changes nothing.
- **When A is the writer,** a changed node of A can write another end in its snapshot. B's own node still shows `not-endorsed`, and B can list the commitment as "not received" in its evidence, as in every deal (RP-12).
- **Refused** means the writer holds I's signed `eep-reissue-refusal`, it answers the endorsement of this commitment (by its id, or as a refusal of the version that does not name this endorsement in `used_by`), and the node checked I's signature (AG-26). An unsigned answer or an unknown reason changes nothing. A reason that does not hold still ends the commitment, because I will not reissue. Readers then count it against I.
- **Failed** is not used. A commitment fails when its giver loses what it reserved. Here A's lock makes sure that A can endorse, and the decision after that is I's.
- **`refused` is not "other commitment failed".** It does not cancel the other transfers of the agreement (VX-29). What it does to a payment is in [Bundles](#bundles).
- **When A endorses.** At once when `after` is empty. When `after` names other commitments, A's node waits until each of them is settled (for a payment: `acknowledged`; for another transfer: `reissued`). So a seller can ask for the money first. Today `after` is only shown, and nothing acts on it.
- **`awaited-ended`:** a commitment in this transfer's `after` list ended and was not settled. A never had to endorse, so the transfer ends `cancelled`, not `not-endorsed`.
- **How the writer learns the answer.** I sends it to both A and B, and the writer is one of them. `transaction` asks its own node with `obligation.transfer-state { agreement, commitment_id }` in its sync and its drive. When A asked I by itself, A also sends the answer to B as a card.
- **Cancel.** `agreement.cancel` is refused with `eep-transfer-started` when the counterparty gives an `eep-transfer` that may already be endorsed: its `after` list is empty or settled. Without this rule, a writer could cancel while A's endorsement is on its way, and still use it. This is the same kind of rule as open question 18.

**Track ends (OQ 27).** Today every commitment without a window ends 30 days after the agreement ([transition.rs:93](../../../../crates/roym_core/src/deal/transition.rs#L93)). With transfers, a commitment that waits must end after the one it waits for.

| Commitment | Track end |
| --- | --- |
| `eep-transfer` with an empty `after` | agreement time + 37 days (30 + `RESOLUTION_WINDOW_SECS`) |
| `eep-transfer` with other commitments in `after` | the latest of their track ends + 37 days |
| any other commitment whose `after` list leads to an `eep-transfer`, directly or through other commitments | the later of its own end and 7 days after the latest end of the commitments it names |
| all others | as today |

The `after` graph has no cycle, so each end can be computed. Example: A gives an EEP (day 37), then B pays (day 44), then A teaches the lesson (day 51). Every endorsement ends at least 7 days before the transfer's track end, so I cannot move the EEP after the transfer ended.

**What a reader sees for each end.** A is the giver of the commitment, so a reader could blame A for every bad end. The reputation view must use these lines:

| End | Line | About |
| --- | --- | --- |
| `reissued` | "gave the EEP" | A, positive |
| `refused`, `double-spend`, with a proof | "gave one EEP to two people" | A, negative |
| `refused`, `double-spend` that holds, with no proof | "the issuer says it was already passed on" | nobody |
| `refused`, `endorsement-ended` | "the issuer answered too late" | nobody |
| `refused`, `eep-claimed` | "the issuer says it was already used" | nobody |
| `refused`, `eep-expired` or `eep-not-transferable` | "the issuer did not reissue: expired / not transferable" | nobody |
| `refused`, `version-unknown`, or a reason that does not hold | "the issuer refused without a valid reason" | I |
| `ended-unconfirmed`, `no-answer-seen` | "no answer from the issuer was seen" | nobody |
| `ended-unconfirmed`, `not-endorsed` | "did not pass the EEP on" | A, negative |
| `cancelled`, any reason | "cancelled" | nobody |

`no-answer-seen` does not say that I was silent. B's request may never have reached I. B's own Hub can show more: whether I's node confirmed that it got the request.

#### Partial transfer

Example: A holds a ₹300 EEP of I and gives B ₹200 of it.

- The commitment's `face_value_minor` is 200. The endorsement has `part_minor: 200`.
- I does one step, as for a split: it closes version v (cause `split`, with `request` = the reissue request and `endorsement` = the endorsement) and signs two new EEPs (cause `split-part`). Part 1 names B (₹200). Part 2 names A (₹100). Both keep the currency, `transferable` and `home_exchange`. The expiry follows the rule for a reissue.
- All rows go in one `create`, as the split's rows do today ([split.rs:440](../../../../crates/roym_obligation/src/app/split.rs#L440)).
- **Delivery.** I sends the closing version and part 1 to B, and the closing version and both parts to A. Each set goes in one `deliver` call, with the closing version first.
- **How A and B accept them.** The built rule takes a split part only as an answer to this node's own split request ([receive.rs:439](../../../../crates/roym_obligation/src/app/receive.rs#L439)). Neither A nor B sent one. So there is a new rule:
  1. The closing version is accepted when its `endorsement` is the one in a `take:` row (B) or on a lock (A), and it is the next version of the version in that row.
  2. A part is accepted when its `parent` and `parent_version` are that closed version, its number and face value are those in the closing version's list, and the list names this node's person as its holder.
  B keeps the closing version on its `take:` row, because B never held that EEP.
- Each of them acknowledges only the part that names it.
- Both parts must be at least one major unit of the currency, as for a split. A's node and B's node check this before they sign. An endorsement that breaks the rule is not a valid request: error only.
- Two reserved fields of the split request are not needed: `holder_did` of a part and `endorsement` of the request. Every transfer uses one request type, `eep-reissue-request`. H1 removes the two fields, which every node refuses today when they are not null ([requests.rs:193](../../../../crates/roym_core/src/eep/requests.rs#L193)).

#### Making an EEP transferable

The issuer can issue an EEP with `transferable: false` (open question 23). The holder can ask I to change it.

```text
eep-transferable-request   signed by the holder
{ eep_id, version, eep_record, reply_to }
```

1. The holder presses "Ask to make it transferable". The node sends `obligation.make-transferable { request, version }`, deposit first.
2. I's node checks the request as it checks a demand, and stores it. I's wallet shows it.
3. I's person answers (OQ 28):
   - **Yes.** The node claims the version and signs version v+1: the same holder, `transferable: true`, cause `{ kind: "made-transferable", request: "rec_…" }`. If a claim holds, the answer is not possible yet, and the Hub says so.
   - **No.** An `eep-decline` with no code and an optional reason, as for a demand.
4. No answer has no effect. It is not evidence against I: I never promised to agree.

Limits: one open request for each version. After a "no", the same version cannot be asked again (`already-answered`). `obligation.drive` deletes a request row 30 days after its answer, or 90 days after it arrived with no answer.

An EEP never goes from `true` to `false` (open question 23).

#### Settling a fork

A fork is two versions with the same id and number, both signed by I. M08E detects it and proves it (VX-24). Transfer makes a real one possible. Example: I reissues v to B. Then I restores a backup from before that. I's node does not know B's version, and reissues v again to C.

Both B and C keep a valid claim on I. But one id cannot serve both: the claim rounds and the next version use the key `(eep_id, version)`. Today the holder whose version is not in I's `ver:` row gets only the error `eep-invalid` for a demand, with no signed answer ([wire_request.rs:209](../../../../crates/roym_obligation/src/app/wire_request.rs#L209)).

**A gap in M08E's code, found in H0.** I's node should record a fork "whenever it receives a version of its own EEP" (see [Forks](#forks)). It does this for an acknowledgement call ([wire.rs:124](../../../../crates/roym_obligation/src/app/wire.rs#L124)), but not for a demand or a split request. H1 adds the check to the shared admission step. It also answers a demand or a split request with a signed decline `version-unknown`, and a reissue request with a refusal `version-unknown`. So the holder has proof. An acknowledgement gets no signed answer, because it asks for nothing.

**Which holder gets a new EEP.** The line in I's `ver:` rows stays. The other version is in a `fork:` row ([fork.rs:56](../../../../crates/roym_obligation/src/app/fork.rs#L56)). Its holder gets the new EEP. In the example this is **B**, the first holder: after the restore, `ver:` holds C's version, and B's version comes later as the other one.

To settle (OQ 29):

1. I's Hub shows: "You signed this EEP twice. B and C both hold it. You owe both." It also says: "If you signed only one of them, somebody else may have your key. Check your keys first."
2. I presses "Give B a new EEP". The node signs a new EEP, version 1, for the holder in the fork row: the same face value, currency, expiry, `transferable` and `home_exchange`.
   - Its cause is `{ kind: "fork-settled", fork: "rec_…" }`, where `fork` is the record id of the version in the fork row.
   - Its id is derived from `{ issuer_did, { fork } }`. So one fork can be settled only once.
3. B's node accepts it because it replaces a version that B holds. It marks the old version as replaced. B acknowledges the new EEP.
4. The line in `ver:` stays with its holder. It does not change.

**Where the new EEP is sent.** A demand, a split request and a holdings request carry the holder's address (`reply_to`). An acknowledgement carries none ([eep.rs:655](../../../../crates/roym_core/src/eep.rs#L655)). So the fork row gets a field `reply_to`, filled from the first of these requests that shows the version. When it is empty, the new EEP waits on I's node, and goes out with the answer to that holder's next request. I's Hub then says: "B's address is not known. B gets the new EEP when B's node asks."

I's stated total counts both versions today, and it counts the new EEP instead of the forked version after the settlement. So the total does not change. The fork stays visible as evidence against I.

#### Bundles

A bundle is an agreement with two or more `eep-transfer` commitments. H2 adds no record for it.

- Each EEP has its own commitment, endorsement, reissue and end state. The issuers never know about each other.
- One refused EEP changes no other transfer (VX-29).
- **The payment rule (OQ 25).** A commitment of the other party can name one or more transfers in its `after` list. When all of them are final and none is `reissued`, it becomes `cancelled` with the reason `transfer-not-done`. This covers a refusal, a cancelled transfer and "no answer seen" in the same way.

The new event `transfers-ended` in the state tables of the other kinds:

| Kind | `promised`, `payment-requested` | `claimed` | final |
| --- | --- | --- | --- |
| `currency`, `fulfilment` | `cancelled`, `transfer-not-done` | no change | no change |
| `eep-transfer` | the event `awaited-ended` applies: `cancelled`, `awaited-not-settled` | – | no change |
| `eep-issue`, `eep-return` | cannot occur: `after` may not name an `eep-transfer` here (`after-not-supported`), because these two settle by themselves | – | – |

- **Only the other party's commitments.** When A names its own transfer in `after` of another thing that A gives, the list shows only the order. A still owes that other thing.
- When one of several named transfers is `reissued`, the commitment stays and its amount does not change. So a payment for several EEPs should name only one. The Hub builds one payment for each EEP, and each payment names its EEP.
- People may also agree one payment for the whole bundle, with no `after`. The quote card then says: "If an issuer refuses one EEP, you still owe the full amount."
- A payment that was already made is not touched. The two people agree a refund, as the deal's refund terms say.
- An agreement has at most 16 commitments. So a bundle has at most 8 EEPs with a payment for each, or 15 with one payment.
- B can wait with its payment until the reissue arrives. The track-end rule gives B 7 days after the transfer ends. So a slow issuer never makes B look like a person who does not pay.

#### Two-party swaps

Example: A gives B an EEP of I1. B gives A an EEP of I2. Both EEPs are in the agreement's one currency. A swap between two currencies is two agreements.

**A swap is two transfers, one after the other** (OQ 32, decided: option B).

- The agreement has two `eep-transfer` commitments. The second names the first in its `after` list. The swap itself has no record.
- A's node endorses first. When the first transfer is `reissued`, B's node endorses by itself. Nobody has to press anything.
- If the first transfer is refused or gets no answer, the second is `cancelled`. B keeps its EEP.
- **The risk is on A's side.** After B got A's EEP, B can use a changed node and not endorse, or endorse too late or with a wrong end date. Then the second transfer ends `not-endorsed`, which is evidence about B. Or I2 can refuse. Then A holds the refusal.
- The quote form lets the people choose who goes first, and shows this risk to that person.

**How the writer gets the other person's EEP.** One person writes the quote. It needs the signed version of both EEPs (`version_envelope`), but the writer holds only its own. So the other person shows its EEP first. H2 builds this (OB-126):

- **The holder** presses "Show this EEP" in the wallet, or in the chat, and picks one direct chat. Its node sends a card with the new signed record `shown-eep`: the version that it holds, and every refusal of the issuer that it has for this version. The Hub says before: "<name> will see the issuer, the face value, the expiry and the id of this EEP."
- **The other node** files the card only when all of these hold: the chat is direct, the sender is the holder that the version names, and the checks of [Before B signs](#the-eep-transfer-commitment) pass for the version and its refusals. It keeps at most 20 shown EEPs of one sender, each for 30 days and never after the EEP's expiry. They are in no backup.
- **The quote form** of this person then offers "An EEP that <name> showed me". It fills the `eep-transfer` line that <name> gives.
- **Showing an EEP passes nothing and locks nothing.** The holder's node checks the version again before it signs the acceptance. An old card gives a quote that this check refuses (OB-92).

The same card lets a buyer write the quote for a single transfer. In H1, only the giver writes it in the Hub.

This changes an overview rule. The overview says that one swap record holds both endorsements. See [Rejected options](#rejected-options).

#### EEPs listed for trade

Today the `eep` entry in `accepts` and `gives` says only yes or no ([price.rs:36](../../../../crates/roym_core/src/intent/price.rs#L36), [want.rs:50](../../../../crates/roym_core/src/intent/want.rs#L50)). H3 adds two things (OQ 33).

**Example.** Asha holds an EEP of a teacher and needs a plumber. Binod holds an EEP of a plumber and needs a teacher. They do not know each other, and neither knows the other's issuer. Each can still find the other, by trade and area. They swap the two EEPs. Then each one redeems with the real plumber or teacher. Demo story 84 shows this.

**1. Whose EEPs can be given in return.** The `eep` entry gets two optional lists:

```text
{
  kind: "eep",
  issuers: [did, …],        // 0..=8
  categories: [code, …],    // 0..=8; what the issuers offer, for example "plumbing"
}
```

- In an offering: "I take EEPs of these people, or of anyone in these trades". In a want: "I can give EEPs of these people, who work in these trades".
- Two empty lists keep the meaning of today: any EEP, ask in the chat. It includes the payer's own EEP.
- **Matching.** Two `eep` entries fit when at least one of these is true:
  - one of the entries has two empty lists;
  - they share an issuer;
  - a category of the want's entry is the same as, or under, a category of the offering's entry. This is the rule for goods and services today (IM-4).
- An entry with only issuers does not fit an entry with only categories. The exchange does not know what an issuer offers.
- **What the Hub fills in.** For an EEP that the person can give, the Hub asks for the trade. It leaves the issuer out. The person can add it, and the Hub then says: "Everyone who reads this learns that you can give an EEP of <issuer>." The Hub also says that an entry without the issuer does not find people who named only issuers. The same notice comes before an offering of an EEP is published, because that always names its issuer.
- **Each issuer** in an entry, a block or a query is `did:key:z` with base58 characters only, and at most 120 characters after `did:key:`. Anything else is refused. `is_did_key` is not enough here: it takes any text after the prefix ([person.rs:120](../../../../crates/roym_core/src/person.rs#L120)).
- **Limits.** Each `eep` entry has its own limits of 8 issuers and 8 categories, also in a query. The shared limit of 8 category codes in `in_return` ([browse.rs:387](../../../../crates/roym_core/src/browse.rs#L387)) stays for `goods-or-service` only.
- **One rule.** The browse filter `in_return`, the search at an exchange and the matching of wants use one rule today ([in_return.rs:18](../../../../crates/roym_core/src/browse/in_return.rs#L18), [matching.rs:32](../../../../crates/roym_core/src/matching.rs#L32)). H3 changes this one rule and the tokens:

| | Tokens |
| --- | --- |
| Every stored `eep` entry | `eep`, as today |
| Each issuer, each category | one token each, with its own prefix, for example `eep-i:<did>` and `eep-c:tuition` |
| A stored entry with two empty lists | also `eep-any` |
| A query entry with two empty lists asks for | `eep` |
| A query entry with names asks for | `eep-any`, or one of its issuers, or one of its categories. Groups and children are added as for goods today. |

- The SQL filter ignores letter case ([filter.rs:379](../../../../crates/data_db/src/filter.rs#L379)). So it can return a row too many, and never one too few. The evaluator removes the extra row.
- A category token of an `eep` entry is not a category token of a `goods-or-service` entry. So "I give teaching" and "I give an EEP of a teacher" stay two things. A person who can give both states both entries.

**2. An EEP as the thing that is offered or wanted.** An intent gets an optional block:

```text
eep: {
  issuers: [did, …],             // an offering: exactly 1; a want: 0..=8
  categories: [code, …],         // what the issuer offers; 0..=8
  currency,
  min_face_minor, max_face_minor,// an offering: equal
  expires_after_secs: u64,       // an offering: the EEP's expiry, rounded down to the day; a want: the earliest it accepts
}
```

- A want must name at least one issuer or one category in the block.
- **The category `eep`.** The base taxonomy has two levels, and a group with no child is refused ([taxonomy.rs:191](../../../../crates/roym_core/src/taxonomy.rs#L191)). So H3 adds a new group `promises` with one child, `eep`. No other code goes into this group. A person can browse for EEPs with either code.
- **The category and the block belong together.** An intent has the category `eep` if and only if it has the block. Then `eep` is its only category. The code `promises` is refused as a category of an intent. Both codes are refused in a `goods-or-service` entry, and in the `categories` of a block or of an `eep` entry. So a want for a plumber never finds an EEP by mistake. A person who takes either one publishes two wants.
- **The area is the area that the intent already has.** For an offering of an EEP, it is where the issuer works, not where the seller lives. For a want, it is where the service is needed. So the area rule of today applies (IM-3), and no field is added. An issuer that works online is a remote offering. An offering with the block needs at least one area, or it must be remote. Without both it is refused, because no want could find it.
- An offering's price is the usual `Price` with the model `fixed`. Example: face value ₹300, price ₹280.
- **Matching.** An offering fits a want when all of these hold:
  - the offering's issuer is in the want's list, or a category of the offering's block is the same as, or under, a category of the want's block;
  - the currencies are equal, the face value is inside the range, and the offering's expiry is not earlier than the want's;
  - the usual rules hold (price, area, `in_return`).
- **An expired EEP.** When `expires_after_secs` of an offering is past, the offering matches nothing and is in no browse or search answer. The value is rounded down to the day, so the offering can disappear up to one day early.
- **The browse query** gets an optional `eep` filter with the fields of the block. Each field is optional, and a field that is not there tests nothing. The same comparison works in both directions:
  - a query for offerings takes the place of the want in the rule above;
  - a query for wants takes the place of the offering. It describes one EEP that the searcher holds: at most one issuer, and one face value. The face value must be inside the want's range, and the expiry not earlier than the want's.
  - The filter refuses every intent with no block.
- **Stored columns.** The read limits apply before the evaluator. All EEP intents have one category, so without columns for the block, EEPs of other trades use up the limits and a match is lost. So H3 stores these beside each row, for offerings and for wants ([columns.rs](../../../../crates/roym_core/src/browse/columns.rs)): the issuer and category tokens of the block, its currency, its lowest and highest face value, and its expiry. They are empty for an intent with no block.
  - The result read, the facet read and the other-currency read filter on them. They also leave out expired offerings of EEPs, so that these do not use up the limits.
  - The offering job and the job for friends' wants use them to pick the wants ([offering.rs:266](../../../../crates/roym_exchange/src/app/matching_jobs/offering.rs#L266), [forwarded.rs:166](../../../../crates/roym_exchange/src/app/matching_jobs/forwarded.rs#L166)). Today both pick by category only.
  - `query_for_want` copies the block into the filter.
- **The offering names no EEP id and no version.** Both would let any reader follow one EEP. The buyer's node sees the real version in the quote, and checks it there.
- **An exchange checks nothing about the EEP.** It cannot know what the person holds. The Hub says "The seller says it holds this EEP. Your node checks it when you get the quote."
- **The category and the area are the seller's word.** An EEP names no trade and no area: it is a face value against any offering of its issuer. So no node can check these two from the EEP, also not after the quote. The Hub says "The seller says that this person offers <trade> in this area. Look for their offerings before you accept." A link opens the search of the exchange for that trade and area. The Hub marks a result that is signed by the issuer. This is also the page where the buyer later redeems the EEP.
- **An issuer can stop an offering.** A plumber can withdraw it, change its price or decline a demand. An EEP promises an earnest effort, not a booking. This is the same for every EEP.
- "Agree as listed" stays off for these offerings. The quote must name the version, and only the seller's node knows it. `as_listed` builds no EEP commitment today.
- When the EEP is passed, returned or expired, the seller's Hub offers to withdraw the offering.
- The Hub shows no yield, no gain, no price history and no ranking of issuers (see [Scope and non-goals](#scope-and-non-goals)).

Offerings that an exchange stored before need `exchange.reindex`, as after earlier changes of the browse row. There is no data migration.

Known limits:

- The thing given in return has no area of its own. Matching uses one area, the area of the thing that is offered or wanted. In the example, both issuers work in one area, so this is enough. For two areas, the people ask in the chat.
- A match compares no face values of the two sides of a swap. The people agree in the quote what each side adds.
- A match does not check the currency of the EEP given in return, because the `eep` entry names none. A swap needs both EEPs in one currency. The quote form turns off an EEP in another currency, with the reason.
- The issuer is not asked. A person can publish that it holds an EEP of an issuer, with a trade and an area, and this can be false. The issuer cannot remove it. The owner of an exchange can hide the offering there.

#### The home exchange after a transfer

**The rule of RP-45 stays.** A demand quote carries the home exchange of the deal that issued the EEP. A reissue does not change it. I's node still finds it: a whole transfer keeps the id, so version 1 is still there, and a part leads back to its parent ([origin.rs:31](../../../../crates/roym_obligation/src/app/origin.rs#L31)).

**What changes: B can check it (OQ 30).** Every version gets the field `home_exchange`. I writes it in version 1 from the issuing deal, and every later version and every part copies it. I signs it. B's node then compares a demand quote with the version B holds. The message "your node cannot check the exchange" (RP-45) goes away for B and for a holder of a split part.

**I cannot choose another exchange.** A version 1 matches its `eep-issue` commitment only when `home_exchange` equals the deal's `terms.home_exchange`, also when one of them is `null`. The first holder's node and the writer both check this (the rule "What 'matches' means" in [Commitments](#commitments)). A wrong version 1 is not accepted as held, and the commitment does not become `issued`.

Limits:

- When a first holder works together with I, the two can sign any exchange in their own deal. B sees the value before it accepts.
- The value tells each later holder the home exchange of a deal it was not part of. Without the field, B would learn the same value from the first demand quote.
- When the value is `null`, B can publish nothing about I. The Hub says so before B accepts: "You cannot publish a report about this issuer."

The exchange of A's and B's own deal is another thing. It is the home exchange for evidence between A and B.

#### What a new holder can publish

Evidence needs a deal between the publisher and the subject today (the M08G known limit; [eep_records.rs:86](../../../../crates/roym_core/src/reputation/eep_records.rs#L86) ties each version to a commitment of the deal). B has no deal with I. There are two cases.

**1. About A, in the deal of A and B.** This needs no new kind of evidence. `eep_records` of an evidence record also accepts:

- the version that the commitment names,
- the `eep-endorsement` of this deal, and B's `eep-reissue-request` for it, which is its countersign,
- the `eep-reissue-refusal` that answers it, with A's other endorsement and the refusals that it names inside,
- I's version that answers the endorsement.

The exchange ties them to the deal by the `agreement` and `commitment_id` in the endorsement. It runs the same double-spend check as `eep.double-spend-proof`. Only when the check passes does it show "gave one EEP to two people" about A. `not_received` accepts a commitment in the state `refused` only in this case. The exchange is the home exchange of the deal of A and B.

**2. About I, with no deal (OQ 31).** An evidence record can have a second **basis**: a held version in place of a presentation.

```text
evidence.basis = { kind: "held-version", version: envelope, endorsement: envelope | null }
```

- **The publisher** is the version's holder. Or it is the `to_did` of an endorsement of that version, when a refusal of I answers it. **The subject** is the version's issuer.
- **The exchange** is the `home_exchange` in the version. If it is `null`, B cannot publish. B can still show its records to another person by hand.
- **The spam gate** is the same as for a deal: I or B has a publication at this exchange (`no-publication-here`, [publish.rs:88](../../../../crates/roym_exchange/src/app/evidence/publish.rs#L88)). One record for each publisher and EEP.

What the record can hold, and the line that a reader sees about I:

| Record | Line |
| --- | --- |
| a demand, and I's decline with no code | "declined to redeem this EEP" |
| a demand, and I's decline `offering-withdrawn` | "declined: the offering is no longer there" |
| a demand, and I's decline `version-unknown` | "did not know its own EEP" |
| a refusal `version-unknown`, or a refusal whose reason does not hold | "refused to reissue without a valid reason" |
| a fork proof | "signed one EEP twice" |

- **Other decline codes are refused** (`decline-not-evidence`): `version-superseded`, `eep-closed`, `eep-claimed`, `eep-expired`, `demand-late`, `not-holder` and `split-limit`. They say that the request was not valid. Without this rule, A could pass an EEP, demand its old version, and publish the answer as a complaint.
- **It cannot hold a demand with no answer.** Its proof is a mailbox receipt, and version 1 of the evidence record carries none (RP-6). And no opinion: an opinion needs a deal.
- It can only hold bad news. When I answers B's demand with a quote, the two form a normal deal, and normal evidence applies. So a group of friends cannot use this basis to praise an issuer.

**Another person is named.** A published double spend shows the winner's DID, the id of its deal with A, and A's obligation address. The winner did nothing wrong. So the Hub shows a notice before the publisher sends it: "This report also names <C>, who got the same EEP." The reader's view shows C as "another receiver", with no mark against C.

The holder of a split part gets the same right as B. This covers the second M08H row of the deferred backlog.

#### Hub screens

| Who | Where | What they see and do |
| --- | --- | --- |
| A | Wallet, a live EEP | "Give to someone". Opens the quote form with an `eep-transfer` line. Off with a reason when the EEP is in use or not transferable. In the second case: "Ask to make it transferable". |
| A | Quote form | "Give an EEP I hold", next to "My own EEP" and "Return an EEP". Choose whole or part. In a bundle, one payment line for each EEP. |
| A | Wallet and a direct chat (H2) | "Show this EEP" to one person, so that this person can write the quote. |
| B | Quote form (H2) | "An EEP that <A> showed me". |
| A | Wallet, after the deal | "On its way to B", then "Passed to B on <date>". "Ask again" when no answer came for 7 days. On a refusal: the reason, and "You still hold this EEP" when that is true. After a restore: "Ask the issuer if you still hold this". |
| B | Quote card, before Accept | I's name, the face value, the expiry, the earnest-effort sentence, "signature checked", and warnings: I is not in your contacts; less than 30 days left; over your limit for this issuer; I has no mailbox; you cannot publish a report about this issuer (the version names no exchange); the issuer refused this EEP before. |
| B | Quote card, under the EEP line | **"What is known about <I>"**: the three-source view of the issuer, closed at first. |
| B | Agreement panel | "Waiting for the issuer", "You hold it now", or "The issuer refused" with the reason in plain words and "Show the proof". After a double spend: "Publish this" for the deal with A. |
| B | Wallet | The new EEP, with "You got this from A". "Ask again" when no answer came. |
| I | Wallet, an issued EEP | The new holder and the date. I does nothing. Requests to make an EEP transferable, and forks to settle, are in the list of things to answer. |
| Anyone | Offering and want forms, shop, matches (H3) | The issuers and the trades of the `eep` entry, and the "An EEP" offering with its trade and area. "Offer this EEP" in the wallet fills in the issuer. The person picks the trade. For an EEP given in return, the issuer is left out until the person adds it. |

**Where the view of the issuer opens.** The view starts closed and is mounted with `viewSlot` ([view_slot.ts:66](../../../../crates/roym_web/ui/src/reputation/view_slot.ts#L66)). Today it opens for the other party, for example in the agreement panel ([agreement_panel.ts:451](../../../../crates/roym_web/ui/src/deals/agreement_panel.ts#L451)). The issuer is a third person, so M08H adds places for the issuer's DID: the `eep-transfer` line of a quote card and of the agreement panel, a held EEP in the wallet, and an offering of an EEP with its match. The value `home_exchange` of a version is never passed as `foundAt`, because I chose it.

#### New methods

| Method | Rule | Slice |
| --- | --- | --- |
| `obligation.reissue` | wire, `VerifiedOnly` | H1 |
| `obligation.make-transferable` | wire, `VerifiedOnly` | H2 |
| `obligation.transfer-check`, `.transfer-lock`, `.transfer-unlock`, `.endorse`, `.take`, `.transfer-state` | local, called by `transaction` | H1 |
| `eep.double-spend-proof`, `transfer.ask-again` | local | H1 |
| `eep.ask-transferable`, `eep.answer-transferable`, `eep.settle-fork` | local | H2 |

The answers use `obligation.deliver`. The wire table grows from five to seven entries ([api.rs:39](../../../../crates/roym_obligation/src/api.rs#L39)). No other Roym service gets a new wire method: H3 extends the input of `exchange.publish-evidence`.

**What `deliver` accepts now.** Today a version that extends no held chain is dropped, except a split part or an answer to a holdings request. Five cases are new:

- A version that names an endorsement in a `take:` row (B) or on a lock (A). B does not need the versions before it.
- A part of a partial transfer, after its closing version was accepted in that way. See [Partial transfer](#partial-transfer).
- A refusal that answers such an endorsement.
- A `fork-settled` EEP, when the node holds the version that the cause names (H2).
- A split part that answers this node's holdings request. The node checks it as it checks any other version there: the issuer and the holder match the request. Today the built node drops it, because it sends every version-1 part to the path of a split request ([receive.rs:325](../../../../crates/roym_obligation/src/app/receive.rs#L325)). So a holdings request does not bring back a split part (OB-124).

`CARD_TYPES` gets `eep-endorsement` and `eep-reissue-refusal` (H1) ([card.rs:11](../../../../crates/roym_core/src/card.rs#L11)).

#### Limits, privacy and security

**Requests from strangers.** I has never met B. Any person with a key can send a request. These rules bound the work:

- The caller limits of today stay: 60 calls an hour for one caller slot, 100 bad requests an hour for the node ([limits.rs:13](../../../../crates/roym_obligation/src/app/limits.rs#L13)).
- A request costs a signature or a row only when it carries an endorsement signed by the real holder of a real version. So only a holder of one of I's EEPs can cause work.
- **A refusal of the version needs no daily limit.** I signs it once, and sends the stored record to every loser. So a double spender with many keys cannot use up a limit and keep the real loser from its proof.
- **Refusals of one endorsement have a limit:** 5 a day for one version, by UTC day. After that, `retry-later`. These refusals are never a proof against A, so a delay keeps no such proof from B.
- **Reissues have a limit (OQ 37).** I signs at most 5 reissues a day for one EEP, by UTC day. A part of a partial transfer starts with the count that its parent has on that day. The next request gets `retry-later`. So the limit only delays, and it is not a reason to refuse (VX-27). Without it, a holder with two keys could make I sign without end, or cut one EEP into very many parts in a day. The count of one EEP never delays another person's EEP that was cut off on an earlier day.
- Answers go only to an address that A or B signed. B's own node stores only answers to endorsements that it knows.
- Refusal rows are kept 30 days after the EEP's expiry, and never less than 30 days after the endorsement's end. Then `obligation.drive` deletes them.

**What each person learns:**

| Person | Learns | Does not learn |
| --- | --- | --- |
| I | B's DID and address, and from the endorsement: the ids of the agreement and the commitment, and the part that B gets | the price, every other term, or why A gave the EEP |
| B | A (from the version), the version number, the home exchange of the issuing deal, hashes in `cause`, and A's earlier refusals of this version | the holders before A. The version number shows only how often the EEP changed. |
| A | that I answered, and B's DID | what B does with the EEP later |
| A loser of a double spend | the winner's DID, and the ids of its agreement and commitment with A | its terms |
| Readers of an exchange, when a double spend is published (H3) | the same as the loser, and A's obligation address | the terms of both deals |
| Readers of an offering (H3) | that the seller says it holds an EEP of I, with face value, expiry day, trade and area | the EEP id. But issuer, face value and expiry day together are close to an id. A reader can often see that two offerings mean the same EEP. |
| Readers of a want, or of the in-return terms of an offering (H3) | that this person says it can give, or takes, EEPs of these trades, near the area of the intent. When the person added issuers: also of these issuers. A want can also go to friend exchanges. | whether the person really holds such an EEP, its id, face value and expiry |
| The issuer that an intent names (H3) | nothing: no node tells it. It can read the intent like any other reader. | – |
| A person that A showed an EEP to (H2) | the whole version: the issuer, the id, the face value, the expiry, and the issuer's refusals of earlier endorsements | the holders before A |

Because an EEP can be passed only after the reissue (OQ 24), no chain of endorsements exists, so nobody sees more than one earlier holder.

**The per-issuer limit.** `limit.check` counts `eep-transfer` lines that this person receives, for each issuer. It adds EEPs that are on their way in, and it still counts EEPs that are on their way out. It warns and never blocks (VX-19). Today the check works for one issuer, the other party ([holding_limit.rs:126](../../../../crates/roym_obligation/src/app/holding_limit.rs#L126)). H1 builds the check for one transfer. H2 adds one call for each issuer of a bundle.

**A silent issuer.** I can stay offline until the endorsement ends, at most 30 days. Then A still holds the EEP, and no record blames I. A reader sees "no answer from the issuer was seen". A can still demand the EEP before it expires, and a demand has a deposit proof. This is the known limit of OQ 27.

**A stolen key of A.** A thief with A's delegated key can pass A's EEP to itself. I reissues it, because the endorsement is valid. A later revocation does not undo the reissue. This is the same risk as for every signed act of a person. The short life of a delegated key bounds it.

**A stolen key of I.** A thief can sign a false version for a new holder. I's own node does not know this version and refuses it. B's check before it accepts does not see this. B is safe only after the reissue, which I's own node signs. This is a reason to pay after the reissue.

#### Event log, statement and backup

- New log events: `eep-passed` (A), `eep-taken` (B), `eep-reissued` (I), `reissue-refused` (all three), `eep-made-transferable` and `eep-fork-settled` (H2).
- The statement's positions follow the holder. At the end of a period, A no longer shows the EEP, and B does. A transfer settled by an agreement has its commitment row, as an issue and a return have.
- Locks, `take:`, `answer:`, `refusal:` and `pendreissue:` rows are in collections that the backup carries already. Two rules on import: a lock is never dropped, and an index row in `outbox` is rebuilt.

**After a restore, A must ask the issuer before it passes an EEP.** A's node may have lost a lock, or the fact that it gave the EEP away. Today a holdings request does not help: I sends only the live versions that name the requester ([holdings.rs:131](../../../../crates/roym_obligation/src/app/holdings.rs#L131)). A passed EEP is not among them, and A's node cannot see that it is missing. So H1 changes the request:

1. `eep-holdings-request` gets the field `versions: [{ eep_id, version }]`, 0 to 64 entries: the live versions that A's node believes it holds.
2. I answers each entry for which its own record of that version names A. When the version is still the latest, I sends it again. When it is not, I sends the next version, and for a split also the parts that name A. A's node can take the next version with the rule of today, because it extends a chain that A holds. It can take the parts with the new rule for a holdings answer (OB-124).
   - **A version that I does not know.** I sends an `eep-decline` with the code `version-unknown`, whose `answers` names the holdings request. Today a holder takes a decline only for a demand or a split request ([decline.rs:20](../../../../crates/roym_obligation/src/app/receive/decline.rs#L20)), so H1 adds the holdings request. I does this only when it knows the requester as the holder of at least one version. So a stranger with a new key cannot make it sign.
   - `eep-unknown` is the answer only when I knows no version of the requester at all.
   - In both cases I has answered, so A may pass the EEP. B's request then carries the version, and catch-up decides.
3. After a known restore (the `restore:` row), A's node signs no endorsement for a version that it stored before the backup, until I has answered for it. `transfer-check` refuses with `ask-issuer-first`. The Hub shows "Ask the issuer if you still hold this", and the node asks by itself after the import.

The limit of one holdings answer an hour for one holder stays. A with more than 64 live versions of one issuer needs more than one request.

**Known limit.** An endorsement that A signed after the backup, and that I has not seen yet, is unknown to both nodes when the conversation is also restored from the old backup. I answers that A still holds the version. So the Hub also warns after a restore: "If you gave this EEP to somebody after <date>, do not give it again."

#### Who owns the shared criteria

| Criterion | Owner | What this document adds |
| --- | --- | --- |
| VX-24 to VX-29 | [roym-value-exchange](../roym-value-exchange/change.md) | The OB rows that prove them. H1 edits VX-26 (what counts as proof) and VX-27 (the fourth reason). |
| The overview's "Netting" (one swap record) | [roym-value-exchange](../roym-value-exchange/change.md) | OB-105. H2 edits the text: a swap is two transfers (OQ 32). |
| VX-19 (limit) | [roym-value-exchange](../roym-value-exchange/change.md) | OB-103 |
| AG-4 (kinds and tables), AG-26 (`refused`) | [roym-agreements](../roym-agreements/change.md) | The table of `eep-transfer`, the track ends, and the event `transfers-ended`. H1 edits AG-26 to name four allowed reasons, and the values `version-unknown` and `endorsement-ended`. H1 adds the reason codes `not-endorsed`, `no-answer-seen`, `awaited-not-settled` and `transfer-not-done`. |
| RP-4 to RP-6, RP-12 (evidence), RP-32 (blame), RP-45 (home exchange) | [roym-reputation](../roym-reputation/change.md) | The second basis, the new `eep_records`, and the lines for each end of a transfer. H3 edits those rows. |
| The rows for `accepts`, `gives`, `in_return` and matching | [roym-intents](../roym-intents/change.md), [roym-intent-matching](../roym-intent-matching/change.md) | The issuer and category lists, and the `eep` block. H3 edits those documents, also the sentence in roym-intent-matching that the exact issuer is agreed in the quote. |
| S-1, `D-C6-6` (mailbox) | [service-mailbox](../service-mailbox/change.md) | nothing new |

#### ADR-0032 and a new ADR

ADR-0032 already says that EEP versions, fork proofs and double-spend proofs are shown whole. It names no endorsement and no refusal. Four facts are new:

1. A refusal shows the winner to the loser.
2. A published double spend shows the winner, who did nothing wrong, to every reader of the exchange.
3. Every version shows the home exchange of its issuing deal.
4. A holder with no deal may publish.

ADRs are not rewritten. So a new ADR is useful (OQ 35).

### Rejected options

- **A separate return endorsement record for `eep-return`.** The claim at signing time already locks the version, and the holder's agreement half already says it returns it. A second record would add a holder step that changes nothing.
- **A random EEP id, or the hash of version 1.** A random id lets a crash or a restore make two EEPs for one commitment. A hash of version 1 cannot be named before version 1 exists. A derived id solves both.
- **A closing record that is not a version.** Then the fence for "the version after v" would need a second unique row. With closing as a version, one unique insert on `(eep_id, version)` orders every change.
- **Deleting a released claim row.** Two releases that race could delete a newer claim. Claim rounds never delete, as the scheduling extension's seats do not.
- **EEP versions on the obligation channel inside an agreement.** The issuer would need the holder's obligation address, which no record of the deal carries. The conversation is already there.
- **Acknowledgements as cards.** Split parts and holdings answers come with no conversation, so acknowledgements would need two paths. One path, the obligation channel, serves every version.
- **A plain hash of the demand in the deposit, signed by the mailbox.** The mailbox cannot check it. A holder could deposit garbage with the hash of a real demand and frame the issuer. Re-sealing from a seed binds the stored bytes to the demand.
- **A full version chain in every catch-up.** The latest issuer-signed version already says who holds the EEP now. A chain adds size and a second round trip, and helps only to find a fork, which rule 5 finds without it.
- **Automatic fork settlement in M08E.** A fork needs a stale reissue to another holder, which only transfer makes possible. Settle it where it can happen.
- **Comparing the caller's DID with the record's signer, or narrowing who may carry a demand.** The verified caller names a service, not a person. Any verified caller may carry a principal's signed proof, and the receiver checks the proof.
- **A signed outstanding total record in M08E.** Nothing reads it yet. M08G's standing card is where a stranger sees it.
- **A personal message field on an EEP.** Rejected by the overview. Thanks belong in an opinion.
- **Showing a demand as a decline when it got no answer.** No answer is weaker evidence than a decline, and a reader must see the difference.
- **One shared event log for `transaction` and `obligation`.** Rejected by the agreements document: two writers, and no derive step could repair it.
- **Releasing an unconfirmed claim at the quote's expiry.** A countersigned half signed before the expiry may arrive later, and the agreement is then formed with its returned version free. The expiry bounds the writer's decision, not the time the issuer learns of it.
- **Refusing `agreement.cancel` for every agreement with an `eep-return`.** It would take "cannot deliver" away from every redemption. Only the case where the counterparty receives an `eep-return` races.
- **Signing a decline for an unknown EEP or a non-holder.** Any verified caller with a fresh key could make the node sign, store and send to an address it picks.
- **Holder-side locks on a held version.** The issuer's claim is the one fence. A second lock on the holder's node could disagree with it.
- **Asking the person to sign version 1.** The person already agreed to the EEP when it signed the agreement. A second action would only let an issuer agree and then not issue.

Rejected in H0, for M08H:

- **The endorsement moves the EEP by itself.** Then two people could each believe that they hold it, and only the issuer could tell. The issuer stays the only writer.
- **A transfer with no agreement.** A gift can be an agreement with one commitment. A second path would need its own states and its own evidence.
- **The refusal as an `eep-decline` with more codes.** A decline answers the holder of a version. A refusal goes to a person who does not hold it, names the endorsement, and carries proof. One record for both would have many empty fields.
- **A `commitment-failure` for a refused transfer.** Neither party of the deal decides it. The issuer's signed refusal is the record.
- **Waiting while a redemption claim is open.** The new holder would wait up to the end of another deal it cannot see. VX-27 allows a refusal at once.
- **Sending the reissue as an `eep` card.** The issuer is not in the conversation of the two parties.
- **Keeping the old holder's copy out of `held`.** The statement needs the version that ended its position, and the EEP may come back.
- **The EEP id in a published offering.** It would let anybody follow one EEP.

Rejected in review round 10:

- **One refusal for each request, with a daily limit.** A double spender with many keys could use up the limit every day, and the real loser would never get its proof.
- **A lock that only the issuer can open.** When the issuer or the new holder is gone, the old holder could never use its EEP again.
- **One swap record that holds both endorsements** (the overview's rule; OQ 32 option A). It counts only with both signatures. Without an order between the two issuers, one person could get the other's EEP and keep its own. With an order, it is almost the same as two transfers, and it needs its own ids, locks, proofs and PR.
- **An end date that the old holder chooses.** It could sign an endorsement that ends at once, take the payment and leave no mark.
- **A time limit in the double-spend proof for an endorsement that the issuer used.** A double spender would only have to wait.
- **Giving every late reissue 30 new days.** Two people could pass an EEP between them each month, and it would never end.
- **A double-spend proof from any two records of the holder.** An honest holder also signs acknowledgements, demands and split requests for the version.

## Open questions

Each has a recommendation and a reason. The owner decided OQ 1 to 37: OQ 3, 13, 16, 17 and 18 on 2026-11-26, OQ 23 on 2026-12-10, the others up to OQ 22 on 2026-12-07. OQ 24 to 37 (for M08H) were decided on 2027-01-01. No question is open.

1. **The default EEP expiry, and its limits.**
   Recommendation: default 12 months, the overview's first value. The agreement names a life (`expires_in_secs`), from 7 days to 5 years, counted from version 1's signing time.
   Reason: 12 months covers a season of goods or services. The lower limit equals the longest time an open mailbox holds a message: an issuer may be offline that long, so a shorter EEP could end before the issuer ever sees a demand. A demand that reached the issuer or its mailbox before the expiry must still be answered in its notice, so the holder always gets one full notice for a demand made in time. The upper limit keeps old promises from outliving the people's plans. The overview says EEPs "can live for years", which 5 years allows. A life, not a date, because a quote can live 90 days, and a date written in it could be past when the agreement forms (review round 1, P5, P21).
   **Decided 2026-12-07, owner:** as recommended.

2. **A refused EEP in a bundle: one payment commitment per EEP, or one payment with a refund rule.**
   Recommendation: decided in H0. M08E has no bundles and no refusals, so it does not need the answer.
   **Decided 2026-12-07, owner:** as recommended: H0 decides it.

3. **A redemption whose delivery the holder never confirmed.** (New.)
   The overview (VX-17) says that if the issuer's delivery ends unconfirmed, the issuer reissues the EEP to the holder. A later owner decision made closing optional (VX-55). So a holder who never confirms would get both the goods and the EEP back.
   The options:
   - **A.** Close the EEP when the issuer's delivery ends `ended-unconfirmed` with `claimed: true` (the issuer says it delivered). Reinstate only when the issuer made no claim.
   - **B.** The overview's reading: reinstate whenever the issuer's delivery ends unconfirmed.
   - **C.** A, plus a way for the holder to contest: a signed "not received" half by the receiver of a commitment, inside the `eep-return`'s resolution window, which moves the result to reinstate. (From review round 1, P21.)
   The review's point: A moves a new risk to the holder. The overview says the holder carries "only the risk that the issuer fails to deliver". Under A it also carries the risk of a false claim of delivery, and today the protocol gives a receiver no signed way to say "not received". The draft's reason ("not, on its own, negative evidence") answers another question.
   Recommendation: A in M08E, and decide C together with the agreements document's open question 15 (a signed "not received" claim), which the owner placed with M08G on 2026-11-20.
   **Decided 2026-11-26, owner:** as recommended. Option A in M08E. Option C is decided in M08G, together with the agreements document's open question 15.
   Reason: B gives a holder who never confirms both the goods and the EEP back, which breaks "closing is optional" for the issuer. C needs a new signed record for every commitment kind, which is exactly what agreements question 15 deferred, and one record should serve both. Until then, a holder who did not get the goods has the issuer's signed claim with no confirmation as evidence, and its opinion. The function in [Resolving a return](#resolving-a-return) is written so that B is one line ("not claimed" also covers `claimed: true`), and C is one more event.

4. **Must an EEP's currency equal the agreement's currency, and its face value equal the declared value?** (New, from the agreements document.)
   Recommendation: yes, both.
   Reason: "one currency per agreement" needs it, and the statement then shows an EEP at its face value with no second number. A discount shows in the values of the other side's commitments.
   **Decided 2026-12-07, owner:** as recommended.

5. **Drop the overview's `returned` state and the return endorsement.** (New.)
   Recommendation: yes. `eep-return` goes `promised` → `closed`, with `reinstated` as a failure end.
   Reason: the claim at signing time and the holder's agreement half already do what the endorsement would do. One record and one step fewer. M08H still has endorsements for transfers, where the issuer is not a party.
   **Decided 2026-12-07, owner:** as recommended.

6. **The redemption notice.**
   Recommendation: 7 days, fixed, written into each demand as `answer_by_secs`.
   Reason: it equals the open mailbox's longest time-to-live (`OPEN_MAX_TTL_SECS`), so a demand that the issuer did not collect in time has also expired at the mailbox, and the evidence is clean. A dedicated mailbox may keep a message 30 days (`DEDICATED_MAX_TTL_SECS`). That is not a reason for a longer notice: a fixed notice makes evidence comparable between issuers.
   **Decided 2026-12-07, owner:** as recommended.

7. **A "deposit first" option for demands.** (New.)
   Recommendation: yes. When the issuer has a mailbox, the holder's node deposits a demand even when a direct call would work.
   Reason: a direct delivery leaves the holder no evidence that a third party can check. The cost is a delay of at most one pull (60 seconds) and an `enqueue` option, built in E2b with the deposit status read (see [The send path](#the-send-path)). The same option serves declines and acknowledgements, which then get a third-party time (open question 17).
   **Decided 2026-12-07, owner:** as recommended.

8. **Issue version 1 with no person action.** (New.)
   Recommendation: yes. The issuer's node signs version 1 when the agreement forms.
   Reason: the person agreed to the EEP when it signed the agreement. A second step would only let an issuer agree and then not issue (principle 13: the least ceremony).
   **Decided 2026-12-07, owner:** as recommended.

9. **What "has a published offering" means for VX-13.** (New.)
   Recommendation: an active offering in the issuer's own catalog, published to a directory or not.
   Reason: the issuer's node can check it alone and at once. A stranger may reach an offering by a direct link, and the node cannot know what other nodes found. Since M08D a listing is an intent of kind `offer`, and the rule applies to an active offering in the issuer's own `catalog`.
   **Decided 2026-12-07, owner:** as recommended.

10. **Partial redemption by a change EEP, not by a split.** (New.)
    Recommendation: the Hub builds "pay ₹200 with a ₹300 EEP" to the issuer as one agreement with a return and a new ₹100 EEP. A split stays for a holder who wants smaller parts.
    Reason: one agreement, one decision on the issuer's node, no extra wire call, and no new mechanism.
    **Decided 2026-12-07, owner:** as recommended.

11. **Two revocation reasons only: `retired` and `compromised`.** (New.)
    Recommendation: yes. A lost device is `compromised`.
    Reason: the rule has two behaviours. More reasons would be labels with no effect, and a wrong label could weaken a check.
    **Decided 2026-12-07, owner:** as recommended.

12. **Revocation checks only in `obligation` in M08E.** (New.)
    Recommendation: the time rule goes into `signed_record` for every caller. Only `obligation` reads anchors and passes a revocation source. The other Roym services keep `EmptyRevocations` until a backlog item wires them.
    Reason: EEPs are the records that live for years. Wiring every service is a larger change, and today no other Roym record depends on it.
    **Decided 2026-12-07, owner:** as recommended.

13. **`obligation` always deployed with a mailbox.** (New.)
    Recommendation (first draft): yes, and fail the deploy when no mailbox host can be found.
    **Decided 2026-11-26, owner: reversed.** `obligation` is not required to have a mailbox, and a deploy without one does not fail. The owner's reason: a mailbox gives limited protection anyway, because the issuer can drop it later and a mailbox operator can drop the receiver. At most the deploy warns. What follows is in [An issuer or holder with no mailbox](#an-issuer-or-holder-with-no-mailbox): a demand to an offline issuer with no mailbox waits in the holder's own outbox and arrives only when both nodes are online at the same time, the "no answer" evidence is weaker, and acknowledgements have no third-party time. VX-15 then holds only in a weaker form (see [Deviations](#deviations)).

14. **Mailbox eligibility covers all of `invoke`.** (New, from the code.)
    Recommendation: accept it for M08E. The admission table is the gate, and a deferred call to a local-only method is closed with an unsigned `rejected(call_failed)`.
    Reason: per-JSON-method eligibility would need the mailbox puller to read inside Roym's request. Nothing reaches a local-only method this way.
    **Decided 2026-12-07, owner:** as recommended.

15. **Should the demand carry the holder's prekey bundle, so the issuer can quote while the holder is offline?** (New.)
    Recommendation: not in M08E. The issuer's quote waits in the conversation outbox until the holder's node is online once. Add a backlog row.
    Reason: first contact for an offline party is a Conversation feature that the mailbox change left out. Solving it inside `obligation` would duplicate it.
    **Decided 2026-12-07, owner:** as recommended.

16. **May an issuer refuse a split, and for which reasons?** (New, review round 1, P11.)
    The overview says only "The issuer signs every split" and "A holder asks the issuer to split". The draft made the node split with no person action, and said a refusal would count against the issuer. That is a new product rule, and without limits it is an abuse path: each split costs the issuer 17 signatures and about 20 rows, and parts can be split again.
    Recommendation: the node splits automatically inside fixed limits (each part at least one major unit of the currency, so a face value under two major units cannot be split; at most 64 live EEPs of one issuer per holder), and declines with `split-limit` above them. Inside the limits, the reference code never refuses. A refusal inside the limits is not marked as evidence by Roym: the reader judges it, as for a decline.
    Reason: a split changes nothing the issuer owes in total, so a person's choice adds nothing inside sane limits, and an issuer who is offline cannot be asked. The limits stop the cost from growing without end. Not marking refusals keeps principle 1: Roym ships no acceptance policy and no score.
    **Decided 2026-11-26, owner:** as recommended.

17. **How strong is a holder's acknowledgement for a third party after the issuer's key is revoked as `compromised`?** (New, review round 1, P12.)
    The overview's rule accepts a record "countersigned or acknowledged" before `effective_from_secs`. The acknowledgement's time is written by the acknowledging party. A forger with the stolen key can make a second identity of its own sign a back-dated acknowledgement. The issuer's own node can tell (it is the single writer). A third party cannot.
    Recommendation: a third party counts an acknowledgement at full strength only when it comes with a third-party time: the mailbox's `stored` receipt of the acknowledgement's own deposit, with its deposit proof. Acknowledgements go "deposit first", so an honest holder usually has one. Without it, the third party's Hub shows "acknowledged, time not checked". The issuer's own node keeps the overview's rule, backed by its store.
    Reason: it is the only time in the design that the forger cannot write, and it costs no new record. It narrows the overview's rule for third parties, so the owner decides.
    **Decided 2026-11-26, owner:** as recommended. With open question 13 reversed, an issuer may have no mailbox. Its holders' acknowledgements then have no third-party time, and a third party shows all of them as "acknowledged, time not checked" (see [An issuer or holder with no mailbox](#an-issuer-or-holder-with-no-mailbox)).

18. **Narrow `agreement.cancel` when the counterparty receives an `eep-return`.** (New, review round 1, P7.)
    In a one-way set-off, the issuer (the counterparty) gives nothing else and closes its EEP at the first snapshot. The writer (the holder) could still cancel before the closing card arrives, because every commitment still reads `promised`. The holder would lose the EEP in a cancelled deal.
    Recommendation (narrowed in review round 2, P30): the writer refuses `agreement.cancel` with `eep-return-to-counterparty` only when the counterparty receives an `eep-return` and gives no commitment other than `eep-return` commitments. This includes a two-way set-off. The race exists only then: a counterparty issuer that gives something else closes only after the writer's snapshot shows that commitment final, and by then cancel is refused anyway. So a holder that writes a redemption quote ("my ₹300 EEP for your 2 kg of wheat") can still cancel while nothing has moved, and a writer that is the issuer can always cancel as before.
    The wider rule of round 1 (refuse whenever the counterparty receives an `eep-return`) is the other option. It is simpler to state, but it takes cancel away from every holder-written redemption for no safety gain.
    Reason: the race is between two nodes and cannot be closed by timing. The other options were worse: refusing cancel for every agreement with an `eep-return` removes "cannot deliver" from every redemption; a grace period does not help a node that is offline; waiting for a moved commitment never ends in a pure set-off, where nothing else moves. It changes the agreements document's cancel rule, so the owner decides.
    **Decided 2026-11-26, owner:** as recommended: the narrow rule.

19. **More evidence when the issuer has no mailbox.** (New, from the owner's decision on open question 13.)
    Two ways could give back some of the evidence a mailbox gives:
    - **A.** The holder deposits its acknowledgement in any mailbox, its own for example, only to get a third-party time. The deposit proof check would need a row whose destination is not bound to the issuer.
    - **B.** The issuer's node signs a short "received" receipt in the direct reply of `obligation.demand`, so a direct delivery has the strength of a signed `delivered` receipt.
    Recommendation: neither in M08E. Two backlog rows, and M08G's reputation document decides what evidence weighs.
    Reason: both add a record or a proof rule for a case the owner accepted as weaker. B is only as strong as the issuer's own node, as the `delivered` receipt is. A has no cost to the issuer and is the stronger of the two, so it is the first to add if M08G needs it.
    **Decided 2026-12-07, owner:** as recommended.

20. **The `eep` entry in an offering's `accepts` and a want's `gives`.** (New, from M08D.)
    M08D left the entry as a yes-or-no flag and asked M08E to decide. The entry says "I accept EEPs from my buyers" (an `eep-issue` by the buyer). It has nothing to do with redemption: an issuer's duty covers its own offerings whatever the entry says.
    Recommendation: keep the flag with no data in M08E. The Hub's quote form offers an `eep-issue` line when the offering accepts EEPs, and no node rule ties the entry to an EEP commitment, because the seller signs the quote anyway. Accepted issuers, or a limit on the entry, come with EEPs listed for trade in M08H.
    Reason: the signed quote is where a seller says what it accepts, and it can leave out what it does not. A node rule would need a field no record carries. The flag stays useful as a hint for the quote form.
    **Decided 2026-12-07, owner:** as recommended. See [The `eep` entry of an offering or a want](#the-eep-entry-of-an-offering-or-a-want).

21. **OB-61's Hub revoke action does not exist.** (New, from the code.)
    The Hub cannot revoke a key today. Its "revoke" screens withdraw membership credentials, not keys. Building a key revoke screen is new work.
    Recommendation: E1 changes `RegistryClient::revoke_key` and `roymctl identity revoke-key` only. E0 removes the Hub from OB-61, and E1 adds a backlog row for a Hub key revoke screen (target TBD).
    Reason: `roymctl` is the path that writes a revocation today, and OB-61's rule is about the time that a key compromise needs. A Hub screen is a separate feature, and no slice of M08E builds it.
    **Decided 2026-12-07, owner:** as recommended.

22. **The "above the listed price" check after intents and variants.** (New, from M08D.)
    A deal names one offering for the whole deal, in `DealTerms.intent_id`, and a commitment names no offering. An offering with variants keeps `price.amount_minor` equal to the lowest variant amount, as a "from" price. So the old rule, which compared each issuer-given commitment whose hidden field named the demanded record with that record's `fixed` price, read a field that no commitment carries, and it warned falsely for a variant priced above the "from" price.
    The options:
    - **A.** The demand names `intent_id`, `intent_record` and `variant_id`. The check runs only when the quote's hidden `terms.intent_id` is the demanded `intent_id`, the issuer gives exactly one `fulfilment` commitment, and the demanded version has the `fixed` model with an amount in the agreement's currency. It compares the declared value with the demanded variant's amount.
    - **B.** Keep the old shape with the new names, and compare with `price.amount_minor`. It warns falsely for an offering with variants.
    - **C.** Drop the check, and always show "price not checked".
    Recommendation: A.
    Reason: "exactly one fulfilment" is the shape that "agree as listed" builds, so the common redemption is checked, and a quote with two lines reads "price not checked" instead of a false warning. The new field costs one string in a record that no code has built yet. B teaches the holder to ignore the warning, and C leaves OB-19 with nothing to test.
    **Decided 2026-12-07, owner:** as recommended. See [List price is a maximum](#list-price-is-a-maximum).

23. **A `transferable` flag on an EEP.** (New, from the owner, 2026-12-10.)
    The overview rejected a non-transferable flag, because the issuer confirms every transfer anyway. But then a holder learns only at transfer time whether the issuer will reissue, and a refusal says nothing about the issuer, because no rule was promised.
    Recommendation: a field `transferable: bool` in every EEP version. The issuer chooses it in the `eep-issue` commitment, so the holder agrees to it with the quote; the Hub's default is `true`. It may change only from `false` to `true`: the holder asks, and the issuer signs a new version. It never changes from `true` to `false`, because that would take a right the holder already has. M08E adds the field and its rules (E3). The holder's request and the new cause come with transfer in M08H.
    Reason: with `true`, the issuer has promised to reissue, and may refuse only for the reasons of VX-27, so a refusal for another reason is evidence against it. With `false`, the holder knew it before accepting, and a market can price it. The field goes in now because E3 fixes the record format; adding it later would need `eep` version 2.
    **Decided 2026-12-10, owner:** as recommended. See [The EEP record](#the-eep-record) and [Making an EEP transferable](#making-an-eep-transferable).

Questions 24 to 35 are new, from H0 (2027-01-01). Questions 36 and 37 come from review round 10. All are for M08H. **The owner decided all of them on 2027-01-01,** as recommended, with a comment on 26, 27 and 32.

24. **May an EEP pass through several people while the issuer is offline?** (New, H0.)
    The overview says yes: each new holder adds an endorsement, and the issuer checks the chain.
    - **A.** No. An EEP can be passed on only after the reissue.
    - **B.** Yes, with a limit, for example 4 endorsements.
    - **C.** Yes, with no limit, as in the overview.
    Recommendation: A for M08H.
    Reason: with a chain, one double spend at the start breaks every later deal. Each later holder would also see all earlier ones. The issuer must then decide between chains that share a part, and that adds many race cases to the most delicate code. Most issuers will answer within minutes or a day. The step is not lost: the record can get a `prior_endorsement` field later. This changes an overview rule, so it needs your yes.
    **Decided 2027-01-01, owner:** as recommended (A).

25. **What happens to the payment when one EEP of a bundle is refused?** (Overview open question; moved here by open question 2. Changed in review round 10, P63.)
    - **A.** A commitment that names transfers in `after` ends by itself (`transfer-not-done`) when all of them have ended and none was reissued. This covers a refusal, a cancel and "no answer". The Hub builds one payment for each EEP.
    - **B.** One payment for the bundle, and the people agree a refund.
    - **C.** The whole agreement ends when one EEP is refused.
    Recommendation: A, and B stays possible for people who choose it.
    Reason: A needs no refund in the usual case, because the payment comes after the reissue. It works also for goods or a lesson in place of money. It uses a field that exists. C breaks VX-29.
    Cost of A: the list `after` gets an effect. Today it is only shown. It also changes the track end of a commitment that waits (question 27).
    **Decided 2027-01-01, owner:** as recommended (A, and B stays possible).

26. **The fourth refusal reason, and the reason "already used in a redemption".** (Task.md, AG-26; open question 23. Changed in review round 10, P49 and P56.)
    Part 1: the name of the fourth reason is `eep-not-transferable`, and VX-27 and AG-26 then say "four reasons". The record also has the value `version-unknown`. It is not an allowed reason: it says "my records do not have this version", and it always counts against the issuer.
    Part 2: who does `eep-claimed` count against? The issuer can say it without proof, because the redemption deal is private.
    - **A.** Nobody, from this record alone. The refusal names only the agreement id or the next version's id.
    - **B.** The old holder, as for a double spend.
    - **C.** The issuer must show a part of the redemption deal as proof.
    - **D.** The old holder signs a small record "I return this version" when a return forms. The issuer puts it in the refusal. Then every reader can check the double use, with no deal terms.
    Recommendation: confirm part 1, and A for part 2.
    Reason: with B, a dishonest issuer can blame an honest holder. C shows hidden terms of a deal to a stranger, and ADR-0032 allows no such grant in version 1. D is good proof, but it brings back the record that open question 5 dropped, and it changes the built return flow. It can be added later.
    Costs of A, both with a dishonest old holder:
    - It can pass a version and then return it to the issuer. The new holder gets `eep-claimed`, and no record blames the old holder.
    - It can split the EEP first and then pass the closed version. The new holder gets `eep-claimed` too, with the same result. The issuer's signed closing version shows that the split was done, so this could become a proof later.
    **Decided 2027-01-01, owner:** as recommended (part 1 confirmed; A for part 2), with the second cost above written down.

27. **How does a transfer end when no answer comes?** (New, H0. The agreements document names no end for this. Changed in review round 10, P51 and P55.)
    - **A.** 37 days after the agreement it reads `ended-unconfirmed` with the reason `no-answer-seen`, which counts against nobody. The endorsement is good for at most 30 days, and a fixed rule gives its end date. After that the issuer cannot reissue, and the old holder can use the EEP again. A commitment that waits for another one ends later than that one.
    - **B.** It stays `endorsed` until the EEP expires.
    - **C.** As A, but the reason names the issuer (`issuer-silent`).
    Recommendation: A.
    Reason: every other commitment has an end, and a deal that never ends blocks the statement and the evidence. The end date in the endorsement makes it safe for the old holder to use the EEP again. With C, the issuer gets the blame also when it never got the request.
    Limit of A: an issuer that stays offline for 30 days stops a transfer, and no record blames it.
    **Decided 2027-01-01, owner:** as recommended (A), on the condition that the end date of an endorsement is checked (P68). This is done: see [New records](#new-records) and "Which endorsement counts" in [The eep-transfer commitment](#the-eep-transfer-commitment).

28. **Who answers a request to make an EEP transferable?** (Task.md.)
    - **A.** The issuer's person, for each request. No answer has no effect.
    - **B.** The issuer's node, always yes.
    - **C.** A setting of the issuer: always yes, always no, or ask.
    Recommendation: A.
    Reason: the issuer chose "not transferable" on purpose, so the node must not change it alone. Such requests are rare, so a setting is not worth its cost now.
    **Decided 2027-01-01, owner:** as recommended (A).

29. **How is an issuer fork settled?** (VX-24; deferred backlog. Changed in review round 10, P61.)
    - **A.** The issuer's person presses a button. The holder of the version that the issuer's node did not know gets a new EEP with a new id.
    - **B.** The node does this by itself as soon as it sees the fork.
    - **C.** Nothing is signed. Both holders keep one id, and the issuer's node keeps two separate lines.
    Recommendation: A.
    Reason: the issuer owes both, so the new EEP adds no new debt. But a stolen old key can also make a false fork. With B, the node would then turn a false version into a real EEP. With A, the Hub first asks the issuer to check its keys. C makes every fence key longer for a very rare case.
    **Decided 2027-01-01, owner:** as recommended (A).

30. **Does a version show its home exchange?** (Task.md, "The home exchange after a transfer". Changed in review round 10, P59.)
    The home exchange itself does not change after a reissue. The question is whether the new holder can check it.
    - **A.** A new signed field `home_exchange` in every version. The first holder's node and the writer refuse a version 1 that names another exchange than the deal.
    - **B.** No field. The new holder sees "your node cannot check the exchange", as today.
    - **C.** The home exchange moves to the exchange of the deal between the old and the new holder.
    Recommendation: A.
    Reason: it also tells a holder with no deal where it can publish (question 31). The check stops an issuer from writing its own exchange into the version. C would let two friends move an issuer's record to an exchange they control. Cost of A: each later holder learns one hidden term of the first deal. Today it learns the same term from the first demand quote.
    **Decided 2027-01-01, owner:** as recommended (A).

31. **What can a holder with no deal with the issuer publish, and where?** (Task.md; deferred backlog. Changed in review round 10, P60.)
    - **A.** A decline with no code, or with `offering-withdrawn` or `version-unknown`; a refusal whose reason does not hold; and a fork proof. At the home exchange that the version names, when the issuer or the holder has a publication there (now, or within the longest retention time).
    - **B.** The same, at any exchange where the issuer has a publication.
    - **C.** Nothing. The holder can only show its records in a chat.
    - **D.** As A, but with no need for a publication. The version signed by the issuer is the gate.
    Recommendation: A.
    Reason: the issuer signed the exchange's name into the version, so the place is fair to both. With B, the holder chooses the place, and RP-45 rejected that. With C, an issuer could refuse every new holder and nobody would see it. D does not stop spam: one person can make two free keys, sign an EEP from one to the other, and fill any exchange with reports about keys that nobody knows. Limit of A: no evidence when the issuing deal had no home exchange, and none for "no answer".
    **Decided 2027-01-01, owner:** as recommended (A).

32. **The two-party swap.** (Overview, "Netting". Changed in review round 10, P52: new recommendation.)
    - **A.** One record with both endorsements. It counts only with both signatures. The second issuer acts only after the first one reissued.
    - **B.** No new record. Two normal transfers, where the second waits for the first (`after`).
    - **C.** Leave swaps out of M08H.
    Recommendation: B, in one currency only.
    Reason: the review found that A, as first written, could take one person's EEP and give nothing back. The fix is an order: first one EEP, then the other. With that order, A is almost the same as B. A has one advantage: the second person has signed already, so it cannot just stop. With B it can, and then a record about it says "did not pass the EEP on". In both options the person who gives first has a risk. A costs a second kind of record in the most delicate code, and a fifth PR.
    **B changes an overview rule** ("one swap record holds both endorsements").
    A swap between two currencies is two agreements, because an agreement has one currency.
    **Decided 2027-01-01, owner:** as recommended (B, in one currency only), on the same condition (P68), which is met. This changes the overview's rule of one swap record. H2 changes the overview's text.

33. **What does an offering or a want say about EEPs?** (Left to M08H by the intents document.)
    - **A.** The `eep` entry gets a list of issuers. An intent gets an optional block for an EEP as the thing that is offered or wanted (issuer, currency, face value, expiry day), with no EEP id.
    - **B.** Only the list of issuers.
    - **C.** As A, and the offering also names the exact EEP (id and version).
    Recommendation: A.
    Reason: B does not meet the goal "list EEPs for trade". C lets every reader follow one EEP through all its holders, and an exchange cannot check it anyway.
    **Decided 2027-01-01, owner:** as recommended (A).
    **Changed 2027-01-02, owner:** A, and both parts also name **categories** (what the issuer offers). The area of the intent says where the issuer works. Issuers are then optional in a want.
    Reason: with issuers only, a person must already know the plumber. "An EEP of any plumber in this area" could not be asked, so two strangers with a fair swap did not find each other. An EEP names no trade, so the category is the seller's word and the Hub says so.

34. **The size of the `obligation` component.** (New, H0.)
    Its accepted size is 2,115,018 bytes, and one slice may add at most 15% without your yes. H1 adds four record checks and a new flow, so it may go over.
    - **A.** Keep the 15% rule. The H1 plan measures first and asks you only when it is over.
    - **B.** Accept a larger growth for H1 now, for example 25%.
    Recommendation: A.
    Reason: there is no measurement yet. The plan can give you a real number.
    **Decided 2027-01-01, owner:** as recommended (A).
    **For H1, decided 2027-01-01, owner:** a limit of 2,600,000 bytes, because the H1 plan expects 2,420,000 to 2,540,000. The size at the end of H1 is the new accepted size.
    **Changed 2027-01-02, owner:** the limit for H1 is 3,200,000 bytes, because part 1 measured 2,954,883. The size at the end of H1 is still the new accepted size.

35. **Does M08H need a new ADR?** (Asked by the task. Changed in review round 10, P49 and P60.)
    Topic: **"Passing an EEP to another person: the issuer reissues, and what the records show"** (next free number: 0033).
    - **A.** Yes, one ADR, written in H1 after questions 24 to 32 are decided. It fixes: the issuer is the only one who moves an EEP; one transfer at a time; first processed wins; the refusal reasons; what counts as a double-spend proof; the order in a swap; and the four new disclosures (the winner of a double spend to the loser, and to the readers of an exchange; the home exchange in a version; evidence with no deal).
    - **B.** No. This document is enough.
    Recommendation: A.
    Reason: other clients must follow these rules, and change documents are archived later. ADR-0032 covers what is shown, and it is not rewritten.
    **Decided 2027-01-01, owner:** as recommended (A). The ADR also says what each node checks in an endorsement.

36. **Who loses the days when the issuer is offline?** (New, review round 10, P54.)
    Example: an EEP has 5 days left. The request reaches the issuer's mailbox today. The issuer's node comes back after 10 days.
    - **A.** The issuer. The arrival time decides, as for a demand (OB-54). The new version's expiry moves later by the waiting days, at most 30.
    - **B.** The new holder. The issuer's node looks at the expiry when it signs, and refuses with `eep-expired`.
    - **C.** As A, but the new version always gets at least 30 days, as a reinstatement does.
    Recommendation: A.
    Reason: with B, an issuer can end its own duty by staying offline. With C, two people can pass an EEP between them each month, and it never ends. A gives back only what the issuer's delay took.
    Cost of A: the expiry in a version can change by a transfer. And it needs an issuer with a mailbox. A mailbox keeps a message for 7 days, so the new holder's node sends the proof of its first deposit with a later request (added in review round 11, P72). With no mailbox, the days before the first direct call are lost.
    **Decided 2027-01-01, owner:** as recommended (A).

37. **How many reissues of one EEP may the issuer's node sign in a day?** (New, review round 10, P62.)
    - **A.** 5 a day for one EEP. A part starts with its parent's count of that day. After that, `retry-later`.
    - **B.** No limit.
    - **C.** The limit of 64 live EEPs for one holder also binds a partial transfer.
    Recommendation: A.
    Reason: with B, a holder with two keys can make the issuer sign without end. C is a reason to refuse, and VX-27 does not allow it. A only delays. Five is a first value; real use is one or two.
    **Decided 2027-01-01, owner:** as recommended (A).

## Tasks

- [x] E0: refresh of this document; every open question decided.
- [x] E1: revocations with a time and a reason, and the anchor read host function (OB-1 to OB-3, OB-50, OB-61; the host function part of OB-4; VX-22, rule only).
- [x] E2a: the signed `stored` receipt, sealing from a seed, the deposit proof and `verify_message` (OB-5; the transport unit part of OB-6; OB-56; VX-49).
- [x] E2b: the "deposit first" and "retry until" `enqueue` options, the deposit status read with `receiver_mailbox`, and `invocation.delivery()` (the WIT, the puller, the dual-build shim's `AppInvocation`, `roym_core::admit::delivery`, and a setter on the shared `TestHost` so that Roym service tests can fake it) (OB-63; the host-function test of OB-51; the router tests of OB-68 and OB-69).
- [x] E3a: the `obligation` service, the `eep` and `eep-acknowledgement` records, issue and receive as local methods, the acknowledgement, the wire table with `acknowledge` and `deliver`, the drive, the views, and `obligation.export` and `.import` with the backup section, `export_started_at_secs` and the `restore:` row (the service test of OB-4; OB-7 to OB-10; OB-11, the record shows `expired`; OB-12 and OB-13, the service part; OB-14 and OB-15, the service part; the obligation side of OB-22's version-1 case, with a restore of an old backup; OB-31; OB-43; OB-48; the service test of OB-51; OB-57; OB-60; OB-64; OB-65; OB-67; the wallet-row part of OB-69; the record part of OB-71; VX-13, VX-14, VX-21 and the record part of VX-50; the issuer-side service part of AG-24 and AG-25).
- [x] E3b: issue in a deal: `ResourceKind::Eep`, the `eep-issue` and `eep-return` kinds with their tables and the `eep` field, the validator, the `eep` card, `transaction`'s issue pass, filing arm and `eep-version` event, the Hub wallet, card and quote form, and demo story 80 (the deal part of OB-14; the two-node part of OB-15; OB-16; the transaction side of OB-22's version-1 case; OB-36 to OB-38; the Hub part of OB-69; the commitment and Hub parts of OB-71; the Hub parts of VX-21 and VX-50; the EEP kinds of AG-2, AG-4 and AG-6; AG-24 and AG-25 through OB-12, OB-13, OB-37 and OB-38).
- [x] E4a: redemption inside an agreement (OB-11, a claim of an expired EEP is refused, and a claim taken before the expiry still resolves after it; OB-20 to OB-22, without the version-1 case of OB-22; OB-24; OB-39 to OB-41; OB-45; OB-46; OB-52; OB-62).
- [x] E4b: requests over the wire, and catch-up after a known restore, which reads the `restore:` rows of E3. **Part 1 (the demand) and part 2 (split, holdings, catch-up and forks) are built.** (the three-node test of OB-6, and the record, binding, version and 24-hour parts of OB-6; OB-11, split refused and demand declined; OB-17 to OB-19; OB-23; OB-25; OB-28 to OB-30; OB-32; OB-33; OB-42; OB-44; OB-47; OB-49; OB-53; OB-54; OB-55; OB-58; OB-59; the two-node test of OB-68; the demand-screen part of OB-69; OB-70; the `Countersign` constructor for a checked deposit proof, which must live in `signed_record` because the fields are private, with the component sizes reported).
- [x] E4c: limits, totals, event log and statement (OB-26; OB-27; OB-34; OB-35; OB-66).
- [x] E5: close-out; every row audited; demo stories 80 and 81 run in `mise run demo`.

[M08E task.md](../../milestones/M08E-eeps/task.md) is the source for the order of the slices and their dependencies. This list must name the same OB rows, and the same part of each row that spans slices.

**M08H** (H0 is this extension of the document; no box is checked before the slice is merged):

- [ ] H1: transfer (size L; needs H0). **Too large for one PR. Two PRs:**
  - **H1, PR 1** (L; needs H0. Every owner question is decided, so the ADR can be written here): the records, `home_exchange` in every version, the chain rule, the lock, the reissue and the refusals, partial transfer, double-spend proof, the limits, the fork check in the admission step, the holdings request with versions, the fix for split parts in a holdings answer, the log and the backup; the new ADR. In `roym_core` and `roym_obligation`, and the check of version 1 on the writer's node. (OB-74 to OB-81; OB-83 to OB-88; OB-94; OB-95; OB-97; OB-98; OB-115 to OB-119; OB-121; OB-124; OB-125; and the record and service parts of OB-93 and OB-96.)
  - **Built in H1, PR 1:** [PR #481](https://github.com/syneroym/syneroym/pull/481). The code is in `roym_core`, `roym_obligation` and the parity and e2e tests. The obligation component is 2 987 588 bytes after the code review fixes, under the limit of 3 200 000 (owner, 2027-01-02), and `transaction` is 4 471 650 bytes.
  - **H1, PR 2** (L; needs PR 1): the `eep-transfer` kind, its table and its field; the track ends; the passes of `transaction`; cancel, and a transfer that waits for `after`; the card; the wallet, the quote form and the agreement panel; the multi-node tests; demo story 82. (OB-72; OB-73; OB-82; OB-89 to OB-92; OB-99 to OB-101; OB-120; the one-transfer parts of OB-103 and OB-104; and these parts of PR 1's rows: the multi-node runs of OB-79, OB-93 and OB-116, the warning of OB-96 and OB-119, and the release of the lock by the deal in OB-115.)
  - Quality reason for two PRs: PR 1 is the part where a mistake loses or doubles an EEP. It needs a careful review of its write order, with no Hub code beside it. It can be tested alone with service tests, as E3a was before E3b.
- [ ] H2: bundles, swaps and later changes (size L; needs H1). One PR.
  - Bundles and the payment rule (M): the bundle parts of OB-103 and OB-104; OB-102.
  - Swap as two transfers (S): OB-105. OB-106 is not built.
  - Showing a held EEP to one person, so that one person can write the quote of a swap (S): OB-126.
  - Making an EEP transferable (S) and settling a fork (S): OB-107, OB-108.
  - Demo story 83.
- [ ] H3: EEPs listed for trade, evidence, close-out (size L; needs H1). One PR.
  - Listings and matching (M): OB-109 to OB-111, OB-114. Matching by issuer, by category and by area. The stored columns of the block, and their use in the two match jobs.
  - Evidence of a holder with no deal, and of a double spend; the lines in the reputation view (M): OB-112, OB-113, OB-122, OB-123, and the evidence part of OB-125.
  - Close-out (S): every row audited, the living docs, the sibling documents, the backlog rows, demo story 84 (a swap found by trade and area, then two redemptions; it needs H2).

**Number of PRs: 4** (H1 two, H2 one, H3 one). If the H3 plan finds more than about 3,000 changed lines without tests, evidence becomes its own PR. Quality reason: public evidence about a person needs its own privacy review.

**Can H2 and H3 run in parallel after H1?** They can, except that the close-out in H3 needs H2. (The outline in task.md says that all of H3 needs H2.) But both change these files:

| File | H2 | H3 |
| --- | --- | --- |
| `crates/roym_web/ui/src/quote_form/` (`form.ts`, `rows.ts`, `defaults.ts`) | bundle and swap lines | start from an EEP offering |
| `crates/roym_web/ui/src/screens/wallet.ts` | transferable requests, forks | "Offer this EEP" |
| `crates/roym_web/ui/src/i18n/en.ftl`, `hi.ftl` | new texts | new texts |
| `crates/roym_core/src/record.rs`, `card.rs` | new record types | tests of the lists |
| `crates/roym_obligation/src/api.rs` | new methods | publishing reads |
| this document, `AGENTS.md`, `deferred-backlog.md`, `traceability-matrix.md` | both | both |

Recommendation: one after the other, H2 first. The Hub files overlap most, `form.ts` is already 866 lines, and H3 holds the close-out of all rows.

## Deviations

Each row is a rule of the overview or the agreements document that this design changes. Code-vs-plan differences found while building are added here too, at the moment they are found.

- **Overview, the EEP record: "id = hash of version 1".** The id is derived from the issuer and the cause of version 1 ([The EEP id](#the-eep-record)). A derived id is known before version 1 exists, and a repeat or a restore cannot make two EEPs for one commitment.
- **Overview, the EEP record: fields "provisional".** Fixed here, with three more: `prior`, `status` and `issuer_address`. `agreement` becomes part of `cause`.
- **Overview, commitment table: `eep-return` goes `promised → returned → closed`; "the holder signs the return endorsement".** No `returned` state and no return endorsement in M08E. `reinstated` is a new failure end (open question 5).
- **Overview, VX-17: "if the delivery then ends unconfirmed, the issuer reissues the EEP".** Reinstate only when the issuer made no claim of delivery (open question 3, option A, decided 2026-11-26). Option C is decided in M08G.
- **Overview, "the issuer closes the EEP only when its own delivery is done".** Refined: only the issuer's commitments other than `eep-return` count, so a set-off closes at once.
- **Overview, "a split is new EEPs; the original version is closed".** Kept, and the closing version lists the parts with a holder each, so that M08H's partial transfer uses the same write.
- **Overview, "No answer": proof that a `stored` receipt covers a demand.** Designed as re-sealing from a kept seed ([The mailbox side](#the-mailbox-side)). Adds a "deposit first" option, because a direct delivery leaves no third-party proof (open question 7).
- **Overview, mailbox change: the `stored` receipt signs "deposit id, destination, message hash and time".** The mailbox cannot know the message hash, which is computed from the plaintext. It signs the hash of the sealed bytes instead, plus the mailbox DID and the time-to-live.
- **Overview, revocations: "today a revoked signing key fails every record it ever signed".** True only for a caller that passes a revocation source. No Roym caller does today, so today no Roym record is checked against revocations at all. M08E wires it into `obligation` only (open question 12).
- **Overview, channel table: EEP traffic between a holder and an issuer uses the obligation methods.** EEP versions made inside an agreement travel as `eep` cards in that agreement's conversation. Everything else uses the obligation methods.
- **Overview, VX-13: "a participant with no published offering cannot issue".** "Published" means an active offering in the issuer's own catalog (open question 9).
- **Overview, "after expiry the issuer may delete its records".** No node deletes EEP records in M08E. Pruning is a backlog item.
- **Agreements, "Who reserves": the giver owns its reservation; a receiver-owned hold is not in v1.** For `eep-return` the receiver (the issuer) owns the claim. The kind fixes it, so no `reserved_by` field is added.
- **Agreements, the writer's decision, step 3, and AG-15: reserve each resource this node gives.** Also claim each `eep-return` this node receives.
- **Agreements, `Answers`: `enquiry` or `want`.** Adds `{ kind: "demand", record_id }`.
- **Agreements, open point: must an EEP's currency equal the agreement's currency?** Yes, and its face value equals its declared value (open question 4).
- **Agreements, the card table has ten types.** It grows to eleven, with `eep`.

Added while building H1 part 1:
- **The wallet state word `passing`.** `eep.list` and `eep.get` answer `state: "passing"` for the latest version of an issued EEP while an open transfer round holds it and its status is not `closed`. The Hub shows the word in each language (`eep-state-passing`). It comes before `claimed`, `expired` and `live` in the wallet view.
- **`refusalwait:` rows.** A request for a refused version that arrives before the drive signs stores a `refusalwait:<eep_id>:<version>:<request>` row until the signed `refsig:` exists, then the drive sends it to that request's addresses. The row is deleted by that send or by the transfer keep rule.
- **Partial transfer rows.** `sign_partial` builds its own rows in `reissue/partial.rs` helpers instead of calling `build_split_rows`; the row contents and the one-`create` rule match D-H1-12.
- **Double-spend with a missing winner.** When the winning endorsement is gone after a restore, the fallback is `eep-claimed` with the next version, as the answer table notes. `check_refusal` refuses an empty endorsement envelope.
- **New row cleanup.** `obligation.drive` deletes transfer `answer:`, `done:`, `refusal:`, `refsig:`, `refusalwait:`, `late:` and `anssend:` rows 30 days after the later of the version expiry and the endorsement's end (or their creation time when no version row exists), with its normal per-run bound.
- **Tests deferred from H1 part 1.** The service tests for 20 losers and one refusal, 64 live EEPs of B still reissued, exact fields of every outbound call, statement positions at period ends, and the real-queue case where B refuses the first answer and asks again are in [deferred-backlog.md](../../deferred-backlog.md).

Added in review round 1:

- **Overview, notes for the module documents and open question "A refused EEP in a bundle":** endorsement, refusal, swap and the bundle question belong to this document. Moved to M08H's H0 by the owner's scope split. This document leaves the hooks ([Left for M08H](#left-for-m08h)).
- **Overview, "Split": "The issuer signs every split".** The node splits with no person action inside fixed limits, and declines above them with `split-limit` (open question 16, decided 2026-11-26).
- **Overview, selective disclosure: deal amounts are hidden by default.** EEP records carry no hidden fields: a version shows its face value to whoever receives it, and names its agreement in `cause`. The agreement's own fields stay hidden.
- **Overview, "countersigned or acknowledged before `effective_from`".** The countersigns are listed for every record ([Countersigns for every record](#countersigns-for-every-record)), and a third party may count an acknowledgement at full strength only with a third-party time (open question 17, decided 2026-11-26).
- **Overview, "Restore": "the version was signed after the backup time".** The backup time is the time the export started, written in `obligation`'s own signed section, not the manifest's signing time.
- **Overview, channel table: "the obligation service" methods.** They are `proxy.enqueue` calls, and need a new deposit status read ([The send path](#the-send-path)).
- **Agreements, the `eep` field reserved for M08E.** `eep-issue` names a life (`expires_in_secs`), not a date.

Added in review round 2:

- **Service mailbox change, `D-C6-6`: the delivery caller context carries the sender's master and no other data.** A new `invocation.delivery()` function also gives the mailbox and the stored time of the message, so that the issuer can tell when a demand reached its mailbox. `caller()` is unchanged.
- **Agreements, VX-12: "which party failed which commitment", read through the commitment's giver.** A `failed` `eep-return` with reason `eep-claimed` is the receiver's failure: a failure is attributed to the signer of its `commitment-failure`.
Added in review round 5:

- **Overview, VX-45 and the event log list ("EEP … declined"): every EEP event is logged.** A coded decline, and the demand it answers, make no log entry, so the log stays bounded. A person's decline is logged. Coded declines are capped and repeat, and the holder holds each signed one.
- **Overview, "after expiry the issuer may delete its records", and this document's "no node deletes EEP records".** EEP versions and fence rows are still never deleted. Counter rows, `out:`/`sent:` pairs, issuer-side demand rows and coded decline rows are deleted by `obligation.drive` (see [Rows that grow, and their cleanup](#rows-that-grow-and-their-cleanup)).

Added in review round 3:

- **Agreements, "Deal and agreement": `expired` is an end, and release happens when the deal ends `expired`.** For a claim taken as the counterparty, `expired` releases only 30 days after the quote's expiry, because a late countersigned half can still form the agreement.

- **Overview, the channel table: a demand or a split request carries the demand.** It also carries the latest issuer-signed version the holder holds, so that a restored issuer can catch up.
- **Agreements, `commitment-failure`: signed by the giver, only for a commitment whose extension has a reserve hook.** For `eep-return` it is signed by the receiver, which owns the claim, with reason `eep-claimed`. `eep-return` gains the `failed` end.
- **Agreements, reservations expire (EX-20) and a late confirm fails with `reservation-lost`.** An EEP claim has no short expiry. An unconfirmed claim is released by `transaction` at a certain end of the deal (for `expired`, only 30 days after the quote's expiry), or by the drive at that same time, and a late `claim-confirm` takes a freed version back when it can, else `eep-claimed`.
- **Agreements, the track window.** `eep-return` ends at the latest track end of the issuer's other commitments plus a 7-day resolution window, and its `tick` moves it only when no version is held.
- **Agreements, the writer as the only source of final states.** The issuer's node, as a last resort, resolves its own claim at the `eep-return`'s track end (which holds `RESOLUTION_WINDOW_SECS`) plus `ISSUER_TICK_GRACE_SECS`, from its own view.
- **Agreements, cancellation: "only the quote author, and only while no commitment has moved".** Also refused when the counterparty receives an `eep-return` and gives no commitment other than `eep-return` commitments (open question 18, decided 2026-11-26; narrowed in round 2).
- **Agreements, the reason-code table.** Adds `eep-unknown`, `version-unknown`, `version-superseded`, `not-holder`, `eep-closed`, `eep-expired`, `eep-claimed`, `eep-terms-mismatch`, `eep-not-held`, `demand-late`, `demand-open`, `split-limit`, `cause-not-supported`, `eep-return-to-counterparty`, `no-active-offering` and `currency-not-offered`. `offering-withdrawn` is already an agreements code (a `deal-decline` of an as-listed enquiry); this document also uses it as an `eep-decline` code for a demand, and the table names both uses.
- **Agreements, AG-24 and AG-25 as one row each.** Split into OB-12, OB-13, OB-37 and OB-38, so each rule can fail on its own.
- **Agreements, `admit`: `directory` is the only Roym service with a wire table.** `catalog` has had one since M08D. `obligation` is the third, and the first whose every entry is `VerifiedOnly`.

Added by the owner's decisions, 2026-11-26:

- **Overview, VX-15: "also when the issuer is offline and the demand waits in its mailbox".** Holds only for an issuer whose record names a mailbox (open question 13, reversed). For an issuer with no mailbox, the demand waits in the holder's own outbox until `answer_by_secs`, and arrives only when both nodes are online at the same time. A holder may then get no answer and no evidence that a third party can check. OB-17 covers the first case and OB-68 the second ([An issuer or holder with no mailbox](#an-issuer-or-holder-with-no-mailbox)).
- **Overview, VX-49 and "No answer": the mailbox's signed `stored` receipt is the holder's evidence.** Only when the issuer has a mailbox. Without one, every "no answer" level has strength "none" for a third party, and "could not reach the issuer" is not counted against the issuer.
- **Overview, "countersigned or acknowledged before `effective_from`", with open question 17 decided.** For an issuer with no mailbox, a third party never counts an acknowledgement at full strength.
- **Service mailbox change, the proxy outbox: a call to a receiver with no mailbox ends after the attempt budget (about 10 hours).** A new "retry until" `enqueue` option keeps retrying until a given time, at most the 30-day row age. `obligation` sets it on every call.

Added in review round 6:

- **Service mailbox change, `D-C6-5`: `mailbox_methods` is allowed only with a mailbox.** The manifest compiler and the supervisor's plan check accept the list with no mailbox, where it has no effect, and `roymctl app deploy` warns. `roymctl svc deploy` keeps its refusal of `--mailbox-method` without `--mailbox`.

Added by the owner's decision, 2026-12-10:

- **Overview, the EEP rules and Rejected options: "There is no non-transferable flag".** Reversed by the owner (open question 23). Every EEP version has `transferable`, chosen by the issuer in the `eep-issue` commitment, `true` by default in the Hub. It may change only from `false` to `true`, on the holder's request (M08H). With `true`, the issuer may refuse a transfer only for the reasons of VX-27.

Different from the plan (E0):

- **OQ 22's problem text names no old code name.** The plan's text for OQ 22 quotes the old demand field. E0 says the old rule "read a field that no commitment carries" instead, so the plan's check that no renamed code name remains in this document (section 7.1 of the plan) holds. The old name stays in the plan and its review.
- **The `hpke` facts row keeps its first sentence.** The plan's replacement text drops the HPKE cipher suite. E0 keeps it, because it is true and is named nowhere else in this document, and changes only the version and adds the `danger` note.

Different from the plan (E0), code review round 1:

- **Step 4 of "The demand" says how the quote answers the demand.** It is one `fulfilment` at the demanded amount, with the hidden `terms.intent_id` set to the demand's `intent_id`. Without it, a real Hub quote would leave `terms.intent_id` unset and the list price check would never run.
- **A demand that fails verification gets an error in the direct reply only.** No signed record and no stored demand row, as for `eep-unknown`. A signed decline would let any verified caller make the issuer sign, store and send to an address the caller picks.
- **The offering envelope's bound is more than its payload.** It is a payload of at most 64 KiB plus its signature and delegation certificate, so a holder's demand rows grow by a little over 64 KiB for every demand, not by exactly 64 KiB.

Different from the plan (E0), close-out:

- **The front matter records the close-out lists now, while the document stays `draft`.** The plan leaves `living-docs-touched` and `demo` empty until the document is `done`, because the checker reads them only then. E0 writes `- none: <reason>` in both, so a reader sees why E0 changed no living doc and added no demo story. Each later slice replaces the `none` entries with what it changed. The document still becomes `done` in E5.

Different from the design (E1):

- **The entry is a 4-item JSON array, not an object.** `["<key>", revoked_at_secs, effective_from_secs, "retired"|"compromised"]`, in that order. The Rust type keeps named fields. The array form fits 7 entries; the object form fits 5.
- **The measured entry limit is 7, not 8.** The longest form (a `compromised` entry with 10-digit times and a 64-character hex key) fits 7 entries in the signed pkarr packet, with or without a `revoke_list_registry` link. `MAX_REVOKED_KEYS` is 7. `sign` also maps pkarr's packet-too-large error to the same `Full` error, so a shorter key form that lets the count pass still gets a clear message when the packet is too large.
- **Three more live-key readers.** The router handshake, the mailbox poll and the mailbox pull read `revoked_keys` too. All three keep "refused at once", and the table above names them.
- **The anchor read is `syneroym:signing/revocations`.** A separate interface in the existing `signing` package, imported only by a world that reads anchors.
- **An anchor of any age gives its listed entries.** "Not listed" counts as known only for an anchor at most 24 hours old; an older anchor gives `unknown` for a key it does not list. The live-key readers keep the 24-hour rule.
- **A repeat revoke is a no-op when it asks for `retired` with no explicit time.** It succeeds whatever the stored entry, so a repeated `revoke-instance` still reaches its local exclusion. A `retired` to `compromised` entry or an earlier explicit time replaces the old entry; a weaker one is refused.
- **The revocation status reflects the signing key alone.** The issuer-DID and record-id lists still refuse, but their `Unknown` no longer makes the status `Unknown`.
- **A reader takes `min(effective_from_secs, revoked_at_secs)`.** A bad entry from another tool never makes a revocation start later than it was written. A republish repairs such an entry to the smaller time, so it can always refresh.
- **A countersign must verify with status `Good`.** An unreadable anchor for the countersigner makes the countersign not count.
- **The single registry client is built in `setup_router`, not beside the record signer.** `NodeRecordSigner` is created in `build_route_handler_deps`, so the anchor reader is set on `shared.record_signer()` after the one client is built. The publisher and the reader still share one client and one pkarr socket.
- **The native parity harness needed a record-signer getter.** `NativeHostFactory::record_signer()` returns the signer so the parity test can set the same reader on both builds. No production path calls it.

Different from the design (E2a):

- **The proof on `Receipt::Stored` is optional on the wire.** A mailbox that does not sign is read as before, and a sender that reads a missing or bad signature treats the receipt as not delivered. The design wrote the proof as a required field.
- **The generic `DepositProof` in `mailbox_format` has no `binding` field.** The caller verifies the receiver record (step 1 of the check) and passes the facts it names. Steps 1 (record and binding), 5 (the JSON method and R's place) and 6 are built with the records in E4b. OB-55 and the record parts of OB-6 are E4b's.
- **The plaintext and the seal seed are base64url without padding.** A proof with an unknown field, or a `proof_version` other than 1, is refused.
- **The check refuses a stored time more than the clock allowance ahead of the verifier's clock, and a stored time outside the receiver record's validity.** It uses the record's signed time minus the clock allowance.
- **The proof checks the signing key of a final receipt against the receiver master's anchor.** A `delivered` receipt whose key was retired only after the receipt time still counts. The design asked only for `verify_signed`. `CheckedFinal` carries the key status, so E4b can show "revocation not checked".
- **The statement signs the sender.** OB-5's row now names the sender and says `verify_stored` refuses another sender.
- **The `Countersign` constructor for a checked deposit proof belongs to E4b.** It must live in `signed_record`, because the fields are private. Every Roym guest links `signed_record`, so E4b reports the component sizes.

Different from the design (E2b):

- **The queue options and the status read are a new interface, `syneroym:proxy/queued`.** It has `enqueue-tracked` and `queued-status`; the status record is `call-status`, because WIT does not allow a record and a function with the same name. Plain `enqueue` does not change, and only a tracked call has a status row.
- **The router seals from a seed for every deposit of a tracked call, with or without "deposit first".** The design named only "deposit first". A proof is kept only when the mailbox's `stored` receipt verifies; otherwise the deposit counts as today, no proof is kept, and `substrate.proxy.mailbox.stored_unverified` grows.
- **After a failed deposit, "deposit first" makes the short direct attempt in the same pass.** Delivery matters more than evidence.
- **"Deposit first" applies to the call's first deposit only.** A row that comes back after a receipt it cannot trust is direct first. So a service error ends the call `rejected` through the direct answer, and a mailbox that keeps rejecting cannot take a deposit every minute for 30 days.
- **At most 16 proofs are kept for one call.** Later deposits still happen and only a counter grows, `substrate.proxy.mailbox.proof_not_kept`. The status table is also capped per service at 20,000 rows; both row-creating paths delete the oldest ended row to make room.
- **A terminal error answer ends the call `rejected { call_failed, unsigned }`.** The status does not keep the receiver's own error code. Every other terminal end is `given-up`.
- **"Retry until" bounds only new attempts.** A parked row waits for its receipt until its own deadline, because the stored evidence outlives the time. After the time, no new attempt starts and the call ends `given-up`. A time already passed ends the call on its first check, before any attempt.
- **`receiver_mailbox` is `unknown` for a receiver on the same node.** No record was read, so nothing was learned.
- **`resolve_peer` returns a valid record that names no mailbox even when its substrate lookup fails.** That case reads `no-mailbox`, not a failed lookup.
- **The stored time reaches the host as `CallerContext.delivery`.** Only the puller sets it; a call a guest forwards to a sibling is local and has none.
- **A tracked call that the `enqueue` probe delivers records `delivered` with `receiver_mailbox = unknown`.** An `Ok` answer or a `Disposition::Delivered` writes the row; a `Terminal` probe answer leaves no row; a `Retry` or a timed-out probe starts the row as `pending`. The probe reads no record, so nothing was learned about the mailbox.
- **`receiver_mailbox` keeps the last value that is not `unknown`.** The design first said "what the last attempt learned". A failed lookup learns nothing, so it never erases an earlier mailbox DID or `none`; `unknown` means that no attempt has learned anything yet.
- **Every outbox settle runs in one transaction.** The plan kept the plain `Queue` calls for an untracked row. The implementation uses the transaction-scoped queue for every settle, so a status change and its queue change always commit together; the status statement is a no-op for a key with no row. The counters grow after the commit, not before it.
- **`record_direct` on an ended row keeps the stored `receiver_mailbox` value.** The plan wrote `receiver_mailbox = NULL`; keeping the last known value fits the rule that `unknown` never erases a fact. A new row still starts with no value.
- **A tracked call's proof keeps the receipt of a `rejected` answer even when it is unsigned.** `judge` still reads it as a retry; the proof carries it because the design calls it final.

Different from the plan (E2b), tests:

- **The substrate end-to-end test drives a guest, not native code.** The harness has no in-process `ServiceProxy` handle, so the plan's "guest-free native drive" has no caller. `crates/substrate/tests/mailbox_tracked_e2e.rs` deploys the dual-build fixture on the sender and calls its `tracked-enqueue` and `tracked-status` ops. It covers the deposited proof, the delivered receipt and the two-node path, and it reads the receiver's `delivery()` and compares its stored time and mailbox with the proof.
- **The "same-node receiver keeps the probe" rule is tested on its decision.** `ProxyRouter::skip_probe` is a small function, and the router test checks it with and without a local endpoint. Driving the probe itself needs a dispatchable local service the sender harness does not build.
- **The "retry until" deferral is exercised with a receiver whose deposit fails.** The peer-record store keeps only records that name a mailbox, so a reachable receiver with no mailbox cannot be simulated; every retryable error takes the same defer path.
- **The "expired receipt" retry is exercised with a receipt `judge` refuses.** The test mailbox cannot be made to expire a deposit within the test, and a refused receipt takes the same retry-then-direct path.

Different from the design (E3a):

- **E3 is two slices.** E3a builds the service, its record, issue, receive, the wire table, the drive, the views and the backup; E3b builds issue inside a deal, the `eep` card and the Hub. Each is one coherent review, and E3b's Hindi strings need a PR of their own.
- **The obligation address comes from `invocation.service-id`.** The host owns the fact, so no stored setting can be wrong or forgotten. Every version repeats the value the node reports.
- **The slot hash uses the `hmac` crate**, added to the `roym_*` allowlist of `check_roym_deps`. Only `obligation` uses it.
- **E3a adds two record types**, `eep` and `eep-acknowledgement`. `eep-demand`, `eep-decline`, `eep-split-request` and `eep-holdings-request` come with the wire handlers in E4b, together with the checks that sign and verify them.
- **The life rule allows the issuer's clock 60 seconds.** `expires_at_secs` minus the version's `issued_at_secs` is at most 60 seconds shorter than `expires_in_secs`, never longer. The issuer writes the expiry from its own clock, and the host stamps the signing time from another. When the first stamp is outside the window, the issuer signs once more from that stamp; a second miss answers `issue-clock-gap` and stores nothing. The holder's rule is the same.
- **A wire error is a successful answer on the wire.** `dual_build::handle_invoke` puts the JSON-RPC error inside `Ok(String)`, so a sender's outbox records a refused call as `delivered` and nobody retries it. The drive paces its own sends and looks the named row up before it counts a call as junk; the general fix is a backlog row for E4b, where demands make it matter.
- **A repeated import of the same backup makes no second `restore:` row**, so a re-import cannot widen E4b's catch-up window.
- **The issuer stores received acknowledgements as `ackin:` rows in `eeps`.** The design names no issuer-side row for them.
- **`eep.get` checks the latest version again, and answers `revoked` when that check fails.** It reads the anchors now, as this design asks of `eep.get`, so a later revocation shows up. A failure answers `revocation: revoked` with `revocation_reason`, not an error, so the wallet still shows the EEP and the reason. `eep.list` keeps the status stored when the version was admitted. The Hub shows the reason beside "revocation not checked" (E3b).
- **`can-issue` reads a new local `catalog` method, `intent.offered-currencies`.** One call answers both refusal codes.
- **The junk counter is built in E3a** for `acknowledge` and `deliver`; OB-42's own test for demands stays E4b's.
- **The node salt is two host salts (32 bytes) from `fresh_salts(2)`**, because a guest has no other secure random source.
- **OB-38's "not checked" is always shown on the receiving node in E3**, because no node looks up the issuer's offerings.

Different from the plan (E3a):

- **`check_payload` takes the verified envelope, not only the payload and the issuer.** The rule "the envelope expiry equals `expires_at_secs`" needs the envelope, so the function takes it once instead of splitting the rule across callers.
- **The receiver measures the parsed request's compact re-serialization.** The size limit is defined on the string as sent; the service sees the parsed request, so it measures `serde_json::to_string` of it, which is the same request without any sender whitespace.
- **The `ack:` row carries one extra local field, `final_read`.** It marks that the one extra status read a final call gets has happened, so a finished call is not polled for the life of the row. The design's row fields do not list it.
- **The five wire methods route nowhere.** They are reachable over the wire, never from the Hub, so the method contract treats them as unrouted. The contract gate also allows the one-line test of whether a method is in `WIRE_REACHABLE`, because the service needs it to decide whether to count a call in the caller's slot.
- **The dual-build parity compares payloads, not envelope bytes.** Each build signs with its own service key, so the envelope text differs while the signed payload must not.
- **No method-shape fixtures were added for `obligation`.** Its response shapes are covered by the service tests and the parity scenarios; the shape files exist for the services whose wire types compile into the Hub contract.

Different from the design (E3b):

- **The `eep` commitment field carries the terms alone; the commitment's `kind` picks the shape.** The Hub writes `{ face_value_minor, expires_in_secs, transferable }` and the reader chooses `EepIssueTerms` or `EepReturnTerms` from the commitment's own `kind`, so no second tag can disagree with it.
- **The issuer's node issues from one idempotent pass after formation, not from inside the decision, and the pass runs only through `transaction.sync`.** The drive syncs its conversations and each sync runs the pass; there is no second walk over every agreement. The step's future is boxed where sync and the two signing paths await it, so the parity stack stays small.
- **A version that does not match its commitment writes the `refused` ledger value too.** A `receive` refusal is not the only way the pass stops for good: a version that is valid but names other terms would otherwise be read again on every pass, so the pass records `refused` and the card stays as evidence.
- **The issue pass runs in `transaction.sync` and, in `transaction.drive`, through the sync it already performs for each conversation.** Its future holds a whole issue step, so `drive` boxes it (it overflowed a test thread's stack when inline). A conversation without an `eep-issue` this node settles costs one in-memory check.
- **`agreement.close` skips an EEP commitment with reason `eep-version`.** The close path signs settlement records, and an EEP commitment settles only on its version.
- **`transaction` keeps the envelope of every `eep` card it files in its own `eep_history` collection, exported as its own bundle section.** The import verifies the card from that copy with `record::verify_json` and `eep::check_payload`, so a restored card is verified and the issuer's pass takes it instead of signing again. The plan asked for a history row; this is that row's collection.
- **The filing arm acts on `obligation.receive`'s answer.** A refusal keeps the card as evidence and writes `refused` on a writer; a transport fault returns an error before the card is stored, so the next sync files it again. A send that fails leaves no ledger row and no move, so the next pass sends the same version again.
- **The event log takes the first snapshot's signing time as the settled time of an EEP commitment**, as it already does for a failed commitment. The version record is the settling record, and its own signing time is not readable from `transaction` without a sibling call.
- **The no-mailbox warning does not appear on the demo's online nodes.** An acknowledgement is a tracked call with "deposit first". The issuer's record names no mailbox, so there is no deposit; the call's first probe delivers it directly, and a probe that delivers learns nothing about the receiver's mailbox. So `mailbox_of:<issuer>` is never written, and the wallet shows no warning. The warning does appear after a status read that resolved the issuer's record and found no mailbox, for example when the issuer was offline at the first attempt or a later retry reads the peer. OB-69's wallet part is built and tested with a fake status read; demo story 80 shows the wallet without the warning. A backlog row asks the probe to record the mailbox it resolved even when it delivers.

Different from the design (E4a):

- **The claim key rows are probed, not pointed to.** A reader reads `key:<agreement>:<commitment_id>:<generation>` from generation 1 upward until a generation is missing, as [Single writer and uniqueness](#single-writer-and-uniqueness) already says. There is no separate pointer row that names the newest generation.
- **`obligation.receive` checks the chain for a version above 1.** Same rule as `deliver`: a version above 1 needs the held prior row and a passing `check_chain_step`; otherwise it answers `eep-terms-mismatch` and stores nothing.
- **A `ver:<id>:<v+1>` with another cause answers `version-superseded`.** The `transaction` pass records no conflict entry for it; recorded in `eep_log` since E4c as an `eep-conflict` entry.
- **Claim rows are not checked at import.** They are in the `eeps` section, which E3a imports row by row without checks, as every `eeps` row is today. A check is a backlog row.
- **A re-claim after an expiry is refused.** After a restore, a claim row comes back with the `obligation` bundle, but a new round for an expired version answers `eep-expired`.
- **A closing version uses the reinstatement expiry rule too.** Both outcomes set `expires_at_secs = max(original, now + 30 days)`, because `RecordDraft::validate` refuses an expiry in the past. The design gives the rule for a reinstatement only.
- **`obligation.held-check` takes `{ eep_id, version, eep_record, issuer_did }`.** It answers `{ held: true }`, or refuses with `eep-not-held` or `eep-terms-mismatch`. `claim`, `claim-confirm`, `claim-release` and `resolve-return` use `ClaimInput`, `ClaimOutput`, `ClaimReleaseInput`, `ResolveReturnInput` and `ResolveReturnOutput`.
- **The issuer's wallet gets no `claimed` word.** The conversation already shows the open deal, and E4c reads the same claim rows for the stated total. A backlog row names it.
- **The Hub starts a redemption from the quote form.** Its "EEP back" line lists the live EEPs for the chosen giver, both directions, and the change suggestion adds an `eep-issue` line when the goods cost less than the face value. A "Redeem" button on a held EEP is a backlog row for E4b.
- **A transaction-visible size difference.** The pass that resolves a return runs after the issue pass and is boxed, as the issue pass is, so the parity stack stays small.
- **An `ended-unconfirmed` issuer writes `ended` on any refusal.** The plan names `claim-not-held` as the case that writes `ended`. A `version-superseded` refusal means a later version already exists, so the pass also stops with `ended` there rather than retrying on every sync.
- **A plain holder has no pass that retries a faulted `receive`.** The resolve pass targets the issuer and the holder-writer, as the plan says. A `receive` fault on a holder that is not the writer leaves the card as evidence and a later sync files it again only if the card is new. A backlog row names it.
- **`obligation` keeps an `open_claims` index collection outside `eeps`.** `obligation.claim` writes an entry per unconfirmed claim round before creating the `eeps` fence; `claim-confirm`, `claim-release` and `obligation.drive` delete it (reading expiry from `ClaimRow`, and dropping orphan index entries only when overdue), and `obligation.import` rebuilds it from `eeps`. This avoids scanning all of `eeps` on every drive run while keeping all fence writes atomic in `eeps`.

Different from the plan (E4b), part 1:

- **The holder signs a decline's acknowledgement in `obligation.drive`, not in `obligation.deliver`.** `deliver` runs under the sender's session, and a record signer refuses a delegation certificate whose master differs from the calling session's subject. `deliver` stores a `pendingack:` row in `held`; the drive signs the `eep-acknowledgement`, queues it through the `outbox`, and deletes the pending row. A repeat `deliver` is still a no-op, because the pending row's key is the decline record id.
- **`eep::evidence::check_record` takes the record's envelope text as well as the verified record.** The record-level check compares the sealed call's string byte for byte with the record that arrived, and `VerifiedRecord` does not keep its own text.
- **`demand.get` answers the current revocation of the demand and of a saved decline.** The output adds `revocation` and `revocation_reason`; the decline's reason comes from the same verification that builds `Countersign::from_verified`. The plan named only `answer.revocation`.
- **`records::verify_with_revocations` reads stored acknowledgements only after a `compromised` refusal.** A version, decline or acknowledgement whose signer key was revoked as compromised is verified again with the holder's `ack:` row or the issuer's `ackin:` rows, and each acknowledgement must itself verify with a `good` key. This is the OB-28 and OB-49 rule in one place.
- **The demand parity covers the whole path.** `dual_build_parity/demand.rs` sends and reads a demand, runs the issuer's `obligation.demand`, and charges a coded `offering-withdrawn` decline in both builds; `dual_build_parity/obligation.rs` also compares the `-32603` refusal and its inner `eep-invalid` for a junk demand.

Different from the plan (E4b), part 1, close:

- **`evidence.verify` is routed.** The first S9 commit left it off `ROUTES`, so the Hub's proof check could not reach it. It now has the same owner route as the other demand reads.
- **The deposit proof check names the obligation interface, not the service name.** The sealed call carries `syneroym-roym:obligation/api@0.1.0`; the host check compares that exact string.
- **The quote form offers the `eep` line on every added commitment row.** A quote author can issue a promise even when the offering it answers does not accept EEPs. Story 81 needs this to give Bob Alice's promise.
- **A prefilled `eep-return` row selects its kind when the wallet's promises load.** Before the fix the kind stayed on `service` because the option did not exist when the row was built.
- **The redeem button reads "Redeem with this issuer's promise".** An offering payload carries no display name, so the Hub cannot name the issuer without another record read.
- **The demand screens are new files.** `screens/wallet/demands.ts` holds the two lists and the answer and decline actions; `shop/demand_form.ts` holds the redeem form. `screens/wallet.ts` stays under its size limit.
- **The demand steps are story 81, not more of story 80.** Story 80 would pass the 300-line split the plan allows. Story 81 publishes a second deal that gives Bob Alice's promise, then shows the demand, the issuer's answer and the quote's price line.
- **`transaction.thread` copies the saved `price_check` into a quote card's data.** The card is drawn from its own data, so the price line needs the quote row's value there and not only in `quote.get`.
- **The mailbox harness gives `obligation` an empty child-token map.** No test uses a mailbox passport; the key alone registers the queue.
- **A quote card refused while storing counts as filed again.** The demand refactor moved quote filing through `finish_quote_filing`, which returned `filed: false` after `refuse_card` had already stored the card. The sync counters now match the stored card, as they did before.
- **A `demand.answered` refusal after a quote is stored leaves the quote filed.** The plan says a refusal refuses the card. The quote is now stored before `demand.answered` runs; the card row follows in `finish_quote_filing`. A refusal cannot unstore the quote, so the demand stays open and the stored quote is its own evidence. A transport fault still defers the card, and the next sync runs the answer again.
- **`obligation` has a new owner-accepted ceiling.** Part 1 grew the component by about 587,000 bytes, from 1,032,714 to 1,619,659 (+56.8%), not the planned +70 to +110 KB. The old +15% limit was 154,907 bytes. The owner accepted a ceiling of 1,652,342 bytes (+60%) on 2026-12-13. With symbols, the growth is real code: the dispatch future grew by 36 KB, `drive` by 19 KB, and about 300 KB are new `serde_json` deserialization and sorting monomorphizations from the new record rows and request types. Boxing each dispatch future was tried; it made the component 1,575 bytes larger, so it was not kept. The part 2 block below records the part 2 ceiling. The size is recorded in [status.md](../../milestones/M08E-eeps/status.md).
- **The mailbox test uses four nodes.** The holder, the mailbox, the issuer and a verifier all run: the plan's "three nodes and a fourth identity" needs the verifier to run `evidence.verify` inside an obligation service. A resume builds a fresh node builder, so the issuer never reuses a port the stopped node held.

Different from the plan (E4b), part 2:

- **A split is signed in `obligation.drive`, not in `obligation.split`.** A wire call reaches the service under the caller's session, and the record signer refuses a delegation certificate whose master is not that session's subject. So `obligation.split` verifies and admits the request, takes the claim round and `req:` fence in one `create`, and writes a `pendsplit:` row in `eeps` with an index in `outbox`. The pending row is in `eeps` so a bundle carries the request; `obligation.import` rebuilds the index. The drive signs the closing version and every part and writes `confirmed:`, the `ver:` rows, the send rows and the `out:` rows in one `create`.
- **A coded decline is signed in the drive too.** `obligation.demand`, `.split` and `.holdings` write a `penddecl:` row in `eeps` with an index in `outbox`; the drive signs the `eep-decline` and queues it through the `out:` row. The pending row is in `eeps` for the same reason as a split. The direct answer stays `{}`, and the day cap is still an error only.
- **A wire refusal that a retry can fix answers `-32089`.** `retry-later` and `rate-limited` answer `CALL_RETRY_LATER_RPC_CODE` (`-32089`). The router's call fence releases the key instead of recording the error, `disposition_of` reads it as `Retry`, the outbox sends the call again, and a mailbox pull leaves the message unacknowledged so the next pull runs it. `roym_core` keeps a copy of the constant, and a parity test compares the two copies.
- **Catch-up rule 4 answers `retry-later` and keeps nothing.** The design says the node keeps the request and runs the check again on the next `obligation.drive`. A stored request would be a row a stranger can make, so the wire call answers `retry-later` and stores no row; the sender's own retry runs catch-up again.
- **The holder's wallet offers only issuers it still holds a promise from.** The plan also offered the issuers of `mailbox_of:` rows. That row keeps the mailbox fact and no obligation address, so an issuer known only from a mailbox fact cannot be asked. A holder that keeps any version from an issuer can ask it.
- **`eep.list` items carry `issuer_address`.** A holdings request names the issuer's obligation address, and no other view field carried it.
- **A split clash with another completed round leaves the request unanswered.** The plan declines `eep-claimed` or `version-superseded`. The clash needs another request to complete the same round between the claim and the drive, and the losing request is then not open in any other way. [deferred-backlog.md](../../deferred-backlog.md) has a row.
- **The drive writes a split in two steps.** The plan asked for one `create` of the claim round, versions, `req:`, send rows and `out:` rows. A crash between the claim and the drive leaves a claim round with no split; the drive finishes it on the next run, and a later request takes the next round.
- **No demo story covers part 2.** The split and holdings buttons are Hub unit tests. A demo story shows one working path, and a split needs a drive pass and a delivery round that story 81 does not show.
- **Sizes, part 2.** `obligation` grew from 1,619,659 to 1,817,034 bytes (+197,375, +12.2%), inside the +15% per-slice limit (242,948 bytes) and under the owner-accepted part 2 ceiling of 1,817,034 bytes; `transaction` +290 bytes and `web` +88. The measured cause is the dispatch future (172,688 bytes), `drive` (61,255), `backup::import` (18,437), `receive_split` (14,436), `demand::send` (13,508) and `evidence::check_record` (10,666), plus their `serde_json` paths. The Hub main script grew by 207 bytes gzip, the Hindi catalog by 258, and the wallet chunk by 842. The sizes are in [status.md](../../milestones/M08E-eeps/status.md).

Different from the design (E4c):

- **`eep_log` derives on read and backup, plus before rule-3 delete.** `recorded_at_secs` is the derive time. `obligation.drive` calls bounded `derive_demand_entries` only for the due demand rows it is about to delete (up to the cleanup cap), and `obligation.export` calls `derive_all` before exporting. Because rule 3 deletes ended demand rows after 30 days while their entries stay, `eep_log` is bounded by demands ever received plus EEP, version and fork events rather than live rows.
- **`out:`/`sent:` cleanup waits for a final and read send and uses `gc:` on the issuer.** Holder cleanup skips any idempotency key referenced by an open `ack:`, `demand:`, `split:` or `holdings:` row in `held`. Issuer cleanup writes `gc:<key>` in `outbox` from all four `poll:` delete branches when `sent:` exists (and on `backup::rebuild_outbox` for finished or orphan `sent:` keys), then deletes `out:`, `sent:` and `gc:` last after 1 day.
- **Statement `events` excludes `eep-received` and demand events, and uses signed times.** Agreement-settled `eep-issued` and `eep-returned` already have commitment rows; only `eep-reinstated`, `eep-split`, `eep-split-part`, `eep-expired`, `eep-caught-up`, `eep-forked` and `eep-conflict` appear in `statement.export`. An `eep-return` settlement row and an `eep-reinstated` event carry different signed timestamps, so they can fall in different periods while the start/end position lists match.
- **Rule 3 covers unanswered demands and rule 4 uses `max(answer_by_secs, issued_at_secs)`.** Issuer `received` demand rows go 30 days after `answer_by_secs`. Coded declines and their `declrec:` rows go 30 days after `max(answer_by_secs, decline envelope issued_at_secs)` (replaying a deleted late demand uses one signature within the daily cap). `DeclineRow` gains `kind: "decline"` (`#[serde(default)]`).
- **Rule 5 cleans `holdreq:` and `holdingsend:` after 30 days.** `HoldingsReqRow` gains `kind: "holdreq"` (`#[serde(default)]`); once `created_at_secs + 30 days <= now` and every chunk's send is final and read, `drive` deletes `holdingsend:` chunks and then `holdreq:`. `reqsend:` stays bounded with the EEP.
- **`eep-conflict` and `claimed` are added.** `resolve-return` logs a single `eep-conflict` entry on `version-superseded`. `eep.list` and `eep.get` return `state: "claimed"` when the latest live issued version (even past expiry before release) has an open claim round; the Hub shows "In a redemption".
- **Fork log entry ids include `other_record_id`.** A version can have multiple fork rows, so fork entries use `<eep_id>:<version>:eep-forked:<other_record_id>`. A rule-5 fork row whose other record has a different version number adds no position when `version != existing_version`.
- **`demand-quoted` uses the demand's `answered_at_secs`, and holder `eep-expired` does not know open rounds.** `transaction` owns quote records, so `demand-quoted` uses the time `obligation` marked the demand quoted. Holder `eep-expired` derives from its latest live held version passing expiry.
- **`eep_log` is a backup section (`SECTION_EEP_LOG = "eep_log"`).** Backup carries derived log entries (which survive rule-3 demand pruning). Old bundles without `eep_log` import cleanly and rebuild on the next read.
- **Limits net out `returning` EEPs and exclude holder forks.** `limit.set` with `max_minor: null` removes a limit; `limit.check` accepts `returning: [{ eep_id, version }]` and subtracts matching live held versions in the same currency from that issuer, counting only the latest held version per EEP (not a second fork version).
- **`statement.export` never stays `not-available` in Roym, and existing `drive` `eeps`-query test checks unfiltered scans.** `transaction` depends on `obligation` and calls `obligation.statement-part` (returning `unavailable` with the error text on failure). `drive` cleanup uses indexed `kind` filters on `eeps`, so `drive_frees_unconfirmed_claims_after_quote_expiry_plus_thirty_days` now asserts zero unfiltered `eeps` queries.
- **`obligation` stop-and-continue at S3 and owner-accepted ceiling (2,115,018 bytes):** at S3 `obligation` crossed the +150 KB stop point (1,980,623 bytes, +163,589 over E4b2's 1,817,034 base) and the owner instructed to continue. After S4 (`statement-part`), S6 (`cleanup`), and the E4c code review fixes (`cleanup_errors` counter, independent cleanup rules, and required `max_minor` key check), `obligation` reached 2,115,018 bytes (+297,984 / +16.4%, 25,429 bytes over the +15% limit of 2,089,589). The dispatch future (200,080 bytes core), `drive` (61,918), `cleanup`, `eeplog`, `limits`, `statement-part`, and their `serde_json` paths are the measured cause. On 2026-12-14 the owner accepted the initial 2,114,849-byte ceiling, and on 2026-12-15 accepted the +169-byte adjustment to 2,115,018 bytes. `transaction` grew +31,795 bytes (`3,299,297`), `directory` +299, `web` +120, and all other components +0; Hub main grew +1,476 bytes gzip, Hindi +260, and wallet +718. All final sizes are in [status.md](../../milestones/M08E-eeps/status.md).

Different from the design (M08G G1a):

- **A demand quote carries the home exchange of the issuing agreement.** An input `home_exchange` for a demand is refused. `demand.get` returns `issued_in` (`agreement`, `commitment_id`): the deal that issued version 1 of the EEP, also for a split part. The holder's node compares the quote with that deal when it holds it.

What M08G decided about this document (close-out, 2027-01-01; the decisions are in the [reputation change](../roym-reputation/change.md)):

- **Open question 3, option C is rejected** (D-RP-7). Option A stays. "Not received" is a field of the evidence record. It changes no deal state and gives no EEP back.
- **Open question 19: neither way was added.** A reader sees the "no answer" levels in words, with no weight. A level that needs a mailbox receipt is not shown from an exchange (RP-33).
- **OB-27:** the standing card now shows the stated total to another person, labelled "stated by the issuer, not checked" (RP-26).
- **The failure rule of the close-out list is built** (RP-32): a failure counts against the signer of its `commitment-failure`.

### Found at the M08E close-out

- **OB-37:** Face value, declared value, life bounds and forbidden fields are tested on the `eep` commitment in `crates/roym_core/src/deal/tests/eep.rs`. A commitment's `eep` field carries no currency, so the rule that an EEP version's currency matches `terms.currency` is checked on the signed version against the commitment (`eep.rs`, `CurrencyMismatch`), tested in `crates/roym_core/src/eep/tests.rs` (`check_issued_version_refuses_each_wrong_fact`) and by the OB-14 tests.
- **OB-45:** `crates/roym_transaction/src/app/eep_return/tests/resolve.rs` (`partial_redemption_issues_the_change_and_closes_the_return`) and Hub `crates/roym_web/ui/src/quote_form/quote_form.test.ts` cover combining a return and a change EEP in one agreement; `roym_eep_issue_e2e.rs` and `roym_eep_return_e2e.rs` test issue and return separately at two-node, with no combined two-node test.
- **OB-49:** Compromised-key countersigns for acknowledgements (`receive/tests.rs`), declines (`demand/tests/issuer.rs`), and deposit proofs (`evidence/tests.rs`) pass at the service level, and `wallet.ts` shows `Revoked:` on EEP versions (`wallet.test.ts`). The Hub demand and decline panel (`crates/roym_web/ui/src/screens/wallet/demands.ts`) does not yet show `"signed with a key revoked as compromised"` on demands or declines; tracked in [deferred-backlog.md](../../deferred-backlog.md).
- **OB-68:** `crates/substrate/tests/roym_eep_demand_e2e.rs` (`a_demand_waits_for_an_offline_issuer_and_arrives_when_it_returns`) covers an offline issuer coming back before `answer_by_secs`. A two-node test where the issuer stays offline for 7 days is not practical in a test run; the never-returns timeout and `"could not reach the issuer"` level are tested at unit and service level (`crates/router/src/proxy/tests/tracked_retry.rs`, `crates/roym_core/src/eep/requests/tests.rs`, `crates/roym_obligation/src/app/demand/tests/send.rs`).

### Added in H0 (design of M08H, 2027-01-01)

These are design decisions of H0. The owner decided every open question on 2027-01-01, as recommended.

- **Overview, VX-27, and agreements, AG-26: three refusal reasons.** Four, with `eep-not-transferable` (open questions 23 and 26).
- **Overview, "Chain length": an EEP can pass several hands while the issuer is offline.** Not in M08H (open question 24).
- **Overview, VX-27: every refusal is signed.** Kept for a valid request. A request that is not valid (wrong signer, unknown EEP, an endorsement that has ended) gets an error only, as OB-42 does for a demand.
- **Overview, "Refused reissue: the double spender if the reason holds".** True for `double-spend` only. `eep-claimed`, `eep-expired` and `eep-not-transferable` count against nobody when they hold (open question 26).
- **Overview, "only a two-party swap is atomic".** The two reissues are never atomic, in any option of open question 32.
- **Overview, "across currencies, the two parties agree a rate".** A swap between two currencies needs two agreements, because an agreement has one currency.
- **Agreements, the `eep-transfer` table.** One more end: `ended-unconfirmed`, with the reason `not-endorsed` or `no-answer-seen` (open question 27).
- **Agreements, `after` is only a hint.** It gets two effects: a transfer waits for the commitments it names, and a commitment is cancelled when all the transfers that it names ended and none was reissued (open question 25).
- **Agreements, cancel.** Refused with `eep-transfer-started` when the other party may have endorsed.
- **This document, rejected option "holder-side locks on a held version".** M08H adds one, the transfer lock. M08E needed none, because every use of an EEP went to the issuer first. An endorsement is signed with no word from the issuer, so the old holder's node must itself remember it. The issuer's claim round stays the only fence that other people can trust.
- **This document, "If H0 needs more fields, it raises `eep` to version 2".** The field `home_exchange` and the new causes go into version 1 in place. The product is not released.
- **This document, the split request.** The reserved fields `holder_did` of a part and `endorsement` are removed. A partial transfer uses the reissue request.
- **Reputation, "evidence needs a deal" and RP-45, "cannot check the exchange".** A held version is a second basis, and every version names its home exchange (open questions 30 and 31).
- **Found in the code (OB-95):** a version in a demand or a split request is not checked for a fork, although [Forks](#forks) says so. H1 fixes this.
- **Found in the code (OB-124):** a holdings request does not bring back a split part, although OB-33 says that it brings back every live EEP. H1 fixes this.

Changed in review round 10 (2027-01-01):

- **Overview, VX-26: "two signed endorsements as proof".** Two endorsements are a proof only when neither names a refusal of the other, and when the issuer used one of them or both were in force at one time (P49, P67). An endorsement has an end date, `valid_until_secs`, which the overview does not name.
- **Overview, VX-27: "every refusal is signed".** I signs one refusal for each used version, not one for each request (P53). Other refusals are for one endorsement (P70).
- **Overview, "Netting": "one swap record holds both endorsements".** There is no swap record: a swap is two transfers, one after the other (open question 32, decided 2027-01-01). H2 changes the overview's text.
- **Overview, the expiry "ends the issuer's duty".** A request that arrived in time is reissued after the expiry, and the waiting days are added (P54; open question 36).
- **This document, `version-unknown` as a decline.** For a reissue it is a value of the refusal, because the new holder is not the holder of the version that a decline must name (P56).
- **This document, the holdings request.** It gets the list of versions that the holder believes it holds, and the issuer also answers for versions that were passed on (P57).
- **This document, what "matches" means for `eep-issue`.** The version's `home_exchange` must equal the deal's (P59).
- **Agreements, the track end of a commitment with no window.** It was 30 days for every commitment but `eep-return`. A commitment that waits for another one now ends after it (P55).

Changed in review round 11 (2027-01-01):

- **Overview, VX-27: the reasons.** The refusal record has one more value that is no allowed reason: `endorsement-ended` (P67). It was an unsigned error in round 10.
- **This document, [Countersigns for every record](#countersigns-for-every-record).** A new holder's request and the issuer's answer count for an endorsement (P74).
- **This document, `eep-decline`.** From H1 it can also answer a holdings request, with the code `version-unknown` (P73).

### Changed after H0 (owner, 2027-01-02)

- **Open question 33: matching by category and area.** H0 matched EEPs by named issuer only. The `eep` entry and the `eep` block now also name categories, and the area of the intent says where the issuer works. OB-109, OB-110 and demo story 84 changed. H3 builds it. No code of H1 changes.
- **Changed in review round 14 (2027-01-02), P82 to P94.** The new group `promises` in the taxonomy. Stored columns for the `eep` block. Strict issuer DIDs, own limits and a token list. The category `eep` only together with the block. A rule for queries that search wants. An area, or remote, for each offering of an EEP. No answer for an expired EEP. The Hub leaves the issuer out of in-return terms unless the person adds it.
- **New in H2 (P84): a holder can show an EEP to one person** (OB-126). H0 did not say how the writer of a swap quote gets the other person's version. The card and record `shown-eep` are new.

### Added in H1 part 1 (2027-01-01)

The design deviations of the plan (section 2.3):

- **The lock row later holds the endorsement.** The signed endorsement is kept in its own `lockuse:` row, made by `create` (plan 2.3 row 1).
- **The answer table has ten rows.** One more row is added before `double-spend`: the version after v names this endorsement and the `answer:` row is gone; I sends the version again (row 2).
- **I stores the signed refusal in the row with the facts.** The signed refusal is kept in its own `refsig:` row, made by `create` (row 3).
- **The key of the call is the request's record id.** The request call key is `<record id>:<n>` (row 4).
- **B's running time is kept in a row for each commitment.** Not built in part 1. Part 2 keeps one clock for the node and one start mark for each late commitment (row 5).
- **`transfer-not-done` is H2.** The one-transfer rule moves to H1 part 2 (row 6).
- **I changes `answer:` when the end date passed before the signature.** The drive also writes a `done:` fence row (row 7).
- **An `eep-return` beside a transfer is not described.** The holder gets the returned EEP back when the transfer did not end `reissued` (row 8).
- **`not_received` accepts a refused commitment only when A gave one EEP to two people.** H1 part 2 treats it like `cancelled` without that proof. H3 closes this with OB-113 (row 9).

Code-vs-plan differences found while building part 1:

- **Size stop.** The local build of `obligation` is 2 987 588 bytes after the round 3 review fix, over the first limit of 2 600 000. The growth is 872 570 bytes for the full part 1 code from the accepted 2 115 018. The owner set the limit for H1 to 3 200 000 on 2027-01-02. `transaction` is 4 471 650 bytes, under the 4 500 000 line the plan mentions. A build with `opt-level = "z"` is not applied.
- **Tests not built for every listed case.** Built: core record and double-spend tests, reissue table tests, transfer flows, lock races, crash after each write of a whole reissue, a partial reissue and a version refusal, countersigns, partial transfer, forks, holdings recovery, daily limit, logs, parity for whole and partial transfer and one refusal, and a real-node issuer test. Not built as separate tests: the 20-losers/one-refusal service case, 64 live EEPs of B still reissued, the answer-refusal crash loop, 65 live versions in two holdings requests, an issuer off three days with one request waiting, I's restore followed by a repeat winner's request, exact fields of every outbound call, statement positions at period ends, and the real-queue case where B refuses the first answer and asks again. The code paths exist for each.
- **Real-node test scope.** `roym_eep_reissue_e2e.rs` signs as A and B, calls `obligation.reissue` from outside, and checks a whole reissue, a signed refusal and a stored refusal sent to a later loser with different and equal reply addresses. It does not run the B-refuses-first-answer case on a real queue.
- **New code layout.** Reissue decisions live in `reissue.rs` with `decide`, `rows` and tests. Drive work is split into `drive/transfer.rs` with `refusals`, `reissue`, `sends` and `holdings_loop` children. The split removes the need for new line-count exceptions.
- **`eep-in-use` code.** Added to the refusal codes as plan D-H1-4 says; added here so the code list is complete.

### Added in H1 part 2 (2027-01-02)

The design deviations of the plan (section 2.3) built by part 2:

- **B's running time (row 5).** One running clock for the node is kept in `DriveState` (`ran_secs`, `last_run_secs`), and each late commitment keeps its own `transfer-late:` ledger mark. Each drive adds at most 300 seconds.
- **`transfer-not-done` (row 6).** Built in H1 part 2 for a commitment that names one transfer. An `eep-transfer` whose `after` ended not settled becomes `cancelled` with `awaited-not-settled`; another party's commitment whose named transfer ended without `reissued` becomes `cancelled` with `transfer-not-done`.
- **An `eep-return` beside a transfer (row 8).** A transfer that ends `reissued` counts as given; `refused` and `ended-unconfirmed` count as not given, so the return gives the EEP back.
- **`not_received` for a refused transfer (row 9).** H1 part 2 treats `refused` like `cancelled` (the publisher is not the writer). H3 closes the gap with OB-113.

Code-vs-plan differences found while building part 2:

- **Transfer ledger rows.** `transaction` writes `eep-transfer:<agreement>:<commitment>` (state `done`), `transfer-card:<agreement>:<commitment>` (the issuer's answer card was sent) and `transfer-late:<agreement>:<commitment>` (running-time mark). The backup validates all three.
- **The transfer pass runs in two steps around the tick.** `eep_transfer::run_before` takes an endorsement and sends I's answer before the tick; `run_after` unlocks a dead lock and sends the answer card to B after it. `agreement.get` and `agreement.progress` do not tick while an `eep-transfer` commitment is open. The candidate list keeps a terminal deal with an unfinished transfer until its final ledger row exists.
- **Quote checks and Check again.** `QuoteChecks` carries `transfers: [{ commitment_id, result, warnings }]`. `not-checked` and a refusal keep Accept off. Check again calls `transaction.sync`, which re-runs checks that are not `good` in `recheck_quotes`.
- **Restored transfer cards.** An `eep-endorsement` or `eep-reissue-refusal` card imported from a backup has `verified: false` and reason `transfer-card-from-backup`.
- **The Hub transfer pieces.** Texts load in their own `i18n/transfer/` files and the panel is a lazy chunk. The wallet's Give to someone button opens the chat; the quote form offers "Give an EEP I hold" for a live transferable EEP this node holds. The quote card and agreement panel carry the state lines, warnings, issuer view and Ask again button.
- **Wire target and empty settings.** H1 part 2 found two part 1 gaps on real nodes: `obligation.take` now targets the issuer's obligation address from the version envelope (not the endorsement signer), and `obligation.drive` and transfer checks ensure the settings collection before reading it.
- **The unfinished return mark.** The holder's node writes `returning:` through `obligation.held-check` with `for_deal` at the counterparty's acceptance (in the eep gates) and at the writer's decision for an eep-return the author gives (`hooks::mark_returns`). The issuer's claim reserve itself stays unchanged.
- **Tests deferred from H1 part 2.** The transaction service lock tests of T20, the running-clock cases of T21, the service refusal cases of T22, the partial and refusal/story-82 runs of T24 and T25, and the deal parity test of T26 are in [deferred-backlog.md](../../deferred-backlog.md). Built: core state, track-end, settle-waiting, resolve and endorsement tests; UI catalog tests; one three-node happy-path end-to-end test; and the demo story.

## Close-out

Before merge, update the living docs so they describe the result, then set `status: done` and fill in `living-docs-touched` and `demo`. Expected changes:

- `docs/system-requirements-spec.md`: EEPs under `[APP-ESC]`, the revocation time rule, the signed `stored` receipt.
- `docs/roym-integrated-experience-spec.md`: the wallet screen, the `eep` card, the EEP commitment kinds, demands and declines.
- `docs/system-architecture.md`: the `obligation` service, its wire-reachable methods, and its place in the Roym SynApp; the revocation entry format of the master anchor; the mailbox's signed `stored` receipt.
- `AGENTS.md`: the Roym architecture paragraph (eight services; `obligation` also holds `CallTarget::Service` and has a wire table).
- `docs/TERMINOLOGY.md`: the terms in this document.
- The M08G reputation change document, when it is written: a failure is attributed to the signer of its `commitment-failure`, so a `failed` `eep-return` with reason `eep-claimed` counts against the issuer, not the holder.
- The service mailbox change, the overview and the agreements document (its reason-code table, the cancel rule, `commitment-failure`, the card count), where [Deviations](#deviations) names them.

Record anything postponed in [deferred-backlog.md](../../deferred-backlog.md): pruning expired EEPs, revocation checks in the other Roym services, the prekey bundle in a demand, fork settlement (M08H), claim rows lost in a restore, the no-mailbox warning on the issuer's own wallet and before accepting an `eep-issue`, the two ways of open question 19, and anything the slices defer.

### Close-out of M08H

M08H's last slice (H3) sets `status: done` again. Expected changes, beside the code:

**Living docs:**

- `docs/system-requirements-spec.md`: transfer, refusal and trade listings under `[APP-ESC]`; evidence by a holder with no deal.
- `docs/system-architecture.md`: the two new wire methods of `obligation`, and the message flow between three nodes.
- `docs/roym-integrated-experience-spec.md`: giving an EEP, the new cards and states, bundles and swaps, EEP offerings, and the new places of the reputation view.
- `docs/developer-guide.md`: the new component sizes and test files, if it names them.
- `docs/TERMINOLOGY.md`: the M08H terms of this document.
- `docs/demo/demo.md`, `docs/planning/traceability-matrix.md`, `docs/planning/deferred-backlog.md` (close the two M08H rows and the M08H part of the demo row), and `AGENTS.md` (the methods and rows of `obligation`, `exchange` and `transaction`).
- The new ADR (open question 35), written in H1.

**Sibling change documents:** the ones named in [Who owns the shared criteria](#who-owns-the-shared-criteria), each in the slice that changes its rule.

**Demo stories:**

| File (expected) | Slice | What the viewer sees |
| --- | --- | --- |
| `82-roym-eep-transfer.spec.ts` | H1 | A gives B an EEP of I while I is offline. B looks up I before it accepts. I comes online, and B's wallet shows the EEP. |
| `83-roym-eep-bundle.spec.ts` | H2 | One deal with two EEPs and one payment for each. Then a swap. |
| `84-roym-eep-trade.spec.ts` | H3 | Asha holds a teacher's EEP and needs a plumber. Binod holds a plumber's EEP and needs a teacher. They find each other by trade and area, and swap. Then each one redeems with the real plumber or teacher. See [Story 84, step by step](#story-84-step-by-step). |

#### Story 84, step by step

Four people: **Asha**, **Binod**, **Tara** (a teacher) and **Pavan** (a plumber). Tara and Pavan each have a published offering in the same area, at the exchange that Asha and Binod use. Before the story starts, Tara gave Asha a transferable EEP, and Pavan gave Binod one. Both have the same currency and face value.

1. Binod opens his wallet and presses "Offer this EEP". He picks the trade `plumbing` and the area. In return he takes EEPs for `tuition`. He publishes it at an exchange.
2. Asha publishes a want: an EEP for `plumbing` in this area. She gives an EEP for `tuition`.
3. Asha sees Binod's offering as a match. The card says that the trade and the area are the seller's word. She opens the search, sees Pavan's own offering, and opens "What is known about Pavan".
4. Asha presses "Ask" on Binod's offering. In the chat she presses "Show this EEP" and picks Tara's EEP. Binod's node checks it. Binod writes the quote with two lines: Pavan's EEP, which goes first, and the EEP that Asha showed him. Asha reads the card and accepts. Pavan's node reissues the first EEP, and then Tara's node reissues the second one. Nobody presses anything for this.
5. Asha's wallet shows "You got this from Binod". Binod's wallet shows "You got this from Asha".
6. Asha opens Pavan's offering and presses "Redeem with this issuer's promise". She never talked to Pavan before. Pavan answers with a quote. Asha accepts, the job is done, and the EEP is closed.
7. Binod does the same with Tara.

The story needs H1, H2 (the swap, and showing an EEP) and H3. It needs four nodes. The stories have two nodes today, and story 97 starts a third one. The H3 plan measures the run time and the memory of a fourth node. If it is too much, steps 6 and 7 show one redemption in the browser, and a Rust test on real nodes proves the other one.

Stories show the working path only. A double spend is shown by tests, not by a story. A story with three nodes can start the third node itself, as story 97 does.

**Backlog rows** for what M08H leaves out are in [deferred-backlog.md](../../deferred-backlog.md) (section 6): passing an EEP on before the reissue, swaps between two currencies or with one record, evidence of a request with no answer, and a proof for "already used".
