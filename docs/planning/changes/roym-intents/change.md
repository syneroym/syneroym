---
status: draft
living-docs-touched:
  - docs/TERMINOLOGY.md
  - docs/roym-integrated-experience-spec.md
  - docs/system-requirements-spec.md
  - docs/system-architecture.md
  - docs/developer-guide.md
  - docs/planning/traceability-matrix.md
  - docs/planning/deferred-backlog.md
demo:
  - crates/substrate/tests/e2e/demo/50-roym-deal.spec.ts
---
# Roym intents

*Reader: developers who plan and build M08D (intents and shop), and the project owner, who answers the questions under [Open questions](#open-questions).*

This change turns today's `listing` record into one **intent** record. An intent is an **offering** (what a participant gives) or a **want** (what a participant needs). An offering states its price and what it **accepts in return**. A want states what its author can **give in return**. After this change, a participant can save both kinds on their own node with no role switch, and the "Agree as listed" path reads its terms from the offering's in-return terms.

This is the **intents module** change document of the [Roym Value Exchange](../roym-value-exchange/change.md) (the overview). The overview gives the rules. This document gives the exact record, the names on the wire, the validation, the changes to "Agree as listed", and the bounds of the first `catalog` methods that other nodes can call. It is built in [M08D](../../milestones/M08D-intents-and-shop/task.md), together with the [shop](../roym-shop/change.md) change.

Terms used here:

- **Participant, resource, resource kind, offering, want, intent, enquiry, bid, quote author, counterparty, EEP:** see the overview, section "Terms". An **EEP** (earnest effort promise) is a signed promise to make an earnest effort to accept it against the issuer's own offerings. EEPs are built in M08E. In M08D an offering can only say "I accept EEPs", yes or no.
- **In-return terms:** what an intent takes or gives in return. An offering lists what it **accepts**. A want lists what its author can **give**. Each entry names one resource kind.
- **Price:** the value of what an offering gives, in one currency, as the **unit of account** (the currency used to state values). It is not the same as "accepts currency": an offering can state a price in rupees and accept only goods in return.
- **Agree as listed:** a counterparty's one action that agrees to an offering's own signed terms. See the [agreements](../roym-agreements/change.md) change, section "Agree as listed".
- **Complete terms:** an offering that states everything a quote needs, so it can be agreed as listed (AG-44).
- **Wire-reachable method:** a method that another node can call. Every other Roym method answers only local calls (`roym_core::admit::require_internal`).
- **Admit table:** a service's named list of wire-reachable methods, each with its rule (`WireRule::Open` or `WireRule::VerifiedOnly`). `directory` has one today.
- **Routing id:** the address that another node uses to call one service of a person's Roym app. A listing already carries the person's `conversation_address`, which is the routing id of their `conversation` service.
- **Variant:** one buyable version of an offering, such as size M. Defined in the [shop](../roym-shop/change.md) change.
- SynApp, SynOrg, substrate: see [TERMINOLOGY.md](../../../TERMINOLOGY.md).

## Problem

Roym has one published intent today: the `listing`. It says what a participant gives and how they want to be paid. Three things are missing for the Value Exchange:

1. **Payment is always in a currency.** A listing has one `PaymentTerms` block ([`listing.rs:77`](../../../../crates/roym_core/src/listing.rs#L77)): a currency, a price model, an amount, payment methods and a payee. A teacher cannot say "I also take rice or EEPs". The overview says `PaymentTerms` becomes a list of accepted resource kinds, and M08C's quote builder already lets a quote hold any mix of resources. Only the offering cannot say it.
2. **There is no want.** A participant cannot write down what they need, with what they can give for it. M08F publishes wants and matches them. It needs the record first.
3. **The names are only about offerings.** The record type is `listing`, the methods are `listing.*`, and `listing_id` appears in `transaction`, `directory`, `scheduling`, the Hub, `roymctl`, the parity harness and the backup bundle (about 170 files). The agreements change reserved `intent_id` for the bid path (`Answers::Want`, [`deal.rs:198`](../../../../crates/roym_core/src/deal.rs#L198)) and says `listing_id` and `as_listed` "are renamed in place when M08D renames listings to intents". The same names are also used by every later M8 change, so they must be settled once, now.

Two more needs come from the shop change. Other nodes must be able to read a shop's offerings, images and links from the owner's node. Today every `catalog` method answers only local calls ([`app.rs:68`](../../../../crates/roym_catalog/src/app.rs#L68)). This document sets the bounds of the first wire-reachable `catalog` methods. The shop change defines what each method does.

## What a participant can do after this change

- Save an offering that states its price and what it accepts in return: currency (with payment methods and a payee), EEPs (yes or no), and goods or services (by category).
- Save a want: what they need (categories, description, optional required attribute values), a rough area, a time window, a close time, what they can give in return, and an optional budget. In M08D a want stays on their own node. Publishing and matching come in M08F.
- Hold offerings and wants under one identity, with no role switch.
- Tap "Agree as listed" on an offering that accepts currency, as today. The quote form fills from the offering's price and in-return terms.
- Let other nodes read their shop (images, record links, browse) through a small, named set of read-only methods. Nothing else on their `catalog` is reachable from the network.

## Scope and non-goals

- In scope:
  - The names of the record, its id, its methods and its error codes, for every service, the Hub and `roymctl` ([Q1](#open-questions), [Q2](#open-questions)).
  - The intent record: its `kind`, the fields of each kind, and their validation.
  - The price and the `accepts` list of an offering. The `gives` list and the budget of a want (IM-1, IM-2).
  - Which offerings have complete terms for agree as listed, and how `terms_from_listing` changes (AG-44). Where `not_limited` lives (AG-45).
  - How a chosen variant becomes deal terms (the variant part of AG-44; the variant record itself is SH-7 in the shop change).
  - Author translations for the service lists (`includes`, `excludes`, `prerequisites`) (backlog row "Listing service lists have no author translation").
  - The admit table of `catalog` and its bounds (M08D task.md, W3).
  - The routing id that lets another node reach the owner's `catalog` ([Q6](#open-questions)).
  - The image limits that the owner set on 2026-11-30 (recorded here; the shop change owns the image criteria).
- Not in scope:
  - Publishing wants, bids, the exchange, matching, standing wants and notifications (M08F, [intent matching](../roym-intent-matching/change.md)).
  - EEPs as a resource beyond the yes-or-no flag in `accepts` and `gives` (M08E, M08H).
  - Agree as listed for offerings priced per hour, per unit, by quote, before tax, or done at the receiver's address (owner answer 2026-11-30, M08D task.md section 6, question 2; target TBD).
  - Choosing a slot before "Agree as listed" (owner answer 2026-11-30, question 1; target TBD).
  - Agree as listed with anything other than currency in return ([Q3](#open-questions)).
  - Images, attributes, variants, the storefront, record links and the browse query themselves. They are in the [shop](../roym-shop/change.md) change.
  - More than one currency in one agreement (overview non-goal).
  - Compatibility with older nodes. The product is not released. Records change in place, with no migration.

## Acceptance criteria

The names in these rows are the ones the owner chose for [Q1](#open-questions) (2026-11-30).

| ID | Criterion | Test |
| --- | --- | --- |
| **Names** | | |
| IN-1 | No Roym record type, method name, wire field, error code, id prefix or card label names the record "listing". The record type is `intent`, its id field is `intent_id` with the prefix `int_`, and its methods are `intent.*`. The act "agree as listed" keeps its name (`as_listed`, `can_agree_as_listed`). A test lists every name and fails on the old word. | |
| IN-2 | The rename changes no behaviour. The parity harness, `method_contract` and the e2e and demo stories pass with only names changed, in a PR that contains nothing else. | |
| **The intent record** | | |
| IN-3 | An intent has `kind` `offer` or `want`. One identity can hold intents of both kinds on one node, with no role switch (VX-1). `intent.set` refuses a field that the kind does not allow (see [The fields of each kind](#the-fields-of-each-kind)) with `field-not-for-kind` and the field name. | |
| IN-4 | An offering states an optional `price` and an optional `accepts` list. `accepts` holds 1 to 3 entries, at most one of each kind (`currency`, `eep`, `goods-or-service`). The `currency` entry names the price's currency and carries the payment methods and the payee. A `goods-or-service` entry names 1 to 8 category codes. An offering with a `currency` entry needs a `price`. Each refusal has its own code. | |
| IN-5 | A want carries 1 to 8 categories, a description, optional required attribute values, one approximate area, a time window, a close time, a `gives` list and an optional budget. The area, the time window and the close time follow the limits of [Q8](#open-questions). A want has no address field, no price, no variants and no as-listed fields (IM-2 and VX-4 for the record). | |
| IN-6 | A want stays on its owner's node. `directory.publish` refuses a want with `want-not-published`. `directory.publish-to-source` refuses it before it calls out. No wire-reachable `catalog` method returns a want. | |
| **Agree as listed** | | |
| IN-7 | An offering has complete terms only when it has a fixed price, tax included, a `currency` entry in `accepts` with a payee, and `deal_terms`, and its other fields pass today's rules. With no `currency` entry, `terms_from_offering` refuses with `no-currency-accepted`, and the directory hit carries `can_agree_as_listed: false`. Other entries in `accepts` never change the built terms ([Q3](#open-questions)). | |
| IN-8 | `terms_from_offering` builds the same terms as today's `terms_from_listing` for an offering whose `price` and `currency` entry hold today's `PaymentTerms` values. The counterparty commitment takes `payee` and `methods` from the `currency` entry. Both nodes build and compare as today (AG-44). | |
| IN-9 | `acceptance`, `not_limited`, `instant_cap` and `deal_terms` stay on the offering and keep today's rules (AG-45). `intent.set` refuses them on a want. `not_limited` is set for the whole offering ([Q4](#open-questions)). | |
| IN-10 | An enquiry with `as_listed` that names a want is refused (`not-an-offering`), and `quote.from-offering` refuses a want. | |
| IN-11 | For an offering with variants, `as_listed.variant` must name one variant of the stored version (`variant-required`, `variant-unknown`). For an offering without variants it must be absent (`variant-not-offered`). The built terms take the variant's price as both declared values, and the scope names the variant's attribute values. Both nodes build and compare as before (the variant part of AG-44). | |
| **Clients** | | |
| IN-12 | The Hub's quote form fills the currency and the amount from the offering's `price`, and the payee and the payment methods from its `currency` entry, in the order of AG-48. The listing editor shows and edits `accepts`. | |
| IN-13 | A service list item (`includes`, `excludes`, `prerequisites`) has an author translation in each of the offering's translation languages. `intent.set` refuses a translation whose lists do not have the same number of items as the original (`service-list-translation`). | |
| **Wire reach of `catalog`** | | |
| IN-14 | `catalog` has an admit table. Only the methods in it answer a call from another node. Every other `catalog` method answers `-32013` off the node. A test probes every `catalog` method off the node and checks the answer against the table. | |
| IN-15 | A method in the admit table only reads. It answers only from the current version of an active offering, or the current storefront, of this node's owner. It never returns a want, a draft, a withdrawn or older version, the history, the limits, the settings or the signing state. An image read answers only for a hash that such a record names. Each method has the size caps in [The admit table of `catalog`](#the-admit-table-of-catalog). Each ignores unknown input fields (OF-18). | |
| IN-16 | Every offering and every storefront carries `shop_address`, the routing id of the owner's `catalog`, under the owner's signature. `intent.set` fills it, as it fills `conversation_address` today ([Q6](#open-questions)). | |
| **Storage** | | |
| IN-17 | The stored shapes change in place. `SCHEMA_VERSION` of `catalog` goes from 5 to 6, and of each other service whose stored shapes change. A backup bundle of the old version is refused. No migration code is written. | |

### Criteria of other change docs that this change builds

Each criterion stays in the document that defines it. Its test column there says "Through IN-n" for the part built here.

| Criterion | Owner doc | Part built through this doc | Part built elsewhere |
| --- | --- | --- | --- |
| VX-1 | overview | IN-3 | — |
| VX-4 | overview | the record: IN-5 (no address, approximate area) | the public want: M08F |
| IM-1 | intent matching | IN-4 (`accepts`), IN-5 (`gives`, budget) | — |
| IM-2 | intent matching | IN-5 (the record and its validation) | publishing and matching: M08F |
| AG-44 | agreements | IN-7, IN-8 (D1), IN-11 (D3a) | the actions on the offering page: SH-16 (D5) |
| AG-45 | agreements | IN-9 | — |
| AG-48 | agreements | IN-12 | — |
| SH-3, SH-12, SH-14 (the wire path) | shop | the admit table and its bounds: IN-14, IN-15, IN-16 | what each method returns: the shop change |
| SH-7 | shop | how a variant becomes deal terms: IN-11 | the variant record: the shop change |

The shop change owns every `SH-*` criterion. This document owns the gate that the shop's wire methods pass through, and the intent record that the shop's fields are added to. When a slice changes both, the slice plan names both documents.

## Design

### Facts checked in the code

Checked on `main` at `b953571e` (2026-11-30).

- `ListingPayload` is at [`listing.rs:187`](../../../../crates/roym_core/src/listing.rs#L187). It has `payment: Option<PaymentTerms>` ([`:77`](../../../../crates/roym_core/src/listing.rs#L77)), `product`, `service`, `location`, `relationship`, `service_record`, `extension`, `booking`, and the four as-listed fields `acceptance`, `not_limited`, `instant_cap` and `deal_terms` ([`:230`](../../../../crates/roym_core/src/listing.rs#L230) to [`:243`](../../../../crates/roym_core/src/listing.rs#L243)). It has no kind field.
- The record type is registered as `("listing", 1)` ([`record.rs:20`](../../../../crates/roym_core/src/record.rs#L20)), with `RECORD_LISTING` at [`:38`](../../../../crates/roym_core/src/record.rs#L38). The id is `derive_listing_id(issuer, slug)` ([`listing.rs:501`](../../../../crates/roym_core/src/listing.rs#L501)) with the prefix `lst_` ([`:49`](../../../../crates/roym_core/src/listing.rs#L49)). Slot ids are derived from the listing id ([`derive_slot_id`, `:508`](../../../../crates/roym_core/src/listing.rs#L508)), and the scheduling extension's `details` carry `listing_id` ([`extension/check.rs:274`](../../../../crates/roym_core/src/extension/check.rs#L274)).
- `ListingTranslation` ([`:179`](../../../../crates/roym_core/src/listing.rs#L179)) translates the title and the summary only. `ServiceDetail` ([`:114`](../../../../crates/roym_core/src/listing.rs#L114)) holds the three lists as plain strings.
- The refusals of agree as listed are in `ready` ([`listing/as_listed.rs:124`](../../../../crates/roym_core/src/listing/as_listed.rs#L124)): not active, no fixed price, tax not included, at the receiver's address, no `deal_terms`, unknown extension. The instant rule is in `validate_as_listed` ([`:161`](../../../../crates/roym_core/src/listing/as_listed.rs#L161)). `terms_from_listing` is at [`as_listed.rs:105`](../../../../crates/roym_core/src/as_listed.rs#L105); its counterparty commitment takes `payee`, `methods` and `fees_minor` from `PaymentTerms` ([`:210`](../../../../crates/roym_core/src/as_listed.rs#L210)).
- `AsListed` ([`as_listed.rs:37`](../../../../crates/roym_core/src/as_listed.rs#L37)) has `record_id`, `slot` (a `SlotChoice` with `slot_id` and `window`), a reserved `variant` ([`:45`](../../../../crates/roym_core/src/as_listed.rs#L45)) that `validate` refuses ([`:66`](../../../../crates/roym_core/src/as_listed.rs#L66)), and `valid_until_secs`.
- `Answers::Want` already exists in code as `{ intent_id, version: u32 }` ([`deal.rs:198`](../../../../crates/roym_core/src/deal.rs#L198)). An intent has no version counter. Its versions are envelopes, each with its own `record_id`, linked by `supersedes` ([Q7](#open-questions)).
- The `catalog` methods are listed in [`roym_catalog/src/api.rs:27`](../../../../crates/roym_catalog/src/api.rs#L27) to `:39`. (M08D task.md section 2 points at `roym_core/src/method/catalog.rs`, which holds only the shared input and output types.) `catalog` is deployed `visibility = "public"` ([`roym.toml:64`](../../../../crates/roym_core/app/roym.toml#L64)), but every call passes `admit::require_internal` first ([`app.rs:68`](../../../../crates/roym_catalog/src/app.rs#L68)). `SCHEMA_VERSION` is 5 ([`app.rs:25`](../../../../crates/roym_catalog/src/app.rs#L25)).
- `directory` admits off-node calls through `admit::admit` with its table `WIRE_REACHABLE` ([`roym_directory/src/api.rs:35`](../../../../crates/roym_directory/src/api.rs#L35), used at [`app.rs:218`](../../../../crates/roym_directory/src/app.rs#L218)). `admit` and `WireRule` are in [`roym_core/src/admit.rs:35`](../../../../crates/roym_core/src/admit.rs#L35) and [`:66`](../../../../crates/roym_core/src/admit.rs#L66).
- `directory.publish` verifies the envelope and refuses only a draft ([`publication_ops.rs:252`](../../../../crates/roym_directory/src/app/publication_ops.rs#L252)). It would accept a want today, if a want could be signed.
- The federated query library computes `can_agree_as_listed` with `as_listed_ready` ([`roym_federated_query/src/verify.rs:131`](../../../../crates/roym_federated_query/src/verify.rs#L131)). A search reply is capped at 2 MiB ([`gather.rs:23`](../../../../crates/roym_federated_query/src/gather.rs#L23)). An RPC frame is capped at 16 MiB ([`rpc/src/framing.rs:20`](../../../../crates/rpc/src/framing.rs#L20)).
- The blob store host API is `AppBlobStore` ([`app_host/src/lib.rs:272`](../../../../crates/app_host/src/lib.rs#L272)): `put_blob` returns a hash, `get_blob` reads by hash. `catalog` already imports `syneroym:blob-store` ([`roym_catalog/Cargo.toml`](../../../../crates/roym_catalog/Cargo.toml)). Which hash algorithm it uses is `unverified`; D2 checks it before the image reference names it.
- The Hub's quote form reads `listing.payment` ([`quote_form/defaults.ts:74`](../../../../crates/roym_web/ui/src/quote_form/defaults.ts#L74)). The listing editor is `crates/roym_web/ui/src/listings/editor.ts`.
- The profile's `conversation_address` is "the routing service id `open-direct` takes" ([`person.rs:37`](../../../../crates/roym_core/src/person.rs#L37)). How a service learns its own routing id, and whether a `catalog` routing id can be derived from the same source, is `unverified`. D2 checks it ([Q6](#open-questions)).

### Names

As decided for [Q1](#open-questions) and [Q2](#open-questions). Developer names follow the overview's terms. The Hub keeps the words people already see.

| Today | After | Where |
| --- | --- | --- |
| record type `listing` | `intent` | `record.rs`, record forward (`FW-*`), backup bundle |
| `listing_id`, prefix `lst_` | `intent_id`, prefix `int_` | every record, method, row and test that names it; `DealTerms.listing_id` (a hidden field); the enquiry; `SearchHit`; the scheduling `details` |
| `listing.ping`, `.set`, `.withdraw`, `.get`, `.list`, `.history`, `.verify`, `.limits`, `.set-limits` | `intent.ping`, `.set`, `.withdraw`, `.get`, `.list`, `.history`, `.verify`, `.limits`, `.set-limits` | `catalog` |
| — | `shop.image`, `shop.resolve`, `shop.browse` | the wire-reachable reads of `catalog` (D2, D3b, D4). The prefix marks every method that another node can call. |
| `quote.from-listing` | `quote.from-offering` | `transaction` |
| `terms_from_listing`, `as_listed_ready` | `terms_from_offering`, `as_listed_ready` | `roym_core` |
| `ListingPayload`, `ListingStatus`, `ListingError`, `ListingVerdict`, `ListingTranslation`, `ListingDealTerms` | `IntentPayload`, `IntentStatus`, `IntentError`, `IntentVerdict`, `IntentTranslation`, `OfferingDealTerms` | `roym_core` Rust types |
| `PaymentTerms` | `Price` and `Accepts` (below) | `roym_core` |
| error `listing-not-active` | `offering-not-active` | `NotComplete` codes |
| `as_listed`, `can_agree_as_listed`, `AsListed` | unchanged | "Agree as listed" is the name of the act a person does, and the Hub button says it |
| Hub words "listing", "listing owner" | unchanged ([Q2](#open-questions)); a want is "want" | Hub, user docs, `TERMINOLOGY.md` |

`directory` keeps its own method names. It becomes `exchange` and `membership` in M08F, which renames it then.

### The intent record

Record type `intent`, version 1. One current version per `intent_id`, as today: an edit is a new envelope with `supersedes`. The product is not released, so the version number stays 1 and nothing is migrated.

```text
IntentPayload {
  intent_id:            "int_…"   // content_digest("int_", {issuer, slug}), as today
  kind:                 offer | want
  slug, title, summary, lang, translations, categories, status   // as today
  conversation_address: string    // as today
  shop_address:         string    // new, IN-16; offerings only (Q6)

  // offerings only
  price:        Price?
  accepts:      [AcceptEntry]     // 0 or 1..3
  extension, booking, product, service, location, relationship, service_record   // as today
  acceptance, not_limited, instant_cap, deal_terms                               // as today

  // wants only
  want:         WantTerms?
}
```

The shop change adds `images`, `attributes`, `variants` and `links` to offerings in D2, D3a and D3b. Each slice adds its field to this table in its plan.

#### The fields of each kind

| Field | `offer` | `want` |
| --- | --- | --- |
| `slug`, `title`, `summary`, `lang`, `translations`, `categories`, `status`, `conversation_address` | yes | yes (`categories` required, 1 to 8) |
| `shop_address` | yes | no |
| `price`, `accepts`, `extension`, `booking`, `product`, `service`, `location`, `relationship`, `service_record` | yes | no |
| `acceptance`, `not_limited`, `instant_cap`, `deal_terms` | yes | no |
| `images`, `attributes`, `variants`, `links` (shop change) | yes | `attributes` only, as required values (IM-2) |
| `want` | no | yes, required |

A field that the kind does not allow is refused with `field-not-for-kind` and the field name in `error.data.field` (IN-3). This is one check over the table, so a field added later must name its kinds.

#### Price and in-return terms

`PaymentTerms` mixes two things: the price (the value of what is given, in the unit of account) and how the owner is paid in currency. The overview names both: "its price in the unit of account, and what it accepts in return". So the record splits them.

```text
Price {
  currency:     ISO 4217, a code money::currency_minor_exponent knows
  model:        fixed | per-hour | per-unit | quote-only     // as today
  amount_minor: i64?        // absent only for quote-only, as today
  tax_included: bool        // as today
  fees_minor:   i64?        // as today
}

AcceptEntry =
  | { kind: "currency", methods: [code], payee: string }       // methods 0..16, payee 1..256 bytes
  | { kind: "eep" }                                            // yes or no; the rest is M08E
  | { kind: "goods-or-service", categories: [code] }           // 1..8 category codes
```

Rules (IN-4):

- `accepts` is absent, or holds 1 to 3 entries with at most one entry of each kind (`accepts-duplicate-kind`).
- A `currency` entry needs a `price` (`price-required`), and its currency is the price's currency. The entry does not repeat the currency, so the two cannot differ. One currency per agreement is an overview rule, and an offering that accepts two currencies would need two prices.
- `payee` and `methods` move from `PaymentTerms` to the `currency` entry with today's limits ([`listing.rs:39`](../../../../crates/roym_core/src/listing.rs#L39) to `:41`). The rule on `payee` stays: it is a free string, and it becomes binding only inside an `agreement-receipt`.
- `fees_minor` stays on the price, because it is part of what the counterparty pays, whatever kind they pay with.
- An offering with a price and no `accepts` is allowed. It says "ask me". It cannot be agreed as listed (IN-7).
- An offering that names an extension still needs a price, as today (`payment-required` becomes `price-required`).
- The `eep` entry has no fields in M08D. Which issuers and how much are agreed in the quote (overview, "Resources and intents"). The obligations change may add fields in M08E.
- A `goods-or-service` entry names category codes from the taxonomy, checked by shape only, as `categories` are today. IM-4 (a child category counts as its parent) is applied by matching in M08F, not here.

Rejected: keeping `PaymentTerms` and adding a second list for non-currency kinds (two places say what the owner accepts, and a client must read both); one price per accepted kind ("₹500 or 2 kg of rice") (it makes every offering a price table, and a declared value in a quote already says what each side gives).

#### The want

```text
WantTerms {
  description:  LocalText           // what is needed; required; 4096 bytes
  required_attributes: [AttributeValue]   // 0..16; shape from the shop change (SH-6)
  area:         Area                // one; approximate (Q8)
  window:       TimeWindow          // when it is needed (Q8)
  closes_at_secs: u64               // after this, no bid is taken (Q8)
  gives:        [GiveEntry]         // 1..3, at most one per kind
  budget:       { currency, max_minor }?   // optional
}

GiveEntry =
  | { kind: "currency", methods: [code] }        // no payee: the wanter pays
  | { kind: "eep" }
  | { kind: "goods-or-service", categories: [code] }
```

Rules (IN-5):

- `gives` has the shape of `accepts`, without `payee`, so M08F's in-return check compares the two lists entry by entry (IM-3, IM-4).
- `budget` names one currency. M08F compares it only with an offering's price in the same currency (IM-3).
- A want never holds an address. It holds one `Area`, which must be approximate by the rule of [Q8](#open-questions). The exact address is shared only inside a conversation, as today (VX-4).
- `description` is a `LocalText`, as in the agreements change, so a want's text has a language tag and author translations in one value. The title and summary of the common fields still use `lang` and `translations`, as offerings do.
- A want's `status` is `draft`, `active` or `withdrawn`, as for an offering. In M08D only the owner's own node reads it.
- `required_attributes` is checked by shape in D1 and by type in D3a, when attribute values exist (SH-6).

**A want stays on the owner's node in M08D** (IN-6). Three places refuse it:

1. `directory.publish` refuses an envelope of kind `want` with `want-not-published`, before it stores anything. Without this, a directory would accept a want today, because it checks only that the record verifies and is not a draft.
2. `directory.publish-to-source` refuses it before it calls out, so the person gets a clear error with no network call.
3. No `shop.*` method returns a want (IN-15).

M08F removes the first two refusals when the exchange takes wants.

### Agree as listed with intents

The flow, the driver, the consent and the build-and-compare check stay as the agreements change defines them. Only the inputs change.

**Complete terms** (IN-7). `ready` keeps its checks and adds one:

- not active → `offering-not-active`;
- no `price`, a price model other than `fixed`, or no amount → `price-not-fixed`;
- `tax_included: false` → `tax-not-included`;
- **no `currency` entry in `accepts`, or a `currency` entry with an empty payee → `no-currency-accepted`** (new);
- at the receiver's address → `at-receiver`;
- no `deal_terms` → `no-deal-terms`;
- an unknown extension → `extension-unknown`.

Today an empty payee gives `price-not-fixed` (`fixed_payment`, [`listing/as_listed.rs:146`](../../../../crates/roym_core/src/listing/as_listed.rs#L146)). It moves to `no-currency-accepted`, because the payee now lives on the currency entry.

**The mapping** (IN-8). Only these rows of the agreements change's mapping table change:

| Field | Before | After |
| --- | --- | --- |
| `currency` | `payment.currency` | `price.currency` |
| `listing_id` | `listing_id` | `intent_id` |
| `c1.declared_value_minor`, `c2.declared_value_minor` | `payment.amount_minor` | `price.amount_minor`, or the chosen variant's price (IN-11) |
| `c2.payee`, `c2.payment_methods` | `payment.payee`, `payment.methods` | the `currency` entry's `payee` and `methods` |
| `c2.fees_minor` | `payment.fees_minor` | `price.fees_minor` |

Every other row is unchanged. The `eep` and `goods-or-service` entries never enter the built terms ([Q3](#open-questions)). A person who wants to pay with them uses "Ask", and the quote author writes those commitments, as today.

**Kind.** `terms_from_offering` takes an `IntentPayload` and refuses a want with `not-an-offering`. `AsListed::validate` and `quote.from-offering` refuse it too (IN-10). A want is never agreed as listed: its answer is a bid (M08F).

**The as-listed fields stay where they are** (IN-9). `acceptance`, `not_limited`, `instant_cap` and `deal_terms` are already on the listing record. The record becomes the intent record in place, so nothing moves. `not_limited` stays one value for the whole offering ([Q4](#open-questions)). An owner with a variant that can run out keeps the offering `confirm-first`.

**Variants** (IN-11, built in D3a). The shop change defines the variant record (SH-7). This document defines only how a variant becomes deal terms:

- Each variant has a `variant_id`, stable across versions of the offering, `[a-z0-9-]`, 1 to 32 characters, unique in the offering. The shop change confirms the shape in its D3a plan.
- `AsListed.variant` is no longer refused. For an offering with variants it is required (`variant-required`) and must name a variant of the stored version (`variant-unknown`). For an offering with no variants it must be absent (`variant-not-offered`).
- The built terms take the variant's price as both declared values. The variant's price uses the offering's `price.currency`, `tax_included` and `fees_minor`; only the amount differs.
- The scope's text is the offering title followed by the variant's attribute labels in the offering's language, for example `"Cotton kurta — size M"`, and the same rule for each translation. The exact join text is fixed in the D3a plan and is part of the contract, because both nodes must build the same value.
- D3a also reconsiders the two-node as-listed test and parity scenario 255 (backlog row). Its plan says whether it builds them.

### Service list translations

`IntentTranslation` gains three optional lists, `includes`, `excludes` and `prerequisites` (IN-13). A translation's list has the same number of items as the original's, in the same order, so a client can show item n in any language. A translation may leave a list out, and the client then shows the original items. Limits are today's (32 items, 128 bytes each).

Rejected: one `LocalText` per item. It allows a different set of languages per item, which the record's one translation list does not allow, and it makes `ServiceDetail` larger for every listing with no translations.

### Where intents live and travel

| Place | Change |
| --- | --- |
| `catalog` storage | The collections `listings` and `listing_history` become `intents` and `intent_history`, with an index on `kind`. `intent.list` takes an optional `kind` filter. `SCHEMA_VERSION` 5 → 6 (IN-17). |
| `catalog` backup bundle | The same shapes. A bundle of version 5 is refused, as today for an older version. |
| `directory` | Stores and indexes offerings only (IN-6). `SearchHit.listing_id` becomes `intent_id`. Its stored rows name `intent_id`, so its schema version goes up too. |
| federated query library | `MergedHit` names `intent_id`. `can_agree_as_listed` uses the new `ready`. |
| `transaction` | The enquiry's `listing_id`, `DealTerms.listing_id`, `quote.from-offering`, the as-listed rows. `SCHEMA_VERSION` goes up. |
| `scheduling` | `details.data.listing_id` becomes `intent_id`. `derive_slot_id` takes the intent id, so every slot id changes value. Development nodes start empty. |
| `conversation` | A record forward of type `intent` (FW-*). The receiver checks it with `intent.verify`. |
| Hub | Every call, card and screen that names the old names. The editor edits `price` and `accepts`. A want editor is not built in M08D: the Hub shows wants only in M08F. `intent.set` with `kind: want` is reached by tests and `roymctl` only. |
| `roymctl` | `roymctl roym transaction` uses the new names. `roymctl roym browse` (SH-15, D4) is the first command that reads intents. |
| parity harness, `method_contract`, `method_shapes/` | renamed, and the new fields added; new rows for each refusal code. |

### The admit table of `catalog`

The owner chose a named admit table on `catalog` (M08D task.md section 6, question 5), as `directory` has. `invoke` changes from `require_internal` to `admit::admit(host, api::WIRE_REACHABLE, &req.method)`. The shop change defines what each method returns. This section gives the bounds that every method in the table must keep (IN-14, IN-15).

| Method | Rule | Added in | Answer cap |
| --- | --- | --- | --- |
| `shop.image` | `Open` | D2 | one image or one thumbnail per call; at most 3 MiB of JSON (a 2 MB image in base64 is about 2.7 MB) |
| `shop.resolve` | `Open` | D3b | one record envelope per call; at most 256 KiB |
| `shop.browse` | `Open` | D4 | page size at most 50; at most 2 MiB, the same cap as a search reply |

`Open` admits any caller, as `directory.search` does. A shop reads only what the owner publishes on purpose, so asking for an identity adds nothing. `VerifiedOnly` is kept for a method that writes, and the table has none.

Bounds:

- **Read only.** No method in the table writes a row, calls another service, or calls another node. So a stranger's call costs one read of the owner's own store.
- **Only current, active offerings and the current storefront.** Each answer is built from the current version of an offering with `kind: offer` and `status: active`, or the current `storefront` record (D3b). Drafts, withdrawn and older versions, wants, `intent_history`, publication limits, settings and signing state are never read by these methods ([Q5](#open-questions)).
- **Images only by reference.** `shop.image` answers only for a hash that the current version of an active offering, or the current storefront, names as an image or a thumbnail. Any other hash, even one in the blob store, answers `not-found`. So the blob store is never a general read path.
- **Unknown fields are ignored.** As every wire-reachable method (OF-18), so a newer node can call an older one.
- **No new deploy visibility.** `catalog` is already `public`. It holds no `mailbox_methods`, and none of these methods is mailbox-eligible: a read is useless after a delay.
- **Rate.** No per-caller limit in M08D, as for `directory.search`. The answer caps bound the cost of one call. A backlog row records the missing limit.

Every other `catalog` method stays local-only and answers `-32013` off the node, with the same message as today. A test probes each method of the table and each method outside it from a verified and an anonymous caller (IN-14), as `every_method_answers_off_the_node_as_its_wire_rule_says` does for `directory`.

### How another node finds the shop

A wire call needs the routing id of the owner's `catalog`. A record link (`roym:<owner-did>/<record-type>/<record-id>`, shop change SH-10) names the owner's master DID, which is a person, not a service. A directory hit names the offering's `conversation_address`, which reaches `conversation`, not `catalog`. So today nothing tells another node where the shop is.

Owner decision ([Q6](#open-questions), 2026-11-30): every offering and every storefront carries `shop_address`, the routing id of the owner's `catalog`, signed with the rest of the record (IN-16). `intent.set` fills it, as it fills `conversation_address` from the profile today. The record link stays address-free, as the shop change says. A client that holds a link resolves it through the `shop_address` of the record that holds the link, or through a directory that holds the target record. How `catalog` learns its own routing id is `unverified`; D2 checks it first, because `shop.image` is the first method that needs it.

### Image limits

Recorded from the owner's answer of 2026-11-30 (M08D task.md section 6, question 3). The shop change owns the criteria (SH-1, SH-2, SH-4).

| Limit | Value |
| --- | --- |
| Images per offering | 8 |
| Bytes per image | 2 MB (2,000,000 bytes) |
| Bytes per thumbnail | 32 KB (32,768 bytes) |
| Thumbnails per offering at a directory | 1 (the first image) |
| Per-member byte cap at a directory | none; the directory's existing publication limits bound its storage |

### Size of the components

The M08B rule applies to every slice (M08D task.md, section 1). The rename (D1a) adds no code and should change no component size by more than a few KB. D1b adds the want validation and the kind table to `roym_core`, which every Roym component links. It counts as new record code (limit 15%).

## Differences from the overview and sibling changes

Each row is a statement in another document that this document changes. The last column names the document that is updated, and when.

| Rule there | This document | Why | Updated |
| --- | --- | --- | --- |
| Overview: `PaymentTerms` "becomes this list of accepted resource kinds" | The price stays a block of its own (`Price`). Only the payment methods and the payee move into the `currency` entry of `accepts`. | The overview also says an offering has "its price in the unit of account". A mixed offering still needs a price. | Overview, "Resources and intents", at D1 close-out. |
| Overview M08D task: "The instant or confirm-first mode moves into the intent record" | Nothing moves. M08C already put the four fields on the listing, which becomes the intent record in place. | The code changed after the overview was written. | Overview, Tasks, at D5. |
| Agreements, "Where other changes connect": "the listing's `acceptance` and `not_limited` fields move into the intent record" | Nothing moves (as above). `listing_id` becomes `intent_id`; `as_listed` keeps its name ([Q1](#open-questions)). | "Agree as listed" names the act, which stays. | Agreements Deviations, at D1. |
| Agreements and `deal.rs:198`: `Answers::Want { intent_id, version: u32 }` | `{ intent_id, record_id }` ([Q7](#open-questions)). | An intent has no version counter. Its versions are record ids, as `AsListed.record_id` already uses. | Agreements Deviations and the code, at D1. |
| Intent matching IM-1: an offering's currency entry has "payment method codes" | It also carries the payee. A want's currency entry has no payee. | The payee was on `PaymentTerms` and must go somewhere. | Intent matching, IM-1, at D1. |
| Intent matching, "Why not `catalog`": "`catalog` is local-only today … making it `public` would put its mailbox and a wire path on the network" | `catalog` is already deployed `public`. The gate is the admit check, and no method is mailbox-eligible. M08D opens three read-only methods through an admit table, and still no mailbox. The argument for a separate `inbox` service stays: `notify` writes, and these methods only read. | Checked in the code. | Intent matching, at D2. |
| Shop: "the Roym services do not import the `blob-store` interface today" | They all import it, and the native build has `AppBlobStore`. No service calls it yet. | Checked in the code. | Shop Deviations, at D2. |
| Shop: a record link "carries no host or address. Resolution uses the normal discovery path." | The link stays address-free. The records carry `shop_address` ([Q6](#open-questions)), because no discovery path maps a person's DID to their `catalog`. | A wire call needs a service routing id. | Shop, "Record links", at D3b. |
| M08D task.md, section 2: the `catalog` methods are at `roym_core/src/method/catalog.rs:27` to `:39` | They are at `roym_catalog/src/api.rs:27` to `:39`. | Line reference. | M08D task.md. Done (D0). |
| Message forwarding: a record forward carries "a `listing`, a `profile` or a `quote`" | an `intent`, a `profile` or a `quote` | The rename. | Forwarding change and `TERMINOLOGY.md`, at D1. |
| Extensions: the scheduling `details` hold `listing_id` | `intent_id`; slot ids change value | The rename. | Extensions change, at D1. |

## Rejected options

- **Two record types, `offering` and `want`.** The overview asks for one intent record with a kind field. Two types would double the verify path, the record forward, the backup sections and the directory projection, and M08F's matching would read two shapes.
- **Keeping the name `listing` on the wire.** It names only offerings, so a want would be a "listing of kind want". The agreements change already reserved `intent_id`. Renaming later would also rename everything M08E to M08H add.
- **Renaming "agree as listed" too.** It is the name of the person's action and the Hub's button. "As listed" stays plain English for an offering.
- **A separate `shop` service** for the wire reads. Owner answer 2026-11-30: it would need its own copy of the offerings.
- **A new deploy visibility** for `catalog`. It is already `public`. The admit table is the gate.
- **Publishing wants to a directory in M08D.** Owner answer in M08D task.md: wants are published in M08F, with the exchange.
- **Letting agree as listed build EEP or goods commitments** in M08D. EEPs do not exist until M08E, and goods in return need a description and a value that the offering cannot state for the counterparty ([Q3](#open-questions)).

## Open questions

The owner answered all eight on 2026-11-30 and accepted every recommendation. The answers are in [Decisions](#decisions). The design above follows them. The options stay here as the record of what was weighed.

1. **The names on the wire** (D0's main question, M08D task.md slice D0).
   - (a) The record type, its id and its methods become `intent`, `intent_id` (`int_`) and `intent.*`. `quote.from-listing` becomes `quote.from-offering`. The wire-reachable reads are `shop.*`. "As listed" keeps its name everywhere. The full table is in [Names](#names).
   - (b) As (a), but methods named by kind: `offering.*` and `want.*` over one record type `intent`.
   - (c) Keep `listing` on the wire. Rename only in docs.
   - **Recommendation: (a).** It matches the overview's term and the `intent_id` that the agreements change reserved. One method set serves both kinds, so M08F adds no second set. The rename is mechanical, and it costs less now than after M08E to M08H add fields. D1a ships it alone, with no behaviour change, as A1 did in M08A.
2. **The words a person sees** in the Hub and the user docs.
   - (a) Keep "listing" and "listing owner" for an offering. Say "want" for a want.
   - (b) Say "offering" and "offering owner".
   - **Recommendation: (a).** The Hub already says "offer" for a quote (`TERMINOLOGY.md`, "Offer"). "Offering" next to "offer" would confuse people, and "listing" is plain English that people already see. Developer docs use "offering", as the overview does.
3. **What "complete terms" means for in-return terms** (AG-44).
   - (a) Agree as listed needs a `currency` entry with a payee. It always builds one currency commitment from the counterparty, even when the offering also accepts EEPs or goods.
   - (b) The person picks one accepted kind at the tap.
   - **Recommendation: (a).** An EEP commitment needs M08E. A goods commitment needs a description and a declared value that only the counterparty can state, so it cannot come from the signed offering, and the build-and-compare check would have nothing to compare. A person who wants to pay in goods or EEPs uses "Ask". The row "Agree as listed refuses some offerings" can name this case for later.
4. **Where `not_limited` lives** (AG-45).
   - (a) One value for the whole offering, as today. Variants share it.
   - (b) Per variant. `instant` is allowed only when every variant is not limited.
   - (c) Per variant, with `instant` decided per variant.
   - **Recommendation: (a).** It keeps one rule and one `instant_cap` per offering. An owner whose sizes can run out keeps the offering `confirm-first`. (c) would need a cap per variant and a mode per variant in the Hub, with no user asking for it yet.
5. **Which offerings the shop's wire methods may show.** SH-12 says "active offerings that the owner has published", and a node has no flag for "published".
   - (a) Every offering with `status: active`. A draft is private. A withdrawn offering is gone.
   - (b) Only offerings that the owner has published to at least one directory.
   - (c) A new signed flag per offering, `in_shop`, default true.
   - **Recommendation: (a).** `active` already means "I offer this". An owner who wants an offering private keeps it as a draft. (b) makes the shop depend on the directory, and loses offerings shared only by link. (c) adds a field with no clear need. An offering `open_to: members` is still shown: it states its rule, and the enquiry path checks it.
6. **How another node reaches the owner's `catalog`.**
   - (a) Every offering and storefront carries `shop_address` under the owner's signature. Record links stay address-free.
   - (b) The `profile` record carries `shop_address`. A client reads the profile first.
   - (c) A record link carries an address hint after the id.
   - **Recommendation: (a).** A hit already carries `conversation_address` the same way, so a client that holds any offering can reach the shop with no second lookup. (b) needs an address to get the profile in the first place. (c) puts a routing detail in a link that should outlive a move to another node. D2 must first check how a service learns its own routing id (`unverified`).
7. **The reserved bid field** `Answers::Want { intent_id, version: u32 }`.
   - (a) Change it to `{ intent_id, record_id }`.
   - (b) Add a version counter to the intent record.
   - **Recommendation: (a).** Intents have versions as envelopes, and `AsListed` already names a version by `record_id`. A counter would be a second way to say the same thing, and the owner's node would have to keep it in step. D1 changes the reserved field; nothing reads it until M08F.
8. **First values for a want** (IN-5, VX-4).
   - (a) `closes_at_secs` at most 90 days after signing. `window` ends no later than 90 days after `closes_at_secs`. The area is one `Named` area, or one `Circle` with `radius_m` at least 1,000 and a centre rounded to 0.01 degree (`lat_e6` and `lon_e6` multiples of 10,000). A `Bbox` is refused.
   - (b) The same rules as an enquiry's area today (any `Area`), and no close-time limit.
   - **Recommendation: (a).** A want is meant to be public in M08F, so its area must never pin a home. Rounding in the record, not only in the Hub, means a client that sends exact coordinates is refused. 90 days keeps standing wants from living forever; the owner can raise it when M08F is planned.

## Tasks

Mapped to the slices of [M08D task.md](../../milestones/M08D-intents-and-shop/task.md), section 3.

- [ ] **D0 (docs).** This document. Written, and the owner answered its questions (2026-11-30). The M08D task.md links to it, and its line reference is fixed. Still open: the review by a different tool, together with the shop change, before the D1 plan, with a review file next to each.
- [ ] **D1a: names only** (if the D1 plan finds the clean cut). The [Names](#names) table across `roym_core`, `catalog`, `transaction`, `scheduling`, `directory`, the federated query library, `conversation`'s record forward, the Hub, `roymctl`, the parity harness, `method_contract`, `method_shapes/`, the e2e and demo stories, and the backup bundle. `Answers::Want` to `{ intent_id, record_id }`. IN-1, IN-2.
- [ ] **D1b: the intent record.** `kind` and the kind table; `Price` and `accepts`; `WantTerms` and `gives`; the refusal codes; `directory.publish` and `publish-to-source` refuse a want; `ready` and `terms_from_offering` with `no-currency-accepted` and `not-an-offering`; service list translations; `SCHEMA_VERSION` bumps; the Hub's quote form fill and the editor's `accepts` section; the stale `catalog` module comment (backlog row). Story 50: the quote form fills from what Bob's offering accepts. IN-3 to IN-10, IN-12, IN-13, IN-17; through them VX-1, IM-1, IM-2 and VX-4 (record), AG-45, AG-48.
- [ ] **D2: the admit table and `shop_address`.** `catalog`'s `WIRE_REACHABLE` with `shop.image`, the off-node probe test, `shop_address` filled by `intent.set`. IN-14, IN-15 (for `shop.image`), IN-16. The image work itself is the shop change's.
- [ ] **D3a: variants in deal terms.** `AsListed.variant`, the three variant refusals, the variant's price and scope in `terms_from_offering`. IN-11; through it the variant part of AG-44.
- [ ] **D3b:** `shop.resolve` added to the table, inside IN-15's bounds.
- [ ] **D4:** `shop.browse` added to the table, inside IN-15's bounds.
- [ ] **D5: close-out.** Every `IN-*` row names its tests. The criteria of other docs in [the ownership table](#criteria-of-other-change-docs-that-this-change-builds) say "Through IN-n". Living docs updated. `status: done`.

**On approval**

- [ ] Add a backlog row: the `shop.*` methods have no per-caller rate limit (target TBD, with the exchange's limits in M08F).
- [ ] Extend the row "Agree as listed refuses some offerings" with offerings that accept no currency ([Q3](#open-questions)).

## Decisions

Owner answers, 2026-11-30. Each accepts the recommendation of the question with the same number.

1. **Names on the wire:** option (a). The record type is `intent`, its id is `intent_id` with the prefix `int_`, and its methods are `intent.*`. `quote.from-listing` becomes `quote.from-offering`. The wire-reachable reads are `shop.*`. "As listed" keeps its name. D1a ships the rename alone, with no behaviour change, if the D1 plan finds the clean cut.
2. **Words a person sees:** option (a). The Hub and the user docs keep "listing" and "listing owner" for an offering, and say "want" for a want.
3. **Complete terms:** option (a). Agree as listed needs a `currency` entry with a payee, and it always builds one currency commitment.
4. **`not_limited`:** option (a). One value for the whole offering.
5. **What the shop shows off the node:** option (a). Every offering with `status: active`.
6. **Reaching the owner's `catalog`:** option (a). Every offering and storefront carries a signed `shop_address`. Record links stay address-free. D2 checks first how a service learns its own routing id.
7. **The reserved bid field:** option (a). `Answers::Want` becomes `{ intent_id, record_id }`, in D1.
8. **First values for a want:** option (a). Close time at most 90 days after signing. The window ends at most 90 days after the close time. The area is one `Named` area, or one `Circle` of at least 1,000 m with its centre rounded to 0.01 degree. A `Bbox` is refused.

## Deviations

Add one line each time the code or a slice plan differs from what this document says. Write it at the moment you notice, not at the end.

## Close-out

Before merge of D5, update the living docs so they describe the result, then set `status: done` and fill in `living-docs-touched`. Expected changes:

- `docs/TERMINOLOGY.md`: intent, offering, want, in-return terms, price, `shop_address`; the record forward entry.
- `docs/roym-integrated-experience-spec.md`: the Records table (`intent` replaces `listing`), Phase 1 (the listing owner sets up), and the rule that a want never holds an address.
- `docs/system-requirements-spec.md`: wants and in-return terms.
- `docs/system-architecture.md`: "Catalog Search": the record name, and the `catalog` admit table.
- `docs/developer-guide.md`: the client guide's method names.
- `docs/planning/traceability-matrix.md` and `docs/planning/deferred-backlog.md`.

Record anything postponed in [deferred-backlog.md](../../deferred-backlog.md).
