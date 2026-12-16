# M08F slice F0 — review

*Reader: the developer who fixes the exchange and membership change doc, the developers who plan F1a to F5, and the project owner. This file holds the review findings for slice F0. F0 has no implementation plan: the [exchange and membership change doc](../../changes/roym-exchange-membership/change.md) stands in for it. Plan review findings are P1, P2, …. Code review findings are R1, R2, …. Ids are never renumbered. Every item has a status: `Open`, `Fixed (<sha>)`, `Rejected: <reason>` or `Deferred: <backlog link>`.*

## Plan review round 1 — Claude Opus 5.5 (Claude Code), 2026-12-16

Plan reviewed: [roym-exchange-membership/change.md](../../changes/roym-exchange-membership/change.md) (written by Claude Opus 5.5), on branch `docs/exchange-membership-change-doc` at `b83ccb34`. The code facts are checked on that commit; its code is the same as `main` at `5ef4d5ad` (the branch changes only docs).
Checkout: the main checkout `/Users/pari/gitSyneroym/syneroym`, not a git worktree. `git pull` said "Already up to date".
This is round 1, so there are no earlier items to re-check.

**Note on the reviewer.** The prompt names the reviewer "Claude Sonnet 5.5". This session ran on Claude Opus 5.5, the same model that wrote the doc. The heading names the model that really did the review. If the owner wants a review by a different tool, this round does not meet that rule.

**Change docs.** The prompt lists `roym-exchange-membership`, `roym-value-exchange`, `roym-intent-matching`, `roym-intents` and `roym-agreements`. I read all five. [task.md](task.md) names three of them ("Change docs"): `roym-value-exchange`, `roym-intent-matching` and `roym-exchange-membership`. It does not name `roym-intents` and `roym-agreements`, but the change doc changes both (`IN-6`, `inbox_address`, `found_at`, `home_exchange`). See P22. No change doc named by task.md is missing from the prompt's list.

**Summary:** 1 blocker, 10 major, 11 minor (P1 to P22). All 22 fixed in `f8b965ac`; P6, P14 and P15 with a small change to the proposed fix (see each status). The owner changed question 17 to `MAX_HOPS` 1 after this review (see "Owner answers").

### What was checked and found correct

