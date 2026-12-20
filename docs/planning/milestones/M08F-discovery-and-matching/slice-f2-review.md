# M08F slice F2 — review

*Reader: the developer who fixes the F2 implementation plan, the developers who build F2, and the project owner. This file holds the review findings for slice F2. Plan review findings are P1, P2, …. Code review findings are R1, R2, …. Ids are never renumbered. Every item has a status: `Open`, `Fixed (<sha>)`, `Rejected: <reason>` or `Deferred: <backlog link>`.*

## Plan review round 1 — Claude Sonnet 5.5 (Claude Code), 2026-12-19

Plan reviewed: [slice-f2-implementation-plan.md](slice-f2-implementation-plan.md) (written by Claude Opus 5.5, 1 319 lines). The code facts are checked on `main` at `dd1a7aa4` (F1b merged as [PR #452](https://github.com/syneroym/syneroym/pull/452)).
Checkout: the main checkout `/Users/pari/gitSyneroym/syneroym`, not a git worktree. The branch `feat/m08f-f2-wants-bids` did not exist, locally or on `origin`, and no PR 453 exists. I made the branch from `main` and added this review to it. The plan itself is already on `main` (it came in with #452).
This is round 1, so there are no earlier items to re-check.

**Change docs.** The prompt lists five: `roym-exchange-membership` (the "EM doc"), `roym-value-exchange` (VX), `roym-intent-matching` (IM), `roym-intents` (IN) and `roym-agreements` (AG). [task.md](task.md) names the same five for M08F, so no doc is missing from the list. The plan also uses `roym-multilingual` for ML-26. The EM doc names it (EM doc:36, :848), so that is right. Each criterion in section 3.1 sits with the doc that defines it: EM-21 to EM-28 and EM-41 in the EM doc; VX-3, VX-4, VX-6, VX-52, VX-56 in VX; AG-3 in AG; IN-6 in IN. IM defines no row that F2 meets (IM-13 needs matching, which is F4).

**Summary:** 0 blockers, 8 major, 8 minor (P1 to P16). All 16 fixed in `10db79a8`.

### What was checked and found correct

- **Base code.** `git diff df4ab234 HEAD -- crates apps docs/planning/changes` is empty, so every code link in the plan (the plan was written on the F1b branch) is still right on `main`. P15 is about the text that still says #452 is open.
- **The code links.** I printed the target line of each distinct `#L` link in the plan (about 85). Each one points at the named code, or within a line or two of it. No link points at the wrong function. The facts behind them hold: `refuse_want` and the six refusals ([publication_ops.rs:305](../../../../crates/roym_exchange/src/app/publication_ops.rs#L305), [client_sources.rs:254](../../../../crates/roym_exchange/src/app/client_sources.rs#L254), [backup.rs:172](../../../../crates/roym_exchange/src/app/backup.rs#L172), [browse_ops.rs:58](../../../../crates/roym_exchange/src/app/browse_ops.rs#L58), [eval.rs:79](../../../../crates/roym_core/src/browse/eval.rs#L79), [verify.rs:281](../../../../crates/roym_federated_query/src/verify.rs#L281)); a withdrawn version is taken before the rate limit and the admission check ([publication_ops.rs:166](../../../../crates/roym_exchange/src/app/publication_ops.rs#L166)); `build_index_rows` reads only `payload.location`; `QuoteSetInput` has no want input; the card intake refuses `Answers::Want` ([cards.rs:156](../../../../crates/roym_transaction/src/app/sync/cards.rs#L156)); `RecordPointerRow` has no intent id; `DECLINE_CODES` is a plain list ([decline.rs:24](../../../../crates/roym_core/src/transaction/decline.rs#L24)).
- **The file-size table (section 7.4).** `publication_ops.rs` 656, `sync.rs` 665, `transaction.rs` 578, `search_ops.rs` 398 are right. P16 lists what the table leaves out.
- **No cycle from Q2 (a).** `exchange` depends on `catalog` and `membership` ([roym.toml:119](../../../../crates/roym_core/app/roym.toml#L119)); `transaction` would depend on `exchange`. Nothing in `exchange` calls `transaction`. The Q3 event is only a kind name in `on_events`, and the wake matches on the kind alone ([wake.rs:198](../../../../crates/substrate/src/runtime/wake.rs#L198)), so it adds no dependency. `intent.get` returns the envelope, kind and status of a withdrawn intent too ([method/catalog.rs:16](../../../../crates/roym_core/src/method/catalog.rs#L16)).
- **`xtask check-outbound-calls`** allows `CallTarget::Service` by crate (`roym_exchange`, `roym_obligation`, `roym_federated_query`, [outbound_calls.rs:15](../../../../xtask/src/outbound_calls.rs#L15)), so the new file `drive/withdrawals.rs` passes, and `transaction` stays on `CallTarget::Dependency`.
- **No quote id can collide between bidders.** `verify_quote` requires `quote_id == derive_quote_id(conversation, issuer, sequence)` ([transaction.rs:496](../../../../crates/roym_core/src/transaction.rs#L496)), so one bidder cannot overwrite another's pointer row on the wanter's node.
- **First contact is already limited.** A stranger's first message goes through `contacts.admit-first-contact` (rate limit and block list, [inbox.rs:176-221](../../../../crates/roym_conversation/src/app/inbox.rs#L176)). A blocked sender never reaches the card intake. P7 is about the volume after the first contact.
- **`conversation.open` is local.** It creates the direct conversation id and sets it accepted ([messages.rs:180](../../../../crates/roym_conversation/src/app/messages.rs#L180)); the live prekey call happens on the first send, as the plan says (backlog row "Conversation first contact with an offline receiver").
- **An intent id cannot be forged across issuers.** It is derived from the issuer ([intent.rs:581](../../../../crates/roym_core/src/intent.rs#L581)), so a withdrawn version cannot remove another person's publication. P5 is about the new mark rows only.
- **The owner's answers.** Q1 to Q7 are open in the plan, as the status row says. No decision text is in the EM doc yet; D-EM-13 onwards are for the fix session.

### Owner questions: reviewer view

All seven are open. I give a view on each. I raise no new owner question.

- **Q1, one row per deal (a).** Agree. A bidder can already hold two quotes in one conversation (AG doc:39), so a row per bidder would hide one. Do P7 together with it: if one bidder may send many deals, the bid list needs a limit for each bidder, or one person can fill the wanter's list. Say in the demo story that the "two bids" are two offers of one bidder, and say it in the EM-41 Test cell too, because the criterion text says "two bids" and a viewer may expect two people.
- **Q2, `transaction` calls `exchange.published-to` (a).** Agree. Only (a) covers an instant as-listed deal, which has no Hub. The plan already keeps a sibling error from failing the deal.
- **Q3, the `transaction.want-closed` event (a).** Agree. It costs one entry in `on_events` (the wake allows 8 kinds). The event is worth little until P1 is fixed, because the drive returns before any withdrawal work on a node with no exchange settings.
- **Q4, a notice for a bid with a wrong `home_exchange` (a).** Agree. Do P14 first: the two sides must use the same address form, or an honest bid gets a false notice.
- **Q5, a withdrawal mark.** I prefer (b), the mark for wants only, kept until the close time. After the close time `exchange.publish` already refuses an active want with `want-closed`, so a mark after that time adds nothing. (b) stores fewer rows and does not change how offerings behave, which the task does not ask for. With either choice, P5 must be fixed: the mark must be written only for an intent the exchange held, or any verified caller can fill the disk.
- **Q6, no required-attributes picker in the editor (a).** Agree. F3 uses those attributes. The backlog row is right.
- **Q7, two PRs on one branch (a).** Agree. Two things for the fixer: the stage 1 PR must not leave the Hub in a worse state (P9), and the withdrawal work (P1 to P4) is the part of stage 1 that most needs its own review.

### Findings

#### P1 — major — The withdrawal step never runs on a node that has no exchange settings, which is most wanters' nodes

*Where:* D-F2-6 ([plan:736-769](slice-f2-implementation-plan.md#L736)): "after the feed rounds and `finish_policy_rewrite`, before `advance_rotation`"; [drive.rs:33-39](../../../../crates/roym_exchange/src/app/drive.rs#L33) (`Ok(None) => return Ok(DriveOutput { rounds: 0, again: false })`), [:50-69](../../../../crates/roym_exchange/src/app/drive.rs#L50) (`.map_err(…)?` on every feed step); [publication_ops.rs:139-144](../../../../crates/roym_exchange/src/app/publication_ops.rs#L139) (an exchange that never declared itself has no `settings` row).

*Problem.* `published_to` belongs to the client half: the person's own side of the service. A person who only publishes and does not run an exchange has no `settings` row. `drive_until` returns at the top for such a node, before any step. The new step is placed after the feed code, so it is behind that return. It is also behind many `?` that turn any feed error into an error of the whole drive. The plan's text says nothing about either. The EM doc says the drive does feed reads "then withdrawals" (EM doc, "Facts checked in the code"), but a person's node has no feed reads to do first.

*Failure case.* Asha has a node with no exchange of its own. She publishes a want to Bob's exchange and taps Close. `transaction.close-want` records the event, and the wake runs `exchange.drive`. The drive sees no `settings` row and returns at once. The withdrawn want stays at Bob's exchange until its close time, which can be 90 days away. Bids keep coming, and Asha's node declines each one. T32 would catch this only if its wanter node is a plain node; the demo nodes may both have been set up as exchanges.

*Fix.* Run the withdrawal step first, or in its own function that `drive_until` calls on both paths: when there are no settings it runs the step and returns; otherwise it runs after the feed work. A failed feed step must not stop it (compare F1b P3): wrap the feed part so that its error is recorded and the withdrawal step still runs, or run the withdrawal step before the feed part and share the deadline. State this in D-F2-6. Add a test: a node with no settings row and a withdrawn want with a live row gets one queued call; a node whose feed read fails still sends it.

*Status:* Fixed (10db79a8)

#### P2 — major — The first send of a queued call is a live call of up to 2 s, inside a 3 s drive budget and a 5 s wake limit

*Where:* D-F2-6 and its closing paragraph ("the queued call takes no `call-all` slot and no drive time while it waits", [plan:765-769](slice-f2-implementation-plan.md#L765)); T13 ([plan:1117](slice-f2-implementation-plan.md#L1117)); section 7.3 row "The drive ran past the guest's time limit"; [router.rs:560-640](../../../../crates/router/src/proxy/router.rs#L560) (`enqueue_call`), [proxy.rs:91-97](../../../../crates/router/src/proxy.rs#L91) (`ENQUEUE_PROBE_BUDGET` is 2 s); [roym.toml:125-131](../../../../crates/roym_core/app/roym.toml#L125) (`timeout_ms = 5000`); [rpc/proxy.rs:464](../../../../crates/rpc/src/proxy.rs#L464) ("Try-then-queue. A reachable target costs one call").

*Problem.* `enqueue` is not "put it in a box and return". It first tries the call, and waits up to `ENQUEUE_PROBE_BUDGET` (2 s). Only if the probe fails or times out does it write the item to the outbox. So each `enqueue_tracked` in the drive can take 2 s when the exchange is slow or down, which is exactly the case this step exists for. The drive's own work budget is 3 s (`DRIVE_WORK_MS`), and the wake call limit is 5 s. The plan checks the deadline between rows, so a probe that starts at 2.9 s ends at 4.9 s. With the 5 s epoch limit of the guest ([sandbox.rs](../../../../crates/core/src/config/sandbox.rs), `dispatch_epoch_timeout_secs`), the call is cut mid-way. The plan's claim is wrong, and T13 (a `TestHost`) cannot see it, because the test host answers at once.

*Failure case.* Asha closes a want that she published to three exchanges. One is offline. The drive enqueues the first (fast, delivered), the second (2 s probe, queued), and starts the third at 2.5 s; the guest is cut at 5 s. The wake logs a failed call and tries again in 60 s, and the same thing happens each time, because the cut happens before the row's `withdrawal` field is stored. With ten rows, no withdrawal ever completes.

*Fix.* Treat a probe as 2 s of the budget. Start an enqueue only when at least 2.5 s of the wake limit is left (for example, only in the first half second of a 3 s budget), and send at most 2 per drive. Set `again` when rows remain, so the wake runs again within a second. Store the row's `withdrawal` field before the call, not after, so a cut call is not lost (the key is fixed, so the repeat is safe). Change the closing paragraph of D-F2-6. Add a test with a `TestHost` whose enqueue takes 2 s of fake time: the drive starts at most one per call and stops before the limit.

*Status:* Fixed (10db79a8)

#### P3 — major — `enqueue_tracked` refuses the person's own exchange, and the plan does not handle a refusal or a lost status

*Where:* D-F2-6 table ([plan:755-761](slice-f2-implementation-plan.md#L755)); [router.rs:596-620](../../../../crates/router/src/proxy/router.rs#L596) (refusals: a target that is the caller itself, no unexpired instance certificate, a node-level interface); [capabilities_proxy.rs:7](../../../../crates/sandbox_wasm/src/host_capabilities/capabilities_proxy.rs#L7) (key at most 256 bytes); [proxy.wit `queued-status`](../../../../crates/wit_interfaces/wit/proxy/proxy.wit) ("None when there is no such call, or its row was removed 14 days after the call ended"); the model in [roym_obligation drive.rs:268-305](../../../../crates/roym_obligation/src/app/drive.rs#L268) (`None` → `status-lost` or enqueue again).

*Problem.* Three cases are missing.
1. **Refusal.** `enqueue_tracked` answers `UnsupportedTarget` for a call to the caller's own service ("local and already running"), and `PermissionDenied` with no instance certificate. A person's own SynOrg exchange is the same `exchange` service on the same node, and the EM doc treats it as a normal source ("the person's own exchange before a friend", EM doc:464). `publish-to-source` accepts any address ([client_sources.rs:231](../../../../crates/roym_exchange/src/app/client_sources.rs#L231)), so a row for the own exchange is possible. S0 must check whether a plain `call` to the own service works today. Either way, a withdrawal for that row would be refused by `enqueue_tracked` at every drive, for ever, with no word to the person.
2. **Status `None`.** The table has `Delivered`, `Rejected | GivenUp` and `Pending | Deposited`, and no row for `None`. `None` happens 14 days after the call ended, after a restore on another node (`withdrawal.key` comes from the backup, and the outbox does not), and after the host loses the row. The step then neither sends nor ends.
3. **Key length.** `"withdraw|" + address + "|" + record_id + "|" + tries` is under 256 bytes only if `record_id` is short. The plan should say how long it is, and assert it in a test.

*Failure case.* Bob runs an exchange and publishes his own want to it (his own address). He closes the want. The drive's `enqueue_tracked` is refused, the row keeps `withdrawal = None`, and the next drive tries again. The want stays listed on his exchange until the close time.

*Fix.* In the step: for a target equal to this node's own exchange routing id, apply the withdrawal in process (call the same publish code with the owner as caller), and mark the row. For any other `Err` from `enqueue_tracked`, keep the row, count one try, and stop at 5 tries with a visible state in `exchange.published-to`. Add the `None` rows to the table: if `withdrawal` is set and the status is `None`, enqueue again with the same key (the call is idempotent). Add a test for each of the three cases, and one test whose wanter publishes to its own exchange (T32 should include it).

*Status:* Fixed (10db79a8)

#### P4 — major — The step reads one `catalog` row for every published intent, in an order that lets rows that need nothing use up the cap

*Where:* D-F2-6 pseudo-code ([plan:742-763](slice-f2-implementation-plan.md#L742)); D-F2-5; B6 ([plan:614](slice-f2-implementation-plan.md#L614)); T13.

*Problem.* `publish-to-source` writes a `published_to` row for every successful publish, offerings included (D-F2-5), and a row is "live" until it is withdrawn. So a person with 200 published offerings and a few wants has hundreds of live rows, and almost none of them has a withdrawn intent. The loop reads "oldest first, at most 20 rows" and does a `catalog intent.get` for each. The plan does not say whether `continue` for an active intent counts toward the 20. If it does (the natural reading of "at most 20 rows"), the 20 oldest rows are active intents, every drive looks at the same 20, and a newer withdrawn want is never reached. If it does not count, every drive reads all rows from `catalog` (hundreds of sibling calls in a 3 s budget). T13 tests "no queued call for an active intent" with a handful of rows and cannot see either problem. Also, the plan sends withdrawals for offerings too (B6 says "a withdrawn version" without a kind). The EM doc describes the step for a want only (EM doc, "Wants and bids", point 8.3), and today an offering's withdrawal is not sent at all, so this is a new behaviour for offerings that no criterion asks for.

*Failure case.* Ravi publishes 30 offerings to the guild exchange, then publishes a want and closes it. The 20-row window is full of his old active offerings, so the want's withdrawal is never sent.

*Fix.* Ask `catalog` once: `intent.list { status: "withdrawn" }` exists ([intent_ops/input.rs:83](../../../../crates/roym_catalog/src/app/intent_ops/input.rs#L83); add `kind` filter and paging if needed), then look at the `published_to` rows of only those intent ids (the rows are keyed `<intent_id>|<address>`, so use a prefix read). Cap the work by rows that need a send, not by rows read. Decide in the plan whether offerings are in (then say so in section 2.3 and add a test) or not (then filter by kind, and keep the offering backlog row). Add a test with 100 active rows and one withdrawn want.

*Status:* Fixed (10db79a8)

#### P5 — major — The withdrawal mark (Q5 (a)) is a write that any verified caller can repeat without limit

*Where:* Q5 ([plan:277-298](slice-f2-implementation-plan.md#L277)); B8; [publication_ops.rs:166-168](../../../../crates/roym_exchange/src/app/publication_ops.rs#L166) and [:361-378](../../../../crates/roym_exchange/src/app/publication_ops.rs#L361) (a withdrawn version is taken before `check_rate_limit`, `record_publication_and_prune` and `admission::admit_publish`); EM doc security notes (:605-615); F1a review P3 and F1b P1 (an unmetered path for a stranger).

*Problem.* Today a withdrawn version needs no budget and no admission because it only deletes rows. It writes nothing. With a mark, it writes one row per `intent_id`. The intent id comes from the issuer's own key ([intent.rs:581](../../../../crates/roym_core/src/intent.rs#L581)), and anyone can make keys and sign withdrawn envelopes with them. `exchange.publish` is open to any verified caller. So one caller with a loop writes marks for ever, for intents that the exchange never held. The plan says only that the existing prune removes marks after `retention_secs`, which bounds age but not count.

*Failure case.* A stranger with one verified key signs 10 000 withdrawn wants with 10 000 new keys and publishes each. Each call writes a mark row and costs the stranger nothing. The exchange's `withdrawals` collection grows by 10 000 rows a minute until the retention ends (30 days or more), and `check_not_stale` reads it on every publish.

*Fix.* Write a mark only when the exchange holds a publication for that `intent_id` (the `existing_row` the function already loads). A withdrawn version for an unknown intent writes nothing, as today. That bounds the marks by the publications that passed the rate limit and the admission check. Keep the mark small and delete it when the publication it replaced would have left the index. With Q5 (b), also stop at the want's `closes_at_secs`. Add a hostile test: 1 000 withdrawn versions of unknown intents leave the collection empty.

*Status:* Fixed (10db79a8)

#### P6 — major — Wants and offerings share one SQL read with no kind clause, so wants use up the read limit of offering searches

*Where:* D-F2-2 ([plan:651-683](slice-f2-implementation-plan.md#L651)): "`reads` stays without a kind clause: the evaluator decides"; [columns.rs:21](../../../../crates/roym_core/src/browse/columns.rs#L21) and [reads.rs](../../../../crates/roym_core/src/browse/reads.rs) (no `kind` column or clause today); [browse_ops.rs:63-86](../../../../crates/roym_exchange/src/app/browse_ops.rs#L63) (`scan_matches`, `compute_facets` with `EXCHANGE_READ_LIMIT`, `count_other_currency`); [search_ops.rs:209-215](../../../../crates/roym_exchange/src/app/search_ops.rs#L209) (`listed_clauses`).

*Problem.* Today the index holds only offerings, so the SQL read and the guest's evaluator see the same rows. After F2 it holds both kinds in one table. Every read (results, facets, other-currency count, listed rows) reads up to `EXCHANGE_READ_LIMIT` rows, evaluates each in the guest, and sets `truncated` when the limit is reached. With no `kind` in the SQL, a want row is read and then dropped by the evaluator. The plan says the price columns of a want hold its budget, so a price filter also matches wants in SQL. Wants are cheap to publish (every member of an admitted SynOrg may publish them), so they can fill the read window.

*Failure case.* An exchange holds 2 000 wants and 300 offerings. A search for offerings reads the first `EXCHANGE_READ_LIMIT` rows by the index order. If most are wants, the page shows few offerings, `truncated.results` is true, facet counts are low, and offerings beyond the window are not found at all. The `exchange.find` on a client shows an exchange that "has almost nothing".

*Fix.* Add a `kind` column to `BrowseColumns` and the index row, and one clause `{ "kind": <query kind> }` in `listed_clauses` (or a shared helper that all reads use). Keep the evaluator check as the second line. Add a test (T5 or a new one): 1 500 wants and 20 offerings; an offering search returns all 20 with `truncated` false; the same for a want search. Re-check `count_other_currency` and the facet read.

*Status:* Fixed (10db79a8)

#### P7 — major — Any bidder who passes first contact can fill the wanter's store and bid list, and the list is cut at 200 before it is sorted

*Where:* D-F2-7 ([plan:771-795](slice-f2-implementation-plan.md#L771)); D-F2-10 ([plan:831-865](slice-f2-implementation-plan.md#L831)); section 7.3 row "An unmetered call path for a stranger" ([plan:1166](slice-f2-implementation-plan.md#L1166)); [cards.rs:134-166](../../../../crates/roym_transaction/src/app/sync/cards.rs#L134) (every other arm needs an enquiry or demand the node already holds; the want arm is the first that needs only a public record); [quote_ops.rs:682-726](../../../../crates/roym_transaction/src/app/quote_ops.rs#L682) (`store_received_quote`).

*Problem.* A quote for an enquiry or a demand is tied to something the receiver holds. A bid is tied only to a public want, so anyone can send one. First contact is rate-limited, but it is limited per sender, not per bid. After it, one bidder can send many bid cards, each with its own quote id (`sequence` differs). For every card the wanter's node stores the quote, its disclosures and history rows, and, for an unknown or closed want, writes a ledger row and sends a decline. The plan's answer (section 7.3) is "at most one decline card per quote version", which is not a limit on the number of versions. `transaction.bids` reads at most 200 rows and then sorts. A bidder with 200 junk bids can push real bids out of the list, and the Hub cannot show or accept them.

*Failure case.* A competitor passes first contact once and sends 500 bids on Asha's want. Asha's node stores 500 quotes. Her bid list shows 200 rows with `truncated: true`; a real bid may be among the other 300. Her Close declines the first 200 open bids only (see P8).

*Fix.* Add limits and write them in section 4 and the backlog: at most N open bids from one bidder DID on one want (for example 3), and at most M open bids on one want (for example 100). Over the limit, refuse the card with `refuse_card` and a reason, and send no reply (a reply to junk is the amplification). For `want-unknown`, hold at most K auto-declines a day for each sender. Sort before the cap in `transaction.bids` (open first), and show `truncated` in the Hub. Add a hostile test: 10 bids from one bidder leave 3 stored.

*Status:* Fixed (449fe90a)

#### P8 — major — `close-want` can do an unbounded amount of signing in one call, and it loops on a bid that was accepted at the same time

*Where:* D-F2-11 ([plan:867-880](slice-f2-implementation-plan.md#L867)); B17; T25; [decline_ops.rs:70-130](../../../../crates/roym_transaction/src/app/decline_ops.rs#L70) (`resolve_declined_target`: "cannot decline a quote that has already been accepted"); D-F2-7 `decline_waiting`.

*Problem.* Two things.
1. **Bounded work.** Step 3 declines "each row of `transaction.bids` in state `open`" inside the one call that the Hub makes. Each decline reads the held quote, signs a record, writes rows and sends a card. With up to 200 rows (the list cap), this is far over the guest's call limit (5 s by default for a dispatch). The plan has the right helper (the ledger row and `decline_waiting`) but uses it only for failures.
2. **A half-accepted bid.** `resolve_declined_target` refuses with "cannot decline a quote that has already been accepted" when the wanter accepted but the bidder's half has not arrived (`has_unrefused_counterparty_half`). `transaction.bids` shows the state `accepted` only when an agreement row exists, so this bid is still `open` in the list. `close-want` collects the refusal in `warnings`, and `decline_waiting` keeps the ledger row for the next run ("a failed send keeps the row"). The row then fails again at every drive, for ever.

*Failure case.* Asha accepts Ravi's bid, and at once taps Close. Ravi's node is offline, so no agreement row exists. `close-want` tries to decline Ravi's bid, is refused, and writes a ledger row that fails at every drive. The call also answers a `warnings` entry that the Hub does not show.

*Fix.* In `close-want`: write the `want-decline:` ledger rows for all open bids (one cheap write each), try at most 10 inline, and let the drive send the rest; answer `pending_declines: n` so the Hub can say "closing, 3 still to answer". In `decline_waiting`: an "already accepted" refusal is final, so delete the row. In `transaction.bids`: add a state `accepting` (my half accepted, no agreement yet) so the Hub does not offer Decline for it. Add tests: 50 open bids, one call, at most 10 declined inline, the rest by the drive; and the half-accepted case.

*Status:* Fixed (10db79a8)

#### P9 — minor — Step order: T14 cannot pass in S3, and S1 flips a Hub test whose Hub code is in S8

*Where:* T14 ([plan:1118](slice-f2-implementation-plan.md#L1118)) is in S3, but `transaction.close-want` and the event are built in S5 (D-F2-11, S5); S3 also adds "the wake's `on_events`". Point 2.2-20 flips the Hub test `record_forward.test.ts:158` "in the step that removes each refusal", and that refusal (refusal 3) goes in S1, but the Hub change (`record_forward.ts`, the `record-forward-want-not-shown` message) is in S8 (D-F2-16).

*Problem.* A step must build and pass its tests before the next starts (plan section 6). T14 needs a method that does not exist yet. The Hub test cannot flip in S1 without the Hub code, and stage 1 should not leave a Hub test in a state that fails.

*Fix.* Move T14 to S5 (the manifest test of the wake list may stay in S3). Say that the Hub's record-forward test flips in S8, and that in stage 1 a forwarded want is shown by the old Hub as "not shown" (which is safe). Re-check the whole "Step" column of section 7.1 against section 6.

*Status:* Fixed (10db79a8)

#### P10 — minor — `published_to` rows are not bounded by 8: `publish-to-source` accepts any address

*Where:* D-F2-5 ([plan:728-734](slice-f2-implementation-plan.md#L728)): "at most 8 (one per source; `MAX_SOURCES`)"; [client_sources.rs:218-232](../../../../crates/roym_exchange/src/app/client_sources.rs#L218) (the doc comment says the `source` need not be a registered source, on purpose).

*Problem.* The plan says the list has at most one row per source. But the owner may publish to any address, so the rows for one intent are not limited, and the drive sends one call for each. The caller is the owner, so this is not a security hole, but the stated bound is false, and `exchange.published-to` "at most 8" would hide rows.

*Fix.* Either cap the rows for one intent (for example 16, refuse the 17th address with a code), or drop the claim and page `published-to`. Test the cap.

*Status:* Fixed (10db79a8)

#### P11 — minor — The bid card check invents a "Retry" state instead of the existing defer rule

*Where:* D-F2-7 ([plan:781](slice-f2-implementation-plan.md#L781)): `Err(e) -> Retry // leave the card unfiled`; T19; [demand.rs:30-50](../../../../crates/roym_transaction/src/app/sync/cards/demand.rs#L30) and [receipts.rs:23-42](../../../../crates/roym_transaction/src/app/sync/receipts.rs#L23) (`defer_or_refuse`, which defers until `MAX_DEFER_SECS` after the envelope's issue time, then refuses).

*Problem.* The demand arm already has the pattern for a sibling that is down: `call_sibling`, then `Refused` → `refuse_card`, `Transport | BadReply` → `defer_or_refuse`. The plan's `Retry` has no end: a card stays unfiled for as long as `catalog` errs. F1a R32 and F1b R9 were findings of this kind (copied error handling).

*Fix.* Use `call_sibling` and `defer_or_refuse` in `check_bid`, and say so in D-F2-7. T19 then also checks that a card older than `MAX_DEFER_SECS` is refused.

*Status:* Fixed (10db79a8)

#### P12 — minor — A later version of a bid may answer a different want, and the guard works one way only

*Where:* point 2.2-10 and D-F2-8 ([plan:422-428](slice-f2-implementation-plan.md#L422), [:819](slice-f2-implementation-plan.md#L819)); [quote_ops.rs:682-726](../../../../crates/roym_transaction/src/app/quote_ops.rs#L682) (`store_received_quote` overwrites the pointer row for a quote id whatever it answers); [quote_ops.rs:406-414](../../../../crates/roym_transaction/src/app/quote_ops.rs#L406).

*Problem.* The plan fixes the bidder's side (`want_intent_id` of the prior row against the input). The wanter's side has no such rule. A bidder can send version 2 of a quote that answered want A, now answering want B. The row's `want_intent_id` moves from A to B, so the bid disappears from A's list, and B gets a bid that went through only B's checks. Also, the sender guard compares the two sides only when the input has a `want`; a revision of a bid sent with an `enquiry_record_id`, or the other way round, must be refused as well.

*Fix.* In `store_received_quote`, refuse a version whose `answers` kind or `intent_id` differs from the prior row's (a quote answers one request for all its versions). Make the sender guard a full comparison of the prior answer and the new one. Add both tests.

*Status:* Fixed (449fe90a)

#### P13 — minor — The bidder's own side has no want title to show, and "Answers your want" is the wrong wording there

*Where:* D-F2-16, quote card ([plan:969](slice-f2-implementation-plan.md#L969)): "draws 'Answers your want: <title>'"; the bid form holds the want only while it is open.

*Problem.* The quote card knows `answers.intent_id` and `record_id`. The wanter's node can read the want from `catalog`. The bidder's node holds no copy of the want after the form closes, so the card has no title. "Answers your want" is also wrong for the bidder, whose card shows "Your bid on a want".

*Fix.* Either keep the verified want envelope with the bid (a small row written by `quote.set { want }`, exported with the bundle, with a size limit) and draw the title from it, or draw "A bid on a want" with no title on the bidder's side and the title on the wanter's side only. Decide and test it (T33).

*Status:* Fixed (10db79a8)

#### P14 — minor — The home exchange of a bid and the `published_to` address may not be the same identifier

*Where:* Q4 and B14/B19; `transaction.bids` notice `home-exchange-not-published` ([plan:259-275](slice-f2-implementation-plan.md#L259), [:850-851](slice-f2-implementation-plan.md#L850)); [client_sources.rs:231](../../../../crates/roym_exchange/src/app/client_sources.rs#L231) (`source` is free text from the owner); backlog "alias canonicalization" (`D-B4-29`).

*Problem.* The bidder writes `home_exchange` from the address in its own source list. The wanter compares it with the address it typed or picked when it published. Both are `did:key` values, but they come from two different people's lists, and the backlog says alias handling is still open. If the forms differ, every honest bid gets the notice, and the notice loses its value.

*Fix.* S0 should check which form `exchange.sources`, `exchange.find` (`sources[0].source`) and `publish-to-source` use, and the plan should say that all three use the exchange's routing id as `exchange.info` reports it. Add a test where the wanter publishes with the id from `exchange.sources`, the bidder finds it through another source row, and the notice is absent.

*Status:* Fixed (10db79a8)

#### P15 — minor — The plan and the status row still say PR #452 is open and name the F1b branch

*Where:* plan "Base" ([plan:10-22](slice-f2-implementation-plan.md#L10)), "Dependencies", and the F2 row of [status.md](status.md) ("on `feat/m08f-f1b-membership-status` at `df4ab234`"); the prompt for this round names the branch `feat/m08f-f2-wants-bids` and PR 453.

*Problem.* #452 merged as `dd1a7aa4`, so "F2 starts after PR #452 merges" is now true, and the base is `main`. I confirmed that the code is the same as at `df4ab234`, so no link needs to change. The branch and PR 453 named in the prompt did not exist when I started. I made the branch from `main`.

*Fix.* Change the Base paragraph and the status row to say: base `dd1a7aa4` (`main`, F1b merged), links re-checked. State the real branch name and PR when the PR opens.

*Status:* Fixed (10db79a8)

#### P16 — minor — Two functions are close to the length limit, and the size table has errors and gaps

*Where:* [drive.rs:33](../../../../crates/roym_exchange/src/app/drive.rs#L33) (`drive_until`, about 93 lines); [publication_ops.rs:117](../../../../crates/roym_exchange/src/app/publication_ops.rs#L117) (`publish`, about 94 lines); D-F2-18 first row ("`roym_core/src/intent.rs` (578 lines today in `transaction.rs`; `intent.rs` has room — check S0)"); section 7.4.

*Problem.* The plan says the quote intake and `quote.set` grow, but it names neither `drive_until` nor `publish`. Both get new code (the withdrawal call, the `want-closed` check, the mark) and are at the limit of 100 lines, so clippy `too_many_lines` fails unless the code goes into helpers. The D-F2-18 row mixes two files: `intent.rs` is 607 lines (room for `areas()` and `closes_at_secs()`), and `transaction.rs` is 578. The size table also omits the parent module of the new `roymctl` file `roym/wants.rs`, which needs a `mod` line (check that it has room).

*Fix.* Add `drive_until` and `publish` to the "files near the limit" table with the plan "new code only in `drive/withdrawals.rs` and `publication_ops/marks.rs`; the main function gains one call each". Correct the D-F2-18 row.

*Status:* Fixed (10db79a8)

## Plan review round 2 — Claude Sonnet 5.5 (Claude Code), 2026-12-19

Plan reviewed: [slice-f2-implementation-plan.md](slice-f2-implementation-plan.md) after the fix commit `10db79a8` (now 1 532 lines), on branch `feat/m08f-f2-wants-bids`. Code facts are checked on the same code as round 1 (no code change since `dd1a7aa4`).
Checkout: the main checkout, not a git worktree.

**Re-check of round 1.** I read every changed part of the plan against the code. 14 of the 16 fixes are right (P1 to P6, P8 to P11, P13 to P16). Two are wrong or partial and go back to Open: P7 and P12. The plan and the status row name PR #453 as a link, but no such PR exists yet. I accept it, because the prompt names 453, and I changed nothing for P15.

**Summary of round 2:** 0 blockers; 2 earlier items reopened (P7 major, P12 minor); 3 new minor items (P17 to P19). All 5 fixed in `449fe90a`.

### Round 1 items checked

- **P1 fixed.** D-F2-6 now runs the step first, on both settings paths, and `drive_until` keeps one call. The code facts match: the early return with no settings is at [drive.rs:33-39](../../../../crates/roym_exchange/src/app/drive.rs#L33). T13 tests a node with no settings row and a failed feed read.
- **P2 fixed.** At most 2 sends a drive, started only while 2.5 s of the 5 s wake limit remain, and the row's `withdrawal` is stored before the call. This matches `ENQUEUE_PROBE_BUDGET` of 2 s ([proxy.rs:97](../../../../crates/router/src/proxy.rs#L97)). Two probes that start at 0 s and 2.4 s end by 4.4 s, so there is 0.6 s of margin on the 5 s limit. That is enough, and T13 uses a fake 2 s enqueue.
- **P3 fixed, with the gaps in P18.** The own-exchange case is applied in process, an enqueue refusal counts a try, `None` re-enqueues with the same key, and the key is a short digest under 256 bytes.
- **P4 fixed, with the cost point in P17.** The step now asks `catalog` for withdrawn wants only ([intent_ops/input.rs:83](../../../../crates/roym_catalog/src/app/intent_ops/input.rs#L83) takes `kind`, `status`, `offset`, `limit`), and offerings are out of scope (backlog row).
- **P5 fixed.** The mark is written only when `existing_row` is `Some`. T39 sends 1 000 withdrawn versions of unknown intents. Under Q5 (b) the mark stops at the close time.
- **P6 fixed.** `kind` is a column and a clause of `listed_clauses` and `exchange_filter` ([browse_ops.rs:143](../../../../crates/roym_exchange/src/app/browse_ops.rs#L143)), so results, facets and `count_other_currency` all use it. T38 has 1 500 wants and 20 offerings.
- **P8 fixed, with the small point in P19.** `close-want` writes a ledger row for every open bid, signs at most 10 inline, and reports `pending_declines`. The state `accepting` uses the two receipt halves that `AgreementRow` has ([app.rs:186-210](../../../../crates/roym_transaction/src/app.rs#L186)). An "already accepted" refusal ends the ledger row.
- **P9, P10, P11, P13, P14, P15, P16 fixed.** T14 is split between S3 and S5, and the Hub test flips in S8. `published_to` is capped at 16 rows with `published-to-limit`. The bid check uses `call_sibling` and `defer_or_refuse` as the demand arm does ([demand.rs:30-50](../../../../crates/roym_transaction/src/app/sync/cards/demand.rs#L30)). The bidder's card says "Your bid on a want". Point 2.2-21 states one address form, and `SourceRow.did`, `exchange.info` and `admit::service_id` agree with it. `drive_until` and `publish` are named in the size table, and the D-F2-18 row is corrected.

### Owner questions

All seven are still open and the plan has no new owner answer. My views from round 1 stand. One addition: Q5 (b) is now simpler to build, because the mark is already bounded by held intents; (a) and (b) differ only in how long a mark lives.

### Findings

Items P7 and P12 above are reopened with the notes below. P17 to P19 are new.

**Note on P7 (reopened).** The plan limits open bids (3 for each bidder and 100 for each want) and caps `want-unknown` auto-declines at 5 a day for each sender. The closed-want path has no limit. In the D-F2-7 pseudo-code `Ok(Some(want)) if status != Active or closes_at <= now -> Decline("want-closed")` comes before the two open-bid checks. The text under it says "Closed wants decline as before (bounded by the open-bid cap)". That is not true: a declined bid is no longer open, so it is not in the count. A bidder who passes first contact can send any number of bids to a closed want. For each one the wanter's node stores the quote and its history, writes a ledger row, signs and sends a decline. *Fix:* count the auto-declines of both codes, `want-unknown` and `want-closed`, in the same per-sender daily counter, and refuse (no reply) over the cap. Or count all stored bids of one sender on one want, not only the open ones. Say which in D-F2-7, and change the sentence "bounded by the open-bid cap". Add the case to T40: 50 bids from one sender to a withdrawn want leave at most 5 declines and no more stored rows.

**Note on P12 (reopened).** D-F2-8 now says both sides compare the "`answers` kind and referenced id" of the new version with the prior row's. For a bid the referenced id in `Answers::Want` is `{ intent_id, record_id }`. A new version of a bid may answer a newer version of the same want (point 2.2-10, T16: "a revision answers a newer version of the same want"). If the guard compares the `record_id`, T16 fails; if it compares the `intent_id`, the text must say so. The sentence "uses `want_intent_id` for a bid and now checks the full answer" does not settle it. *Fix:* write the rule as a table: enquiry and demand compare the `record_id` (as today); want compares the `intent_id` only. Use the same rule in the sender guard and in `store_received_quote`. Add to T15 the case that a new version answering a newer record of the same want passes, on both sides.

#### P17 — minor — The withdrawal step pages through every withdrawn want of the person, on every drive

*Where:* D-F2-6 pseudo-code ([plan:843-846](slice-f2-implementation-plan.md#L843)): "for each page while live rows needing work < 20 and deadline allows"; [intent_ops.rs:559-606](../../../../crates/roym_catalog/src/app/intent_ops.rs#L559) (`intent.list` reads all rows with `query_all`, sorts by `updated_at_secs` newest first, then skips and takes).

*Problem.* The fix removed the cost of active rows, but the cost now grows with the number of closed wants. Each page call reads all the person's withdrawn wants again (the `skip` happens after the read), and the loop goes on while fewer than 20 rows need work. Most closed wants have a delivered row, so no row needs work, and the loop pages to the end of the history on every drive (every 60 s and on each event). With 1 000 closed wants that is 10 `catalog` calls that each read 1 000 rows, plus the `published_to` reads. When the deadline stops the loop, the next drive starts again at page 0, so an undelivered row on an old page is reached only if the first pages are fast enough.

*Failure case.* A wanter who closed 2 000 wants over a year has one old withdrawn want whose exchange was offline for weeks. Each drive reads 2 000 rows 20 times and stops by the deadline before page 20, so that want's withdrawal is never sent.

*Fix.* Start from `published_to`, not from `catalog`. Give the row `kind` and `closes_at_secs`. Read only live rows of kind want whose close time has not passed (an indexed read, bounded by the wants the person has open or has withdrawn without a delivery), then `intent.get` each one. A row for a want past its close time needs no withdrawal (the want leaves the exchange by itself), so mark it done and never read it again. This also removes the paging and the catalog list. Add a test with 1 000 delivered rows and one old undelivered row.

*Status:* Fixed (449fe90a)

#### P18 — minor — The withdrawal step does not check `stopped`, and an in-process withdrawal has no failure path

*Where:* D-F2-6 pseudo-code ([plan:821-860](slice-f2-implementation-plan.md#L821)).

*Problem.* Two gaps in the code that the plan lists step by step.
1. A row that stopped after 5 tries keeps its `withdrawal` with the same `record_id`, so the test `row.withdrawal.record_id != current.record_id` is false and the row goes to the `else` branch. `queued_status(key)` is `None` (the enqueue never worked), and the branch "None → enqueue again, counting one try" starts again. The row goes past 5 tries for ever, and uses one of the 2 sends of every drive.
2. For the own exchange, the in-process publish is assumed to succeed, and the row is marked `withdrawn`. The in-process publish can answer an error (for example `no-exchange` when the node has no exchange settings, or a storage error). The pseudo-code then marks a want as withdrawn that is still listed.

*Fix.* Skip a row with `withdrawal.stopped` at the top of the loop (do not count it as work). Mark an own-exchange row `withdrawn` only when the in-process publish answers success; on an error count a try with the same stop rule. Add both cases to T13.

*Status:* Fixed (449fe90a)

#### P19 — minor — `accepting` must follow the refused-half rule, and the daily counter rows need a prune

*Where:* D-F2-10 `state` ([plan:976-985](slice-f2-implementation-plan.md#L976)); D-F2-7 ("counted in a ledger counter row"); [decline_ops.rs:352-371](../../../../crates/roym_transaction/src/app/decline_ops.rs#L352) (`has_unrefused_counterparty_half`).

*Problem.* The plan defines `accepting` as "the agreement row has my (counterparty) half but no quote-author half". But the existing guard that refuses a decline ignores a half that the author refused (a `refused:<record_id>` ledger row, or a snapshot `NotFormed` that is not deal-level). A bid whose half was refused would be shown as `accepting` for ever, with no Decline button, and `close-want` would never decline it. The sender's per-day counter rows (`MAX_WANT_UNKNOWN_DECLINES_PER_DAY`) are one row for each sender and day, and nothing deletes them.

*Fix.* Define `accepting` with `has_unrefused_counterparty_half` (the same helper that `decline` uses), and `not-formed` for a refused half. Add the case to T41. Add a prune of counter rows older than 2 days to `decline_waiting` or the drive, with a test. Also say that `published_to` rows of offerings are never deleted (the withdrawal is not sent), and that this is bounded by 16 for each intent.

*Status:* Fixed (449fe90a)

## Plan review round 3 — Claude Sonnet 5.5 (Claude Code), 2026-12-19

Plan reviewed: [slice-f2-implementation-plan.md](slice-f2-implementation-plan.md) after the fix commit `449fe90a`. Checkout: the main checkout, not a git worktree. Code facts are checked on the branch head; the F2 code commits on the branch (`a8a8cb2e`, `f6f0c693`) do not change the facts used here.

**Summary of round 3:** 0 blockers; the 5 items open after round 2 (P7, P12, P17, P18, P19) are all confirmed fixed; 2 new minor items (P20, P21). 2 open.

### Round 2 items checked

- **P7 fixed.** D-F2-7 now uses one counter, `MAX_AUTO_DECLINES_PER_DAY` = 5 for each sender and UTC day, for both `want-unknown` and `want-closed`, and the card is refused with no reply over the cap. The counter row key and the prune (at most 100 rows older than 2 days, in `decline_waiting`) are stated. T40 has 50 bids to a withdrawn want.
- **P12 fixed.** The `same_request(prior, new)` table is correct: enquiry and demand compare the `record_id`; a want compares the `intent_id` and allows a newer `record_id`. It is used on the sender and the receiver. T15 has the newer-record case.
- **P17 fixed in design, with one new cost in P20.** The step now reads indexed live want rows of `published_to` (`kind`, `withdrawn`, `done`). Collections declare indexes through `ensure_coll` ([app.rs:107](../../../../crates/roym_exchange/src/app.rs#L107)), so this is possible; S0 also asks to confirm the filter on these fields. A row past its close time is marked `done`. There is no paging and no `catalog intent.list`.
- **P18 fixed.** A `stopped` row is skipped at the top; an own-exchange row is marked `withdrawn` only when the in-process publish answers success; an error counts a try.
- **P19 fixed.** `accepting` and `not-formed` now use `has_unrefused_counterparty_half` ([decline_ops.rs:352](../../../../crates/roym_transaction/src/app/decline_ops.rs#L352)); a refused half is false there, as the plan says. The counter prune is in D-F2-7 and D-F2-11. Offering rows of `published_to` are stated as never deleted and bounded by 16 for each intent.

### Owner questions

All seven are still open and there is no new owner answer. My views from round 1 stand.

### Findings

#### P20 — minor — Active wants are read on every drive, so an old row can starve a later withdrawn want

*Where:* D-F2-6 pseudo-code ([plan:828-840](slice-f2-implementation-plan.md#L828)): `rows = ... oldest published_at_secs first`, `for row in rows while deadline allows`, `current = catalog intent.get(row.intent_id)`, and `work` counts only withdrawn rows.

*Problem.* The new read removes the closed-want history, but it includes every **active** want that is not yet past its close time. Each of those rows costs one `catalog intent.get` sibling call on every drive (every 60 s and on each event). The call is made once for each row, so a want published to 16 exchanges is read 16 times. The rows come in a fixed order (oldest first) and the loop stops at the deadline. Nothing caps the number of wants a person may hold (I found no limit in `catalog`). If the first rows are active wants, rows after the deadline are never reached, and a withdrawn want that sits later in the order is never sent. This is the same failure as round 1 P4, now caused by active wants and not by history.

*Failure case.* A person with 150 active wants, each published to 8 exchanges, withdraws the newest one. Each drive makes 1 200 `intent.get` calls in order, stops by the deadline, and the withdrawal row (the newest) is never examined.

*Fix.* Do both: (a) call `intent.get` once for each `intent_id` in a drive and reuse the answer for its other rows; (b) store `checked_at_secs` on the row, order by oldest check first, and set it after each check, so every row is examined within a bounded number of drives. Alternatively, ask `catalog` once for the ids of recently withdrawn wants (a bounded `updated_at` window) and read only those rows. Add to T13: 300 active want rows followed by one withdrawn want still sends within a few drives.

*Status:* Fixed (90469dd2)

#### P21 — minor — A stopped row past its close time is never marked `done`, and a new attempt is not counted as a send

*Where:* D-F2-6 pseudo-code ([plan:831-875](slice-f2-implementation-plan.md#L831)).

*Problem.* Two small gaps.
1. The loop skips a `stopped` row first (`continue`), and only afterwards tests `row.closes_at_secs <= now`. A stopped row therefore never becomes `done` when the want passes its close time. It stays in the live read for ever. The 30-day delete only applies to rows with `withdrawn == true`. Such rows are few (5 failed tries each), but the live read grows with them on every drive.
2. In the `Rejected | GivenUp` and `None` branches, a new attempt or a re-enqueue is started, but `sends` is not increased. These calls take the same 2 s probe as the first send, so the limit of 2 sends and the 2.5 s rule can be passed.

*Fix.* Test `closes_at_secs <= now` before the `stopped` skip (mark it `done`). Increase `sends` in every branch that calls `enqueue_tracked`. Add both cases to T13.

*Status:* Fixed (90469dd2)

## Plan review round 4 — Claude Sonnet 5.5 (Claude Code), 2026-12-19

Plan reviewed: [slice-f2-implementation-plan.md](slice-f2-implementation-plan.md) after the fix commit `90469dd2`. Checkout: the main checkout, not a git worktree.

**Summary of round 4:** 0 blockers; P20 and P21 are confirmed fixed; 1 new minor item (P22). 1 open.

### Round 3 items checked

- **P20 fixed.** `catalog intent.get` is called once for each `intent_id` in a drive (`current_by_intent`). Rows are sorted by `checked_at_secs` oldest first, and `checked_at_secs = now` is stored after each check, so every row is reached in a bounded number of drives. The field is a new `published_to` field, left out of the `exchange.published-to` answer, and listed in the S0 confirm step and in T13 (300 active rows and one withdrawn want).
- **P21 fixed.** The `closes_at_secs <= now` test now comes before the `stopped` skip, so a stopped row of a closed want becomes `done`. `sends` is increased in every branch that calls `enqueue_tracked` (first send, `Rejected`/`GivenUp` retry, `None` re-enqueue).

### Owner questions

All seven are still open and there is no new owner answer. My views from round 1 stand.

### Findings

#### P22 — minor — The withdrawal step has no cap on rows it reads and writes, and it can use the whole drive time before the feed reads

*Where:* D-F2-6 pseudo-code ([plan:828-846](slice-f2-implementation-plan.md#L828)): `for row in rows while deadline allows`, with `row.checked_at_secs = now; store` on every examined row.

*Problem.* The cap `MAX_WITHDRAWALS_PER_DRIVE = 20` counts only rows whose want is withdrawn. Active rows are not counted. The loop reads all live rows, and after the P20 fix it also **writes** each examined row (a new `checked_at_secs`). With many active wants, every drive rewrites hundreds of rows until the deadline. The plan does not say which deadline this is. The step runs before the feed reads (round 1 P1), and the drive has `DRIVE_WORK_MS` = 3 s of its 5 s wake limit. If this step uses that time, the feed reads (and so the membership status work of the exchange) run late or not at all, which is the failure round 1 P1 closed.

*Failure case.* A person has 400 active wants, each on 4 exchanges (1 600 rows). Each drive reads 1 600 rows, makes up to 400 `intent.get` calls and up to 1 600 writes. It stops at the deadline, and `exchange.drive` has no time left for its feed reads.

*Fix.* Give the step its own limits: examine at most N rows a drive (for example 100) and spend at most a fixed share of `DRIVE_WORK_MS` (for example 1 s), with `again = true` when rows remain. Because rows rotate by `checked_at_secs`, a cap is safe. Write a row only when something changed (`done`, a withdrawal field), or write `checked_at_secs` only for rows that were really examined within the cap. Name the constants. Add to T13: 1 600 active rows leave at most N examined and the feed read still runs in the same drive.

*Status:* Fixed (08fd7dfd)


## Code review round 1 — Claude Opus 5.5 (Claude Code), 2026-12-20

Reviewed: [PR #453](https://github.com/syneroym/syneroym/pull/453), `git diff origin/main...2b858556` (25 commits, base `dd1a7aa4`; 196 files). The code was written by DeepSeek v4.1 Flash. Checkout: the main checkout `/Users/pari/gitSyneroym/syneroym`, not a git worktree. `git pull` said "Already up to date". This is the first code review round, so there are no earlier R items to re-check.

**Summary:** 1 blocker, 2 major, 9 minor (R1 to R12). **12 open** at the end of the round; R10 was closed the same day by the owner's confirmation, so **11 open**.

### What was checked and found correct

- **CI.** `gh pr checks 453` on `2b858556`: Lints, licenses & checks, Test 1/6 to 6/6, Playwright E2E and CLA pass; Benchmarks and Coverage are skipped. I take this as proof that the full suite passes. The Playwright log prints 86 + 4 + 22 passed, which matches status.md. A local Vitest run prints 1 112 tests (status.md: 1 112); 9 of them fail only because my machine is not on UTC, and the two files pass with `TZ=UTC`.
- **What I ran.** `mise run build:roym`, then one temporary substrate test on two real nodes (R1), run twice: once on the branch and once with a one-line fix. I removed the test and the fix and rebuilt; the tree is clean.
- **The six refusals (D-F2-1).** `refuse_want` is deleted. `exchange.publish`, `publish-to-source`, the record forward, the library, `exchange.import` and `exchange.search` take a want. `shop.*` still returns no want. `rg 'want-not-published|HomeExchangeNotSupported|AnswersKindNotSupported' crates apps` finds nothing.
- **Index and search (D-F2-2).** `IntentPayload::areas` and `closes_at_secs` are used by admission, the index, `check_result` and the library. `BrowseColumns.kind` and the budget as price columns; `listed_clauses` adds `kind` and `closes_at_secs > now`; `evaluate` compares the item kind with the query kind and drops a want at its close time. T38's 1 500/20 cases pass in CI.
- **Library (D-F2-3).** `verify_candidate` is symmetric (`not-an-offering`, `not-a-want`); `MergedHit` has `kind` and a `want` view built from the verified payload, not from the source row.
- **`exchange.publish` (D-F2-4) and the mark (D-EM-17).** `want-closed` only for an `Active` want; a verify failure carries `data.code`; the mark is written only when a publication row was held, read like a stored row until `retention_secs`, and pruned by the existing prune.
- **`published_to` (D-F2-5).** The 16-row cap runs before the remote call; the row is written after a good remote answer; `exchange.published-to` is local `Owner`; withdrawn want rows are pruned after 30 days; the backup has both new sections and schema version 12.
- **The withdrawal step logic (D-F2-6).** Rows past close become `done` before the `stopped` skip; one `intent.get` per intent per drive; at most 100 rows, 20 withdrawals and 2 sends; state stored before each enqueue; every enqueue branch counts a send; 5 tries stop a row; the own exchange is applied in process only on success. The step runs before the feed work and with no settings. But the queued call itself is wrong (R1).
- **Bid intake (D-F2-7).** `check_bid` refuses a bid for another person, defers on a catalog transport error, declines `want-unknown`/`want-closed` under the 5-a-day cap, and enforces 3 per bidder and 100 per want before filing. A revision with the same `quote_id` is not counted. A decline is queued only after the quote is stored and verified.
- **`quote.set { want }` (D-F2-8, D-F2-9).** `load_verified_want` gives the four codes of B13 and opens the conversation with the signed `conversation_address`. `Answers::same_request` is used on the sender and in `store_received_quote`; a refused revision on the receiver goes through `refuse_card`. `want_intent_id` is set in all three builders. The transaction schema version goes to 13, which S0 found was needed and the Deviations record.
- **`transaction.bids` and `close-want` (D-F2-10, D-F2-11).** State order matches the plan (`not-formed`, `accepted`, `accepting`, `declined`, `expired`, `open`); sort before the 200 cap; `truncated`; the issuer of the want must be the owner. `close-want` withdraws, writes one ledger row per open bid, tries at most 10 inline, reports `pending_declines`, records the event, and a second call sends nothing new.
- **`home_exchange` and `found_at` (D-F2-13, D-F2-14).** `did:key` checks on both term types and on `found_at`; `home-exchange-set-by-node` for an enquiry quote; `home_exchange_for` gives `None` and a warning on a sibling error; the as-listed check compares all other terms and then allows absent or equal to `found_at`.
- **Wiring.** `transaction` depends on `exchange` in the manifest, the native bindings and the router test; the exchange wake has `transaction.want-closed`; no cycle. AGENTS.md's Roym paragraph says both.
- **Access.** `transaction.bids`, `transaction.close-want` and `exchange.published-to` are local only. No wire table changed.
- **Change docs.** D-EM-13 to D-EM-19 sit in the EM doc and match Q1 to Q7 by number and meaning (but see R10). The Deviations cover sections 2.3 1 to 22 of the plan, the transaction schema bump and the `roymctl` wait change. AG, IN, ML and VX cells are filled.
- **Rules.** No production `.rs` file passes 800 lines; no new `TODO`/`FIXME`; no planning reference in code (`check-planning-refs` passes in CI); the oversized list and the duplication ratchet pass in CI. No `innerHTML` in the new Hub files.

### Findings

#### R1 — blocker — A withdrawal never reaches a remote exchange: the queued call sends the frame without the JSON array

*Where:* [withdrawals.rs:358-387](../../../../crates/roym_exchange/src/app/drive/withdrawals.rs#L358) (`enqueue_current`: `params` is the frame object as a string). Compare [remote_call.rs:28](../../../../crates/roym_exchange/src/app/remote_call.rs#L28) (`json!([frame]).to_string()`), [obligation outbox.rs:134](../../../../crates/roym_obligation/src/app/drive/outbox.rs#L134) and the wake params in [roym.toml:95](../../../../crates/roym_core/app/roym.toml#L95): `invoke` takes a JSON array that holds one frame string.

*Problem.* `enqueue_tracked` is called with `params = {"method":"exchange.publish","params":{...}}`. The callee's `invoke` expects `["<frame>"]`. Every delivery fails, the drive counts a try on each `Rejected`/`GivenUp`, and after 5 tries the row is `stopped`. The remote exchange keeps listing the closed want until its close time, and bidders keep finding it. EM-26 does not work for any exchange on another node. No test saw this: the unit tests record `params` in `RecordedTrackedCall` but never check it ([drive/tests/withdrawals.rs](../../../../crates/roym_exchange/src/app/drive/tests/withdrawals.rs)), and every substrate test publishes to the wanter's **own** exchange ([common/roym_want.rs:73](../../../../crates/substrate/tests/common/roym_want.rs#L73), `exchange_did = wanter.dids["exchange"]`), which takes the in-process path.

*Failure case (proved).* A temporary substrate test on two nodes: node 2 publishes a want to node 1's exchange, then calls `transaction.close-want`. After 150 s node 1's `exchange.search { kind: "want" }` still lists the want, and node 2's `exchange.published-to` shows `"withdrawal": { "tries": 5, "stopped": true }, "withdrawn": false`. With only `let params = json!([frame]).to_string();` changed, the same test passes in 27 s.

*Fix.* Wrap the frame: `let frame = json!({...}).to_string(); let params = json!([frame]).to_string();`. Add a unit test assertion that the recorded `params` parses as a one-element array whose string is an `exchange.publish` frame with the withdrawn envelope. Add a substrate test where the want is published from the node that is **not** the exchange, closed, and dropped from the remote exchange's search. That remote path is the case EM-26 is about.

*Status:* Fixed (ea3f8471, 73b80873) — proof: with the frame unwrapped the new unit test failed (`invoke params are a one-element array`); restored. Remote test added in 73b80873.

#### R2 — major — EM-26's offline-exchange test is not written, but the F2 Tasks box is ticked and the backlog says unit tests cover it

*Where:* plan T32 ([plan:1426](slice-f2-implementation-plan.md#L1426)); EM doc EM-26 row and the "Hub, story and checks" Deviation ([change.md:946](../../changes/roym-exchange-membership/change.md#L946)); backlog row "Closing a want whose exchange is offline is not tested end to end"; [roym_want_bid_e2e.rs:141](../../../../crates/substrate/tests/roym_want_bid_e2e.rs#L141) (the only close test, own exchange only).

*Problem.* EM-26's own text says "A test closes a want while one of its exchanges is offline: the want leaves that exchange after it comes back". Exit criterion 1 of the plan needs a passing test for every criterion. The Deviation and the backlog row say the "simulated stop/restart and retry paths" in unit tests cover it. R1 shows they do not: they passed while no withdrawal could reach any remote exchange. The F2 Tasks box is ticked with the criterion unmet.

*Failure case.* R1 shipped green. Any later break of the remote send, the retry after a restart, or the 70 s / 150 s bounds also stays green.

*Fix.* After R1, write T32 as planned: the want is published to two exchanges on two other nodes; one exchange node is stopped; `close-want`; the online exchange drops it within 70 s; the stopped node is started and drops it within 150 s. Then remove the backlog row and the "not written" sentence in the Deviation. If the owner prefers to defer it, keep EM-26 marked as partly met in its Test cell and say plainly in the backlog row that no real-node test of a remote withdrawal exists.

*Status:* Fixed (73b80873) — proof: with the R1 wrap unwrapped, the new test failed with `the online exchange drops the closed want within 70 s` after 114 s; restored. Backlog row removed.

#### R3 — major — `decline_waiting` sends every queued decline in one call, from every sync and drive, and retries a permanent failure forever

*Where:* [waiting.rs:103-121](../../../../crates/roym_transaction/src/app/want_bids/waiting.rs#L103) (`pending_rows` reads all rows; the loop has no cap; only an "already accepted" refusal deletes a row); callers [sync.rs:94](../../../../crates/roym_transaction/src/app/sync.rs#L94) and [drive.rs:75](../../../../crates/roym_transaction/src/app/drive.rs#L75).

*Problem.* Plan review P8 (major) bounded the signing of `close-want` to 10 inline declines because one call must not sign without limit. The rest now goes to `decline_waiting`, which signs and sends **all** of them in one call. It runs at the end of every `transaction.sync` (the Hub calls it for any open conversation) and every `transaction.drive` (10 s wake limit). Any refusal other than "already accepted" keeps the row, with no try count. Examples of permanent refusals: "the quote does not verify" (for example the bidder's certificate was revoked) and "only the counterparty can decline". Such a row is signed again and refused again on every sync and drive.

*Failure case.* A wanter closes 3 wants with 100 open bids each. `close-want` sends 10 each and leaves 270 rows. The next sync of any conversation tries 270 `decline_with_code` calls in one RPC; the drive does the same and runs past its 10 s wake limit. One bid whose quote no longer verifies is retried on every sync, for ever.

*Fix.* Cap one run (for example 10 rows, oldest `created_at_secs` first) and let the drive report `again` while rows remain. Store a try count in `WantDeclineRow`; delete a row on a refusal that cannot change (`invalid_params`) or after N tries, and keep it only for storage or transport errors. Add to T21/T41: 50 pending rows and one sync send at most 10; a row with a refused quote is gone after N runs.

*Status:* Fixed (48f94fd4) — proof: with the run cap raised to 100 and permanent-refusal deletion disabled, both new tests failed (permanent row kept; 40 declines sent); restored.

#### R4 — minor — An error in the withdrawal step now stops the membership feed reads of the drive

*Where:* exchange [drive.rs:38](../../../../crates/roym_exchange/src/app/drive.rs#L38) (`withdrawals::run(...).await.map_err(...)?`).

*Problem.* Plan review P1 made sure a feed error cannot stop a withdrawal. The reverse is now true: any error in the withdrawal step (a catalog `intent.get` transport error or bad reply, a `queued_status` error, a `published_to` write error) returns from `drive_until` before `remove_dropped_authorities` and the feed reads. Before F2 the feed reads did not depend on the client half.

*Failure case.* One `catalog` row that does not deserialize as `IntentGetOutput` gives `BadReply` on every drive. The exchange on that node never reads its authorities again; after a day each authority is stale and the exchange admits no one.

*Fix.* Run the step, log its error as a warning, set `again = true`, and go on to the feed work. Keep the `?` only on the settings read. Add a T13 case: a failing `intent.get` still lets the feed read run in the same drive.

*Status:* Fixed (ecd4324f) — proof: with the step error propagated by `?`, the new test panicked on `drive_until(...).unwrap()` with `-32603`; restored.

#### R5 — minor — The withdrawal step reads every live row, and its 1 s budget counts only `intent.get` time

*Where:* [published_to.rs:153-172](../../../../crates/roym_exchange/src/app/published_to.rs#L153) (`live_want_rows`: `query_all_with_ids` with no limit, then sort in the guest); [withdrawals.rs:54-67, 116-131](../../../../crates/roym_exchange/src/app/drive/withdrawals.rs#L54) (`examine_ms` adds only the time of uncached `intent.get` calls).

*Problem.* D-F2-6 says "limit MAX_ROWS_EXAMINED_PER_DRIVE + 1" and "stops looking at rows after `EXAMINE_BUDGET_MS` = 1 000 ms from the start of the step". S0 was to confirm whether the data layer can order and limit; the S0 commit message (`20ee2275`) does not say, and the Deviation still says "reads indexed live want rows". The code reads all live rows on every drive, and the row writes (`store_row` for each examined row) are not counted in the 1 s budget.

*Failure case.* 1 600 live active rows: each drive reads all 1 600 rows and up to 100 writes; slow writes can take the step past 1 s with `examine_ms` still under the budget.

*Fix.* Measure the budget from `start_ms` (`now_ms() - start_ms`), as the plan says. Either use an ordered, limited read, or record in the Deviation that the step reads all live rows and sorts them in the guest (the fallback that S0 allowed), with the reason.

*Status:* Fixed (ecd4324f) — proof: with the step budget disabled, the fake 2 s enqueue test sent 2 calls instead of 1; restored.

#### R6 — minor — The bid caps read the full state of every bid on the want for every incoming card, including declined and expired bids

*Where:* [sync/cards/want.rs:138-151](../../../../crates/roym_transaction/src/app/sync/cards/want.rs#L138).

*Problem.* For each card, `check_bid` calls `bid_state` for every pointer row of the want. `bid_state` makes an `AGREEMENTS` query, `has_unrefused_counterparty_half` and a decision read. Declined and expired rows can never be `open`, but they still cost these reads, and their number has no cap. A card that is then refused (`bidder-limit`) still pays the whole scan.

*Failure case.* A want with 100 open and 400 declined bids: each new card (or each repeat card from a bidder already at 3) costs about 2 000 reads before it is refused.

*Fix.* Before `bid_state`, skip a pointer with `declined_at_secs` set or `pointer_expiry <= now`, because neither can be `open`. Stop counting once both caps are reached.

*Status:* Fixed (48f94fd4)

#### R7 — minor — After a want is closed, every bid shows `home-exchange-not-published` and `answers-earlier-version`

*Where:* [bids.rs:294-302](../../../../crates/roym_transaction/src/app/want_bids/bids.rs#L294).

*Problem.* D-EM-16 says the notice is for a `home_exchange` "not an address in the want's `published_to`". The code counts only rows with `withdrawn == false`. When the drive delivers the withdrawal, every row becomes `withdrawn`, so every bid, the accepted one too, gets `home-exchange-not-published`. `latest_record_id` becomes the withdrawn version, so every bid also gets `answers-earlier-version`.

*Failure case.* The wanter opens the bid list of a closed want to look at the accepted bid. It shows two warnings that are false for that bid.

*Fix.* Match `home_exchange` against any `published_to` row of the want. Compare `answers_record_id` with the last **active** want version (or skip the notice when the want is withdrawn). Add a T27 case after `close-want`.

*Status:* Fixed (48f94fd4, 99566b1e) — proof: with the old notice logic, `a_closed_want_does_not_flag_its_bids_with_stale_notices` failed on `["answers-earlier-version", "home-exchange-not-published"]`; restored. Parity case added.

#### R8 — minor — Two "why" comments were lost

*Where:* [publication_ops/marks.rs:37-39](../../../../crates/roym_exchange/src/app/publication_ops/marks.rs#L37) (`check_not_stale`); [verify.rs:284](../../../../crates/roym_federated_query/src/verify.rs#L284) (`verify_candidate`).

*Problem.* The old `check_not_stale` comment explained why `supersedes` is needed (the signing clock has one-second resolution, so a real edit can tie on `issued_at_secs`) and that replay of an old envelope rewrites or deletes a live listing. The old `verify_candidate` comment explained that a hostile or broken exchange can return the other kind. Both reasons are gone.

*Failure case.* A later change drops the `supersedes` test as redundant, and a same-second edit is refused as stale.

*Fix.* Bring back both reasons, updated: a mark reads like a stored row; a hostile exchange can return an offering for `kind: want` or a want for `kind: offer`.

*Status:* Fixed (ecd4324f)

#### R9 — minor — Import rule breaks, four new `too_many_arguments` allows, and dead code in the bid check

*Where:* [bids.rs:350](../../../../crates/roym_transaction/src/app/want_bids/bids.rs#L350) (`crate::app::decline_ops::DeclineRow` while `decline_ops` is imported); [answer.rs:132](../../../../crates/roym_transaction/src/app/as_listed_ops/answer.rs#L132) (`super::super::quote_ops::home::home_exchange_for`); [quote_ops.rs:222](../../../../crates/roym_transaction/src/app/quote_ops.rs#L222) (`super::quote_ops::home::…` inside `quote_ops` itself; `home::home_exchange_for` is enough); [published_to.rs:199](../../../../crates/roym_exchange/src/app/published_to.rs#L199) (`syneroym_roym_core::method::Reply`); [browse.rs:347](../../../../apps/roymctl/src/commands/roym/browse.rs#L347) (`syneroym_roym_core::clock::now_secs()`). `#[allow(clippy::too_many_arguments)]` on `finish_publish`, `withdraw_publication`, `record_publish` and `advance_remote` (49 → 53 in `crates`). [sync/cards/want.rs:38-42, 65, 97-98](../../../../crates/roym_transaction/src/app/sync/cards/want.rs#L38): `BidCheck::Take { notice }` is never read (`bids.rs` computes the notice again), and `_row`, `_envelope` are unused.

*Problem.* AGENTS.md: types by `use`, functions through their parent module, no inline paths with several `::`. The plan says `publish` "gains one call"; instead `finish_publish` takes 11 arguments.

*Failure case.* Review noise and more allows; a reader thinks the intake notice is stored.

*Fix.* Import `DeclineRow`, `home`, `Reply` and `clock`. Pass a small struct to `finish_publish`/`withdraw_publication` (they share `record_id`, `issued_at_secs`, `now`) and to `advance_remote`. Make `BidCheck::Take` a unit variant and drop the two unused parameters.

*Status:* Fixed (48f94fd4, ecd4324f) — `too_many_arguments` allows under `crates/` 53 → 49; clippy `-D warnings` clean.

#### R10 — minor — D-EM-13 to D-EM-19 are written as decisions, but the owner answered none of Q1 to Q7

*Where:* [change.md:880-888](../../changes/roym-exchange-membership/change.md#L880); status.md F2 row ("Questions Q1 to Q7 stayed open").

*Problem.* A `D-EM-n` row is an owner decision. Here the builder took the plan's recommendations, and for Q7 chose against the recommendation (one PR, D-EM-19). The intro line says the owner had not answered, but the rows read as settled, and later slices will cite them.

*Failure case.* F3 or M08G builds on D-EM-17 (a mark for offerings too) or D-EM-16 (notice, not refusal) as if the owner had chosen it.

*Fix.* Ask the owner to confirm Q1 to Q7 before merge. Then either keep D-EM-13 to D-EM-19 with "confirmed by the owner on <date>", or move the unconfirmed ones under Deviations until they are confirmed.

*Status:* Fixed (bd8c34ba) — the owner confirmed D-EM-13 to D-EM-19 as written on 2026-12-20, D-EM-19 included; the EM doc and status.md say so.

#### R11 — minor — Two Hub files grew past the plan's limits, and the change doc gives a wrong line count

*Where:* `crates/roym_web/ui/src/screens/exchanges.ts` 785 → 803 lines (plan section 7.4: "at most 15 lines here"); `crates/roym_web/ui/src/quote_form/form.ts` 849 → 909 (plan: "at most 20 lines here"; the bid mode was to go in `quote_form/bid.ts`, which holds only the envelope lookup); [change.md:946](../../changes/roym-exchange-membership/change.md#L946) says `form.ts` has 891 lines.

*Problem.* AGENTS.md caps a production source file at 800 lines. The xtask check covers only `.rs` files, so review is the only check here. `exchanges.ts` crosses 800 with this change. The Deviation states a wrong number.

*Failure case.* The next change to either file adds to a file that is already over the cap.

*Fix.* Move the bid branch of `submitQuote` (want envelope, revision lookup, `home_exchange`, opening the conversation) into `quote_form/bid.ts`, and the kind-switch wiring of `buildSearch` into `exchanges/kind_switch.ts`, so `exchanges.ts` is under 800 and `form.ts` is not larger than about 869. Fix or remove the line count in the Deviation.

*Status:* Fixed (1aca2855) — `exchanges.ts` 799 lines, `form.ts` 865 lines; eslint, `tsc --noEmit` and full Vitest 1112 passed.

#### R12 — minor — EM-27's "same progress snapshot as List-Search" has no test

*Where:* [roym_want_bid_e2e.rs:81-89](../../../../crates/substrate/tests/roym_want_bid_e2e.rs#L81); EM-27 Test cell; plan T30.

*Problem.* T30 says the receipt and the first progress snapshot "have the same field set and states as a List-Search deal made in the same test". The test checks only that `agreement.get` is `agreed` with both halves, and that `agreement.progress` is a JSON object. No List-Search deal is made. The unit test `quote_for_an_enquiry_and_for_a_want_give_equal_receipts` covers the receipt, not the snapshot.

*Failure case.* A Want-Bid deal's progress snapshot differs from a List-Search one (a missing field, another first state), and every test passes.

*Fix.* In T30, make one List-Search deal on the same nodes (for example with `common/roym_flow.rs`), and compare the key sets of both receipts and both first snapshots and their `state` values.

*Status:* Fixed (73b80873) — proof: with the progress reply given a want-only extra key, the test failed comparing the snapshot key sets; restored.

## Code review round 2 — Claude Opus 5.5 (Claude Code), 2026-12-20

Reviewed `f7117cfa..09f93fec` (fix commits `ea3f8471`, `48f94fd4`, `ecd4324f`, `1aca2855`, `73b80873`, `99566b1e`, `09f93fec`) against R1 to R12, the plan and AGENTS.md. Code was not changed.

**What was checked.**

- **R1:** `enqueue_current` now sends `["<frame>"]`, the same shape as `remote_call.rs` and the obligation outbox. The new unit test parses the recorded params as a one-element array. Confirmed fixed.
- **R2:** `a_want_published_to_two_remote_exchanges_leaves_both_even_after_one_restarts` publishes to two remote exchange nodes, stops one, closes the want, and checks that each exchange drops it. Run locally after `mise run build:roym`: 4 of 4 `roym_want_bid_e2e` tests passed, 0 skipped; this test took 67 s. The backlog row moved to resolved, and EM-26 names the test. Confirmed fixed.
- **R3:** `decline_waiting` sends at most 10 rows per run, oldest first. It deletes a row on `-32602` or after 5 tries, and `transaction.drive` reports `again` while rows remain. Every `invalid_params` that `resolve_declined_target` returns is permanent (not the counterparty, already accepted, does not verify). A send failure after the fence row is written does not return `Err`, so a transient transport problem does not use up tries. The Deviations section records this. Confirmed fixed.
- **R4:** A withdrawal-step error no longer stops the feed reads. Confirmed fixed, but the new `again` on error is a new problem (R13).
- **R5:** The examine budget is now measured from the start of the step. Deviations explains why all live rows are still read (one indexed filter; the data layer has no payload sort or limit). Confirmed fixed.
- **R6:** `check_bid` skips declined and expired pointers before `bid_state` and returns as soon as a cap is reached. Confirmed fixed.
- **R7:** The `answers-earlier-version` notice is skipped for a withdrawn want, and the home-exchange check ignores the `withdrawn` flag. Only `drive/withdrawals.rs` sets that flag, and only for a closed want, so no case is lost. Confirmed fixed.
- **R8:** Both "why" comments are back (`marks.rs`, `verify.rs`). Confirmed fixed.
- **R9:** The imports are fixed. `RecordStamp`, `PublishContext`, `PublishedToEntry` and `SendBudget` replace the long argument lists. `allow(clippy::too_many_arguments)` under `crates/` is 49, the same as `main`. `BidCheck::Take` is a unit variant. Confirmed fixed.
- **R10:** The owner confirmed this (`bd8c34ba`).
- **R11:** `exchanges.ts` has 799 lines and `form.ts` has 865 (plan limit 869). The new code is in `quote_form/bid.ts` and `exchanges/kind_switch.ts`. Confirmed fixed.
- **R12:** T30 compares the receipt and first-snapshot key sets and `state` with a List-Search deal on the same nodes. Confirmed fixed.
- Targeted runs: `cargo nextest run -p syneroym-roym-exchange -p syneroym-roym-transaction` 468 passed; the substrate run above.
- The F2 row in `status.md` had been overwritten by the fix commit, which dropped the plan, plan-review, build and round 1 evidence. This round restores that text and adds the fix and round 2 evidence after it.

### New findings

#### R13 — minor — A withdrawal-step error makes the exchange drive run again every second, and the error goes to raw stderr

*Where:* [drive.rs:38-44](../../../../crates/roym_exchange/src/app/drive.rs#L38) at `09f93fec`; test `a_failed_withdrawal_step_does_not_stop_the_feed_read` in [drive/tests/withdrawals.rs](../../../../crates/roym_exchange/src/app/drive/tests/withdrawals.rs#L105); EM Deviations bullet "Withdrawals ride the exchange drive".

*Problem.* On a step error the drive sets `again = true`. The wake worker stores this as `has_pending` (`crates/substrate/src/runtime/wake.rs:268`), and on its next 1 s tick (`wake.rs:98`, `:155`) it starts the drive again. An error that does not go away is hit again at once, for example a catalog `intent.get` transport error or a data-layer write error on one row. So the drive, with its own-authority round and staleness and policy work, runs every second instead of every 60 s. The new test asserts `out.again` with an `intent.get` that always fails, so it proves the loop instead of guarding against it. The message goes out through `eprintln!`. That is the only `eprintln!` in Roym production code. Other drive problems go to the reply's `warnings`, which the wake worker logs with `warn!` (`wake.rs:265`). The exchange `DriveOutput` has no `warnings` field.

*Failure case.* The catalog service fails its sibling calls for a while. The exchange drive then runs about 60 times a minute instead of once, and it writes one raw stderr line each time. That line does not go through `tracing`, and in the native build it does not carry the service id.

*Fix.* On a step error, leave `again` unchanged. The 60 s interval and the next `membership.status` or `transaction.want-closed` event retry it. Add `warnings: Vec<String>` to the exchange `DriveOutput` (`#[serde(default, skip_serializing_if = "Vec::is_empty")]`), push the error there, and remove the `eprintln!`. Change the test to assert `!out.again`, that the feed call still happened, and that the warning is present. Update the Deviations bullet.

*Status:* Fixed (15c8bc9f) — proof: with the old error branch (`again = true`, no warning), `a_failed_withdrawal_step_does_not_stop_the_feed_read` failed on `!out.again`; restored.

**Summary of round 2:** R1 to R12 are confirmed fixed (R10 by the owner). There is 1 new minor item (R13). 0 blockers, 0 major, 1 minor. **1 open.**

### CI on `9138c706` (R13 fix and round close)

R13 is confirmed fixed: the error goes to `DriveOutput.warnings`, which the wake worker logs with `warn!`, and `again` is unchanged. `roym-exchange` 84 passed.

CI run 50574878254 failed in Playwright E2E. Lints and Test 1/6 to 6/6 pass, and the first two Playwright suites pass (86 and 4). The demo suite had 2 failed and 19 passed:

- Story 50 (`50-roym-deal.spec.ts:231`): Bob's Hub did not show the agreement receipt within 60 s. Two full local demo runs passed story 50, so this is a one-time CI failure and not a finding.
- Story 91 (`91-roym-want-bid.spec.ts:67`, "revise his first bid to 600"): the quote form did not close after submit. The run before the fix commits (`f7117cfa`, run 50569569803) passed, so this is new. It fails the same way locally (21 passed, 1 failed). This is R14.

#### R14 — blocker — Revising a bid from its quote card no longer sends the want, so the revision fails and story 91 is red

*Where:* [form.ts:319-326](../../../../crates/roym_web/ui/src/quote_form/form.ts#L319) at `9138c706`; [bid.ts `submitWantQuote`](../../../../crates/roym_web/ui/src/quote_form/bid.ts#L46); introduced by `1aca2855` (the R11 split).

*Problem.* Before the split, `submitQuote` took the want path whenever it had a want envelope. That included a revision started from the quote card with "New version". There `bid` is `undefined`, and the envelope comes from `findWantEnvelope(answers.intent_id)`. After the split, the want path runs only `if (bid)`. A revision from the card therefore goes to the plain `quote.set` branch with no `want`. The node does not accept it, and the form stays open with an error. No Vitest test covers a revision from the card, so the Hub suite (1112 passed) did not catch it.

*Failure case.* Bob opens his bid's quote card, presses "New version", changes the amount to 600 and submits. The form stays open and no new bid version is sent. Proof: a temporary change to `if (bid || answersWant)`, where `answersWant` is true when `reqCard` is a quote whose `answers.kind` is `"want"`, with `bid` made optional in `submitWantQuote` (`bid?.envelope`, `bid?.homeExchange`, `bid?.conversationAddress`). With it, `tsc --noEmit` passed and the full local demo passed (22 passed). The change was reverted, and the WASM was rebuilt from the branch.

*Fix.* Make the probe the real fix. Take the want path when `bid` is set or when the card being revised answers a want, and accept `bid?: QuoteBidInput` in `submitWantQuote`. Add a Vitest test that revises a want-answering quote card with no `bid` input and checks that `quote.set` is called with `want.envelope` from `findWantEnvelope` and with the earlier `quote_id`.

*Status:* Fixed (1a181ba9) — proof: with the card-revision want path reverted to `if (bid)`, the new Vitest test failed (`expected undefined to deeply equal { envelope: 'env_want_1' }`); restored.

**Summary of round 2 after CI:** R1 to R13 are fixed (R10 by the owner). There is 1 new blocker (R14). **1 open.**

### Check of the R14 fix at `71a3da37`

- **R14:** confirmed fixed (`1a181ba9`). `submitQuote` sets `wantRevision` when the card being revised answers a want, and it takes the want path for `bid || wantRevision`. `submitWantQuote` accepts `bid: QuoteBidInput | undefined`. The new Vitest test revises a want-answering quote card with no `bid` input. It checks `want.envelope` from `exchange.find` and `exchange.run-envelope`, the earlier `quote_id`, the kept `home_exchange`, and that no `enquiry_record_id` or `demand` is sent.
- `0ff60ff5` (not a review item): the full browse-source timing test now holds `serial_guard` and waits until all 50 offerings are listed before the timed call. This does not loosen the timing check.
- Local runs: Vitest 1113 passed (110 files, `TZ=UTC`). After `mise run build:roym`, the full demo passed 22 of 22, story 91 included.
- CI run 50585715451 on `71a3da37` passed: lints, Test 1/6 to 6/6, Playwright E2E 86 + 4 + 22, and CLA.

**Final state:** 0 blockers, 0 major, 0 minor. **0 open.**
