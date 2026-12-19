# M08F slice F1b — Membership status across SynOrgs: implementation plan

*Reader: the developer (or AI) who carries out slice F1b, the tool that reviews
this plan, and the project owner, who answers the questions in section 2.1. You
do not have the planning conversation. This plan is meant to stand alone.*

**Status: plan written 2026-12-17 by Claude Opus 5.5 (Claude Code). Plan review round 1 (P1 to P19) folded in 2026-12-17. The owner answered Q1 to Q4 on 2026-12-17, each as recommended (D-EM-9 to D-EM-12 in the EM doc); no new owner answers.**

**Base.** Every link was checked on `feat/m08f-f1b-membership-status` at
`98b751c1`, which is `main` after the merge of F1a part 3
([PR #451](https://github.com/syneroym/syneroym/pull/451)). Code links are
relative to this folder. "EM doc:N" means line N of
[the exchange and membership change doc](../../changes/roym-exchange-membership/change.md),
and "VX doc:N" line N of
[the value exchange change doc](../../changes/roym-value-exchange/change.md),
both on this base.

**Dependencies.** [task.md](task.md), "Slices": F1b needs F1a. The F1a row of
[status.md](status.md) says "Merged" (PR #439, #440 and #451). The F1a slice
close-out (docs only) is still being finished on `main`; this plan does not
depend on it.

**Change docs.** The prompt names two: roym-exchange-membership (the EM doc)
and roym-value-exchange (the VX doc). task.md lists three more for M08F as a
whole (roym-intent-matching, roym-intents, roym-agreements). The F1b row of
task.md and the EM doc's Tasks list (EM doc:846) give F1b no IM, IN or AG row,
and F1b changes no intent record, no quote and no matching rule. So F1b reads
and writes nothing in those three docs. Every criterion, decision and
deviation in this plan belongs to the EM doc, except the Test cells of VX-30
and VX-31, which belong to the VX doc.

**Size and PR.** About 50 files change (section 7.4). That fits one PR, which
is what the owner prefers. The plan keeps the build in two stages (section 6)
so that each stage can be built in its own session on the same branch. Tell
the implementer if you want a PR per stage.

**Extra points.** The prompt's field for extra points of this slice was
"none".

## 0. Read first, and the rules

- `AGENTS.md`, all of it. The rules this slice touches most:
  - Function length (100 lines) and match arms (about 10 lines). The drive
    and admission grow; section 5 puts each new piece in its own function.
  - File size (800 lines). Section 7.4 lists the files near the limit:
    `exchange_status.rs` (750), roymctl's `roym/tests.rs` (778),
    `common/roym.rs` (778), `contract.rs` (755).
  - Module layout: `<name>.rs` beside `<name>/`, never `mod.rs`.
  - Imports: types by `use`, functions through their parent module. Grep
    your added lines for `::` chains before each commit (the most common
    review finding in M08E and F1a).
  - Comments explain why, never which plan, slice or review finding. Run
    `python3 .github/scripts/check-planning-refs.py` before each push.
  - Reuse the test harness: `TestHost`
    ([testing.rs](../../../../crates/roym_core/src/testing.rs)), the parity
    harness, `SubstrateTestContext` and `common/roym_exchange.rs`.
  - Mandatory ratchet update (duplication percent, oversized list).
  - "Writing for readers" and the section "How this is shown to an end user".
- [session-strategy.md](../../session-strategy.md).
- [task.md](task.md): the F1b row.
- The EM doc. The parts F1b builds:
  - Criteria EM-7, EM-9 to EM-11, EM-13, EM-14 (EM doc:124-132).
  - Exchange settings and the publishing policy (:277-306), the status cache
    (:308-330; the stale rule at :326), security notes (:604-614), the wire
    table (:536-548), storage (:591-602), first values (:552-589).
  - Questions 3 and 4 and their decisions (:704-720).
  - Decisions D-EM-1, D-EM-2, D-EM-5, D-EM-6 and D-EM-8 (:860-870), and the
    F1a Deviations "Part 2 split and F1a edges" (:880), "Publish-time read"
    (:881), "Status cache and drive" (:882) and plan deviation 7 (:891).
  - The Tasks list for F1b (:846).
- The VX doc: VX-30 to VX-32 (VX doc:189-191) and "Membership and exchange"
  (VX doc:507-520).
- [slice-f1a-implementation-plan.md](slice-f1a-implementation-plan.md): D-F1a-6
  (the status cache, the cursor rule, the time bound) and D-F1a-7 (the parity
  harness drives the drive). This plan copies its layout.
- [slice-f1a-review.md](slice-f1a-review.md): P1 to P4 (time bound, cursor,
  metered publish-time read, pair-check cap), R16 (stale rule), R17 (full
  scans on read), R19 (crash between cache write and rewrite), R21 (state
  saved too late), R23 (open mode makes calls), R30 (publish-time read marks
  a row synced), R32 (copied error handling). Section 7.3 lists what F1b takes
  from them. The round 2 note at [review:748](slice-f1a-review.md#L748) asks
  the owner to confirm the stale rule when F1b is planned: that is Q1.
- [slice-f0-review.md](slice-f0-review.md): P10 (feed reads can fall behind
  EM-11) and P17 (what F1a takes from F1b).

### Terms used in this plan

- **SynOrg:** an organisation that runs on a Roym node. Its owner runs it
  ([TERMINOLOGY.md](../../../TERMINOLOGY.md)).
- **Membership authority** (short: **authority**): the SynOrg role that
  vouches for members. Built as the `membership` service.
- **Exchange:** the SynOrg role that holds published offerings and answers
  searches. Built as the `exchange` service.
- **Own authority:** the authority on the same node as the exchange. Its
  issuer DID is the node owner's DID. The exchange reads it with a **sibling
  call** (`CallTarget::Dependency("membership")`, which arrives as
  `Caller::Internal`, D-EM-1).
- **Remote authority:** an authority on another node. The exchange reads it
  with `CallTarget::Service(<address>)`, which arrives there as
  `Caller::Verified(<the exchange's routing id>)`.
- **Routing id** (also **address**): the DID another node uses to call one
  service. It is the service's member master DID
  ([admit.rs:97](../../../../crates/roym_core/src/admit.rs#L97)).
- **Membership status:** an authority's signed records about one member
  (`MembershipEvidence`).
- **Status cache:** the exchange's copy of each member's membership status
  from each authority in its policy (`status_cache` collection), with one
  `authority_state` row per authority.
- **Changes feed:** `membership.changes`. It lists the members whose status
  changed after a given time.
- **Reader list:** the authority's list of exchange addresses that may read
  its changes feed (EM doc question 3).
- **Stale authority:** an authority whose feed the exchange could not read for
  more than 24 hours (EM-14). Q1 fixes the exact rule.
- **Drive:** `exchange.drive`, the call the node's wake worker makes every
  60 s and on a `membership.status` event
  ([ADR-0031](../../../decisions/0031-node-local-wake.md)).
- **Batch:** one `call_all` host call with several calls in it, or one plain
  `call` when there is only one (D-F1b-2).

## 1. What F1b does, in one paragraph

After F1a, an exchange accepts members of its own node's authority only. F1b
lets it accept members of authorities on other nodes. The exchange operator
adds another SynOrg's authority to the publishing policy by its address and
issuer DID; the exchange checks the pair once with the authority's
`membership.info`. The authority operator puts the exchange's address on a
**reader list**, and only then may that exchange read the authority's changes
feed. The exchange's drive reads every listed authority: its own one on every
drive, as today, and each remote one when its cached data is older than
`status_cache_secs`. It reads them in one batched call, so a revocation at a
remote authority removes the member's offerings within `status_cache_secs` plus
60 s. A publish by someone the cache does not know yet reads the missing rows
from the listed authorities with plain calls in policy order before it decides,
so a verified stranger never holds one of the node's four `call-all` slots. An
authority that has not answered for longer than the stale limit (24 hours, or
twice `status_cache_secs` when that is longer) becomes **stale**: its members
stop being listed by it, and `exchange.info` says so.

## How this is shown to an end user

- Meera runs a cooks' guild on her node. On the SynOrg screen, in the
  **Membership** part, she adds Bob's exchange to her **Readers** list, by the
  address Bob gave her.
- Bob runs an exchange on his node. In the **Exchange** part he adds Meera's
  guild as an authority. The Hub shows the guild's name and DID, as the guild
  reports them, and Bob confirms. Bob also sees, for each authority, when his
  exchange last read it.
- Meera gives Asha a cooking credential. Asha publishes her cooking class to
  Bob's exchange. Bob's exchange admits it, because Meera's guild vouches for
  her, though Bob's own guild does not.
- Carol searches Bob's exchange. She finds Asha's class, marked as a valid
  member of Meera's guild when Carol trusts that guild.
- Meera revokes Asha's credential. Within about 15 minutes (the time Bob chose)
  plus one minute, Asha's class leaves Bob's exchange.
- If Meera's guild cannot be reached for a day, Bob's exchange stops listing
  members only Meera's guild vouches for, and Bob's screen says that the guild
  has not answered since a given time.

How a developer can see it work:

- `cargo nextest run -p syneroym-roym-web --test dual_build_parity exchange_status_remote`:
  a second exchange reads the first node's authority over the wire, admits its
  member, and removes the member after a revocation and one drive.
- `cargo nextest run -p syneroym-substrate --test roym_membership_remote_e2e`:
  two real nodes; the authority on one, the exchange on the other; the
  exchange is refused (`not-a-reader`) until it is on the reader list.
- `mise run demo` runs story 92 (Q4), where Alice's guild vouches for an
  offering on Bob's exchange.

## 2. Points for the owner

### 2.1 Questions

The owner answered all four on 2026-12-17, each as recommended: Q1 (a), Q2 (a),
Q3 (a), Q4 (a). They are D-EM-9 to D-EM-12 in the EM doc's `## Decisions`.
The rest of this plan builds those answers.

**Q1. When does an authority count as stale (EM-14), and what does a stale
authority stop?**

EM-14 says "a status row that could not be read again for longer than 24
hours stops listing the member's intents" (EM doc:132). The design text says
instead that a row counts as stale when the **authority's** `last_ok_secs` is
older than 24 hours, not the row's own `read_at_secs` (EM doc:326). The F1a
review changed the design text to this (R16) and asked you to confirm it
([review:748](slice-f1a-review.md#L748)). The reason: the change feed returns
only members whose status changed, so a stable member's row is read again
only by the daily full read, and a per-row rule unlists every stable member
for part of each day.

- (a) Per authority. An authority is stale when it has an `authority_state`
  row and its feed has not answered for more than 24 hours
  (`STATUS_STALE_SECS`). The 24 hours count from `last_ok_secs`, or, when the
  feed never answered, from the time the exchange first tried
  (`first_seen_secs`). A stale authority gives no listed window, no
  `memberships` pair in a search answer, and no admission: a publish gets the
  verdict `Unknown { reason: "authority-stale" }` for it, with no
  publish-time read. When it answers again, it counts again. Other
  authorities in the same policy are not affected.
- (b) Per row, as EM-14 is written: a row counts while its own `read_at_secs`
  is less than 24 hours old.
- (c) Per row, the later of the two: a row counts while the authority's
  `last_ok_secs` or the row's `read_at_secs` is less than 24 hours old.

Recommendation: (a). (b) unlists stable members once a day (R16 proved it).
(c) lets a publish-time read keep a member listed for a day on an authority
whose feed is refused; the stored listed windows would then depend on each
row, and every feed read would need to rewrite them. With (a), what is
admitted is what is listed, the windows change only when an authority goes
stale or comes back (D-F1b-5), and the operator sees why. The stale limit is
`max(STATUS_STALE_SECS, 2 × status_cache_secs)`, so a cache time near 24
hours does not make an authority stale just before each read (D-F1b-5). EM-14's
text changes to match; that is a Deviation.

**Q2. How does an operator add another SynOrg's authority?**

The EM doc names a method `exchange.add-authority { address, issuer_did? }`
that calls `membership.info` and pins its issuer (EM doc:296). F1a has no such
method: the Hub and `roymctl` send the whole policy to `exchange.set-settings`,
which in F1a accepts only the own authority
([synorg.rs:111-148](../../../../crates/roym_exchange/src/app/synorg.rs#L111)).

- (a) Keep one write path. `exchange.set-settings` takes authorities of other
  nodes. For each remote authority that is new or changed since the stored
  settings, it calls `membership.info` at the address, in one batch, and
  refuses the whole save with `-32602` and `data.code = "issuer-mismatch"`
  when an answer names another issuer, or `"authority-unreachable"` when
  there is no answer. The Hub shows the name first with the existing local
  `trust.probe` ([trust.rs:63](../../../../crates/roym_exchange/src/app/trust.rs#L63)).
- (b) New local methods `exchange.add-authority { address, issuer_did }` and
  `exchange.remove-authority { issuer_did }`, as the EM doc says;
  `set-settings` refuses a policy change.

Recommendation: (a). The policy is one value, and `set-settings` already
starts the window rewrite when the policy changes
([synorg.rs:142](../../../../crates/roym_exchange/src/app/synorg.rs#L142)).
Two more methods would need their own rewrite start and their own tests, and
the Hub would send the policy two ways. The check binds the address to the
DID the operator confirmed, as D-EM-8 does for `trust.add`. The method name
is a Deviation.

**Q3. How do the tests prove EM-11 (removal within `status_cache_secs` plus
60 s)?**

`status_cache_secs` is at least 60
([method/exchange.rs:69](../../../../crates/roym_core/src/method/exchange.rs#L69)),
and a remote authority is read only when its data is that old. So a test with
real time waits up to about 150 s.

- (a) A parity test ages the authority's state by a direct store write and
  calls the drive by hand (as F1a's D-F1a-7 does), with 500 changed members.
  A substrate test on two real nodes uses `status_cache_secs: 60` and the real
  wake, and polls for at most 150 s for the revocation to show.
- (b) As (a), but add a local owner method `exchange.refresh-authority
  { issuer_did }` that marks one authority due now. The substrate test calls
  it and polls for 5 s. The Hub gets a "Read now" button.
- (c) Parity only.

Recommendation: (a). It tests EM-11 as written, with the real wake, and adds
no method that exists only for a test. One substrate test of about two and a
half minutes runs in parallel with the others in nextest's pool. If the
owner wants a "Read now" button for operators anyway, (b) is cheap, and the
substrate test then gets faster.

**Q4. Which demo story shows F1b?**

F1b adds something a viewer can see: an exchange that admits members of
another node's guild (AGENTS.md, "Mandatory Demo Close-out"). task.md names
only stories 90 and 91.

- (a) A new story 92, `92-roym-cross-synorg.spec.ts`: Alice sets up a guild
  (Membership only) and adds Bob's exchange as a reader; Bob adds Alice's
  guild to his exchange's policy; Alice gives herself a cooking credential
  and publishes a cooking class to Bob's exchange; Bob trusts Alice's guild
  and finds the class marked valid. No revocation (it would need a 2-minute
  wait).
- (b) Extend story 90 with the same steps.

Recommendation: (a). Story 90 shows one SynOrg and stays short. The demo
nodes keep their state between stories, and Alice already holds Bob's
`language-lessons` credential from story 90, so story 92 uses another
category (`cooking`) that only Alice's guild covers: Bob's own authority then
gives `out-of-scope`, and the class is admitted by Alice's guild alone, which
is the point of the story (D-F1b-10).

### 2.2 Points found while reading

These need no owner answer. Each one changes what the implementer does.

1. **`TestHost::call_all` panics**
   ([testing.rs:571-576](../../../../crates/roym_core/src/testing.rs#L571)).
   Every exchange unit test that reaches a batched read would panic. S1 makes
   it run each call through `call` in order and return the results, records
   each host call with its kind (`Single` or `Batch(n)`), and adds
   `fail_call_all(ProxyError)` so a test can make the next whole batch fail.
   The EM-3 check `assert_no_outbound`
   ([roym_membership/src/app/tests.rs:10](../../../../crates/roym_membership/src/app/tests.rs#L10))
   still works, because `call` records `last_call`.
2. **`call_all` runs at most 8 calls at once, and 16 in all**
   ([sandbox.rs:97-119](../../../../crates/core/src/config/sandbox.rs#L97)).
   A round that reads a change page and a full page from each of 8
   authorities has 16 calls. That is two waves of up to 2 s each, past the
   drive's 3 s budget and near the guest's 5 s limit. So one batch holds at
   most `MAX_FEED_CALLS_PER_ROUND` = 8 calls (D-F1b-3), and a parity test
   asserts that this is at most the default concurrency, as the find test
   does for `MAX_SOURCES`
   ([exchange_publish.rs:250-254](../../../../crates/roym_web/tests/dual_build_parity/exchange_publish.rs#L250)).
3. **A node may have only 4 guests waiting in `call_all`**
   (`call_all_max_waiting_guests`,
   [sandbox.rs:117](../../../../crates/core/src/config/sandbox.rs#L117); EM
   doc fact 20). A batch of one call uses plain `call`, which takes no such
   slot (D-F1b-2). Most exchanges list one or two authorities.
4. **A slow remote authority would delay the own authority.** `call_all`
   returns when all its calls are done or time out
   ([capabilities_call_all.rs:152](../../../../crates/sandbox_wasm/src/host_capabilities/capabilities_call_all.rs#L152)).
   If the own authority's page were in the same batch as a remote one that
   times out, the event-woken drive would wait 2 s for nothing, and EM-12's
   5 s would be at risk. So each round reads the own authority first, by
   itself, then the remote ones in one batch (D-F1b-3).
5. **The feed functions hold the call target inside them.** `read_one_full_page`,
   `read_one_change_page` and `read_feed_round` each call
   `own_membership_target()`
   ([feed.rs:97](../../../../crates/roym_exchange/src/app/status_cache/feed.rs#L97),
   [:192](../../../../crates/roym_exchange/src/app/status_cache/feed.rs#L192),
   [:265](../../../../crates/roym_exchange/src/app/status_cache/feed.rs#L265)),
   and so does the publish-time read
   ([status_cache.rs:296](../../../../crates/roym_exchange/src/app/status_cache.rs#L296)).
   D-EM-1 said F1b passes the target in. To batch, each function splits into
   a "request" part and an "apply the answer" part (D-F1b-3). The D-EM-6
   cursor rules stay exactly as they are; only the call moves out.
6. **`exchange.info` has no address**
   ([method/exchange.rs:46](../../../../crates/roym_core/src/method/exchange.rs#L46)).
   An authority operator needs the exchange's address for the reader list,
   and the Hub has no place that shows it. `membership.info` already answers
   its own `address` (EM doc:889). `exchange.info` gains `address` the same
   way (`admit::service_id`), and the Hub's Exchange part shows it.
7. **The feed answer names its issuer, and nobody checks it.**
   `MembershipChangesOutput.issuer_did`
   ([method/membership.rs:105](../../../../crates/roym_core/src/method/membership.rs#L105))
   and `StatusOutput.issuer_did` (:70) are read and ignored. With a remote
   authority, an address can later serve another SynOrg. The evidence is
   judged with the pinned issuer anyway, so a wrong answer gives no valid
   verdict, but it would still overwrite good cache rows with evidence that
   judges as invalid. F1b checks the issuer of every answer first and stores
   nothing on a mismatch (`last_error = "issuer-mismatch"`). `MembershipChangesOutput.issuer_did`
   is a required `String`: an answer with that field missing fails to parse and
   is `bad-answer`. `StatusOutput.issuer_did` and `MembershipInfoOutput.issuer_did`
   are optional: an answer with no issuer (`None`) counts as a mismatch.
8. **`last_error` holds a raw message and nobody shows it.** The feed writes
   the proxy or JSON-RPC message
   ([feed.rs:63-72](../../../../crates/roym_exchange/src/app/status_cache/feed.rs#L63)),
   and no Hub screen or `roymctl` command reads it. A message from another
   node is not a stable word to show, and may name internals. F1b stores one
   code word (D-F1b-6) and shows it to the owner only.
9. **The policy may name one issuer twice.** `PublishingPolicy::validate`
   ([method/exchange.rs:103-138](../../../../crates/roym_core/src/method/exchange.rs#L103))
   checks the count and each entry, not duplicates. The cache and the state
   are keyed by issuer, so two entries with one issuer and two addresses
   would read two feeds into one state row. F1b refuses a duplicate issuer.
10. **`membership.changes` refuses every caller but `Internal`.** The check is
    `admit::require_internal_method`, before the params are parsed
    ([roym_membership/src/app.rs:101](../../../../crates/roym_membership/src/app.rs#L101)).
    F1b replaces it with a reader check at the same place, so a refused
    caller still learns nothing from the params' errors (D-F1b-7).
11. **The parity harness has one authority, and it shares it with
    `exchange2`.** The second exchange (`exchange2`, its own owner) shares
    the primary `membership` sibling
    ([native_wiring.rs:143](../../../../crates/roym_web/tests/dual_build_parity/native_wiring.rs#L143)),
    and `ensure_dir2_synorg` names the primary authority in its policy
    ([fixtures_exchange.rs:120-141](../../../../crates/roym_web/tests/dual_build_parity/fixtures_exchange.rs#L120)).
    In F1a that worked only through publish-time reads, because the drive
    reads only the authority whose issuer is the exchange's owner
    ([status_cache.rs:424](../../../../crates/roym_exchange/src/app/status_cache.rs#L424)).
    After F1b the primary authority is remote for `exchange2`, and its call
    would go through the proxies' last branch with the caller of the request
    ([test_proxies.rs:121](../../../../crates/roym_web/tests/dual_build_parity/test_proxies.rs#L121),
    [:192](../../../../crates/roym_web/tests/dual_build_parity/test_proxies.rs#L192)),
    which skips the reader check. T15, T18 and T20 also need an own authority
    for `exchange2` and several authorities. S4 adds only changes that alter
    no existing scenario: the wire route `did:key:hForeignAuthority` to the
    primary `membership` with a verified caller equal to `exchange2`'s
    routing id, and the new `membership2` row (present but not yet used), plus
    the moved seed helpers and `fixtures_status.rs` helpers. S6 moves the
    rewiring, after S5 has taught `set-settings` remote authorities and with
    the remote publish-time read: it gives `exchange2` app instance `roym2`
    with logical `membership` mapped to `membership2`, sets up `membership2`
    as exchange2's own authority, makes `ensure_dir2_synorg` name both its own
    authority and the primary one through `hForeignAuthority`, and adds
    `exchange2` to the primary authority's readers. S5's new tests use the
    seeded rows from `fixtures_status.rs` and do not need `membership2`. The
    whole parity suite passes at the end of S4 and at the end of S6.
12. **The drive's `again` flag re-wakes it within one second**
    ([wake.rs:268](../../../../crates/substrate/src/runtime/wake.rs#L268),
    tick at [:98](../../../../crates/substrate/src/runtime/wake.rs#L98)). So
    500 changed members over 5 pages are read over a few drives, well inside
    EM-11's 60 s. But a drive whose calls failed must not set `again`, or a
    dead authority is called every second. A failed authority's error is
    recorded with `fail_page` (a code word) and does not stop the drive or the
    rotation; `again` is set only for work that remains whose call in this
    drive succeeded (D-F1b-3, D-F1b-6).
13. **A full read deletes only rows it did not return**
    ([feed.rs:135-152](../../../../crates/roym_exchange/src/app/status_cache/feed.rs#L135)),
    and nothing deletes the rows of an authority that left the policy. They
    are not read (every rule walks `policy.authorities`), but they stay. F1b's
    drive deletes the rows and the state of each issuer that is no longer in
    the policy (D-F1b-8).
14. **The status cache row has no `authority_address`** (EM doc:891, F1a
    deviation 7, which said F1b adds it). F1b does not add it: the address
    lives once in `authority_state.address` and in the policy, and a row
    never needs it. This closes deviation 7 as "not needed".
15. **The search guard reads one cache row per authority per hit, on up to
    200 offerings.** `listed()`
    ([status_cache.rs:170-199](../../../../crates/roym_exchange/src/app/status_cache.rs#L170))
    loops over the policy's authorities for each hit, and `read_listed`
    ([browse_ops.rs:140-175](../../../../crates/roym_exchange/src/app/browse_ops.rs#L140))
    calls it for up to `EXCHANGE_READ_LIMIT` = 200 candidate offerings before
    the page is cut to 50. With 8 authorities that is up to 1 600 cache reads
    per page, plus the state reads of the stale rule. F1b loads the 8 states
    once per call (D-F1b-5), stores `listed_by` on each index row so the
    search guard checks the authority row that gave its window first, and
    keeps a per-call map of loaded rows (D-F1b-14). T18 measures one search
    page with 200 offerings and 8 authorities on the WASM build (section 7.4
    gives the stop value).
16. **Answers from a remote authority are stored with no bound.** `call_membership`
    ([status_cache.rs:250-279](../../../../crates/roym_exchange/src/app/status_cache.rs#L250))
    parses the whole raw answer with no `check_answer_cap`. It does not check
    the page size against the `limit` sent, the evidence caps, that `next`
    moves forward, or that `updated_at_secs` is not far in the future. A
    compromised or faulty authority can make a pass never end or make the
    guest parse and store a huge page. F1b adds `check_feed_page` and fixed
    bounds in `roym_core::exchange` (D-F1b-12), and checks the
    `membership.status` answer of the publish-time read the same way.
17. **A publish-time `call_all` would hold one of the node's four slots.**
    `exchange.publish` is open to any verified caller. With two listed
    authorities that need a read, a batch holds one of the 4 `call-all`
    waiting slots of the whole node until its slowest call ends. Per-caller
    rate limits are not enough because anyone can make many keys (EM doc:607,
    F0 review P6). F1b uses plain calls for the publish-time read, in policy
    order, and asks one remote authority after another, so publish-time reads
    take no `call-all` slot (D-F1b-13, B7).

### 2.3 Deviations the implementer writes

Write each one under `## Deviations` of the EM doc as it is built, naming the
code. The owner's answers are already D-EM-9 to D-EM-12 under `## Decisions`.

1. Q1: the stale rule is per authority (EM-14's text says per row), with
   `first_seen_secs` set when the state row is created by the first try
   (whatever its result), and a stale authority admits nothing. The stale
   limit is `max(STATUS_STALE_SECS, 2 × status_cache_secs)`, so a
   `status_cache_secs` near 24 hours does not make an authority stale just
   before each read.
2. Q2: no `exchange.add-authority`; `exchange.set-settings` takes remote
   authorities and checks new ones with `membership.info` (EM doc:296).
3. `exchange.info` answers `address` and `authorities` (point 2.2-6; the EM
   doc's info lists "authorities with `last_ok_secs`" only).
4. New local method `exchange.authority-states` for the owner, with
   `last_error` as a code word (point 2.2-8).
5. The status cache row gets no `authority_address` (point 2.2-14).
6. A feed or status answer whose `issuer_did` is not the pinned one (or,
   where that field is optional, is absent) is refused and stored nowhere; a
   `membership.changes` answer missing the required field is `bad-answer`
   (point 2.2-7).
7. One batch holds at most 8 calls, and the own authority is read first in
   its own call (points 2.2-2 and 2.2-4). Remote work is given out round
   robin (D-F1b-3), and a whole-batch busy answer falls back to plain calls.
8. The reader list holds at most 32 exchanges (D-F1b-7); the EM doc gives no
   number.
9. `membership`'s backup gains a `readers` section; its schema version goes
   from 1 to 2.
10. Own or remote is decided by the issuer DID, and "own" means the authority
    runs on the same node (D-F1b-1). An authority of the same owner identity
    on another node is refused with `not-own-authority`; a backlog row records
    the limit.
11. The publish-time read uses plain calls in policy order, not one `call_all`
    (point 2.2-17; EM-13's text says "one batched call"). It stops at the
    first `Valid` verdict, skips an authority whose `last_error` is set (giving
    it the verdict `Unknown { reason: "authority-unreadable" }` when its row
    needs a read), starts no call with less than 2 s left of a 4 s
    publish-time budget, and never writes `authority_state` (D-F1b-13).
12. Feed and status answers are bounded by `check_feed_page` and code words
    (`answer-too-large`, `bad-answer`, `too-many-rows`, `too-many-pages`)
    (point 2.2-16, D-F1b-12).
13. A feed page's `limit` adapts down on timeout and back up on success
    (D-F1b-16); `authority_state` gains `page_limit`.
14. Index rows carry `listed_by`, the authority whose row the search guard
    checks first (D-F1b-14).
15. `exchange.import` runs its one bounded drive with remote authorities and
    does not probe the restored policy's authorities (B16).

## 3. What F1b meets

### 3.1 Criteria, per change doc

**Exchange and membership doc** (EM doc:846).

| Id | What F1b builds | Step | Tests (section 7.1) |
| --- | --- | --- | --- |
| EM-7 | the reader list: `membership.changes` answers `Caller::Internal` and a verified caller on the list; any other caller gets `-32013` before its params are read | S2 | T5, T6, T7, T25 |
| EM-9 (rest) | mode `members` with authorities on other nodes; a member of any listed authority is admitted; the refusal lists every authority's verdict | S5, S6 | T10, T11, T19, T20 |
| EM-10 (rest) | mode `open` with remote authorities: results carry their cached pairs | S5 | T21 |
| EM-11 | removal at a remote authority within `status_cache_secs` + 60 s, with up to 500 changed members; full reads do not stop change reads | S5 | T13, T22, T25 |
| EM-13 (rest) | the publish-time read covers remote authorities with plain calls in policy order, and is skipped when a fresh valid row exists; search never calls an authority | S6 | T11, T12, T23 |
| EM-14 | the stale rule (Q1); `exchange.info` names each authority with `last_ok_secs` and `stale` | S5, S6 | T14, T15, T24 |

EM-9's text also names "a pinned issuer DID" per authority. F1b binds it with
the Q2 check (T9).

**Value exchange doc:**

| Id | What F1b adds | Tests |
| --- | --- | --- |
| VX-30 | the cross-node half: an exchange that runs no authority accepts the members of an authority on another node | T20, T25 |
| VX-31 | closed: an exchange accepts credentials from another SynOrg's authority; a revocation there removes the member's offerings within the stated cache time; the client's own check (EM-17, F1a) shows it at the next look | T13, T22, T25 |
| VX-32 | no change (met in F1a); story 92 shows it with a remote authority | T27 |

### 3.2 Schema versions

`membership` `SCHEMA_VERSION` goes from 1 to 2
([roym_membership/src/app.rs:21](../../../../crates/roym_membership/src/app.rs#L21)),
because its bundle gains the `readers` section. `exchange` keeps its version:
its exported sections do not change, and `authority_state` is not exported
(EM doc:601). The new `authority_state` fields use `#[serde(default)]`
(`page_limit` defaults to 100). Pre-release rule: no migration; a version-1
`membership` bundle is refused.

## 4. Behaviour-change audit

Every wire or behaviour change. Everything not listed stays the same.

| # | Change | Who sees it |
| --- | --- | --- |
| B1 | `membership.changes` admits a verified caller whose DID is on the reader list, besides `Caller::Internal`. Any other verified caller still gets `-32013` with the same message, before its params are parsed | other nodes' exchanges |
| B2 | New local owner methods `membership.readers`, `membership.add-reader { address, label }`, `membership.remove-reader { address }`. Routed `Owner` by exact name. `add-reader` with no authority settings answers `no-authority` | the Hub's Membership part; `roymctl roym membership reader …` |
| B3 | `membership.export` carries a `readers` section; schema version 2; `membership.import` restores it | backup and restore |
| B4 | `exchange.set-settings` accepts authorities of other nodes. A new or changed remote authority is checked with its `membership.info` in one batch: `issuer-mismatch` (with `data.address`) or `authority-unreachable` (with `data.address` and `data.reason` = `unreachable`, `busy` or `too-many`) refuse the save. A policy that names one issuer twice is refused (`-32602`, `data.code = "duplicate-authority"`). The code `authority-not-supported` is gone. The own authority keeps the F1a check (its address and DID must equal the sibling `membership.info`); `not-own-authority` says an authority of your own identity must run on this node | operators |
| B5 | The drive reads every authority in the policy, in mode `members` and in mode `open`: the own one on every drive (first, by itself), each remote one when it is due (D-F1b-4), in batches of at most 8 calls. Open work gets slots round robin (D-F1b-3); the rotation advances every drive; a failing authority records its code word and does not stop the drive or starve later authorities; a whole-batch busy answer falls back to plain calls under the deadline | every node with an exchange |
| B6 | A feed or status answer with no issuer, another issuer, over 768 KiB, or a malformed or oversized page is not stored. A feed failure sets `last_error` to one code word of D-F1b-6 (for example `issuer-mismatch`, `answer-too-large`, `bad-answer`); the publish-time status read writes no state | operators |
| B7 | `exchange.publish` in mode `members`: when no listed authority has a fresh valid row, it reads with plain calls, own first and then the listed remote authorities in policy order, skipping a stale authority (`authority-stale`) and one whose `last_error` is set that needs a read (`authority-unreadable`), stopping at the first `Valid` verdict and starting no call with less than 2 s left of a 4 s publish-time budget. A fresh valid row admits with no call. The F1a refusal shape stays. In `open` mode it makes no call | publishers |
| B8 | A stale authority (Q1) gives no listed window, no `memberships` pair and no admission (`Unknown { reason: "authority-stale" }`). When an authority becomes stale or fresh, the drive starts the window rewrite of every index row (F1a's policy rewrite) | searchers; publishers |
| B9 | `exchange.info` gains `address` (the exchange's routing id) and `authorities: [{ issuer_did, label, last_ok_secs, stale }]` | other nodes; the Hub's add-exchange probe |
| B10 | New local owner method `exchange.authority-states` returns `{ authorities: [AuthorityStateView] }`; each row is `{ issuer_did, address, label, last_ok_secs, last_full_secs, first_seen_secs, last_error, stale, reading }`, where `reading` is true when a change pass or a full read is open. `last_error` is one code word (D-F1b-6) | the Hub's Exchange part; `roymctl roym exchange authorities` |
| B11 | The drive deletes the cache rows and the state of an issuer that is no longer in the policy | operators |
| B12 | A failed feed call is recorded per authority with a code word; it does not stop the drive, the rotation or later authorities in the same round, and sets `again` only when work whose call succeeded remains; a remote authority that fails is tried again at the next 60 s drive | every node |
| B13 | Hub: the Exchange part lists the policy's authorities with their state, adds another SynOrg's authority (address, then the probed name and DID to confirm), removes one, and shows the exchange's own address to give to authorities. The Membership part has a Readers list | operators |
| B14 | `roymctl`: `roym exchange serve --authority <address>=<issuer_did>` (repeatable; with own authority settings the own authority comes first, with no own authority settings they alone make mode `members`, with `--open` mode `open` with those authorities); `roym exchange authorities`; `roym membership reader list|add|remove` | operators |
| B15 | `TestHost::call_all` runs each call through `call` (test code only), records each host call with its kind (`Single` or `Batch(n)`), and can make the next whole batch fail (`fail_call_all`) | tests |
| B16 | `exchange.import` runs its one bounded drive with the restored policy, which may now include remote authorities; the drive may make outbound calls within its 3 s budget, and the restored policy's authorities are not probed because their pins come from the bundle | operators restoring a backup |
| B17 | An index row carries `listed_by`, the issuer DID of the authority whose cached row the search guard checks first | searchers (internal) |
| B18 | A feed call that times out halves the authority's `page_limit` down to 10; a successful call doubles it back up to 100 | every node with an exchange |

Not changed: the wire tables (`membership.changes` stays `VerifiedOnly`); the
cursor rules of D-EM-6; the drive's 3 s budget and the wake's 5 s timeout
(D-EM-5); the 5-round limit; the full read every 24 h; the publication limits
and that a refused publish counts against them; the label rules on the client
(D-EM-7); `exchange.check-status` (EM-17); `trust.*`; the 768 KiB page cap; the
`membership.status` event; every other Roym service.

## 5. Decisions this plan makes

### D-F1b-1. Own or remote is decided by the issuer

An authority in the policy is the **own authority** when its `issuer_did`
equals the exchange's issuer (`issuer_did(host)`, the node owner,
[roym_exchange/src/app.rs:179](../../../../crates/roym_exchange/src/app.rs#L179)),
as F1a's `own_authority` does
([status_cache.rs:424-430](../../../../crates/roym_exchange/src/app/status_cache.rs#L424)).
Every other authority is remote. One function gives the target:

```rust
pub(in crate::app) fn target_for(authority: &AuthorityRef, own_issuer: Option<&str>) -> CallTarget {
    if own_issuer == Some(authority.issuer_did.as_str()) {
        CallTarget::Dependency(services::MEMBERSHIP.name.to_string())
    } else {
        CallTarget::Service(authority.address.clone())
    }
}
```

It replaces `own_membership_target()`
([status_cache.rs:281](../../../../crates/roym_exchange/src/app/status_cache.rs#L281)).
The own authority keeps the sibling call (D-EM-1), so EM-12 does not change.
"Own" means the authority runs on this node with the same owner identity. An
authority of the same owner identity on another node has the same issuer DID,
so it is treated as own and refused by `set-settings` with
`not-own-authority`, whose message says an authority of your own identity must
run on this node. A backlog row records the limit.

### D-F1b-2. One batch helper

New file `crates/roym_exchange/src/app/status_cache/batch.rs`:

```rust
pub(in crate::app) enum CallFailure {
    /// One call, or one answer in a batch, failed.
    Answer(ProxyError),
    /// Whole-batch `call_all` refused: busy, or the guest has no wait time left.
    BatchBusy,
    /// Whole-batch `call_all` refused: too many calls.
    BatchTooMany,
}

/// Runs the calls as one batch: none, one plain `call`, or one `call_all`.
/// A whole-batch failure fills every slot with `BatchBusy` or `BatchTooMany`,
/// so each caller handles one result per call.
pub(in crate::app) async fn call_many<H: AppHost>(
    host: &H,
    calls: Vec<CallRequest>,
) -> Vec<Result<String, CallFailure>>
```

and `membership_call(target, method, params) -> CallRequest`, which builds the
frame and the options that `call_membership` builds today
([status_cache.rs:250-279](../../../../crates/roym_exchange/src/app/status_cache.rs#L250)),
plus `parse_membership_answer::<O>(raw, cap) -> Result<O, AnswerError>` and
`answer_error_code(&AnswerError) -> &'static str`. `parse_membership_answer`
checks the raw answer size before parsing (`check_answer_cap`, cap 768 KiB for
feed and status answers), reads a JSON-RPC error as `not-a-reader` (`-32013`),
`no-authority` (`-32602` with `data.code = "no-authority"`) or `bad-answer`,
and parses the result as `O`. Then `call_membership` becomes `call_many` with
one call and the parse. One plain `call` takes no `call_all` waiting slot
(point 2.2-3).

`set-settings` maps a whole-batch failure to `data.reason`: `busy` for
`BatchBusy`, `too-many` for `BatchTooMany`, and `unreachable` for an
`Answer` failure (P17(e)). The drive recognises `BatchBusy` in every slot and
retries the round with plain calls (D-F1b-3).

The drive, the publish-time read and the `set-settings` check all use it. The
federated query library's `execute_and_parse`
([gather.rs:52-81](../../../../crates/roym_federated_query/src/gather.rs#L52))
is not reused: it parses search pages, and `exchange` is the only caller.

### D-F1b-3. The drive reads in rounds, own first, remote in one batch

`feed.rs` today joins the call and the answer in one function. F1b splits each
into a request and an apply part, and keeps every rule of D-EM-6:

- `change_request(state) -> (since_secs, after_member, limit)` and
  `apply_change_page(host, settings, views, authority, state, resp, deadline) -> ApplyOutcome`
  (today's `read_one_change_page` from line 207 on).
- `full_request(state, now) -> (after_member, limit)` and `apply_full_page(…)`
  (today's `read_one_full_page` from line 107 on).
- `initial_request(limit)` and `apply_initial_page(…)` for an authority with
  no state (today's `None` branch of `read_feed_round`, lines 263-306). The
  state row is created by `AuthorityState::new(address, now)`, which sets
  `first_seen_secs = Some(now)` before the first call, so a first call that
  fails still saves `first_seen_secs` in the same write as `last_error`.
- `fail_page(host, issuer_did, state, error_code)`: today's `record_error`,
  with the code word of D-F1b-6. It does not change `state.stale`; staleness
  is refreshed separately (D-F1b-5).
- `ApplyOutcome { more: bool, failed: bool }`. A feed failure (proxy error,
  JSON-RPC error, issuer mismatch, answer check failure) goes through
  `fail_page` and returns `failed: true`; the drive goes on to the next
  authority. `store_members` errors try `fail_page` with `store-failed`; only
  if the exchange's own state write fails does the drive return `Err`.
- Before any apply, `check_issuer(resp.issuer_did, authority.issuer_did)`
  (point 2.2-7): a mismatch goes to `fail_page` with `issuer-mismatch`; the
  optional issuer fields of `membership.status`/`membership.info` treat `None`
  as a mismatch, while a `membership.changes` answer missing its required
  field fails to parse as `bad-answer`. Then `check_feed_page` runs (D-F1b-12),
  and a failure stores nothing and goes to `fail_page` with its code word.
- `AuthorityState` gains `first_seen_secs: Option<u64>`, `stale: bool`,
  `page_limit: u32` (default 100), `change_pages: u32` and `full_pages: u32`
  (all `#[serde(default)]`).

New `drive_until` (replaces
[drive.rs:27-62](../../../../crates/roym_exchange/src/app/drive.rs#L27)), in
pseudo-code:

```text
settings = load_settings, or return { rounds: 0, again: false }
again = false
failed_last = {}                                                // issuer -> this drive's last call failed
remove_dropped_authorities(settings)                            // D-F1b-8
now = clock::now_secs()
marked = refresh_staleness(settings, now)                       // D-F1b-5; initializes missing first_seen
again |= marked
own = the own authority in the policy, if any
remote = the other authorities, rotated by NODE_STATE "feed_rotation" (D-F1b-4)
for round in 0..MAX_DRIVE_ROUNDS while time is left:
    did_work = false
    if own is due (always, as today) and has_time_for_call(deadline):
        one call to own (initial, change and, when due, full: see below), apply each
        did_work |= own.more; failed_last[own] = own.failed
    due = remote authorities that are due (D-F1b-4) and not finished in this drive
    calls = up to MAX_FEED_CALLS_PER_ROUND from this round's work list:
            walk the due authorities in rotation order; for each, add its change
            (or initial) request if change_due and its full request if full_due;
            take one request per authority in a first pass (starting with change
            or full by round parity when both are due), then a second pass while
            slots remain. A batch of one request uses plain call.
    if calls not empty and has_time_for_call(deadline):
        results = call_many(calls)
        if every slot is BatchBusy:
            retry the calls as plain calls in rotation order under the deadline
        for each authority with results in rotation order, apply under the deadline
        did_work |= any authority with more and no failed call in this round
        failed_last[authority] = that authority had a failed call in this round
    if !did_work: break
marked = refresh_staleness(settings, clock::now_secs())         // after reads: an answer clears stale at once
again |= marked
again |= finish_policy_rewrite(settings, deadline)              // last, with the time that is left
again |= any remote authority still due at the end and not failed_last[authority]
// the own authority sets again only when its own apply returned more and its
// last call did not fail; never merely because "due (always)" is true
advance "feed_rotation" by one
```

- `MAX_FEED_CALLS_PER_ROUND: usize = 8` in `roym_core::exchange`, beside
  `MAX_SOURCES`, with a doc comment that it must stay at or below the host's
  default `call_all_max_concurrency` so a round is one wave.
- The own authority reads its change page and its full page in two plain
  calls, as F1a does today. It is never in a remote batch (point 2.2-4).
- A failed remote authority's error is recorded with `fail_page` and never
  stops the drive: later authorities in the same round still apply, and the
  rotation always advances. The drive returns `Err` only when its own
  settings, views, rotation row or a state-row write cannot be read or
  written.
- `has_time_for_call` stays: no call starts with less than 2 s left
  ([feed.rs:59](../../../../crates/roym_exchange/src/app/status_cache/feed.rs#L59)).
- When `call_all` answers whole-batch busy, the remote calls of that round
  are retried one by one with plain `call` in rotation order while
  `has_time_for_call(deadline)`; authorities not reached stay due for the next
  60 s drive and do not set `again`.
- `store_members` stops at the deadline and saves each authority's cursor
  after its page, as today (R21). Pages that were fetched but not stored
  before the deadline are read again next time; the cursor rules make this
  safe.
- `refresh_staleness` runs before the reads and again after them; an answer
  in drive N clears the stale flag in drive N and starts the rewrite, which
  runs last with the time that is left and sets `again` while it remains.
- `read_feed_round` and `own_authority` go; `drive.rs` gets the loop above,
  split into `own_round` and `remote_round` so each function stays short.

### D-F1b-4. When a remote authority is due, and the rotation

An authority has two separate kinds of work:

- **`change_due`**: it has no `authority_state` row (initial page), or a
  change pass is in progress (`pass_started_at` is `Some` or `after_member`
  is `Some`), or `last_ok_secs` is `None`, or
  `now + STATUS_CACHE_DUE_SLACK_SECS ≥ last_ok_secs + status_cache_secs`,
  with `STATUS_CACHE_DUE_SLACK_SECS: u64 = 5`. The 5 s slack means the drive
  one period later still sees the authority due, so EM-11's `status_cache_secs`
  plus 60 s bound keeps its margin.
- **`full_due`**: a full read is in progress (`full_read_started_secs` is
  `Some`) or `last_full_secs` is `None` or older than
  `FULL_READ_INTERVAL_SECS`.

An authority is **due** when `change_due` or `full_due` holds. An authority
whose only work is a full read asks for the full page alone and no change
page. So a remote authority is read once per `status_cache_secs` when nothing
changed, and its full read makes progress instead of being starved by empty
change pages.

**Rotation and slots.** `NODE_STATE` gets the key `feed_rotation` (a `u32`).
The remote list is rotated left by `feed_rotation % len` before each drive,
and the value goes up by one after it. Inside a round, each authority with
work gets at most one request before any authority gets a second, and when an
authority has both kinds due the starting kind alternates by round parity, so
every authority and both kinds get a slot in turn. `NODE_STATE` is not
exported (EM doc:601).

### D-F1b-5. The stale rule (Q1 (a)) and authority views

- `STATUS_STALE_SECS: u64 = 86_400` in `roym_core::exchange`. The stale limit
  is `max(STATUS_STALE_SECS, 2 × status_cache_secs)`, so a
  `status_cache_secs` near 24 hours does not make every authority briefly
  stale before the drive reads it.
- `AuthorityState` gains `first_seen_secs: Option<u64>`, `stale: bool`,
  `page_limit: u32`, `change_pages: u32` and `full_pages: u32` (all
  `#[serde(default)]`).
- `fn is_stale(state: Option<&AuthorityState>, now: u64, status_cache_secs: u64) -> bool`:
  `false` with no state; otherwise
  `now − last_ok_secs.or(first_seen_secs).unwrap_or(now) > max(STATUS_STALE_SECS, 2 × status_cache_secs)`.
- `first_seen_secs` is set when the state row is created by the first try,
  whatever its result (`AuthorityState::new(address, now)`). An old state row
  with neither `last_ok_secs` nor `first_seen_secs` gets `first_seen_secs = now`
  saved by `refresh_staleness`, instead of staying never-stale.
- `pub(in crate::app) struct AuthorityView<'a> { authority: &'a AuthorityRef, stale: bool }`,
  built once per guest call by `load_views(host, settings, now)` (at most 8
  state reads). Each of the seven guest entry points loads the views once
  and passes them down, also through `store_members`:
  `publication_ops.rs:509`, `hide_ops.rs:177`, `search_ops.rs:361`,
  `browse_ops.rs:164` and `:280`, `drive.rs:36`, and `admission.rs:47-61`.
  `listed_window_for`, `listed`, `valid_pairs_for`,
  `rewrite_listed_windows`, `rewrite_intent_windows`, `finish_policy_rewrite`
  and admission take the views and skip a stale authority. This also covers
  point 2.2-15 for the state reads.
- **Stored windows.** The host filter reads the stored listed window
  ([EM doc fact 3](../../changes/roym-exchange-membership/change.md)), so a
  stale authority must not stay inside it. `refresh_staleness` compares
  `is_stale` with the stored `state.stale` for each authority. When one flips,
  it saves the new value and calls `mark_policy_rewrite`
  ([status_cache.rs:509](../../../../crates/roym_exchange/src/app/status_cache.rs#L509)),
  which rewrites every index row on this and later drives. It returns true
  when a flag flipped so the drive sets `again`. Until the rewrite ends, the
  guest guard `listed()` applies the views, as it applies a new policy today.
  The drive calls it before the reads and again after them, and runs
  `finish_policy_rewrite` last, so an answer clears the flag in the same
  drive. A flip is rare (an authority down for a day), so a full rewrite is
  acceptable.
- `exchange.info`'s `authorities` and `exchange.authority-states` use the same
  `is_stale`.

### D-F1b-6. `last_error` is a code word

`last_error: Option<String>` keeps its type and holds one of:

| Code | When |
| --- | --- |
| `not-a-reader` | `membership.changes` answered `-32013` |
| `no-authority` | the answer was `-32602` with `data.code = "no-authority"` |
| `issuer-mismatch` | the answer's `issuer_did` is not the pinned one, or is absent where the field is optional (`membership.status`, `membership.info`) |
| `answer-too-large` | the raw answer is over 768 KiB |
| `bad-answer` | the answer did not parse, a page or evidence check failed, or another JSON-RPC error |
| `too-many-rows` | storing the page would exceed `MAX_CACHE_ROWS_PER_AUTHORITY` |
| `too-many-pages` | a pass reached `MAX_FEED_PAGES_PER_PASS` |
| the word of `remote_call::unreachable_reason` | a proxy error ([remote_call.rs:41](../../../../crates/roym_exchange/src/app/remote_call.rs#L41)), for example `unreachable` or `timed-out` |
| `store-failed` | the exchange's own data layer failed while storing a page |

Only `exchange.authority-states` (local, owner) shows it. `exchange.info`
(wire) shows `last_ok_secs` and `stale` only: a stranger does not need to
learn why a SynOrg's authority does not answer this exchange. The publish-time
status read writes no `authority_state` at all.

### D-F1b-7. The reader list in `membership`

- New collection `readers`, key `address`; row
  `ReaderRow { address, label, added_at_secs }` in
  `roym_core::method::membership`. `MAX_READERS: usize = 32`,
  `MAX_READER_LABEL_LEN = MAX_POLICY_LABEL_LEN` (64).
- `membership.readers` → `{ readers: [ReaderRow] }` sorted by address.
- `membership.add-reader { address, label }` (`deny_unknown_fields`): needs
  authority settings (`no-authority`); `address` must be a `did:key` within
  `MAX_SHOP_ADDRESS_LEN` (as `trust.rs`'s `validate_address`,
  [trust.rs:55](../../../../crates/roym_exchange/src/app/trust.rs#L55); move
  that check to `roym_core::person` so both crates use one function); the
  label at most 64 bytes; a new address past 32 rows answers `-32602`. Adding
  an address again replaces its label. It makes no call: an authority calls
  nobody (EM-3).
- `membership.remove-reader { address }` → `{ removed }`.
- In `invoke`
  ([roym_membership/src/app.rs:97-108](../../../../crates/roym_membership/src/app.rs#L97)),
  `require_internal_method(…, &["membership.changes"])` becomes
  `require_reader(host, &req)`: for `membership.changes` only, admit
  `Caller::Internal`; admit `Caller::Verified(did)` when `readers` has the key
  `did`; else return the same `-32013` response `admit::require_internal`
  builds ([admit.rs:20-30](../../../../crates/roym_core/src/admit.rs#L20)). A
  read error of `readers` refuses too (never admit on error). The check runs
  before dispatch, so the params are not parsed for a refused caller.
- Why a verified caller's DID is the exchange's address: the router sets it
  to the calling service's member master DID, which is that service's routing
  id (EM doc:520, `admit.rs:97`). The substrate test T25 proves it on two real
  nodes.
- Backup: section `readers` → collection `readers`, added to `SECTIONS`
  ([roym_membership/src/app/backup.rs:29](../../../../crates/roym_membership/src/app/backup.rs#L29)).

### D-F1b-8. Authorities that leave the policy

`remove_dropped_authorities(host, settings)` runs at the start of each drive:
for each `authority_state` row whose key is not an issuer in
`settings.policy.authorities`, `delete_many` the `status_cache` rows with that
`issuer_did`, then delete the state row. The index windows are already right:
`set-settings` started the policy rewrite when the policy changed, and the
rewrite reads only the current policy.

### D-F1b-9. `set-settings` with remote authorities (Q2 (a))

In `set_settings`
([synorg.rs:111-148](../../../../crates/roym_exchange/src/app/synorg.rs#L111)):

1. `settings.validate()`; `PublishingPolicy::validate` also refuses a
   duplicate `issuer_did` (point 2.2-9). Return `-32602` with
   `data.code = "duplicate-authority"`: `validate` returns a `String` today,
   so add a small error enum or check duplicates in `set_settings` before it.
2. Load the stored settings.
3. Own authorities (issuer equals the node owner): keep the F1a check with
   the sibling `membership.info` (address and issuer must match), refusing
   with `-32602` and `data.code = "not-own-authority"` when they do not. The
   message says an authority of your own identity must run on this node. This
   replaces `authority-not-supported`.
4. Remote authorities that are not in the stored policy with the same
   `(address, issuer_did)`: one `call_many` of `membership.info` frames (at
   most 8, one wave). For each: no answer or `null` →
   `authority-unreachable` with `data.address` and `data.reason` (`unreachable`
   for a call error or `null`, `busy` for `BatchBusy`, `too-many` for
   `BatchTooMany`); an answer with no issuer or another issuer →
   `issuer-mismatch` with `data.address`. Any failure refuses the whole save.
5. Write; start the policy rewrite when the policy changed (unchanged).

A label change alone makes no call. The probe uses `CallTarget::Service`, so
it is an outbound call from `exchange`, which EM-3 allows.

### D-F1b-10. Story 92

`crates/substrate/tests/e2e/demo/92-roym-cross-synorg.spec.ts`, on the two
demo nodes, after story 90 (Q4 (a)). Steps, each a `step(page, …)`:

1. Bob's screen: open the Exchange part and copy the exchange's address (new
   field, B9/B13).
2. Alice's screen: on the SynOrg screen, set up **Membership only** ("Alice's
   Kitchen Guild", category `cooking`), and add Bob's exchange address to
   **Readers**.
3. Bob's screen: in the Exchange part, add Alice's guild by its address
   (`ALICE_MEMBERSHIP_DID` from the demo env); the Hub shows the guild's name
   and DID; Bob confirms and saves. Bob's exchange categories gain `cooking`.
4. Alice's screen: issue herself a `cooking` credential; publish a cooking
   class to Bob's exchange. It is admitted.
5. Bob's screen: trust Alice's guild (the existing offer on adding an
   exchange, or the Trusted authorities list), search `cooking`, and see the
   class marked as a valid member of Alice's Kitchen Guild.
6. Bob's screen: the authority row shows a "last read" time. Bob's exchange
   reads Alice's feed in its next drive, which runs every 60 s and is not
   woken by adding the authority, so this step waits up to 70 s for the
   time.

`ALICE_MEMBERSHIP_DID` already exists: `20-roym-setup.sh` writes
`${upper}_MEMBERSHIP_DID` for both nodes next to `BOB_EXCHANGE_DID`, so the
demo setup script needs no new env line. The story is listed in the EM doc's
front matter `demo:`.

The story's helpers go in a new
`crates/substrate/tests/e2e/hub-helpers-synorg.ts` (`hub-helpers.ts` has 690
lines): set up Membership only (`setUpMembershipOnly(page, name, category)`),
add a reader (`addReader(page, address)`), and add an authority
(`addAuthority(page, address)`), with the wait for the last-read time in the
authority helper. Waiting up to 70 s is chosen over making
`exchange.set-settings` run a drive, so a save stays one probe batch and well
under the guest's 5 s limit.

### D-F1b-11. Where the new code goes

| Code | File |
| --- | --- |
| `call_many`, `CallFailure`, `membership_call`, the answer parse and error codes | `crates/roym_exchange/src/app/status_cache/batch.rs` (new) |
| `check_feed_page` and the feed/status bounds | `crates/roym_core/src/exchange.rs` and `crates/roym_core/src/method/membership.rs` |
| `is_stale`, `AuthorityView`, `load_views`, `refresh_staleness` | `crates/roym_exchange/src/app/status_cache/stale.rs` (new) |
| request/apply split of the feed, adaptive page size | `status_cache/feed.rs` (stays under 400) |
| the round loop, rotation, `remove_dropped_authorities` | `crates/roym_exchange/src/app/drive.rs` and `drive/rounds.rs` (new) |
| `exchange.authority-states`, `info` additions | `crates/roym_exchange/src/app/synorg.rs` |
| the remote check of `set-settings` | `crates/roym_exchange/src/app/synorg/authorities.rs` (new) |
| publish-time admission (plain calls, no state write) | `crates/roym_exchange/src/app/admission.rs` |
| search guard `listed_by` and the loaded-row map | `crates/roym_exchange/src/app/status_cache.rs`, `search_ops.rs`, `browse_ops.rs` |
| reader list | `crates/roym_membership/src/app/readers.rs` (new) |
| `ReaderRow`, reader inputs and outputs | `crates/roym_core/src/method/membership.rs` |
| `AuthorityStatusView`, `AuthorityStateView`, `AuthorityStatesOutput`, `ExchangeInfoOutput` fields | `crates/roym_core/src/method/exchange.rs` |
| `STATUS_STALE_SECS`, `STATUS_CACHE_DUE_SLACK_SECS`, `MAX_FEED_CALLS_PER_ROUND`, `MAX_FEED_ANSWER_BYTES`, `MAX_FEED_PAGES_PER_PASS`, `MAX_CACHE_ROWS_PER_AUTHORITY`, `MAX_FEED_ENVELOPE_BYTES`, `MAX_FEED_CLOCK_AHEAD_SECS`, `PUBLISH_READ_WORK_MS`, `MIN_FEED_PAGE_LIMIT`, `FEED_PAGE_LIMIT` | `crates/roym_core/src/exchange.rs` |
| `is_did_key_address` (moved) | `crates/roym_core/src/person.rs` |

### D-F1b-12. Feed and status answers are bounded

`check_feed_page(resp, requested_limit, pinned_issuer, asked_position) -> Result<(), &'static str>`
runs before any apply, in `roym_core::exchange` (with the constants). In
`roym_core::exchange`:

- `MAX_FEED_ANSWER_BYTES: usize = 768 * 1024`, checked with
  `remote_call::check_answer_cap`, code word `answer-too-large`.
- `MAX_FEED_PAGES_PER_PASS: u32 = 1_000`; a pass whose page count passes it
  fails with `too-many-pages`.
- `MAX_CACHE_ROWS_PER_AUTHORITY: usize = 50_000`; a page that would take the
  authority past it fails with `too-many-rows` (count the authority's cache
  rows before storing).
- `MAX_FEED_ENVELOPE_BYTES = MAX_CARD_BODY_BYTES` (160 KiB, the same record
  envelope limit `record_forward` uses).
- `MAX_FEED_CLOCK_AHEAD_SECS: u64 = 86_400`.

`check_feed_page` checks:
- `resp.members.len()` at most the `limit` sent;
- each member's evidence has at most `MAX_EVIDENCE_CREDENTIALS` (4)
  credentials, at most 4 revocations (the number the evaluator reads), and at
  most `MAX_EVIDENCE_DECISIONS` (8) decisions, and each envelope string is at
  most `MAX_FEED_ENVELOPE_BYTES`;
- `next` is strictly after the asked position and after the last member on the
  page;
- `updated_at_secs` is at most one day in the future (`now + MAX_FEED_CLOCK_AHEAD_SECS`);
- a page that would pass `MAX_CACHE_ROWS_PER_AUTHORITY` or
  `MAX_FEED_PAGES_PER_PASS` is refused.

A failed check stores nothing, writes its code word with `fail_page`, and does
not set `again`. The same size cap, issuer check, evidence cap and envelope
limit apply to the `membership.status` answer of the publish-time read; a
failed status check stores no row and writes no state (D-F1b-13). Hostile-feed
test T33: oversize answer, repeating `next`, too many members, large evidence
— each stores nothing and ends with `again` false.

### D-F1b-13. The publish-time read takes no `call-all` slot

In `admit_publish` (admission.rs), after the rate limit has been spent, in
mode `members`:
- a stale authority gives the verdict `Unknown { reason: "authority-stale" }`
  and no call;
- the own authority, if listed and `cache_needs_read`, is read first with a
  plain sibling `membership.status` call;
- then, in policy order, each remote authority that needs a read is read
  with a plain `call` (`CallTarget::Service(address)`), one after another.
  An authority whose `last_error` is set (its last drive try failed) is not
  read: when its row needs a read (`cache_needs_read` is true) its verdict is
  `Unknown { reason: "authority-unreadable" }`; when its row is fresh it is
  judged from the cached row. No call starts with less than 2 s left of
  `PUBLISH_READ_WORK_MS: u64 = 4_000`;
- the loop stops at the first `Valid` verdict; verdicts in a refusal stay in
  policy order;
- `read_member_status` checks the issuer (an absent or other issuer is
  `issuer-mismatch`), the 768 KiB cap and the evidence caps; on success it
  stores the cache row if evidence is non-empty, and it never creates,
  updates or clears `authority_state` (removes today's `last_error` and
  `address` writes);
- in `open` mode, admission returns before the authority loop; no call and no
  state write.

In the drive, a whole-batch `BatchBusy` answer falls back to plain calls in
rotation order under the deadline (D-F1b-3). Test T12 asserts the call log
(kinds `Single`, no `Batch`), the `authority-unreadable` verdict and that a
publish-time read leaves `authority_state` unchanged; substrate T31 sends a
burst of publishes from many verified callers with one stopped remote
authority and shows a slot stays free for the drive, plus a publish that waits
on two stopped remote authorities and ends under 5 s on the WASM build.

### D-F1b-14. The search guard reads one authority row first

`BrowseIndexRow` gains `listed_by: Option<String>` (serde default, skipped
when absent). `listed_window_for` returns the window and `listed_by`
together; the latter is the issuer DID of the authority whose listed window is
valid at the rewrite time and has the longest `until_secs` (policy order
breaks ties), or `None` when none is valid. `rewrite_listed_windows`,
`rewrite_intent_windows`, `finish_policy_rewrite` and each index-row build
write it.
`listed()` loads that one authority's cache row first; if it is not `Valid`,
it falls back to the other policy authorities (so a later-opening window is
still found). A per-call map of loaded cache rows keyed by
`(issuer_did, member_did)` dedupes reads within one search page. This makes
the 200-offering T18 worst case cost one row read per hit when one authority
is valid, and still correct when several are or none is.

### D-F1b-15. Output types in full

In `roym_core::method::exchange` (no `deny_unknown_fields`, new fields
`#[serde(default)]`):
```rust
pub struct AuthorityStatusView {        // exchange.info
    pub issuer_did: String,
    pub label: String,
    pub last_ok_secs: Option<u64>,
    pub stale: bool,
}

pub struct AuthorityStateView {         // exchange.authority-states
    pub issuer_did: String,
    pub address: String,
    pub label: String,
    pub last_ok_secs: Option<u64>,
    pub last_full_secs: Option<u64>,
    pub first_seen_secs: Option<u64>,
    pub last_error: Option<String>,
    pub stale: bool,
    pub reading: bool,                  // a change pass or full read is open
}

pub struct AuthorityStatesOutput {
    pub authorities: Vec<AuthorityStateView>,
}
```
`ExchangeInfoOutput` gains `address: String` and
`authorities: Vec<AuthorityStatusView>`. `reading` is true when
`pass_started_at.is_some()`, `after_member.is_some()` or
`full_read_started_secs.is_some()`. `exchange.info` never includes
`last_error`.

### D-F1b-16. A feed page limit adapts on timeouts

`AuthorityState.page_limit: u32` starts at 100 (and defaults to 100 for an old
row). `change_request`, `full_request` and `initial_request` send
`page_limit` as the `limit`. A call that ends in `timed-out` halves
`page_limit` down to `MIN_FEED_PAGE_LIMIT: u32 = 10`; a successful call
doubles it back up to `FEED_PAGE_LIMIT: u32 = 100`. `check_feed_page` checks
the answer against the exact `limit` sent. Test T29 has the handler time out
twice (limit 100, then 50) and answer for a limit of 25, then checks the
limit climbs back on success.

## 6. Step-by-step changes

Each step builds, and its tests pass, before the next starts. Run
`mise run build:roym` before any parity run (the parity harness loads built
WASM). Every step that adds a method updates `contract.rs` and the per-service
contract files, the golden shapes (`UPDATE_METHOD_SHAPES=1`), the router test,
and runs `cargo nextest run -p syneroym-roym-web --test method_contract`. Every
step that changes Hub strings changes `en.ftl` and `hi.ftl` together.

### Stage 1: the authority side and the plumbing

**S0. Checks before code.** Paste in the first commit message:
- the component sizes at the base, from one build folder
  (`ls -l target/wasm32-wasip2/release/syneroym_roym_{exchange,membership}.wasm`
  after `mise run build:roym`);
- `rg -n 'own_membership_target|own_authority|authority-not-supported|require_internal_method' crates apps -g '!bindings.rs' -g '!.claude'`
  (every place S3 to S6 change);
- `rg -n 'listed_window_for|rewrite_listed_windows|rewrite_intent_windows|valid_pairs_for|status_cache::listed|cache_needs_read|read_member_status' crates/roym_exchange/src/app -g '*.rs' | grep -v tests`
  (the seven view call sites and the publish-time state writes);
- `rg -n 'ensure_dir2_synorg|exchange2|hForeignWire2' crates/roym_web/tests`
  (every scenario S4 must re-check).

**S1. Test host and types.** `TestHost::call_all` runs each request through
`call`, in order, and returns the results; it also logs each host call with
its kind (`Single` or `Batch(n)`) and adds `fail_call_all(ProxyError)`
(point 2.2-1). Add the constants of D-F1b-11 (`STATUS_STALE_SECS`,
`STATUS_CACHE_DUE_SLACK_SECS`, `MAX_FEED_CALLS_PER_ROUND`,
`MAX_FEED_ANSWER_BYTES`, `MAX_FEED_PAGES_PER_PASS`,
`MAX_CACHE_ROWS_PER_AUTHORITY`, `MAX_FEED_ENVELOPE_BYTES`,
`MAX_FEED_CLOCK_AHEAD_SECS`, `PUBLISH_READ_WORK_MS`, `MIN_FEED_PAGE_LIMIT`,
`FEED_PAGE_LIMIT`), the reader types, the `ExchangeInfoOutput` fields
(`address: String` and `authorities: Vec<AuthorityStatusView>`, both
`#[serde(default)]`, no `deny_unknown_fields`: this module's rule,
[method/exchange.rs:3-7](../../../../crates/roym_core/src/method/exchange.rs#L3)),
`AuthorityStatesOutput` and `AuthorityStateView` (D-F1b-15), the
duplicate-issuer check, and move the address check to `person`. Tests T1, T2,
T3.

**S2. The reader list.** D-F1b-7: `readers.rs`, the three methods, the
`require_reader` admission, the router rows (exact names, `Owner`), the backup
section and schema version 2. Tests T4 to T8, T36.

**S3. Batch helper, targets and answer checks.** D-F1b-1, D-F1b-2 and
D-F1b-12: `batch.rs`, `target_for`, `call_membership` on top of `call_many`,
the issuer check, the answer checks and the error codes (D-F1b-6). No
behaviour change for the own authority yet: the drive still reads only it.
Tests T16, T17.

**S4. Parity fixtures and unused harness pieces.** Point 2.2-11 and
D-F1b-11, only changes that alter no existing scenario: add `membership2` to
`native_wiring::SERVICE_ROWS` (base `membership`, a WASM and a native
instance, owner `dir2_owner_did`) but do not use it yet; add the route
`did:key:hForeignAuthority` in `foreign_wire_route`, returning the caller kind
with the target (verified as `did_for_service("exchange2")`), in both proxies.
Move `drive_seed_rows`, `seed_drive_rows`, `drive_wasm_timed` and
`drive_native_local` from `exchange_status.rs`
([:317-475](../../../../crates/roym_web/tests/dual_build_parity/exchange_status.rs#L317))
into a new `fixtures_status.rs`, with the exchange's service name as a
parameter, and add helpers there to seed extra authorities' `status_cache`
and `authority_state` rows with signed test keys and answer their feed calls
from canned replies (for T13, T15, T18 and T35). New
`exchange_status_remote.rs` starts here. Do not rewire `exchange2` yet:
`ensure_dir2_synorg` and the primary readers stay as they are. Run the whole
parity suite; it passes at the end of S4.

**S5. The drive for remote authorities.** D-F1b-3, D-F1b-4, D-F1b-5,
D-F1b-8, D-F1b-14 and D-F1b-16: the request/apply split, the round loop, the
rotation, the stale rule and views, `remove_dropped_authorities`, `listed_by`
and the adaptive page size. `set-settings` (D-F1b-9) moves here too, because
the drive cannot be tested with a remote authority before the policy accepts
one. The parity test of F1a that expects `authority-not-supported`
([exchange_status.rs:177-204](../../../../crates/roym_web/tests/dual_build_parity/exchange_status.rs#L177))
is replaced by T9. Tests T9, T10, T13 to T15, T18, T19, T21, T22, T29, T30,
T33, T35, T37. The new parity tests use the seeded rows from
`fixtures_status.rs`; `membership2` is not wired into `exchange2` yet. Run the
whole parity suite; it passes at the end of S5.

**S6. Admission, info and the `exchange2` rewiring.** First rewire the parity
harness, now that `set-settings` accepts remote authorities: give `exchange2`
its own app instance `roym2` whose logical `membership` resolves to
`membership2` (and whose `catalog` resolves to the primary catalog), moving
the `exchange2` registry block out of `helpers.rs` into `native_wiring.rs` so
`helpers.rs` stays at or below its 1 009-line cap; add a local helper for
`membership2` in `fixtures_exchange.rs`; make `ensure_dir2_synorg` set up
`membership2` as exchange2's own authority and name both its own authority and
the primary authority through `hForeignAuthority` in its policy; add
`exchange2`'s routing id to the primary authority's readers. Then the
plain-call publish-time read (B7, D-F1b-13), the status answer checks
(D-F1b-12), the stale verdict, `exchange.info`'s `address` and `authorities`,
`exchange.authority-states` and its router row, and the output shapes of
D-F1b-15. Tests T11, T12, T20, T23, T24, T34. Run the whole parity suite:
every `exchange2` scenario passes at the end of S6.

Stage 1 ends with `mise run verify` passing and one commit per step.

### Stage 2: the Hub, `roymctl`, end-to-end tests and docs

**S7. Hub.** New `screens/synorg_authorities.ts`: the policy's authority
list in the Exchange part (the own-authority box moves here from
`synorg_exchange.ts`
[:150-180](../../../../crates/roym_web/ui/src/screens/synorg_exchange.ts#L150)),
each row with label, DID, address, last read time, a stale mark, a reading
mark and the error word, from `exchange.authority-states`; an add form (address →
`trust.probe` → shows the self-reported name and the full DID → confirm →
`exchange.set-settings` with the whole policy); a remove button. The
Exchange part shows the exchange's own address (from `exchange.info`) with
the text "Give this address to an authority so it can add your exchange as a
reader". New `screens/synorg_readers.ts` in the Membership part: list, add
(address, label), remove. Each error code of B4 and D-F1b-6 has a message in
`en.ftl` and `hi.ftl`. Tests T26 (Hub unit tests).

**S8. `roymctl`.** B14. `exchange serve` builds the policy with `--authority`
values only (mode `members`, no own authority) when the node has no authority
settings, with the own authority first when it has settings, and with mode
`open` when `--open` is passed. Parse tests go in a new
`apps/roymctl/src/commands/roym/tests/authorities.rs` (with `mod authorities;`
in `tests.rs`), because `tests.rs` is 778 lines. Test T28.

**S9. Substrate tests.** New `crates/substrate/tests/roym_membership_remote_e2e.rs`,
with helpers added to `common/roym_exchange.rs` (not `common/roym.rs`, 778
lines; add a second helper for a non-default cache time, for example
`serve_exchange_with_cache`, so `serve_exchange` and `establish_synorg` and
their existing callers stay as they are). Tests T25, T31, T32.

**S10. Story 92.** D-F1b-10, with the new helpers in
`hub-helpers-synorg.ts` and a wait of up to 70 s for the last-read time. No
`20-roym-setup.sh` change. Test T27. Run `mise run demo`.

**S11. Docs and close-out.** Section 9: living docs (including both AGENTS.md
sentences), the EM doc's Deviations, Decisions (check D-EM-9 to D-EM-12 against
the code), in-place marks for the replaced rules, Test cells and Tasks box,
the VX doc's Test cells, the backlog (section 8), the traceability matrix,
status.md. `mise run verify` with no `--skip`.

## 7. Tests and checks

### 7.1 Tests

"Both builds" means a parity scenario in
`crates/roym_web/tests/dual_build_parity/`. Unit tests live beside the code
(`<file>/tests.rs` or `<file>/tests/<topic>.rs`).

| Id | Step | Where | What it shows |
| --- | --- | --- | --- |
| T1 | S1 | `roym_core/src/testing.rs` tests | `call_all` returns one result per call, in order, and `last_call` is the last of them; the call log records `Single` and `Batch(n)`; `fail_call_all` makes the next whole batch fail |
| T2 | S1 | `roym_core/src/method/tests/exchange.rs` | `ExchangeInfoOutput` without `address` and `authorities` still parses (an F1a node's answer); unknown fields are ignored |
| T3 | S1 | `roym_core/src/method/tests/exchange.rs` | a policy with one issuer twice is refused |
| T4 | S2 | `roym_membership/src/app/readers/tests.rs` | add, re-add (label replaced), list sorted, remove; the 33rd address refused; a bad address and a 65-byte label refused; `no-authority` without settings; `assert_no_outbound` |
| T5 | S2 | same | `require_reader`: `Internal` admitted; a verified reader admitted; a verified non-reader, an anonymous caller and a caller whose `readers` read fails get `-32013`; a refused caller with malformed params still gets `-32013`, not `-32602` |
| T6 | S2 | both builds, `membership.rs` | the F1a scenario `membership_changes_reads_only_from_a_local_caller_parity` extended: a wire caller gets `-32013`; after `add-reader` with that caller's DID, the same call answers a page; after `remove-reader`, `-32013` again |
| T7 | S2 | both builds, `bundles.rs` | the `membership` bundle carries `readers` and restores it; a version-1 bundle is refused before any write |
| T8 | S2 | `method_contract` | the three reader methods are local and typed; `membership.changes` stays `VerifiedOnly` |
| T9 | S5 | both builds, `exchange_status_remote.rs` | `set-settings` with a remote authority: accepted when its `membership.info` names the pinned issuer; `issuer-mismatch` when it names another or none; `authority-unreachable` for a dead address with `data.reason = "unreachable"`; a label change makes no call (count proxy invocations); the own authority with a wrong address answers `not-own-authority` |
| T10 | S5 | both builds | `exchange2` lists the remote authority (mode `members`); its drive reads the feed over the wire and stores the member's row; the member's offering is listed |
| T11 | S6 | both builds | a member of the remote authority publishes to `exchange2` with no drive before: the plain-call publish-time read admits it (D-EM-2 across nodes) |
| T12 | S6 | `admission/tests.rs` (`TestHost`) | two authorities, both rows missing: two `Single` calls in policy order (own first), no `Batch`; one row fresh and valid: no call; a stale authority: no call for it and verdict `authority-stale`; an authority with `last_error` set and a row that needs a read: no call and verdict `Unknown { reason: "authority-unreadable" }`; open mode: no call (R23 kept); a publish-time read leaves `authority_state` unchanged |
| T13 | S5 | both builds | EM-11 bound: 500 changed members at the remote authority (seeded with `fixtures_status.rs`), all revoked; `exchange2`'s state aged past `status_cache_secs` by a direct store write; the drive is called until `again` is false: every WASM drive ends under 5 s, the cursor moves on each, at most 30 drives are needed (30 s of 1 s re-wakes), and then no offering of those members is listed |
| T14 | S5 | `status_cache/tests/stale.rs` | `is_stale`: no state → false; `last_ok_secs` 24 h + 1 s old → true; never answered and `first_seen_secs` 24 h + 1 s old → true; the first call fails but the state has `first_seen_secs` and is stale 24 h + 1 s later; a `status_cache_secs` near 24 h uses the longer `2 ×` limit; an answer clears it |
| T15 | S5 | both builds | an authority whose state is aged past 24 h: after one drive its members are not listed, the page has no pair for it, and `exchange.info` says `stale: true`; another listed authority's members stay listed; after the authority answers again, the same drive clears its stale flag and starts the rewrite, and one more drive finishes it, so they are back (the test asserts this drive count) |
| T16 | S3 | `status_cache/tests/batch.rs` | `call_many`: 0 calls → no host call; 1 → one `call`; 3 → one `call_all`; a whole-batch error fills every slot with `BatchBusy` or `BatchTooMany` |
| T17 | S3 | `status_cache/tests/batch.rs` | an answer with another `issuer_did` stores no row and writes `last_error = "issuer-mismatch"`; for an optional issuer (`status`/`info`) absence is also `issuer-mismatch`; a changes answer missing the required issuer fails parse as `bad-answer`; `-32013` gives `not-a-reader`; `-32602` with `no-authority` gives `no-authority`; over 768 KiB gives `answer-too-large`; bad JSON gives `bad-answer` |
| T18 | S5 | both builds | 200 candidate offerings and 8 authorities, with a row at each authority and a valid one only at the last, plus a second case with no valid row: one `exchange.search` page on the WASM build stays under the default instruction limit and under 1 s; a drive with 8 due authorities makes one batch of 8 calls and one call to the own authority; `MAX_FEED_CALLS_PER_ROUND ≤ default call_all_max_concurrency` |
| T19 | S5 | `drive/tests.rs` (`TestHost`) | rotation: with the deadline cut after one authority's store, three drives store three different authorities first; the first authority in the rotation failing does not stop the second from being stored, the rotation advances, and the drive answers `Ok` with `again` false for the failed one; a whole-batch busy falls back to plain calls; the own authority is called alone before the batch; a removed authority's rows and state are deleted |
| T20 | S6 | both builds | `exchange2` lists two authorities (the remote one and its own); a member valid only at the remote one is admitted; a non-member's refusal lists both verdicts |
| T21 | S5 | both builds | mode `open` with a remote authority: a non-member is admitted; a member's result carries the remote pair after one drive |
| T22 | S5 | both builds | revocation at the remote authority, state aged, one drive: the offering is gone; a credential again, one more drive: it is back |
| T23 | S6 | `exchange` unit test | a search with remote authorities in the policy makes no call (`last_call()` is `None`) |
| T24 | S6 | both builds | `exchange.info` answers `address` equal to `exchange2`'s routing id and `authorities` with `last_ok_secs` and `stale`, never `last_error`; `exchange.authority-states` (local) shows the full state view, `reading` true only when a pass/full read is open, and `last_error` |
| T25 | S9 | `crates/substrate/tests/roym_membership_remote_e2e.rs` | two real nodes, A (authority only) and B (exchange only, `status_cache_secs: 60`, policy = A's authority): before A adds B as a reader, B's `exchange.authority-states` shows `not-a-reader`; after adding it, poll `exchange.authority-states` until `last_error` is empty and `last_ok_secs` is set, then A's owner (credential from A) publishes to B and is admitted; B's search lists it; A revokes; within 150 s B's search no longer lists it (Q3 (a)) |
| T26 | S7 | `screens/synorg_authorities.test.ts`, `synorg_readers.test.ts`, `i18n/catalog.test.ts` | the add form probes, shows name and full DID, sends address and DID; the row shows stale, reading and the error word; the readers list adds and removes; every new id is in both catalogs |
| T27 | S10 | `demo/92-roym-cross-synorg.spec.ts` | story 92 (D-F1b-10), with the last-read step waiting up to 70 s |
| T28 | S8 | `apps/roymctl/src/commands/roym/tests/authorities.rs` | `serve --authority a=b` (twice) builds the policy with the own authority first when settings exist, with only those authorities when none exist, and with `--open` keeps them open; a malformed pair is an error; `reader add|list|remove` and `exchange authorities` parse |
| T29 | S5 | `status_cache/tests/feed.rs` | the handler times out for limit 100 and 50 and answers for 25; `page_limit` halves down to 10 and climbs back on success |
| T30 | S5 | both builds, `exchange_status_remote.rs` | `not-a-reader` from the start writes `first_seen_secs`; publish first (before the first drive), then drive, then age the state by 24 h: the offering is no longer listed |
| T31 | S9 | `crates/substrate/tests/roym_membership_remote_e2e.rs` | a burst of publishes from many verified callers with one remote authority saved while its node is up and then stopped: publish-time reads take no `call-all` slot, and a concurrent drive still reads the live authority; second case: two remote authorities saved while up and stopped before any drive, a publish waits on both and ends under 5 s on the WASM build |
| T32 | S9 | `crates/substrate/tests/roym_trust_e2e.rs` | a policy with the own authority and a remote authority saved while the remote node is up, then stopped: a revocation of an own member removes the offering within 5 s (EM-12 still holds) |
| T33 | S5 | `status_cache/tests/feed.rs` | hostile feed: oversize answer, repeating `next`, too many members, too much evidence, too many rows/pages; each stores nothing, writes the code word, and ends the drive with `again` false |
| T34 | S6 | `status_cache/tests/batch.rs` | a `membership.status` answer with no issuer, another issuer, oversize, or over-cap evidence stores no row and leaves `authority_state` unchanged |
| T35 | S5 | both builds, `exchange_status_remote.rs` | 8 remote authorities with 250 members each: every full read ends within at most 2 drives (8 × 3 pages = 24 requests = 3 rounds of 8), `again` becomes false, and the last drive makes no call |
| T36 | S2 | `roym_core/src/method/tests/membership.rs` | reader input and output shapes serialize and parse; unknown fields follow their wire/local rules |
| T37 | S5 | `crates/roym_exchange/src/app/synorg/authorities/tests.rs` (`TestHost`) | `set-settings` with `fail_call_all` whole-batch busy or too-many answers `authority-unreachable` with `data.reason` `busy` or `too-many`, and writes no settings |

### 7.2 Checks

- `mise run verify`, all gates, no `--skip`, at the end of each stage.
- `cargo nextest list` shows every new test name (an unwired `tests.rs` was
  an M08E finding).
- `python3 .github/scripts/check-planning-refs.py`.
- `cargo dupes report` filtered to the changed files (AGENTS.md recipe). The
  feed split must lower the copies, not add them (R32).
- `cargo xtask check-outbound-calls`: `membership` still makes no call (the
  reader list adds no call).
- `mise run demo` at the end of stage 2.

### 7.3 How F1b avoids the kinds of findings in earlier reviews

| Earlier finding | What F1b does |
| --- | --- |
| The drive ran past the guest's time limit (F1a P1) | one batch is one wave (8 calls); no call with less than 2 s left; the own authority first; remote work round robin; T13, T18, T35 |
| A cursor rule that loses a change (F1a P2) | D-EM-6 unchanged; only the call moves out of the apply functions |
| An unmetered call path for a stranger (F1a P3) | the publish-time read runs after the rate limit, as in F1a, and reads only the policy's authorities; it now uses plain calls, stops at the first `Valid` verdict, skips an authority with `last_error` set, and takes no `call-all` slot; T12, T31 |
| Too many evidence checks (F1a P4) | the client side is unchanged; the exchange still sends at most 2 pairs per member |
| A stale rule nobody planned (F1a R16) | Q1, D-F1b-5, T14, T15 |
| Full scans on each read (F1a R17) | the drive reads one page per authority per round; the stale check reads at most 8 state rows; the rotation adds one row; the search guard checks `listed_by` first; T18 |
| A crash between writes (F1a R19, R30) | the store and window rules of F1a are not changed; a remote row is written unsynced first, as the own one |
| State saved too late (F1a R21) | each authority's state is saved after its own page, before the next authority's apply |
| Open mode made calls (F1a R23) | T12 keeps it |
| Copied error handling (F1a R32) | one `fail_page` and one `call_many`; T16, T17 |
| Feed reads fall behind (F0 P10) | rounds, rotation and `again`; T13, T35 |
| A test harness that skips the real check (point 2.2-11) | the new wire route with a verified caller and real own/remote authorities; T6, T10, T20 |
| Answers from a remote authority stored with no bound (plan review P2) | `check_feed_page` and fixed bounds; T33, T34 |
| A failing remote authority starves the rotation (plan review P3) | a failed authority is recorded per authority and does not stop the drive; T19 |
| Full reads starved by change pages (plan review P4) | change and full work are due separately, one slot per authority in turn; T35 |
| The search guard measured at 50 hits, not 200 (plan review P5) | `listed_by` first, loaded-row map, T18 at 200 offerings |
| First call failure never becomes stale (plan review P6) | `first_seen_secs` set when the state row is created; T14, T30 |
| One authority in the parity harness (plan review P7) | S4 adds the unused `membership2` row, route and seeded fixtures (suite still passes); S6 moves the `exchange2` rewiring beside the remote publish-time read; T15, T20, T35 |
| Skip rule gaps (plan review P20) | `authority-unreadable` verdict, T25 polls for `last_ok_secs`, T30 publishes before driving, developer guide notes the effect |
| Dead-authority tests (plan review P21) | T31/T32 save the policy while the node is up then stop it; busy/too-many in T37; T31 second case checks the 4 s budget under 5 s |
| Pseudo-code and test numbers (plan review P22) | remote-only `again`; T35 at most 2 drives; changes issuer required vs optional; T36/T34 in steps; one file count; `serve_exchange_with_cache`; status.md sentence fixed |
| Publish-time read overwrites feed state (plan review P8) | `read_member_status` never writes `authority_state`; T12 |
| Due margin and near-24 h cache time (plan review P9) | 5 s due slack, stale limit `max(86 400, 2 × cache)`; T14, T25 |
| Stale flag cleared one drive late (plan review P10) | refresh before and after reads, rewrite last; T15 |
| Views loaded per member (plan review P11) | one `load_views` per guest call, passed through `store_members` |
| `TestHost` cannot show the batch shape (plan review P12) | call log kind and `fail_call_all`; T1, T12, T16, T19, T32 |
| Story 92 env key and 60 s wait (plan review P13) | no env change; step waits up to 70 s; helpers in `hub-helpers-synorg.ts`; T27 |
| Same owner identity on another node (plan review P14) | own means same node; `not-own-authority` explains it; backlog row |
| `roymctl` cannot list only remote authorities (plan review P15) | `--authority` alone makes mode `members`; T28 |
| A slow link never gets a feed page through (plan review P16) | adaptive `page_limit`; T29 |
| Audit and output gaps (plan review P17) | B16, `data.reason`, `reading` defined, output types in full; T9, T24 |
| Living docs and in-place marks (plan review P18) | S11 and section 9 name both AGENTS.md sentences and each old rule marked in place |
| Size and helper gaps (plan review P19) | method tests in `method/tests/*.rs`, `serve_exchange_with_cache` second helper, new helper files |
| Unwired tests, `::` chains, i18n ids, status.md overwritten (M08E) | `cargo nextest list`; grep added lines; T26; append to status.md |

### 7.4 Size

**The slice.** About 50 files: 13 in `roym_exchange`, 6 in `roym_membership`,
4 in `roym_core`, 10 parity and contract files, 4 substrate files, 8 Hub
files (with both catalogs), 4 `roymctl` files, the demo story and the new
helper file, and the docs of section 9.

**Components.** Base (re-measure in S0): `exchange` 2 012 667 bytes,
`membership` 928 901 (F1a status.md). Expected: `exchange` +2 % to +5 %
(batching, views, info), `membership` +1 % (reader list). Stop and tell the
owner if `exchange` passes 2 213 934 bytes (+10 %) or `membership` passes
1 021 791 (+10 %).

**Search cost.** T18 measures one page with 200 candidate offerings and 8
authorities, with a cache row at every authority and a valid row only at the
last, plus a second case with no valid row (the real worst case: `read_listed`
holds up to 200 offerings before cutting the page to 50). The plan builds the
`listed_by` fast path and the per-call loaded-row map (D-F1b-14). Stop and tell
the owner if it passes 1 s on the WASM build or 50 % of the instruction limit;
the next fix would be to read the page's cache rows in one query per authority.

**Hub.** Main script about +0 KB (the SynOrg screen is in its own chunk);
about 30 new strings in each catalog.

**Files near the limit** (lines on this base):

| File | Lines | Plan |
| --- | --- | --- |
| `crates/roym_web/tests/dual_build_parity/exchange_status.rs` | 750 | no new scenario; the seed helpers move out (S5), so it gets shorter; T9 replaces the test at :177 |
| `crates/roym_web/tests/dual_build_parity/helpers.rs` | 1 009 (capped) | the `exchange2` registry block moves out to `native_wiring.rs` (195) so the new `membership2`/`roym2` wiring adds no line here; the route change is in `test_proxies.rs` (215) |
| `crates/roym_web/tests/dual_build_parity/fixtures.rs` | 719 | no change; new helpers in `fixtures_status.rs` and `fixtures_exchange.rs` (147) |
| `crates/roym_web/tests/method_contract/contract.rs` | 755 | only the table count; the rows go in `contract_membership.rs` and `contract_exchange.rs` |
| `apps/roymctl/src/commands/roym/tests.rs` | 778 | new tests in `tests/authorities.rs` |
| `crates/substrate/tests/common/roym.rs` | 778 | no change; `common/roym_exchange.rs` (109) gains a second helper `serve_exchange_with_cache` so `serve_exchange`, `establish_synorg` and their callers stay as they are |
| `crates/roym_core/src/method/tests.rs` | 776 | T2, T3 and the reader-type tests go in `method/tests/exchange.rs` (298) and `method/tests/membership.rs` (81) |
| `crates/substrate/tests/e2e/hub-helpers.ts` | 690 | story 92 helpers go in the new `hub-helpers-synorg.ts` |
| `crates/roym_exchange/src/app/status_cache.rs` | 594 | new code in `batch.rs` and `stale.rs`; the target function shrinks it |
| `crates/roym_exchange/src/app/status_cache/tests.rs` | 579 | new tests in `status_cache/tests/<topic>.rs` |
| `crates/roym_exchange/src/app/publication_ops.rs` | 654 | no change; admission stays in `admission.rs` |
| `crates/roym_web/ui/src/screens/synorg_exchange.ts` | 459 | the authority list moves out to `synorg_authorities.ts` |

**Duplication.** The feed split removes the call code copied in three feed
functions. Record the new percent in `xtask/src/duplication.rs` (ratchet).

## 8. Deferred backlog

Rows to add, change or move in
[deferred-backlog.md](../../deferred-backlog.md):

- New: "An authority cannot see which exchanges read its feed, or when." The
  reader list has no last-read time; the authority keeps no per-caller state.
  Also, with up to 32 readers each call sorts the change window in the guest
  (`membership.changes`), so the cost grows with the list. Target TBD. Source
  `crates/roym_membership/src/app/readers.rs`.
- New: "A stale authority's flip rewrites every index row." D-F1b-5 reuses the
  policy rewrite; an exchange with many publications and an authority that
  goes up and down near the 24 h line rewrites often. Target TBD. Source
  `status_cache/stale.rs`.
- New (Q3 (a), D-EM-11): "No way for an operator to read an authority now."
  A remote authority is read once per `status_cache_secs`; after a known
  revocation, the operator waits. Target TBD.
- New: "A remote authority is read even when no publication names its
  members." The drive reads every listed authority's whole feed. Target TBD.
- New: "An authority of the same owner identity on another node cannot be
  listed." Own versus remote is decided by the issuer DID (D-F1b-1). Target
  TBD. Source `crates/roym_exchange/src/app/status_cache/stale.rs`.
- Change: "The first change reads after a `membership.import` or a large
  rebuild are slow" (`deferred-backlog.md:711`): also holds for a newly listed
  remote authority (the first full read).
- Unchanged: "Forward searches more than one hop", "The host does not enforce
  which services call other nodes".

## 9. Living docs and the change docs at close-out

- `docs/developer-guide.md`, section "The SynOrg, membership authority and
  exchange: finding listing owners" (:1739): remote authorities in the policy,
  the reader list, the stale rule (including that an authority which removes
  an exchange from its reader list leaves that exchange blind to revocations
  for up to 24 hours), the own-authority rule (same node and same owner
  identity), that members of an authority cannot publish to an exchange while
  that authority refuses the exchange's feed reads (`authority-unreadable`),
  `exchange.authority-states`, `exchange.info.address`.
- `docs/system-architecture.md`: the exchange reads authorities on other
  nodes (one batch per round, publish-time reads with plain calls), and the
  authority's reader list; `membership` still calls nobody.
- `docs/system-requirements-spec.md`, `[DIR-SYN]` (:386): an exchange may
  accept members of other SynOrgs' authorities; an authority chooses which
  exchanges read its feed.
- `docs/roym-integrated-experience-spec.md`: the SynOrg screen's Readers list
  and authority list.
- `docs/TERMINOLOGY.md`: "reader list", "stale authority".
- `docs/demo/demo.md`: story 92.
- AGENTS.md: the Roym paragraph's `membership` sentence (`membership.changes`
  admits same-node siblings and exchanges on the reader list), and the second
  sentence that becomes false: "`exchange.drive` wakes every 60 s and on
  `membership.status` with a 5 s timeout, reads the own authority's changes
  feed under a 3 s budget" becomes that the drive reads every listed
  authority (own first, remote ones in one batch) under the 3 s budget.
- **EM doc:** check that D-EM-9 to D-EM-12 still match the code; the Deviations of
  section 2.3; the Test cells of EM-7, EM-9, EM-10, EM-11, EM-13 and EM-14;
  the F1b Tasks box ticked; the front matter `demo:` gains story 92. Mark each
  replaced rule in place, as D-EM-5 to D-EM-7 were marked: EM-14's per-row
  text (:132), `exchange.add-authority` (:296), `status_cache`'s
  `authority_address` field (:312), the per-row stale text and "F1a has no
  stale guard" (:326), and "the authority whose issuer is this installation's
  owner" (:332) (the drive reads every listed authority; the own one is
  still decided by the issuer, D-F1b-1). The doc stays `draft` (F5 closes it).
- **VX doc:** the Test cells of VX-30 and VX-31.
- **task.md:** the F1b row's content, if it differs.
- **traceability-matrix.md:** the rows EM-7, EM-9, EM-11, EM-13, EM-14, VX-31.

## 10. Exit criteria

1. Every criterion of section 3.1 has a test that passes, and its Test cell
   names the file.
2. `mise run verify` passes with all gates, no `--skip`, at the end of each
   stage.
3. Story 92 runs in `mise run demo`, and every older story passes.
4. `rg -n 'authority-not-supported|own_membership_target' crates apps` finds
   nothing.
5. Component sizes and the T18 measurement are recorded in status.md, inside
   the stop values of section 7.4.
6. The Deviations of section 2.3 and the owner's decisions are written in the
   EM doc.
7. The backlog rows of section 8 are added or changed.
8. status.md has the F1b row up to date, with tool names and evidence
   appended.

## 11. What F1b does not do

- No `exchange.add-authority` method (D-EM-10), and no "read now" method
  (D-EM-11).
- No per-row stale rule (Q1).
- No change to the client side: trust, labels, `exchange.check-status` and
  `exchange.find` are as in F1a.
- No reader-list check on `membership.status` or `membership.info`: both stay
  `Open` (EM doc:539-540).
- No notice to an authority when an exchange lists it; the operators exchange
  addresses themselves.
- No wants, bids, matching, `inbox` methods or friend exchanges (F2 to F5).
- No several admins for one SynOrg (EM doc question 18).
- No migration of stored data (pre-release rule).