- **The code links in the change doc.** I printed the target line of each of the 62 distinct `#L` links. Each one points at the named code or at its doc comment: for example `directory.rs:55` (`MAX_SOURCES`), `:70` (`FIND_SOURCE_TIMEOUT_MS` 1 700), `:73` (`DISPATCH_HEADROOM_MS` 3 000), `membership.rs:24`, `:71`, `:93`, `:161`, `:488`, `transaction.rs:331`, `deal.rs:376`, `deal/sd.rs:248`, `input.rs:17`, `router.rs:60`, `api.rs:37`, `app.rs:225`, `publication_ops.rs:33`, `:341`, `standing.rs:41`, `:146`, `:194`, `text_match.rs:71`, `:80`, `page.rs:145`, `gather.rs:30`, `:50`, `io.rs:243`, `admit.rs:83`, `lib.rs:178`, `:208`, `wake.rs:11`, `outbox.rs:133`, `decline.rs:24`.
- **Facts 1 to 18.** Each is true on the base. Fact 8 is right: FTS5 is used only in `rowid IN (… MATCH ?)`, and `Relevance` sorts as `Newest`. Fact 11 is right: the overview says `obligation` and `exchange` hold `CallTarget::Service` (VX doc:272), and AGENTS.md says two different things about it.
- **Risk 4 of the prompt (the caller DID is the exchange's routing id).** It holds, on both delivery paths. A guest call travels under its service's member master DID, not the node's identity (router test `a_guest_call_travels_under_its_services_member_master_not_the_node_identity`, [remote_dispatch.rs:207](../../../../crates/router/src/proxy/tests/remote_dispatch.rs#L207)). A call that a mailbox delivers gets the sealed sender's certificate master DID as caller ([mailbox_pull/message.rs:55](../../../../crates/router/src/mailbox_pull/message.rs#L55)). `admit::service_id` returns the same member master DID ([admit.rs:83](../../../../crates/roym_core/src/admit.rs#L83)). So the allow-list of `inbox` and the reader list of `membership.changes` can compare routing ids with the caller DID. The gap is the same-node case (P14).
- **The owner decisions in the change doc.** Each of questions 1 to 19 has a "Decided" line, and the design sections follow it, except the places in P12 and P13.
- **The sibling docs.** The intent-matching doc has the decisions of questions 10 to 14 and the `inbox.match` and want-reach notes. The overview has VX-34, the Federation section, the bids, first values and showcase entries. task.md has every "Open before planning" item marked Decided. The remaining gaps are in P12 and P22.
- **The wire table** (EM-4, "Wire-reachable methods") is complete for what the design describes: three methods on `membership`, five on `exchange`, one on `inbox`. No local method in the design is reachable from the wire.
- **The security model of the exchange's outbound calls** ("Who can make the exchange call out") is right for anonymous callers: an anonymous search makes no outbound call. The gaps are for verified callers (P6) and untrusted path fields (P15).
- **The want-reach policy (EM-42)** keeps the three rules in every place it is named: here, in the intent-matching deviations and in task.md F4.
- **The no-migration rule** is followed: no schema ladder, a `directory` bundle is refused by name.
- **"What a participant can do after this change"** is present. It is in plain words and invents no story. (The prompt says the slice-plan section does not apply.)

### The extra points of the prompt

1. **Time budget.** Fails for 2 hops with the default sandbox (P2), and the exchange's own search cannot run at the same time as its friend calls in the WASM build (P3).
2. **WASM fuel at the client.** Fails already at 1 hop (P1). The forwarding exchange's own work is fine (it only parses), but its answer size is not defined (P5).
3. **Relevance.** The "score in the guest over the candidate rows" option does not work, because a read holds at most 200 offerings in row-id order (P7).
4. **The inbox allow-list.** Holds (see above); the same-node case is open (P14).
5. **The changes feed.** The cursor itself is sound. The 30-day empty rows and `reload` agree. The read budget, the full read and the clock step back leave gaps (P10).
6. **The list of places a new service name joins.** Not complete (P16).
7. **The EM-3 source scan.** Not enough as written: it fails on `main` today and has a simple way around it (P11).

### Owner questions: reviewer view

All 19 questions are decided. I give a view on each decision. I raise no new owner question, except that P2 may send question 17 back to the owner.

- **Q1 (a), client half in `exchange`.** Agree. It keeps two services that call out. P11 is needed so that this stays true.
- **Q2 (a), one query method.** Agree. It also removes the second wire format from the federated library.
- **Q3 (b), a reader list.** Agree.
- **Q4 (b), 24 hours.** Agree. The 24 h value is missing from "First values" (P13).
- **Q5 (a), no bid count.** Agree.
- **Q6 (a), close is one action that declines every open bid.** Agree with the rule. The doc does not yet say which service does it or what happens when one step fails (P9).
- **Q7 (a), no first-contact fix in M08F.** Agree.
- **Q8, 10 results per friend, at most 4 friends.** Agree with the numbers, but only with a rule that bounds the results the client checks (P1, P4).
- **Q9 (a), with the policy hook.** Agree.
- **Q10 (a), off by default.** Agree.
- **Q11, 20 a day.** Agree.
- **Q12, as recommended.** Agree.
- **Q13 (a), drop the offering side.** Agree.
- **Q14, one category.** Agree.
- **Q15 (a), no showcase or fuel.** Agree.
- **Q16 (a), offered, not ticked.** Agree.
- **Q17 (b), `MAX_HOPS` 2.** I do not think 2 fits the current limits, and this can be shown with arithmetic now, not only by a later measurement in F5: the client's wait for 2 hops is 2 400 ms, and 2 400 + 250 + 3 000 ms is more than the 5 000 ms dispatch limit (P2). The client checking cost also grows about 4 times from 1 hop to 2 hops (P1). My view: ship `MAX_HOPS` 1 in M08F, keep the hop field and the budget rule so that a later change raises one constant, and ask the owner to confirm this change to question 17. The other way is to lower `DISPATCH_HEADROOM_MS` and fix the checking cap first (P1, P2); then 2 can fit.
- **Q18 (a), one owner.** Agree.
- **Q19 (a), "membership status".** Agree.

### Owner answers

- **Q17, changed on 2026-12-16 after this review:** `MAX_HOPS` is 1 in M08F, not 2. The hop field (`hops`), `visited` and the time budget rule (`BASE_MS + hops × HOP_MS`) stay, so a later change raises one constant. The client still chooses `hops`, but only 0 or 1 in M08F. For the fix session, this means:
  - In the change doc, update question 17's "Decided" line, "First values" (`MAX_HOPS` 1; `max_hops` 0 to 1), the `max_hops` setting in "Friend exchanges", EM-34, and the P12 places (Scope and Close-out can then keep "one hop"). Update the overview's VX-34 and "Hop count" lines, and the task.md Goal ("at most two").
  - P2: take fix (a). The parity test still asserts the rule with `MAX_HOPS`, which now gives 1 700 + 250 + 3 000 = 4 950 ms, as today.
  - P4: with one hop, a friend's part holds only that friend's own results. Write the rule anyway, so it is clear when `MAX_HOPS` is raised.
  - P1: still needed. One hop already gives up to 400 results for 8 exchanges.
  - Add a backlog row: "Forward searches more than one hop", with the conditions from P1, P2 and P4, target `TBD`.

### Author response, round 1 — Claude Opus 5.5 (Claude Code), 2026-12-16

I checked every finding against the code on this branch. Each one holds. Fixed in `f8b965ac`:

- The owner's answer on question 17 is applied: `MAX_HOPS` 1, in the change doc, the overview (VX-34, "Hop count", Scope, Rejected options) and task.md. The backlog row "Forward searches more than one hop" is added with the conditions from P1, P2 and P4.
- New facts 19 to 25 record what the findings rest on: `call-all` blocks a WASM guest, the 4 node-wide `call-all` slots, the dispatch time rule and its parity test, the client's checking cost, the browse read limits, the three M08D want refusals, and `CallTarget::Service` in generated bindings.
- One addition of my own to P1: the client verifies a status pair only when its issuer is trusted. A pair from any other issuer shows `unknown-authority`, which is never positive, so checking it costs instructions for no change in the label. Without this, two pairs for each member could double the evidence cost that the 73 % measurement covers.
- One addition of my own to P11: every Roym crate's generated `bindings.rs` names `CallTarget::Service`, so the source scan must leave it out, beside `roym_core::testing`.
- P7 also needed a rule for the two text indexes: the score comes from the trigram index when the query has a word of three or more letters, and from the word index otherwise.
- The second backlog row, "The host does not enforce which services call other nodes", is added now rather than at close-out.

I push back only on details of three fixes, not on the findings: P6 (how the exchange-wide limit is counted), P14 (keep a two-node test) and P15 (a fixed `visited` cap). The reasons are in each status.

### Findings

#### P1 — blocker — The client cannot check every forwarded result within its instruction budget

*Where:* EM-19, EM-33, "One search path", "The library" (change doc:347-394); [gather.rs:142](../../../../crates/roym_federated_query/src/gather.rs#L142); open-foundation Deviations (open-foundation doc:416).

*Problem.* EM-19 and EM-33 say the client verifies every result. With forwarding, one exchange's answer holds its own 10 results and up to 10 from each of 4 friends: 50 results. For 8 exchanges that is 400 results at 1 hop. At 2 hops each friend part can hold its own 10 and its own friends' 40, so one exchange's answer can hold 10 + 4 × 50 = 210 results, and the client up to 1 680. The measured worst case today is 80 results with full evidence: 7.3 billion instructions, 73 % of the 10 billion limit, and about 0.9 s. 400 results is about 5 times that.
Today the library avoids this by cutting each source's answer to `MAX_CHECKED_PER_SOURCE` (10) before it verifies. If F1a keeps that cut, the friends' results are always cut, because the exchange's own results come first in the merge. Then forwarding shows nothing.

*Failure case.* A person with 8 exchanges, each with 4 friends, searches a common word. The `exchange.find` call runs out of instructions and traps. The person sees an error and no results.

*Fix.* Change the client rule before F1a fixes the library shape (F1a already gives `find` a local source and remote sources):
1. The client parses every part, merges and removes duplicates first. Parsing is cheap compared with signature checks.
2. It verifies only the results that enter the merged page: at most `MAX_SEARCH_RESULTS` (50). When a result fails, it takes the next candidate. Refused results stay capped by `MAX_REFUSED_RESULTS` (20).
3. Write the bound into EM-19: "the client verifies at most 70 envelopes for one `find`, whatever the hop count", and add a test that runs the worst case (8 exchanges, full parts) on the WASM build under the default instruction limit, as the open-foundation ceiling test does today.
4. Drop the sentence "The F5 plan measures …" as the only guard: the arithmetic already shows the default case does not fit.

*Status:* Fixed (f8b965ac).

#### P2 — major — A 2-hop search breaks the dispatch time limit

*Where:* "Time" (change doc:362-367), "First values", question 17; [directory.rs:62-73](../../../../crates/roym_core/src/directory.rs#L62); parity test `find_time_fits_the_real_sandbox_defaults` ([dual_build_parity/directory.rs:969](../../../../crates/roym_web/tests/dual_build_parity/directory.rs#L969)); [sandbox.rs:68](../../../../crates/core/src/config/sandbox.rs#L68).

*Problem.* A guest call stops after `dispatch_epoch_timeout_secs` (5 s by default). Today `FIND_SOURCE_TIMEOUT_MS + 250 + DISPATCH_HEADROOM_MS` = 1 700 + 250 + 3 000 = 4 950 ms, just under 5 000 ms, and a parity test asserts it. The change doc gives each exchange `BASE_MS + hops × HOP_MS`. For `hops` 2 that is 2 400 ms, and 2 400 + 250 + 3 000 = 5 650 ms. The doc does not say that `FIND_SOURCE_TIMEOUT_MS` goes, or how the parity test changes.

*Failure case.* A person sets the hop count to 2. Every `exchange.find` call is stopped by the host at 5 s, during the result checks. The person gets an error, not a smaller result list.

*Fix.* Write the new rule into the doc: `BASE_MS + MAX_HOPS × HOP_MS + 250 + DISPATCH_HEADROOM_MS < dispatch epoch`, and make the parity test assert it with `MAX_HOPS`. Then either (a) set `MAX_HOPS` to 1 for M08F (my view, see Q17), or (b) lower `DISPATCH_HEADROOM_MS` to at most 2 300 ms. (b) is only possible after P1 bounds the checks to about 70 envelopes (about 0.9 s measured for 80). State which one in question 17, and ask the owner to confirm, because it changes the decided value.

*Status:* Fixed (f8b965ac).

#### P3 — major — In the WASM build an exchange cannot run its own search while it waits for its friends

*Where:* "Forwarded search" (change doc:497: "It runs its own search at the same time"), "Time"; [proxy.wit:121](../../../../crates/wit_interfaces/wit/proxy/proxy.wit#L121); [guest.rs:393](../../../../crates/app_host/src/guest.rs#L393).

*Problem.* `call-all` is one blocking host import for a guest. The WASM guest's `call_all` calls `px::call_all` and returns only when every call is done. The guest cannot run data-layer reads during that time. So in the WASM build the exchange does its own search and the friend calls one after the other. The native build can join them. The time rule assumes they overlap: the exchange keeps only `HOP_MS` (700 ms) for its own search, the transfers and the merge, and gives each friend `budget − HOP_MS`.

*Failure case.* `hops` 1, budget 1 700 ms. The exchange's own browse read takes 400 ms (the shop measurement allows up to 1 s). Then it calls the friends with a 1 000 ms limit. It answers after about 1 400 ms plus the merge, plus the transfer back. The client's 1 700 ms limit ends first, and the exchange's own results are lost too, which EM-35 forbids. The two builds also behave differently, so parity tests on timing will differ.

*Fix.* Write the order for both builds: (1) the exchange runs its own search first; (2) it then calls its friends with `timeout_ms = budget − elapsed − HOP_MS`, and gives each friend `budget_ms` equal to that same value; (3) if less than a minimum (for example 200 ms) is left, it does not forward and names each friend `timed-out`. Measure the worst own-search time on the WASM build and keep it inside `HOP_MS`, or raise `HOP_MS`. Remove "at the same time".

*Status:* Fixed (f8b965ac).

#### P4 — major — The merge cap per remote source makes the second hop add nothing, or makes it unbounded

*Where:* "The merge" (change doc:369), "Friend exchanges" (:498), EM-33.

*Problem.* The merge takes "up to the cap for each source (10)" from each remote source, and "a forwarded answer's own `parts` stay inside its part". The doc does not say whether a friend's nested results count against that friend's 10.
- If they count, friend F's answer is its own 10 first, then its friends' results. The cap of 10 always cuts at F's own results. The second hop never adds a result, but it still costs up to 128 calls and 700 ms.
- If they do not count, the answer grows to 210 results (P1) and past the size cap (P5).

*Failure case.* With `hops` 2 and the first reading, a person never sees a result from a friend of a friend, though the network did all the work.

*Fix.* Choose one rule and write it in "The merge": for example, "a remote source's part holds at most 10 results in total, its own and its nested parts' together, chosen by the same merge rule inside the part". With that rule the second hop shares the 10 places with the friend's own results. If that is not useful, this is one more reason for `MAX_HOPS` 1 (see Q17).

*Status:* Fixed (f8b965ac).

#### P5 — major — The 768 KiB answer cap is not split between the exchange's own page and its friends' parts

*Where:* EM-18, "Membership status in the answer" (change doc:340), "Forwarded search" (:497), "First values" (768 KiB); [page.rs:32](../../../../crates/roym_core/src/browse/page.rs#L32); [gather.rs:23](../../../../crates/roym_federated_query/src/gather.rs#L23).

*Problem.* Today `directory.browse` fills one page up to 768 KiB, with stored 32 KB thumbnails. Twenty own results with thumbnails are already about 640 KB. A forwarding exchange must also carry up to 4 friend parts (each one can be up to 768 KiB from that friend), each friend's `memberships` pairs, and nested `parts`. The doc does not say how the exchange fits them into its own 768 KiB, which part is cut first, or whether friends' results carry thumbnails in the merged page. The client's reply limit per source is 2 MiB (`MAX_SEARCH_REPLY_BYTES`), so a bigger answer is refused as `unreadable`.

*Failure case.* A forwarding exchange returns its own 20 results with thumbnails and 40 friend results. Either the friend results are silently dropped, or the answer passes 768 KiB and the client refuses the whole exchange as `unreadable`.

*Fix.* Add a size rule to "The merge": the own page is built first with the existing page builder; each friend part gets a fixed share (for example 96 KiB) and is cut by whole results; forwarded searches ask `thumbnails: false` (already said) and the merged page has thumbnails only for own results; the `memberships` list of the answer holds the pairs of every result it carries, still at most 2 per member. Add a test with 4 full friend parts and a full own page.

*Status:* Fixed (f8b965ac).

#### P6 — major — Forwarded searches can use up the node's `call-all` slots

*Where:* "Forwarded search", "Limits" (change doc:501), "Security notes"; [call_all_limits.rs:57](../../../../crates/sandbox_wasm/src/host_capabilities/call_all_limits.rs#L57); [sandbox.rs:117](../../../../crates/core/src/config/sandbox.rs#L117); [capabilities_call_all.rs:177](../../../../crates/sandbox_wasm/src/host_capabilities/capabilities_call_all.rs#L177).

*Problem.* At most 4 guests on a whole node may wait in `call-all` at once (`call_all_max_waiting_guests`). A fifth gets `call-all busy` at once. Each forwarded search holds one of these slots for up to `budget − HOP_MS` (1 000 ms at 1 hop). The only limits are 30 forwards a minute for one verified caller and 60 a minute at each friend. A verified caller is only a caller with a key: anyone can make many keys. The doc's security note covers only the anonymous caller.

*Failure case.* A stranger makes 10 keys and sends about 4 verified searches a second from them. Each holds a slot for 1 s. The exchange's own drive (feed reads, P10), the operator's own `exchange.find`, and every other app on the node that uses `call-all` get `call-all busy`.

*Fix.* (1) Add an exchange-wide forwarding limit, not only one per caller: at most one forwarded search in `call-all` at a time, and at most 60 a minute in total (the friends' own limit). Over it, answer with own results and every friend part `rate-limited`. (2) Name `call_all_max_waiting_guests` in "Facts checked in the code" and in "Security notes", and say "a verified caller is not a trusted caller". (3) Add a test: a burst of verified searches from many keys leaves one `call-all` slot free for the drive.

*Status:* Fixed (f8b965ac), with a different limit. A guest cannot count its own calls that wait in `call-all` across concurrent instances without a lease row that a crash can leave behind. So the exchange starts at most one forwarded search each second across all callers, with a conditional write on one `node_state` row. A forwarded call waits less than 1 s, so at most one holds a `call-all` slot at a time, and 60 a minute follows. Points (2) and (3) as proposed (facts 20, Security notes, EM-37 test).

#### P7 — major — Relevance cannot be scored in the guest over the candidate rows

*Where:* "Relevance" (change doc:342), fact 8, task.md F3; [browse.rs:65-67](../../../../crates/roym_core/src/browse.rs#L65); [text_match.rs:71](../../../../crates/data_db/src/text_match.rs#L71).

*Problem.* The doc leaves F3 to choose between a ranked text read in the data-layer interface and a score computed in the guest. The second option does not work. One directory browse read holds at most `DIRECTORY_READ_LIMIT` (200) distinct offerings and `DIRECTORY_ROW_LIMIT` (800) rows. The FTS5 filter gives no order, so the read takes the first 200 matches by row id. For a common word, the best matches may never be read. Two more points are not covered: (a) a BM25 score depends on the whole index, so a new publication changes every score and a cursor on the score can skip or repeat results between pages; (b) the trigram index and the word index (short words, ML-29) give two different scores.

*Failure case.* An exchange holds 5 000 offerings that contain "repair". A search for "phone repair" sorted by relevance reads the 200 oldest matches, and the best match (newest, with "phone repair" in the title) is not on any page.

*Fix.* Decide it in this doc, not in F3: the data layer gets a ranked text read (an order by `bm25` on `$search`, with the score in the result), in the WIT interface and in `data_db`, so both builds have it. The exchange reads the top 200 by text score, then adds distance and freshness in the guest (IM-6). Its cursor is a position in that set, and the doc says that pages can shift when the index changes. Say how the two text indexes are combined. Add the data-layer WIT change to "Scope", and the developer guide's data-layer section to "Close-out".

*Status:* Fixed (f8b965ac).

#### P8 — major — Three more places refuse wants today, and the doc removes only three of the six

*Where:* EM-21, "Publishing to an exchange" (change doc:322-329), differences row "Intents, IN-6"; intents doc Deviations (intents doc:563, :568); [verify.rs:95](../../../../crates/roym_federated_query/src/verify.rs#L95); [backup.rs:117](../../../../crates/roym_directory/src/app/backup.rs#L117); [browse_ops.rs:59](../../../../crates/roym_directory/src/app/browse_ops.rs#L59).

*Problem.* The doc says "Refusals 1 to 3 of `IN-6` are removed" and "refusals 4 and 5 stay". But M08D added more want refusals, recorded as Deviations of the intents doc:
- The federated query library marks every verified hit of kind `want` as refused, with reason `not-an-offering` (`verify.rs:95`).
- The `directory` backup import refuses a publication of kind `want` (`backup.rs:117`).
- `directory.browse` with `kind: want` answers an empty page (`browse_ops.rs:59`).
The doc does not name any of them.

*Failure case.* F2 builds wants. A giver runs `exchange.find` with `kind: want`. Every want comes back as "refused: not-an-offering". After a restore, `exchange.import` refuses the bundle because it holds a want.

*Fix.* List all six places in "Publishing to an exchange" and say what happens to each: the library accepts a want hit only when the query asked `kind: want` (and still refuses it for `kind: offer`, so the Hub never draws a want as an offering); `exchange.import` takes wants; `exchange.search` answers wants for `kind: want`. Add an EM row or extend EM-21, and record the change against the intents doc in "Differences".

*Status:* Fixed (f8b965ac).

#### P9 — major — "Close a want" crosses three services, and the doc does not say who does it

*Where:* EM-26 ("Closing the want follows question 6"), "Wants and bids" step 8 ("Question 6 decides"), question 6 (Decided (a)).

*Problem.* The owner decided that Close is one action: it withdraws the want everywhere and declines every open bid with `want-closed`. That needs three services: `catalog` signs the withdrawn version, `exchange` sends it to every exchange in `published_to`, and `transaction` declines each open bid. The doc names no method and no order. `exchange` does not depend on `transaction`, and the design wants no extra outbound callers. It also does not say what happens when an exchange in `published_to` is offline, or when the node stops between the steps.

*Failure case.* The wanter taps Close. The withdrawn version reaches 2 of 3 exchanges; the third is offline. The bids are declined, but the third exchange still lists the want and still sends match notifications.

*Fix.* Write the flow. One proposal: the Hub calls one local method, `transaction.close-want { intent_id }`, which (1) asks `catalog` to save the withdrawn version, (2) declines each open bid from `transaction.bids` with `want-closed`, and (3) leaves the publishing to `exchange`'s drive: the client half's drive sends any withdrawn version that a `published_to` exchange has not taken yet, and retries until it is taken. Each step can be repeated safely. Remove "follows question 6" from EM-26 and write the rule, and add a test for the offline exchange.

*Status:* Fixed (f8b965ac).

#### P10 — major — The status feed reads can fall behind the EM-11 bound

*Where:* "The status cache" (change doc:300-316), EM-11, "`membership.changes`"; [wake.rs:11](../../../../crates/app_orchestration/src/wake.rs#L11) (wake call limit at most 30 000 ms).

*Problem.* The cursor `(updated_at_secs, member_did)`, the empty rows kept 30 days and `reload` agree with each other. Four gaps remain:
1. **Read speed.** One drive reads at most 5 pages (500 members) for each authority. After a burst (for example 2 000 revocations), the exchange is 4 drives behind, and EM-11 ("within `status_cache_secs` plus 60 s") is false.
2. **The full read.** `authority_state` has one cursor. A full read of an authority with 10 000 members takes 20 drives. The doc does not say whether the change reads stop during it. If they stop, a revocation waits up to 20 minutes more.
3. **The drive's time.** The doc does not say that the feed reads go in one `call-all` per round. With up to 8 authorities and 5 pages each, single calls of up to 2 s each take up to 80 s, much more than the 30 s wake limit. The same drive also runs match jobs, the notification queue, forwarded wants and `inbox.set-allowed`, with no share of the time for each.
4. **Clock.** The 60 s step back covers a small step back of the authority's clock. A bigger step back loses changes until the next full read (up to 24 h). The doc does not say so.

*Failure case.* An authority revokes 2 000 members after a fraud. The remote exchange lists most of them for several more minutes than EM-11 promises, and the test of EM-11 fails when it uses more than 500 members.

*Fix.* (1) Keep two cursors in `authority_state`: one for the change reads and one for the full read, so change reads continue during a full read. (2) Read one page from every due authority in one `call-all` per round. (3) Give the drive a time budget (for example stop new work after 20 s) and an order: feed reads first, then withdrawals, then match jobs, then notifications. (4) Write EM-11 as "… when at most 500 members changed since the last read", and say in the doc that a clock step back of more than 60 s is fixed by the next full read.

*Status:* Fixed (f8b965ac).

#### P11 — major — The EM-3 source scan fails on `main` today and is easy to get around

*Where:* EM-3, "Security notes" (change doc:575); [testing.rs:511](../../../../crates/roym_core/src/testing.rs#L511); [capabilities_proxy.rs:50](../../../../crates/sandbox_wasm/src/host_capabilities/capabilities_proxy.rs#L50).

*Problem.* EM-3 says the test fails when `CallTarget::Service` appears in any Roym crate other than `roym_exchange`, `roym_obligation` and `roym_federated_query`.
- `roym_core/src/testing.rs:511` already has the text. As written, the test fails at once.
- The scan sees only the crate's own source. `roym_membership` could depend on `roym_federated_query` (or on a `roym_core` helper that builds the target) and call out with no `CallTarget::Service` in its own files.
- The scan misses `use CallTarget::*;` followed by `Service(…)`.
The host does not enforce the rule (fact 11), so this test is the only guard for "an authority calls nobody".

*Failure case.* A later change adds a helper in `roym_core` that builds `CallTarget::Service`, and `membership` calls it. The scan passes. `membership.status` (an `Open` method) can now make the node call out for an anonymous caller.

*Fix.* Make EM-3 three checks: (1) the scan covers non-test `src/` code, with `roym_core::testing` and `tests` modules left out, and matches both `CallTarget::Service` and a bare `Service(` in a file that imports `CallTarget`; (2) a check on `cargo metadata` that only `syneroym-roym-exchange` depends on `syneroym-roym-federated-query`; (3) in the `membership` and `inbox` unit tests, the `roym_core` test proxy asserts that it saw no call at all. Add a backlog row for the real fix: a manifest flag that lets the host refuse `CallTarget::Service` from a service that does not have it.

*Status:* Fixed (f8b965ac).

#### P12 — minor — Question 17 is not applied in several places, and question 1 not in the overview

*Where:* change doc:100 (Scope, "Not in scope: Forwarding more than one hop") and :807 (Close-out, "one-hop friends"); overview (VX doc) :125, :135, :681, :738, :808, :229.

*Problem.* The change doc and the overview still say "one hop only" in places, though question 17 allows 2. The overview's architecture row for the Search client (:229) still says "the client half of `directory` keeps only the lists and calls the library", though question 1 put the client half in `exchange` with the shared search code. The overview's Scope (:135) and Rejected options (:681) now say the opposite of its own Federation section (:526).

*Failure case.* A slice planner reads the Scope of the change doc and builds no hop field, or reads the overview Rejected options and thinks 2 hops was rejected.

*Fix.* Change those lines to the decided rule (or to the result of P2, if the owner changes `MAX_HOPS`). In the overview, add "Decided … question 1" to the Search client row, as the sync commit did for the other rows.

*Status:* Fixed (f8b965ac).

#### P13 — minor — Decided answers are still written as open in the design text, and one count is wrong

*Where:* change doc :316 ("Question 4 decides how old…"), EM-14, "First values" (no 24 h row; "question 11" in place of 20 a day), EM-26 and :427 (question 6), :396 ("Question 16 asks whether…"), EM-20 ("three optional fields") against :33, :609 and the F3 task ("four" fields).

*Problem.* The answers are in the question list, but the design sections still point at the question as if it were open. "First values" has no row for the 24 h limit of question 4, and says "question 11" for the daily limit. EM-20 lists three new query fields (`include_unpriced`, `include_remote`, `in_return`); three other places say four.

*Failure case.* A planner reads "First values" to set constants and finds no value for two of them, or looks for a fourth query field that does not exist.

*Fix.* Write the decided value in each place: 24 h (and add a row `STATUS_STALE_SECS` 86 400), 20 a day, the close rule (P9), the unticked boxes of question 16. Make "four" into "three" (or name the fourth field).

*Status:* Fixed (f8b965ac).

#### P14 — minor — `inbox.notify` from an exchange on the same node has no caller DID

*Where:* "`inbox.notify`" checks 1 and 2 (change doc:477-478), "The caller check" (:492); fact 12.

*Problem.* When the exchange runs on the person's own node, its call to the person's own `inbox` arrives as `Caller::Internal` (fact 12), not as a verified DID. Check 1 (allow-list) and check 2 (daily slot per caller DID) have no DID to read. The doc covers this case for `membership.changes` (EM-7) and for the feed, but not for `inbox`. This is the common case of a SynOrg operator who also publishes to their own exchange.

*Failure case.* The operator's own want matches an offering at their own exchange. The `inbox` refuses with `not-my-exchange`, or the build fails because the check expects a DID.

*Fix.* Say that `Caller::Internal` is admitted, and its daily slot uses the key `internal`. Replace "A two-node test in F4 proves it" with the two existing router tests named in "What was checked" above, and add a one-node test for the internal case.

*Status:* Fixed (f8b965ac), with one change. The two router tests are now cited as the evidence. I kept a two-node F4 test of `inbox.notify`, beside the new one-node test, because the router tests do not exercise the `inbox` allow-list itself.

#### P15 — minor — The path fields of a search request need limits

*Where:* "The request" (change doc:356-360), EM-34.

*Problem.* `hops` is lowered to `max_hops`, but `budget_ms` and `visited` come from the caller with no limit. A caller can send `budget_ms: 600000`; the exchange would then ask `call-all` for a wait longer than its own 5 s call limit (the host answers `call-all busy: no wait time left`, or the guest is stopped). A caller can also send a `visited` list of thousands of entries.

*Failure case.* A verified caller sends `budget_ms: 600000`. The exchange's forwarded search fails, and its own results are lost.

*Fix.* Add to "The request": `budget_ms` is clamped to `BASE_MS + max_hops × HOP_MS`; `visited` holds at most `MAX_HOPS + 1` entries, each a `did:key` within the length limit, and a longer list is refused with `-32602`. Add these to the EM-34 test.

*Status:* Fixed (f8b965ac), with one change. `visited` is capped at a fixed 8 entries, not `MAX_HOPS + 1`. A cap tied to `MAX_HOPS` would make an older exchange refuse requests from a newer one after a later raise. Loops are bounded by `hops` anyway; `visited` only saves duplicate work.

#### P16 — minor — The list of places a new service name joins is not complete

*Where:* "Every list a new service name joins" (change doc:589).

*Problem.* `git grep` for the `directory` service name outside `crates/roym_directory` finds these places that the list does not name:
- each service's WIT package, `crates/roym_directory/wit/world.wit` (`syneroym-roym:directory/api@0.1.0`), and the interface constant in `services.rs`;
- the method type module `roym_core::method::directory` and `roym_core::directory` (split, not only renamed);
- `crates/substrate/tests/common/roym_flow.rs`;
- the Hub's `main.ts` and `navigation.test.ts` (the tab list);
- the golden shapes `crates/roym_web/tests/method_shapes/directory_*.json`;
- `xtask/oversized-test-files.txt` (the entry for `dual_build_parity/directory.rs`, 981 lines, must go or change when the file is split; ratchet rule);
- the substrate tests `roym_app_e2e.rs`, `roym_browse_e2e.rs`, `roym_directory_e2e.rs`, `roym_want_e2e.rs`;
- the e2e specs `tests/roym-hub.spec.ts`, `tests/roym-trust.spec.ts`, and the demo files `30-roym-client.sh` and `70-roym-shop.spec.ts` (the doc says "two demo scripts" without names);
- `roymctl`'s `browse.rs`, `find.rs` and `tests.rs`.

*Failure case.* F1a removes `directory`, and the WASM build or `mise run verify` fails in a place the plan did not list. The slice grows during building.

*Fix.* Replace the list with the full one, grouped by build step (manifest and WIT, Rust lists, tests, Hub, e2e and demo, xtask), and add a guard: F1a's EM-39 test also greps the repository for `services::DIRECTORY` and `roym:directory`.

*Status:* Fixed (f8b965ac).

#### P17 — minor — F1a needs the status cache that F1b builds

*Where:* "Tasks", F1a and F1b (change doc:788-789).

*Problem.* F1a includes EM-12 (same-node removal through the feed, woken by the event) and "the feed path is woken by the event". That needs the `status_cache` and `authority_state` collections and the feed read on the drive. F1b lists "the status cache, the feed reads on the drive". Also F1a builds `membership.changes` (EM-6), but the reader list (EM-7) is in F1b, so F1a does not say who may call the feed.

*Failure case.* F1a cannot meet EM-12 without building half of F1b, and the F1a plan has to guess the split.

*Fix.* Move into F1a: `status_cache`, `authority_state`, the feed read on the drive and the full read, with only the node's own authority; `membership.changes` admits only `Caller::Internal` in F1a. Keep in F1b: authorities on other nodes, the publish-time read, the unreachable rule, the reader list and `exchange.check-status`.

*Status:* Fixed (f8b965ac).

#### P18 — minor — The default publishing policy is not stated

*Where:* "Exchange settings and the publishing policy" (change doc:270-294), EM-9, EM-10.

*Problem.* The doc says the Hub adds the node's own authority in mode `members` when one SynOrg runs both roles. It does not say what an exchange gets when its settings are saved with no `policy` (for example from `roymctl roym exchange serve`, or a test). If the default is `open`, anyone can publish: a change of today's behaviour that removes a security check.

*Failure case.* An operator upgrades their scripts, runs `roymctl roym exchange serve` with the old flags, and the exchange accepts publications from strangers.

*Fix.* `policy` has no default: `exchange.set-settings` refuses settings without it (`-32602`). `roymctl roym exchange serve` on a node with authority settings fills `members` with the own authority, and otherwise needs an explicit `--open`. Add a test.

*Status:* Fixed (f8b965ac).

#### P19 — minor — Matching bounds cover only one direction, and the `first_page` of a want is not checked

*Where:* EM-29, "Matching at the exchange" (change doc:443-447), "Publishing to an exchange" (:326).

*Problem.* EM-29 bounds an offering job (500 standing wants, 50 notifications). A want job ("notifies the offerers who opted in") has no bound on how many offerings it reads or notifies. The number of jobs one drive takes is not bounded either (see also P10). The publish answer for a want carries `first_page` (up to 20 offerings), but the doc does not say that the wanter's node verifies them and labels them as `exchange.find` does.

*Failure case.* A want in a broad category at a large exchange reads thousands of offerings in one drive and passes the drive's time limit. Or a hostile exchange puts a forged offering in `first_page`, and the Hub shows it as verified.

*Fix.* Bound a want job like an offering job (at most 500 offerings read, at most 50 notifications), and take jobs until the drive's time budget ends. Say that `exchange.publish-to-source` passes `first_page` through the same check and labels as `find`, within the P1 bound.

*Status:* Fixed (f8b965ac).

#### P20 — minor — `home_exchange` and `found_at` are not defined for a result with several sources

*Where:* EM-28, "The home exchange" (change doc:435-436), "The merge" (:369: "with every source listed").

*Problem.* The merge shows one intent version once, "with every source listed". The bidder's node writes "the `source` of the search result" into `home_exchange`, and the enquiry's `found_at` names "the source exchange of the result". With several sources, the doc does not say which one.

*Failure case.* A want is published to exchanges X and Y. The bid names X on one node and Y on another for the same kind of result, and M08G pairs opinions at a different exchange than the parties expect.

*Fix.* Say: the first source in merge order (the person's own exchange before a friend), and the Hub shows that name on the bid form. For `found_at`, the quote author's check against `published_to` stays as written.

*Status:* Fixed (f8b965ac).

#### P21 — minor — Moving intent-scope decisions from the authority to the exchange changes two existing screens

*Where:* EM-15, "The exchange's own moderation", "The Hub and `roymctl`"; [synorg_members.ts:202](../../../../crates/roym_web/ui/src/screens/synorg_members.ts#L202); [directory.rs:407](../../../../apps/roymctl/src/commands/roym/directory.rs#L407).

*Problem.* Today the Hub's member panel and `roymctl roym directory` suspend with scope `intent` through the authority's `member.suspend`. After this change `member.suspend` refuses that scope with `scope-not-supported`. The doc lists `exchange.hide` and `roym exchange … hide`, but it does not say that the "listing" field of the member panel goes, or that the old `roymctl` flag goes. The behaviour change is not in "Differences".

*Failure case.* F1a keeps the member panel as it is, and an operator who fills in the listing field gets `scope-not-supported`.

*Fix.* Add one row to "Differences" (an authority can no longer hide one intent; the operator uses the exchange's Hide), and name the two places in "The Hub and `roymctl`".

*Status:* Fixed (f8b965ac).

#### P22 — minor — Small sync gaps in task.md, the overview and the intent-matching doc

*Where:* [task.md](task.md) "Change docs" and "Demo"; overview :698 and :699; intent-matching IM-3.

*Problem.*
- task.md "Change docs" does not list `roym-intents` and `roym-agreements`, though M08F changes `IN-6`, the intent record (`inbox_address`), the enquiry (`found_at`) and `home_exchange`. Its range "`VX-3` to `VX-5`" differs from the change doc's `VX-3` to `VX-6`, `VX-52` and `VX-56`.
- task.md "Demo" names one story; the change doc names two (90 and 91).
- The overview has "question s 5 and 6" and "question s 8 and 17", and the first-values line at :699 has an opening parenthesis that is not closed.
- IM-3 still says an offering must not be "expired before W's time window starts", though question 13 dropped the offering side of the time rule.

*Failure case.* A planner who reads only task.md misses two change docs that need deviation entries at close-out.

*Fix.* Add the two docs and the full VX list to task.md, name both demo stories, fix the two typos and the parenthesis, and change IM-3's time clause to "O is active and not withdrawn".

*Status:* Fixed (f8b965ac).
