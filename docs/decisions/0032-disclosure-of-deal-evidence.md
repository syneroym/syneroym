# ADR 0032: Disclosure of deal evidence

Reader: developers who build Roym reputation, evidence and forwards, and the project owner.

## Status
Accepted (2026-12-26)

## Related
- [Roym reputation](../planning/changes/roym-reputation/change.md): the change this ADR decides for.
- [Roym Value Exchange](../planning/changes/roym-value-exchange/change.md), principle 9 and "Disclosure of deal evidence": the rule this ADR makes exact.
- [Roym agreements](../planning/changes/roym-agreements/change.md), "Selective disclosure", open questions 6 and 11.
- ADR-0030 (signed message origins), decision 10: a forwarded quote carries no disclosures. This ADR keeps it.

## Context
A party to a deal holds signed records of it: the quote, the agreement receipt, the progress snapshot, settlement records and EEPs. Reputation needs a party to show some of these records to a third person: a reader who wants to judge the other party before a deal.

Terms used here:

- **Deal records:** the records of one agreement that both parties hold: `quote`, `agreement-receipt`, `agreement-progress`, `payment-request`, `payment-acknowledgement`, `fulfilment-receipt`, `step` and `commitment-failure`.
- **Hidden field and disclosure:** a deal record carries some fields only as salted hashes (selective disclosure, SD-JWT style). A **disclosure** is the salt and value of one hidden field. A party that adds the disclosure shows the field. Without it, the field stays hidden, and the signature still verifies.
- **Presentation:** a bundle of deal records and chosen disclosures, shown to a third person ([`Presentation`](../../crates/roym_core/src/presentation/types.rs#L24)).
- **Grant:** the other party's explicit, scoped and expiring yes to showing a field to a third person.
- **Outcome:** what happened to each commitment of a deal.

What the code does today (checked on `main` at `1cb8ffe2`):

- **The visible fields.** Each deal record has a fixed set of hidden fields ([disclosure.rs:59-125](../../crates/roym_core/src/disclosure.rs#L59)). Visible in the terms: `currency`, `quote_expires_at_secs`, `home_exchange` and the commitments. Visible in each commitment: `commitment_id`, `giver`, `resource_kind`, `kind`, `extension` and `after`. Hidden in the terms: `intent_id`, `scope`, the cancellation, refund and dispute texts. Hidden in each commitment: `description`, `declared_value_minor`, `details`, `window`, `location`, `payee`, `payment_methods`, `tax_minor`, `fees_minor` and `eep`. The payment method, reference and settlement notes, and a step's `data`, are hidden too.
- **Other visible fields, outside the terms.** A receipt half shows `quote_record_id`, both parties' DIDs, its `role`, `viewed_lang` and `viewed_via_mt`. A progress snapshot shows `agreement`, `conversation`, `seq`, `state`, `state_reason`, `cancel_reason`, `formed_as` and each commitment's progress. A quote also shows `quote_id`, `sequence`, `conversation` and `answers`. For a bid, `answers` names the want's `intent_id` and record id in clear ([deal.rs:213](../../crates/roym_core/src/deal.rs#L213)), and the want is public, with its location, budget and description.
- **What a reader always sees.** A verified presentation shows both parties' DIDs, the currency, `formed_as`, each commitment's state, reason and `claimed`, and the signing time of each record ([presentation/types.rs:33-80](../../crates/roym_core/src/presentation/types.rs#L33)).
- **No grant exists.** `deal.present` adds a disclosure for every path the caller names in `show` ([present_ops.rs:70](../../crates/roym_transaction/src/app/present_ops.rs#L70)). Nothing checks a grant, and no grant record exists. The method is local to the owner's node.
- **EEPs have no hidden fields.** An EEP version is a plain signed record. `face_value_minor`, `holder_did` and `cause` are visible ([eep.rs:126-139](../../crates/roym_core/src/eep.rs#L126)).
- **Deal terms have no category.** `DealTerms` names no category ([deal.rs:199](../../crates/roym_core/src/deal.rs#L199)). Offerings and wants carry category codes from the base taxonomy ([intent.rs:195-200](../../crates/roym_core/src/intent.rs#L195)).

The rule of record before this ADR is in the integrated spec, under "Payment evidence is not a public listing field": a `payment-acknowledgement` belongs to the two parties, and a third party sees it only by a grant. The Value Exchange overview changes the rule for outcomes and asks for this ADR. Its reason: if a party needed the other's consent to tell how a deal went, every party could hide every bad outcome.

## Decision

1. **An outcome is the visible fields of the receipt halves, the progress snapshot, the settlement records, `commitment-failure` records and `step` records.** A party may show them for any deal it is part of, to anyone, with no consent. Roym's software shows them only when the person acts: publishes the outcome, writes an opinion, or answers a contact. There is one exception. When the deal's home exchange already holds a write about the deal from the other party, the node sends the final progress snapshot by itself, so that the person's writing window can end, and the Hub tells the person. The exchange then learns only the final commitment states, because that write already showed the parties and the category. To learn whether the other party wrote, the node asks the exchange once a day for the first 14 days after the deal ends, then once a week until the cap. The ask carries a hash of the agreement id and the asker's DID, not the id, so the exchange sees that this person asks about some deal, but cannot pair the two parties' asks by their content. On an exchange with few asks, the times of two asks can still suggest a pair. A `commitment-failure` shows its agreement, conversation, commitment, reason and signer. A `step` shows its agreement, commitment, extension and `step_type`; its `data` stays hidden. These are the visible terms and commitment fields listed above, the other visible fields of those records, the commitment states, reasons and `claimed`, `formed_as`, and the signing times.
   - **The quote is never part of evidence.** Its `answers` field names the intent in clear. For a bid, a reader could follow it to the public want and see the location, budget and description that decision 2 protects. The two receipt halves carry the same signed terms, so nothing is lost.
   - **The other visible fields are accepted.** `viewed_lang` and `viewed_via_mt` say which language a party read. `conversation` names the deal's conversation. `cancel_reason` is part of the outcome. None of them is a hidden field today, and each says less than the counterparty's DID, which decision 3 already shows.

2. **Every hidden field needs a grant.** This holds for amounts and payment details, and also for the fields that are not money: description, window, location, scope, the terms texts, the intent id and step data. A location can be a home address, and a description can name a private matter. One rule for every hidden field is simpler to explain and to check than a list per field.

3. **Both parties' DIDs are visible without consent.** Asha may show anyone that Ravi was her customer, without asking Ravi. Counting distinct counterparties and finding mutual pairs need the DIDs. This is a known cost, not an accident.

4. **Version 1 has no grant.** Because of decision 2, nothing hidden reaches a third person in version 1:
   - An exchange refuses an evidence record or an opinion that carries any disclosure.
   - The Hub's presentations and forwards to a third person carry no disclosures. ADR-0030 decision 10 stays as it is.
   - An answer to a contact's question carries no disclosures.

   A grant is added later. The first design to try is a visible terms field that both parties sign when the deal forms. It names the audience and an end date. A missing field means "no grant", so old records still verify.

5. **EEP versions are shown whole; demands and declines only with no text.** An evidence record may carry EEP versions with all their fields. They are plain fields, not disclosures, so decision 4 does not refuse them. An `eep-demand` or an `eep-decline` may be carried only when it has no `note` or `reason`: those are free texts that one party wrote to the other, and they can hold an address or a private matter. Mailbox receipts are not carried in version 1. The reasons for showing versions whole:
   - An EEP is made to pass from holder to holder. Every next holder sees its face value, and that holder can be a stranger. The face value was never a secret between two parties.
   - For an EEP, the face value is the outcome. A failure to redeem ₹50 and a failure to redeem ₹50 000 are different facts.
   - Fork proofs and double-spend proofs compare whole signed versions.

   An EEP issued in a deal (`eep-issue`) has a face value equal to that commitment's declared value, and its `cause` names the agreement. So a reader who holds the deal's presentation and the EEP learns the declared value of that one commitment. These leaks are accepted too:
   - An `eep-return` shows the face value of the EEP it returns. In a deal with two commitments, this is often the price of the other side.
   - A demand shows its `conversation_address`, `reply_to`, `intent_id` and intent record. These are addresses for messages to the holder, and a public intent.
   - A split version lists each part's holder and face value. In version 1 every part has the same holder as the original.

   The leaks are limited to deals with EEP commitments and to EEP records that a party chooses to show.

6. **Each deal gets one visible category.** The terms get one visible field, `category`: one top-level code of the base taxonomy (for example `home-repair` or `health`). The quote author's node sets it from the intent the deal answers, in the same way it sets `home_exchange`. The author does not type it. A deal with no intent, or whose intent has no base-taxonomy code, has no category. A top-level code says little more than the counterparty's DID and its public offerings already say. A child code (`physiotherapy`, `legal-help`) would say much more, so it stays out.

7. **Search results carry no evidence.** A reader fetches evidence about a party only when it asks for it. This is the overview's rule, unchanged.

8. **What cryptography cannot stop.** Both parties hold every disclosure, so either can show any hidden field outside Roym, for example in a screenshot. This ADR binds honest clients and exchanges. Readers judge the rest, and reputation records it.

9. **The integrated spec rule is updated** at the close-out of the reputation change, to say decisions 1 to 7 in its own words.

## Consequences
- Reputation can work with no consent step: every deal can be shown as an outcome.
- Evidence is thin. A reader sees that a job of category `home-repair` was done, and when, but not its size or its details. **A cheap deal looks like a big one.** A cartel, or a farm of fake identities, can make many tiny deals that each count like a real job. The defences are on the reader's side: distinct counterparties, contacts and labels (see the reputation change).
- A reader cannot see from evidence that a job was late, because the window is hidden. Lateness goes into opinions.
- Forwarded prices leave the records. A person who wants a friend's view of a price will take a screenshot. The price then leaks with no signature and no end date. Version 1 accepts this.
- EEP evidence shows amounts and deal evidence does not. Readers and developers must know why (decision 5), or they will see a contradiction.
- Adding `category` changes the signed bytes of the terms, in the quote and in both receipt halves. The product is not released, so this is a change in place with no migration.
- Adding a grant later needs no migration: the field is optional, and a record without it means "no grant".

## Alternatives considered
- **Only money needs a grant.** Either party may show the description, window, location and terms texts alone. Rejected: these are often more private than the price, and the rule would need a list per field that grows with each extension.
- **A separate grant record, asked after the deal.** The subject signs "show these fields to this audience until this date". Rejected for version 1: it needs a new record, a request-and-approve flow and checks at every exchange, before anyone knows whether people want it.
- **A grant inside the terms, in version 1.** Rejected for version 1 only, as above. It is the first design to try later (decision 4).
- **Hidden fields in EEPs.** The face value, and maybe the holder, become hidden. Rejected: it changes the signed bytes and every flow of the obligations module, and an EEP must show its value to each next holder anyway.
- **Evidence that points at a record but does not carry it.** Rejected in the overview: a reader cannot check a pointer.
- **Child category codes, or a code per commitment.** Rejected: they say much more about the customer, and they add a field to every commitment.
- **Hiding counterparty DIDs.** Rejected: distinct counterparties and mutual pairs cannot be counted without them, and selective disclosure of the parties would change every deal record.
