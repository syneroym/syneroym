---
status: draft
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
demo:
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
- A person can ask its contacts "did you deal with this party?". The contacts' own software cannot see whom it asks about, unless the contact dealt with that party.

## Scope and non-goals

**In scope (v1):**

- The evidence record, the response and the withdrawal at the home exchange (G1).
- Presentations that carry `commitment-failure`, `step` and EEP records (G1).
- "Not received" as a field of the evidence record, for every commitment kind (G1).
- The visible `category` of a deal (G1, ADR-0032 decision 6).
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
- **Rules for the content of opinions** (moderation of text). The overview leaves them for later.

**Never:** a single merged score (VX-41); TEEs or notaries on the provider's node; zero-knowledge proofs; a legal gate on EEPs; anything that presents EEPs as investments. The `on_behalf` trust rule is not narrowed: any verified immediate caller may present an on-behalf proof.

**Known limits, stated to readers:**

- **A one-time farm of fake identities is not stopped.** Each fake identity makes one fake deal with another, and each publishes good evidence. The defences are labels, contacts and distinct counterparties ([The reader's labels](#the-readers-labels)).
- **A cheap deal looks like a big one** (ADR-0032). A cartel can make many tiny deals.
- **Hiding a few bad deals cannot be found.** A subject that leaves out a few bad deals from source 1 cannot be caught in v1. Random sampling would not find small-scale hiding either.
- **A real village co-op looks like a cartel.** The closed-group label is a label, never a penalty.
- **A false claim of delivery still closes an EEP.** The holder's "not received" shows the dispute, but does not give the EEP back ([D-RP-7](#decisions)).

## Acceptance criteria

Each row refines an overview criterion (`VX-*`) or an extensions criterion (`EX-*`), or adds a rule this document needs. The overview owns `VX-*` rows. This document owns the `RP-*` rows, and the overview's row is met through them. "Test" names the kind of test that proves it. File names are filled in when the tests are written.

Kinds of test, as in the obligations document: **Unit** (a pure function in `roym_core`), **Service** (one service against a test host with a controllable clock), **Two-node** (a substrate test with `SubstrateTestContext`), **Hub** (the Hub's UI code), **Parity** (`crates/roym_web/tests/dual_build_parity`, both builds).

| ID | Criterion | Refines | Test |
| --- | --- | --- | --- |
| **Disclosure** | | | |
| RP-1 | An exchange refuses an evidence record, opinion or response that carries any disclosure, with `-32602` and `data.code: "disclosure-not-allowed"`. EEP records are not disclosures and are accepted. | VX-38, ADR-0032 | Unit, Service |
| RP-2 | The Hub's presentation and forward actions to a third person send no disclosures. An answer to a contact's question carries none. | VX-38, ADR-0032 | Hub, Service |
| RP-3 | A quote and an agreement carry a visible `category`: the top-level base-taxonomy code of the intent's first category, set by the quote author's node. An input `category` is refused. A deal with no intent, or with no base-taxonomy code, has none. | ADR-0032 decision 6 | Unit, Service |
| **Evidence at the home exchange** | | | |
| RP-4 | An exchange accepts an evidence record only when the exchange is the deal's `home_exchange`, the publisher is one party of the deal and the subject is the other, and the presentation verifies. | VX-37 | Service, Two-node |
| RP-5 | An exchange keeps at most one evidence record per publisher per agreement. A new record replaces the old one unless its progress snapshot has a lower `seq`. | VX-37 | Service |
| RP-6 | A presentation can carry `commitment-failure`, `step`, `eep`, `eep-demand`, `eep-decline` and the mailbox `stored` receipt, each checked against the deal or the EEP it names. | VX-38 | Unit |
| RP-7 | Every evidence record and opinion that a reader fetches carries the publisher's `memberships` from the exchange's listed authorities. The Hub labels it against the reader's trusted authorities: trusted, unknown authority, or no credential. | VX-39 | Service, Hub |
| RP-8 | The subject can attach one signed response to each evidence record and each published opinion. A new response replaces the old one. | VX-40 | Service |
| RP-9 | The publisher can withdraw its evidence record only with a signed withdrawal with one label: `settled-otherwise`, `forgiven` or `complaint-withdrawn`. The withdrawn record stays visible with its label. | VX-40 | Service |
| RP-10 | An exchange's evidence read returns, for one subject, the evidence records and published opinions with their responses and withdrawals, in pages, newest first. It never returns sealed or revealed-but-unpublished opinions to anyone but the two parties. | VX-41, VX-43 | Service |
| RP-11 | `exchange.counterparty-sets` returns, for at most 20 DIDs, the distinct counterparties that the exchange's evidence and published opinions name for each. | Cartel label | Service |
| **"Not received"** | | | |
| RP-12 | An evidence record may list commitment ids in `not_received`. The exchange accepts each id only when that commitment's `giver` is the subject and its state in the presented progress snapshot is `claimed` or `ended-unconfirmed`. Otherwise it refuses the record with `-32602` and `data.code: "not-received-invalid"`. | AG OQ15 | Unit, Service |
| RP-13 | A reader sees each listed commitment as disputed: "the giver says done; the receiver says not received" for `claimed`, or for `ended-unconfirmed` with `claimed`; "time ran out; the receiver says not received" otherwise. Both statements are signed. | VX-55 | Unit, Hub |
| RP-14 | "Not received" changes no commitment state and no EEP. An `eep-return` whose issuer claimed the delivery still closes the EEP (obligations, option A). | VX-17, OB OQ3 | Unit, Service |
| **Opinions** | | | |
| RP-15 | Each party of an agreement can sign one opinion of the other: a text of at most 2 000 bytes and a rating `0`, `1`, `2` or none. It names the agreement and the subject. | VX-42 | Unit |
| RP-16 | An opinion may name one `step` record of the same agreement. The exchange checks that the step names the same agreement. The step's `data` stays hidden. | EX-9 | Unit, Service |
| RP-17 | An opinion is accepted at the home exchange only inside the writing window: from the agreement's formation to the window's end by [open question 5](#open-questions). | VX-43 | Service |
| RP-18 | A sealed opinion is shown to nobody. When both opinions are in, or the writing window ends, each party can read the other's. The public cannot. | VX-43 | Service, Two-node |
| RP-19 | In the 7-day resolution window an author can withdraw its opinion or revise it. A revision whose rating is lower than the current one is refused with `rating-lowered`. A revised opinion is published with the label "revised during resolution". | VX-44 | Service |
| RP-20 | When the resolution window ends, the exchange publishes the current versions with their responses. Later, a response can be added at any time, and a withdrawal stays visible with its label. | VX-44 | Service |
| RP-21 | A deal with no home exchange publishes no opinions. Each author keeps its opinion and can show it on request. | VX-53 | Service |
| RP-22 | Nobody can block an opinion about a real agreement: the subject has no method that removes or hides it at the exchange. | VX-42 | Service |
| **Contacts (source 2)** | | | |
| RP-23 | A person can ask its contacts about a subject. The question names the subject only as `sha256(salt ‖ subject_did)` with a fresh 16-byte salt. | Source 2 | Unit, Service |
| RP-24 | A contact's node answers only a question from a person in its own Contacts, and only about a DID in its own `transaction.counterparties`. It answers with outcome-only presentations of its own deals and its own opinions, never with others' records. | Source 2 | Service, Two-node |
| RP-25 | A contact's node takes at most 10 questions a day from one asker. No answer is not shown as negative. | Source 2 | Service, Hub |
| **Source 1 and the view** | | | |
| RP-26 | A participant can send a signed standing card: first agreement time, number of agreements, number of distinct counterparties, and the stated outstanding EEP total per currency. The Hub labels it "stated by the participant" and the total "stated by the issuer, not checked". | OB-27 | Unit, Hub |
| RP-27 | Records a subject shows itself are labelled "chosen by the participant". The reader counts distinct counterparties, and a mutual pair (A reviewed B, B reviewed A) once. | VX-41 | Unit, Hub |
| RP-28 | The Hub shows the three sources in three labelled columns and opinions apart from evidence. It shows no number that merges them. | VX-41 | Hub |
| RP-29 | The Hub shows a warning when only sources 1 and 3 support a subject and no publisher holds a credential from a trusted authority. | Overview, fake identities | Hub |
| RP-30 | The Hub shows the closed-group label when at least 5 reviewers are known and at least 70% of their counterparties are inside the group of the subject and its reviewers. It is a label only. | Cartel label | Unit, Hub |
| RP-31 | Each deal in the view shows its `formed_as`; `as-listed-instant` is labelled as a weak signal. | AG OQ14 | Hub |
| RP-32 | A failure counts against the signer of its `commitment-failure`. A `failed` `eep-return` with reason `eep-claimed` counts against the issuer. | OB close-out | Unit |
| RP-33 | The "no answer" levels of an EEP demand are shown in words, with the level's name and no weight. | OB-23, OB-49 | Hub |
| RP-34 | A read of evidence about a subject is forwarded one hop to friend exchanges, and each answer keeps its source exchange and its signatures. | VX-51 | Two-node |
| RP-35 | Both opinions of a deal are paired at the home exchange. Each party sends its own opinion there directly; no exchange relays an opinion ([open question 7](#open-questions)). | VX-52 | Two-node |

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
10. **The home exchange.** `DealTerms.home_exchange` is visible and must be a `did:key` ([deal.rs:203](../../../../crates/roym_core/src/deal.rs#L203), [deal.rs:378](../../../../crates/roym_core/src/deal.rs#L378)). It is the routing id of the exchange's `exchange` service. For an enquiry, the node copies `found_at` only when `exchange.published-to` shows the offering published there ([quote_ops/home.rs:30](../../../../crates/roym_transaction/src/app/quote_ops/home.rs#L30)). For a bid, the bidder's input is kept. For a demand, it is `None` ([quote_ops.rs:219-233](../../../../crates/roym_transaction/src/app/quote_ops.rs#L219)).
11. **The exchange's wire table** is `exchange.search` and `exchange.info` (`Open`), and `exchange.publish`, `exchange.forward-want` and `exchange.forwarded-match` (`VerifiedOnly`; the last two answer only a friend) ([api.rs:48](../../../../crates/roym_exchange/src/api.rs#L48)). Every verified wire call takes a slot, 600 an hour for each caller ([app.rs:214](../../../../crates/roym_exchange/src/app.rs#L214)). A search that a friend passes on is counted apart, by the minute ([api.rs:41](../../../../crates/roym_exchange/src/api.rs#L41)).
12. **Counterparties.** `transaction.counterparties { limit? }` returns distinct counterparty DIDs, newest first, at most 500 ([counterparties.rs](../../../../crates/roym_transaction/src/app/counterparties.rs)).
13. **Contacts** are added by hand: `ContactUpsertInput { person_did, profile_envelope, display_name, conversation_address, favourite }` ([contacts.rs:29](../../../../crates/roym_profile/src/app/contacts.rs#L29)).
14. **The step record** names the agreement, the commitment, the extension and `step_type`. Its `data` is hidden ([step.rs:96](../../../../crates/roym_core/src/step.rs#L96)).
15. **Service edges.** `transaction` depends on `conversation`, `scheduling`, `catalog`, `obligation` and `exchange` ([roym.toml:87](../../../../crates/roym_core/app/roym.toml#L87)). `profile` depends on nothing. `transaction.drive` wakes on new conversation messages and reads them with `conversation.list` ([drive.rs:179](../../../../crates/roym_transaction/src/app/drive.rs#L179)).
16. **No standing card** exists. `obligation.outstanding` gives the owner its outstanding totals ([router.rs:135](../../../../crates/roym_core/src/router.rs#L135)).
17. **No category in the terms.** `DealTerms` has none ([deal.rs:199](../../../../crates/roym_core/src/deal.rs#L199)). Intents carry up to 8 codes; the base taxonomy has 14 top-level codes with children ([intent.rs:195-200](../../../../crates/roym_core/src/intent.rs#L195), [taxonomy/base.json](../../../../crates/roym_core/taxonomy/base.json)).

### Where it runs

| Part | Service | Why there |
| --- | --- | --- |
| Building presentations, evidence records, the standing card, opinions (signing) | `transaction` | It holds the deal records and already signs them. |
| Sending evidence and opinions to the home exchange | `exchange`, client half | It already calls other nodes' exchanges (`CallTarget::Service`). `transaction` calls it as a sibling. |
| Storing evidence, opinions, responses, withdrawals; the windows | `exchange`, server half, at the home exchange | Only one place can pair both opinions (overview). |
| Contact questions and answers | `transaction`, over `conversation` cards | Its drive already reads new conversation messages. It gains a `depends_on` edge to `profile`, to check that an asker is a contact. `profile` depends on nothing, so no cycle forms. |
| The three-source view, the labels | the Hub (`crates/roym_web/ui`) | The reader's own node judges (overview, principle 3). |

### Records

All are signed through the `signing` host interface with the person's delegated key, as deal records are. Each new type is added to `RECORD_TYPES` at version 1 ([record.rs:19](../../../../crates/roym_core/src/record.rs#L19)).

```text
evidence {                          // signed by the publisher
  agreement:      string            // rec_…
  subject_did:    did:key
  home_exchange:  did:key           // must equal the deal's
  presentation:   Presentation      // no disclosures
  eep_records:    [envelope]        // 0..=16; EEP versions, demands, declines, stored receipts
  not_received:   [commitment_id]   // 0..=16; the subject's commitments the publisher did not get
}
opinion {                           // signed by its author, one of the two parties
  agreement, subject_did, home_exchange?
  rating:         0 | 1 | 2 | null
  text:           LocalText         // ≤ 2 000 bytes
  step:           envelope?         // one `step` record of the same agreement
  supersedes:     record_id?        // a revision names the version it replaces
  presentation:   Presentation      // outcome-only; proves the agreement and the window
}
response {                          // signed by the subject
  target:         record_id         // an evidence record or a published opinion
  text:           LocalText         // ≤ 2 000 bytes
}
withdrawal {                        // signed by the publisher or the author
  target:         record_id
  label:          "settled-otherwise" | "forgiven" | "complaint-withdrawn"
}
standing-card {                     // signed by the participant
  first_agreement_at_secs, agreements, distinct_counterparties
  outstanding:    [{ currency, total_minor }]   // stated by the issuer
}
```

- **`category`** is added to the visible part of `DealTerms` (ADR-0032, decision 6). `quote_ops` sets it beside `home_exchange`: it reads the intent's first category, walks up the base taxonomy to the top-level code, and leaves it `None` if the code is not in the base taxonomy.
- **Size.** An evidence record has a size cap that G1 measures on a real record ([open question 1](#open-questions)). The overview says 2 KB is probably too small.
- **Why the evidence record holds no opinion.** The overview's evidence record "holds an optional opinion". An opinion is sealed and evidence is not, so one record cannot hold both. They are separate records (see [Deviations](#deviations)).

### Presentations that carry more records

G1 extends `roym_core::presentation` and `deal.present`:

- `commitment-failure`, checked against a commitment of the deal. Its signer is the party a failure counts against (RP-32).
- `step`, checked against the deal; its `data` stays hidden.
- EEP records travel in the evidence record's `eep_records`, not in the presentation, because they are about an EEP, not about a deal. The exchange checks each one with the existing pure checks of the obligations module, and checks that each names the deal or an EEP the deal names.
- `deal.present` keeps its `show` input, but the Hub never passes it. The exchange and the contact answer refuse disclosures anyway (RP-1, RP-2).

### "Not received" as evidence

This answers agreements open question 15 and obligations open question 3. Option A of the obligations document stays: a delivery the issuer claimed closes the EEP, even if the holder never confirms it. Option C (reinstate on a signed "not received") is rejected (see [Rejected options](#rejected-options)).

- **Where it lives.** "Not received" is the `not_received` field of the publisher's evidence record. There is no separate record and no separate action. The Hub's "Publish the outcome" form shows a checkbox "I did not receive this" beside each of the subject's commitments that is `claimed` or `ended-unconfirmed`.
- **Who.** The publisher is always the other party of the deal. So for each commitment that the subject gives, the publisher is the receiver. The exchange checks the rule in RP-12 against the presented progress snapshot.
- **No state change.** The deal's commitment states, the progress snapshot and `eep::resolve` do not change. M08C and M08E code is not touched.
- **What a reader sees.** The commitment is shown as disputed, with both signed statements: the giver's claim (or the end of the time) and the receiver's "not received" (RP-13). A dispute is not a failure of either party. The subject can answer it with a response.
- **The weak point.** An issuer that claims a delivery it did not make still gets the EEP closed. The holder loses the EEP's value, and its only remedy is the visible dispute. An issuer gives EEPs to many people and its EEPs are worth something only while people trust it, so a visible dispute costs it more than the EEP is worth to it. Reinstating on a dispute is a backlog row.

### Evidence at the home exchange (G1)

**Wire methods** added to `exchange`:

| Method | Rule | What it does |
| --- | --- | --- |
| `exchange.publish-evidence { envelope }` | `VerifiedOnly` | stores an evidence record (RP-1, RP-4 to RP-6) |
| `exchange.respond { envelope }` | `VerifiedOnly`, caller is the subject | stores or replaces a response (RP-8) |
| `exchange.withdraw { envelope }` | `VerifiedOnly`, caller is the publisher or author | stores a withdrawal (RP-9) |
| `exchange.evidence { subject_did, cursor?, limit? }` | `Open` | the evidence read (RP-10) |
| `exchange.counterparty-sets { dids }` | `Open` | at most 20 DIDs (RP-11) |

**Checks on `publish-evidence`**, in this order, each with `-32602` and a `data.code`:

1. The envelope verifies and its signer is the verified caller, or the caller presents an on-behalf proof for it (the trust rule is unchanged).
2. `presentation` verifies with no disclosures (`disclosure-not-allowed`).
3. The deal's `home_exchange` is this exchange's routing id (`not-home-exchange`).
4. The signer is one party of the deal and `subject_did` is the other (`not-a-party`).
5. `eep_records` each verify and name this deal or an EEP it names (`eep-record-unrelated`).
6. Each `not_received` id meets RP-12 (`not-received-invalid`).
7. The size is under the cap (`too-large`).
8. If the exchange's `evidence_members_only` setting is on, the publisher must be a member of a listed authority (`members-only`). The default is off: a customer need not be a member to review a member (overview).

**The home exchange rule.** The overview says "the subject must be listed on that exchange". This document replaces it with "the exchange is the deal's home exchange". In a Want-Bid deal, the bidder is often not listed at the wanter's exchange, so the old rule would refuse half of the Want-Bid deals. The home exchange is set when the deal forms, so neither party can choose a friendlier exchange later.

**Retention.** Evidence and published opinions follow the exchange's `retention_secs`, counted from the record's last change.

**Credential labels.** The exchange attaches the publisher's `memberships` pairs from its status cache, by the same code that `exchange.search` uses. A publisher with no row gets an empty list. The Hub labels each record against the reader's own trusted authorities (RP-7). A publisher with a credential from an authority this exchange does not list shows as "no credential" here. This is a known limit.

**The publisher's side.** The Hub's deal screen gets "Publish the outcome". `transaction` builds the outcome-only presentation and calls the client half `exchange.send-evidence { agreement }` as a sibling, which sends to the home exchange with `CallTarget::Service`. A deal with no home exchange shows no such button.

### Opinions (G2)

**Wire methods** added to `exchange`:

| Method | Rule | What it does |
| --- | --- | --- |
| `exchange.write-opinion { envelope }` | `VerifiedOnly`, caller is the author | stores a sealed opinion, or a revision |
| `exchange.opinion-state { agreement }` | `VerifiedOnly`, caller is a party | `sealed`, `revealed` with the other's opinion, or `published` |

**The windows**, on the home exchange's clock:

1. **Writing window.** It opens when the agreement forms. It ends (D-RP-6, [open question 5](#open-questions)) 14 days after the agreement became final, and never later than 180 days after formation. "Final" means every commitment is in a final state. The exchange learns it from the progress snapshots in the presentations that either party sends with an opinion or an evidence record. It takes the signing time of the first snapshot it sees in which every commitment is final. A party that holds back a newer snapshot cannot change the window for the other party, because the other party can send its own.
2. **Reveal.** When both opinions are in, or the writing window ends with at least one, each party can read the other's with `opinion-state`. The public sees nothing.
3. **Resolution window.** 7 days from the reveal. An author can withdraw, or send a revision with `supersedes`. A revision may not lower the rating (`rating-lowered`). `null` counts as lower than `0`, so a revision from a rating to none is refused. The subject can write a response.
4. **Publish.** When the resolution window ends, the exchange's drive publishes the current versions with their responses. A revised one carries the label "revised during resolution". After that, a revision is refused (`opinion-published`). A response and a withdrawal stay possible.

14 and 7 days are first values to tune, as in the overview.

**Through a friend.** The overview lets a party send its opinion to its own exchange, which forwards it one hop if it is a friend of the home exchange. F5 built friends, but this design adds no relay: every opinion goes to the home exchange directly ([open question 7](#open-questions)).

**Translation.** The opinion text gets the opinion hook point for machine translation (backlog, "Translation hook point for opinions").

### Contact questions (G3)

**The question.** The Hub's view has "Ask my contacts". The asker's `transaction` makes a fresh 16-byte salt and sends a Roym card to each contact that has a conversation address, at most 20 contacts:

```text
reputation-question { question_id, salt, subject_hash, expires_at_secs }
// subject_hash = sha256(salt ‖ subject_did), expires 3 days after sending
```

**The answer, on the contact's node.** The drive sees the card and then:

1. checks that the asker is in Contacts, with a sibling call to `profile`;
2. checks the per-asker limit, 10 questions a day;
3. hashes each DID from its own `transaction.counterparties` with the salt and looks for a match;
4. with no match, sends nothing;
5. with a match, acts on the person's setting `answer_contacts`: `ask` (the default) puts a notice in the Hub, and the person chooses which deals and opinions to send; `off` sends nothing ([open question 3](#open-questions)).

The answer is a card with at most 10 outcome-only presentations of the contact's own deals with the subject, and the contact's own opinions of the subject. It never holds another person's opinion (overview: first-hand only).

**On the asker's node** each answer is verified and shown in the source 2 column as "from your contact <name>". Distinct contacts count, and each contact's answer counts once, however many deals it shows. No answer is not shown as negative.

**The weak point of the hash.** An honest contact's node only checks the hash against its own counterparties. A modified client can test the hash against every DID listed on the exchanges it can read, and so learn whom the asker asks about. The salt stops a table built in advance, not this test. The doc for users says so.

### Source 1 and the standing card (G4)

- The subject sends records itself, in chat, from the Hub's deal list: outcome-only presentations and, if it chooses, the standing card. The reader's Hub labels them "chosen by the participant" (RP-27).
- `transaction.standing-card` computes the card from the node's own agreements and `obligation.outstanding`, and signs it. The Hub labels it "stated by the participant", and its outstanding total "stated by the issuer, not checked" (OB-27).

### The reader's labels

Computed on the reader's node, in the Hub. None of them is a penalty or a number.

- **Distinct counterparties.** Each source counts distinct counterparties. A mutual pair counts once.
- **Credential labels** (RP-7).
- **Fake-identity warning** (RP-29).
- **Closed-group label** (RP-30). The Hub takes at most 20 reviewer DIDs of the subject from the home exchange's evidence read, and calls `exchange.counterparty-sets` once for them. It counts the share of their counterparties that are the subject or another reviewer. At least 5 reviewers and at least 70% show "N of M reviewers mostly trade with each other". The thresholds are first values to tune. The label sees one exchange only.
- **`formed_as`** (RP-31), and these weak signals shown as labels only: a deal that closed within 10 minutes of forming, and more than 5 deals with the same counterparty in one day.
- **EEP events**, by the overview's table. A failure counts against the signer of its `commitment-failure` (RP-32). The "no answer" levels are named in words (RP-33).

### The three-source view (G4)

The Hub gets a reputation view, opened from a profile, an offering page and a deal. It has three columns: "What they show", "Your contacts", "Published at <exchange name>". Opinions sit apart, below, with their rating, text, label and response. Withdrawals show with their label. Responses show under their record. The view shows no merged number.

**Forwarded reads (VX-51).** `exchange.evidence` gets `hops`, `budget_ms` and `visited`, and forwards one hop to friends in one batched `call-all`, by the rules M08F built for forwarded search (EM-33 to EM-37). It forwards only for a verified caller whose request has `hops` of 1 or more, never past `max_hops`, and never to an exchange in `visited`. It uses the same limits. Forwarded searches and forwarded evidence reads share the exchange-wide limit of one forwarded call started in each 2 seconds, because both hold a `call-all` slot. The answer holds the exchange's own records first, then one part for each friend, with its source exchange, its outcome and the original signatures. A friend cuts its part to 96 KiB by whole records, as for search. So one evidence record must fit in 96 KiB ([open question 1](#open-questions)). The reader's node verifies every record it shows.

### First values

| Value | First value |
| --- | --- |
| Writing window | 14 days after final, at most 180 days after formation ([open question 5](#open-questions)) |
| Resolution window | 7 days |
| Opinion and response text | ≤ 2 000 bytes |
| EEP records in one evidence record | ≤ 16 |
| DIDs in one `counterparty-sets` call | ≤ 20 |
| Contacts asked by one question | ≤ 20 |
| Questions from one asker | ≤ 10 a day |
| Presentations in one answer | ≤ 10 |
| Closed-group label | ≥ 5 reviewers and ≥ 70% |
| Weak-signal labels | closed within 10 minutes of forming; more than 5 deals with one counterparty in one day |
| Evidence record size | measured in G1, at most 64 KiB ([open question 1](#open-questions)) |

### Storage, backup and schema

- The exchange gets collections for evidence, opinions, responses and withdrawals, indexed by subject and by agreement. They are in `exchange.export` and `exchange.import`.
- `transaction` keeps the opinions and evidence records its owner wrote and the questions it sent, in its own export.
- The product is unreleased: the new terms field, the new record types and the new collections change in place, with no migration.

### Rejected options

- **A grant in v1** (ADR-0032).
- **Evidence and opinions at any exchange.** Rejected in the overview: only one place can pair the two opinions.
- **"The subject must be listed on that exchange."** Rejected here: it refuses Want-Bid deals.
- **The writing window opens only after closing.** Closing is optional (VX-55), so a deal that nobody closes might never open the window.
- **The exchange computes reputation numbers.** Rejected: principle 6 and VX-41.
- **The closed-group label computed at the exchange.** It would work, but it moves judgment off the reader's node, and the overview puts exchange aggregates later.
- **Option C: reinstate an EEP on a signed "not received".** Rejected: it changes the commitment state machine and `eep::resolve`, and it lets a holder take a service and then get the EEP back. An issuer running modified software could skip the reinstatement anyway (D-RP-7).
- **Sealing by the parties.** Each party could first send the other a hash of its opinion over the deal's conversation, then the opinion. Rejected for v1: it needs a new conversation protocol and proofs at the exchange. The exchange is already trusted not to hide or drop records, so trusting it not to read opinions early adds little. It also lets the exchange publish on time when one party stays quiet.
- **Answering a contact question automatically by default.** Rejected: the overview says a contact chooses whether to answer and how much to show.

## Open questions

Each has a recommendation and a reason. The questions agreed with the owner on 2026-12-25 are recorded under [Decisions](#decisions). The owner answered questions 1 to 5 on 2026-12-26. Question 5 changed one agreed decision (D-RP-6). M08F slice F5 merged after those answers. Question 1 was reopened, and questions 6 and 7 were added; the owner answered all three the same day.

1. **The evidence record size cap.**
   Recommendation: G1 measures a real evidence record (a deal with 4 commitments, the receipt, the progress snapshot, the settlement records and 2 EEP versions) and sets the cap at twice that size, rounded up to a power of two, and never above 64 KiB.
   Reason: the task asks for a measured value. Twice the measured size leaves room for larger deals. A friend cuts its part of a forwarded read to 96 KiB by whole records, so a larger record could never be read through a friend.
   **Decided 2026-12-26, owner:** as recommended, with an upper bound of 128 KiB. **Reopened 2026-12-26:** M08F slice F5 merged after that answer. Its 96 KiB part per friend needs the upper bound lowered to 64 KiB. **Decided 2026-12-26, owner:** at most 64 KiB.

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

6. **Where evidence and opinion code lives, and the `exchange` WASM size limit.** (New, from the M08F close-out.)
   The `exchange` WASM is 2 813 438 bytes. That is over its last accepted stop (2 799 616 bytes), and the owner accepted it. M08F asks for a new limit before evidence and opinions add code to `exchange`.
   Options: (a) keep evidence and opinions in `exchange`; G1's plan measures the growth and the owner sets the new limit then; (b) a new eleventh service beside `exchange`.
   Recommendation: (a). Put the record checks in `roym_core`, so `transaction` and `exchange` share them.
   Reason: the home exchange is the `exchange` service's routing id, and forwarded reads use `exchange`'s friends and `call-all`. A separate service would need its own address, its own friend list and its own limits, which is much more code than it saves.
   **Decided 2026-12-26, owner:** as recommended.

7. **The opinion relay through a friend exchange.** (New, because F5 merged.)
   The overview (VX-52) lets a party send its opinion to its own exchange, which forwards it to the home exchange if the two are friends.
   Options: (a) no relay: each party sends its opinion to the home exchange directly; (b) build the relay as a new friend-only wire method, like `exchange.forward-want`.
   Recommendation: (a).
   Reason: any node can call the home exchange directly with `CallTarget::Service`, because the deal names its routing id. A relay adds a wire method and a relaying exchange that both parties must trust, and no case needs it. The pairing at the home exchange (the point of VX-52) holds either way.
   **Decided 2026-12-26, owner:** as recommended.

## Tasks

- [ ] G0: ADR-0032 and this document; every open question decided.
- [ ] G1: evidence at the home exchange. G1's plan first measures the `exchange` WASM growth, and the owner sets its new size limit ([open question 6](#open-questions)). The `category` field; the presentation extensions; the `evidence` record with its `not_received` field, the `response` and `withdrawal` records; the five exchange wire methods; credential labels; the Hub's "Publish the outcome" form with its "I did not receive this" checkboxes (RP-1 to RP-14, RP-32).
- [ ] G2: opinions. The `opinion` record, `exchange.write-opinion` and `.opinion-state`, the windows, the exchange drive's publishing, the Hub's write, reveal and revise screens, the translation hook point (RP-15 to RP-22).
- [ ] G3: contact questions over Conversation, one level. The question and answer cards, the `transaction` to `profile` edge, the limits and the `answer_contacts` setting (RP-23 to RP-25).
- [ ] G4: the standing card, the three-source view, the labels, and the forwarded reads; close-out (RP-26 to RP-31, RP-33 to RP-35).

[M08G task.md](../../milestones/M08G-reputation/task.md) is the source for the order of the slices.

## Decisions

The owner agreed these on 2026-12-25, in the discussion before this document was written.

- **D-RP-1. What an outcome is.** An outcome is exactly today's visible set. Every hidden field needs the other party's consent. Counterparty DIDs stay visible without consent. (ADR-0032, decisions 1 to 3.)
- **D-RP-2. No grant in v1.** The exchange refuses evidence with any disclosure. Presentations and forwards to a third person carry none. A grant inside the terms is the first design to try later. (ADR-0032, decision 4.)
- **D-RP-3. EEP records are shown whole**, and the `eep-issue` leak is stated. (ADR-0032, decision 5.)
- **D-RP-4. One visible top-level category per deal**, set by the node from the intent. (ADR-0032, decision 6.)
- **D-RP-5. Evidence and opinions only at the deal's home exchange**, one evidence record per party per agreement. "The exchange is the deal's home exchange" replaces "the subject must be listed on that exchange". The publisher need not be a member. A deal with no home exchange shows only in sources 1 and 2.
- **D-RP-6. The writing window** opens at formation and ends 14 days after the agreement became final, and never later than 180 days after formation. The rest follows the overview. Each party sends its opinion to the home exchange directly ([open question 7](#open-questions)). (Changed 2026-12-26 by [open question 5](#open-questions). The first agreed end, "14 days after final or after the last settlement record, whichever comes first", could close the window before the work was done.)
- **D-RP-7. "Not received" is evidence only:** a `not_received` field of the publisher's evidence record, for every commitment kind, on a commitment that is `claimed` or `ended-unconfirmed`. It changes no deal state and no EEP. Obligations option A stays. (Changed 2026-12-26, owner. The first agreed form was a separate signed record that marked the commitment contested and, for `eep-return`, led to reinstatement (option C). It changed the M08C state machine and `eep::resolve`, and it let a holder take a service and get the EEP back.)
- **D-RP-8. Source 1 in v1** is the standing card and records chosen by the participant, each labelled. Distinct counterparties, mutual pairs once. Sampling, inverse frequency, context keys and SynOrg advisories go to the backlog. The limits are stated.
- **D-RP-9. Cartels.** The closed-group label on the reader's node, from one batched read of at most 20 reviewer DIDs, plus mutual pairs once. A label, never a penalty. The co-op and single-exchange limits are stated.
- **D-RP-10. Contact questions.** Contacts are those added by hand. The subject is hidden as `sha256(salt ‖ subject_did)`; an honest contact checks it only against its own counterparties. First-hand records only, a cap per source, a rate limit, no answer is not a penalty. The brute-force weak point is stated.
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

## Close-out

- [ ] Every RP row has a test named in its row.
- [ ] Living docs updated, and listed in `living-docs-touched`: the integrated spec rule "Payment evidence is not a public listing field" (ADR-0032, decision 9), the requirements, the architecture, the developer guide, TERMINOLOGY (evidence record, opinion, writing window, resolution window, not received), the traceability matrix, AGENTS.md (the `exchange` wire table and the `transaction` edge to `profile`).
- [ ] ADR-0032 set to Accepted at G0.
- [ ] The design note rewritten (backlog, "`docs/reputation-design-note.md` still says provider and consumer").
- [ ] `demo:` filled: a story for publishing an outcome and the three-source view, decided at G1 planning.
