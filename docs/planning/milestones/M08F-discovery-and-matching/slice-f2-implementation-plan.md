# M08F slice F2 — Wants and bids: implementation plan

*Reader: the developer (or AI) who carries out slice F2, the tool that reviews
this plan, and the project owner, who answers the questions in section 2.1. You
do not have the planning conversation. This plan is meant to stand alone.*

**Status: plan written 2026-12-19 by Claude Opus 5.5 (Claude Code). Plan
review round 1 folded in by DeepSeek v4.1 Flash (OpenCode), 2026-12-19.
Seven owner questions (Q1 to Q7) are still open; no new owner answers
were given in this round.**

**Base.** The code links were checked on `dd1a7aa4` (`main`, with F1b
merged as [PR #452](https://github.com/syneroym/syneroym/pull/452)). The
branch is `feat/m08f-f2-wants-bids`, [PR #453](https://github.com/syneroym/syneroym/pull/453).
Code links are relative to this folder. "EM doc:N" means line N of
[the exchange and membership change doc](../../changes/roym-exchange-membership/change.md),
"AG doc:N" line N of [the agreements change doc](../../changes/roym-agreements/change.md),
"IN doc:N" line N of [the intents change doc](../../changes/roym-intents/change.md)
and "VX doc:N" line N of [the value exchange change doc](../../changes/roym-value-exchange/change.md),
all on this base.

**Dependencies.** [task.md](task.md), "Slices": F2 needs "M08D intents, M08C
agreements". [M08D status](../M08D-intents-and-shop/status.md) shows D0 to D5
"Merged". [M08C status](../M08C-deal-core-and-extensions/status.md) shows C0 to
C7b "Merged"; C8 (code reviewed, not merged) is the message forwarding slice,
and F2 does not use it. task.md does not list F1a or F1b as a need of F2, but
F2 publishes wants to the `exchange` service that F1a built, and it builds on
F1b; both are merged on `main` at `dd1a7aa4` ([PR #451](https://github.com/syneroym/syneroym/pull/451), [PR #452](https://github.com/syneroym/syneroym/pull/452)).

**Change docs.** The prompt names five: roym-exchange-membership (EM doc),
roym-value-exchange (VX doc), roym-intent-matching (IM doc), roym-intents (IN
doc) and roym-agreements (AG doc). task.md names the same five. One more doc
owns a criterion that F2 meets: [roym-multilingual](../../changes/roym-multilingual/change.md)
(ML-26, the want display hook point). task.md does not name it for F2; the EM
doc does (EM doc:36 and :848). Section 3.1 says which doc owns each criterion.
The IM doc owns no row that F2 meets: IM-13 (a closed want ends all matching)
needs matching, which is F4. F2 only removes a closed want from search (EM-21,
EM-26).

**Size and PR.** About 85 files change (section 7.4). That is more than F1b's
50. Q7 asks whether to use one PR or two. The plan has two stages (section 6)
either way, so that each stage can be built and checked in its own session.

**Extra points.** The prompt's field for extra points of this slice was "none".

## 0. Read first, and the rules

- `AGENTS.md`, all of it. The rules this slice touches most:
  - Function length (100 lines) and match arms (about 10 lines). The quote
    card intake (`file_quote_card`) and `quote.set` grow. Section 5 puts each
    new check in its own function.
  - File size (800 lines). Section 7.4 lists many files near the limit, among
    them the transaction `backup.rs` (794), `app.rs` (734), `quote_ops.rs`
    (728), `as_listed_ops/answer.rs` (766), roymctl's `roym/tests.rs` (780) and
    the capped parity `helpers.rs` (977).
  - Module layout: `<name>.rs` beside `<name>/`, never `mod.rs`.
  - Imports: types by `use`, functions through their parent module. Grep your
    added lines for `::` chains before each commit (a finding in M08E, F1a and
    F1b reviews).
  - Comments explain why, never which plan, slice or review finding. Run
    `python3 .github/scripts/check-planning-refs.py` before each push.
  - Reuse the test harness: `TestHost`
    ([testing.rs](../../../../crates/roym_core/src/testing.rs)), the parity
    harness, `SubstrateTestContext`, `common/roym_flow.rs` and
    `common/roym_exchange.rs`.
  - Mandatory ratchet update (duplication percent, oversized list).
  - Mandatory demo close-out: story 91 (EM-41).
  - "Writing for readers" and the section "How this is shown to an end user".
- [session-strategy.md](../../session-strategy.md).
- [task.md](task.md): the F2 row.
- The EM doc. The parts F2 builds:
  - Criteria EM-21 to EM-28 (EM doc:142-151) and EM-41 (:168).
  - "Publishing to an exchange" (:333-344), "One query" (`kind: want`, :354),
    "The search client" (`publish-to-source`, `published-to`, :399-410),
    "Wants and bids" (:424-458), "The home exchange" (:460-466), storage
    (:592-603), security notes (:605-615), "The Hub and `roymctl`" (:617-627).
  - Questions 5, 6 and 7 and their decisions (:723-747).
  - Decision D-EM-5 (the drive's 3 s budget, :868): F2's withdrawal work
    shares it.
  - The Tasks list for F2 (:848).
- The VX doc: VX-3, VX-4, VX-6 (VX doc:156-161), VX-52 (:210), VX-56 (:162),
  "Two ways to start an exchange" (:287-310).
- The IN doc: IN-5 and IN-6 (IN doc:90-91), "A want stays on the owner's node"
  (:291-299), the IN-6 Deviations (:560-568, :581).
- The AG doc: AG-3 (AG doc:117), the quote record (`answers`, `home_exchange`,
  :375-392), the receipt rule (:480).
- The ML doc: ML-26 (row at :135, hook point table at :477-486).
- [slice-f1b-implementation-plan.md](slice-f1b-implementation-plan.md): this
  plan copies its layout.
- [slice-f0-review.md](slice-f0-review.md): P8 (six want refusals, not
  three), P9 (who closes a want), P19 (the want's `first_page`), P20 (which
  source is the home exchange). Section 7.3 lists what F2 takes from every
  review.
- [slice-f1a-review.md](slice-f1a-review.md) and
  [slice-f1b-review.md](slice-f1b-review.md): section 7.3.

### Terms used in this plan

- **Intent:** one signed record in `catalog`, of kind `offer` (an
  **offering**) or `want`. Each change is a new **version** (a new envelope
  with its own `record_id`); `intent_id` stays the same
  ([intent.rs:182](../../../../crates/roym_core/src/intent.rs#L182)).
- **Want:** what a participant needs, with an approximate area, a time
  window, a **close time** (`closes_at_secs`) and what it can give in return
  ([want.rs:31-44](../../../../crates/roym_core/src/intent/want.rs#L31)).
- **Wanter:** the person who published a want.
- **Bid:** a quote whose `answers` is `{ kind: "want", intent_id, record_id }`
  ([deal.rs:211-218](../../../../crates/roym_core/src/deal.rs#L211)). The
  **bidder** writes it. The bidder is the **quote author**: the only one who
  writes versions of that quote.
- **Deal:** one quote id with all its versions, and the agreement if one
  forms (AG doc:39).
- **Enquiry:** a request for a quote, sent by the person who found an
  offering (List-Search). An as-listed tap is an enquiry too.
- **Exchange:** the `exchange` service of a SynOrg that holds published
  intents and answers searches. Its **client half** is the person's own side
  of the same service: their list of exchanges, publishing to them, and
  searching them (EM doc:395-422).
- **Source exchange** of a search result: the first source of the merged
  result, in merge order (EM doc:389).
- **Home exchange** (`home_exchange`): the exchange where the deal's intent
  was found, written into the quote's terms (AG doc:392). M08G pairs opinions
  there.
- **`published_to`:** a new client-half list on the publisher's node: which
  intent version was published to which exchange, and when (EM doc:344).
- **Routing id** (also **address**): the DID another node uses to call one
  service ([admit.rs](../../../../crates/roym_core/src/admit.rs)).
- **Drive:** a call the node's wake worker makes on a timer or on an event
  ([ADR-0031](../../../decisions/0031-node-local-wake.md)): `exchange.drive`
  and `transaction.drive`.
- **Queued call:** `AppQueued::enqueue_tracked`
  ([app_host lib.rs:178](../../../../crates/app_host/src/lib.rs#L178)). The
  host keeps the call in its outbox and retries it until a time limit. The
  guest reads its state with `queued_status`.
- **Hook point:** a place in the Hub where the translation interface is
  called for a record's free text (ML-26).

## 1. What F2 does, in one paragraph

After F1b, a want stays on its owner's node: six places refuse it. F2 lets a
want leave the node. The wanter writes a want in a new Wants screen and
publishes it to the exchanges they choose. The exchange indexes it with its
area and budget and lists it until its close time. A giver searches the
exchanges for wants, opens a conversation with the wanter, and sends a bid: a
quote that answers the want and names the exchange where the giver found it
(`home_exchange`). The wanter's node takes a bid only for its own active want
before its close time; otherwise it declines the bid on its own with
`want-closed` or `want-unknown`. The wanter sees all bids side by side with
`transaction.bids`, asks a bidder for changes, accepts one or more bids (each
is its own agreement) and closes the want in one action,
`transaction.close-want`. Closing withdraws the want in `catalog`, declines
every open bid, and lets the exchange's drive send the withdrawn version to
every exchange in `published_to` until each takes it. For List-Search, an
enquiry gains `found_at`, and the offering owner's node copies it into
`home_exchange` when it really published the offering there. Nothing after
the first quote is new: acceptance, the agreement receipt and the progress
snapshot are the same as in List-Search.

## How this is shown to an end user

- Asha needs a carpenter to fix two doors. In the new **Wants** tab she
  writes what she needs, a rough area ("Kothrud, Pune"), when, until when she
  takes offers, and what she can pay. She publishes it to her guild's
  exchange.
- Ravi is a carpenter. On the **Exchanges** tab he switches the search from
  "Offerings" to "Wants" and finds Asha's want. He taps **Bid**, fills in his
  price and sends it. The bid form says which exchange he found the want on.
- Asha opens her want. She sees Ravi's bid and a second bid side by side:
  what she gives, what she gets, the totals and the difference.
- She taps **Suggest changes** on Ravi's bid and asks for a lower price. Ravi
  sends a new version, and it replaces the old one in her list.
- She accepts Ravi's bid. It becomes an agreement, as for any deal. Then she
  taps **Close**. Her want leaves the exchange, and the other bidder sees that
  the want is closed.
- A bid that arrives after the close time is declined on its own, with the
  words "This want is closed".

How a developer can see it work:

- `cargo nextest run -p syneroym-substrate --test roym_want_bid_e2e`: two real
  nodes and one exchange. A want is published, found, bid on, revised and
  accepted; the receipt and the snapshot have the same fields as in
  List-Search (EM-27).
- `cargo nextest run -p syneroym-roym-web --test dual_build_parity want_bid`:
  the same steps in both builds, plus `transaction.bids` and
  `transaction.close-want`.
- `mise run demo` runs story 91 (`91-roym-want-bid.spec.ts`).

## 2. Points for the owner

### 2.1 Questions

**Q1. Story 91 runs on two demo nodes. How does it show "two bids"?**

EM-41 asks for "a want, two bids, a revised bid and an acceptance". The demo
has two nodes, Alice and Bob
([demo-nodes.ts:74-120](../../../../crates/substrate/tests/e2e/demo-nodes.ts#L74)).
EM-24 says `transaction.bids` lists "the latest version from each bidder".

- (a) `transaction.bids` lists one row per quote id (per deal), not per
  bidder, so one bidder may hold two bids, for example two different offers.
  In story 91 Alice publishes a want and Bob sends two bids (two offers from
  one bidder, two quote ids). Two bidders on two nodes are proved by a
  three-node substrate test (T31).
- (b) Keep one row per bidder, and add a third demo node (Carol) for story 91.
- (c) Keep one row per bidder; story 91 shows one bid, a revision and an
  acceptance, and the "two bids" part is only in the substrate test.

Recommendation: (a). A bidder can already send two quotes in one conversation
("one enquiry can lead to several deals", AG doc:39), so a bid list keyed by
bidder would hide one of them. A third demo node adds a boot, a setup script
change and about 30 s to every demo run. EM-24's text changes from "from each
bidder" to "of each deal"; that is a Deviation.

**Q2. How does the offering owner's node learn where it published an offering
(EM-28, List-Search)?**

The quote author copies the enquiry's `found_at` into `home_exchange` "only
when `published_to` shows that it published that offering there" (EM doc:465).
`published_to` lives in `exchange` (client half). `transaction` writes the
quote, and it depends on `conversation`, `scheduling`, `catalog` and
`obligation`, not on `exchange`
([roym.toml:86](../../../../crates/roym_core/app/roym.toml#L86)). An
as-listed quote in instant mode is written with no Hub open
([drive.rs:70-73](../../../../crates/roym_transaction/src/app/drive.rs#L70)).

- (a) `transaction` gains `exchange` in `depends_on` and calls the local
  method `exchange.published-to { intent_id }` as a sibling. `exchange` does
  not depend on `transaction`, so there is no cycle.
- (b) The Hub reads `exchange.published-to` and passes `home_exchange` to
  `quote.set`. An as-listed answer written with no Hub has no home exchange.
- (c) Leave `found_at` unread in M08F; M08G adds the check when it pairs
  opinions.

Recommendation: (a). Only (a) covers instant as-listed deals, which are most
List-Search deals. The sibling call is local and cheap. (b) makes the same
deal get a home exchange or not depending on whether the owner was online.

**Q3. How soon does a closed want leave its exchanges?**

`transaction.close-want` withdraws the want in `catalog`. The sending is left
to the `exchange` drive (EM doc:454), which wakes every 60 s and on
`membership.status` ([roym.toml:125-131](../../../../crates/roym_core/app/roym.toml#L125)).

- (a) `close-want` records one event `transaction.want-closed` (subject: the
  intent id) after the withdrawn version is saved, and the exchange's wake
  adds it to `on_events`. A closed want leaves an online exchange within a few
  seconds.
- (b) No event. The next drive sends it, within 60 s.

Recommendation: (a). The person who taps Close expects the want to stop
drawing bids now. Events and wakes are existing machinery (`AppEvents::record_event`,
[cards.rs:54-63](../../../../crates/roym_transaction/src/app/cards.rs#L54)),
and the wake allows 8 event kinds. A withdrawal through the intent editor (no
`close-want`) still goes on the next 60 s drive; the Wants screen offers only
Close, so the editor path is for tests and `roymctl`.

**Q4. Does the wanter's node check a bid's `home_exchange`?**

The bidder's node writes it (EM doc:464). Nothing stops a bidder from naming
any exchange, and M08G will pair opinions there.

- (a) The wanter's node does not refuse. `transaction.bids` adds the notice
  `home-exchange-not-published` when the field is absent, or names an exchange
  that is not in the want's `published_to`. The Hub shows the notice before
  Accept.
- (b) The wanter's node declines such a bid on its own.
- (c) No check.

Recommendation: (a). In M08F a want is found only at an exchange the wanter
published it to (friends do not list forwarded wants, EM doc question 9), so
an honest bid always passes. A notice keeps the person in control (principle
1 of the VX doc) and costs one read of a list the node already holds. (b)
would decline a bid for a mistake the wanter can see and ignore.

**Q5. After a withdrawal, an old version can be published again by anyone.**

`exchange.publish` refuses an older version only by comparing it with the
stored publication (`check_not_stale`,
[publication_ops.rs:341-357](../../../../crates/roym_exchange/src/app/publication_ops.rs#L341)).
A withdrawn version deletes the stored row
([:361-378](../../../../crates/roym_exchange/src/app/publication_ops.rs#L361)).
So after a withdrawal, any verified caller who kept the old active envelope can
publish it again, and the intent is listed again. For an offering this is old
behaviour. For a closed want it breaks EM-26: bids keep coming, and the
wanter's node declines each.

- (a) F2 keeps a withdrawal mark at the exchange: one row per withdrawn
  intent (`intent_id`, `record_id`, `issued_at_secs`), kept for the exchange's
  `retention_secs`. `check_not_stale` reads it like a stored publication. For
  offerings and wants.
- (b) The same, for wants only, kept until the want's close time.
- (c) Not in F2; a backlog row.

Recommendation: (a). One small rule for both kinds. The mark is written only
when the exchange already holds a publication for that intent, so a withdrawn
envelope for an unknown intent writes nothing. With (b), the mark also stops
at the want's close time. The mark is one short row per withdrawn intent,
pruned by the existing prune
([:534-580](../../../../crates/roym_exchange/src/app/publication_ops.rs#L534)).

**Q6. What does the Hub's want editor let a person set?**

A want has a description, 1 to 8 categories, `required_attributes` (typed
values per category attribute), one area, a time window, a close time, a
`gives` list (1 to 3 entries) and an optional budget
([want.rs:31-44](../../../../crates/roym_core/src/intent/want.rs#L31)). The Hub
has no want editor (IN doc:391).

- (a) Every field except `required_attributes`. Those stay available through
  `intent.set` (tests and RPC); a backlog row records the gap.
- (b) Every field, with the attribute picker of the offering editor reused.

Recommendation: (a). The attribute picker belongs to the offering editor
(`listings/editor.ts`, 571 lines) and is built around variants. A want's
attributes are a filter for matching (F3, IM-3), so the editor gets them when
F3 uses them. The want editor warns against typing an address in the area
label or the description (backlog row "A want's `Named` area label is free
text").

**Q7. One PR or two?**

About 85 files change (section 7.4).

- (a) Two PRs on the same branch: stage 1 (Rust services, `roymctl`,
  parity and substrate tests, EM-21 to EM-28 provable over RPC) and stage 2
  (Hub, story 91, docs close-out).
- (b) One PR, as F1b.

Recommendation: (a). Stage 1 is the wire change (every node now accepts a
bid), and a review of it alone is easier. Stage 1 must keep the Hub correct:
S2 makes the Listings screen ask for offerings only, so a want made by RPC is
not drawn as a listing (point 2.2-13).

### 2.2 Points found while reading

These need no owner answer. Each one changes what the implementer does.

1. **Six places refuse a want, not three.** The F0 review (P8) found this, and
   the EM doc lists them (EM doc:337). In the code today:
   1. `exchange.publish`: `refuse_want`
      ([publication_ops.rs:305-314](../../../../crates/roym_exchange/src/app/publication_ops.rs#L305)),
      called from `validate_publishable` (:316).
   2. `exchange.publish-to-source`
      ([client_sources.rs:254-257](../../../../crates/roym_exchange/src/app/client_sources.rs#L254)).
   3. A record forward: `RecordForwardBody::new`
      ([record_forward.rs:111-115](../../../../crates/roym_core/src/record_forward.rs#L111)),
      mapped to `want-not-published` in
      [forward_record.rs:25](../../../../crates/roym_conversation/src/app/forward_record.rs#L25);
      the receiver's check is the Hub
      ([record_forward.ts:234-242](../../../../crates/roym_web/ui/src/chat/record_forward.ts#L234)).
   4. The federated query library refuses a verified want hit with
      `not-an-offering`
      ([verify.rs:281-291](../../../../crates/roym_federated_query/src/verify.rs#L281)).
   5. `exchange.import` refuses a bundle with a want
      ([backup.rs:172-176](../../../../crates/roym_exchange/src/app/backup.rs#L172)).
   6. `exchange.search` with `kind: want` answers an empty page
      ([browse_ops.rs:58-60](../../../../crates/roym_exchange/src/app/browse_ops.rs#L58)),
      and the shared evaluator answers `NoMatch` for a want item or a want
      query ([eval.rs:79-84](../../../../crates/roym_core/src/browse/eval.rs#L79)).

   Refusals 4 and 5 of `IN-6` stay: no `shop.*` method returns a want
   ([catalog browse_ops.rs:108](../../../../crates/roym_catalog/src/app/browse_ops.rs#L108)),
   and `intent.list` lists offerings unless asked. So the evaluator change
   must keep the shop's own early return.
2. **The library does not know the query's kind.** `verify_outcomes` takes no
   query ([verify.rs:36-41](../../../../crates/roym_federated_query/src/verify.rs#L36)).
   `find` holds the query but does not pass it on. F2 passes `query.kind()`
   (D-F2-3). The rule becomes symmetric: a want hit for `kind: offer` is
   `not-an-offering` (as today), and an offering hit for `kind: want` is the
   new `not-a-want`, so a hostile exchange cannot make the Hub draw an
   offering as a want.
3. **A merged hit has no kind and no want fields.** `MergedHit`
   ([merge.rs:23-56](../../../../crates/roym_federated_query/src/merge.rs#L23))
   and the Hub's copy ([search.ts:16-56](../../../../crates/roym_web/ui/src/exchanges/search.ts#L16))
   carry offering fields only. F2 adds `kind` and `want` (D-F2-3).
4. **An index row reads only `location`.** `build_index_rows`
   ([search_ops.rs:121-198](../../../../crates/roym_exchange/src/app/search_ops.rs#L121))
   takes its areas from `payload.location` (:141). A want may not hold
   `location`, so a want would be indexed with no area and no price. The
   right rule already exists in `admission::intent_areas`
   ([admission.rs:17-23](../../../../crates/roym_exchange/src/app/admission.rs#L17)).
   F2 moves it to `roym_core` and uses it in both places (D-F2-2).
5. **Nothing checks a want's close time at the exchange.** `verify_envelope`
   checks the close time only against `issued_at_secs`
   ([intent.rs:578](../../../../crates/roym_core/src/intent.rs#L578),
   [want.rs:93-112](../../../../crates/roym_core/src/intent/want.rs#L93)).
   F2 refuses a publish after the close time (`want-closed`) and stops listing
   at the close time with an index column (D-F2-2).
6. **The exchange's refusal has no code.** A failed `verify_envelope` gives
   `invalid_params(reason)` with a text only
   ([publication_ops.rs:125-130](../../../../crates/roym_exchange/src/app/publication_ops.rs#L125)).
   EM-22 asks for "the same code the owner's node gives" (`want-area`).
   `IntentError::code()` exists
   ([intent/error.rs:155](../../../../crates/roym_core/src/intent/error.rs#L155)).
   F2 adds `code` to `IntentVerdict` and puts it in `data.code` (D-F2-4).
7. **`quote.set` cannot write a bid.** `QuoteSetInput` takes only
   `enquiry_record_id` or `demand`
   ([quote_ops.rs:49-60](../../../../crates/roym_transaction/src/app/quote_ops.rs#L49)),
   and `resolve_quote_target` answers `answers-missing` for anything else
   ([:240-263](../../../../crates/roym_transaction/src/app/quote_ops.rs#L240)).
   F2 adds a `want` input (D-F2-8).
8. **A want is refused in two places of the deal code.** `QuotePayload`'s
   check ([transaction.rs:331-333](../../../../crates/roym_core/src/transaction.rs#L331))
   is used by both the sender (`issue_quote`) and the receiver
   (`verify_quote`, :480). The receiver's card intake refuses again
   ([sync/cards.rs:156-158](../../../../crates/roym_transaction/src/app/sync/cards.rs#L156)).
   `home_exchange` is refused in `DealTerms::validate`
   ([deal.rs:376-378](../../../../crates/roym_core/src/deal.rs#L376)) and in
   `SignedTerms::validate_visible`
   ([sd.rs:248-250](../../../../crates/roym_core/src/deal/sd.rs#L248)). Nothing
   checks that a set value is a DID. F2 checks `did:key`
   (`person::is_did_key`,
   [person.rs:120](../../../../crates/roym_core/src/person.rs#L120)).
9. **The quote pointer row does not hold the want's id.** `RecordPointerRow`
   ([app.rs:158-184](../../../../crates/roym_transaction/src/app.rs#L158))
   has `request_record_id` and no intent id; the intent id is only inside the
   hidden terms. `transaction.bids` must find the bids of one want, so the row
   gains `want_intent_id` (D-F2-9). Three places build the row from `answers`
   and must set it: `build_quote_pointer`
   ([quote_ops.rs:539-542](../../../../crates/roym_transaction/src/app/quote_ops.rs#L539)),
   `store_received_quote` (:703-706) and the backup import
   ([backup.rs:426-430](../../../../crates/roym_transaction/src/app/backup.rs#L426)).
10. **The revision guard does not cover a bid.** A new version must answer
    the same request: `prior.request_record_id` is compared with the input
    ([quote_ops.rs:406-414](../../../../crates/roym_transaction/src/app/quote_ops.rs#L406)).
    For a bid `request_record_id` is `None`, so any version would pass. F2
    compares `want_intent_id` for a bid. A new version may answer a newer
    version of the same want, so it compares the intent id, not the record id
    (D-F2-8).
11. **A decline sent with no person action must run after the card loop.**
    The as-listed answers run after the drive's own future, because the chain
    is deep ([drive.rs:66-75](../../../../crates/roym_transaction/src/app/drive.rs#L66);
    `sync_at` does the same). `decline_at_with_code` needs the quote already
    held ([decline_ops.rs:70-131](../../../../crates/roym_transaction/src/app/decline_ops.rs#L70)).
    So the wanter's checks file the card first, write a pending row, and the
    decline runs after the loop (D-F2-7).
12. **The as-listed check compares every term, `home_exchange` included.**
    `terms_from_offering` writes `home_exchange: None`
    ([as_listed.rs:156](../../../../crates/roym_core/src/as_listed.rs#L156)),
    and the counterparty's automatic acceptance needs the quote's disclosed
    terms to equal the terms it builds; the test
    `a_changed_field_anywhere_in_the_terms_fails_the_check` names
    `home_exchange`
    ([as_listed_terms.rs:43](../../../../crates/roym_transaction/src/app/tests/as_listed_terms.rs#L43)).
    When the owner's node fills `home_exchange` from `found_at` (EM-28), every
    instant as-listed deal found through an exchange would fall back to a
    normal quote. F2 passes the enquiry's `found_at` into the counterparty's
    build and allows exactly "absent or equal to my `found_at`" (D-F2-14).
13. **The Listings screen would show a want as a listing.** It calls
    `intent.list` with no kind
    ([listings.ts:48](../../../../crates/roym_web/ui/src/screens/listings.ts#L48)).
    The server defaults to offerings, so it is safe today, but a row type with
    no `kind` hides that. F2 sends `kind: "offer"` and adds `kind` to the row
    type in S2, before wants can be published.
14. **The Exchanges tab has no kind selector.** The query is built from text
    and category only
    ([exchanges.ts:414-417](../../../../crates/roym_web/ui/src/screens/exchanges.ts#L414)),
    and the filter panel has no kind (`shop/filter_panel.ts`). `exchanges.ts`
    is 785 lines; the selector and the want hit card go in new files (D-F2-16).
15. **The quote form never sends a want.** The form picks `demand` or
    `enquiry_record_id`
    ([form.ts:292-321](../../../../crates/roym_web/ui/src/quote_form/form.ts#L292)),
    and the quote card draws only the demand case
    ([quote.ts:122](../../../../crates/roym_web/ui/src/cards/templates/quote.ts#L122)).
16. **No Rust code computes deal totals.** Only the Hub does
    ([deal_totals.ts:24-39](../../../../crates/roym_web/ui/src/deals/deal_totals.ts#L24)).
    `transaction.bids` must answer totals and the difference (EM doc:441), so
    F2 adds a pure function in `roym_core` with the same rule, and the Hub
    keeps its own (D-F2-10). A unit test and a Vitest case share three
    fixtures so the two cannot drift.
17. **A queued call counts any answer as delivered.** The host's outbox ends an
    item when the receiver answers; a Roym-level refusal inside the answer is
    not a transport error
    ([proxy_outbox.rs:70-135](../../../../crates/router/src/proxy_outbox.rs#L70)).
    For a withdrawn version this is safe: `exchange.publish` takes a withdrawn
    version before the rate limit and the admission check
    ([publication_ops.rs:166-168](../../../../crates/roym_exchange/src/app/publication_ops.rs#L166)),
    so the only refusals left are "no exchange here" and "a newer version is
    already here", and both mean there is nothing to withdraw. D-F2-6 relies
    on this, and a comment says why.
18. **Two demo nodes.** See Q1.
19. **Stale names in two change docs.** ML-26's Test cell names
    `screens/directory_translate.test.ts`, now `exchanges_translate.test.ts`
    (ML doc:135). EM doc:70 and :184 link old `roym_directory` paths. F2's
    close-out fixes the ML cell it touches anyway; the EM doc links are left
    as history ("Facts checked in the code" names its base commit).
20. **`roym_want_e2e.rs` asserts the refusals F2 removes.** Its two tests
    (`publish_to_source_refuses_a_want_with_no_network_call` at
    [:116](../../../../crates/substrate/tests/roym_want_e2e.rs#L116) and
    `a_directory_refuses_a_signed_want` at :155) and three more tests
    (`exchange_import_refuses_a_bundle_with_a_want`,
    [contract_intents.rs:349](../../../../crates/roym_web/tests/method_contract/contract_intents.rs#L349);
    `exchange_browse_with_kind_want_answers_an_empty_page`,
    [contract_browse_exchange_queries.rs:262](../../../../crates/roym_web/tests/method_contract/contract_browse_exchange_queries.rs#L262);
    `a_want_hit_is_refused`,
    [federated tests/verify.rs:102](../../../../crates/roym_federated_query/src/tests/verify.rs#L102))
    and the record-forward tests
    ([record_forward/tests.rs:106-120](../../../../crates/roym_core/src/record_forward/tests.rs#L106);
    parity scenario 297,
    [forward_record.rs:178](../../../../crates/roym_web/tests/dual_build_parity/forward_record.rs#L178);
    Hub `record_forward.test.ts:158`) flip in the step that removes each
    refusal. Each flipped test keeps its file and gets a new name that says
    what is now true. The Hub test `record_forward.test.ts:158` flips in
    S8, when the Hub code changes; in stage 1 the old Hub draws a forwarded
    want as not shown, which is safe.
21. **The exchange's own routing id is one address form.** `exchange.info`
    reports `address` as `admit::service_id`; `exchange.sources` stores the
    routing id a person gave it, `exchange.find` reports a hit's
    `sources[].source` as that source address, and `publish-to-source` uses
    its `source` as the target routing id. All of them are exchange routing
    ids (`did:key`). The plan and T27 check that a bid's `home_exchange`
    matches the wanter's `published_to` address when both came from
    different source rows for the same exchange.

### 2.3 Deviations the implementer writes

Write each one under `## Deviations` of the doc that owns the rule, naming the
code, as it is built. The owner's answers go under `## Decisions` of the EM
doc as D-EM-13 onwards.

EM doc:

1. Q1: `transaction.bids` lists one row per deal (quote id), not per bidder.
2. `exchange.publish` refuses a want after its close time with
   `data.code = "want-closed"`, and a verify failure carries the record's own
   code in `data.code` (EM-22).
3. A want's index row takes its area from the want and its price columns from
   its budget; the row gains `kind` and `closes_at_secs`; the search filter
   filters by `kind` in SQL and cuts at `closes_at_secs` (D-F2-2).
4. The library refuses an offering hit for `kind: want` with `not-a-want`
   (point 2.2-2). `MergedHit` gains `kind` and `want`.
5. No `first_page` in the answer to a published want: it needs the hard
   filters (F3) and is matching (IM-9, F4) (D-F2-17).
6. Q3: `transaction.want-closed` event and the wake on it (if (a)).
7. Q5: the withdrawal mark is written only when the exchange already holds a
   publication for that intent; with (b) it stops at the want's close time.
8. A withdrawal is sent with a queued call, and "delivered" means taken
   (point 2.2-17). The withdrawal state is stored before the enqueue, a
   target on this node's own exchange is applied in process, and a row stops
   after 5 tries with a visible state.
9. `exchange`'s schema version goes from 11 to 12 (`published_to` and the
   withdrawal marks); `published_to` holds at most 16 rows per intent.
10. Q2: `transaction` depends on `exchange` (if (a)).
16. The drive sends withdrawals before the feed reads (the EM doc's order is
    feed reads, then withdrawals), and it runs the step on a node with no
    exchange settings; a feed error cannot stop a withdrawal.
17. Withdrawals are sent for wants only. Withdrawing an offering is not sent
    to exchanges in F2 (backlog row). Offering rows of `published_to` are never
    deleted; the 16-row cap for each intent bounds them.
18. `published_to` holds at most 16 rows for one intent; a 17th new address is
    refused with `published-to-limit` before the remote call. A row also stores
    `kind`, `closes_at_secs`, `checked_at_secs` and `done`; a want row past its
    close time is marked `done` even if its withdrawal stopped.
19. A bid card over 3 open bids from one bidder DID on one want, or over 100
    open bids on one want, is refused with no reply. Automatic declines for
    both `want-unknown` and `want-closed` are capped at 5 a sender per UTC
    day; counter rows older than 2 days are pruned.
20. `transaction.close-want` signs at most 10 declines inline and leaves the
    rest to the drive (`pending_declines`). `transaction.bids` reports the
    half-accepted state `accepting` (defined with the same helper as `decline`)
    and `not-formed` for a refused half, and sorts open first before the
    200-row cap (`truncated`).
21. `transaction.bids` shows `accepted` only when both receipt halves are
    present; one unrefused accepted half is `accepting`, and a refused half is
    `not-formed`.
22. A revision of a quote must answer the same answer kind and request: for
    enquiry and demand the same request `record_id`; for a want the same
    `intent_id` only (a newer want record is allowed). The same table applies
    on the sender and the receiver.

AG doc:

11. `quote.set` takes `want: { envelope }`; the bidder's node checks the
    want and opens the conversation with the wanter before it signs (D-F2-8).
    A revision that changes the answer kind or request is refused on both
    sides; a want revision may answer a newer record of the same want
    (`intent_id` compares, not `record_id`).
12. `home_exchange` must be a `did:key` (`home-exchange-invalid`). For a quote
    that answers an enquiry the node fills it and refuses an input value
    (`home-exchange-set-by-node`) (D-F2-13). Every exchange address
    (`sources`, `published_to`, `found_at`, `home_exchange`) is the exchange's
    routing id as `exchange.info.address` reports it.
13. The as-listed check allows `home_exchange` absent or equal to the
    enquiry's `found_at` (point 2.2-12).
14. `DECLINE_CODES` gains `want-closed` and `want-unknown`.

IN doc (status `done`; record what M08F changed, as task.md asks):

15. Refusals 1 to 3 of IN-6 and the three M08D want refusals are removed;
    refusals 4 and 5 stay. Mark IN-6 in place.

## 3. What F2 meets

### 3.1 Criteria, per change doc

**Exchange and membership doc** (EM doc:848).

| Id | What F2 builds | Step | Tests (section 7.1) |
| --- | --- | --- | --- |
| EM-21 | the six refusals removed (point 2.2-1); a want published, indexed, found with `kind: want`; it leaves search at its close time and when a withdrawn version is published; kind isolation in reads | S1 to S3 | T1, T4, T5, T7 to T12, T30, T37, T38 |
| EM-22 | a want with a non-approximate area is refused with `want-area` | S2 | T6 |
| EM-23 | a bid is a quote with `answers.kind = "want"`; the wanter's node takes it only for its own active want before its close time, else declines with `want-closed` or `want-unknown` with no person action; both codes in `DECLINE_CODES`; bid limits | S1, S4, S5 | T2, T17 to T22, T40 |
| EM-24 | `transaction.bids`: the latest version of each deal, its state (including `accepting`), both sides' commitments, totals and difference, notices, sorted open first and capped | S5, S6, S8 | T3, T23, T24, T33, T40 |
| EM-25 | a revised bid replaces the old one in the list | S4, S5, S6 | T16, T24, T30 |
| EM-26 | accept one or more bids, decline others, `transaction.close-want` (at most 10 inline declines, rest by drive); the drive sends the withdrawn version to every exchange in `published_to`; an offline exchange gets it when it comes back | S2, S3, S5, S6, S7 | T13, T14, T25 to T27, T32, T39, T41 |
| EM-27 | the two-node Want-Bid test with one exchange; receipt and snapshot as in List-Search | S7 | T30 |
| EM-28 | `home_exchange` on a bid (first source); `found_at` on an enquiry, copied into `home_exchange` when `published_to` shows the offering there; addresses are exchange routing ids | S4, S6 | T15, T27, T28, T29 |
| EM-41 (rest) | story 91 | S9 | T35 |

**Value exchange doc:**

| Id | What F2 adds | Tests |
| --- | --- | --- |
| VX-3 | closed: a want is published, found, bid on, compared, revised, accepted or rejected | T30, T31, T35, T40 |
| VX-4 | closed for the public want: an exchange refuses a want whose area is not approximate; the editor warns against an address | T6, T34 |
| VX-6 | closed: Want-Bid and List-Search end in the same receipt and snapshot | T2, T30 |
| VX-52 | the record part: `home_exchange` is set from the source exchange (M08G pairs opinions) | T15, T27, T28, T29 |
| VX-56 | the bid list shows each side's commitments, totals and difference | T23, T33, T40 |

**Agreements doc:** AG-3: the Want-Bid end-to-end test (T30), and the unit test
`quote_for_an_enquiry_and_for_a_want_give_equal_receipts`
([deal/tests.rs:394-473](../../../../crates/roym_core/src/deal/tests.rs#L394))
now also runs `validate` on both quotes (T2), because it never did.

**Intents doc:** IN-6 changes in place (Deviation 15). IN-5 is unchanged.

**Multilingual doc:** ML-26: the want display hook point (T34). The row's
"Later: want display (M08F)" becomes built.

**Intent matching doc:** none (see "Change docs" above).

### 3.2 Schema versions

- `exchange` `SCHEMA_VERSION` 11 → 12
  ([app.rs:47](../../../../crates/roym_exchange/src/app.rs#L47)): the bundle
  gains a `published_to` section and, with Q5 (a) or (b), a `withdrawals`
  section. Pre-release rule: no migration; a version-11 bundle is refused.
  The index gains `kind` and `closes_at_secs` columns, but the index is not
  exported and import rebuilds it
  ([search_ops.rs:349](../../../../crates/roym_exchange/src/app/search_ops.rs#L349)).
- `transaction` `SCHEMA_VERSION` stays 12
  ([app.rs:72](../../../../crates/roym_transaction/src/app.rs#L72)): its
  exported sections do not change. The new pointer field `want_intent_id`
  uses `#[serde(default)]` and is filled again by the import from `answers`
  (point 2.2-9). The answer-kind revision guard reads the prior envelope's
  `answers`; it adds no field. S0 checks that the bundle carries no pointer
  rows as JSON; if it does, the version goes to 13.
- `catalog`: no change.

## 4. Behaviour-change audit

Every wire or behaviour change. Everything not listed stays the same.

| # | Change | Who sees it |
| --- | --- | --- |
| B1 | `exchange.publish` takes a want. It refuses an active want past its close time (`-32602`, `data.code = "want-closed"`). A verify failure carries the record's code in `data.code` when it has one (for example `want-area`). A withdrawn version of an unknown intent writes no mark | publishers; other nodes |
| B2 | `exchange.search` with `kind: want` answers wants; with `kind: offer` (the default) it answers offerings only, as today. A want is listed until its close time. The price filter compares a want's budget. A `kind` column in the read filter keeps wants and offerings from sharing the read limit | searchers |
| B3 | `exchange.import` takes a bundle with wants | operators restoring |
| B4 | `exchange.publish-to-source` takes a want, and on success writes a `published_to` row (offerings too). An intent has at most 16 rows; a new 17th address is refused with `published-to-limit` before the remote call | publishers |
| B5 | New local owner method `exchange.published-to { intent_id }` → `{ rows: [{ address, record_id, published_at_secs, withdrawn, withdrawal?: { record_id, tries, stopped } }] }`, at most 16 rows | Hub; `transaction` (Q2 (a)) |
| B6 | The exchange drive sends a withdrawn want version to every live `published_to` exchange: it starts from the indexed live want rows whose close time has not passed (never from `catalog intent.list`), sorted by `checked_at_secs` oldest first, calls `catalog intent.get` once for each intent id and reuses the answer, marks a past-close row `done` before the `stopped` skip, skips a `stopped` row, rotates rows with `checked_at_secs`, runs before the feed work and on a node with no exchange settings, examines at most 100 rows and spends at most 1 s on examining a drive (`again` while rows remain), sends at most 20 withdrawals, starts at most 2 queued sends per drive (every enqueue branch counts) while 2.5 s of the 5 s wake remains, applies an own-exchange withdrawal in process only on success, stores its withdrawal state before the call, and stops a row after 5 tries with a visible state. Offerings are not sent and their rows are never deleted (backlog row) | exchanges the person published to |
| B7 | (Q3 (a)) The exchange wakes on `transaction.want-closed` too | node |
| B8 | (Q5 (a)) An exchange keeps a withdrawal mark only when it already held the intent; an older version of that withdrawn intent is refused as stale. With Q5 (b), the mark stops at the want's close time | publishers; replayers |
| B9 | `exchange.find` with `kind: want` returns wants. A want hit for `kind: offer` stays refused (`not-an-offering`); an offering hit for `kind: want` is refused (`not-a-want`). Each hit carries `kind`, and a want hit carries `want` (description, area, window, close time, gives, budget) | searchers' Hub |
| B10 | A record forward takes a want, on the sender; the receiver's Hub draws it | chat |
| B11 | `answers.kind = "want"` is valid in a quote, on the sender and the receiver. A node from before F2 refuses such a card (pre-release: no compatibility) | every node |
| B12 | `home_exchange` is valid when it is a `did:key`; any other value is refused with `home-exchange-invalid`. All exchange addresses are routing ids as `exchange.info.address` reports them | every node |
| B13 | `quote.set` takes `want: { envelope }` in place of `enquiry_record_id` or `demand`, and opens (or finds) the direct conversation with the want's `conversation_address`. It refuses: a want that does not verify (`want-not-verified`), not a want (`not-a-want`), not active or past its close time (`want-closed`), the issuer is me (`own-want`). A new version must answer the same request (enquiry/demand: same `record_id`; want: same `intent_id`, newer want record allowed); the sender and `store_received_quote` apply the same table and refuse any other kind or reference | bidders |
| B14 | The wanter's node, on a bid card: a bid for a want it does not hold → declined `want-unknown`; withdrawn or past its close time → declined `want-closed`; both with no person action, after the card loop, and both count against the sender's 5-a-day auto-decline cap. A bid on an older version is taken with the notice `answers-earlier-version`. A catalog transport error defers the card up to `MAX_DEFER_SECS`; over the bid limits below, the card is refused with no reply | bidders (they see the decline card) |
| B15 | `DECLINE_CODES` gains `want-closed` and `want-unknown`; the Hub has a sentence for each | both parties |
| B16 | New local method `transaction.bids { intent_id }` (see D-F2-10 for the output): all states including `accepting`, totals, notices, sorted open first before the 200-row cap, and `truncated` | Hub; `roymctl` |
| B17 | New local method `transaction.close-want { intent_id }` → `{ withdrawn_record_id, declined: [quote_id], pending_declines: n, already_closed: bool }`; it writes ledger rows for every open bid, tries at most 10 declines inline, leaves the rest to the drive, and can be called again safely | Hub; `roymctl` |
| B18 | `EnquiryPayload` gains `found_at` (optional `did:key`); `enquiry.set` and the as-listed tap take it | List-Search parties |
| B19 | (Q2 (a)) A quote that answers an enquiry gets `home_exchange = found_at` when the author's `published_to` holds a live row for that offering at that address; otherwise it is absent. An input `home_exchange` for such a quote is refused (`home-exchange-set-by-node`). `transaction` depends on `exchange` | List-Search parties |
| B20 | The as-listed automatic acceptance allows `home_exchange` absent or equal to its own enquiry's `found_at` | as-listed buyers |
| B21 | Hub: a Wants tab (lazy chunk): list, editor, publish, bids side by side (no Decline on `accepting` or `not-formed`, a `truncated` notice, `pending_declines` message), Accept, Decline, Suggest changes, Close; the Exchanges tab has an Offerings/Wants switch and a want hit with Bid; the quote form has a bid mode; the quote card says "Your bid on a want" on the bidder's side and "Answers your want: <title>" on the wanter's side; the Listings screen asks for offerings only | people |
| B22 | `roymctl`: `roym exchange find --kind want`, `roym transaction bids <intent_id>`, `roym transaction close-want <intent_id>`, `roym transaction quote --want <file>` | operators, tests |
| B23 | Bid limits: at most 3 open bids from one bidder DID on one want, at most 100 open bids on one want; over a limit the card is refused with no reply. At most 5 automatic declines a sender a day for both `want-unknown` and `want-closed`; over the cap no decline is sent; counter rows older than 2 days are pruned | bidders |

Not changed: the wire tables of `exchange`, `transaction` and `catalog` (no new
wire method; `exchange.published-to`, `transaction.bids` and
`transaction.close-want` are local); the publication limits (a want and an
offering share them); the admission rule (EM-9; a want's area is already used,
point 2.2-4); `shop.*` (refusals 4 and 5 of IN-6 stay); the deal states, the
agreement receipt, the progress snapshot and acceptance; Suggest changes
(AG-52); the client's trust labels (EM-16); the 768 KiB page cap; F1b's drive
rules for authorities; withdrawing an offering is not sent to exchanges (F2
sends withdrawals for wants only).

## 5. Decisions this plan makes

### D-F2-1. Remove the six refusals, each in its own step

Each refusal of point 2.2-1 goes in the step that builds what replaces it, and
its tests flip in that step (point 2.2-20). `refuse_want` is deleted (no
caller remains). The code word `want-not-published` disappears from code and
the Hub catalogs; `rg -n 'want-not-published' crates apps` finds nothing at the
end of S3 except in the old-word guard (if one is added) and the change docs.

### D-F2-2. A want's index row

In `crates/roym_core/src/intent.rs` add:

```rust
impl IntentPayload {
    /// The areas an intent is matched and listed by: a want's one area, or
    /// an offering's service areas.
    pub fn areas(&self) -> Vec<Area> { ... }   // the body of admission::intent_areas
    /// The time after which a want takes no bid; `None` for an offering.
    pub fn closes_at_secs(&self) -> Option<u64> { ... }
}
```

`admission.rs` and `build_index_rows` both call `payload.areas()`.
`BrowseColumns` ([columns.rs:21-36](../../../../crates/roym_core/src/browse/columns.rs#L21))
gains `kind: IntentKind` and takes a want's budget as `price_currency`,
`price_min_minor` and `price_max_minor` (all from `budget.max_minor`), so the
existing price clauses
([reads.rs:116-125](../../../../crates/roym_core/src/browse/reads.rs#L116))
mean "a budget of at least min and at most max". `BrowseIndexRow`
([search_ops.rs:37-65](../../../../crates/roym_exchange/src/app/search_ops.rs#L37))
gains `closes_at_secs: u64` (`u64::MAX >> 11` for an offering, the same
`2^53 - 1` as `OPEN_LISTED_UNTIL_SECS`, so it stays an exact JSON number). The
search filter ([search_ops.rs:209-215](../../../../crates/roym_exchange/src/app/search_ops.rs#L209))
takes the query kind and adds `kind` and `closes_at_secs > now` to
`listed_clauses`. `exchange_filter` passes `ctx.query.kind()`, so results,
facets and `count_other_currency` all filter by kind in SQL. This is a column
of its own, not part of the listed window, so the F1a and F1b window rewrites
need no change.

`BrowseItem` gains `closes_at_secs: Option<u64>`. `evaluate`
([eval.rs:76-84](../../../../crates/roym_core/src/browse/eval.rs#L76)) answers
`NoMatch` when `item.kind != query.kind()`, when the item is not active, or when
it is a want and `closes_at_secs <= now`; it stays as the second line after
the SQL kind filter. The shop keeps its early return for
`kind: want`. The exchange's early return at `browse_ops.rs:58` goes.

### D-F2-3. The library and the hit know the kind

- `verify_outcomes(local, outcomes, trusted, kind, now_secs)` and
  `verify_candidate(envelope, kind, now)`: a want for `Offer` →
  `not-an-offering`; an offering for `Want` → `not-a-want`.
- `MergedHit` gains `kind: IntentKind` and `want: Option<WantView>`, where
  `WantView { description: LocalText, area: Area, window: TimeWindow,
  closes_at_secs: u64, gives: Vec<GiveEntry>, budget: Option<Budget> }` is
  built from the verified payload, never from the source's row.
- `check_result` ([check.rs:19-58](../../../../crates/roym_core/src/browse/check.rs#L19))
  takes the kind: a want hit is checked for kind and status and has no price,
  `shop_address` or `can_agree_as_listed`.
- `exchange.find`'s merge keeps the first source (merge order) as today; the
  Hub reads `sources[0].source` as the source exchange (EM doc:464).

### D-F2-4. `exchange.publish` and wants

In order, inside the existing function
([publication_ops.rs:117-226](../../../../crates/roym_exchange/src/app/publication_ops.rs#L117)):
after verify, `validate_publishable` drops `refuse_want`; a want whose
`closes_at_secs <= now` and whose status is `Active` is refused with
`want-closed` (a withdrawn version is still taken, at any time). A failed
verify answers `invalid_params(reason)` with `data.code` set when
`IntentVerdict.code` is `Some`. `IntentVerdict` gains `code: Option<String>`,
set from `IntentError::code()` where `validate` or `validate_times` fails
([intent.rs:575-580](../../../../crates/roym_core/src/intent.rs#L575)).
`#[serde(default, skip_serializing_if = "Option::is_none")]`, so the
`intent.verify` answer only gains a field.

A withdrawal mark is written only when `existing_row` is `Some` (the exchange
already holds a publication for that intent); a withdrawn envelope for an
unknown intent writes nothing, as today. The mark is one row per withdrawn
intent in the new `withdrawals` collection, keyed `intent_id`:
`WithdrawalMark { intent_id, record_id, issued_at_secs, received_at_secs,
closes_at_secs? }`. `check_not_stale` reads it like a stored publication, so an
older active version is refused after the withdrawal. With Q5 (b), a mark is
enforced only while `closes_at_secs > now`; the prune deletes marks with the
same retention floor as publications (or past their close time under (b)). The
new helpers live in `publication_ops/marks.rs`; `publish` only gains one call
and stays under 100 lines.

### D-F2-5. `published_to`

A client-half collection in `exchange`, key `<intent_id>|<address>`, with
indexes on `intent_id`, `kind`, `withdrawn` and `done` (the payload carries
them) so one intent's rows and the live withdrawn-want rows are read from an
index, without scanning the collection:

```text
PublishedToRow {
  intent_id, address,   // address is the exchange routing id as exchange.info reports it
  kind,                 // IntentKind of the intent
  closes_at_secs: u64?, // a want's close time; None for an offering
  record_id,            // the last version this exchange took
  published_at_secs,
  checked_at_secs,      // last drive that examined this row (oldest checked first)
  withdrawn: bool,      // the taken version is a withdrawn one
  done: bool,           // no more withdrawal work (a want past its close time)
  withdrawal: {
    record_id, key, queued_at_secs, tries: u32, stopped: bool
  }?                    // a withdrawal in flight or stopped after 5 tries
}
```

`exchange.publish-to-source` writes the row after the remote `exchange.publish`
answers success, for an offering or a want, active or withdrawn; it parses the
signed envelope once to take `kind` and `closes_at_secs`. A new address for an
intent already holding 16 rows (`MAX_PUBLISHED_TO_PER_INTENT`) is refused with
`-32602` and `data.code = "published-to-limit"` before the remote call;
updating an existing address is allowed. "Live" means `withdrawn == false &&
done == false`. `exchange.published-to { intent_id }` (local, owner) lists all
rows of one intent (at most 16) with their `withdrawn` and `withdrawal` fields
(its answer omits the internal key and `checked_at_secs`). A row stays when its
source is removed, because the intent is still published there. Rows are
exported (section 3.2). A want row whose taken version is `withdrawn` is
deleted 30 days after that. Offering rows are never deleted, because their
withdrawal is not sent; the 16-row cap for each intent bounds them.

### D-F2-6. Sending a withdrawal

New module `crates/roym_exchange/src/app/drive/withdrawals.rs`. `drive_until`
runs it in its own function at the start of every drive, before the feed work
and on both settings paths: when the node has no exchange settings it runs
this step and returns `rounds: 0, again: <step result>`; when the feed work
fails, this step has already run. It shares the drive's 3 s deadline and the
wake's 5 s limit. This changes the EM doc order ("feed reads, then
withdrawals"). The step sends withdrawals for **wants only**; an offering's
withdrawal is not sent to exchanges in F2 (backlog row).

```text
MAX_WITHDRAWALS_PER_DRIVE = 20; MAX_SENDS_PER_DRIVE = 2
MAX_ROWS_EXAMINED_PER_DRIVE = 100; EXAMINE_BUDGET_MS = 1000
rows = published_to rows with filter { kind: "want", withdrawn: false, done: false }
       // indexed read, oldest checked_at_secs first, then published_at_secs, with
       // limit MAX_ROWS_EXAMINED_PER_DRIVE + 1 (the extra row only says "more remain")
       // no catalog list and no paging; cache catalog intent.get by intent_id this drive
work = 0; sends = 0; examined = 0; again = false; current_by_intent = {}
if len(rows) > MAX_ROWS_EXAMINED_PER_DRIVE: again = true
for row in rows (the first MAX_ROWS_EXAMINED_PER_DRIVE only):
  if examine_elapsed_ms > EXAMINE_BUDGET_MS: again = true; break
  examined += 1
  if row.closes_at_secs <= now:
      row.done = true; row.checked_at_secs = now; store; continue   // even if stopped
  if row.withdrawal is Some and row.withdrawal.stopped:
      row.checked_at_secs = now; store; continue                    // not work
  current = current_by_intent.get(row.intent_id)
            or catalog intent.get(row.intent_id)  // call once per intent_id per drive
  if current is None or current.status != Withdrawn:
      row.checked_at_secs = now; store; continue
  if work == MAX_WITHDRAWALS_PER_DRIVE: again = true; break
  work += 1
  if row.address == own exchange routing id:
      if row.withdrawal is None or row.withdrawal.record_id != current.record_id:
          row.withdrawal = { record_id: current.record_id, key: "", queued_at_secs: now,
                             tries: 0, stopped: false }
      match publish_in_process(current.envelope, owner):
        Ok  -> row.record_id = current.record_id; row.withdrawn = true;
               row.withdrawal = None; row.checked_at_secs = now; store
        Err -> row.withdrawal.tries += 1;
               row.withdrawal.stopped = row.withdrawal.tries >= 5;
               row.checked_at_secs = now; store
      continue
  if row.withdrawal is None or row.withdrawal.record_id != current.record_id:
      if sends == MAX_SENDS_PER_DRIVE or elapsed_wake_ms > 2500 or deadline passed:
          again = true; break
      key = short digest of (address, current.record_id, tries) <= 256 bytes
      row.checked_at_secs = now
      store row.withdrawal = { record_id: current.record_id, key, queued_at_secs: now,
                               tries: 0, stopped: false }        // BEFORE the call
      enqueue_tracked(Service(address), exchange interface, "invoke",
                      exchange.publish { envelope: current.envelope },
                      idempotent, idempotency_key = key,
                      retry_until_secs = now + 30 days)
      sends += 1
      on Err: tries += 1; stopped = tries >= 5; store (no reply)
  else:
      if row.withdrawal.stopped: continue
      match queued_status(row.withdrawal.key):
        Delivered          -> row.record_id = row.withdrawal.record_id;
                              row.withdrawn = true; row.withdrawal = None;
                              row.checked_at_secs = now; store
        Pending | Deposited -> row.checked_at_secs = now; store
        Rejected | GivenUp -> if sends == 2 or no time left: again = true; break
                              tries += 1
                              if tries >= 5: stopped = true; checked_at = now; store
                              else:
                                a new key from (address, record_id, tries)
                                row.withdrawal = { record_id, key, queued_at_secs: now,
                                                   tries, stopped: false }
                                row.checked_at_secs = now; store BEFORE call
                                enqueue_tracked(... new key ...); sends += 1
        None               -> if sends == 2 or no time left: again = true; break
                              tries += 1
                              if tries >= 5: stopped = true; checked_at = now; store
                              else:
                                row.checked_at_secs = now; store
                                enqueue again with the SAME key (idempotent);
                                sends += 1
again |= work == MAX_WITHDRAWALS_PER_DRIVE or budget remain
```

The step starts from `published_to`, not from `catalog`: it reads the indexed
live want rows whose close time has not passed, sorted by `checked_at_secs`
oldest first, then `published_at_secs`. It calls `catalog intent.get` once for
each `intent_id` in a drive and reuses that answer for the intent's other
exchange rows; after checking a row, it stores `checked_at_secs = now` so rows
rotate and a later withdrawn want is reached within a bounded number of drives
even when many active wants exist. One drive examines at most
`MAX_ROWS_EXAMINED_PER_DRIVE` = 100 rows (the read has that limit plus one) and
stops looking at rows after `EXAMINE_BUDGET_MS` = 1 000 ms from the start of
the step (sends are bounded by their own 2.5 s rule below). So a person with
1 600 active want rows costs at most 100 row reads, 100 `checked_at_secs`
writes and 100 `intent.get` calls in a drive, and the feed work after the step
still runs in the same drive when no send was started. Because rows rotate by
`checked_at_secs`, every row is reached in `rows / 100` drives, and `again`
asks for the next drive at once while rows remain. A row past its close time is marked `done`
before the `stopped` skip and is never read again, so 1 000 delivered or
past-close rows (even a stopped row whose want has now closed) cost nothing on
later drives. A row with `withdrawal.stopped` is skipped and is not work. The
step counts only rows where the current catalog version is withdrawn (never
active rows or offerings). Each row's `withdrawal` field is stored **before**
the `enqueue_tracked` call, so a call cut by the guest's time limit keeps the
fixed key and the next drive polls or retries it. `enqueue_tracked` is
try-then-queue and its first probe can take up to 2 s, so at most 2 sends start
in one drive and only while at least 2.5 s of the 5 s wake limit remain
(elapsed since drive start <= 2.5 s); every branch that calls `enqueue_tracked`
(first send, `Rejected`/`GivenUp` retry, `None` re-enqueue) increases `sends`,
and the check between rows stops before the limit. A target equal to this
exchange's own routing id is applied in process with the owner as caller: the
row is marked `withdrawn` only when the in-process publish answers success. On
an error it counts a try under the same 5-try stop rule and stays listed. Any
other `enqueue_tracked` refusal or `Rejected`/`GivenUp` counts a try; after 5
tries the row keeps `stopped: true` and `published-to` shows it. A
`queued_status` of `None` (row aged out or restored without the host outbox)
re-enqueues with the same key, counting one try and one send. The key is
`wd:<tries>:<sha256-hex>` (or another short digest), always <= 256 bytes even
for a 256-byte address; T13 asserts this. A want also leaves every exchange at
its close time with no call (D-F2-2). A unit test with `TestHost` checks the
deadline and the fake 2 s enqueue (T13), using a small time source passed to
the step so the test advances time without sleeping.

### D-F2-7. The wanter's checks on a bid card

In the `Answers::Want` arm of `file_quote_card`
([sync/cards.rs:156](../../../../crates/roym_transaction/src/app/sync/cards.rs#L156)),
call a new function in `crates/roym_transaction/src/app/sync/cards/want.rs`:

```text
fn check_bid(host, row, envelope, payload, owner, issuer, now) -> BidCheck
  if payload.counterparty_did != owner        -> Refuse("bid for another person")
  match call_sibling(catalog, "intent.get", { intent_id }) {
    Err(Refused(e))                           -> Refuse(e.message)
    Err(Transport | BadReply)                 -> defer_or_refuse(... "catalog unavailable")
    Ok(None) or kind != Want                  -> if sender's auto-decline count
                                                 today >= 5 -> Refuse("auto-decline-limit")
                                                 else -> Decline("want-unknown")
    Ok(Some(want)) if status != Active
      or closes_at <= now                     -> if sender's auto-decline count
                                                 today >= 5 -> Refuse("auto-decline-limit")
                                                 else -> Decline("want-closed")
    Ok(Some(want))                            -> if open bids from this bidder
                                                  on this want >= 3 -> Refuse("bidder-limit")
                                                 if open bids on this want >= 100
                                                  -> Refuse("want-bid-limit")
                                                 if want.record_id != answers.record_id
                                                  -> Take { notice: answers-earlier-version }
                                                 else -> Take
  }
```

`Refuse` calls `refuse_card` as other arms do. A catalog transport error or
bad reply uses `defer_or_refuse` (as the demand arm does): leaves the card
unfiled until `MAX_DEFER_SECS` after its issue time and then refuses it; it
never sends a decline. `Decline` files the card as for `Take` (so the quote is
held) and writes a ledger row `want-decline:<quote_record_id>` with the code.
After the card loop, `sync_at` and `drive` call `want_bids::decline_waiting`,
beside `as_listed_ops::answer_waiting`, which sends each with
`decline_with_code` and deletes the row; a failed send keeps the row for the
next run. `now` is the time the card is filed. The check runs once per quote
version.

Limits, all checked before filing the card and with no reply over a limit:

- At most 3 open bids (`MAX_OPEN_BIDS_PER_BIDDER`) from one bidder DID on one
  want. Count existing quote pointer rows with `want_intent_id`, `mine: false`
  and the same `issuer`; a revision with the same `quote_id` is not a new bid.
- At most 100 open bids (`MAX_OPEN_BIDS_PER_WANT`) on one want.
- For both automatic decline codes, `want-unknown` (no held want, or not a
  want) and `want-closed` (withdrawn or past its close time), at most 5 auto-declines
  (`MAX_AUTO_DECLINES_PER_DAY`) per sender DID per UTC day, counted in one
  ledger counter row `want-decline-count:<sender_did>:<day_start_secs>`. The
  counter increments when a `want-decline:` ledger row is written for either
  code. Over the cap the card is refused with no reply and no decline ledger
  row is written. `want_bids::decline_waiting` prunes at most 100 counter rows
  whose day is older than 2 days on each run. T40 checks the cap for a
  withdrawn want and the prune.

The open-bid counts use the same state helper as D-F2-10. The first values
are in B23 and section 8.

### D-F2-8. `quote.set` with a want

`QuoteSetInput` gains `want: Option<QuoteWantRef>` with
`QuoteWantRef { envelope: String }`, `deny_unknown_fields`.
`resolve_quote_target` gains the arm `(None, None, Some(want))` in a new
function `quote_ops/want.rs::load_verified_want`:

1. `intent::verify_envelope(envelope, now)`; refuse `want-not-verified`.
2. kind `Want`, else `not-a-want`; status `Active` and `closes_at_secs > now`,
   else `want-closed`; issuer `!= owner`, else `own-want`.
3. `conversation.open { address: want.conversation_address }` (sibling;
   `transaction` depends on `conversation`). It opens the direct
   conversation or returns the one that exists
   ([messages.rs:180-190](../../../../crates/roym_conversation/src/app/messages.rs#L180)).
   `conversation` has no "get one conversation" method, so the node opens
   it itself; the input cannot name a conversation with another peer.
4. Target: the returned `conversation_id`, `counterparty_did = issuer`,
   `answers = Answers::Want { intent_id, record_id }`.

A new version of a bid opens the same conversation again and gets the same
id. The conversation id is shared by both nodes; the receiver refuses a card that
names another ([sync/cards.rs:101-103](../../../../crates/roym_transaction/src/app/sync/cards.rs#L101)).
A quote answers the same request for all its versions. One helper
`same_request(prior, new)` is used in `resolve_quote_sequence` on the sender
(refusing `-32602`) and in `store_received_quote` on the receiver (refusing
the card):

| Prior answer | New answer allowed when |
| --- | --- |
| `Enquiry { record_id }` | `Enquiry` with the same `record_id` |
| `Demand { record_id }` | `Demand` with the same `record_id` |
| `Want { intent_id, record_id }` | `Want` with the same `intent_id`; a newer `record_id` of the same want is allowed |
| any other kind change | never |

The prior answers are read from the pointer row's stored envelope `answers`
(not concealed). The revision guard (point 2.2-10) uses `want_intent_id` for
a bid and applies this same table on both sides. A bid needs no enquiry, so
the first quote card is the first message of the conversation; first contact
needs the wanter's node online once (EM doc question 7 (a)).
`terms.intent_id` stays the bidder's own choice (for example the bidder's own
offering) and is not checked against the want.

### D-F2-9. `want_intent_id` on the pointer row

`RecordPointerRow` gains `want_intent_id: Option<String>`, set from
`Answers::Want` in the three builders of point 2.2-9. `QuoteView` and
`QuoteListItem` gain it too, so the Hub can tell a bid from another quote.
The answer-kind revision guard in D-F2-8 reads the stored envelope and adds
no field.

### D-F2-10. `transaction.bids`

Input `{ intent_id }`, `deny_unknown_fields`. Reads all QUOTES rows with the
filter `{ "want_intent_id": intent_id, "mine": false }` (read with the state
helper; a row without an index, as
[decline_ops.rs:390](../../../../crates/roym_transaction/src/app/decline_ops.rs#L390)
does), computes each row's state, sorts open rows first and then by
`updated_at_secs` newest first, and keeps at most 200 rows; `truncated` is true
when rows were left out. For each kept row, load the held quote with
disclosures (`disclosures::load_quote`). Output (EM doc:435-446, with Q1 (a)):

```text
BidsOutput {
  intent_id, latest_record_id,           // latest_record_id from catalog intent.get
  bids: [ BidView {
    conversation, bidder_did, quote_id, quote_record_id, sequence,
    state: "open" | "accepting" | "accepted" | "declined" | "expired" | "not-formed",
    decline_code?: string,
    answers_record_id,
    gives: [Commitment], receives: [Commitment],   // from the wanter's side
    totals: { gives_minor, receives_minor, currency }, difference_minor,
    quote_expires_at_secs, home_exchange?,
    notices: [ "kind-not-in-gives" | "answers-earlier-version"
             | "home-exchange-not-published" | "totals-overflow" ]
  } ],
  truncated: bool
}
```

`state` in order: `not-formed` when the writer refused it, or when a stored
counterparty half was refused (the agreement row has a counterparty half but
`has_unrefused_counterparty_half(host, quote_id)` is false because of a
`refused:<record_id>` ledger row or a non-deal-level `NotFormed` snapshot);
`accepted` when an agreement row exists for the quote with both receipt
halves; `accepting` when `has_unrefused_counterparty_half(host, quote_id)` is
true and the quote-author half is absent; `declined` when
`declined_at_secs` is set; `expired` when `quote_expires_at_secs <= now`;
else `open`. The Hub does not offer Decline on `accepting` or `not-formed`.
Totals use a new pure function
`roym_core::deal::side_totals(commitments, me) -> SideTotals`, with the rule of
`dealTotals` ([deal_totals.ts:24-39](../../../../crates/roym_web/ui/src/deals/deal_totals.ts#L24))
and `checked_add` (overflow → the field is absent and a notice
`totals-overflow` is added). `kind-not-in-gives`: a commitment the wanter gives
whose resource kind is not in the want's `gives` (a notice, not a refusal).
The Hub shows `truncated` when rows were cut.

### D-F2-11. `transaction.close-want`

Input `{ intent_id }`. Steps, each safe to repeat:

1. `catalog intent.get`; not a want of mine → `-32602 want-unknown`.
2. If its status is not `Withdrawn`, `catalog intent.withdraw` (sibling). A
   withdrawn want is not withdrawn again (`already_closed: true`).
3. For every row of `transaction.bids` in state `open`, write the ledger row
   `want-decline:<quote_record_id>` with code `want-closed` (one cheap write
   each; keep an existing row). Then try at most 10 inline
   `decline_with_code` calls (`MAX_INLINE_CLOSE_DECLINES`), deleting each
   ledger row that succeeds. A failure keeps its row for
   `want_bids::decline_waiting`; `pending_declines` is the number of rows
   still waiting. `declined` lists the quote ids sent inline (at most 10).
   Bids in `accepting` or `accepted` are not declined.
4. (Q3 (a)) Record `transaction.want-closed` with subject `intent_id`.

Output `{ withdrawn_record_id, declined: [quote_id], pending_declines: n,
already_closed: bool }`. Accepted bids are agreements and are not touched. A
bid that arrives later is declined by D-F2-7 (`want-closed`). A second call
writes no new declines and sends nothing new. In `decline_waiting`, a refusal
that says a quote is already accepted is final: delete its ledger row instead
of keeping it for every drive.

### D-F2-12. Decline codes

`DECLINE_CODES` ([decline.rs:24-25](../../../../crates/roym_core/src/transaction/decline.rs#L24))
gains `want-closed` and `want-unknown`. The doc comment changes to "the
owner's node or the wanter's node sets one when it declines on its own". The
Hub's sentence table ([deal_decline.ts:24-37](../../../../crates/roym_web/ui/src/cards/templates/deal_decline.ts#L24))
gains both, in `en.ftl` and `hi.ftl`.

### D-F2-13. `home_exchange`

`DealTerms::validate` and `SignedTerms::validate_visible` accept a value that
`person::is_did_key` accepts, else `DealError::HomeExchangeInvalid`
(`home-exchange-invalid`). `HomeExchangeNotSupported` is deleted. In
`quote.set`:

- a bid: the input value is used as given (the Hub sends the hit's first
  source, or the match notification's `source_exchange` in F4);
- an answer to an enquiry: an input value is refused with
  `home-exchange-set-by-node`; the node sets
  `home_exchange_for(enquiry.found_at, terms.intent_id)` (below);
- an answer to a demand: absent, as today.

`home_exchange_for` (new, `quote_ops/home.rs`): `found_at` is `None` → `None`;
else call `exchange.published-to { intent_id }` (Q2 (a)); a live row with
`address == found_at` → `Some(found_at)`; else `None`. A sibling error → `None`
and a warning (a deal must not fail because the client half did not answer).
The as-listed answer
([as_listed_ops/answer.rs](../../../../crates/roym_transaction/src/app/as_listed_ops/answer.rs))
sets the field with the same function after `terms_from_offering`.

All exchange addresses are the exchange's routing id as `exchange.info.address`
reports it: `exchange.sources[].did`, `published_to.address`, `home_exchange`,
`found_at`, `sources[0].source` and `source_exchange` use that same `did:key`.
S0 confirms the forms, and T27 checks a wanter publishing with the id from one
source row and a bidder finding it through another source row for the same
exchange: the bid's `home_exchange` matches, so no `home-exchange-not-published`
notice appears.

### D-F2-14. `found_at` and the as-listed check

`EnquiryPayload` ([transaction.rs:140-170](../../../../crates/roym_core/src/transaction.rs#L140))
gains `found_at: Option<String>` (`serde(default, skip_serializing_if)`);
`validate` refuses a value that is not a `did:key` (`found-at-invalid`).
`EnquirySetInput` ([enquiry_ops.rs:30-51](../../../../crates/roym_transaction/src/app/enquiry_ops.rs#L30))
gains `found_at`. The as-listed counterparty check compares every term except
`home_exchange`, and then requires `home_exchange` to be `None` or equal to its
own enquiry's `found_at`. The test of point 2.2-12 keeps every other field.

### D-F2-15. The want display hook point (ML-26)

New `crates/roym_web/ui/src/wants/want_text.ts` with `drawWantText(host, want,
versions)`, a `recordText` call
([record_text.ts:91](../../../../crates/roym_web/ui/src/records/record_text.ts#L91))
with `textFields(["title", "summary", "description"])` and the card key
`want:<intent_id>`, as `drawOfferingText` does
([offering_text.ts:37](../../../../crates/roym_web/ui/src/shop/offering_text.ts#L37)).
It draws every want: the search hit, the Wants list, the bid list header, the
quote card's answer line and a forwarded want in chat. Tests: a
new `describe("the want display hook point")` in `shop/hook_points.test.ts`
with the four cases of the offering hook point.

### D-F2-16. The Hub

- `main.ts`: a **Wants** tab, a lazy chunk like `listings`, `shop` and
  `wallet` ([main.ts:171-186](../../../../crates/roym_web/ui/src/main.ts#L171));
  `navigation.ts` gains `wants` in `TabStateMap`.
- New folder `crates/roym_web/ui/src/wants/`:
  - `screen.ts`: `intent.list { kind: "want" }`, one card per want with its
    state (open, closed, past its close time), its `published_to` rows, and
    buttons New, Publish, Bids, Close.
  - `editor.ts`: the Q6 fields; builds `intent.set { kind: "want", want: … }`;
    an area is a `Named` label or a circle (centre rounded to 0.01°, radius at
    least 1 km, as IN-5); a warning under the area label and the description
    ("Do not write a street address. Everyone can read a published want.").
    Server refusal codes of IN-5 map to messages.
  - `publish.ts`: a checkbox per source (`exchange.sources`) and one Publish;
    calls `exchange.publish-to-source` per ticked source; shows the refusal
    words of `publishRefusalWords` (`exchanges/membership.ts`).
  - `bids.ts`: `transaction.bids`, one column per bid on a wide screen and one
    card per bid on a narrow one; each shows the bidder, both sides with
    `renderDealTotalsBlock`
    ([deal_totals.ts:61](../../../../crates/roym_web/ui/src/deals/deal_totals.ts#L61)),
    the version summary, the notices, and Accept (`agreement.accept`), Decline
    (`deal.decline`), Suggest changes (opens the conversation with the prefix,
    as [messages.ts:1085](../../../../crates/roym_web/ui/src/screens/messages.ts#L1085))
    and Open chat. Decline is not offered when state is `accepting` or
    `accepted`. When `truncated` is true the list shows a notice. Close calls
    `transaction.close-want` after a confirm; if `pending_declines` is above
    zero the card says "closing, N still to answer". `published-to` rows show
    a stopped withdrawal.
- Exchanges tab: new `exchanges/kind_switch.ts` (Offerings / Wants, sent as
  `query.kind`) and `exchanges/want_hit.ts` (the want card: want text, area
  label, window, close time, gives, budget, source exchange, Bid). Bid opens
  the quote form in bid mode; after the send, the Hub opens the conversation
  that `quote.set` answers.
- Quote form: `openQuoteForm` takes an optional `bid: { envelope,
  homeExchange, wantTitle }`; on send it puts `want` in place of
  `enquiry_record_id` and `terms.home_exchange`. The form shows "Bid on: <want>
  — found on <exchange name>".
- Quote card: for `answers.kind === "want"`, the bidder's side (role
  `quote-author`) draws "Your bid on a want" with no title, and the wanter's
  side (role `counterparty`) draws "Answers your want: <title>" from a local
  `intent.get` lookup of the want (falling back to "Answers your want" when
  the title is not found). No want envelope is stored with the bid and no new
  collection is added.
- Enquiry and as-listed tap from a search hit send `found_at` (the hit's first
  source); from a shop page or a forwarded record, no `found_at`.
- `record_forward.ts`: a verified want is drawn with `drawWantText`; the
  `record-forward-want-not-shown` message goes. The Hub test flips in S8; in
  stage 1 the old Hub shows a forwarded want as not shown.
- Listings screen: `intent.list { kind: "offer" }` (point 2.2-13).

### D-F2-17. What waits for later slices

- `first_page` in the answer to a published want (EM doc:341) needs the hard
  filters (F3) and is the matching rule IM-9 (F4). F2's publish answer is
  F1a's `PublishOutput`.
- `inbox_address` on an intent, match notifications, the Matches list: F4.
- Forwarded wants to friends: F5.
- Withdrawing an offering is not sent to exchanges; only wants are sent
  (backlog row).

### D-F2-18. Where the new code goes

| Code | File |
| --- | --- |
| `areas()`, `closes_at_secs()` | `roym_core/src/intent.rs` (607 lines; `roym_core/src/transaction.rs` is 578) |
| `side_totals` | new `roym_core/src/deal/totals.rs` |
| `Answers::Want` and `home_exchange` checks | `roym_core/src/transaction.rs`, `deal.rs`, `deal/sd.rs` |
| `WantView`, kind in the hit | `roym_federated_query/src/merge.rs`, `verify.rs` |
| want index, kind and close columns | `roym_exchange/src/app/search_ops.rs` (398) |
| `published_to`, `published-to` | new `roym_exchange/src/app/published_to.rs` |
| withdrawal sending | new `roym_exchange/src/app/drive/withdrawals.rs`; `drive.rs` gains one call |
| withdrawal mark (Q5) | new `roym_exchange/src/app/publication_ops/marks.rs`; `publication_ops.rs` gains one call |
| `quote.set` want arm | new `roym_transaction/src/app/quote_ops/want.rs` (`quote_ops.rs` is 728) |
| `home_exchange_for` | new `roym_transaction/src/app/quote_ops/home.rs` |
| the bid card check | new `roym_transaction/src/app/sync/cards/want.rs` |
| `bids`, `close-want`, `decline_waiting` | new `roym_transaction/src/app/want_bids.rs` with `want_bids/` |

## 6. Step-by-step changes

Each step builds, and its tests pass, before the next starts. Run
`mise run build:roym` before any parity run (the parity harness loads built
WASM). Every step that adds a method updates `contract.rs` and the
per-service contract files, the golden shapes (`UPDATE_METHOD_SHAPES=1`), the
router test, and runs `cargo nextest run -p syneroym-roym-web --test
method_contract`. Every step that changes Hub strings changes `en.ftl` and
`hi.ftl` together.

### Stage 1: services, `roymctl` and Rust tests

**S0. Checks before code.** Paste in the first commit message:

- the component sizes at the base, from one build folder (`ls -l
  target/wasm32-wasip2/release/syneroym_roym_{exchange,transaction,catalog}.wasm`
  after `mise run build:roym`);
- `rg -n 'want-not-published|not-an-offering|AnswersKindNotSupported|HomeExchangeNotSupported|answers a want' crates apps -g '!bindings.rs' -g '!.claude'`
  (every refusal S1 to S5 remove);
- `rg -n 'request_record_id' crates/roym_transaction/src` (every place that
  may need `want_intent_id`);
- whether the `transaction` bundle carries pointer rows as JSON (section 3.2);
- confirm `published_to` rows can store `kind`, `closes_at_secs`, `done` and
  `checked_at_secs` and that the data layer filters on indexed fields `kind`,
  `withdrawn` and `done` (D-F2-6), and filters with an ascending order and a limit (if the data
  layer cannot order, read the live want rows once and sort them in the guest:
  one read, no sibling call; the 100-row cap still bounds the writes and
  `intent.get` calls); `catalog intent.list` is no longer used by the drive;
- confirm `has_unrefused_counterparty_half` treats a refused counterparty half
  as false (D-F2-10);
- confirm `exchange.sources`, `exchange.find` (`sources[0].source`),
  `publish-to-source.source` and `exchange.info.address` all use the
  exchange's routing id (point 2.2-21);
- confirm `drive_until` returns early with no settings and every feed step
  uses `?`, so D-F2-6's placement is needed;
- `wc -l` of every file in section 7.4's table.

**S1. Core types.** In `roym_core`: `IntentPayload::areas` and
`closes_at_secs` (D-F2-2), `IntentVerdict.code` (D-F2-4); `Answers::Want`
accepted in `QuotePayload`'s check; `home_exchange` as a `did:key`
(D-F2-13); `EnquiryPayload.found_at` (D-F2-14); `DECLINE_CODES` (D-F2-12);
`side_totals` (D-F2-10); `RecordForwardBody` takes a want (D-F2-1, refusal
3); `BrowseColumns` with `kind`, `BrowseItem.closes_at_secs`, `evaluate` and
`check_result` by kind (D-F2-2, D-F2-3). `sync/cards.rs:156` still refuses a
want card, and `quote.set` still cannot write one, so no node takes a bid yet.
Flip the record-forward tests and scenario 297; the Hub's
`record_forward.test.ts` flip waits for S8 (stage 1's old Hub shows a
forwarded want as not shown). Tests T1 to T4.

**S2. The exchange takes wants (server half).** Remove refusals 1, 5 and 6;
the want index row with `kind` and close column and the SQL kind filter
(D-F2-2); `want-closed` and the code (D-F2-4); the withdrawal mark written
only for a held intent (D-F2-4, Q5). Hub: the Listings screen asks for
offerings (point 2.2-13). Flip
`a_directory_refuses_a_signed_want` (becomes
`an_exchange_takes_a_signed_want_and_lists_it_until_its_close_time`),
`exchange_import_refuses_a_bundle_with_a_want` and
`exchange_browse_with_kind_want_answers_an_empty_page`. Tests T5 to T9, T37,
T38, T39.

**S3. The client half and the library.** Remove refusals 2 and 4; the library
kind rule and the hit fields (D-F2-3); `published_to` with `kind`,
`closes_at_secs`, `done`, its indexes and cap and `exchange.published-to`
(D-F2-5); the withdrawal step from live want rows before the feed work and on
both settings paths (D-F2-6); the backup sections and schema version 12;
with Q3 (a), the wake's `on_events`. Flip
`publish_to_source_refuses_a_want_with_no_network_call` and
`a_want_hit_is_refused`. `roymctl roym exchange find --kind`. Tests T10 to
T13 (T14's wake-list manifest assertion may run here).

**S4. The bidder's side.** `quote.set` with `want` (D-F2-8);
`want_intent_id` (D-F2-9); the full answer-kind revision guard on sender and
receiver; `home_exchange_for` and `found_at` in `enquiry.set` and the
as-listed answer and check (D-F2-13, D-F2-14); with Q2 (a), `transaction`
depends on `exchange` (manifest, the native wiring in
`crates/substrate/src/runtime/roym.rs`, the parity `native_wiring.rs` rows and
the dependency test of the manifest). `roymctl roym transaction quote --want`.
The card intake still refuses a want card, so a bid stays on the bidder's node
in this step. Tests T15, T16, T28, T29.

**S5. The wanter's side.** The card check with `call_sibling` and
`defer_or_refuse` and the decline after the loop (D-F2-7); the bid limits,
the shared auto-decline cap for both codes and counter prune (D-F2-7);
`transaction.bids` with `accepting`/`not-formed` from the refusal helper,
sorting before the cap and `truncated` (D-F2-10); `transaction.close-want`
with the ledger rows, 10 inline declines, `pending_declines` and the prune
(D-F2-11); with Q3 (a), the event. The `answers a want` refusal goes.
`roymctl roym transaction bids|close-want`. Tests T14 (the close-want case),
T17 to T21, T26, T40, T41.

**S6. Parity scenarios.** New `crates/roym_web/tests/dual_build_parity/want_bid.rs`:
the full flow in both builds on the harness's two parties (T22 to T27 on both
builds). `helpers.rs` is at its 977-line cap: new helpers go in a new
`fixtures_want.rs`. Run the whole parity suite. T6, T7, T9 and T12 live in
existing parity files (`exchange_publish.rs`, `bundles.rs`), so they run from
their steps.

**S7. Substrate tests.** New `crates/substrate/tests/roym_want_bid_e2e.rs`
(T30 to T32), with helpers in a new `common/roym_want.rs` (`roym_flow.rs` is
736 lines). `roym_want_e2e.rs` keeps its file with its flipped tests. T32
includes a want published to the node's own exchange and withdrawn in
process.

Stage 1 ends with `mise run verify` passing and one commit per step.

### Stage 2: the Hub, story 91 and docs

**S8. Hub.** D-F2-15 and D-F2-16: the Wants screen, bid states and
`truncated`/`pending_declines`, quote card wording per side, record-forward
want drawing (the Hub `record_forward.test.ts` flips here). Tests T33, T34
(Vitest), and a new Playwright spec `tests/roym-want.spec.ts` with the
editor's refusals and the bid form (T36).

**S9. Story 91.** `crates/substrate/tests/e2e/demo/91-roym-want-bid.spec.ts`,
after story 90 and before story 92, on the same two nodes (Q1). Steps: Alice
writes a want in a category of the base taxonomy (check the id in the code,
as story 92 had to use `cook` for "cooking", EM doc:918) with a `Named` area; publishes it to Bob's exchange; Bob switches the Exchanges tab
to Wants, finds it and sends two bids (two offers from Bob, two quote ids,
under Q1's recommendation (a)); Alice sees both side by side; Alice
suggests changes on the first; Bob sends a new version; Alice sees the new
version in place of the old one, accepts it, and closes the want; Bob sees the
second bid declined with "This want is closed". New helpers go in a new
`hub-helpers-want.ts` (`hub-helpers.ts` is 690 lines). Run `mise run demo`.

**S10. Docs and close-out.** Section 9; the backlog (section 8); the
traceability matrix; status.md. `mise run verify` with no `--skip`.

## 7. Tests and checks

### 7.1 Tests

"Both builds" means a parity scenario in
`crates/roym_web/tests/dual_build_parity/`. Unit tests live beside the code
(`<file>/tests.rs` or `<file>/tests/<topic>.rs`).

| Id | Step | Where | What it shows |
| --- | --- | --- | --- |
| T1 | S1 | `roym_core/src/intent/tests/want.rs` | `areas()` for a want and an offering; `closes_at_secs()`; a verify failure carries `code` (`want-area` for a `Bbox`) |
| T2 | S1 | `roym_core/src/deal/tests.rs` | the equal-receipts test also calls `validate` on both quotes and passes; `home_exchange` `did:key` passes, `"x"` gives `home-exchange-invalid` on `DealTerms` and on `SignedTerms` |
| T3 | S1 | `roym_core/src/deal/tests/totals.rs` | `side_totals` on three fixtures (money both ways, goods for money, overflow); the same fixtures in `deal_totals.test.ts` give the same numbers |
| T4 | S1 | `roym_core/src/browse/tests/eval.rs` | a want item matches a want query only; an offering item matches an offer query only; a want past its close time is `NoMatch`; the budget answers the price filter |
| T5 | S2 | `roym_exchange` unit, `search_ops/tests.rs` | a want's index row has its one area, its `kind`, its budget as price, and `closes_at_secs`; an offering's row has `2^53 - 1` |
| T6 | S2 | `dual_build_parity/exchange_publish.rs` | EM-22: a hand-made want with a `Bbox` area is refused by `exchange.publish` with `data.code = "want-area"` |
| T7 | S2 | `dual_build_parity/exchange_publish.rs` | a want published to the exchange answers `exchange.search { kind: "want" }`; `kind: "offer"` does not show it; a want past its close time is refused with `want-closed`; after its close time (clock moved by a seeded row's `closes_at_secs`) it is not listed |
| T8 | S2 | `contract_intents.rs` (flipped) | `exchange.import` takes a bundle with a want, and the want is searchable after the import |
| T9 | S2 | `dual_build_parity/exchange_publish.rs` | Q5: after a withdrawal, the old active version is refused as stale; after the mark's retention it is taken; only a held intent gets a mark |
| T10 | S3 | `roym_federated_query/src/tests/verify.rs` (flipped) | a want hit for `kind: want` is verified and carries `kind` and `want`; for `kind: offer` it is `not-an-offering`; an offering hit for `kind: want` is `not-a-want` |
| T11 | S3 | `roym_want_e2e.rs` (flipped) | two nodes: `exchange.publish-to-source` publishes a want and writes `published_to`; the other node finds it with `exchange.find { kind: want }` |
| T12 | S3 | `dual_build_parity/bundles.rs` | `exchange.published-to` lists one row per exchange; 16 rows are allowed and the 17th new address is refused `published-to-limit`; a withdrawn publish marks the row `withdrawn`; the backup carries `published_to` and `withdrawals`, and a version-11 bundle is refused |
| T13 | S3 | `drive/tests/withdrawals.rs` (`TestHost`) | a node with no settings row and a withdrawn want with a live row makes one queued call; a failed feed read still sends it; a fake 2 s enqueue starts at most 2 sends per drive across first sends and retries/re-enqueues and stops before the 5 s limit, with `withdrawal` stored before the call; own-exchange success marks the row, an in-process error counts a try and stops at 5 without marking withdrawn; a `stopped` row is skipped and not counted as work, and a stopped row past its close time becomes `done` and leaves the live read; an enqueue refusal counts a try and stops at 5 visible in `published-to`; status `None` re-enqueues the same key as one try and one send; keys are <= 256 bytes; 1 000 delivered rows and one old undelivered withdrawn want send only that want; 300 active want rows followed by one withdrawn want still sends within a few drives (one `intent.get` per intent per drive, `checked_at_secs` rotation); a want past its close time is marked `done` and not read again; at most 20 withdrawn rows per drive and `again` set past the cap; 1 600 active want rows leave at most 100 examined (and at most 100 writes and `intent.get` calls) in one drive, `again` set, the feed read of the same drive still runs, and every row is examined within 16 drives; a fake slow `intent.get` stops the examining at 1 s; `Delivered` marks the row; `Rejected`/`GivenUp` makes a new key with `tries` 1 |
| T14 | S3 (wake list), S5 (close-want) | `dual_build_parity/transaction_cards.rs` | Q3 (a): `transaction.close-want` records `transaction.want-closed`, and the exchange's wake list holds it (manifest test in S3) |
| T15 | S4 | `roym_transaction` unit, `tests/want_quote.rs` | `quote.set { want }`: each refusal code of B13; a valid bid signs `Answers::Want` and `home_exchange` from the input; a second version answering another intent id, answer kind or request id is refused on the sender and by `store_received_quote`; a new version answering a newer record of the same want passes on both sides |
| T16 | S4 | same | a revision answers a newer version of the same want; `want_intent_id` is on the pointer row and in `quote.list` |
| T17 | S5 | `roym_transaction` unit, `tests/want_intake.rs` | a bid for my active want is filed with no notice; for an older version with `answers-earlier-version` |
| T18 | S5 | same | a bid for an unknown intent → declined `want-unknown` after the loop; for a withdrawn want → `want-closed`; for a want past its close time → `want-closed`; no person action; the decline card carries the code |
| T19 | S5 | same | a `catalog` transport or bad reply defers the card with no decline; the next sync before `MAX_DEFER_SECS` files it, and one past `MAX_DEFER_SECS` is refused; a `Refused` reply refuses the card (defer rule, not Retry) |
| T20 | S5 | same | a bid whose counterparty is not me is refused as a card |
| T21 | S5 | same | a failed decline send keeps the ledger row; the next drive sends it once |
| T22 | S6 | both builds, `want_bid.rs` | EM-23 end to end inside one harness: the bidder party bids; the wanter party takes it; after `intent.withdraw` a second bid is declined `want-closed` |
| T23 | S6 | both builds, `want_bid.rs` | `transaction.bids`: two bids from one bidder are two rows (Q1 (a)); each has gives, receives, totals and difference from the wanter's side; `kind-not-in-gives` on a bid that asks the wanter to give an EEP when its `gives` lists only currency |
| T24 | S6 | both builds, `want_bid.rs` | a revised bid replaces the old row (same `quote_id`, higher `sequence`) |
| T25 | S6 | both builds, `want_bid.rs` | `close-want`: withdraws the want, declines every open bid with `want-closed`, leaves an accepted bid as an agreement; a second call answers `already_closed: true` and sends nothing new |
| T26 | S5 | `roym_transaction` unit | `close-want` on an offering or an unknown id → `want-unknown` |
| T27 | S6 | both builds, `want_bid.rs` | Q4 (a): a bid with no `home_exchange`, or one not in `published_to`, has the notice `home-exchange-not-published`; a bid whose `home_exchange` is the same routing id taken from another node's `exchange.sources` row as the wanter published with has no notice (point 2.2-21) |
| T28 | S4 | `roym_transaction` unit, `tests/home_exchange.rs` | List-Search: an enquiry with `found_at` = an exchange in `published_to` gives a quote with that `home_exchange`; one not in the list, or no `found_at`, gives none; an input `home_exchange` is refused `home-exchange-set-by-node`; a `published-to` error gives none and a warning |
| T29 | S4 | `tests/as_listed_terms.rs` | the as-listed automatic acceptance passes with `home_exchange` absent or equal to its `found_at`, and fails for any other value; every other field still fails the check |
| T30 | S7 | `roym_want_bid_e2e.rs` | EM-27: two nodes, one exchange: publish, find, bid, revise, accept; the receipt and the first progress snapshot have the same field set and states as a List-Search deal made in the same test |
| T31 | S7 | `roym_want_bid_e2e.rs` | three nodes: two bidders on two nodes; the wanter's `transaction.bids` shows both |
| T32 | S7 | `roym_want_bid_e2e.rs` | EM-26 offline: the want is published to two exchanges on two nodes; one exchange node is stopped; `close-want`; the online exchange drops it at once (Q3 (a)) or within 70 s; the stopped node is started again and drops it within 150 s. Also a want published to the node's own exchange is withdrawn in process |
| T33 | S8 | `wants/*.test.ts` | the Wants list, the editor's refusal messages and the address warning, publish to ticked sources, the bid list with totals, notices, `truncated`, no Decline on `accepting` or `not-formed`, Close with a confirm and the `pending_declines` message, a stopped withdrawal shown, the kind switch, the want hit and Bid, the bid-mode quote form sends `want` and `home_exchange`, the quote card says "Your bid on a want" on the bidder side and the want title on the wanter side |
| T34 | S8 | `shop/hook_points.test.ts`, `i18n/catalog.test.ts`, `chat/record_forward.test.ts` | the want display hook point (four cases); every new id in both catalogs; a forwarded want is drawn (the Hub test flips in S8, not S1) |
| T35 | S9 | `demo/91-roym-want-bid.spec.ts` | story 91, with Bob's two bids as two offers from one bidder under Q1 (a) |
| T36 | S8 | `tests/roym-want.spec.ts` | Playwright: the editor refuses a too-small circle with the IN-5 message; a published want is found on the other node and the bid form names the source exchange |
| T37 | S2 | `contract_browse_exchange_queries.rs` (flipped) | `exchange.search { kind: want }` with a saved want answers it (the old test saved none, backlog row "Some M08D criteria have weaker tests") |
| T38 | S2 | `roym_exchange` unit, `search_ops/tests.rs` | 1 500 wants and 20 offerings: an offering search returns all 20 with `truncated` false; with 1 500 offerings and 20 wants, a want search returns all 20 with `truncated` false; also re-check `count_other_currency` and the facet read |
| T39 | S2 | `roym_exchange` unit, `publication_ops/tests/marks.rs` | P5 hostile: 1 000 withdrawn versions with unknown intent ids write no `withdrawals` row; with Q5 (b), a mark past its want's close time is not enforced |
| T40 | S5 | `roym_transaction` unit, `tests/want_bids.rs` | P7 hostile: 10 bids from one bidder on one want leave 3 stored; a 101st open bid on one want is refused; 50 bids from one sender to a withdrawn want leave at most 5 declines (`want-unknown` and `want-closed` share the sender's 5-a-day cap); over a cap `refuse_card` sends no reply and stores no more quote rows; counter rows older than 2 days are pruned by `decline_waiting`; `transaction.bids` sorts open rows before the 200-row cap and sets `truncated` |
| T41 | S5 | `roym_transaction` unit, `tests/want_bids.rs` | P8: 50 open bids, one `close-want` call signs at most 10 declines inline and leaves the rest as ledger rows for the drive; a half-accepted bid is state `accepting` (not declined; Hub offers no Decline); a refused half is state `not-formed`, not `accepting`; `decline_waiting` deletes a ledger row on an already-accepted refusal |

### 7.2 Checks

- `mise run verify`, all gates, no `--skip`, at the end of each stage.
- `cargo nextest list` shows every new test name (an unwired `tests.rs` was an
  M08E finding).
- `python3 .github/scripts/check-planning-refs.py`.
- `cargo dupes report` filtered to the changed files (AGENTS.md recipe). The
  want arms must reuse the enquiry and demand helpers, not copy them.
- `cargo xtask check-outbound-calls`: still passes; `transaction` gains a
  sibling call (`CallTarget::Dependency`), not a `CallTarget::Service`.
- `rg -n 'want-not-published|HomeExchangeNotSupported|AnswersKindNotSupported' crates apps`
  finds nothing at the end of S5.
- `mise run demo` at the end of stage 2.

### 7.3 How F2 avoids the kinds of findings in earlier reviews

| Earlier finding | What F2 does |
| --- | --- |
| Three want refusals named, six exist (F0 P8) | point 2.2-1 lists all six with code links; D-F2-1; tests flip in their step (point 2.2-20) |
| Close crosses three services with no owner (F0 P9) | D-F2-11 names the method, the order and the repeat rule; D-F2-6 sends; T25, T32 |
| `first_page` not checked (F0 P19) | not built in F2 (D-F2-17) |
| Which source is the home exchange (F0 P20) | the first source in merge order; the bid form names it; T15, T27, T30 |
| The drive ran past the guest's time limit (F1a P1) | withdrawals run first and on both settings paths; at most 20 rows needing work and 2 sends per drive, a send starts only with 2.5 s of the 5 s wake left, its state is stored before enqueue, and the 3 s deadline is shared; T13 |
| The drive stopped before withdrawals with no settings or a failed feed (F2 round 1 P1) | D-F2-6 runs the withdrawal step before the feed work and when there are no exchange settings; a feed error cannot stop it; T13 |
| The enqueue probe costs 2 s inside the 3 s drive (F2 round 1 P2) | at most 2 sends per drive, started only while at least 2.5 s of the wake limit remain; the withdrawal row is stored before the call; T13 uses a fake 2 s enqueue |
| A queued call refused or lost (F2 round 1 P3) | own exchange is applied in process only on success, an in-process error counts a try; an enqueue refusal counts a try; status `None` re-enqueues the same key; a `stopped` row is skipped and not work; 5 tries stop visibly; keys are short digests <= 256 bytes; T13, T32 |
| Active rows filled the withdrawal cap (F2 round 1 P4) | D-F2-6 reads only live want rows from `published_to` and counts only rows whose catalog version is withdrawn; offerings and active wants are skipped without using the cap; T13 |
| Live rows grow with closed-want history (F2 round 2 P17) | D-F2-6 reads indexed live want rows from `published_to` (kind, closes, done), marks a past-close row `done` and never reads it again, and never pages `catalog intent.list`; T13 uses 1 000 delivered rows |
| Active wants starve a later withdrawn row (F2 round 3 P20) | D-F2-6 caches `catalog intent.get` once per intent id a drive, sorts by `checked_at_secs` oldest first and stores `checked_at_secs` after each check so rows rotate; T13 uses 300 active rows and one withdrawn want |
| The step uses the whole drive on active rows (F2 round 4 P22) | D-F2-6 examines at most 100 rows and 1 s a drive, writes `checked_at_secs` only for those rows, and sets `again` while rows remain; T13 uses 1 600 active rows and checks the feed read still runs |
| A stopped row past close or an uncounted retry (F2 round 3 P21) | D-F2-6 tests `closes_at_secs <= now` before the `stopped` skip so the row becomes `done`, and increments `sends` in every branch that calls `enqueue_tracked`; T13 |
| A stopped withdrawal or failed own publish loops (F2 round 2 P18) | D-F2-6 skips `withdrawal.stopped` at the top and marks an own-exchange row only on in-process success; an error counts a try to the same 5 stop rule; T13 |
| A refused half looks `accepting`, and counter rows grow (F2 round 2 P19) | D-F2-10 defines `accepting` with `has_unrefused_counterparty_half` and `not-formed` for a refused half; `decline_waiting` prunes counter rows older than 2 days; T40, T41 |
| An unmetered call path for a stranger (F1a P3, F1b P1) | no new wire method; a bid card's check makes one local sibling read; a withdrawal mark needs a held publication; bid cards have per-bidder and per-want caps; both `want-unknown` and `want-closed` automatic declines share a 5-a-day sender cap; over a limit no reply is sent |
| A rule nobody planned (F1a R16) | every refusal and notice code is in section 4 and has a test |
| A crash between writes (F1a R19, R30) | `close-want` and the bid decline are repeatable with ledger rows; `published_to` is written after the remote answer and its `withdrawal` field before the queued call |
| Copied error handling (F1a R32, F1b R9) | one `load_verified_want`, one `decline_waiting`, one `home_exchange_for`, `defer_or_refuse` reused for the card check |
| A harness that skips the real check (F1b point 2.2-11) | the bid intake runs through the real card path in parity (T22) and on real nodes (T30, T31) |
| Stop values tripped and work went on (F1b R4) | section 7.4 stop values; stop and tell the owner |
| CI tests bound to a local measurement (F1b R11, R12) | T32's waits are bounds with margin (70 s for one 60 s drive, 150 s after a restart), not measurements |
| The Hub test names a test file that was renamed (point 2.2-19) | fix ML-26's cell at close-out |
| Unwired tests, `::` chains, i18n ids, status.md overwritten (M08E) | `cargo nextest list`; grep added lines; T34; append to status.md |

### 7.4 Size

**The slice.** About 85 files: 8 in `roym_core`, 1 in
`roym_federated_query`, 10 in `roym_exchange`, 14 in `roym_transaction`, 2 in
`roym_catalog` and `roym_conversation`, the manifest and the native wiring, 8
parity and contract files, 4 substrate files, about 22 Hub files (with both
catalogs), 4 `roymctl` files, the demo story and its helper, the Playwright
spec, and the docs of section 9.

**Components.** Re-measure in S0. Last measured (F1b close, status.md):
`exchange` 2 101 166 bytes. `transaction` was 3 299 345 at the F1a part 2
measure. Expected: `exchange` +2 % to +4 % (want index, `published_to`,
withdrawals), `transaction` +2 % to +4 % (want arms, bids, close).
Stop and tell the owner if either passes +10 % of its S0 size.

**Hub.** Main script about +2 KB gzip (the kind switch, the want hit and the
quote form's bid mode are in the main script); the Wants tab is its own chunk.
Stop and tell the owner if the main script passes +8 KB gzip over the S0
measure (`gzip -9` by hand, as before). About 70 new strings in each catalog.

**Files near the limit** (lines on this base):

| File | Lines | Plan |
| --- | --- | --- |
| `crates/roym_transaction/src/app/backup.rs` | 794 | one line: set `want_intent_id` in the existing arm at :426 |
| `crates/roym_transaction/src/app/as_listed_ops/answer.rs` | 766 | at most 3 lines (the call to `home_exchange_for`) |
| `crates/roym_transaction/src/app.rs` | 734 | one pointer field; the new collections' names go in `want_bids.rs` |
| `crates/roym_transaction/src/app/quote_ops.rs` | 728 | one match arm calling `quote_ops/want.rs`; the guard change |
| `crates/roym_transaction/src/app/sync.rs` | 665 | one call to `want_bids::decline_waiting` |
| `crates/roym_exchange/src/app/publication_ops.rs` | 656 (`publish` 94) | new code only in `publication_ops/marks.rs`; `refuse_want` deleted (−10); `want-closed` (+8); `publish` gains one call to a helper and stays under 100 lines |
| `crates/roym_exchange/src/app/drive.rs` | 125 (`drive_until` 93) | new code only in `drive/withdrawals.rs`; `drive_until` gains one call and moves its feed body to a helper if needed to stay under 100 lines |
| `crates/roym_exchange/src/app/status_cache.rs` | 646 | no change |
| `crates/roym_core/src/transaction.rs` | 578 | `found_at` (+10) |
| `crates/roym_web/tests/dual_build_parity/helpers.rs` | 977 (capped) | no change; new `fixtures_want.rs` |
| `crates/roym_web/tests/dual_build_parity/exchange.rs` | 732 | no change; new scenarios in `exchange_publish.rs` and `want_bid.rs` |
| `crates/substrate/tests/common/roym_flow.rs` | 736 | no change; new `common/roym_want.rs` |
| `apps/roymctl/src/commands/roym/tests.rs` | 780 | new tests in `tests/wants.rs` |
| `apps/roymctl/src/commands/roym/transaction.rs` | 926 (770 code, an in-file test module from :771) | no line added: new subcommands go in a new `roym/wants.rs` |
| `apps/roymctl/src/commands/roym.rs` | 204 | one `pub mod wants;` line (has room) |
| `crates/roym_web/ui/src/screens/exchanges.ts` | 785 | the kind switch and want hit in new files; at most 15 lines here |
| `crates/roym_web/ui/src/quote_form/form.ts` | 849 | the bid mode in a new `quote_form/bid.ts`; at most 20 lines here |
| `crates/roym_web/ui/src/screens/messages.ts` | 1 269 | no change |
| `crates/substrate/tests/e2e/hub-helpers.ts` | 690 | new `hub-helpers-want.ts` |

**Duplication.** Record the new percent in `xtask/src/duplication.rs`
(ratchet).

## 8. Deferred backlog

Rows to add, change or move in
[deferred-backlog.md](../../deferred-backlog.md):

- Move to "Recently resolved": "Translation hook points for opinions, and want
  display" — the want part is done; the opinion part stays M08G (split the
  row).
- Move to "Recently resolved" (or change): "A want's `Named` area label is
  free text" — the editor now warns; the limit itself stays (no check can tell
  a town from an address). Change its text to say so and keep it open with
  target TBD.
- Change: "Some M08D criteria have weaker tests than their rows say" — item (3)
  (`kind: want` tests that save no want) is closed by T7 and T37.
- New (Q6 (a)): "The Hub's want editor has no required attributes." Target F3.
- New: "A bid to a wanter whose node is offline waits for first contact" —
  already decided as EM doc question 7 (a); check whether the backlog row
  "first contact needs one live `prekey-bundle` call" covers bids; add "bids"
  to its text.
- New: "A withdrawal that the exchange never takes stops after 5 tries" (D-F2-6);
  the tries include enqueue refusals, in-process errors, `Rejected`, `GivenUp`
  and `None`, a `stopped` row is skipped at the top, and `exchange.published-to`
  shows the stopped row; the want still leaves at its close time; an offering
  stays listed until the exchange's retention ends. Target TBD.
- New: "Withdrawing an offering is not sent to exchanges" — F2's drive sends
  withdrawals only for wants from live `published_to` want rows; `published_to`
  keeps offering rows forever for the home exchange, bounded by 16 per intent.
  Target TBD.
- New: "Bid limits and auto-decline caps are first values" — 3 open bids per
  bidder DID per want, 100 open bids per want, 5 automatic declines per sender
  a day for both `want-unknown` and `want-closed`; counter rows are pruned
  after 2 days; tune after use. Target TBD.
- New (Q4 (a)): "The wanter's node does not refuse a bid that names another
  home exchange; it shows a notice." M08G may need a stronger rule when
  opinions are paired. Target M08G.
- New (if Q2 (b) or (c)): the as-listed home exchange gap.
- Unchanged: "A want cannot ask for two values of one attribute" (M08F; F3
  decides with the matching rule).

## 9. Living docs and the change docs at close-out

- `docs/system-requirements-spec.md`, `[P2P-DSC]`: wants are published to
  exchanges, found by search, and answered with bids; closing a want.
- `docs/system-architecture.md`: `transaction`'s new sibling call to
  `exchange` (Q2), the exchange drive's withdrawal step, the
  `transaction.want-closed` event (Q3).
- `docs/roym-integrated-experience-spec.md`: the Wants tab, the Offerings/Wants
  switch, the bid form, the bid list, Close; the Records table row for a want
  (it now leaves the node).
- `docs/developer-guide.md`: the exchange section (wants in the index, the
  kind and close columns, `published_to` with its kind/close/checked/done
  fields, its 16-row cap and offering rows that are never deleted, withdrawals
  for wants only, their live-row read with `checked_at_secs` rotation, retry
  and stop states), the transaction section
  (`quote.set { want }` and the answer-revision table, `transaction.bids`
  states including `accepting`/`not-formed`, `transaction.close-want` and
  `pending_declines`, the decline codes, `home_exchange` and `found_at`, bid
  limits, both auto-decline codes sharing the daily cap and its prune), and
  the table row at :2048 that names `want-not-published`.
- `docs/TERMINOLOGY.md`: bid, home exchange, `published_to`.
- `docs/demo/demo.md`: story 91, before story 92 in "R5 Exchange and SynOrg"
  (:1411).
- AGENTS.md, the Roym paragraph: `transaction` depends on `exchange` (Q2 (a));
  `exchange.drive` wakes also on `transaction.want-closed` (Q3 (a)) and sends
  withdrawals for wants before its feed reads.
- **EM doc:** the Deviations of section 2.3 (1 to 10 and 16 to 22); the
  owner's answers as D-EM-13 onwards; the Test cells of EM-21 to EM-28 and
  EM-41 (say story 91 shows one bidder's two offers under Q1 (a)); EM-24's
  text marked in place for Q1 and its `accepting`/truncated states; the F2
  Tasks box ticked; the front matter `demo:` already lists story 91. The doc
  stays `draft` (F5 closes it).
- **AG doc:** Deviations 11 to 14 (including the full answer-kind revision
  guard and exchange routing ids); AG-3's Test cell; mark in place the
  sentences that say M08F fills `answers.kind = "want"` and `home_exchange`
  (:1038, :1554, :1583) as built.
- **IN doc:** Deviation 15; IN-6 marked in place (the doc is `done`; add a
  dated note, do not reopen it).
- **ML doc:** ML-26's Test cell: the want display hook point test, and the
  renamed `exchanges_translate.test.ts` (point 2.2-19).
- **VX doc:** the Test cells of VX-3, VX-4, VX-6, VX-52 and VX-56.
- **task.md:** the F2 row's content, if it differs, and an "F2 result" line.
- **traceability-matrix.md:** new rows EM-21 to EM-28 (the matrix has EM-1 to
  EM-19 and EM-39 today).

## 10. Exit criteria

1. Every criterion of section 3.1 has a test that passes, and its Test cell
   names the file.
2. `mise run verify` passes with all gates, no `--skip`, at the end of each
   stage.
3. Story 91 runs in `mise run demo`, and every older story passes.
4. `rg -n 'want-not-published|HomeExchangeNotSupported|AnswersKindNotSupported' crates apps`
   finds nothing.
5. Component sizes and the Hub main script size are recorded in status.md,
   inside the stop values of section 7.4.
6. The Deviations of section 2.3 and the owner's decisions are written in the
   docs that own them.
7. The backlog rows of section 8 are added or changed.
8. status.md has the F2 row up to date, with tool names and evidence
   appended.

## 11. What F2 does not do

- No matching, no `first_page`, no `inbox_address`, no match notifications and
  no Matches list (F4).
- No hard filters beyond today's browse query: no `in_return`,
  `include_unpriced` or `include_remote`, and no relevance score (F3).
- No forwarded wants and no friend exchanges (F5).
- No bid count on a want (EM doc question 5).
- No fix for first contact with an offline wanter (EM doc question 7): the bid
  waits in the bidder's outbox, and the Hub says "waiting for the wanter's
  node".
- No `reserved_by`: the bidder gives the service and reserves, as in
  List-Search (EM doc:104).
- No want editor field for `required_attributes` (Q6 (a)).
- No `roymctl` want editor (there is no `intent` command today).
- No withdrawal of an offering sent to exchanges (backlog row).
- No migration of stored data (pre-release rule).
