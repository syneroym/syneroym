# M08E slice E0 — Obligations change doc refresh: implementation plan

*Reader: the developer (or AI) who carries out slice E0, the tool that reviews
this plan and the changed text, and the project owner, who answers the
questions in section 2.1. You do not have the planning conversation. This plan
is meant to stand alone.*

**Status: plan written, 2026-12-07, by Claude Opus 5.5 (Claude Code).
Reviewed in rounds 1 and 2 by Claude Sonnet 5.5 ([slice-e0-review.md](slice-e0-review.md));
findings P1 to P15 are fixed in this plan. The owner answered section 2.1 on
2026-12-07: every recommendation, Q1 to Q3 (a) (see "Owner answers" in
section 2.1).**

**Base.** Every link was checked on `main` at `c0aac765` (2026-12-07). That
commit is `02b2f449` (the base of [task.md](task.md)) plus one docs-only commit
(#420, the start of M08E), so the code is the same. Links are relative to this
folder.

**The branch also carries one non-docs commit.** `2924c74b` upgrades
`serde_json` 1.0.154 → 1.0.157 in `Cargo.lock` (RUSTSEC-2026-0649), because
the pre-push `cargo audit` refused the push without it. The owner chose to keep
it on this branch. So the PR changes `Cargo.lock` (3 lines) as well as docs, and
`mise run verify` runs every gate, not only the docs gates (section 6.9). "change.md:N" means line N of
[the obligations change doc](../../changes/roym-obligations/change.md) at that
commit.

**Dependencies.** [task.md](task.md), section 4: E0 comes first and depends on
nothing. Every later slice plan needs E0 merged, because each plan reads the
obligations doc's names, decisions and task list.

**Size and PRs.** task.md sizes E0 as M. It is docs, plus the `Cargo.lock`
commit above: about 150 changed
lines in `change.md` (out of 1,364), about 25 in `task.md`, one row moved in
`deferred-backlog.md`, and two new sections in `review.md`. One PR, on the
branch of this plan (`docs/m08e-e0-obligations-refresh`). The PR holds this
plan, its review file, the doc changes and the confirm round.

## 0. Read first, and the rules

- `AGENTS.md`. The rules this slice touches most:
  - "Writing for readers": short sentences, simple general English, exact
    technical terms. **Never make a statement less precise to make it
    shorter.** This matters here: E0 edits a reviewed design. Change only what
    this plan lists. Do not rewrite a paragraph for style.
  - Do not commit on `main`.
  - `mise run verify` before you finish. A change that touches only `*.md`
    files and `docs/` is "docs only"
    ([verify.rs:198](../../../../xtask/src/verify.rs#L198)), so the long gates
    (nextest, doctests, e2e) skip and the run is short. Run it anyway, without
    `--skip`: the `change-docs` gate checks the change doc's front matter.
  - The deferred-backlog update: E0 resolves one row (section 8).
  - Keep the shell's working folder at the repository root. A `cd` into
    `crates/` makes a stray `crates/.claude` folder that breaks `cargo`.
- [task.md](task.md): section 2 (facts that changed since the doc was
  written), section 3 (every slice and its OB rows), section 6 (the owner's
  answers of 2026-12-07), section 7 (the backlog row E0 resolves).
- [status.md](status.md): the E0 row.
- [session-strategy.md](../../session-strategy.md), section 4A ("Write and
  review every change doc that the milestone depends on. Do this before the
  first slice plan") and "The review file" (finding ids, round titles).
- The one change doc of this slice,
  [roym-obligations](../../changes/roym-obligations/change.md) (`status:
  draft`), all of it, and its review file
  [review.md](../../changes/roym-obligations/review.md): 8 rounds, P1 to P48,
  all closed. Read the last two rounds to see how a confirm round is written.
- Two other change docs, read only, for the names E0 must follow:
  - [roym-intents](../../changes/roym-intents/change.md) (`status: done`):
    IN-1 (line 85, no wire name says "listing") and the `eep` entry (line 243
    and line 255, "The obligations change may add fields in M08E").
  - [roym-agreements](../../changes/roym-agreements/change.md) (`status:
    done`): line 1027 ("Widgets and widget answers are chat messages with
    their own content types, not cards").

No change doc other than roym-obligations is named for E0 in task.md, and E0
edits no other change doc (section 2.1, Q2 asks about one case).

There is no earlier slice in M08E, so there is no earlier plan or review file
in this folder. This plan follows the layout of
[M08D's D5 plan](../M08D-intents-and-shop/slice-d5-implementation-plan.md).
Section 7.3 lists the kinds of findings that M08C and M08D plan reviews raised
and how E0 avoids them.

### Terms used in this plan

- **EEP, issuer, holder, version, claim, demand, decline, split, obligation
  address:** see the obligations doc, section "Terms". In short: an EEP is a
  signed promise by its issuer to make an earnest effort to accept it against
  the issuer's own offerings, at a face value; the holder is the person who
  holds it.
- **Offering, want, intent:** since M08D, a "listing" is an **intent** of kind
  `offer` (an offering). A want is an intent of kind `want`. The record is
  `IntentPayload`
  ([intent.rs:182](../../../../crates/roym_core/src/intent.rs#L182)).
- **Active offering:** an intent of kind `offer` with status `active`
  (`IntentStatus::Active`,
  [intent.rs:76](../../../../crates/roym_core/src/intent.rs#L76)) in the
  person's own `catalog` service.
- **The `eep` entry:** the data-less `eep` choice in an offering's `accepts`
  list (`AcceptEntry::Eep`,
  [price.rs:45](../../../../crates/roym_core/src/intent/price.rs#L45)) and in a
  want's `gives` list (`GiveEntry::Eep`,
  [want.rs:55](../../../../crates/roym_core/src/intent/want.rs#L55)). It says
  only "yes, EEPs".
- **Open question (OQ) n:** question n in the obligations doc's section "Open
  questions". **Q n** in this plan is a question in section 2.1 here.
- **Confirm round:** a review round in `review.md` by a different tool than the
  one that made the E0 changes. It checks only the text E0 changed, against the
  code, and records findings with ids from P49.

## 1. What E0 does, in one paragraph

E0 makes the obligations change doc ready for the slice plans of M08E. It
fixes the code names that M08D changed (listings became intents, `PaymentTerms`
became `Price`, a deal names one hidden `intent_id`), the `hpke` version, the
count of wire tables, and the card count. It rewrites the one rule that the
rename broke: the "above the listed price" check (OB-19), which named a
per-commitment `listing_id` that does not exist, and which did not know about
variant prices. It records every owner decision: the 14 open questions that had
only a recommendation, and the answers of task.md section 6 (the `eep` entry
stays a flag, and OB-61 loses its Hub part). It replaces the doc's five-slice
task list with the nine slices of task.md, and it changes every "E2" and "E4"
in the design text to the slice that now builds it. Then a different tool
checks the changed text in a confirm round.

## How this is shown to an end user

- An end user sees nothing new from E0. It changes planning documents only.
- The first thing a person can see in M08E comes in E3: Alice pays part of a
  price with an EEP she issues, and both Hubs show it in a wallet (demo story
  80).

How a developer can see it work:

- `cargo xtask check-change-docs`: passes; the obligations doc is still
  `status: draft`.
- `grep -nE 'listing_id|listing_record|no-active-listing|PaymentTerms|ListingPayload|0\.15\.1' docs/planning/changes/roym-obligations/change.md`:
  prints nothing.
- [review.md](../../changes/roym-obligations/review.md) ends with the confirm
  round, and every finding in it is closed.

## 2. Points for the owner

### 2.1 Questions

#### Q1. The "above the listed price" check (OB-19) after the intent rename

**The problem.** OB-19 (change.md:129) and "List price is a maximum"
(change.md:461) compare "each issuer-given commitment whose hidden
`listing_id` is the demanded listing" with the listing's `fixed` price. On
`main` there is no per-commitment listing or intent id. A `Commitment` has no
such field ([deal.rs:149-175](../../../../crates/roym_core/src/deal.rs#L149)).
A deal names one offering for the whole deal, `DealTerms.intent_id`
([deal.rs:187](../../../../crates/roym_core/src/deal.rs#L187)), and it is a
hidden field ([deal/sd.rs:90-104](../../../../crates/roym_core/src/deal/sd.rs#L90)),
which both parties can read. Also, M08D added variants with their own price
(`Variant.amount_minor`,
[variants.rs:28](../../../../crates/roym_core/src/intent/variants.rs#L28)). An
offering with variants keeps `price.amount_minor` equal to the **lowest**
variant amount, as a "from" price
([variants.rs:87-97](../../../../crates/roym_core/src/intent/variants.rs#L87)).
So a demand for the "L" variant of a kurta (₹1,400; "from" ₹1,200) would show
"above the listed price" for an honest quote at ₹1,400.

**Options.**

- **(a)** The demand names the variant the holder wants. `EepDemandPayload`
  gets `intent_id`, `intent_record` and a new `variant_id: string | null`.
  `demand.send` refuses a `variant_id` that the version `intent_record` does not
  hold. The holder's node keeps the offering version it saw on the demand row,
  so the check needs no network read. The check runs only when **all** of these
  hold: the quote's hidden `terms.intent_id` is the demanded `intent_id`; the
  issuer gives exactly one `fulfilment` commitment; that offering version has
  `price.model` `fixed`, an amount, and the agreement's currency. The list price
  is the demanded variant's `amount_minor`, or `price.amount_minor` when the
  demand names no variant and the version has no variants. When the
  fulfilment's declared value is higher, the Hub shows "above the listed price"
  with both values. In every other case it shows "price not checked". It never
  blocks.
- **(b)** Keep the old shape with the new names: compare each issuer-given
  `fulfilment` with the offering's `price.amount_minor` when
  `terms.intent_id` matches. No new field. But it compares against the "from"
  price for an offering with variants, so it gives false warnings, and the
  holder learns to ignore the warning.
- **(c)** Drop the check: always "price not checked". Simplest, but OB-19 then
  proves nothing about the overview's "list price is a maximum" (VX-16).

**Recommendation: (a).** "Exactly one fulfilment" is the shape that "agree as
listed" builds for one offering (the `commitments` list,
[as_listed.rs:140](../../../../crates/roym_core/src/as_listed.rs#L140)), so the
common redemption is checked, and a quote with two lines reads "price not
checked" instead of a false warning. A commitment has no quantity, so a quote
for two items at a `fixed` price reads as above it (D-E0-3 says so). A partial redemption's change EEP is an
`eep-issue`, not a `fulfilment`, so it does not stop the check. The new field
costs one string in a record that no code has built yet.

#### Q2. Where the decision about the `eep` entry is written

task.md, section 6, question 2 decided that the `eep` entry keeps no data in
M08E, and that "E0 writes this into the obligations doc". The `eep` entry
itself is defined by the intents change doc (`status: done`), which says "The
obligations change may add fields in M08E" (roym-intents change.md:255). That
sentence stays true: the obligations change may add them, and decides not to.

- **(a)** Write the decision only in the obligations doc: a short design
  paragraph under "Issue" and a new OQ 20, marked decided. Do not edit the
  intents doc.
- **(b)** Also add one line to the intents doc's Deviations that points to OQ
  20.

**Recommendation: (a).** The decision is about EEP commitments, which the
obligations doc owns. The intents doc is `done`, and nothing in it becomes
false.

#### Q3. OB-22's version-1 case belongs to E3

OB-22 (change.md:132) says a restored issuer "signs no second, different
version 1, closing version or reinstatement". task.md puts OB-22 in E4a only.
But version 1 is made by issue, which E3 builds, and the issue write order
(change.md:843, step 1) already looks for the issuer's own `eep` card first.
If E3 builds that step and nothing tests it until E4a, E3 ships an untested
crash-recovery path.

- **(a)** Split OB-22 by case: E3 builds and tests the version-1 case, E4a the
  closing version and the reinstatement. E0 writes this in the doc's Tasks
  section and in task.md's E3 and E4a lists.
- **(b)** Keep OB-22 in E4a only; E3 builds the step with no test.

**Recommendation: (a).** Every other OB row that spans slices is already split
this way (OB-4, OB-6, OB-11, OB-51, OB-68, OB-69).

### Owner answers (recorded 2026-12-07)

The owner accepted every recommendation:

- **Q1: (a).** The demand names `intent_id`, `intent_record` and `variant_id`,
  and the check runs only on one `fulfilment` for the demanded offering
  (D-E0-3). It becomes OQ 22, decided 2026-12-07.
- **Q2: (a).** The `eep` entry decision is written only in the obligations doc
  (D-E0-7, OQ 20). The intents doc is not edited.
- **Q3: (a).** E3 builds and tests the version-1 case of OB-22; E4a the rest
  (D-E0-9, D-E0-10). Its test restores an old backup, so E3 also builds
  `obligation.export` and `.import` with the `restore:` row (review P2).

### 2.2 Points found while reading

Each point is either part of the E0 changes (section 5) or a note for a later
slice plan. None needs an owner answer.

1. **IN-1 forbids "listing" in error codes, so `no-active-listing` must be
   renamed.** IN-1 (roym-intents change.md:85) says no record type, method
   name, wire field, signed tag value or **error code** names the record
   "listing", and a test enforces it
   ([old_record_word.rs:36](../../../../crates/roym_core/src/record/tests/old_record_word.rs#L36),
   test at `:184`). The obligations doc has the code `no-active-listing`
   (change.md:396, :1028) and the demand fields `listing_id` and
   `listing_record` (change.md:937-938). E0 renames them to
   `no-active-offering`, `intent_id` and `intent_record` (D-E0-2). The words a
   person sees in the Hub may still say "listing" (IN-1 does not cover them).
2. **The card count is wrong.** change.md:1065 says the card table "has twelve
   types once the extensions' `widget` and `widget-answer` land", and the
   Deviations say it "grows to thirteen" (change.md:1306). The extensions
   landed in M08C with widgets as chat messages, not cards (roym-agreements
   change.md:1027). `CARD_TYPES` has ten entries
   ([card.rs:11-22](../../../../crates/roym_core/src/card.rs#L11)). With `eep`
   it has eleven (D-E0-5).
3. **Three wire tables, not one.** change.md:212 says "the only table today is
   `WIRE_REACHABLE` in `crates/roym_directory/src/api.rs`", and the Deviations
   say `obligation` "is the second" (change.md:1339). `catalog` has had one
   since M08D D2
   ([roym_catalog api.rs:35](../../../../crates/roym_catalog/src/api.rs#L35):
   `shop.image`, `shop.resolve`, `shop.browse`, all `Open`).
   `directory`'s table
   ([roym_directory api.rs:37-42](../../../../crates/roym_directory/src/api.rs#L37))
   mixes `Open` and `VerifiedOnly`. So `obligation` is the third table, and
   still the first whose every entry is `VerifiedOnly`. `directory` is still the
   only Roym service whose own source holds `CallTarget::Service`
   (`app/held.rs`, `app/remote_call.rs`), so change.md:233 stays true.
4. **`hpke` is 0.15.2.** `Cargo.lock` holds `hpke` 0.15.2 (and an older 0.14.1
   for another crate) and `rand_core` 0.10.1. In the cached 0.15.2 source,
   `single_shot_seal_with_rng` is at `src/single_shot.rs:138` and takes
   `csprng: &mut impl CryptoRng`; its `Cargo.toml` asks for `rand_core`
   0.10.1 with `default-features = false`. The new `danger` module holds only
   `streaming_enc.rs`, so no public API takes an ephemeral key, and the doc's
   reasoning (change.md:622) still holds. E0 changes the version in
   change.md:208, :225 and :622 (D-E0-1).
5. **The "until E2 delivers it" hedges are now false.** change.md:587, :904
   and OB-23 (change.md:133) say some demand states are "not built" until the
   deposit status read exists. In task.md's order, E2b (which builds the read)
   comes before E3, so every state is built when demands are built (E4b). E0
   removes the three hedges (D-E0-4).
6. **`can-issue` cannot read a price from `intent.list`.** The doc says
   `obligation` depends on `catalog` "to check that the issuer has an active
   listing" in a currency (change.md:234, :396). `catalog`'s local
   `intent.list` filters by kind and status
   ([input.rs:83-91](../../../../crates/roym_catalog/src/app/intent_ops/input.rs#L83)),
   but its items carry no price
   ([input.rs:94-106](../../../../crates/roym_catalog/src/app/intent_ops/input.rs#L94)).
   So `can-issue` needs `intent.get` per active offering, or a currency field on
   the list item. **Not for E0:** E0 adds a facts row, and the E3 plan chooses.
   An offering with no `price` (a barter-only offering) offers no currency, so
   it never satisfies OB-13. E0 says so in the Issue text.
7. **The Hub has no key revoke action** (task.md section 2). The Hub's "revoke"
   words are about membership credentials
   (`crates/roym_web/ui/src/directory/membership.ts`,
   `screens/synorg_members.ts`). OB-61 and change.md:738 name "the Hub's revoke
   action". The owner removed the Hub part (task.md section 6, question 4). E0
   edits both places (D-E0-6).
8. **Facts that still hold.** I checked every other row of change.md's "Facts
   checked in the code" on `c0aac765`. Each still holds. Examples:
   `MasterAnchorPayload.revoked_keys: Vec<String>`
   ([master_anchor.rs:27](../../../../crates/core/src/dht_registry/master_anchor.rs#L27));
   `RevocationSource::check_did` and the flat `RevocationSet`
   ([verify.rs:13](../../../../crates/signed_record/src/verify.rs#L13),
   [:31](../../../../crates/signed_record/src/verify.rs#L31));
   `Receipt::Stored`
   ([receipt.rs:117](../../../../crates/mailbox_format/src/receipt.rs#L117));
   the 64 KiB, 7-day and 30-day limits
   ([lib.rs:37-45](../../../../crates/mailbox_format/src/lib.rs#L37));
   `ClaimedMessage.deposited_at_secs`
   ([mailbox.rs:192](../../../../crates/core/src/mailbox.rs#L192));
   the one `caller` function of the `invocation` WIT
   ([invocation.wit:32](../../../../crates/wit_interfaces/wit/invocation/invocation.wit#L32));
   `check_mailbox_methods`
   ([compiler.rs:169](../../../../crates/app_orchestration/src/compiler.rs#L169))
   and its test
   ([member_settings.rs:138](../../../../crates/app_orchestration/src/compiler/tests/member_settings.rs#L138));
   the outbox budget defaults
   ([roles.rs:130](../../../../crates/core/src/config/roles.rs#L130),
   [:137](../../../../crates/core/src/config/roles.rs#L137));
   seven services
   ([services.rs:27](../../../../crates/roym_core/src/services.rs#L27));
   `transaction`'s `depends_on` and 30-second wake
   ([roym.toml:83](../../../../crates/roym_core/app/roym.toml#L83),
   [:94](../../../../crates/roym_core/app/roym.toml#L94));
   `EepSection::NotAvailable`
   ([statement.rs:100](../../../../crates/roym_core/src/statement.rs#L100));
   `MAX_BATCH_SIZE`
   ([sqlite.rs:25](../../../../crates/data_db/src/sqlite.rs#L25));
   `RegistryClient::revoke_key`
   ([client.rs:553](../../../../crates/core/src/dht_registry/client.rs#L553));
   `revoke-instance`
   ([supervisor.wit:243](../../../../crates/wit_interfaces/wit/supervisor/supervisor.wit#L243));
   and the helpers the design names: `money::currency_minor_exponent`
   ([money.rs:48](../../../../crates/roym_core/src/money.rs#L48)),
   `content_digest`
   ([envelope.rs:224](../../../../crates/signed_record/src/envelope.rs#L224)),
   `RECORD_TYPES`
   ([record.rs:18](../../../../crates/roym_core/src/record.rs#L18)),
   `WireRule`
   ([admit.rs:35](../../../../crates/roym_core/src/admit.rs#L35)),
   `VerifyOptions::allowing_expired`
   ([verify.rs:109](../../../../crates/signed_record/src/verify.rs#L109)),
   `TRACK_WINDOW_SECS`
   ([transition.rs:10](../../../../crates/roym_core/src/deal/transition.rs#L10)).
9. **The overview needs nothing from E0.** The value-exchange overview uses
   "listing" 7 times, each in history ("called a `listing` before M08D") or in
   "listing EEPs for trade". None is a wire name. E5's close-out updates the
   overview where the obligations doc's Deviations name it.

### 2.3 Deviations written now

None in other change docs. Every E0 change is inside the obligations doc, which
is still a draft, so a design change there is an edit, not a deviation. The one
place a later reader might expect a deviation, the `eep` entry, is Q2.

## 3. What E0 meets

### 3.1 Criteria, per change doc

**roym-obligations.** E0 builds no OB criterion. It changes the text of these
rows, and the slice that builds each row tests the new text:

| Row | Change | Built in |
| --- | --- | --- |
| OB-12, OB-13, OB-38 | "active listing" → "active offering"; code `no-active-offering` | E3 |
| OB-19 | rewritten by Q1 | E4b |
| OB-22 | row text unchanged; the split by case (Q3) is in the Tasks list and task.md only | E3 (version 1), E4a (the rest) |
| OB-23 | the hedge about the deposit status read removed | E4b |
| OB-51, OB-68, OB-69 | "E2" → "E2b"; "E4" → "E4b" in the test column | E2b, E3, E4b |
| OB-60 | "Until E4" → "Until E4b" | E3 |
| OB-61 | the Hub part removed | E1 |

No OB id is added, removed or renumbered. Each row whose text changes ends
with "(Changed in E0, <reason>.)", as rows changed in review rounds do. OB-22
has no such note, because its text does not change.

**What E0 closes:**

- Every open question of the doc is marked decided: OQ 1, 2, 4 to 12, 14, 15
  and 19 by the owner's answer of 2026-12-07 (task.md section 6, question 1);
  OQ 3, 13, 16, 17 and 18 were decided on 2026-11-26. Three new questions are
  added, each decided: OQ 20 (the `eep` entry, task.md question 2), OQ 21
  (OB-61's Hub part, task.md question 4), OQ 22 (the list price check, Q1 of
  this plan).
- The backlog row "EEP entries in an intent's in-return terms are a yes-or-no
  flag, and the obligations change doc still names the old listing code"
  ([deferred-backlog.md:339](../../deferred-backlog.md)).

**Other change docs:** none (section 2.3).

### 3.2 Schema versions

None. E0 changes no code and no stored format. The record formats in the doc
are a draft that no code builds yet, so the demand's new field (Q1) needs no
version change.

## 4. Behaviour-change audit

E0 changes no code, so no running behaviour changes. It does change the
**design** that later slices build. Every design change is listed here.
Everything else in the obligations doc stays as it is, word for word.

| Design change | Where in change.md | Why |
| --- | --- | --- |
| Demand fields `listing_id`, `listing_record` → `intent_id`, `intent_record` | :937-938 | IN-1 (point 1) |
| New demand field `variant_id: string \| null` | :937-938 | Q1 (a) |
| `demand.send` takes the offering envelope, verifies it (new local code `offering-invalid`), refuses a `variant_id` that the version does not hold with `variant-unknown`, and keeps the envelope on the demand row | demand record notes, "The demand" step 1 (:414), the `demand.send` row of Methods (:1037) | Q1 (a), review P1 |
| Shape rules for `intent_id` and `variant_id` on both nodes | demand record notes | review P5 |
| `demand.answered` takes `{ demand, intent_id, currency, issuer_given }`, runs the list price check on the holder's node and returns its result | :418, the `demand.answered` row of Methods (:1039) | review P1 |
| A holder-side demand row also holds one offering envelope, kept: up to 64 KiB per demand ever made | "Rows that grow", holder-side demand rows (:825) | review P1, P15 |
| The list price check: the new rule, with a null `variant_id` on a version with variants and a quote for more than one item | OB-19 (:129), "List price is a maximum" (:461) | Q1 (a), review P4, P5 |
| `offering-withdrawn` covers a want and an unknown id | :436 | review P5 |
| Code `no-active-listing` → `no-active-offering` | OB-12 (:121), :396, :1028 | IN-1 |
| The Deviations' reason-code row adds `no-active-offering` and `currency-not-offered`, and notes the second meaning of `offering-withdrawn` | :1337 | review P9 |
| "Active listing" → "active offering" (an intent of kind `offer`, status `active`, in the issuer's own `catalog`) | :121-122, :155, :234, :396-397, :414, :418, :436, :469, :1224-1225, :1300 | names only |
| An offering with no `price` offers no currency for OB-13 | Issue step 1 (:396) | point 6 |
| The `eep` entry stays a flag; no node rule ties it to an EEP commitment; the quote form offers an `eep-issue` line when the offering accepts EEPs | new paragraph after Issue step 5 (:401); new OQ 20 | task.md question 2 |
| OB-61 and the revoke table: `RegistryClient::revoke_key` and `roymctl identity revoke-key` only | OB-61 (:179), :738; new OQ 21 | task.md question 4 |
| The deposit status read is built before demands; the "not built yet" states are removed | OB-23 (:133), :587, :904 | point 5 |
| Card count 10 → 11 (not 12 → 13) | :1065, :1306 | point 2 |
| `obligation`'s wire table is the third, not the second | :212, :1339 | point 3 |
| `hpke` 0.15.1 → 0.15.2 | :208, :225, :622 | point 4 |
| Slice names: E2 → E2a or E2b, E4 → E4a, E4b or E4c | :111, :168, :178, :189, :190, :440, :579, :612, :622, :1217 | task.md slices |
| OQ 9: the recommendation says "active offering" for "active listing", same meaning (the title already says "offering") | :1224 | names only (D-E0-8) |
| The Tasks section: nine slices with their OB rows; E3 builds `export` and `.import`; OB-22 split by case (its row text is unchanged) | :1277-1284 | task.md section 3, Q3, review P2 |

What does **not** change, so the confirm round can check it: every other OB
row; every record's fields other than the demand's; every method other than
the inputs and answers of `demand.send` and `demand.answered`; every code,
limit, row and state; every Deviation other than the two of point 2 and point 3, the
reason-code row (:1337) and the "active listing" wording of :1300; every
rejected option.

## 5. Decisions this plan makes

### D-E0-1. The facts table keeps its form

The doc's facts table names a function or constant and a file, with no line
numbers, "so that it stays useful when lines move" (change.md:197). E0 keeps
that form. It changes the header to "checked on `main` at `c0aac765`
(2026-12-07); first checked at `933fb399` (2026-11-26)". It changes these rows:

| Row (change.md) | New text |
| --- | --- |
| :208 | `hpke` 0.15.2 (in `Cargo.lock`) has `single_shot_seal_with_rng`, which takes the random source as an argument. Its `danger` module has only streaming encryption. Where: `seal_to` (`crates/mailbox_format/src/crypto.rs`); the cached `hpke-0.15.2/src/single_shot.rs`. |
| :212 | `admit::admit` takes a table of wire-reachable methods (`Open` or `VerifiedOnly`). A verified caller's DID names the calling service, never a person. Where: `crates/roym_core/src/admit.rs`; the tables today are `WIRE_REACHABLE` in `crates/roym_directory/src/api.rs` and in `crates/roym_catalog/src/api.rs`. |
| :215 | The card table has ten types. Widgets and widget answers are chat messages, not cards. Where: `CARD_TYPES` (`crates/roym_core/src/card.rs`); agreements change. |
| :219 | A profile and an offering each carry the owner's `conversation_address`, signed. Where: `ProfilePayload` (`crates/roym_core/src/person.rs`); `IntentPayload` (`crates/roym_core/src/intent.rs`). |
| :224 | An offering's price (`Price`) has one of four models, `fixed`, `per-hour`, `per-unit`, `quote-only`, and its amount is optional. An offering with variants gives each variant its own amount, and its `price.amount_minor` is the lowest one. Where: `PaymentModel` (`crates/roym_core/src/intent.rs`); `Price` (`intent/price.rs`); `Variant` and the "from" price rule (`intent/variants.rs`). |
| :225 | `hpke` 0.15.2 takes a random source of `rand_core` 0.10 (0.10.1 is in `Cargo.lock`). The workspace's `rand` 0.9 uses `rand_core` 0.9. |

And it adds these rows at the end, under "*Refreshed in E0:*":

| Fact | Where |
| --- | --- |
| A deal names one offering, for the whole deal, in the hidden field `terms.intent_id`. A commitment names no offering. | `DealTerms.intent_id`, `Commitment` (`crates/roym_core/src/deal.rs`); the hidden fields (`deal/sd.rs`) |
| An offering's `accepts` list and a want's `gives` list can hold an `eep` entry with no data. "Agree as listed" never builds an EEP commitment. | `AcceptEntry::Eep` (`intent/price.rs`); `GiveEntry::Eep` (`intent/want.rs`); `eep: None` in `crates/roym_core/src/as_listed.rs` |
| No record type, method, wire field or error code may name the record "listing". A test lists the names and fails on the old word. | roym-intents change, IN-1; `crates/roym_core/src/record/tests/old_record_word.rs` |
| `catalog`'s local `intent.list` filters by kind and status, and its items carry no price. | `IntentListInput`, `IntentListItem` (`crates/roym_catalog/src/app/intent_ops/input.rs`) |
| The Hub has no action that revokes a key. Its "revoke" screens withdraw membership credentials. | `crates/roym_web/ui/src/directory/membership.ts`, `screens/synorg_members.ts` |

### D-E0-2. Names follow IN-1

- `no-active-listing` → `no-active-offering`. `currency-not-offered` and
  `offering-withdrawn` keep their names.
- Demand fields `intent_id` and `intent_record`, and `variant_id` (Q1).
- Prose: "active listing" → "active offering"; "the listing the demand names"
  → "the offering the demand names"; "the demanded listing" → "the demanded
  offering". OQ 9 keeps its history sentence ("Since M08D a listing is an
  intent of kind `offer`").
- Words a person sees in the Hub are not named in the doc, so nothing else
  changes.
- The Deviations row "Agreements, the reason-code table" (change.md:1337)
  adds `no-active-offering` and `currency-not-offered`, the refusal codes of
  `quote.set` and `agreement.accept` (OB-12, OB-13). The agreements doc has
  neither. It gains one more sentence: "`offering-withdrawn` is already an
  agreements code (a `deal-decline` of an as-listed enquiry); this document
  also uses it as an `eep-decline` code for a demand, and the table names both
  uses." The Close-out tells E5 to update the table only from this row, so a
  code left out here is never added.

### D-E0-3. The new text for OB-19, "List price is a maximum" and the demand (Q1 (a))

**OB-19:**

> The holder's node never accepts a quote that answers a demand on its own.
> The Hub compares the price only when the quote's hidden `terms.intent_id` is
> the demanded `intent_id`, the issuer gives exactly one `fulfilment`
> commitment, and the demanded offering version (`intent_record`) has the
> `fixed` model with an amount in the agreement's currency. The list price is
> the amount of the demand's `variant_id` in that version, or the version's
> `price.amount_minor` when the demand names no variant and the version has no
> variants. A demand with no `variant_id` for a version that has variants is
> not checked. The holder's `obligation` runs the check when `transaction`
> calls `demand.answered`. When the fulfilment's declared value is higher, the
> Hub shows "above the listed price", with both values, before the person
> signs. It does not block. In every other case the Hub shows "price not
> checked" (VX-16). (Changed in E0: intents and variants, OQ 22.)
>
> Test: Service: one case per price model, one for another currency, one for a
> variant price above the "from" price, one with no `variant_id` on a version
> with variants, one with two fulfilments, one where `terms.intent_id` names
> another offering; Hub.

**"List price is a maximum"** (change.md:459-463): replace the first paragraph
with the same rule in prose, and add: "The holder's node keeps the offering
version it saw (the `intent_record` envelope, verified by `demand.send`) on its
demand row, so the check reads no other node. The holder's `transaction` calls
`demand.answered` when it files a quote that answers a demand. Its input is
`{ demand, intent_id, currency, issuer_given }`: `demand` is the `record_id`
from the quote's `answers`; `intent_id` is the quote's hidden
`terms.intent_id` (one per deal, or null); `currency` is `terms.currency`; and
`issuer_given` lists each commitment whose `giver` is the issuer's role, as
`{ kind, declared_value_minor }`. `transaction` builds this from the quote; it
reads nothing else. `obligation` runs the check against the kept envelope, and
answers `{ above: { listed_minor, declared_minor } }`, `within`, or
`not-checked`. `transaction`
keeps that answer with the quote, and the Hub shows it before the person signs.
The version never leaves `obligation`. The issuer's node keeps no envelope, so
its `demand.answered` always answers `not-checked`. 'Exactly one `fulfilment`'
is the shape that 'agree as listed' builds. A quote with more lines reads
'price not checked' rather than a false warning. A commitment has no quantity:
a `fixed` price is the price of the whole offering, so a quote for more than
one item is read as above it. The warning never blocks, and the person may
accept. A change EEP is an `eep-issue`, not a `fulfilment`, so a partial
redemption is still checked." Keep the second paragraph ("The quote and the
demand are both signed …") as it is.

**`EepDemandPayload`** (change.md:931-943):

```text
  intent_id:            string           // the issuer's offering the holder wants
  intent_record:        "rec_…"          // the offering version the holder saw
  variant_id:           string | null    // the variant the holder wants; null when none
```

and these notes under it:

- "**Shape.** Both nodes' demand validators check `intent_id` with the intent
  id shape (the `int_` prefix and the record-id rules, `is_intent_id` in
  `crates/roym_core/src/intent.rs`) and `variant_id`, when present, with the
  as-listed token rule: 1 to 32 characters of `[a-z0-9-]`
  (`MAX_VARIANT_ID_LEN`, `crates/roym_core/src/intent/variants.rs`). A demand
  that fails is refused when it is made and when it is filed."
- "**The offering envelope.** `demand.send` takes `{ eep_id, version,
  intent_envelope, variant_id }`; the Hub passes the offering envelope it
  showed the person. Before it signs, `obligation` verifies the envelope: its
  signature, its signer is the issuer of the EEP version, and its record is an
  intent of kind `offer`. It then takes the demand's `intent_id` from the
  envelope's `payload.intent_id` and `intent_record` from its `record_id`, so
  the two cannot disagree with the kept envelope. It refuses an envelope that
  fails with `offering-invalid`, and a `variant_id` that the version does not hold with
  `variant-unknown`, the code the as-listed path already uses
  ([as_listed.rs:120](../../../../crates/roym_core/src/intent/as_listed.rs#L120)).
  It keeps the verified envelope on the demand row. The issuer's node does not
  check `variant_id`: the person may quote any variant."

Both refusals of `demand.send` are local errors of the holder's own node, not
signed records, so they need no row in the agreements reason-code table.
"The demand", step 1 (change.md:414), gains "and, for an offering with
variants, the variant". Step 4 (change.md:418) gains, after "The holder's
`transaction` does the same when it files the quote": "and keeps the list
price answer (see [List price is a maximum](#list-price-is-a-maximum))". The
Methods table (change.md:1037, :1039) names the new input of `demand.send`, and
the input and the answer of `demand.answered` (above). The `demand.answered`
row becomes: "Input `{ demand, intent_id, currency, issuer_given }`. Marks a
demand `quoted`. On the holder's node it also runs the list price check and
answers `{ above: … }`, `within` or `not-checked`; on the issuer's node it
always answers `not-checked`." In "Rows that grow" (change.md:825), the
holder-side demand row gains: "Each demand also holds one offering envelope
(its payload at most 64 KiB), kept with the demand as evidence. So these rows
grow by up to 64 KiB for every demand ever made, not per open demand. Only
this node's person makes a demand, at most one open per (EEP, version)
(OB-47), so the growth is the person's own action. Kept, because the signed
envelope is the evidence of the price the holder saw."

**`offering-withdrawn`** (change.md:436): "the `intent_id` the demand names is
not an active offering (kind `offer`, status `active`) in this node's
`catalog`". This covers a want and an id that does not exist.

### D-E0-4. Slice names and the removed hedges

- In the design text, every "E2" becomes the slice that builds the thing:
  E2a for the signed `stored` receipt, the seeded seal and the deposit proof
  (change.md:111 becomes "(slice E2a)": its rows OB-5 and OB-6 are built in
  E2a, and OB-6's three-node test in E4b; :612, :622); E2b for the send path,
  the deposit status read and `invocation.delivery()` (:168, :189, :190, :440,
  :579, :1217).
- Every "E4" becomes E4b in OB-60 (:178) and in OB-68's test column (:189).
- Remove the hedges of point 5: the last sentence of OB-23 (:133, "The states
  that come from receipts are built when the deposit status read of The send
  path exists."); the last sentence of :587 ("Until E2 delivers it, …"); and
  :904 ("`deposited`, `delivered`, `call-failed` and `undeliverable` come from
  the deposit status read … Until it exists, …") keeps its first sentence and
  loses the second.

### D-E0-5. Counts

- change.md:1065: "The agreements document's card table has ten types, in
  `CARD_TYPES`. Widgets and widget answers are chat messages, not cards. With
  `eep` it has eleven."
- change.md:1306: "**Agreements, the card table has ten types.** It grows to
  eleven, with `eep`."
- change.md:1339: "**Agreements, `admit`: `directory` is the only Roym service
  with a wire table.** `catalog` has had one since M08D. `obligation` is the
  third, and the first whose every entry is `VerifiedOnly`."

### D-E0-6. OB-61 and the revoke table (task.md question 4)

- OB-61 (change.md:179): "`RegistryClient::revoke_key` and `roymctl identity
  revoke-key` require an `effective_from_secs` when the reason is
  `compromised`. The Hub has no key revoke action in M08E (OQ 21). (Changed in
  E0, owner decision 2026-12-07.)" Test: "Unit; `roymctl` command test."
- change.md:738, the `RegistryClient::revoke_key` row: "the Hub and `roymctl`
  help ask for the earliest time" → "`roymctl` asks for the earliest time".
- E0 adds no backlog row for a Hub key revoke screen: task.md section 6 gives
  that row to E1, which changes the revoke path.

### D-E0-7. The `eep` entry (task.md question 2)

A new paragraph after Issue step 5 (change.md:401), titled "**The `eep` entry
of an offering or a want.**":

> An offering's `accepts` list and a want's `gives` list may hold an `eep`
> entry with no data. On an offering it says "I accept EEPs from my buyers":
> a buyer may give an `eep-issue` in a deal for it. On a want it says "I can
> pay with EEPs I issue". It is about issue only. It has nothing to do with
> redemption: an issuer's duty covers all its own active offerings, whatever
> their entries say. No node rule ties the entry to an EEP commitment, because
> the seller signs the quote anyway and can leave out what it does not accept.
> The Hub's quote form offers an `eep-issue` line from the buyer when the
> offering's `accepts` has the entry, or the want's `gives` has it. "Agree as
> listed" never builds an EEP commitment. Accepted issuers, or a limit on the
> entry, come with EEPs listed for trade in M08H (OQ 20).

### D-E0-8. The open questions

- Each of OQ 1, 2, 4 to 12, 14, 15 and 19 gets one last line: "**Decided
  2026-12-07, owner:** as recommended." For OQ 2 the line is "**Decided
  2026-12-07, owner:** as recommended: H0 decides it."
- The intro line (change.md:1183, "Each has a recommendation and a reason. The
  owner decides.") becomes "Each has a recommendation and a reason. The owner
  decided every question: OQ 3, 13, 16, 17 and 18 on 2026-11-26, the others on
  2026-12-07."
- OQ 9 (change.md:1224): its recommendation becomes "an active offering in
  the issuer's own catalog, published to a directory or not". Its title
  already says "offering" on `main`, and its reason keeps the history sentence.
  The meaning does not change.
- Three new questions, numbered 20 to 22, in the doc's form (question, options
  where there were options, recommendation, decision, reason):
  - **OQ 20. The `eep` entry in `accepts` and `gives`.** Text: task.md section
    6, question 2. Decided 2026-12-07, owner: as recommended. See D-E0-7.
  - **OQ 21. OB-61's Hub revoke action.** Text: task.md section 6, question 4.
    Decided 2026-12-07, owner: as recommended.
  - **OQ 22. The list price check after intents and variants.** Text: Q1 of
    this plan, with the owner's answer and its date.

### D-E0-9. The Tasks section

Replace change.md:1277-1284 with one line per slice of task.md section 3, in
order. Each line names the slice, a few words of what it builds, and the OB
rows from task.md section 3, with Q3's split:

```text
- [x] E0: refresh of this document; every open question decided.
- [ ] E1: revocations with a time and a reason, and the anchor read host function (OB-1 to OB-3, OB-50, OB-61; the host function part of OB-4; VX-22, rule only).
- [ ] E2a: the signed `stored` receipt, sealing from a seed, the deposit proof and `verify_message` (OB-5; the unit part of OB-6; OB-55; OB-56; VX-49).
- [ ] E2b: the "deposit first" and "retry until" `enqueue` options, the deposit status read with `receiver_mailbox`, and `invocation.delivery()` (the WIT, the puller, the dual-build shim's `AppInvocation`, `roym_core::admit::delivery`, and a setter on the shared `TestHost` so that Roym service tests can fake it) (OB-63; the host-function test of OB-51; the router tests of OB-68 and OB-69).
- [ ] E3: the `obligation` service and issue, and `obligation.export` and `.import` with the backup section, `export_started_at_secs` and the `restore:` row (the service test of OB-4; OB-7 to OB-10; OB-11, the record shows `expired`; OB-12 to OB-16; the version-1 case of OB-22, with a restore of an old backup; OB-31; OB-36 to OB-38; OB-43; OB-48; the service test of OB-51; OB-57; OB-60; OB-64; OB-65; OB-67; the wallet part of OB-69).
- [ ] E4a: redemption inside an agreement (OB-11, a claim of an expired EEP is refused, and a claim taken before the expiry still resolves after it; OB-20 to OB-22, without the version-1 case of OB-22; OB-24; OB-39 to OB-41; OB-45; OB-46; OB-52; OB-62).
- [ ] E4b: requests over the wire, and catch-up after a known restore, which reads the `restore:` rows of E3 (the three-node test of OB-6; OB-11, split refused and demand declined; OB-17 to OB-19; OB-23; OB-25; OB-28 to OB-30; OB-32; OB-33; OB-42; OB-44; OB-47; OB-49; OB-53; OB-54; OB-58; OB-59; the two-node test of OB-68; the demand-screen part of OB-69; OB-70).
- [ ] E4c: limits, totals, event log and statement (OB-26; OB-27; OB-34; OB-35; OB-66).
- [ ] E5: close-out; demo story 80 runs in `mise run demo`.
```

Each slice ticks its own line. E0 ticks its line in step S9.

Then add one sentence under the list: "[M08E task.md](../../milestones/M08E-eeps/task.md)
is the source for the order of the slices and their dependencies. This list
must name the same OB rows, and the same part of each row that spans slices."

The `rand_core` details of the old E2 line stay in the design text
(change.md:622), so the E2a line does not repeat them.

### D-E0-10. task.md and status.md

- task.md, the change docs table: the roym-obligations row's status becomes
  "draft, refreshed in E0 (2026-12-xx): names fixed after M08D, every open
  question decided, task list matches section 3. Confirm round in review.md."
- task.md section 2, "Changed since …": add "Fixed in E0." at the end of each
  bullet that E0 fixes (the intent names, `catalog`'s wire table, `hpke`, the
  Hub revoke action).
- task.md section 3 (Q3 (a), review P2 and P7): E3's criteria gain "the
  version-1 case of OB-22, with a restore of an old backup", and its build list
  gains "`obligation.export` and `.import` with the backup section,
  `export_started_at_secs` and the `restore:` row"; E3's OB-69 becomes "the
  wallet part of OB-69". E4a's "OB-20 to OB-22" becomes "OB-20 to OB-22
  (OB-22 without the version-1 case)", and E4a gains "OB-11, a claim taken
  before the expiry still resolves after it". E4b gains "the demand-screen
  part of OB-69".
- task.md, the status line at the top: "No slice is planned yet." becomes
  "E0 is planned (see status.md)." when this plan merges.
- status.md: the E0 row moves through its steps as the work goes (section 6).

## 6. Step-by-step changes

Every step changes only `*.md` files. (The branch's one `Cargo.lock` commit is
already made; see "Base".) After each step,
`cargo xtask check-change-docs` passes. Commit after each step on the branch
`docs/m08e-e0-obligations-refresh`, with a `docs(planning): …` subject.

### 6.0 Step S0 — Start

- `git switch docs/m08e-e0-obligations-refresh && git pull`. Confirm the
  branch holds this plan and the plan review file, and that the owner's answers
  to section 2.1 are recorded in this plan ("Owner answers" under 2.1).
- Check that `main` has no newer change to `change.md`:
  `git log --oneline c0aac765..origin/main -- docs/planning/changes/roym-obligations/`
  prints nothing. If it prints a commit, rebase and re-check the line numbers
  of section 4 (they are a guide; the text to change is quoted).
- Re-run the two greps of section 7.1 once, to see the starting state.

### 6.1 Step S1 — The facts table (D-E0-1)

Edit the header and the six rows, and add the five rows. Each "Where" must
still name a real file: run `ls` on each path you write.

### 6.2 Step S2 — Names (D-E0-2) and counts (D-E0-5)

The renames in the places of the audit table, then the three count fixes.

### 6.3 Step S3 — The list price check (D-E0-3)

With the text of D-E0-3: OB-19 (:129), "List price is a maximum" (:459-463),
the demand record (:931-943), "The demand" step 1 (:414) and step 4 (:418),
`offering-withdrawn` (:436), the holder-side demand row of "Rows that grow"
(:825), and the Methods rows of `demand.send` (:1037) and `demand.answered`
(:1039). Every row of section 4 that names Q1 (a) or review P1, P4 or P5 must
be done at the end of this step.

### 6.4 Step S4 — The `eep` entry (D-E0-7) and the Issue text

The new paragraph, and in Issue step 1 the sentence "An offering with no
`price` offers no currency." Point 6 of section 2.2 goes into the facts table
(S1), not here: the E3 plan chooses how `can-issue` reads a price.

### 6.5 Step S5 — Slice names and hedges (D-E0-4)

The places of D-E0-4: :111, :168, :178, :189, :190, :440, :579, :612, :622,
:1217, and the hedges at :133, :587 and :904.

### 6.6 Step S6 — OB-61 and the revoke table (D-E0-6)

OB-61 (:179) and the `RegistryClient::revoke_key` row (:738).

### 6.7 Step S7 — Open questions (D-E0-8)

### 6.8 Step S8 — The Tasks section and task.md (D-E0-9, D-E0-10)

Before you commit, check that the Tasks list and task.md section 3 name the
same rows: every id from OB-1 to OB-70 appears at least once in the list, and
each in the same slice as in task.md. For the rows that span slices (OB-4,
OB-6, OB-11, OB-22, OB-51, OB-68, OB-69), check by eye that each part named in
the OB row's text has exactly one slice. A short script is fine; do not commit it.

### 6.9 Step S9 — Close the step

- Tick the E0 line of the Tasks list.
- Move the backlog row of section 8 to "Recently resolved".
- In review.md, add a section "E0 refresh — <tool>, <date>". It lists, by
  heading of the doc, what E0 changed and why (one line each, pointing to this
  plan's D-E0 items), the new OQ 20 to 22, and the OB rows changed in place. It
  is the map for the confirm round. It is not a review round and has no
  findings.
- Set the E0 row of status.md to "Implemented" with your tool name, and the
  commit as evidence.
- Run `mise run verify` as a background job, without `--skip`, with the
  sandbox off. The branch changes `Cargo.lock`, so it is not a docs-only change
  and `verify` runs every gate (about 20 minutes). Every gate must pass. If the
  owner says CI verifies instead, record that in the status.md evidence.
- Push.

### 6.10 Step S10 — The confirm round (a different tool)

E0 changes only this change doc, so the confirm round is done as the slice's
code review, in [slice-e0-review.md](slice-e0-review.md), with findings from
R1. The reviewer there reads the E0 diff
(`git diff c0aac765 -- docs/planning/changes/roym-obligations/change.md`) and
this plan, and checks:

- each changed fact against the code at the branch base;
- that the audit table of section 4 is complete: no design text changed that
  the table does not list;
- that OQ 20 to 22 say what the owner decided.

`review.md` gains a short section "Doc review round 9 (E0 confirm) — <tool>,
<date>". It points to that code review and holds no findings of its own,
because the findings are in the slice review file.

The E0 implementer fixes them in a fresh session (session strategy, "Fix rounds
start fresh"), then the reviewer confirms. When every finding is closed, set
the E0 row to "Code reviewed", then "Fixes done", and open the PR. The PR body
has the CLA line. The row becomes "Merged" when the PR merges.

## 7. Checks

E0 has no code, so it has no tests. These checks replace them.

### 7.1 Greps that must print nothing

```bash
grep -nE 'listing_id|listing_record|no-active-listing|PaymentTerms|ListingPayload|listing\.rs|0\.15\.1' docs/planning/changes/roym-obligations/change.md
```

```bash
grep -nE '\b(slice )?E[24]\b' docs/planning/changes/roym-obligations/change.md
```

The second grep finds a bare "E2" or "E4". Every such reference must name E2a,
E2b, E4a, E4b or E4c.

### 7.1a A grep with a fixed list of hits

```bash
grep -nE 'listing' docs/planning/changes/roym-obligations/change.md
```

It finds prose that the code-name grep misses, such as "active listing". It
may print only these two lines: OQ 9's reason, with its history sentence
("Since M08D a listing is an intent of kind `offer`"), and the IN-1 row of the
facts table. Any other hit fails.

### 7.2 Counts that must match

- OQ 1 to OQ 22 each have a decision line. Use a short script, not a count:
  for each open question (a line that starts with `N. **`), find a
  `Decided 2026-1` line before the next question, and print every question
  that has none. It must print nothing. Do not commit the script.
- Every OB id from OB-1 to OB-70 appears in the Tasks list, in the slice that
  task.md section 3 names (step S8).

### 7.3 How E0 avoids the kinds of findings in earlier reviews

- **Stale facts** (the D-series and C-series reviews often found a line link
  or a fact that moved). This plan checked every fact on `c0aac765`, and S0
  checks that `change.md` did not change on `main` since.
- **A rule changed without saying so.** The audit table (section 4) lists every
  design change. The confirm round checks that the diff has no other.
- **Two documents that disagree.** The Tasks list and task.md section 3 are
  checked against each other in S8.
- **A decision written in the wrong doc.** Q2 asks.
- **Simplifying a statement so that it says less.** E0 replaces names and adds
  rules; it shortens no rule.

### 7.4 Size

`change.md` grows from 1,364 lines to about 1,420. No gate limits Markdown
length. `review.md` grows by the E0 map and the confirm round.

## 8. Deferred backlog

- **Resolved by E0:** "EEP entries in an intent's in-return terms are a
  yes-or-no flag, and the obligations change doc still names the old listing
  code" ([deferred-backlog.md:339](../../deferred-backlog.md)). Move it to
  "Recently resolved" with: "Resolved in M08E E0: the obligations doc uses the
  intent names, and OQ 20 decides that the `eep` entry keeps no data in M08E
  (accepted issuers or limits come with M08H)."
- **New rows:** none. The Hub key revoke screen row is E1's (D-E0-6). The
  question of how `can-issue` reads a price is a choice for the E3 plan, not a
  deferral. The rows the doc's Close-out lists are E5's.

## 9. Living docs and the change docs at close-out

- **Living docs:** none change. Two living docs name the `eep` entry:
  [TERMINOLOGY.md:81](../../../TERMINOLOGY.md) and
  [system-requirements-spec.md:729](../../../system-requirements-spec.md).
  Both stay true after OQ 20. The meaning of the entry (issue only, no data) is
  added at E5. No living doc describes the obligations design or the slice
  list yet. The doc's Close-out (change.md:1352-1364) lists
  what E5 changes.
- **The obligations change doc** stays `status: draft`. `living-docs-touched`
  and `demo` stay empty; `cargo xtask check-change-docs` checks them only at
  `done`.
- **Other change docs:** none (section 2.3, Q2).
- **Demo close-out:** none. Docs only; a viewer can see nothing new.

## 10. Exit criteria

1. The owner's answers to Q1 to Q3 are recorded in this plan, under section
   2.1.
2. Every change of section 4 is in `change.md`, and no other design text
   changed.
3. The greps of section 7.1 print nothing, the grep of section 7.1a prints only
   its listed hits, and the checks of section 7.2 hold.
4. Every open question, OQ 1 to OQ 22, has a decision line.
5. The Tasks list matches task.md section 3, and task.md and status.md are
   updated (D-E0-10).
6. The backlog row is in "Recently resolved".
7. review.md has the E0 map and a short confirm-round section that points to
   the slice's code review by a different tool, and every finding of that code
   review is closed.
8. `mise run verify` passes with no `--skip` (every gate, because of the
   `Cargo.lock` commit), or the owner records that CI verifies instead.

## 11. What E0 does not do

- No code, no test, no WIT, no manifest change.
- No new OB row, and no OB row removed or renumbered.
- No design change beyond section 4. In particular, no change to the record
  formats other than the demand, no new method, code (other than the renamed
  one, and `demand.send`'s local refusal `offering-invalid`), limit or state.
  `demand.send` and `demand.answered` keep their names; only their inputs and
  answers change (review P1).
- No edit to another change doc (Q2 (a)).
- No choice of how `can-issue` reads a price (E3), how the master anchor stores
  more entries (E1), or how the mailbox signs (E2a). Those stay "the E… plan
  checks".
- No living-doc change and no demo.
- No fix of the overview's wording (section 2.2, point 9).
